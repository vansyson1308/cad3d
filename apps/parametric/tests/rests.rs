//! Whether what rests on a flat face touches it all the way, against figures worked out by hand.
//!
//! A plate goes to and fro by 10 cos t and a rod of 1 mm stands on it at the origin. Where a hole of
//! radius `r` comes under the rod, and is so near that the rod is all in it, the rod stands on
//! nothing: it is `r - 0.5 - s` off the rim of the hole, `s` the way between the two axes.

mod common;

use common::*;
use parametric::conclusion::Status;
use parametric::proof::{Checked, NoCheck, check};
use parametric::rolling::Rolling;
use serde_json::{Value, json};
use springrep::ctx::Ctx;

const ROD: f64 = 0.5;

fn rect(x: [f64; 2], y: [f64; 2]) -> Value {
    let all = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
    json!({ "loops": { "edge": { "polygon": all } } })
}

fn round(at: [f64; 2], diameter: f64) -> Value {
    json!({ "loops": { "edge": { "circle": { "center": at, "diameter": diameter } } } })
}

fn up(profile: &str, from: f64, to: f64) -> Value {
    json!({ "op": "extrude", "profile": profile, "from": from, "to": to })
}

/// A block, and another with a hole in it.
fn block(outline: Value, from: f64, to: f64) -> Value {
    json!({ "profiles": { "b": outline }, "features": { "b": up("b", from, to) }, "body": "b" })
}

fn holed(outline: Value, hole: Value, from: f64, to: f64) -> Value {
    json!({
        "profiles": { "b": outline, "h": hole },
        "features": {
            "b": up("b", from, to),
            "h": up("h", from - 1.0, to + 1.0),
            "c": { "op": "cut", "from": "b", "tools": ["h"] },
        },
        "body": "c",
    })
}

/// The plate `plate` under the rod, driven all the way round.
fn slid(plate: Value) -> Value {
    json!({
        "schema": "hsa.parametric-model/v1",
        "parts": {
            "base": block(rect([-40.0, 40.0], [-40.0, 40.0]), -40.0, -32.0),
            "crank": block(rect([-3.0, 13.0], [-3.0, 3.0]), -20.0, -14.0),
            "plate": plate,
            "rod": block(round([0.0, 0.0], 2.0 * ROD), 0.0, 30.0),
        },
        "occurrences": {
            "base": { "part": "base" },
            "crank": { "part": "crank" },
            "plate": { "part": "plate", "place": [{ "translate": [10, 0, 0] }] },
            "rod": { "part": "rod" },
        },
        "motion": {
            "schema": "hsa.motion/v1",
            "ground": ["base"],
            "joints": {
                "shaft": { "type": "revolute", "base": { "on": "base" }, "moving": { "on": "crank" } },
                "slide": {
                    "type": "prismatic",
                    "base": { "on": "base", "axis": [1, 0, 0], "x": [0, 1, 0] },
                    "moving": { "on": "plate", "axis": [1, 0, 0], "x": [0, 1, 0] },
                },
                "pin": {
                    "type": "pin_in_slot",
                    "slot": { "on": "plate", "x": [0, 1, 0] },
                    "pin": { "on": "crank", "origin": [10, 0, 0] },
                },
                "guide": {
                    "type": "prismatic",
                    "base": { "on": "base", "axis": [0, 0, 1], "x": [1, 0, 0] },
                    "moving": { "on": "rod", "axis": [0, 0, 1], "x": [1, 0, 0] },
                },
                "rest": {
                    "type": "point_on_plane",
                    "point": { "on": "rod" },
                    "plane": { "on": "plate" },
                    "kept": "ideal_return",
                },
            },
            "driver": { "joint": "shaft", "from": 0, "to": 360, "endless": true },
        },
    })
}

/// A plate whose hole is right under the rod where the shaft is at `angle`.
fn with_hole(angle: f64, diameter: f64) -> Value {
    let x = -10.0 * angle.to_radians().cos();
    let outline = rect([-25.0, 25.0], [-15.0, 15.0]);
    slid(holed(outline, round([x, 0.0], diameter), -6.0, 0.0))
}

fn looked(v: &Value) -> Checked {
    let e = made(&model(v));
    assert!(e.passes(), "{:#?}", e.problems);
    check(&Ctx::new(), &e).unwrap_or_else(|_| panic!("the way is not checked"))
}

fn rolled(v: &Value) -> Rolling {
    looked(v).rolling
}

/// What was told of the two being apart: how far, and where the shaft is.
fn apart(r: &Rolling) -> [f64; 2] {
    assert_eq!(r.layer.status, Status::Fail, "{}", r.why);
    assert_eq!(r.layer.codes, ["rest_apart"]);
    let [p] = r.problems.as_slice() else {
        panic!("{:#?}", r.problems);
    };
    assert_eq!(p.code, "rest_apart");
    assert_eq!(r.found[0]["farthestApartMm"], p.details["apartMm"]);
    ["apartMm", "angle"].map(|k| p.details[k].as_f64().unwrap())
}

fn touches(r: &Rolling) {
    assert_eq!(r.layer.status, Status::Pass, "{}", r.why);
    assert!(r.problems.is_empty());
    assert!(r.found[0]["farthestApartMm"].as_f64().unwrap() <= 1e-6);
}

/// How far the rod is off the rim of the hole of radius `r` that is under it at `hole`.
fn gap(hole: f64, r: f64, at: f64) -> f64 {
    let s = 10.0 * (at.to_radians().cos() - hole.to_radians().cos()).abs();
    r - ROD - s
}

#[test]
fn a_rod_that_comes_over_a_hole_between_two_looks_stands_on_nothing() {
    // The poses that were looked at are 15 degrees apart, the first at 0.25.
    let [mm, at] = apart(&rolled(&with_hole(97.75, 3.2)));
    near(mm, gap(97.75, 1.6, at), 1e-6);
    assert!((1.0..=1.1).contains(&mm), "{mm} at {at}");
}

#[test]
fn wherever_the_hole_is_it_is_found() {
    for k in 0..9 {
        let hole = 11.0 + 19.0 * f64::from(k);
        let [mm, at] = apart(&rolled(&with_hole(hole, 1.8)));
        near(mm, gap(hole, 0.9, at), 1e-6);
        assert!(mm > 0.0, "{hole}: {mm} at {at}");
    }
}

#[test]
fn a_hole_just_wider_than_the_rod_is_found_and_one_just_narrower_carries_it() {
    // All of it happens within 0.12 degrees of the shaft.
    let [mm, at] = apart(&rolled(&with_hole(97.75, 1.02)));
    near(mm, gap(97.75, 0.51, at), 1e-6);
    touches(&rolled(&with_hole(97.75, 0.98)));
    // And here within 0.0012, which is less than is looked at: it is no pass all the same.
    let r = rolled(&with_hole(97.75, 1.0002));
    assert_ne!(r.layer.status, Status::Pass, "{}", r.why);
}

#[test]
fn a_rod_at_the_rim_of_its_plate_is_carried_as_long_as_some_of_it_is_on_it() {
    let plate = |half: f64| slid(block(rect([-half, half], [-15.0, 15.0]), -6.0, 0.0));
    // Where the plate is farthest off, its rim is 10 - half from the axis of the rod.
    touches(&rolled(&plate(9.6)));
    let [mm, at] = apart(&rolled(&plate(9.4)));
    near(mm, 10.0 * at.to_radians().cos().abs() - 9.4 - ROD, 1e-6);
    // One point is left of it at 0 and at 180 degrees, and that is not to be proved.
    let r = rolled(&plate(9.5));
    assert_eq!(r.layer.status, Status::Inconclusive, "{}", r.why);
    assert_eq!(r.layer.codes, ["contact_unproven"]);
    assert!(r.problems.is_empty());
}

#[test]
fn it_is_the_same_where_the_plane_is_on_the_rod_and_the_point_on_the_plate() {
    let turned = |mut v: Value| {
        let rest = &mut v["motion"]["joints"]["rest"];
        rest["point"] = json!({ "on": "plate" });
        rest["plane"] = json!({ "on": "rod" });
        v
    };
    let [mm, at] = apart(&rolled(&turned(with_hole(97.75, 3.2))));
    near(mm, gap(97.75, 1.6, at), 1e-6);
    touches(&rolled(&turned(with_hole(97.75, 0.98))));
}

/// Numbers from 0 to 1 that go everywhere, the same on each run.
fn spread(k: u32, by: f64) -> f64 {
    (f64::from(k + 1) * by).fract()
}

#[test]
fn it_is_a_pass_just_where_no_hole_ever_holds_all_of_the_rod() {
    let (mut passes, mut falls) = (0, 0);
    for k in 0..40 {
        // A hole anywhere in the plate, as wide as the rod or up to three times that.
        let x = 12.0 * (2.0 * spread(k, 0.618_033_988_749_894_9) - 1.0);
        let y = 0.8 * spread(k, 0.754_877_666_246_692_8);
        let r = ROD * (1.0 + 2.0 * spread(k, 0.569_840_290_998_053_3));
        // How near it comes to the axis of the rod, whose place in the plate goes from -10 to 10.
        let nearest = (x.abs() - 10.0).max(0.0).hypot(y);
        let falls_in = r - ROD - nearest;
        if falls_in.abs() < 1e-3 {
            continue;
        }
        let outline = rect([-25.0, 25.0], [-15.0, 15.0]);
        let r_ = rolled(&slid(holed(outline, round([x, y], 2.0 * r), -6.0, 0.0)));
        if falls_in < 0.0 {
            touches(&r_);
            passes += 1;
        } else {
            let [mm, at] = apart(&r_);
            let s = (x + 10.0 * at.to_radians().cos()).hypot(y);
            near(mm, r - ROD - s, 1e-6);
            falls += 1;
        }
    }
    assert!(passes >= 10 && falls >= 10, "{passes} and {falls}");
}

/// A table on the shaft with a hole 10 mm off, and the rod 10 mm off the shaft as well.
#[test]
fn a_hole_in_a_table_that_turns_is_found() {
    let turned = |hole: Value| {
        let mut v = slid(json!({}));
        for part in ["plate", "crank"] {
            v["parts"].as_object_mut().unwrap().remove(part);
            v["occurrences"].as_object_mut().unwrap().remove(part);
        }
        for joint in ["slide", "pin"] {
            v["motion"]["joints"].as_object_mut().unwrap().remove(joint);
        }
        v["parts"]["table"] = holed(round([0.0, 0.0], 50.0), hole, -6.0, 0.0);
        v["occurrences"]["table"] = json!({ "part": "table" });
        v["occurrences"]["rod"]["place"] = json!([{ "translate": [10, 0, 0] }]);
        v["motion"]["joints"]["shaft"]["moving"] = json!({ "on": "table" });
        v["motion"]["joints"]["guide"]["base"]["origin"] = json!([10, 0, 0]);
        v["motion"]["joints"]["rest"]["plane"] = json!({ "on": "table" });
        v
    };
    let at = |deg: f64| [10.0 * deg.to_radians().cos(), 10.0 * deg.to_radians().sin()];
    let [mm, angle] = apart(&rolled(&turned(round(at(-98.0), 3.0))));
    let s = 20.0 * ((angle - 98.0).to_radians() / 2.0).sin().abs();
    near(mm, 1.5 - ROD - s, 1e-6);
    touches(&rolled(&turned(round(at(-98.0), 0.98))));
}

/// A profile that stands upright, its second axis down.
fn upright(mut profile: Value) -> Value {
    profile["plane"] = json!({ "normal": [0, 1, 0], "x": [1, 0, 0] });
    profile
}

/// A lever on a level shaft lifts a plate by what it has 20 mm off the shaft, and that comes by at
/// 20 mm times the cosine. The joint has its point there too, `aside` along the shaft.
fn lifted(lever: Value, plate: Value, aside: f64) -> Value {
    json!({
        "schema": "hsa.parametric-model/v1",
        "parts": {
            "base": block(rect([-60.0, 60.0], [-60.0, 60.0]), -60.0, -50.0),
            "lever": lever,
            "plate": plate,
        },
        "occurrences": {
            "base": { "part": "base" }, "lever": { "part": "lever" }, "plate": { "part": "plate" },
        },
        "motion": {
            "schema": "hsa.motion/v1",
            "ground": ["base"],
            "joints": {
                "shaft": {
                    "type": "revolute",
                    "base": { "on": "base", "axis": [0, -1, 0], "x": [1, 0, 0] },
                    "moving": { "on": "lever", "axis": [0, -1, 0], "x": [1, 0, 0] },
                },
                "guide": {
                    "type": "prismatic",
                    "base": { "on": "base", "axis": [0, 0, 1], "x": [1, 0, 0] },
                    "moving": { "on": "plate", "axis": [0, 0, 1], "x": [1, 0, 0] },
                },
                "rest": {
                    "type": "point_on_plane",
                    "point": { "on": "lever", "origin": [20, aside, 0] },
                    "plane": { "on": "plate" },
                    "kept": "ideal_return",
                },
            },
            "driver": { "joint": "shaft", "from": -50, "to": 50 },
        },
    })
}

/// A lever whose end, `shape` in the upright plane, goes along the shaft over `along`.
fn lever(shape: Value, along: [f64; 2]) -> Value {
    let mid = (along[0] + along[1]) / 2.0;
    json!({
        "profiles": { "n": upright(shape), "b": upright(rect([-3.0, 20.0], [0.5, 1.5])) },
        "features": {
            "n": up("n", along[0], along[1]),
            "b": up("b", mid - 1.0, mid + 1.0),
            "u": { "op": "union", "of": ["n", "b"] },
        },
        "body": "u",
    })
}

/// A plate of 5 mm whose lower face is `at` over the shaft, with and without an opening.
fn over(at: f64, opening: Option<Value>) -> Value {
    let outline = rect([-10.0, 30.0], [-15.0, 15.0]);
    match opening {
        Some(o) => holed(outline, o, at, at + 5.0),
        None => block(outline, at, at + 5.0),
    }
}

const NOSE: f64 = 3.0;

#[test]
fn a_round_nose_that_rolls_under_a_plate_is_carried_but_for_a_slot() {
    let roller = || lever(round([20.0, 0.0], 2.0 * NOSE), [-4.0, 4.0]);
    let slot = |x: [f64; 2]| over(NOSE, Some(rect(x, [-6.0, 6.0])));
    // All of it goes from 12.86 to 20 mm along the plate.
    touches(&rolled(&lifted(roller(), slot([3.0, 11.0]), 0.0)));
    // 1 mm wide: where the nose is over the middle of it, it is up to both rims.
    let [mm, at] = apart(&rolled(&lifted(roller(), slot([16.0, 17.0]), 0.0)));
    let x = 20.0 * at.to_radians().cos();
    let rim = (x - 16.0).min(17.0 - x);
    near(mm, rim.hypot(NOSE) - NOSE, 1e-6);
    assert!(rim > 0.4, "{rim} at {at}");
}

/// A roller touches along a line, and the joint's point may be anywhere on the axis.
#[test]
fn a_roller_is_carried_wherever_along_it_the_joint_has_its_point() {
    let roller = |along: [f64; 2]| lever(round([20.0, 0.0], 2.0 * NOSE), along);
    // In the middle of it, at its end, and off it.
    for aside in [4.0, 0.0, 8.0, -3.0] {
        let r = rolled(&lifted(roller([0.0, 8.0]), over(NOSE, None), aside));
        touches(&r);
    }
    // It is 16 mm wide and goes over a hole of 4 mm on what is left on either side.
    let hole = |diameter: f64| over(NOSE, Some(round([17.0, 0.0], diameter)));
    touches(&rolled(&lifted(roller([-8.0, 8.0]), hole(4.0), 0.0)));
    // One of 2 mm goes into an opening of 6 mm each way.
    let opening = over(NOSE, Some(rect([14.0, 20.0], [-3.0, 3.0])));
    let [mm, at] = apart(&rolled(&lifted(roller([-1.0, 1.0]), opening, 0.0)));
    let x = 20.0 * at.to_radians().cos();
    near(mm, (x - 14.0).min(20.0 - x).hypot(NOSE) - NOSE, 1e-6);
}

/// Of a part that is a ball and nothing else every point of its surface is of the one nose.
#[test]
fn a_ball_by_itself_is_carried_but_over_a_hole() {
    let half = json!({ "loops": { "edge": { "path": {
        "start": [20.0, -NOSE],
        "segments": [
            { "arc": { "through": [20.0 + NOSE, 0.0], "to": [20.0, NOSE] } },
            { "line": [20.0, -NOSE] },
        ],
    } } } });
    let ball = json!({
        "profiles": { "n": upright(half) },
        "features": { "n": {
            "op": "revolve", "profile": "n", "axis": { "origin": [20, 0], "direction": [0, 1] },
        } },
        "body": "n",
    });
    touches(&rolled(&lifted(ball.clone(), over(NOSE, None), 0.0)));
    let hole = over(NOSE, Some(round([17.0, 0.0], 2.0)));
    let [mm, at] = apart(&rolled(&lifted(ball, hole, 0.0)));
    let off = 1.0 - (20.0 * at.to_radians().cos() - 17.0).abs();
    near(mm, off.hypot(NOSE) - NOSE, 1e-6);
}

/// The edge of a wedge is a nose too, of no radius.
#[test]
fn the_edge_of_a_wedge_is_carried_wherever_along_it_the_joint_has_its_point() {
    let wedge = || {
        let shape = json!([[20.0, 0.0], [22.0, 5.0], [18.0, 5.0]]);
        let mut all = lever(
            json!({ "loops": { "edge": { "polygon": shape } } }),
            [1.0, 5.0],
        );
        all["profiles"]["b"] = upright(rect([-3.0, 20.0], [3.0, 4.0]));
        all
    };
    for aside in [3.0, 1.0, 0.0] {
        touches(&rolled(&lifted(wedge(), over(0.0, None), aside)));
    }
    let hole = |diameter: f64| over(0.0, Some(round([17.0, 3.0], diameter)));
    touches(&rolled(&lifted(wedge(), hole(3.9), 0.0)));
    apart(&rolled(&lifted(wedge(), hole(6.0), 0.0)));
}

#[test]
fn a_rod_pressed_into_its_plate_touches_it_but_over_a_hole() {
    let pressed = |diameter: f64, by: f64| {
        let mut v = with_hole(97.75, diameter);
        v["parts"]["rod"] = block(round([0.0, 0.0], 2.0 * ROD), -by, 30.0);
        // That they share room is told of elsewhere. Here it is asked whether they touch.
        let e = made(&model(&v));
        check(&Ctx::new(), &e).map(|c| c.rolling).ok().unwrap()
    };
    for by in [5e-7, 1e-4, 0.02] {
        touches(&pressed(0.9, by));
        let [mm, at] = apart(&pressed(3.2, by));
        near(mm, gap(97.75, 1.6, at), 1e-6);
    }
    // 2e-6 mm over the plate, and it touches nowhere.
    let [mm, _] = apart(&pressed(0.9, -2e-6));
    near(mm, 2e-6, 1e-9);
}

/// The plate is of two halves that meet under the rod at some angle: no single face carries it all
/// the way.
#[test]
fn a_rod_goes_from_one_piece_of_a_face_to_the_next() {
    let half = |x: [f64; 2], to: f64| {
        let mut b = block(rect(x, [-15.0, 15.0]), -6.0, to);
        b["profiles"]["low"] = rect([-25.0, 25.0], [-15.0, 15.0]);
        b["features"]["low"] = up("low", -6.0, -3.0);
        b["features"]["u"] = json!({ "op": "union", "of": ["b", "low"] });
        b["body"] = json!("u");
        b
    };
    // A groove of 0.8 mm is stepped over.
    let mut grooved = half([-25.0, 2.0], 0.0);
    grooved["profiles"]["c"] = rect([2.8, 25.0], [-15.0, 15.0]);
    grooved["features"]["c"] = up("c", -6.0, 0.0);
    grooved["features"]["u"]["of"] = json!(["b", "c", "low"]);
    touches(&rolled(&slid(grooved.clone())));
    // One of 1.2 mm takes the rod in, 0.1 mm off either side.
    grooved["profiles"]["c"] = rect([3.2, 25.0], [-15.0, 15.0]);
    let [mm, at] = apart(&rolled(&slid(grooved)));
    let x = -10.0 * at.to_radians().cos();
    near(mm, (x - ROD - 2.0).min(3.2 - x - ROD), 1e-6);
}

#[test]
fn it_stops_when_it_is_told_to() {
    let e = made(&model(&with_hole(97.75, 0.98)));
    let ctx = Ctx::new();
    ctx.cancel();
    assert!(matches!(check(&ctx, &e), Err(NoCheck::Canceled)));
}

/// The rod is beside the plate and has an edge in common with it, all the way. That is not said to
/// carry it, nor that the two are apart.
#[test]
fn an_edge_along_an_edge_is_no_rest_that_is_proved() {
    let mut v = slid(block(rect([-25.0, 25.0], [-15.0, 0.0]), -6.0, 0.0));
    v["parts"]["rod"] = block(rect([-0.5, 0.5], [0.0, 1.0]), 0.0, 30.0);
    let r = rolled(&v);
    assert_eq!(r.layer.status, Status::Inconclusive, "{}", r.why);
    assert_eq!(r.layer.codes, ["contact_unproven"]);
    assert!(r.problems.is_empty());
}
