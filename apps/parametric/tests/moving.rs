//! Models with joints: what they come to, against the drawing board.

mod common;

use common::*;
use parametric::model::Model;
use parametric::moving::Study;
use parametric::review::Examined;
use serde_json::{Value, json};
use springrep::math::Vec3;

fn slides() -> Value {
    json_of(include_str!("fixtures/two-slides.json"))
}

fn study(e: &Examined) -> &Study {
    e.study.as_ref().unwrap()
}

/// Where the point `id` is at `angle`, in the part it is told in.
fn probe(s: &Study, id: &str, angle: f64) -> [f64; 3] {
    let p = s.pose(angle).unwrap_or_else(|p| panic!("{p}"));
    let w = s.plan.watched.iter().find(|w| w.id == id).unwrap();
    s.watched(&p, w).1.unwrap().to_array()
}

#[test]
fn the_two_slides_are_made_and_go_where_the_pins_take_them() {
    let e = made(&model(&slides()));
    assert!(e.passes(), "{:#?}", e.problems);
    let s = study(&e);
    println!(
        "{} ms for all, {} ms for the motion",
        e.milliseconds, s.milliseconds
    );
    let f = s.facts();
    assert_eq!(f["freedom"]["withoutDriver"], 1);
    assert_eq!(f["freedom"]["withDriver"], 0);
    assert_eq!(f["kinematicSolved"], true);
    for k in 0..=360 {
        let a = f64::from(k);
        let (x, y) = (
            12.0 * a.to_radians().cos(),
            8.0 * (a + 30.0).to_radians().sin(),
        );
        let (pa, pb) = (probe(s, "slot_a", a), probe(s, "slot_b", a));
        near(pa[0], x, 1e-9);
        near(pa[1], 0.0, 1e-9);
        near(pb[0], 0.0, 1e-9);
        near(pb[1], y, 1e-9);
    }
    let t = |k: &str| {
        let all = f["joints"].as_array().unwrap();
        let j = all.iter().find(|j| j["id"] == k).unwrap();
        let of = |n: &str| j[n]["value"].as_f64().unwrap();
        of("most") - of("least")
    };
    near(t("guide_a"), 24.0, 1e-9);
    near(t("guide_b"), 16.0, 1e-9);
}

#[test]
fn the_other_two_models_are_made_and_solved() {
    let e = made(&model(&json_of(include_str!("fixtures/post-between.json"))));
    assert!(e.passes(), "{:#?}", e.problems);
    let e = made(&model(&json_of(include_str!(
        "fixtures/crank-rod-slide.json"
    ))));
    assert!(e.passes(), "{:#?}", e.problems);
    let s = study(&e);
    for k in 0..=72 {
        let a = 5.0 * f64::from(k);
        let (sin, cos) = a.to_radians().sin_cos();
        let up = 6.0 - 20.0 * sin;
        near(
            probe(s, "piston", a)[0],
            20.0 * cos + (55.0f64 * 55.0 - up * up).sqrt(),
            1e-9,
        );
    }
}

fn point(v: &Value) -> Vec3 {
    let [x, y, z] = [0, 1, 2].map(|k| v[k].as_f64().unwrap());
    Vec3::new(x, y, z)
}

/// The figures a picture of the joints is drawn from: on both parts of a joint, in the axes of each,
/// they meet where the solver puts the parts, whichever expressions they were declared by.
#[test]
fn the_joints_are_told_where_they_lie_on_each_part() {
    let mut v = slides();
    v["motion"]["contacts"] = json!({ "journal": {
        "between": ["shaft", "frame"],
        "region": {
            "on": "frame",
            "origin": [0, 0, { "neg": { "mm": 1 } }],
            "radius": { "div": [{ "mm": 11 }, 2] },
            "from": 0,
            "to": { "param": "base" },
        },
    } });
    let e = made(&model(&v));
    let s = study(&e);
    let f = s.facts();
    let joint = |id: &str| {
        let all = f["joints"].as_array().unwrap();
        all.iter().find(|j| j["id"] == id).unwrap()["anchors"].clone()
    };
    // Pin B stands at 8 mm and 30 degrees on the shaft: so the parameters say.
    let pin = joint("pin_b");
    assert_eq!(pin["pin"]["on"], "shaft");
    assert_eq!(pin["slot"]["on"], "slide_b");
    let (sin, cos) = 30f64.to_radians().sin_cos();
    near(
        point(&pin["pin"]["origin"]).dist(Vec3::new(8.0 * cos, 8.0 * sin, 0.0)),
        0.0,
        1e-12,
    );
    assert_eq!(pin["slot"]["x"], json!([0.0, -1.0, 0.0]));
    let of = |p: &kinematics::solve::Pose, on: &Value| {
        let k = s.plan.mechanism.bodies.iter().position(|b| *on == *b.id);
        p.bodies[k.unwrap()]
    };
    for angle in [0.0, 37.3, 211.0] {
        let p = s.pose(angle).unwrap();
        for id in ["guide_a", "guide_b"] {
            let a = joint(id);
            let there = |side: &str| {
                let (t, a) = (of(&p, &a[side]["on"]), &a[side]);
                (t.point(point(&a["origin"])), t.vector(point(&a["axis"])))
            };
            let ((at, along), (moving, same)) = (there("base"), there("moving"));
            near(along.dist(same), 0.0, 1e-9);
            // The part has gone along the way it slides, by what the joint says it has.
            let k = s.plan.mechanism.joints.iter().position(|j| j.id == id);
            let gone = p.joints[k.unwrap()].value;
            near((at + along * gone).dist(moving), 0.0, 1e-9);
        }
    }
    assert_eq!(f["contacts"], json!(["journal"]));
    assert_eq!(
        f["regions"],
        json!([{
            "id": "journal",
            "between": ["shaft", "frame"],
            "on": "frame",
            "origin": [0.0, 0.0, -1.0],
            "axis": [0.0, 0.0, 1.0],
            "radius": 5.5,
            "from": 0.0,
            "to": 5.0,
            "depth": 0.02,
        }])
    );
}

fn changed(v: &Value, at: &[(&str, Value)]) -> Value {
    let mut v = v.clone();
    for (path, to) in at {
        *v.pointer_mut(path).unwrap_or_else(|| panic!("{path}")) = to.clone();
    }
    v
}

fn without(v: &Value, group: &str, id: &str) -> Value {
    let mut v = v.clone();
    v.pointer_mut(group)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove(id)
        .unwrap();
    v
}

/// The first problem that bars the model, with what it is about.
fn barred(v: &Value) -> (String, String) {
    let e = made(&model(v));
    assert!(!e.passes());
    // Every solid is made, and yet it is not a matter of what is asked of holes and walls.
    assert_eq!(e.status(), "failed");
    let p = e.errors().next().unwrap();
    println!("{p}");
    assert!(!p.remedy.is_empty());
    (p.code.into(), p.object.id.clone())
}

#[test]
fn what_is_wrong_with_the_joints_is_told_by_its_joint() {
    let v = slides();
    let of = |code: &str, id: &str| (code.to_string(), id.to_string());
    assert_eq!(
        barred(&without(&v, "/motion/joints", "pin_b")),
        of("underconstrained", "")
    );
    let both = without(
        &without(&v, "/motion/joints", "pin_b"),
        "/motion/joints",
        "guide_b",
    );
    assert_eq!(barred(&both), of("part_loose", ""));
    assert_eq!(
        barred(&changed(&v, &[("/motion/joints/guide_a/max", json!(11.5))])),
        of("travel_exceeded", "guide_a")
    );
    assert_eq!(
        barred(&changed(&v, &[("/motion/joints/pin_b/max", json!(7))])),
        of("travel_exceeded", "pin_b")
    );
    let tilted = json!([1, 0, 0.001]);
    let at = [
        ("/motion/joints/guide_a/base/axis", tilted.clone()),
        ("/motion/joints/guide_a/moving/axis", tilted),
    ];
    assert_eq!(barred(&changed(&v, &at)), of("loop_unsupported", "pin_a"));
    assert_eq!(
        barred(&changed(&v, &[("/motion/driver/joint", json!("guide_a"))])),
        of("driver_invalid", "")
    );
    let moved = json!([{ "translate": [12.05, 0, { "param": "zA" }] }]);
    assert_eq!(
        barred(&changed(&v, &[("/occurrences/slide_a/place", moved)])),
        of("placement_off", "pin_a")
    );
    // A second slot across the first one's: it goes with the pin at 0 degrees and nowhere else.
    let mut wrong = v.clone();
    wrong["motion"]["joints"]["wrong"] = json!({
        "type": "pin_in_slot",
        "pin": { "on": "shaft", "origin": v["motion"]["joints"]["pin_a"]["pin"]["origin"] },
        "slot": { "on": "slide_a", "x": [1, 0, 0] },
    });
    assert_eq!(barred(&wrong).0, "joints_contradict");
}

#[test]
fn what_the_joints_name_has_to_be_there() {
    let v = slides();
    let refused = |v: &Value| {
        let e = made(&model(v));
        assert_eq!(e.status(), "invalid");
        let p = &e.problems[0];
        println!("{p}");
        (p.code, p.path.clone())
    };
    let of = |code: &'static str, path: &str| (code, path.to_string());
    let at = |path: &str, to: Value| refused(&changed(&v, &[(path, to)]));
    assert_eq!(
        at("/motion/ground/0", json!("frome")),
        of("reference_missing", "motion.ground.0")
    );
    assert_eq!(
        at("/motion/joints/pin_a/slot/on", json!("slide_c")),
        of("reference_missing", "motion.joints.pin_a.slot.on")
    );
    assert_eq!(
        at("/motion/driver/joint", json!("motor")),
        of("reference_missing", "motion.driver.joint")
    );
    assert_eq!(
        at("/motion/joints/pin_a/slot/x", json!([0, 1, 1])),
        of("plane_invalid", "motion.joints.pin_a.slot.x")
    );
    assert_eq!(
        at("/motion/joints/guide_a/min", json!({ "deg": 3 })),
        of("unit_mismatch", "motion.joints.guide_a.min")
    );
    assert_eq!(
        at("/motion/driver/to", json!(-10)),
        of("extent_invalid", "motion.driver.to")
    );
    assert_eq!(
        at("/motion/driver/to", json!(7200)),
        of("extent_invalid", "motion.driver.to")
    );
}

#[test]
fn a_model_without_joints_is_as_it_was() {
    let mut v = slides();
    let with = model(&v).content_hash();
    v.as_object_mut().unwrap().remove("motion");
    let m = model(&v);
    assert_ne!(m.content_hash(), with);
    let e = made(&m);
    assert!(e.passes() && e.study.is_none());
    v["motion"] = Value::Null;
    assert_eq!(model(&v), m);
    assert_eq!(Model::read(&m.value()).unwrap(), m);
}

#[test]
fn a_model_with_joints_reads_back_as_it_was_written() {
    for text in [
        include_str!("fixtures/two-slides.json"),
        include_str!("fixtures/post-between.json"),
        include_str!("fixtures/crank-rod-slide.json"),
    ] {
        let m = model(&json_of(text));
        let again = Model::read(&m.value()).unwrap();
        assert_eq!(again, m);
        assert_eq!(again.content_hash(), m.content_hash());
    }
}
