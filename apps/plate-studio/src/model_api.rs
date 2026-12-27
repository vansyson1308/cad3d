//! What the page and other programs may ask of declared models. A change goes the same two steps as
//! on any other project: a proposal, made of real solids and measured while nothing is stored, and
//! then the word to apply exactly that one. A model that does not add up is no proposal; one the
//! kernel cannot make, or whose parts share room, may be kept to be looked at and is neither saved
//! as a revision nor handed over. Before either, a person says yes to it on the page.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cad3d_model::view::Style;
use lightdock::build::Failure;
use parametric::build::Canceled;
use parametric::diff::{changes, compare};
use parametric::edit::{MAX_EDITS, Set, written};
use parametric::expr::{Kind, MAX_DEPTH, MAX_NODES as MAX_EXPRESSION, OPERATORS};
use parametric::model::{self, EXTENSIONS, Model};
use parametric::moving::pose_hash;
use parametric::package::{APPROVAL_SCHEMA, FAULTS, PackageError, Saved, package};
use parametric::picture::{Look, meshes, paint, pictures, strangers};
use parametric::places::{self, Arrived};
use parametric::problem::{Problem, codes};
use parametric::requirements::{self, HoleKind};
use parametric::resolve::{MAX_BODIES, MAX_COPIES, MAX_PLACED, REACH};
use parametric::review::{Examined, NEAR, NOT_CHECKED, Pair, axes, between, examine};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::agent::{LABEL, MAX_VIEWS, Program, gone, no_revision, refused};
use crate::approval::Of;
use crate::approve::{Shown, Visit};
use crate::claims::{self, Claims, Wrong};
use crate::clock;
use crate::dock_api::{
    ApplyBody, CompareBody, RenameBody, RevisionBody, StepBody, fits, handed_over, shots_told,
};
use crate::docks::checked_note;
use crate::import;
use crate::model::sha256_hex;
use crate::models::{ModelExport, ModelFile, ModelRevision, ModelStep, held};
use crate::motion_api;
use crate::package::file_stem;
use crate::path_api;
use crate::project::{checked_name, one_line};
use crate::proposal::{PutForward, draft_code, id_of, made_from};
use crate::server::{Answered, App, Refusal, Reply, base64, invalid, parse, refuse};
use crate::shelf::{Act, Kept, PAGE, StoreError};
use crate::source::Source;
use crate::sources::{self, Sources};

/// How long the kernel may work on one request. A program is told so before it gives up itself.
pub const PATIENCE: Duration = Duration::from_secs(50);
/// How many models are remembered with all that was found of them.
const REMEMBERED: usize = 6;
/// The most pairs one request has measured.
const MAX_PAIRS: usize = 24;
/// The most places a project may have locked.
const MAX_LOCKS: usize = 100;
/// The most cautions a proposal's warnings give in full.
const MINDED: usize = 8;
/// The most that one refusal tells of what is wrong with the sources.
const MAX_WRONG: usize = 50;

/// A change of a model put forward and not made.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelProposal {
    pub id: String,
    pub project: String,
    /// The version it was made from, the only one it can be applied to.
    pub base_version: u64,
    /// What it was made from, see [`base_of`].
    pub base: String,
    pub model: Model,
    /// The revision it starts from, where that is not the present model.
    pub from: Option<String>,
    pub note: Option<String>,
    pub label: String,
    /// The locked places it changes all the same, on the user's word.
    pub opened: Vec<String>,
    /// Who gave the figures of `model`, as it would be known once this is applied. What is new
    /// among them has no time yet.
    #[serde(default, skip_serializing_if = "Sources::is_empty")]
    pub sources: Sources,
}

impl PutForward for ModelProposal {
    const FILE: &'static str = "models.json";

    fn id(&self) -> &str {
        &self.id
    }

    /// The sources are in it only where there are any, so that one put down before they were kept
    /// still has its id.
    fn code(&self) -> String {
        let mut all = json!([
            "parametric/proposal@1",
            self.project,
            self.base_version,
            self.model,
            self.from,
            self.note,
            self.label,
        ]);
        if let Some(all) = all.as_array_mut().filter(|_| !self.sources.is_empty()) {
            all.push(json!(self.sources));
        }
        id_of(&all)
    }
}

/// A code of the present model of `f` and what goes with it, as [`draft_code`] is of a draft.
fn base_of(f: &ModelFile) -> String {
    let all = (&f.model, &f.parent, &f.note, &f.locks);
    if f.sources.is_empty() {
        draft_code(&all)
    } else {
        draft_code(&(all, &f.sources))
    }
}

/// What was found of the models asked about last, each by the code of its content. The same content
/// is always found the same, so it is made once; what was given up is not kept.
#[derive(Default)]
pub struct Known(Mutex<VecDeque<Arc<Examined>>>);

impl Known {
    pub(crate) fn get(&self, content_hash: &str) -> Option<Arc<Examined>> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let found = all.iter().find(|e| e.content_hash == content_hash);
        found.cloned()
    }

    fn put(&self, e: &Arc<Examined>) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|k| k.content_hash != e.content_hash);
        all.push_back(Arc::clone(e));
        while all.len() > REMEMBERED {
            all.pop_front();
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateBody {
    name: String,
    model: Value,
    /// Who gave which figure, as the program that asks says, see [`sources::claims`].
    #[serde(default)]
    sources: BTreeMap<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ProposeBody {
    pub version: u64,
    /// Places of the model and what to put there.
    #[serde(default)]
    pub set: Set,
    /// A whole model in place of the present one, and no `set`.
    #[serde(default)]
    pub model: Option<Value>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    /// The locked places the user has said may change.
    #[serde(default)]
    pub unlock: BTreeSet<String>,
    /// Who gave which figure, as the program that asks says, see [`sources::claims`].
    #[serde(default)]
    pub sources: BTreeMap<String, Value>,
    /// The page that asks: its newer request takes the place of its older one.
    #[serde(default)]
    pub lane: Option<String>,
}

/// Which model of a project a question is about: a revision's, a proposal's, or the present one.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct WhichBody {
    revision: Option<String>,
    proposal: Option<String>,
    /// Two names of placed parts each: how those two meet, wherever they are.
    measure: Vec<[String; 2]>,
    lane: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewBody {
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    proposal: Option<String>,
    /// Of a model that moves: the driver's angle, in degrees, of the pose to look at.
    #[serde(default)]
    angle: Option<f64>,
    look: Look,
    width: usize,
    height: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocksBody {
    version: u64,
    locks: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportBody {
    revision: String,
    content_hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SheetBody {
    /// A revision by its id, or nothing of the draft.
    revision: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ApproveBody {
    ticket: String,
}

/// The model a question is about.
pub(crate) struct Which {
    /// `draft`, a revision's id or a proposal's.
    pub of: String,
    pub model: Model,
    pub sources: Sources,
    /// The version a proposal was made from, where the project has gone on since.
    pub outdated: Option<u64>,
}

/// A refusal for what is wrong with a model, each thing with its code and place.
pub(crate) fn with_problems(
    status: u16,
    code: &'static str,
    message: String,
    all: &[impl Serialize],
) -> Refusal {
    Refusal {
        more: json!({ "problems": all }),
        ..refuse(status, code, message)
    }
}

pub(crate) fn not_a_model(all: Vec<Problem>) -> Refusal {
    let first = all.first().map(ToString::to_string).unwrap_or_default();
    let m = match all.len() {
        1 => first,
        n => format!("Mô hình có {n} chỗ sai. Chỗ đầu: {first}"),
    };
    with_problems(422, "invalid_model", m, &all)
}

/// What of `m`, which was sent as `sent`, was left out there.
fn arrived(sent: &Value, m: &Model) -> Arrived {
    let of = m
        .target
        .as_ref()
        .map(|t| places::arrived(&sent["target"], t));
    of.unwrap_or_default()
}

/// What was found for a target that was sent: how it is told, what is said of its figures, and how
/// the target came in.
pub(crate) struct Found {
    pub told: Value,
    pub claims: Claims,
    pub arrived: Arrived,
}

/// A model that begins a project, with what is said of its figures and how it came in.
pub(crate) struct Begun<'a> {
    pub name: &'a str,
    pub model: Model,
    pub claims: Claims,
    pub arrived: Arrived,
    pub beside: Option<Beside<'a>>,
}

/// A project that another one is begun beside, in the place of a change to it.
pub(crate) struct Beside<'a> {
    pub file: &'a ModelFile,
    /// Kept with the new one, for whoever opens it.
    pub note: String,
    /// The target was typed on the page, which asks for this in its session.
    pub typed: bool,
}

pub(crate) fn not_sources(mut all: Vec<Wrong>) -> Refusal {
    let first = all.first().map(Wrong::message).unwrap_or_default();
    let m = match all.len() {
        1 => first,
        n => format!("Phần khai nguồn có {n} chỗ sai. Chỗ đầu: {first}"),
    };
    all.truncate(MAX_WRONG);
    with_problems(422, "invalid_sources", m, &all)
}

fn barred(e: &Examined) -> Refusal {
    let all: Vec<&Problem> = e.errors().collect();
    let first = all.first().map(ToString::to_string).unwrap_or_default();
    let m = format!(
        "Mô hình còn {} chỗ chưa đạt nên không lưu mốc hay xuất được. {first}",
        all.len()
    );
    with_problems(422, "blocked", m, &all)
}

fn too_slow() -> Refusal {
    let s = PATIENCE.as_secs();
    refuse(
        422,
        "too_costly",
        format!(
            "Kernel làm quá {s} giây chưa xong nên đã dừng, chưa đổi gì. Giảm số bản sao, số feature hoặc tách thành nhiều dự án."
        ),
    )
}

impl From<PackageError> for Refusal {
    fn from(e: PackageError) -> Refusal {
        let message = e.to_string();
        match &e {
            PackageError::Canceled | PackageError::Kernel(Failure::Canceled) => {
                refuse(409, "superseded", message)
            }
            PackageError::Altered => refuse(422, "altered", message),
            PackageError::Blocked(all) => with_problems(422, "blocked", message, all),
            PackageError::Kernel(_) => refuse(422, "buildFailed", message),
            PackageError::Archive(all) => with_problems(500, "archive", message, all),
        }
    }
}

/// Reads and works out `v`, or says all that is wrong with it.
fn read(v: &Value) -> Result<Model, Refusal> {
    let m = Model::read(v).map_err(not_a_model)?;
    sound(&m)?;
    Ok(m)
}

/// Refuses a model whose figures or references do not add up: there is nothing to make of it.
pub(crate) fn sound(m: &Model) -> Result<(), Refusal> {
    parametric::resolve::resolve(m).map_err(not_a_model)?;
    Ok(())
}

/// What is written down of a project that is begun.
fn begun(name: &str, beside: Option<&Beside>) -> String {
    let from = beside.map(|b| format!(", tách từ “{}” bản {}", b.file.name, b.file.version));
    format!("Tạo dự án “{name}”{}", from.unwrap_or_default())
}

/// Refuses the whole model `new` in place of `old` where it leaves out a block that `old` has: a
/// program that does not know the block would take it away without a word. `null` says it is meant.
fn keeps_blocks(old: &Model, new: &Value) -> Result<(), Refusal> {
    let there = old.value();
    let lost: Vec<&str> = EXTENSIONS
        .into_iter()
        .filter(|k| there.get(k).is_some() && new.get(k).is_none())
        .collect();
    if lost.is_empty() {
        return Ok(());
    }
    let m = format!(
        "Mô hình gửi lên không có {} trong khi dự án đang có. Gửi kèm khối đó, hoặc null nếu người dùng muốn bỏ.",
        lost.join(", ")
    );
    Err(Refusal {
        more: json!({ "missing": lost }),
        ..refuse(422, "block_dropped", m)
    })
}

/// What the schema takes, with every operator and bound. Programs go by this, not by a version.
pub fn limits() -> Value {
    let operators: serde_json::Map<String, Value> = OPERATORS
        .iter()
        .map(|(name, _, least, most, says)| {
            let told = json!({ "least": least, "most": most, "says": says });
            ((*name).into(), told)
        })
        .collect();
    let faults: serde_json::Map<String, Value> = FAULTS
        .iter()
        .map(|(code, when)| ((*code).into(), json!(when)))
        .collect();
    json!({
        "schema": model::SCHEMA,
        "approval": APPROVAL_SCHEMA,
        "units": { "length": "mm", "angle": "degree", "density": "g/cm3", "volume": "mm3" },
        "axes": axes(),
        "parameterKinds": Kind::ALL.map(|k| json!({ "kind": k.name(), "unit": k.symbol() })),
        "operators": operators,
        "loops": ["circle", "polygon", "path"],
        "segments": ["line", "arc"],
        "features": ["extrude", "revolve", "cut", "union", "circular_pattern"],
        "placement": ["translate", "rotate", "pattern"],
        "notOffered": {
            "sweep": "Kernel có, chưa qua MCP: chưa kiểm đủ để quảng bá.",
            "fillet": "Kernel có, chưa qua MCP: chưa kiểm đủ để quảng bá.",
            "chamfer": "Kernel có, chưa qua MCP: chưa kiểm đủ để quảng bá.",
            "linearPattern": "Chưa có. Vẽ từng biên dạng hay đặt từng chỗ; hai bản đối nhau thì pattern tròn hai bản, bước 180 độ.",
            "mirror": "Chưa có. Vẽ chi tiết đối xứng thành một chi tiết riêng.",
        },
        "motion": motion_api::limits(),
        "path": path_api::limits(),
        "requirements": {
            "schema": requirements::SCHEMA,
            "kinds": HoleKind::ALL.map(HoleKind::name),
            "holes": requirements::MAX_HOLES,
            "walls": requirements::MAX_WALLS,
            "pointsPerHole": requirements::MAX_AT,
            "toleranceMm": requirements::TOLERANCE,
            "toleranceMmFromTo": requirements::TOLERANCES,
        },
        "limits": {
            "bytes": model::MAX_BYTES,
            "parameters": model::MAX_PARAMETERS,
            "parts": model::MAX_PARTS,
            "profilesPerPart": model::MAX_PROFILES,
            "featuresPerPart": model::MAX_FEATURES,
            "loopsPerProfile": model::MAX_LOOPS,
            "segmentsPerLoop": model::MAX_SEGMENTS,
            "occurrences": model::MAX_OCCURRENCES,
            "placementSteps": model::MAX_MOVES,
            "copiesPerPattern": MAX_COPIES,
            "bodiesPerPart": MAX_BODIES,
            "placedParts": MAX_PLACED,
            "expressionNodes": MAX_EXPRESSION,
            "expressionDepth": MAX_DEPTH,
            "expressionNodesInAll": model::MAX_NODES,
            "coordinateMm": REACH,
            "editsPerProposal": MAX_EDITS,
            "pairsPerMeasure": MAX_PAIRS,
            "viewsPerPreview": MAX_VIEWS,
            "kernelSeconds": PATIENCE.as_secs(),
        },
        "pairsNearMm": NEAR,
        "problemCodes": codes(),
        "packageFaults": faults,
        "notChecked": NOT_CHECKED,
    })
}

impl App {
    fn model_revision(&self, f: &ModelFile, r: &ModelRevision) -> Value {
        json!({
            "id": r.id,
            "name": r.name,
            "createdAt": r.created_at,
            "by": r.by,
            "parent": r.parent,
            "note": r.note,
            "contentHash": r.content_hash,
            "status": r.status,
            "approval": f.told(&self.store.approvals, Some(&r.id)),
        })
    }

    /// A stored model as it is given out, without the models of the steps and revisions behind it.
    fn model_shown(&self, f: &ModelFile) -> Value {
        let labels = |steps: &[ModelStep]| -> Vec<String> {
            steps.iter().map(|s| s.label.clone()).collect()
        };
        let revisions = f.revisions.iter().map(|r| self.model_revision(f, r));
        json!({
            "kind": ModelFile::KIND,
            "id": f.id,
            "version": f.version,
            "savedAt": f.saved_at,
            "name": f.name,
            "draft": { "model": f.model, "parent": f.parent, "note": f.note },
            "contentHash": f.model.content_hash(),
            "designVersion": f.design_version,
            "valueOrigins": sources::told(&f.model, &f.sources),
            "locks": f.locks,
            "approval": f.told(&self.store.approvals, None),
            "revisions": revisions.collect::<Vec<_>>(),
            "undo": labels(&f.undo),
            "redo": labels(&f.redo),
            "exports": f.exports,
            "log": f.log,
        })
    }

    pub(crate) fn models(
        &self,
        method: &str,
        path: &[&str],
        body: &[u8],
        who: &Program,
        visit: &Visit,
    ) -> Answered {
        let page = who.name == PAGE;
        match (method, path) {
            ("GET", [] | [""]) => self.list_models(),
            ("POST", [] | [""]) => self.begin_model(body, who),
            ("GET", ["limits"]) => Ok(Reply::json(200, &limits())),
            ("POST", ["import"]) if page => self.import_model(body),
            ("POST", ["synthesize"]) => self.synthesize_path(body, who, visit),
            ("GET", [id, "file"]) if page => self.model_file(id),
            ("GET", [id]) => {
                let f = self.store.models.load(id)?;
                let e = self.examined_model(who.lane().as_deref(), &f.model)?;
                let scope = self.scope_of(&e, who.lane().as_deref())?;
                // A still model is told as it always was.
                let scope = (!scope.is_null()).then_some(("scope", scope));
                Ok(self.model_told(200, &f, &e, scope))
            }
            ("PUT", [id, "name"]) => self.rename_model(id, body, who),
            ("PUT", [id, "locks"]) if page => self.lock_model(id, body, who),
            ("POST", [id, "propose"]) => self.propose_model(id, body, who, visit),
            ("POST", [id, "apply"]) => self.apply_model(id, body, who, visit),
            ("POST", [id, "step"]) => self.step_model(id, body, who),
            ("POST", [id, "evaluate"]) => self.evaluate_model(id, body, who, false),
            ("POST", [id, "look"]) => self.evaluate_model(id, body, who, true),
            ("POST", [id, "preview"]) => self.preview_model(id, body, who),
            ("POST", [id, "compare"]) => self.compare_models(id, body, who),
            ("POST", [id, "revisions"]) => self.freeze_model(id, body, who),
            ("POST", [id, "export"]) => self.pack_model(id, body, who),
            ("POST", [id, "path"]) => self.check_path(id, body, who),
            ("POST", [id, "motion", "solve"]) => self.solve_motion(id, body, who),
            ("POST", [id, "motion", "export"]) => self.export_motion(id, body, who),
            ("POST", [id, "motion", "scan"]) => self.scan_motion(id, body, who),
            ("GET" | "POST", [id, "motion", "scan", scan]) => self.look_at_scan(id, scan, body),
            ("POST", [id, "motion", "scan", scan, "cancel"]) => self.cancel_scan(id, scan),
            ("POST", [id, "approval", "sheet"]) if page => self.model_sheet(id, body, who, visit),
            ("POST", [id, "approval"]) if page => self.approve_model(id, body, who, visit),
            _ => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
        }
    }

    fn list_models(&self) -> Answered {
        let mut all: Vec<Value> = self
            .store
            .models
            .all()?
            .into_iter()
            .map(|(id, kept)| match kept {
                Ok(f) => json!({
                    "kind": ModelFile::KIND,
                    "id": id,
                    "version": f.version,
                    "name": f.name,
                    "savedAt": f.saved_at,
                    "revisions": f.revisions.len(),
                    "approval": f.standing(&self.store.approvals, None).state,
                    "problem": null,
                }),
                Err(e) => json!({
                    "kind": ModelFile::KIND,
                    "id": id,
                    "version": 0,
                    "name": id,
                    "savedAt": "",
                    "revisions": 0,
                    "approval": null,
                    "problem": e.to_string(),
                }),
            })
            .collect();
        all.sort_by(|a, b| {
            let at = |v: &Value| v["savedAt"].as_str().unwrap_or_default().to_string();
            at(b).cmp(&at(a))
        });
        Ok(Reply::json(200, &json!({ "models": all })))
    }

    /// Has the kernel do `work` in its turn, and stops it where it takes too long.
    pub(crate) fn kernel_within<T: Send + 'static>(
        &self,
        lane: Option<&str>,
        work: impl FnOnce(&Ctx) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Refusal> {
        let late = Arc::new(AtomicBool::new(false));
        let told = Arc::clone(&late);
        let done = self.kernel_does(lane, move |ctx| {
            let (done, waits) = channel::<()>();
            std::thread::scope(|s| {
                s.spawn(move || {
                    if waits.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout) {
                        told.store(true, Ordering::SeqCst);
                        ctx.cancel();
                    }
                });
                // Dropped as the work ends, whichever way it does.
                let _done = done;
                work(ctx)
            })
        });
        match done {
            Err(_) if late.load(Ordering::SeqCst) => Err(too_slow()),
            done => done,
        }
    }

    pub(crate) fn examined_model(
        &self,
        lane: Option<&str>,
        m: &Model,
    ) -> Result<Arc<Examined>, Refusal> {
        if let Some(e) = self.known_models.get(&m.content_hash()) {
            return Ok(e);
        }
        let m = m.clone();
        let e = self.kernel_within(lane, move |ctx| {
            examine(ctx, &m).map_err(|Canceled| Failure::Canceled)
        })?;
        let e = Arc::new(e);
        self.known_models.put(&e);
        Ok(e)
    }

    /// A stored model with what is found of it. `more` goes in beside.
    fn model_with_report(
        &self,
        status: u16,
        f: &ModelFile,
        more: impl IntoIterator<Item = (&'static str, Value)>,
        who: &Program,
    ) -> Answered {
        let e = self.examined_model(who.lane().as_deref(), &f.model)?;
        Ok(self.model_told(status, f, &e, more))
    }

    /// The same with what is found of it at hand.
    fn model_told(
        &self,
        status: u16,
        f: &ModelFile,
        e: &Examined,
        more: impl IntoIterator<Item = (&'static str, Value)>,
    ) -> Reply {
        let mut v = self.model_shown(f);
        v["evaluation"] = e.report();
        for (name, value) in more {
            v[name] = value;
        }
        Reply::json(status, &v)
    }

    /// Starts a project. Asked again for the same one, it gives that one and makes no other.
    fn begin_model(&self, body: &[u8], who: &Program) -> Answered {
        let b: CreateBody = parse(body)?;
        let m = read(&b.model)?;
        let arrived = arrived(&b.model, &m);
        let claims = claims::claims(&b.sources, &m, &arrived).map_err(not_sources)?;
        let new = Begun {
            name: &b.name,
            model: m,
            claims,
            arrived,
            beside: None,
        };
        self.start_model(new, who, Vec::new())
    }

    /// The same with the model at hand, `more` beside it in the answer.
    pub(crate) fn start_model(
        &self,
        new: Begun,
        who: &Program,
        more: Vec<(&'static str, Value)>,
    ) -> Answered {
        let Begun {
            claims,
            arrived,
            beside,
            ..
        } = new;
        let (name, m) = (checked_name(new.name).map_err(refused)?, new.model);
        let mut given = match &beside {
            Some(b) => sources::branched(&b.file.sources, &b.file.model, &m, &arrived, 1),
            None => sources::carried(&Sources::new(), None, &m, &arrived, 1),
        };
        if let Some(b) = beside.as_ref().filter(|b| b.typed) {
            sources::typed_target(&mut given, &b.file.model, &m, 1);
        }
        sources::said(&mut given, claims, &m, 1).map_err(not_sources)?;
        let e = self.examined_model(who.lane().as_deref(), &m)?;
        // Not what was said of its figures: the same name and model is the same project.
        // Made beside another it is only that where it was made beside the same.
        let of = beside
            .as_ref()
            .map(|b| format!("\n{} {}", b.file.id, b.file.version));
        let of = of.unwrap_or_default();
        let key = sha256_hex(format!("create model\n{name}\n{}{of}", e.content_hash).as_bytes());
        let act = Act {
            key: Some(key.clone()),
            ..Act::new(&who.name, begun(&name, beside.as_ref()))
        };
        let mut new = ModelFile::new(&name, m);
        let typed = beside.as_ref().is_some_and(|b| b.typed);
        new.note = beside.map(|b| b.note).unwrap_or_default();
        new.sources = sources::settled(&given, &clock::now(), typed);
        if who.name == PAGE {
            // The page means another each time it asks.
            let f = self.store.models.create(new, &act)?;
            return Ok(self.model_told(201, &f, &e, more));
        }
        match self.store.models.create_named(new, &act)? {
            Ok(f) => Ok(self.model_told(201, &f, &e, more)),
            Err(f) if f.log.iter().any(|l| l.key.as_ref() == Some(&key)) => {
                let already = ("already", json!(true));
                self.model_with_report(200, &f, more.into_iter().chain([already]), who)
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

    /// Stores the project in a file as another one, see [`crate::import`]. Nobody here said yes to
    /// anything of it.
    fn import_model(&self, body: &[u8]) -> Answered {
        let f: ModelFile = import::read(body).map_err(|e| invalid(&e))?;
        sound(&f.model)?;
        let e = self.examined_model(None, &f.model)?;
        let f = self.store.models.create(f, &Act::new(PAGE, "Mở từ tệp"))?;
        Ok(self.model_told(201, &f, &e, None))
    }

    /// The project as it is stored, to be kept elsewhere and brought in again.
    fn model_file(&self, id: &str) -> Answered {
        let f = self.store.models.load(id)?;
        let name = format!("{}.parametric.json", file_stem(&f.name));
        Ok(Reply::file("application/json", &name, f.text()))
    }

    fn rename_model(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: RenameBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        if self.store.models.name_taken(id, &name)? {
            let m = format!("Đã có dự án tên “{name}”. Chọn tên khác.");
            return Err(refuse(409, "nameTaken", m));
        }
        let act = Act::new(&who.name, format!("Đổi tên thành “{name}”"));
        let f = self.store.models.change(id, b.version, &act, |f| {
            f.name = name;
            Ok(())
        })?;
        self.model_with_report(200, &f, None, who)
    }

    /// Puts the places only the user changes in place of the ones before.
    fn lock_model(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: LocksBody = parse(body)?;
        if b.locks.len() > MAX_LOCKS {
            let m = format!("Mỗi dự án khóa tối đa {MAX_LOCKS} chỗ.");
            return Err(refused(m));
        }
        let act = Act::new(&who.name, "Đổi các phần đang khóa");
        let f = self.store.models.change(id, b.version, &act, |f| {
            let there = f.model.value();
            // One that was locked may be gone since; a new one must be there.
            let strange = b.locks.difference(&f.locks).find(|l| {
                let place = format!("/{}", l.replace('.', "/"));
                l.is_empty() || there.pointer(&place).is_none()
            });
            if let Some(l) = strange {
                return Err(format!("Không có “{l}” trong mô hình để khóa.").into());
            }
            f.locks = b.locks;
            Ok(())
        })?;
        self.model_with_report(200, &f, None, who)
    }

    /// Works out a change without making it.
    fn propose_model(&self, id: &str, body: &[u8], who: &Program, visit: &Visit) -> Answered {
        self.proposed_model(id, parse(body)?, None, who, visit)
    }

    /// The same of a change at hand, `more` beside the proposal in the answer.
    pub(crate) fn proposed_model(
        &self,
        id: &str,
        b: ProposeBody,
        found: Option<Found>,
        who: &Program,
        visit: &Visit,
    ) -> Answered {
        if b.model.is_some() && !b.set.is_empty() {
            let m = "Gửi “model” là cả mô hình, hoặc “set” là các chỗ cần đổi, không phải cả hai.";
            return Err(refuse(400, "badRequest", m));
        }
        let f = self.store.models.seen(id, b.version)?;
        let (start, known) = match &b.from {
            Some(r) => {
                let r = f.revision(r).ok_or_else(|| no_revision(r))?;
                (&r.model, &r.sources)
            }
            None => (&f.model, &f.sources),
        };
        if let Some(v) = &b.model {
            keeps_blocks(start, v)?;
        }
        let sent = match b.model.clone() {
            Some(v) => v,
            None => written(start, &b.set).map_err(not_a_model)?,
        };
        let m = Model::read(&sent).map_err(not_a_model)?;
        sound(&m)?;
        let note = b.note.as_deref().map(checked_note).transpose();
        let note = note.map_err(refused)?.filter(|n| *n != f.note);
        let moved_on = b.from.is_some() && b.from != f.parent;
        let version = b.version + 1;
        let (claims, arrived, more) = match found {
            Some(f) => (f.claims, f.arrived, Some(f.told)),
            None => {
                let how = arrived(&sent, &m);
                // What is there already was left out by nobody, however it is sent again.
                let none = Arrived::default();
                let of = if m.target == start.target {
                    &none
                } else {
                    &how
                };
                let claims = claims::claims(&b.sources, &m, of).map_err(not_sources)?;
                (claims, how, None)
            }
        };
        let mut given = sources::carried(known, Some(start), &m, &arrived, version);
        // A whole model was brought from somewhere, not typed.
        let by_hand = b.model.is_none() || more.is_some();
        let typed = who.name == PAGE && by_hand && self.page_only(visit).is_ok();
        if typed && more.is_some() {
            sources::typed_target(&mut given, start, &m, version);
        } else if typed {
            sources::typed(&mut given, start, &m, version);
        }
        let of_claims: Vec<String> = claims.iter().map(|c| c.id.clone()).collect();
        let seen = sources::said(&mut given, claims, &m, version).map_err(not_sources)?;
        if m == f.model && note.is_none() && !moved_on && given == f.sources {
            let m = "Đề xuất này không làm thay đổi gì.";
            return Err(refuse(422, "noChange", m));
        }
        let paths = changed(&f.model, &m);
        let mut opened = Vec::new();
        if who.name != PAGE {
            opened = held(&f.locks, &paths);
            let shut: Vec<&String> = opened.iter().filter(|l| !b.unlock.contains(*l)).collect();
            if !shut.is_empty() {
                let words: Vec<&str> = shut.iter().map(|l| l.as_str()).collect();
                let m = format!(
                    "Người dùng đang khóa: {}. Chưa ai cho phép đổi phần này.",
                    words.join(", ")
                );
                return Err(Refusal {
                    more: json!({ "locked": shut }),
                    ..refuse(423, "locked", m)
                });
            }
        }
        let lane = b.lane.as_ref().map(|l| format!("model:{}", one_line(l)));
        let lane = lane.or_else(|| who.lane());
        let was = self.examined_model(lane.as_deref(), &f.model)?;
        let e = self.examined_model(lane.as_deref(), &m)?;
        let own = b.label.as_deref().map(one_line).filter(|l| !l.is_empty());
        let words = own.unwrap_or_else(|| {
            let mut parts = Vec::new();
            parts.extend(b.from.as_ref().map(|r| format!("Sửa tiếp từ {r}")));
            parts.extend(match b.model {
                Some(_) => Some("Thay cả mô hình".into()),
                None if b.set.is_empty() => None,
                None => Some(told(&b.set)),
            });
            parts.extend(note.as_ref().map(|_| "Ghi chú".to_string()));
            if parts.is_empty() {
                parts.push(format!("Khai nguồn của {}", some_of(&of_claims)));
            }
            parts.join("; ")
        });
        let mut p = ModelProposal {
            id: String::new(),
            project: id.into(),
            base_version: b.version,
            base: base_of(&f),
            model: m,
            from: b.from,
            note,
            label: words.chars().take(LABEL).collect(),
            opened,
            sources: given,
        };
        p.id = p.code();
        let mut mind: Vec<String> = Vec::new();
        if !p.opened.is_empty() {
            mind.push(format!(
                "Đổi phần đang khóa, theo lời người gọi là đã được phép: {}.",
                p.opened.join(", ")
            ));
        }
        mind.extend(of_sources(&f, &p, &of_claims, &seen));
        let faults = e.errors().count();
        if faults > 0 {
            mind.push(format!(
                "Còn {faults} chỗ chưa đạt. Áp được vào bản nháp để xem, nhưng không duyệt, lưu mốc hay xuất được."
            ));
        }
        // What bars nothing and still is hardly meant, such as a cut that meets no material.
        let odd: Vec<String> = e.cautions().map(|p| p.to_string()).collect();
        mind.extend(odd.iter().take(MINDED).cloned());
        if odd.len() > MINDED {
            mind.push(format!("Còn {} chỗ cần để ý nữa.", odd.len() - MINDED));
        }
        mind.extend(self.model_proposals.hold(p.clone()));
        let mut answer = json!({
            "proposal": {
                "id": p.id,
                "project": p.project,
                "baseVersion": p.base_version,
                "baseContentHash": f.model.content_hash(),
                "contentHash": e.content_hash,
                "status": e.status(),
                "label": p.label,
                "from": p.from,
                "difference": compare((&f.model, &was), (&p.model, &e)),
                "valueOrigins": sources::told(&p.model, &p.sources),
                "opened": p.opened,
                "warnings": mind,
            },
            "evaluation": e.report(),
        });
        if let Some(v) = more {
            answer["synthesis"] = v;
        }
        let mut reply = Reply::json(200, &answer);
        if typed {
            // To apply it as typed there the page needs a session, and it may have opened no sheet.
            self.seated(visit, &mut reply)?;
        }
        Ok(reply)
    }

    /// Makes the change a proposal says, if the project is still as it was when it was made. Asked
    /// again, it says when that was done and does nothing.
    fn apply_model(&self, id: &str, body: &[u8], who: &Program, visit: &Visit) -> Answered {
        let b: ApplyBody = parse(body)?;
        let f = self.store.models.load(id)?;
        if let Some(e) = f.log.iter().find(|e| e.key.as_ref() == Some(&b.proposal)) {
            let done = json!({ "proposal": b.proposal, "version": e.version, "already": true });
            return self.model_with_report(200, &f, Some(("applied", done)), who);
        }
        let p = self.model_proposals.get(&b.proposal);
        let p = p.ok_or_else(|| gone(&b.proposal))?;
        fits(
            (&p.id, &p.project, p.base_version),
            id,
            b.version,
            f.version,
        )?;
        let mut what = p.label.clone();
        if !p.opened.is_empty() {
            what += " (được phép đổi phần đang khóa)";
        }
        let act = Act {
            key: Some(p.id.clone()),
            ..Act::new(&who.name, what)
        };
        let by_page = who.name == PAGE && self.sitting(visit).is_ok();
        let given = sources::settled(&p.sources, &clock::now(), by_page);
        let f = self.store.models.change(id, p.base_version, &act, |f| {
            made_from(&p.base, &base_of(f), f.version, &f.log)?;
            if let Some(n) = &p.note {
                f.note.clone_from(n);
            }
            let parent = p.from.clone().or_else(|| f.parent.clone());
            if (&p.model, &parent) != (&f.model, &f.parent) {
                f.step_to(&p.label, p.model.clone(), parent, given);
            } else {
                f.sources = given;
            }
            Ok(())
        })?;
        let done = json!({ "proposal": p.id, "version": f.version, "already": false });
        self.model_with_report(200, &f, Some(("applied", done)), who)
    }

    fn step_model(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: StepBody = parse(body)?;
        // Only to say which step it is: what is written comes from the change below.
        let mut f = self.store.models.seen(id, b.version)?;
        let was = f.model.clone();
        let step = f.walk(b.forward).map_err(refused)?;
        let shut = held(&f.locks, &changed(&was, &f.model));
        if who.name != PAGE && !shut.is_empty() {
            let m = format!(
                "Bước này đổi phần người dùng đang khóa: {}. Làm bước đó trên trang.",
                shut.join(", ")
            );
            return Err(Refusal {
                more: json!({ "locked": shut }),
                ..refuse(423, "stepLocked", m)
            });
        }
        let way = if b.forward {
            "Làm lại"
        } else {
            "Hoàn tác"
        };
        let act = Act::new(&who.name, format!("{way}: {step}"));
        let f = self.store.models.change(id, b.version, &act, |f| {
            f.walk(b.forward)?;
            Ok(())
        })?;
        self.model_with_report(200, &f, None, who)
    }

    /// The model a question names, and only that: it never falls back to another.
    pub(crate) fn which_model(
        &self,
        f: &ModelFile,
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
                    model: r.model.clone(),
                    sources: r.sources.clone(),
                    outdated: None,
                }
            }
            (None, Some(id)) => {
                let p = self.model_proposals.get(id).filter(|p| p.project == f.id);
                let p = p.ok_or_else(|| gone(id))?;
                let on = p.base_version != f.version || p.base != base_of(f);
                Which {
                    of: p.id,
                    model: p.model,
                    sources: p.sources,
                    outdated: on.then_some(p.base_version),
                }
            }
            (None, None) => Which {
                of: "draft".into(),
                model: f.model.clone(),
                sources: f.sources.clone(),
                outdated: None,
            },
        })
    }

    /// Examines the present model, a revision's or a proposal's, with `drawn` its meshes too.
    fn evaluate_model(&self, id: &str, body: &[u8], who: &Program, drawn: bool) -> Answered {
        let b: WhichBody = parse(body)?;
        let f = self.store.models.load(id)?;
        let w = self.which_model(&f, b.revision.as_deref(), b.proposal.as_deref())?;
        let lane = b.lane.map(|l| format!("model-look:{}", one_line(&l)));
        let lane = lane.or_else(|| who.lane());
        let e = self.examined_model(lane.as_deref(), &w.model)?;
        let mut v = json!({
            "id": f.id,
            "version": f.version,
            "of": w.of,
            "madeFromVersion": w.outdated,
            "status": e.status(),
            "contentHash": e.content_hash,
            "model": w.model,
            "valueOrigins": sources::told(&w.model, &w.sources),
            "evaluation": e.report(),
        });
        if !b.measure.is_empty() {
            v["measured"] = json!(self.measured_pairs(&e, b.measure, lane.as_deref())?);
        }
        if drawn {
            let of = Arc::clone(&e);
            let (parts, shared) =
                self.kernel_within(lane.as_deref(), move |ctx| meshes(ctx, &of))?;
            let color = |id: &str| paint(e.parts.iter().position(|p| p.id == id).unwrap_or(0));
            let part = |(id, m): &(String, lightdock::picture::Mesh)| {
                json!({
                    "part": id,
                    "color": color(id),
                    "glb": base64(&m.glb),
                    "triangles": m.triangles,
                })
            };
            let shared = shared.iter().map(
                |s| json!({ "a": s.a, "b": s.b, "glb": base64(&s.mesh.glb), "triangles": s.mesh.triangles }),
            );
            v["meshes"] = json!({
                "parts": parts.iter().map(part).collect::<Vec<_>>(),
                "shared": shared.collect::<Vec<_>>(),
            });
        }
        Ok(Reply::json(200, &v))
    }

    /// How each two placed parts of `pairs` meet.
    fn measured_pairs(
        &self,
        e: &Arc<Examined>,
        pairs: Vec<[String; 2]>,
        lane: Option<&str>,
    ) -> Result<Vec<Pair>, Refusal> {
        if pairs.len() > MAX_PAIRS {
            let m = format!("Mỗi lần đo tối đa {MAX_PAIRS} cặp.");
            return Err(refuse(400, "badRequest", m));
        }
        for id in pairs.iter().flatten() {
            let placed = e.placed().iter().find(|p| p.id == *id);
            if placed.is_none_or(|p| e.part(&p.part).is_none_or(|p| p.body.is_none())) {
                let there: Vec<&str> = e.placed().iter().map(|p| p.id.as_str()).collect();
                let m = format!(
                    "Không có khối nào tên “{id}” trong cụm. Các tên đo được: {}.",
                    there.join(", ")
                );
                return Err(refuse(422, "no_such_placed", m));
            }
        }
        if let Some([a, _]) = pairs.iter().find(|[a, b]| a == b) {
            let m = format!("“{a}” được đo với chính nó.");
            return Err(refuse(400, "badRequest", m));
        }
        let e = Arc::clone(e);
        self.kernel_within(lane, move |ctx| {
            let at = lightdock::build::at("Đo khoảng cách");
            let there = |id: &str| {
                let p = e.placed().iter().find(|p| p.id == id);
                p.and_then(|p| e.there(p)).expect("looked for above")
            };
            let one = |[a, b]: &[String; 2]| between(ctx, (a, &there(a)), (b, &there(b)));
            pairs
                .iter()
                .map(one)
                .collect::<Result<Vec<_>, _>>()
                .map_err(at)
        })
    }

    fn preview_model(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: PreviewBody = parse(body)?;
        let f = self.store.models.load(id)?;
        let w = self.which_model(&f, b.revision.as_deref(), b.proposal.as_deref())?;
        let views = b.look.views.len();
        if views == 0 || views > MAX_VIEWS {
            let m = format!("Mỗi lần xem từ một tới {MAX_VIEWS} hình.");
            return Err(refuse(400, "badRequest", m));
        }
        let lane = who.lane();
        let e = self.examined_model(lane.as_deref(), &w.model)?;
        let strange = strangers(&e, &b.look);
        if !strange.is_empty() {
            let m = format!(
                "Không có chi tiết hay vị trí nào tên {}.",
                strange.join(", ")
            );
            return Err(refuse(422, "no_such_placed", m));
        }
        if e.parts.iter().all(|p| p.body.is_none()) {
            return Err(barred(&e));
        }
        let e = match b.angle {
            Some(a) => self.posed(&e, a, lane.as_deref())?,
            None => e,
        };
        let what = match w.of.as_str() {
            "draft" => format!("VERSION {}", f.version),
            of if of.starts_with('R') => format!("REVISION {of}"),
            of => format!("PROPOSAL {of}, NOT APPLIED"),
        };
        let at = b.angle.map(|a| format!(", ANGLE {a}")).unwrap_or_default();
        let title = format!("{} {what}{at}, CONTENT {}", f.id, &e.content_hash[..12]);
        let style = Style {
            width: b.width,
            height: b.height,
            hidden: false,
        };
        let of = Arc::clone(&e);
        let (shots, legend) = self.kernel_within(lane.as_deref(), move |ctx| {
            pictures(ctx, &of, &b.look, &title, style)
        })?;
        let missing = e.parts.iter().filter(|p| p.body.is_none());
        let mut out = json!({
                "id": f.id,
                "version": f.version,
                "of": w.of,
                "madeFromVersion": w.outdated,
                "status": e.status(),
                "contentHash": e.content_hash,
                "notDrawn": missing.map(|p| p.id.as_str()).collect::<Vec<_>>(),
                "problems": e.problems,
                "legend": legend,
                "pictures": shots_told(&shots),
        });
        if let Some(a) = b.angle {
            out["angle"] = json!(a);
            out["poseHash"] = json!(pose_hash(&e.content_hash, a));
        }
        Ok(Reply::json(200, &out))
    }

    fn compare_models(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: CompareBody = parse(body)?;
        let f = self.store.models.load(id)?;
        let from = f.revision(&b.from).ok_or_else(|| no_revision(&b.from))?;
        let to = self.which_model(&f, b.to.as_deref(), b.proposal.as_deref())?;
        let lane = who.lane();
        let was = self.examined_model(lane.as_deref(), &from.model)?;
        let is = self.examined_model(lane.as_deref(), &to.model)?;
        let v = json!({
            "id": f.id,
            "version": f.version,
            "from": { "of": from.id, "contentHash": from.content_hash },
            "to": { "of": to.of, "contentHash": is.content_hash },
            "difference": compare((&from.model, &was), (&to.model, &is)),
        });
        Ok(Reply::json(200, &v))
    }

    /// Keeps the present model as a revision, once a person has said yes to it. Asked again for the
    /// same one, it says which that is.
    fn freeze_model(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: RevisionBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        let f = self.store.models.load(id)?;
        let same = |f: &ModelFile| {
            let mut all = f.revisions.iter();
            let found = all.find(|r| r.name == name && r.content_hash == b.content_hash);
            found.map(|r| r.id.clone())
        };
        if let Some(r) = same(&f) {
            let saved = json!({ "revision": r, "already": true });
            return self.model_with_report(200, &f, Some(("saved", saved)), who);
        }
        let e = self.examined_model(who.lane().as_deref(), &f.model)?;
        // Nobody is sent to approve what cannot be saved anyway.
        if e.content_hash == b.content_hash && !e.passes() {
            return Err(barred(&e));
        }
        let act = Act::new(&who.name, format!("Lưu mốc “{name}”"));
        let done = self.store.models.change(id, b.version, &act, |f| {
            if f.model.content_hash() != b.content_hash {
                return Err("Bản nháp khác bản đã soát. Hãy soát lại rồi lưu.".into());
            }
            f.save_revision(&name, &who.name, &e, &self.store.approvals)
        });
        let (f, already) = match done {
            Ok(f) => (f, false),
            // The same call, made twice at once: the other one saved it meanwhile.
            Err(StoreError::Conflict { .. }) if same(&self.store.models.load(id)?).is_some() => {
                (self.store.models.load(id)?, true)
            }
            Err(e) => return Err(e.into()),
        };
        let saved = json!({ "revision": same(&f), "already": already });
        let status = if already { 200 } else { 201 };
        self.model_with_report(status, &f, Some(("saved", saved)), who)
    }

    /// Hands over the files of a saved revision that a person said yes to.
    fn pack_model(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ExportBody = parse(body)?;
        let mut f = self.store.models.load(id)?;
        let lane = who.lane();
        if b.revision == "draft" {
            let e = self.examined_model(lane.as_deref(), &f.model)?;
            if e.passes() {
                let m = "Chỉ xuất được mốc đã lưu. Hãy lưu bản nháp thành một mốc trước.";
                return Err(refuse(422, "notSaved", m));
            }
            return Err(barred(&e));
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
            model: r.model.value(),
        };
        let yes = f.evidence(&self.store.approvals, &b.revision)?;
        let sources = (yes.sources_sha256.is_some()).then(|| f.record(Some(&b.revision)));
        let make = |now: &str| -> Result<_, Refusal> {
            let (saved, yes, now) = (saved.clone(), yes.clone(), now.to_string());
            let sources = sources.clone();
            let made = self.kernel_within(lane.as_deref(), move |ctx| {
                Ok(package(ctx, &saved, &yes, sources.as_ref(), &now))
            })?;
            Ok(made?)
        };
        let act = Act::new(&who.name, format!("Xuất hồ sơ {}", b.revision));
        let mut fresh = None;
        // As with a digit: someone else may write between reading the version and noting the export
        // on it. The package is good whether or not the disk took the note of it.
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
            let note = ModelExport {
                revision: b.revision.clone(),
                exported_at: made.1.clone(),
                by: who.name.clone(),
                file_name: made.0.file_name.clone(),
                package_sha256: sha256_hex(&made.0.bytes),
            };
            let done = self.store.models.change(id, f.version, &act, |f| {
                f.gate(&self.store.approvals, Some(&b.revision))?;
                f.note_export(note);
                Ok(())
            });
            match done {
                Ok(f) => return Ok(handed_over(&made.0.file_name, made.0.bytes, f.version)),
                Err(StoreError::Conflict { .. }) => f = self.store.models.load(id)?,
                Err(e @ StoreError::Barred(_)) => return Err(e.into()),
                Err(_) => return Ok(handed_over(&made.0.file_name, made.0.bytes, 0)),
            }
            fresh = Some(made);
        }
        let made = fresh.map_or_else(|| make(&clock::now()), |(made, _)| Ok(made))?;
        Ok(handed_over(&made.file_name, made.bytes, 0))
    }

    /// What the page shows a person who is asked for a yes: the content as it is stored, what is
    /// found of it, and what it changes since the revision it goes on from. A ticket goes with it
    /// only where nothing stands in the way.
    fn model_sheet(&self, id: &str, body: &[u8], who: &Program, visit: &Visit) -> Answered {
        self.page_only(visit)?;
        let b: SheetBody = parse(body)?;
        let f = self.store.models.load(id)?;
        let w = self.which_model(&f, b.revision.as_deref(), None)?;
        let e = self.examined_model(who.lane().as_deref(), &w.model)?;
        let before = match &b.revision {
            Some(r) => f.revision(r).and_then(|r| r.parent.as_deref()),
            None => f.parent.as_deref(),
        };
        let since = match before.and_then(|p| f.revision(p)) {
            Some(r) => {
                let was = self.examined_model(who.lane().as_deref(), &r.model)?;
                json!({
                    "id": r.id,
                    "name": r.name,
                    "difference": compare((&r.model, &was), (&w.model, &e)),
                })
            }
            None => Value::Null,
        };
        let way = self.way_of(&f, &e);
        let record = f.record(b.revision.as_deref());
        let mut v = json!({
            "project": f.id,
            "name": f.name,
            "version": f.version,
            "of": w.of,
            "model": w.model,
            "contentHash": e.content_hash,
            "designVersion": f.design_version,
            "valueOrigins": sources::told(&w.model, &w.sources),
            "assumptions": parametric::record::assumptions(&w.model),
            "approval": f.told(&self.store.approvals, b.revision.as_deref()),
            "since": since,
            "evaluation": e.report(),
            "revisions": f.revisions.iter().map(|r| self.model_revision(&f, r)).collect::<Vec<_>>(),
            "ticket": null,
        });
        let path = way.as_ref().and_then(|w| w.seen.clone());
        // A still model is told as it always was.
        if let Some(w) = way {
            v["scope"] = self.scope_of(&e, who.lane().as_deref())?;
            v["path"] = w.told;
            let approvals = &self.store.approvals;
            let another = |now| f.saw_another(approvals, b.revision.as_deref(), now);
            if path.as_ref().is_some_and(another) {
                v["path"]["why"] = json!("path_changed");
            }
        }
        if !e.passes() || (e.study.is_some() && path.is_none()) {
            return Ok(Reply::json(200, &v));
        }
        let what = Shown {
            project: f.id.clone(),
            revision: b.revision,
            version: f.version,
            content_hash: e.content_hash.clone(),
            design_version: f.design_version,
            source: Source::None,
            path,
            sources: Some(parametric::record::sha256(&record)),
        };
        self.ticketed(v, what, visit)
    }

    /// A person's yes to what a ticket is for.
    fn approve_model(&self, id: &str, body: &[u8], who: &Program, visit: &Visit) -> Answered {
        self.page_only(visit)?;
        let b: ApproveBody = parse(body)?;
        let t = self.ticket(&b.ticket, id, visit)?;
        let of: Of = t.revision.as_deref();
        let what = match of {
            None => "Duyệt nội dung của bản nháp".to_string(),
            Some(r) => format!("Duyệt nội dung của mốc {r}"),
        };
        let act = Act::new(PAGE, what);
        let f = self.store.models.change(id, t.version, &act, |f| {
            let now = match of {
                None => f.model.content_hash(),
                Some(r) => {
                    let r = f.revision(r).ok_or(StoreError::NotFound)?;
                    r.content_hash.clone()
                }
            };
            let sources = Some(parametric::record::sha256(&f.record(of)));
            if (now, f.design_version, sources) != (t.content_hash, t.design_version, t.sources) {
                return Err(StoreError::Conflict {
                    current: f.version,
                    last: f.log.last().cloned(),
                });
            }
            f.approve(&self.store.approvals, of, &clock::now(), t.path)
        })?;
        self.model_with_report(200, &f, None, who)
    }
}

/// What figures kept as `ids` are called in a sentence: the first few of them, and how many more.
/// A parameter goes by its bare id there, as it always did.
fn some_of<T: AsRef<str>>(ids: &[T]) -> String {
    let name = |id: &T| match id.as_ref() {
        id if id.starts_with('.') => sources::place(id),
        id => id.to_string(),
    };
    let first: Vec<String> = ids.iter().take(MINDED).map(name).collect();
    match ids.len().saturating_sub(MINDED) {
        0 => first.join(", "),
        more => format!("{} và {more} chỗ nữa", first.join(", ")),
    }
}

/// What to mind about who gave the figures of `p`, a change of `f`: what is only said by a program,
/// of `claims`, what was not taken down as the page had `seen` it, what is known no more, and where
/// a word on a whole target leaves each place of it open.
fn of_sources(f: &ModelFile, p: &ModelProposal, claims: &[String], seen: &[String]) -> Vec<String> {
    let mut mind = Vec::new();
    let new: Vec<&String> = claims.iter().filter(|c| !seen.contains(c)).collect();
    if !new.is_empty() {
        mind.push(format!(
            "Nguồn của {} là lời chương trình khai. Bàn làm việc chỉ ghi lại, không kiểm được.",
            some_of(&new)
        ));
    }
    if !seen.is_empty() {
        mind.push(format!(
            "Không ghi lời khai nguồn của {}: số đang có đã được gõ trên trang.",
            some_of(seen)
        ));
    }
    let record = sources::record(&p.model, &p.sources);
    let there = |id: &&String| {
        let source = &record["figures"][sources::place(id)]["source"];
        source["by"] == "unknown"
    };
    let lost = f.sources.keys().filter(|id| !p.sources.contains_key(*id));
    let lost: Vec<&String> = lost.filter(there).collect();
    if !lost.is_empty() {
        mind.push(format!(
            "Nguồn của {} trở về chưa rõ: giá trị này không kèm chứng cứ.",
            some_of(&lost)
        ));
    }
    if claims.iter().any(|c| c == sources::KEPT_TARGET) {
        mind.extend(whole_alone(&record));
    }
    mind
}

/// What to mind where something was said of a whole target and nothing of places in it.
fn whole_alone(record: &Value) -> Option<String> {
    let open = parametric::record::summary(record);
    let n = open["unknownInAll"].as_u64().filter(|n| *n > 0)?;
    let first = open["unknown"][0].as_str()?;
    Some(format!(
        "Lời về “target” chỉ là về cả đường, không nói đoạn nào do ai đưa ra. Còn {n} chỗ chưa rõ, như {first}. Khai theo chỗ: target.segments.*.to, target.segments.ID.xy, target.start.xy, target.levels.clear."
    ))
}

/// The places where `b` says something else than `a`.
fn changed(a: &Model, b: &Model) -> Vec<String> {
    let all = changes(a, b).into_iter();
    all.filter_map(|c| Some(c["path"].as_str()?.to_string()))
        .collect()
}

/// `set` in words, for the list of changes.
fn told(set: &Set) -> String {
    let all: Vec<String> = set
        .iter()
        .map(|(path, v)| match v {
            Value::Number(n) => format!("{path} = {n}"),
            Value::Null => format!("Bỏ {path}"),
            _ => format!("Đổi {path}"),
        })
        .collect();
    all.join(", ")
}
