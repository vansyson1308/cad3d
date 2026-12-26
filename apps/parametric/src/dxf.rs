//! The working wall of a cam as a drawing: DXF release 12 text, 1:1 in millimetres, one closed
//! outline of lines and arcs, seen against the axis of the cam's side of the joint, whose origin and
//! x are those of the drawing. Nothing else is in it: not the bore, and no mark that a machine could
//! take for a cut.
//!
//! What is written is read back as pieces and held to the wall that was read of the solid. An arc
//! stands as the bulge of its chord, the tangent of a quarter of its sweep.

use std::f64::consts::PI;
use std::fmt::{Display, Write};

use kinematics::cam::{Curve, Piece};
use lightdock::build::LENGTH_TOLERANCE;

/// The layer of the outline.
pub const LAYER: &str = "CAM";
/// Millimetres and metric measurement: see the drawing of a plate for why a file of this release
/// says so all the same.
const HEADER: [(&str, &str); 2] = [("$INSUNITS", "4"), ("$MEASUREMENT", "1")];

/// One corner of the outline and the bulge of what goes on from it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Corner {
    at: [f64; 2],
    bulge: f64,
}

/// The corners of `pieces`, no arc among them more than half a turn.
fn corners(pieces: &[Piece]) -> Vec<Corner> {
    let mut out = Vec::new();
    for p in pieces {
        match *p {
            Piece::Line { a, .. } => out.push(Corner { at: a, bulge: 0.0 }),
            Piece::Arc { start, sweep, .. } => {
                let parts = (sweep.abs() / PI).ceil().max(1.0);
                for k in 0..parts as usize {
                    let (start, sweep) = (start + sweep * k as f64 / parts, sweep / parts);
                    let part = with(p, start, sweep);
                    let bulge = (sweep / 4.0).tan();
                    out.push(Corner {
                        at: part.ends()[0],
                        bulge,
                    });
                }
            }
        }
    }
    out
}

/// The arc `p` from another angle through another sweep.
fn with(p: &Piece, start: f64, sweep: f64) -> Piece {
    match *p {
        Piece::Arc { center, radius, .. } => Piece::Arc {
            center,
            radius,
            start,
            sweep,
        },
        line @ Piece::Line { .. } => line,
    }
}

/// The drawing of `wall`.
pub fn write(wall: &Curve) -> String {
    let mut s = String::new();
    // Lines end as in the files of this release. A number is the shortest decimal that reads back as
    // the same one.
    let mut put = |code: i32, value: &dyn Display| {
        write!(s, "{code:>3}\r\n{value}\r\n").expect("a text grows");
    };
    put(999, &"Cam wall, unit mm, scale 1:1");
    put(0, &"SECTION");
    put(2, &"HEADER");
    for (name, value) in HEADER {
        put(9, &name);
        put(70, &value);
    }
    put(0, &"ENDSEC");
    put(0, &"SECTION");
    put(2, &"TABLES");
    put(0, &"TABLE");
    put(2, &"LTYPE");
    put(70, &1);
    put(0, &"LTYPE");
    for (code, value) in [
        (2, "CONTINUOUS"),
        (70, "0"),
        (3, "Solid line"),
        (72, "65"),
        (73, "0"),
        (40, "0"),
    ] {
        put(code, &value);
    }
    put(0, &"ENDTAB");
    put(0, &"TABLE");
    put(2, &"LAYER");
    put(70, &1);
    put(0, &"LAYER");
    put(2, &LAYER);
    put(70, &0);
    put(62, &7);
    put(6, &"CONTINUOUS");
    put(0, &"ENDTAB");
    put(0, &"ENDSEC");
    put(0, &"SECTION");
    put(2, &"ENTITIES");
    put(0, &"POLYLINE");
    put(8, &LAYER);
    put(66, &1);
    for code in [10, 20, 30] {
        put(code, &0);
    }
    put(70, &1);
    for c in corners(wall.pieces()) {
        put(0, &"VERTEX");
        put(8, &LAYER);
        put(10, &(c.at[0] + 0.0));
        put(20, &(c.at[1] + 0.0));
        put(30, &0);
        put(42, &(c.bulge + 0.0));
    }
    put(0, &"SEQEND");
    put(8, &LAYER);
    put(0, &"ENDSEC");
    put(0, &"EOF");
    s
}

/// The groups of a file: a code and what it says.
fn groups(text: &str) -> Result<Vec<(i32, &str)>, String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    if !lines.len().is_multiple_of(2) {
        return Err("số dòng lẻ, một nhóm thiếu giá trị".into());
    }
    let mut out = Vec::new();
    for (k, pair) in lines.chunks(2).enumerate() {
        let code = pair[0].parse();
        let code = code.map_err(|_| format!("dòng {} không phải mã nhóm", 2 * k + 1))?;
        out.push((code, pair[1]));
    }
    Ok(out)
}

/// The one closed outline in the drawing `text`, as pieces. Any other entity is refused.
pub fn read(text: &str) -> Result<Vec<Piece>, String> {
    let all = groups(text)?;
    let begins = all
        .iter()
        .position(|g| *g == (2, "ENTITIES"))
        .ok_or("không có phần ENTITIES")?;
    // Each entity with its groups.
    let mut entities: Vec<(&str, Vec<(i32, &str)>)> = Vec::new();
    for &(code, value) in &all[begins + 1..] {
        match (code, entities.last_mut()) {
            (0, _) => entities.push((value, Vec::new())),
            (_, Some(e)) => e.1.push((code, value)),
            (_, None) => return Err("nhóm lạ ở đầu phần ENTITIES".into()),
        }
    }
    let names: Vec<&str> = entities.iter().map(|e| e.0).collect();
    let corners = names.iter().filter(|n| **n == "VERTEX").count();
    let mut due = vec!["POLYLINE"];
    due.extend(vec!["VERTEX"; corners]);
    due.extend(["SEQEND", "ENDSEC", "EOF"]);
    if names != due || corners < 2 {
        return Err("cần đúng một đường kín và không có gì khác".into());
    }
    let said = |e: &[(i32, &str)], code: i32| -> Option<f64> {
        let v = e.iter().find(|g| g.0 == code)?.1;
        v.parse().ok().filter(|v: &f64| v.is_finite())
    };
    if said(&entities[0].1, 70) != Some(1.0) {
        return Err("đường không khép kín".into());
    }
    if let Some(e) = entities[..=corners + 1]
        .iter()
        .find(|e| !e.1.contains(&(8, LAYER)))
    {
        return Err(format!("{} không ở lớp {LAYER}", e.0));
    }
    let corner = |e: &(&str, Vec<(i32, &str)>)| {
        Some(Corner {
            at: [said(&e.1, 10)?, said(&e.1, 20)?],
            bulge: said(&e.1, 42).unwrap_or(0.0),
        })
    };
    let all: Option<Vec<Corner>> = entities[1..=corners].iter().map(corner).collect();
    let all = all.ok_or("một đỉnh thiếu tọa độ")?;
    let piece = |k: usize| {
        let (c, next) = (all[k], all[(k + 1) % all.len()].at);
        if c.bulge == 0.0 {
            return Piece::Line { a: c.at, b: next };
        }
        // The centre is on the square through the middle of the chord.
        let chord = [next[0] - c.at[0], next[1] - c.at[1]];
        let off = (1.0 - c.bulge * c.bulge) / (4.0 * c.bulge);
        let center = [
            (c.at[0] + next[0]) / 2.0 - off * chord[1],
            (c.at[1] + next[1]) / 2.0 + off * chord[0],
        ];
        let out = [c.at[0] - center[0], c.at[1] - center[1]];
        Piece::Arc {
            center,
            radius: out[0].hypot(out[1]),
            start: out[1].atan2(out[0]),
            sweep: 4.0 * c.bulge.atan(),
        }
    };
    Ok((0..all.len()).map(piece).collect())
}

/// The middle of a piece.
fn middle(p: &Piece) -> [f64; 2] {
    match *p {
        Piece::Line { a, b } => [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
        Piece::Arc { start, sweep, .. } => with(p, start + sweep / 2.0, sweep).ends()[0],
    }
}

/// Reads the drawing `text` and holds it to `wall`: the same words, and piece for piece the same
/// line or arc. What comes back is how far the two are apart at most, mm.
pub fn verify(text: &[u8], wall: &Curve) -> Result<f64, String> {
    let text = std::str::from_utf8(text).map_err(|_| "không phải chữ")?;
    let (is, ours) = (groups(text)?, write(wall));
    let due = groups(&ours)?;
    let same = |(a, b): (&(i32, &str), &(i32, &str))| {
        let numbers = (a.1.parse::<f64>(), b.1.parse::<f64>());
        a.0 == b.0
            && match numbers {
                (Ok(x), Ok(y)) if [10, 20, 42].contains(&a.0) => (x - y).abs() <= LENGTH_TOLERANCE,
                _ => a.1 == b.1,
            }
    };
    if is.len() != due.len() || !is.iter().zip(&due).all(same) {
        return Err("không phải bản vẽ của biên dạng này".into());
    }
    let mut far = 0.0_f64;
    for (a, b) in read(text)?.iter().zip(read(&ours)?) {
        let ends = (a.ends(), b.ends());
        let pairs = [
            (ends.0[0], ends.1[0]),
            (ends.0[1], ends.1[1]),
            (middle(a), middle(&b)),
        ];
        for (p, q) in pairs {
            far = far.max((p[0] - q[0]).hypot(p[1] - q[1]));
        }
    }
    if far > LENGTH_TOLERANCE {
        return Err(format!("biên dạng lệch {far} mm"));
    }
    Ok(far)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stadium with a hollow in one side: two half turns, a line, and two arcs and a dent.
    fn wall() -> Curve {
        let arc = |center, radius, start: f64, sweep: f64| Piece::Arc {
            center,
            radius,
            start: start.to_radians(),
            sweep: sweep.to_radians(),
        };
        let line = |a, b| Piece::Line { a, b };
        Curve::new(vec![
            arc([10.0, 0.0], 5.0, -90.0, 180.0),
            line([10.0, 5.0], [3.0, 5.0]),
            arc([0.0, 5.0], 3.0, 0.0, -180.0),
            line([-3.0, 5.0], [-10.0, 5.0]),
            arc([-10.0, 0.0], 5.0, 90.0, 180.0),
            line([-10.0, -5.0], [10.0, -5.0]),
        ])
        .unwrap()
    }

    #[test]
    fn what_is_drawn_reads_back_as_the_same_wall() {
        for w in [
            wall(),
            Curve::new(vec![Piece::Arc {
                center: [1.0, -2.0],
                radius: 20.0,
                start: 0.3,
                sweep: 2.0 * PI,
            }])
            .unwrap(),
        ] {
            let text = write(&w);
            let back = Curve::new(read(&text).unwrap()).unwrap();
            assert!((back.area() - w.area()).abs() < 1e-9 * w.area());
            // The way from any place to the wall is the same, whichever of the two it is read of.
            for k in 0..720 {
                let (s, c) = f64::from(k).to_radians().sin_cos();
                let far = 4.0 + f64::from(k) / 30.0;
                let p = [far * c, far * s];
                let (a, b) = (w.nearest(p).off, back.nearest(p).off);
                assert!((a - b).abs() < 1e-12, "{p:?}: {a} {b}");
            }
            assert!(verify(text.as_bytes(), &w).unwrap() < 1e-12);
        }
    }

    #[test]
    fn another_drawing_is_refused() {
        let w = wall();
        let text = write(&w);
        let refused = |t: &str| verify(t.as_bytes(), &w).unwrap_err();
        // A corner that is moved, an arc that is turned about its chord, an entity besides.
        let at = |s: &str| text.replacen(s, "x", 1);
        assert_ne!(at("\r\n10\r\n"), text);
        refused(&text.replacen("\r\n10\r\n", "\r\n10.001\r\n", 1));
        refused(&text.replacen("\r\n5\r\n", "\r\n5.0001\r\n", 1));
        let bulge = corners(w.pieces())[2].bulge.to_string();
        refused(&text.replacen(&bulge, "-0.9", 1));
        let more =
            "  0\r\nCIRCLE\r\n  8\r\nCAM\r\n 10\r\n0\r\n 20\r\n0\r\n 40\r\n5\r\n  0\r\nENDSEC";
        refused(&text.replacen("  0\r\nENDSEC", more, 3));
        let last = text.rfind("  0\r\nENDSEC").unwrap();
        let with_hole = format!("{}{more}{}", &text[..last], &text[last + 13..]);
        assert!(read(&with_hole).is_err());
        refused(&with_hole);
        refused(&text.replace("$INSUNITS\r\n 70\r\n4", "$INSUNITS\r\n 70\r\n1"));
    }
}
