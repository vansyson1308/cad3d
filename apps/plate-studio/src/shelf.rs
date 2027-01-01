//! Files on the user's own disk, one JSON file for each thing kept. A file is written whole beside
//! the old one and takes its place only when it is safely down, so a full disk or a crash leaves
//! the old one. Each counts its versions, and a caller that has not seen the last is told so
//! rather than allowed to write over it. That holds for a file another program changed too, one that
//! synchronises folders or puts a copy back: it comes in as one more version.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::clock;
use crate::feed::Feed;
use crate::halves::Run;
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
/// Who a change is by that was made to the file itself, behind the program that has it open.
pub const OUTSIDE: &str = "outside";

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
    /// The change makes sense and still may not be made yet: whoever asks is told why in a way a
    /// program can read.
    Barred(Box<Barred>),
    Io(io::Error),
}

/// Why a change may not be made yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Barred {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
    /// What goes with the code, a JSON object.
    pub more: serde_json::Value,
}

impl From<String> for StoreError {
    fn from(why: String) -> StoreError {
        StoreError::Refused(why)
    }
}

impl From<&str> for StoreError {
    fn from(why: &str) -> StoreError {
        StoreError::Refused(why.into())
    }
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
            StoreError::Barred(b) => write!(f, "{}", b.message),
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
    /// Told of what a change made of `before`, just ahead of its being kept as `version`.
    fn settled(&mut self, _before: &Self, _version: u64) {}
}

/// An id, and what is kept under it or why it cannot be opened.
pub type Found<T> = (String, Result<T, StoreError>);

/// A folder of the store, and what all who write there share.
#[derive(Clone)]
pub struct Part {
    pub dir: PathBuf,
    pub disk: Arc<dyn Disk>,
    pub feed: Arc<Feed>,
    pub run: Arc<Run>,
}

impl Part {
    /// Puts `bytes` down at `path`: whole, or not at all.
    pub fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let beside = self.run.beside(path);
        let done = self.disk.write(&beside, bytes);
        let done = done.and_then(|()| fs::rename(&beside, path));
        if done.is_err() {
            let _ = fs::remove_file(&beside);
        }
        done
    }
}

pub struct Shelf<T> {
    part: Part,
    /// Held for the length of a read, change and write.
    writing: Mutex<()>,
    /// Of each id, the latest version anyone was told of here and a code of what it held.
    told: Mutex<BTreeMap<String, (u64, String)>>,
    made: AtomicU64,
    kept: PhantomData<fn() -> T>,
}

/// `kept`, for a caller who has seen `version`: the latest, or they are told what they missed.
fn latest<T: Kept>(mut kept: T, version: u64) -> Result<T, StoreError> {
    let m = kept.mark();
    if *m.version == version {
        return Ok(kept);
    }
    Err(StoreError::Conflict {
        current: *m.version,
        last: m.log.last().cloned(),
    })
}

impl<T: Kept> Shelf<T> {
    pub fn open(part: Part) -> io::Result<Shelf<T>> {
        fs::create_dir_all(&part.dir)?;
        Ok(Shelf {
            part,
            writing: Mutex::new(()),
            told: Mutex::new(BTreeMap::new()),
            made: AtomicU64::new(0),
            kept: PhantomData,
        })
    }

    fn is_id(id: &str) -> bool {
        id.strip_prefix(T::PREFIX)
            .is_some_and(|h| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    fn path(&self, id: &str) -> PathBuf {
        self.part.dir.join(format!("{id}.json"))
    }

    fn new_id(&self) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let n = self.made.fetch_add(1, Ordering::Relaxed);
        let seed = format!("{nanos}/{}/{n}", std::process::id());
        format!("{}{}", T::PREFIX, &sha256_hex(seed.as_bytes())[..12])
    }

    /// What is kept under `id`.
    pub fn load(&self, id: &str) -> Result<T, StoreError> {
        let kept = self.read(id)?;
        if self.follows(id, &kept) {
            return Ok(kept);
        }
        let _held = self.hold();
        self.load_held(id)
    }

    /// [`Shelf::load`] for whoever holds the shelf. A file that holds something else under a version
    /// that was told of already was changed by another program: it is put down as the next one, so
    /// that whoever saw the last is told, as of any change.
    fn load_held(&self, id: &str) -> Result<T, StoreError> {
        let mut kept = self.read(id)?;
        if self.follows(id, &kept) {
            return Ok(kept);
        }
        let last = self.told().get(id).map_or(0, |(version, _)| *version);
        *kept.mark().version = last;
        let act = Act::new(OUTSIDE, "Tệp dự án bị thay đổi từ bên ngoài");
        // Where nothing can be written it still counts as the next one, and nothing goes over it.
        self.write(kept.clone(), &act).or_else(|_| {
            *kept.mark().version += 1;
            Ok(kept)
        })
    }

    /// Whether `kept`, just read, is what was told of last or comes after it.
    fn follows(&self, id: &str, kept: &T) -> bool {
        let (version, code) = (*kept.clone().mark().version, sha256_hex(&kept.text()));
        let mut told = self.told();
        match told.get(id) {
            Some((last, same)) if version <= *last => version == *last && code == *same,
            _ => {
                told.insert(id.into(), (version, code));
                true
            }
        }
    }

    fn told(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, (u64, String)>> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self, id: &str) -> Result<T, StoreError> {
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
        let text = kept.text();
        self.part.write(&self.path(id), &text)?;
        let version = *kept.clone().mark().version;
        let told = (version, sha256_hex(&text));
        self.told().insert(id.into(), told);
        Ok(())
    }

    /// Everything kept, by id. A file that cannot be opened is left as it is and says why.
    pub fn all(&self) -> Result<Vec<Found<T>>, StoreError> {
        self.each(|id| self.load(id))
    }

    fn each(
        &self,
        load: impl Fn(&str) -> Result<T, StoreError>,
    ) -> Result<Vec<Found<T>>, StoreError> {
        let mut out = Vec::new();
        for entry in fs::read_dir(&self.part.dir)? {
            let name = entry?.file_name();
            let id = name.to_str().and_then(|n| n.strip_suffix(".json"));
            if let Some(id) = id.filter(|id| Self::is_id(id)) {
                out.push((id.to_string(), load(id)));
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
        self.part.feed.tell(T::KIND, &id, &name, version, act);
        Ok(kept)
    }

    /// Stores `new` under its own name or, where another has it, a numbered one. It never writes
    /// over anything.
    pub fn create(&self, mut new: T, act: &Act) -> Result<T, StoreError> {
        let _held = self.hold();
        let all = self.each(|id| self.load_held(id))?.into_iter();
        let all = all.filter_map(|(_, k)| k.ok());
        let names: Vec<String> = all.map(|mut k| k.mark().name.clone()).collect();
        let m = new.mark();
        *m.name = free_name(m.name, |n| names.iter().any(|o| o == n));
        self.first(new, act)
    }

    /// Stores `new` under its own name, or gives back what already has that name.
    pub fn create_named(&self, mut new: T, act: &Act) -> Result<Result<T, T>, StoreError> {
        let _held = self.hold();
        let name = new.mark().name.clone();
        let all = self.each(|id| self.load_held(id))?.into_iter();
        let mut all = all.filter_map(|(_, k)| k.ok());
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
        change: impl FnOnce(&mut T) -> Result<(), StoreError>,
    ) -> Result<T, StoreError> {
        let _held = self.hold();
        let before = latest(self.load_held(id)?, version)?;
        let mut kept = before.clone();
        change(&mut kept)?;
        kept.settled(&before, version + 1);
        self.write(kept, act)
    }

    /// `id`, if `version` is its latest.
    pub fn seen(&self, id: &str, version: u64) -> Result<T, StoreError> {
        latest(self.load(id)?, version)
    }
}
