//! First-order ODE solver: linear integrating factor, separable, and exact (Phase 30 / Phase 50).

use super::ode::OdeSolution;
use crate::expr::Expr;
#[cfg(feature = "integrate")]
use crate::integrate::{contains_integral, integrate};
#[cfg(feature = "integrate")]
use crate::poly::rat::ratsimp;
use num_traits::ToPrimitive;

/// Substitute `gamma_incomplete(1, z) -> exp(-z)` (exact identity, DLMF 8.4.5).
#[cfg(feature = "integrate")]
fn simplify_gamma_inc_one(e: &Expr) -> Expr {
    match e {
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(crate::specfn::SpecialFnKind::GammaIncomplete, args)
            if args.len() == 2 && crate::simp::simp(&args[0]).is_one() =>
        {
            Expr::exp(crate::simp::simp(&Expr::neg(args[1].clone())))
        }
        Expr::Neg(a) => Expr::neg(simplify_gamma_inc_one(a)),
        Expr::Add(a, b) => Expr::add(simplify_gamma_inc_one(a), simplify_gamma_inc_one(b)),
        Expr::Sub(a, b) => Expr::sub(simplify_gamma_inc_one(a), simplify_gamma_inc_one(b)),
        Expr::Mul(a, b) => Expr::mul(simplify_gamma_inc_one(a), simplify_gamma_inc_one(b)),
        Expr::Div(a, b) => Expr::div(simplify_gamma_inc_one(a), simplify_gamma_inc_one(b)),
        Expr::Pow(a, b) => Expr::pow(simplify_gamma_inc_one(a), simplify_gamma_inc_one(b)),
        _ => e.clone(),
    }
}

/// Helper: recognize exact `c * u'(x) * exp(u(x))` -> `c * exp(u(x))`.
#[cfg(feature = "integrate")]
fn try_integrate_exp_chain(expr: &Expr, x: &str) -> Option<Expr> {
    fn collect_exps(e: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Exp(arg) => out.push((**arg).clone()),
            Expr::Mul(a, b) => {
                collect_exps(a, out);
                collect_exps(b, out);
            }
            Expr::Div(a, _) => collect_exps(a, out),
            Expr::Neg(a) => collect_exps(a, out),
            _ => {}
        }
    }
    let mut exps = Vec::new();
    collect_exps(expr, &mut exps);
    for u in exps {
        let du = crate::diff::differentiate(&u, x);
        if du.is_zero() {
            continue;
        }
        let target = Expr::mul(du, Expr::exp(u.clone()));
        let ratio = crate::simp::simp(
            &ratsimp(&Expr::div(expr.clone(), target)).unwrap_or_else(|_| Expr::int(0)),
        );
        if !ratio.is_zero() && !ratio.variables().iter().any(|v| v == x) {
            return Some(crate::simp::simp(&Expr::mul(ratio, Expr::exp(u))));
        }
    }
    None
}

/// Helper: integrate `rhs_integrand` with fallback to:
/// 1) exact chain rule `c * u'(x) * exp(u(x)) -> c * exp(u(x))`,
/// 2) `gamma_incomplete(1, z) -> exp(-z)` simplification,
/// 3) expanding `ratsimp` and integrating term-by-term,
/// 4) exact closed forms for `c * exp(a*x) * sin(b*x)` and `c * exp(a*x) * cos(b*x)`.
#[cfg(feature = "integrate")]
fn integrate_ode_rhs(expr: &Expr, x: &str) -> Option<Expr> {
    let simp_e = crate::simp::simp(expr);
    if let Some(chain) = try_integrate_exp_chain(&simp_e, x) {
        return Some(chain);
    }
    let direct = simplify_gamma_inc_one(&integrate(expr, x));
    if !contains_integral(&direct) {
        return Some(crate::simp::simp(&direct));
    }
    let direct2 = simplify_gamma_inc_one(&integrate(&simp_e, x));
    if !contains_integral(&direct2) {
        return Some(crate::simp::simp(&direct2));
    }
    // Check c * exp(a*x) * sin(b*x) or cos(b*x).
    fn extract_lin(e: &Expr, x: &str) -> Option<Expr> {
        match e {
            Expr::Var(v) if v == x => Some(Expr::int(1)),
            Expr::Neg(a) => extract_lin(a, x).map(Expr::neg),
            Expr::Mul(a, b) => {
                if matches!(a.as_ref(), Expr::Var(v) if v == x)
                    && !b.variables().iter().any(|v| v == x)
                {
                    Some(b.as_ref().clone())
                } else if matches!(b.as_ref(), Expr::Var(v) if v == x)
                    && !a.variables().iter().any(|v| v == x)
                {
                    Some(a.as_ref().clone())
                } else {
                    None
                }
            }
            _ => None,
        }
    }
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
    let mut factors = Vec::new();
    flatten_mul(&simp_e, &mut factors);
    let mut consts = Vec::new();
    let mut exp_a: Option<Expr> = None;
    let mut trig: Option<(bool, Expr)> = None; // (is_sin, b)
    let mut ok = true;
    for f in factors {
        if !f.variables().iter().any(|v| v == x) {
            consts.push(f);
        } else if exp_a.is_none()
            && let Expr::Exp(arg) = &f
            && let Some(a) = extract_lin(arg, x)
        {
            exp_a = Some(a);
        } else if trig.is_none()
            && let Expr::Sin(arg) = &f
            && let Some(b) = extract_lin(arg, x)
        {
            trig = Some((true, b));
        } else if trig.is_none()
            && let Expr::Cos(arg) = &f
            && let Some(b) = extract_lin(arg, x)
        {
            trig = Some((false, b));
        } else {
            ok = false;
            break;
        }
    }
    if ok && let (Some(a), Some((is_sin, b))) = (exp_a, trig) {
        let coeff = consts
            .into_iter()
            .reduce(Expr::mul)
            .unwrap_or_else(|| Expr::int(1));
        let denom = crate::simp::simp(&Expr::add(
            Expr::pow(a.clone(), Expr::int(2)),
            Expr::pow(b.clone(), Expr::int(2)),
        ));
        if !denom.is_zero() {
            let bx = Expr::mul(b.clone(), Expr::var(x));
            let ax = Expr::mul(a.clone(), Expr::var(x));
            let inner = if is_sin {
                // ∫ exp(ax) sin(bx) dx = exp(ax) * (a*sin(bx) - b*cos(bx)) / (a^2 + b^2)
                Expr::sub(
                    Expr::mul(a, Expr::sin(bx.clone())),
                    Expr::mul(b, Expr::cos(bx)),
                )
            } else {
                // ∫ exp(ax) cos(bx) dx = exp(ax) * (a*cos(bx) + b*sin(bx)) / (a^2 + b^2)
                Expr::add(
                    Expr::mul(a, Expr::cos(bx.clone())),
                    Expr::mul(b, Expr::sin(bx)),
                )
            };
            return Some(crate::simp::simp(&Expr::div(
                Expr::mul(coeff, Expr::mul(Expr::exp(ax), inner)),
                denom,
            )));
        }
    }

    // Try expanding sum/diff and integrating term-by-term.
    let exp_e = crate::poly::expand(&ratsimp(&simp_e).unwrap_or(simp_e));
    if matches!(&exp_e, Expr::Add(_, _) | Expr::Sub(_, _)) {
        match exp_e {
            Expr::Add(a, b) => {
                let ia = integrate_ode_rhs(&a, x)?;
                let ib = integrate_ode_rhs(&b, x)?;
                return Some(crate::simp::simp(&Expr::add(ia, ib)));
            }
            Expr::Sub(a, b) => {
                let ia = integrate_ode_rhs(&a, x)?;
                let ib = integrate_ode_rhs(&b, x)?;
                return Some(crate::simp::simp(&Expr::sub(ia, ib)));
            }
            _ => {}
        }
    }
    None
}

/// Solve `a(x)·y' + b(x)·y = q(x)` for `y(x)`.
///
/// Uses closed-form `y = _C1·exp(-(b/a)·x)` when `a, b` are constant and `q == 0`,
/// and integrating factor `mu(x) = exp(∫ (b(x)/a(x)) dx)` in the general case.
pub(crate) fn solve_first_linear(a: &Expr, b: &Expr, q: &Expr, x: &str) -> Option<OdeSolution> {
    if crate::cancel::is_cancelled() || a.is_zero() {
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
            crate::simp::simp(&r)
        };
        let mu = if int_p.is_zero() {
            Expr::int(1)
        } else {
            crate::simp::simp(&simplify_exp_ln(Expr::exp(int_p)))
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
        let int_rhs = integrate_ode_rhs(&rhs_integrand, x)?;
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
        Expr::Neg(inner) => split_linear_y_term(inner, y).map(Expr::neg),
        Expr::Mul(a, b) => {
            if matches!(a.as_ref(), Expr::Var(name) if name == y)
                && !b.variables().iter().any(|v| v == y)
            {
                Some((**b).clone())
            } else if matches!(b.as_ref(), Expr::Var(name) if name == y)
                && !a.variables().iter().any(|v| v == y)
            {
                Some((**a).clone())
            } else if !a.variables().iter().any(|v| v == y) {
                split_linear_y_term(b, y).map(|c| Expr::mul((**a).clone(), c))
            } else if !b.variables().iter().any(|v| v == y) {
                split_linear_y_term(a, y).map(|c| Expr::mul(c, (**b).clone()))
            } else {
                None
            }
        }
        Expr::Div(a, b) if !b.variables().iter().any(|v| v == y) => {
            split_linear_y_term(a, y).map(|c| Expr::div(c, (**b).clone()))
        }
        Expr::Var(name) if name == y => Some(Expr::int(1)),
        _ => None,
    }
}

fn split_power_y_rhs(e: &Expr, y: &str) -> Option<(Expr, i64)> {
    match e {
        Expr::Neg(inner) => split_power_y_rhs(inner, y).map(|(q, n)| (Expr::neg(q), n)),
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
    if crate::cancel::is_cancelled() {
        return None;
    }
    fn collect_sum(e: &Expr, neg: bool, out: &mut Vec<Expr>) {
        match e {
            Expr::Add(a, b) => {
                collect_sum(a, neg, out);
                collect_sum(b, neg, out);
            }
            Expr::Sub(a, b) => {
                collect_sum(a, neg, out);
                collect_sum(b, !neg, out);
            }
            Expr::Neg(a) => collect_sum(a, !neg, out),
            _ if e.is_zero() => {}
            _ => out.push(if neg { Expr::neg(e.clone()) } else { e.clone() }),
        }
    }
    let mut terms = Vec::new();
    collect_sum(ode, false, &mut terms);
    if terms.len() != 3 {
        return None;
    }
    // Find y' term, linear-in-y term P(x)*y, and power-in-y term -Q(x)*y^n (n != 0, 1).
    let mut dy_idx = None;
    let mut dy_coeff = Expr::int(1);
    for (i, t) in terms.iter().enumerate() {
        if is_direct_yprime(t, y, x) {
            dy_idx = Some(i);
            break;
        }
        if let Expr::Neg(inner) = t
            && is_direct_yprime(inner, y, x)
        {
            dy_idx = Some(i);
            dy_coeff = Expr::int(-1);
            break;
        }
    }
    let dy_i = dy_idx?;
    let mut rest: Vec<Expr> = terms
        .into_iter()
        .enumerate()
        .filter(|(i, _)| *i != dy_i)
        .map(|(_, t)| t)
        .collect();
    if rest.len() != 2 {
        return None;
    }
    // Try both orderings for (P(x)*y, -Q(x)*y^n).
    let (p_raw, q_raw, n) = if let (Some(p), Some((q, n))) = (
        split_linear_y_term(&rest[0], y),
        split_power_y_rhs(&Expr::neg(rest[1].clone()), y),
    ) {
        (p, q, n)
    } else if let (Some(p), Some((q, n))) = (
        split_linear_y_term(&rest[1], y),
        split_power_y_rhs(&Expr::neg(rest[0].clone()), y),
    ) {
        (p, q, n)
    } else {
        rest.clear();
        return None;
    };
    if n == 0 || n == 1 {
        return None;
    }
    let p = crate::simp::simp(&Expr::div(p_raw, dy_coeff.clone()));
    let q = crate::simp::simp(&Expr::div(q_raw, dy_coeff));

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
    if crate::cancel::is_cancelled() {
        return None;
    }
    #[cfg(feature = "integrate")]
    {
        let (m_expr, n_expr) = extract_pfaffian(ode, y, x)?;
        if n_expr.is_zero() {
            return None;
        }

        // Check separable first (matching `ode2.mac` for `(3x^2+4x+2)=(2y-1)y'` -> separable),
        // then exact / integrating-factor.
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
                    // Clear common positive integer denominator across lhs = rhs
                    // (e.g. (y^2 - y)/2 = (x^3 + 2x^2 + 2x)/2 + %c => y^2 - y = x^3 + 2x^2 + 2x + %c).
                    fn lcm_bi(
                        a: &num_bigint::BigInt,
                        b: &num_bigint::BigInt,
                    ) -> num_bigint::BigInt {
                        let zero = num_bigint::BigInt::from(0);
                        if *a == zero || *b == zero {
                            return num_bigint::BigInt::from(1);
                        }
                        let mut x = num_traits::Signed::abs(a);
                        let mut y = num_traits::Signed::abs(b);
                        while y != zero {
                            let r = &x % &y;
                            x = y;
                            y = r;
                        }
                        (num_traits::Signed::abs(a) / x) * num_traits::Signed::abs(b)
                    }
                    fn lcm_int_denom(e: &Expr) -> num_bigint::BigInt {
                        match e {
                            Expr::Const(r) => r.denom().clone(),
                            Expr::Div(_, d) => {
                                if let Expr::Const(r) = d.as_ref()
                                    && crate::rational::Rat::is_integer(r)
                                {
                                    num_traits::Signed::abs(&r.to_integer())
                                } else {
                                    1.into()
                                }
                            }
                            Expr::Neg(a) => lcm_int_denom(a),
                            Expr::Add(a, b) | Expr::Sub(a, b) => {
                                lcm_bi(&lcm_int_denom(a), &lcm_int_denom(b))
                            }
                            Expr::Mul(a, b) => lcm_bi(&lcm_int_denom(a), &lcm_int_denom(b)),
                            _ => 1.into(),
                        }
                    }
                    let common_d = lcm_bi(&lcm_int_denom(&lhs_simp), &lcm_int_denom(&rhs_simp));
                    let (lhs_simp, rhs_simp) = if common_d > 1.into() {
                        let scale =
                            Expr::constant(num_rational::BigRational::from_integer(common_d));
                        (
                            crate::simp::simp(&crate::poly::expand(&Expr::mul(
                                scale.clone(),
                                lhs_simp,
                            ))),
                            crate::simp::simp(&crate::poly::expand(&Expr::mul(scale, rhs_simp))),
                        )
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
                let int_b1 = crate::simp::simp(&integrate(&b1, x));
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
                let int_b2 = crate::simp::simp(&integrate(&Expr::neg(b2), y));
                if !contains_integral(&int_b2) {
                    let mu = simplify_exp_ln(Expr::exp(int_b2));
                    let mm = combine_exp_products(&crate::poly::expand(&Expr::mul(
                        mu.clone(),
                        (*m).clone(),
                    )));
                    let nn = combine_exp_products(&crate::poly::expand(&Expr::mul(
                        mu.clone(),
                        (*n).clone(),
                    )));
                    let mm = crate::simp::simp(&ratsimp(&mm).unwrap_or(mm));
                    let nn = crate::simp::simp(&ratsimp(&nn).unwrap_or(nn));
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
pub(crate) fn combine_exp_products(e: &Expr) -> Expr {
    fn flat_mul(ex: &Expr, out: &mut Vec<Expr>) {
        match ex {
            Expr::Mul(a, b) => {
                flat_mul(a, out);
                flat_mul(b, out);
            }
            Expr::Div(a, b) => {
                flat_mul(a, out);
                out.push(Expr::div(Expr::int(1), (**b).clone()));
            }
            Expr::Pow(b, e) if matches!(e.as_ref(), Expr::Const(r) if r == &num_rational::BigRational::from_integer((-1).into())) =>
            {
                out.push(Expr::div(Expr::int(1), (**b).clone()));
            }
            Expr::Neg(a) => {
                out.push(Expr::int(-1));
                flat_mul(a, out);
            }
            _ => out.push(ex.clone()),
        }
    }
    match e {
        Expr::Add(a, b) => Expr::add(combine_exp_products(a), combine_exp_products(b)),
        Expr::Sub(a, b) => Expr::sub(combine_exp_products(a), combine_exp_products(b)),
        Expr::Neg(a) => Expr::neg(combine_exp_products(a)),
        Expr::Div(num, den) => {
            let n_exp = crate::poly::expand(&combine_exp_products(num));
            match &n_exp {
                Expr::Add(a, b) => Expr::add(
                    combine_exp_products(&Expr::div((**a).clone(), (**den).clone())),
                    combine_exp_products(&Expr::div((**b).clone(), (**den).clone())),
                ),
                Expr::Sub(a, b) => Expr::sub(
                    combine_exp_products(&Expr::div((**a).clone(), (**den).clone())),
                    combine_exp_products(&Expr::div((**b).clone(), (**den).clone())),
                ),
                _ => crate::simp::simp(&Expr::div(n_exp, combine_exp_products(den))),
            }
        }
        Expr::Mul(_, _) => {
            let mut fs = Vec::new();
            flat_mul(e, &mut fs);
            let mut non_exp = Vec::new();
            let mut exp_sum: Option<Expr> = None;
            let mut dens = Vec::new();
            for f in fs {
                if let Expr::Exp(arg) = f {
                    exp_sum = Some(match exp_sum {
                        None => *arg,
                        Some(prev) => Expr::add(prev, *arg),
                    });
                } else if let Expr::Div(n, d) = &f
                    && n.is_one()
                {
                    dens.push((**d).clone());
                } else {
                    non_exp.push(combine_exp_products(&f));
                }
            }
            if let Some(es) = exp_sum {
                let s = crate::simp::simp(&es);
                if !s.is_zero() {
                    non_exp.push(Expr::exp(s));
                }
            }
            let num_part = crate::simp::simp(
                &non_exp
                    .into_iter()
                    .reduce(Expr::mul)
                    .unwrap_or_else(|| Expr::int(1)),
            );
            if dens.is_empty() {
                num_part
            } else {
                let den_part = crate::simp::simp(
                    &dens
                        .into_iter()
                        .reduce(Expr::mul)
                        .unwrap_or_else(|| Expr::int(1)),
                );
                let dist = crate::poly::expand(&num_part);
                match &dist {
                    Expr::Add(a, b) => Expr::add(
                        combine_exp_products(&Expr::div((**a).clone(), den_part.clone())),
                        combine_exp_products(&Expr::div((**b).clone(), den_part)),
                    ),
                    Expr::Sub(a, b) => Expr::sub(
                        combine_exp_products(&Expr::div((**a).clone(), den_part.clone())),
                        combine_exp_products(&Expr::div((**b).clone(), den_part)),
                    ),
                    _ => crate::simp::simp(&Expr::div(num_part, den_part)),
                }
            }
        }
        _ => e.clone(),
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
            if !has_derivative(a)
                && let Some((mb, nb)) = extract_pfaffian(b, y, x)
            {
                return Some((Expr::mul((**a).clone(), mb), Expr::mul((**a).clone(), nb)));
            }
            if !has_derivative(b)
                && let Some((ma, na)) = extract_pfaffian(a, y, x)
            {
                return Some((Expr::mul((**b).clone(), ma), Expr::mul((**b).clone(), na)));
            }
            None
        }
        Expr::Div(a, b) => {
            if !has_derivative(b)
                && let Some((ma, na)) = extract_pfaffian(a, y, x)
            {
                return Some((Expr::div(ma, (**b).clone()), Expr::div(na, (**b).clone())));
            }
            None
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
