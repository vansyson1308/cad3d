//! Whether what rests on a flat face touches it at every angle of the shaft, and not only at the
//! ones that were looked at.
//!
//! The solver keeps the joint's point in the joint's plane, so two parts that do not tilt against
//! each other keep every point of the one at its height over the other. A point of the one that lies
//! on a flat face of the other goes on lying there until it comes to the rim of that face. So for a
//! stretch of the shaft one point is proof enough that is farther from the rim than it gets in that
//! time, see [`Path::farthest`]. Another point may do for the next stretch.
//!
//! Where the parts tilt, two kinds of points are left: the joint's own, where there is material at
//! it, and the lowest one of a round nose about it. A nose that is a cylinder touches along a line.
//! As long as the parts turn about its axis only, each point of that axis keeps its height as the
//! joint's does, so the lowest point may be taken anywhere along it. A straight edge that is in line
//! with the joint's point is such a nose of no radius.

use std::sync::Arc;

use kinematics::enclose::{Path, Span};
use kinematics::solve::Solver;
use springrep::distance::{Nearest, Selection};
use springrep::geom::{Curve, Surface};
use springrep::math::Vec3;
use springrep::measure;
use springrep::tol;
use springrep::topo::{Brep, FaceId};

/// Two solids that are this near touch, mm.
pub(crate) const TOUCH: f64 = 1e-6;
/// How deep two parts may be in each other and still be told to touch, mm: no contact may be
/// declared deeper. That they are no deeper than declared is for the scan to say.
const PRESSED: f64 = 0.5;
/// Two figures of one solid that are this near are one, mm.
const SAME: f64 = 1e-9;
/// Taken off every way to a rim, mm. The kernel takes a point for one of the face that is outside it
/// by no more than `tol::LINEAR`, and such a point is that near to the rim: with this it is no proof.
const RIM: f64 = 10.0 * tol::LINEAR;
/// As a sine, how far two directions that are one may be apart.
const ONE_WAY: f64 = 1e-12;
/// Into how many pieces an edge is cut to find points on it, and a face each way.
const PIECES: usize = 16;
/// Into how many straight pieces a bent edge is cut where only the better of two points is sought.
const CHORDS: usize = 128;
/// How many of the points that look best are put to the kernel. Of a nose it is all that it is cut
/// into: what it seems to have to spare does not know of holes in the nose itself.
const TRIED: [usize; 2] = [4, PIECES + 4];

/// Faces of one solid that are of one piece of plane or of one round nose, and all its others.
struct Patch<'a> {
    on: Nearest<'a>,
    /// None where there are none: a ball is all of one face.
    others: Option<Nearest<'a>>,
}

impl<'a> Patch<'a> {
    fn new(solid: &'a Brep, faces: &[FaceId]) -> Option<Patch<'a>> {
        let others = solid.face_ids().filter(|f| !faces.contains(f));
        let others: Vec<FaceId> = others.collect();
        let near = |all: &[FaceId]| Nearest::of(solid, &Selection::faces(all.iter().copied())).ok();
        Some(Patch {
            on: near(faces)?,
            others: if others.is_empty() {
                None
            } else {
                Some(near(&others)?)
            },
        })
    }

    /// How far `p` can surely go without coming to anything of the solid that is not of this patch.
    /// None where `p` is not on it.
    fn room(&self, p: Vec3) -> Option<f64> {
        if self.on.to(p).ok()?.distance > SAME {
            return None;
        }
        match &self.others {
            Some(others) => Some(others.to(p).ok()?.distance - RIM),
            None => Some(f64::INFINITY),
        }
    }
}

/// A flat face that something can rest on, in the axes of its own part.
struct Ground<'a> {
    /// Out of the solid.
    normal: Vec3,
    /// How far along `normal` it is from the origin.
    height: f64,
    patch: Patch<'a>,
    /// Its rim in straight pieces, each with the face on its left as seen from outside.
    rim: Vec<[Vec3; 2]>,
}

impl Ground<'_> {
    /// How deep under the face `p` is, if it is near enough to it to touch.
    fn deep(&self, p: Vec3) -> Option<f64> {
        let deep = self.height - self.normal.dot(p);
        (-TOUCH..=PRESSED).contains(&deep).then_some(deep)
    }

    /// About how far it is from `p` to the rim, less than 0 outside the face. Good for finding what
    /// is worth asking for, and no proof of anything.
    fn about(&self, p: Vec3) -> f64 {
        let foot = p + self.normal * (self.height - self.normal.dot(p));
        let mut best = (f64::INFINITY, 1.0);
        for &[a, b] in &self.rim {
            let (along, off) = (b - a, foot - a);
            let t = (off.dot(along) / along.dot(along)).clamp(0.0, 1.0);
            let far = (off - along * t).norm();
            if far < best.0 {
                best = (far, along.cross(off).dot(self.normal));
            }
        }
        best.0.copysign(best.1)
    }

    /// How far a point that is at `p` now may go along the face, any way, and still be on it or in
    /// the material right under it. None where it is not there now.
    fn reach(&self, p: Vec3) -> Option<f64> {
        let deep = self.deep(p)?;
        // No other face is nearer to its foot than `room`: so much of the plane about the foot is
        // all face, and what is under it all material.
        let room = self.patch.room(p + self.normal * deep)?;
        let deep = deep.max(0.0);
        (room > deep).then(|| (room * room - deep * deep).sqrt())
    }
}

/// A round nose about the point of the joint.
struct Nose<'a> {
    /// 0 for a straight edge.
    radius: f64,
    /// Of a cylinder or an edge. A ball is round every way.
    axis: Option<Vec3>,
    /// The round faces. None for an edge, which has material wherever `along` names.
    patch: Option<Patch<'a>>,
    /// Where along the axis it may be asked, from the point of the joint.
    along: Vec<f64>,
    /// From where to where along the axis it is.
    ends: [f64; 2],
}

impl Nose<'_> {
    /// How far along the axis from `centre` the point `p` of the nose is, if it is one of it.
    fn place(&self, centre: Vec3, p: Vec3) -> Option<f64> {
        let (axis, off) = (self.axis?, p - centre);
        let along = axis.dot(off);
        let out = (off - axis * along).norm();
        ((out - self.radius).abs() <= TOUCH).then_some(along)
    }
}

/// One of the two parts, with all that can rest or be rested on.
struct Side<'a> {
    body: usize,
    grounds: Vec<Ground<'a>>,
    /// Points of the solid that may lie on the other one.
    feet: Vec<Vec3>,
    /// The point of the joint, where the solid has material at it.
    point: Option<Vec3>,
}

impl<'a> Side<'a> {
    /// The part `body`, which is `solid`, with a joint whose plane is square to `normal`.
    fn new(body: usize, solid: &'a Brep, normal: Vec3) -> Side<'a> {
        let (mut planes, mut feet) = (Vec::<(Vec3, f64, Vec<FaceId>)>::new(), Vec::new());
        for f in solid.face_ids() {
            let face = solid.face(f);
            let Surface::Plane(p) = &face.surface else {
                continue;
            };
            if p.frame.z.cross(normal).norm() > ONE_WAY {
                continue;
            }
            let out = if face.reversed { -p.frame.z } else { p.frame.z };
            let height = out.dot(p.frame.origin);
            let one = |q: &&mut (Vec3, f64, Vec<FaceId>)| {
                q.0.dot(out) > 0.0 && (q.1 - height).abs() <= SAME
            };
            match planes.iter_mut().find(one) {
                Some(q) => q.2.push(f),
                None => planes.push((out, height, vec![f])),
            }
            feet.extend(points(solid, f));
        }
        let ground = |(normal, height, faces): (Vec3, f64, Vec<FaceId>)| {
            let patch = Patch::new(solid, &faces)?;
            Some(Ground {
                normal,
                height,
                patch,
                rim: rim(solid, &faces),
            })
        };
        Side {
            body,
            grounds: planes.into_iter().filter_map(ground).collect(),
            feet,
            point: None,
        }
    }
}

/// Points all over a flat face and along its edges.
fn points(solid: &Brep, f: FaceId) -> Vec<Vec3> {
    let inner = measure::face_samples(solid, f, PIECES);
    let mut all: Vec<Vec3> = inner.into_iter().map(|p| p.0).collect();
    for &l in &solid.face(f).loops {
        for &c in &solid.lp(l).coedges {
            let e = solid.edge(solid.coedge(c).edge);
            let Some(curve) = &e.curve else { continue };
            let (from, to) = e.range;
            let at = |k: usize| from + (to - from) * k as f64 / PIECES as f64;
            all.extend((0..PIECES).map(|k| curve.eval(at(k))));
        }
    }
    all
}

/// The rim of `faces`, which are all of one plane, in straight pieces.
fn rim(solid: &Brep, faces: &[FaceId]) -> Vec<[Vec3; 2]> {
    let mut all = Vec::new();
    for &f in faces {
        for &l in &solid.face(f).loops {
            for &c in &solid.lp(l).coedges {
                let co = solid.coedge(c);
                let uses = solid.edge_uses(co.edge);
                let Some(curve) = &solid.edge(co.edge).curve else {
                    continue;
                };
                // Between two of the faces there is no rim.
                if uses.iter().all(|&u| faces.contains(&solid.coedge_face(u))) {
                    continue;
                }
                let (from, to) = solid.edge(co.edge).range;
                let pieces = if matches!(curve, Curve::Line(_)) {
                    1
                } else {
                    CHORDS
                };
                let at = |k: usize| curve.eval(from + (to - from) * k as f64 / pieces as f64);
                let ends = (0..pieces).map(|k| [at(k), at(k + 1)]);
                all.extend(ends.map(|[a, b]| if co.reversed { [b, a] } else { [a, b] }));
            }
        }
    }
    all
}

/// What proves that two parts touch over a stretch.
#[derive(Clone, Copy, Debug)]
enum Proof {
    /// A foot of one side, 0 or 1, on a ground of the other.
    Foot(usize, usize, usize),
    /// The point of the joint on a ground.
    Point(usize),
    /// A nose, asked at one of its places, on a ground.
    Nose(usize, usize, usize),
}

/// Two parts of which one rests on a flat face of the other.
pub(crate) struct Rest<'a> {
    solver: &'a Solver,
    /// The part with the plane and the one with the point.
    sides: [Side<'a>; 2],
    /// Out of the plane, in the axes of the first part.
    normal: Vec3,
    /// The point of the joint, in the axes of the second part.
    centre: Vec3,
    noses: Vec<Nose<'a>>,
    /// What did last, and is tried first.
    last: Option<Proof>,
}

/// How the two parts stand and go in one stretch.
struct Now<'s> {
    span: &'s Span,
    /// How each side goes as seen from the other, in the axes of the world.
    goes: [Path; 2],
    /// Neither tilts against the plane.
    level: bool,
}

impl<'a> Rest<'a> {
    /// The joint `k`, whose parts are `solids`, by how they stand in `first`.
    pub fn new(solver: &'a Solver, k: usize, solids: [&'a Arc<Brep>; 2], first: &Span) -> Rest<'a> {
        let j = &solver.mechanism().joints[k];
        let [a, b] = [first.place(j.a), first.place(j.b)];
        let normal = j.on_a.z;
        let over_there = b.inverse().vector(a.vector(normal));
        let centre = j.on_b.origin;
        let mut sides = [
            Side::new(j.a, solids[0], normal),
            Side::new(j.b, solids[1], over_there),
        ];
        let at = Nearest::solid(solids[1]).and_then(|n| n.to(centre));
        sides[1].point = at.is_ok_and(|c| c.distance <= SAME).then_some(centre);
        Rest {
            solver,
            sides,
            normal,
            centre,
            noses: noses(solids[1], centre),
            last: None,
        }
    }

    /// Takes in where the two were found to touch, in the axes of the part that has the plane.
    pub fn met(&mut self, s: &Span, on: [Vec3; 2]) {
        let [a, b] = [0, 1].map(|k| s.place(self.sides[k].body));
        let there = b.inverse().point(a.point(on[1]));
        self.sides[0].feet.push(on[0]);
        self.sides[1].feet.push(there);
        for nose in self.noses.iter_mut().filter(|n| n.patch.is_some()) {
            nose.along.extend(nose.place(self.centre, there));
        }
    }

    /// Whether the two are proved to touch at every angle of `s`. Where not, a shorter stretch may
    /// do, or they may be apart.
    pub fn holds(&mut self, s: &Span) -> bool {
        let [a, b] = [0, 1].map(|k| self.sides[k].body);
        let normal = s.place(a).vector(self.normal);
        let goes = [s.path(self.solver, b, a), s.path(self.solver, a, b)];
        let now = Now {
            level: goes[1].turns_about(normal),
            goes,
            span: s,
        };
        let enough = |p: &Proof| self.spare(&now, *p).is_some_and(|by| by > 0.0);
        if self.last.as_ref().is_some_and(enough) {
            return true;
        }
        let found = self.likely(&now).into_iter().find(enough);
        self.last = found.or(self.last);
        found.is_some()
    }

    /// What may do as a proof over the stretch `now`, the best first.
    fn likely(&self, now: &Now) -> Vec<Proof> {
        let mut all = Vec::new();
        let mut lines: Vec<(f64, Proof)> = Vec::new();
        let [a, b] = [0, 1].map(|k| now.span.place(self.sides[k].body));
        for (g, ground) in self.sides[0].grounds.iter().enumerate() {
            all.extend(self.sides[1].point.map(|_| Proof::Point(g)));
            let out = a.vector(ground.normal);
            for (n, nose) in self.noses.iter().enumerate() {
                let slides = nose.radius * now.goes[1].turn();
                for (k, &s) in nose.along.iter().enumerate() {
                    let centre = b.point(self.centre + nose.axis.map_or(Vec3::ZERO, |x| x * s));
                    let p = a.inverse().point(centre - out * nose.radius);
                    if ground.deep(p).is_none() {
                        continue;
                    }
                    let by = ground.about(p) - now.goes[1].farthest(centre, 0.0);
                    let by = by
                        .min(s - nose.ends[0] - slides)
                        .min(nose.ends[1] - s - slides);
                    lines.push((by, Proof::Nose(n, g, k)));
                }
            }
        }
        all.extend(best(lines, TRIED[1]));
        if !now.level {
            return all;
        }
        let mut feet: Vec<(f64, Proof)> = Vec::new();
        for side in [1, 0] {
            let [own, other] = [side, 1 - side].map(|k| now.span.place(self.sides[k].body));
            let (rel, goes) = (own.then(&other.inverse()), &now.goes[side]);
            for (f, &w) in self.sides[side].feet.iter().enumerate() {
                let p = rel.point(w);
                for (g, ground) in self.sides[1 - side].grounds.iter().enumerate() {
                    if ground.deep(p).is_none() {
                        continue;
                    }
                    let by = ground.about(p) - goes.farthest(own.point(w), 0.0);
                    feet.push((by, Proof::Foot(side, f, g)));
                }
            }
        }
        all.extend(best(feet, TRIED[0]));
        all
    }

    /// How much farther than it has to a point of proof `p` could go over the stretch `now`, mm.
    /// None where it is no proof.
    fn spare(&self, now: &Now, p: Proof) -> Option<f64> {
        let place = |side: usize| now.span.place(self.sides[side].body);
        // `w` in the axes of `side`, on ground `g` of the other.
        let on = |side: usize, w: Vec3, g: usize| {
            let there = place(side).point(w);
            let reach =
                self.sides[1 - side].grounds[g].reach(place(1 - side).inverse().point(there))?;
            Some(reach - now.goes[side].farthest(there, 0.0))
        };
        match p {
            Proof::Foot(side, f, g) if now.level => on(side, self.sides[side].feet[f], g),
            Proof::Foot(..) => None,
            Proof::Point(g) => on(1, self.sides[1].point?, g),
            Proof::Nose(n, g, k) => {
                let (nose, goes) = (&self.noses[n], &now.goes[1]);
                let out = place(0).vector(self.sides[0].grounds[g].normal);
                let mut centre = self.centre;
                if let Some(axis) = nose.axis {
                    centre += axis * nose.along[k];
                    let axis = place(1).vector(axis);
                    // It rolls on a line along its axis, which has to stay along the ground.
                    if !goes.turns_about(axis) || axis.dot(out).abs() > ONE_WAY {
                        return None;
                    }
                }
                let down = place(1).inverse().vector(out) * -nose.radius;
                // The lowest point goes along the nose as the part turns, and as the centre over it
                // goes along the ground.
                let w = centre + down;
                let room = match &nose.patch {
                    Some(patch) => patch.room(w)? - nose.radius * goes.turn(),
                    None => f64::INFINITY,
                };
                let there = place(1).point(w);
                let ground = &self.sides[0].grounds[g];
                let reach = ground.reach(place(0).inverse().point(there))?;
                Some(room.min(reach - goes.farthest(place(1).point(centre), 0.0)))
            }
        }
    }
}

/// Those of `all` that have most to spare as it seems, the best first and no more than `most`.
fn best(mut all: Vec<(f64, Proof)>, most: usize) -> impl Iterator<Item = Proof> {
    all.retain(|p| p.0 > 0.0);
    all.sort_by(|x, y| y.0.total_cmp(&x.0));
    all.into_iter().take(most).map(|p| p.1)
}

/// The balls and cylinders of `solid` that are round about `centre`, and its straight edges that are
/// in line with it.
fn noses(solid: &Brep, centre: Vec3) -> Vec<Nose<'_>> {
    let mut found: Vec<(f64, Option<Vec3>, Vec<FaceId>)> = Vec::new();
    for f in solid.face_ids() {
        let (radius, axis) = match &solid.face(f).surface {
            Surface::Sphere(s) if s.frame.origin.dist(centre) <= SAME => (s.radius, None),
            Surface::Cylinder(c) if (centre - c.frame.origin).cross(c.frame.z).norm() <= SAME => {
                (c.radius, Some(c.frame.z))
            }
            _ => continue,
        };
        let one = |n: &&mut (f64, Option<Vec3>, Vec<FaceId>)| {
            let along = match (n.1, axis) {
                (None, None) => true,
                (Some(a), Some(b)) => a.cross(b).norm() <= ONE_WAY,
                _ => false,
            };
            along && (n.0 - radius).abs() <= SAME
        };
        match found.iter_mut().find(one) {
            Some(n) => n.2.push(f),
            None => found.push((radius, axis, vec![f])),
        }
    }
    let nose = |(radius, axis, faces): (f64, Option<Vec3>, Vec<FaceId>)| {
        let patch = Some(Patch::new(solid, &faces)?);
        let (mut along, mut ends) = (vec![0.0], [f64::NEG_INFINITY, f64::INFINITY]);
        if let Some(axis) = axis {
            let all = faces.iter().flat_map(|&f| points(solid, f));
            let all = all.map(|p| axis.dot(p - centre));
            let (from, to) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(from, to), s| {
                (from.min(s), to.max(s))
            });
            let at = |k: usize| from + (to - from) * (k as f64 + 0.5) / PIECES as f64;
            along.extend((0..PIECES).map(at));
            ends = [from, to];
        }
        Some(Nose {
            radius,
            axis,
            patch,
            along,
            ends,
        })
    };
    let mut all: Vec<Nose> = found.into_iter().filter_map(nose).collect();
    for e in solid.edge_ids() {
        let edge = solid.edge(e);
        let Some(line @ Curve::Line(_)) = &edge.curve else {
            continue;
        };
        let (from, to) = edge.range;
        let [a, b] = [from, to].map(|t| line.eval(t) - centre);
        let Some(axis) = (b - a).unit().filter(|x| a.cross(*x).norm() <= SAME) else {
            continue;
        };
        let at = |k: usize| axis.dot(a + (b - a) * (k as f64 / PIECES as f64));
        all.push(Nose {
            radius: 0.0,
            axis: Some(axis),
            patch: None,
            along: (0..=PIECES).map(at).collect(),
            ends: [f64::NEG_INFINITY, f64::INFINITY],
        });
    }
    all
}
