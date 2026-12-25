//! From the figures to solids, all by the kernel, each held against what the figures say it is.

use std::f64::consts::PI;
use std::sync::Arc;

use lightdock::build::{LENGTH_TOLERANCE, VOLUME_TOLERANCE, proved};
use morph_one::build::{Digit, digit, placing};
use springrep::{
    ctx::{self, Ctx},
    math::{Aabb, Frame, Transform, Vec2, Vec3},
    profile::{NamedSegment, Profile},
    topo::Brep,
};

use crate::spec::Bench;

pub use lightdock::build::{Failure, at};

/// The parts of one bar's mount about the bar's own middle: the right-hand end is at +x.
#[derive(Clone, Debug)]
pub struct Unit {
    /// The bar and the shaft in one piece: all that turns.
    pub piece: Arc<Brep>,
    /// The same two apart, for what may touch the one may not touch the other.
    pub bar: Arc<Brep>,
    pub shaft: Arc<Brep>,
    /// The lower half of a bearing, standing on the floor, about the middle of its own length.
    pub support: Arc<Brep>,
    /// The upper half.
    pub cap: Arc<Brep>,
    /// Room that holds the bar at every angle, and a slab of that room's cut through the axis: see
    /// `morph_one::build`.
    pub room: Arc<Brep>,
    pub section: Arc<Brep>,
    /// Room that holds a cap, the bar at rest and the shaft all the way up.
    pub cap_way: Arc<Brep>,
    pub bar_way: Arc<Brep>,
    pub shaft_way: Arc<Brep>,
}

#[derive(Clone, Debug)]
pub struct Made {
    pub unit: Unit,
    /// The digit's tray, in the frame of the bar tried.
    pub frame: Arc<Brep>,
}

/// The two ends, by name, and the side of the bar each is on.
pub const ENDS: [(&str, f64); 2] = [("trái", -1.0), ("phải", 1.0)];

/// Where the bearing on side `side` goes.
pub fn bearing_at(b: &Bench, side: f64) -> Transform {
    let [from, to] = b.stations();
    Transform::translation(Vec3::new(side * (from + to) / 2.0, 0.0, 0.0))
}

/// Where bar `k` of the digit stands, turned by `degrees`, in the frame of the bar tried.
pub fn beside(b: &Bench, k: usize, degrees: f64) -> Transform {
    let own = b.bar().expect("the figures were looked at first");
    placing(&b.digit, k, degrees).then(&placing(&b.digit, own, 0.0).inverse())
}

/// `outline`, drawn across the shaft, y to the right and z up, from `from` to `to` along it.
fn along(
    ctx: &Ctx,
    outline: Vec<NamedSegment>,
    [from, to]: [f64; 2],
    name: &str,
) -> springrep::Result<Brep> {
    let across = Frame::new(Vec3::new(from, 0.0, 0.0), Vec3::X, Vec3::Y)?;
    ctx::sweep::extrude(ctx, &Profile::outline(outline), &across, to - from, name)
}

fn slab(ctx: &Ctx, b: &Bench, [from, to]: [f64; 2], name: &str) -> springrep::Result<Brep> {
    let level = Frame::new(Vec3::new(0.0, 0.0, from), Vec3::Z, Vec3::X)?;
    let sides = ["tip_sw", "s", "tip_se", "tip_ne", "n", "tip_nw"];
    let outline = Profile::polygon(&b.digit.outline(), &sides);
    ctx::sweep::extrude(ctx, &outline, &level, to - from, name)
}

/// Straight edges through `points`, one after another.
fn edges(points: &[(f64, f64, &str)]) -> Vec<NamedSegment> {
    let at = |p: &(f64, f64, &str)| Vec2::new(p.0, p.1);
    let pairs = points.windows(2);
    pairs
        .map(|p| NamedSegment::line(at(&p[0]), at(&p[1]), p[0].2))
        .collect()
}

/// Half a bearing across the shaft: a block with half the bore out of the side that meets the
/// other half, `far` from the axis on the other side, upwards or downwards.
fn half_bearing(b: &Bench, far: f64) -> Vec<NamedSegment> {
    let (r, h, zero) = (b.bore(), b.half_bearing(), Vec2::new(0.0, 0.0));
    let s = far.signum();
    // Counter-clockwise either way: the half below seen from +x, and the same turned about.
    let mut out = edges(&[(s * h, 0.0, "seat_a"), (s * r, 0.0, "")]);
    let start = if s > 0.0 { 0.0 } else { PI };
    out.push(NamedSegment::arc(zero, r, start, PI, "bore"));
    out.extend(edges(&[
        (-s * r, 0.0, "seat_b"),
        (-s * h, 0.0, "side_b"),
        (-s * h, far, "end"),
        (s * h, far, "side_a"),
        (s * h, 0.0, ""),
    ]));
    // Drawn so, the bore is gone round against the clock and the rest with it: turn it all about.
    for e in &mut out {
        e.segment.reverse();
    }
    out.reverse();
    out
}

/// What the shaft fills as it goes up by `lift`: a slot round at both ends.
fn slot(r: f64, lift: f64) -> Vec<NamedSegment> {
    let mut out = vec![NamedSegment::arc(Vec2::new(0.0, 0.0), r, PI, PI, "under")];
    out.extend(edges(&[(r, 0.0, "right"), (r, lift, "")]));
    out.push(NamedSegment::arc(Vec2::new(0.0, lift), r, 0.0, PI, "over"));
    out.extend(edges(&[(-r, lift, "left"), (-r, 0.0, "")]));
    out
}

/// Holds `b` against the volume and the box the figures give it, and proves it one sound solid.
fn agrees(ctx: &Ctx, b: Brep, volume: f64, room: &Aabb, stage: &str) -> Result<Arc<Brep>, Failure> {
    proved(ctx, &b, stage)?;
    let is = ctx::measure::volume(ctx, &b).map_err(at(stage))?;
    let boxed = ctx::measure::bbox(ctx, &b).map_err(at(stage))?;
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
    if reasons.is_empty() {
        Ok(Arc::new(b))
    } else {
        Err(Failure::Mismatch {
            stage: stage.into(),
            reasons,
        })
    }
}

/// A box even about the axis in x and y.
fn boxed(x: f64, y: f64, from: f64, to: f64) -> Aabb {
    Aabb {
        min: Vec3::new(-x, -y, from),
        max: Vec3::new(x, y, to),
    }
}

fn unit(ctx: &Ctx, b: &Bench, digit: &Digit) -> Result<Unit, Failure> {
    let (d, m) = (&b.digit, &b.mount);
    let (l, w, t) = (d.bar.length / 2.0, d.bar.width / 2.0, d.bar.thickness / 2.0);
    let (r, s, h, lift) = (b.journal(), b.stations()[1], b.half_bearing(), m.lift);

    let stage = "Dựng trục";
    let ends = Frame::new(Vec3::new(-s, 0.0, 0.0), Vec3::X, Vec3::Y).map_err(at(stage))?;
    let shaft = ctx::primitive::cylinder(ctx, &ends, r, 2.0 * s, "shaft").map_err(at(stage))?;
    let shaft = agrees(ctx, shaft, b.shaft_volume(), &boxed(s, r, -r, r), stage)?;

    let stage = "Ghép thanh với trục";
    let bar = digit.shape.whole.clone();
    let piece = ctx::boolean::union(ctx, &bar, &shaft).map_err(at(stage))?;
    let piece = agrees(ctx, piece, b.piece_volume(), &boxed(s, w, -t, t), stage)?;

    let long = [-m.bearing / 2.0, m.bearing / 2.0];
    let [below, above] = b.bearing_volumes();
    let half = |far: f64, volume: f64, name: &str, stage: &str| {
        let made = along(ctx, half_bearing(b, far), long, name).map_err(at(stage))?;
        let room = boxed(m.bearing / 2.0, h, far.min(0.0), far.max(0.0));
        agrees(ctx, made, volume, &room, stage)
    };
    let support = half(-d.tray.depth, below, "support", "Dựng gối dưới")?;
    let cap = half(h, above, "cap", "Dựng nắp gối")?;

    // What a solid fills going straight up is itself, stretched, where every upright line meets
    // it once: so with these three. The shaft and the bar go up as one, each in its own room.
    let up = 2.0 * h * m.bearing * lift;
    let cap_way = half(h + lift, above + up, "cap_way", "Dựng đường nhấc nắp")?;
    let stage = "Dựng đường nhấc thanh";
    let bar_way = slab(ctx, b, [-t, t + lift], "bar_way").map_err(at(stage))?;
    let volume = d.bar_volume() * (1.0 + lift / d.bar.thickness);
    let bar_way = agrees(ctx, bar_way, volume, &boxed(l, w, -t, t + lift), stage)?;
    let stage = "Dựng đường nhấc trục";
    let shaft_way = if lift > 0.0 {
        let made = along(ctx, slot(r, lift), [-s, s], "shaft_way").map_err(at(stage))?;
        let volume = b.shaft_volume() + 2.0 * r * lift * 2.0 * s;
        agrees(ctx, made, volume, &boxed(s, r, -r, r + lift), stage)?
    } else {
        shaft.clone()
    };
    Ok(Unit {
        piece,
        bar,
        shaft,
        support,
        cap,
        room: digit.shape.swept.clone(),
        section: digit.shape.section.clone(),
        cap_way,
        bar_way,
        shaft_way,
    })
}

/// Every solid of the trial `b`, whose figures were found to make one.
pub fn made(ctx: &Ctx, b: &Bench) -> Result<Made, Failure> {
    let whole = digit(ctx, &b.digit)?;
    let mut frame = whole.tray.as_ref().clone();
    frame.transform(&placing(&b.digit, b.bar().expect("a bar"), 0.0).inverse());
    Ok(Made {
        unit: unit(ctx, b, &whole)?,
        frame: Arc::new(frame),
    })
}
