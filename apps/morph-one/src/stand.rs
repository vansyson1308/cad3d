//! How the seven bars stand where they are handed over: at rest as one mask has them, or stopped on
//! their way from one mask to the next, and the sample of the trace that has them so, if one does.

use lightdock::spec::sha256_hex;
use serde::{Deserialize, Serialize};

use crate::spec::pose;
use crate::trace::{self, MASK, MAX_SAMPLES, Source, Trace};

/// The side of a bar that is towards the reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Light,
    Dark,
    /// Neither: the bar stands on its edge.
    Edge,
}

impl Side {
    /// Of a bar that has turned by `degrees`, from 0 to 180.
    pub fn at(degrees: f64) -> Side {
        if degrees < 90.0 {
            Side::Light
        } else if degrees > 90.0 {
            Side::Dark
        } else {
            Side::Edge
        }
    }
}

/// The sample of a trace a stand is taken from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sample {
    pub trace: String,
    pub sha256: String,
    pub source: Source,
    /// The first is 1.
    pub sample: usize,
    /// What the firmware was sent.
    pub digit: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stand {
    /// The bars that are on, bit 0 being a.
    pub mask: u8,
    /// The mask before it. The bars that differ are the ones that turn.
    pub before: u8,
    /// How far these have turned, of 180 degrees.
    pub turn_degrees: f64,
    pub of: Option<Sample>,
}

impl Stand {
    /// At rest as `mask` has the bars.
    pub fn rest(mask: u8) -> Stand {
        Stand {
            mask,
            before: mask,
            turn_degrees: 180.0,
            of: None,
        }
    }

    /// As sample `n` of a trace has them, the ones that change from the sample before turned by
    /// `turn`.
    pub fn of(id: &str, sha256: &str, trace: &Trace, n: usize, turn: f64) -> Option<Stand> {
        let f = trace.frame(n)?;
        Some(Stand {
            mask: f.mask,
            before: f.before.unwrap_or(f.mask),
            turn_degrees: turn,
            of: Some(Sample {
                trace: id.into(),
                sha256: sha256.into(),
                source: trace.source,
                sample: n,
                digit: f.digit,
            }),
        })
    }

    /// Whether there is such a stand, and what it names as its sample could be one: the name of a
    /// trace is of its checksum, and nothing stands before its first sample. Which digit a sample is
    /// of, and who played it, only the trace itself tells, see [`Stand::taken_from`].
    pub fn sound(&self) -> bool {
        let named = |s: &Sample| {
            let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
            (1..=MAX_SAMPLES).contains(&s.sample)
                && (s.sample > 1 || self.before == self.mask)
                && s.digit <= 9
                && s.sha256.len() == 64
                && s.sha256.chars().all(hex)
                && s.trace == trace::name(&s.sha256)
        };
        self.mask <= MASK
            && self.before <= MASK
            && (0.0..=180.0).contains(&self.turn_degrees)
            && self.of.as_ref().is_none_or(named)
    }

    /// Whether it is just what the sample it names has the bars stand at, in the trace that `file` is.
    pub fn taken_from(&self, file: &[u8]) -> Result<(), String> {
        let Some(of) = &self.of else {
            return Err("tư thế không lấy từ trace nào".into());
        };
        let trace = trace::read(file).map_err(|e| format!("trace không đọc được: {e}"))?;
        let sum = sha256_hex(file);
        if of.sha256 != sum {
            return Err(format!(
                "tư thế lấy từ trace {}, tệp này là {sum}",
                of.sha256
            ));
        }
        let due = Stand::of(&of.trace, &sum, &trace, of.sample, self.turn_degrees);
        match due {
            Some(due) if due == *self => Ok(()),
            Some(Stand {
                mask,
                before,
                of: Some(due),
                ..
            }) => Err(format!(
                "mẫu {} của trace là số {}, mặt nạ {mask} sau {before}, của {}",
                due.sample,
                due.digit,
                due.source.label()
            )),
            _ => Err(format!("trace không có mẫu {}", of.sample)),
        }
    }

    /// The angle of every bar, in degrees.
    pub fn angles(&self) -> [f64; 7] {
        pose(self.before, self.mask, self.turn_degrees)
    }

    /// Whether bar `k` is on.
    pub fn on(&self, k: usize) -> bool {
        self.mask >> k & 1 == 1
    }

    /// The stand in a file's name, its angle to a thousandth: the manifest has it whole.
    pub fn tag(&self) -> String {
        if self.before == self.mask || self.turn_degrees == 180.0 {
            format!("mask{}", self.mask)
        } else {
            let turn = (self.turn_degrees * 1e3).round() / 1e3;
            format!("mask{}-{}_{turn}deg", self.before, self.mask)
        }
    }
}
