//! A target sent to be made a mechanism of, and a mechanism held to its target: over HTTP, as the
//! page and the MCP server ask it.

mod common;

use common::person::{Person, json_of};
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

/// How far off the tool is at the angles that were asked for, in x and y and in z, by the places the
/// answer gives and by nothing it says of them.
fn farthest(answer: &Value) -> [f64; 2] {
    let at = |v: &Value, k: usize| v[k].as_f64().expect("a place");
    let all = answer["atAngles"].as_array().expect("angles").iter();
    all.fold([0.0, 0.0], |[xy, z], a| {
        let d = [0, 1, 2].map(|k| at(&a["reached"], k) - at(&a["wanted"], k));
        [f64::max(xy, d[0].hypot(d[1])), f64::max(z, d[2].abs())]
    })
}

/// That what the answer says of all its angles is what they come to.
fn told_as_they_are(answer: &Value) -> [f64; 2] {
    let far = farthest(answer);
    for (name, mm) in ["farthestXyMm", "farthestZMm"].into_iter().zip(far) {
        let says = answer["asked"][name].as_f64().expect("a figure");
        assert!((says - mm).abs() < 1e-12, "{name}: {says}, not {mm}");
    }
    far
}

/// Where the target wants the tool, worked out from its rows and the blend alone.
fn wanted(t: &Value, angle: f64) -> [f64; 3] {
    let at = |v: &Value| [0, 1, 2].map(|k| v[k].as_f64().expect("a place"));
    let a = angle.rem_euclid(360.0);
    let (mut from, mut start) = (0.0, at(&t["start"]["at"]));
    for s in t["segments"].as_array().expect("segments") {
        let (to, end) = (s["to"].as_f64().expect("an angle"), at(&s["at"]));
        if a < to {
            let u = (a - from) / (to - from);
            let s = 10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5);
            return [0, 1, 2].map(|k| start[k] + s * (end[k] - start[k]));
        }
        (from, start) = (to, end);
    }
    start
}

/// Farthest off in x and y over a turn whose step k is done at `due(k)` turns of the clock: `at` tells
/// where the tool is after each, and what is wanted goes by the clock.
fn by_the_clock(t: &Value, at: &[[f64; 3]], due: &dyn Fn(usize) -> f64) -> f64 {
    let n = at.len() - 1;
    let mut far = 0.0f64;
    for (k, p) in at.iter().enumerate() {
        let begins = if k == 0 { 0.0 } else { due(k) };
        let ends = if k == n { 1.0 } else { due(k + 1) };
        // The tool stands from one step to the next, so its worst is somewhere between: both ends,
        // and enough between them.
        for i in 0..=8 {
            let w = wanted(t, 360.0 * (begins + (ends - begins) * f64::from(i) / 8.0));
            far = far.max((p[0] - w[0]).hypot(p[1] - w[1]));
        }
    }
    far
}

/// Where the tool is at each step of a drive, in one answer: the places `tell` gives of the same
/// angles, of any turn and between any samples. A run whose steps come late is judged by them and
/// fails, and nothing of the design is another for it.
#[test]
fn a_run_that_is_late_is_off_and_the_design_stays_what_it_was() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let t = target();
    let made = ok(
        &s,
        "models/synthesize",
        &json!({ "target": t, "name": "Hai nét" }),
    );
    let id = made["id"].as_str().expect("an id").to_string();
    let check = format!("models/{id}/path");
    let before = ok(&s, &check, &json!({}));
    assert!(before.get("atGrid").is_none());

    let ask = json!({ "grid": { "from": -30.5, "num": 1601, "den": 7, "count": 9 } });
    let grid = ok(&s, &check, &ask)["atGrid"].clone();
    let angles: Vec<f64> = (0..9).map(|k| -30.5 + f64::from(k * 1601) / 7.0).collect();
    assert!(angles[8] > 1080.0);
    let told = ok(&s, &check, &json!({ "angles": angles, "tell": true }));
    let rows = grid["rows"].as_array().expect("rows");
    assert_eq!((rows.len(), &grid["count"]), (9, &json!(9)));
    for (row, a) in rows
        .iter()
        .zip(told["atAngles"].as_array().expect("angles"))
    {
        assert_eq!(*row, a["reached"], "at {}", a["angle"]);
    }
    for (bad, code) in [
        (
            json!({ "num": 9, "den": 80, "count": 6401 }),
            "limit_exceeded",
        ),
        (json!({ "num": 9, "den": 80, "count": 0 }), "limit_exceeded"),
        (json!({ "num": 9, "den": 0, "count": 3 }), "badRequest"),
    ] {
        let got = post(&s, &check, &json!({ "grid": bad }));
        assert_eq!(got.json()["error"]["code"], code, "{bad}");
    }

    // A turn of 3200 steps in time, and the same with those of 40 to 45 degrees 3 degrees late.
    let ask = json!({ "grid": { "num": 9, "den": 80, "count": 3201 } });
    let turn = ok(&s, &check, &ask);
    let at: Vec<[f64; 3]> = turn["atGrid"]["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| [0, 1, 2].map(|k| r[k].as_f64().expect("a place")))
        .collect();
    let on_time = |k: usize| k as f64 / 3200.0;
    let late = |k: usize| match on_time(k) * 360.0 {
        a if (40.0..45.0).contains(&a) => (a + 3.0).min(45.0) / 360.0,
        _ => on_time(k),
    };
    let (good, bad) = (
        by_the_clock(&t, &at, &on_time),
        by_the_clock(&t, &at, &late),
    );
    println!("in time {good:.6} mm, late {bad:.6} mm");
    assert!(good < 0.1, "{good}");
    assert!(bad > 0.1, "{bad}");
    let after = ok(&s, &check, &json!({}));
    for k in ["contentHash", "targetSha256", "proof", "summary"] {
        assert_eq!(after[k], before[k], "{k}");
    }
    let project = s.get(&format!("/api/models/{id}")).json();
    assert_eq!(project["contentHash"], made["contentHash"]);
    assert_eq!(project["version"], made["version"]);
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
    assert_eq!(one["asked"]["count"], 4);
    let [xy, z] = told_as_they_are(&one);
    assert!(xy > 0.0 && xy <= 0.1 && z <= 0.1, "{xy} {z}");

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
    let whole: Vec<f64> = (0..36).map(|k| f64::from(k) * 10.0).collect();
    let ask = json!({ "proposal": q, "angles": whole, "tell": true });
    let after = ok(&s, &path, &ask);
    // Of the angles that were asked for it is told as well how far off they are.
    assert!(told_as_they_are(&after)[0] > 1.0, "{}", after["asked"]);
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

/// The smooth step every segment goes by.
fn s(u: f64) -> f64 {
    u * u * u * (10.0 + u * (6.0 * u - 15.0))
}

/// For a picture both ways are told whole, at the same angles: the wanted one is the closed form, and
/// the one that is reached is what the solver says there and not the target again.
#[test]
fn both_ways_are_told_whole_for_a_picture() {
    let dir = Dir::new();
    let r = Running::plain(&dir);
    let ask = json!({ "target": target(), "name": "Hai nét" });
    let made = ok(&r, "models/synthesize", &ask);
    let id = made["id"].as_str().expect("an id");
    let of = &made["evaluation"]["target"];
    assert_eq!(of["sha256"], made["synthesis"]["targetSha256"]);
    assert_eq!(of["segments"], 10);

    let path = format!("models/{id}/path");
    let plain = ok(&r, &path, &json!({}));
    assert!(plain.get("way").is_none(), "it is told only where asked");
    let seen = ok(&r, &path, &json!({ "drawn": true }));
    assert_eq!(seen["proof"], plain["proof"]);
    let way = &seen["way"];
    let segments = way["segments"].as_array().expect("segments");
    assert_eq!(segments.len(), 10);
    let n = |v: &Value| v.as_f64().expect("a number");
    let three = |v: &Value| [0, 1, 2].map(|k| n(&v[k]));
    let rows = way["rows"].as_array().expect("rows");
    let mut before = f64::NEG_INFINITY;
    let mut worst = 0.0_f64;
    for row in rows {
        let row: Vec<f64> = row.as_array().expect("a row").iter().map(n).collect();
        assert_eq!(row.len(), way["columns"].as_array().expect("names").len());
        let a = row[0];
        assert!(a > before && (0.0..=360.0).contains(&a));
        before = a;
        let of = segments.iter().find(|q| a <= n(&q["to"])).expect("one");
        let (from, to) = (n(&of["from"]), n(&of["to"]));
        let (start, end) = (three(&of["start"]), three(&of["at"]));
        for k in 0..3 {
            let due = start[k] + s((a - from) / (to - from)) * (end[k] - start[k]);
            assert!((row[1 + k] - due).abs() < 2e-9, "{a}: {} {due}", row[1 + k]);
        }
        worst = worst.max((row[4] - row[1]).hypot(row[5] - row[2]));
    }
    // Every tenth of a degree and every end, once and at its own angle.
    assert_eq!(rows.len(), 3601);
    for q in segments {
        assert!(rows.iter().any(|r| r[0] == q["to"]), "{}", q["to"]);
    }
    let told = n(&seen["proof"]["checks"]["xyMax"]["worstMm"]);
    assert!(worst > 0.0 && worst <= told + 2e-9, "{worst} {told}");
    let some = json!({ "angles": [45.6, 217.3], "tell": true });
    let there = ok(&r, &path, &some);
    for at in there["atAngles"].as_array().expect("angles") {
        let here = |q: &&Value| (n(&q[0]) - n(&at["angle"])).abs() < 1e-9;
        let row = rows.iter().find(here).expect("it is on the grid");
        let reached = three(&at["reached"]);
        for k in 0..3 {
            assert!((n(&row[4 + k]) - reached[k]).abs() < 2e-9);
        }
    }
}

/// What is typed of a target on the page is the user's by the server's own word: that place, and no
/// other of the same target. Nothing the program found for it is: a mechanism that is brought whole
/// was not typed.
#[test]
fn a_place_typed_on_the_page_is_the_users_and_what_is_found_for_it_is_not() {
    let dir = Dir::new();
    let r = Running::plain(&dir);
    let ask = json!({ "target": target(), "name": "Hai nét" });
    let made = ok(&r, "models/synthesize", &ask);
    let id = made["id"].as_str().expect("an id");
    // Sent by a program that says nothing of where it is from.
    assert_ne!(made["valueOrigins"]["target"]["source"]["by"], "user");

    let mut t = target();
    t["segments"][1]["at"] = json!([-2, 1.5, 0]);
    let ask = json!({ "target": t, "project": id, "version": 1 });
    let person = Person::at(r.port);
    let q = person.send_to("models/synthesize", &ask);
    assert_eq!(q.status, 200, "{}", json_of(&q));
    let q = json_of(&q);
    let origins = &q["proposal"]["valueOrigins"];
    let source = &origins["target.segments.net_AB.xy"]["source"];
    assert_eq!(
        (&source["by"], &source["evidence"]["kind"]),
        (&json!("user"), &json!("page"))
    );
    let all = origins.as_object().expect("told of each");
    let typed = |v: &&Value| v["source"]["evidence"]["kind"] == "page";
    assert_eq!(all.values().filter(typed).count(), 1);
    assert_eq!(origins["target"]["source"]["by"], "unknown");

    // The same sent by a program that only takes the address of the page is nobody's.
    let q = r.post("/api/models/synthesize", &ask);
    assert_eq!(q.status, 200);
    let origins = q.json()["proposal"]["valueOrigins"].clone();
    assert_ne!(origins["target"]["source"]["evidence"]["kind"], "page");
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

/// The target with the end of its first stroke elsewhere.
fn moved(y: f64) -> Value {
    let mut t = target();
    t["segments"][1]["at"] = json!([-2, y, 0]);
    t
}

/// A mechanism with a bell that somebody put beside it and a longer shaft, applied: its id.
fn with_a_bell(s: &Running, name: &str) -> String {
    let ask = json!({
        "target": target(),
        "name": name,
        "sources": { "target.segments.*.xy": { "by": "user", "evidence": "bảng của đề" } },
    });
    let made = ok(s, "models/synthesize", &ask);
    let id = made["id"].as_str().expect("an id").to_string();
    let round = json!({ "loops": { "edge": { "circle": { "center": [0, 0], "diameter": 8 } } } });
    let bell = json!({
        "profiles": { "round": round },
        "features": { "made": { "op": "extrude", "profile": "round", "to": 3 } },
        "body": "made",
    });
    let set = json!({
        "parts.bell": bell,
        "occurrences.bell_1": { "part": "bell", "place": [{ "translate": [0, 0, 200] }] },
        "motion.ground": ["khung", "bell_1"],
        "parts.shaft.features.bar.from": -9.5,
    });
    let ask = json!({ "version": 1, "set": set });
    let q = ok(s, &format!("models/{id}/propose"), &ask);
    let ask = json!({ "proposal": q["proposal"]["id"], "version": 1 });
    ok(s, &format!("models/{id}/apply"), &ask);
    id
}

const LOST: [(&str, &str); 4] = [
    ("motion.ground", "changed"),
    ("occurrences.bell_1", "added"),
    ("parts.bell", "added"),
    ("parts.shaft.features.bar.from", "changed"),
];

fn lost(v: &Value) -> Vec<(&str, &str)> {
    let all = v["lost"].as_array().expect("a list").iter();
    all.map(|k| (text(&k["path"]), text(&k["change"])))
        .collect()
}

fn text(v: &Value) -> &str {
    v.as_str().expect("words")
}

/// The project as it is stored, without what goes on by itself.
fn stored(s: &Running, id: &str) -> Value {
    s.get(&format!("/api/models/{id}")).json()
}

/// What was put into a mechanism by hand is not taken away by a new one: nothing is put forward, and
/// each place is named. A project beside the old one is begun only where the call says so, with
/// nobody's yes, and the old one stays as it is to the last byte, over a restart too.
#[test]
fn a_new_mechanism_does_not_take_away_what_was_put_there_by_hand() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let id = with_a_bell(&s, "Có chuông");
    let now = stored(&s, &id);
    assert_eq!(
        now["evaluation"]["status"], "ready",
        "{}",
        now["evaluation"]["problems"]
    );
    let scan = scanned(&s, &id);
    assert_eq!(
        scan["conclusion"]["status"], "PASS",
        "{}",
        scan["conclusion"]
    );
    s.approve(&id, None);
    let version = stored(&s, &id)["version"].clone();
    let ask = json!({ "version": version, "name": "Có chuông", "contentHash": now["contentHash"] });
    ok(&s, &format!("models/{id}/revisions"), &ask);
    let before = stored(&s, &id);
    let version = &before["version"];
    assert_eq!(before["approval"]["state"], "approved");

    let ask = json!({ "target": moved(1.5), "project": id, "version": version });
    let no = post(&s, "models/synthesize", &ask);
    assert_eq!((no.status, no.code()), (409, "would_lose_work".into()));
    let e = no.json()["error"].clone();
    assert_eq!(lost(&e), LOST);
    assert_eq!(e["lostInAll"], 4);
    assert_eq!(e["limits"], json!([]));
    assert_eq!(e["contentHash"], before["contentHash"]);
    for (path, _) in LOST {
        assert!(text(&e["message"]).contains(path), "{}", e["message"]);
    }
    // A program that was allowed to touch held places was not allowed this.
    let mut freed = ask.clone();
    freed["unlock"] = json!(["parts.bell", "parts.shaft"]);
    assert_eq!(
        post(&s, "models/synthesize", &freed).code(),
        "would_lose_work"
    );
    assert_eq!(stored(&s, &id), before);
    assert_eq!(models(&s), 1);

    // Beside it, once that is what is asked for.
    let mut beside = ask.clone();
    beside["branch"] = json!("Đường mới");
    let new = post(&s, "models/synthesize", &beside);
    assert_eq!(new.status, 201, "{}", new.json());
    let new = new.json();
    assert_ne!(new["id"], id.as_str());
    assert_eq!(new["name"], "Đường mới");
    assert_eq!(
        (&new["version"], &new["approval"]["state"]),
        (&json!(1), &json!("pending"))
    );
    assert_eq!(new["revisions"], json!([]));
    let parts = new["draft"]["model"]["parts"].as_object().expect("parts");
    assert!(parts.contains_key("shaft") && !parts.contains_key("bell"));
    let from = &new["branchedFrom"];
    assert_eq!(from["project"], id.as_str());
    assert_eq!(&from["version"], version);
    assert_eq!(from["contentHash"], before["contentHash"]);
    assert_eq!(lost(&from["leftBehind"]), LOST);
    assert!(
        text(&new["draft"]["note"]).contains("parts.bell"),
        "{}",
        new["draft"]
    );
    // Who gave the places that stayed is known still, and nothing is said of the one that moved.
    let by = |path: &str| new["valueOrigins"][path]["source"]["by"].clone();
    let ids: Vec<String> = target()["segments"]
        .as_array()
        .expect("segments")
        .iter()
        .map(|g| text(&g["id"]).to_string())
        .collect();
    assert_eq!(by(&format!("target.segments.{}.xy", ids[2])), "user");
    assert_eq!(by(&format!("target.segments.{}.xy", ids[1])), "unknown");
    assert_eq!(stored(&s, &id), before);
    // The same call again makes no other.
    let again = post(&s, "models/synthesize", &beside).json();
    assert_eq!(
        (&again["id"], &again["already"]),
        (&new["id"], &json!(true))
    );
    assert_eq!(models(&s), 2);
    // The same mechanism under the same name, asked for beside another project, is not that one: it
    // would be told as made from where it was not.
    let ask = json!({ "target": target(), "name": "Dự án khác" });
    let other = text(&ok(&s, "models/synthesize", &ask)["id"]).to_string();
    let mut elsewhere = beside.clone();
    elsewhere["project"] = json!(other);
    elsewhere["version"] = json!(1);
    assert_eq!(
        post(&s, "models/synthesize", &elsewhere).code(),
        "nameTaken"
    );
    assert_eq!(models(&s), 3);
    let ask = json!({ "target": moved(1.5), "project": id, "version": version });

    let bytes = std::fs::read(dir.0.join("models").join(format!("{id}.json")));
    let bytes = bytes.expect("the file of the project");
    drop(s);
    let s = Running::plain(&dir);
    // What was found of it is worked out again, and tells how long that took.
    let mut after = stored(&s, &id);
    let first = before["evaluation"].clone();
    for of in ["contentHash", "status", "problems"] {
        assert_eq!(after["evaluation"][of], first[of]);
    }
    after["evaluation"] = first;
    assert!(after == before, "it is another after the restart");
    let after = std::fs::read(dir.0.join("models").join(format!("{id}.json")));
    assert!(after.expect("the file") == bytes);
    let there = stored(&s, text(&new["id"]));
    assert_eq!(
        (&there["contentHash"], &there["draft"]["note"]),
        (&new["contentHash"], &new["draft"]["note"])
    );
    assert_eq!(
        post(&s, "models/synthesize", &ask).code(),
        "would_lose_work"
    );
}

/// What the program itself wrote is replaced as before: also where the target was changed in the
/// project first, and where a change was made and taken back.
#[test]
fn a_mechanism_as_it_was_made_gives_way_to_a_new_one() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let ask = json!({ "target": target(), "name": "Sửa đường trước" });
    let id = text(&ok(&s, "models/synthesize", &ask)["id"]).to_string();
    let put = |set: Value, version: u64| {
        let ask = json!({ "version": version, "set": set });
        let q = ok(&s, &format!("models/{id}/propose"), &ask);
        let ask = json!({ "proposal": q["proposal"]["id"], "version": version });
        ok(&s, &format!("models/{id}/apply"), &ask);
    };
    let remade = |version: u64, limits: Value| {
        let ask =
            json!({ "target": moved(1.5), "project": id, "version": version, "limits": limits });
        post(&s, "models/synthesize", &ask)
    };
    put(json!({ "target": moved(1.5) }), 1);
    assert_eq!(remade(2, json!({})).status, 200);
    put(json!({ "parameters.phase_y.value": 10 }), 2);
    let no = remade(3, json!({}));
    assert_eq!(no.code(), "would_lose_work");
    assert_eq!(
        lost(&no.json()["error"]),
        [("parameters.phase_y.value", "changed")]
    );
    let back = json!({ "version": 3, "forward": false });
    ok(&s, &format!("models/{id}/step"), &back);
    assert_eq!(remade(4, json!({})).status, 200);
}

/// A size the user gave as a limit does not go back to the usual one because nobody spoke of it.
#[test]
fn a_limit_that_is_not_said_again_is_asked_about() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let ask = json!({ "target": target(), "name": "Cam dày", "limits": { "camThicknessMm": 8 } });
    let id = text(&ok(&s, "models/synthesize", &ask)["id"]).to_string();
    let mut ask = json!({ "target": moved(1.5), "project": id, "version": 1 });
    let no = post(&s, "models/synthesize", &ask);
    assert_eq!((no.status, no.code()), (409, "would_lose_work".into()));
    let e = no.json()["error"].clone();
    assert_eq!(lost(&e), []);
    assert_eq!(
        e["limits"],
        json!([{ "limit": "camThicknessMm", "was": 8.0, "now": 6.0 }])
    );
    for thick in [8, 6] {
        ask["limits"] = json!({ "camThicknessMm": thick });
        assert_eq!(post(&s, "models/synthesize", &ask).status, 200);
    }
}

/// Rollers the user has at hand show in the model, and a box it has to go into does not. The first is
/// asked about, and of the second it is told that the new one is larger, with both figures.
#[test]
fn a_radius_is_asked_about_and_a_room_that_is_outgrown_is_told() {
    let dir = Dir::new();
    let s = Running::plain(&dir);
    let begun = |name: &str, limits: Value| {
        let ask = json!({ "target": target(), "name": name, "limits": limits });
        let new = ok(&s, "models/synthesize", &ask);
        assert!(new["synthesis"].get("outgrown").is_none(), "of what?");
        text(&new["id"]).to_string()
    };
    let id = begun("Con lăn 14", json!({ "rollerRadiusMm": [7, 7] }));
    let mut ask = json!({ "target": moved(1.5), "project": id, "version": 1 });
    let no = post(&s, "models/synthesize", &ask);
    assert_eq!((no.status, no.code()), (409, "would_lose_work".into()));
    let e = no.json()["error"].clone();
    assert_eq!(
        (&e["lostInAll"], &e["limits"]),
        (
            &json!(0),
            &json!([{ "limit": "rollerRadiusMm", "was": 7.0, "now": 4.0 }])
        )
    );
    ask["limits"] = json!({ "rollerRadiusMm": [7, 7] });
    let made = ok(&s, "models/synthesize", &ask);
    let after = &made["proposal"]["draft"]["model"]["parameters"]["roller_r"]["value"];
    assert!(after.is_null() || after == &json!(7), "{after}");

    let id = begun("Hộp máy", json!({ "roomMm": [140, 88, 92] }));
    let mut far = target();
    for k in [6, 7] {
        far["segments"][k]["at"][0] = json!(14);
    }
    let mut ask = json!({ "target": far, "project": id, "version": 1 });
    let made = ok(&s, "models/synthesize", &ask)["synthesis"].clone();
    let grown = made["outgrown"].as_array().expect("figures");
    let room = grown.iter().find(|o| o["limit"] == "roomMm");
    let of = |k: &str| room.expect("the room")[k][0].as_f64().expect("a length");
    assert!(of("was") <= 140.0 && of("now") > 280.0, "{grown:?}");
    ask["limits"] = json!({ "roomMm": [140, 88, 92] });
    let no = post(&s, "models/synthesize", &ask);
    assert_eq!((no.status, no.code()), (422, "path_infeasible".into()));
}
