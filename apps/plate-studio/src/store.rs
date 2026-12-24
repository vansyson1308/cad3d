//! What the data folder holds: plate projects, LightDock projects and digits, the traces played
//! back on them, and the lock that keeps a second program from writing the same files.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::digits::DigitFile;
use crate::docks::DockFile;
use crate::evaluate::review;
use crate::feed::Feed;
use crate::model::{Locks, PlateSpec, sha256_hex};
use crate::project::{Draft, Project};
use crate::proposal::{Proposals, PutForward};
pub use crate::shelf::{Act, Barred, Disk, Entry, PAGE, RealDisk, StoreError};
use crate::shelf::{Kept, Mark, Shelf};
use crate::traces::Traces;

/// How many steps back, and as many forward, a project remembers.
pub const MAX_HISTORY: usize = 100;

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
    /// `project` before it is stored.
    fn new(project: Project) -> Stored {
        Stored {
            id: String::new(),
            version: 0,
            saved_at: String::new(),
            project,
            history: History::default(),
            log: Vec::new(),
        }
    }
}

impl Kept for Stored {
    const PREFIX: &'static str = "p-";
    const KIND: &'static str = "project";

    fn read(bytes: &[u8]) -> Result<Stored, String> {
        // The project goes through the same door as an imported file.
        let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let inner = value.get("project").map(Value::to_string);
        let inner = inner.ok_or("Thiếu phần dự án.")?;
        Project::from_json(inner.as_bytes()).map_err(|e| e.to_string())?;
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }

    fn text(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(self).expect("a project is JSON")
    }

    fn mark(&mut self) -> Mark<'_> {
        Mark {
            id: &mut self.id,
            version: &mut self.version,
            saved_at: &mut self.saved_at,
            log: &mut self.log,
            name: &mut self.project.name,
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

pub struct Store {
    projects: Shelf<Stored>,
    pub docks: Shelf<DockFile>,
    pub traces: Traces,
    pub digits: Shelf<DigitFile>,
    pub segment_traces: Traces<morph_one::trace::Trace>,
    /// Where every change is told.
    pub feed: Arc<Feed>,
    disk: Arc<dyn Disk>,
    /// The folder it keeps.
    dir: PathBuf,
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

impl Store {
    /// Opens `dir`, making it where it is missing.
    pub fn open(dir: &Path, disk: Box<dyn Disk>) -> io::Result<Store> {
        fs::create_dir_all(dir)?;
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
        let disk: Arc<dyn Disk> = Arc::from(disk);
        let feed = Arc::new(Feed::new());
        Ok(Store {
            projects: Shelf::open(dir.join("projects"), Arc::clone(&disk), Arc::clone(&feed))?,
            docks: Shelf::open(dir.join("docks"), Arc::clone(&disk), Arc::clone(&feed))?,
            traces: Traces::open(dir.join("traces"), Arc::clone(&disk), Arc::clone(&feed))?,
            digits: Shelf::open(dir.join("digits"), Arc::clone(&disk), Arc::clone(&feed))?,
            segment_traces: Traces::open(
                dir.join("segment-traces"),
                Arc::clone(&disk),
                Arc::clone(&feed),
            )?,
            feed,
            disk,
            dir: std::path::absolute(dir)?,
            place: place(dir),
            _lock: lock,
        })
    }

    /// The folder it keeps.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The proposals of one kind of project, as they were left.
    pub fn proposals<P: PutForward>(&self) -> Proposals<P> {
        Proposals::open(&self.dir.join("proposals"), Arc::clone(&self.disk))
    }

    /// The code of the folder it keeps, the same for every program that opens it.
    pub fn place(&self) -> &str {
        &self.place
    }

    pub fn load(&self, id: &str) -> Result<Stored, StoreError> {
        self.projects.load(id)
    }

    /// Project `id`, if `version` is its latest.
    pub fn seen(&self, id: &str, version: u64) -> Result<Stored, StoreError> {
        self.projects.seen(id, version)
    }

    pub fn list(&self) -> Result<Vec<Listed>, StoreError> {
        let one = |(id, kept): (String, Result<Stored, StoreError>)| match kept {
            Ok(s) => Listed {
                id,
                version: s.version,
                saved_at: s.saved_at,
                revisions: s.project.revisions.len(),
                passes: review(&s.project.draft.spec).passes(),
                name: s.project.name,
                problem: None,
            },
            Err(e) => Listed {
                name: id.clone(),
                id,
                version: 0,
                saved_at: String::new(),
                revisions: 0,
                passes: false,
                problem: Some(e.to_string()),
            },
        };
        let mut out: Vec<Listed> = self.projects.all()?.into_iter().map(one).collect();
        out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then(a.name.cmp(&b.name)));
        Ok(out)
    }

    /// Stores `project` as a new one, under a numbered name where its own is taken.
    pub fn create(&self, project: Project, act: &Act) -> Result<Stored, StoreError> {
        self.projects.create(Stored::new(project), act)
    }

    /// Stores `project` as a new one, or gives back the one that has its name.
    pub fn create_named(
        &self,
        project: Project,
        act: &Act,
    ) -> Result<Result<Stored, Stored>, StoreError> {
        self.projects.create_named(Stored::new(project), act)
    }

    /// Changes project `id` as `change` says, if the caller has seen its latest version.
    pub fn change(
        &self,
        id: &str,
        version: u64,
        act: &Act,
        change: impl FnOnce(&mut Stored) -> Result<(), StoreError>,
    ) -> Result<Stored, StoreError> {
        self.projects.change(id, version, act, change)
    }

    pub fn name_taken(&self, id: &str, name: &str) -> Result<bool, StoreError> {
        self.projects.name_taken(id, name)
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
