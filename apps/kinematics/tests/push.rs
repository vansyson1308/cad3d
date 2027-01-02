//! How a cam pushes its roller and how fast that makes it go, against closed forms.

mod common;

use std::f64::consts::PI;

use common::*;
use kinematics::cam::{Curve, Piece};
use kinematics::solve::Solver;
use springrep::math::Vec3;

const E: f64 = 6.0;
const BIG: f64 = 20.0;
const R: f64 = 5.0;

/// How far out the roller's axis is on a round cam of radius `BIG` whose centre is `E` off the
/// shaft, and how that grows with the angle, for each radian.
fn far(deg: f64) -> (f64, f64) {
    let (s, c) = deg.to_radians().sin_cos();
    let root = ((BIG + R) * (BIG + R) - E * E * s * s).sqrt();
    (E * c + root, -E * s - E * E * s * c / root)
}

/// Between the slide and the line through the centres of cam and roller: by the law of sines.
fn slant(deg: f64) -> f64 {
    let s = deg.to_radians().sin();
    (E * s.abs() / (BIG + R)).asin().to_degrees()
}

#[test]
fn the_pressure_angle_of_a_round_cam_is_that_of_the_triangle() {
    let m = follower(circle(E, 0.0, BIG), R, 0.0, far(0.0).0);
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    for k in 0..360 {
        let deg = f64::from(k) + 0.37;
        let p = s.pose(deg).unwrap();
        let push = s.push(&p, 2).unwrap();
        assert!((push.angle - slant(deg)).abs() < 1e-7, "{deg}: {push:?}");
        // The foot is on the wall, a radius from the axis, on the way out.
        let off = [0, 1].map(|i| push.center[i] - push.foot[i] - R * push.out[i]);
        assert!(off[0].hypot(off[1]) < 1e-9);
        assert!((push.center[0].hypot(push.center[1]) - far(deg).0).abs() < 1e-9);
        assert!(push.way[0] * push.out[0] + push.way[1] * push.out[1] > 0.9);
    }
    // No joint but the cam's has one.
    let p = s.pose(1.0).unwrap();
    assert!(s.push(&p, 0).is_none() && s.push(&p, 1).is_none());
}

#[test]
fn what_is_told_of_a_span_holds_at_every_angle_of_it_and_is_near() {
    let m = follower(circle(E, 0.0, BIG), R, 0.0, far(0.0).0);
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    let (mut loose, mut wide) = (0.0_f64, 0.0_f64);
    for k in 0..360 {
        let from = f64::from(k);
        let span = s.span(from, from + 1.0).unwrap().expect("it is proved");
        let steepest = s.steepest(&span, 2).unwrap();
        let [x, y, z] = s.speeds(&span, 2, Vec3::new(1.0, 2.0, 3.0)).unwrap();
        assert!(y.holds(0.0) && z.holds(0.0) && y.most() + z.most() < 1e-9);
        let mut most = 0.0_f64;
        for i in 0..=50 {
            let deg = from + f64::from(i) / 50.0;
            most = most.max(slant(deg));
            assert!(x.holds(far(deg).1), "{deg}: {x:?}");
        }
        assert!(steepest >= most, "{from}: {steepest} < {most}");
        loose = loose.max(steepest - most);
        wide = wide.max(x.hi - x.lo);
        assert_eq!(s.comes_first(&span, 2), Some(true));
    }
    assert!(loose < 3.0, "{loose}");
    // It is a bound for a whole degree, some tenths of the largest speed there is, 7.8.
    assert!(wide < 2.0, "{wide}");
}

/// The bound comes as near as the span is short: that is what lets it be held to a limit.
#[test]
fn a_shorter_span_tells_it_closer() {
    let m = follower(circle(E, 0.0, BIG), R, 0.0, far(0.0).0);
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    let loose = |long: f64| {
        let span = s.span(90.0 - long / 2.0, 90.0 + long / 2.0).unwrap();
        s.steepest(&span.unwrap(), 2).unwrap() - slant(90.0)
    };
    let (long, short) = (loose(1.0), loose(1.0 / 32.0));
    assert!(
        short > 0.0 && short < long / 16.0 && short < 0.1,
        "{long} {short}"
    );
}

/// A cam with a pocket whose mouth is narrower than the roller: a roller drawn in the pocket rests
/// on the wall there, but nothing brings it in.
#[test]
fn a_roller_in_a_pocket_never_came_there_from_outside() {
    // A block 40 wide and 20 high, with a round pocket of radius 6 whose centre is 3 under its top.
    let (r, deep) = (6.0_f64, 3.0_f64);
    let half = (r * r - deep * deep).sqrt();
    let (top, low) = (20.0, 0.0);
    let line = |a, b| Piece::Line { a, b };
    let from = (deep / r).asin();
    let wall = |pocket: bool| {
        let mut all = vec![
            line([-20.0, low], [20.0, low]),
            line([20.0, low], [20.0, top]),
        ];
        if pocket {
            all.push(line([20.0, top], [half, top]));
            // From the right end of the mouth down and round to the left end of it.
            all.push(Piece::Arc {
                center: [0.0, top - deep],
                radius: r,
                start: from,
                sweep: -(PI + 2.0 * from),
            });
            all.push(line([-half, top], [-20.0, top]));
        } else {
            all.push(line([20.0, top], [-20.0, top]));
        }
        all.push(line([-20.0, top], [-20.0, low]));
        Curve::new(all).unwrap()
    };
    // Of radius 5.5, resting on the bottom of the pocket; the mouth is 10.4 wide.
    let roller = 5.5;
    let at = top - deep - r + roller;
    let m = follower(wall(true), roller, 90.0, at);
    let s = Solver::new(m, -0.05, 0.05).unwrap();
    assert!(s.faults().is_empty(), "{:?}", s.faults());
    let span = s.span(-0.01, 0.01).unwrap().unwrap();
    assert_eq!(s.comes_first(&span, 2), Some(false));
    // On the plain top it does come there.
    let m = follower(wall(false), roller, 90.0, top + roller);
    let s = Solver::new(m, -0.05, 0.05).unwrap();
    let span = s.span(-0.01, 0.01).unwrap().unwrap();
    assert_eq!(s.comes_first(&span, 2), Some(true));
}

/// Two joints more than it takes, or a follower that swings: what cannot be told is not told.
#[test]
fn a_mechanism_without_a_cam_has_no_push() {
    let m = slider_crank(10.0, 30.0, 0.0, 0.0);
    let s = Solver::new(m, 0.0, 360.0).unwrap();
    let p = s.pose(40.0).unwrap();
    let span = s.span(40.0, 40.5).unwrap().unwrap();
    for k in 0..s.mechanism().joints.len() {
        assert!(s.push(&p, k).is_none() && s.steepest(&span, k).is_none());
        assert!(s.comes_first(&span, k).is_none());
    }
    // The slide of a crank goes by the closed form of its own.
    let x = |deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        10.0 * c + (900.0 - 100.0 * s * s).sqrt()
    };
    let slide = s.mechanism().bodies.len() - 1;
    let told = s.speeds(&span, slide, Vec3::new(0.0, 0.0, 0.0)).unwrap();
    let slope = (x(40.2501) - x(40.2499)) / (0.0002_f64).to_radians();
    assert!(
        told[0].holds(slope) || told[1].holds(slope),
        "{told:?} {slope}"
    );
}
