//! What a report tells that is one of several, any of which would do.
//!
//! A joint is at the end of its way at every angle of a dwell, and two parts are nearest each other
//! at every angle of a turn about one axis. Which of those angles is told hangs on the last digit of
//! a sine, and that is not the same with the math library of another system. So a package can be
//! right in every figure and still tell another angle than the machine that reads it finds.
//!
//! None of these is let through for being near to ours. Each is held to what it says, by itself:
//!
//! - an angle at which a joint is said to be as far as it goes: the joint is there at that angle;
//! - an angle at which two parts are said to be nearest: they are that far apart there;
//! - a bound under the gap between two parts, which hangs on how the way was cut up: it is no more
//!   than the one proved here, or it is proved here as well;
//! - what each cam has to do with a deviation, the most first: the order of two that have as much.
//!
//! How far, how near and how much is held to our figures as before; only the place is another. What
//! does not hold is left as it is and tells. How much work a scan was is no finding.

use std::sync::Arc;

use kinematics::scan::{Contact, Settings, Stopped, TIGHT, apart_at, stays_apart};
use lightdock::archive::alike;
use lightdock::build::LENGTH_TOLERANCE;
use serde_json::Value;
use springrep::ctx::Ctx;
use springrep::topo::Brep;

use crate::build::Canceled;
use crate::moving::{Study, told};
use crate::review::Examined;
use crate::sweep::{contact, solids};

/// Half of the last place the angle of an extreme is told to in `motion.json`, degrees.
const ROUNDED: f64 = 0.5e-3;

/// So many pairs of boxes may always be looked at to prove bounds again.
const LEAST: u64 = 10_000_000;

/// A report out of a package with our choice in place of each of its own that holds.
#[derive(Clone, Debug)]
pub(crate) struct Chosen {
    pub said: Value,
    /// Where that was another, as JSON pointers.
    pub at: Vec<String>,
}

impl Chosen {
    fn new(said: Value) -> Chosen {
        let at = Vec::new();
        Chosen { said, at }
    }

    fn number(&self, at: &str) -> Option<f64> {
        self.said.pointer(at)?.as_f64()
    }

    fn put(&mut self, at: String, ours: &Value) {
        if let Some(v) = self.said.pointer_mut(&at) {
            *v = ours.clone();
            self.at.push(at);
        }
    }

    /// Where `place` tells the same figure `what` as `ours` does and another angle `of` it, takes
    /// ours if it `holds` at theirs.
    fn angle(
        &mut self,
        ours: &Value,
        place: &str,
        [what, of]: [&str; 2],
        holds: impl FnOnce(f64, f64) -> bool,
    ) {
        let Some(ours) = ours.pointer(place) else {
            return;
        };
        let at = format!("{place}/{of}");
        let (figure, angle) = (self.number(&format!("{place}/{what}")), self.number(&at));
        let (Some(figure), Some(angle)) = (figure, angle) else {
            return;
        };
        let same = |mine: &Value, theirs: f64| mine.is_number() && alike(&theirs.into(), mine);
        if ours[of].is_number()
            && same(&ours[what], figure)
            && !same(&ours[of], angle)
            && holds(figure, angle)
        {
            self.put(at, &ours[of]);
        }
    }

    /// The cams of each deviation in the order of ours, where theirs is as good.
    fn cams(&mut self, ours: &Value) {
        let n = ours["problems"].as_array().map_or(0, Vec::len);
        for n in 0..n {
            let at = format!("/problems/{n}/details/cams");
            let of = |v: &Value| v.pointer(&at).and_then(Value::as_array).cloned();
            let (Some(theirs), Some(ours)) = (of(&self.said), of(ours)) else {
                continue;
            };
            let much = |v: &Value| v["offMm"].as_f64().map(f64::abs);
            let falls = theirs.windows(2).all(|two| {
                let two = much(&two[0]).zip(much(&two[1]));
                two.is_some_and(|(a, b)| b <= a + LENGTH_TOLERANCE)
            });
            let ids = |all: &[Value]| all.iter().map(|v| v["joint"].clone()).collect::<Vec<_>>();
            if theirs.len() != ours.len() || ids(&theirs) == ids(&ours) || !falls {
                continue;
            }
            let find = |o: &Value| theirs.iter().find(|t| t["joint"] == o["joint"]).cloned();
            if let Some(sorted) = ours.iter().map(find).collect::<Option<Vec<Value>>>() {
                self.put(at, &sorted.into());
            }
        }
    }
}

/// Whether the joint `k` is at `value`, in the unit it is told in, where the driver is at `angle`,
/// which may have been told `rounded` by so much.
fn is_there(s: &Study, k: usize, value: f64, angle: f64, rounded: f64) -> bool {
    let (from, to) = (s.plan.from, s.plan.to);
    let j = &s.plan.mechanism.joints[k];
    let at = |angle: f64| {
        let p = s.pose(angle.clamp(from, to)).ok()?;
        Some(told(j, p.joints[k].value))
    };
    let near = |v: f64| (v - value).abs() <= LENGTH_TOLERANCE;
    (from - rounded..=to + rounded).contains(&angle)
        && [0.0, -rounded, rounded]
            .iter()
            .any(|by| at(angle + by).is_some_and(near))
}

/// The places of the joints that `v` tells of under `list`, and which each of them is.
fn joints(s: &Study, v: &Value, list: &str, id: &str) -> Vec<(String, usize)> {
    let all = v.pointer(list).and_then(Value::as_array);
    let which = |j: &Value| {
        let id = j.pointer(id)?.as_str()?;
        let mut all = s.plan.mechanism.joints.iter();
        all.position(|j| j.id == id)
    };
    (all.into_iter().flatten().enumerate())
        .filter_map(|(n, j)| Some((format!("{list}/{n}"), which(j)?)))
        .collect()
}

/// `said`, the `motion.json` of a package, against `ours`.
pub(crate) fn motion(s: &Study, said: Value, ours: &Value) -> Chosen {
    let mut out = Chosen::new(said);
    for (at, k) in joints(s, ours, "/mechanism/joints", "/id") {
        for end in ["least", "most"] {
            let there = |v, a| is_there(s, k, v, a, ROUNDED);
            out.angle(ours, &format!("{at}/{end}"), ["value", "angle"], there);
        }
    }
    for (at, k) in joints(s, ours, "/problems", "/details/joint") {
        let there = |v, a| is_there(s, k, v, a, 0.0);
        out.angle(ours, &format!("{at}/details"), ["value", "angle"], there);
    }
    out
}

/// `said`, the `path-proof.json` of a package, against `ours`.
pub(crate) fn proof(said: Value, ours: &Value) -> Chosen {
    let mut out = Chosen::new(said);
    out.cams(ours);
    out
}

/// `said`, the `scan.json` of a package, against `ours`.
pub(crate) fn scan(
    ctx: &Ctx,
    (e, s): (&Examined, &Study),
    said: Value,
    ours: &Value,
) -> Result<Chosen, Canceled> {
    let mut out = Chosen::new(said);
    for work in ["intervals", "nodeVisits", "kernelCalls"] {
        if out.said["work"][work].is_u64() {
            out.said["work"][work] = ours["work"][work].clone();
        }
    }
    for (at, k) in joints(s, ours, "/joints", "/joint") {
        let there = |v, a| is_there(s, k, v, a, 0.0);
        out.angle(ours, &format!("{at}/detail"), ["value", "at"], there);
    }
    for (at, k) in joints(s, ours, "/problems", "/details/joint") {
        let there = |v, a| is_there(s, k, v, a, 0.0);
        out.angle(ours, &format!("{at}/details"), ["value", "at"], there);
    }
    out.cams(ours);
    let Some(solver) = &s.solver else {
        return Ok(out);
    };
    let solids = solids(e);
    let contacts: Vec<Contact> = s.plan.meant.iter().map(contact).collect();
    let body = |id: &Value| {
        let mut all = s.plan.mechanism.bodies.iter();
        all.position(|b| id == b.id.as_str())
    };
    // All bounds that are proved again may take as much work together as the scan did.
    let mut visits = ours["work"]["nodeVisits"].as_u64().unwrap_or(0).max(LEAST);
    for (n, pair) in ours["pairs"].as_array().into_iter().flatten().enumerate() {
        let at = format!("/pairs/{n}");
        let theirs = &out.said["pairs"][n];
        let (Some(a), Some(b)) = (body(&pair["a"]), body(&pair["b"])) else {
            continue;
        };
        if [&theirs["a"], &theirs["b"]] != [&pair["a"], &pair["b"]] {
            continue;
        }
        let mut canceled = false;
        let there = |mm: f64, angle| match apart_at(ctx, solver, &solids, [a, b], angle) {
            Ok(gap) => gap.is_some_and(|gap| (gap - mm).abs() <= LENGTH_TOLERANCE),
            Err(e) => {
                canceled = e == springrep::Error::Canceled;
                false
            }
        };
        out.angle(ours, &format!("{at}/least"), ["mm", "at"], there);
        if canceled {
            return Err(Canceled);
        }
        let proved = |[from, to]: [f64; 2], mm: f64| {
            // Most that does not hold is seen at the one angle that was measured already.
            let near = |k: &str| pair["least"][k].as_f64();
            let inside = near("at").is_some_and(|at| (from..=to).contains(&at));
            if inside && near("mm").is_some_and(|least| least < mm) {
                return Ok(false);
            }
            let mut over = Settings::over(from, to);
            over.node_visits = visits;
            let all: &[Option<Arc<Brep>>] = &solids;
            let found = stays_apart(ctx, solver, all, &contacts, &mut over, [a, b], mm);
            visits = over.node_visits;
            match found {
                Err(Stopped::Canceled) => Err(Canceled),
                found => Ok(found.unwrap_or(false)),
            }
        };
        out.gaps(pair, &at, proved)?;
    }
    Ok(out)
}

/// The key of a bound under the gap between two parts, of a pair and of each clear stretch of it.
const GAP: &str = "gapAtLeastMm";

impl Chosen {
    /// The bounds under the gap that the pair at `at` tells for each of its clear stretches, and for
    /// all of them together.
    fn gaps(
        &mut self,
        ours: &Value,
        at: &str,
        mut proved: impl FnMut([f64; 2], f64) -> Result<bool, Canceled>,
    ) -> Result<(), Canceled> {
        let empty = Vec::new();
        let list = |v: &Value| v["intervals"].as_array().cloned().unwrap_or_default();
        let theirs = self.said.pointer(at).map_or(empty, list);
        let mine = list(ours);
        if theirs.len() != mine.len() {
            return Ok(());
        }
        let mut hold = true;
        for (n, (their, my)) in theirs.iter().zip(&mine).enumerate() {
            let ends = |v: &Value| Some([v["from"].as_f64()?, v["to"].as_f64()?]);
            let (Some(say), Some(have), Some(over)) =
                (their[GAP].as_f64(), my[GAP].as_f64(), ends(my))
            else {
                continue;
            };
            if alike(&their[GAP], &my[GAP]) {
                continue;
            }
            // Two scans stop at bounds no further apart than this, however they cut up the way.
            let near = (say - have).abs() <= (1.0 - TIGHT) * say.max(have);
            let same = ["from", "to"].iter().all(|k| alike(&their[*k], &my[*k]));
            if near && same && (say <= have || proved(over, say)?) {
                self.put(format!("{at}/intervals/{n}/{GAP}"), &my[GAP]);
            } else {
                hold = false;
            }
        }
        // That of the pair is the least of them.
        let least = theirs.iter().filter_map(|v| v[GAP].as_f64());
        let whole = format!("{at}/{GAP}");
        let said = self.number(&whole);
        if hold
            && said.is_some()
            && said == least.reduce(f64::min)
            && !alike(&said.into(), &ours[GAP])
        {
            self.put(whole, &ours[GAP]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn two_cams_that_have_as_much_to_do_with_it_come_in_any_order() {
        let of = |all: &[(&str, f64)]| {
            let one = |(id, mm): &(&str, f64)| json!({ "joint": id, "cam": id, "offMm": mm });
            let cams: Vec<Value> = all.iter().map(one).collect();
            json!({ "problems": [{ "code": "path_off_target", "details": { "cams": cams } }] })
        };
        let ours = of(&[("x", 0.63), ("y", -1.3e-15), ("z", 4.4e-16)]);
        let read = |said: &[(&str, f64)]| {
            let c = proof(of(said), &ours);
            (alike(&c.said, &ours), c.at.len())
        };
        assert_eq!(read(&[("x", 0.63), ("z", 2e-15), ("y", 0.0)]), (true, 1));
        assert_eq!(read(&[("x", 0.63), ("y", 0.0), ("z", 0.0)]), (true, 0));
        // The most is told first, all of them are told, once, and each with its own share.
        for wrong in [
            &[("z", 0.0), ("x", 0.63), ("y", 0.0)][..],
            &[("x", 0.63), ("z", 0.0)],
            &[("x", 0.63), ("z", 0.0), ("z", 0.0)],
            &[("x", 0.63), ("z", 0.1), ("y", 0.0)],
            &[("y", 0.63), ("x", 0.0), ("z", 0.0)],
        ] {
            assert!(!read(wrong).0, "{wrong:?}");
        }
    }
}
