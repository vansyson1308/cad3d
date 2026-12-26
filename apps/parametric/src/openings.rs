//! What stands open in a finished part: round holes and slots, and round walls that turn out to be
//! neither. An opening is told by the wall that runs round it and the mouths at its two ends, from
//! the faces and edges of the solid and exact cuts through it, never by how many round faces there
//! are: one bore may lie in several, and a bore that lost a side to the edge of the part still has
//! one. Where that settles nothing it says so.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use springrep::{
    Error,
    ctx::{self, Ctx},
    distance::Selection,
    geom::{Curve, Surface},
    math::{Aabb, Frame, Vec2, Vec3},
    measure::SliceCurve,
    mesh::{Mesh, MeshOptions},
    rays::{Rays, Side},
    topo::{Brep, CoedgeId, EdgeId, FaceId, VertexId},
};

use crate::sketch::{self, Edge, Ring};

/// Two walls are of one cylinder, and a point lies on an axis, within this, mm.
pub(crate) const SAME: f64 = 1e-6;
/// Two directions are one where the sine between them is no more.
const PARALLEL: f64 = 1e-9;
/// Two faces run on into each other where their normals are no farther apart.
const SMOOTH: f64 = 1e-6;
/// How many points of an edge are looked at where its curve has no closed form for what is asked.
const POINTS: usize = 64;
/// The most heights one wall is cut at.
const MAX_CUTS: usize = 24;
/// Two walls face each other where the cosine between their normals is below its opposite: within
/// about 11° of parallel. What [`springrep::probe`] goes by.
const FACING: f64 = 0.98;
/// The same for two flat faces that do not meet: they bound a wall that grows thicker one way, as
/// long as they open by less than 45°. A chamfer of 45° is no such thing.
const WEDGE: f64 = std::f64::consts::FRAC_1_SQRT_2 + 1e-9;
/// The most pairs of triangles looked at for one pair of faces.
const MAX_TRIANGLES: usize = 400_000;

/// Why something was not found out.
pub(crate) enum No {
    Canceled,
    Unclear(String),
}

impl From<Error> for No {
    fn from(e: Error) -> No {
        match e {
            Error::Canceled => No::Canceled,
            e => No::Unclear(format!("Kernel không trả lời được: {e}.")),
        }
    }
}

fn unclear<T>(why: impl Into<String>) -> Result<T, No> {
    Err(No::Unclear(why.into()))
}

/// What was not found out of one wall keeps nobody from the others.
fn or_unclear(r: Result<Found, No>) -> Result<Found, No> {
    match r {
        Err(No::Unclear(why)) => Ok(Found::Unclear(why)),
        r => r,
    }
}

/// A line by its point nearest the origin and a direction that is the same whichever way it was
/// drawn: the first figure of it that is not nothing is above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Axis {
    pub through: Vec3,
    pub way: Vec3,
}

impl Axis {
    pub fn new(p: Vec3, way: Vec3) -> Axis {
        let first = way.to_array().into_iter().find(|v| v.abs() > PARALLEL);
        let way = if first.unwrap_or(1.0) > 0.0 {
            way
        } else {
            -way
        };
        Axis {
            through: p - way * p.dot(way),
            way,
        }
    }

    /// How far `p` is from it.
    pub fn off(&self, p: Vec3) -> f64 {
        let d = p - self.through;
        (d - self.way * d.dot(self.way)).norm()
    }

    pub fn along(&self, way: Vec3) -> bool {
        self.way.cross(way).norm() <= PARALLEL
    }

    pub fn same(&self, o: &Axis) -> bool {
        self.along(o.way) && (self.through - o.through).norm() <= SAME
    }

    pub fn at(&self, height: f64) -> Vec3 {
        self.through + self.way * height
    }
}

/// Every cylindrical face about one axis, of one radius, on one side of the material.
#[derive(Clone, Debug)]
pub(crate) struct Round {
    pub axis: Axis,
    pub radius: f64,
    pub faces: Vec<FaceId>,
}

impl Round {
    pub fn is(&self, axis: &Axis, radius: f64) -> bool {
        (self.radius - radius).abs() <= SAME && self.axis.same(axis)
    }
}

/// The round walls of `b`: those round empty room, or with `solid` those round material.
pub(crate) fn rounds(b: &Brep, solid: bool) -> Vec<Round> {
    let mut out: Vec<Round> = Vec::new();
    for f in b.face_ids() {
        let face = b.face(f);
        let Surface::Cylinder(c) = &face.surface else {
            continue;
        };
        if face.reversed == solid {
            continue;
        }
        let axis = Axis::new(c.frame.origin, c.frame.z);
        match out.iter_mut().find(|r| r.is(&axis, c.radius)) {
            Some(r) => r.faces.push(f),
            None => out.push(Round {
                axis,
                radius: c.radius,
                faces: vec![f],
            }),
        }
    }
    out
}

/// Where a wall ends: a closed run of edges that goes once round the axis.
#[derive(Clone, Debug)]
pub(crate) struct Rim {
    /// From where to where it lies along the axis.
    pub height: [f64; 2],
    edges: Vec<EdgeId>,
    /// The faces on its other side.
    beyond: BTreeSet<FaceId>,
    /// Whether they lead away from the axis, as at a mouth, or towards it, as a floor does. None
    /// where some do the one and some the other.
    out: Option<bool>,
    /// Where a sharp edge of the part runs into it.
    corner: Option<Vec3>,
}

impl Rim {
    pub fn is_open(&self) -> bool {
        self.out == Some(true)
    }
}

/// How a wall goes round.
enum Turn {
    /// All the way, between two rims. Anything else that ends it is a window in it, where another
    /// cut goes through.
    Whole {
        rims: Box<[Rim; 2]>,
        windows: usize,
    },
    Part,
    Unclear,
}

/// What a cut square to the axis shows of a round wall.
#[derive(Clone, Debug)]
enum Outline {
    /// It is part of the outside of the cut: the hole has run out of the part. `open` is how much
    /// of the turn has no wall, in degrees.
    Outside {
        at: Vec3,
        open: f64,
    },
    Circle,
    /// Two half rounds about these, and two flats.
    Slot([Vec3; 2]),
    /// Closed, and of another shape: the centre and radius of every arc in it.
    Other(Vec<(Vec3, f64)>),
}

/// A round hole or a slot whose wall is whole.
#[derive(Clone, Debug)]
pub(crate) struct Opening {
    /// The axis of the round, or the middle one of a slot.
    pub axis: Axis,
    /// The centres of its two half rounds, one and the same for a round hole, at height nothing.
    pub core: [Vec3; 2],
    pub radius: f64,
    pub faces: BTreeSet<FaceId>,
    /// From where to where its wall runs along the axis.
    pub span: [f64; 2],
    /// Of all its pieces from below: two for each.
    pub rims: Vec<Rim>,
    /// Where other cuts go through its wall.
    pub windows: usize,
}

impl Opening {
    pub fn is_slot(&self) -> bool {
        self.core[0] != self.core[1]
    }

    /// From end to end, of a slot.
    pub fn length(&self) -> f64 {
        (self.core[1] - self.core[0]).norm() + 2.0 * self.radius
    }

    /// Whether its lower and its upper end are open.
    pub fn open(&self) -> [bool; 2] {
        [&self.rims[0], &self.rims[self.rims.len() - 1]].map(Rim::is_open)
    }

    pub fn is_through(&self) -> bool {
        self.open() == [true, true]
    }

    /// How many walls it is in, one after the other on one axis.
    pub fn pieces(&self) -> usize {
        self.rims.len() / 2
    }
}

/// How far `p` is from the band between the two lines along `way` through `core`.
fn from_core(core: &[Vec3; 2], way: Vec3, p: Vec3) -> f64 {
    let flat = |v: Vec3| v - way * v.dot(way);
    let (d, e) = (flat(p - core[0]), flat(core[1] - core[0]));
    let long = e.dot(e);
    let t = if long > 0.0 {
        (d.dot(e) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (d - e * t).norm()
}

/// What a round wall is part of.
#[derive(Clone, Debug)]
pub(crate) enum Found {
    /// A hole or a slot, by its place among [`Solid::openings`].
    Opening(usize),
    /// It has run out of the part's own edge.
    Edge {
        at: Vec3,
        open: f64,
    },
    /// It is one opening with other cuts, of the arcs told.
    Joined(Vec<(Vec3, f64)>),
    Unclear(String),
}

/// One connected piece of a round wall round empty room.
#[derive(Clone, Debug)]
pub(crate) struct Wall {
    pub axis: Axis,
    pub radius: f64,
    pub span: [f64; 2],
    pub found: Found,
}

/// How near a hole comes to another surface, through the material between.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Least {
    pub mm: f64,
    pub span: [Vec3; 2],
}

/// A finished part made ready to be asked.
pub(crate) struct Solid<'a> {
    b: &'a Brep,
    rays: Rays<'a>,
    boxes: BTreeMap<FaceId, Aabb>,
    /// The edges that end at each vertex.
    ends: BTreeMap<VertexId, BTreeSet<EdgeId>>,
    /// Its triangles, once something could be settled by them alone.
    mesh: OnceCell<(Mesh, MeshOptions)>,
    pub walls: Vec<Wall>,
    pub openings: Vec<Opening>,
}

/// A triangle of a face, and the way out of the material at the middle of it.
type Facet = ([Vec3; 3], Vec3);

fn apart(a: &Aabb, b: &Aabb) -> f64 {
    let far = |k: usize| (b.min[k] - a.max[k]).max(a.min[k] - b.max[k]).max(0.0);
    far(0).hypot(far(1)).hypot(far(2))
}

/// The run of a piece of a cut, first to last, at `n` + 1 points.
fn run(e: &springrep::measure::SectionEdge, n: usize) -> Vec<Vec3> {
    let (a, b) = if e.reversed {
        (e.range.1, e.range.0)
    } else {
        e.range
    };
    (0..=n)
        .map(|k| e.curve.eval(a + (b - a) * k as f64 / n as f64))
        .collect()
}

/// Every closed run of edges that ends the wall of `faces`: those that go once round `axis`, and
/// how many do not go round it at all. A piece of a cylinder holds a whole turn just where two of
/// them go round, whatever faces it is cut into. None where the wall touches itself, or a run
/// goes round in another way.
fn runs(b: &Brep, faces: &BTreeSet<FaceId>, axis: &Axis) -> Option<(Vec<Vec<CoedgeId>>, usize)> {
    let mut from: BTreeMap<VertexId, CoedgeId> = BTreeMap::new();
    for f in faces {
        for c in b.face(*f).loops.iter().flat_map(|l| &b.lp(*l).coedges) {
            let e = b.coedge(*c).edge;
            let uses = b.edge_uses(e);
            let inner = uses.iter().all(|u| faces.contains(&b.coedge_face(*u)));
            if inner || b.edge(e).is_degenerate() {
                continue;
            }
            if uses.len() != 2 || from.insert(b.coedge_start(*c), *c).is_some() {
                return None;
            }
        }
    }
    let right = axis.way.any_perpendicular();
    let mut around = Vec::new();
    let mut windows = 0;
    while let Some((_, first)) = from.pop_first() {
        let mut chain = vec![first];
        let mut turned = 0.0;
        loop {
            let c = chain[chain.len() - 1];
            let co = b.coedge(c);
            let e = b.edge(co.edge);
            let curve = e.curve.as_ref()?;
            let (t0, t1) = if co.reversed {
                (e.range.1, e.range.0)
            } else {
                e.range
            };
            let at = |k: usize| {
                let p = curve.eval(t0 + (t1 - t0) * k as f64 / POINTS as f64) - axis.through;
                p.dot(axis.way.cross(right)).atan2(p.dot(right))
            };
            for k in 0..POINTS {
                let by = (at(k + 1) - at(k) + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
                // Points this far apart may have gone round the other way.
                if by.abs() > 1.0 {
                    return None;
                }
                turned += by;
            }
            if b.coedge_end(c) == b.coedge_start(first) {
                break;
            }
            chain.push(from.remove(&b.coedge_end(c))?);
        }
        match (turned / TAU).round().abs() as u32 {
            0 => windows += 1,
            1 => around.push(chain),
            _ => return None,
        }
    }
    Some((around, windows))
}

/// The heights along `axis` where edge `e` ends or turns.
fn heights(b: &Brep, e: EdgeId, axis: &Axis) -> Vec<f64> {
    let e = b.edge(e);
    let ends = [e.start, e.end].map(|v| b.vertex(v).point);
    let mut out: Vec<f64> = ends.iter().map(|p| p.dot(axis.way)).collect();
    if let Some(c) = &e.curve {
        let turns = c.extremes(axis.way, e.range.0, e.range.1);
        out.extend(turns.into_iter().map(|t| c.eval(t).dot(axis.way)));
    }
    out
}

/// Every height along `axis` where an edge of `faces` ends or turns, from below, each once.
fn levels<'f>(b: &Brep, faces: impl IntoIterator<Item = &'f FaceId>, axis: &Axis) -> Vec<f64> {
    let mut all: Vec<f64> = faces
        .into_iter()
        .flat_map(|f| &b.face(*f).loops)
        .flat_map(|l| &b.lp(*l).coedges)
        .flat_map(|c| heights(b, b.coedge(*c).edge, axis))
        .collect();
    all.sort_by(f64::total_cmp);
    all.dedup_by(|b, a| *b - *a <= SAME);
    all
}

/// From where to where the wall `r` of `b` runs along its axis.
pub(crate) fn span(b: &Brep, r: &Round) -> [f64; 2] {
    let all = levels(b, &r.faces, &r.axis);
    [all[0], all[all.len() - 1]]
}

/// Whether the wall `r` of `b` holds a whole turn, as a drill's does and the end of a slot cutter
/// does not.
pub(crate) fn is_whole(b: &Brep, r: &Round) -> bool {
    let faces = r.faces.iter().copied().collect();
    runs(b, &faces, &r.axis).is_some_and(|(around, _)| around.len() >= 2)
}

impl<'a> Solid<'a> {
    /// Looks at every round wall of `b` that has empty room inside.
    pub fn new(ctx: &Ctx, b: &'a Brep) -> Result<Solid<'a>, No> {
        let mut boxes = BTreeMap::new();
        for f in b.face_ids() {
            boxes.insert(f, ctx::measure::face_bbox(ctx, b, f)?);
        }
        let mut ends: BTreeMap<VertexId, BTreeSet<EdgeId>> = BTreeMap::new();
        for e in b.edge_ids().filter(|e| !b.edge_uses(*e).is_empty()) {
            for v in [b.edge(e).start, b.edge(e).end] {
                ends.entry(v).or_default().insert(e);
            }
        }
        let mut out = Solid {
            b,
            rays: Rays::new(b)?,
            boxes,
            ends,
            mesh: OnceCell::new(),
            walls: Vec::new(),
            openings: Vec::new(),
        };
        for r in rounds(b, false) {
            for faces in out.pieces(&r.faces) {
                out.look(ctx, &r, faces)?;
            }
        }
        out.join(ctx)?;
        Ok(out)
    }

    fn beside(&self, f: FaceId) -> impl Iterator<Item = (EdgeId, FaceId)> + '_ {
        let b = self.b;
        let edges = b.face(f).loops.iter().flat_map(|l| &b.lp(*l).coedges);
        edges.flat_map(move |c| {
            let e = b.coedge(*c).edge;
            let uses = b.edge_uses(e).iter();
            uses.map(move |u| (e, b.coedge_face(*u)))
                .filter(move |x| x.1 != f)
        })
    }

    /// What of `faces` hangs together, edge to edge.
    fn pieces(&self, faces: &[FaceId]) -> Vec<BTreeSet<FaceId>> {
        let mut left: BTreeSet<FaceId> = faces.iter().copied().collect();
        let mut out = Vec::new();
        while let Some(first) = left.pop_first() {
            let mut piece = BTreeSet::from([first]);
            let mut next = vec![first];
            while let Some(f) = next.pop() {
                for (_, g) in self.beside(f) {
                    if left.remove(&g) {
                        piece.insert(g);
                        next.push(g);
                    }
                }
            }
            out.push(piece);
        }
        out
    }

    /// The outward normal of face `f` at its point `p`.
    fn normal(&self, f: FaceId, p: Vec3) -> Vec3 {
        let face = self.b.face(f);
        let uv = face.surface.project(p);
        let n = face.surface.normal(uv.x, uv.y);
        if face.reversed { -n } else { n }
    }

    /// Whether the faces at edge `e` meet at an angle in `p`, or run on into each other there.
    fn is_sharp(&self, e: EdgeId, p: Vec3) -> bool {
        let uses = self.b.edge_uses(e);
        let mut faces: Vec<FaceId> = uses.iter().map(|u| self.b.coedge_face(*u)).collect();
        faces.dedup();
        match faces.as_slice() {
            [_] => false,
            [f, g] => {
                let (n, m) = (self.normal(*f, p), self.normal(*g, p));
                n.dot(m) < 0.0 || n.cross(m).norm() > SMOOTH
            }
            _ => true,
        }
    }

    /// How the wall of `faces` goes round `axis`, with its two rims where it does so all the way.
    fn turn(&self, faces: &BTreeSet<FaceId>, axis: &Axis, core: &[Vec3; 2]) -> Turn {
        let Some((around, windows)) = runs(self.b, faces, axis) else {
            return Turn::Unclear;
        };
        let mut rims: Vec<Rim> = around
            .iter()
            .map(|chain| self.rim(chain, faces, axis, core))
            .collect();
        rims.sort_by(|a, b| {
            let middle = |r: &Rim| r.height[0] + r.height[1];
            middle(a).total_cmp(&middle(b))
        });
        match <[Rim; 2]>::try_from(rims) {
            Ok(rims) => Turn::Whole {
                rims: Box::new(rims),
                windows,
            },
            Err(none) if none.is_empty() => Turn::Part,
            Err(_) => Turn::Unclear,
        }
    }

    fn rim(
        &self,
        chain: &[CoedgeId],
        faces: &BTreeSet<FaceId>,
        axis: &Axis,
        core: &[Vec3; 2],
    ) -> Rim {
        let b = self.b;
        let edges: Vec<EdgeId> = chain.iter().map(|c| b.coedge(*c).edge).collect();
        let mut out = Rim {
            height: [f64::INFINITY, f64::NEG_INFINITY],
            edges: edges.clone(),
            beyond: BTreeSet::new(),
            out: None,
            corner: None,
        };
        let mut ways = BTreeSet::new();
        for c in chain {
            let id = b.coedge(*c).edge;
            let e = b.edge(id);
            for h in heights(b, id, axis) {
                out.height = [out.height[0].min(h), out.height[1].max(h)];
            }
            let v = b.coedge_start(*c);
            let p = b.vertex(v).point;
            let mut others = self.ends[&v].iter().filter(|e| !edges.contains(e));
            let sharp = |e: &&EdgeId| {
                let uses = b.edge_uses(**e).iter();
                let mut of = uses.map(|u| b.coedge_face(*u));
                !of.all(|f| faces.contains(&f)) && self.is_sharp(**e, p)
            };
            if others.any(|e| sharp(&e)) {
                out.corner.get_or_insert(p);
            }
            let (Some(curve), Some(u)) = (&e.curve, b.edge_uses(id).iter().find(|u| *u != c))
            else {
                continue;
            };
            let g = b.coedge_face(*u);
            out.beyond.insert(g);
            // A little way into the face beyond, which has its material on the left of its edge:
            // whether that is farther from the axis.
            for part in [0.25, 0.5, 0.75] {
                let (p, d) = curve.d1(e.range.0 + (e.range.1 - e.range.0) * part);
                let d = if b.coedge(*u).reversed { -d } else { d };
                let Some(left) = self.normal(g, p).cross(d).unit() else {
                    continue;
                };
                let was = from_core(core, axis.way, p);
                let s = &b.face(g).surface;
                let uv = s.project(p + left * (0.01 * was));
                let by = from_core(core, axis.way, s.eval(uv.x, uv.y)) - was;
                ways.insert(if by.abs() <= 1e-9 * was.max(1.0) {
                    0
                } else {
                    by.signum() as i8
                });
            }
        }
        out.out = match ways.iter().collect::<Vec<_>>().as_slice() {
            [1] => Some(true),
            [-1] => Some(false),
            _ => None,
        };
        out
    }

    /// What a cut at one height shows of the wall about `axis`.
    fn outline(&self, all: &[SliceCurve], axis: &Axis, radius: f64) -> Result<Option<Outline>, No> {
        let mut worst: Option<Outline> = None;
        let rank = |o: &Outline| match o {
            Outline::Circle => 0,
            Outline::Slot(_) => 1,
            Outline::Other(_) => 2,
            Outline::Outside { .. } => 3,
        };
        for c in all {
            let ours = |e: &&springrep::measure::SectionEdge| match &e.curve {
                Curve::Circle(k) => {
                    (k.radius - radius).abs() <= SAME && axis.off(k.frame.origin) <= SAME
                }
                _ => false,
            };
            let Some(first) = c.edges.iter().find(ours) else {
                continue;
            };
            if !c.closed {
                return unclear("Mặt cắt ngang qua vách lỗ không khép kín.");
            }
            let one = self.shape(c, axis, radius, run(first, 1)[0]);
            if worst.as_ref().is_none_or(|w| rank(&one) > rank(w)) {
                worst = Some(one);
            }
        }
        Ok(worst)
    }

    fn shape(&self, c: &SliceCurve, axis: &Axis, radius: f64, at: Vec3) -> Outline {
        let (way, right) = (axis.way, axis.way.any_perpendicular());
        let up = way.cross(right);
        let flat = |p: Vec3| Vec2::new((p - at).dot(right), (p - at).dot(up));
        let mut area = 0.0;
        let mut arcs: Vec<(Vec3, f64, f64, Vec3)> = Vec::new();
        let mut lines: Vec<[Vec3; 2]> = Vec::new();
        let mut plain = true;
        for e in &c.edges {
            let points = run(e, POINTS);
            for p in points.windows(2) {
                area += flat(p[0]).cross(flat(p[1])) / 2.0;
            }
            match &e.curve {
                Curve::Circle(k) => {
                    let sweep = (e.range.1 - e.range.0).abs();
                    arcs.push((k.frame.origin, k.radius, sweep, points[POINTS / 2]));
                }
                Curve::Line(_) => lines.push([points[0], points[POINTS]]),
                _ => plain = false,
            }
        }
        let ours = |a: &&(Vec3, f64, f64, Vec3)| (a.1 - radius).abs() <= SAME;
        let about: f64 = arcs
            .iter()
            .filter(ours)
            .filter(|a| axis.off(a.0) <= SAME)
            .map(|a| a.2)
            .sum();
        // The cut runs with its material on the left: its outside counter-clockwise, a hole in it
        // the other way.
        if area > 0.0 {
            return Outline::Outside {
                at,
                open: (TAU - about).max(0.0).to_degrees(),
            };
        }
        let mut circles: Vec<(Vec3, f64)> = Vec::new();
        for a in &arcs {
            let same = |c: &&(Vec3, f64)| (c.1 - a.1).abs() <= SAME && (c.0 - a.0).norm() <= SAME;
            if !circles.iter().any(|c| same(&c)) {
                circles.push((a.0, a.1));
            }
        }
        let other = Outline::Other(circles.clone());
        if !plain {
            return other;
        }
        match circles.as_slice() {
            [_] if lines.is_empty() => Outline::Circle,
            [p, q] if [p, q].iter().all(|c| (c.1 - radius).abs() <= SAME) => {
                // Two half rounds that look away from each other, and two flats as long as they
                // are apart, a radius from the line between them.
                let Some(e) = (q.0 - p.0).unit() else {
                    return other;
                };
                let far = (q.0 - p.0).norm();
                let half = |c: Vec3, back: f64| {
                    let mine = arcs.iter().filter(|a| (a.0 - c).norm() <= SAME);
                    let (mut sweep, mut away) = (0.0, true);
                    for a in mine {
                        sweep += a.2;
                        away &= (a.3 - c).dot(e) * back > 0.0;
                    }
                    away && (sweep - TAU / 2.0).abs() * radius <= SAME
                };
                let side = |l: &[Vec3; 2]| {
                    let off = |v: Vec3| {
                        let d = v - p.0;
                        (d - e * d.dot(e)).norm()
                    };
                    l.iter().all(|v| (off(*v) - radius).abs() <= SAME)
                };
                let long: f64 = lines.iter().map(|l| (l[1] - l[0]).norm()).sum();
                let whole = half(p.0, -1.0)
                    && half(q.0, 1.0)
                    && lines.iter().all(side)
                    && (long - 2.0 * far).abs() <= 2.0 * SAME;
                if whole {
                    Outline::Slot([p.0, q.0])
                } else {
                    other
                }
            }
            _ => other,
        }
    }

    /// The faces of the slot between the two lines along `way` through `core` that hang together
    /// with `seed`.
    fn flats(
        &self,
        seed: &BTreeSet<FaceId>,
        axis: &Axis,
        core: &[Vec3; 2],
        r: f64,
    ) -> BTreeSet<FaceId> {
        let e = (core[1] - core[0]).unit_or_zero();
        let fits = |f: FaceId| {
            let face = self.b.face(f);
            match &face.surface {
                Surface::Cylinder(c) => {
                    let a = Axis::new(c.frame.origin, c.frame.z);
                    face.reversed
                        && (c.radius - r).abs() <= SAME
                        && a.along(axis.way)
                        && core.iter().any(|p| a.off(*p) <= SAME)
                }
                Surface::Plane(p) => {
                    let z = p.frame.z;
                    z.dot(axis.way).abs() <= PARALLEL
                        && z.dot(e).abs() <= SMOOTH
                        && ((p.frame.origin - core[0]).dot(z).abs() - r).abs() <= SAME
                }
                _ => false,
            }
        };
        let mut out = seed.clone();
        let mut next: Vec<FaceId> = seed.iter().copied().collect();
        while let Some(f) = next.pop() {
            let more: Vec<FaceId> = self
                .beside(f)
                .map(|x| x.1)
                .filter(|g| !out.contains(g) && fits(*g))
                .collect();
            for g in more {
                if out.insert(g) {
                    next.push(g);
                }
            }
        }
        out
    }

    /// Finds out what one connected piece of a round wall is part of.
    fn look(&mut self, ctx: &Ctx, r: &Round, faces: BTreeSet<FaceId>) -> Result<(), No> {
        let steps = levels(self.b, &faces, &r.axis);
        let span = [steps[0], steps[steps.len() - 1]];
        let here = r.axis.at(0.0);
        let found = match self.turn(&faces, &r.axis, &[here, here]) {
            Turn::Whole { rims, windows }
                if rims.iter().all(|r| r.corner.is_none() && r.out.is_some()) =>
            {
                Found::Opening(self.keep(Opening {
                    axis: r.axis,
                    core: [here, here],
                    radius: r.radius,
                    faces,
                    span,
                    rims: rims.to_vec(),
                    windows,
                }))
            }
            Turn::Whole { rims, .. } => {
                let corner = rims.iter().find_map(|r| r.corner);
                or_unclear(self.cut(ctx, r, &faces, &steps, corner))?
            }
            Turn::Part => or_unclear(self.cut(ctx, r, &faces, &steps, None))?,
            Turn::Unclear => {
                Found::Unclear("Vách lỗ tự chạm nhau, không lần theo mép của nó được.".into())
            }
        };
        self.walls.push(Wall {
            axis: r.axis,
            radius: r.radius,
            span,
            found,
        });
        Ok(())
    }

    fn keep(&mut self, o: Opening) -> usize {
        // The two half rounds of a slot lead to one opening.
        let there = self.openings.iter().position(|k| k.faces == o.faces);
        there.unwrap_or_else(|| {
            self.openings.push(o);
            self.openings.len() - 1
        })
    }

    /// Cuts the part square to a wall that is not whole, once between every two heights where the
    /// wall changes, and tells by the outlines what became of it.
    fn cut(
        &mut self,
        ctx: &Ctx,
        r: &Round,
        faces: &BTreeSet<FaceId>,
        steps: &[f64],
        corner: Option<Vec3>,
    ) -> Result<Found, No> {
        let mut at: Vec<f64> = steps.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
        if at.len() > MAX_CUTS {
            return Ok(Found::Unclear(format!(
                "Vách này đổi hình ở {} độ cao, nhiều hơn {MAX_CUTS} mặt cắt được xét.",
                at.len()
            )));
        }
        // From the deepest stretch out, so that the first thing told is not at a sliver.
        let long = |h: &f64| {
            let k = steps.partition_point(|s| s < h);
            steps[k] - steps[k - 1]
        };
        at.sort_by(|a, b| long(b).total_cmp(&long(a)));
        let cuts = ctx::measure::slices(ctx, self.b, r.axis.through, r.axis.way, &at)?;
        let mut slots: Vec<[Vec3; 2]> = Vec::new();
        let mut others: Vec<(Vec3, f64)> = Vec::new();
        let (mut round, mut joined) = (false, false);
        for c in &cuts {
            match self.outline(c, &r.axis, r.radius)? {
                None => {}
                Some(Outline::Outside { at, open }) => return Ok(Found::Edge { at, open }),
                Some(Outline::Circle) => round = true,
                Some(Outline::Slot(core)) => slots.push(core.map(|p| foot(p, &r.axis))),
                Some(Outline::Other(all)) => {
                    joined = true;
                    for (p, s) in all {
                        let p = foot(p, &r.axis);
                        if !others.iter().any(|o| (o.0 - p).norm() <= SAME && o.1 == s) {
                            others.push((p, s));
                        }
                    }
                }
            }
        }
        let same = |s: &[Vec3; 2]| {
            let one = |a: Vec3, b: Vec3| (a - b).norm() <= SAME;
            let f = &slots[0];
            one(f[0], s[0]) && one(f[1], s[1]) || one(f[0], s[1]) && one(f[1], s[0])
        };
        if !joined && !round && !slots.is_empty() && slots.iter().all(same) {
            let core = slots[0];
            let middle = Axis::new((core[0] + core[1]) * 0.5, r.axis.way);
            let faces = self.flats(faces, &middle, &core, r.radius);
            let steps = levels(self.b, &faces, &middle);
            return Ok(match self.turn(&faces, &middle, &core) {
                Turn::Whole { rims, windows }
                    if rims.iter().all(|r| r.corner.is_none() && r.out.is_some()) =>
                {
                    Found::Opening(self.keep(Opening {
                        axis: middle,
                        core,
                        radius: r.radius,
                        faces,
                        span: [steps[0], steps[steps.len() - 1]],
                        rims: rims.to_vec(),
                        windows,
                    }))
                }
                Turn::Whole { rims, .. } => match rims.iter().find_map(|r| r.corner) {
                    Some(at) => Found::Edge { at, open: 0.0 },
                    None => Found::Unclear("Không rõ hai đầu của rãnh mở hay kín.".into()),
                },
                _ => Found::Unclear("Không lần theo được trọn mép của rãnh.".into()),
            });
        }
        if joined || !slots.is_empty() {
            for s in slots.iter().flatten() {
                if !others.iter().any(|o| (o.0 - *s).norm() <= SAME) {
                    others.push((*s, r.radius));
                }
            }
            return Ok(Found::Joined(others));
        }
        Ok(match corner {
            // Whole at some depth, and its mouth runs over an edge of the part.
            Some(at) => Found::Edge { at, open: 0.0 },
            None => Found::Unclear("Không rõ hai đầu của lỗ mở hay kín.".into()),
        })
    }

    /// Makes one of the walls that follow each other on one axis with nothing between: a pin hole
    /// through the two cheeks of a fork is one hole.
    fn join(&mut self, ctx: &Ctx) -> Result<(), No> {
        let all = std::mem::take(&mut self.openings);
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by(|a, b| all[*a].span[0].total_cmp(&all[*b].span[0]));
        let mut now = vec![0; all.len()];
        for k in order {
            let o = &all[k];
            let before = self.openings.iter().rposition(|p| {
                let near = |x: Vec3, y: Vec3| (x - y).norm() <= SAME;
                let same = near(p.core[0], o.core[0]) && near(p.core[1], o.core[1])
                    || near(p.core[0], o.core[1]) && near(p.core[1], o.core[0]);
                same && p.axis.along(o.axis.way) && (p.radius - o.radius).abs() <= SAME
            });
            let whole = before.filter(|p| self.openings[*p].open()[1] && o.open()[0]);
            let whole = whole.map(|p| {
                let mut both = self.openings[p].clone();
                both.faces.extend(&o.faces);
                both.span[1] = both.span[1].max(o.span[1]);
                both.rims.extend(o.rims.iter().cloned());
                both.windows += o.windows;
                (p, both)
            });
            now[k] = match whole {
                Some((p, both)) if matches!(self.is_clear(ctx, &both), Ok(true)) => {
                    self.openings[p] = both;
                    p
                }
                _ => {
                    self.openings.push(o.clone());
                    self.openings.len() - 1
                }
            };
        }
        for w in &mut self.walls {
            if let Found::Opening(k) = &mut w.found {
                *k = now[*k];
            }
        }
        Ok(())
    }

    /// Whether nothing stands in `o`: a plug a hair smaller, over its whole depth, that no face of
    /// the part comes near.
    pub fn is_clear(&self, ctx: &Ctx, o: &Opening) -> Result<bool, No> {
        let deep = o.span[1] - o.span[0];
        let hair = 1e-4_f64.min(deep / 100.0).min(o.radius / 100.0);
        let across = o.core[1] - o.core[0];
        let x = across
            .unit()
            .unwrap_or_else(|| o.axis.way.any_perpendicular());
        let frame = Frame::new(o.axis.at(o.span[0] + hair), o.axis.way, x)?;
        let (r, half) = (o.radius - hair, across.norm() / 2.0);
        let arc = |x: f64, start: f64, sweep: f64| Edge::Arc {
            center: Vec2::new(x, 0.0),
            radius: r,
            start,
            sweep,
        };
        let edges = if o.is_slot() {
            let line = |a: (f64, f64), b: (f64, f64)| Edge::Line {
                a: Vec2::new(a.0, a.1),
                b: Vec2::new(b.0, b.1),
            };
            vec![
                line((-half, -r), (half, -r)),
                arc(half, -TAU / 4.0, TAU / 2.0),
                line((half, r), (-half, r)),
                arc(-half, TAU / 4.0, TAU / 2.0),
            ]
        } else {
            vec![arc(0.0, 0.0, TAU)]
        };
        let profile = sketch::profile(&[Ring {
            id: "plug".into(),
            edges,
        }])?;
        let plug = ctx::sweep::extrude(ctx, &profile, &frame, deep - 2.0 * hair, "plug")?;
        let room = ctx::measure::bbox(ctx, &plug)?;
        let near = self
            .boxes
            .iter()
            .filter(|(f, b)| !o.faces.contains(f) && apart(b, &room) <= 0.0)
            .map(|x| *x.0);
        let near = Selection::faces(near);
        if near.faces.is_empty() {
            return Ok(true);
        }
        let all = Selection::body(&plug);
        let to = ctx::distance::closest(ctx, &plug, &all, self.b, &near)?;
        Ok(to.distance > hair / 2.0)
    }

    /// Whether `o`, open at one end, has no other way out: its wall and floor, walked face to face
    /// without crossing its mouth, never come to the faces outside it.
    pub fn is_shut(&self, o: &Opening) -> bool {
        let mouths: Vec<&Rim> = o.rims.iter().filter(|r| r.is_open()).collect();
        let edges: BTreeSet<EdgeId> = mouths.iter().flat_map(|r| r.edges.clone()).collect();
        let inside = self.reach(&o.faces, &edges);
        mouths
            .iter()
            .flat_map(|r| &r.beyond)
            .all(|f| !inside.contains(f))
    }

    /// Whether one can go from the one mouth of `o` to the other over the outside of the part. Where
    /// not, one of them opens into a hollow with no other way out.
    pub fn is_around(&self, o: &Opening) -> bool {
        let edges: BTreeSet<EdgeId> = o.rims.iter().flat_map(|r| r.edges.clone()).collect();
        let there = self.reach(&o.rims[0].beyond, &edges);
        let last = &o.rims[o.rims.len() - 1];
        last.beyond.iter().any(|f| there.contains(f))
    }

    /// Every face come to from `faces` without crossing `edges`.
    fn reach(&self, faces: &BTreeSet<FaceId>, edges: &BTreeSet<EdgeId>) -> BTreeSet<FaceId> {
        let mut out = faces.clone();
        let mut next: Vec<FaceId> = faces.iter().copied().collect();
        while let Some(f) = next.pop() {
            for (e, g) in self.beside(f) {
                if !edges.contains(&e) && out.insert(g) {
                    next.push(g);
                }
            }
        }
        out
    }

    /// How much material is left past the shut end of `o`, on its axis.
    pub fn left(&self, o: &Opening) -> Option<f64> {
        let up = o.open()[0];
        let way = if up { o.axis.way } else { -o.axis.way };
        let from = (o.axis.at((o.span[0] + o.span[1]) / 2.0) + (o.core[0] + o.core[1]) * 0.5)
            - o.axis.through;
        let far = 4.0 * springrep::tol::MODEL_SIZE;
        let hits = self.rays.cast(from, way, (0.0, far)).ok()?;
        match hits.as_slice() {
            [a, b, ..] => Some(b.t - a.t),
            _ => None,
        }
    }

    /// The faces that are `o` itself, its floor and any coaxial taper at its mouths with it, and
    /// the flat faces its mouths lie in.
    fn own(&self, o: &Opening) -> Result<(BTreeSet<FaceId>, BTreeSet<FaceId>), No> {
        let (mut own, mut flat) = (o.faces.clone(), BTreeSet::new());
        let mouths = o.rims.iter().filter(|r| r.is_open());
        let edges: BTreeSet<EdgeId> = mouths.clone().flat_map(|r| r.edges.clone()).collect();
        if !o.is_through() && self.is_shut(o) {
            own = self.reach(&o.faces, &edges);
        } else {
            let floors = o.rims.iter().filter(|r| !r.is_open());
            own.extend(floors.flat_map(|r| &r.beyond));
        }
        let mut next: Vec<FaceId> = mouths.flat_map(|r| r.beyond.iter().copied()).collect();
        while let Some(f) = next.pop() {
            match &self.b.face(f).surface {
                Surface::Plane(p) if o.axis.along(p.frame.z) => {
                    flat.insert(f);
                }
                Surface::Cone(c)
                    if !o.is_slot() && o.axis.same(&Axis::new(c.frame.origin, c.frame.z)) =>
                {
                    if own.insert(f) {
                        next.extend(self.beside(f).map(|x| x.1).filter(|g| !own.contains(g)));
                    }
                }
                _ => {
                    return unclear(
                        "Miệng lỗ nằm trên mặt không vuông góc với trục, ở đó vật liệu mỏng dần về không nên không có một bề dày nhỏ nhất để so.",
                    );
                }
            }
        }
        Ok((own, flat))
    }

    /// Whether face `f` can bound no material seen from `own`: a flat that all of `own` lies in
    /// front of, or a round wall that all of `own` lies inside. A straight way from `own` meets
    /// such a face from its empty side, wherever it starts.
    fn looks_away(&self, ctx: &Ctx, f: FaceId, own: &BTreeSet<FaceId>) -> Result<bool, No> {
        let face = self.b.face(f);
        match &face.surface {
            Surface::Plane(p) => {
                let n = if face.reversed { -p.frame.z } else { p.frame.z };
                for g in own {
                    let (low, _) = ctx::measure::face_extent(ctx, self.b, *g, n)?;
                    if low < p.frame.origin.dot(n) - springrep::tol::LINEAR {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Surface::Cylinder(c) if face.reversed => {
                let a = Axis::new(c.frame.origin, c.frame.z);
                let edges = own.iter().flat_map(|g| &self.b.face(*g).loops);
                let mut edges = edges.flat_map(|l| &self.b.lp(*l).coedges);
                Ok(edges.all(|co| {
                    let e = self.b.edge(self.b.coedge(*co).edge);
                    let far = match &e.curve {
                        None => 0.0,
                        Some(Curve::Circle(k)) if a.along(k.frame.z) => {
                            a.off(k.frame.origin) + k.radius
                        }
                        Some(Curve::Line(_)) => 0.0,
                        Some(_) => f64::INFINITY,
                    };
                    let ends = [e.start, e.end].map(|v| a.off(self.b.vertex(v).point));
                    ends[0].max(ends[1]).max(far) <= c.radius + springrep::tol::LINEAR
                }))
            }
            _ => Ok(false),
        }
    }

    /// How far a straight way from `p` along `u` runs through material before it leaves the part.
    fn through(&self, p: Vec3, u: Vec3) -> Option<f64> {
        let far = 4.0 * springrep::tol::MODEL_SIZE;
        let hits = self.rays.cast(p, u, (SAME, far)).ok()?;
        let t = hits.first()?.t;
        (self.rays.side(p + u * (t / 2.0)) == Side::Inside).then_some(t)
    }

    /// How much material there is through `p` along `u`, both ways together.
    fn across(&self, p: Vec3, u: Vec3) -> Option<f64> {
        if self.rays.side(p) != Side::Inside {
            return None;
        }
        let far = 4.0 * springrep::tol::MODEL_SIZE;
        let out = |u| Some(self.rays.cast(p, u, (0.0, far)).ok()?.first()?.t);
        Some(out(u)? + out(-u)?)
    }

    /// The least material between `o` and any other surface of the part. Where that is less than
    /// `need` the figure was met with on a straight way through material; where it is not, there is
    /// no such way that is shorter than `need`.
    pub fn least(&self, ctx: &Ctx, o: &Opening, need: f64) -> Result<Option<Least>, No> {
        let (own, flat) = self.own(o)?;
        let mut room = Aabb::EMPTY;
        for f in &own {
            room.union(&self.boxes[f]);
        }
        let mut others: Vec<(f64, FaceId)> = Vec::new();
        for (f, b) in &self.boxes {
            if own.contains(f) || flat.contains(f) || self.looks_away(ctx, *f, &own)? {
                continue;
            }
            others.push((apart(b, &room), *f));
        }
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        let hole = Selection::faces(own.iter().copied());
        // The nearest by their boxes first, then only those whose boxes come nearer than that.
        let mut best: Option<Least> = None;
        let mut thin: Vec<(FaceId, Least)> = Vec::new();
        for (gap, f) in others {
            if best.is_some_and(|b| gap > b.mm) {
                break;
            }
            let to = ctx::distance::closest(ctx, self.b, &hole, self.b, &Selection::face(f))?;
            let one = Least {
                mm: to.distance,
                span: [to.on_a, to.on_b],
            };
            if one.mm < need {
                thin.push((f, one));
            } else if best.is_none_or(|b| one.mm < b.mm) {
                best = Some(one);
            }
        }
        if thin.is_empty() {
            return Ok(best);
        }
        // Those nearer than asked for count where material lies between. The nearest points may be
        // on the mouth, with the way between them on the face the mouth lies in, so it is tried a
        // little deeper as well.
        let deep = o.span[1] - o.span[0];
        let mut shown: Option<Least> = None;
        let mut open = false;
        for (f, t) in &thin {
            if t.mm <= SAME {
                shown = Some(*t);
                continue;
            }
            let u = (t.span[1] - t.span[0]) * (1.0 / t.mm);
            let by = [0.0, 0.01, -0.01, deep / 4.0, -deep / 4.0];
            let found = by.iter().find_map(|h| {
                let p = t.span[0] + o.axis.way * h.clamp(-deep / 4.0, deep / 4.0);
                self.through(p, u).filter(|m| *m < need).map(|m| (p, m))
            });
            match found {
                Some((p, m)) if shown.is_none_or(|s| m < s.mm) => {
                    let exact = (m - t.mm).abs() <= SAME;
                    shown = Some(Least {
                        mm: if exact { t.mm } else { m },
                        span: [p, p + u * m],
                    });
                }
                Some(_) => {}
                // A face that no such way through material comes out of, as the near side of a
                // boss beside the hole, bounds none.
                None => open |= self.may_lead(ctx, &own, *f, need)?,
            }
        }
        match shown {
            Some(s) => Ok(Some(s)),
            None if open => unclear(
                "Có mặt khác nằm gần hơn mức yêu cầu, nhưng đoạn thẳng nối tới nó không nằm trong vật liệu, nên không kết luận được bề dày.",
            ),
            None => Ok(best),
        }
    }
}

impl Solid<'_> {
    fn mesh(&self, ctx: &Ctx) -> Result<&(Mesh, MeshOptions), No> {
        if let Some(m) = self.mesh.get() {
            return Ok(m);
        }
        let made = meshed(ctx, self.b)?;
        Ok(self.mesh.get_or_init(|| made))
    }

    fn facets(&self, m: &Mesh, f: FaceId) -> Vec<Facet> {
        let all = m.faces.iter().filter(|x| x.0 == f);
        let all = all.flat_map(|x| &m.triangles[x.1.clone()]);
        all.map(|t| {
            let t = t.map(|k| m.positions[k as usize]);
            (t, self.normal(f, (t[0] + t[1] + t[2]) * (1.0 / 3.0)))
        })
        .collect()
    }

    /// Whether a straight way shorter than `need` may go into the material at `own` and come out of
    /// it at `f`: by every two of their triangles, with the chord and the turn of the mesh allowed
    /// for.
    fn may_lead(
        &self,
        ctx: &Ctx,
        own: &BTreeSet<FaceId>,
        f: FaceId,
        need: f64,
    ) -> Result<bool, No> {
        let (m, how) = self.mesh(ctx)?;
        let there = self.facets(m, f);
        let slack = 2.0 * how.linear + need * how.angular;
        for g in own {
            let here = self.facets(m, *g);
            if here.len() * there.len() > MAX_TRIANGLES {
                return Ok(true);
            }
            for (s, n) in &here {
                for (t, o) in &there {
                    let ways = || t.iter().flat_map(|q| s.iter().map(move |p| *q - *p));
                    let may =
                        ways().any(|d| d.dot(*n) <= slack) && ways().any(|d| d.dot(*o) >= -slack);
                    if may && triangles_apart(s, t) < need + 2.0 * how.linear {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}

/// `p` moved along `axis` to height nothing.
fn foot(p: Vec3, axis: &Axis) -> Vec3 {
    p - axis.way * p.dot(axis.way)
}

/// What a part's walls come to.
pub(crate) enum Thinness {
    /// Where two faces that face each other are nearer than asked for, across material.
    Thin(Vec<Least>),
    /// Nowhere.
    Enough,
}

/// The normals of a face all make one angle with one direction: a flat's none, a cylinder's a right
/// one, a cone's its own.
fn lean(b: &Brep, f: FaceId) -> Option<(Vec3, f64)> {
    let face = b.face(f);
    let back = if face.reversed { -1.0 } else { 1.0 };
    match &face.surface {
        Surface::Plane(p) => Some((p.frame.z * back, 0.0)),
        Surface::Cylinder(c) => Some((c.frame.z, TAU / 4.0)),
        Surface::Cone(c) => {
            let along = -c.half_angle.sin() * back;
            Some((c.frame.z, along.clamp(-1.0, 1.0).acos()))
        }
        _ => None,
    }
}

/// Whether a normal of `f` can be against one of `g`, wherever on them.
fn may_face(b: &Brep, f: FaceId, g: FaceId) -> bool {
    let (Some((a, x)), Some((c, y))) = (lean(b, f), lean(b, g)) else {
        return true;
    };
    // Two circles on the sphere of directions, the one of `f` turned over.
    let x = TAU / 2.0 - x;
    let between = a.dot(c).clamp(-1.0, 1.0).acos();
    let gap = (between - x - y)
        .max((x - y).abs() - between)
        .max(x + y + between - TAU);
    gap <= FACING.acos()
}

/// Whether `f` and `g` are flat and lie to each other as the two sides of a wedge do.
fn may_wedge(b: &Brep, f: FaceId, g: FaceId) -> bool {
    matches!((lean(b, f), lean(b, g)), (Some((n, 0.0)), Some((o, 0.0))) if n.dot(o) < -WEDGE)
}

/// How far two triangles are from each other, where they do not cross.
fn triangles_apart(a: &[Vec3; 3], b: &[Vec3; 3]) -> f64 {
    let mut least = f64::INFINITY;
    for (t, u) in [(a, b), (b, a)] {
        for p in t {
            least = least.min((*p - on_triangle(*p, u)).norm());
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let (p, d) = (a[i], a[(i + 1) % 3] - a[i]);
            let (q, e) = (b[j], b[(j + 1) % 3] - b[j]);
            least = least.min(lines_apart(p, d, q, e));
        }
    }
    least
}

/// How far the stretches from `p` along `d` and from `q` along `e` are from each other.
fn lines_apart(p: Vec3, d: Vec3, q: Vec3, e: Vec3) -> f64 {
    let r = p - q;
    let (a, b, c, f, g) = (d.dot(d), d.dot(e), d.dot(r), e.dot(e), e.dot(r));
    let bend = a * f - b * b;
    let s = if bend > 1e-14 * a * f {
        ((b * g - c * f) / bend).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let part = |t: f64, by: f64| {
        if by > 0.0 {
            (t / by).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let t = part(b * s + g, f);
    let s = part(b * t - c, a);
    (r + d * s - e * t).norm()
}

/// The point of triangle `t` nearest `p`.
fn on_triangle(p: Vec3, t: &[Vec3; 3]) -> Vec3 {
    let n = (t[1] - t[0]).cross(t[2] - t[0]);
    let inside = (0..3).all(|k| {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        (b - a).cross(p - a).dot(n) >= 0.0
    });
    if inside && n.dot(n) > 0.0 {
        return p - n * ((p - t[0]).dot(n) / n.dot(n));
    }
    let on = |k: usize| {
        let (a, d) = (t[k], t[(k + 1) % 3] - t[k]);
        let long = d.dot(d);
        let s = if long > 0.0 {
            ((p - a).dot(d) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        a + d * s
    };
    let far = |q: &Vec3| (p - *q).norm();
    let all = [on(0), on(1), on(2)];
    *all.iter()
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .expect("three")
}

impl Solid<'_> {
    /// Whether any two faces that face each other across material are nearer than `need`. Every two
    /// faces are ruled out by themselves, by their exact distance, by their directions, or by
    /// their triangles with the chord of the mesh allowed for; what cannot be is told.
    pub fn thinness(&self, ctx: &Ctx, need: f64) -> Result<Thinness, No> {
        let b = self.b;
        let mut thin: Vec<Least> = Vec::new();
        for t in ctx::probe::thin_places(ctx, b, need)? {
            if !t.material || t.min >= need {
                continue;
            }
            // Found by the triangles of a mesh, so the figure may be a little more than the least.
            let (f, g) = (Selection::face(t.faces.0), Selection::face(t.faces.1));
            let n = self.normal(t.faces.0, t.at);
            let mut one = Least {
                mm: t.min,
                span: [t.at, t.at - n * t.min],
            };
            if t.faces.0 != t.faces.1 {
                let to = ctx::distance::closest(ctx, b, &f, b, &g)?;
                if let Some(better) = self.faces_across(t.faces, [to.on_a, to.on_b], need, FACING) {
                    one = better;
                }
            }
            thin.push(one);
        }
        let faces: Vec<FaceId> = b.face_ids().collect();
        for (k, f) in faces.iter().enumerate() {
            for g in &faces[k..] {
                let (faced, wedge) = (may_face(b, *f, *g), may_wedge(b, *f, *g));
                if apart(&self.boxes[f], &self.boxes[g]) >= need || !(faced || wedge) {
                    continue;
                }
                if self.one_round(*f, *g).is_some_and(|r| 2.0 * r >= need) {
                    continue;
                }
                let mut facing = FACING;
                if f != g {
                    let one = |f: FaceId| BTreeSet::from([f]);
                    if self.looks_away(ctx, *f, &one(*g))? || self.looks_away(ctx, *g, &one(*f))? {
                        continue;
                    }
                    let (sf, sg) = (Selection::face(*f), Selection::face(*g));
                    let to = ctx::distance::closest(ctx, b, &sf, b, &sg)?;
                    if to.distance >= need {
                        continue;
                    }
                    // Two that meet make an edge, which thins out whatever its angle.
                    if wedge && to.distance > SAME {
                        facing = WEDGE;
                    } else if !faced {
                        continue;
                    }
                    let span = [to.on_a, to.on_b];
                    if let Some(l) = self.faces_across((*f, *g), span, need, facing) {
                        thin.push(l);
                        continue;
                    }
                }
                let (m, how) = self.mesh(ctx)?;
                if let Some(l) = self.by_triangles(m, how, (*f, *g), need, facing)? {
                    thin.push(l);
                }
            }
        }
        if thin.is_empty() {
            return Ok(Thinness::Enough);
        }
        thin.sort_by(|a, b| a.mm.total_cmp(&b.mm));
        Ok(Thinness::Thin(thin))
    }

    /// The radius of the round wall both faces are of, where they are of one.
    fn one_round(&self, f: FaceId, g: FaceId) -> Option<f64> {
        let of = |f: FaceId| match &self.b.face(f).surface {
            Surface::Cylinder(c) => Some((Axis::new(c.frame.origin, c.frame.z), c.radius)),
            _ => None,
        };
        let ((a, r), (c, s)) = (of(f)?, of(g)?);
        (a.same(&c) && (r - s).abs() <= SAME).then_some(r)
    }

    /// The way between two points of two faces, where the faces face each other there and all of it
    /// is material.
    fn faces_across(
        &self,
        faces: (FaceId, FaceId),
        span: [Vec3; 2],
        need: f64,
        facing: f64,
    ) -> Option<Least> {
        let d = span[1] - span[0];
        let u = d.unit()?;
        let against = self.normal(faces.0, span[0]).dot(u) <= -facing
            && self.normal(faces.1, span[1]).dot(u) >= facing;
        // The nearest points may be on an edge or in a corner, with the way between them on another
        // face or two: a little way in from there is tried as well, and less of it where the faces
        // curve away.
        let away = u.any_perpendicular();
        let (x, y) = (away, u.cross(away));
        let sides = [x, -x, y, -y, x + y, x - y, y - x, -x - y];
        let ways = [1e-2, 1e-3, 1e-4]
            .into_iter()
            .flat_map(|part| sides.map(|s| s * (part * need)));
        let mm = d.norm();
        let shown = |by: Vec3| {
            let t = self.across((span[0] + span[1]) * 0.5 + by, u);
            t.is_some_and(|t| t < need && (t - mm).abs() <= 0.01 * need)
        };
        (against && mm < need && std::iter::once(Vec3::ZERO).chain(ways).any(shown))
            .then_some(Least { mm, span })
    }

    /// The same by the triangles of two faces, or of one and itself: nothing where no two of them
    /// that may face each other come near.
    fn by_triangles(
        &self,
        m: &Mesh,
        how: &MeshOptions,
        faces: (FaceId, FaceId),
        need: f64,
        facing: f64,
    ) -> Result<Option<Least>, No> {
        let (one, two) = (self.facets(m, faces.0), self.facets(m, faces.1));
        if one.len() * two.len() > MAX_TRIANGLES {
            return unclear("Hai mặt có quá nhiều chỗ để thử hết từng chỗ.");
        }
        let most = -(facing.acos() + 2.0 * how.angular).cos();
        let mut near = false;
        for (s, n) in &one {
            for (t, o) in &two {
                let across = |p: &Vec3| s.iter().any(|q| (*p - *q).dot(*n) < 0.0);
                if n.dot(*o) > most
                    || !t.iter().any(across)
                    || triangles_apart(s, t) >= need + 2.0 * how.linear
                {
                    continue;
                }
                near = true;
                let p = (s[0] + s[1] + s[2]) * (1.0 / 3.0);
                let surface = &self.b.face(faces.0).surface;
                let uv = surface.project(p);
                let p = surface.eval(uv.x, uv.y);
                let n = self.normal(faces.0, p);
                if let Some(mm) = self.through(p, -n).filter(|t| *t < need) {
                    let span = [p, p - n * mm];
                    return Ok(Some(Least { mm, span }));
                }
            }
        }
        if near {
            return unclear(format!(
                "Quanh ({}) có hai mặt gần đối nhau, không loại được khả năng thành ở đó mỏng hơn mức yêu cầu.",
                said_at(self.boxes[&faces.0].center())
            ));
        }
        Ok(None)
    }
}

/// A point as a sentence says it, to a millionth.
pub(crate) fn said_at(p: Vec3) -> String {
    let one = |v: f64| crate::expr::said((v * 1e6).round() / 1e6 + 0.0);
    p.to_array().map(one).join("; ")
}

fn meshed(ctx: &Ctx, b: &Brep) -> Result<(Mesh, MeshOptions), No> {
    let ways = [(0.01, 0.1), (0.02, 0.15), (0.05, 0.2)];
    let mut last = None;
    for (linear, angular) in ways {
        let how = MeshOptions::new(linear, angular);
        match ctx::mesh::tessellate(ctx, b, &how) {
            Ok(m) => return Ok((m, how)),
            Err(Error::Canceled) => return Err(No::Canceled),
            Err(e) => last = Some(e),
        }
    }
    Err(last.expect("a mesh was tried").into())
}
