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
use round10::{contract, fixture, proof_breaks, read, shaped};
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
    // What is judged and what not, and where the tool and the work are, round 11 asked to be told with
    // it: that is held to a length of its own, and all else to the one it had before.
    let long = all.to_string().len();
    let beside = all["scope"].to_string().len() + all["setting"].to_string().len();
    println!("{CHECK} answers {long} B, of which scope and setting {beside} B");
    assert!(beside < 4_500, "{beside}");
    assert!(long - beside < 14_000, "{long}, {beside}");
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
    let round11 = read("docs/round11-contract.json");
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
        // What round 11 has beside them is told in its own contract, which changes no byte of this.
        let since = round11["tools"][name].as_object();
        let since = since.into_iter().flatten().map(|(k, _)| k.as_str());
        let told: Vec<&str> = told
            .keys()
            .flat_map(|k| k.split(", "))
            .chain(since)
            .collect();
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
    assert_eq!(path["limits"]["gridPerCheck"], c["limits"]["gridPerCheck"]);
    assert_eq!(path["assembly"], "hsa.assembly/v1");
    assert_eq!(path["summary"], c["summary"]["schema"]);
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

/// A target of as many segments as there may be, whose ends one source gave: each is told, for a
/// reader that finds a place in no row has to take it for one of which nothing is known.
#[tokio::test(flavor = "multi_thread")]
async fn no_place_of_a_long_target_is_left_out() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    // A slow way round a circle in 60 strokes, then up, back over it, down and still.
    let round = |k: i32| {
        let u = f64::from(k) * std::f64::consts::TAU / 61.0;
        [u.cos(), u.sin()].map(|v| (v * 400.0).round() / 1e3)
    };
    let mut segments: Vec<Value> = (1..=60)
        .map(|k| {
            let [x, y] = round(k);
            json!({ "id": format!("n{k}"), "kind": "draw", "to": 4 * k, "at": [x, y, 0] })
        })
        .collect();
    let [x, y] = round(60);
    segments.extend([
        json!({ "id": "len", "kind": "lift", "to": 270, "at": [x, y, 2.5] }),
        json!({ "id": "ve", "kind": "travel", "to": 315, "at": [0.4, 0, 2.5] }),
        json!({ "id": "xuong", "kind": "lower", "to": 350, "at": [0.4, 0, 0] }),
        json!({ "id": "dung", "kind": "dwell", "to": 360, "at": [0.4, 0, 0] }),
    ]);
    let mut target = fixture("two-strokes.target.json");
    target["start"] = json!({ "angle": 0, "at": [0.4, 0, 0] });
    target["segments"] = json!(segments);
    let words = json!({ "by": "agent", "evidence": "chia đều" });
    let ask = json!({ "name": "Vòng dài", "target": target, "sources": { "target.segments.*.to": words, "target.segments.*.xy": words } });
    let made = a.call(MAKE, ask).await.value;
    let open = json!({ "project": made["project"] });
    for v in [&made, &a.call("cad_open", open).await.value] {
        let rows = v["targetSources"].as_array().expect("rows");
        let places = |r: &Value| r["places"].as_array().expect("places").clone();
        let all: Vec<Value> = rows.iter().flat_map(places).collect();
        assert_eq!(all.len(), 3 + 64 * 4 + 2 + 6 + 2);
        let theirs = rows.iter().find(|r| r["by"] == "agent").expect("a row");
        // All ends but the last, which is where the turn begins, and the points of what is drawn or
        // travelled to.
        assert_eq!(places(theirs).len(), 63 + 61);
    }
    println!("{MAKE} answers {} B of 64 segments", made.to_string().len());
    a.stop().await;
}

/// What is asked for is told by itself: what there is of paths without all else, and of a project
/// what a person may have changed. Without the word for it each answer is what it was.
#[tokio::test(flavor = "multi_thread")]
async fn what_is_wanted_of_a_long_answer_is_told_alone() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let whole = a.call("cad_capabilities", Value::Null).await.value;
    // Not all of the answer: the rest names folders of this machine, which are as long as they are.
    let size = |v: &Value| v["projectKinds"].to_string().len();
    let mut long = vec![size(&whole)];
    let kinds = whole["projectKinds"].as_array().expect("kinds");
    for topic in ["plate", "lightdock", "digit", "parametric", "path"] {
        let v = a
            .call("cad_capabilities", json!({ "topic": topic }))
            .await
            .value;
        assert_eq!(v["workbench"]["url"], whole["workbench"]["url"]);
        let kind = if topic == "path" { "parametric" } else { topic };
        let of = kinds.iter().find(|k| k["kind"] == kind).expect("told");
        let [one] = &v["projectKinds"].as_array().expect("kinds")[..] else {
            panic!("{}", v["projectKinds"]);
        };
        match topic {
            "path" => assert_eq!(one["path"], of["path"]),
            _ => assert_eq!(one, of),
        }
        long.push(size(&v));
    }
    assert!(long[5] * 4 < long[0], "{long:?}");

    let ask = json!({ "name": "Hai nét", "target": fixture("two-strokes.target.json") });
    let id = a.call(MAKE, ask).await.value["project"].clone();
    let open = a.call("cad_open", json!({ "project": id })).await.value;
    let ask = json!({ "project": id, "brief": true });
    let brief = a.call("cad_open", ask).await.value;
    for k in [
        "version",
        "contentHash",
        "approval",
        "status",
        "revisions",
        "undo",
    ] {
        assert_eq!(brief[k], open[k], "{k}");
    }
    assert!(open["draft"].get("model").is_some() && brief["draft"].get("model").is_none());
    long.extend([open.to_string().len(), brief.to_string().len()]);

    // The way as a whole, then without its proof, then with a turn of steps.
    let check = |more: Value| {
        let mut ask = more;
        ask["project"] = id.clone();
        a.call(CHECK, ask)
    };
    let all = check(json!({})).await.value;
    let brief = check(json!({ "brief": true })).await.value;
    assert_eq!(brief["summary"], all["summary"]);
    assert!(all["proof"].is_object() && brief.get("proof").is_none());
    // Short as it is, it hides nothing that is open: each layer by its status, and what nothing looked
    // at. None of that is in `unchecked` of the summary, which is of limits alone.
    let layers = all["proof"]["layers"].as_object().expect("layers");
    assert_eq!(layers.len(), 7);
    for (name, l) in layers {
        assert_eq!(brief["layers"][name], l["status"], "{name}");
    }
    assert_eq!(brief["layers"]["timing"], "BLOCKED");
    assert_eq!(brief["notChecked"], all["proof"]["notChecked"]);
    assert!(!brief["notChecked"].as_array().expect("told").is_empty());
    assert_eq!(brief["summary"]["unchecked"], json!([]));
    let steps = json!({ "brief": true, "grid": { "num": 9, "den": 5, "count": 200 } });
    let steps = check(steps).await.value;
    assert_eq!(steps["atGrid"]["rows"].as_array().map(Vec::len), Some(200));
    long.extend([&all, &brief, &steps].map(|v| v.to_string().len()));
    println!("whole, each topic, open, brief, check, brief, 200 steps: {long:?} B");
    // The scope stands whole in the short answer too, as it does in the long one: see there.
    let beside = brief["scope"].to_string().len() + brief["setting"].to_string().len();
    assert_eq!(brief["scope"], all["scope"]);
    assert!(beside < 4_500, "{beside}");
    assert!(long[9] - beside < 6_000, "{long:?}, {beside}");

    // The words of the contract are those of the answers.
    let c = contract();
    let columns = all["summary"]["segments"]["columns"].as_array();
    let columns: Vec<&str> = (columns.expect("columns").iter())
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(c["summary"]["segments"]["columns"], columns.join(", "));
    let words = c["summary"]["checks"]["stands"].as_object().expect("words");
    for one in all["summary"]["checks"].as_array().expect("checks") {
        let stands = one["stands"].as_str().expect("a word");
        assert!(words.contains_key(stands), "{stands}");
    }
    a.stop().await;
}

/// A target that travels at the very height it has to keep: told when it is made that this will not
/// be proved, then that it is neither passed nor failed, and both times that the level is the user's.
#[tokio::test(flavor = "multi_thread")]
async fn a_level_without_room_is_told_as_that_and_never_to_be_lowered() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let made = async |name: &str, clear: f64, up: f64| {
        let mut t = fixture("two-strokes.target.json");
        t["levels"]["clear"] = json!(clear);
        for at in std::iter::once("/start/at/2".to_string())
            .chain((0..10).map(|k| format!("/segments/{k}/at/2")))
        {
            let z = t.pointer_mut(&at).expect("a height");
            if *z != 0.0 {
                *z = json!(up);
            }
        }
        let made = a
            .call(MAKE, json!({ "name": name, "target": t }))
            .await
            .value;
        let ask = json!({ "project": made["project"], "brief": true });
        (made, a.call(CHECK, ask).await.value)
    };
    let next = |v: &Value| v["next"].as_str().expect("words").to_string();
    let (at, found) = made("Đúng mức", 2.5, 2.5).await;
    assert_eq!(
        at["travel"],
        json!({ "leastMm": 2.5, "clearMm": 2.5, "roomMm": 0.0 })
    );
    for v in [&at, &found] {
        assert!(next(v).contains("Never lower levels.clear"), "{}", next(v));
    }
    assert_eq!(found["summary"]["unproved"], json!(["zClear"]));
    assert_eq!(found["summary"]["broken"], json!([]));
    // What it says to do is enough: the travel higher by a few hundredths, the level as it was.
    let (over, found) = made("Cao hơn mức", 2.5, 2.53).await;
    assert!(!next(&over).contains("levels.clear"), "{}", next(&over));
    assert_eq!(found["summary"]["unproved"], json!([]));
    assert_eq!(found["summary"]["broken"], json!([]));
    a.stop().await;
}

/// Who gave a target told place by place, as the capability says it is done: its own example taken
/// as it stands, and the answer short enough to be read.
#[tokio::test(flavor = "multi_thread")]
async fn who_gave_each_place_of_a_target_is_told_as_the_capability_says() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "thử").await;
    let can = a.call("cad_capabilities", Value::Null).await.value;
    let kinds = can["projectKinds"].as_array().expect("kinds");
    let kind = kinds.iter().find(|k| k["kind"] == "parametric");
    let example = &kind.expect("parametric projects")["path"]["sources"]["example"];
    let mut target = fixture("two-strokes.target.json");
    target["segments"][1]["id"] = json!("ab");
    target["segments"][8]["id"] = json!("back");
    let ask = json!({ "name": "Hai nét", "target": target, "sources": example });
    let made = a.call(MAKE, ask).await.value;
    let rows = made["targetSources"].as_array().expect("rows").clone();
    let of = |by: &str| -> Vec<&str> {
        let theirs = rows.iter().filter(|r| r["by"] == by);
        let places = theirs.flat_map(|r| r["places"].as_array().expect("places"));
        let mut all: Vec<&str> = places.filter_map(Value::as_str).collect();
        all.sort_unstable();
        all
    };
    assert_eq!(
        of("user"),
        ["segments.ab.kind", "segments.ab.xy", "start.xy"]
    );
    // Nine kinds, nine angles, and the heights of the two lifts, which no other place gives.
    assert_eq!(of("agent").len(), 9 + 9 + 2);
    assert_eq!(of("default"), ["law", "turn"]);
    assert!(of("derived").contains(&"segments.back.xy"));
    assert!(of("unknown").contains(&"segments.net_BC.xy"));
    // Every place stands in one row, and those that a source has in common stand together.
    let all: usize = rows
        .iter()
        .map(|r| r["places"].as_array().expect("places").len())
        .sum();
    assert_eq!(all, 3 + 10 * 4 + 2 + 6 + 2);
    assert!(rows.len() < 12, "{}", rows.len());
    assert_eq!(rows[0]["by"], "unknown");
    // The parameters are told beside it as before, and the whole target as what it is.
    let origins = made["valueOrigins"].as_object().expect("told");
    assert!(!origins.keys().any(|k| k.starts_with("target.")));
    assert_eq!(origins["target"]["source"]["by"], "unknown");
    let long = made.to_string().len();
    println!("{MAKE} answers {long} B");
    assert!(long < 14_000, "{long}");

    // The same told by the project, and one place said anew without a new design.
    let id = &made["project"];
    let opened = a.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!(opened["targetSources"], made["targetSources"]);
    let user = json!({ "by": "user", "evidence": "point C of their drawing" });
    let said = json!({ "target.segments.net_BC.xy": user });
    let ask = json!({ "project": id, "version": 1, "sources": said });
    let q = a.call("cad_propose", ask).await.value;
    assert_eq!(q["contentHash"], made["contentHash"]);
    let of_c = |v: &Value| {
        let rows = v["targetSources"].as_array().expect("rows").clone();
        let mut has = rows.iter().filter(|r| {
            let places = r["places"].as_array().expect("places");
            places.contains(&json!("segments.net_BC.xy"))
        });
        has.next().expect("one row")["by"].clone()
    };
    assert_eq!(of_c(&q), "user");
    let ask = json!({ "project": id, "proposal": q["proposal"], "version": 1 });
    a.call("cad_apply", ask).await;
    let opened = a.call("cad_open", json!({ "project": id })).await.value;
    assert_eq!(of_c(&opened), "user");
    let ask =
        json!({ "project": id, "version": 2, "sources": { "target.segments.net_XY.to": user } });
    let e = a.refused("cad_propose", ask).await;
    assert_eq!(e["code"], "invalid_sources");
    assert_eq!(e["problems"][0]["code"], "no_such_parameter");
    a.stop().await;
}
