//! What is true of a mechanism over a whole piece of the driver's way and not only at angles that
//! were looked at: that there is a pose at every angle of it, one on the branch it is placed in,
//! and how far each joint goes and each point moves meanwhile.
//!
//! The proof is Krawczyk's: a box about the pose in the middle that his operator takes into itself
//! holds one solution, and no more, for every angle of the piece. R. Krawczyk, "Newton-Algorithmen
//! zur Bestimmung von Nullstellen mit Fehlerschranken", Computing 4 (1969); R. E. Moore,
//! R. B. Kearfott and M. J. Cloud, *Introduction to Interval Analysis*, SIAM 2009, chapter 8. It is
//! done in numbers that carry their own rounding.
//!
//! Joints that say something twice are proved by as many of their equations as settle the pose.
//! The rest are only looked at, in every pose that is given.

use springrep::math::{Transform, Vec3};

use crate::linear::Matrix;
use crate::mechanism::{Equation, Kind, Screw, Stance};
use crate::num::{Interval, Num};
use crate::solve::{Block, NoPose, Pose, Solver};

/// How often the box is made larger until it holds its own image.
const TRIES: usize = 8;
/// How often a box that does is drawn in again.
const DRAWN_IN: usize = 3;

/// A piece of the driver's way over which there is a pose throughout.
#[derive(Clone, Debug)]
pub struct Span {
    /// Degrees.
    pub from: f64,
    pub to: f64,
    /// The pose in the middle.
    pub mid: Pose,
    /// Per joint, all angles, radians, or travels, mm, it has meanwhile. Nothing for a fixed one.
    pub values: Vec<Interval>,
    /// Per unknown, how it goes from the middle on.
    going: Vec<Going>,
    /// Per unknown, all it is meanwhile.
    pub(crate) all: Vec<Interval>,
    screws: Vec<Screw<f64>>,
    /// How far the driver goes either way, radians.
    half: f64,
}

/// The driver's way in pieces.
#[derive(Clone, Debug)]
pub struct Cover {
    pub proved: Vec<Span>,
    /// What could not be proved, degrees.
    pub left: Vec<(f64, f64)>,
}

/// How an unknown goes from the middle of a span: by `rate` for each radian of the driver, and by
/// something in `rest` besides, its bend and what the rounding leaves open.
#[derive(Clone, Copy, Debug)]
struct Going {
    rate: f64,
    rest: Interval,
}

/// The joint movements between two bodies over a span, the ones next to the second body first.
#[derive(Clone, Debug)]
pub struct Path {
    steps: Vec<Step>,
    half: f64,
}

/// Which way two bodies may go against each other, whatever the driver does, in the axes of the
/// path it is told by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Not at all.
    Still,
    /// Along one line, without turning.
    Straight { along: Vec3 },
    /// About one line and nothing else.
    Round { at: Vec3, axis: Vec3 },
    /// So that every point stays at its height along `normal`.
    Flat { normal: Vec3 },
    /// Any other way.
    Free,
}

/// How far two axes may be from parallel, as a sine, to count as one direction.
const ONE_LINE: f64 = 1e-12;

#[derive(Clone, Debug)]
struct Step {
    /// For each radian of the driver, in the way the second body goes as seen from the first.
    rate: f64,
    /// Besides that, at most.
    rest: f64,
    /// In all, at most.
    most: f64,
    screw: Screw<f64>,
}

impl Step {
    /// How far the axis is from `p`; for a slide, how far a unit of it takes anything.
    fn arm(&self, p: Vec3, radius: f64) -> f64 {
        if !self.screw.turns {
            return 1.0;
        }
        let axis = Vec3::from_array(self.screw.axis);
        axis.cross(p - Vec3::from_array(self.screw.at)).norm() + radius
    }
}

impl Path {
    /// That of two bodies that never move against each other.
    pub(crate) fn none() -> Path {
        Path {
            steps: Vec::new(),
            half: 0.0,
        }
    }

    /// How far any point of the second body within `radius` of `centre`, both as they stand in the
    /// middle of the span, gets from its place at most, as seen from the first body.
    ///
    /// Of two bounds the lesser. Moving each joint in its turn, the one next to the body first: a
    /// turn by `d` takes a point no farther than `d` times its distance from the axis, and that
    /// distance has grown by no more than the point has moved until then. And by Taylor's formula in
    /// all joints at once, see [`Path::stray`].
    pub fn farthest(&self, centre: Vec3, radius: f64) -> f64 {
        let (speed, turn) = self.speed();
        let (chain, stray) = self.bounds(centre, radius);
        let at_centre = speed + turn.cross(centre);
        let at_once = (at_centre.norm() + turn.norm() * radius) * self.half + stray;
        at_once.min(chain + chain * 1e-13)
    }

    /// How the second body goes in the middle of the span as seen from the first, for each radian
    /// of the driver: how fast the point at the origin of the axes goes, and the turn. A point `p`
    /// of it goes by the first plus the turn × `p`.
    pub fn speed(&self) -> (Vec3, Vec3) {
        let (mut speed, mut turn) = (Vec3::ZERO, Vec3::ZERO);
        for s in &self.steps {
            speed += Vec3::from_array(s.screw.of_point([0.0; 3])) * s.rate;
            if s.screw.turns {
                turn += Vec3::from_array(s.screw.axis) * s.rate;
            }
        }
        (speed, turn)
    }

    /// How far the driver goes either way from the middle, radians.
    pub fn half(&self) -> f64 {
        self.half
    }

    /// How far any point of the second body within `radius` of `centre` gets at most from where the
    /// speed of the middle alone would take it, at any angle of the span: what the joints' own bends
    /// and the rounding leave open, and half the second derivatives in all joints. The derivative
    /// by two joints is no more than the distance the point has from the axis of the inner one, the
    /// one nearer to its body.
    pub fn stray(&self, centre: Vec3, radius: f64) -> f64 {
        self.bounds(centre, radius).1
    }

    /// The bound joint by joint, and that of [`Path::stray`].
    fn bounds(&self, centre: Vec3, radius: f64) -> (f64, f64) {
        let (mut chain, mut bend, mut rest, mut inner) = (0.0, 0.0, 0.0, 0.0);
        for s in &self.steps {
            let arm = s.arm(centre, radius);
            rest += s.rest * arm;
            if s.screw.turns {
                let grown = s.most * (arm + chain);
                bend += s.most * inner + 0.5 * s.most * grown;
                inner += grown;
                chain += grown;
            } else {
                inner += s.most;
                chain += s.most;
            }
        }
        // What the few sums above were rounded by is far less than this part of the larger one.
        (chain, rest + bend + chain * 1e-13)
    }

    /// The same movement told in other axes: those that `by` takes the present ones to.
    pub fn told_in(&self, by: &Transform) -> Path {
        let mut out = self.clone();
        for s in &mut out.steps {
            s.screw.axis = by.vector(Vec3::from_array(s.screw.axis)).to_array();
            s.screw.at = by.point(Vec3::from_array(s.screw.at)).to_array();
        }
        out
    }

    /// Which way the two may go against each other at all. It is told from the axes on the way
    /// between them, and stays what it is wherever the driver stands: turns about parallel axes
    /// keep all of those axes parallel, and a slide keeps the direction of all that it carries.
    pub fn way(&self) -> Way {
        let axis = |s: &Step| Vec3::from_array(s.screw.axis);
        let Some(first) = self.steps.first() else {
            return Way::Still;
        };
        let turning: Vec<&Step> = self.steps.iter().filter(|s| s.screw.turns).collect();
        let one_line = |d: Vec3, e: Vec3| d.cross(e).norm() <= ONE_LINE;
        let Some(turn) = turning.first() else {
            let along = axis(first);
            let mut across = self.steps.iter().map(|s| along.cross(axis(s)));
            let Some(normal) = across.find(|n| n.norm() > ONE_LINE) else {
                return Way::Straight { along };
            };
            let normal = normal.unit_or_zero();
            let level = |s: &Step| axis(s).dot(normal).abs() <= ONE_LINE;
            return if self.steps.iter().all(level) {
                Way::Flat { normal }
            } else {
                Way::Free
            };
        };
        let (normal, at) = (axis(turn), Vec3::from_array(turn.screw.at));
        let parallel = turning.iter().all(|s| one_line(axis(s), normal));
        let sliding = self.steps.iter().filter(|s| !s.screw.turns);
        let level = sliding
            .clone()
            .all(|s| axis(s).dot(normal).abs() <= ONE_LINE);
        let far = |s: &&Step| normal.cross(Vec3::from_array(s.screw.at) - at).norm();
        if !parallel || !level {
            Way::Free
        } else if sliding.count() == 0 && turning.iter().all(|s| far(s) <= 1e-10) {
            Way::Round { at, axis: normal }
        } else {
            Way::Flat { normal }
        }
    }

    /// Whether nothing on the way turns about any other direction than `axis`: then the second body
    /// never tilts against it, wherever the driver stands.
    pub fn turns_about(&self, axis: Vec3) -> bool {
        let mut turning = self.steps.iter().filter(|s| s.screw.turns);
        turning.all(|s| Vec3::from_array(s.screw.axis).cross(axis).norm() <= ONE_LINE)
    }

    /// How far the second body is turned at most from how it stands in the middle of the span, as
    /// seen from the first, radians.
    pub fn turn(&self) -> f64 {
        let turning = self.steps.iter().filter(|s| s.screw.turns);
        turning.map(|s| s.most).sum()
    }

    /// Whether the two never move against each other.
    pub fn is_still(&self) -> bool {
        self.steps.iter().all(|s| s.most == 0.0)
    }

    /// The one line along which the second body moves, where nothing on the way turns and all that
    /// slides goes along it.
    pub fn straight(&self) -> Option<Vec3> {
        let axis = |s: &Step| Vec3::from_array(s.screw.axis);
        let first = axis(self.steps.first()?);
        let along = |s: &Step| !s.screw.turns && first.cross(axis(s)).norm() <= 1e-12;
        self.steps.iter().all(along).then_some(first)
    }
}

/// A row of plain numbers by a column of intervals.
fn times(row: &[f64], by: &[Interval]) -> Interval {
    row.iter()
        .zip(by)
        .fold(Interval::of(0.0), |sum, (a, b)| sum + Interval::of(*a) * *b)
}

impl Solver {
    /// Proves that there is one pose at every angle from `from` to `to`, degrees, on the branch the
    /// mechanism is placed in. `None` where this way of proving it does not reach: a shorter piece
    /// may still be proved.
    pub fn span(&self, from: f64, to: f64) -> Result<Option<Span>, NoPose> {
        let mid = self.pose(from + (to - from) / 2.0)?;
        let s = &self.system;
        let at = |deg: f64| Interval::about(deg.to_radians(), 1e-15 * deg.abs());
        let whole = Interval {
            lo: at(from).lo,
            hi: at(to).hi,
        };
        let mut all: Vec<Interval> = mid.unknowns.iter().map(|&q| Interval::of(q)).collect();
        all[s.driven] = whole;
        let half = whole.off(mid.unknowns[s.driven]);
        let still = Going {
            rate: 0.0,
            rest: Interval::of(0.0),
        };
        let mut going = vec![still; all.len()];
        going[s.driven].rate = 1.0;
        for b in &self.blocks {
            if b.unknowns.is_empty() {
                continue;
            }
            let Some(found) = self.held(b, &mid.unknowns, &all) else {
                return Ok(None);
            };
            for (&k, g) in b.unknowns.iter().zip(found) {
                let along = Interval::of(g.rate) * Interval::about(0.0, half);
                all[k] = Interval::of(mid.unknowns[k]) + along + g.rest;
                going[k] = g;
            }
        }
        // The solver's own way of going on has to have stayed on the branch that is proved.
        for end in [from, to] {
            let p = self.pose(end)?;
            let near = |(q, held): (&f64, &Interval)| {
                Interval::about(held.mid(), held.off(held.mid()) + 1e-9).holds(*q)
            };
            if !p.unknowns.iter().zip(&all).all(near) {
                return Ok(None);
            }
        }
        let bodies = &self.mechanism().bodies;
        let stance = s.stance(bodies, &all);
        let values = self
            .mechanism()
            .joints
            .iter()
            .enumerate()
            .map(|(k, _)| match s.unknown[k] {
                Some(u) => all[u],
                None => self.closing_values(&mid, k, &stance, &going, half),
            })
            .collect();
        let screws = s.stance(bodies, &mid.unknowns).screws;
        Ok(Some(Span {
            from,
            to,
            mid,
            values,
            going,
            all,
            screws,
            half,
        }))
    }

    /// The equations of `b` among its rows `kept`, how they go with each of its unknowns, and with
    /// the driver, for all that is in `q`. Every slope is for as much as is worth 1 mm.
    #[allow(clippy::type_complexity)]
    pub(crate) fn look(
        &self,
        b: &Block,
        kept: &[usize],
        q: &[Interval],
    ) -> (Vec<Interval>, Vec<Vec<Interval>>, Vec<Interval>) {
        let s = &self.system;
        let n = b.unknowns.len();
        let at = s.stance(&self.mechanism().bodies, q);
        let mut off = Vec::with_capacity(n);
        let mut m = vec![vec![Interval::of(0.0); n]; kept.len()];
        let mut by_driver = vec![Interval::of(0.0); kept.len()];
        for (i, &r) in kept.iter().enumerate() {
            let (c, e) = b.rows[r];
            let c = &s.closures[c];
            let e = &c.equations[e];
            off.push(s.off(&at, c.a, c.b, e));
            for (k, d) in s.slope(&at, c.a, c.b, e) {
                match b.unknowns.iter().position(|&u| u == k) {
                    Some(j) => m[i][j] = d,
                    None => by_driver[i] = d,
                }
            }
        }
        (off, m, by_driver)
    }

    /// The angles or travels of joint `k`, which closes a loop: what it is in the middle, and how it
    /// goes from there with each unknown, wherever in `at` that is.
    fn closing_values(
        &self,
        mid: &Pose,
        k: usize,
        at: &Stance<Interval>,
        going: &[Going],
        half: f64,
    ) -> Interval {
        let s = &self.system;
        let j = &self.mechanism().joints[k];
        let slopes: Vec<(usize, Interval)> = match j.kind {
            Kind::Fixed | Kind::PointOnPlane => return Interval::of(0.0),
            Kind::PinInSlot | Kind::Prismatic | Kind::CamRoller => {
                let (p, q) = (j.on_a.origin, j.on_b.origin);
                let along = |along| Equation::Point { along, p, q };
                let e = match j.kind {
                    Kind::Prismatic => along(j.on_a.z),
                    Kind::PinInSlot => along(j.on_a.x),
                    _ => Equation::Far {
                        x: j.on_a.x,
                        y: j.on_a.y,
                        p,
                        q,
                    },
                };
                // `slope` is for as much of an unknown as is worth 1 mm.
                let own = |(u, d): (usize, Interval)| (u, d * Interval::of(1.0 / s.worth(u)));
                s.slope(at, j.a, j.b, &e).into_iter().map(own).collect()
            }
            // The loop is flat, so the angle goes by the turns on the way round.
            Kind::Revolute => {
                let own = mid.bodies[j.a].vector(j.on_a.z);
                let screws = s.stance(&self.mechanism().bodies, &mid.unknowns).screws;
                let turning = s.carrying(j.a, j.b).into_iter();
                turning
                    .filter(|w| s.angular[w.0])
                    .map(|(u, side)| {
                        let same = Vec3::from_array(screws[u].axis).dot(own).signum();
                        (u, Interval::of(side * same))
                    })
                    .collect()
            }
        };
        let nothing = Interval::of(0.0);
        let (mut rate, mut rest) = (nothing, nothing);
        for (u, d) in slopes {
            rate = rate + d * Interval::of(going[u].rate);
            rest = rest + d * going[u].rest;
        }
        // And the rounding of the middle, which was worked out in plain numbers.
        let middle = Interval::about(mid.joints[k].value, 1e-13 * s.size);
        middle + rate * Interval::about(0.0, half) + rest
    }

    /// How the unknowns of `b` go from the pose `mid` while the driver goes through its piece in
    /// `all`, if that can be proved.
    fn held(&self, b: &Block, mid: &[f64], all: &[Interval]) -> Option<Vec<Going>> {
        let s = &self.system;
        let n = b.unknowns.len();
        let kept = self.kept(b, mid);
        let points: Vec<Interval> = mid.iter().map(|&q| Interval::of(q)).collect();
        let look = |q: &[Interval]| self.look(b, &kept, q);
        let (off, m, _) = look(&points);
        let mut plain = Matrix::new(n, n);
        for i in 0..n {
            for j in 0..n {
                plain[(i, j)] = m[i][j].mid();
            }
        }
        let (inverse, _) = plain.inverse()?;
        // The middle pose while only the driver goes.
        let mut driven = points.clone();
        driven[s.driven] = all[s.driven];
        let by = (all[s.driven] - points[s.driven]) * Interval::of(1.0 / s.worth(s.driven));
        let by = Interval::about(by.mid(), by.off(by.mid()) * (1.0 + 1e-15));
        let (_, _, d) = look(&driven);
        // All below in units worth 1 mm. The unknowns go by `rates` with the driver, by `shift` in
        // all while the others stay as they are, and `start` is what the middle pose is off by.
        let rates: Vec<Interval> = (0..n).map(|i| -times(inverse.row(i), &d)).collect();
        let start: Vec<Interval> = (0..n).map(|i| -times(inverse.row(i), &off)).collect();
        let shift: Vec<Interval> = (0..n).map(|i| start[i] + rates[i] * by).collect();
        // How the box `held` is taken into itself, or not: what is added to `shift` by its size.
        let bent = |held: &[Interval]| -> Vec<Interval> {
            let mut q = driven.clone();
            for (&k, d) in b.unknowns.iter().zip(held) {
                q[k] = points[k] + *d * Interval::of(s.worth(k));
            }
            let (_, m, _) = look(&q);
            (0..n)
                .map(|i| {
                    let mut sum = Interval::of(0.0);
                    for (j, d) in held.iter().enumerate() {
                        let column: Vec<Interval> = m.iter().map(|row| row[j]).collect();
                        let one = Interval::of(f64::from(i == j));
                        sum = sum + (one - times(inverse.row(i), &column)) * *d;
                    }
                    sum
                })
                .collect()
        };
        let image = |held: &[Interval]| -> Vec<Interval> {
            let bent = bent(held);
            shift.iter().zip(bent).map(|(a, b)| *a + b).collect()
        };
        let wider = |d: &Interval| Interval::about(0.0, d.most() * 1.1 + 1e-12);
        let mut held: Vec<Interval> = shift.iter().map(wider).collect();
        for _ in 0..TRIES {
            let next = image(&held);
            if next.iter().any(|d| !d.most().is_finite()) {
                return None;
            }
            if !next.iter().zip(&held).all(|(a, b)| a.inside(*b)) {
                held = next.iter().map(wider).collect();
                continue;
            }
            held = next;
            for _ in 0..DRAWN_IN {
                let next = image(&held);
                held = held.iter().zip(next).map(|(a, b)| a.meet(b)).collect();
            }
            let bent = bent(&held);
            let told = |(i, &k): (usize, &usize)| {
                let mid = rates[i].mid();
                let own = Interval::of(s.worth(k));
                let rate = mid * s.worth(k) / s.worth(s.driven);
                // What the plain product above was rounded by.
                let left = Interval::about(0.0, 1e-15 * mid.abs() * by.most());
                let rest = start[i] + (rates[i] - Interval::of(mid)) * by + left + bent[i];
                Going {
                    rate,
                    rest: rest * own,
                }
            };
            return Some(b.unknowns.iter().enumerate().map(told).collect());
        }
        None
    }

    /// Goes over the driver's way from `from` to `to`, degrees, in pieces that are each proved,
    /// none longer than `longest`. Gives the pieces, and what could not be proved: pieces no longer
    /// than `shortest`, and all that lies past where the way ends. `each` is told how far it has
    /// come and may stop it.
    pub fn cover(
        &self,
        from: f64,
        to: f64,
        [longest, shortest]: [f64; 2],
        mut each: impl FnMut(f64) -> bool,
    ) -> Option<Cover> {
        let (mut good, mut bad): (Vec<Span>, Vec<(f64, f64)>) = (Vec::new(), Vec::new());
        let reach = self.reach().whole;
        let n = ((to - from) / longest).ceil().max(1.0);
        let at = |k: f64| {
            if k == n {
                to
            } else {
                from + (to - from) * (k / n)
            }
        };
        let mut k = 0.0;
        while k < n {
            let mut left = vec![(at(k), at(k + 1.0))];
            while let Some((a, b)) = left.pop() {
                if !each(a) {
                    return None;
                }
                let outside = reach.is_none_or(|(least, most)| b <= least || a >= most);
                let proved = if outside {
                    None
                } else {
                    self.span(a, b).ok().flatten()
                };
                match proved {
                    Some(s) => good.push(s),
                    None if outside || b - a <= shortest => match bad.last_mut() {
                        Some(last) if last.1 == a => last.1 = b,
                        _ => bad.push((a, b)),
                    },
                    _ => {
                        let mid = a + (b - a) / 2.0;
                        left.extend([(mid, b), (a, mid)]);
                    }
                }
            }
            k += 1.0;
        }
        Some(Cover {
            proved: good,
            left: bad,
        })
    }
}

impl Span {
    /// How body `b` moves as seen from body `a`.
    pub fn path(&self, solver: &Solver, a: usize, b: usize) -> Path {
        let ways = solver.system.carrying(a, b);
        // From `b` to where the two ways meet, and from there to `a`.
        let own = |side: f64| ways.iter().filter(move |w| w.1 == side);
        let mut from_a: Vec<&(usize, f64)> = own(-1.0).collect();
        from_a.reverse();
        let step = |&(k, side): &(usize, f64)| {
            let g = &self.going[k];
            let rest = g.rest.most();
            Step {
                rate: side * g.rate,
                rest,
                most: g.rate.abs() * self.half + rest,
                screw: self.screws[k],
            }
        };
        Path {
            steps: own(1.0).chain(from_a).map(step).collect(),
            half: self.half,
        }
    }

    pub fn place(&self, body: usize) -> &Transform {
        &self.mid.bodies[body]
    }

    /// Which way body `b` may go against body `a` at all, in the axes of the world as they stand in
    /// the middle of the span. A joint right between the two says it best, also one that closes a
    /// loop: there it holds to within [`crate::solve::SOLVED_MM`] and not to the last digit.
    pub fn way(&self, solver: &Solver, a: usize, b: usize) -> Way {
        let told = self.path(solver, a, b).way();
        let joints = solver.mechanism().joints.iter();
        let between = joints.filter(|j| (j.a, j.b) == (a, b) || (j.a, j.b) == (b, a));
        // Whether no point leaves its height along `normal` but for what a plane says.
        let level = |normal: Vec3| self.path(solver, a, b).turns_about(normal);
        between.fold(told, |told, j| {
            let f = j.on_a.transformed(self.place(j.a));
            match (j.kind, told) {
                (Kind::Fixed, _) => Way::Still,
                (Kind::Prismatic, Way::Flat { .. } | Way::Free) => Way::Straight { along: f.z },
                (Kind::Revolute, Way::Flat { .. } | Way::Free) => Way::Round {
                    at: f.origin,
                    axis: f.z,
                },
                // Where neither tilts against the plane, one point that keeps its height in it keeps
                // all of the body at its height.
                (Kind::PointOnPlane, Way::Free) if level(f.z) => Way::Flat { normal: f.z },
                _ => told,
            }
        })
    }
}
