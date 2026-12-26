//! What is said of a whole piece of the way, tried at angles inside it.

mod common;

use common::*;
use kinematics::mechanism::Mechanism;
use kinematics::solve::Solver;
use springrep::math::{Transform, Vec3};

const LEAST: f64 = 1e-6;

fn all() -> Vec<(&'static str, Mechanism)> {
    let by = Transform::rotation(v(3.0, -4.0, 5.0), v(1.0, 2.0, -0.5), 1.234)
        .then(&Transform::translation(v(211.0, -87.0, 45.0)));
    vec![
        ("slides", two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0)),
        ("crank", slider_crank(20.0, 55.0, 6.0, 30.0)),
        ("bars", four_bar(20.0, 60.0, 45.0, 70.0, 40.0)),
        (
            "bars elsewhere",
            moved(&four_bar(20.0, 60.0, 45.0, 70.0, 40.0), &by),
        ),
    ]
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
fn every_pose_lies_in_what_was_proved_and_no_point_goes_farther() {
    let mut r = Spread(0.1);
    for (name, m) in all() {
        let s = Solver::new(m, 0.0, 360.0).unwrap();
        for longest in [5.0, 0.5] {
            let c = s.cover(0.0, 360.0, [longest, LEAST], |_| true).unwrap();
            let (good, bad) = (c.proved, c.left);
            assert!(bad.is_empty(), "{name}: {bad:?}");
            assert_eq!((good[0].from, good[good.len() - 1].to), (0.0, 360.0));
            assert!(good.windows(2).all(|w| w[0].to == w[1].from));
            let mut n = 0;
            for span in &good {
                for _ in 0..4 {
                    let deg = span.from + (span.to - span.from) * r.next();
                    let p = s.pose(deg).unwrap();
                    for (k, held) in span.values.iter().enumerate() {
                        let v = p.joints[k].value;
                        assert!(
                            held.lo - 1e-9 <= v && v <= held.hi + 1e-9,
                            "{name} at {deg}: joint {k} at {v}, held to {held:?}"
                        );
                    }
                    for a in 0..p.bodies.len() {
                        for b in 0..p.bodies.len() {
                            if a == b {
                                continue;
                            }
                            // A point of `b` within 7 mm of a place in it, seen from `a`.
                            let own = v(r.next() * 40.0, r.next() * 40.0 - 20.0, 0.0);
                            let way = v(r.next() - 0.5, r.next() - 0.5, r.next() - 0.5);
                            let point = own + way.unit().unwrap() * 7.0;
                            let seen = |q: &[Transform]| q[a].inverse().point(q[b].point(point));
                            let far = seen(&p.bodies).dist(seen(&span.mid.bodies));
                            let path = span.path(&s, a, b);
                            let most = path.farthest(span.place(b).point(own), 7.0);
                            assert!(far <= most + 1e-9, "{name} at {deg}: {far} > {most}");
                            n += 1;
                        }
                    }
                }
            }
            println!("{name}, {longest} deg: {} pieces, {n} points", good.len());
        }
    }
}

/// The piece is as long as it was asked for where nothing is near singular, and what it says is not
/// much more than what happens.
#[test]
fn what_is_proved_is_close_to_what_happens() {
    for (name, m) in all() {
        let s = Solver::new(m, 0.0, 360.0).unwrap();
        let w = 0.1;
        for k in 0..36 {
            let from = 10.0 * f64::from(k) + 3.0;
            let span = s.span(from, from + w).unwrap().expect(name);
            let (a, b) = (s.pose(from).unwrap(), s.pose(from + w).unwrap());
            for (j, held) in span.values.iter().enumerate() {
                let went = (a.joints[j].value - b.joints[j].value).abs();
                // Twice what it goes, and what a bend adds.
                assert!(
                    held.hi - held.lo <= 2.0 * went + 1e-3,
                    "{name} {k} {j}: {held:?}"
                );
            }
        }
    }
}

#[test]
fn nothing_is_proved_past_where_the_bars_reach() {
    let (a, b, c, d) = (50.0, 30.0, 45.0, 60.0);
    let s = Solver::new(four_bar(a, b, c, d, 40.0), 0.0, 180.0).unwrap();
    let last = ((a * a + d * d - (b + c) * (b + c)) / (2.0 * a * d))
        .acos()
        .to_degrees();
    let c = s.cover(30.0, 180.0, [5.0, 0.01], |_| true).unwrap();
    let (good, bad) = (c.proved, c.left);
    let top = good.iter().map(|g| g.to).fold(0.0, f64::max);
    println!("proved to {top}, by the drawing it ends at {last}");
    assert!(top <= last && last - top < 0.5);
    assert_eq!(bad[bad.len() - 1].1, 180.0);
}

#[test]
fn a_wheel_against_the_base_goes_as_far_as_its_rim() {
    let s = Solver::new(two_slides([(12.0, 0.0), (8.0, 30.0)], 0.0), 0.0, 360.0).unwrap();
    let span = s.span(20.0, 22.0).unwrap().unwrap();
    let path = span.path(&s, BASE, WHEEL);
    let far = path.farthest(v(0.0, 100.0, 3.0), 0.5);
    // One degree either way at 100.5 mm from the axis.
    let due = 100.5 * 1f64.to_radians();
    assert!((far - due).abs() < 1e-9, "{far} {due}");
    assert_eq!(path.straight(), None);
    let slide = span.path(&s, BASE, ACROSS);
    assert_eq!(slide.straight().unwrap().cross(Vec3::X), Vec3::ZERO);
}
