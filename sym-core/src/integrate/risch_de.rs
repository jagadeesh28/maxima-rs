//! Risch differential equation solver (`risch.lisp` / `rde`).
//!
//! Solves `y' + f·y = g` for `y` in the differential field `Q(x)` (or simple
//! exponential extensions):
//! 1. `f = 0` → `y = ∫ g dx`
//! 2. `g = 0` → `y = 0`
//! 3. `f` constant nonzero, `g` polynomial in `var` → exact polynomial solution
//!    via descending-degree recurrence `c_k = (g_k - (k+1) c_{k+1}) / f`
//! 4. `f, g` polynomials in `var` (`deg(f) >= 1`) → exact degree-bounded polynomial
//!    solution `deg(y) = deg(g) - deg(f)` checked for exact remainder zero
//! 5. `f, g ∈ Q(x)` rational functions → numerator/denominator degree bound &
//!    exact rational linear system via Gaussian elimination over `Q`
//! 6. `f = g_0' / g_0` logarithmic derivative → integrating factor `y = (∫ g_0 · g) / g_0`

use super::{contains_integral, integrate, is_constant_wrt};
use crate::expr::Expr;
use crate::poly::gcd::poly_derivative;
use crate::poly::rat::to_fraction;
use crate::poly::{Poly, VarContext, expand, ratsimp};
use crate::rational::Rat;
use num_rational::BigRational;
use num_traits::{One, Zero};

/// Solve `y' + f·y = g` for `y` in `var`, returning `Some(y)` when an exact
/// solution exists in the base field.
pub fn solve_risch_de(f: &Expr, g: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    if f.is_zero() {
        return Some(integrate(g, var));
    }
    if g.is_zero() {
        return Some(Expr::int(0));
    }
    if let Some(y) = solve_poly_risch_de(f, g, var) {
        return Some(y);
    }
    if let Some(y) = solve_const_f_exp_like(f, g, var) {
        return Some(y);
    }
    if let Some(y) = solve_integrating_factor(f, g, var) {
        return Some(y);
    }
    if let Some(y) = solve_rational_risch_de(f, g, var) {
        return Some(y);
    }
    None
}

fn simplify_c(e: Expr) -> Expr {
    ratsimp(&e).unwrap_or_else(|_| expand(&e))
}

/// Extract dense coefficient vector `[c_0, c_1, ..., c_d]` for a univariate `Poly`.
fn poly_to_dense(p: &Poly, deg_hint: usize) -> Vec<BigRational> {
    let d = (p.degree() as usize).max(deg_hint);
    let mut coeffs = vec![BigRational::zero(); d + 1];
    for t in p.terms() {
        let k = t.mono.total_degree() as usize;
        if k < coeffs.len() {
            coeffs[k] += t.coeff.clone();
        }
    }
    coeffs
}

fn dense_to_expr(coeffs: &[BigRational], var: &str) -> Expr {
    let mut acc: Option<Expr> = None;
    for (k, c) in coeffs.iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let term = match k {
            0 => Expr::constant(c.clone()),
            1 => {
                if c.is_one() {
                    Expr::var(var)
                } else {
                    Expr::mul(Expr::constant(c.clone()), Expr::var(var))
                }
            }
            _ => {
                let xp = Expr::pow(Expr::var(var), Expr::int(k as i64));
                if c.is_one() {
                    xp
                } else {
                    Expr::mul(Expr::constant(c.clone()), xp)
                }
            }
        };
        acc = Some(match acc {
            Some(prev) => Expr::add(prev, term),
            None => term,
        });
    }
    acc.unwrap_or_else(|| Expr::int(0))
}

/// Solve `y' + f(x) y = g(x)` when `f, g ∈ Q[x]` for polynomial `y ∈ Q[x]`.
fn solve_poly_risch_de(f: &Expr, g: &Expr, var: &str) -> Option<Expr> {
    let pf = Poly::from_expr(f).ok()?;
    let pg = Poly::from_expr(g).ok()?;
    if pf.vars().iter().any(|v| v != var) || pg.vars().iter().any(|v| v != var) {
        return None;
    }
    if pf.is_zero() {
        return None;
    }
    let deg_f = pf.degree() as usize;
    let deg_g = pg.degree() as usize;
    if deg_g < deg_f {
        return None;
    }
    let deg_y = deg_g - deg_f;
    if deg_y > 64 {
        return None;
    }

    let fc = poly_to_dense(&pf, deg_f);
    let gc = poly_to_dense(&pg, deg_g);
    let lead_f = fc[deg_f].clone();
    if lead_f.is_zero() {
        return None;
    }

    // Solve from highest degree `deg_g` down to `deg_f` for `y[deg_y..=0]`.
    // Coefficient of x^{k + deg_f} in (y' + f*y) is:
    //   y'[k + deg_f] + sum_{j=0}^{deg_f} f[j] * y[k + deg_f - j] = g[k + deg_f]
    // The term j = deg_f is lead_f * y[k].
    let mut yc = vec![BigRational::zero(); deg_y + 1];
    for k in (0..=deg_y).rev() {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let target_deg = k + deg_f;
        let mut rhs = gc
            .get(target_deg)
            .cloned()
            .unwrap_or_else(BigRational::zero);
        // Subtract y'[target_deg] = (target_deg + 1) * y[target_deg + 1]
        let yp_idx = target_deg + 1;
        if yp_idx <= deg_y {
            rhs -= Rat::from_int(yp_idx as i64) * &yc[yp_idx];
        }
        // Subtract sum_{j=0}^{deg_f - 1} f[j] * y[target_deg - j]
        for (j, fj) in fc.iter().enumerate().take(deg_f) {
            let yi = target_deg - j;
            if yi <= deg_y {
                rhs -= fj * &yc[yi];
            }
        }
        yc[k] = rhs / &lead_f;
    }

    // Verify all lower degrees `0..deg_f` match exactly!
    for m in 0..deg_f {
        let mut lhs = BigRational::zero();
        if m < deg_y {
            lhs += Rat::from_int((m + 1) as i64) * &yc[m + 1];
        }
        for (j, fj) in fc.iter().enumerate() {
            if j <= m {
                let yi = m - j;
                if yi <= deg_y {
                    lhs += fj * &yc[yi];
                }
            }
        }
        let expected = gc.get(m).cloned().unwrap_or_else(BigRational::zero);
        if lhs != expected {
            return None;
        }
    }

    Some(dense_to_expr(&yc, var))
}

/// Handle `y' + f * y = g` when `f` is constant (possibly symbolic) and `g` is a
/// polynomial in `var`, via exact descending-degree recurrence:
/// `y_k = (g_k - (k + 1) * y_{k+1}) / f`.
fn solve_const_f_exp_like(f: &Expr, g: &Expr, var: &str) -> Option<Expr> {
    if !is_constant_wrt(f, var) || f.is_zero() {
        return None;
    }
    let pg = Poly::from_expr(g).ok()?;
    if pg.vars().iter().any(|v| v != var) {
        return None;
    }
    let deg_g = pg.degree() as usize;
    if deg_g > 64 {
        return None;
    }
    let gc = poly_to_dense(&pg, deg_g);
    let mut yc: Vec<Expr> = vec![Expr::int(0); deg_g + 1];
    for k in (0..=deg_g).rev() {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let mut rhs = Expr::constant(gc[k].clone());
        if k < deg_g {
            let sub = Expr::mul(Expr::int((k + 1) as i64), yc[k + 1].clone());
            rhs = simplify_c(Expr::sub(rhs, sub));
        }
        yc[k] = simplify_c(Expr::div(rhs, f.clone()));
    }
    let mut acc: Option<Expr> = None;
    for (k, c) in yc.into_iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let term = match k {
            0 => c,
            1 => Expr::mul(c, Expr::var(var)),
            _ => Expr::mul(c, Expr::pow(Expr::var(var), Expr::int(k as i64))),
        };
        acc = Some(match acc {
            Some(prev) => Expr::add(prev, term),
            None => term,
        });
    }
    acc.or_else(|| Some(Expr::int(0)))
}

/// Handle `y' + (u'/u) * y = g` via integrating factor `u`:
/// `y = (∫ u * g dx) / u`.
fn solve_integrating_factor(f: &Expr, g: &Expr, var: &str) -> Option<Expr> {
    let Expr::Div(num, den) = f else {
        return None;
    };
    let dp = simplify_c(crate::diff::differentiate(den, var));
    let diff = simplify_c(Expr::sub(num.as_ref().clone(), dp));
    if !diff.is_zero() {
        return None;
    }
    let integrand = Expr::mul(den.as_ref().clone(), g.clone());
    let num_int = integrate(&integrand, var);
    if contains_integral(&num_int) {
        return None;
    }
    Some(simplify_c(Expr::div(num_int, den.as_ref().clone())))
}

/// Solve `y' + f(x) y = g(x)` for `f, g ∈ Q(x)` when `y` is a rational function
/// `N(x) / D(x)` with the same denominator factor structure as `g` (bounded ansatz).
fn solve_rational_risch_de(f: &Expr, g: &Expr, var: &str) -> Option<Expr> {
    let mut names = f.variables();
    for v in g.variables() {
        if !names.contains(&v) {
            names.push(v);
        }
    }
    if names.iter().any(|v| v != var) {
        return None;
    }
    names.sort();
    let mut ctx = VarContext::new();
    for n in &names {
        ctx.add(n);
    }
    let ff = to_fraction(f, &ctx).ok()?.reduce();
    let fg = to_fraction(g, &ctx).ok()?.reduce();
    if ff.den.is_zero() || fg.den.is_zero() {
        return None;
    }

    // Try ansatz y = N / D with D = fg.den (works when f is a polynomial or shares poles)
    if ff.den.is_constant() {
        let d = &fg.den;
        let d_prime = poly_derivative(d);
        let f_poly = ff
            .num
            .scale(&(BigRational::one() / ff.den.leading_term()?.coeff.clone()));
        // Equation: N' * D - N * D' + f * N * D = fg.num * D  (divide out common factor)
        // More simply: N' * D + N * (f * D - D') = fg.num * D
        let a_poly = &f_poly.mul(d).sub(&d_prime);
        let rhs_poly = fg.num.mul(d);
        let deg_n =
            (rhs_poly.degree() as i32 - d.degree().max(a_poly.degree()) as i32).max(0) as usize;
        if deg_n > 24 {
            return None;
        }
        let n_expr = solve_poly_ode_linear(d, a_poly, &rhs_poly, deg_n, var)?;
        return Some(simplify_c(Expr::div(n_expr, d.to_expr())));
    }
    None
}

/// Solve linear ODE `P(x) * N'(x) + Q(x) * N(x) = R(x)` for polynomial `N` of degree `<= deg_n`
/// using exact Gaussian elimination over `Q`.
fn solve_poly_ode_linear(p: &Poly, q: &Poly, r: &Poly, deg_n: usize, var: &str) -> Option<Expr> {
    let pc = poly_to_dense(p, p.degree() as usize);
    let qc = poly_to_dense(q, q.degree() as usize);
    let rc = poly_to_dense(r, r.degree() as usize);
    let n_vars = deg_n + 1;
    let n_eqs = (pc.len() + deg_n).max(qc.len() + deg_n).max(rc.len());

    let mut mat = vec![vec![BigRational::zero(); n_vars + 1]; n_eqs];
    for j in 0..n_vars {
        // Contribution of N_j * x^j to P * N'
        if j >= 1 {
            let j_rat = Rat::from_int(j as i64);
            for (i, pi) in pc.iter().enumerate() {
                if !pi.is_zero() {
                    let row = i + j - 1;
                    if let Some(entry) = mat.get_mut(row).and_then(|r| r.get_mut(j)) {
                        *entry += pi * &j_rat;
                    }
                }
            }
        }
        // Contribution of N_j * x^j to Q * N
        for (i, qi) in qc.iter().enumerate() {
            if !qi.is_zero() {
                let row = i + j;
                if let Some(entry) = mat.get_mut(row).and_then(|r| r.get_mut(j)) {
                    *entry += qi;
                }
            }
        }
    }
    for (row, rval) in rc.iter().enumerate() {
        if row < n_eqs {
            mat[row][n_vars] = rval.clone();
        }
    }

    let sol = gaussian_solve_exact(mat, n_vars)?;
    Some(dense_to_expr(&sol, var))
}

/// Exact Gaussian elimination over `Q` for an overdetermined consistent system `A x = b`.
fn gaussian_solve_exact(mut mat: Vec<Vec<BigRational>>, n_vars: usize) -> Option<Vec<BigRational>> {
    let n_rows = mat.len();
    let mut pivot_row = 0usize;
    let mut pivot_col = vec![None; n_vars];

    for col in 0..n_vars {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let mut found = None;
        for (r, row) in mat.iter().enumerate().skip(pivot_row) {
            if !row[col].is_zero() {
                found = Some(r);
                break;
            }
        }
        let Some(r) = found else {
            continue;
        };
        mat.swap(pivot_row, r);
        let pv = mat[pivot_row][col].clone();
        for slot in mat[pivot_row].iter_mut().take(n_vars + 1).skip(col) {
            *slot = &*slot / &pv;
        }
        for row_idx in 0..n_rows {
            if row_idx == pivot_row {
                continue;
            }
            let factor = mat[row_idx][col].clone();
            if factor.is_zero() {
                continue;
            }
            let pivot_slice: Vec<BigRational> = mat[pivot_row][col..=n_vars].to_vec();
            for (slot, pval) in mat[row_idx]
                .iter_mut()
                .take(n_vars + 1)
                .skip(col)
                .zip(pivot_slice.iter())
            {
                *slot -= &factor * pval;
            }
        }
        pivot_col[col] = Some(pivot_row);
        pivot_row += 1;
    }

    // Consistency check on remaining zero rows
    for row in mat.iter().skip(pivot_row) {
        if !row[n_vars].is_zero() {
            return None;
        }
    }

    let mut sol = vec![BigRational::zero(); n_vars];
    for (col, pr) in pivot_col.into_iter().enumerate() {
        if let Some(r) = pr {
            sol[col] = mat[r][n_vars].clone();
        }
    }
    Some(sol)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::differentiate;
    use std::collections::HashMap;

    fn assert_solves_rde(f: &Expr, g: &Expr, var: &str) {
        let y = solve_risch_de(f, g, var).expect("should solve Risch DE");
        let lhs = Expr::add(differentiate(&y, var), Expr::mul(f.clone(), y.clone()));
        let mut env = HashMap::new();
        for xv in [0.5, 1.2, 2.1] {
            env.insert(var.to_string(), xv);
            let l = lhs.eval(&env).expect("eval lhs");
            let r = g.eval(&env).expect("eval rhs");
            assert!(
                (l - r).abs() < 1e-8 * (1.0 + r.abs()),
                "RDE mismatch at {var}={xv}: lhs={l}, rhs={r}, y={y}"
            );
        }
    }

    #[test]
    fn f_zero_reduces_to_integration() {
        let x = Expr::var("x");
        let g = Expr::var("x");
        let y = solve_risch_de(&Expr::int(0), &g, "x").unwrap();
        assert_eq!(y, Expr::div(Expr::pow(x, Expr::int(2)), Expr::int(2)));
    }

    #[test]
    fn g_zero_yields_zero() {
        let y = solve_risch_de(&Expr::var("a"), &Expr::int(0), "x").unwrap();
        assert_eq!(y, Expr::int(0));
    }

    #[test]
    fn const_f_polynomial_g() {
        let x = Expr::var("x");
        // y' + 2y = 2x^2 + 2x + 1  =>  y = x^2
        let f = Expr::int(2);
        let g = Expr::add(
            Expr::mul(Expr::int(2), Expr::pow(x.clone(), Expr::int(2))),
            Expr::add(Expr::mul(Expr::int(2), x), Expr::int(1)),
        );
        assert_solves_rde(&f, &g, "x");
    }

    #[test]
    fn poly_f_polynomial_g() {
        let x = Expr::var("x");
        // y' + x*y = x^3 + 2x  =>  y = x^2
        let f = x.clone();
        let g = Expr::add(
            Expr::pow(x.clone(), Expr::int(3)),
            Expr::mul(Expr::int(2), x),
        );
        assert_solves_rde(&f, &g, "x");
    }

    #[test]
    fn integrating_factor_log_deriv() {
        let x = Expr::var("x");
        // y' + (1/x)*y = 2  =>  y = x
        let f = Expr::div(Expr::int(1), x);
        let g = Expr::int(2);
        assert_solves_rde(&f, &g, "x");
    }

    #[test]
    fn rational_rhs_with_const_f() {
        let x = Expr::var("x");
        // y = 1/(x^2 + 1), y' + y = (x^2 - 2x + 1)/(x^2 + 1)^2
        // Check simpler: y = 1/x, y' + y = (x - 1)/x^2
        let f = Expr::int(1);
        let g = Expr::div(
            Expr::sub(x.clone(), Expr::int(1)),
            Expr::pow(x, Expr::int(2)),
        );
        assert_solves_rde(&f, &g, "x");
    }
}
