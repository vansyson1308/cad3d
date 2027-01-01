//! The adapter to springrep: a specification becomes one exact solid, is checked and measured,
//! written as STEP, read back, and measured again against the list of holes. Nothing here draws
//! or guesses a shape: what fails in the kernel is reported as a failure.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::time::{Duration, Instant};

use cad3d_model::step_text;
use serde::Serialize;
use springrep::{
    ctx::{self, Ctx},
    geom::Surface,
    math::{Aabb, Frame, Vec2, Vec3},
    profile::Profile,
    step::ReadOptions,
    topo::Brep,
};

use crate::model::{Hole, PlateSpec, holes};

/// The feature name of the extrusion: its faces are `plate.start`, `plate.A.NE` and so on.
const FEATURE: &str = "plate";

/// How far a measured length may lie from the specified one, in mm. Ten times the kernel's own
/// tolerance for one point; far below anything a shop can hold.
pub const LENGTH_TOLERANCE: f64 = 1e-6;
/// How far a measured volume may lie from the closed form, as a part of it.
pub const VOLUME_TOLERANCE: f64 = 1e-9;

/// The operations that make geometry. The app runs them on springrep; a test runs them on a
/// kernel that fails or lies, to show what the app does then.
pub trait Kernel: Send + Sync {
    fn solid(&self, ctx: &Ctx, spec: &PlateSpec) -> springrep::Result<Brep>;
    fn step(&self, ctx: &Ctx, solid: &Brep, name: &str) -> springrep::Result<String>;
}

pub struct Springrep;

impl Kernel for Springrep {
    /// One profile, the rectangle with a named circle for each hole, extruded from z = 0.
    fn solid(&self, ctx: &Ctx, spec: &PlateSpec) -> springrep::Result<Brep> {
        let rims = holes(spec)
            .into_iter()
            .flat_map(|h| Profile::named_circle(Vec2::new(h.x, h.y), h.d, &h.id).loops);
        let profile = Profile::rect(Vec2::ZERO, spec.plate.width, spec.plate.height)
            .with_holes(rims)
            .normalized()?;
        let base = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::X)?;
        ctx::sweep::extrude(ctx, &profile, &base, spec.plate.thickness, FEATURE)
    }

    fn step(&self, ctx: &Ctx, solid: &Brep, name: &str) -> springrep::Result<String> {
        ctx::step::write(ctx, solid, name)
    }
}

/// A hole as found on a solid: the cylinder's axis, diameter and the heights it spans.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasuredHole {
    /// The hole of the specification it was matched with.
    pub id: Option<String>,
    pub x: f64,
    pub y: f64,
    pub d: f64,
    pub z_min: f64,
    pub z_max: f64,
}

/// What was measured on one solid.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measured {
    pub solids: usize,
    pub faces: usize,
    /// The independent holes through the solid, from its topology.
    pub through_holes: u64,
    pub volume: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub holes: Vec<MeasuredHole>,
}

/// How far a solid lies from its specification, each figure the largest of its kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deviation {
    pub axis: f64,
    pub diameter: f64,
    pub bbox: f64,
    /// As a part of the closed-form volume.
    pub volume_relative: f64,
}

/// A solid that agreed with its specification.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verified {
    pub measured: Measured,
    pub deviation: Deviation,
    /// What a STEP file calls the part, where the solid was read from one.
    #[serde(skip)]
    pub product: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// A later request took this one's place.
    Canceled,
    /// The kernel refused the shape or an operation on it.
    Kernel { stage: &'static str, reason: String },
    /// The kernel answered, and what it made is not the plate asked for.
    Mismatch {
        stage: &'static str,
        reasons: Vec<String>,
    },
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Canceled => write!(f, "đã hủy vì có yêu cầu mới hơn"),
            Failure::Kernel { stage, reason } => write!(f, "{stage}: {reason}"),
            Failure::Mismatch { stage, reasons } => write!(f, "{stage}: {}", reasons.join("; ")),
        }
    }
}

impl std::error::Error for Failure {}

/// Maps a kernel error at `stage`, keeping a cancellation apart from a refusal.
fn at(stage: &'static str) -> impl Fn(springrep::Error) -> Failure {
    move |e| match e {
        springrep::Error::Canceled => Failure::Canceled,
        e => Failure::Kernel {
            stage,
            reason: e.to_string(),
        },
    }
}

/// The plate's volume in closed form: the blank less eight cylinders.
pub fn expected_volume(spec: &PlateSpec) -> f64 {
    let p = &spec.plate;
    let drilled: f64 = holes(spec).iter().map(|h| PI * h.r() * h.r()).sum();
    p.thickness * (p.width * p.height - drilled)
}

/// Measures `b`, pairing each cylinder with the nearest of `want` within the tolerance. The pieces
/// of one cylinder, where a writer or a reader split it, count as one hole.
fn measure(ctx: &Ctx, b: &Brep, want: &[Hole]) -> springrep::Result<(Measured, Vec<String>)> {
    let mut odd = Vec::new();
    let mut found: Vec<MeasuredHole> = Vec::new();
    let mut planes = 0;
    for f in b.face_ids() {
        let face = b.face(f);
        let c = match &face.surface {
            Surface::Plane(_) => {
                planes += 1;
                continue;
            }
            Surface::Cylinder(c) => c,
            _ => {
                odd.push("có mặt cong không phải mặt trụ".to_string());
                continue;
            }
        };
        let axis = c.frame.z;
        if axis.x.hypot(axis.y) > 1e-9 {
            odd.push(format!(
                "trục lỗ tại ({:.4}; {:.4}) không vuông góc với tấm",
                c.frame.origin.x, c.frame.origin.y
            ));
        }
        if !face.reversed {
            odd.push("có mặt trụ lồi, không phải lỗ".to_string());
        }
        let span = ctx::measure::face_bbox(ctx, b, f)?;
        let (x, y, d) = (c.frame.origin.x, c.frame.origin.y, 2.0 * c.radius);
        let same = |h: &&mut MeasuredHole| {
            (h.x - x).hypot(h.y - y) <= LENGTH_TOLERANCE && (h.d - d).abs() <= LENGTH_TOLERANCE
        };
        match found.iter_mut().find(same) {
            Some(h) => {
                h.z_min = h.z_min.min(span.min.z);
                h.z_max = h.z_max.max(span.max.z);
            }
            None => found.push(MeasuredHole {
                id: None,
                x,
                y,
                d,
                z_min: span.min.z,
                z_max: span.max.z,
            }),
        }
    }
    if planes < 6 {
        odd.push(format!("chỉ có {planes} mặt phẳng, tấm cần 6"));
    }
    for h in want {
        let nearest = found
            .iter_mut()
            .filter(|m| m.id.is_none())
            .min_by(|m, n| distance(m, h).total_cmp(&distance(n, h)));
        if let Some(m) = nearest
            && distance(m, h) <= LENGTH_TOLERANCE
        {
            m.id = Some(h.id.clone());
        }
    }
    found.sort_by_key(|m| {
        want.iter()
            .position(|h| Some(&h.id) == m.id.as_ref())
            .unwrap_or(usize::MAX)
    });
    let Aabb { min, max } = ctx::measure::bbox(ctx, b)?;
    let measured = Measured {
        solids: b.solid_ids().count(),
        faces: b.face_ids().count(),
        through_holes: ctx::measure::betti(ctx, b)?[1],
        volume: ctx::measure::volume(ctx, b)?,
        bbox_min: [min.x, min.y, min.z],
        bbox_max: [max.x, max.y, max.z],
        holes: found,
    };
    Ok((measured, odd))
}

fn distance(m: &MeasuredHole, h: &Hole) -> f64 {
    (m.x - h.x).hypot(m.y - h.y)
}

/// Checks `b` as a solid and against `spec`: one body, its box, its volume, and each hole's axis,
/// diameter and depth. The volume alone would pass a hole drilled in the wrong place.
pub fn verify(
    ctx: &Ctx,
    b: &Brep,
    spec: &PlateSpec,
    stage: &'static str,
) -> Result<Verified, Failure> {
    let issues = ctx::check::check(ctx, b).map_err(at(stage))?;
    if !issues.is_empty() {
        return Err(Failure::Mismatch {
            stage,
            reasons: issues.into_iter().map(|i| i.message).collect(),
        });
    }
    let want = holes(spec);
    let (measured, mut wrong) = measure(ctx, b, &want).map_err(at(stage))?;
    let p = &spec.plate;
    if measured.solids != 1 {
        wrong.push(format!("có {} khối, cần đúng 1", measured.solids));
    }
    if measured.through_holes != want.len() as u64 {
        wrong.push(format!(
            "có {} lỗ thông, cần {}",
            measured.through_holes,
            want.len()
        ));
    }
    if measured.holes.len() != want.len() {
        wrong.push(format!(
            "có {} mặt trụ lỗ, cần {}",
            measured.holes.len(),
            want.len()
        ));
    }
    let mut deviation = Deviation::default();
    for h in &want {
        let Some(m) = measured
            .holes
            .iter()
            .find(|m| m.id.as_deref() == Some(&h.id))
        else {
            wrong.push(format!(
                "không thấy lỗ {} tại ({:.4}; {:.4})",
                h.id, h.x, h.y
            ));
            continue;
        };
        deviation.axis = deviation.axis.max(distance(m, h));
        deviation.diameter = deviation.diameter.max((m.d - h.d).abs());
        if (m.d - h.d).abs() > LENGTH_TOLERANCE {
            wrong.push(format!("lỗ {} đo được Ø{:.4}, cần Ø{:.4}", h.id, m.d, h.d));
        }
        if m.z_min.abs() > LENGTH_TOLERANCE || (m.z_max - p.thickness).abs() > LENGTH_TOLERANCE {
            wrong.push(format!(
                "lỗ {} không xuyên hết bề dày: z từ {:.4} đến {:.4}",
                h.id, m.z_min, m.z_max
            ));
        }
    }
    let half = [p.width / 2.0, p.height / 2.0];
    let want_min = [-half[0], -half[1], 0.0];
    let want_max = [half[0], half[1], p.thickness];
    for k in 0..3 {
        deviation.bbox = deviation
            .bbox
            .max((measured.bbox_min[k] - want_min[k]).abs())
            .max((measured.bbox_max[k] - want_max[k]).abs());
    }
    if deviation.bbox > LENGTH_TOLERANCE {
        wrong.push(format!("khung bao lệch {:.6} mm", deviation.bbox));
    }
    let volume = expected_volume(spec);
    deviation.volume_relative = ((measured.volume - volume) / volume).abs();
    if deviation.volume_relative > VOLUME_TOLERANCE {
        wrong.push(format!(
            "thể tích đo {:.6} mm³, tính {volume:.6} mm³",
            measured.volume
        ));
    }
    if wrong.is_empty() {
        Ok(Verified {
            measured,
            deviation,
            product: None,
        })
    } else {
        Err(Failure::Mismatch {
            stage,
            reasons: wrong,
        })
    }
}

/// Reads STEP text strictly, taking no repair, and verifies the solid it holds.
pub fn verify_step(ctx: &Ctx, text: &str, spec: &PlateSpec) -> Result<Verified, Failure> {
    const STAGE: &str = "Đọc lại STEP";
    let mismatch = |reasons: Vec<String>| Failure::Mismatch {
        stage: STAGE,
        reasons,
    };
    if !text.contains("FILE_SCHEMA(('AUTOMOTIVE_DESIGN ") {
        return Err(mismatch(vec!["tệp không theo lược đồ AP214".into()]));
    }
    let import = ctx::step::read_with(
        ctx,
        text.as_bytes(),
        FEATURE,
        &ReadOptions::default().strict(true),
    )
    .map_err(at(STAGE))?;
    let mut wrong = import.rejected.clone();
    if !(import.healed.is_empty() && import.tolerant.is_empty()) {
        wrong.push("hình học trong tệp phải vá mới khép kín".into());
    }
    if !import.crossed.is_empty() {
        wrong.push("khối trong tệp tự chạm hoặc tự cắt".into());
    }
    if !wrong.is_empty() {
        return Err(mismatch(wrong));
    }
    let v = verify(ctx, &import.brep, spec, STAGE)?;
    let product = import.bodies.into_iter().next().and_then(|b| b.name);
    let want = holes(spec);
    let mut wrong = misnamed(&import.brep, &want);
    let sides = ["start", "end", "u_min", "u_max", "v_min", "v_max"].into_iter();
    let faces = sides.chain(want.iter().map(|h| h.id.as_str()));
    let names: Vec<String> = faces
        .map(|f| format!("{FEATURE}.{f}"))
        .chain(product.clone())
        .collect();
    wrong.extend(step_text::strange(text, &names));
    if !wrong.is_empty() {
        return Err(mismatch(wrong));
    }
    Ok(Verified { product, ..v })
}

/// The walls that are not named for the hole they are of. Two holes of one size changed about are
/// the same solid, and only this tells.
fn misnamed(b: &Brep, want: &[Hole]) -> Vec<String> {
    let wall = |f| {
        let Surface::Cylinder(c) = &b.face(f).surface else {
            return None;
        };
        let (x, y) = (c.frame.origin.x, c.frame.origin.y);
        let near = |h: &&Hole| (h.x - x).hypot(h.y - y) <= LENGTH_TOLERANCE;
        let id = &want.iter().find(near)?.id;
        let names: Vec<String> = b.face(f).names.iter().map(ToString::to_string).collect();
        let right = names == [format!("{FEATURE}.{id}")];
        (!right).then(|| format!("mặt lỗ {id} mang tên {:?}", names.join(";")))
    };
    b.face_ids().filter_map(wall).collect()
}

/// A face of the display mesh, by its index in the mesh.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceInfo {
    pub name: String,
    pub hole: Option<String>,
}

/// The solid as a viewer draws it: binary glTF from the kernel, and what each face index is.
pub struct Shown {
    pub glb: Vec<u8>,
    pub faces: Vec<FaceInfo>,
    pub triangles: usize,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timings {
    pub solid_ms: f64,
    pub verify_ms: f64,
    pub step_ms: f64,
    pub read_back_ms: f64,
    pub mesh_ms: f64,
}

/// Everything one build made, all from one solid.
pub struct Built {
    pub solid: Verified,
    pub step: String,
    pub step_read_back: Verified,
    pub shown: Shown,
    pub timings: Timings,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// Meshes `b` for display, and names each of the mesh's faces from the kernel's own face names.
fn show(ctx: &Ctx, b: &Brep, want: &[Hole]) -> Result<Shown, Failure> {
    const STAGE: &str = "Dựng hình hiển thị";
    let d = ctx::mesh::display::display(ctx, b).map_err(at(STAGE))?;
    let faces: Vec<FaceInfo> = d
        .ids
        .iter()
        .map(|&f| {
            let names: Vec<&str> = b.face(f).names.iter().map(|n| n.face.as_str()).collect();
            FaceInfo {
                hole: want
                    .iter()
                    .find(|h| names.contains(&h.id.as_str()))
                    .map(|h| h.id.clone()),
                name: names.join("+"),
            }
        })
        .collect();
    let mut walls: BTreeMap<&str, usize> = BTreeMap::new();
    for id in faces.iter().filter_map(|f| f.hole.as_deref()) {
        *walls.entry(id).or_default() += 1;
    }
    if walls.len() != want.len() {
        return Err(Failure::Mismatch {
            stage: STAGE,
            reasons: vec![format!(
                "{} lỗ có mặt trong hình 3D, cần {}",
                walls.len(),
                want.len()
            )],
        });
    }
    Ok(Shown {
        glb: ctx::mesh::display::glb_with_edges(ctx, &d, None).map_err(at(STAGE))?,
        triangles: d.faces.iter().map(|f| f.triangles.len()).sum(),
        faces,
    })
}

/// The solid of `spec`, checked against its figures, and what was measured on it.
pub fn checked_solid(
    kernel: &dyn Kernel,
    ctx: &Ctx,
    spec: &PlateSpec,
) -> Result<(Brep, Measured), Failure> {
    let b = kernel.solid(ctx, spec).map_err(at("Dựng khối"))?;
    let found = verify(ctx, &b, spec, "Kiểm tra khối")?;
    Ok((b, found.measured))
}

/// Builds `spec` and proves it: solid, checks, STEP text, the same checks on what the text says,
/// and the mesh. `name` is the product name in the STEP file.
pub fn build(
    kernel: &dyn Kernel,
    ctx: &Ctx,
    spec: &PlateSpec,
    name: &str,
) -> Result<Built, Failure> {
    let mut timings = Timings::default();
    let t = Instant::now();
    let b = kernel.solid(ctx, spec).map_err(at("Dựng khối"))?;
    timings.solid_ms = ms(t.elapsed());
    let t = Instant::now();
    let solid = verify(ctx, &b, spec, "Kiểm tra khối")?;
    timings.verify_ms = ms(t.elapsed());
    let t = Instant::now();
    let step = kernel.step(ctx, &b, name).map_err(at("Ghi STEP"))?;
    timings.step_ms = ms(t.elapsed());
    let t = Instant::now();
    let step_read_back = verify_step(ctx, &step, spec)?;
    timings.read_back_ms = ms(t.elapsed());
    let t = Instant::now();
    let shown = show(ctx, &b, &holes(spec))?;
    timings.mesh_ms = ms(t.elapsed());
    Ok(Built {
        solid,
        step,
        step_read_back,
        shown,
        timings,
    })
}
