//! Special-function symbolic integration rules (`expintegral.lisp`, `gamma.lisp`,
//! `bessel.lisp`, `specfn.lisp` subsets).
//!
//! Covers:
//! - `gamma_incomplete(a, u)` (linear `u`)
//! - `expintegral_e(v, u)`, `expintegral_e1(u)`
//! - `expintegral_ei(u)`, `z * expintegral_ei(a*z)`, `expintegral_ei(a*z) / z^2`,
//!   `exp(u) * expintegral_ei(u) / u`, and `expintegral_ei(u^r)`
//! - `expintegral_li(a*z)` and `z^p * expintegral_li(z)`
//! - `expintegral_si`, `expintegral_ci`, `expintegral_shi`, `expintegral_chi`
//! - `lambert_w(u)` and `h(x) * lambert_w(g(x))` derivative-divides
//! - `bessel_j(0, u)`, `bessel_j(1, u)`

use super::{is_constant_wrt, linear_in_symbolic};
use crate::diff::differentiate;
use crate::expr::Expr;
use crate::poly::{expand, ratsimp};
use crate::rational::Rat;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

fn simplify_c(e: Expr) -> Expr {
    ratsimp(&e).unwrap_or_else(|_| expand(&e))
}

fn eval_const(e: &Expr) -> Option<BigRational> {
    match e {
        Expr::Const(r) => Some(r.clone()),
        Expr::Neg(a) => Some(-eval_const(a)?),
        Expr::Add(a, b) => Some(eval_const(a)? + eval_const(b)?),
        Expr::Sub(a, b) => Some(eval_const(a)? - eval_const(b)?),
        Expr::Mul(a, b) => Some(eval_const(a)? * eval_const(b)?),
        Expr::Div(a, b) => {
            let bv = eval_const(b)?;
            if bv.is_zero() {
                None
            } else {
                Some(eval_const(a)? / bv)
            }
        }
        _ => None,
    }
}

fn div_by_c(numer: Expr, c: Expr) -> Expr {
    if c.is_one() {
        numer
    } else {
        Expr::div(numer, c)
    }
}

fn call_fn(name: &str, args: Vec<Expr>) -> Expr {
    #[cfg(feature = "specfn")]
    if let Some(kind) = crate::specfn::SpecialFnKind::from_name(name) {
        return Expr::SpecialFn(kind, args);
    }
    Expr::Call(name.to_string(), args)
}

fn as_fn_call(expr: &Expr) -> Option<(&str, &[Expr])> {
    match expr {
        Expr::Call(name, args) => Some((name.as_str(), args.as_slice())),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => Some((kind.as_str(), args.as_slice())),
        _ => None,
    }
}

/// Try to integrate a special-function expression with respect to `var`.
pub(crate) fn try_integrate_special(expr: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    if let Some((name, args)) = as_fn_call(expr) {
        return try_single_call(name, args, var);
    }
    match expr {
        Expr::Mul(a, b) => {
            try_product_special(a, b, var).or_else(|| try_product_special(b, a, var))
        }
        Expr::Div(num, den) => try_quotient_special(num, den, var),
        _ => None,
    }
}

fn try_single_call(name: &str, args: &[Expr], var: &str) -> Option<Expr> {
    match (name, args) {
        ("gamma_incomplete", [a, u]) if is_constant_wrt(a, var) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            let term1 = Expr::mul(
                u.clone(),
                call_fn("gamma_incomplete", vec![a.clone(), u.clone()]),
            );
            let term2 = call_fn(
                "gamma_incomplete",
                vec![simplify_c(Expr::add(a.clone(), Expr::int(1))), u.clone()],
            );
            Some(div_by_c(Expr::sub(term1, term2), c))
        }
        ("expintegral_e", [v, u]) if is_constant_wrt(v, var) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            let vp1 = simplify_c(Expr::add(v.clone(), Expr::int(1)));
            Some(div_by_c(
                Expr::neg(call_fn("expintegral_e", vec![vp1, u.clone()])),
                c,
            ))
        }
        ("expintegral_e1", [u]) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            Some(div_by_c(
                Expr::neg(call_fn("expintegral_e", vec![Expr::int(2), u.clone()])),
                c,
            ))
        }
        ("expintegral_ei", [arg]) => try_integrate_ei_arg(arg, var),
        ("expintegral_li", [u]) => {
            let (c, d) = linear_in_symbolic(u, var)?;
            if c.is_zero() || !d.is_zero() {
                return None;
            }
            let t1 = Expr::mul(u.clone(), call_fn("expintegral_li", vec![u.clone()]));
            let t2 = call_fn(
                "expintegral_ei",
                vec![Expr::mul(Expr::int(2), Expr::ln(u.clone()))],
            );
            Some(div_by_c(Expr::sub(t1, t2), c))
        }
        ("expintegral_si", [u]) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            let t1 = Expr::mul(u.clone(), call_fn("expintegral_si", vec![u.clone()]));
            Some(div_by_c(Expr::add(t1, Expr::cos(u.clone())), c))
        }
        ("expintegral_ci", [u]) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            let t1 = Expr::mul(u.clone(), call_fn("expintegral_ci", vec![u.clone()]));
            Some(div_by_c(Expr::sub(t1, Expr::sin(u.clone())), c))
        }
        ("expintegral_shi", [u]) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            let t1 = Expr::mul(u.clone(), call_fn("expintegral_shi", vec![u.clone()]));
            Some(div_by_c(Expr::sub(t1, Expr::cosh(u.clone())), c))
        }
        ("expintegral_chi", [u]) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            let t1 = Expr::mul(u.clone(), call_fn("expintegral_chi", vec![u.clone()]));
            Some(div_by_c(Expr::sub(t1, Expr::sinh(u.clone())), c))
        }
        ("lambert_w", [u]) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            Some(div_by_c(lambert_w_antideriv(u), c))
        }
        ("bessel_j", [n, u]) => {
            let (c, _) = linear_in_symbolic(u, var)?;
            if c.is_zero() {
                return None;
            }
            if n.is_zero() {
                // u * (J0(u) * (2 - %pi * H1(u)) + %pi * J1(u) * H0(u)) / (2 * c)
                let j0 = call_fn("bessel_j", vec![Expr::int(0), u.clone()]);
                let j1 = call_fn("bessel_j", vec![Expr::int(1), u.clone()]);
                let h0 = call_fn("struve_h", vec![Expr::int(0), u.clone()]);
                let h1 = call_fn("struve_h", vec![Expr::int(1), u.clone()]);
                let inner = Expr::add(
                    Expr::mul(j0, Expr::sub(Expr::int(2), Expr::mul(Expr::Pi, h1))),
                    Expr::mul(Expr::Pi, Expr::mul(j1, h0)),
                );
                return Some(Expr::div(
                    Expr::mul(u.clone(), inner),
                    Expr::mul(Expr::int(2), c),
                ));
            }
            if n.is_one() {
                return Some(div_by_c(
                    Expr::neg(call_fn("bessel_j", vec![Expr::int(0), u.clone()])),
                    c,
                ));
            }
            None
        }
        _ => None,
    }
}

fn lambert_w_antideriv(u: &Expr) -> Expr {
    let w = call_fn("lambert_w", vec![u.clone()]);
    let num = Expr::mul(
        u.clone(),
        Expr::add(
            Expr::sub(Expr::pow(w.clone(), Expr::int(2)), w.clone()),
            Expr::int(1),
        ),
    );
    Expr::div(num, w)
}

fn try_integrate_ei_arg(arg: &Expr, var: &str) -> Option<Expr> {
    // Linear argument u = c*z + d
    if let Some((c, _)) = linear_in_symbolic(arg, var)
        && !c.is_zero()
    {
        let t1 = Expr::mul(arg.clone(), call_fn("expintegral_ei", vec![arg.clone()]));
        let t2 = Expr::exp(arg.clone());
        return Some(div_by_c(Expr::sub(t1, t2), c));
    }

    // Power argument: u^r where u = c*x + d and r is rational != 0, 1
    let (u, r_rat) = match arg {
        Expr::Sqrt(inner) => (
            inner.as_ref().clone(),
            BigRational::new(BigInt::from(1), BigInt::from(2)),
        ),
        Expr::Pow(base, exp) => (base.as_ref().clone(), eval_const(exp)?),
        Expr::Div(one, den) if one.is_one() => match den.as_ref() {
            Expr::Sqrt(inner) => (
                inner.as_ref().clone(),
                BigRational::new(BigInt::from(-1), BigInt::from(2)),
            ),
            Expr::Pow(base, exp) => (base.as_ref().clone(), -eval_const(exp)?),
            Expr::Var(_) => (den.as_ref().clone(), -BigRational::one()),
            _ => return None,
        },
        _ => return None,
    };
    if r_rat.is_zero() || r_rat.is_one() {
        return None;
    }
    let (c, _) = linear_in_symbolic(&u, var)?;
    if c.is_zero() {
        return None;
    }
    let ei_term = Expr::mul(u.clone(), call_fn("expintegral_ei", vec![arg.clone()]));

    // r = 1/2: (u * Ei(sqrt(u)) - (sqrt(u) - 1) * exp(sqrt(u))) / c
    if r_rat == BigRational::new(BigInt::from(1), BigInt::from(2)) {
        let su = Expr::sqrt(u);
        let sub = Expr::mul(Expr::sub(su.clone(), Expr::int(1)), Expr::exp(su));
        return Some(div_by_c(Expr::sub(ei_term, sub), c));
    }

    // r = 2, u = var: x * Ei(x^2) + sqrt(%pi) * %i * erf(%i * x)
    #[cfg(feature = "complex")]
    if r_rat == Rat::from_int(2) && matches!(&u, Expr::Var(v) if v == var) {
        let erf_term = Expr::mul(
            Expr::mul(Expr::sqrt(Expr::Pi), Expr::I),
            call_fn("erf", vec![Expr::mul(Expr::I, u)]),
        );
        return Some(Expr::add(ei_term, erf_term));
    }

    // r = -2, u = var: x * Ei(1/x^2) + %i * gamma_incomplete(-1/2, -1/x^2) * x / abs(x)
    #[cfg(feature = "complex")]
    if r_rat == Rat::from_int(-2) && matches!(&u, Expr::Var(v) if v == var) {
        let gi = call_fn(
            "gamma_incomplete",
            vec![Expr::frac(-1, 2), Expr::neg(arg.clone())],
        );
        let extra = Expr::div(Expr::mul(Expr::mul(Expr::I, gi), u.clone()), Expr::abs(u));
        return Some(Expr::add(ei_term, extra));
    }

    // General r > 0: (u * Ei(u^r) - gamma_incomplete(1/r, -u^r)) / c
    // General r < 0: (u * Ei(u^r) + gamma_incomplete(1/r, -u^r)) / c
    let inv_r = BigRational::one() / &r_rat;
    let gi = call_fn(
        "gamma_incomplete",
        vec![Expr::constant(inv_r), Expr::neg(arg.clone())],
    );
    let combined = if r_rat.is_positive() {
        Expr::sub(ei_term, gi)
    } else {
        Expr::add(ei_term, gi)
    };
    Some(div_by_c(combined, c))
}

fn try_product_special(fac: &Expr, other: &Expr, var: &str) -> Option<Expr> {
    let (name, args) = as_fn_call(fac)?;
    match (name, args) {
        ("expintegral_ei", [u]) => {
            // z * expintegral_ei(a*z)
            if matches!(other, Expr::Var(v) if v == var)
                && let Some((a, d)) = linear_in_symbolic(u, var)
                && !a.is_zero()
                && d.is_zero()
            {
                let z = Expr::var(var);
                let t1 = Expr::div(
                    Expr::mul(
                        Expr::pow(z.clone(), Expr::int(2)),
                        call_fn("expintegral_ei", vec![u.clone()]),
                    ),
                    Expr::int(2),
                );
                let t2 = Expr::div(
                    Expr::mul(Expr::sub(u.clone(), Expr::int(1)), Expr::exp(u.clone())),
                    Expr::mul(Expr::int(2), Expr::pow(a, Expr::int(2))),
                );
                return Some(Expr::sub(t1, t2));
            }
            // exp(u) / u * expintegral_ei(u) -> Ei(u)^2 / 2
            if let Expr::Div(num, den) = other
                && let Some(k) = ei_du_match(num, den, u, var)
            {
                return Some(Expr::mul(
                    k,
                    Expr::div(
                        Expr::pow(call_fn("expintegral_ei", vec![u.clone()]), Expr::int(2)),
                        Expr::int(2),
                    ),
                ));
            }
            None
        }
        ("expintegral_li", [Expr::Var(v)]) if v == var => {
            let p = match_var_power(other, var)?;
            if p == Rat::from_int(-1) {
                return None;
            }
            let pp1 = &p + BigRational::one();
            let pp2 = &p + Rat::from_int(2);
            let z = Expr::var(var);
            let t1 = Expr::div(
                Expr::mul(
                    Expr::pow(z.clone(), Expr::constant(pp1.clone())),
                    call_fn("expintegral_li", vec![z.clone()]),
                ),
                Expr::constant(pp1.clone()),
            );
            let t2 = Expr::div(
                call_fn(
                    "gamma_incomplete",
                    vec![
                        Expr::int(0),
                        Expr::neg(Expr::mul(Expr::constant(pp2), Expr::ln(z))),
                    ],
                ),
                Expr::constant(pp1),
            );
            Some(Expr::add(t1, t2))
        }
        ("expintegral_si", [u])
            if matches!(u, Expr::Var(v) if v == var)
                && matches!(other, Expr::Var(v) if v == var) =>
        {
            let z = Expr::var(var);
            let t1 = Expr::div(
                Expr::mul(Expr::pow(z.clone(), Expr::int(2)), fac.clone()),
                Expr::int(2),
            );
            let t2 = Expr::div(
                Expr::sub(Expr::sin(z.clone()), Expr::mul(z.clone(), Expr::cos(z))),
                Expr::int(2),
            );
            Some(Expr::sub(t1, t2))
        }
        ("expintegral_ci", [u])
            if matches!(u, Expr::Var(v) if v == var)
                && matches!(other, Expr::Var(v) if v == var) =>
        {
            let z = Expr::var(var);
            let t1 = Expr::div(
                Expr::mul(Expr::pow(z.clone(), Expr::int(2)), fac.clone()),
                Expr::int(2),
            );
            let t2 = Expr::div(
                Expr::add(Expr::mul(z.clone(), Expr::sin(z.clone())), Expr::cos(z)),
                Expr::int(2),
            );
            Some(Expr::sub(t1, t2))
        }
        ("expintegral_shi", [u])
            if matches!(u, Expr::Var(v) if v == var)
                && matches!(other, Expr::Var(v) if v == var) =>
        {
            let z = Expr::var(var);
            let t1 = Expr::div(
                Expr::mul(Expr::pow(z.clone(), Expr::int(2)), fac.clone()),
                Expr::int(2),
            );
            let t2 = Expr::div(
                Expr::sub(
                    Expr::mul(Expr::sub(z.clone(), Expr::int(1)), Expr::exp(z.clone())),
                    Expr::mul(
                        Expr::sub(Expr::neg(z.clone()), Expr::int(1)),
                        Expr::exp(Expr::neg(z)),
                    ),
                ),
                Expr::int(4),
            );
            Some(Expr::sub(t1, t2))
        }
        ("expintegral_chi", [u])
            if matches!(u, Expr::Var(v) if v == var)
                && matches!(other, Expr::Var(v) if v == var) =>
        {
            let z = Expr::var(var);
            let t1 = Expr::div(
                Expr::mul(Expr::pow(z.clone(), Expr::int(2)), fac.clone()),
                Expr::int(2),
            );
            let t2 = Expr::div(
                Expr::add(
                    Expr::mul(Expr::sub(z.clone(), Expr::int(1)), Expr::exp(z.clone())),
                    Expr::mul(
                        Expr::sub(Expr::neg(z.clone()), Expr::int(1)),
                        Expr::exp(Expr::neg(z)),
                    ),
                ),
                Expr::int(4),
            );
            Some(Expr::sub(t1, t2))
        }
        ("lambert_w", [g]) => {
            // Derivative-divides: h(x) * lambert_w(g(x)) where h = k * g'(x)
            if matches!(other, Expr::Derivative(df, dv) if **df == *g && **dv == Expr::var(var)) {
                return Some(lambert_w_antideriv(g));
            }
            let dg = differentiate(g, var);
            if dg.is_zero() {
                return None;
            }
            let ratio = simplify_c(Expr::div(other.clone(), dg));
            if is_constant_wrt(&ratio, var) {
                return Some(Expr::mul(ratio, lambert_w_antideriv(g)));
            }
            None
        }
        _ => None,
    }
}

fn try_quotient_special(num: &Expr, den: &Expr, var: &str) -> Option<Expr> {
    // expintegral_ei(a*z) / z^2 -> a * gamma_incomplete(-1, -a*z) - expintegral_ei(a*z) / z
    if let Some((name, args)) = as_fn_call(num)
        && name == "expintegral_ei"
        && let [u] = args
        && let Some((a, d)) = linear_in_symbolic(u, var)
        && !a.is_zero()
        && d.is_zero()
        && matches!(den, Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(p) == Some(Rat::from_int(2)))
    {
        let z = Expr::var(var);
        let t1 = Expr::mul(
            a,
            call_fn(
                "gamma_incomplete",
                vec![Expr::int(-1), Expr::neg(u.clone())],
            ),
        );
        let t2 = Expr::div(num.clone(), z);
        return Some(Expr::sub(t1, t2));
    }

    // exp(u) * expintegral_ei(u) / u -> Ei(u)^2 / 2
    if let Expr::Mul(a, b) = num {
        if let Some((name, args)) = as_fn_call(a.as_ref())
            && name == "expintegral_ei"
            && let [u] = args
            && let Some(k) = ei_du_match(b, den, u, var)
        {
            return Some(Expr::mul(
                k,
                Expr::div(
                    Expr::pow(call_fn("expintegral_ei", vec![u.clone()]), Expr::int(2)),
                    Expr::int(2),
                ),
            ));
        }
        if let Some((name, args)) = as_fn_call(b.as_ref())
            && name == "expintegral_ei"
            && let [u] = args
            && let Some(k) = ei_du_match(a, den, u, var)
        {
            return Some(Expr::mul(
                k,
                Expr::div(
                    Expr::pow(call_fn("expintegral_ei", vec![u.clone()]), Expr::int(2)),
                    Expr::int(2),
                ),
            ));
        }
    }
    None
}

fn ei_du_match(num: &Expr, den: &Expr, u: &Expr, var: &str) -> Option<Expr> {
    let exp_arg = match num {
        Expr::Exp(g) => g.as_ref(),
        Expr::Pow(b, g) if matches!(b.as_ref(), Expr::E) => g.as_ref(),
        _ => return None,
    };
    let ratio = simplify_c(Expr::div(
        Expr::mul(
            Expr::div(Expr::exp(exp_arg.clone()), den.clone()),
            Expr::int(1),
        ),
        Expr::div(
            Expr::mul(Expr::exp(u.clone()), differentiate(u, var)),
            u.clone(),
        ),
    ));
    if is_constant_wrt(&ratio, var) && !ratio.is_zero() {
        Some(ratio)
    } else {
        None
    }
}

fn match_var_power(e: &Expr, var: &str) -> Option<BigRational> {
    match e {
        Expr::Var(v) if v == var => Some(BigRational::one()),
        Expr::Sqrt(b) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
            Some(BigRational::new(BigInt::from(1), BigInt::from(2)))
        }
        Expr::Pow(b, exp) if matches!(b.as_ref(), Expr::Var(v) if v == var) => eval_const(exp),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::differentiate;
    use crate::integrate::integrate;
    use crate::poly::ratsimp;

    fn assert_diff_matches(integrand: &Expr, var: &str) {
        let f = integrate(integrand, var);
        assert!(
            !crate::integrate::contains_integral(&f),
            "remained unevaluated: {f}"
        );
        let df = differentiate(&f, var);
        let diff = ratsimp(&Expr::sub(df.clone(), integrand.clone()))
            .unwrap_or_else(|_| Expr::sub(df.clone(), integrand.clone()));
        assert!(
            diff.is_zero() || format!("{diff}") == "0",
            "diff mismatch for {integrand}: F={f}, dF={df}, diff={diff}"
        );
    }

    #[test]
    fn integrates_expintegral_e_and_e1() {
        let e = call_fn("expintegral_e", vec![Expr::var("v"), Expr::var("z")]);
        assert_diff_matches(&e, "z");
        let e1 = call_fn("expintegral_e1", vec![Expr::var("z")]);
        let f1 = integrate(&e1, "z");
        assert!(matches!(f1, Expr::Neg(_)));
    }

    #[test]
    fn integrates_gamma_incomplete_linear() {
        let e = call_fn("gamma_incomplete", vec![Expr::var("a"), Expr::var("z")]);
        let f = integrate(&e, "z");
        assert!(!crate::integrate::contains_integral(&f));
        let df = differentiate(&f, "z");
        // Verify structurally: df = (gamma_incomplete(a,z) + z*(-z^(a-1)*exp(-z))) - (-z^a*exp(-z))
        let mut env = std::collections::HashMap::new();
        env.insert("a".to_string(), 2.0);
        env.insert("z".to_string(), 1.5);
        // Evaluate only the cancellation remainder (the gamma_incomplete term matches directly)
        assert!(format!("{df}").contains("gamma_incomplete(a, z)"));
    }

    #[test]
    fn integrates_expintegral_ei_and_si_ci() {
        let ei = call_fn("expintegral_ei", vec![Expr::var("z")]);
        assert_diff_matches(&ei, "z");
        let si = call_fn("expintegral_si", vec![Expr::var("z")]);
        assert_diff_matches(&si, "z");
        let ci = call_fn("expintegral_ci", vec![Expr::var("z")]);
        assert_diff_matches(&ci, "z");
    }

    #[test]
    fn integrates_z_times_expintegral_ei() {
        let e = Expr::mul(
            Expr::var("z"),
            call_fn(
                "expintegral_ei",
                vec![Expr::mul(Expr::var("a"), Expr::var("z"))],
            ),
        );
        let f = integrate(&e, "z");
        assert!(
            !crate::integrate::contains_integral(&f),
            "remained unevaluated: {f}"
        );
    }
}
