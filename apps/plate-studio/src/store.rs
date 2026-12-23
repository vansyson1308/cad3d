//! Projects on the user's own disk, one JSON file each. A file is written whole beside the old one
//! and takes its place only when it is safely down, so a full disk or a crash leaves the old one.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::clock;
use crate::evaluate::review;
use crate::model::{Locks, PlateSpec, sha256_hex};
use crate::project::{Draft, Project, free_name};

/// How many steps back, and as many forward, a project remembers.
pub const MAX_HISTORY: usize = 100;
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
}

/// Who makes a change and what it is, for the list of changes.
#[derive(Clone, Debug)]
pub struct Act {
    pub by: String,
    pub what: String,
    /// Whether it goes on with the last change, as typing one figure does, and takes its place.
    pub joins: bool,
}

/// Who a change made in the page is by.
pub const PAGE: &str = "browser";

impl Act {
    pub fn new(by: &str, what: impl Into<String>) -> Act {
        Act {
            by: by.into(),
            what: what.into(),
            joins: false,
        }
    }

    /// Lists this change as the one that made `version`.
    pub fn list(&self, log: &mut Vec<Entry>, version: u64, at: &str) {
        let entry = Entry {
            version,
            at: at.into(),
            by: self.by.clone(),
            what: self.what.clone(),
        };
        match log.last_mut() {
            Some(l) if self.joins && l.by == entry.by && l.what == entry.what => *l = entry,
            _ => log.push(entry),
        }
        let extra = log.len().saturating_sub(MAX_LOG);
        log.drain(..extra);
    }
}

/// One state to go back or forward to, and what the step was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
    pub label: String,
    pub spec: PlateSpec,
    pub locks: Locks,
    pub parent: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct History {
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
}

/// A project as stored. `version` counts its writes: a page that has not seen the last one is
/// told so rather than allowed to write over it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stored {
    pub id: String,
    pub version: u64,
    pub saved_at: String,
    pub project: Project,
    pub history: History,
    /// The latest changes, oldest first. Files from before there was a list have none.
    #[serde(default)]
    pub log: Vec<Entry>,
}

impl Stored {
    /// What a caller is told who has not seen the latest version.
    pub fn conflict(&self) -> StoreError {
        StoreError::Conflict {
            current: self.version,
            last: self.log.last().cloned(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub id: String,
    pub version: u64,
    pub name: String,
    pub saved_at: String,
    pub revisions: usize,
    /// Whether the draft meets its rules.
    pub passes: bool,
    /// Why the file cannot be opened, where it cannot. It is left as it is.
    pub problem: Option<String>,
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

pub struct Store {
    dir: PathBuf,
    disk: Box<dyn Disk>,
    /// Held for the length of a read, change and write.
    writing: Mutex<()>,
    made: AtomicU64,
    /// Which folder this is, told without its name.
    place: String,
    /// Held open while the app runs, so that a second one does not write the same files.
    _lock: File,
}

/// A code for the folder `dir`, whichever way its path is written.
pub fn place(dir: &Path) -> String {
    let full = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    sha256_hex(full.to_string_lossy().as_bytes())[..16].to_string()
}

fn is_id(id: &str) -> bool {
    id.strip_prefix("p-")
        .is_some_and(|h| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl Store {
    /// Opens `dir`, making it where it is missing.
    pub fn open(dir: &Path, disk: Box<dyn Disk>) -> io::Result<Store> {
        let projects = dir.join("projects");
        fs::create_dir_all(&projects)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("app.lock"))?;
        if lock.try_lock().is_err() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!(
                    "thư mục {} đang được một Plate Studio khác dùng",
                    dir.display()
                ),
            ));
        }
        Ok(Store {
            dir: projects,
            disk,
            writing: Mutex::new(()),
            made: AtomicU64::new(0),
            place: place(dir),
            _lock: lock,
        })
    }

    /// The code of the folder it keeps, the same for every program that opens it.
    pub fn place(&self) -> &str {
        &self.place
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
        format!("p-{}", &sha256_hex(seed.as_bytes())[..12])
    }

    pub fn load(&self, id: &str) -> Result<Stored, StoreError> {
        if !is_id(id) {
            return Err(StoreError::NotFound);
        }
        let bytes = match fs::read(self.path(id)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(StoreError::NotFound),
            r => r?,
        };
        let damaged = |m: String| StoreError::Damaged(m);
        // The project goes through the same door as an imported file.
        let value: Value = serde_json::from_slice(&bytes).map_err(|e| damaged(e.to_string()))?;
        let inner = value.get("project").map(Value::to_string);
        let inner = inner.ok_or_else(|| damaged("Thiếu phần dự án.".into()))?;
        Project::from_json(inner.as_bytes()).map_err(|e| damaged(e.to_string()))?;
        let stored: Stored = serde_json::from_slice(&bytes).map_err(|e| damaged(e.to_string()))?;
        if stored.id != id {
            return Err(damaged("Mã dự án không khớp tên tệp.".into()));
        }
        Ok(stored)
    }

    fn put(&self, stored: &Stored) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec_pretty(stored).expect("a project is JSON");
        let path = self.path(&stored.id);
        let n = self.made.fetch_add(1, Ordering::Relaxed);
        let beside = path.with_extension(format!("tmp-{}-{n}", std::process::id()));
        let done = self
            .disk
            .write(&beside, &bytes)
            .and_then(|()| fs::rename(&beside, &path));
        if done.is_err() {
            let _ = fs::remove_file(&beside);
        }
        Ok(done?)
    }

    pub fn list(&self) -> Result<Vec<Listed>, StoreError> {
        let mut out = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let name = entry?.file_name();
            let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
                continue;
            };
            if !is_id(id) {
                continue;
            }
            out.push(match self.load(id) {
                Ok(s) => Listed {
                    id: s.id,
                    version: s.version,
                    saved_at: s.saved_at,
                    revisions: s.project.revisions.len(),
                    passes: review(&s.project.draft.spec).passes(),
                    name: s.project.name,
                    problem: None,
                },
                Err(e) => Listed {
                    id: id.to_string(),
                    version: 0,
                    name: id.to_string(),
                    saved_at: String::new(),
                    revisions: 0,
                    passes: false,
                    problem: Some(e.to_string()),
                },
            });
        }
        out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then(a.name.cmp(&b.name)));
        Ok(out)
    }

    fn hold(&self) -> std::sync::MutexGuard<'_, ()> {
        self.writing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stores `project` as a new one, under its own name or, where another has it, a numbered one.
    /// It never writes over a project.
    pub fn create(&self, mut project: Project, act: &Act) -> Result<Stored, StoreError> {
        let _held = self.hold();
        let names: Vec<String> = self.list()?.into_iter().map(|l| l.name).collect();
        project.name = free_name(&project.name, |n| names.iter().any(|m| m == n));
        let mut stored = Stored {
            id: self.new_id(),
            version: 1,
            saved_at: clock::now(),
            project,
            history: History::default(),
            log: Vec::new(),
        };
        act.list(&mut stored.log, 1, &stored.saved_at);
        self.put(&stored)?;
        Ok(stored)
    }

    /// Changes project `id` as `change` says, if the caller has seen its latest version. Nothing
    /// is kept of a change that fails.
    pub fn change(
        &self,
        id: &str,
        version: u64,
        act: &Act,
        change: impl FnOnce(&mut Stored) -> Result<(), String>,
    ) -> Result<Stored, StoreError> {
        let _held = self.hold();
        let mut s = self.load(id)?;
        if s.version != version {
            return Err(s.conflict());
        }
        change(&mut s).map_err(StoreError::Refused)?;
        s.version += 1;
        s.saved_at = clock::now();
        act.list(&mut s.log, s.version, &s.saved_at);
        self.put(&s)?;
        Ok(s)
    }

    /// Whether another project than `id` is called `name`.
    pub fn name_taken(&self, id: &str, name: &str) -> Result<bool, StoreError> {
        Ok(self.list()?.iter().any(|l| l.id != id && l.name == name))
    }
}

/// Puts `draft` and `history` in place of the stored ones. Revisions are not the page's to change.
pub fn set_draft(s: &mut Stored, draft: Draft, mut history: History) -> Result<(), String> {
    if let Some(p) = s.project.draft_problems(&draft).into_iter().next() {
        return Err(p);
    }
    for steps in [&mut history.undo, &mut history.redo] {
        let extra = steps.len().saturating_sub(MAX_HISTORY);
        steps.drain(..extra);
    }
    s.project.draft = draft;
    s.history = history;
    Ok(())
}

/// Takes the draft's place with `spec` and `locks`, and keeps the old ones as a step back called
/// `label`.
pub fn step_to(s: &mut Stored, label: &str, spec: PlateSpec, locks: Locks) {
    let d = &mut s.project.draft;
    s.history.undo.push(Step {
        label: label.into(),
        spec: std::mem::replace(&mut d.spec, spec),
        locks: std::mem::replace(&mut d.locks, locks),
        parent: d.parent.clone(),
    });
    let extra = s.history.undo.len().saturating_sub(MAX_HISTORY);
    s.history.undo.drain(..extra);
    s.history.redo.clear();
}

/// Goes one step back, or with `forward` one step forward again, and says which.
pub fn walk(s: &mut Stored, forward: bool) -> Result<String, String> {
    let History { undo, redo } = &mut s.history;
    let (from, to) = if forward { (redo, undo) } else { (undo, redo) };
    let step = from.pop().ok_or(if forward {
        "Không có gì để làm lại."
    } else {
        "Không có gì để hoàn tác."
    })?;
    let d = &mut s.project.draft;
    to.push(Step {
        label: step.label.clone(),
        spec: std::mem::replace(&mut d.spec, step.spec),
        locks: std::mem::replace(&mut d.locks, step.locks),
        parent: std::mem::replace(&mut d.parent, step.parent),
    });
    Ok(step.label)
}
