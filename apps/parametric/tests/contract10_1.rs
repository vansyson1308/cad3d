//! What round 10.1 adds to docs/round10-contract.json, held to its fixtures: who gave each place of a
//! target, and a run of the shaft held to the target by the clock. The figures of the runs were worked
//! out by closed forms elsewhere; here they are worked out by another way, so that a program that
//! judges runs can be held to them.

mod common;

use common::clock::{judged, limit, said_of, target_of};
use common::json_schema::fits;
use common::put;
use common::round10::{contract, fixture, read, shaped};
use parametric::model::Model;
use parametric::places;
use parametric::record::{amiss, circle, summary};
use parametric::target::Target;
use serde_json::{Value, json};

fn ours(name: &str) -> Value {
    read(&format!("apps/parametric/tests/fixtures/round10-1/{name}"))
}

/// The one cam of round 10 with the way of its exercise, as the records of sources are of.
fn model() -> Model {
    let mut v = fixture("one-cam.json");
    v["target"] = fixture("two-strokes.target.json");
    v["target"]["frame"] = json!("frame");
    v["target"]["tool"] = json!("roller");
    Model::read(&v).expect("a model")
}

fn every_rule_is_shown(of: &str, seen: &[String]) {
    for rule in contract()["rules"].as_object().expect("rules").keys() {
        assert!(!rule.starts_with(of) || seen.contains(rule), "{rule}");
    }
}

/// The first rule for sources that `s` breaks, going by the target alone.
fn sources_break(s: &Value, t: &Target) -> Option<&'static str> {
    let all = s["figures"].as_object().expect("figures");
    let due = places::of(t);
    let of_target = |p: &&String| p.starts_with("target");
    if all.keys().filter(of_target).count() != due.len() + 1
        || !due.iter().all(|p| all.contains_key(&p.path))
    {
        return Some("sources_places");
    }
    if all["target"]["value"] != t.sha256() || due.iter().any(|p| all[&p.path]["value"] != p.value)
    {
        return Some("sources_value");
    }
    let by = |f: &Value, who: &str| f["source"]["by"] == who;
    let odd = |(path, f): (&String, &Value)| {
        by(f, "default") && places::usual(path).as_ref() != Some(&f["value"])
    };
    if all.iter().filter(|f| f.0.starts_with("target.")).any(odd) {
        return Some("sources_usual");
    }
    let from = |f: &Value| -> Vec<String> {
        let all = f["source"]["from"].as_array().into_iter().flatten();
        all.map(|p| p.as_str().expect("a place").into()).collect()
    };
    if all.values().flat_map(from).any(|p| !all.contains_key(&p)) || circle(all).is_some() {
        return Some("sources_from");
    }
    let ruled = |f: &Value| f["source"]["evidence"]["kind"] == "rule";
    let right =
        |(path, f): (&String, &Value)| due.iter().any(|p| p.path == *path && p.from == from(f));
    let mut by_rule = all.iter().filter(|f| ruled(f.1));
    (!by_rule.all(right)).then_some("sources_rule")
}

fn with_one_thing(good: &Value, case: &Value) -> Value {
    let mut v = good.clone();
    for (k, to) in case["top"].as_object().into_iter().flatten() {
        v[k] = to.clone();
    }
    let Some(name) = case["figure"].as_str() else {
        return v;
    };
    let all = v["figures"].as_object_mut().expect("figures");
    if let Some(of) = case["copyOf"].as_str() {
        all.insert(name.into(), all[of].clone());
    }
    if case["remove"] == true {
        all.remove(name).expect("it is there");
    }
    for k in ["source", "value"] {
        if let Some(to) = case.get(k) {
            all[name][k] = to.clone();
        }
    }
    v
}

#[test]
fn a_record_of_sources_that_breaks_a_rule_is_told_by_that_rule() {
    let (good, m) = (ours("sources.mixed.json"), model());
    let t = m.target.as_ref().expect("a target");
    assert!(shaped("hsa.sources/v2", &good));
    assert_eq!(sources_break(&good, t), None);
    assert_eq!(amiss(&good, &m), Vec::<String>::new());
    let s = summary(&good);
    assert_eq!(s["target"], "places");
    // Nothing was said of the whole, and that is no place nobody is known to have given.
    assert_eq!(s["unknown"], json!([]));
    assert_eq!(
        s["count"],
        json!({ "user": 9, "agent": 20, "default": 9, "derived": 16 })
    );

    let mut seen = Vec::new();
    for case in ours("bad-sources.json")["cases"].as_array().expect("cases") {
        let v = with_one_thing(&good, case);
        let found = match shaped("hsa.sources/v2", &v) {
            true => sources_break(&v, t),
            false => Some("shape"),
        };
        assert_eq!(found, case["due"].as_str(), "{}", case["name"]);
        // The program tells it too, whichever rule it is.
        assert!(!amiss(&v, &m).is_empty(), "{}", case["name"]);
        seen.extend(found.map(String::from));
    }
    every_rule_is_shown("sources_", &seen);
}

/// The first rule for reports by the clock that `v` breaks, of a target with segments of `kinds`.
fn integration_breaks(
    v: &Value,
    policy: &Value,
    sha256: &str,
    kinds: &[&str],
) -> Option<&'static str> {
    let checks = v["checks"].as_object().expect("checks");
    let of_policy = |name: &str| &policy["checks"][name];
    let least = |name: &str| of_policy(name)["bound"] == "least";
    for (name, c) in checks {
        let within = match (c["value"].as_f64(), c["limit"].as_f64()) {
            (Some(v), Some(l)) => Some(if least(name) { v >= l } else { v <= l }),
            _ => None,
        };
        let good = match (name.as_str(), c["status"].as_str().expect("a status")) {
            ("order", _) => c["value"].is_null(),
            (name, "PASS") if c["value"].is_null() => said_of(name).is_some(),
            (_, "PASS") => within == Some(true),
            (_, "FAIL") => within == Some(false),
            _ => true,
        };
        if !good {
            return Some("integration_check");
        }
    }
    for (name, c) in checks {
        let Some(of) = said_of(name) else { continue };
        let applies = of.iter().any(|k| kinds.contains(k));
        if applies == (c["status"] == "PASS" && c["value"].is_null())
            || (!applies && c["status"] != "PASS")
        {
            return Some("integration_applies");
        }
    }
    let wider = |(name, c): (&String, &Value)| {
        let own = of_policy(name)["limit"].as_f64();
        own.zip(c["limit"].as_f64())
            .is_some_and(|(own, is)| if least(name) { is < own } else { is > own })
    };
    if v["policy"]["sha256"] != sha256 || checks.iter().any(wider) {
        return Some("integration_limit");
    }
    let is = |v: &Value, s: &str| v["status"] == s;
    if v["schedule"].is_null() && checks.values().any(|c| is(c, "PASS")) {
        return Some("integration_schedule");
    }
    let layers = v["layers"].as_object().expect("layers");
    let (all, any) = (
        checks.values().all(|c| is(c, "PASS")),
        checks.values().any(|c| is(c, "FAIL")),
    );
    if is(&layers["timed"], "PASS") != all || is(&layers["timed"], "FAIL") != any {
        return Some("integration_timed");
    }
    let traces = v["traces"].as_array().expect("traces");
    let ran = |t: &Value| t["commands"] == "firmware_simulated";
    if traces
        .iter()
        .any(|t| ran(t) && t["firmwareSha256"].is_null())
    {
        return Some("integration_firmware");
    }
    let whole =
        layers.values().all(|l| is(l, "PASS")) && !traces.is_empty() && traces.iter().all(ran);
    let broken = layers.values().any(|l| is(l, "FAIL"));
    ((v["overall"] == "PASS") != whole || (v["overall"] == "FAIL") != broken)
        .then_some("integration_overall")
}

fn policy() -> (Value, String) {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/timed-policy.v1.json"
    );
    let bytes = std::fs::read(root).expect("the policy");
    let sum = lightdock::spec::sha256_hex(&bytes);
    (serde_json::from_slice(&bytes).expect("JSON"), sum)
}

#[test]
fn a_report_by_the_clock_that_breaks_a_rule_is_told_by_that_rule() {
    let (all, (policy, sum)) = (ours("integration.shape.json"), policy());
    let good = &all["good"];
    assert!(shaped("hsa.path-integration/v2", good));
    let every = ["draw", "travel", "lift", "lower", "dwell"];
    assert_eq!(integration_breaks(good, &policy, &sum, &every), None);
    let mut seen = Vec::new();
    let cases = |of: &str| all[of].as_array().expect("cases").iter();
    for case in cases("bad").chain(cases("since9")) {
        let kinds = case["kinds"].as_array();
        let kinds: Vec<&str> = kinds.map_or(every.to_vec(), |k| {
            k.iter().map(|k| k.as_str().expect("a kind")).collect()
        });
        let mut v = good.clone();
        for (path, to) in case["set"].as_object().expect("a set") {
            put(&mut v, path, to);
        }
        for path in case["nulls"].as_array().into_iter().flatten() {
            let at = format!("/{}", path.as_str().expect("a path").replace('.', "/"));
            *v.pointer_mut(&at).expect("it is there") = Value::Null;
        }
        let found = match shaped("hsa.path-integration/v2", &v) {
            true => integration_breaks(&v, &policy, &sum, &kinds),
            false => Some("shape"),
        };
        assert_eq!(found, case["due"].as_str(), "{}", case["name"]);
        seen.extend(found.map(String::from));
    }
    every_rule_is_shown("integration_", &seen);
    // One of the first form is none of the second, whatever it says.
    let mut old = good.clone();
    old["schema"] = json!("hsa.path-integration/v1");
    assert!(!shaped("hsa.path-integration/v1", &old));
}

/// The limits of the exercise, which stand in the policy as they were told.
#[test]
fn the_policy_has_the_limits_of_the_exercise() {
    let (p, _) = policy();
    let s = read("docs/timed-policy.v1.schema.json");
    assert!(fits(&s, &s, &p));
    let due = [
        ("xyMax", 0.1),
        ("xyRms", 0.05),
        ("zMax", 0.1),
        ("zDrawing", 0.05),
        ("zClear", 2.0),
        ("xyLifting", 0.05),
        ("closing", 0.01),
        ("turns", 3.0),
    ];
    for (name, mm) in due {
        assert_eq!(p["checks"][name]["limit"].as_f64(), Some(mm), "{name}");
    }
}

#[test]
fn runs_by_the_clock_come_to_the_figures_that_are_told() {
    let (all, (policy, _)) = (ours("timed-cases.json"), policy());
    let mut verdicts = std::collections::BTreeSet::new();
    let cases = |of: &str| all[of].as_array().expect("cases").iter();
    for case in cases("cases").chain(cases("since9")) {
        let name = case["name"].as_str().expect("a name");
        let t = target_of(case);
        let found = judged(&t, &case["run"]);
        let due = case["checks"].as_object().expect("checks");
        assert_eq!(due.len(), 9);
        for (check, is) in due {
            let of = &policy["checks"][check];
            assert_eq!(
                is["limit"].as_f64(),
                limit(check, of, &t.value()),
                "{name}: {check}"
            );
            let Some(told) = is["value"].as_f64() else {
                // It has none by nature, or it does not apply.
                let good = match found.get(check) {
                    Some(order) => order["astray"] == false,
                    None => true,
                };
                assert_eq!(is["status"] == "PASS", good, "{name}: {check}");
                continue;
            };
            let ours = found[check]["value"].as_f64().expect("a figure");
            assert!(
                (ours - told).abs() < 1e-9,
                "{name}: {check} is {ours}, not {told}"
            );
            let within = match of["bound"].as_str() {
                Some("least") => told >= is["limit"].as_f64().unwrap(),
                _ => told <= is["limit"].as_f64().unwrap(),
            };
            let open = check == "turns" && found["order"]["astray"] == false;
            let status = match (within, open) {
                (true, _) => "PASS",
                (_, true) => "INCONCLUSIVE",
                _ => "FAIL",
            };
            assert_eq!(is["status"], status, "{name}: {check}");
        }
        let is = |s: &str| due.values().filter(|c| c["status"] == s).count();
        let status = match (is("PASS"), is("FAIL")) {
            (9, _) => "PASS",
            (_, 0) => "INCONCLUSIVE",
            _ => "FAIL",
        };
        assert_eq!(case["timed"], status, "{name}");
        verdicts.insert((status, name.to_string()));
    }
    // The run in which only z shows that a few steps came late, which a judge of x and y passed.
    let late = &all["cases"].as_array().unwrap().iter();
    let late = late
        .clone()
        .find(|c| c["name"] == "lateWhileLowered")
        .unwrap();
    let failed: Vec<&String> = late["checks"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|c| c.1["status"] == "FAIL")
        .map(|c| c.0)
        .collect();
    assert_eq!(failed, ["zMax"]);
    for status in ["PASS", "FAIL", "INCONCLUSIVE"] {
        assert!(verdicts.iter().any(|v| v.0 == status), "{status}");
    }
}
