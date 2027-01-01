//! The dock as STEP files: one for each part that is made, about the part's own origin, and one
//! of the whole with every part a product set in its place. Every file is read back strictly, with
//! no repair, and held against the figures before anyone gets it.

use std::borrow::Cow;

use cad3d_model::{names::one_line, step_text};
use serde::{Deserialize, Serialize};
use springrep::{
    ctx::{self, Ctx},
    geom::Surface,
    math::{Transform, Vec3},
    step::{Import, Instance, Part, ReadOptions},
    topo::{Brep, Face, FaceId},
};

use crate::build::{Dock, Element, Failure, LENGTH_TOLERANCE, Role, VOLUME_TOLERANCE};
use crate::build::{agrees, at, proved};
use crate::picture::paint;
use crate::spec::DockSpec;

/// How far a direction read back may lie from the one it was given.
const TURN_TOLERANCE: f64 = 1e-12;
/// Far less than a colour of 256 steps can differ by.
const COLOUR_TOLERANCE: f64 = 1e-4;

/// What was found in a file that agrees with its dock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadBack {
    pub solids: usize,
    /// The most any side, corner or hole read back lies off its figure.
    pub largest_deviation_mm: f64,
}

/// One part about its own origin.
pub fn part(ctx: &Ctx, e: &Element) -> Result<String, Failure> {
    ctx::step::write(ctx, &e.part, e.id).map_err(at("Viết STEP"))
}

/// The whole dock. The rooms of bought parts are in it, and named as what they are.
pub fn assembly(ctx: &Ctx, d: &DockSpec, made: &Dock, name: &str) -> Result<String, Failure> {
    let called: Vec<String> = made.elements.iter().map(|e| product(d, e)).collect();
    let parts: Vec<Part> = made
        .elements
        .iter()
        .zip(&called)
        .map(|(e, name)| Part::new(name, &e.part, Some(colour(e))))
        .collect();
    let instances: Vec<Instance> = made
        .elements
        .iter()
        .enumerate()
        .map(|(k, e)| Instance::new(e.id, k, Transform::translation(e.at)))
        .collect();
    ctx::step::write_assembly(ctx, name, &parts, &instances).map_err(at("Viết STEP"))
}

/// The colour of a part, its red, green and blue from 0 to 1.
fn colour(e: &Element) -> [f64; 3] {
    paint(e.id, false).map(|c| f64::from(c) / 255.0)
}

/// What a part is called in a file for others.
fn product(d: &DockSpec, e: &Element) -> String {
    match (e.role, d.is_measured(e.id)) {
        (Role::Made, _) => e.id.into(),
        (Role::Envelope, true) => format!("{} (envelope)", e.id),
        (Role::Envelope, false) => format!("{} (illustrative envelope, not measured)", e.id),
    }
}

/// Reads a STEP file with no repair. One solid it cannot take is the whole file refused.
pub fn read(ctx: &Ctx, text: &[u8], stage: &str) -> Result<Import, Failure> {
    let options = ReadOptions::default().strict(true);
    let read = ctx::step::read_with(ctx, text, "step", &options).map_err(at(stage))?;
    if !read.rejected.is_empty() {
        return Err(wrong(stage, read.rejected));
    }
    if read.healed.is_empty() && read.tolerant.is_empty() {
        Ok(read)
    } else {
        let m = "hình học trong tệp phải vá mới khép kín";
        Err(wrong(stage, vec![m.into()]))
    }
}

/// The points the edges of face `f` run through: both ends and the middle of each.
fn round(b: &Brep, f: FaceId) -> Vec<Vec3> {
    let mut out = Vec::new();
    let all = b.face(f).loops.iter().flat_map(|l| &b.lp(*l).coedges);
    for e in all.map(|c| b.edge(b.coedge(*c).edge)) {
        out.extend([e.start, e.end].map(|v| b.vertex(v).point));
        let middle = (e.range.0 + e.range.1) / 2.0;
        out.extend(e.curve.as_ref().map(|c| c.eval(middle)));
    }
    out
}

/// What a STEP file calls a face: one of several names where two parts of a wall came to lie in one
/// plane. As a word, for a name of three parts may be read back divided otherwise.
fn called(f: &Face) -> String {
    let all: Vec<String> = f.names.iter().map(ToString::to_string).collect();
    all.join(";")
}

/// Whether two faces have one name and lie on one surface, the same side of it out. No part made
/// here or drawn from lines and arcs has a face on any other kind of surface.
fn same_surface(a: &Face, b: &Face) -> bool {
    let out = |f: &Face, z: Vec3| if f.reversed { -z } else { z };
    let on = match (&a.surface, &b.surface) {
        (Surface::Plane(p), Surface::Plane(q)) => {
            (out(a, p.frame.z) - out(b, q.frame.z)).norm() <= TURN_TOLERANCE
        }
        (Surface::Cylinder(p), Surface::Cylinder(q)) => {
            let axis = q.frame.z;
            a.reversed == b.reversed
                && (p.radius - q.radius).abs() <= LENGTH_TOLERANCE
                && p.frame.z.cross(axis).norm() <= TURN_TOLERANCE
                && (p.frame.origin - q.frame.origin).cross(axis).norm() <= LENGTH_TOLERANCE
        }
        (Surface::Cone(p), Surface::Cone(q)) => {
            // One cone may be run along either way, its angle then 180° on and its sides changed.
            let away = |f: &Face, angle: f64| (angle.cos() > 0.0) != f.reversed;
            let (axis, slope) = (q.frame.z, q.half_angle.tan());
            let off = p.frame.origin - q.frame.origin;
            let is = p.half_angle.tan() * p.frame.z.dot(axis).signum();
            away(a, p.half_angle) == away(b, q.half_angle)
                && p.frame.z.cross(axis).norm() <= TURN_TOLERANCE
                && off.cross(axis).norm() <= LENGTH_TOLERANCE
                && (is - slope).abs() <= TURN_TOLERANCE * (1.0 + slope * slope)
                && (p.radius - (q.radius + off.dot(axis) * slope)).abs() <= LENGTH_TOLERANCE
        }
        (Surface::Sphere(p), Surface::Sphere(q)) => {
            a.reversed == b.reversed
                && (p.radius - q.radius).abs() <= LENGTH_TOLERANCE
                && (p.frame.origin - q.frame.origin).norm() <= LENGTH_TOLERANCE
        }
        (Surface::Torus(p), Surface::Torus(q)) => {
            a.reversed == b.reversed
                && (p.major - q.major).abs() <= LENGTH_TOLERANCE
                && (p.minor - q.minor).abs() <= LENGTH_TOLERANCE
                && p.frame.z.cross(q.frame.z).norm() <= TURN_TOLERANCE
                && (p.frame.origin - q.frame.origin).norm() <= LENGTH_TOLERANCE
        }
        _ => false,
    };
    on && called(a) == called(b)
}

/// How far the points `b` lie from the points `a`, each taken once, if there are as many.
fn apart(a: &[Vec3], b: &[Vec3]) -> Option<f64> {
    let (mut left, mut worst) = (b.to_vec(), 0.0f64);
    for p in a {
        let off = |q: &Vec3| (*q - *p).norm();
        let near = (0..left.len()).min_by(|&i, &j| off(&left[i]).total_cmp(&off(&left[j])))?;
        worst = worst.max(off(&left.swap_remove(near)));
    }
    left.is_empty().then_some(worst)
}

/// Holds `b` face by face to `due`, the solid made here for the same figures: what each is called,
/// what it lies on and where its edges run. How far the worst point of an edge lies off.
pub fn same(b: &Brep, due: &Brep, stage: &str) -> Result<f64, Failure> {
    let (mut left, mut worst) = (b.face_ids().collect::<Vec<_>>(), 0.0f64);
    let mut reasons = Vec::new();
    for f in due.face_ids() {
        let (is, edges) = (due.face(f), round(due, f));
        let mine = |g: &FaceId| {
            let off = same_surface(b.face(*g), is).then(|| apart(&edges, &round(b, *g)))??;
            (off <= LENGTH_TOLERANCE).then_some(off)
        };
        match left
            .iter()
            .enumerate()
            .find_map(|(k, g)| Some((k, mine(g)?)))
        {
            Some((k, off)) => {
                left.swap_remove(k);
                worst = worst.max(off);
            }
            None => {
                reasons.push(format!("không có mặt {} như số liệu", called(is)));
            }
        }
    }
    if reasons.is_empty() && !left.is_empty() {
        reasons.push(format!("có thêm {} mặt", left.len()));
    }
    reasons.truncate(8);
    if reasons.is_empty() {
        Ok(worst)
    } else {
        Err(wrong(stage, reasons))
    }
}

/// Reads the file of one part, which is called `id`, has one solid, `due` but for the last digits,
/// and nothing beside it. The solid, and how far the worst point of an edge lies off.
pub fn alone(
    ctx: &Ctx,
    text: &[u8],
    id: &str,
    due: &Brep,
    stage: &str,
) -> Result<(Brep, f64), Failure> {
    let file = read(ctx, text, stage)?;
    let [body] = file.bodies.as_slice() else {
        let m = format!("có {} khối, cần đúng 1", file.bodies.len());
        return Err(wrong(stage, vec![m]));
    };
    let mut reasons = Vec::new();
    if body.name.as_deref() != Some(id) {
        let is = one_line(body.name.as_deref().unwrap_or_default());
        reasons.push(format!("chi tiết mang tên “{is}”, cần “{id}”"));
    }
    let of_faces = due.face_ids().map(|f| called(due.face(f)));
    let names: Vec<String> = of_faces.chain([id.into()]).collect();
    reasons.extend(step_text::strange(&letters(text), &names));
    if !reasons.is_empty() {
        return Err(wrong(stage, reasons));
    }
    let one = file.body(0).0;
    let off = same(&one, due, stage)?;
    Ok((one, off))
}

/// A STEP file as text. A byte that is none is a letter no such file has.
fn letters(text: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(text)
}

/// A part in the file of a whole: what stands there by the name `id`.
pub struct Due<'a> {
    pub id: &'a str,
    /// What the part is called.
    pub called: String,
    pub colour: [f64; 3],
    pub to: Transform,
    /// Where it stands.
    pub solid: Cow<'a, Brep>,
}

/// Reads the file of a whole and finds each part of `due` in it by name, called, painted and put as
/// it must be, and no other. `hold` holds the solid of part k to what else is known of it, and says
/// how far it is off. `ours` is the file as it is written here: what is said beside the solids is
/// the same, see [`step_text::unlike`].
pub fn together(
    ctx: &Ctx,
    text: &[u8],
    due: &[Due],
    hold: impl Fn(usize, &Brep, &str) -> Result<f64, Failure>,
    ours: &str,
) -> Result<ReadBack, Failure> {
    const STAGE: &str = "Đọc lại STEP của cả cụm";
    let file = read(ctx, text, STAGE)?;
    let mut left: Vec<usize> = (0..file.bodies.len()).collect();
    let (mut reasons, mut worst) = (Vec::new(), 0.0f64);
    for (k, part) in due.iter().enumerate() {
        let id = part.id;
        let mine = |b: &usize| file.bodies[*b].instance.last().is_some_and(|n| n == id);
        let Some(there) = left.iter().position(mine).map(|p| left.swap_remove(p)) else {
            reasons.push(format!("không có khối tên {id}"));
            continue;
        };
        let body = &file.bodies[there];
        let turned = (0..9).any(|i| {
            let (r, c) = (i / 3, i % 3);
            (body.placement.m[r][c] - part.to.r[r][c]).abs() > TURN_TOLERANCE
        });
        // A solid may look the same from two sides: only the way it was put there tells.
        if turned || (body.placement.t - part.to.t).norm() > LENGTH_TOLERANCE {
            reasons.push(format!("{id} không được đặt đúng góc và đúng chỗ"));
        }
        if body.name.as_deref() != Some(part.called.as_str()) {
            reasons.push(format!("{id} không mang tên “{}”", part.called));
        }
        let mut both = body.colour.into_iter().flatten().zip(part.colour);
        if body.colour.is_none() || both.any(|(a, b)| (a - b).abs() > COLOUR_TOLERANCE) {
            reasons.push(format!("{id} không mang màu của nó"));
        }
        let (one, stage) = (file.body(there).0, format!("{STAGE}, {id}"));
        for off in [hold(k, &one, &stage), same(&one, &part.solid, &stage)] {
            match off {
                Ok(off) => worst = worst.max(off),
                Err(Failure::Mismatch { reasons: why, .. }) => {
                    reasons.extend(why.iter().map(|m| format!("{id}: {m}")));
                }
                Err(e) => return Err(e),
            }
        }
    }
    if !left.is_empty() {
        reasons.push(format!("có thêm {} khối không thuộc cụm này", left.len()));
    }
    if reasons.is_empty() {
        reasons = step_text::unlike(&letters(text), ours);
    }
    if reasons.is_empty() {
        Ok(ReadBack {
            solids: file.bodies.len(),
            largest_deviation_mm: worst,
        })
    } else {
        Err(wrong(STAGE, reasons))
    }
}

pub fn wrong(stage: &str, reasons: Vec<String>) -> Failure {
    Failure::Mismatch {
        stage: stage.into(),
        reasons,
    }
}

/// Reads the file of `e`, a part of the dock of `d`, and holds its one solid against the figures.
pub fn verify_part(ctx: &Ctx, text: &[u8], d: &DockSpec, e: &Element) -> Result<ReadBack, Failure> {
    let stage = format!("Đọc lại STEP của {}", e.id);
    let (one, off) = alone(ctx, text, e.id, &e.part, &stage)?;
    Ok(ReadBack {
        solids: 1,
        largest_deviation_mm: off.max(agrees(ctx, &one, d, e.id, &stage)?),
    })
}

/// How `e`, a part of the dock of `d`, is to be found in the file of the whole.
fn due<'a>(d: &DockSpec, e: &'a Element) -> Due<'a> {
    Due {
        id: e.id,
        called: product(d, e),
        colour: colour(e),
        to: Transform::translation(e.at),
        solid: Cow::Borrowed(&e.placed),
    }
}

/// Reads the file of the whole, which is called `name`, and finds every part of `made` in it, where
/// it stands, and no other.
pub fn verify_assembly(
    ctx: &Ctx,
    text: &[u8],
    d: &DockSpec,
    made: &Dock,
    name: &str,
) -> Result<ReadBack, Failure> {
    let due: Vec<Due> = made.elements.iter().map(|e| due(d, e)).collect();
    let hold = |k: usize, b: &Brep, stage: &str| {
        proved(ctx, b, stage)?;
        let (want, room) = (
            &made.elements[k].measures,
            ctx::measure::bbox(ctx, b).map_err(at(stage))?,
        );
        let volume = ctx::measure::volume(ctx, b).map_err(at(stage))?;
        let mut reasons = Vec::new();
        if (volume / want.volume_mm3 - 1.0).abs() > VOLUME_TOLERANCE {
            reasons.push(format!(
                "thể tích đo {volume:.6} mm³, tính {:.6} mm³",
                want.volume_mm3
            ));
        }
        let ends = [(room.min, want.bbox_min), (room.max, want.bbox_max)];
        let sides = ends
            .iter()
            .flat_map(|(is, due)| is.to_array().into_iter().zip(*due));
        let off = sides.fold(0.0f64, |m, (is, due)| m.max((is - due).abs()));
        if off > LENGTH_TOLERANCE {
            reasons.push(format!("khung bao lệch {off:.6} mm"));
        }
        if reasons.is_empty() {
            Ok(off)
        } else {
            Err(wrong(stage, reasons))
        }
    };
    together(ctx, text, &due, hold, &assembly(ctx, d, made, name)?)
}
