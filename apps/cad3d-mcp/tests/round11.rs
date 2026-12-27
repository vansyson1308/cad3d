//! What round 11 adds, through the tools alone: a second output that somebody drew by hand is never
//! dropped by a synthesis, a short answer hides nothing that is wrong, open or unproved, and a figure of
//! which one gave the size and another the place is never told as the user's as a whole.

mod common;
#[path = "../../parametric/tests/common/json_schema.rs"]
mod json_schema;
#[path = "../../parametric/tests/common/round10.rs"]
mod round10;

use std::collections::BTreeSet;

use common::{Agent, Dir};
use json_schema::fits;
use round10::{fixture, read};
use serde_json::{Value, json};

const MAKE: &str = "cad_path_synthesize";
const CHECK: &str = "cad_path_check";
/// What was put into the mechanism of two strokes by hand, by its place in the model.
const ADDED: [&str; 16] = [
    "motion.contacts.axle_aux",
    "motion.contacts.key_aux",
    "motion.joints.axle_aux",
    "motion.joints.guide_aux",
    "motion.joints.key_aux",
    "motion.joints.push_aux",
    "motion.probes.phu",
    "occurrences.aux_cam",
    "occurrences.aux_roller",
    "occurrences.aux_slide",
    "parts.aux_cam",
    "parts.aux_slide",
    "parts.frame.features.aux_block",
    "parts.frame.features.way_aux",
    "parts.frame.profiles.aux_block",
    "parts.frame.profiles.way_aux",
];
/// And what of the mechanism itself was changed for it.
const ALTERED: [&str; 3] = [
    "parts.frame.features.all.of",
    "parts.frame.features.made.tools",
    "parts.shaft.features.bar.from",
];

fn two_outputs() -> Value {
    read("apps/parametric/tests/fixtures/round11/two-outputs.json")
}

fn set<'a>(all: &'a Value, key: &str) -> BTreeSet<&'a str> {
    let rows = all.as_array().expect("rows").iter();
    rows.map(|r| r[key].as_str().expect("a word")).collect()
}

fn ids(all: &Value) -> BTreeSet<&str> {
    let rows = all.as_array().expect("ids").iter();
    rows.map(|r| r.as_str().expect("an id")).collect()
}

/// The mechanism of the shared exercise with the second output put into it, as somebody does it who has
/// no other tool: made, proposed whole and applied.
async fn with_second(a: &Agent) -> Value {
    let ask = json!({ "name": "Hai đầu ra", "target": fixture("two-strokes.target.json") });
    let made = a.call(MAKE, ask).await.value;
    let id = &made["project"];
    let ask = json!({ "project": id, "version": made["version"], "model": two_outputs() });
    let put = a.call("cad_propose", ask).await.value;
    let ask = json!({ "project": id, "version": put["baseVersion"], "proposal": put["proposal"] });
    a.call("cad_apply", ask).await;
    a.call("cad_open", json!({ "project": id })).await.value
}

#[tokio::test(flavor = "multi_thread")]
async fn a_synthesis_never_drops_what_somebody_added() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let now = with_second(&a).await;
    let mut target = fixture("two-strokes.target.json");
    // Point C, which a stroke ends at and a lift goes up from.
    for k in [2, 3] {
        target["segments"][k]["at"][1] = json!(1.25);
    }
    let mut ask = json!({ "project": now["project"], "version": now["version"], "target": target });
    let no = a.refused(MAKE, ask.clone()).await;
    assert_eq!(no["code"], "would_lose_work");
    let lost = no["lost"].as_array().expect("rows");
    let of = |change: &str| -> BTreeSet<&str> {
        let rows = lost.iter().filter(|r| r["change"] == change);
        rows.map(|r| r["path"].as_str().expect("a place")).collect()
    };
    assert_eq!(of("added"), BTreeSet::from(ADDED));
    assert_eq!(of("changed"), BTreeSet::from(ALTERED));
    assert_eq!((lost.len(), &no["lostInAll"]), (19, &json!(19)));
    // No held place is in the way, so a word on those changes nothing.
    let mut again = ask.clone();
    again["unlockPaths"] = json!(["parts"]);
    assert_eq!(a.refused(MAKE, again).await["code"], "would_lose_work");
    let open = json!({ "project": now["project"] });
    assert_eq!(
        a.call("cad_open", open.clone()).await.value["draft"],
        now["draft"]
    );

    // Beside it, once the user wants it so, and once only.
    ask["branchName"] = json!("Hai đầu ra, điểm C cao hơn");
    let beside = a.call(MAKE, ask.clone()).await.value;
    assert_ne!(beside["project"], now["project"]);
    assert!(beside["proposal"].is_null());
    let from = &beside["branchedFrom"];
    assert_eq!(
        [&from["project"], &from["version"], &from["contentHash"]],
        [&now["project"], &now["version"], &now["contentHash"]]
    );
    assert_eq!(from["leftBehind"]["lost"], no["lost"]);
    let twice = a.call(MAKE, ask).await.value;
    assert_eq!(
        [&twice["project"], &twice["already"]],
        [&beside["project"], &json!(true)]
    );
    let there = json!({ "project": beside["project"] });
    let there = a.call("cad_open", there).await.value;
    assert_eq!(there["approval"]["state"], "pending");
    assert_eq!(there["revisions"], json!([]));
    assert_eq!(there["scope"]["notJudged"], json!([]));
    let after = a.call("cad_open", open).await.value;
    assert_eq!(
        [&after["version"], &after["contentHash"]],
        [&now["version"], &now["contentHash"]]
    );
    a.stop().await;
}

/// The very same questions, short and not: what is wrong, open or unproved is in both.
#[tokio::test(flavor = "multi_thread")]
async fn a_short_answer_is_smaller_and_hides_nothing_that_is_open() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let now = with_second(&a).await;
    let id = &now["project"];
    let short = short_of;
    let schema = read("docs/scope.v1.schema.json");
    assert!(fits(&schema, &schema, &now["scope"]));
    let is_short_of = |brief: &Value, whole: &Value| {
        let (s, w) = (&brief["scopeShort"], &whole["scope"]);
        assert_eq!(ids(&s["notJudged"]), set(&w["notJudged"], "part"));
        assert_eq!(ids(&s["otherProbes"]), set(&w["otherProbes"], "probe"));
        assert_eq!(ids(&s["unverifiedJoints"]), set(&w["support"], "joint"));
        assert_eq!(ids(&s["assumptions"]), set(&w["assumptions"], "code"));
        for k in ["judged", "machine", "says"] {
            assert_eq!(s[k], w[k], "{k}");
        }
        assert!(brief["leftOut"].as_array().is_some_and(|l| !l.is_empty()));
    };

    let ask = json!({ "project": id });
    let (whole, brief) = (&now, a.call("cad_open", short(&ask)).await.value);
    is_short_of(&brief, whole);
    for k in ["version", "contentHash", "status", "approval", "revisions"] {
        assert_eq!(brief[k], whole[k], "{k}");
    }
    assert!(brief.to_string().len() * 5 < whole.to_string().len());

    let angles: Vec<u32> = (0..24).map(|k| k * 15).collect();
    let ask = json!({ "project": id, "angles": angles });
    let whole = a.call("cad_motion_solve", ask.clone()).await.value;
    let brief = a.call("cad_motion_solve", short(&ask)).await.value;
    for (b, w) in brief["poses"]
        .as_array()
        .expect("poses")
        .iter()
        .zip(whole["poses"].as_array().expect("poses"))
    {
        for k in ["angle", "solved", "limits", "residualMm", "poseHash"] {
            assert_eq!(b[k], w[k], "{k}");
        }
        let ends = |p: &Value| -> Vec<Value> {
            p["probes"]
                .as_array()
                .expect("probes")
                .iter()
                .map(|p| json!([p["id"], p["at"]]))
                .collect()
        };
        assert_eq!(ends(b), ends(w));
    }
    for k in ["summary", "problems", "notChecked"] {
        assert_eq!(brief[k], whole[k], "{k}");
    }
    assert!(brief.to_string().len() * 5 < whole.to_string().len());

    // No pose of it is wrong. One joint past a bound of its own is told in both.
    let mut m = two_outputs();
    m["motion"]["joints"]["guide_aux"]["max"] = json!(-1);
    let ask = json!({ "project": id, "version": now["version"], "model": m });
    let whole = a.call("cad_propose", ask.clone()).await.value;
    let brief = a.call("cad_propose", short(&ask)).await.value;
    for k in ["status", "warnings", "contentHash", "changedFigures"] {
        assert_eq!(brief[k], whole[k], "{k}");
    }
    for k in ["blocking", "problems", "undetermined", "motion"] {
        assert_eq!(brief["evaluation"][k], whole["evaluation"][k], "{k}");
    }
    let ask = json!({ "project": id, "proposal": whole["proposal"], "angles": [0, 90, 180] });
    let whole = a.call("cad_motion_solve", ask.clone()).await.value;
    let brief = a.call("cad_motion_solve", short(&ask)).await.value;
    // At 0 the slide is where it was drawn, 5 + 19 from the shaft, and at 180 it is 10 nearer.
    assert_eq!(whole["poses"][0]["limits"], "exceeded");
    assert_eq!(brief["poses"][0]["limits"], "exceeded");
    assert_eq!(brief["poses"][0]["joints"], whole["poses"][0]["joints"]);
    assert!(brief["poses"][2]["joints"].is_null() && brief["poses"][2]["limits"] == "within");
    a.stop().await;
}

/// A mechanism that keeps to its way and breaks a limit all the same: the short answer names the layer,
/// the joints and the angles as the long one does, and does not say that the tool leaves its target.
#[tokio::test(flavor = "multi_thread")]
async fn a_short_word_on_a_way_says_why_it_fails() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let ask = json!({ "name": "Dốc", "target": fixture("two-strokes.target.json") });
    let made = a.call(MAKE, ask).await.value;
    let id = &made["project"];
    let ask = json!({ "project": id, "version": made["version"], "set": { "parameters.pressure_max.value": 5 } });
    let put = a.call("cad_propose", ask).await.value;
    let ask = json!({ "project": id, "proposal": put["proposal"] });
    let whole = a.call(CHECK, ask.clone()).await.value;
    let brief = a.call(CHECK, short_of(&ask)).await.value;
    let layers = whole["proof"]["layers"].as_object().expect("layers");
    assert_eq!(layers["contact"]["status"], "FAIL");
    assert_eq!(layers["nominal"]["status"], "PASS");
    for (name, l) in layers {
        assert_eq!(brief["layers"][name], l["status"], "{name}");
        let codes = brief["layerCodes"].get(name).cloned();
        assert_eq!(codes.unwrap_or(json!([])), l["codes"], "{name}");
    }
    assert_eq!(brief["whys"]["contact"], layers["contact"]["why"]);
    let all = whole["proof"]["problems"].as_array().expect("problems");
    assert_eq!(all.len(), 3);
    assert_eq!(brief["problemsInAll"], 3);
    for (b, w) in brief["problems"]
        .as_array()
        .expect("problems")
        .iter()
        .zip(all)
    {
        assert_eq!([&b["code"], &b["path"]], [&w["code"], &w["path"]]);
        assert_eq!(b["angle"], w["details"]["angle"]);
        assert!(b["angle"].is_number());
    }
    for v in [&whole, &brief] {
        let next = v["next"].as_str().expect("words");
        assert!(
            next.contains("pressure angle") && !next.contains("leaves its target"),
            "{next}"
        );
    }
    a.stop().await;
}

/// The same question, for a short answer.
fn short_of(ask: &Value) -> Value {
    let mut ask = ask.clone();
    ask["brief"] = json!(true);
    ask
}

#[tokio::test(flavor = "multi_thread")]
async fn a_size_of_the_user_about_a_place_of_the_agent_is_told_part_by_part() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let size = json!({ "by": "user", "evidence": "khung chữ rộng 8 mm" });
    let origin = json!({ "by": "agent", "evidence": "đặt giữa bàn" });
    let mixed = json!({ "by": "mixed", "parts": { "size": size, "origin": origin } });
    let made = |sources: Value| json!({ "name": "Nguồn hai bên", "target": fixture("two-strokes.target.json"), "sources": sources });
    let v = a
        .call(MAKE, made(json!({ "target.segments.net_AB.xy": mixed })))
        .await
        .value;
    let open = a
        .call("cad_open", json!({ "project": v["project"] }))
        .await
        .value;
    for v in [&v, &open] {
        let rows = v["targetSources"].as_array().expect("rows");
        let has = |r: &&Value| {
            r["places"]
                .as_array()
                .is_some_and(|p| p.contains(&json!("segments.net_AB.xy")))
        };
        let row = rows.iter().find(has).expect("the place");
        // An old reader sees the agent's, and never the user's.
        assert_eq!(row["by"], "agent");
        assert_eq!(row["parts"]["size"]["by"], "user");
        assert_eq!(row["parts"]["origin"]["by"], "agent");
        assert!(!rows.iter().any(|r| r["by"] == "user"));
    }
    // One giver of all is no mix, and what an agent chose is not handed in as the user's.
    let one = json!({ "by": "mixed", "parts": { "size": size, "origin": size } });
    let alone = json!({ "by": "mixed", "parts": { "size": size } });
    let kept = open["targetSources"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["parts"].is_object());
    let words = &kept.expect("the row")["evidence"];
    let as_users = json!({ "by": "user", "evidence": words });
    for bad in [one, alone, as_users] {
        let no = a
            .refused(MAKE, made(json!({ "target.segments.net_AB.xy": bad })))
            .await;
        assert_eq!(no["code"], "invalid_sources", "{no:#}");
    }
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_easily_mistaken_is_told_before_it_is_asked() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let can = a
        .call("cad_capabilities", json!({ "topic": "path" }))
        .await
        .value;
    let path = [&can["path"], &can["projectKinds"][0]["path"]];
    let path = path
        .into_iter()
        .find(|p| p.is_object())
        .expect("what there is of paths");
    let told = path["conventions"].as_object().expect("conventions");
    let keys: BTreeSet<&str> = told.keys().map(String::as_str).collect();
    let due = [
        "toolEnd",
        "base",
        "turning",
        "rollers",
        "return",
        "homing",
        "figures",
        "oneTarget",
    ];
    assert_eq!(keys, BTreeSet::from(due));
    // The size it tells of the end is the one that is measured on the solid.
    let ask = json!({ "name": "Đo đầu", "target": fixture("two-strokes.target.json") });
    let made = a.call(MAKE, ask).await.value;
    let v = a
        .call(CHECK, json!({ "project": made["project"], "brief": true }))
        .await
        .value;
    assert_eq!(v["setting"], made["setting"]);
    let wide = v["setting"]["toolEnd"]["face"]["diameterMm"]
        .as_f64()
        .expect("round");
    assert!(
        told["toolEnd"]
            .as_str()
            .is_some_and(|t| t.contains(&format!("{wide} mm")))
    );
    // The base ends at the lowest height the tool reaches, as is told.
    assert_eq!(v["setting"]["workSurface"]["standingBottomOverItMm"], 0.0);
    a.stop().await;
}
