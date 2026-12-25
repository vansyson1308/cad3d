//! Pictures and meshes of a model, all taken from the solids the kernel has just made. A part that
//! could not be made is named as missing, and nothing is drawn for it.

use cad3d_model::picture::Rgb;
use cad3d_model::view::{self, Body, CLASH, COLORS, Cut, Entry, Notes, Show, Style, View, figure};
use lightdock::build::{Failure, at};
use lightdock::picture::{Mesh, Shots, mesh};
use serde::{Deserialize, Serialize};
use springrep::{
    ctx::{self, Ctx},
    topo::Brep,
};

use crate::resolve::Placed;
use crate::review::{Contact, Examined};

const RED: Rgb = [200, 30, 30];
const STAGE: &str = "Vẽ hình";

/// What part number `k` of a model is painted.
pub fn paint(k: usize) -> Rgb {
    COLORS[k % COLORS.len()]
}

/// What to draw, and from where. A name is that of an occurrence, of one copy, or of a part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Look {
    pub views: Vec<View>,
    /// Cut on this plane, and take away what lies between it and the viewer.
    pub cut: Option<Cut>,
    /// Draw these see-through.
    pub ghost: Vec<String>,
    /// Draw these and no others, where any is named.
    pub only: Vec<String>,
}

fn is_named(p: &Placed, names: &[String]) -> bool {
    names
        .iter()
        .any(|n| *n == p.id || *n == p.occurrence || *n == p.part)
}

/// The names of `look` that nothing of the model has.
pub fn strangers<'a>(e: &Examined, look: &'a Look) -> Vec<&'a str> {
    let known = |n: &String| {
        let one = std::slice::from_ref(n);
        e.placed().iter().any(|p| is_named(p, one)) || e.parts.iter().any(|p| p.id == *n)
    };
    let all = look.ghost.iter().chain(&look.only);
    all.filter(|n| !known(n)).map(String::as_str).collect()
}

fn notes(title: &str, e: &Examined, whole: bool) -> Notes {
    let mut n = Notes::default();
    let mut line = |color, text: String| n.legend.push(Entry { color, text });
    line(None, title.into());
    if let Some(r) = e.room() {
        let s = (r.max - r.min).to_array().map(figure);
        let of = if whole { "ASSEMBLY" } else { "WHOLE ASSEMBLY" };
        line(
            None,
            format!(
                "{of} {} X {} X {} MM, {} SOLIDS OF {} PARTS",
                s[0],
                s[1],
                s[2],
                e.placed().len(),
                e.parts.len()
            ),
        );
    }
    for p in e.parts.iter().filter(|p| p.body.is_none()) {
        line(
            Some(RED),
            format!("PART {} COULD NOT BE MADE AND IS NOT DRAWN", p.id),
        );
    }
    let pairs = e.assembly.iter().flat_map(|a| &a.pairs);
    let hits: Vec<_> = pairs
        .filter(|p| p.contact == Contact::Overlapping)
        .collect();
    for p in hits.iter().take(4) {
        let v = figure(p.shared_mm3.unwrap_or_default());
        line(Some(RED), format!("{} / {} SHARE {v} MM3", p.a, p.b));
    }
    if hits.len() > 4 {
        line(
            Some(RED),
            format!("AND {} MORE PAIRS SHARE ROOM", hits.len() - 4),
        );
    }
    if hits.is_empty() && e.passes() {
        line(
            None,
            "NO SHARED ROOM FOUND. NOT A PROOF OF FIT OR STRENGTH".into(),
        );
    }
    n.tags.push(("Title", title.into()));
    n.tags.push(("contentHash", e.content_hash.clone()));
    n
}

fn nothing(reason: &str) -> Failure {
    Failure::Kernel {
        stage: STAGE.into(),
        reason: reason.into(),
    }
}

/// The room that each two parts wrongly share.
fn clashes(ctx: &Ctx, e: &Examined) -> Result<Vec<(String, String, Brep)>, Failure> {
    let there = |id: &str| {
        let p = e.placed().iter().find(|p| p.id == id);
        p.and_then(|p| e.there(p))
    };
    let mut out = Vec::new();
    for p in e.assembly.iter().flat_map(|a| &a.pairs) {
        if p.contact == Contact::Overlapping
            && let (Some(a), Some(b)) = (there(&p.a), there(&p.b))
        {
            let both = ctx::boolean::intersection(ctx, &a, &b).map_err(at(STAGE))?;
            out.push((p.a.clone(), p.b.clone(), both));
        }
    }
    Ok(out)
}

/// A picture for each view asked for, and the lines of their legend. Room that two parts wrongly
/// share is red over all else, and the two are drawn see-through.
pub fn pictures(
    ctx: &Ctx,
    e: &Examined,
    look: &Look,
    title: &str,
    style: Style,
) -> Result<(Shots, Vec<String>), Failure> {
    let seen: Vec<&Placed> = e
        .placed()
        .iter()
        .filter(|p| look.only.is_empty() || is_named(p, &look.only))
        .collect();
    let notes = notes(title, e, look.only.is_empty());
    let hits: Vec<_> = clashes(ctx, e)?
        .into_iter()
        .filter(|(a, b, _)| [a, b].iter().all(|id| seen.iter().any(|p| p.id == **id)))
        .collect();
    // Each part is named once, however often it stands.
    let mut solids: Vec<(String, Brep, Show, Rgb)> = Vec::new();
    let mut named: Vec<&str> = Vec::new();
    for p in &seen {
        let Some(b) = e.there(p) else { continue };
        let k = e
            .parts
            .iter()
            .position(|q| q.id == p.part)
            .expect("resolved");
        let hit = hits.iter().any(|(a, b, _)| *a == p.id || *b == p.id);
        let show = if hit || is_named(p, &look.ghost) {
            Show::Ghost
        } else {
            Show::Solid
        };
        let mut name = String::new();
        if !named.contains(&p.part.as_str()) {
            named.push(&p.part);
            let n = seen.iter().filter(|q| q.part == p.part).count();
            name = if n > 1 {
                format!("{} X{n}", p.part)
            } else {
                p.part.clone()
            };
        }
        solids.push((name, b, show, paint(k)));
    }
    if solids.is_empty() {
        return Err(nothing("không có khối nào để vẽ"));
    }
    let rooms = hits.len();
    for (k, (_, _, both)) in hits.into_iter().enumerate() {
        let name = match (k, rooms) {
            (0, 1) => "SHARED".into(),
            (0, n) => format!("SHARED X{n}"),
            _ => String::new(),
        };
        solids.push((name, both, Show::Marked, CLASH));
    }
    let mut out = Vec::new();
    for v in &look.views {
        let mut left = Vec::new();
        for (name, b, show, color) in &solids {
            let b = match look.cut {
                Some(c) => view::cut_away(ctx, b, c, *v).map_err(at(STAGE))?,
                None => b.clone(),
            };
            if b.solid_ids().next().is_some() {
                left.push((name, b, *show, *color));
            }
        }
        if left.is_empty() {
            return Err(nothing("mặt cắt không để lại khối nào ở góc nhìn này"));
        }
        let bodies: Vec<Body> = left
            .iter()
            .map(|(name, solid, show, color)| Body {
                name,
                solid,
                color: *color,
                show: *show,
            })
            .collect();
        let shot = view::annotated(ctx, &bodies, *v, look.cut, style, &notes);
        out.push((*v, shot.map_err(at(STAGE))?));
    }
    Ok((out, notes.legend.into_iter().map(|l| l.text).collect()))
}

/// The room two occurrences share, to be shown.
#[derive(Clone, Debug)]
pub struct Shared {
    pub a: String,
    pub b: String,
    pub mesh: Mesh,
}

/// A mesh for each part, by its id.
pub type Parts = Vec<(String, Mesh)>;

/// The mesh of each part about its own origin, by its id, and of each room two of them share where
/// it is in the assembly.
pub fn meshes(ctx: &Ctx, e: &Examined) -> Result<(Parts, Vec<Shared>), Failure> {
    let stage = "Chia lưới để hiển thị";
    let mut parts = Vec::new();
    for p in &e.parts {
        if let Some(b) = &p.body {
            parts.push((p.id.clone(), mesh(ctx, b).map_err(at(stage))?));
        }
    }
    let mut shared = Vec::new();
    for (a, b, both) in clashes(ctx, e)? {
        shared.push(Shared {
            a,
            b,
            mesh: mesh(ctx, &both).map_err(at(stage))?,
        });
    }
    Ok((parts, shared))
}
