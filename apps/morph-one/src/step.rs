//! The digit as STEP files, for reference: the tray, one bar about its own middle, and the whole
//! with every bar standing as chosen, each under its own name. Every file is read back strictly,
//! with no repair, and held corner by corner against the figures before anyone gets it.

use std::borrow::Cow;

use cad3d_model::picture::Rgb;
use lightdock::build::{LENGTH_TOLERANCE, VOLUME_TOLERANCE, proved};
use lightdock::step::{Due, alone, together, wrong};
use springrep::{
    ctx::{self, Ctx},
    geom::Surface,
    math::{Transform, Vec3},
    step::{Instance, Part},
    topo::Brep,
};

use crate::build::{Digit, Failure, TRAY, at, placing};
use crate::picture::{DARK, FRAME, LIGHT};
use crate::spec::{DigitSpec, SEGMENTS};
use crate::stand::{Side, Stand};

pub use lightdock::step::ReadBack;

/// The file of the one bar that is there seven times.
pub const BAR: &str = "bar";

/// What is written on its own: one bar lying along x about its own middle, or the tray.
pub fn part(ctx: &Ctx, made: &Digit, id: &str) -> Result<String, Failure> {
    ctx::step::write(ctx, solid(made, id), id).map_err(at("Viết STEP"))
}

/// The tray, or the bar about its own middle.
fn solid<'a>(made: &'a Digit, id: &str) -> &'a Brep {
    if id == TRAY {
        &made.tray
    } else {
        &made.shape.whole
    }
}

/// What a bar is called in a file for others: its name, its angle, and the side the reader sees.
/// A bar is the same solid with either side up, so the shape alone does not tell.
fn product(id: &str, degrees: f64) -> String {
    let side = match Side::at(degrees) {
        Side::Light => "light side out",
        Side::Dark => "dark side out",
        Side::Edge => "on edge",
    };
    format!("{id} ({degrees} deg, {side})")
}

fn colour(degrees: f64) -> Rgb {
    match Side::at(degrees) {
        Side::Light => LIGHT,
        Side::Dark => DARK,
        Side::Edge => FRAME,
    }
}

/// A colour as STEP has it: red, green and blue from 0 to 1.
fn shares(c: Rgb) -> [f64; 3] {
    c.map(|c| f64::from(c) / 255.0)
}

/// The tray and the seven bars as they stand at `s`.
pub fn assembly(
    ctx: &Ctx,
    d: &DigitSpec,
    made: &Digit,
    s: &Stand,
    name: &str,
) -> Result<String, Failure> {
    let angles = s.angles();
    let called: Vec<String> = (0..7).map(|k| product(SEGMENTS[k], angles[k])).collect();
    let shown = |c| Some(shares(c));
    let bars = (0..7).map(|k| Part::new(&called[k], &made.shape.whole, shown(colour(angles[k]))));
    let parts: Vec<Part> = bars
        .chain([Part::new(TRAY, &made.tray, shown(FRAME))])
        .collect();
    let bars = (0..7).map(|k| Instance::new(SEGMENTS[k], k, placing(d, k, angles[k])));
    let all: Vec<Instance> = bars
        .chain([Instance::new(TRAY, 7, Transform::IDENTITY)])
        .collect();
    ctx::step::write_assembly(ctx, name, &parts, &all).map_err(at("Viết STEP"))
}

/// The corners of a bar about its own middle, from the figures alone.
fn bar_corners(d: &DigitSpec) -> Vec<Vec3> {
    let t = d.bar.thickness / 2.0;
    let up = |z: f64| d.outline().map(|p| Vec3::new(p.x, p.y, z));
    [up(-t), up(t)].concat()
}

/// The corners of the tray: two boxes, one within the other.
fn tray_corners(d: &DigitSpec) -> Vec<Vec3> {
    let mut out = Vec::new();
    for ([w, h], low) in [(d.outside(), d.bottom()), (d.inside(), -d.tray.depth)] {
        for z in [low, d.rim()] {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                out.push(Vec3::new(x * w / 2.0, y * h / 2.0, z));
            }
        }
    }
    out
}

/// Holds `b` to the corners and the volume it must have, all its faces flat, and proves it one
/// sound solid. How far the worst corner lies off.
fn held(
    ctx: &Ctx,
    b: &Brep,
    corners: &[Vec3],
    volume: f64,
    faces: usize,
    stage: &str,
) -> Result<f64, Failure> {
    proved(ctx, b, stage)?;
    let mut reasons = Vec::new();
    let is = ctx::measure::volume(ctx, b).map_err(at(stage))?;
    if (is - volume).abs() > volume * VOLUME_TOLERANCE {
        reasons.push(format!("thể tích {is:.6} mm³, cần {volume:.6}"));
    }
    let flat = |f| matches!(b.face(f).surface, Surface::Plane(_));
    if b.face_count() != faces || !b.face_ids().all(flat) {
        reasons.push(format!("cần đúng {faces} mặt phẳng"));
    }
    let mut there: Vec<Vec3> = b.vertex_ids().map(|v| b.vertex(v).point).collect();
    if there.len() != corners.len() {
        reasons.push(format!("có {} góc, cần {}", there.len(), corners.len()));
    }
    let mut worst = 0.0f64;
    for c in corners {
        let off = |p: &Vec3| (*p - *c).norm();
        let near = (0..there.len()).min_by(|&i, &j| off(&there[i]).total_cmp(&off(&there[j])));
        if let Some(k) = near {
            worst = worst.max(off(&there.swap_remove(k)));
        }
    }
    if worst > LENGTH_TOLERANCE {
        reasons.push(format!("có góc lệch {worst:.9} mm"));
    }
    if reasons.is_empty() {
        Ok(worst)
    } else {
        Err(wrong(stage, reasons))
    }
}

const BAR_FACES: usize = 8;
const TRAY_FACES: usize = 11;

/// Reads the file of the bar or of the tray and holds its one solid against the figures.
pub fn verify_part(
    ctx: &Ctx,
    text: &[u8],
    d: &DigitSpec,
    made: &Digit,
    id: &str,
) -> Result<ReadBack, Failure> {
    let stage = format!("Đọc lại STEP của {id}");
    let (one, off) = alone(ctx, text, id, solid(made, id), &stage)?;
    Ok(ReadBack {
        solids: 1,
        largest_deviation_mm: off.max(figured(ctx, &one, d, id, Transform::IDENTITY, &stage)?),
    })
}

/// Holds `b` against the figures of the bar or of the tray, put where `to` puts it.
fn figured(
    ctx: &Ctx,
    b: &Brep,
    d: &DigitSpec,
    id: &str,
    to: Transform,
    stage: &str,
) -> Result<f64, Failure> {
    let (corners, volume, faces) = if id == TRAY {
        (tray_corners(d), d.tray_volume(), TRAY_FACES)
    } else {
        (bar_corners(d), d.bar_volume(), BAR_FACES)
    };
    let corners: Vec<Vec3> = corners.iter().map(|p| to.point(*p)).collect();
    held(ctx, b, &corners, volume, faces, stage)
}

/// Reads the file of the whole, which is called `name`, and finds the tray and each bar in it by
/// name, standing as `s` has it, called what it is and coloured as the side it shows, and nothing
/// else.
pub fn verify_assembly(
    ctx: &Ctx,
    text: &[u8],
    d: &DigitSpec,
    made: &Digit,
    s: &Stand,
    name: &str,
) -> Result<ReadBack, Failure> {
    let angles = s.angles();
    let one = |(k, id): (usize, &'static str)| -> Due {
        let bar = angles.get(k);
        let to = bar.map_or(Transform::IDENTITY, |a| placing(d, k, *a));
        let mut there = solid(made, id).clone();
        there.transform(&to);
        Due {
            id,
            called: bar.map_or(id.into(), |a| product(id, *a)),
            colour: shares(bar.map_or(FRAME, |a| colour(*a))),
            to,
            solid: Cow::Owned(there),
        }
    };
    let ids = SEGMENTS.into_iter().chain([TRAY]);
    let due: Vec<Due> = ids.enumerate().map(one).collect();
    let hold = |k: usize, b: &Brep, stage: &str| figured(ctx, b, d, due[k].id, due[k].to, stage);
    together(ctx, text, &due, hold, &assembly(ctx, d, made, s, name)?)
}
