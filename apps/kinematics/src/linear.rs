//! Small dense matrices: singular values to tell how many equations are independent and what they
//! leave free, and an inverse to solve them by.
//!
//! The singular values are found by turning pairs of columns square to each other until all are,
//! M. R. Hestenes, "Inversion of matrices by biorthogonalization and related results", J. SIAM 6
//! (1958); see G. H. Golub and C. F. Van Loan, *Matrix Computations*, section 8.6.

/// A matrix by rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    a: Vec<f64>,
}

impl std::ops::Index<(usize, usize)> for Matrix {
    type Output = f64;
    fn index(&self, (i, j): (usize, usize)) -> &f64 {
        &self.a[i * self.cols + j]
    }
}

impl std::ops::IndexMut<(usize, usize)> for Matrix {
    fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut f64 {
        &mut self.a[i * self.cols + j]
    }
}

/// `a` = u · diag(s) · vᵀ, the values greatest first.
pub struct Svd {
    /// By columns: `u[k]` goes with `s[k]`, and is nothing where that is nothing.
    pub u: Vec<Vec<f64>>,
    pub s: Vec<f64>,
    pub v: Vec<Vec<f64>>,
}

/// How often all pairs of columns are gone over at most. It settles in a handful.
const ROUNDS: usize = 60;

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

impl Matrix {
    pub fn new(rows: usize, cols: usize) -> Matrix {
        Matrix {
            rows,
            cols,
            a: vec![0.0; rows * cols],
        }
    }

    pub fn row(&self, i: usize) -> &[f64] {
        &self.a[i * self.cols..(i + 1) * self.cols]
    }

    /// The rows `which`, in that order.
    pub fn only(&self, which: &[usize]) -> Matrix {
        let mut out = Matrix::new(which.len(), self.cols);
        for (k, &i) in which.iter().enumerate() {
            for j in 0..self.cols {
                out[(k, j)] = self[(i, j)];
            }
        }
        out
    }

    pub fn svd(&self) -> Svd {
        let column = |j: usize| (0..self.rows).map(|i| self[(i, j)]).collect();
        let mut u: Vec<Vec<f64>> = (0..self.cols).map(column).collect();
        let mut v: Vec<Vec<f64>> = (0..self.cols)
            .map(|j| (0..self.cols).map(|i| f64::from(i == j)).collect())
            .collect();
        for _ in 0..ROUNDS {
            let mut still = true;
            for p in 0..self.cols {
                for q in p + 1..self.cols {
                    let (a, b, c) = (dot(&u[p], &u[p]), dot(&u[q], &u[q]), dot(&u[p], &u[q]));
                    if c.abs() <= 1e-15 * (a * b).sqrt() || c == 0.0 {
                        continue;
                    }
                    still = false;
                    let z = (b - a) / (2.0 * c);
                    let t = z.signum() / (z.abs() + z.hypot(1.0));
                    let cos = 1.0 / t.hypot(1.0);
                    let sin = cos * t;
                    for m in [&mut u, &mut v] {
                        let (head, tail) = m.split_at_mut(q);
                        for (x, y) in head[p].iter_mut().zip(&mut tail[0]) {
                            (*x, *y) = (cos * *x - sin * *y, sin * *x + cos * *y);
                        }
                    }
                }
            }
            if still {
                break;
            }
        }
        let s: Vec<f64> = u.iter().map(|c| dot(c, c).sqrt()).collect();
        let mut order: Vec<usize> = (0..self.cols).collect();
        order.sort_by(|&i, &j| s[j].total_cmp(&s[i]).then(i.cmp(&j)));
        let unit = |k: usize| -> Vec<f64> {
            let scale = if s[k] > 0.0 { 1.0 / s[k] } else { 0.0 };
            u[k].iter().map(|x| x * scale).collect()
        };
        Svd {
            u: order.iter().map(|&k| unit(k)).collect(),
            s: order.iter().map(|&k| s[k]).collect(),
            v: order.iter().map(|&k| v[k].clone()).collect(),
        }
    }

    /// Its rows that are independent of each other, the farthest from the ones before first, at
    /// most `most` of them.
    pub fn independent(&self, most: usize) -> Vec<usize> {
        let mut left: Vec<Vec<f64>> = (0..self.rows).map(|i| self.row(i).to_vec()).collect();
        let mut out = Vec::new();
        while out.len() < most {
            let far = (0..self.rows)
                .filter(|i| !out.contains(i))
                .max_by(|&i, &j| {
                    let (x, y) = (dot(&left[i], &left[i]), dot(&left[j], &left[j]));
                    x.total_cmp(&y).then(j.cmp(&i))
                });
            let Some(i) = far else { break };
            let n = dot(&left[i], &left[i]).sqrt();
            if n == 0.0 {
                break;
            }
            let unit: Vec<f64> = left[i].iter().map(|x| x / n).collect();
            for row in &mut left {
                let along = dot(row, &unit);
                for (x, e) in row.iter_mut().zip(&unit) {
                    *x -= along * e;
                }
            }
            out.push(i);
        }
        out.sort_unstable();
        out
    }

    /// Its inverse and the sign of its determinant, where it is square and has one.
    pub fn inverse(&self) -> Option<(Matrix, f64)> {
        let n = self.rows;
        if n != self.cols {
            return None;
        }
        let (mut a, mut out) = (self.clone(), Matrix::new(n, n));
        for k in 0..n {
            out[(k, k)] = 1.0;
        }
        let mut sign = 1.0;
        for k in 0..n {
            let p = (k..n).max_by(|&i, &j| a[(i, k)].abs().total_cmp(&a[(j, k)].abs()))?;
            if a[(p, k)] == 0.0 {
                return None;
            }
            if p != k {
                sign = -sign;
                for j in 0..n {
                    let (x, y) = (a[(p, j)], a[(k, j)]);
                    (a[(p, j)], a[(k, j)]) = (y, x);
                    let (x, y) = (out[(p, j)], out[(k, j)]);
                    (out[(p, j)], out[(k, j)]) = (y, x);
                }
            }
            sign *= a[(k, k)].signum();
            let d = 1.0 / a[(k, k)];
            for j in 0..n {
                a[(k, j)] *= d;
                out[(k, j)] *= d;
            }
            for i in (0..n).filter(|&i| i != k) {
                let f = a[(i, k)];
                if f != 0.0 {
                    for j in 0..n {
                        let (x, y) = (a[(k, j)], out[(k, j)]);
                        a[(i, j)] -= f * x;
                        out[(i, j)] -= f * y;
                    }
                }
            }
        }
        Some((out, sign))
    }
}

impl Svd {
    /// How many of its values are more than `floor`.
    pub fn rank(&self, floor: f64) -> usize {
        self.s.iter().filter(|s| **s > floor).count()
    }

    /// The least-squares answer to `a` · x = `b` with the least x, taking values at or below
    /// `floor` for nothing.
    pub fn answer(&self, b: &[f64], floor: f64) -> Vec<f64> {
        let mut x = vec![0.0; self.v.len()];
        for k in 0..self.rank(floor) {
            let c = dot(&self.u[k], b) / self.s[k];
            for (x, v) in x.iter_mut().zip(&self.v[k]) {
                *x += c * v;
            }
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(rows: &[&[f64]]) -> Matrix {
        let mut m = Matrix::new(rows.len(), rows[0].len());
        for (i, r) in rows.iter().enumerate() {
            for (j, v) in r.iter().enumerate() {
                m[(i, j)] = *v;
            }
        }
        m
    }

    #[test]
    fn singular_values_are_those_worked_out_by_hand() {
        // aᵀa = [[25, 20], [20, 25]], whose values are 45 and 5.
        let d = of(&[&[3.0, 0.0], &[4.0, 5.0]]).svd();
        assert!((d.s[0] - 45f64.sqrt()).abs() < 1e-14 && (d.s[1] - 5f64.sqrt()).abs() < 1e-14);
        // The second row is twice the first: one independent equation, and what it leaves free is
        // square to it.
        let m = of(&[&[1.0, 2.0, 2.0], &[2.0, 4.0, 4.0]]);
        let d = m.svd();
        assert_eq!(d.rank(1e-12), 1);
        for k in 1..3 {
            let free = &d.v[k];
            assert!((free[0] + 2.0 * free[1] + 2.0 * free[2]).abs() < 1e-14);
        }
        assert_eq!(m.independent(1), [1]);
    }

    #[test]
    fn a_wide_matrix_leaves_the_rest_free() {
        let d = of(&[&[0.0, 0.0, 2.0]]).svd();
        assert_eq!((d.rank(1e-12), d.s.len()), (1, 3));
        assert_eq!(d.answer(&[6.0], 1e-12), [0.0, 0.0, 3.0]);
    }

    #[test]
    fn an_inverse_undoes_and_tells_the_sign() {
        let m = of(&[&[0.0, 2.0, 1.0], &[1.0, 0.0, 0.0], &[0.0, 1.0, 3.0]]);
        let (inv, sign) = m.inverse().expect("it has one");
        // det = -(2·3 - 1·1) = -5.
        assert_eq!(sign, -1.0);
        for i in 0..3 {
            for j in 0..3 {
                let v: f64 = (0..3).map(|k| m[(i, k)] * inv[(k, j)]).sum();
                assert!((v - f64::from(i == j)).abs() < 1e-15);
            }
        }
        assert!(of(&[&[1.0, 2.0], &[2.0, 4.0]]).inverse().is_none());
    }
}
