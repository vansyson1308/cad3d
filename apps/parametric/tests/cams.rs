//! One disc cam and the roller of a slide, as a model: where the roller goes against the closed
//! form of an eccentric round cam, whatever its phase, and what is refused.

mod common;

use common::*;
use kinematics::scan::{Method, Status};
use parametric::model::Model;
use parametric::moving::Study;
use parametric::review::Examined;
use parametric::sweep::{self, Limits};
use serde_json::{Value, json};
use springrep::ctx::Ctx;

/// The cam is round, its middle `ECC` off the shaft: the roller's axis runs on a circle about that.
const ROUND: f64 = 20.0;
const ECC: f64 = 6.0;
const ROLLER: f64 = 5.0;

/// Where the roller is on the line through the shaft when the cam has turned by `angle`: the far
/// one of the two points of the line at `ROUND + ROLLER` from the middle of the cam.
fn reach(angle: f64) -> f64 {
    let (sin, cos) = angle.to_radians().sin_cos();
    ECC * cos + ((ROUND + ROLLER).powi(2) - (ECC * sin).powi(2)).sqrt()
}

fn block(x: [f64; 2], y: [f64; 2]) -> Value {
    json!({ "loops": { "edge": { "polygon": [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]] } } })
}

fn round(center: [f64; 2], diameter: f64) -> Value {
    json!({ "loops": { "edge": { "circle": { "center": center, "diameter": diameter } } } })
}

fn up(profile: &str, from: f64, to: f64) -> Value {
    json!({ "op": "extrude", "profile": profile, "from": from, "to": to })
}

/// The cam at `phase` degrees on its shaft; the slide is placed for phase 0 and no other.
fn one_cam(phase: f64) -> Value {
    json!({
        "schema": "hsa.parametric-model/v1",
        "parameters": { "phase": { "kind": "angle", "value": phase } },
        "parts": {
            "frame": {
                "profiles": {
                    "base": block([-40.0, 90.0], [-40.0, 40.0]),
                    "left": block([50.0, 70.0], [5.1, 12.0]),
                    "right": block([50.0, 70.0], [-12.0, -5.1]),
                    "bore": round([0.0, 0.0], 10.2),
                },
                "features": {
                    "base": up("base", -10.0, -2.0),
                    "left": up("left", -4.0, 15.5),
                    "right": up("right", -4.0, 15.5),
                    "all": { "op": "union", "of": ["base", "left", "right"] },
                    "bore": up("bore", -11.0, 0.0),
                    "bored": { "op": "cut", "from": "all", "tools": ["bore"] },
                },
                "body": "bored",
            },
            "cam": {
                "profiles": { "wall": round([ECC, 0.0], 2.0 * ROUND), "shaft": round([0.0, 0.0], 10.0) },
                "features": {
                    "disc": up("wall", 0.0, 6.0),
                    "shaft": up("shaft", -10.0, 1.0),
                    "all": { "op": "union", "of": ["disc", "shaft"] },
                },
                "body": "all",
            },
            "slide": {
                "profiles": { "bar": block([-6.0, 55.0], [-5.0, 5.0]), "roller": round([0.0, 0.0], 2.0 * ROLLER) },
                "features": {
                    "bar": up("bar", 7.5, 15.5),
                    "roller": up("roller", 1.0, 8.0),
                    "all": { "op": "union", "of": ["bar", "roller"] },
                },
                "body": "all",
            },
        },
        "occurrences": {
            "frame": { "part": "frame" },
            "cam": { "part": "cam", "place": [{ "rotate": { "axis": [0, 0, 1], "angle": { "param": "phase" } } }] },
            "slide": { "part": "slide", "place": [{ "translate": [ROUND + ROLLER + ECC, 0, 0] }] },
        },
        "motion": {
            "schema": "hsa.motion/v1",
            "ground": ["frame"],
            "joints": {
                "shaft": {
                    "type": "revolute",
                    "base": { "on": "frame" },
                    "moving": { "on": "cam", "x": [{ "cos": { "param": "phase" } }, { "neg": { "sin": { "param": "phase" } } }, 0] },
                },
                "guide": {
                    "type": "prismatic",
                    "base": { "on": "frame", "axis": [1, 0, 0], "x": [0, 1, 0] },
                    "moving": { "on": "slide", "axis": [1, 0, 0], "x": [0, 1, 0] },
                },
                "push": {
                    "type": "cam_roller",
                    "cam": { "on": "cam", "origin": [0, 0, 3] },
                    "roller": { "on": "slide", "origin": [0, 0, 3] },
                    "radius": ROLLER,
                    "kept": "ideal_return",
                },
            },
            "driver": { "joint": "shaft", "from": 0, "to": 360, "endless": true },
            "probes": { "roller": { "on": "slide", "in": "frame" } },
        },
    })
}

fn study(e: &Examined) -> &Study {
    e.study.as_ref().unwrap()
}

fn probe(s: &Study, angle: f64) -> [f64; 3] {
    let p = s.pose(angle).unwrap_or_else(|p| panic!("{p}"));
    s.watched(&p, &s.plan.watched[0]).1.unwrap().to_array()
}

fn codes(e: &Examined) -> Vec<&'static str> {
    e.problems.iter().map(|p| p.code).collect()
}

#[test]
fn the_roller_goes_where_the_wall_of_the_built_cam_puts_it() {
    let e = made(&model(&one_cam(0.0)));
    assert!(e.passes() && e.problems.is_empty(), "{:#?}", e.problems);
    let s = study(&e);
    let f = s.facts();
    assert_eq!(f["freedom"]["withoutDriver"], 1);
    assert_eq!(f["freedom"]["withDriver"], 0);
    assert_eq!(f["driver"]["endless"], true);
    let wall = s.plan.mechanism.joints[1].cam.as_ref();
    assert!(wall.is_some(), "{:?}", s.plan.mechanism.joints);
    // Any angle of any turn, and the same pose for angles a turn apart.
    for k in -40..=80 {
        let a = 13.7 * f64::from(k);
        let at = probe(s, a);
        near(at[0], reach(a), 1e-8);
        near(at[1], 0.0, 1e-9);
        let (one, other) = (s.pose(a).unwrap(), s.pose(a + 720.0).unwrap());
        near((one.angle - other.angle).abs(), 0.0, 1e-9);
        assert!((0.0..=360.0).contains(&one.angle), "{}", one.angle);
    }
    // The joint alone settles cam and roller for the whole turn, and nothing else touches.
    let whole = sweep::sweep(&Ctx::new(), &e, (0.0, 360.0), Limits::default()).unwrap();
    assert_eq!(
        whole.verdict(),
        Status::Contact,
        "{:#?} {:#?}",
        whole.report.unfit,
        whole.report.pairs
    );
    let held = whole
        .report
        .pairs
        .iter()
        .filter(|p| p.methods.contains(&Method::HeldByJoint));
    assert_eq!(held.count(), 1);
}

#[test]
fn a_cam_turned_on_its_shaft_moves_the_slide_and_the_placing_follows() {
    let e = made(&model(&one_cam(10.0)));
    // The slide was placed for phase 0: it is brought to the wall, and this is said.
    assert_eq!(codes(&e), ["placement_settled"]);
    assert!(e.passes(), "{:#?}", e.problems);
    let far = e.problems[0].details["farthestMm"].as_f64().unwrap();
    near(far, (reach(10.0) - reach(0.0)).abs(), 1e-8);
    let s = study(&e);
    for k in 0..=72 {
        let a = 5.0 * f64::from(k);
        near(probe(s, a)[0], reach(a + 10.0), 1e-8);
    }
    // What is shown and exported stands there too.
    let there = e.placed().iter().find(|p| p.id == "slide").unwrap();
    near(there.to.t.x, reach(10.0), 1e-8);
}

#[test]
fn a_slide_off_its_line_is_a_mistake_and_not_settled() {
    let mut v = one_cam(0.0);
    v["occurrences"]["slide"]["place"][0]["translate"][1] = json!(1);
    let e = made(&model(&v));
    assert!(codes(&e).contains(&"placement_off"), "{:?}", codes(&e));
    assert!(!e.passes());
}

#[test]
fn what_cannot_be_a_cam_is_told_at_its_joint() {
    // The plane of contact above the disc cuts nothing.
    let mut v = one_cam(0.0);
    v["motion"]["joints"]["push"]["cam"]["origin"][2] = json!(9);
    v["motion"]["joints"]["push"]["roller"]["origin"][2] = json!(9);
    let e = made(&model(&v));
    assert_eq!(codes(&e), ["cam_wall_unread"], "{:#?}", e.problems);
    assert_eq!(e.problems[0].path, "motion.joints.push.cam");
    assert!(!e.passes() && !study(&e).is_solved());

    // What holds the roller on has to be said.
    let mut v = one_cam(0.0);
    v["motion"]["joints"]["push"]["kept"] = json!("spring");
    assert_eq!(
        Model::read(&v).unwrap_err()[0].path,
        "motion.joints.push.kept"
    );
    let mut v = one_cam(0.0);
    v["motion"]["joints"]["push"]["radius"] = json!(0);
    let e = made(&model(&v));
    assert_eq!(e.problems[0].path, "motion.joints.push.radius");
}

#[test]
fn an_endless_shaft_makes_one_turn_and_comes_back_to_where_it_was() {
    let mut v = one_cam(0.0);
    v["motion"]["driver"]["to"] = json!(350);
    let e = made(&model(&v));
    assert_eq!(e.problems[0].path, "motion.driver.to", "{:#?}", e.problems);
    assert!(!e.passes());
}

#[test]
fn the_new_words_come_out_as_they_went_in() {
    let mut v = one_cam(0.0);
    v["motion"]["joints"]["push"]["maxPressureAngle"] = json!(25);
    v["target"] = json_of(include_str!("fixtures/round10/two-strokes.target.json"));
    let m = model(&v);
    assert_eq!(model(&m.value()), m);
    let w = m.value();
    assert_eq!(w["motion"]["joints"]["push"]["kept"], "ideal_return");
    assert_eq!(w["motion"]["joints"]["push"]["maxPressureAngle"], 25);
    assert_eq!(w["motion"]["driver"]["endless"], true);
    // The target is part of the content and of what a scan is good for, since the scan holds the way
    // against it. Nothing that is made has to do with it.
    let mut other = v.clone();
    other["target"]["title"] = json!("khác");
    let n = model(&other);
    assert_ne!(n.content_hash(), m.content_hash());
    assert_ne!(n.moving_hash(), m.moving_hash());
    assert_eq!(n.shapes(), m.shapes());
}
