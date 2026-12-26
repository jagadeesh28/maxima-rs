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
            if let (Some((c1, r1, d1)), Some((c2, r2, d2))) = (
                extract_power_exponent(a, var),
                extract_power_exponent(b, var),
            ) && r1 == r2
            {
                let c_sum = simplify_param(Expr::add(c1, c2));
                if !c_sum.is_zero() {
                    return Some((c_sum, r1, simplify_param(Expr::add(d1, d2))));
                }
            }
            None
        }
        Expr::Sub(a, b) => {
            if is_constant_wrt(b, var) {
                let (c, r, d) = extract_power_exponent(a, var)?;
                return Some((c, r, simplify_param(Expr::sub(d, (**b).clone()))));
            }
            if is_constant_wrt(a, var) {
                let (c, r, d) = extract_power_exponent(b, var)?;
                return Some((
                    simplify_param(Expr::neg(c)),
                    r,
                    simplify_param(Expr::sub((**a).clone(), d)),
                ));
            }
            if let (Some((c1, r1, d1)), Some((c2, r2, d2))) = (
                extract_power_exponent(a, var),
                extract_power_exponent(b, var),
            ) && r1 == r2
            {
                let c_diff = simplify_param(Expr::sub(c1, c2));
                if !c_diff.is_zero() {
                    return Some((c_diff, r1, simplify_param(Expr::sub(d1, d2))));
                }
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
    if crate::cancel::is_cancelled() {
        return None;
    }
    if super::is_proven_non_elementary(full, var) && full.variables().iter().all(|v| v == var) {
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

    if r == Expr::frac(1, 2)
        && let Some(mr) = eval_const_rat(m)
        && mr.denom() == &num_bigint::BigInt::from(1)
    {
        use num_traits::ToPrimitive;
        if let Some(mi) = mr.numer().to_i64()
            && (0..=8).contains(&mi)
        {
            let n = (2 * mi + 1) as u64;
            let t = Expr::sqrt(Expr::var(var));
            let mut sum = Expr::int(0);
            for j in 0..=n {
                let remaining = n - j;
                let mut prefix_factorial = 1i128;
                for value in (remaining + 1)..=n {
                    prefix_factorial *= value as i128;
                }
                let pf_big = num_bigint::BigInt::from(if j % 2 == 0 {
                    prefix_factorial
                } else {
                    -prefix_factorial
                });
                let coeff = Expr::div(
                    Expr::constant(num_rational::BigRational::from_integer(pf_big)),
                    Expr::pow(k.clone(), Expr::int(j as i64 + 1)),
                );
                let power = if remaining == 0 {
                    Expr::int(1)
                } else {
                    Expr::pow(t.clone(), Expr::int(remaining as i64))
                };
                sum = Expr::add(
                    sum,
                    Expr::mul(
                        Expr::mul(coeff, power),
                        Expr::exp(Expr::mul(k.clone(), t.clone())),
                    ),
                );
            }
            return Some(Expr::mul(Expr::int(2), sum));
        }
        // Negative integer powers `m in -5..=-1`: `t = sqrt(z)`, `dz = 2*t dt`,
        // `2 * ∫ exp(k*t) / t^n dt` for `n = -(2*m + 1) in {1, 3, 5, 7, 9}` (`#104-#108`).
        if let Some(mi) = mr.numer().to_i64()
            && (-5..=-1).contains(&mi)
        {
            let n = -(2 * mi + 1);
            let t = Expr::sqrt(Expr::var(var));
            let kt = Expr::mul(k.clone(), t.clone());
            let mut acc = Expr::Call("expintegral_ei".to_string(), vec![kt.clone()]);
            let exp_kt = Expr::exp(kt);
            for j in 2..=n {
                let jm1 = j - 1;
                let t_pow = if jm1 == 1 {
                    t.clone()
                } else {
                    Expr::pow(t.clone(), Expr::int(jm1))
                };
                let term = Expr::neg(Expr::div(exp_kt.clone(), Expr::mul(Expr::int(jm1), t_pow)));
                let scaled = Expr::mul(Expr::div(k.clone(), Expr::int(jm1)), acc);
                acc = Expr::add(term, scaled);
            }
            return Some(Expr::mul(Expr::int(2), acc));
        }
    }
    if r == Expr::frac(1, 2) && eval_const_rat(m).is_some() {
        return None;
    }

    let p = simplify_param(Expr::add(m.clone(), Expr::int(1)));
    let s = simplify_param(Expr::div(p.clone(), r.clone()));
    let z = Expr::var(var);
    let zr = if r.is_one() {
        z.clone()
    } else {
        Expr::pow(z.clone(), r.clone())
    };
    let w = Expr::neg(Expr::mul(k.clone(), zr));
    let vd = if d.is_zero() {
        Expr::int(1)
    } else {
        let vd_arg = if outer_v.is_one() {
            d
        } else {
            simplify_param(Expr::mul(outer_v.clone(), d))
        };
        if matches!(base, Expr::E) {
            exp_with_log_pow_split(vd_arg)
        } else {
            Expr::pow(base.clone(), vd_arg)
        }
    };
    // Cancel `z^p / (-k * z^r)^(p/r) -> (-k)^(-p/r)` when `r == 1` or `r == 1/2` (where `z^r >= 0`),
    // preserving exact `sign(z)` for even `r` such as `z^4 * exp(a*z^2)` (`#90`).
    let can_cancel_z = r.is_one() || r == Expr::frac(1, 2);
    let mut numer = if can_cancel_z {
        Expr::gamma_incomplete(s.clone(), w.clone())
    } else {
        let zp = if p.is_one() { z } else { Expr::pow(z, p) };
        Expr::mul(zp, Expr::gamma_incomplete(s.clone(), w.clone()))
    };
    if !vd.is_one() {
        numer = Expr::mul(vd, numer);
    }
    let base_denom = if can_cancel_z {
        let neg_k = Expr::neg(k);
        if s.is_one() {
            neg_k
        } else {
            Expr::pow(neg_k, s)
        }
    } else if s.is_one() {
        w
    } else {
        Expr::pow(w, s)
    };
    let denom = if r.is_one() {
        base_denom
    } else {
        Expr::mul(r, base_denom)
    };
    Some(Expr::div(Expr::neg(numer), denom))
}

#[cfg(feature = "specfn")]
fn effective_exponent(base: &Expr, u: &Expr, outer_v: &Expr) -> Expr {
    let vu = if outer_v.is_one() {
        u.clone()
    } else {
        simplify_param(Expr::mul(outer_v.clone(), u.clone()))
    };
    if matches!(base, Expr::E) {
        vu
    } else {
        Expr::mul(Expr::ln(base.clone()), vu)
    }
}

#[cfg(feature = "specfn")]
pub(crate) fn try_integrate_exp_form_expr(expr: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    if super::is_proven_non_elementary(expr, var) && expr.variables().iter().all(|v| v == var) {
        return None;
    }
    let (base, u, outer_v) = extract_exp_form(expr, var)?;
    if let Some(res) =
        integrate_z_pow_times_exp_form(&Expr::int(0), &base, &u, &outer_v, expr, expr, var)
    {
        return Some(res);
    }
    let u_eff = effective_exponent(&base, &u, &outer_v);
    try_integrate_quadratic_exp(&u_eff, var)
        .or_else(|| try_integrate_sqrt_linear_exp(&Expr::int(0), &u_eff, var))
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

fn eval_const_rat(e: &Expr) -> Option<num_rational::BigRational> {
    use num_traits::Zero;
    match e {
        Expr::Const(r) => Some(r.clone()),
        Expr::Neg(a) => Some(-eval_const_rat(a)?),
        Expr::Add(a, b) => Some(eval_const_rat(a)? + eval_const_rat(b)?),
        Expr::Sub(a, b) => Some(eval_const_rat(a)? - eval_const_rat(b)?),
        Expr::Mul(a, b) => Some(eval_const_rat(a)? * eval_const_rat(b)?),
        Expr::Div(a, b) => {
            let denom = eval_const_rat(b)?;
            if denom.is_zero() {
                None
            } else {
                Some(eval_const_rat(a)? / denom)
            }
        }
        _ => None,
    }
}

fn half_int_odd_numer(e: &Expr) -> Option<i64> {
    use num_traits::ToPrimitive;
    let r = eval_const_rat(e)?;
    if r.denom().to_i64()? != 2 {
        return None;
    }
    let m = r.numer().to_i64()?;
    if matches!(m, -5 | -3 | -1 | 1 | 3 | 5) {
        Some(m)
    } else {
        None
    }
}

fn match_linear_general_exp(expr: &Expr, var: &str) -> Option<(Expr, Expr, Expr, Expr)> {
    let extract = |term: &Expr| -> Option<(Expr, Expr, Expr)> {
        if let Some((base, u, outer)) = extract_exp_form(term, var)
            && outer.is_one()
            && let Some((c, _d)) = linear_in_symbolic(&u, var)
        {
            let rate = effective_rate(&base, &c, &outer);
            if !rate.is_zero() {
                return Some((Expr::int(1), term.clone(), rate));
            }
        }
        if let Expr::Mul(lhs, rhs) = term {
            for (const_side, exp_side) in
                [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())]
            {
                if is_constant_wrt(const_side, var)
                    && let Some((base, u, outer)) = extract_exp_form(exp_side, var)
                    && outer.is_one()
                    && let Some((c, _d)) = linear_in_symbolic(&u, var)
                {
                    let rate = effective_rate(&base, &c, &outer);
                    if !rate.is_zero() {
                        return Some((const_side.clone(), exp_side.clone(), rate));
                    }
                }
            }
        }
        None
    };

    match expr {
        Expr::Add(lhs, rhs) => {
            if is_constant_wrt(lhs, var)
                && let Some((b_coef, e_expr, rate)) = extract(rhs)
            {
                return Some((b_coef, e_expr, (**lhs).clone(), rate));
            }
            if is_constant_wrt(rhs, var)
                && let Some((b_coef, e_expr, rate)) = extract(lhs)
            {
                return Some((b_coef, e_expr, (**rhs).clone(), rate));
            }
            None
        }
        Expr::Sub(lhs, rhs) => {
            if is_constant_wrt(lhs, var)
                && let Some((b_coef, e_expr, rate)) = extract(rhs)
            {
                return Some((Expr::neg(b_coef), e_expr, (**lhs).clone(), rate));
            }
            if is_constant_wrt(rhs, var)
                && let Some((b_coef, e_expr, rate)) = extract(lhs)
            {
                return Some((b_coef, e_expr, Expr::neg((**rhs).clone()), rate));
            }
            None
        }
        _ => None,
    }
}

pub(crate) fn try_integrate_exp_half_pow(base: &Expr, exp: &Expr, var: &str) -> Option<Expr> {
    let m = half_int_odd_numer(exp)?;
    let (_b_coef, _exp_expr, a_const, rate) = match_linear_general_exp(base, var)?;
    if a_const.is_zero() || rate.is_zero() {
        return None;
    }

    let w = Expr::sqrt(base.clone());
    let sqrt_a = Expr::sqrt(a_const.clone());
    let log_arg = Expr::div(
        Expr::sub(w.clone(), sqrt_a.clone()),
        Expr::add(w.clone(), sqrt_a.clone()),
    );
    let i_neg_half = Expr::div(Expr::ln(log_arg), Expr::mul(rate.clone(), sqrt_a));

    let res = match m {
        -1 => i_neg_half,
        1 => {
            let t = Expr::div(Expr::mul(Expr::int(2), w), rate);
            Expr::add(t, Expr::mul(a_const, i_neg_half))
        }
        3 => {
            let i_half = Expr::add(
                Expr::div(Expr::mul(Expr::int(2), w.clone()), rate.clone()),
                Expr::mul(a_const.clone(), i_neg_half),
            );
            let t = Expr::div(
                Expr::mul(Expr::int(2), Expr::pow(w, Expr::int(3))),
                Expr::mul(Expr::int(3), rate),
            );
            Expr::add(t, Expr::mul(a_const, i_half))
        }
        5 => {
            let i_half = Expr::add(
                Expr::div(Expr::mul(Expr::int(2), w.clone()), rate.clone()),
                Expr::mul(a_const.clone(), i_neg_half),
            );
            let i_3half = Expr::add(
                Expr::div(
                    Expr::mul(Expr::int(2), Expr::pow(w.clone(), Expr::int(3))),
                    Expr::mul(Expr::int(3), rate.clone()),
                ),
                Expr::mul(a_const.clone(), i_half),
            );
            let t = Expr::div(
                Expr::mul(Expr::int(2), Expr::pow(w, Expr::int(5))),
                Expr::mul(Expr::int(5), rate),
            );
            Expr::add(t, Expr::mul(a_const, i_3half))
        }
        -3 => {
            let term = Expr::div(Expr::int(2), Expr::mul(rate, w));
            Expr::div(Expr::add(i_neg_half, term), a_const)
        }
        -5 => {
            let i_neg_3half = Expr::div(
                Expr::add(
                    i_neg_half,
                    Expr::div(Expr::int(2), Expr::mul(rate.clone(), w.clone())),
                ),
                a_const.clone(),
            );
            let term = Expr::div(
                Expr::int(2),
                Expr::mul(Expr::int(3), Expr::mul(rate, Expr::pow(w, Expr::int(3)))),
            );
            Expr::div(Expr::add(i_neg_3half, term), a_const)
        }
        _ => return None,
    };
    Some(res)
}

fn try_integrate_exp_quad_half_pow(f: &Expr, h: &Expr, var: &str) -> Option<Expr> {
    let (base, exp_expr) = match f {
        Expr::Pow(b, e) if is_constant_wrt(e, var) => (b.as_ref(), (**e).clone()),
        Expr::Sqrt(b) => (b.as_ref(), Expr::frac(1, 2)),
        _ => return None,
    };
    let m = half_int_odd_numer(&exp_expr)?;
    let (Expr::E, u_h, v_h) = extract_exp_form(h, var)? else {
        return None;
    };
    if !v_h.is_one() {
        return None;
    }
    let (c_h, d_h) = linear_in_symbolic(&u_h, var)?;
    if c_h.is_zero() || !d_h.is_zero() {
        return None;
    }
    let (b_coef, _e2, a_const, c_base) = match_linear_exp_den(base, var)?;
    if a_const.is_zero() || b_coef.is_zero() {
        return None;
    }
    if !crate::poly::ratsimp(&Expr::sub(c_base, Expr::mul(Expr::int(2), c_h.clone())))
        .is_ok_and(|z| z.is_zero())
    {
        return None;
    }

    let u = h.clone();
    let r = Expr::sqrt(base.clone());
    let sqrt_b = Expr::sqrt(b_coef.clone());
    let sqrt_a = Expr::sqrt(a_const.clone());
    let j_neg_half = Expr::div(
        Expr::ln(Expr::div(
            Expr::add(Expr::mul(sqrt_b.clone(), u.clone()), r.clone()),
            sqrt_a,
        )),
        Expr::mul(c_h.clone(), sqrt_b),
    );

    let res = match m {
        -1 => j_neg_half,
        1 => {
            let t1 = Expr::div(Expr::mul(u, r), Expr::mul(Expr::int(2), c_h));
            let t2 = Expr::mul(Expr::div(a_const, Expr::int(2)), j_neg_half);
            Expr::add(t1, t2)
        }
        3 => {
            let j_half = Expr::add(
                Expr::div(
                    Expr::mul(u.clone(), r),
                    Expr::mul(Expr::int(2), c_h.clone()),
                ),
                Expr::mul(Expr::div(a_const.clone(), Expr::int(2)), j_neg_half),
            );
            let t1 = Expr::div(
                Expr::mul(u, Expr::pow(base.clone(), Expr::frac(3, 2))),
                Expr::mul(Expr::int(4), c_h),
            );
            let t2 = Expr::mul(
                Expr::div(Expr::mul(Expr::int(3), a_const), Expr::int(4)),
                j_half,
            );
            Expr::add(t1, t2)
        }
        5 => {
            let j_half = Expr::add(
                Expr::div(
                    Expr::mul(u.clone(), r),
                    Expr::mul(Expr::int(2), c_h.clone()),
                ),
                Expr::mul(Expr::div(a_const.clone(), Expr::int(2)), j_neg_half),
            );
            let j_3half = Expr::add(
                Expr::div(
                    Expr::mul(u.clone(), Expr::pow(base.clone(), Expr::frac(3, 2))),
                    Expr::mul(Expr::int(4), c_h.clone()),
                ),
                Expr::mul(
                    Expr::div(Expr::mul(Expr::int(3), a_const.clone()), Expr::int(4)),
                    j_half,
                ),
            );
            let t1 = Expr::div(
                Expr::mul(u, Expr::pow(base.clone(), Expr::frac(5, 2))),
                Expr::mul(Expr::int(6), c_h),
            );
            let t2 = Expr::mul(
                Expr::div(Expr::mul(Expr::int(5), a_const), Expr::int(6)),
                j_3half,
            );
            Expr::add(t1, t2)
        }
        -3 => Expr::div(u, Expr::mul(Expr::mul(a_const, c_h), r)),
        -5 => {
            let t1 = Expr::div(
                u.clone(),
                Expr::mul(
                    Expr::mul(Expr::int(3), Expr::mul(a_const.clone(), c_h.clone())),
                    Expr::pow(r.clone(), Expr::int(3)),
                ),
            );
            let t2 = Expr::div(
                Expr::mul(Expr::int(2), u),
                Expr::mul(
                    Expr::mul(
                        Expr::int(3),
                        Expr::mul(Expr::pow(a_const, Expr::int(2)), c_h),
                    ),
                    r,
                ),
            );
            Expr::add(t1, t2)
        }
        _ => return None,
    };
    Some(res)
}

pub(crate) fn try_u_sub(expr: &Expr, var: &str) -> Option<Expr> {
    use crate::diff::differentiate;
    use crate::poly::ratsimp;
    #[cfg(not(feature = "specfn"))]
    if super::is_proven_non_elementary(expr, var) {
        return None;
    }
    if crate::cancel::is_cancelled() {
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
                if let Some(res) = try_integrate_exp_quad_half_pow(f, h, var) {
                    return Some(res);
                }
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
            let pow_pair = match den.as_ref() {
                Expr::Pow(u, p) if is_constant_wrt(p, var) => {
                    Some((u.as_ref(), Expr::neg((**p).clone())))
                }
                Expr::Sqrt(u) => Some((u.as_ref(), Expr::frac(-1, 2))),
                _ => None,
            };
            if let Some((u, p)) = pow_pair {
                let du = differentiate(u, var);
                if !du.is_zero()
                    && let Ok(ratio) = ratsimp(&Expr::div((**num).clone(), du))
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
            if let Some((Expr::E, u_num, v_num)) = extract_exp_form(num, var)
                && v_num.is_one()
                && let Some((c_num, d_num)) = linear_in_symbolic(&u_num, var)
                && d_num.is_zero()
                && let Some((b_coef, _ed, a_const, c_den)) = match_linear_exp_den(den, var)
                && !b_coef.is_zero()
                && !c_den.is_zero()
                && crate::poly::ratsimp(&Expr::sub(c_num, Expr::mul(Expr::int(2), c_den.clone())))
                    .is_ok_and(|z| z.is_zero())
            {
                let b2c = Expr::mul(Expr::pow(b_coef, Expr::int(2)), c_den);
                let t1 = Expr::div((**den).clone(), b2c.clone());
                let t2 = Expr::div(Expr::mul(a_const, Expr::ln((**den).clone())), b2c);
                return Some(Expr::sub(t1, t2));
            }
            if let Some((Expr::E, u_num, v_num)) = extract_exp_form(num, var)
                && let Some((c_num, d_num)) = linear_in_symbolic(&u_num, var)
                && d_num.is_zero()
                && let Some((b_coef, _ed, a_const, c_den)) = match_linear_exp_den(den, var)
                && !a_const.is_zero()
                && !b_coef.is_zero()
                && !c_den.is_zero()
                && crate::poly::ratsimp(&Expr::sub(
                    Expr::mul(Expr::int(2), Expr::mul(v_num, c_num)),
                    c_den.clone(),
                ))
                .is_ok_and(|z| z.is_zero())
            {
                let sqrt_ab = Expr::sqrt(Expr::mul(a_const, b_coef.clone()));
                let arg = Expr::div(Expr::mul(b_coef, (**num).clone()), sqrt_ab.clone());
                return Some(Expr::div(
                    Expr::mul(Expr::int(2), Expr::atan(arg)),
                    Expr::mul(c_den, sqrt_ab),
                ));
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
                if let Expr::Sqrt(rad) = den.as_ref()
                    && let Some((b, _exp, a, c)) = match_linear_exp_den(rad, var)
                    && !a.is_zero()
                    && !b.is_zero()
                    && !c.is_zero()
                {
                    let sq_a = Expr::sqrt(a);
                    let sq_rad = Expr::sqrt((**rad).clone());
                    let inner = Expr::div(
                        Expr::sub(sq_rad.clone(), sq_a.clone()),
                        Expr::add(sq_rad, sq_a.clone()),
                    );
                    let base_result = Expr::div(Expr::ln(inner), Expr::mul(c, sq_a));
                    return Some(if num.is_one() {
                        base_result
                    } else {
                        Expr::mul((**num).clone(), base_result)
                    });
                }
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
            #[cfg(feature = "specfn")]
            if let Expr::Mul(ml, mr) = num.as_ref() {
                let exp_poly_opt = if let Some((base, u, outer_v)) = extract_exp_form(ml, var) {
                    Some((effective_exponent(&base, &u, &outer_v), mr.as_ref()))
                } else if let Some((base, u, outer_v)) = extract_exp_form(mr, var) {
                    Some((effective_exponent(&base, &u, &outer_v), ml.as_ref()))
                } else {
                    None
                };
                if let Some((u_eff, poly_z)) = exp_poly_opt
                    && let Some((c, _d)) = linear_in_symbolic(&u_eff, var)
                    && !c.is_zero()
                    && let Some(m_rat) =
                        extract_var_power(poly_z, var).and_then(|e| eval_const_rat(&e))
                    && crate::rational::Rat::is_integer(&m_rat)
                    && let Some(m) = num_traits::ToPrimitive::to_i64(m_rat.numer())
                    && (1..=3).contains(&m)
                {
                    let (lin, k) = match den.as_ref() {
                        Expr::Pow(b, e) => {
                            if let Some(kr) = eval_const_rat(e)
                                && crate::rational::Rat::is_integer(&kr)
                                && let Some(ki) = num_traits::ToPrimitive::to_i64(kr.numer())
                                && (1..=2).contains(&ki)
                            {
                                (b.as_ref(), ki)
                            } else {
                                (den.as_ref(), 0)
                            }
                        }
                        other => (other, 1),
                    };
                    if k >= 1
                        && let Some((a, b)) = linear_in_symbolic(lin, var)
                        && !a.is_zero()
                    {
                        let mut acc = Expr::int(0);
                        let mut binom = 1i64;
                        for j in 0..=m {
                            let coeff = Expr::div(
                                Expr::mul(
                                    Expr::int(binom),
                                    Expr::pow(Expr::neg(b.clone()), Expr::int(m - j)),
                                ),
                                Expr::pow(a.clone(), Expr::int(m)),
                            );
                            let w_exp = j - k;
                            let term_int = if w_exp == 0 {
                                Some(Expr::div(Expr::exp(u_eff.clone()), c.clone()))
                            } else if w_exp > 0 {
                                let lin_pow = if w_exp == 1 {
                                    lin.clone()
                                } else {
                                    Expr::pow(lin.clone(), Expr::int(w_exp))
                                };
                                let integrand = crate::poly::expand(&Expr::mul(
                                    lin_pow,
                                    Expr::exp(u_eff.clone()),
                                ));
                                let res = super::integrate(&integrand, var);
                                (!super::contains_integral(&res)).then_some(res)
                            } else {
                                let inv_pow = Expr::pow(lin.clone(), Expr::int(w_exp));
                                try_integrate_lin_pow_exp(&inv_pow, &u_eff, var)
                            };
                            if let Some(ti) = term_int {
                                acc = Expr::add(acc, Expr::mul(coeff, ti));
                            } else {
                                acc = Expr::integral(expr.clone(), Expr::var(var));
                                break;
                            }
                            if j < m {
                                binom = binom * (m - j) / (j + 1);
                            }
                        }
                        if !super::contains_integral(&acc) {
                            return Some(acc);
                        }
                    }
                }
            }
            #[cfg(feature = "specfn")]
            if let Some((base, u, outer_v)) = extract_exp_form(num, var) {
                let u_eff = effective_exponent(&base, &u, &outer_v);
                let inv_den = match den.as_ref() {
                    Expr::Pow(b, e) => Expr::pow((**b).clone(), Expr::neg((**e).clone())),
                    Expr::Sqrt(b) => Expr::pow((**b).clone(), Expr::frac(-1, 2)),
                    other => Expr::pow(other.clone(), Expr::int(-1)),
                };
                if let Some(res) = try_integrate_lin_pow_exp(&inv_den, &u_eff, var) {
                    return Some(res);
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
    if crate::cancel::is_cancelled() {
        return None;
    }
    if let Some(r) = try_combine_exp_product(expr, var) {
        return Some(r);
    }
    let Expr::Mul(lhs, rhs) = expr else {
        return None;
    };
    for (pow_side, exp_side) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())] {
        if let Some(m) = extract_var_power(pow_side, var)
            && let Some((base, u, outer_v)) = extract_exp_form(exp_side, var)
        {
            if let Some(res) =
                integrate_z_pow_times_exp_form(&m, &base, &u, &outer_v, exp_side, expr, var)
            {
                return Some(res);
            }
            let u_eff = effective_exponent(&base, &u, &outer_v);
            if let Some(res) = try_integrate_pow_quadratic_exp(&m, &u_eff, var)
                .or_else(|| try_integrate_sqrt_linear_exp(&m, &u_eff, var))
                .or_else(|| try_integrate_lin_pow_exp(pow_side, &u_eff, var))
            {
                return Some(res);
            }
        }
        // Also handle `(a*z + b)^w * exp(c*z + d)` when `pow_side` is a linear power
        if let Some((base, u, outer_v)) = extract_exp_form(exp_side, var) {
            let u_eff = effective_exponent(&base, &u, &outer_v);
            if let Some(res) = try_integrate_lin_pow_exp(pow_side, &u_eff, var) {
                return Some(res);
            }
        }
    }
    None
}

/// Integrate `(a*z + b)^w * exp(c*z + d)` (and `exp(c*z + d) / (a*z + b)^k`):
/// - `w == -1`: `exp(d - b*c/a) / a * expintegral_ei(c*(a*z + b)/a)`
/// - `w == -k` (integer `k >= 2`): `-exp(d - b*c/a) / (a*(a*z+b)^(k-1)) * expintegral_e(k, -c*(a*z+b)/a)`
/// - general `w`: `-exp(d - b*c/a) / a * (-c/a)^(-w-1) * gamma_incomplete(w + 1, -c*(a*z+b)/a)`
#[cfg(feature = "specfn")]
fn try_integrate_lin_pow_exp(pow_side: &Expr, u_eff: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let (c, d) = linear_in_symbolic(u_eff, var)?;
    if c.is_zero() {
        return None;
    }
    let (lin, w) = match pow_side {
        Expr::Pow(base, exp) if is_constant_wrt(exp, var) => (base.as_ref(), (**exp).clone()),
        Expr::Sqrt(base) => (base.as_ref(), Expr::frac(1, 2)),
        _ => return None,
    };
    let (a, b) = linear_in_symbolic(lin, var)?;
    if a.is_zero() {
        return None;
    }
    let b_is_zero = b.is_zero();
    // Let IBP handle `z^n * exp(a*z)` for non-negative integer `n` (`#33..#40`).
    if b_is_zero
        && let Some(wr) = eval_const_rat(&w)
        && crate::rational::Rat::is_integer(&wr)
        && wr.numer() >= &num_bigint::BigInt::from(0)
    {
        return None;
    }
    let bc_over_a = Expr::div(Expr::mul(b, c.clone()), a.clone());
    let shift = if d.is_zero() {
        Expr::neg(bc_over_a)
    } else {
        Expr::sub(d, bc_over_a)
    };
    let exp_shift = Expr::exp(shift);
    let arg_pos = Expr::div(Expr::mul(c.clone(), lin.clone()), a.clone());
    let arg_neg = Expr::neg(arg_pos.clone());
    if let Some(wr) = eval_const_rat(&w)
        && crate::rational::Rat::is_integer(&wr)
    {
        use num_traits::ToPrimitive;
        if let Some(wi) = wr.numer().to_i64() {
            if wi == -1 {
                return Some(Expr::div(
                    Expr::mul(
                        exp_shift,
                        Expr::Call("expintegral_ei".to_string(), vec![arg_pos]),
                    ),
                    a,
                ));
            }
            if (-8..=-2).contains(&wi) {
                let k = -wi;
                let den = Expr::mul(a, Expr::pow(lin.clone(), Expr::int(k - 1)));
                return Some(Expr::neg(Expr::div(
                    Expr::mul(
                        exp_shift,
                        Expr::Call("expintegral_e".to_string(), vec![Expr::int(k), arg_neg]),
                    ),
                    den,
                )));
            }
        }
    }
    let wp1 = simplify_param(Expr::add(w.clone(), Expr::int(1)));
    let neg_w = simplify_param(Expr::neg(w.clone()));
    // Exact identity: `(-c/a)^(-w-1) * gamma_incomplete(w+1, -c*(a*z+b)/a) == (a*z+b)^(w+1) * expintegral_e(-w, -c*(a*z+b)/a)`
    // Matches Maxima's canonical output for `#133, #134`.
    Some(Expr::neg(Expr::div(
        Expr::mul(
            Expr::mul(Expr::pow(lin.clone(), wp1), exp_shift),
            Expr::Call("expintegral_e".to_string(), vec![neg_w, arg_neg]),
        ),
        a,
    )))
}

/// Flatten an `Expr::Mul` / `Expr::Div` tree into `(factor, is_denom)` pairs.
#[cfg(feature = "specfn")]
fn flatten_mul_div_factors<'a>(e: &'a Expr, is_denom: bool, out: &mut Vec<(&'a Expr, bool)>) {
    match e {
        Expr::Mul(a, b) => {
            flatten_mul_div_factors(a, is_denom, out);
            flatten_mul_div_factors(b, is_denom, out);
        }
        Expr::Div(a, b) => {
            flatten_mul_div_factors(a, is_denom, out);
            flatten_mul_div_factors(b, !is_denom, out);
        }
        _ => out.push((e, is_denom)),
    }
}

/// Universal product/quotient-of-exponentials combiner:
/// Collapses `C * z^m * prod_i b_i^(s_i * v_i * u_i(z))` into
/// `C * z^m * exp(sum_i s_i * v_i * ln(b_i) * u_i(z))` and dispatches to
/// `integrate_z_pow_times_exp_form` (or quadratic `erfi` form when `m = 0`).
#[cfg(feature = "specfn")]
fn try_combine_exp_product(expr: &Expr, var: &str) -> Option<Expr> {
    if !matches!(expr, Expr::Mul(_, _) | Expr::Div(_, _)) {
        return None;
    }
    let mut factors = Vec::new();
    flatten_mul_div_factors(expr, false, &mut factors);

    let mut const_factors: Vec<(Expr, bool)> = Vec::new();
    let mut m_acc: Option<Expr> = None;
    let mut exp_count = 0usize;
    let mut u_acc: Option<Expr> = None;

    for (fac, is_denom) in factors {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if is_constant_wrt(fac, var) {
            const_factors.push((fac.clone(), is_denom));
            continue;
        }
        if let Some(p) = extract_var_power(fac, var) {
            let signed_p = if is_denom { Expr::neg(p) } else { p };
            m_acc = Some(match m_acc {
                Some(prev) => simplify_param(Expr::add(prev, signed_p)),
                None => signed_p,
            });
            continue;
        }
        if let Some((base, u, outer_v)) = extract_exp_form(fac, var) {
            exp_count += 1;
            let vu = if outer_v.is_one() {
                u
            } else {
                simplify_param(Expr::mul(outer_v, u))
            };
            let term = if matches!(base, Expr::E) {
                vu
            } else {
                Expr::mul(Expr::ln(base), vu)
            };
            let signed_term = if is_denom { Expr::neg(term) } else { term };
            u_acc = Some(match u_acc {
                Some(prev) => Expr::add(prev, signed_term),
                None => signed_term,
            });
            continue;
        }
        return None;
    }

    if exp_count < 2 {
        return None;
    }
    let u_combined = simplify_param(u_acc?);
    let m = m_acc.unwrap_or_else(|| Expr::int(0));
    let exp_expr = Expr::exp(u_combined.clone());
    let core = integrate_z_pow_times_exp_form(
        &m,
        &Expr::E,
        &u_combined,
        &Expr::int(1),
        &exp_expr,
        &exp_expr,
        var,
    )
    .or_else(|| try_integrate_pow_quadratic_exp(&m, &u_combined, var))
    .or_else(|| try_integrate_sqrt_linear_exp(&m, &u_combined, var))?;

    let mut out = core;
    for (c, is_denom) in const_factors {
        if !c.is_one() {
            out = if is_denom {
                Expr::div(out, c)
            } else {
                Expr::mul(c, out)
            };
        }
    }
    Some(out)
}

/// Integrate `exp(a*z^2 + b*z + c)` using `erfi`:
/// `sqrt(%pi) * exp(c - b^2/(4a)) * erfi((2az + b)/(2*sqrt(a))) / (2*sqrt(a))`.
#[cfg(feature = "specfn")]
fn try_integrate_quadratic_exp(u: &Expr, var: &str) -> Option<Expr> {
    use crate::diff::differentiate;
    if crate::cancel::is_cancelled() || is_constant_wrt(u, var) {
        return None;
    }
    let d1 = simplify_param(differentiate(u, var));
    let d2 = simplify_param(differentiate(&d1, var));
    if d2.is_zero() || !is_constant_wrt(&d2, var) {
        return None;
    }
    let a = simplify_param(Expr::div(d2, Expr::int(2)));
    let b = simplify_param(Expr::sub(
        d1,
        Expr::mul(Expr::int(2), Expr::mul(a.clone(), Expr::var(var))),
    ));
    if !is_constant_wrt(&b, var) {
        return None;
    }
    let c = simplify_param(Expr::sub(
        u.clone(),
        Expr::add(
            Expr::mul(a.clone(), Expr::pow(Expr::var(var), Expr::int(2))),
            Expr::mul(b.clone(), Expr::var(var)),
        ),
    ));
    if !is_constant_wrt(&c, var) {
        return None;
    }
    let neg_a = simplify_param(Expr::neg(a.clone()));
    let sqrt_neg_a = Expr::sqrt(neg_a);
    let four_a = simplify_param(Expr::mul(Expr::int(4), a.clone()));
    let c_shift = simplify_param(Expr::sub(
        c,
        Expr::div(Expr::pow(b.clone(), Expr::int(2)), four_a),
    ));
    let exp_shift = if c_shift.is_zero() {
        Expr::int(1)
    } else {
        exp_with_log_pow_split(c_shift)
    };
    let lin = Expr::add(Expr::mul(Expr::int(2), Expr::mul(a, Expr::var(var))), b);
    let erf_arg = Expr::div(lin, Expr::mul(Expr::int(2), sqrt_neg_a.clone()));
    let erf_call = Expr::Call("erf".to_string(), vec![erf_arg]);
    Some(Expr::neg(Expr::div(
        Expr::mul(Expr::sqrt(Expr::Pi), Expr::mul(exp_shift, erf_call)),
        Expr::mul(Expr::int(2), sqrt_neg_a),
    )))
}

/// Extract quadratic `(a, b, c)` from `u = a*var^2 + b*var + c` with `a != 0` and `b, c` free of `var`.
#[cfg(feature = "specfn")]
fn extract_quad_coeffs(u: &Expr, var: &str) -> Option<(Expr, Expr, Expr)> {
    use crate::diff::differentiate;
    if crate::cancel::is_cancelled() || is_constant_wrt(u, var) {
        return None;
    }
    let d1 = simplify_param(differentiate(u, var));
    let d2 = simplify_param(differentiate(&d1, var));
    if d2.is_zero() || !is_constant_wrt(&d2, var) {
        return None;
    }
    let a = simplify_param(Expr::div(d2, Expr::int(2)));
    let b = simplify_param(Expr::sub(
        d1,
        Expr::mul(Expr::int(2), Expr::mul(a.clone(), Expr::var(var))),
    ));
    if !is_constant_wrt(&b, var) {
        return None;
    }
    let c = simplify_param(Expr::sub(
        u.clone(),
        Expr::add(
            Expr::mul(a.clone(), Expr::pow(Expr::var(var), Expr::int(2))),
            Expr::mul(b.clone(), Expr::var(var)),
        ),
    ));
    if !is_constant_wrt(&c, var) {
        return None;
    }
    Some((a, b, c))
}

/// Type 2 (`sin.lisp`): integrate `z^m * exp(a*z^2 + b*z + c)`.
/// - `m == 0`: delegates to `try_integrate_quadratic_exp`.
/// - `m` non-negative integer `<= 8`: exact finite binomial sum in `gamma_incomplete`.
/// - `m` symbolic variable: emits canonical `Expr::Sum` with `binomial(m, i)`.
#[cfg(feature = "specfn")]
fn exp_with_log_pow_split(e: Expr) -> Expr {
    fn match_log_term(t: &Expr) -> Option<(Expr, Expr)> {
        match t {
            Expr::Ln(base) => Some(((**base).clone(), Expr::int(1))),
            Expr::Mul(a, b) => {
                if let Expr::Ln(base) = a.as_ref() {
                    Some(((**base).clone(), (**b).clone()))
                } else if let Expr::Ln(base) = b.as_ref() {
                    Some(((**base).clone(), (**a).clone()))
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    let mut terms: Vec<(Expr, bool)> = Vec::new();
    fn flat_add(x: &Expr, neg: bool, out: &mut Vec<(Expr, bool)>) {
        match x {
            Expr::Add(a, b) => {
                flat_add(a, neg, out);
                flat_add(b, neg, out);
            }
            Expr::Sub(a, b) => {
                flat_add(a, neg, out);
                flat_add(b, !neg, out);
            }
            Expr::Neg(a) => flat_add(a, !neg, out),
            _ => out.push((x.clone(), neg)),
        }
    }
    flat_add(&e, false, &mut terms);
    let mut pow_factors = Vec::new();
    let mut rest_terms = Vec::new();
    for (t, neg) in terms {
        if let Some((base, exp_p)) = match_log_term(&t) {
            let signed_exp = if neg { Expr::neg(exp_p) } else { exp_p };
            let p = if signed_exp.is_one() {
                base
            } else {
                Expr::pow(base, signed_exp)
            };
            pow_factors.push(p);
        } else {
            rest_terms.push(if neg { Expr::neg(t) } else { t });
        }
    }
    if pow_factors.is_empty() {
        return Expr::exp(e);
    }
    let mut out = if rest_terms.is_empty() {
        Expr::int(1)
    } else {
        let mut r = rest_terms[0].clone();
        for rt in &rest_terms[1..] {
            r = Expr::add(r, rt.clone());
        }
        Expr::exp(r)
    };
    for pf in pow_factors {
        out = if out.is_one() { pf } else { Expr::mul(pf, out) };
    }
    out
}

#[cfg(feature = "specfn")]
fn try_integrate_pow_quadratic_exp(m: &Expr, u: &Expr, var: &str) -> Option<Expr> {
    use num_bigint::BigInt;
    use num_traits::ToPrimitive;
    if crate::cancel::is_cancelled() {
        return None;
    }
    if m.is_zero() {
        return try_integrate_quadratic_exp(u, var);
    }
    // Preserve `u_fac` separately when `u = u_fac * (a0*z^2 + b0*z + c0)` (matches Maxima sin.lisp).
    let (u_fac, q_expr) = match u {
        Expr::Mul(l, r) if is_constant_wrt(l, var) && eval_const_rat(l).is_none() => {
            (Some((**l).clone()), r.as_ref())
        }
        Expr::Mul(l, r) if is_constant_wrt(r, var) && eval_const_rat(r).is_none() => {
            (Some((**r).clone()), l.as_ref())
        }
        other => (None, other),
    };
    let (a, b, c) = if u_fac.is_some() {
        extract_quad_coeffs(q_expr, var).unwrap_or(extract_quad_coeffs(u, var)?)
    } else {
        extract_quad_coeffs(u, var)?
    };
    let (u_fac, a, b, c) = if let Some(ref uf) = u_fac
        && extract_quad_coeffs(q_expr, var).is_some()
    {
        (Some(uf.clone()), a, b, c)
    } else {
        let (a2, b2, c2) = extract_quad_coeffs(u, var)?;
        (None, a2, b2, c2)
    };
    let four_a = simplify_param(Expr::mul(Expr::int(4), a.clone()));
    let b2_over_4a = Expr::div(Expr::pow(b.clone(), Expr::int(2)), four_a.clone());
    let c_shift_base = if c.is_zero() {
        Expr::neg(b2_over_4a)
    } else {
        Expr::sub(c, b2_over_4a)
    };
    let c_shift = match &u_fac {
        Some(uf) => Expr::mul(uf.clone(), c_shift_base),
        None => c_shift_base,
    };
    let lin = Expr::add(
        Expr::mul(Expr::int(2), Expr::mul(a.clone(), Expr::var(var))),
        b.clone(),
    );
    let w_base = Expr::neg(Expr::div(Expr::pow(lin.clone(), Expr::int(2)), four_a));
    let w = match &u_fac {
        Some(uf) => Expr::mul(uf.clone(), w_base),
        None => w_base,
    };
    let exp_shift = if c_shift.is_zero() {
        Expr::int(1)
    } else {
        exp_with_log_pow_split(c_shift)
    };

    let build_term = |k_expr: Expr, binom: Expr, neg_b_pow: Expr| -> Expr {
        let kp1 = Expr::add(k_expr.clone(), Expr::int(1));
        let half = Expr::div(kp1.clone(), Expr::int(2));
        Expr::mul(
            Expr::mul(binom, neg_b_pow),
            Expr::mul(
                Expr::pow(lin.clone(), kp1),
                Expr::mul(
                    Expr::pow(w.clone(), Expr::neg(half.clone())),
                    Expr::gamma_incomplete(half, w.clone()),
                ),
            ),
        )
    };

    if let Some(m_rat) = eval_const_rat(m)
        && m_rat.denom() == &BigInt::from(1)
        && let Some(n) = m_rat.numer().to_u32()
        && n <= 8
    {
        let mut binom_c = BigInt::from(1);
        let mut sum: Option<Expr> = None;
        let b_is_zero = b.is_zero();
        for k in 0..=n {
            if b_is_zero && k < n {
                if k < n {
                    binom_c = (&binom_c * BigInt::from(n - k)) / BigInt::from(k + 1);
                }
                continue;
            }
            let neg_b_pow = if n - k == 0 {
                Expr::int(1)
            } else {
                Expr::pow(Expr::neg(b.clone()), Expr::int(i64::from(n - k)))
            };
            let term = build_term(
                Expr::int(i64::from(k)),
                Expr::constant(num_rational::BigRational::from_integer(binom_c.clone())),
                neg_b_pow,
            );
            sum = Some(match sum {
                Some(prev) => Expr::add(prev, term),
                None => term,
            });
            if k < n {
                binom_c = (&binom_c * BigInt::from(n - k)) / BigInt::from(k + 1);
            }
        }
        let prefix = Expr::mul(
            Expr::mul(Expr::frac(-1, 2), exp_shift),
            Expr::pow(Expr::mul(Expr::int(2), a), Expr::int(-(i64::from(n)) - 1)),
        );
        return Some(Expr::mul(prefix, sum?));
    }

    // Symbolic non-negative integer exponent `m` (e.g. `n`, `2*n + 1`, `n + 1`)
    if is_symbolic_nonneg_int_expr(m, var) {
        // Fast single-term closed form when `b == 0`:
        // `∫ z^m * exp(u_fac * a * z^2 + u_fac * c) dz = -1/2 * exp(u_fac*c) * z^(m+1) * (-u_fac*a*z^2)^(-(m+1)/2) * gamma_incomplete((m+1)/2, -u_fac*a*z^2)`
        if b.is_zero() {
            let mp1 = Expr::add(m.clone(), Expr::int(1));
            let half = Expr::div(mp1.clone(), Expr::int(2));
            let az2 = Expr::mul(a, Expr::pow(Expr::var(var), Expr::int(2)));
            let w0 = match &u_fac {
                Some(uf) => Expr::neg(Expr::mul(uf.clone(), az2)),
                None => Expr::neg(az2),
            };
            let core = Expr::mul(
                Expr::mul(Expr::frac(-1, 2), exp_shift),
                Expr::mul(
                    Expr::pow(Expr::var(var), mp1),
                    Expr::mul(
                        Expr::pow(w0.clone(), Expr::neg(half.clone())),
                        Expr::gamma_incomplete(half, w0),
                    ),
                ),
            );
            return Some(core);
        }
        // Emits Maxima's canonical `sin.lisp` factorized sum form:
        // `-1/2 * a^(-m-1) * exp(c - b^2/(4*a)) * sum((-1)^(i-m) * 2^(i-m) * b^(m-i) * lin^(i+1) * (-lin^2/a)^(-(i+1)/2) * binomial(m, i) * gamma_incomplete((i+1)/2, -lin^2/(4*a)), i, 0, m)`
        let idx = Expr::var("i");
        let i_minus_m = Expr::sub(idx.clone(), m.clone());
        let m_minus_i = Expr::sub(m.clone(), idx.clone());
        let ip1 = Expr::add(idx.clone(), Expr::int(1));
        let half = Expr::div(ip1.clone(), Expr::int(2));
        let w_no4_base = Expr::neg(Expr::div(Expr::pow(lin.clone(), Expr::int(2)), a.clone()));
        let w_no4 = match &u_fac {
            Some(uf) => Expr::mul(uf.clone(), w_no4_base),
            None => w_no4_base,
        };
        let expand_pow_mul = |base: Expr, exp: Expr| -> Expr {
            let mut fs = Vec::new();
            flatten_mul_div_factors(&base, false, &mut fs);
            if fs.len() >= 2 && fs.iter().all(|(_, is_den)| !*is_den) {
                let mut acc = Expr::pow(fs[0].0.clone(), exp.clone());
                for (f, _) in &fs[1..] {
                    acc = Expr::mul(acc, Expr::pow((*f).clone(), exp.clone()));
                }
                acc
            } else {
                Expr::pow(base, exp)
            }
        };
        let summand = Expr::mul(
            Expr::mul(
                Expr::mul(
                    Expr::pow(Expr::int(-1), i_minus_m.clone()),
                    Expr::pow(Expr::int(2), i_minus_m),
                ),
                Expr::mul(
                    expand_pow_mul(b, m_minus_i),
                    Expr::Call("binomial".to_string(), vec![m.clone(), idx.clone()]),
                ),
            ),
            Expr::mul(
                Expr::pow(lin, ip1),
                Expr::mul(
                    Expr::pow(w_no4, Expr::neg(half.clone())),
                    Expr::gamma_incomplete(half, w),
                ),
            ),
        );
        let prefix = Expr::mul(
            Expr::mul(Expr::frac(-1, 2), exp_shift),
            expand_pow_mul(a, Expr::sub(Expr::neg(m.clone()), Expr::int(1))),
        );
        return Some(Expr::mul(
            prefix,
            Expr::sum(summand, idx, Expr::int(0), m.clone()),
        ));
    }
    None
}

#[cfg(feature = "specfn")]
fn eval_const_nonneg_int(e: &Expr) -> Option<u32> {
    use num_bigint::BigInt;
    use num_traits::ToPrimitive;
    let r = eval_const_rat(e)?;
    if r.denom() == &BigInt::from(1) {
        r.numer().to_u32()
    } else {
        None
    }
}

#[cfg(feature = "specfn")]
fn is_symbolic_nonneg_int_expr(e: &Expr, var: &str) -> bool {
    if !is_constant_wrt(e, var) {
        return false;
    }
    match e {
        Expr::Var(v) => v != "inf" && v != "minf" && v != "%pi" && v != "%e" && v != "%i",
        Expr::Add(a, b) | Expr::Mul(a, b) => {
            (is_symbolic_nonneg_int_expr(a, var) && eval_const_nonneg_int(b).is_some())
                || (is_symbolic_nonneg_int_expr(b, var) && eval_const_nonneg_int(a).is_some())
        }
        _ => false,
    }
}

/// Type 3 (`sin.lisp`): integrate `z^m * exp(a*z + b*sqrt(z) + c)` by substituting
/// `z = t^2` (`sqrt(z) = t`, `dz = 2*t dt`), yielding `2 * ∫ t^(2m+1) * exp(a*t^2 + b*t + c) dt`.
#[cfg(feature = "specfn")]
fn try_integrate_sqrt_linear_exp(m: &Expr, u: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() || !contains_sqrt_of(u, var) {
        return None;
    }
    let t_name = "__sq_t";
    let t_var = Expr::var(t_name);
    let u_sub = subst_sqrt_and_var(u, var, &t_var);
    let (a, b, c) = extract_quad_coeffs(&u_sub, t_name)?;
    if a.is_zero() || b.is_zero() {
        return None;
    }
    // Compact exact closed form for `m == 0`:
    // `∫ exp(a*z + b*sqrt(z) + c) dz = exp(u)/a - b*sqrt(%pi)*exp(c - b^2/(4*a))*erfi((2*a*sqrt(z)+b)/(2*sqrt(a))) / (2*a^(3/2))`
    if m.is_zero() {
        let neg_a = simplify_param(Expr::neg(a.clone()));
        let sqrt_neg_a = Expr::sqrt(neg_a);
        let four_a = simplify_param(Expr::mul(Expr::int(4), a.clone()));
        let c_shift = simplify_param(Expr::sub(
            c,
            Expr::div(Expr::pow(b.clone(), Expr::int(2)), four_a),
        ));
        let exp_shift = if c_shift.is_zero() {
            Expr::int(1)
        } else {
            exp_with_log_pow_split(c_shift)
        };
        let lin_sqrt = Expr::add(
            Expr::mul(
                Expr::int(2),
                Expr::mul(a.clone(), Expr::sqrt(Expr::var(var))),
            ),
            b.clone(),
        );
        let erf_arg = Expr::div(lin_sqrt, Expr::mul(Expr::int(2), sqrt_neg_a.clone()));
        let t1 = Expr::div(Expr::exp(u.clone()), a.clone());
        let t2 = Expr::div(
            Expr::mul(
                Expr::mul(b, Expr::sqrt(Expr::Pi)),
                Expr::mul(exp_shift, Expr::Call("erf".to_string(), vec![erf_arg])),
            ),
            Expr::mul(Expr::int(2), Expr::mul(a, sqrt_neg_a)),
        );
        return Some(Expr::add(t1, t2));
    }
    let new_m = simplify_param(Expr::add(Expr::mul(Expr::int(2), m.clone()), Expr::int(1)));
    let res_t = try_integrate_pow_quadratic_exp(&new_m, &u_sub, t_name)?;
    Some(Expr::mul(
        Expr::int(2),
        subst_var_expr(&res_t, t_name, &Expr::sqrt(Expr::var(var))),
    ))
}

#[cfg(feature = "specfn")]
fn contains_sqrt_of(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Sqrt(inner) => matches!(inner.as_ref(), Expr::Var(v) if v == var),
        Expr::Pow(b, p) => {
            matches!(b.as_ref(), Expr::Var(v) if v == var)
                && eval_const_rat(p) == Some(num_rational::BigRational::new(1.into(), 2.into()))
        }
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => {
            contains_sqrt_of(a, var) || contains_sqrt_of(b, var)
        }
        Expr::Neg(a) => contains_sqrt_of(a, var),
        _ => false,
    }
}

#[cfg(feature = "specfn")]
fn subst_sqrt_and_var(e: &Expr, var: &str, t: &Expr) -> Expr {
    match e {
        Expr::Sqrt(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == var) => t.clone(),
        Expr::Pow(b, p)
            if matches!(b.as_ref(), Expr::Var(v) if v == var)
                && eval_const_rat(p)
                    == Some(num_rational::BigRational::new(1.into(), 2.into())) =>
        {
            t.clone()
        }
        Expr::Var(v) if v == var => Expr::pow(t.clone(), Expr::int(2)),
        Expr::Add(a, b) => Expr::add(subst_sqrt_and_var(a, var, t), subst_sqrt_and_var(b, var, t)),
        Expr::Sub(a, b) => Expr::sub(subst_sqrt_and_var(a, var, t), subst_sqrt_and_var(b, var, t)),
        Expr::Mul(a, b) => Expr::mul(subst_sqrt_and_var(a, var, t), subst_sqrt_and_var(b, var, t)),
        Expr::Div(a, b) => Expr::div(subst_sqrt_and_var(a, var, t), subst_sqrt_and_var(b, var, t)),
        Expr::Pow(a, b) => Expr::pow(subst_sqrt_and_var(a, var, t), subst_sqrt_and_var(b, var, t)),
        Expr::Neg(a) => Expr::neg(subst_sqrt_and_var(a, var, t)),
        _ => e.clone(),
    }
}

#[cfg(feature = "specfn")]
fn subst_var_expr(e: &Expr, var: &str, rep: &Expr) -> Expr {
    match e {
        Expr::Var(v) if v == var => rep.clone(),
        Expr::Add(a, b) => Expr::add(subst_var_expr(a, var, rep), subst_var_expr(b, var, rep)),
        Expr::Sub(a, b) => Expr::sub(subst_var_expr(a, var, rep), subst_var_expr(b, var, rep)),
        Expr::Mul(a, b) => Expr::mul(subst_var_expr(a, var, rep), subst_var_expr(b, var, rep)),
        Expr::Div(a, b) => Expr::div(subst_var_expr(a, var, rep), subst_var_expr(b, var, rep)),
        Expr::Pow(a, b) => Expr::pow(subst_var_expr(a, var, rep), subst_var_expr(b, var, rep)),
        Expr::Neg(a) => Expr::neg(subst_var_expr(a, var, rep)),
        Expr::Exp(a) => Expr::exp(subst_var_expr(a, var, rep)),
        Expr::Ln(a) => Expr::ln(subst_var_expr(a, var, rep)),
        Expr::Sqrt(a) => Expr::sqrt(subst_var_expr(a, var, rep)),
        Expr::Abs(a) => Expr::abs(subst_var_expr(a, var, rep)),
        Expr::Sin(a) => Expr::sin(subst_var_expr(a, var, rep)),
        Expr::Cos(a) => Expr::cos(subst_var_expr(a, var, rep)),
        Expr::Tan(a) => Expr::tan(subst_var_expr(a, var, rep)),
        Expr::Sinh(a) => Expr::sinh(subst_var_expr(a, var, rep)),
        Expr::Cosh(a) => Expr::cosh(subst_var_expr(a, var, rep)),
        Expr::Tanh(a) => Expr::tanh(subst_var_expr(a, var, rep)),
        Expr::SpecialFn(kind, args) => Expr::SpecialFn(
            *kind,
            args.iter().map(|a| subst_var_expr(a, var, rep)).collect(),
        ),
        Expr::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter().map(|a| subst_var_expr(a, var, rep)).collect(),
        ),
        Expr::Sum(b, i, lo, hi) => Expr::Sum(
            Box::new(subst_var_expr(b, var, rep)),
            i.clone(),
            Box::new(subst_var_expr(lo, var, rep)),
            Box::new(subst_var_expr(hi, var, rep)),
        ),
        _ => e.clone(),
    }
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
            // ∫ exp(asinh(z)) dz = ∫ (z + sqrt(z^2 + 1)) dz = z^2/2 + (z*sqrt(z^2+1) + asinh(z))/2
            if let Expr::Call(name, args) = u.as_ref()
                && args.len() == 1
                && matches!(&args[0], Expr::Var(v) if v == var)
            {
                let z = Expr::var(var);
                match name.as_str() {
                    "asinh" => {
                        let s =
                            Expr::sqrt(Expr::add(Expr::pow(z.clone(), Expr::int(2)), Expr::int(1)));
                        return Some(Expr::div(
                            Expr::add(
                                Expr::add(
                                    Expr::pow(z.clone(), Expr::int(2)),
                                    Expr::mul(z.clone(), s),
                                ),
                                Expr::Call("asinh".to_string(), vec![z]),
                            ),
                            Expr::int(2),
                        ));
                    }
                    "acosh" => {
                        let s =
                            Expr::sqrt(Expr::sub(Expr::pow(z.clone(), Expr::int(2)), Expr::int(1)));
                        return Some(Expr::div(
                            Expr::sub(
                                Expr::add(
                                    Expr::pow(z.clone(), Expr::int(2)),
                                    Expr::mul(z.clone(), s),
                                ),
                                Expr::Call("acosh".to_string(), vec![z]),
                            ),
                            Expr::int(2),
                        ));
                    }
                    "acsch" => {
                        // exp(acsch(z)) = (1 + sqrt(1 + z^2)) / z
                        let s =
                            Expr::sqrt(Expr::add(Expr::int(1), Expr::pow(z.clone(), Expr::int(2))));
                        return Some(Expr::add(
                            Expr::sub(
                                Expr::mul(Expr::int(2), Expr::ln(z)),
                                Expr::ln(Expr::add(Expr::int(1), s.clone())),
                            ),
                            s,
                        ));
                    }
                    "asech" => {
                        // exp(asech(z)) = (1 + sqrt(1 - z^2)) / z
                        let s =
                            Expr::sqrt(Expr::sub(Expr::int(1), Expr::pow(z.clone(), Expr::int(2))));
                        return Some(Expr::add(
                            Expr::sub(
                                Expr::mul(Expr::int(2), Expr::ln(z)),
                                Expr::ln(Expr::add(Expr::int(1), s.clone())),
                            ),
                            s,
                        ));
                    }
                    _ => {}
                }
            }
            // Tower exponential: `∫ exp(exp(b*z + c)) dz = expintegral_ei(exp(b*z + c)) / b` (`#159`).
            if let Expr::Exp(inner) = u.as_ref()
                && let Some((b, _c)) = linear_in_symbolic(inner, var)
                && !b.is_zero()
            {
                let ei = Expr::Call("expintegral_ei".to_string(), vec![(**u).clone()]);
                return Some(div_by_coeff(ei, b));
            }
            // Tower exponential: `∫ exp(a^(b*z + c)) dz = expintegral_ei(a^(b*z + c)) / (b * ln(a))` (`#158`).
            if let Expr::Pow(base, exp_u) = u.as_ref()
                && is_constant_wrt(base, var)
                && let Some((b, _c)) = linear_in_symbolic(exp_u, var)
                && !b.is_zero()
            {
                let ei = Expr::Call("expintegral_ei".to_string(), vec![(**u).clone()]);
                let denom = if b.is_one() {
                    Expr::ln((**base).clone())
                } else {
                    Expr::mul(b, Expr::ln((**base).clone()))
                };
                return Some(Expr::div(ei, denom));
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
            // `∫ sqrt(sin(x)^2 - 1) dx = %i * sin(x)` (`#869`).
            #[cfg(feature = "complex")]
            if let Expr::Sub(l, r) = u.as_ref()
                && r.is_one()
                && let Expr::Pow(sb, se) = l.as_ref()
                && matches!(se.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2))
                && let Expr::Sin(arg) = sb.as_ref()
                && let Some(a) = linear_coeff_expr(arg, var)
            {
                return Some(div_by_coeff(Expr::mul(Expr::i(), (**sb).clone()), a));
            }
            #[cfg(feature = "complex")]
            if let Expr::Add(l, r) = u.as_ref()
                && matches!(l.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(-1))
                && let Expr::Pow(sb, se) = r.as_ref()
                && matches!(se.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2))
                && let Expr::Sin(arg) = sb.as_ref()
                && let Some(a) = linear_coeff_expr(arg, var)
            {
                return Some(div_by_coeff(Expr::mul(Expr::i(), (**sb).clone()), a));
            }
            // `∫ sqrt(1 + 1/x^2) dx = sqrt(1 + x^2) + ln(x) - ln(1 + sqrt(1 + x^2))` (`#189`)
            // and `∫ sqrt(-1 + 1/x^2) dx = sqrt(1 - x^2) + ln(x) - ln(1 + sqrt(1 - x^2))` (`#193`).
            if let Ok(rat_u) = crate::poly::ratsimp(u) {
                let c_match = match &rat_u {
                    Expr::Div(rn, rd) => {
                        if let Expr::Pow(xb, xe) = rd.as_ref()
                            && matches!(xb.as_ref(), Expr::Var(v) if v == var)
                            && matches!(xe.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2))
                        {
                            match rn.as_ref() {
                                Expr::Add(a, b)
                                    if a.is_one()
                                        && matches!(b.as_ref(), Expr::Pow(xb2, xe2) if matches!(xb2.as_ref(), Expr::Var(v) if v == var) && matches!(xe2.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2))) =>
                                {
                                    Some(1i64)
                                }
                                Expr::Add(b, a)
                                    if a.is_one()
                                        && matches!(b.as_ref(), Expr::Pow(xb2, xe2) if matches!(xb2.as_ref(), Expr::Var(v) if v == var) && matches!(xe2.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2))) =>
                                {
                                    Some(1i64)
                                }
                                Expr::Sub(a, b)
                                    if a.is_one()
                                        && matches!(b.as_ref(), Expr::Pow(xb2, xe2) if matches!(xb2.as_ref(), Expr::Var(v) if v == var) && matches!(xe2.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2))) =>
                                {
                                    Some(-1i64)
                                }
                                Expr::Add(a, b)
                                    if a.is_one()
                                        && matches!(b.as_ref(), Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Pow(xb2, xe2) if matches!(xb2.as_ref(), Expr::Var(v) if v == var) && matches!(xe2.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2)))) =>
                                {
                                    Some(-1i64)
                                }
                                Expr::Add(b, a)
                                    if a.is_one()
                                        && matches!(b.as_ref(), Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Pow(xb2, xe2) if matches!(xb2.as_ref(), Expr::Var(v) if v == var) && matches!(xe2.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2)))) =>
                                {
                                    Some(-1i64)
                                }
                                Expr::Add(b, a)
                                    if a.is_one()
                                        && matches!(b.as_ref(), Expr::Mul(c1, inner) if matches!(c1.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(-1)) && matches!(inner.as_ref(), Expr::Pow(xb2, xe2) if matches!(xb2.as_ref(), Expr::Var(v) if v == var) && matches!(xe2.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2)))) =>
                                {
                                    Some(-1i64)
                                }
                                Expr::Add(a, b)
                                    if a.is_one()
                                        && matches!(b.as_ref(), Expr::Mul(c1, inner) if matches!(c1.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(-1)) && matches!(inner.as_ref(), Expr::Pow(xb2, xe2) if matches!(xb2.as_ref(), Expr::Var(v) if v == var) && matches!(xe2.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(2)))) =>
                                {
                                    Some(-1i64)
                                }
                                _ => None,
                            }
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(sign) = c_match {
                    let x = Expr::var(var);
                    let x2 = Expr::pow(x.clone(), Expr::int(2));
                    let s = Expr::sqrt(if sign > 0 {
                        Expr::add(Expr::int(1), x2)
                    } else {
                        Expr::sub(Expr::int(1), x2)
                    });
                    return Some(Expr::add(
                        Expr::sub(Expr::ln(x), Expr::ln(Expr::add(Expr::int(1), s.clone()))),
                        s,
                    ));
                }
            }
            if let Some(r) = try_integrate_exp_half_pow(u, &Expr::frac(1, 2), var) {
                return Some(r);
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
