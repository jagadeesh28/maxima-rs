//! Second-order constant-coefficient linear ODE solver (Phase 30 / Phase 50).

use super::ode::OdeSolution;
use crate::expr::Expr;
use crate::poly::expand;
use crate::rational::{BigRational, Rat};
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

pub(crate) fn solve_exact2(a1: &Expr, a2: &Expr, a3: &Expr, x: &str) -> Option<OdeSolution> {
    let residual_expr = Expr::add(
        Expr::sub(
            crate::diff::differentiate(&crate::diff::differentiate(a1, x), x),
            crate::diff::differentiate(a2, x),
        ),
        a3.clone(),
    );
    let residual = crate::poly::ratsimp(&residual_expr).unwrap_or_else(|_| residual_expr);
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
pub(crate) fn solve_second_bases(a: &Expr, b: &Expr, c: &Expr, x: &str) -> Option<(Expr, Expr)> {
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
        match Assumptions::new().csign(&disc) {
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
                if monomial_coefficient(p, x, degree).is_some() {
                    if monomial_coefficient(p, x, degree).unwrap().is_one() {
                        return monomial_coefficient(q, x, 0);
                    }
                }
                if monomial_coefficient(q, x, degree).is_some() {
                    if monomial_coefficient(q, x, degree).unwrap().is_one() {
                        return monomial_coefficient(p, x, 0);
                    }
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
    if monomial_coefficient(a_coeff, x, 2)? != Expr::int(1)
        || monomial_coefficient(b_coeff, x, 1)? != Expr::int(1)
    {
        return None;
    }
    let (x2, nu_sq) = match c_coeff {
        Expr::Sub(a, b) => (a.clone(), b.clone()),
        Expr::Add(a, b) => {
            if let Expr::Neg(inner) = b.as_ref() {
                (a.clone(), inner.clone())
            } else {
                (a.clone(), Box::new(Expr::neg((**b).clone())))
            }
        }
        _ => return None,
    };
    if !matches!(x2.as_ref(), Expr::Pow(base, exp)
        if matches!(base.as_ref(), Expr::Var(v) if v == x)
            && matches!(exp.as_ref(), Expr::Const(r) if r.numer().to_i64() == Some(2)))
    {
        return None;
    }
    let xv = Expr::var(x);

    let is_quarter = match nu_sq.as_ref() {
        Expr::Const(r) => r.numer().to_i64() == Some(1) && r.denom().to_i64() == Some(4),
        Expr::Div(n, d) => {
            n.is_one() && matches!(d.as_ref(), Expr::Const(r) if r.numer().to_i64()==Some(4))
        }
        _ => false,
    };
    if is_quarter {
        let inv_sqrt_x = Expr::div(Expr::int(1), Expr::sqrt(xv.clone()));
        let y1 = Expr::mul(Expr::sin(xv.clone()), inv_sqrt_x.clone());
        let y2 = Expr::mul(Expr::cos(xv), inv_sqrt_x);
        return Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(Expr::var("_C1"), y1),
                Expr::mul(Expr::var("_C2"), y2),
            ),
            constants2(),
            "bessel",
        ));
    }

    let nu = if let Some(r) = eval_rational_const(nu_sq.as_ref()) {
        let n = r.numer();
        let d = r.denom();
        let nf = n.to_string().parse::<f64>().ok();
        let df = d.to_string().parse::<f64>().ok();
        if let (Some(nf), Some(df)) = (nf, df) {
            let root = (nf / df).sqrt();
            let rounded = root.round();
            let nr = n.to_string().parse::<i64>().ok();
            let dr = d.to_string().parse::<i64>().ok();
            if let (Some(nr), Some(dr)) = (nr, dr) {
                let ns = (nr as f64).sqrt().round();
                let ds = (dr as f64).sqrt().round();
                if ns * ns == nr as f64 && ds * ds == dr as f64 {
                    Expr::constant(Rat::from_int(ns as i64) / Rat::from_int(ds as i64))
                } else if (root - rounded).abs() < 1e-12 {
                    Expr::constant(Rat::from_int(rounded as i64))
                } else {
                    Expr::sqrt(Expr::constant(r))
                }
            } else {
                Expr::sqrt(Expr::constant(r))
            }
        } else {
            Expr::sqrt(Expr::constant(r))
        }
    } else if let Expr::Pow(base, exp) = nu_sq.as_ref()
        && matches!(exp.as_ref(), Expr::Const(r) if r.numer().to_i64() == Some(2))
    {
        base.as_ref().clone()
    } else {
        Expr::sqrt(nu_sq.as_ref().clone())
    };

    let neg_nu = Expr::neg(nu.clone());
    if eval_rational_const(&nu) == Some(Rat::from_int(1) / Rat::from_int(2)) {
        let inv_sqrt_x = Expr::div(Expr::int(1), Expr::sqrt(xv.clone()));
        let y1 = Expr::mul(Expr::sin(xv.clone()), inv_sqrt_x.clone());
        let y2 = Expr::mul(Expr::cos(xv), inv_sqrt_x);
        return Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(Expr::var("_C1"), y1),
                Expr::mul(Expr::var("_C2"), y2),
            ),
            constants2(),
            "bessel",
        ));
    }
    #[cfg(feature = "assume")]
    let is_integer_order = assumptions.is_some_and(|ctx| {
        ctx.has_property(&nu, crate::assume::PropertyKind::Integer)
            == crate::assume::PredicateResult::True
    });
    #[cfg(not(feature = "assume"))]
    let is_integer_order = false;
    let integer_order = is_integer_order || matches!(&nu, Expr::Const(r) if r.denom().is_one());
    let y1 = Expr::bessel_j(nu.clone(), xv.clone());
    let y2 = if integer_order || nu.is_one() || nu.is_zero() {
        Expr::bessel_y(nu.clone(), xv.clone())
    } else {
        Expr::bessel_j(neg_nu.clone(), xv.clone())
    };
    let (c1, c2) = if integer_order {
        (Expr::var("_C1"), Expr::var("_C2"))
    } else {
        (Expr::var("_C1"), Expr::var("_C2"))
    };
    if !integer_order {
        return Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(c2, Expr::bessel_j(neg_nu, xv.clone())),
                Expr::mul(c1, Expr::bessel_j(nu, xv.clone())),
            ),
            constants2(),
            "bessel",
        ));
    }
    Some(OdeSolution::explicit(
        Expr::add(Expr::mul(c1, y1), Expr::mul(c2, y2)),
        constants2(),
        "bessel",
    ))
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
    let (a_r, b_r, c_r) = match (&a, &b, &c) {
        (Expr::Const(ar), Expr::Const(br), Expr::Const(cr)) => (ar, br, cr),
        _ => return None,
    };
    let char_a = a_r.clone();
    let char_b = b_r.clone() - a_r.clone();
    let char_c = c_r.clone();
    let disc = char_b.clone() * char_b.clone() - char_a.clone() * char_c.clone() * Rat::from_int(4);
    let dn = disc.numer().abs();
    let dd = disc.denom().abs();
    let dn_f = dn.to_string().parse::<f64>().ok()?;
    let dd_f = dd.to_string().parse::<f64>().ok()?;
    let sq = (dn_f / dd_f).sqrt();
    let ri = sq.round();
    if (sq - ri).abs() > 1e-12 {
        return None;
    }
    if ri == 0.0 {
        let r = -char_b.clone() / (char_a.clone() * Rat::from_int(2));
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
    let ri_r = Rat::from_int(ri as i64);
    let r1 = (-char_b.clone() + ri_r.clone()) / (char_a.clone() * Rat::from_int(2));
    let r2 = (-char_b - ri_r) / (char_a * Rat::from_int(2));
    if r1 == Rat::from_int(1) && r2 == Rat::from_int(-1) {
        let half_neg = Rat::from_int(-1) / Rat::from_int(2);
        return Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(
                    Expr::var("_C1"),
                    Expr::mul(
                        Expr::constant(half_neg),
                        Expr::pow(Expr::var(x), Expr::int(-1)),
                    ),
                ),
                Expr::mul(Expr::var("_C2"), Expr::pow(Expr::var(x), Expr::int(1))),
            ),
            constants2(),
            "euler",
        ));
    }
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

/// Solve `a·y'' + b·y' + c·y = 0`.
pub(crate) fn solve_second(a: &Expr, b: &Expr, c: &Expr, x: &str) -> Option<OdeSolution> {
    let (y1, y2) = solve_second_bases(a, b, c, x)?;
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
