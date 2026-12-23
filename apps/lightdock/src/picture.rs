//! Pictures of a dock, and its meshes for a viewer: all taken from the solids the kernel has just
//! made. What the LED does is painted on it; no light is worked out.

use cad3d_model::picture::Rgb;
use cad3d_model::view::{
    self, Body, CLASH, Cut, Entry, Mark, Notes, Shot, Show, Style, View, figure,
};
use serde::{Deserialize, Serialize};
use springrep::{
    ctx::{self, Ctx},
    math::Vec3,
    topo::Brep,
};

use crate::build::{BASE, BOARD, ELEMENTS, Failure, LED, LID, PLUG, SENSOR, at};
use crate::review::{Contact, Examined};
use crate::spec::DockSpec;
use crate::trace::{Frame, Source};

const RED: Rgb = [200, 30, 30];
const LIT: Rgb = [255, 176, 0];

/// What part `id` is painted, the LED as it is when `on` or not.
pub fn paint(id: &str, on: bool) -> Rgb {
    match id {
        BASE => [96, 108, 124],
        LID => [196, 204, 212],
        BOARD => [30, 122, 84],
        PLUG => [58, 74, 150],
        LED if on => LIT,
        LED => [104, 96, 88],
        SENSOR => [150, 92, 46],
        _ => [128, 128, 128],
    }
}

/// What to draw, and from where.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Look {
    pub views: Vec<View>,
    /// Cut on this plane, and take away what lies between it and the viewer.
    pub cut: Option<Cut>,
    /// Draw these parts see-through.
    pub ghost: Vec<String>,
}

/// The sample of a trace that is shown.
#[derive(Clone, Debug)]
pub struct Playing {
    pub trace: String,
    pub source: Source,
    pub frame: Frame,
}

/// What is written on a picture: the title, sizes, what is wrong, and what the LED does.
fn notes(title: &str, d: &DockSpec, e: &Examined, playing: Option<&Playing>) -> Notes {
    let line = |color, text: String| Entry { color, text };
    let mut n = Notes::default();
    n.legend.push(line(None, title.into()));
    let s = &d.shell;
    n.legend.push(line(
        None,
        format!(
            "SHELL {} × {} × {} MM WITH ITS LID, WALL {}, FLOOR {}",
            figure(s.width),
            figure(s.depth),
            figure(d.top_z()),
            figure(s.wall),
            figure(s.floor)
        ),
    ));
    if !d.all_measured() {
        n.legend.push(line(
            None,
            "BOARD, PLUG, LED, SENSOR: ILLUSTRATIVE SIZES, NOT ALL MEASURED ON REAL PARTS".into(),
        ));
    }
    let faults: Vec<_> = e.blocking().collect();
    if faults.is_empty() {
        n.legend.push(line(
            None,
            format!(
                "NO SHARED ROOM FOUND, PARTS {} MM APART OR MORE WHERE ASKED. NOT A PROOF OF FIT",
                figure(d.rules.min_clearance)
            ),
        ));
    }
    for f in faults.iter().take(4) {
        let names = f.elements.join(" / ").to_uppercase();
        let (v, least) = (f.value.unwrap_or_default(), f.limit.unwrap_or_default());
        let text = match f.code {
            "interference" => format!("{names} SHARE {} MM3", figure(v)),
            "wayBlocked" => format!("{names}: WAY OUT BLOCKED AFTER {} MM", figure(v)),
            "loose" => format!("{names}: {} MM APART, MEANT TO TOUCH", figure(v)),
            _ => format!("{names}: {} OF {} MM", figure(v), figure(least)),
        };
        n.legend.push(line(Some(RED), text));
    }
    if let Some(p) = playing {
        let f = &p.frame;
        let state = if f.on { "ON" } else { "OFF" };
        n.legend.push(line(
            Some(paint(LED, f.on)),
            format!(
                "SAMPLE {} OF {}: LIGHT {} OF 100, PB5 = {}, STATUS_LED {state}",
                f.sample, f.of, f.input, f.output
            ),
        ));
        n.legend.push(match p.source {
            Source::Fixture => line(
                Some(RED),
                format!(
                    "TEST DATA (FIXTURE), NOT MADE BY FIRMWARE. TRACE {}",
                    p.trace
                ),
            ),
            Source::LabwiredWasm => line(
                None,
                format!("REPLAY OF A FIRMWARE SIMULATION. TRACE {}", p.trace),
            ),
        });
        // Beside the window, so that the LED in it is seen.
        let c = d.foot(&d.led);
        let away = d.lid.led_window / 2.0 + 1.0;
        n.marks.push(Mark {
            at: Vec3::new(c.x - away, c.y, d.top_z()),
            toward: Vec3::new(-1.0, 0.0, 0.0),
            text: format!("PB5 {state}"),
            color: if f.on {
                [176, 108, 0]
            } else {
                paint(LED, false)
            },
        });
        n.tags.push(("trace", p.trace.clone()));
        n.tags.push(("sample", f.sample.to_string()));
    }
    n.tags.push(("Title", title.into()));
    n.tags.push(("contentHash", e.content_hash.clone()));
    n
}

/// A picture for each view asked for.
pub type Shots = Vec<(View, Shot)>;
/// A mesh for each part, by its id.
pub type Parts = Vec<(&'static str, Mesh)>;

/// Pictures of an examined dock, and the lines of their legend. Room that two parts wrongly share
/// is red over all else, and the two are drawn see-through.
pub fn pictures(
    ctx: &Ctx,
    d: &DockSpec,
    e: &Examined,
    look: &Look,
    playing: Option<&Playing>,
    title: &str,
    style: Style,
) -> Result<(Shots, Vec<String>), Failure> {
    let kernel = at("Vẽ hình");
    let Some((made, facts)) = &e.made else {
        return Err(Failure::Kernel {
            stage: "Vẽ hình".into(),
            reason: "không có khối để vẽ".into(),
        });
    };
    let notes = notes(title, d, e, playing);
    let mut ghosts: Vec<&str> = look.ghost.iter().map(String::as_str).collect();
    let mut clashes: Vec<Brep> = Vec::new();
    for p in &facts.pairs {
        if p.contact == Contact::Overlapping {
            let (a, b) = (made.get(p.a), made.get(p.b));
            let both = ctx::boolean::intersection(ctx, &a.placed, &b.placed);
            clashes.push(both.map_err(&kernel)?);
            ghosts.extend([p.a, p.b]);
        }
    }
    let on = playing.is_some_and(|p| p.frame.on);
    let mut out = Vec::new();
    for v in &look.views {
        let cut = |b: &Brep| match look.cut {
            Some(c) => view::cut_away(ctx, b, c, *v),
            None => Ok(b.clone()),
        };
        let mut solids: Vec<(&str, Brep, Show, Rgb)> = Vec::new();
        for el in &made.elements {
            let show = if ghosts.contains(&el.id) {
                Show::Ghost
            } else {
                Show::Solid
            };
            let left = cut(&el.placed).map_err(&kernel)?;
            solids.push((el.id, left, show, paint(el.id, on)));
        }
        for c in &clashes {
            solids.push(("SHARED", cut(c).map_err(&kernel)?, Show::Marked, CLASH));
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
        let shot = view::annotated(ctx, &bodies, *v, look.cut, style, &notes);
        out.push((*v, shot.map_err(&kernel)?));
    }
    Ok((out, notes.legend.into_iter().map(|l| l.text).collect()))
}

/// Whether `id` names a part.
pub fn is_element(id: &str) -> bool {
    ELEMENTS.contains(&id)
}

/// A solid's mesh as binary glTF.
#[derive(Clone, Debug)]
pub struct Mesh {
    pub glb: Vec<u8>,
    pub triangles: usize,
}

pub fn mesh(ctx: &Ctx, b: &Brep) -> springrep::Result<Mesh> {
    let d = ctx::mesh::display::display(ctx, b)?;
    Ok(Mesh {
        triangles: d.faces.iter().map(|f| f.triangles.len()).sum(),
        glb: ctx::mesh::display::glb_with_edges(ctx, &d, None)?,
    })
}

/// The room that two parts, `a` and `b`, both take.
#[derive(Clone, Debug)]
pub struct Shared {
    pub a: &'static str,
    pub b: &'static str,
    pub mesh: Mesh,
}

/// The mesh of each part where it stands, and of each room that two parts share.
pub fn meshes(ctx: &Ctx, e: &Examined) -> Result<(Parts, Vec<Shared>), Failure> {
    let kernel = at("Chia lưới để hiển thị");
    let one = |b: &Brep| mesh(ctx, b);
    let (mut parts, mut shared) = (Vec::new(), Vec::new());
    if let Some((made, facts)) = &e.made {
        for el in &made.elements {
            parts.push((el.id, one(&el.placed).map_err(&kernel)?));
        }
        for p in &facts.pairs {
            if p.contact == Contact::Overlapping {
                let (a, b) = (made.get(p.a), made.get(p.b));
                let both = ctx::boolean::intersection(ctx, &a.placed, &b.placed);
                shared.push(Shared {
                    a: p.a,
                    b: p.b,
                    mesh: one(&both.map_err(&kernel)?).map_err(&kernel)?,
                });
            }
        }
    }
    Ok((parts, shared))
}
