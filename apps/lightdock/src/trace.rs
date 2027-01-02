//! `hsa.light-trace` version 1: what a simulated board did with a run of light readings, sample by
//! sample. This program only reads traces. It plays back exactly the outputs a trace holds, and
//! never works them out from the samples. The contract, its schema and its golden files are in
//! `tests/contracts/light-trace-v1`.

use serde::{Deserialize, Serialize};

use crate::spec::sha256_hex;

pub const SCHEMA: &str = "hsa.light-trace";
pub const VERSION: u64 = 1;
/// The largest file taken.
pub const MAX_BYTES: usize = 64 * 1024;
/// The most samples of one trace.
pub const MAX_SAMPLES: usize = 24;
/// The scale the readings are on, by agreement. It is not the converter's own.
pub const SCALE: (u8, u8) = (0, 100);
pub const BOARD: &str = "arduino-nano";
pub const SIGNAL: &str = "PB5";
pub const INPUT: &str = "ADC0";
pub const TIMEBASE: &str = "sample-index";

/// Where a trace says it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub enum Source {
    /// Written by hand to try things with. No firmware made it.
    #[serde(rename = "fixture")]
    Fixture,
    /// A run of real firmware in the simulator of Mạch Lab.
    #[serde(rename = "labwired-wasm")]
    LabwiredWasm,
}

/// Read from a word and nothing else: by itself an enum is also read from `{"fixture": null}`.
impl TryFrom<String> for Source {
    type Error = String;

    fn try_from(word: String) -> Result<Source, String> {
        match word.as_str() {
            "fixture" => Ok(Source::Fixture),
            "labwired-wasm" => Ok(Source::LabwiredWasm),
            _ => Err(format!("unknown source {word:?}")),
        }
    }
}

impl Source {
    /// What must be shown wherever a trace of this source is.
    pub fn label(self) -> &'static str {
        match self {
            Source::Fixture => "Dữ liệu thử",
            Source::LabwiredWasm => "Phát lại mô phỏng firmware",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trace {
    pub schema: String,
    pub version: u64,
    pub source: Source,
    pub board: String,
    pub signal: String,
    pub input: String,
    pub timebase: String,
    pub engine_sha256: String,
    pub elf_sha256: String,
    pub board_sha256: String,
    /// The LED goes on below this reading.
    pub on_below: u8,
    /// And off at this one or above. Between the two it stays as it was.
    pub off_at_or_above: u8,
    /// The output before the first sample.
    pub initial: u8,
    pub samples: Vec<u8>,
    pub outputs: Vec<u8>,
}

/// Why a file is no trace of this version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejected {
    pub code: &'static str,
    pub message: String,
}

impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Rejected {}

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
        Err(e) => return no("traceValue", format!("Sai hợp đồng light-trace/v1: {e}.")),
    };
    let fixed = [
        ("board", &t.board, BOARD),
        ("signal", &t.signal, SIGNAL),
        ("input", &t.input, INPUT),
        ("timebase", &t.timebase, TIMEBASE),
    ];
    for (name, is, want) in fixed {
        if is != want {
            return no(
                "traceValue",
                format!("“{name}” là \"{is}\", cần \"{want}\"."),
            );
        }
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
    let (lo, hi) = SCALE;
    if t.on_below > hi || t.off_at_or_above > hi || t.on_below > t.off_at_or_above {
        return no(
            "traceValue",
            format!("Ngưỡng phải nằm trong {lo}..{hi} và onBelow ≤ offAtOrAbove."),
        );
    }
    if t.initial != 0 {
        return no("traceValue", "“initial” phải là 0.");
    }
    let n = t.samples.len();
    if n != t.outputs.len() || !(1..=MAX_SAMPLES).contains(&n) {
        return no(
            "traceLength",
            format!(
                "Có {n} mẫu và {} đầu ra, cần cùng số lượng từ 1 tới {MAX_SAMPLES}.",
                t.outputs.len()
            ),
        );
    }
    if let Some(k) = t.samples.iter().position(|s| *s > hi) {
        let m = format!("Mẫu {} là {}, ngoài {lo}..{hi}.", k + 1, t.samples[k]);
        return no("traceValue", m);
    }
    if let Some(k) = t.outputs.iter().position(|o| *o > 1) {
        let m = format!("Đầu ra {} là {}, chỉ nhận 0 hoặc 1.", k + 1, t.outputs[k]);
        return no("traceValue", m);
    }
    Ok(t)
}

/// The id of a trace here: a code of its file's bytes, so the same file is the same trace.
pub fn id(bytes: &[u8]) -> String {
    format!("t-{}", &sha256_hex(bytes)[..16])
}

/// One sample as it is shown: numbers from 1, and never a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub sample: usize,
    pub of: usize,
    /// The light reading, on the agreed scale.
    pub input: u8,
    /// PB5, as the trace has it.
    pub output: u8,
    pub on: bool,
    /// Whether the output is another than before this sample.
    pub changed: bool,
}

impl Trace {
    /// Sample `n`, the first being 1.
    pub fn frame(&self, n: usize) -> Option<Frame> {
        let k = n.checked_sub(1)?;
        let (input, output) = (*self.samples.get(k)?, *self.outputs.get(k)?);
        let before = match k {
            0 => self.initial,
            k => self.outputs[k - 1],
        };
        Some(Frame {
            sample: n,
            of: self.samples.len(),
            input,
            output,
            on: output == 1,
            changed: output != before,
        })
    }

    pub fn frames(&self) -> Vec<Frame> {
        (1..=self.samples.len())
            .filter_map(|n| self.frame(n))
            .collect()
    }

    /// How many times the output changed, the one from before the first sample counted.
    pub fn changes(&self) -> usize {
        self.frames().iter().filter(|f| f.changed).count()
    }

    /// The samples, by number, where the outputs are not what the two thresholds alone would
    /// give. It is only told: what is played back is always what the trace holds.
    pub fn unlike_thresholds(&self) -> Vec<usize> {
        let mut on = self.initial == 1;
        let mut out = Vec::new();
        for f in self.frames() {
            if f.input < self.on_below {
                on = true;
            } else if f.input >= self.off_at_or_above {
                on = false;
            }
            if on != f.on {
                out.push(f.sample);
            }
        }
        out
    }
}

/// Two traces side by side.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compared {
    pub changes: [usize; 2],
    /// The samples, by number, at which the two outputs differ.
    pub differ: Vec<usize>,
}

/// Compares two traces of the very same readings. Of different ones nothing can be said, and
/// nothing is.
pub fn compare(a: &Trace, b: &Trace) -> Result<Compared, Rejected> {
    if a.samples != b.samples {
        return no(
            "differentSamples",
            "Hai trace có chuỗi mẫu khác nhau nên không so trực tiếp được.",
        );
    }
    let both = a.outputs.iter().zip(&b.outputs).enumerate();
    Ok(Compared {
        changes: [a.changes(), b.changes()],
        differ: both
            .filter(|(_, (x, y))| x != y)
            .map(|(k, _)| k + 1)
            .collect(),
    })
}
