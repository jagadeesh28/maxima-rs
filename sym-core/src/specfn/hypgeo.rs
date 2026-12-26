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
        let f = factors[i].clone();
        i += 1;
        if let Expr::Div(num, den) = &f
            && !has_var(den, t)
        {
            consts.push(Expr::div(Expr::int(1), (**den).clone()));
            flatten_mul(num, &mut factors);
            continue;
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
        for (p_side, f_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
            if let Some(alpha) = extract_t_power(p_side, t) {
                // Multiplication by t^k rule: L{t^k * g(t)} = (-1)^k * d^k/ds^k (L{g(t)})
                if let Expr::Const(r) = &alpha
                    && Rat::is_integer(r)
                    && let Ok(k) = u32::try_from(r.to_integer())
                    && (1..=6).contains(&k)
                    && !matches!(f_side, Expr::SpecialFn(_, _))
                    && let Some(mut acc) = specint_core(f_side, t, s, allow_laplace_fallback)
                {
                    let s_name = match s {
                        Expr::Var(v) => Some(v.as_str()),
                        _ => None,
                    };
                    if let Some(sn) = s_name {
                        for _ in 0..k {
                            acc = simp(Expr::neg(crate::diff::differentiate(&acc, sn)));
                        }
                        return Some(acc);
                    }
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
                // t^v * bessel_j(v, a*t) => (2*a)^v * gamma(v + 1/2) / (sqrt(%pi) * (s^2 + a^2)^(v + 1/2))
                if let Expr::SpecialFn(SpecialFnKind::BesselJ, args) = f_side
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
                if let Expr::SpecialFn(SpecialFnKind::BesselI, args) = f_side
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
    if let Expr::Sqrt(inner) = e
        && matches!(inner.as_ref(), Expr::Var(v) if v == t)
    {
        return Some(Expr::constant(BigRational::new(1.into(), 2.into())));
    }
    if let Expr::Pow(b, exp) = e
        && matches!(b.as_ref(), Expr::Var(v) if v == t)
        && !has_var(exp, t)
    {
        return Some((**exp).clone());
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
        (SpecialFnKind::BesselJ, [v, arg]) => {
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
        (SpecialFnKind::BesselI, [v, arg]) => {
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
        _ => None,
    }
}
