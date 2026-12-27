//! What of a model is not the program's own: parts that were added to a mechanism, and figures of it
//! that were changed. A new mechanism takes the place of the whole model, so all that has to be known
//! before one is put there.
//!
//! Nothing was written down when the mechanism was made, and nothing has to be: it follows from its
//! target and a few sizes. Those are read from the model, the mechanism is laid out again, and what
//! is not as it comes out then was put there by somebody. The target the mechanism was made for may
//! not be the one that stands in the model now, so the ones it had before are tried as well. Where
//! nothing fits, all that the new mechanism would not have counts as somebody's.
//!
//! The limits it was made to are not written down either. Six of the ten show in the model: a size
//! that only a limit gives, a finer wall than the usual one, a roller or a radius that is not what
//! comes out where nothing is said of it. The other four, how large it may be, how wide a cam and how
//! sharp its wall, show only in what they left out, and that nobody can read. So where the new
//! mechanism goes past the old one in one of these, that is told, and whether it matters is not for
//! this side to say.

use parametric::diff::changes;
use parametric::model::Model;
use parametric::target::Target;
use serde_json::Value;

use crate::law::Law;
use crate::layout::{AXES, BASE, Frame, Layout, SHAFT};
use crate::limits::{BUDGET, Limits, STRETCHES, Said};
use crate::profile::{Drawn, Sizes, Stretch, drawn, kept_within, tidy};
use crate::search::{PLACES, SHARE, built, sized};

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

/// A figure in which the new mechanism goes past the old one, while nobody said now how far it may
/// go. It may have been held there by a limit or not: that cannot be read from the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgrown {
    /// The name of the limit that bounds it.
    pub limit: &'static str,
    /// Three figures of the room, one of the others.
    pub was: Vec<f64>,
    pub now: Vec<f64>,
}

/// What a new mechanism would take away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lost {
    pub kept: Vec<Kept>,
    pub limits: Vec<Forgotten>,
    /// Not lost as far as anybody can tell, so not counted as that.
    pub outgrown: Vec<Outgrown>,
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
    let mut all: Vec<&Target> = Vec::new();
    for way in now.target.iter().chain(ways.iter().copied()) {
        if !all.contains(&way) {
            all.push(way);
        }
    }
    // Against the new one itself, all that is not in it was put there by hand.
    let mut kept = differing(new, now);
    let mut best: Option<(Given, &Target)> = None;
    for &way in &all {
        for (given, made) in as_made(&there, way, l) {
            let these = differing(&made, now);
            if these.len() < kept.len() {
                (kept, best) = (these, Some((given, way)));
            }
        }
        if kept.is_empty() {
            break;
        }
    }
    let after = new.value();
    kept.retain(|k| !same(at(&there, &k.path), at(&after, &k.path)));
    let mut lost = Lost {
        kept,
        ..Lost::default()
    };
    if let Some((given, way)) = best {
        // As fine as walls are where nobody said how fine, for each target it ever had.
        let usual = Limits::usual().profile.is;
        let usual: Vec<f64> = all.iter().map(|t| finest(t).min(usual)).collect();
        if let Some((next, to)) = Given::of_new(&after, l).zip(new.target.as_ref()) {
            let next = Given {
                within: l.profile.is.min(finest(to)),
                ..next
            };
            lost.limits = given.forgotten(&next, way, l, &usual);
            lost.outgrown = given.outgrown(&next, [way, to], l);
        }
    }
    lost
}

/// How far off the walls of a mechanism for `way` may be at the most.
fn finest(way: &Target) -> f64 {
    SHARE * way.tolerance.least()
}

/// The sizes of a mechanism that only a limit gives, and the two that are chosen.
#[derive(Clone, Copy, Debug)]
struct Given {
    sizes: Sizes,
    thick: f64,
    gap: f64,
    play: f64,
    steep: f64,
    /// How far from the exact ones its walls may be.
    within: f64,
}

impl Given {
    /// Those of the mechanism `new` that was made to `l`.
    fn of_new(new: &Value, l: &Limits) -> Option<Given> {
        let figure = |path: &str| at(new, path).and_then(Value::as_f64);
        Some(Given {
            sizes: Sizes {
                base: figure("parts.slide_x.profiles.pin.loops.edge.circle.center.0")?,
                roller: figure("parameters.roller_r.value")?,
            },
            thick: l.cam_thickness.is,
            gap: l.gap.is,
            play: l.play.is,
            steep: l.pressure_angle.is,
            within: l.profile.is,
        })
    }

    /// The limits this one was made to as far as they show in it, which nobody said again and `next`
    /// does not keep to. Walls as far off as one of `usual` are what comes out where nothing is said.
    fn forgotten(&self, next: &Given, way: &Target, l: &Limits, usual: &[f64]) -> Vec<Forgotten> {
        let apart = |was: f64, now: f64| (was - now).abs() > NEAR;
        let one = |limit, was: f64, now: f64, told: bool| {
            (!told && apart(was, now)).then_some(Forgotten { limit, was, now })
        };
        let mut out = vec![
            one(
                "camThicknessMm",
                self.thick,
                next.thick,
                l.cam_thickness.told,
            ),
            one("gapMm", self.gap, next.gap, l.gap.told),
            one("playMm", self.play, next.play, l.play.told),
            one(
                "pressureAngleDeg",
                self.steep,
                next.steep,
                l.pressure_angle.told,
            ),
        ];
        let as_usual = usual.iter().any(|u| (self.within / u - 1.0).abs() < 1e-3);
        let finer = !as_usual && self.within < 0.999 * next.within;
        out.push(one(
            "profileMm",
            self.within,
            next.within,
            l.profile.told || !finer,
        ));
        let (was, now) = (self.sizes, next.sizes);
        let of = (l.roller_radius.told, l.base_radius.told);
        let open = (
            !of.0 && apart(was.roller, now.roller),
            !of.1 && apart(was.base, now.base),
        );
        if open.0 || open.1 {
            let (roller, base) = self.set(way, l, of.0);
            out.push(one(
                "rollerRadiusMm",
                was.roller,
                now.roller,
                of.0 || !roller,
            ));
            out.push(one("baseRadiusMm", was.base, now.base, of.1 || !base));
        }
        out.into_iter().flatten().collect()
    }

    /// Whether something set the radius of its rollers, and whether something set that of the way of
    /// their axes: neither, where the smallest mechanism for `way` with the rest of its sizes is this
    /// one. Which limit it was does not show, only that these figures came of it. With `told` the
    /// radius of a roller was spoken of, and what is asked is whether the other follows from it.
    fn set(&self, way: &Target, l: &Limits, told: bool) -> (bool, bool) {
        let usual = Limits::usual();
        // A limit that is told now may be one it was made to, or a new one.
        let others = [l, &usual];
        let comes_out = |roller: Option<f64>, base: Option<f64>| {
            others.iter().any(|o| {
                let said = |v: f64| Said { is: v, told: true };
                let exact = |v: Option<f64>, usual: Said<[f64; 2]>| match v {
                    Some(v) => Said {
                        is: [v, usual.is[1].max(v)],
                        told: true,
                    },
                    None => usual,
                };
                let mut roller_radius = exact(roller, usual.roller_radius);
                roller_radius.is[1] = roller.unwrap_or(roller_radius.is[1]);
                let l = Limits {
                    cam_thickness: said(self.thick),
                    gap: said(self.gap),
                    play: said(self.play),
                    pressure_angle: said(self.steep),
                    profile: said(self.within),
                    roller_radius,
                    base_radius: exact(base, usual.base_radius),
                    ..(*o).clone()
                };
                let near = |s: &Sizes| {
                    (s.base - self.sizes.base).abs() <= NEAR
                        && (s.roller - self.sizes.roller).abs() <= NEAR
                };
                sized(way, &l, BUDGET[1]).is_ok_and(|f| near(&f.sizes))
            })
        };
        let (roller, base) = (Some(self.sizes.roller), Some(self.sizes.base));
        if !told && comes_out(None, None) {
            (false, false)
        } else if comes_out(roller, None) {
            (true, false)
        } else if !told && comes_out(None, base) {
            (false, true)
        } else {
            (true, true)
        }
    }

    /// What nobody said a limit of and `next`, made for the second of `ways`, has more of than this
    /// one, made for the first.
    fn outgrown(&self, next: &Given, ways: [&Target; 2], l: &Limits) -> Vec<Outgrown> {
        let [was, now] = [(self, ways[0]), (next, ways[1])].map(|(g, way)| g.extent(way));
        let more = |a: &[f64], b: &[f64]| a.iter().zip(b).any(|(a, b)| b - a > 1e-6);
        let one = |limit, was: Vec<f64>, now: Vec<f64>, open: bool| {
            open.then_some(Outgrown { limit, was, now })
        };
        let sharper = was.sharp - now.sharp > 1e-6;
        let all = [
            one(
                "roomMm",
                was.room.to_vec(),
                now.room.to_vec(),
                !l.room.told && more(&was.room, &now.room),
            ),
            one(
                "camDiameterMm",
                vec![was.wide],
                vec![now.wide],
                !l.cam_diameter.told && more(&[was.wide], &[now.wide]),
            ),
            one(
                "curvatureMm",
                vec![was.sharp],
                vec![now.sharp],
                !l.curvature.told && sharper,
            ),
        ];
        all.into_iter().flatten().collect()
    }

    fn extent(&self, way: &Target) -> Extent {
        let laws = [0, 1, 2].map(|k| Law::of(way, k));
        let strokes = [0, 1, 2].map(|k| laws[k].stroke);
        let layout = Layout::of(self.frame(strokes));
        let bend = laws
            .iter()
            .map(|law| law.greatest(PLACES, |m| self.sizes.bend(m)).2);
        let longest = strokes.into_iter().fold(0.0, f64::max);
        Extent {
            room: layout.room().map(tidy),
            wide: tidy(2.0 * (self.sizes.base + longest - self.sizes.roller)),
            sharp: tidy(1.0 / bend.fold(0.0, f64::max) - self.sizes.roller),
        }
    }

    fn frame(&self, strokes: [f64; 3]) -> Frame {
        Frame {
            sizes: self.sizes,
            strokes,
            thick: self.thick,
            gap: self.gap,
            play: self.play,
        }
    }
}

/// How much of what the limits bound a mechanism has, mm.
struct Extent {
    room: [f64; 3],
    /// Its widest cam.
    wide: f64,
    /// The least radius a wall bulges out with.
    sharp: f64,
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
    let ends = AXES.map(|axis| ends(there, axis));
    let mut out = Vec::new();
    for &base in &bases {
        for &roller in &rollers {
            let sizes = Sizes { base, roller };
            if !(roller > 0.0 && base > roller) {
                continue;
            }
            let within = drawn_within(way, &laws, &sizes, &ends, l);
            let walls = [0, 1, 2].map(|k| drawn(&laws[k], &sizes, within, STRETCHES));
            let [Some(a), Some(b), Some(c)] = walls else {
                continue;
            };
            let walls: [Drawn; 3] = [a, b, c];
            for (&thick, &gap, &play) in each(&thick, &gaps, &plays) {
                let given = Given {
                    sizes,
                    thick,
                    gap,
                    play,
                    steep,
                    within,
                };
                let layout = Layout::of(given.frame([0, 1, 2].map(|k| laws[k].stroke)));
                let made = built(way, &laws, &layout, &walls, steep);
                out.extend(made.ok().map(|m| (given, m)));
            }
        }
    }
    out
}

/// Where the stretches of the wall of a cam end, if it has any.
fn ends(there: &Value, axis: &str) -> Vec<[f64; 2]> {
    let path = format!("parts.cam_{axis}.profiles.disc.loops.wall.path.segments");
    let all = at(there, &path).and_then(Value::as_array);
    let end = |s: &Value| {
        let to = if s["line"].is_array() {
            &s["line"]
        } else {
            &s["arc"]["to"]
        };
        Some([to[0].as_f64()?, to[1].as_f64()?])
    };
    all.into_iter().flatten().map_while(end).collect()
}

/// How far from the exact walls those that end at `ends` were allowed to be. Where that does not show,
/// as in one that somebody drew, it is what holds for the new ones.
fn drawn_within(
    way: &Target,
    laws: &[Law; 3],
    sizes: &Sizes,
    ends: &[Vec<[f64; 2]>; 3],
    l: &Limits,
) -> f64 {
    let most = finest(way);
    let known = [l.profile.is, Limits::usual().profile.is, most].map(|v| v.min(most));
    for (law, ends) in laws.iter().zip(ends) {
        let Some(about) = kept_within(law, sizes, ends) else {
            continue;
        };
        // Somebody said it, so it has few digits.
        let digits = (1..=6).map(|n| {
            let one = 10_f64.powi(n - 1 - about.log10().floor() as i32);
            (about * one).round() / one
        });
        let near = |v: &f64| (v / about - 1.0).abs() < 1e-4;
        let as_there = |v: &f64| {
            let wall = drawn(law, sizes, *v, STRETCHES);
            wall.is_some_and(|w| {
                let to = w.stretches.iter().map(|s| match *s {
                    Stretch::Line { to } | Stretch::Arc { to, .. } => to,
                });
                let off = |(a, b): ([f64; 2], &[f64; 2])| {
                    (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) > NEAR
                };
                w.stretches.len() == ends.len() && !to.zip(ends).any(off)
            })
        };
        if let Some(v) = known.into_iter().chain(digits).filter(near).find(as_there) {
            return v;
        }
    }
    known[0]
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
