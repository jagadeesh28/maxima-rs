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
            let a = linear_coeff_expr(u, var)?;
            let uu = (**u).clone();
            let numer = Expr::mul(Expr::int(2), Expr::pow(uu, Expr::frac(3, 2)));
            Some(Expr::div(numer, Expr::mul(Expr::int(3), a)))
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
