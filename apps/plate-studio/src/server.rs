//! The page and its API on the loopback interface. Every rule that matters is enforced here, not
//! in the page: a request made by hand gets the same answers and the same refusals.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::clock;
use crate::evaluate::{Baseline, domain, evaluate, review};
use crate::http::{Door, Fault, Head, Line};
use crate::jobs::{Busy, Queue};
use crate::kernel::{Failure, Kernel, build};
use crate::model::{Locks, Pattern, Plate, PlateSpec, SCHEMA_VERSION, content_hash, sample_spec};
use crate::package::{PackageError, file_stem, package, review_revision};
use crate::project::{Draft, Invalid, Project, checked_name};
use crate::sheet::{self, About, NOT_CHECKED};
use crate::store::{History, Store, StoreError, Stored, set_draft};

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
            StoreError::Conflict { current } => Refusal {
                more: json!({ "current": current }),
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
}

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
        "revisionStates": states,
    })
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
            self.store.create(Project::sample())?;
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
        Ok(Reply::json(201, &shown(&self.store.create(project)?)))
    }

    fn import(&self, body: &[u8]) -> Answered {
        let project = Project::from_json(body).map_err(|e| invalid(&e))?;
        Ok(Reply::json(201, &shown(&self.store.create(project)?)))
    }

    fn open(&self, id: &str) -> Answered {
        Ok(Reply::json(200, &shown(&self.store.load(id)?)))
    }

    fn save_draft(&self, id: &str, body: &[u8]) -> Answered {
        let b: DraftBody = parse(body)?;
        let s = self
            .store
            .change(id, b.version, |s| set_draft(s, b.draft, b.history))?;
        Ok(Reply::json(
            200,
            &json!({ "version": s.version, "savedAt": s.saved_at }),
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
        let s = self.store.change(id, b.version, |s| {
            s.project.name = name;
            Ok(())
        })?;
        Ok(Reply::json(200, &shown(&s)))
    }

    fn duplicate(&self, id: &str) -> Answered {
        let mut p = self.store.load(id)?.project;
        p.exports.clear();
        p.sample = false;
        Ok(Reply::json(201, &shown(&self.store.create(p)?)))
    }

    fn save_revision(&self, id: &str, body: &[u8]) -> Answered {
        let b: RevisionBody = parse(body)?;
        let s = self.store.change(id, b.version, |s| {
            if content_hash(&b.draft.spec) != b.content_hash {
                return Err(
                    "Số liệu gửi lên khác số liệu đang hiển thị. Hãy soát lại rồi lưu.".into(),
                );
            }
            set_draft(s, b.draft, b.history)?;
            s.project.save_revision(&b.name)?;
            Ok(())
        })?;
        Ok(Reply::json(201, &shown(&s)))
    }

    fn export(&self, id: &str, body: &[u8]) -> Answered {
        let b: ExportBody = parse(body)?;
        let s = self.store.load(id)?;
        if s.version != b.version {
            return Err(StoreError::Conflict { current: s.version }.into());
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
        let kept = self.store.change(id, b.version, |s| {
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
