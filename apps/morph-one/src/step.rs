//! The digit as STEP files, for reference: the tray, one bar about its own middle, and the whole
//! with every bar standing as chosen, each under its own name. Every file is read back strictly,
//! with no repair, and held corner by corner against the figures before anyone gets it.

use cad3d_model::picture::Rgb;
use lightdock::build::{LENGTH_TOLERANCE, VOLUME_TOLERANCE, proved};
use lightdock::step::{read, solids, wrong};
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
/// How far a direction read back may lie from the one it was given.
const TURN_TOLERANCE: f64 = 1e-12;
/// Far less than a colour of 256 steps can differ by.
const COLOUR_TOLERANCE: f64 = 1e-4;

/// What is written on its own: one bar lying along x about its own middle, or the tray.
pub fn part(ctx: &Ctx, made: &Digit, id: &str) -> Result<String, Failure> {
    let b = if id == TRAY {
        &made.tray
    } else {
        &made.shape.whole
    };
    ctx::step::write(ctx, b, id).map_err(at("Viết STEP"))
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
pub fn verify_part(ctx: &Ctx, text: &[u8], d: &DigitSpec, id: &str) -> Result<ReadBack, Failure> {
    let stage = format!("Đọc lại STEP của {id}");
    let all: Vec<Brep> = solids(&read(ctx, text, &stage)?).collect();
    let [one] = all.as_slice() else {
        let m = format!("có {} khối, cần đúng 1", all.len());
        return Err(wrong(&stage, vec![m]));
    };
    let off = if id == TRAY {
        let volume = d.tray_volume();
        held(ctx, one, &tray_corners(d), volume, TRAY_FACES, &stage)?
    } else {
        let volume = d.bar_volume();
        held(ctx, one, &bar_corners(d), volume, BAR_FACES, &stage)?
    };
    Ok(ReadBack {
        solids: 1,
        largest_deviation_mm: off,
    })
}

/// Reads the file of the whole and finds the tray and each bar in it by name, standing as `s` has
/// it, called what it is and coloured as the side it shows, and nothing else.
pub fn verify_assembly(
    ctx: &Ctx,
    text: &[u8],
    d: &DigitSpec,
    s: &Stand,
) -> Result<ReadBack, Failure> {
    const STAGE: &str = "Đọc lại STEP của cả cụm";
    let file = read(ctx, text, STAGE)?;
    let (angles, mut worst) = (s.angles(), 0.0f64);
    let mut reasons = Vec::new();
    let mut left: Vec<usize> = (0..file.bodies.len()).collect();
    let ids = SEGMENTS.into_iter().chain([TRAY]);
    for (k, id) in ids.enumerate() {
        let bar = angles
            .get(k)
            .map(|a| (placing(d, k, *a), product(id, *a), colour(*a)));
        let mine = |b: &usize| file.bodies[*b].instance.last().is_some_and(|n| n == id);
        let Some(there) = left.iter().position(mine).map(|p| left.swap_remove(p)) else {
            reasons.push(format!("không có khối tên {id}"));
            continue;
        };
        let body = &file.bodies[there];
        let (corners, volume, faces) = match bar {
            Some(_) => (bar_corners(d), d.bar_volume(), BAR_FACES),
            None => (tray_corners(d), d.tray_volume(), TRAY_FACES),
        };
        let (to, called, colour) = bar.unwrap_or((Transform::IDENTITY, TRAY.into(), FRAME));
        let turned = (0..9).any(|i| {
            let (r, c) = (i / 3, i % 3);
            (body.placement.m[r][c] - to.r[r][c]).abs() > TURN_TOLERANCE
        });
        // A bar with either side up is the same solid: only the way it was put there tells.
        if turned || (body.placement.t - to.t).norm() > LENGTH_TOLERANCE {
            reasons.push(format!("{id} không được đặt đúng góc và đúng chỗ"));
        }
        if body.name.as_deref() != Some(called.as_str()) {
            reasons.push(format!("{id} không mang tên “{called}”"));
        }
        let mut both = body.colour.into_iter().flatten().zip(shares(colour));
        if body.colour.is_none() || both.any(|(a, b)| (a - b).abs() > COLOUR_TOLERANCE) {
            reasons.push(format!("{id} không mang màu của mặt đang quay ra"));
        }
        let corners: Vec<Vec3> = corners.iter().map(|p| to.point(*p)).collect();
        let stage = format!("{STAGE}, {id}");
        let off = held(ctx, &file.body(there).0, &corners, volume, faces, &stage)?;
        worst = worst.max(off);
    }
    if !left.is_empty() {
        reasons.push(format!("có thêm {} khối không thuộc cụm này", left.len()));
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
