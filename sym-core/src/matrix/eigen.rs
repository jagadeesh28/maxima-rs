//! Eigenvalues, eigenvectors, similarity transform, and matrix exponential.
//!
//! Upstream references:
//! - `References/maxima-5.50.0/share/matrix/eigen.mac` (`eigenvalues`, `eigenvectors`, `similaritytransform`)
//! - `References/maxima-5.50.0/share/linearalgebra/matrixexp.lisp` (`matrixexp`)

use crate::expr::Expr;
use crate::matrix::bareiss::{Matrix, MatrixError, charpoly, invert};
use crate::matrix::decomp::nullspace;
use crate::poly::rat::ratsimp;

fn esimp(e: &Expr) -> Expr {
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

/// Compute distinct eigenvalues and their algebraic multiplicities for a square matrix `m`.
///
/// Returns `(values, multiplicities)` matching Maxima `eigenvalues(M)`.
#[cfg(feature = "solve")]
pub fn eigenvalues_with_mult(m: &Matrix) -> Result<(Vec<Expr>, Vec<usize>), MatrixError> {
    if !m.is_square() {
        return Err(MatrixError::NonSquare {
            rows: m.rows,
            cols: m.cols,
        });
    }
    let cp = charpoly(m, "__lam")?;
    let sols = crate::solve::solve(&cp, "__lam");
    let mut vals: Vec<Expr> = Vec::new();
    let mut mults: Vec<usize> = Vec::new();
    for raw in sols.into_vec() {
        let r = esimp(&raw);
        if let Some(idx) = vals
            .iter()
            .position(|v| esimp(&Expr::sub(v.clone(), r.clone())).is_zero())
        {
            mults[idx] += 1;
        } else {
            vals.push(r);
            mults.push(1);
        }
    }
    Ok((vals, mults))
}

/// Compute eigenvalues, multiplicities, and corresponding eigenvector bases.
///
/// Returns `(values, multiplicities, eigenspaces)` matching Maxima `eigenvectors(M)`.
#[cfg(feature = "solve")]
#[allow(clippy::type_complexity)]
pub fn eigenvectors(
    m: &Matrix,
) -> Result<(Vec<Expr>, Vec<usize>, Vec<Vec<Vec<Expr>>>), MatrixError> {
    let (vals, mults) = eigenvalues_with_mult(m)?;
    let n = m.rows;
    let mut spaces = Vec::with_capacity(vals.len());
    for lam in &vals {
        if crate::cancel::is_cancelled() {
            break;
        }
        let mut shifted = m.clone();
        for i in 0..n {
            shifted.data[i][i] = esimp(&Expr::sub(shifted.data[i][i].clone(), lam.clone()));
        }
        spaces.push(nullspace(&shifted));
    }
    Ok((vals, mults, spaces))
}

/// Compute similarity transformation `(P, P^-1, D)` when `m` is diagonalizable.
#[cfg(feature = "solve")]
pub fn similaritytransform(m: &Matrix) -> Result<(Matrix, Matrix, Matrix), MatrixError> {
    let (vals, _mults, spaces) = eigenvectors(m)?;
    let n = m.rows;
    let mut cols: Vec<Vec<Expr>> = Vec::new();
    let mut diag_vals: Vec<Expr> = Vec::new();
    for (lam, space) in vals.iter().zip(spaces.iter()) {
        for v in space {
            cols.push(v.clone());
            diag_vals.push(lam.clone());
        }
    }
    if cols.len() != n {
        return Err(MatrixError::SingularMatrix);
    }
    let mut p_data = vec![vec![Expr::int(0); n]; n];
    for (j, col) in cols.iter().enumerate() {
        for (i, val) in col.iter().enumerate() {
            p_data[i][j] = val.clone();
        }
    }
    let p = Matrix::new(p_data)?;
    let p_inv = invert(&p)?;
    let mut d = Matrix::zeros(n, n);
    for (i, lam) in diag_vals.into_iter().enumerate() {
        d.data[i][i] = lam;
    }
    Ok((p, p_inv, d))
}

/// Compute the symbolic matrix exponential `matrixexp(m, t) = exp(m * t)`.
///
/// Uses diagonalization $P \operatorname{diag}(e^{\lambda_i t}) P^{-1}$ for diagonalizable
/// matrices, and falls back to the nilpotent Jordan expansion for defective matrices with a
/// single repeated eigenvalue (including all defective 2x2 and 3x3 Jordan blocks).
#[cfg(feature = "solve")]
pub fn matrixexp(m: &Matrix, t: &Expr) -> Result<Matrix, MatrixError> {
    if !m.is_square() {
        return Err(MatrixError::NonSquare {
            rows: m.rows,
            cols: m.cols,
        });
    }
    let n = m.rows;
    if n == 0 {
        return Ok(Matrix::zeros(0, 0));
    }
    // Check zero matrix fast path.
    if m.data.iter().flatten().all(|e| esimp(e).is_zero()) {
        return Ok(Matrix::identity(n));
    }

    // Diagonalizable fast path: P * diag(exp(lam_i * t)) * P^-1.
    if let Ok((p, p_inv, d)) = similaritytransform(m) {
        let mut exp_d = Matrix::zeros(n, n);
        for i in 0..n {
            exp_d.data[i][i] = esimp(&Expr::exp(Expr::mul(d.data[i][i].clone(), t.clone())));
        }
        let left = p.mul(&exp_d)?;
        let prod = left.mul(&p_inv)?;
        let simplified: Vec<Vec<Expr>> = prod
            .data
            .into_iter()
            .map(|r| r.into_iter().map(|e| esimp(&e)).collect())
            .collect();
        return Matrix::new(simplified);
    }

    // Non-diagonalizable single-eigenvalue Jordan case: A = lam*I + N with N^n = 0.
    let (vals, _mults) = eigenvalues_with_mult(m)?;
    if vals.len() == 1 {
        let lam = &vals[0];
        let mut nil = m.clone();
        for i in 0..n {
            nil.data[i][i] = esimp(&Expr::sub(nil.data[i][i].clone(), lam.clone()));
        }
        let mut acc = Matrix::identity(n);
        let mut pow = Matrix::identity(n);
        let mut fact = 1i64;
        for k in 1..n {
            if crate::cancel::is_cancelled() {
                break;
            }
            fact *= k as i64;
            pow = pow.mul(&nil)?;
            let scale = esimp(&Expr::div(
                Expr::pow(t.clone(), Expr::int(k as i64)),
                Expr::int(fact),
            ));
            let scaled = pow.scale(&scale);
            acc = acc.add(&scaled)?;
        }
        let factor = esimp(&Expr::exp(Expr::mul(lam.clone(), t.clone())));
        let out = acc.scale(&factor);
        let simplified: Vec<Vec<Expr>> = out
            .data
            .into_iter()
            .map(|r| r.into_iter().map(|e| esimp(&e)).collect())
            .collect();
        return Matrix::new(simplified);
    }

    Err(MatrixError::SingularMatrix)
}
