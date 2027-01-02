//! Whether the parts of a model run into each other between the angles that were looked at. The
//! `kinematics` crate goes over the driver's way and proves what it can; here the model's own ids are
//! put to it, and what it says is told in degrees and millimetres.
//!
//! Three things are kept apart in all of it: what is proved over a whole stretch, what was seen at
//! single angles, and what is not shown. Nothing that is not shown is ever told as clear.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::time::Duration;

use kinematics::mechanism::Kind as Joins;
use kinematics::scan::{
    Bounds, Budget, Contact, Coverage, JointReach, Overlap, Pair, Region, Report, Settings, State,
    Status, Stopped, Why, scan,
};
use kinematics::solve::Solver;
use lightdock::archive::alike;
use lightdock::build::LENGTH_TOLERANCE;
use lightdock::spec::sha256_hex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use springrep::topo::Brep;

use crate::conclusion::{Conclusion, Status as Stands, unsaid, unsolved};
use crate::expr::said;
use crate::moving::{Study, told, unit};
use crate::problem::Problem;
use crate::proof::{Checked, NoCheck, check, due};
use crate::resolve::Placed;
use crate::review::{Examined, plain};
use crate::words::finds;

/// What a report of a scan is.
pub const RESULT: &str = "hsa.motion-scan/v1";
/// The most stretches one pair is told by. All of them are counted.
const TOLD: usize = 40;

/// What a scan does not look at, beside what no answer about motion does.
pub const NOT_CHECKED: [&str; 4] = [
    "Quét xét khối danh nghĩa của vật rắn trên khớp lý tưởng, chưa xét dung sai, độ rơ hay biến dạng.",
    "“clear” nghĩa là đã chứng minh hai khối không chạm nhau trên cả khoảng góc đã quét, không phải an toàn khi vận hành.",
    "Vùng tiếp xúc đã khai chỉ được bỏ qua trong đúng vùng đó, tới đúng độ sâu đã khai. Lực, ma sát và mòn ở đó chưa xét.",
    "Chỉ xét các chi tiết của mô hình này, không xét vật bên ngoài, dây, tay người hay chi tiết chưa vẽ.",
];

/// What was known of the way of a mechanism when a person said yes to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Seen {
    pub scanner: String,
    pub from: f64,
    pub to: f64,
    /// `continuous` or `partial`.
    pub coverage: String,
    pub verdict: String,
    /// What was not proved, and what the person was told of.
    pub unproved_intervals: usize,
    pub unproved_degrees: f64,
    /// The code of the whole report.
    pub report_sha256: String,
    /// What was concluded of the way as a whole, which the yes does not change. One from before that
    /// was told has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conclusion: Option<Stands>,
}

impl Seen {
    /// Whether `s` is the very scan that was looked at.
    pub fn is_what(&self, s: &Swept) -> bool {
        self.as_shown(s).is_some()
    }

    /// `s` as it was shown to who looked at it, if it is the scan that was looked at: one of before
    /// may tell the same findings in the words of its time.
    pub fn as_shown(&self, s: &Swept) -> Option<Swept> {
        let mut all = std::iter::once(s.clone()).chain(s.as_before());
        all.find(|s| self.report_sha256 == s.sha256())
    }

    /// Whether `scan`, a whole report as it is written down, is the one that was looked at, and
    /// says what is told of it here.
    pub(crate) fn is_of(&self, scan: &Value) -> bool {
        let told = json!([
            self.scanner,
            self.from,
            self.to,
            self.coverage,
            self.verdict,
            self.unproved_intervals,
            self.unproved_degrees,
        ]);
        let said = json!([
            scan["scanner"],
            scan["from"],
            scan["to"],
            scan["coverage"],
            scan["verdict"],
            scan["unproved"]["intervals"],
            scan["unproved"]["degrees"],
        ]);
        let concluded = Conclusion::of(true, &[], scan).status();
        told == said
            && self.conclusion.is_none_or(|c| c == concluded)
            && self.report_sha256 == sha256_hex(scan.to_string().as_bytes())
    }
}

/// How long a scan may go on, and where it says how far it is.
#[derive(Clone, Debug, Default)]
pub struct Limits {
    pub wall_time: Option<Duration>,
    /// The share that is done, in ten thousandths.
    pub progress: Option<Arc<AtomicU32>>,
}

/// Why there is no report.
#[derive(Clone, Debug)]
pub enum NoSweep {
    Canceled,
    /// The motion cannot be scanned as it is.
    Problem(Box<Problem>),
}

/// What a scan found, and of what.
#[derive(Clone, Debug)]
pub struct Swept {
    pub content_hash: String,
    /// The whole way of the driver, degrees. The report says how much of it was gone over.
    pub whole: (f64, f64),
    pub report: Report,
    /// The placed parts, as the report numbers them.
    bodies: Vec<String>,
    joints: Vec<(String, Joins)>,
    /// The declared contacts: id, and the two parts.
    contacts: Vec<(String, [usize; 2])>,
    /// Whether the joints are settled all the way, and what stands in the way of it.
    solved: (bool, Vec<&'static str>),
    /// Of a model that has a target or a cam: how its way as a whole compares with that. None where
    /// only a part of the way was gone over.
    pub way: Option<Arc<Checked>>,
    /// Which layers the model has for that.
    due: Vec<&'static str>,
}

/// Goes over the driver's way from `from` to `to`. Where that is all of it, the way is held against
/// the target of the model too, and its cams are looked at.
pub fn sweep(
    ctx: &Ctx,
    e: &Examined,
    (from, to): (f64, f64),
    limits: Limits,
) -> Result<Swept, NoSweep> {
    let Some(study) = &e.study else {
        let m = "Mô hình này chưa khai khớp nào: không có khối motion.";
        let p = Problem::new("no_motion", "motion", m, "Thêm khối motion rồi quét.");
        return Err(NoSweep::Problem(Box::new(p)));
    };
    let refused = |p: Problem| NoSweep::Problem(Box::new(p));
    let solver: &Solver = match &study.solver {
        Some(s) if s.freedom().with_driver == 0 => s,
        _ => return Err(refused(study.cannot())),
    };
    let solids = solids(e);
    let whole = from <= study.plan.from && to >= study.plan.to;
    let due = due(&e.model);
    let way = match whole && !due.is_empty() {
        true => match check(ctx, e) {
            Ok(c) => Some(Arc::new(c)),
            Err(NoCheck::Canceled) => return Err(NoSweep::Canceled),
            Err(NoCheck::Problem(p)) => return Err(NoSweep::Problem(p)),
        },
        false => None,
    };
    let contacts: Vec<Contact> = study.plan.meant.iter().map(contact).collect();
    let settings = Settings {
        wall_time: limits.wall_time,
        progress: limits.progress,
        ..Settings::over(from, to)
    };
    let report = match scan(ctx, solver, &solids, &contacts, &settings) {
        Ok(r) => r,
        Err(Stopped::Canceled) => return Err(NoSweep::Canceled),
        Err(Stopped::Wrong(why)) => {
            let m = format!("Không quét được khoảng này: {why}.");
            let fix = "Hỏi một khoảng nằm trong driver.from và driver.to.";
            return Err(refused(Problem::new(
                "range_invalid",
                "motion.driver",
                m,
                fix,
            )));
        }
    };
    let m = &study.plan.mechanism;
    Ok(Swept {
        content_hash: e.content_hash.clone(),
        whole: (study.plan.from, study.plan.to),
        report,
        bodies: m.bodies.iter().map(|b| b.id.clone()).collect(),
        joints: m.joints.iter().map(|j| (j.id.clone(), j.kind)).collect(),
        contacts: study
            .plan
            .meant
            .iter()
            .map(|c| (c.id.clone(), c.between))
            .collect(),
        solved: (study.is_solved(), unsolved(&study.problems)),
        way,
        due,
    })
}

/// The solid of each placed part, in its own axes, as the bodies of its joints are numbered.
pub(crate) fn solids(e: &Examined) -> Vec<Option<Arc<Brep>>> {
    let one = |p: &Placed| e.part(&p.part).and_then(|q| q.body.clone());
    e.placed().iter().map(one).collect()
}

pub(crate) fn contact(c: &crate::moving::Meant) -> Contact {
    Contact {
        a: c.between[0],
        b: c.between[1],
        on: c.on,
        region: Region {
            origin: c.origin,
            axis: c.axis,
            radius: c.radius,
            from: c.from,
            to: c.to,
        },
        depth: c.depth,
    }
}

/// How a pair, or all of them together, stands, worst last.
fn rank(s: Status) -> usize {
    match s {
        Status::Clear => 0,
        Status::Contact => 1,
        Status::Touching => 2,
        Status::Inconclusive => 3,
        Status::Overlap => 4,
    }
}

pub fn status_name(s: Status) -> &'static str {
    ["clear", "contact", "touching", "inconclusive", "overlap"][rank(s)]
}

/// A sum of nothing is nothing, and never minus nothing.
fn degrees(all: f64) -> f64 {
    all + 0.0
}

fn why_told(w: &Why) -> Value {
    let (code, more) = match w {
        Why::NoPose => ("no_pose", None),
        Why::Budget(Budget::KernelCalls) => ("budget_kernel_calls", None),
        Why::Budget(Budget::NodeVisits) => ("budget_node_visits", None),
        Why::Budget(Budget::WallTime) => ("budget_wall_time", None),
        Why::Shortest => ("shortest_interval", None),
        Why::Coarse => ("too_near_to_tell", None),
        Why::Kernel(e) => ("kernel", Some(e)),
        Why::NoSkin(e) => ("no_triangles", Some(e)),
    };
    json!({ "code": code, "detail": more })
}

fn state_told(s: &State) -> Value {
    match s {
        State::Clear { at_least } => json!({ "status": "clear", "gapAtLeastMm": at_least }),
        State::Touching { proved } => json!({ "status": "touching", "proved": proved }),
        State::Contact { depth, elsewhere } => {
            json!({ "status": "contact", "depthAtMostMm": depth, "alsoTouchesElsewhere": elsewhere })
        }
        State::Overlap => json!({ "status": "overlap" }),
        State::Unsettled(w) => json!({ "status": "inconclusive", "why": why_told(w) }),
    }
}

impl Swept {
    pub fn body(&self, k: usize) -> &str {
        &self.bodies[k]
    }

    /// Whether the whole way of the driver was gone over, whatever came of it.
    pub fn is_whole(&self) -> bool {
        self.report.from <= self.whole.0 && self.report.to >= self.whole.1
    }

    /// Whether every pair is settled by proof at every angle of the driver's whole way. Nothing is
    /// said by it of what they were settled as.
    pub fn is_continuous(&self) -> bool {
        self.is_whole() && self.is_proved()
    }

    /// Whether every pair is settled by proof over the stretch that was gone over. A part that could
    /// not be made was held against no other, so nothing is settled of its pairs.
    fn is_proved(&self) -> bool {
        self.report.coverage == Coverage::Continuous && self.report.without_solid.is_empty()
    }

    /// What of it goes with a yes. `None` where there can be none: a part of the way or a part of the
    /// model was left out, or something was found that bars it.
    pub fn seen(&self) -> Option<Seen> {
        let all = self.is_whole() && self.report.without_solid.is_empty();
        if !all || self.problems().iter().any(Problem::is_error) {
            return None;
        }
        Some(Seen {
            scanner: self.report.version.into(),
            from: self.report.from,
            to: self.report.to,
            coverage: self.coverage_name().into(),
            verdict: status_name(self.verdict()).into(),
            unproved_intervals: self.report.unsettled,
            unproved_degrees: degrees(self.report.unsettled_degrees),
            report_sha256: self.sha256(),
            conclusion: Some(self.conclusion().status()),
        })
    }

    /// What is concluded of the driver's whole way.
    pub fn conclusion(&self) -> Conclusion {
        let (solved, unsolved) = &self.solved;
        Conclusion::of(*solved, unsolved, &self.told(0, 0))
    }

    /// Whether everything the scan can speak of is as it should be: gone over whole, all of it
    /// proved, no two bodies in one place and every joint shown to keep within its bounds.
    pub fn is_clean(&self) -> bool {
        self.conclusion().passes()
    }

    /// The same scan as one of the content `content_hash`, which must have the same solids and joints:
    /// see [`crate::model::Model::moving_hash`].
    pub fn of_content(&self, content_hash: &str) -> Swept {
        let way = self.way.as_ref();
        Swept {
            content_hash: content_hash.into(),
            way: way.map(|w| Arc::new(w.of_content(content_hash))),
            ..self.clone()
        }
    }

    /// The same finding in the words of each time before, those of round 10 last. None where those
    /// are the words of today.
    pub fn as_before(&self) -> Vec<Swept> {
        let all = self.way.iter().flat_map(|way| way.as_before());
        let told = |way| Swept {
            way: Some(Arc::new(way)),
            ..self.clone()
        };
        all.map(told).collect()
    }

    /// Whether time ran out on it: then another scan of the same may show more, or less.
    pub fn ran_out_of_time(&self) -> bool {
        self.report.out_of_time
    }

    /// The worst that any pair is, and what is not shown of any.
    pub fn verdict(&self) -> Status {
        let all = self.report.pairs.iter().map(|p| p.status);
        let worst = all.max_by_key(|&s| rank(s)).unwrap_or(Status::Clear);
        if !self.is_proved() && rank(worst) < rank(Status::Inconclusive) {
            Status::Inconclusive
        } else {
            worst
        }
    }

    pub fn coverage_name(&self) -> &'static str {
        match self.is_continuous() {
            true => "continuous",
            false => "partial",
        }
    }

    /// What it means for the model. An overlap bars a yes; the rest is said and left to a person.
    pub fn problems(&self) -> Vec<Problem> {
        let mut out: Vec<Problem> = Vec::new();
        for p in &self.report.pairs {
            for o in &p.overlaps {
                out.push(self.overlap(p, o));
            }
        }
        for j in &self.report.joints {
            out.extend(self.past(j));
        }
        out.extend(self.way.iter().flat_map(|w| w.problems.clone()));
        let open = |p: &&Pair| p.status == Status::Inconclusive || p.unsettled > 0;
        let open: Vec<&Pair> = self.report.pairs.iter().filter(open).collect();
        if !open.is_empty() || !self.report.no_pose.is_empty() {
            let r = &self.report;
            let m = format!(
                "Chưa chứng minh được {} đoạn, dài tổng cộng {}°, ở {} cặp chi tiết. Không được coi các đoạn đó là không va chạm.",
                r.unsettled,
                said(r.unsettled_degrees),
                open.len()
            );
            let fix = "Xem từng cặp trong pairs. Tăng khe hở, khai contacts ở chỗ tiếp xúc có chủ đích, hoặc quét riêng đoạn đó.";
            let named: Vec<Value> = open
                .iter()
                .take(TOLD)
                .map(|p| json!({ "between": [self.body(p.a), self.body(p.b)], "intervals": p.unsettled, "degrees": degrees(p.unsettled_degrees) }))
                .collect();
            let p = Problem::new("path_unproven", "motion.driver", m, fix).caution();
            out.push(p.with(json!({
                "intervals": r.unsettled,
                "degrees": degrees(r.unsettled_degrees),
                "pairs": named,
                "noPose": r.no_pose,
            })));
        }
        for p in &self.report.pairs {
            if p.status == Status::Touching {
                out.push(self.touching(p));
            }
        }
        let missing = &self.report.without_solid;
        if !missing.is_empty() {
            let ids: Vec<&str> = missing.iter().map(|&k| self.body(k)).collect();
            let m = format!(
                "Chưa quét {} chi tiết vì chưa dựng được khối: {}. Mọi cặp có chúng đều chưa được xét.",
                ids.len(),
                ids.join(", ")
            );
            let fix = "Sửa hình của các chi tiết này trước rồi quét lại.";
            let p = Problem::new("path_unproven", "motion.driver", m, fix).caution();
            out.push(p.with(json!({ "withoutSolid": ids })));
        }
        out
    }

    fn overlap(&self, p: &Pair, o: &Overlap) -> Problem {
        let (a, b) = (self.body(p.a), self.body(p.b));
        let m = format!(
            "“{a}” và “{b}” chồng thể tích trong khoảng {}° đến {}°: ở {}° phần chồng là {} mm³.",
            said(o.first.0),
            said(o.last.1),
            said(o.witness),
            said(o.shared_mm3)
        );
        let fix =
            "Xem tư thế ở góc chứng kiến, rồi đổi kích thước, vị trí hoặc khoảng góc của driver.";
        Problem::new("path_overlap", format!("occurrences.{b}"), m, fix).with(json!({
            "between": [a, b],
            "witness": o.witness,
            "first": o.first,
            "last": o.last,
            "sharedMm3": o.shared_mm3,
        }))
    }

    fn past(&self, j: &JointReach) -> Option<Problem> {
        let Bounds::Past { first, at, value } = &j.bounds else {
            return None;
        };
        let (id, kind) = &self.joints[j.joint];
        let value = self.in_unit(*kind, *value);
        let of = if *kind == Joins::Revolute {
            "°"
        } else {
            " mm"
        };
        let m = format!(
            "Khớp “{id}” vượt giới hạn: {}{of} ở {}°.",
            said(value),
            said(*at)
        );
        let fix = "Đổi min, max của khớp, kích thước, hoặc khoảng góc của driver.";
        let p = Problem::new("travel_exceeded", format!("motion.joints.{id}"), m, fix);
        Some(p.with(json!({ "joint": id, "value": value, "at": at, "first": first })))
    }

    fn touching(&self, p: &Pair) -> Problem {
        let (a, b) = (self.body(p.a), self.body(p.b));
        let at = p.touches.map(|t| t.0);
        let m =
            format!("“{a}” và “{b}” chạm nhau mà không có vùng tiếp xúc nào được khai cho chúng.");
        let fix = "Nếu là tiếp xúc có chủ đích thì khai trong motion.contacts, nếu không thì thêm khe hở.";
        Problem::new("path_touching", format!("occurrences.{b}"), m, fix)
            .caution()
            .with(json!({ "between": [a, b], "at": at }))
    }

    fn in_unit(&self, k: Joins, v: f64) -> f64 {
        if k == Joins::Revolute {
            v.to_degrees()
        } else {
            v
        }
    }

    /// A pair with no more than `most` of its stretches.
    fn pair(&self, p: &Pair, most: usize) -> Value {
        let declared: Vec<&str> = self
            .contacts
            .iter()
            .filter(|(_, b)| (b[0].min(b[1]), b[0].max(b[1])) == (p.a, p.b))
            .map(|c| c.0.as_str())
            .collect();
        let pieces: Vec<Value> = p
            .pieces
            .iter()
            .take(most)
            .map(|q| {
                let mut v = state_told(&q.state);
                v["from"] = json!(q.from);
                v["to"] = json!(q.to);
                v
            })
            .collect();
        let overlaps: Vec<Value> = p
            .overlaps
            .iter()
            .map(|o| {
                json!({
                    "first": o.first,
                    "last": o.last,
                    "witness": o.witness,
                    "sharedMm3": o.shared_mm3,
                    "box": o.room.map(|r| r.map(plain)),
                })
            })
            .collect();
        json!({
            "a": self.body(p.a),
            "b": self.body(p.b),
            "status": status_name(p.status),
            "gapAtLeastMm": p.at_least,
            "least": p.seen.map(|s| json!({ "mm": s.mm, "at": s.at })),
            "depthAtMostMm": p.depth,
            "declaredContacts": declared,
            "overlaps": overlaps,
            "touches": p.touches.map(|(at, all)| json!({ "at": at, "always": all })),
            "unproved": { "intervals": p.unsettled, "degrees": degrees(p.unsettled_degrees) },
            "intervals": pieces,
            "intervalsInAll": p.pieces.len(),
            "methods": p.methods.iter().map(|m| m.name()).collect::<Vec<_>>(),
            "measuredTriangles": p.measured_skin,
        })
    }

    fn joint(&self, j: &JointReach) -> Value {
        let (id, kind) = &self.joints[j.joint];
        let (bounds, more) = match &j.bounds {
            Bounds::Free => ("none", Value::Null),
            Bounds::Within => ("within", Value::Null),
            Bounds::Past { first, at, value } => (
                "past",
                json!({ "first": first, "at": at, "value": self.in_unit(*kind, *value) }),
            ),
            Bounds::Unsettled(where_) => ("inconclusive", json!({ "intervals": where_ })),
        };
        json!({
            "joint": id,
            "values": j.values.map(|v| {
                // To the ninth place and outward: still a bound, without the last digits of the sums.
                let [lo, hi] = [v.lo, v.hi].map(|x| self.in_unit(*kind, x) * 1e9);
                [(lo.floor() / 1e9) + 0.0, (hi.ceil() / 1e9) + 0.0]
            }),
            "bounds": bounds,
            "detail": more,
        })
    }

    /// What it comes to, without the pairs that are clear.
    pub fn summary(&self) -> Value {
        let r = &self.report;
        let count = |s| r.count(s);
        json!({
            "schema": RESULT,
            "scanner": r.version,
            "contentHash": self.content_hash,
            "from": r.from,
            "to": r.to,
            "driverRange": [self.whole.0, self.whole.1],
            "wholeRange": self.is_whole(),
            "coverage": self.coverage_name(),
            "proved": self.is_proved(),
            "verdict": status_name(self.verdict()),
            "counts": {
                "pairs": r.pairs.len(),
                "clear": count(Status::Clear),
                "contact": count(Status::Contact),
                "touching": count(Status::Touching),
                "inconclusive": count(Status::Inconclusive),
                "overlap": count(Status::Overlap),
            },
            "unproved": { "intervals": r.unsettled, "degrees": degrees(r.unsettled_degrees) },
        })
    }

    /// It with `limit` of its pairs from the `offset`th on, the worst first. It does not say how long
    /// it took: two scans of one content that ran into no limit of time are the same text.
    pub fn told(&self, offset: usize, limit: usize) -> Value {
        self.report_of(offset, limit, TOLD)
    }

    fn report_of(&self, offset: usize, limit: usize, most: usize) -> Value {
        let r = &self.report;
        let mut out = self.summary();
        let mut pairs: Vec<&Pair> = r.pairs.iter().collect();
        pairs.sort_by_key(|p| std::cmp::Reverse(rank(p.status)));
        let last = offset.saturating_add(limit);
        let given: Vec<Value> = pairs
            .iter()
            .skip(offset)
            .take(limit)
            .map(|p| self.pair(p, most))
            .collect();
        out["pairsGiven"] = json!({
            "offset": offset,
            "given": given.len(),
            "next": (last < pairs.len()).then_some(last),
        });
        out["pairs"] = json!(given);
        out["withoutSolid"] = r.without_solid.iter().map(|&k| self.body(k)).collect();
        out["joints"] = r.joints.iter().map(|j| self.joint(j)).collect();
        out["noPose"] = json!(r.no_pose);
        out["problems"] = json!(self.problems());
        out["work"] = json!({
            "intervals": r.effort.intervals,
            "nodeVisits": r.effort.node_visits,
            "kernelCalls": r.effort.kernel_calls,
            "ranOutOfTime": self.ran_out_of_time(),
        });
        out["notChecked"] = json!(NOT_CHECKED);
        if !self.due.is_empty() {
            let none = || {
                let layer = |n: &&str| (n.to_string(), json!(unsaid(n)));
                let layers = self.due.iter().map(layer);
                json!({ "layers": layers.collect::<serde_json::Map<_, _>>() })
            };
            out["way"] = self.way.as_ref().map_or_else(none, |w| w.told());
        }
        out
    }

    /// All of it, for a file.
    pub fn whole_report(&self) -> Value {
        self.report_of(0, usize::MAX, usize::MAX)
    }

    /// A code of all of it.
    pub fn sha256(&self) -> String {
        sha256_hex(self.whole_report().to_string().as_bytes())
    }

    /// Whether `said`, the report in a file, is what was found here. Where time ran out on either,
    /// only what each says of a pair as a whole is held against the other: neither may have settled a
    /// pair otherwise, and one that had the time leaves none open that the other settled. Where both
    /// settled all of a pair, time can only have kept its gap from being told tighter. What `said`
    /// tells of all pairs together has to follow from what it tells of each.
    pub fn agrees(&self, said: &Value) -> bool {
        let here = self.whole_report();
        if !self.ran_out_of_time() && said["work"]["ranOutOfTime"] != true {
            return finds(said, &here);
        }
        // None of these waits for time: they are found before the first pair is gone over.
        let what = ["schema", "scanner", "contentHash", "withoutSolid", "way"];
        let way = [
            "from",
            "to",
            "driverRange",
            "wholeRange",
            "noPose",
            "joints",
        ];
        let mut same = what.iter().chain(&way);
        if !same.all(|k| finds(&said[*k], &here[*k])) || !adds_up(said) {
            return false;
        }
        let (Some(theirs), Some(ours)) = (settled(said), settled(&here)) else {
            return false;
        };
        let late = |v: &Value| v["work"]["ranOutOfTime"] == true;
        theirs.len() == ours.len()
            && theirs.iter().all(|(pair, a)| {
                let Some(b) = ours.get(pair) else {
                    return false;
                };
                let standing = match (status(a), status(b)) {
                    ("inconclusive", "inconclusive") => true,
                    ("inconclusive", _) => late(said),
                    (_, "inconclusive") => late(&here),
                    (a, b) => a == b,
                };
                let whole = |v: &Value| v["unproved"]["intervals"] == 0;
                let rest = ["declaredContacts", "depthAtMostMm", "touches"];
                let rest = !(whole(a) && whole(b)) || rest.iter().all(|k| alike(&a[*k], &b[*k]));
                standing && rest && !is_too_wide(a, b) && !is_too_wide(b, a)
            })
    }
}

/// The pairs of a report by the ids of their two parts. `None` where one is told of twice.
fn settled(report: &Value) -> Option<BTreeMap<[&str; 2], &Value>> {
    let mut out = BTreeMap::new();
    for p in report["pairs"].as_array()? {
        let pair = [p["a"].as_str()?, p["b"].as_str()?];
        p["status"].as_str()?;
        if out.insert(pair, p).is_some() {
            return None;
        }
    }
    Some(out)
}

fn status(pair: &Value) -> &str {
    pair["status"].as_str().unwrap_or_default()
}

/// Whether `said` has a pair further apart at every angle than `seen` has it at one.
fn is_too_wide(said: &Value, seen: &Value) -> bool {
    let least = seen["least"]["mm"].as_f64();
    let most = least.or(seen["gapAtLeastMm"].as_f64());
    let gap = said["gapAtLeastMm"].as_f64();
    gap.zip(most)
        .is_some_and(|(gap, most)| gap > most + LENGTH_TOLERANCE)
}

/// Whether a report says of all pairs together what comes of what it says of each, where time ran
/// out on it as it says.
fn adds_up(report: &Value) -> bool {
    let empty = Vec::new();
    let pairs = report["pairs"].as_array().unwrap_or(&empty);
    let of = |status: &str| pairs.iter().filter(|p| p["status"] == status).count();
    let names = ["clear", "contact", "touching", "inconclusive", "overlap"];
    let counts = &report["counts"];
    let late = pairs
        .iter()
        .flat_map(|p| p["intervals"].as_array().into_iter().flatten())
        .any(|i| i["why"]["code"] == "budget_wall_time");
    let open = |p: &Value| p["unproved"]["intervals"] != 0;
    let settled = !pairs.iter().any(open) && report["noPose"] == json!([]);
    let settled = settled && report["withoutSolid"] == json!([]);
    let worst = names.iter().rposition(|n| of(n) > 0).unwrap_or(0);
    let worst = if settled { worst } else { worst.max(3) };
    let whole = settled && report["wholeRange"] == true;
    counts["pairs"] == pairs.len()
        && names.iter().all(|n| counts[*n] == of(n))
        && names.contains(&report["verdict"].as_str().unwrap_or_default())
        && report["verdict"] == names[worst]
        && report["coverage"] == if whole { "continuous" } else { "partial" }
        && (report["work"]["ranOutOfTime"] == true || !late)
}

/// What a program can know of scans before it asks for one.
pub fn limits() -> Value {
    let s = Settings::over(0.0, 1.0);
    json!({
        "result": RESULT,
        "scanner": kinematics::scan::VERSION,
        "leastGapMm": s.gap,
        "shortestIntervalDeg": s.shortest,
        "kernelCalls": s.kernel_calls,
        "statuses": {
            "clear": "đã chứng minh có khe hở trên cả khoảng",
            "contact": "chỉ chạm trong vùng đã khai, không sâu hơn độ sâu đã khai",
            "touching": "chạm nhau ở chỗ không khai tiếp xúc, chưa thấy chồng thể tích",
            "inconclusive": "chưa chứng minh được ở một đoạn nào đó",
            "overlap": "chồng thể tích, có góc chứng kiến",
        },
        "coverage": {
            "continuous": "mọi cặp đã được phân định bằng chứng minh trên cả khoảng của driver",
            "partial": "còn đoạn chưa phân định, hoặc chỉ quét một phần khoảng của driver",
        },
        "notChecked": NOT_CHECKED,
    })
}

/// The unit of what a joint is told in, for a table.
pub fn joint_unit(study: &Study, k: usize) -> Option<&'static str> {
    study.plan.mechanism.joints.get(k).and_then(unit)
}

/// The value of a joint in that unit.
pub fn joint_value(study: &Study, k: usize, v: f64) -> f64 {
    study.plan.mechanism.joints.get(k).map_or(v, |j| told(j, v))
}
