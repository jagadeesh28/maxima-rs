//! Taylor-based limit driver (port of Maxima `src/tlimit.lisp`).
//!
//! Expands `expr` about `point` (substituting `var = 1/t` for `inf` and
//! `var = -1/t` for `minf`) with progressively increasing truncation orders
//! to resolve removable singularities and cancellations. Falls back to the
//! Gruntz MRV engine and general [`super::limit_dir`] when series expansion
//! does not apply.

#[cfg(feature = "assume")]
use crate::assume::Assumptions;
use crate::expr::Expr;
use crate::limit::{LimitDir, fresh_var, is_neg_inf, is_pos_inf, subst_var};
#[cfg(not(feature = "assume"))]
use crate::limit::{limit_at_depth, pole_limit};
use crate::series::series_expand;

/// Compute a two-sided Taylor-based limit (`tlimit(expr, var, point)`).
pub fn tlimit(expr: &Expr, var: &str, point: &Expr) -> Option<Expr> {
    tlimit_dir(expr, var, point, LimitDir::Both)
}

/// Compute a directional Taylor-based limit (`tlimit(expr, var, point, dir)`).
pub fn tlimit_dir(expr: &Expr, var: &str, point: &Expr, dir: LimitDir) -> Option<Expr> {
    #[cfg(feature = "assume")]
    {
        tlimit_dir_with_assumptions(expr, var, point, dir, None)
    }
    #[cfg(not(feature = "assume"))]
    {
        tlimit_core(expr, var, point, dir, 0)
    }
}

/// Compute a directional Taylor-based limit with optional [`Assumptions`].
#[cfg(feature = "assume")]
pub fn tlimit_dir_with_assumptions(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(expr.clone());
    }
    if let Some(res) = tlimit_series_only(expr, var, point, dir, assumptions) {
        return Some(res);
    }
    super::limit_dir_with_assumptions(expr, var, point, dir, assumptions)
}

#[cfg(not(feature = "assume"))]
fn tlimit_core(expr: &Expr, var: &str, point: &Expr, dir: LimitDir, depth: usize) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 8 {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(expr.clone());
    }
    if let Some(res) = tlimit_series_only(expr, var, point, dir) {
        return Some(res);
    }
    limit_at_depth(expr, var, point, dir, depth)
}

fn tlimit_series_only(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    // Handle exp(-t + %i*t) -> 0 and exp(%i*t) -> ind directly before series expansion
    #[cfg(feature = "complex")]
    if (is_pos_inf(point) || is_neg_inf(point))
        && let Some(r) = super::check_complex_exp_inf(expr, var, point, assumptions)
    {
        return Some(r);
    }
    // Check if the expression contains non-analytic functions that series_expand can't expand
    if contains_non_taylor_head(expr, var) {
        return None;
    }
    let orders = [6_i64, 12, 24];
    for order in orders {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let s = if is_pos_inf(point) {
            let t_name = fresh_var(expr, "__tlim_t");
            let sub = subst_var(expr, var, &Expr::div(Expr::int(1), Expr::var(&t_name)));
            series_expand(&sub, &t_name, &Expr::int(0), order)
        } else if is_neg_inf(point) {
            let t_name = fresh_var(expr, "__tlim_t");
            let sub = subst_var(
                expr,
                var,
                &Expr::neg(Expr::div(Expr::int(1), Expr::var(&t_name))),
            );
            series_expand(&sub, &t_name, &Expr::int(0), order)
        } else {
            series_expand(expr, var, point, order)
        };
        let series = s?;
        if series.coeffs.is_empty() {
            // Possibly canceled to truncation order — retry with higher order
            continue;
        }
        let eff_dir = if is_pos_inf(point) || is_neg_inf(point) {
            LimitDir::Plus
        } else {
            dir
        };
        if series.valuation > 0 {
            return Some(Expr::int(0));
        }
        if series.valuation == 0 {
            let c0 = series.coeff_at(0);
            let simped = crate::simp::simp(&c0);
            if !super::is_inf_like(&simped) && !super::is_ind_or_und(&simped) {
                return Some(simped);
            }
            return Some(simped);
        }
        // Negative valuation: pole
        let lead = series.coeff_at(series.valuation);
        #[cfg(feature = "assume")]
        {
            if let Some(p) =
                pole_limit_with_assumptions(&lead, series.valuation, eff_dir, assumptions)
            {
                return Some(p);
            }
        }
        #[cfg(not(feature = "assume"))]
        {
            if let Some(p) = pole_limit(&lead, series.valuation, eff_dir) {
                return Some(p);
            }
        }
        return None;
    }
    Some(Expr::int(0))
}

#[cfg(feature = "assume")]
fn pole_limit_with_assumptions(
    c: &Expr,
    valuation: i64,
    dir: LimitDir,
    assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    if let Some(p) = super::pole_limit(c, valuation, dir) {
        return Some(p);
    }
    let ctx = assumptions?;
    let sgn = match ctx.csign(c) {
        crate::assume::Sign::Pos => 1_i8,
        crate::assume::Sign::Neg => -1_i8,
        _ => return None,
    };
    let even_pole = valuation % 2 == 0;
    match dir {
        LimitDir::Plus => Some(Expr::var(if sgn > 0 { "inf" } else { "minf" })),
        LimitDir::Minus => {
            let eff = if even_pole { sgn } else { -sgn };
            Some(Expr::var(if eff > 0 { "inf" } else { "minf" }))
        }
        LimitDir::Both => {
            if even_pole {
                Some(Expr::var(if sgn > 0 { "inf" } else { "minf" }))
            } else {
                Some(Expr::var("und"))
            }
        }
    }
}

fn contains_non_taylor_head(e: &Expr, var: &str) -> bool {
    if !e.variables().iter().any(|v| v == var) {
        return false;
    }
    match e {
        Expr::Abs(_) | Expr::Atan2(_, _) | Expr::Factorial(_) => true,
        Expr::Call(n, args)
            if matches!(
                n.as_str(),
                "floor"
                    | "ceiling"
                    | "round"
                    | "signum"
                    | "atanh"
                    | "acot"
                    | "erf"
                    | "erfc"
                    | "gamma"
                    | "log_gamma"
                    | "expintegral_ei"
                    | "zeta"
                    | "psi"
            ) || args.iter().any(|a| contains_non_taylor_head(a, var)) =>
        {
            true
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(_, _) => true,
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_non_taylor_head(a, var) || contains_non_taylor_head(b, var)
        }
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a) => contains_non_taylor_head(a, var),
        _ => false,
    }
}
