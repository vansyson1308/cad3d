//! `hsa.segment-trace` version 1: the seven segment pins of a simulated board after each digit it
//! was sent. This program only reads traces. It turns the bars by exactly the masks a trace holds,
//! and never works a mask out from a digit. The contract, its schema and its test files are in
//! `tests/contracts/segment-trace-v1`.

use lightdock::spec::sha256_hex;
use serde::{Deserialize, Serialize};

pub use lightdock::trace::{Rejected, Source};

pub const SCHEMA: &str = "hsa.segment-trace";
pub const VERSION: u64 = 1;
/// The largest file taken.
pub const MAX_BYTES: usize = 64 * 1024;
/// The most samples of one trace.
pub const MAX_SAMPLES: usize = 24;
pub const BOARD: &str = "arduino-nano";
pub const TIMEBASE: &str = "sample-index";
/// The segments in the order of the bits of a mask, the lowest first.
pub const ORDER: &str = "abcdefg";
/// The pin that drives each segment, in the same order.
pub const PINS: [&str; 7] = ["PD2", "PD3", "PD4", "PD5", "PD6", "PD7", "PB0"];
/// The most a mask can be: all seven segments on.
pub const MASK: u8 = 0x7f;

/// The masks these digits usually have on such a display. They are only held against a trace, to
/// say where it shows something else.
const USUAL: [u8; 10] = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trace {
    pub schema: String,
    pub version: u64,
    pub source: Source,
    pub board: String,
    pub timebase: String,
    pub order: String,
    pub pins: Vec<String>,
    pub active_high: bool,
    pub engine_sha256: String,
    pub elf_sha256: String,
    pub board_sha256: String,
    /// What the firmware was sent.
    pub digits: Vec<u8>,
    /// What its seven pins then stood at.
    pub masks: Vec<u8>,
}

fn no<T>(code: &'static str, message: impl Into<String>) -> Result<T, Rejected> {
    Err(Rejected {
        code,
        message: message.into(),
    })
}

/// Reads a trace from the bytes of its file, holding it to every word of the contract. Nothing is
/// put right on the way.
pub fn read(bytes: &[u8]) -> Result<Trace, Rejected> {
    if bytes.len() > MAX_BYTES {
        return no(
            "traceTooLarge",
            format!("Tệp dài {} byte, tối đa {MAX_BYTES}.", bytes.len()),
        );
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return no("traceMalformed", "Tệp không phải UTF-8.");
    };
    let any: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return no("traceMalformed", format!("Không đọc được JSON: {e}.")),
    };
    // Said first, so that a file of a later version is not told off for its fields.
    if any["schema"] != SCHEMA {
        return no(
            "traceSchema",
            format!("“schema” là {}, cần \"{SCHEMA}\".", any["schema"]),
        );
    }
    if any["version"].as_u64() != Some(VERSION) {
        return no(
            "traceVersion",
            format!("Phiên bản {} chưa đọc được, cần {VERSION}.", any["version"]),
        );
    }
    let t: Trace = match serde_json::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            return no("traceValue", format!("Sai hợp đồng segment-trace/v1: {e}."));
        }
    };
    let fixed = [
        ("board", &t.board, BOARD),
        ("timebase", &t.timebase, TIMEBASE),
        ("order", &t.order, ORDER),
    ];
    for (name, is, want) in fixed {
        if is != want {
            return no(
                "traceValue",
                format!("“{name}” là \"{is}\", cần \"{want}\"."),
            );
        }
    }
    if t.pins != PINS {
        let m = format!("“pins” là {}, cần {}.", t.pins.join(", "), PINS.join(", "));
        return no("traceValue", m);
    }
    if !t.active_high {
        return no("traceValue", "“activeHigh” phải là true.");
    }
    for (name, hash) in [
        ("engineSha256", &t.engine_sha256),
        ("elfSha256", &t.elf_sha256),
        ("boardSha256", &t.board_sha256),
    ] {
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        if hash.len() != 64 || !hash.bytes().all(hex) {
            return no(
                "traceHash",
                format!("“{name}” phải là 64 ký tự hex chữ thường."),
            );
        }
    }
    let n = t.digits.len();
    if n != t.masks.len() || !(1..=MAX_SAMPLES).contains(&n) {
        return no(
            "traceLength",
            format!(
                "Có {n} chữ số và {} mặt nạ, cần cùng số lượng từ 1 tới {MAX_SAMPLES}.",
                t.masks.len()
            ),
        );
    }
    if let Some(k) = t.digits.iter().position(|d| *d > 9) {
        let m = format!("Chữ số {} là {}, ngoài 0..9.", k + 1, t.digits[k]);
        return no("traceValue", m);
    }
    if let Some(k) = t.masks.iter().position(|m| *m > MASK) {
        let m = format!("Mặt nạ {} là {}, ngoài 0..{MASK}.", k + 1, t.masks[k]);
        return no("traceValue", m);
    }
    Ok(t)
}

/// The id of a trace here: a code of its file's bytes, so the same file is the same trace.
pub fn id(bytes: &[u8]) -> String {
    name(&sha256_hex(bytes))
}

/// The id of the trace whose file has this checksum.
pub fn name(sha256: &str) -> String {
    format!("s-{}", &sha256[..16])
}

/// Which segments of `mask` are on, a to g.
pub fn segments(mask: u8) -> [bool; 7] {
    std::array::from_fn(|k| mask >> k & 1 == 1)
}

/// The names of the segments of `mask` that are on, a to g.
pub fn names(mask: u8) -> String {
    let on = ORDER.chars().zip(segments(mask)).filter(|s| s.1);
    on.map(|s| s.0).collect()
}

/// The mask that `digit` usually has, only to be held against what a trace has.
pub fn usual(digit: u8) -> Option<u8> {
    USUAL.get(usize::from(digit)).copied()
}

/// One sample as it is shown: numbers from 1, and never a time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub sample: usize,
    pub of: usize,
    /// What the firmware was sent.
    pub digit: u8,
    /// Its pins, as the trace has them.
    pub mask: u8,
    /// Whether the mask is the one this digit usually has.
    pub as_usual: bool,
    /// The mask of the sample before. Before the first nothing is known.
    pub before: Option<u8>,
    /// The segments that are other than in the sample before, a to g.
    pub changed: String,
}

impl Trace {
    /// Sample `n`, the first being 1.
    pub fn frame(&self, n: usize) -> Option<Frame> {
        let k = n.checked_sub(1)?;
        let (digit, mask) = (*self.digits.get(k)?, *self.masks.get(k)?);
        let before = k.checked_sub(1).map(|b| self.masks[b]);
        Some(Frame {
            sample: n,
            of: self.masks.len(),
            digit,
            mask,
            as_usual: usual(digit) == Some(mask),
            before,
            changed: before.map_or_else(String::new, |b| names(b ^ mask)),
        })
    }

    pub fn frames(&self) -> Vec<Frame> {
        (1..=self.masks.len())
            .filter_map(|n| self.frame(n))
            .collect()
    }

    /// The samples, by number, whose mask is not the one their digit usually has. It is only told:
    /// what is shown is always what the trace holds.
    pub fn unlike_digits(&self) -> Vec<usize> {
        let odd = self.frames().into_iter().filter(|f| !f.as_usual);
        odd.map(|f| f.sample).collect()
    }
}
