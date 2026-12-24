//! The dock as STEP files: one for each part that is made, about the part's own origin, and one
//! of the whole with every part a product set in its place. Every file is read back strictly, with
//! no repair, and held against the figures before anyone gets it.

use serde::{Deserialize, Serialize};
use springrep::{
    ctx::{self, Ctx},
    math::{Aabb, Transform},
    step::{Import, Instance, Part, ReadOptions},
    topo::Brep,
};

use crate::build::{Dock, Element, Failure, LENGTH_TOLERANCE, Role, VOLUME_TOLERANCE};
use crate::build::{agrees, at, proved};
use crate::picture::paint;
use crate::spec::DockSpec;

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
        .map(|(e, name)| {
            let colour = paint(e.id, false).map(|c| f64::from(c) / 255.0);
            Part::new(name, &e.part, Some(colour))
        })
        .collect();
    let instances: Vec<Instance> = made
        .elements
        .iter()
        .enumerate()
        .map(|(k, e)| Instance::new(e.id, k, Transform::translation(e.at)))
        .collect();
    ctx::step::write_assembly(ctx, name, &parts, &instances).map_err(at("Viết STEP"))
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
    if read.rejected.is_empty() {
        Ok(read)
    } else {
        Err(wrong(stage, read.rejected))
    }
}

/// The solids of a file, each on its own: parts that touch are no fault of the file.
pub fn solids(read: &Import) -> impl Iterator<Item = Brep> + '_ {
    (0..read.bodies.len()).map(|k| read.body(k).0)
}

pub fn wrong(stage: &str, reasons: Vec<String>) -> Failure {
    Failure::Mismatch {
        stage: stage.into(),
        reasons,
    }
}

/// Reads the file of part `id` and holds its one solid against the figures.
pub fn verify_part(ctx: &Ctx, text: &[u8], d: &DockSpec, id: &str) -> Result<ReadBack, Failure> {
    let stage = format!("Đọc lại STEP của {id}");
    let all: Vec<Brep> = solids(&read(ctx, text, &stage)?).collect();
    let [one] = all.as_slice() else {
        return Err(wrong(
            &stage,
            vec![format!("có {} khối, cần đúng 1", all.len())],
        ));
    };
    Ok(ReadBack {
        solids: 1,
        largest_deviation_mm: agrees(ctx, one, d, id, &stage)?,
    })
}

/// Reads the file of the whole and finds every part of `made` in it, where it stands, and no
/// other.
pub fn verify_assembly(ctx: &Ctx, text: &[u8], made: &Dock) -> Result<ReadBack, Failure> {
    const STAGE: &str = "Đọc lại STEP của cả cụm";
    let kernel = at(STAGE);
    let mut found: Vec<(Aabb, f64)> = Vec::new();
    for b in solids(&read(ctx, text, STAGE)?) {
        proved(ctx, &b, STAGE)?;
        found.push((
            ctx::measure::bbox(ctx, &b).map_err(&kernel)?,
            ctx::measure::volume(ctx, &b).map_err(&kernel)?,
        ));
    }
    let (solids, mut worst) = (found.len(), 0.0f64);
    let mut reasons = Vec::new();
    for e in &made.elements {
        let (lo, hi) = (e.measures.bbox_min, e.measures.bbox_max);
        let off = |room: &Aabb| {
            let (min, max) = (room.min.to_array(), room.max.to_array());
            (0..3).fold(0.0f64, |m, k| {
                m.max((min[k] - lo[k]).abs()).max((max[k] - hi[k]).abs())
            })
        };
        let near = found.iter().position(|(room, v)| {
            off(room) <= LENGTH_TOLERANCE
                && (v / e.measures.volume_mm3 - 1.0).abs() <= VOLUME_TOLERANCE
        });
        match near {
            Some(k) => worst = worst.max(off(&found.swap_remove(k).0)),
            None => reasons.push(format!(
                "không có khối nào trùng với {} tại chỗ của nó",
                e.id
            )),
        }
    }
    if !found.is_empty() {
        reasons.push(format!("có thêm {} khối không thuộc cụm này", found.len()));
    }
    if reasons.is_empty() {
        return Ok(ReadBack {
            solids,
            largest_deviation_mm: worst,
        });
    }
    Err(wrong(STAGE, reasons))
}
