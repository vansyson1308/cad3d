//! On which bodies a place hangs, on mechanisms small enough to see it on paper: what a place goes by
//! is told apart from what is only carried along by it.

mod common;

use std::collections::BTreeSet;

use common::*;
use kinematics::mechanism::{Kind, Mechanism};
use kinematics::solve::Solver;
use springrep::math::{Frame, Transform, Vec3};

const ANGLES: [f64; 3] = [47.0, 148.0, 277.0];

/// A place on a body that is on none of its joints.
const PLACE: Vec3 = Vec3::new(7.0, 3.0, 0.0);

/// The ids of the bodies that [`PLACE`] on `of` hangs on, of all that do not stand still.
fn hangs(m: &Mechanism, of: &str) -> Option<BTreeSet<String>> {
    let solver = Solver::new(m.clone(), 0.0, 360.0).unwrap_or_else(|f| panic!("{f:?}"));
    let poses = ANGLES.map(|a| solver.pose(a).unwrap_or_else(|e| panic!("{e:?}")).bodies);
    on(m, of, &poses)
}

fn on(m: &Mechanism, of: &str, poses: &[Vec<Transform>]) -> Option<BTreeSet<String>> {
    at(m, of, PLACE, poses)
}

fn at(m: &Mechanism, of: &str, place: Vec3, poses: &[Vec<Transform>]) -> Option<BTreeSet<String>> {
    let poses: Vec<&[Transform]> = poses.iter().map(Vec::as_slice).collect();
    let of = m.bodies.iter().position(|b| b.id == of).expect("a body");
    let all: BTreeSet<usize> = (0..m.bodies.len()).collect();
    let loose = all.iter().copied().filter(|&i| !m.bodies[i].ground);
    let found = m.hangs_on(&poses, of, place, &all, &loose.collect())?;
    Some(found.iter().map(|&i| m.bodies[i].id.clone()).collect())
}

fn ids(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|s| (*s).to_string()).collect()
}

/// `m` with one body more, held by `joints`: on a body of `m` each, and with its frames there and on
/// the new one.
fn and(m: &Mechanism, id: &str, joints: &[(Kind, usize, Frame, Frame)]) -> Mechanism {
    let mut m = m.clone();
    let new = m.bodies.len();
    // Where the first joint puts it, with nothing between its two frames.
    let (_, a, on_a, on_b) = joints[0];
    let there = on_b.to_transform().inverse().then(&on_a.to_transform());
    m.bodies
        .push(body(id, there.then(&m.bodies[a].placed), false));
    for (k, (kind, a, on_a, on_b)) in joints.iter().enumerate() {
        let name = format!("{id}_{k}");
        m.joints
            .push(joint(&name, *kind, (*a, *on_a), (new, *on_b)));
    }
    m
}

#[test]
fn every_bar_of_a_loop_is_needed() {
    let m = four_bar(20.0, 60.0, 45.0, 70.0, 30.0);
    let all = ids(&["crank", "rod", "rocker"]);
    for of in ["rod", "rocker"] {
        assert_eq!(hangs(&m, of), Some(all.clone()), "{of}");
    }
    // The crank stands where the driver says, with or without the others.
    assert_eq!(hangs(&m, "crank"), Some(ids(&["crank"])));
    // So does the pin on it, which is a place on the rod too.
    let placed = [m.bodies.iter().map(|b| b.placed).collect::<Vec<_>>()];
    let pin = at(&m, "rod", Vec3::ZERO, &placed);
    assert_eq!(pin, Some(ids(&["crank", "rod"])));
    let m = slider_crank(12.0, 40.0, 3.0, 25.0);
    assert_eq!(hangs(&m, "slide"), Some(ids(&["crank", "rod", "slide"])));
}

#[test]
fn it_is_the_same_wherever_and_however_large_it_is_drawn() {
    let by = frame(v(700.0, -40.0, 12.0), v(1.0, 2.0, -1.0), v(2.0, -1.0, 0.0));
    for m in [
        slider_crank(12.0, 40.0, 3.0, 25.0),
        slider_crank(0.4, 900.0, 0.1, 25.0),
        slider_crank(200.0, 900.0, 40.0, 25.0),
    ] {
        let there = moved(&m, &by.to_transform());
        for m in [m, there] {
            assert_eq!(hangs(&m, "slide"), Some(ids(&["crank", "rod", "slide"])));
        }
    }
}

/// The second slide has its guide on the first. A way through the joints from the wheel to the first
/// slide leads through it, and yet the first goes where its own pin takes it.
#[test]
fn what_is_carried_along_is_not_what_it_hangs_on() {
    let mut m = two_slides([(12.0, 0.0), (9.0, 40.0)], 25.0);
    assert_eq!(hangs(&m, "across"), Some(ids(&["wheel", "across"])));
    let guide = m.joints.iter().position(|j| j.id == "guide_y").unwrap();
    m.joints[guide].a = ACROSS;
    // Along y still, and moved out of the way that the first one is placed.
    let across = m.bodies[ACROSS].placed;
    m.bodies[UPWARD].placed.t.x = across.t.x;
    m.joints[guide].on_a = along(0.0, 0.0, 90.0);
    assert_eq!(hangs(&m, "across"), Some(ids(&["wheel", "across"])));
    // The second hangs on both.
    let all = ids(&["wheel", "across", "upward"]);
    assert_eq!(hangs(&m, "upward"), Some(all));
}

#[test]
fn of_two_that_do_the_same_neither_is_needed() {
    let m = two_slides([(12.0, 0.0), (9.0, 40.0)], 25.0);
    let there = |x: f64| flat(x, 5.0, 0.0);
    // Two plates, each fixed to the first slide, and a nose fixed to both.
    let m = and(
        &m,
        "one",
        &[(Kind::Fixed, ACROSS, there(3.0), Frame::WORLD)],
    );
    let m = and(
        &m,
        "other",
        &[(Kind::Fixed, ACROSS, there(8.0), Frame::WORLD)],
    );
    let nose = [
        (Kind::Fixed, 4, flat(4.0, 0.0, 0.0), Frame::WORLD),
        (Kind::Fixed, 5, flat(-1.0, 0.0, 0.0), Frame::WORLD),
    ];
    let both = and(&m, "nose", &nose);
    let solver = Solver::new(m.clone(), 0.0, 360.0).expect("a mechanism");
    // The nose stands where either plate has it.
    let poses = ANGLES.map(|a| {
        let mut all = solver.pose(a).expect("a pose").bodies;
        all.push(flat(4.0, 0.0, 0.0).to_transform().then(&all[4]));
        all
    });
    let needed = ids(&["wheel", "across", "nose"]);
    assert_eq!(on(&both, "nose", &poses), Some(needed));
    let mut single = both.clone();
    single.joints.pop();
    let needed = ids(&["wheel", "across", "one", "nose"]);
    assert_eq!(on(&single, "nose", &poses), Some(needed));
}

#[test]
fn a_cam_holds_what_rests_on_it_also_where_it_stands_still() {
    let far = 5.0 + 20.0 + 4.0;
    for (middle, far) in [(5.0, far), (0.0, 24.0)] {
        let m = follower(circle(middle, 0.0, 20.0), 4.0, 0.0, far);
        assert_eq!(hangs(&m, "slide"), Some(ids(&["cam", "slide"])), "{middle}");
    }
}

#[test]
fn what_nothing_holds_hangs_on_nothing_that_can_be_told() {
    let whole = four_bar(20.0, 60.0, 45.0, 70.0, 30.0);
    let mut m = whole.clone();
    let poses = [m.bodies.iter().map(|b| b.placed).collect::<Vec<_>>()];
    assert!(on(&m, "rod", &poses).is_some());
    m.joints.retain(|j| j.id != "c");
    assert_eq!(on(&m, "rod", &poses), None);
    assert_eq!(on(&whole, "rod", &[]), None);
}
