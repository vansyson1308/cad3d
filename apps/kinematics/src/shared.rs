//! What two bodies share at one angle, held against the contacts that were told of: whether all of it
//! lies in one of them, and no deeper than that allows.
//!
//! How deep a shared point is, is how far it is from the surface of either body, the farther of the
//! two. Shapes that press on each other share a thin lump with the skin of the one on its one side
//! and that of the other on its other side. So take a way to go through every point of the lump: along
//! one line, straight away from an axis, or straight away from a centre. Where all sides of the lump
//! that look forward along it are the one body's and all that look back are the other's, each shared
//! point has the one's surface ahead of it and the other's behind it, and lies from both no farther
//! than the lump is thick that way. That is a bound from above, for lumps of this kind only.
//!
//! From below the depth is known by any one point. Where neither will do, nothing is said.

use springrep::boolean::solids_of;
use springrep::ctx::{self, Ctx};
use springrep::distance::Nearest;
use springrep::math::{Transform, Vec3};
use springrep::topo::Brep;

use crate::near::{Place, to_origin};
use crate::skin::{Leaf, MEASURED, Shape, Skin, nearest_on};

/// How near a point has to be to a body's surface to lie on it, mm.
const ON: f64 = 10.0 * springrep::tol::LINEAR;
/// Triangles are taken no farther from what is shared than this part of the depth that is allowed.
const PART: f64 = 1.0 / 64.0;
/// Nor finer or coarser than this, mm.
const FINE: (f64, f64) = (2e-5, 2e-3);
/// At so many points of a lump it is looked how deep they are.
const POINTS: usize = 512;
/// So many ways through a lump are tried.
const WAYS: usize = 12;

/// One lump of what is shared, as a ball round it in the axes of the first body, and how far within
/// its contact it lies on all sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lump {
    pub centre: Vec3,
    pub radius: f64,
    pub room: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Held {
    /// All of it lies in the contacts, and no point is deeper than this.
    Meant { depth: f64, lumps: Vec<Lump> },
    /// Some of it lies outside of them, or is deeper than allowed.
    Past,
    /// Neither could be shown.
    Unsure,
}

/// The same for one lump.
enum Known {
    Meant(f64, Lump),
    Past,
    Unsure,
}

/// The two bodies in their own axes, with `rel` taking the second's to the first's.
pub(crate) struct Two<'a> {
    pub ctx: &'a Ctx,
    pub breps: [&'a Brep; 2],
    pub skins: [&'a Skin; 2],
    pub rel: Transform,
}

/// A way to go through every point.
#[derive(Clone, Copy, Debug)]
enum Fibre {
    Along(Vec3),
    /// Straight away from the axis.
    From(Vec3, Vec3),
    /// Straight away from the centre.
    Out(Vec3),
}

impl Fibre {
    /// Where `p` lies on its way, and which way that goes there.
    fn at(&self, p: Vec3) -> (f64, Vec3) {
        let away = match *self {
            Fibre::Along(u) => return (p.dot(u), u),
            Fibre::From(at, axis) => p - at - axis * (p - at).dot(axis),
            Fibre::Out(at) => p - at,
        };
        (away.norm(), away.unit_or_zero())
    }

    /// The same all over a surface of this shape, where it is.
    fn level(&self, shape: &Shape) -> Option<f64> {
        let near = |a: Vec3, b: Vec3| a.dist(b) <= 1e-9;
        match (*self, *shape) {
            (
                Fibre::From(at, axis),
                Shape::Cylinder {
                    at: o,
                    axis: a,
                    radius,
                },
            ) => {
                let across = o - at - axis * (o - at).dot(axis);
                (a.cross(axis).norm() <= 1e-12 && near(across, Vec3::ZERO)).then_some(radius)
            }
            (Fibre::Out(at), Shape::Sphere { at: o, radius }) => near(o, at).then_some(radius),
            _ => None,
        }
    }

    /// Least and most of where the surface that `l` stands for lies on its way.
    fn range(&self, l: &Leaf, shape: &Shape) -> (f64, f64) {
        if let Some(level) = self.level(shape) {
            return (level - l.off, level + l.off);
        }
        let ends = l.corners.map(|c| self.at(c).0);
        let most = ends.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let least = ends.into_iter().fold(f64::INFINITY, f64::min);
        match *self {
            Fibre::Along(u) => (least - l.reach(-u), most + l.reach(u)),
            Fibre::Out(at) => {
                let least = at.dist(nearest_on(&l.corners, at));
                (least - l.most(), most + l.most())
            }
            Fibre::From(at, axis) => {
                // Seen along the axis.
                let x = axis.any_perpendicular();
                let y = axis.cross(x);
                let flat = l.corners.map(|c| [(c - at).dot(x), (c - at).dot(y)]);
                (to_origin(flat) - l.most(), most + l.most())
            }
        }
    }

    /// Which way all of the surface that `l` stands for looks: forward along the way, back, or
    /// square to it. `None` where it may do more than one.
    fn side(&self, l: &Leaf) -> Option<i8> {
        let ways = l.corners.map(|c| self.at(c).1);
        // Both the way out of the surface and the way through it are, in between, mixes of what they
        // are at the corners. Off the triangle, on the surface itself, the way through turns a little.
        let slack = match self {
            Fibre::Along(_) => l.veer,
            _ if l.flat => l.veer,
            _ => {
                let near = l.corners.map(|c| self.at(c).0);
                let near = near.into_iter().fold(f64::INFINITY, f64::min);
                l.veer + 2.0 * l.most() / near.max(f64::MIN_POSITIVE)
            }
        };
        let all = || l.out.iter().flat_map(|n| ways.iter().map(|w| n.dot(*w)));
        let small = 1e-9;
        if slack <= small && all().all(|c| c.abs() <= small) {
            return Some(0);
        }
        if all().all(|c| c > slack + small) {
            Some(1)
        } else if all().all(|c| c < -slack - small) {
            Some(-1)
        } else {
            None
        }
    }
}

/// How deep all points of `lump` are at most, by the ways through it that are likely ones. `on` says
/// for each of its faces which body's surface it lies on.
fn depth(lump: &Skin, on: &[[bool; 2]]) -> f64 {
    let mut ways: Vec<Fibre> = Vec::new();
    // Along the push: the sum of all of one body's surface there.
    let push = lump.leaves.iter().fold(Vec3::ZERO, |sum, l| {
        let [a, b, c] = l.corners;
        match on[l.face as usize] {
            [true, false] => sum + (b - a).cross(c - a),
            _ => sum,
        }
    });
    ways.extend(push.unit().map(Fibre::Along));
    for s in &lump.shapes {
        ways.push(match *s {
            Shape::Plane { normal } => Fibre::Along(normal),
            Shape::Cylinder { at, axis, .. }
            | Shape::Cone { at, axis, .. }
            | Shape::Torus { at, axis, .. } => Fibre::From(at, axis),
            Shape::Sphere { at, .. } => Fibre::Out(at),
            Shape::Other => continue,
        });
    }
    ways.truncate(WAYS);
    let through = |way: &Fibre| -> Option<f64> {
        let (mut ahead, mut behind) = (f64::NEG_INFINITY, f64::INFINITY);
        // Whose surface may be ahead, and whose behind.
        let (mut front, mut back) = ([true; 2], [true; 2]);
        let mut both = false;
        for l in &lump.leaves {
            let own = on[l.face as usize];
            let (least, most) = way.range(l, &lump.shapes[l.face as usize]);
            if !matches!(way, Fibre::Along(_)) && least <= 0.0 {
                return None;
            }
            match way.side(l) {
                Some(0) => continue,
                Some(1) => {
                    front = [front[0] && own[0], front[1] && own[1]];
                    ahead = ahead.max(most);
                }
                Some(_) => {
                    back = [back[0] && own[0], back[1] && own[1]];
                    behind = behind.min(least);
                }
                None if own == [true; 2] => {
                    (ahead, behind) = (ahead.max(most), behind.min(least));
                }
                None => return None,
            }
            both |= own == [true; 2];
        }
        let parted = front[0] && back[1] || front[1] && back[0];
        // A side that lies on both is only known to lie so near to each.
        parted.then_some(ahead - behind + if both { ON } else { 0.0 })
    };
    ways.iter()
        .filter_map(through)
        .fold(f64::INFINITY, f64::min)
}

impl Two<'_> {
    /// What the two share, held against `places`, in the axes of the first body, and the depth
    /// `allowed` there.
    pub fn held(&self, places: &[Place], allowed: f64) -> springrep::Result<Held> {
        let mut placed = self.breps[1].clone();
        placed.transform(&self.rel);
        let both = ctx::boolean::intersection(self.ctx, self.breps[0], &placed)?;
        let fine = (allowed * PART).clamp(FINE.0, FINE.1);
        let fine = if fine > FINE.0 {
            vec![fine, FINE.0]
        } else {
            vec![fine]
        };
        let (mut deepest, mut lumps, mut unsure) = (0.0f64, Vec::new(), false);
        for s in both.solid_ids() {
            let lump = solids_of(&both, &[s]);
            // Finer triangles are only made where the first cannot tell.
            let mut known = Known::Unsure;
            for &fine in &fine {
                known = self.lump(&lump, fine, places, allowed)?;
                if !matches!(known, Known::Unsure) {
                    break;
                }
            }
            match known {
                Known::Past => return Ok(Held::Past),
                Known::Unsure => unsure = true,
                Known::Meant(deep, lump) => {
                    deepest = deepest.max(deep);
                    lumps.push(lump);
                }
            }
        }
        Ok(if unsure {
            Held::Unsure
        } else {
            Held::Meant {
                depth: deepest,
                lumps,
            }
        })
    }

    /// One lump of what is shared, by triangles as `fine` as told.
    fn lump(
        &self,
        lump: &Brep,
        fine: f64,
        places: &[Place],
        allowed: f64,
    ) -> springrep::Result<Known> {
        let Ok(skin) = Skin::new(self.ctx, lump, fine) else {
            return if self.ctx.is_canceled() {
                Err(springrep::Error::Canceled)
            } else {
                Ok(Known::Unsure)
            };
        };
        // The corners lie on what is shared.
        let mut corners = skin.leaves.iter().flat_map(|l| l.corners);
        if corners.any(|p| places.iter().all(|place| place.within(p) < -ON)) {
            return Ok(Known::Past);
        }
        let room = |place: &Place| {
            let least = |l: &Leaf| {
                let least = l.corners.map(|p| place.within(p));
                least.into_iter().fold(f64::INFINITY, f64::min) - l.most()
            };
            skin.leaves.iter().map(least).fold(f64::INFINITY, f64::min)
        };
        let room = places.iter().map(room).fold(f64::NEG_INFINITY, f64::max);
        let deep = match self.sides(lump, &skin)? {
            Some(on) => depth(&skin, &on),
            None => f64::INFINITY,
        };
        if deep > allowed && self.is_deeper(&skin, allowed)? {
            return Ok(Known::Past);
        }
        if deep > allowed || room <= 0.0 {
            return Ok(Known::Unsure);
        }
        let n = &skin.nodes[0];
        let lump = Lump {
            centre: n.middle,
            radius: n.half.norm(),
            room,
        };
        Ok(Known::Meant(deep, lump))
    }

    /// For each face of `lump` whose surface it lies on. `None` where some lies on neither.
    fn sides(&self, lump: &Brep, skin: &Skin) -> springrep::Result<Option<Vec<[bool; 2]>>> {
        let back = self.rel.inverse();
        let mut on = vec![[false; 2]; lump.face_count()];
        for f in lump.face_ids() {
            let area = |l: &&Leaf| {
                let [a, b, c] = l.corners;
                (b - a).cross(c - a).norm2()
            };
            let own = skin.leaves.iter().filter(|l| l.face as usize == f.index());
            let Some(widest) = own.max_by(|x, y| area(x).total_cmp(&area(y))) else {
                return Ok(None);
            };
            let [a, b, c] = widest.corners;
            let surface = &lump.face(f).surface;
            let uv = surface.project((a + b + c) / 3.0);
            let p = surface.eval(uv.x, uv.y);
            for (k, p) in [p, back.point(p)].into_iter().enumerate() {
                let near = ctx::measure::face_at(self.ctx, self.breps[k], p)?;
                on[f.index()][k] = near.is_some_and(|(_, far)| far <= ON);
            }
            if on[f.index()] == [false; 2] {
                return Ok(None);
            }
        }
        Ok(Some(on))
    }

    /// Whether some point of `lump` is seen to be deeper than `allowed` in either body.
    fn is_deeper(&self, lump: &Skin, allowed: f64) -> springrep::Result<bool> {
        let back = self.rel.inverse();
        // Each point with how far it may be off the lump. The corners, and the points nearest to the axes about which the lump is round: where a
        // round side presses on a flat one the deepest lies under the middle of it.
        let axes: Vec<(Vec3, Vec3)> = lump
            .shapes
            .iter()
            .filter_map(|s| match *s {
                Shape::Cylinder { at, axis, .. } => Some((at, axis)),
                Shape::Sphere { at, .. } => Some((at, Vec3::ZERO)),
                _ => None,
            })
            .take(WAYS)
            .collect();
        let feet = lump.leaves.iter().filter(|l| l.flat).flat_map(|l| {
            let axes = &axes;
            axes.iter().map(|&(at, axis)| {
                let middle = (l.corners[0] + l.corners[1] + l.corners[2]) / 3.0;
                let foot = nearest_on(&l.corners, at + axis * (middle - at).dot(axis));
                (foot, l.most())
            })
        });
        let feet: Vec<(Vec3, f64)> = feet.collect();
        let corners = lump.leaves.iter();
        let corners = corners.flat_map(|l| l.corners.map(|c| (c, l.off)));
        let corners: Vec<(Vec3, f64)> = corners.collect();
        let step = |all: &[(Vec3, f64)]| all.len().div_ceil(POINTS / 2).max(1);
        let some = feet.iter().step_by(step(&feet));
        let some = some.chain(corners.iter().step_by(step(&corners)));
        // The farthest from each surface, as far as the triangles tell.
        let mut best = [(0.0, Vec3::ZERO, 0.0); 2];
        for &(p, off) in some {
            for (k, own) in [p, back.point(p)].into_iter().enumerate() {
                let far = self.skins[k].away(own) - off;
                if far > allowed + ON {
                    return Ok(true);
                }
                if far > best[k].0 {
                    best[k] = (far, own, off);
                }
            }
        }
        for (k, (far, p, off)) in best.into_iter().enumerate() {
            if far + MEASURED * self.skins[k].most() <= allowed {
                continue;
            }
            let far = Nearest::boundary(self.breps[k])?.to(p)?.distance - off;
            if far > allowed + ON {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
