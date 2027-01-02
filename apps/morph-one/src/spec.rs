//! The figures of one digit, and what follows from them by hand.
//!
//! The digit lies in the plane z = 0, read from +z: x runs right, y up. Seven bars a to g lie
//! along the sides of two squares one on the other, each turning about its own long axis. All of
//! it is told in millimetres, and every size is an illustration: nobody has measured a part.

use std::f64::consts::PI;

use lightdock::spec::{plain_zeros, sha256_hex};
use serde::{Deserialize, Serialize};
use springrep::math::Vec2;

pub use lightdock::spec::mm;

/// The seven bars by name, in the order of the bits of a mask.
pub const SEGMENTS: [&str; 7] = ["a", "b", "c", "d", "e", "f", "g"];

/// One bar. All seven are alike.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bar {
    /// From tip to tip.
    pub length: f64,
    pub width: f64,
    pub thickness: f64,
    /// From a tip to the corner where the axes of neighbouring bars cross.
    pub gap: f64,
}

/// The tray the bars turn in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tray {
    /// From a bar at rest to the wall beside it.
    pub side: f64,
    /// From the axes to the floor.
    pub depth: f64,
    pub wall: f64,
    pub floor: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rules {
    /// The least gap asked for between two bars, and between a bar and the tray, at any angle.
    pub min_gap: f64,
    /// Where the figure above comes from.
    pub source: String,
    /// Whether it is only an illustration.
    pub sample: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DigitSpec {
    pub bar: Bar,
    pub tray: Tray,
    pub rules: Rules,
}

/// What each figure may be, in mm.
pub mod domain {
    pub const LENGTH: (f64, f64) = (10.0, 200.0);
    pub const SECTION: (f64, f64) = (1.0, 60.0);
    pub const GAP: (f64, f64) = (0.1, 40.0);
    pub const DEPTH: (f64, f64) = (0.5, 100.0);
    pub const THIN: (f64, f64) = (0.8, 20.0);
    pub const RULE: (f64, f64) = (0.0, 10.0);
    /// The longest word on where a rule comes from, in characters.
    pub const SOURCE: usize = 200;
}

/// Every figure by its path, with its name and its range.
pub const FIGURES: [(&str, &str, (f64, f64)); 9] = [
    ("bar.length", "Thanh, dài", domain::LENGTH),
    ("bar.width", "Thanh, rộng", domain::SECTION),
    ("bar.thickness", "Thanh, dày", domain::SECTION),
    ("bar.gap", "Khe từ mũi thanh tới góc", domain::GAP),
    ("tray.side", "Khe từ thanh tới thành khung", domain::GAP),
    ("tray.depth", "Trục tới đáy khung", domain::DEPTH),
    ("tray.wall", "Thành khung", domain::THIN),
    ("tray.floor", "Đáy khung", domain::THIN),
    ("rules.minGap", "Khe tối thiểu khi lật", domain::RULE),
];

/// What the figure or word at `path` is called.
pub fn label(path: &str) -> &str {
    if let Some(f) = FIGURES.iter().find(|f| f.0 == path) {
        return f.1;
    }
    match path {
        "rules.source" => "Nguồn ngưỡng",
        "rules.sample" => "Ngưỡng minh họa",
        _ => path,
    }
}

/// A code of everything the shape and its review depend on.
pub fn content_hash(spec: &DigitSpec) -> String {
    let mut v = serde_json::to_value(spec).expect("a digit is JSON");
    plain_zeros(&mut v);
    sha256_hex(format!("morph-one/content@1\n{v}").as_bytes())
}

/// The angle of a bar at rest: its light side to the reader when on, its dark side when off.
pub fn rest(on: bool) -> f64 {
    if on { 0.0 } else { 180.0 }
}

/// The angle of every bar, in degrees, when those that differ between `before` and `mask` have
/// turned by `turn` of their half turn. A bar goes back the way it came.
pub fn pose(before: u8, mask: u8, turn: f64) -> [f64; 7] {
    let part = (turn / 180.0).clamp(0.0, 1.0);
    std::array::from_fn(|k| {
        let (was, is) = (rest(before >> k & 1 == 1), rest(mask >> k & 1 == 1));
        // Said outright, so that a bar at rest is there to the bit.
        if part == 1.0 {
            is
        } else {
            was + (is - was) * part
        }
    })
}

/// Whether bar `k` lies across, not up.
pub fn across(k: usize) -> bool {
    matches!(k, 0 | 3 | 6)
}

impl DigitSpec {
    /// A digit to start from. Every size in it, and its rule, is an illustration.
    pub fn start() -> DigitSpec {
        DigitSpec {
            bar: Bar {
                length: 40.0,
                width: 10.0,
                thickness: 6.0,
                gap: 3.6,
            },
            tray: Tray {
                side: 1.6,
                depth: 7.0,
                wall: 2.4,
                floor: 2.4,
            },
            rules: Rules {
                min_gap: 0.5,
                source: "Ngưỡng minh họa, chưa đo cơ cấu thật nào".into(),
                sample: true,
            },
        }
    }

    /// The side of the two squares, along the axes.
    pub fn pitch(&self) -> f64 {
        self.bar.length + 2.0 * self.bar.gap
    }

    /// The middle of bar `k`.
    pub fn middle(&self, k: usize) -> Vec2 {
        let p = self.pitch();
        let (x, y) = [
            (0.0, 1.0),
            (0.5, 0.5),
            (0.5, -0.5),
            (0.0, -1.0),
            (-0.5, -0.5),
            (-0.5, 0.5),
            (0.0, 0.0),
        ][k];
        Vec2::new(x * p, y * p)
    }

    /// The outline of a bar seen on its light side, its long axis along x: pointed at 45° at both
    /// ends, so that neighbours come to a corner side by side.
    pub fn outline(&self) -> [Vec2; 6] {
        let (l, w) = (self.bar.length / 2.0, self.bar.width / 2.0);
        let p = Vec2::new;
        [
            p(-l, 0.0),
            p(w - l, -w),
            p(l - w, -w),
            p(l, 0.0),
            p(l - w, w),
            p(w - l, w),
        ]
    }

    /// The farthest any point of a bar lies from its axis.
    pub fn reach(&self) -> f64 {
        (self.bar.width / 2.0).hypot(self.bar.thickness / 2.0)
    }

    pub fn bar_volume(&self) -> f64 {
        let b = &self.bar;
        b.width * b.thickness * (b.length - b.width / 2.0)
    }

    /// The room the walls of the tray leave, across and up.
    pub fn inside(&self) -> [f64; 2] {
        let round = self.bar.width + 2.0 * self.tray.side;
        [self.pitch() + round, 2.0 * self.pitch() + round]
    }

    pub fn outside(&self) -> [f64; 2] {
        self.inside().map(|s| s + 2.0 * self.tray.wall)
    }

    /// The bottom of the tray. Its rim is level with the light side of a bar at rest.
    pub fn bottom(&self) -> f64 {
        -self.tray.depth - self.tray.floor
    }

    pub fn rim(&self) -> f64 {
        self.bar.thickness / 2.0
    }

    pub fn tray_volume(&self) -> f64 {
        let ([w, h], [iw, ih]) = (self.outside(), self.inside());
        w * h * (self.rim() - self.bottom()) - iw * ih * (self.rim() + self.tray.depth)
    }

    /// Half of what a plane through the axis of the room of a whole turn cuts it in, from the axis
    /// out, one end on the axis first.
    pub fn half_section(&self) -> [Vec2; 6] {
        let (l, w) = (self.bar.length / 2.0, self.bar.width / 2.0);
        let (r, s) = (self.reach(), self.bar.thickness / 2.0);
        let p = Vec2::new;
        [
            p(-l, 0.0),
            p(l, 0.0),
            p(l, s),
            p(l - w, r),
            p(w - l, r),
            p(-l, s),
        ]
    }

    /// The area of the whole of that cut, both sides of the axis.
    pub fn section_area(&self) -> f64 {
        let (r, s) = (self.reach(), self.bar.thickness / 2.0);
        let w = self.bar.width / 2.0;
        2.0 * r * (self.bar.length - 2.0 * w) + 2.0 * w * (r + s)
    }

    /// The volume of the room a whole turn of one bar is held in: a rod as thick as the bar is
    /// from corner to corner, drawn in at both ends to the thickness of the bar.
    pub fn swept_volume(&self) -> f64 {
        let (r, s) = (self.reach(), self.bar.thickness / 2.0);
        let cone = self.bar.width / 2.0;
        PI * r * r * (self.bar.length - 2.0 * cone)
            + 2.0 * PI * cone / 3.0 * (r * r + r * s + s * s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn every_figure_is_listed_once_and_starts_in_its_range() {
        let spec = serde_json::to_value(DigitSpec::start()).expect("JSON");
        for (path, name, (lo, hi)) in &FIGURES {
            let at = spec.pointer(&format!("/{}", path.replace('.', "/")));
            let v = at.and_then(Value::as_f64).expect(path);
            assert!((*lo..=*hi).contains(&v), "{path} is {v}");
            assert_eq!(label(path), *name);
        }
        let groups = spec.as_object().expect("an object").values();
        let numbers = groups
            .flat_map(|g| g.as_object().expect("a group").values())
            .filter(|v| v.is_number())
            .count();
        assert_eq!(FIGURES.len(), numbers);
    }

    #[test]
    fn only_what_the_shape_depends_on_changes_its_code() {
        let d = DigitSpec::start();
        let code = content_hash(&d);
        assert_eq!(code.len(), 64);
        let mut other = d.clone();
        other.bar.gap = 1.5;
        assert_ne!(content_hash(&other), code);
        other.bar.gap = 3.6;
        assert_eq!(content_hash(&other), code);
        (other.rules.min_gap, other.rules.sample) = (0.0, false);
        let plain = content_hash(&other);
        other.rules.min_gap = -0.0;
        assert_eq!(content_hash(&other), plain);
    }

    #[test]
    fn bars_stand_where_a_seven_segment_digit_has_them() {
        let d = DigitSpec::start();
        let at = |k: usize| (d.middle(k).x, d.middle(k).y);
        let p = 47.2;
        assert_eq!(d.pitch(), p);
        assert_eq!(at(0), (0.0, p));
        assert_eq!(at(1), (p / 2.0, p / 2.0));
        assert_eq!(at(2), (p / 2.0, -p / 2.0));
        assert_eq!(at(3), (0.0, -p));
        assert_eq!(at(4), (-p / 2.0, -p / 2.0));
        assert_eq!(at(5), (-p / 2.0, p / 2.0));
        assert_eq!(at(6), (0.0, 0.0));
        assert_eq!(
            [0, 1, 2, 3, 4, 5, 6].map(across),
            [true, false, false, true, false, false, true]
        );
    }

    #[test]
    fn a_bar_that_does_not_change_does_not_move() {
        // From 0 to 1: a, d, e and f go off, b and c stay on, g stays off.
        assert_eq!(pose(63, 6, 0.0), [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 180.0]);
        assert_eq!(pose(63, 6, 45.0), [45.0, 0.0, 0.0, 45.0, 45.0, 45.0, 180.0]);
        assert_eq!(
            pose(63, 6, 180.0),
            [180.0, 0.0, 0.0, 180.0, 180.0, 180.0, 180.0]
        );
        // And back the same way.
        assert_eq!(pose(6, 63, 135.0), pose(63, 6, 45.0));
        assert_eq!(pose(127, 127, 90.0), [0.0; 7]);
    }
}
