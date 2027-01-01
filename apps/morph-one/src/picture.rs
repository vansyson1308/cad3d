//! Pictures of a digit with its bars at any angle, and its meshes for a viewer: all taken from the
//! solids the kernel has just made. A lit bar is one whose light side is to the reader; no light
//! is worked out.

use cad3d_model::picture::Rgb;
use cad3d_model::view::{self, Body, CLASH, Entry, Mark, Notes, Show, Style, View, figure};
use lightdock::picture::{Mesh, Shots};
use serde::{Deserialize, Serialize};
use springrep::{ctx::Ctx, math::Vec3, topo::Brep};

use crate::build::{Digit, Failure, TRAY, at, moved, placing};
use crate::review::{Examined, Met};
use crate::spec::{DigitSpec, SEGMENTS, pose};
use crate::trace::{Frame, Source, names};

const RED: Rgb = [200, 30, 30];
/// The side of a bar shown when it is on, and the other one.
pub const LIGHT: Rgb = [255, 184, 28];
pub const DARK: Rgb = [58, 66, 78];
pub const FRAME: Rgb = [126, 138, 150];
/// The room a whole turn is held in.
pub const SWEPT: Rgb = [64, 132, 214];

/// How many of the parts that run into each other a picture names.
const TOLD: usize = 4;

/// What to draw, and from where.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Look {
    pub views: Vec<View>,
    /// Draw the room each bar's whole turn is held in, see-through.
    pub swept: bool,
}

/// How the bars stand, and what that comes from.
#[derive(Clone, Debug)]
pub struct Standing<'a> {
    pub angles: [f64; 7],
    /// What they run into standing so.
    pub met: &'a [Met],
    pub playing: Option<&'a Playing>,
}

/// The sample of a trace that is shown.
#[derive(Clone, Debug)]
pub struct Playing {
    pub trace: String,
    pub source: Source,
    pub frame: Frame,
    /// How far the bars that change have turned, of 180 degrees.
    pub turn: f64,
}

impl Playing {
    pub fn angles(&self) -> [f64; 7] {
        let f = &self.frame;
        pose(f.before.unwrap_or(f.mask), f.mask, self.turn)
    }
}

/// What is written on a picture: the title, sizes, what is wrong, and which sample it is.
fn notes(title: &str, d: &DigitSpec, e: &Examined, s: &Standing) -> Notes {
    let line = |color, text: String| Entry { color, text };
    let mut n = Notes::default();
    n.legend.push(line(None, title.into()));
    let b = &d.bar;
    n.legend.push(line(
        None,
        format!(
            "7 BARS {} × {} × {} MM, TIP TO CORNER {}",
            figure(b.length),
            figure(b.width),
            figure(b.thickness),
            figure(b.gap)
        ),
    ));
    let plain = "ILLUSTRATIVE SIZES, NO DRIVE MODELLED";
    n.legend.push(line(None, plain.into()));
    // The most room first, and never fewer than there are without saying so.
    let mut met: Vec<&Met> = s.met.iter().collect();
    met.sort_by(|p, q| q.shared_mm3.total_cmp(&p.shared_mm3));
    for m in met.iter().take(TOLD) {
        let text = format!(
            "{} / {} SHARE {} MM3 AT THIS ANGLE",
            m.a.to_uppercase(),
            m.b.to_uppercase(),
            figure(m.shared_mm3)
        );
        n.legend.push(line(Some(RED), text));
    }
    if met.len() > TOLD {
        let more = met.len() - TOLD;
        let text = format!("AND {more} MORE SHARE ROOM, NONE OF THEM MORE");
        n.legend.push(line(Some(RED), text));
    }
    if let Some((_, m)) = &e.made {
        let hits = m.runs().filter(|r| r.hits > 0).count();
        n.legend.push(if hits > 0 {
            let of = m.runs().count();
            line(
                Some(RED),
                format!("BARS MEET ON THE WAY IN {hits} OF {of} TURNS TRIED"),
            )
        } else {
            line(
                None,
                format!(
                    "NO CONTACT FOUND AT ANGLES {} DEG APART, NEAREST {} MM",
                    figure(m.step_degrees),
                    figure(m.least_gap())
                ),
            )
        });
        let plain = "ONLY SOME ANGLES TRIED: NO PROOF OF THE WHOLE TURN";
        n.legend.push(line(None, plain.into()));
    }
    if let Some(p) = s.playing {
        let f = &p.frame;
        let on = names(f.mask);
        let shown = if on.is_empty() {
            "NONE".into()
        } else {
            on.to_uppercase()
        };
        n.legend.push(line(
            Some(LIGHT),
            format!(
                "SAMPLE {} OF {}: MASK {}, SEGMENTS {shown}, SENT DIGIT {}",
                f.sample, f.of, f.mask, f.digit
            ),
        ));
        if !f.as_usual {
            n.legend.push(line(
                Some(RED),
                format!(
                    "NOT THE USUAL SHAPE OF {}. SHOWN AS THE TRACE HAS IT",
                    f.digit
                ),
            ));
        }
        if p.turn < 180.0 && !f.changed.is_empty() {
            n.legend.push(line(
                None,
                format!(
                    "STOPPED AT {} OF 180 DEG: {} TURNING",
                    figure(p.turn),
                    f.changed.to_uppercase()
                ),
            ));
        }
        n.legend.push(match p.source {
            Source::Fixture => line(
                Some(RED),
                "TEST DATA (FIXTURE), NOT MADE BY FIRMWARE".into(),
            ),
            Source::LabwiredWasm => line(None, "REPLAY OF A FIRMWARE SIMULATION".into()),
        });
        n.legend.push(line(None, format!("TRACE {}", p.trace)));
        n.tags.push(("trace", p.trace.clone()));
        n.tags.push(("sample", f.sample.to_string()));
        n.tags.push(("mask", f.mask.to_string()));
    }
    // The names beside the tray, out of the way of the bars.
    let [w, h] = d.outside().map(|s| s / 2.0);
    for (k, id) in SEGMENTS.into_iter().enumerate() {
        let m = d.middle(k);
        let (at, toward) = match k {
            0 => (Vec3::new(0.0, h, d.rim()), Vec3::Y),
            3 => (Vec3::new(0.0, -h, d.rim()), -Vec3::Y),
            6 => (Vec3::new(w, 0.0, d.rim()), Vec3::X),
            _ if m.x > 0.0 => (Vec3::new(w, m.y, d.rim()), Vec3::X),
            _ => (Vec3::new(-w, m.y, d.rim()), -Vec3::X),
        };
        n.marks.push(Mark {
            at,
            toward,
            text: id.to_uppercase(),
            color: [40, 50, 60],
        });
    }
    n.tags.push(("Title", title.into()));
    n.tags.push(("contentHash", e.content_hash.clone()));
    n
}

/// A picture for each view asked for, and the lines of their legend. Room the bars wrongly share
/// is red over all else.
pub fn pictures(
    ctx: &Ctx,
    d: &DigitSpec,
    e: &Examined,
    look: &Look,
    s: &Standing,
    title: &str,
    style: Style,
) -> Result<(Shots, Vec<String>), Failure> {
    let kernel = at("Vẽ hình");
    let Some((made, _)) = &e.made else {
        return Err(Failure::Kernel {
            stage: "Vẽ hình".into(),
            reason: "không có khối để vẽ".into(),
        });
    };
    let notes = notes(title, d, e, s);
    // Only the first of its kind is named under the picture.
    let named = |k: usize, name: &'static str| if k == 0 { name } else { "" };
    let mut solids: Vec<(&str, Brep, Show, Rgb)> = Vec::new();
    for k in 0..SEGMENTS.len() {
        let there = placing(d, k, s.angles[k]);
        let light = moved(&made.shape.light, &there);
        solids.push((named(k, "LIGHT SIDE"), light, Show::Solid, LIGHT));
        let dark = moved(&made.shape.dark, &there);
        solids.push((named(k, "DARK SIDE"), dark, Show::Solid, DARK));
        if look.swept {
            let room = moved(&made.shape.swept, &placing(d, k, 0.0));
            solids.push((named(k, "SWEPT"), room, Show::Ghost, SWEPT));
        }
    }
    solids.push((TRAY, made.tray.as_ref().clone(), Show::Solid, FRAME));
    for (k, m) in s.met.iter().enumerate() {
        solids.push((named(k, "SHARED"), m.room.clone(), Show::Marked, CLASH));
    }
    let bodies: Vec<Body> = solids
        .iter()
        .map(|(name, solid, show, color)| Body {
            name,
            solid,
            color: *color,
            show: *show,
        })
        .collect();
    let mut out = Vec::new();
    for v in &look.views {
        let shot = view::annotated(ctx, &bodies, *v, None, style, &notes);
        out.push((*v, shot.map_err(&kernel)?));
    }
    Ok((out, notes.legend.into_iter().map(|l| l.text).collect()))
}

/// The meshes a viewer turns by itself: the two halves of a bar and the room of its whole turn
/// about the bar's own middle, and the tray where it stands.
pub struct Meshes {
    pub light: Mesh,
    pub dark: Mesh,
    pub swept: Mesh,
    pub tray: Mesh,
}

pub fn mesh(ctx: &Ctx, b: &Brep) -> Result<Mesh, Failure> {
    lightdock::picture::mesh(ctx, b).map_err(at("Chia lưới để hiển thị"))
}

pub fn meshes(ctx: &Ctx, made: &Digit) -> Result<Meshes, Failure> {
    Ok(Meshes {
        light: mesh(ctx, &made.shape.light)?,
        dark: mesh(ctx, &made.shape.dark)?,
        swept: mesh(ctx, &made.shape.swept)?,
        tray: mesh(ctx, &made.tray)?,
    })
}
