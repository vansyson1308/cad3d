//! Who gave the figures of a content and what is taken for granted of it, as one file that goes with
//! a person's yes and into every package. Who gave a figure is not worked out here: it is what the
//! workbench noted, a figure nobody showed anything for is of an unknown source, and it stays that.
//! What is taken for granted follows from the content alone.

use lightdock::archive::pretty;
use lightdock::spec::sha256_hex;
use serde_json::{Map, Value, json};

use crate::expr::Expr;
use crate::model::Model;
use crate::motion::{JointOp, KEPT};

pub const SCHEMA: &str = "hsa.sources/v1";
/// The name of the file in a package.
pub const FILE: &str = "sources.json";
/// The place of the way a tool is to go, among the figures.
pub const TARGET: &str = "target";
/// Who may have given a figure. Nothing is made of `unknown` anywhere.
pub const BY: [&str; 3] = ["user", "agent", "unknown"];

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
    let due = record(m, source);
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
}
