//! Whether every roller can stay on its cam, and how much aslant it is pushed: the layer `contact`.
//! That a roller lies on its wall is what the solver goes by; this asks whether it can.
//!
//! - The solids are such that they touch where the joint says: the roller is round, of the radius
//!   that is told, and the cam is one outline as high as the roller.
//! - The wall has no hollow the roller does not fit in, and no edge it would ride on.
//! - The roller comes to its place from outside without being stopped before. Held by a proof over
//!   every stretch.
//! - The pressure angle is within its limit. Held by a proof over every stretch.
//! - What rests on a flat face touches it. Held by a proof over every stretch, see [`crate::rest`].
//!   What is held together touches too.
//!
//! The two curves, the pressure angle and what cuts under: R. L. Norton, *Cam Design and
//! Manufacturing Handbook*, 2nd ed., Industrial Press 2009, ch. 7. It is geometry: whether what
//! presses the roller on is strong enough is not known here.

use std::collections::BTreeSet;
use std::sync::Arc;

use kinematics::enclose::Span;
use kinematics::mechanism::{Joint, Kind as Joins};
use kinematics::scan::unfit;
use kinematics::solve::{Pose, Solver};
use kinematics::wall::Unfit;
use serde_json::{Value, json};
use springrep::ctx::{self, Ctx};
use springrep::distance::{Closest, Selection};
use springrep::topo::Brep;

use crate::build::Canceled;
use crate::conclusion::{Layer, Status};
use crate::expr::said;
use crate::moving::{Rolled, Study};
use crate::problem::Problem;
use crate::rest::{Rest, TOUCH};
use crate::review::Examined;

/// Two pieces of a wall that meet with a bend of more than this, radians, have an edge between them.
const EDGE: f64 = 1e-3;
/// How often a stretch is halved before nothing more is made of it.
const HALVINGS: u32 = 7;
/// In how many poses it is looked at whether what rests on a flat face touches it, before that is
/// asked of every stretch.
const RESTS: usize = 24;
/// How many pieces of stretches that are not proved as a whole are looked at for one rest.
const LOOKS: usize = 500;
/// Two ways between solids no farther apart than this are told as one, mm.
const AS_FAR: f64 = 1e-9;
/// Two pressure angles no farther apart than this are told as one, degrees.
const AS_GOOD: f64 = 1e-6;

/// How it stands with the cams of a mechanism.
#[derive(Clone, Debug)]
pub struct Rolling {
    pub layer: Layer,
    pub why: String,
    /// The same in the words of before every stretch was asked for, where those were others.
    pub(crate) before: Option<String>,
    pub problems: Vec<Problem>,
    /// Of each cam, each rest and each two parts held together what was found.
    pub found: Vec<Value>,
}

/// What came of asking something of every stretch.
enum Shown {
    All,
    /// Not so somewhere in this stretch, degrees.
    Not(f64, f64),
    /// This could not be told.
    Open(f64, f64),
}

/// Asks `one` of `span`: true where it is shown, false where it is refuted, and nothing where a
/// shorter stretch may tell more.
fn asked(
    solver: &Solver,
    span: &Span,
    deep: u32,
    one: &mut dyn FnMut(&Span) -> Option<bool>,
) -> Shown {
    match one(span) {
        Some(true) => return Shown::All,
        Some(false) => return Shown::Not(span.from, span.to),
        None if deep == 0 => return Shown::Open(span.from, span.to),
        None => {}
    }
    let mid = span.from + (span.to - span.from) / 2.0;
    for (a, b) in [(span.from, mid), (mid, span.to)] {
        let Ok(Some(half)) = solver.span(a, b) else {
            return Shown::Open(a, b);
        };
        match asked(solver, &half, deep - 1, one) {
            Shown::All => {}
            other => return other,
        }
    }
    Shown::All
}

/// The solids of the placed parts, in the order of the bodies.
pub(crate) fn solids(e: &Examined) -> Vec<Option<Arc<Brep>>> {
    let made = |part: &str| e.parts.iter().find(|q| q.id == part);
    let one = |p: &crate::resolve::Placed| made(&p.part).and_then(|q| q.body.clone());
    e.placed().iter().map(one).collect()
}

struct Look<'a> {
    study: &'a Study,
    solver: &'a Solver,
    spans: &'a [Span],
    problems: Vec<Problem>,
    /// What was not shown, by cam.
    open: Vec<String>,
}

impl Look<'_> {
    fn joint(&self, k: usize) -> &Joint {
        &self.solver.mechanism().joints[k]
    }

    fn body(&self, k: usize) -> &str {
        &self.solver.mechanism().bodies[k].id
    }

    fn problem(&mut self, code: &'static str, k: usize, reason: String, fix: &str, more: Value) {
        let j = self.joint(k);
        let mut details = json!({ "joint": j.id, "cam": self.body(j.a), "roller": self.body(j.b) });
        for (k, v) in more.as_object().into_iter().flatten() {
            details[k] = v.clone();
        }
        let p = Problem::new(code, format!("motion.joints.{}", j.id), reason, fix);
        self.problems.push(p.with(details));
    }

    /// Which pieces of the wall the roller comes to: all of them where the shaft goes all the way
    /// round, and else those it was seen on and what lies between those.
    fn visited(&self, on: &BTreeSet<usize>, count: usize) -> Vec<usize> {
        let (from, to) = self.solver.range();
        if to - from >= 360.0 - 1e-9 {
            return (0..count).collect();
        }
        // Neighbours of what was seen, since a short piece can lie between two poses.
        let near = |&k: &usize| [(k + count - 1) % count, k, (k + 1) % count];
        let all: BTreeSet<usize> = on.iter().flat_map(near).collect();
        all.into_iter().collect()
    }

    /// The shape of the wall: hollows and edges.
    fn shape(&mut self, r: &Rolled, on: &BTreeSet<usize>, out: &mut Value) {
        let Some(cam) = self.joint(r.joint).cam.clone() else {
            return;
        };
        let pieces = cam.wall.pieces();
        let there = self.visited(on, pieces.len());
        let bends = there.iter().filter_map(|&k| Some((k, pieces[k].bend()?)));
        let (mut bulge, mut hollow) = (f64::INFINITY, f64::INFINITY);
        for (_, b) in bends {
            if b > 0.0 {
                bulge = bulge.min(b);
            } else {
                hollow = hollow.min(-b);
            }
        }
        // Where a wall runs on into itself the first piece is met by the last.
        let mut edge = 0.0_f64;
        for &k in &there {
            let c = cam.wall.corner(k);
            if c.abs() > edge.abs() {
                edge = c;
            }
        }
        let told = |v: f64| v.is_finite().then_some(v);
        out["wall"] = json!({
            "pieces": pieces.len(),
            "leastConvexRadiusMm": told(bulge),
            "leastHollowRadiusMm": told(hollow),
            "largestEdgeDeg": edge.to_degrees(),
        });
        let roller = r.radius;
        let hollow_edge = -edge > EDGE;
        if hollow <= roller || hollow_edge {
            let cam = self.body(self.joint(r.joint).a).to_string();
            let m = if hollow_edge {
                format!("Biên dạng của “{cam}” có góc lõm gãy, con lăn chạm hai chỗ cùng lúc.")
            } else {
                format!(
                    "Biên dạng của “{cam}” lõm với bán kính {} mm, con lăn bán kính {} mm không vào hết.",
                    said(hollow),
                    said(roller)
                )
            };
            let fix =
                "Giảm bán kính con lăn, tăng bán kính cơ sở của cam, hoặc kéo dài đoạn dốc ở đó.";
            let more = json!({ "hollowRadiusMm": told(hollow), "rollerRadiusMm": roller, "edgeDeg": edge.to_degrees() });
            self.problem("cam_undercut", r.joint, m, fix, more);
        }
        if edge > EDGE {
            let cam = self.body(self.joint(r.joint).a).to_string();
            let m = format!(
                "Biên dạng của “{cam}” có cạnh nhọn gãy {}°: con lăn chạy trên một cạnh, thường là dấu hiệu bị cắt lẹm.",
                said(edge.to_degrees())
            );
            let fix = "Tăng bán kính cơ sở hoặc giảm bán kính con lăn để biên dạng trơn ở đó.";
            let more = json!({ "edgeDeg": edge.to_degrees() });
            self.problem("cam_edge", r.joint, m, fix, more);
        }
    }

    /// The largest pressure angle of the middles and ends of all stretches, and where. Of angles as
    /// good as equal it is the first, so that the last digits of a sum have no say in it.
    fn slant(&self, k: usize) -> Option<(f64, f64)> {
        let mut all = Vec::with_capacity(2 * self.spans.len());
        for s in self.spans {
            let end = self.solver.pose(s.to).ok()?;
            for p in [&s.mid, &end] {
                all.push((self.solver.push(p, k)?.angle, p.angle));
            }
        }
        let most = all.iter().map(|a| a.0).fold(0.0, f64::max);
        let at = all.iter().find(|a| a.0 >= most - AS_GOOD)?.1;
        Some((most, at))
    }

    fn cam(&mut self, r: &Rolled) -> Value {
        let k = r.joint;
        let j = self.joint(k);
        let (id, cam, roller) = (j.id.clone(), self.body(j.a), self.body(j.b));
        let mut out = json!({
            "joint": id, "cam": cam, "roller": roller, "rollerRadiusMm": r.radius,
        });
        let seen = |p: &Pose| self.solver.push(p, k).map(|p| p.piece);
        let on: BTreeSet<usize> = self.spans.iter().filter_map(|s| seen(&s.mid)).collect();
        self.shape(r, &on, &mut out);
        let (limit, told) = r.steepest;
        let slant = self.slant(k);
        let (mut most, mut steep, mut first) = (0.0_f64, Shown::All, Shown::All);
        for s in self.spans {
            if matches!(steep, Shown::All) {
                steep = asked(self.solver, s, HALVINGS, &mut |s| {
                    let b = self.solver.steepest(s, k).filter(|b| *b <= limit)?;
                    most = most.max(b);
                    Some(true)
                });
            }
            if matches!(first, Shown::All) {
                first = asked(self.solver, s, HALVINGS, &mut |s| {
                    self.solver.comes_first(s, k)
                });
            }
        }
        out["pressureAngle"] = json!({
            "worstDeg": slant.map(|w| w.0),
            "at": slant.map(|w| w.1),
            "limitDeg": limit,
            "limitBy": if told { "model" } else { "usual" },
            "atMostDeg": matches!(steep, Shown::All).then_some(most),
        });
        out["comesFromOutside"] = match first {
            Shown::All => json!(true),
            Shown::Not(..) => json!(false),
            Shown::Open(..) => Value::Null,
        };
        match slant {
            Some((a, at)) if a > limit => {
                let m = format!(
                    "Góc áp lực của khớp “{id}” tới {}° khi trục ở {}°, giới hạn {}°.",
                    said(a),
                    said(at),
                    said(limit)
                );
                let fix = "Tăng bán kính cơ sở của cam, kéo dài đoạn dốc, hoặc nêu maxPressureAngle khác nếu cơ cấu thật cho phép.";
                let more = json!({ "angle": at, "deg": a, "limitDeg": limit });
                self.problem("pressure_angle_exceeded", k, m, fix, more);
            }
            _ => {
                if let Shown::Open(a, b) | Shown::Not(a, b) = steep {
                    let m = format!("góc áp lực của “{id}” ở {}°–{}°", said(a), said(b));
                    self.open.push(m);
                }
            }
        }
        match first {
            Shown::All => {}
            Shown::Not(a, b) => {
                let m = format!(
                    "Con lăn của khớp “{id}” không thể tới chỗ tựa khi trục ở {}°–{}°: đi từ ngoài vào nó bị biên dạng chặn trước.",
                    said(a),
                    said(b)
                );
                let fix = "Mở rộng chỗ lõm của cam, hoặc giảm bán kính con lăn.";
                let more = json!({ "from": a, "to": b });
                self.problem("cam_out_of_reach", k, m, fix, more);
            }
            Shown::Open(a, b) => {
                let m = format!(
                    "đường con lăn của “{id}” tới cam ở {}°–{}°",
                    said(a),
                    said(b)
                );
                self.open.push(m);
            }
        }
        out
    }

    /// Whether the solids of the cams and rollers touch as their joints say.
    fn fits(&mut self, made: &[Option<Arc<Brep>>]) {
        for r in self.study.plan.rolled.clone() {
            let j = self.joint(r.joint);
            if made[j.a].is_none() || made[j.b].is_none() {
                self.open.push(format!("khối của khớp “{}”", j.id));
            }
        }
        for (k, why) in unfit(self.solver, made) {
            let id = self.joint(k).id.clone();
            let fix = "Cho con lăn một mặt trụ tròn đúng bán kính đã khai ở mặt phẳng tiếp xúc, và cam thẳng đứng suốt bề dày con lăn.";
            match why {
                Unfit::Wider(mm) => {
                    let m = format!(
                        "Khối con lăn của khớp “{id}” rộng hơn bán kính đã khai {} mm.",
                        said(mm)
                    );
                    self.problem("cam_roller_unfit", k, m, fix, json!({ "widerMm": mm }));
                }
                Unfit::NoRim => {
                    let m = format!(
                        "Khối con lăn của khớp “{id}” không có mặt trụ nào đúng bán kính đã khai ở mặt phẳng tiếp xúc."
                    );
                    self.problem("cam_roller_unfit", k, m, fix, Value::Null);
                }
                Unfit::Face(kind) => self.open.push(format!("mặt {kind} trong khớp “{id}”")),
                Unfit::Steps(h) => {
                    self.open.push(format!(
                        "bậc của cam ở cao độ {} mm trong khớp “{id}”",
                        said(h)
                    ));
                }
            }
        }
    }

    /// How far the solids of joint `k` are apart in the middle of `s`, and where: in the axes of the
    /// first. None where that cannot be told.
    fn between(
        &self,
        ctx: &Ctx,
        [x, y]: [&Brep; 2],
        k: usize,
        s: &Span,
    ) -> Result<Option<Closest>, Canceled> {
        if ctx.is_canceled() {
            return Err(Canceled);
        }
        let j = self.joint(k);
        let rel = s.place(j.b).then(&s.place(j.a).inverse());
        let mut placed = y.clone();
        placed.transform(&rel);
        let on = (Selection::body(x), Selection::body(&placed));
        match ctx::distance::closest(ctx, x, &on.0, &placed, &on.1) {
            Ok(c) => Ok(Some(c)),
            Err(springrep::Error::Canceled) => Err(Canceled),
            Err(_) => Ok(None),
        }
    }

    /// How far the solids of joint `k` are apart where they are farthest, in the poses `at`. Where
    /// they touch in all of those and one is to `rest` on the other, every stretch is asked for.
    fn apart<'s>(
        &mut self,
        ctx: &Ctx,
        made: &[Option<Arc<Brep>>],
        k: usize,
        at: impl Iterator<Item = &'s Span>,
        rest: bool,
    ) -> Result<Option<Apart>, Canceled> {
        let j = self.joint(k);
        let (id, [a, b]) = (j.id.clone(), [j.a, j.b]);
        let (Some(x), Some(y)) = (&made[a], &made[b]) else {
            self.open.push(format!("khối của khớp “{id}”"));
            return Ok(None);
        };
        let mut worst = (0.0_f64, None);
        let (mut poses, mut lost, mut met) = (0, false, Vec::new());
        for s in at {
            match self.between(ctx, [x, y], k, s)? {
                Some(c) => {
                    if worst.1.is_none() || c.distance > worst.0 {
                        worst = (c.distance, Some(s.mid.angle));
                    }
                    met.push((s, [c.on_a, c.on_b]));
                }
                None => lost = true,
            }
            poses += 1;
        }
        let mut at = worst.1.filter(|_| worst.0 > TOUCH);
        if lost {
            self.open.push(format!("chỗ tựa của khớp “{id}”"));
        } else if let (true, None, Some(first)) = (rest, at, self.spans.first()) {
            let mut rest = Rest::new(self.solver, k, [x, y], first);
            for (s, on) in met {
                rest.met(s, on);
            }
            let (apart, open) = self.every_stretch(ctx, [x, y], k, &mut rest)?;
            if let Some((mm, angle)) = apart {
                // All are known: where there is a proof they touch, and else they were looked at.
                (worst.0, at, poses) = (mm, Some(angle), self.spans.len());
            } else if let Some((from, to)) = open {
                let (from, to) = (said(from), said(to));
                self.open
                    .push(format!("chỗ tựa của khớp “{id}” ở {from}°–{to}°"));
            }
        }
        let between = json!([self.body(a), self.body(b)]);
        Ok(Some(Apart {
            id,
            between,
            poses,
            mm: worst.0,
            at,
        }))
    }

    /// Asks for a proof over every stretch that the solids of joint `k` touch. Where there is none
    /// they are looked at in the middle of it, and where they touch there its halves are asked in
    /// their turn. How far they are apart at most and where comes back, if they are, and the first
    /// stretch of which nothing is known.
    #[allow(clippy::type_complexity)]
    fn every_stretch(
        &self,
        ctx: &Ctx,
        solids: [&Brep; 2],
        k: usize,
        rest: &mut Rest,
    ) -> Result<(Option<(f64, f64)>, Option<(f64, f64)>), Canceled> {
        let (mut apart, mut open, mut left) = (Vec::new(), None, LOOKS);
        for s in self.spans {
            if ctx.is_canceled() {
                return Err(Canceled);
            }
            if rest.holds(s) {
                continue;
            }
            let (mut asked, so_far) = (vec![s.clone()], apart.len());
            for deep in 0..=HALVINGS {
                let mut more = Vec::new();
                for s in asked {
                    match self.between(ctx, solids, k, &s)? {
                        Some(c) if c.distance > TOUCH => apart.push((c.distance, s.mid.angle)),
                        Some(c) => {
                            rest.met(&s, [c.on_a, c.on_b]);
                            if !rest.holds(&s) {
                                more.push(s);
                            }
                        }
                        None => open = open.or(Some((s.from, s.to))),
                    }
                }
                let Some(first) = more.first().filter(|_| apart.len() == so_far) else {
                    break;
                };
                if deep == HALVINGS || left < more.len() {
                    open = open.or(Some((first.from, first.to)));
                    break;
                }
                left -= more.len();
                asked = Vec::new();
                for s in &more {
                    let mid = s.from + (s.to - s.from) / 2.0;
                    for (a, b) in [(s.from, mid), (mid, s.to)] {
                        match self.solver.span(a, b) {
                            Ok(Some(half)) if rest.holds(&half) => {}
                            Ok(Some(half)) => asked.push(half),
                            _ => open = open.or(Some((a, b))),
                        }
                    }
                }
            }
        }
        // Of places that are as good as equally far apart it is the first, so that the last digits
        // have no say in it.
        let most = apart.iter().map(|a| a.0).fold(0.0, f64::max);
        Ok((apart.into_iter().find(|a| a.0 >= most - AS_FAR), open))
    }

    /// Whether what rests on a flat face touches it, and what is held together does: of each what was
    /// found, and whether it is a flat face.
    fn rests(
        &mut self,
        ctx: &Ctx,
        made: &[Option<Arc<Brep>>],
    ) -> Result<Vec<(bool, Value)>, Canceled> {
        let mut out = Vec::new();
        let spans = self.spans;
        for k in 0..self.solver.mechanism().joints.len() {
            let flat = match self.joint(k).kind {
                Joins::PointOnPlane => true,
                Joins::Fixed => false,
                _ => continue,
            };
            // What is held together is in one place to another at every angle.
            let (every, of) = if flat {
                ((spans.len() / RESTS).max(1), spans.len())
            } else {
                (1, 1)
            };
            let at = spans.iter().take(of).step_by(every);
            let Some(f) = self.apart(ctx, made, k, at, flat)? else {
                continue;
            };
            let found = json!({
                "joint": f.id, "between": f.between, "poses": f.poses, "farthestApartMm": f.mm,
            });
            out.push((flat, found));
            let Some(at) = f.at else { continue };
            let (id, mm) = (&f.id, said(f.mm));
            let (code, m, fix) = if flat {
                (
                    "rest_apart",
                    format!(
                        "Ở khớp “{id}” hai chi tiết cách nhau {mm} mm khi trục ở {}°: chỗ tựa không có mặt nào chạm.",
                        said(at)
                    ),
                    "Đặt mặt phẳng của khớp đúng trên mặt thật của hai chi tiết, hoặc nới mặt đỡ cho hết hành trình.",
                )
            } else {
                (
                    "joint_apart",
                    format!(
                        "Khớp “{id}” giữ cứng hai chi tiết, nhưng khối của chúng cách nhau {mm} mm: không có mặt nào truyền chuyển động."
                    ),
                    "Cho hai khối áp vào nhau ở chỗ được giữ, chẳng hạn lỗ vừa khít trục, rồi khai vùng tiếp xúc đó.",
                )
            };
            let p = Problem::new(code, format!("motion.joints.{id}"), m, fix);
            let more = json!({ "joint": id, "between": f.between, "apartMm": f.mm, "angle": at });
            self.problems.push(p.with(more));
        }
        Ok(out)
    }
}

/// How far two solids that ought to touch are apart.
struct Apart {
    id: String,
    between: Value,
    poses: usize,
    mm: f64,
    /// Where they are the farthest, where they do not touch.
    at: Option<f64>,
}

/// Looks at the cams of `s` over `spans`, which are all of the way that matters where it is `whole`.
pub fn rolling(
    ctx: &Ctx,
    e: &Examined,
    s: &Study,
    solver: &Solver,
    spans: &[Span],
    whole: bool,
) -> Result<Rolling, Canceled> {
    let look = || Look {
        study: s,
        solver,
        spans,
        problems: Vec::new(),
        open: Vec::new(),
    };
    let touching = solver
        .mechanism()
        .joints
        .iter()
        .any(|j| j.kind.is_pressed() || j.kind == Joins::Fixed);
    if !touching {
        return Ok(Rolling {
            layer: Layer::new(Status::Pass, vec![]),
            why: "Cơ cấu không có cam, chỗ tựa hay khớp gắn cứng nào cần tiếp xúc.".into(),
            before: None,
            problems: Vec::new(),
            found: Vec::new(),
        });
    }
    let new = look;
    let mut look = new();
    if !whole {
        look.open
            .push("những khoảng góc chưa chứng minh được tư thế".into());
    }
    let made = solids(e);
    look.fits(&made);
    // Each cam by itself, all at the same time, and told in their order.
    let one = |r| {
        let mut own = new();
        let found = own.cam(r);
        (found, own.problems, own.open)
    };
    let each: Vec<_> = std::thread::scope(|scope| {
        let one = &one;
        let all: Vec<_> = s
            .plan
            .rolled
            .iter()
            .map(|r| scope.spawn(move || one(r)))
            .collect();
        let join = |h: std::thread::ScopedJoinHandle<_>| match h.join() {
            Ok(found) => found,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        all.into_iter().map(join).collect()
    });
    if ctx.is_canceled() {
        return Err(Canceled);
    }
    let mut cams = Vec::new();
    for (found, problems, open) in each {
        cams.push(found);
        look.problems.extend(problems);
        look.open.extend(open);
    }
    let rests = look.rests(ctx, &made)?;
    let mut before = None;
    let (layer, why) = if !look.problems.is_empty() {
        let mut codes: Vec<&'static str> = Vec::new();
        for p in &look.problems {
            if !codes.contains(&p.code) {
                codes.push(p.code);
            }
        }
        let why = look.problems.iter().map(|p| p.reason.as_str());
        let why = why.collect::<Vec<_>>().join(" ");
        (Layer::new(Status::Fail, codes), why)
    } else if !look.open.is_empty() {
        let why = format!("Chưa chứng minh được: {}.", look.open.join("; "));
        let codes = vec!["contact_unproven"];
        (Layer::new(Status::Inconclusive, codes), why)
    } else {
        let mut why = Vec::new();
        if !cams.is_empty() {
            why.push(format!(
                "{} cam: con lăn tựa đúng biên dạng, không cắt lẹm, không cạnh gãy, tới được từ ngoài và góc áp lực trong giới hạn ở mọi góc.",
                cams.len()
            ));
        }
        let mut then = why.clone();
        for (_, r) in rests.iter().filter(|r| r.0) {
            let id = r["joint"].as_str().unwrap_or_default();
            why.push(format!("Chỗ tựa phẳng “{id}” chạm ở mọi góc."));
            then.push(format!(
                "Chỗ tựa phẳng “{id}” được thử ở {} tư thế.",
                r["poses"]
            ));
        }
        let held = rests.iter().filter(|r| !r.0).count();
        if held > 0 {
            let told = format!("Ở {held} khớp gắn cứng hai khối áp vào nhau.");
            why.push(told.clone());
            then.push(told);
        }
        let why = why.join(" ");
        before = Some(then.join(" ")).filter(|then| *then != why);
        (Layer::new(Status::Pass, vec![]), why)
    };
    cams.extend(rests.into_iter().map(|r| r.1));
    Ok(Rolling {
        layer,
        why,
        before,
        problems: look.problems,
        found: cams,
    })
}
