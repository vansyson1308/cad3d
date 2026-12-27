//! The sentences in a report, which are there for a person to read.
//!
//! Two reports find the same where their figures, places, codes, states, sources and versions are the
//! same. How a version of the program puts that in words is no finding: another version may tell a
//! figure with more digits, or give better advice. So the sentences are never what a package is
//! refused for, and where they are other than those of this version that is told beside the verdict,
//! for whoever would go by them.

use lightdock::archive::alike;
use serde_json::Value;

/// What a sentence goes under in a scan report and in a proof. An object under one of these names,
/// such as the `why` of a stretch that was not proved, is a finding and is compared.
const SENTENCES: [&str; 4] = ["why", "says", "reason", "remedy"];

/// `v` with every sentence empty. Only a sentence can come out as one, so where there is none, or
/// something else stands in its place, that still tells.
fn findings(v: &Value) -> Value {
    match v {
        Value::Array(all) => all.iter().map(findings).collect(),
        Value::Object(all) => {
            let one = |(k, v): (&String, &Value)| {
                let words = v.is_string() && SENTENCES.contains(&k.as_str());
                (k.clone(), if words { "".into() } else { findings(v) })
            };
            Value::Object(all.iter().map(one).collect())
        }
        _ => v.clone(),
    }
}

/// Whether the report `said` finds what `found` does, see [`alike`].
pub(crate) fn finds(said: &Value, found: &Value) -> bool {
    alike(&findings(said), &findings(found))
}

/// The places in `said` whose sentence is another than the one in `found`, as JSON pointers.
pub(crate) fn other(said: &Value, found: &Value) -> Vec<String> {
    let mut out = Vec::new();
    look(said, found, &mut String::new(), &mut out);
    out
}

fn look(said: &Value, found: &Value, at: &mut String, out: &mut Vec<String>) {
    let long = at.len();
    match (said, found) {
        (Value::Array(a), Value::Array(b)) => {
            for (k, (a, b)) in a.iter().zip(b).enumerate() {
                *at += &format!("/{k}");
                look(a, b, at, out);
                at.truncate(long);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (k, a) in a {
                let Some(b) = b.get(k) else { continue };
                *at += &format!("/{}", k.replace('~', "~0").replace('/', "~1"));
                if SENTENCES.contains(&k.as_str()) && a.is_string() && a != b {
                    out.push(at.clone());
                }
                look(a, b, at, out);
                at.truncate(long);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_a_sentence_may_be_another() {
        let ours = json!({ "worstMm": 0.001222771, "code": "path_off_target", "a/b": [{ "why": "là 0,001222771 mm" }] });
        let with = |at: &str, v: Value| {
            let mut said = ours.clone();
            *said.pointer_mut(at).unwrap() = v;
            (finds(&said, &ours), other(&said, &ours))
        };
        let place = "/a~1b/0/why";
        assert_eq!(
            with(place, json!("là 0,001223 mm")),
            (true, vec![place.into()])
        );
        assert_eq!(
            with(place, ours.pointer(place).unwrap().clone()),
            (true, vec![])
        );
        // A sentence for a sentence, and nothing for a figure or a code.
        for other in [
            json!(null),
            json!(true),
            json!(false),
            json!(0),
            json!([]),
            json!({ "code": "kernel" }),
        ] {
            assert!(
                !with(place, other.clone()).0,
                "{other} passed for a sentence"
            );
        }
        assert_eq!(with(place, json!("")), (true, vec![place.into()]));
        assert!(!with("/a~1b/0", json!({})).0);
        assert!(!with("/worstMm", json!(0.0013)).0);
        assert!(!with("/code", json!("path_mismatch")).0);
    }

    /// In a proof of round 10: its figures, limits, states, codes, sources and versions.
    #[test]
    fn nothing_but_the_sentences_of_a_proof_may_be_another() {
        let zip = include_bytes!("../tests/fixtures/round10/open-by-3e-7-r1-motion.zip");
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
        let proof = zip.by_name("path-proof.json").unwrap();
        let proof: Value = serde_json::from_reader(proof).unwrap();
        let with = |at: &str, v: Value| {
            let mut said = proof.clone();
            let was = said.pointer_mut(at).unwrap_or_else(|| panic!("no {at}"));
            assert_ne!(*was, v, "{at}");
            *was = v;
            finds(&said, &proof)
        };
        assert!(with("/layers/nominal/why", json!("Đạt.")));
        assert!(with("/assumptions/0/says", json!("Không giả định gì.")));
        for (at, v) in [
            ("/schema", json!("hsa.path-proof/v2")),
            ("/physicallyMeasured", json!(true)),
            ("/contentHash", json!("0".repeat(64))),
            ("/target/sha256", json!("0".repeat(64))),
            ("/samples/sha256", json!("0".repeat(64))),
            ("/sources/sha256", json!("0".repeat(64))),
            ("/solver/name", json!("path/2")),
            ("/geometry/kernel", json!("springrep 9.9.9")),
            ("/geometry/files/0/sha256", json!("0".repeat(64))),
            ("/status", json!("PASS")),
            ("/layers/nominal/status", json!("PASS")),
            ("/layers/nominal/codes", json!([])),
            ("/layers/nominal/why", Value::Null),
            ("/layers/nominal", json!({})),
            ("/checks/xyMax/worstMm", json!(0.0012)),
            ("/checks/xyMax/atMostMm", json!(0.0081)),
            ("/checks/xyMax/limitMm", json!(0.1)),
            ("/checks/xyMax/status", json!("PASS")),
            ("/checks/xyMax/at/angle", json!(45.7)),
            ("/checks/xyMax/at/segment/id", json!("net_BC")),
            ("/assumptions/0/id", json!("spring")),
            ("/notChecked/0", json!("Không gì cả")),
        ] {
            assert!(!with(at, v), "{at} was changed and nothing said so");
        }
    }

    #[test]
    fn why_a_stretch_was_not_proved_is_a_finding() {
        let one = |code: &str| json!({ "why": { "code": code, "detail": null } });
        assert!(finds(&one("kernel"), &one("kernel")));
        assert!(!finds(&one("kernel"), &one("no_pose")));
    }
}
