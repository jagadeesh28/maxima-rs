//! Special integral / Laplace transform engine `specint` (port of Maxima `src/hypgeo.lisp`).
//!
//! Computes $\int_0^\infty e^{-s t} f(t)\,dt$ symbolically for powers, exponentials,
//! trig/hyperbolic functions, Bessel functions, error functions, incomplete Gamma,
//! logarithms, and orthogonal polynomials.

use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use crate::simp::{SimpContext, simp_with_ctx};
use crate::specfn::SpecialFnKind;

fn simp(e: Expr) -> Expr {
    simp_with_ctx(&e, &SimpContext::default())
}

fn has_var(e: &Expr, v: &str) -> bool {
    e.variables().iter().any(|x| x == v)
}

/// Flatten a product tree into multiplicative factors.
fn flatten_mul(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Mul(a, b) => {
            flatten_mul(a, out);
            flatten_mul(b, out);
        }
        Expr::Neg(a) => {
            out.push(Expr::int(-1));
            flatten_mul(a, out);
        }
        _ => out.push(e.clone()),
    }
}

/// Extract `(s_expr, rest_integrand)` from `exp(-s*t) * rest(t)`.
/// Handles `exp(-s*t)`, `exp(-(a+s)*t)`, `exp(-s*t)*exp(-a*t)`, and top-level `/const`.
fn extract_exp_st(expr: &Expr, t: &str) -> Option<(Expr, Expr)> {
    let mut factors = Vec::new();
    flatten_mul(expr, &mut factors);

    let mut s_acc = Expr::int(0);
    let mut rest_factors = Vec::new();
    let mut found_exp = false;

    let mut i = 0;
    while i < factors.len() {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let f = factors[i].clone();
        i += 1;
        if let Expr::Div(num, den) = &f
            && (!has_var(den, t)
                || matches!(
                    num.as_ref(),
                    Expr::Exp(_) | Expr::Mul(_, _) | Expr::Div(_, _)
                )
                || matches!(num.as_ref(), Expr::Pow(b, _) if matches!(b.as_ref(), Expr::E)))
        {
            rest_factors.push(Expr::div(Expr::int(1), (**den).clone()));
            flatten_mul(num, &mut factors);
            continue;
        }
        let exp_arg = match &f {
            Expr::Exp(a) => Some((**a).clone()),
            Expr::Pow(b, e) if matches!(b.as_ref(), Expr::E) => Some((**e).clone()),
            _ => None,
        };
        if let Some(arg) = exp_arg
            && let Some((coeff, constant_part)) = extract_linear_in_t(&arg, t)
        {
            found_exp = true;
            s_acc = Expr::sub(s_acc, coeff);
            if !constant_part.is_zero() {
                rest_factors.push(Expr::exp(constant_part));
            }
            continue;
        }
        rest_factors.push(f);
    }

    if !found_exp {
        return None;
    }

    let rest = if rest_factors.is_empty() {
        Expr::int(1)
    } else {
        rest_factors
            .into_iter()
            .reduce(Expr::mul)
            .unwrap_or_else(|| Expr::int(1))
    };
    Some((simp(s_acc), simp(rest)))
}

/// Extract `(a, b)` from `a*t + b` where `a, b` are free of `t` (with `a, b` simplified so `0*x == 0`).
fn extract_linear_in_t(expr: &Expr, t: &str) -> Option<(Expr, Expr)> {
    let (a, b) = extract_linear_in_t_raw(expr, t)?;
    Some((simp(a), simp(b)))
}

fn extract_linear_in_t_raw(expr: &Expr, t: &str) -> Option<(Expr, Expr)> {
    if !has_var(expr, t) {
        return Some((Expr::int(0), expr.clone()));
    }
    match expr {
        Expr::Var(v) if v == t => Some((Expr::int(1), Expr::int(0))),
        Expr::Neg(a) => {
            let (c, b) = extract_linear_in_t_raw(a, t)?;
            Some((Expr::neg(c), Expr::neg(b)))
        }
        Expr::Add(a, b) => {
            let (ca, ba) = extract_linear_in_t_raw(a, t)?;
            let (cb, bb) = extract_linear_in_t_raw(b, t)?;
            Some((Expr::add(ca, cb), Expr::add(ba, bb)))
        }
        Expr::Sub(a, b) => {
            let (ca, ba) = extract_linear_in_t_raw(a, t)?;
            let (cb, bb) = extract_linear_in_t_raw(b, t)?;
            Some((Expr::sub(ca, cb), Expr::sub(ba, bb)))
        }
        Expr::Mul(a, b) => {
            if !has_var(a, t) {
                let (cb, bb) = extract_linear_in_t_raw(b, t)?;
                return Some((Expr::mul((**a).clone(), cb), Expr::mul((**a).clone(), bb)));
            }
            if !has_var(b, t) {
                let (ca, ba) = extract_linear_in_t_raw(a, t)?;
                return Some((Expr::mul((**b).clone(), ca), Expr::mul((**b).clone(), ba)));
            }
            None
        }
        Expr::Div(a, b) if !has_var(b, t) => {
            let (ca, ba) = extract_linear_in_t_raw(a, t)?;
            Some((Expr::div(ca, (**b).clone()), Expr::div(ba, (**b).clone())))
        }
        _ => None,
    }
}

/// Evaluate exact gamma(z) or leave symbolic, simplifying gamma(n+1) = n! etc.
fn simp_gamma(z: Expr) -> Expr {
    let zs = simp(z);
    if let Some(g) = crate::specfn::gamma::gamma_eval(&zs) {
        return simp(g);
    }
    Expr::special_fn(SpecialFnKind::Gamma, vec![zs])
}

/// Compute `specint(expr, t)` matching Maxima 5.50 `src/hypgeo.lisp`.
pub fn specint(expr: &Expr, t: &str) -> Option<Expr> {
    specint_impl(expr, t, true)
}

/// Compute `specint(expr, t)` without falling back to `transform::laplace` (prevents recursion cycle).
pub fn specint_no_laplace_fallback(expr: &Expr, t: &str) -> Option<Expr> {
    specint_impl(expr, t, false)
}

/// Expand `cosh(x)` -> `(e^x + e^(-x))/2` and `sinh(x)` -> `(e^x - e^(-x))/2` when multiplied by trig.
fn expand_hyp_in_products(e: &Expr) -> Expr {
    match e {
        Expr::Cosh(a) => Expr::div(
            Expr::add(
                Expr::exp((**a).clone()),
                Expr::exp(Expr::neg((**a).clone())),
            ),
            Expr::int(2),
        ),
        Expr::Sinh(a) => Expr::div(
            Expr::sub(
                Expr::exp((**a).clone()),
                Expr::exp(Expr::neg((**a).clone())),
            ),
            Expr::int(2),
        ),
        Expr::Mul(a, b) => Expr::mul(expand_hyp_in_products(a), expand_hyp_in_products(b)),
        Expr::Div(a, b) => Expr::div(expand_hyp_in_products(a), (**b).clone()),
        Expr::Add(a, b) => Expr::add(expand_hyp_in_products(a), expand_hyp_in_products(b)),
        Expr::Sub(a, b) => Expr::sub(expand_hyp_in_products(a), expand_hyp_in_products(b)),
        Expr::Neg(a) => Expr::neg(expand_hyp_in_products(a)),
        _ => e.clone(),
    }
}

fn contains_trig_and_hyp(e: &Expr) -> bool {
    fn has_trig(x: &Expr) -> bool {
        match x {
            Expr::Sin(_) | Expr::Cos(_) => true,
            Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => {
                has_trig(a) || has_trig(b)
            }
            Expr::Neg(a) => has_trig(a),
            _ => false,
        }
    }
    fn has_hyp(x: &Expr) -> bool {
        match x {
            Expr::Sinh(_) | Expr::Cosh(_) => true,
            Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => {
                has_hyp(a) || has_hyp(b)
            }
            Expr::Neg(a) => has_hyp(a),
            _ => false,
        }
    }
    has_trig(e) && has_hyp(e)
}

fn specint_impl(expr: &Expr, t: &str, allow_laplace_fallback: bool) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let e = simp(expr.clone());
    if e.is_zero() {
        return Some(Expr::int(0));
    }

    // Rewrite products of trig * hyperbolic into trig * exp so frequency shift handles them!
    if contains_trig_and_hyp(&e) {
        let rewritten = expand_hyp_in_products(&e);
        if rewritten != e {
            return specint_impl(&rewritten, t, allow_laplace_fallback);
        }
    }

    // Linearity over sums
    match &e {
        Expr::Add(a, b) => {
            let ra = specint_impl(a, t, allow_laplace_fallback)?;
            let rb = specint_impl(b, t, allow_laplace_fallback)?;
            return Some(simp(Expr::add(ra, rb)));
        }
        Expr::Sub(a, b) => {
            let ra = specint_impl(a, t, allow_laplace_fallback)?;
            let rb = specint_impl(b, t, allow_laplace_fallback)?;
            return Some(simp(Expr::sub(ra, rb)));
        }
        Expr::Neg(a) => {
            return specint_impl(a, t, allow_laplace_fallback).map(|r| simp(Expr::neg(r)));
        }
        _ => {}
    }

    // Also handle top-level c / d where d is free of t
    if let Expr::Div(num, den) = &e
        && !has_var(den, t)
    {
        let rn = specint_impl(num, t, allow_laplace_fallback)?;
        return Some(simp(Expr::div(rn, (**den).clone())));
    }

    // Extract exp(-s*t) factor
    let (s, f) = extract_exp_st(&e, t)?;
    if s.is_zero() {
        return None;
    }

    // Expand products with sums inside f so e.g. e^(-s*t) * (sin(a*t) - a*t*cos(a*t)) splits linearly!
    if matches!(
        &f,
        Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Mul(_, _) | Expr::Div(_, _)
    ) {
        let f_exp = match &f {
            Expr::Div(num, den) if !has_var(den, t) => {
                let n_exp = crate::poly::expand(num);
                if matches!(&n_exp, Expr::Add(_, _) | Expr::Sub(_, _)) {
                    let neg_st = Expr::exp(Expr::neg(Expr::mul(s.clone(), Expr::var(t))));
                    let rn = specint_impl(&Expr::mul(neg_st, n_exp), t, allow_laplace_fallback)?;
                    return Some(simp(Expr::div(rn, (**den).clone())));
                }
                f.clone()
            }
            _ => crate::poly::expand(&f),
        };
        if matches!(&f_exp, Expr::Add(_, _) | Expr::Sub(_, _)) {
            let neg_st = Expr::exp(Expr::neg(Expr::mul(s.clone(), Expr::var(t))));
            return match f_exp {
                Expr::Add(a, b) => {
                    let ra =
                        specint_impl(&Expr::mul(neg_st.clone(), *a), t, allow_laplace_fallback)?;
                    let rb = specint_impl(&Expr::mul(neg_st, *b), t, allow_laplace_fallback)?;
                    Some(simp(Expr::add(ra, rb)))
                }
                Expr::Sub(a, b) => {
                    let ra =
                        specint_impl(&Expr::mul(neg_st.clone(), *a), t, allow_laplace_fallback)?;
                    let rb = specint_impl(&Expr::mul(neg_st, *b), t, allow_laplace_fallback)?;
                    Some(simp(Expr::sub(ra, rb)))
                }
                _ => unreachable!(),
            };
        }
    }

    // Pull out constant factors independent of t
    let (coeff, core) = split_const_factor(&f, t);
    let res = specint_core(&core, t, &s, allow_laplace_fallback)?;
    Some(simp(Expr::mul(coeff, res)))
}

fn split_const_factor(expr: &Expr, t: &str) -> (Expr, Expr) {
    let mut factors = Vec::new();
    flatten_mul(expr, &mut factors);
    let mut consts = Vec::new();
    let mut vars = Vec::new();
    let mut i = 0;
    while i < factors.len() {
        if crate::cancel::is_cancelled() {
            break;
        }
        let f = factors[i].clone();
        i += 1;
        if let Expr::Neg(inner) = &f {
            consts.push(Expr::int(-1));
            flatten_mul(inner, &mut factors);
            continue;
        }
        if let Expr::Div(num, den) = &f {
            if !has_var(den, t) {
                consts.push(Expr::div(Expr::int(1), (**den).clone()));
                flatten_mul(num, &mut factors);
                continue;
            }
            if matches!(den.as_ref(), Expr::Mul(_, _)) {
                let mut df = Vec::new();
                flatten_mul(den, &mut df);
                let mut d_const = Vec::new();
                let mut d_var = Vec::new();
                for d in df {
                    if has_var(&d, t) {
                        d_var.push(d);
                    } else {
                        d_const.push(d);
                    }
                }
                if !d_const.is_empty() {
                    let dc = d_const
                        .into_iter()
                        .reduce(Expr::mul)
                        .unwrap_or_else(|| Expr::int(1));
                    consts.push(Expr::div(Expr::int(1), dc));
                    if let Some(dv) = d_var.into_iter().reduce(Expr::mul) {
                        vars.push(Expr::div(Expr::int(1), dv));
                    }
                    flatten_mul(num, &mut factors);
                    continue;
                }
            }
            if !num.is_one() && !has_var(num, t) {
                consts.push((**num).clone());
                vars.push(Expr::div(Expr::int(1), (**den).clone()));
                continue;
            }
            if matches!(num.as_ref(), Expr::Mul(_, _)) {
                let mut nf = Vec::new();
                flatten_mul(num, &mut nf);
                let mut n_const = Vec::new();
                let mut n_var = Vec::new();
                for n in nf {
                    if has_var(&n, t) {
                        n_var.push(n);
                    } else {
                        n_const.push(n);
                    }
                }
                if !n_const.is_empty() {
                    let nc = n_const
                        .into_iter()
                        .reduce(Expr::mul)
                        .unwrap_or_else(|| Expr::int(1));
                    consts.push(nc);
                    let nv = n_var
                        .into_iter()
                        .reduce(Expr::mul)
                        .unwrap_or_else(|| Expr::int(1));
                    vars.push(Expr::div(nv, (**den).clone()));
                    continue;
                }
            }
        }
        if let Expr::Pow(base, exp) = &f
            && !has_var(exp, t)
            && let Expr::Div(num, den) = base.as_ref()
            && !has_var(den, t)
            && has_var(num, t)
        {
            consts.push(Expr::pow((**den).clone(), simp(Expr::neg((**exp).clone()))));
            factors.push(Expr::pow((**num).clone(), (**exp).clone()));
            continue;
        }
        if let Expr::Pow(base, exp) = &f
            && !has_var(exp, t)
            && let Expr::Mul(a, b) = base.as_ref()
        {
            let mut bf = Vec::new();
            flatten_mul(base, &mut bf);
            let mut bc = Vec::new();
            let mut bv = Vec::new();
            for item in bf {
                if let Expr::Div(num, den) = &item
                    && !has_var(den, t)
                {
                    bc.push(Expr::div(Expr::int(1), (**den).clone()));
                    if has_var(num, t) {
                        bv.push((**num).clone());
                    } else {
                        bc.push((**num).clone());
                    }
                } else if has_var(&item, t) {
                    bv.push(item);
                } else {
                    bc.push(item);
                }
            }
            if !bc.is_empty() && !bv.is_empty() {
                let _ = (a, b);
                let c_part = bc
                    .into_iter()
                    .reduce(Expr::mul)
                    .unwrap_or_else(|| Expr::int(1));
                let v_part = bv
                    .into_iter()
                    .reduce(Expr::mul)
                    .unwrap_or_else(|| Expr::int(1));
                consts.push(Expr::pow(c_part, (**exp).clone()));
                vars.push(Expr::pow(v_part, (**exp).clone()));
                continue;
            }
        }
        if has_var(&f, t) {
            vars.push(f);
        } else {
            consts.push(f);
        }
    }
    let c = consts
        .into_iter()
        .reduce(Expr::mul)
        .unwrap_or_else(|| Expr::int(1));
    let v = vars
        .into_iter()
        .reduce(Expr::mul)
        .unwrap_or_else(|| Expr::int(1));
    (simp(c), simp(v))
}

/// Core Laplace transform table for `L{core(t)}(s)` = `∫_0^∞ e^{-s t} core(t) dt`.
fn specint_core(core: &Expr, t: &str, s: &Expr, allow_laplace_fallback: bool) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    // 1. Constant: L{1} = 1/s
    if !has_var(core, t) {
        return Some(simp(Expr::div(core.clone(), s.clone())));
    }

    // 2. t => 1/s^2
    if matches!(core, Expr::Var(v) if v == t) {
        return Some(simp(Expr::div(
            Expr::int(1),
            Expr::pow(s.clone(), Expr::int(2)),
        )));
    }

    // 3. t^a => gamma(a+1) / s^(a+1)
    if let Expr::Pow(base, exp) = core
        && matches!(base.as_ref(), Expr::Var(v) if v == t)
        && !has_var(exp, t)
    {
        let ap1 = simp(Expr::add((**exp).clone(), Expr::int(1)));
        return Some(simp(Expr::div(
            simp_gamma(ap1.clone()),
            Expr::pow(s.clone(), ap1),
        )));
    }
    if let Expr::Sqrt(inner) = core {
        if matches!(inner.as_ref(), Expr::Var(v) if v == t) {
            let three_half = Expr::constant(BigRational::new(3.into(), 2.into()));
            return Some(simp(Expr::div(
                simp_gamma(three_half.clone()),
                Expr::pow(s.clone(), three_half),
            )));
        }
        // sqrt(a * t) = sqrt(a) * sqrt(t)
        if let Expr::Mul(a, b) = inner.as_ref() {
            for (c, v_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                if !has_var(c, t) && matches!(v_side, Expr::Var(v) if v == t) {
                    let three_half = Expr::constant(BigRational::new(3.into(), 2.into()));
                    return Some(simp(Expr::mul(
                        Expr::sqrt(c.clone()),
                        Expr::div(
                            simp_gamma(three_half.clone()),
                            Expr::pow(s.clone(), three_half),
                        ),
                    )));
                }
            }
        }
        // sqrt(t / a) = sqrt(t) / sqrt(a)
        if let Expr::Div(num, den) = inner.as_ref()
            && !has_var(den, t)
            && matches!(num.as_ref(), Expr::Var(v) if v == t)
        {
            let three_half = Expr::constant(BigRational::new(3.into(), 2.into()));
            return Some(simp(Expr::div(
                simp_gamma(three_half.clone()),
                Expr::mul(
                    Expr::sqrt((**den).clone()),
                    Expr::pow(s.clone(), three_half),
                ),
            )));
        }
    }

    // 3b. Pure product of powers of t: e.g. t / sqrt(t) = t^(1/2)
    if matches!(core, Expr::Mul(_, _)) {
        let mut factors = Vec::new();
        flatten_mul(core, &mut factors);
        let mut exp_sum = Expr::int(0);
        let mut all_t_pow = true;
        for f in &factors {
            if let Some(p) = extract_t_power(f, t) {
                exp_sum = Expr::add(exp_sum, p);
            } else {
                all_t_pow = false;
                break;
            }
        }
        if all_t_pow {
            let a = simp(exp_sum);
            let ap1 = simp(Expr::add(a, Expr::int(1)));
            return Some(simp(Expr::div(
                simp_gamma(ap1.clone()),
                Expr::pow(s.clone(), ap1),
            )));
        }
    }

    // 4. 1 / t^a or 1 / sqrt(t) or 1 / sqrt(a * t)
    if let Expr::Div(num, den) = core
        && !has_var(num, t)
    {
        if let Expr::Sqrt(inner) = den.as_ref() {
            if matches!(inner.as_ref(), Expr::Var(v) if v == t) {
                return Some(simp(Expr::mul(
                    num.as_ref().clone(),
                    Expr::div(Expr::sqrt(Expr::pi()), Expr::sqrt(s.clone())),
                )));
            }
            if let Expr::Mul(a, b) = inner.as_ref() {
                for (c, v_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                    if !has_var(c, t) && matches!(v_side, Expr::Var(v) if v == t) {
                        return Some(simp(Expr::div(
                            Expr::mul(num.as_ref().clone(), Expr::sqrt(Expr::pi())),
                            Expr::mul(Expr::sqrt(c.clone()), Expr::sqrt(s.clone())),
                        )));
                    }
                }
            }
        }
        if let Expr::Pow(base, exp) = den.as_ref()
            && matches!(base.as_ref(), Expr::Var(v) if v == t)
            && !has_var(exp, t)
        {
            let a = simp(Expr::sub(Expr::int(1), (**exp).clone()));
            return Some(simp(Expr::mul(
                num.as_ref().clone(),
                Expr::div(simp_gamma(a.clone()), Expr::pow(s.clone(), a)),
            )));
        }
    }

    // 5. Trig / Hyperbolic
    if let Expr::Sin(arg) = core
        && let Some((a, b)) = extract_linear_in_t(arg, t)
        && b.is_zero()
    {
        return Some(simp(Expr::div(
            a.clone(),
            Expr::add(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a, Expr::int(2)),
            ),
        )));
    }
    if let Expr::Cos(arg) = core
        && let Some((a, b)) = extract_linear_in_t(arg, t)
        && b.is_zero()
    {
        return Some(simp(Expr::div(
            s.clone(),
            Expr::add(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a, Expr::int(2)),
            ),
        )));
    }
    if let Expr::Sinh(arg) = core
        && let Some((a, b)) = extract_linear_in_t(arg, t)
        && b.is_zero()
    {
        return Some(simp(Expr::div(
            a.clone(),
            Expr::sub(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a, Expr::int(2)),
            ),
        )));
    }
    if let Expr::Cosh(arg) = core
        && let Some((a, b)) = extract_linear_in_t(arg, t)
        && b.is_zero()
    {
        return Some(simp(Expr::div(
            s.clone(),
            Expr::sub(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a, Expr::int(2)),
            ),
        )));
    }

    // 6. Logarithm: L{log(t)} = -(log(s) + %gamma) / s
    if let Expr::Ln(arg) = core
        && let Some((a, b)) = extract_linear_in_t(arg, t)
        && b.is_zero()
    {
        let sa = if a.is_one() {
            s.clone()
        } else {
            Expr::div(s.clone(), a)
        };
        return Some(simp(Expr::div(
            Expr::neg(Expr::add(Expr::ln(sa), Expr::var("%gamma"))),
            s.clone(),
        )));
    }

    // Also handle f = 1 / (c * g(t)) or pow(sqrt(t), -1) -> pull out c!
    if let Expr::Div(num, den) = core
        && !has_var(num, t)
        && let Expr::Mul(da, db) = den.as_ref()
    {
        for (c_side, v_side) in [(da.as_ref(), db.as_ref()), (db.as_ref(), da.as_ref())] {
            if !has_var(c_side, t) {
                let inner = specint_core(
                    &Expr::div(num.as_ref().clone(), v_side.clone()),
                    t,
                    s,
                    allow_laplace_fallback,
                )?;
                return Some(simp(Expr::div(inner, c_side.clone())));
            }
        }
    }

    // 6a. Analytic continuation for (exp(-b*t) - exp(-a*t)) / sqrt(t^3) -> 2*sqrt(%pi)*(sqrt(a+s) - sqrt(b+s))
    if let Expr::Div(num, den) = core
        && is_t_pow_three_halves(den, t)
    {
        let n_exp = simp(crate::poly::expand(num));
        if let Some(res) = specint_exp_diff_over_t32(&n_exp, t, s) {
            return Some(res);
        }
    }
    if let Expr::Mul(a, b) = core {
        for (p_side, n_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
            if let Expr::Div(one, den) = p_side
                && one.is_one()
                && is_t_pow_three_halves(den, t)
            {
                let n_exp = simp(crate::poly::expand(n_side));
                if let Some(res) = specint_exp_diff_over_t32(&n_exp, t, s) {
                    return Some(res);
                }
            }
        }
    }

    // 6a-1. Expand Mul(Div(1, den_t), Add/Sub) into sum/diff of Div(term, den_t)
    if let Expr::Mul(a, b) = core {
        for (p_side, n_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
            if let Expr::Div(c, den) = p_side
                && !has_var(c, t)
                && has_var(den, t)
                && matches!(n_side, Expr::Add(_, _) | Expr::Sub(_, _))
            {
                let n_exp = simp(crate::poly::expand(n_side));
                let eval_term = |term: &Expr| -> Option<Expr> {
                    let (tc, tv) = split_const_factor(&Expr::mul(p_side.clone(), term.clone()), t);
                    let r = specint_core(&tv, t, s, false)?;
                    Some(simp(Expr::mul(tc, r)))
                };
                if let Expr::Add(x, y) = &n_exp
                    && let (Some(rx), Some(ry)) = (eval_term(x), eval_term(y))
                {
                    return Some(simp(Expr::add(rx, ry)));
                }
                if let Expr::Sub(x, y) = &n_exp
                    && let (Some(rx), Some(ry)) = (eval_term(x), eval_term(y))
                {
                    return Some(simp(Expr::sub(rx, ry)));
                }
            }
        }
    }

    // 6a-1b. (exp(-b*t) - exp(-a*t)) / t => ln((s + a) / (s + b))
    //        (1 - cos(a*t)) / t => ln(1 + a^2/s^2) / 2
    //        (1 - cosh(a*t)) / t => ln(1 - a^2/s^2) / 2
    //        1 / sqrt(t + k) => sqrt(%pi / s) * exp(k*s) * erfc(sqrt(k*s))
    //        exp(-t^2 / (4*k^2)) => sqrt(%pi) * k * exp(k^2 * s^2) * erfc(k*s)
    if let Expr::Mul(a, b) = core {
        for (p_side, n_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
            if let Some(alpha) = extract_t_power(p_side, t)
                && is_neg_one_expr(&alpha)
                && let Some(res) = specint_diff_over_t(n_side, t, s)
            {
                return Some(res);
            }
        }
    }
    if let Expr::Div(num, den) = core
        && matches!(den.as_ref(), Expr::Var(v) if v == t)
        && let Some(res) = specint_diff_over_t(num, t, s)
    {
        return Some(res);
    }
    if let Expr::Div(one, den) = core
        && one.is_one()
        && let Expr::Sqrt(inner) = den.as_ref()
        && let Some((slope, k)) = extract_linear_in_t(inner, t)
        && slope.is_one()
        && !k.is_zero()
    {
        let ks = simp(Expr::mul(k, s.clone()));
        return Some(simp(Expr::mul(
            Expr::mul(
                Expr::sqrt(Expr::div(Expr::pi(), s.clone())),
                Expr::exp(ks.clone()),
            ),
            Expr::erfc(Expr::sqrt(ks)),
        )));
    }
    if let Expr::Exp(arg) = core
        && let Some(a) = extract_neg_const_t_sq(arg, t)
    {
        // exp(-a * t^2) => sqrt(%pi / (4*a)) * exp(s^2 / (4*a)) * erfc(s / (2*sqrt(a)))
        let four_a = simp(Expr::mul(Expr::int(4), a.clone()));
        let carg = simp(Expr::div(s.clone(), Expr::mul(Expr::int(2), Expr::sqrt(a))));
        return Some(simp(Expr::mul(
            Expr::mul(
                Expr::sqrt(Expr::div(Expr::pi(), four_a.clone())),
                Expr::exp(Expr::div(Expr::pow(s.clone(), Expr::int(2)), four_a)),
            ),
            Expr::erfc(carg),
        )));
    }

    // 6a-2. Linear expansion for Div(Add/Sub, den) when den contains t^p
    if let Expr::Div(num, den) = core {
        let n_exp = simp(crate::poly::expand(num));
        let eval_div_term = |term: &Expr| -> Option<Expr> {
            let (tc, tv) = split_const_factor(&Expr::div(term.clone(), (**den).clone()), t);
            let r = specint_core(&tv, t, s, false)?;
            Some(simp(Expr::mul(tc, r)))
        };
        if let Expr::Add(a, b) = &n_exp
            && let (Some(ra), Some(rb)) = (eval_div_term(a), eval_div_term(b))
        {
            return Some(simp(Expr::add(ra, rb)));
        }
        if let Expr::Sub(a, b) = &n_exp
            && let (Some(ra), Some(rb)) = (eval_div_term(a), eval_div_term(b))
        {
            return Some(simp(Expr::sub(ra, rb)));
        }
        // Frequency shift when numerator has exp(-a*t) factor: L{exp(-a*t)*g(t)/den(t)} = L{g(t)/den(t)}(s + a)
        if let Some((a_shift, rest_num)) = extract_exp_st(num, t)
            && !a_shift.is_zero()
            && rest_num != *num.as_ref()
        {
            let new_s = simp(Expr::add(s.clone(), a_shift));
            if let Some(res) = specint_core(
                &Expr::div(rest_num, (**den).clone()),
                t,
                &new_s,
                allow_laplace_fallback,
            ) {
                return Some(res);
            }
        }
    }

    // 6b. sin(a * sqrt(t)) / sinh(a * sqrt(t))
    if let Expr::Sin(arg) = core
        && let Some(a) = extract_const_sqrt_t(arg, t)
    {
        let three_halves = Expr::constant(BigRational::new(3.into(), 2.into()));
        let num = Expr::mul(
            Expr::mul(a.clone(), Expr::sqrt(Expr::pi())),
            Expr::exp(Expr::neg(Expr::div(
                Expr::pow(a, Expr::int(2)),
                Expr::mul(Expr::int(4), s.clone()),
            ))),
        );
        let den = Expr::mul(Expr::int(2), Expr::pow(s.clone(), three_halves));
        return Some(simp(Expr::div(num, den)));
    }
    if let Expr::Sinh(arg) = core
        && let Some(a) = extract_const_sqrt_t(arg, t)
    {
        let three_halves = Expr::constant(BigRational::new(3.into(), 2.into()));
        let num = Expr::mul(
            Expr::mul(a.clone(), Expr::sqrt(Expr::pi())),
            Expr::exp(Expr::div(
                Expr::pow(a, Expr::int(2)),
                Expr::mul(Expr::int(4), s.clone()),
            )),
        );
        let den = Expr::mul(Expr::int(2), Expr::pow(s.clone(), three_halves));
        return Some(simp(Expr::div(num, den)));
    }

    // 6c. Quotient over t or sqrt(t): bessel_{j,i}(v, a*t)/t, sin/sinh(a*t)/t, cos(a*sqrt(t))/sqrt(t)
    if let Expr::Div(num, den) = core {
        if let Some(res) = specint_div_t_or_sqrt(num, den, t, s) {
            return Some(res);
        }
        // Pull out non-t factors in denominator when numerator contains hermite(k, sqrt(t)) or sum/sub
        if let Some(res) = specint_hermite_sqrt_t(core, t, s) {
            return Some(res);
        }
    }
    if let Some(res) = specint_hermite_sqrt_t(core, t, s) {
        return Some(res);
    }

    // 6d. Linearity over symbolic sums: L{sum(body, idx, lo, hi)} = sum(L{body}, idx, lo, hi)
    if let Expr::Sum(body, idx, lo, hi) = core
        && !matches!(idx.as_ref(), Expr::Var(v) if v == t)
        && let Some(inner_res) = specint_core(body, t, s, allow_laplace_fallback)
    {
        if matches!(idx.as_ref(), Expr::Var(_))
            && matches!(hi.as_ref(), Expr::Var(v) if v == "inf")
            && let Expr::Var(idx_name) = idx.as_ref()
            && let Some(geo) = sum_laplace_geometric(&inner_res, idx_name, lo)
        {
            return Some(geo);
        }
        return Some(simp(Expr::Sum(
            Box::new(inner_res),
            idx.clone(),
            lo.clone(),
            hi.clone(),
        )));
    }
    if let Expr::Call(name, args) = core
        && name == "sum"
        && args.len() == 4
        && let Expr::Var(idx) = &args[1]
        && idx != t
        && let Some(inner_res) = specint_core(&args[0], t, s, allow_laplace_fallback)
    {
        if matches!(&args[3], Expr::Var(v) if v == "inf")
            && let Some(geo) = sum_laplace_geometric(&inner_res, idx, &args[2])
        {
            return Some(geo);
        }
        return Some(simp(Expr::Call(
            "sum".to_string(),
            vec![inner_res, args[1].clone(), args[2].clone(), args[3].clone()],
        )));
    }

    // 6e. Unit step / Heaviside second shifting theorem:
    // L{unit_step(t - k) * g(t)} = exp(-k*s) * L{g(t + k)} (k >= 0)
    if let Some((k_shift, rest)) = extract_unit_step_shift(core, t) {
        let shifted = if k_shift.is_zero() {
            rest
        } else {
            simp(subst_var_expr(
                &rest,
                t,
                &Expr::add(Expr::var(t), k_shift.clone()),
            ))
        };
        if let Some(base_l) = specint_core(&shifted, t, s, allow_laplace_fallback) {
            if k_shift.is_zero() {
                return Some(base_l);
            }
            return Some(simp(Expr::mul(
                Expr::exp(Expr::neg(Expr::mul(k_shift, s.clone()))),
                base_l,
            )));
        }
    }

    // 7. Special functions: both Expr::SpecialFn and quoted Expr::Call nouns!
    if let Expr::SpecialFn(kind, args) = core {
        return specint_special_fn(*kind, args, t, s);
    }
    if let Expr::Call(name, args) = core
        && let Some(kind) = SpecialFnKind::from_name(name)
    {
        return specint_special_fn(kind, args, t, s);
    }

    // 8. Product of t^alpha * special_fn or t^alpha * trig/log
    if let Expr::Mul(a, b) = core {
        // Distribute Mul(factor, Add/Sub) when factor is t^alpha or polynomial in t
        for (f_side, s_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
            if matches!(s_side, Expr::Add(_, _) | Expr::Sub(_, _))
                && extract_t_power(f_side, t).is_some()
            {
                let eval_part = |part: &Expr| -> Option<Expr> {
                    let (tc, tv) = split_const_factor(&Expr::mul(f_side.clone(), part.clone()), t);
                    let r = specint_core(&tv, t, s, allow_laplace_fallback)?;
                    Some(simp(Expr::mul(tc, r)))
                };
                if let Expr::Add(x, y) = s_side
                    && let (Some(rx), Some(ry)) = (eval_part(x), eval_part(y))
                {
                    return Some(simp(Expr::add(rx, ry)));
                }
                if let Expr::Sub(x, y) = s_side
                    && let (Some(rx), Some(ry)) = (eval_part(x), eval_part(y))
                {
                    return Some(simp(Expr::sub(rx, ry)));
                }
            }
        }
        for (p_side, f_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
            if let Some(alpha) = extract_t_power(p_side, t) {
                // alpha == -1: f(t) / t
                if is_neg_one_expr(&alpha)
                    && let Some(res) = specint_div_t(f_side, t, s)
                {
                    return Some(res);
                }
                // alpha == -1/2: cos(a*sqrt(t))/sqrt(t), cosh(a*sqrt(t))/sqrt(t), or exp(-a^2/(4*t))/sqrt(t)
                if is_neg_half_expr(&alpha) {
                    if let Expr::Cos(arg) = f_side
                        && let Some(c) = extract_const_sqrt_t(arg, t)
                    {
                        return Some(simp(Expr::mul(
                            Expr::sqrt(Expr::div(Expr::pi(), s.clone())),
                            Expr::exp(Expr::neg(Expr::div(
                                Expr::pow(c, Expr::int(2)),
                                Expr::mul(Expr::int(4), s.clone()),
                            ))),
                        )));
                    }
                    if let Expr::Cosh(arg) = f_side
                        && let Some(c) = extract_const_sqrt_t(arg, t)
                    {
                        return Some(simp(Expr::mul(
                            Expr::sqrt(Expr::div(Expr::pi(), s.clone())),
                            Expr::exp(Expr::div(
                                Expr::pow(c, Expr::int(2)),
                                Expr::mul(Expr::int(4), s.clone()),
                            )),
                        )));
                    }
                    if let Expr::Exp(arg) = f_side
                        && let Some(a_sq_over_4) = extract_neg_const_div_t(arg, t)
                    {
                        let a_val = simp(Expr::sqrt(Expr::mul(Expr::int(4), a_sq_over_4)));
                        return Some(simp(Expr::mul(
                            Expr::sqrt(Expr::div(Expr::pi(), s.clone())),
                            Expr::exp(Expr::neg(Expr::mul(a_val, Expr::sqrt(s.clone())))),
                        )));
                    }
                }
                // alpha == -3/2: exp(-k^2/(4*t)) / t^(3/2) => (2*sqrt(%pi)/k) * exp(-k*sqrt(s))
                if is_neg_three_halves_expr(&alpha)
                    && let Expr::Exp(arg) = f_side
                    && let Some(a_sq_over_4) = extract_neg_const_div_t(arg, t)
                {
                    let k_val = simp(Expr::sqrt(Expr::mul(Expr::int(4), a_sq_over_4)));
                    return Some(simp(Expr::mul(
                        Expr::div(
                            Expr::mul(Expr::int(2), Expr::sqrt(Expr::pi())),
                            k_val.clone(),
                        ),
                        Expr::exp(Expr::neg(Expr::mul(k_val, Expr::sqrt(s.clone())))),
                    )));
                }
                // t^alpha * log(t) => gamma(alpha+1) / s^(alpha+1) * (psi[0](alpha+1) - log(s))
                if let Expr::Ln(arg) = f_side
                    && matches!(arg.as_ref(), Expr::Var(v) if v == t)
                {
                    let ap1 = simp(Expr::add(alpha, Expr::int(1)));
                    let prefix =
                        Expr::div(simp_gamma(ap1.clone()), Expr::pow(s.clone(), ap1.clone()));
                    let psi = Expr::special_fn(SpecialFnKind::Psi, vec![Expr::int(0), ap1]);
                    return Some(simp(Expr::mul(prefix, Expr::sub(psi, Expr::ln(s.clone())))));
                }
                // Unpack SpecialFn or Call(specfn)
                let sp_pair = match f_side {
                    Expr::SpecialFn(kind, args) => Some((*kind, args.as_slice())),
                    Expr::Call(name, args) => {
                        SpecialFnKind::from_name(name).map(|k| (k, args.as_slice()))
                    }
                    _ => None,
                };
                if let Some((kind, args)) = sp_pair {
                    // t^v * bessel_j(v, a*t) => (2*a)^v * gamma(v + 1/2) / (sqrt(%pi) * (s^2 + a^2)^(v + 1/2))
                    if kind == SpecialFnKind::BesselJ
                        && args.len() == 2
                        && simp(Expr::sub(args[0].clone(), alpha.clone())).is_zero()
                        && let Some((c, off)) = extract_linear_in_t(&args[1], t)
                        && off.is_zero()
                    {
                        let half = Expr::constant(BigRational::new(1.into(), 2.into()));
                        let vp = simp(Expr::add(alpha.clone(), half));
                        let num = Expr::mul(
                            Expr::pow(Expr::mul(Expr::int(2), c.clone()), alpha),
                            simp_gamma(vp.clone()),
                        );
                        let den = Expr::mul(
                            Expr::sqrt(Expr::pi()),
                            Expr::pow(
                                Expr::add(
                                    Expr::pow(s.clone(), Expr::int(2)),
                                    Expr::pow(c, Expr::int(2)),
                                ),
                                vp,
                            ),
                        );
                        return Some(simp(Expr::div(num, den)));
                    }
                    // t^v * bessel_i(v, a*t) => (2*a)^v * gamma(v + 1/2) / (sqrt(%pi) * (s^2 - a^2)^(v + 1/2))
                    if kind == SpecialFnKind::BesselI
                        && args.len() == 2
                        && simp(Expr::sub(args[0].clone(), alpha.clone())).is_zero()
                        && let Some((c, off)) = extract_linear_in_t(&args[1], t)
                        && off.is_zero()
                    {
                        let half = Expr::constant(BigRational::new(1.into(), 2.into()));
                        let vp = simp(Expr::add(alpha.clone(), half));
                        let num = Expr::mul(
                            Expr::pow(Expr::mul(Expr::int(2), c.clone()), alpha),
                            simp_gamma(vp.clone()),
                        );
                        let den = Expr::mul(
                            Expr::sqrt(Expr::pi()),
                            Expr::pow(
                                Expr::sub(
                                    Expr::pow(s.clone(), Expr::int(2)),
                                    Expr::pow(c, Expr::int(2)),
                                ),
                                vp,
                            ),
                        );
                        return Some(simp(Expr::div(num, den)));
                    }
                    // t^(v/2) * bessel_j(v, c*sqrt(t)) => (c/2)^v * exp(-c^2/(4*s)) / s^(v + 1)
                    if kind == SpecialFnKind::BesselJ
                        && args.len() == 2
                        && simp(Expr::sub(
                            Expr::mul(Expr::int(2), alpha.clone()),
                            args[0].clone(),
                        ))
                        .is_zero()
                        && let Some(c) = extract_const_sqrt_t(&args[1], t)
                    {
                        let v = args[0].clone();
                        let num = Expr::mul(
                            Expr::pow(Expr::div(c.clone(), Expr::int(2)), v.clone()),
                            Expr::exp(Expr::neg(Expr::div(
                                Expr::pow(c, Expr::int(2)),
                                Expr::mul(Expr::int(4), s.clone()),
                            ))),
                        );
                        let den = Expr::pow(s.clone(), simp(Expr::add(v, Expr::int(1))));
                        return Some(simp(Expr::div(num, den)));
                    }
                    // t^(v/2) * bessel_i(v, c*sqrt(t)) => (c/2)^v * exp(c^2/(4*s)) / s^(v + 1)
                    if kind == SpecialFnKind::BesselI
                        && args.len() == 2
                        && simp(Expr::sub(
                            Expr::mul(Expr::int(2), alpha.clone()),
                            args[0].clone(),
                        ))
                        .is_zero()
                        && let Some(c) = extract_const_sqrt_t(&args[1], t)
                    {
                        let v = args[0].clone();
                        let num = Expr::mul(
                            Expr::pow(Expr::div(c.clone(), Expr::int(2)), v.clone()),
                            Expr::exp(Expr::div(
                                Expr::pow(c, Expr::int(2)),
                                Expr::mul(Expr::int(4), s.clone()),
                            )),
                        );
                        let den = Expr::pow(s.clone(), simp(Expr::add(v, Expr::int(1))));
                        return Some(simp(Expr::div(num, den)));
                    }
                }
                // Multiplication by t^k rule: L{t^k * g(t)}(s) = (-1)^k * d^k/ds^k (L{g(t)}(s))
                // Works even when `s` is a shifted expression like `s + (a+b)/2`!
                if let Expr::Const(r) = &alpha
                    && Rat::is_integer(r)
                    && let Ok(k) = u32::try_from(r.to_integer())
                    && (1..=6).contains(&k)
                {
                    let dummy_s = "__specint_s";
                    let s_var = Expr::var(dummy_s);
                    if let Some(mut acc) = specint_core(f_side, t, &s_var, allow_laplace_fallback) {
                        for _ in 0..k {
                            if crate::cancel::is_cancelled() {
                                return None;
                            }
                            acc = simp(Expr::neg(crate::diff::differentiate(&acc, dummy_s)));
                        }
                        return Some(simp(subst_var_expr(&acc, dummy_s, s)));
                    }
                }
            }
        }
    }

    // 9. Fallback: delegate to transform::laplace::try_laplace if s is a plain variable
    #[cfg(feature = "transform")]
    if allow_laplace_fallback
        && let Expr::Var(s_name) = s
        && let Ok(res) = crate::transform::laplace::try_laplace(core, t, s_name)
    {
        return Some(simp(res));
    }

    None
}

fn extract_t_power(e: &Expr, t: &str) -> Option<Expr> {
    if matches!(e, Expr::Var(v) if v == t) {
        return Some(Expr::int(1));
    }
    if let Expr::Sqrt(inner) = e {
        if matches!(inner.as_ref(), Expr::Var(v) if v == t) {
            return Some(Expr::constant(BigRational::new(1.into(), 2.into())));
        }
        if let Expr::Pow(b, exp) = inner.as_ref()
            && matches!(b.as_ref(), Expr::Var(v) if v == t)
            && !has_var(exp, t)
        {
            return Some(simp(Expr::div((**exp).clone(), Expr::int(2))));
        }
    }
    if let Expr::Pow(b, exp) = e
        && matches!(b.as_ref(), Expr::Var(v) if v == t)
        && !has_var(exp, t)
    {
        return Some((**exp).clone());
    }
    if let Expr::Div(one, den) = e
        && one.is_one()
        && let Some(p) = extract_t_power(den, t)
    {
        return Some(simp(Expr::neg(p)));
    }
    None
}

fn specint_special_fn(kind: SpecialFnKind, args: &[Expr], t: &str, s: &Expr) -> Option<Expr> {
    match (kind, args) {
        // L{bessel_k(0, a*t)} = acosh(s/a) / sqrt(s^2 - a^2)
        (SpecialFnKind::BesselK, [v, arg]) if v.is_zero() => {
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            let num = Expr::Call("acosh".to_string(), vec![Expr::div(s.clone(), a.clone())]);
            let den = Expr::sqrt(Expr::sub(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a, Expr::int(2)),
            ));
            Some(simp(Expr::div(num, den)))
        }
        // L{bessel_j(v, a*t)} = (sqrt(s^2 + a^2) - s)^v / (a^v * sqrt(s^2 + a^2))
        // L{bessel_j(0, c*sqrt(t))} = exp(-c^2 / (4*s)) / s
        (SpecialFnKind::BesselJ, [v, arg]) => {
            if v.is_zero()
                && let Some(c) = extract_const_sqrt_t(arg, t)
            {
                return Some(simp(Expr::div(
                    Expr::exp(Expr::neg(Expr::div(
                        Expr::pow(c, Expr::int(2)),
                        Expr::mul(Expr::int(4), s.clone()),
                    ))),
                    s.clone(),
                )));
            }
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            let r = Expr::sqrt(Expr::add(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a.clone(), Expr::int(2)),
            ));
            let num = Expr::pow(Expr::sub(r.clone(), s.clone()), v.clone());
            let den = Expr::mul(Expr::pow(a, v.clone()), r);
            Some(simp(Expr::div(num, den)))
        }
        // L{bessel_i(v, a*t)} = (s - sqrt(s^2 - a^2))^v / (a^v * sqrt(s^2 - a^2))
        // L{bessel_i(0, c*sqrt(t))} = exp(c^2 / (4*s)) / s
        (SpecialFnKind::BesselI, [v, arg]) => {
            if v.is_zero()
                && let Some(c) = extract_const_sqrt_t(arg, t)
            {
                return Some(simp(Expr::div(
                    Expr::exp(Expr::div(
                        Expr::pow(c, Expr::int(2)),
                        Expr::mul(Expr::int(4), s.clone()),
                    )),
                    s.clone(),
                )));
            }
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            let r = Expr::sqrt(Expr::sub(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a.clone(), Expr::int(2)),
            ));
            let num = Expr::pow(Expr::sub(s.clone(), r.clone()), v.clone());
            let den = Expr::mul(Expr::pow(a, v.clone()), r);
            Some(simp(Expr::div(num, den)))
        }
        // L{erf(a*t)} = exp(s^2 / (4*a^2)) * erfc(s / (2*a)) / s
        // L{erf(a*sqrt(t))} = a / (s * sqrt(s + a^2))
        (SpecialFnKind::Erf, [arg]) => {
            if let Some((a, b)) = extract_linear_in_t(arg, t)
                && b.is_zero()
            {
                let earg = Expr::div(
                    Expr::pow(s.clone(), Expr::int(2)),
                    Expr::mul(Expr::int(4), Expr::pow(a.clone(), Expr::int(2))),
                );
                let carg = Expr::div(s.clone(), Expr::mul(Expr::int(2), a));
                return Some(simp(Expr::div(
                    Expr::mul(Expr::exp(earg), Expr::erfc(carg)),
                    s.clone(),
                )));
            }
            if let Expr::Sqrt(inner) = arg
                && let Some((a, b)) = extract_linear_in_t(inner, t)
                && b.is_zero()
            {
                return Some(simp(Expr::div(
                    Expr::sqrt(a.clone()),
                    Expr::mul(s.clone(), Expr::sqrt(Expr::add(s.clone(), a))),
                )));
            }
            if let Expr::Mul(x, y) = arg {
                for (c_side, sq_side) in [(x.as_ref(), y.as_ref()), (y.as_ref(), x.as_ref())] {
                    if !has_var(c_side, t)
                        && let Expr::Sqrt(inner) = sq_side
                        && matches!(inner.as_ref(), Expr::Var(v) if v == t)
                    {
                        return Some(simp(Expr::div(
                            c_side.clone(),
                            Expr::mul(
                                s.clone(),
                                Expr::sqrt(Expr::add(
                                    s.clone(),
                                    Expr::pow(c_side.clone(), Expr::int(2)),
                                )),
                            ),
                        )));
                    }
                }
            }
            None
        }
        // L{erfc(a*t)} = (1 - exp(s^2 / (4*a^2)) * erfc(s / (2*a))) / s
        // L{erfc(a*sqrt(t))} = (1 - a / sqrt(s + a^2)) / s
        (SpecialFnKind::Erfc, [arg]) => {
            if let Some((a, b)) = extract_linear_in_t(arg, t)
                && b.is_zero()
            {
                let earg = Expr::div(
                    Expr::pow(s.clone(), Expr::int(2)),
                    Expr::mul(Expr::int(4), Expr::pow(a.clone(), Expr::int(2))),
                );
                let carg = Expr::div(s.clone(), Expr::mul(Expr::int(2), a));
                return Some(simp(Expr::div(
                    Expr::sub(Expr::int(1), Expr::mul(Expr::exp(earg), Expr::erfc(carg))),
                    s.clone(),
                )));
            }
            if let Expr::Sqrt(inner) = arg
                && let Some((a, b)) = extract_linear_in_t(inner, t)
                && b.is_zero()
            {
                return Some(simp(Expr::div(
                    Expr::sub(
                        Expr::int(1),
                        Expr::div(Expr::sqrt(a.clone()), Expr::sqrt(Expr::add(s.clone(), a))),
                    ),
                    s.clone(),
                )));
            }
            if let Expr::Mul(x, y) = arg {
                for (c_side, sq_side) in [(x.as_ref(), y.as_ref()), (y.as_ref(), x.as_ref())] {
                    if !has_var(c_side, t)
                        && let Expr::Sqrt(inner) = sq_side
                        && matches!(inner.as_ref(), Expr::Var(v) if v == t)
                    {
                        return Some(simp(Expr::div(
                            Expr::sub(
                                Expr::int(1),
                                Expr::div(
                                    c_side.clone(),
                                    Expr::sqrt(Expr::add(
                                        s.clone(),
                                        Expr::pow(c_side.clone(), Expr::int(2)),
                                    )),
                                ),
                            ),
                            s.clone(),
                        )));
                    }
                }
            }
            None
        }
        // L{gamma_incomplete_lower(v, a*t)} = gamma(v) * a^v / (s * (s + a)^v)
        (SpecialFnKind::GammaIncompleteLower, [v, arg]) => {
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            let num = Expr::mul(simp_gamma(v.clone()), Expr::pow(a.clone(), v.clone()));
            let den = Expr::mul(s.clone(), Expr::pow(Expr::add(s.clone(), a), v.clone()));
            Some(simp(Expr::div(num, den)))
        }
        // L{gamma_incomplete(v, a*t)} = gamma(v) / s * (1 - a^v / (s + a)^v)
        (SpecialFnKind::GammaIncomplete, [v, arg]) => {
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            let gv = simp_gamma(v.clone());
            let frac = Expr::div(
                Expr::pow(a.clone(), v.clone()),
                Expr::pow(Expr::add(s.clone(), a), v.clone()),
            );
            Some(simp(Expr::mul(
                Expr::div(gv, s.clone()),
                Expr::sub(Expr::int(1), frac),
            )))
        }
        // L{laguerre(n, a*t)} = (s - a)^n / s^(n+1)
        (SpecialFnKind::LaguerreL, [n, arg]) => {
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            Some(simp(Expr::div(
                Expr::pow(Expr::sub(s.clone(), a), n.clone()),
                Expr::pow(s.clone(), Expr::add(n.clone(), Expr::int(1))),
            )))
        }
        // Expand small orthogonal polynomials and transform term-by-term
        (SpecialFnKind::HermiteH, [n, arg]) => {
            if let Expr::Const(r) = n
                && Rat::is_integer(r)
                && let Ok(k) = usize::try_from(r.to_integer())
                && k <= 12
            {
                let poly = crate::specfn::orthopoly::hermite_h_poly(k, arg);
                return specint_core(&simp(poly), t, s, false);
            }
            None
        }
        (SpecialFnKind::LegendreP, [n, arg]) => {
            if let Expr::Const(r) = n
                && Rat::is_integer(r)
                && let Ok(k) = usize::try_from(r.to_integer())
                && k <= 12
            {
                let poly = crate::specfn::orthopoly::legendre_p_poly(k, arg);
                return specint_core(&simp(poly), t, s, false);
            }
            None
        }
        (SpecialFnKind::ChebyshevT, [n, arg]) => {
            if let Expr::Const(r) = n
                && Rat::is_integer(r)
                && let Ok(k) = usize::try_from(r.to_integer())
                && k <= 12
            {
                let poly = crate::specfn::orthopoly::chebyshev_t_poly(k, arg);
                return specint_core(&simp(poly), t, s, false);
            }
            None
        }
        (SpecialFnKind::ChebyshevU, [n, arg]) => {
            if let Expr::Const(r) = n
                && Rat::is_integer(r)
                && let Ok(k) = usize::try_from(r.to_integer())
                && k <= 12
            {
                let poly = crate::specfn::orthopoly::chebyshev_u_poly(k, arg);
                return specint_core(&simp(poly), t, s, false);
            }
            None
        }
        // L{bessel_y(0, a*t)} = -2/%pi * asinh(s/a) / sqrt(s^2 + a^2)
        (SpecialFnKind::BesselY, [v, arg]) if v.is_zero() => {
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            let num = Expr::mul(
                Expr::div(Expr::int(-2), Expr::pi()),
                Expr::Call("asinh".to_string(), vec![Expr::div(s.clone(), a.clone())]),
            );
            let den = Expr::sqrt(Expr::add(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a, Expr::int(2)),
            ));
            Some(simp(Expr::div(num, den)))
        }
        // L{expintegral_e1(a*t)} = ln(s/a + 1) / s
        (SpecialFnKind::ExpIntegralE1, [arg]) => {
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            Some(simp(Expr::div(
                Expr::ln(Expr::add(Expr::div(s.clone(), a), Expr::int(1))),
                s.clone(),
            )))
        }
        // L{expintegral_ei(-a*t)} = -ln(s/a + 1) / s
        (SpecialFnKind::ExpIntegralEi, [arg]) => {
            let (slope, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            let a = match &slope {
                Expr::Neg(inner) => (**inner).clone(),
                Expr::Const(r) if num_traits::Signed::is_negative(r) => Expr::constant(-r),
                _ => return None,
            };
            Some(simp(Expr::neg(Expr::div(
                Expr::ln(Expr::add(Expr::div(s.clone(), a), Expr::int(1))),
                s.clone(),
            ))))
        }
        // L{expintegral_si(a*t)} = atan(a / s) / s
        (SpecialFnKind::ExpIntegralSi, [arg]) => {
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            Some(simp(Expr::div(
                Expr::atan(Expr::div(a, s.clone())),
                s.clone(),
            )))
        }
        // L{expintegral_ci(a*t)} = -ln(s^2 / a^2 + 1) / (2 * s)
        (SpecialFnKind::ExpIntegralCi, [arg]) => {
            let (a, b) = extract_linear_in_t(arg, t)?;
            if !b.is_zero() {
                return None;
            }
            let num = Expr::neg(Expr::ln(Expr::add(
                Expr::div(
                    Expr::pow(s.clone(), Expr::int(2)),
                    Expr::pow(a, Expr::int(2)),
                ),
                Expr::int(1),
            )));
            let den = Expr::mul(Expr::int(2), s.clone());
            Some(simp(Expr::div(num, den)))
        }
        // L{unit_step(t - k)} = L{hstep(t - k)} = exp(-k*s) / s
        (SpecialFnKind::UnitStep | SpecialFnKind::Hstep, [arg]) => {
            let (slope, b) = extract_linear_in_t(arg, t)?;
            if !slope.is_one() {
                return None;
            }
            let k = simp(Expr::neg(b));
            if k.is_zero() {
                return Some(simp(Expr::div(Expr::int(1), s.clone())));
            }
            Some(simp(Expr::div(
                Expr::exp(Expr::neg(Expr::mul(k, s.clone()))),
                s.clone(),
            )))
        }
        _ => None,
    }
}

fn is_neg_one_expr(e: &Expr) -> bool {
    let s = simp(e.clone());
    matches!(&s, Expr::Const(r) if *r == BigRational::from_integer((-1).into()))
        || matches!(&s, Expr::Neg(inner) if inner.is_one())
}

fn is_neg_half_expr(e: &Expr) -> bool {
    let s = simp(e.clone());
    let neg_half = BigRational::new((-1).into(), 2.into());
    matches!(&s, Expr::Const(r) if *r == neg_half)
        || matches!(&s, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Const(r) if *r == BigRational::new(1.into(), 2.into())))
}

fn is_neg_three_halves_expr(e: &Expr) -> bool {
    let s = simp(e.clone());
    let target = BigRational::new((-3).into(), 2.into());
    matches!(&s, Expr::Const(r) if *r == target)
        || matches!(&s, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Const(r) if *r == BigRational::new(3.into(), 2.into())))
}

fn is_t_pow_three_halves(e: &Expr, t: &str) -> bool {
    let target = BigRational::new(3.into(), 2.into());
    matches!(extract_t_power(e, t), Some(Expr::Const(r)) if r == target)
}

fn extract_const_sqrt_t(arg: &Expr, t: &str) -> Option<Expr> {
    if let Expr::Sqrt(inner) = arg {
        if matches!(inner.as_ref(), Expr::Var(v) if v == t) {
            return Some(Expr::int(1));
        }
        if let Some((a, b)) = extract_linear_in_t(inner, t)
            && b.is_zero()
        {
            return Some(simp(Expr::sqrt(a)));
        }
    }
    if matches!(arg, Expr::Mul(_, _)) {
        let mut factors = Vec::new();
        flatten_mul(arg, &mut factors);
        let mut consts = Vec::new();
        let mut sq_const: Option<Expr> = None;
        for f in factors {
            if crate::cancel::is_cancelled() {
                return None;
            }
            if !has_var(&f, t) {
                consts.push(f);
            } else if sq_const.is_none()
                && let Expr::Sqrt(inner) = &f
            {
                if matches!(inner.as_ref(), Expr::Var(v) if v == t) {
                    sq_const = Some(Expr::int(1));
                } else if let Some((a, b)) = extract_linear_in_t(inner, t)
                    && b.is_zero()
                {
                    sq_const = Some(simp(Expr::sqrt(a)));
                } else {
                    return None;
                }
            } else {
                return None;
            }
        }
        if let Some(sc) = sq_const {
            let c = consts
                .into_iter()
                .reduce(Expr::mul)
                .unwrap_or_else(|| Expr::int(1));
            return Some(simp(Expr::mul(c, sc)));
        }
    }
    None
}

fn extract_neg_const_div_t(arg: &Expr, t: &str) -> Option<Expr> {
    let pos = match arg {
        Expr::Neg(inner) => inner.as_ref(),
        _ => return None,
    };
    if let Expr::Div(num, den) = pos
        && !has_var(num, t)
        && matches!(den.as_ref(), Expr::Var(v) if v == t)
    {
        return Some(num.as_ref().clone());
    }
    None
}

fn specint_div_t(f: &Expr, t: &str, s: &Expr) -> Option<Expr> {
    // sin(a*t) / t => atan(a / s)
    if let Expr::Sin(arg) = f
        && let Some((a, b)) = extract_linear_in_t(arg, t)
        && b.is_zero()
    {
        return Some(simp(Expr::atan(Expr::div(a, s.clone()))));
    }
    // sin(c*sqrt(t)) / t => %pi * erf(c / (2*sqrt(s)))
    if let Expr::Sin(arg) = f
        && let Some(c) = extract_const_sqrt_t(arg, t)
    {
        return Some(simp(Expr::mul(
            Expr::pi(),
            Expr::erf(Expr::div(c, Expr::mul(Expr::int(2), Expr::sqrt(s.clone())))),
        )));
    }
    // sinh(a*t) / t => atanh(a / s)
    if let Expr::Sinh(arg) = f
        && let Some((a, b)) = extract_linear_in_t(arg, t)
        && b.is_zero()
    {
        return Some(simp(Expr::Call(
            "atanh".to_string(),
            vec![Expr::div(a, s.clone())],
        )));
    }
    let sp_pair = match f {
        Expr::SpecialFn(kind, args) => Some((*kind, args.as_slice())),
        Expr::Call(name, args) => SpecialFnKind::from_name(name).map(|k| (k, args.as_slice())),
        _ => None,
    };
    if let Some((kind, [v, arg])) = sp_pair
        && !v.is_zero()
        && let Some((a, b)) = extract_linear_in_t(arg, t)
        && b.is_zero()
    {
        if kind == SpecialFnKind::BesselJ {
            // bessel_j(v, a*t) / t => (sqrt(s^2 + a^2) - s)^v / (v * a^v)
            let r = Expr::sqrt(Expr::add(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a.clone(), Expr::int(2)),
            ));
            let num = Expr::pow(Expr::sub(r, s.clone()), v.clone());
            let den = Expr::mul(v.clone(), Expr::pow(a, v.clone()));
            return Some(simp(Expr::div(num, den)));
        }
        if kind == SpecialFnKind::BesselI {
            // bessel_i(v, a*t) / t => (s - sqrt(s^2 - a^2))^v / (v * a^v)
            let r = Expr::sqrt(Expr::sub(
                Expr::pow(s.clone(), Expr::int(2)),
                Expr::pow(a.clone(), Expr::int(2)),
            ));
            let num = Expr::pow(Expr::sub(s.clone(), r), v.clone());
            let den = Expr::mul(v.clone(), Expr::pow(a, v.clone()));
            return Some(simp(Expr::div(num, den)));
        }
    }
    None
}

fn specint_div_t_or_sqrt(num: &Expr, den: &Expr, t: &str, s: &Expr) -> Option<Expr> {
    if matches!(den, Expr::Var(v) if v == t) {
        return specint_div_t(num, t, s);
    }
    if matches!(den, Expr::Sqrt(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == t)) {
        if let Expr::Cos(arg) = num
            && let Some(c) = extract_const_sqrt_t(arg, t)
        {
            return Some(simp(Expr::mul(
                Expr::sqrt(Expr::div(Expr::pi(), s.clone())),
                Expr::exp(Expr::neg(Expr::div(
                    Expr::pow(c, Expr::int(2)),
                    Expr::mul(Expr::int(4), s.clone()),
                ))),
            )));
        }
        if let Expr::Exp(arg) = num
            && let Some(a_sq_over_4) = extract_neg_const_div_t(arg, t)
        {
            let a_val = simp(Expr::sqrt(Expr::mul(Expr::int(4), a_sq_over_4)));
            return Some(simp(Expr::mul(
                Expr::sqrt(Expr::div(Expr::pi(), s.clone())),
                Expr::exp(Expr::neg(Expr::mul(a_val, Expr::sqrt(s.clone())))),
            )));
        }
    }
    None
}

fn extract_unit_step_shift(core: &Expr, t: &str) -> Option<(Expr, Expr)> {
    let as_step_shift = |e: &Expr| -> Option<Expr> {
        let arg = match e {
            Expr::SpecialFn(SpecialFnKind::UnitStep | SpecialFnKind::Hstep, args)
                if args.len() == 1 =>
            {
                &args[0]
            }
            Expr::Call(name, args)
                if (name == "unit_step" || name == "hstep") && args.len() == 1 =>
            {
                &args[0]
            }
            _ => return None,
        };
        let (slope, b) = extract_linear_in_t(arg, t)?;
        if !slope.is_one() {
            return None;
        }
        Some(simp(Expr::neg(b)))
    };

    if let Some(k) = as_step_shift(core) {
        return Some((k, Expr::int(1)));
    }
    if matches!(core, Expr::Mul(_, _)) {
        let mut factors = Vec::new();
        flatten_mul(core, &mut factors);
        if let Some(idx) = factors.iter().position(|f| as_step_shift(f).is_some())
            && let Some(k) = as_step_shift(&factors[idx])
        {
            factors.remove(idx);
            let rest = factors
                .into_iter()
                .reduce(Expr::mul)
                .unwrap_or_else(|| Expr::int(1));
            return Some((k, rest));
        }
    }
    None
}

fn specint_hermite_sqrt_t(core: &Expr, t: &str, s: &Expr) -> Option<Expr> {
    // Factor core into (coeff_not_t, hermite_call, t_power_in_expr)
    let mut factors = Vec::new();
    let (num, den) = match core {
        Expr::Div(n, d) => (n.as_ref(), Some(d.as_ref())),
        _ => (core, None),
    };
    flatten_mul(num, &mut factors);
    let mut den_factors = Vec::new();
    if let Some(d) = den {
        flatten_mul(d, &mut den_factors);
    }

    let h_idx = factors.iter().position(|f| match f {
        Expr::SpecialFn(SpecialFnKind::HermiteH, args) if args.len() == 2 => {
            matches!(&args[1], Expr::Sqrt(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == t))
        }
        Expr::Call(name, args) if name == "hermite" && args.len() == 2 => {
            matches!(&args[1], Expr::Sqrt(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == t))
        }
        _ => false,
    })?;

    let order_expr = match &factors[h_idx] {
        Expr::SpecialFn(_, args) | Expr::Call(_, args) => &args[0],
        _ => return None,
    };
    let k: u64 = match order_expr {
        Expr::Const(r) if Rat::is_integer(r) => num_traits::ToPrimitive::to_u64(&r.to_integer())?,
        _ => return None,
    };
    if k > 40 {
        return None;
    }

    let mut const_num = Expr::int(1);
    let mut t_pow_num = BigRational::from_integer(0.into());
    for (i, f) in factors.iter().enumerate() {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if i == h_idx {
            continue;
        }
        if !has_var(f, t) {
            const_num = Expr::mul(const_num, f.clone());
        } else if let Some(Expr::Const(r)) = extract_t_power(f, t) {
            t_pow_num += r;
        } else {
            return None;
        }
    }
    let mut const_den = Expr::int(1);
    let mut t_pow_den = BigRational::from_integer(0.into());
    for f in &den_factors {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if !has_var(f, t) {
            const_den = Expr::mul(const_den, f.clone());
        } else if let Some(Expr::Const(r)) = extract_t_power(f, t) {
            t_pow_den += r;
        } else {
            return None;
        }
    }
    let net_t_pow = t_pow_num - t_pow_den;
    let coeff = simp(Expr::div(const_num, const_den));

    let neg_half = BigRational::new((-1).into(), 2.into());
    let zero = BigRational::from_integer(0.into());
    let ratio_fact = |m: u64, n: u64| -> BigRational {
        let mut num = num_bigint::BigInt::from(1);
        for j in (n + 1)..=m {
            num *= j;
        }
        BigRational::from_integer(num)
    };
    if k.is_multiple_of(2) && net_t_pow == neg_half {
        // L{H_{2n}(sqrt(t)) / sqrt(t)} = sqrt(%pi) * (-1)^n * (2n)!/n! * (s-1)^n / s^(n + 1/2)
        let n = k / 2;
        let sign = if n.is_multiple_of(2) { 1i64 } else { -1i64 };
        let f_rat = ratio_fact(2 * n, n);
        let exp_den = BigRational::new(((2 * n + 1) as i64).into(), 2.into());
        let res = Expr::mul(
            coeff,
            Expr::mul(
                Expr::mul(
                    Expr::mul(Expr::int(sign), Expr::constant(f_rat)),
                    Expr::sqrt(Expr::pi()),
                ),
                Expr::div(
                    Expr::pow(Expr::sub(s.clone(), Expr::int(1)), Expr::int(n as i64)),
                    Expr::pow(s.clone(), Expr::constant(exp_den)),
                ),
            ),
        );
        return Some(simp(res));
    }
    if k % 2 == 1 && net_t_pow == zero {
        // L{H_{2n+1}(sqrt(t))} = sqrt(%pi) * (-1)^n * (2n+1)!/n! * (s-1)^n / s^(n + 3/2)
        let n = (k - 1) / 2;
        let sign = if n.is_multiple_of(2) { 1i64 } else { -1i64 };
        let f_rat = ratio_fact(2 * n + 1, n);
        let exp_den = BigRational::new(((2 * n + 3) as i64).into(), 2.into());
        let res = Expr::mul(
            coeff,
            Expr::mul(
                Expr::mul(
                    Expr::mul(Expr::int(sign), Expr::constant(f_rat)),
                    Expr::sqrt(Expr::pi()),
                ),
                Expr::div(
                    Expr::pow(Expr::sub(s.clone(), Expr::int(1)), Expr::int(n as i64)),
                    Expr::pow(s.clone(), Expr::constant(exp_den)),
                ),
            ),
        );
        return Some(simp(res));
    }
    None
}

fn specint_exp_diff_over_t32(num: &Expr, t: &str, s: &Expr) -> Option<Expr> {
    let as_exp_coeff = |e: &Expr| -> Option<(Expr, Expr)> {
        let (sgn, inner) = match e {
            Expr::Neg(a) => (Expr::int(-1), a.as_ref()),
            _ => (Expr::int(1), e),
        };
        let (a_shift, rest) = extract_exp_st(inner, t)?;
        if has_var(&rest, t) {
            return None;
        }
        Some((simp(Expr::mul(sgn, rest)), a_shift))
    };
    let (p1, p2) = match num {
        Expr::Sub(a, b) => (as_exp_coeff(a)?, as_exp_coeff(&Expr::neg((**b).clone()))?),
        Expr::Add(a, b) => (as_exp_coeff(a)?, as_exp_coeff(b)?),
        _ => return None,
    };
    // Only valid when coefficients cancel: c1 + c2 == 0
    if !simp(Expr::add(p1.0.clone(), p2.0.clone())).is_zero() {
        return None;
    }
    // L{c1 * (exp(-a1*t) - exp(-a2*t)) / t^(3/2)} = 2 * sqrt(%pi) * c1 * (sqrt(s + a2) - sqrt(s + a1))
    Some(simp(Expr::mul(
        Expr::mul(Expr::mul(Expr::int(2), Expr::sqrt(Expr::pi())), p1.0),
        Expr::sub(
            Expr::sqrt(Expr::add(s.clone(), p2.1)),
            Expr::sqrt(Expr::add(s.clone(), p1.1)),
        ),
    )))
}

fn specint_diff_over_t(num: &Expr, t: &str, s: &Expr) -> Option<Expr> {
    let n = simp(crate::poly::expand(num));
    let as_exp = |e: &Expr| -> Option<(Expr, Expr)> {
        let (sgn, inner) = match e {
            Expr::Neg(a) => (Expr::int(-1), a.as_ref()),
            _ => (Expr::int(1), e),
        };
        let (a_shift, rest) = extract_exp_st(inner, t)?;
        if has_var(&rest, t) {
            return None;
        }
        Some((simp(Expr::mul(sgn, rest)), a_shift))
    };
    if let Expr::Add(a, b) | Expr::Sub(a, b) = &n {
        let is_sub = matches!(&n, Expr::Sub(_, _));
        let b_eff = if is_sub {
            Expr::neg((**b).clone())
        } else {
            (**b).clone()
        };
        // (exp(-b*t) - exp(-a*t)) / t => ln((s + a) / (s + b))
        if let (Some(p1), Some(p2)) = (as_exp(a), as_exp(&b_eff))
            && simp(Expr::add(p1.0.clone(), p2.0.clone())).is_zero()
        {
            return Some(simp(Expr::mul(
                p1.0,
                Expr::ln(Expr::div(
                    Expr::add(s.clone(), p2.1),
                    Expr::add(s.clone(), p1.1),
                )),
            )));
        }
        // (1 - cos(a*t)) / t => ln(1 + a^2/s^2) / 2
        let match_one_minus_trig = |x: &Expr, y: &Expr| -> Option<Expr> {
            let (coeff, trig) = if x.is_one() {
                (Expr::int(1), y)
            } else if matches!(x, Expr::Const(r) if *r == BigRational::from_integer((-1).into())) {
                (Expr::int(-1), y)
            } else {
                return None;
            };
            let neg_trig = match trig {
                Expr::Neg(inner) => inner.as_ref(),
                _ => return None,
            };
            if let Expr::Cos(arg) = neg_trig
                && let Some((a_c, off)) = extract_linear_in_t(arg, t)
                && off.is_zero()
            {
                return Some(simp(Expr::mul(
                    Expr::div(coeff, Expr::int(2)),
                    Expr::ln(Expr::add(
                        Expr::int(1),
                        Expr::div(
                            Expr::pow(a_c, Expr::int(2)),
                            Expr::pow(s.clone(), Expr::int(2)),
                        ),
                    )),
                )));
            }
            if let Expr::Cosh(arg) = neg_trig
                && let Some((a_c, off)) = extract_linear_in_t(arg, t)
                && off.is_zero()
            {
                return Some(simp(Expr::mul(
                    Expr::div(coeff, Expr::int(2)),
                    Expr::ln(Expr::sub(
                        Expr::int(1),
                        Expr::div(
                            Expr::pow(a_c, Expr::int(2)),
                            Expr::pow(s.clone(), Expr::int(2)),
                        ),
                    )),
                )));
            }
            None
        };
        if let Some(r) = match_one_minus_trig(a, &b_eff).or_else(|| match_one_minus_trig(&b_eff, a))
        {
            return Some(r);
        }
    }
    None
}

fn extract_neg_const_t_sq(arg: &Expr, t: &str) -> Option<Expr> {
    let pos = match arg {
        Expr::Neg(inner) => inner.as_ref(),
        Expr::Mul(a, b) => {
            if matches!(a.as_ref(), Expr::Const(r) if num_traits::Signed::is_negative(r)) {
                return extract_pos_const_t_sq(
                    &Expr::mul(Expr::neg((**a).clone()), (**b).clone()),
                    t,
                );
            }
            if matches!(b.as_ref(), Expr::Const(r) if num_traits::Signed::is_negative(r)) {
                return extract_pos_const_t_sq(
                    &Expr::mul((**a).clone(), Expr::neg((**b).clone())),
                    t,
                );
            }
            return None;
        }
        _ => return None,
    };
    extract_pos_const_t_sq(pos, t)
}

fn extract_pos_const_t_sq(e: &Expr, t: &str) -> Option<Expr> {
    let mut factors = Vec::new();
    flatten_mul(e, &mut factors);
    let mut consts = Vec::new();
    let mut got_t2 = false;
    for f in factors {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if !has_var(&f, t) {
            consts.push(f);
        } else if !got_t2
            && let Expr::Div(num, den) = &f
            && !has_var(den, t)
            && matches!(num.as_ref(), Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == t) && *p.as_ref() == Expr::int(2))
        {
            consts.push(Expr::div(Expr::int(1), (**den).clone()));
            got_t2 = true;
        } else if !got_t2
            && matches!(&f, Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == t) && *p.as_ref() == Expr::int(2))
        {
            got_t2 = true;
        } else {
            return None;
        }
    }
    if !got_t2 {
        return None;
    }
    let c = consts
        .into_iter()
        .reduce(Expr::mul)
        .unwrap_or_else(|| Expr::int(1));
    Some(simp(c))
}

/// Close infinite geometric series `sum(c * r^idx, idx, lo, inf)` arising from
/// periodic `unit_step(t - n*k)` Laplace trains (valid in the Laplace convergence half-plane).
fn sum_laplace_geometric(body: &Expr, idx: &str, lo: &Expr) -> Option<Expr> {
    let lo_i = match lo {
        Expr::Const(r) if Rat::is_integer(r) => num_traits::ToPrimitive::to_i64(&r.to_integer())?,
        _ => return None,
    };
    let mut factors = Vec::new();
    flatten_mul(body, &mut factors);
    let mut consts = Vec::new();
    let mut ratio_factors = Vec::new();
    let mut saw_exp = false;
    let mut i = 0;
    while i < factors.len() {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let f = factors[i].clone();
        i += 1;
        if let Expr::Div(num, den) = &f
            && !has_var(den, idx)
        {
            consts.push(Expr::div(Expr::int(1), (**den).clone()));
            flatten_mul(num, &mut factors);
            continue;
        }
        if !has_var(&f, idx) {
            consts.push(f);
            continue;
        }
        if let Expr::Exp(arg) = &f
            && let Some((slope, off)) = extract_linear_in_t(arg, idx)
            && !slope.is_zero()
        {
            saw_exp = true;
            ratio_factors.push(Expr::exp(slope));
            if !off.is_zero() {
                consts.push(Expr::exp(off));
            }
            continue;
        }
        if let Expr::Pow(base, exp) = &f
            && !has_var(base, idx)
            && let Some((slope, off)) = extract_linear_in_t(exp, idx)
            && !slope.is_zero()
        {
            ratio_factors.push(Expr::pow((**base).clone(), slope));
            if !off.is_zero() {
                consts.push(Expr::pow((**base).clone(), off));
            }
            continue;
        }
        return None;
    }
    if !saw_exp || ratio_factors.is_empty() {
        return None;
    }
    let c = simp(
        consts
            .into_iter()
            .reduce(Expr::mul)
            .unwrap_or_else(|| Expr::int(1)),
    );
    let r = simp(
        ratio_factors
            .into_iter()
            .reduce(Expr::mul)
            .unwrap_or_else(|| Expr::int(1)),
    );
    let first = if lo_i == 0 {
        c
    } else {
        simp(Expr::mul(c, Expr::pow(r.clone(), Expr::int(lo_i))))
    };
    Some(simp(Expr::div(first, Expr::sub(Expr::int(1), r))))
}

fn subst_var_expr(expr: &Expr, var: &str, repl: &Expr) -> Expr {
    match expr {
        Expr::Var(v) if v == var => repl.clone(),
        Expr::Neg(a) => Expr::neg(subst_var_expr(a, var, repl)),
        Expr::Add(a, b) => Expr::add(subst_var_expr(a, var, repl), subst_var_expr(b, var, repl)),
        Expr::Sub(a, b) => Expr::sub(subst_var_expr(a, var, repl), subst_var_expr(b, var, repl)),
        Expr::Mul(a, b) => Expr::mul(subst_var_expr(a, var, repl), subst_var_expr(b, var, repl)),
        Expr::Div(a, b) => Expr::div(subst_var_expr(a, var, repl), subst_var_expr(b, var, repl)),
        Expr::Pow(a, b) => Expr::pow(subst_var_expr(a, var, repl), subst_var_expr(b, var, repl)),
        Expr::Sin(a) => Expr::sin(subst_var_expr(a, var, repl)),
        Expr::Cos(a) => Expr::cos(subst_var_expr(a, var, repl)),
        Expr::Tan(a) => Expr::tan(subst_var_expr(a, var, repl)),
        Expr::Exp(a) => Expr::exp(subst_var_expr(a, var, repl)),
        Expr::Ln(a) => Expr::ln(subst_var_expr(a, var, repl)),
        Expr::Sqrt(a) => Expr::sqrt(subst_var_expr(a, var, repl)),
        Expr::Sinh(a) => Expr::sinh(subst_var_expr(a, var, repl)),
        Expr::Cosh(a) => Expr::cosh(subst_var_expr(a, var, repl)),
        Expr::Tanh(a) => Expr::tanh(subst_var_expr(a, var, repl)),
        Expr::Asin(a) => Expr::asin(subst_var_expr(a, var, repl)),
        Expr::Acos(a) => Expr::acos(subst_var_expr(a, var, repl)),
        Expr::Atan(a) => Expr::atan(subst_var_expr(a, var, repl)),
        Expr::Abs(a) => Expr::abs(subst_var_expr(a, var, repl)),
        Expr::SpecialFn(kind, args) => Expr::special_fn(
            *kind,
            args.iter().map(|a| subst_var_expr(a, var, repl)).collect(),
        ),
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|a| subst_var_expr(a, var, repl)).collect(),
        ),
        _ => expr.clone(),
    }
}
