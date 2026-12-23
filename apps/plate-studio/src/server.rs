//! The page and its API on the loopback interface. Every rule that matters is enforced here, not
//! in the page: a request made by hand gets the same answers and the same refusals.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use cad3d_model::picture::Rgb;
use cad3d_model::view::{self, Body, COLORS, Cut, Show, Style, View};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::topo::Brep;

use crate::clock;
use crate::edit::{Set, edited, told};
use crate::evaluate::{Baseline, domain, evaluate, review};
use crate::http::{Door, Fault, Head, Line};
use crate::jobs::{Busy, Queue};
use crate::kernel::{Failure, Kernel, build, checked_solid};
use crate::model::{Locks, Pattern, Plate, PlateSpec, SCHEMA_VERSION, content_hash, sample_spec};
use crate::package::{PackageError, file_stem, package, review_revision};
use crate::project::{Draft, Invalid, Project, checked_name, one_line};
use crate::sheet::{self, About, NOT_CHECKED};
use crate::store::{Act, History, PAGE, Store, StoreError, Stored, set_draft, step_to, walk};

/// What this program says it is, to another that finds its address.
pub const PROGRAM: &str = "plate-studio";
/// Which requests it knows. A program built with it asks only an owner that answers with this.
pub const API: u32 = 2;
/// The largest request the server reads.
const MAX_BODY: usize = 16 * 1024 * 1024;
/// The most exports a project remembers.
const MAX_EXPORTS: usize = 200;

/// The page's files, built into the program.
const ASSETS: [(&str, &str, &str); 11] = [
    ("index.html", "text/html", include_str!("../web/index.html")),
    ("app.css", "text/css", include_str!("../web/app.css")),
    ("icon.svg", "image/svg+xml", include_str!("../web/icon.svg")),
    ("app.js", "text/javascript", include_str!("../web/app.js")),
    ("api.js", "text/javascript", include_str!("../web/api.js")),
    ("dom.js", "text/javascript", include_str!("../web/dom.js")),
    (
        "number.js",
        "text/javascript",
        include_str!("../web/number.js"),
    ),
    ("plan.js", "text/javascript", include_str!("../web/plan.js")),
    (
        "solid.js",
        "text/javascript",
        include_str!("../web/solid.js"),
    ),
    (
        "panels.js",
        "text/javascript",
        include_str!("../web/panels.js"),
    ),
    (
        "session.js",
        "text/javascript",
        include_str!("../web/session.js"),
    ),
];

pub struct App {
    pub store: Store,
    pub queue: Queue,
    /// Where the page's files are read from while they are being worked on.
    pub web: Option<PathBuf>,
}

pub struct Reply {
    pub status: u16,
    pub kind: String,
    pub body: Vec<u8>,
    pub headers: Vec<(&'static str, String)>,
}

impl Reply {
    fn json(status: u16, value: &impl Serialize) -> Reply {
        Reply {
            status,
            kind: "application/json".into(),
            body: serde_json::to_vec(value).expect("an answer is JSON"),
            headers: Vec::new(),
        }
    }

    fn file(kind: &str, name: &str, body: Vec<u8>) -> Reply {
        Reply {
            status: 200,
            kind: kind.into(),
            body,
            headers: vec![(
                "Content-Disposition",
                format!("attachment; filename=\"{name}\""),
            )],
        }
    }
}

/// A refusal: a status, a code for the page and words for the user.
pub struct Refusal {
    status: u16,
    code: &'static str,
    message: String,
    more: Value,
}

fn refuse(status: u16, code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal {
        status,
        code,
        message: message.into(),
        more: Value::Null,
    }
}

type Answered = Result<Reply, Refusal>;

impl From<Refusal> for Reply {
    fn from(r: Refusal) -> Reply {
        let mut error = json!({ "code": r.code, "message": r.message });
        if let (Value::Object(e), Value::Object(more)) = (&mut error, r.more) {
            e.extend(more);
        }
        Reply::json(r.status, &json!({ "error": error }))
    }
}

impl From<StoreError> for Refusal {
    fn from(e: StoreError) -> Refusal {
        let message = e.to_string();
        match e {
            StoreError::NotFound => refuse(404, "notFound", message),
            StoreError::Conflict { current, last } => Refusal {
                more: json!({ "current": current, "last": last }),
                ..refuse(409, "conflict", message)
            },
            StoreError::Damaged(_) => refuse(422, "damaged", message),
            StoreError::Refused(_) => refuse(422, "refused", message),
            StoreError::Io(io) => match io.kind() {
                std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
                    refuse(507, "diskFull", message)
                }
                _ => refuse(500, "disk", message),
            },
        }
    }
}

impl From<Busy> for Refusal {
    fn from(_: Busy) -> Refusal {
        refuse(
            503,
            "busy",
            "Hàng đợi dựng khối đã đầy. Thử lại sau giây lát.",
        )
    }
}

impl From<Failure> for Refusal {
    fn from(e: Failure) -> Refusal {
        let message = e.to_string();
        match e {
            Failure::Canceled => refuse(409, "superseded", message),
            Failure::Kernel { stage, .. } | Failure::Mismatch { stage, .. } => Refusal {
                more: json!({ "stage": stage }),
                ..refuse(422, "buildFailed", message)
            },
        }
    }
}

impl From<PackageError> for Refusal {
    fn from(e: PackageError) -> Refusal {
        let message = e.to_string();
        match e {
            PackageError::NoRevision(_) => refuse(404, "notFound", message),
            PackageError::Altered(_) => refuse(422, "altered", message),
            PackageError::Blocked(findings) => Refusal {
                more: json!({ "findings": findings }),
                ..refuse(422, "blocked", message)
            },
            PackageError::Kernel(Failure::Canceled) => refuse(409, "superseded", message),
            PackageError::Kernel(_) => refuse(422, "buildFailed", message),
            PackageError::Archive(_) => refuse(500, "archive", message),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EvaluateBody {
    request_id: u64,
    spec: PlateSpec,
    locks: Locks,
    baseline: Option<Baseline>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BuildBody {
    request_id: u64,
    /// The page that asks: its newer request takes the place of its older one.
    lane: String,
    spec: PlateSpec,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateBody {
    kind: String,
    name: Option<String>,
    /// Figures to start with in place of the kind's own.
    #[serde(default)]
    set: Set,
    #[serde(default)]
    by: Option<String>,
}

/// A change by name: what is not named stays as it is.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EditBody {
    version: u64,
    #[serde(default)]
    set: Set,
    /// The revision to go on from, before `set` is done.
    #[serde(default)]
    from: Option<String>,
    /// The revision to compare with.
    #[serde(default)]
    baseline: Option<String>,
    #[serde(default)]
    note: Option<String>,
    /// What to call the step.
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    by: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StepBody {
    version: u64,
    /// Forward again rather than back.
    #[serde(default)]
    forward: bool,
    #[serde(default)]
    by: Option<String>,
}

/// Which plate of a project a question is about: the draft or a revision, with figures tried in
/// place of its own. Nothing of it is kept.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WhichBody {
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    set: Set,
    #[serde(default)]
    baseline: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewBody {
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    set: Set,
    /// One picture each. None: one sheet of four.
    #[serde(default)]
    views: Vec<View>,
    #[serde(default)]
    cut: Option<Cut>,
    #[serde(default = "yes")]
    hidden: bool,
    #[serde(default = "wide")]
    width: usize,
    #[serde(default = "high")]
    height: usize,
}

fn yes() -> bool {
    true
}
fn wide() -> usize {
    1000
}
fn high() -> usize {
    760
}

/// The most pictures one request makes.
const MAX_VIEWS: usize = 9;
const PLATE_COLOR: Rgb = COLORS[0];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DraftBody {
    version: u64,
    draft: Draft,
    history: History,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RevisionBody {
    version: u64,
    /// The draft and its steps as the page holds them; without them, as stored.
    #[serde(default)]
    bench: Option<Bench>,
    name: String,
    /// The code of the content the user was looking at.
    content_hash: String,
    #[serde(default)]
    by: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Bench {
    draft: Draft,
    history: History,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RenameBody {
    version: u64,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportBody {
    version: u64,
    revision: String,
    content_hash: String,
    #[serde(default)]
    by: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DraftOnly {
    draft: Draft,
}

fn parse<T: DeserializeOwned>(body: &[u8]) -> Result<T, Refusal> {
    serde_json::from_slice(body).map_err(|e| {
        refuse(
            400,
            "badRequest",
            format!("Dữ liệu gửi lên không hợp lệ: {e}."),
        )
    })
}

/// A plate to start a new project from. Its rules are marked as samples.
fn starting_spec() -> PlateSpec {
    let pattern = |pitch_x, pitch_y, diameter| Pattern {
        pitch_x,
        pitch_y,
        diameter,
        center_x: 0.0,
        center_y: 0.0,
        rotation: 0,
    };
    PlateSpec {
        plate: Plate {
            width: 160.0,
            height: 100.0,
            thickness: 10.0,
        },
        a: pattern(120.0, 60.0, 9.0),
        b: pattern(60.0, 30.0, 7.0),
        rules: sample_spec().rules,
    }
}

fn base64(bytes: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = c
            .iter()
            .fold(0u32, |n, &b| n << 8 | u32::from(b))
            .wrapping_shl(8 * (3 - c.len() as u32));
        for k in 0..4 {
            out.push(if k <= c.len() {
                SET[(n >> (18 - 6 * k) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

/// A picture as an answer carries it.
fn picture(view: &str, s: &view::Shot) -> Value {
    json!({
        "view": view,
        "width": s.width,
        "height": s.height,
        "pixelsPerMm": s.scale,
        "notes": s.notes,
        "png": base64(&s.png),
    })
}

/// A stored project as the page takes it, with what each revision's review says now.
fn shown(s: &Stored) -> Value {
    let states: Vec<Value> = s
        .project
        .revisions
        .iter()
        .map(|r| {
            let e = review_revision(&s.project, r);
            json!({ "id": r.id, "passes": e.passes(), "blocking": e.blocking().count() })
        })
        .collect();
    json!({
        "id": s.id,
        "version": s.version,
        "savedAt": s.saved_at,
        "project": s.project,
        "history": s.history,
        "log": s.log,
        "revisionStates": states,
    })
}

/// Who a request says it is from, in a form fit to be listed.
fn who(by: Option<String>) -> String {
    let name: String = one_line(&by.unwrap_or_default()).chars().take(60).collect();
    if name.is_empty() { PAGE.into() } else { name }
}

/// What the page did to the draft of `s`, from what it sends.
fn drafted(s: &Stored, draft: &Draft, history: &History) -> String {
    let (was, is) = (&s.project.draft, draft);
    let (undo, redo) = (history.undo.last(), history.redo.last());
    if (&was.spec, &was.locks) == (&is.spec, &is.locks) {
        return match () {
            () if was.note != is.note => "Ghi chú".into(),
            () if was.baseline != is.baseline => {
                format!(
                    "So với {}",
                    is.baseline.as_deref().unwrap_or("không mốc nào")
                )
            }
            () => "Sửa bản nháp".into(),
        };
    }
    match (undo, redo) {
        (_, Some(r)) if history.redo.len() > s.history.redo.len() => {
            format!("Hoàn tác: {}", r.label)
        }
        (Some(u), _)
            if history.redo.len() < s.history.redo.len()
                && s.history.redo.last().is_some_and(|r| r.label == u.label) =>
        {
            format!("Làm lại: {}", u.label)
        }
        (Some(u), _) => u.label.clone(),
        _ => "Sửa bản nháp".into(),
    }
}

fn invalid(e: &Invalid) -> Refusal {
    let code = match e {
        Invalid::Malformed(_) => "malformed",
        Invalid::Newer(_) => "newerSchema",
        Invalid::Inconsistent(_) => "inconsistent",
    };
    refuse(422, code, e.to_string())
}

impl App {
    pub fn new(store: Store, kernel: Arc<dyn Kernel>, web: Option<PathBuf>) -> App {
        App {
            store,
            queue: Queue::new(kernel),
            web,
        }
    }

    /// Puts the sample project in an empty store.
    pub fn start(&self) -> Result<(), StoreError> {
        if self.store.list()?.is_empty() {
            self.store
                .create(Project::sample(), &Act::new(PROGRAM, "Tạo dự án mẫu"))?;
        }
        Ok(())
    }

    /// Answers one request to the API or for a file of the page.
    pub fn answer(&self, method: &str, path: &str, body: &[u8]) -> Reply {
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        let done = match (method, parts.as_slice()) {
            ("GET", ["api", "meta"]) => Ok(self.meta()),
            ("POST", ["api", "evaluate"]) => self.evaluate(body),
            ("POST", ["api", "build"]) => self.build(body),
            ("GET", ["api", "projects"]) => self.list(),
            ("POST", ["api", "projects"]) => self.create(body),
            ("POST", ["api", "projects", "import"]) => self.import(body),
            ("GET", ["api", "projects", id]) => self.open(id),
            ("PUT", ["api", "projects", id, "draft"]) => self.save_draft(id, body),
            ("POST", ["api", "projects", id, "edit"]) => self.edit(id, body),
            ("POST", ["api", "projects", id, "step"]) => self.step(id, body),
            ("POST", ["api", "projects", id, "evaluate"]) => self.evaluate_one(id, body),
            ("POST", ["api", "projects", id, "preview"]) => self.preview(id, body),
            ("PUT", ["api", "projects", id, "name"]) => self.rename(id, body),
            ("POST", ["api", "projects", id, "duplicate"]) => self.duplicate(id),
            ("POST", ["api", "projects", id, "revisions"]) => self.save_revision(id, body),
            ("POST", ["api", "projects", id, "export"]) => self.export(id, body),
            ("POST", ["api", "projects", id, "report"]) => self.report(id, body),
            ("POST", ["api", "projects", id, "file"]) => self.file(id, body),
            (_, ["api", ..]) => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
            ("GET", [""]) => self.asset("index.html"),
            ("GET", [name]) => self.asset(name),
            _ => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
        };
        done.unwrap_or_else(Reply::from)
    }

    fn asset(&self, name: &str) -> Answered {
        let (_, kind, text) = ASSETS
            .iter()
            .find(|a| a.0 == name)
            .ok_or_else(|| refuse(404, "notFound", "Không có tệp này."))?;
        let body = match &self.web {
            Some(dir) => std::fs::read(dir.join(name))
                .map_err(|e| refuse(500, "disk", format!("Không đọc được {name}: {e}")))?,
            None => text.as_bytes().to_vec(),
        };
        Ok(Reply {
            status: 200,
            kind: format!("{kind}; charset=utf-8"),
            body,
            headers: Vec::new(),
        })
    }

    fn meta(&self) -> Reply {
        let range = |(lo, hi): (f64, f64)| json!([lo, hi]);
        Reply::json(
            200,
            &json!({
                "program": PROGRAM,
                "api": API,
                "place": self.store.place(),
                "app": env!("CARGO_PKG_VERSION"),
                "schemaVersion": SCHEMA_VERSION,
                "kernel": { "version": springrep::VERSION, "source": springrep::SOURCE },
                "limits": {
                    "plate": range(domain::PLATE),
                    "thickness": range(domain::THICKNESS),
                    "pitch": range(domain::PITCH),
                    "diameter": range(domain::DIAMETER),
                    "center": range(domain::CENTER),
                    "gap": range(domain::GAP),
                    "name": domain::NAME,
                    "source": domain::SOURCE,
                    "note": domain::NOTE,
                },
                "notChecked": NOT_CHECKED,
            }),
        )
    }

    fn evaluate(&self, body: &[u8]) -> Answered {
        let b: EvaluateBody = parse(body)?;
        let e = evaluate(&b.spec, &b.locks, b.baseline.as_ref());
        Ok(Reply::json(
            200,
            &json!({ "requestId": b.request_id, "evaluation": e }),
        ))
    }

    fn build(&self, body: &[u8]) -> Answered {
        let b: BuildBody = parse(body)?;
        if b.lane.is_empty() || b.lane.len() > 64 {
            return Err(refuse(400, "badRequest", "Thiếu mã cửa sổ."));
        }
        let e = review(&b.spec);
        if !(e.input_ok && e.shape_ok) {
            return Err(refuse(
                422,
                "noShape",
                "Bố trí lỗ hiện tại không tạo thành một khối hợp lệ nên không dựng.",
            ));
        }
        let spec = b.spec.clone();
        let built = self
            .queue
            .submit(Some(&b.lane), move |k, ctx| {
                build(k, ctx, &spec, "xem-truoc")
            })?
            .wait()?;
        Ok(Reply::json(
            200,
            &json!({
                "requestId": b.request_id,
                "contentHash": e.content_hash,
                "solid": built.solid,
                "readBack": built.step_read_back,
                "stepBytes": built.step.len(),
                "faces": built.shown.faces,
                "triangles": built.shown.triangles,
                "glb": base64(&built.shown.glb),
                "timings": built.timings,
            }),
        ))
    }

    fn list(&self) -> Answered {
        Ok(Reply::json(200, &json!({ "projects": self.store.list()? })))
    }

    fn create(&self, body: &[u8]) -> Answered {
        let b: CreateBody = parse(body)?;
        let mut project = match b.kind.as_str() {
            "sample" => Project::sample(),
            "blank" => Project::new("Dự án mới", starting_spec()),
            _ => return Err(refuse(400, "badRequest", "Không rõ loại dự án cần tạo.")),
        };
        if let Some(name) = b.name {
            project.name = checked_name(&name).map_err(|m| refuse(422, "refused", m))?;
        }
        if !b.set.is_empty() {
            let d = &mut project.draft;
            (d.spec, d.locks) =
                edited(&d.spec, &d.locks, &b.set).map_err(|m| refuse(422, "refused", m))?;
        }
        let act = Act::new(&who(b.by), format!("Tạo dự án “{}”", project.name));
        self.with_review(201, &self.store.create(project, &act)?)
    }

    fn import(&self, body: &[u8]) -> Answered {
        let project = Project::from_json(body).map_err(|e| invalid(&e))?;
        let act = Act::new(PAGE, "Mở từ tệp");
        Ok(Reply::json(201, &shown(&self.store.create(project, &act)?)))
    }

    fn open(&self, id: &str) -> Answered {
        Ok(Reply::json(200, &shown(&self.store.load(id)?)))
    }

    fn save_draft(&self, id: &str, body: &[u8]) -> Answered {
        let b: DraftBody = parse(body)?;
        let act = Act {
            joins: true,
            ..Act::new(PAGE, drafted(&self.store.load(id)?, &b.draft, &b.history))
        };
        let s = self
            .store
            .change(id, b.version, &act, |s| set_draft(s, b.draft, b.history))?;
        Ok(Reply::json(
            200,
            &json!({ "version": s.version, "savedAt": s.saved_at }),
        ))
    }

    fn edit(&self, id: &str, body: &[u8]) -> Answered {
        let b: EditBody = parse(body)?;
        let mut parts = Vec::new();
        parts.extend(b.from.as_ref().map(|r| format!("Sửa tiếp từ {r}")));
        parts.extend((!b.set.is_empty()).then(|| told(&b.set)));
        parts.extend(b.baseline.as_ref().map(|r| format!("So với {r}")));
        parts.extend(b.note.as_ref().map(|_| "Ghi chú".to_string()));
        if parts.is_empty() {
            return Err(refuse(400, "badRequest", "Không có gì để sửa."));
        }
        let label = b.label.as_deref().map(one_line).filter(|l| !l.is_empty());
        let label: String = label
            .unwrap_or_else(|| parts.join("; "))
            .chars()
            .take(160)
            .collect();
        let act = Act::new(&who(b.by), label.clone());
        let s = self.store.change(id, b.version, &act, |s| {
            let mut to = s.project.draft.clone();
            if let Some(from) = &b.from {
                let r = s.project.revision(from);
                let r = r.ok_or_else(|| format!("Không có mốc {from}."))?;
                (to.spec, to.locks) = (r.spec.clone(), r.locks.clone());
                to.parent = Some(r.id.clone());
            }
            (to.spec, to.locks) = edited(&to.spec, &to.locks, &b.set)?;
            to.baseline = b.baseline.or(to.baseline);
            to.note = b.note.unwrap_or(to.note);
            if let Some(p) = s.project.draft_problems(&to).into_iter().next() {
                return Err(p);
            }
            let d = &s.project.draft;
            if (&to.spec, &to.locks, &to.parent) != (&d.spec, &d.locks, &d.parent) {
                step_to(s, &label, to.spec.clone(), to.locks.clone());
            }
            s.project.draft = to;
            Ok(())
        })?;
        self.with_review(200, &s)
    }

    fn step(&self, id: &str, body: &[u8]) -> Answered {
        let b: StepBody = parse(body)?;
        let what = {
            let mut s = self.store.load(id)?;
            // Only to say which step it is: what is written comes from the change below.
            let label = walk(&mut s, b.forward).unwrap_or_default();
            let way = if b.forward {
                "Làm lại"
            } else {
                "Hoàn tác"
            };
            format!("{way}: {label}")
        };
        let act = Act::new(&who(b.by), what);
        let s = self
            .store
            .change(id, b.version, &act, |s| walk(s, b.forward).map(|_| ()))?;
        self.with_review(200, &s)
    }

    /// A stored project and the review of its draft.
    fn with_review(&self, status: u16, s: &Stored) -> Answered {
        let d = &s.project.draft;
        let base = s.project.as_baseline(d.baseline.as_deref());
        let mut v = shown(s);
        v["evaluation"] = json!(evaluate(&d.spec, &d.locks, base.as_ref()));
        Ok(Reply::json(status, &v))
    }

    /// The plate a question is about: its name, its figures and its locks.
    fn which(
        &self,
        project: &Project,
        revision: Option<&str>,
        set: &Set,
    ) -> Result<(String, PlateSpec, Locks), Refusal> {
        let (name, spec, locks) = match revision {
            Some(id) => {
                let r = project.revision(id);
                let r = r.ok_or_else(|| refuse(404, "notFound", format!("Không có mốc {id}.")))?;
                (r.id.clone(), &r.spec, &r.locks)
            }
            None => (
                "draft".to_string(),
                &project.draft.spec,
                &project.draft.locks,
            ),
        };
        let (spec, locks) = edited(spec, locks, set).map_err(|m| refuse(422, "refused", m))?;
        Ok((name, spec, locks))
    }

    /// Reviews a project's draft or revision, with figures tried in place of its own.
    fn evaluate_one(&self, id: &str, body: &[u8]) -> Answered {
        let b: WhichBody = parse(body)?;
        let s = self.store.load(id)?;
        let p = &s.project;
        let (name, spec, locks) = self.which(p, b.revision.as_deref(), &b.set)?;
        if let Some(o) = b.baseline.as_deref().filter(|o| p.revision(o).is_none()) {
            return Err(refuse(404, "notFound", format!("Không có mốc {o}.")));
        }
        let own = match b.revision.as_deref().and_then(|r| p.revision(r)) {
            Some(r) => r.baseline.clone(),
            None => p.draft.baseline.clone(),
        };
        let base = p.as_baseline(b.baseline.or(own).as_deref());
        Ok(Reply::json(
            200,
            &json!({
                "id": s.id,
                "version": s.version,
                "of": name,
                "tried": !b.set.is_empty(),
                "spec": spec,
                "locks": locks,
                "comparedWith": base.as_ref().map(|b| &b.label),
                "evaluation": evaluate(&spec, &locks, base.as_ref()),
            }),
        ))
    }

    /// Pictures of a project's plate, of the solid the kernel builds for it now.
    fn preview(&self, id: &str, body: &[u8]) -> Answered {
        let b: PreviewBody = parse(body)?;
        if b.views.len() > MAX_VIEWS {
            return Err(refuse(
                400,
                "badRequest",
                format!("Mỗi lần xem tối đa {MAX_VIEWS} hình."),
            ));
        }
        let s = self.store.load(id)?;
        let (name, spec, _) = self.which(&s.project, b.revision.as_deref(), &b.set)?;
        let e = review(&spec);
        if !(e.input_ok && e.shape_ok) {
            return Err(refuse(
                422,
                "noShape",
                "Bố trí lỗ hiện tại không tạo thành một khối hợp lệ nên không vẽ.",
            ));
        }
        let style = Style {
            width: b.width,
            height: b.height,
            hidden: b.hidden,
        };
        let (views, cut) = (b.views, b.cut);
        let shots = self
            .queue
            .submit(None, move |k, ctx| {
                let solid = checked_solid(k, ctx, &spec)?;
                let fault = |e: springrep::Error| Failure::Kernel {
                    stage: "Vẽ hình",
                    reason: e.to_string(),
                };
                fn body(solid: &Brep) -> Body<'_> {
                    Body {
                        name: "",
                        solid,
                        color: PLATE_COLOR,
                        show: Show::Solid,
                    }
                }
                if views.is_empty() && cut.is_none() {
                    let s = view::sheet(ctx, &[body(&solid)], style).map_err(fault)?;
                    return Ok(vec![("sheet".to_string(), s)]);
                }
                let faced = cut.map(|c| vec![c.axis.faced_by()]).unwrap_or_default();
                let views = if views.is_empty() { faced } else { views };
                views
                    .into_iter()
                    .map(|v| {
                        let left = cut
                            .map(|c| view::cut_away(ctx, &solid, c, v))
                            .transpose()
                            .map_err(fault)?;
                        let bodies = [body(left.as_ref().unwrap_or(&solid))];
                        let s = view::shot(ctx, &bodies, v, cut, style).map_err(fault)?;
                        Ok((v.name().to_string(), s))
                    })
                    .collect()
            })?
            .wait()?;
        let pictures: Vec<Value> = shots.iter().map(|(view, s)| picture(view, s)).collect();
        Ok(Reply::json(
            200,
            &json!({
                "id": s.id,
                "version": s.version,
                "of": name,
                "contentHash": e.content_hash,
                "pictures": pictures,
            }),
        ))
    }

    fn rename(&self, id: &str, body: &[u8]) -> Answered {
        let b: RenameBody = parse(body)?;
        let name = checked_name(&b.name).map_err(|m| refuse(422, "refused", m))?;
        if self.store.name_taken(id, &name)? {
            return Err(refuse(
                409,
                "nameTaken",
                format!("Đã có dự án tên “{name}”. Chọn tên khác."),
            ));
        }
        let act = Act::new(PAGE, format!("Đổi tên thành “{name}”"));
        let s = self.store.change(id, b.version, &act, |s| {
            s.project.name = name;
            Ok(())
        })?;
        Ok(Reply::json(200, &shown(&s)))
    }

    fn duplicate(&self, id: &str) -> Answered {
        let mut p = self.store.load(id)?.project;
        p.exports.clear();
        p.sample = false;
        let act = Act::new(PAGE, format!("Nhân bản từ “{}”", p.name));
        Ok(Reply::json(201, &shown(&self.store.create(p, &act)?)))
    }

    fn save_revision(&self, id: &str, body: &[u8]) -> Answered {
        let b: RevisionBody = parse(body)?;
        let act = Act::new(&who(b.by), format!("Lưu mốc “{}”", one_line(&b.name)));
        let s = self.store.change(id, b.version, &act, |s| {
            let seen = b.bench.as_ref().map_or(&s.project.draft, |b| &b.draft);
            if content_hash(&seen.spec) != b.content_hash {
                return Err(
                    "Số liệu gửi lên khác số liệu đang hiển thị. Hãy soát lại rồi lưu.".into(),
                );
            }
            if let Some(b) = b.bench {
                set_draft(s, b.draft, b.history)?;
            }
            s.project.save_revision(&b.name)?;
            Ok(())
        })?;
        self.with_review(201, &s)
    }

    fn export(&self, id: &str, body: &[u8]) -> Answered {
        let b: ExportBody = parse(body)?;
        let s = self.store.load(id)?;
        if s.version != b.version {
            return Err(s.conflict().into());
        }
        match s.project.revision(&b.revision) {
            Some(r) if r.content_hash != b.content_hash => {
                return Err(refuse(
                    409,
                    "wrongContent",
                    format!("Mã nội dung không phải của mốc {}.", r.id),
                ));
            }
            _ => {}
        }
        let revision_id = b.revision.clone();
        let (project, revision) = (s.project, b.revision);
        // The packaging's own errors travel inside the job's answer.
        let made = self
            .queue
            .submit(None, move |k, ctx| {
                Ok(package(k, ctx, &project, &revision, &clock::now()))
            })?
            .wait()
            .map_err(PackageError::Kernel)??;
        let mut record = Some(made.record);
        let act = Act::new(&who(b.by), format!("Xuất hồ sơ {revision_id}"));
        let kept = self.store.change(id, b.version, &act, |s| {
            s.project.exports.extend(record.take());
            let extra = s.project.exports.len().saturating_sub(MAX_EXPORTS);
            s.project.exports.drain(..extra);
            Ok(())
        });
        let mut reply = Reply::file("application/zip", &made.file_name, made.bytes);
        // The package is good whether or not the disk took the note of it. The page is told.
        reply.headers.push((
            "X-Project-Version",
            kept.map_or_else(|_| "0".into(), |s| s.version.to_string()),
        ));
        reply
            .headers
            .push(("X-Export-Ms", format!("{:.1}", made.milliseconds)));
        Ok(reply)
    }

    /// The fault report of a draft, stored or not: it needs nothing from the disk but the project
    /// the draft belongs to.
    fn report(&self, id: &str, body: &[u8]) -> Answered {
        let b: DraftOnly = parse(body)?;
        let project = self.store.load(id)?.project;
        if let Some(p) = project.draft_problems(&b.draft).into_iter().next() {
            return Err(refuse(422, "refused", p));
        }
        let base = project.as_baseline(b.draft.baseline.as_deref());
        let e = evaluate(&b.draft.spec, &b.draft.locks, base.as_ref());
        if !e.input_ok {
            return Err(refuse(
                422,
                "refused",
                "Có số chưa dùng được nên chưa vẽ được báo cáo. Sửa số đó trước.",
            ));
        }
        if e.passes() {
            return Err(refuse(
                422,
                "noFault",
                "Bản này đạt các ngưỡng đã nhập nên không có lỗi để báo cáo.",
            ));
        }
        let from = match &b.draft.parent {
            Some(p) => format!("Bản nháp, sửa tiếp từ {p}"),
            None => "Bản nháp".to_string(),
        };
        let now = clock::now();
        let svg = sheet::draw(&About {
            project: &project.name,
            state: &from,
            at: &format!("Lập {} UTC", now.replace('T', " ").trim_end_matches('Z')),
            note: &b.draft.note,
            spec: &b.draft.spec,
            evaluation: &e,
            fault: true,
        });
        let name = format!(
            "BAO-CAO-LOI_{}_{}.svg",
            file_stem(&project.name),
            &e.content_hash[..8]
        );
        Ok(Reply::file("image/svg+xml", &name, svg.into_bytes()))
    }

    /// The whole project as a file, with the draft the page holds in place of the stored one: the
    /// way out with one's work when the disk takes no more.
    fn file(&self, id: &str, body: &[u8]) -> Answered {
        let b: DraftOnly = parse(body)?;
        let mut project = self.store.load(id)?.project;
        if let Some(p) = project.draft_problems(&b.draft).into_iter().next() {
            return Err(refuse(422, "refused", p));
        }
        project.draft = b.draft;
        let name = format!("{}.plate.json", file_stem(&project.name));
        Ok(Reply::file(
            "application/json",
            &name,
            project.to_json().into_bytes(),
        ))
    }
}

/// Whether a request comes from this app's own page or a tool on this machine. A page elsewhere
/// can make a browser send requests here; its `Origin`, or the name it used for this machine,
/// gives it away.
fn trusted(r: &Head, port: u16) -> bool {
    let ours = |host: &str| {
        [format!("127.0.0.1:{port}"), format!("localhost:{port}")]
            .iter()
            .any(|o| o == host)
    };
    r.header("Host").is_some_and(ours)
        && r.header("Origin")
            .is_none_or(|o| o.strip_prefix("http://").is_some_and(ours))
}

/// What is refused before a body is read.
fn admit(r: &Head, port: u16) -> Result<(), Refusal> {
    if !trusted(r, port) {
        return Err(refuse(403, "foreign", "Chỉ nhận yêu cầu từ chính máy này."));
    }
    match r.method.as_str() {
        "GET" | "HEAD" => Ok(()),
        "POST" | "PUT" => match r.header("Content-Type") {
            Some(t) if t.starts_with("application/json") => Ok(()),
            _ => Err(refuse(415, "type", "Chỉ nhận dữ liệu JSON.")),
        },
        _ => Err(refuse(405, "method", "Không hỗ trợ thao tác này.")),
    }
}

/// Reads one request and answers it, or gives nothing where nobody is there to answer.
fn read(app: &App, line: &mut Line, port: u16) -> Option<(Reply, bool)> {
    let refused = |f: Fault| match f {
        Fault::Gone => None,
        Fault::Malformed(why) => Some((
            refuse(400, "badRequest", format!("Không đọc được yêu cầu: {why}.")).into(),
            true,
        )),
        Fault::TooLarge => Some((
            refuse(413, "tooLarge", "Dữ liệu gửi lên quá lớn.").into(),
            true,
        )),
    };
    let head = match line.head() {
        Ok(h) => h,
        Err(f) => return refused(f),
    };
    if let Err(r) = admit(&head, port) {
        return Some((r.into(), true));
    }
    let body = match line.body(&head, MAX_BODY) {
        Ok(b) => b,
        Err(f) => return refused(f),
    };
    let send = head.method != "HEAD";
    let method = if send { head.method.as_str() } else { "GET" };
    Some((app.answer(method, &head.path, &body), send))
}

const SECURITY: [(&str, &str); 4] = [
    (
        "Content-Security-Policy",
        "default-src 'self'; img-src 'self' data: blob:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
    ),
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("Cache-Control", "no-store"),
];

/// Serves `app` until the process ends or `door` is shut.
pub fn serve(app: &App, door: &Door) {
    door.each(|mut line| {
        // A fault of the app's own ends one answer, not the workbench.
        let made = catch_unwind(AssertUnwindSafe(|| read(app, &mut line, door.port())));
        let fault = |_| {
            let r = refuse(
                500,
                "internal",
                "Plate Studio gặp lỗi khi trả lời. Thử lại.",
            );
            Some((r.into(), true))
        };
        let Some((reply, send)) = made.unwrap_or_else(fault) else {
            return;
        };
        let mut headers = vec![("Content-Type", reply.kind.as_str())];
        headers.extend(SECURITY);
        headers.extend(reply.headers.iter().map(|(n, v)| (*n, v.as_str())));
        line.answer(reply.status, &headers, &reply.body, send);
    });
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_pads_as_rfc_4648_says() {
        for (from, to) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(from.as_bytes()), to);
        }
    }
}
