//! What can be said of a package, as JSON whose fields and codes stay the same, for a program that
//! must not go by the words. The words are for people and may change.
//!
//! The geometry of a package and the trace a digit was taken from are two questions with an answer
//! each. A trace that nobody gave, or that could not be held against anything, is no pass.

use serde::Serialize;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::model::sha256_hex;
use crate::package;

pub const SCHEMA: &str = "cad3d.verify/v1";

/// What no check of a package looks at, whatever comes of it.
const NOT_CHECKED: [&str; 3] = ["mechanism", "observed-faces", "author"];

/// Every code a [`Problem`] has beside those of `parametric`, and when it is given.
pub const CODES: [(&str, &str); 5] = [
    ("unreadable", "the file cannot be read"),
    (
        "kind_unknown",
        "it is no ZIP with a manifest of a kind this program knows",
    ),
    (
        "package_invalid",
        "a package of a plate, a LightDock or a digit fails its own check, see the message",
    ),
    (
        "trace_refused",
        "the digit does not stand as the given trace says at the sample it names",
    ),
    (
        "trace_not_supported",
        "a trace was given with a package that names none",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Verdict {
    Pass,
    Fail,
    /// What was looked at holds, and something the package claims was not looked at.
    Incomplete,
}

impl Verdict {
    /// What the program ends with.
    pub fn exit(self) -> u8 {
        match self {
            Verdict::Pass => 0,
            Verdict::Fail => 1,
            Verdict::Incomplete => 3,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct Problem {
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    message: String,
}

fn problem(code: &'static str, message: String) -> Problem {
    Problem {
        code,
        file: None,
        message,
    }
}

/// What a package holds, as far as it was held to its own model.
struct Held {
    project: String,
    revision: String,
    revision_name: String,
    content_hash: String,
    kernel: Value,
    read_back: Value,
    /// Only of a declared model.
    parts: Value,
    stand: Option<morph_one::stand::Stand>,
}

fn kernel(version: &str, source: &str) -> Value {
    json!({ "name": "springrep", "version": version, "source": source })
}

/// Each STEP file by what it holds, as it was read back.
fn read_back(all: &[(String, lightdock::step::ReadBack)]) -> Value {
    all.iter()
        .map(|(holds, r)| {
            json!({ "holds": holds, "solids": r.solids, "largestDeviationMm": r.largest_deviation_mm })
        })
        .collect()
}

fn held(kind: &str, bytes: &[u8], ctx: &Ctx) -> Result<Held, Vec<Problem>> {
    let old = |why: Vec<String>| -> Vec<Problem> {
        why.into_iter()
            .map(|m| problem("package_invalid", m))
            .collect()
    };
    Ok(match kind {
        "lightdock" => {
            let o = lightdock::package::verify(bytes, ctx).map_err(old)?;
            let m = o.manifest;
            Held {
                project: m.project,
                revision: m.revision,
                revision_name: m.revision_name,
                content_hash: m.content_hash,
                kernel: kernel(&m.kernel_version, &m.kernel_source),
                read_back: read_back(&o.read_back),
                parts: Value::Null,
                stand: None,
            }
        }
        "digit" => {
            let o = morph_one::package::verify(bytes, ctx).map_err(old)?;
            let m = o.manifest;
            Held {
                project: m.project,
                revision: m.revision,
                revision_name: m.revision_name,
                content_hash: m.content_hash,
                kernel: kernel(&m.kernel_version, &m.kernel_source),
                read_back: read_back(&o.read_back),
                parts: Value::Null,
                stand: Some(m.stand),
            }
        }
        "parametric" => {
            let o = parametric::package::verify(bytes, ctx).map_err(|why| match why {
                parametric::package::Refused::Canceled => {
                    vec![problem("package_invalid", "Đã dừng.".into())]
                }
                parametric::package::Refused::Faults(all) => all
                    .into_iter()
                    .map(|f| Problem {
                        code: f.code,
                        file: f.file,
                        message: f.message,
                    })
                    .collect(),
            })?;
            let m = o.manifest;
            let e = &o.examined;
            Held {
                project: m.project,
                revision: m.revision,
                revision_name: m.revision_name,
                content_hash: m.content_hash,
                kernel: kernel(&m.kernel_version, &m.kernel_source),
                read_back: read_back(&o.read_back),
                parts: json!({
                    "definitions": e.parts.len(),
                    "solids": e.placed().len(),
                    "bom": e.bom(),
                    "stillAssembly": true,
                }),
                stand: None,
            }
        }
        _ => {
            let o = package::verify(bytes, ctx).map_err(old)?;
            let (m, s) = (o.manifest, json!("plate"));
            Held {
                project: m.project,
                revision: m.revision.id,
                revision_name: m.revision.name,
                content_hash: m.revision.content_hash,
                kernel: kernel(&m.kernel.version, &m.kernel.source),
                read_back: json!([{ "holds": s, "solids": m.step.solids, "largestDeviationMm": m.step.largest_deviation_mm }]),
                parts: Value::Null,
                stand: None,
            }
        }
    })
}

/// The kind of package `bytes` say they are.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    match lightdock::archive::format(bytes)?.as_str() {
        package::FORMAT => Some("plate"),
        lightdock::package::FORMAT => Some("lightdock"),
        morph_one::package::FORMAT => Some("digit"),
        parametric::package::FORMAT => Some("parametric"),
        _ => None,
    }
}

/// Holds the package `bytes` to its own model, and a digit also to the `trace` it names.
pub fn verdict(bytes: &[u8], trace: Option<&[u8]>, ctx: &Ctx) -> (Verdict, Value) {
    let kind = kind(bytes);
    let mut problems = Vec::new();
    let found = match kind {
        None => {
            let m = "Tệp không phải gói mà chương trình này biết.".into();
            problems.push(problem("kind_unknown", m));
            None
        }
        Some(k) => held(k, bytes, ctx).map_err(|why| problems.extend(why)).ok(),
    };
    let stand = found.as_ref().and_then(|h| h.stand.as_ref());
    let named = stand.and_then(|s| s.of.as_ref());
    let mut trace_verified = None;
    let state = match (&found, kind, trace) {
        (None, _, _) => "not-checked",
        (Some(_), Some("digit"), None) if named.is_none() => "none-named",
        (Some(_), Some("digit"), None) => "missing",
        (Some(_), Some("digit"), Some(t)) => {
            let taken = stand.map_or(Ok(()), |s| s.taken_from(t));
            trace_verified = Some(taken.is_ok());
            match taken {
                Ok(()) => "verified",
                Err(why) => {
                    let m = format!("manifest.json không khớp tệp trace: {why}.");
                    problems.push(problem("trace_refused", m));
                    "refused"
                }
            }
        }
        (Some(_), _, given) => {
            if given.is_some() {
                let m = "Chỉ gói MORPH ONE soát được cùng tệp trace.".into();
                problems.push(problem("trace_not_supported", m));
            }
            "not-supported"
        }
    };
    let open = state == "missing" || (trace.is_some() && trace_verified.is_none());
    let verdict = if found.is_none() || trace_verified == Some(false) {
        Verdict::Fail
    } else if open {
        Verdict::Incomplete
    } else {
        Verdict::Pass
    };
    let file = |b: &[u8]| json!({ "bytes": b.len(), "sha256": sha256_hex(b) });
    let mut out = json!({
        "schema": SCHEMA,
        "verdict": verdict,
        "exitCode": verdict.exit(),
        "kind": kind,
        "geometryVerified": found.is_some(),
        "traceVerified": trace_verified,
        "traceState": state,
        "problems": problems,
        "notChecked": NOT_CHECKED,
        "package": file(bytes),
        "trace": trace.map(file),
        "program": { "name": "plate-studio", "version": env!("CARGO_PKG_VERSION"), "kernel": kernel(springrep::VERSION, springrep::SOURCE) },
        "holds": null,
    });
    if let Some(h) = found {
        out["holds"] = json!({
            "project": h.project,
            "revision": h.revision,
            "revisionName": h.revision_name,
            "contentHash": h.content_hash,
            "kernel": h.kernel,
            "stepReadBack": h.read_back,
            "parts": h.parts,
            "traceSha256": h.stand.and_then(|s| s.of).map(|of| of.sha256),
        });
    }
    (verdict, out)
}

/// The same shape of a file that cannot be read at all: nothing is known of the package.
pub fn unread(why: &str) -> Value {
    json!({
        "schema": SCHEMA,
        "verdict": null,
        "exitCode": 2,
        "kind": null,
        "geometryVerified": null,
        "traceVerified": null,
        "traceState": "not-checked",
        "problems": [problem("unreadable", why.into())],
        "notChecked": NOT_CHECKED,
        "package": null,
        "trace": null,
        "program": { "name": "plate-studio", "version": env!("CARGO_PKG_VERSION"), "kernel": kernel(springrep::VERSION, springrep::SOURCE) },
        "holds": null,
    })
}
