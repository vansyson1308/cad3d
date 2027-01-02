//! The page and its API on the loopback interface. Every rule that matters is enforced here, not
//! in the page: a request made by hand gets the same answers and the same refusals.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::Program;
use crate::approval::{Evidence, Trail, contract};
use crate::approve::{Desk, Visit};
use crate::calls::Calls;
use crate::clock;
use crate::desk;
use crate::digit_api::DigitProposal;
use crate::dock_api::DockProposal;
use crate::evaluate::{Baseline, domain, evaluate, input_findings, review};
use crate::exports;
use crate::http::{Door, Fault, Head, Line};
use crate::jobs::{Busy, Queue};
use crate::kernel::{Failure, Kernel, build};
use crate::key::Key;
use crate::model::{
    Locks, Pattern, Plate, PlateSpec, SCHEMA_VERSION, content_hash, sample_spec, sha256_hex,
};
use crate::model_api::{Known, ModelProposal, limits};
use crate::package::{Package, PackageError, approved, file_stem, review_revision};
use crate::path_api::{Scopes, Ways};
use crate::project::{Draft, ExportRecord, Invalid, Project, checked_name, one_line};
use crate::proposal::Proposals;
use crate::scans::Scans;
use crate::sheet::{self, About, NOT_CHECKED};
use crate::store::{Act, History, Outside, PAGE, Store, StoreError, Stored, set_draft};

/// What this program says it is, to another that finds its address.
pub const PROGRAM: &str = "plate-studio";
/// Which requests it knows. A program built with it asks only an owner that answers with this, and
/// one of round 7 may be open while a newer program takes over its folder: so it is raised only
/// where a request that stood before is answered otherwise. What came since is told beside it, as
/// `parametric` in [`App::meta`] tells of declared models.
pub const API: u32 = 7;
/// Where the requests are that only a program with the key may make.
const PROGRAMS: &str = "/api/client/";
/// How long one who asks for changes is kept waiting for the next.
const PATIENCE: Duration = Duration::from_secs(25);
/// The largest request the server reads.
const MAX_BODY: usize = 16 * 1024 * 1024;
/// The most exports a project remembers.
const MAX_EXPORTS: usize = 200;

/// The page's files, built into the program.
const ASSETS: [(&str, &str, &str); 59] = [
    ("index.html", "text/html", include_str!("../web/index.html")),
    ("app.css", "text/css", include_str!("../web/app.css")),
    ("icon.svg", "image/svg+xml", include_str!("../web/icon.svg")),
    (
        "start.js",
        "text/javascript",
        include_str!("../web/start.js"),
    ),
    ("app.js", "text/javascript", include_str!("../web/app.js")),
    ("api.js", "text/javascript", include_str!("../web/api.js")),
    ("dom.js", "text/javascript", include_str!("../web/dom.js")),
    ("live.js", "text/javascript", include_str!("../web/live.js")),
    ("line.js", "text/javascript", include_str!("../web/line.js")),
    (
        "empty.js",
        "text/javascript",
        include_str!("../web/empty.js"),
    ),
    (
        "standing.js",
        "text/javascript",
        include_str!("../web/standing.js"),
    ),
    (
        "handover.js",
        "text/javascript",
        include_str!("../web/handover.js"),
    ),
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
        "stage3d.js",
        "text/javascript",
        include_str!("../web/stage3d.js"),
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
    (
        "approve.html",
        "text/html",
        include_str!("../web/approve.html"),
    ),
    (
        "approve.css",
        "text/css",
        include_str!("../web/approve.css"),
    ),
    (
        "approve.js",
        "text/javascript",
        include_str!("../web/approve.js"),
    ),
    ("dock.html", "text/html", include_str!("../web/dock.html")),
    ("dock.css", "text/css", include_str!("../web/dock.css")),
    ("dock.js", "text/javascript", include_str!("../web/dock.js")),
    (
        "milestones.js",
        "text/javascript",
        include_str!("../web/milestones.js"),
    ),
    (
        "docksession.js",
        "text/javascript",
        include_str!("../web/docksession.js"),
    ),
    (
        "dockpanels.js",
        "text/javascript",
        include_str!("../web/dockpanels.js"),
    ),
    (
        "model3d.js",
        "text/javascript",
        include_str!("../web/model3d.js"),
    ),
    (
        "player.js",
        "text/javascript",
        include_str!("../web/player.js"),
    ),
    (
        "bench.js",
        "text/javascript",
        include_str!("../web/bench.js"),
    ),
    ("digit.html", "text/html", include_str!("../web/digit.html")),
    ("digit.css", "text/css", include_str!("../web/digit.css")),
    (
        "digit.js",
        "text/javascript",
        include_str!("../web/digit.js"),
    ),
    ("bars.js", "text/javascript", include_str!("../web/bars.js")),
    (
        "board.js",
        "text/javascript",
        include_str!("../web/board.js"),
    ),
    ("gaps.js", "text/javascript", include_str!("../web/gaps.js")),
    (
        "present.js",
        "text/javascript",
        include_str!("../web/present.js"),
    ),
    (
        "segplayer.js",
        "text/javascript",
        include_str!("../web/segplayer.js"),
    ),
    ("model.html", "text/html", include_str!("../web/model.html")),
    ("model.css", "text/css", include_str!("../web/model.css")),
    (
        "model.js",
        "text/javascript",
        include_str!("../web/model.js"),
    ),
    (
        "modeltext.js",
        "text/javascript",
        include_str!("../web/modeltext.js"),
    ),
    (
        "modelsession.js",
        "text/javascript",
        include_str!("../web/modelsession.js"),
    ),
    (
        "modeltree.js",
        "text/javascript",
        include_str!("../web/modeltree.js"),
    ),
    (
        "modelstage.js",
        "text/javascript",
        include_str!("../web/modelstage.js"),
    ),
    (
        "modelresults.js",
        "text/javascript",
        include_str!("../web/modelresults.js"),
    ),
    (
        "modelapprove.js",
        "text/javascript",
        include_str!("../web/modelapprove.js"),
    ),
    ("motion.css", "text/css", include_str!("../web/motion.css")),
    (
        "motion.js",
        "text/javascript",
        include_str!("../web/motion.js"),
    ),
    (
        "motionapi.js",
        "text/javascript",
        include_str!("../web/motionapi.js"),
    ),
    (
        "motionpanel.js",
        "text/javascript",
        include_str!("../web/motionpanel.js"),
    ),
    (
        "motionscan.js",
        "text/javascript",
        include_str!("../web/motionscan.js"),
    ),
    (
        "motionstage.js",
        "text/javascript",
        include_str!("../web/motionstage.js"),
    ),
    ("way.js", "text/javascript", include_str!("../web/way.js")),
    (
        "waydraw.js",
        "text/javascript",
        include_str!("../web/waydraw.js"),
    ),
    (
        "waymake.js",
        "text/javascript",
        include_str!("../web/waymake.js"),
    ),
    (
        "waysource.js",
        "text/javascript",
        include_str!("../web/waysource.js"),
    ),
    ("way.css", "text/css", include_str!("../web/way.css")),
    (
        "motiontree.js",
        "text/javascript",
        include_str!("../web/motiontree.js"),
    ),
];

pub struct App {
    pub store: Store,
    pub queue: Queue,
    pub(crate) calls: Calls,
    pub(crate) proposals: Proposals,
    pub(crate) dock_proposals: Proposals<DockProposal>,
    pub(crate) digit_proposals: Proposals<DigitProposal>,
    pub(crate) model_proposals: Proposals<ModelProposal>,
    pub(crate) known_models: Known,
    pub(crate) ways: Ways,
    pub(crate) scopes: Scopes,
    pub(crate) scans: Scans,
    pub(crate) desk: Desk,
    /// What another program shows to be let in.
    pub key: Key,
    /// Where the page's files are read from while they are being worked on.
    pub web: Option<PathBuf>,
    /// Where a package made for the page is kept, besides the download the browser makes of it.
    pub exports: PathBuf,
}

pub struct Reply {
    pub status: u16,
    pub kind: String,
    pub body: Vec<u8>,
    pub headers: Vec<(&'static str, String)>,
}

impl Reply {
    pub(crate) fn json(status: u16, value: &impl Serialize) -> Reply {
        Reply {
            status,
            kind: "application/json".into(),
            body: serde_json::to_vec(value).expect("an answer is JSON"),
            headers: Vec::new(),
        }
    }

    pub(crate) fn file(kind: &str, name: &str, body: Vec<u8>) -> Reply {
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
    pub(crate) status: u16,
    pub(crate) code: &'static str,
    pub(crate) message: String,
    pub(crate) more: Value,
}

pub(crate) fn refuse(status: u16, code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal {
        status,
        code,
        message: message.into(),
        more: Value::Null,
    }
}

pub(crate) type Answered = Result<Reply, Refusal>;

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
            StoreError::Barred(b) => Refusal {
                more: b.more,
                ..refuse(b.status, b.code, message)
            },
            StoreError::Outside(o) => Refusal {
                more: match o {
                    Outside::Changed => json!({ "file": "changed" }),
                    Outside::Missing => json!({ "file": "missing" }),
                    Outside::Unreadable => json!({ "file": "unreadable" }),
                    Outside::Aside(name) => json!({ "file": "aside", "aside": name }),
                },
                ..refuse(409, "changed_outside", message)
            },
            StoreError::Canceled => refuse(409, "superseded", message),
            StoreError::Io(io) => match io.kind() {
                std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
                    refuse(507, "diskFull", message)
                }
                _ => refuse(500, "disk", message),
            },
        }
    }
}

/// The answer to a call that was taken back once it had written.
pub(crate) fn written() -> Refusal {
    Refusal {
        more: json!({ "written": true }),
        ..refuse(
            409,
            "superseded",
            "Thay đổi đã được ghi rồi yêu cầu mới bị rút lại, nên chỉ phần xem lại kết quả bị dừng. Đọc lại dự án để thấy thay đổi đó.",
        )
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
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DraftBody {
    version: u64,
    draft: Draft,
    history: History,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DuplicateBody {
    /// What the copy goes on from in place of the stored draft: the work of a page that fell
    /// behind.
    draft: Option<Draft>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RevisionBody {
    version: u64,
    draft: Draft,
    history: History,
    name: String,
    /// The code of the content the user was looking at.
    content_hash: String,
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
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DraftOnly {
    draft: Draft,
}

pub(crate) fn parse<T: DeserializeOwned>(body: &[u8]) -> Result<T, Refusal> {
    serde_json::from_slice(body).map_err(|e| {
        refuse(
            400,
            "badRequest",
            format!("Dữ liệu gửi lên không hợp lệ: {e}."),
        )
    })
}

/// A plate to start a new project from. Its rules are marked as samples.
pub fn starting_spec() -> PlateSpec {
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

pub(crate) fn base64(bytes: &[u8]) -> String {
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

/// The page, as one who asks.
fn page() -> Program {
    Program {
        name: PAGE.into(),
        job: None,
        call: None,
    }
}

pub(crate) fn invalid(e: &Invalid) -> Refusal {
    let code = match e {
        Invalid::Malformed(_) => "malformed",
        Invalid::Newer(_) => "newerSchema",
        Invalid::Inconsistent(_) => "inconsistent",
    };
    refuse(422, code, e.to_string())
}

impl App {
    pub fn new(store: Store, kernel: Arc<dyn Kernel>, web: Option<PathBuf>, key: Key) -> App {
        App {
            exports: store.dir().join("exports"),
            proposals: store.proposals(),
            dock_proposals: store.proposals(),
            digit_proposals: store.proposals(),
            model_proposals: store.proposals(),
            known_models: Known::default(),
            ways: Ways::default(),
            scopes: Scopes::default(),
            scans: Scans::new(Arc::clone(&kernel)),
            store,
            queue: Queue::new(kernel),
            calls: Calls::default(),
            desk: Desk::default(),
            key,
            web,
        }
    }

    /// A stored project as the page takes it, with what each revision's review says now, where the
    /// figures come from and who approved them.
    pub(crate) fn shown(&self, s: &Stored) -> Value {
        let whole = |v: Value, of: Option<&str>| match (v, self.store.approvals.told_whole(s, of)) {
            (Value::Object(mut v), Value::Object(told)) => {
                v.extend(told);
                Value::Object(v)
            }
            (v, _) => v,
        };
        let revisions = s.project.revisions.iter().map(|r| {
            let e = review_revision(&s.project, r);
            let v = json!({ "id": r.id, "passes": e.passes(), "blocking": e.blocking().count() });
            whole(v, Some(&r.id))
        });
        let v = json!({
            "id": s.id,
            "version": s.version,
            "savedAt": s.saved_at,
            "project": s.project,
            "history": s.history,
            "log": s.log,
            "source": s.trail.source,
            "revisionStates": revisions.collect::<Vec<_>>(),
        });
        whole(v, None)
    }

    /// Answers one request to the API or for a file of the page, or one of the program `who`.
    fn answer(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        who: Option<&Program>,
        visit: &Visit,
    ) -> Reply {
        if let Some(who) = who {
            let rest = path.strip_prefix(PROGRAMS).unwrap_or_default();
            let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
            let done = self.program(method, &parts, body, who, visit);
            return done.unwrap_or_else(Reply::from);
        }
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        let done = match (method, parts.as_slice()) {
            ("GET", ["api", "meta"]) => Ok(self.meta()),
            ("POST", ["api", "evaluate"]) => self.evaluate(body),
            ("POST", ["api", "build"]) => self.build(body),
            ("GET", ["api", "changes", mark]) => Ok(self.changes(mark)),
            ("POST", ["api", "exports", "open"]) => self.open_exports(),
            ("GET", ["api", "projects"]) => self.list(),
            ("POST", ["api", "projects"]) => self.create(body),
            ("POST", ["api", "projects", "import"]) => self.import(body),
            ("GET", ["api", "projects", id]) => self.open(id),
            ("PUT", ["api", "projects", id, "draft"]) => self.save_draft(id, body),
            ("PUT", ["api", "projects", id, "name"]) => self.rename(id, body),
            ("POST", ["api", "projects", id, "duplicate"]) => self.duplicate(id, body),
            ("POST", ["api", "projects", id, "revisions"]) => self.save_revision(id, body),
            ("POST", ["api", "projects", id, "export"]) => self.export(id, body),
            ("POST", ["api", "projects", id, "report"]) => self.report(id, body),
            ("POST", ["api", "projects", id, "file"]) => self.file(id, body),
            ("PUT", ["api", "projects", id, "source"]) => self.link_source(id, body),
            ("POST", ["api", "projects", id, "approval", "sheet"]) => {
                self.approval_sheet(id, body, visit)
            }
            ("POST", ["api", "projects", id, "approval"]) => self.approve(id, body, visit),
            ("GET", ["api", "images", sha256]) => self.image(sha256),
            (_, ["api", "docks", rest @ ..]) => self.docks(method, rest, body, &page()),
            (_, ["api", "traces", rest @ ..]) => self.traces(method, rest, body, &page()),
            (_, ["api", "digits", rest @ ..]) => self.digits(method, rest, body, &page()),
            (_, ["api", "models", rest @ ..]) => self.models(method, rest, body, &page(), visit),
            (_, ["api", "segment-traces", rest @ ..]) => {
                self.segment_traces(method, rest, body, &page())
            }
            (_, ["api", ..]) => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
            ("GET", [""]) => self.asset("index.html"),
            ("GET", [name]) => self.asset(name),
            _ => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
        };
        match (done, parts.as_slice()) {
            (Ok(made), ["api", _, _, "export"]) => self.kept(made),
            (done, _) => done.unwrap_or_else(Reply::from),
        }
    }

    /// A package made for the page, kept in the exports folder too: a browser puts its download
    /// where the page cannot tell. The answer names the file, or says why there is none; the
    /// download is good either way.
    fn kept(&self, mut made: Reply) -> Reply {
        let name = made.headers.iter().find_map(|(n, v)| {
            let v = (*n == "Content-Disposition").then_some(v)?;
            v.split_once("filename=\"")?.1.strip_suffix('"')
        });
        let put = exports::put(&self.exports, name.unwrap_or_default(), &made.body);
        made.headers.push(match &put {
            Ok(put) => ("X-Package-File", in_a_header(&put.path.to_string_lossy())),
            Err(why) => ("X-Package-Not-Kept", in_a_header(why)),
        });
        let sha = ("X-Package-Sha256", sha256_hex(&made.body));
        made.headers.push(sha);
        made
    }

    /// Shows the exports folder in the file manager, for the user who is at this machine. Only the
    /// page may ask, and it says no path.
    fn open_exports(&self) -> Answered {
        let at = self.exports.display();
        if !self.exports.is_dir() {
            let message = format!(
                "Chưa có hồ sơ nào trong {at}. Hồ sơ do trợ lý AI xuất có thể nằm ở thư mục đặt riêng cho nó; câu trả lời lúc xuất có đường dẫn đầy đủ."
            );
            return Err(refuse(404, "noExports", message));
        }
        desk::folder(&self.exports).map_err(|e| {
            let message = format!("Máy không mở được thư mục ({e}). Hồ sơ nằm trong {at}.");
            refuse(500, "desktop", message)
        })?;
        Ok(Reply::json(200, &json!({ "folder": at.to_string() })))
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

    pub(crate) fn meta(&self) -> Reply {
        let range = |(lo, hi): (f64, f64)| json!([lo, hi]);
        Reply::json(
            200,
            &json!({
                "program": PROGRAM,
                "api": API,
                "contract": contract(),
                "parametric": limits()["schema"],
                "motion": limits()["motion"]["schema"],
                "path": limits()["path"]["target"],
                "place": self.store.place(),
                "run": self.store.feed.run(),
                "dataFolder": self.store.dir().display().to_string(),
                "exportsFolder": self.exports.display().to_string(),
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

    /// What has changed since `mark`, once something has or a while has passed.
    fn changes(&self, mark: &str) -> Reply {
        Reply::json(200, &self.store.feed.after(mark, PATIENCE))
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

    pub(crate) fn list(&self) -> Answered {
        Ok(Reply::json(200, &json!({ "projects": self.store.list()? })))
    }

    fn create(&self, body: &[u8]) -> Answered {
        let b: CreateBody = parse(body)?;
        let mut project = match b.kind.as_str() {
            // Only for whoever asks for it: nothing is put in anybody's folder by itself.
            "sample" => Project::sample(),
            "blank" => Project::new("Dự án mới", starting_spec()),
            _ => return Err(refuse(400, "badRequest", "Không rõ loại dự án cần tạo.")),
        };
        if let Some(name) = b.name {
            project.name = checked_name(&name).map_err(|m| refuse(422, "refused", m))?;
        }
        let act = Act::new(PAGE, format!("Tạo dự án “{}”", project.name));
        let trail = Trail::made_up(&project);
        let s = self.store.create(project, trail, &act)?;
        Ok(Reply::json(201, &self.shown(&s)))
    }

    fn import(&self, body: &[u8]) -> Answered {
        let project = Project::from_json(body).map_err(|e| invalid(&e))?;
        let act = Act::new(PAGE, "Mở từ tệp");
        // Whoever gave its figures, or said yes to them, did not do it here.
        let s = self.store.create(project, Trail::default(), &act)?;
        Ok(Reply::json(201, &self.shown(&s)))
    }

    fn open(&self, id: &str) -> Answered {
        Ok(Reply::json(200, &self.shown(&self.store.load(id)?)))
    }

    fn save_draft(&self, id: &str, body: &[u8]) -> Answered {
        let b: DraftBody = parse(body)?;
        let act = Act {
            joins: true,
            ..Act::new(PAGE, drafted(&self.store.load(id)?, &b.draft, &b.history))
        };
        let s = self.store.change(id, b.version, &act, |s| {
            Ok(set_draft(s, b.draft, b.history)?)
        })?;
        Ok(Reply::json(
            200,
            &json!({
                "version": s.version,
                "savedAt": s.saved_at,
                "fieldOrigins": s.trail.field_origins,
                "approval": self.store.approvals.told(&s, None),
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
        Ok(Reply::json(200, &self.shown(&s)))
    }

    fn duplicate(&self, id: &str, body: &[u8]) -> Answered {
        let b: DuplicateBody = parse(body)?;
        let mut from = self.store.load(id)?;
        if let Some(draft) = b.draft {
            from.history = History::default();
            set_draft(&mut from, draft, History::default())
                .map_err(|problem| refuse(422, "refused", problem))?;
        }
        let (mut p, trail) = (from.project, from.trail.copied());
        p.exports.clear();
        p.sample = false;
        let act = Act::new(PAGE, format!("Nhân bản từ “{}”", p.name));
        let s = self.store.create(p, trail, &act)?;
        Ok(Reply::json(201, &self.shown(&s)))
    }

    fn save_revision(&self, id: &str, body: &[u8]) -> Answered {
        let b: RevisionBody = parse(body)?;
        let act = Act::new(PAGE, format!("Lưu mốc “{}”", one_line(&b.name)));
        let s = self.store.change(id, b.version, &act, |s| {
            if content_hash(&b.draft.spec) != b.content_hash {
                return Err(
                    "Số liệu gửi lên khác số liệu đang hiển thị. Hãy soát lại rồi lưu.".into(),
                );
            }
            set_draft(s, b.draft, b.history)?;
            self.freeze_approved(s, &b.name)
        })?;
        Ok(Reply::json(201, &self.shown(&s)))
    }

    /// Saves the draft of `s` as a revision, if a person approved it as it is. The approval goes
    /// with it.
    pub(crate) fn freeze_approved(&self, s: &mut Stored, name: &str) -> Result<(), StoreError> {
        // Nobody is sent to approve figures that make no revision anyway.
        if let Some(f) = input_findings(&s.project.draft.spec).first() {
            return Err(f.message.clone().into());
        }
        let approvals = &self.store.approvals;
        approvals.gate(s, None)?;
        let r = s.project.save_revision(name)?.id.clone();
        approvals.hand_on(s, &r);
        Ok(())
    }

    fn export(&self, id: &str, body: &[u8]) -> Answered {
        let b: ExportBody = parse(body)?;
        let s = self.store.seen(id, b.version)?;
        match s.project.revision(&b.revision) {
            Some(r) if r.content_hash != b.content_hash => {
                return Err(refuse(
                    409,
                    "wrongContent",
                    format!("Mã nội dung không phải của mốc {}.", r.id),
                ));
            }
            Some(_) => {}
            None => return Err(PackageError::NoRevision(b.revision).into()),
        }
        let yes = self.approved(&s, &b.revision)?;
        if let Some(made) = self.packed_before(&s.project, &b.revision, &yes, None)? {
            return Ok(self.packed(made, Some(s.version)));
        }
        let made = self.pack(&s.project, &b.revision, &clock::now(), &yes, None)?;
        let act = Act::new(PAGE, format!("Xuất hồ sơ {}", b.revision));
        let kept = match self.note_export(id, b.version, &act, &made.record) {
            Err(e @ StoreError::Barred(_)) => return Err(e.into()),
            kept => kept.ok().map(|s| s.version),
        };
        Ok(self.packed(made, kept))
    }

    /// What a package says of the approval of `revision`, or why there is to be no package.
    pub(crate) fn approved(&self, s: &Stored, revision: &str) -> Result<Evidence, StoreError> {
        let approvals = &self.store.approvals;
        approvals.gate(s, Some(revision))?;
        let yes = approvals.standing(s, Some(revision)).approval;
        yes.and_then(Evidence::of).ok_or(StoreError::NotFound)
    }

    /// Makes the package of a revision approved as `yes` says, as made at `at`.
    pub(crate) fn pack(
        &self,
        project: &Project,
        revision: &str,
        at: &str,
        yes: &Evidence,
        lane: Option<&str>,
    ) -> Result<Package, Refusal> {
        let (project, revision, at) = (project.clone(), revision.to_string(), at.to_string());
        let yes = yes.clone();
        // The packaging's own errors travel inside the job's answer.
        let made = self
            .queue
            .submit(lane, move |k, ctx| {
                Ok(approved(k, ctx, &project, &revision, &at, yes))
            })?
            .wait()
            .map_err(PackageError::Kernel)??;
        Ok(made)
    }

    /// The package made last of a revision, made once more to the byte: a revision never changes, so
    /// neither does its package. Nothing where none was made, or by a program that packs otherwise.
    pub(crate) fn packed_before(
        &self,
        project: &Project,
        revision: &str,
        yes: &Evidence,
        lane: Option<&str>,
    ) -> Result<Option<Package>, Refusal> {
        let Some(x) = project.exports.iter().rfind(|x| x.revision == revision) else {
            return Ok(None);
        };
        let made = self.pack(project, revision, &x.exported_at, yes, lane)?;
        Ok((made.record.package_sha256 == x.package_sha256).then_some(made))
    }

    /// Lists an export in its project.
    pub(crate) fn note_export(
        &self,
        id: &str,
        version: u64,
        act: &Act,
        record: &ExportRecord,
    ) -> Result<Stored, StoreError> {
        self.store.change(id, version, act, |s| {
            self.store.approvals.gate(s, Some(&record.revision))?;
            s.project.exports.push(record.clone());
            let extra = s.project.exports.len().saturating_sub(MAX_EXPORTS);
            s.project.exports.drain(..extra);
            Ok(())
        })
    }

    /// A package on its way out, with the version of the project that lists it. It is good whether
    /// or not the disk took the note of it; the caller is told.
    pub(crate) fn packed(&self, made: Package, version: Option<u64>) -> Reply {
        let mut reply = Reply::file("application/zip", &made.file_name, made.bytes);
        reply
            .headers
            .push(("X-Project-Version", version.unwrap_or(0).to_string()));
        reply
            .headers
            .push(("X-Export-Ms", format!("{:.1}", made.milliseconds)));
        reply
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

/// `text` as a header takes it: its UTF-8 bytes, all but plain letters and digits written as `%C3`.
fn in_a_header(text: &str) -> String {
    let one = |b: u8| match b {
        b if b.is_ascii_alphanumeric() => char::from(b).to_string(),
        b => format!("%{b:02X}"),
    };
    text.bytes().map(one).collect()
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

/// A page may say with a write in which run of the program it read what it writes on. One that read
/// it in another has not seen what may have become of the folder since, or which folder this is: it
/// is to read first. What says nothing of it is held to the version alone, as ever.
fn read_here(app: &App, r: &Head) -> Result<(), Refusal> {
    let writes = !matches!(r.method.as_str(), "GET" | "HEAD");
    match r.header("X-Run") {
        Some(run) if writes && run != app.store.feed.run() => Err(refuse(
            409,
            "restarted",
            "Plate Studio đã được mở lại từ lúc trang này đọc dự án. Chưa ghi gì, đọc lại dự án trước đã.",
        )),
        _ => Ok(()),
    }
}

/// The program that asks, where it is one of those that need the key. A request for anything else
/// is taken as the page's.
fn program(app: &App, r: &Head) -> Result<Option<Program>, Refusal> {
    if !r.path.starts_with(PROGRAMS) {
        return Ok(None);
    }
    let said = r.header("Authorization").unwrap_or_default();
    if !said.strip_prefix("Bearer ").is_some_and(|k| app.key.is(k)) {
        return Err(refuse(
            401,
            "unauthorized",
            "Chương trình này chưa trình đúng khóa của thư mục dữ liệu.",
        ));
    }
    let plain = |name: &str, most: usize| {
        let text = one_line(r.header(name)?);
        let text: String = text.chars().take(most).collect();
        (!text.is_empty()).then_some(text)
    };
    Ok(Some(Program {
        // Never the page's own name, whatever the program says.
        name: plain("X-Client", 60)
            .filter(|n| n != PAGE)
            .unwrap_or_else(|| "program".into()),
        job: plain("X-Job", 60),
        call: None,
    }))
}

/// Reads one request and answers it, or gives nothing where nobody is there to answer.
fn read(app: &Weak<App>, line: &mut Line, port: u16) -> Option<(Reply, bool)> {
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
    // Only now: a line on which nothing is asked must not hold the store.
    let app = app.upgrade()?;
    let app = &*app;
    let mut who = match admit(&head, port).and_then(|()| program(app, &head)) {
        Ok(who) => who,
        Err(r) => return Some((r.into(), true)),
    };
    // Before the body is asked for: whoever is told to go on with it can take the call back.
    let begun = who.as_ref().and_then(Program::lane);
    let begun = begun.map(|lane| app.calls.begin(lane));
    if let (Some(who), Some(begun)) = (&mut who, &begun) {
        who.call = Some(Arc::clone(begun.call()));
    }
    let body = match line.body(&head, MAX_BODY) {
        Ok(b) => b,
        Err(f) => return refused(f),
    };
    if let Err(r) = read_here(app, &head) {
        return Some((r.into(), true));
    }
    if begun.as_ref().is_some_and(|b| b.call().canceled()) {
        return Some((Refusal::from(StoreError::Canceled).into(), true));
    }
    let send = head.method != "HEAD";
    let method = if send { head.method.as_str() } else { "GET" };
    let visit = Visit::of(&head, port);
    let made = app.answer(method, &head.path, &body, who.as_ref(), &visit);
    // Known to the end of its work, and not one step less.
    drop(begun);
    Some((made, send))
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

/// Serves `app` until the process ends or `door` is shut. Nothing here holds the app beyond a request: once the
/// door is shut, whoever opened it lets go of the store.
pub fn serve(app: &Weak<App>, door: &Door) {
    let (app, port) = (Weak::clone(app), door.port());
    door.each(move |mut line| {
        // A fault of the app's own ends one answer, not the workbench.
        let made = catch_unwind(AssertUnwindSafe(|| read(&app, &mut line, port)));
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
