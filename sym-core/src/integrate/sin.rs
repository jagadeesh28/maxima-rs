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

#[cfg(feature = "specfn")]
fn as_general_power(e: &Expr, var: &str) -> Option<(Expr, Expr)> {
    match e {
        Expr::Var(v) if v == var => Some((Expr::var(var), Expr::int(1))),
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Var(v) if v == var) => {
            if is_constant_wrt(exp, var) {
                Some((Expr::var(var), (**exp).clone()))
            } else {
                None
            }
        }
        Expr::Sqrt(base) if matches!(base.as_ref(), Expr::Var(v) if v == var) => {
            Some((Expr::var(var), Expr::frac(1, 2)))
        }
        _ => None,
    }
}

#[cfg(feature = "specfn")]
fn try_integrate_exp_special_inner(
    expr: &Expr,
    var: &str,
    base: &Expr,
    u: &Expr,
    d: &Expr,
) -> Option<Expr> {
    if let Expr::Mul(c, p) = u
        && is_constant_wrt(c, var)
    {
        if let Expr::Sqrt(z) = p.as_ref()
            && matches!(z.as_ref(), Expr::Var(v) if v == var)
        {
            let k = if matches!(base, Expr::E) {
                c.as_ref().clone()
            } else {
                Expr::mul(c.as_ref().clone(), Expr::ln(base.clone()))
            };
            return Some(Expr::mul(
                Expr::int(2),
                Expr::div(
                    Expr::mul(
                        Expr::sub(
                            Expr::mul(k.clone(), Expr::sqrt(Expr::var(var))),
                            Expr::int(1),
                        ),
                        expr.clone(),
                    ),
                    Expr::pow(k, Expr::int(2)),
                ),
            ));
        }
        if let Expr::Pow(z, r) = p.as_ref()
            && matches!(z.as_ref(), Expr::Var(v) if v == var)
            && is_constant_wrt(r, var)
        {
            let k = if matches!(base, Expr::E) {
                c.as_ref().clone()
            } else {
                Expr::mul(c.as_ref().clone(), Expr::ln(base.clone()))
            };
            let zp = Expr::pow(Expr::var(var), (**r).clone());
            let w = Expr::neg(Expr::mul(k, zp));
            let gamma_a = Expr::div(Expr::int(1), (**r).clone());
            let zpow = Expr::pow(w.clone(), Expr::div(Expr::int(1), (**r).clone()));
            let numer = Expr::neg(Expr::mul(
                Expr::var(var),
                Expr::gamma_incomplete(gamma_a, w),
            ));
            return Some(Expr::div(numer, Expr::mul((**r).clone(), zpow)));
        }
    }
    let (c, r) = match u {
        Expr::Sqrt(z) if matches!(z.as_ref(), Expr::Var(v) if v == var) => {
            let c = d.clone();
            (c, Expr::frac(1, 2))
        }
        _ => {
            let (coef, rem) = linear_in_symbolic(u, var)?;
            if rem.variables().iter().any(|v| v == var) {
                return None;
            }
            if let Some((_z, r)) = as_general_power(&rem, var) {
                (coef, r)
            } else {
                (coef, Expr::int(1))
            }
        }
    };

    // Square-root exponential form.
    if r == Expr::frac(1, 2) {
        let z = Expr::var(var);
        let k = if matches!(base, Expr::E) {
            c.clone()
        } else {
            Expr::mul(c, Expr::ln(base.clone()))
        };
        let result = Expr::mul(
            Expr::int(2),
            Expr::div(
                Expr::mul(
                    Expr::sub(
                        Expr::mul(k.clone(), Expr::pow(z.clone(), Expr::frac(1, 2))),
                        Expr::int(1),
                    ),
                    expr.clone(),
                ),
                Expr::pow(k.clone(), Expr::int(2)),
            ),
        );
        return Some(result);
    }

    if r.is_zero() {
        return None;
    }
    if matches!(expr, Expr::Exp(_))
        && matches!(&r, Expr::Const(q) if q.numer() >= &num_bigint::BigInt::from(2))
    {
        return None;
    }
    let k = if matches!(base, Expr::E) {
        c
    } else {
        Expr::mul(c, Expr::ln(base.clone()))
    };
    if k.is_zero() {
        return None;
    }
    let z = Expr::var(var);
    let zp = Expr::pow(z.clone(), r.clone());
    let w = Expr::neg(Expr::mul(k.clone(), zp.clone()));
    let gamma_a = Expr::div(Expr::int(1), r.clone());
    let base_d = if d.is_zero() {
        Expr::int(1)
    } else {
        Expr::pow(base.clone(), d.clone())
    };
    let zpow = Expr::pow(w.clone(), Expr::div(Expr::int(1), r.clone()));
    let numer = Expr::neg(Expr::mul(
        Expr::mul(base_d, z),
        Expr::gamma_incomplete(gamma_a, w.clone()),
    ));
    let denom = Expr::mul(r, zpow);
    Some(Expr::div(numer, denom))
}

#[cfg(feature = "specfn")]
fn try_integrate_exp_special(expr: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() || super::is_proven_non_elementary(expr, var) {
        return None;
    }
    match expr {
        Expr::Exp(u) => {
            if let Some((c, _b)) = linear_in_symbolic(u, var)
                && !c.is_zero()
            {
                return Some(div_by_coeff(Expr::exp((**u).clone()), c));
            }
            if let Expr::Mul(a, z) = u.as_ref()
                && linear_in_symbolic(a, var).is_some()
                && as_general_power(z, var).is_some()
            {
                return try_integrate_exp_special_inner(expr, var, &Expr::E, u, &Expr::int(0));
            }
            try_integrate_exp_special_inner(expr, var, &Expr::E, u, &Expr::int(0))
        }
        Expr::Pow(base, u) if is_constant_wrt(base, var) => {
            let d = Expr::int(0);
            try_integrate_exp_special_inner(expr, var, base, u, &d)
        }
        _ => None,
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
        let vd = if d.is_zero() {
            Expr::int(1)
        } else {
            if matches!(base, Expr::E) {
                Expr::exp(d.clone())
            } else {
                Expr::pow(base.clone(), d.clone())
            }
        };
        let linear_exp = if matches!(base, Expr::E) {
            Expr::exp(Expr::add(Expr::mul(k.clone(), Expr::var(var)), d))
        } else {
            Expr::pow(base.clone(), Expr::add(Expr::mul(c, Expr::var(var)), d))
        };
        let result = if vd.is_one() {
            linear_exp
        } else {
            Expr::mul(vd, linear_exp)
        };
        return Some(div_by_coeff(result, k));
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

    if r == Expr::frac(1, 2)
        && let Expr::Const(mr) = m
        && crate::rational::Rat::is_integer(mr)
    {
        use num_traits::ToPrimitive;
        if let Some(mi) = mr.numer().to_i64()
            && (1..=6).contains(&mi)
        {
            let deg = (2 * mi + 1) as u32;
            let w = Expr::sqrt(Expr::var(var));
            let exp_factor = Expr::exp(Expr::mul(k.clone(), w.clone()));
            return Some(Expr::mul(
                Expr::int(2),
                ibp_poly_exp(deg, &w, &k, &exp_factor),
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
            && let Some((c, d)) = linear_in_symbolic(&u, var)
            && d.is_zero()
        {
            return Some((Expr::int(1), term.clone(), c));
        }
        if let Expr::Mul(a, b) = term
            && is_constant_wrt(a, var)
            && let Some((base, u, outer)) = extract_exp_form(b, var)
            && matches!(base, Expr::E)
            && outer.is_one()
            && let Some((c, d)) = linear_in_symbolic(&u, var)
            && d.is_zero()
        {
            return Some(((**a).clone(), (**b).clone(), c));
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
                        && let Some((c, d)) = linear_in_symbolic(&u, var)
                        && d.is_zero()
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

    // z^m * base^(c*z^r+d)
    for (power, exponent) in [(lhs, rhs), (rhs, lhs)] {
        let m = match power.as_ref() {
            Expr::Var(v) if v == var => Some(Expr::int(1)),
            Expr::Sqrt(base) if matches!(base.as_ref(), Expr::Var(v) if v == var) => {
                Some(Expr::frac(1, 2))
            }
            Expr::Sqrt(base)
                if matches!(base.as_ref(), Expr::Pow(z, exp)
                    if matches!(z.as_ref(), Expr::Var(v) if v == var)
                        && is_constant_wrt(exp, var)) =>
            {
                Some(Expr::int(1))
            }
            Expr::Pow(base, exp)
                if matches!(base.as_ref(), Expr::Var(v) if v == var)
                    && is_constant_wrt(exp, var) =>
            {
                Some((**exp).clone())
            }
            _ => None,
        };
        if let Some(m) = m {
            let (base, u) = match exponent.as_ref() {
                Expr::Exp(u) => (Expr::E, (**u).clone()),
                Expr::Pow(base, u) if is_constant_wrt(base, var) => {
                    ((**base).clone(), (**u).clone())
                }
                _ => continue,
            };
            if matches!(power.as_ref(), Expr::Sqrt(base)
                if matches!(base.as_ref(), Expr::Pow(z, _)
                    if matches!(z.as_ref(), Expr::Var(v) if v == var)))
                && matches!(base, Expr::E)
                && let Some((a, d)) = linear_in_symbolic(&u, var)
                && d.is_zero()
                && !a.is_zero()
            {
                let z = Expr::var(var);
                let antiderivative = Expr::div(
                    Expr::mul(
                        Expr::sub(Expr::mul(a.clone(), z), Expr::int(1)),
                        Expr::exp(u.clone()),
                    ),
                    Expr::pow(a, Expr::int(2)),
                );
                return Some(antiderivative);
            }
            if let Some(res) =
                integrate_z_pow_times_exp_form(&m, &base, &u, &Expr::int(1), exponent, expr, var)
            {
                return Some(res);
            }
            if matches!(base, Expr::E)
                && matches!(&m, Expr::Const(r) if crate::rational::Rat::is_integer(r) && r.numer() > &num_bigint::BigInt::from(0))
            {
                let r_one = linear_in_symbolic(&u, var).is_some();
                if r_one {
                    continue;
                }
            }
            if let Some((c, d)) = linear_in_symbolic(&u, var) {
                let k = if matches!(base, Expr::E) {
                    c
                } else {
                    Expr::mul(c, Expr::ln(base.clone()))
                };
                let r = Expr::int(1);
                let v = Expr::add(m, Expr::int(1));
                let gamma_a = Expr::div(v.clone(), r.clone());
                let w = Expr::neg(Expr::mul(k.clone(), Expr::pow(Expr::var(var), r.clone())));
                let base_d = if d.is_zero() {
                    Expr::int(1)
                } else {
                    Expr::pow(base.clone(), d)
                };
                let zp = Expr::pow(Expr::var(var), v.clone());
                let wp = Expr::pow(w.clone(), v.clone());
                let numer = Expr::neg(Expr::mul(
                    Expr::mul(base_d, Expr::mul(zp, Expr::gamma_incomplete(gamma_a, w))),
                    Expr::int(1),
                ));
                return Some(Expr::div(numer, wp));
            }
        }
    }

    // Product of two linear exponentials.
    let exponential = |e: &Expr| -> Option<(Expr, Expr)> {
        match e {
            Expr::Exp(u) => Some((Expr::E, (**u).clone())),
            Expr::Pow(base, u) if is_constant_wrt(base, var) => {
                Some(((**base).clone(), (**u).clone()))
            }
            _ => None,
        }
    };
    if let (Some((b1, u1)), Some((b2, u2))) = (exponential(lhs), exponential(rhs)) {
        let (c1, _d1) = linear_in_symbolic(&u1, var)?;
        let (c2, _d2) = linear_in_symbolic(&u2, var)?;
        let k1 = if matches!(b1, Expr::E) {
            c1
        } else {
            Expr::mul(c1, Expr::ln(b1.clone()))
        };
        let k2 = if matches!(b2, Expr::E) {
            c2
        } else {
            Expr::mul(c2, Expr::ln(b2.clone()))
        };
        let k = Expr::add(k1, k2);
        if !k.is_zero() {
            let f1 = if matches!(b1, Expr::E) {
                Expr::exp(u1)
            } else {
                Expr::pow(b1, u1)
            };
            let f2 = if matches!(b2, Expr::E) {
                Expr::exp(u2)
            } else {
                Expr::pow(b2, u2)
            };
            let mut product = Expr::mul(f1, f2);
            product = crate::poly::ratsimp(&product).unwrap_or(product);
            return Some(Expr::div(product, k));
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
            return try_integrate_exp_special(expr, var);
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
            return try_integrate_exp_special(expr, var);
            #[cfg(not(feature = "specfn"))]
            None
        }
        _ => None,
    }
}
