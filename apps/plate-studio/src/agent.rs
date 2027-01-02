//! What another program on this machine may ask, such as the MCP server an agent works through. It
//! shows the key of the data folder first. A change goes in two steps: a proposal, which is worked
//! out, reviewed and can be looked at while nothing is stored, and then the word to apply exactly
//! that one to exactly the version it was made from.

use std::sync::Arc;

use cad3d_model::picture::Rgb;
use cad3d_model::view::{self, Body, COLORS, Cut, Entry, Mark, Notes, Show, Span, Style, View};
use serde::Deserialize;
use serde_json::{Value, json};
use springrep::math::Vec3;

use crate::approval::{Approvals, Trail};
use crate::approve::Visit;
use crate::calls::{Call, Standing};
use crate::diff::{diff, label as called};
use crate::edit::{Set, edited, told};
use crate::evaluate::{Baseline, Evaluation, domain, evaluate, review};
use crate::kernel::{Failure, Measured, build, checked_solid};
use crate::model::{Cluster, Locks, Pattern, PlateSpec, content_hash, sha256_hex};
use crate::origins::Origins;
use crate::package::PackageError;
use crate::project::{Project, checked_name, one_line};
use crate::proposal::{Proposal, PutForward, draft_code, made_from};
use crate::search::{Hold, held};
use crate::server::{Answered, App, Refusal, Reply, base64, parse, refuse, starting_spec};
use crate::store::{Act, StoreError, Stored, given_again, step_to, walk};

/// Who asks, and what it calls this request.
#[derive(Clone, Debug)]
pub struct Program {
    /// Such as `mcp:claude-code`: what the list of changes says.
    pub name: String,
    /// The program's own name for the request, by which it can stop the work of it.
    pub job: Option<String>,
    /// The request itself, while it is under way and can be taken back.
    pub call: Option<Arc<Call>>,
}

impl Program {
    /// Which place in the kernel's queue the request takes.
    pub(crate) fn lane(&self) -> Option<String> {
        let job = self.job.as_ref()?;
        Some(format!("program:{}:{job}", self.name))
    }

    pub(crate) fn call(&self) -> Option<&Call> {
        self.call.as_deref()
    }

    /// What it does, for the list of changes. It is not done if the request is taken back before.
    pub(crate) fn act(&self, what: impl Into<String>) -> Act {
        Act {
            call: self.call.clone(),
            ..Act::new(&self.name, what)
        }
    }
}

/// The code of what a proposal is made from: the draft, and where each of its figures came from.
fn based_on(s: &Stored) -> String {
    draft_code(&(&s.project.draft, &s.trail.field_origins))
}

/// The most figures one proposal changes: more than a plate has.
pub(crate) const MAX_SET: usize = 64;
/// The longest name of a step.
pub(crate) const LABEL: usize = 160;
/// The most pictures one request makes.
pub(crate) const MAX_VIEWS: usize = 6;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateBody {
    name: String,
    /// Figures to start with in place of the usual ones.
    #[serde(default)]
    set: Set,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProposeBody {
    /// The version the caller has read.
    version: u64,
    #[serde(default)]
    set: Set,
    /// The revision to go on from, before `set` is done.
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    note: Option<String>,
    /// What to call the step.
    #[serde(default)]
    label: Option<String>,
    /// What the user has said may change although it is held.
    #[serde(default)]
    unlock: Vec<Hold>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ApplyBody {
    proposal: String,
    /// The version the proposal was made from.
    version: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StepBody {
    version: u64,
    /// Forward again rather than back.
    #[serde(default)]
    forward: bool,
}

/// Which plate of a project a question is about: a revision, a proposal, or the draft.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EvaluateBody {
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    proposal: Option<String>,
    /// The revision to compare with, in place of the plate's own.
    #[serde(default)]
    baseline: Option<String>,
    /// Try what these would leave open, in place of the plate's own locks.
    #[serde(default)]
    locks: Option<Locks>,
    /// Build the solid as well, and measure it.
    #[serde(default)]
    build: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewBody {
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    proposal: Option<String>,
    /// One picture each.
    #[serde(default)]
    views: Vec<View>,
    /// Cut the plate, and look at the cut face.
    #[serde(default)]
    cut: Option<Cut>,
    width: usize,
    height: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RevisionBody {
    version: u64,
    name: String,
    /// The code of the content the caller has reviewed.
    content_hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportBody {
    revision: String,
    /// The code of the content the caller has reviewed.
    content_hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CancelBody {
    job: String,
}

/// The plate a question is about.
struct Which {
    /// `draft`, a revision's id or a proposal's.
    of: String,
    spec: PlateSpec,
    locks: Locks,
    baseline: Option<String>,
    /// The version a proposal was made from, where the project has gone on since.
    outdated: Option<u64>,
}

pub(crate) fn no_revision(id: &str) -> Refusal {
    refuse(404, "notFound", format!("Không có mốc {id}."))
}

pub(crate) fn refused(message: String) -> Refusal {
    refuse(422, "refused", message)
}

/// How a plate stands: a word for a program to go by.
fn status(e: &Evaluation) -> &'static str {
    match (e.input_ok, e.shape_ok, e.rules_ok) {
        (false, _, _) => "badFigures",
        (_, false, _) => "noShape",
        (_, _, false) => "breaksRules",
        _ => "meetsRules",
    }
}

const RED: Rgb = [200, 30, 30];

fn tint(c: Cluster) -> Rgb {
    match c {
        Cluster::A => [22, 84, 150],
        Cluster::B => [166, 88, 0],
    }
}

/// What is written on a picture of a plate: each hole by its id at the place measured on the
/// solid, each fault with its figure, and a legend of the figures.
fn notes(title: &str, spec: &PlateSpec, e: &Evaluation, m: &Measured) -> Notes {
    let figure = view::figure;
    let top = m.bbox_max[2];
    let mut n = Notes::default();
    for h in &m.holes {
        let Some(id) = &h.id else { continue };
        let (cluster, p) = match id.starts_with('A') {
            true => (Cluster::A, &spec.a),
            false => (Cluster::B, &spec.b),
        };
        // A's names stand outside its holes and B's inside, so that they keep clear of each other.
        let out = Vec3::new(h.x - p.center_x, h.y - p.center_y, 0.0).unit_or_zero();
        let way = if cluster == Cluster::A { out } else { -out };
        n.marks.push(Mark {
            at: Vec3::new(h.x, h.y, top) + way * (h.d / 2.0),
            toward: way,
            text: id.clone(),
            color: tint(cluster),
        });
    }
    let faults: Vec<_> = e.blocking().collect();
    for f in faults.iter().take(12) {
        let (Some([a, b]), Some(v)) = (&f.segment, f.value) else {
            continue;
        };
        n.spans.push(Span {
            ends: [Vec3::new(a.x, a.y, top), Vec3::new(b.x, b.y, top)],
            text: figure(v),
            color: RED,
        });
    }
    let line = |color, text: String| Entry { color, text };
    n.legend.push(line(None, title.into()));
    let p = &spec.plate;
    n.legend.push(line(
        None,
        format!(
            "PLATE {} × {} × {} MM, VOLUME {} MM3",
            figure(p.width),
            figure(p.height),
            figure(p.thickness),
            figure(m.volume)
        ),
    ));
    let pattern = |c: Cluster, p: &Pattern| {
        line(
            Some(tint(c)),
            format!(
                "{}: 4 × ⌀{}, PITCH {} × {}, CENTRE {}, {}, TURNED {}°",
                c.name(),
                figure(p.diameter),
                figure(p.pitch_x),
                figure(p.pitch_y),
                figure(p.center_x),
                figure(p.center_y),
                p.rotation
            ),
        )
    };
    n.legend.push(pattern(Cluster::A, &spec.a));
    n.legend.push(pattern(Cluster::B, &spec.b));
    n.legend.push(match e.tightest() {
        Some(t) if !faults.is_empty() => line(
            Some(RED),
            format!(
                "BREAKS THE RULES IN {} PLACES, WORST {} OF {} MM",
                faults.len(),
                figure(t.value),
                figure(t.limit)
            ),
        ),
        _ => line(
            None,
            format!(
                "MEETS THE DISTANCES ENTERED: {} BETWEEN HOLES, {} TO EDGES. NOT A CERTIFICATE",
                figure(spec.rules.min_hole_gap),
                figure(spec.rules.min_edge_gap)
            ),
        ),
    });
    n.tags = vec![
        ("Title", title.into()),
        ("contentHash", e.content_hash.clone()),
    ];
    n
}

impl App {
    /// Answers a request of `who`, whose key was right.
    pub(crate) fn program(
        &self,
        method: &str,
        parts: &[&str],
        body: &[u8],
        who: &Program,
        visit: &Visit,
    ) -> Answered {
        match (method, parts) {
            ("GET", ["meta"]) => Ok(self.meta()),
            ("POST", ["cancel"]) => self.cancel(body, who),
            ("GET", ["projects"]) => self.list(),
            ("POST", ["projects"]) => self.begin(body, who),
            ("GET", ["projects", id]) => self.with_review(200, &self.store.load(id)?),
            ("POST", ["projects", id, "propose"]) => self.propose(id, body, who),
            ("POST", ["projects", id, "apply"]) => self.apply(id, body, who),
            ("POST", ["projects", id, "step"]) => self.step(id, body, who),
            ("POST", ["projects", id, "evaluate"]) => self.evaluate_one(id, body, who),
            ("POST", ["projects", id, "preview"]) => self.preview(id, body, who),
            ("POST", ["projects", id, "revisions"]) => self.freeze(id, body, who),
            ("POST", ["projects", id, "export"]) => self.pack_reviewed(id, body, who),
            (_, ["docks", rest @ ..]) => self.docks(method, rest, body, who),
            (_, ["traces", rest @ ..]) => self.traces(method, rest, body, who),
            (_, ["digits", rest @ ..]) => self.digits(method, rest, body, who),
            (_, ["segment-traces", rest @ ..]) => self.segment_traces(method, rest, body, who),
            (_, ["models", rest @ ..]) => self.models(method, rest, body, who, visit),
            _ => Err(refuse(404, "notFound", "Không có địa chỉ này.")),
        }
    }

    /// Takes back an earlier request of the same program, and tells how far that one was: `stopped`
    /// and nothing of it is or will be written, `committed` and what it writes stays, or `unknown`,
    /// where there is no such request (any more). Only the first is said to be `canceled`.
    fn cancel(&self, body: &[u8], who: &Program) -> Answered {
        let b: CancelBody = parse(body)?;
        let earlier = Program {
            name: who.name.clone(),
            job: Some(b.job),
            call: None,
        };
        let lane = earlier.lane().unwrap_or_default();
        let stands = self.calls.cancel(&lane);
        // Nobody waits for what the kernel still does for it, be it only a look at what was written.
        self.queue.cancel(&lane);
        let state = match stands {
            Some(Standing::Stopped) => "stopped",
            Some(Standing::Committed) => "committed",
            None => "unknown",
        };
        let canceled = stands == Some(Standing::Stopped);
        Ok(Reply::json(
            200,
            &json!({ "canceled": canceled, "state": state }),
        ))
    }

    /// A stored project and the review of its draft.
    fn with_review(&self, status: u16, s: &Stored) -> Answered {
        Ok(Reply::json(status, &self.reviewed(s)))
    }

    fn reviewed(&self, s: &Stored) -> Value {
        let d = &s.project.draft;
        let base = s.project.as_baseline(d.baseline.as_deref());
        let mut v = self.shown(s);
        v["evaluation"] = json!(evaluate(&d.spec, &d.locks, base.as_ref()));
        v
    }

    /// Starts a project. Asked again for the same one, it gives that one and makes no other.
    fn begin(&self, body: &[u8], who: &Program) -> Answered {
        let b: CreateBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        if b.set.keys().any(|k| k.starts_with("locks.")) {
            return Err(locks_are_the_users());
        }
        let mut project = Project::new(&name, starting_spec());
        let d = &mut project.draft;
        (d.spec, d.locks) = edited(&d.spec, &d.locks, &b.set).map_err(refused)?;
        usable(&review(&d.spec))?;
        let origins = Origins::started(&b.set);
        // Two calls that leave out different figures are not the same call.
        let said = json!(["create", name, content_hash(&d.spec), origins]);
        let key = sha256_hex(said.to_string().as_bytes());
        let act = Act {
            key: Some(key.clone()),
            ..who.act(format!("Tạo dự án “{name}”"))
        };
        match self
            .store
            .create_named(project, Trail::started(origins), &act)?
        {
            Ok(s) => self.with_review(201, &s),
            Err(s) if s.log.iter().any(|e| e.key.as_ref() == Some(&key)) => {
                let mut v = self.reviewed(&s);
                v["already"] = json!(true);
                Ok(Reply::json(200, &v))
            }
            Err(s) => Err(Refusal {
                more: json!({ "project": s.id }),
                ..refuse(
                    409,
                    "nameTaken",
                    format!("Đã có dự án khác tên “{name}”. Chọn tên khác, hoặc mở dự án đó."),
                )
            }),
        }
    }

    /// Works out a change without making it.
    fn propose(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ProposeBody = parse(body)?;
        if b.set.len() > MAX_SET {
            return Err(refuse(
                400,
                "badRequest",
                format!("Mỗi đề xuất đổi tối đa {MAX_SET} số liệu."),
            ));
        }
        if b.set.keys().any(|k| k.starts_with("locks.")) {
            return Err(locks_are_the_users());
        }
        let s = self.store.seen(id, b.version)?;
        let draft = &s.project.draft;
        let from_spec = match &b.from {
            Some(r) => &s.project.revision(r).ok_or_else(|| no_revision(r))?.spec,
            None => &draft.spec,
        };
        let had = Approvals::origins(&s, b.from.as_deref());
        // The locks are the user's, as they stand now: a revision does not bring its own back.
        let (spec, locks) = edited(from_spec, &draft.locks, &b.set).map_err(refused)?;
        if let Some(n) = &b.note
            && n.chars().count() > domain::NOTE
        {
            return Err(refused(format!(
                "Ghi chú dài tối đa {} ký tự.",
                domain::NOTE
            )));
        }
        let note = b.note.filter(|n| *n != draft.note);
        let moved_on = b.from.is_some() && b.from != draft.parent;
        let given: Vec<String> = b.set.keys().cloned().collect();
        let origins = had.after(from_spec, &spec, &given);
        // Naming a figure nobody gave is news, even at the value it has.
        let gives = had
            .unsaid(from_spec)
            .any(|(path, _)| given.iter().any(|g| g == path));
        let same = spec == draft.spec && locks == draft.locks;
        if same && note.is_none() && !moved_on && !gives {
            return Err(refuse(
                422,
                "noChange",
                "Đề xuất này không làm thay đổi gì ở bản nháp.",
            ));
        }
        // What is held is held against the draft, wherever the figures come from.
        let opened = held(&draft.spec, &spec, &draft.locks);
        let shut: Vec<Hold> = opened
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
        let base = s.project.as_baseline(draft.baseline.as_deref());
        let e = evaluate(&spec, &locks, base.as_ref());
        usable(&e)?;
        let label = b.label.as_deref().map(one_line).filter(|l| !l.is_empty());
        let label: String = label
            .unwrap_or_else(|| {
                let mut parts = Vec::new();
                parts.extend(b.from.as_ref().map(|r| format!("Sửa tiếp từ {r}")));
                parts.extend((!b.set.is_empty()).then(|| told(&b.set, called)));
                parts.extend(note.as_ref().map(|_| "Ghi chú".to_string()));
                parts.join("; ")
            })
            .chars()
            .take(LABEL)
            .collect();
        let mut p = Proposal {
            id: String::new(),
            project: id.into(),
            base_version: b.version,
            base: based_on(&s),
            base_spec: draft.spec.clone(),
            spec,
            locks,
            origins,
            from: b.from.clone(),
            note,
            label,
            opened,
        };
        p.id = p.code();
        let not_kept = self.proposals.hold(p.clone(), who.call())?;
        let answer = json!({
            "proposal": put_forward(&p, &e, not_kept),
            "evaluation": trimmed(e),
        });
        Ok(Reply::json(200, &answer))
    }

    /// Makes the change a proposal says, if the project is still as it was when it was made. Asked
    /// again, it says when that was done and does nothing.
    fn apply(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ApplyBody = parse(body)?;
        let s = self.store.load(id)?;
        if let Some(e) = s.log.iter().find(|e| e.key.as_ref() == Some(&b.proposal)) {
            let mut v = self.reviewed(&s);
            v["applied"] = json!({ "proposal": b.proposal, "version": e.version, "already": true });
            return Ok(Reply::json(200, &v));
        }
        let p = self
            .proposals
            .get(&b.proposal)
            .ok_or_else(|| gone(&b.proposal))?;
        if p.project != id {
            return Err(Refusal {
                more: json!({ "project": p.project }),
                ..refuse(
                    409,
                    "wrongProject",
                    format!("Đề xuất {} là của dự án khác.", p.id),
                )
            });
        }
        if p.base_version != b.version {
            return Err(Refusal {
                more: json!({ "baseVersion": p.base_version, "current": s.version }),
                ..refuse(
                    409,
                    "wrongVersion",
                    format!(
                        "Đề xuất {} lập trên phiên bản {}, không phải {}.",
                        p.id, p.base_version, b.version
                    ),
                )
            });
        }
        let mut what = p.label.clone();
        if !p.opened.is_empty() {
            let words: Vec<&str> = p.opened.iter().map(|h| h.words()).collect();
            what += &format!(" (được phép đổi {})", words.join("; "));
        }
        let act = Act {
            key: Some(p.id.clone()),
            ..who.act(what)
        };
        let s = self.store.change(id, p.base_version, &act, |s| {
            made_from(&p.base, &based_on(s), s.version, &s.log)?;
            let mut to = s.project.draft.clone();
            (to.spec, to.locks) = (p.spec.clone(), p.locks.clone());
            to.parent = p.from.clone().or(to.parent);
            to.note = p.note.clone().unwrap_or(to.note);
            if let Some(p) = s.project.draft_problems(&to).into_iter().next() {
                return Err(p.into());
            }
            let d = &s.project.draft;
            if (&to.spec, &to.locks, &to.parent) != (&d.spec, &d.locks, &d.parent) {
                let (spec, locks) = (to.spec.clone(), to.locks.clone());
                step_to(s, &p.label, spec, locks, p.origins);
            } else {
                given_again(s, p.origins);
            }
            s.project.draft = to;
            Ok(())
        })?;
        let mut v = self.reviewed(&s);
        v["applied"] = json!({ "proposal": p.id, "version": s.version, "already": false });
        Ok(Reply::json(200, &v))
    }

    fn step(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: StepBody = parse(body)?;
        // Only to say which step it is: what is written comes from the change below.
        let label = walk(&mut self.store.seen(id, b.version)?, b.forward).map_err(refused)?;
        let way = if b.forward {
            "Làm lại"
        } else {
            "Hoàn tác"
        };
        let act = who.act(format!("{way}: {label}"));
        let s = self.store.change(id, b.version, &act, |s| {
            // A program takes a step back, not a lock of the user's.
            let locks = s.project.draft.locks.clone();
            walk(s, b.forward)?;
            s.project.draft.locks = locks;
            Ok(())
        })?;
        self.with_review(200, &s)
    }

    /// The plate a question names, and only that one: it never falls back to another.
    fn which(
        &self,
        s: &Stored,
        revision: Option<&str>,
        proposal: Option<&str>,
    ) -> Result<Which, Refusal> {
        let draft = &s.project.draft;
        Ok(match (revision, proposal) {
            (Some(_), Some(_)) => {
                return Err(refuse(
                    400,
                    "badRequest",
                    "Chọn một mốc hoặc một đề xuất, không phải cả hai.",
                ));
            }
            (Some(id), None) => {
                let r = s.project.revision(id).ok_or_else(|| no_revision(id))?;
                Which {
                    of: r.id.clone(),
                    spec: r.spec.clone(),
                    locks: r.locks.clone(),
                    baseline: r.baseline.clone(),
                    outdated: None,
                }
            }
            (None, Some(id)) => {
                let p = self.proposals.get(id).filter(|p| p.project == s.id);
                let p = p.ok_or_else(|| gone(id))?;
                let on = p.base_version != s.version || p.base != based_on(s);
                Which {
                    of: p.id,
                    spec: p.spec,
                    locks: p.locks,
                    baseline: draft.baseline.clone(),
                    outdated: on.then_some(p.base_version),
                }
            }
            (None, None) => Which {
                of: "draft".into(),
                spec: draft.spec.clone(),
                locks: draft.locks.clone(),
                baseline: draft.baseline.clone(),
                outdated: None,
            },
        })
    }

    /// Reviews a draft, a revision or a proposal, and builds and measures its solid if asked to.
    fn evaluate_one(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: EvaluateBody = parse(body)?;
        let s = self.store.load(id)?;
        let w = self.which(&s, b.revision.as_deref(), b.proposal.as_deref())?;
        let baseline = b.baseline.or(w.baseline);
        let base = match &baseline {
            Some(o) => Some(
                s.project
                    .as_baseline(Some(o))
                    .ok_or_else(|| no_revision(o))?,
            ),
            None => None,
        };
        let locks = b.locks.unwrap_or(w.locks);
        let e = evaluate(&w.spec, &locks, base.as_ref());
        let solid = if b.build {
            buildable(&e)?;
            let spec = w.spec.clone();
            let built = self
                .queue
                .submit(who.lane().as_deref(), move |k, ctx| {
                    build(k, ctx, &spec, "kiem-tra")
                })?
                .wait()?;
            json!({
                "solid": built.solid,
                "readBack": built.step_read_back,
                "stepBytes": built.step.len(),
                "timings": built.timings,
            })
        } else {
            Value::Null
        };
        Ok(Reply::json(
            200,
            &json!({
                "id": s.id,
                "version": s.version,
                "of": w.of,
                "madeFromVersion": w.outdated,
                "status": status(&e),
                "spec": w.spec,
                "locks": locks,
                "comparedWith": baseline,
                "evaluation": e,
                "built": solid,
            }),
        ))
    }

    /// Pictures of a plate, of the solid the kernel builds for it now. Without that solid there is
    /// no picture: none is ever kept to be shown again.
    fn preview(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: PreviewBody = parse(body)?;
        if b.views.is_empty() || b.views.len() > MAX_VIEWS {
            return Err(refuse(
                400,
                "badRequest",
                format!("Mỗi lần xem từ một tới {MAX_VIEWS} hình."),
            ));
        }
        let s = self.store.load(id)?;
        let w = self.which(&s, b.revision.as_deref(), b.proposal.as_deref())?;
        let e = review(&w.spec);
        buildable(&e)?;
        let style = Style {
            width: b.width,
            height: b.height,
            hidden: true,
        };
        let what = match w.of.as_str() {
            "draft" => format!("DRAFT AT VERSION {}", s.version),
            of if of.starts_with('R') => format!("REVISION {of}"),
            of => format!("PROPOSAL {of}, NOT APPLIED"),
        };
        let title = format!("{} {what}, CONTENT {}", s.id, &e.content_hash[..12]);
        let (views, cut, spec, seen) = (b.views, b.cut, w.spec.clone(), e.clone());
        let (shots, legend) = self
            .queue
            .submit(who.lane().as_deref(), move |k, ctx| {
                let (solid, measured) = checked_solid(k, ctx, &spec)?;
                let fault = |e: springrep::Error| Failure::Kernel {
                    stage: "Vẽ hình",
                    reason: e.to_string(),
                };
                let notes = notes(&title, &spec, &seen, &measured);
                let mut shots = Vec::new();
                for v in views {
                    let left = cut
                        .map(|c| view::cut_away(ctx, &solid, c, v))
                        .transpose()
                        .map_err(fault)?;
                    let body = Body {
                        name: "",
                        solid: left.as_ref().unwrap_or(&solid),
                        color: COLORS[0],
                        show: Show::Solid,
                    };
                    let shot =
                        view::annotated(ctx, &[body], v, cut, style, &notes).map_err(fault)?;
                    shots.push((v.name(), shot));
                }
                let legend: Vec<String> = notes.legend.into_iter().map(|l| l.text).collect();
                Ok((shots, legend))
            })?
            .wait()?;
        let pictures: Vec<Value> = shots
            .iter()
            .map(|(view, s)| {
                json!({
                    "view": view,
                    "width": s.width,
                    "height": s.height,
                    "pixelsPerMm": s.scale,
                    "notes": s.notes,
                    "sha256": sha256_hex(&s.png),
                    "png": base64(&s.png),
                })
            })
            .collect();
        Ok(Reply::json(
            200,
            &json!({
                "id": s.id,
                "version": s.version,
                "of": w.of,
                "madeFromVersion": w.outdated,
                "status": status(&e),
                "contentHash": e.content_hash,
                "legend": legend,
                "pictures": pictures,
            }),
        ))
    }

    /// Saves the draft as a revision. Asked again for the same one, it gives that one.
    fn freeze(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: RevisionBody = parse(body)?;
        let name = checked_name(&b.name).map_err(refused)?;
        let saved = |s: &Stored, r: &str, already: bool| {
            let mut v = self.reviewed(s);
            v["saved"] = json!({ "revision": r, "already": already });
            Reply::json(if already { 200 } else { 201 }, &v)
        };
        let s = self.store.load(id)?;
        let same = |s: &Stored| {
            let all = s.project.revisions.iter();
            let mut all = all.filter(|r| r.name == name && r.content_hash == b.content_hash);
            all.next().map(|r| r.id.clone())
        };
        if let Some(r) = same(&s) {
            return Ok(saved(&s, &r, true));
        }
        let act = who.act(format!("Lưu mốc “{name}”"));
        let s = self.store.change(id, b.version, &act, |s| {
            if content_hash(&s.project.draft.spec) != b.content_hash {
                return Err("Bản nháp khác bản đã soát. Hãy soát lại rồi lưu.".into());
            }
            self.freeze_approved(s, &name)
        })?;
        let r = same(&s).unwrap_or_default();
        Ok(saved(&s, &r, false))
    }

    /// Packs a revision, only if it is the one the caller has reviewed. A revision never changes,
    /// so it does not matter what else was written since; and packed again, it gives the package
    /// it gave before.
    fn pack_reviewed(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ExportBody = parse(body)?;
        let mut s = self.store.load(id)?;
        if b.revision == "draft" {
            return Err(draft_is_not_packed(&s));
        }
        let r = s.project.revision(&b.revision);
        let r = r.ok_or_else(|| no_revision(&b.revision))?;
        if r.content_hash != b.content_hash {
            return Err(refuse(
                409,
                "wrongContent",
                format!("Mã nội dung không phải của mốc {}.", r.id),
            ));
        }
        let lane = who.lane();
        let yes = self.approved(&s, &b.revision)?;
        if let Some(made) = self.packed_before(&s.project, &b.revision, &yes, lane.as_deref())? {
            return Ok(self.packed(made, Some(s.version)));
        }
        let now = crate::clock::now();
        let made = self.pack(&s.project, &b.revision, &now, &yes, lane.as_deref())?;
        let act = who.act(format!("Xuất hồ sơ {}", b.revision));
        // Someone else may write between reading the version and noting the export on it.
        for _ in 0..5 {
            match self.note_export(id, s.version, &act, &made.record) {
                Err(StoreError::Conflict { .. }) => s = self.store.load(id)?,
                Ok(s) => return Ok(self.packed(made, Some(s.version))),
                Err(e @ (StoreError::Barred(_) | StoreError::Canceled)) => return Err(e.into()),
                Err(_) => break,
            }
        }
        Ok(self.packed(made, None))
    }
}

/// Figures out of range are no plate at all, and an agent has no use for keeping them.
fn usable(e: &Evaluation) -> Result<(), Refusal> {
    if e.input_ok {
        return Ok(());
    }
    let all: Vec<_> = e.blocking().collect();
    let words: Vec<&str> = all.iter().map(|f| f.message.as_str()).collect();
    Err(Refusal {
        more: json!({ "findings": all }),
        ..refuse(422, "badFigures", words.join(" "))
    })
}

fn buildable(e: &Evaluation) -> Result<(), Refusal> {
    if e.input_ok && e.shape_ok {
        return Ok(());
    }
    Err(refuse(
        422,
        "noShape",
        "Bố trí lỗ này không tạo thành một khối hợp lệ nên không dựng được.",
    ))
}

/// Why a draft is not packed: what it breaks, if it does, and else that it is not saved.
fn draft_is_not_packed(s: &Stored) -> Refusal {
    let e = review(&s.project.draft.spec);
    if e.passes() {
        return refuse(
            422,
            "notSaved",
            "Chỉ xuất được mốc đã lưu. Hãy lưu bản nháp thành một mốc trước.",
        );
    }
    PackageError::Blocked(e.blocking().cloned().collect()).into()
}

pub(crate) fn locks_are_the_users() -> Refusal {
    refuse(
        422,
        "locksAreTheUsers",
        "Khóa do người dùng đặt trên trang. Agent không tự mở hay đóng khóa.",
    )
}

pub(crate) fn gone(id: &str) -> Refusal {
    refuse(
        404,
        "proposalGone",
        format!("Không còn đề xuất {}.", one_line(id)),
    )
}

/// An evaluation without the search for alternatives, which is asked for by itself.
fn trimmed(mut e: Evaluation) -> Evaluation {
    e.search = None;
    e
}

/// A proposal as it is told: what it is for, what it does to each hole, and what to mind, last of
/// it that it is `not_kept` on the disk.
fn put_forward(p: &Proposal, e: &Evaluation, not_kept: Option<String>) -> Value {
    let base = Baseline {
        label: format!("bản nháp {}", p.base_version),
        spec: p.base_spec.clone(),
    };
    let d = diff(&base, &p.spec);
    let still: Vec<&str> = d
        .base_holes
        .iter()
        .map(|h| h.id.as_str())
        .filter(|id| d.moves.iter().all(|m| m.id != *id))
        .collect();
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
    if d.same_layout && !d.moves.is_empty() {
        mind.push("Khoan ra cùng một mặt bằng lỗ như trước.".into());
    }
    let others = e.findings.iter().filter(|f| !f.severity.blocks());
    mind.extend(others.map(|f| format!("{}. {}", f.title, f.message)));
    mind.extend(not_kept);
    json!({
        "id": p.id,
        "project": p.project,
        "baseVersion": p.base_version,
        "baseContentHash": content_hash(&p.base_spec),
        "contentHash": e.content_hash,
        "status": status(e),
        "label": p.label,
        "from": p.from,
        "changes": d.params,
        "holes": d.moves,
        "unchangedHoles": still,
        "opened": p.opened,
        "warnings": mind,
    })
}
