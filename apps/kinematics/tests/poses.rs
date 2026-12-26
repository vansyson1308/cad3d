//! The poses of whole mechanisms against what the drawing board says of them.

mod common;

use common::*;
use kinematics::mechanism::{Fault, Kind, Mechanism};
use kinematics::solve::{NoPose, Solver};
use springrep::math::{Frame, Transform, Vec3};

const NEAR: f64 = 1e-9;

fn solver(m: Mechanism, from: f64, to: f64) -> Solver {
    let s = Solver::new(m, from, to).unwrap();
    assert!(s.faults().is_empty(), "{:?}", s.faults());
    s
}

/// Whole degrees and some between, forward, backward and jumping about.
fn angles(from: f64, to: f64) -> Vec<f64> {
    let whole = (to - from) as usize;
    let mut out: Vec<f64> = (0..=whole).map(|k| from + k as f64).collect();
    out.extend((0..whole).rev().map(|k| from + k as f64));
    // The golden angle goes everywhere and never twice to one place.
    out.extend((1..60).map(|k| from + (f64::from(k) * 137.507_764).rem_euclid(to - from)));
    out
}

#[test]
fn two_pins_on_one_wheel_carry_two_slides() {
    for (at, pins) in [
        (0.0, [(12.0, 0.0), (8.0, 30.0)]),
        (77.0, [(12.0, 0.0), (8.0, 30.0)]),
        (0.0, [(12.0, 0.0), (10.0, -15.0)]),
        (0.0, [(3.7, 101.0), (21.25, -160.5)]),
    ] {
        let s = solver(two_slides(pins, at), 0.0, 360.0);
        let f = s.freedom();
        assert_eq!(
            (f.without_driver, f.with_driver, f.redundant),
            (1, 0, 0),
            "{f:?}"
        );
        let (mut worst, mut squares, mut n) = (0.0f64, 0.0, 0.0);
        for a in angles(0.0, 360.0) {
            let p = s.pose(a).unwrap();
            let due = |(r, deg): (f64, f64)| {
                let (s, c) = (deg + a).to_radians().sin_cos();
                (r * c, r * s)
            };
            let off = [
                p.bodies[ACROSS].t - v(due(pins[0]).0, 0.0, 0.0),
                p.bodies[UPWARD].t - v(0.0, due(pins[1]).1, 0.0),
            ];
            for d in off {
                worst = worst.max(d.norm());
                squares += d.dot(d);
                n += 1.0;
            }
            // The pins' travel along their slots is the other half of their way round.
            assert!((p.joints[3].value - due(pins[0]).1).abs() < NEAR, "{a}");
            assert!((p.joints[4].value - due(pins[1]).0).abs() < NEAR, "{a}");
            assert!(
                p.worst().mm < NEAR && p.worst().rad < NEAR,
                "{a}: {:?}",
                p.worst()
            );
            assert!(p.squareness() < 1e-14, "{}", p.squareness());
        }
        let rms = f64::sqrt(squares / n);
        println!("placed at {at}: worst {worst:.3e} mm, rms {rms:.3e} mm");
        assert!(worst < NEAR);
        let [least, most] = s.extremes(|p| p.bodies[ACROSS].t.x).unwrap();
        assert!((most.1 - least.1 - 2.0 * pins[0].0).abs() < 1e-9);
        let [least, most] = s.extremes(|p| p.bodies[UPWARD].t.y).unwrap();
        assert!((most.1 - least.1 - 2.0 * pins[1].0).abs() < 1e-9);
    }
}

#[test]
fn the_same_angle_has_the_same_pose_whatever_was_asked_before() {
    let m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    let (one, other) = (solver(m.clone(), 0.0, 360.0), solver(m, 0.0, 360.0));
    let all = angles(0.0, 360.0);
    let there: Vec<_> = all.iter().map(|&a| one.pose(a).unwrap()).collect();
    for (&a, p) in all.iter().zip(&there).rev() {
        assert_eq!(*p, other.pose(a).unwrap());
    }
}

/// The whole cluster set down turned and moved: each body goes the same way seen from the base.
#[test]
fn a_mechanism_set_down_elsewhere_goes_the_same_way_in_its_own_axes() {
    let tilt = Transform::rotation(v(3.0, -4.0, 5.0), v(1.0, 2.0, -0.5), 1.234);
    let by = tilt.then(&Transform::translation(v(211.0, -87.0, 45.0)));
    for m in [
        two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0),
        slider_crank(20.0, 55.0, 6.0, 30.0),
        four_bar(20.0, 60.0, 45.0, 70.0, 40.0),
    ] {
        let here = solver(m.clone(), 0.0, 360.0);
        let there = solver(moved(&m, &by), 0.0, 360.0);
        for a in angles(0.0, 360.0) {
            let (p, q) = (here.pose(a).unwrap(), there.pose(a).unwrap());
            for (x, y) in p.bodies.iter().zip(&q.bodies) {
                let y = y.then(&by.inverse());
                let far = (0..3)
                    .flat_map(|i| (0..3).map(move |j| (i, j)))
                    .map(|(i, j)| (x.r[i][j] - y.r[i][j]).abs())
                    .fold(x.t.dist(y.t), f64::max);
                assert!(far < 1e-9, "{a}: {far:e}");
            }
        }
    }
}

#[test]
fn a_crank_and_rod_push_a_slide() {
    let (r, l, e) = (20.0, 55.0, 6.0);
    for at in [0.0, 30.0, 200.0] {
        let s = solver(slider_crank(r, l, e, at), 0.0, 360.0);
        let f = s.freedom();
        assert_eq!(
            (f.without_driver, f.with_driver, f.redundant),
            (1, 0, 0),
            "{f:?}"
        );
        for a in angles(0.0, 360.0) {
            let p = s.pose(a).unwrap();
            let (sin, cos) = a.to_radians().sin_cos();
            // The rod is the slant side of a right triangle.
            let x = r * cos + (l * l - (e - r * sin) * (e - r * sin)).sqrt();
            assert!(p.bodies[3].t.dist(v(x, e, 0.0)) < NEAR, "{a}");
            assert!(p.worst().mm < NEAR);
        }
    }
}

#[test]
fn four_bars_go_round() {
    // The shortest and the longest are together less than the other two: the crank goes all round.
    let (a, b, c, d) = (20.0, 60.0, 45.0, 70.0);
    let s = solver(four_bar(a, b, c, d, 40.0), 0.0, 360.0);
    for deg in angles(0.0, 360.0) {
        let p = s.pose(deg).unwrap();
        let (sin, cos) = deg.to_radians().sin_cos();
        let q = circles_meet((a * cos, a * sin), b, (d, 0.0), c);
        let end = p.bodies[3].point(v(c, 0.0, 0.0));
        assert!(end.dist(v(q.0, q.1, 0.0)) < NEAR, "{deg}: {end:?} {q:?}");
        assert!(p.worst().mm < NEAR);
    }
}

/// A rocker that cannot follow the crank all the way: the last angle is where rod and rocker lie in
/// one line.
#[test]
fn bars_that_do_not_reach_say_where_they_end() {
    let (a, b, c, d) = (50.0, 30.0, 45.0, 60.0);
    let s = solver(four_bar(a, b, c, d, 40.0), 0.0, 180.0);
    let far = (a * a + d * d - (b + c) * (b + c)) / (2.0 * a * d);
    let last = far.acos().to_degrees();
    let reach = s.reach();
    let (_, top) = reach.whole.unwrap();
    println!("ends at {top}, by the drawing at {last}");
    assert!(top <= last && last - top < 1e-3, "{top} {last}");
    let (at, why) = reach.above.unwrap();
    assert!((at - last).abs() < 0.01, "{at}");
    assert!(
        matches!(why, NoPose::NoSolution { .. } | NoPose::Singular { .. }),
        "{why:?}"
    );
    assert!(s.pose(last - 0.5).is_ok());
    for past in [last + 0.01, last + 1.0, 180.0] {
        assert!(s.pose(past).is_err(), "{past}");
    }
}

#[test]
fn without_its_slot_a_slide_is_told_of_as_free() {
    let mut m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    m.joints.remove(4);
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    let f = s.freedom();
    assert_eq!((f.without_driver, f.with_driver), (2, 1), "{f:?}");
    assert_eq!(f.free, [2], "the guide the second slide is on");
    assert_eq!(s.pose(10.0), Err(NoPose::Undetermined { free: vec![2] }));
}

#[test]
fn a_body_no_joint_holds_is_told_of_and_not_held() {
    let mut m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    m.bodies.push(body("stray", put(50.0, 0.0, 0.0), false));
    let faults = Solver::new(m, 0.0, 360.0).unwrap_err();
    assert_eq!(faults, [Fault::Loose { bodies: vec![4] }]);
}

/// A second slot on the first slide for the second pin, which does not go with the first.
#[test]
fn joints_that_contradict_each_other_have_no_pose() {
    let mut m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    // Through where the pin is at 0 degrees, so that it is placed right and only fails moving.
    let x = 8.0 * 30f64.to_radians().cos() - 12.0;
    let pin = m.joints[4].on_b;
    m.joints.push(joint(
        "wrong",
        Kind::PinInSlot,
        (ACROSS, flat(x, 0.0, 90.0)),
        (WHEEL, pin),
    ));
    let s = solver(m, 0.0, 360.0);
    assert_eq!(s.freedom().redundant, 1);
    assert!(s.freedom().redundant_in.contains(&5));
    match s.pose(45.0) {
        Err(NoPose::NoSolution {
            off, contradictory, ..
        }) => {
            assert!(contradictory);
            assert!(!off.is_empty());
        }
        other => panic!("{other:?}"),
    }
    assert!(s.pose(0.0).is_ok());
}

/// The same slot said twice says nothing new, and does no harm.
#[test]
fn a_joint_said_twice_is_redundant_and_solved() {
    let mut m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    let again = m.joints[4].clone();
    m.joints.push(again);
    let s = solver(m, 0.0, 360.0);
    assert_eq!((s.freedom().redundant, s.freedom().with_driver), (1, 0));
    let p = s.pose(123.4).unwrap();
    let due = 8.0 * 153.4f64.to_radians().sin();
    assert!((p.bodies[UPWARD].t.y - due).abs() < NEAR);
}

#[test]
fn bounds_are_told_with_how_far_past() {
    let mut m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    m.joints[1].max = Some(10.0);
    m.joints[4].min = Some(-8.0);
    m.joints[4].max = Some(8.0);
    let s = solver(m, 0.0, 360.0);
    let p = s.pose(0.0).unwrap();
    assert!((p.joints[1].past - 2.0).abs() < NEAR && !p.within_bounds());
    // The pin's travel just touches its bounds here, which is within them.
    for a in [150.0, 330.0] {
        assert_eq!(s.pose(a).unwrap().joints[4].past, 0.0, "{a}");
    }
    assert!(s.pose(90.0).unwrap().within_bounds());
}

/// An angle and one a whole turn from it are one placing: a rocker that swings about 180 is within
/// bounds of 170 to 190 on both sides of it, wherever it is placed.
#[test]
fn bounds_across_half_a_turn_are_kept_from_every_placing() {
    let (a, b, c, d) = (20.0, 60.0, 45.0, 70.0);
    for k in [1, 2, 3] {
        // Which way it goes round while the crank does, in its own angle from where it is placed.
        let bare = solver(four_bar(a, b, c, d, 40.0), 0.0, 360.0);
        let at = |deg: f64| bare.pose(deg).unwrap().joints[k].value.to_degrees();
        let all: Vec<f64> = (0..=720).map(|i| at(f64::from(i) / 2.0)).collect();
        let least = all.iter().copied().fold(f64::INFINITY, f64::min);
        let most = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let middle = (least + most) / 2.0;
        for (about, from) in [(180.0, 5.0), (180.0, 95.0), (-180.0, 200.0), (540.0, 290.0)] {
            let mut m = four_bar(a, b, c, d, from);
            // The zero of the angle is put where the middle of its swing is `about`.
            let on = &m.joints[k].on_a;
            let turn = put(0.0, 0.0, middle - about);
            m.joints[k].on_a = frame(on.origin, on.z, turn.vector(on.x));
            let half = (most - least) / 2.0 + 0.01;
            m.joints[k].min = Some((about - half).to_radians());
            m.joints[k].max = Some((about + half).to_radians());
            let s = solver(m.clone(), 0.0, 360.0);
            for deg in angles(0.0, 360.0) {
                let j = s.pose(deg).unwrap().joints[k].clone();
                let due = at(deg) - middle + about;
                assert_eq!(j.past, 0.0, "{k} {about} {from} {deg}: {j:?}");
                assert!(
                    (j.value.to_degrees() - due).abs() < 1e-6,
                    "{deg}: {j:?} {due}"
                );
            }
            // Where the bounds are too tight it is as far past them as it goes.
            m.joints[k].max = Some((about + half - 1.01).to_radians());
            let s = solver(m, 0.0, 360.0);
            let past = (0..=720).map(|i| s.pose(f64::from(i) / 2.0).unwrap().joints[k].past);
            let past = past.fold(0.0, f64::max).to_degrees();
            assert!((past - 1.0).abs() < 1e-3, "{k} {about} {from}: {past}");
        }
    }
}

#[test]
fn a_joint_that_does_not_hold_where_placed_is_named() {
    let mut m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    m.bodies[ACROSS].placed = put(12.5, 0.0, 0.0);
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    match s.faults() {
        [Fault::Placed { joint: 3, off }] => assert!((off.mm - 0.5).abs() < 1e-12),
        other => panic!("{other:?}"),
    }
    // It is still solved: at the angle it is placed for, the slide stands where the pin is.
    assert!((s.pose(0.0).unwrap().bodies[ACROSS].t.x - 12.0).abs() < NEAR);
}

#[test]
fn a_guide_tilted_out_of_the_plane_is_not_taken_for_flat() {
    let mut m = two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0);
    let tilted = frame(Vec3::ZERO, v(1.0, 0.0, 0.01), Vec3::Y);
    (m.joints[1].on_a, m.joints[1].on_b) = (tilted, tilted);
    match &Solver::new(m, 0.0, 360.0).unwrap_err()[..] {
        [Fault::NotFlat { joint: 3, around }] => assert_eq!(around, &[1, 0]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_chain_in_space_needs_no_plane() {
    // A second turning joint square to the first, with nothing to hold it but a fixed arm.
    let mut m = Mechanism {
        bodies: vec![
            body("base", Transform::IDENTITY, true),
            body("mast", Transform::IDENTITY, false),
            body("arm", Transform::translation(v(5.0, 0.0, 9.0)), false),
        ],
        joints: vec![
            joint("mast", Kind::Revolute, (0, Frame::WORLD), (1, Frame::WORLD)),
            joint("arm", Kind::Fixed, (1, Frame::WORLD), (2, Frame::WORLD)),
        ],
        driver: 0,
    };
    let s = solver(m.clone(), -720.0, 720.0);
    let p = s.pose(-630.0).unwrap();
    assert!(
        p.bodies[2].t.dist(v(0.0, 5.0, 9.0)) < 1e-12,
        "{:?}",
        p.bodies[2].t
    );
    m.joints[1] = joint(
        "elbow",
        Kind::Revolute,
        (1, frame(v(5.0, 0.0, 9.0), Vec3::Y, Vec3::X)),
        (2, frame(Vec3::ZERO, Vec3::Y, Vec3::X)),
    );
    let s = solver(m, 0.0, 90.0);
    assert_eq!(s.freedom().with_driver, 1);
    assert_eq!(s.freedom().free, [1]);
}

/// A bar on two pins in two crossed slots, neither of them carried by anything else but the slots:
/// its middle goes round a circle.
#[test]
fn a_bar_in_two_slots_is_carried_by_slots_alone() {
    // The crank holds the middle of the bar; the bar's ends run in the crossed slots of the base.
    // By the drawing the bar leans the other way by as much as the crank turns.
    let half = 30.0;
    let at = 35.0f64;
    let (s0, c0) = at.to_radians().sin_cos();
    let m = Mechanism {
        bodies: vec![
            body("base", Transform::IDENTITY, true),
            body("crank", put(0.0, 0.0, at), false),
            body("bar", put(half * c0, half * s0, -at), false),
        ],
        joints: vec![
            joint(
                "shaft",
                Kind::Revolute,
                (0, Frame::WORLD),
                (1, Frame::WORLD),
            ),
            joint(
                "slot",
                Kind::PinInSlot,
                (0, flat(0.0, 0.0, 0.0)),
                (2, flat(half, 0.0, 0.0)),
            ),
            joint(
                "middle",
                Kind::Revolute,
                (1, flat(half, 0.0, 0.0)),
                (2, flat(0.0, 0.0, 0.0)),
            ),
        ],
        driver: 0,
    };
    let s = solver(m, 0.0, 85.0);
    assert_eq!(
        (s.freedom().without_driver, s.freedom().with_driver),
        (1, 0)
    );
    for a in angles(0.0, 85.0) {
        let p = s.pose(a).unwrap();
        let other_end = p.bodies[2].point(v(-half, 0.0, 0.0));
        // It runs up and down x = 0 though nothing there holds it.
        let due = v(0.0, 2.0 * half * a.to_radians().sin(), 0.0);
        assert!(other_end.dist(due) < NEAR, "{a}: {other_end:?}");
    }
}

/// Two like loops one behind the other, the rocker of the first being the crank of the second. The
/// first has no say in what hangs on it: it goes as it does alone, also where both loops lie almost
/// flat at one angle, and where both do lie flat neither is taken through it in silence.
#[test]
fn a_loop_behind_a_loop_hides_no_singular_pose() {
    let (r, l) = (20.0, 60.0);
    // How much longer the rods are than the bases. With none both loops lie flat at 180 degrees.
    for longer in [0.0, 1e-6, 1e-3] {
        for at in [37.77, 41.3, 52.9] {
            let first = four_bar(r, l + longer, r, l, at);
            let turned = first.bodies[3].placed.r;
            let on = turned[1][0].atan2(turned[0][0]).to_degrees();
            let behind = moved(
                &four_bar(r, l + longer, r, l, on),
                &Transform::translation(v(l, 0.0, 0.0)),
            );
            let mut both = first.clone();
            both.bodies.extend(behind.bodies[2..].iter().cloned());
            for (k, [a, b]) in [(1, [3, 4]), (2, [4, 5]), (3, [0, 5])] {
                let mut j = behind.joints[k].clone();
                (j.a, j.b) = (a, b);
                j.id += "2";
                both.joints.push(j);
            }
            // The base of the second begins where that of the first ends.
            both.joints[6].on_a.origin.x += l;
            let (alone, both) = (solver(first, 0.0, 360.0), solver(both, 0.0, 360.0));
            if longer == 0.0 {
                let why = both
                    .reach()
                    .above
                    .expect("it does not go past 180 degrees")
                    .1;
                assert!(matches!(why, NoPose::Singular { near } if (near - 180.0).abs() < 0.01));
                assert!(both.pose(200.0).is_err());
            }
            let mut n = 0;
            for deg in angles(0.0, 360.0) {
                if let (Ok(p), Ok(q)) = (alone.pose(deg), both.pose(deg)) {
                    let off = p.bodies[3].point(v(r, 0.0, 0.0)) - q.bodies[3].point(v(r, 0.0, 0.0));
                    assert!(
                        off.norm() < 1e-7,
                        "{longer} from {at}, {deg}: off by {off:?}"
                    );
                    n += 1;
                }
            }
            assert!(n > 150, "{longer} from {at}: {n}");
        }
    }
}

/// A table on three equal cranks: one says nothing the others do not, and which of them matters
/// changes on the way round. Where their pivots are no line it goes round, and never turns.
#[test]
fn a_table_on_three_cranks_goes_round() {
    let (r, pivots) = (20.0, [(0.0, 0.0), (60.0, 0.0), (20.0, 50.0)]);
    for at in [10.3, 41.3, 70.7, 88.0, 135.2] {
        let (s, c) = f64::to_radians(at).sin_cos();
        let mut m = Mechanism {
            bodies: vec![
                body("base", Transform::IDENTITY, true),
                body("table", put(r * c, r * s, 0.0), false),
            ],
            joints: Vec::new(),
            driver: 0,
        };
        for (k, (x, y)) in pivots.into_iter().enumerate() {
            m.bodies.push(body("crank", put(x, y, at), false));
            let (crank, pin) = (k + 2, Kind::Revolute);
            let low = (0, flat(x, y, 0.0));
            m.joints.push(joint("low", pin, low, (crank, Frame::WORLD)));
            let high = (crank, flat(r, 0.0, 0.0));
            m.joints
                .push(joint("high", pin, high, (1, flat(x, y, 0.0))));
        }
        let s = solver(m, 0.0, 360.0);
        assert_eq!((s.freedom().redundant, s.freedom().with_driver), (1, 0));
        let reach = s.reach();
        assert_eq!(reach.whole, Some((0.0, 360.0)), "from {at}: {reach:?}");
        for deg in angles(0.0, 360.0) {
            let p = s.pose(deg).unwrap();
            let (sin, cos) = deg.to_radians().sin_cos();
            let table = &p.bodies[1];
            assert!((table.t - v(r * cos, r * sin, 0.0)).norm() < NEAR, "{deg}");
            assert!((table.r[0][0] - 1.0).abs() < NEAR && table.r[1][0].abs() < NEAR);
            assert!(p.least_singular > 0.1, "{deg}: {}", p.least_singular);
        }
        // And it is proved between the angles too.
        let c = s.cover(0.0, 360.0, [5.0, 1e-3], |_| true).unwrap();
        assert!(c.left.is_empty(), "from {at}: {:?}", c.left);
    }
}
