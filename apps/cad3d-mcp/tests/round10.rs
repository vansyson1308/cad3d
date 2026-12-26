//! From a wanted way of a tool to a mechanism with one shaft and back to where that mechanism really
//! goes, by the tools alone, as docs/round10-contract.json tells it.

mod common;
#[path = "../../parametric/tests/common/json_schema.rs"]
mod json_schema;
#[path = "../../parametric/tests/common/round10.rs"]
mod round10;

use common::contract::{codes, due};
use common::{Agent, Dir};
use parametric::problem::{CODES, of_paths};
use round10::{contract, fixture, proof_breaks, shaped};
use serde_json::{Value, json};

const MAKE: &str = "cad_path_synthesize";
const CHECK: &str = "cad_path_check";
const LAYERS: [&str; 4] = ["freedom", "nominal", "contact", "clearance"];

fn layers(proof: &Value) -> [&str; 4] {
    LAYERS.map(|l| proof["layers"][l]["status"].as_str().expect("a status"))
}

/// A proof keeps to its schema and to every rule there is for proofs.
fn sound(proof: &Value) {
    assert!(shaped("hsa.path-proof/v1", proof), "{proof}");
    assert_eq!(proof_breaks(proof), None, "{proof}");
}

/// The scan of the whole turn of a draft, waited for.
async fn scanned(a: &Agent, id: &Value) -> Value {
    let mut now = a
        .call("cad_motion_scan", json!({ "project": id }))
        .await
        .value;
    for _ in 0..20 {
        if now["scan"]["state"] == "done" {
            return now;
        }
        let ask = json!({ "project": id, "scan": now["scan"]["id"], "waitSeconds": 20 });
        now = a.call("cad_motion_scan", ask).await.value;
    }
    panic!("no end of the scan: {}", now["scan"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_shared_exercise_by_the_tools_alone() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let target = fixture("two-strokes.target.json");
    let words = "đề bài vòng 10";
    let ask = json!({
        "name": "Hai nét",
        "target": target,
        "sources": { "target": { "by": "user", "evidence": words } },
    });
    let made = a.call(MAKE, ask.clone()).await.value;
    let long = made.to_string().len();
    println!("{MAKE} answers {long} B");
    assert!(long < 14_000, "{long}");
    let id = &made["project"];
    assert_eq!(made["status"], "synthesized");
    assert_eq!(made["reviewStatus"], "ready", "{}", made["problems"]);
    assert!(made["proposal"].is_null());
    assert_eq!(made["cams"].as_array().expect("cams").len(), 3);
    assert_eq!(
        made["valueOrigins"]["target"]["source"]["evidence"]["words"],
        words
    );
    // Whatever the program chose has a value, a limit and a reason, and is not said to be the user's.
    for c in made["chosen"].as_array().expect("figures") {
        assert!(c["why"].is_string() && c["limitBy"] == "program", "{c}");
    }
    let again = a.call(MAKE, ask).await.value;
    assert_eq!((&again["already"], &again["project"]), (&json!(true), id));

    // Any angle of any turn, each on its own.
    let angles = [0.0, 37.3, 725.0, 11.0];
    let solved = a
        .call(
            "cad_motion_solve",
            json!({ "project": id, "angles": angles }),
        )
        .await
        .value;
    let asked = json!({ "project": id, "angles": angles, "tell": true });
    let found = a.call(CHECK, asked).await.value;
    sound(&found["proof"]);
    assert_eq!(
        layers(&found["proof"]),
        ["PASS", "PASS", "PASS", "BLOCKED"],
        "{}",
        found["proof"]["layers"]
    );
    for k in 0..angles.len() {
        // The two tools tell of the same pose, and the tool is where the probe is.
        let (one, other) = (&found["atAngles"][k], &solved["poses"][k]);
        assert_eq!(one["poseHash"], other["poseHash"], "{k}");
        let probes = other["probes"].as_array().expect("probes");
        let tool = probes.iter().find(|p| p["id"] == target["tool"]);
        assert_eq!(one["reached"], tool.expect("the tool")["at"], "{k}");
    }

    let scan = scanned(&a, id).await;
    assert_eq!(scan["conclusion"]["status"], "PASS", "{}", scan["result"]);
    assert_eq!(scan["result"]["way"]["targetSha256"], made["targetSha256"]);
    let all = a.call(CHECK, json!({ "project": id })).await.value;
    let long = all.to_string().len();
    println!("{CHECK} answers {long} B");
    assert!(long < 14_000, "{long}");
    sound(&all["proof"]);
    assert_eq!(layers(&all["proof"]), ["PASS"; 4]);
    assert_eq!(all["proof"]["contentHash"], made["contentHash"]);
    assert_eq!(all["proof"]["target"]["sha256"], made["targetSha256"]);
    assert_eq!(all["proof"]["physicallyMeasured"], false);

    // One cam turned alone, the target as it was: another way, and it is told where and by which cam.
    let opened = a.call("cad_open", json!({ "project": id })).await.value;
    let phase = made["cams"][0]["phase"].as_str().expect("a place");
    let ask = json!({ "project": id, "version": opened["version"], "set": { phase: 10 } });
    let q = a.call("cad_propose", ask).await.value;
    let turn: Vec<f64> = (0..36).map(|k| f64::from(k) * 10.0).collect();
    let ask = json!({ "project": id, "proposal": q["proposal"], "angles": turn });
    let off = a.call(CHECK, ask).await.value;
    sound(&off["proof"]);
    // The figure for the angles that were asked for is no better than the check's own by the way.
    assert_eq!(off["asked"]["count"], 36);
    let far = off["asked"]["farthestXyMm"].as_f64().expect("a figure");
    assert!(far > 0.1, "{}", off["asked"]);
    assert_eq!(off["targetSha256"], made["targetSha256"]);
    assert_eq!(off["proof"]["status"], "FAIL");
    let wrong = off["proof"]["problems"].as_array().expect("problems");
    let wrong = wrong.iter().find(|p| p["code"] == "path_off_target");
    let cams = &wrong.expect("it is off")["details"]["cams"];
    assert_eq!(cams[0]["cam"], made["cams"][0]["part"], "{cams}");
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_be_is_told_with_its_place_and_leaves_no_project() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let target = fixture("two-strokes.target.json");
    // From E back to A within 6 degrees, on a cam no wider than 90 mm.
    let mut fast = target.clone();
    fast["segments"][8]["to"] = json!(246);
    let ask = json!({ "name": "Không thể", "target": fast, "limits": { "camDiameterMm": 90 } });
    let e = a.refused(MAKE, ask).await;
    assert_eq!(e["code"], "path_infeasible");
    let p = &e["problems"][0];
    assert_eq!(p["details"]["segment"]["id"], "ve_A");
    for k in ["angle", "pressureAngleDeg", "limitDeg", "segmentDegAtLeast"] {
        assert!(p["details"][k].is_number(), "{k}: {p}");
    }
    // Every wrong target of the fixture is refused as itself.
    let bad = fixture("bad-targets.json");
    for case in bad["cases"].as_array().expect("cases") {
        let mut t = target.clone();
        for (path, to) in case["set"].as_object().expect("a set") {
            put(&mut t, path, to);
        }
        let e = a
            .refused(MAKE, json!({ "name": "Không thể", "target": t }))
            .await;
        assert_eq!(e["code"], "invalid_target", "{case}");
        let said = e["problems"].as_array().expect("problems").iter();
        let said: Vec<Value> = said.map(|p| json!([p["code"], p["path"]])).collect();
        assert_eq!(json!(said), case["due"], "{}", case["name"]);
    }
    let ask = json!({ "name": "Không thể", "target": target, "limits": { "camDiameterMm": 1 } });
    assert_eq!(a.refused(MAKE, ask).await["code"], "invalid_limits");
    let ask = json!({ "target": target });
    assert_eq!(a.refused(MAKE, ask).await["code"], "badRequest");
    let all = a.call("cad_list_projects", Value::Null).await.value;
    assert_eq!(all["projects"], json!([]));
    a.stop().await;
}

/// Puts `to` at the dotted `path` of `v`; null takes away what is there.
fn put(v: &mut Value, path: &str, to: &Value) {
    let (up, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut at = v;
    for k in up.split('.').filter(|k| !k.is_empty()) {
        at = match k.parse::<usize>() {
            Ok(i) => &mut at[i],
            Err(_) => &mut at[k],
        };
    }
    match (last.parse::<usize>(), to) {
        (Ok(i), _) => at[i] = to.clone(),
        (Err(_), Value::Null) => {
            at.as_object_mut().expect("an object").remove(last);
        }
        (Err(_), _) => at[last] = to.clone(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tools_and_the_capability_are_as_they_are_told() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let c = contract();
    let tools = a.tools().await;
    for name in [MAKE, CHECK] {
        let tool = tools.iter().find(|t| t.name == name).expect("the tool");
        let has = json!(tool.input_schema);
        let has: Vec<&String> = has["properties"]
            .as_object()
            .expect("names")
            .keys()
            .collect();
        let told = c["tools"][name]["arguments"].as_object().expect("names");
        let told: Vec<&str> = told.keys().flat_map(|k| k.split(", ")).collect();
        for k in &told {
            assert!(has.iter().any(|h| h == k), "{name} takes no {k}");
        }
        assert_eq!(has.len(), told.len(), "{name}: {has:?}");
    }
    let can = a.call("cad_capabilities", Value::Null).await.value;
    let kinds = can["projectKinds"].as_array().expect("kinds");
    let kind = kinds.iter().find(|k| k["kind"] == "parametric");
    let path = &kind.expect("parametric projects")["path"];
    assert_eq!(path["target"], "hsa.path-target/v1");
    assert_eq!(path["proof"], "hsa.path-proof/v1");
    assert_eq!(path["tools"], json!([MAKE, CHECK]));
    assert_eq!(path["limits"]["target"], c["target"]["limits"]);
    assert_eq!(path["limits"]["targetBytes"], c["limits"]["targetBytes"]);
    assert_eq!(
        path["limits"]["anglesPerCheck"],
        c["limits"]["anglesPerCheck"]
    );
    assert_eq!(path["assembly"], "hsa.assembly/v1");
    assert_eq!(
        codes(&path["packageFaults"]),
        due(&parametric::handed::FAULTS)
    );
    let limits = &path["limits"]["synthesis"]["limits"];
    assert_eq!(codes(limits), codes(&c["tools"][MAKE]["synthesisLimits"]));
    // Every code is told once: here those of cams and paths, beside it all others.
    let (here, beside) = (
        codes(&path["problemCodes"]),
        codes(&kind.expect("it is there")["problemCodes"]),
    );
    assert_eq!(here, due(of_paths()));
    assert_eq!(here, codes(&c["codes"]["problems"]));
    assert!(here.is_disjoint(&beside));
    assert_eq!(here.union(&beside).count(), CODES.len());
    a.stop().await;
}
