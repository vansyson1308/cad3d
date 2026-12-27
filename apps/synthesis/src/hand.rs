//! What of a model is not the program's own: parts that were added to a mechanism, and figures of it
//! that were changed. A new mechanism takes the place of the whole model, so all that has to be known
//! before one is put there.
//!
//! Nothing was written down when the mechanism was made, and nothing has to be: it follows from its
//! target and a few sizes. Those are read from the model, the mechanism is laid out again, and what
//! is not as it comes out then was put there by somebody. The target the mechanism was made for may
//! not be the one that stands in the model now, so the ones it had before are tried as well. Where
//! nothing fits, all that the new mechanism would not have counts as somebody's.

use parametric::diff::changes;
use parametric::model::Model;
use parametric::target::Target;
use serde_json::Value;

use crate::law::Law;
use crate::layout::{AXES, BASE, Frame, Layout, SHAFT};
use crate::limits::{Limits, STRETCHES};
use crate::profile::{Drawn, Sizes, drawn, tidy};
use crate::search::{SHARE, built};

/// Two figures are one where they are this near, mm or degrees: a sine or a root may differ in its
/// last digit from one system to the next.
const NEAR: f64 = 1e-9;

/// A place of the model that would be lost: where it is, and whether somebody added, changed or
/// removed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub path: String,
    pub how: &'static str,
}

/// A limit that `now` was made to and nobody spoke of again.
#[derive(Clone, Debug, PartialEq)]
pub struct Forgotten {
    pub limit: &'static str,
    pub was: f64,
    pub now: f64,
}

/// What a new mechanism would take away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lost {
    pub kept: Vec<Kept>,
    pub limits: Vec<Forgotten>,
}

impl Lost {
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty() && self.limits.is_empty()
    }
}

/// What stands in `now` by somebody's hand and `new` has not, or has otherwise, and which of the
/// limits it keeps to `new` does not. The target is left out: whoever asks for a new mechanism says
/// it anew. `ways` are targets `now` may have been made for besides its own, and `l` the limits that
/// hold for `new`.
pub fn by_hand(now: &Model, new: &Model, ways: &[&Target], l: &Limits) -> Lost {
    let there = now.value();
    // Against the new one itself, all that is not in it was put there by hand.
    let mut best = Lost {
        kept: differing(new, now),
        limits: Vec::new(),
    };
    let mut tried: Vec<&Target> = Vec::new();
    for way in now.target.iter().chain(ways.iter().copied()) {
        if tried.contains(&way) {
            continue;
        }
        tried.push(way);
        for (sizes, made) in as_made(&there, way, l) {
            let kept = differing(&made, now);
            if kept.len() < best.kept.len() {
                let limits = sizes.forgotten(l);
                best = Lost { kept, limits };
            }
        }
        if best.kept.is_empty() {
            break;
        }
    }
    let new = new.value();
    best.kept
        .retain(|k| !same(at(&there, &k.path), at(&new, &k.path)));
    best
}

/// The sizes of a mechanism that only a limit gives.
#[derive(Clone, Copy)]
struct Given {
    thick: f64,
    gap: f64,
    play: f64,
    steep: f64,
}

impl Given {
    fn forgotten(&self, l: &Limits) -> Vec<Forgotten> {
        let all = [
            ("camThicknessMm", self.thick, l.cam_thickness),
            ("gapMm", self.gap, l.gap),
            ("playMm", self.play, l.play),
            ("pressureAngleDeg", self.steep, l.pressure_angle),
        ];
        let gone = all
            .into_iter()
            .filter(|(_, was, now)| !now.told && (was - now.is).abs() > NEAR);
        gone.map(|(limit, was, now)| Forgotten {
            limit,
            was,
            now: now.is,
        })
        .collect()
    }
}

/// The places but for the target where `now` is not as it was `made`.
fn differing(made: &Model, now: &Model) -> Vec<Kept> {
    let mut out = Vec::new();
    for c in changes(made, now) {
        let path = c["path"].as_str().unwrap_or_default();
        let how = match c["change"].as_str() {
            Some("added") => "added",
            Some("removed") => "removed",
            _ => "changed",
        };
        let theirs = path == "target" || path.starts_with("target.");
        if !theirs && !same(c.get("before"), c.get("after")) && !is_former(path, &c["after"]) {
            out.push(Kept {
                path: path.into(),
                how,
            });
        }
    }
    out
}

fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::Number(x)), Some(Value::Number(y))) => {
            let off = x.as_f64().zip(y.as_f64()).map(|(x, y)| (x - y).abs());
            off.is_some_and(|d| d <= NEAR)
        }
        (Some(Value::Null) | None, Some(Value::Null) | None) => true,
        _ => a == b,
    }
}

/// Words of a mechanism that the program itself wrote otherwise before.
fn is_former(path: &str, now: &Value) -> bool {
    AXES.iter().any(|axis| {
        let name = axis.to_uppercase();
        path == format!("motion.joints.axle_{axis}.title")
            && now.as_str().is_some_and(|t| {
                t == format!(
                    "Con lăn {name} khít trên chốt; nó tự quay quanh trục mình không đổi hình"
                )
            })
    })
}

fn at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |v, step| match v {
        Value::Array(all) => all.get(step.parse::<usize>().ok()?),
        _ => v.get(step),
    })
}

/// The mechanisms for `way` that may have been the model `there` before anybody changed it. Each size
/// is taken from where it stands alone, some from two places, so that one of them may be changed.
fn as_made(there: &Value, way: &Target, l: &Limits) -> Vec<(Given, Model)> {
    let figure = |path: &str| at(there, path).and_then(Value::as_f64);
    let part = |id: &str, rest: &str| figure(&format!("parts.{id}.{rest}"));
    let pin = |id: &str, k: usize| part(id, &format!("profiles.pin.loops.edge.circle.center.{k}"));
    let bases = some([pin("slide_x", 0), pin("slide_y", 1), pin("slide_z", 0)]);
    let rollers = some([
        figure("parameters.roller_r.value"),
        // The pin of a roller is half as thick.
        part("slide_x", "profiles.pin.loops.edge.circle.diameter"),
    ]);
    let thick = AXES.map(|axis| part(&format!("cam_{axis}"), "features.disc.to"));
    let thick = some(thick);
    let bar = part("slide_x", "features.bar.from");
    let gaps = some([
        part("shaft", "features.bar.from").map(|from| 0.5 - from - BASE),
        bar.zip(thick.first()).map(|(from, thick)| from - thick),
        Some(l.gap.is),
    ]);
    let bore = part("frame", "profiles.bore.loops.edge.circle.diameter");
    let plays = some([bore.map(|d| d / 2.0 - SHAFT), Some(l.play.is)]);
    let steep = figure("parameters.pressure_max.value").unwrap_or(l.pressure_angle.is);
    let laws = [0, 1, 2].map(|k| Law::of(way, k));
    let within = l.profile.is.min(SHARE * way.tolerance.least());
    let mut out = Vec::new();
    for &base in &bases {
        for &roller in &rollers {
            let sizes = Sizes { base, roller };
            if !(roller > 0.0 && base > roller) {
                continue;
            }
            let walls = [0, 1, 2].map(|k| drawn(&laws[k], &sizes, within, STRETCHES));
            let [Some(a), Some(b), Some(c)] = walls else {
                continue;
            };
            let walls: [Drawn; 3] = [a, b, c];
            for (&thick, &gap, &play) in each(&thick, &gaps, &plays) {
                let layout = Layout::of(Frame {
                    sizes,
                    strokes: [0, 1, 2].map(|k| laws[k].stroke),
                    thick,
                    gap,
                    play,
                });
                let given = Given {
                    thick,
                    gap,
                    play,
                    steep,
                };
                let made = built(way, &laws, &layout, &walls, steep);
                out.extend(made.ok().map(|m| (given, m)));
            }
        }
    }
    out
}

/// Those there are, each once.
fn some<const N: usize>(all: [Option<f64>; N]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for v in all.into_iter().flatten().map(tidy) {
        if v.is_finite() && !out.iter().any(|o| (o - v).abs() <= NEAR) {
            out.push(v);
        }
    }
    out
}

fn each<'a>(
    a: &'a [f64],
    b: &'a [f64],
    c: &'a [f64],
) -> impl Iterator<Item = (&'a f64, &'a f64, &'a f64)> {
    let two = a.iter().flat_map(move |a| b.iter().map(move |b| (a, b)));
    two.flat_map(move |(a, b)| c.iter().map(move |c| (a, b, c)))
}
