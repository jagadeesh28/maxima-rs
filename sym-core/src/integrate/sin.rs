//! Elementary-function integration rules (Moses' SIN).

use super::{Expr, is_constant_wrt, linear_in_symbolic};
fn linear_coeff_expr(u: &Expr, var: &str) -> Option<Expr> {
    let (a, _) = linear_in_symbolic(u, var)?;
    if a.is_zero() { None } else { Some(a) }
}

fn div_by_coeff(numer: Expr, a: Expr) -> Expr {
    if a.is_one() {
        numer
    } else {
        Expr::div(numer, a)
    }
}

fn simplify_param(e: Expr) -> Expr {
    crate::poly::ratsimp(&e).unwrap_or_else(|_| crate::poly::expand(&e))
}

pub(crate) fn extract_exp_form(e: &Expr, var: &str) -> Option<(Expr, Expr, Expr)> {
    match e {
        Expr::Exp(u) if !is_constant_wrt(u, var) => Some((Expr::E, (**u).clone(), Expr::int(1))),
        Expr::Pow(base, u) if is_constant_wrt(base, var) && !is_constant_wrt(u, var) => {
            Some(((**base).clone(), (**u).clone(), Expr::int(1)))
        }
        Expr::Pow(inner, v) if is_constant_wrt(v, var) => {
            let (base, u, outer) = extract_exp_form(inner, var)?;
            let new_outer = if outer.is_one() {
                (**v).clone()
            } else {
                simplify_param(Expr::mul(outer, (**v).clone()))
            };
            Some((base, u, new_outer))
        }
        Expr::Sqrt(inner) => {
            let (base, u, outer) = extract_exp_form(inner, var)?;
            let new_outer = if outer.is_one() {
                Expr::frac(1, 2)
            } else {
                simplify_param(Expr::div(outer, Expr::int(2)))
            };
            Some((base, u, new_outer))
        }
        Expr::Div(num, den) if num.is_one() => {
            let (base, u, outer) = extract_exp_form(den, var)?;
            Some((base, u, simplify_param(Expr::neg(outer))))
        }
        _ => None,
    }
}

#[cfg(feature = "specfn")]
fn extract_var_power(e: &Expr, var: &str) -> Option<Expr> {
    match e {
        Expr::Var(v) if v == var => Some(Expr::int(1)),
        Expr::Sqrt(inner) => {
            let r = extract_var_power(inner, var)?;
            Some(simplify_param(Expr::div(r, Expr::int(2))))
        }
        Expr::Pow(base, exp) if is_constant_wrt(exp, var) => {
            let r = extract_var_power(base, var)?;
            if r.is_one() {
                Some((**exp).clone())
            } else {
                Some(simplify_param(Expr::mul(r, (**exp).clone())))
            }
        }
        _ => None,
    }
}

fn effective_rate(base: &Expr, c: &Expr, outer_v: &Expr) -> Expr {
    let vc = simplify_param(Expr::mul(outer_v.clone(), c.clone()));
    if matches!(base, Expr::E) {
        vc
    } else {
        Expr::mul(vc, Expr::ln(base.clone()))
    }
}

#[cfg(feature = "specfn")]
fn ibp_poly_exp(n: u32, w: &Expr, k: &Expr, exp_factor: &Expr) -> Expr {
    if n == 0 {
        return Expr::div(exp_factor.clone(), k.clone());
    }
    let mut acc = Expr::div(exp_factor.clone(), k.clone());
    for j in 1..=n {
        let wj = if j == 1 {
            w.clone()
        } else {
            Expr::pow(w.clone(), Expr::int(i64::from(j)))
        };
        let term = Expr::div(Expr::mul(wj, exp_factor.clone()), k.clone());
        let sub = Expr::mul(Expr::div(Expr::int(i64::from(j)), k.clone()), acc);
        acc = Expr::sub(term, sub);
    }
    acc
}

#[cfg(feature = "specfn")]
fn extract_power_exponent(u: &Expr, var: &str) -> Option<(Expr, Expr, Expr)> {
    if let Some((c, d)) = linear_in_symbolic(u, var)
        && !c.is_zero()
    {
        return Some((c, Expr::int(1), d));
    }
    match u {
        Expr::Add(a, b) => {
            if is_constant_wrt(a, var) {
                let (c, r, d) = extract_power_exponent(b, var)?;
                return Some((c, r, simplify_param(Expr::add((**a).clone(), d))));
            }
            if is_constant_wrt(b, var) {
                let (c, r, d) = extract_power_exponent(a, var)?;
                return Some((c, r, simplify_param(Expr::add(d, (**b).clone()))));
            }
            None
        }
        Expr::Sub(a, b) => {
            if is_constant_wrt(b, var) {
                let (c, r, d) = extract_power_exponent(a, var)?;
                return Some((c, r, simplify_param(Expr::sub(d, (**b).clone()))));
            }
            None
        }
        Expr::Mul(a, b) => {
            if is_constant_wrt(a, var) {
                let (c, r, d) = extract_power_exponent(b, var)?;
                return Some((
                    simplify_param(Expr::mul((**a).clone(), c)),
                    r,
                    simplify_param(Expr::mul((**a).clone(), d)),
                ));
            }
            if is_constant_wrt(b, var) {
                let (c, r, d) = extract_power_exponent(a, var)?;
                return Some((
                    simplify_param(Expr::mul(c, (**b).clone())),
                    r,
                    simplify_param(Expr::mul(d, (**b).clone())),
                ));
            }
            None
        }
        _ => {
            let r = extract_var_power(u, var)?;
            (!r.is_zero()).then(|| (Expr::int(1), r, Expr::int(0)))
        }
    }
}

#[cfg(feature = "specfn")]
pub(crate) fn integrate_z_pow_times_exp_form(
    m: &Expr,
    base: &Expr,
    u: &Expr,
    outer_v: &Expr,
    orig: &Expr,
    full: &Expr,
    var: &str,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || super::is_proven_non_elementary(full, var) {
        return None;
    }
    let (c, r, d) = extract_power_exponent(u, var)?;
    if c.is_zero() || r.is_zero() {
        return None;
    }
    let k = effective_rate(base, &c, outer_v);
    if k.is_zero() {
        return None;
    }
    if m.is_zero() && r.is_one() {
        return Some(div_by_coeff(orig.clone(), k));
    }
    if m.is_zero() && r == Expr::frac(1, 2) {
        let sqrt_z = Expr::sqrt(Expr::var(var));
        let numer = Expr::mul(
            Expr::int(2),
            Expr::mul(
                Expr::sub(Expr::mul(k.clone(), sqrt_z), Expr::int(1)),
                orig.clone(),
            ),
        );
        return Some(Expr::div(numer, Expr::pow(k, Expr::int(2))));
    }
    if matches!(base, Expr::E)
        && outer_v.is_one()
        && r.is_one()
        && matches!(m, Expr::Const(q) if crate::rational::Rat::is_integer(q)
            && q.numer() > &num_bigint::BigInt::from(0))
    {
        return None;
    }

    if r == Expr::int(2)
        && let Expr::Const(mr) = m
        && crate::rational::Rat::is_integer(mr)
    {
        use num_traits::ToPrimitive;
        if let Some(mi) = mr.numer().to_i64()
            && mi >= 1
            && mi % 2 == 1
            && mi <= 13
        {
            let q = ((mi - 1) / 2) as u32;
            let w = Expr::pow(Expr::var(var), Expr::int(2));
            let vd = if d.is_zero() {
                Expr::int(1)
            } else if matches!(base, Expr::E) {
                Expr::exp(simplify_param(Expr::mul(outer_v.clone(), d.clone())))
            } else {
                Expr::pow(
                    base.clone(),
                    simplify_param(Expr::mul(outer_v.clone(), d.clone())),
                )
            };
            let exp_factor = if vd.is_one() {
                Expr::exp(Expr::mul(k.clone(), w.clone()))
            } else {
                Expr::mul(vd, Expr::exp(Expr::mul(k.clone(), w.clone())))
            };
            return Some(Expr::div(
                ibp_poly_exp(q, &w, &k, &exp_factor),
                Expr::int(2),
            ));
        }
    }

    let p = simplify_param(Expr::add(m.clone(), Expr::int(1)));
    let s = simplify_param(Expr::div(p.clone(), r.clone()));
    let z = Expr::var(var);
    let zr = if r.is_one() {
        z.clone()
    } else {
        Expr::pow(z.clone(), r.clone())
    };
    let w = Expr::neg(Expr::mul(k, zr));
    let zp = if p.is_one() { z } else { Expr::pow(z, p) };
    let ws = if s.is_one() {
        w.clone()
    } else {
        Expr::pow(w.clone(), s.clone())
    };
    let vd = if d.is_zero() {
        Expr::int(1)
    } else {
        let vd = if outer_v.is_one() {
            d
        } else {
            simplify_param(Expr::mul(outer_v.clone(), d))
        };
        if matches!(base, Expr::E) {
            Expr::exp(vd)
        } else {
            Expr::pow(base.clone(), vd)
        }
    };
    let mut numer = Expr::mul(zp, Expr::gamma_incomplete(s, w));
    if !vd.is_one() {
        numer = Expr::mul(vd, numer);
    }
    let denom = if r.is_one() { ws } else { Expr::mul(r, ws) };
    Some(Expr::div(Expr::neg(numer), denom))
}

#[cfg(feature = "specfn")]
pub(crate) fn try_integrate_exp_form_expr(expr: &Expr, var: &str) -> Option<Expr> {
    let (base, u, outer_v) = extract_exp_form(expr, var)?;
    integrate_z_pow_times_exp_form(&Expr::int(0), &base, &u, &outer_v, expr, expr, var)
}

fn match_linear_exp_den(expr: &Expr, var: &str) -> Option<(Expr, Expr, Expr, Expr)> {
    let extract = |term: &Expr| -> Option<(Expr, Expr, Expr)> {
        if let Some((base, u, outer)) = extract_exp_form(term, var)
            && matches!(base, Expr::E)
            && outer.is_one()
            && let Some((c, _d)) = linear_in_symbolic(&u, var)
        {
            return Some((Expr::int(1), term.clone(), c));
        }
        if let Expr::Mul(a, b) = term {
            if is_constant_wrt(a, var)
                && let Some((base, u, outer)) = extract_exp_form(b, var)
                && matches!(base, Expr::E)
                && outer.is_one()
                && let Some((c, _d)) = linear_in_symbolic(&u, var)
            {
                return Some(((**a).clone(), (**b).clone(), c));
            }
            if is_constant_wrt(b, var)
                && let Some((base, u, outer)) = extract_exp_form(a, var)
                && matches!(base, Expr::E)
                && outer.is_one()
                && let Some((c, _d)) = linear_in_symbolic(&u, var)
            {
                return Some(((**b).clone(), (**a).clone(), c));
            }
        }
        None
    };
    match expr {
        Expr::Add(a, b) => {
            if is_constant_wrt(a, var)
                && let Some((coef, e, c)) = extract(b)
            {
                return Some((coef, e, (**a).clone(), c));
            }
            if is_constant_wrt(b, var)
                && let Some((coef, e, c)) = extract(a)
            {
                return Some((coef, e, (**b).clone(), c));
            }
        }
        Expr::Sub(a, b) => {
            if is_constant_wrt(a, var)
                && let Some((coef, e, c)) = extract(b)
            {
                return Some((Expr::neg(coef), e, (**a).clone(), c));
            }
            if is_constant_wrt(b, var)
                && let Some((coef, e, c)) = extract(a)
            {
                return Some((coef, e, Expr::neg((**b).clone()), c));
            }
        }
        _ => {}
    }
    None
}

pub(crate) fn try_u_sub(expr: &Expr, var: &str) -> Option<Expr> {
    use crate::diff::differentiate;
    use crate::poly::ratsimp;
    if crate::cancel::is_cancelled() || super::is_proven_non_elementary(expr, var) {
        return None;
    }
    match expr {
        Expr::Mul(lhs, rhs) => {
            let mut factors = Vec::new();
            fn collect_inner<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
                if let Expr::Mul(a, b) = e {
                    collect_inner(a, out);
                    collect_inner(b, out);
                } else {
                    out.push(e);
                }
            }
            collect_inner(expr, &mut factors);
            if factors.len() >= 2 {
                let mut k = Expr::int(0);
                let mut all_exp = true;
                for factor in factors {
                    if let Some((base, u, outer_v)) = extract_exp_form(factor, var)
                        && let Some((c, _d)) = linear_in_symbolic(&u, var)
                    {
                        k = Expr::add(k, effective_rate(&base, &c, &outer_v));
                    } else {
                        all_exp = false;
                        break;
                    }
                }
                k = simplify_param(k);
                if all_exp && !k.is_zero() {
                    return Some(div_by_coeff(expr.clone(), k));
                }
            }
            for (f, h) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())] {
                let pow_pair = match f {
                    Expr::Pow(u, p) if is_constant_wrt(p, var) => Some((u.as_ref(), (**p).clone())),
                    Expr::Sqrt(u) => Some((u.as_ref(), Expr::frac(1, 2))),
                    _ => None,
                };
                if let Some((u, p)) = pow_pair {
                    let du = differentiate(u, var);
                    if !du.is_zero()
                        && let Ok(ratio) = ratsimp(&Expr::div(h.clone(), du))
                        && is_constant_wrt(&ratio, var)
                        && !ratio.is_zero()
                    {
                        if p == Expr::int(-1) {
                            return Some(Expr::mul(ratio, Expr::ln(u.clone())));
                        }
                        let p1 = simplify_param(Expr::add(p, Expr::int(1)));
                        if !p1.is_zero() {
                            return Some(Expr::div(
                                Expr::mul(ratio, Expr::pow(u.clone(), p1.clone())),
                                p1,
                            ));
                        }
                    }
                }
                if let Expr::Exp(u) = f {
                    let du = differentiate(u, var);
                    if !du.is_zero()
                        && let Ok(ratio) = ratsimp(&Expr::div(h.clone(), du))
                        && is_constant_wrt(&ratio, var)
                        && !ratio.is_zero()
                    {
                        return Some(Expr::mul(ratio, f.clone()));
                    }
                }
                if let Expr::Pow(base, u) = f
                    && is_constant_wrt(base, var)
                {
                    let du = differentiate(u, var);
                    if !du.is_zero()
                        && let Ok(ratio) = ratsimp(&Expr::div(
                            h.clone(),
                            Expr::mul(
                                du,
                                if matches!(base.as_ref(), Expr::E) {
                                    Expr::int(1)
                                } else {
                                    Expr::ln((**base).clone())
                                },
                            ),
                        ))
                        && is_constant_wrt(&ratio, var)
                        && !ratio.is_zero()
                    {
                        return Some(Expr::mul(ratio, Expr::pow((**base).clone(), (**u).clone())));
                    }
                }
            }
            None
        }
        Expr::Div(num, den) => {
            #[cfg(feature = "specfn")]
            if let Some((base, u, outer_v)) = extract_exp_form(num, var)
                && let Some(r_den) = extract_var_power(den, var)
            {
                let m = simplify_param(Expr::neg(r_den));
                if let Some(res) =
                    integrate_z_pow_times_exp_form(&m, &base, &u, &outer_v, num, expr, var)
                {
                    return Some(res);
                }
            }
            #[cfg(feature = "specfn")]
            if is_constant_wrt(num, var)
                && let Some((base, u, outer_v)) = extract_exp_form(den, var)
            {
                let neg_v = simplify_param(Expr::neg(outer_v));
                if let Some(res) = integrate_z_pow_times_exp_form(
                    &Expr::int(0),
                    &base,
                    &u,
                    &neg_v,
                    &Expr::div(Expr::int(1), (**den).clone()),
                    expr,
                    var,
                ) {
                    return Some(if num.is_one() {
                        res
                    } else {
                        Expr::mul((**num).clone(), res)
                    });
                }
            }
            #[cfg(feature = "specfn")]
            if let Some((Expr::E, u_num, v_num)) = extract_exp_form(num, var)
                && v_num.is_one()
                && let Some((c_num, d_num)) = linear_in_symbolic(&u_num, var)
                && d_num.is_zero()
                && let Some((b_coef, _e2, a_const, c_den)) = match_linear_exp_den(den, var)
                && ratsimp(&Expr::sub(c_den, Expr::mul(Expr::int(2), c_num.clone())))
                    .is_ok_and(|z| z.is_zero())
            {
                let sqrt_ab = Expr::sqrt(Expr::mul(a_const, b_coef.clone()));
                let arg = Expr::div(Expr::mul(b_coef, (**num).clone()), sqrt_ab.clone());
                return Some(Expr::div(Expr::atan(arg), Expr::mul(sqrt_ab, c_num)));
            }
            #[cfg(feature = "specfn")]
            if let Some((big_b, _en, big_a, c_num)) = match_linear_exp_den(num, var)
                && let Some((b_coef, _ed, a_const, c_den)) = match_linear_exp_den(den, var)
                && !a_const.is_zero()
                && !b_coef.is_zero()
                && !c_den.is_zero()
                && ratsimp(&Expr::sub(c_num, c_den.clone())).is_ok_and(|z| z.is_zero())
            {
                let z = Expr::var(var);
                let term1 = Expr::div(Expr::mul(big_a.clone(), z), a_const.clone());
                let coeff = Expr::sub(
                    Expr::mul(big_a, b_coef.clone()),
                    Expr::mul(big_b, a_const.clone()),
                );
                let denom = Expr::mul(Expr::mul(a_const, b_coef), c_den);
                let term2 = Expr::div(Expr::mul(coeff, Expr::ln((**den).clone())), denom);
                return Some(Expr::sub(term1, term2));
            }
            if is_constant_wrt(num, var) {
                let (linear, power) = match den.as_ref() {
                    Expr::Pow(base, exp) if matches!(exp.as_ref(), Expr::Const(r) if *r == crate::rational::Rat::from_int(2)) => {
                        (base.as_ref(), 2)
                    }
                    other => (other, 1),
                };
                if let Some((b, _exp, a, c)) = match_linear_exp_den(linear, var)
                    && !a.is_zero()
                    && !c.is_zero()
                {
                    let z = Expr::var(var);
                    let linear_exp = Expr::ln(linear.clone());
                    let base_result = if power == 1 {
                        Expr::sub(
                            Expr::div(z, a.clone()),
                            Expr::div(linear_exp, Expr::mul(a.clone(), c)),
                        )
                    } else {
                        let a2 = Expr::pow(a.clone(), Expr::int(2));
                        Expr::add(
                            Expr::sub(
                                Expr::div(z, a2.clone()),
                                Expr::div(linear_exp, Expr::mul(a2, c.clone())),
                            ),
                            Expr::div(Expr::int(1), Expr::mul(Expr::mul(a, c), linear.clone())),
                        )
                    };
                    let _ = b;
                    return Some(if num.is_one() {
                        base_result
                    } else {
                        Expr::mul((**num).clone(), base_result)
                    });
                }
            }
            let du = differentiate(den, var);
            if !du.is_zero()
                && let Ok(ratio) = ratsimp(&Expr::div((**num).clone(), du))
                && is_constant_wrt(&ratio, var)
                && !ratio.is_zero()
            {
                return Some(Expr::mul(ratio, Expr::ln((**den).clone())));
            }
            None
        }
        _ => None,
    }
}

#[cfg(feature = "specfn")]
pub(crate) fn try_integrate_product_special(expr: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() || super::is_proven_non_elementary(expr, var) {
        return None;
    }
    let Expr::Mul(lhs, rhs) = expr else {
        return None;
    };
    for (pow_side, exp_side) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())] {
        if let Some(m) = extract_var_power(pow_side, var)
            && let Some((base, u, outer_v)) = extract_exp_form(exp_side, var)
            && outer_v.is_one()
            && let Some(res) =
                integrate_z_pow_times_exp_form(&m, &base, &u, &outer_v, exp_side, expr, var)
        {
            return Some(res);
        }
    }
    None
}

/// Integrate an elementary function with a linear argument, if recognised.
pub(crate) fn integrate_elementary(expr: &Expr, var: &str) -> Option<Expr> {
    match expr {
        Expr::Sin(u) => {
            let a = linear_coeff_expr(u, var)?;
            Some(div_by_coeff(Expr::neg(Expr::cos((**u).clone())), a))
        }
        Expr::Cos(u) => {
            let a = linear_coeff_expr(u, var)?;
            Some(div_by_coeff(Expr::sin((**u).clone()), a))
        }
        Expr::Tan(u) => {
            let a = linear_coeff_expr(u, var)?;
            Some(div_by_coeff(
                Expr::neg(Expr::ln(Expr::cos((**u).clone()))),
                a,
            ))
        }
        Expr::Exp(u) => {
            if let Some(a) = linear_coeff_expr(u, var) {
                return Some(div_by_coeff(Expr::exp((**u).clone()), a));
            }
            #[cfg(feature = "specfn")]
            return try_integrate_exp_form_expr(expr, var);
            #[cfg(not(feature = "specfn"))]
            None
        }
        Expr::Sinh(u) => {
            let a = linear_coeff_expr(u, var)?;
            Some(div_by_coeff(Expr::cosh((**u).clone()), a))
        }
        Expr::Cosh(u) => {
            let a = linear_coeff_expr(u, var)?;
            Some(div_by_coeff(Expr::sinh((**u).clone()), a))
        }
        Expr::Tanh(u) => {
            let a = linear_coeff_expr(u, var)?;
            Some(div_by_coeff(Expr::ln(Expr::cosh((**u).clone())), a))
        }
        Expr::Ln(u) => {
            let a = linear_coeff_expr(u, var)?;
            let uu = (**u).clone();
            let top = Expr::sub(Expr::mul(uu.clone(), Expr::ln(uu.clone())), uu);
            Some(div_by_coeff(top, a))
        }
        Expr::Sqrt(u) => {
            if let Some(a) = linear_coeff_expr(u, var) {
                let uu = (**u).clone();
                let numer = Expr::mul(Expr::int(2), Expr::pow(uu, Expr::frac(3, 2)));
                return Some(Expr::div(numer, Expr::mul(Expr::int(3), a)));
            }
            #[cfg(feature = "specfn")]
            return try_integrate_exp_form_expr(expr, var);
            #[cfg(not(feature = "specfn"))]
            None
        }
        Expr::Asin(u) => {
            let a = linear_coeff_expr(u, var)?;
            let uu = (**u).clone();
            let sqrt_term =
                Expr::sqrt(Expr::sub(Expr::int(1), Expr::pow(uu.clone(), Expr::int(2))));
            let top = Expr::add(Expr::mul(uu.clone(), Expr::asin(uu)), sqrt_term);
            Some(div_by_coeff(top, a))
        }
        Expr::Acos(u) => {
            let a = linear_coeff_expr(u, var)?;
            let uu = (**u).clone();
            let sqrt_term =
                Expr::sqrt(Expr::sub(Expr::int(1), Expr::pow(uu.clone(), Expr::int(2))));
            let top = Expr::sub(Expr::mul(uu.clone(), Expr::acos(uu)), sqrt_term);
            Some(div_by_coeff(top, a))
        }
        Expr::Atan(u) => {
            let a = linear_coeff_expr(u, var)?;
            let uu = (**u).clone();
            let ln_term = Expr::div(
                Expr::ln(Expr::add(Expr::int(1), Expr::pow(uu.clone(), Expr::int(2)))),
                Expr::int(2),
            );
            let top = Expr::sub(Expr::mul(uu.clone(), Expr::atan(uu)), ln_term);
            Some(div_by_coeff(top, a))
        }
        Expr::Pow(c, u) if is_constant_wrt(c, var) => {
            if c.is_zero() {
                return Some(Expr::int(0));
            }
            if c.is_one() {
                return Some(Expr::var(var));
            }
            if let Some(a) = linear_coeff_expr(u, var) {
                if matches!(c.as_ref(), Expr::E) {
                    return Some(div_by_coeff(expr.clone(), a));
                }
                let denom = if a.is_one() {
                    Expr::ln((**c).clone())
                } else {
                    Expr::mul(a, Expr::ln((**c).clone()))
                };
                return Some(Expr::div(expr.clone(), denom));
            }
            #[cfg(feature = "specfn")]
            return try_integrate_exp_form_expr(expr, var);
            #[cfg(not(feature = "specfn"))]
            None
        }
        _ => None,
    }
}
