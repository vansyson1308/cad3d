//! What the page and other programs may ask of LightDock projects and light traces. Both change a
//! project in the same two steps as an agent changes a plate: a proposal, which is made of real
//! solids and examined while nothing is stored, and then the word to apply exactly that one to
//! exactly the version it was made from. Traces are kept beside the projects: playing one back
//! writes nothing.

use cad3d_model::view::{Cut, Shot, Style, View};
use lightdock::build::{Dock, ELEMENTS, Failure, LED, SENSOR, place};
use lightdock::package::{PackageError, Saved, axes, elements, files_read_back, package};
use lightdock::picture::{Look, Playing, is_element, meshes, paint, pictures};
use lightdock::review::{Examined, NOT_CHECKED, examine};
use lightdock::spec::{
    DockLocks, DockSpec, FIGURES, Measured, RULE_FIGURES, content_hash, domain, label,
};
use lightdock::step::ReadBack;
use lightdock::trace::{self, INPUT, SIGNAL, Trace, compare};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::agent::{
    LABEL, MAX_SET, MAX_VIEWS, Program, gone, locks_are_the_users, no_revision, refused,
};
use crate::clock;
use crate::docks::{DockExport, DockFile, DockHold, DockRevision, checked_note, held};
use crate::edit::{Set, edited, told};
use crate::import;
use crate::kernel;
use crate::model::sha256_hex;
use crate::package::file_stem;
use crate::project::{checked_name, one_line};
use crate::proposal::{PutForward, draft_code, id_of, made_from};
use crate::server::{Answered, App, Refusal, Reply, base64, invalid, parse, refuse, written};
use crate::shelf::{Act, Kept, PAGE, StoreError};
use crate::traces::{KeptTrace, TraceError};

/// A change of a dock put forward and not made.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockProposal {
    pub id: String,
    pub project: String,
    /// The version it was made from, the only one it can be applied to.
    pub base_version: u64,
    /// The draft it was made from, see [`draft_code`].
    pub base: String,
    pub base_spec: DockSpec,
    pub spec: DockSpec,
    pub locks: DockLocks,
    /// The revision it goes on from, if it starts from one.
    pub from: Option<String>,
    pub note: Option<String>,
    pub label: String,
    /// What was held and is changed all the same, on the user's word.
    pub opened: Vec<DockHold>,
}

impl PutForward for DockProposal {
    const FILE: &'static str = "docks.json";

    fn id(&self) -> &str {
        &self.id
    }

    fn code(&self) -> String {
        id_of(&json!([
            "lightdock/proposal@1",
            self.project,
            self.base_version,
            self.spec,
            self.locks,
            self.from,
            self.note,
            self.label,
        ]))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateBody {
    name: String,
    #[serde(default)]
    set: Set,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProposeBody {
    version: u64,
    #[serde(default)]
    set: Set,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    unlock: Vec<DockHold>,
    /// The page that asks: its newer request takes the place of its older one.
    #[serde(default)]
    lane: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ApplyBody {
    pub(crate) proposal: String,
    pub(crate) version: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StepBody {
    pub(crate) version: u64,
    #[serde(default)]
    pub(crate) forward: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RenameBody {
    pub(crate) version: u64,
    pub(crate) name: String,
}

/// Which dock of a project a question is about: a revision, a proposal, or the draft.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct WhichBody {
    revision: Option<String>,
    proposal: Option<String>,
    /// Also write the STEP files, read them back and measure what they hold.
    build: bool,
    lane: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewBody {
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    proposal: Option<String>,
    views: Vec<View>,
    #[serde(default)]
    cut: Option<Cut>,
    /// Draw these parts see-through.
    #[serde(default)]
    ghost: Vec<String>,
    width: usize,
    height: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FrameBody {
    trace: String,
    /// The first is 1.
    sample: usize,
    /// Another trace of the same readings, to say what differs.
    #[serde(default)]
    compare_with: Option<String>,
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    proposal: Option<String>,
    /// None: the state alone, without a picture.
    #[serde(default)]
    views: Vec<View>,
    /// Draw these parts see-through.
    #[serde(default)]
    ghost: Vec<String>,
    #[serde(default = "wide")]
    width: usize,
    #[serde(default = "high")]
    height: usize,
}

fn wide() -> usize {
    1000
}
fn high() -> usize {
    760
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RevisionBody {
    pub(crate) version: u64,
    pub(crate) name: String,
    /// The code of the content the caller has reviewed.
    pub(crate) content_hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportBody {
    revision: String,
    content_hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CompareBody {
    pub(crate) from: String,
    /// Without it or a proposal, the draft.
    #[serde(default)]
    pub(crate) to: Option<String>,
    #[serde(default)]
    pub(crate) proposal: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TraceBody {
    /// The file, character for character: its code is taken of these bytes.
    pub(crate) text: String,
    /// The code the file is said to have.
    #[serde(default)]
    pub(crate) sha256: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TracesBody {
    before: String,
    after: String,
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
            PackageError::Altered => refuse(422, "altered", message),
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

impl From<trace::Rejected> for Refusal {
    fn from(e: trace::Rejected) -> Refusal {
        refuse(422, e.code, e.message)
    }
}

impl From<TraceError> for Refusal {
    fn from(e: TraceError) -> Refusal {
        match e {
            TraceError::Rejected(r) => r.into(),
            TraceError::Store(s) => s.into(),
        }
    }
}

/// The dock a question is about.
struct Which {
    /// `draft`, a revision's id or a proposal's.
    of: String,
    spec: DockSpec,
    /// The version a proposal was made from, where the project has gone on since.
    outdated: Option<u64>,
}

/// A stored dock as it is given out, without the figures of the steps and revisions behind it.
fn shown(f: &DockFile) -> Value {
    let revision = |r: &DockRevision| {
        json!({
            "id": r.id,
            "name": r.name,
            "createdAt": r.created_at,
            "by": r.by,
            "parent": r.parent,
            "note": r.note,
            "contentHash": r.content_hash,
            "status": r.status,
        })
    };
    let labels = |steps: &[crate::docks::DockStep]| -> Vec<String> {
        steps.iter().map(|s| s.label.clone()).collect()
    };
    json!({
        "kind": "lightdock",
        "id": f.id,
        "version": f.version,
        "savedAt": f.saved_at,
        "name": f.name,
        "draft": f.draft,
        "contentHash": content_hash(&f.draft.spec),
        "revisions": f.revisions.iter().map(revision).collect::<Vec<_>>(),
        "undo": labels(&f.undo),
        "redo": labels(&f.redo),
        "exports": f.exports,
        "log": f.log,
    })
}

/// What was found of a dock.
fn report(d: &DockSpec, e: &Examined) -> Value {
    let mut v = json!({
        "contentHash": e.content_hash,
        "status": e.status(),
        "blocking": e.blocking().count(),
        "findings": e.findings,
        "elements": elements(d, e),
        "axes": axes(),
        "notChecked": NOT_CHECKED,
        "milliseconds": e.milliseconds,
    });
    if let Some((_, facts)) = &e.made {
        v["pairs"] = json!(facts.pairs);
        v["gaps"] = json!(facts.gaps);
        v["ways"] = json!(facts.ways);
    }
    v
}

/// Each STEP file written, read back and held against the figures.
fn step_read_back(ctx: &Ctx, d: &DockSpec, dock: &Dock) -> Result<Value, Failure> {
    let all = files_read_back(ctx, d, dock, "LightDock")?;
    let one = |(holds, text, back): (&str, String, ReadBack)| {
        let told = json!({
            "bytes": text.len(),
            "solids": back.solids,
            "largestDeviationMm": back.largest_deviation_mm,
        });
        (holds.to_string(), told)
    };
    Ok(Value::Object(all.into_iter().map(one).collect()))
}

/// Which figures differ, by path.
fn changes(a: &DockSpec, b: &DockSpec) -> Vec<Value> {
    let json = |s: &DockSpec| serde_json::to_value(s).expect("a dock is JSON");
    let (a, b) = (json(a), json(b));
    let mut out = Vec::new();
    for (group, fields) in a.as_object().expect("an object") {
        for (name, was) in fields.as_object().expect("a group") {
            let is = &b[group][name];
            // −0 and 0 are one figure.
            if was != is && (was.as_f64().is_none() || was.as_f64() != is.as_f64()) {
                let path = format!("{group}.{name}");
                out.push(json!({ "path": path, "label": label(&path), "from": was, "to": is }));
            }
        }
    }
    out
}

/// Which parts go elsewhere, and how far.
fn moves(a: &DockSpec, b: &DockSpec) -> Vec<Value> {
    let mut out = Vec::new();
    for id in ELEMENTS {
        let (from, to) = (place(a, id), place(b, id));
        if (to - from).max_abs() > 0.0 {
            out.push(json!({
                "id": id,
                "from": from.to_array(),
                "to": to.to_array(),
                "distance": (to - from).norm(),
            }));
        }
    }
    out
}

/// A trace as it is given out, with the words that must be shown beside it.
fn trace_told(t: &KeptTrace) -> Value {
    let mut v = json!(t.trace);
    let unlike = t.trace.unlike_thresholds();
    let mut notes = vec![
        "Mẫu được đánh số từ 1. Nhịp phát chỉ để nhìn, không phải thời gian thật.".to_string(),
        "Thang 0..100 là thang quy ước, không phải số đọc của ADC.".to_string(),
    ];
    if t.trace.source == trace::Source::Fixture {
        notes.push("Dữ liệu thử viết tay, không do firmware tạo ra.".into());
    } else {
        notes.push(
            "Phát lại một lần mô phỏng firmware. Mã SHA-256 để đối chiếu, không tự chứng minh nguồn gốc."
                .into(),
        );
    }
    if !unlike.is_empty() {
        let list: Vec<String> = unlike.iter().map(usize::to_string).collect();
        notes.push(format!(
            "Ở mẫu {} đầu ra trong tệp khác với quy tắc hai ngưỡng. Vẫn phát đúng như tệp.",
            list.join(", ")
        ));
    }
    let more = json!({
        "id": t.id,
        "sha256": t.sha256,
        "bytes": t.bytes,
        "label": t.trace.source.label(),
        "changes": t.trace.changes(),
        "unlikeThresholds": unlike,
        "notes": notes,
    });
    let all = v.as_object_mut().expect("a trace is an object");
    all.extend(more.as_object().expect("an object").clone());
    v
}

/// The file whose SHA-256 is `said`, where `text` is that file but for the line break at its end:
/// a program that pastes a file into a call tends to lose it. Nothing else is put right.
fn as_sent(text: &str, said: &str) -> Option<String> {
    let line = text.trim_end_matches(['\r', '\n']);
    ["", "\n", "\r\n"]
        .into_iter()
        .map(|end| format!("{line}{end}"))
        .chain([text.to_owned()])
        .find(|whole| sha256_hex(whole.as_bytes()) == said)
}

pub(crate) fn no_trace(id: &str) -> Refusal {
    refuse(
        404,
        "traceNotFound",
        format!("Không có trace {}.", one_line(id)),
    )
}

/// Refuses a proposal, told by its id, its project and the version it was made from, that is not
/// for project `id` at the version the caller says.
pub(crate) fn fits(
    (p, project, base): (&str, &str, u64),
    id: &str,
    version: u64,
    current: u64,
) -> Result<(), Refusal> {
    if project != id {
        return Err(Refusal {
            more: json!({ "project": project }),
            ..refuse(
                409,
                "wrongProject",
                format!("Đề xuất {p} là của dự án khác."),
            )
        });
    }
    if base != version {
        let m = format!("Đề xuất {p} lập trên phiên bản {base}, không phải {version}.");
        return Err(Refusal {
            more: json!({ "baseVersion": base, "current": current }),
            ..refuse(409, "wrongVersion", m)
        });
    }
    Ok(())
}

/// The file a request holds, character for character, if it has the code it is said to have.
pub(crate) fn file_of(b: TraceBody) -> Result<String, Refusal> {
    let Some(said) = &b.sha256 else {
        return Ok(b.text);
    };
    as_sent(&b.text, said).ok_or_else(|| Refusal {
        more: json!({ "sha256": sha256_hex(b.text.as_bytes()) }),
        ..refuse(
            422,
            "traceAltered",
            "Nội dung tệp không khớp mã SHA-256 đã cho. Tệp có thể đã bị sửa trên đường đi.",
        )
    })
}

/// Parts of the figures only the user sets: what was measured on the real thing, and the locks.
fn users_own(set: &Set) -> Option<Refusal> {
    if set.keys().any(|k| k.starts_with("locks.")) {
        return Some(locks_are_the_users());
    }
    set.keys().any(|k| k.starts_with("measured.")).then(|| {
        refuse(
            422,
            "measuredIsTheUsers",
            "Chỉ người dùng đánh dấu một linh kiện là đã đo, trên trang.",
        )
    })
}

/// What was measured on a real part says nothing of a part of another size: one a program changes
/// is an illustration again, until the user marks it anew.
fn still_measured(to: &mut DockSpec, draft: &DockSpec) {
    let was = &draft.measured;
    to.measured = Measured {
        board: was.board && to.board == draft.board,
        plug: was.plug && to.plug == draft.plug,
        led: was.led && to.led == draft.led,
        sensor: was.sensor && to.sensor == draft.sensor,
    };
}

fn named(path: &str) -> String {
    match path {
        "locks.components" => "Khóa linh kiện".into(),
        "locks.footprint" => "Khóa rộng và sâu".into(),
        p => label(p).into(),
    }
}

/// Figures out of range are no dock at all, and there is no use in keeping them.
fn usable(e: &Examined) -> Result<(), Refusal> {
    if e.status() != "badFigures" {
        return Ok(());
    }
    let all: Vec<_> = e.blocking().collect();
    let words: Vec<&str> = all.iter().map(|f| f.message.as_str()).collect();
    Err(Refusal {
        more: json!({ "findings": all }),
        ..refuse(422, "badFigures", words.join(" "))
    })
}

fn buildable(e: &Examined) -> Result<(), Refusal> {
    if e.made.is_some() {
        return Ok(());
    }
    let words: Vec<&str> = e.blocking().map(|f| f.message.as_str()).collect();
    Err(Refusal {
        more: json!({ "findings": e.blocking().collect::<Vec<_>>() }),
        ..refuse(422, "noShape", words.join(" "))
    })
}

impl App {
    /// The ranges the figures are taken in, by path.
    pub(crate) fn dock_limits(&self) -> Value {
        let all = FIGURES.iter().chain(&RULE_FIGURES);
        let ranges: serde_json::Map<String, Value> = all
            .map(|(path, name, (lo, hi))| {
                ((*path).into(), json!({ "label": name, "range": [lo, hi] }))
            })
            .collect();
        json!({
            "figures": ranges,
            "elements": ELEMENTS,
            "signals": { SIGNAL: LED, INPUT: SENSOR },
            "note": domain::NOTE,
            "start": DockSpec::start(),
            "axes": axes(),
            "notChecked": NOT_CHECKED,
            "lightTrace": {
                "schema": trace::SCHEMA,
                "version": trace::VERSION,
                "maxBytes": trace::MAX_BYTES,
                "maxSamples": trace::MAX_SAMPLES,
                "sources": ["fixture", "labwired-wasm"],
                "sampleNumbers": "from 1",
            },
        })
    }

    pub(crate) fn docks(
        &self,
        method: &str,
        path: &[&str],
        body: &[u8],
        who: &Program,
    ) -> Answered {
        match (method, path) {
            ("GET", [] | [""]) => self.list_docks(),
            ("POST", [] | [""]) => self.begin_dock(body, who),
            ("GET", ["limits"]) => Ok(Reply::json(200, &self.dock_limits())),
            ("POST", ["import"]) if who.name == PAGE => self.import_dock(body),
            ("GET", [id, "file"]) if who.name == PAGE => self.dock_file(id),
            ("GET", [id]) => self.with_report(200, &self.store.docks.load(id)?, None, None),
            ("PUT", [id, "name"]) => self.rename_dock(id, body, who),
            ("POST", [id, "propose"]) => self.propose_dock(id, body, who),
            ("POST", [id, "apply"]) => self.apply_dock(id, body, who),
            ("POST", [id, "step"]) => self.step_dock(id, body, who),
            ("POST", [id, "evaluate"]) => self.evaluate_dock(id, body, who, false),
            ("POST", [id, "look"]) => self.evaluate_dock(id, body, who, true),
            ("POST", [id, "preview"]) => self.preview_dock(id, body, who),
            ("POST", [id, "frame"]) => self.frame(id, body, who),
            ("POST", [id, "compare"]) => self.compare_docks(id, body),
            ("POST", [id, "revisions"]) => self.freeze_dock(id, body, who),
            ("POST", [id, "export"]) => self.pack_dock(id, body, who),
            _ => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
        }
    }

    pub(crate) fn traces(
        &self,
        method: &str,
        path: &[&str],
        body: &[u8],
        who: &Program,
    ) -> Answered {
        match (method, path) {
            ("GET", [] | [""]) => {
                let all: Vec<Value> = self.store.traces.all()?.iter().map(trace_told).collect();
                Ok(Reply::json(200, &json!({ "traces": all })))
            }
            ("POST", [] | [""]) => self.bring_in(body, who),
            ("GET", [id]) => Ok(Reply::json(200, &trace_told(&self.trace(id)?))),
            ("POST", ["compare"]) => {
                let b: TracesBody = parse(body)?;
                let (one, two) = (self.trace(&b.before)?, self.trace(&b.after)?);
                let compared = compare(&one.trace, &two.trace)?;
                Ok(Reply::json(
                    200,
                    &json!({
                        "before": trace_told(&one),
                        "after": trace_told(&two),
                        "changes": compared.changes,
                        "differ": compared.differ,
                    }),
                ))
            }
            _ => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
        }
    }

    fn trace(&self, id: &str) -> Result<KeptTrace, Refusal> {
        self.store.traces.load(id).map_err(|e| match e {
            StoreError::NotFound => no_trace(id),
            e => e.into(),
        })
    }

    fn bring_in(&self, body: &[u8], who: &Program) -> Answered {
        let b: TraceBody = parse(body)?;
        let text = file_of(b)?;
        let (t, already) = self.store.traces.bring_in(text.as_bytes(), who)?;
        let mut v = trace_told(&t);
        v["already"] = json!(already);
        Ok(Reply::json(if already { 200 } else { 201 }, &v))
    }

    /// Examines `spec` on the kernel's queue.
    fn examined(&self, lane: Option<&str>, spec: &DockSpec) -> Result<Examined, Refusal> {
        let spec = spec.clone();
        self.kernel_does(lane, move |ctx| examine(ctx, &spec))
    }

    /// Has the kernel do `work` in its turn.
    pub(crate) fn kernel_does<T: Send + 'static>(
        &self,
        lane: Option<&str>,
        work: impl FnOnce(&Ctx) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Refusal> {
        let canceled = || lane.is_some_and(|l| self.calls.canceled(l));
        if canceled() {
            return Err(StoreError::Canceled.into());
        }
        // The dock's own failures travel inside the job's answer.
        let done = self.queue.submit(lane, move |_, ctx| Ok(work(ctx)))?;
        // Whoever takes the call back says so first and looks in the queue then. So where the word
        // came before the job was there to be found, it is found here.
        if let Some(l) = lane.filter(|_| canceled()) {
            self.queue.cancel(l);
        }
        match done.wait() {
            // The change is made, and only the look at what came of it was stopped.
            Err(kernel::Failure::Canceled) if lane.is_some_and(|l| self.calls.committed(l)) => {
                Err(written())
            }
            done => Ok(done??),
        }
    }

    fn list_docks(&self) -> Answered {
        let mut all: Vec<Value> = self
            .store
            .docks
            .all()?
            .into_iter()
            .map(|(id, kept)| match kept {
                Ok(f) => json!({
                    "kind": "lightdock",
                    "id": id,
                    "version": f.version,
                    "name": f.name,
                    "savedAt": f.saved_at,
                    "revisions": f.revisions.len(),
                    "problem": null,
                }),
                Err(e) => json!({
                    "kind": "lightdock",
                    "id": id,
                    "version": 0,
                    "name": id,
                    "savedAt": "",
                    "revisions": 0,
                    "problem": e.to_string(),
                }),
            })
            .collect();
        all.sort_by(|a, b| {
            let at = |v: &Value| v["savedAt"].as_str().unwrap_or_default().to_string();
            at(b).cmp(&at(a))
        });
        Ok(Reply::json(200, &json!({ "docks": all })))
    }

    /// A stored project with what is found of its draft. `more` goes in beside.
    fn with_report(
        &self,
        status: u16,
        f: &DockFile,
        more: Option<(&str, Value)>,
        lane: Option<&str>,
    ) -> Answered {
        let e = self.examined(lane, &f.draft.spec)?;
        Self::dock_told(status, f, &e, more)
    }

    fn dock_told(status: u16, f: &DockFile, e: &Examined, more: Option<(&str, Value)>) -> Answered {
        let mut v = shown(f);
        v["evaluation"] = report(&f.draft.spec, e);
        if let Some((name, value)) = more {
            v[name] = value;
        }
        Ok(Reply::json(status, &v))
    }

    /// Starts a project. Asked again for the same one, it gives that one and makes no other.
    fn begin_dock(&self, body: &[u8], who: &Program) -> Answered {
        let b: CreateBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        if let Some(r) = users_own(&b.set).filter(|_| who.name != PAGE) {
            return Err(r);
        }
        let mut f = DockFile::new(&name, DockSpec::start());
        let d = &mut f.draft;
        (d.spec, d.locks) = edited(&d.spec, &d.locks, &b.set).map_err(refused)?;
        let e = self.examined(who.lane().as_deref(), &d.spec)?;
        usable(&e)?;
        let key = format!("create dock\n{name}\n{}", e.content_hash);
        let key = sha256_hex(key.as_bytes());
        let act = Act {
            key: Some(key.clone()),
            ..who.act(format!("Tạo dự án “{name}”"))
        };
        if who.name == PAGE {
            // The page means another each time it asks.
            let f = self.store.docks.create(f, &act)?;
            return self.with_report(201, &f, None, None);
        }
        match self.store.docks.create_named(f, &act)? {
            Ok(f) => self.with_report(201, &f, None, None),
            Err(f) if f.log.iter().any(|l| l.key.as_ref() == Some(&key)) => {
                self.with_report(200, &f, Some(("already", json!(true))), None)
            }
            Err(f) => Err(Refusal {
                more: json!({ "project": f.id }),
                ..refuse(
                    409,
                    "nameTaken",
                    format!("Đã có dự án khác tên “{name}”. Chọn tên khác, hoặc mở dự án đó."),
                )
            }),
        }
    }

    /// Stores the project in a file as another one, see [`crate::import`]. It is examined first:
    /// what cannot be answered for is not stored.
    fn import_dock(&self, body: &[u8]) -> Answered {
        let f: DockFile = import::read(body).map_err(|e| invalid(&e))?;
        let e = self.examined(None, &f.draft.spec)?;
        let f = self.store.docks.create(f, &Act::new(PAGE, "Mở từ tệp"))?;
        Self::dock_told(201, &f, &e, None)
    }

    /// The project as it is stored, to be kept elsewhere and brought in again.
    fn dock_file(&self, id: &str) -> Answered {
        let f = self.store.docks.load(id)?;
        let name = format!("{}.lightdock.json", file_stem(&f.name));
        Ok(Reply::file("application/json", &name, f.text()))
    }

    fn rename_dock(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: RenameBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        if self.store.docks.name_taken(id, &name)? {
            let m = format!("Đã có dự án tên “{name}”. Chọn tên khác.");
            return Err(refuse(409, "nameTaken", m));
        }
        let act = who.act(format!("Đổi tên thành “{name}”"));
        let f = self.store.docks.change(id, b.version, &act, |f| {
            f.name = name;
            Ok(())
        })?;
        self.with_report(200, &f, None, None)
    }

    /// Works out a change without making it.
    fn propose_dock(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ProposeBody = parse(body)?;
        let page = who.name == PAGE;
        if b.set.len() > MAX_SET {
            let m = format!("Mỗi đề xuất đổi tối đa {MAX_SET} số liệu.");
            return Err(refuse(400, "badRequest", m));
        }
        if let Some(r) = users_own(&b.set).filter(|_| !page) {
            return Err(r);
        }
        let f = self.store.docks.seen(id, b.version)?;
        let draft = &f.draft;
        let (from_spec, from_locks) = match &b.from {
            Some(r) => {
                let r = f.revision(r).ok_or_else(|| no_revision(r))?;
                (&r.spec, &r.locks)
            }
            None => (&draft.spec, &draft.locks),
        };
        // The locks are the user's, as they stand now: for a program a revision does not bring its
        // own back.
        let from_locks = if page { from_locks } else { &draft.locks };
        let (mut spec, locks) = edited(from_spec, from_locks, &b.set).map_err(refused)?;
        if !page {
            still_measured(&mut spec, &draft.spec);
        }
        let note = b.note.as_deref().map(checked_note).transpose();
        let note = note.map_err(refused)?.filter(|n| *n != draft.note);
        let moved_on = b.from.is_some() && b.from != draft.parent;
        let same = content_hash(&spec) == content_hash(&draft.spec) && locks == draft.locks;
        if same && note.is_none() && !moved_on {
            let m = "Đề xuất này không làm thay đổi gì ở bản nháp.";
            return Err(refuse(422, "noChange", m));
        }
        // The locks hold programs, not the user, who sets them on the page. A program is held to
        // the draft, wherever its figures come from.
        let opened = if page {
            Vec::new()
        } else {
            held(&draft.spec, &spec, &draft.locks)
        };
        let shut: Vec<DockHold> = opened
            .iter()
            .copied()
            .filter(|h| !b.unlock.contains(h))
            .collect();
        if !shut.is_empty() {
            let words: Vec<&str> = shut.iter().map(|h| h.words()).collect();
            return Err(Refusal {
                more: json!({ "locked": shut }),
                ..refuse(
                    423,
                    "locked",
                    format!(
                        "Đang khóa: {}. Chưa ai cho phép đổi phần này.",
                        words.join("; ")
                    ),
                )
            });
        }
        let lane = b.lane.as_ref().map(|l| format!("dock:{}", one_line(l)));
        let e = self.examined(lane.or_else(|| who.lane()).as_deref(), &spec)?;
        usable(&e)?;
        let own = b.label.as_deref().map(one_line).filter(|l| !l.is_empty());
        let label: String = own
            .unwrap_or_else(|| {
                let mut parts = Vec::new();
                parts.extend(b.from.as_ref().map(|r| format!("Sửa tiếp từ {r}")));
                parts.extend((!b.set.is_empty()).then(|| told(&b.set, named)));
                parts.extend(note.as_ref().map(|_| "Ghi chú".to_string()));
                parts.join("; ")
            })
            .chars()
            .take(LABEL)
            .collect();
        let mut p = DockProposal {
            id: String::new(),
            project: id.into(),
            base_version: b.version,
            base: draft_code(draft),
            base_spec: draft.spec.clone(),
            spec,
            locks,
            from: b.from.clone(),
            note,
            label,
            opened,
        };
        p.id = p.code();
        let mut mind: Vec<String> = Vec::new();
        if !p.opened.is_empty() {
            let words: Vec<&str> = p.opened.iter().map(|h| h.words()).collect();
            mind.push(format!(
                "Đổi phần đang khóa, theo lời người gọi là đã được phép: {}.",
                words.join("; ")
            ));
        }
        let faults = e.blocking().count();
        if faults > 0 {
            mind.push(format!(
                "Còn {faults} chỗ chưa đạt. Áp được vào bản nháp, nhưng không xuất được."
            ));
        }
        let cautions = e.findings.iter().filter(|f| !f.severity.blocks());
        mind.extend(cautions.map(|f| format!("{}. {}", f.title, f.message)));
        mind.extend(self.dock_proposals.hold(p.clone(), who.call())?);
        let answer = json!({
            "proposal": {
                "id": p.id,
                "project": p.project,
                "baseVersion": p.base_version,
                "baseContentHash": content_hash(&p.base_spec),
                "contentHash": e.content_hash,
                "status": e.status(),
                "label": p.label,
                "from": p.from,
                "changes": changes(&p.base_spec, &p.spec),
                "elements": moves(&p.base_spec, &p.spec),
                "opened": p.opened,
                "warnings": mind,
            },
            "evaluation": report(&p.spec, &e),
        });
        Ok(Reply::json(200, &answer))
    }

    /// Makes the change a proposal says, if the project is still as it was when it was made. Asked
    /// again, it says when that was done and does nothing.
    fn apply_dock(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ApplyBody = parse(body)?;
        let f = self.store.docks.load(id)?;
        if let Some(e) = f.log.iter().find(|e| e.key.as_ref() == Some(&b.proposal)) {
            let done = json!({ "proposal": b.proposal, "version": e.version, "already": true });
            return self.with_report(200, &f, Some(("applied", done)), None);
        }
        let p = self.dock_proposals.get(&b.proposal);
        let p = p.ok_or_else(|| gone(&b.proposal))?;
        fits(
            (&p.id, &p.project, p.base_version),
            id,
            b.version,
            f.version,
        )?;
        let mut what = p.label.clone();
        if !p.opened.is_empty() {
            let words: Vec<&str> = p.opened.iter().map(|h| h.words()).collect();
            what += &format!(" (được phép đổi {})", words.join("; "));
        }
        let act = Act {
            key: Some(p.id.clone()),
            ..who.act(what)
        };
        let f = self.store.docks.change(id, p.base_version, &act, |f| {
            made_from(&p.base, &draft_code(&f.draft), f.version, &f.log)?;
            if let Some(n) = &p.note {
                f.draft.note.clone_from(n);
            }
            let parent = p.from.clone().or_else(|| f.draft.parent.clone());
            let d = &f.draft;
            if (&p.spec, &p.locks, &parent) != (&d.spec, &d.locks, &d.parent) {
                f.step_to(&p.label, p.spec.clone(), p.locks.clone(), parent);
            }
            Ok(())
        })?;
        let done = json!({ "proposal": p.id, "version": f.version, "already": false });
        self.with_report(200, &f, Some(("applied", done)), None)
    }

    fn step_dock(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: StepBody = parse(body)?;
        // Only to say which step it is: what is written comes from the change below.
        let mut f = self.store.docks.seen(id, b.version)?;
        let step = f.walk(b.forward).map_err(refused)?;
        let way = if b.forward {
            "Làm lại"
        } else {
            "Hoàn tác"
        };
        let act = who.act(format!("{way}: {step}"));
        let f = self.store.docks.change(id, b.version, &act, |f| {
            let locks = f.draft.locks.clone();
            f.walk(b.forward)?;
            // A program takes a step back, not a lock of the user's.
            if who.name != PAGE {
                f.draft.locks = locks;
            }
            Ok(())
        })?;
        self.with_report(200, &f, None, None)
    }

    /// The dock a question names, and only that one: it never falls back to another.
    fn which_dock(
        &self,
        f: &DockFile,
        revision: Option<&str>,
        proposal: Option<&str>,
    ) -> Result<Which, Refusal> {
        Ok(match (revision, proposal) {
            (Some(_), Some(_)) => {
                let m = "Chọn một mốc hoặc một đề xuất, không phải cả hai.";
                return Err(refuse(400, "badRequest", m));
            }
            (Some(id), None) => {
                let r = f.revision(id).ok_or_else(|| no_revision(id))?;
                Which {
                    of: r.id.clone(),
                    spec: r.spec.clone(),
                    outdated: None,
                }
            }
            (None, Some(id)) => {
                let p = self.dock_proposals.get(id).filter(|p| p.project == f.id);
                let p = p.ok_or_else(|| gone(id))?;
                let on = p.base_version != f.version || p.base != draft_code(&f.draft);
                Which {
                    of: p.id,
                    spec: p.spec,
                    outdated: on.then_some(p.base_version),
                }
            }
            (None, None) => Which {
                of: "draft".into(),
                spec: f.draft.spec.clone(),
                outdated: None,
            },
        })
    }

    /// Examines a draft, a revision or a proposal, with `drawn` its meshes too.
    fn evaluate_dock(&self, id: &str, body: &[u8], who: &Program, drawn: bool) -> Answered {
        let b: WhichBody = parse(body)?;
        let f = self.store.docks.load(id)?;
        let w = self.which_dock(&f, b.revision.as_deref(), b.proposal.as_deref())?;
        let lane = b
            .lane
            .as_ref()
            .map(|l| format!("dock-look:{}", one_line(l)));
        let lane = lane.or_else(|| who.lane());
        let (spec, build) = (w.spec.clone(), b.build);
        let (e, made, back) = self.kernel_does(lane.as_deref(), move |ctx| {
            let e = examine(ctx, &spec)?;
            let made = if drawn { Some(meshes(ctx, &e)?) } else { None };
            let back = match &e.made {
                Some((dock, _)) if build => Some(step_read_back(ctx, &spec, dock)?),
                _ => None,
            };
            Ok((e, made, back))
        })?;
        if build {
            buildable(&e)?;
        }
        let mut v = json!({
            "id": f.id,
            "version": f.version,
            "of": w.of,
            "madeFromVersion": w.outdated,
            "status": e.status(),
            "contentHash": e.content_hash,
            "spec": w.spec,
            "evaluation": report(&w.spec, &e),
        });
        if let Some(back) = back {
            v["stepReadBack"] = back;
        }
        if let Some((parts, shared)) = made {
            let one = |m: &lightdock::picture::Mesh| json!({ "glb": base64(&m.glb), "triangles": m.triangles });
            let parts: serde_json::Map<String, Value> =
                parts.iter().map(|(id, m)| ((*id).into(), one(m))).collect();
            v["meshes"] = json!(parts);
            let colour = |id: &&str| ((*id).to_string(), json!(paint(id, false)));
            let colours: serde_json::Map<String, Value> = ELEMENTS.iter().map(colour).collect();
            v["colours"] = json!({ "parts": colours, "lit": paint(LED, true) });
            let rooms = shared.iter().map(|s| {
                json!({ "a": s.a, "b": s.b, "glb": base64(&s.mesh.glb), "triangles": s.mesh.triangles })
            });
            v["shared"] = json!(rooms.collect::<Vec<_>>());
        }
        Ok(Reply::json(200, &v))
    }

    fn preview_dock(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: PreviewBody = parse(body)?;
        let f = self.store.docks.load(id)?;
        let w = self.which_dock(&f, b.revision.as_deref(), b.proposal.as_deref())?;
        let look = Look {
            views: b.views,
            cut: b.cut,
            ghost: b.ghost,
        };
        let mut v = self.drawn(&f, &w, look, None, (b.width, b.height), who)?;
        v["madeFromVersion"] = json!(w.outdated);
        Ok(Reply::json(200, &v))
    }

    /// Pictures of a dock, of the solids the kernel builds for it now. Without those there is no
    /// picture: none is ever kept to be shown again.
    fn drawn(
        &self,
        f: &DockFile,
        w: &Which,
        look: Look,
        playing: Option<Playing>,
        (width, height): (usize, usize),
        who: &Program,
    ) -> Result<Value, Refusal> {
        if look.views.is_empty() || look.views.len() > MAX_VIEWS {
            let m = format!("Mỗi lần xem từ một tới {MAX_VIEWS} hình.");
            return Err(refuse(400, "badRequest", m));
        }
        if let Some(g) = look.ghost.iter().find(|g| !is_element(g)) {
            let m = format!(
                "Không có chi tiết “{}”. Có: {}.",
                one_line(g),
                ELEMENTS.join(", ")
            );
            return Err(refuse(400, "badRequest", m));
        }
        let style = Style {
            width,
            height,
            hidden: false,
        };
        let what = match w.of.as_str() {
            "draft" => format!("DRAFT AT VERSION {}", f.version),
            of if of.starts_with('R') => format!("REVISION {of}"),
            of => format!("PROPOSAL {of}, NOT APPLIED"),
        };
        let hash = content_hash(&w.spec);
        let title = format!("{} {what}, CONTENT {}", f.id, &hash[..12]);
        let spec = w.spec.clone();
        let (e, drawn) = self.kernel_does(who.lane().as_deref(), move |ctx| {
            let e = examine(ctx, &spec)?;
            let drawn = match e.made {
                Some(_) => {
                    let p = playing.as_ref();
                    Some(pictures(ctx, &spec, &e, &look, p, &title, style)?)
                }
                None => None,
            };
            Ok((e, drawn))
        })?;
        buildable(&e)?;
        let (shots, legend) = drawn.unwrap_or_default();
        let pictures = shots_told(&shots);
        Ok(json!({
            "id": f.id,
            "version": f.version,
            "of": w.of,
            "status": e.status(),
            "contentHash": e.content_hash,
            "legend": legend,
            "pictures": pictures,
        }))
    }

    /// One sample of a trace on a dock. It writes nothing.
    fn frame(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: FrameBody = parse(body)?;
        let f = self.store.docks.load(id)?;
        let w = self.which_dock(&f, b.revision.as_deref(), b.proposal.as_deref())?;
        let t = self.trace(&b.trace)?;
        let at = |t: &Trace| {
            t.frame(b.sample).ok_or_else(|| {
                let m = format!(
                    "Trace có mẫu từ 1 tới {}, không có mẫu {}.",
                    t.samples.len(),
                    b.sample
                );
                refuse(422, "noSample", m)
            })
        };
        let now = at(&t.trace)?;
        let compared = match &b.compare_with {
            Some(other) => {
                let o = self.trace(other)?;
                let c = compare(&t.trace, &o.trace)?;
                Some(json!({
                    "trace": trace_told(&o),
                    "frame": at(&o.trace)?,
                    "changes": c.changes,
                    "differ": c.differ,
                }))
            }
            None => None,
        };
        let mut v = if b.views.is_empty() {
            json!({
                "id": f.id,
                "version": f.version,
                "of": w.of,
                "contentHash": content_hash(&w.spec),
            })
        } else {
            let look = Look {
                views: b.views,
                cut: None,
                ghost: b.ghost,
            };
            let playing = Playing {
                trace: t.id.clone(),
                source: t.trace.source,
                frame: now,
            };
            self.drawn(&f, &w, look, Some(playing), (b.width, b.height), who)?
        };
        v["madeFromVersion"] = json!(w.outdated);
        v["label"] = json!(t.trace.source.label());
        v["trace"] = trace_told(&t);
        v["frame"] = json!(now);
        v["led"] = json!({ "element": LED, "signal": SIGNAL, "on": now.on });
        v["sensor"] = json!({ "element": SENSOR, "signal": INPUT, "reading": now.input });
        v["comparedWith"] = json!(compared);
        Ok(Reply::json(200, &v))
    }

    fn compare_docks(&self, id: &str, body: &[u8]) -> Answered {
        let b: CompareBody = parse(body)?;
        let f = self.store.docks.load(id)?;
        let from = f.revision(&b.from).ok_or_else(|| no_revision(&b.from))?;
        let to = self.which_dock(&f, b.to.as_deref(), b.proposal.as_deref())?;
        Ok(Reply::json(
            200,
            &json!({
                "id": f.id,
                "version": f.version,
                "from": { "of": from.id, "contentHash": from.content_hash },
                "to": { "of": to.of, "contentHash": content_hash(&to.spec) },
                "changes": changes(&from.spec, &to.spec),
                "elements": moves(&from.spec, &to.spec),
            }),
        ))
    }

    /// Saves the draft as a revision. Asked again for the same one, it gives that one.
    fn freeze_dock(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: RevisionBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        let f = self.store.docks.load(id)?;
        let same = |f: &DockFile| {
            let mut all = f.revisions.iter();
            let found = all.find(|r| r.name == name && r.content_hash == b.content_hash);
            found.map(|r| r.id.clone())
        };
        if let Some(r) = same(&f) {
            let saved = json!({ "revision": r, "already": true });
            return self.with_report(200, &f, Some(("saved", saved)), None);
        }
        let e = self.examined(who.lane().as_deref(), &f.draft.spec)?;
        let act = who.act(format!("Lưu mốc “{name}”"));
        let done = self.store.docks.change(id, b.version, &act, |f| {
            if e.content_hash != b.content_hash {
                return Err("Bản nháp khác bản đã soát. Hãy soát lại rồi lưu.".into());
            }
            Ok(f.save_revision(&name, &who.name, &e)?)
        });
        let (f, already) = match done {
            Ok(f) => (f, false),
            // The same call, made twice at once: the other one saved it meanwhile.
            Err(StoreError::Conflict { .. }) if same(&self.store.docks.load(id)?).is_some() => {
                (self.store.docks.load(id)?, true)
            }
            Err(e) => return Err(e.into()),
        };
        let saved = json!({ "revision": same(&f), "already": already });
        let status = if already { 200 } else { 201 };
        self.with_report(status, &f, Some(("saved", saved)), None)
    }

    /// Packs a revision, only if it is the one the caller has reviewed. Packed again, it gives the
    /// package it gave before.
    fn pack_dock(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ExportBody = parse(body)?;
        let mut f = self.store.docks.load(id)?;
        let lane = who.lane();
        if b.revision == "draft" {
            let e = self.examined(lane.as_deref(), &f.draft.spec)?;
            if e.passes() {
                let m = "Chỉ xuất được mốc đã lưu. Hãy lưu bản nháp thành một mốc trước.";
                return Err(refuse(422, "notSaved", m));
            }
            return Err(PackageError::Blocked(e.blocking().cloned().collect()).into());
        }
        let r = f
            .revision(&b.revision)
            .ok_or_else(|| no_revision(&b.revision))?;
        if r.content_hash != b.content_hash {
            let m = format!("Mã nội dung không phải của mốc {}.", r.id);
            return Err(refuse(409, "wrongContent", m));
        }
        let saved = Saved {
            project: f.name.clone(),
            revision: r.id.clone(),
            name: r.name.clone(),
            note: r.note.clone(),
            created_at: r.created_at.clone(),
            content_hash: r.content_hash.clone(),
            spec: r.spec.clone(),
        };
        let make = |now: &str| -> Result<_, Refusal> {
            let (saved, now) = (saved.clone(), now.to_string());
            let made =
                self.kernel_does(lane.as_deref(), move |ctx| Ok(package(ctx, &saved, &now)))?;
            Ok(made?)
        };
        let act = who.act(format!("Xuất hồ sơ {}", b.revision));
        let mut fresh = None;
        // Someone else may write between reading the version and noting the export on it: this very
        // export, too, made twice at once. The package is good whether or not the disk took the
        // note of it.
        for _ in 0..5 {
            let mut earlier = f.exports.iter().rev();
            if let Some(x) = earlier.find(|x| x.revision == b.revision) {
                let made = make(&x.exported_at)?;
                if sha256_hex(&made.bytes) == x.package_sha256 {
                    return Ok(handed_over(&made.file_name, made.bytes, f.version));
                }
            }
            let made = match fresh.take() {
                Some(made) => made,
                None => {
                    let now = clock::now();
                    (make(&now)?, now)
                }
            };
            let note = DockExport {
                revision: b.revision.clone(),
                exported_at: made.1.clone(),
                by: who.name.clone(),
                file_name: made.0.file_name.clone(),
                package_sha256: sha256_hex(&made.0.bytes),
            };
            let done = self.store.docks.change(id, f.version, &act, |f| {
                f.note_export(note);
                Ok(())
            });
            match done {
                Ok(f) => return Ok(handed_over(&made.0.file_name, made.0.bytes, f.version)),
                Err(StoreError::Conflict { .. }) => f = self.store.docks.load(id)?,
                Err(e @ StoreError::Canceled) => return Err(e.into()),
                Err(_) => return Ok(handed_over(&made.0.file_name, made.0.bytes, 0)),
            }
            fresh = Some(made);
        }
        let made = fresh.map_or_else(|| make(&clock::now()), |(made, _)| Ok(made))?;
        Ok(handed_over(&made.file_name, made.bytes, 0))
    }
}

/// Pictures as they are given out, each with the code of its file.
pub(crate) fn shots_told(shots: &[(View, Shot)]) -> Vec<Value> {
    let one = |(view, s): &(View, Shot)| {
        json!({
            "view": view.name(),
            "width": s.width,
            "height": s.height,
            "pixelsPerMm": s.scale,
            "notes": s.notes,
            "sha256": sha256_hex(&s.png),
            "png": base64(&s.png),
        })
    };
    shots.iter().map(one).collect()
}

/// A package on its way out, with the version of the project that lists it, 0 where none does.
pub(crate) fn handed_over(file_name: &str, bytes: Vec<u8>, version: u64) -> Reply {
    let mut reply = Reply::file("application/zip", file_name, bytes);
    let version = ("X-Project-Version", version.to_string());
    reply.headers.push(version);
    reply
}
