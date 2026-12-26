//! How one coordinate of the tool goes with the shaft: what a cam has to do.

use parametric::target::{Target, law};

/// One coordinate over one segment, the angles in radians.
#[derive(Clone, Copy, Debug)]
pub struct Leg {
    pub from: f64,
    pub to: f64,
    /// Above the least the coordinate ever is, mm.
    pub start: f64,
    pub end: f64,
    /// Which segment of the target it is.
    pub segment: usize,
}

impl Leg {
    pub fn is_still(&self) -> bool {
        self.start == self.end
    }

    /// How far out it is `u` of the way through, and how fast and how ever faster that grows with
    /// the angle: mm, mm/rad, mm/rad².
    pub fn at(&self, u: f64) -> Moved {
        let (long, way) = (self.to - self.from, self.end - self.start);
        let [s, d, dd] = law(u);
        Moved {
            angle: self.from + u * long,
            s: self.start + s * way,
            d: d * way / long,
            dd: dd * way / (long * long),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Moved {
    pub angle: f64,
    pub s: f64,
    pub d: f64,
    pub dd: f64,
}

/// One coordinate over the whole turn.
#[derive(Clone, Debug)]
pub struct Law {
    pub legs: Vec<Leg>,
    /// The least the coordinate is, mm, and how much more it is at most.
    pub least: f64,
    pub stroke: f64,
}

impl Law {
    /// Of x, y or z, as `axis` is 0, 1 or 2.
    pub fn of(t: &Target, axis: usize) -> Law {
        // It goes one way from end to end of a segment, so that its ends are among the ends of those.
        let ends = t.segments.iter().flat_map(|s| [s.start[axis], s.at[axis]]);
        let (least, most) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
        let legs = t.segments.iter().enumerate();
        let legs = legs.map(|(segment, s)| Leg {
            from: s.from.to_radians(),
            to: s.to.to_radians(),
            start: s.start[axis] - least,
            end: s.at[axis] - least,
            segment,
        });
        Law {
            legs: legs.collect(),
            least,
            stroke: most - least,
        }
    }

    /// The place where `f` is greatest, looked for more closely about the best of `count` places of
    /// each leg.
    pub fn greatest(&self, count: usize, f: impl Fn(&Moved) -> f64) -> (usize, Moved, f64) {
        let mut best: Option<(usize, usize, f64)> = None;
        let count = count.max(2);
        for (k, leg) in self.legs.iter().enumerate() {
            for i in 0..=count {
                let v = f(&leg.at(i as f64 / count as f64));
                if best.is_none_or(|b| v > b.2) {
                    best = Some((k, i, v));
                }
            }
        }
        let (k, i, v) = best.expect("a turn has segments");
        let leg = &self.legs[k];
        let step = 1.0 / count as f64;
        let middle = i as f64 * step;
        let (mut a, mut b) = ((middle - step).max(0.0), (middle + step).min(1.0));
        // Golden section: J. Kiefer, Sequential minimax search for a maximum, Proc. AMS 4 (1953).
        let part = (5.0_f64.sqrt() - 1.0) / 2.0;
        for _ in 0..60 {
            let (x, y) = (b - part * (b - a), a + part * (b - a));
            if f(&leg.at(x)) >= f(&leg.at(y)) {
                b = y;
            } else {
                a = x;
            }
        }
        let near = leg.at((a + b) / 2.0);
        if f(&near) > v {
            (k, near, f(&near))
        } else {
            (k, leg.at(middle), v)
        }
    }
}
