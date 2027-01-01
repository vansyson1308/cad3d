//! `hsa.scope/v1` of real models, held to its schema: which end is judged, what moves beside it, and
//! which joints nothing shows to be held. The model of two outputs is the mechanism of two strokes with
//! an eccentric disc, a roller, a slide and its guide drawn under it by hand, on the same shaft. The
//! gaps are worked out from the figures it was drawn with.

mod common;

use std::collections::BTreeSet;

use common::json_schema::fits;
use common::round10::read;
use common::{json_of, made, model};
use parametric::review::Examined;
use parametric::{scope, setting};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

fn two_outputs() -> Value {
    read("apps/parametric/tests/fixtures/round11/two-outputs.json")
}

fn scope_of(e: &Examined) -> Value {
    let v = scope::scope(&Ctx::new(), e).expect("not canceled");
    let v = v.expect("something moves");
    let s = read("docs/scope.v1.schema.json");
    assert_eq!(s["$id"], scope::SCHEMA);
    assert!(fits(&s, &s, &v), "{v:#}");
    v
}

/// The ids under `key` of each row.
fn ids<'a>(rows: &'a Value, key: &str) -> BTreeSet<&'a str> {
    let rows = rows.as_array().expect("rows").iter();
    rows.map(|r| r[key].as_str().expect("an id")).collect()
}

fn apart(v: &Value, joint: &str) -> f64 {
    let mut rows = v["support"].as_array().expect("rows").iter();
    let row = rows.find(|r| r["joint"] == joint).expect("the joint");
    assert_eq!(row["status"], "UNVERIFIED", "{joint}");
    row["apartMm"].as_f64().expect("measured")
}

/// Takes `ids` of the features and profiles of the frame away, and out of what is joined and cut.
fn without(v: &mut Value, ids: &[&str]) {
    let frame = &mut v["parts"]["frame"];
    for id in ids {
        for kind in ["features", "profiles"] {
            frame[kind].as_object_mut().expect("a map").remove(*id);
        }
        for list in ["/features/all/of", "/features/made/tools"] {
            let all = frame.pointer_mut(list).and_then(Value::as_array_mut);
            all.expect("a list").retain(|x| x != id);
        }
    }
}

const BESIDE: [&str; 3] = ["aux_cam", "aux_roller", "aux_slide"];

#[test]
fn a_second_output_is_told_as_not_judged_and_each_joint_by_its_name() {
    let v = scope_of(&made(&model(&two_outputs())));
    assert_eq!(
        v["judged"],
        json!({ "tool": "dau", "part": "tool", "frame": "khung" })
    );
    assert_eq!(ids(&v["notJudged"], "part"), BTreeSet::from(BESIDE));
    assert_eq!(
        v["notJudged"][2],
        json!({ "part": "aux_slide", "probes": ["phu"] })
    );
    let chain: Vec<&str> = v["chain"]
        .as_array()
        .expect("ids")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(chain.contains(&"tool") && chain.contains(&"shaft"));
    assert!(!chain.iter().any(|p| BESIDE.contains(p)));
    // Every joint that lets two parts move on each other, and no other.
    let m = two_outputs();
    let joints = m["motion"]["joints"].as_object().expect("joints");
    let loose: BTreeSet<&str> = joints
        .iter()
        .filter(|(_, j)| j["type"] != "fixed")
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(ids(&v["support"], "joint"), loose);
    assert!(loose.contains("guide_aux") && loose.contains("turn"));
    assert_eq!(v["machine"], "NOT_JUDGED");
    // Both are said to the user, by name.
    let said = v["says"].to_string();
    for id in BESIDE.iter().chain(&loose) {
        assert!(said.contains(id), "{id}");
    }
    // The slide is 0.1 mm smaller than its guide all round.
    assert!((apart(&v, "guide_aux") - 0.1).abs() < 1e-6);
}

/// The guide of the second output, moved from the frame onto another part of the mechanism, which
/// then carries the second slide about with it.
fn guided_on(part: &str) -> Value {
    let mut m = two_outputs();
    let there = |of: &Value| -> [f64; 3] {
        let at = &of["place"][0]["translate"];
        [0, 1, 2].map(|k| at[k].as_f64().unwrap_or_default())
    };
    let own = there(&m["occurrences"][part]);
    let guide = &mut m["motion"]["joints"]["guide_aux"]["base"];
    let at = guide["origin"].as_array().expect("a place");
    let at: Vec<f64> = (at.iter().zip(own))
        .map(|(v, o)| v.as_f64().expect("a number") - o)
        .collect();
    guide["on"] = json!(part);
    guide["origin"] = json!(at);
    m
}

/// A way through the joints from the shaft to the tool leads through the second output here, for its
/// slide hangs on a part that the tool goes by. The tool goes the same way without it all the same. The
/// cases are a file, so that a reader in another language can be held to them.
#[test]
fn a_second_output_that_rides_on_a_judged_part_is_not_judged() {
    let all = read("apps/parametric/tests/fixtures/round11/scope-cases.json");
    let sorted = |list: &Value| {
        let mut list = list.as_array().expect("a list").clone();
        list.sort_by_key(Value::to_string);
        list
    };
    let cases = all["cases"].as_object().expect("cases");
    assert_eq!(all["model"], "two-outputs.json");
    assert_eq!(cases.len(), 7);
    for (name, case) in cases {
        let mut m = two_outputs();
        for (at, v) in case["set"].as_object().expect("a map") {
            let (of, key) = at.rsplit_once('/').expect("a pointer");
            m.pointer_mut(of).expect("a place")[key] = v.clone();
        }
        if let Some(part) = name.strip_prefix("on_") {
            let [its, ours] = [&m, &guided_on(part)].map(|m| {
                let base = &m["motion"]["joints"]["guide_aux"]["base"];
                let at = [0, 1, 2].map(|k| base["origin"][k].as_f64().expect("a number"));
                (base["on"].clone(), at)
            });
            assert_eq!(its.0, ours.0, "{name}");
            assert!(
                (0..3).all(|k| (its.1[k] - ours.1[k]).abs() < 1e-9),
                "{name}"
            );
        }
        let e = made(&model(&m));
        assert!(
            e.study.as_ref().is_some_and(|s| s.solver.is_some()),
            "{name}"
        );
        let v = scope_of(&e);
        assert_eq!(v["judged"], case["scope"]["judged"], "{name}");
        for list in ["chain", "notJudged", "otherProbes"] {
            let (told, due) = (sorted(&v[list]), sorted(&case["scope"][list]));
            assert_eq!(told, due, "{name}: {list}");
        }
        for id in BESIDE {
            let said = v["says"][1].as_str();
            assert!(said.is_some_and(|s| s.contains(id)), "{name}");
        }
    }
}

/// On the lift the loop of the second output lies in no one plane, which the solver does not take. No
/// way is judged then, and it is not guessed what the tool hangs on: all that lies on a way is told.
#[test]
fn without_a_pose_the_chain_is_all_that_lies_on_the_way() {
    let e = made(&model(&guided_on("lift")));
    assert!(e.study.as_ref().is_some_and(|s| s.solver.is_none()));
    let v = scope_of(&e);
    let chain = v["chain"].as_array().expect("ids");
    assert!(
        BESIDE.iter().all(|id| chain.contains(&json!(id))),
        "{chain:?}"
    );
}

/// A point that is watched on a part the tool goes by is no end that anybody judged either.
#[test]
fn another_point_on_a_judged_part_is_told() {
    let mut m = two_outputs();
    let plain = scope_of(&made(&model(&m)));
    assert_eq!(plain["otherProbes"], json!([]));
    m["motion"]["probes"]["khuyu"] = json!({ "on": "slide_x", "in": "khung" });
    m["motion"]["probes"]["yen"] = json!({ "on": "khung" });
    let v = scope_of(&made(&model(&m)));
    assert_eq!(
        v["otherProbes"],
        json!([{ "probe": "khuyu", "part": "slide_x" }])
    );
    assert_eq!(v["notJudged"], plain["notJudged"]);
    assert!(v["says"].to_string().contains("khuyu (trên slide_x)"));
}

#[test]
fn without_the_second_output_nothing_is_left_beside_the_way() {
    let mut m = two_outputs();
    for id in BESIDE {
        m["occurrences"].as_object_mut().expect("a map").remove(id);
    }
    let motion = m["motion"].as_object_mut().expect("a map");
    for (kind, all) in motion {
        if let ("joints" | "contacts" | "probes", Some(o)) = (kind.as_str(), all.as_object_mut()) {
            o.retain(|k, _| !k.ends_with("_aux") && k != "phu");
        }
    }
    let v = scope_of(&made(&model(&m)));
    assert_eq!(v["notJudged"], json!([]));
    assert!(!v["says"].to_string().contains("Chưa chấm:"));
    // Without a target no end is judged, and all that moves is told.
    m.as_object_mut().expect("a map").remove("target");
    let v = scope_of(&made(&model(&m)));
    assert_eq!((&v["judged"], &v["chain"]), (&Value::Null, &json!([])));
    assert!(ids(&v["notJudged"], "part").is_superset(&BTreeSet::from(["shaft", "tool"])));
}

/// A guide or a bearing that is not there makes no fault, for nothing holds a joint to one. The joint
/// is UNVERIFIED with it and without it, so that nobody takes the one for more than the other.
#[test]
fn a_joint_whose_guide_or_bearing_is_gone_is_told_by_name() {
    let mut m = two_outputs();
    without(&mut m, &["aux_block", "way_aux"]);
    let e = made(&model(&m));
    let v = scope_of(&e);
    // From the top of the slide, 15.5 over its layer at -20, to the underside of the base at 0.
    assert!(
        (apart(&v, "guide_aux") - 4.5).abs() < 1e-6,
        "{}",
        apart(&v, "guide_aux")
    );
    assert!(
        v["says"]
            .to_string()
            .contains("guide_aux (hai bên cách nhau 4,5 mm)"),
        "{}",
        v["says"]
    );

    let mut m = two_outputs();
    without(&mut m, &["bearing"]);
    let v = scope_of(&made(&model(&m)));
    // The shaft still goes through the bore of the base with 0.1 mm of play, as it did before: a gap
    // that is small shows no bearing.
    let whole = scope_of(&made(&model(&two_outputs())));
    assert_eq!([apart(&v, "turn"), apart(&whole, "turn")], [0.1, 0.1]);
}

#[test]
fn a_slot_and_copies_of_a_pattern_fit_the_schema() {
    let s = read("docs/scope.v1.schema.json");
    let whole = scope_of(&made(&model(&two_outputs())));
    for (id, fit) in [
        ("peg.12", true),
        ("peg.", false),
        ("peg.123456", false),
        ("peg.a", false),
    ] {
        let mut v = whole.clone();
        v["notJudged"][0]["part"] = json!(id);
        assert_eq!(fits(&s, &s, &v), fit, "{id}");
    }

    let mut types = BTreeSet::new();
    for text in [
        include_str!("fixtures/two-slides.json"),
        include_str!("fixtures/post-between.json"),
        include_str!("fixtures/crank-rod-slide.json"),
        include_str!("fixtures/round10/one-cam.json"),
    ] {
        let v = scope_of(&made(&model(&json_of(text))));
        assert_eq!(v["judged"], Value::Null);
        types.extend(ids(&v["support"], "type").iter().map(|t| (*t).to_string()));
    }
    assert!(types.contains("pin_in_slot"));
}

#[test]
fn where_the_tool_ends_is_measured_on_its_solid() {
    let at = |m: &Value| {
        let e = made(&model(m));
        setting::setting(&Ctx::new(), &e).expect("not canceled")
    };
    let v = at(&two_outputs()).expect("a target");
    let face = &v["toolEnd"]["face"];
    assert_eq!(
        (&face["outline"], &face["diameterMm"]),
        (&json!("circle"), &json!(3.0))
    );
    assert_eq!(v["toolEnd"]["offSolidMm"], 0.0);
    // The tool points down at the work, and the block of the second guide goes 15 below it.
    assert_eq!(
        v["toolEnd"]["face"]["outwardInFrame"],
        json!([0.0, 0.0, -1.0])
    );
    assert_eq!(
        v["workSurface"],
        json!({ "z": 0.0, "inModel": false, "standingBottomOverItMm": -15.0 })
    );
}

/// A tip of another outline is that where the point is on it. Beside the tip the point lies in the same
/// plane and on nothing, and no width is told of it.
#[test]
fn a_point_beside_the_tip_ends_on_no_face() {
    let with = |edge: Value| {
        let mut m = two_outputs();
        m["parts"]["tool"]["profiles"]["point"]["loops"]["edge"] = edge;
        let e = made(&model(&m));
        let v = setting::setting(&Ctx::new(), &e).expect("not canceled");
        v.expect("a target")
    };
    let v = with(json!({ "polygon": [[-1, -2], [3, -2], [3, 2], [-1, 2]] }));
    let end = &v["toolEnd"];
    assert_eq!(end["offSolidMm"], 0.0);
    assert_eq!(
        (&end["face"]["outline"], &end["face"]["diameterMm"]),
        (&json!("other"), &Value::Null)
    );
    // Of both the nearest place is 2 from the point.
    for (edge, off) in [
        (
            json!({ "polygon": [[2, -2], [3, -2], [3, 2], [2, 2]] }),
            2.0,
        ),
        (
            json!({ "circle": { "center": [2.5, 0], "diameter": 1 } }),
            2.0,
        ),
    ] {
        let v = with(edge);
        assert_eq!(v["toolEnd"]["offSolidMm"], off);
        assert_eq!(v["toolEnd"]["face"], Value::Null);
        let says = v["says"][0].as_str().expect("words");
        assert!(says.starts_with("Không nhận ra mặt đầu nào"), "{says}");
    }
}
