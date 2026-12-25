//! Pictures of the trial, drawn from the solids that were tried: a cut along the shaft, a cut
//! across a bearing, and the whole with the room of a turn seen through.

use cad3d_model::picture::Rgb;
use cad3d_model::view::{self, Axis, Body, Cut, Entry, Notes, Show, Span, Style, View, figure};
use morph_one::picture::{FRAME, LIGHT, SWEPT};
use springrep::{
    ctx::{self, Ctx},
    math::{Frame, Vec3},
    topo::Brep,
};

use crate::build::{ENDS, Failure, Made, at, bearing_at, beside};
use crate::review::{Reviewed, neighbours};
use crate::spec::Bench;

const RED: Rgb = [200, 30, 30];
const SHAFT: Rgb = [64, 132, 214];
const SUPPORT: Rgb = [128, 184, 128];
const CAP: Rgb = [94, 178, 180];
const BESIDE: Rgb = [156, 150, 210];

/// What to show: the file's name, the side seen, where it is cut, and how far round the bar.
struct Shown {
    name: &'static str,
    title: &'static str,
    view: View,
    cut: Option<Cut>,
    /// The window looked through, from its least to its greatest corner.
    window: [Vec3; 2],
    room: bool,
}

/// `solid` within the window, or nothing where none of it is.
fn within(ctx: &Ctx, solid: &Brep, [lo, hi]: [Vec3; 2]) -> springrep::Result<Option<Brep>> {
    let level = Frame::new(lo, Vec3::Z, Vec3::X)?;
    let window = ctx::primitive::block(ctx, &level, hi - lo, "window")?;
    let part = ctx::boolean::intersection(ctx, solid, &window)?;
    Ok(part.solid_ids().next().is_some().then_some(part))
}

/// The file's name and the PNG itself.
pub type Pictures = Vec<(&'static str, Vec<u8>)>;

pub fn pictures(ctx: &Ctx, b: &Bench, r: &Reviewed) -> Result<Pictures, Failure> {
    let kernel = at("Vẽ hình");
    let m: &Made = &r.made;
    let [from, to] = b.stations();
    let (d, reach, h) = (&b.digit, b.digit.reach(), b.half_bearing());
    let (low, wide) = (d.bottom() - 1.0, reach + d.tray.side + d.tray.wall + 1.0);
    let end = to + d.bar.gap + 1.0;
    let own = b.bar().expect("the figures were looked at first");
    let middle = (from + to) / 2.0;
    let all = [
        Shown {
            name: "cat-doc-truc.png",
            title: "CUT ALONG THE SHAFT, RIGHT-HAND END",
            view: View::Front,
            cut: Some(Cut {
                axis: Axis::Y,
                at: 0.0,
            }),
            window: [
                Vec3::new(from - 12.0, -wide, low),
                Vec3::new(end, wide, reach + 1.0),
            ],
            room: false,
        },
        Shown {
            name: "cat-ngang-goi.png",
            title: "CUT ACROSS THE RIGHT-HAND BEARING",
            view: View::Right,
            cut: Some(Cut {
                axis: Axis::X,
                at: middle,
            }),
            window: [
                Vec3::new(middle - 4.0, -h - 2.0, low),
                Vec3::new(to + 1.0, h + 2.0, h + 1.0),
            ],
            room: false,
        },
        Shown {
            name: "toan-canh.png",
            title: "THE BAR, ITS BEARINGS AND THE ROOM OF A WHOLE TURN",
            view: View::Iso,
            cut: None,
            window: [
                Vec3::new(-end, -wide, low),
                Vec3::new(end, wide, reach + 1.0),
            ],
            room: true,
        },
    ];
    // The two are one piece; drawn apart, neither fills what the other does.
    let (bar, shaft) = (&m.unit.bar, &m.unit.shaft);
    let bored = ctx::boolean::difference(ctx, bar, shaft).map_err(&kernel)?;
    let mut out = Vec::new();
    for s in all {
        let mut solids: Vec<(&str, Brep, Show, Rgb)> = vec![
            ("BAR", bored.clone(), Show::Solid, LIGHT),
            ("SHAFT", shaft.as_ref().clone(), Show::Solid, SHAFT),
        ];
        for (k, (_, side)) in ENDS.into_iter().enumerate() {
            let there = bearing_at(b, side);
            let once = |name: &'static str| if k == 0 { name } else { "" };
            for (name, solid, color) in [
                ("LOWER BEARING HALF", &m.unit.support, SUPPORT),
                ("CAP", &m.unit.cap, CAP),
            ] {
                let mut placed = solid.as_ref().clone();
                placed.transform(&there);
                solids.push((once(name), placed, Show::Solid, color));
            }
        }
        if s.room {
            solids.push((
                "ROOM OF A TURN",
                m.unit.room.as_ref().clone(),
                Show::Ghost,
                SWEPT,
            ));
        }
        for (k, n) in neighbours(own).into_iter().enumerate() {
            let mut piece = m.unit.piece.as_ref().clone();
            piece.transform(&beside(b, n, 0.0));
            let name = if k == 0 { "NEIGHBOURS" } else { "" };
            solids.push((name, piece, Show::Solid, BESIDE));
        }
        solids.push(("TRAY", m.frame.as_ref().clone(), Show::Solid, FRAME));

        let mut seen = Vec::new();
        for (name, solid, show, color) in solids {
            let Some(mut part) = within(ctx, &solid, s.window).map_err(&kernel)? else {
                continue;
            };
            if let Some(cut) = s.cut {
                part = view::cut_away(ctx, &part, cut, s.view).map_err(&kernel)?;
            }
            if part.solid_ids().next().is_some() {
                seen.push((name, part, show, color));
            }
        }
        // The name goes with the first of its kind that is seen.
        for (name, first) in [
            ("LOWER BEARING HALF", SUPPORT),
            ("CAP", CAP),
            ("NEIGHBOURS", BESIDE),
        ] {
            if let Some(s) = seen.iter_mut().find(|s| s.3 == first) {
                s.0 = name;
            }
        }
        let bodies: Vec<Body> = seen
            .iter()
            .map(|(name, solid, show, color)| Body {
                name,
                solid,
                color: *color,
                show: *show,
            })
            .collect();
        let style = Style {
            width: 1400,
            height: 900,
            hidden: false,
        };
        let shot = view::annotated(ctx, &bodies, s.view, s.cut, style, &notes(b, r, &s));
        out.push((s.name, shot.map_err(&kernel)?.png));
    }
    Ok(out)
}

fn notes(b: &Bench, r: &Reviewed, s: &Shown) -> Notes {
    let line = |color, text: String| Entry { color, text };
    let m = &b.mount;
    let id = b.segment.to_uppercase();
    let mut n = Notes::default();
    n.legend.push(line(None, format!("BAR {id}: {}", s.title)));
    n.legend.push(line(
        None,
        format!(
            "SHAFT {}, CLEARANCE {} ON THE RADIUS, BEARING {} LONG, WALL {}, END GAP {} MM",
            figure(m.shaft),
            figure(m.clearance),
            figure(m.bearing),
            figure(m.wall),
            figure(m.end)
        ),
    ));
    let plain = "ILLUSTRATIVE SIZES, NOTHING MEASURED. NOMINAL SOLIDS, NOTHING HAS TURNED";
    n.legend.push(line(None, plain.into()));
    let wrong = r.wrong().count();
    n.legend.push(if wrong == 0 {
        line(
            None,
            format!("{} PAIRS TRIED, NONE MEETS WHERE IT MAY NOT", r.pairs.len()),
        )
    } else {
        line(
            Some(RED),
            format!("{wrong} OF {} PAIRS FAIL", r.pairs.len()),
        )
    });
    let [from, _] = b.stations();
    if s.cut.is_some_and(|c| c.axis == Axis::Y) && m.end > 0.0 {
        let z = b.digit.bar.thickness / 2.0 + 0.6;
        n.spans.push(Span {
            ends: [Vec3::new(from - m.end, 0.0, z), Vec3::new(from, 0.0, z)],
            text: figure(m.end),
            color: RED,
        });
    }
    n.tags
        .push(("Title", format!("one-bar trial, bar {}", b.segment)));
    n.tags
        .push(("Trial", "illustrative sizes, nothing measured".into()));
    n
}
