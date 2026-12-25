//! Another shape altogether: an arm of lines and arcs with a D-shaped hole and a boss, and a turned
//! pin with a cone and a rounded head. The arm looks like no turn of itself, so it tells which way
//! it was turned, and what was done first.

mod common;

use std::f64::consts::PI;

use common::*;
use parametric::edit::edited;
use parametric::model::Model;
use serde_json::json;
use springrep::ctx::Ctx;
use springrep::math::Vec3;

fn lever() -> Model {
    model(&json_of(include_str!("fixtures/lever.json")))
}

#[test]
fn a_shape_of_lines_arcs_a_cone_and_a_torus() {
    let e = made(&lever());
    assert!(e.passes(), "{:#?}", e.problems);
    // The slot, less a disc of 6 cut off 4 from its middle, 10 thick; the boss of 14, 5 high; and
    // the eye of 6 through both.
    let (r, h) = (6.0f64, 4.0f64);
    let cap = r * r * (h / r).acos() - h * (r * r - h * h).sqrt();
    let d_hole = PI * r * r - cap;
    let arm = (60.0 * 24.0 + PI * 144.0 - d_hole) * 10.0 + PI * 49.0 * 5.0 - PI * 9.0 * 15.0;
    // The pin: a cone from 2 to 2.8, a cylinder, and a head of 6 rounded by 1.
    let cone = PI * 0.8 / 3.0 * (4.0 + 5.6 + 7.84);
    let shank = PI * 7.84 * 17.2;
    let head = PI * 25.0 + 2.0 * PI * (5.0 * PI / 4.0 + 1.0 / 3.0);
    for (id, due) in [("arm", arm), ("pin", cone + shank + head)] {
        let m = e.part(id).unwrap().measures.as_ref().unwrap();
        near(m.volume_mm3 / due, 1.0, 1e-9);
    }
    let m = e.part("arm").unwrap().measures.as_ref().unwrap();
    assert_eq!((m.through_holes, m.closed_voids), (2, 0));
    // Steel, as the user said it is; of the pin nothing was said.
    near(m.mass_grams.unwrap(), arm * 7.85 / 1000.0, 1e-6);
    assert!(
        e.part("pin")
            .unwrap()
            .measures
            .as_ref()
            .unwrap()
            .mass_grams
            .is_none()
    );
    // The pin of 5.6 in a hole of 6, its head 2 mm below nothing: 0.2 mm round about, and the head
    // of the pin at 18 − 3 rests on the boss at 15.
    let pair = &e.assembly.as_ref().unwrap().pairs[0];
    assert_eq!(format!("{:?}", pair.contact), "Touching");
}

#[test]
fn the_arm_stands_where_a_turn_and_then_a_move_put_it() {
    let e = made(&lever());
    let arm = e.placed().iter().find(|p| p.id == "arm").unwrap();
    let (s, c) = (0.5, 3.0f64.sqrt() / 2.0);
    // The rows of a turn of 30° counter-clockwise seen from above.
    for (is, due) in arm
        .to
        .r
        .iter()
        .flatten()
        .zip([c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0])
    {
        near(*is, due, 1e-15);
    }
    // The eye, 60 along the arm, is at 100 + 60 cos 30, 10 + 60 sin 30: not mirrored, and not moved
    // before it was turned.
    let eye = arm.to.point(Vec3::new(60.0, 0.0, 0.0));
    near(eye.x, 100.0 + 60.0 * c, 1e-12);
    near(eye.y, 10.0 + 60.0 * s, 1e-12);
    // The kernel's own solid stands there too: the boss of 14 has its axis through the eye.
    let there = e.there(arm).unwrap();
    let found = parametric::review::measured(&Ctx::new(), &there, None).unwrap();
    let boss = found
        .rounds
        .iter()
        .find(|r| (r.diameter_mm - 14.0).abs() < 1e-9)
        .unwrap();
    near(boss.through[0], eye.x, 1e-9);
    near(boss.through[1], eye.y, 1e-9);
    assert_eq!(boss.side, "boss");
    // Two turns do not come to the same the other way round.
    let steps = |a: &str, b: &str| {
        let one = |x: &str| match x {
            "x" => json!({ "rotate": { "axis": [1, 0, 0], "angle": 90 } }),
            _ => json!({ "rotate": { "axis": [0, 0, 1], "angle": 90 } }),
        };
        let to = set(&[("occurrences.arm.place", json!([one(a), one(b)]))]);
        let m = edited(&lever(), &to).unwrap();
        let r = parametric::resolve::resolve(&m).unwrap();
        r.placed[0].to.point(Vec3::new(1.0, 2.0, 3.0)).to_array()
    };
    assert_eq!(steps("x", "z"), [3.0, 1.0, 2.0]);
    assert_eq!(steps("z", "x"), [-2.0, -3.0, 1.0]);
}

#[test]
fn a_turn_about_an_axis_beside_the_origin_and_a_pattern_of_placed_parts() {
    let turned = json!([{ "rotate": { "axis": [0, 0, 1], "angle": 90, "through": [10, 0, 0] } }]);
    let to = set(&[("occurrences.pin.place", turned)]);
    let r = parametric::resolve::resolve(&edited(&lever(), &to).unwrap()).unwrap();
    assert_eq!(
        r.placed[1].to.point(Vec3::ZERO).to_array(),
        [10.0, -10.0, 0.0]
    );
    // Copy k is turned by start + (k − 1) step about the axis, after it is placed.
    let to = set(&[
        (
            "occurrences.pin.place",
            json!([{ "translate": [20, 0, 0] }]),
        ),
        (
            "occurrences.pin.pattern",
            json!({ "axis": { "origin": [5, 0, 0] }, "count": 3, "step": 90, "start": 90 }),
        ),
    ]);
    let r = parametric::resolve::resolve(&edited(&lever(), &to).unwrap()).unwrap();
    let at: Vec<_> = r.placed[1..]
        .iter()
        .map(|p| (p.id.as_str(), p.to.point(Vec3::ZERO).to_array()))
        .collect();
    assert_eq!(
        at,
        [
            ("pin.1", [5.0, 15.0, 0.0]),
            ("pin.2", [-10.0, 0.0, 0.0]),
            ("pin.3", [5.0, -15.0, 0.0]),
        ]
    );
}

/// What the tools say of a plane: u runs along x, and v along normal × x.
#[test]
fn an_upright_plane_is_drawn_on_the_right_way_up() {
    let m = model(&json!({
        "schema": "hsa.parametric-model/v1",
        "parts": { "plate": {
            "profiles": { "side": {
                "plane": { "origin": [100, 10, 20], "normal": [0, -1, 0], "x": [1, 0, 0] },
                "loops": { "edge": { "polygon": [[0, 0], [30, 0], [0, 7]] } }
            } },
            "features": { "body": { "op": "extrude", "profile": "side", "to": 4 } },
            "body": "body"
        } },
        "occurrences": { "plate": { "part": "plate" } }
    }));
    let e = made(&m);
    let p = e.part("plate").unwrap().measures.as_ref().unwrap();
    near(p.volume_mm3 / (30.0 * 7.0 / 2.0 * 4.0), 1.0, 1e-9);
    // Along the normal it goes towards −y, and the height of the outline is up.
    for (got, due) in [
        (p.bbox_min, [100.0, 6.0, 20.0]),
        (p.bbox_max, [130.0, 10.0, 27.0]),
    ] {
        for k in 0..3 {
            near(got[k], due[k], 1e-9);
        }
    }
}
