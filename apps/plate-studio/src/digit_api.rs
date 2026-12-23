//! What the page and other programs may ask of MORPH ONE digits and segment traces. A change goes
//! the same two steps as on any other project: a proposal, made of real solids and turned while
//! nothing is stored, and then the word to apply exactly that one. Playing a trace back writes
//! nothing. There are no revisions and there is nothing to export: a digit is no part to be made.

use cad3d_model::view::{Style, View};
use lightdock::picture::Mesh;
use morph_one::build::{TRAY, digit};
use morph_one::picture::{
    DARK, FRAME, LIGHT, Look, Playing, SWEPT, Standing, mesh, meshes, pictures,
};
use morph_one::review::{Examined, Met, NOT_CHECKED, examine, met, named};
use morph_one::spec::{DigitSpec, FIGURES, SEGMENTS, across, content_hash, domain, label, pose};
use morph_one::trace::{self, Trace, segments};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::{LABEL, MAX_SET, MAX_VIEWS, Program, gone, refused};
use crate::digits::{DigitFile, DigitStep};
use crate::dock_api::{
    ApplyBody, RenameBody, StepBody, TraceBody, file_of, fits, no_trace, shots_told,
};
use crate::edit::{Set, edited, told};
use crate::model::sha256_hex;
use crate::project::{checked_name, one_line};
use crate::proposal::PutForward;
use crate::server::{Answered, App, Refusal, Reply, base64, parse, refuse};
use crate::shelf::{Act, PAGE, StoreError};
use crate::traces::KeptTrace;

/// What of a digit is held from programs: the least gap asked for is the user's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DigitHold {
    Rules,
}

/// A digit has no locks for the user to set.
#[derive(Serialize, Deserialize)]
struct NoLocks {}

/// A change of a digit put forward and not made.
#[derive(Clone, Debug)]
pub struct DigitProposal {
    pub id: String,
    pub project: String,
    /// The version it was made from, the only one it can be applied to.
    pub base_version: u64,
    pub spec: DigitSpec,
    pub label: String,
    /// What was held and is changed all the same, on the user's word.
    pub opened: Vec<DigitHold>,
}

impl PutForward for DigitProposal {
    fn id(&self) -> &str {
        &self.id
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
    set: Set,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    unlock: Vec<DigitHold>,
    /// The page that asks: its newer request takes the place of its older one.
    #[serde(default)]
    lane: Option<String>,
}

/// Which figures of a project a question is about: a proposal's, or the present ones.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct WhichBody {
    proposal: Option<String>,
    lane: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewBody {
    #[serde(default)]
    proposal: Option<String>,
    views: Vec<View>,
    /// The bars whose light side is shown, as a mask. Without it all seven.
    #[serde(default)]
    mask: Option<u8>,
    /// Draw the room each bar's whole turn is held in.
    #[serde(default)]
    swept: bool,
    width: usize,
    height: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FrameBody {
    trace: String,
    /// The first is 1.
    sample: usize,
    /// How far the bars that change from the sample before have turned, of 180 degrees.
    #[serde(default)]
    turn: Option<f64>,
    #[serde(default)]
    proposal: Option<String>,
    /// None: the state alone, without a picture.
    #[serde(default)]
    views: Vec<View>,
    #[serde(default)]
    swept: bool,
    /// Also the mesh of each room that parts wrongly share, for a viewer.
    #[serde(default)]
    rooms: bool,
    #[serde(default = "wide")]
    width: usize,
    #[serde(default = "high")]
    height: usize,
    /// The page that asks: its newer request takes the place of its older one.
    #[serde(default)]
    lane: Option<String>,
}

fn wide() -> usize {
    640
}
fn high() -> usize {
    900
}

/// The digit a question is about.
struct Which {
    /// `draft` or a proposal's id.
    of: String,
    spec: DigitSpec,
    /// The version a proposal was made from, where the project has gone on since.
    outdated: Option<u64>,
}

/// A stored digit as it is given out, without the figures of the steps behind it.
fn shown(f: &DigitFile) -> Value {
    let labels =
        |steps: &[DigitStep]| -> Vec<String> { steps.iter().map(|s| s.label.clone()).collect() };
    json!({
        "kind": "digit",
        "id": f.id,
        "version": f.version,
        "savedAt": f.saved_at,
        "name": f.name,
        "draft": { "spec": f.spec },
        "contentHash": content_hash(&f.spec),
        "undo": labels(&f.undo),
        "redo": labels(&f.redo),
        "log": f.log,
    })
}

/// Which way things run.
fn axes() -> Value {
    json!({
        "x": "right, as the digit is read",
        "y": "up the digit",
        "z": "towards the reader; the bars turn about axes in z = 0",
        "origin": "the middle of bar g",
        "turn": "0 with the light side to the reader, 180 with the dark side; right-handed about +x for a, d, g and about +y for b, c, e, f",
        "unit": "mm",
    })
}

/// What was found of a digit.
fn report(d: &DigitSpec, e: &Examined) -> Value {
    let mut v = json!({
        "contentHash": e.content_hash,
        "status": e.status(),
        "blocking": e.blocking().count(),
        "findings": e.findings,
        "elements": [],
        "axes": axes(),
        "notChecked": NOT_CHECKED,
        "milliseconds": e.milliseconds,
    });
    if let Some((made, motion)) = &e.made {
        let one = |(k, el): (usize, &morph_one::build::Element)| {
            let mut v = json!({ "id": el.id, "title": named(el.id), "measures": el.measures });
            if el.id != TRAY {
                let m = d.middle(k);
                v["bit"] = json!(k);
                v["axis"] = json!({
                    "through": [m.x, m.y, 0.0],
                    "along": if across(k) { "x" } else { "y" },
                });
            }
            v
        };
        v["elements"] = json!(
            made.elements
                .iter()
                .enumerate()
                .map(one)
                .collect::<Vec<_>>()
        );
        v["motion"] = json!(motion);
        v["leastGapMm"] = json!(motion.least_gap());
        v["sweptApart"] = json!(motion.swept_apart());
    }
    v
}

/// Which figures differ, by path.
fn changes(a: &DigitSpec, b: &DigitSpec) -> Vec<Value> {
    let json = |s: &DigitSpec| serde_json::to_value(s).expect("a digit is JSON");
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

/// A trace as it is given out, with the words that must be shown beside it.
fn trace_told(t: &KeptTrace<Trace>) -> Value {
    let mut v = json!(t.trace);
    let odd = t.trace.unlike_digits();
    let mut notes = vec![
        "Mẫu được đánh số từ 1. Nhịp phát chỉ để nhìn, không phải thời gian thật.".to_string(),
    ];
    if t.trace.source == trace::Source::Fixture {
        notes.push("Dữ liệu thử viết tay, không do firmware tạo ra.".into());
    } else {
        notes.push(
            "Phát lại một lần mô phỏng firmware. Mã SHA-256 để đối chiếu, không tự chứng minh nguồn gốc."
                .into(),
        );
    }
    if !odd.is_empty() {
        let list: Vec<String> = odd.iter().map(usize::to_string).collect();
        notes.push(format!(
            "Ở mẫu {} mặt nạ khác hình quen thuộc của chữ số đã gửi. Vẫn hiện đúng mặt nạ trong tệp.",
            list.join(", ")
        ));
    }
    let more = json!({
        "id": t.id,
        "sha256": t.sha256,
        "bytes": t.bytes,
        "label": t.trace.source.label(),
        "unlikeDigits": odd,
        "notes": notes,
    });
    let all = v.as_object_mut().expect("a trace is an object");
    all.extend(more.as_object().expect("an object").clone());
    v
}

/// Figures out of range are no digit at all, and there is no use in keeping them.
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

fn no_shape(e: &Examined) -> Refusal {
    let words: Vec<&str> = e.blocking().map(|f| f.message.as_str()).collect();
    Refusal {
        more: json!({ "findings": e.blocking().collect::<Vec<_>>() }),
        ..refuse(422, "noShape", words.join(" "))
    }
}

fn mesh_told(m: &Mesh) -> Value {
    json!({ "glb": base64(&m.glb), "triangles": m.triangles })
}

/// What the bars run into, without the solids of it.
fn met_told(all: &[Met]) -> Vec<Value> {
    let one = |m: &Met| json!({ "a": m.a, "b": m.b, "sharedMm3": m.shared_mm3 });
    all.iter().map(one).collect()
}

/// What to draw of the digit, and how its bars stand.
struct Drawing {
    look: Look,
    angles: [f64; 7],
    playing: Option<Playing>,
    size: (usize, usize),
}

impl App {
    /// The ranges the figures are taken in, by path, and the contract of the traces.
    pub(crate) fn digit_limits(&self) -> Value {
        let ranges: serde_json::Map<String, Value> = FIGURES
            .iter()
            .map(|(path, name, (lo, hi))| {
                ((*path).into(), json!({ "label": name, "range": [lo, hi] }))
            })
            .collect();
        json!({
            "figures": ranges,
            "elements": SEGMENTS.iter().chain([&TRAY]).collect::<Vec<_>>(),
            "source": domain::SOURCE,
            "start": DigitSpec::start(),
            "axes": axes(),
            "notChecked": NOT_CHECKED,
            "segmentTrace": {
                "schema": trace::SCHEMA,
                "version": trace::VERSION,
                "order": trace::ORDER,
                "pins": trace::PINS,
                "maxBytes": trace::MAX_BYTES,
                "maxSamples": trace::MAX_SAMPLES,
                "sources": ["fixture", "labwired-wasm"],
                "sampleNumbers": "from 1",
            },
        })
    }

    pub(crate) fn digits(
        &self,
        method: &str,
        path: &[&str],
        body: &[u8],
        who: &Program,
    ) -> Answered {
        match (method, path) {
            ("GET", [] | [""]) => self.list_digits(),
            ("POST", [] | [""]) => self.begin_digit(body, who),
            ("GET", ["limits"]) => Ok(Reply::json(200, &self.digit_limits())),
            ("GET", [id]) => self.digit_with_report(200, &self.store.digits.load(id)?, None, None),
            ("PUT", [id, "name"]) => self.rename_digit(id, body, who),
            ("POST", [id, "propose"]) => self.propose_digit(id, body, who),
            ("POST", [id, "apply"]) => self.apply_digit(id, body, who),
            ("POST", [id, "step"]) => self.step_digit(id, body, who),
            ("POST", [id, "evaluate"]) => self.evaluate_digit(id, body, who, false),
            ("POST", [id, "look"]) => self.evaluate_digit(id, body, who, true),
            ("POST", [id, "preview"]) => self.preview_digit(id, body, who),
            ("POST", [id, "frame"]) => self.digit_frame(id, body, who),
            ("POST", [_, "revisions" | "export" | "compare"]) => Err(refuse(
                422,
                "notForDigits",
                "Chữ số MORPH ONE chỉ để xem thử chuyển động: không có mốc, không so mốc và không xuất tệp chế tạo.",
            )),
            _ => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
        }
    }

    pub(crate) fn segment_traces(
        &self,
        method: &str,
        path: &[&str],
        body: &[u8],
        who: &Program,
    ) -> Answered {
        let kept = &self.store.segment_traces;
        match (method, path) {
            ("GET", [] | [""]) => {
                let all: Vec<Value> = kept.all()?.iter().map(trace_told).collect();
                Ok(Reply::json(200, &json!({ "traces": all })))
            }
            ("POST", [] | [""]) => {
                let b: TraceBody = parse(body)?;
                let (t, already) = kept.bring_in(file_of(b)?.as_bytes(), &who.name)?;
                let mut v = trace_told(&t);
                v["already"] = json!(already);
                Ok(Reply::json(if already { 200 } else { 201 }, &v))
            }
            ("GET", [id]) => Ok(Reply::json(200, &trace_told(&self.segment_trace(id)?))),
            _ => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
        }
    }

    fn segment_trace(&self, id: &str) -> Result<KeptTrace<Trace>, Refusal> {
        self.store.segment_traces.load(id).map_err(|e| match e {
            StoreError::NotFound => no_trace(id),
            e => e.into(),
        })
    }

    fn list_digits(&self) -> Answered {
        let mut all: Vec<Value> = self
            .store
            .digits
            .all()?
            .into_iter()
            .map(|(id, kept)| {
                let (version, name, at, problem) = match kept {
                    Ok(f) => (f.version, f.name, f.saved_at, None),
                    Err(e) => (0, id.clone(), String::new(), Some(e.to_string())),
                };
                json!({
                    "kind": "digit",
                    "id": id,
                    "version": version,
                    "name": name,
                    "savedAt": at,
                    "problem": problem,
                })
            })
            .collect();
        all.sort_by(|a, b| {
            let at = |v: &Value| v["savedAt"].as_str().unwrap_or_default().to_string();
            at(b).cmp(&at(a))
        });
        Ok(Reply::json(200, &json!({ "digits": all })))
    }

    fn examined_digit(&self, lane: Option<&str>, spec: &DigitSpec) -> Result<Examined, Refusal> {
        let spec = spec.clone();
        self.kernel_does(lane, move |ctx| examine(ctx, &spec))
    }

    /// A stored digit with what is found of it. `more` goes in beside.
    fn digit_with_report(
        &self,
        status: u16,
        f: &DigitFile,
        more: Option<(&str, Value)>,
        lane: Option<&str>,
    ) -> Answered {
        let e = self.examined_digit(lane, &f.spec)?;
        Self::digit_told(status, f, &e, more)
    }

    /// The same with the review of its figures at hand.
    fn digit_told(
        status: u16,
        f: &DigitFile,
        e: &Examined,
        more: Option<(&str, Value)>,
    ) -> Answered {
        let mut v = shown(f);
        v["evaluation"] = report(&f.spec, e);
        if let Some((name, value)) = more {
            v[name] = value;
        }
        Ok(Reply::json(status, &v))
    }

    /// Starts a project. Asked again for the same one, it gives that one and makes no other.
    fn begin_digit(&self, body: &[u8], who: &Program) -> Answered {
        let b: CreateBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        let (spec, NoLocks {}) =
            edited(&DigitSpec::start(), &NoLocks {}, &b.set).map_err(refused)?;
        let e = self.examined_digit(who.lane().as_deref(), &spec)?;
        usable(&e)?;
        let key = sha256_hex(format!("create digit\n{name}\n{}", e.content_hash).as_bytes());
        let act = Act {
            key: Some(key.clone()),
            ..Act::new(&who.name, format!("Tạo dự án “{name}”"))
        };
        let new = DigitFile::new(&name, spec);
        if who.name == PAGE {
            // The page means another each time it asks.
            let f = self.store.digits.create(new, &act)?;
            return Self::digit_told(201, &f, &e, None);
        }
        // Once it is stored nothing is left to wait for, so an answer that comes too late means
        // that it is not there.
        match self.store.digits.create_named(new, &act)? {
            Ok(f) => Self::digit_told(201, &f, &e, None),
            Err(f) if f.log.iter().any(|l| l.key.as_ref() == Some(&key)) => {
                self.digit_with_report(200, &f, Some(("already", json!(true))), None)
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

    fn rename_digit(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: RenameBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        if self.store.digits.name_taken(id, &name)? {
            let m = format!("Đã có dự án tên “{name}”. Chọn tên khác.");
            return Err(refuse(409, "nameTaken", m));
        }
        let act = Act::new(&who.name, format!("Đổi tên thành “{name}”"));
        let f = self.store.digits.change(id, b.version, &act, |f| {
            f.name = name;
            Ok(())
        })?;
        self.digit_with_report(200, &f, None, None)
    }

    /// Works out a change without making it.
    fn propose_digit(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ProposeBody = parse(body)?;
        if b.set.len() > MAX_SET {
            let m = format!("Mỗi đề xuất đổi tối đa {MAX_SET} số liệu.");
            return Err(refuse(400, "badRequest", m));
        }
        let f = self.store.digits.seen(id, b.version)?;
        let (spec, NoLocks {}) = edited(&f.spec, &NoLocks {}, &b.set).map_err(refused)?;
        if content_hash(&spec) == content_hash(&f.spec) {
            let m = "Đề xuất này không làm thay đổi gì.";
            return Err(refuse(422, "noChange", m));
        }
        let mut opened = Vec::new();
        if who.name != PAGE && spec.rules != f.spec.rules {
            if !b.unlock.contains(&DigitHold::Rules) {
                return Err(Refusal {
                    more: json!({ "locked": [DigitHold::Rules] }),
                    ..refuse(
                        423,
                        "locked",
                        "Đang khóa: ngưỡng khe tối thiểu. Chưa ai cho phép đổi phần này.",
                    )
                });
            }
            opened.push(DigitHold::Rules);
        }
        let lane = b.lane.as_ref().map(|l| format!("digit:{}", one_line(l)));
        let e = self.examined_digit(lane.or_else(|| who.lane()).as_deref(), &spec)?;
        usable(&e)?;
        let own = b.label.as_deref().map(one_line).filter(|l| !l.is_empty());
        let words = own.unwrap_or_else(|| told(&b.set, |p| label(p).into()));
        let mut p = DigitProposal {
            id: String::new(),
            project: id.into(),
            base_version: b.version,
            spec,
            label: words.chars().take(LABEL).collect(),
            opened,
        };
        let text = json!([
            "morph-one/proposal@1",
            p.project,
            p.base_version,
            p.spec,
            p.label,
        ]);
        p.id = format!("q-{}", &sha256_hex(text.to_string().as_bytes())[..16]);
        let mut mind: Vec<String> = Vec::new();
        if !p.opened.is_empty() {
            mind.push(
                "Đổi phần đang khóa, theo lời người gọi là đã được phép: ngưỡng khe tối thiểu."
                    .into(),
            );
        }
        let faults = e.blocking().count();
        if faults > 0 {
            mind.push(format!(
                "Còn {faults} chỗ chưa đạt. Áp được vào dự án để xem."
            ));
        }
        let cautions = e.findings.iter().filter(|f| !f.severity.blocks());
        mind.extend(cautions.map(|f| format!("{}. {}", f.title, f.message)));
        let answer = json!({
            "proposal": {
                "id": p.id,
                "project": p.project,
                "baseVersion": p.base_version,
                "baseContentHash": content_hash(&f.spec),
                "contentHash": e.content_hash,
                "status": e.status(),
                "label": p.label,
                "changes": changes(&f.spec, &p.spec),
                "opened": p.opened,
                "warnings": mind,
            },
            "evaluation": report(&p.spec, &e),
        });
        self.digit_proposals.hold(p);
        Ok(Reply::json(200, &answer))
    }

    /// Makes the change a proposal says, if the project is still as it was when it was made. Asked
    /// again, it says when that was done and does nothing.
    fn apply_digit(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ApplyBody = parse(body)?;
        let f = self.store.digits.load(id)?;
        if let Some(e) = f.log.iter().find(|e| e.key.as_ref() == Some(&b.proposal)) {
            let done = json!({ "proposal": b.proposal, "version": e.version, "already": true });
            return self.digit_with_report(200, &f, Some(("applied", done)), None);
        }
        let p = self.digit_proposals.get(&b.proposal);
        let p = p.ok_or_else(|| gone(&b.proposal))?;
        fits(
            (&p.id, &p.project, p.base_version),
            id,
            b.version,
            f.version,
        )?;
        let mut what = p.label.clone();
        if !p.opened.is_empty() {
            what += " (được phép đổi ngưỡng khe tối thiểu)";
        }
        let act = Act {
            key: Some(p.id.clone()),
            ..Act::new(&who.name, what)
        };
        let f = self.store.digits.change(id, p.base_version, &act, |f| {
            f.step_to(&p.label, p.spec.clone());
            Ok(())
        })?;
        let done = json!({ "proposal": p.id, "version": f.version, "already": false });
        self.digit_with_report(200, &f, Some(("applied", done)), None)
    }

    fn step_digit(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: StepBody = parse(body)?;
        // Only to say which step it is: what is written comes from the change below.
        let mut f = self.store.digits.seen(id, b.version)?;
        let was = f.spec.rules.clone();
        let step = f.walk(b.forward).map_err(refused)?;
        if who.name != PAGE && f.spec.rules != was {
            return Err(Refusal {
                more: json!({ "locked": [DigitHold::Rules] }),
                ..refuse(
                    423,
                    "stepLocked",
                    "Bước này đổi ngưỡng khe tối thiểu, là phần của người dùng. Làm bước đó trên trang.",
                )
            });
        }
        let way = if b.forward {
            "Làm lại"
        } else {
            "Hoàn tác"
        };
        let act = Act::new(&who.name, format!("{way}: {step}"));
        let f = self
            .store
            .digits
            .change(id, b.version, &act, |f| f.walk(b.forward).map(|_| ()))?;
        self.digit_with_report(200, &f, None, None)
    }

    /// The figures a question names, and only those: it never falls back to others.
    fn which_digit(&self, f: &DigitFile, proposal: Option<&str>) -> Result<Which, Refusal> {
        let Some(id) = proposal else {
            return Ok(Which {
                of: "draft".into(),
                spec: f.spec.clone(),
                outdated: None,
            });
        };
        let p = self.digit_proposals.get(id).filter(|p| p.project == f.id);
        let p = p.ok_or_else(|| gone(id))?;
        Ok(Which {
            of: p.id,
            spec: p.spec,
            outdated: (p.base_version != f.version).then_some(p.base_version),
        })
    }

    /// Examines the present figures or a proposal's, with `drawn` its meshes too.
    fn evaluate_digit(&self, id: &str, body: &[u8], who: &Program, drawn: bool) -> Answered {
        let b: WhichBody = parse(body)?;
        let f = self.store.digits.load(id)?;
        let w = self.which_digit(&f, b.proposal.as_deref())?;
        let lane = b.lane.map(|l| format!("digit-look:{}", one_line(&l)));
        let lane = lane.or_else(|| who.lane());
        let spec = w.spec.clone();
        let (e, made) = self.kernel_does(lane.as_deref(), move |ctx| {
            let e = examine(ctx, &spec)?;
            let made = match &e.made {
                Some((digit, _)) if drawn => Some(meshes(ctx, digit)?),
                _ => None,
            };
            Ok((e, made))
        })?;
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
        if let Some(m) = made {
            v["meshes"] = json!({
                "light": mesh_told(&m.light),
                "dark": mesh_told(&m.dark),
                "swept": mesh_told(&m.swept),
                "tray": mesh_told(&m.tray),
            });
            v["colours"] = json!({ "light": LIGHT, "dark": DARK, "swept": SWEPT, "tray": FRAME });
        }
        Ok(Reply::json(200, &v))
    }

    fn preview_digit(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: PreviewBody = parse(body)?;
        let f = self.store.digits.load(id)?;
        let w = self.which_digit(&f, b.proposal.as_deref())?;
        let mask = b.mask.unwrap_or(trace::MASK);
        if mask > trace::MASK {
            let m = format!("Mặt nạ từ 0 tới {}, không phải {mask}.", trace::MASK);
            return Err(refuse(400, "badRequest", m));
        }
        let drawing = Drawing {
            look: Look {
                views: b.views,
                swept: b.swept,
            },
            angles: pose(mask, mask, 180.0),
            playing: None,
            size: (b.width, b.height),
        };
        let (mut v, _) = self.drawn_digit(&f, &w, drawing, who.lane())?;
        v["madeFromVersion"] = json!(w.outdated);
        v["mask"] = json!(mask);
        v["segments"] = json!(segments(mask));
        Ok(Reply::json(200, &v))
    }

    /// Pictures of a digit, of the solids the kernel builds for it now, and what its bars run into
    /// standing so. Without solids there is no picture: none is ever kept to be shown again.
    fn drawn_digit(
        &self,
        f: &DigitFile,
        w: &Which,
        drawing: Drawing,
        lane: Option<String>,
    ) -> Result<(Value, Vec<Met>), Refusal> {
        let views = drawing.look.views.len();
        if views == 0 || views > MAX_VIEWS {
            let m = format!("Mỗi lần xem từ một tới {MAX_VIEWS} hình.");
            return Err(refuse(400, "badRequest", m));
        }
        let style = Style {
            width: drawing.size.0,
            height: drawing.size.1,
            hidden: false,
        };
        let what = match w.of.as_str() {
            "draft" => format!("VERSION {}", f.version),
            of => format!("PROPOSAL {of}, NOT APPLIED"),
        };
        let hash = content_hash(&w.spec);
        let title = format!("{} {what}, CONTENT {}", f.id, &hash[..12]);
        let spec = w.spec.clone();
        let (e, drawn) = self.kernel_does(lane.as_deref(), move |ctx| {
            let e = examine(ctx, &spec)?;
            let Some((made, _)) = &e.made else {
                return Ok((e, None));
            };
            let at = morph_one::build::at("Thử lật thanh");
            let hits = met(ctx, &spec, made, &drawing.angles).map_err(at)?;
            let s = Standing {
                angles: drawing.angles,
                met: &hits,
                playing: drawing.playing.as_ref(),
            };
            let shots = pictures(ctx, &spec, &e, &drawing.look, &s, &title, style)?;
            Ok((e, Some((shots, hits))))
        })?;
        let Some(((shots, legend), hits)) = drawn else {
            return Err(no_shape(&e));
        };
        let v = json!({
            "id": f.id,
            "version": f.version,
            "of": w.of,
            "status": e.status(),
            "contentHash": e.content_hash,
            "legend": legend,
            "pictures": shots_told(&shots),
        });
        Ok((v, hits))
    }

    /// One sample of a trace on a digit, with the bars that change stopped anywhere on their way.
    /// It writes nothing.
    fn digit_frame(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: FrameBody = parse(body)?;
        let f = self.store.digits.load(id)?;
        let w = self.which_digit(&f, b.proposal.as_deref())?;
        let t = self.segment_trace(&b.trace)?;
        let now = t.trace.frame(b.sample).ok_or_else(|| {
            let m = format!(
                "Trace có mẫu từ 1 tới {}, không có mẫu {}.",
                t.trace.masks.len(),
                b.sample
            );
            refuse(422, "noSample", m)
        })?;
        let turn = b.turn.unwrap_or(180.0);
        if !(0.0..=180.0).contains(&turn) {
            let m = "“turn” là góc đã lật, từ 0 tới 180 độ.";
            return Err(refuse(400, "badRequest", m));
        }
        let playing = Playing {
            trace: t.id.clone(),
            source: t.trace.source,
            frame: now.clone(),
            turn,
        };
        let angles = playing.angles();
        let lane = b
            .lane
            .as_ref()
            .map(|l| format!("digit-frame:{}", one_line(l)));
        let lane = lane.or_else(|| who.lane());
        // What makes no shape cannot be turned; its state is still what the trace says.
        let mut unknown = false;
        let (mut v, hits) = if !b.views.is_empty() {
            let drawing = Drawing {
                look: Look {
                    views: b.views,
                    swept: b.swept,
                },
                angles,
                playing: Some(playing),
                size: (b.width, b.height),
            };
            let (v, hits) = self.drawn_digit(&f, &w, drawing, lane)?;
            (v, Some(met_told(&hits)))
        } else {
            // At rest the state needs no solids. Stopped on the way it is asked what they meet.
            let hits = if b.turn.is_some() || b.rooms {
                unknown = !morph_one::review::figures(&w.spec).is_empty();
                match unknown {
                    true => None,
                    false => Some(self.met_there(&w.spec, angles, b.rooms, lane)?),
                }
            } else {
                None
            };
            let v = json!({
                "id": f.id,
                "version": f.version,
                "of": w.of,
                "contentHash": content_hash(&w.spec),
            });
            (v, hits)
        };
        let mut notes = Vec::new();
        if !now.as_usual {
            notes.push(format!(
                "Mặt nạ {} khác hình quen thuộc của chữ số {}. Hiện đúng mặt nạ quan sát được.",
                now.mask, now.digit
            ));
        }
        if b.turn.is_some() && now.before.is_none() {
            notes.push("Mẫu 1 không có mẫu trước nên không thanh nào đang lật.".into());
        }
        if unknown {
            notes.push("Số liệu chưa tạo thành khối, nên chưa biết các thanh có đụng nhau ở góc này không.".into());
        }
        if hits.as_ref().is_some_and(|h| !h.is_empty()) {
            notes.push("Có thanh chiếm chung chỗ ở góc này.".into());
        }
        v["madeFromVersion"] = json!(w.outdated);
        v["label"] = json!(t.trace.source.label());
        v["trace"] = trace_told(&t);
        v["sample"] = json!(now.sample);
        v["mask"] = json!(now.mask);
        v["segments"] = json!(segments(now.mask));
        v["turn"] = json!(turn);
        v["angles"] = json!(angles);
        v["met"] = json!(hits);
        v["notes"] = json!(notes);
        v["frame"] = json!(now);
        Ok(Reply::json(200, &v))
    }

    /// What the bars run into standing at `angles`, with `rooms` the meshes of it.
    fn met_there(
        &self,
        spec: &DigitSpec,
        angles: [f64; 7],
        rooms: bool,
        lane: Option<String>,
    ) -> Result<Vec<Value>, Refusal> {
        let spec = spec.clone();
        self.kernel_does(lane.as_deref(), move |ctx| {
            let made = digit(ctx, &spec)?;
            let at = morph_one::build::at("Thử lật thanh");
            let hits = met(ctx, &spec, &made, &angles).map_err(at)?;
            let mut out = met_told(&hits);
            if rooms {
                for (v, m) in out.iter_mut().zip(&hits) {
                    v["mesh"] = mesh_told(&mesh(ctx, &m.room)?);
                }
            }
            Ok(out)
        })
    }
}
