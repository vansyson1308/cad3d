//! A target sent to be made a mechanism of, and a mechanism held to its target: over HTTP, as the
//! page and the MCP server ask it.

mod common;

use common::{Dir, Got, Running};
use serde_json::{Value, json};

const TWO_STROKES: &str =
    include_str!("../../parametric/tests/fixtures/round10/two-strokes.target.json");

fn target() -> Value {
    serde_json::from_str(TWO_STROKES).expect("JSON")
}

fn post(s: &Running, path: &str, body: &Value) -> Got {
    s.program("mcp:thử", "1", "POST", path, body)
}

fn ok(s: &Running, path: &str, body: &Value) -> Value {
    let got = post(s, path, body);
    let text = String::from_utf8_lossy(&got.body).into_owned();
    assert!(got.status < 300, "{path}: {} {text}", got.status);
    got.json()
}

fn models(s: &Running) -> usize {
    let all = s.get("/api/models").json();
    all["models"].as_array().expect("a list").len()
}

fn codes(v: &Value) -> Vec<String> {
    let all = v["problems"].as_array().expect("problems");
    all.iter()
        .map(|p| p["code"].as_str().expect("a code").into())
        .collect()
}

/// The status of each layer that is the mechanism's own.
fn layers(proof: &Value) -> [&str; 4] {
    ["freedom", "nominal", "contact", "clearance"]
        .map(|l| proof["layers"][l]["status"].as_str().expect("a status"))
}

/// The scan of the whole way of the draft, waited for.
fn scanned(s: &Running, id: &str) -> Value {
    let begun = ok(
        s,
        &format!("models/{id}/motion/scan"),
        &json!({ "wait": { "seconds": 20 } }),
    );
    let scan = begun["scan"]["id"].as_str().expect("an id").to_string();
    let mut now = begun;
    for _ in 0..20 {
        if now["scan"]["state"] == "done" {
            return now;
        }
        let path = format!("models/{id}/motion/scan/{scan}");
        now = ok(s, &path, &json!({ "seconds": 20 }));
    }
    panic!("no end of the scan: {}", now["scan"]);
}

#[test]
fn a_target_becomes_a_project_whose_tool_is_shown_to_keep_to_it() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let words = "bảng góc và điểm người dùng gửi";
    let ask = json!({
        "target": target(),
        "name": "Hai nét",
        "limits": { "camDiameterMm": 90, "pressureAngleDeg": 30 },
        "sources": {
            "target": { "by": "user", "evidence": words },
            "limits.pressureAngleDeg": { "by": "user", "evidence": "người dùng nói 30 độ" },
        },
    });
    let made = ok(&s, "models/synthesize", &ask);
    let id = made["id"].as_str().expect("an id").to_string();
    let told = &made["synthesis"];
    assert_eq!(told["status"], "synthesized");
    assert_eq!(
        made["evaluation"]["status"], "ready",
        "{}",
        made["evaluation"]["problems"]
    );
    assert_eq!(made["approval"]["state"], "pending");
    // Who gave what goes with the project, and what the program chose is not the user's.
    let from = |path: &str| &made["valueOrigins"][path]["source"];
    assert_eq!(from("target")["by"], "user");
    assert_eq!(from("target")["evidence"]["words"], words);
    assert_eq!(from("parameters.pressure_max")["by"], "user");
    assert_eq!(from("parameters.roller_r")["by"], "agent");
    let phases: Vec<&str> = told["cams"]
        .as_array()
        .expect("cams")
        .iter()
        .map(|c| c["phase"].as_str().expect("a place"))
        .collect();
    assert_eq!(
        phases,
        ["x", "y", "z"].map(|a| format!("parameters.phase_{a}.value"))
    );

    // Asked again it is the same project.
    let again = post(&s, "models/synthesize", &ask);
    assert_eq!(again.status, 200);
    assert_eq!(again.json()["already"], true);
    assert_eq!(again.json()["id"], id.as_str());
    assert_eq!(models(&s), 1);

    // Before the solids were looked at over the whole turn nothing is called passed.
    let path = format!("models/{id}/path");
    let angles = [0.05, 123.457, 483.457, -236.543];
    let one = ok(&s, &path, &json!({ "angles": angles, "tell": true }));
    assert_eq!(layers(&one["proof"]), ["PASS", "PASS", "PASS", "BLOCKED"]);
    assert_eq!(one["proof"]["status"], "BLOCKED");
    assert_eq!(one["proof"]["physicallyMeasured"], false);
    assert_eq!(one["proof"]["project"], id.as_str());
    assert!(one["proof"]["revision"].is_null());
    assert_eq!(one["targetSha256"], told["targetSha256"]);
    // The same place in each of three turns is one pose.
    let at = one["atAngles"].as_array().expect("angles");
    assert_eq!(at.len(), 4);
    assert_eq!(at[1]["poseHash"], at[2]["poseHash"]);
    assert_eq!(at[1]["reached"], at[3]["reached"]);
    assert!(one["asked"]["farthestXyMm"].as_f64().expect("a figure") <= 0.1);

    assert_eq!(scanned(&s, &id)["conclusion"]["status"], "PASS");
    let all = ok(&s, &path, &json!({}));
    assert_eq!(layers(&all["proof"]), ["PASS"; 4]);
    assert_eq!(all["proof"]["status"], "PASS");
    assert!(all["atAngles"].is_null());
    // Asking wrote nothing.
    let now = s.get(&format!("/api/models/{id}")).json();
    assert_eq!(now["version"], made["version"]);
}

#[test]
fn one_cam_turned_alone_leaves_the_target_and_is_told_so() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let made = ok(
        &s,
        "models/synthesize",
        &json!({ "target": target(), "name": "Lệch pha" }),
    );
    let id = made["id"].as_str().expect("an id");
    let phase = made["synthesis"]["cams"][1]["phase"]
        .as_str()
        .expect("a place");
    let q = ok(
        &s,
        &format!("models/{id}/propose"),
        &json!({ "version": 1, "set": { phase: 10 } }),
    );
    let q = q["proposal"]["id"].as_str().expect("an id");
    let path = format!("models/{id}/path");
    let before = ok(&s, &path, &json!({}));
    let after = ok(&s, &path, &json!({ "proposal": q }));
    assert_eq!(layers(&before["proof"])[1], "PASS");
    assert_eq!(layers(&after["proof"])[1], "FAIL");
    assert_eq!(after["proof"]["status"], "FAIL");
    assert_eq!(after["targetSha256"], before["targetSha256"]);
    // The worst place is told, and it is farther off than any tolerance.
    let worst = |v: &Value| {
        v["proof"]["checks"]["xyMax"]["worstMm"]
            .as_f64()
            .expect("a figure")
    };
    assert!(
        worst(&before) < 0.1 && worst(&after) > 0.1,
        "{}",
        after["proof"]["worst"]
    );
    let codes = &after["proof"]["layers"]["nominal"]["codes"];
    assert!(
        codes
            .as_array()
            .expect("codes")
            .contains(&json!("path_off_target"))
    );
}

#[test]
fn a_moved_point_is_a_proposal_that_changes_nothing_until_it_is_applied() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let made = ok(
        &s,
        "models/synthesize",
        &json!({ "target": target(), "name": "Sửa điểm" }),
    );
    let id = made["id"].as_str().expect("an id");
    let mut t = target();
    // B of the first stroke goes a little up; the segment after it still begins there.
    t["segments"][1]["at"] = json!([-2, 1.5, 0]);
    let ask = json!({ "target": t, "project": id, "version": 1 });
    let q = ok(&s, "models/synthesize", &ask);
    assert_eq!(q["synthesis"]["status"], "synthesized");
    assert_ne!(
        q["synthesis"]["targetSha256"],
        made["synthesis"]["targetSha256"]
    );
    let now = s.get(&format!("/api/models/{id}")).json();
    assert_eq!(now["version"], 1);
    assert_eq!(now["contentHash"], made["contentHash"]);
    let applied = ok(
        &s,
        &format!("models/{id}/apply"),
        &json!({ "proposal": q["proposal"]["id"], "version": 1 }),
    );
    assert_eq!(applied["contentHash"], q["proposal"]["contentHash"]);
    // The project went on: what was made for version 1 is refused before anything is looked for.
    let late = post(&s, "models/synthesize", &ask);
    assert_eq!((late.status, late.code()), (409, "conflict".into()));
}

#[test]
fn what_cannot_be_done_is_refused_with_its_place_and_leaves_nothing() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let sent = |body: Value| post(&s, "models/synthesize", &body);

    let mut open = target();
    open["segments"][9]["to"] = json!(350);
    let got = sent(json!({ "target": open, "name": "a" }));
    assert_eq!((got.status, got.code()), (422, "invalid_target".into()));
    assert_eq!(codes(&got.json()["error"]), ["target_open"]);

    let mut fast = target();
    // From E back to A in 6 degrees rather than 90, and the rest of the turn at rest.
    fast["segments"][8]["to"] = json!(246);
    let got = sent(json!({ "target": fast, "name": "a", "limits": { "camDiameterMm": 90 } }));
    assert_eq!((got.status, got.code()), (422, "path_infeasible".into()));
    let first = got.json()["error"]["problems"][0].clone();
    assert_eq!(first["code"], "pressure_angle_exceeded");
    assert_eq!(first["details"]["segment"]["id"], "ve_A");

    for (more, code) in [
        (
            json!({ "limits": { "camDiameterMm": 5 } }),
            "invalid_limits",
        ),
        (json!({ "limits": { "wheels": 5 } }), "invalid_limits"),
        (json!({ "budget": { "candidates": 0 } }), "invalid_limits"),
        (
            json!({ "sources": { "limits.gapMm": { "by": "user", "evidence": "x" } } }),
            "invalid_sources",
        ),
        (json!({ "project": "a-000000000000" }), "badRequest"),
        (json!({ "approved": true }), "badRequest"),
    ] {
        let mut body = json!({ "target": target(), "name": "a" });
        for (k, v) in more.as_object().expect("an object") {
            body[k] = v.clone();
        }
        let got = sent(body);
        assert_eq!(got.code(), code, "{more}");
    }
    assert_eq!(models(&s), 0);
}

#[test]
fn a_model_without_a_target_has_nothing_to_be_held_to() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let still = json!({
        "schema": "hsa.parametric-model/v1",
        "parts": { "pin": {
            "profiles": { "disc": { "loops": { "rim": { "circle": { "diameter": 12 } } } } },
            "features": { "rod": { "op": "extrude", "profile": "disc", "to": 30 } },
            "body": "rod",
        } },
        "occurrences": { "pin": { "part": "pin" } },
    });
    let made = ok(&s, "models", &json!({ "name": "Chốt", "model": still }));
    let id = made["id"].as_str().expect("an id");
    let got = post(&s, &format!("models/{id}/path"), &json!({}));
    assert_eq!((got.status, got.code()), (422, "no_motion".into()));
    let many = json!({ "angles": vec![0.0; 362] });
    let got = post(&s, &format!("models/{id}/path"), &many);
    assert_eq!((got.status, got.code()), (422, "limit_exceeded".into()));
    assert_eq!(s.get("/api/meta").json()["path"], "hsa.path-target/v1");
}
