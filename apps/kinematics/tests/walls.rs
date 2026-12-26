//! A cam and its roller as solids: what is read of the wall, and what a scan says of the two.

mod common;
#[path = "common/solids.rs"]
mod solids;

use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use common::*;
use kinematics::cam::{Cam, Curve, Piece};
use kinematics::mechanism::{Kind, Mechanism};
use kinematics::scan::*;
use kinematics::solve::Solver;
use kinematics::wall::{NoWall, Unfit, read};
use solids::*;
use springrep::boolean::{difference, union};
use springrep::ctx::Ctx;
use springrep::math::{Frame, Transform, Vec2, Vec3};
use springrep::profile::{NamedSegment, Profile};
use springrep::sweep::extrude;
use springrep::topo::Brep;

/// The nose of the cam: radius and how far its middle is off the axis; and the round heel.
const NOSE: (f64, f64) = (8.0, 14.0);
const HEEL: f64 = 15.0;
const R: f64 = 4.0;

/// A cam with a round heel, a round nose and the straight flanks that touch both, from z = 0 to 6,
/// with a bore.
fn cam() -> Brep {
    let (n, d) = NOSE;
    // The way out of a flank against the line of the middles.
    let t = ((HEEL - n) / d).acos();
    let on = |x: f64, r: f64, t: f64| Vec2::new(x + r * t.cos(), r * t.sin());
    let p = Profile::outline(vec![
        NamedSegment::arc(Vec2::ZERO, HEEL, t, TAU - 2.0 * t, "heel"),
        NamedSegment::line(on(0.0, HEEL, -t), on(d, n, -t), "out"),
        NamedSegment::arc(Vec2::new(d, 0.0), n, -t, 2.0 * t, "nose"),
        NamedSegment::line(on(d, n, t), on(0.0, HEEL, t), "back"),
    ]);
    let whole = extrude(&p, &up(0.0, 0.0, 0.0), 6.0, "cam").unwrap();
    difference(&whole, &bar(0.0, 0.0, 5.0, [-1.0, 7.0])).unwrap()
}

/// How far out the roller is where the cam has turned by `deg`: the roller's line is at −`deg` on
/// the cam.
fn far(deg: f64) -> f64 {
    let (n, d) = NOSE;
    let lean = ((HEEL - n) / d).acos();
    let t = (deg.rem_euclid(360.0) - 360.0 * f64::from(deg.rem_euclid(360.0) > 180.0)).to_radians();
    let t = t.abs();
    // On the nose while the way from its middle to the roller is no steeper than the flank's.
    let low = d * t.sin();
    let far = d * t.cos() + ((n + R).powi(2) - low * low).max(0.0).sqrt();
    let nose = low <= n + R && {
        let there = [far * t.cos() - d, far * t.sin()];
        there[1].atan2(there[0]) <= lean + 1e-12 && far > 0.0
    };
    let flank = (HEEL + R) / (t - lean).cos();
    if nose {
        far
    } else if (t - lean).cos() > 0.0 && t < lean {
        flank
    } else {
        HEEL + R
    }
}

/// The base, the cam on its shaft, and a slide along x with the roller on it.
fn driven(wall: Curve) -> Mechanism {
    let mut m = Mechanism {
        bodies: vec![
            body("base", Transform::IDENTITY, true),
            body("cam", Transform::IDENTITY, false),
            body("slide", put(far(0.0), 0.0, 0.0), false),
            body("roller", put(far(0.0), 0.0, 0.0), false),
        ],
        joints: vec![
            joint(
                "shaft",
                Kind::Revolute,
                (0, Frame::WORLD),
                (1, Frame::WORLD),
            ),
            joint(
                "guide",
                Kind::Prismatic,
                (0, along(0.0, 0.0, 0.0)),
                (2, along(0.0, 0.0, 0.0)),
            ),
            joint("pin", Kind::Fixed, (2, Frame::WORLD), (3, Frame::WORLD)),
            joint(
                "rests",
                Kind::CamRoller,
                (1, up(0.0, 0.0, 3.0)),
                (3, up(0.0, 0.0, 3.0)),
            ),
        ],
        driver: 0,
    };
    m.joints[3].cam = Some(Arc::new(Cam { wall, radius: R }));
    m
}

fn contact() -> Frame {
    up(0.0, 0.0, 3.0)
}

/// The slide above the cam, with a pin down into the roller.
fn slide() -> Brep {
    let bar_ = block([-3.0, -3.0, 7.0], [40.0, 3.0, 12.0]);
    union(&bar_, &bar(0.0, 0.0, 2.0, [1.5, 8.0])).unwrap()
}

/// A ring round the pin, from z = 1 to 5.
fn ring(radius: f64) -> Brep {
    difference(
        &bar(0.0, 0.0, radius, [1.0, 5.0]),
        &bar(0.0, 0.0, 2.05, [0.0, 6.0]),
    )
    .unwrap()
}

fn all(cam: Brep, roller: Brep) -> [Solid; 4] {
    [None, some(cam), some(slide()), some(roller)]
}

#[test]
fn a_wall_is_read_from_the_solid_piece_by_piece() {
    let wall = read(&Ctx::new(), &cam(), &contact()).unwrap();
    assert_eq!(wall.pieces().len(), 4);
    let (n, d) = NOSE;
    let mut bends: Vec<Option<f64>> = wall.pieces().iter().map(Piece::bend).collect();
    bends.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(bends[0].is_none() && bends[1].is_none());
    assert!((bends[2].unwrap() - n).abs() < 1e-12 && (bends[3].unwrap() - HEEL).abs() < 1e-12);
    for k in 0..4 {
        assert!(wall.corner(k).abs() < 1e-9, "{k}: {}", wall.corner(k));
    }
    // Of the hull of two discs, by hand.
    let t = ((HEEL - n) / d).acos();
    let flanks = (d * d - (HEEL - n).powi(2)).sqrt() * (HEEL + n);
    let due = flanks + HEEL * HEEL * (PI - t) + n * n * t;
    assert!((wall.area() - due).abs() < 1e-9, "{} {due}", wall.area());
    assert!((wall.farthest([0.0, 0.0]) - (d + n)).abs() < 1e-12);
    // From above or below, and in axes of one's own, it is the same wall.
    let under = frame(v(0.0, 0.0, 3.0), -Vec3::Z, Vec3::Y);
    let seen = read(&Ctx::new(), &cam(), &under).unwrap();
    assert!((seen.area() - due).abs() < 1e-9);
    // (30, 4) is (4, 30) there, with the two axes changed over.
    let (a, b) = (wall.nearest([30.0, 4.0]).off, seen.nearest([4.0, 30.0]).off);
    assert!((a - b).abs() < 1e-12, "{a} {b}");
}

#[test]
fn what_is_no_wall_is_refused() {
    let ctx = Ctx::new();
    assert_eq!(read(&ctx, &cam(), &up(0.0, 0.0, 9.0)), Err(NoWall::Missed));
    let two = union(&cam(), &bar(60.0, 0.0, 3.0, [0.0, 6.0]));
    if let Ok(two) = two {
        assert_eq!(read(&ctx, &two, &contact()), Err(NoWall::InPieces));
    }
    // A round bar cut aslant has an ellipse.
    let lean = frame(v(0.0, 0.0, 3.0), v(0.3, 0.0, 1.0), Vec3::Y);
    let bar_ = bar(0.0, 0.0, 10.0, [-20.0, 20.0]);
    assert_eq!(read(&ctx, &bar_, &lean), Err(NoWall::Bent("ellipse")));
}

#[test]
fn a_roller_on_its_cam_is_settled_by_the_joint_over_the_whole_way() {
    let wall = read(&Ctx::new(), &cam(), &contact()).unwrap();
    let s = Solver::new(driven(wall), 0.0, 360.0).unwrap();
    assert!(s.faults().is_empty(), "{:?}", s.faults());
    for k in 0..720 {
        let deg = 0.5 * k as f64 + 0.123;
        let x = s.pose(deg).unwrap().bodies[2].t.x;
        assert!((x - far(deg)).abs() < 1e-9, "{deg}: {x} {}", far(deg));
    }
    let r = scan(
        &Ctx::new(),
        &s,
        &all(cam(), ring(R)),
        &[],
        &Settings::over(0.0, 360.0),
    )
    .unwrap();
    assert_eq!(r.coverage, Coverage::Continuous);
    assert_eq!(r.unfit, []);
    let p = r.pair(1, 3).unwrap();
    assert_eq!(p.status, Status::Contact, "{p:?}");
    assert!(p.depth.unwrap() < 1e-8 && p.unsettled == 0);
    assert_eq!(p.methods, [Method::HeldByJoint]);
    assert_eq!(p.touches, None);
    // The slide itself, whose pin ends inside the roller, stays clear of the cam: by the roller's
    // radius less its own.
    let p = r.pair(1, 2).unwrap();
    assert_eq!(p.status, Status::Clear, "{p:?}");
    assert!(
        p.at_least.unwrap() <= 1.0 + 1e-9 && p.at_least.unwrap() > 0.8,
        "{p:?}"
    );
}

/// What the scan says of the cam and the roller where the joint alone does not settle them.
fn told(cam: Brep, roller: Brep, over: [f64; 2]) -> (Unfit, Status) {
    let wall = read(&Ctx::new(), &cam, &contact()).unwrap();
    let s = Solver::new(driven(wall), 0.0, 360.0).unwrap();
    let mut settings = Settings::over(over[0], over[1]);
    settings.kernel_calls = 300;
    settings.node_visits = 100_000_000;
    let r = scan(&Ctx::new(), &s, &all(cam, roller), &[], &settings).unwrap();
    let [(3, why)] = r.unfit.as_slice() else {
        panic!("{:?}", r.unfit);
    };
    let p = r.pair(1, 3).unwrap();
    assert!(!p.methods.contains(&Method::HeldByJoint));
    (why.clone(), p.status)
}

#[test]
fn a_flange_on_the_roller_that_runs_into_the_cam_is_found() {
    // 1 mm wider than the roller, between the cam's two faces.
    let flanged = union(&ring(R), &ring_from(R + 1.0, [4.0, 5.0])).unwrap();
    let (why, status) = told(cam(), flanged, [0.0, 40.0]);
    assert!(
        matches!(why, Unfit::Wider(by) if (by - 1.0).abs() < 1e-9),
        "{why:?}"
    );
    assert_eq!(status, Status::Overlap);
}

fn ring_from(radius: f64, z: [f64; 2]) -> Brep {
    difference(
        &bar(0.0, 0.0, radius, z),
        &bar(0.0, 0.0, 2.05, [z[0] - 1.0, z[1] + 1.0]),
    )
    .unwrap()
}

#[test]
fn a_step_on_the_cam_where_the_roller_goes_is_found() {
    // A collar that sticks out over the heel, in the height of the roller's upper end.
    let stepped = union(&cam(), &ring_from(HEEL + 1.0, [4.5, 6.0])).unwrap();
    let (why, status) = told(stepped, ring(R), [150.0, 190.0]);
    assert!(
        matches!(why, Unfit::Steps(h) if (h - 1.5).abs() < 1e-9),
        "{why:?}"
    );
    assert_eq!(status, Status::Overlap);
    // Above the roller it is in nobody's way, and the joint settles the pair again.
    let high = union(&cam(), &ring_from(HEEL + 1.0, [5.2, 6.0])).unwrap();
    let wall = read(&Ctx::new(), &high, &contact()).unwrap();
    let s = Solver::new(driven(wall), 0.0, 360.0).unwrap();
    let mut solids = all(high, ring(R));
    solids[2] = None;
    let r = scan(&Ctx::new(), &s, &solids, &[], &Settings::over(0.0, 360.0)).unwrap();
    assert_eq!(r.unfit, []);
    assert_eq!(r.pair(1, 3).unwrap().status, Status::Contact);
}

#[test]
fn a_roller_of_another_radius_than_was_told_is_no_contact() {
    let (why, status) = told(cam(), ring(R - 0.1), [0.0, 40.0]);
    assert_eq!(why, Unfit::NoRim);
    // It keeps off the cam by what it lacks.
    assert_eq!(status, Status::Clear);
}

#[test]
fn the_bar_over_the_cam_may_be_as_wide_as_it_likes_and_not_lower() {
    // The roller goes through the top of the cam into the bar that carries it.
    let carried = |low: f64| {
        let wide = block([-9.0, -7.0, low], [60.0, 7.0, 12.0]);
        union(&bar(0.0, 0.0, R, [1.0, 8.0]), &wide).unwrap()
    };
    let wall = read(&Ctx::new(), &cam(), &contact()).unwrap();
    let s = Solver::new(driven(wall), 0.0, 360.0).unwrap();
    let mut solids = all(cam(), carried(7.0));
    solids[2] = None;
    let r = scan(&Ctx::new(), &s, &solids, &[], &Settings::over(0.0, 360.0)).unwrap();
    assert_eq!(r.unfit, []);
    let p = r.pair(1, 3).unwrap();
    assert_eq!(p.status, Status::Contact);
    assert_eq!(p.methods, [Method::HeldByJoint]);
    // Lowered into the cam it is found out.
    let (why, status) = told(cam(), carried(5.0), [0.0, 40.0]);
    assert!(matches!(why, Unfit::Wider(by) if by > 1.0), "{why:?}");
    assert_eq!(status, Status::Overlap);
}
