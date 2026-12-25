//! What a model is refused for: each by its code and its place, with nothing put right in silence
//! and nothing built in its stead.

mod common;

use common::*;
use parametric::edit::edited;
use parametric::model::Model;
use parametric::problem::{Problem, Severity};
use parametric::resolve::resolve;
use serde_json::{Value, json};

/// The stand changed at `path`, and what is said of it.
fn told(changes: &[(&str, Value)]) -> Vec<Problem> {
    match edited(&stand(), &set(changes)) {
        Err(p) => p,
        Ok(m) => made(&m).problems,
    }
}

fn is(changes: &[(&str, Value)], code: &str, path: &str) -> Problem {
    let all = told(changes);
    let found = all.iter().find(|p| p.code == code && p.path == path);
    let p = found
        .unwrap_or_else(|| panic!("no {code} at {path} in {:#?}", codes(&all)))
        .clone();
    assert!(!p.reason.is_empty() && !p.remedy.is_empty());
    p
}

#[test]
fn a_loop_that_does_not_close_is_refused_with_its_gap() {
    let open = json!({ "path": { "start": [0, 0], "segments": [{ "line": [10, 0] }, { "line": [10, 10] }, { "line": [0, 0.5] }] } });
    let p = is(
        &[("parts.sleeve.profiles.wall.loops.outer", open)],
        "profile_open",
        "parts.sleeve.profiles.wall.loops.outer.path",
    );
    assert_eq!(p.details["gapMm"], 0.5);
    assert_eq!((p.object.kind, p.object.id.as_str()), ("profile", "wall"));
    assert_eq!(p.object.part.as_deref(), Some("sleeve"));
}

#[test]
fn parameters_and_features_that_go_round_are_told_by_the_way_round() {
    let p = is(
        &[
            (
                "parameters.x.value",
                json!({ "add": [{ "param": "y" }, { "mm": 1 }] }),
            ),
            ("parameters.y.value", json!({ "neg": { "param": "x" } })),
        ],
        "reference_cycle",
        "parameters.x.value",
    );
    assert_eq!(p.details["cycle"], json!(["x", "y", "x"]));
    let p = is(
        &[(
            "parts.bracket.features.plate",
            json!({ "op": "union", "of": ["holed", "bore_tool"] }),
        )],
        "reference_cycle",
        "parts.bracket.features.holed",
    );
    assert_eq!(p.details["cycle"], json!(["holed", "plate", "holed"]));
}

#[test]
fn units_are_kept_apart() {
    is(
        &[("parameters.x.value", json!({ "param": "first" }))],
        "unit_mismatch",
        "parameters.x.value",
    );
    is(
        &[(
            "parameters.x.value",
            json!({ "add": [{ "param": "y" }, { "param": "first" }] }),
        )],
        "unit_mismatch",
        "parameters.x.value",
    );
    is(
        &[("parameters.N.value", json!(5.5))],
        "count_not_whole",
        "parameters.N.value",
    );
    is(
        &[(
            "parameters.x.value",
            json!({ "div": [{ "param": "y" }, 0] }),
        )],
        "expression_undefined",
        "parameters.x.value",
    );
    is(
        &[("parameters.x.value", json!({ "eval": ["1+1"] }))],
        "expression_unknown",
        "parameters.x.value",
    );
    is(
        &[("parameters.x.value", json!("1+1"))],
        "type_wrong",
        "parameters.x.value",
    );
}

#[test]
fn what_is_named_must_be_there() {
    is(
        &[("parameters.x.value", json!({ "param": "z" }))],
        "reference_missing",
        "parameters.x.value",
    );
    is(
        &[(
            "parts.bracket.features.holed.tools",
            json!(["bore_tool", "gone"]),
        )],
        "reference_missing",
        "parts.bracket.features.holed.tools.1",
    );
    is(
        &[("parts.bracket.body", json!("gone"))],
        "reference_missing",
        "parts.bracket.body",
    );
    is(
        &[("occurrences.flange.part", json!("gone"))],
        "reference_missing",
        "occurrences.flange.part",
    );
    is(
        &[("parts.bracket.features.plate.profile", json!("gone"))],
        "reference_missing",
        "parts.bracket.features.plate.profile",
    );
    is(
        &[("parts.bracket.body", json!("bolt_ring"))],
        "reference_is_group",
        "parts.bracket.body",
    );
    is(
        &[(
            "parts.bracket.features.holed.tools",
            json!(["bore_tool", "bore_tool"]),
        )],
        "reference_repeated",
        "parts.bracket.features.holed.tools.1",
    );
}

#[test]
fn a_change_names_what_is_there_and_is_made_whole_or_not_at_all() {
    is(
        &[("parameters.nope.value", json!(1))],
        "edit_path_missing",
        "parameters.nope.value",
    );
    is(
        &[("parts.nope", json!(null))],
        "edit_path_missing",
        "parts.nope",
    );
    is(
        &[(
            "parts.bracket.profiles.outline.loops.edge.polygon.5",
            json!([0, 0]),
        )],
        "edit_path_missing",
        "parts.bracket.profiles.outline.loops.edge.polygon.5",
    );
    is(
        &[
            ("parameters.x", json!({ "kind": "length", "value": 1 })),
            ("parameters.x.value", json!(2)),
        ],
        "edit_overlaps",
        "parameters.x.value",
    );
    is(
        &[("parameters.x.valeu", json!(1))],
        "field_unknown",
        "parameters.x.valeu",
    );
    is(
        &[("schema", json!("hsa.parametric-model/v2"))],
        "schema_unsupported",
        "schema",
    );
    // One good change beside a bad one is not made.
    let before = stand();
    let both = set(&[
        ("parameters.x.value", json!(1)),
        ("parameters.nope.value", json!(1)),
    ]);
    assert!(edited(&before, &both).is_err());
    assert_eq!(before, stand());
    // A member may be added, and taken away again.
    let more = edited(
        &before,
        &set(&[("parameters.more", json!({ "kind": "number", "value": 1 }))]),
    )
    .unwrap();
    assert_eq!(
        codes(&made(&more).problems),
        [("parameter_unused", "parameters.more")]
    );
    assert_eq!(
        edited(&more, &set(&[("parameters.more", json!(null))])).unwrap(),
        before
    );
}

#[test]
fn sizes_that_make_nothing_are_refused_where_they_are() {
    is(
        &[("parts.sleeve.features.tube.to", json!(0))],
        "extent_invalid",
        "parts.sleeve.features.tube.to",
    );
    is(
        &[("parameters.bolt.value", json!(0))],
        "extent_invalid",
        "parts.bracket.profiles.bolt.loops.bolt.circle.diameter",
    );
    is(
        &[("parameters.x.value", json!(2000))],
        "out_of_range",
        "parts.bracket.profiles.bore.loops.bore.circle.center.0",
    );
    is(
        &[("parameters.N.value", json!(13))],
        "out_of_range",
        "parameters.N.value",
    );
    is(
        &[("parameters.pitch.value", json!(180))],
        "copies_coincide",
        "occurrences.sleeve.pattern.step",
    );
    is(
        &[("occurrences.sleeve.pattern.skip", json!([6]))],
        "skip_invalid",
        "occurrences.sleeve.pattern.skip",
    );
    is(
        &[(
            "occurrences.sleeve.pattern.axis.direction",
            json!([0, 0, 0]),
        )],
        "axis_invalid",
        "occurrences.sleeve.pattern.axis.direction",
    );
    is(
        &[(
            "parts.sleeve.profiles.wall.plane",
            json!({ "normal": [0, 0, 1], "x": [1, 0, 1] }),
        )],
        "plane_invalid",
        "parts.sleeve.profiles.wall.plane",
    );
    let flat = json!({ "polygon": [[0, 0], [10, 0], [20, 0]] });
    is(
        &[("parts.sleeve.profiles.wall.loops", json!({ "a": flat }))],
        "profile_invalid",
        "parts.sleeve.profiles.wall.loops.a",
    );
}

#[test]
fn loops_are_one_outline_and_holes_in_it() {
    let circle = |x: f64, d: f64| json!({ "circle": { "center": [x, 0], "diameter": d } });
    let at = "parts.sleeve.profiles.wall.loops";
    is(
        &[(at, json!({ "a": circle(0.0, 8.0), "b": circle(20.0, 4.0) }))],
        "profile_invalid",
        &format!("{at}.b"),
    );
    is(
        &[(
            at,
            json!({ "a": circle(0.0, 8.0), "b": circle(0.0, 4.0), "c": circle(0.0, 2.0) }),
        )],
        "profile_invalid",
        &format!("{at}.c"),
    );
    is(
        &[(at, json!({ "a": circle(0.0, 8.0), "b": circle(4.0, 4.0) }))],
        "profile_invalid",
        at,
    );
    let bow = json!({ "polygon": [[0, 0], [10, 10], [10, 0], [0, 12]] });
    is(&[(at, json!({ "a": bow }))], "profile_invalid", at);
}

#[test]
fn what_the_kernel_cannot_make_is_told_by_its_feature_and_nothing_stands_for_it() {
    // The ring crosses the axis it is turned about.
    let across = json!({ "polygon": [[-5, 0], [38, 0], [38, 6], [-5, 6]] });
    let m = edited(
        &stand(),
        &set(&[("parts.flange.profiles.section.loops.ring", across)]),
    )
    .unwrap();
    let e = made(&m);
    assert_eq!(e.status(), "failed");
    let flange = e.part("flange").unwrap();
    assert!(flange.body.is_none() && flange.measures.is_none());
    let status: Vec<_> = flange
        .features
        .iter()
        .map(|f| (f.id.as_str(), format!("{:?}", f.status)))
        .collect();
    assert!(status.contains(&("ring", "Failed".into())), "{status:?}");
    assert!(status.contains(&("holed", "NotBuilt".into())), "{status:?}");
    let p = e.errors().next().unwrap();
    assert_eq!(
        (p.code, p.path.as_str()),
        ("feature_failed", "parts.flange.features.ring")
    );
    // The others are made all the same.
    assert!(e.part("bracket").unwrap().body.is_some());
    assert_eq!(
        e.assembly.as_ref().unwrap().boxes.iter().flatten().count(),
        6
    );
    // A cut that leaves two pieces, and one that leaves none.
    let bar =
        json!({ "loops": { "bar": { "polygon": [[-100, -1], [100, -1], [100, 1], [-100, 1]] } } });
    let tool = json!({ "op": "extrude", "profile": "bar", "from": -1, "to": 20 });
    let cut = json!({ "op": "cut", "from": "tube", "tools": ["bar"] });
    let m = edited(
        &stand(),
        &set(&[
            ("parts.sleeve.profiles.bar", bar),
            ("parts.sleeve.features.bar", tool),
            ("parts.sleeve.features.split", cut),
            ("parts.sleeve.body", json!("split")),
        ]),
    )
    .unwrap();
    let e = made(&m);
    let p = e.errors().next().unwrap();
    assert_eq!(
        (p.code, p.path.as_str()),
        ("body_not_one_solid", "parts.sleeve.features.split")
    );
    assert_eq!(p.details["solids"], 2);
}

#[test]
fn a_tool_beside_its_target_is_a_caution() {
    // The holes' ring is wider than the flange: every hole misses it.
    let all = told(&[("parameters.ring.value", json!(43))]);
    let p = all
        .iter()
        .find(|p| p.path == "parts.flange.features.holed.tools.0")
        .unwrap();
    assert_eq!((p.code, p.severity), ("tool_misses", Severity::Caution));
    assert_eq!(p.details["copies"], json!([1, 2, 3, 4, 5]));
}

#[test]
fn a_model_says_all_that_is_wrong_with_it_at_once_and_reads_back_as_written() {
    let mut v = stand().value();
    v["parameters"]["9x"] = json!({ "kind": "length", "value": 1 });
    v["parameters"]["x"]["kind"] = json!("inch");
    v["parts"]["Sleeve"] = v["parts"]["sleeve"].clone();
    v["occurrences"]["flange"]["glue"] = json!(true);
    let p = Model::read(&v).unwrap_err();
    let all = codes(&p);
    for due in [
        ("id_invalid", "parameters.9x"),
        ("type_wrong", "parameters.x.kind"),
        ("field_unknown", "occurrences.flange.glue"),
    ] {
        assert!(all.contains(&due), "{due:?} in {all:?}");
    }
    assert!(all.iter().any(|c| c.0 == "id_taken"), "{all:?}");
    // One written form: read again it is the same, whatever order or defaults it came with.
    let m = stand();
    assert_eq!(model(&m.value()), m);
    let mut long = m.value();
    long["occurrences"]["bracket"]["place"] = json!([]);
    long["parts"]["bracket"]["features"]["plate"]["from"] = json!(0.0);
    assert_eq!(model(&long).content_hash(), m.content_hash());
    // The same figure told by another formula is another content.
    let to = set(&[("parameters.pitch.value", json!(72))]);
    let same = edited(&m, &to).unwrap();
    assert_ne!(same.content_hash(), m.content_hash());
    assert_eq!(resolve(&same).unwrap().placed, resolve(&m).unwrap().placed);
}
