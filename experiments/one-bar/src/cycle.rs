//! `morph-cycle-lab/v1`: which turns were asked for, step by step, and what was seen of them, if
//! anyone looked. Test data, outside production. What is wanted and what is observed never share a
//! field, and nothing is called observed without a source that measures by itself.

use morph_one::spec::SEGMENTS;
use morph_one::trace::{self, MASK, MAX_SAMPLES, Trace};
use serde::{Deserialize, Serialize};

pub const SCHEMA: &str = "morph-cycle-lab/v1";
/// The largest file taken.
pub const MAX_BYTES: usize = 1024 * 1024;
pub const MAX_STEPS: usize = 180;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cycle {
    pub schema: String,
    /// Always false: a reader refuses anything else.
    pub production: bool,
    pub note: String,
    pub sessions: Vec<Session>,
}

/// Which way a bar turns when it is to show its other side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    /// From 0 up to 180 when it goes off, and back down when it comes on.
    ThereAndBack,
    /// Always on the same way: 0, 180, 360 and so on.
    Onward,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Session {
    pub id: String,
    /// The original trace the masks were taken from, by the SHA-256 of its bytes.
    pub trace: Option<From>,
    pub digits: Vec<u8>,
    pub masks: Vec<u8>,
    /// The bars in the order of the bits of a mask, and of every list of seven angles.
    pub positions: Vec<String>,
    pub direction: Direction,
    /// How many steps one half turn is cut into.
    pub steps: usize,
    /// For each sample but the first, its steps from 0 to `steps`, in order.
    pub states: Vec<State>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct From {
    pub schema: String,
    pub version: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct State {
    /// The sample the bars are on their way to. The first sample is 1 and has no way to it.
    pub sample: usize,
    pub step: usize,
    /// Where the bars were asked to be. Says nothing of where they are.
    pub wanted_degrees: [f64; 7],
    /// What was seen, by a source of its own. None is what it is until someone measures.
    pub observed: Option<Observed>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Observed {
    /// None for a bar the source did not see.
    pub degrees: [Option<f64>; 7],
    /// How far the true angle may lie from it, either way.
    pub spread_degrees: f64,
    pub source: Source,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub kind: Kind,
    /// The instrument, the part it looked at, and when.
    pub with: String,
    pub part: String,
    pub at: String,
}

/// What can see a bar without being told where it was sent. A command, a pin, a mask, a step
/// counter and a simulation cannot, and there is no word for them here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    AngleSensor,
    Camera,
    MeasuredByHand,
}

/// Why a file is not taken: a code for a program, and a sentence.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Rejected {
    pub code: &'static str,
    pub message: String,
}

fn no<T>(code: &'static str, message: impl Into<String>) -> Result<T, Rejected> {
    Err(Rejected {
        code,
        message: message.into(),
    })
}

/// The angles at rest of each sample, one after another.
fn rests(masks: &[u8], direction: Direction) -> Vec<[f64; 7]> {
    let mut out: Vec<[f64; 7]> = Vec::new();
    for m in masks {
        let side = trace::segments(*m).map(|on| if on { 0.0 } else { 180.0 });
        let next = match (out.last(), direction) {
            (Some(was), Direction::Onward) => std::array::from_fn(|k| {
                let turned = was[k] % 360.0 != side[k];
                was[k] + if turned { 180.0 } else { 0.0 }
            }),
            _ => side,
        };
        out.push(next);
    }
    out
}

/// The session `t` asks for, cut into `steps` even steps. Nothing in it is observed.
pub fn wanted(t: &Trace, sha256: &str, direction: Direction, steps: usize) -> Session {
    let rests = rests(&t.masks, direction);
    let mut states = Vec::new();
    for (k, two) in rests.windows(2).enumerate() {
        for step in 0..=steps {
            let part = step as f64 / steps as f64;
            let angle = |i: usize| two[0][i] + (two[1][i] - two[0][i]) * part;
            states.push(State {
                sample: k + 2,
                step,
                wanted_degrees: if step == steps {
                    two[1]
                } else {
                    std::array::from_fn(angle)
                },
                observed: None,
            });
        }
    }
    Session {
        id: "1".into(),
        trace: Some(From {
            schema: trace::SCHEMA.into(),
            version: trace::VERSION,
            sha256: sha256.into(),
        }),
        digits: t.digits.clone(),
        masks: t.masks.clone(),
        positions: SEGMENTS.map(String::from).to_vec(),
        direction,
        steps,
        states,
    }
}

/// Reads a cycle, or says what it breaks.
pub fn read(bytes: &[u8]) -> Result<Cycle, Rejected> {
    if bytes.len() > MAX_BYTES {
        let m = format!("Tệp dài {} byte, tối đa {MAX_BYTES}.", bytes.len());
        return no("cycleTooLarge", m);
    }
    let any: serde_json::Value = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(e) => return no("cycleMalformed", format!("Không đọc được JSON: {e}.")),
    };
    if any["schema"] != SCHEMA {
        let m = format!("“schema” là {}, cần \"{SCHEMA}\".", any["schema"]);
        return no("cycleSchema", m);
    }
    if any["production"] != false {
        return no(
            "cycleProduction",
            "“production” phải là false: đây là dữ liệu thử.",
        );
    }
    let c: Cycle = match serde_json::from_slice(bytes) {
        Ok(c) => c,
        Err(e) => return no("cycleValue", format!("Sai hợp đồng {SCHEMA}: {e}.")),
    };
    if c.sessions.is_empty() {
        return no("cycleLength", "Cần ít nhất một phiên.");
    }
    for s in &c.sessions {
        if let Err(r) = held(s) {
            return no(r.code, format!("Phiên “{}”: {}", s.id, r.message));
        }
    }
    let mut ids: Vec<&str> = c.sessions.iter().map(|s| s.id.as_str()).collect();
    ids.sort_unstable();
    if ids.windows(2).any(|w| w[0] == w[1]) {
        return no("cycleValue", "Có hai phiên trùng “id”.");
    }
    Ok(c)
}

fn held(s: &Session) -> Result<(), Rejected> {
    let n = s.masks.len();
    if n != s.digits.len() || !(2..=MAX_SAMPLES).contains(&n) {
        let m = format!("cần cùng số chữ số và mặt nạ, từ 2 tới {MAX_SAMPLES}.");
        return no("cycleLength", m);
    }
    if s.digits.iter().any(|d| *d > 9) || s.masks.iter().any(|m| *m > MASK) {
        return no(
            "cycleValue",
            format!("chữ số từ 0 tới 9, mặt nạ từ 0 tới {MASK}."),
        );
    }
    if s.positions != SEGMENTS {
        return no("cycleValue", "“positions” phải là a, b, c, d, e, f, g.");
    }
    if !(1..=MAX_STEPS).contains(&s.steps) {
        return no("cycleValue", format!("“steps” từ 1 tới {MAX_STEPS}."));
    }
    if let Some(t) = &s.trace {
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        let named = t.schema == trace::SCHEMA && t.version == trace::VERSION;
        if !named || t.sha256.len() != 64 || !t.sha256.bytes().all(hex) {
            let m = "“trace” phải ghi hsa.segment-trace, phiên bản 1 và 64 ký tự hex chữ thường.";
            return no("cycleTrace", m);
        }
    }
    let want = (n - 1) * (s.steps + 1);
    if s.states.len() != want {
        let m = format!("có {} trạng thái, cần {want}.", s.states.len());
        return no("cycleLength", m);
    }
    let rests = rests(&s.masks, s.direction);
    for (k, states) in s.states.chunks(s.steps + 1).enumerate() {
        let (from, to) = (rests[k], rests[k + 1]);
        for (step, state) in states.iter().enumerate() {
            let here = format!("mẫu {}, bước {step}", k + 2);
            if (state.sample, state.step) != (k + 2, step) {
                return no("cycleOrder", format!("cần {here} ở đây."));
            }
            for i in 0..7 {
                let is = state.wanted_degrees[i];
                let before = if step == 0 {
                    from[i]
                } else {
                    states[step - 1].wanted_degrees[i]
                };
                let on_the_way = if to[i] >= from[i] {
                    (before..=to[i]).contains(&is)
                } else {
                    (to[i]..=before).contains(&is)
                };
                let at_rest = match step {
                    0 => is == from[i],
                    _ if step == s.steps => is == to[i],
                    _ => true,
                };
                if !(on_the_way && at_rest) {
                    let m = format!(
                        "{here}: thanh {} được yêu cầu ở {is}°, không khớp mặt nạ và chiều lật.",
                        SEGMENTS[i]
                    );
                    return no("cycleWanted", m);
                }
            }
            if let Some(o) = &state.observed {
                let said = [&o.source.with, &o.source.part, &o.source.at];
                let sound = o.spread_degrees.is_finite()
                    && o.spread_degrees > 0.0
                    && o.degrees.iter().flatten().all(|d| d.is_finite())
                    && o.degrees.iter().any(Option::is_some)
                    && said.iter().all(|w| !w.trim().is_empty());
                if !sound {
                    let m = format!(
                        "{here}: quan sát phải có góc, sai số lớn hơn 0, dụng cụ, chi tiết và thời điểm đo."
                    );
                    return no("cycleObserved", m);
                }
            }
        }
    }
    Ok(())
}

/// What became of the half turns asked of one bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    pub wanted: usize,
    /// Seen within [`NEAR`] of the angle asked for, whatever the source's spread.
    pub seen_there: usize,
    pub seen_elsewhere: usize,
    /// Looked at by a source too coarse to say which.
    pub cannot_tell: usize,
    /// Nobody looked. Not a success and not a failure.
    pub not_observed: usize,
}

/// How near an angle must be to the one asked for, in degrees. An illustration: no real stop has a
/// tolerance yet.
pub const NEAR: f64 = 1.0;

/// Counts the half turns asked of bar `k`, by what was seen at the end of each.
pub fn tally(s: &Session, k: usize) -> Tally {
    let mut out = Tally::default();
    for states in s.states.chunks(s.steps + 1) {
        let (Some(first), Some(last)) = (states.first(), states.last()) else {
            continue;
        };
        let to = last.wanted_degrees[k];
        if first.wanted_degrees[k] == to {
            continue;
        }
        out.wanted += 1;
        let seen = last.observed.as_ref();
        let Some((is, spread)) = seen.and_then(|o| Some((o.degrees[k]?, o.spread_degrees))) else {
            out.not_observed += 1;
            continue;
        };
        let off = (is - to).abs();
        if off + spread <= NEAR {
            out.seen_there += 1;
        } else if off - spread > NEAR {
            out.seen_elsewhere += 1;
        } else {
            out.cannot_tell += 1;
        }
    }
    out
}
