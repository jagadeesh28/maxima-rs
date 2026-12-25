//! Asymptotic limits (Phase 27 / Phase 49).
//!
//! `limit(expr, var, point)` and `limit_dir(expr, var, point, dir)` compute
//! exact symbolic limits via:
//! 1. Truncated Laurent/Taylor series expansion ([`crate::series`]) with gensym
//!    substitution for `inf`/`minf` and pole/oscillation detection (`inf`, `minf`, `und`, `ind`).
//! 2. Gruntz MRV asymptotic reduction ([`mrv`]) for `exp`/`ln` towers.
//! 3. L'Hôpital's rule ([`crate::diff::differentiate`]) for `0/0` and `inf/inf` forms.
//!
//! Unsound numeric convergence guessing is removed per ADR-0012.

pub mod mrv;
pub mod zero;

use crate::diff::differentiate;
use crate::expr::Expr;
use crate::series::series_expand;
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

fn is_pos_inf(point: &Expr) -> bool {
    matches!(point, Expr::Var(n) if n.as_str() == "inf")
}

fn is_neg_inf(point: &Expr) -> bool {
    matches!(point, Expr::Var(n) if n.as_str() == "minf")
        || matches!(point, Expr::Neg(inner) if is_pos_inf(inner))
}

fn is_inf_like(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "inf" || n == "minf" || n == "infinity")
}

fn is_ind_or_und(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "und" || n == "ind")
}
#[cfg(feature = "complex")]
fn extract_neg_one_plus_imag_var(inner: &Expr, var: &str) -> Option<f64> {
    let is_neg_one = |e: &Expr| -> bool {
        match e {
            Expr::Const(r) => *r == crate::rational::Rat::from_int(-1),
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
pub fn limit_expr_only(expr: &Expr) -> Option<Expr> {
    let is_zero_infinitesimal =
        |e: &Expr| matches!(e, Expr::Var(n) if n == "zeroa" || n == "zerob");
    match expr {
        Expr::Var(n) if matches!(n.as_str(), "zeroa" | "zerob") => Some(Expr::int(0)),
        Expr::Var(n) if matches!(n.as_str(), "inf" | "minf" | "infinity" | "ind" | "und") => {
            Some(expr.clone())
        }
        Expr::Abs(inner) => match inner.as_ref() {
            Expr::Var(n) if matches!(n.as_str(), "inf" | "minf" | "infinity") => {
                Some(Expr::var("inf"))
            }
            _ => None,
        },
        Expr::Mul(a, b) => {
            if (is_zero_infinitesimal(a) && is_inf_like(b))
                || (is_inf_like(a) && is_zero_infinitesimal(b))
            {
                Some(Expr::var("und"))
            } else {
                None
            }
        }
        Expr::Pow(a, b) => {
            if is_zero_infinitesimal(a) && is_zero_infinitesimal(b) {
                Some(Expr::var("und"))
            } else {
                None
            }
        }
        Expr::Sub(a, b) if is_pos_inf(a) && is_pos_inf(b) => Some(Expr::var("und")),
        Expr::Add(a, b) if (is_pos_inf(a) && is_neg_inf(b)) || (is_neg_inf(a) && is_pos_inf(b)) => {
            Some(Expr::var("und"))
        }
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
use crate::assume::{Assumptions, Sign};

/// Compute the two-sided limit of `expr` as `var` approaches `point`.
///
/// `point` is an [`Expr`] constant for finite limits, or `Expr::var("inf")` /
/// `Expr::var("minf")` for infinite limits. Returns `None` when the limit cannot
/// be determined, or `inf`/`minf`/`und`/`ind` when known.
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
        let _ = dir;
        limit_at_depth(expr, var, point, dir, 0)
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
    if !expr.variables().iter().any(|v| v == var) {
        return Some(expr.clone());
    }
    // Check monomial power with assumptions as point -> inf
    if let Expr::Pow(base, exp) = expr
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
    limit_at_depth(expr, var, point, dir, 0)
}

pub(super) fn limit_at_depth(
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
    // Check oscillatory trig at infinity
    if (is_pos_inf(point) || is_neg_inf(point))
        && let Some(osc) = check_oscillatory(expr, var, point, depth)
    {
        return Some(osc);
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
    if let Some(r) = symbolic_limit(expr, var, point, dir) {
        return Some(r);
    }
    if let Expr::Exp(arg) = expr
        && let Some(l) = limit_at_depth(arg, var, point, dir, depth + 1)
    {
        return exp_limit_of(&l);
    }
    if let Expr::Pow(base, exp) = expr {
        let e_arg = Expr::mul((**exp).clone(), Expr::ln((**base).clone()));
        if let Some(l) = limit_at_depth(&e_arg, var, point, dir, depth + 1) {
            return exp_limit_of(&l);
        }
    }
    if let Some(r) = limit_exp_difference(expr, var, point, dir, depth) {
        return Some(r);
    }
    if is_pos_inf(point)
        && let Some(r) = mrv::gruntz_limit_inf(expr, var, depth)
    {
        return Some(r);
    }
    if is_neg_inf(point) {
        let neg_expr = subst_var(expr, var, &Expr::neg(Expr::var(var)));
        if let Some(r) = mrv::gruntz_limit_inf(&neg_expr, var, depth) {
            return Some(r);
        }
    }
    if let Expr::Ln(inner) = expr
        && let Some(li) = limit_at_depth(inner, var, point, dir, depth + 1)
    {
        if matches!(&li, Expr::Var(n) if n == "inf") {
            return Some(Expr::var("inf"));
        }
        if li.is_zero()
            && (dir == LimitDir::Plus
                || dir == LimitDir::Minus
                || is_pos_inf(point)
                || is_neg_inf(point))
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
    }
    if let Some(r) = lhopital_limit(expr, var, point, dir, depth) {
        return Some(r);
    }
    None
}

fn check_oscillatory(expr: &Expr, var: &str, point: &Expr, depth: usize) -> Option<Expr> {
    match expr {
        Expr::Sin(inner) | Expr::Cos(inner) => {
            if let Some(l) = limit_at_depth(inner, var, point, LimitDir::Both, depth + 1)
                && is_inf_like(&l)
            {
                return Some(Expr::var("ind"));
            }
            None
        }
        Expr::Add(a, b) | Expr::Sub(a, b) => {
            let la = limit_at_depth(a, var, point, LimitDir::Both, depth + 1);
            let lb = limit_at_depth(b, var, point, LimitDir::Both, depth + 1);
            match (la, lb) {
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
        _ => None,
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
            if matches!(&a, Expr::Const(r) if *r == crate::rational::Rat::from_int(-1)) {
                return simplify_light(Expr::Neg(Box::new(b)));
            }
            if matches!(&b, Expr::Const(r) if *r == crate::rational::Rat::from_int(-1)) {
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

fn pole_limit(c: &Expr, valuation: i64, dir: LimitDir) -> Option<Expr> {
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

/// Fast-path direct substitution for finite limits when `expr` is visibly continuous at `point`
/// (no division by zero, no `ln(0)`, no indeterminate `0^0`, no `inf`/`minf`/`und`/`ind`).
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
                        Expr::Const(r) if r > &crate::rational::Rat::from_int(0) => {}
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
            Expr::Call(name, args) => {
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
