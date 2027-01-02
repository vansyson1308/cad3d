//! What the page and other programs may ask of a model's motion. Asking changes nothing: a pose is
//! worked out from the joints for whatever angle is named, and no turn of the handle is stored.
//! Each answer names the project's version and the code of the content it was worked out from.

use std::sync::Arc;
use std::time::Duration;

use parametric::conclusion::Conclusion;
use parametric::journey::{Course, journey};
use parametric::motion::SCHEMA;
use parametric::moving::{NOT_CHECKED, Study, convention};
use parametric::package::Saved;
use parametric::problem::Problem;
use parametric::proof::Checked;
use parametric::review::{Contact, Examined, Met, at_poses};
use parametric::sweep::{Seen, Swept};
use serde::Deserialize;
use serde_json::{Value, json};

use kinematics::solve::{NoPose, Pose};

use crate::agent::Program;
use crate::dock_api::handed_over;
use crate::model_api::{not_a_model, with_problems};
use crate::models::{ModelFile, ModelRevision};
use crate::project::one_line;
use crate::scans::Scan;
use crate::server::{Answered, App, Refusal, Reply, parse, refuse};

/// What an answer about motion is.
pub const RESULT: &str = "hsa.motion-result/v1";
const NO_MOTION: &str = "Mô hình này chưa khai khớp nào: không có khối motion.";
/// The most angles one request has solved.
pub const MAX_ANGLES: usize = 3601;
/// The most poses one answer gives in full.
pub const MAX_POSES: usize = 361;
/// The most pairs of a scan one answer gives.
pub const MAX_PAIRS_TOLD: usize = 200;
/// The longest one request waits for a scan, seconds.
pub const MAX_WAIT: f64 = 25.0;
/// The most poses one request has the solids tried at.
pub const MAX_TRIED: usize = 24;

/// Which content of a project a question about its motion is of. The version and the code are those
/// the asker last saw: where they no longer hold, it is told so and nothing is worked out.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct SolveBody {
    version: Option<u64>,
    content_hash: Option<String>,
    revision: Option<String>,
    proposal: Option<String>,
    /// Degrees of the driver, in any order.
    angles: Vec<f64>,
    range: Option<Range>,
    /// Which of the asked poses to give, from 0.
    offset: usize,
    limit: Option<usize>,
    /// Try the solids against each other at every asked pose.
    geometry: bool,
    lane: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Range {
    from: f64,
    to: f64,
    step: f64,
}

/// What came of one asked angle.
type Solved = Result<Pose, Box<Problem>>;

/// What a question about motion is asked of.
pub(crate) struct Asked {
    pub file: ModelFile,
    pub of: String,
    pub outdated: Option<u64>,
    pub examined: Arc<Examined>,
}

impl Asked {
    pub fn study(&self) -> &Study {
        let s = self.examined.study.as_ref();
        s.expect("looked at when it was asked for")
    }

    /// What every answer about motion begins with.
    pub fn head(&self) -> Value {
        json!({
            "schema": RESULT,
            "id": self.file.id,
            "version": self.file.version,
            "of": self.of,
            "madeFromVersion": self.outdated,
            "contentHash": self.examined.content_hash,
            "status": self.examined.status(),
        })
    }
}

impl Range {
    /// Its angles, both ends among them where the step meets them.
    fn angles(self) -> Result<Vec<f64>, Refusal> {
        let Range { from, to, step } = self;
        if !(step > 0.0 && to >= from) {
            let m = "range cần from không quá to và step trên 0, theo độ.";
            return Err(refuse(400, "badRequest", m));
        }
        let n = ((to - from) / step * (1.0 + 1e-12) + 1e-9).floor();
        if n >= MAX_ANGLES as f64 {
            return Err(too_many(n + 1.0));
        }
        // Counted, not added up, so that the last one is as sharp as the first.
        Ok((0..=n as usize)
            .map(|k| (from + step * k as f64).min(to))
            .collect())
    }
}

fn too_many(n: f64) -> Refusal {
    Refusal {
        more: json!({ "asked": n, "most": MAX_ANGLES }),
        ..refuse(
            422,
            "limit_exceeded",
            format!("Hỏi {n} góc một lần, tối đa {MAX_ANGLES}. Tăng step hoặc chia khoảng góc."),
        )
    }
}

/// The least and the most of one coordinate, each with its angle.
type Extent = Option<[(f64, f64); 2]>;

/// Those of each coordinate of the watched points.
#[derive(Default)]
struct Extents(Vec<[Extent; 3]>);

impl Extents {
    fn add(&mut self, k: usize, at: [f64; 3], angle: f64) {
        if self.0.len() <= k {
            self.0.resize(k + 1, [None; 3]);
        }
        for (seen, v) in self.0[k].iter_mut().zip(at) {
            let [least, most] = seen.get_or_insert([(v, angle); 2]);
            if v < least.0 {
                *least = (v, angle);
            }
            if v > most.0 {
                *most = (v, angle);
            }
        }
    }
}

impl App {
    /// The content a question is about, examined. Refuses where the asker saw another, and where it
    /// has no joints.
    pub(crate) fn asked_motion(
        &self,
        id: &str,
        (version, content_hash): (Option<u64>, Option<&str>),
        (revision, proposal): (Option<&str>, Option<&str>),
        lane: Option<&str>,
    ) -> Result<Asked, Refusal> {
        let file = match version {
            Some(v) => self.store.models.seen(id, v)?,
            None => self.store.models.load(id)?,
        };
        let w = self.which_model(&file, revision, proposal)?;
        let now = w.model.content_hash();
        if content_hash.is_some_and(|h| h != now) {
            let m = "Nội dung đã đổi so với bản đang hỏi. Đọc lại dự án rồi hỏi lại.";
            return Err(Refusal {
                more: json!({ "current": { "version": file.version, "contentHash": now } }),
                ..refuse(409, "stale_content", m)
            });
        }
        if w.model.motion.is_none() {
            return Err(refuse(422, "no_motion", NO_MOTION));
        }
        let examined = self.examined_model(lane, &w.model)?;
        if examined.study.is_none() {
            return Err(not_a_model(examined.problems.clone()));
        }
        Ok(Asked {
            file,
            of: w.of,
            outdated: w.outdated,
            examined,
        })
    }

    /// Where everything stands for the angles asked for; with none, what the mechanism is and
    /// whether it is settled.
    pub(crate) fn solve_motion(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: SolveBody = parse(body)?;
        let angles = match b.range {
            Some(_) if !b.angles.is_empty() => {
                let m = "Gửi angles hoặc range, không phải cả hai.";
                return Err(refuse(400, "badRequest", m));
            }
            Some(r) => r.angles()?,
            None => b.angles,
        };
        if angles.len() > MAX_ANGLES {
            return Err(too_many(angles.len() as f64));
        }
        let limit = b.limit.unwrap_or(MAX_POSES);
        if limit > MAX_POSES {
            let m = format!("Mỗi lần trả tối đa {MAX_POSES} tư thế. Dùng offset để đọc tiếp.");
            return Err(refuse(400, "badRequest", m));
        }
        if b.geometry && angles.len() > MAX_TRIED {
            let m = format!(
                "Mỗi lần thử va chạm tối đa {MAX_TRIED} góc. Muốn xét cả hành trình thì quét liên tục."
            );
            return Err(refuse(422, "limit_exceeded", m));
        }
        let lane = b.lane.map(|l| format!("motion:{}", one_line(&l)));
        let lane = lane.or_else(|| who.lane());
        let a = self.asked_motion(
            id,
            (b.version, b.content_hash.as_deref()),
            (b.revision.as_deref(), b.proposal.as_deref()),
            lane.as_deref(),
        )?;
        let s = a.study();
        let (from, to) = (s.plan.from, s.plan.to);
        // A shaft that goes round and round stands somewhere at any angle there is.
        let there = |a: &f64| s.plan.endless && a.is_finite() || (from..=to).contains(a);
        if let Some(out) = angles.iter().find(|a| !there(a)) {
            let why = s.no_pose(&NoPose::OutOfRange, Some(*out));
            return Err(with_problems(
                422,
                "angle_out_of_range",
                why.to_string(),
                &[why],
            ));
        }
        let poses: Vec<(f64, Solved)> = angles.iter().map(|&a| (a, s.pose(a))).collect();
        let tried = match b.geometry {
            true => Some(self.tried_at(&a.examined, &poses, lane.as_deref())?),
            false => None,
        };
        let last = b.offset.saturating_add(limit).min(poses.len());
        let given: Vec<Value> = poses
            .iter()
            .enumerate()
            .take(last)
            .skip(b.offset)
            .map(|(k, (angle, p))| {
                let mut v = match p {
                    Ok(p) => {
                        let mut v = s.told(p);
                        v["solved"] = json!(true);
                        if p.angle != *angle {
                            // Of another turn: the pose, and its code, are those within the first.
                            v["angle"] = json!(angle);
                            v["angleWithin"] = json!(p.angle);
                            if let Some(t) = s.seconds(*angle) {
                                v["seconds"] = json!(t);
                            }
                        }
                        v
                    }
                    Err(why) => json!({ "angle": angle, "solved": false, "problem": why }),
                };
                if let Some(t) = tried.as_ref().and_then(|t| t[k].as_ref()) {
                    v["geometry"] = t.clone();
                }
                v
            })
            .collect();
        // A mechanism that is settled at some angles only is not solved for having been asked there.
        let solved = s.is_solved() && poses.iter().all(|p| p.1.is_ok());
        let clean = |t: &Vec<Option<Value>>| {
            !t.is_empty()
                && t.iter()
                    .all(|t| t.as_ref().is_some_and(|t| t["clear"] == true))
        };
        let mut out = a.head();
        out["mechanism"] = s.facts();
        out["problems"] = json!(s.problems);
        out["states"] = json!({
            "kinematicSolved": solved,
            "geometryVerified": tried.as_ref().is_some_and(clean),
            "pathCoverage": "none",
            "commandSource": "request",
            "physicallyMeasured": false,
        });
        out["asked"] = json!({
            "count": poses.len(),
            "offset": b.offset,
            "given": given.len(),
            "next": (last < poses.len()).then_some(last),
        });
        out["summary"] = summary(s, &poses);
        out["poses"] = json!(given);
        out["convention"] = s.convention();
        out["notChecked"] = json!(NOT_CHECKED);
        Ok(Reply::json(200, &out))
    }

    /// How the solids meet at each solved pose, nothing at one that is not.
    fn tried_at(
        &self,
        e: &Arc<Examined>,
        poses: &[(f64, Solved)],
        lane: Option<&str>,
    ) -> Result<Vec<Option<Value>>, Refusal> {
        let there: Vec<Vec<_>> = poses
            .iter()
            .filter_map(|(_, p)| Some(p.as_ref().ok()?.bodies.clone()))
            .collect();
        let of = Arc::clone(e);
        let found = self.kernel_within(lane, move |ctx| {
            let poses: Vec<&[_]> = there.iter().map(Vec::as_slice).collect();
            at_poses(ctx, &of, &poses).map_err(|_| lightdock::build::Failure::Canceled)
        })?;
        let mut found = found.into_iter();
        let one = |(_, p): &(f64, Solved)| {
            p.as_ref().ok()?;
            let Met {
                assembly: a,
                problems,
            } = found.next()?;
            let shared = |p: &&parametric::review::Pair| p.contact == Contact::Overlapping;
            Some(json!({
                "clear": problems.is_empty(),
                "pairsInAll": a.pairs_in_all,
                "near": a.pairs,
                "interfering": a.pairs.iter().filter(shared).count(),
                "problems": problems,
            }))
        };
        Ok(poses.iter().map(one).collect())
    }
}

/// What the asked poses come to together, whichever of them are given.
fn summary(s: &Study, poses: &[(f64, Solved)]) -> Value {
    let (mut mm, mut deg, mut turned) = ((0.0, None), (0.0, None), 0.0f64);
    let mut squares = 0.0;
    let (mut solved, mut past) = (0usize, 0usize);
    let mut extents = Extents::default();
    for (angle, p) in poses
        .iter()
        .filter_map(|(a, p)| Some((*a, p.as_ref().ok()?)))
    {
        solved += 1;
        past += usize::from(!p.within_bounds());
        let worst = p.worst();
        squares += worst.mm * worst.mm;
        if mm.1.is_none() || worst.mm > mm.0 {
            mm = (worst.mm, Some(angle));
        }
        let d = worst.rad.to_degrees();
        if deg.1.is_none() || d > deg.0 {
            deg = (d, Some(angle));
        }
        turned = turned.max(p.squareness());
        for (k, w) in s.plan.watched.iter().enumerate() {
            let (world, within) = s.watched(p, w);
            extents.add(k, within.unwrap_or(world).to_array(), angle);
        }
    }
    let first = poses.iter().find_map(|(a, p)| {
        let why = p.as_ref().err()?;
        Some(json!({ "angle": a, "code": why.code }))
    });
    let probes: Vec<Value> = s
        .plan
        .watched
        .iter()
        .zip(&extents.0)
        .map(|(w, all)| {
            let axis = |k: usize| {
                all[k].map(|[least, most]| {
                    json!({
                        "least": least.0,
                        "leastAt": least.1,
                        "most": most.0,
                        "mostAt": most.1,
                        "travel": most.0 - least.0,
                    })
                })
            };
            json!({ "id": w.id, "x": axis(0), "y": axis(1), "z": axis(2) })
        })
        .collect();
    json!({
        "solved": solved,
        "unsolved": poses.len() - solved,
        "firstUnsolved": first,
        "pastBounds": past,
        "largestResidualMm": mm.0,
        "largestResidualMmAt": mm.1,
        "rmsResidualMm": (solved > 0).then(|| (squares / solved as f64).sqrt()),
        "largestResidualDeg": deg.0,
        "largestResidualDegAt": deg.1,
        "largestRotationError": turned,
        "probesAmongAsked": probes,
    })
}

/// Which part of a motion to write down.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CourseBody {
    /// A saved revision; the draft, only for finding faults, where none is named.
    #[serde(default)]
    revision: Option<String>,
    content_hash: String,
    /// The angles of the path. The driver's whole way, a degree at a time, unless given.
    #[serde(default)]
    range: Option<Range>,
    /// Angles of which there is to be a STEP file. Of a content with a target, unless given, the
    /// pose at 0 and the one that uses most of what it may.
    #[serde(default)]
    steps: Option<Vec<f64>>,
    #[serde(default)]
    diagnostic: bool,
}

/// The poses of `s` to hand over where nobody named any and there is a target: at 0, which all of
/// it can be put back to, and where the tool uses most of what it may be off by.
fn telling(s: &Study, swept: Option<&Swept>) -> Vec<f64> {
    let way = swept.and_then(|w| w.way.as_deref());
    let Some((_, at)) = way.and_then(Checked::worst) else {
        return Vec::new();
    };
    let p = &s.plan;
    let zero = if (p.from..=p.to).contains(&0.0) {
        0.0
    } else {
        p.from
    };
    let worst = p.from + (at.angle - p.from).rem_euclid(p.to - p.from);
    let mut out = vec![zero, worst];
    out.dedup();
    out
}

/// How long the making of a package waits for a scan it needs.
const PATIENCE: Duration = Duration::from_secs(25);

impl App {
    /// Hands over the motion of a revision a person said yes to, or, to find faults, of whatever is
    /// named. The scan it needs is started where there is none yet: after a restart, say.
    pub(crate) fn export_motion(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: CourseBody = parse(body)?;
        let lane = who.lane();
        let a = self.asked_motion(
            id,
            (None, Some(&b.content_hash)),
            (b.revision.as_deref(), None),
            lane.as_deref(),
        )?;
        let f = &a.file;
        let yes = match (&b.revision, b.diagnostic) {
            (_, true) => None,
            (Some(r), false) => Some(f.evidence(&self.store.approvals, r)?),
            (None, false) => {
                let m = "Chỉ xuất được hành trình của mốc đã duyệt. Muốn dữ liệu chẩn đoán của bản nháp thì đặt diagnostic: true; tệp sẽ mang nhãn chưa đạt.";
                return Err(refuse(422, "notSaved", m));
            }
        };
        let s = a.study();
        let whole = (s.plan.from, s.plan.to);
        let angles = match b.range {
            Some(r) => r.angles()?,
            None => {
                let step = 1.0f64.max((whole.1 - whole.0) / (MAX_ANGLES - 1) as f64);
                let range = Range {
                    from: whole.0,
                    to: whole.1,
                    step,
                };
                let mut all = range.angles()?;
                // The end of the way is told even where the step does not meet it.
                if all.last().is_some_and(|l| *l < whole.1) && all.len() < MAX_ANGLES {
                    all.push(whole.1);
                }
                all
            }
        };
        let outside = |a: &&f64| !(whole.0..=whole.1).contains(*a);
        let asked = b.steps.as_deref().unwrap_or_default();
        if let Some(out) = angles.iter().chain(asked).find(outside) {
            let why = s.no_pose(&NoPose::OutOfRange, Some(*out));
            return Err(with_problems(
                422,
                "angle_out_of_range",
                why.to_string(),
                &[why],
            ));
        }
        let swept = match &yes {
            Some(yes) => {
                let swept = self.swept_whole(&a)?;
                // After a new start or with another version, or where time ran out, it may not be
                // what the person was shown.
                Some(match &yes.path {
                    None => swept,
                    Some(p) => Arc::new(p.as_shown(&swept).ok_or_else(|| {
                        let m = "Kết quả quét bây giờ khác kết quả mà người duyệt đã xem. Mở mốc này trên trang và duyệt lại.";
                        refuse(409, "stale_approval", m)
                    })?),
                })
            }
            None => {
                let seen = self.scans.of(id, &a.examined, whole);
                seen.and_then(|s| s.found())
            }
        };
        let r = b.revision.as_deref().and_then(|r| f.revision(r));
        let saved = Saved {
            project: f.name.clone(),
            revision: r.map_or_else(|| "draft".into(), |r| r.id.clone()),
            name: r.map_or_else(|| "Bản nháp".into(), |r| r.name.clone()),
            note: r.map(|r| r.note.clone()).unwrap_or_default(),
            created_at: r.map(|r| r.created_at.clone()).unwrap_or_default(),
            content_hash: a.examined.content_hash.clone(),
            model: r.map_or(&f.model, |r| &r.model).value(),
        };
        let course = Course {
            angles,
            steps: b.steps.unwrap_or_else(|| telling(s, swept.as_deref())),
        };
        let e = Arc::clone(&a.examined);
        // A yes from before there was a record of sources makes a package as they were then.
        let old = yes.as_ref().is_some_and(|y| y.sources_sha256.is_none());
        let sources = (!old).then(|| f.record(b.revision.as_deref().filter(|_| r.is_some())));
        let made = self.kernel_within(lane.as_deref(), move |ctx| {
            Ok(journey(
                ctx,
                (&saved, &e),
                yes.as_ref(),
                swept.as_deref(),
                course,
                sources.as_ref(),
            ))
        })??;
        Ok(handed_over(&made.file_name, made.bytes, f.version))
    }

    /// The parts of `e` where the joints put them at the angle `at`.
    pub(crate) fn posed(
        &self,
        e: &Arc<Examined>,
        at: f64,
        lane: Option<&str>,
    ) -> Result<Arc<Examined>, Refusal> {
        let Some(s) = &e.study else {
            return Err(refuse(422, "no_motion", NO_MOTION));
        };
        let pose = s.pose(at).map_err(|why| {
            let code = why.code;
            with_problems(422, code, why.to_string(), &[*why])
        })?;
        let of = Arc::clone(e);
        self.kernel_within(lane, move |ctx| {
            of.posed(ctx, &pose.bodies)
                .map_err(|_| lightdock::build::Failure::Canceled)
        })
        .map(Arc::new)
    }

    /// What the scan of the driver's whole way found, waited for a while.
    fn swept_whole(&self, a: &Asked) -> Result<Arc<Swept>, Refusal> {
        let s = a.study();
        let whole = (s.plan.from, s.plan.to);
        let there = self.scans.of(&a.file.id, &a.examined, whole);
        let there = there.or_else(|| self.scans.start(&a.file.id, &a.examined, whole));
        let Some(scan) = there else {
            return Err(refuse(503, "busy", TOO_MANY));
        };
        scan.wait(PATIENCE);
        scan.found().ok_or_else(|| Refusal {
            more: json!({ "scan": scan.told() }),
            ..refuse(
                409,
                "scan_running",
                "Đang quét cả hành trình cho nội dung này. Chờ phép quét xong rồi xuất lại.",
            )
        })
    }
}

/// Which stretch of a model's motion to scan.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ScanBody {
    version: Option<u64>,
    content_hash: Option<String>,
    revision: Option<String>,
    proposal: Option<String>,
    /// Degrees. The driver's whole way where neither is said.
    from: Option<f64>,
    to: Option<f64>,
    wait: WaitBody,
}

/// How long to wait for a scan, and which of its pairs to give.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct WaitBody {
    seconds: f64,
    offset: usize,
    limit: Option<usize>,
}

const TOO_MANY: &str = "Đang có quá nhiều phép quét chờ. Chờ một phép quét xong hoặc hủy bớt.";

/// What the sheet a person approves says of the way of a model that moves.
pub(crate) struct Way {
    pub told: Value,
    /// What goes with their yes. `None` as long as the whole way has not been gone over for this very
    /// content, or where something was found that bars it.
    pub seen: Option<Seen>,
}

impl App {
    /// Starts the scan of a stretch, or finds the one of the same content and stretch.
    pub(crate) fn scan_motion(&self, id: &str, body: &[u8], who: &Program) -> Answered {
        let b: ScanBody = parse(body)?;
        let lane = who.lane();
        let a = self.asked_motion(
            id,
            (b.version, b.content_hash.as_deref()),
            (b.revision.as_deref(), b.proposal.as_deref()),
            lane.as_deref(),
        )?;
        let s = a.study();
        let whole = (s.plan.from, s.plan.to);
        let (from, to) = (b.from.unwrap_or(whole.0), b.to.unwrap_or(whole.1));
        if !(whole.0 <= from && from < to && to <= whole.1) {
            let m = format!(
                "Khoảng quét phải nằm trong khoảng của driver, {}° đến {}°, và from nhỏ hơn to.",
                whole.0, whole.1
            );
            return Err(Refusal {
                more: json!({ "from": whole.0, "to": whole.1 }),
                ..refuse(422, "range_invalid", m)
            });
        }
        if !s.is_solved() {
            let m = "Cơ cấu chưa giải được trên cả khoảng của driver nên chưa quét. Sửa các mục trong problems trước.";
            return Err(with_problems(422, "motion_unsolved", m.into(), &s.problems));
        }
        self.scope_of(&a.examined, lane.as_deref())?;
        let Some(scan) = self.scans.start(id, &a.examined, (from, to)) else {
            return Err(refuse(503, "busy", TOO_MANY));
        };
        self.scan_told(&a.file, &scan, b.wait)
    }

    /// How a scan stands, and what it found once it is through.
    pub(crate) fn look_at_scan(&self, id: &str, scan: &str, body: &[u8]) -> Answered {
        let b: WaitBody = match body.is_empty() {
            true => WaitBody::default(),
            false => parse(body)?,
        };
        let f = self.store.models.load(id)?;
        self.scan_told(&f, &*self.scan_of(&f, scan)?, b)
    }

    pub(crate) fn cancel_scan(&self, id: &str, scan: &str) -> Answered {
        let f = self.store.models.load(id)?;
        let s = self.scan_of(&f, scan)?;
        self.scans.cancel(&s);
        self.scan_told(&f, &s, WaitBody::default())
    }

    /// What is known of the whole way of `e`, a model of `f`. `None` of a still one.
    pub(crate) fn way_of(&self, f: &ModelFile, e: &Examined) -> Option<Way> {
        let s = e.study.as_ref()?;
        let scan = self.scans.of(&f.id, e, (s.plan.from, s.plan.to));
        let found = scan.as_ref().and_then(|s| s.found());
        let seen = found.as_ref().and_then(|s| s.seen());
        let why = match (&found, &seen) {
            (_, Some(_)) => None,
            (None, None) => Some("path_unchecked"),
            (Some(_), None) => Some("path_barred"),
        };
        Some(Way {
            told: json!({
                "why": why,
                // Another project of the very same content may have had it scanned.
                "scan": scan.filter(|s| s.project == f.id).map(|s| s.told()),
                "conclusion": found.as_ref().map_or_else(
                    || Conclusion::by(e, &Value::Null).told(),
                    |s| s.conclusion().told(),
                ),
                "result": found.map(|s| s.told(0, MAX_PAIRS_TOLD)),
            }),
            seen,
        })
    }

    fn scan_of(&self, f: &ModelFile, scan: &str) -> Result<Arc<Scan>, Refusal> {
        let gone = || {
            let m = "Không có phép quét này: chương trình đã mở lại, hoặc đã có nhiều phép quét mới hơn. Quét lại.";
            refuse(404, "scan_gone", m)
        };
        let s = self.scans.get(scan).ok_or_else(gone)?;
        // One of a proposal stays with the project it was asked in.
        if s.project != f.id {
            return Err(gone());
        }
        Ok(s)
    }

    /// What was found is of the content it names. Whether that is still the draft is said beside it,
    /// so that nobody takes it for what is found of a draft that has changed since.
    fn scan_told(&self, f: &ModelFile, scan: &Scan, w: WaitBody) -> Answered {
        let limit = w.limit.unwrap_or(MAX_PAIRS_TOLD);
        if limit > MAX_PAIRS_TOLD || !(0.0..=MAX_WAIT).contains(&w.seconds) {
            let m = format!(
                "Mỗi lần chờ tối đa {MAX_WAIT} giây và đọc tối đa {MAX_PAIRS_TOLD} cặp. Dùng offset để đọc tiếp."
            );
            return Err(refuse(400, "badRequest", m));
        }
        scan.wait(Duration::from_secs_f64(w.seconds));
        let draft = f.model.content_hash();
        let same = |r: &&ModelRevision| r.content_hash == scan.content_hash;
        let revisions: Vec<&str> = f
            .revisions
            .iter()
            .filter(same)
            .map(|r| r.id.as_str())
            .collect();
        let found = scan.found();
        // It was worked out as the scan began, and is told with what was found.
        let scope = found
            .as_ref()
            .and_then(|_| self.scopes.get(&scan.content_hash));
        let scope = match (scope, self.known_models.get(&scan.content_hash)) {
            (None, Some(e)) if found.is_some() => self.scope_of(&e, None)?,
            (scope, _) => scope.map_or(Value::Null, |v| (*v).clone()),
        };
        Ok(Reply::json(
            200,
            &json!({
                "schema": RESULT,
                "id": f.id,
                "version": f.version,
                "contentHash": scan.content_hash,
                "isDraft": draft == scan.content_hash,
                "revisions": revisions,
                "scan": scan.told(),
                "result": found.as_ref().map(|s| s.told(w.offset, limit)),
                // It is what may be called passed or not, over the driver's whole way.
                "conclusion": found.as_ref().map(|s| s.conclusion().told()),
                // Of what that is a word, and of what it is none.
                "scope": scope,
            }),
        ))
    }
}

/// What a program can know of the motion of models before it asks.
pub fn limits() -> Value {
    json!({
        "schema": SCHEMA,
        "result": RESULT,
        "solver": kinematics::solve::VERSION,
        "joints": {
            "fixed": "0 bậc tự do: giữ hai chi tiết như khi đặt",
            "revolute": "1 góc, độ",
            "prismatic": "1 hành trình, mm",
            "pin_in_slot": "chốt lý tưởng trên đường giữa rãnh: 1 hành trình và 1 góc",
            "cam_roller": "con lăn tròn luôn tựa mặt ngoài của cam đĩa: biên dạng đọc từ khối đã dựng, bán kính khai rõ",
            "point_on_plane": "một điểm luôn nằm trong mặt phẳng, để truyền một hành trình mà không chặn trượt ngang",
        },
        "driver": "đúng một khớp revolute; endless: true khi trục quay mãi, một vòng 360 độ",
        "loops": "Chuỗi hở đi được trong không gian. Vòng kín phải phẳng: mọi trục quay song song, mọi hướng trượt vuông góc với chúng. point_on_plane khép được vòng trong không gian.",
        "limits": {
            "joints": parametric::motion::MAX_JOINTS,
            "probes": parametric::motion::MAX_PROBES,
            "contacts": parametric::motion::MAX_CONTACTS,
            "driverRangeDeg": kinematics::solve::MAX_RANGE,
            "anglesPerRequest": MAX_ANGLES,
            "posesPerAnswer": MAX_POSES,
            "posesWithGeometry": MAX_TRIED,
            "pairsPerAnswer": MAX_PAIRS_TOLD,
            "waitSeconds": MAX_WAIT,
            "scanSeconds": crate::scans::LONGEST.as_secs(),
        },
        "scan": parametric::sweep::limits(),
        "placedMm": kinematics::mechanism::PLACED_MM,
        "solvedMm": kinematics::solve::SOLVED_MM,
        "convention": convention(),
        "notChecked": NOT_CHECKED,
        "notOffered": {
            "loopInSpace": "Vòng kín không phẳng: trả loop_unsupported.",
            "gears": "Chưa có bánh răng hay quan hệ truyền quay nào khác. Cam chỉ có cam đĩa đẩy con lăn từ phía ngoài.",
            "manyDrivers": "Mỗi mô hình một khớp dẫn.",
            "dynamics": "Không tính lực, mô-men, ma sát hay quán tính.",
        },
    })
}
