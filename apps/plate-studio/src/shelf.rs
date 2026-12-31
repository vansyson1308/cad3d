//! Files on the user's own disk, one JSON file for each thing kept. A file is written whole beside
//! the old one and takes its place only when it is safely down, so a full disk or a crash leaves
//! the old one. Each counts its versions, and a caller that has not seen the last is told so
//! rather than allowed to write over it. That holds for a file another program changed too, one that
//! synchronises folders or puts a copy back: it comes in as one more version. Where it comes just as
//! a change is being put down, the change is refused, as far as that can be seen: see [`Part::write`].

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::calls::Call;
use crate::clock;
use crate::feed::Feed;
use crate::halves::{self, Run};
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
    /// The request it is done for, where that can be taken back until the change is written.
    pub call: Option<Arc<Call>>,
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
            call: None,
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
    /// Another program was at the file while it was being written.
    Outside(Outside),
    /// Whoever asked for the change took that back before it was written.
    Canceled,
    Io(io::Error),
}

/// What another program, one that does not ask for the folder's lock, did to a file between its being
/// read here and the moment its next version was to take its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outside {
    /// It holds something else now.
    Changed,
    /// It is gone.
    Missing,
    /// It cannot be read any more, so that nobody can tell.
    Unreadable,
    /// It was written to in the very moment it was replaced, and could not be put back. What it holds
    /// is kept in the same folder, in a file of this name.
    Aside(String),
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
            StoreError::Outside(o) => match o {
                Outside::Changed => write!(
                    f,
                    "Một chương trình khác vừa thay tệp này trong kho, đúng lúc đang ghi. Chưa ghi gì, và tệp của chương trình đó còn nguyên. Hãy đọc lại, rồi làm lại nếu vẫn cần."
                ),
                Outside::Missing => write!(
                    f,
                    "Một chương trình khác vừa xóa hoặc dời tệp này khỏi kho, đúng lúc đang ghi. Chưa ghi gì. Hãy đọc lại, rồi làm lại nếu vẫn cần."
                ),
                Outside::Unreadable => write!(
                    f,
                    "Ngay trước khi ghi thì không đọc lại được tệp này trong kho, nên không biết nó có bị thay hay không. Chưa ghi gì. Hãy đọc lại, rồi làm lại nếu vẫn cần."
                ),
                Outside::Aside(name) => write!(
                    f,
                    "Một chương trình khác vừa ghi vào tệp này trong kho, đúng lúc đang ghi. Bản của chương trình đó được giữ riêng trong cùng thư mục, tên {name}. Hãy đọc lại trước khi làm gì tiếp."
                ),
            },
            StoreError::Canceled => {
                write!(f, "Yêu cầu này đã được rút lại trước khi ghi. Chưa ghi gì.")
            }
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

/// The folder of the store that files of an earlier form are kept in, see [`Shelf::change`].
pub const BACKUP: &str = "backup";

/// How a file's bytes reach the disk. A test puts a full disk here, or another program at the file.
pub trait Disk: Send + Sync {
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Has the whole file `beside` take the place of the one at `path`.
    fn replace(&self, beside: &Path, path: &Path) -> io::Result<()> {
        fs::rename(beside, path)
    }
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
    /// The number of the form it is written in. A program that knows forms up to a lower one cannot
    /// open it, so the last file of the lower form is kept aside, see [`Shelf::change`].
    fn form(&self) -> u32 {
        1
    }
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

/// Whether the file at `path` is still what was `read` there: to the byte, or no file at all.
fn look(path: &Path, read: Option<&[u8]>) -> Result<(), Outside> {
    match (fs::read(path), read) {
        (Ok(now), Some(was)) if now == was => Ok(()),
        (Ok(_), _) => Err(Outside::Changed),
        (Err(e), was) if e.kind() == io::ErrorKind::NotFound => match was {
            None => Ok(()),
            Some(_) => Err(Outside::Missing),
        },
        (Err(_), _) => Err(Outside::Unreadable),
    }
}

impl Part {
    /// Puts `bytes` down at `path`, whole or not at all, and only in the place of what the caller has
    /// `read` there, or of nothing where there was no file.
    ///
    /// The lock of the folder keeps every other run of this program out. Nothing makes another program
    /// ask for it. So once the new file lies whole beside the old one, the old one is read again, as
    /// the last thing before it is replaced. If it is not to the byte what the caller read, it stays as
    /// it is and the caller is told. What was to be written is not kept then: nobody was told that it
    /// is stored, and whoever asked for it can ask again.
    ///
    /// This finds what happened before that last look. It is no lock, and no promise to a program that
    /// ignores the lock: a file put in place after the look and before the rename, the next thing the
    /// system is asked for, is replaced unseen. The standard library has no way to replace a file only
    /// if it is still a given one. Taking the old one away first and looking at it after would tell,
    /// but until the new one is there a crash, or a program that synchronises folders, would find no
    /// project at all, and that is the worse loss.
    ///
    /// Where it is written for a `call`, that can be taken back until the new file is whole. Then,
    /// before it gets its place, the call is settled, see [`Call::commit`].
    pub fn write(
        &self,
        path: &Path,
        bytes: &[u8],
        read: Option<&[u8]>,
        call: Option<&Call>,
    ) -> Result<(), StoreError> {
        let beside = self.run.beside(path);
        let down = self.disk.write(&beside, bytes).map_err(StoreError::Io);
        let down = down.and_then(|()| match call {
            Some(c) if !c.commit() => Err(StoreError::Canceled),
            _ => Ok(()),
        });
        let done = down.and_then(|()| match read {
            Some(read) => self.replace(&beside, path, bytes, read),
            None => halves::settle(&beside, path).map_err(|e| match e.kind() {
                io::ErrorKind::AlreadyExists => StoreError::Outside(Outside::Changed),
                _ => StoreError::Io(e),
            }),
        });
        if done.is_err() {
            let _ = fs::remove_file(&beside);
        }
        done
    }

    /// Has `beside`, which holds `bytes`, take the place of the file at `path`, if that still holds
    /// what was `read`.
    fn replace(
        &self,
        beside: &Path,
        path: &Path,
        bytes: &[u8],
        read: &[u8],
    ) -> Result<(), StoreError> {
        // A program that writes into the file, rather than put another in its place, can be found out
        // a little longer: under a second name the file is still there once it is replaced. On a disk
        // that gives a file one name only, this last look finds nothing and says nothing.
        let old = self.run.beside(path);
        let _ = fs::hard_link(path, &old);
        let done = look(path, Some(read))
            .map_err(StoreError::Outside)
            .and_then(|()| Ok(self.disk.replace(beside, path)?));
        if done.is_ok() && look(&old, Some(read)) == Err(Outside::Changed) {
            return Err(StoreError::Outside(self.put_back(&old, path, bytes)));
        }
        let _ = fs::remove_file(&old);
        done
    }

    /// Gives `old`, which another program wrote to as it was replaced by a file that holds `bytes`,
    /// its place at `path` back. Where a third file is there by now, or it will not go, it is kept
    /// under a name that nothing here ever takes away. That name is a code of what it holds, so that
    /// it never stands for two things and the same thing is never kept twice.
    fn put_back(&self, old: &Path, path: &Path, bytes: &[u8]) -> Outside {
        if look(path, Some(bytes)).is_ok() && self.disk.replace(old, path).is_ok() {
            return Outside::Changed;
        }
        let code = fs::read(old).map_or_else(|_| "0".repeat(64), |b| sha256_hex(&b));
        let aside = path.with_extension(format!("outside-{}.json", &code[..12]));
        let at = match fs::rename(old, &aside) {
            Ok(()) => &aside,
            Err(_) => old,
        };
        let name = at.file_name().unwrap_or_default().to_string_lossy();
        Outside::Aside(name.into_owned())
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
        let (kept, _) = self.read(id)?;
        if self.follows(id, &kept) {
            return Ok(kept);
        }
        let _held = self.hold();
        self.load_held(id).map(|(kept, _)| kept)
    }

    /// [`Shelf::load`] for whoever holds the shelf, with the bytes of the file. A file that holds
    /// something else under a version that was told of already was changed by another program: it is
    /// put down as the next one, so that whoever saw the last is told, as of any change.
    fn load_held(&self, id: &str) -> Result<(T, Vec<u8>), StoreError> {
        let (mut kept, bytes) = self.read(id)?;
        if self.follows(id, &kept) {
            return Ok((kept, bytes));
        }
        let last = self.told().get(id).map_or(0, |(version, _)| *version);
        *kept.mark().version = last;
        let act = Act::new(OUTSIDE, "Tệp dự án bị thay đổi từ bên ngoài");
        match self.write(kept.clone(), &act, Some(&bytes)) {
            // That one is not there any more either. Under the number it was to have, the next one
            // read would be told of, and they must not be taken for each other.
            Err(e @ StoreError::Outside(_)) => Err(e),
            // Where nothing can be written it still counts as the next one, and nothing goes over it.
            Err(_) => {
                *kept.mark().version += 1;
                Ok((kept, bytes))
            }
            done => done,
        }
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

    /// What the file of `id` holds, and its bytes.
    fn read(&self, id: &str) -> Result<(T, Vec<u8>), StoreError> {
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
        Ok((kept, bytes))
    }

    /// Puts `kept` in the place of what was `read` of `id`: the bytes the file has then. Refused, it
    /// is told of nowhere, and what is there is read when it is asked for next.
    fn put(
        &self,
        id: &str,
        kept: &T,
        read: Option<&[u8]>,
        call: Option<&Call>,
    ) -> Result<Vec<u8>, StoreError> {
        let text = kept.text();
        self.part.write(&self.path(id), &text, read, call)?;
        let version = *kept.clone().mark().version;
        let told = (version, sha256_hex(&text));
        self.told().insert(id.into(), told);
        Ok(text)
    }

    /// Everything kept, by id. A file that cannot be opened is left as it is and says why.
    pub fn all(&self) -> Result<Vec<Found<T>>, StoreError> {
        self.each(|id| self.load(id))
    }

    fn each<R>(
        &self,
        load: impl Fn(&str) -> Result<R, StoreError>,
    ) -> Result<Vec<Found<R>>, StoreError> {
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

    /// Puts `kept`, whose version is the one before, down as the next in the place of what was `read`,
    /// and tells of it. The bytes it has on the disk come with it.
    fn write(
        &self,
        mut kept: T,
        act: &Act,
        read: Option<&[u8]>,
    ) -> Result<(T, Vec<u8>), StoreError> {
        let m = kept.mark();
        *m.version += 1;
        *m.saved_at = clock::now();
        act.list(m.log, *m.version, m.saved_at);
        let (id, name, version) = (m.id.clone(), m.name.clone(), *m.version);
        let bytes = self.put(&id, &kept, read, act.call.as_deref())?;
        self.part.feed.tell(T::KIND, &id, &name, version, act);
        Ok((kept, bytes))
    }

    /// Stores `new` under its own name or, where another has it, a numbered one. It never writes
    /// over anything.
    pub fn create(&self, mut new: T, act: &Act) -> Result<T, StoreError> {
        let _held = self.hold();
        let all = self.each(|id| self.load_held(id))?.into_iter();
        let all = all.filter_map(|(_, k)| k.ok());
        let names: Vec<String> = all.map(|(mut k, _)| k.mark().name.clone()).collect();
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
        if let Some(had) = all.find_map(|(mut k, _)| (*k.mark().name == name).then_some(k)) {
            return Ok(Err(had));
        }
        self.first(new, act).map(Ok)
    }

    fn first(&self, mut new: T, act: &Act) -> Result<T, StoreError> {
        let m = new.mark();
        *m.id = self.new_id();
        *m.version = 0;
        self.write(new, act, None).map(|(new, _)| new)
    }

    /// Where the last file of a form is kept that the change after it went beyond: a folder beside
    /// the one it was in, under its id, its version and a code of what it holds. It is the file to the
    /// byte, so putting it back in its place is all there is to restoring it.
    fn aside(&self, id: &str, version: u64, bytes: &[u8]) -> Option<PathBuf> {
        let (folder, name) = (self.part.dir.parent()?, self.part.dir.file_name()?);
        let code = &sha256_hex(bytes)[..12];
        let file = format!("{id}.v{version}-{code}.json");
        Some(folder.join(BACKUP).join(name).join(file))
    }

    /// Keeps `bytes`, the file of `id` at `version`, aside. Without that nothing goes over it.
    fn keep_aside(
        &self,
        id: &str,
        version: u64,
        bytes: &[u8],
        call: Option<&Call>,
    ) -> Result<(), StoreError> {
        let Some(at) = self.aside(id, version, bytes) else {
            return Ok(());
        };
        if let Some(dir) = at.parent() {
            fs::create_dir_all(dir)?;
        }
        match self.part.write(&at, bytes, None, call) {
            // The very same one is there already, by its name.
            Err(StoreError::Outside(_)) if look(&at, Some(bytes)).is_ok() => Ok(()),
            done => done,
        }
    }

    /// Changes `id` as `change` says, if the caller has seen its latest version. Nothing is kept
    /// of a change that fails. One that takes the file to a later form keeps the last of the form
    /// before aside first.
    pub fn change(
        &self,
        id: &str,
        version: u64,
        act: &Act,
        change: impl FnOnce(&mut T) -> Result<(), StoreError>,
    ) -> Result<T, StoreError> {
        let _held = self.hold();
        let (before, bytes) = self.load_held(id)?;
        let before = latest(before, version)?;
        let mut kept = before.clone();
        change(&mut kept)?;
        kept.settled(&before, version + 1);
        if kept.form() > before.form() {
            self.keep_aside(id, version, &bytes, act.call.as_deref())?;
        }
        self.write(kept, act, Some(&bytes)).map(|(kept, _)| kept)
    }

    /// `id`, if `version` is its latest.
    pub fn seen(&self, id: &str, version: u64) -> Result<T, StoreError> {
        latest(self.load(id)?, version)
    }
}
