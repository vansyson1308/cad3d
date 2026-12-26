//! The wall of a disc cam as a closed run of lines and arcs, and how far a place in its plane is from
//! it: at a point, and over a whole box of places at once.
//!
//! A round roller of radius `r` rests on the wall where its centre is `r` away from the cam's
//! material. So the way of the roller's centre is the wall's parallel at `r`, and it is never drawn:
//! only the wall is known here, and the distance does the rest, over arcs of any bend, over corners
//! and from one piece of the wall to the next. See R. L. Norton, *Cam Design and Manufacturing
//! Handbook*, 2nd ed., Industrial Press 2009, ch. 7, for the two curves and the angle between them.
//!
//! The distance from a closed set never changes faster than one goes. Where several of its points are
//! nearest it has a kink, and what stands for its slope there is every mean of the ways out from them:
//! F. H. Clarke, *Optimization and Nonsmooth Analysis*, Wiley 1983, theorem 2.5.6, and theorem 2.3.7,
//! by which such a slope over a box bounds the change in it as a derivative would. That is what a
//! proof over a box needs, and what [`Curve::over`] gives.

use std::f64::consts::{PI, TAU};

use crate::num::{Interval, Num};

/// Two ends of pieces that follow each other are one point within this, mm.
pub const JOIN: f64 = 1e-6;
/// A bend between two pieces of less than this, radians, is none: they run on into each other. Every
/// way out that is told over a box is told wider by as much.
const SMOOTH: f64 = 1e-6;
/// The largest radius an arc may have, mm: a flatter one is as good as straight, and its distances
/// would be rounded by more than they are worth.
pub const FLATTEST: f64 = 1e5;

type Flat = [f64; 2];

/// One piece of a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    Line {
        a: Flat,
        b: Flat,
    },
    /// From the angle `start` through `sweep`, radians, counter-clockwise above zero.
    Arc {
        center: Flat,
        radius: f64,
        start: f64,
        sweep: f64,
    },
}

fn less(a: Flat, b: Flat) -> Flat {
    [a[0] - b[0], a[1] - b[1]]
}

fn size(a: Flat) -> f64 {
    a[0].hypot(a[1])
}

fn cross(a: Flat, b: Flat) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn dot(a: Flat, b: Flat) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn way(angle: f64) -> Flat {
    let (s, c) = angle.sin_cos();
    [c, s]
}

fn angle(v: Flat) -> f64 {
    v[1].atan2(v[0])
}

/// The angle from `from` to `to` the short way round.
fn turn(from: f64, to: f64) -> f64 {
    let d = (to - from).rem_euclid(TAU);
    if d > PI { d - TAU } else { d }
}

impl Piece {
    /// Where it starts and where it ends.
    pub fn ends(&self) -> [Flat; 2] {
        match *self {
            Piece::Line { a, b } => [a, b],
            Piece::Arc {
                center: c,
                radius: r,
                start,
                sweep,
            } => [start, start + sweep].map(|t| {
                let u = way(t);
                [c[0] + r * u[0], c[1] + r * u[1]]
            }),
        }
    }

    /// The angle of the way out of the material where it starts and where it ends, the material
    /// being on its left.
    pub fn out(&self) -> [f64; 2] {
        match *self {
            Piece::Line { a, b } => {
                let d = less(b, a);
                [angle([d[1], -d[0]]); 2]
            }
            Piece::Arc { start, sweep, .. } => {
                let back = if sweep > 0.0 { 0.0 } else { PI };
                [start + back, start + sweep + back]
            }
        }
    }

    pub fn length(&self) -> f64 {
        match *self {
            Piece::Line { a, b } => size(less(b, a)),
            Piece::Arc { radius, sweep, .. } => radius * sweep.abs(),
        }
    }

    /// The radius it is bent by: above zero where the wall bulges out, below where it is hollow,
    /// nothing where it is straight.
    pub fn bend(&self) -> Option<f64> {
        match *self {
            Piece::Line { .. } => None,
            Piece::Arc { radius, sweep, .. } => Some(radius * sweep.signum()),
        }
    }

    /// The same the other way round.
    fn back(self) -> Piece {
        match self {
            Piece::Line { a, b } => Piece::Line { a: b, b: a },
            Piece::Arc {
                center,
                radius,
                start,
                sweep,
            } => Piece::Arc {
                center,
                radius,
                start: start + sweep,
                sweep: -sweep,
            },
        }
    }

    /// Twice the signed area between it and the origin, by Green's theorem.
    fn area2(&self) -> f64 {
        match *self {
            Piece::Line { a, b } => cross(a, b),
            Piece::Arc {
                center: c,
                radius: r,
                start: s,
                sweep,
            } => {
                let e = s + sweep;
                r * r * sweep + r * (c[0] * (e.sin() - s.sin()) - c[1] * (e.cos() - s.cos()))
            }
        }
    }

    /// The point of it that lies nearest `p`, how far that is, and whether it is between its ends
    /// (0), its start (−1) or its end (1).
    fn foot(&self, p: Flat) -> (f64, Flat, i8) {
        let end = || {
            let [a, b] = self.ends();
            let (x, y) = (size(less(p, a)), size(less(p, b)));
            if x <= y { (x, a, -1) } else { (y, b, 1) }
        };
        match *self {
            Piece::Line { a, b } => {
                let d = less(b, a);
                let t = dot(less(p, a), d) / dot(d, d);
                if t <= 0.0 {
                    (size(less(p, a)), a, -1)
                } else if t >= 1.0 {
                    (size(less(p, b)), b, 1)
                } else {
                    let at = [a[0] + d[0] * t, a[1] + d[1] * t];
                    (cross(d, less(p, a)).abs() / size(d), at, 0)
                }
            }
            Piece::Arc {
                center: c,
                radius: r,
                start,
                sweep,
            } => {
                let d = less(p, c);
                let far = size(d);
                if far > 0.0 && along(angle(d), start, sweep).is_some() {
                    let at = [c[0] + d[0] / far * r, c[1] + d[1] / far * r];
                    ((far - r).abs(), at, 0)
                } else {
                    end()
                }
            }
        }
    }

    /// No point of it is nearer to `p` than this.
    fn at_least(&self, p: Flat) -> f64 {
        match *self {
            Piece::Line { .. } => 0.0,
            Piece::Arc { center, radius, .. } => (size(less(p, center)) - radius).abs(),
        }
    }
}

/// How far along the arc from `start` through `sweep` the angle `t` is, radians, if it is on it.
fn along(t: f64, start: f64, sweep: f64) -> Option<f64> {
    let gone = ((t - start) * sweep.signum()).rem_euclid(TAU);
    (gone <= sweep.abs()).then_some(gone)
}

/// What is wrong with a run of pieces that is to be a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// It has no pieces, or one that is no longer than [`JOIN`] or not a number.
    Empty,
    /// Piece `after` does not begin where the one before ends.
    Open { after: usize, gap: f64 },
    /// It goes round nothing.
    NoRoom,
    /// An arc is flatter than [`FLATTEST`].
    TooFlat { piece: usize },
}

/// Where the wall is nearest a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    /// How far the place is from the material, below zero inside it, mm.
    pub off: f64,
    /// The way out of the material there, a unit vector: that in which `off` grows by as much as one
    /// goes.
    pub out: [f64; 2],
    pub foot: [f64; 2],
    pub piece: usize,
}

/// A closed wall round material, run through with the material on the left.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pieces: Vec<Piece>,
    /// Per piece, its ends, so that they are not worked out over and over.
    ends: Vec<[Flat; 2]>,
    out: Vec<[f64; 2]>,
    /// No figure a distance is worked out from is larger, mm.
    size: f64,
}

/// A roller on a wall.
#[derive(Clone, Debug, PartialEq)]
pub struct Cam {
    pub wall: Curve,
    /// Of the roller.
    pub radius: f64,
}

impl Curve {
    /// The wall made of `pieces`, whichever way they go round.
    pub fn new(mut pieces: Vec<Piece>) -> Result<Curve, Fault> {
        let numbers =
            |p: &Piece| p.length().is_finite() && p.ends().iter().flatten().all(|v| v.is_finite());
        if pieces.is_empty() || !pieces.iter().all(|p| numbers(p) && p.length() > JOIN) {
            return Err(Fault::Empty);
        }
        let flat = |p: &Piece| matches!(p, Piece::Arc { radius, .. } if *radius > FLATTEST);
        if let Some(piece) = pieces.iter().position(flat) {
            return Err(Fault::TooFlat { piece });
        }
        for k in 0..pieces.len() {
            let next = pieces[(k + 1) % pieces.len()].ends()[0];
            let gap = size(less(next, pieces[k].ends()[1]));
            if gap > JOIN {
                return Err(Fault::Open { after: k, gap });
            }
        }
        let area: f64 = pieces.iter().map(Piece::area2).sum();
        if area.abs() <= JOIN {
            return Err(Fault::NoRoom);
        }
        if area < 0.0 {
            pieces = pieces.into_iter().rev().map(Piece::back).collect();
        }
        let size = |p: &Piece| match *p {
            Piece::Line { a, b } => size(a).max(size(b)),
            Piece::Arc { center, radius, .. } => size(center) + radius,
        };
        Ok(Curve {
            ends: pieces.iter().map(Piece::ends).collect(),
            out: pieces.iter().map(Piece::out).collect(),
            size: pieces.iter().map(size).fold(1.0, f64::max),
            pieces,
        })
    }

    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    pub fn area(&self) -> f64 {
        self.pieces.iter().map(Piece::area2).sum::<f64>() / 2.0
    }

    /// By how much the wall turns to the left from piece `k` − 1 to piece `k`, radians.
    pub fn corner(&self, k: usize) -> f64 {
        let before = (k + self.pieces.len() - 1) % self.pieces.len();
        turn(self.out[before][1], self.out[k][0])
    }

    /// The piece that meets piece `k` at its start, or its end, as `side` says.
    fn beside(&self, k: usize, side: i8) -> usize {
        let n = self.pieces.len();
        if side < 0 {
            (k + n - 1) % n
        } else {
            (k + 1) % n
        }
    }

    /// The angles of the ways out that meet at an end of piece `k`, that of the piece before first.
    fn meeting(&self, k: usize, side: i8) -> [f64; 2] {
        let o = self.beside(k, side);
        if side < 0 {
            [self.out[o][1], self.out[k][0]]
        } else {
            [self.out[k][1], self.out[o][0]]
        }
    }

    /// The place on the wall that is nearest `p`.
    pub fn nearest(&self, p: [f64; 2]) -> Nearest {
        let mut best = (f64::INFINITY, [0.0; 2], 0, 0);
        for (k, piece) in self.pieces.iter().enumerate() {
            if piece.at_least(p) >= best.0 {
                continue;
            }
            let (far, foot, side) = piece.foot(p);
            if far < best.0 {
                best = (far, foot, side, k);
            }
        }
        let (far, foot, side, k) = best;
        let there = less(p, foot);
        // The way out right where the foot is; at a corner that in the middle between the two.
        let out = if side == 0 {
            match self.pieces[k] {
                Piece::Line { .. } => way(self.out[k][0]),
                Piece::Arc { center, sweep, .. } => {
                    let d = less(foot, center);
                    let long = size(d) * sweep.signum();
                    [d[0] / long, d[1] / long]
                }
            }
        } else {
            let [a, b] = self.meeting(k, side);
            way(a + turn(a, b) / 2.0)
        };
        let outside = dot(there, out) >= 0.0;
        let off = if outside { far } else { -far };
        let out = if side == 0 || far <= JOIN {
            out
        } else {
            [there[0] / off, there[1] / off]
        };
        Nearest {
            off,
            out,
            foot,
            piece: k,
        }
    }

    /// What a distance from `p` may be rounded by.
    fn rounding(&self, p: Flat) -> f64 {
        64.0 * f64::EPSILON * (self.size + size(p))
    }

    /// For all places in a box at once: how far each is from the material, and every way out there is
    /// from the points nearest to any of them, with all that lies between those.
    pub fn over(&self, p: [Interval; 2]) -> (Interval, [Interval; 2]) {
        let mid = p.map(Interval::mid);
        let reach = p[0].off(mid[0]).hypot(p[1].off(mid[1])).next_up();
        let at = self.nearest(mid);
        let rounding = self.rounding(mid);
        let whole = Interval::about(at.off, reach + rounding);
        let any = Interval::new(-1.0, 1.0);
        let far = at.off.abs();
        if !reach.is_finite() || far <= 2.0 * (reach + rounding) {
            return (whole, [any; 2]);
        }
        let outside = at.off > 0.0;
        let about = angle(at.out);
        // Nearest to some place in the box can only be a piece that is this near to the middle.
        let near = far + 2.0 * (reach + rounding);
        let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
        let mut take = |from: f64, to: f64| {
            // Both from the middle's own way, which none is far from.
            let a = turn(about, from);
            (lo, hi) = (lo.min(a), hi.max(a + (to - from)));
        };
        // How far the way from `q` to a place in the box may turn from that to the middle.
        let fan = |q: Flat| {
            let d = size(less(mid, q));
            let s = (reach + rounding) / d;
            if s < 0.5 { Some(s.asin()) } else { None }
        };
        for (k, piece) in self.pieces.iter().enumerate() {
            if piece.at_least(mid) > near || piece.foot(mid).0 > near {
                continue;
            }
            match *piece {
                Piece::Line { a, b } => {
                    let d = less(b, a);
                    let long = size(d);
                    let t = dot(less(mid, a), d) / long;
                    if t > -2.0 * reach && t < long + 2.0 * reach {
                        take(self.out[k][0], self.out[k][0]);
                    }
                }
                Piece::Arc {
                    center,
                    start,
                    sweep,
                    ..
                } => {
                    let Some(fan) = fan(center) else {
                        return (whole, [any; 2]);
                    };
                    let to = angle(less(mid, center));
                    let back = if sweep > 0.0 { 0.0 } else { PI };
                    let (from, long) = if sweep > 0.0 {
                        (start, sweep)
                    } else {
                        (start + sweep, -sweep)
                    };
                    // What of the arc lies in the fan, told from its middle.
                    let half = long / 2.0;
                    let off = turn(from + half, to);
                    let (x, y) = ((off - fan).max(-half), (off + fan).min(half));
                    if long >= TAU - SMOOTH {
                        take(to - fan + back, to + fan + back);
                    } else if x <= y + SMOOTH {
                        let from = from + half + back;
                        take(from + x.min(y), from + x.max(y));
                    } else if half + fan > PI {
                        // Round the back of an arc of more than half a turn.
                        return (whole, [any; 2]);
                    }
                }
            }
            for (side, v) in [(-1, self.ends[k][0]), (1, self.ends[k][1])] {
                if size(less(mid, v)) > near {
                    continue;
                }
                let Some(fan) = fan(v) else {
                    return (whole, [any; 2]);
                };
                let [a, b] = self.meeting(k, side);
                let bend = turn(a, b);
                // A corner is nearest to what lies outside where it sticks out, and to what lies
                // inside where it is hollow.
                if bend.abs() > SMOOTH && (bend > 0.0) != outside {
                    continue;
                }
                let d = less(mid, v);
                let to = angle(if outside { d } else { [-d[0], -d[1]] });
                let half = bend.abs() / 2.0;
                let off = turn(a + bend / 2.0, to);
                let (x, y) = ((off - fan).max(-half), (off + fan).min(half));
                if x <= y + SMOOTH {
                    let from = a + bend / 2.0;
                    take(from + x.min(y), from + x.max(y));
                }
            }
        }
        if hi - lo >= PI {
            return (whole, [any; 2]);
        }
        let ways = Interval {
            lo: about + lo - 2.0 * SMOOTH,
            hi: about + hi + 2.0 * SMOOTH,
        };
        let (s, c) = Num::sin_cos(ways);
        let from = |k: usize| p[k] - Interval::of(mid[k]);
        let off = Interval::about(at.off, rounding) + c * from(0) + s * from(1);
        (off.meet(whole), [c, s])
    }

    /// Every place on the line through `from` along `along`, by how far along it is, mm, where a
    /// roller of `radius` rests on the wall with nothing of it in the material.
    pub fn stops(&self, from: [f64; 2], along: [f64; 2], radius: f64) -> Vec<f64> {
        let long = size(along);
        let u = [along[0] / long, along[1] / long];
        let mut all = Vec::new();
        let mut round = |c: Flat, r: f64| {
            let d = less(from, c);
            let (b, e) = (dot(d, u), dot(d, d) - r * r);
            let room = b * b - e;
            if r > 0.0 && room >= 0.0 {
                all.extend([-b - room.sqrt(), -b + room.sqrt()]);
            }
        };
        for (k, piece) in self.pieces.iter().enumerate() {
            round(self.ends[k][0], radius);
            if let Piece::Arc {
                center,
                radius: r,
                sweep,
                ..
            } = *piece
            {
                round(center, r + radius * sweep.signum());
            }
        }
        for (k, piece) in self.pieces.iter().enumerate() {
            if let Piece::Line { a, .. } = *piece {
                let n = way(self.out[k][0]);
                let fast = dot(u, n);
                if fast.abs() > 1e-12 {
                    all.push((radius - dot(less(from, a), n)) / fast);
                }
            }
        }
        let rests = |t: &f64| {
            let p = [from[0] + u[0] * t, from[1] + u[1] * t];
            (self.nearest(p).off - radius).abs() <= JOIN
        };
        all.retain(rests);
        all.sort_by(f64::total_cmp);
        all.dedup_by(|b, a| *b - *a <= 10.0 * JOIN);
        all
    }

    /// The farthest any of the wall is from `p`.
    pub fn farthest(&self, p: [f64; 2]) -> f64 {
        let one = |(k, piece): (usize, &Piece)| {
            let ends = self.ends[k].map(|e| size(less(e, p)));
            let most = ends[0].max(ends[1]);
            match *piece {
                Piece::Arc {
                    center,
                    radius,
                    start,
                    sweep,
                } => {
                    let d = less(center, p);
                    let on = size(d) == 0.0 || along(angle(d), start, sweep).is_some();
                    if on { most.max(size(d) + radius) } else { most }
                }
                Piece::Line { .. } => most,
            }
        };
        self.pieces.iter().enumerate().map(one).fold(0.0, f64::max)
    }
}

/// How far `p` is from the origin, and the way it lies in.
pub(crate) fn far_over(p: [Interval; 2]) -> (Interval, [Interval; 2]) {
    let mid = p.map(Interval::mid);
    let reach = p[0].off(mid[0]).hypot(p[1].off(mid[1])).next_up();
    let far = size(mid);
    let rounding = 8.0 * f64::EPSILON * far;
    let whole = Interval::about(far, reach + rounding);
    let s = (reach + rounding) / far;
    if s.is_nan() || s >= 0.5 {
        return (whole, [Interval::new(-1.0, 1.0); 2]);
    }
    let (sin, cos) = Num::sin_cos(Interval::about(angle(mid), s.asin() + 1e-15));
    let from = |k: usize| p[k] - Interval::of(mid[k]);
    let off = Interval::about(far, rounding) + cos * from(0) + sin * from(1);
    (off.meet(whole), [cos, sin])
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Spread(f64);

    impl Spread {
        fn next(&mut self) -> f64 {
            self.0 = (self.0 + 0.618_033_988_749_894_9).fract();
            self.0
        }

        fn between(&mut self, a: f64, b: f64) -> f64 {
            a + (b - a) * self.next()
        }
    }

    fn circle(x: f64, y: f64, r: f64) -> Curve {
        Curve::new(vec![Piece::Arc {
            center: [x, y],
            radius: r,
            start: 0.7,
            sweep: TAU,
        }])
        .unwrap()
    }

    /// Two rounds of radii `a` and `b` with their centres `d` apart and the straight flanks that
    /// touch both.
    fn belt(a: f64, b: f64, d: f64) -> Curve {
        // The way out of either flank is square to it: its cosine with the line of centres.
        let t = ((a - b) / d).acos();
        let on = |x: f64, r: f64, t: f64| [x + r * t.cos(), r * t.sin()];
        Curve::new(vec![
            Piece::Arc {
                center: [0.0, 0.0],
                radius: a,
                start: t,
                sweep: TAU - 2.0 * t,
            },
            Piece::Line {
                a: on(0.0, a, -t),
                b: on(d, b, -t),
            },
            Piece::Arc {
                center: [d, 0.0],
                radius: b,
                start: -t,
                sweep: 2.0 * t,
            },
            Piece::Line {
                a: on(d, b, t),
                b: on(0.0, a, t),
            },
        ])
        .unwrap()
    }

    /// A square of side 20 with a round bite of radius 6 out of its right side.
    fn bitten() -> Curve {
        let half = PI / 2.0;
        Curve::new(vec![
            Piece::Line {
                a: [-10.0, -10.0],
                b: [10.0, -10.0],
            },
            Piece::Line {
                a: [10.0, -10.0],
                b: [10.0, -6.0],
            },
            Piece::Arc {
                center: [10.0, 0.0],
                radius: 6.0,
                start: -half,
                sweep: -PI,
            },
            Piece::Line {
                a: [10.0, 6.0],
                b: [10.0, 10.0],
            },
            Piece::Line {
                a: [10.0, 10.0],
                b: [-10.0, 10.0],
            },
            Piece::Line {
                a: [-10.0, 10.0],
                b: [-10.0, -10.0],
            },
        ])
        .unwrap()
    }

    #[test]
    fn distances_are_those_of_the_drawing_board() {
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} {b}");
        let c = circle(3.0, -4.0, 5.0);
        near(c.nearest([3.0, 8.0]).off, 7.0);
        near(c.nearest([4.0, -4.0]).off, -4.0);
        near(c.farthest([0.0, 0.0]), 10.0);
        near(c.area(), PI * 25.0);
        let b = bitten();
        // Area of a square less half a disc.
        near(b.area(), 400.0 - PI * 18.0);
        let outside = b.nearest([13.0, 9.0]);
        near(outside.off, 3.0);
        assert_eq!(outside.out, [1.0, 0.0]);
        // In the bite the way out points to its centre, and off its mouth's corner straight away.
        let within = b.nearest([7.0, 0.0]);
        near(within.off, 3.0);
        near(within.out[0], 1.0);
        let corner = b.nearest([13.0, -14.0]);
        near(corner.off, 5.0);
        near(corner.out[0], 0.6);
        near(corner.out[1], -0.8);
        // In the material behind the bite, and behind its corner.
        near(b.nearest([2.0, 0.0]).off, -2.0);
        // Run the other way round it is the same wall.
        let back: Vec<Piece> = b.pieces().iter().rev().map(|p| p.back()).collect();
        let back = Curve::new(back).unwrap();
        near(back.nearest([7.0, 0.0]).off, 3.0);
        near(back.area(), b.area());
    }

    #[test]
    fn what_is_said_of_a_box_holds_at_every_place_in_it() {
        let mut r = Spread(0.3);
        for (name, c) in [
            ("circle", circle(3.0, -4.0, 5.0)),
            ("belt", belt(12.0, 4.0, 15.0)),
            ("bitten", bitten()),
        ] {
            let mut tight = 0;
            for _ in 0..20_000 {
                let mid = [r.between(-25.0, 30.0), r.between(-25.0, 25.0)];
                let wide = [1e-9, 1e-3, 0.05, 0.5][(r.next() * 4.0) as usize];
                let half = [wide * r.next(), wide * r.next()];
                let p = [0, 1].map(|k| Interval::about(mid[k], half[k]));
                let (off, out) = c.over(p);
                tight += usize::from(out[0].hi - out[0].lo < 0.5);
                for _ in 0..8 {
                    let q = [0, 1].map(|k| r.between(p[k].lo, p[k].hi));
                    let n = c.nearest(q);
                    assert!(
                        off.lo <= n.off && n.off <= off.hi,
                        "{name} at {q:?}: {n:?} is not in {off:?}"
                    );
                    let slack = |i: Interval| Interval::about(i.mid(), i.off(i.mid()) + 1e-12);
                    assert!(
                        slack(out[0]).holds(n.out[0]) && slack(out[1]).holds(n.out[1]),
                        "{name} at {q:?}: {n:?} is not in {out:?}"
                    );
                }
            }
            assert!(tight > 14_000, "{name}: {tight}");
        }
    }

    #[test]
    fn a_smooth_wall_is_known_as_sharply_over_a_box_as_a_circle_is() {
        // Beside the place where an arc runs on into a flank, the ways out are no more than the
        // bend over the box, and no corner is made of the seam.
        let c = belt(12.0, 4.0, 15.0);
        let t = (8.0_f64 / 15.0).acos();
        let seam = [17.0 * t.cos(), 17.0 * t.sin()];
        let p = seam.map(|v| Interval::about(v, 0.05));
        let (off, out) = c.over(p);
        assert!(out.iter().all(|w| w.hi - w.lo < 0.01), "{out:?}");
        assert!(off.lo > 4.9 && off.hi < 5.1, "{off:?}");
    }

    #[test]
    fn a_roller_stops_where_the_drawing_says() {
        let near = |a: &[f64], b: &[f64]| {
            assert_eq!(a.len(), b.len(), "{a:?} {b:?}");
            assert!(
                a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9),
                "{a:?} {b:?}"
            );
        };
        let c = circle(3.0, 0.0, 5.0);
        near(&c.stops([0.0, 0.0], [2.0, 0.0], 2.0), &[-4.0, 10.0]);
        // A roller of 4 into a bite of 6 rests on its floor and nowhere else on that side; one of 7
        // spans it and rests on both corners: 10 + sqrt(49 - 36).
        let b = bitten();
        near(&b.stops([0.0, 0.0], [1.0, 0.0], 4.0), &[-14.0, 8.0]);
        near(
            &b.stops([0.0, 0.0], [1.0, 0.0], 7.0),
            &[-17.0, 10.0 + 13f64.sqrt()],
        );
        near(&b.stops([0.0, 30.0], [1.0, 0.0], 7.0), &[]);
    }

    #[test]
    fn no_wall_is_made_of_what_does_not_close() {
        let line = |a, b| Piece::Line { a, b };
        let corner = vec![line([0.0, 0.0], [1.0, 0.0]), line([1.0, 0.0], [0.0, 1.0])];
        assert!(matches!(
            Curve::new(corner),
            Err(Fault::Open { after: 1, .. })
        ));
        let there = vec![line([0.0, 0.0], [1.0, 0.0]), line([1.0, 0.0], [0.0, 0.0])];
        assert_eq!(Curve::new(there), Err(Fault::NoRoom));
        assert_eq!(Curve::new(Vec::new()), Err(Fault::Empty));
        let flat = Piece::Arc {
            center: [0.0, 0.0],
            radius: 1e6,
            start: 0.0,
            sweep: TAU,
        };
        assert_eq!(Curve::new(vec![flat]), Err(Fault::TooFlat { piece: 0 }));
    }
}
