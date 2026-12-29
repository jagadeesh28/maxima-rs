//! Golden tests: matrices must survive saturation/extraction losslessly.

use maxima_rs::prelude::*;
use sym_core::saturate::SaturationConfig;

#[test]
fn test_matrix_survives_optimization() {
    let mat = Expr::matrix(vec![
        vec![Expr::var("a"), Expr::var("b")],
        vec![Expr::var("c"), Expr::var("d")],
    ]);
    let out = optimize(&mat, &SaturationConfig::default());
    assert_eq!(out, mat);
}

#[test]
fn test_matrix_with_expressions_survives_optimization() {
    let mat = Expr::matrix(vec![
        vec![Expr::sin(Expr::var("x")), Expr::frac(-1, 2)],
        vec![Expr::pi(), Expr::factorial(Expr::int(5))],
    ]);
    let out = optimize(&mat, &SaturationConfig::default());
    assert_eq!(out, mat);
}

#[test]
fn test_nested_matrix_survives_optimization() {
    let inner = Expr::matrix(vec![vec![Expr::int(1), Expr::int(2)]]);
    let outer = Expr::matrix(vec![vec![inner.clone()]]);
    let out = optimize(&outer, &SaturationConfig::default());
    assert_eq!(out, outer);
}

fn assert_expr_zero(e: &Expr, ctx: &str) {
    let s = sym_core::simp::simp(&ratsimp(e).unwrap_or_else(|_| e.clone()));
    assert!(s.is_zero(), "{ctx}: expected 0, got {s}");
}

#[test]
fn test_lu_factor_residual() {
    let a = Matrix::new(vec![
        vec![Expr::int(2), Expr::int(1), Expr::int(1)],
        vec![Expr::int(4), Expr::int(-6), Expr::int(0)],
        vec![Expr::int(-2), Expr::int(7), Expr::int(2)],
    ])
    .expect("valid matrix");
    let (l, u, perm) = lu_factor(&a).expect("lu_factor succeeds");
    let lu = l.mul(&u).expect("L*U");
    for (i, &orig_row) in perm.iter().enumerate() {
        for j in 0..3 {
            let diff = Expr::sub(a.data[orig_row][j].clone(), lu.data[i][j].clone());
            assert_expr_zero(&diff, &format!("PA - LU at ({i},{j})"));
        }
    }
}

#[test]
fn test_cholesky_residual() {
    let a = Matrix::new(vec![
        vec![Expr::int(4), Expr::int(12), Expr::int(-16)],
        vec![Expr::int(12), Expr::int(37), Expr::int(-43)],
        vec![Expr::int(-16), Expr::int(-43), Expr::int(98)],
    ])
    .expect("valid matrix");
    let l = cholesky(&a).expect("cholesky succeeds");
    let llt = l.mul(&l.transpose()).expect("L*L^T");
    for i in 0..3 {
        for j in 0..3 {
            let diff = Expr::sub(a.data[i][j].clone(), llt.data[i][j].clone());
            assert_expr_zero(&diff, &format!("A - L*L^T at ({i},{j})"));
        }
    }
}

#[test]
fn test_rank_nullity_and_eigenvectors_residual() {
    let a = Matrix::new(vec![
        vec![Expr::int(1), Expr::int(2), Expr::int(3)],
        vec![Expr::int(4), Expr::int(5), Expr::int(6)],
        vec![Expr::int(7), Expr::int(8), Expr::int(9)],
    ])
    .expect("valid matrix");
    let r = rank(&a);
    let ns = nullspace(&a);
    assert_eq!(r + ns.len(), 3, "rank + nullity == n");
    for v in &ns {
        for (i, row) in a.data.iter().enumerate() {
            let dot = row.iter().zip(v.iter()).fold(Expr::int(0), |acc, (x, y)| {
                Expr::add(acc, Expr::mul(x.clone(), y.clone()))
            });
            assert_expr_zero(&dot, &format!("A*v row {i}"));
        }
    }

    let b = Matrix::new(vec![
        vec![Expr::int(4), Expr::int(1)],
        vec![Expr::int(2), Expr::int(3)],
    ])
    .expect("valid 2x2");
    let (vals, _mults, spaces) = eigenvectors(&b).expect("eigenvectors");
    assert_eq!(vals.len(), 2);
    for (lam, space) in vals.iter().zip(spaces.iter()) {
        for v in space {
            for (i, row) in b.data.iter().enumerate() {
                let lhs = row.iter().zip(v.iter()).fold(Expr::int(0), |acc, (x, y)| {
                    Expr::add(acc, Expr::mul(x.clone(), y.clone()))
                });
                let rhs = Expr::mul(lam.clone(), v[i].clone());
                assert_expr_zero(&Expr::sub(lhs, rhs), &format!("Av - lam*v row {i}"));
            }
        }
    }
}

#[test]
fn test_matrix_invert_and_matrixexp_residual() {
    let a = Matrix::new(vec![
        vec![Expr::int(2), Expr::int(1)],
        vec![Expr::int(0), Expr::int(2)],
    ])
    .expect("valid 2x2");
    let inv = invert(&a).expect("invert");
    let prod = a.mul(&inv).expect("A*A^-1");
    let id = Matrix::identity(2);
    for i in 0..2 {
        for j in 0..2 {
            assert_expr_zero(
                &Expr::sub(prod.data[i][j].clone(), id.data[i][j].clone()),
                &format!("A*A^-1 - I at ({i},{j})"),
            );
        }
    }

    let t = Expr::var("t");
    let exp_at = matrixexp(&a, &t).expect("matrixexp Jordan 2x2");
    let rhs = a.mul(&exp_at).expect("A * exp(A*t)");
    for i in 0..2 {
        for j in 0..2 {
            let d = differentiate(&exp_at.data[i][j], "t");
            assert_expr_zero(
                &Expr::sub(d, rhs.data[i][j].clone()),
                &format!("d/dt exp(At) - A*exp(At) at ({i},{j})"),
            );
        }
    }
}
