//! Whether the joints of a mechanism hold a point of one of its bodies in a pose, and which bodies
//! that hangs on: without them the point could move with the driver standing still.
//!
//! Each body has six speeds of its own, three along and three about, and each joint takes away those
//! between its two bodies that it does not allow. A point is held where its three speeds are nothing
//! in all that is left: where they are sums of what the joints take away. See E. J. Haug, *Computer
//! Aided Kinematics and Dynamics of Mechanical Systems, Volume I: Basic Methods*, Allyn and Bacon
//! 1989, chapter 3, on the Jacobian of constraints in the coordinates of all bodies. It goes by one
//! pose alone and by nothing that turned out small on the way: a joint is worth what it is worth
//! there. What [`crate::solve`] counts with is another set of unknowns, which is a check on both.

use std::collections::BTreeSet;

use springrep::math::{Frame, Transform, Vec3};

use crate::mechanism::{Kind, Mechanism};

/// What is left of a row, of the size of 1, once all that others say is taken off it is no more than
/// this where they say it all. Bodies may be placed 1e-6 mm and 1e-8 radians off where a joint wants
/// them, and one joint that says what another does is as much off it.
const SAID: f64 = 1e-6;

/// A row over the speeds of the bodies.
type Row = Vec<f64>;

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Takes what `unit` says off `row`.
fn less(row: &mut [f64], unit: &[f64]) {
    let share = dot(row, unit);
    for (r, u) in row.iter_mut().zip(unit) {
        *r -= share * u;
    }
}

/// Rows square to each other, each of the size 1, that say what `rows` say. The one that has most
/// left is taken first, and what was taken before is taken off it once more, for a small rest would
/// else be grown with its rounding.
fn squared(mut rows: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    loop {
        let size = |r: &Row| dot(r, r).sqrt();
        let most = (0..rows.len()).max_by(|&i, &j| size(&rows[i]).total_cmp(&size(&rows[j])));
        let Some(k) = most.filter(|&k| size(&rows[k]) > SAID) else {
            return out;
        };
        let mut unit = rows.swap_remove(k);
        for u in &out {
            less(&mut unit, u);
        }
        let all = size(&unit);
        unit.iter_mut().for_each(|v| *v /= all);
        for r in &mut rows {
            less(r, &unit);
        }
        out.push(unit);
    }
}

impl Mechanism {
    /// Which body stands for each: bodies that are fixed to each other are one, and all that stands
    /// still is `None`, with what the driver turns, for its angle is given. Only the joints between two
    /// bodies of `among` are there.
    fn as_one(&self, among: &BTreeSet<usize>) -> Vec<Option<usize>> {
        let n = self.bodies.len();
        // One more than the bodies there are: what stands still.
        let mut of: Vec<usize> = (0..=n).collect();
        fn root(of: &[usize], mut i: usize) -> usize {
            while of[i] != i {
                i = of[i];
            }
            i
        }
        let mut one = |a: usize, b: usize| {
            let (a, b) = (root(&of, a), root(&of, b));
            // The greater number stands for both, so that what stands still keeps its own.
            of[a.min(b)] = a.max(b);
        };
        for (i, b) in self.bodies.iter().enumerate() {
            if b.ground {
                one(i, n);
            }
        }
        for (k, j) in self.joints.iter().enumerate() {
            let there = among.contains(&j.a) && among.contains(&j.b);
            if there && (j.kind == Kind::Fixed || k == self.driver) {
                one(j.a, j.b);
            }
        }
        let stands_for = |i| Some(root(&of, i)).filter(|&r| r != n);
        (0..n).map(stands_for).collect()
    }

    /// Whether the joints between the bodies `among` hold the place `point` of the body `of` where
    /// it is, with every body where `at` says and the driver standing still.
    fn holds(&self, at: &[Transform], of: usize, point: Vec3, among: &BTreeSet<usize>) -> bool {
        let one = self.as_one(among);
        let Some(tool) = one[of] else {
            return true;
        };
        let place = at[of].point(point);
        // Six speeds for each body that moves: of what lies at `place`, and about it, so many times
        // over that both are of one size.
        let free: BTreeSet<usize> = among.iter().filter_map(|&i| one[i]).collect();
        let column = |b: usize| free.range(..b).count() * 6;
        let far = |f: &Frame, b: usize| at[b].point(f.origin).dist(place);
        let joints = || {
            let there = |j: &&crate::mechanism::Joint| {
                among.contains(&j.a) && among.contains(&j.b) && one[j.a] != one[j.b]
            };
            self.joints.iter().filter(there)
        };
        let size = joints()
            .flat_map(|j| [far(&j.on_a, j.a), far(&j.on_b, j.b)])
            .fold(1.0, f64::max);

        let mut rows: Vec<Row> = Vec::new();
        for j in joints() {
            // What the body `b` has more of than `a`: the speed of the place `x` along `d`.
            let mut along = |x: Vec3, d: Vec3| {
                let mut row = vec![0.0; free.len() * 6];
                let about = (x - place).cross(d) * (1.0 / size);
                for (body, sign) in [(j.b, 1.0), (j.a, -1.0)] {
                    let Some(k) = one[body].map(column) else {
                        continue;
                    };
                    let six = [d.x, d.y, d.z, about.x, about.y, about.z];
                    for (i, v) in six.into_iter().enumerate() {
                        row[k + i] = sign * v;
                    }
                }
                rows.push(row);
            };
            let a = |v: Vec3| at[j.a].vector(v);
            let (x, y, z) = (a(j.on_a.x), a(j.on_a.y), a(j.on_a.z));
            let on_b = at[j.b].point(j.on_b.origin);
            let mut stays = vec![];
            let mut turns = vec![];
            match j.kind {
                Kind::Fixed => unreachable!("they are one"),
                Kind::Revolute => {
                    stays.extend([x, y, z]);
                    turns.extend([x, y]);
                }
                Kind::Prismatic => {
                    stays.extend([x, y]);
                    turns.extend([x, y, z]);
                }
                Kind::PinInSlot => {
                    stays.extend([y, z]);
                    turns.extend([x, y]);
                }
                Kind::CamRoller => {
                    let from = on_b - at[j.a].point(j.on_a.origin);
                    if let Some(cam) = &j.cam {
                        let [u, v] = cam.wall.nearest([from.dot(x), from.dot(y)]).out;
                        stays.push(x * u + y * v);
                    }
                    stays.push(z);
                    turns.extend([x, y]);
                }
                Kind::PointOnPlane => stays.push(z),
            }
            for d in stays {
                along(on_b, d);
            }
            for d in turns {
                let mut row = vec![0.0; free.len() * 6];
                for (body, sign) in [(j.b, 1.0), (j.a, -1.0)] {
                    if let Some(k) = one[body].map(column) {
                        for (i, v) in [d.x, d.y, d.z].into_iter().enumerate() {
                            row[k + 3 + i] = sign * v;
                        }
                    }
                }
                rows.push(row);
            }
        }
        let said = squared(rows);
        (0..3).all(|i| {
            let mut row = vec![0.0; free.len() * 6];
            row[column(tool) + i] = 1.0;
            for unit in &said {
                less(&mut row, unit);
            }
            dot(&row, &row).sqrt() <= SAID
        })
    }

    /// On which of the bodies `asked` the place `point` of the body `of` hangs: without that body, and
    /// the joints on it, the others of `among` no longer hold it where it is. `poses` are where all
    /// bodies stand, one after the other: a body that it hangs on in any of them counts, for in a
    /// single one two ways may happen to lie along each other. Of two bodies that would each do without
    /// the other neither counts. None where no pose is given in which all of `among` hold it.
    pub fn hangs_on(
        &self,
        poses: &[&[Transform]],
        of: usize,
        point: Vec3,
        among: &BTreeSet<usize>,
        asked: &BTreeSet<usize>,
    ) -> Option<BTreeSet<usize>> {
        let whole = |at: &&&[Transform]| self.holds(at, of, point, among);
        let poses: Vec<&&[Transform]> = poses.iter().filter(whole).collect();
        if poses.is_empty() {
            return None;
        }
        let needed = |b: &usize| {
            let rest: BTreeSet<usize> = among.iter().copied().filter(|x| x != b).collect();
            *b == of || !poses.iter().all(|at| self.holds(at, of, point, &rest))
        };
        Some(asked.iter().copied().filter(needed).collect())
    }
}
