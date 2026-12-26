//! docs/round10-contract.json and the formats it names, held to the fixtures: what is sound goes
//! through, and what breaks one rule is refused by that rule. A program that writes or reads one of
//! these can do the same with the same files.

mod common;

use common::json_schema::fits;
use common::put;
use parametric::problem::CODES;
use parametric::target::{Target, limits};
use serde_json::{Value, json};

fn read(at: &str) -> Value {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let text = std::fs::read_to_string(format!("{root}{at}")).expect(at);
    assert!(
        !text.contains('\r'),
        "{at} has other line ends than its code is of"
    );
    serde_json::from_str(&text).expect("JSON")
}

fn contract() -> Value {
    read("docs/round10-contract.json")
}

fn fixture(name: &str) -> Value {
    read(&format!("apps/parametric/tests/fixtures/round10/{name}"))
}

fn shaped(name: &str, v: &Value) -> bool {
    let s = read(
        contract()["files"]["schemas"][name]
            .as_str()
            .expect("a file"),
    );
    assert_eq!(s["$id"], name);
    fits(&s, &s, v)
}

/// `good` with a case put in.
fn with(good: &Value, case: &Value) -> Value {
    let mut v = good.clone();
    for (path, to) in case["set"].as_object().expect("a set") {
        put(&mut v, path, to);
    }
    for path in case["nulls"].as_array().into_iter().flatten() {
        let at = format!("/{}", path.as_str().expect("a path").replace('.', "/"));
        *v.pointer_mut(&at).expect("it is there") = Value::Null;
    }
    v
}

#[test]
fn a_conclusion_has_the_codes_that_are_told() {
    let c = contract();
    for (of, due) in [
        ("conclusion", &parametric::conclusion::CODES[..]),
        ("package", &parametric::record::FAULTS[..]),
    ] {
        let due: serde_json::Map<String, Value> =
            due.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
        assert_eq!(c["codes"][of], json!(due), "{of}");
    }
    // The states a layer can have are the same everywhere they are told.
    let layers = c["layers"]["status"].as_object().expect("states");
    use parametric::conclusion::Status::{Blocked, Fail, Inconclusive, Pass};
    for s in [Pass, Fail, Inconclusive, Blocked] {
        assert!(layers.contains_key(s.name()));
        assert_eq!(json!(s), s.name());
    }
    assert_eq!(layers.len(), 4);
}

/// The first rule for traces that `t` breaks.
fn trace_breaks(t: &Value) -> Option<&'static str> {
    let events = t["events"].as_array().expect("events");
    let int = |v: &Value| v.as_i64().expect("a whole number");
    let n = |v: &Value| v.as_f64().expect("a number");
    let mut time = 0;
    for (k, e) in events.iter().enumerate() {
        if int(&e["seq"]) != k as i64 || int(&e["tUs"]) < time {
            return Some("trace_order");
        }
        time = int(&e["tUs"]);
    }
    let last = events.len() - 1;
    for (k, e) in events.iter().enumerate() {
        if (e["kind"] == "start") != (k == 0) || (e["kind"] == "stop") != (k == last) {
            return Some("trace_ends");
        }
    }
    if int(&events[0]["steps"]) != 0 {
        return Some("trace_ends");
    }
    let step = &t["drive"]["step"];
    let of =
        |steps: &Value| n(&t["drive"]["zeroDeg"]) + n(steps) * n(&step["num"]) / n(&step["den"]);
    let right = |v: &Value| {
        let a = of(&v["steps"]);
        (n(&v["angleDeg"]) - a).abs() <= 1e-9
            && (n(&v["angleMod360Deg"]) - a.rem_euclid(360.0)).abs() <= 1e-9
    };
    if !events
        .iter()
        .all(|e| right(e) && (e["model"].is_null() || right(&e["model"])))
    {
        return Some("trace_angle");
    }
    for two in events.windows(2) {
        if (two[0]["steps"] != two[1]["steps"]) != (two[1]["kind"] == "step") {
            return Some("trace_steps");
        }
    }
    if t["drive"]["losesSteps"] == false && events.iter().any(|e| !e["model"].is_null()) {
        return Some("trace_model");
    }
    let sensors = t["sensors"].as_array().expect("a list");
    let known = |e: &Value| {
        let o = &e["observed"];
        o.is_null() || sensors.iter().any(|s| s["id"] == o["sensor"])
    };
    (!events.iter().all(known)).then_some("trace_sensor")
}

/// The first rule for proofs that `p` breaks.
fn proof_breaks(p: &Value) -> Option<&'static str> {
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

#[test]
fn a_trace_that_breaks_a_rule_is_told_by_that_rule() {
    let good = fixture("drive.trace.json");
    assert!(shaped("hsa.drive-trace/v1", &good));
    assert_eq!(trace_breaks(&good), None);
    let mut seen = Vec::new();
    for case in fixture("bad-traces.json")["cases"]
        .as_array()
        .expect("cases")
    {
        let v = with(&good, case);
        let found = match shaped("hsa.drive-trace/v1", &v) {
            true => trace_breaks(&v),
            false => Some("shape"),
        };
        assert_eq!(found, case["due"].as_str(), "{}", case["name"]);
        seen.extend(found);
    }
    every_rule_is_shown("trace_", &seen);
}

#[test]
fn a_proof_that_breaks_a_rule_is_told_by_that_rule() {
    let all = fixture("proof.shape.json");
    let good = &all["good"];
    assert!(shaped("hsa.path-proof/v1", good));
    assert_eq!(proof_breaks(good), None);
    let mut seen = Vec::new();
    for case in all["bad"].as_array().expect("cases") {
        let v = with(good, case);
        let found = match shaped("hsa.path-proof/v1", &v) {
            true => proof_breaks(&v),
            false => Some("shape"),
        };
        assert_eq!(found, case["due"].as_str(), "{}", case["name"]);
        seen.extend(found);
    }
    every_rule_is_shown("proof_", &seen);
}

fn every_rule_is_shown(of: &str, seen: &[&str]) {
    for rule in contract()["rules"].as_object().expect("rules").keys() {
        assert!(
            !rule.starts_with(of) || seen.contains(&rule.as_str()),
            "{rule}"
        );
    }
}

#[test]
fn an_integration_report_names_one_proof_and_all_four_layers() {
    let sum = "0".repeat(64);
    let layer = json!({ "status": "BLOCKED", "why": "…", "worstMm": null, "limitMm": null, "atUs": null, "angleDeg": null });
    let mut v = json!({
        "schema": "hsa.path-integration/v1", "physicallyMeasured": false,
        "proof": { "sha256": sum, "packageSha256": sum, "contentHash": sum, "targetSha256": sum, "revision": "R1" },
        "programs": { "cad3dCommit": "…", "labCommit": "…", "contractSha256": sum },
        "traces": [],
        "layers": { "mechanical": layer, "quantization": layer, "timing": layer, "stepLoss": layer },
        "overall": "BLOCKED",
    });
    assert!(shaped("hsa.path-integration/v1", &v));
    put(&mut v, "layers.stepLoss", &Value::Null);
    assert!(!shaped("hsa.path-integration/v1", &v));
}

#[test]
fn it_says_of_targets_what_the_program_says() {
    let c = contract();
    assert_eq!(c["target"]["limits"], limits());
    for (code, when) in c["codes"]["problems"].as_object().expect("codes") {
        let known = CODES
            .iter()
            .find(|k| k.0 == code)
            .expect("the program has it");
        assert_eq!(when, known.1);
    }
    // Every file it names is there, and the target among them is one.
    for at in c["files"]["fixtures"].as_object().expect("files").keys() {
        let v = read(at);
        if at.ends_with(".target.json") {
            Target::alone(&v).expect("a target");
            assert!(shaped("hsa.path-target/v1", &v));
        }
    }
}
