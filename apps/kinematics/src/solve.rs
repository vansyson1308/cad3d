//! Where a mechanism stands for an angle of its driver, and whether that angle settles it.
//!
//! The closing equations are solved by Newton's method from the pose the bodies are placed in,
//! going on in steps of a few degrees so as to stay on the branch they are placed in (see
//! E. L. Allgower and K. Georg, *Introduction to Numerical Continuation Methods*, SIAM 2003). The
//! steps are the same whichever angle is asked for, and in whatever order: each answer is a
//! function of the mechanism and the angle, and of nothing that was asked before.
//!
//! What is left free is never held at some value in silence. A mechanism that the driver does not
//! settle has no pose here, only the joints that are still free.

use std::collections::BTreeMap;

use springrep::math::{Transform, Vec3};

use crate::linear::{Matrix, Svd};
use crate::mechanism::{
    Closure, Equation, Fault, Kind, Mechanism, Residual, Stance, System, residual,
};

/// Named with every answer: another version may differ in the last digits.
pub const VERSION: &str = "kinematics/1";
/// Between two angles solved in advance, degrees.
pub const STEP: f64 = 5.0;
/// The farthest the driver may go in all, degrees.
pub const MAX_RANGE: f64 = 3600.0;
/// The closing equations hold when none is off by more, mm.
pub const SOLVED_MM: f64 = 1e-9;
/// Equations whose singular values are at most this say nothing new, wherever the mechanism stands.
const INDEPENDENT: f64 = 1e-9;
/// Where one is at most this, though elsewhere it is not, the mechanism is singular there: it may go
/// on in more than one way, or not at all.
pub const SINGULAR: f64 = 1e-6;
/// How often a step may be halved, and how many corrections one takes at most.
const HALVINGS: u32 = 14;
const CORRECTIONS: usize = 25;
/// How far beyond its bound an angle, radians, or a travel, mm, still counts as at it.
pub const AT_BOUND: f64 = 1e-9;

/// Unknowns that hang together, the driver's left out, and the equations between them.
#[derive(Clone, Debug)]
pub(crate) struct Block {
    pub unknowns: Vec<usize>,
    /// Which equation of which closing joint.
    pub rows: Vec<(usize, usize)>,
    /// How many of the equations are independent wherever the mechanism does not stand singular.
    pub rank: usize,
}

/// Why there is no pose at an angle.
#[derive(Clone, Debug, PartialEq)]
pub enum NoPose {
    /// It is not between the driver's ends.
    OutOfRange,
    /// The angle leaves these joints free.
    Undetermined { free: Vec<usize> },
    /// No pose holds all joints. `reached` is the last angle on the way that has one, and `off` the
    /// joints that do not hold when the rest do as well as they can.
    NoSolution {
        reached: Option<f64>,
        off: Vec<(usize, Residual)>,
        /// Whether there are more equations than it takes: joints that contradict each other,
        /// rather than one that does not reach.
        contradictory: bool,
    },
    /// On the way there it comes to a place where it may go on in more than one way.
    Singular { near: f64 },
}

/// How a joint stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    /// Its angle, radians, or travel, mm; nothing for a fixed one.
    pub value: f64,
    pub off: Residual,
    /// By how much it is past a bound: below zero under the least, above zero over the most.
    pub past: f64,
}

/// Where everything stands for one angle.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    /// The driver's angle, degrees.
    pub angle: f64,
    pub bodies: Vec<Transform>,
    pub joints: Vec<Standing>,
    /// The least singular value of the equations: how far from singular it stands.
    pub least_singular: f64,
    pub(crate) unknowns: Vec<f64>,
}

impl Pose {
    pub fn worst(&self) -> Residual {
        let all = self.joints.iter().map(|j| j.off);
        all.fold(Residual::default(), Residual::worse)
    }

    pub fn within_bounds(&self) -> bool {
        self.joints.iter().all(|j| j.past == 0.0)
    }

    /// How far any body's turn is from square and from a determinant of 1.
    pub fn squareness(&self) -> f64 {
        let one = |t: &Transform| {
            let column = |j: usize| Vec3::new(t.r[0][j], t.r[1][j], t.r[2][j]);
            let (x, y, z) = (column(0), column(1), column(2));
            let far = [
                x.dot(x) - 1.0,
                y.dot(y) - 1.0,
                z.dot(z) - 1.0,
                x.dot(y),
                y.dot(z),
                z.dot(x),
                x.cross(y).dot(z) - 1.0,
            ];
            far.iter().fold(0.0, |m: f64, v| m.max(v.abs()))
        };
        self.bodies.iter().map(one).fold(0.0, f64::max)
    }
}

/// How freely a mechanism moves.
#[derive(Clone, Debug, PartialEq)]
pub struct Freedom {
    /// Independent ways to go, before the driver is given.
    pub without_driver: usize,
    /// The same once it is. Nothing where the driver settles everything.
    pub with_driver: usize,
    /// Joints that may still go, with the driver given.
    pub free: Vec<usize>,
    pub unknowns: usize,
    pub equations: usize,
    /// Equations that say nothing the others do not.
    pub redundant: usize,
    /// The joints those are among.
    pub redundant_in: Vec<usize>,
}

/// How far the mechanism goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    /// The part of the driver's range that has poses, degrees.
    pub whole: Option<(f64, f64)>,
    /// Where it ends before the range does, going down and going up, and why.
    pub below: Option<(f64, NoPose)>,
    pub above: Option<(f64, NoPose)>,
}

#[derive(Clone, Debug)]
struct Node {
    angle: f64,
    unknowns: Vec<f64>,
    /// The angles of the closing joints, going on from the last node without a jump.
    closing: Vec<f64>,
}

/// Where the way ends that is gone from the placed pose.
#[derive(Clone, Debug)]
struct End {
    why: NoPose,
    /// The first angle there is no pose for, as far as it was looked for.
    at: f64,
}

/// A mechanism made ready to be asked for its poses.
#[derive(Clone, Debug)]
pub struct Solver {
    mechanism: Mechanism,
    pub(crate) system: System,
    pub(crate) blocks: Vec<Block>,
    freedom: Freedom,
    faults: Vec<Fault>,
    from: f64,
    to: f64,
    /// Upward from the placed pose, and downward, the first of both being that pose itself.
    up: Vec<Node>,
    down: Vec<Node>,
    up_end: Option<End>,
    down_end: Option<End>,
}

/// Why a step did not come to a pose.
enum Lost {
    Unsolved(Vec<f64>),
    Jumped,
}

fn most(all: &[f64]) -> f64 {
    all.iter().fold(0.0, |m: f64, v| m.max(v.abs()))
}

impl Solver {
    /// Makes `mechanism` ready for angles of its driver from `from` to `to`, degrees.
    pub fn new(mechanism: Mechanism, from: f64, to: f64) -> Result<Solver, Vec<Fault>> {
        let (mut system, faults) = mechanism.system()?;
        let blocks = blocks(&system);
        // An angle and one a whole turn from it are one placing: the one nearest the range is meant.
        let placed = system.start[system.driven].to_degrees();
        let middle = from + (to - from) / 2.0;
        let turns = ((middle - placed) / 360.0).round();
        if placed < from.min(to) || placed > from.max(to) {
            system.start[system.driven] = (placed + 360.0 * turns).to_radians();
        }
        let mut s = Solver {
            freedom: Freedom {
                without_driver: 0,
                with_driver: 0,
                free: Vec::new(),
                unknowns: system.unknowns(),
                equations: system.closures.iter().map(|c| c.equations.len()).sum(),
                redundant: 0,
                redundant_in: Vec::new(),
            },
            mechanism,
            system,
            blocks,
            faults,
            from: from.min(to),
            to: from.max(to),
            up: Vec::new(),
            down: Vec::new(),
            up_end: None,
            down_end: None,
        };
        s.weigh();
        if s.freedom.with_driver == 0 {
            s.lay();
        }
        Ok(s)
    }

    pub fn mechanism(&self) -> &Mechanism {
        &self.mechanism
    }

    pub fn freedom(&self) -> &Freedom {
        &self.freedom
    }

    /// What is odd about how the bodies are placed.
    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }

    /// The driver's ends, degrees.
    pub fn range(&self) -> (f64, f64) {
        (self.from, self.to)
    }

    /// The driver's angle in the pose the bodies are placed in, degrees.
    pub fn placed_angle(&self) -> f64 {
        self.system.start[self.system.driven].to_degrees()
    }

    fn rows(&self, b: &Block) -> impl Iterator<Item = (&Closure, &Equation)> {
        b.rows.iter().map(|&(c, e)| {
            let c = &self.system.closures[c];
            (c, &c.equations[e])
        })
    }

    /// The equations of `b` and how they go with its unknowns, and with the driver's.
    fn equations(&self, at: &Stance<f64>, b: &Block) -> (Vec<f64>, Matrix, Vec<f64>) {
        let mut off = Vec::with_capacity(b.rows.len());
        let mut m = Matrix::new(b.rows.len(), b.unknowns.len());
        let mut by_driver = vec![0.0; b.rows.len()];
        for (i, (c, e)) in self.rows(b).enumerate() {
            off.push(self.system.off(at, c.a, c.b, e));
            for (k, d) in self.system.slope(at, c.a, c.b, e) {
                match b.unknowns.iter().position(|&u| u == k) {
                    Some(j) => m[(i, j)] = d,
                    None => by_driver[i] = d,
                }
            }
        }
        (off, m, by_driver)
    }

    /// How many ways there are to go, looked at in several poses, since one may be singular.
    fn weigh(&mut self) {
        let s = &self.system;
        let poses = self.tries();
        let mut rank_in_all = 0;
        let mut ranks = vec![0; self.blocks.len()];
        let mut bare: Vec<Option<Svd>> = self.blocks.iter().map(|_| None).collect();
        let everything = Block {
            unknowns: (0..s.unknowns()).collect(),
            rows: rows_of(s),
            rank: 0,
        };
        for q in &poses {
            let at = s.stance(&self.mechanism.bodies, q);
            let (_, all, _) = self.equations(&at, &everything);
            rank_in_all = rank_in_all.max(all.svd().rank(INDEPENDENT));
            for (k, b) in self.blocks.iter().enumerate() {
                let d = self.equations(&at, b).1.svd();
                let rank = d.rank(INDEPENDENT);
                if rank > ranks[k] || bare[k].is_none() {
                    ranks[k] = rank;
                    bare[k] = Some(d);
                }
            }
        }
        let mut free = Vec::new();
        let mut redundant_in = Vec::new();
        let mut settled = 0;
        for ((b, d), rank) in self.blocks.iter().zip(&bare).zip(&ranks) {
            settled += rank;
            let d = d.as_ref().expect("every block was looked at");
            for way in &d.v[*rank..] {
                let going = b.unknowns.iter().zip(way).filter(|(_, v)| v.abs() > 1e-6);
                free.extend(going.map(|(&k, _)| s.owner[k]));
            }
            if b.rows.len() > *rank {
                redundant_in.extend(b.rows.iter().map(|r| s.closures[r.0].joint));
            }
        }
        for list in [&mut free, &mut redundant_in] {
            list.sort_unstable();
            list.dedup();
        }
        let n = s.unknowns();
        self.freedom = Freedom {
            without_driver: n - rank_in_all,
            with_driver: n - 1 - settled,
            free,
            unknowns: n,
            equations: everything.rows.len(),
            redundant: everything.rows.len() - settled,
            redundant_in,
        };
        for (b, rank) in self.blocks.iter_mut().zip(ranks) {
            b.rank = rank;
        }
    }

    /// Poses to look at the equations in: the placed one, and ones near it that the joints allow as
    /// far as one correction after another gets them there.
    fn tries(&self) -> Vec<Vec<f64>> {
        let s = &self.system;
        let mut out = vec![s.start.clone()];
        for by in [0.11, -0.17, 0.41, -0.53] {
            let mut q = s.start.clone();
            q[s.driven] += by;
            self.correct(&mut q);
            out.push(q);
        }
        out
    }

    /// Newton's method on all blocks, the driver's angle held. Gives how far the equations are off.
    fn correct(&self, q: &mut [f64]) -> f64 {
        let s = &self.system;
        let mut last = f64::INFINITY;
        let mut best: Option<Vec<f64>> = None;
        for _ in 0..CORRECTIONS {
            let at = s.stance(&self.mechanism.bodies, q);
            let mut off: f64 = 0.0;
            let mut steps = Vec::new();
            for b in &self.blocks {
                let (f, m, _) = self.equations(&at, b);
                off = off.max(most(&f));
                let d = m.svd().answer(&f, INDEPENDENT);
                steps.push(d);
            }
            // Below this it is rounding, which goes up and down for ever.
            if off >= last && last <= SOLVED_MM {
                q.copy_from_slice(best.as_ref().expect("there was one before"));
                return last;
            }
            if off == 0.0 {
                return off;
            }
            if off < last {
                (last, best) = (off, Some(q.to_vec()));
            }
            for (b, d) in self.blocks.iter().zip(steps) {
                for (&k, d) in b.unknowns.iter().zip(d) {
                    q[k] -= d * s.worth(k);
                }
            }
            if q.iter().any(|v| !v.is_finite()) {
                break;
            }
        }
        if let Some(b) = best {
            q.copy_from_slice(&b);
        }
        last
    }

    /// Whether the mechanism passes a singular pose between the poses `q` and `next`, or `next` is on
    /// another branch: then the equations of some part of it lie the other way round. It is looked at
    /// for each part that can go singular by itself. Of two that do so at one angle, as two like
    /// loops one behind the other, all equations together would not tell.
    fn turned_over(&self, q: &[f64], next: &[f64]) -> bool {
        let [here, there] = [q, next].map(|q| self.system.stance(&self.mechanism.bodies, q));
        let over = |b: &Block| {
            let (m, n) = (self.equations(&here, b).1, self.equations(&there, b).1);
            // The equations that count where the step starts, the same ones where it ends.
            let few = self.few(b, &m);
            let (m, n) = (m.only(&few), n.only(&few));
            let side = |m: &Matrix| m.inverse().map_or(0.0, |(_, sign)| sign);
            let parts = m.parts(&n);
            let mut all = parts.iter().map(|(rows, cols)| {
                let of = |m: &Matrix| side(&m.only(rows).across(cols));
                (of(&m), of(&n))
            });
            all.any(|(a, b)| a != b || a == 0.0)
        };
        self.blocks.iter().any(over)
    }

    /// Which of the equations of `b`, whose slopes are `m`, settle it.
    fn few(&self, b: &Block, m: &Matrix) -> Vec<usize> {
        if b.rows.len() == b.unknowns.len() {
            return (0..b.rows.len()).collect();
        }
        m.independent(b.rank)
    }

    /// The equations of `b` that settle it in the pose `q` and about it. Where there are more than it
    /// takes, others may be the ones that do so elsewhere.
    pub(crate) fn kept(&self, b: &Block, q: &[f64]) -> Vec<usize> {
        let at = self.system.stance(&self.mechanism.bodies, q);
        self.few(b, &self.equations(&at, b).1)
    }

    /// One step from the pose `q` to the driver's angle `to`, radians.
    fn step(&self, q: &[f64], to: f64) -> Result<Vec<f64>, Lost> {
        let s = &self.system;
        let by = to - q[s.driven];
        let at = s.stance(&self.mechanism.bodies, q);
        let mut next = q.to_vec();
        next[s.driven] = to;
        let mut far: f64 = 0.0;
        for b in &self.blocks {
            let (_, m, d) = self.equations(&at, b);
            // `d` is for as much of the angle as is worth 1 mm.
            let push: Vec<f64> = d.iter().map(|d| d * by * s.size).collect();
            for (&k, d) in b.unknowns.iter().zip(m.svd().answer(&push, SINGULAR)) {
                next[k] -= d * s.worth(k);
                far = far.max(d.abs());
            }
        }
        let guess = next.clone();
        if self.correct(&mut next) > SOLVED_MM {
            return Err(Lost::Unsolved(next));
        }
        let moved = |k: usize| ((next[k] - guess[k]) / s.worth(k)).abs();
        let corrected = (0..next.len()).map(moved).fold(0.0, f64::max);
        // A correction as large as the step itself is no small step on the same branch.
        if corrected > 0.25 * far.max(by.abs() * s.size) + 1e-6 || self.turned_over(q, &next) {
            return Err(Lost::Jumped);
        }
        Ok(next)
    }

    /// From the pose `q` to the driver's angle `to`, in as many steps as it takes. Where there is no
    /// way on: the last pose, the angle just past it, and how it was lost.
    fn go(&self, q: &[f64], to: f64) -> Result<Vec<f64>, (Vec<f64>, f64, Lost)> {
        let d = self.system.driven;
        let whole = to - q[d];
        let least = whole.abs() / f64::from(1 << HALVINGS);
        let mut here = q.to_vec();
        let mut by = whole;
        while here[d] != to {
            let left = to - here[d];
            // Written so that the last step ends on the very number asked for.
            let next = if by.abs() >= left.abs() {
                to
            } else {
                here[d] + by
            };
            match self.step(&here, next) {
                Ok(q) => here = q,
                Err(lost) if by.abs() / 2.0 < least => return Err((here, next, lost)),
                Err(_) => by /= 2.0,
            }
        }
        Ok(here)
    }

    /// Solves the angles that all others are solved from, up and down from the placed pose.
    fn lay(&mut self) {
        let s = &self.system;
        let start = s.start[s.driven];
        let mut first = s.start.clone();
        let off = self.correct(&mut first);
        let angle = start.to_degrees();
        if off > SOLVED_MM {
            let why = self.unsolved(&first, None);
            let end = Some(End { why, at: angle });
            (self.up_end, self.down_end) = (end.clone(), end);
            return;
        }
        let node = Node {
            angle,
            closing: self.closing(&first, None),
            unknowns: first,
        };
        (self.up, self.down) = (vec![node.clone()], vec![node]);
        for (way, last) in [(1.0, self.to), (-1.0, self.from)] {
            let mut end = None;
            let mut nodes = std::mem::take(if way > 0.0 {
                &mut self.up
            } else {
                &mut self.down
            });
            for k in 1.. {
                let before = nodes.last().expect("it starts with one");
                if (last - before.angle) * way <= 0.0 {
                    break;
                }
                let at = angle + way * STEP * f64::from(k);
                // Only as far as it is asked for: past the end there need be no pose.
                let at = if (last - at) * way < 0.0 { last } else { at };
                match self.go(&before.unknowns, at.to_radians()) {
                    Ok(q) => {
                        let closing = self.closing(&q, Some(before));
                        nodes.push(Node {
                            angle: at,
                            unknowns: q,
                            closing,
                        });
                    }
                    Err(lost) => {
                        end = Some(self.ended(lost));
                        break;
                    }
                }
            }
            if way > 0.0 {
                (self.up, self.up_end) = (nodes, end);
            } else {
                (self.down, self.down_end) = (nodes, end);
            }
        }
    }

    fn ended(&self, (here, next, lost): (Vec<f64>, f64, Lost)) -> End {
        let reached = here[self.system.driven].to_degrees();
        let at = next.to_degrees();
        let why = match lost {
            Lost::Unsolved(q) => self.unsolved(&q, Some(reached)),
            Lost::Jumped => NoPose::Singular { near: reached },
        };
        End { why, at }
    }

    fn unsolved(&self, q: &[f64], reached: Option<f64>) -> NoPose {
        let pose = self.told(q, q[self.system.driven].to_degrees(), None);
        let mut off: Vec<(usize, Residual)> = pose
            .joints
            .iter()
            .enumerate()
            .filter(|(_, j)| j.off.mm > SOLVED_MM || j.off.rad > SOLVED_MM)
            .map(|(k, j)| (k, j.off))
            .collect();
        off.sort_by(|x, y| y.1.mm.total_cmp(&x.1.mm).then(x.0.cmp(&y.0)));
        NoPose::NoSolution {
            reached,
            off,
            contradictory: self.freedom.redundant > 0,
        }
    }

    /// The angles of the closing joints in the pose `q`, each without a jump from `near`.
    fn closing(&self, q: &[f64], near: Option<&Node>) -> Vec<f64> {
        let at = self.system.stance(&self.mechanism.bodies, q);
        let one = |(i, c): (usize, &Closure)| {
            let j = &self.mechanism.joints[c.joint];
            let (_, v) = self.standing(&at, c.joint);
            match near {
                Some(n) if j.kind == Kind::Revolute => nearest_turn(v, n.closing[i]),
                _ => j.meant(v),
            }
        };
        self.system.closures.iter().enumerate().map(one).collect()
    }

    fn standing(&self, at: &Stance<f64>, joint: usize) -> (Residual, f64) {
        let j = &self.mechanism.joints[joint];
        let placed = [j.a, j.b].map(|b| &self.mechanism.bodies[b].placed);
        residual(j, &at.bodies[j.a].plain(), &at.bodies[j.b].plain(), placed)
    }

    /// The pose of the unknowns `q`.
    fn told(&self, q: &[f64], angle: f64, near: Option<&Node>) -> Pose {
        let s = &self.system;
        let at = s.stance(&self.mechanism.bodies, q);
        let closing = self.closing(q, near);
        let joints = self
            .mechanism
            .joints
            .iter()
            .enumerate()
            .map(|(k, j)| {
                let (off, value) = self.standing(&at, k);
                let value = match (s.unknown[k], s.closures.iter().position(|c| c.joint == k)) {
                    (Some(u), _) => q[u],
                    (None, Some(c)) => closing[c],
                    (None, None) => value,
                };
                let under = j.min.map_or(0.0, |m| (value - m).min(0.0));
                let over = j.max.map_or(0.0, |m| (value - m).max(0.0));
                let past = if over > 0.0 { over } else { under };
                let past = if past.abs() <= AT_BOUND { 0.0 } else { past };
                Standing { value, off, past }
            })
            .collect();
        let least = |b: &Block| {
            let d = self.equations(&at, b).1.svd();
            b.rank.checked_sub(1).map_or(f64::INFINITY, |k| d.s[k])
        };
        Pose {
            angle,
            bodies: at.bodies.iter().map(|b| b.plain()).collect(),
            joints,
            least_singular: self.blocks.iter().map(least).fold(f64::INFINITY, f64::min),
            unknowns: q.to_vec(),
        }
    }

    /// Where everything stands when the driver is at `angle`, degrees. The same angle always has
    /// the same answer, whatever was asked before.
    pub fn pose(&self, angle: f64) -> Result<Pose, NoPose> {
        if !(self.from..=self.to).contains(&angle) {
            return Err(NoPose::OutOfRange);
        }
        if self.freedom.with_driver > 0 {
            let free = self.freedom.free.clone();
            return Err(NoPose::Undetermined { free });
        }
        let up = angle >= self.placed_angle();
        let (nodes, end) = if up {
            (&self.up, &self.up_end)
        } else {
            (&self.down, &self.down_end)
        };
        // Past where the way ends there is nothing to look for again.
        if let Some(end) = end
            .as_ref()
            .filter(|e| if up { angle >= e.at } else { angle <= e.at })
        {
            return Err(end.why.clone());
        }
        // The last node on the way that is not past it.
        let past = |n: &Node| if up { n.angle > angle } else { n.angle < angle };
        let k = nodes.iter().position(past).unwrap_or(nodes.len());
        let Some(near) = k.checked_sub(1).map(|k| &nodes[k]) else {
            let end = end.as_ref().expect("there is a node, or a reason for none");
            return Err(end.why.clone());
        };
        let to = angle.to_radians();
        let q = if near.angle == angle {
            near.unknowns.clone()
        } else {
            self.go(&near.unknowns, to)
                .map_err(|lost| self.ended(lost).why)?
        };
        let pose = self.told(&q, angle, Some(near));
        if pose.least_singular <= SINGULAR {
            return Err(NoPose::Singular { near: angle });
        }
        Ok(pose)
    }

    /// The part of the driver's range that has a pose throughout, as far as the steps on the way
    /// tell, and why it ends below and above where it does.
    pub fn reach(&self) -> Reach {
        let told = |e: &Option<End>| e.as_ref().map(|e| (e.at, e.why.clone()));
        let last = |nodes: &[Node], end: &Option<End>| match end.as_ref().map(|e| &e.why) {
            Some(NoPose::NoSolution {
                reached: Some(r), ..
            }) => Some(*r),
            Some(NoPose::Singular { near }) => Some(*near),
            _ => nodes.last().map(|n| n.angle),
        };
        let whole = last(&self.down, &self.down_end).zip(last(&self.up, &self.up_end));
        let whole = whole.map(|(a, b)| (a.max(self.from), b.min(self.to)));
        Reach {
            whole: whole.filter(|(a, b)| a <= b),
            below: told(&self.down_end),
            above: told(&self.up_end),
        }
    }

    /// The least and the most of `f` over the range, each with its angle. Looked for between the
    /// angles solved in advance and narrowed down from there, so it is as good as those are close.
    pub fn extremes(&self, f: impl Fn(&Pose) -> f64) -> Result<[(f64, f64); 2], NoPose> {
        self.extremes_in(self.from, self.to, f)
    }

    /// The same between the angles `from` and `to`.
    pub fn extremes_in(
        &self,
        from: f64,
        to: f64,
        f: impl Fn(&Pose) -> f64,
    ) -> Result<[(f64, f64); 2], NoPose> {
        let mut at = vec![from, to];
        let mut k = (from / STEP).ceil();
        while k * STEP < to {
            at.push(k * STEP);
            k += 1.0;
        }
        at.sort_by(f64::total_cmp);
        at.dedup();
        let all: Vec<(f64, f64)> = at
            .iter()
            .map(|&a| Ok((a, f(&self.pose(a)?))))
            .collect::<Result<_, NoPose>>()?;
        let best = |sign: f64| -> Result<(f64, f64), NoPose> {
            let k = (0..all.len())
                .max_by(|&i, &j| {
                    (sign * all[i].1)
                        .total_cmp(&(sign * all[j].1))
                        .then(j.cmp(&i))
                })
                .expect("there are two at least");
            let (mut lo, mut hi) = (
                all[k.saturating_sub(1)].0,
                all[(k + 1).min(all.len() - 1)].0,
            );
            let mut top = all[k];
            // Golden section.
            let g = (5f64.sqrt() - 1.0) / 2.0;
            for _ in 0..60 {
                let (a, b) = (hi - g * (hi - lo), lo + g * (hi - lo));
                let (x, y) = (f(&self.pose(a)?), f(&self.pose(b)?));
                for (at, v) in [(a, x), (b, y)] {
                    if sign * v > sign * top.1 {
                        top = (at, v);
                    }
                }
                if sign * x >= sign * y {
                    hi = b;
                } else {
                    lo = a;
                }
            }
            Ok(top)
        };
        Ok([best(-1.0)?, best(1.0)?])
    }
}

/// The angle `v` with whole turns added so that it is nearest `near`.
fn nearest_turn(v: f64, near: f64) -> f64 {
    let turn = std::f64::consts::TAU;
    v + turn * ((near - v) / turn).round()
}

fn rows_of(s: &System) -> Vec<(usize, usize)> {
    let one = |(c, all): (usize, &Closure)| (0..all.equations.len()).map(move |e| (c, e));
    s.closures.iter().enumerate().flat_map(one).collect()
}

/// The unknowns but the driver's, in the groups the closing equations tie together.
fn blocks(s: &System) -> Vec<Block> {
    let mut group: Vec<usize> = (0..s.unknowns()).collect();
    let mut of_closure = Vec::new();
    for c in &s.closures {
        let on: Vec<usize> = s
            .carrying(c.a, c.b)
            .into_iter()
            .map(|(k, _)| k)
            .filter(|&k| k != s.driven)
            .collect();
        if let Some(&first) = on.first() {
            let to = on.iter().map(|&k| group[k]).min().unwrap_or(first);
            let old: Vec<usize> = on.iter().map(|&k| group[k]).collect();
            for g in &mut group {
                if old.contains(g) {
                    *g = to;
                }
            }
        }
        of_closure.push(on.first().copied());
    }
    let mut out: BTreeMap<usize, Block> = BTreeMap::new();
    let empty = || Block {
        unknowns: Vec::new(),
        rows: Vec::new(),
        rank: 0,
    };
    for k in (0..s.unknowns()).filter(|&k| k != s.driven) {
        out.entry(group[k]).or_insert_with(empty).unknowns.push(k);
    }
    // Equations with no unknown but the driver's, or none at all, hold or do not.
    for (c, e) in rows_of(s) {
        let of = of_closure[c].map_or(usize::MAX, |k| group[k]);
        out.entry(of).or_insert_with(empty).rows.push((c, e));
    }
    out.into_values().collect()
}
