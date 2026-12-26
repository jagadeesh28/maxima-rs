//! Padé approximants (port of Maxima `src/pade.lisp`).
//!
//! Given a truncated power series $f(t) = \sum_{k=0}^{m+n} c_k t^k + O(t^{m+n+1})$
//! where $t = x - x_0$, computes rational approximant $P(t) / Q(t)$ with
//! $\deg(P) \le m$, $\deg(Q) \le n$, $Q(0) = 1$, and
//! $$P(t) - Q(t) f(t) \equiv 0 \pmod{t^{m+n+1}}.$$

use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use num_traits::Zero;

/// Compute the `[num_deg / den_deg]` Padé approximant of `series`.
///
/// Returns `Some(P/Q)` if a non-defective Padé approximant exists, or `None`
/// if the Toeplitz system is inconsistent/singular or the resulting rational
/// function fails to match the series through degree `num_deg + den_deg`.
pub fn pade(series: &super::Series, num_deg: usize, den_deg: usize) -> Option<Expr> {
    if crate::cancel::is_cancelled() || series.valuation < 0 {
        return None;
    }
    let total = num_deg + den_deg;
    let c = |k: isize| -> Expr {
        if k < 0 {
            Expr::int(0)
        } else {
            series.coeff_at(k as i64)
        }
    };

    // Fast exact rational path when all needed coefficients are `Expr::Const`
    let q_coeffs: Vec<Expr> = if den_deg == 0 {
        Vec::new()
    } else {
        let mut all_rat = true;
        let mut c_rat = Vec::with_capacity(total + 1);
        for k in 0..=total {
            if let Expr::Const(r) = crate::simp::simp(&c(k as isize)) {
                c_rat.push(r);
            } else {
                all_rat = false;
                break;
            }
        }
        if all_rat {
            let mut mat = vec![vec![BigRational::zero(); den_deg]; den_deg];
            let mut rhs = vec![BigRational::zero(); den_deg];
            for i in 0..den_deg {
                let k = (num_deg + 1 + i) as isize;
                rhs[i] = -c_rat[k as usize].clone();
                for (j, slot) in mat[i].iter_mut().enumerate().take(den_deg) {
                    let idx = k - (j as isize + 1);
                    if idx >= 0 {
                        *slot = c_rat[idx as usize].clone();
                    }
                }
            }
            let sol = solve_rat(mat, rhs)?;
            // Verify every equation holds identically (catches defective Padé tables!)
            for i in 0..den_deg {
                let k = (num_deg + 1 + i) as isize;
                let mut lhs = BigRational::zero();
                for (j, qj) in sol.iter().enumerate() {
                    let idx = k - (j as isize + 1);
                    if idx >= 0 {
                        lhs += &c_rat[idx as usize] * qj;
                    }
                }
                if lhs + &c_rat[k as usize] != BigRational::zero() {
                    return None;
                }
            }
            sol.into_iter().map(Expr::constant).collect()
        } else {
            // Symbolic Gaussian elimination fallback
            let mut mat = vec![vec![Expr::int(0); den_deg]; den_deg];
            let mut rhs = vec![Expr::int(0); den_deg];
            for i in 0..den_deg {
                let k = (num_deg + 1 + i) as isize;
                rhs[i] = crate::simp::simp(&Expr::neg(c(k)));
                for (j, slot) in mat[i].iter_mut().enumerate().take(den_deg) {
                    *slot = crate::simp::simp(&c(k - (j as isize + 1)));
                }
            }
            solve_sym(mat, rhs)?
        }
    };

    // Build numerator coefficients p_0..=p_m: p_k = c_k + sum_{j=1..=min(d, k)} c_{k-j} * q_j
    let mut p_coeffs = Vec::with_capacity(num_deg + 1);
    for k in 0..=num_deg {
        let mut pk = c(k as isize);
        for (j, qj) in q_coeffs.iter().enumerate() {
            let idx = k as isize - (j as isize + 1);
            if idx >= 0 {
                pk = Expr::add(pk, Expr::mul(c(idx), qj.clone()));
            }
        }
        p_coeffs.push(crate::simp::simp(&pk));
    }

    // Build P(t) and Q(t) in t = var - center
    let t = if series.center.is_zero() {
        Expr::var(&series.var)
    } else {
        Expr::sub(Expr::var(&series.var), series.center.clone())
    };
    let p_expr = eval_poly(&p_coeffs, &t);
    let mut q_full = Vec::with_capacity(den_deg + 1);
    q_full.push(Expr::int(1));
    q_full.extend(q_coeffs);
    let q_expr = eval_poly(&q_full, &t);

    // Clear rational denominators so `pade(sin(x), 2, 2)` yields `6*x/(x^2+6)` cleanly
    let rat_expr = Expr::div(p_expr, q_expr);
    let simplified = crate::poly::ratsimp(&rat_expr).unwrap_or(rat_expr);

    // Verify P(t)/Q(t) matches `series` up to degree `num_deg + den_deg` (catches common roots / defective cases)
    if let Some(check) =
        super::series_expand(&simplified, &series.var, &series.center, total as i64)
    {
        for k in 0..=(total as i64) {
            let diff = crate::simp::simp(&Expr::sub(check.coeff_at(k), series.coeff_at(k)));
            if !diff.is_zero() {
                return None;
            }
        }
    }
    let _ = Rat::from_int(0);
    Some(crate::simp::simp(&simplified))
}

/// Convenience: expand `expr` about `center` to order `num_deg + den_deg` and compute its Padé approximant.
pub fn pade_expr(
    expr: &Expr,
    var: &str,
    center: &Expr,
    num_deg: usize,
    den_deg: usize,
) -> Option<Expr> {
    let s = super::series_expand(expr, var, center, (num_deg + den_deg) as i64)?;
    pade(&s, num_deg, den_deg)
}

fn eval_poly(coeffs: &[Expr], t: &Expr) -> Expr {
    let mut acc = Expr::int(0);
    for (i, c) in coeffs.iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let term = match i {
            0 => c.clone(),
            1 => Expr::mul(c.clone(), t.clone()),
            _ => Expr::mul(c.clone(), Expr::pow(t.clone(), Expr::int(i as i64))),
        };
        acc = Expr::add(acc, term);
    }
    crate::simp::simp(&acc)
}

fn solve_rat(mut a: Vec<Vec<BigRational>>, mut b: Vec<BigRational>) -> Option<Vec<BigRational>> {
    let n = a.len();
    for col in 0..n {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let mut piv_row = None;
        for (r, row) in a.iter().enumerate().skip(col) {
            if !row[col].is_zero() {
                piv_row = Some(r);
                break;
            }
        }
        let p = piv_row?;
        a.swap(col, p);
        b.swap(col, p);
        let piv = a[col][col].clone();
        for slot in a[col].iter_mut().take(n).skip(col) {
            *slot = &*slot / &piv;
        }
        b[col] = &b[col] / &piv;
        let piv_vals = a[col].clone();
        for (r, ar) in a.iter_mut().enumerate() {
            if r != col && !ar[col].is_zero() {
                let factor = ar[col].clone();
                for (slot, pv) in ar.iter_mut().zip(piv_vals.iter()).take(n).skip(col) {
                    *slot -= &factor * pv;
                }
                let bsub = &factor * &b[col];
                b[r] -= bsub;
            }
        }
    }
    Some(b)
}

fn solve_sym(mut a: Vec<Vec<Expr>>, mut b: Vec<Expr>) -> Option<Vec<Expr>> {
    let n = a.len();
    for col in 0..n {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let mut piv_row = None;
        for (r, row) in a.iter().enumerate().skip(col) {
            if !row[col].is_zero() {
                piv_row = Some(r);
                break;
            }
        }
        let p = piv_row?;
        a.swap(col, p);
        b.swap(col, p);
        let piv = a[col][col].clone();
        for slot in a[col].iter_mut().take(n).skip(col) {
            *slot = crate::simp::simp(&Expr::div(slot.clone(), piv.clone()));
        }
        b[col] = crate::simp::simp(&Expr::div(b[col].clone(), piv));
        let piv_vals = a[col].clone();
        for (r, ar) in a.iter_mut().enumerate() {
            if r != col && !ar[col].is_zero() {
                let factor = ar[col].clone();
                for (slot, pv) in ar.iter_mut().zip(piv_vals.iter()).take(n).skip(col) {
                    let sub = Expr::mul(factor.clone(), pv.clone());
                    *slot = crate::simp::simp(&Expr::sub(slot.clone(), sub));
                }
                let bsub = Expr::mul(factor, b[col].clone());
                b[r] = crate::simp::simp(&Expr::sub(b[r].clone(), bsub));
            }
        }
    }
    Some(b)
}
