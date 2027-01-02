//! How a cam pushes its roller, and how fast a point goes: at one pose, and for every angle of a
//! proved span at once.
//!
//! The pressure angle is the one between the way the roller's axis can go while the shaft stands
//! still and the way the wall pushes it: R. L. Norton, *Cam Design and Manufacturing Handbook*, 2nd
//! ed., Industrial Press 2009, ch. 7. It is geometry. Of forces nothing is said here.
//!
//! What is told of a whole span holds for every solution of the linear equations whose figures lie in
//! the boxes of that span: with Y about the inverse of M in the middle, x = Y·b + (I − Y·M)·x, which
//! bounds x where I − Y·M is less than one: R. E. Moore, R. B. Kearfott and M. J. Cloud,
//! *Introduction to Interval Analysis*, SIAM 2009, chapter 7.

use springrep::math::Vec3;

use crate::cam::Cam;
use crate::enclose::Span;
use crate::linear::Matrix;
use crate::mechanism::{Equation, System};
use crate::num::{Interval, Num};
use crate::solve::{Block, Pose, Solver};

/// How often what is known of a solution is drawn in.
const DRAWN_IN: usize = 3;

/// How a cam pushes its roller in one pose, in the axes of the cam's side of the joint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Push {
    /// The roller's axis, and where it rests on the wall.
    pub center: [f64; 2],
    pub foot: [f64; 2],
    /// The way out of the cam there, a unit vector.
    pub out: [f64; 2],
    /// The way the roller's axis can go while the shaft stands still, off the cam, a unit vector.
    pub way: [f64; 2],
    /// Between the two, degrees.
    pub angle: f64,
    /// Which piece of the wall that is.
    pub piece: usize,
}

/// The equation of a cam and its roller among those that settle a block.
struct Rolls<'a> {
    block: &'a Block,
    /// The rows that settle the block, and which of them it is.
    kept: Vec<usize>,
    row: usize,
    bodies: [usize; 2],
    on: [Vec3; 2],
    p: Vec3,
    q: Vec3,
    cam: &'a Cam,
}

fn plain(m: &[Vec<Interval>]) -> Matrix {
    let mut out = Matrix::new(m.len(), m.len());
    for (i, row) in m.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            out[(i, j)] = v.mid();
        }
    }
    out
}

/// What holds every x with M·x = b, for all M in `m` and b in `by`. `None` where `m` is too wide, or
/// may be singular.
fn solved(m: &[Vec<Interval>], by: &[Interval]) -> Option<Vec<Interval>> {
    let n = by.len();
    let (inverse, _) = plain(m).inverse()?;
    let row = |i: usize, column: &dyn Fn(usize) -> Interval| {
        (0..n).fold(Interval::of(0.0), |sum, k| {
            sum + Interval::of(inverse[(i, k)]) * column(k)
        })
    };
    let start: Vec<Interval> = (0..n).map(|i| row(i, &|k| by[k])).collect();
    let left = |i: usize, j: usize| Interval::of(f64::from(i == j)) - row(i, &|k| m[k][j]);
    let left: Vec<Vec<Interval>> = (0..n)
        .map(|i| (0..n).map(|j| left(i, j)).collect())
        .collect();
    let sum = |r: &Vec<Interval>| r.iter().map(|v| v.most()).sum::<f64>();
    let norm = left.iter().map(sum).fold(0.0, f64::max) * (1.0 + 1e-12);
    let most = start.iter().map(|v| v.most()).fold(0.0, f64::max);
    if !norm.is_finite() || norm >= 0.9 || !most.is_finite() {
        return None;
    }
    let mut x = vec![Interval::about(0.0, most / (1.0 - norm) * (1.0 + 1e-12)); n];
    for _ in 0..DRAWN_IN {
        let next = |i: usize| {
            let turned = left[i].iter().zip(&x);
            let turned = turned.fold(Interval::of(0.0), |s, (a, b)| s + *a * *b);
            (start[i] + turned).meet(x[i])
        };
        x = (0..n).map(next).collect();
    }
    Some(x)
}

fn along(a: [Interval; 2], b: [Interval; 2]) -> Interval {
    a[0] * b[0] + a[1] * b[1]
}

impl Solver {
    fn rolls(&self, joint: usize, mid: &[f64]) -> Option<Rolls<'_>> {
        for block in &self.blocks {
            for (r, &(c, e)) in block.rows.iter().enumerate() {
                let c = &self.system.closures[c];
                let Equation::Roller { x, y, p, q, cam } = &c.equations[e] else {
                    continue;
                };
                if c.joint == joint {
                    let kept = self.kept(block, mid);
                    let row = kept.iter().position(|&k| k == r)?;
                    return Some(Rolls {
                        block,
                        kept,
                        row,
                        bodies: [c.a, c.b],
                        on: [*x, *y],
                        p: *p,
                        q: *q,
                        cam,
                    });
                }
            }
        }
        None
    }

    /// How each unknown of the block goes, for all that is in `q`, by as much as takes the roller 1 mm
    /// off the wall, while the shaft stands still and all other joints hold.
    fn leaving(&self, r: &Rolls, q: &[Interval]) -> Option<Vec<Interval>> {
        let (_, m, _) = self.look(r.block, &r.kept, q);
        let one = |k: usize| Interval::of(f64::from(k == r.row));
        solved(&m, &(0..r.kept.len()).map(one).collect::<Vec<_>>())
    }

    /// The same of the roller's axis on the cam: where it is, and which way it goes.
    fn parting(&self, r: &Rolls, q: &[Interval]) -> Option<([Interval; 2], [Interval; 2])> {
        let s = &self.system;
        let goes = self.leaving(r, q)?;
        let at = s.stance(&self.mechanism().bodies, q);
        let mut way = [Interval::of(0.0); 2];
        for (k, by) in s.shifting(&at, r.bodies, r.on, r.p, r.q) {
            let Some(j) = r.block.unknowns.iter().position(|&u| u == k) else {
                continue;
            };
            let x = goes[j] * Interval::of(s.worth(k));
            way = [way[0] + x * by[0], way[1] + x * by[1]];
        }
        Some((System::seen(&at, r.bodies, r.on, r.p, r.q), way))
    }

    /// How the cam of `joint` pushes its roller in the pose `p`. `None` where the joint is no cam, or
    /// the roller is not free to leave it by the other joints.
    pub fn push(&self, p: &Pose, joint: usize) -> Option<Push> {
        let r = self.rolls(joint, &p.unknowns)?;
        let q: Vec<Interval> = p.unknowns.iter().map(|&v| Interval::of(v)).collect();
        let (center, way) = self.parting(&r, &q)?;
        let (center, way) = (center.map(Interval::mid), way.map(Interval::mid));
        let near = r.cam.wall.nearest(center);
        let long = way[0].hypot(way[1]);
        Some(Push {
            center,
            foot: near.foot,
            out: near.out,
            way: way.map(|v| v / long),
            // To go 1 mm off the wall it has to go 1 / cos of it.
            angle: (1.0 / long).min(1.0).acos().to_degrees(),
            piece: near.piece,
        })
    }

    /// How `point`, of the axes of `body`, goes in the world in the pose `p` for each millimetre the
    /// roller of `joint` is taken off its cam, while the shaft stands still and all other joints hold:
    /// what one cam has a say in, and which way.
    pub fn carried(&self, p: &Pose, joint: usize, body: usize, point: Vec3) -> Option<Vec3> {
        let s = &self.system;
        let r = self.rolls(joint, &p.unknowns)?;
        let q: Vec<Interval> = p.unknowns.iter().map(|&v| Interval::of(v)).collect();
        let goes = self.leaving(&r, &q)?;
        let at = s.stance(&self.mechanism().bodies, &p.unknowns);
        let there = at.bodies[body].point(point);
        let ground = self.mechanism().bodies.iter().position(|b| b.ground)?;
        let mut sum = Vec3::ZERO;
        for (k, side) in s.carrying(ground, body) {
            if let Some(j) = r.block.unknowns.iter().position(|&u| u == k) {
                let by = goes[j].mid() * s.worth(k) * side;
                sum += Vec3::from_array(at.screws[k].of_point(there)) * by;
            }
        }
        Some(sum)
    }

    /// No pressure angle of `joint` is larger anywhere in the span than this, degrees.
    pub fn steepest(&self, s: &Span, joint: usize) -> Option<f64> {
        let r = self.rolls(joint, &s.mid.unknowns)?;
        let (center, way) = self.parting(&r, &s.all)?;
        // `way` goes 1 mm out and tan of the angle aslant. Of two bounds the lesser: by how long it
        // is, and by how much of it goes aslant.
        let long = along(way, way).hi.sqrt().next_up();
        let cos = (1.0 / long).next_down();
        let out = r.cam.wall.over(center).1;
        let aslant = (way[0] * out[1] - way[1] * out[0]).most();
        let by_length = cos.min(1.0).acos();
        let angle = by_length.min(aslant.atan()).to_degrees() + 1e-12;
        (long.is_finite() && cos > 0.0).then_some(angle)
    }

    /// Whether at every angle of the span the roller of `joint` comes to where it is from afar, along
    /// the way it can go while the shaft stands still, before the wall stops it anywhere else. `None`
    /// where that way is not a straight one, or this does not reach.
    pub fn comes_first(&self, s: &Span, joint: usize) -> Option<bool> {
        let r = self.rolls(joint, &s.mid.unknowns)?;
        if r.block.unknowns.iter().any(|&u| self.system.angular[u]) {
            return None;
        }
        let (center, way) = self.parting(&r, &s.all)?;
        r.cam.comes_first(center, way)
    }

    /// How fast `point`, of the axes of `body`, goes in the world at any angle of the span, mm for
    /// each radian of the driver.
    pub fn speeds(&self, s: &Span, body: usize, point: Vec3) -> Option<[Interval; 3]> {
        let system = &self.system;
        let mut rates = vec![Interval::of(0.0); s.all.len()];
        rates[system.driven] = Interval::of(1.0);
        for b in &self.blocks {
            if b.unknowns.is_empty() {
                continue;
            }
            let kept = self.kept(b, &s.mid.unknowns);
            let (_, m, by_driver) = self.look(b, &kept, &s.all);
            let own = Interval::of(1.0 / system.worth(system.driven));
            let by: Vec<Interval> = by_driver.iter().map(|d| -*d * own).collect();
            for (&k, x) in b.unknowns.iter().zip(solved(&m, &by)?) {
                rates[k] = x * Interval::of(system.worth(k));
            }
        }
        let at = system.stance(&self.mechanism().bodies, &s.all);
        let p = at.bodies[body].point(point);
        let ground = self.mechanism().bodies.iter().position(|b| b.ground)?;
        let mut sum = [Interval::of(0.0); 3];
        for (k, side) in system.carrying(ground, body) {
            let by = at.screws[k].of_point(p);
            let rate = rates[k] * Interval::of(side);
            for (sum, by) in sum.iter_mut().zip(by) {
                *sum = *sum + rate * by;
            }
        }
        Some(sum)
    }
}

impl Cam {
    /// Whether a roller that comes against `way` from afar gets to any place in `center`, where it
    /// rests, before the wall stops it. `way` is no shorter than 1 and goes off the wall there.
    /// `None` where it cannot be told.
    fn comes_first(&self, center: [Interval; 2], way: [Interval; 2]) -> Option<bool> {
        let mid = center.map(Interval::mid);
        let wide = center[0].off(mid[0]).hypot(center[1].off(mid[1]));
        let far = self.wall.farthest(mid) + wide + 2.0 * self.radius;
        let place = |t: Interval| [0, 1].map(|k| center[k] + way[k] * t);
        let (mut t, mut step) = (0.0, self.radius / 4.0);
        while t < far {
            let to = (t + step).min(far);
            let (off, out) = self.wall.over(place(Interval::new(t, to)));
            // It is clear of the wall, or goes on getting away from it.
            if off.lo > self.radius || along(out, way).lo > 0.0 {
                t = to;
                step *= 2.0;
                continue;
            }
            step /= 2.0;
            if step < 1e-4 * self.radius {
                // Where it is in the material farther out, it stops before.
                let stuck = |k: usize| {
                    let t = t + self.radius / 64.0 * k as f64;
                    self.wall.over(place(Interval::of(t))).0.hi < self.radius
                };
                let n = ((far - t) / self.radius * 64.0) as usize;
                return (1..=n).any(stuck).then_some(false);
            }
        }
        Some(true)
    }
}
