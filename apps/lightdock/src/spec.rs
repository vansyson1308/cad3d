//! The figures of a LightDock and what they are figures of. Millimetres throughout. The origin is
//! the middle of the base's underside; x runs to the right, y to the back and z up. The front is
//! the side of −y, and the plug goes in from the right.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use springrep::math::Vec3;

/// The base without its lid, as measured from outside.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Shell {
    /// Along x.
    pub width: f64,
    /// Along y.
    pub depth: f64,
    /// Along z, up to the rim the lid lies on.
    pub height: f64,
    /// The radius of the four upright edges.
    pub corner: f64,
    pub wall: f64,
    pub floor: f64,
}

/// The lid: a plate on the rim, with a lip that reaches down inside the walls, a window over the
/// LED and a hole over the sensor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Lid {
    pub thickness: f64,
    pub lip_depth: f64,
    pub lip_width: f64,
    /// Between the lip and the walls, on each side.
    pub gap: f64,
    /// The diameter of the window over the LED.
    pub led_window: f64,
    /// The diameter of the hole over the sensor.
    pub sensor_hole: f64,
}

/// Where the board lies in the base, on four round posts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mount {
    /// The middle of the board.
    pub x: f64,
    pub y: f64,
    /// From the floor to the board's underside.
    pub standoff: f64,
    /// The diameter of a post.
    pub post: f64,
}

/// The way into the base for the plug, through the right wall.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Opening {
    /// Its middle.
    pub y: f64,
    pub z: f64,
    pub width: f64,
    pub height: f64,
}

/// The room the board and all on it takes, the LED and the sensor aside: a block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Board {
    /// Along x.
    pub length: f64,
    /// Along y.
    pub width: f64,
    pub height: f64,
}

/// The room the plug takes once it is in: a block from the board's right end outwards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plug {
    /// Along y.
    pub width: f64,
    pub height: f64,
    /// How far it stands out from the board's end.
    pub reach: f64,
    /// Its middle, from the board's middle.
    pub y: f64,
    /// Its middle, from the board's underside.
    pub z: f64,
}

/// A round part standing on the board: a cylinder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Round {
    pub diameter: f64,
    pub height: f64,
    /// Its middle, from the board's middle.
    pub x: f64,
    pub y: f64,
}

/// Which parts someone has measured on the real thing. The rest are illustrations.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Measured {
    pub board: bool,
    pub plug: bool,
    pub led: bool,
    pub sensor: bool,
}

/// The distances asked for, and who asks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rules {
    /// Between a part and what it must not touch.
    pub min_clearance: f64,
    /// Between the lid's lip and the walls.
    pub min_lid_gap: f64,
    /// The thinnest any wall may be.
    pub min_wall: f64,
    pub source: String,
    /// Whether these are only an illustration.
    pub sample: bool,
}

/// Everything a LightDock is made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockSpec {
    pub shell: Shell,
    pub lid: Lid,
    pub mount: Mount,
    pub opening: Opening,
    pub board: Board,
    pub plug: Plug,
    pub led: Round,
    pub sensor: Round,
    pub measured: Measured,
    pub rules: Rules,
}

/// What a program may not change unless the user has allowed it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockLocks {
    /// The sizes and places of the board, the plug, the LED and the sensor.
    pub components: bool,
    /// The base's width and depth.
    pub footprint: bool,
}

impl Default for DockLocks {
    /// The parts are held: a clash is not solved by drawing them smaller.
    fn default() -> DockLocks {
        DockLocks {
            components: true,
            footprint: false,
        }
    }
}

/// The ranges figures are taken in, mm.
pub mod domain {
    pub const SIDE: (f64, f64) = (20.0, 400.0);
    pub const HEIGHT: (f64, f64) = (6.0, 200.0);
    pub const CORNER: (f64, f64) = (0.0, 60.0);
    pub const THIN: (f64, f64) = (0.4, 20.0);
    pub const PART: (f64, f64) = (0.5, 200.0);
    pub const PLACE: (f64, f64) = (-200.0, 200.0);
    pub const GAP: (f64, f64) = (0.0, 20.0);
    pub const NAME: usize = 80;
    pub const SOURCE: usize = 160;
    pub const NOTE: usize = 600;
}

/// Every figure by its path, with what it is called and the range it is taken in.
pub const FIGURES: [(&str, &str, (f64, f64)); 37] = [
    ("shell.width", "Vỏ, rộng", domain::SIDE),
    ("shell.depth", "Vỏ, sâu", domain::SIDE),
    ("shell.height", "Đế, cao", domain::HEIGHT),
    ("shell.corner", "Bán kính góc", domain::CORNER),
    ("shell.wall", "Thành", domain::THIN),
    ("shell.floor", "Đáy", domain::THIN),
    ("lid.thickness", "Nắp, dày", domain::THIN),
    ("lid.lipDepth", "Gờ nắp, sâu", domain::THIN),
    ("lid.lipWidth", "Gờ nắp, dày", domain::THIN),
    ("lid.gap", "Khe gờ nắp", domain::GAP),
    ("lid.ledWindow", "Cửa sổ LED, Ø", domain::PART),
    ("lid.sensorHole", "Lỗ cảm biến, Ø", domain::PART),
    ("mount.x", "Tâm bo mạch, X", domain::PLACE),
    ("mount.y", "Tâm bo mạch, Y", domain::PLACE),
    ("mount.standoff", "Trụ đỡ, cao", domain::THIN),
    ("mount.post", "Trụ đỡ, Ø", domain::PART),
    ("opening.y", "Lỗ đầu cắm, Y", domain::PLACE),
    ("opening.z", "Lỗ đầu cắm, Z", domain::PLACE),
    ("opening.width", "Lỗ đầu cắm, rộng", domain::PART),
    ("opening.height", "Lỗ đầu cắm, cao", domain::PART),
    ("board.length", "Bo mạch, dài", domain::PART),
    ("board.width", "Bo mạch, rộng", domain::PART),
    ("board.height", "Bo mạch, cao", domain::PART),
    ("plug.width", "Đầu cắm, rộng", domain::PART),
    ("plug.height", "Đầu cắm, cao", domain::PART),
    ("plug.reach", "Đầu cắm, dài", domain::PART),
    ("plug.y", "Đầu cắm, Y trên bo", domain::PLACE),
    ("plug.z", "Đầu cắm, Z trên bo", domain::PLACE),
    ("led.diameter", "LED, Ø", domain::PART),
    ("led.height", "LED, cao", domain::PART),
    ("led.x", "LED, X trên bo", domain::PLACE),
    ("led.y", "LED, Y trên bo", domain::PLACE),
    ("sensor.diameter", "Cảm biến, Ø", domain::PART),
    ("sensor.height", "Cảm biến, cao", domain::PART),
    ("sensor.x", "Cảm biến, X trên bo", domain::PLACE),
    ("sensor.y", "Cảm biến, Y trên bo", domain::PLACE),
    ("rules.minClearance", "Khe tối thiểu", domain::GAP),
];

/// The figures that are neither a length of the shape nor held in [`FIGURES`].
pub const RULE_FIGURES: [(&str, &str, (f64, f64)); 2] = [
    ("rules.minLidGap", "Khe nắp tối thiểu", domain::GAP),
    ("rules.minWall", "Thành mỏng nhất", domain::GAP),
];

/// What the figure or word at `path` is called.
pub fn label(path: &str) -> &str {
    let all = FIGURES.iter().chain(&RULE_FIGURES);
    let mut all = all.filter(|f| f.0 == path);
    if let Some(f) = all.next() {
        return f.1;
    }
    match path {
        "rules.source" => "Nguồn ngưỡng",
        "rules.sample" => "Ngưỡng minh họa",
        "measured.board" => "Đã đo bo mạch",
        "measured.plug" => "Đã đo đầu cắm",
        "measured.led" => "Đã đo LED",
        "measured.sensor" => "Đã đo cảm biến",
        _ => path,
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A code of everything the shape and its review depend on. The locks are no part of it.
pub fn content_hash(spec: &DockSpec) -> String {
    // A minus before nothing is the same figure and must be the same code.
    let mut v = serde_json::to_value(spec).expect("a dock is JSON");
    plain_zeros(&mut v);
    sha256_hex(format!("lightdock/content@1\n{v}").as_bytes())
}

/// Writes every nothing in `v` the same way.
pub fn plain_zeros(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(o) => o.values_mut().for_each(plain_zeros),
        v => {
            if v.as_f64() == Some(0.0) {
                *v = 0.0.into();
            }
        }
    }
}

/// A rectangle with rounded corners, its middle at the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rounded {
    pub width: f64,
    pub depth: f64,
    pub corner: f64,
}

impl Rounded {
    /// The outline `by` inside this one, all round. Less than a micron of round left in a corner
    /// is the rounding of the figures and no arc: the corner is sharp.
    pub fn inside(self, by: f64) -> Rounded {
        let left = self.corner - by;
        Rounded {
            width: self.width - 2.0 * by,
            depth: self.depth - 2.0 * by,
            corner: if left < 1e-3 { 0.0 } else { left },
        }
    }

    pub fn area(self) -> f64 {
        self.width * self.depth - (4.0 - PI) * self.corner * self.corner
    }

    /// Whether it is an outline at all.
    pub fn sound(self) -> bool {
        self.width > 0.0 && self.depth > 0.0 && 2.0 * self.corner < self.width.min(self.depth)
    }

    /// How far a circle at (`x`, `y`) of radius `r` stands inside, less than nothing where it
    /// does not.
    pub fn round_room(self, x: f64, y: f64, r: f64) -> f64 {
        let (dx, dy) = (self.width / 2.0 - x.abs(), self.depth / 2.0 - y.abs());
        let c = self.corner;
        if dx < c && dy < c {
            return c - (c - dx).hypot(c - dy) - r;
        }
        dx.min(dy) - r
    }
}

impl DockSpec {
    /// A dock to start from. Every size of a part in it, and every rule, is an illustration.
    pub fn start() -> DockSpec {
        DockSpec {
            shell: Shell {
                width: 80.0,
                depth: 50.0,
                height: 26.0,
                corner: 6.0,
                wall: 2.4,
                floor: 2.4,
            },
            lid: Lid {
                thickness: 2.4,
                lip_depth: 4.0,
                lip_width: 1.6,
                gap: 0.3,
                led_window: 6.0,
                sensor_hole: 4.0,
            },
            mount: Mount {
                x: 14.0,
                y: 0.0,
                standoff: 5.0,
                post: 3.0,
            },
            opening: Opening {
                y: 0.0,
                z: 11.4,
                width: 14.0,
                height: 10.0,
            },
            board: Board {
                length: 45.0,
                width: 18.0,
                height: 8.0,
            },
            plug: Plug {
                width: 12.0,
                height: 8.0,
                reach: 30.0,
                y: 0.0,
                z: 4.0,
            },
            led: Round {
                diameter: 5.0,
                height: 12.0,
                x: -14.0,
                y: 0.0,
            },
            sensor: Round {
                diameter: 5.0,
                height: 9.0,
                x: 14.0,
                y: 0.0,
            },
            measured: Measured::default(),
            rules: Rules {
                min_clearance: 0.5,
                min_lid_gap: 0.2,
                min_wall: 1.2,
                source: "Ngưỡng minh họa, chưa phải yêu cầu của xưởng".into(),
                sample: true,
            },
        }
    }

    /// Whether the size of part `id`, bought and not made, is one someone has measured.
    pub fn is_measured(&self, id: &str) -> bool {
        let m = &self.measured;
        match id {
            crate::build::BOARD => m.board,
            crate::build::PLUG => m.plug,
            crate::build::LED => m.led,
            crate::build::SENSOR => m.sensor,
            _ => false,
        }
    }

    pub fn all_measured(&self) -> bool {
        let m = &self.measured;
        m.board && m.plug && m.led && m.sensor
    }

    pub fn outside(&self) -> Rounded {
        Rounded {
            width: self.shell.width,
            depth: self.shell.depth,
            corner: self.shell.corner,
        }
    }

    pub fn cavity(&self) -> Rounded {
        self.outside().inside(self.shell.wall)
    }

    /// The outside of the lid's lip.
    pub fn lip(&self) -> Rounded {
        self.cavity().inside(self.lid.gap)
    }

    /// The room inside the lid's lip.
    pub fn within_lip(&self) -> Rounded {
        self.lip().inside(self.lid.lip_width)
    }

    /// The board's underside.
    pub fn board_z(&self) -> f64 {
        self.shell.floor + self.mount.standoff
    }

    /// The board's upper side.
    pub fn deck_z(&self) -> f64 {
        self.board_z() + self.board.height
    }

    /// The top of the lid.
    pub fn top_z(&self) -> f64 {
        self.shell.height + self.lid.thickness
    }

    /// The board's right end.
    pub fn board_end(&self) -> f64 {
        self.mount.x + self.board.length / 2.0
    }

    /// Where the foot of `r` stands.
    pub fn foot(&self, r: &Round) -> Vec3 {
        Vec3::new(self.mount.x + r.x, self.mount.y + r.y, self.deck_z())
    }

    /// The middles of the four posts: each under a corner of the board, no part of it beside.
    pub fn posts(&self) -> [(&'static str, f64, f64); 4] {
        let r = self.mount.post / 2.0;
        let (dx, dy) = (self.board.length / 2.0 - r, self.board.width / 2.0 - r);
        let (x, y) = (self.mount.x, self.mount.y);
        [
            ("NE", x + dx, y + dy),
            ("NW", x - dx, y + dy),
            ("SW", x - dx, y - dy),
            ("SE", x + dx, y - dy),
        ]
    }

    /// The base's volume in closed form: the outside less the cavity and the opening, and the
    /// posts that stand in the cavity. None where a wall cuts through a post.
    pub fn base_volume(&self) -> Option<f64> {
        let r = self.mount.post / 2.0;
        let room = self.cavity();
        let mut standing = 0.0;
        for (_, x, y) in self.posts() {
            if room.round_room(x, y, r) >= 0.0 {
                standing += 1.0;
            } else if room.round_room(x, y, 0.0) > -r {
                return None;
            }
        }
        let s = &self.shell;
        Some(
            self.outside().area() * s.height
                - room.area() * (s.height - s.floor)
                - s.wall * self.opening.width * self.opening.height
                + standing * PI * r * r * self.mount.standoff,
        )
    }

    /// The lid's volume in closed form: the plate less its two holes, and the lip.
    pub fn lid_volume(&self) -> f64 {
        let l = &self.lid;
        let holes = PI / 4.0 * (l.led_window * l.led_window + l.sensor_hole * l.sensor_hole);
        (self.outside().area() - holes) * l.thickness
            + (self.lip().area() - self.within_lip().area()) * l.lip_depth
    }
}

/// `v` as a program gives it: to a thousandth, without trailing zeros, with a decimal comma.
pub fn mm(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0" } else { s }.replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn every_figure_is_listed_once_and_starts_in_its_range() {
        let spec = serde_json::to_value(DockSpec::start()).expect("JSON");
        let mut listed = 0;
        for (path, name, (lo, hi)) in FIGURES.iter().chain(&RULE_FIGURES) {
            let at = spec.pointer(&format!("/{}", path.replace('.', "/")));
            let v = at.and_then(Value::as_f64).expect(path);
            assert!((*lo..=*hi).contains(&v), "{path} is {v}");
            assert_eq!(label(path), *name);
            listed += 1;
        }
        let groups = spec.as_object().expect("an object").values();
        let numbers = groups
            .flat_map(|g| g.as_object().expect("a group").values())
            .filter(|v| v.is_number())
            .count();
        assert_eq!(listed, numbers);
    }

    #[test]
    fn the_code_follows_the_figures_and_not_the_sign_of_nothing() {
        let a = DockSpec::start();
        let mut b = a.clone();
        b.mount.y = -0.0;
        assert_eq!(content_hash(&a), content_hash(&b));
        b.mount.y = 0.1;
        assert_ne!(content_hash(&a), content_hash(&b));
    }

    #[test]
    fn a_round_stands_as_far_inside_a_rounded_corner_as_a_ruler_says() {
        let room = Rounded {
            width: 20.0,
            depth: 10.0,
            corner: 4.0,
        };
        assert_eq!(room.round_room(0.0, 0.0, 1.0), 4.0);
        assert_eq!(room.round_room(8.0, 0.0, 1.0), 1.0);
        // The corner's arc has its middle at (6, 1): a circle there touches at 4 less its radius.
        assert_eq!(room.round_room(6.0, 1.0, 1.0), 3.0);
        // Three along and three up from there it is 5 − 4 out for the 3-4-5 triangle.
        assert_eq!(room.round_room(9.0, 5.0, 0.0), -1.0);
        assert!((room.area() - (200.0 - (4.0 - PI) * 16.0)).abs() < 1e-12);
    }
}
