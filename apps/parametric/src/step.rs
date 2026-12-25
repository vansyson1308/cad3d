//! A model as STEP files: one for each part about its own origin, and one of the whole. In the
//! whole each part is written once, as a product, and every occurrence of it refers to that one and
//! has a place of its own. Every file is read back strictly, with no repair, and held face by face
//! against the solids made here before anyone gets it.

use std::borrow::Cow;

use cad3d_model::picture::Rgb;
use cad3d_model::{names::one_line, step_text};
use lightdock::build::{Failure, LENGTH_TOLERANCE, VOLUME_TOLERANCE, at, proved};
use lightdock::step::{Due, ReadBack, read, same, together, wrong};
use springrep::{
    ctx::{self, Ctx},
    step::{Instance, Part},
    topo::Brep,
};

use crate::expr::said;
use crate::picture::paint;
use crate::review::Examined;

fn shares(c: Rgb) -> [f64; 3] {
    c.map(|c| f64::from(c) / 255.0)
}

/// The part called `id` about its own origin.
pub fn part(ctx: &Ctx, id: &str, b: &Brep) -> Result<String, Failure> {
    ctx::step::write(ctx, b, id).map_err(at("Viết STEP"))
}

/// Every part once, and every occurrence in its place. All parts must have been made.
pub fn assembly(ctx: &Ctx, e: &Examined, name: &str) -> Result<String, Failure> {
    const STAGE: &str = "Viết STEP của cả cụm";
    let missing = || wrong(STAGE, vec!["có chi tiết chưa dựng được".into()]);
    // A part that stands nowhere is not in the whole.
    let used: Vec<usize> = (0..e.parts.len())
        .filter(|k| e.parts[*k].quantity > 0)
        .collect();
    let mut parts = Vec::new();
    for k in &used {
        let p = &e.parts[*k];
        let body = p.body.as_deref().ok_or_else(missing)?;
        parts.push(Part::new(&p.id, body, Some(shares(paint(*k)))));
    }
    let instances: Vec<Instance> = e
        .placed()
        .iter()
        .map(|o| {
            let of = used.iter().position(|k| e.parts[*k].id == o.part);
            Instance::new(&o.id, of.expect("it stands somewhere"), o.to)
        })
        .collect();
    ctx::step::write_assembly(ctx, name, &parts, &instances).map_err(at(STAGE))
}

/// Holds `b` to the volume and the box of `due`, and proves it one sound solid.
fn measured(ctx: &Ctx, b: &Brep, due: &Brep, stage: &str) -> Result<f64, Failure> {
    proved(ctx, b, stage)?;
    let volume = |b| ctx::measure::volume(ctx, b).map_err(at(stage));
    let room = |b| ctx::measure::bbox(ctx, b).map_err(at(stage));
    let (is, want) = (volume(b)?, volume(due)?);
    let mut reasons = Vec::new();
    if (is / want - 1.0).abs() > VOLUME_TOLERANCE {
        reasons.push(format!("thể tích {} mm³, cần {}", said(is), said(want)));
    }
    let (is, want) = (room(b)?, room(due)?);
    let off = [(is.min, want.min), (is.max, want.max)]
        .into_iter()
        .flat_map(|(a, b)| (a - b).to_array())
        .fold(0.0f64, |m, d| m.max(d.abs()));
    if off > LENGTH_TOLERANCE {
        reasons.push(format!("khung bao lệch {} mm", said(off)));
    }
    if reasons.is_empty() {
        Ok(off)
    } else {
        Err(wrong(stage, reasons))
    }
}

/// Reads the file of the part `id`: one solid by that name, `due` but for the last digits, and
/// nothing beside it.
pub fn verify_part(ctx: &Ctx, text: &[u8], id: &str, due: &Brep) -> Result<ReadBack, Failure> {
    let stage = format!("Đọc lại STEP của {id}");
    let file = read(ctx, text, &stage)?;
    let [body] = file.bodies.as_slice() else {
        let m = format!("có {} khối, cần đúng 1", file.bodies.len());
        return Err(wrong(&stage, vec![m]));
    };
    let mut reasons = Vec::new();
    if body.name.as_deref() != Some(id) {
        let is = one_line(body.name.as_deref().unwrap_or_default());
        reasons.push(format!("chi tiết mang tên “{is}”, cần “{id}”"));
    }
    let ours = part(ctx, id, due)?;
    reasons.extend(step_text::unlike(&String::from_utf8_lossy(text), &ours));
    if !reasons.is_empty() {
        return Err(wrong(&stage, reasons));
    }
    let one = file.body(0).0;
    let off = same(&one, due, &stage)?.max(measured(ctx, &one, due, &stage)?);
    Ok(ReadBack {
        solids: 1,
        largest_deviation_mm: off,
    })
}

/// How the whole is built up in its file, counted in the file itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Structure {
    pub definitions: usize,
    pub instances: usize,
}

/// Counts the solids written and the uses made of them in a file that was found sound.
pub fn structure(text: &str) -> Structure {
    let count = |kind: &str| text.matches(&format!("={kind}(")).count();
    Structure {
        definitions: count("MANIFOLD_SOLID_BREP"),
        instances: count("NEXT_ASSEMBLY_USAGE_OCCURRENCE"),
    }
}

/// Reads the file of the whole, which is called `name`, and finds every occurrence in it, by its
/// name, of the right part, where it stands, and no other; each part written once.
pub fn verify_assembly(
    ctx: &Ctx,
    text: &[u8],
    e: &Examined,
    name: &str,
) -> Result<ReadBack, Failure> {
    const STAGE: &str = "Đọc lại STEP của cả cụm";
    let ours = assembly(ctx, e, name)?;
    let mut due = Vec::new();
    for o in e.placed() {
        let k = e
            .parts
            .iter()
            .position(|p| p.id == o.part)
            .expect("resolved");
        due.push(Due {
            id: &o.id,
            called: o.part.clone(),
            colour: shares(paint(k)),
            to: o.to,
            solid: Cow::Owned(
                e.there(o)
                    .ok_or_else(|| wrong(STAGE, vec!["thiếu khối".into()]))?,
            ),
        });
    }
    let hold = |k: usize, b: &Brep, stage: &str| measured(ctx, b, &due[k].solid, stage);
    let back = together(ctx, text, &due, hold, &ours)?;
    let is = structure(&String::from_utf8_lossy(text));
    let want = Structure {
        definitions: e.parts.iter().filter(|p| p.quantity > 0).count(),
        instances: due.len(),
    };
    if is == want {
        return Ok(back);
    }
    let m = format!(
        "có {} chi tiết gốc và {} lần đặt, cần {} và {}",
        is.definitions, is.instances, want.definitions, want.instances
    );
    Err(wrong(STAGE, vec![m]))
}
