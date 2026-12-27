//! The wall of a disc cam that pushes a round roller, its slide going straight out from the shaft.
//!
//! The way of the roller's axis as the cam sees it is worked out from the law, and the wall is what
//! lies a roller's radius inside of it, along the square to that way: R. L. Norton, *Cam Design and
//! Manufacturing Handbook*, 2nd ed., Industrial Press 2009, ch. 7, with the pressure angle and the
//! radius of curvature as there. The two are not to be mixed up: what is cut is the wall.
//!
//! A wall is drawn as arcs that run on into each other, two at a time between places on the exact
//! wall and in its directions there: K. M. Bolton, *Biarc curves*, Computer-Aided Design 7 (1975)
//! 89–92.

use kinematics::cam::{Curve, FLATTEST, Piece};

use crate::law::{Law, Leg, Moved};

type Flat = [f64; 2];

/// Arcs flatter than this are drawn as lines, mm.
const FLAT: f64 = FLATTEST / 4.0;
/// Places of a stretch at which arcs are held against the exact wall.
const TRIED: usize = 24;

/// The sizes a wall is worked out from, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// The least the roller's axis is from the shaft's.
    pub base: f64,
    pub roller: f64,
}

/// The exact wall at one angle, seen from the cam, with the roller along +x at angle 0.
#[derive(Clone, Copy, Debug)]
pub struct Exact {
    pub wall: Flat,
    /// The way along the wall as the angle goes up: clockwise.
    pub along: Flat,
}

fn plus(a: Flat, t: f64, b: Flat) -> Flat {
    [a[0] + t * b[0], a[1] + t * b[1]]
}

fn less(a: Flat, b: Flat) -> Flat {
    plus(a, -1.0, b)
}

fn dot(a: Flat, b: Flat) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn size(a: Flat) -> f64 {
    a[0].hypot(a[1])
}

/// The way to the left of `t`.
fn left(t: Flat) -> Flat {
    [-t[1], t[0]]
}

impl Sizes {
    pub fn at(&self, m: &Moved) -> Exact {
        let (sin, cos) = m.angle.sin_cos();
        let (out, side) = ([cos, -sin], [-sin, -cos]);
        let far = self.base + m.s;
        let pitch = [far * out[0], far * out[1]];
        let fast = plus([m.d * out[0], m.d * out[1]], far, side);
        let along = fast.map(|v| v / size(fast));
        Exact {
            wall: plus(pitch, -self.roller, left(along)),
            along,
        }
    }

    /// The angle between the way the slide goes and the way the wall pushes, radians.
    pub fn pressure(&self, m: &Moved) -> f64 {
        m.d.atan2(self.base + m.s)
    }

    /// How sharply the way of the roller's axis bends, 1/mm: above zero where it bulges out. Where that
    /// is more than one over the roller's radius, the roller cuts under the wall.
    pub fn bend(&self, m: &Moved) -> f64 {
        let far = self.base + m.s;
        let e = far * far + m.d * m.d;
        (e + m.d * m.d - far * m.dd) / (e * e.sqrt())
    }
}

/// One stretch of the wall as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stretch {
    Line { to: Flat },
    Arc { through: Flat, to: Flat },
}

/// A wall as it is drawn.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub start: Flat,
    /// Nothing where the wall is one whole circle about the shaft.
    pub stretches: Vec<Stretch>,
    pub curve: Curve,
    /// The farthest any place of the exact wall that was tried is from it, mm.
    pub off: f64,
    /// The most its direction is off that of the exact wall at those places, radians. The roller is
    /// pushed along the square to what is drawn, so its pressure angle is off by as much.
    pub aslant: f64,
}

/// The digits a coordinate is written with: 1e-10 mm.
pub fn tidy(v: f64) -> f64 {
    (v * 1e10).round() / 1e10 + 0.0
}

fn tidied(p: Flat) -> Flat {
    p.map(tidy)
}

/// The arc from `a`, where it goes along `t`, to `b`; a line where it would be all but straight.
fn arc(a: Flat, t: Flat, b: Flat) -> (Stretch, Option<(Flat, f64)>) {
    let (n, d) = (left(t), less(b, a));
    let (high, long) = (dot(n, d), dot(d, d));
    let radius = long / (2.0 * high);
    if high == 0.0 || radius.abs() > FLAT {
        return (Stretch::Line { to: b }, None);
    }
    let center = plus(a, radius, n);
    // The middle of the arc lies square to the chord, on the side its start goes to.
    let half = plus([0.0, 0.0], 0.5, plus(a, 1.0, b));
    let out = less(half, center);
    let r = radius.abs();
    let through = if size(out) > 1e-9 * r && dot(t, d) > 0.0 {
        plus(center, r / size(out), out)
    } else {
        let s = left(d).map(|v| v / long.sqrt() * -radius.signum());
        plus(center, r, s)
    };
    (Stretch::Arc { through, to: b }, Some((center, r)))
}

/// Two arcs from one place of the wall to another that run on into each other and into both ends.
fn pair(a: &Exact, b: &Exact) -> [(Stretch, Option<(Flat, f64)>); 2] {
    let v = less(b.wall, a.wall);
    let (p, q) = (a.along, b.along);
    let turn = 2.0 * (1.0 - dot(p, q));
    let (b1, c) = (2.0 * dot(v, plus(p, 1.0, q)), dot(v, v));
    // turn·d² + b1·d − c = 0, written so that nothing is lost where `turn` is all but nothing.
    let d = 2.0 * c / (b1 + (b1 * b1 + 4.0 * turn * c).sqrt());
    let middle = plus(plus(a.wall, 1.0, b.wall), d, less(p, q)).map(|v| v / 2.0);
    let (first, _) = arc(a.wall, p, middle);
    let one = arc(a.wall, p, middle);
    // The way it goes at the middle: what the first arc comes in with.
    let chord = less(middle, a.wall);
    let into = plus(
        chord.map(|v| v * 2.0 * dot(chord, p) / dot(chord, chord)),
        -1.0,
        p,
    );
    let into = match first {
        Stretch::Line { .. } => chord.map(|v| v / size(chord)),
        Stretch::Arc { .. } => into,
    };
    [one, arc(middle, into, b.wall)]
}

/// How far places of the exact wall from `u` to `w` of `leg` are from the two arcs between, and how
/// much aslant the arcs are there.
fn off(z: &Sizes, leg: &Leg, u: f64, w: f64) -> [f64; 2] {
    let at = |t: f64| z.at(&leg.at(t));
    let (a, b) = (at(u), at(w));
    let arcs = pair(&a, &b);
    let ends = [a.wall, end(&arcs[0].0), b.wall];
    let mut most = [0.0_f64; 2];
    for k in 1..TRIED {
        let e = at(u + (w - u) * k as f64 / TRIED as f64);
        let p = e.wall;
        let one = |i: usize| {
            let (far, square) = match arcs[i].1 {
                Some((c, r)) => {
                    let d = less(p, c);
                    ((size(d) - r).abs(), d.map(|v| v / size(d)))
                }
                None => {
                    let d = less(ends[i + 1], ends[i]);
                    let n = left(d).map(|v| v / size(d));
                    (dot(less(p, ends[i]), n).abs(), n)
                }
            };
            [far, dot(square, e.along).abs().min(1.0).asin()]
        };
        let (a, b) = (one(0), one(1));
        let nearer = if a[0] <= b[0] { a } else { b };
        most = [0, 1].map(|k| most[k].max(nearer[k]));
    }
    most
}

fn end(s: &Stretch) -> Flat {
    match *s {
        Stretch::Line { to } | Stretch::Arc { to, .. } => to,
    }
}

/// The arcs keep to this part of what they may be off: they are held against the wall at places, not
/// everywhere.
const KEPT: f64 = 0.8;

/// All of a stand that begins at the leg before `k`, round about the shaft through the segments that
/// follow without a move, and in how many arcs it is drawn. `k` goes on to the leg after it.
fn still(law: &Law, k: &mut usize) -> (Leg, usize) {
    let mut whole = law.legs[*k - 1];
    while *k < law.legs.len() && law.legs[*k].is_still() {
        whole.to = law.legs[*k].to;
        *k += 1;
    }
    let parts = ((whole.to - whole.from) / 2.0).ceil().max(1.0) as usize;
    (whole, parts)
}

/// Whether arcs from `u` to `w` would leave a sliver for the end of a leg. Its rest is halved then.
fn is_sliver(u: f64, w: f64) -> bool {
    1.0 - w < 0.3 * (w - u)
}

/// How far from the exact wall one may be that is drawn with stretches ending at `ends`, as nearly as
/// the first two arcs tell that were made as long as they could be. Nothing where there are none, or
/// where `ends` are not on the wall of `law`.
pub fn kept_within(law: &Law, z: &Sizes, ends: &[Flat]) -> Option<f64> {
    let (mut k, mut i) = (0, 0);
    while k < law.legs.len() {
        let leg = law.legs[k];
        k += 1;
        if leg.is_still() {
            i += still(law, &mut k).1;
            continue;
        }
        let mut u = 0.0;
        while 1.0 - u > 1e-9 {
            let w = passes(z, &leg, u, *ends.get(i + 1)?)?;
            i += 2;
            let halved = (w - u - (1.0 - u) / 2.0).abs() < 1e-6;
            if 1.0 - w > 1e-9 && !halved && !is_sliver(u, w) {
                return Some(off(z, &leg, u, w)[0] / KEPT);
            }
            u = w;
        }
    }
    None
}

/// Where after `u` the exact wall of `leg` goes through `there`, if it does.
fn passes(z: &Sizes, leg: &Leg, u: f64, there: Flat) -> Option<f64> {
    let ahead = |w: f64| {
        let e = z.at(&leg.at(w));
        dot(less(there, e.wall), e.along)
    };
    let far = |w: f64| size(less(there, z.at(&leg.at(w)).wall));
    let n = 400;
    let at = |j: usize| u + (1.0 - u) * j as f64 / n as f64;
    let near = (1..=n).min_by(|a, b| far(at(*a)).total_cmp(&far(at(*b))))?;
    let (mut a, mut b) = (at(near - 1), at((near + 1).min(n)));
    for _ in 0..60 {
        let mid = (a + b) / 2.0;
        if ahead(mid) > 0.0 {
            a = mid;
        } else {
            b = mid;
        }
    }
    (far(b) < 1e-7).then_some(b)
}

/// The wall of the cam that does `law`, drawn no farther than `within` from the exact one. Nothing
/// where that takes more than `most` stretches.
pub fn drawn(law: &Law, z: &Sizes, within: f64, most: usize) -> Option<Drawn> {
    let within = KEPT * within;
    if law.stroke == 0.0 {
        let radius = z.base - z.roller;
        let whole = Piece::Arc {
            center: [0.0, 0.0],
            radius,
            start: 0.0,
            sweep: std::f64::consts::TAU,
        };
        return Some(Drawn {
            start: [radius, 0.0],
            stretches: Vec::new(),
            curve: Curve::new(vec![whole]).ok()?,
            off: 0.0,
            aslant: 0.0,
        });
    }
    let start = tidied(z.at(&law.legs[0].at(0.0)).wall);
    let mut stretches: Vec<Stretch> = Vec::new();
    let mut farthest = [0.0_f64; 2];
    let mut k = 0;
    while k < law.legs.len() {
        let leg = law.legs[k];
        k += 1;
        if leg.is_still() {
            let (whole, parts) = still(law, &mut k);
            for i in 0..parts {
                let there = |t: f64| z.at(&whole.at((i as f64 + t) / parts as f64)).wall;
                stretches.push(Stretch::Arc {
                    through: tidied(there(0.5)),
                    to: tidied(there(1.0)),
                });
            }
            continue;
        }
        let mut u = 0.0;
        while u < 1.0 {
            let mut w = 1.0;
            if off(z, &leg, u, w)[0] > within {
                let (mut good, mut bad) = (u, 1.0);
                for _ in 0..24 {
                    let mid = (good + bad) / 2.0;
                    if off(z, &leg, u, mid)[0] > within {
                        bad = mid;
                    } else {
                        good = mid;
                    }
                }
                w = good;
                if is_sliver(u, w) {
                    w = u + (1.0 - u) / 2.0;
                }
            }
            if w <= u || stretches.len() + 2 > most {
                return None;
            }
            let there = off(z, &leg, u, w);
            farthest = [0, 1].map(|k| farthest[k].max(there[k]));
            let (a, b) = (z.at(&leg.at(u)), z.at(&leg.at(w)));
            stretches.extend(pair(&a, &b).map(|s| match s.0 {
                Stretch::Line { to } => Stretch::Line { to: tidied(to) },
                Stretch::Arc { through, to } => Stretch::Arc {
                    through: tidied(through),
                    to: tidied(to),
                },
            }));
            u = w;
        }
    }
    // The turn ends where it began, to the last digit.
    match stretches.last_mut()? {
        Stretch::Line { to } | Stretch::Arc { to, .. } => *to = start,
    }
    if stretches.len() > most {
        return None;
    }
    let curve = Curve::new(pieces(start, &stretches)?).ok()?;
    Some(Drawn {
        start,
        stretches,
        curve,
        off: farthest[0],
        aslant: farthest[1],
    })
}

/// The stretches as whoever reads the drawing makes them out: arcs through three places.
fn pieces(start: Flat, all: &[Stretch]) -> Option<Vec<Piece>> {
    let mut from = start;
    let mut out = Vec::with_capacity(all.len());
    for s in all {
        out.push(match *s {
            Stretch::Line { to } => Piece::Line { a: from, b: to },
            Stretch::Arc { through, to } => {
                let (a, b) = (less(through, from), less(to, from));
                let turn = a[0] * b[1] - a[1] * b[0];
                if turn == 0.0 {
                    return None;
                }
                let (p, q) = (dot(a, a), dot(b, b));
                let c = [
                    (b[1] * p - a[1] * q) / (2.0 * turn),
                    (a[0] * q - b[0] * p) / (2.0 * turn),
                ];
                let center = plus(from, 1.0, c);
                let angle = |v: Flat| {
                    let d = less(v, center);
                    d[1].atan2(d[0])
                };
                let (one, two) = (angle(from), angle(to));
                let sweep = if turn > 0.0 {
                    (two - one).rem_euclid(std::f64::consts::TAU)
                } else {
                    -(one - two).rem_euclid(std::f64::consts::TAU)
                };
                Piece::Arc {
                    center,
                    radius: size(c),
                    start: one,
                    sweep,
                }
            }
        });
        from = end(s);
    }
    Some(out)
}
