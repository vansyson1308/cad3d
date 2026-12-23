//! Files on the user's own disk, one JSON file for each thing kept. A file is written whole beside
//! the old one and takes its place only when it is safely down, so a full disk or a crash leaves
//! the old one. Each counts its versions, and a caller that has not seen the last is told so
//! rather than allowed to write over it.

use std::fs::{self, File};
use std::io::{self, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::clock;
use crate::feed::Feed;
use crate::model::sha256_hex;
use crate::project::free_name;

/// How many of its changes a project lists.
pub const MAX_LOG: usize = 200;

/// One change to what is stored: which version it made, when, who made it and what it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub version: u64,
    pub at: String,
    pub by: String,
    pub what: String,
    /// What asked for it, where asking twice must not do it twice: a proposal's id, or a code of
    /// what was to be made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// Who makes a change and what it is, for the list of changes.
#[derive(Clone, Debug)]
pub struct Act {
    pub by: String,
    pub what: String,
    /// Whether it goes on with the last change, as typing one figure does, and takes its place.
    pub joins: bool,
    /// See [`Entry::key`].
    pub key: Option<String>,
}

/// Who a change made in the page is by.
pub const PAGE: &str = "browser";

impl Act {
    pub fn new(by: &str, what: impl Into<String>) -> Act {
        Act {
            by: by.into(),
            what: what.into(),
            joins: false,
            key: None,
        }
    }

    /// Lists this change as the one that made `version`.
    pub fn list(&self, log: &mut Vec<Entry>, version: u64, at: &str) {
        let entry = Entry {
            version,
            at: at.into(),
            by: self.by.clone(),
            what: self.what.clone(),
            key: self.key.clone(),
        };
        match log.last_mut() {
            Some(l) if self.joins && l.by == entry.by && l.what == entry.what => *l = entry,
            _ => log.push(entry),
        }
        let extra = log.len().saturating_sub(MAX_LOG);
        log.drain(..extra);
    }
}

#[derive(Debug)]
pub enum StoreError {
    NotFound,
    /// Someone else wrote version `current` since.
    Conflict {
        current: u64,
        /// The latest of what they did, where it is known.
        last: Option<Entry>,
    },
    /// The file is there and does not hold a project.
    Damaged(String),
    /// The change itself makes no sense.
    Refused(String),
    Io(io::Error),
}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> StoreError {
        StoreError::Io(e)
    }
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::NotFound => write!(f, "Không tìm thấy dự án này."),
            StoreError::Conflict { .. } => {
                write!(f, "Dự án đã được lưu từ một cửa sổ khác.")
            }
            StoreError::Damaged(m) => write!(f, "Tệp dự án trên đĩa bị hỏng. {m}"),
            StoreError::Refused(m) => write!(f, "{m}"),
            StoreError::Io(e) => match e.kind() {
                io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
                    write!(f, "Ổ đĩa đã đầy, chưa ghi được.")
                }
                io::ErrorKind::PermissionDenied => {
                    write!(f, "Không có quyền ghi vào thư mục dữ liệu.")
                }
                _ => write!(f, "Không ghi hoặc đọc được đĩa: {e}"),
            },
        }
    }
}

/// How a file's bytes reach the disk. A test puts a full disk here.
pub trait Disk: Send + Sync {
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;
}

pub struct RealDisk;

impl Disk for RealDisk {
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut f = File::create_new(path)?;
        f.write_all(bytes)?;
        f.sync_all()
    }
}

/// What every kept thing has beside its own contents.
pub struct Mark<'a> {
    pub id: &'a mut String,
    pub version: &'a mut u64,
    pub saved_at: &'a mut String,
    pub log: &'a mut Vec<Entry>,
    pub name: &'a mut String,
}

/// A thing a shelf keeps.
pub trait Kept: Clone {
    /// What its ids begin with.
    const PREFIX: &'static str;
    /// What it is called where changes are told.
    const KIND: &'static str;
    /// Reads a file, with every check a file from elsewhere gets.
    fn read(bytes: &[u8]) -> Result<Self, String>;
    fn text(&self) -> Vec<u8>;
    fn mark(&mut self) -> Mark<'_>;
}

/// An id, and what is kept under it or why it cannot be opened.
pub type Found<T> = (String, Result<T, StoreError>);

pub struct Shelf<T> {
    dir: PathBuf,
    disk: Arc<dyn Disk>,
    feed: Arc<Feed>,
    /// Held for the length of a read, change and write.
    writing: Mutex<()>,
    made: AtomicU64,
    kept: PhantomData<fn() -> T>,
}

/// What a caller is told who has not seen the latest version.
fn conflict(m: &Mark) -> StoreError {
    StoreError::Conflict {
        current: *m.version,
        last: m.log.last().cloned(),
    }
}

impl<T: Kept> Shelf<T> {
    pub fn open(dir: PathBuf, disk: Arc<dyn Disk>, feed: Arc<Feed>) -> io::Result<Shelf<T>> {
        fs::create_dir_all(&dir)?;
        Ok(Shelf {
            dir,
            disk,
            feed,
            writing: Mutex::new(()),
            made: AtomicU64::new(0),
            kept: PhantomData,
        })
    }

    fn is_id(id: &str) -> bool {
        id.strip_prefix(T::PREFIX)
            .is_some_and(|h| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn new_id(&self) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let n = self.made.fetch_add(1, Ordering::Relaxed);
        let seed = format!("{nanos}/{}/{n}", std::process::id());
        format!("{}{}", T::PREFIX, &sha256_hex(seed.as_bytes())[..12])
    }

    pub fn load(&self, id: &str) -> Result<T, StoreError> {
        if !Self::is_id(id) {
            return Err(StoreError::NotFound);
        }
        let bytes = match fs::read(self.path(id)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(StoreError::NotFound),
            r => r?,
        };
        let mut kept = T::read(&bytes).map_err(StoreError::Damaged)?;
        if kept.mark().id != id {
            return Err(StoreError::Damaged("Mã không khớp tên tệp.".into()));
        }
        Ok(kept)
    }

    fn put(&self, id: &str, kept: &T) -> Result<(), StoreError> {
        let path = self.path(id);
        let n = self.made.fetch_add(1, Ordering::Relaxed);
        let beside = path.with_extension(format!("tmp-{}-{n}", std::process::id()));
        let done = self
            .disk
            .write(&beside, &kept.text())
            .and_then(|()| fs::rename(&beside, &path));
        if done.is_err() {
            let _ = fs::remove_file(&beside);
        }
        Ok(done?)
    }

    /// Everything kept, by id. A file that cannot be opened is left as it is and says why.
    pub fn all(&self) -> Result<Vec<Found<T>>, StoreError> {
        let mut out = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let name = entry?.file_name();
            let id = name.to_str().and_then(|n| n.strip_suffix(".json"));
            if let Some(id) = id.filter(|id| Self::is_id(id)) {
                out.push((id.to_string(), self.load(id)));
            }
        }
        Ok(out)
    }

    /// Whether another than `id` is called `name`.
    pub fn name_taken(&self, id: &str, name: &str) -> Result<bool, StoreError> {
        Ok(self.all()?.into_iter().any(|(other, kept)| {
            other != id && kept.is_ok_and(|mut k| k.mark().name.as_str() == name)
        }))
    }

    fn hold(&self) -> std::sync::MutexGuard<'_, ()> {
        self.writing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts `kept`, whose version is the one before, down as the next, and tells of it.
    fn write(&self, mut kept: T, act: &Act) -> Result<T, StoreError> {
        let m = kept.mark();
        *m.version += 1;
        *m.saved_at = clock::now();
        act.list(m.log, *m.version, m.saved_at);
        let (id, name, version) = (m.id.clone(), m.name.clone(), *m.version);
        self.put(&id, &kept)?;
        self.feed.tell(T::KIND, &id, &name, version, act);
        Ok(kept)
    }

    /// Stores `new` under its own name or, where another has it, a numbered one. It never writes
    /// over anything.
    pub fn create(&self, mut new: T, act: &Act) -> Result<T, StoreError> {
        let _held = self.hold();
        let all = self.all()?.into_iter().filter_map(|(_, k)| k.ok());
        let names: Vec<String> = all.map(|mut k| k.mark().name.clone()).collect();
        let m = new.mark();
        *m.name = free_name(m.name, |n| names.iter().any(|o| o == n));
        self.first(new, act)
    }

    /// Stores `new` under its own name, or gives back what already has that name.
    pub fn create_named(&self, mut new: T, act: &Act) -> Result<Result<T, T>, StoreError> {
        let _held = self.hold();
        let name = new.mark().name.clone();
        let mut all = self.all()?.into_iter().filter_map(|(_, k)| k.ok());
        if let Some(had) = all.find_map(|mut k| (*k.mark().name == name).then_some(k)) {
            return Ok(Err(had));
        }
        self.first(new, act).map(Ok)
    }

    fn first(&self, mut new: T, act: &Act) -> Result<T, StoreError> {
        let m = new.mark();
        *m.id = self.new_id();
        *m.version = 0;
        self.write(new, act)
    }

    /// Changes `id` as `change` says, if the caller has seen its latest version. Nothing is kept
    /// of a change that fails.
    pub fn change(
        &self,
        id: &str,
        version: u64,
        act: &Act,
        change: impl FnOnce(&mut T) -> Result<(), String>,
    ) -> Result<T, StoreError> {
        let _held = self.hold();
        let mut kept = self.seen(id, version)?;
        change(&mut kept).map_err(StoreError::Refused)?;
        self.write(kept, act)
    }

    /// `id`, if `version` is its latest.
    pub fn seen(&self, id: &str, version: u64) -> Result<T, StoreError> {
        let mut kept = self.load(id)?;
        let m = kept.mark();
        if *m.version != version {
            return Err(conflict(&m));
        }
        Ok(kept)
    }
}
