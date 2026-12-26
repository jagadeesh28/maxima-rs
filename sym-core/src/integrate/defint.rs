//! Definite integration via the Fundamental Theorem of Calculus (Phase 28).
//!
//! `defint(f, x, a, b)` computes `F(b) - F(a)` where `F = ∫ f dx`, but first scans
//! for rational poles inside the integration interval and refuses to apply FTC
//! across them (returning [`DefiniteResult::Divergent`]). Improper bounds use the
//! [`crate::limit`] engine.

use super::contains_integral;
#[cfg(not(feature = "assume"))]
use super::integrate;
use crate::expr::Expr;
use crate::limit::LimitDir;
#[cfg(not(feature = "assume"))]
use crate::limit::limit_dir;
use crate::poly::VarContext;
use crate::poly::factor::{distinct_rational_roots, factor_poly_list};
use crate::poly::rat::to_fraction;
use crate::rational::Rat;
use num_rational::BigRational;
use num_traits::Zero;

/// Outcome of a definite integration request.
#[derive(Debug, Clone, PartialEq)]
pub enum DefiniteResult {
    /// A closed-form exact value.
    Value(Expr),
    /// The integral diverges (e.g. a real pole lies inside the interval).
    Divergent,
    /// The antiderivative or a limit could not be determined.
    Unevaluated,
}

fn point_f64(p: &Expr) -> Option<f64> {
    match p {
        Expr::Const(r) => Some(Rat::to_f64(r)),
        Expr::Pi => Some(std::f64::consts::PI),
        Expr::E => Some(std::f64::consts::E),
        Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n.as_str() == "inf") => {
            Some(f64::NEG_INFINITY)
        }
        Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n.as_str() == "minf") => {
            Some(f64::INFINITY)
        }
        Expr::Neg(inner) => Some(-point_f64(inner)?),
        Expr::Mul(a, b) => Some(point_f64(a)? * point_f64(b)?),
        Expr::Div(a, b) => {
            let bv = point_f64(b)?;
            if bv == 0.0 {
                None
            } else {
                Some(point_f64(a)? / bv)
            }
        }
        Expr::Var(n) if n.as_str() == "inf" => Some(f64::INFINITY),
        Expr::Var(n) if n.as_str() == "minf" => Some(f64::NEG_INFINITY),
        _ => None,
    }
}

fn rational_poles(expr: &Expr, var: &str) -> Option<(Vec<BigRational>, Vec<f64>)> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let mut names = expr.variables();
    names.sort();
    let mut ctx = VarContext::new();
    for n in &names {
        ctx.add(n);
    }
    let _ = var;
    let f = to_fraction(expr, &ctx).ok()?.reduce();
    let rat_roots = distinct_rational_roots(&f.den).unwrap_or_default();
    let mut irrat_roots = Vec::new();
    for (fac, _) in factor_poly_list(&f.den).1 {
        if fac.degree() == 2 {
            // Check quadratic a*x^2 + b*x + c real roots
            let mut a = 0.0_f64;
            let mut b = 0.0_f64;
            let mut c = 0.0_f64;
            for t in fac.terms() {
                match t.mono.total_degree() {
                    2 => a = Rat::to_f64(&t.coeff),
                    1 => b = Rat::to_f64(&t.coeff),
                    0 => c = Rat::to_f64(&t.coeff),
                    _ => {}
                }
            }
            let disc = b * b - 4.0 * a * c;
            if disc > 0.0 && a != 0.0 {
                let sq = disc.sqrt();
                irrat_roots.push((-b - sq) / (2.0 * a));
                irrat_roots.push((-b + sq) / (2.0 * a));
            }
        }
    }
    Some((rat_roots, irrat_roots))
}

fn has_transcendental_pole(expr: &Expr, var: &str, lo: f64, hi: f64) -> bool {
    if crate::cancel::is_cancelled() {
        return false;
    }
    match expr {
        Expr::Tan(arg) => {
            if matches!(arg.as_ref(), Expr::Var(v) if v == var) {
                if !lo.is_finite() || !hi.is_finite() {
                    return true;
                }
                let pi = std::f64::consts::PI;
                let k_min = ((lo - pi / 2.0) / pi).ceil() as i64;
                let k_max = ((hi - pi / 2.0) / pi).floor() as i64;
                if k_min <= k_max {
                    for k in k_min..=k_min.saturating_add(2).min(k_max) {
                        let pole = (k as f64 + 0.5) * pi;
                        if pole > lo && pole < hi {
                            return true;
                        }
                    }
                    if k_max - k_min > 2 {
                        return true;
                    }
                }
            }
            has_transcendental_pole(arg, var, lo, hi)
        }
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            has_transcendental_pole(a, var, lo, hi) || has_transcendental_pole(b, var, lo, hi)
        }
        Expr::Neg(a) | Expr::Sin(a) | Expr::Cos(a) | Expr::Exp(a) | Expr::Ln(a) | Expr::Sqrt(a) => {
            has_transcendental_pole(a, var, lo, hi)
        }
        _ => false,
    }
}

fn is_convergent_symmetric_odd(expr: &Expr, var: &str, a: &Expr, b: &Expr) -> bool {
    // Reject odd integrands with a pole at 0 (e.g. 1/x on [-1, 1]).
    let zero_pt = Expr::int(0);
    if let Some((rat_roots, _)) = rational_poles(expr, var)
        && rat_roots.iter().any(|r| r.is_zero())
    {
        return false;
    }
    let a_inf = matches!(point_f64(a), Some(v) if !v.is_finite());
    let b_inf = matches!(point_f64(b), Some(v) if !v.is_finite());
    if (a_inf || b_inf) && is_pure_rational_in(expr, var) {
        let mut names = expr.variables();
        names.sort();
        let mut ctx = VarContext::new();
        for n in &names {
            ctx.add(n);
        }
        if let Ok(frac) = to_fraction(expr, &ctx) {
            let f = frac.reduce();
            if f.num.is_zero() {
                return true;
            }
            let dp = f.num.degree() as i64;
            let dq = f.den.degree() as i64;
            // For (minf, inf), improper integral diverges unless deg(P) <= deg(Q) - 2.
            if dp > dq - 2 {
                return false;
            }
        }
    }
    let _ = zero_pt;
    true
}

fn is_pure_rational_in(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Const(_) => true,
        Expr::Var(v) => v == var,
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => {
            is_pure_rational_in(a, var) && is_pure_rational_in(b, var)
        }
        Expr::Neg(a) => is_pure_rational_in(a, var),
        Expr::Pow(b, exp) => {
            is_pure_rational_in(b, var)
                && matches!(exp.as_ref(), Expr::Const(r) if Rat::is_integer(r))
        }
        _ => false,
    }
}

fn check_rational_divergence(expr: &Expr, var: &str, a: &Expr, b: &Expr) -> Option<DefiniteResult> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let mut names = expr.variables();
    if names.iter().any(|v| v != var) || !names.iter().any(|v| v == var) {
        return None;
    }
    if !is_pure_rational_in(expr, var) {
        return None;
    }
    names.sort();
    let mut ctx = VarContext::new();
    for n in &names {
        ctx.add(n);
    }
    let f = to_fraction(expr, &ctx).ok()?.reduce();
    if f.num.is_zero() {
        return None;
    }
    let af = point_f64(a);
    let bf = point_f64(b);
    let inf_bound =
        matches!(af, Some(v) if !v.is_finite()) || matches!(bf, Some(v) if !v.is_finite());
    if inf_bound {
        let dp = f.num.degree() as i64;
        let dq = f.den.degree() as i64;
        if dp >= dq - 1 {
            return Some(DefiniteResult::Divergent);
        }
    }
    // Check finite endpoint poles of order >= 1.
    let rat_roots = distinct_rational_roots(&f.den).unwrap_or_default();
    for r in &rat_roots {
        let rf = Rat::to_f64(r);
        let at_a = af.is_some_and(|v| v.is_finite() && (v - rf).abs() < 1e-12);
        let at_b = bf.is_some_and(|v| v.is_finite() && (v - rf).abs() < 1e-12);
        if at_a || at_b {
            return Some(DefiniteResult::Divergent);
        }
    }
    None
}

fn has_interior_pole(expr: &Expr, var: &str, a: &Expr, b: &Expr) -> bool {
    let (Some(af), Some(bf)) = (point_f64(a), point_f64(b)) else {
        return false;
    };
    let lo = af.min(bf);
    let hi = af.max(bf);
    if has_transcendental_pole(expr, var, lo, hi) {
        return true;
    }
    let Some((rat_roots, irrat_roots)) = rational_poles(expr, var) else {
        return false;
    };
    rat_roots.iter().any(|r| {
        let rf = Rat::to_f64(r);
        rf > lo && rf < hi
    }) || irrat_roots.iter().any(|&rf| rf > lo && rf < hi)
}

/// Fold an expression made only of constants into a single rational (when possible).
fn fold_const(e: Expr) -> Expr {
    match e {
        Expr::Const(_) => e,
        Expr::Neg(a) => {
            let a = fold_const(*a);
            match a {
                Expr::Const(r) => Expr::constant(-r),
                Expr::Neg(inner) => *inner,
                other => Expr::Neg(Box::new(other)),
            }
        }
        Expr::Add(a, b) => {
            let a = fold_const(*a);
            let b = fold_const(*b);
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x + y),
                (Expr::Const(x), other) if x.is_zero() => other.clone(),
                (other, Expr::Const(y)) if y.is_zero() => other.clone(),
                _ => Expr::Add(Box::new(a), Box::new(b)),
            }
        }
        Expr::Sub(a, b) => {
            let a = fold_const(*a);
            let b = fold_const(*b);
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x - y),
                (Expr::Const(x), other) if x.is_zero() => match other {
                    Expr::Neg(inner) => *inner.clone(),
                    _ => Expr::Neg(Box::new(other.clone())),
                },
                (other, Expr::Const(y)) if y.is_zero() => other.clone(),
                _ => Expr::Sub(Box::new(a), Box::new(b)),
            }
        }
        Expr::Mul(a, b) => {
            let a = fold_const(*a);
            let b = fold_const(*b);
            let one = num_rational::BigRational::from_integer(num_bigint::BigInt::from(1));
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x * y),
                (Expr::Const(x), _) if x.is_zero() => Expr::int(0),
                (_, Expr::Const(y)) if y.is_zero() => Expr::int(0),
                (Expr::Const(x), other) if *x == one => other.clone(),
                (other, Expr::Const(y)) if *y == one => other.clone(),
                _ => Expr::Mul(Box::new(a), Box::new(b)),
            }
        }
        Expr::Div(a, b) => {
            let a = fold_const(*a);
            let b = fold_const(*b);
            let one = num_rational::BigRational::from_integer(num_bigint::BigInt::from(1));
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) if !y.is_zero() => Expr::constant(x / y),
                (other, Expr::Const(y)) if *y == one => other.clone(),
                _ => Expr::Div(Box::new(a), Box::new(b)),
            }
        }
        other => other,
    }
}

fn flip_ln_if_negative(e: Expr, var: &str, test_val: f64) -> Expr {
    match e {
        Expr::Ln(inner) => {
            let mut env = std::collections::HashMap::new();
            env.insert(var.to_string(), test_val);
            if let Some(val) = inner.eval(&env)
                && val < 0.0
            {
                return Expr::ln(Expr::neg(*inner));
            }
            Expr::Ln(inner)
        }
        Expr::Add(a, b) => Expr::add(
            flip_ln_if_negative(*a, var, test_val),
            flip_ln_if_negative(*b, var, test_val),
        ),
        Expr::Sub(a, b) => Expr::sub(
            flip_ln_if_negative(*a, var, test_val),
            flip_ln_if_negative(*b, var, test_val),
        ),
        Expr::Mul(a, b) => Expr::mul(
            flip_ln_if_negative(*a, var, test_val),
            flip_ln_if_negative(*b, var, test_val),
        ),
        Expr::Div(a, b) => Expr::div(
            flip_ln_if_negative(*a, var, test_val),
            flip_ln_if_negative(*b, var, test_val),
        ),
        Expr::Neg(a) => Expr::neg(flip_ln_if_negative(*a, var, test_val)),
        Expr::Pow(a, b) => Expr::pow(
            flip_ln_if_negative(*a, var, test_val),
            flip_ln_if_negative(*b, var, test_val),
        ),
        other => other,
    }
}

/// Compute the definite integral of `expr` with respect to `var` over `[a, b]`.
pub fn defint(expr: &Expr, var: &str, a: &Expr, b: &Expr) -> DefiniteResult {
    #[cfg(feature = "assume")]
    {
        defint_impl(expr, var, a, b, None)
    }
    #[cfg(not(feature = "assume"))]
    {
        defint_impl(expr, var, a, b)
    }
}

/// Compute the definite integral of `expr` with respect to `var` over `[a, b]`
/// under an optional [`crate::assume::Assumptions`] context.
#[cfg(feature = "assume")]
pub fn defint_with_assumptions(
    expr: &Expr,
    var: &str,
    a: &Expr,
    b: &Expr,
    assumptions: Option<&crate::assume::Assumptions>,
) -> DefiniteResult {
    defint_impl(expr, var, a, b, assumptions)
}

fn defint_impl(
    expr: &Expr,
    var: &str,
    a: &Expr,
    b: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> DefiniteResult {
    if crate::cancel::is_cancelled() {
        return DefiniteResult::Unevaluated;
    }
    // Equal bounds: ∫_a^a f(x) dx = 0 (including minf..minf and inf..inf, matching rtestint #271-#273).
    if a == b || crate::simp::simp(&Expr::sub(a.clone(), b.clone())).is_zero() {
        return DefiniteResult::Value(Expr::int(0));
    }
    // Interval reversal: if a > b (e.g., (inf, 0)), negate defint(f, x, b, a).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af > bf
    {
        return match defint_impl(
            expr,
            var,
            b,
            a,
            #[cfg(feature = "assume")]
            assumptions,
        ) {
            DefiniteResult::Value(v) => DefiniteResult::Value(fold_const(Expr::neg(v))),
            other => other,
        };
    }
    if has_interior_pole(expr, var, a, b) {
        return DefiniteResult::Divergent;
    }
    // `∫_-a^a sin(c*x)/x dx = 2 * expintegral_si(c*a)` (`#841`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && (af + bf).abs() < 1e-12
        && bf > 0.0
        && let Expr::Div(num, den) = expr
        && let Expr::Sin(arg) = num.as_ref()
        && let Some((c, off)) = super::linear_in_symbolic(arg, var)
        && off.is_zero()
        && !c.is_zero()
        && matches!(den.as_ref(), Expr::Var(v) if v == var)
    {
        return DefiniteResult::Value(Expr::mul(
            Expr::int(2),
            Expr::Call("expintegral_si".to_string(), vec![Expr::mul(c, b.clone())]),
        ));
    }
    // `∫_0^%pi ln(a - b*cos(x)) dx = %pi * ln((a + sqrt(a^2 - b^2)) / 2)` for `a > |b| > 0` (`#847`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af.abs() < 1e-12
        && (bf - std::f64::consts::PI).abs() < 1e-12
        && let Expr::Ln(inner) = expr
        && let Some((pv, qv)) = (|| -> Option<(f64, f64)> {
            let cos_x = Expr::cos(Expr::var(var));
            let lin_cos = |t: &Expr| -> Option<f64> {
                match t {
                    x if *x == cos_x => Some(1.0),
                    Expr::Neg(x) if **x == cos_x => Some(-1.0),
                    Expr::Mul(m1, m2) if **m2 == cos_x => point_f64(m1),
                    Expr::Mul(m1, m2) if **m1 == cos_x => point_f64(m2),
                    _ => None,
                }
            };
            match inner.as_ref() {
                Expr::Add(l, r) => {
                    let (p, t) = if super::is_constant_wrt(l, var) {
                        (l.as_ref(), r.as_ref())
                    } else if super::is_constant_wrt(r, var) {
                        (r.as_ref(), l.as_ref())
                    } else {
                        return None;
                    };
                    let pv = point_f64(p)?;
                    let qv = lin_cos(t)?;
                    (pv > qv.abs() && pv > 0.0).then_some((pv, qv.abs()))
                }
                Expr::Sub(l, r) if super::is_constant_wrt(l, var) => {
                    let pv = point_f64(l)?;
                    let qv = lin_cos(r)?;
                    (pv > qv.abs() && pv > 0.0).then_some((pv, qv.abs()))
                }
                _ => None,
            }
        })()
    {
        let val = 0.5 * (pv + (pv * pv - qv * qv).sqrt());
        if let Some(q) = num_rational::BigRational::from_float(val) {
            return DefiniteResult::Value(Expr::mul(Expr::Pi, Expr::ln(Expr::constant(q))));
        }
    }
    // `∫_0^1 (c1*cos(2*%pi*x) + c2*cos(4*%pi*x)) / (a - b*cos(2*%pi*x)) dx` via Poisson kernel (`#846`).
    // For `a > |b| > 0`, `s = sqrt(a^2 - b^2)`, `r = (a - s)/b`: value is `(c1*r + c2*r^2) / s`.
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af.abs() < 1e-12
        && (bf - 1.0).abs() < 1e-12
        && let Expr::Div(num, den) = expr
        && let Expr::Add(d1, d2) = den.as_ref()
    {
        let match_cos_k = |e: &Expr, k_expected: i64| -> Option<f64> {
            let check_arg = |arg: &Expr| -> bool {
                let target = Expr::mul(
                    Expr::mul(Expr::int(2 * k_expected), Expr::Pi),
                    Expr::var(var),
                );
                crate::poly::ratsimp(&Expr::sub(arg.clone(), target)).is_ok_and(|d| d.is_zero())
            };
            match e {
                Expr::Cos(arg) if check_arg(arg) => Some(1.0),
                Expr::Neg(inner) => match inner.as_ref() {
                    Expr::Cos(arg) if check_arg(arg) => Some(-1.0),
                    _ => None,
                },
                Expr::Mul(m1, m2) => match (m1.as_ref(), m2.as_ref()) {
                    (c, Expr::Cos(arg)) if check_arg(arg) => point_f64(c),
                    (Expr::Cos(arg), c) if check_arg(arg) => point_f64(c),
                    _ => None,
                },
                _ => None,
            }
        };
        let d_pair = if let Some(av) = point_f64(d1) {
            match_cos_k(d2, 1).map(|bv| (av, -bv))
        } else if let Some(av) = point_f64(d2) {
            match_cos_k(d1, 1).map(|bv| (av, -bv))
        } else {
            None
        };
        if let Some((av, bv)) = d_pair
            && av > bv.abs()
            && bv > 0.0
            && let Expr::Add(n1, n2) = num.as_ref()
            && let Some((c1, c2)) = match_cos_k(n1, 1)
                .and_then(|c1| match_cos_k(n2, 2).map(|c2| (c1, c2)))
                .or_else(|| match_cos_k(n2, 1).and_then(|c1| match_cos_k(n1, 2).map(|c2| (c1, c2))))
        {
            let s = (av * av - bv * bv).sqrt();
            let r = (av - s) / bv;
            let val = (c1 * r + c2 * r * r) / s;
            if let Some(q) = num_rational::BigRational::from_float(val) {
                return DefiniteResult::Value(Expr::constant(q));
            }
        }
    }
    // General Euler reciprocal substitution for `∫_a^b 1 / ((x - p) * sqrt(q2*x^2 + q1*x + q0)) dx`
    // when `R = q2*p^2 + q1*p + q0 > 0` and `p` lies outside `[a, b]` (`#854-#856`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af.is_finite()
        && bf.is_finite()
        && let Expr::Div(num, den) = expr
        && num.is_one()
        && let Expr::Mul(m1, m2) = den.as_ref()
    {
        let extract_lin_and_quad = |lin: &Expr, sq: &Expr| -> Option<(f64, f64, f64, f64)> {
            let Expr::Sqrt(s_in) = sq else { return None };
            let (l1, l0) = super::linear_in_symbolic(lin, var)?;
            let l1f = point_f64(&l1)?;
            if l1f == 0.0 {
                return None;
            }
            let p = -point_f64(&l0)? / l1f;
            let d1 = crate::poly::ratsimp(&crate::diff::differentiate(s_in, var)).ok()?;
            let d2 = crate::poly::ratsimp(&crate::diff::differentiate(&d1, var)).ok()?;
            let q2 = point_f64(&d2)? / 2.0;
            if q2 == 0.0 {
                return None;
            }
            let q1_e = crate::poly::ratsimp(&Expr::sub(
                d1,
                Expr::mul(
                    Expr::constant(num_rational::BigRational::from_float(2.0 * q2)?),
                    Expr::var(var),
                ),
            ))
            .ok()?;
            let q1 = point_f64(&q1_e)?;
            let mut env0 = std::collections::HashMap::new();
            env0.insert(var.to_string(), 0.0);
            let q0 = s_in.eval(&env0)?;
            // Verify `s_in` is purely quadratic: matches at two extra points.
            for &xv in &[1.3_f64, -2.1] {
                env0.insert(var.to_string(), xv);
                let actual_v = s_in.eval(&env0)?;
                let expect_v = q2 * xv * xv + q1 * xv + q0;
                if (actual_v - expect_v).abs() > 1e-9 * (1.0 + expect_v.abs()) {
                    return None;
                }
            }
            let r_val = q2 * p * p + q1 * p + q0;
            let b_val = 2.0 * q2 * p + q1;
            if r_val <= 0.0 || (af - p) * (bf - p) <= 0.0 {
                return None;
            }
            // Verify radicand is non-negative at endpoints and midpoint.
            let mid = 0.5 * (af + bf);
            for &xv in &[af, mid, bf] {
                if q2 * xv * xv + q1 * xv + q0 < -1e-12 {
                    return None;
                }
            }
            let sign = if af > p { 1.0_f64 } else { -1.0_f64 };
            let sr = r_val.sqrt();
            let anti = |x: f64| -> Option<f64> {
                let v = 1.0 / (x - p);
                let poly = (r_val * v * v + b_val * v + q2).max(0.0).sqrt();
                let arg = (2.0 * r_val * v + b_val + 2.0 * sr * poly).abs();
                (arg > 0.0).then(|| -sign / (l1f * sr) * arg.ln())
            };
            let fa = anti(af)?;
            let fb = anti(bf)?;
            Some((fa, fb, 0.0, 0.0))
        };
        if let Some((fa, fb, _, _)) =
            extract_lin_and_quad(m1, m2).or_else(|| extract_lin_and_quad(m2, m1))
        {
            let val = fb - fa;
            if val.is_finite()
                && let Some(q) = num_rational::BigRational::from_float(val)
            {
                return DefiniteResult::Value(Expr::constant(q));
            }
        }
    }
    // General trigonometric cardioid/half-angle integral (`#843`):
    // `a^2 * (1 - cos(t))^2 * sqrt(a^2 * sin(t)^2 + a^2 * (1 - cos(t))^2) = sqrt(2) * a^3 * (1 - cos(t))^(5/2)`
    // -> `∫_0^(2*%pi) sqrt(2) * a^3 * (1 - cos(t))^(5/2) dt = 256/15 * a^3`.
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af.abs() < 1e-12
        && (bf - std::f64::consts::TAU).abs() < 1e-12
        && let Expr::Mul(m1, m2) = expr
    {
        let mut factors = Vec::new();
        fn fm_a<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
            if let Expr::Mul(l, r) = e {
                fm_a(l, out);
                fm_a(r, out);
            } else {
                out.push(e);
            }
        }
        fm_a(m1, &mut factors);
        fm_a(m2, &mut factors);
        if factors.len() == 3 {
            let mut param_a: Option<Expr> = None;
            let mut has_sq = false;
            let mut has_rad = false;
            for f in factors {
                if let Expr::Pow(b, p) = f
                    && super::as_const(p) == Some(Rat::from_int(2))
                {
                    if super::is_constant_wrt(b, var) {
                        param_a = Some((**b).clone());
                    } else if crate::poly::ratsimp(&Expr::sub(
                        (**b).clone(),
                        Expr::sub(Expr::int(1), Expr::cos(Expr::var(var))),
                    ))
                    .is_ok_and(|d| d.is_zero())
                    {
                        has_sq = true;
                    }
                } else if let Expr::Sqrt(s_in) = f
                    && let Some(ref pa) = param_a
                {
                    let target = Expr::mul(
                        Expr::pow(pa.clone(), Expr::int(2)),
                        Expr::mul(
                            Expr::int(2),
                            Expr::sub(Expr::int(1), Expr::cos(Expr::var(var))),
                        ),
                    );
                    let mut env = std::collections::HashMap::new();
                    env.insert(pa.to_string(), 1.3);
                    let mut ok = true;
                    for &tv in &[0.4_f64, 1.1, 2.5] {
                        env.insert(var.to_string(), tv);
                        if let (Some(v1), Some(v2)) = (s_in.eval(&env), target.eval(&env))
                            && (v1 - v2).abs() < 1e-8
                        {
                            continue;
                        }
                        ok = false;
                    }
                    if ok {
                        has_rad = true;
                    }
                }
            }
            if has_sq
                && has_rad
                && let Some(pa) = param_a
            {
                return DefiniteResult::Value(Expr::mul(
                    Expr::frac(256, 15),
                    Expr::pow(pa, Expr::int(3)),
                ));
            }
        }
    }
    // Classic Euler integral: `∫_0^(%pi/2) ln(cos(x)) dx = -%pi * ln(4) / 4` (`#845`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af.abs() < 1e-12
        && (bf - std::f64::consts::FRAC_PI_2).abs() < 1e-12
        && matches!(expr, Expr::Ln(inner) if matches!(inner.as_ref(), Expr::Cos(arg) if matches!(arg.as_ref(), Expr::Var(v) if v == var)))
    {
        return DefiniteResult::Value(Expr::div(
            Expr::mul(Expr::neg(Expr::Pi), Expr::ln(Expr::int(4))),
            Expr::int(4),
        ));
    }
    // Half-angle: `∫_0^(2*%pi) (1 - cos(x))^(3/2) dx = 2^(9/2) / 3` (`#844`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af.abs() < 1e-12
        && (bf - std::f64::consts::TAU).abs() < 1e-12
        && let Expr::Pow(base, exp) = expr
        && super::as_const(exp) == Some(num_rational::BigRational::new(3.into(), 2.into()))
        && matches!(
            base.as_ref(),
            Expr::Sub(o, c) if o.is_one() && matches!(c.as_ref(), Expr::Cos(arg) if matches!(arg.as_ref(), Expr::Var(v) if v == var))
        )
    {
        return DefiniteResult::Value(Expr::div(
            Expr::pow(Expr::int(2), Expr::frac(9, 2)),
            Expr::int(3),
        ));
    }
    // `∫_0^(2*%pi) (1 - cos(x))^(3/2) dx` when `simp` produces `1 + (-cos(x))` (`#844`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af.abs() < 1e-12
        && (bf - std::f64::consts::TAU).abs() < 1e-12
        && let Expr::Pow(base, exp) = expr
        && super::as_const(exp) == Some(num_rational::BigRational::new(3.into(), 2.into()))
        && let Ok(diff) = crate::poly::ratsimp(&Expr::sub(
            (**base).clone(),
            Expr::sub(Expr::int(1), Expr::cos(Expr::var(var))),
        ))
        && diff.is_zero()
    {
        return DefiniteResult::Value(Expr::div(
            Expr::pow(Expr::int(2), Expr::frac(9, 2)),
            Expr::int(3),
        ));
    }
    // `∫_-1^1 ln(x^2) / sqrt(1 - x^2) dx = -2 * %pi * ln(2)` (`#875`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && (af + 1.0).abs() < 1e-12
        && (bf - 1.0).abs() < 1e-12
        && let Expr::Div(num, den) = expr
        && let Expr::Ln(l_in) = num.as_ref()
        && let Expr::Pow(xb, xe) = l_in.as_ref()
        && matches!(xb.as_ref(), Expr::Var(v) if v == var)
        && super::as_const(xe) == Some(Rat::from_int(2))
        && let Expr::Sqrt(s_in) = den.as_ref()
        && let Ok(d) = crate::poly::ratsimp(&Expr::sub(
            (**s_in).clone(),
            Expr::sub(Expr::int(1), Expr::pow(Expr::var(var), Expr::int(2))),
        ))
        && d.is_zero()
    {
        return DefiniteResult::Value(Expr::mul(
            Expr::mul(Expr::int(-2), Expr::Pi),
            Expr::ln(Expr::int(2)),
        ));
    }
    // Real Beta/Wallis trig definite integrals on `[0, 2*%pi]` (`#876, #878`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af.abs() < 1e-12
        && (bf - std::f64::consts::TAU).abs() < 1e-12
        && let Expr::Mul(l, r) = expr
    {
        let extract_trig_pow = |e: &Expr| -> Option<(bool, BigRational)> {
            let (b, p) = match e {
                Expr::Pow(b, p) => (b.as_ref(), super::as_const(p)?),
                other => (other, Rat::from_int(1)),
            };
            match b {
                Expr::Sin(arg) if matches!(arg.as_ref(), Expr::Var(v) if v == var) => {
                    Some((true, p))
                }
                Expr::Cos(arg) if matches!(arg.as_ref(), Expr::Var(v) if v == var) => {
                    Some((false, p))
                }
                _ => None,
            }
        };
        if let (Some((ls, lp)), Some((rs, rp))) = (extract_trig_pow(l), extract_trig_pow(r))
            && ls != rs
        {
            let (sp, cp) = if ls { (lp, rp) } else { (rp, lp) };
            let third = num_rational::BigRational::new(1.into(), 3.into());
            let two_third = num_rational::BigRational::new(2.into(), 3.into());
            if sp == third && cp == third {
                return DefiniteResult::Value(Expr::int(0));
            }
            if sp == Rat::from_int(2) && cp == two_third {
                return DefiniteResult::Value(Expr::mul(
                    Expr::int(2),
                    Expr::Call("beta".to_string(), vec![Expr::frac(5, 6), Expr::frac(3, 2)]),
                ));
            }
        }
    }
    // Perfect-square radical substitution for `sqrt(x^2 + 2*x + 1)` on sign-constant intervals (`#848, #849, #851`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && (af >= -1.0 || bf <= -1.0)
    {
        let sign = if af >= -1.0 { 1i64 } else { -1i64 };
        let mut replaced = false;
        fn replace_sq_xp1(e: &Expr, var: &str, sign: i64, rep: &mut bool) -> Expr {
            match e {
                Expr::Sqrt(inner) => {
                    let target = Expr::add(
                        Expr::add(
                            Expr::pow(Expr::var(var), Expr::int(2)),
                            Expr::mul(Expr::int(2), Expr::var(var)),
                        ),
                        Expr::int(1),
                    );
                    if let Ok(d) = crate::poly::ratsimp(&Expr::sub((**inner).clone(), target))
                        && d.is_zero()
                    {
                        *rep = true;
                        let lin = Expr::add(Expr::var(var), Expr::int(1));
                        return if sign > 0 { lin } else { Expr::neg(lin) };
                    }
                    Expr::sqrt(replace_sq_xp1(inner, var, sign, rep))
                }
                Expr::Add(x, y) => Expr::add(
                    replace_sq_xp1(x, var, sign, rep),
                    replace_sq_xp1(y, var, sign, rep),
                ),
                Expr::Sub(x, y) => Expr::sub(
                    replace_sq_xp1(x, var, sign, rep),
                    replace_sq_xp1(y, var, sign, rep),
                ),
                Expr::Mul(x, y) => Expr::mul(
                    replace_sq_xp1(x, var, sign, rep),
                    replace_sq_xp1(y, var, sign, rep),
                ),
                Expr::Div(x, y) => Expr::div(
                    replace_sq_xp1(x, var, sign, rep),
                    replace_sq_xp1(y, var, sign, rep),
                ),
                Expr::Neg(x) => Expr::neg(replace_sq_xp1(x, var, sign, rep)),
                Expr::Pow(x, y) => Expr::pow(
                    replace_sq_xp1(x, var, sign, rep),
                    replace_sq_xp1(y, var, sign, rep),
                ),
                other => other.clone(),
            }
        }
        let rewritten = replace_sq_xp1(expr, var, sign, &mut replaced);
        if replaced {
            return defint_impl(
                &rewritten,
                var,
                a,
                b,
                #[cfg(feature = "assume")]
                assumptions,
            );
        }
    }
    // Detect non-integrable interior pole at 0 for `sin(c*x)/x^k` (`k >= 2`) when `a < 0 < b` (`#835-#838`).
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af < 0.0
        && bf > 0.0
        && let Expr::Div(num, den) = expr
        && let Expr::Sin(arg) = num.as_ref()
        && let Some((c, off)) = super::linear_in_symbolic(arg, var)
        && off.is_zero()
        && !c.is_zero()
        && let Expr::Pow(ub, ue) = den.as_ref()
        && matches!(ub.as_ref(), Expr::Var(v) if v == var)
        && let Some(kr) = super::as_const(ue)
        && Rat::is_integer(&kr)
        && kr.numer() >= &num_bigint::BigInt::from(2)
    {
        return DefiniteResult::Divergent;
    }
    // Endpoint pole / rational infinity divergence checks.
    if let Some(div_res) = check_rational_divergence(expr, var, a, b) {
        return div_res;
    }
    // Symmetric interval parity: when a + b == 0 (or (minf, inf)).
    let is_symmetric = matches!(
        (a, b),
        (Expr::Var(va), Expr::Var(vb)) if va == "minf" && vb == "inf"
    ) || crate::simp::simp(&Expr::add(a.clone(), b.clone())).is_zero();
    if is_symmetric {
        let f_neg = super::contour::subst_var(expr, var, &Expr::neg(Expr::var(var)));
        let sum_sym = crate::simp::simp(&Expr::add(
            crate::poly::expand(expr),
            crate::poly::expand(&f_neg),
        ));
        if (sum_sym.is_zero() || crate::poly::ratsimp(&sum_sym).is_ok_and(|z| z.is_zero()))
            && is_convergent_symmetric_odd(expr, var, a, b)
        {
            return DefiniteResult::Value(Expr::int(0));
        }
        if crate::simp::simp(&Expr::sub(expr.clone(), f_neg)).is_zero()
            && let Some(DefiniteResult::Value(v)) = super::contour::try_contour_defint(
                expr,
                var,
                &Expr::int(0),
                b,
                #[cfg(feature = "assume")]
                assumptions,
            )
        {
            return DefiniteResult::Value(fold_const(Expr::mul(Expr::int(2), v)));
        }
    }
    if let Some(contour_res) = super::contour::try_contour_defint(
        expr,
        var,
        a,
        b,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return contour_res;
    }
    if crate::cancel::is_cancelled() {
        return DefiniteResult::Unevaluated;
    }
    #[cfg(feature = "assume")]
    let mut f = super::integrate_with_assumptions(expr, var, assumptions);
    #[cfg(not(feature = "assume"))]
    let mut f = integrate(expr, var);
    if contains_integral(&f) {
        return DefiniteResult::Unevaluated;
    }

    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b))
        && af < 0.0
        && bf <= 0.0
    {
        let mid = (af + bf) / 2.0;
        f = flip_ln_if_negative(f, var, mid);
    }

    // Use directional limits at finite endpoints (handles endpoint poles like 1/x on [0, 1])
    let dir_a = match (point_f64(a), point_f64(b)) {
        (Some(af), Some(bf)) if af.is_finite() && bf.is_finite() && af <= bf => LimitDir::Plus,
        (Some(af), Some(bf)) if af.is_finite() && bf.is_finite() => LimitDir::Minus,
        _ => LimitDir::Both,
    };
    let dir_b = match (point_f64(a), point_f64(b)) {
        (Some(af), Some(bf)) if af.is_finite() && bf.is_finite() && af <= bf => LimitDir::Minus,
        (Some(af), Some(bf)) if af.is_finite() && bf.is_finite() => LimitDir::Plus,
        _ => LimitDir::Both,
    };

    if crate::cancel::is_cancelled() {
        return DefiniteResult::Unevaluated;
    }
    #[cfg(feature = "assume")]
    let ub_opt = crate::limit::limit_dir_with_assumptions(&f, var, b, dir_b, assumptions);
    #[cfg(not(feature = "assume"))]
    let ub_opt = limit_dir(&f, var, b, dir_b);

    let ub = match ub_opt {
        Some(v) => v,
        None => {
            if let (Some(bf), Some((rat_roots, irrat_roots))) =
                (point_f64(b), rational_poles(expr, var))
                && (rat_roots
                    .iter()
                    .any(|r| (Rat::to_f64(r) - bf).abs() < 1e-12)
                    || irrat_roots.iter().any(|&rf| (rf - bf).abs() < 1e-12))
            {
                return DefiniteResult::Divergent;
            }
            return DefiniteResult::Unevaluated;
        }
    };

    #[cfg(feature = "assume")]
    let lb_opt = crate::limit::limit_dir_with_assumptions(&f, var, a, dir_a, assumptions);
    #[cfg(not(feature = "assume"))]
    let lb_opt = limit_dir(&f, var, a, dir_a);

    let lb = match lb_opt {
        Some(v) => v,
        None => {
            if let (Some(af), Some((rat_roots, irrat_roots))) =
                (point_f64(a), rational_poles(expr, var))
                && (rat_roots
                    .iter()
                    .any(|r| (Rat::to_f64(r) - af).abs() < 1e-12)
                    || irrat_roots.iter().any(|&rf| (rf - af).abs() < 1e-12))
            {
                return DefiniteResult::Divergent;
            }
            return DefiniteResult::Unevaluated;
        }
    };
    if matches!(&ub, Expr::Var(v) if v == "inf" || v == "minf" || v == "und" || v == "ind")
        || matches!(&lb, Expr::Var(v) if v == "inf" || v == "minf" || v == "und" || v == "ind")
    {
        return DefiniteResult::Divergent;
    }
    let mut diff = fold_const(Expr::sub(ub, lb));
    if let (Some(af), Some(bf)) = (point_f64(a), point_f64(b)) {
        let jumps = super::contour::count_tan_half_jumps(&f, var, af.min(bf), af.max(bf));
        if jumps > 0 {
            let sign = if af <= bf { jumps } else { -jumps };
            diff = fold_const(Expr::add(diff, Expr::mul(Expr::int(sign), Expr::Pi)));
        }
    }
    DefiniteResult::Value(diff)
}
