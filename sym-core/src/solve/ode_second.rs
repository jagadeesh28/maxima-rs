//! Second-order constant-coefficient linear ODE solver (Phase 30 / Phase 50).

use super::ode::OdeSolution;
use crate::expr::Expr;
use crate::poly::expand;
#[cfg(feature = "specfn")]
use crate::rational::BigRational;
use crate::rational::Rat;
#[cfg(feature = "specfn")]
use num_traits::One;
use num_traits::{Signed, ToPrimitive, Zero};

fn looks_positive(e: &Expr) -> bool {
    match e {
        Expr::Const(r) => !r.is_negative() && !r.is_zero(),
        Expr::Pow(_, exp) => {
            matches!(exp.as_ref(), Expr::Const(r)
                if Rat::is_integer(r)
                    && r.numer().to_i64().map(|n| n % 2 == 0).unwrap_or(false))
        }
        Expr::Mul(a, b) => looks_positive(a) && looks_positive(b),
        _ => {
            #[cfg(feature = "assume")]
            {
                crate::assume::Assumptions::new().csign(e) == crate::assume::Sign::Pos
            }
            #[cfg(not(feature = "assume"))]
            {
                false
            }
        }
    }
}

fn constants2() -> Vec<String> {
    vec!["_C1".to_string(), "_C2".to_string()]
}

#[cfg(feature = "specfn")]
fn eval_rational_const(e: &Expr) -> Option<crate::rational::BigRational> {
    match e {
        Expr::Const(r) => Some(r.clone()),
        Expr::Neg(inner) => eval_rational_const(inner).map(|r| -r),
        Expr::Add(a, b) => Some(eval_rational_const(a)? + eval_rational_const(b)?),
        Expr::Sub(a, b) => Some(eval_rational_const(a)? - eval_rational_const(b)?),
        Expr::Mul(a, b) => Some(eval_rational_const(a)? * eval_rational_const(b)?),
        Expr::Div(a, b) => Some(eval_rational_const(a)? / eval_rational_const(b)?),
        Expr::Pow(a, exp) => {
            let base = eval_rational_const(a)?;
            let n = eval_rational_const(exp)?;
            if Rat::is_integer(&n) {
                let e = n.numer().to_i64()?;
                if e >= 0 {
                    Some(base.pow(e as i32))
                } else {
                    Some(BigRational::from_integer(1.into()) / base.pow(-e as i32))
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(feature = "specfn")]
fn exact_sqrt_nu(nu_sq: &Expr) -> Expr {
    if let Some(r) = eval_rational_const(nu_sq) {
        if r.is_zero() {
            return Expr::int(0);
        }
        if let (Some(nr), Some(dr)) = (r.numer().to_i64(), r.denom().to_i64())
            && nr >= 0
            && dr > 0
        {
            let ns = (nr as f64).sqrt().round() as i64;
            let ds = (dr as f64).sqrt().round() as i64;
            if ns * ns == nr && ds * ds == dr {
                return Expr::constant(Rat::from_int(ns) / Rat::from_int(ds));
            }
        }
        return Expr::sqrt(Expr::constant(r));
    }
    if let Expr::Pow(base, exp) = nu_sq
        && matches!(exp.as_ref(), Expr::Const(r) if r.numer().to_i64() == Some(2) && r.denom().is_one())
    {
        return base.as_ref().clone();
    }
    Expr::sqrt(nu_sq.clone())
}

#[cfg(feature = "specfn")]
fn pttest(a_expr: &Expr, x: &str) -> Option<(Expr, Expr)> {
    use super::ode::subst_var;
    use crate::diff::differentiate;
    use crate::poly::ratsimp;
    let d1 = differentiate(a_expr, x);
    let d2 = differentiate(&d1, x);
    let d3 = differentiate(&d2, x);
    if !ratsimp(&d3).unwrap_or_else(|_| d3.clone()).is_zero() {
        return None;
    }
    let a0 = ratsimp(&subst_var(a_expr, x, &Expr::int(0)))
        .unwrap_or_else(|_| subst_var(a_expr, x, &Expr::int(0)));
    let a1 = ratsimp(&subst_var(&d1, x, &Expr::int(0)))
        .unwrap_or_else(|_| subst_var(&d1, x, &Expr::int(0)));
    let a2 = ratsimp(&Expr::div(subst_var(&d2, x, &Expr::int(0)), Expr::int(2)))
        .unwrap_or_else(|_| Expr::div(subst_var(&d2, x, &Expr::int(0)), Expr::int(2)));
    if a2.is_zero()
        || a0.variables().iter().any(|v| v == x)
        || a1.variables().iter().any(|v| v == x)
        || a2.variables().iter().any(|v| v == x)
    {
        return None;
    }
    let disc = ratsimp(&Expr::sub(
        Expr::pow(a1.clone(), Expr::int(2)),
        Expr::mul(Expr::int(4), Expr::mul(a2.clone(), a0.clone())),
    ))
    .unwrap_or_else(|_| {
        Expr::sub(
            Expr::pow(a1.clone(), Expr::int(2)),
            Expr::mul(Expr::int(4), Expr::mul(a2.clone(), a0.clone())),
        )
    });
    if !disc.is_zero() {
        return None;
    }
    let shift = ratsimp(&Expr::div(a1.clone(), Expr::mul(Expr::int(2), a2.clone())))
        .unwrap_or_else(|_| Expr::div(a1, Expr::mul(Expr::int(2), a2.clone())));
    let pt = if shift.is_zero() {
        Expr::var(x)
    } else {
        ratsimp(&Expr::add(Expr::var(x), shift.clone()))
            .unwrap_or_else(|_| Expr::add(Expr::var(x), shift))
    };
    Some((a2, pt))
}

pub(crate) fn solve_exact2(a1: &Expr, a2: &Expr, a3: &Expr, x: &str) -> Option<OdeSolution> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let residual_expr = Expr::add(
        Expr::sub(
            crate::diff::differentiate(&crate::diff::differentiate(a1, x), x),
            crate::diff::differentiate(a2, x),
        ),
        a3.clone(),
    );
    let residual = crate::poly::ratsimp(&residual_expr).unwrap_or(residual_expr);
    if !residual.is_zero() {
        return None;
    }
    #[cfg(feature = "integrate")]
    let b1_integrand = crate::poly::ratsimp(&Expr::div(
        Expr::sub(a2.clone(), crate::diff::differentiate(a1, x)),
        a1.clone(),
    ))
    .unwrap_or_else(|_| {
        Expr::div(
            Expr::sub(a2.clone(), crate::diff::differentiate(a1, x)),
            a1.clone(),
        )
    });
    #[cfg(feature = "integrate")]
    {
        use crate::integrate::{contains_integral, integrate};
        let exponent = integrate(&b1_integrand, x);
        if contains_integral(&exponent) {
            return None;
        }
        let b1 = crate::solve::ode_first::simplify_exp_ln(Expr::exp(Expr::neg(exponent)));
        let integral = integrate(
            &Expr::div(Expr::int(1), Expr::mul(a1.clone(), b1.clone())),
            x,
        );
        if contains_integral(&integral) {
            return None;
        }
        Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(Expr::var("_C1"), Expr::mul(b1.clone(), integral)),
                Expr::mul(Expr::var("_C2"), b1),
            ),
            constants2(),
            "exact",
        ))
    }
    #[cfg(not(feature = "integrate"))]
    None
}

fn normalize_leading_sign(a: &Expr, b: &Expr, c: &Expr) -> (Expr, Expr, Expr) {
    if let Expr::Const(r) = a
        && r.is_negative()
    {
        return (
            expand(&Expr::neg(a.clone())),
            expand(&Expr::neg(b.clone())),
            expand(&Expr::neg(c.clone())),
        );
    }
    if let Expr::Neg(inner) = a {
        return (
            (**inner).clone(),
            expand(&Expr::neg(b.clone())),
            expand(&Expr::neg(c.clone())),
        );
    }
    (a.clone(), b.clone(), c.clone())
}

/// Return fundamental solution pair `(y1, y2)` for `a·y'' + b·y' + c·y = 0`.
#[cfg(feature = "assume")]
pub(crate) fn solve_second_bases(
    a: &Expr,
    b: &Expr,
    c: &Expr,
    x: &str,
    assumptions: Option<&crate::assume::Assumptions>,
) -> Option<(Expr, Expr)> {
    solve_second_bases_inner(a, b, c, x, assumptions)
}

#[cfg(not(feature = "assume"))]
pub(crate) fn solve_second_bases(a: &Expr, b: &Expr, c: &Expr, x: &str) -> Option<(Expr, Expr)> {
    solve_second_bases_inner(a, b, c, x, None)
}

fn solve_second_bases_inner(
    a: &Expr,
    b: &Expr,
    c: &Expr,
    x: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
    #[cfg(not(feature = "assume"))] _assumptions: Option<&()>,
) -> Option<(Expr, Expr)> {
    let a_f = expand(a);
    let b_f = expand(b);
    let c_f = expand(c);
    if a_f.is_zero() {
        return None;
    }
    let (a, b, c) = normalize_leading_sign(&a_f, &b_f, &c_f);
    let xv = Expr::var(x);

    // Handle c == 0: y'' = 0 -> (1, x); a*y'' + b*y' = 0 -> (1, exp(-(b/a)*x))
    if c.is_zero() {
        if b.is_zero() {
            return Some((Expr::int(1), xv));
        }
        let rate = Expr::neg(Expr::div(b, a));
        return Some((Expr::int(1), Expr::exp(Expr::mul(rate, xv))));
    }

    if b.is_zero() {
        if looks_positive(&a) && looks_positive(&c) {
            let q = Expr::sqrt(Expr::div(c, a));
            let qx = Expr::mul(q, xv);
            return Some((Expr::sin(qx.clone()), Expr::cos(qx)));
        }
        let q = Expr::sqrt(Expr::neg(Expr::div(c, a)));
        let qx = Expr::mul(q, xv);
        return Some((Expr::exp(qx.clone()), Expr::exp(Expr::neg(qx))));
    }

    let disc = expand(&Expr::sub(
        Expr::pow(b.clone(), Expr::int(2)),
        Expr::mul(Expr::int(4), Expr::mul(a.clone(), c)),
    ));
    let two_a = expand(&Expr::mul(Expr::int(2), a));
    let neg_b = expand(&Expr::neg(b));

    if let Expr::Const(dr) = &disc {
        if dr.is_negative() {
            let p = Expr::div(neg_b, two_a.clone());
            let q = Expr::div(Expr::sqrt(Expr::constant(-dr)), two_a);
            let px = Expr::mul(p, xv.clone());
            let qx = Expr::mul(q, xv);
            let e_px = Expr::exp(px);
            return Some((
                Expr::mul(e_px.clone(), Expr::sin(qx.clone())),
                Expr::mul(e_px, Expr::cos(qx)),
            ));
        }
        if dr.is_zero() {
            let r = Expr::div(neg_b, two_a);
            let e_rx = Expr::exp(Expr::mul(r, xv.clone()));
            return Some((e_rx.clone(), Expr::mul(xv, e_rx)));
        }
        let sq = Expr::sqrt(Expr::constant(dr.clone()));
        let r1 = Expr::div(Expr::add(neg_b.clone(), sq.clone()), two_a.clone());
        let r2 = Expr::div(Expr::sub(neg_b, sq), two_a);
        return Some((
            Expr::exp(Expr::mul(r1, xv.clone())),
            Expr::exp(Expr::mul(r2, xv)),
        ));
    }

    // Symbolic discriminant via Assumptions::csign
    #[cfg(feature = "assume")]
    {
        use crate::assume::{Assumptions, Sign};
        match match assumptions {
            Some(ctx) => ctx.csign(&disc),
            None => Assumptions::new().csign(&disc),
        } {
            Sign::Pos => {
                let sq = Expr::sqrt(disc);
                let r1 = Expr::div(Expr::add(neg_b.clone(), sq.clone()), two_a.clone());
                let r2 = Expr::div(Expr::sub(neg_b, sq), two_a);
                return Some((
                    Expr::exp(Expr::mul(r1, xv.clone())),
                    Expr::exp(Expr::mul(r2, xv)),
                ));
            }
            Sign::Zero => {
                let r = Expr::div(neg_b, two_a);
                let e_rx = Expr::exp(Expr::mul(r, xv.clone()));
                return Some((e_rx.clone(), Expr::mul(xv, e_rx)));
            }
            Sign::Neg => {
                let p = Expr::div(neg_b, two_a.clone());
                let q = Expr::div(Expr::sqrt(Expr::neg(disc)), two_a);
                let e_px = Expr::exp(Expr::mul(p, xv.clone()));
                let qx = Expr::mul(q, xv);
                return Some((
                    Expr::mul(e_px.clone(), Expr::sin(qx.clone())),
                    Expr::mul(e_px, Expr::cos(qx)),
                ));
            }
            _ => {}
        }
    }

    None
}

fn monomial_coefficient(e: &Expr, x: &str, degree: u32) -> Option<Expr> {
    match degree {
        2 => match e {
            Expr::Pow(base, exp)
                if matches!(base.as_ref(), Expr::Var(v) if v == x)
                    && matches!(exp.as_ref(), Expr::Const(r) if r.numer().to_i64() == Some(2)) =>
            {
                Some(Expr::int(1))
            }
            Expr::Mul(p, q) => {
                if monomial_coefficient(p, x, degree).is_some_and(|v| v.is_one()) {
                    return monomial_coefficient(q, x, 0);
                }
                if monomial_coefficient(q, x, degree).is_some_and(|v| v.is_one()) {
                    return monomial_coefficient(p, x, 0);
                }
                None
            }
            _ => None,
        },
        1 => match e {
            Expr::Var(v) if v == x => Some(Expr::int(1)),
            Expr::Mul(p, q) => {
                if matches!(p.as_ref(), Expr::Var(v) if v == x) {
                    return monomial_coefficient(q, x, 0);
                }
                if matches!(q.as_ref(), Expr::Var(v) if v == x) {
                    return monomial_coefficient(p, x, 0);
                }
                None
            }
            _ => None,
        },
        0 => {
            if let Expr::Const(r) = e {
                Some(Expr::constant(r.clone()))
            } else if e.is_one() {
                Some(Expr::int(1))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Recognize the standard Bessel equation $x^2 y'' + x y' + (x^2-\nu^2)y=0$.
#[cfg(feature = "specfn")]
pub(crate) fn solve_bessel_equation(
    a_coeff: &Expr,
    b_coeff: &Expr,
    c_coeff: &Expr,
    x: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<OdeSolution> {
    use crate::poly::ratsimp;
    let (a2, pt) = pttest(a_coeff, x)?;
    let b_norm = ratsimp(&Expr::div(b_coeff.clone(), a2.clone()))
        .unwrap_or_else(|_| Expr::div(b_coeff.clone(), a2.clone()));
    let b_diff = ratsimp(&Expr::sub(b_norm.clone(), pt.clone()))
        .unwrap_or_else(|_| expand(&Expr::sub(b_norm.clone(), pt.clone())));
    if !b_diff.is_zero() {
        return None;
    }
    let c_norm = ratsimp(&Expr::div(c_coeff.clone(), a2.clone()))
        .unwrap_or_else(|_| Expr::div(c_coeff.clone(), a2));
    let pt_sq = expand(&Expr::pow(pt.clone(), Expr::int(2)));
    let std_nu_sq = ratsimp(&Expr::sub(pt_sq.clone(), c_norm.clone()))
        .unwrap_or_else(|_| expand(&Expr::sub(pt_sq.clone(), c_norm.clone())));
    let mod_nu_sq = ratsimp(&Expr::sub(Expr::neg(c_norm.clone()), pt_sq.clone()))
        .unwrap_or_else(|_| expand(&Expr::sub(Expr::neg(c_norm), pt_sq)));
    let (is_modified, nu_sq) = if !std_nu_sq.variables().iter().any(|v| v == x) {
        (false, std_nu_sq)
    } else if !mod_nu_sq.variables().iter().any(|v| v == x) {
        (true, mod_nu_sq)
    } else {
        return None;
    };
    let method_name = if is_modified {
        "modifiedbessel"
    } else {
        "bessel"
    };
    let nu = exact_sqrt_nu(&nu_sq);
    let half = Rat::from_int(1) / Rat::from_int(2);
    if eval_rational_const(&nu) == Some(half) {
        let inv_sqrt_pt = Expr::div(Expr::int(1), Expr::sqrt(pt.clone()));
        let solution = if is_modified {
            Expr::add(
                Expr::mul(
                    Expr::var("_C1"),
                    Expr::mul(Expr::sinh(pt.clone()), inv_sqrt_pt.clone()),
                ),
                Expr::mul(
                    Expr::var("_C2"),
                    Expr::mul(Expr::exp(Expr::neg(pt)), inv_sqrt_pt),
                ),
            )
        } else {
            Expr::add(
                Expr::mul(
                    Expr::var("_C1"),
                    Expr::mul(Expr::sin(pt.clone()), inv_sqrt_pt.clone()),
                ),
                Expr::mul(Expr::var("_C2"), Expr::mul(Expr::cos(pt), inv_sqrt_pt)),
            )
        };
        return Some(OdeSolution::explicit(solution, constants2(), method_name));
    }
    #[cfg(feature = "assume")]
    let is_integer_order = assumptions.is_some_and(|ctx| {
        ctx.has_property(&nu, crate::assume::PropertyKind::Integer)
            == crate::assume::PredicateResult::True
    });
    #[cfg(not(feature = "assume"))]
    let is_integer_order = false;
    let integer_order = is_integer_order
        || matches!(&nu, Expr::Const(r) if r.denom().is_one())
        || nu.is_zero()
        || nu.is_one();
    let neg_nu = Expr::neg(nu.clone());
    let (c1, c2) = (Expr::var("_C1"), Expr::var("_C2"));
    let solution = if is_modified {
        if integer_order {
            Expr::add(
                Expr::mul(c1, Expr::bessel_i(nu.clone(), pt.clone())),
                Expr::mul(c2, Expr::bessel_k(nu, pt)),
            )
        } else {
            Expr::add(
                Expr::mul(c1, Expr::bessel_i(nu, pt.clone())),
                Expr::mul(c2, Expr::bessel_i(neg_nu, pt)),
            )
        }
    } else if integer_order {
        Expr::add(
            Expr::mul(c1, Expr::bessel_j(nu.clone(), pt.clone())),
            Expr::mul(c2, Expr::bessel_y(nu, pt)),
        )
    } else {
        Expr::add(
            Expr::mul(c1, Expr::bessel_j(nu, pt.clone())),
            Expr::mul(c2, Expr::bessel_j(neg_nu, pt)),
        )
    };
    Some(OdeSolution::explicit(solution, constants2(), method_name))
}

/// Solve the Euler-Cauchy equation $a x^2 y'' + b x y' + c y = 0$.
pub(crate) fn solve_euler_cauchy(
    a_coeff: &Expr,
    b_coeff: &Expr,
    c_coeff: &Expr,
    x: &str,
) -> Option<OdeSolution> {
    let a = monomial_coefficient(a_coeff, x, 2)?;
    let b = monomial_coefficient(b_coeff, x, 1)?;
    let c = match c_coeff {
        Expr::Const(r) => Expr::constant(r.clone()),
        Expr::Neg(inner) => match inner.as_ref() {
            Expr::Const(r) => Expr::constant(-r),
            _ => c_coeff.clone(),
        },
        _ => c_coeff.clone(),
    };
    let (ar, br, cr) = match (&a, &b, &c) {
        (Expr::Const(ar), Expr::Const(br), Expr::Const(cr)) => (ar, br, cr),
        _ => return None,
    };
    let char_b = br.clone() - ar.clone();
    let disc = char_b.clone() * char_b.clone() - ar.clone() * cr.clone() * Rat::from_int(4);
    if disc.is_zero() {
        let r = -char_b / (ar.clone() * Rat::from_int(2));
        let y1 = Expr::pow(Expr::var(x), Expr::constant(r.clone()));
        let y2 = Expr::mul(
            Expr::ln(Expr::var(x)),
            Expr::pow(Expr::var(x), Expr::constant(r)),
        );
        return Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(Expr::var("_C1"), y1),
                Expr::mul(Expr::var("_C2"), y2),
            ),
            constants2(),
            "euler",
        ));
    }
    let dn = disc.numer().abs();
    let dd = disc.denom().abs();
    let dn_f = dn.to_string().parse::<f64>().ok()?;
    let dd_f = dd.to_string().parse::<f64>().ok()?;
    let sq = (dn_f / dd_f).sqrt();
    let ri = sq.round();
    if (sq - ri).abs() > 1e-12 {
        return None;
    }
    let ri_r = Rat::from_int(ri as i64);
    let r1 = (-char_b.clone() + ri_r.clone()) / (ar.clone() * Rat::from_int(2));
    let r2 = (-char_b - ri_r) / (ar * Rat::from_int(2));
    Some(OdeSolution::explicit(
        Expr::add(
            Expr::mul(
                Expr::var("_C1"),
                Expr::pow(Expr::var(x), Expr::constant(r1)),
            ),
            Expr::mul(
                Expr::var("_C2"),
                Expr::pow(Expr::var(x), Expr::constant(r2)),
            ),
        ),
        constants2(),
        "euler",
    ))
}

/// Integrate `term` with a fast-path for Gaussian `c * exp(-a*x^2)` -> `c * sqrt(%pi)/(2*sqrt(a)) * erf(sqrt(a)*x)`.
#[cfg(feature = "integrate")]
fn integrate_with_erf(term: &Expr, x: &str) -> Option<Expr> {
    #[cfg(feature = "specfn")]
    {
        fn flat_mul(ex: &Expr, out: &mut Vec<Expr>) {
            match ex {
                Expr::Mul(u, v) => {
                    flat_mul(u, out);
                    flat_mul(v, out);
                }
                Expr::Neg(u) => {
                    out.push(Expr::int(-1));
                    flat_mul(u, out);
                }
                _ => out.push(ex.clone()),
            }
        }
        let s = crate::simp::simp(term);
        let mut fs = Vec::new();
        flat_mul(&s, &mut fs);
        let mut cs = Vec::new();
        let mut gauss_a: Option<Expr> = None;
        let mut ok = true;
        for f in fs {
            if !f.variables().iter().any(|v| v == x) {
                cs.push(f);
            } else if gauss_a.is_none()
                && let Expr::Exp(arg) = &f
            {
                let neg_arg = match arg.as_ref() {
                    Expr::Neg(pos) => Some(pos.as_ref().clone()),
                    Expr::Mul(u, v) if matches!(u.as_ref(), Expr::Const(r) if r.is_negative()) => {
                        Some(Expr::mul(Expr::neg((**u).clone()), (**v).clone()))
                    }
                    Expr::Mul(u, v) if matches!(v.as_ref(), Expr::Const(r) if r.is_negative()) => {
                        Some(Expr::mul((**u).clone(), Expr::neg((**v).clone())))
                    }
                    Expr::Div(num, den)
                        if matches!(num.as_ref(), Expr::Neg(_))
                            || matches!(num.as_ref(), Expr::Const(r) if r.is_negative()) =>
                    {
                        Some(Expr::div(Expr::neg((**num).clone()), (**den).clone()))
                    }
                    _ => None,
                };
                if let Some(pos) = neg_arg {
                    let mut af = Vec::new();
                    flat_mul(&pos, &mut af);
                    let mut ac = Vec::new();
                    let mut saw_x2 = false;
                    for item in af {
                        if !item.variables().iter().any(|v| v == x) {
                            ac.push(item);
                        } else if !saw_x2
                            && let Expr::Pow(b, p) = &item
                            && matches!(b.as_ref(), Expr::Var(v) if v == x)
                            && *p.as_ref() == Expr::int(2)
                        {
                            saw_x2 = true;
                        } else if !saw_x2
                            && let Expr::Div(num, den) = &item
                            && !den.variables().iter().any(|v| v == x)
                            && let Expr::Pow(b, p) = num.as_ref()
                            && matches!(b.as_ref(), Expr::Var(v) if v == x)
                            && *p.as_ref() == Expr::int(2)
                        {
                            ac.push(Expr::div(Expr::int(1), (**den).clone()));
                            saw_x2 = true;
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok && saw_x2 {
                        gauss_a = Some(crate::simp::simp(
                            &ac.into_iter()
                                .reduce(Expr::mul)
                                .unwrap_or_else(|| Expr::int(1)),
                        ));
                    } else {
                        ok = false;
                        break;
                    }
                } else {
                    ok = false;
                    break;
                }
            } else if gauss_a.is_none()
                && let Expr::Div(num, den) = &f
                && !num.variables().iter().any(|v| v == x)
                && let Expr::Exp(arg) = den.as_ref()
                && let Expr::Pow(b, p) = arg.as_ref()
                && matches!(b.as_ref(), Expr::Var(v) if v == x)
                && *p.as_ref() == Expr::int(2)
            {
                cs.push(num.as_ref().clone());
                gauss_a = Some(Expr::int(1));
            } else {
                ok = false;
                break;
            }
        }
        if ok && let Some(a) = gauss_a {
            let c = cs
                .into_iter()
                .reduce(Expr::mul)
                .unwrap_or_else(|| Expr::int(1));
            let sq_a = crate::simp::simp(&Expr::sqrt(a));
            return Some(crate::simp::simp(&Expr::mul(
                c,
                Expr::mul(
                    Expr::div(
                        Expr::sqrt(Expr::pi()),
                        Expr::mul(Expr::int(2), sq_a.clone()),
                    ),
                    Expr::erf(Expr::mul(sq_a, Expr::var(x))),
                ),
            )));
        }
    }
    let d = crate::integrate::integrate(term, x);
    if !crate::integrate::contains_integral(&d) {
        return Some(d);
    }
    None
}

/// Solve 2nd-order linear ODE missing `y` (`freeofy`): `a(x)*y'' + b(x)*y' = q(x)`.
/// Reduces to 1st-order linear ODE for `p = y'`, then integrates `p(x)`.
pub(crate) fn solve_freeofy(a: &Expr, b: &Expr, q: &Expr, x: &str) -> Option<OdeSolution> {
    #[cfg(feature = "integrate")]
    {
        let p_sol = super::ode_first::solve_first_linear(a, b, q, x)?;
        let p_expr = crate::simp::simp(&super::ode_first::combine_exp_products(
            &crate::poly::expand(&crate::simp::simp(&p_sol.solution)),
        ));
        let p_try = |e: &Expr| -> Option<Expr> {
            let int_one = |term: &Expr| -> Option<Expr> { integrate_with_erf(term, x) };
            if let Some(d) = int_one(e) {
                return Some(d);
            }
            let exp_e = crate::simp::simp(&crate::poly::expand(e));
            if let Some(d2) = int_one(&exp_e) {
                return Some(d2);
            }
            // Split additive terms after expanding `(_C1 + int_rhs) / mu`
            match &exp_e {
                Expr::Add(u, v) => {
                    return Some(Expr::add(int_one(u)?, int_one(v)?));
                }
                Expr::Sub(u, v) => {
                    return Some(Expr::sub(int_one(u)?, int_one(v)?));
                }
                Expr::Div(num, den) => {
                    if let Expr::Add(u, v) = num.as_ref() {
                        let t1 = crate::simp::simp(&Expr::div((**u).clone(), (**den).clone()));
                        let t2 = crate::simp::simp(&Expr::div((**v).clone(), (**den).clone()));
                        return Some(Expr::add(int_one(&t1)?, int_one(&t2)?));
                    }
                }
                Expr::Mul(a, b) => {
                    if let Expr::Add(u, v) = a.as_ref() {
                        let t1 = crate::simp::simp(&Expr::mul((**u).clone(), (**b).clone()));
                        let t2 = crate::simp::simp(&Expr::mul((**v).clone(), (**b).clone()));
                        return Some(Expr::add(int_one(&t1)?, int_one(&t2)?));
                    }
                    if let Expr::Add(u, v) = b.as_ref() {
                        let t1 = crate::simp::simp(&Expr::mul((**a).clone(), (**u).clone()));
                        let t2 = crate::simp::simp(&Expr::mul((**a).clone(), (**v).clone()));
                        return Some(Expr::add(int_one(&t1)?, int_one(&t2)?));
                    }
                }
                _ => {}
            }
            None
        };
        let y_expr = p_try(&p_expr)?;
        // Map _C1 -> _C1 (or keep constant of p) and add _C2 from outer integration.
        let sol_expr = crate::poly::ratsimp(&Expr::add(y_expr.clone(), Expr::var("_C2")))
            .unwrap_or_else(|_| Expr::add(y_expr, Expr::var("_C2")));
        Some(OdeSolution::explicit(sol_expr, constants2(), "freeofy"))
    }
    #[cfg(not(feature = "integrate"))]
    {
        let _ = (a, b, q, x);
        None
    }
}

/// Solve generalized shifted Euler-Cauchy: `(m*x+d)^2 * y'' + k1*m*(m*x+d)*y' + k2*m^2*y = 0`.
pub(crate) fn solve_shifted_euler_cauchy(
    a_coeff: &Expr,
    b_coeff: &Expr,
    c_coeff: &Expr,
    x: &str,
) -> Option<OdeSolution> {
    // First try standard Euler-Cauchy `a*x^2*y'' + b*x*y' + c*y = 0`.
    if let Some(s) = solve_euler_cauchy(a_coeff, b_coeff, c_coeff, x) {
        return Some(s);
    }
    use crate::diff::differentiate;
    use crate::poly::ratsimp;
    // Detect `a_coeff = s0 * (m*x + d)^2` via its derivatives.
    let d1 = differentiate(a_coeff, x);
    let d2 = differentiate(&d1, x);
    let d3 = differentiate(&d2, x);
    if !ratsimp(&d3).unwrap_or_else(|_| d3.clone()).is_zero() {
        return None;
    }
    let a2 = ratsimp(&Expr::div(d2, Expr::int(2))).ok()?;
    if a2.is_zero() || a2.variables().iter().any(|v| v == x) {
        return None;
    }
    // Check that `a_coeff` is a perfect square: d1^2 - 4*a2*a_coeff == 0
    let a_lin_ratio = ratsimp(&Expr::div(d1.clone(), Expr::mul(Expr::int(2), a2.clone()))).ok()?;
    let rem = ratsimp(&Expr::sub(
        a_coeff.clone(),
        Expr::mul(a2.clone(), Expr::pow(a_lin_ratio.clone(), Expr::int(2))),
    ))
    .ok()?;
    if !rem.is_zero() {
        return None;
    }
    // Let u = a_lin_ratio = x + d/m (monic in x), so du/dx = 1!
    // Check b_coeff / (a2 * u) is free of x and c_coeff / a2 is free of x.
    let k1 = ratsimp(&Expr::div(
        b_coeff.clone(),
        Expr::mul(a2.clone(), a_lin_ratio.clone()),
    ))
    .ok()?;
    let k2 = ratsimp(&Expr::div(c_coeff.clone(), a2)).ok()?;
    if k1.variables().iter().any(|v| v == x) || k2.variables().iter().any(|v| v == x) {
        return None;
    }
    // Indicial equation: r*(r-1) + k1*r + k2 = 0  =>  r^2 + (k1 - 1)*r + k2 = 0
    let cb = ratsimp(&Expr::sub(k1, Expr::int(1))).ok()?;
    let disc = ratsimp(&Expr::sub(
        Expr::pow(cb.clone(), Expr::int(2)),
        Expr::mul(Expr::int(4), k2),
    ))
    .ok()?;
    let u = a_lin_ratio;
    if disc.is_zero() {
        let r = ratsimp(&Expr::div(Expr::neg(cb), Expr::int(2))).ok()?;
        let y1 = Expr::pow(u.clone(), r.clone());
        let y2 = Expr::mul(Expr::ln(u.clone()), Expr::pow(u, r));
        return Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(Expr::var("_C1"), y1),
                Expr::mul(Expr::var("_C2"), y2),
            ),
            constants2(),
            "euler",
        ));
    }
    let sq = crate::simp::simp(&Expr::sqrt(disc));
    let r1 = ratsimp(&Expr::div(
        Expr::add(Expr::neg(cb.clone()), sq.clone()),
        Expr::int(2),
    ))
    .ok()?;
    let r2 = ratsimp(&Expr::div(Expr::sub(Expr::neg(cb), sq), Expr::int(2))).ok()?;
    // Only accept clean (radical-free or rational) exponents.
    if matches!(&r1, Expr::Const(_)) && matches!(&r2, Expr::Const(_)) {
        let y1 = Expr::pow(u.clone(), r1);
        let y2 = Expr::pow(u, r2);
        return Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(Expr::var("_C1"), y1),
                Expr::mul(Expr::var("_C2"), y2),
            ),
            constants2(),
            "euler",
        ));
    }
    None
}

/// Liouville transformation (`xformtoconstcoeff` in `ode2.mac`):
/// for `y'' + p(x)*y' + q(x)*y = 0`, if `(q' + 2*p*q) / (2 * |q|^(3/2))` is constant,
/// substitute `z = ∫ sqrt(|q(x)|) dx` to reduce to constant-coefficient ODE.
pub(crate) fn solve_xformtoconstcoeff(
    a_coeff: &Expr,
    b_coeff: &Expr,
    c_coeff: &Expr,
    x: &str,
) -> Option<OdeSolution> {
    #[cfg(feature = "integrate")]
    {
        use crate::diff::differentiate;
        use crate::poly::ratsimp;
        let p = ratsimp(&Expr::div(b_coeff.clone(), a_coeff.clone())).ok()?;
        let q = ratsimp(&Expr::div(c_coeff.clone(), a_coeff.clone())).ok()?;
        if q.is_zero() || !q.variables().iter().any(|v| v == x) {
            return None;
        }
        let dq = differentiate(&q, x);
        let sq_q = crate::simp::simp(&match &q {
            Expr::Exp(arg) => Expr::exp(Expr::div((**arg).clone(), Expr::int(2))),
            Expr::Pow(base, exp)
                if matches!(exp.as_ref(), Expr::Const(r)
                    if Rat::is_integer(r)
                        && r.numer().to_i64().is_some_and(|n| n > 0 && n % 2 == 0)) =>
            {
                let half = match exp.as_ref() {
                    Expr::Const(r) => r.numer().to_i64().unwrap_or(2) / 2,
                    _ => 1,
                };
                if half == 1 {
                    base.as_ref().clone()
                } else {
                    Expr::pow(base.as_ref().clone(), Expr::int(half))
                }
            }
            _ => Expr::sqrt(q.clone()),
        });
        let denom = Expr::mul(Expr::int(2), Expr::mul(q.clone(), sq_q.clone()));
        let num = Expr::add(dq, Expr::mul(Expr::int(2), Expr::mul(p, q.clone())));
        let k_raw = Expr::div(num, denom);
        let k = crate::simp::simp(&ratsimp(&k_raw).unwrap_or(k_raw));
        if k.variables().iter().any(|v| v == x) {
            return None;
        }
        let z_expr = integrate_with_erf(&sq_q, x)?;
        let z_var = "__liouville_z";
        // Transformed ODE: d²y/dz² + k * dy/dz + y = 0
        let sol_z = solve_second(&Expr::int(1), &k, &Expr::int(1), z_var)?;
        let final_sol = super::ode::subst_var(&sol_z.solution, z_var, &z_expr);
        Some(OdeSolution::explicit(
            crate::simp::simp(&final_sol),
            constants2(),
            "xformtoconstcoeff",
        ))
    }
    #[cfg(not(feature = "integrate"))]
    {
        let _ = (a_coeff, b_coeff, c_coeff, x);
        None
    }
}

/// Solve nonlinear 2nd-order ODEs missing `y` (`freeofy`) or missing `x` (`freeofx`)
/// of the form `a*y'' + b*(y')^k = 0` (e.g., `x*y'' + (y')^2 = 0`, `y*y'' + (y')^2 = 0`,
/// `y'' + y*(y')^3 = 0`).
pub(crate) fn solve_nonlinear_second(ode: &Expr, y: &str, x: &str) -> Option<OdeSolution> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    #[cfg(feature = "integrate")]
    {
        use crate::integrate::{contains_integral, integrate};
        use crate::poly::ratsimp;

        fn is_y_deriv(e: &Expr, y: &str, x: &str, order: u8) -> bool {
            match order {
                1 => matches!(
                    e,
                    Expr::Derivative(inner, dv)
                        if matches!(inner.as_ref(), Expr::Var(v) if v == y)
                        && matches!(dv.as_ref(), Expr::Var(v) if v == x)
                ),
                2 => matches!(
                    e,
                    Expr::Derivative(inner, dv)
                        if matches!(dv.as_ref(), Expr::Var(v) if v == x)
                        && is_y_deriv(inner, y, x, 1)
                ),
                _ => false,
            }
        }
        fn collect_terms(e: &Expr, neg: bool, out: &mut Vec<Expr>) {
            match e {
                Expr::Add(a, b) => {
                    collect_terms(a, neg, out);
                    collect_terms(b, neg, out);
                }
                Expr::Sub(a, b) => {
                    collect_terms(a, neg, out);
                    collect_terms(b, !neg, out);
                }
                Expr::Neg(a) => collect_terms(a, !neg, out),
                _ if e.is_zero() => {}
                _ => out.push(if neg { Expr::neg(e.clone()) } else { e.clone() }),
            }
        }
        fn peel_order_factor(e: &Expr, y: &str, x: &str) -> Option<(u8, i64, Expr)> {
            // Returns (deriv_order (1 or 2), power, coeff_expr)
            if is_y_deriv(e, y, x, 2) {
                return Some((2, 1, Expr::int(1)));
            }
            if is_y_deriv(e, y, x, 1) {
                return Some((1, 1, Expr::int(1)));
            }
            if let Expr::Pow(base, exp) = e
                && let Expr::Const(r) = exp.as_ref()
                && Rat::is_integer(r)
                && let Some(k) = r.numer().to_i64()
                && k >= 2
                && is_y_deriv(base, y, x, 1)
            {
                return Some((1, k, Expr::int(1)));
            }
            match e {
                Expr::Neg(a) => {
                    let (o, k, c) = peel_order_factor(a, y, x)?;
                    Some((o, k, Expr::neg(c)))
                }
                Expr::Mul(a, b) => {
                    if let Some((o, k, c)) = peel_order_factor(a, y, x)
                        && !contains_any_deriv(b)
                    {
                        return Some((o, k, Expr::mul(c, (**b).clone())));
                    }
                    if let Some((o, k, c)) = peel_order_factor(b, y, x)
                        && !contains_any_deriv(a)
                    {
                        return Some((o, k, Expr::mul((**a).clone(), c)));
                    }
                    None
                }
                _ => None,
            }
        }
        fn contains_any_deriv(e: &Expr) -> bool {
            match e {
                Expr::Derivative(_, _) => true,
                Expr::Neg(a)
                | Expr::Sin(a)
                | Expr::Cos(a)
                | Expr::Tan(a)
                | Expr::Exp(a)
                | Expr::Ln(a)
                | Expr::Sqrt(a) => contains_any_deriv(a),
                Expr::Add(a, b)
                | Expr::Sub(a, b)
                | Expr::Mul(a, b)
                | Expr::Div(a, b)
                | Expr::Pow(a, b) => contains_any_deriv(a) || contains_any_deriv(b),
                _ => false,
            }
        }

        let mut terms = Vec::new();
        collect_terms(ode, false, &mut terms);
        if terms.len() != 2 {
            return None;
        }
        let (t1, t2) = (
            peel_order_factor(&terms[0], y, x)?,
            peel_order_factor(&terms[1], y, x)?,
        );
        let (a_coeff, b_coeff, k) = match (t1, t2) {
            ((2, 1, a), (1, k, b)) => (a, b, k),
            ((1, k, b), (2, 1, a)) => (a, b, k),
            _ => return None,
        };
        if k < 2 {
            return None;
        }
        let a_has_y = a_coeff.variables().iter().any(|v| v == y);
        let b_has_y = b_coeff.variables().iter().any(|v| v == y);
        let a_has_x = a_coeff.variables().iter().any(|v| v == x);
        let b_has_x = b_coeff.variables().iter().any(|v| v == x);

        // Case 1: freeofy -> a(x)*p' + b(x)*p^k = 0  =>  -dp/p^k = (b(x)/a(x)) dx
        // => 1/((k-1)*p^(k-1)) = ∫(b/a) dx + _C1
        if !a_has_y && !b_has_y {
            let ratio = ratsimp(&Expr::div(b_coeff, a_coeff)).ok()?;
            let int_r = crate::simp::simp(&integrate(&ratio, x));
            if contains_integral(&int_r) {
                return None;
            }
            if k == 2 {
                // p = 1 / (int_r + _C1)
                let p = Expr::div(Expr::int(1), Expr::add(int_r.clone(), Expr::var("_C1")));
                let y_int = integrate(&p, x);
                if !contains_integral(&y_int) {
                    return Some(OdeSolution::explicit(
                        crate::simp::simp(&Expr::add(y_int, Expr::var("_C2"))),
                        constants2(),
                        "freeofy",
                    ));
                }
                // Special case: ∫ 1/(ln(x) + _C1) dx = -exp(-_C1) * expintegral_e(1, -_C1 - ln(x))
                #[cfg(feature = "specfn")]
                if matches!(&int_r, Expr::Ln(arg) if matches!(arg.as_ref(), Expr::Var(v) if v == x))
                {
                    let c1 = Expr::var("_C1");
                    let c2 = Expr::var("_C2");
                    let ei = Expr::special_fn(
                        crate::specfn::SpecialFnKind::ExpIntegralE,
                        vec![
                            Expr::int(1),
                            Expr::sub(Expr::neg(c1.clone()), Expr::ln(Expr::var(x))),
                        ],
                    );
                    let sol = Expr::sub(c2, Expr::mul(Expr::exp(Expr::neg(c1)), ei));
                    return Some(OdeSolution::explicit(sol, constants2(), "freeofy"));
                }
            }
            return None;
        }

        // Case 2: freeofx -> a(y)*p*dp/dy + b(y)*p^k = 0  =>  dp/p^(k-1) = -(b(y)/a(y)) dy
        if !a_has_x && !b_has_x {
            let ratio = ratsimp(&Expr::neg(Expr::div(b_coeff, a_coeff))).ok()?;
            let int_r = crate::simp::simp(&integrate(&ratio, y));
            if contains_integral(&int_r) {
                return None;
            }
            if k == 2 {
                // dp/p = int(-b/a) dy  =>  p = _C1 * exp(int_r)  =>  ∫ exp(-int_r) dy / _C1 = x + _C2
                let inv_exp = crate::solve::ode_first::simplify_exp_ln(Expr::exp(Expr::neg(int_r)));
                let lhs_int = integrate(&inv_exp, y);
                if !contains_integral(&lhs_int) {
                    let lhs = crate::simp::simp(&Expr::div(lhs_int, Expr::var("_C1")));
                    let rhs = Expr::add(Expr::var(x), Expr::var("_C2"));
                    return Some(OdeSolution::implicit(lhs, rhs, constants2(), "freeofx"));
                }
            } else if k == 3 {
                // dp/p^2 = -(b/a) dy  =>  -1/p = int_r - _C1  =>  dx/dy = _C1 - int_r
                let dx_dy = Expr::sub(Expr::var("_C1"), int_r);
                let lhs_int = integrate(&dx_dy, y);
                if !contains_integral(&lhs_int) {
                    let lhs = crate::simp::simp(&lhs_int);
                    let rhs = Expr::add(Expr::var(x), Expr::var("_C2"));
                    return Some(OdeSolution::implicit(lhs, rhs, constants2(), "freeofx"));
                }
            }
        }
        None
    }
    #[cfg(not(feature = "integrate"))]
    {
        let _ = (ode, y, x);
        None
    }
}

/// Solve `a·y'' + b·y' + c·y = 0`.
pub(crate) fn solve_second(a: &Expr, b: &Expr, c: &Expr, x: &str) -> Option<OdeSolution> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    #[cfg(feature = "assume")]
    let bases = solve_second_bases(a, b, c, x, None);
    #[cfg(not(feature = "assume"))]
    let bases = solve_second_bases(a, b, c, x);
    let (y1, y2) = bases?;
    let disc = crate::poly::ratsimp(&Expr::sub(
        Expr::pow(b.clone(), Expr::int(2)),
        Expr::mul(Expr::int(4), Expr::mul(a.clone(), c.clone())),
    ))
    .unwrap_or_else(|_| {
        Expr::sub(
            Expr::pow(b.clone(), Expr::int(2)),
            Expr::mul(Expr::int(4), Expr::mul(a.clone(), c.clone())),
        )
    });
    if disc.is_zero() {
        let r = Expr::div(Expr::neg(b.clone()), Expr::mul(Expr::int(2), a.clone()));
        let e_rx = Expr::exp(Expr::mul(r, Expr::var(x)));
        let solution = Expr::add(
            Expr::mul(Expr::var("_C2"), Expr::mul(Expr::var(x), e_rx.clone())),
            Expr::mul(Expr::var("_C1"), e_rx),
        );
        return Some(OdeSolution::explicit(solution, constants2(), "constcoeff"));
    }
    let solution = Expr::add(
        Expr::mul(Expr::var("_C1"), y1),
        Expr::mul(Expr::var("_C2"), y2),
    );
    Some(OdeSolution::explicit(solution, constants2(), "constcoeff"))
}
