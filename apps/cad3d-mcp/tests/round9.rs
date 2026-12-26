//! What is told to Mạch Lab in docs/round9-contract.json of joints and motion, held to what the
//! programs answer as docs/round8-contract.json is.
//!
//! With CONTRACT_OUT set to a file, the examples as they came out are written there, and with them
//! the limits.

mod common;

use common::contract::{Mask, Record, codes, due, same, told};
use common::{Agent, Dir};
use parametric::problem::CODES;
use plate_studio::motion_api::limits;
use serde_json::{Value, json};

const CONTRACT: &str = "round9-contract.json";

#[tokio::test(flavor = "multi_thread")]
async fn every_example_is_answered_as_it_says() {
    let c = told(CONTRACT);
    let dir = Dir::new();
    let a = Agent::start(&dir, "claude-code").await;
    let at = format!("http://127.0.0.1:{}/", a.port().await);
    let mut r = Record {
        a: &a,
        mask: Mask {
            words: vec![(at, "http://127.0.0.1:41999/")],
        },
        all: Vec::new(),
    };

    let create = json!({ "name": "Culit một con trượt", "model": c["model"] });
    let made = r.call("create", "cad_create_model", create).await;
    let (id, version) = (made["project"].clone(), made["version"].clone());
    let hash = made["contentHash"].clone();
    let solve = "cad_motion_solve";
    let ask = |more: Value| {
        let mut all = json!({ "project": id });
        for (k, v) in more.as_object().expect("arguments") {
            all[k] = v.clone();
        }
        all
    };
    r.call("mechanism", solve, ask(json!({}))).await;
    let named = json!({ "version": version, "contentHash": hash, "angles": [90, 0, 37.5], "transforms": true });
    r.call("poses", solve, ask(named)).await;
    let turn = json!({ "range": { "from": 0, "to": 360, "step": 1 }, "offset": 120, "limit": 2 });
    r.call("range", solve, ask(turn)).await;
    let tried = json!({ "angles": [0, 90], "geometry": true });
    r.call("geometry", solve, ask(tried)).await;
    r.refused("outOfRange", solve, ask(json!({ "angles": [30, 400] })))
        .await;
    let old = json!({ "contentHash": "0".repeat(64), "angles": [30] });
    r.refused("stale", solve, ask(old)).await;
    let fine = json!({ "range": { "from": 0, "to": 360, "step": 0.01 } });
    r.refused("tooMany", solve, ask(fine)).await;

    // What is wrong with a mechanism can be put forward and looked at, and is told by its joint.
    for (name, set) in [
        ("underconstrained", json!({ "motion.joints.pin": null })),
        ("travelExceeded", json!({ "motion.joints.guide.max": 9 })),
        (
            "contradiction",
            json!({ "motion.joints.stop": { "type": "fixed", "base": { "on": "frame" }, "moving": { "on": "slide" } } }),
        ),
    ] {
        let q = r
            .call(
                name,
                "cad_propose",
                ask(json!({ "version": version, "set": set })),
            )
            .await;
        let of = json!({ "proposal": q["proposal"], "angles": [0, 90] });
        r.call(&format!("{name}Solved"), solve, ask(of)).await;
    }
    let missing = json!({ "version": version, "set": { "motion.joints.pin.slot.on": "slider" } });
    r.refused("unknownPart", "cad_propose", ask(missing)).await;
    let mut without = c["model"].clone();
    without.as_object_mut().expect("a model").remove("motion");
    let whole = json!({ "version": version, "model": without });
    r.refused("blockDropped", "cad_propose", ask(whole)).await;

    let all = json!(r.all);
    if let Ok(to) = std::env::var("CONTRACT_OUT") {
        let out = json!({ "limits": limits(), "examples": all });
        std::fs::write(to, serde_json::to_string_pretty(&out).expect("JSON")).expect("written");
    }
    let told = c["examples"].as_array().expect("a list");
    for (t, r) in told.iter().zip(all.as_array().expect("a list")) {
        same(t["name"].as_str().unwrap_or_default(), t, r, &[]);
    }
    assert_eq!(told.len(), r.all.len());
    a.stop().await;
}

#[test]
fn its_limits_and_codes_are_those_of_the_program() {
    let c = told(CONTRACT);
    assert_eq!(c["motion"], limits());
    let mut all = codes(&told("round8-contract.json")["codes"]["problems"]);
    let new = codes(&c["codes"]["problems"]);
    assert!(all.is_disjoint(&new));
    all.extend(new);
    assert_eq!(all, due(&CODES));
}
