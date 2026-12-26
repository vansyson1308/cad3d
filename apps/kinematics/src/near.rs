//! How near two solids come over a whole span of a mechanism's way, from their skins.
//!
//! The first body is taken to stand still. A point `q` of the second then goes, as the driver goes
//! by `t` either way from the middle of the span, to `q + t·v(q) + r`, where `v` is the speed of the
//! middle and `r` is no longer than what [`Path::stray`] says. The first two parts take a triangle to
//! a triangle. So for any fixed direction `u` the height of the lowest corner over the highest corner
//! of a triangle of the first body is a least of straight lines in `t`: over the span it is lowest at
//! one of the two ends. What it is there, less what the surfaces bulge beyond their triangles along
//! `u` and less `r`, is a distance the two pieces of surface keep at every angle of the span. Any `u`
//! will do, so how it is found need not be exact.
//!
//! The same goes with the second body standing still and `u` fixed to it. Which of the two is the
//! better one depends on the pieces: a long flat side that turns takes its far ends a long way, and
//! seen from it the small piece that slides along it hardly comes nearer.
//!
//! The error of this falls with the square of the span's length, and with the length itself only
//! where the two really come nearer. Going from interval to interval by a bound on the movement is
//! conservative advancement, B. Mirtich, *Impulse-based Dynamic Simulation of Rigid Body Systems*,
//! PhD thesis, Berkeley 1996; doing so on trees of boxes with a direction, M. Tang, Y. J. Kim and
//! D. Manocha, "C2A: Controlled conservative advancement for continuous collision detection of
//! polygonal models", ICRA 2009; and with a Taylor polynomial of the movement and a bound on its rest,
//! X. Zhang, S. Redon, M. Lee and Y. J. Kim, "Continuous collision detection for articulated models
//! using Taylor models and temporal culling", SIGGRAPH 2007.
//!
//! Some of how two pieces lie to each other never changes at all: their heights where all goes in
//! planes, all that lies across the line where one body slides along it, and height and distance from
//! the axis where one turns about it. Pieces those keep apart are apart at every angle at once. Pieces
//! that by those only touch, or one of which lies in a surface that slides in itself, can touch but
//! never make the two solids share anything: see [`Look::skims`].

use springrep::math::{Transform, Vec3};

use crate::enclose::{Path, Way};
use crate::skin::{Leaf, Node, Skin, way_told_in};

/// Taken off every distance that is told: for what plain numbers round by, and for a pose that holds
/// its joints to within [`crate::solve::SOLVED_MM`].
pub const PAD: f64 = 1e-8;
/// So many pairs of triangles that are not apart are enough to know that a span is too long.
const ENOUGH: usize = 16;
/// How often a pair of triangles is cut up at most to tell what of it lies in a contact.
const CUTS: usize = 20_000;

/// How the second body goes over a span, in the axes of the first.
#[derive(Clone, Debug)]
pub(crate) struct Motion {
    /// From the second body's axes to the first's, in the middle of the span.
    pub to: Transform,
    path: Path,
    /// How the first goes as seen from the second, in the same axes.
    back: Path,
    way: Way,
    speed: Vec3,
    turn: Vec3,
    half: f64,
    /// How far the second body may leave `way` at most, mm: something where a joint that closes a
    /// loop says which way it is.
    slip: f64,
}

impl Motion {
    /// Of `paths` the first is that of the second body as seen from the first, the other the other
    /// way round.
    pub fn new(paths: [&Path; 2], way: &Way, slip: f64, a: &Transform, b: &Transform) -> Motion {
        let own = a.inverse();
        let [path, back] = paths.map(|p| p.told_in(&own));
        let (speed, turn) = path.speed();
        Motion {
            to: b.then(&own),
            way: way_told_in(way, &own),
            speed,
            turn,
            half: path.half(),
            slip,
            path,
            back,
        }
    }

    /// Two bodies that stand as they do for ever.
    pub fn none(a: &Transform, b: &Transform) -> Motion {
        Motion {
            to: b.then(&a.inverse()),
            path: Path::none(),
            back: Path::none(),
            way: Way::Still,
            speed: Vec3::ZERO,
            turn: Vec3::ZERO,
            half: 0.0,
            slip: 0.0,
        }
    }

    pub fn way(&self) -> &Way {
        &self.way
    }

    /// The same bodies where they stand in the middle, not moving.
    pub fn stopped(&self) -> Motion {
        Motion {
            speed: Vec3::ZERO,
            turn: Vec3::ZERO,
            half: 0.0,
            ..self.clone()
        }
    }

    fn velocity(&self, p: Vec3) -> Vec3 {
        self.speed + self.turn.cross(p)
    }

    /// How far a point of the second body, or, `back`, of the first as seen from the second, within
    /// `radius` of `centre` strays at most from where its speed takes it.
    fn stray(&self, back: bool, centre: Vec3, radius: f64) -> f64 {
        let path = if back { &self.back } else { &self.path };
        if self.half == 0.0 {
            0.0
        } else {
            path.stray(centre, radius)
        }
    }

    /// How much of a straying can be along the unit `u`.
    fn share(&self, u: Vec3) -> f64 {
        let across = |n: Vec3| (1.0 - u.dot(n).powi(2)).max(0.0).sqrt();
        match self.way {
            Way::Still => 0.0,
            Way::Straight { along } => u.dot(along).abs(),
            Way::Flat { normal } => across(normal),
            Way::Round { axis, .. } => across(axis),
            Way::Free => 1.0,
        }
    }

    /// `u` of the first body's axes in the second's.
    fn turned_back(&self, u: Vec3) -> Vec3 {
        let r = &self.to.r;
        let one = |j: usize| r[0][j] * u.x + r[1][j] * u.y + r[2][j] * u.z;
        Vec3::new(one(0), one(1), one(2))
    }
}

/// What of a place in space a way of moving leaves as it is: up to two numbers.
#[derive(Clone, Copy, Debug)]
enum Lens {
    None,
    /// The height along the first, and, where there is a second, along that.
    Heights([Option<(Vec3, f64)>; 2]),
    /// The height along the axis and the distance from it.
    Round {
        at: Vec3,
        axis: Vec3,
    },
}

impl Lens {
    fn of(way: &Way) -> Lens {
        match *way {
            Way::Free | Way::Still => Lens::None,
            Way::Flat { normal } => Lens::Heights([Some((normal, 0.0)), None]),
            Way::Round { at, axis } => Lens::Round { at, axis },
            Way::Straight { along } => {
                // Along the body's own axes as far as may be: its flat faces mostly lie so.
                let own = [Vec3::X, Vec3::Y, Vec3::Z];
                let k = (0..3)
                    .min_by(|&i, &j| {
                        let far = |k: usize| own[k].dot(along).abs();
                        far(i).total_cmp(&far(j)).then(i.cmp(&j))
                    })
                    .expect("there are three");
                let first = (own[k] - along * own[k].dot(along)).unit_or_zero();
                let second = along.cross(first);
                Lens::Heights([Some((first, 0.0)), Some((second, 0.0))])
            }
        }
    }

    /// The same lens for points told in axes that `to` takes to the present ones.
    fn before(&self, to: &Transform) -> Lens {
        let back = to.inverse();
        match *self {
            Lens::None => Lens::None,
            Lens::Heights(all) => Lens::Heights(all.map(|one| {
                let (u, more) = one?;
                Some((back.vector(u), more + to.t.dot(u)))
            })),
            Lens::Round { at, axis } => Lens::Round {
                at: back.point(at),
                axis: back.vector(axis),
            },
        }
    }

    /// Least and most of both numbers over the surface `l` stands for.
    fn range(&self, l: &Leaf) -> [f64; 4] {
        let along = |u: Vec3, more: f64| {
            let at = l.corners.map(|c| c.dot(u) + more);
            let lo = at[0].min(at[1]).min(at[2]) - l.reach(-u);
            (lo, at[0].max(at[1]).max(at[2]) + l.reach(u))
        };
        let all = (f64::NEG_INFINITY, f64::INFINITY);
        let (a, b) = match *self {
            Lens::None => (all, all),
            Lens::Heights([x, y]) => {
                let one = |h: Option<(Vec3, f64)>| h.map_or(all, |(u, more)| along(u, more));
                (one(x), one(y))
            }
            Lens::Round { at, axis } => {
                let x = axis.any_perpendicular();
                let y = axis.cross(x);
                let flat = l.corners.map(|c| [(c - at).dot(x), (c - at).dot(y)]);
                let far = flat.map(|p| p[0].hypot(p[1]));
                let most = far[0].max(far[1]).max(far[2]) + l.most();
                let least = (to_origin(flat) - l.most()).max(0.0);
                (along(axis, -at.dot(axis)), (least, most))
            }
        };
        [a.0, a.1, b.0, b.1]
    }
}

/// How far the origin is from a triangle in the plane.
fn to_origin(p: [[f64; 2]; 3]) -> f64 {
    let side = |i: usize| {
        let (a, b) = (p[i], p[(i + 1) % 3]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = d[0] * d[0] + d[1] * d[1];
        let t = if long > 0.0 {
            (-(a[0] * d[0] + a[1] * d[1]) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let far = (a[0] + d[0] * t).hypot(a[1] + d[1] * t);
        (far, a[0] * b[1] - a[1] * b[0])
    };
    let all = [side(0), side(1), side(2)];
    let within = all.iter().all(|s| s.1 > 0.0) || all.iter().all(|s| s.1 < 0.0);
    if within {
        0.0
    } else {
        all.iter().map(|s| s.0).fold(f64::INFINITY, f64::min)
    }
}

/// What never changes between two bodies, for each node of both their skins.
#[derive(Debug)]
pub(crate) struct Kept {
    a: Vec<[f64; 4]>,
    b: Vec<[f64; 4]>,
    /// Per face, whether it lies in a surface that slides in itself.
    itself_a: Vec<bool>,
    itself_b: Vec<bool>,
    /// Whether anything is kept at all.
    any: bool,
    /// How exact all this is, mm.
    pad: f64,
}

impl Kept {
    /// `way` in the axes of the first body.
    pub fn new(a: &Skin, b: &Skin, motion: &Motion) -> Kept {
        let lens = Lens::of(&motion.way);
        let any = !matches!(lens, Lens::None);
        let over = |s: &Skin, lens: &Lens| -> Vec<[f64; 4]> {
            if !any {
                return Vec::new();
            }
            let mut out = vec![[0.0; 4]; s.nodes.len()];
            for (k, n) in s.nodes.iter().enumerate().rev() {
                out[k] = match n.leaf() {
                    Some(l) => lens.range(&s.leaves[l]),
                    None => {
                        let [x, y] = n.next.map(|k| out[k as usize]);
                        [
                            x[0].min(y[0]),
                            x[1].max(y[1]),
                            x[2].min(y[2]),
                            x[3].max(y[3]),
                        ]
                    }
                };
            }
            out
        };
        let itself = |s: &Skin, way: &Way| -> Vec<bool> {
            s.shapes.iter().map(|f| f.slides_in_itself(way)).collect()
        };
        Kept {
            a: over(a, &lens),
            b: over(b, &lens.before(&motion.to)),
            itself_a: itself(a, &motion.way),
            itself_b: itself(b, &way_told_in(&motion.way, &motion.to.inverse())),
            any,
            pad: PAD + motion.slip,
        }
    }

    /// How far apart two nodes stay for ever, or, below zero, by how much they may reach into each
    /// other in the number in which they do so least.
    fn apart(&self, i: usize, j: usize) -> f64 {
        if !self.any {
            return f64::NEG_INFINITY;
        }
        let (p, q) = (&self.a[i], &self.b[j]);
        let one = |k: usize| (q[k] - p[k + 1]).max(p[k] - q[k + 1]);
        let (x, y) = (one(0), one(2));
        let x = if x.is_finite() { x } else { f64::NEG_INFINITY };
        let y = if y.is_finite() { y } else { f64::NEG_INFINITY };
        if x > 0.0 && y > 0.0 {
            x.hypot(y) - self.pad
        } else {
            x.max(y) - self.pad
        }
    }

    /// Whether two nodes that far apart only touch, if they do, end to end.
    fn skims(&self, apart: f64) -> bool {
        apart >= -2.0 * self.pad
    }
}

/// A place where the two may touch, in the axes of the first body as it stands in the middle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub at: Vec3,
    pub axis: Vec3,
    pub radius: f64,
    pub from: f64,
    pub to: f64,
    /// It goes with the second body.
    pub rides: bool,
}

impl Place {
    /// How far within it the point `p` is at least, below zero where it may be outside.
    fn within(&self, p: Vec3) -> f64 {
        let along = (p - self.at).dot(self.axis);
        let across = (p - self.at - self.axis * along).norm();
        (self.radius - across)
            .min(along - self.from)
            .min(self.to - along)
    }

    /// Whether a ball has nothing in it.
    fn misses(&self, centre: Vec3, radius: f64) -> bool {
        let along = (centre - self.at).dot(self.axis);
        let across = (centre - self.at - self.axis * along).norm();
        across - radius > self.radius || along + radius < self.from || along - radius > self.to
    }
}

/// What one look at two bodies over one span comes to.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    /// No two pieces that are apart come nearer than this, mm, as far as it was looked: where it is
    /// what was asked for or more, it may be more.
    pub least: f64,
    /// Pairs of pieces that could not be shown apart, and neither skim nor lie in a contact.
    pub open: usize,
    /// Of those, one is not apart in the middle of the span either, by more than its triangles may be
    /// from the surface: only the exact shapes can tell.
    pub crossing: bool,
    /// Of those, one is so near in the middle of the span that its triangles cannot tell.
    pub murky: bool,
    /// Triangles nearer to the surface might show more.
    pub finer: bool,
    /// Some pieces may touch, outside every contact that was told of, but never share anything.
    /// Take a plane across a height that never changes, but for the few at which the two pieces
    /// meet end to end, or the line along the way of a slide, or a circle about the axis: what
    /// both bodies cut out of it goes against each other in it, and the edges of those cuts never
    /// meet. So they share nothing at any angle if they do not at one.
    pub skims: bool,
    /// Some pieces may touch inside a contact that was told of.
    pub held: bool,
    /// How far any point of the second body may have gone past a face of the first it meets there,
    /// square to that face, since the middle of the span; and the other way round.
    pub drift: [f64; 2],
    pub visits: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct Ask<'a> {
    pub a: &'a Skin,
    pub b: &'a Skin,
    pub kept: &'a Kept,
    pub motion: &'a Motion,
    /// Farther apart than this is apart.
    pub gap: f64,
    /// Nothing is looked at more closely that is known to be this far apart.
    pub want: f64,
    pub places: &'a [Place],
    /// Only what never changes counts, so that what is found holds at every angle there is.
    pub unchanging: bool,
}

/// The points of two segments that are nearest each other, as the way from the first to the second.
/// After C. Ericson, *Real-Time Collision Detection*, 2005, section 5.1.9.
fn between_segments(p: [Vec3; 2], q: [Vec3; 2]) -> (Vec3, Vec3) {
    let (d, e, r) = (p[1] - p[0], q[1] - q[0], p[0] - q[0]);
    let (a, f, c, b, g) = (d.norm2(), e.dot(r), d.dot(r), d.dot(e), e.norm2());
    let clamp = |v: f64| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let den = a * g - b * b;
    let mut s = if den > 1e-12 * a * g {
        clamp((b * f - c * g) / den)
    } else {
        0.0
    };
    let mut t = (b * s + f) / g;
    if !(0.0..=1.0).contains(&t) {
        t = clamp(t);
        s = clamp((b * t - c) / a);
    }
    (p[0] + d * s, q[0] + e * t)
}

/// The nearest point of the triangle `t` to `p`, where it is within its sides.
fn onto(p: Vec3, t: &[Vec3; 3], normal: Vec3, long: f64) -> Option<Vec3> {
    let inside = (0..3).all(|i| {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        (b - a).cross(p - a).dot(normal) >= 0.0
    });
    (inside && long > 0.0).then(|| p - normal * ((p - t[0]).dot(normal) / long))
}

/// Where two triangles are nearest each other.
struct Nearest {
    /// From the first to the second, nothing where they cross.
    way: Vec3,
    /// Its end on the second.
    end: Vec3,
    /// Square to the two sides it goes between, if it does. Where they are nearly parallel this is
    /// far more exact than the way itself.
    square: Vec3,
}

fn between(p: &[Vec3; 3], q: &[Vec3; 3]) -> Nearest {
    let mut best = f64::INFINITY;
    let mut out = Nearest {
        way: Vec3::ZERO,
        end: Vec3::ZERO,
        square: Vec3::ZERO,
    };
    let mut take = |x: Vec3, y: Vec3, square: Vec3| {
        let far = (y - x).norm2();
        if far < best {
            best = far;
            out = Nearest {
                way: y - x,
                end: y,
                square,
            };
        }
    };
    for i in 0..3 {
        for j in 0..3 {
            let (one, two) = ([p[i], p[(i + 1) % 3]], [q[j], q[(j + 1) % 3]]);
            let (x, y) = between_segments(one, two);
            take(x, y, (one[1] - one[0]).cross(two[1] - two[0]));
        }
    }
    let normal = |t: &[Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]);
    let (n, m) = (normal(p), normal(q));
    let (long_n, long_m) = (n.norm2(), m.norm2());
    for i in 0..3 {
        if let Some(y) = onto(p[i], q, m, long_m) {
            take(p[i], y, Vec3::ZERO);
        }
        if let Some(x) = onto(q[i], p, n, long_n) {
            take(x, q[i], Vec3::ZERO);
        }
    }
    // Two that cross do so where a side of the one goes through the other.
    for (t, u, n, long) in [(p, q, m, long_m), (q, p, n, long_n)] {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let (x, y) = ((a - u[0]).dot(n), (b - u[0]).dot(n));
            if x * y < 0.0 {
                let c = a + (b - a) * (x / (x - y));
                if onto(c, u, n, long).is_some() {
                    take(c, c, Vec3::ZERO);
                }
            }
        }
    }
    out
}

/// Two pieces of surface, both in the axes of the first body.
struct Pair<'a> {
    p: [Vec3; 3],
    q: [Vec3; 3],
    on: &'a Leaf,
    other: &'a Leaf,
}

impl Pair<'_> {
    fn ball(corners: &[Vec3; 3], leaf: &Leaf) -> (Vec3, f64) {
        let c = (corners[0] + corners[1] + corners[2]) / 3.0;
        let far = corners.iter().map(|p| p.dist(c)).fold(0.0, f64::max);
        (c, far + leaf.most())
    }

    /// How far apart the two stay along the unit `u`, over all of `m`, with `u` fixed to the one or
    /// the other body, whichever gives more. `strays` are those of the second and the first.
    fn along(&self, m: &Motion, strays: [f64; 2], u: Vec3) -> f64 {
        let (speed, turning) = (m.speed.dot(u), u.cross(m.turn));
        let past = |x: &Vec3| m.half * (speed + x.dot(turning)).abs();
        // The highest of the first and the lowest of the second, standing and moving.
        let (mut top, mut high) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &self.p {
            let at = p.dot(u);
            (top, high) = (top.max(at), high.max(at + past(p)));
        }
        let (mut bottom, mut low) = (f64::INFINITY, f64::INFINITY);
        for q in &self.q {
            let at = q.dot(u);
            (bottom, low) = (bottom.min(at), low.min(at - past(q)));
        }
        let (share, tilt) = (m.share(u), m.turn.norm() * m.half);
        let second = low - top - strays[0] * share - self.other.most() * tilt;
        let first = bottom - high - strays[1] * share - self.on.most() * tilt;
        let bulge = self.on.reach(u) + self.other.reach(-m.turned_back(u));
        second.max(first) - bulge - m.slip - PAD
    }

    /// The most that [`Pair::along`] gives for a few directions that may be good ones.
    fn apart(&self, m: &Motion, enough: f64) -> f64 {
        let (from, near) = Pair::ball(&self.p, self.on);
        let (centre, radius) = Pair::ball(&self.q, self.other);
        let strays = [m.stray(false, centre, radius), m.stray(true, from, near)];
        let mut best = f64::NEG_INFINITY;
        let toward = |n: Vec3| if n.dot(centre - from) < 0.0 { -n } else { n };
        let normal = |t: &[Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).unit_or_zero();
        for n in [normal(&self.p), normal(&self.q)] {
            best = best.max(self.along(m, strays, toward(n)));
            if best >= enough {
                return best;
            }
        }
        let Nearest { way, end, square } = between(&self.p, &self.q);
        if let Some(n) = square.unit() {
            best = best.max(self.along(m, strays, toward(n)));
            if best >= enough {
                return best;
            }
        }
        if let Some(u) = way.unit() {
            best = best.max(self.along(m, strays, u));
            // The same without what of it lies along the movement: what passes by at a steady
            // distance is nearest square to the way it goes.
            if best < enough
                && m.half > 0.0
                && let Some(v) = m.velocity(end).unit()
                && let Some(u) = (way - v * way.dot(v)).unit()
            {
                best = best.max(self.along(m, strays, u));
            }
        }
        best
    }

    /// How far points of one piece may go past the surface the other lies in, square to it, over
    /// half the span: of the second body past the first, and the other way round.
    fn drift(&self, m: &Motion) -> [f64; 2] {
        let past = |back: bool, points: &[Vec3; 3], own: &Leaf, wall: &Leaf, out: [Vec3; 3]| {
            let (centre, radius) = Pair::ball(points, own);
            let speeds = points.map(|p| m.velocity(p));
            let fast = speeds.iter().map(|v| v.norm()).fold(0.0, f64::max);
            let across = |v: &Vec3| out.iter().map(|n| v.dot(*n).abs()).fold(0.0, f64::max);
            let square = speeds.iter().map(across).fold(0.0, f64::max);
            let turn = m.turn.norm();
            let first = square * wall.spread + fast * wall.veer + turn * own.most();
            m.half * first + 2.0 * m.stray(back, centre, radius)
        };
        let out = self.other.out.map(|n| m.to.vector(n));
        [
            past(false, &self.q, self.other, self.on, self.on.out),
            past(true, &self.p, self.on, self.other, out),
        ]
    }

    /// Whether either piece is wholly outside `place` whatever the span does, and whether both are
    /// wholly inside.
    fn lies(&self, m: &Motion, place: &Place) -> (bool, bool) {
        let one = |points: &[Vec3; 3], leaf: &Leaf, moves: bool| {
            let (centre, radius) = Pair::ball(points, leaf);
            let far = |p: Vec3| m.half * m.velocity(p).norm();
            let stray = m.stray(place.rides, centre, radius);
            let most = if moves {
                points.iter().map(|p| far(*p)).fold(0.0, f64::max) + stray
            } else {
                0.0
            };
            let inside = points
                .iter()
                .map(|p| place.within(*p))
                .fold(f64::INFINITY, f64::min);
            let turned = if moves {
                m.turn.norm() * m.half * leaf.most()
            } else {
                0.0
            };
            let past = leaf.most() + most + turned + PAD;
            (
                place.misses(centre, radius + most + turned + PAD),
                inside > past,
            )
        };
        let (p, q) = (
            one(&self.p, self.on, place.rides),
            one(&self.q, self.other, !place.rides),
        );
        (p.0 || q.0, p.1 && q.1)
    }

    /// Both pieces halved along the longest side either has.
    fn halved(&self) -> [Pair<'_>; 2] {
        let longest = |t: &[Vec3; 3]| {
            let side = |i: usize| t[i].dist(t[(i + 1) % 3]);
            let i = if side(0) >= side(1) && side(0) >= side(2) {
                0
            } else if side(1) >= side(2) {
                1
            } else {
                2
            };
            (side(i), i)
        };
        let cut = |t: &[Vec3; 3], i: usize| {
            let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
            let m = (a + b) / 2.0;
            [[a, m, c], [m, b, c]]
        };
        let ((x, i), (y, j)) = (longest(&self.p), longest(&self.q));
        let with = |p, q| Pair { p, q, ..*self };
        if x >= y {
            cut(&self.p, i).map(|p| with(p, self.q))
        } else {
            cut(&self.q, j).map(|q| with(self.p, q))
        }
    }

    fn longest_side(&self) -> f64 {
        let side = |t: &[Vec3; 3]| {
            (0..3)
                .map(|i| t[i].dist(t[(i + 1) % 3]))
                .fold(0.0, f64::max)
        };
        side(&self.p).max(side(&self.q))
    }
}

impl Ask<'_> {
    /// A bound below of how far apart two nodes stay over the span.
    fn nodes_apart(&self, i: usize, j: usize) -> f64 {
        let kept = self.kept.apart(i, j);
        if kept >= self.want || self.unchanging {
            return kept;
        }
        let m = self.motion;
        let (p, q) = (&self.a.nodes[i], &self.b.nodes[j]);
        let centre = m.to.point(q.middle);
        let r = &m.to.r;
        let across = centre - p.middle;
        // Where the middles are apart by `d` in some axes and the boxes reach `one` and `two` along
        // them, the way between the boxes.
        let gap = |d: Vec3, one: [f64; 3], two: [f64; 3]| {
            let d = d.to_array();
            let gap = [0, 1, 2].map(|k| (d[k].abs() - one[k] - two[k]).max(0.0).copysign(d[k]));
            Vec3::from_array(gap)
        };
        let (own, h) = (p.half.to_array(), q.half.to_array());
        let turned = |k: usize| r[k][0].abs() * h[0] + r[k][1].abs() * h[1] + r[k][2].abs() * h[2];
        let turned = [0, 1, 2].map(turned);
        let found = kept.max(self.boxes_apart(gap(across, own, turned), p, centre, turned));
        if found >= self.want {
            return found;
        }
        // The same along the axes of the second body, in which its own long flat sides lie.
        let turned_back =
            |k: usize| r[0][k].abs() * own[0] + r[1][k].abs() * own[1] + r[2][k].abs() * own[2];
        let way = gap(m.turned_back(across), [0, 1, 2].map(turned_back), h);
        found.max(self.boxes_apart(m.to.vector(way), p, centre, turned))
    }

    /// What is left over the span of the way `gap` between two boxes: the one of node `p`, and one
    /// round `centre` that reaches `half` along the axes.
    fn boxes_apart(&self, gap: Vec3, p: &Node, centre: Vec3, half: [f64; 3]) -> f64 {
        let Some(u) = gap.unit() else {
            return f64::NEG_INFINITY;
        };
        let m = self.motion;
        let far = gap.norm() - m.slip - PAD;
        if m.half == 0.0 || far < self.gap {
            return far;
        }
        let half = Vec3::from_array(half);
        let turning = u.cross(m.turn);
        let (turning_abs, share) = (
            Vec3::new(turning.x.abs(), turning.y.abs(), turning.z.abs()),
            m.share(u),
        );
        // The smaller one is taken to move.
        let back = p.half.norm2() < half.norm2();
        let (middle, half) = if back {
            (p.middle, p.half)
        } else {
            (centre, half)
        };
        let speed = m.velocity(middle).dot(u).abs() + turning_abs.dot(half);
        far - m.half * speed - m.stray(back, middle, half.norm()) * share
    }

    fn pair(&self, l: usize, k: usize) -> Pair<'_> {
        let (on, other) = (&self.a.leaves[l], &self.b.leaves[k]);
        Pair {
            p: on.corners,
            q: other.corners.map(|c| self.motion.to.point(c)),
            on,
            other,
        }
    }

    pub fn look(&self) -> Look {
        let mut out = Look {
            least: f64::INFINITY,
            open: 0,
            crossing: false,
            murky: false,
            finer: false,
            skims: false,
            held: false,
            drift: [0.0; 2],
            visits: 0,
        };
        let stopped = self.motion.stopped();
        let mut left = vec![(0usize, 0usize)];
        while let Some((i, j)) = left.pop() {
            out.visits += 1;
            let apart = self.nodes_apart(i, j);
            if apart >= self.want {
                out.least = out.least.min(apart);
                continue;
            }
            // That something may touch end to end is known already.
            if out.skims && self.kept.skims(self.kept.apart(i, j)) {
                continue;
            }
            let (p, q) = (&self.a.nodes[i], &self.b.nodes[j]);
            match (p.leaf(), q.leaf()) {
                (Some(l), Some(k)) => {
                    let kept = self.kept.apart(i, j);
                    let pair = self.pair(l, k);
                    self.weigh(&pair, kept, &stopped, &mut out);
                    if out.open >= ENOUGH || out.crossing {
                        return out;
                    }
                }
                (None, k) if k.is_some() || p.half.norm2() >= q.half.norm2() => {
                    left.extend(p.next.map(|i| (i as usize, j)));
                }
                _ => left.extend(q.next.map(|j| (i, j as usize))),
            }
        }
        out
    }

    /// Adds what two leaves come to.
    fn weigh(&self, pair: &Pair, kept: f64, stopped: &Motion, out: &mut Look) {
        let apart = if self.unchanging {
            kept
        } else {
            pair.apart(self.motion, self.want).max(kept)
        };
        if apart > self.gap {
            out.least = out.least.min(apart);
            return;
        }
        let harmless = self.kept.skims(kept)
            || self.kept.itself_a[pair.on.face as usize]
            || self.kept.itself_b[pair.other.face as usize];
        if harmless && out.skims {
            return;
        }
        let near = |place: &&Place| !pair.lies(self.motion, place).0;
        let places: Vec<&Place> = self.places.iter().filter(near).collect();
        if places.is_empty() || self.unchanging {
            return self.not_apart(pair, kept, harmless, stopped, out);
        }
        // Where they are nearest is in no smaller piece shown to be apart, nor to stay in a contact.
        if pair.apart(stopped, f64::INFINITY) <= self.gap {
            let end = [between(&pair.p, &pair.q).end; 3];
            let point = Pair {
                p: end,
                q: end,
                ..*pair
            };
            let stays = |m: &Motion| places.iter().any(|place| point.lies(m, place).1);
            if !stays(self.motion) {
                if harmless || !stays(stopped) {
                    self.not_apart(pair, kept, harmless, stopped, out);
                } else {
                    // Only the span is too long.
                    out.open += 1;
                }
                return;
            }
        }
        // What of the two lies in a contact, by cutting them up.
        let least = places
            .iter()
            .map(|p| p.radius)
            .fold(f64::INFINITY, f64::min)
            / 64.0;
        let mut left = vec![(pair.p, pair.q)];
        let mut cuts = 0;
        while let Some((p, q)) = left.pop() {
            let piece = Pair { p, q, ..*pair };
            if cuts > 0 {
                // One that skims elsewhere is known by now.
                if harmless && out.skims {
                    return;
                }
                let apart = piece.apart(self.motion, self.want).max(kept);
                if apart > self.gap {
                    out.least = out.least.min(apart);
                    continue;
                }
            }
            let lies = |place: &&Place| piece.lies(self.motion, place);
            let all: Vec<(bool, bool)> = places.iter().map(lies).collect();
            if all.iter().any(|l| l.1) {
                out.held = true;
                if !harmless {
                    let drift = piece.drift(self.motion);
                    out.drift = [0, 1].map(|k| out.drift[k].max(drift[k]));
                }
                continue;
            }
            cuts += 1;
            if all.iter().all(|l| l.0) || piece.longest_side() < least || cuts > CUTS {
                if harmless {
                    self.not_apart(&piece, kept, harmless, stopped, out);
                    continue;
                }
                out.visits += cuts as u64;
                if places.iter().any(|place| piece.lies(stopped, place).1) {
                    out.open += 1;
                } else {
                    self.not_apart(&piece, kept, harmless, stopped, out);
                }
                return;
            }
            left.extend(piece.halved().map(|h| (h.p, h.q)));
        }
        out.visits += cuts as u64;
    }

    /// Adds two pieces that are not shown apart and lie in no contact.
    fn not_apart(&self, pair: &Pair, kept: f64, harmless: bool, stopped: &Motion, out: &mut Look) {
        let bulge = pair.on.most() + pair.other.most();
        if harmless {
            out.skims = true;
            out.finer |= bulge > PAD;
            return;
        }
        out.open += 1;
        let now = if self.unchanging {
            kept
        } else {
            pair.apart(stopped, f64::INFINITY)
        };
        if now > self.gap {
            out.finer |= bulge > now / 2.0;
        } else if now > -1.5 * bulge && bulge > PAD {
            (out.murky, out.finer) = (true, true);
        } else {
            out.crossing = true;
        }
    }

    /// How near the two are in the middle of the span as their triangles have it, where that is
    /// less than what is wanted.
    pub fn nearest(&self, visits: &mut u64) -> Option<f64> {
        let stopped = self.motion.stopped();
        let mut best = self.want;
        let ask = |want: f64| Ask {
            motion: &stopped,
            want,
            ..*self
        };
        let mut left = vec![(0usize, 0usize, 0.0)];
        while let Some((i, j, apart)) = left.pop() {
            *visits += 1;
            if apart >= best {
                continue;
            }
            let (p, q) = (&self.a.nodes[i], &self.b.nodes[j]);
            if let (Some(l), Some(k)) = (p.leaf(), q.leaf()) {
                let pair = self.pair(l, k);
                best = best.min(between(&pair.p, &pair.q).way.norm());
                continue;
            }
            let into_a =
                p.leaf().is_none() && (q.leaf().is_some() || p.half.norm2() >= q.half.norm2());
            let mut next = if into_a {
                p.next.map(|i| (i as usize, j, 0.0))
            } else {
                q.next.map(|j| (i, j as usize, 0.0))
            };
            let with = ask(best);
            for n in &mut next {
                n.2 = with.nodes_apart(n.0, n.1);
            }
            // The nearer one is looked at first.
            if next[0].2 < next[1].2 {
                next.reverse();
            }
            left.extend(next);
        }
        (best < self.want).then_some(best)
    }
}
