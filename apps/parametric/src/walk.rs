//! Where the tool goes, worked out from the solids and the joints and from nothing else. What was
//! wanted of it is not known here: a course is a list of angles, and what comes out is a table that
//! is written down before anybody holds it against anything. See [`crate::proof`] for that.

use std::fmt::Write as _;

use kinematics::solve::{Pose, Solver};
use springrep::math::Vec3;

use crate::journey::figure;
use crate::moving::Study;
use crate::problem::Problem;

/// The name of the table in a package, and its first line.
pub const FILE: &str = "samples.csv";
pub const HEAD: &str = "angle.deg,x.mm,y.mm,z.mm,of";
/// The even grid: this many angles to a degree, over one turn, the end left out.
pub const PER_DEGREE: u32 = 10;
pub const GRID: u32 = 360 * PER_DEGREE;
/// How far from an end of a segment its two sides are looked at, degrees.
pub const BESIDE: f64 = 1e-6;
/// How many angles there are that lie on no grid.
pub const ODD: u32 = 128;
/// How many turns are gone through without a break.
pub const TURNS: u32 = 3;
/// How far apart, degrees, the angles are that are looked at in each of them.
const TURN_STEP: u32 = 5;

/// What an angle is in the table for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Grid,
    /// An end of a segment, or a place right beside it.
    End,
    Odd,
    /// One of several turns that were gone through without a break.
    Turn,
}

impl Of {
    const ALL: [Of; 4] = [Of::Grid, Of::End, Of::Odd, Of::Turn];

    pub fn name(self) -> &'static str {
        match self {
            Of::Grid => "grid",
            Of::End => "end",
            Of::Odd => "odd",
            Of::Turn => "turn",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// Of the shaft, degrees, of any turn.
    pub angle: f64,
    /// In the axes of the frame, mm.
    pub at: [f64; 3],
    pub of: Of,
}

/// Which point is followed, from which angle on.
#[derive(Clone, Debug)]
pub struct Course {
    /// Its place among the watched points.
    pub tool: usize,
    /// The body that stands still and in whose axes it is told.
    pub frame: usize,
    /// Where the turn begins, degrees.
    pub start: f64,
    /// Angles about which it has to be looked at from both sides.
    pub ends: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Table {
    pub rows: Vec<Row>,
}

/// The odd angles, as parts of a turn: even over it and on no grid, since the golden section is no
/// fraction. H. Weyl, "Über die Gleichverteilung von Zahlen mod. Eins", Math. Ann. 77 (1916).
fn odd(k: u32) -> f64 {
    let golden = (5.0_f64.sqrt() - 1.0) / 2.0;
    ((f64::from(k) + 0.5) * golden).fract()
}

/// Where the point is in the pose `p`.
pub fn place(s: &Study, c: &Course, p: &Pose) -> [f64; 3] {
    let w = &s.plan.watched[c.tool];
    let at: Vec3 = p.bodies[w.body].point(w.point);
    p.bodies[c.frame].inverse().point(at).to_array()
}

/// Goes over the course. The first angle that has no pose stops it.
pub fn walk(s: &Study, c: &Course) -> Result<Table, Box<Problem>> {
    let mut rows = Vec::new();
    let mut take = |angle: f64, of: Of| -> Result<(), Box<Problem>> {
        let at = place(s, c, &s.pose(angle)?);
        rows.push(Row { angle, at, of });
        Ok(())
    };
    let into = |k: u32| f64::from(k) / f64::from(PER_DEGREE);
    for k in 0..GRID {
        take(c.start + into(k), Of::Grid)?;
    }
    for e in &c.ends {
        for a in [e - BESIDE, *e, e + BESIDE] {
            take(a, Of::End)?;
        }
    }
    for k in 0..ODD {
        take(c.start + 360.0 * odd(k), Of::Odd)?;
    }
    if s.plan.endless {
        turns(s, c, &mut rows)?;
    }
    Ok(Table { rows })
}

/// Several turns in one go, each pose reached from the one before and none taken from another turn:
/// so a mechanism that comes back on another branch, or a little off each time, is found out.
fn turns(s: &Study, c: &Course, rows: &mut Vec<Row>) -> Result<(), Box<Problem>> {
    let whole = c.start + 360.0 * f64::from(TURNS);
    let through = match Solver::new(s.plan.mechanism.clone(), c.start, whole) {
        Ok(t) => t,
        // The same joints were put into equations before.
        Err(_) => return Ok(()),
    };
    let mut within: Vec<f64> = (0..360 / TURN_STEP)
        .map(|k| f64::from(k * TURN_STEP))
        .collect();
    within.extend((0..ODD / 4).map(|k| 360.0 * odd(k)));
    for turn in 0..TURNS {
        let add = c.start + 360.0 * f64::from(turn);
        for a in within.iter().map(|a| a + add) {
            let p = through.pose(a);
            let p = p.map_err(|why| Box::new(s.no_pose(&why, Some(a))))?;
            let at = place(s, c, &p);
            let of = Of::Turn;
            rows.push(Row { angle: a, at, of });
        }
    }
    let end = through.pose(whole);
    let end = end.map_err(|why| Box::new(s.no_pose(&why, Some(whole))))?;
    let at = place(s, c, &end);
    let of = Of::Turn;
    rows.push(Row {
        angle: whole,
        at,
        of,
    });
    Ok(())
}

impl Table {
    /// The text of it. Places are told to a millionth of a micrometre, angles to their last digit.
    pub fn text(&self) -> String {
        let mut out = String::from(HEAD);
        out.push('\n');
        for r in &self.rows {
            let [x, y, z] = r.at.map(figure);
            let a = r.angle + 0.0;
            writeln!(out, "{a},{x},{y},{z},{}", r.of.name()).expect("a text grows");
        }
        out
    }

    /// Reads a table that was written down, by whomever. What is not a table of this kind is told by
    /// its line.
    pub fn read(text: &str) -> Result<Table, String> {
        let mut lines = text.lines();
        if lines.next() != Some(HEAD) {
            return Err(format!("dòng 1 không phải “{HEAD}”"));
        }
        let row = |line: &str| {
            let v: Vec<&str> = line.split(',').collect();
            let [a, x, y, z, of] = v[..] else {
                return None;
            };
            let number = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite());
            Some(Row {
                angle: number(a)?,
                at: [number(x)?, number(y)?, number(z)?],
                of: Of::ALL.into_iter().find(|o| o.name() == of)?,
            })
        };
        let rows = lines.enumerate().map(|(k, l)| {
            let wrong = || format!("dòng {} không đọc được", k + 2);
            row(l).ok_or_else(wrong)
        });
        Ok(Table {
            rows: rows.collect::<Result<_, _>>()?,
        })
    }

    pub fn of(&self, of: Of) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| r.of == of)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_reads_as_it_was_written() {
        let row = |angle, at, of| Row { angle, at, of };
        let t = Table {
            rows: vec![
                row(0.1, [-4.0, -2.0, 2.5], Of::Grid),
                row(29.999999, [1.0 / 3.0, -0.0, 1e-12], Of::End),
                row(725.25, [0.0, 0.0, 0.0], Of::Turn),
            ],
        };
        let text = t.text();
        assert!(text.starts_with("angle.deg,x.mm,y.mm,z.mm,of\n0.1,-4.000000000,-2.000000000,"));
        assert!(!text.contains("-0.000000000"));
        let back = Table::read(&text).unwrap();
        for (a, b) in t.rows.iter().zip(&back.rows) {
            assert_eq!((a.angle, a.of), (b.angle, b.of));
            assert!((0..3).all(|k| (a.at[k] - b.at[k]).abs() <= 1e-9));
        }
        for (wrong, line) in [
            ("", "dòng 1"),
            ("angle.deg,x.mm,y.mm,z.mm\n", "dòng 1"),
            ("angle.deg,x.mm,y.mm,z.mm,of\n0,1,2,3\n", "dòng 2"),
            ("angle.deg,x.mm,y.mm,z.mm,of\n0,1,NaN,3,grid\n", "dòng 2"),
            (
                "angle.deg,x.mm,y.mm,z.mm,of\n0,1,2,3,grid\n0,1,2,3,x\n",
                "dòng 3",
            ),
        ] {
            assert!(Table::read(wrong).unwrap_err().starts_with(line), "{wrong}");
        }
    }

    #[test]
    fn the_odd_angles_are_on_no_grid_and_all_over_the_turn() {
        let mut all: Vec<f64> = (0..ODD).map(|k| 360.0 * odd(k)).collect();
        all.sort_by(f64::total_cmp);
        let on = |a: &f64| (a * 10.0 - (a * 10.0).round()).abs() < 1e-3;
        assert!(!all.iter().any(on));
        assert!(all.windows(2).all(|w| w[1] - w[0] < 6.0));
        assert!(all[0] < 6.0 && all[ODD as usize - 1] > 354.0);
    }
}
