//! How the way a tool really goes compares with the one that was asked for: `hsa.path-proof/v1`.
//!
//! Three things are held apart on purpose. [`crate::walk`] writes down where the tool goes and never
//! hears of a target. [`judge`] reads that table, as text, and the target, and nothing of the
//! mechanism. [`bounds`] shows, from what the solver proved of whole stretches of the turn, that
//! nothing worse lies between the angles of the table. Points are compared at the same angle: none is
//! matched with the nearest of the wanted way, which would forgive a tool that is late.
//!
//! Over a stretch the tool goes from its place in the middle by its speed there and by no more than
//! a proved rest besides; the wanted way goes by its own speed and by no more than half its largest
//! second derivative times the square of the time: Taylor's formula. The difference of the two
//! straight parts is largest at an end.

use std::collections::BTreeMap;

use kinematics::enclose::{Cover, Span};
use kinematics::solve::{SOLVED_MM, Solver, VERSION};
use lightdock::spec::sha256_hex;
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use springrep::math::Vec3;

use crate::build::Canceled;
use crate::conclusion::{Conclusion, Layer, Status, unsolved};
use crate::expr::said;
use crate::model::Model;
use crate::motion::{Joint, JointOp};
use crate::moving::{Study, pose_hash};
use crate::problem::Problem;
use crate::record;
use crate::review::Examined;
use crate::rolling::{Rolling, rolling};
use crate::summary::told_apart;
use crate::target::{self, Kind, Target, law};
use crate::walk::{self, BESIDE, Course, GRID, ODD, Of, PER_DEGREE, Row, TURNS, Table, walk};

pub const SCHEMA: &str = "hsa.path-proof/v1";
/// The names of the files in a package.
pub const FILE: &str = "path-proof.json";
pub const TARGET: &str = "target.json";
pub const ERRORS: &str = "errors.csv";
const ERRORS_HEAD: &str =
    "angle.deg,segment,wanted.x.mm,wanted.y.mm,wanted.z.mm,off.x.mm,off.y.mm,off.z.mm,off.xy.mm,of";
/// The most angles one question can ask for.
pub const MAX_ASKED: usize = 361;
/// The most places of an even grid one question can ask for: a turn of 6400 steps.
pub const MAX_GRID: usize = 6400;
/// Two figures no farther apart than this are told as one, mm.
const AS_GOOD: f64 = 1e-7;
/// The longest stretch that is proved in one go, degrees, and the shortest.
const STRETCH: [f64; 2] = [0.5, 1.0 / 256.0];
/// Two angles are one within this, degrees.
const ONE_ANGLE: f64 = 1e-9;
/// Added to every bound for what the plain sums in it were rounded by, mm.
const ROUNDING: f64 = 1e-9;

/// What is held against a limit, in the order it is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    XyMax,
    XyRms,
    ZMax,
    ZDrawing,
    ZClear,
    XyLifting,
    Closing,
    Turns,
}

impl What {
    pub const ALL: [What; 8] = [
        What::XyMax,
        What::XyRms,
        What::ZMax,
        What::ZDrawing,
        What::ZClear,
        What::XyLifting,
        What::Closing,
        What::Turns,
    ];

    pub fn name(self) -> &'static str {
        match self {
            What::XyMax => "xyMax",
            What::XyRms => "xyRms",
            What::ZMax => "zMax",
            What::ZDrawing => "zDrawing",
            What::ZClear => "zClear",
            What::XyLifting => "xyLifting",
            What::Closing => "closing",
            What::Turns => "turns",
        }
    }

    pub(crate) fn limit(self, t: &Target) -> f64 {
        let near = &t.tolerance;
        match self {
            What::XyMax => near.xy_max,
            What::XyRms => near.xy_rms,
            What::ZMax => near.z_max,
            What::ZDrawing => near.z_drawing,
            What::ZClear => t.clear,
            What::XyLifting => near.xy_lifting,
            What::Closing | What::Turns => near.closing,
        }
    }

    /// Whether `mm` keeps to `limit`.
    pub(crate) fn keeps(self, mm: f64, limit: f64) -> bool {
        match self {
            What::ZClear => mm >= limit,
            _ => mm <= limit,
        }
    }

    /// Whether it is said of segments of this kind.
    pub(crate) fn is_of(self, k: Kind) -> bool {
        match self {
            What::ZDrawing => k == Kind::Draw,
            What::ZClear => k == Kind::Travel,
            What::XyLifting => matches!(k, Kind::Lift | Kind::Lower),
            _ => true,
        }
    }

    /// Whether a bound over whole stretches is worked out for it.
    pub(crate) fn is_bounded(self) -> bool {
        !matches!(self, What::XyRms | What::Closing | What::Turns)
    }

    pub(crate) fn says(self) -> &'static str {
        match self {
            What::XyMax => "sai lệch XY lớn nhất",
            What::XyRms => "sai lệch XY trung bình bình phương trên lưới đều",
            What::ZMax => "sai lệch Z lớn nhất",
            What::ZDrawing => "độ lệch khỏi mức vẽ khi đi nét",
            What::ZClear => "độ cao thấp nhất khi di chuyển trên cao",
            What::XyLifting => "sai lệch XY khi nâng hạ",
            What::Closing => "độ hở khi hết một vòng",
            What::Turns => "khác nhau giữa các vòng",
        }
    }
}

/// One place the tool was at, against where it was wanted there. Of `closing` and `turns` that is
/// where it was in the first turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub angle: f64,
    pub segment: usize,
    pub wanted: [f64; 3],
    pub reached: [f64; 3],
}

impl At {
    pub fn off(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| self.reached[k] - self.wanted[k])
    }

    fn told(&self, t: &Target, hash: &dyn Fn(f64) -> String) -> Value {
        let s = &t.segments[self.segment];
        json!({
            "angle": self.angle,
            "segment": { "index": self.segment, "id": s.id, "kind": s.kind.name() },
            "poseHash": hash(self.angle),
            "wanted": self.wanted,
            "reached": self.reached,
            "off": self.off(),
        })
    }
}

/// How one of them came out in the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub what: What,
    pub limit: f64,
    /// The worst figure, mm. None where no angle of the table has to do with it.
    pub worst: Option<f64>,
    pub at: Option<At>,
}

/// What a table comes to against a target.
#[derive(Clone, Debug, PartialEq)]
pub struct Judged {
    pub found: Vec<Found>,
    /// What the table lacks for anything to be said of the whole turn by it.
    pub missing: Vec<String>,
    pub counts: [usize; 3],
}

pub(crate) fn across(off: [f64; 3]) -> f64 {
    off[0].hypot(off[1])
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [0, 1, 2].map(|k| a[k] - b[k]);
    d[0].hypot(d[1]).hypot(d[2])
}

/// Holds `table` against `t`. Nothing but the two is looked at.
pub fn judge(t: &Target, table: &Table) -> Judged {
    let mut all: [Vec<(f64, At)>; What::ALL.len()] = Default::default();
    let mut take = |what: What, mm: f64, at: At| all[what as usize].push((mm, at));
    let (mut squares, mut even) = (0.0, 0usize);
    let near = |r: &Row| -> At {
        // An end belongs to two segments. The wanted place is one all the same.
        let w = t.at(r.angle);
        At {
            angle: r.angle,
            segment: w.segment,
            wanted: w.at,
            reached: r.at,
        }
    };
    for r in table.rows.iter().filter(|r| r.of != Of::Turn) {
        let at = near(r);
        let off = at.off();
        let xy = across(off);
        for (what, mm) in [
            (What::XyMax, xy),
            (What::ZMax, off[2].abs()),
            (What::ZDrawing, (r.at[2] - t.drawing).abs()),
            (What::ZClear, r.at[2]),
            (What::XyLifting, xy),
        ] {
            if what.is_of(t.segments[at.segment].kind) {
                take(what, mm, at);
            }
        }
        if r.of == Of::Grid {
            squares += xy * xy;
            even += 1;
        }
    }
    // One turn after another: the first is what the others are held to.
    // An end of a turn that is a little short of it by rounding is the beginning of the next.
    let steps = |a: f64| (a / ONE_ANGLE / 10.0).round() as i64;
    let key = |a: f64| steps(t.within(a) - t.phase) % steps(360.0);
    let mut first: BTreeMap<i64, Row> = BTreeMap::new();
    let mut turns = 0usize;
    for r in table.of(Of::Turn) {
        turns = turns.max(1);
        let Some(f) = first.get(&key(r.angle)) else {
            first.insert(key(r.angle), *r);
            continue;
        };
        let at = At {
            wanted: f.at,
            ..near(r)
        };
        let mm = apart(f.at, r.at);
        take(What::Turns, mm, at);
        let one = (r.angle - f.angle - 360.0).abs() <= ONE_ANGLE;
        if one && (f.angle - t.phase).abs() <= ONE_ANGLE {
            take(What::Closing, mm, at);
        }
        turns = turns.max(((r.angle - f.angle) / 360.0).round() as usize);
    }
    let missing = missing(t, table, turns);
    let ends = table.of(Of::End).count();
    let odd = table.of(Of::Odd).count();
    let found = What::ALL.map(|what| {
        let (worst, at) = match worst(what, &all[what as usize]) {
            Some((mm, at)) => (Some(mm), Some(at)),
            None if what == What::XyRms && even > 0 => (Some((squares / even as f64).sqrt()), None),
            None => (None, None),
        };
        Found {
            what,
            limit: what.limit(t),
            worst,
            at,
        }
    });
    Judged {
        found: found.to_vec(),
        missing,
        counts: [ends, odd, turns],
    }
}

/// The worst of `all`, and the first place that is as good as that bad: which of several is worst by
/// the last digit of a sum is chance.
fn worst(what: What, all: &[(f64, At)]) -> Option<(f64, At)> {
    let bad = |mm: f64| if what == What::ZClear { -mm } else { mm };
    let most = all.iter().map(|a| bad(a.0)).reduce(f64::max)?;
    let at = all.iter().find(|a| bad(a.0) >= most - AS_GOOD)?.1;
    Some((bad(most), at))
}

/// What a table has to have to stand for a whole turn, and this one has not.
fn missing(t: &Target, table: &Table, turns: usize) -> Vec<String> {
    let mut out = Vec::new();
    let same = |a: f64, b: f64| (a - b).abs() <= ONE_ANGLE;
    let grid: Vec<&Row> = table.of(Of::Grid).collect();
    let due = |k: usize| t.phase + k as f64 / f64::from(PER_DEGREE);
    let even = grid.iter().enumerate().all(|(k, r)| same(r.angle, due(k)));
    if grid.len() != GRID as usize || !even {
        out.push(format!("lưới đều {} góc của một vòng", GRID));
    }
    let ends: Vec<f64> = table.of(Of::End).map(|r| r.angle).collect();
    let has = |a: f64| ends.iter().any(|e| (e - a).abs() <= BESIDE / 10.0);
    for s in &t.segments {
        if ![s.to - BESIDE, s.to, s.to + BESIDE].into_iter().all(has) {
            out.push(format!("hai phía của biên {}°", said(s.to)));
        }
    }
    let on_grid = |a: f64| {
        let k = (a - t.phase) * f64::from(PER_DEGREE);
        (k - k.round()).abs() < 1e-6
    };
    let odd: Vec<&Row> = table.of(Of::Odd).filter(|r| !on_grid(r.angle)).collect();
    if odd.len() < 100 {
        out.push(format!("{} góc lẻ, cần ít nhất 100", odd.len()));
    }
    if turns < TURNS as usize {
        out.push(format!("{} vòng liền nhau", TURNS));
    }
    out
}

/// What was shown of whole stretches of the turn.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bounds {
    /// Per kind of figure that has one, what it is no worse than anywhere that was proved.
    pub held: Vec<(&'static str, f64)>,
    /// The same of each segment by itself.
    pub by_segment: Vec<Vec<(What, f64)>>,
    /// Where nothing was proved, degrees of the target's turn.
    pub open: Vec<(f64, f64)>,
    /// The fastest the tool goes, mm for each degree: in x and y, and in z. Of no use where something
    /// is open.
    pub fastest: Option<[f64; 2]>,
}

impl Bounds {
    /// No worse than this at any angle. None where a stretch is open.
    pub(crate) fn of(&self, w: What) -> Option<f64> {
        if !self.open.is_empty() {
            return None;
        }
        self.held.iter().find(|h| h.0 == w.name()).map(|h| h.1)
    }
}

/// A stretch of the turn as the target counts it, and by how much the shaft's own angle is off that.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    segment: usize,
    from: f64,
    to: f64,
    /// Added to an angle of the target it is the angle of the shaft within its range.
    add: f64,
}

/// The segments of `t`, each cut where the shaft's range begins anew.
fn stretches(t: &Target, (from, to): (f64, f64), endless: bool) -> Vec<Stretch> {
    let mut out = Vec::new();
    for (segment, s) in t.segments.iter().enumerate() {
        if !endless {
            let add = 0.0;
            let (from, to) = (s.from, s.to);
            out.push(Stretch {
                segment,
                from,
                to,
                add,
            });
            continue;
        }
        let mut a = s.from;
        while s.to - a > ONE_ANGLE {
            let turns = ((a + ONE_ANGLE - from) / 360.0).floor();
            let add = -360.0 * turns;
            let b = s.to.min(to - add);
            out.push(Stretch {
                segment,
                from: a,
                to: b,
                add,
            });
            a = b;
        }
    }
    out
}

/// What was proved over each stretch: on as many threads as there are, and the same on any number.
fn covers(ctx: &Ctx, solver: &Solver, all: &[Stretch]) -> Result<Vec<Cover>, Canceled> {
    let (low, high) = solver.range();
    let one = |s: &Stretch| -> Result<Cover, Canceled> {
        let (a, b) = ((s.from + s.add).max(low), (s.to + s.add).min(high));
        let go_on = |_| !ctx.is_canceled();
        solver.cover(a, b, STRETCH, go_on).ok_or(Canceled)
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let run = || {
        let mut out = Vec::new();
        loop {
            let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(s) = all.get(k) else {
                return out;
            };
            out.push((k, one(s)));
        }
    };
    let mut done: Vec<(usize, Result<Cover, Canceled>)> = std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(run)).collect();
        let mut done = run();
        for o in others {
            match o.join() {
                Ok(more) => done.extend(more),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        done
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Bounds what the table can have missed.
fn bounds(t: &Target, s: &Study, solver: &Solver, c: &Course, all: &[(Stretch, Cover)]) -> Bounds {
    let mut out = Bounds {
        fastest: Some([0.0; 2]),
        by_segment: vec![Vec::new(); t.segments.len()],
        ..Bounds::default()
    };
    let worse = |w: What, a: f64, b: f64| match w {
        What::ZClear => a.min(b),
        _ => a.max(b),
    };
    let mut hold = |segment: usize, w: What, mm: f64| {
        match out.held.iter_mut().find(|h| h.0 == w.name()) {
            Some(h) => h.1 = worse(w, h.1, mm),
            None => out.held.push((w.name(), mm)),
        }
        let own = &mut out.by_segment[segment];
        match own.iter_mut().find(|h| h.0 == w) {
            Some(h) => h.1 = worse(w, h.1, mm),
            None => own.push((w, mm)),
        }
    };
    let mut open = Vec::new();
    let mut fastest = [0.0_f64; 2];
    let mut speeds = true;
    for (stretch, cover) in all {
        open.extend(
            cover
                .left
                .iter()
                .map(|l| (l.0 - stretch.add, l.1 - stretch.add)),
        );
        for span in &cover.proved {
            let held = over(t, s, solver, c, stretch, span);
            let kind = t.segments[stretch.segment].kind;
            for (w, mm) in [
                (What::XyMax, held.xy),
                (What::ZMax, held.z),
                (What::ZDrawing, held.level),
                (What::ZClear, held.least),
                (What::XyLifting, held.xy),
            ] {
                if w.is_of(kind) {
                    hold(stretch.segment, w, mm);
                }
            }
            match held.fastest {
                Some(f) => fastest = [0, 1].map(|k| fastest[k].max(f[k])),
                None => speeds = false,
            }
        }
    }
    out.fastest = (speeds && open.is_empty()).then_some(fastest);
    out.open = open;
    out
}

/// What is true of one stretch.
struct Held {
    xy: f64,
    z: f64,
    /// How far from the drawing level, and how high at least.
    level: f64,
    least: f64,
    fastest: Option<[f64; 2]>,
}

fn over(t: &Target, s: &Study, solver: &Solver, c: &Course, on: &Stretch, span: &Span) -> Held {
    let w = &s.plan.watched[c.tool];
    let to_frame = span.place(c.frame).inverse();
    let there = span.place(w.body).point(w.point);
    let path = span.path(solver, c.frame, w.body);
    let (speed, turn) = path.speed();
    // For each degree, in the axes of the frame.
    let goes = to_frame.vector(speed + turn.cross(there)).to_array();
    let goes = goes.map(f64::to_radians);
    let rest = path.stray(there, 0.0) + ROUNDING;
    let at = to_frame.point(there).to_array();
    let seg = &t.segments[on.segment];
    let half = (span.to - span.from) / 2.0;
    let mid = span.mid.angle - on.add;
    let (wanted, rate) = seg.at(mid);
    let long = seg.to - seg.from;
    // Half the largest second derivative over the stretch: its own derivative is 60 at most.
    let u = ((mid - seg.from) / long).clamp(0.0, 1.0);
    let bend = (law(u)[2].abs() + 60.0 * half / long) * (half / long) * (half / long) / 2.0;
    let left: [f64; 3] = std::array::from_fn(|k| (seg.at[k] - seg.start[k]).abs() * bend);
    let end = |side: f64| -> [f64; 3] {
        std::array::from_fn(|k| at[k] - wanted[k] + side * half * (goes[k] - rate[k]))
    };
    let (a, b) = (end(-1.0), end(1.0));
    let speeds = solver.speeds(span, w.body, w.point).map(|v| {
        // The frame stands still, so its axes are the same all along.
        let r = to_frame.r;
        let along = |i: usize| -> f64 {
            let of = |j: usize| r[i][j].abs() * v[j].most();
            // Exact where the axes are those of the world, and never too little.
            (0..3).map(of).sum::<f64>().to_radians()
        };
        [along(0).hypot(along(1)), along(2)]
    });
    let z = goes[2].abs() * half + rest;
    Held {
        xy: across(a).max(across(b)) + across(left) + rest,
        z: a[2].abs().max(b[2].abs()) + left[2] + rest,
        level: (at[2] - t.drawing).abs() + z,
        least: at[2] - z,
        fastest: speeds,
    }
}

/// Everything that is known of a content's way, but for the scan of what runs into what.
#[derive(Clone, Debug)]
pub struct Checked {
    pub content_hash: String,
    pub target: Option<Target>,
    /// Where the tool goes, as it was written down before it was held against anything.
    pub table: Option<String>,
    pub judged: Option<Judged>,
    pub bounds: Bounds,
    pub freedom: (Layer, String),
    pub nominal: Option<(Layer, String)>,
    /// What round 10 said of [`nominal`](Self::nominal), where that is in other words.
    before: Option<String>,
    pub rolling: Rolling,
    pub problems: Vec<Problem>,
    mechanism: Value,
    assumptions: Vec<Value>,
    range: (f64, f64),
    endless: bool,
}

/// Why nothing was checked.
#[derive(Clone, Debug)]
pub enum NoCheck {
    Canceled,
    Problem(Box<Problem>),
}

impl From<Canceled> for NoCheck {
    fn from(_: Canceled) -> NoCheck {
        NoCheck::Canceled
    }
}

/// What of the way of `m` has to be known beside what a scan of its solids says.
pub fn due(m: &Model) -> Vec<&'static str> {
    let pressed = |j: &Joint| {
        matches!(
            j.op,
            JointOp::CamRoller { .. } | JointOp::PointOnPlane { .. }
        )
    };
    let motion = m.motion.as_ref();
    let pressed = motion.is_some_and(|w| w.joints.values().any(pressed));
    let nominal = m.target.is_some().then_some("nominal");
    let contact = pressed.then_some("contact");
    nominal.into_iter().chain(contact).collect()
}

/// Where the tool of `e` is at each of `angles`, and where it was wanted: of any turn where the shaft
/// goes round and round. The first that has no pose is told.
pub fn at(e: &Examined, angles: &[f64]) -> Result<Vec<(At, Value)>, Box<Problem>> {
    let (Some(s), Some(t)) = (&e.study, &e.model.target) else {
        return Ok(Vec::new());
    };
    let c = course(s, t);
    let one = |&angle: &f64| {
        let reached = walk::place(s, &c, &s.pose(angle)?);
        let w = t.at(angle);
        let at = At {
            angle,
            segment: w.segment,
            wanted: w.at,
            reached,
        };
        let mut v = at.told(t, &|a| pose_hash(&e.content_hash, s.within(a)));
        v["angleWithin"] = json!(s.within(angle));
        Ok((at, v))
    };
    angles.iter().map(one).collect()
}

/// Even angles as a drive counts them: `from + k * num / den` degrees, `k` from 0 to `count - 1`. They
/// may go past a turn and lie between any samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub from: f64,
    pub num: u32,
    pub den: u32,
    pub count: usize,
}

impl Grid {
    pub fn angle(&self, k: usize) -> f64 {
        self.from + (k as f64 * f64::from(self.num)) / f64::from(self.den)
    }
}

/// Where the tool of `e` is at each angle of `grid`, by its solids and joints. What was wanted there
/// is not looked at.
pub fn on_grid(ctx: &Ctx, e: &Examined, grid: &Grid) -> Result<Vec<[f64; 3]>, NoCheck> {
    let (Some(s), Some(t)) = (&e.study, &e.model.target) else {
        return Ok(Vec::new());
    };
    let c = course(s, t);
    let one = |k: usize| {
        if ctx.is_canceled() {
            return Err(NoCheck::Canceled);
        }
        let pose = s.pose(grid.angle(k)).map_err(NoCheck::Problem)?;
        Ok(walk::place(s, &c, &pose))
    };
    (0..grid.count).map(one).collect()
}

/// Works out the way of what `e` was found of, and holds it against its target.
pub fn check(ctx: &Ctx, e: &Examined) -> Result<Checked, NoCheck> {
    let m = &*e.model;
    let Some(s) = &e.study else {
        let text = "Mô hình này chưa khai khớp nào: không có khối motion.";
        let p = Problem::new("no_motion", "motion", text, "Thêm khối motion rồi hỏi lại.");
        return Err(NoCheck::Problem(Box::new(p)));
    };
    let solver = match &s.solver {
        Some(k) if k.freedom().with_driver == 0 => k,
        _ => return Err(NoCheck::Problem(Box::new(s.cannot()))),
    };
    let course = m.target.as_ref().map(|t| course(s, t));
    let mut problems = Vec::new();
    let (mut table, mut judged) = (None, None);
    if let (Some(t), Some(c)) = (&m.target, &course) {
        match walk(s, c) {
            Ok(rows) => {
                // From here on only what is written down counts.
                let text = rows.text();
                let read = Table::read(&text).expect("what was just written");
                judged = Some(judge(t, &read));
                table = Some(text);
            }
            Err(p) => problems.push(*p),
        }
    }
    if ctx.is_canceled() {
        return Err(NoCheck::Canceled);
    }
    // All of the turn, segment by segment; without a target all of the shaft's way.
    let range = solver.range();
    let all = match &m.target {
        Some(t) => stretches(t, range, s.plan.endless),
        None => vec![Stretch {
            segment: 0,
            from: range.0,
            to: range.1,
            add: 0.0,
        }],
    };
    let covers = covers(ctx, solver, &all)?;
    let all: Vec<(Stretch, Cover)> = all.into_iter().zip(covers).collect();
    let bounds = match (&m.target, &course) {
        (Some(t), Some(c)) => bounds(t, s, solver, c, &all),
        _ => Bounds {
            open: all.iter().flat_map(|a| a.1.left.clone()).collect(),
            ..Bounds::default()
        },
    };
    let spans: Vec<Span> = all.into_iter().flat_map(|a| a.1.proved).collect();
    let rolling = rolling(ctx, e, s, solver, &spans, bounds.open.is_empty())?;
    let freedom = freedom(s, &bounds, &problems);
    let mut before = None;
    let nominal = m.target.as_ref().map(|t| {
        let ((layer, why, then), wrong) = nominal(t, judged.as_ref(), &bounds, &problems);
        problems.extend(wrong);
        before = then;
        (layer, why)
    });
    if let (Some(t), Some(c)) = (&m.target, &course) {
        for p in &mut problems {
            blame(t, c, s, solver, p);
        }
    }
    let told = &solver.mechanism();
    let motion = m.value()["motion"].to_string();
    Ok(Checked {
        content_hash: e.content_hash.clone(),
        target: m.target.clone(),
        table,
        judged,
        bounds,
        freedom,
        nominal,
        before,
        problems: problems
            .into_iter()
            .chain(rolling.problems.clone())
            .collect(),
        rolling,
        mechanism: json!({
            "sha256": sha256_hex(format!("{}\n{motion}", crate::motion::SCHEMA).as_bytes()),
            "bodies": told.bodies.len(),
            "joints": told.joints.len(),
            "freedomsWithDriver": solver.freedom().with_driver,
        }),
        assumptions: record::assumptions(m),
        range,
        endless: s.plan.endless,
    })
}

fn course(s: &Study, t: &Target) -> Course {
    let tool = s.plan.watched.iter().position(|w| w.id == t.tool);
    let bodies = &s.plan.mechanism.bodies;
    let frame = bodies.iter().position(|b| b.id == t.frame);
    Course {
        tool: tool.expect("a target names a probe of its own model"),
        frame: frame.expect("a target names a part of its own model"),
        start: t.phase,
        ends: t.segments.iter().map(|s| s.to).collect(),
    }
}

/// Whether there is one pose at every angle of the turn.
fn freedom(s: &Study, b: &Bounds, problems: &[Problem]) -> (Layer, String) {
    let mut codes = unsolved(&s.problems);
    codes.extend(problems.iter().map(|p| p.code));
    if !s.is_solved() || !problems.is_empty() {
        if codes.is_empty() {
            codes.push("pose_unproven");
        }
        let why = s.problems.iter().filter(|p| p.is_error()).chain(problems);
        let why = why.map(|p| p.reason.as_str()).next();
        let why = why.unwrap_or("Có góc không có tư thế nào.").to_string();
        return (Layer::new(Status::Fail, codes), why);
    }
    if !b.open.is_empty() {
        let why = format!(
            "Có {} khoảng góc chưa chứng minh được là có đúng một tư thế.",
            b.open.len()
        );
        return (Layer::new(Status::Inconclusive, vec!["pose_unproven"]), why);
    }
    let why = "Cho góc trục, mọi khớp có đúng một tư thế ở mọi góc của vòng, chứng minh theo từng khoảng.";
    (Layer::new(Status::Pass, vec![]), why.into())
}

/// How `f` stands, with `most` what it is no worse than anywhere.
fn stands(f: &Found, most: Option<f64>, whole: bool) -> Status {
    let Some(worst) = f.worst else {
        return Status::Blocked;
    };
    let shown = most.is_some_and(|m| f.what.keeps(m, f.limit));
    match () {
        () if !f.what.keeps(worst, f.limit) => Status::Fail,
        () if !whole || (f.what.is_bounded() && !shown) => Status::Inconclusive,
        () => Status::Pass,
    }
}

/// How the way as a whole stands against the target, and what is wrong with it.
#[allow(clippy::type_complexity)]
fn nominal(
    t: &Target,
    judged: Option<&Judged>,
    b: &Bounds,
    before: &[Problem],
) -> ((Layer, String, Option<String>), Vec<Problem>) {
    let Some(j) = judged else {
        let mut codes: Vec<&'static str> = before.iter().map(|p| p.code).collect();
        codes.dedup();
        if codes.is_empty() {
            codes.push("target_unchecked");
        }
        let why = "Chưa có bảng đường đi nào để so với mục tiêu.";
        return (
            (Layer::new(Status::Blocked, codes), why.into(), None),
            Vec::new(),
        );
    };
    let mut wrong = Vec::new();
    let mut open: Vec<&Found> = Vec::new();
    for f in &j.found {
        let due = t.segments.iter().any(|s| f.what.is_of(s.kind));
        match stands(f, b.of(f.what), j.missing.is_empty()) {
            Status::Pass => {}
            Status::Fail => wrong.push(off_target(t, f)),
            Status::Blocked if !due => {}
            _ => open.push(f),
        }
    }
    if !wrong.is_empty() {
        let why = wrong.iter().map(|p| p.reason.as_str());
        let why = why.collect::<Vec<_>>().join(" ");
        let layer = Layer::new(Status::Fail, vec!["path_off_target"]);
        return ((layer, why, None), wrong);
    }
    if !open.is_empty() || !j.missing.is_empty() {
        let in_words = |one: fn(&Found, Option<f64>) -> String| {
            let all: Vec<String> = open.iter().map(|f| one(f, b.of(f.what))).collect();
            let mut why = format!(
                "Ở mọi góc đã thử đều trong hạn, nhưng chưa chứng minh được: {}.",
                all.join("; ")
            );
            if !j.missing.is_empty() {
                why += &format!(" Bảng thiếu: {}.", j.missing.join("; "));
            }
            why
        };
        let (why, before) = (in_words(short_of), in_words(short_of_before));
        let before = (why != before).then_some(before);
        let code = if j.missing.is_empty() {
            "target_unproven"
        } else {
            "samples_missing"
        };
        return (
            (Layer::new(Status::Inconclusive, vec![code]), why, before),
            wrong,
        );
    }
    let xy = b.of(What::XyMax).unwrap_or(f64::NAN);
    let z = b.of(What::ZMax).unwrap_or(f64::NAN);
    let why = format!(
        "Ở mọi góc của vòng đầu công tác lệch không quá {} mm theo XY và {} mm theo Z, chứng minh cả giữa các góc đã thử.",
        said(xy),
        said(z)
    );
    ((Layer::new(Status::Pass, vec![]), why, None), wrong)
}

/// What is not proved of `f`, with how much is, `most`, and what it takes.
fn short_of(f: &Found, most: Option<f64>) -> String {
    let least = f.what == What::ZClear;
    let bound = if least {
        "ít nhất"
    } else {
        "nhiều nhất"
    };
    let so_far = most.map_or("còn góc chưa có chặn nào".into(), |mm| {
        format!(
            "mới chứng minh được là {bound} {} mm",
            told_apart(mm, f.limit).0
        )
    });
    let limit = most.map_or(said(f.limit), |mm| told_apart(mm, f.limit).1);
    let text = format!("{} ({so_far}, hạn {limit} mm)", f.what.says());
    if least { text + RAISE } else { text }
}

/// What to do where the least height of travel is kept and not proved: the level is the user's.
const RAISE: &str = ". Không góc nào đã thử thấp hơn mức levels.clear. Giữ nguyên mức đó: nâng độ cao lúc di chuyển thêm quá chỗ còn thiếu rồi tổng hợp lại";
/// [`short_of`] in the words of round 10, which told both figures to six places and had people ask for
/// a lower level. Reports with these words were approved, by a code that goes over the words too.
fn short_of_before(f: &Found, most: Option<f64>) -> String {
    let least = f.what == What::ZClear;
    let bound = if least {
        "ít nhất"
    } else {
        "nhiều nhất"
    };
    let so_far = most.map_or("còn góc chưa có chặn nào".into(), |mm| {
        format!("mới chứng minh được là {bound} {} mm", said(mm))
    });
    let text = format!("{} ({so_far}, hạn {} mm)", f.what.says(), said(f.limit));
    if least { text + LOWER } else { text }
}

const LOWER: &str =
    ". Mức levels.clear phải chứng minh được ở mọi góc, nên đặt thấp hơn độ cao lúc di chuyển";

fn off_target(t: &Target, f: &Found) -> Problem {
    let mm = f.worst.unwrap_or(f64::NAN);
    let beyond = if f.what == What::ZClear {
        "thấp hơn mức"
    } else {
        "vượt giới hạn"
    };
    let mut path = "target".to_string();
    let mut details = json!({ "check": f.what.name(), "mm": mm, "limitMm": f.limit });
    let mut place = String::new();
    if let Some(at) = &f.at {
        let s = &t.segments[at.segment];
        path = format!("target.segments.{}", at.segment);
        place = format!(" ở {}° trong đoạn “{}”", said(at.angle), s.id);
        details["angle"] = json!(at.angle);
        details["segment"] = json!(at.segment);
        details["id"] = json!(s.id);
        details["from"] = json!(s.from);
        details["to"] = json!(s.to);
        details["wanted"] = json!(at.wanted);
        details["reached"] = json!(at.reached);
        details["off"] = json!(at.off());
    }
    let (is, limit) = told_apart(mm, f.limit);
    let m = format!(
        "Đường giải ra lệch mục tiêu: {} là {is} mm{place}, {beyond} {limit} mm.",
        f.what.says()
    );
    let fix = "Mở tư thế ở góc đó để xem chi tiết nào lệch, rồi tổng hợp lại từ mục tiêu hoặc sửa biên dạng và pha của cam. Không nới dung sai để qua.";
    Problem::new("path_off_target", path, m, fix).with(details)
}

/// Says of a problem at an angle how much of it each cam accounts for: how far the tool is off along
/// the way that this cam alone takes it.
fn blame(t: &Target, c: &Course, s: &Study, solver: &Solver, p: &mut Problem) {
    let (Some(angle), true) = (p.details["angle"].as_f64(), p.code == "path_off_target") else {
        return;
    };
    let Ok(pose) = s.pose(angle) else {
        return;
    };
    let w = &s.plan.watched[c.tool];
    let to_frame = pose.bodies[c.frame].inverse();
    let at = walk::place(s, c, &pose);
    let wanted = t.at(angle).at;
    let off = Vec3::new(at[0] - wanted[0], at[1] - wanted[1], at[2] - wanted[2]);
    let m = solver.mechanism();
    let mut by: Vec<(f64, Value)> = Vec::new();
    for r in &s.plan.rolled {
        let Some(goes) = solver.carried(&pose, r.joint, w.body, w.point) else {
            continue;
        };
        let goes = to_frame.vector(goes);
        let long = goes.dot(goes);
        if long < 1e-12 {
            continue;
        }
        let share = off.dot(goes) / long.sqrt();
        let j = &m.joints[r.joint];
        let cam = m.bodies[j.a].id.clone();
        by.push((share, json!({ "joint": j.id, "cam": cam, "offMm": share })));
    }
    by.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    if let Some((mm, v)) = by.first() {
        let cam = v["cam"].as_str().unwrap_or_default();
        p.reason += &format!(
            " Phần lớn do “{cam}”: riêng nó đưa đầu công tác lệch {} mm theo hướng nó đẩy.",
            said(*mm)
        );
    }
    p.details["cams"] = by.into_iter().map(|b| b.1).collect();
}

/// What goes round a proof in a package, or in an answer.
#[derive(Clone, Debug, Default)]
pub struct Round<'a> {
    pub project: &'a str,
    pub revision: Option<&'a str>,
    /// The STEP and DXF files that go with it, with their codes.
    pub files: Vec<(String, String)>,
    /// The code of the table where that lies beside it as [`walk::FILE`].
    pub samples: Option<String>,
    /// The code of [`record::FILE`] beside it.
    pub sources: Option<String>,
}

impl Checked {
    pub fn hash(&self, angle: f64) -> String {
        // As the shaft's own angle is told: within its range.
        let (from, to) = self.range;
        let within = if self.endless && !(from..=to).contains(&angle) {
            let into = (angle - from).rem_euclid(360.0);
            from + if into >= 360.0 { 0.0 } else { into }
        } else {
            angle
        };
        pose_hash(&self.content_hash, within)
    }

    /// The same of a content whose way is the same: see [`Model::moving_hash`].
    pub fn of_content(&self, content_hash: &str) -> Checked {
        Checked {
            content_hash: content_hash.into(),
            ..self.clone()
        }
    }

    /// The same in the words of each time before, for what a person said yes to then, those of
    /// round 10 last. None where the words are the same.
    pub(crate) fn as_before(&self) -> Vec<Checked> {
        let (mut all, mut then) = (Vec::new(), self.clone());
        then.before = None;
        // Until every stretch was asked for, a rest was told of as looked at in some poses.
        if let Some(why) = then.rolling.before.take() {
            then.rolling.why = why;
            all.push(then.clone());
        }
        if let (Some((_, why)), Some(before)) = (&mut then.nominal, &self.before) {
            *why = before.clone();
            all.push(then);
        }
        all
    }

    /// What of it goes into the report of a scan of the whole way: every layer a scan of the solids
    /// does not tell of, and what it rests on.
    pub fn told(&self) -> Value {
        let mut layers = serde_json::Map::new();
        let contact = (self.rolling.layer.clone(), self.rolling.why.clone());
        let pressed = !self.rolling.found.is_empty();
        let all = [
            ("nominal", self.nominal.as_ref()),
            ("contact", pressed.then_some(&contact)),
        ];
        for (name, l) in all {
            if let Some((l, why)) = l {
                let told = json!({ "status": l.status, "why": why, "codes": l.codes });
                layers.insert(name.into(), told);
            }
        }
        json!({
            "targetSha256": self.target.as_ref().map(Target::sha256),
            "layers": layers,
            "checks": self.checks(),
            "worst": self.worst_told(),
            "cams": self.cams(),
            "unproved": self.unproved(),
        })
    }

    fn unproved(&self) -> Value {
        let open = &self.bounds.open;
        let degrees: f64 = open.iter().map(|o| o.1 - o.0).sum();
        json!({ "intervals": open, "degrees": degrees + 0.0 })
    }

    /// Of each cam and each rest what was found, its poses named.
    fn cams(&self) -> Vec<Value> {
        let named = |v: &Value| {
            let mut v = v.clone();
            if let Some(a) = v["pressureAngle"]["at"].as_f64() {
                v["pressureAngle"]["at"] = json!({ "angle": a, "poseHash": self.hash(a) });
            }
            v
        };
        self.rolling.found.iter().map(named).collect()
    }

    /// Each of the figures that are held against a limit.
    fn checks(&self) -> Value {
        let Some(t) = &self.target else {
            return json!({});
        };
        let empty = What::ALL.map(|what| Found {
            what,
            limit: what.limit(t),
            worst: None,
            at: None,
        });
        let found = self.judged.as_ref().map_or(&empty[..], |j| &j.found[..]);
        let all = found
            .iter()
            .map(|f| (f.what.name().to_string(), self.found(f)));
        Value::Object(all.collect())
    }

    fn worst_told(&self) -> Value {
        let (Some(t), Some((f, at))) = (&self.target, self.worst()) else {
            return Value::Null;
        };
        json!({
            "check": f.what.name(),
            "at": at.told(t, &|a| self.hash(a)),
            "mm": f.worst,
            "limitMm": f.limit,
        })
    }

    fn found(&self, f: &Found) -> Value {
        let j = self.judged.as_ref();
        let whole = j.is_some_and(|j| j.missing.is_empty());
        let most = self.bounds.of(f.what);
        let hash = |a: f64| self.hash(a);
        let t = self
            .target
            .as_ref()
            .expect("there is one where it was held to");
        let mut out = json!({
            "status": stands(f, most, whole),
            "worstMm": f.worst,
            "limitMm": f.limit,
            "at": f.at.map(|a| a.told(t, &hash)),
        });
        if f.what.is_bounded() {
            out["atMostMm"] = json!(most.filter(|_| f.worst.is_some()));
        }
        out
    }

    /// The one to look at first: the one that uses most of what it may.
    pub fn worst(&self) -> Option<(&Found, At)> {
        let j = self.judged.as_ref()?;
        let used = |f: &Found| -> f64 {
            let (Some(mm), Some(at)) = (f.worst, f.at) else {
                return -1.0;
            };
            match f.what {
                // How much of the height that was wanted above the limit is gone.
                What::ZClear => (at.wanted[2] - mm) / (at.wanted[2] - f.limit).max(1e-9),
                _ => mm / f.limit,
            }
        };
        let with = j.found.iter().filter_map(|f| Some((f, f.at?)));
        with.max_by(|a, b| used(a.0).total_cmp(&used(b.0)))
    }

    /// The table held against the target, row by row.
    pub fn errors(&self) -> Option<String> {
        use std::fmt::Write as _;
        let (t, text) = (self.target.as_ref()?, self.table.as_ref()?);
        let read = Table::read(text).ok()?;
        let mut out = format!("{ERRORS_HEAD}\n");
        let figure = crate::journey::figure;
        for r in &read.rows {
            let w = t.at(r.angle);
            let off = [0, 1, 2].map(|k| r.at[k] - w.at[k]);
            let [a, b, c] = w.at.map(figure);
            let [x, y, z] = off.map(figure);
            let id = &t.segments[w.segment].id;
            let xy = figure(across(off));
            let (angle, of) = (r.angle + 0.0, r.of.name());
            writeln!(out, "{angle},{id},{a},{b},{c},{x},{y},{z},{xy},{of}").expect("a text grows");
        }
        Some(out)
    }

    /// Both ways for a picture of them: where the tool was wanted and where it is, row by row up the
    /// angles, to a millionth of a micrometre.
    pub fn drawn(&self) -> Option<Value> {
        let (t, text) = (self.target.as_ref()?, self.table.as_ref()?);
        let mut rows = Table::read(text).ok()?.rows;
        rows.retain(|r| matches!(r.of, Of::Grid | Of::End));
        // The two sides of an end are for the judging: here an end is one place, at its own angle.
        let beside = |r: &Row| {
            let off = |s: &target::Segment| (r.angle - s.to).abs();
            let near = |d: f64| d > 0.0 && d < 10.0 * walk::BESIDE;
            t.segments.iter().any(|s| near(off(s)))
        };
        rows.retain(|r| !beside(r));
        rows.sort_by(|a, b| a.angle.total_cmp(&b.angle));
        rows.dedup_by(|b, a| b.angle == a.angle);
        let plain = |v: f64| (v * 1e9).round() / 1e9 + 0.0;
        let row = |r: &Row| {
            let w = t.at(r.angle).at;
            let all = [r.angle, w[0], w[1], w[2], r.at[0], r.at[1], r.at[2]];
            json!(all.map(plain))
        };
        let segments = t.segments.iter().enumerate().map(|(k, s)| {
            json!({
                "index": k, "id": s.id, "title": s.title, "kind": s.kind.name(),
                "from": s.from, "to": s.to, "start": s.start, "at": s.at,
            })
        });
        let limits = What::ALL.map(|w| (w.name().to_string(), json!(w.limit(t))));
        Some(json!({
            "frame": t.frame,
            "tool": t.tool,
            "title": t.title,
            "drawing": t.drawing,
            "limits": serde_json::Map::from_iter(limits),
            "segments": segments.collect::<Vec<_>>(),
            "columns": ["angle", "wantedX", "wantedY", "wantedZ", "reachedX", "reachedY", "reachedZ"],
            "rows": rows.iter().map(row).collect::<Vec<_>>(),
        }))
    }

    /// The proof. `scan` is the whole report of a scan of this very content, null where there is none.
    pub fn proof(&self, scan: &Value, round: &Round) -> Option<Value> {
        let t = self.target.as_ref()?;
        let concluded = Conclusion::of(true, &[], scan);
        let clearance = concluded.layer("clearance").expect("it is always told");
        let nominal = self.nominal.as_ref()?;
        let layers = [
            ("freedom", &self.freedom.0, self.freedom.1.clone()),
            ("nominal", &nominal.0, nominal.1.clone()),
            ("contact", &self.rolling.layer, self.rolling.why.clone()),
            ("clearance", clearance, clear(clearance)),
        ];
        let status = {
            let all = layers.iter().map(|l| (l.0, l.1.clone())).collect();
            Conclusion(all).status()
        };
        let mut told = serde_json::Map::new();
        for (name, l, why) in layers {
            told.insert(
                name.into(),
                json!({ "status": l.status, "why": why, "codes": l.codes }),
            );
        }
        for name in ["quantization", "timing", "stepLoss"] {
            let why = "Cần drive trace của phần điều khiển. Bằng chứng cơ khí này không nói gì về tầng này.";
            told.insert(
                name.into(),
                json!({ "status": Status::Blocked, "why": why, "codes": ["no_drive_trace"] }),
            );
        }
        let [ends, odd, turns] = self.judged.as_ref().map_or([0; 3], |j| j.counts);
        let samples = round.samples.as_ref().filter(|_| self.table.is_some());
        Some(json!({
            "schema": SCHEMA,
            "physicallyMeasured": false,
            "project": round.project,
            "revision": round.revision,
            "contentHash": self.content_hash,
            "target": {
                "schema": target::SCHEMA,
                "sha256": t.sha256(),
                "frame": t.frame,
                "tool": t.tool,
                "wider": t.tolerance.loose(),
            },
            "mechanism": self.mechanism,
            "geometry": {
                "kernel": format!("springrep {}", springrep::VERSION),
                "files": round.files.iter().map(|(n, h)| json!({ "name": n, "sha256": h })).collect::<Vec<_>>(),
            },
            "solver": {
                "name": VERSION,
                "settings": {
                    "solvedMm": SOLVED_MM,
                    "longestStretchDeg": STRETCH[0],
                    "shortestStretchDeg": STRETCH[1],
                    "besideAnEndDeg": BESIDE,
                },
            },
            "samples": {
                "file": samples.map(|_| walk::FILE),
                "sha256": samples,
                "grid": {
                    "from": t.phase,
                    "to": t.phase + 360.0,
                    "step": 1.0 / f64::from(PER_DEGREE),
                    "count": self.table.as_ref().map_or(0, |_| GRID),
                },
                "ends": ends,
                "odd": odd,
                "turns": turns.max(usize::from(self.table.is_some())),
            },
            "sources": round.sources.as_ref().map(|h| json!({ "file": record::FILE, "sha256": h })),
            "status": status,
            "layers": told,
            "checks": self.checks(),
            "cams": self.cams(),
            "unproved": self.unproved(),
            "fastest": self.bounds.fastest.map(|f| json!({ "xyMmPerDeg": f[0], "zMmPerDeg": f[1] })),
            "worst": self.worst_told(),
            "assumptions": self.assumptions.iter().map(|a| {
                let of = a.get("between").cloned().unwrap_or(json!([]));
                json!({ "id": a["code"], "says": a["says"], "of": of })
            }).collect::<Vec<_>>(),
            "problems": self.problems,
            "notChecked": NOT_CHECKED,
        }))
    }
}

/// How the scan stands, in words.
fn clear(l: &Layer) -> String {
    match l.status {
        Status::Pass if l.codes.contains(&"path_touching") => {
            "Quét cả vòng: không cặp chi tiết nào chồng nhau, nhưng có chỗ chạm nhau ngoài tiếp xúc đã khai."
        }
        Status::Pass => {
            "Quét cả vòng: không cặp chi tiết nào chồng nhau, chỗ chạm đều là tiếp xúc đã khai."
        }
        Status::Fail => "Quét cả vòng thấy chi tiết chồng nhau hoặc khớp vượt giới hạn.",
        Status::Inconclusive => "Đã quét nhưng còn khoảng chưa chứng minh được.",
        Status::Blocked => "Chưa quét cả vòng cho đúng nội dung này.",
    }
    .into()
}

/// What such a proof does not say.
pub const NOT_CHECKED: [&str; 5] = [
    "Lực, mô-men, ma sát, mòn, độ bền, độ rơ và dung sai chế tạo",
    "Cái gì ép con lăn vào cam: được giả định và nêu trong assumptions",
    "Thứ tự lắp, chặn dọc trục, động cơ, mặt bàn và vật được đi nét lên",
    "Lượng tử hóa bước, sai lệch thời gian và mất bước: thuộc về drive trace",
    "Vật thật: chưa có phép đo nào, physicallyMeasured luôn là false",
];

/// How many rows a table has for a target of `segments` segments, nothing asked for besides.
pub fn rows(segments: usize) -> usize {
    let turns = (360 / 5 + ODD as usize / 4) * TURNS as usize + 1;
    GRID as usize + 3 * segments + ODD as usize + turns
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scan that found solids touching where no contact is declared is a pass with a word on that,
    /// and the sentence beside it says no other thing.
    #[test]
    fn the_sentence_on_a_scan_goes_with_its_codes() {
        let plain = clear(&Layer::new(Status::Pass, Vec::new()));
        assert!(
            plain.ends_with("chỗ chạm đều là tiếp xúc đã khai."),
            "{plain}"
        );
        let touching = clear(&Layer::new(Status::Pass, vec!["path_touching"]));
        assert!(
            touching.ends_with("có chỗ chạm nhau ngoài tiếp xúc đã khai."),
            "{touching}"
        );
    }
}
