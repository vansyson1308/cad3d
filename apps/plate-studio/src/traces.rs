//! Light traces brought in: each file kept byte for byte under a code of its bytes. The same file
//! brought in twice is one trace, and none is ever changed.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use lightdock::trace::{Rejected, Trace, id, read};

use crate::feed::Feed;
use crate::shelf::{Act, Disk, StoreError};

/// The most traces kept.
pub const MAX_TRACES: usize = 500;

/// A trace as kept: its id, the whole code of its bytes, and what it says.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptTrace {
    pub id: String,
    pub sha256: String,
    pub bytes: usize,
    pub trace: Trace,
}

#[derive(Debug)]
pub enum TraceError {
    Rejected(Rejected),
    Store(StoreError),
}

impl From<StoreError> for TraceError {
    fn from(e: StoreError) -> TraceError {
        TraceError::Store(e)
    }
}

impl From<io::Error> for TraceError {
    fn from(e: io::Error) -> TraceError {
        TraceError::Store(e.into())
    }
}

pub struct Traces {
    dir: PathBuf,
    disk: Arc<dyn Disk>,
    feed: Arc<Feed>,
    writing: Mutex<()>,
}

fn kept(bytes: &[u8]) -> Result<KeptTrace, Rejected> {
    Ok(KeptTrace {
        id: id(bytes),
        sha256: crate::model::sha256_hex(bytes),
        bytes: bytes.len(),
        trace: read(bytes)?,
    })
}

impl Traces {
    pub fn open(dir: PathBuf, disk: Arc<dyn Disk>, feed: Arc<Feed>) -> io::Result<Traces> {
        fs::create_dir_all(&dir)?;
        Ok(Traces {
            dir,
            disk,
            feed,
            writing: Mutex::new(()),
        })
    }

    fn is_id(id: &str) -> bool {
        id.strip_prefix("t-")
            .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    /// Trace `id`, held to the contract again and to the code it is kept under.
    pub fn load(&self, id: &str) -> Result<KeptTrace, StoreError> {
        if !Self::is_id(id) {
            return Err(StoreError::NotFound);
        }
        let bytes = match fs::read(self.dir.join(format!("{id}.json"))) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(StoreError::NotFound),
            r => r?,
        };
        let t = kept(&bytes).map_err(|e| StoreError::Damaged(e.message))?;
        if t.id != id {
            return Err(StoreError::Damaged("Mã không khớp nội dung tệp.".into()));
        }
        Ok(t)
    }

    /// Every trace that can be read, by id.
    pub fn all(&self) -> Result<Vec<KeptTrace>, StoreError> {
        let mut out = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let name = entry?.file_name();
            let id = name.to_str().and_then(|n| n.strip_suffix(".json"));
            if let Some(t) = id.and_then(|id| self.load(id).ok()) {
                out.push(t);
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// Keeps the file `bytes`, if it is a trace. Whether it was there already comes with it.
    pub fn bring_in(&self, bytes: &[u8], by: &str) -> Result<(KeptTrace, bool), TraceError> {
        let t = kept(bytes).map_err(TraceError::Rejected)?;
        let _held = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        if self.load(&t.id).is_ok() {
            return Ok((t, true));
        }
        if self.all()?.len() >= MAX_TRACES {
            let m = format!("Đã giữ {MAX_TRACES} trace. Xóa bớt tệp trong thư mục traces trước.");
            return Err(StoreError::Refused(m).into());
        }
        let path = self.dir.join(format!("{}.json", t.id));
        let beside = path.with_extension(format!("tmp-{}", std::process::id()));
        // Left by a run that broke off.
        let _ = fs::remove_file(&beside);
        let done = self.disk.write(&beside, bytes);
        if let Err(e) = done.and_then(|()| fs::rename(&beside, &path)) {
            let _ = fs::remove_file(&beside);
            return Err(e.into());
        }
        let act = Act::new(by, format!("Nạp trace {}", t.id));
        self.feed.tell("trace", &t.id, &t.id, 1, &act);
        Ok((t, false))
    }
}
