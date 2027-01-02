//! A mechanism as given, and how it is put into equations: a tree of joints from the ground up,
//! each with its own angle or travel, and a closing equation for every joint that is not in the
//! tree. See E. J. Haug, *Computer Aided Kinematics and Dynamics of Mechanical Systems, Volume I:
//! Basic Methods*, Allyn and Bacon 1989, and, for loops cut at a joint, P. E. Nikravesh,
//! *Computer-Aided Analysis of Mechanical Systems*, Prentice Hall 1988.
//!
//! What it takes: chains of joints that branch from the ground may lie any way in space. Joints that
//! close a loop have to be flat: every turning axis of the loop parallel, every sliding axis square
//! to it. Then two equations say what a pin joint does, and one what a pin in a slot does. A loop in
//! space is told of as not taken, and never solved as if it were flat.
//!
//! Two kinds of joint hold by one equation and by something that presses: a roller on the wall of a
//! cam, whose centre is as far from the cam's material as the roller is round, and a point that
//! stays in a plane. Neither carries a body: what hangs by one of them alone is loose. The first
//! only closes flat loops, with the cam's axis square to them. The second closes any.

use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::sync::Arc;

use springrep::math::{Frame, Transform, Vec3};

use crate::cam::Cam;
use crate::num::Num;

/// Where the parts of a joint may be off each other in the pose they are placed in: mm and radians.
pub const PLACED_MM: f64 = 1e-6;
pub const PLACED_RAD: f64 = 1e-8;
/// How far two axes of a loop may be from parallel, as a sine.
const PARALLEL: f64 = 1e-9;

/// One solid that moves as one, and where it is placed.
#[derive(Clone, Debug)]
pub struct Body {
    pub id: String,
    pub placed: Transform,
    /// It stands still where it is placed.
    pub ground: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `b` stays to `a` as both are placed.
    Fixed,
    /// `b` turns about the z both frames share. The angle is that from the x of `a` to the x of `b`.
    Revolute,
    /// `b` slides along the z both frames share. The travel is from the origin of `a` to that of `b`.
    Prismatic,
    /// The z of `b`, a pin's axis, meets the x of `a`, a slot's middle line, and is parallel to the
    /// z of `a`. The travel is along that x. Neither leaves its plane across z.
    PinInSlot,
    /// The round roller of `b`, about its z, rests on the wall of the cam of `a`: [`Joint::cam`] in
    /// the x and y of `a`. Both z are parallel, and neither body goes along them. What is told of it
    /// is how far the roller's middle is from the z of `a`.
    CamRoller,
    /// The origin of `b` stays in the plane through the origin of `a` square to its z.
    PointOnPlane,
}

impl Kind {
    /// Whether it holds only as long as something presses the two together.
    pub fn is_pressed(self) -> bool {
        matches!(self, Kind::CamRoller | Kind::PointOnPlane)
    }

    /// Whether there is an angle or a travel to tell of it.
    pub fn has_value(self) -> bool {
        !matches!(self, Kind::Fixed | Kind::PointOnPlane)
    }
}

/// A joint between two bodies, with its frame on each in that body's own axes.
#[derive(Clone, Debug)]
pub struct Joint {
    pub id: String,
    pub kind: Kind,
    pub a: usize,
    pub b: usize,
    pub on_a: Frame,
    pub on_b: Frame,
    /// Bounds of its angle, radians, or travel, mm.
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The wall a roller rests on and how round the roller is, for [`Kind::CamRoller`] alone.
    pub cam: Option<Arc<Cam>>,
}

impl Joint {
    /// The angle `v` it was found to stand at where its body is placed. One a whole turn from it is
    /// the same placing, so where the bounds leave `v` out and take in such a one, that is meant.
    pub(crate) fn meant(&self, v: f64) -> f64 {
        if self.kind != Kind::Revolute {
            return v;
        }
        let (min, max) = (
            self.min.unwrap_or(f64::NEG_INFINITY),
            self.max.unwrap_or(f64::INFINITY),
        );
        let past = |v: f64| (min - v).max(v - max);
        // The nearest one above the least bound, or below the most, comes from that bound.
        let near = if v < min {
            v + TAU * ((min - v) / TAU).ceil()
        } else if v > max {
            v - TAU * ((v - max) / TAU).ceil()
        } else {
            return v;
        };
        // A bound that is a hair away counts as met, as everywhere.
        let close = [near, near - TAU, near + TAU, v];
        let best = close
            .into_iter()
            .map(|w| (past(w).max(0.0), (w - v).abs(), w));
        let best = best.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        best.map_or(v, |b| b.2)
    }
}

#[derive(Clone, Debug)]
pub struct Mechanism {
    pub bodies: Vec<Body>,
    pub joints: Vec<Joint>,
    /// The joint whose angle is given.
    pub driver: usize,
}

/// How far the two frames of a joint are from what the joint asks, whatever its angle or travel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Residual {
    /// Of points, mm.
    pub mm: f64,
    /// Of directions, radians.
    pub rad: f64,
}

impl Residual {
    pub fn worse(self, o: Residual) -> Residual {
        Residual {
            mm: self.mm.max(o.mm),
            rad: self.rad.max(o.rad),
        }
    }
}

/// Why a mechanism cannot be put into equations, or what is odd about it.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// Nothing stands still.
    NoGround,
    /// The driven joint does not turn, or joins two bodies that stand still.
    Driver { why: &'static str },
    /// No joint ties these bodies to the ground.
    Loose { bodies: Vec<usize> },
    /// The loop a joint closes does not lie flat: the joint, and the ones on the way round.
    NotFlat { joint: usize, around: Vec<usize> },
    /// A cam without a wall.
    NoWall { joint: usize },
    /// The bodies are placed so that a joint does not hold.
    Placed { joint: usize, off: Residual },
}

/// One angle or travel, and what it does to the bodies beyond it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    Turn,
    /// Along the x, y or z of the frame it is in.
    Slide(usize),
}

/// A joint of the tree as gone through from the ground up.
#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub joint: usize,
    pub parent: usize,
    pub child: usize,
    /// The joint's frame in the parent, and the one it comes to in the child.
    pub from: Frame,
    /// The child's origin and axes as seen from its joint frame.
    pub to: Transform,
    /// Its unknowns in the order they are gone through, each with the way it counts.
    pub moves: Vec<(usize, Move, f64)>,
}

/// One scalar equation of a closing joint, in directions and points fixed to its two bodies.
#[derive(Clone, Debug)]
pub(crate) enum Equation {
    /// `along` (of a) · (`q` of b − `p` of a) = 0
    Point { along: Vec3, p: Vec3, q: Vec3 },
    /// `u` (of a) · `v` (of b) = 0, told as a length by the size of the whole.
    Square { u: Vec3, v: Vec3 },
    /// `q` of b, seen along `x` and `y` (of a) from `p` of a, is as far from the wall as the roller
    /// is round.
    Roller {
        x: Vec3,
        y: Vec3,
        p: Vec3,
        q: Vec3,
        cam: Arc<Cam>,
    },
    /// How far `q` is from `p` along `x` and `y` together. No joint asks it to be nothing.
    Far { x: Vec3, y: Vec3, p: Vec3, q: Vec3 },
}

#[derive(Clone, Debug)]
pub(crate) struct Closure {
    pub joint: usize,
    pub a: usize,
    pub b: usize,
    pub equations: Vec<Equation>,
}

/// The equations of a mechanism.
#[derive(Clone, Debug)]
pub(crate) struct System {
    pub links: Vec<Link>,
    /// Per body, the link that carries it, or none on the ground.
    pub carrier: Vec<Option<usize>>,
    pub closures: Vec<Closure>,
    /// Per unknown, the joint it is of.
    pub owner: Vec<usize>,
    /// Per unknown, whether it is an angle.
    pub angular: Vec<bool>,
    /// Per joint, its one unknown, where it has just one.
    pub unknown: Vec<Option<usize>>,
    /// The unknowns as the bodies are placed.
    pub start: Vec<f64>,
    /// The unknown the driver gives.
    pub driven: usize,
    /// How large the mechanism is, mm: what an angle is worth as a length.
    pub size: f64,
}

/// A rigid motion in any numbers: rows of the turn, then the shift.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rigid<T> {
    pub r: [[T; 3]; 3],
    pub t: [T; 3],
}

pub(crate) fn dot<T: Num>(a: [T; 3], b: [T; 3]) -> T {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn less<T: Num>(a: [T; 3], b: [T; 3]) -> [T; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

pub(crate) fn cross<T: Num>(a: [T; 3], b: [T; 3]) -> [T; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn lifted<T: Num>(v: Vec3) -> [T; 3] {
    v.to_array().map(T::of)
}

impl<T: Num> Rigid<T> {
    pub fn of(t: &Transform) -> Rigid<T> {
        Rigid {
            r: t.r.map(|r| r.map(T::of)),
            t: lifted(t.t),
        }
    }

    /// `inner` done first, then this.
    pub fn after(&self, inner: &Transform) -> Rigid<T> {
        let column = |j: usize| [0, 1, 2].map(|i| T::of(inner.r[i][j]));
        let columns = [column(0), column(1), column(2)];
        Rigid {
            r: std::array::from_fn(|i| std::array::from_fn(|j| dot(self.r[i], columns[j]))),
            t: self.point(inner.t),
        }
    }

    pub fn vector(&self, v: Vec3) -> [T; 3] {
        let v = lifted(v);
        self.r.map(|row| dot(row, v))
    }

    pub fn point(&self, p: Vec3) -> [T; 3] {
        let v = self.vector(p);
        std::array::from_fn(|i| v[i] + self.t[i])
    }

    pub fn column(&self, j: usize) -> [T; 3] {
        self.r.map(|row| row[j])
    }

    /// Turned about its own z.
    fn turned(mut self, angle: T) -> Rigid<T> {
        let (s, c) = angle.sin_cos();
        for row in &mut self.r {
            let (x, y) = (row[0], row[1]);
            row[0] = x * c + y * s;
            row[1] = y * c - x * s;
        }
        self
    }

    /// Moved along its own axis `k`.
    fn slid(mut self, k: usize, by: T) -> Rigid<T> {
        let along = self.column(k);
        for (t, d) in self.t.iter_mut().zip(along) {
            *t = *t + d * by;
        }
        self
    }
}

impl Rigid<f64> {
    pub fn plain(&self) -> Transform {
        Transform {
            r: self.r,
            t: Vec3::from_array(self.t),
        }
    }
}

/// Where one unknown acts: a line in space, and the way the bodies beyond it go as it grows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Screw<T> {
    pub turns: bool,
    pub axis: [T; 3],
    pub at: [T; 3],
}

impl<T: Num> Screw<T> {
    /// How fast a point carried by it goes.
    pub fn of_point(&self, p: [T; 3]) -> [T; 3] {
        if self.turns {
            cross(self.axis, less(p, self.at))
        } else {
            self.axis
        }
    }

    pub fn of_direction(&self, d: [T; 3]) -> [T; 3] {
        if self.turns {
            cross(self.axis, d)
        } else {
            [T::of(0.0); 3]
        }
    }
}

/// Where all bodies stand for some values of the unknowns.
pub(crate) struct Stance<T> {
    pub bodies: Vec<Rigid<T>>,
    pub screws: Vec<Screw<T>>,
}

/// The frame of `body` placed by `t` that lies where `f` lies.
fn seen_from(t: &Transform, f: &Frame) -> Frame {
    f.transformed(&t.inverse())
}

fn frame_of(t: &Transform) -> Frame {
    let column = |j: usize| Vec3::new(t.r[0][j], t.r[1][j], t.r[2][j]);
    Frame {
        origin: t.t,
        x: column(0),
        y: column(1),
        z: column(2),
    }
}

/// How `b`'s joint frame lies in `a`'s.
pub(crate) fn between(j: &Joint, a: &Transform, b: &Transform) -> Transform {
    let to_a = j.on_a.transformed(a).to_transform();
    let to_b = j.on_b.transformed(b).to_transform();
    to_b.then(&to_a.inverse())
}

/// The angle between two unit vectors, sharp where it is small.
fn apart(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).norm().atan2(a.dot(b))
}

/// How far the parts of `j` are off, and its angle or travel. Every one of the six ways one body
/// may go against the other is looked at, whichever of them the equations were made of.
pub fn residual(
    j: &Joint,
    a: &Transform,
    b: &Transform,
    placed: [&Transform; 2],
) -> (Residual, f64) {
    let rel = between(j, a, b);
    let f = frame_of(&rel);
    match j.kind {
        Kind::Fixed => {
            let due = between(j, placed[0], placed[1]);
            let d = frame_of(&due);
            let rad = apart(f.x, d.x).max(apart(f.y, d.y)).max(apart(f.z, d.z));
            let mm = (rel.t - due.t).norm();
            (Residual { mm, rad }, 0.0)
        }
        Kind::Revolute => {
            let rad = apart(f.z, Vec3::Z);
            let mm = rel.t.norm();
            (Residual { mm, rad }, f.x.y.atan2(f.x.x))
        }
        Kind::Prismatic => {
            let rad = apart(f.z, Vec3::Z).max(apart(f.x, Vec3::X));
            let mm = rel.t.x.hypot(rel.t.y);
            (Residual { mm, rad }, rel.t.z)
        }
        Kind::PinInSlot => {
            let along = if f.z.z < 0.0 { -f.z } else { f.z };
            let due = between(j, placed[0], placed[1]).t.z;
            let mm = rel.t.y.hypot(rel.t.z - due);
            let rad = apart(along, Vec3::Z);
            (Residual { mm, rad }, rel.t.x)
        }
        Kind::CamRoller => {
            let along = if f.z.z < 0.0 { -f.z } else { f.z };
            let due = between(j, placed[0], placed[1]).t.z;
            let at = [rel.t.x, rel.t.y];
            let off = match &j.cam {
                Some(c) => c.wall.nearest(at).off - c.radius,
                None => f64::INFINITY,
            };
            let mm = off.hypot(rel.t.z - due);
            let rad = apart(along, Vec3::Z);
            (Residual { mm, rad }, at[0].hypot(at[1]))
        }
        Kind::PointOnPlane => {
            let mm = rel.t.z.abs();
            (Residual { mm, rad: 0.0 }, 0.0)
        }
    }
}

/// A root for each of `n` things that joins what is told to be one.
struct Groups(Vec<usize>);

impl Groups {
    fn new(n: usize) -> Groups {
        Groups((0..n).collect())
    }

    fn root(&self, mut k: usize) -> usize {
        while self.0[k] != k {
            k = self.0[k];
        }
        k
    }

    /// Whether they were two until now.
    fn join(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
        a != b
    }
}

impl Mechanism {
    /// The joints that carry the bodies, the driven one before all others, then those that leave
    /// least free. The rest close loops.
    fn tree(&self) -> (Vec<usize>, Groups) {
        let mut groups = Groups::new(self.bodies.len());
        let ground: Vec<usize> = (0..self.bodies.len())
            .filter(|&b| self.bodies[b].ground)
            .collect();
        for w in ground.windows(2) {
            groups.join(w[0], w[1]);
        }
        let rank = |j: &Joint| match j.kind {
            Kind::Fixed => 1,
            Kind::Revolute | Kind::Prismatic => 2,
            Kind::PinInSlot => 3,
            Kind::CamRoller | Kind::PointOnPlane => 4,
        };
        let carries = |&j: &usize| !self.joints[j].kind.is_pressed();
        let mut order: Vec<usize> = (0..self.joints.len()).filter(carries).collect();
        order.sort_by_key(|&j| (j != self.driver, rank(&self.joints[j]), j));
        let taken = order
            .into_iter()
            .filter(|&j| groups.join(self.joints[j].a, self.joints[j].b))
            .collect();
        (taken, groups)
    }

    /// Puts the mechanism into equations. What only makes a joint not hold where the bodies are
    /// placed is told beside them.
    pub(crate) fn system(&self) -> Result<(System, Vec<Fault>), Vec<Fault>> {
        let Some(first) = self.bodies.iter().position(|b| b.ground) else {
            return Err(vec![Fault::NoGround]);
        };
        let d = &self.joints[self.driver];
        if d.kind != Kind::Revolute {
            let why = "it does not turn";
            return Err(vec![Fault::Driver { why }]);
        }
        if self.bodies[d.a].ground && self.bodies[d.b].ground {
            let why = "both bodies it joins stand still";
            return Err(vec![Fault::Driver { why }]);
        }
        let bare = |j: &Joint| j.kind == Kind::CamRoller && j.cam.is_none();
        if let Some(joint) = self.joints.iter().position(bare) {
            return Err(vec![Fault::NoWall { joint }]);
        }
        let (taken, groups) = self.tree();
        let home = groups.root(first);
        let loose: Vec<usize> = (0..self.bodies.len())
            .filter(|&b| groups.root(b) != home)
            .collect();
        if !loose.is_empty() {
            return Err(vec![Fault::Loose { bodies: loose }]);
        }
        let mut odd = Vec::new();
        for (k, j) in self.joints.iter().enumerate() {
            let at = [&self.bodies[j.a].placed, &self.bodies[j.b].placed];
            let (off, _) = residual(j, at[0], at[1], at);
            if off.mm > PLACED_MM || off.rad > PLACED_RAD {
                odd.push(Fault::Placed { joint: k, off });
            }
        }
        let mut s = System {
            links: Vec::new(),
            carrier: vec![None; self.bodies.len()],
            closures: Vec::new(),
            owner: Vec::new(),
            angular: Vec::new(),
            unknown: vec![None; self.joints.len()],
            start: Vec::new(),
            driven: 0,
            size: self.size(),
        };
        self.carry(&mut s, &taken);
        s.driven = s.unknown[self.driver].expect("the driver is in the tree and turns");
        let mut wrong = Vec::new();
        for (k, j) in self.joints.iter().enumerate() {
            // A body carried by a pin in a slot alone may go anywhere in its plane but across it.
            if taken.contains(&k) && j.kind != Kind::PinInSlot {
                continue;
            }
            match self.closing(&s, k) {
                Ok(c) => s.closures.push(c),
                Err(around) => wrong.push(Fault::NotFlat { joint: k, around }),
            }
        }
        if wrong.is_empty() {
            Ok((s, odd))
        } else {
            Err(wrong)
        }
    }

    /// The farthest any joint is from the first, at least 1 mm.
    fn size(&self) -> f64 {
        let at: Vec<Vec3> = self
            .joints
            .iter()
            .flat_map(|j| {
                let on = |b: usize, f: &Frame| self.bodies[b].placed.point(f.origin);
                [on(j.a, &j.on_a), on(j.b, &j.on_b)]
            })
            .collect();
        at.iter().map(|p| p.dist(at[0])).fold(1.0, f64::max)
    }

    /// Goes from the ground up through the joints `taken`, giving each its unknowns.
    fn carry(&self, s: &mut System, taken: &[usize]) {
        let mut reached: BTreeSet<usize> = (0..self.bodies.len())
            .filter(|&b| self.bodies[b].ground)
            .collect();
        let mut left: Vec<usize> = taken.to_vec();
        left.sort_unstable();
        while !left.is_empty() {
            let next = left.iter().position(|&k| {
                let j = &self.joints[k];
                reached.contains(&j.a) != reached.contains(&j.b)
            });
            let k = left.remove(next.expect("every body hangs on the ground"));
            let j = &self.joints[k];
            let up = reached.contains(&j.a);
            let (parent, child) = if up { (j.a, j.b) } else { (j.b, j.a) };
            reached.insert(child);
            let (tp, tc) = (&self.bodies[parent].placed, &self.bodies[child].placed);
            let mut new = |angular: bool, start: f64| {
                s.owner.push(k);
                s.angular.push(angular);
                s.start.push(start);
                s.owner.len() - 1
            };
            let way = if up { 1.0 } else { -1.0 };
            let (from, to, moves) = match j.kind {
                Kind::Fixed => {
                    // As placed: the child seen from the parent.
                    (Frame::WORLD, tc.then(&tp.inverse()), Vec::new())
                }
                Kind::CamRoller | Kind::PointOnPlane => {
                    unreachable!("what is only pressed on carries nothing")
                }
                Kind::Revolute | Kind::Prismatic => {
                    let at = [&self.bodies[j.a].placed, &self.bodies[j.b].placed];
                    let (_, value) = residual(j, at[0], at[1], at);
                    let turns = j.kind == Kind::Revolute;
                    let q = new(turns, j.meant(value));
                    s.unknown[k] = Some(q);
                    let step = if turns { Move::Turn } else { Move::Slide(2) };
                    let (from, on) = if up {
                        (j.on_a, j.on_b)
                    } else {
                        (j.on_b, j.on_a)
                    };
                    (from, on.to_transform().inverse(), vec![(q, step, way)])
                }
                Kind::PinInSlot => {
                    // Anywhere in the slot's plane: two travels in the slot's axes and an angle,
                    // counted from how it is placed. What of these the slot allows is an equation.
                    let slot = j.on_a.transformed(&self.bodies[j.a].placed);
                    let pin = self.bodies[j.b].placed.point(j.on_b.origin);
                    let l = slot.to_local(pin);
                    let (x, y, turn) = (new(false, l.x), new(false, l.y), new(true, 0.0));
                    s.unknown[k] = Some(x);
                    // Where the pin is, in the slot's axes, whatever its height.
                    let there = Frame {
                        origin: pin,
                        ..slot
                    };
                    let level = Frame {
                        origin: slot.origin + slot.z * l.z,
                        ..slot
                    };
                    if up {
                        let steps = vec![
                            (x, Move::Slide(0), 1.0),
                            (y, Move::Slide(1), 1.0),
                            (turn, Move::Turn, 1.0),
                        ];
                        let on = seen_from(tc, &there);
                        (seen_from(tp, &level), on.to_transform().inverse(), steps)
                    } else {
                        let steps = vec![
                            (turn, Move::Turn, -1.0),
                            (y, Move::Slide(1), -1.0),
                            (x, Move::Slide(0), -1.0),
                        ];
                        let on = seen_from(tc, &level);
                        (seen_from(tp, &there), on.to_transform().inverse(), steps)
                    }
                }
            };
            s.carrier[child] = Some(s.links.len());
            s.links.push(Link {
                joint: k,
                parent,
                child,
                from,
                to,
                moves,
            });
        }
    }

    /// The equations of joint `k`, which closes a loop, or the joints of that loop where it does not
    /// lie flat.
    fn closing(&self, s: &System, k: usize) -> Result<Closure, Vec<usize>> {
        let j = &self.joints[k];
        let around = s.between(j.a, j.b);
        let placed = |b: usize| &self.bodies[b].placed;
        let world = |on: &Frame, b: usize| on.transformed(placed(b));
        // Each way the loop turns or slides, as the bodies are placed.
        let (mut turning, mut sliding) = (Vec::new(), Vec::new());
        let own = world(&j.on_a, j.a);
        match j.kind {
            Kind::Fixed | Kind::PointOnPlane => {}
            Kind::Revolute | Kind::PinInSlot | Kind::CamRoller => turning.push(own.z),
            Kind::Prismatic => sliding.push(own.z),
        }
        for &l in &around {
            let j = &self.joints[s.links[l].joint];
            let f = world(&j.on_a, j.a);
            match j.kind {
                Kind::Fixed | Kind::PointOnPlane => {}
                Kind::Revolute | Kind::PinInSlot | Kind::CamRoller => turning.push(f.z),
                Kind::Prismatic => sliding.push(f.z),
            }
        }
        let normal = match turning.first() {
            Some(n) => *n,
            // It only slides: across the first two ways that are not one line, or across that line.
            None => match sliding.split_first() {
                Some((d, rest)) => rest
                    .iter()
                    .find_map(|e| d.cross(*e).unit().filter(|_| d.cross(*e).norm() > PARALLEL))
                    .unwrap_or_else(|| d.any_perpendicular()),
                None => own.z,
            },
        };
        let flat = turning.iter().all(|z| z.cross(normal).norm() <= PARALLEL)
            && sliding.iter().all(|d| d.dot(normal).abs() <= PARALLEL);
        // A point in a plane is one equation wherever the bodies go.
        if !flat && j.kind != Kind::PointOnPlane {
            return Err(around.iter().map(|&l| s.links[l].joint).collect());
        }
        let (ta, tb) = (placed(j.a).inverse(), placed(j.b).inverse());
        let (oa, ob) = (j.on_a.origin, j.on_b.origin);
        let point = |along: Vec3, p: Vec3, q: Vec3| Equation::Point {
            along: ta.vector(along),
            p,
            q,
        };
        let square = |u: Vec3, v: Vec3| Equation::Square {
            u: ta.vector(u),
            v: tb.vector(v),
        };
        let equations = match j.kind {
            Kind::Revolute => vec![point(own.x, oa, ob), point(own.y, oa, ob)],
            Kind::PinInSlot => vec![point(own.y, oa, ob)],
            Kind::PointOnPlane => vec![point(own.z, oa, ob)],
            Kind::CamRoller => vec![Equation::Roller {
                x: ta.vector(own.x),
                y: ta.vector(own.y),
                p: oa,
                q: ob,
                cam: j.cam.clone().expect("one without a wall is refused before"),
            }],
            Kind::Prismatic => {
                let across = normal.cross(own.z);
                // The slide's own way on the second body, as it should lie.
                let other = world(&j.on_b, j.b).z;
                vec![point(across, oa, ob), square(across, other)]
            }
            Kind::Fixed => {
                let x = normal.any_perpendicular();
                let y = normal.cross(x);
                // One point of both as they are placed, and one direction.
                let here = placed(j.a).point(oa);
                let (p, q) = (ta.point(here), tb.point(here));
                vec![point(x, p, q), point(y, p, q), square(x, y)]
            }
        };
        Ok(Closure {
            joint: k,
            a: j.a,
            b: j.b,
            equations,
        })
    }
}

impl System {
    pub fn unknowns(&self) -> usize {
        self.owner.len()
    }

    /// The links from the ground to `b`, the last first.
    fn up_from(&self, b: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut here = b;
        while let Some(l) = self.carrier[here] {
            out.push(l);
            here = self.links[l].parent;
        }
        out
    }

    /// The links on the way from body `a` to body `b`: down from `a` to where the ways meet, then
    /// up to `b`.
    pub fn between(&self, a: usize, b: usize) -> Vec<usize> {
        let (mut x, mut y) = (self.up_from(a), self.up_from(b));
        while x.last().is_some() && x.last() == y.last() {
            x.pop();
            y.pop();
        }
        y.reverse();
        x.extend(y);
        x
    }

    /// Where all bodies stand, and where each unknown acts, for the unknowns `q`.
    pub fn stance<T: Num>(&self, placed: &[Body], q: &[T]) -> Stance<T> {
        let zero = [T::of(0.0); 3];
        let none = Screw {
            turns: false,
            axis: zero,
            at: zero,
        };
        let mut bodies: Vec<Rigid<T>> = placed.iter().map(|b| Rigid::of(&b.placed)).collect();
        let mut screws = vec![none; q.len()];
        for l in &self.links {
            let mut at = bodies[l.parent].after(&l.from.to_transform());
            for &(k, how, way) in &l.moves {
                let by = q[k] * T::of(way);
                let (turns, axis) = match how {
                    Move::Turn => (true, at.column(2)),
                    Move::Slide(i) => (false, at.column(i)),
                };
                screws[k] = Screw {
                    turns,
                    axis: axis.map(|v| v * T::of(way)),
                    at: at.t,
                };
                at = match how {
                    Move::Turn => at.turned(by),
                    Move::Slide(i) => at.slid(i, by),
                };
            }
            bodies[l.child] = at.after(&l.to);
        }
        Stance { bodies, screws }
    }

    /// The unknowns that carry `a` and those that carry `b` and not both, each with its sign in
    /// `b` less `a`. Of either the ones next to the body come first.
    pub fn carrying(&self, a: usize, b: usize) -> Vec<(usize, f64)> {
        let on = |l: &usize| self.links[*l].moves.iter().rev().map(|m| m.0);
        let (mut x, mut y) = (self.up_from(a), self.up_from(b));
        while x.last().is_some() && x.last() == y.last() {
            x.pop();
            y.pop();
        }
        let minus = x.iter().flat_map(on).map(|k| (k, -1.0));
        let plus = y.iter().flat_map(on).map(|k| (k, 1.0));
        minus.chain(plus).collect()
    }

    /// How far equation `e` of a joint between `a` and `b` is from nothing, as a length.
    pub fn off<T: Num>(&self, at: &Stance<T>, a: usize, b: usize, e: &Equation) -> T {
        let (ta, tb) = (&at.bodies[a], &at.bodies[b]);
        match e {
            Equation::Point { along, p, q } => {
                dot(ta.vector(*along), less(tb.point(*q), ta.point(*p)))
            }
            Equation::Square { u, v } => dot(ta.vector(*u), tb.vector(*v)) * T::of(self.size),
            Equation::Roller { x, y, p, q, cam } => {
                let seen = Self::seen(at, [a, b], [*x, *y], *p, *q);
                T::off_wall(&cam.wall, seen).0 - T::of(cam.radius)
            }
            Equation::Far { x, y, p, q } => T::far(Self::seen(at, [a, b], [*x, *y], *p, *q)).0,
        }
    }

    /// Where `q` of the body `b` is along the two ways `on` of `a`, from `p` of `a`.
    pub fn seen<T: Num>(
        at: &Stance<T>,
        [a, b]: [usize; 2],
        on: [Vec3; 2],
        p: Vec3,
        q: Vec3,
    ) -> [T; 2] {
        let (ta, tb) = (&at.bodies[a], &at.bodies[b]);
        let far = less(tb.point(q), ta.point(p));
        on.map(|u| dot(ta.vector(u), far))
    }

    /// How fast that goes with each unknown, in its own unit.
    pub fn shifting<T: Num>(
        &self,
        at: &Stance<T>,
        [a, b]: [usize; 2],
        on: [Vec3; 2],
        p: Vec3,
        q: Vec3,
    ) -> Vec<(usize, [T; 2])> {
        let one = |(k, side): (usize, f64)| {
            let by = on.map(|u| Self::goes(at, [a, b], &at.screws[k], side, u, p, q));
            (k, by)
        };
        self.carrying(a, b).into_iter().map(one).collect()
    }

    /// How fast `q` of the body `b` goes along `along` of `a`, as seen from `p` of `a`, while the
    /// unknown of the screw `w` grows, which carries `b` or, `side` below zero, `a`.
    fn goes<T: Num>(
        at: &Stance<T>,
        [a, b]: [usize; 2],
        w: &Screw<T>,
        side: f64,
        along: Vec3,
        p: Vec3,
        q: Vec3,
    ) -> T {
        let (ta, tb) = (&at.bodies[a], &at.bodies[b]);
        let (u, p, q) = (ta.vector(along), ta.point(p), tb.point(q));
        if side > 0.0 {
            dot(u, w.of_point(q))
        } else {
            // Both the direction and the point it is seen from go along.
            dot(w.of_direction(u), less(q, p)) - dot(u, w.of_point(p))
        }
    }

    /// How fast it goes with each unknown: of an angle, for as much of it as is worth 1 mm.
    pub fn slope<T: Num>(
        &self,
        at: &Stance<T>,
        a: usize,
        b: usize,
        e: &Equation,
    ) -> Vec<(usize, T)> {
        let (ta, tb) = (&at.bodies[a], &at.bodies[b]);
        let goes = |w: &Screw<T>, side: f64, along: Vec3, p: Vec3, q: Vec3| {
            Self::goes(at, [a, b], w, side, along, p, q)
        };
        // Of what goes by where `q` is in a plane, the way in which it grows there.
        let grows = match e {
            Equation::Roller { x, y, p, q, cam } => {
                T::off_wall(&cam.wall, Self::seen(at, [a, b], [*x, *y], *p, *q)).1
            }
            Equation::Far { x, y, p, q } => T::far(Self::seen(at, [a, b], [*x, *y], *p, *q)).1,
            _ => [T::of(0.0); 2],
        };
        self.carrying(a, b)
            .into_iter()
            .map(|(k, side)| {
                let w = &at.screws[k];
                let d = match e {
                    Equation::Point { along, p, q } => goes(w, side, *along, *p, *q),
                    Equation::Square { u, v } => {
                        let (u, v) = (ta.vector(*u), tb.vector(*v));
                        let d = if side > 0.0 {
                            dot(u, w.of_direction(v))
                        } else {
                            dot(w.of_direction(u), v)
                        };
                        d * T::of(self.size)
                    }
                    Equation::Roller { x, y, p, q, .. } | Equation::Far { x, y, p, q } => {
                        let [x, y] = [x, y].map(|u| goes(w, side, *u, *p, *q));
                        grows[0] * x + grows[1] * y
                    }
                };
                (k, d * T::of(self.worth(k)))
            })
            .collect()
    }

    /// What 1 mm of unknown `k` is in its own unit.
    pub fn worth(&self, k: usize) -> f64 {
        if self.angular[k] {
            1.0 / self.size
        } else {
            1.0
        }
    }
}
