//! Numbers a mechanism is worked out in: plain ones, and intervals that hold every value a
//! quantity may have. The same formulas run on both, so what is proved is what is computed.
//!
//! Interval arithmetic after R. E. Moore, R. B. Kearfott and M. J. Cloud, *Introduction to Interval
//! Analysis*, SIAM 2009. Each result is widened to the next number on either side, and a sine or a
//! cosine by more, so that rounding never takes a value out of its interval.

use std::ops::{Add, Mul, Neg, Sub};

use crate::cam::{Curve, far_over};

/// What the formulas of a mechanism need of a number.
pub trait Num:
    Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Neg<Output = Self>
{
    fn of(v: f64) -> Self;
    /// Sine and cosine of an angle in radians.
    fn sin_cos(self) -> (Self, Self);
    /// How far `p` is from the material inside `wall`, and the way in which that grows.
    fn off_wall(wall: &Curve, p: [Self; 2]) -> (Self, [Self; 2]);
    /// How far `p` is from the origin, and the way in which that grows.
    fn far(p: [Self; 2]) -> (Self, [Self; 2]);
}

impl Num for f64 {
    fn of(v: f64) -> f64 {
        v
    }

    fn sin_cos(self) -> (f64, f64) {
        f64::sin_cos(self)
    }

    fn off_wall(wall: &Curve, p: [f64; 2]) -> (f64, [f64; 2]) {
        let n = wall.nearest(p);
        (n.off, n.out)
    }

    fn far(p: [f64; 2]) -> (f64, [f64; 2]) {
        let far = p[0].hypot(p[1]);
        (far, p.map(|v| if far > 0.0 { v / far } else { 0.0 }))
    }
}

/// Every number from `lo` to `hi`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

/// How far a library sine may be from the true one: a few units in the last place of 1.
const SINE_ERROR: f64 = 4.0 * f64::EPSILON;

impl Interval {
    pub fn new(a: f64, b: f64) -> Interval {
        Interval {
            lo: a.min(b),
            hi: a.max(b),
        }
    }

    pub fn about(mid: f64, radius: f64) -> Interval {
        Interval::out(mid - radius.abs(), mid + radius.abs())
    }

    fn out(lo: f64, hi: f64) -> Interval {
        Interval {
            lo: lo.next_down(),
            hi: hi.next_up(),
        }
    }

    pub fn mid(self) -> f64 {
        self.lo + (self.hi - self.lo) / 2.0
    }

    /// The most any of its numbers is from `v`.
    pub fn off(self, v: f64) -> f64 {
        (self.hi - v).max(v - self.lo).max(0.0).next_up()
    }

    pub fn holds(self, v: f64) -> bool {
        self.lo <= v && v <= self.hi
    }

    /// Whether it lies within `o` and touches neither end.
    pub fn inside(self, o: Interval) -> bool {
        o.lo < self.lo && self.hi < o.hi
    }

    pub fn meet(self, o: Interval) -> Interval {
        Interval {
            lo: self.lo.max(o.lo),
            hi: self.hi.min(o.hi),
        }
    }

    /// The greatest absolute value in it.
    pub fn most(self) -> f64 {
        self.lo.abs().max(self.hi.abs())
    }
}

impl Add for Interval {
    type Output = Interval;
    fn add(self, o: Interval) -> Interval {
        Interval::out(self.lo + o.lo, self.hi + o.hi)
    }
}

impl Sub for Interval {
    type Output = Interval;
    fn sub(self, o: Interval) -> Interval {
        Interval::out(self.lo - o.hi, self.hi - o.lo)
    }
}

impl Neg for Interval {
    type Output = Interval;
    fn neg(self) -> Interval {
        Interval {
            lo: -self.hi,
            hi: -self.lo,
        }
    }
}

impl Mul for Interval {
    type Output = Interval;
    fn mul(self, o: Interval) -> Interval {
        // A plain zero stays one: most of what is multiplied is a rotation's zero, and widening
        // those would add up.
        let zero = |i: Interval| i.lo == 0.0 && i.hi == 0.0;
        if zero(self) || zero(o) {
            return Interval { lo: 0.0, hi: 0.0 };
        }
        let all = [
            self.lo * o.lo,
            self.lo * o.hi,
            self.hi * o.lo,
            self.hi * o.hi,
        ];
        let lo = all.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Interval::out(lo, hi)
    }
}

/// Whether `[lo, hi]` holds an angle `first` + 2πk. Told yes where it is as close as rounding.
fn holds_turn(lo: f64, hi: f64, first: f64) -> bool {
    let turn = std::f64::consts::TAU;
    let slack = 1e-12 * (1.0 + lo.abs().max(hi.abs()));
    let k = ((lo - slack - first) / turn).ceil();
    first + k * turn <= hi + slack
}

impl Num for Interval {
    fn of(v: f64) -> Interval {
        Interval { lo: v, hi: v }
    }

    fn sin_cos(self) -> (Interval, Interval) {
        use std::f64::consts::{FRAC_PI_2, PI};
        let one = |at: fn(f64) -> f64, top: f64, bottom: f64| {
            let (a, b) = (at(self.lo), at(self.hi));
            let hi = if holds_turn(self.lo, self.hi, top) {
                1.0
            } else {
                (a.max(b) + SINE_ERROR).min(1.0)
            };
            let lo = if holds_turn(self.lo, self.hi, bottom) {
                -1.0
            } else {
                (a.min(b) - SINE_ERROR).max(-1.0)
            };
            Interval { lo, hi }
        };
        (one(f64::sin, FRAC_PI_2, -FRAC_PI_2), one(f64::cos, 0.0, PI))
    }

    fn off_wall(wall: &Curve, p: [Interval; 2]) -> (Interval, [Interval; 2]) {
        wall.over(p)
    }

    fn far(p: [Interval; 2]) -> (Interval, [Interval; 2]) {
        far_over(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that are the same every run.
    fn next(seed: &mut u64) -> f64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 11) as f64 / (1u64 << 53) as f64
    }

    #[test]
    fn what_goes_in_comes_out_within_the_interval() {
        let mut seed = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..200_000 {
            let mut draw = |wide: f64| {
                let (a, b) = (next(&mut seed) * wide - wide / 2.0, next(&mut seed) * 0.3);
                let i = Interval::new(a, a + b);
                let v = (i.lo + next(&mut seed) * (i.hi - i.lo)).clamp(i.lo, i.hi);
                (i, v)
            };
            let ((x, p), (y, q)) = (draw(20.0), draw(20.0));
            assert!((x + y).holds(p + q));
            assert!((x - y).holds(p - q));
            assert!((x * y).holds(p * q));
            assert!((-x).holds(-p));
            let ((s, c), (sin, cos)) = (Num::sin_cos(x), f64::sin_cos(p));
            assert!(s.holds(sin) && c.holds(cos), "{x:?} {p}");
        }
    }

    #[test]
    fn a_sine_over_its_crest_reaches_one() {
        let (s, c) = Num::sin_cos(Interval::new(1.5, 1.6));
        assert_eq!(s.hi, 1.0);
        assert!(c.lo < 0.0 && c.hi > 0.0);
        let (s, _) = Num::sin_cos(Interval::new(-8.0, 8.0));
        assert_eq!((s.lo, s.hi), (-1.0, 1.0));
    }
}
