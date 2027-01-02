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
/// What is no more than this is rounding, not a slope: they are lengths by lengths.
const NOTHING: f64 = 1e-12;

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

    /// The columns `which`, in that order.
    pub fn across(&self, which: &[usize]) -> Matrix {
        let mut out = Matrix::new(self.rows, which.len());
        for i in 0..self.rows {
            for (k, &j) in which.iter().enumerate() {
                out[(i, k)] = self[(i, j)];
            }
        }
        out
    }

    /// The parts, each the numbers of its rows and of its columns, that this square matrix and `o`
    /// both fall into: in some order of the parts there is nothing in either of them on one side of
    /// the parts. The determinant is then, but for its sign, the product of those of the parts. All
    /// of it is one part where no order of the rows fills the diagonal.
    ///
    /// A. L. Dulmage and N. S. Mendelsohn, "Coverings of bipartite graphs", Canadian J. Math. 10
    /// (1958); see T. A. Davis, *Direct Methods for Sparse Linear Systems*, SIAM 2006, chapter 7.
    pub fn parts(&self, o: &Matrix) -> Vec<(Vec<usize>, Vec<usize>)> {
        let n = self.cols;
        let whole = || vec![((0..self.rows).collect(), (0..n).collect())];
        let filled = |i: usize, j: usize| self[(i, j)].abs().max(o[(i, j)].abs()) > NOTHING;
        // Per column, the row that fills the diagonal there.
        let mut row_of: Vec<Option<usize>> = vec![None; n];
        fn place(
            i: usize,
            filled: &impl Fn(usize, usize) -> bool,
            seen: &mut [bool],
            row_of: &mut [Option<usize>],
        ) -> bool {
            for j in 0..seen.len() {
                if seen[j] || !filled(i, j) {
                    continue;
                }
                seen[j] = true;
                if row_of[j].is_none_or(|k| place(k, filled, seen, row_of)) {
                    row_of[j] = Some(i);
                    return true;
                }
            }
            false
        }
        let all = (0..self.rows).all(|i| place(i, &filled, &mut vec![false; n], &mut row_of));
        let Some(rows) = row_of.into_iter().collect::<Option<Vec<usize>>>() else {
            return whole();
        };
        if !all {
            return whole();
        }
        // Which columns the row of each column leads to, in any number of steps.
        let mut leads: Vec<Vec<bool>> = (0..n)
            .map(|j| (0..n).map(|k| filled(rows[j], k)).collect())
            .collect();
        for k in 0..n {
            let by = leads[k].clone();
            for from in leads.iter_mut().filter(|f| f[k]) {
                for (to, also) in from.iter_mut().zip(&by) {
                    *to |= also;
                }
            }
        }
        let both = |j: usize, k: usize| leads[j][k] && leads[k][j];
        let part = |j: usize| -> Vec<usize> { (0..n).filter(|&k| both(j, k)).collect() };
        // Each is told by its first column.
        (0..n)
            .map(part)
            .enumerate()
            .filter(|(j, cols)| cols[0] == *j)
            .map(|(_, cols)| (cols.iter().map(|&k| rows[k]).collect(), cols))
            .collect()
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
    fn a_matrix_falls_into_the_parts_that_stand_by_themselves() {
        // Rows 0 and 2 hold columns 1 and 3 alone; row 3 column 0 besides, and row 1 all.
        let m = of(&[
            &[0.0, 1.0, 0.0, 2.0],
            &[1.0, 5.0, 7.0, 1.0],
            &[0.0, 3.0, 0.0, 4.0],
            &[2.0, 1.0, 0.0, 1.0],
        ]);
        let mut parts = m.parts(&m);
        for p in &mut parts {
            p.0.sort_unstable();
        }
        assert_eq!(
            parts,
            [
                (vec![3], vec![0]),
                (vec![0, 2], vec![1, 3]),
                (vec![1], vec![2])
            ]
        );
        // One entry more, in only one of the two, and columns 0 and 2 hang together.
        let mut o = m.clone();
        o[(3, 2)] = 1.0;
        assert_eq!(m.parts(&o).len(), 2);
        // Nothing fills the diagonal of two rows that hold one column between them.
        let m = of(&[&[1.0, 0.0], &[2.0, 0.0]]);
        assert_eq!(m.parts(&m), [(vec![0, 1], vec![0, 1])]);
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
