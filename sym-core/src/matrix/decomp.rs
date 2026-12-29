#![allow(clippy::needless_range_loop)]
//! Matrix decompositions, subspaces, and structural helpers.
//!
//! Upstream references:
//! - `References/maxima-5.50.0/src/matrix.lisp` (`echelon`, `triangularize`, `rank`, `submatrix`, `addrow`, `addcol`)
//! - `References/maxima-5.50.0/share/linearalgebra/` (`nullspace`, `columnspace`, `lu_factor`, `cholesky`)
//! - `References/maxima-5.50.0/share/matrix/eigen.mac` (`gramschmidt`)

use crate::expr::Expr;
use crate::matrix::bareiss::{Matrix, MatrixError};
use crate::poly::rat::ratsimp;

fn mat_simp(e: &Expr) -> Expr {
    if e.is_zero() {
        return Expr::int(0);
    }
    let s = crate::simp::simp(e);
    if s.is_zero() {
        return Expr::int(0);
    }
    if s.node_count() <= 200
        && let Ok(r) = ratsimp(&s)
    {
        return crate::simp::simp(&r);
    }
    s
}

fn mat_is_zero(e: &Expr) -> bool {
    if e.is_zero() {
        return true;
    }
    let s = mat_simp(e);
    s.is_zero()
}

/// Row echelon form (each leading non-zero entry normalized to `1`, zeros below).
pub fn echelon(m: &Matrix) -> Matrix {
    let mut data = m.data.clone();
    let rows = m.rows;
    let cols = m.cols;
    let mut lead = 0usize;

    for col in 0..cols {
        if crate::cancel::is_cancelled() || lead >= rows {
            break;
        }
        let Some(pivot_row) = (lead..rows).find(|&r| !mat_is_zero(&data[r][col])) else {
            continue;
        };
        data.swap(lead, pivot_row);
        let pivot = data[lead][col].clone();
        for c in col..cols {
            let q = Expr::div(data[lead][c].clone(), pivot.clone());
            data[lead][c] = mat_simp(&q);
        }
        for r in (lead + 1)..rows {
            if mat_is_zero(&data[r][col]) {
                data[r][col] = Expr::int(0);
                continue;
            }
            let factor = data[r][col].clone();
            data[r][col] = Expr::int(0);
            for c in (col + 1)..cols {
                let updated = Expr::sub(
                    data[r][c].clone(),
                    Expr::mul(factor.clone(), data[lead][c].clone()),
                );
                let u = mat_simp(&updated);
                data[r][c] = if mat_is_zero(&u) { Expr::int(0) } else { u };
            }
        }
        lead += 1;
    }

    Matrix { rows, cols, data }
}

/// Reduced row echelon form (RREF) along with pivot column indices.
pub fn rref(m: &Matrix) -> (Matrix, Vec<usize>) {
    let mut data = m.data.clone();
    let rows = m.rows;
    let cols = m.cols;
    let mut pivot_cols = Vec::new();
    let mut lead = 0usize;

    for col in 0..cols {
        if crate::cancel::is_cancelled() || lead >= rows {
            break;
        }
        let Some(pivot_row) = (lead..rows).find(|&r| !mat_is_zero(&data[r][col])) else {
            continue;
        };
        data.swap(lead, pivot_row);
        let pivot = data[lead][col].clone();
        for c in col..cols {
            let q = Expr::div(data[lead][c].clone(), pivot.clone());
            data[lead][c] = mat_simp(&q);
        }
        for r in 0..rows {
            if r == lead || mat_is_zero(&data[r][col]) {
                continue;
            }
            let factor = data[r][col].clone();
            data[r][col] = Expr::int(0);
            for c in (col + 1)..cols {
                let updated = Expr::sub(
                    data[r][c].clone(),
                    Expr::mul(factor.clone(), data[lead][c].clone()),
                );
                let u = mat_simp(&updated);
                data[r][c] = if mat_is_zero(&u) { Expr::int(0) } else { u };
            }
        }
        pivot_cols.push(col);
        lead += 1;
    }

    (Matrix { rows, cols, data }, pivot_cols)
}

/// Fraction-free upper triangularization (Bareiss-style elimination).
pub fn triangularize(m: &Matrix) -> Matrix {
    let mut data = m.data.clone();
    let rows = m.rows;
    let cols = m.cols;
    let mut prev_pivot = Expr::int(1);
    let mut lead = 0usize;

    for col in 0..cols {
        if crate::cancel::is_cancelled() || lead >= rows {
            break;
        }
        let Some(pivot_row) = (lead..rows).find(|&r| !mat_is_zero(&data[r][col])) else {
            continue;
        };
        data.swap(lead, pivot_row);
        let pivot = data[lead][col].clone();
        for r in (lead + 1)..rows {
            let row_lead = data[r][col].clone();
            data[r][col] = Expr::int(0);
            for c in (col + 1)..cols {
                let num = Expr::sub(
                    Expr::mul(pivot.clone(), data[r][c].clone()),
                    Expr::mul(row_lead.clone(), data[lead][c].clone()),
                );
                let q = Expr::div(num, prev_pivot.clone());
                data[r][c] = mat_simp(&q);
            }
        }
        prev_pivot = pivot;
        lead += 1;
    }

    Matrix { rows, cols, data }
}

/// Matrix rank computed as the number of non-zero rows in `echelon(m)`.
pub fn rank(m: &Matrix) -> usize {
    let ech = echelon(m);
    ech.data
        .iter()
        .filter(|row| row.iter().any(|e| !mat_is_zero(e)))
        .count()
}

/// Basis vectors for the nullspace (kernel) $\ker(A)$.
pub fn nullspace(m: &Matrix) -> Vec<Vec<Expr>> {
    let (r, pivot_cols) = rref(m);
    let mut basis = Vec::new();
    for free_col in 0..m.cols {
        if crate::cancel::is_cancelled() {
            break;
        }
        if pivot_cols.contains(&free_col) {
            continue;
        }
        let mut vec = vec![Expr::int(0); m.cols];
        vec[free_col] = Expr::int(1);
        for (row_idx, &pcol) in pivot_cols.iter().enumerate() {
            let val = mat_simp(&Expr::neg(r.data[row_idx][free_col].clone()));
            vec[pcol] = val;
        }
        basis.push(vec);
    }
    basis
}

/// Basis vectors for the column space (range) of `m` (pivot columns of original `m`).
pub fn columnspace(m: &Matrix) -> Vec<Vec<Expr>> {
    let (_, pivot_cols) = rref(m);
    pivot_cols
        .into_iter()
        .map(|col| (0..m.rows).map(|row| m.data[row][col].clone()).collect())
        .collect()
}

/// PA = LU decomposition with partial pivoting.
///
/// Returns `(L, U, perm)` where `perm[i]` is the original row index moved to row `i`.
pub fn lu_factor(m: &Matrix) -> Result<(Matrix, Matrix, Vec<usize>), MatrixError> {
    if !m.is_square() {
        return Err(MatrixError::NonSquare {
            rows: m.rows,
            cols: m.cols,
        });
    }
    let n = m.rows;
    let mut u = m.data.clone();
    let mut l = vec![vec![Expr::int(0); n]; n];
    for (i, row) in l.iter_mut().enumerate() {
        row[i] = Expr::int(1);
    }
    let mut perm: Vec<usize> = (0..n).collect();

    for col in 0..n {
        if crate::cancel::is_cancelled() {
            break;
        }
        let Some(pivot_row) = (col..n).find(|&r| !mat_is_zero(&u[r][col])) else {
            return Err(MatrixError::SingularMatrix);
        };
        if pivot_row != col {
            u.swap(col, pivot_row);
            perm.swap(col, pivot_row);
            for k in 0..col {
                let tmp = l[col][k].clone();
                l[col][k] = l[pivot_row][k].clone();
                l[pivot_row][k] = tmp;
            }
        }
        let pivot = u[col][col].clone();
        for r in (col + 1)..n {
            if mat_is_zero(&u[r][col]) {
                l[r][col] = Expr::int(0);
                u[r][col] = Expr::int(0);
                continue;
            }
            let factor = mat_simp(&Expr::div(u[r][col].clone(), pivot.clone()));
            l[r][col] = factor.clone();
            u[r][col] = Expr::int(0);
            for c in (col + 1)..n {
                let updated = Expr::sub(
                    u[r][c].clone(),
                    Expr::mul(factor.clone(), u[col][c].clone()),
                );
                let val = mat_simp(&updated);
                u[r][c] = if mat_is_zero(&val) { Expr::int(0) } else { val };
            }
        }
    }

    Ok((
        Matrix {
            rows: n,
            cols: n,
            data: l,
        },
        Matrix {
            rows: n,
            cols: n,
            data: u,
        },
        perm,
    ))
}

/// Symbolic Cholesky decomposition $A = L L^T$ for a symmetric positive-definite matrix.
pub fn cholesky(m: &Matrix) -> Result<Matrix, MatrixError> {
    if !m.is_square() {
        return Err(MatrixError::NonSquare {
            rows: m.rows,
            cols: m.cols,
        });
    }
    let n = m.rows;
    let mut l = vec![vec![Expr::int(0); n]; n];
    for i in 0..n {
        if crate::cancel::is_cancelled() {
            break;
        }
        for j in 0..=i {
            let mut sum = m.data[i][j].clone();
            for k in 0..j {
                sum = Expr::sub(sum, Expr::mul(l[i][k].clone(), l[j][k].clone()));
            }
            let s = mat_simp(&sum);
            if i == j {
                if mat_is_zero(&s) {
                    return Err(MatrixError::SingularMatrix);
                }
                l[i][j] = mat_simp(&Expr::sqrt(s));
            } else {
                l[i][j] = mat_simp(&Expr::div(s, l[j][j].clone()));
            }
        }
    }
    Ok(Matrix {
        rows: n,
        cols: n,
        data: l,
    })
}

/// Gram-Schmidt orthogonalization (matching Maxima `eigen.mac`: unnormalized orthogonal vectors).
pub fn gramschmidt(vecs: &[Vec<Expr>]) -> Vec<Vec<Expr>> {
    let mut ortho: Vec<Vec<Expr>> = Vec::with_capacity(vecs.len());
    for v in vecs {
        if crate::cancel::is_cancelled() {
            break;
        }
        let mut w = v.clone();
        for u in &ortho {
            let mut num = Expr::int(0);
            let mut den = Expr::int(0);
            for (wi, ui) in w.iter().zip(u.iter()) {
                num = Expr::add(num, Expr::mul(wi.clone(), ui.clone()));
                den = Expr::add(den, Expr::mul(ui.clone(), ui.clone()));
            }
            let d = mat_simp(&den);
            if mat_is_zero(&d) {
                continue;
            }
            let proj = mat_simp(&Expr::div(num, d));
            for (wi, ui) in w.iter_mut().zip(u.iter()) {
                *wi = mat_simp(&Expr::sub(wi.clone(), Expr::mul(proj.clone(), ui.clone())));
            }
        }
        ortho.push(w);
    }
    ortho
}

/// Construct an `r x c` matrix with `val` at 1-indexed `(row, col)` and `0` elsewhere (`ematrix`).
pub fn ematrix(rows: usize, cols: usize, val: Expr, row_1: usize, col_1: usize) -> Matrix {
    let mut data = vec![vec![Expr::int(0); cols]; rows];
    if row_1 >= 1 && row_1 <= rows && col_1 >= 1 && col_1 <= cols {
        data[row_1 - 1][col_1 - 1] = val;
    }
    Matrix { rows, cols, data }
}

/// Extract 1-indexed column `col_1` as a column `Matrix`.
pub fn col(m: &Matrix, col_1: usize) -> Result<Matrix, MatrixError> {
    if col_1 == 0 || col_1 > m.cols {
        return Err(MatrixError::OutOfBounds {
            row: 0,
            col: col_1,
            rows: m.rows,
            cols: m.cols,
        });
    }
    let data = m.data.iter().map(|r| vec![r[col_1 - 1].clone()]).collect();
    Ok(Matrix {
        rows: m.rows,
        cols: 1,
        data,
    })
}

/// Extract 1-indexed row `row_1` as a row `Matrix`.
pub fn row(m: &Matrix, row_1: usize) -> Result<Matrix, MatrixError> {
    if row_1 == 0 || row_1 > m.rows {
        return Err(MatrixError::OutOfBounds {
            row: row_1,
            col: 0,
            rows: m.rows,
            cols: m.cols,
        });
    }
    Ok(Matrix {
        rows: 1,
        cols: m.cols,
        data: vec![m.data[row_1 - 1].clone()],
    })
}

/// Return a copy of `m` with 1-indexed `(row_1, col_1)` replaced by `val` (`setelmx`).
pub fn setelmx(val: Expr, row_1: usize, col_1: usize, m: &Matrix) -> Result<Matrix, MatrixError> {
    if row_1 == 0 || row_1 > m.rows || col_1 == 0 || col_1 > m.cols {
        return Err(MatrixError::OutOfBounds {
            row: row_1,
            col: col_1,
            rows: m.rows,
            cols: m.cols,
        });
    }
    let mut out = m.clone();
    out.data[row_1 - 1][col_1 - 1] = val;
    Ok(out)
}

/// Delete 1-indexed rows and columns from `m` (`submatrix`).
pub fn submatrix(m: &Matrix, drop_rows: &[usize], drop_cols: &[usize]) -> Matrix {
    let mut data = Vec::new();
    for (i, r) in m.data.iter().enumerate() {
        if drop_rows.contains(&(i + 1)) {
            continue;
        }
        let nr: Vec<Expr> = r
            .iter()
            .enumerate()
            .filter(|(j, _)| !drop_cols.contains(&(j + 1)))
            .map(|(_, e)| e.clone())
            .collect();
        data.push(nr);
    }
    let rows = data.len();
    let cols = data.first().map_or(0, Vec::len);
    Matrix { rows, cols, data }
}

/// Append rows to `m` (`addrow`).
pub fn addrow(m: &Matrix, extra: &[Vec<Expr>]) -> Result<Matrix, MatrixError> {
    let mut data = m.data.clone();
    for r in extra {
        if m.rows > 0 && r.len() != m.cols {
            return Err(MatrixError::DimensionMismatch {
                r1: m.rows,
                c1: m.cols,
                r2: 1,
                c2: r.len(),
            });
        }
        data.push(r.clone());
    }
    Matrix::new(data)
}

/// Append columns to `m` (`addcol`).
pub fn addcol(m: &Matrix, extra: &[Vec<Expr>]) -> Result<Matrix, MatrixError> {
    let mut data = m.data.clone();
    for col_vec in extra {
        if col_vec.len() != m.rows {
            return Err(MatrixError::DimensionMismatch {
                r1: m.rows,
                c1: m.cols,
                r2: col_vec.len(),
                c2: 1,
            });
        }
        for (i, val) in col_vec.iter().enumerate() {
            data[i].push(val.clone());
        }
    }
    Matrix::new(data)
}
