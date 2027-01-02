//! A roller on a cam and a point on a plane, against what the drawing board says of them. No
//! expected figure here is read from the solver.

mod common;

use std::f64::consts::PI;

use common::*;
use kinematics::cam::{Curve, Piece};
use kinematics::mechanism::{Fault, Kind, Mechanism};
use kinematics::solve::Solver;
use springrep::math::{Frame, Transform, Vec3};

/// A square of half side `h` whose corners are sharp.
fn square(h: f64) -> Curve {
    let at = [[-h, -h], [h, -h], [h, h], [-h, h]];
    let side = |k: usize| Piece::Line {
        a: at[k],
        b: at[(k + 1) % 4],
    };
    Curve::new((0..4).map(side).collect()).unwrap()
}

#[test]
fn a_round_cam_off_its_axis_drives_the_roller_as_the_drawing_says() {
    // Of centre `e` off the axis: the roller's centre is R + r from the cam's centre.
    let (e, big, r) = (6.0, 20.0, 5.0);
    let far = |deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        e * c + ((big + r) * (big + r) - e * e * s * s).sqrt()
    };
    let m = follower(circle(e, 0.0, big), r, 0.0, far(0.0));
    let s = Solver::new(m, -360.0, 720.0).unwrap();
    assert_eq!(s.faults(), &[]);
    assert_eq!(s.freedom().with_driver, 0);
    assert_eq!(s.freedom().redundant, 0);
    assert!(s.reach().below.is_none() && s.reach().above.is_none());
    for k in 0..=2000 {
        let deg = -360.0 + 0.54 * k as f64;
        let p = s.pose(deg).unwrap();
        let x = p.bodies[2].t;
        assert!((x.x - far(deg)).abs() < 1e-9, "{deg}: {} {}", x.x, far(deg));
        assert!(x.y == 0.0 && x.z == 0.0);
        // The joint's own value is how far the roller is from the shaft.
        assert!((p.joints[2].value - far(deg)).abs() < 1e-9);
        assert!(p.worst().mm < 1e-9 && p.worst().rad < 1e-12);
    }
    // At its ends it stands at the sum and the difference.
    let [least, most] = s.extremes(|p| p.joints[2].value).unwrap();
    assert!(
        (least.1 - 19.0).abs() < 1e-9 && (most.1 - 31.0).abs() < 1e-9,
        "{least:?} {most:?}"
    );
}

#[test]
fn a_roller_goes_round_the_sharp_corners_of_a_cam() {
    // Off a flat side of a square the centre is h + r away from it; past the corner it is r from
    // the corner itself.
    let (h, r) = (10.0, 4.0);
    let far = |deg: f64| {
        // The cam turned one way is the roller's line turned the other way.
        let t = (deg.rem_euclid(90.0) + 45.0).rem_euclid(90.0) - 45.0;
        let t = t.to_radians().abs();
        let flat = (h + r) / t.cos();
        if flat * t.sin() <= h {
            return flat;
        }
        let corner = h * 2f64.sqrt();
        let a = PI / 4.0 - t;
        corner * a.cos() + (r * r - (corner * a.sin()).powi(2)).sqrt()
    };
    let s = Solver::new(follower(square(h), r, 0.0, h + r), 0.0, 360.0).unwrap();
    for k in 0..=1440 {
        let deg = 0.25 * k as f64;
        let x = s.pose(deg).unwrap().bodies[2].t.x;
        assert!((x - far(deg)).abs() < 1e-9, "{deg}: {x} {}", far(deg));
    }
}

#[test]
fn it_goes_the_same_way_whichever_way_the_slide_lies_and_wherever_it_stands() {
    let (e, big, r) = (5.0, 18.0, 3.0);
    let far = |deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        e * c + ((big + r) * (big + r) - e * e * s * s).sqrt()
    };
    let by = Transform::rotation(v(3.0, -4.0, 5.0), v(1.0, 2.0, -0.5), 1.234)
        .then(&Transform::translation(v(211.0, -87.0, 45.0)));
    for turned in [0.0, 90.0, 217.0] {
        // Seen from the slide the cam's bulge is as far back as the slide is turned.
        let m = follower(circle(e, 0.0, big), r, turned, far(-turned));
        let there = moved(&m, &by);
        let (s, t) = (
            Solver::new(m, 0.0, 360.0).unwrap(),
            Solver::new(there, 0.0, 360.0).unwrap(),
        );
        assert!(t.faults().is_empty(), "{:?}", t.faults());
        for k in 0..72 {
            let deg = 5.0 * k as f64 + 1.3;
            let own = s.pose(deg).unwrap().bodies[2].t.norm();
            assert!((own - far(deg - turned)).abs() < 1e-9);
            let p = t.pose(deg).unwrap();
            let off = by.inverse().point(p.bodies[2].t);
            assert!((off.norm() - far(deg - turned)).abs() < 1e-8);
        }
    }
}

#[test]
fn a_roller_that_is_placed_off_its_cam_is_told_of_and_still_solved() {
    // As when somebody turns one cam on its shaft and leaves the rest as it was.
    let (e, big, r) = (6.0, 20.0, 5.0);
    let s = Solver::new(follower(circle(e, 0.0, big), r, 0.0, 28.0), 0.0, 360.0).unwrap();
    let [Fault::Placed { joint: 2, off }] = s.faults() else {
        panic!("{:?}", s.faults());
    };
    // The cam's centre is 22 away and it should be 25.
    assert!((off.mm - 3.0).abs() < 1e-12 && off.rad == 0.0, "{off:?}");
    let x = s.pose(0.0).unwrap().bodies[2].t.x;
    assert!((x - 31.0).abs() < 1e-9, "{x}");
}

#[test]
fn what_only_a_cam_or_a_plane_would_carry_is_loose() {
    let mut m = follower(circle(6.0, 0.0, 20.0), 5.0, 0.0, 31.0);
    m.joints.remove(1);
    let e = Solver::new(m, 0.0, 360.0).unwrap_err();
    assert_eq!(e, [Fault::Loose { bodies: vec![2] }]);
    let mut m = follower(circle(6.0, 0.0, 20.0), 5.0, 0.0, 31.0);
    m.joints[2].cam = None;
    let e = Solver::new(m, 0.0, 360.0).unwrap_err();
    assert_eq!(e, [Fault::NoWall { joint: 2 }]);
}

#[test]
fn a_cam_too_far_below_its_roller_has_no_pose_there() {
    // A slide that goes by beside the axis by more than the cam and the roller reach.
    let (big, r) = (10.0, 4.0);
    let mut m = follower(circle(6.0, 0.0, big), r, 0.0, 0.0);
    // The roller goes along y = 13: it is met only while the cam's centre is less than 14 below.
    let y = 13.0_f64;
    let far = |deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        let low = y - 6.0 * s;
        (low.abs() <= big + r).then(|| 6.0 * c + ((big + r).powi(2) - low * low).sqrt())
    };
    m.bodies[2].placed = put(far(90.0).unwrap(), y, 0.0);
    m.bodies[1].placed = put(0.0, 0.0, 90.0);
    m.joints[1].on_a = along(0.0, y, 0.0);
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    assert!((s.pose(45.0).unwrap().bodies[2].t.x - far(45.0).unwrap()).abs() < 1e-9);
    // 6 sin t = −1 past the half turn.
    let end = 180.0 + (1.0_f64 / 6.0).asin().to_degrees();
    let (at, _) = s.reach().above.clone().unwrap();
    assert!((at - end).abs() < 0.1, "{at} {end}");
    assert!(s.pose(200.0).is_err());
}

/// A wheel's cam lifts a plate along z by a wedge, and a tool in a carrier that goes along x rests
/// on the plate: the chain that makes one end go two ways at once, with the plane as its last link.
fn lifted(tilt: f64) -> (Mechanism, impl Fn(f64) -> Vec3) {
    let (e, big, r) = (6.0, 20.0, 5.0);
    let reach = big + r;
    let x = move |deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        e * c + (reach * reach - e * e * s * s).sqrt()
    };
    let up = |z: f64| frame(v(0.0, 0.0, z), Vec3::Z, Vec3::X);
    let mut m = follower(circle(e, 0.0, big), r, 0.0, x(0.0));
    // A second roller a quarter on pushes a blade along y; its slot leans by `tilt` and lifts.
    let y0 = x(-90.0);
    m.bodies.push(body("blade", put(0.0, y0, 0.0), false));
    m.bodies.push(body("plate", Transform::IDENTITY, false));
    m.bodies.push(body("tool", put(x(0.0), 0.0, 0.0), false));
    let lean = frame(
        Vec3::ZERO,
        Vec3::X,
        v(0.0, tilt.to_radians().cos(), -tilt.to_radians().sin()),
    );
    m.joints.extend([
        joint(
            "guide_y",
            Kind::Prismatic,
            (0, along(0.0, 0.0, 90.0)),
            (3, along(0.0, 0.0, 90.0)),
        ),
        joint(
            "roller_y",
            Kind::CamRoller,
            (1, Frame::WORLD),
            (3, Frame::WORLD),
        ),
        joint("lift", Kind::Prismatic, (0, up(0.0)), (4, up(0.0))),
        // The pin of the plate in the blade's slot.
        joint(
            "wedge",
            Kind::PinInSlot,
            (3, lean),
            (4, frame(v(0.0, y0, 0.0), Vec3::X, Vec3::Y)),
        ),
        joint("stem", Kind::Prismatic, (2, up(0.0)), (5, up(0.0))),
        joint("rests", Kind::PointOnPlane, (4, up(3.0)), (5, up(3.0))),
    ]);
    m.joints[4].cam = m.joints[2].cam.clone();
    // The blade goes out by d, and the pin that may only go up climbs its slot by d tan.
    let climb = move |deg: f64| (x(deg - 90.0) - y0) * tilt.to_radians().tan();
    (m, move |deg: f64| v(x(deg), 0.0, climb(deg)))
}

#[test]
fn a_tool_that_rests_on_a_plate_goes_up_with_it_and_along_with_its_carrier() {
    let (m, end) = lifted(45.0);
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    assert!(s.faults().is_empty(), "{:?}", s.faults());
    assert_eq!(s.freedom().with_driver, 0);
    assert_eq!(s.freedom().redundant, 0);
    for k in 0..=720 {
        let deg = 0.5 * k as f64;
        let p = s.pose(deg).unwrap();
        let off = p.bodies[5].t.dist(end(deg));
        assert!(off < 1e-9, "{deg}: {off}");
    }
    // Without the plane the tool is free to go up and down.
    let (mut m, _) = lifted(45.0);
    m.joints.pop();
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    assert_eq!(s.freedom().with_driver, 1);
    assert_eq!(s.freedom().free, [7]);
}

/// Numbers from 0 to 1 that go everywhere, the same on each run.
struct Spread(f64);

impl Spread {
    fn next(&mut self) -> f64 {
        self.0 = (self.0 + 0.618_033_988_749_894_9).fract();
        self.0
    }
}

#[test]
fn every_pose_lies_in_what_was_proved_of_its_span() {
    let (chain, _) = lifted(40.0);
    let round = follower(circle(6.0, 0.0, 20.0), 5.0, 30.0, 0.0);
    let far = 6.0 * 30f64.to_radians().cos() + (625.0 - 9.0_f64).sqrt();
    let round = {
        let mut m = round;
        let (s, c) = 30f64.to_radians().sin_cos();
        m.bodies[2].placed = put(far * c, far * s, 0.0);
        m
    };
    let edged = follower(square(10.0), 4.0, 0.0, 14.0);
    let mut r = Spread(0.2);
    for (name, m, longest) in [
        ("chain", chain, 2.0),
        ("round", round, 5.0),
        ("edged", edged, 1.0),
    ] {
        let s = Solver::new(m, 0.0, 360.0).unwrap();
        let c = s.cover(0.0, 360.0, [longest, 1e-6], |_| true).unwrap();
        // A sharp corner is a kink of the way, and yet no angle is left open for it.
        let open: f64 = c.left.iter().map(|w| w.1 - w.0).sum();
        assert!(open < 1e-9, "{name}: {:?}", c.left);
        assert!(c.proved.len() < 4000, "{name}: {}", c.proved.len());
        let mut wide = 0.0_f64;
        for span in &c.proved {
            for _ in 0..3 {
                let deg = span.from + (span.to - span.from) * r.next();
                let p = s.pose(deg).unwrap();
                for (k, held) in span.values.iter().enumerate() {
                    let v = p.joints[k].value;
                    assert!(
                        held.lo - 1e-9 <= v && v <= held.hi + 1e-9,
                        "{name} at {deg}: joint {k} at {v}, held to {held:?}"
                    );
                }
            }
            let k = span.values.len() - 1;
            let long = span.to - span.from;
            wide = wide.max((span.values[k].hi - span.values[k].lo) / long);
        }
        // What is told of a span is no wider than some times what goes on in it.
        assert!(wide < 3.0, "{name}: {wide}");
        println!("{name}: {} spans, {wide} mm a degree", c.proved.len());
    }
}
