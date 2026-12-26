//! docs/round10-contract.json, the schemas it names and the rules it gives for proofs, for every test
//! that makes one.

#![allow(dead_code)]

use serde_json::Value;

use super::json_schema::fits;

pub fn read(at: &str) -> Value {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let text = std::fs::read_to_string(format!("{root}{at}")).expect(at);
    assert!(
        !text.contains('\r'),
        "{at} has other line ends than its code is of"
    );
    serde_json::from_str(&text).expect("JSON")
}

pub fn contract() -> Value {
    read("docs/round10-contract.json")
}

pub fn fixture(name: &str) -> Value {
    read(&format!("apps/parametric/tests/fixtures/round10/{name}"))
}

pub fn shaped(name: &str, v: &Value) -> bool {
    let s = read(
        contract()["files"]["schemas"][name]
            .as_str()
            .expect("a file"),
    );
    assert_eq!(s["$id"], name);
    fits(&s, &s, v)
}

/// The first rule for proofs that `p` breaks.
pub fn proof_breaks(p: &Value) -> Option<&'static str> {
    let layers = p["layers"].as_object().expect("layers");
    let drive = ["quantization", "timing", "stepLoss"];
    for (name, l) in layers {
        let codes = l["codes"].as_array().expect("codes");
        if (l["status"] != "PASS" && codes.is_empty())
            || (drive.contains(&name.as_str()) && l["status"] != "BLOCKED")
        {
            return Some("proof_layer");
        }
    }
    for (name, c) in p["checks"].as_object().expect("checks") {
        let limit = c["limitMm"].as_f64().expect("a limit");
        let within = c["worstMm"].as_f64().is_some_and(|w| match name.as_str() {
            "zClear" => w >= limit,
            _ => w <= limit,
        });
        if c["status"] == "PASS" && !within {
            return Some("proof_check");
        }
    }
    let of = |s: &str| {
        let mut all = layers.iter().filter(|l| !drive.contains(&l.0.as_str()));
        match s {
            "PASS" => all.all(|l| l.1["status"] == s),
            _ => all.any(|l| l.1["status"] == s),
        }
    };
    let (pass, fail) = (of("PASS"), of("FAIL"));
    let says = p["status"].as_str().expect("a status");
    ((says == "PASS") != pass || (says == "FAIL") != fail).then_some("proof_status")
}
