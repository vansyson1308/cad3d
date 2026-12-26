//! Mechanisms for the tests, given as bodies and joints. What they should come to is worked out in
//! the tests, from drawing-board geometry, and never read from the solver.
#![allow(dead_code)]

use std::f64::consts::TAU;
use std::sync::Arc;

use kinematics::cam::{Cam, Curve, Piece};
use kinematics::mechanism::{Body, Joint, Kind, Mechanism};
use springrep::math::{Frame, Transform, Vec3};

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn frame(origin: Vec3, z: Vec3, x: Vec3) -> Frame {
    Frame::new(origin, z, x).unwrap()
}

/// A frame at `(x, y)` whose x points at `deg` in the plane of the drawing.
pub fn flat(x: f64, y: f64, deg: f64) -> Frame {
    let (s, c) = deg.to_radians().sin_cos();
    frame(v(x, y, 0.0), Vec3::Z, v(c, s, 0.0))
}

/// Turned by `deg` about the world's z and then moved.
pub fn put(x: f64, y: f64, deg: f64) -> Transform {
    flat(x, y, deg).to_transform()
}

pub fn body(id: &str, placed: Transform, ground: bool) -> Body {
    Body {
        id: id.into(),
        placed,
        ground,
    }
}

pub fn joint(id: &str, kind: Kind, a: (usize, Frame), b: (usize, Frame)) -> Joint {
    Joint {
        id: id.into(),
        kind,
        a: a.0,
        b: b.0,
        on_a: a.1,
        on_b: b.1,
        min: None,
        max: None,
        cam: None,
    }
}

/// A frame that lies along the way `deg` with its z along it, as a slide has.
pub fn along(x: f64, y: f64, deg: f64) -> Frame {
    let (s, c) = deg.to_radians().sin_cos();
    frame(v(x, y, 0.0), v(c, s, 0.0), Vec3::Z)
}

pub const BASE: usize = 0;
pub const WHEEL: usize = 1;
pub const ACROSS: usize = 2;
pub const UPWARD: usize = 3;

/// Two pins on one wheel, each in a slot of a slide of its own: one slides along x with its slot
/// along y, the other the other way round. `pins` are the radius and the angle of each on the wheel.
/// The slides are placed where the drawing puts them for the wheel at `at` degrees.
pub fn two_slides(pins: [(f64, f64); 2], at: f64) -> Mechanism {
    let on_wheel = |(r, deg): (f64, f64)| {
        let (s, c) = f64::to_radians(deg).sin_cos();
        frame(v(r * c, r * s, 0.0), Vec3::Z, Vec3::X)
    };
    let [a, b] = pins.map(|(r, deg)| (r, (deg + at).to_radians()));
    let (x, y) = (a.0 * a.1.cos(), b.0 * b.1.sin());
    Mechanism {
        bodies: vec![
            body("base", Transform::IDENTITY, true),
            body("wheel", put(0.0, 0.0, at), false),
            body("across", put(x, 0.0, 0.0), false),
            body("upward", put(0.0, y, 0.0), false),
        ],
        joints: vec![
            joint(
                "shaft",
                Kind::Revolute,
                (BASE, Frame::WORLD),
                (WHEEL, Frame::WORLD),
            ),
            joint(
                "guide_x",
                Kind::Prismatic,
                (BASE, along(0.0, 0.0, 0.0)),
                (ACROSS, along(0.0, 0.0, 0.0)),
            ),
            joint(
                "guide_y",
                Kind::Prismatic,
                (BASE, along(0.0, 0.0, 90.0)),
                (UPWARD, along(0.0, 0.0, 90.0)),
            ),
            joint(
                "pin_a",
                Kind::PinInSlot,
                (ACROSS, flat(0.0, 0.0, 90.0)),
                (WHEEL, on_wheel(pins[0])),
            ),
            joint(
                "pin_b",
                Kind::PinInSlot,
                (UPWARD, flat(0.0, 0.0, 0.0)),
                (WHEEL, on_wheel(pins[1])),
            ),
        ],
        driver: 0,
    }
}

/// A crank of `r`, a rod of `l` and a slide along x, `e` above the crank's axis, placed for the
/// crank at `at` degrees.
pub fn slider_crank(r: f64, l: f64, e: f64, at: f64) -> Mechanism {
    let (s, c) = at.to_radians().sin_cos();
    let rise = (e - r * s) / l;
    let x = r * c + (l * l - (e - r * s).powi(2)).sqrt();
    let lean = rise.asin().to_degrees();
    Mechanism {
        bodies: vec![
            body("base", Transform::IDENTITY, true),
            body("crank", put(0.0, 0.0, at), false),
            body("rod", put(r * c, r * s, lean), false),
            body("slide", put(x, e, 0.0), false),
        ],
        joints: vec![
            joint(
                "shaft",
                Kind::Revolute,
                (0, Frame::WORLD),
                (1, Frame::WORLD),
            ),
            joint(
                "crank_pin",
                Kind::Revolute,
                (1, flat(r, 0.0, 0.0)),
                (2, flat(0.0, 0.0, 0.0)),
            ),
            joint(
                "wrist_pin",
                Kind::Revolute,
                (2, flat(l, 0.0, 0.0)),
                (3, flat(0.0, 0.0, 0.0)),
            ),
            joint(
                "guide",
                Kind::Prismatic,
                (0, along(0.0, e, 0.0)),
                (3, along(0.0, 0.0, 0.0)),
            ),
        ],
        driver: 0,
    }
}

/// Where two circles meet, the point on the left of the way from the first middle to the second.
pub fn circles_meet(p: (f64, f64), r: f64, q: (f64, f64), s: f64) -> (f64, f64) {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let d = dx.hypot(dy);
    let a = (r * r - s * s + d * d) / (2.0 * d);
    let h = (r * r - a * a).sqrt();
    (p.0 + (a * dx - h * dy) / d, p.1 + (a * dy + h * dx) / d)
}

/// Four bars: a crank of `a` about the origin, a rod of `b`, a rocker of `c` about `(d, 0)`.
pub fn four_bar(a: f64, b: f64, c: f64, d: f64, at: f64) -> Mechanism {
    let (s, k) = at.to_radians().sin_cos();
    let p = (a * k, a * s);
    let q = circles_meet(p, b, (d, 0.0), c);
    let toward = |u: (f64, f64), w: (f64, f64)| (w.1 - u.1).atan2(w.0 - u.0).to_degrees();
    Mechanism {
        bodies: vec![
            body("base", Transform::IDENTITY, true),
            body("crank", put(0.0, 0.0, at), false),
            body("rod", put(p.0, p.1, toward(p, q)), false),
            body("rocker", put(d, 0.0, toward((d, 0.0), q)), false),
        ],
        joints: vec![
            joint(
                "shaft",
                Kind::Revolute,
                (0, Frame::WORLD),
                (1, Frame::WORLD),
            ),
            joint(
                "b",
                Kind::Revolute,
                (1, flat(a, 0.0, 0.0)),
                (2, flat(0.0, 0.0, 0.0)),
            ),
            joint(
                "c",
                Kind::Revolute,
                (2, flat(b, 0.0, 0.0)),
                (3, flat(c, 0.0, 0.0)),
            ),
            joint(
                "d",
                Kind::Revolute,
                (0, flat(d, 0.0, 0.0)),
                (3, flat(0.0, 0.0, 0.0)),
            ),
        ],
        driver: 0,
    }
}

/// The same mechanism set down elsewhere as a whole.
pub fn moved(m: &Mechanism, by: &Transform) -> Mechanism {
    let mut m = m.clone();
    for b in &mut m.bodies {
        b.placed = b.placed.then(by);
    }
    m
}

pub fn circle(x: f64, y: f64, radius: f64) -> Curve {
    Curve::new(vec![Piece::Arc {
        center: [x, y],
        radius,
        start: 0.4,
        sweep: TAU,
    }])
    .unwrap()
}

/// A cam on a shaft at the origin and a slide along the way `deg`, with a roller of `radius` in its
/// own origin, placed `far` out.
pub fn follower(wall: Curve, radius: f64, deg: f64, far: f64) -> Mechanism {
    let (s, c) = deg.to_radians().sin_cos();
    let mut m = Mechanism {
        bodies: vec![
            body("base", Transform::IDENTITY, true),
            body("cam", Transform::IDENTITY, false),
            body("slide", put(far * c, far * s, 0.0), false),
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
                (0, along(0.0, 0.0, deg)),
                (2, along(0.0, 0.0, deg)),
            ),
            joint(
                "roller",
                Kind::CamRoller,
                (1, Frame::WORLD),
                (2, Frame::WORLD),
            ),
        ],
        driver: 0,
    };
    m.joints[2].cam = Some(Arc::new(Cam { wall, radius }));
    m
}
