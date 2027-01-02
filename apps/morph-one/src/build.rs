//! From the figures to solids, all by the kernel: one bar made lying along x with its middle at
//! the origin, held against what the figures say it must be, then turned and set in its place
//! seven times over. What the kernel refuses is reported as refused.

use std::sync::Arc;

use lightdock::build::{LENGTH_TOLERANCE, VOLUME_TOLERANCE, proved};
use serde::Serialize;
use springrep::{
    ctx::{self, Ctx},
    math::{Aabb, Frame, Transform, Vec2, Vec3},
    profile::Profile,
    topo::Brep,
};

use crate::spec::{DigitSpec, SEGMENTS, across};

pub use lightdock::build::{Failure, at};

/// The name of the tray, beside the seven bars'.
pub const TRAY: &str = "tray";

/// One bar about its own middle, its long axis along x.
#[derive(Clone, Debug)]
pub struct Shape {
    /// All of it in one solid: what is tried against others.
    pub whole: Arc<Brep>,
    /// Its half on the side shown when on, and the other half: what is drawn.
    pub light: Arc<Brep>,
    pub dark: Arc<Brep>,
    /// Room that holds it at every angle.
    pub swept: Arc<Brep>,
    /// A slab of that room's cut through its axis, level with the face of the digit: see
    /// [`section`].
    pub section: Arc<Brep>,
}

/// What was measured on one part, where it stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measures {
    pub volume_mm3: f64,
    /// From the figures alone.
    pub expected_volume_mm3: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub faces: usize,
}

/// One part of the digit at rest, every bar with its light side to the reader.
#[derive(Clone, Debug)]
pub struct Element {
    pub id: &'static str,
    pub placed: Arc<Brep>,
    pub measures: Measures,
}

#[derive(Clone, Debug)]
pub struct Digit {
    pub shape: Shape,
    pub tray: Arc<Brep>,
    /// The seven bars a to g, then the tray.
    pub elements: Vec<Element>,
}

/// The sine and cosine of `degrees`, exact at every right angle.
fn turned(degrees: f64) -> (f64, f64) {
    let quarter = degrees / 90.0;
    if quarter == quarter.round() {
        return match quarter.rem_euclid(4.0) as u8 {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    degrees.to_radians().sin_cos()
}

/// Where bar `k` goes when it has turned by `degrees`, right-handed about its axis: +x for a bar
/// that lies across, +y for one that stands.
pub fn placing(d: &DigitSpec, k: usize, degrees: f64) -> Transform {
    let (s, c) = turned(degrees);
    let m = d.middle(k);
    let r = if across(k) {
        [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
    } else {
        // The turn about x, then a quarter turn that lays x along y.
        [[0.0, -c, s], [1.0, 0.0, 0.0], [0.0, s, c]]
    };
    Transform {
        r,
        t: Vec3::new(m.x, m.y, 0.0),
    }
}

/// `b` moved by `t`.
pub fn moved(b: &Brep, t: &Transform) -> Brep {
    let mut b = b.clone();
    b.transform(t);
    b
}

fn drawn(
    ctx: &Ctx,
    outline: &[Vec2],
    sides: &[&str],
    from: f64,
    to: f64,
    name: &str,
) -> springrep::Result<Brep> {
    let level = Frame::new(Vec3::new(0.0, 0.0, from), Vec3::Z, Vec3::X)?;
    let p = Profile::polygon(outline, sides);
    ctx::sweep::extrude(ctx, &p, &level, to - from, name)
}

fn slab(ctx: &Ctx, d: &DigitSpec, from: f64, to: f64, name: &str) -> springrep::Result<Brep> {
    let sides = ["tip_sw", "s", "tip_se", "tip_ne", "n", "tip_nw"];
    drawn(ctx, &d.outline(), &sides, from, to, name)
}

/// The room a bar is held in at every angle. At a distance x from a tip a bar is x wide each way
/// until its full width, so its farthest corner is at hypot(x, t/2) from the axis: a curve that
/// bends outwards, which the straight cone from t/2 to the full reach holds.
fn swept(ctx: &Ctx, d: &DigitSpec) -> springrep::Result<Brep> {
    let sides = ["axis", "end_e", "cone_e", "round", "cone_w", "end_w"];
    let flat = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::X)?;
    let whole = std::f64::consts::TAU;
    let profile = Profile::polygon(&d.half_section(), &sides);
    ctx::sweep::revolve(ctx, &profile, &flat, Vec3::ZERO, Vec3::X, whole, "swept")
}

/// The cut of that room through its axis, as a slab as thick as the bar with the cut halfway up.
///
/// Two such rooms whose axes lie in one plane are as far apart as their cuts by it. Each is convex
/// and the plane's mirror image of itself: with p and q of them nearest each other, the points
/// halfway from each to its mirror image lie in the rooms and in the plane, and no farther apart.
/// So with slabs of one thickness, both level, the kernel measures the gap between two solids with
/// flat faces instead of between two cones side by side, whose nearest points run along a line.
fn section(ctx: &Ctx, d: &DigitSpec) -> springrep::Result<Brep> {
    let [w, e, se, s_e, s_w, sw] = d.half_section();
    let up = |p: Vec2| Vec2::new(p.x, -p.y);
    debug_assert!(w.y == 0.0 && e.y == 0.0);
    let outline = [up(sw), up(s_w), up(s_e), up(se), se, s_e, s_w, sw];
    let sides = [
        "cone_sw", "south", "cone_se", "end_e", "cone_ne", "north", "cone_nw", "end_w",
    ];
    let t = d.bar.thickness / 2.0;
    drawn(ctx, &outline, &sides, -t, t, "section")
}

fn tray(ctx: &Ctx, d: &DigitSpec) -> springrep::Result<Brep> {
    let square = |[w, h]: [f64; 2]| {
        let (w, h) = (w / 2.0, h / 2.0);
        let p = Vec2::new;
        [p(-w, -h), p(w, -h), p(w, h), p(-w, h)]
    };
    let sides = ["S", "E", "N", "W"];
    let whole = drawn(ctx, &square(d.outside()), &sides, d.bottom(), d.rim(), TRAY)?;
    // Past the rim, so that the cut leaves nothing standing there.
    let (from, to) = (-d.tray.depth, d.rim() + 1.0);
    let room = drawn(ctx, &square(d.inside()), &sides, from, to, "room")?;
    ctx::boolean::difference_all(ctx, &whole, &[&room])
}

/// Holds `b` against the volume and the box the figures give it, and proves it one sound solid.
fn agrees(ctx: &Ctx, b: &Brep, volume: f64, room: &Aabb, stage: &str) -> Result<Measures, Failure> {
    proved(ctx, b, stage)?;
    let is = ctx::measure::volume(ctx, b).map_err(at(stage))?;
    let boxed = ctx::measure::bbox(ctx, b).map_err(at(stage))?;
    let holes = ctx::measure::betti(ctx, b).map_err(at(stage))?;
    let mut reasons = Vec::new();
    if (is - volume).abs() > volume * VOLUME_TOLERANCE {
        reasons.push(format!("thể tích {is:.6} mm³, cần {volume:.6}"));
    }
    let off = (boxed.min - room.min)
        .max_abs()
        .max((boxed.max - room.max).max_abs());
    if off > LENGTH_TOLERANCE {
        reasons.push(format!("khung bao lệch {off:.9} mm"));
    }
    if holes[1] != 0 || holes[2] != 0 {
        reasons.push("có lỗ xuyên hoặc rỗng bên trong".into());
    }
    if !reasons.is_empty() {
        return Err(Failure::Mismatch {
            stage: stage.into(),
            reasons,
        });
    }
    Ok(Measures {
        volume_mm3: is,
        expected_volume_mm3: volume,
        bbox_min: boxed.min.to_array(),
        bbox_max: boxed.max.to_array(),
        faces: b.face_count(),
    })
}

fn boxed(half: [f64; 2], from: f64, to: f64) -> Aabb {
    Aabb {
        min: Vec3::new(-half[0], -half[1], from),
        max: Vec3::new(half[0], half[1], to),
    }
}

/// One bar and the room it sweeps, each held against the figures.
pub fn shape(ctx: &Ctx, d: &DigitSpec) -> Result<Shape, Failure> {
    let t = d.bar.thickness / 2.0;
    let half = [d.bar.length / 2.0, d.bar.width / 2.0];
    let mut out = Vec::new();
    for (stage, name, from, to) in [
        ("Dựng thanh", "bar", -t, t),
        ("Dựng nửa sáng", "light", 0.0, t),
        ("Dựng nửa tối", "dark", -t, 0.0),
    ] {
        let b = slab(ctx, d, from, to, name).map_err(at(stage))?;
        let volume = d.bar_volume() * (to - from) / (2.0 * t);
        agrees(ctx, &b, volume, &boxed(half, from, to), stage)?;
        out.push(Arc::new(b));
    }
    let stage = "Dựng vùng quét";
    let room = swept(ctx, d).map_err(at(stage))?;
    let r = d.reach();
    agrees(
        ctx,
        &room,
        d.swept_volume(),
        &boxed([half[0], r], -r, r),
        stage,
    )?;
    let stage = "Dựng thiết diện vùng quét";
    let cut = section(ctx, d).map_err(at(stage))?;
    let volume = d.section_area() * d.bar.thickness;
    agrees(ctx, &cut, volume, &boxed([half[0], r], -t, t), stage)?;
    let [whole, light, dark] = out.try_into().expect("three were made");
    Ok(Shape {
        whole,
        light,
        dark,
        swept: Arc::new(room),
        section: Arc::new(cut),
    })
}

/// Every part of the digit `d`.
pub fn digit(ctx: &Ctx, d: &DigitSpec) -> Result<Digit, Failure> {
    let shape = shape(ctx, d)?;
    let mut elements = Vec::new();
    for (k, id) in SEGMENTS.into_iter().enumerate() {
        let placed = moved(&shape.whole, &placing(d, k, 0.0));
        let m = d.middle(k);
        let mut half = [d.bar.length / 2.0, d.bar.width / 2.0];
        if !across(k) {
            half.reverse();
        }
        let t = d.bar.thickness / 2.0;
        let mut room = boxed(half, -t, t);
        let to = Vec3::new(m.x, m.y, 0.0);
        (room.min, room.max) = (room.min + to, room.max + to);
        let stage = format!("Đặt thanh {id}");
        elements.push(Element {
            id,
            measures: agrees(ctx, &placed, d.bar_volume(), &room, &stage)?,
            placed: Arc::new(placed),
        });
    }
    let stage = "Dựng khung";
    let made = Arc::new(tray(ctx, d).map_err(at(stage))?);
    let half = d.outside().map(|s| s / 2.0);
    let room = boxed(half, d.bottom(), d.rim());
    elements.push(Element {
        id: TRAY,
        measures: agrees(ctx, &made, d.tray_volume(), &room, stage)?,
        placed: made.clone(),
    });
    Ok(Digit {
        shape,
        tray: made,
        elements,
    })
}
