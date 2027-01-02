//! What is told to Mạch Lab in docs/round9-contract.json of joints and motion, held to what the
//! programs answer as docs/round8-contract.json is.
//!
//! With CONTRACT_OUT set to a file, the examples as they came out are written there, and with them
//! the limits.

mod common;

use common::contract::{Mask, Record, codes, due, same, told};
use common::{Agent, Dir};
use parametric::journey::FAULTS;
use parametric::problem::CODES;
use plate_studio::motion_api::limits;
use plate_studio::verdict::{self, Verdict, verdict};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const CONTRACT: &str = "round9-contract.json";

/// What answers tell since then, besides. Programs were told to pass over names they do not know.
const SINCE: [&str; 9] = [
    "next",
    "sourcesSha256",
    "conclusion",
    "sources.json",
    "wayWhenApproved",
    "assumptions",
    "sources",
    "mesh",
    "scope",
];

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

    // What the shapes are for, asked for and not met: it can be looked at and not approved.
    let need = json!({ "schema": "hsa.requirements/v1", "holes": {
        "bore": { "title": "Lỗ trục xuyên suốt", "part": "frame", "kind": "through_hole", "count": 1, "diameter": 10.2, "edge": 5 },
        "screws": { "title": "Bốn lỗ bắt vít", "part": "frame", "kind": "through_hole", "count": 4, "diameter": 3.4 },
    } });
    let asked = json!({ "version": version, "set": { "requirements": need } });
    r.call("unmet", "cad_propose", ask(asked)).await;

    // The whole way, not only the angles that were looked at.
    let scan = "cad_motion_scan";
    let named = json!({ "version": version, "contentHash": hash });
    let found = r.call("scan", scan, ask(named)).await;
    assert_eq!(found["scan"]["state"], "done");
    let part = json!({ "from": 0, "to": 90, "limit": 0 });
    r.call("scanPart", scan, ask(part)).await;
    // A stop on the frame that the slide is over only while it is further back than 9.5 of its 10.
    let stop = json!([[-19, -5], [-16.5, -5], [-16.5, 5], [-19, 5]]);
    let set = json!({
        "parts.frame.profiles.stop": { "loops": { "edge": { "polygon": stop } } },
        "parts.frame.features.stop": { "op": "extrude", "profile": "stop", "from": -1, "to": 8.4 },
        "parts.frame.features.all.of": ["base", "left", "right", "stop"],
    });
    let q = json!({ "version": version, "set": set });
    let q = r.a.call("cad_propose", ask(q)).await.value;
    let found = json!({ "proposal": q["proposal"], "limit": 1 });
    let found = r.call("scanOverlap", scan, ask(found)).await;
    let hit = &found["result"]["pairs"][0]["overlaps"][0];
    let begins = (-0.95_f64).acos().to_degrees();
    for (edge, due) in [("first", begins), ("last", 360.0 - begins)] {
        let [lo, hi] = [0, 1].map(|k| hit[edge][k].as_f64().expect("an angle"));
        assert!(lo <= due && due <= hi && hi - lo < 0.01, "{edge}: {hit}");
    }
    let outside = json!({ "from": 0, "to": 400 });
    r.refused("scanOutside", scan, ask(outside)).await;
    let gone = json!({ "scan": "s-none" });
    r.refused("scanGone", scan, ask(gone)).await;

    // Files of it: of what a person approved, or marked as not passed.
    let export = "cad_motion_export";
    let few = json!({ "from": 0, "to": 360, "step": 90 });
    let draft = json!({ "contentHash": hash, "range": few });
    r.refused("notApproved", export, ask(draft.clone())).await;
    let mut wrong = draft;
    wrong["diagnostic"] = json!(true);
    r.call("diagnostic", export, ask(wrong)).await;
    let now = r.a.approved(id.as_str().expect("an id"), None).await;
    let save = json!({ "version": now["version"], "name": "Bản đầu", "contentHash": hash });
    r.call("save", "cad_save_revision", ask(save)).await;
    let files = json!({ "revision": "R1", "contentHash": hash, "range": few, "steps": [0, 37.5] });
    let pack = r.call("export", export, ask(files)).await;
    let path = pack["artifact"]["file"].as_str().expect("a path");
    let bytes = std::fs::read(path).expect("the package");
    let (v, said) = verdict(&bytes, None, &Ctx::new());
    assert_eq!(v, Verdict::Pass, "{said:#}");
    let args = json!(["verify", "PACKAGE.zip", "--json"]);
    r.keep("verify", "plate-studio", &args, "answer", &said);

    let all = json!(r.all);
    if let Ok(to) = std::env::var("CONTRACT_OUT") {
        let out = json!({ "limits": limits(), "examples": all });
        std::fs::write(to, serde_json::to_string_pretty(&out).expect("JSON")).expect("written");
    }
    let told = c["examples"].as_array().expect("a list");
    for (t, r) in told.iter().zip(all.as_array().expect("a list")) {
        same(t["name"].as_str().unwrap_or_default(), t, r, &SINCE);
    }
    assert_eq!(told.len(), r.all.len());
    a.stop().await;
}

/// Lays `more` over `v`, name by name; null takes a name away.
fn over(v: &mut Value, more: &Value) {
    match more {
        Value::Object(all) => {
            for (k, to) in all {
                if to.is_null() {
                    v.as_object_mut().expect("an object").remove(k);
                } else {
                    over(&mut v[k], to);
                }
            }
        }
        _ => *v = more.clone(),
    }
}

#[test]
fn its_limits_and_codes_are_those_of_the_program() {
    let c = told(CONTRACT);
    // What came since is told in the contract of round 10, to be laid over this.
    let mut now = c["motion"].clone();
    over(
        &mut now,
        &told("round10-contract.json")["motionSince"]["motion"],
    );
    assert_eq!(now, limits());
    let mut all = codes(&told("round8-contract.json")["codes"]["problems"]);
    let new = codes(&c["codes"]["problems"]);
    assert!(all.is_disjoint(&new));
    all.extend(new);
    all.extend(codes(&told("round10-contract.json")["codes"]["problems"]));
    assert_eq!(all, due(&CODES));
    assert_eq!(codes(&c["codes"]["package"]), due(&FAULTS));
    let mut all = codes(&told("round8-contract.json")["codes"]["verify"]);
    all.extend(codes(&c["codes"]["verify"]));
    assert_eq!(all, due(&verdict::CODES));
}
