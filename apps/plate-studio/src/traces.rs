//! Traces brought in: each file kept byte for byte under a code of its bytes. The same file brought
//! in twice is one trace, and none is ever changed. Every contract has a folder of its own.

use std::fs;
use std::io;
use std::marker::PhantomData;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use lightdock::trace::{Rejected, Trace};

use crate::feed::Feed;
use crate::shelf::{Act, Disk, StoreError};

/// The most traces kept of one contract.
pub const MAX_TRACES: usize = 500;

/// A kind of file that is brought in and played back.
pub trait Contract: Sized {
    /// What the ids of its files begin with.
    const PREFIX: &'static str;
    /// What it is called where changes are told.
    const KIND: &'static str;
    /// Reads a file, holding it to every word of the contract.
    fn read(bytes: &[u8]) -> Result<Self, Rejected>;
    /// The id of a file: a code of its bytes.
    fn id(bytes: &[u8]) -> String;
}

impl Contract for Trace {
    const PREFIX: &'static str = "t-";
    const KIND: &'static str = "trace";

    fn read(bytes: &[u8]) -> Result<Trace, Rejected> {
        lightdock::trace::read(bytes)
    }

    fn id(bytes: &[u8]) -> String {
        lightdock::trace::id(bytes)
    }
}

impl Contract for morph_one::trace::Trace {
    const PREFIX: &'static str = "s-";
    const KIND: &'static str = "segmentTrace";

    fn read(bytes: &[u8]) -> Result<Self, Rejected> {
        morph_one::trace::read(bytes)
    }

    fn id(bytes: &[u8]) -> String {
        morph_one::trace::id(bytes)
    }
}

/// A trace as kept: its id, the whole code of its bytes, and what it says.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptTrace<T = Trace> {
    pub id: String,
    pub sha256: String,
    pub bytes: usize,
    pub trace: T,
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

pub struct Traces<T = Trace> {
    dir: PathBuf,
    disk: Arc<dyn Disk>,
    feed: Arc<Feed>,
    writing: Mutex<()>,
    kept: PhantomData<fn() -> T>,
}

fn kept<T: Contract>(bytes: &[u8]) -> Result<KeptTrace<T>, Rejected> {
    Ok(KeptTrace {
        id: T::id(bytes),
        sha256: crate::model::sha256_hex(bytes),
        bytes: bytes.len(),
        trace: T::read(bytes)?,
    })
}

impl<T: Contract> Traces<T> {
    pub fn open(dir: PathBuf, disk: Arc<dyn Disk>, feed: Arc<Feed>) -> io::Result<Traces<T>> {
        fs::create_dir_all(&dir)?;
        Ok(Traces {
            dir,
            disk,
            feed,
            writing: Mutex::new(()),
            kept: PhantomData,
        })
    }

    fn is_id(id: &str) -> bool {
        id.strip_prefix(T::PREFIX)
            .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    /// Trace `id`, held to the contract again and to the code it is kept under.
    pub fn load(&self, id: &str) -> Result<KeptTrace<T>, StoreError> {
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
    pub fn all(&self) -> Result<Vec<KeptTrace<T>>, StoreError> {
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
    pub fn bring_in(&self, bytes: &[u8], by: &str) -> Result<(KeptTrace<T>, bool), TraceError> {
        let t = kept(bytes).map_err(TraceError::Rejected)?;
        let _held = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        if self.load(&t.id).is_ok() {
            return Ok((t, true));
        }
        if self.all()?.len() >= MAX_TRACES {
            let dir = self.dir.file_name().unwrap_or_default().to_string_lossy();
            let m = format!("Đã giữ {MAX_TRACES} trace. Xóa bớt tệp trong thư mục {dir} trước.");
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
        self.feed.tell(T::KIND, &t.id, &t.id, 1, &act);
        Ok((t, false))
    }
}
