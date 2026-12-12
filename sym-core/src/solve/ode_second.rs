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

/// Solve `a·y'' + b·y' + c·y = 0`.
pub(crate) fn solve_second(a: &Expr, b: &Expr, c: &Expr, x: &str) -> Option<OdeSolution> {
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
