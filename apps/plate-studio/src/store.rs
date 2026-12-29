//! What the data folder holds: plate projects, LightDock projects, digits and declared models, the
//! traces played back on them, and the lock that keeps a second program from writing the same files.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use serde_json::Value;

use crate::approval::{Approvals, State, Trail};
use crate::digits::DigitFile;
use crate::docks::DockFile;
use crate::evaluate::review;
use crate::feed::Feed;
use crate::halves::{self, Run};
use crate::model::{Locks, PlateSpec, sha256_hex};
use crate::models::ModelFile;
use crate::origins::{self, Origins, values};
use crate::project::{Draft, Project};
use crate::proposal::{Proposals, PutForward};
pub use crate::shelf::{Act, Barred, Disk, Entry, Outside, PAGE, RealDisk, StoreError};
use crate::shelf::{Kept, Mark, Part, Shelf};
use crate::source::Drawings;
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
    /// Where its figures came from. What a page says here is not listened to, see [`set_draft`].
    #[serde(default, with = "origins::letters")]
    pub origins: Origins,
}

/// Which shape of file the history is in: 2 since a project keeps its [`Trail`]. A program from
/// before that knows no such mark, and refuses the file rather than write it back without what was
/// approved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape;

impl Shape {
    const NOW: u32 = 2;
}

impl Serialize for Shape {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u32(Shape::NOW)
    }
}

impl<'d> Deserialize<'d> for Shape {
    fn deserialize<D: Deserializer<'d>>(d: D) -> Result<Shape, D::Error> {
        match u32::deserialize(d)? {
            1..=Shape::NOW => Ok(Shape),
            _ => Err(D::Error::custom("tệp của một bản Plate Studio mới hơn")),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct History {
    #[serde(default)]
    pub format: Shape,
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
    /// Where its figures come from and who said yes to them. Files from before this was kept say
    /// nothing of either.
    #[serde(default)]
    pub trail: Trail,
}

impl Stored {
    /// `project` before it is stored.
    fn new(project: Project, trail: Trail) -> Stored {
        Stored {
            id: String::new(),
            version: 0,
            saved_at: String::new(),
            project,
            history: History::default(),
            log: Vec::new(),
            trail: Trail {
                design_version: 1,
                ..trail
            },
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

    fn settled(&mut self, before: &Stored, version: u64) {
        let design = |s: &Stored| (s.project.draft.spec.clone(), s.trail.source.clone());
        if design(self) != design(before) {
            self.trail.design_version = version;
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
    /// How the draft stands with its approval, where the file can be opened.
    pub approval: Option<State>,
    /// Why the file cannot be opened, where it cannot. It is left as it is.
    pub problem: Option<String>,
}

pub struct Store {
    projects: Shelf<Stored>,
    pub docks: Shelf<DockFile>,
    pub traces: Traces,
    pub digits: Shelf<DigitFile>,
    pub models: Shelf<ModelFile>,
    pub segment_traces: Traces<morph_one::trace::Trace>,
    /// Where every change is told.
    pub feed: Arc<Feed>,
    pub approvals: Approvals,
    pub drawings: Drawings,
    proposals: Part,
    /// The folder it keeps.
    dir: PathBuf,
    /// Which folder this is, told without its name.
    place: String,
    /// Held open while the app runs, so that a second one does not write the same files.
    _lock: File,
}

/// A code for the folder `dir`, whichever way its path is written. It is made from the path alone:
/// programs that see the disk differently, as Windows has it for an application of its Store, can
/// find two folders under one path, and both have this code. [`crate::feed::Feed::run`] tells
/// whether two programs work in one store.
pub fn place(dir: &Path) -> String {
    let full = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    // Its own bytes: two names that are no text may read the same.
    sha256_hex(full.as_os_str().as_encoded_bytes())[..16].to_string()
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
        // What runs before this one left half written, first of all.
        halves::tidy(dir);
        let run = Arc::new(Run::begin(dir)?);
        let disk: Arc<dyn Disk> = Arc::from(disk);
        let feed = Arc::new(Feed::new()?);
        let place = place(dir);
        let part = |name: &str| Part {
            dir: dir.join(name),
            disk: Arc::clone(&disk),
            feed: Arc::clone(&feed),
            run: Arc::clone(&run),
        };
        Ok(Store {
            approvals: Approvals::new(dir.to_path_buf(), &place),
            drawings: Drawings::new(part("images")),
            projects: Shelf::open(part("projects"))?,
            docks: Shelf::open(part("docks"))?,
            traces: Traces::open(part("traces"))?,
            digits: Shelf::open(part("digits"))?,
            models: Shelf::open(part("models"))?,
            segment_traces: Traces::open(part("segment-traces"))?,
            proposals: part("proposals"),
            feed,
            dir: std::path::absolute(dir)?,
            place,
            _lock: lock,
        })
    }

    /// The folder it keeps.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The proposals of one kind of project, as they were left.
    pub fn proposals<P: PutForward>(&self) -> Proposals<P> {
        Proposals::open(self.proposals.clone())
    }

    /// The code of the folder it keeps, as [`place`] makes it.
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
                approval: Some(self.approvals.standing(&s, None).state),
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
                approval: None,
                problem: Some(e.to_string()),
            },
        };
        let mut out: Vec<Listed> = self.projects.all()?.into_iter().map(one).collect();
        out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then(a.name.cmp(&b.name)));
        Ok(out)
    }

    /// Stores `project` as a new one, under a numbered name where its own is taken, with what is
    /// known of its figures.
    pub fn create(&self, project: Project, trail: Trail, act: &Act) -> Result<Stored, StoreError> {
        self.projects.create(Stored::new(project, trail), act)
    }

    /// Stores `project` as a new one, or gives back the one that has its name.
    pub fn create_named(
        &self,
        project: Project,
        trail: Trail,
        act: &Act,
    ) -> Result<Result<Stored, Stored>, StoreError> {
        self.projects.create_named(Stored::new(project, trail), act)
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

/// Puts `draft` and `history` in place of the stored ones. Revisions are not the page's to change,
/// and neither is where a figure came from: that is worked out here.
pub fn set_draft(s: &mut Stored, draft: Draft, mut history: History) -> Result<(), String> {
    if let Some(p) = s.project.draft_problems(&draft).into_iter().next() {
        return Err(p);
    }
    for steps in [&mut history.undo, &mut history.redo] {
        let extra = steps.len().saturating_sub(MAX_HISTORY);
        steps.drain(..extra);
    }
    let origins = traced(s, &draft, &mut history);
    s.trail.field_origins = origins;
    s.project.draft = draft;
    s.history = history;
    Ok(())
}

/// One state of a draft on the way from its first to its last.
struct Place<'a> {
    spec: &'a PlateSpec,
    parent: Option<&'a str>,
}

/// Every state of a draft and its history, the first first.
fn places<'a>(draft: &'a Draft, history: &'a History) -> Vec<Place<'a>> {
    let step = |s: &'a Step| Place {
        spec: &s.spec,
        parent: s.parent.as_deref(),
    };
    let now = Place {
        spec: &draft.spec,
        parent: draft.parent.as_deref(),
    };
    let undo = history.undo.iter().map(step);
    let redo = history.redo.iter().rev().map(step);
    undo.chain([now]).chain(redo).collect()
}

/// Works out the origins of each step of `history` and gives those of `draft`, which are to follow
/// what `s` holds. A state that was there keeps the origins it had; from the first new one on, what
/// differs from the state before was entered by hand.
fn traced(s: &Stored, draft: &Draft, history: &mut History) -> Origins {
    let same = |a: &Place, b: &Place| values(a.spec) == values(b.spec) && a.parent == b.parent;
    let (old, new) = (places(&s.project.draft, &s.history), places(draft, history));
    let undo = s.history.undo.iter().map(|x| x.origins);
    let redo = s.history.redo.iter().rev().map(|x| x.origins);
    let had: Vec<Origins> = undo.chain([s.trail.field_origins]).chain(redo).collect();
    let run = |from: usize| {
        let pairs = old[from..].iter().zip(&new);
        pairs.take_while(|(a, b)| same(a, b)).count()
    };
    // The list begins where it did, or further on where it is full and its oldest steps went.
    let far = if history.undo.len() < MAX_HISTORY {
        0
    } else {
        old.len() - 1
    };
    let from = (0..=far).rev().max_by_key(|from| run(*from));
    let from = from.unwrap_or_default();
    let mut out: Vec<Origins> = had[from..from + run(from)].to_vec();
    for k in out.len()..new.len() {
        let now = &new[k];
        let saved = now.parent.and_then(|r| s.project.revision(r));
        let saved = saved.map(|r| (&r.spec, Approvals::origins(s, Some(&r.id))));
        let (was, had) = match (k.checked_sub(1), saved) {
            // Back to a revision, or on from one it did not rest on before.
            (_, Some((spec, o))) if values(spec) == values(now.spec) => (spec, o),
            (Some(p), Some((spec, o))) if new[p].parent != now.parent => (spec, o),
            (Some(p), _) => (new[p].spec, out[p]),
            (None, _) => (&s.project.draft.spec, s.trail.field_origins),
        };
        out.push(had.after(was, now.spec, &[]));
    }
    let undone = history.undo.len();
    for (step, o) in history.undo.iter_mut().zip(&out) {
        step.origins = *o;
    }
    for (step, o) in history.redo.iter_mut().rev().zip(&out[undone + 1..]) {
        step.origins = *o;
    }
    out[undone]
}

/// Takes the draft's place with `spec` and `locks`, whose figures come from `origins`, and keeps the
/// old ones as a step back called `label`.
pub fn step_to(s: &mut Stored, label: &str, spec: PlateSpec, locks: Locks, origins: Origins) {
    let d = &mut s.project.draft;
    s.history.undo.push(Step {
        label: label.into(),
        spec: std::mem::replace(&mut d.spec, spec),
        locks: std::mem::replace(&mut d.locks, locks),
        parent: d.parent.clone(),
        origins: std::mem::replace(&mut s.trail.field_origins, origins),
    });
    let extra = s.history.undo.len().saturating_sub(MAX_HISTORY);
    s.history.undo.drain(..extra);
    s.history.redo.clear();
}

/// Takes `origins` for the figures of the draft as they are: some were given again, at the values
/// they have. A step ahead that keeps such a figure, on the same revision, has it given too.
pub fn given_again(s: &mut Stored, origins: Origins) {
    let d = &s.project.draft;
    let mut news = s.trail.field_origins.unlike(origins);
    let mut was = values(&d.spec);
    for step in s.history.redo.iter_mut().rev() {
        if step.parent != d.parent {
            break;
        }
        let is = values(&step.spec);
        for k in 0..is.len() {
            news[k] &= was[k] == is[k];
        }
        step.origins = step.origins.edited(news);
        was = is;
    }
    s.trail.field_origins = origins;
}

/// Goes one step back, or with `forward` one step forward again, and says which.
pub fn walk(s: &mut Stored, forward: bool) -> Result<String, String> {
    let History { undo, redo, .. } = &mut s.history;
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
        origins: std::mem::replace(&mut s.trail.field_origins, step.origins),
    });
    Ok(step.label)
}
