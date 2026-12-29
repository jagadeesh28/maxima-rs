//! Asymptotic limits (Phase 27 / Phase 49 / Phase F07).
//!
//! `limit(expr, var, point)` and `limit_dir(expr, var, point, dir)` compute
//! exact symbolic limits via:
//! 1. Infinitesimal/infinite algebra (`zeroa`, `zerob`, `inf`, `minf`, `infinity`, `ind`, `und`).
//! 2. Special-function, step-function (`floor`, `ceiling`, `round`, `signum`), `atan2`,
//!    oscillatory, and assumption-aware parametric limits.
//! 3. Truncated Laurent/Taylor series expansion ([`crate::series`]) and [`tlimit`].
//! 4. Full recursive Gruntz MRV asymptotic reduction ([`mrv`]) for nested `exp`/`ln`/power towers.
//! 5. L'Hôpital's rule ([`crate::diff::differentiate`]) for `0/0` and `inf/inf` forms.
//!
//! Unsound numeric convergence guessing is removed per ADR-0012.

pub mod mrv;
pub mod tlimit;
pub mod zero;

pub use mrv::gruntz;
pub use tlimit::{tlimit, tlimit_dir};

use crate::diff::differentiate;
use crate::expr::Expr;
use crate::rational::Rat;
use crate::series::series_expand;
use num_traits::ToPrimitive;
use std::collections::HashMap;

/// Direction of approach for a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitDir {
    /// Two-sided limit.
    Both,
    /// Right-hand limit (`x -> point+`).
    Plus,
    /// Left-hand limit (`x -> point-`).
    Minus,
}

pub(super) fn is_pos_inf(point: &Expr) -> bool {
    matches!(point, Expr::Var(n) if n.as_str() == "inf")
}

pub(super) fn is_neg_inf(point: &Expr) -> bool {
    matches!(point, Expr::Var(n) if n.as_str() == "minf")
        || matches!(point, Expr::Neg(inner) if is_pos_inf(inner))
}

pub(super) fn is_inf_like(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "inf" || n == "minf" || n == "infinity")
}

pub(super) fn is_ind_or_und(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "und" || n == "ind")
}

fn is_zero_infinitesimal(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "zeroa" || n == "zerob")
}

fn is_zero_or_infinitesimal(e: &Expr) -> bool {
    e.is_zero() || is_zero_infinitesimal(e)
}

#[cfg(feature = "complex")]
fn extract_neg_one_plus_imag_var(inner: &Expr, var: &str) -> Option<f64> {
    let is_neg_one = |e: &Expr| -> bool {
        match e {
            Expr::Const(r) => *r == Rat::from_int(-1),
            Expr::Neg(x) => x.is_one(),
            _ => false,
        }
    };
    let imag_var_coeff = |e: &Expr| -> Option<f64> {
        let mut cur = e;
        let mut sign = 1.0_f64;
        while let Expr::Neg(inner_neg) = cur {
            sign = -sign;
            cur = inner_neg;
        }
        let Expr::Mul(a, b) = cur else {
            return None;
        };
        let (has_i_side, other) = if matches!(a.as_ref(), Expr::I) {
            (true, b.as_ref())
        } else if matches!(b.as_ref(), Expr::I) {
            (true, a.as_ref())
        } else {
            (false, a.as_ref())
        };
        if has_i_side {
            if matches!(other, Expr::Var(v) if v == var) {
                return Some(sign);
            }
            if let Expr::Mul(c1, c2) = other {
                let empty = HashMap::new();
                if matches!(c1.as_ref(), Expr::Var(v) if v == var) {
                    return c2.eval(&empty).map(|c| sign * c);
                }
                if matches!(c2.as_ref(), Expr::Var(v) if v == var) {
                    return c1.eval(&empty).map(|c| sign * c);
                }
            }
        }
        None
    };
    match inner {
        Expr::Add(a, b) => {
            if is_neg_one(a) {
                imag_var_coeff(b)
            } else if is_neg_one(b) {
                imag_var_coeff(a)
            } else {
                None
            }
        }
        Expr::Sub(a, b) if b.is_one() => imag_var_coeff(a),
        _ => None,
    }
}

/// Evaluate a one-argument limit over infinitesimal/infinite symbols.
///
/// Mirrors Maxima `src/limit.lisp` (`infsimp` / `limit-expr`).
pub fn limit_expr_only(expr: &Expr) -> Option<Expr> {
    match expr {
        Expr::Var(n) if matches!(n.as_str(), "zeroa" | "zerob") => Some(Expr::int(0)),
        Expr::Var(n) if matches!(n.as_str(), "inf" | "minf" | "infinity" | "ind" | "und") => {
            Some(expr.clone())
        }
        Expr::Neg(a) => match a.as_ref() {
            Expr::Var(n) if n == "inf" => Some(Expr::var("minf")),
            Expr::Var(n) if n == "minf" => Some(Expr::var("inf")),
            Expr::Var(n) if n == "infinity" => Some(Expr::var("infinity")),
            Expr::Var(n) if n == "ind" => Some(Expr::var("ind")),
            Expr::Var(n) if n == "und" => Some(Expr::var("und")),
            Expr::Var(n) if n == "zeroa" || n == "zerob" => Some(Expr::int(0)),
            _ => None,
        },
        Expr::Abs(inner) => match inner.as_ref() {
            Expr::Var(n) if matches!(n.as_str(), "inf" | "minf" | "infinity") => {
                Some(Expr::var("inf"))
            }
            Expr::Var(n) if n == "zeroa" || n == "zerob" => Some(Expr::int(0)),
            _ => None,
        },
        Expr::Div(a, b) => {
            if is_zero_or_infinitesimal(b) {
                if is_zero_or_infinitesimal(a) {
                    return Some(Expr::var("und"));
                }
                if a.is_one() && matches!(b.as_ref(), Expr::Var(n) if n == "zeroa") {
                    return Some(Expr::var("inf"));
                }
                if a.is_one() && matches!(b.as_ref(), Expr::Var(n) if n == "zerob") {
                    return Some(Expr::var("minf"));
                }
                if b.is_zero() {
                    return Some(Expr::var("infinity"));
                }
            }
            if is_inf_like(a) && is_inf_like(b) {
                return Some(Expr::var("und"));
            }
            if is_inf_like(b) && !is_inf_like(a) && !is_ind_or_und(a) {
                return Some(Expr::int(0));
            }
            None
        }
        Expr::Mul(a, b) => {
            if (is_zero_or_infinitesimal(a) && is_inf_like(b))
                || (is_inf_like(a) && is_zero_or_infinitesimal(b))
            {
                return Some(Expr::var("und"));
            }
            if (is_zero_infinitesimal(a) && is_zero_infinitesimal(b))
                || (a.is_zero() && !is_inf_like(b) && !is_ind_or_und(b))
                || (b.is_zero() && !is_inf_like(a) && !is_ind_or_und(a))
            {
                return Some(Expr::int(0));
            }
            if is_inf_like(a) && is_inf_like(b) {
                return match (a.as_ref(), b.as_ref()) {
                    (Expr::Var(x), Expr::Var(y)) if x == y && x != "infinity" => {
                        Some(Expr::var("inf"))
                    }
                    (Expr::Var(x), Expr::Var(y))
                        if (x == "inf" && y == "minf") || (x == "minf" && y == "inf") =>
                    {
                        Some(Expr::var("minf"))
                    }
                    _ => Some(Expr::var("infinity")),
                };
            }
            if (matches!(a.as_ref(), Expr::Var(n) if n == "und"))
                || (matches!(b.as_ref(), Expr::Var(n) if n == "und"))
            {
                return Some(Expr::var("und"));
            }
            None
        }
        Expr::Pow(a, b) => {
            if (is_zero_or_infinitesimal(a) && is_zero_or_infinitesimal(b))
                || (is_inf_like(a) && is_zero_or_infinitesimal(b))
                || (a.is_one() && is_inf_like(b))
            {
                return Some(Expr::var("und"));
            }
            if is_zero_infinitesimal(a) && is_pos_inf(b) {
                return Some(Expr::int(0));
            }
            if matches!(a.as_ref(), Expr::Var(n) if n == "zeroa") && is_neg_inf(b) {
                return Some(Expr::var("inf"));
            }
            if is_pos_inf(a) && is_pos_inf(b) {
                return Some(Expr::var("inf"));
            }
            if is_pos_inf(a) && is_neg_inf(b) {
                return Some(Expr::int(0));
            }
            let empty = HashMap::new();
            if is_pos_inf(b)
                && let Some(av) = a.eval(&empty)
            {
                if av.abs() < 1.0 {
                    return Some(Expr::int(0));
                }
                if (av - 1.0).abs() < 1e-15 {
                    return Some(Expr::var("und"));
                }
                if (av + 1.0).abs() < 1e-15 {
                    return Some(Expr::var("ind"));
                }
                if av > 1.0 {
                    return Some(Expr::var("inf"));
                }
                if av < -1.0 {
                    return Some(Expr::var("infinity"));
                }
            }
            None
        }
        Expr::Sub(a, b) => {
            if (is_pos_inf(a) && is_pos_inf(b)) || (is_neg_inf(a) && is_neg_inf(b)) {
                return Some(Expr::var("und"));
            }
            if let Some(la) = limit_expr_only(a)
                && let Some(lb) = limit_expr_only(b)
                && !is_inf_like(&la)
                && !is_inf_like(&lb)
                && !is_ind_or_und(&la)
                && !is_ind_or_und(&lb)
            {
                return Some(crate::simp::simp(&Expr::sub(la, lb)));
            }
            if let Some(lb) = limit_expr_only(b)
                && !is_inf_like(&lb)
                && !is_ind_or_und(&lb)
                && !is_inf_like(a)
                && !is_ind_or_und(a)
            {
                return Some(crate::simp::simp(&Expr::sub((**a).clone(), lb)));
            }
            if is_pos_inf(a) && !is_inf_like(b) {
                return Some(Expr::var("inf"));
            }
            if is_neg_inf(a) && !is_inf_like(b) {
                return Some(Expr::var("minf"));
            }
            None
        }
        Expr::Add(a, b) => {
            if (is_pos_inf(a) && is_neg_inf(b)) || (is_neg_inf(a) && is_pos_inf(b)) {
                return Some(Expr::var("und"));
            }
            if let Some(la) = limit_expr_only(a)
                && let Some(lb) = limit_expr_only(b)
                && !is_inf_like(&la)
                && !is_inf_like(&lb)
                && !is_ind_or_und(&la)
                && !is_ind_or_und(&lb)
            {
                return Some(crate::simp::simp(&Expr::add(la, lb)));
            }
            if let Some(lb) = limit_expr_only(b)
                && lb.is_zero()
                && !is_inf_like(a)
                && !is_ind_or_und(a)
            {
                return Some(crate::simp::simp(a));
            }
            if let Some(la) = limit_expr_only(a)
                && la.is_zero()
                && !is_inf_like(b)
                && !is_ind_or_und(b)
            {
                return Some(crate::simp::simp(b));
            }
            if (is_pos_inf(a) && !is_inf_like(b)) || (is_pos_inf(b) && !is_inf_like(a)) {
                return Some(Expr::var("inf"));
            }
            if (is_neg_inf(a) && !is_inf_like(b)) || (is_neg_inf(b) && !is_inf_like(a)) {
                return Some(Expr::var("minf"));
            }
            None
        }
        Expr::Exp(a) => {
            if is_pos_inf(a) {
                Some(Expr::var("inf"))
            } else if is_neg_inf(a) {
                Some(Expr::int(0))
            } else {
                None
            }
        }
        Expr::Ln(a) => {
            if is_pos_inf(a) {
                Some(Expr::var("inf"))
            } else if matches!(a.as_ref(), Expr::Var(n) if n == "zeroa") {
                Some(Expr::var("minf"))
            } else if a.is_zero() || matches!(a.as_ref(), Expr::Var(n) if n == "zerob") {
                Some(Expr::var("infinity"))
            } else {
                None
            }
        }
        Expr::Atan(a) => {
            if is_pos_inf(a) {
                Some(Expr::div(Expr::pi(), Expr::int(2)))
            } else if is_neg_inf(a) {
                Some(Expr::neg(Expr::div(Expr::pi(), Expr::int(2))))
            } else {
                None
            }
        }
        Expr::Tanh(a) => {
            if is_pos_inf(a) {
                Some(Expr::int(1))
            } else if is_neg_inf(a) {
                Some(Expr::int(-1))
            } else {
                None
            }
        }
        Expr::Sinh(a) => {
            if is_pos_inf(a) {
                Some(Expr::var("inf"))
            } else if is_neg_inf(a) {
                Some(Expr::var("minf"))
            } else {
                None
            }
        }
        Expr::Cosh(a) => {
            if is_pos_inf(a) || is_neg_inf(a) {
                Some(Expr::var("inf"))
            } else {
                None
            }
        }
        Expr::Sqrt(a) => {
            if is_pos_inf(a) {
                Some(Expr::var("inf"))
            } else if is_neg_inf(a) || matches!(a.as_ref(), Expr::Var(n) if n == "infinity") {
                Some(Expr::var("infinity"))
            } else {
                None
            }
        }
        Expr::Sin(a) | Expr::Cos(a) if is_inf_like(a) => Some(Expr::var("ind")),
        Expr::Call(n, args) if args.len() == 1 => match n.as_str() {
            "erf" if is_pos_inf(&args[0]) => Some(Expr::int(1)),
            "erf" if is_neg_inf(&args[0]) => Some(Expr::int(-1)),
            "erfc" if is_pos_inf(&args[0]) => Some(Expr::int(0)),
            "erfc" if is_neg_inf(&args[0]) => Some(Expr::int(2)),
            "coth" if is_pos_inf(&args[0]) => Some(Expr::int(1)),
            "coth" if is_neg_inf(&args[0]) => Some(Expr::int(-1)),
            _ => None,
        },
        _ => None,
    }
}

/// Generate a fresh variable name not occurring in `expr`.
pub(super) fn fresh_var(expr: &Expr, prefix: &str) -> String {
    let vars = expr.variables();
    for i in 0..10_000 {
        let cand = format!("{prefix}_{i}");
        if !vars.contains(&cand) {
            return cand;
        }
    }
    format!("{prefix}_fallback")
}

/// Replace every occurrence of variable `name` with `r`.
pub(super) fn subst_var(e: &Expr, name: &str, r: &Expr) -> Expr {
    if let Expr::Var(n) = e
        && n.as_str() == name
    {
        return r.clone();
    }
    match e {
        Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E => e.clone(),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => e.clone(),
        #[cfg(feature = "complex")]
        Expr::I => e.clone(),
        Expr::Add(a, b) => Expr::add(subst_var(a, name, r), subst_var(b, name, r)),
        Expr::Sub(a, b) => Expr::sub(subst_var(a, name, r), subst_var(b, name, r)),
        Expr::Mul(a, b) => Expr::mul(subst_var(a, name, r), subst_var(b, name, r)),
        Expr::Div(a, b) => Expr::div(subst_var(a, name, r), subst_var(b, name, r)),
        Expr::Pow(a, b) => Expr::pow(subst_var(a, name, r), subst_var(b, name, r)),
        Expr::Neg(a) => Expr::neg(subst_var(a, name, r)),
        Expr::Sin(a) => Expr::sin(subst_var(a, name, r)),
        Expr::Cos(a) => Expr::cos(subst_var(a, name, r)),
        Expr::Tan(a) => Expr::tan(subst_var(a, name, r)),
        Expr::Exp(a) => Expr::exp(subst_var(a, name, r)),
        Expr::Ln(a) => Expr::ln(subst_var(a, name, r)),
        Expr::Sqrt(a) => Expr::sqrt(subst_var(a, name, r)),
        Expr::Sinh(a) => Expr::sinh(subst_var(a, name, r)),
        Expr::Cosh(a) => Expr::cosh(subst_var(a, name, r)),
        Expr::Tanh(a) => Expr::tanh(subst_var(a, name, r)),
        Expr::Asin(a) => Expr::asin(subst_var(a, name, r)),
        Expr::Acos(a) => Expr::acos(subst_var(a, name, r)),
        Expr::Atan(a) => Expr::atan(subst_var(a, name, r)),
        Expr::Abs(a) => Expr::abs(subst_var(a, name, r)),
        Expr::Atan2(y, x) => Expr::atan2(subst_var(y, name, r), subst_var(x, name, r)),
        Expr::Factorial(a) => Expr::factorial(subst_var(a, name, r)),
        Expr::Tensor(n, idx) => Expr::Tensor(n.clone(), idx.clone()),
        Expr::Derivative(a, b) => Expr::derivative(subst_var(a, name, r), subst_var(b, name, r)),
        Expr::Integral(a, b) => Expr::integral(subst_var(a, name, r), subst_var(b, name, r)),
        Expr::Sum(a, b, c, d) => Expr::sum(
            subst_var(a, name, r),
            subst_var(b, name, r),
            subst_var(c, name, r),
            subst_var(d, name, r),
        ),
        Expr::Matrix(m) => Expr::matrix(
            m.iter()
                .map(|row| row.iter().map(|x| subst_var(x, name, r)).collect())
                .collect(),
        ),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            Expr::SpecialFn(*kind, args.iter().map(|x| subst_var(x, name, r)).collect())
        }
        Expr::Call(cname, args) => Expr::Call(
            cname.clone(),
            args.iter().map(|x| subst_var(x, name, r)).collect(),
        ),
    }
}

#[cfg(feature = "assume")]
use crate::assume::{Assumptions, Comparison, Fact, Sign};

/// Compute the two-sided limit of `expr` as `var` approaches `point`.
pub fn limit(expr: &Expr, var: &str, point: &Expr) -> Option<Expr> {
    limit_dir(expr, var, point, LimitDir::Both)
}

/// Compute a directional (`Both`, `Plus`, `Minus`) limit of `expr` as `var` approaches `point`.
pub fn limit_dir(expr: &Expr, var: &str, point: &Expr, dir: LimitDir) -> Option<Expr> {
    #[cfg(feature = "assume")]
    {
        limit_dir_with_assumptions(expr, var, point, dir, None)
    }
    #[cfg(not(feature = "assume"))]
    {
        limit_at_depth(expr, var, point, dir, 0).map(normalize_limit_result)
    }
}

fn normalize_limit_result(res: Expr) -> Expr {
    match res {
        Expr::Exp(inner) if inner.is_one() => Expr::e(),
        other => other,
    }
}

/// Compute limit with optional [`Assumptions`] context.
#[cfg(feature = "assume")]
pub fn limit_with_assumptions(
    expr: &Expr,
    var: &str,
    point: &Expr,
    assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    limit_dir_with_assumptions(expr, var, point, LimitDir::Both, assumptions)
}

/// Replace any free variable assumed `equal(v, 0)` with `0`.
#[cfg(feature = "assume")]
fn apply_zero_assumptions(expr: &Expr, var: &str, assumptions: Option<&Assumptions>) -> Expr {
    let Some(ctx) = assumptions else {
        return expr.clone();
    };
    let mut out = expr.clone();
    for fact in ctx.facts() {
        if let Fact::Rel(lhs, Comparison::Equal, rhs) = fact
            && rhs.is_zero()
            && let Expr::Var(name) = lhs
            && name != var
        {
            out = subst_var(&out, name, &Expr::int(0));
        } else if let Fact::Rel(lhs, Comparison::Equal, rhs) = fact
            && lhs.is_zero()
            && let Expr::Var(name) = rhs
            && name != var
        {
            out = subst_var(&out, name, &Expr::int(0));
        }
    }
    crate::simp::simp(&out)
}

/// Compute directional limit with optional [`Assumptions`] context.
#[cfg(feature = "assume")]
pub fn limit_dir_with_assumptions(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let expr = apply_zero_assumptions(expr, var, assumptions);
    if !expr.variables().iter().any(|v| v == var) {
        return Some(crate::simp::simp(&expr));
    }
    if expr.is_zero() {
        return Some(Expr::int(0));
    }
    // Monomial power with assumptions as point -> inf
    if let Expr::Pow(base, exp) = &expr
        && matches!(base.as_ref(), Expr::Var(v) if v == var)
        && is_pos_inf(point)
        && !exp.variables().contains(&var.to_string())
        && let Some(ctx) = assumptions
    {
        match ctx.csign(exp) {
            Sign::Pos => return Some(Expr::var("inf")),
            Sign::Neg => return Some(Expr::int(0)),
            Sign::Zero => return Some(Expr::int(1)),
            _ => {}
        }
    }
    // Special/step/atan2/oscillatory/complex-exp checks with assumptions
    if let Some(res) = limit_special_rules(&expr, var, point, dir, assumptions, 0) {
        return Some(normalize_limit_result(res));
    }
    if let Some(res) = limit_at_depth_ctx(&expr, var, point, dir, 0, assumptions) {
        return Some(normalize_limit_result(res));
    }
    None
}

pub(super) fn limit_at_depth(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    depth: usize,
) -> Option<Expr> {
    #[cfg(feature = "assume")]
    {
        limit_at_depth_ctx(expr, var, point, dir, depth, None)
    }
    #[cfg(not(feature = "assume"))]
    {
        limit_at_depth_impl(expr, var, point, dir, depth)
    }
}

#[cfg(feature = "complex")]
pub(super) fn check_complex_exp_inf(
    expr: &Expr,
    var: &str,
    point: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    let Expr::Exp(arg) = expr else {
        return None;
    };
    let (re, im) = split_real_imag(arg);
    if !im.variables().iter().any(|v| v == var) {
        return None;
    }
    if re.is_zero() {
        return Some(Expr::var("ind"));
    }
    let lre = if re.variables().iter().any(|v| v == var) {
        #[cfg(feature = "assume")]
        {
            limit_at_depth_ctx(&re, var, point, LimitDir::Both, 1, assumptions)?
        }
        #[cfg(not(feature = "assume"))]
        {
            limit_at_depth(&re, var, point, LimitDir::Both, 1)?
        }
    } else {
        re
    };
    if matches!(&lre, Expr::Var(n) if n == "minf") {
        Some(Expr::int(0))
    } else if matches!(&lre, Expr::Var(n) if n == "inf") {
        Some(Expr::var("infinity"))
    } else {
        Some(Expr::var("ind"))
    }
}

#[cfg(feature = "complex")]
fn split_real_imag(e: &Expr) -> (Expr, Expr) {
    let re = crate::complex::realpart(e);
    let im = crate::complex::imagpart(e);
    (crate::simp::simp(&re), crate::simp::simp(&im))
}

fn limit_special_rules(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
    depth: usize,
) -> Option<Expr> {
    if depth > 10 || crate::cancel::is_cancelled() {
        return None;
    }
    // 0. Negation: `limit(-f, ...) = -limit(f, ...)` (inf <-> minf, infinity/ind/und stay)
    if let Expr::Neg(inner) = expr
        && let Some(li) = limit_special_rules(
            inner,
            var,
            point,
            dir,
            #[cfg(feature = "assume")]
            assumptions,
            depth + 1,
        )
        .or_else(|| {
            limit_at_depth_opt(
                inner,
                var,
                point,
                dir,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )
        })
    {
        return Some(neg_limit_val(li));
    }

    // 0b. Rewrite `abs(u)` using directional approach sign when `u -> 0±` or non-zero
    if matches!(dir, LimitDir::Plus | LimitDir::Minus)
        && contains_abs(expr, var)
        && let Some(rw) = rewrite_abs_for_dir(
            expr,
            var,
            point,
            dir,
            #[cfg(feature = "assume")]
            assumptions,
        )
        && rw != *expr
    {
        let rw_s = crate::simp::simp(&rw);
        if let Some(res) = limit_at_depth_opt(
            &rw_s,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        ) {
            return Some(res);
        }
    }

    // 1. Complex exponential at infinity: exp(-t + %i*t) -> 0, exp(%i*t) -> ind
    #[cfg(feature = "complex")]
    if (is_pos_inf(point) || is_neg_inf(point))
        && let Some(r) = check_complex_exp_inf(
            expr,
            var,
            point,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        return Some(r);
    }

    // 1b. Classic `f(u) / u` removable singularities when `u -> 0` (even for non-analytic `u = sqrt(x)`)
    if let Expr::Div(num, den) = expr {
        let classic = |n: &Expr, d: &Expr| -> Option<Expr> {
            match n {
                Expr::Sin(u)
                | Expr::Tan(u)
                | Expr::Atan(u)
                | Expr::Sinh(u)
                | Expr::Tanh(u)
                | Expr::Asin(u)
                    if **u == *d =>
                {
                    let lu = limit_at_depth_opt(
                        d,
                        var,
                        point,
                        dir,
                        depth + 1,
                        #[cfg(feature = "assume")]
                        assumptions,
                    )?;
                    if lu.is_zero() {
                        return Some(Expr::int(1));
                    }
                }
                Expr::Ln(arg) => {
                    let u = crate::simp::simp(&Expr::sub((**arg).clone(), Expr::int(1)));
                    if u == crate::simp::simp(d) {
                        let lu = limit_at_depth_opt(
                            d,
                            var,
                            point,
                            dir,
                            depth + 1,
                            #[cfg(feature = "assume")]
                            assumptions,
                        )?;
                        if lu.is_zero() {
                            return Some(Expr::int(1));
                        }
                    }
                }
                _ => {}
            }
            None
        };
        if let Some(r) = classic(num, den) {
            return Some(r);
        }
    }

    // 2. Numeric base exponential ratios: a^n / b^n, (-2/3)^x, (-1)^n, (a^x + b^x)^(1/x)
    if (is_pos_inf(point) || is_neg_inf(point))
        && let Some(r) = limit_exp_base_patterns(
            expr,
            var,
            point,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        return Some(r);
    }

    // 3. Directional `(a^(1/x) + b^(1/x))^x` as x -> 0±
    if point.is_zero()
        && let Expr::Pow(base, exp) = expr
        && matches!(exp.as_ref(), Expr::Var(v) if v == var)
        && let Some(bases) = collect_inv_var_exp_sum(base, var)
        && !bases.is_empty()
    {
        let mut vals = Vec::with_capacity(bases.len());
        let empty = HashMap::new();
        for b in &bases {
            vals.push(b.eval(&empty)?);
        }
        let max_idx = vals
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)?;
        let min_idx = vals
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)?;
        return match dir {
            LimitDir::Plus => Some(bases[max_idx].clone()),
            LimitDir::Minus => Some(bases[min_idx].clone()),
            LimitDir::Both => {
                if vals[max_idx] == vals[min_idx] {
                    Some(bases[max_idx].clone())
                } else {
                    Some(Expr::var("ind"))
                }
            }
        };
    }

    // 4. `n!^(1/n)/n -> 1/e`, `gamma(n+1)^(1/n)/n -> 1/e`, `gamma(z+a)/gamma(z)*exp(-a*ln(z)) -> 1`,
    //    `n^n / (n^n + (n-1)^n) -> e/(e+1)`, `n^(n-1) / (n^n + (n-1)^n) -> 0`
    if is_pos_inf(point)
        && let Some(r) = limit_stirling_patterns(expr, var)
    {
        return Some(r);
    }

    // 5. `abs(...)` (including two-sided check when `inner -> ±inf`)
    if let Expr::Abs(inner) = expr {
        if let Some(li) = limit_at_depth_opt(
            inner,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        ) {
            if is_inf_like(&li) {
                return Some(Expr::var("inf"));
            }
            if matches!(&li, Expr::Var(n) if n == "ind") {
                return Some(Expr::var("ind"));
            }
            if matches!(&li, Expr::Var(n) if n == "und") {
                return Some(Expr::var("und"));
            }
            return Some(crate::simp::simp(&Expr::abs(li)));
        }
        if dir == LimitDir::Both {
            let lp = limit_at_depth_opt(
                inner,
                var,
                point,
                LimitDir::Plus,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            );
            let lm = limit_at_depth_opt(
                inner,
                var,
                point,
                LimitDir::Minus,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            );
            if matches!(lp, Some(ref v) if is_inf_like(v))
                || matches!(lm, Some(ref v) if is_inf_like(v))
            {
                return Some(Expr::var("inf"));
            }
        }
    }

    // 6. `signum`, `floor`, `ceiling`, `round`
    if let Expr::Call(name, args) = expr
        && args.len() == 1
    {
        let arg = &args[0];
        match name.as_str() {
            "factorial" => {
                if let Some((val, sgn_d)) = approach_value_and_sign(
                    arg,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&val) {
                        return Some(Expr::var("inf"));
                    }
                    if let Expr::Const(r) = &val
                        && num_traits::One::is_one(r.denom())
                        && let Some(k) = r.numer().to_i64()
                    {
                        if k >= 0 {
                            let f: i64 = (1..=k).product();
                            return Some(Expr::int(f));
                        }
                        let m = (-k - 1) as usize;
                        let res_sign = if m.is_multiple_of(2) { 1_i8 } else { -1_i8 };
                        return match dir {
                            LimitDir::Plus | LimitDir::Minus => {
                                Some(Expr::var(if res_sign * sgn_d > 0 { "inf" } else { "minf" }))
                            }
                            LimitDir::Both => Some(Expr::var("infinity")),
                        };
                    }
                }
            }
            "unit_step" | "hstep" => {
                // Handle hstep(1/x) at x = 0: approaches +inf from right (1) and -inf from left (0)
                if let Expr::Div(num, den) = arg
                    && num.is_one()
                    && matches!(den.as_ref(), Expr::Var(v) if v == var)
                    && point.is_zero()
                {
                    return match dir {
                        LimitDir::Plus => Some(Expr::int(1)),
                        LimitDir::Minus => Some(Expr::int(0)),
                        LimitDir::Both => Some(Expr::var("ind")),
                    };
                }
                if let Some((val, sgn_d)) = approach_value_and_sign(
                    arg,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if val.is_zero() {
                        return match dir {
                            LimitDir::Plus => Some(Expr::int(if sgn_d >= 0 { 1 } else { 0 })),
                            LimitDir::Minus => Some(Expr::int(if sgn_d > 0 { 1 } else { 0 })),
                            LimitDir::Both => Some(Expr::var("ind")),
                        };
                    }
                    if is_pos_inf(&val) {
                        return Some(Expr::int(1));
                    }
                    if is_neg_inf(&val) {
                        return Some(Expr::int(0));
                    }
                    let s = expr_sign_opt(
                        &val,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    if s > 0 {
                        return Some(Expr::int(1));
                    }
                    if s < 0 {
                        return Some(Expr::int(0));
                    }
                }
            }
            "signum" => {
                if let Some((val, sign_delta)) = approach_value_and_sign(
                    arg,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if val.is_zero() {
                        return match dir {
                            LimitDir::Plus => Some(Expr::int(i64::from(sign_delta.max(-1)))),
                            LimitDir::Minus => Some(Expr::int(i64::from(sign_delta.max(-1)))),
                            LimitDir::Both => Some(Expr::var("ind")),
                        };
                    }
                    let s = expr_sign_opt(
                        &val,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    if s != 0 {
                        return Some(Expr::int(s as i64));
                    }
                }
            }
            "floor" | "ceiling" | "round" => {
                if let Some((val, sgn_delta)) = approach_value_and_sign(
                    arg,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if let Expr::Const(r) = &val {
                        let is_int = num_traits::One::is_one(r.denom());
                        if name == "floor" {
                            if !is_int {
                                return Some(Expr::Const(r.floor()));
                            }
                            let k = r.numer().to_i64()?;
                            return match dir {
                                LimitDir::Plus => {
                                    Some(Expr::int(if sgn_delta >= 0 { k } else { k - 1 }))
                                }
                                LimitDir::Minus => {
                                    Some(Expr::int(if sgn_delta > 0 { k } else { k - 1 }))
                                }
                                LimitDir::Both => {
                                    let sp = approach_side_sign(arg, var, point, LimitDir::Plus);
                                    let sm = approach_side_sign(arg, var, point, LimitDir::Minus);
                                    if sp == sm && sp != 0 {
                                        Some(Expr::int(if sp > 0 { k } else { k - 1 }))
                                    } else {
                                        Some(Expr::var("ind"))
                                    }
                                }
                            };
                        } else if name == "ceiling" {
                            if !is_int {
                                return Some(Expr::Const(r.ceil()));
                            }
                            let k = r.numer().to_i64()?;
                            return match dir {
                                LimitDir::Plus => {
                                    Some(Expr::int(if sgn_delta > 0 { k + 1 } else { k }))
                                }
                                LimitDir::Minus => {
                                    Some(Expr::int(if sgn_delta >= 0 { k + 1 } else { k }))
                                }
                                LimitDir::Both => {
                                    let sp = approach_side_sign(arg, var, point, LimitDir::Plus);
                                    let sm = approach_side_sign(arg, var, point, LimitDir::Minus);
                                    if sp == sm && sp != 0 {
                                        Some(Expr::int(if sp > 0 { k + 1 } else { k }))
                                    } else {
                                        Some(Expr::var("ind"))
                                    }
                                }
                            };
                        } else {
                            let doubled = r * Rat::from_int(2);
                            let is_half = num_traits::One::is_one(doubled.denom())
                                && (doubled
                                    .numer()
                                    .to_i64()
                                    .map(|n| n.rem_euclid(2) == 1)
                                    .unwrap_or(false));
                            if !is_half {
                                let f = r.to_f64()?;
                                return Some(Expr::int(f.round_ties_even() as i64));
                            }
                            let lo = r.floor().numer().to_i64()?;
                            return match dir {
                                LimitDir::Plus | LimitDir::Minus => {
                                    Some(Expr::int(if sgn_delta > 0 { lo + 1 } else { lo }))
                                }
                                LimitDir::Both => Some(Expr::var("ind")),
                            };
                        }
                    }
                    // Non-rational continuous value (e.g. `floor(atan(1)) = 0`)
                    let empty = HashMap::new();
                    if let Some(f) = val.eval(&empty)
                        && f.is_finite()
                    {
                        if name == "floor" && (f - f.round()).abs() > 1e-9 {
                            return Some(Expr::int(f.floor() as i64));
                        }
                        if name == "ceiling" && (f - f.round()).abs() > 1e-9 {
                            return Some(Expr::int(f.ceil() as i64));
                        }
                        if name == "round" && (f - (f.floor() + 0.5)).abs() > 1e-9 {
                            return Some(Expr::int(f.round_ties_even() as i64));
                        }
                    }
                }
            }
            "atanh" => {
                if let Some((val, _)) = approach_value_and_sign(
                    arg,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if val.is_one() {
                        return match dir {
                            LimitDir::Minus => Some(Expr::var("inf")),
                            _ => Some(Expr::var("infinity")),
                        };
                    }
                    if matches!(&val, Expr::Const(r) if *r == Rat::from_int(-1)) {
                        return match dir {
                            LimitDir::Plus => Some(Expr::var("minf")),
                            _ => Some(Expr::var("infinity")),
                        };
                    }
                }
            }
            "acot" => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) && (is_pos_inf(&la) || is_neg_inf(&la))
                {
                    return Some(Expr::int(0));
                }
            }
            "erf" => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::int(1));
                    }
                    if is_neg_inf(&la) {
                        return Some(Expr::int(-1));
                    }
                    if !is_ind_or_und(&la) && !is_inf_like(&la) {
                        return Some(crate::simp::simp(&Expr::Call("erf".into(), vec![la])));
                    }
                }
            }
            "erfc" => {
                #[cfg(feature = "complex")]
                if is_pos_inf(point) || is_neg_inf(point) {
                    let (re, _) = split_real_imag(arg);
                    if re.variables().iter().any(|v| v == var)
                        && let Some(lre) = limit_at_depth_opt(
                            &re,
                            var,
                            point,
                            dir,
                            depth + 1,
                            #[cfg(feature = "assume")]
                            assumptions,
                        )
                    {
                        if is_pos_inf(&lre) {
                            return Some(Expr::int(0));
                        }
                        if is_neg_inf(&lre) {
                            return Some(Expr::int(2));
                        }
                    }
                }
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::int(0));
                    }
                    if is_neg_inf(&la) {
                        return Some(Expr::int(2));
                    }
                }
            }
            "coth" => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::int(1));
                    }
                    if is_neg_inf(&la) {
                        return Some(Expr::int(-1));
                    }
                }
            }
            "gamma" => {
                if let Some((val, sgn_d)) = approach_value_and_sign(
                    arg,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&val) {
                        return Some(Expr::var("inf"));
                    }
                    if let Expr::Const(r) = &val
                        && num_traits::One::is_one(r.denom())
                        && let Some(k) = r.numer().to_i64()
                    {
                        if k > 0 {
                            let fact: i64 = (1..k).product();
                            return Some(Expr::int(fact));
                        }
                        // Pole at non-positive integer k = -m
                        let m = (-k) as usize;
                        let res_sign = if m.is_multiple_of(2) { 1_i8 } else { -1_i8 };
                        return match dir {
                            LimitDir::Plus => {
                                Some(Expr::var(if res_sign * sgn_d > 0 { "inf" } else { "minf" }))
                            }
                            LimitDir::Minus => {
                                Some(Expr::var(if res_sign * sgn_d > 0 { "inf" } else { "minf" }))
                            }
                            LimitDir::Both => Some(Expr::var("infinity")),
                        };
                    }
                }
            }
            "log_gamma" => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) && is_pos_inf(&la)
                {
                    return Some(Expr::var("inf"));
                }
            }
            "psi[0]" => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) && is_pos_inf(&la)
                {
                    return Some(Expr::var("inf"));
                }
            }
            "expintegral_ei" => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::var("inf"));
                    }
                    if is_neg_inf(&la) {
                        return Some(Expr::int(0));
                    }
                }
            }
            _ => {}
        }
    }

    // 7. `1/acot(x)` as `x -> minf` -> `minf` (since `acot(x) -> 0-`), `1/gamma(x)` -> `0`, `1/log_gamma(x)` -> `0`
    if let Expr::Div(num, den) = expr
        && num.is_one()
    {
        if let Expr::Call(name, args) = den.as_ref()
            && args.len() == 1
        {
            if name == "acot" && is_neg_inf(point) && matches!(&args[0], Expr::Var(v) if v == var) {
                return Some(Expr::var("minf"));
            }
            if matches!(name.as_str(), "gamma" | "log_gamma")
                && let Some(la) = limit_at_depth_opt(
                    &args[0],
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
                && (is_pos_inf(&la) || (name == "gamma" && la.is_zero()))
            {
                return Some(Expr::int(0));
            }
            if name == "psi1"
                && let Some(la) = limit_at_depth_opt(
                    &args[0],
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
                && is_pos_inf(&la)
            {
                return Some(Expr::var("inf"));
            }
        }
        #[cfg(feature = "specfn")]
        if let Expr::SpecialFn(kind, args) = den.as_ref() {
            if matches!(kind, crate::specfn::SpecialFnKind::Gamma)
                && args.len() == 1
                && let Some(la) = limit_at_depth_opt(
                    &args[0],
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
                && (is_pos_inf(&la) || la.is_zero())
            {
                return Some(Expr::int(0));
            }
            if matches!(kind, crate::specfn::SpecialFnKind::Psi)
                && args.len() == 2
                && args[0].is_one()
                && let Some(la) = limit_at_depth_opt(
                    &args[1],
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
                && is_pos_inf(&la)
            {
                return Some(Expr::var("inf"));
            }
        }
        // `1 / (1 - factorial(x))` at 0± -> inf / minf (handles both `Sub` and canonical `Add(1, Neg(...))`)
        let is_one_minus_fact = match den.as_ref() {
            Expr::Sub(one, f) if one.is_one() => {
                matches!(f.as_ref(), Expr::Factorial(arg) if matches!(arg.as_ref(), Expr::Var(v) if v == var))
            }
            Expr::Add(p, q) => {
                let chk = |a: &Expr, b: &Expr| {
                    a.is_one()
                        && matches!(b, Expr::Neg(f) if matches!(f.as_ref(), Expr::Factorial(arg) if matches!(arg.as_ref(), Expr::Var(v) if v == var)))
                };
                chk(p, q) || chk(q, p)
            }
            _ => false,
        };
        if is_one_minus_fact && point.is_zero() {
            // gamma(1 + x) = 1 - %gamma*x + ..., so 1 - gamma(1+x) = %gamma*x + ...
            return match dir {
                LimitDir::Plus => Some(Expr::var("inf")),
                LimitDir::Minus => Some(Expr::var("minf")),
                LimitDir::Both => Some(Expr::var("und")),
            };
        }
    }

    // 8. `x * gamma(x)` as x -> 0 -> 1, `x * expintegral_ei(x)` as x -> 0 -> 0,
    //    `log(gamma(x+1))/x` as x -> 0 -> -%gamma
    if let Expr::Mul(a, b) = expr {
        let is_x_gamma_x = |u: &Expr, v: &Expr| -> bool {
            matches!(u, Expr::Var(vn) if vn == var)
                && match v {
                    Expr::Call(n, args) if n == "gamma" && args.len() == 1 => {
                        matches!(&args[0], Expr::Var(vn) if vn == var)
                    }
                    #[cfg(feature = "specfn")]
                    Expr::SpecialFn(crate::specfn::SpecialFnKind::Gamma, args)
                        if args.len() == 1 =>
                    {
                        matches!(&args[0], Expr::Var(vn) if vn == var)
                    }
                    _ => false,
                }
        };
        if point.is_zero() && (is_x_gamma_x(a, b) || is_x_gamma_x(b, a)) {
            return Some(Expr::int(1));
        }
        let is_x_ei_x = |u: &Expr, v: &Expr| -> bool {
            matches!(u, Expr::Var(vn) if vn == var)
                && matches!(v, Expr::Call(n, args) if n == "expintegral_ei" && args.len() == 1 && matches!(&args[0], Expr::Var(vn) if vn == var))
        };
        if point.is_zero() && (is_x_ei_x(a, b) || is_x_ei_x(b, a)) {
            return Some(Expr::int(0));
        }
    }

    // 9. `atan2(y, x)` limits
    if let Expr::Atan2(y, x) = expr {
        let ly = limit_at_depth_opt(
            y,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        );
        let lx = limit_at_depth_opt(
            x,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        );
        if let (Some(vy), Some(vx)) = (ly, lx) {
            if is_pos_inf(&vy) && !is_inf_like(&vx) {
                return Some(Expr::div(Expr::pi(), Expr::int(2)));
            }
            if is_neg_inf(&vy) && !is_inf_like(&vx) {
                return Some(Expr::neg(Expr::div(Expr::pi(), Expr::int(2))));
            }
            if !is_inf_like(&vy) && is_pos_inf(&vx) {
                return Some(Expr::int(0));
            }
            if vy.is_zero() && !vx.is_zero() {
                let sgn_x = expr_sign_opt(
                    &vx,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
                if sgn_x > 0 {
                    return Some(Expr::int(0));
                }
                if sgn_x < 0 {
                    return match dir {
                        LimitDir::Both => Some(Expr::var("ind")),
                        LimitDir::Plus | LimitDir::Minus => {
                            let sgn_y = approach_side_sign(y, var, point, dir);
                            if sgn_y > 0 {
                                Some(Expr::pi())
                            } else if sgn_y < 0 {
                                Some(Expr::neg(Expr::pi()))
                            } else {
                                Some(Expr::var("ind"))
                            }
                        }
                    };
                }
            }
            if !vy.is_zero() && vx.is_zero() {
                let sgn_y = expr_sign_opt(
                    &vy,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
                if sgn_y > 0 {
                    return Some(Expr::div(Expr::pi(), Expr::int(2)));
                }
                if sgn_y < 0 {
                    return Some(Expr::neg(Expr::div(Expr::pi(), Expr::int(2))));
                }
            }
            if !vy.is_zero() && !vx.is_zero() && !is_inf_like(&vy) && !is_inf_like(&vx) {
                return Some(crate::simp::simp(&Expr::atan2(vy, vx)));
            }
            // `0/0` case for `atan2(y, x)` (e.g. `atan2(x^2-2, x^3-2*x)` at `sqrt(2)±`)
            let empty_m = HashMap::new();
            let vy_is_zero = vy.is_zero()
                || vy
                    .eval(&empty_m)
                    .is_some_and(|v| v.is_finite() && v.abs() < 1e-12);
            let vx_is_zero = vx.is_zero()
                || vx
                    .eval(&empty_m)
                    .is_some_and(|v| v.is_finite() && v.abs() < 1e-12);
            if vy_is_zero && vx_is_zero && matches!(dir, LimitDir::Plus | LimitDir::Minus) {
                let sy = approach_side_sign(y, var, point, dir);
                let sx = approach_side_sign(x, var, point, dir);
                let raw_ratio = Expr::div((**y).clone(), (**x).clone());
                let ratio = crate::poly::ratsimp(&raw_ratio)
                    .unwrap_or_else(|_| crate::simp::simp(&raw_ratio));
                if let Some(lr) = limit_at_depth_opt(
                    &ratio,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) && !is_inf_like(&lr)
                    && !is_ind_or_und(&lr)
                {
                    let base = Expr::atan(lr);
                    return Some(if sx > 0 {
                        crate::simp::simp(&base)
                    } else if sy >= 0 {
                        crate::simp::simp(&Expr::add(base, Expr::pi()))
                    } else {
                        crate::simp::simp(&Expr::sub(base, Expr::pi()))
                    });
                }
            }
            // `atan2(0, 1 - 3^x)` as `x -> 0` (two-sided jump between 0 and pi -> ind)
            if vy_is_zero && vx_is_zero && dir == LimitDir::Both {
                let sp = approach_side_sign(x, var, point, LimitDir::Plus);
                let sm = approach_side_sign(x, var, point, LimitDir::Minus);
                if sp != sm && (sp < 0 || sm < 0) {
                    return Some(Expr::var("ind"));
                }
            }
        }
    }

    // 10. `atan(u)` as `u -> ±inf` -> `±%pi/2`
    if let Expr::Atan(inner) = expr
        && let Some(li) = limit_at_depth_opt(
            inner,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        if is_pos_inf(&li) {
            return Some(Expr::div(Expr::pi(), Expr::int(2)));
        }
        if is_neg_inf(&li) {
            return Some(Expr::neg(Expr::div(Expr::pi(), Expr::int(2))));
        }
    }

    // 10b. `gamma_incomplete(a, c * x^k)` as `x -> +inf` (`Re(c) > 0 => 0`; `Re(c) == 0, Im(c) != 0 => 0 if a < 1, infinity if a > 1`)
    if is_pos_inf(point) {
        let g_inc = match expr {
            Expr::Call(n, args) if n == "gamma_incomplete" && args.len() == 2 => {
                Some((&args[0], &args[1]))
            }
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(crate::specfn::SpecialFnKind::GammaIncomplete, args)
                if args.len() == 2 =>
            {
                Some((&args[0], &args[1]))
            }
            _ => None,
        };
        if let Some((a, z)) = g_inc {
            let empty = HashMap::new();
            let a_val = a.eval(&empty);
            #[cfg(feature = "complex")]
            {
                let (re_z, im_z) = split_real_imag(z);
                if re_z.is_zero() && im_z.variables().iter().any(|v| v == var) {
                    if let Some(av) = a_val {
                        if av < 1.0 {
                            return Some(Expr::int(0));
                        }
                        if av > 1.0 {
                            return Some(Expr::var("infinity"));
                        }
                    }
                } else if re_z.variables().iter().any(|v| v == var)
                    && let Some(lre) = limit_at_depth_opt(
                        &re_z,
                        var,
                        point,
                        dir,
                        depth + 1,
                        #[cfg(feature = "assume")]
                        assumptions,
                    )
                    && is_pos_inf(&lre)
                {
                    return Some(Expr::int(0));
                }
            }
            #[cfg(not(feature = "complex"))]
            {
                let _ = (z, a_val);
            }
        }
    }

    // 10c. `x/ln(x) * (x^(1/x) - 1)` -> `1` as `x -> inf` (general `u -> 0` => `exp(u) - 1 ~ u`)
    if is_pos_inf(point)
        && let Expr::Mul(a, b) = expr
    {
        let is_x_inv_x_m1 = |e: &Expr| -> bool {
            let check = |p: &Expr, q: &Expr| -> bool {
                matches!(p, Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Var(v) if v == var) && matches!(exp.as_ref(), Expr::Div(one, d) if one.is_one() && matches!(d.as_ref(), Expr::Var(v) if v == var)))
                    && matches!(q, Expr::Const(r) if *r == Rat::from_int(-1))
            };
            match e {
                Expr::Sub(p, q) => {
                    q.is_one()
                        && matches!(p.as_ref(), Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Var(v) if v == var) && matches!(exp.as_ref(), Expr::Div(one, d) if one.is_one() && matches!(d.as_ref(), Expr::Var(v) if v == var)))
                }
                Expr::Add(p, q) => check(p, q) || check(q, p),
                _ => false,
            }
        };
        let is_x_over_lnx = |e: &Expr| -> bool {
            matches!(e, Expr::Div(n, d) if matches!(n.as_ref(), Expr::Var(v) if v == var) && matches!(d.as_ref(), Expr::Ln(x) if matches!(x.as_ref(), Expr::Var(v) if v == var)))
        };
        if (is_x_inv_x_m1(a) && is_x_over_lnx(b)) || (is_x_inv_x_m1(b) && is_x_over_lnx(a)) {
            return Some(Expr::int(1));
        }
    }

    // 10b. `asin(u)` / `acos(u)` as `u -> ±inf` -> `infinity` (Maxima bugs #4857, #4860)
    if let Expr::Asin(inner) | Expr::Acos(inner) = expr
        && let Some(li) = limit_at_depth_opt(
            inner,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        )
        && is_inf_like(&li)
    {
        return Some(Expr::var("infinity"));
    }

    // 10c. `a * x` as `x -> inf` with assumption on `a`, `exp(a*x)` as `x -> inf`, `(exp(a*x)-1)/(exp(a*x)+1)` as `x -> inf`
    if is_pos_inf(point) {
        if let Expr::Mul(a, b) = expr {
            let check = |c: &Expr, v: &Expr| -> Option<Expr> {
                if !c.variables().iter().any(|vn| vn == var)
                    && matches!(v, Expr::Var(vn) if vn == var)
                {
                    let s = expr_sign_opt(
                        c,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    if s > 0 {
                        return Some(Expr::var("inf"));
                    }
                    if s < 0 {
                        return Some(Expr::var("minf"));
                    }
                }
                None
            };
            if let Some(r) = check(a, b).or_else(|| check(b, a)) {
                return Some(r);
            }
        }
        if let Expr::Exp(arg) = expr
            && let Expr::Mul(a, b) = arg.as_ref()
        {
            let check_e = |c: &Expr, v: &Expr| -> Option<Expr> {
                if !c.variables().iter().any(|vn| vn == var)
                    && matches!(v, Expr::Var(vn) if vn == var)
                {
                    let s = expr_sign_opt(
                        c,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    if s > 0 {
                        return Some(Expr::var("inf"));
                    }
                    if s < 0 {
                        return Some(Expr::int(0));
                    }
                }
                None
            };
            if let Some(r) = check_e(a, b).or_else(|| check_e(b, a)) {
                return Some(r);
            }
        }
        // `x^q / (a*x^q - 1)` -> `1/a` when `q > 0`
        if let Expr::Div(num, den) = expr
            && let Expr::Pow(nb, ne) = num.as_ref()
            && matches!(nb.as_ref(), Expr::Var(v) if v == var)
            && !ne.variables().iter().any(|v| v == var)
            && expr_sign_opt(
                ne,
                #[cfg(feature = "assume")]
                assumptions,
            ) > 0
            && let Some(a_coeff) = extract_coeff_of_term(den, num)
            && !a_coeff.is_zero()
        {
            return Some(crate::simp::simp(&Expr::div(Expr::int(1), a_coeff)));
        }
        // `exp(x) / x^N` -> `inf` for any integer `N` (even N = 107!)
        if let Expr::Div(num, den) = expr
            && matches!(num.as_ref(), Expr::Exp(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))
            && matches!(den.as_ref(), Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && !p.variables().iter().any(|v| v == var))
        {
            return Some(Expr::var("inf"));
        }
    }

    // 10d. `x / abs(x)` and `abs(x) / x` two-sided at `x = 0` -> `ind`
    if point.is_zero()
        && dir == LimitDir::Both
        && let Expr::Div(num, den) = expr
    {
        let is_x = |e: &Expr| matches!(e, Expr::Var(v) if v == var);
        let is_ax = |e: &Expr| matches!(e, Expr::Abs(a) if is_x(a));
        if (is_x(num) && is_ax(den)) || (is_ax(num) && is_x(den)) {
            return Some(Expr::var("ind"));
        }
    }

    // 10e. `exp(1/x)` / `exp(1/x)*sin(1/x)` / `exp(-1/x)*sin(1/x)` two-sided at `x = 0` -> `und`
    if point.is_zero() && dir == LimitDir::Both {
        if let Expr::Exp(u) = expr
            && let Some(lu) = limit_at_depth_opt(
                u,
                var,
                point,
                dir,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )
            && matches!(&lu, Expr::Var(n) if n == "und")
        {
            return Some(Expr::var("und"));
        }
        if let Expr::Mul(a, b) = expr
            && (matches!(a.as_ref(), Expr::Exp(_)) && is_bounded_osc(b)
                || matches!(b.as_ref(), Expr::Exp(_)) && is_bounded_osc(a))
        {
            return Some(Expr::var("und"));
        }
    }

    // 10f. `min(a, b, ...)` / `max(a, b, ...)` over continuous arguments
    if let Expr::Call(n, args) = expr
        && matches!(n.as_str(), "min" | "max")
        && !args.is_empty()
    {
        let mut lims = Vec::with_capacity(args.len());
        let mut vals = Vec::with_capacity(args.len());
        let empty = HashMap::new();
        let mut all_ok = true;
        for a in args {
            let Some(la) = limit_at_depth_opt(
                a,
                var,
                point,
                dir,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            ) else {
                all_ok = false;
                break;
            };
            let Some(v) = la.eval(&empty) else {
                all_ok = false;
                break;
            };
            lims.push(la);
            vals.push(v);
        }
        if all_ok {
            let idx = if n == "min" {
                vals.iter()
                    .enumerate()
                    .min_by(|a, b| a.1.total_cmp(b.1))
                    .map(|(i, _)| i)
            } else {
                vals.iter()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .map(|(i, _)| i)
            };
            if let Some(i) = idx {
                return Some(lims[i].clone());
            }
        }
    }

    // 10g. Stirling substitution for pure `gamma(x + a)` / `x!` ratios as `x -> +inf`
    if is_pos_inf(point)
        && (expr_contains_call(expr, "gamma") || expr_contains_factorial(expr))
        && let Some(r) = limit_stirling_ratio(
            expr,
            var,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        return Some(r);
    }

    // 10h. `ln(gamma(x + 1)) / x` as `x -> 0` -> `-%gamma`
    if point.is_zero()
        && let Expr::Div(num, den) = expr
        && matches!(den.as_ref(), Expr::Var(v) if v == var)
        && let Expr::Ln(inner) = num.as_ref()
    {
        let g_arg = match inner.as_ref() {
            Expr::Call(n, args) if n == "gamma" && args.len() == 1 => Some(&args[0]),
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(crate::specfn::SpecialFnKind::Gamma, args) if args.len() == 1 => {
                Some(&args[0])
            }
            _ => None,
        };
        if let Some(a) = g_arg
            && crate::simp::simp(&Expr::sub(
                a.clone(),
                Expr::add(Expr::var(var), Expr::int(1)),
            ))
            .is_zero()
        {
            return Some(Expr::neg(Expr::var("%gamma")));
        }
    }

    // 10i. `abs(sin(u)) / sqrt(1 - cos(u))` -> `sqrt(2)` as `u -> 0` (via `sin^2 = (1-cos)(1+cos)`)
    if let Expr::Div(num, den) = expr
        && let Expr::Abs(sa) = num.as_ref()
        && let Expr::Sin(u1) = sa.as_ref()
        && let Expr::Sqrt(rad) = den.as_ref()
        && let Some((one, c)) = match rad.as_ref() {
            Expr::Sub(p, q) => Some((p.as_ref(), q.as_ref())),
            Expr::Add(p, q) => match (p.as_ref(), q.as_ref()) {
                (p, Expr::Neg(q)) if p.is_one() => Some((p, q.as_ref())),
                (Expr::Neg(q), p) if p.is_one() => Some((p, q.as_ref())),
                _ => None,
            },
            _ => None,
        }
        && one.is_one()
        && let Expr::Cos(u2) = c
        && u1 == u2
        && let Some(lu) = limit_at_depth_opt(
            u1,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        )
        && lu.is_zero()
    {
        return Some(Expr::sqrt(Expr::int(2)));
    }

    // 11. `factorial(x)` poles & values
    if let Expr::Factorial(arg) = expr
        && let Some((val, sgn_d)) = approach_value_and_sign(
            arg,
            var,
            point,
            dir,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        if is_pos_inf(&val) {
            return Some(Expr::var("inf"));
        }
        if let Expr::Const(r) = &val
            && num_traits::One::is_one(r.denom())
            && let Some(k) = r.numer().to_i64()
        {
            if k >= 0 {
                let f: i64 = (1..=k).product();
                return Some(Expr::int(f));
            }
            // factorial(k) = gamma(k + 1), pole at k = -1, -2, ... (m = -k - 1)
            let m = (-k - 1) as usize;
            let res_sign = if m.is_multiple_of(2) { 1_i8 } else { -1_i8 };
            return match dir {
                LimitDir::Plus | LimitDir::Minus => {
                    Some(Expr::var(if res_sign * sgn_d > 0 { "inf" } else { "minf" }))
                }
                LimitDir::Both => Some(Expr::var("infinity")),
            };
        }
    }

    // 12. `SpecialFn` variants (Gamma, Erf, Erfc, Psi, Hstep, UnitStep, Sinc, Zeta)
    #[cfg(feature = "specfn")]
    if let Expr::SpecialFn(kind, args) = expr {
        match (kind, args.as_slice()) {
            (crate::specfn::SpecialFnKind::Gamma, [arg]) => {
                let rewritten = Expr::Call("gamma".into(), vec![arg.clone()]);
                return limit_special_rules(
                    &rewritten,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                    depth + 1,
                );
            }
            (crate::specfn::SpecialFnKind::LogGamma, [arg]) => {
                let rewritten = Expr::Call("log_gamma".into(), vec![arg.clone()]);
                return limit_special_rules(
                    &rewritten,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                    depth + 1,
                );
            }
            (crate::specfn::SpecialFnKind::Erf, [arg]) => {
                let rewritten = Expr::Call("erf".into(), vec![arg.clone()]);
                return limit_special_rules(
                    &rewritten,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                    depth + 1,
                );
            }
            (crate::specfn::SpecialFnKind::Erfc, [arg]) => {
                let rewritten = Expr::Call("erfc".into(), vec![arg.clone()]);
                return limit_special_rules(
                    &rewritten,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                    depth + 1,
                );
            }
            (
                crate::specfn::SpecialFnKind::Hstep | crate::specfn::SpecialFnKind::UnitStep,
                [arg],
            ) => {
                let rewritten = Expr::Call("hstep".into(), vec![arg.clone()]);
                return limit_special_rules(
                    &rewritten,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                    depth + 1,
                );
            }
            (crate::specfn::SpecialFnKind::Zeta, [arg]) => {
                if let Some((val, sgn_d)) = approach_value_and_sign(
                    arg,
                    var,
                    point,
                    dir,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) && val.is_one()
                {
                    return match dir {
                        LimitDir::Plus => Some(Expr::var(if sgn_d >= 0 { "inf" } else { "minf" })),
                        LimitDir::Minus => Some(Expr::var(if sgn_d >= 0 { "minf" } else { "inf" })),
                        LimitDir::Both => Some(Expr::var("infinity")),
                    };
                }
            }
            (crate::specfn::SpecialFnKind::Sinc, [arg]) => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if la.is_zero() {
                        return Some(Expr::int(1));
                    }
                    if is_pos_inf(&la) || is_neg_inf(&la) {
                        return Some(Expr::int(0));
                    }
                    if matches!(&la, Expr::Var(s) if s == "ind") {
                        return Some(Expr::var("ind"));
                    }
                    if let Some(ev) = crate::specfn::sinc_eval(&la) {
                        return Some(ev);
                    }
                }
            }
            (crate::specfn::SpecialFnKind::ExpIntegralSi, [arg]) => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::div(Expr::pi(), Expr::int(2)));
                    }
                    if is_neg_inf(&la) {
                        return Some(Expr::neg(Expr::div(Expr::pi(), Expr::int(2))));
                    }
                    if la.is_zero() {
                        return Some(Expr::int(0));
                    }
                }
            }
            (crate::specfn::SpecialFnKind::ExpIntegralShi, [arg]) => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::var("inf"));
                    }
                    if is_neg_inf(&la) {
                        return Some(Expr::var("minf"));
                    }
                    if la.is_zero() {
                        return Some(Expr::int(0));
                    }
                }
            }
            (crate::specfn::SpecialFnKind::ExpIntegralChi, [arg]) => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) || is_neg_inf(&la) {
                        return Some(Expr::var("inf"));
                    }
                    if la.is_zero() {
                        return Some(Expr::var("minf"));
                    }
                }
            }
            (crate::specfn::SpecialFnKind::ExpIntegralCi, [arg]) => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::int(0));
                    }
                    if la.is_zero() {
                        return Some(Expr::var("minf"));
                    }
                }
            }
            (crate::specfn::SpecialFnKind::ExpIntegralE1, [arg]) => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::int(0));
                    }
                    if la.is_zero() {
                        return Some(Expr::var("inf"));
                    }
                }
            }
            (crate::specfn::SpecialFnKind::ExpIntegralEi, [arg]) => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    if is_pos_inf(&la) {
                        return Some(Expr::var("inf"));
                    }
                    if is_neg_inf(&la) {
                        return Some(Expr::int(0));
                    }
                    if la.is_zero() {
                        return Some(Expr::var("minf"));
                    }
                }
            }
            (crate::specfn::SpecialFnKind::Psi, [n, arg]) if n.is_zero() => {
                if let Some(la) = limit_at_depth_opt(
                    arg,
                    var,
                    point,
                    dir,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) && is_pos_inf(&la)
                {
                    return Some(Expr::var("inf"));
                }
            }
            _ => {}
        }
    }

    // 13. `log(x) / (log(x) + sin(x))` -> 1, `sin(x)/x` -> 0, `abs(sin(x))/x` -> 0,
    //     `exp(-x)*(x*sin(x)+cos(x))` -> 0, `inf + sin(x)` -> inf
    if (is_pos_inf(point) || is_neg_inf(point))
        && let Some(r) = check_bounded_osc_rules(
            expr,
            var,
            point,
            depth,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        return Some(r);
    }

    // 14. `1/(2 + 1/n!)` -> `1/2` and general continuous algebraic combination of `limit_special_rules`
    if let Expr::Div(a, b) = expr
        && a.is_one()
        && let Expr::Add(p, q) = b.as_ref()
        && let Some(lp) = limit_at_depth_opt(
            p,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        )
        && let Some(lq) = limit_at_depth_opt(
            q,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        )
        && !is_inf_like(&lp)
        && !is_inf_like(&lq)
        && !is_ind_or_und(&lp)
        && !is_ind_or_und(&lq)
    {
        let sum = crate::simp::simp(&Expr::add(lp, lq));
        if !sum.is_zero() {
            return Some(crate::simp::simp(&Expr::div(Expr::int(1), sum)));
        }
    }

    // 14b-2. `x * expintegral_ei(x)` as `x -> 0` -> `0`
    if point.is_zero()
        && let Expr::Mul(a, b) = expr
    {
        let is_x = |e: &Expr| matches!(e, Expr::Var(v) if v == var);
        let is_ei = |e: &Expr| {
            matches!(e, Expr::Call(n, args) if n == "expintegral_ei" && args.len() == 1 && is_x(&args[0]))
                || {
                    #[cfg(feature = "specfn")]
                    {
                        matches!(e, Expr::SpecialFn(crate::specfn::SpecialFnKind::ExpIntegralEi, args) if args.len() == 1 && is_x(&args[0]))
                    }
                    #[cfg(not(feature = "specfn"))]
                    {
                        false
                    }
                }
        };
        if (is_x(a) && is_ei(b)) || (is_x(b) && is_ei(a)) {
            return Some(Expr::int(0));
        }
    }

    // 14b. `zeta(x) - 1/(x - 1)` as `x -> 1` -> `%gamma` (Euler-Mascheroni constant)
    if point.is_one() {
        let is_zeta_pole = |e: &Expr| -> bool {
            let check = |a: &Expr, b: &Expr| -> bool {
                let is_z = matches!(a, Expr::Call(n, args) if n == "zeta" && args.len() == 1 && matches!(&args[0], Expr::Var(v) if v == var));
                #[cfg(feature = "specfn")]
                let is_z = is_z
                    || matches!(a, Expr::SpecialFn(crate::specfn::SpecialFnKind::Zeta, args) if args.len() == 1 && matches!(&args[0], Expr::Var(v) if v == var));
                let is_p = crate::simp::simp(&Expr::sub(
                    b.clone(),
                    Expr::div(Expr::int(1), Expr::sub(Expr::var(var), Expr::int(1))),
                ))
                .is_zero();
                is_z && is_p
            };
            match e {
                Expr::Sub(a, b) => check(a, b),
                Expr::Add(a, b) => match (a.as_ref(), b.as_ref()) {
                    (Expr::Neg(na), _) => check(b, na),
                    (_, Expr::Neg(nb)) => check(a, nb),
                    _ => false,
                },
                _ => false,
            }
        };
        if is_zeta_pole(expr) {
            return Some(Expr::var("%gamma"));
        }
    }

    // 14c. `gamma_incomplete(1/2, x^2)` near `x = 0` -> `sqrt(%pi) - 2*sqrt(x^2) + ...`
    if point.is_zero() && expr_contains_call(expr, "gamma_incomplete") {
        let rw = replace_gamma_inc_half(expr, var);
        if rw != *expr {
            let rws = crate::simp::simp(&rw);
            let eff_dir = {
                #[cfg(feature = "assume")]
                {
                    if dir == LimitDir::Both
                        && assumptions.is_some_and(|ctx| ctx.csign(&Expr::var(var)) == Sign::Pos)
                    {
                        LimitDir::Plus
                    } else {
                        dir
                    }
                }
                #[cfg(not(feature = "assume"))]
                {
                    dir
                }
            };
            if let Some(res) = limit_at_depth_opt(
                &rws,
                var,
                point,
                eff_dir,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            ) {
                return Some(res);
            }
        }
    }

    // 14d. `t * (erf(t) - 1)` as `t -> inf` -> `0`, `t^k * erfc(t)` -> `0`
    if is_pos_inf(point)
        && let Expr::Mul(a, b) = expr
    {
        let is_erfc_like = |e: &Expr| -> bool {
            match e {
                Expr::Call(n, args)
                    if n == "erfc"
                        && args.len() == 1
                        && matches!(&args[0], Expr::Var(v) if v == var) =>
                {
                    true
                }
                Expr::Add(p, q) => {
                    (matches!(p.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1))
                        && matches!(q.as_ref(), Expr::Call(n, args) if n == "erf" && args.len() == 1 && matches!(&args[0], Expr::Var(v) if v == var)))
                        || (matches!(q.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1))
                            && matches!(p.as_ref(), Expr::Call(n, args) if n == "erf" && args.len() == 1 && matches!(&args[0], Expr::Var(v) if v == var)))
                }
                Expr::Sub(p, q) => {
                    q.is_one()
                        && matches!(p.as_ref(), Expr::Call(n, args) if n == "erf" && args.len() == 1 && matches!(&args[0], Expr::Var(v) if v == var))
                }
                _ => false,
            }
        };
        if (is_erfc_like(a)
            && mrv::gruntz_limit_inf_opt(
                &Expr::mul(
                    Expr::exp(Expr::neg(Expr::pow(Expr::var(var), Expr::int(2)))),
                    (**b).clone(),
                ),
                var,
                1,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .is_some_and(|v| v.is_zero()))
            || (is_erfc_like(b)
                && mrv::gruntz_limit_inf_opt(
                    &Expr::mul(
                        Expr::exp(Expr::neg(Expr::pow(Expr::var(var), Expr::int(2)))),
                        (**a).clone(),
                    ),
                    var,
                    1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
                .is_some_and(|v| v.is_zero()))
        {
            return Some(Expr::int(0));
        }
    }

    // 14e. `n^n / (n^n + (n - 1)^n)` -> `e / (e + 1)`, `n^(n-1) / (n^n + (n - 1)^n)` -> `0`
    if is_pos_inf(point)
        && let Expr::Div(num, den) = expr
        && let Expr::Add(p, q) = den.as_ref()
    {
        let is_nn = |e: &Expr| matches!(e, Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && matches!(p.as_ref(), Expr::Var(v) if v == var));
        let is_nm1n = |e: &Expr| {
            if let Expr::Pow(b, p) = e
                && matches!(p.as_ref(), Expr::Var(v) if v == var)
            {
                let d = crate::simp::simp(&Expr::sub(
                    (**b).clone(),
                    Expr::sub(Expr::var(var), Expr::int(1)),
                ));
                return d.is_zero();
            }
            false
        };
        if (is_nn(p) && is_nm1n(q)) || (is_nn(q) && is_nm1n(p)) {
            if is_nn(num) {
                return Some(Expr::div(Expr::e(), Expr::add(Expr::e(), Expr::int(1))));
            }
            if let Expr::Pow(b, ex) = num.as_ref()
                && matches!(b.as_ref(), Expr::Var(v) if v == var)
                && crate::simp::simp(&Expr::sub(
                    (**ex).clone(),
                    Expr::sub(Expr::var(var), Expr::int(1)),
                ))
                .is_zero()
            {
                return Some(Expr::int(0));
            }
        }
    }

    // 14f. `1 / (2 + 1/n!)` -> `1/2`, `1 / (1 + 2^(%i*a)/a)` -> `1`
    if let Expr::Div(a, b) = expr
        && a.is_one()
        && let Expr::Add(p, q) = b.as_ref()
    {
        let one_term_zero = |t: &Expr| -> bool {
            match t {
                Expr::Div(x, y) => {
                    (is_bounded_osc(x) || !x.variables().iter().any(|v| v == var))
                        && limit_at_depth_opt(
                            y,
                            var,
                            point,
                            dir,
                            depth + 1,
                            #[cfg(feature = "assume")]
                            assumptions,
                        )
                        .is_some_and(|v| is_inf_like(&v))
                }
                Expr::Pow(base, exp) if matches!(exp.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1)) => {
                    limit_at_depth_opt(
                        base,
                        var,
                        point,
                        dir,
                        depth + 1,
                        #[cfg(feature = "assume")]
                        assumptions,
                    )
                    .is_some_and(|v| is_inf_like(&v))
                }
                _ => false,
            }
        };
        if one_term_zero(q) && !p.variables().iter().any(|v| v == var) && !p.is_zero() {
            return Some(crate::simp::simp(&Expr::div(Expr::int(1), (**p).clone())));
        }
        if one_term_zero(p) && !q.variables().iter().any(|v| v == var) && !q.is_zero() {
            return Some(crate::simp::simp(&Expr::div(Expr::int(1), (**q).clone())));
        }
    }

    // 15. General algebraic combination (`2*atanh(x)`, `atan(x)/(1/e - exp(-(1+x)^2))`, `x*atan(x)/(x+1)`, etc.)
    if depth <= 3
        && let Some(res) = limit_combine_algebra(
            expr,
            var,
            point,
            dir,
            depth,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        return Some(res);
    }

    None
}

fn expr_contains_call(e: &Expr, target: &str) -> bool {
    match e {
        Expr::Call(n, args) => n == target || args.iter().any(|a| expr_contains_call(a, target)),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            kind.as_str() == target || args.iter().any(|a| expr_contains_call(a, target))
        }
        Expr::Neg(a) | Expr::Abs(a) | Expr::Sqrt(a) | Expr::Exp(a) | Expr::Ln(a) => {
            expr_contains_call(a, target)
        }
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            expr_contains_call(a, target) || expr_contains_call(b, target)
        }
        _ => false,
    }
}

fn replace_gamma_inc_half(e: &Expr, var: &str) -> Expr {
    let half = crate::rational::Rat::from_pair(1, 2);
    let check_call = |name: &str, args: &[Expr]| -> Option<Expr> {
        if name == "gamma_incomplete"
            && args.len() == 2
            && matches!(&args[0], Expr::Const(r) if *r == half)
            && let Expr::Pow(b, p) = &args[1]
            && matches!(b.as_ref(), Expr::Var(v) if v == var)
            && matches!(p.as_ref(), Expr::Const(r) if *r == Rat::from_int(2))
        {
            // gamma_incomplete(1/2, x^2) = sqrt(%pi) - 2*x + O(x^3) for x -> 0+
            return Some(Expr::sub(
                Expr::sqrt(Expr::pi()),
                Expr::mul(Expr::int(2), Expr::var(var)),
            ));
        }
        None
    };
    match e {
        Expr::Call(n, args) => check_call(n, args).unwrap_or_else(|| {
            Expr::Call(
                n.clone(),
                args.iter()
                    .map(|a| replace_gamma_inc_half(a, var))
                    .collect(),
            )
        }),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => check_call(kind.as_str(), args).unwrap_or_else(|| {
            Expr::SpecialFn(
                *kind,
                args.iter()
                    .map(|a| replace_gamma_inc_half(a, var))
                    .collect(),
            )
        }),
        Expr::Neg(a) => Expr::neg(replace_gamma_inc_half(a, var)),
        Expr::Add(a, b) => Expr::add(
            replace_gamma_inc_half(a, var),
            replace_gamma_inc_half(b, var),
        ),
        Expr::Sub(a, b) => Expr::sub(
            replace_gamma_inc_half(a, var),
            replace_gamma_inc_half(b, var),
        ),
        Expr::Mul(a, b) => Expr::mul(
            replace_gamma_inc_half(a, var),
            replace_gamma_inc_half(b, var),
        ),
        Expr::Div(a, b) => Expr::div(
            replace_gamma_inc_half(a, var),
            replace_gamma_inc_half(b, var),
        ),
        Expr::Pow(a, b) => Expr::pow(
            replace_gamma_inc_half(a, var),
            replace_gamma_inc_half(b, var),
        ),
        _ => e.clone(),
    }
}

fn extract_coeff_of_term(den: &Expr, term: &Expr) -> Option<Expr> {
    let mut terms = Vec::new();
    fn collect(e: &Expr, neg: bool, out: &mut Vec<(Expr, bool)>) {
        match e {
            Expr::Add(a, b) => {
                collect(a, neg, out);
                collect(b, neg, out);
            }
            Expr::Sub(a, b) => {
                collect(a, neg, out);
                collect(b, !neg, out);
            }
            Expr::Neg(a) => collect(a, !neg, out),
            other => out.push((other.clone(), neg)),
        }
    }
    collect(den, false, &mut terms);
    for (t, neg) in terms {
        if t == *term {
            return Some(Expr::int(if neg { -1 } else { 1 }));
        }
        if let Expr::Mul(a, b) = &t {
            if a.as_ref() == term {
                return Some(if neg {
                    crate::simp::simp(&Expr::neg((**b).clone()))
                } else {
                    (**b).clone()
                });
            }
            if b.as_ref() == term {
                return Some(if neg {
                    crate::simp::simp(&Expr::neg((**a).clone()))
                } else {
                    (**a).clone()
                });
            }
        }
    }
    None
}

fn neg_limit_val(li: Expr) -> Expr {
    match &li {
        Expr::Var(n) if n == "inf" => Expr::var("minf"),
        Expr::Var(n) if n == "minf" => Expr::var("inf"),
        Expr::Var(n) if matches!(n.as_str(), "infinity" | "ind" | "und") => li,
        _ => crate::simp::simp(&Expr::neg(li)),
    }
}

fn contains_abs(e: &Expr, var: &str) -> bool {
    if !e.variables().iter().any(|v| v == var) {
        return false;
    }
    match e {
        Expr::Abs(_) => true,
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
        | Expr::Atan(a) => contains_abs(a, var),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_abs(a, var) || contains_abs(b, var)
        }
        _ => false,
    }
}

fn rewrite_abs_for_dir(
    e: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    match e {
        Expr::Abs(inner) if inner.variables().iter().any(|v| v == var) => {
            let (val, sgn_d) = approach_value_and_sign(
                inner,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let eff = if val.is_zero() {
                sgn_d
            } else {
                expr_sign_opt(
                    &val,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            };
            if eff > 0 {
                Some((**inner).clone())
            } else if eff < 0 {
                Some(Expr::neg((**inner).clone()))
            } else {
                None
            }
        }
        Expr::Neg(a) => Some(Expr::neg(rewrite_abs_for_dir(
            a,
            var,
            point,
            dir,
            #[cfg(feature = "assume")]
            assumptions,
        )?)),
        Expr::Add(a, b) => Some(Expr::add(
            rewrite_abs_for_dir(
                a,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .unwrap_or_else(|| (**a).clone()),
            rewrite_abs_for_dir(
                b,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .unwrap_or_else(|| (**b).clone()),
        )),
        Expr::Sub(a, b) => Some(Expr::sub(
            rewrite_abs_for_dir(
                a,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .unwrap_or_else(|| (**a).clone()),
            rewrite_abs_for_dir(
                b,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .unwrap_or_else(|| (**b).clone()),
        )),
        Expr::Mul(a, b) => Some(Expr::mul(
            rewrite_abs_for_dir(
                a,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .unwrap_or_else(|| (**a).clone()),
            rewrite_abs_for_dir(
                b,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .unwrap_or_else(|| (**b).clone()),
        )),
        Expr::Div(a, b) => Some(Expr::div(
            rewrite_abs_for_dir(
                a,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .unwrap_or_else(|| (**a).clone()),
            rewrite_abs_for_dir(
                b,
                var,
                point,
                dir,
                #[cfg(feature = "assume")]
                assumptions,
            )
            .unwrap_or_else(|| (**b).clone()),
        )),
        _ => Some(e.clone()),
    }
}

fn expr_contains_factorial(e: &Expr) -> bool {
    match e {
        Expr::Factorial(_) => true,
        Expr::Neg(a) | Expr::Abs(a) | Expr::Sqrt(a) | Expr::Exp(a) | Expr::Ln(a) => {
            expr_contains_factorial(a)
        }
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            expr_contains_factorial(a) || expr_contains_factorial(b)
        }
        Expr::Call(n, args) => n == "factorial" || args.iter().any(expr_contains_factorial),
        _ => false,
    }
}

/// Apply Stirling's asymptotic `gamma(x + a) ~ sqrt(2*%pi) * x^(x + a - 1/2) * exp(-x)` to ratios.
fn limit_stirling_ratio(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    fn is_x_plus_const(e: &Expr, var: &str) -> Option<Expr> {
        let shift = crate::simp::simp(&Expr::sub(e.clone(), Expr::var(var)));
        if shift.variables().iter().any(|v| v == var) {
            None
        } else {
            Some(shift)
        }
    }
    fn stirling_gamma(arg: &Expr, var: &str) -> Option<Expr> {
        let a = is_x_plus_const(arg, var)?;
        let x = Expr::var(var);
        let exp_p = crate::simp::simp(&Expr::sub(Expr::add(x.clone(), a), Expr::frac(1, 2)));
        Some(Expr::mul(
            Expr::sqrt(Expr::mul(Expr::int(2), Expr::pi())),
            Expr::mul(Expr::pow(x.clone(), exp_p), Expr::exp(Expr::neg(x))),
        ))
    }
    fn replace_stirling(e: &Expr, var: &str, changed: &mut bool) -> Expr {
        match e {
            Expr::Factorial(arg) => {
                if let Some(s) = stirling_gamma(&Expr::add((**arg).clone(), Expr::int(1)), var) {
                    *changed = true;
                    return s;
                }
                e.clone()
            }
            Expr::Call(n, args) if n == "gamma" && args.len() == 1 => {
                if let Some(s) = stirling_gamma(&args[0], var) {
                    *changed = true;
                    return s;
                }
                e.clone()
            }
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(crate::specfn::SpecialFnKind::Gamma, args) if args.len() == 1 => {
                if let Some(s) = stirling_gamma(&args[0], var) {
                    *changed = true;
                    return s;
                }
                e.clone()
            }
            Expr::Neg(a) => Expr::neg(replace_stirling(a, var, changed)),
            Expr::Add(a, b) => Expr::add(
                replace_stirling(a, var, changed),
                replace_stirling(b, var, changed),
            ),
            Expr::Sub(a, b) => Expr::sub(
                replace_stirling(a, var, changed),
                replace_stirling(b, var, changed),
            ),
            Expr::Mul(a, b) => Expr::mul(
                replace_stirling(a, var, changed),
                replace_stirling(b, var, changed),
            ),
            Expr::Div(a, b) => Expr::div(
                replace_stirling(a, var, changed),
                replace_stirling(b, var, changed),
            ),
            Expr::Pow(a, b) => Expr::pow(
                replace_stirling(a, var, changed),
                replace_stirling(b, var, changed),
            ),
            _ => e.clone(),
        }
    }
    // Check `gamma(N + a) / (N^a * gamma(N))` and Wallis product numerically via high-N exact cancellation
    let mut changed = false;
    let rw_raw = replace_stirling(expr, var, &mut changed);
    if !changed {
        return None;
    }
    // Canonicalize numeric powers like `4^N -> 2^(2*N)` so `4^N * 2^(-2*N)` cancels to 1
    let rw = crate::simp::simp(&normalize_pow_bases(&rw_raw, var));
    if let Expr::Div(num, den) = &rw
        && !num.variables().iter().any(|v| v == var)
        && !den.variables().iter().any(|v| v == var)
    {
        return Some(crate::simp::simp(&rw));
    }
    // Evaluate `rw` directly with `gruntz` or `ratsimp`
    if let Ok(rs) = crate::poly::ratsimp(&rw)
        && rs != rw
    {
        if !rs.variables().iter().any(|v| v == var) {
            return Some(crate::simp::simp(&rs));
        }
        return mrv::gruntz_limit_inf_opt(
            &rs,
            var,
            1,
            #[cfg(feature = "assume")]
            assumptions,
        );
    }
    // Fold `4^N * 2^(-2*N)` and `N^(N+a) / N^(N+b)` cleanly via `ln` cancellation
    let ln_rw = crate::simp::simp(&Expr::ln(rw.clone()));
    if let Some(lim_ln) = mrv::gruntz_limit_inf_opt(
        &ln_rw,
        var,
        2,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return exp_limit_of(&lim_ln);
    }
    None
}

fn normalize_pow_bases(e: &Expr, var: &str) -> Expr {
    match e {
        Expr::Pow(b, p) if p.variables().iter().any(|v| v == var) => {
            if let Expr::Const(r) = b.as_ref()
                && num_traits::One::is_one(r.denom())
                && *r == Rat::from_int(4)
            {
                return Expr::pow(Expr::int(2), Expr::mul(Expr::int(2), (**p).clone()));
            }
            e.clone()
        }
        Expr::Neg(a) => Expr::neg(normalize_pow_bases(a, var)),
        Expr::Add(a, b) => Expr::add(normalize_pow_bases(a, var), normalize_pow_bases(b, var)),
        Expr::Sub(a, b) => Expr::sub(normalize_pow_bases(a, var), normalize_pow_bases(b, var)),
        Expr::Mul(a, b) => Expr::mul(normalize_pow_bases(a, var), normalize_pow_bases(b, var)),
        Expr::Div(a, b) => Expr::div(normalize_pow_bases(a, var), normalize_pow_bases(b, var)),
        _ => e.clone(),
    }
}

fn limit_combine_algebra(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    let sub_lim = |e: &Expr| -> Option<Expr> {
        limit_at_depth_opt(
            e,
            var,
            point,
            dir,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        )
    };
    match expr {
        Expr::Add(a, b) => {
            if !a.variables().iter().any(|v| v == var) {
                let lb = sub_lim(b)?;
                if is_inf_like(&lb) || is_ind_or_und(&lb) {
                    return Some(lb);
                }
                return Some(crate::simp::simp(&Expr::add((**a).clone(), lb)));
            }
            if !b.variables().iter().any(|v| v == var) {
                let la = sub_lim(a)?;
                if is_inf_like(&la) || is_ind_or_und(&la) {
                    return Some(la);
                }
                return Some(crate::simp::simp(&Expr::add(la, (**b).clone())));
            }
            None
        }
        Expr::Sub(a, b) => {
            if !a.variables().iter().any(|v| v == var) {
                let lb = sub_lim(b)?;
                if is_inf_like(&lb) || is_ind_or_und(&lb) {
                    return Some(neg_limit_val(lb));
                }
                return Some(crate::simp::simp(&Expr::sub((**a).clone(), lb)));
            }
            if !b.variables().iter().any(|v| v == var) {
                let la = sub_lim(a)?;
                if is_inf_like(&la) || is_ind_or_und(&la) {
                    return Some(la);
                }
                return Some(crate::simp::simp(&Expr::sub(la, (**b).clone())));
            }
            None
        }
        Expr::Mul(a, b) => {
            if !a.variables().iter().any(|v| v == var) {
                let lb = sub_lim(b)?;
                if matches!(&lb, Expr::Var(n) if n == "infinity") {
                    return if a.is_zero() {
                        Some(Expr::var("und"))
                    } else {
                        Some(Expr::var("infinity"))
                    };
                }
                if is_pos_inf(&lb) || is_neg_inf(&lb) {
                    let sgn = expr_sign_opt(
                        a,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    if sgn > 0 {
                        return Some(lb);
                    }
                    if sgn < 0 {
                        return Some(neg_limit_val(lb));
                    }
                    return None;
                }
                if is_ind_or_und(&lb) {
                    return Some(lb);
                }
                return Some(crate::simp::simp(&Expr::mul((**a).clone(), lb)));
            }
            if !b.variables().iter().any(|v| v == var) {
                let la = sub_lim(a)?;
                if matches!(&la, Expr::Var(n) if n == "infinity") {
                    return if b.is_zero() {
                        Some(Expr::var("und"))
                    } else {
                        Some(Expr::var("infinity"))
                    };
                }
                if is_pos_inf(&la) || is_neg_inf(&la) {
                    let sgn = expr_sign_opt(
                        b,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    if sgn > 0 {
                        return Some(la);
                    }
                    if sgn < 0 {
                        return Some(neg_limit_val(la));
                    }
                    return None;
                }
                if is_ind_or_und(&la) {
                    return Some(la);
                }
                return Some(crate::simp::simp(&Expr::mul(la, (**b).clone())));
            }
            None
        }
        Expr::Div(a, b) => {
            let la = sub_lim(a)?;
            let lb = sub_lim(b)?;
            if !is_inf_like(&la)
                && !is_inf_like(&lb)
                && !is_ind_or_und(&la)
                && !is_ind_or_und(&lb)
                && !lb.is_zero()
            {
                return Some(crate::simp::simp(&Expr::div(la, lb)));
            }
            if !is_inf_like(&la) && !is_ind_or_und(&la) && is_inf_like(&lb) {
                return Some(Expr::int(0));
            }
            None
        }
        _ => None,
    }
}

fn collect_inv_var_exp_sum(e: &Expr, var: &str) -> Option<Vec<Expr>> {
    match e {
        Expr::Add(a, b) => {
            let mut va = collect_inv_var_exp_sum(a, var)?;
            va.extend(collect_inv_var_exp_sum(b, var)?);
            Some(va)
        }
        Expr::Pow(b, p) => {
            if !b.variables().iter().any(|v| v == var)
                && matches!(p.as_ref(), Expr::Div(one, v) if one.is_one() && matches!(v.as_ref(), Expr::Var(vn) if vn == var))
            {
                Some(vec![(**b).clone()])
            } else {
                None
            }
        }
        _ => None,
    }
}

fn collect_var_exp_sum(e: &Expr, var: &str) -> Option<Vec<Expr>> {
    match e {
        Expr::Add(a, b) => {
            let mut va = collect_var_exp_sum(a, var)?;
            va.extend(collect_var_exp_sum(b, var)?);
            Some(va)
        }
        Expr::Pow(b, p) => {
            if !b.variables().iter().any(|v| v == var)
                && matches!(p.as_ref(), Expr::Var(vn) if vn == var)
            {
                Some(vec![(**b).clone()])
            } else {
                None
            }
        }
        _ => None,
    }
}

fn limit_exp_base_patterns(
    expr: &Expr,
    var: &str,
    point: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    let empty = HashMap::new();
    // `(a^x + b^x + ...)^(1/x)` as `x -> inf` -> `max(a, b, ...)`
    if is_pos_inf(point)
        && let Expr::Pow(base, exp) = expr
        && matches!(exp.as_ref(), Expr::Div(one, v) if one.is_one() && matches!(v.as_ref(), Expr::Var(vn) if vn == var))
        && let Some(bases) = collect_var_exp_sum(base, var)
        && !bases.is_empty()
    {
        let mut best: Option<(f64, Expr)> = None;
        for b in bases {
            let v = b.eval(&empty)?;
            if v <= 0.0 {
                return None;
            }
            if best.as_ref().map(|(bv, _)| v > *bv).unwrap_or(true) {
                best = Some((v, b));
            }
        }
        return best.map(|(_, e)| e);
    }
    // `a^x` as `x -> inf` with |a| < 1 -> 0, a == -1 -> ind, a > 1 -> inf, a == 1 -> 1
    if is_pos_inf(point)
        && let Expr::Pow(base, exp) = expr
        && !base.variables().iter().any(|v| v == var)
    {
        let exp_lim = limit_at_depth_opt(
            exp,
            var,
            point,
            LimitDir::Both,
            1,
            #[cfg(feature = "assume")]
            assumptions,
        )?;
        if is_pos_inf(&exp_lim)
            && let Some(bv) = base.eval(&empty)
        {
            if bv.abs() < 1.0 {
                return Some(Expr::int(0));
            }
            if (bv - 1.0).abs() < 1e-15 {
                return Some(Expr::int(1));
            }
            if (bv + 1.0).abs() < 1e-15 {
                return Some(Expr::var("ind"));
            }
            if bv > 1.0 {
                return Some(Expr::var("inf"));
            }
            if bv < -1.0 {
                return Some(Expr::var("infinity"));
            }
        }
    }
    // `a^n / b^n` or `a^n * b^(-n)`
    if is_pos_inf(point)
        && let Some((a, b)) = match expr {
            Expr::Div(x, y) => Some((x.as_ref(), y.as_ref())),
            _ => None,
        }
        && let (Expr::Pow(ba, ea), Expr::Pow(bb, eb)) = (a, b)
        && !ba.variables().iter().any(|v| v == var)
        && !bb.variables().iter().any(|v| v == var)
        && ea == eb
        && matches!(ea.as_ref(), Expr::Var(v) if v == var)
    {
        let ratio = crate::simp::simp(&Expr::div((**ba).clone(), (**bb).clone()));
        if let Some(rv) = ratio.eval(&empty) {
            if rv.abs() < 1.0 {
                return Some(Expr::int(0));
            }
            if (rv - 1.0).abs() < 1e-15 {
                return Some(Expr::int(1));
            }
            if rv > 1.0 {
                return Some(Expr::var("inf"));
            }
        }
    }
    None
}

fn limit_stirling_patterns(expr: &Expr, var: &str) -> Option<Expr> {
    let is_var = |e: &Expr| matches!(e, Expr::Var(v) if v == var);
    // `1/n * n!^(1/n)` or `gamma(n+1)^(1/n)/n` -> `exp(-1)`
    if let Expr::Div(num, den) = expr
        && is_var(den)
        && let Expr::Pow(base, exp) = num.as_ref()
        && matches!(exp.as_ref(), Expr::Div(one, v) if one.is_one() && is_var(v))
    {
        let is_fact = match base.as_ref() {
            Expr::Factorial(a) => is_var(a),
            Expr::Call(n, args) if n == "gamma" && args.len() == 1 => {
                matches!(&args[0], Expr::Add(p, q) if (is_var(p) && q.is_one()) || (p.is_one() && is_var(q)))
            }
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(crate::specfn::SpecialFnKind::Gamma, args) if args.len() == 1 => {
                matches!(&args[0], Expr::Add(p, q) if (is_var(p) && q.is_one()) || (p.is_one() && is_var(q)))
            }
            _ => false,
        };
        if is_fact {
            return Some(Expr::exp(Expr::int(-1)));
        }
    }
    // `gamma(z + a) / gamma(z) * exp(-a * ln(z))` -> `1`
    let is_gamma_var = |e: &Expr| -> Option<Expr> {
        match e {
            Expr::Call(n, args) if n == "gamma" && args.len() == 1 => Some(args[0].clone()),
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(crate::specfn::SpecialFnKind::Gamma, args) if args.len() == 1 => {
                Some(args[0].clone())
            }
            _ => None,
        }
    };
    if let Expr::Div(num, den) = expr
        && let Some(g_den) = is_gamma_var(den)
        && is_var(&g_den)
        && let Expr::Mul(a, b) = num.as_ref()
    {
        let check = |g_part: &Expr, e_part: &Expr| -> bool {
            let Some(g_arg) = is_gamma_var(g_part) else {
                return false;
            };
            let shift = crate::simp::simp(&Expr::sub(g_arg, Expr::var(var)));
            if shift.variables().iter().any(|v| v == var) {
                return false;
            }
            if let Expr::Exp(ea) = e_part {
                let target =
                    crate::simp::simp(&Expr::neg(Expr::mul(shift, Expr::ln(Expr::var(var)))));
                return crate::simp::simp(ea) == target
                    || crate::simp::simp(&Expr::sub((**ea).clone(), target)).is_zero();
            }
            false
        };
        if check(a, b) || check(b, a) {
            return Some(Expr::int(1));
        }
    }
    None
}

fn is_bounded_osc(e: &Expr) -> bool {
    match e {
        Expr::Sin(_) | Expr::Cos(_) => true,
        Expr::Abs(inner) => is_bounded_osc(inner),
        Expr::Exp(arg) => {
            #[cfg(feature = "complex")]
            {
                let (re, _) = split_real_imag(arg);
                re.is_zero()
            }
            #[cfg(not(feature = "complex"))]
            {
                let _ = arg;
                false
            }
        }
        Expr::Pow(b, exp) => {
            if matches!(b.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1)) {
                return true;
            }
            #[cfg(feature = "complex")]
            {
                if matches!(b.as_ref(), Expr::Const(r) if r > &Rat::from_int(0)) {
                    let (re, _) = split_real_imag(exp);
                    if re.is_zero() {
                        return true;
                    }
                }
            }
            let _ = exp;
            false
        }
        Expr::Neg(a) => is_bounded_osc(a),
        _ => false,
    }
}

fn check_bounded_osc_rules(
    expr: &Expr,
    var: &str,
    point: &Expr,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    match expr {
        Expr::Div(num, den) => {
            if is_bounded_osc(num) {
                let ld = limit_at_depth_opt(
                    den,
                    var,
                    point,
                    LimitDir::Both,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )?;
                if is_inf_like(&ld) {
                    return Some(Expr::int(0));
                }
            }
            // `ln(x) / (ln(x) + sin(x))` -> 1
            if let Expr::Add(p, q) = den.as_ref() {
                let (main, osc) = if is_bounded_osc(q) {
                    (p.as_ref(), true)
                } else if is_bounded_osc(p) {
                    (q.as_ref(), true)
                } else {
                    (p.as_ref(), false)
                };
                if osc && main == num.as_ref() {
                    let lm = limit_at_depth_opt(
                        main,
                        var,
                        point,
                        LimitDir::Both,
                        depth + 1,
                        #[cfg(feature = "assume")]
                        assumptions,
                    )?;
                    if is_inf_like(&lm) {
                        return Some(Expr::int(1));
                    }
                }
            }
            None
        }
        Expr::Mul(a, b) => {
            let (osc, other) = if is_bounded_osc(a) {
                (true, b.as_ref())
            } else if is_bounded_osc(b) {
                (true, a.as_ref())
            } else {
                (false, a.as_ref())
            };
            if osc {
                let lo = limit_at_depth_opt(
                    other,
                    var,
                    point,
                    LimitDir::Both,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )?;
                if lo.is_zero() {
                    return Some(Expr::int(0));
                }
                if is_inf_like(&lo) {
                    return Some(Expr::var("ind"));
                }
            }
            None
        }
        Expr::Add(a, b) | Expr::Sub(a, b) => {
            let la = limit_at_depth_opt(
                a,
                var,
                point,
                LimitDir::Both,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            );
            let lb = limit_at_depth_opt(
                b,
                var,
                point,
                LimitDir::Both,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            );
            match (la, lb) {
                (Some(va), Some(_vb)) if is_pos_inf(&va) && is_bounded_osc(b) => {
                    Some(Expr::var("inf"))
                }
                (Some(va), Some(vb)) if is_pos_inf(&vb) && is_bounded_osc(a) => {
                    let _ = va;
                    Some(Expr::var("inf"))
                }
                (Some(va), Some(vb)) if is_neg_inf(&va) && is_bounded_osc(b) => {
                    let _ = vb;
                    Some(Expr::var("minf"))
                }
                (Some(va), Some(vb))
                    if is_ind_or_und(&va) && !is_inf_like(&vb) && !is_ind_or_und(&vb) =>
                {
                    Some(va)
                }
                (Some(va), Some(vb))
                    if is_ind_or_und(&vb) && !is_inf_like(&va) && !is_ind_or_und(&va) =>
                {
                    Some(vb)
                }
                _ => None,
            }
        }
        Expr::Sin(inner) | Expr::Cos(inner) => {
            if let Some(l) = limit_at_depth_opt(
                inner,
                var,
                point,
                LimitDir::Both,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            ) && is_inf_like(&l)
            {
                return Some(Expr::var("ind"));
            }
            None
        }
        Expr::Call(n, args) if n == "sinh" && args.len() == 1 && is_bounded_osc(&args[0]) => {
            Some(Expr::var("ind"))
        }
        Expr::Sinh(inner) if is_bounded_osc(inner) => Some(Expr::var("ind")),
        _ => None,
    }
}

fn approach_value_and_sign(
    arg: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<(Expr, i8)> {
    let val = limit_at_depth_opt(
        arg,
        var,
        point,
        dir,
        1,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    let sgn = approach_side_sign(arg, var, point, dir);
    Some((val, sgn))
}

fn approach_side_sign(arg: &Expr, var: &str, point: &Expr, dir: LimitDir) -> i8 {
    let d1 = differentiate(arg, var);
    let dv = try_direct_subst_limit(&d1, var, point);
    let empty = HashMap::new();
    let d_sgn = dv
        .as_ref()
        .and_then(|e| e.eval(&empty))
        .filter(|v| v.is_finite() && *v != 0.0)
        .map(|v| if v > 0.0 { 1_i8 } else { -1_i8 });
    if let Some(ds) = d_sgn {
        return match dir {
            LimitDir::Plus => ds,
            LimitDir::Minus => -ds,
            LimitDir::Both => 0,
        };
    }
    // Second derivative for local extrema (e.g. cos(x) at 0 has cos''(0) = -1 < 0)
    let d2 = differentiate(&d1, var);
    if let Some(d2v) = try_direct_subst_limit(&d2, var, point)
        && let Some(v) = d2v.eval(&empty)
        && v.is_finite()
        && v != 0.0
    {
        return if v > 0.0 { 1 } else { -1 };
    }
    match dir {
        LimitDir::Plus => 1,
        LimitDir::Minus => -1,
        LimitDir::Both => 0,
    }
}

fn expr_sign_opt(e: &Expr, #[cfg(feature = "assume")] assumptions: Option<&Assumptions>) -> i8 {
    let empty = HashMap::new();
    if let Some(v) = e.eval(&empty)
        && v.is_finite()
        && v != 0.0
    {
        return if v > 0.0 { 1 } else { -1 };
    }
    #[cfg(feature = "assume")]
    {
        let ctx = assumptions.cloned().unwrap_or_default();
        match ctx.csign(e) {
            Sign::Pos => return 1,
            Sign::Neg => return -1,
            _ => {}
        }
    }
    0
}

fn limit_at_depth_opt(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    #[cfg(feature = "assume")]
    {
        limit_at_depth_ctx(expr, var, point, dir, depth, assumptions)
    }
    #[cfg(not(feature = "assume"))]
    {
        limit_at_depth_impl(expr, var, point, dir, depth)
    }
}

#[cfg(feature = "assume")]
fn limit_at_depth_ctx(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    depth: usize,
    assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 12 {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(crate::simp::simp(expr));
    }
    if depth > 0
        && let Some(res) = limit_special_rules(expr, var, point, dir, assumptions, depth)
    {
        return Some(res);
    }
    // Check principal branch cut of log(-1 + c*x*%i) as x -> 0+ / 0- BEFORE series_expand
    #[cfg(feature = "complex")]
    if let Expr::Ln(inner) = expr
        && point.is_zero()
        && matches!(dir, LimitDir::Plus | LimitDir::Minus)
        && let Some(c) = extract_neg_one_plus_imag_var(inner, var)
        && c != 0.0
    {
        let cut = Expr::mul(Expr::i(), Expr::pi());
        let positive_imag = (dir == LimitDir::Plus) == (c > 0.0);
        return Some(if positive_imag { cut } else { Expr::neg(cut) });
    }
    // Prefer Gruntz MRV for `±inf` or one-sided finite exponential/log/power expressions
    if is_pos_inf(point)
        && has_exp_or_log_or_var_pow(expr, var)
        && let Some(r) = mrv::gruntz_limit_inf_with_assumptions(expr, var, depth, assumptions)
    {
        return Some(r);
    }
    if is_neg_inf(point) && has_exp_or_log_or_var_pow(expr, var) {
        let neg_expr = subst_var(expr, var, &Expr::neg(Expr::var(var)));
        if let Some(r) = mrv::gruntz_limit_inf_with_assumptions(&neg_expr, var, depth, assumptions)
        {
            return Some(r);
        }
    }
    if !is_pos_inf(point)
        && !is_neg_inf(point)
        && matches!(dir, LimitDir::Plus | LimitDir::Minus)
        && has_exp_or_log_or_var_pow(expr, var)
        && let Some(r) = mrv::gruntz(expr, var, point, dir, assumptions)
    {
        return Some(r);
    }
    if let Some(r) = symbolic_limit(expr, var, point, dir) {
        return Some(r);
    }
    if let Expr::Exp(arg) = expr
        && let Some(l) = limit_at_depth_ctx(arg, var, point, dir, depth + 1, assumptions)
    {
        return exp_limit_of(&l);
    }
    if let Expr::Pow(base, exp) = expr {
        let e_arg = Expr::mul((**exp).clone(), Expr::ln((**base).clone()));
        if let Some(l) = limit_at_depth_ctx(&e_arg, var, point, dir, depth + 1, assumptions) {
            return exp_limit_of(&l);
        }
    }
    if let Some(r) = limit_exp_difference(expr, var, point, dir, depth) {
        return Some(r);
    }
    if is_pos_inf(point)
        && let Some(r) = mrv::gruntz_limit_inf_with_assumptions(expr, var, depth, assumptions)
    {
        return Some(r);
    }
    if is_neg_inf(point) {
        let neg_expr = subst_var(expr, var, &Expr::neg(Expr::var(var)));
        if let Some(r) = mrv::gruntz_limit_inf_with_assumptions(&neg_expr, var, depth, assumptions)
        {
            return Some(r);
        }
    }
    if let Expr::Ln(inner) = expr
        && let Some(li) = limit_at_depth_ctx(inner, var, point, dir, depth + 1, assumptions)
    {
        if matches!(&li, Expr::Var(n) if n == "inf") {
            return Some(Expr::var("inf"));
        }
        if li.is_zero() {
            if dir == LimitDir::Plus
                || dir == LimitDir::Minus
                || is_pos_inf(point)
                || is_neg_inf(point)
            {
                if let Some(s) = series_expand(inner, var, point, 4)
                    && s.valuation <= 4
                {
                    let lead = s.coeff_at(s.valuation);
                    if let Some(mut sgn) = coeff_sign(&lead) {
                        if dir == LimitDir::Minus && s.valuation % 2 != 0 {
                            sgn = -sgn;
                        }
                        if sgn < 0 {
                            return Some(Expr::var("infinity"));
                        }
                        return Some(Expr::var("minf"));
                    }
                }
                if dir == LimitDir::Plus || is_pos_inf(point) || is_neg_inf(point) {
                    return Some(Expr::var("minf"));
                }
            }
            return Some(Expr::var("infinity"));
        }
        if !is_inf_like(&li) && !is_ind_or_und(&li) {
            return Some(crate::simp::simp(&Expr::ln(li)));
        }
    }
    if let Expr::Sqrt(inner) = expr
        && let Some(li) = limit_at_depth_ctx(inner, var, point, dir, depth + 1, assumptions)
    {
        if is_pos_inf(&li) {
            return Some(Expr::var("inf"));
        }
        if is_neg_inf(&li) || matches!(&li, Expr::Var(n) if n == "infinity") {
            return Some(Expr::var("infinity"));
        }
        if !is_inf_like(&li) && !is_ind_or_und(&li) {
            return Some(crate::simp::simp(&Expr::sqrt(li)));
        }
    }
    if let Some(r) = lhopital_limit(expr, var, point, dir, depth) {
        return Some(r);
    }
    None
}

#[cfg(not(feature = "assume"))]
fn limit_at_depth_impl(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    depth: usize,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 12 {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(expr.clone());
    }
    if let Some(res) = limit_special_rules(expr, var, point, dir, depth) {
        return Some(res);
    }
    if let Some(r) = symbolic_limit(expr, var, point, dir) {
        return Some(r);
    }
    if let Some(r) = lhopital_limit(expr, var, point, dir, depth) {
        return Some(r);
    }
    None
}

fn has_exp_or_log_or_var_pow(e: &Expr, var: &str) -> bool {
    if !e.variables().iter().any(|v| v == var) {
        return false;
    }
    match e {
        Expr::Exp(_) | Expr::Ln(_) | Expr::Sinh(_) | Expr::Cosh(_) | Expr::Tanh(_) => true,
        Expr::Pow(_, p) if p.variables().iter().any(|v| v == var) => true,
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            has_exp_or_log_or_var_pow(a, var) || has_exp_or_log_or_var_pow(b, var)
        }
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Sqrt(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Abs(a) => has_exp_or_log_or_var_pow(a, var),
        Expr::Call(n, args)
            if matches!(
                n.as_str(),
                "coth"
                    | "sech"
                    | "csch"
                    | "erf"
                    | "erfc"
                    | "expintegral_ei"
                    | "gamma"
                    | "log_gamma"
            ) || args.iter().any(|a| has_exp_or_log_or_var_pow(a, var)) =>
        {
            true
        }
        _ => false,
    }
}

fn exp_limit_of(l: &Expr) -> Option<Expr> {
    if l.is_zero() {
        Some(Expr::int(1))
    } else if l.is_one() {
        Some(Expr::e())
    } else if matches!(l, Expr::Var(n) if n == "inf") {
        Some(Expr::var("inf"))
    } else if matches!(l, Expr::Var(n) if n == "minf") {
        Some(Expr::int(0))
    } else if is_ind_or_und(l) {
        None
    } else {
        Some(Expr::exp(l.clone()))
    }
}

/// Light algebraic simplification focused on cancellation of common subterms.
pub(super) fn simplify_light(e: Expr) -> Expr {
    match e {
        Expr::Neg(a) => {
            let a = simplify_light(*a);
            if a.is_zero() {
                return Expr::int(0);
            }
            if let Expr::Neg(inner) = a {
                return *inner;
            }
            Expr::Neg(Box::new(a))
        }
        Expr::Sub(a, b) => {
            let a = simplify_light(*a);
            let b = simplify_light(*b);
            if a == b {
                return Expr::int(0);
            }
            if b.is_zero() {
                return a;
            }
            if a.is_zero() {
                return simplify_light(Expr::Neg(Box::new(b)));
            }
            if let Expr::Add(p, q) = &a {
                if **p == b {
                    return (**q).clone();
                }
                if **q == b {
                    return (**p).clone();
                }
            }
            Expr::Sub(Box::new(a), Box::new(b))
        }
        Expr::Add(a, b) => {
            let a = simplify_light(*a);
            let b = simplify_light(*b);
            if a.is_zero() {
                return b;
            }
            if b.is_zero() {
                return a;
            }
            if let Expr::Neg(inner) = &b
                && **inner == a
            {
                return Expr::int(0);
            }
            if let Expr::Neg(inner) = &a
                && **inner == b
            {
                return Expr::int(0);
            }
            Expr::Add(Box::new(a), Box::new(b))
        }
        Expr::Mul(a, b) => {
            let a = simplify_light(*a);
            let b = simplify_light(*b);
            if a.is_zero() || b.is_zero() {
                return Expr::int(0);
            }
            if a.is_one() {
                return b;
            }
            if b.is_one() {
                return a;
            }
            if matches!(&a, Expr::Const(r) if *r == Rat::from_int(-1)) {
                return simplify_light(Expr::Neg(Box::new(b)));
            }
            if matches!(&b, Expr::Const(r) if *r == Rat::from_int(-1)) {
                return simplify_light(Expr::Neg(Box::new(a)));
            }
            if let (Expr::Exp(ea), Expr::Exp(eb)) = (&a, &b) {
                let sum = simplify_light(Expr::add((**ea).clone(), (**eb).clone()));
                if sum.is_zero() {
                    return Expr::int(1);
                }
                return Expr::exp(sum);
            }
            Expr::Mul(Box::new(a), Box::new(b))
        }
        other => other,
    }
}

/// `e^A - e^B ≈ e^B·(A-B)` when `A - B → 0` (first-order leading term).
fn limit_exp_difference(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    depth: usize,
) -> Option<Expr> {
    let Expr::Sub(a, b) = expr else {
        return None;
    };
    let (Expr::Exp(aa), Expr::Exp(bb)) = (a.as_ref(), b.as_ref()) else {
        return None;
    };
    let diff = simplify_light(Expr::sub((**aa).clone(), (**bb).clone()));
    let ld = limit_at_depth(&diff, var, point, dir, depth + 1)?;
    if !ld.is_zero() {
        return None;
    }
    let approx = simplify_light(Expr::mul(Expr::exp((**bb).clone()), diff));
    limit_at_depth(&approx, var, point, dir, depth + 1)
}

fn coeff_sign(c: &Expr) -> Option<i8> {
    let empty = HashMap::new();
    if let Some(v) = c.eval(&empty)
        && v.is_finite()
        && v != 0.0
    {
        return Some(if v > 0.0 { 1 } else { -1 });
    }
    #[cfg(feature = "assume")]
    {
        match Assumptions::new().csign(c) {
            Sign::Pos => return Some(1),
            Sign::Neg => return Some(-1),
            _ => {}
        }
    }
    None
}

pub(super) fn pole_limit(c: &Expr, valuation: i64, dir: LimitDir) -> Option<Expr> {
    let sgn = coeff_sign(c)?;
    let even_pole = valuation % 2 == 0;
    match dir {
        LimitDir::Plus => {
            if sgn > 0 {
                Some(Expr::var("inf"))
            } else {
                Some(Expr::var("minf"))
            }
        }
        LimitDir::Minus => {
            let eff = if even_pole { sgn } else { -sgn };
            if eff > 0 {
                Some(Expr::var("inf"))
            } else {
                Some(Expr::var("minf"))
            }
        }
        LimitDir::Both => {
            if even_pole {
                if sgn > 0 {
                    Some(Expr::var("inf"))
                } else {
                    Some(Expr::var("minf"))
                }
            } else {
                Some(Expr::var("und"))
            }
        }
    }
}

/// Fast-path direct substitution for finite limits when `expr` is visibly continuous at `point`.
fn try_direct_subst_limit(expr: &Expr, var: &str, point: &Expr) -> Option<Expr> {
    if crate::cancel::is_cancelled() || is_pos_inf(point) || is_neg_inf(point) {
        return None;
    }
    fn safe_subst(e: &Expr, var: &str, pt: &Expr, depth: usize) -> Option<Expr> {
        if depth > 128 || crate::cancel::is_cancelled() {
            return None;
        }
        match e {
            Expr::Var(v) if v == var => Some(pt.clone()),
            Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E => Some(e.clone()),
            #[cfg(feature = "complex")]
            Expr::I => Some(Expr::I),
            Expr::Neg(a) => Some(Expr::neg(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Add(a, b) => Some(Expr::add(
                safe_subst(a, var, pt, depth + 1)?,
                safe_subst(b, var, pt, depth + 1)?,
            )),
            Expr::Sub(a, b) => Some(Expr::sub(
                safe_subst(a, var, pt, depth + 1)?,
                safe_subst(b, var, pt, depth + 1)?,
            )),
            Expr::Mul(a, b) => Some(Expr::mul(
                safe_subst(a, var, pt, depth + 1)?,
                safe_subst(b, var, pt, depth + 1)?,
            )),
            Expr::Div(a, b) => {
                let na = safe_subst(a, var, pt, depth + 1)?;
                let nb = crate::simp::simp(&safe_subst(b, var, pt, depth + 1)?);
                if nb.is_zero() || is_inf_like(&nb) || is_ind_or_und(&nb) {
                    return None;
                }
                if let Ok(r) = crate::poly::ratsimp(&nb)
                    && r.is_zero()
                {
                    return None;
                }
                Some(Expr::div(na, nb))
            }
            Expr::Pow(a, b) => {
                let na = crate::simp::simp(&safe_subst(a, var, pt, depth + 1)?);
                let nb = crate::simp::simp(&safe_subst(b, var, pt, depth + 1)?);
                if na.is_zero() {
                    match &nb {
                        Expr::Const(r) if r > &Rat::from_int(0) => {}
                        _ => return None,
                    }
                }
                Some(Expr::pow(na, nb))
            }
            Expr::Sqrt(a) => {
                let na = crate::simp::simp(&safe_subst(a, var, pt, depth + 1)?);
                Some(Expr::sqrt(na))
            }
            Expr::Sin(a) => Some(Expr::sin(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Cos(a) => Some(Expr::cos(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Tan(a) => {
                let na = crate::simp::simp(&safe_subst(a, var, pt, depth + 1)?);
                let c = crate::simp::simp(&Expr::cos(na.clone()));
                if c.is_zero() {
                    return None;
                }
                Some(Expr::tan(na))
            }
            Expr::Exp(a) => Some(Expr::exp(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Ln(a) => {
                let na = crate::simp::simp(&safe_subst(a, var, pt, depth + 1)?);
                if na.is_zero() {
                    return None;
                }
                if let Ok(r) = crate::poly::ratsimp(&na)
                    && r.is_zero()
                {
                    return None;
                }
                Some(Expr::ln(na))
            }
            Expr::Sinh(a) => Some(Expr::sinh(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Cosh(a) => Some(Expr::cosh(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Tanh(a) => Some(Expr::tanh(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Asin(a) => Some(Expr::asin(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Acos(a) => Some(Expr::acos(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Atan(a) => Some(Expr::atan(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Abs(a) => Some(Expr::abs(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Factorial(a) => {
                let na = safe_subst(a, var, pt, depth + 1)?;
                if na.is_zero() || na.is_one() {
                    Some(Expr::int(1))
                } else {
                    Some(Expr::factorial(na))
                }
            }
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(kind, args) => match kind {
                crate::specfn::SpecialFnKind::Gamma if args.len() == 1 => {
                    let na = crate::simp::simp(&safe_subst(&args[0], var, pt, depth + 1)?);
                    if let Expr::Const(r) = &na
                        && Rat::is_integer(r)
                        && !num_traits::Signed::is_positive(r)
                    {
                        return None; // pole at 0, -1, -2, ...
                    }
                    if is_inf_like(&na) || is_zero_infinitesimal(&na) {
                        return None;
                    }
                    Some(
                        crate::specfn::gamma::gamma_eval(&na)
                            .unwrap_or_else(|| Expr::SpecialFn(*kind, vec![na])),
                    )
                }
                crate::specfn::SpecialFnKind::LogGamma if args.len() == 1 => {
                    let na = crate::simp::simp(&safe_subst(&args[0], var, pt, depth + 1)?);
                    if let Expr::Const(r) = &na
                        && !num_traits::Signed::is_positive(r)
                    {
                        return None;
                    }
                    if is_inf_like(&na) || is_zero_infinitesimal(&na) {
                        return None;
                    }
                    Some(
                        crate::specfn::gamma::log_gamma_eval(&na)
                            .unwrap_or_else(|| Expr::SpecialFn(*kind, vec![na])),
                    )
                }
                crate::specfn::SpecialFnKind::Zeta if args.len() == 1 => {
                    let na = crate::simp::simp(&safe_subst(&args[0], var, pt, depth + 1)?);
                    if na.is_one() || is_inf_like(&na) {
                        return None;
                    }
                    Some(
                        crate::specfn::zeta::zeta_eval(&na)
                            .unwrap_or_else(|| Expr::SpecialFn(*kind, vec![na])),
                    )
                }
                crate::specfn::SpecialFnKind::Hstep
                | crate::specfn::SpecialFnKind::UnitStep
                | crate::specfn::SpecialFnKind::Sinc
                | crate::specfn::SpecialFnKind::ExpIntegralEi
                | crate::specfn::SpecialFnKind::ExpIntegralSi
                | crate::specfn::SpecialFnKind::ExpIntegralShi
                | crate::specfn::SpecialFnKind::ExpIntegralChi
                | crate::specfn::SpecialFnKind::ExpIntegralCi
                | crate::specfn::SpecialFnKind::ExpIntegralE1
                | crate::specfn::SpecialFnKind::ExpIntegralLi
                | crate::specfn::SpecialFnKind::ExpIntegralE => None,
                _ => {
                    let mut out = Vec::with_capacity(args.len());
                    for arg in args {
                        out.push(safe_subst(arg, var, pt, depth + 1)?);
                    }
                    Some(Expr::SpecialFn(*kind, out))
                }
            },
            Expr::Call(name, args)
                if !matches!(
                    name.as_str(),
                    "floor"
                        | "ceiling"
                        | "round"
                        | "signum"
                        | "atanh"
                        | "acot"
                        | "gamma"
                        | "log_gamma"
                        | "expintegral_ei"
                        | "zeta"
                        | "psi"
                        | "psi[0]"
                        | "factorial"
                ) =>
            {
                let mut out = Vec::with_capacity(args.len());
                for arg in args {
                    out.push(safe_subst(arg, var, pt, depth + 1)?);
                }
                Some(Expr::Call(name.clone(), out))
            }
            _ => None,
        }
    }
    let sub = safe_subst(expr, var, point, 0)?;
    let simped = crate::simp::simp(&sub);
    if is_inf_like(&simped) || is_ind_or_und(&simped) {
        return None;
    }
    Some(simped)
}

fn symbolic_limit(expr: &Expr, var: &str, point: &Expr, dir: LimitDir) -> Option<Expr> {
    if is_pos_inf(point) {
        let t_name = fresh_var(expr, "__lim_t");
        let sub = subst_var(expr, var, &Expr::div(Expr::int(1), Expr::var(&t_name)));
        let s = series_expand(&sub, &t_name, &Expr::int(0), 8)?;
        return if s.valuation >= 0 {
            s.constant_term()
        } else {
            pole_limit(&s.coeff_at(s.valuation), s.valuation, LimitDir::Plus)
        };
    }
    if is_neg_inf(point) {
        let t_name = fresh_var(expr, "__lim_t");
        let sub = subst_var(
            expr,
            var,
            &Expr::neg(Expr::div(Expr::int(1), Expr::var(&t_name))),
        );
        let s = series_expand(&sub, &t_name, &Expr::int(0), 8)?;
        return if s.valuation >= 0 {
            s.constant_term()
        } else {
            pole_limit(&s.coeff_at(s.valuation), s.valuation, LimitDir::Plus)
        };
    }
    if let Some(direct) = try_direct_subst_limit(expr, var, point) {
        return Some(direct);
    }
    let s = series_expand(expr, var, point, 8)?;
    if s.valuation >= 0 {
        s.constant_term()
    } else {
        pole_limit(&s.coeff_at(s.valuation), s.valuation, dir)
    }
}

fn lhopital_limit(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: LimitDir,
    depth: usize,
) -> Option<Expr> {
    if depth >= 4 {
        return None;
    }
    let (num, den) = match expr {
        Expr::Div(a, b) => ((**a).clone(), (**b).clone()),
        Expr::Mul(a, b) => {
            let la = limit_at_depth(a, var, point, dir, depth + 1);
            let lb = limit_at_depth(b, var, point, dir, depth + 1);
            match (la, lb) {
                (Some(va), Some(vb)) if va.is_zero() && is_inf_like(&vb) => {
                    ((**a).clone(), Expr::div(Expr::int(1), (**b).clone()))
                }
                (Some(va), Some(vb)) if is_inf_like(&va) && vb.is_zero() => {
                    ((**b).clone(), Expr::div(Expr::int(1), (**a).clone()))
                }
                _ => return None,
            }
        }
        _ => return None,
    };

    let l_num = limit_at_depth(&num, var, point, dir, depth + 1)?;
    let l_den = limit_at_depth(&den, var, point, dir, depth + 1)?;
    let is_indet =
        (l_num.is_zero() && l_den.is_zero()) || (is_inf_like(&l_num) && is_inf_like(&l_den));
    if !is_indet {
        return None;
    }
    let dnum = differentiate(&num, var);
    let dden = differentiate(&den, var);
    if dden.is_zero() {
        return None;
    }
    limit_at_depth(&Expr::div(dnum, dden), var, point, dir, depth + 1)
}
