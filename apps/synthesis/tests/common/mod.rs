//! What the tests of this crate share. The way that is wanted is worked out here from the table and
//! the blend, not taken from the crate under test.

#![allow(dead_code)]

use parametric::model::Model;
use parametric::moving::Study;
use parametric::review::{Examined, examine};
use parametric::target::Target;
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use synthesis::{Limits, Made, Refused, synthesize};

/// One row of a table: the angle it ends at, the place, and what kind of segment leads there.
pub type Row = (f64, [f64; 3], &'static str);

/// Two strokes ABC and DE, with the lifts between them.
pub fn two_strokes() -> Vec<Row> {
    let [a, b, c] = [[-4.0, -2.0], [-2.0, 2.0], [0.0, 1.0]];
    let [d, e] = [[1.0, -1.0], [4.0, 1.0]];
    let at = |p: [f64; 2], z: f64| [p[0], p[1], z];
    vec![
        (0.0, at(a, 2.5), ""),
        (30.0, at(a, 0.0), "lower"),
        (60.0, at(b, 0.0), "draw"),
        (90.0, at(c, 0.0), "draw"),
        (120.0, at(c, 2.5), "lift"),
        (150.0, at(d, 2.5), "travel"),
        (180.0, at(d, 0.0), "lower"),
        (210.0, at(e, 0.0), "draw"),
        (240.0, at(e, 2.5), "lift"),
        (330.0, at(a, 2.5), "travel"),
        (360.0, at(a, 2.5), "dwell"),
    ]
}

/// Where the tool is to be, by the rows alone.
pub fn wanted(rows: &[Row], angle: f64) -> [f64; 3] {
    let first = rows[0].0;
    let a = first + (angle - first).rem_euclid(360.0);
    let k = (1..rows.len()).find(|&k| a <= rows[k].0);
    let k = k.unwrap_or(rows.len() - 1);
    let (from, to) = (&rows[k - 1], &rows[k]);
    let u = (a - from.0) / (to.0 - from.0);
    let s = 10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5);
    [0, 1, 2].map(|i| from.1[i] + s * (to.1[i] - from.1[i]))
}

pub fn target(rows: &[Row], drawing: f64, clear: f64) -> Value {
    let segments = rows.iter().enumerate().skip(1);
    let segments =
        segments.map(|(k, r)| json!({ "id": format!("s{k}"), "kind": r.2, "to": r.0, "at": r.1 }));
    json!({
        "schema": "hsa.path-target/v1",
        "title": "A way to go",
        "frame": "khung",
        "tool": "dau",
        "units": { "length": "mm", "angle": "deg" },
        "turn": "ccw_seen_from_plus_z",
        "law": "poly345",
        "start": { "angle": rows[0].0, "at": rows[0].1 },
        "segments": segments.collect::<Vec<_>>(),
        "levels": { "drawing": drawing, "clear": clear },
        "tolerance": { "xyMax": 0.1, "xyRms": 0.05, "zMax": 0.1, "zDrawing": 0.05, "xyLifting": 0.05, "closing": 0.01 },
    })
}

pub fn read(v: &Value) -> Target {
    Target::alone(v).unwrap_or_else(|p| panic!("{p:#?}"))
}

pub fn made(rows: &[Row]) -> Made {
    let t = read(&target(rows, 0.0, 2.0));
    match synthesize(&t, &Limits::usual(), synthesis::BUDGET[0]) {
        Ok(m) => m,
        Err(r) => panic!("{r:#?}"),
    }
}

pub fn refused(rows: &[Row], limits: Value, budget: usize) -> Refused {
    let limits = Limits::read(&limits).unwrap_or_else(|p| panic!("{p:#?}"));
    match synthesize(&read(&target(rows, 0.0, 2.0)), &limits, budget) {
        Ok(m) => panic!("made after all: {:?}", m.search),
        Err(r) => r,
    }
}

/// The solids of it, with a study of how it goes.
pub fn built(m: &Model) -> Examined {
    let e = examine(&Ctx::new(), m).expect("nobody stops it");
    let wrong: Vec<_> = e
        .problems
        .iter()
        .map(|p| (p.code, p.reason.clone()))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(study(&e).is_solved());
    e
}

pub fn study(e: &Examined) -> &Study {
    e.study.as_ref().expect("it moves")
}

/// Where the point of the tool is, from the solids and the joints.
pub fn reached(s: &Study, angle: f64) -> [f64; 3] {
    let p = s.pose(angle).unwrap_or_else(|p| panic!("{angle}: {p:#?}"));
    let (_, there) = s.watched(&p, &s.plan.watched[0]);
    let p = there.expect("it is told in the frame");
    [p.x, p.y, p.z]
}

/// How far the tool is off at `angle`: across, and up and down.
pub fn off(rows: &[Row], s: &Study, angle: f64) -> [f64; 2] {
    let (is, to) = (reached(s, angle), wanted(rows, angle));
    [(is[0] - to[0]).hypot(is[1] - to[1]), (is[2] - to[2]).abs()]
}

/// Numbers that are the same for the same seed: G. Marsaglia, *Xorshift RNGs*, J. Stat. Soft. 8
/// (2003).
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn within(&mut self, from: f64, to: f64) -> f64 {
        from + (to - from) * self.next()
    }

    /// To two places.
    pub fn round(&mut self, from: f64, to: f64) -> f64 {
        (self.within(from, to) * 100.0).round() / 100.0
    }
}

/// Some strokes of some places each, anywhere, begun at any angle. How long each segment takes goes
/// with how far it goes.
pub fn any_way(seed: u64) -> Vec<Row> {
    let mut d = Dice::new(seed);
    let strokes = 1 + (d.next() * 3.0) as usize;
    let size = d.within(3.0, 9.0);
    let middle = [d.round(-20.0, 20.0), d.round(-20.0, 20.0)];
    let up = d.round(2.2, 4.0);
    // The places, then how much of the turn each way is worth.
    let mut steps: Vec<([f64; 3], &'static str, f64)> = Vec::new();
    let mut last: Option<[f64; 2]> = None;
    let mut first = [0.0; 2];
    for k in 0..strokes {
        let count = 2 + (d.next() * 3.0) as usize;
        for i in 0..count {
            let p = loop {
                let p = [0, 1].map(|i| (middle[i] + d.round(-size, size)) * 1.0);
                let p = p.map(|v: f64| (v * 100.0).round() / 100.0);
                if last.is_none_or(|q| (p[0] - q[0]).hypot(p[1] - q[1]) > 0.3 * size) {
                    break p;
                }
            };
            let far = last.map_or(0.0, |q| (p[0] - q[0]).hypot(p[1] - q[1]));
            if i == 0 {
                if k == 0 {
                    first = p;
                } else {
                    steps.push(([p[0], p[1], up], "travel", far));
                }
                steps.push(([p[0], p[1], 0.0], "lower", up));
            } else {
                steps.push(([p[0], p[1], 0.0], "draw", far));
            }
            last = Some(p);
        }
        let p = last.expect("a stroke has places");
        steps.push(([p[0], p[1], up], "lift", up));
    }
    let p = last.expect("there are strokes");
    let far = (p[0] - first[0]).hypot(p[1] - first[1]);
    steps.push(([first[0], first[1], up], "travel", far));
    steps.push(([first[0], first[1], up], "dwell", 1.0));
    let whole: f64 = steps.iter().map(|s| s.2).sum();
    let begun = d.round(-90.0, 200.0);
    let mut rows: Vec<Row> = vec![(begun, [first[0], first[1], up], "")];
    let mut gone = 0.0;
    let count = steps.len();
    for (k, (at, kind, long)) in steps.into_iter().enumerate() {
        gone += long;
        let to = if k + 1 == count {
            begun + 360.0
        } else {
            ((begun + 360.0 * gone / whole) * 100.0).round() / 100.0
        };
        rows.push((to, at, kind));
    }
    rows
}
