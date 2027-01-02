//! The data every part of the app shares: the specification of a plate, its canonical text and
//! content code, and the one list of holes that drawing, building, checking and exporting read.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The version of the JSON this build reads and writes.
pub const SCHEMA_VERSION: u32 = 1;
/// The only unit the app knows.
pub const UNIT: &str = "mm";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plate {
    /// Along X.
    pub width: f64,
    /// Along Y.
    pub height: f64,
    /// Along Z, from z = 0.
    pub thickness: f64,
}

/// Four holes at (±pitchX/2, ±pitchY/2) about the pattern's own centre, turned about it and moved
/// to (centerX, centerY).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pattern {
    /// Centre to centre along the pattern's own X: the whole pitch, not the half.
    pub pitch_x: f64,
    pub pitch_y: f64,
    pub diameter: f64,
    pub center_x: f64,
    pub center_y: f64,
    /// 0, 90, 180 or 270 degrees, counter-clockwise seen from +Z.
    pub rotation: u16,
}

/// The shop's rules, as the user typed them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleSet {
    /// The least material between the rims of two holes.
    pub min_hole_gap: f64,
    /// The least material between a hole's rim and the plate's edge.
    pub min_edge_gap: f64,
    /// Who gave these figures.
    pub source: String,
    /// Whether they are the app's sample figures, which only serve to try it out.
    pub sample: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlateSpec {
    pub plate: Plate,
    pub a: Pattern,
    pub b: Pattern,
    pub rules: RuleSet,
}

/// What the search for alternatives must leave as it is. Typing a new figure is never locked: a
/// lock says what the app may change by itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Locks {
    pub a_pattern: bool,
    /// B's pitches, diameter and centre.
    pub b_pattern: bool,
    /// Unlocked, B may be tried turned by 90°.
    pub b_rotation: bool,
    /// Unlocked, the plate may be tried wider or taller, about the same centre.
    pub plate_size: bool,
}

impl Default for Locks {
    fn default() -> Locks {
        Locks {
            a_pattern: true,
            b_pattern: true,
            b_rotation: true,
            plate_size: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cluster {
    A,
    B,
}

impl Cluster {
    pub fn name(self) -> &'static str {
        match self {
            Cluster::A => "A",
            Cluster::B => "B",
        }
    }
}

/// One through hole. Its id names a corner of its pattern before turning, so it stays with the
/// same bolt of the device whichever way the device is turned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub id: String,
    pub cluster: Cluster,
    pub x: f64,
    pub y: f64,
    pub d: f64,
}

impl Hole {
    pub fn r(&self) -> f64 {
        self.d / 2.0
    }
}

/// The pattern's corners by id, with their signs in its own axes.
pub const CORNERS: [(&str, f64, f64); 4] = [
    ("NE", 1.0, 1.0),
    ("NW", -1.0, 1.0),
    ("SW", -1.0, -1.0),
    ("SE", 1.0, -1.0),
];

/// (x, y) turned by a multiple of 90° counter-clockwise: coordinates swapped and signs changed, so
/// a turn leaves no rounding behind. `None` for any other angle.
pub fn turned(x: f64, y: f64, degrees: u16) -> Option<(f64, f64)> {
    match degrees {
        0 => Some((x, y)),
        90 => Some((-y, x)),
        180 => Some((-x, -y)),
        270 => Some((y, -x)),
        _ => None,
    }
}

/// Negative zero written as zero, so that one position has one text.
fn plain(v: f64) -> f64 {
    v + 0.0
}

/// The length of (`dx`, `dy`), the same to the bit on every machine. `f64::hypot` is not: its last
/// bit is the platform's maths library's own, while IEEE 754 fixes how each step here rounds. What a
/// review finds goes into a package, and is compared to the bit when another machine opens it.
pub fn length(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

/// The plate's holes, A then B, each pattern in the order of [`CORNERS`]: the only place the app
/// works out where a hole is.
pub fn holes(spec: &PlateSpec) -> Vec<Hole> {
    let mut out = Vec::with_capacity(8);
    for (cluster, p) in [(Cluster::A, &spec.a), (Cluster::B, &spec.b)] {
        for (corner, sx, sy) in CORNERS {
            let (lx, ly) = (sx * p.pitch_x / 2.0, sy * p.pitch_y / 2.0);
            let (x, y) = turned(lx, ly, p.rotation).unwrap_or((lx, ly));
            out.push(Hole {
                id: format!("{}.{corner}", cluster.name()),
                cluster,
                x: plain(x + p.center_x),
                y: plain(y + p.center_y),
                d: p.diameter,
            });
        }
    }
    out
}

/// The lower-case hexadecimal SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The specification as one text: fixed order, millimetres, each number in the shortest decimal
/// that reads back as the same number.
pub fn canonical(spec: &PlateSpec) -> String {
    use std::fmt::Write;
    let mut s = format!("plate-studio/spec@1\nunit={UNIT}\n");
    let mut put = |name: &str, v: f64| {
        let _ = writeln!(s, "{name}={}", plain(v));
    };
    put("plate.width", spec.plate.width);
    put("plate.height", spec.plate.height);
    put("plate.thickness", spec.plate.thickness);
    for (n, p) in [("a", &spec.a), ("b", &spec.b)] {
        put(&format!("{n}.pitchX"), p.pitch_x);
        put(&format!("{n}.pitchY"), p.pitch_y);
        put(&format!("{n}.diameter"), p.diameter);
        put(&format!("{n}.centerX"), p.center_x);
        put(&format!("{n}.centerY"), p.center_y);
        put(&format!("{n}.rotation"), f64::from(p.rotation));
    }
    put("rules.minHoleGap", spec.rules.min_hole_gap);
    put("rules.minEdgeGap", spec.rules.min_edge_gap);
    let quoted = serde_json::to_string(&spec.rules.source).expect("a string is JSON");
    let _ = writeln!(s, "rules.source={quoted}");
    let _ = writeln!(s, "rules.sample={}", spec.rules.sample);
    s
}

/// The code of what a specification says: equal codes, equal plates and rules.
pub fn content_hash(spec: &PlateSpec) -> String {
    sha256_hex(canonical(spec).as_bytes())
}

/// The holes and the blank without their ids or order: two layouts with one key drill the same
/// plate.
pub fn layout_key(spec: &PlateSpec) -> String {
    let mut at: Vec<String> = holes(spec)
        .iter()
        .map(|h| format!("{:.9},{:.9},{:.9}", h.x, h.y, h.d).replace("-0.000000000", "0.000000000"))
        .collect();
    at.sort();
    let p = &spec.plate;
    format!("{}x{}x{}|{}", p.width, p.height, p.thickness, at.join("|"))
}

/// The plate the specification starts from: 120 × 80 × 8, A 80 × 50 Ø8, B 60 × 40 Ø6.
pub fn sample_spec() -> PlateSpec {
    PlateSpec {
        plate: Plate {
            width: 120.0,
            height: 80.0,
            thickness: 8.0,
        },
        a: Pattern {
            pitch_x: 80.0,
            pitch_y: 50.0,
            diameter: 8.0,
            center_x: 0.0,
            center_y: 0.0,
            rotation: 0,
        },
        b: Pattern {
            pitch_x: 60.0,
            pitch_y: 40.0,
            diameter: 6.0,
            center_x: 0.0,
            center_y: 0.0,
            rotation: 0,
        },
        rules: RuleSet {
            min_hole_gap: 3.0,
            min_edge_gap: 3.0,
            source: "Giá trị mẫu để thử, chưa phải quy tắc của xưởng nào".into(),
            sample: true,
        },
    }
}
