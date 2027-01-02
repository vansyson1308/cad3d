//! Who gave the figures of a content and what is taken for granted of it, as one file that goes with
//! a person's yes and into every package. Who gave a figure is not worked out here: it is what the
//! workbench noted, a figure nobody showed anything for is of an unknown source, and it stays that.
//! What is taken for granted follows from the content alone.
//!
//! There are two forms. In `hsa.sources/v1` a target is one figure. In `hsa.sources/v2` each place of
//! it has a source of its own, see [`crate::places`], since the strokes may be the user's, the angles
//! a program's and the way back nobody's choice at all. A record of the first form is read as what
//! it is: of the target as a whole, with nothing known of any place in it.

use std::collections::BTreeSet;

use lightdock::archive::pretty;
use lightdock::spec::sha256_hex;
use serde_json::{Map, Value, json};

use crate::expr::Expr;
use crate::model::Model;
use crate::motion::{JointOp, KEPT};
use crate::places;

pub const SCHEMA: &str = "hsa.sources/v1";
/// Of a record that tells of each place of the target.
pub const SCHEMA_OF_PLACES: &str = "hsa.sources/v2";
/// The name of the file in a package.
pub const FILE: &str = "sources.json";
/// The place of the way a tool is to go, among the figures.
pub const TARGET: &str = "target";
/// Who may have given a figure. Nothing is made of `unknown` anywhere.
pub const BY: [&str; 3] = ["user", "agent", "unknown"];
/// The same in the second form. `default`: whoever sent the target left it out, or the format has
/// only this one. `derived`: it follows from the places in `from`.
pub const BY_OF_PLACES: [&str; 5] = ["user", "agent", "default", "derived", "unknown"];
/// The kinds of evidence there are in the second form.
pub const EVIDENCE: [&str; 4] = ["page", "told", "usual", "rule"];
/// The most unknown places a summary names.
const NAMED: usize = 20;

/// The code of what is taken for granted of a fixed joint.
pub const FIXED: &str = "held_fixed";

/// The code a package can be refused with beside [`crate::package::FAULTS`].
pub const FAULTS: [(&str, &str); 1] = [(
    "sources_mismatch",
    "sources.json is not of the model, or not what the approval was given on",
)];

/// Every figure that is written in `m`, by its place, with how it is written. A target counts as one,
/// and is told by its code. Who gave it is not known here.
pub fn figures(m: &Model) -> Map<String, Value> {
    let one = |(id, p): (&String, &crate::model::Parameter)| {
        let mut v = json!({ "kind": p.kind.name(), "value": p.value.value(), "how": "direct" });
        if let e @ (Expr::Param(_) | Expr::Of(..)) = &p.value {
            let mut uses = Vec::new();
            e.parameters(&mut uses);
            uses.sort_unstable();
            uses.dedup();
            v["how"] = json!("expression");
            v["uses"] = json!(uses);
        }
        (format!("parameters.{id}"), v)
    };
    let mut out: Map<String, Value> = m.parameters.iter().map(one).collect();
    if let Some(t) = &m.target {
        let v = json!({ "kind": TARGET, "value": t.sha256(), "how": "direct" });
        out.insert(TARGET.into(), v);
    }
    out
}

/// What is taken for granted wherever something is said of `m`: a code, the place it is about, and
/// words.
pub fn assumptions(m: &Model) -> Vec<Value> {
    let one = |code: &str, on: String, says: &str| json!({ "code": code, "on": on, "says": says });
    let nominal = "Mọi khối là khối danh nghĩa: chưa xét dung sai, độ rơ hay biến dạng.";
    let mut out = vec![one("nominal_solids", "parts".into(), nominal)];
    let Some(motion) = &m.motion else {
        return out;
    };
    let ideal = "Mọi khớp là khớp lý tưởng, không khe hở, không ma sát, không lực.";
    out.push(one("ideal_joints", "motion.joints".into(), ideal));
    for (id, j) in &motion.joints {
        let (code, says) = match &j.op {
            JointOp::Fixed { .. } => (
                FIXED,
                "Hai chi tiết được coi là gắn cứng, không xoay trượt hay rời nhau. Then, chốt, vít hay độ chặt để giữ chúng chưa vẽ và chưa tính.",
            ),
            JointOp::CamRoller { .. } => (
                KEPT,
                "Có gì đó luôn ép con lăn vào cam. Mô hình không có lò xo hay rãnh giữ, và không tính lực ép.",
            ),
            JointOp::PointOnPlane { .. } => (
                KEPT,
                "Có gì đó luôn ép chi tiết tựa xuống mặt đỡ. Mô hình không tính lực ép.",
            ),
            _ => continue,
        };
        let mut v = one(code, format!("motion.joints.{id}"), says);
        v["between"] = json!(j.op.parts());
        out.push(v);
    }
    for (id, c) in &motion.contacts {
        let says =
            "Hai chi tiết được phép chạm nhau trong vùng đã khai, không sâu hơn độ sâu đã khai.";
        let mut v = one("declared_contact", format!("motion.contacts.{id}"), says);
        v["between"] = json!(c.between);
        v["depthMm"] = c.depth.value();
        out.push(v);
    }
    out
}

/// The whole of it, where `source` tells who gave the figure at a place: `{by, evidence?}`.
pub fn record(m: &Model, source: impl Fn(&str) -> Value) -> Value {
    let mut all = figures(m);
    for (path, v) in &mut all {
        v["source"] = source(path);
    }
    json!({
        "schema": SCHEMA,
        "contentHash": m.content_hash(),
        "figures": all,
        "assumptions": assumptions(m),
    })
}

fn unknown() -> Value {
    json!({ "by": "unknown" })
}

/// The same in the second form, of a model with a target. `noted` tells who gave the figure at a
/// place, where that was noted. Where it was not, and the format leaves no choice, it is that: what
/// is lifted straight up stays where it is, whoever wanted it lifted.
pub fn of_places(m: &Model, noted: impl Fn(&str) -> Option<Value>) -> Value {
    let mut all = figures(m);
    for (path, v) in &mut all {
        v["source"] = noted(path).unwrap_or_else(unknown);
    }
    let there = m.target.as_ref().map(places::of).unwrap_or_default();
    for p in &there {
        let source = noted(&p.path).unwrap_or_else(|| match p.from.is_empty() {
            true => unknown(),
            false => json!({ "by": "derived", "from": p.from, "evidence": { "kind": "rule" } }),
        });
        let v = json!({ "kind": p.kind, "value": p.value, "how": "direct", "source": source });
        all.insert(p.path.clone(), v);
    }
    json!({
        "schema": SCHEMA_OF_PLACES,
        "contentHash": m.content_hash(),
        "identityVerified": false,
        "figures": all,
        "assumptions": assumptions(m),
    })
}

/// Whether `record` tells of each place of the target.
pub fn has_places(record: &Value) -> bool {
    record["schema"] == SCHEMA_OF_PLACES
}

/// The places that `source` says a figure follows from.
fn follows(source: &Value) -> impl Iterator<Item = &str> {
    let from = source["from"].as_array().into_iter().flatten();
    from.filter_map(Value::as_str)
}

/// A place of the figures `all` from which, going by what each follows from, one comes back to it.
pub fn circle(all: &Map<String, Value>) -> Option<String> {
    fn round<'a>(
        all: &'a Map<String, Value>,
        at: &'a str,
        open: &mut Vec<&'a str>,
        sound: &mut BTreeSet<&'a str>,
    ) -> Option<&'a str> {
        if sound.contains(at) {
            return None;
        }
        if open.contains(&at) {
            return Some(at);
        }
        open.push(at);
        let next = all.get(at).into_iter().flat_map(|f| follows(&f["source"]));
        let found = next.filter_map(|p| round(all, p, open, sound)).next();
        open.pop();
        sound.insert(at);
        found
    }
    let mut sound = BTreeSet::new();
    let mut all_of = all.keys();
    all_of
        .find_map(|at| round(all, at, &mut Vec::new(), &mut sound))
        .map(String::from)
}

/// What is wrong with who is said in `said` to have given each figure of `m`, in the second form.
fn amiss_in_places(said: &Value, m: &Model) -> Vec<String> {
    let none = Map::new();
    let all = said["figures"].as_object().unwrap_or(&none);
    let there = m.target.as_ref().map(places::of).unwrap_or_default();
    let rule = |path: &str| there.iter().find(|p| p.path == path).map(|p| &p.from);
    let mut wrong = Vec::new();
    for (path, f) in all {
        let source = &f["source"];
        let evidence = &source["evidence"];
        let words = evidence["words"].as_str().is_some_and(|w| !w.is_empty());
        let told = words && *evidence == json!({ "kind": "told", "words": evidence["words"] });
        let from: Vec<&str> = follows(source).collect();
        let known = !from.is_empty() && from.iter().all(|p| all.contains_key(*p));
        let due = |more: Value| {
            let mut v = json!({ "by": source["by"], "evidence": evidence });
            if let (Some(v), Value::Object(more)) = (v.as_object_mut(), more) {
                v.extend(more);
            }
            *source == v
        };
        let good = match source["by"].as_str().unwrap_or_default() {
            "unknown" => *source == unknown(),
            "user" => due(json!({})) && (told || *evidence == json!({ "kind": "page" })),
            "agent" => due(json!({})) && told,
            "default" => {
                let usual = places::usual(path);
                let is = !path.starts_with(places::PREFIX) || usual.as_ref() == Some(&f["value"]);
                due(json!({})) && *evidence == json!({ "kind": "usual" }) && is
            }
            "derived" => {
                let by_rule = *evidence == json!({ "kind": "rule" })
                    && rule(path).is_some_and(|r| r.iter().eq(from.iter()));
                due(json!({ "from": source["from"] })) && known && (told || by_rule)
            }
            _ => false,
        };
        if !good {
            wrong.push(format!("{FILE} không nói rõ ai đưa ra {path}."));
        }
    }
    if let Some(at) = circle(all) {
        wrong.push(format!("{FILE} suy {at} từ chính nó."));
    }
    wrong
}

/// What a record comes to, for a list: its form, whether each place of a target is told of, how many
/// figures each gave, and which nobody is known to have given.
pub fn summary(record: &Value) -> Value {
    let all = record["figures"].as_object();
    let all: Vec<_> = all.into_iter().flatten().collect();
    let by = |f: &Value| f["source"]["by"].as_str().unwrap_or("unknown").to_string();
    let whole = all.iter().any(|f| f.0 == TARGET);
    // The target as a whole is not one more figure where its places are told.
    let all: Vec<_> = (all.into_iter())
        .filter(|f| !has_places(record) || f.0 != TARGET)
        .collect();
    let mut count: Map<String, Value> = Map::new();
    for (_, f) in &all {
        let n = count.entry(by(f)).or_insert(json!(0));
        *n = json!(n.as_u64().unwrap_or(0) + 1);
    }
    let gone: Vec<&String> = (all.iter().filter(|f| by(f.1) == "unknown"))
        .map(|f| f.0)
        .collect();
    json!({
        "schema": record["schema"],
        "target": match (whole, has_places(record)) {
            (false, _) => "none",
            (true, true) => "places",
            (true, false) => "whole",
        },
        "count": count,
        "unknown": gone.iter().take(NAMED).collect::<Vec<_>>(),
        "unknownInAll": gone.len(),
        "identityVerified": false,
    })
}

/// The bytes of it as they lie in a package.
pub fn bytes(record: &Value) -> Vec<u8> {
    pretty(record)
}

/// The code of those bytes, which goes with a yes.
pub fn sha256(record: &Value) -> String {
    sha256_hex(&bytes(record))
}

/// Why `said` cannot be of `m`: a figure is missing, another, or without a word on who gave it.
pub fn amiss(said: &Value, m: &Model) -> Vec<String> {
    let mut wrong = Vec::new();
    let source = |path: &str| said["figures"][path]["source"].clone();
    let placed = has_places(said);
    let due = match placed {
        true => of_places(m, |path| Some(source(path))),
        false => record(m, source),
    };
    if *said != due {
        let places = |v: &Value| -> Vec<String> {
            let all = v["figures"].as_object();
            all.into_iter().flatten().map(|f| f.0.clone()).collect()
        };
        let differs = |p: &&String| said["figures"][*p] != due["figures"][*p];
        let mut all = places(&due);
        all.extend(places(said));
        let one = all.iter().find(differs);
        let at = one.map_or(String::new(), |p| format!(" ở {p}"));
        wrong.push(format!("{FILE} không phải của nội dung này{at}."));
    }
    if placed {
        wrong.extend(amiss_in_places(said, m));
        return wrong;
    }
    for (path, f) in due["figures"].as_object().into_iter().flatten() {
        let by = f["source"]["by"].as_str().unwrap_or_default();
        let shown = f["source"]["evidence"]["kind"].is_string();
        if !BY.contains(&by) || shown != (by != "unknown") {
            wrong.push(format!("{FILE} không nói rõ ai đưa ra {path}."));
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slides() -> Model {
        let text = include_str!("../tests/fixtures/two-slides.json");
        Model::read(&serde_json::from_str(text).unwrap()).unwrap()
    }

    #[test]
    fn a_figure_without_a_word_on_who_gave_it_is_told() {
        let m = slides();
        let unknown = |_: &str| json!({ "by": "unknown" });
        let good = record(&m, unknown);
        assert_eq!(amiss(&good, &m), Vec::<String>::new());
        assert_eq!(
            good["figures"].as_object().unwrap().len(),
            m.parameters.len()
        );
        let codes: Vec<&Value> = good["assumptions"].as_array().unwrap().iter().collect();
        assert_eq!(codes[1]["code"], "ideal_joints");
        let changes: [(&str, Value); 6] = [
            ("/figures/parameters.RA/source", Value::Null),
            ("/figures/parameters.RA/source", json!({ "by": "user" })),
            ("/figures/parameters.RA/source/by", json!("nobody")),
            ("/figures/parameters.RA/value", json!(13)),
            ("/contentHash", json!("0")),
            ("/assumptions", json!([])),
        ];
        for (at, to) in changes {
            let mut v = good.clone();
            *v.pointer_mut(at).unwrap() = to;
            assert!(!amiss(&v, &m).is_empty(), "{at}");
        }
        let mut v = good.clone();
        v["figures"]
            .as_object_mut()
            .unwrap()
            .remove("parameters.RA");
        assert!(amiss(&v, &m)[0].contains("parameters.RA"));
        // No longer told of is not the same as unknown.
        assert_ne!(sha256(&v), sha256(&good));
    }

    fn with_a_target() -> Model {
        let read = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        let mut v = read(include_str!("../tests/fixtures/round10/one-cam.json"));
        v["target"] = read(include_str!(
            "../tests/fixtures/round10/two-strokes.target.json"
        ));
        v["target"]["frame"] = json!("frame");
        v["target"]["tool"] = json!("roller");
        Model::read(&v).unwrap()
    }

    /// What each figure of the way is said to come from, with nothing noted but `noted`.
    fn placed(m: &Model, noted: &[(&str, Value)]) -> Value {
        of_places(m, |path| {
            Some(noted.iter().find(|n| n.0 == path)?.1.clone())
        })
    }

    #[test]
    fn each_place_of_a_way_has_a_source_of_its_own() {
        let m = with_a_target();
        let t = m.target.as_ref().unwrap();
        let told = |by: &str| json!({ "by": by, "evidence": { "kind": "told", "words": "…" } });
        let id = &t.segments[0].id;
        let (to, xy) = (format!("target.segments.{id}.to"), "target.start.xy");
        let v = placed(&m, &[(&to, told("agent")), (xy, told("user"))]);
        assert_eq!(amiss(&v, &m), Vec::<String>::new());
        assert_eq!(v["figures"][&to]["source"]["by"], "agent");
        assert_eq!(v["figures"][xy]["source"]["by"], "user");
        assert_eq!(v["figures"]["target"]["source"]["by"], "unknown");
        let last = &t.segments.last().unwrap().id;
        let back = &v["figures"][&format!("target.segments.{last}.xy")]["source"];
        assert_eq!(back["from"], json!([xy]));
        let s = summary(&v);
        assert_eq!(
            (&s["target"], &s["count"]["user"]),
            (&json!("places"), &json!(1))
        );
        // The first form is of the whole and says nothing of any place.
        let old = record(&m, |_| told("user"));
        assert_eq!(amiss(&old, &m), Vec::<String>::new());
        assert_eq!(summary(&old)["target"], "whole");
        assert!(old["figures"].get(xy).is_none());
    }

    #[test]
    fn a_source_that_does_not_hold_together_is_told() {
        let m = with_a_target();
        let ids: Vec<&String> = (m.target.iter().flat_map(|t| &t.segments))
            .map(|s| &s.id)
            .collect();
        let at = |k: usize, field: &str| format!("target.segments.{}.{field}", ids[k]);
        let last = at(ids.len() - 1, "xy");
        let words = json!({ "kind": "told", "words": "…" });
        let derived = |from: &[&str]| json!({ "by": "derived", "from": from, "evidence": words });
        let bad: [(&str, Value); 10] = [
            ("target.start.xy", json!({ "by": "user" })),
            (
                "target.start.xy",
                json!({ "by": "agent", "evidence": { "kind": "page" } }),
            ),
            (
                "target.start.xy",
                json!({ "by": "default", "evidence": { "kind": "usual" } }),
            ),
            (
                "target.start.xy",
                json!({ "by": "unknown", "evidence": words }),
            ),
            ("target.start.xy", derived(&[])),
            ("target.start.xy", derived(&["target.segments.nobody.xy"])),
            // The end follows from the start by the rule, so the start cannot follow from the end.
            ("target.start.xy", derived(&[&last])),
            ("target.start.xy", derived(&["target.start.xy"])),
            (
                &last,
                json!({ "by": "derived", "from": ["target.start.z"], "evidence": { "kind": "rule" } }),
            ),
            (
                "target.law",
                json!({ "by": "user", "evidence": words, "at": "2026" }),
            ),
        ];
        for (path, source) in bad {
            let v = placed(&m, &[(path, source.clone())]);
            assert!(!amiss(&v, &m).is_empty(), "{path}: {source}");
        }
        let good = placed(&m, &[]);
        for (at, to) in [
            ("/identityVerified", json!(true)),
            ("/schema", json!("hsa.sources/v1")),
            ("/figures/target.start.xy/value", json!([1, 1])),
        ] {
            let mut v = good.clone();
            *v.pointer_mut(at).unwrap() = to;
            assert!(!amiss(&v, &m).is_empty(), "{at}");
        }
        let mut v = good.clone();
        let f = v["figures"].as_object_mut().unwrap();
        f.insert(
            "target.segments.nobody.to".into(),
            f["target.start.angle"].clone(),
        );
        assert!(amiss(&v, &m)[0].contains("nobody"));
    }

    /// Many places that each follow from many others are looked at once, not once for every way
    /// there is to them.
    #[test]
    fn a_circle_is_found_in_little_time() {
        let mut all = Map::new();
        for k in 0..200 {
            let from: Vec<String> = (k + 1..(k + 9).min(200))
                .map(|n| format!("p{n:03}"))
                .collect();
            all.insert(format!("p{k:03}"), json!({ "source": { "from": from } }));
        }
        assert_eq!(circle(&all), None);
        all["p199"]["source"]["from"] = json!(["p100"]);
        assert!(circle(&all).is_some());
    }
}
