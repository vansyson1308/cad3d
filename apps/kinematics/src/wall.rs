//! What is read of the solids of a cam and its roller: the wall itself, and whether the two can only
//! ever meet where the roller rests on it.
//!
//! The wall is the outline that the plane of contact cuts from the cam's solid, taken from the solid
//! as it was built or read from a file, never from what it was drawn after.
//!
//! That the two share nothing is not taken for granted because one is a cam and the other its
//! roller. It is shown, for all angles at once, of the solids they have: all of the roller lies
//! within its radius of its axis, and between the roller's two ends the cam is one and the same
//! outline all the way through. The joint keeps the axis as far from that outline as the radius is,
//! so no point of the one is ever deeper in the other than the joint is off. Where the solids are not
//! of that kind, nothing is said here, and the pair is gone over as any other is.

use std::f64::consts::TAU;

use springrep::ctx::{self, Ctx};
use springrep::geom::{Curve as Edge, Surface};
use springrep::math::{Frame, Transform, Vec3};
use springrep::topo::{Brep, EdgeId, FaceId};

use crate::cam::{Cam, Curve, Fault, JOIN, Piece};
use crate::solve::SOLVED_MM;

/// Two directions are one within this, radians.
const ONE_WAY: f64 = 1e-9;
/// Heights that are this near, mm, are one: that of a flat end, worked out from its edges.
const END: f64 = 1e-9;

/// Why no wall could be read.
#[derive(Clone, Debug, PartialEq)]
pub enum NoWall {
    /// The plane of contact does not cut the solid.
    Missed,
    /// It cuts it in more than one piece, so that it is not told which the roller is on.
    InPieces,
    /// Part of the outline is neither straight nor round.
    Bent(&'static str),
    Broken(Fault),
    Kernel(springrep::Error),
}

/// Why it is not shown that a cam and its roller only meet at the wall.
#[derive(Clone, Debug, PartialEq)]
pub enum Unfit {
    /// Something of the roller is farther from its axis than it is round, by so much, mm.
    Wider(f64),
    /// No round wall of the roller has the radius that was told, at the height of contact.
    NoRim,
    /// A face of the roller, or of the cam where the roller goes, is of a kind that is not gone into.
    Face(&'static str),
    /// Between the ends of the roller the cam changes its outline: at this height, mm, from the
    /// plane of contact.
    Steps(f64),
}

/// The outer wall of `solid` in the plane through the origin of `on` square to its z, in its x and
/// y.
pub fn read(ctx: &Ctx, solid: &Brep, on: &Frame) -> Result<Curve, NoWall> {
    let cut = match ctx::measure::section_curves(ctx, solid, on.origin, on.z) {
        Ok(c) => c,
        Err(e) => return Err(NoWall::Kernel(e)),
    };
    let flat = |p: Vec3| {
        let l = on.to_local(p);
        [l.x, l.y]
    };
    let mut all = Vec::with_capacity(cut.len());
    for outline in &cut {
        let mut pieces = Vec::with_capacity(outline.len());
        for e in outline {
            let (from, to) = if e.reversed {
                (e.range.1, e.range.0)
            } else {
                e.range
            };
            pieces.push(match &e.curve {
                Edge::Line(l) => Piece::Line {
                    a: flat(l.origin + l.dir * from),
                    b: flat(l.origin + l.dir * to),
                },
                Edge::Circle(c) => {
                    // Its own angles run the same way or the other as the plane's.
                    let side = c.frame.z.dot(on.z).signum();
                    let x = c.frame.x;
                    let zero = x.dot(on.y).atan2(x.dot(on.x));
                    Piece::Arc {
                        center: flat(c.frame.origin),
                        radius: c.radius,
                        start: zero + side * from,
                        sweep: (side * (to - from)).clamp(-TAU, TAU),
                    }
                }
                other => return Err(NoWall::Bent(other.kind())),
            });
        }
        all.push(Curve::new(pieces).map_err(NoWall::Broken)?);
    }
    let area = |c: &Curve| c.area();
    all.sort_by(|a, b| area(b).total_cmp(&area(a)));
    let mut all = all.into_iter();
    let outer = all.next().ok_or(NoWall::Missed)?;
    // Whatever else was cut is a hole in it.
    if all.any(|c| outer.nearest(c.pieces()[0].ends()[0]).off > 0.0) {
        return Err(NoWall::InPieces);
    }
    Ok(outer)
}

/// A solid seen from a joint's frame.
struct Seen<'a> {
    b: &'a Brep,
    on: Frame,
}

impl Seen<'_> {
    fn is_along(&self, v: Vec3) -> bool {
        v.cross(self.on.z).norm() <= ONE_WAY
    }

    fn is_across(&self, v: Vec3) -> bool {
        v.dot(self.on.z).abs() <= ONE_WAY
    }

    /// How far a point is from the axis, and how high along it.
    fn at(&self, p: Vec3) -> (f64, f64) {
        let l = self.on.to_local(p);
        (l.x.hypot(l.y), l.z)
    }

    /// The least and the greatest height of an edge, and how far it goes from the axis at most.
    fn edge(&self, e: EdgeId) -> Result<([f64; 2], f64), Unfit> {
        let edge = self.b.edge(e);
        let ends = [edge.start, edge.end].map(|v| self.at(self.b.vertex(v).point));
        let (far, heights) = (ends[0].0.max(ends[1].0), [ends[0].1, ends[1].1]);
        let sorted = |h: [f64; 2]| [h[0].min(h[1]), h[0].max(h[1])];
        match &edge.curve {
            None | Some(Edge::Line(_)) => Ok((sorted(heights), far)),
            Some(Edge::Circle(c)) => {
                let (off, height) = self.at(c.frame.origin);
                let tilt = c.frame.z.cross(self.on.z).norm();
                let rise = c.radius * tilt;
                Ok(([height - rise, height + rise], off + c.radius))
            }
            Some(other) => Err(Unfit::Face(other.kind())),
        }
    }

    fn face(&self, f: FaceId) -> Result<([f64; 2], f64), Unfit> {
        let mut heights = [f64::INFINITY, f64::NEG_INFINITY];
        let mut far = 0.0_f64;
        for &l in &self.b.face(f).loops {
            for &c in &self.b.lp(l).coedges {
                let (h, r) = self.edge(self.b.coedge(c).edge)?;
                heights = [heights[0].min(h[0]), heights[1].max(h[1])];
                far = far.max(r);
            }
        }
        Ok((heights, far))
    }

    /// Between which heights all of a face lies, where that can be told from its edges or its shape.
    fn heights(&self, f: FaceId) -> Result<[f64; 2], Unfit> {
        let (edges, _) = self.face(f)?;
        match &self.b.face(f).surface {
            Surface::Plane(_) => Ok(edges),
            Surface::Cylinder(y) if self.is_along(y.frame.z) => Ok(edges),
            Surface::Cone(k) if self.is_along(k.frame.z) => Ok(edges),
            Surface::Cylinder(y) if self.is_across(y.frame.z) => {
                let (_, middle) = self.at(y.frame.origin);
                let [low, high] = [middle - y.radius, middle + y.radius];
                Ok([low.min(edges[0]), high.max(edges[1])])
            }
            other => Err(Unfit::Face(other.kind())),
        }
    }
}

/// Between which heights all of the solid of `s` lies.
fn span(s: &Seen) -> Result<[f64; 2], Unfit> {
    let mut all = [f64::INFINITY, f64::NEG_INFINITY];
    for f in s.b.face_ids() {
        let h = s.heights(f)?;
        all = [all[0].min(h[0]), all[1].max(h[1])];
    }
    Ok(all)
}

/// How deep the roller of `c` can ever be in the cam, mm, while the joint between them holds. The
/// roller's frame lies as `rel` has it in the cam's, but for where it is in the plane of contact.
pub fn seat(
    c: &Cam,
    cam: (&Brep, &Frame),
    roller: (&Brep, &Frame),
    rel: &Transform,
    gap: f64,
) -> Result<f64, Unfit> {
    // The roller: all of it within its radius, and round where the wall is.
    let seen = Seen {
        b: roller.0,
        on: *roller.1,
    };
    let up = if rel.r[2][2] < 0.0 { -1.0 } else { 1.0 };
    // Where the plane of contact is on it.
    let level = -rel.t.z * up;
    let thick = span(&Seen {
        b: cam.0,
        on: *cam.1,
    })?;
    let place = |h: f64| rel.t.z + up * h;
    let there = |h: [f64; 2]| [place(h[0]).min(place(h[1])), place(h[0]).max(place(h[1]))];
    let (mut most, mut rim, mut ends) = (0.0_f64, false, [f64::INFINITY, f64::NEG_INFINITY]);
    for f in roller.0.face_ids() {
        // What is wholly over the cam or under it, as the bar that carries the roller, may be as wide
        // as it likes. Every face that is left lies within the radius, so at each height of the cam
        // the edges of the cut do, and with them the cut.
        let h = there(seen.heights(f)?);
        if h[0] >= thick[1] + gap || h[1] <= thick[0] - gap {
            continue;
        }
        let (heights, far) = seen.face(f)?;
        ends = [ends[0].min(heights[0]), ends[1].max(heights[1])];
        most = most.max(far);
        match &roller.0.face(f).surface {
            // The farthest point of a flat face is on its edges.
            Surface::Plane(_) => {}
            Surface::Cylinder(y) if seen.is_along(y.frame.z) => {
                let (off, _) = seen.at(y.frame.origin);
                most = most.max(off + y.radius);
                rim |= off <= JOIN
                    && (y.radius - c.radius).abs() <= JOIN
                    && heights[0] < level
                    && level < heights[1];
            }
            // Of one about the axis too: its radius goes evenly from one end to the other.
            Surface::Cone(k) if seen.is_along(k.frame.z) && seen.at(k.frame.origin).0 <= JOIN => {}
            other => return Err(Unfit::Face(other.kind())),
        }
    }
    if most > c.radius + JOIN {
        return Err(Unfit::Wider(most - c.radius));
    }
    if !rim {
        return Err(Unfit::NoRim);
    }
    // The cam between the two ends of the roller, told in its own heights.
    let [low, high] = there(ends);
    // Beyond its own two ends there is nothing of it.
    let low = (low - gap - JOIN).max(thick[0] + END);
    let high = (high + gap + JOIN).min(thick[1] - END);
    let seen = Seen {
        b: cam.0,
        on: *cam.1,
    };
    let outside = |h: &[f64; 2]| h[1] <= low || h[0] >= high;
    for e in cam.0.edge_ids() {
        // One that no face uses is none of it.
        if cam.0.edge_uses(e).is_empty() {
            continue;
        }
        let straight = match &cam.0.edge(e).curve {
            Some(Edge::Line(l)) => seen.is_along(l.dir),
            _ => false,
        };
        if straight {
            // It may end in there, but then another edge begins there that is not.
            continue;
        }
        let (h, _) = seen.edge(e)?;
        if !outside(&h) {
            return Err(Unfit::Steps(h[0].max(low)));
        }
    }
    for f in cam.0.face_ids() {
        let (heights, _) = seen.face(f)?;
        let upright = match &cam.0.face(f).surface {
            Surface::Plane(p) => seen.is_across(p.frame.z),
            Surface::Cylinder(y) => seen.is_along(y.frame.z),
            // Between the heights of its edges, whichever way it leans.
            Surface::Cone(_) => false,
            other => return Err(Unfit::Face(other.kind())),
        };
        if !upright && !outside(&heights) {
            return Err(Unfit::Steps(heights[0].max(low)));
        }
    }
    let wider = (most - c.radius).max(0.0);
    Ok(wider + 2.0 * SOLVED_MM)
}
