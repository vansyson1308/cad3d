//! From the figures to solids, all by the kernel: each part is made where its own origin is, held
//! against what the figures say it must be, and set in its place. Nothing here draws a shape of
//! its own; what the kernel refuses is reported as refused.

use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use serde::Serialize;
use springrep::{
    ctx::{self, Ctx},
    geom::Surface,
    math::{Aabb, Frame, Transform, Vec2, Vec3},
    profile::{NamedSegment, Profile},
    topo::Brep,
};

use crate::spec::{DockSpec, Round, Rounded};

/// How far a measured length may lie from the one asked for, mm. Ten times the kernel's own
/// tolerance for one point; far below anything a printer or a shop can hold.
pub const LENGTH_TOLERANCE: f64 = 1e-6;
/// How far a measured volume may lie from the closed form, as a part of it.
pub const VOLUME_TOLERANCE: f64 = 1e-9;

/// The parts by name, in the order they are drawn and listed. A name stands for its part
/// everywhere: in findings, pictures, files and on the page.
pub const BASE: &str = "base";
pub const LID: &str = "lid";
pub const BOARD: &str = "board";
pub const PLUG: &str = "plug";
pub const LED: &str = "status_led";
pub const SENSOR: &str = "light_sensor";
pub const ELEMENTS: [&str; 6] = [BASE, LID, BOARD, PLUG, LED, SENSOR];

/// Names of faces, by what makes them.
pub const CAVITY: &str = "cavity";
pub const LIP: &str = "lid_lip";
pub const OPENING: &str = "plug_opening";
pub const WINDOW: &str = "led_window";
pub const HOLE: &str = "sensor_hole";

#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// The work was stopped from outside.
    Canceled,
    /// The kernel refused the shape or an operation on it.
    Kernel { stage: String, reason: String },
    /// The kernel answered, and what it made is not what was asked for.
    Mismatch { stage: String, reasons: Vec<String> },
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Canceled => write!(f, "đã dừng theo yêu cầu"),
            Failure::Kernel { stage, reason } => write!(f, "{stage}: {reason}"),
            Failure::Mismatch { stage, reasons } => write!(f, "{stage}: {}", reasons.join("; ")),
        }
    }
}

impl std::error::Error for Failure {}

/// Maps a kernel error at `stage`, keeping a cancellation apart from a refusal.
pub fn at(stage: &str) -> impl Fn(springrep::Error) -> Failure + '_ {
    move |e| match e {
        springrep::Error::Canceled => Failure::Canceled,
        e => Failure::Kernel {
            stage: stage.into(),
            reason: e.to_string(),
        },
    }
}

/// What an element is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// Made from the files.
    Made,
    /// The room a bought part takes, drawn as a plain block or cylinder.
    Envelope,
}

/// One part of the dock: its solid about its own origin, and where it goes.
#[derive(Clone, Debug)]
pub struct Element {
    pub id: &'static str,
    pub role: Role,
    /// About its own origin, its axes those of the dock.
    pub part: Arc<Brep>,
    /// From its own origin to the dock's. Never a turn.
    pub at: Vec3,
    /// Where it goes.
    pub placed: Arc<Brep>,
    pub measures: Measures,
}

/// What was measured on one part, where it stands in the dock.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measures {
    pub volume_mm3: f64,
    /// From the figures alone, where they give one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_volume_mm3: Option<f64>,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub faces: usize,
    /// Independent ways through it.
    pub through_holes: u64,
}

/// Every part of one dock, each held against its figures.
#[derive(Clone, Debug)]
pub struct Dock {
    pub elements: Vec<Element>,
}

impl Dock {
    pub fn get(&self, id: &str) -> &Element {
        let found = self.elements.iter().find(|e| e.id == id);
        found.expect("every dock has every element")
    }
}

/// An outline as a profile, its sides named after where they face.
fn outline(r: Rounded) -> Profile {
    let (hw, hd, c) = (r.width / 2.0, r.depth / 2.0, r.corner);
    let p = Vec2::new;
    if c <= 0.0 {
        let corners = [p(-hw, -hd), p(hw, -hd), p(hw, hd), p(-hw, hd)];
        return Profile::polygon(&corners, &["S", "E", "N", "W"]);
    }
    let line = NamedSegment::line;
    let turn =
        |x: f64, y: f64, from: f64, name| NamedSegment::arc(p(x, y), c, from, FRAC_PI_2, name);
    Profile::outline(vec![
        line(p(c - hw, -hd), p(hw - c, -hd), "S"),
        turn(hw - c, c - hd, -FRAC_PI_2, "SE"),
        line(p(hw, c - hd), p(hw, hd - c), "E"),
        turn(hw - c, hd - c, 0.0, "NE"),
        line(p(hw - c, hd), p(c - hw, hd), "N"),
        turn(c - hw, hd - c, FRAC_PI_2, "NW"),
        line(p(-hw, hd - c), p(-hw, c - hd), "W"),
        turn(c - hw, c - hd, PI, "SW"),
    ])
}

/// The frame at height `z`, looking up.
fn level(z: f64) -> springrep::Result<Frame> {
    Frame::new(Vec3::new(0.0, 0.0, z), Vec3::Z, Vec3::X)
}

/// `r` drawn up from `from` to `to`.
fn drawn(ctx: &Ctx, r: Rounded, from: f64, to: f64, name: &str) -> springrep::Result<Brep> {
    ctx::sweep::extrude(ctx, &outline(r), &level(from)?, to - from, name)
}

fn pin(ctx: &Ctx, at: Vec3, r: f64, h: f64, name: &str) -> springrep::Result<Brep> {
    ctx::primitive::cylinder(ctx, &Frame::new(at, Vec3::Z, Vec3::X)?, r, h, name)
}

/// A block from `lo` to `hi`.
fn block(ctx: &Ctx, lo: Vec3, hi: Vec3, name: &str) -> springrep::Result<Brep> {
    let r = Rounded {
        width: hi.x - lo.x,
        depth: hi.y - lo.y,
        corner: 0.0,
    };
    let mut b = drawn(ctx, r, lo.z, hi.z, name)?;
    b.transform(&Transform::translation(Vec3::new(
        (lo.x + hi.x) / 2.0,
        (lo.y + hi.y) / 2.0,
        0.0,
    )));
    Ok(b)
}

/// The base: a tray, its four posts, and the opening through its right wall.
fn base(ctx: &Ctx, d: &DockSpec) -> springrep::Result<Brep> {
    let s = &d.shell;
    let whole = drawn(ctx, d.outside(), 0.0, s.height, "shell")?;
    // Past the rim, so that the cut leaves nothing standing there.
    let room = drawn(ctx, d.cavity(), s.floor, s.height + 1.0, CAVITY)?;
    let o = &d.opening;
    let right = s.width / 2.0;
    let way = block(
        ctx,
        Vec3::new(
            right - s.wall - s.wall / 2.0,
            o.y - o.width / 2.0,
            o.z - o.height / 2.0,
        ),
        Vec3::new(right + 1.0, o.y + o.width / 2.0, o.z + o.height / 2.0),
        OPENING,
    )?;
    let tray = ctx::boolean::difference_all(ctx, &whole, &[&room, &way])?;
    // From within the floor, so that a post and the floor are one piece.
    let root = s.floor / 2.0;
    let within = drawn(ctx, d.cavity(), root, s.height, "post_room")?;
    let mut posts = Vec::new();
    for (name, x, y) in d.posts() {
        let foot = Vec3::new(x, y, root);
        let tall = s.floor - root + d.mount.standoff;
        let r = d.mount.post / 2.0;
        let post = pin(ctx, foot, r, tall, &format!("post.{name}"))?;
        // A wall ends a post: it neither comes out through it nor fills the opening in it.
        if d.cavity().round_room(x, y, r) >= 0.0 {
            posts.push(post);
            continue;
        }
        let kept = ctx::boolean::intersection(ctx, &post, &within)?;
        if kept.solid_ids().next().is_some() {
            posts.push(kept);
        }
    }
    let all: Vec<&Brep> = std::iter::once(&tray).chain(&posts).collect();
    ctx::boolean::union_all(ctx, &all)
}

/// The lid, its underside at z = 0 and its lip below it.
fn lid(ctx: &Ctx, d: &DockSpec) -> springrep::Result<Brep> {
    let l = &d.lid;
    let plate = drawn(ctx, d.outside(), 0.0, l.thickness, "lid")?;
    let root = l.thickness / 2.0;
    let ring = drawn(ctx, d.lip(), -l.lip_depth, root, LIP)?;
    let hollow = drawn(
        ctx,
        d.within_lip(),
        -l.lip_depth - 1.0,
        root + 1.0,
        "lip_room",
    )?;
    let ring = ctx::boolean::difference_all(ctx, &ring, &[&hollow])?;
    let whole = ctx::boolean::union_all(ctx, &[&plate, &ring])?;
    let through = |r: &Round, wide: f64, name| {
        let c = d.foot(r);
        pin(
            ctx,
            Vec3::new(c.x, c.y, -1.0),
            wide / 2.0,
            l.thickness + 2.0,
            name,
        )
    };
    let window = through(&d.led, l.led_window, WINDOW)?;
    let hole = through(&d.sensor, l.sensor_hole, HOLE)?;
    ctx::boolean::difference_all(ctx, &whole, &[&window, &hole])
}

/// Whether `b` is one sound solid: the kernel's own checks, and material on its inside.
pub fn proved(ctx: &Ctx, b: &Brep, stage: &str) -> Result<(), Failure> {
    let issues = ctx::check::check(ctx, b).map_err(at(stage))?;
    let crossed = ctx::check::self_crossings(ctx, b).map_err(at(stage))?;
    let mut reasons: Vec<String> = issues.into_iter().map(|i| i.message).collect();
    reasons.extend(crossed.iter().map(|c| {
        let p = c.at;
        format!("tự cắt nhau quanh ({:.3}; {:.3}; {:.3})", p.x, p.y, p.z)
    }));
    let solids = b.solid_ids().count();
    if solids != 1 {
        reasons.push(format!("có {solids} khối, cần đúng 1"));
    }
    for s in b.solid_ids() {
        if ctx::measure::solid_volume(ctx, b, s).map_err(at(stage))? <= 0.0 {
            reasons.push("có khối lộn trong ra ngoài".into());
        }
    }
    if reasons.is_empty() {
        return Ok(());
    }
    reasons.truncate(8);
    Err(Failure::Mismatch {
        stage: stage.into(),
        reasons,
    })
}

/// A round hole square to the lid, as found on a solid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Bore {
    pub x: f64,
    pub y: f64,
    pub d: f64,
}

/// The upright round holes of `b`, each once however many faces its wall is in.
pub fn bores(b: &Brep) -> Vec<Bore> {
    let mut out: Vec<Bore> = Vec::new();
    for f in b.face_ids() {
        let face = b.face(f);
        // A round corner or a post is a cylinder too, seen from outside.
        let (Surface::Cylinder(c), true) = (&face.surface, face.reversed) else {
            continue;
        };
        if c.frame.z.x.hypot(c.frame.z.y) > 1e-9 {
            continue;
        }
        let o = c.frame.origin;
        let one = Bore {
            x: o.x,
            y: o.y,
            d: 2.0 * c.radius,
        };
        if !out.iter().any(|p| near(p, &one)) {
            out.push(one);
        }
    }
    out
}

fn near(a: &Bore, b: &Bore) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= LENGTH_TOLERANCE && (a.d - b.d).abs() <= LENGTH_TOLERANCE
}

/// What a part must come to by the figures alone.
struct Want {
    volume: Option<f64>,
    room: Aabb,
    through: u64,
    bores: Vec<Bore>,
}

fn boxed(lo: Vec3, hi: Vec3) -> Aabb {
    Aabb { min: lo, max: hi }
}

fn want(d: &DockSpec, id: &str) -> Want {
    let (hw, hd) = (d.shell.width / 2.0, d.shell.depth / 2.0);
    let (b, p) = (&d.board, &d.plug);
    let round = |r: &Round| {
        let half = r.diameter / 2.0;
        Want {
            volume: Some(PI * half * half * r.height),
            room: boxed(
                Vec3::new(-half, -half, 0.0),
                Vec3::new(half, half, r.height),
            ),
            through: 0,
            bores: Vec::new(),
        }
    };
    match id {
        BASE => Want {
            volume: d.base_volume(),
            room: boxed(Vec3::new(-hw, -hd, 0.0), Vec3::new(hw, hd, d.shell.height)),
            through: 1,
            bores: Vec::new(),
        },
        LID => {
            let bore = |r: &Round, wide| {
                let c = d.foot(r);
                Bore {
                    x: c.x,
                    y: c.y,
                    d: wide,
                }
            };
            Want {
                volume: Some(d.lid_volume()),
                room: boxed(
                    Vec3::new(-hw, -hd, -d.lid.lip_depth),
                    Vec3::new(hw, hd, d.lid.thickness),
                ),
                through: 2,
                bores: vec![
                    bore(&d.led, d.lid.led_window),
                    bore(&d.sensor, d.lid.sensor_hole),
                ],
            }
        }
        BOARD => Want {
            volume: Some(b.length * b.width * b.height),
            room: boxed(
                Vec3::new(-b.length / 2.0, -b.width / 2.0, 0.0),
                Vec3::new(b.length / 2.0, b.width / 2.0, b.height),
            ),
            through: 0,
            bores: Vec::new(),
        },
        PLUG => Want {
            volume: Some(p.reach * p.width * p.height),
            room: boxed(
                Vec3::new(0.0, -p.width / 2.0, -p.height / 2.0),
                Vec3::new(p.reach, p.width / 2.0, p.height / 2.0),
            ),
            through: 0,
            bores: Vec::new(),
        },
        LED => round(&d.led),
        _ => round(&d.sensor),
    }
}

/// Where the own origin of `id` goes.
pub fn place(d: &DockSpec, id: &str) -> Vec3 {
    let m = &d.mount;
    match id {
        BASE => Vec3::ZERO,
        LID => Vec3::new(0.0, 0.0, d.shell.height),
        BOARD => Vec3::new(m.x, m.y, d.board_z()),
        PLUG => Vec3::new(d.board_end(), m.y + d.plug.y, d.board_z() + d.plug.z),
        LED => d.foot(&d.led),
        _ => d.foot(&d.sensor),
    }
}

fn off(a: &Aabb, b: &Aabb) -> f64 {
    (a.min - b.min).max_abs().max((a.max - b.max).max_abs())
}

/// Holds `b`, about its own origin, against the figures of part `id`: one sound solid, its volume,
/// its box, the ways through it and where its round holes are. How far the worst length is off.
pub fn agrees(ctx: &Ctx, b: &Brep, d: &DockSpec, id: &str, stage: &str) -> Result<f64, Failure> {
    proved(ctx, b, stage)?;
    let want = want(d, id);
    let kernel = at(stage);
    let mut reasons = Vec::new();
    let room = ctx::measure::bbox(ctx, b).map_err(&kernel)?;
    let mut worst = off(&room, &want.room);
    if worst > LENGTH_TOLERANCE {
        reasons.push(format!("khung bao lệch {worst:.6} mm"));
    }
    if let Some(v) = want.volume {
        let m = ctx::measure::volume(ctx, b).map_err(&kernel)?;
        if (m / v - 1.0).abs() > VOLUME_TOLERANCE {
            reasons.push(format!("thể tích đo {m:.6} mm³, tính {v:.6} mm³"));
        }
    }
    // Posts that run into a wall, or stand in the way of the opening, may change the ways through.
    if want.volume.is_some() {
        let through = ctx::measure::betti(ctx, b).map_err(&kernel)?[1];
        if through != want.through {
            reasons.push(format!("có {through} lỗ thông, cần {}", want.through));
        }
    }
    let found = bores(b);
    for w in &want.bores {
        let nearest = found
            .iter()
            .filter(|f| (f.d - w.d).abs() <= LENGTH_TOLERANCE)
            .map(|f| (f.x - w.x).hypot(f.y - w.y))
            .min_by(f64::total_cmp);
        match nearest {
            Some(o) if o <= LENGTH_TOLERANCE => worst = worst.max(o),
            _ => reasons.push(format!(
                "không thấy lỗ Ø{:.4} tại ({:.4}; {:.4})",
                w.d, w.x, w.y
            )),
        }
    }
    if reasons.is_empty() {
        return Ok(worst);
    }
    Err(Failure::Mismatch {
        stage: stage.into(),
        reasons,
    })
}

/// Makes every part of `d` and sets it in its place. The figures must make a shape: see
/// [`crate::review::figures`].
pub fn dock(ctx: &Ctx, d: &DockSpec) -> Result<Dock, Failure> {
    let mut elements = Vec::new();
    for id in ELEMENTS {
        let stage = format!("Dựng {id}");
        let w = want(d, id);
        let made = match id {
            BASE => base(ctx, d),
            LID => lid(ctx, d),
            LED | SENSOR => pin(ctx, Vec3::ZERO, w.room.max.x, w.room.max.z, id),
            _ => block(ctx, w.room.min, w.room.max, id),
        };
        let part = made.map_err(at(&stage))?;
        agrees(ctx, &part, d, id, &stage)?;
        let to = place(d, id);
        let mut placed = part.clone();
        placed.transform(&Transform::translation(to));
        let measured = (|| -> springrep::Result<Measures> {
            let room = ctx::measure::bbox(ctx, &placed)?;
            Ok(Measures {
                volume_mm3: ctx::measure::volume(ctx, &part)?,
                expected_volume_mm3: w.volume,
                bbox_min: room.min.to_array(),
                bbox_max: room.max.to_array(),
                faces: part.face_count(),
                through_holes: ctx::measure::betti(ctx, &part)?[1],
            })
        })();
        elements.push(Element {
            id,
            role: if matches!(id, BASE | LID) {
                Role::Made
            } else {
                Role::Envelope
            },
            part: Arc::new(part),
            at: to,
            placed: Arc::new(placed),
            measures: measured.map_err(at(&stage))?,
        });
    }
    Ok(Dock { elements })
}
