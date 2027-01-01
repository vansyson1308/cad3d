//! The surface of a solid as triangles that are told how far the true surface may lie from them,
//! and a tree of boxes round those, for asking many times how near two solids come.
//!
//! The kernel's mesher looks at the middle of each side and of each triangle and splits those that
//! stray too far. That is a good mesh and no proof. Here every triangle is given its own bound, and
//! where the face is a plane, a cylinder, a cone, a sphere or a torus that bound is worked out from
//! the triangle's corners and holds for all of it:
//!
//! - On a cylinder or a cone each point of the triangle is moved straight away from the axis until it
//!   is on the surface, on a sphere straight away from the centre, on a torus straight away from the
//!   circle in the middle of the tube. Two triangles that share a side move that side alike, so what
//!   the triangles of a face become hangs together as they do and covers all the face that lies
//!   within the images of its outer sides (a map of a sheet onto a surface that carries the edge of
//!   the one to the edge of the other leaves out no point, see A. Hatcher, *Algebraic Topology*,
//!   2002, section 2.2, on degree).
//! - The image of an outer side is the edge itself where that is straight, or a circle about the axis.
//!   Where it is not, what lies between the edge and its chord is taken in by how far the edge gets
//!   from the chord: in closed form for a circle.
//!
//! For edges of any other curve and for faces of any other surface the bound is measured at points
//! and doubled. It is then no proof, and [`Skin::measured`] says so.

use springrep::ctx::{self, Ctx};
use springrep::geom::{Circle, Curve, Surface};
use springrep::math::{Transform, Vec3};
use springrep::mesh::MeshOptions;
use springrep::topo::{Brep, Face};

/// How far a mesh may be from the surface, mm, the coarsest first. Each is only made once some pair
/// comes too close for the one before.
pub const LEVELS: [f64; 4] = [2e-2, 2e-3, 2e-4, 2e-5];
/// The turn across one triangle, radians: the kernel's own limit.
const TURN: f64 = MeshOptions::ANGULAR;
/// A bound that is measured at points and not worked out is taken this many times over.
pub const MEASURED: f64 = 2.0;
/// How near a corner of the mesh has to be to an edge to be one of its points, mm.
const ON_EDGE: f64 = 1e-6;

/// What a face lies on, as far as it matters here. Directions and points are in the solid's axes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape {
    Plane {
        normal: Vec3,
    },
    Cylinder {
        at: Vec3,
        axis: Vec3,
        radius: f64,
    },
    /// `radius` where the axis passes `at`, and what it grows by along the axis.
    Cone {
        at: Vec3,
        axis: Vec3,
        radius: f64,
        slope: f64,
    },
    Sphere {
        at: Vec3,
        radius: f64,
    },
    Torus {
        at: Vec3,
        axis: Vec3,
        major: f64,
        minor: f64,
    },
    Other,
}

/// One triangle, and what the piece of surface it stands for may do beyond it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leaf {
    pub corners: [Vec3; 3],
    /// Which way the surface bulges away from the triangle, at each corner. In between it does so in
    /// directions made up of these three.
    pub bulge: [Vec3; 3],
    /// How far at most.
    pub lift: f64,
    /// What a direction made up of the three is longer than any one of them by, at most.
    pub spread: f64,
    /// How far the surface may be from the triangle besides, in any direction; for a flat face, in
    /// any direction of its plane.
    pub rim: f64,
    /// How far the corners themselves may be off the surface.
    pub off: f64,
    /// The way out of the solid at each corner, square to the surface.
    pub out: [Vec3; 3],
    /// How far the way out may be in between from a mix of those three, as a sine.
    pub veer: f64,
    /// One, but where the solid's sides meet at the corner in a nook that goes into it: there a
    /// point inside may have the corner itself for the nearest of the surface, and then lies from it
    /// in a direction made up of the ways in of those sides. This is the least that the best of
    /// them has of such a direction, as a cosine.
    pub nook: [f64; 3],
    /// The same over all corners and all sides that meet there, whichever way they do.
    pub blunt: f64,
    pub face: u32,
    pub flat: bool,
}

impl Leaf {
    /// How far along the unit `u` the surface may reach past the farthest corner.
    pub fn reach(&self, u: Vec3) -> f64 {
        let side = if self.flat {
            let up = u.dot(self.out[0]);
            self.rim * (1.0 - up * up).max(0.0).sqrt()
        } else {
            let most = self.bulge.iter().map(|b| b.dot(u)).fold(0.0, f64::max);
            (self.lift * (most * self.spread).min(1.0)).max(self.rim)
        };
        side + self.off
    }

    /// The most [`Leaf::reach`] is in any direction.
    pub fn most(&self) -> f64 {
        self.lift.max(self.rim) + self.off
    }
}

/// A box round some of the leaves, along the solid's own axes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub middle: Vec3,
    pub half: Vec3,
    /// Two nodes further on, or a leaf where they are the same.
    pub next: [u32; 2],
}

impl Node {
    pub fn leaf(&self) -> Option<usize> {
        (self.next[0] == self.next[1]).then_some(self.next[0] as usize)
    }
}

#[derive(Debug)]
pub(crate) struct Skin {
    pub leaves: Vec<Leaf>,
    pub shapes: Vec<Shape>,
    /// The first is round all of it. A node comes before the ones it holds.
    pub nodes: Vec<Node>,
    /// One corner of each closed sheet of the surface.
    pub sheets: Vec<Vec3>,
    /// Whether some bound was only measured.
    pub measured: bool,
}

/// Why a solid has no skin of the fineness asked for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NoSkin {
    Kernel(springrep::Error),
    /// The mesh does not close, so it says nothing of what lies between its triangles.
    Open,
}

/// The direction from the line through `at` along `axis` to `p`, how far that is, and how far along
/// the line `p` lies.
fn from_axis(p: Vec3, at: Vec3, axis: Vec3) -> (Vec3, f64, f64) {
    let along = (p - at).dot(axis);
    let across = p - at - axis * along;
    let far = across.norm();
    let way = if far > 0.0 { across / far } else { Vec3::ZERO };
    (way, far, along)
}

impl Shape {
    fn of(s: &Surface) -> Shape {
        match s {
            Surface::Plane(p) => Shape::Plane { normal: p.frame.z },
            Surface::Cylinder(c) => Shape::Cylinder {
                at: c.frame.origin,
                axis: c.frame.z,
                radius: c.radius,
            },
            Surface::Cone(c) => Shape::Cone {
                at: c.frame.origin,
                axis: c.frame.z,
                radius: c.radius,
                slope: c.half_angle.tan(),
            },
            Surface::Sphere(s) => Shape::Sphere {
                at: s.frame.origin,
                radius: s.radius,
            },
            Surface::Torus(t) if t.major > t.minor => Shape::Torus {
                at: t.frame.origin,
                axis: t.frame.z,
                major: t.major,
                minor: t.minor,
            },
            _ => Shape::Other,
        }
    }

    /// How far `edge` may leave the image of its chord from `p` to `q` on this shape: nothing where
    /// the two are one. `None` where the two are not both on `edge`. The second is whether that was
    /// measured only.
    fn past_chord(&self, edge: &Curve, range: (f64, f64), p: Vec3, q: Vec3) -> Option<(f64, bool)> {
        match edge {
            Curve::Line(l) => {
                let off = |x: Vec3| (x - l.origin).cross(l.dir).norm();
                (off(p) <= ON_EDGE && off(q) <= ON_EDGE).then_some((0.0, false))
            }
            Curve::Circle(c) => {
                let off = |x: Vec3| {
                    let (_, far, along) = from_axis(x, c.frame.origin, c.frame.z);
                    (far - c.radius).hypot(along)
                };
                if off(p) > ON_EDGE || off(q) > ON_EDGE {
                    return None;
                }
                let sag = if self.turned_about(c) {
                    0.0
                } else {
                    sagitta(c.radius, p.dist(q))
                };
                Some((sag, false))
            }
            curve => {
                let (s, t) = (
                    curve.project(p, range.0, range.1),
                    curve.project(q, range.0, range.1),
                );
                if curve.eval(s).dist(p) > ON_EDGE || curve.eval(t).dist(q) > ON_EDGE {
                    return None;
                }
                // On a closed curve the shorter way round is meant.
                let whole = range.1 - range.0;
                let closed = curve.eval(range.0).dist(curve.eval(range.1)) <= ON_EDGE;
                let t = match t - s {
                    d if closed && d > whole / 2.0 => t - whole,
                    d if closed && d < -whole / 2.0 => t + whole,
                    _ => t,
                };
                let far = |k: u32| {
                    let mut at = s + (t - s) * f64::from(k) / 8.0;
                    if closed {
                        at = range.0 + (at - range.0).rem_euclid(whole);
                    }
                    to_segment(curve.eval(at), p, q)
                };
                Some(((1..8).map(far).fold(0.0, f64::max) * MEASURED, true))
            }
        }
    }

    /// Whether the chords of `c` are taken to `c` itself by the move away from this shape's axis.
    fn turned_about(&self, c: &Circle) -> bool {
        let same = |at: Vec3, axis: Vec3| {
            axis.cross(c.frame.z).norm() <= 1e-12 && from_axis(c.frame.origin, at, axis).1 <= 1e-9
        };
        match self {
            Shape::Cylinder { at, axis, .. } | Shape::Cone { at, axis, .. } => same(*at, *axis),
            Shape::Sphere { at, .. } => c.frame.origin.dist(*at) <= 1e-9,
            _ => false,
        }
    }
}

/// How far the shorter arc of a circle of `radius` gets from its chord of length `chord`.
fn sagitta(radius: f64, chord: f64) -> f64 {
    let half = (chord / 2.0).min(radius);
    // The same as `radius` less the chord's distance from the middle, without losing digits.
    half * half / (radius + (radius * radius - half * half).sqrt())
}

fn to_segment(x: Vec3, p: Vec3, q: Vec3) -> f64 {
    x.dist(on_segment(x, p, q))
}

fn on_segment(x: Vec3, p: Vec3, q: Vec3) -> Vec3 {
    let d = q - p;
    let t = ((x - p).dot(d) / d.norm2().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    p + d * t
}

/// The point of the triangle `t` nearest to `p`.
pub(crate) fn nearest_on(t: &[Vec3; 3], p: Vec3) -> Vec3 {
    let normal = (t[1] - t[0]).cross(t[2] - t[0]);
    let within = |i: usize| {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        (b - a).cross(p - a).dot(normal) >= 0.0
    };
    if normal.norm2() > 0.0 && (0..3).all(within) {
        return p - normal * ((p - t[0]).dot(normal) / normal.norm2());
    }
    let sides = [0, 1, 2].map(|i| on_segment(p, t[i], t[(i + 1) % 3]));
    sides
        .into_iter()
        .min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)))
        .expect("there are three")
}

/// The three bounds of a leaf that its shape gives: directions, how far along them, by how much a
/// mix of them is longer, how far the corners are off, and how far it is in any direction.
struct Bound {
    bulge: [Vec3; 3],
    out: [Vec3; 3],
    veer: f64,
    lift: f64,
    spread: f64,
    off: f64,
    rim: f64,
    measured: bool,
}

/// A middle of three directions, the one from which the farthest is nearest of those tried, and the
/// least cosine any has with it.
fn middle_of(d: [Vec3; 3]) -> (Vec3, f64) {
    let tried = [d[0] + d[1] + d[2], d[0] + d[1], d[1] + d[2], d[2] + d[0]];
    let least = |m: Vec3| (m, d.iter().map(|w| w.dot(m)).fold(1.0, f64::min));
    let all = tried.map(|m| least(m.unit_or_zero()));
    all.into_iter()
        .reduce(|a, b| if b.1 > a.1 { b } else { a })
        .expect("there are four")
}

fn bound(shape: &Shape, face: &Face, p: [Vec3; 3], facet: Vec3) -> Bound {
    let still = Bound {
        bulge: [Vec3::ZERO; 3],
        out: [facet; 3],
        veer: 1.0,
        lift: 0.0,
        spread: 1.0,
        off: 0.0,
        rim: 0.0,
        measured: false,
    };
    let size = p[0].dist(p[1]).max(p[1].dist(p[2])).max(p[2].dist(p[0]));
    // The direction of the surface that goes the same way as the triangle's own.
    let facing = |n: Vec3| if n.dot(facet) < 0.0 { -n } else { n };
    let most = |f: &dyn Fn(usize) -> f64| (0..3).map(f).fold(0.0, f64::max);
    match *shape {
        Shape::Plane { normal } => {
            let origin = match &face.surface {
                Surface::Plane(s) => s.frame.origin,
                _ => p[0],
            };
            let off = most(&|i| (p[i] - origin).dot(normal).abs());
            Bound {
                out: [facing(normal); 3],
                veer: 0.0,
                off: slack(off),
                ..still
            }
        }
        Shape::Cylinder { at, axis, .. } | Shape::Cone { at, axis, .. } => {
            let (radius, slope) = match *shape {
                Shape::Cone { radius, slope, .. } => (radius, slope),
                Shape::Cylinder { radius, .. } => (radius, 0.0),
                _ => unreachable!("only these two come here"),
            };
            let seen = p.map(|p| from_axis(p, at, axis));
            let mut ways = seen.map(|s| s.0);
            // A cone's tip has no direction of its own: what is between it and the other two
            // corners has theirs.
            let tip = |i: usize| seen[i].1 <= 1e-9;
            for i in 0..3 {
                if tip(i) {
                    ways[i] = (ways[(i + 1) % 3] + ways[(i + 2) % 3]).unit_or_zero();
                }
            }
            let (middle, least) = middle_of(ways);
            let due = |i: usize| radius + slope * seen[i].2;
            let off = slack(most(&|i| (seen[i].1 - due(i)).abs()));
            if least < 0.3 {
                return Bound {
                    rim: 2.0 * most(&due),
                    off,
                    ..still
                };
            }
            // How far the surface is from the axis goes evenly along the triangle, and the
            // triangle's own distance is at least that along the middle direction.
            let lift = most(&|i| due(i) - (p[i] - at).dot(middle));
            let tilt = slope.atan();
            let out = ways.map(|w| facing(w * tilt.cos() - axis * tilt.sin()));
            Bound {
                bulge: ways,
                out,
                // On a cone the part along the axis does not grow with the mix.
                veer: if slope == 0.0 { 0.0 } else { 1.0 / least - 1.0 },
                lift,
                spread: 1.0 / least,
                off,
                ..still
            }
        }
        Shape::Sphere { at, radius } => {
            let ways = p.map(|p| (p - at).unit_or_zero());
            let (middle, least) = middle_of(ways);
            let off = slack(most(&|i| (p[i].dist(at) - radius).abs()));
            if least < 0.3 {
                return Bound {
                    rim: 2.0 * radius,
                    off,
                    ..still
                };
            }
            Bound {
                bulge: ways,
                out: ways.map(facing),
                veer: 0.0,
                lift: most(&|i| radius - (p[i] - at).dot(middle)),
                spread: 1.0 / least,
                off,
                ..still
            }
        }
        Shape::Torus {
            at,
            axis,
            major,
            minor,
        } => {
            let ring = |p: Vec3| {
                let (way, far, _) = from_axis(p, at, axis);
                (at + way * major, far)
            };
            let out = p.map(|p| facing((p - ring(p).0).unit_or_zero()));
            let off = slack(most(&|i| (p[i].dist(ring(p[i]).0) - minor).abs()));
            // How far a point is from the ring bends by no more than one over that distance, or
            // over its distance from the axis. Between corners at one height a function that bends
            // by `k` strays by at most k/2 of the square of the radius of a ball round them, which
            // is at most a third of the longest side squared.
            let nearest = p.iter().map(|p| ring(*p).1).fold(f64::INFINITY, f64::min) - size;
            let (mut stray, mut bend) = (f64::INFINITY, 2.0 / minor);
            for _ in 0..3 {
                stray = bend / 2.0 * size * size / 3.0;
                bend = 1.0 / (minor - stray).min(nearest).max(minor / 4.0);
            }
            let good = nearest > minor / 4.0 && stray < minor / 2.0;
            let (_, least) = middle_of(out);
            Bound {
                out,
                // No point is farther from its nearest corner than the longest side over √3.
                veer: (bend * size * 0.6).min(1.0),
                spread: 1.0 / least.max(0.1),
                rim: if good { stray } else { 2.0 * (major + minor) },
                off,
                ..still
            }
        }
        Shape::Other => {
            let s = &face.surface;
            let uv = p.map(|p| s.project(p));
            let normal = |i: usize| s.normal(uv[i].x, uv[i].y);
            let out = [0, 1, 2].map(|i| facing(normal(i)));
            let hint = uv[0];
            let mut far: f64 = 0.0;
            for i in 0..=4u32 {
                for j in 0..=(4 - i) {
                    let (a, b) = (f64::from(i) / 4.0, f64::from(j) / 4.0);
                    let x = p[0] * a + p[1] * b + p[2] * (1.0 - a - b);
                    let (_, on, _) = s.project_near_at(x, hint);
                    far = far.max(on.dist(x));
                }
            }
            let (_, least) = middle_of(out);
            Bound {
                out,
                veer: (MEASURED * (1.0 - least * least).max(0.0).sqrt()).min(1.0),
                spread: 1.0 / least.max(0.1),
                rim: far * MEASURED,
                measured: true,
                ..still
            }
        }
    }
}

/// What a distance worked out in plain numbers may be short by.
fn slack(off: f64) -> f64 {
    off + 1e-12
}

/// The sides that only one triangle of a face has, with that triangle.
fn outer_sides(triangles: &[[u32; 3]]) -> Vec<(usize, u32, u32)> {
    let mut all: Vec<(u32, u32, usize)> = triangles
        .iter()
        .enumerate()
        .flat_map(|(k, t)| {
            (0..3).map(move |i| {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                (a.min(b), a.max(b), k)
            })
        })
        .collect();
    all.sort_unstable();
    all.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1))
        .filter(|c| c.len() == 1)
        .map(|c| (c[0].2, c[0].0, c[0].1))
        .collect()
}

/// Whether every side is gone along as often one way as the other.
fn closed(triangles: &[[u32; 3]]) -> bool {
    let mut all: Vec<(u32, u32, i32)> = triangles
        .iter()
        .flat_map(|t| {
            (0..3).map(move |i| {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                (a.min(b), a.max(b), if a < b { 1 } else { -1 })
            })
        })
        .collect();
    all.sort_unstable();
    all.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1))
        .all(|c| c.iter().map(|s| s.2).sum::<i32>() == 0)
}

/// Finds how sides meet at the corners, for [`Leaf::nook`] and [`Leaf::blunt`].
fn nooks(triangles: &[[u32; 3]], corners: usize, leaves: &mut [Leaf]) {
    let mut all: Vec<(u32, u32, usize, usize)> = triangles
        .iter()
        .enumerate()
        .flat_map(|(k, t)| {
            (0..3).map(move |i| {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                (a.min(b), a.max(b), k, i)
            })
        })
        .collect();
    all.sort_unstable();
    let mut marked = vec![false; corners];
    for side in all.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
        let goes_in = match *side {
            [(_, _, k, i), (_, _, l, j)] => {
                let (own, other) = (&leaves[k], &leaves[l]);
                let along = own.corners[(i + 1) % 3] - own.corners[i];
                // The other triangle goes along the side the other way.
                let ends = [
                    (own.out[i], other.out[(j + 1) % 3]),
                    (own.out[(i + 1) % 3], other.out[j]),
                ];
                ends.iter().any(|(n, m)| {
                    let sharp = n.dist(*m) > 1e-6;
                    sharp && along.dot(n.cross(*m)) <= 1e-9 * along.norm()
                })
            }
            // More than two sides along one line.
            _ => true,
        };
        if goes_in {
            (marked[side[0].0 as usize], marked[side[0].1 as usize]) = (true, true);
        }
    }
    let mut ways = std::collections::BTreeMap::<u32, Vec<Vec3>>::new();
    for (t, l) in triangles.iter().zip(leaves.iter()) {
        for (corner, out) in t.iter().zip(l.out) {
            ways.entry(*corner).or_default().push(out);
        }
    }
    // All of them lie on one side of a plane this far from the middle, and so does any mix.
    let least = |ways: &Vec<Vec3>| {
        let mut sides: Vec<Vec3> = Vec::new();
        for w in ways {
            if sides.iter().all(|s| s.dist(*w) > 1e-6) {
                sides.push(*w);
            }
        }
        let middle = sides.iter().fold(Vec3::ZERO, |m, w| m + *w).unit_or_zero();
        sides.iter().map(|w| w.dot(middle)).fold(1.0, f64::min)
    };
    let least: std::collections::BTreeMap<u32, f64> =
        ways.iter().map(|(k, w)| (*k, least(w))).collect();
    for (t, l) in triangles.iter().zip(leaves) {
        for (corner, nook) in t.iter().zip(&mut l.nook) {
            let c = least[corner].max(0.0);
            l.blunt = l.blunt.min(c);
            if marked[*corner as usize] {
                *nook = c;
            }
        }
    }
}

/// One corner of each lot of triangles that hang together.
fn sheets(corners: usize, triangles: &[[u32; 3]]) -> Vec<u32> {
    let mut root: Vec<u32> = (0..corners as u32).collect();
    fn top(root: &mut [u32], mut k: u32) -> u32 {
        while root[k as usize] != k {
            root[k as usize] = root[root[k as usize] as usize];
            k = root[k as usize];
        }
        k
    }
    for t in triangles {
        for k in [1, 2] {
            let (a, b) = (top(&mut root, t[0]), top(&mut root, t[k]));
            root[a.max(b) as usize] = a.min(b);
        }
    }
    let mut out: Vec<u32> = triangles.iter().map(|t| top(&mut root, t[0])).collect();
    out.sort_unstable();
    out.dedup();
    out
}

impl Skin {
    /// The skin of `b` with triangles no farther than `linear` from it, as the mesher takes that.
    pub fn new(ctx: &Ctx, b: &Brep, linear: f64) -> Result<Skin, NoSkin> {
        let options = MeshOptions::new(linear, TURN);
        let mesh = ctx::mesh::tessellate(ctx, b, &options).map_err(NoSkin::Kernel)?;
        if mesh.triangles.is_empty() || !closed(&mesh.triangles) {
            return Err(NoSkin::Open);
        }
        let mut shapes = vec![Shape::Other; b.face_count()];
        let mut leaves = Vec::with_capacity(mesh.triangles.len());
        let mut measured = false;
        for (f, range) in &mesh.faces {
            let face = b.face(*f);
            let shape = Shape::of(&face.surface);
            shapes[f.index()] = shape;
            let first = leaves.len();
            let triangles = &mesh.triangles[range.clone()];
            for t in triangles {
                let corners = t.map(|i| mesh.positions[i as usize]);
                let facet = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
                let got = bound(&shape, face, corners, facet.unit_or_zero());
                measured |= got.measured;
                leaves.push(Leaf {
                    corners,
                    bulge: got.bulge,
                    lift: got.lift.max(0.0),
                    spread: got.spread,
                    rim: got.rim,
                    off: got.off,
                    out: got.out,
                    veer: got.veer,
                    nook: [1.0; 3],
                    blunt: 1.0,
                    face: f.index() as u32,
                    flat: matches!(shape, Shape::Plane { .. }),
                });
            }
            let edges = face.loops.iter().flat_map(|l| &b.lp(*l).coedges);
            let edges: Vec<_> = edges.map(|c| b.edge(b.coedge(*c).edge)).collect();
            for (k, i, j) in outer_sides(triangles) {
                let (p, q) = (mesh.positions[i as usize], mesh.positions[j as usize]);
                let past = edges
                    .iter()
                    .filter_map(|e| shape.past_chord(e.curve.as_ref()?, e.range, p, q))
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                // A side that is on no edge as far as can be told: as much as the mesher allows.
                let (far, only_measured) = past.unwrap_or((linear * MEASURED, true));
                measured |= only_measured;
                let leaf = &mut leaves[first + k];
                leaf.rim = leaf.rim.max(far);
            }
        }
        nooks(&mesh.triangles, mesh.positions.len(), &mut leaves);
        let sheets = sheets(mesh.positions.len(), &mesh.triangles);
        let sheets = sheets.iter().map(|&k| mesh.positions[k as usize]).collect();
        Ok(Skin {
            nodes: tree(&leaves),
            leaves,
            shapes,
            sheets,
            measured,
        })
    }

    /// Whether the solid holds `p`, which must be farther from its surface than any of its
    /// triangles are: the angle they fill as seen from there. Each by the formula of A. Van Oosterom
    /// and J. Strackee, "The solid angle of a plane triangle", IEEE Transactions on Biomedical
    /// Engineering 30 (1983).
    pub fn holds(&self, p: Vec3) -> bool {
        let half = |l: &Leaf| {
            let [a, b, c] = l.corners.map(|q| q - p);
            let (x, y, z) = (a.norm(), b.norm(), c.norm());
            let below = x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y;
            a.dot(b.cross(c)).atan2(below)
        };
        let all: f64 = self.leaves.iter().map(half).sum();
        (all / std::f64::consts::TAU).abs() > 0.5
    }

    /// How far `p` is at least from the surface.
    pub fn away(&self, p: Vec3) -> f64 {
        let mut best = f64::INFINITY;
        let mut left = vec![(0usize, 0.0)];
        while let Some((k, far)) = left.pop() {
            if far >= best {
                continue;
            }
            let n = &self.nodes[k];
            if let Some(l) = n.leaf() {
                let l = &self.leaves[l];
                best = best.min((p.dist(nearest_on(&l.corners, p)) - l.most()).max(0.0));
                continue;
            }
            let mut next = n.next.map(|k| {
                let n = &self.nodes[k as usize];
                let (d, h) = ((p - n.middle).to_array(), n.half.to_array());
                let gap = [0, 1, 2].map(|k| (d[k].abs() - h[k]).max(0.0));
                (k as usize, Vec3::from_array(gap).norm())
            });
            if next[0].1 < next[1].1 {
                next.reverse();
            }
            left.extend(next);
        }
        best
    }

    /// The most a leaf's surface may be from its triangle.
    pub fn most(&self) -> f64 {
        self.leaves.iter().map(Leaf::most).fold(0.0, f64::max)
    }
}

/// Boxes in boxes: each lot of leaves is cut in two halves along the longer way of its middles.
fn tree(leaves: &[Leaf]) -> Vec<Node> {
    let ends = |l: &Leaf| {
        let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|u| {
            let at = l.corners.map(|c| c.dot(u));
            let hi = at[0].max(at[1]).max(at[2]) + l.reach(u);
            let lo = at[0].min(at[1]).min(at[2]) - l.reach(-u);
            (lo, hi)
        });
        (Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1))
    };
    let boxes: Vec<(Vec3, Vec3)> = leaves.iter().map(ends).collect();
    let least = |a: Vec3, b: Vec3| Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
    let most = |a: Vec3, b: Vec3| Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z));
    let mut order: Vec<u32> = (0..leaves.len() as u32).collect();
    let mut nodes: Vec<Node> = Vec::with_capacity(2 * leaves.len());
    // A lot of `order`, and the place its node goes in the one that holds it.
    let mut left = vec![(0, order.len(), None::<(usize, usize)>)];
    while let Some((from, to, holder)) = left.pop() {
        let lot = &mut order[from..to];
        let (lo, hi) = lot
            .iter()
            .map(|&k| boxes[k as usize])
            .reduce(|a, b| (least(a.0, b.0), most(a.1, b.1)))
            .expect("no lot is empty");
        let own = nodes.len();
        if let Some((node, side)) = holder {
            nodes[node].next[side] = own as u32;
        }
        let half = (hi - lo) / 2.0;
        // Widened by what the middle and the half are rounded by.
        let half = half + Vec3::new(1.0, 1.0, 1.0) * (1e-15 * (lo.max_abs() + hi.max_abs()));
        nodes.push(Node {
            middle: (lo + hi) / 2.0,
            half,
            next: [lot[0]; 2],
        });
        if lot.len() == 1 {
            continue;
        }
        let middle = |k: u32| {
            let (lo, hi) = boxes[k as usize];
            lo + hi
        };
        let (a, b) = lot
            .iter()
            .map(|&k| (middle(k), middle(k)))
            .reduce(|a, b| (least(a.0, b.0), most(a.1, b.1)))
            .expect("no lot is empty");
        let wide = (b - a).to_array();
        let k = (0..3)
            .max_by(|&i, &j| wide[i].total_cmp(&wide[j]).then(j.cmp(&i)))
            .expect("there are three");
        let by = |x: &u32, y: &u32| {
            let (p, q) = (middle(*x).to_array()[k], middle(*y).to_array()[k]);
            p.total_cmp(&q).then(x.cmp(y))
        };
        let cut = lot.len() / 2;
        lot.select_nth_unstable_by(cut, by);
        left.push((from + cut, to, Some((own, 1))));
        left.push((from, from + cut, Some((own, 0))));
    }
    nodes
}

impl Shape {
    /// Whether a surface of this shape stays where it is, as a whole, under any movement of `way`:
    /// no point of it ever leaves it. `way` is told in the solid's axes. Two that never move against
    /// each other are told as if they did not: there is nothing to be gained.
    pub fn slides_in_itself(&self, way: &crate::enclose::Way) -> bool {
        use crate::enclose::Way;
        let along = |a: Vec3, b: Vec3| a.cross(b).norm() <= 1e-12;
        let square = |a: Vec3, b: Vec3| a.dot(b).abs() <= 1e-12;
        let on_line = |p: Vec3, at: Vec3, axis: Vec3| from_axis(p, at, axis).1 <= 1e-9;
        match (*way, *self) {
            (Way::Straight { along: d }, Shape::Plane { normal }) => square(d, normal),
            (Way::Straight { along: d }, Shape::Cylinder { axis, .. }) => along(d, axis),
            (Way::Flat { normal: n }, Shape::Plane { normal }) => along(n, normal),
            (Way::Round { axis: a, .. }, Shape::Plane { normal }) => along(a, normal),
            (Way::Round { at: o, axis: a }, Shape::Sphere { at, .. }) => on_line(at, o, a),
            (
                Way::Round { at: o, axis: a },
                Shape::Cylinder { at, axis, .. }
                | Shape::Cone { at, axis, .. }
                | Shape::Torus { at, axis, .. },
            ) => along(a, axis) && on_line(at, o, a),
            _ => false,
        }
    }
}

/// `way` told in the axes that `by` takes the present ones to.
pub(crate) fn way_told_in(way: &crate::enclose::Way, by: &Transform) -> crate::enclose::Way {
    use crate::enclose::Way;
    match *way {
        Way::Still => Way::Still,
        Way::Straight { along } => Way::Straight {
            along: by.vector(along),
        },
        Way::Round { at, axis } => Way::Round {
            at: by.point(at),
            axis: by.vector(axis),
        },
        Way::Flat { normal } => Way::Flat {
            normal: by.vector(normal),
        },
        Way::Free => Way::Free,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::near::is_thin;
    use springrep::boolean::difference;
    use springrep::math::Frame;
    use springrep::primitive;

    fn skin(b: &Brep, linear: f64) -> Skin {
        Skin::new(&Ctx::new(), b, linear).unwrap()
    }

    fn block(from: [f64; 3], to: [f64; 3]) -> Brep {
        let from = Vec3::from_array(from);
        let at = Frame::new(from, Vec3::Z, Vec3::X).unwrap();
        primitive::block(&at, Vec3::from_array(to) - from, "block").unwrap()
    }

    #[test]
    fn no_point_of_the_surface_goes_past_what_its_triangle_is_told_to_reach() {
        let at = Frame::new(Vec3::new(3.0, -2.0, 1.0), Vec3::new(1.0, 2.0, 2.0), Vec3::X).unwrap();
        let round = [
            primitive::cylinder(&at, 4.0, 9.0, "a").unwrap(),
            primitive::cone(&at, 5.0, 2.0, 6.0, "a").unwrap(),
            primitive::sphere(&at, 3.0, "a").unwrap(),
            primitive::torus(&at, 7.0, 2.0, "a").unwrap(),
        ];
        let some = [
            Vec3::X,
            -Vec3::Y,
            Vec3::Z,
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-2.0, 1.0, 0.5),
            Vec3::new(0.3, -1.0, -2.0),
        ];
        for solid in &round {
            for linear in LEVELS.into_iter().take(3) {
                let s = skin(solid, linear);
                assert!(!s.measured);
                for l in &s.leaves {
                    let face = &solid.face(solid.face_ids().nth(l.face as usize).unwrap());
                    // On a cone a triangle stands for its points moved straight away from the axis,
                    // which is not where the surface is nearest.
                    let to_surface = |p: Vec3| {
                        if let Shape::Cone {
                            at,
                            axis,
                            radius,
                            slope,
                        } = s.shapes[l.face as usize]
                        {
                            let (way, _, along) = from_axis(p, at, axis);
                            return at + axis * along + way * (radius + slope * along);
                        }
                        let uv = face.surface.project(p);
                        face.surface.eval(uv.x, uv.y)
                    };
                    for (i, j) in [(1, 1), (4, 1), (1, 4), (2, 2), (3, 1), (5, 0), (0, 3)] {
                        let (a, b) = (f64::from(i) / 6.0, f64::from(j) / 6.0);
                        let [p, q, r] = l.corners;
                        let x = to_surface(p * a + q * b + r * (1.0 - a - b));
                        let mut ways: Vec<Vec3> = some.iter().filter_map(|u| u.unit()).collect();
                        ways.extend(l.out);
                        for u in ways {
                            let most = l.corners.iter().map(|c| c.dot(u));
                            let most = most.fold(f64::NEG_INFINITY, f64::max);
                            let past = x.dot(u) - most;
                            assert!(past <= l.reach(u) + 1e-12, "{past} {} {u:?}", l.reach(u));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn only_corners_that_go_into_the_solid_are_nooks() {
        let whole = block([0.0; 3], [4.0, 5.0, 6.0]);
        let all = skin(&whole, 0.01);
        assert!(all.leaves.iter().all(|l| l.nook == [1.0; 3]));
        // Three sides square to each other: the best of them has 1/√3 of the way between them.
        let least = 1.0 / 3.0f64.sqrt();
        assert!(all.leaves.iter().all(|l| (l.blunt - least).abs() < 1e-12));

        let step = difference(&whole, &block([2.0, -1.0, 3.0], [5.0, 6.0, 7.0])).unwrap();
        let mut ends = 0;
        for l in &skin(&step, 0.01).leaves {
            for (c, k) in l.corners.iter().zip(l.nook) {
                let inner = (c.x - 2.0).abs() < 1e-9 && (c.z - 3.0).abs() < 1e-9;
                assert_eq!(inner, k < 1.0, "{c:?} {k}");
                ends += usize::from(inner);
            }
        }
        assert!(ends >= 4);
    }

    #[test]
    fn how_far_a_point_is_and_what_is_thin() {
        let plate = skin(&block([0.0; 3], [10.0, 10.0, 0.03]), 0.01);
        assert!((plate.away(Vec3::new(5.0, 5.0, 0.01)) - 0.01).abs() < 1e-9);
        assert!((plate.away(Vec3::new(13.0, 5.0, 4.03)) - 5.0).abs() < 1e-9);
        assert!(is_thin(&plate, 0.04) && !is_thin(&plate, 0.02));
        assert!(!is_thin(
            &skin(&block([0.0; 3], [4.0, 5.0, 6.0]), 0.01),
            0.04
        ));
    }
}
