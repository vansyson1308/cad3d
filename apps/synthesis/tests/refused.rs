//! What is refused, and what is said of it: what cannot be done at all, and what was only not found.

mod common;

use common::*;
use serde_json::{Value, json};
use synthesis::{Limits, Refused};

/// The same places, the second stroke in so few degrees that no cam within the limits does it.
fn steep() -> Vec<Row> {
    let mut rows = two_strokes();
    rows[6].0 = 206.0;
    rows
}

#[test]
fn a_stroke_that_is_too_fast_is_named_with_its_place() {
    let Refused::Infeasible(all) = refused(&steep(), Value::Null, 4000) else {
        panic!("it is not only not found")
    };
    let p = &all[0];
    assert_eq!(
        (p.code, p.path.as_str()),
        ("pressure_angle_exceeded", "target.segments.6")
    );
    let d = &p.details;
    assert_eq!(
        d["segment"],
        json!({ "index": 6, "id": "s7", "kind": "draw" })
    );
    assert_eq!(
        (d["from"].as_f64(), d["to"].as_f64()),
        (Some(206.0), Some(210.0))
    );
    let at = d["angle"].as_f64().unwrap();
    assert!((206.0..=210.0).contains(&at));
    // 3 mm along x in 4 degrees: ds/dθ is 15/8 · 3 / (4π/180) at its middle, and the roller cannot
    // be farther out than the limits have it.
    let fast = 15.0 / 8.0 * 3.0 / 4.0_f64.to_radians();
    let most = d["baseRadiusMm"]["most"].as_f64().unwrap();
    let least_steep = (fast / (most + 8.0)).atan().to_degrees();
    assert!(d["pressureAngleDeg"].as_f64().unwrap() >= least_steep);
    assert!(d["pressureAngleDeg"].as_f64().unwrap() > d["limitDeg"].as_f64().unwrap());
    // What it says would do, does.
    let long = d["segmentDegAtLeast"].as_f64().unwrap();
    assert!((4.0..30.0).contains(&long), "{long}");
}

/// What is said to be impossible has to be: with the limit it names moved past the figure it names,
/// it goes. The figure is of the exact wall. One of arcs is a little aslant of that, which takes a
/// few hundredths more, and the words say so.
#[test]
fn what_it_says_is_needed_is_enough() {
    let Refused::Infeasible(all) = refused(&steep(), Value::Null, 4000) else {
        panic!("it is not only not found")
    };
    let needed = all
        .iter()
        .map(|p| p.details["baseRadiusMm"]["needed"].as_f64().unwrap());
    let needed = needed.fold(0.0, f64::max);
    assert!(needed > 100.0);
    let limits = json!({ "baseRadiusMm": [15, 1.05 * needed], "camDiameterMm": 500 });
    let t = read(&target(&steep(), 0.0, 2.0));
    let made = synthesis::synthesize(&t, &Limits::read(&limits).unwrap(), 20_000).unwrap();
    assert!(made.search.fitting > 0);
    let limits = json!({ "baseRadiusMm": [15, needed - 1.0], "camDiameterMm": 500 });
    assert!(matches!(
        refused(&steep(), limits, 20_000),
        Refused::Infeasible(_)
    ));
}

#[test]
fn a_cam_without_room_for_its_shaft_is_told() {
    let Refused::Infeasible(all) = refused(&two_strokes(), json!({ "camDiameterMm": 34 }), 4000)
    else {
        panic!("it is not only not found")
    };
    assert!(["cam_too_small", "pressure_angle_exceeded"].contains(&all[0].code));
    let small = json!({ "roomMm": [60, 200, 200] });
    let Refused::Infeasible(all) = refused(&two_strokes(), small, 4000) else {
        panic!("it is not only not found")
    };
    assert_eq!(
        (all[0].code, all[0].path.as_str()),
        ("room_too_small", "limits.roomMm.0")
    );
    assert!(all[0].details["needed"].as_f64().unwrap() > 60.0);
}

/// Running out is no proof: it says so, how many were tried, and which limits were in the way.
#[test]
fn running_out_is_told_apart_from_impossible() {
    let Refused::Exhausted {
        search,
        nearest,
        problem,
    } = refused(&two_strokes(), Value::Null, 3)
    else {
        panic!("three small ones cannot be proof of anything")
    };
    assert_eq!((search.tried, search.fitting, search.budget), (3, 0, 3));
    assert!(search.space > 100);
    assert_eq!(problem.code, "search_exhausted");
    assert!(!nearest["over"].as_array().unwrap().is_empty());
    // All tried and none fits: the limit on how sharp a wall may be is no proof either.
    let limits = json!({ "curvatureMm": 50, "baseRadiusMm": [15, 40] });
    let Refused::Exhausted { search, .. } = refused(&two_strokes(), limits, 20_000) else {
        panic!("this one is not shown to be impossible")
    };
    assert_eq!(search.tried, search.space);
}

#[test]
fn limits_that_make_no_sense_are_refused_with_their_place() {
    let bad = |v: Value| {
        let p = Limits::read(&v).unwrap_err();
        (p[0].code, p[0].path.clone())
    };
    assert_eq!(bad(json!([])), ("type_wrong", "limits".into()));
    assert_eq!(
        bad(json!({ "camWeight": 3 })),
        ("field_unknown", "limits".into())
    );
    let path = |n: &str| format!("limits.{n}");
    assert_eq!(bad(json!({ "gapMm": "2" })), ("type_wrong", path("gapMm")));
    assert_eq!(bad(json!({ "gapMm": 0 })), ("out_of_range", path("gapMm")));
    let turned = json!({ "rollerRadiusMm": [8, 4] });
    assert_eq!(bad(turned), ("out_of_range", path("rollerRadiusMm")));
    assert_eq!(
        bad(json!({ "roomMm": [100, 100] })),
        ("type_wrong", path("roomMm"))
    );
    let given = Limits::read(&json!({ "gapMm": 2 })).unwrap();
    assert!(given.gap.told && !given.play.told);
}
