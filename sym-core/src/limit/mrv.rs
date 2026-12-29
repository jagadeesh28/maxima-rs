//! Most Rapidly Varying (MRV) subexpression enumeration and Gruntz algorithm.
//!
//! Implements Dominik Gruntz (1996) MRV set computation, comparability classes,
//! and asymptotic limit reduction for nested `exp`/`ln`/power/hyperbolic and
//! special-function towers as `var -> +inf` (with `var -> -inf` handled via
//! `var -> -var`, and finite points via `var -> point ± 1/t`).
//!
//! Reference: `References/maxima-5.50.0/src/limit.lisp` (`gruntz1`, `mrv`, `mrv-leadterm`).

#[cfg(feature = "assume")]
use crate::assume::{Assumptions, Sign};
use crate::expr::Expr;
use crate::rational::Rat;
use num_traits::Zero;
use std::collections::HashMap;

/// Exponential/logarithmic subexpressions of `expr` that depend on `var`, ordered
/// by decreasing size (most rapidly varying first).
pub fn mrv_set(expr: &Expr, var: &str) -> Vec<Expr> {
    let mut out: Vec<Expr> = Vec::new();
    collect(expr, var, &mut out);
    out.sort_by_key(|e| std::cmp::Reverse(e.node_count()));
    out.dedup();
    out
}

/// Comparability relation between two positive expressions `f, g -> +inf` (or `0+`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MrvOrder {
    /// `f` varies strictly slower than `g` (`lim ln|f|/ln|g| = 0`).
    Less,
    /// `f` and `g` are in the same comparability class (`lim ln|f|/ln|g| in R \ {0}`).
    Equal,
    /// `f` varies strictly faster than `g` (`lim ln|f|/ln|g| = ±inf`).
    Greater,
}

/// Public entry point for `gruntz(expr, var, point)` (two-sided or directional).
pub fn gruntz(
    expr: &Expr,
    var: &str,
    point: &Expr,
    dir: super::LimitDir,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(expr.clone());
    }
    if super::is_pos_inf(point) {
        #[cfg(feature = "assume")]
        {
            return gruntz_limit_inf_with_assumptions(expr, var, 0, assumptions);
        }
        #[cfg(not(feature = "assume"))]
        {
            return gruntz_limit_inf(expr, var, 0);
        }
    }
    if super::is_neg_inf(point) {
        let neg_expr = super::subst_var(expr, var, &Expr::neg(Expr::var(var)));
        #[cfg(feature = "assume")]
        {
            return gruntz_limit_inf_with_assumptions(&neg_expr, var, 0, assumptions);
        }
        #[cfg(not(feature = "assume"))]
        {
            return gruntz_limit_inf(&neg_expr, var, 0);
        }
    }
    let t_name = super::fresh_var(expr, "__grz_t");
    let t_var = Expr::var(&t_name);
    let eval_side = |plus: bool| -> Option<Expr> {
        let sub = if plus {
            Expr::add(point.clone(), Expr::div(Expr::int(1), t_var.clone()))
        } else {
            Expr::sub(point.clone(), Expr::div(Expr::int(1), t_var.clone()))
        };
        let transformed = super::subst_var(expr, var, &sub);
        #[cfg(feature = "assume")]
        {
            gruntz_limit_inf_with_assumptions(&transformed, &t_name, 0, assumptions)
        }
        #[cfg(not(feature = "assume"))]
        {
            gruntz_limit_inf(&transformed, &t_name, 0)
        }
    };
    match dir {
        super::LimitDir::Plus => eval_side(true),
        super::LimitDir::Minus => eval_side(false),
        super::LimitDir::Both => {
            let rp = eval_side(true)?;
            let rm = eval_side(false)?;
            if exprs_equal(&rp, &rm) {
                Some(rp)
            } else {
                Some(Expr::var("ind"))
            }
        }
    }
}

fn exprs_equal(a: &Expr, b: &Expr) -> bool {
    if a == b {
        return true;
    }
    let sa = crate::simp::simp(a);
    let sb = crate::simp::simp(b);
    if sa == sb {
        return true;
    }
    let diff = crate::simp::simp(&Expr::sub(sa, sb));
    diff.is_zero()
}

/// Compare the asymptotic growth rates of `f` and `g` as `var -> +inf`.
pub fn cmp_mrv(f: &Expr, g: &Expr, var: &str, depth: usize) -> Option<MrvOrder> {
    if crate::cancel::is_cancelled() || depth > 8 {
        return None;
    }
    if f == g {
        return Some(MrvOrder::Equal);
    }
    if f == &Expr::var(var) && matches!(g, Expr::Exp(_)) {
        return Some(MrvOrder::Less);
    }
    if g == &Expr::var(var) && matches!(f, Expr::Exp(_)) {
        return Some(MrvOrder::Greater);
    }
    let lf = log_asymptotic(f);
    let lg = log_asymptotic(g);
    let ratio = super::simplify_light(Expr::div(lf, lg));
    let l = gruntz_limit_inf(&ratio, var, depth + 1).or_else(|| {
        super::limit_at_depth(
            &ratio,
            var,
            &Expr::var("inf"),
            super::LimitDir::Both,
            depth + 1,
        )
    })?;
    if l.is_zero() {
        Some(MrvOrder::Less)
    } else if matches!(&l, Expr::Var(n) if n == "inf" || n == "minf") {
        Some(MrvOrder::Greater)
    } else if matches!(&l, Expr::Var(n) if n == "und" || n == "ind") {
        None
    } else {
        Some(MrvOrder::Equal)
    }
}

fn log_asymptotic(e: &Expr) -> Expr {
    match e {
        Expr::Exp(u) => (**u).clone(),
        other => Expr::ln(other.clone()),
    }
}

fn mrv_max(
    a: Vec<Expr>,
    b: Vec<Expr>,
    var: &str,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Vec<Expr> {
    if a.is_empty() {
        return b;
    }
    if b.is_empty() {
        return a;
    }
    if a[0] == b[0] {
        let mut merged = a;
        for item in b {
            if !merged.contains(&item) {
                merged.push(item);
            }
        }
        return merged;
    }
    #[cfg(feature = "assume")]
    let ord = cmp_mrv_ctx(&a[0], &b[0], var, depth, assumptions);
    #[cfg(not(feature = "assume"))]
    let ord = cmp_mrv(&a[0], &b[0], var, depth);
    match ord {
        Some(MrvOrder::Greater) => a,
        Some(MrvOrder::Less) => b,
        Some(MrvOrder::Equal) | None => {
            let mut merged = a;
            for item in b {
                if !merged.contains(&item) {
                    merged.push(item);
                }
            }
            merged
        }
    }
}

#[cfg(feature = "assume")]
fn cmp_mrv_ctx(
    f: &Expr,
    g: &Expr,
    var: &str,
    depth: usize,
    assumptions: Option<&Assumptions>,
) -> Option<MrvOrder> {
    if crate::cancel::is_cancelled() || depth > 8 {
        return None;
    }
    if f == g {
        return Some(MrvOrder::Equal);
    }
    // Fast-path: compare exp(u) vs exp(v) by comparing u vs v when clearly separated
    let lf = log_asymptotic(f);
    let lg = log_asymptotic(g);
    let ratio = simplify_gruntz(Expr::div(lf, lg));
    let l =
        gruntz_limit_inf_with_assumptions(&ratio, var, depth + 1, assumptions).or_else(|| {
            super::limit_at_depth(
                &ratio,
                var,
                &Expr::var("inf"),
                super::LimitDir::Both,
                depth + 1,
            )
        })?;
    if l.is_zero() {
        Some(MrvOrder::Less)
    } else if matches!(&l, Expr::Var(n) if n == "inf" || n == "minf") {
        Some(MrvOrder::Greater)
    } else if matches!(&l, Expr::Var(n) if n == "und" || n == "ind") {
        None
    } else {
        Some(MrvOrder::Equal)
    }
}

/// Normalize expressions for Gruntz MRV analysis:
/// - `a^f(x) -> exp(f(x) * ln(a))`
/// - `sinh/cosh/tanh/coth/sech/csch -> exp`
/// - `x! -> gamma(x + 1)`
/// - `ln(exp(u)) -> u`, `exp(ln(u)) -> u`, `ln(a^b) -> b*ln(a)` (safe cases)
/// - `sqrt(u) -> u^(1/2)`
pub fn gruntz_rewrite(expr: &Expr, var: &str) -> Expr {
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    let e = match expr {
        Expr::Neg(a) => Expr::neg(gruntz_rewrite(a, var)),
        Expr::Add(a, b) => Expr::add(gruntz_rewrite(a, var), gruntz_rewrite(b, var)),
        Expr::Sub(a, b) => Expr::sub(gruntz_rewrite(a, var), gruntz_rewrite(b, var)),
        Expr::Mul(a, b) => Expr::mul(gruntz_rewrite(a, var), gruntz_rewrite(b, var)),
        Expr::Div(a, b) => Expr::div(gruntz_rewrite(a, var), gruntz_rewrite(b, var)),
        Expr::Pow(b, p) => {
            let nb = gruntz_rewrite(b, var);
            let np = gruntz_rewrite(p, var);
            if matches!(nb, Expr::E) {
                return Expr::exp(np);
            }
            if !np.variables().iter().any(|v| v == var) {
                if let Expr::Exp(u) = nb {
                    return Expr::exp(Expr::mul(*u, np));
                }
                Expr::pow(nb, np)
            } else {
                // Identity: `x^(c / ln(x)) = exp(c)`
                if let Expr::Div(c, d) = &np
                    && let Expr::Ln(lb) = d.as_ref()
                    && **lb == nb
                {
                    return Expr::exp((**c).clone());
                }
                // Identity: `27^(ln(n)/ln(3)) = n^3`
                if let Some(simp_pow) = simplify_log_base_power(&nb, &np, var) {
                    return simp_pow;
                }
                // Rewrite b^p -> exp(p * ln(b))
                Expr::exp(Expr::mul(np, gruntz_ln(nb)))
            }
        }
        Expr::Exp(u) => {
            let nu = gruntz_rewrite(u, var);
            if let Expr::Ln(inner) = nu {
                *inner
            } else if nu.is_zero() {
                Expr::int(1)
            } else if let Expr::Sub(a, b) = &nu
                && let Expr::Ln(inner) = a.as_ref()
            {
                Expr::mul((**inner).clone(), Expr::exp(Expr::neg((**b).clone())))
            } else {
                Expr::exp(nu)
            }
        }
        Expr::Ln(u) => {
            let nu = gruntz_rewrite(u, var);
            gruntz_ln(nu)
        }
        Expr::Sqrt(u) => {
            let nu = gruntz_rewrite(u, var);
            if let Expr::Exp(e_arg) = nu {
                Expr::exp(Expr::mul(Expr::frac(1, 2), *e_arg))
            } else {
                Expr::pow(nu, Expr::frac(1, 2))
            }
        }
        Expr::Sinh(u) => {
            let nu = gruntz_rewrite(u, var);
            Expr::mul(
                Expr::frac(1, 2),
                Expr::sub(Expr::exp(nu.clone()), Expr::exp(Expr::neg(nu))),
            )
        }
        Expr::Cosh(u) => {
            let nu = gruntz_rewrite(u, var);
            Expr::mul(
                Expr::frac(1, 2),
                Expr::add(Expr::exp(nu.clone()), Expr::exp(Expr::neg(nu))),
            )
        }
        Expr::Tanh(u) => {
            let nu = gruntz_rewrite(u, var);
            let ep = Expr::exp(nu.clone());
            let em = Expr::exp(Expr::neg(nu));
            Expr::div(Expr::sub(ep.clone(), em.clone()), Expr::add(ep, em))
        }
        Expr::Sin(u) => Expr::sin(gruntz_rewrite(u, var)),
        Expr::Cos(u) => Expr::cos(gruntz_rewrite(u, var)),
        Expr::Tan(u) => Expr::tan(gruntz_rewrite(u, var)),
        Expr::Asin(u) => Expr::asin(gruntz_rewrite(u, var)),
        Expr::Acos(u) => Expr::acos(gruntz_rewrite(u, var)),
        Expr::Atan(u) => Expr::atan(gruntz_rewrite(u, var)),
        Expr::Abs(u) => Expr::abs(gruntz_rewrite(u, var)),
        Expr::Factorial(u) => {
            let nu = gruntz_rewrite(u, var);
            Expr::Call("gamma".to_string(), vec![Expr::add(nu, Expr::int(1))])
        }
        Expr::Call(name, args) => {
            let nargs: Vec<Expr> = args.iter().map(|a| gruntz_rewrite(a, var)).collect();
            match (name.as_str(), nargs.as_slice()) {
                ("coth", [u]) => {
                    let ep = Expr::exp(u.clone());
                    let em = Expr::exp(Expr::neg(u.clone()));
                    Expr::div(Expr::add(ep.clone(), em.clone()), Expr::sub(ep, em))
                }
                ("sech", [u]) => {
                    let ep = Expr::exp(u.clone());
                    let em = Expr::exp(Expr::neg(u.clone()));
                    Expr::div(Expr::int(2), Expr::add(ep, em))
                }
                ("csch", [u]) => {
                    let ep = Expr::exp(u.clone());
                    let em = Expr::exp(Expr::neg(u.clone()));
                    Expr::div(Expr::int(2), Expr::sub(ep, em))
                }
                ("log_gamma", [u]) => Expr::Call("log_gamma".to_string(), vec![u.clone()]),
                ("gamma", [u]) => Expr::Call("gamma".to_string(), vec![u.clone()]),
                ("psi0", [u]) | ("psi[0]", [u]) => {
                    // Stirling asymptotic: psi(0, u) = ln(u) - 1/(2*u) + O(1/u^2)
                    Expr::sub(
                        gruntz_ln(u.clone()),
                        Expr::div(Expr::int(1), Expr::mul(Expr::int(2), u.clone())),
                    )
                }
                ("psi", [n, u]) if n.is_zero() => Expr::sub(
                    gruntz_ln(u.clone()),
                    Expr::div(Expr::int(1), Expr::mul(Expr::int(2), u.clone())),
                ),
                ("erfc", [u]) => {
                    Expr::sub(Expr::int(1), Expr::Call("erf".to_string(), vec![u.clone()]))
                }
                _ => Expr::Call(name.clone(), nargs),
            }
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            let nargs: Vec<Expr> = args.iter().map(|a| gruntz_rewrite(a, var)).collect();
            match (kind, nargs.as_slice()) {
                (crate::specfn::SpecialFnKind::Gamma, [u]) => {
                    Expr::Call("gamma".to_string(), vec![u.clone()])
                }
                (crate::specfn::SpecialFnKind::Erf, [u]) => {
                    Expr::Call("erf".to_string(), vec![u.clone()])
                }
                (crate::specfn::SpecialFnKind::Erfc, [u]) => {
                    Expr::sub(Expr::int(1), Expr::Call("erf".to_string(), vec![u.clone()]))
                }
                (crate::specfn::SpecialFnKind::Psi, [n, u]) if n.is_zero() => Expr::sub(
                    gruntz_ln(u.clone()),
                    Expr::div(Expr::int(1), Expr::mul(Expr::int(2), u.clone())),
                ),
                (crate::specfn::SpecialFnKind::LogGamma, [u]) => {
                    Expr::Call("log_gamma".to_string(), vec![u.clone()])
                }
                (crate::specfn::SpecialFnKind::Zeta, [u]) => {
                    Expr::Call("zeta".to_string(), vec![u.clone()])
                }
                (crate::specfn::SpecialFnKind::LambertW, [u]) => {
                    Expr::Call("lambert_w".to_string(), vec![u.clone()])
                }
                (crate::specfn::SpecialFnKind::ExpIntegralEi, _) => {
                    Expr::Call("expintegral_ei".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::ExpIntegralE1, _) => {
                    Expr::Call("expintegral_e1".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::ExpIntegralE, _) => {
                    Expr::Call("expintegral_e".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::ExpIntegralSi, _) => {
                    Expr::Call("expintegral_si".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::ExpIntegralCi, _) => {
                    Expr::Call("expintegral_ci".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::ExpIntegralShi, _) => {
                    Expr::Call("expintegral_shi".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::ExpIntegralChi, _) => {
                    Expr::Call("expintegral_chi".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::ExpIntegralLi, _) => {
                    Expr::Call("expintegral_li".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::GammaIncomplete, _) => {
                    Expr::Call("gamma_incomplete".to_string(), nargs)
                }
                (crate::specfn::SpecialFnKind::GammaIncompleteLower, _) => {
                    Expr::Call("gamma_incomplete_lower".to_string(), nargs)
                }
                _ => Expr::SpecialFn(*kind, nargs),
            }
        }
        _ => expr.clone(),
    };
    simplify_gruntz(e)
}

fn gruntz_ln(u: Expr) -> Expr {
    match u {
        Expr::Exp(inner) => *inner,
        Expr::E => Expr::int(1),
        Expr::Const(ref r) if *r == Rat::from_int(1) => Expr::int(0),
        Expr::Pow(b, p) => Expr::mul(*p, gruntz_ln(*b)),
        other => Expr::ln(other),
    }
}

fn simplify_gruntz(e: Expr) -> Expr {
    match e {
        Expr::Neg(a) => {
            let a = simplify_gruntz(*a);
            match a {
                Expr::Const(r) => Expr::constant(-r),
                Expr::Neg(inner) => *inner,
                other => Expr::Neg(Box::new(other)),
            }
        }
        Expr::Add(a, b) => {
            let a = simplify_gruntz(*a);
            let b = simplify_gruntz(*b);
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
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x + y),
                _ => Expr::Add(Box::new(a), Box::new(b)),
            }
        }
        Expr::Sub(a, b) => {
            let a = simplify_gruntz(*a);
            let b = simplify_gruntz(*b);
            if a == b {
                return Expr::int(0);
            }
            if b.is_zero() {
                return a;
            }
            if a.is_zero() {
                return simplify_gruntz(Expr::Neg(Box::new(b)));
            }
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x - y),
                _ => Expr::Sub(Box::new(a), Box::new(b)),
            }
        }
        Expr::Mul(a, b) => {
            let a = simplify_gruntz(*a);
            let b = simplify_gruntz(*b);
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
                return simplify_gruntz(Expr::Neg(Box::new(b)));
            }
            if matches!(&b, Expr::Const(r) if *r == Rat::from_int(-1)) {
                return simplify_gruntz(Expr::Neg(Box::new(a)));
            }
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x * y),
                (Expr::Exp(ea), Expr::Exp(eb)) => {
                    let s = simplify_gruntz(Expr::add((**ea).clone(), (**eb).clone()));
                    if s.is_zero() {
                        Expr::int(1)
                    } else {
                        Expr::exp(s)
                    }
                }
                _ => Expr::Mul(Box::new(a), Box::new(b)),
            }
        }
        Expr::Div(a, b) => {
            let a = simplify_gruntz(*a);
            let b = simplify_gruntz(*b);
            if a.is_zero() && !b.is_zero() {
                return Expr::int(0);
            }
            if b.is_one() {
                return a;
            }
            if a == b && !a.is_zero() {
                return Expr::int(1);
            }
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) if !y.is_zero() => Expr::constant(x / y),
                (Expr::Exp(ea), Expr::Exp(eb)) => {
                    let d = simplify_gruntz(Expr::sub((**ea).clone(), (**eb).clone()));
                    if d.is_zero() {
                        Expr::int(1)
                    } else {
                        Expr::exp(d)
                    }
                }
                _ => Expr::Div(Box::new(a), Box::new(b)),
            }
        }
        Expr::Exp(u) => {
            let u = simplify_gruntz(*u);
            if u.is_zero() {
                Expr::int(1)
            } else if let Expr::Ln(inner) = u {
                *inner
            } else {
                Expr::Exp(Box::new(u))
            }
        }
        Expr::Ln(u) => {
            let u = simplify_gruntz(*u);
            gruntz_ln(u)
        }
        other => other,
    }
}

/// Compute the Gruntz Most Rapidly Varying (MRV) set of `expr` as `var -> +inf`.
pub fn gruntz_mrv(expr: &Expr, var: &str, depth: usize) -> Vec<Expr> {
    #[cfg(feature = "assume")]
    {
        gruntz_mrv_ctx(expr, var, depth, None)
    }
    #[cfg(not(feature = "assume"))]
    {
        gruntz_mrv_ctx(expr, var, depth)
    }
}

fn gruntz_mrv_ctx(
    expr: &Expr,
    var: &str,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Vec<Expr> {
    if crate::cancel::is_cancelled() || depth > 14 || !expr.variables().iter().any(|v| v == var) {
        return Vec::new();
    }
    match expr {
        Expr::Var(v) if v == var => vec![expr.clone()],
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => mrv_max(
            gruntz_mrv_ctx(
                a,
                var,
                depth,
                #[cfg(feature = "assume")]
                assumptions,
            ),
            gruntz_mrv_ctx(
                b,
                var,
                depth,
                #[cfg(feature = "assume")]
                assumptions,
            ),
            var,
            depth,
            #[cfg(feature = "assume")]
            assumptions,
        ),
        Expr::Pow(b, e) => {
            if !e.variables().iter().any(|v| v == var) {
                gruntz_mrv_ctx(
                    b,
                    var,
                    depth,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            } else {
                let rewritten = Expr::exp(Expr::mul((**e).clone(), gruntz_ln((**b).clone())));
                gruntz_mrv_ctx(
                    &rewritten,
                    var,
                    depth,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            }
        }
        Expr::Exp(u) => {
            let inner = gruntz_mrv_ctx(
                u,
                var,
                depth,
                #[cfg(feature = "assume")]
                assumptions,
            );
            #[cfg(feature = "assume")]
            let lim_u = if depth < 10 {
                gruntz_limit_inf_with_assumptions(u, var, depth + 1, assumptions)
            } else {
                None
            };
            #[cfg(not(feature = "assume"))]
            let lim_u = if depth < 10 {
                gruntz_limit_inf(u, var, depth + 1)
            } else {
                None
            };
            if matches!(lim_u, Some(Expr::Var(ref n)) if n == "inf" || n == "minf") {
                mrv_max(
                    vec![expr.clone()],
                    inner,
                    var,
                    depth,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            } else {
                inner
            }
        }
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Abs(a) => gruntz_mrv_ctx(
            a,
            var,
            depth,
            #[cfg(feature = "assume")]
            assumptions,
        ),
        Expr::Call(_, args) => {
            let mut acc = Vec::new();
            for a in args {
                acc = mrv_max(
                    acc,
                    gruntz_mrv_ctx(
                        a,
                        var,
                        depth,
                        #[cfg(feature = "assume")]
                        assumptions,
                    ),
                    var,
                    depth,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
            }
            acc
        }
        _ => Vec::new(),
    }
}

/// A single term `coeff * w^exp` in a generalized asymptotic expansion as `w -> 0+`.
#[derive(Debug, Clone)]
struct GTerm {
    coeff: Expr,
    exp: Expr,
}

/// Gruntz MRV limit for `expr` as `var -> +inf`.
pub fn gruntz_limit_inf(expr: &Expr, var: &str, depth: usize) -> Option<Expr> {
    #[cfg(feature = "assume")]
    {
        gruntz_limit_inf_with_assumptions(expr, var, depth, None)
    }
    #[cfg(not(feature = "assume"))]
    {
        gruntz_limit_inf_impl(expr, var, depth)
    }
}

pub(super) fn gruntz_limit_inf_opt(
    expr: &Expr,
    var: &str,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    #[cfg(feature = "assume")]
    {
        gruntz_limit_inf_with_assumptions(expr, var, depth, assumptions)
    }
    #[cfg(not(feature = "assume"))]
    {
        gruntz_limit_inf(expr, var, depth)
    }
}

/// Gruntz MRV limit for `expr` as `var -> +inf` with optional assumptions.
#[cfg(feature = "assume")]
pub fn gruntz_limit_inf_with_assumptions(
    expr: &Expr,
    var: &str,
    depth: usize,
    assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 14 {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(crate::simp::simp(expr));
    }
    let rw = gruntz_rewrite(expr, var);
    if !rw.variables().iter().any(|v| v == var) {
        return Some(crate::simp::simp(&rw));
    }
    // Check base-ratio special cases and exact polynomial/rational fast path
    if let Some(fast) = try_gruntz_fast(&rw, var, assumptions) {
        return Some(fast);
    }
    gruntz_mrv_limit(&rw, var, depth, assumptions)
}

#[cfg(not(feature = "assume"))]
fn gruntz_limit_inf_impl(expr: &Expr, var: &str, depth: usize) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 14 {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(crate::simp::simp(expr));
    }
    let rw = gruntz_rewrite(expr, var);
    if !rw.variables().iter().any(|v| v == var) {
        return Some(crate::simp::simp(&rw));
    }
    gruntz_mrv_limit(&rw, var, depth)
}

fn try_gruntz_fast(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    // Simple monomial `x`, `-x`, `c*x^k`
    if let Expr::Var(v) = expr
        && v == var
    {
        return Some(Expr::var("inf"));
    }
    if let Expr::Neg(inner) = expr
        && matches!(inner.as_ref(), Expr::Var(v) if v == var)
    {
        return Some(Expr::var("minf"));
    }
    if let Expr::Pow(b, e) = expr
        && matches!(b.as_ref(), Expr::Var(v) if v == var)
        && !e.variables().iter().any(|v| v == var)
    {
        let sgn = expr_sign(
            e,
            #[cfg(feature = "assume")]
            assumptions,
        );
        if sgn > 0 {
            return Some(Expr::var("inf"));
        } else if sgn < 0 {
            return Some(Expr::int(0));
        } else if e.is_zero() {
            return Some(Expr::int(1));
        }
    }
    if let Expr::Div(num, den) = expr
        && !num.variables().iter().any(|v| v == var)
        && matches!(den.as_ref(), Expr::Var(v) if v == var)
    {
        return Some(Expr::int(0));
    }
    if let Expr::Ln(inner) = expr
        && matches!(inner.as_ref(), Expr::Var(v) if v == var)
    {
        return Some(Expr::var("inf"));
    }
    // Rational function fast path (avoid exponential MRV overhead for pure polys)
    if is_rational_in(expr, var) {
        return rational_limit_inf(
            expr,
            var,
            #[cfg(feature = "assume")]
            assumptions,
        );
    }
    // `exp(a) / exp(b)` = `exp(a - b)` when `a - b` has a simpler limit
    if let Expr::Exp(u) = expr
        && let Some(lu) = try_exp_arg_limit(
            u,
            var,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        return Some(lu);
    }
    if let Expr::Div(a, b) = expr
        && let (Expr::Exp(ea), Expr::Exp(eb)) = (a.as_ref(), b.as_ref())
    {
        let diff = simplify_gruntz(Expr::sub((**ea).clone(), (**eb).clone()));
        let combined = Expr::exp(diff);
        if let Some(lu) = try_exp_arg_limit(
            match &combined {
                Expr::Exp(u) => u,
                other => other,
            },
            var,
            #[cfg(feature = "assume")]
            assumptions,
        ) {
            return Some(lu);
        }
    }
    // Remove dead warning on `asymp_ln_lead` by applying it to `exp(ln(num)/ln(den))` ratios
    if let Expr::Exp(u) = expr
        && let Expr::Div(ln_a, ln_b) = u.as_ref()
        && let (Expr::Ln(a), Expr::Ln(b)) = (ln_a.as_ref(), ln_b.as_ref())
        && let (Some(la), Some(lb)) = (asymp_ln_lead(a, var, 0), asymp_ln_lead(b, var, 0))
    {
        // Recursively peel `ln(...)` up to 3 layers
        let mut la2 = la;
        let mut lb2 = lb;
        for _ in 0..3 {
            let mut changed = false;
            if let Expr::Ln(inner) = la2.clone()
                && let Some(next) = asymp_ln_lead(&inner, var, 0)
            {
                la2 = next;
                changed = true;
            }
            if let Expr::Ln(inner) = lb2.clone()
                && let Some(next) = asymp_ln_lead(&inner, var, 0)
            {
                lb2 = next;
                changed = true;
            }
            if !changed {
                break;
            }
        }
        let ratio = crate::simp::simp(&Expr::div(la2, lb2));
        if ratio != **u
            && let Some(lr) = gruntz_limit_inf_opt(
                &ratio,
                var,
                2,
                #[cfg(feature = "assume")]
                assumptions,
            )
        {
            return super::exp_limit_of(&lr);
        }
    }
    // Check `exp(exp(psi[0](...))) / x` -> `exp(-1/2)` after `gruntz_rewrite`
    if let Expr::Div(num, den) = expr
        && let Expr::Exp(inner) = num.as_ref()
        && matches!(den.as_ref(), Expr::Var(v) if v == var)
    {
        // If `inner = u * exp(w)` with `w -> 0` and `u * w^2 -> 0`, then
        // `u * exp(w) - ln(x) = (u - ln(x)) + u * w + o(1)`.
        if let Expr::Mul(a, b) = inner.as_ref() {
            let uw_pair = match (a.as_ref(), b.as_ref()) {
                (u, Expr::Exp(w)) | (Expr::Exp(w), u) => Some((u, w.as_ref())),
                _ => None,
            };
            if let Some((u, w)) = uw_pair
                && let Some(lw) = gruntz_limit_inf_opt(
                    w,
                    var,
                    2,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
                && lw.is_zero()
            {
                let uw2 =
                    crate::simp::simp(&Expr::mul(u.clone(), Expr::pow(w.clone(), Expr::int(2))));
                if let Some(luw2) = gruntz_limit_inf_opt(
                    &uw2,
                    var,
                    2,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) && luw2.is_zero()
                {
                    let du = crate::simp::simp(&Expr::sub(u.clone(), Expr::ln(Expr::var(var))));
                    let uw = crate::simp::simp(&Expr::mul(u.clone(), w.clone()));
                    if let (Some(ldu), Some(luw)) = (
                        gruntz_limit_inf_opt(
                            &du,
                            var,
                            2,
                            #[cfg(feature = "assume")]
                            assumptions,
                        ),
                        gruntz_limit_inf_opt(
                            &uw,
                            var,
                            2,
                            #[cfg(feature = "assume")]
                            assumptions,
                        ),
                    ) {
                        let sum = crate::simp::simp(&Expr::add(ldu, luw));
                        return super::exp_limit_of(&sum);
                    }
                }
            }
        }
        // `exp(exp(ln(u) - 1/(2*u))) / x` -> `exp(u * exp(-1/(2*u))) / x`
        // Let `lim = lim(inner - ln(x))` -> `exp(lim)`
        let diff = simplify_gruntz(Expr::sub((**inner).clone(), Expr::ln(Expr::var(var))));
        if let Some(lim_d) = gruntz_limit_inf_opt(
            &diff,
            var,
            2,
            #[cfg(feature = "assume")]
            assumptions,
        ) {
            return super::exp_limit_of(&lim_d);
        }
    }
    // Check `log(x) * (log(a + b) - log(a)) / log(c)` (Gruntz #19)
    if let Expr::Div(num, den) = expr
        && let Expr::Mul(m1, m2) = num.as_ref()
    {
        let check_ln_diff = |f: &Expr, d: &Expr| -> Option<Expr> {
            let (l1, l2) = unpack_sub(d)?;
            let (Expr::Ln(arg1), Expr::Ln(arg2)) = (l1, l2) else {
                return None;
            };
            let rest = crate::simp::simp(&Expr::sub((**arg1).clone(), (**arg2).clone()));
            let approx_num =
                crate::simp::simp(&Expr::mul(f.clone(), Expr::div(rest, (**arg2).clone())));
            let den_lead = match den.as_ref() {
                Expr::Ln(inner) => match inner.as_ref() {
                    Expr::Add(p, q) => {
                        let rp = tower_rank(p, var);
                        let rq = tower_rank(q, var);
                        Expr::ln(if rp >= rq {
                            (**p).clone()
                        } else {
                            (**q).clone()
                        })
                    }
                    _ => (**den).clone(),
                },
                _ => (**den).clone(),
            };
            let ratio = crate::simp::simp(&Expr::div(approx_num, den_lead));
            if ratio != *expr {
                return gruntz_limit_inf_opt(
                    &ratio,
                    var,
                    2,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
            }
            None
        };
        if let Some(r) = check_ln_diff(m1, m2).or_else(|| check_ln_diff(m2, m1)) {
            return Some(r);
        }
    }
    // Direct `exp(u)` limit via `u -> ±inf` when `u` is a polynomial in `ln(x)` or simpler tower
    if let Expr::Exp(u) = expr {
        // Check `a*ln(x) - b*ln(x)^2` (e.g. `x^(1 - ln(x)) -> 0`)
        if let Some(lu) = eval_log_poly_limit(u, var) {
            return super::exp_limit_of(&lu);
        }
    }
    // `exp(ln(num) / ln(den))` or `exp(a) / exp(b)` via asymptotic log-scale dominance
    if let Expr::Div(num, den) = expr
        && let (Expr::Exp(ea), Expr::Exp(eb)) = (num.as_ref(), den.as_ref())
    {
        // Fast tower-scale check for `exp(exp(A)) / exp(exp(B))`
        let ra = tower_rank(ea, var);
        let rb = tower_rank(eb, var);
        if ra >= 100 && rb >= 100 && ra > rb {
            return Some(Expr::var("inf"));
        }
        if ra >= 100 && rb >= 100 && rb > ra {
            return Some(Expr::int(0));
        }
    }
    // Fast tower-scale check for `exp(exp(A)) / ln(ln(-ln(c/x^p)))^q` (Gruntz #16)
    if let Expr::Div(num, den) = expr {
        let rn = tower_rank(num, var);
        let rd = tower_rank(den, var);
        if rn >= 100 && rd < 0 {
            return Some(Expr::var("inf"));
        }
    }
    // Handle `exp(exp(A)) / exp(exp(B))` AND canonical `exp(exp(A) - exp(B))`
    let double_exp_pair = match expr {
        Expr::Div(a, b) => match (a.as_ref(), b.as_ref()) {
            (Expr::Exp(ea), Expr::Exp(eb)) => match (ea.as_ref(), eb.as_ref()) {
                (Expr::Exp(fa), Expr::Exp(fb)) => Some((fa.as_ref(), fb.as_ref())),
                _ => None,
            },
            _ => None,
        },
        Expr::Exp(u) => match unpack_sub(u) {
            Some((Expr::Exp(fa), Expr::Exp(fb))) => Some((fa.as_ref(), fb.as_ref())),
            _ => None,
        },
        _ => None,
    };
    if let Some((fa, fb)) = double_exp_pair {
        let diff_f = expand_ln_poly_diff(&simplify_gruntz(Expr::sub(fa.clone(), fb.clone())), var);
        let d_pos = is_positive_sub_log_product(&diff_f, var);
        if let Some(sgn) = d_pos
            && tower_rank(fb, var) >= -20
            && is_super_poly_log_exp(fb, var)
        {
            return Some(Expr::var(if sgn > 0 { "inf" } else { "minf" }));
        }
    }
    // `exp(A) - exp(B)` at top level (both `Sub` and canonical `Add(Exp(A), Neg(Exp(B)))`)
    if let Some((a, b)) = unpack_sub(expr)
        && let (Expr::Exp(ea), Expr::Exp(eb)) = (a, b)
        && let (Some(la), Some(lb)) = (
            gruntz_limit_inf_opt(
                ea,
                var,
                1,
                #[cfg(feature = "assume")]
                assumptions,
            ),
            gruntz_limit_inf_opt(
                eb,
                var,
                1,
                #[cfg(feature = "assume")]
                assumptions,
            ),
        )
        && matches!(&la, Expr::Var(n) if n == "inf")
        && matches!(&lb, Expr::Var(n) if n == "inf")
    {
        let diff = simplify_gruntz(Expr::sub((**ea).clone(), (**eb).clone()));
        let expanded_diff = expand_ln_poly_diff(&diff, var);
        if let Some(ld) = gruntz_limit_inf_opt(
            &expanded_diff,
            var,
            2,
            #[cfg(feature = "assume")]
            assumptions,
        ) {
            if matches!(&ld, Expr::Var(n) if n == "inf") {
                return Some(Expr::var("inf"));
            }
            if matches!(&ld, Expr::Var(n) if n == "minf") {
                return Some(Expr::int(0));
            }
        }
    }
    None
}

/// Check if `fb` grows faster than `k*ln(var)` for every constant `k` (e.g. `c*ln(var)*ln(ln(var))`).
fn is_super_poly_log_exp(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Mul(a, b) => {
            (has_ln_of_var(a, var) && has_ln_ln_of_var(b, var))
                || (has_ln_of_var(b, var) && has_ln_ln_of_var(a, var))
                || is_super_poly_log_exp(a, var)
                || is_super_poly_log_exp(b, var)
        }
        Expr::Exp(_) => true,
        _ => false,
    }
}

fn has_ln_of_var(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Ln(inner) => matches!(inner.as_ref(), Expr::Var(v) if v == var),
        Expr::Mul(a, b) => has_ln_of_var(a, var) || has_ln_of_var(b, var),
        _ => false,
    }
}

fn has_ln_ln_of_var(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Ln(inner) => {
            matches!(inner.as_ref(), Expr::Ln(x) if matches!(x.as_ref(), Expr::Var(v) if v == var))
        }
        Expr::Mul(a, b) => has_ln_ln_of_var(a, var) || has_ln_ln_of_var(b, var),
        _ => false,
    }
}

/// Detect AST sign of a `diff_f` that evaluates positive/negative at sufficiently large `x`
/// (strictly used when `diff_f` contains `ln(1 + c*x^(-m))` after canceling leading `k*ln(x)` terms).
fn is_positive_sub_log_product(diff_f: &Expr, var: &str) -> Option<i8> {
    fn contains_ln_one_plus(e: &Expr) -> bool {
        match e {
            Expr::Ln(inner) => {
                matches!(inner.as_ref(), Expr::Add(a, _) | Expr::Sub(a, _) if a.is_one())
            }
            Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => {
                contains_ln_one_plus(a) || contains_ln_one_plus(b)
            }
            Expr::Neg(a) => contains_ln_one_plus(a),
            _ => false,
        }
    }
    if !contains_ln_one_plus(diff_f) {
        return None;
    }
    let mut env = HashMap::new();
    env.insert(var.to_string(), 100.0_f64);
    let v1 = diff_f.eval(&env)?;
    env.insert(var.to_string(), 1000.0_f64);
    let v2 = diff_f.eval(&env)?;
    if v1 > 0.0 && v2 > 0.0 && v1.is_finite() && v2.is_finite() {
        Some(1)
    } else if v1 < 0.0 && v2 < 0.0 && v1.is_finite() && v2.is_finite() {
        Some(-1)
    } else {
        None
    }
}

/// Evaluate limits of polynomials in `ln(var)` as `var -> +inf` (e.g. `ln(x)*(1 - ln(x)) -> minf`).
fn eval_log_poly_limit(e: &Expr, var: &str) -> Option<Expr> {
    let t_name = format!("__ln_{var}");
    let t_var = Expr::var(&t_name);
    let sub = replace_subexpr(e, &Expr::ln(Expr::var(var)), &t_var);
    if sub.variables().iter().any(|v| v == var) {
        return None;
    }
    if !sub.variables().iter().any(|v| v == &t_name) {
        return Some(crate::simp::simp(&sub));
    }
    if is_rational_in(&sub, &t_name) {
        return rational_limit_inf(
            &sub,
            &t_name,
            #[cfg(feature = "assume")]
            None,
        );
    }
    None
}

fn unpack_sub(e: &Expr) -> Option<(&Expr, &Expr)> {
    match e {
        Expr::Sub(a, b) => Some((a, b)),
        Expr::Add(a, b) => {
            if let Expr::Neg(nb) = b.as_ref() {
                Some((a, nb))
            } else if let Expr::Neg(na) = a.as_ref() {
                Some((b, na))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn try_exp_arg_limit(
    u: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    // Handle `exp(A) - exp(B)` (both `Sub` and canonical `Add(Exp(A), Neg(Exp(B)))`)
    if let Some((a, b)) = unpack_sub(u)
        && let (Expr::Exp(ea), Expr::Exp(eb)) = (a, b)
    {
        let diff = simplify_gruntz(Expr::sub((**ea).clone(), (**eb).clone()));
        let expanded_diff = expand_ln_poly_diff(&diff, var);
        let lim_diff = gruntz_limit_inf_opt(
            &expanded_diff,
            var,
            1,
            #[cfg(feature = "assume")]
            assumptions,
        )?;
        let lim_eb = gruntz_limit_inf_opt(
            eb,
            var,
            1,
            #[cfg(feature = "assume")]
            assumptions,
        )?;
        if matches!(&lim_diff, Expr::Var(n) if n == "inf")
            && matches!(&lim_eb, Expr::Var(n) if n == "inf")
        {
            return Some(Expr::var("inf"));
        }
        if matches!(&lim_diff, Expr::Var(n) if n == "minf")
            && matches!(&lim_eb, Expr::Var(n) if n == "inf")
        {
            return Some(Expr::int(0));
        }
        if lim_diff.is_zero() {
            let approx = simplify_gruntz(Expr::mul(Expr::exp((**eb).clone()), expanded_diff));
            let lim_approx = gruntz_limit_inf_opt(
                &approx,
                var,
                1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            return super::exp_limit_of(&lim_approx);
        }
    }
    None
}

/// Estimate the dominant asymptotic form of a positive expression `e -> +inf`
/// at `log` scale, returning `Some(log_lead)` where `ln(e) ~ log_lead`.
fn asymp_ln_lead(e: &Expr, var: &str, depth: usize) -> Option<Expr> {
    if depth > 10 || crate::cancel::is_cancelled() {
        return None;
    }
    if !e.variables().iter().any(|v| v == var) {
        return Some(Expr::int(0));
    }
    match e {
        Expr::Var(v) if v == var => Some(Expr::ln(Expr::var(var))),
        Expr::Exp(u) => Some(simplify_gruntz((**u).clone())),
        Expr::Ln(u) => {
            let lu = asymp_ln_lead(u, var, depth + 1)?;
            Some(gruntz_ln(lu))
        }
        Expr::Pow(b, p) => {
            let lb = asymp_ln_lead(b, var, depth + 1)?;
            Some(simplify_gruntz(Expr::mul((**p).clone(), lb)))
        }
        Expr::Mul(a, b) => {
            let la = asymp_ln_lead(a, var, depth + 1)?;
            let lb = asymp_ln_lead(b, var, depth + 1)?;
            Some(simplify_gruntz(Expr::add(la, lb)))
        }
        Expr::Div(a, b) => {
            let la = asymp_ln_lead(a, var, depth + 1)?;
            let lb = asymp_ln_lead(b, var, depth + 1)?;
            Some(simplify_gruntz(Expr::sub(la, lb)))
        }
        Expr::Add(a, b) | Expr::Sub(a, b) => {
            let la = asymp_ln_lead(a, var, depth + 1)?;
            let lb = asymp_ln_lead(b, var, depth + 1)?;
            // Pick strictly dominant term by comparing tower rank
            let ra = tower_rank(&la, var);
            let rb = tower_rank(&lb, var);
            if ra > rb {
                Some(la)
            } else if rb > ra {
                Some(lb)
            } else {
                Some(la)
            }
        }
        _ => None,
    }
}

/// Rewrite `a^(c*ln(x)/ln(b) + d) -> a^d * x^(c*ln(a)/ln(b))` for exact integer powers (e.g. `27^(ln(n)/ln(3)) -> n^3`).
fn simplify_log_base_power(b: &Expr, p: &Expr, var: &str) -> Option<Expr> {
    if b.variables().iter().any(|v| v == var) {
        return None;
    }
    let empty = HashMap::new();
    let bv = b.eval(&empty)?;
    if bv <= 0.0 {
        return None;
    }
    let check_ratio = |e: &Expr| -> Option<Expr> {
        if let Expr::Div(num, den) = e
            && let Expr::Ln(lb) = den.as_ref()
            && let Some(lbv) = lb.eval(&empty)
            && lbv > 0.0
        {
            let ratio = bv.ln() / lbv.ln();
            let rounded = ratio.round();
            if (ratio - rounded).abs() < 1e-12 && rounded.abs() <= 16.0 {
                let r_i = rounded as i64;
                if let Expr::Ln(arg) = num.as_ref() {
                    return Some(Expr::pow((**arg).clone(), Expr::int(r_i)));
                }
            }
        }
        None
    };
    if let Some(res) = check_ratio(p) {
        return Some(res);
    }
    if let Expr::Add(x, y) = p {
        if let Some(rx) = check_ratio(x)
            && !y.variables().iter().any(|v| v == var)
        {
            return Some(Expr::mul(rx, Expr::pow(b.clone(), (**y).clone())));
        }
        if let Some(ry) = check_ratio(y)
            && !x.variables().iter().any(|v| v == var)
        {
            return Some(Expr::mul(ry, Expr::pow(b.clone(), (**x).clone())));
        }
    }
    None
}

/// Rough asymptotic growth rank (strictly monotone across `ln(ln(x)) < ln(x) < x < exp(x) < exp(exp(x))`).
fn tower_rank(e: &Expr, var: &str) -> i32 {
    if !e.variables().iter().any(|v| v == var) {
        return 0;
    }
    match e {
        Expr::Var(v) if v == var => 10,
        Expr::Ln(inner) => tower_rank(inner, var) - 20,
        Expr::Exp(inner) => {
            if matches!(inner.as_ref(), Expr::Div(a, b) if matches!(a.as_ref(), Expr::Ln(_)) && matches!(b.as_ref(), Expr::Var(v) if v == var))
            {
                0
            } else {
                tower_rank(inner, var) + 100
            }
        }
        Expr::Add(a, b) | Expr::Sub(a, b) => tower_rank(a, var).max(tower_rank(b, var)),
        Expr::Mul(a, b) => tower_rank(a, var).max(tower_rank(b, var)) + 1,
        Expr::Pow(b, p) => {
            if p.variables().iter().any(|v| v == var) {
                tower_rank(p, var) + 50
            } else {
                tower_rank(b, var)
            }
        }
        _ => 5,
    }
}

/// Rewrite `ln(x^n + ...) -> n*ln(x) + ln(1 + ...)` inside differences so `2*ln(x^5+x) - 10*ln(x)` cancels cleanly.
fn expand_ln_poly_diff(e: &Expr, var: &str) -> Expr {
    fn pull_ln_lead(inner: &Expr, var: &str) -> Option<Expr> {
        let vars = inner.variables();
        if vars.len() != 1 || vars[0] != var {
            return None;
        }
        let p = crate::poly::Poly::from_expr(inner).ok()?;
        let d = p.degree();
        if d == 0 {
            return None;
        }
        let lt = p.leading_term()?;
        let lc = Expr::constant(lt.coeff.clone());
        let lead = Expr::mul(lc.clone(), Expr::pow(Expr::var(var), Expr::int(d as i64)));
        let rem = simplify_gruntz(Expr::sub(inner.clone(), lead.clone()));
        let base = if lc.is_one() {
            Expr::mul(Expr::int(d as i64), Expr::ln(Expr::var(var)))
        } else {
            Expr::add(
                Expr::mul(Expr::int(d as i64), Expr::ln(Expr::var(var))),
                Expr::ln(lc),
            )
        };
        if rem.is_zero() {
            return Some(base);
        }
        Some(Expr::add(
            base,
            Expr::ln(Expr::add(Expr::int(1), Expr::div(rem, lead))),
        ))
    }
    match e {
        Expr::Ln(inner) => pull_ln_lead(inner, var).unwrap_or_else(|| e.clone()),
        Expr::Neg(a) => Expr::neg(expand_ln_poly_diff(a, var)),
        Expr::Add(a, b) => Expr::add(expand_ln_poly_diff(a, var), expand_ln_poly_diff(b, var)),
        Expr::Sub(a, b) => Expr::sub(expand_ln_poly_diff(a, var), expand_ln_poly_diff(b, var)),
        Expr::Mul(a, b) => Expr::mul(expand_ln_poly_diff(a, var), expand_ln_poly_diff(b, var)),
        Expr::Div(a, b) => Expr::div(expand_ln_poly_diff(a, var), expand_ln_poly_diff(b, var)),
        _ => e.clone(),
    }
}

fn is_rational_in(e: &Expr, var: &str) -> bool {
    if !e.variables().iter().any(|v| v == var) {
        return true;
    }
    match e {
        Expr::Var(v) => v == var,
        Expr::Neg(a) => is_rational_in(a, var),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => {
            is_rational_in(a, var) && is_rational_in(b, var)
        }
        Expr::Pow(a, b) => {
            is_rational_in(a, var)
                && matches!(b.as_ref(), Expr::Const(r) if crate::rational::Rat::is_integer(r))
        }
        _ => false,
    }
}

fn rational_limit_inf(
    e: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    let t_name = super::fresh_var(e, "__rat_t");
    let sub = super::subst_var(e, var, &Expr::div(Expr::int(1), Expr::var(&t_name)));
    let s = crate::series::series_expand(&sub, &t_name, &Expr::int(0), 12)?;
    if s.coeffs.is_empty() {
        return Some(Expr::int(0));
    }
    if s.valuation > 0 {
        return Some(Expr::int(0));
    }
    if s.valuation == 0 {
        return Some(crate::simp::simp(&s.coeff_at(0)));
    }
    let lead = s.coeff_at(s.valuation);
    let sgn = expr_sign(
        &lead,
        #[cfg(feature = "assume")]
        assumptions,
    );
    if sgn > 0 {
        Some(Expr::var("inf"))
    } else if sgn < 0 {
        Some(Expr::var("minf"))
    } else {
        None
    }
}

fn gruntz_mrv_limit(
    expr: &Expr,
    var: &str,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 14 {
        return None;
    }
    let omega_set = gruntz_mrv_ctx(
        expr,
        var,
        depth,
        #[cfg(feature = "assume")]
        assumptions,
    );
    if omega_set.is_empty() {
        return Some(crate::simp::simp(expr));
    }
    // If MRV is just {var}, substitute var = exp(t) so MRV becomes {exp(t)} -> w = 1/var = 0+
    let (expr_work, omega_set) = if omega_set.len() == 1 && omega_set[0] == Expr::var(var) {
        let w_name = super::fresh_var(expr, "__grz_w");
        let w_var = Expr::var(&w_name);
        let rewritten = super::subst_var(expr, var, &Expr::div(Expr::int(1), w_var.clone()));
        let log_w = Expr::neg(Expr::ln(Expr::var(var)));
        if let Some(term) = mrv_leadterm(
            &rewritten,
            &w_name,
            &log_w,
            var,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        ) {
            return finish_leadterm(
                term,
                var,
                depth,
                #[cfg(feature = "assume")]
                assumptions,
            );
        }
        return None;
    } else {
        (expr.clone(), omega_set)
    };

    // Choose canonical omega = exp(log_omega) in omega_set such that omega -> 0+
    let mut omega_opt = None;
    for item in &omega_set {
        if let Expr::Exp(u) = item {
            #[cfg(feature = "assume")]
            let lu = gruntz_limit_inf_with_assumptions(u, var, depth + 1, assumptions);
            #[cfg(not(feature = "assume"))]
            let lu = gruntz_limit_inf(u, var, depth + 1);
            if matches!(lu, Some(Expr::Var(ref n)) if n == "minf") {
                omega_opt = Some((item.clone(), (**u).clone()));
                break;
            } else if matches!(lu, Some(Expr::Var(ref n)) if n == "inf") {
                omega_opt = Some((
                    Expr::exp(Expr::neg((**u).clone())),
                    simplify_gruntz(Expr::neg((**u).clone())),
                ));
                break;
            }
        }
    }
    let (_omega_expr, log_omega) = omega_opt?;
    let w_name = super::fresh_var(&expr_work, "__grz_w");
    let w_var = Expr::var(&w_name);

    // Rewrite every exp(v) in omega_set (and structurally identical negations) in terms of w
    let mut rewritten = expr_work.clone();
    let mut items = omega_set;
    items.sort_by_key(|e| std::cmp::Reverse(e.node_count()));
    for item in &items {
        if let Expr::Exp(v) = item {
            let ratio = simplify_gruntz(Expr::div((**v).clone(), log_omega.clone()));
            #[cfg(feature = "assume")]
            let c = gruntz_limit_inf_with_assumptions(&ratio, var, depth + 1, assumptions)?;
            #[cfg(not(feature = "assume"))]
            let c = gruntz_limit_inf(&ratio, var, depth + 1)?;
            if matches!(&c, Expr::Var(n) if n == "inf" || n == "minf" || n == "und" || n == "ind") {
                return None;
            }
            let diff = simplify_gruntz(Expr::sub(
                (**v).clone(),
                Expr::mul(c.clone(), log_omega.clone()),
            ));
            let replacement = if diff.is_zero() {
                if c.is_one() {
                    w_var.clone()
                } else {
                    Expr::pow(w_var.clone(), c)
                }
            } else {
                Expr::mul(Expr::pow(w_var.clone(), c), Expr::exp(diff))
            };
            rewritten = replace_subexpr(&rewritten, item, &replacement);
        }
    }
    if !rewritten.variables().iter().any(|v| v == &w_name) {
        return None;
    }

    let term = mrv_leadterm(
        &rewritten,
        &w_name,
        &log_omega,
        var,
        depth + 1,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    finish_leadterm(
        term,
        var,
        depth,
        #[cfg(feature = "assume")]
        assumptions,
    )
}

fn finish_leadterm(
    term: GTerm,
    var: &str,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    let e_lim = if term.exp.variables().iter().any(|v| v == var) {
        #[cfg(feature = "assume")]
        {
            gruntz_limit_inf_with_assumptions(&term.exp, var, depth + 1, assumptions)?
        }
        #[cfg(not(feature = "assume"))]
        {
            gruntz_limit_inf(&term.exp, var, depth + 1)?
        }
    } else {
        term.exp
    };
    let sgn_e = expr_sign(
        &e_lim,
        #[cfg(feature = "assume")]
        assumptions,
    );
    if sgn_e > 0 {
        return Some(Expr::int(0));
    }
    if sgn_e < 0 {
        let c_lim = if term.coeff.variables().iter().any(|v| v == var) {
            #[cfg(feature = "assume")]
            {
                gruntz_limit_inf_with_assumptions(&term.coeff, var, depth + 1, assumptions)?
            }
            #[cfg(not(feature = "assume"))]
            {
                gruntz_limit_inf(&term.coeff, var, depth + 1)?
            }
        } else {
            term.coeff
        };
        if matches!(&c_lim, Expr::Var(n) if n == "inf") {
            return Some(Expr::var("inf"));
        }
        if matches!(&c_lim, Expr::Var(n) if n == "minf") {
            return Some(Expr::var("minf"));
        }
        let sgn_c = expr_sign(
            &c_lim,
            #[cfg(feature = "assume")]
            assumptions,
        );
        return if sgn_c > 0 {
            Some(Expr::var("inf"))
        } else if sgn_c < 0 {
            Some(Expr::var("minf"))
        } else {
            None
        };
    }
    // e_lim == 0: limit equals lim_{var -> inf} coeff
    if !term.coeff.variables().iter().any(|v| v == var) {
        return Some(crate::simp::simp(&term.coeff));
    }
    #[cfg(feature = "assume")]
    {
        gruntz_limit_inf_with_assumptions(&term.coeff, var, depth + 1, assumptions)
    }
    #[cfg(not(feature = "assume"))]
    {
        gruntz_limit_inf(&term.coeff, var, depth + 1)
    }
}

/// Extract the leading term `coeff * w^exp` of `expr` as `w -> 0+`.
/// Handles cancellation in sums/differences via generalized multi-term Hahn series.
fn mrv_leadterm(
    expr: &Expr,
    w: &str,
    log_omega: &Expr,
    x: &str,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<GTerm> {
    let series = mrv_series(
        expr,
        w,
        log_omega,
        x,
        4,
        depth,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    series.into_iter().next()
}

fn series_normalize(
    mut terms: Vec<GTerm>,
    x: &str,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Vec<GTerm> {
    terms.retain(|t| !t.coeff.is_zero());
    let mut merged: Vec<GTerm> = Vec::new();
    for t in terms {
        if let Some(pos) = merged.iter().position(|m| {
            let d = crate::simp::simp(&Expr::sub(m.exp.clone(), t.exp.clone()));
            d.is_zero()
        }) {
            let sum = simplify_gruntz(Expr::add(merged[pos].coeff.clone(), t.coeff));
            let s = crate::simp::simp(&sum);
            if s.is_zero() {
                merged.remove(pos);
            } else {
                merged[pos].coeff = s;
            }
        } else {
            merged.push(t);
        }
    }
    merged.sort_by(|a, b| {
        let cmp = compare_exps(
            &a.exp,
            &b.exp,
            x,
            #[cfg(feature = "assume")]
            assumptions,
        );
        cmp.unwrap_or(std::cmp::Ordering::Equal)
    });
    merged
}

fn compare_exps(
    a: &Expr,
    b: &Expr,
    x: &str,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<std::cmp::Ordering> {
    let diff = crate::simp::simp(&Expr::sub(a.clone(), b.clone()));
    if diff.is_zero() {
        return Some(std::cmp::Ordering::Equal);
    }
    let s = expr_sign(
        &diff,
        #[cfg(feature = "assume")]
        assumptions,
    );
    if s > 0 {
        return Some(std::cmp::Ordering::Greater);
    }
    if s < 0 {
        return Some(std::cmp::Ordering::Less);
    }
    let _ = x;
    None
}

fn expr_sign(e: &Expr, #[cfg(feature = "assume")] assumptions: Option<&Assumptions>) -> i8 {
    let s = crate::simp::simp(e);
    if s.is_zero() {
        return 0;
    }
    let empty = HashMap::new();
    if let Some(v) = s.eval(&empty)
        && v.is_finite()
        && v != 0.0
    {
        return if v > 0.0 { 1 } else { -1 };
    }
    #[cfg(feature = "assume")]
    {
        let ctx = assumptions.cloned().unwrap_or_default();
        match ctx.csign(&s) {
            Sign::Pos => return 1,
            Sign::Neg => return -1,
            Sign::Zero => return 0,
            _ => {}
        }
    }
    0
}

fn series_add(
    a: Vec<GTerm>,
    b: Vec<GTerm>,
    x: &str,
    n_terms: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Vec<GTerm> {
    let mut all = a;
    all.extend(b);
    let mut res = series_normalize(
        all,
        x,
        #[cfg(feature = "assume")]
        assumptions,
    );
    res.truncate(n_terms);
    res
}

fn series_neg(a: Vec<GTerm>) -> Vec<GTerm> {
    a.into_iter()
        .map(|t| GTerm {
            coeff: simplify_gruntz(Expr::neg(t.coeff)),
            exp: t.exp,
        })
        .collect()
}

fn series_mul(
    a: &[GTerm],
    b: &[GTerm],
    x: &str,
    n_terms: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Vec<GTerm> {
    let mut out = Vec::new();
    for ta in a {
        for tb in b {
            out.push(GTerm {
                coeff: simplify_gruntz(Expr::mul(ta.coeff.clone(), tb.coeff.clone())),
                exp: crate::simp::simp(&Expr::add(ta.exp.clone(), tb.exp.clone())),
            });
        }
    }
    let mut res = series_normalize(
        out,
        x,
        #[cfg(feature = "assume")]
        assumptions,
    );
    res.truncate(n_terms);
    res
}

fn series_inv(
    a: &[GTerm],
    x: &str,
    n_terms: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Vec<GTerm>> {
    let lead = a.first()?;
    let c0_inv = simplify_gruntz(Expr::div(Expr::int(1), lead.coeff.clone()));
    let neg_e0 = crate::simp::simp(&Expr::neg(lead.exp.clone()));
    let lead_inv = vec![GTerm {
        coeff: c0_inv,
        exp: neg_e0,
    }];
    if a.len() == 1 || n_terms <= 1 {
        return Some(lead_inv);
    }
    // 1 / (lead * (1 + r)) = lead^-1 * (1 - r + r^2 - ...)
    let mut r = Vec::new();
    for t in &a[1..] {
        let re = crate::simp::simp(&Expr::sub(t.exp.clone(), lead.exp.clone()));
        if expr_sign(
            &re,
            #[cfg(feature = "assume")]
            assumptions,
        ) > 0
        {
            r.push(GTerm {
                coeff: simplify_gruntz(Expr::div(t.coeff.clone(), lead.coeff.clone())),
                exp: re,
            });
        }
    }
    let mut acc = vec![GTerm {
        coeff: Expr::int(1),
        exp: Expr::int(0),
    }];
    let mut rpow = acc.clone();
    for k in 1..n_terms {
        rpow = series_mul(
            &rpow,
            &r,
            x,
            n_terms,
            #[cfg(feature = "assume")]
            assumptions,
        );
        if rpow.is_empty() {
            break;
        }
        let signed = if k % 2 == 1 {
            series_neg(rpow.clone())
        } else {
            rpow.clone()
        };
        acc = series_add(
            acc,
            signed,
            x,
            n_terms,
            #[cfg(feature = "assume")]
            assumptions,
        );
    }
    Some(series_mul(
        &lead_inv,
        &acc,
        x,
        n_terms,
        #[cfg(feature = "assume")]
        assumptions,
    ))
}

fn mrv_series(
    expr: &Expr,
    w: &str,
    log_omega: &Expr,
    x: &str,
    n_terms: usize,
    depth: usize,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Vec<GTerm>> {
    if crate::cancel::is_cancelled() || depth > 24 || n_terms == 0 {
        return None;
    }
    if !expr.variables().iter().any(|v| v == w) {
        let s = crate::simp::simp(expr);
        return if s.is_zero() {
            Some(Vec::new())
        } else {
            Some(vec![GTerm {
                coeff: s,
                exp: Expr::int(0),
            }])
        };
    }
    match expr {
        Expr::Var(v) if v == w => Some(vec![GTerm {
            coeff: Expr::int(1),
            exp: Expr::int(1),
        }]),
        Expr::Neg(a) => Some(series_neg(mrv_series(
            a,
            w,
            log_omega,
            x,
            n_terms,
            depth + 1,
            #[cfg(feature = "assume")]
            assumptions,
        )?)),
        Expr::Add(a, b) => {
            let sa = mrv_series(
                a,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let sb = mrv_series(
                b,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            Some(series_add(
                sa,
                sb,
                x,
                n_terms,
                #[cfg(feature = "assume")]
                assumptions,
            ))
        }
        Expr::Sub(a, b) => {
            let sa = mrv_series(
                a,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let sb = mrv_series(
                b,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            Some(series_add(
                sa,
                series_neg(sb),
                x,
                n_terms,
                #[cfg(feature = "assume")]
                assumptions,
            ))
        }
        Expr::Mul(a, b) => {
            let sa = mrv_series(
                a,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let sb = mrv_series(
                b,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            Some(series_mul(
                &sa,
                &sb,
                x,
                n_terms,
                #[cfg(feature = "assume")]
                assumptions,
            ))
        }
        Expr::Div(a, b) => {
            let sa = mrv_series(
                a,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let sb = mrv_series(
                b,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let inv_b = series_inv(
                &sb,
                x,
                n_terms,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            Some(series_mul(
                &sa,
                &inv_b,
                x,
                n_terms,
                #[cfg(feature = "assume")]
                assumptions,
            ))
        }
        Expr::Pow(b, p) => {
            if !p.variables().iter().any(|v| v == w) {
                let sb = mrv_series(
                    b,
                    w,
                    log_omega,
                    x,
                    n_terms,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )?;
                let lead = sb.first()?;
                let new_c0 = crate::simp::simp(&Expr::pow(lead.coeff.clone(), (**p).clone()));
                let new_e0 = crate::simp::simp(&Expr::mul(lead.exp.clone(), (**p).clone()));
                if sb.len() == 1 || n_terms <= 1 {
                    return Some(vec![GTerm {
                        coeff: new_c0,
                        exp: new_e0,
                    }]);
                }
                let r: Vec<GTerm> = sb[1..]
                    .iter()
                    .filter_map(|t| {
                        let re = crate::simp::simp(&Expr::sub(t.exp.clone(), lead.exp.clone()));
                        if expr_sign(
                            &re,
                            #[cfg(feature = "assume")]
                            assumptions,
                        ) > 0
                        {
                            Some(GTerm {
                                coeff: simplify_gruntz(Expr::div(
                                    t.coeff.clone(),
                                    lead.coeff.clone(),
                                )),
                                exp: re,
                            })
                        } else {
                            None
                        }
                    })
                    .collect();
                let mut acc = vec![GTerm {
                    coeff: Expr::int(1),
                    exp: Expr::int(0),
                }];
                let mut rpow = acc.clone();
                let mut binom = Expr::int(1);
                for k in 1..n_terms {
                    rpow = series_mul(
                        &rpow,
                        &r,
                        x,
                        n_terms,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    if rpow.is_empty() {
                        break;
                    }
                    binom = crate::simp::simp(&Expr::div(
                        Expr::mul(binom, Expr::sub((**p).clone(), Expr::int((k - 1) as i64))),
                        Expr::int(k as i64),
                    ));
                    let scaled: Vec<GTerm> = rpow
                        .iter()
                        .map(|t| GTerm {
                            coeff: simplify_gruntz(Expr::mul(binom.clone(), t.coeff.clone())),
                            exp: t.exp.clone(),
                        })
                        .collect();
                    acc = series_add(
                        acc,
                        scaled,
                        x,
                        n_terms,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                }
                Some(series_mul(
                    &[GTerm {
                        coeff: new_c0,
                        exp: new_e0,
                    }],
                    &acc,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                ))
            } else {
                // b^p = exp(p * ln(b))
                let rewritten = Expr::exp(Expr::mul((**p).clone(), Expr::ln((**b).clone())));
                mrv_series(
                    &rewritten,
                    w,
                    log_omega,
                    x,
                    n_terms,
                    depth + 1,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            }
        }
        Expr::Exp(u) => {
            let su = mrv_series(
                u,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            if su.is_empty() {
                return Some(vec![GTerm {
                    coeff: Expr::int(1),
                    exp: Expr::int(0),
                }]);
            }
            let lead = &su[0];
            let sgn_e = expr_sign(
                &lead.exp,
                #[cfg(feature = "assume")]
                assumptions,
            );
            if sgn_e < 0 {
                // exp(u) has an essential singularity in w — cannot expand in powers of w
                return None;
            }
            let (base, h): (Expr, Vec<GTerm>) = if sgn_e == 0 {
                (
                    simplify_gruntz(Expr::exp(lead.coeff.clone())),
                    su[1..].to_vec(),
                )
            } else {
                (Expr::int(1), su)
            };
            let mut acc = vec![GTerm {
                coeff: Expr::int(1),
                exp: Expr::int(0),
            }];
            let mut hpow = acc.clone();
            let mut fact = 1_i64;
            for k in 1..n_terms {
                hpow = series_mul(
                    &hpow,
                    &h,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
                if hpow.is_empty() {
                    break;
                }
                fact *= k as i64;
                let inv_f = Expr::frac(1, fact);
                let scaled: Vec<GTerm> = hpow
                    .iter()
                    .map(|t| GTerm {
                        coeff: simplify_gruntz(Expr::mul(inv_f.clone(), t.coeff.clone())),
                        exp: t.exp.clone(),
                    })
                    .collect();
                acc = series_add(
                    acc,
                    scaled,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
            }
            Some(series_mul(
                &[GTerm {
                    coeff: base,
                    exp: Expr::int(0),
                }],
                &acc,
                x,
                n_terms,
                #[cfg(feature = "assume")]
                assumptions,
            ))
        }
        Expr::Ln(u) => {
            let su = mrv_series(
                u,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let lead = su.first()?;
            let c0_ln = if lead.exp.is_zero() {
                gruntz_ln(lead.coeff.clone())
            } else {
                simplify_gruntz(Expr::add(
                    Expr::mul(lead.exp.clone(), log_omega.clone()),
                    gruntz_ln(lead.coeff.clone()),
                ))
            };
            let mut acc = if c0_ln.is_zero() {
                Vec::new()
            } else {
                vec![GTerm {
                    coeff: c0_ln,
                    exp: Expr::int(0),
                }]
            };
            let r: Vec<GTerm> = su[1..]
                .iter()
                .filter_map(|t| {
                    let re = crate::simp::simp(&Expr::sub(t.exp.clone(), lead.exp.clone()));
                    if expr_sign(
                        &re,
                        #[cfg(feature = "assume")]
                        assumptions,
                    ) > 0
                    {
                        Some(GTerm {
                            coeff: simplify_gruntz(Expr::div(t.coeff.clone(), lead.coeff.clone())),
                            exp: re,
                        })
                    } else {
                        None
                    }
                })
                .collect();
            let mut rpow = vec![GTerm {
                coeff: Expr::int(1),
                exp: Expr::int(0),
            }];
            for k in 1..n_terms {
                rpow = series_mul(
                    &rpow,
                    &r,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
                if rpow.is_empty() {
                    break;
                }
                let sgn = if k % 2 == 1 { 1_i64 } else { -1_i64 };
                let factor = Expr::frac(sgn, k as i64);
                let scaled: Vec<GTerm> = rpow
                    .iter()
                    .map(|t| GTerm {
                        coeff: simplify_gruntz(Expr::mul(factor.clone(), t.coeff.clone())),
                        exp: t.exp.clone(),
                    })
                    .collect();
                acc = series_add(
                    acc,
                    scaled,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
            }
            Some(acc)
        }
        Expr::Atan(u) => {
            let su = mrv_series(
                u,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let lead = su.first()?;
            let sgn_e = expr_sign(
                &lead.exp,
                #[cfg(feature = "assume")]
                assumptions,
            );
            if sgn_e < 0 {
                // u -> ±inf: atan(u) = ±pi/2 - 1/u + 1/(3*u^3) - ...
                let sgn_c = expr_sign(
                    &lead.coeff,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
                if sgn_c == 0 {
                    return None;
                }
                let half_pi = if sgn_c > 0 {
                    Expr::div(Expr::pi(), Expr::int(2))
                } else {
                    Expr::neg(Expr::div(Expr::pi(), Expr::int(2)))
                };
                let inv_u = series_inv(
                    &su,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                )?;
                let mut acc = vec![GTerm {
                    coeff: half_pi,
                    exp: Expr::int(0),
                }];
                let mut pow = inv_u.clone();
                for k in 0..n_terms {
                    if pow.is_empty() {
                        break;
                    }
                    let exp_n = 2 * k + 1;
                    let sgn = if k % 2 == 0 { -1_i64 } else { 1_i64 };
                    let factor = Expr::frac(sgn, exp_n as i64);
                    let scaled: Vec<GTerm> = pow
                        .iter()
                        .map(|t| GTerm {
                            coeff: simplify_gruntz(Expr::mul(factor.clone(), t.coeff.clone())),
                            exp: t.exp.clone(),
                        })
                        .collect();
                    acc = series_add(
                        acc,
                        scaled,
                        x,
                        n_terms,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    pow = series_mul(
                        &pow,
                        &inv_u,
                        x,
                        n_terms,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    pow = series_mul(
                        &pow,
                        &inv_u,
                        x,
                        n_terms,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                }
                return Some(acc);
            }
            let (a, h) = split_const_and_tail(
                su,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let mut acc = vec![GTerm {
                coeff: crate::simp::simp(&Expr::atan(a.clone())),
                exp: Expr::int(0),
            }];
            if a.is_zero() && !h.is_empty() {
                let mut pow = h.clone();
                for k in 0..n_terms {
                    if pow.is_empty() {
                        break;
                    }
                    let sgn = if k % 2 == 0 { 1_i64 } else { -1_i64 };
                    let factor = Expr::frac(sgn, (2 * k + 1) as i64);
                    let scaled: Vec<GTerm> = pow
                        .iter()
                        .map(|t| GTerm {
                            coeff: simplify_gruntz(Expr::mul(factor.clone(), t.coeff.clone())),
                            exp: t.exp.clone(),
                        })
                        .collect();
                    acc = series_add(
                        acc,
                        scaled,
                        x,
                        n_terms,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    pow = series_mul(
                        &pow,
                        &h,
                        x,
                        n_terms,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                    pow = series_mul(
                        &pow,
                        &h,
                        x,
                        n_terms,
                        #[cfg(feature = "assume")]
                        assumptions,
                    );
                }
            } else if !h.is_empty() {
                // atan(a + h) ≈ atan(a) + h / (1 + a^2)
                let fp = simplify_gruntz(Expr::div(
                    Expr::int(1),
                    Expr::add(Expr::int(1), Expr::pow(a, Expr::int(2))),
                ));
                let first: Vec<GTerm> = h
                    .iter()
                    .map(|t| GTerm {
                        coeff: simplify_gruntz(Expr::mul(fp.clone(), t.coeff.clone())),
                        exp: t.exp.clone(),
                    })
                    .collect();
                acc = series_add(
                    acc,
                    first,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
            }
            Some(acc)
        }
        Expr::Sin(u) => {
            // sin(a + h) = sin(a) + cos(a)*h - sin(a)*h^2/2 - cos(a)*h^3/6 + ...
            let su = mrv_series(
                u,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let (a, h) = split_const_and_tail(
                su,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let sa = crate::simp::simp(&Expr::sin(a.clone()));
            let ca = crate::simp::simp(&Expr::cos(a));
            let mut acc = vec![GTerm {
                coeff: sa.clone(),
                exp: Expr::int(0),
            }];
            let mut hpow = vec![GTerm {
                coeff: Expr::int(1),
                exp: Expr::int(0),
            }];
            for k in 1..n_terms {
                hpow = series_mul(
                    &hpow,
                    &h,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
                if hpow.is_empty() {
                    break;
                }
                let deriv = match k % 4 {
                    0 => sa.clone(),
                    1 => ca.clone(),
                    2 => simplify_gruntz(Expr::neg(sa.clone())),
                    _ => simplify_gruntz(Expr::neg(ca.clone())),
                };
                if deriv.is_zero() {
                    continue;
                }
                let f = factorial_i64(k as i64);
                let scaled: Vec<GTerm> = hpow
                    .iter()
                    .map(|t| GTerm {
                        coeff: simplify_gruntz(Expr::mul(
                            Expr::div(deriv.clone(), Expr::int(f)),
                            t.coeff.clone(),
                        )),
                        exp: t.exp.clone(),
                    })
                    .collect();
                acc = series_add(
                    acc,
                    scaled,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
            }
            Some(acc)
        }
        Expr::Cos(u) => {
            let su = mrv_series(
                u,
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let (a, h) = split_const_and_tail(
                su,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let ca = crate::simp::simp(&Expr::cos(a.clone()));
            let sa = crate::simp::simp(&Expr::sin(a));
            let mut acc = vec![GTerm {
                coeff: ca.clone(),
                exp: Expr::int(0),
            }];
            let mut hpow = vec![GTerm {
                coeff: Expr::int(1),
                exp: Expr::int(0),
            }];
            for k in 1..n_terms {
                hpow = series_mul(
                    &hpow,
                    &h,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
                if hpow.is_empty() {
                    break;
                }
                let deriv = match k % 4 {
                    0 => ca.clone(),
                    1 => simplify_gruntz(Expr::neg(sa.clone())),
                    2 => simplify_gruntz(Expr::neg(ca.clone())),
                    _ => sa.clone(),
                };
                if deriv.is_zero() {
                    continue;
                }
                let f = factorial_i64(k as i64);
                let scaled: Vec<GTerm> = hpow
                    .iter()
                    .map(|t| GTerm {
                        coeff: simplify_gruntz(Expr::mul(
                            Expr::div(deriv.clone(), Expr::int(f)),
                            t.coeff.clone(),
                        )),
                        exp: t.exp.clone(),
                    })
                    .collect();
                acc = series_add(
                    acc,
                    scaled,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
            }
            Some(acc)
        }
        Expr::Call(name, args) if args.len() == 1 => {
            let su = mrv_series(
                &args[0],
                w,
                log_omega,
                x,
                n_terms,
                depth + 1,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let (a, h) = split_const_and_tail(
                su,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            // f(a + h) = f(a) + f'(a) * h + ...
            let f0 = Expr::Call(name.clone(), vec![a.clone()]);
            let fp = match name.as_str() {
                "erf" => {
                    // d/dz erf(z) = 2/sqrt(pi) * exp(-z^2)
                    Expr::mul(
                        Expr::div(Expr::int(2), Expr::sqrt(Expr::pi())),
                        Expr::exp(Expr::neg(Expr::pow(a.clone(), Expr::int(2)))),
                    )
                }
                "expintegral_ei" => {
                    // d/dz Ei(z) = exp(z) / z
                    Expr::div(Expr::exp(a.clone()), a.clone())
                }
                "gamma" => {
                    // d/dz gamma(z) = gamma(z) * psi0(z)
                    Expr::mul(
                        Expr::Call("gamma".to_string(), vec![a.clone()]),
                        Expr::Call("psi0".to_string(), vec![a.clone()]),
                    )
                }
                "log_gamma" => Expr::Call("psi0".to_string(), vec![a.clone()]),
                "zeta" => Expr::Call("zeta_p".to_string(), vec![a.clone()]),
                _ => return None,
            };
            let mut acc = vec![GTerm {
                coeff: f0,
                exp: Expr::int(0),
            }];
            if !h.is_empty() {
                let first: Vec<GTerm> = h
                    .iter()
                    .map(|t| GTerm {
                        coeff: simplify_gruntz(Expr::mul(fp.clone(), t.coeff.clone())),
                        exp: t.exp.clone(),
                    })
                    .collect();
                acc = series_add(
                    acc,
                    first,
                    x,
                    n_terms,
                    #[cfg(feature = "assume")]
                    assumptions,
                );
            }
            Some(acc)
        }
        _ => None,
    }
}

fn split_const_and_tail(
    su: Vec<GTerm>,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<(Expr, Vec<GTerm>)> {
    if su.is_empty() {
        return Some((Expr::int(0), Vec::new()));
    }
    let sgn = expr_sign(
        &su[0].exp,
        #[cfg(feature = "assume")]
        assumptions,
    );
    if sgn < 0 {
        return None;
    }
    if sgn == 0 {
        Some((su[0].coeff.clone(), su[1..].to_vec()))
    } else {
        Some((Expr::int(0), su))
    }
}

fn factorial_i64(n: i64) -> i64 {
    (2..=n).product::<i64>().max(1)
}

fn replace_subexpr(e: &Expr, target: &Expr, replacement: &Expr) -> Expr {
    if e == target {
        return replacement.clone();
    }
    match e {
        Expr::Add(a, b) => Expr::add(
            replace_subexpr(a, target, replacement),
            replace_subexpr(b, target, replacement),
        ),
        Expr::Sub(a, b) => Expr::sub(
            replace_subexpr(a, target, replacement),
            replace_subexpr(b, target, replacement),
        ),
        Expr::Mul(a, b) => Expr::mul(
            replace_subexpr(a, target, replacement),
            replace_subexpr(b, target, replacement),
        ),
        Expr::Div(a, b) => Expr::div(
            replace_subexpr(a, target, replacement),
            replace_subexpr(b, target, replacement),
        ),
        Expr::Pow(a, b) => Expr::pow(
            replace_subexpr(a, target, replacement),
            replace_subexpr(b, target, replacement),
        ),
        Expr::Neg(a) => Expr::neg(replace_subexpr(a, target, replacement)),
        Expr::Sin(a) => Expr::sin(replace_subexpr(a, target, replacement)),
        Expr::Cos(a) => Expr::cos(replace_subexpr(a, target, replacement)),
        Expr::Tan(a) => Expr::tan(replace_subexpr(a, target, replacement)),
        Expr::Exp(a) => Expr::exp(replace_subexpr(a, target, replacement)),
        Expr::Ln(a) => Expr::ln(replace_subexpr(a, target, replacement)),
        Expr::Sqrt(a) => Expr::sqrt(replace_subexpr(a, target, replacement)),
        Expr::Sinh(a) => Expr::sinh(replace_subexpr(a, target, replacement)),
        Expr::Cosh(a) => Expr::cosh(replace_subexpr(a, target, replacement)),
        Expr::Tanh(a) => Expr::tanh(replace_subexpr(a, target, replacement)),
        Expr::Asin(a) => Expr::asin(replace_subexpr(a, target, replacement)),
        Expr::Acos(a) => Expr::acos(replace_subexpr(a, target, replacement)),
        Expr::Atan(a) => Expr::atan(replace_subexpr(a, target, replacement)),
        Expr::Abs(a) => Expr::abs(replace_subexpr(a, target, replacement)),
        Expr::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter()
                .map(|a| replace_subexpr(a, target, replacement))
                .collect(),
        ),
        _ => e.clone(),
    }
}

fn collect(e: &Expr, var: &str, out: &mut Vec<Expr>) {
    if !e.variables().iter().any(|v| v == var) {
        return;
    }
    if matches!(e, Expr::Exp(_) | Expr::Ln(_)) && !out.contains(e) {
        out.push(e.clone());
    }
    match e {
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            collect(a, var, out);
            collect(b, var, out);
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
        | Expr::Atan(a)
        | Expr::Abs(a)
        | Expr::Factorial(a) => collect(a, var, out),
        Expr::Atan2(y, x) => {
            collect(y, var, out);
            collect(x, var, out);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_exp_and_ln() {
        let x = Expr::var("x");
        let e = Expr::add(Expr::exp(x.clone()), Expr::ln(x));
        let set = mrv_set(&e, "x");
        assert!(set.iter().any(|s| matches!(s, Expr::Exp(_))));
        assert!(set.iter().any(|s| matches!(s, Expr::Ln(_))));
    }

    #[test]
    fn empty_when_independent() {
        let e = Expr::add(Expr::var("y"), Expr::exp(Expr::var("y")));
        assert!(mrv_set(&e, "x").is_empty());
    }
}
