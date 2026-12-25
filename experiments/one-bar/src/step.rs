//! The bar on its shaft and its two bearings as one STEP file, read back strictly, with no repair,
//! and held face by face against the solids made for the same figures before anyone gets it.

use std::borrow::Cow;

use lightdock::build::VOLUME_TOLERANCE;
use lightdock::step::{Due, together, wrong};
use morph_one::picture::{DARK, FRAME, LIGHT};
use springrep::{
    ctx::{self, Ctx},
    math::Transform,
    step::{Instance, Part},
    topo::Brep,
};

use crate::build::{ENDS, Failure, Unit, at, bearing_at};
use crate::spec::Bench;

pub use lightdock::step::ReadBack;

pub const NAME: &str = "one bar on a shaft, illustrative sizes, nothing measured";

/// The places in the file, by name in ASCII: the part each is, and where it stands.
fn places(b: &Bench) -> [(&'static str, usize, Transform); 5] {
    let [left, right] = ENDS.map(|e| bearing_at(b, e.1));
    [
        ("piece", 0, Transform::IDENTITY),
        ("support-left", 1, left),
        ("cap-left", 2, left),
        ("support-right", 1, right),
        ("cap-right", 2, right),
    ]
}

/// The three parts, what each is called, its colour and its volume by the figures.
fn parts<'a>(b: &Bench, u: &'a Unit) -> [(&'a Brep, &'static str, [f64; 3], f64); 3] {
    let colour = |c: [u8; 3]| c.map(|v| f64::from(v) / 255.0);
    let [below, above] = b.bearing_volumes();
    [
        (
            &u.piece,
            "bar and shaft (illustrative)",
            colour(LIGHT),
            b.piece_volume(),
        ),
        (
            &u.support,
            "lower bearing half (illustrative)",
            colour(FRAME),
            below,
        ),
        (&u.cap, "bearing cap (illustrative)", colour(DARK), above),
    ]
}

pub fn write(ctx: &Ctx, b: &Bench, u: &Unit) -> Result<String, Failure> {
    let parts = parts(b, u).map(|(solid, name, colour, _)| Part::new(name, solid, Some(colour)));
    let all = places(b).map(|(id, part, to)| Instance::new(id, part, to));
    ctx::step::write_assembly(ctx, NAME, &parts, &all).map_err(at("Viết STEP"))
}

/// Finds in `text` the five solids of the mount and no other, each where and what it must be.
pub fn verify(ctx: &Ctx, text: &[u8], b: &Bench, u: &Unit) -> Result<ReadBack, Failure> {
    let parts = parts(b, u);
    let due: Vec<Due> = places(b)
        .into_iter()
        .map(|(id, part, to)| {
            let mut solid = parts[part].0.clone();
            solid.transform(&to);
            Due {
                id,
                called: parts[part].1.into(),
                colour: parts[part].2,
                to,
                solid: Cow::Owned(solid),
            }
        })
        .collect();
    let volumes = places(b).map(|p| parts[p.1].3);
    let hold = |k: usize, solid: &Brep, stage: &str| {
        lightdock::build::proved(ctx, solid, stage)?;
        let is = ctx::measure::volume(ctx, solid).map_err(at(stage))?;
        if (is / volumes[k] - 1.0).abs() > VOLUME_TOLERANCE {
            let m = format!("thể tích {is:.6} mm³, cần {:.6}", volumes[k]);
            return Err(wrong(stage, vec![m]));
        }
        Ok(0.0)
    };
    together(ctx, text, &due, hold, &write(ctx, b, u)?)
}
