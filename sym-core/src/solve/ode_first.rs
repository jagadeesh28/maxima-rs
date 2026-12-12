//! First-order ODE solver: linear integrating factor, separable, and exact (Phase 30 / Phase 50).

use super::ode::OdeSolution;
use crate::expr::Expr;
#[cfg(feature = "integrate")]
use crate::integrate::{contains_integral, integrate};
#[cfg(feature = "integrate")]
use crate::poly::rat::ratsimp;
use num_traits::ToPrimitive;

/// Solve `a(x)·y' + b(x)·y = q(x)` for `y(x)`.
///
/// Uses closed-form `y = _C1·exp(-(b/a)·x)` when `a, b` are constant and `q == 0`,
/// and integrating factor `mu(x) = exp(∫ (b(x)/a(x)) dx)` in the general case.
pub(crate) fn solve_first_linear(a: &Expr, b: &Expr, q: &Expr, x: &str) -> Option<OdeSolution> {
    if a.is_zero() {
        return None;
    }
    let a_has_x = a.variables().iter().any(|v| v == x);
    let b_has_x = b.variables().iter().any(|v| v == x);
    if q.is_zero() && !a_has_x && !b_has_x {
        let rate = Expr::neg(Expr::div(b.clone(), a.clone()));
        if rate.is_zero() {
            return Some(OdeSolution::explicit(
                Expr::var("_C1"),
                vec!["_C1".to_string()],
                "linear",
            ));
        }
        let solution = Expr::mul(Expr::var("_C1"), Expr::exp(Expr::mul(rate, Expr::var(x))));
        return Some(OdeSolution::explicit(
            solution,
            vec!["_C1".to_string()],
            "linear",
        ));
    }

    #[cfg(feature = "integrate")]
    {
        let p = ratsimp(&Expr::div(b.clone(), a.clone()))
            .unwrap_or_else(|_| Expr::div(b.clone(), a.clone()));
        let int_p = if p.is_zero() {
            Expr::int(0)
        } else {
            let r = integrate(&p, x);
            if contains_integral(&r) {
                return None;
            }
            r
        };
        let mu = if int_p.is_zero() {
            Expr::int(1)
        } else {
            simplify_exp_ln(Expr::exp(int_p))
        };
        if q.is_zero() {
            let solution = Expr::div(Expr::var("_C1"), mu);
            return Some(OdeSolution::explicit(
                solution,
                vec!["_C1".to_string()],
                "linear",
            ));
        }
        let rhs_integrand = ratsimp(&Expr::div(Expr::mul(mu.clone(), q.clone()), a.clone()))
            .unwrap_or_else(|_| Expr::div(Expr::mul(mu.clone(), q.clone()), a.clone()));
        let int_rhs = integrate(&rhs_integrand, x);
        if contains_integral(&int_rhs) {
            return None;
        }
        let solution = Expr::div(Expr::add(Expr::var("_C1"), int_rhs), mu);
        Some(OdeSolution::explicit(
            solution,
            vec!["_C1".to_string()],
            "linear",
        ))
    }
    #[cfg(not(feature = "integrate"))]
    {
        let _ = x;
        None
    }
}

#[cfg(feature = "integrate")]
fn unwrap_ln_term(e: &Expr) -> Option<Expr> {
    match e {
        Expr::Ln(arg) => Some((**arg).clone()),
        Expr::Neg(inner) => unwrap_ln_term(inner).map(|a| Expr::pow(a, Expr::int(-1))),
        Expr::Mul(a, b) => {
            if a.is_one() {
                unwrap_ln_term(b)
            } else if b.is_one() {
                unwrap_ln_term(a)
            } else if let Expr::Const(r) = a.as_ref() {
                unwrap_ln_term(b).map(|arg| Expr::pow(arg, Expr::constant(r.clone())))
            } else if let Expr::Const(r) = b.as_ref() {
                unwrap_ln_term(a).map(|arg| Expr::pow(arg, Expr::constant(r.clone())))
            } else {
                None
            }
        }
        Expr::Div(a, b) => {
            if b.is_one() {
                unwrap_ln_term(a)
            } else if let Expr::Const(r) = b.as_ref() {
                let inv = num_rational::BigRational::from_integer(1.into()) / r;
                unwrap_ln_term(a).map(|arg| Expr::pow(arg, Expr::constant(inv)))
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(feature = "integrate")]
pub(crate) fn simplify_exp_ln(e: Expr) -> Expr {
    match e {
        Expr::Exp(inner) => match *inner {
            Expr::Add(a, b) => Expr::mul(
                simplify_exp_ln(Expr::exp(*a)),
                simplify_exp_ln(Expr::exp(*b)),
            ),
            Expr::Sub(a, b) => Expr::div(
                simplify_exp_ln(Expr::exp(*a)),
                simplify_exp_ln(Expr::exp(*b)),
            ),
            other => unwrap_ln_term(&other).unwrap_or_else(|| Expr::exp(other.clone())),
        },
        other => other,
    }
}

fn is_direct_yprime(e: &Expr, y: &str, x: &str) -> bool {
    matches!(
        e,
        Expr::Derivative(inner, var)
            if matches!(inner.as_ref(), Expr::Var(name) if name == y)
            && matches!(var.as_ref(), Expr::Var(name) if name == x)
    )
}

fn split_linear_y_term(e: &Expr, y: &str) -> Option<Expr> {
    match e {
        Expr::Mul(a, b) => {
            if matches!(a.as_ref(), Expr::Var(name) if name == y)
                && !b.variables().iter().any(|v| v == y)
            {
                Some((**b).clone())
            } else if matches!(b.as_ref(), Expr::Var(name) if name == y)
                && !a.variables().iter().any(|v| v == y)
            {
                Some((**a).clone())
            } else {
                None
            }
        }
        Expr::Var(name) if name == y => Some(Expr::int(1)),
        _ => None,
    }
}

fn split_power_y_rhs(e: &Expr, y: &str) -> Option<(Expr, i64)> {
    match e {
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Var(name) if name == y) => {
            let n = match exp.as_ref() {
                Expr::Const(r) if crate::rational::Rat::is_integer(r) => r.numer().to_i64(),
                _ => None,
            }?;
            Some((Expr::int(1), n))
        }
        Expr::Mul(a, b) => {
            if let Some((q, n)) = split_power_y_rhs(a, y)
                && !b.variables().iter().any(|v| v == y)
            {
                return Some((Expr::mul(q, (**b).clone()), n));
            }
            if let Some((q, n)) = split_power_y_rhs(b, y)
                && !a.variables().iter().any(|v| v == y)
            {
                return Some((Expr::mul((**a).clone(), q), n));
            }
            None
        }
        Expr::Div(a, b) => {
            if let Some((q, n)) = split_power_y_rhs(a, y)
                && !b.variables().iter().any(|v| v == y)
            {
                return Some((Expr::div(q, (**b).clone()), n));
            }
            None
        }
        _ => None,
    }
}

/// Solve $y' + P(x)y = Q(x)y^n$ by the Bernoulli substitution $v=y^{1-n}$.
pub(crate) fn solve_bernoulli(ode: &Expr, y: &str, x: &str) -> Option<OdeSolution> {
    let Expr::Sub(lhs, rhs) = ode else {
        return None;
    };
    let (derivative, remaining) = match lhs.as_ref() {
        Expr::Add(a, b) => {
            if is_direct_yprime(a, y, x) {
                (a.clone(), (**b).clone())
            } else if is_direct_yprime(b, y, x) {
                (b.clone(), (**a).clone())
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let _ = derivative;
    let p = split_linear_y_term(&remaining, y)?;
    let (q, n) = split_power_y_rhs(rhs, y)?;
    if n == 0 || n == 1 {
        return None;
    }

    let one_minus_n = 1 - n;
    let p_new = Expr::mul(Expr::int(one_minus_n), p);
    let q_new = Expr::mul(Expr::int(one_minus_n), q);
    let linear = solve_first_linear(&Expr::int(1), &p_new, &q_new, x)?;
    let exponent = Expr::div(Expr::int(1), Expr::int(one_minus_n));
    let solution = Expr::pow(linear.solution, exponent);
    let mut sol = OdeSolution::explicit(solution, vec!["_C1".to_string()], "bernoulli");
    sol.odeindex = Some(Expr::int(n));
    Some(sol)
}

/// Attempt separable (`y' - f(x)*g(y) = 0`) or exact (`M(x,y) + N(x,y)*y' = 0`) 1st-order ODEs.
pub(crate) fn solve_separable_or_exact(ode: &Expr, y: &str, x: &str) -> Option<OdeSolution> {
    #[cfg(feature = "integrate")]
    {
        let (m_expr, n_expr) = extract_pfaffian(ode, y, x)?;
        if n_expr.is_zero() {
            return None;
        }

        let ratio = ratsimp(&Expr::neg(Expr::div(m_expr.clone(), n_expr.clone())))
            .unwrap_or_else(|_| Expr::neg(Expr::div(m_expr.clone(), n_expr.clone())));
        if let Some((fx, gy)) = factor_separable(&ratio, y, x) {
            if gy.is_zero() {
                // continue to exact
            } else {
                let inv_gy = ratsimp(&Expr::div(Expr::int(1), gy.clone()))
                    .unwrap_or_else(|_| Expr::div(Expr::int(1), gy.clone()));
                let lhs = integrate(&inv_gy, y);
                let rhs = integrate(&fx, x);
                if !contains_integral(&lhs) && !contains_integral(&rhs) {
                    let lhs_simp = ratsimp(&lhs).unwrap_or(lhs);
                    let rhs_simp = ratsimp(&rhs).unwrap_or(rhs);
                    let (lhs_simp, rhs_simp) = if let Expr::Div(num, den) = &lhs_simp {
                        if matches!(den.as_ref(), Expr::Const(_)) {
                            (
                                (**num).clone(),
                                ratsimp(&Expr::mul((**den).clone(), rhs_simp.clone()))
                                    .unwrap_or_else(|_| Expr::mul((**den).clone(), rhs_simp)),
                            )
                        } else {
                            (lhs_simp, rhs_simp)
                        }
                    } else {
                        (lhs_simp, rhs_simp)
                    };
                    let implicit_rhs = Expr::add(rhs_simp, Expr::var("_C1"));
                    if matches!(&lhs_simp, Expr::Var(v) if v == y) {
                        return Some(OdeSolution::explicit(
                            implicit_rhs,
                            vec!["_C1".to_string()],
                            "separable",
                        ));
                    }
                    return Some(OdeSolution::implicit(
                        lhs_simp,
                        implicit_rhs,
                        vec!["_C1".to_string()],
                        "separable",
                    ));
                }
            }
        }

        let (m_des, n_des) = desimp_pfaffian(&m_expr, &n_expr);
        for (m, n) in [(&m_expr, &n_expr), (&m_des, &n_des)] {
            let dd = ratsimp(&Expr::sub(
                crate::diff::differentiate(m, y),
                crate::diff::differentiate(n, x),
            ))
            .unwrap_or_else(|_| {
                Expr::sub(
                    crate::diff::differentiate(m, y),
                    crate::diff::differentiate(n, x),
                )
            });
            if dd.is_zero() {
                if let Some(sol) = try_exact_with_potential(m, n, y, x, None) {
                    return Some(sol);
                }
                continue;
            }
            let b1 = ratsimp(&Expr::div(dd.clone(), n.clone()))
                .unwrap_or_else(|_| Expr::div(dd.clone(), n.clone()));
            if !b1.variables().iter().any(|v| v == y) {
                let int_b1 = integrate(&b1, x);
                if !contains_integral(&int_b1) {
                    let mu = simplify_exp_ln(Expr::exp(int_b1));
                    let mm = ratsimp(&Expr::mul(mu.clone(), (*m).clone()))
                        .unwrap_or_else(|_| Expr::mul(mu.clone(), (*m).clone()));
                    let nn = ratsimp(&Expr::mul(mu.clone(), (*n).clone()))
                        .unwrap_or_else(|_| Expr::mul(mu.clone(), (*n).clone()));
                    if let Some(sol) = try_exact_with_potential(&mm, &nn, y, x, Some(mu)) {
                        return Some(sol);
                    }
                }
            }
            let b2 = ratsimp(&Expr::div(dd.clone(), m.clone()))
                .unwrap_or_else(|_| Expr::div(dd.clone(), m.clone()));
            if !b2.variables().iter().any(|v| v == x) {
                let int_b2 = integrate(&Expr::neg(b2), y);
                if !contains_integral(&int_b2) {
                    let mu = simplify_exp_ln(Expr::exp(int_b2));
                    let mm = ratsimp(&Expr::mul(mu.clone(), (*m).clone()))
                        .unwrap_or_else(|_| Expr::mul(mu.clone(), (*m).clone()));
                    let nn = ratsimp(&Expr::mul(mu.clone(), (*n).clone()))
                        .unwrap_or_else(|_| Expr::mul(mu.clone(), (*n).clone()));
                    if let Some(sol) = try_exact_with_potential(&mm, &nn, y, x, Some(mu)) {
                        return Some(sol);
                    }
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

#[cfg(feature = "integrate")]
fn desimp_pfaffian(m: &Expr, n: &Expr) -> (Expr, Expr) {
    let rm = ratsimp(m).unwrap_or_else(|_| m.clone());
    let rn = ratsimp(n).unwrap_or_else(|_| n.clone());
    match (&rm, &rn) {
        (Expr::Div(num_m, den_m), Expr::Div(num_n, den_n)) => {
            if den_m == den_n {
                (expand_pfaffian(num_m), expand_pfaffian(num_n))
            } else {
                (
                    expand_pfaffian(&Expr::mul((**num_m).clone(), (**den_n).clone())),
                    expand_pfaffian(&Expr::mul((**num_n).clone(), (**den_m).clone())),
                )
            }
        }
        (Expr::Div(num_m, den_m), _) => (
            expand_pfaffian(num_m),
            expand_pfaffian(&Expr::mul(rn.clone(), (**den_m).clone())),
        ),
        (_, Expr::Div(num_n, den_n)) => (
            expand_pfaffian(&Expr::mul(rm.clone(), (**den_n).clone())),
            expand_pfaffian(num_n),
        ),
        _ => (expand_pfaffian(&rm), expand_pfaffian(&rn)),
    }
}

#[cfg(feature = "integrate")]
fn expand_pfaffian(e: &Expr) -> Expr {
    crate::poly::expand(e)
}

#[cfg(feature = "integrate")]
fn try_exact_with_potential(
    m: &Expr,
    n: &Expr,
    y: &str,
    x: &str,
    intfactor: Option<Expr>,
) -> Option<OdeSolution> {
    let phi_x = integrate(m, x);
    if !contains_integral(&phi_x) {
        let rem = ratsimp(&Expr::sub(n.clone(), crate::diff::differentiate(&phi_x, y)))
            .unwrap_or_else(|_| Expr::sub(n.clone(), crate::diff::differentiate(&phi_x, y)));
        if rem.is_zero() {
            let mut sol =
                OdeSolution::implicit(phi_x, Expr::var("_C1"), vec!["_C1".to_string()], "exact");
            sol.intfactor = intfactor;
            return Some(sol);
        }
        let phi_y = integrate(&rem, y);
        if !contains_integral(&phi_y) {
            let mut sol = OdeSolution::implicit(
                ratsimp(&Expr::add(phi_x, phi_y))
                    .unwrap_or_else(|_| Expr::add(integrate(m, x), integrate(&rem, y))),
                Expr::var("_C1"),
                vec!["_C1".to_string()],
                "exact",
            );
            sol.intfactor = intfactor;
            return Some(sol);
        }
    }

    let phi_y = integrate(n, y);
    if contains_integral(&phi_y) {
        return None;
    }
    let rem = ratsimp(&Expr::sub(m.clone(), crate::diff::differentiate(&phi_y, x)))
        .unwrap_or_else(|_| Expr::sub(m.clone(), crate::diff::differentiate(&phi_y, x)));
    let phi_x = if rem.is_zero() {
        Expr::int(0)
    } else {
        let r = integrate(&rem, x);
        if contains_integral(&r) {
            return None;
        }
        r
    };
    let mut sol = OdeSolution::implicit(
        ratsimp(&Expr::add(phi_x.clone(), phi_y.clone()))
            .unwrap_or_else(|_| Expr::add(phi_x.clone(), phi_y.clone())),
        Expr::var("_C1"),
        vec!["_C1".to_string()],
        "exact",
    );
    sol.intfactor = intfactor;
    Some(sol)
}

#[cfg(feature = "integrate")]
fn is_yprime(e: &Expr, y: &str, x: &str) -> bool {
    matches!(e, Expr::Derivative(inner, var)
        if matches!(inner.as_ref(), Expr::Var(yn) if yn == y)
        && matches!(var.as_ref(), Expr::Var(xn) if xn == x))
}

#[cfg(feature = "integrate")]
fn extract_pfaffian(ode: &Expr, y: &str, x: &str) -> Option<(Expr, Expr)> {
    match ode {
        Expr::Add(a, b) => {
            let (ma, na) = extract_pfaffian(a, y, x)?;
            let (mb, nb) = extract_pfaffian(b, y, x)?;
            Some((Expr::add(ma, mb), Expr::add(na, nb)))
        }
        Expr::Sub(a, b) => {
            let (ma, na) = extract_pfaffian(a, y, x)?;
            let (mb, nb) = extract_pfaffian(b, y, x)?;
            Some((Expr::sub(ma, mb), Expr::sub(na, nb)))
        }
        Expr::Neg(a) => {
            let (ma, na) = extract_pfaffian(a, y, x)?;
            Some((Expr::neg(ma), Expr::neg(na)))
        }
        Expr::Mul(a, b) => {
            if is_yprime(a, y, x) && !has_derivative(b) {
                return Some((Expr::int(0), (**b).clone()));
            }
            if is_yprime(b, y, x) && !has_derivative(a) {
                return Some((Expr::int(0), (**a).clone()));
            }
            if !has_derivative(ode) {
                Some((ode.clone(), Expr::int(0)))
            } else {
                None
            }
        }
        e if is_yprime(e, y, x) => Some((Expr::int(0), Expr::int(1))),
        e if !has_derivative(e) => Some((e.clone(), Expr::int(0))),
        _ => None,
    }
}

#[cfg(feature = "integrate")]
fn has_derivative(e: &Expr) -> bool {
    match e {
        Expr::Derivative(_, _) => true,
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            has_derivative(a) || has_derivative(b)
        }
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a) => has_derivative(a),
        _ => false,
    }
}

#[cfg(feature = "integrate")]
fn factor_separable(e: &Expr, y: &str, x: &str) -> Option<(Expr, Expr)> {
    let has_x = e.variables().iter().any(|v| v == x);
    let has_y = e.variables().iter().any(|v| v == y);
    if !has_x {
        return Some((Expr::int(1), e.clone()));
    }
    if !has_y {
        return Some((e.clone(), Expr::int(1)));
    }
    match e {
        Expr::Mul(a, b) => {
            let ax = a.variables().iter().any(|v| v == x);
            let ay = a.variables().iter().any(|v| v == y);
            let bx = b.variables().iter().any(|v| v == x);
            let by = b.variables().iter().any(|v| v == y);
            if !ay && !bx {
                return Some(((**a).clone(), (**b).clone()));
            }
            if !ax && !by {
                return Some(((**b).clone(), (**a).clone()));
            }
            None
        }
        Expr::Div(a, b) => {
            let ax = a.variables().iter().any(|v| v == x);
            let ay = a.variables().iter().any(|v| v == y);
            let bx = b.variables().iter().any(|v| v == x);
            let by = b.variables().iter().any(|v| v == y);
            if !ay && !bx {
                return Some(((**a).clone(), Expr::div(Expr::int(1), (**b).clone())));
            }
            if !ax && !by {
                return Some((Expr::div(Expr::int(1), (**b).clone()), (**a).clone()));
            }
            None
        }
        _ => None,
    }
}
