//! Closed loops of lines and arcs in numbers: what they enclose in closed form, and the same loops
//! as the kernel takes them.

use std::f64::consts::TAU;

use springrep::math::Vec2;
use springrep::profile::{NamedSegment, Profile, ProfileLoop};

/// One edge of a loop, run through the way the loop goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    Line {
        a: Vec2,
        b: Vec2,
    },
    /// From the angle `start` through `sweep`, in radians.
    Arc {
        center: Vec2,
        radius: f64,
        start: f64,
        sweep: f64,
    },
}

/// A loop by its id.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub id: String,
    pub edges: Vec<Edge>,
}

impl Edge {
    /// Twice the signed area between it and the origin, by Green's theorem.
    fn area2(&self) -> f64 {
        match *self {
            Edge::Line { a, b } => a.cross(b),
            Edge::Arc {
                center: c,
                radius: r,
                start: s,
                sweep,
            } => {
                let e = s + sweep;
                r * r * sweep + r * (c.x * (e.sin() - s.sin()) - c.y * (e.cos() - s.cos()))
            }
        }
    }

    /// Its share of ∬ x dA = ½ ∮ x² dy.
    fn moment(&self) -> f64 {
        match *self {
            Edge::Line { a, b } => (b.y - a.y) * (a.x * a.x + a.x * b.x + b.x * b.x) / 6.0,
            Edge::Arc {
                center: c,
                radius: r,
                start: s,
                sweep,
            } => {
                let e = s + sweep;
                let one = e.sin() - s.sin();
                let two = sweep / 2.0 + ((2.0 * e).sin() - (2.0 * s).sin()) / 4.0;
                let three = one - (e.sin().powi(3) - s.sin().powi(3)) / 3.0;
                r / 2.0 * (c.x * c.x * one + 2.0 * c.x * r * two + r * r * three)
            }
        }
    }

    /// The same edge seen from `origin` with `y` along the unit vector `along`.
    fn seen(&self, origin: Vec2, along: Vec2) -> Edge {
        let across = Vec2::new(along.y, -along.x);
        let to = |p: Vec2| Vec2::new((p - origin).dot(across), (p - origin).dot(along));
        match *self {
            Edge::Line { a, b } => Edge::Line { a: to(a), b: to(b) },
            Edge::Arc {
                center,
                radius,
                start,
                sweep,
            } => Edge::Arc {
                center: to(center),
                radius,
                start: start - across.y.atan2(across.x),
                sweep,
            },
        }
    }
}

/// What the loops enclose: the one round most room less the others.
fn enclosed(rings: &[Ring], of: impl Fn(&Ring) -> f64) -> f64 {
    let areas: Vec<f64> = rings.iter().map(Ring::area).collect();
    let outer = (0..rings.len()).max_by(|&i, &j| areas[i].abs().total_cmp(&areas[j].abs()));
    let part =
        |k: usize| of(&rings[k]) * areas[k].signum() * if Some(k) == outer { 1.0 } else { -1.0 };
    (0..rings.len()).map(part).sum()
}

impl Ring {
    pub fn area(&self) -> f64 {
        self.edges.iter().map(Edge::area2).sum::<f64>() / 2.0
    }

    pub fn is_circle(&self) -> bool {
        matches!(self.edges.as_slice(), [Edge::Arc { sweep, .. }] if sweep.abs() == TAU)
    }
}

/// The area between the loops.
pub fn area(rings: &[Ring]) -> f64 {
    enclosed(rings, Ring::area)
}

/// The volume of the loops turned by `sweep` radians about the line through `origin` along the unit
/// vector `along`: the angle times the area's first moment about it (Pappus).
pub fn turned_volume(rings: &[Ring], origin: Vec2, along: Vec2, sweep: f64) -> f64 {
    let moment = |r: &Ring| r.edges.iter().map(|e| e.seen(origin, along).moment()).sum();
    (enclosed(rings, moment) * sweep).abs()
}

/// The loops as the kernel takes them, every edge by the name of its loop.
pub fn profile(rings: &[Ring]) -> springrep::Result<Profile> {
    let edge = |id: &str, e: &Edge| match *e {
        Edge::Line { a, b } => NamedSegment::line(a, b, id),
        Edge::Arc {
            center,
            radius,
            start,
            sweep,
        } => NamedSegment::arc(center, radius, start, sweep, id),
    };
    let one = |r: &Ring| -> ProfileLoop {
        if let [Edge::Arc { center, radius, .. }] = r.edges.as_slice()
            && r.is_circle()
        {
            return Profile::named_circle(*center, 2.0 * radius, &r.id)
                .loops
                .remove(0);
        }
        ProfileLoop {
            segments: r.edges.iter().map(|e| edge(&r.id, e)).collect(),
        }
    };
    let loops = rings.iter().map(one).collect();
    Profile { loops }.normalized()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn ring(edges: Vec<Edge>) -> Ring {
        Ring {
            id: "r".into(),
            edges,
        }
    }

    fn circle(x: f64, y: f64, radius: f64) -> Ring {
        let center = Vec2::new(x, y);
        ring(vec![Edge::Arc {
            center,
            radius,
            start: 0.3,
            sweep: TAU,
        }])
    }

    fn polygon(p: &[(f64, f64)]) -> Ring {
        let at = |k: usize| Vec2::new(p[k % p.len()].0, p[k % p.len()].1);
        ring(
            (0..p.len())
                .map(|k| Edge::Line {
                    a: at(k),
                    b: at(k + 1),
                })
                .collect(),
        )
    }

    #[test]
    fn areas_and_turned_volumes_are_those_of_the_books() {
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a} {b}");
        let (o, up) = (Vec2::new(0.0, 0.0), Vec2::new(0.0, 1.0));
        // A torus.
        near(
            turned_volume(&[circle(10.0, -4.0, 3.0)], o, up, TAU),
            2.0 * PI * PI * 10.0 * 9.0,
        );
        // A tube of 4 and 2 in radius, 14 long, whichever way its loops run, about a slanted line.
        let (s, c) = 0.7f64.sin_cos();
        let turn = |p: (f64, f64)| (5.0 + p.0 * c - p.1 * s, 2.0 + p.0 * s + p.1 * c);
        let wall = [(2.0, 0.0), (4.0, 0.0), (4.0, 14.0), (2.0, 14.0)].map(turn);
        let mut back = wall;
        back.reverse();
        for w in [wall, back] {
            let volume = turned_volume(&[polygon(&w)], Vec2::new(5.0, 2.0), Vec2::new(-s, c), TAU);
            near(volume, PI * 12.0 * 14.0);
        }
        // A square with a round hole, half a turn of it about its own edge's line.
        let square = polygon(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
        let holed = [circle(5.0, 5.0, 2.0), square];
        near(area(&holed), 100.0 - 4.0 * PI);
        near(
            turned_volume(&holed, o, up, PI),
            PI * 5.0 * (100.0 - 4.0 * PI),
        );
        // A half disc turned about its straight side is a ball.
        let half = ring(vec![
            Edge::Line {
                a: Vec2::new(0.0, 7.0),
                b: Vec2::new(0.0, -7.0),
            },
            Edge::Arc {
                center: o,
                radius: 7.0,
                start: -PI / 2.0,
                sweep: PI,
            },
        ]);
        near(turned_volume(&[half], o, up, TAU), 4.0 / 3.0 * PI * 343.0);
    }
}
