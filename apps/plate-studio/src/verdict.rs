//! What can be said of a package, as JSON whose fields and codes stay the same, for a program that
//! must not go by the words. The words are for people and may change.
//!
//! The geometry of a package and the trace a digit was taken from are two questions with an answer
//! each. A trace that nobody gave, or that could not be held against anything, is no pass.

use parametric::journey;
use parametric::package::Refused;
use parametric::record;
use parametric::scope;
use parametric::sweep::Swept;
use serde::Serialize;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

use crate::model::sha256_hex;
use crate::package;

pub const SCHEMA: &str = "cad3d.verify/v1";

/// What is told where a package has its findings in other words than this version.
const OTHER_WORDS: &str = "Câu chữ ở các chỗ này khác bản đang kiểm; số, chỗ, mã và trạng thái thì khớp. Không kết luận nào ở đây dựa vào câu chữ: hãy đọc số.";

/// What is said where a package tells another of several angles, or another bound, than is told here.
const OTHER_CHOICES: &str = "Ở các chỗ này gói chọn một góc hoặc một cận khác bản đang kiểm, và lựa chọn đó cũng đúng: khớp đã được giải lại, khe hở đã được đo lại hoặc chứng minh lại đúng ở đó. Máy có thư viện toán khác thường chọn khác nhau như vậy; kết luận không đổi.";

/// What no check of a package looks at, whatever comes of it.
const NOT_CHECKED: [&str; 3] = ["mechanism", "observed-faces", "author"];

/// Every code a [`Problem`] has beside those of `parametric`, and when it is given.
pub const CODES: [(&str, &str); 7] = [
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
    (
        "diagnostic_only",
        "a motion written down to find what is wrong with it: nobody approved it",
    ),
    (
        "path_not_proven",
        "the scan in a package of a motion leaves some of the driver's way unproved",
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
    /// Only of a package of a motion.
    motion: Option<Motion>,
    /// Who gave its figures, in short: of a declared model or a motion that tells it.
    sources: Option<Value>,
}

/// What a package of a motion says of the way, as it was found again here.
struct Motion {
    told: Value,
    /// Whether the solids were shown to keep clear, or to touch only where they may, all the way.
    clean: bool,
    /// Why it is no pass though everything in it is as it says.
    short: Option<Problem>,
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

fn told(why: Refused) -> Vec<Problem> {
    match why {
        Refused::Canceled => vec![problem("package_invalid", "Đã dừng.".into())],
        Refused::Faults(all) => all
            .into_iter()
            .map(|f| Problem {
                code: f.code,
                file: f.file,
                message: f.message,
            })
            .collect(),
    }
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
                motion: None,
                sources: None,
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
                motion: None,
                sources: None,
            }
        }
        "motion" => {
            let o = journey::verify(bytes, ctx).map_err(told)?;
            let path = o.path();
            let m = o.manifest;
            let scan = o.swept.as_ref();
            // The scan made here may have had more time than the one in the package, whose conclusion
            // is that of what it holds. It is a pass only where both show the whole way.
            let clean = o.conclusion.passes() && scan.is_some_and(Swept::is_clean);
            let here = scan.map_or_else(|| o.conclusion.clone(), Swept::conclusion);
            let short = if m.approval.is_none() {
                let m = "Đây là dữ liệu chẩn đoán của nội dung chưa duyệt, không phải hồ sơ đạt.";
                Some(problem("diagnostic_only", m.into()))
            } else if clean {
                None
            } else {
                let open = o.conclusion.0.iter().chain(&here.0);
                let mut codes: Vec<&str> = open.flat_map(|l| l.1.codes.clone()).collect();
                codes.sort_unstable();
                codes.dedup();
                let m = format!(
                    "Hồ sơ chưa chứng minh được cả hành trình ({}); xem scan.json.",
                    codes.join(", ")
                );
                Some(problem("path_not_proven", m))
            };
            let mut motion = json!({
                "approved": m.approval.is_some(),
                "label": m.label,
                "solver": m.solver,
                "scanner": m.scanner,
                "states": m.states,
                "conclusion": o.conclusion.told(),
                "sourcesSha256": m.approval.as_ref().and_then(|a| a.sources_sha256.clone()),
                "angles": m.course.angles.len(),
                "poses": m.course.steps,
                "scan": scan.map(Swept::summary),
                // Worked out here from the model in the package, whoever made it.
                "scope": scope::scope(ctx, &o.examined).ok().flatten(),
            });
            if let Some(path) = path {
                motion["path"] = path;
            }
            for (key, says, places) in [
                ("otherWords", OTHER_WORDS, &o.other_words),
                ("otherChoices", OTHER_CHOICES, &o.other_choices),
            ] {
                let one = |(file, at): &(&str, String)| json!({ "file": file, "at": at });
                if !places.is_empty() {
                    let all: Vec<Value> = places.iter().map(one).collect();
                    motion[key] = json!({ "says": says, "at": all });
                }
            }
            Held {
                project: m.project,
                revision: m.revision.unwrap_or_default(),
                revision_name: m.revision_name,
                content_hash: m.content_hash,
                kernel: kernel(&m.kernel_version, &m.kernel_source),
                read_back: m.poses.clone(),
                parts: Value::Null,
                stand: None,
                motion: Some(Motion {
                    told: motion,
                    clean,
                    short,
                }),
                sources: o.sources.as_ref().map(record::summary),
            }
        }
        "parametric" => {
            let o = parametric::package::verify(bytes, ctx).map_err(told)?;
            let m = o.manifest;
            let e = &o.examined;
            let mut parts = json!({
                "definitions": e.parts.len(),
                "solids": e.placed().len(),
                "bom": e.bom(),
                "stillAssembly": m.pose.is_none(),
            });
            if let Some(p) = m.pose {
                parts["pose"] = p;
                // Of a mechanism this is one pose. What was known of its way when it was approved is
                // told, and is no part of what was verified here.
                parts["wayWhenApproved"] = json!(m.approval.path);
            }
            Held {
                project: m.project,
                revision: m.revision,
                revision_name: m.revision_name,
                content_hash: m.content_hash,
                kernel: kernel(&m.kernel_version, &m.kernel_source),
                read_back: read_back(&o.read_back),
                parts,
                stand: None,
                motion: None,
                sources: o.sources.as_ref().map(record::summary),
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
                motion: None,
                sources: None,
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
        journey::FORMAT => Some("motion"),
        _ => None,
    }
}

/// Holds the package `bytes` to its own model, and a digit also to the `trace` it names.
pub fn verdict(bytes: &[u8], trace: Option<&[u8]>, ctx: &Ctx) -> (Verdict, Value) {
    let kind = kind(bytes);
    let mut problems = Vec::new();
    let mut found = match kind {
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
    let motion = found.as_mut().and_then(|h| h.motion.take());
    let clean = motion.as_ref().is_none_or(|m| m.clean);
    let (way, short) = motion.map_or((None, None), |m| (Some(m.told), m.short));
    let verdict = if found.is_none() || trace_verified == Some(false) {
        Verdict::Fail
    } else if open || short.is_some() {
        Verdict::Incomplete
    } else {
        Verdict::Pass
    };
    problems.extend(short);
    let file = |b: &[u8]| json!({ "bytes": b.len(), "sha256": sha256_hex(b) });
    let mut out = json!({
        "schema": SCHEMA,
        "verdict": verdict,
        "exitCode": verdict.exit(),
        "kind": kind,
        "geometryVerified": found.is_some() && clean,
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
        if let Some(way) = way {
            out["holds"]["motion"] = way;
        }
        if let Some(given) = h.sources {
            out["holds"]["sources"] = given;
        }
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
