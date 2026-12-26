//! Solids and mechanisms for the tests of the scan.
#![allow(dead_code)]

use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use kinematics::mechanism::{Kind, Mechanism};
use kinematics::scan::{Contact, Region};
use springrep::boolean::{difference, union};
use springrep::math::{Frame, Transform, Vec2, Vec3};
use springrep::primitive;
use springrep::profile::{NamedSegment, Profile};
use springrep::sweep::extrude;
use springrep::topo::Brep;

use super::{BASE, body, joint, v};

pub type Solid = Option<Arc<Brep>>;

/// Axes along the world's, `z` up.
pub fn up(x: f64, y: f64, z: f64) -> Frame {
    Frame::new(v(x, y, z), Vec3::Z, Vec3::X).unwrap()
}

/// A round bar along z about `(x, y)`, from `z[0]` to `z[1]`.
pub fn bar(x: f64, y: f64, radius: f64, z: [f64; 2]) -> Brep {
    primitive::cylinder(&up(x, y, z[0]), radius, z[1] - z[0], "bar").unwrap()
}

/// A block between two corners.
pub fn block(from: [f64; 3], to: [f64; 3]) -> Brep {
    let size = Vec3::from_array(to) - Vec3::from_array(from);
    primitive::block(&up(from[0], from[1], from[2]), size, "block").unwrap()
}

/// What a slot along x takes away: as long as `length` between the middles of its two round ends.
pub fn slot(length: f64, width: f64, z: [f64; 2]) -> Brep {
    let (h, r) = (length / 2.0, width / 2.0);
    let p = Profile::outline(vec![
        NamedSegment::line(Vec2::new(-h, -r), Vec2::new(h, -r), "low"),
        NamedSegment::arc(Vec2::new(h, 0.0), r, -FRAC_PI_2, PI, "end"),
        NamedSegment::line(Vec2::new(h, r), Vec2::new(-h, r), "high"),
        NamedSegment::arc(Vec2::new(-h, 0.0), r, FRAC_PI_2, PI, "start"),
    ]);
    extrude(&p, &up(0.0, 0.0, z[0]), z[1] - z[0], "slot").unwrap()
}

/// The same, along y.
pub fn slot_y(length: f64, width: f64, z: [f64; 2]) -> Brep {
    let mut s = slot(length, width, z);
    s.transform(&Transform::rotation(Vec3::ZERO, Vec3::Z, FRAC_PI_2));
    s
}

pub fn some(b: Brep) -> Solid {
    Some(Arc::new(b))
}

/// One body that turns about z over the ground, driven, from `at` degrees.
pub fn turning(at: f64) -> Mechanism {
    Mechanism {
        bodies: vec![
            body("base", Transform::IDENTITY, true),
            body("arm", super::put(0.0, 0.0, at), false),
        ],
        joints: vec![joint(
            "shaft",
            Kind::Revolute,
            (BASE, Frame::WORLD),
            (1, Frame::WORLD),
        )],
        driver: 0,
    }
}

/// The disc of a wheel, from z = -6 to -1, with a pin of `radius` up to 5 at `(x, 0)`.
pub fn wheel(x: f64, radius: f64) -> Brep {
    let pin = bar(x, 0.0, radius, [-2.0, 5.0]);
    union(&bar(0.0, 0.0, 20.0, [-6.0, -1.0]), &pin).unwrap()
}

/// A plate from z = 0 to 5 with a slot along y, as long as `length` between the middles of its ends.
pub fn plate_across(length: f64, width: f64) -> Brep {
    let plate = block([-10.0, -30.0, 0.0], [10.0, 30.0, 5.0]);
    difference(&plate, &slot_y(length, width, [-1.0, 6.0])).unwrap()
}

/// The room round a pin at `(x, 0)` on a wheel.
pub fn round_pin(a: usize, b: usize, on: usize, x: f64, radius: f64, depth: f64) -> Contact {
    Contact {
        a,
        b,
        on,
        region: Region {
            origin: v(x, 0.0, 0.0),
            axis: Vec3::Z,
            radius,
            from: -0.5,
            to: 5.5,
        },
        depth,
    }
}

/// Two pins on one wheel, one up into the slot of a slide that goes along x, one down into that of
/// a slide that goes along y. The wheel turns in a hole of the ground, and both slides go between
/// rails of it. The upper pin has a play of `upper` in its slot, the lower one of `lower`; the upper
/// slide has one of `rails` between its rails, and the lower one none.
pub fn two_slides_solids(upper: f64, lower: f64, rails: f64) -> [Solid; 4] {
    let whole = block([-45.0, -45.0, -6.0], [45.0, 45.0, -1.0]);
    let mut base = difference(&whole, &bar(0.0, 0.0, 20.05, [-7.0, 0.0])).unwrap();
    let (near, far) = (30.0 + rails, 36.0);
    for r in [
        block([-40.0, near, -2.0], [40.0, far, 5.0]),
        block([-40.0, -far, -2.0], [40.0, -near, 5.0]),
        block([30.0, -40.0, -12.0], [far, 40.0, -5.0]),
        block([-far, -40.0, -12.0], [-30.0, 40.0, -5.0]),
    ] {
        base = union(&base, &r).unwrap();
    }
    let (y, x) = PINS[1].1.to_radians().sin_cos();
    let down = bar(8.0 * x, 8.0 * y, 2.5, [-12.0, -5.0]);
    let wheel = union(&wheel(PINS[0].0, 3.0), &down).unwrap();
    let plate = block([-30.0, -10.0, -12.0], [30.0, 10.0, -7.0]);
    let along = slot(20.0, 5.0 + 2.0 * lower, [-13.0, -6.0]);
    [
        some(base),
        some(wheel),
        some(plate_across(30.0, 6.0 + 2.0 * upper)),
        some(difference(&plate, &along).unwrap()),
    ]
}

/// Where the two pins of [`two_slides_solids`] are on the wheel.
pub const PINS: [(f64, f64); 2] = [(12.0, 0.0), (8.0, 30.0)];
