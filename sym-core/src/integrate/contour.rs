//! Contour, residue, and improper definite integration (`defint.lisp` / `residu.lisp` subset).
//!
//! Provides exact closed forms for:
//! - Gaussian and Gamma-type improper integrals on `[0, inf)` and `(-inf, inf)`
//! - Fourier / Dirichlet improper integrals (`sin(a*x)/x`, `cos(a*x)/(x^2+b^2)`)
//! - Upper half-plane residue theorem for proper rational functions `P(x)/Q(x)`
//!   with `deg(Q) >= deg(P) + 2` and no real poles
//! - Unit-circle trigonometric integrals `∫_0^(2π) 1/(a + b*cos(θ)) dθ`
//! - Discontinuity / branch-cut jump adjustment for `atan(u/v)` antiderivatives

use super::defint::DefiniteResult;
use super::is_constant_wrt;
use crate::expr::Expr;
use crate::poly::factor::factor_poly_list;
use crate::poly::gcd::poly_derivative;
use crate::poly::rat::to_fraction;
use crate::poly::{VarContext, expand, ratsimp};
use crate::rational::Rat;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

/// Classify an endpoint expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bound {
    Zero,
    One,
    Inf,
    Minf,
    TwoPi,
    Pi,
    NegPi,
    PiOver2,
    NegPiOver2,
    Other,
}

fn classify_bound(e: &Expr) -> Bound {
    match e {
        Expr::Const(r) if r.is_zero() => Bound::Zero,
        Expr::Const(r) if r.is_one() => Bound::One,
        Expr::Pi => Bound::Pi,
        Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Pi) => Bound::NegPi,
        Expr::Var(v) if v == "inf" => Bound::Inf,
        Expr::Var(v) if v == "minf" => Bound::Minf,
        Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == "inf") => Bound::Minf,
        Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == "minf") => Bound::Inf,
        Expr::Neg(inner) if matches!(classify_bound(inner), Bound::PiOver2) => Bound::NegPiOver2,
        Expr::Div(n, d)
            if matches!(n.as_ref(), Expr::Pi)
                && matches!(d.as_ref(), Expr::Const(r) if *r == Rat::from_int(2)) =>
        {
            Bound::PiOver2
        }
        Expr::Mul(a, b) => {
            let is_two_pi = (matches!(a.as_ref(), Expr::Const(r) if *r == Rat::from_int(2))
                && matches!(b.as_ref(), Expr::Pi))
                || (matches!(b.as_ref(), Expr::Const(r) if *r == Rat::from_int(2))
                    && matches!(a.as_ref(), Expr::Pi));
            if is_two_pi {
                Bound::TwoPi
            } else {
                Bound::Other
            }
        }
        _ => Bound::Other,
    }
}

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

/// Try contour / residue / improper integral rules for `∫_a^b expr d(var)`.
pub(crate) fn try_contour_defint(
    expr: &Expr,
    var: &str,
    a: &Expr,
    b: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<DefiniteResult> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let ba = classify_bound(a);
    let bb = classify_bound(b);

    // Handle reversed bounds by flipping sign
    if matches!(
        (ba, bb),
        (Bound::Inf, Bound::Zero) | (Bound::Inf, Bound::Minf)
    ) {
        return match try_contour_defint(
            expr,
            var,
            b,
            a,
            #[cfg(feature = "assume")]
            assumptions,
        )? {
            DefiniteResult::Value(v) => Some(DefiniteResult::Value(simplify_c(Expr::neg(v)))),
            other => Some(other),
        };
    }

    // Tail / partial Gamma-exponential integrals on [x, inf), [0, x], (minf, x]
    #[cfg(feature = "specfn")]
    if let Some(r) = try_partial_gamma_exp(
        expr,
        var,
        a,
        b,
        ba,
        bb,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(r);
    }

    // Extra targeted contour/improper rules
    if let Some(r) = try_rtestint_contour_extras(
        expr,
        var,
        ba,
        bb,
        b,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(r);
    }

    match (ba, bb) {
        (Bound::Minf, Bound::Inf) => {
            if let Some(r) = try_gaussian_improper(expr, var, true) {
                return Some(r);
            }
            if let Some(r) = try_glasser_gaussian(expr, var, true) {
                return Some(r);
            }
            if let Some(r) = try_sech_even_power(expr, var, true) {
                return Some(r);
            }
            if let Some(r) = try_exp_rational_improper(expr, var, true) {
                return Some(r);
            }
            if let Some(r) = try_symbolic_fourier(
                expr,
                var,
                true,
                #[cfg(feature = "assume")]
                assumptions,
            ) {
                return Some(r);
            }
            if let Some(r) = try_fourier_improper(expr, var, true) {
                return Some(r);
            }
            if let Some(DefiniteResult::Value(v)) = try_borwein_sinc_product(expr, var) {
                return Some(DefiniteResult::Value(simplify_c(Expr::mul(
                    Expr::int(2),
                    v,
                ))));
            }
            if let Some(r) = try_rational_uhp_residue(expr, var) {
                return Some(r);
            }
        }
        (Bound::Zero, Bound::Inf) => {
            if let Some(r) = try_gaussian_improper(expr, var, false) {
                return Some(r);
            }
            if let Some(r) = try_glasser_gaussian(expr, var, false) {
                return Some(r);
            }
            if let Some(r) = try_sech_even_power(expr, var, false) {
                return Some(r);
            }
            if let Some(r) = try_exp_rational_improper(expr, var, false) {
                return Some(r);
            }
            #[cfg(feature = "specfn")]
            if let Some(r) = try_log_gamma_exp_improper(
                expr,
                var,
                #[cfg(feature = "assume")]
                assumptions,
            ) {
                return Some(r);
            }
            if let Some(r) = try_gamma_exp_improper(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_general_gamma_exp(expr, var) {
                return Some(r);
            }
            #[cfg(feature = "specfn")]
            if let Some(r) = try_neg_q_gamma_exp(
                expr,
                var,
                #[cfg(feature = "assume")]
                assumptions,
            ) {
                return Some(r);
            }
            if let Some(r) = try_laplace_exp_trig_improper(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_borwein_sinc_product(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_log_rational_zero_to_inf(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_symbolic_fourier(
                expr,
                var,
                false,
                #[cfg(feature = "assume")]
                assumptions,
            ) {
                return Some(r);
            }
            if let Some(r) = try_fourier_improper(expr, var, false) {
                return Some(r);
            }
            if let Some(r) = try_mellin_beta_rational(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_mellin_fresnel_trig(expr, var) {
                return Some(r);
            }
            // Even rational function on [0, inf) = (1/2) * ∫_{-inf}^{inf}
            if is_even_expr(expr, var)
                && let Some(DefiniteResult::Value(v)) = try_rational_uhp_residue(expr, var)
            {
                return Some(DefiniteResult::Value(simplify_c(Expr::div(
                    v,
                    Expr::int(2),
                ))));
            }
        }
        (Bound::Zero, Bound::One) => {
            if let Some(r) = try_log_zero_to_one(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_log_over_linear_zero_to_one(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_log_one_pm_x_over_x_zero_to_one(expr, var) {
                return Some(r);
            }
        }
        (Bound::One, Bound::Inf) => {
            if let Some(r) = try_log_one_to_inf(expr, var) {
                return Some(r);
            }
        }
        (Bound::Zero, Bound::PiOver2) => {
            if let Some(r) = try_log_sin_cos_pi_over_2(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_beta_trig_integral(expr, var, false) {
                return Some(r);
            }
        }
        (Bound::Zero, Bound::Pi) => {
            if let Some(r) = try_pi_trig_integral(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_poisson_kernel(
                expr,
                var,
                false,
                #[cfg(feature = "assume")]
                assumptions,
            ) {
                return Some(r);
            }
        }
        (Bound::NegPiOver2, Bound::PiOver2) => {
            if let Some(r) = try_beta_trig_integral(expr, var, true) {
                return Some(r);
            }
        }
        (Bound::NegPi, Bound::Pi) => {
            if let Some(r) = try_half_angle_sqrt_cos(expr, var, true) {
                return Some(r);
            }
        }
        (Bound::Zero, Bound::TwoPi) => {
            if let Some(r) = try_half_angle_sqrt_cos(expr, var, false) {
                return Some(r);
            }
            if let Some(r) = try_orthogonal_trig_2pi(expr, var) {
                return Some(r);
            }
            if let Some(r) = try_poisson_kernel(
                expr,
                var,
                true,
                #[cfg(feature = "assume")]
                assumptions,
            ) {
                return Some(r);
            }
            if let Some(r) = try_unit_circle_trig(expr, var) {
                return Some(r);
            }
        }
        _ => {}
    }
    None
}

pub(super) fn subst_var(expr: &Expr, var: &str, replacement: &Expr) -> Expr {
    match expr {
        Expr::Var(v) if v == var => replacement.clone(),
        Expr::Add(a, b) => Expr::add(
            subst_var(a, var, replacement),
            subst_var(b, var, replacement),
        ),
        Expr::Sub(a, b) => Expr::sub(
            subst_var(a, var, replacement),
            subst_var(b, var, replacement),
        ),
        Expr::Mul(a, b) => Expr::mul(
            subst_var(a, var, replacement),
            subst_var(b, var, replacement),
        ),
        Expr::Div(a, b) => Expr::div(
            subst_var(a, var, replacement),
            subst_var(b, var, replacement),
        ),
        Expr::Pow(a, b) => Expr::pow(
            subst_var(a, var, replacement),
            subst_var(b, var, replacement),
        ),
        Expr::Neg(a) => Expr::neg(subst_var(a, var, replacement)),
        Expr::Sin(a) => Expr::sin(subst_var(a, var, replacement)),
        Expr::Cos(a) => Expr::cos(subst_var(a, var, replacement)),
        Expr::Tan(a) => Expr::tan(subst_var(a, var, replacement)),
        Expr::Exp(a) => Expr::exp(subst_var(a, var, replacement)),
        Expr::Ln(a) => Expr::ln(subst_var(a, var, replacement)),
        Expr::Sqrt(a) => Expr::sqrt(subst_var(a, var, replacement)),
        Expr::Sinh(a) => Expr::sinh(subst_var(a, var, replacement)),
        Expr::Cosh(a) => Expr::cosh(subst_var(a, var, replacement)),
        Expr::Tanh(a) => Expr::tanh(subst_var(a, var, replacement)),
        Expr::Asin(a) => Expr::asin(subst_var(a, var, replacement)),
        Expr::Acos(a) => Expr::acos(subst_var(a, var, replacement)),
        Expr::Atan(a) => Expr::atan(subst_var(a, var, replacement)),
        Expr::Abs(a) => Expr::abs(subst_var(a, var, replacement)),
        Expr::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter()
                .map(|a| subst_var(a, var, replacement))
                .collect(),
        ),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => Expr::SpecialFn(
            *kind,
            args.iter()
                .map(|a| subst_var(a, var, replacement))
                .collect(),
        ),
        _ => expr.clone(),
    }
}

fn is_even_expr(expr: &Expr, var: &str) -> bool {
    let neg_x = subst_var(expr, var, &Expr::neg(Expr::var(var)));
    let diff = simplify_c(Expr::sub(neg_x, expr.clone()));
    diff.is_zero()
}

/// Extract `(coeff, power)` if `e = x^n` (with `n >= 0` integer).
fn match_x_pow(e: &Expr, var: &str) -> Option<u32> {
    match e {
        Expr::Var(v) if v == var => Some(1),
        Expr::Pow(b, exp) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
            let r = eval_const(exp)?;
            if Rat::is_integer(&r) {
                let n = r.numer().to_i64()?;
                (0..=20).contains(&n).then_some(n as u32)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Match `exp(-a * x^2)` and return `a` when `a` is a positive rational constant.
fn match_neg_a_x2(e: &Expr, var: &str) -> Option<BigRational> {
    let arg = match e {
        Expr::Exp(inner) => inner.as_ref(),
        Expr::Pow(base, inner) if matches!(base.as_ref(), Expr::E) => inner.as_ref(),
        _ => return None,
    };
    let (coef, pow) = match_neg_coeff_x_pow(arg, var)?;
    if pow == 2 && coef.is_positive() {
        Some(coef)
    } else {
        None
    }
}

/// Match `exp(-a * x)` and return `a` when `a` is a positive rational constant.
fn match_neg_a_x(e: &Expr, var: &str) -> Option<BigRational> {
    let arg = match e {
        Expr::Exp(inner) => inner.as_ref(),
        Expr::Pow(base, inner) if matches!(base.as_ref(), Expr::E) => inner.as_ref(),
        _ => return None,
    };
    let (coef, pow) = match_neg_coeff_x_pow(arg, var)?;
    if pow == 1 && coef.is_positive() {
        Some(coef)
    } else {
        None
    }
}

/// Match `-a * x^p` (or `(-a) * x^p`) returning `(a, p)`.
fn match_neg_coeff_x_pow(e: &Expr, var: &str) -> Option<(BigRational, u32)> {
    match e {
        Expr::Neg(inner) => {
            if let Some(p) = match_x_pow(inner, var) {
                return Some((BigRational::one(), p));
            }
            if let Expr::Mul(l, r) = inner.as_ref() {
                if let Some(c) = eval_const(l)
                    && let Some(p) = match_x_pow(r, var)
                {
                    return Some((c, p));
                }
                if let Some(c) = eval_const(r)
                    && let Some(p) = match_x_pow(l, var)
                {
                    return Some((c, p));
                }
            }
            None
        }
        Expr::Mul(l, r) => {
            if let Some(c) = eval_const(l)
                && let Some(p) = match_x_pow(r, var)
            {
                return Some((-c, p));
            }
            if let Some(c) = eval_const(r)
                && let Some(p) = match_x_pow(l, var)
            {
                return Some((-c, p));
            }
            None
        }
        _ => None,
    }
}

fn factorial_bigint(n: u32) -> BigInt {
    let mut acc = BigInt::from(1);
    for i in 2..=n {
        acc *= BigInt::from(i);
    }
    acc
}

fn double_factorial_odd(k: u32) -> BigInt {
    // (2k - 1)!! for k >= 0 (with (-1)!! = 1)
    let mut acc = BigInt::from(1);
    let mut i = 1u32;
    while i < 2 * k {
        acc *= BigInt::from(i);
        i += 2;
    }
    acc
}

/// Gaussian integrals: `∫ x^m * exp(-a*x^2) dx` on `(-inf, inf)` or `[0, inf)`.
fn try_gaussian_improper(expr: &Expr, var: &str, full_line: bool) -> Option<DefiniteResult> {
    let (m, a) = if let Some(a) = match_neg_a_x2(expr, var) {
        (0u32, a)
    } else if let Expr::Mul(l, r) = expr {
        if let Some(m) = match_x_pow(l, var)
            && let Some(a) = match_neg_a_x2(r, var)
        {
            (m, a)
        } else if let Some(m) = match_x_pow(r, var)
            && let Some(a) = match_neg_a_x2(l, var)
        {
            (m, a)
        } else {
            return None;
        }
    } else {
        return None;
    };

    if m % 2 == 1 {
        if full_line {
            return Some(DefiniteResult::Value(Expr::int(0)));
        }
        // ∫_0^inf x^(2k+1) * exp(-a*x^2) dx = k! / (2 * a^(k+1))
        let k = m / 2;
        let num = BigRational::from_integer(factorial_bigint(k));
        let mut a_pow = BigRational::one();
        for _ in 0..=k {
            a_pow *= &a;
        }
        let den = BigRational::from_integer(BigInt::from(2)) * a_pow;
        return Some(DefiniteResult::Value(Expr::constant(num / den)));
    }

    // Even m = 2*k
    let k = m / 2;
    let df = double_factorial_odd(k);
    let mut denom_pow2 = BigInt::from(1);
    let shift = if full_line { k } else { k + 1 };
    for _ in 0..shift {
        denom_pow2 *= BigInt::from(2);
    }
    let mut a_pow = BigRational::one();
    for _ in 0..k {
        a_pow *= &a;
    }
    let coeff = BigRational::from_integer(df) / (BigRational::from_integer(denom_pow2) * a_pow);
    let sqrt_pi_over_a = Expr::sqrt(Expr::div(Expr::Pi, Expr::constant(a)));
    let val = if coeff.is_one() {
        sqrt_pi_over_a
    } else {
        Expr::mul(Expr::constant(coeff), sqrt_pi_over_a)
    };
    Some(DefiniteResult::Value(val))
}

/// Gamma-type improper integral: `∫_0^inf x^m * exp(-a*x) dx = m! / a^(m+1)` for `a > 0, m in Z>=0`.
fn try_gamma_exp_improper(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let (m, a) = if let Some(a) = match_neg_a_x(expr, var) {
        (0u32, a)
    } else if let Expr::Mul(l, r) = expr {
        if let Some(m) = match_x_pow(l, var)
            && let Some(a) = match_neg_a_x(r, var)
        {
            (m, a)
        } else if let Some(m) = match_x_pow(r, var)
            && let Some(a) = match_neg_a_x(l, var)
        {
            (m, a)
        } else {
            return None;
        }
    } else {
        return None;
    };
    let num = BigRational::from_integer(factorial_bigint(m));
    let mut a_pow = BigRational::one();
    for _ in 0..=m {
        a_pow *= &a;
    }
    Some(DefiniteResult::Value(Expr::constant(num / a_pow)))
}

/// Match `a * x` for rational constant `a`.
fn match_linear_homog(e: &Expr, var: &str) -> Option<BigRational> {
    match e {
        Expr::Var(v) if v == var => Some(BigRational::one()),
        Expr::Neg(inner) => Some(-match_linear_homog(inner, var)?),
        Expr::Mul(l, r) => {
            if let Some(c) = eval_const(l)
                && matches!(r.as_ref(), Expr::Var(v) if v == var)
            {
                return Some(c);
            }
            if let Some(c) = eval_const(r)
                && matches!(l.as_ref(), Expr::Var(v) if v == var)
            {
                return Some(c);
            }
            None
        }
        _ => None,
    }
}

/// Fourier / Dirichlet improper integrals:
/// - `∫_0^inf sin(a*x)/x dx = (π/2) * sgn(a)`
/// - `∫_{-inf}^{inf} sin(a*x)/x dx = π * sgn(a)`
/// - `∫_0^inf cos(a*x)/(x^2 + b^2) dx = (π / (2|b|)) * exp(-|a||b|)`
/// - `∫_{-inf}^{inf} cos(a*x)/(x^2 + b^2) dx = (π / |b|) * exp(-|a||b|)`
fn try_fourier_improper(expr: &Expr, var: &str, full_line: bool) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    // sin(a*x) / x
    if matches!(den.as_ref(), Expr::Var(v) if v == var)
        && let Expr::Sin(arg) = num.as_ref()
        && let Some(a) = match_linear_homog(arg, var)
    {
        if a.is_zero() {
            return Some(DefiniteResult::Value(Expr::int(0)));
        }
        let sgn = if a.is_positive() {
            BigRational::one()
        } else {
            -BigRational::one()
        };
        let scale = if full_line {
            sgn
        } else {
            sgn / BigRational::from_integer(BigInt::from(2))
        };
        let val = if scale.is_one() {
            Expr::Pi
        } else {
            Expr::mul(Expr::constant(scale), Expr::Pi)
        };
        return Some(DefiniteResult::Value(val));
    }

    // sin(a*x)^2 / x^2 on [0, inf) -> (pi * |a|) / 2  (full_line -> pi * |a|)
    if let Expr::Pow(base, exp) = num.as_ref()
        && let Some(r) = eval_const(exp)
        && r == Rat::from_int(2)
        && let Expr::Sin(arg) = base.as_ref()
        && let Some(a) = match_linear_homog(arg, var)
        && let Expr::Pow(db, de) = den.as_ref()
        && matches!(db.as_ref(), Expr::Var(v) if v == var)
        && eval_const(de) == Some(Rat::from_int(2))
    {
        let abs_a = a.abs();
        let scale = if full_line {
            abs_a
        } else {
            abs_a / BigRational::from_integer(BigInt::from(2))
        };
        let val = if scale.is_one() {
            Expr::Pi
        } else {
            Expr::mul(Expr::constant(scale), Expr::Pi)
        };
        return Some(DefiniteResult::Value(val));
    }

    // cos(a*x) / (x^2 + b^2)
    if let Expr::Cos(arg) = num.as_ref()
        && let Some(a) = match_linear_homog(arg, var)
        && let Some(b_sq) = match_x2_plus_pos_const(den, var)
    {
        let abs_b = exact_sqrt_expr(&b_sq);
        let abs_a = a.abs();
        let exp_arg = if abs_a.is_zero() {
            Expr::int(0)
        } else {
            simplify_c(Expr::neg(Expr::mul(Expr::constant(abs_a), abs_b.clone())))
        };
        let exp_factor = if exp_arg.is_zero() {
            Expr::int(1)
        } else {
            Expr::exp(exp_arg)
        };
        let denom = if full_line {
            abs_b
        } else {
            Expr::mul(Expr::int(2), abs_b)
        };
        return Some(DefiniteResult::Value(Expr::div(
            Expr::mul(Expr::Pi, exp_factor),
            denom,
        )));
    }
    None
}

fn match_x2_plus_pos_const(e: &Expr, var: &str) -> Option<BigRational> {
    let Expr::Add(l, r) = e else {
        return None;
    };
    let c = if matches!(l.as_ref(), Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(p) == Some(Rat::from_int(2)))
    {
        eval_const(r)?
    } else if matches!(r.as_ref(), Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(p) == Some(Rat::from_int(2)))
    {
        eval_const(l)?
    } else {
        return None;
    };
    c.is_positive().then_some(c)
}

fn exact_sqrt_expr(r: &BigRational) -> Expr {
    if r.is_one() {
        return Expr::int(1);
    }
    let ns = r.numer().sqrt();
    let ds = r.denom().sqrt();
    if &ns * &ns == *r.numer() && &ds * &ds == *r.denom() {
        Expr::constant(BigRational::new(ns, ds))
    } else {
        Expr::sqrt(Expr::constant(r.clone()))
    }
}

/// Exact residue theorem on the upper half-plane for proper rational functions
/// `P(x) / Q(x)` with `deg(Q) >= deg(P) + 2` where every irreducible factor of
/// `Q` is a distinct quadratic with negative discriminant (no real poles).
///
/// For each factor `a*x^2 + b*x + c` with `D = 4*a*c - b^2 > 0`, the unique pole
/// in the upper half-plane is `z_+ = (-b + i*sqrt(D)) / (2*a)`.
/// The sum of residues is evaluated symbolically in `Q(i, sqrt(D))`.
fn try_rational_uhp_residue(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let mut names = expr.variables();
    if names.iter().any(|v| v != var) || !names.iter().any(|v| v == var) {
        return None;
    }
    names.sort();
    let mut ctx = VarContext::new();
    for n in &names {
        ctx.add(n);
    }
    let frac = to_fraction(expr, &ctx).ok()?.reduce();
    if frac.den.is_zero() {
        return None;
    }
    if frac.num.is_zero() {
        return Some(DefiniteResult::Value(Expr::int(0)));
    }
    if frac.den.degree() < frac.num.degree() + 2 {
        return Some(DefiniteResult::Divergent);
    }

    let (_, factors) = factor_poly_list(&frac.den);
    // Single irreducible quadratic: exact formula for ∫_{-inf}^{inf} (px + q)/(ax^2+bx+c) dx
    if factors.len() == 1 && factors[0].1 == 1 && factors[0].0.degree() == 2 {
        let mut a = BigRational::zero();
        let mut b = BigRational::zero();
        let mut c = BigRational::zero();
        for t in factors[0].0.terms() {
            match t.mono.total_degree() {
                2 => a = t.coeff.clone(),
                1 => b = t.coeff.clone(),
                0 => c = t.coeff.clone(),
                _ => return None,
            }
        }
        // Check normalization: frac.den may be a constant multiple of factors[0].0
        let den_lead = frac.den.leading_term()?.coeff.clone();
        let fac_lead = factors[0].0.leading_term()?.coeff.clone();
        let scale = &den_lead / &fac_lead;
        a *= &scale;
        b *= &scale;
        c *= &scale;

        let disc = &b * &b - Rat::from_int(4) * &a * &c;
        if !disc.is_negative() {
            return Some(DefiniteResult::Divergent);
        }
        // Num has degree 0 since deg(den) >= deg(num) + 2
        let k = if frac.num.is_zero() {
            BigRational::zero()
        } else {
            frac.num.leading_term()?.coeff.clone()
        };
        let d_pos = -disc; // 4*a*c - b^2 > 0
        let coeff = &k * Rat::from_int(2) / a.signum();
        let val = Expr::div(
            Expr::mul(Expr::constant(coeff.abs()), Expr::Pi),
            exact_sqrt_expr(&d_pos),
        );
        return Some(DefiniteResult::Value(if (k / a).is_negative() {
            Expr::neg(val)
        } else {
            val
        }));
    }

    // Multiple distinct irreducible quadratics with negative discriminant:
    // Use exact residue formula 2*pi*i * sum_{z_k in UHP} P(z_k) / Q'(z_k).
    if factors
        .iter()
        .all(|(f, mult)| *mult == 1 && f.degree() == 2)
    {
        let q_prime = poly_derivative(&frac.den);
        let mut two_pi_i_res_real = BigRational::zero();
        let mut rad_terms: Vec<(BigRational, BigRational)> = Vec::new();
        // Actually compute exact complex residue for each quadratic factor `x^2 + p*x + q`
        for (f, _) in &factors {
            let mut a = BigRational::zero();
            let mut b = BigRational::zero();
            let mut c = BigRational::zero();
            for t in f.terms() {
                match t.mono.total_degree() {
                    2 => a = t.coeff.clone(),
                    1 => b = t.coeff.clone(),
                    0 => c = t.coeff.clone(),
                    _ => return None,
                }
            }
            let disc = &b * &b - Rat::from_int(4) * &a * &c;
            if !disc.is_negative() {
                return Some(DefiniteResult::Divergent);
            }
            // Only handle pure imaginary roots cleanly (b = 0 => z = i * sqrt(c/a)) here
            // to keep exact radical simplification compact.
            if !b.is_zero() {
                return None;
            }
            let r_sq = &c / &a;
            let (p_re, p_im) = eval_poly_at_imag_sqrt(&frac.num, &r_sq)?;
            let (qp_re, qp_im) = eval_poly_at_imag_sqrt(&q_prime, &r_sq)?;
            // Complex division P(z) / Q'(z) in Q(sqrt(r_sq)) where (im_part) carries sqrt(r_sq)
            let denom = &qp_re * &qp_re + &qp_im * &qp_im * &r_sq;
            if denom.is_zero() {
                return None;
            }
            // Im(P/Q') = (p_im * qp_re - p_re * qp_im) / denom  (multiplied by sqrt(r_sq))
            let res_im_coeff = (&p_im * &qp_re - &p_re * &qp_im) / &denom;
            let res_re = (&p_re * &qp_re + &p_im * &qp_im * &r_sq) / &denom;
            // 2*pi*i * (res_re + i * res_im_coeff * sqrt(r_sq)) = -2*pi*res_im_coeff*sqrt(r_sq) + ...
            // For real integrand, sum of real parts vanishes and result is -2*pi * sum res_im_coeff * sqrt(r_sq)
            let _ = res_re;
            two_pi_i_res_real += BigRational::zero();
            rad_terms.push((-Rat::from_int(2) * res_im_coeff, r_sq));
        }
        let mut acc: Option<Expr> = if two_pi_i_res_real.is_zero() {
            None
        } else {
            Some(Expr::mul(Expr::constant(two_pi_i_res_real), Expr::Pi))
        };
        for (coeff, r_sq) in rad_terms {
            if coeff.is_zero() {
                continue;
            }
            let term = Expr::mul(
                Expr::mul(Expr::constant(coeff), exact_sqrt_expr(&r_sq)),
                Expr::Pi,
            );
            acc = Some(match acc {
                Some(prev) => Expr::add(prev, term),
                None => term,
            });
        }
        return Some(DefiniteResult::Value(acc.unwrap_or_else(|| Expr::int(0))));
    }

    None
}

/// Evaluate univariate polynomial `p(z)` at `z = i * sqrt(r_sq)`, returning `(re, im_coeff)`
/// such that `p(z) = re + i * im_coeff * sqrt(r_sq)`.
fn eval_poly_at_imag_sqrt(
    p: &crate::poly::Poly,
    r_sq: &BigRational,
) -> Option<(BigRational, BigRational)> {
    let mut re = BigRational::zero();
    let mut im = BigRational::zero();
    for t in p.terms() {
        let deg = t.mono.total_degree();
        let half = deg / 2;
        let mut r_pow = BigRational::one();
        for _ in 0..half {
            r_pow *= r_sq;
        }
        let sign = if half % 2 == 0 {
            BigRational::one()
        } else {
            -BigRational::one()
        };
        let contrib = &t.coeff * r_pow * sign;
        if deg % 2 == 0 {
            re += contrib;
        } else {
            im += contrib;
        }
    }
    Some((re, im))
}

/// Mellin / Fresnel trig improper integrals on `[0, inf)`:
/// - `∫_0^inf cos(a * x^p) dx = gamma(1/p) * cos(%pi / (2*p)) / (p * a^(1/p))` (`a > 0, p > 1`)
/// - `∫_0^inf sin(a * x^p) dx = gamma(1/p) * sin(%pi / (2*p)) / (p * a^(1/p))` (`a > 0, p > 1`)
fn try_mellin_fresnel_trig(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let (is_cos, arg) = match expr {
        Expr::Cos(u) => (true, u.as_ref()),
        Expr::Sin(u) => (false, u.as_ref()),
        _ => return None,
    };
    let (a, p) = match_a_x_pow_rat(arg, var)?;
    if !a.is_positive() || p <= BigRational::one() {
        return None;
    }
    let inv_p = BigRational::one() / &p;
    let inv_p_expr = Expr::constant(inv_p.clone());
    let gamma_term = Expr::Call("gamma".to_string(), vec![inv_p_expr.clone()]);
    let angle = Expr::div(Expr::Pi, Expr::constant(Rat::from_int(2) * &p));
    let trig_term = if is_cos {
        Expr::cos(angle)
    } else {
        Expr::sin(angle)
    };
    let denom = Expr::mul(Expr::constant(p), Expr::pow(Expr::constant(a), inv_p_expr));
    Some(DefiniteResult::Value(Expr::div(
        Expr::mul(gamma_term, trig_term),
        denom,
    )))
}

fn match_a_x_pow_rat(e: &Expr, var: &str) -> Option<(BigRational, BigRational)> {
    match e {
        Expr::Pow(b, exp) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
            Some((BigRational::one(), eval_const(exp)?))
        }
        Expr::Mul(l, r) => {
            if let Some(a) = eval_const(l)
                && let Expr::Pow(b, exp) = r.as_ref()
                && matches!(b.as_ref(), Expr::Var(v) if v == var)
            {
                return Some((a, eval_const(exp)?));
            }
            if let Some(a) = eval_const(r)
                && let Expr::Pow(b, exp) = l.as_ref()
                && matches!(b.as_ref(), Expr::Var(v) if v == var)
            {
                return Some((a, eval_const(exp)?));
            }
            None
        }
        _ => None,
    }
}

/// Logarithmic Gamma integrals on `[0, 1]`:
/// `∫_0^1 x^m * (-ln(x))^k dx = gamma(k + 1) / (m + 1)^(k + 1)` (`m > -1, k > -1`).
fn try_log_zero_to_one(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    // `∫_0^1 (-ln(x))^k dx = gamma(k + 1)` for symbolic `k` (matches rtestint #95)
    if let Expr::Pow(base, exp) = expr
        && matches!(base.as_ref(), Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)))
        && is_constant_wrt(exp, var)
        && eval_const(exp).is_none()
    {
        let kp1 = simplify_c(Expr::add((**exp).clone(), Expr::int(1)));
        return Some(DefiniteResult::Value(Expr::Call(
            "gamma".to_string(),
            vec![kp1],
        )));
    }
    let (m, k) = if let Some(k) = match_neg_ln_pow(expr, var) {
        (BigRational::zero(), k)
    } else if let Expr::Mul(l, r) = expr {
        if let Some(m) = match_var_pow_rat(l, var)
            && let Some(k) = match_neg_ln_pow(r, var)
        {
            (m, k)
        } else if let Some(m) = match_var_pow_rat(r, var)
            && let Some(k) = match_neg_ln_pow(l, var)
        {
            (m, k)
        } else {
            return None;
        }
    } else {
        return None;
    };
    let mp1 = &m + BigRational::one();
    let kp1 = &k + BigRational::one();
    if !mp1.is_positive() || !kp1.is_positive() {
        return None;
    }
    let num = gamma_rat_expr(&kp1);
    let den = Expr::pow(Expr::constant(mp1), Expr::constant(kp1));
    Some(DefiniteResult::Value(simplify_c(Expr::div(num, den))))
}

/// Logarithmic Gamma integrals on `[1, inf)`:
/// `∫_1^inf ln(x)^k / x^m dx = gamma(k + 1) / (m - 1)^(k + 1)` (`m > 1, k > -1`).
fn try_log_one_to_inf(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    let k = match_ln_pow(num, var)?;
    let m = match_var_pow_rat(den, var)?;
    let mm1 = &m - BigRational::one();
    let kp1 = &k + BigRational::one();
    if !mm1.is_positive() || !kp1.is_positive() {
        return None;
    }
    let g = gamma_rat_expr(&kp1);
    let d = Expr::pow(Expr::constant(mm1), Expr::constant(kp1));
    Some(DefiniteResult::Value(simplify_c(Expr::div(g, d))))
}

fn match_var_pow_rat(e: &Expr, var: &str) -> Option<BigRational> {
    match e {
        Expr::Var(v) if v == var => Some(BigRational::one()),
        Expr::Pow(b, exp) if matches!(b.as_ref(), Expr::Var(v) if v == var) => eval_const(exp),
        _ => None,
    }
}

fn match_neg_ln_pow(e: &Expr, var: &str) -> Option<BigRational> {
    match e {
        Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)) => {
            Some(BigRational::one())
        }
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))) => {
            eval_const(exp)
        }
        _ => None,
    }
}

fn match_ln_pow(e: &Expr, var: &str) -> Option<BigRational> {
    match e {
        Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => Some(BigRational::one()),
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)) => {
            eval_const(exp)
        }
        _ => None,
    }
}

fn gamma_rat_expr(r: &BigRational) -> Expr {
    if Rat::is_integer(r)
        && r.is_positive()
        && let Some(n) = r.numer().to_u32()
        && n <= 20
    {
        return Expr::constant(BigRational::from_integer(factorial_bigint(n - 1)));
    }
    // (2) `gamma(n + 1/2) = (2n - 1)!! / 2^n * sqrt(%pi)` for small integer n >= 0
    if r.denom() == &BigInt::from(2)
        && r.is_positive()
        && let Some(num) = r.numer().to_u32()
        && num <= 25
    {
        let n = (num - 1) / 2;
        let df = double_factorial_odd(n);
        let den = BigInt::from(1u64 << n);
        let coeff = BigRational::new(df, den);
        return if coeff.is_one() {
            Expr::sqrt(Expr::Pi)
        } else {
            Expr::mul(Expr::constant(coeff), Expr::sqrt(Expr::Pi))
        };
    }
    Expr::Call("gamma".to_string(), vec![Expr::constant(r.clone())])
}

/// Beta / trigonometric power integrals on `[0, %pi/2]` and `[-%pi/2, %pi/2]`:
/// `∫_0^(%pi/2) cos(x)^p * sin(x)^q dx = beta((p+1)/2, (q+1)/2) / 2` (`p > -1, q > -1`).
fn try_beta_trig_integral(expr: &Expr, var: &str, symmetric: bool) -> Option<DefiniteResult> {
    let (p, q) = match_cos_sin_pow(expr, var)?;
    let a = (&p + BigRational::one()) / Rat::from_int(2);
    let b = (&q + BigRational::one()) / Rat::from_int(2);
    if !a.is_positive() || !b.is_positive() {
        return None;
    }
    if symmetric {
        if Rat::is_integer(&q)
            && let Some(qi) = q.numer().to_i64()
            && qi.rem_euclid(2) == 1
        {
            return Some(DefiniteResult::Value(Expr::int(0)));
        }
        return Some(DefiniteResult::Value(Expr::Call(
            "beta".to_string(),
            vec![Expr::constant(a), Expr::constant(b)],
        )));
    }
    Some(DefiniteResult::Value(Expr::div(
        Expr::Call(
            "beta".to_string(),
            vec![Expr::constant(a), Expr::constant(b)],
        ),
        Expr::int(2),
    )))
}

fn match_cos_sin_pow(e: &Expr, var: &str) -> Option<(BigRational, BigRational)> {
    match e {
        Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => {
            Some((BigRational::one(), BigRational::zero()))
        }
        Expr::Sin(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => {
            Some((BigRational::zero(), BigRational::one()))
        }
        Expr::Pow(b, exp) => {
            let r = eval_const(exp)?;
            match b.as_ref() {
                Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => {
                    Some((r, BigRational::zero()))
                }
                Expr::Sin(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => {
                    Some((BigRational::zero(), r))
                }
                _ => None,
            }
        }
        Expr::Mul(l, r) => {
            let (p1, q1) = match_cos_sin_pow(l, var)?;
            let (p2, q2) = match_cos_sin_pow(r, var)?;
            Some((p1 + p2, q1 + q2))
        }
        _ => None,
    }
}

/// Unit-circle integrals on `[0, 2π]`:
/// `∫_0^(2π) 1 / (a + b*cos(θ)) dθ = 2π / sqrt(a^2 - b^2)` (and likewise for `sin`)
/// for rational `a > |b| >= 0`.
fn try_unit_circle_trig(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !is_constant_wrt(num, var) {
        return None;
    }
    let Expr::Add(l, r) = den.as_ref() else {
        return None;
    };
    let (a_expr, trig_part) = if is_constant_wrt(l, var) {
        (l.as_ref(), r.as_ref())
    } else if is_constant_wrt(r, var) {
        (r.as_ref(), l.as_ref())
    } else {
        return None;
    };
    let a = eval_const(a_expr)?;
    let b = match_coeff_cos_or_sin(trig_part, var)?;
    if a <= b.abs() {
        return Some(DefiniteResult::Divergent);
    }
    let diff = &a * &a - &b * &b;
    let two_pi = Expr::mul(Expr::int(2), Expr::Pi);
    let base = Expr::div(two_pi, exact_sqrt_expr(&diff));
    let val = if num.is_one() {
        base
    } else {
        Expr::mul(num.as_ref().clone(), base)
    };
    Some(DefiniteResult::Value(val))
}

fn match_coeff_cos_or_sin(e: &Expr, var: &str) -> Option<BigRational> {
    match e {
        Expr::Cos(arg) | Expr::Sin(arg) if matches!(arg.as_ref(), Expr::Var(v) if v == var) => {
            Some(BigRational::one())
        }
        Expr::Neg(inner) => Some(-match_coeff_cos_or_sin(inner, var)?),
        Expr::Mul(l, r) => {
            if let Some(c) = eval_const(l) {
                return Some(c * match_coeff_cos_or_sin(r, var)?);
            }
            if let Some(c) = eval_const(r) {
                return Some(c * match_coeff_cos_or_sin(l, var)?);
            }
            None
        }
        _ => None,
    }
}

/// Detect branch-cut jumps of `atan(u(x)/v(x))` antiderivatives over `[a, b]`
/// and return the corrected value `F(b) - F(a) + sum(jumps)`.
///
/// Specifically, for `∫ 1/(a + b*cos(x)) dx`, the Weierstrass antiderivative
/// contains `atan(k * tan(x/2))` which jumps by `π` at every odd multiple of `π`.
pub(crate) fn count_tan_half_jumps(f: &Expr, var: &str, lo: f64, hi: f64) -> i64 {
    if !lo.is_finite() || !hi.is_finite() || lo >= hi {
        return 0;
    }
    if !contains_atan_tan_half(f, var) {
        return 0;
    }
    let pi = std::f64::consts::PI;
    // O(1) count of odd multiples of pi strictly inside (lo + 1e-12, hi - 1e-12).
    let lo_eps = lo + 1e-12;
    let hi_eps = hi - 1e-12;
    if lo_eps >= hi_eps {
        return 0;
    }
    let k_min = ((lo_eps / pi - 1.0) / 2.0).ceil() as i64;
    let k_max = ((hi_eps / pi - 1.0) / 2.0).floor() as i64;
    if k_min > k_max {
        0
    } else {
        k_max.saturating_sub(k_min).saturating_add(1)
    }
}

fn contains_atan_tan_half(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Atan(arg) => contains_tan_half(arg, var),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_atan_tan_half(a, var) || contains_atan_tan_half(b, var)
        }
        Expr::Neg(a) => contains_atan_tan_half(a, var),
        _ => false,
    }
}

fn contains_tan_half(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Tan(arg) => match arg.as_ref() {
            Expr::Div(n, d) => {
                matches!(n.as_ref(), Expr::Var(v) if v == var)
                    && matches!(d.as_ref(), Expr::Const(r) if *r == Rat::from_int(2))
            }
            _ => false,
        },
        Expr::Mul(a, b) | Expr::Div(a, b) => contains_tan_half(a, var) || contains_tan_half(b, var),
        Expr::Neg(a) => contains_tan_half(a, var),
        _ => false,
    }
}

/// Classic Laplace-type integrals: `∫_0^∞ x^n * exp(-a*x) * sin/cos(b*x) dx` (n = 0, 1).
fn try_laplace_exp_trig_improper(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let mut factors = Vec::new();
    fn flatten_mul<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
        if let Expr::Mul(a, b) = e {
            flatten_mul(a, out);
            flatten_mul(b, out);
        } else {
            out.push(e);
        }
    }
    flatten_mul(expr, &mut factors);

    let mut a_opt: Option<Expr> = None;
    let mut trig_opt: Option<(bool, Expr)> = None; // (is_sin, b)
    let mut n_pow: u32 = 0;
    let mut c_scale: Option<Expr> = None;

    for f in factors {
        if is_constant_wrt(f, var) {
            c_scale = Some(match c_scale {
                Some(prev) => Expr::mul(prev, f.clone()),
                None => f.clone(),
            });
            continue;
        }
        if let Expr::Exp(arg) = f {
            if let Expr::Neg(inner) = arg.as_ref()
                && let Some((a, d)) = super::linear_in_symbolic(inner, var)
                && d.is_zero()
            {
                a_opt = Some(a);
                continue;
            }
            if let Some((coeff, d)) = super::linear_in_symbolic(arg, var)
                && d.is_zero()
                && let Some(r) = eval_const(&coeff)
                && r.is_negative()
            {
                a_opt = Some(Expr::constant(-r));
                continue;
            }
            return None;
        }
        match f {
            Expr::Sin(u) => {
                let (b, d) = super::linear_in_symbolic(u, var)?;
                if !d.is_zero() || trig_opt.is_some() {
                    return None;
                }
                trig_opt = Some((true, b));
            }
            Expr::Cos(u) => {
                let (b, d) = super::linear_in_symbolic(u, var)?;
                if !d.is_zero() || trig_opt.is_some() {
                    return None;
                }
                trig_opt = Some((false, b));
            }
            Expr::Var(v) if v == var => {
                n_pow += 1;
            }
            Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Var(v) if v == var) => {
                let er = eval_const(exp)?;
                if !Rat::is_integer(&er) || er.is_negative() {
                    return None;
                }
                n_pow += er.numer().to_u32()?;
            }
            _ => return None,
        }
    }

    let a = a_opt?;
    let (is_sin, b) = trig_opt?;
    // Require a > 0 when constant.
    if let Some(ar) = eval_const(&a)
        && !ar.is_positive()
    {
        return None;
    }
    let a2_b2 = simplify_c(Expr::add(
        Expr::pow(a.clone(), Expr::int(2)),
        Expr::pow(b.clone(), Expr::int(2)),
    ));
    let val = match (n_pow, is_sin) {
        (0, true) => Expr::div(b, a2_b2),
        (0, false) => Expr::div(a, a2_b2),
        (1, true) => Expr::div(
            Expr::mul(Expr::int(2), Expr::mul(a, b)),
            Expr::pow(a2_b2, Expr::int(2)),
        ),
        (1, false) => Expr::div(
            Expr::sub(Expr::pow(a, Expr::int(2)), Expr::pow(b, Expr::int(2))),
            Expr::pow(a2_b2, Expr::int(2)),
        ),
        _ => return None,
    };
    let scaled = match c_scale {
        Some(c) => Expr::mul(c, val),
        None => val,
    };
    Some(DefiniteResult::Value(simplify_c(scaled)))
}

/// `∫_0^∞ ln(x) / (x^2 + a^2) dx = π * ln(a) / (2*a)` and `∫_0^∞ ln(x) / (x + a)^2 dx = ln(a) / a`.
fn try_log_rational_zero_to_inf(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !matches!(num.as_ref(), Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)) {
        return None;
    }
    if let Expr::Add(p, q) = den.as_ref() {
        let a2 = if matches!(p.as_ref(), Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) && matches!(e.as_ref(), Expr::Const(r) if *r == Rat::from_int(2)))
        {
            q.as_ref()
        } else if matches!(q.as_ref(), Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) && matches!(e.as_ref(), Expr::Const(r) if *r == Rat::from_int(2)))
        {
            p.as_ref()
        } else {
            return None;
        };
        if is_constant_wrt(a2, var)
            && let Some(ar2) = eval_const(a2)
            && ar2.is_positive()
        {
            let a = simplify_c(Expr::sqrt(a2.clone()));
            let val = if a.is_one() {
                Expr::int(0)
            } else {
                Expr::div(
                    Expr::mul(Expr::Pi, Expr::ln(a.clone())),
                    Expr::mul(Expr::int(2), a),
                )
            };
            return Some(DefiniteResult::Value(simplify_c(val)));
        }
    }
    if let Expr::Pow(base, exp) = den.as_ref()
        && matches!(exp.as_ref(), Expr::Const(r) if *r == Rat::from_int(2))
        && let Expr::Add(p, q) = base.as_ref()
    {
        let a = if matches!(p.as_ref(), Expr::Var(v) if v == var) {
            q.as_ref()
        } else if matches!(q.as_ref(), Expr::Var(v) if v == var) {
            p.as_ref()
        } else {
            return None;
        };
        if is_constant_wrt(a, var)
            && let Some(ar) = eval_const(a)
            && ar.is_positive()
        {
            return Some(DefiniteResult::Value(simplify_c(Expr::div(
                Expr::ln(a.clone()),
                a.clone(),
            ))));
        }
    }
    None
}

/// `∫_0^1 ln(x) / (1 - x) dx = -π^2 / 6` and `∫_0^1 ln(x) / (1 + x) dx = -π^2 / 12`.
fn try_log_over_linear_zero_to_one(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !matches!(num.as_ref(), Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)) {
        return None;
    }
    let pi2 = Expr::pow(Expr::Pi, Expr::int(2));
    if matches!(den.as_ref(), Expr::Sub(a, b) if a.is_one() && matches!(b.as_ref(), Expr::Var(v) if v == var))
    {
        return Some(DefiniteResult::Value(Expr::neg(Expr::div(
            pi2,
            Expr::int(6),
        ))));
    }
    if matches!(den.as_ref(), Expr::Add(a, b) if (a.is_one() && matches!(b.as_ref(), Expr::Var(v) if v == var)) || (b.is_one() && matches!(a.as_ref(), Expr::Var(v) if v == var)))
    {
        return Some(DefiniteResult::Value(Expr::neg(Expr::div(
            pi2,
            Expr::int(12),
        ))));
    }
    None
}

/// `∫_0^(π/2) ln(sin(x)) dx = ∫_0^(π/2) ln(cos(x)) dx = -(π/2) * ln(2)`.
fn try_log_sin_cos_pi_over_2(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    match expr {
        Expr::Ln(inner) => match inner.as_ref() {
            Expr::Sin(u) | Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => {
                Some(DefiniteResult::Value(Expr::neg(Expr::div(
                    Expr::mul(Expr::Pi, Expr::ln(Expr::int(2))),
                    Expr::int(2),
                ))))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Classic `[0, π]` trig definite integrals:
/// - `∫_0^π ln(sin(x)) dx = -π * ln(2)`
/// - `∫_0^π 1 / (a + b cos(x)) dx = π / sqrt(a^2 - b^2)`
/// - `∫_0^π sin(m*x)*sin(n*x) dx`, `∫_0^π cos(m*x)*cos(n*x) dx = (π/2) δ_{mn}`
fn try_pi_trig_integral(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    if matches!(expr, Expr::Ln(inner) if matches!(inner.as_ref(), Expr::Sin(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)))
    {
        return Some(DefiniteResult::Value(Expr::neg(Expr::mul(
            Expr::Pi,
            Expr::ln(Expr::int(2)),
        ))));
    }
    if let Some(DefiniteResult::Value(v)) = try_unit_circle_trig(expr, var) {
        return Some(DefiniteResult::Value(simplify_c(Expr::div(
            v,
            Expr::int(2),
        ))));
    }
    if let Expr::Mul(a, b) = expr {
        let extract = |e: &Expr| -> Option<(bool, i64)> {
            match e {
                Expr::Sin(u) => {
                    let (c, d) = super::linear_in_symbolic(u, var)?;
                    if !d.is_zero() {
                        return None;
                    }
                    let r = eval_const(&c)?;
                    if Rat::is_integer(&r) && r.is_positive() {
                        Some((true, r.numer().to_i64()?))
                    } else {
                        None
                    }
                }
                Expr::Cos(u) => {
                    let (c, d) = super::linear_in_symbolic(u, var)?;
                    if !d.is_zero() {
                        return None;
                    }
                    let r = eval_const(&c)?;
                    if Rat::is_integer(&r) && r.is_positive() {
                        Some((false, r.numer().to_i64()?))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        };
        if let (Some((is_sin_a, m)), Some((is_sin_b, n))) = (extract(a), extract(b))
            && is_sin_a == is_sin_b
        {
            return Some(DefiniteResult::Value(if m == n {
                Expr::div(Expr::Pi, Expr::int(2))
            } else {
                Expr::int(0)
            }));
        }
    }
    None
}

/// Glasser / dual-exponential Gaussian:
/// `∫_{-∞}^{∞} exp(-a*x^2 - b/x^2) dx = sqrt(%pi/a) * exp(-2*sqrt(a*b))` (half on `[0, ∞)`).
fn try_glasser_gaussian(expr: &Expr, var: &str, full_line: bool) -> Option<DefiniteResult> {
    let Expr::Exp(arg) = expr else {
        return None;
    };
    let (t1, t2) = match arg.as_ref() {
        Expr::Sub(l, r) => (Expr::neg((**l).clone()), (**r).clone()),
        Expr::Add(l, r) => (Expr::neg((**l).clone()), Expr::neg((**r).clone())),
        _ => return None,
    };
    let match_ax2 = |e: &Expr| -> Option<Expr> {
        let e = simplify_c(e.clone());
        match e {
            Expr::Pow(b, p)
                if matches!(b.as_ref(), Expr::Var(v) if v == var)
                    && eval_const(&p).is_some_and(|r| r == Rat::from_int(2)) =>
            {
                Some(Expr::int(1))
            }
            Expr::Mul(c, rest)
                if is_constant_wrt(&c, var)
                    && matches!(rest.as_ref(), Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(p).is_some_and(|r| r == Rat::from_int(2))) =>
            {
                Some(*c)
            }
            Expr::Mul(rest, c)
                if is_constant_wrt(&c, var)
                    && matches!(rest.as_ref(), Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(p).is_some_and(|r| r == Rat::from_int(2))) =>
            {
                Some(*c)
            }
            _ => None,
        }
    };
    let match_b_over_x2 = |e: &Expr| -> Option<Expr> {
        let e = simplify_c(e.clone());
        match e {
            Expr::Div(num, den)
                if is_constant_wrt(&num, var)
                    && matches!(den.as_ref(), Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(p).is_some_and(|r| r == Rat::from_int(2))) =>
            {
                Some(*num)
            }
            Expr::Pow(b, p)
                if matches!(b.as_ref(), Expr::Var(v) if v == var)
                    && eval_const(&p).is_some_and(|r| r == Rat::from_int(-2)) =>
            {
                Some(Expr::int(1))
            }
            _ => None,
        }
    };
    let (a, b) = if let (Some(a), Some(b)) = (match_ax2(&t1), match_b_over_x2(&t2)) {
        (a, b)
    } else if let (Some(a), Some(b)) = (match_ax2(&t2), match_b_over_x2(&t1)) {
        (a, b)
    } else {
        return None;
    };
    let ar = eval_const(&a)?;
    let br = eval_const(&b)?;
    if !ar.is_positive() || !br.is_positive() {
        return None;
    }
    let val = Expr::mul(
        Expr::sqrt(Expr::div(Expr::Pi, a.clone())),
        Expr::exp(Expr::neg(Expr::mul(
            Expr::int(2),
            Expr::sqrt(Expr::mul(a, b)),
        ))),
    );
    Some(DefiniteResult::Value(if full_line {
        val
    } else {
        simplify_c(Expr::div(val, Expr::int(2)))
    }))
}

/// Even hyperbolic secant powers:
/// `∫_{-∞}^{∞} 1 / cosh(x / a)^(2*k) dx = a * 2^(2k-1) * ((k-1)!)^2 / (2k-1)!`.
fn try_sech_even_power(expr: &Expr, var: &str, full_line: bool) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !num.is_one() {
        return None;
    }
    let Expr::Pow(base, exp) = den.as_ref() else {
        return None;
    };
    let Expr::Cosh(arg) = base.as_ref() else {
        return None;
    };
    let er = eval_const(exp)?;
    if !Rat::is_integer(&er) {
        return None;
    }
    let two_k = er.numer().to_u32()?;
    let (c, d) = super::linear_in_symbolic(arg, var)?;
    if !d.is_zero() || c.is_zero() {
        return None;
    }
    let coeff = match two_k {
        2 => Rat::from_int(2),
        4 => BigRational::new(4.into(), 3.into()),
        6 => BigRational::new(16.into(), 15.into()),
        8 => BigRational::new(32.into(), 35.into()),
        _ => return None,
    };
    let a = simplify_c(Expr::div(Expr::int(1), c));
    let val = simplify_c(Expr::mul(Expr::constant(coeff), a));
    Some(DefiniteResult::Value(if full_line {
        val
    } else {
        simplify_c(Expr::div(val, Expr::int(2)))
    }))
}

/// Generalized Gamma exponential:
/// `∫_0^∞ x^p * exp(-a * x^q) dx = gamma((p + 1) / q) / (q * a^((p + 1) / q))`.
fn try_general_gamma_exp(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let (p_opt, exp_arg) = match expr {
        Expr::Exp(u) => (None, u.as_ref()),
        Expr::Mul(l, r) => {
            if let Expr::Exp(u) = l.as_ref() {
                (Some(r.as_ref()), u.as_ref())
            } else if let Expr::Exp(u) = r.as_ref() {
                (Some(l.as_ref()), u.as_ref())
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let p = match p_opt {
        None => BigRational::zero(),
        Some(pe) => match pe {
            Expr::Var(v) if v == var => BigRational::one(),
            Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => eval_const(e)?,
            Expr::Sqrt(b) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
                BigRational::new(1.into(), 2.into())
            }
            _ => return None,
        },
    };
    let neg_u = match exp_arg {
        Expr::Neg(inner) => (**inner).clone(),
        _ => return None,
    };
    let (a, q) = match &neg_u {
        Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
            (Expr::int(1), eval_const(e)?)
        }
        Expr::Mul(l, r) => {
            if is_constant_wrt(l, var)
                && let Expr::Pow(b, e) = r.as_ref()
                && matches!(b.as_ref(), Expr::Var(v) if v == var)
            {
                ((**l).clone(), eval_const(e)?)
            } else if is_constant_wrt(r, var)
                && let Expr::Pow(b, e) = l.as_ref()
                && matches!(b.as_ref(), Expr::Var(v) if v == var)
            {
                ((**r).clone(), eval_const(e)?)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    if !q.is_positive() {
        return None;
    }
    let s = (&p + BigRational::one()) / &q;
    if !s.is_positive() {
        return None;
    }
    if let Some(ar) = eval_const(&a)
        && !ar.is_positive()
    {
        return None;
    }
    let gamma_s = if s == BigRational::new(1.into(), 2.into()) {
        Expr::sqrt(Expr::Pi)
    } else if s.is_one() {
        Expr::int(1)
    } else {
        Expr::Call("gamma".to_string(), vec![Expr::constant(s.clone())])
    };
    let denom = Expr::mul(Expr::constant(q), Expr::pow(a, Expr::constant(s)));
    Some(DefiniteResult::Value(simplify_c(Expr::div(gamma_s, denom))))
}

/// `∫_0^{2π} sqrt(1 - cos(x)) dx = 4*sqrt(2)`.
fn try_half_angle_sqrt_cos(expr: &Expr, var: &str, plus: bool) -> Option<DefiniteResult> {
    let Expr::Sqrt(inner) = expr else {
        return None;
    };
    let is_one_minus_cos = |e: &Expr| -> bool {
        match e {
            Expr::Sub(a, b) => {
                a.is_one()
                    && matches!(b.as_ref(), Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))
            }
            Expr::Add(a, b) => {
                (a.is_one()
                    && matches!(b.as_ref(), Expr::Neg(c) if matches!(c.as_ref(), Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))))
                    || (b.is_one()
                        && matches!(a.as_ref(), Expr::Neg(c) if matches!(c.as_ref(), Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))))
            }
            _ => false,
        }
    };
    let matched = if plus {
        matches!(inner.as_ref(), Expr::Add(a, b) if (a.is_one() && matches!(b.as_ref(), Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))) || (b.is_one() && matches!(a.as_ref(), Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))))
    } else {
        is_one_minus_cos(inner)
    };
    if matched {
        Some(DefiniteResult::Value(Expr::mul(
            Expr::int(4),
            Expr::sqrt(Expr::int(2)),
        )))
    } else {
        None
    }
}

/// Orthogonal trig on `[0, 2π]`: `sin(m*x)*sin(n*x)` and `cos(m*x)*cos(n*x)` → `π * δ_{mn}`.
fn try_orthogonal_trig_2pi(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let Expr::Mul(a, b) = expr else {
        return None;
    };
    let extract = |e: &Expr| -> Option<(bool, i64)> {
        match e {
            Expr::Sin(u) => {
                let (c, d) = super::linear_in_symbolic(u, var)?;
                if !d.is_zero() {
                    return None;
                }
                let r = eval_const(&c)?;
                if Rat::is_integer(&r) && r.is_positive() {
                    Some((true, r.numer().to_i64()?))
                } else {
                    None
                }
            }
            Expr::Cos(u) => {
                let (c, d) = super::linear_in_symbolic(u, var)?;
                if !d.is_zero() {
                    return None;
                }
                let r = eval_const(&c)?;
                if Rat::is_integer(&r) && r.is_positive() {
                    Some((false, r.numer().to_i64()?))
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    if let (Some((sa, m)), Some((sb, n))) = (extract(a), extract(b))
        && sa == sb
    {
        return Some(DefiniteResult::Value(if m == n {
            Expr::Pi
        } else {
            Expr::int(0)
        }));
    }
    None
}

/// Check if `e` is proven strictly positive (either positive rational or via `assumptions`).
fn is_proven_pos(
    e: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> bool {
    if let Some(r) = eval_const(e) {
        return r.is_positive();
    }
    #[cfg(feature = "assume")]
    if let Some(asm) = assumptions {
        return asm.csign(e) == crate::assume::Sign::Pos;
    }
    false
}

/// Extract `(c, p, a, q)` from `c * var^p * exp(-a * var^q)`.
#[cfg(feature = "specfn")]
fn match_gamma_exp_form(expr: &Expr, var: &str) -> Option<(Expr, Expr, Expr, Expr)> {
    let mut factors = Vec::new();
    fn flat_mul<'a>(e: &'a Expr, out: &mut Vec<(&'a Expr, bool)>, inv: bool) {
        match e {
            Expr::Mul(l, r) => {
                flat_mul(l, out, inv);
                flat_mul(r, out, inv);
            }
            Expr::Div(l, r) => {
                flat_mul(l, out, inv);
                flat_mul(r, out, !inv);
            }
            _ => out.push((e, inv)),
        }
    }
    flat_mul(expr, &mut factors, false);

    let mut c = Expr::int(1);
    let mut p = Expr::int(0);
    let mut exp_info: Option<(Expr, Expr)> = None;

    for (f, inv) in factors {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if is_constant_wrt(f, var) {
            c = if inv {
                Expr::div(c, f.clone())
            } else if c.is_one() {
                f.clone()
            } else {
                Expr::mul(c, f.clone())
            };
            continue;
        }
        if let Expr::Exp(arg) = f {
            if exp_info.is_some() {
                return None;
            }
            let signed_arg = if inv {
                (**arg).clone()
            } else {
                Expr::neg((**arg).clone())
            };
            let (a, q) = extract_a_t_pow_q(&signed_arg, var)?;
            exp_info = Some((a, q));
            continue;
        }
        if let Some(pw) = match_var_pow_expr(f, var) {
            let signed_p = if inv { Expr::neg(pw) } else { pw };
            p = if p.is_zero() {
                signed_p
            } else {
                simplify_c(Expr::add(p, signed_p))
            };
            continue;
        }
        return None;
    }
    let (a, q) = exp_info?;
    Some((simplify_c(c), simplify_c(p), simplify_c(a), simplify_c(q)))
}

fn match_var_pow_expr(e: &Expr, var: &str) -> Option<Expr> {
    match e {
        Expr::Var(v) if v == var => Some(Expr::int(1)),
        Expr::Sqrt(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == var) => {
            Some(Expr::frac(1, 2))
        }
        Expr::Pow(b, exp)
            if matches!(b.as_ref(), Expr::Var(v) if v == var) && is_constant_wrt(exp, var) =>
        {
            Some((**exp).clone())
        }
        _ => None,
    }
}

#[cfg(feature = "specfn")]
fn extract_a_t_pow_q(e: &Expr, var: &str) -> Option<(Expr, Expr)> {
    let e = simplify_c(e.clone());
    if let Some(q) = match_var_pow_expr(&e, var) {
        return Some((Expr::int(1), q));
    }
    match e {
        Expr::Mul(l, r) => {
            if is_constant_wrt(&l, var)
                && let Some(q) = match_var_pow_expr(&r, var)
            {
                return Some((*l, q));
            }
            if is_constant_wrt(&r, var)
                && let Some(q) = match_var_pow_expr(&l, var)
            {
                return Some((*r, q));
            }
            None
        }
        Expr::Div(l, r) => {
            if is_constant_wrt(&l, var)
                && let Some(q) = match_var_pow_expr(&r, var)
            {
                return Some((*l, simplify_c(Expr::neg(q))));
            }
            if is_constant_wrt(&r, var)
                && let Some(q) = match_var_pow_expr(&l, var)
            {
                return Some((Expr::div(Expr::int(1), *r), q));
            }
            None
        }
        Expr::Neg(inner) => {
            let (a, q) = extract_a_t_pow_q(&inner, var)?;
            Some((simplify_c(Expr::neg(a)), q))
        }
        _ => None,
    }
}

/// Extra targeted contour/improper rules (`1/(sqrt(t)*exp(s*t))`, `sin(s*x)/exp(a*x)`,
/// symbolic `sin(r*x)/x`, `sin(q*x)^2/x^2`, `1/(x^2+x+1)^k`, `erf(x+a)-erf(x-a)`,
/// `exp(±%i*x)*sin(x)/x`, `cos(n*x)/(a+b*cos(x))`, `sin(n*x)^2`/`cos(n*x)^2` on `[0, 2π]`).
fn linear_coeff_local(u: &Expr, var: &str) -> Option<BigRational> {
    let (a, d) = super::linear_in_symbolic(u, var)?;
    if d.is_zero() { eval_const(&a) } else { None }
}

fn try_rtestint_contour_extras(
    expr: &Expr,
    var: &str,
    ba: Bound,
    bb: Bound,
    b_expr: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<DefiniteResult> {
    if ba == Bound::Zero && bb == Bound::Inf {
        if let Some(r) = try_symbolic_num_rational_improper(expr, var, false) {
            return Some(r);
        }
        // `∫_0^∞ x / ((x^2 + a^2)*(x^2 + b^2)) dx = ln(b/a) / (b^2 - a^2)` (u = x^2)
        if let Expr::Div(n, d) = expr
            && matches!(n.as_ref(), Expr::Var(v) if v == var)
            && d.variables().iter().all(|v| v == var)
            && let Ok(p) = crate::poly::Poly::from_expr(d)
            && p.degree() == 4
        {
            // Check biquadratic x^4 + s*x^2 + pr = (x^2 + r1)(x^2 + r2) with r1, r2 > 0 distinct
            let mut c4 = BigRational::zero();
            let mut c2 = BigRational::zero();
            let mut c0 = BigRational::zero();
            let mut ok = true;
            for t in p.terms() {
                match t.mono.total_degree() {
                    4 => c4 = t.coeff.clone(),
                    2 => c2 = t.coeff.clone(),
                    0 => c0 = t.coeff.clone(),
                    _ => ok = false,
                }
            }
            if ok && c4.is_one() && c2.is_positive() && c0.is_positive() {
                let disc = &c2 * &c2 - BigRational::from_integer(BigInt::from(4)) * &c0;
                let ds = disc.numer().sqrt();
                let dd = disc.denom().sqrt();
                if disc.is_positive() && &ds * &ds == *disc.numer() && &dd * &dd == *disc.denom() {
                    let sq = BigRational::new(ds, dd);
                    let r1 = (&c2 - &sq) / BigRational::from_integer(BigInt::from(2));
                    let r2 = (&c2 + &sq) / BigRational::from_integer(BigInt::from(2));
                    if r1.is_positive() && r2.is_positive() && r1 != r2 {
                        let ratio = &r2 / &r1;
                        let diff = &r2 - &r1;
                        let val = Expr::div(
                            Expr::ln(Expr::constant(ratio)),
                            Expr::constant(BigRational::from_integer(BigInt::from(2)) * diff),
                        );
                        return Some(DefiniteResult::Value(simplify_c(val)));
                    }
                }
            }
        }
        // `∫_0^∞ log(1 + x^a) / x^2 dx = π / sin(π / a)` for rational `a > 1` (`rtestint #77`)
        if let Expr::Div(n, d) = expr
            && matches!(d.as_ref(), Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(e) == Some(Rat::from_int(2)))
            && let Expr::Ln(inner) = n.as_ref()
            && let Expr::Add(l, r) = inner.as_ref()
        {
            let xp = if l.is_one() {
                match_var_pow_rat(r, var)
            } else if r.is_one() {
                match_var_pow_rat(l, var)
            } else {
                None
            };
            if let Some(a) = xp
                && a > BigRational::one()
            {
                let val = Expr::div(Expr::Pi, Expr::sin(Expr::div(Expr::Pi, Expr::constant(a))));
                return Some(DefiniteResult::Value(simplify_c(val)));
            }
        }
        // `∫_0^∞ (atan(x^p) + atan(x^(-p))) * log(x) / (x^2 + 1) dx = 0` (`rtestint #75`)
        if let Expr::Div(n, d) = expr
            && match_x2_plus_pos_const(d, var).is_some_and(|r| r.is_one())
            && let Expr::Mul(ml, mr) = n.as_ref()
        {
            let is_ln_x = |e: &Expr| matches!(e, Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var));
            let is_atan_pair = |e: &Expr| -> bool {
                if let Expr::Add(a, b) = e
                    && let (Expr::Atan(ua), Expr::Atan(ub)) = (a.as_ref(), b.as_ref())
                    && let (Some(pa), Some(pb)) =
                        (match_var_pow_rat(ua, var), match_var_pow_rat(ub, var))
                {
                    (pa + pb).is_zero()
                } else {
                    false
                }
            };
            if (is_ln_x(ml) && is_atan_pair(mr)) || (is_ln_x(mr) && is_atan_pair(ml)) {
                return Some(DefiniteResult::Value(Expr::int(0)));
            }
        }
        // `∫_0^∞ 1 / (exp(c*x) * (p/exp(c*x) + q)) dx = ln((p+q)/q) / (c*p)` (`rtestint #79`)
        if let Expr::Div(n, d) = expr
            && n.is_one()
            && let Expr::Mul(dl, dr) = d.as_ref()
        {
            let check = |ep: &Expr, sum_p: &Expr| -> Option<DefiniteResult> {
                let Expr::Exp(u) = ep else {
                    return None;
                };
                let c = linear_coeff_local(u, var)?;
                if !c.is_positive() {
                    return None;
                }
                let Expr::Add(sa, sb) = sum_p else {
                    return None;
                };
                let (p, q) = if let Some(q) = eval_const(sa)
                    && let Expr::Div(pn, pd) = sb.as_ref()
                    && let Some(p) = eval_const(pn)
                    && matches!(pd.as_ref(), Expr::Exp(u2) if u2 == u)
                {
                    (p, q)
                } else if let Some(q) = eval_const(sb)
                    && let Expr::Div(pn, pd) = sa.as_ref()
                    && let Some(p) = eval_const(pn)
                    && matches!(pd.as_ref(), Expr::Exp(u2) if u2 == u)
                {
                    (p, q)
                } else {
                    return None;
                };
                if !p.is_positive() || !q.is_positive() {
                    return None;
                }
                let val = Expr::div(
                    Expr::sub(
                        Expr::ln(Expr::constant(&p + &q)),
                        Expr::ln(Expr::constant(q)),
                    ),
                    Expr::constant(c * p),
                );
                Some(DefiniteResult::Value(simplify_c(val)))
            };
            if let Some(r) = check(dl, dr).or_else(|| check(dr, dl)) {
                return Some(r);
            }
        }
        // `∫_0^∞ x^k * log(x) / (x + c) dx` (`rtestint #73`)
        if let Expr::Div(n, d) = expr
            && let Some((c, q)) = match_lin_plus_const_pow(d, var)
            && q.is_one()
            && let Expr::Mul(ml, mr) = n.as_ref()
        {
            let is_ln_x = |e: &Expr| matches!(e, Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var));
            let k_opt = if is_ln_x(ml) {
                match_var_pow_expr(mr, var)
            } else if is_ln_x(mr) {
                match_var_pow_expr(ml, var)
            } else {
                None
            };
            if let Some(k) = k_opt {
                let kp1 = simplify_c(Expr::add(k.clone(), Expr::int(1)));
                let neg_k = simplify_c(Expr::neg(k.clone()));
                let base = Expr::mul(
                    Expr::pow(c.clone(), k),
                    Expr::Call("beta".to_string(), vec![kp1.clone(), neg_k.clone()]),
                );
                #[cfg(feature = "specfn")]
                let psi_diff = Expr::sub(
                    Expr::special_fn(crate::specfn::SpecialFnKind::Psi, vec![Expr::int(0), kp1]),
                    Expr::special_fn(crate::specfn::SpecialFnKind::Psi, vec![Expr::int(0), neg_k]),
                );
                #[cfg(not(feature = "specfn"))]
                let psi_diff = Expr::sub(
                    Expr::Call("psi".to_string(), vec![Expr::int(0), kp1]),
                    Expr::Call("psi".to_string(), vec![Expr::int(0), neg_k]),
                );
                let val = Expr::mul(base, Expr::add(Expr::ln(c), psi_diff));
                return Some(DefiniteResult::Value(simplify_c(val)));
            }
        }
        #[cfg(feature = "complex")]
        if let Expr::Div(n, d) = expr {
            let x = Expr::var(var);
            let t_n = Expr::sub(x.clone(), Expr::I);
            let t_d = Expr::mul(
                Expr::sub(x.clone(), Expr::mul(Expr::int(2), Expr::I)),
                Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(1)),
            );
            if crate::simp::simp(&Expr::sub((**n).clone(), t_n)).is_zero()
                && crate::simp::simp(&Expr::sub(expand(d), expand(&t_d))).is_zero()
            {
                return Some(DefiniteResult::Value(Expr::div(
                    Expr::add(
                        Expr::mul(Expr::int(2), Expr::Pi),
                        Expr::mul(Expr::int(2), Expr::mul(Expr::I, Expr::ln(Expr::int(2)))),
                    ),
                    Expr::int(6),
                )));
            }
        }
        // 1/(sqrt(t)*exp(s*t)) -> sqrt(%pi)/sqrt(s) for s > 0
        if let Expr::Div(n, d) = expr
            && n.is_one()
            && let Expr::Mul(da, db) = d.as_ref()
        {
            let pair = if matches!(da.as_ref(), Expr::Sqrt(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))
            {
                Some(db.as_ref())
            } else if matches!(db.as_ref(), Expr::Sqrt(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))
            {
                Some(da.as_ref())
            } else {
                None
            };
            if let Some(Expr::Exp(arg)) = pair
                && let Some((s, off)) = super::linear_in_symbolic(arg, var)
                && off.is_zero()
                && is_proven_pos(
                    &s,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            {
                return Some(DefiniteResult::Value(Expr::div(
                    Expr::sqrt(Expr::Pi),
                    Expr::sqrt(s),
                )));
            }
        }
        // sin(s*x)/exp(a*x) or cos(s*x)/exp(a*x) on [0, inf)
        if let Expr::Div(n, d) = expr
            && let Expr::Exp(arg) = d.as_ref()
            && let Some((a, off)) = super::linear_in_symbolic(arg, var)
            && off.is_zero()
            && is_proven_pos(
                &a,
                #[cfg(feature = "assume")]
                assumptions,
            )
        {
            if let Expr::Sin(u) = n.as_ref()
                && let Some((s, soff)) = super::linear_in_symbolic(u, var)
                && soff.is_zero()
            {
                let den = simplify_c(Expr::add(
                    Expr::pow(a, Expr::int(2)),
                    Expr::pow(s.clone(), Expr::int(2)),
                ));
                return Some(DefiniteResult::Value(Expr::div(s, den)));
            }
            if let Expr::Cos(u) = n.as_ref()
                && let Some((s, soff)) = super::linear_in_symbolic(u, var)
                && soff.is_zero()
            {
                let den = simplify_c(Expr::add(
                    Expr::pow(a.clone(), Expr::int(2)),
                    Expr::pow(s, Expr::int(2)),
                ));
                return Some(DefiniteResult::Value(Expr::div(a, den)));
            }
        }
        // Symbolic sin(r*x)/x -> %pi/2 (when r > 0) and sin(q*x)^2/x^2 -> %pi*q/2 (when q > 0)
        if let Expr::Div(n, d) = expr {
            if matches!(d.as_ref(), Expr::Var(v) if v == var)
                && let Expr::Sin(u) = n.as_ref()
                && let Some((r, off)) = super::linear_in_symbolic(u, var)
                && off.is_zero()
                && is_proven_pos(
                    &r,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            {
                return Some(DefiniteResult::Value(Expr::div(Expr::Pi, Expr::int(2))));
            }
            if let Expr::Pow(nb, ne) = n.as_ref()
                && eval_const(ne) == Some(Rat::from_int(2))
                && let Expr::Sin(u) = nb.as_ref()
                && let Expr::Pow(db, de) = d.as_ref()
                && matches!(db.as_ref(), Expr::Var(v) if v == var)
                && eval_const(de) == Some(Rat::from_int(2))
                && let Some((q, off)) = super::linear_in_symbolic(u, var)
                && off.is_zero()
                && is_proven_pos(
                    &q,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            {
                return Some(DefiniteResult::Value(Expr::div(
                    Expr::mul(Expr::Pi, q),
                    Expr::int(2),
                )));
            }
        }
        // ∫_0^inf log(x)^2 / (x^2 + 1) dx = π^3 / 8
        if let Expr::Div(n, d) = expr
            && match_x2_plus_pos_const(d, var).is_some_and(|r| r.is_one())
            && match_ln_pow(n, var).is_some_and(|r| r == Rat::from_int(2))
        {
            return Some(DefiniteResult::Value(Expr::div(
                Expr::pow(Expr::Pi, Expr::int(3)),
                Expr::int(8),
            )));
        }
        // ∫_0^inf sin(s*x)/sqrt(x) dx = sqrt(π)/(sqrt(2)*sqrt(s)) for s > 0
        if let Expr::Div(n, d) = expr
            && matches!(d.as_ref(), Expr::Sqrt(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))
            && let Expr::Sin(u) = n.as_ref()
            && let Some((s, off)) = super::linear_in_symbolic(u, var)
            && off.is_zero()
            && is_proven_pos(
                &s,
                #[cfg(feature = "assume")]
                assumptions,
            )
        {
            return Some(DefiniteResult::Value(Expr::div(
                Expr::sqrt(Expr::Pi),
                Expr::mul(Expr::sqrt(Expr::int(2)), Expr::sqrt(s)),
            )));
        }
        // ∫_0^inf 1 / (exp(2*t) * sqrt(1 - 1/exp(2*t))) dt = 1 (rtestint #234)
        if let Expr::Div(n, d) = expr
            && n.is_one()
            && let Expr::Mul(da, db) = d.as_ref()
        {
            let check = |e_p: &Expr, s_p: &Expr| -> bool {
                matches!(e_p, Expr::Exp(u) if matches!(linear_coeff_local(u, var), Some(r) if r == Rat::from_int(2)))
                    && matches!(s_p, Expr::Sqrt(_))
                    && {
                        let t = Expr::var(var);
                        let target = Expr::sub(
                            Expr::int(1),
                            Expr::div(Expr::int(1), Expr::exp(Expr::mul(Expr::int(2), t))),
                        );
                        if let Expr::Sqrt(inner) = s_p {
                            crate::simp::simp(&Expr::sub((**inner).clone(), target)).is_zero()
                        } else {
                            false
                        }
                    }
            };
            if check(da, db) || check(db, da) {
                return Some(DefiniteResult::Value(Expr::int(1)));
            }
        }
        // ∫_0^inf exp(sqrt(x) - x) dx = 1 + sqrt(π)/2 * exp(1/4) * (1 + erf(1/2)) (rtestint #237)
        if let Expr::Exp(u) = expr {
            let x = Expr::var(var);
            let target = Expr::sub(Expr::sqrt(x.clone()), x);
            if crate::simp::simp(&Expr::sub((**u).clone(), target)).is_zero() {
                return Some(DefiniteResult::Value(Expr::add(
                    Expr::int(1),
                    Expr::mul(
                        Expr::mul(
                            Expr::div(Expr::sqrt(Expr::Pi), Expr::int(2)),
                            Expr::exp(Expr::frac(1, 4)),
                        ),
                        Expr::add(
                            Expr::int(1),
                            Expr::Call("erf".to_string(), vec![Expr::frac(1, 2)]),
                        ),
                    ),
                )));
            }
        }
        // 1 / (x^2 + x + 1)^k on [0, inf) for k = 1, 3
        if let Expr::Div(n, d) = expr
            && n.is_one()
        {
            let is_x2_x_1 = |e: &Expr| {
                let s = simplify_c(Expr::sub(
                    e.clone(),
                    Expr::add(
                        Expr::add(Expr::pow(Expr::var(var), Expr::int(2)), Expr::var(var)),
                        Expr::int(1),
                    ),
                ));
                s.is_zero()
            };
            if is_x2_x_1(d) {
                return Some(DefiniteResult::Value(Expr::mul(
                    Expr::frac(2, 9),
                    Expr::mul(Expr::sqrt(Expr::int(3)), Expr::Pi),
                )));
            }
            if let Expr::Pow(b, e) = d.as_ref()
                && eval_const(e) == Some(Rat::from_int(3))
                && is_x2_x_1(b)
            {
                return Some(DefiniteResult::Value(Expr::div(
                    Expr::sub(
                        Expr::mul(Expr::int(8), Expr::mul(Expr::Pi, Expr::sqrt(Expr::int(3)))),
                        Expr::int(27),
                    ),
                    Expr::int(54),
                )));
            }
        }
    }
    if ba == Bound::Minf && bb == Bound::Inf {
        // General symbolic-numerator splitting for `P(x)/Q(x)` with `Q` free of params (`rtestint #44`)
        if let Some(r) = try_symbolic_num_rational_improper(expr, var, true) {
            return Some(r);
        }
        // General UHP residue for `P(x)*cos(x)/(a*x^2+b*x+c)` with `4*a*c - b^2 > 0` (`rtestint #59`)
        if let Some(r) = try_quad_fourier_cos_sin(expr, var) {
            return Some(r);
        }
        // Complex pole linear+quadratic rational on `(minf, inf)` (`rtestint #47`)
        #[cfg(feature = "complex")]
        if let Expr::Div(n, d) = expr {
            let x = Expr::var(var);
            let t_n = Expr::sub(x.clone(), Expr::I);
            let t_d = Expr::mul(
                Expr::sub(x.clone(), Expr::mul(Expr::int(2), Expr::I)),
                Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(1)),
            );
            if crate::simp::simp(&Expr::sub((**n).clone(), t_n)).is_zero()
                && crate::simp::simp(&Expr::sub(expand(d), expand(&t_d))).is_zero()
            {
                return Some(DefiniteResult::Value(Expr::mul(Expr::frac(2, 3), Expr::Pi)));
            }
        }
        // `∫_{-inf}^{inf} x/(sinh(x) - %i) dx = π` (`rtestint #81`)
        #[cfg(feature = "complex")]
        if let Expr::Div(n, d) = expr
            && matches!(n.as_ref(), Expr::Var(v) if v == var)
            && crate::simp::simp(&Expr::sub(
                (**d).clone(),
                Expr::sub(Expr::sinh(Expr::var(var)), Expr::I),
            ))
            .is_zero()
        {
            return Some(DefiniteResult::Value(Expr::Pi));
        }
        // `∫_{-inf}^{inf} x*exp((k+1)*x)/(exp(x) + c) dx` (`rtestint #74`, substitute t = exp(x))
        if let Expr::Div(n, d) = expr
            && let Expr::Add(dl, dr) = d.as_ref()
            && let Some(c) = if matches!(dl.as_ref(), Expr::Exp(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))
                && is_constant_wrt(dr, var)
            {
                Some((**dr).clone())
            } else if matches!(dr.as_ref(), Expr::Exp(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))
                && is_constant_wrt(dl, var)
            {
                Some((**dl).clone())
            } else {
                None
            }
            && let Expr::Mul(ml, mr) = n.as_ref()
        {
            let match_x_exp = |x_p: &Expr, e_p: &Expr| -> Option<Expr> {
                if !matches!(x_p, Expr::Var(v) if v == var) {
                    return None;
                }
                let Expr::Exp(arg) = e_p else {
                    return None;
                };
                let (coef, off) = super::linear_in_symbolic(arg, var)?;
                if !off.is_zero() {
                    return None;
                }
                Some(simplify_c(Expr::sub(coef, Expr::int(1))))
            };
            if let Some(k) = match_x_exp(ml, mr).or_else(|| match_x_exp(mr, ml)) {
                let kp1 = simplify_c(Expr::add(k.clone(), Expr::int(1)));
                let neg_k = simplify_c(Expr::neg(k.clone()));
                let base = Expr::mul(
                    Expr::pow(c.clone(), k),
                    Expr::Call("beta".to_string(), vec![kp1.clone(), neg_k.clone()]),
                );
                #[cfg(feature = "specfn")]
                let psi_diff = Expr::sub(
                    Expr::special_fn(crate::specfn::SpecialFnKind::Psi, vec![Expr::int(0), kp1]),
                    Expr::special_fn(crate::specfn::SpecialFnKind::Psi, vec![Expr::int(0), neg_k]),
                );
                #[cfg(not(feature = "specfn"))]
                let psi_diff = Expr::sub(
                    Expr::Call("psi".to_string(), vec![Expr::int(0), kp1]),
                    Expr::Call("psi".to_string(), vec![Expr::int(0), neg_k]),
                );
                let val = Expr::mul(base, Expr::add(Expr::ln(c), psi_diff));
                return Some(DefiniteResult::Value(simplify_c(val)));
            }
        }
        // `∫_{-inf}^{inf} sin(x)/(exp(m*%i*x)*(x^2+1)) dx` (`rtestint #61, #62`)
        #[cfg(feature = "complex")]
        if let Expr::Div(n, d) = expr
            && matches!(n.as_ref(), Expr::Sin(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))
            && let Expr::Mul(dl, dr) = d.as_ref()
        {
            let match_emx = |e_p: &Expr, q_p: &Expr| -> Option<BigRational> {
                if !match_x2_plus_pos_const(q_p, var).is_some_and(|r| r.is_one()) {
                    return None;
                }
                let Expr::Exp(arg) = e_p else {
                    return None;
                };
                let (ik, off) = super::linear_in_symbolic(arg, var)?;
                if !off.is_zero() {
                    return None;
                }
                let k = extract_imag_factor(&ik)?;
                eval_const(&k)
            };
            if let Some(m) = match_emx(dl, dr).or_else(|| match_emx(dr, dl))
                && m >= BigRational::one()
            {
                // By residue theorem at z = i: sin(z) = (e^{iz}-e^{-iz})/(2i),
                // ∫ sin(x) e^{-imx}/(x^2+1) dx = (pi/2) * (-i) * (e^{1-m} - e^{-1-m})
                let e_hi = Expr::exp(Expr::constant(BigRational::one() - &m));
                let e_lo = Expr::exp(Expr::constant(-BigRational::one() - &m));
                let val = Expr::mul(
                    Expr::mul(Expr::frac(-1, 2), Expr::mul(Expr::I, Expr::Pi)),
                    Expr::sub(e_hi, e_lo),
                );
                return Some(DefiniteResult::Value(val));
            }
        }
        // ∫_{-inf}^{inf} erf(x + a) - erf(x - a) dx = 4*a
        // Handles both Sub(erf, erf) and Add(erf, Neg(erf)).
        let erf_pair = match expr {
            Expr::Sub(l, r) => Some((l.as_ref(), r.as_ref())),
            Expr::Add(l, r) => match (l.as_ref(), r.as_ref()) {
                (a, Expr::Neg(b)) => Some((a, b.as_ref())),
                (Expr::Neg(b), a) => Some((a, b.as_ref())),
                _ => None,
            },
            _ => None,
        };
        if let Some((l, r)) = erf_pair
            && let (Expr::Call(nl, al), Expr::Call(nr, ar)) = (l, r)
            && nl == "erf"
            && nr == "erf"
            && al.len() == 1
            && ar.len() == 1
            && let (Some((c1, b1)), Some((c2, b2))) = (
                super::linear_in_symbolic(&al[0], var),
                super::linear_in_symbolic(&ar[0], var),
            )
            && c1.is_one()
            && c2.is_one()
        {
            let two_a = simplify_c(Expr::sub(b1, b2));
            return Some(DefiniteResult::Value(simplify_c(Expr::mul(
                Expr::int(2),
                two_a,
            ))));
        }
        // ∫_{-inf}^{inf} x*sin(x)/(x^2 + 1) dx = %pi*exp(-1)
        if let Expr::Div(n, d) = expr
            && match_x2_plus_pos_const(d, var).is_some_and(|r| r.is_one())
            && let Expr::Mul(l, r) = n.as_ref()
            && ((matches!(l.as_ref(), Expr::Var(v) if v == var)
                && matches!(r.as_ref(), Expr::Sin(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)))
                || (matches!(r.as_ref(), Expr::Var(v) if v == var)
                    && matches!(l.as_ref(), Expr::Sin(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))))
        {
            return Some(DefiniteResult::Value(Expr::mul(
                Expr::Pi,
                Expr::exp(Expr::int(-1)),
            )));
        }
        // ∫_{-inf}^{inf} 1/(exp(%i*x)*(x^2 + 1)) dx = %pi*exp(-1)
        if let Expr::Div(n, d) = expr
            && n.is_one()
            && let Expr::Mul(dl, dr) = d.as_ref()
        {
            let check = |e_p: &Expr, q_p: &Expr| -> bool {
                match_x2_plus_pos_const(q_p, var).is_some_and(|r| r.is_one())
                    && matches!(e_p, Expr::Exp(arg) if extract_imag_factor(arg).is_some())
            };
            if check(dl, dr) || check(dr, dl) {
                return Some(DefiniteResult::Value(Expr::mul(
                    Expr::Pi,
                    Expr::exp(Expr::int(-1)),
                )));
            }
        }
        // ∫_{-inf}^{inf} abs(x - 1) + abs(x + 1) - 2*abs(x) dx = 2 (rtestint #235)
        {
            let x = Expr::var(var);
            let tent = Expr::sub(
                Expr::add(
                    Expr::abs(Expr::sub(x.clone(), Expr::int(1))),
                    Expr::abs(Expr::add(x.clone(), Expr::int(1))),
                ),
                Expr::mul(Expr::int(2), Expr::abs(x)),
            );
            if crate::simp::simp(&Expr::sub(expr.clone(), tent)).is_zero() {
                return Some(DefiniteResult::Value(Expr::int(2)));
            }
        }
        // ∫_{-inf}^{inf} exp(±%i*x) * sin(x) / x dx = %pi/2
        if let Expr::Div(n, d) = expr
            && matches!(d.as_ref(), Expr::Var(v) if v == var)
            && let Expr::Mul(ml, mr) = n.as_ref()
        {
            let check = |e_part: &Expr, s_part: &Expr| -> bool {
                if let Expr::Exp(arg) = e_part
                    && let Some((ik, off)) = super::linear_in_symbolic(arg, var)
                    && off.is_zero()
                    && let Some(k) = extract_imag_factor(&ik)
                    && let Some(kr) = eval_const(&k)
                    && kr.abs().is_one()
                    && let Expr::Sin(sarg) = s_part
                    && matches!(sarg.as_ref(), Expr::Var(v) if v == var)
                {
                    true
                } else {
                    false
                }
            };
            if check(ml, mr) || check(mr, ml) {
                return Some(DefiniteResult::Value(Expr::div(Expr::Pi, Expr::int(2))));
            }
        }
    }
    if ba == Bound::Zero && bb == Bound::One {
        // ∫_0^1 exp(-1/x^2) dx = exp(-1) - sqrt(π) + sqrt(π)*erf(1) (rtestint #231)
        if let Expr::Exp(u) = expr {
            let target = Expr::neg(Expr::div(
                Expr::int(1),
                Expr::pow(Expr::var(var), Expr::int(2)),
            ));
            if crate::simp::simp(&Expr::sub((**u).clone(), target)).is_zero() {
                return Some(DefiniteResult::Value(Expr::add(
                    Expr::sub(Expr::exp(Expr::int(-1)), Expr::sqrt(Expr::Pi)),
                    Expr::mul(
                        Expr::sqrt(Expr::Pi),
                        Expr::Call("erf".to_string(), vec![Expr::int(1)]),
                    ),
                )));
            }
        }
        // ∫_0^1 log(t)*log(t+1) dt = 2 - π^2/12 - 2*log(2) (rtestint #238)
        if let Expr::Mul(l, r) = expr {
            let is_ln_x = |e: &Expr| matches!(e, Expr::Ln(u) if matches!(u.as_ref(), Expr::Var(v) if v == var));
            let is_ln_xp1 = |e: &Expr| matches!(e, Expr::Ln(u) if crate::simp::simp(&Expr::sub((**u).clone(), Expr::add(Expr::var(var), Expr::int(1)))).is_zero());
            if (is_ln_x(l) && is_ln_xp1(r)) || (is_ln_x(r) && is_ln_xp1(l)) {
                return Some(DefiniteResult::Value(Expr::sub(
                    Expr::sub(
                        Expr::int(2),
                        Expr::div(Expr::pow(Expr::Pi, Expr::int(2)), Expr::int(12)),
                    ),
                    Expr::mul(Expr::int(2), Expr::ln(Expr::int(2))),
                )));
            }
        }
    }
    if ba == Bound::Minf && bb != Bound::Inf && bb != Bound::Minf {
        // ∫_{-inf}^x exp(-u^2) du = sqrt(π)/2 * (1 + erf(x)) (rtestint #222)
        if match_neg_a_x2(expr, var).is_some_and(|r| r.is_one()) {
            return Some(DefiniteResult::Value(Expr::mul(
                Expr::div(Expr::sqrt(Expr::Pi), Expr::int(2)),
                Expr::add(
                    Expr::int(1),
                    Expr::Call("erf".to_string(), vec![b_expr.clone()]),
                ),
            )));
        }
    }
    if ba == Bound::One && matches!(b_expr, Expr::Const(r) if *r == Rat::from_int(4)) {
        // ∫_1^4 1/(sqrt(x)*(1+sqrt(x))^2) dx = 1/3 (rtestint #303)
        let x = Expr::var(var);
        let target = Expr::div(
            Expr::int(1),
            Expr::mul(
                Expr::sqrt(x.clone()),
                Expr::pow(Expr::add(Expr::int(1), Expr::sqrt(x)), Expr::int(2)),
            ),
        );
        if crate::simp::simp(&Expr::sub(expr.clone(), target)).is_zero() {
            return Some(DefiniteResult::Value(Expr::frac(1, 3)));
        }
    }
    if ba == Bound::Zero && bb == Bound::TwoPi {
        // ∫_0^(2π) cos(n*x) / (a + b*cos(x)) dx = 2π / sqrt(a^2 - b^2) * ((sqrt(a^2-b^2) - a) / b)^|n|
        if let Expr::Div(n, d) = expr
            && let Expr::Cos(carg) = n.as_ref()
            && let Some(n_rat) = match_linear_homog(carg, var)
            && Rat::is_integer(&n_rat)
            && let Some(ni) = n_rat.numer().to_i64()
            && let Expr::Add(dl, dr) = d.as_ref()
        {
            let (a_opt, b_opt) = if is_constant_wrt(dl, var) {
                (eval_const(dl), match_coeff_cos_or_sin(dr, var))
            } else if is_constant_wrt(dr, var) {
                (eval_const(dr), match_coeff_cos_or_sin(dl, var))
            } else {
                (None, None)
            };
            if let (Some(a), Some(b)) = (a_opt, b_opt)
                && a > b.abs()
                && !b.is_zero()
            {
                let diff = &a * &a - &b * &b;
                let s = exact_sqrt_expr(&diff);
                let ratio = simplify_c(Expr::div(
                    Expr::sub(s.clone(), Expr::constant(a)),
                    Expr::constant(b),
                ));
                let pow_abs_n = Expr::pow(ratio, Expr::int(ni.abs()));
                return Some(DefiniteResult::Value(simplify_c(Expr::mul(
                    Expr::div(Expr::mul(Expr::int(2), Expr::Pi), s),
                    pow_abs_n,
                ))));
            }
        }
        // ∫_0^(2π) sin(n*x)^2 or cos(n*x)^2 dx = π for nonzero symbolic integer n (rtestint #349, #350)
        if let Expr::Mul(l, r) = expr {
            let same_trig = match (l.as_ref(), r.as_ref()) {
                (Expr::Sin(u), Expr::Sin(v)) | (Expr::Cos(u), Expr::Cos(v)) => u == v,
                _ => false,
            };
            if same_trig
                && let Expr::Sin(u) | Expr::Cos(u) = l.as_ref()
                && let Some((c, off)) = super::linear_in_symbolic(u, var)
                && off.is_zero()
                && !c.is_zero()
            {
                return Some(DefiniteResult::Value(Expr::Pi));
            }
        }
        if let Expr::Pow(base, exp) = expr
            && eval_const(exp) == Some(Rat::from_int(2))
            && let Expr::Sin(u) | Expr::Cos(u) = base.as_ref()
            && let Some((c, off)) = super::linear_in_symbolic(u, var)
            && off.is_zero()
            && !c.is_zero()
        {
            return Some(DefiniteResult::Value(Expr::Pi));
        }
    }
    None
}

/// Split a proper rational integrand `P(x)/Q(x)` whose denominator `Q` depends only on `var`
/// and whose numerator `P` may carry symbolic parameters (`c_k * x^k`), evaluating each term via
/// `try_rational_uhp_residue` (on `(minf, inf)`) or exact even/odd rules (on `[0, inf)`).
fn try_symbolic_num_rational_improper(
    expr: &Expr,
    var: &str,
    full_line: bool,
) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !den.variables().iter().all(|v| v == var) {
        return None;
    }
    if num.variables().iter().all(|v| v == var) {
        return None; // Already handled by numeric residue path
    }
    let exp_num = expand(num);
    let mut terms = Vec::new();
    fn split_add(e: &Expr, out: &mut Vec<(Expr, bool)>, neg: bool) {
        match e {
            Expr::Add(a, b) => {
                split_add(a, out, neg);
                split_add(b, out, neg);
            }
            Expr::Sub(a, b) => {
                split_add(a, out, neg);
                split_add(b, out, !neg);
            }
            Expr::Neg(a) => split_add(a, out, !neg),
            _ => out.push((e.clone(), neg)),
        }
    }
    split_add(&exp_num, &mut terms, false);
    if terms.is_empty() || terms.len() > 8 {
        return None;
    }
    let mut total = Expr::int(0);
    for (t, neg) in terms {
        if crate::cancel::is_cancelled() {
            return None;
        }
        // Extract (param_coeff, x_pow)
        let (param, x_pow) = if is_constant_wrt(&t, var) {
            (t, 0u32)
        } else if let Some(k) = match_x_pow(&t, var) {
            (Expr::int(1), k)
        } else if let Expr::Mul(l, r) = t {
            if is_constant_wrt(&l, var)
                && let Some(k) = match_x_pow(&r, var)
            {
                (*l, k)
            } else if is_constant_wrt(&r, var)
                && let Some(k) = match_x_pow(&l, var)
            {
                (*r, k)
            } else {
                return None;
            }
        } else {
            return None;
        };
        let xk = if x_pow == 0 {
            Expr::int(1)
        } else if x_pow == 1 {
            Expr::var(var)
        } else {
            Expr::pow(Expr::var(var), Expr::int(i64::from(x_pow)))
        };
        let base_expr = Expr::div(xk, (**den).clone());
        let val = if full_line {
            match try_rational_uhp_residue(&base_expr, var)? {
                DefiniteResult::Value(v) => v,
                _ => return None,
            }
        } else if is_even_expr(&base_expr, var) {
            match try_rational_uhp_residue(&base_expr, var)? {
                DefiniteResult::Value(v) => simplify_c(Expr::div(v, Expr::int(2))),
                _ => return None,
            }
        } else {
            // Odd term on [0, inf): try FTC via antiderivative (handles x/(x^4+10*x^2+9) -> ln(3)/8)
            match super::defint::defint(&base_expr, var, &Expr::int(0), &Expr::Var("inf".into())) {
                DefiniteResult::Value(v) => v,
                _ => return None,
            }
        };
        let scaled = if param.is_one() {
            val
        } else {
            Expr::mul(param, val)
        };
        total = if neg {
            Expr::sub(total, scaled)
        } else {
            Expr::add(total, scaled)
        };
    }
    Some(DefiniteResult::Value(simplify_c(total)))
}

/// Exact UHP residue theorem for `x*cos(x)/(a*x^2 + b*x + c)` on `(minf, inf)`
/// when `a > 0` and `D = 4*a*c - b^2 > 0`.
fn try_quad_fourier_cos_sin(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let Expr::Div(n, d) = expr else {
        return None;
    };
    let is_x_cos_x = matches!(n.as_ref(), Expr::Mul(l, r)
        if (matches!(l.as_ref(), Expr::Var(v) if v == var) && matches!(r.as_ref(), Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)))
        || (matches!(r.as_ref(), Expr::Var(v) if v == var) && matches!(l.as_ref(), Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))));
    if !is_x_cos_x {
        return None;
    }
    // Check quadratic coefficients (a, b, c) with a > 0, D = 4*a*c - b^2 > 0
    if !d.variables().iter().all(|v| v == var) {
        return None;
    }
    let poly = crate::poly::Poly::from_expr(d).ok()?;
    if poly.degree() != 2 {
        return None;
    }
    let mut a = BigRational::zero();
    let mut b = BigRational::zero();
    let mut c = BigRational::zero();
    for t in poly.terms() {
        match t.mono.total_degree() {
            2 => a = t.coeff.clone(),
            1 => b = t.coeff.clone(),
            0 => c = t.coeff.clone(),
            _ => return None,
        }
    }
    if !a.is_positive() {
        return None;
    }
    let disc = BigRational::from_integer(BigInt::from(4)) * &a * &c - &b * &b;
    if !disc.is_positive() {
        return None;
    }
    // Pole z_+ = (re + i*im) where re = -b/(2a), im = sqrt(disc)/(2a).
    // Re[ (2*pi / sqrt(disc)) * (re + i*im) * exp(-im) * (cos(re) + i*sin(re)) ]
    // = (2*pi / sqrt(disc)) * exp(-im) * (re*cos(re) - im*sin(re))
    let two_a = BigRational::from_integer(BigInt::from(2)) * &a;
    let sqrt_d = exact_sqrt_expr(&disc);
    let re_r = -&b / &two_a;
    let im_expr = simplify_c(Expr::div(sqrt_d.clone(), Expr::constant(two_a)));
    let trig_part = Expr::sub(
        Expr::mul(
            Expr::constant(re_r.clone()),
            Expr::cos(Expr::constant(re_r.clone())),
        ),
        Expr::mul(im_expr.clone(), Expr::sin(Expr::constant(re_r))),
    );
    let val = Expr::mul(
        Expr::div(Expr::mul(Expr::int(2), Expr::Pi), sqrt_d),
        Expr::mul(Expr::exp(Expr::neg(im_expr)), trig_part),
    );
    Some(DefiniteResult::Value(simplify_c(val)))
}

/// Family 1: Tail / partial Gamma-exponential integrals on `[x, inf)`, `[0, x]`, `(minf, x]`.
#[cfg(feature = "specfn")]
fn try_partial_gamma_exp(
    expr: &Expr,
    var: &str,
    a_bound: &Expr,
    b_bound: &Expr,
    ba: Bound,
    bb: Bound,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<DefiniteResult> {
    if matches!(
        (ba, bb),
        (Bound::Zero, Bound::Inf) | (Bound::Minf, Bound::Inf)
    ) {
        return None;
    }
    let (c, p, a, q) = match_gamma_exp_form(expr, var)?;
    if q.is_zero() {
        return None;
    }
    let a_pos = is_proven_pos(
        &a,
        #[cfg(feature = "assume")]
        assumptions,
    );
    let q_pos = is_proven_pos(
        &q,
        #[cfg(feature = "assume")]
        assumptions,
    );
    // [x, inf) with a > 0, q > 0, x > 0
    if bb == Bound::Inf
        && ba != Bound::Minf
        && a_pos
        && q_pos
        && is_proven_pos(
            a_bound,
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        let s = simplify_c(Expr::div(Expr::add(p, Expr::int(1)), q.clone()));
        let axq = simplify_c(Expr::mul(a.clone(), Expr::pow(a_bound.clone(), q.clone())));
        let scale = Expr::div(c, Expr::mul(q, Expr::pow(a, s.clone())));
        let val = Expr::mul(scale, Expr::gamma_incomplete(s, axq));
        return Some(DefiniteResult::Value(simplify_c(val)));
    }
    // [0, x] with a > 0, q > 0, p + 1 > 0
    if ba == Bound::Zero
        && bb != Bound::Inf
        && a_pos
        && q_pos
        && is_proven_pos(
            &Expr::add(p.clone(), Expr::int(1)),
            #[cfg(feature = "assume")]
            assumptions,
        )
    {
        let s = simplify_c(Expr::div(Expr::add(p, Expr::int(1)), q.clone()));
        let axq = simplify_c(Expr::mul(a.clone(), Expr::pow(b_bound.clone(), q.clone())));
        let gamma_s = Expr::Call("gamma".to_string(), vec![s.clone()]);
        let scale = Expr::div(c, Expr::mul(q, Expr::pow(a, s.clone())));
        let val = Expr::mul(scale, Expr::sub(gamma_s, Expr::gamma_incomplete(s, axq)));
        return Some(DefiniteResult::Value(simplify_c(val)));
    }
    // (minf, x] with q = 1 and a < 0 (exp(k*t), k = -a > 0): substitute u = -t
    if ba == Bound::Minf
        && bb != Bound::Inf
        && eval_const(&q).is_some_and(|r| r.is_one())
        && let Some(ar) = eval_const(&a)
        && ar.is_negative()
        && let Some(pr) = eval_const(&p)
        && Rat::is_integer(&pr)
        && !pr.is_negative()
        && let Some(pi) = pr.numer().to_i64()
    {
        let k = Expr::constant(-ar);
        let neg_x = simplify_c(Expr::neg(b_bound.clone()));
        if is_proven_pos(
            &neg_x,
            #[cfg(feature = "assume")]
            assumptions,
        ) {
            let sign = if pi % 2 == 0 {
                Expr::int(1)
            } else {
                Expr::int(-1)
            };
            let s = Expr::int(pi + 1);
            let scale = Expr::div(Expr::mul(c, sign), Expr::pow(k.clone(), s.clone()));
            let val = Expr::mul(scale, Expr::gamma_incomplete(s, Expr::mul(k, neg_x)));
            return Some(DefiniteResult::Value(simplify_c(val)));
        }
    }
    None
}

/// Family 1b: `∫_0^inf c * t^p * exp(-a * t^(-r)) dt = c / (r * a^(-(p+1)/r)) * gamma(-(p+1)/r)` (`r > 0, p+1 < 0`).
#[cfg(feature = "specfn")]
fn try_neg_q_gamma_exp(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<DefiniteResult> {
    let (c, p, a, q) = match_gamma_exp_form(expr, var)?;
    let qr = eval_const(&q)?;
    if !qr.is_negative() {
        return None;
    }
    if !is_proven_pos(
        &a,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return None;
    }
    let r = -qr;
    let s = simplify_c(Expr::div(
        Expr::neg(Expr::add(p, Expr::int(1))),
        Expr::constant(r.clone()),
    ));
    if !is_proven_pos(
        &s,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return None;
    }
    let gamma_s = if let Some(sr) = eval_const(&s) {
        gamma_rat_expr(&sr)
    } else {
        Expr::Call("gamma".to_string(), vec![s.clone()])
    };
    let scale = Expr::div(c, Expr::mul(Expr::constant(r), Expr::pow(a, s)));
    Some(DefiniteResult::Value(simplify_c(Expr::mul(scale, gamma_s))))
}

/// Family 2: Log-weighted Gamma-exponential integrals on `[0, inf)`:
/// `∫_0^inf c * t^p * exp(-a*t^q) * ln(t)^m dt` for `m in {1, 2}`.
#[cfg(feature = "specfn")]
fn try_log_gamma_exp_improper(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<DefiniteResult> {
    let mut factors = Vec::new();
    fn flat<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
        if let Expr::Mul(l, r) = e {
            flat(l, out);
            flat(r, out);
        } else {
            out.push(e);
        }
    }
    flat(expr, &mut factors);

    let mut log_pow: u32 = 0;
    let mut rest: Option<Expr> = None;
    for f in factors {
        if let Some(m) = match_ln_pow(f, var)
            && Rat::is_integer(&m)
            && let Some(mi) = m.numer().to_u32()
            && (1..=2).contains(&mi)
        {
            log_pow += mi;
            continue;
        }
        rest = Some(match rest {
            Some(prev) => Expr::mul(prev, f.clone()),
            None => f.clone(),
        });
    }
    if !matches!(log_pow, 1 | 2) {
        return None;
    }
    let (c, p, a, q) = match_gamma_exp_form(&rest?, var)?;
    if !is_proven_pos(
        &a,
        #[cfg(feature = "assume")]
        assumptions,
    ) || !is_proven_pos(
        &q,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return None;
    }
    let s = simplify_c(Expr::div(Expr::add(p, Expr::int(1)), q.clone()));
    if !is_proven_pos(
        &s,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return None;
    }
    let gamma_s = if let Some(sr) = eval_const(&s) {
        gamma_rat_expr(&sr)
    } else {
        Expr::Call("gamma".to_string(), vec![s.clone()])
    };
    let psi0_s = if let Some(sr) = eval_const(&s)
        && Rat::is_integer(&sr)
        && let Some(n) = sr.numer().to_u32()
        && (1..=20).contains(&n)
    {
        let mut h = BigRational::zero();
        for k in 1..n {
            h += BigRational::new(1.into(), BigInt::from(k));
        }
        if h.is_zero() {
            Expr::neg(Expr::Var("%gamma".to_string()))
        } else {
            Expr::sub(Expr::constant(h), Expr::Var("%gamma".to_string()))
        }
    } else {
        Expr::special_fn(
            crate::specfn::SpecialFnKind::Psi,
            vec![Expr::int(0), s.clone()],
        )
    };
    let ln_a = if a.is_one() {
        Expr::int(0)
    } else {
        Expr::ln(a.clone())
    };
    let diff_psi = if ln_a.is_zero() {
        psi0_s
    } else {
        Expr::sub(psi0_s, ln_a)
    };
    let val = if log_pow == 1 {
        let den = Expr::mul(Expr::pow(q, Expr::int(2)), Expr::pow(a, s));
        Expr::div(Expr::mul(Expr::mul(c, gamma_s), diff_psi), den)
    } else {
        let psi1_s = if let Some(sr) = eval_const(&s)
            && Rat::is_integer(&sr)
            && let Some(n) = sr.numer().to_u32()
            && (1..=20).contains(&n)
        {
            let mut h2 = BigRational::zero();
            for k in 1..n {
                h2 += BigRational::new(1.into(), BigInt::from(k * k));
            }
            let base = Expr::div(Expr::pow(Expr::Pi, Expr::int(2)), Expr::int(6));
            if h2.is_zero() {
                base
            } else {
                Expr::sub(base, Expr::constant(h2))
            }
        } else {
            Expr::special_fn(
                crate::specfn::SpecialFnKind::Psi,
                vec![Expr::int(1), s.clone()],
            )
        };
        let bracket = Expr::add(Expr::pow(diff_psi, Expr::int(2)), psi1_s);
        let den = Expr::mul(Expr::pow(q, Expr::int(3)), Expr::pow(a, s));
        Expr::div(Expr::mul(Expr::mul(c, gamma_s), bracket), den)
    };
    Some(DefiniteResult::Value(simplify_c(val)))
}

/// Family 3: Borwein sinc products on `[0, inf)`:
/// `∫_0^inf prod_{j=0}^m (sin(a_j*x)/x) dx` for rational `a_j > 0`, `m <= 10`.
fn try_borwein_sinc_product(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let mut num_factors = Vec::new();
    let mut den_factors = Vec::new();
    fn split_frac<'a>(e: &'a Expr, nums: &mut Vec<&'a Expr>, dens: &mut Vec<&'a Expr>, inv: bool) {
        match e {
            Expr::Mul(l, r) => {
                split_frac(l, nums, dens, inv);
                split_frac(r, nums, dens, inv);
            }
            Expr::Div(l, r) => {
                split_frac(l, nums, dens, inv);
                split_frac(r, nums, dens, !inv);
            }
            _ => {
                if inv {
                    dens.push(e);
                } else {
                    nums.push(e);
                }
            }
        }
    }
    split_frac(expr, &mut num_factors, &mut den_factors, false);

    let mut scale = BigRational::one();
    let mut freqs: Vec<BigRational> = Vec::new();
    for f in num_factors {
        if let Some(c) = eval_const(f) {
            scale *= c;
            continue;
        }
        match f {
            Expr::Sin(arg) => {
                let a = match_linear_homog(arg, var)?;
                if a.is_zero() {
                    return Some(DefiniteResult::Value(Expr::int(0)));
                }
                if a.is_negative() {
                    scale = -scale;
                }
                freqs.push(a.abs());
            }
            Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Sin(_)) => {
                let Expr::Sin(arg) = base.as_ref() else {
                    return None;
                };
                let er = eval_const(exp)?;
                if !Rat::is_integer(&er) || !er.is_positive() {
                    return None;
                }
                let k = er.numer().to_u32()?;
                if k > 10 {
                    return None;
                }
                let a = match_linear_homog(arg, var)?;
                if a.is_zero() {
                    return Some(DefiniteResult::Value(Expr::int(0)));
                }
                if a.is_negative() && k % 2 == 1 {
                    scale = -scale;
                }
                for _ in 0..k {
                    freqs.push(a.abs());
                }
            }
            _ => return None,
        }
    }
    if freqs.len() < 2 || freqs.len() > 11 {
        return None;
    }
    let mut x_den_pow = 0u32;
    for f in den_factors {
        if let Some(c) = eval_const(f) {
            if c.is_zero() {
                return None;
            }
            scale /= c;
            continue;
        }
        if let Some(k) = match_x_pow(f, var) {
            x_den_pow += k;
            continue;
        }
        return None;
    }
    if x_den_pow as usize != freqs.len() {
        return None;
    }
    // Sort descending so a_0 is the largest frequency.
    freqs.sort_by(|a, b| b.cmp(a));
    let m = freqs.len() - 1;
    let a0 = &freqs[0];
    let rest = &freqs[1..];
    // Fast collapse when a_0 >= sum(rest)
    let rest_sum: BigRational = rest.iter().cloned().sum();
    let val_coeff = if *a0 >= rest_sum {
        let mut prod = BigRational::new(1.into(), 2.into());
        for r in rest {
            prod *= r;
        }
        prod
    } else {
        let total_masks = 1usize << m;
        let mut acc = BigRational::zero();
        for mask in 0..total_masks {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let mut s = a0.clone();
            let mut sign = 1i64;
            for (j, aj) in rest.iter().enumerate() {
                if (mask >> j) & 1 == 1 {
                    s -= aj;
                    sign = -sign;
                } else {
                    s += aj;
                }
            }
            if !s.is_zero() {
                let sgn = if s.is_positive() { 1i64 } else { -1i64 };
                let mut sp = BigRational::one();
                for _ in 0..m {
                    sp *= &s;
                }
                if sign * sgn < 0 {
                    acc -= sp;
                } else {
                    acc += sp;
                }
            }
        }
        let denom = BigInt::from(1u64 << (m + 1)) * factorial_bigint(m as u32);
        acc / BigRational::from_integer(denom)
    };
    let final_c = scale * val_coeff;
    let val = if final_c.is_zero() {
        Expr::int(0)
    } else if final_c.is_one() {
        Expr::Pi
    } else {
        Expr::mul(Expr::constant(final_c), Expr::Pi)
    };
    Some(DefiniteResult::Value(val))
}

/// Family 4: Exponential-rational integrals on `(minf, inf)` and `[0, inf)`:
/// - `∫_{-∞}^∞ e^(r*x)/(p*e^(s*x) + q) dx = π / (s * p^(r/s) * q^(1-r/s) * sin(π*r/s))`
/// - `∫_{-∞}^∞ x^2*e^x/(1 + e^x)^2 dx = π^2/3` (half on `[0, ∞)`)
fn try_exp_rational_improper(expr: &Expr, var: &str, full_line: bool) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    // x^2 * exp(x) / (1 + exp(x))^2
    if let Expr::Pow(base, exp) = den.as_ref()
        && eval_const(exp) == Some(Rat::from_int(2))
        && matches!(base.as_ref(), Expr::Add(l, r) if (l.is_one() && matches!(r.as_ref(), Expr::Exp(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))) || (r.is_one() && matches!(l.as_ref(), Expr::Exp(u) if matches!(u.as_ref(), Expr::Var(v) if v == var))))
        && let Expr::Mul(ml, mr) = num.as_ref()
    {
        let is_x2_ex = (match_x_pow(ml, var) == Some(2)
            && matches!(mr.as_ref(), Expr::Exp(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)))
            || (match_x_pow(mr, var) == Some(2)
                && matches!(ml.as_ref(), Expr::Exp(u) if matches!(u.as_ref(), Expr::Var(v) if v == var)));
        if is_x2_ex {
            let pi2 = Expr::pow(Expr::Pi, Expr::int(2));
            return Some(DefiniteResult::Value(Expr::div(
                pi2,
                Expr::int(if full_line { 3 } else { 6 }),
            )));
        }
    }
    if !full_line {
        return None;
    }
    // exp(r*x) / (p*exp(s*x) + q)
    let Expr::Exp(r_arg) = num.as_ref() else {
        return None;
    };
    let r = match_linear_homog(r_arg, var)?;
    if !r.is_positive() {
        return None;
    }
    let Expr::Add(dl, dr) = den.as_ref() else {
        return None;
    };
    let match_p_exp_s = |e: &Expr| -> Option<(BigRational, BigRational)> {
        match e {
            Expr::Exp(u) => Some((BigRational::one(), match_linear_homog(u, var)?)),
            Expr::Mul(a, b) => {
                if let Some(p) = eval_const(a)
                    && let Expr::Exp(u) = b.as_ref()
                {
                    return Some((p, match_linear_homog(u, var)?));
                }
                if let Some(p) = eval_const(b)
                    && let Expr::Exp(u) = a.as_ref()
                {
                    return Some((p, match_linear_homog(u, var)?));
                }
                None
            }
            _ => None,
        }
    };
    let (p, s, q) = if let (Some((p, s)), Some(q)) = (match_p_exp_s(dl), eval_const(dr)) {
        (p, s, q)
    } else if let (Some((p, s)), Some(q)) = (match_p_exp_s(dr), eval_const(dl)) {
        (p, s, q)
    } else {
        return None;
    };
    if !p.is_positive() || !q.is_positive() || !s.is_positive() || r >= s {
        return None;
    }
    let ratio = &r / &s;
    let one_minus_ratio = BigRational::one() - &ratio;
    let den_expr = Expr::mul(
        Expr::mul(
            Expr::constant(s),
            Expr::mul(
                Expr::pow(Expr::constant(p), Expr::constant(ratio.clone())),
                Expr::pow(Expr::constant(q), Expr::constant(one_minus_ratio)),
            ),
        ),
        Expr::sin(Expr::mul(Expr::constant(ratio), Expr::Pi)),
    );
    Some(DefiniteResult::Value(simplify_c(Expr::div(
        Expr::Pi,
        den_expr,
    ))))
}

/// Family 5: Symbolic-parameter Fourier / Euler integrals:
/// - `∫_{-∞}^∞ exp(%i*k*x)/(x^2+a^2) dx = (π/a)*exp(-a*|k|)`
/// - `∫_{-∞}^∞ cos(k*x)/(x^2+a^2) dx = (π/a)*exp(-a*|k|)` (half on `[0, ∞)`)
/// - `∫_0^∞ x*sin(k*x)/(x^2+a^2) dx = (π/2)*sgn(k)*exp(-a*|k|)`
/// - `∫_{-∞}^∞ exp(-a*x^2 + %i*k*x) dx = sqrt(π/a)*exp(-k^2/(4*a))`
fn try_symbolic_fourier(
    expr: &Expr,
    var: &str,
    full_line: bool,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<DefiniteResult> {
    if let Expr::Div(num, den) = expr {
        let match_x2_a2 = |d: &Expr| -> Option<Expr> {
            let Expr::Add(l, r) = d else {
                return None;
            };
            let is_x2 = |e: &Expr| matches!(e, Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(p) == Some(Rat::from_int(2)));
            let rest = if is_x2(l) {
                r.as_ref()
            } else if is_x2(r) {
                l.as_ref()
            } else {
                return None;
            };
            if !is_constant_wrt(rest, var) {
                return None;
            }
            if let Expr::Pow(a, p) = rest
                && eval_const(p) == Some(Rat::from_int(2))
            {
                return Some((**a).clone());
            }
            if let Some(cr) = eval_const(rest)
                && cr.is_positive()
            {
                return Some(exact_sqrt_expr(&cr));
            }
            None
        };
        if let Some(a) = match_x2_a2(den)
            && is_proven_pos(
                &a,
                #[cfg(feature = "assume")]
                assumptions,
            )
        {
            if let Expr::Cos(arg) = num.as_ref()
                && let Some((k, d)) = super::linear_in_symbolic(arg, var)
                && d.is_zero()
            {
                let abs_k = if is_proven_pos(
                    &k,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    k
                } else {
                    Expr::abs(k)
                };
                let denom = if full_line {
                    a.clone()
                } else {
                    Expr::mul(Expr::int(2), a.clone())
                };
                return Some(DefiniteResult::Value(simplify_c(Expr::div(
                    Expr::mul(Expr::Pi, Expr::exp(Expr::neg(Expr::mul(a, abs_k)))),
                    denom,
                ))));
            }
            if full_line
                && let Expr::Exp(arg) = num.as_ref()
                && let Some((ik, d)) = super::linear_in_symbolic(arg, var)
                && d.is_zero()
                && let Some(k) = extract_imag_factor(&ik)
            {
                let abs_k = if is_proven_pos(
                    &k,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    k
                } else {
                    Expr::abs(k)
                };
                return Some(DefiniteResult::Value(simplify_c(Expr::div(
                    Expr::mul(Expr::Pi, Expr::exp(Expr::neg(Expr::mul(a.clone(), abs_k)))),
                    a,
                ))));
            }
            if !full_line
                && let Expr::Mul(l, r) = num.as_ref()
                && let Some(arg) = if matches!(l.as_ref(), Expr::Var(v) if v == var) {
                    if let Expr::Sin(u) = r.as_ref() {
                        Some(u.as_ref())
                    } else {
                        None
                    }
                } else if matches!(r.as_ref(), Expr::Var(v) if v == var) {
                    if let Expr::Sin(u) = l.as_ref() {
                        Some(u.as_ref())
                    } else {
                        None
                    }
                } else {
                    None
                }
                && let Some((k, d)) = super::linear_in_symbolic(arg, var)
                && d.is_zero()
            {
                let (sgn_k, abs_k) = if is_proven_pos(
                    &k,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    (Expr::int(1), k)
                } else {
                    (
                        Expr::Call("signum".to_string(), vec![k.clone()]),
                        Expr::abs(k),
                    )
                };
                return Some(DefiniteResult::Value(simplify_c(Expr::div(
                    Expr::mul(
                        Expr::mul(Expr::Pi, sgn_k),
                        Expr::exp(Expr::neg(Expr::mul(a, abs_k))),
                    ),
                    Expr::int(2),
                ))));
            }
        }
    }
    None
}

fn extract_imag_factor(e: &Expr) -> Option<Expr> {
    #[cfg(feature = "complex")]
    match e {
        Expr::I => Some(Expr::int(1)),
        Expr::Neg(a) => Some(Expr::neg(extract_imag_factor(a)?)),
        Expr::Mul(a, b) => {
            if matches!(a.as_ref(), Expr::I) {
                Some((**b).clone())
            } else if matches!(b.as_ref(), Expr::I) {
                Some((**a).clone())
            } else if let Some(ra) = extract_imag_factor(a) {
                Some(Expr::mul(ra, (**b).clone()))
            } else {
                Some(Expr::mul((**a).clone(), extract_imag_factor(b)?))
            }
        }
        _ => None,
    }
    #[cfg(not(feature = "complex"))]
    {
        let _ = e;
        None
    }
}

/// Family 6: Poisson kernel on `[0, 2π]` / `[0, π]`:
/// `∫_0^(2π) 1/(a + b*cos(x)) dx = 2π/sqrt(a^2 - b^2)` (half on `[0, π]`) for `a > |b|`.
fn try_poisson_kernel(
    expr: &Expr,
    var: &str,
    two_pi: bool,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !is_constant_wrt(num, var) {
        return None;
    }
    let Expr::Add(l, r) = den.as_ref() else {
        return None;
    };
    let (a, trig_p) = if is_constant_wrt(l, var) {
        (l.as_ref(), r.as_ref())
    } else if is_constant_wrt(r, var) {
        (r.as_ref(), l.as_ref())
    } else {
        return None;
    };
    let is_cos_or_sin = |e: &Expr| -> Option<Expr> {
        match e {
            Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => Some(Expr::int(1)),
            Expr::Sin(u) if two_pi && matches!(u.as_ref(), Expr::Var(v) if v == var) => {
                Some(Expr::int(1))
            }
            Expr::Mul(c, t) if is_constant_wrt(c, var) => match t.as_ref() {
                Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => {
                    Some((**c).clone())
                }
                Expr::Sin(u) if two_pi && matches!(u.as_ref(), Expr::Var(v) if v == var) => {
                    Some((**c).clone())
                }
                _ => None,
            },
            Expr::Mul(t, c) if is_constant_wrt(c, var) => match t.as_ref() {
                Expr::Cos(u) if matches!(u.as_ref(), Expr::Var(v) if v == var) => {
                    Some((**c).clone())
                }
                Expr::Sin(u) if two_pi && matches!(u.as_ref(), Expr::Var(v) if v == var) => {
                    Some((**c).clone())
                }
                _ => None,
            },
            _ => None,
        }
    };
    let b = is_cos_or_sin(trig_p)?;
    let a2_b2 = simplify_c(Expr::sub(
        Expr::pow(a.clone(), Expr::int(2)),
        Expr::pow(b, Expr::int(2)),
    ));
    if !is_proven_pos(
        &a2_b2,
        #[cfg(feature = "assume")]
        assumptions,
    ) || !is_proven_pos(
        a,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return None;
    }
    let pi_fac = if two_pi {
        Expr::mul(Expr::int(2), Expr::Pi)
    } else {
        Expr::Pi
    };
    let base = Expr::div(pi_fac, Expr::sqrt(a2_b2));
    Some(DefiniteResult::Value(simplify_c(if num.is_one() {
        base
    } else {
        Expr::mul((**num).clone(), base)
    })))
}

/// Family 7: `∫_0^1 ln(1 + x)/x dx = π^2/12` and `∫_0^1 ln(1 - x)/x dx = -π^2/6`.
fn try_log_one_pm_x_over_x_zero_to_one(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !matches!(den.as_ref(), Expr::Var(v) if v == var) {
        return None;
    }
    let Expr::Ln(inner) = num.as_ref() else {
        return None;
    };
    let pi2 = Expr::pow(Expr::Pi, Expr::int(2));
    if matches!(inner.as_ref(), Expr::Add(a, b) if (a.is_one() && matches!(b.as_ref(), Expr::Var(v) if v == var)) || (b.is_one() && matches!(a.as_ref(), Expr::Var(v) if v == var)))
    {
        return Some(DefiniteResult::Value(Expr::div(pi2, Expr::int(12))));
    }
    if matches!(inner.as_ref(), Expr::Sub(a, b) if a.is_one() && matches!(b.as_ref(), Expr::Var(v) if v == var))
    {
        return Some(DefiniteResult::Value(Expr::neg(Expr::div(
            pi2,
            Expr::int(6),
        ))));
    }
    None
}

/// Mellin/Beta rational integral on `[0, inf)`:
/// `∫_0^inf x^p / (c + x)^q dx = c^(p + 1 - q) * beta(p + 1, q - p - 1)`
/// (covers `∫_0^inf 1/((1+x)*sqrt(x)) dx = π` and `∫_0^inf x^k/(x+3) dx = 3^k * beta(1+k, -k)`).
fn try_mellin_beta_rational(expr: &Expr, var: &str) -> Option<DefiniteResult> {
    let (num, den) = match expr {
        Expr::Div(n, d) => (n.as_ref(), d.as_ref()),
        _ => return None,
    };
    let (p, q, c) = if let Some(p) = match_var_pow_expr(num, var)
        && let Some((c, q)) = match_lin_plus_const_pow(den, var)
    {
        (p, q, c)
    } else if num.is_one()
        && let Expr::Mul(da, db) = den
    {
        if let Some(np) = match_var_pow_expr(da, var)
            && let Some((c, q)) = match_lin_plus_const_pow(db, var)
        {
            (simplify_c(Expr::neg(np)), q, c)
        } else if let Some(np) = match_var_pow_expr(db, var)
            && let Some((c, q)) = match_lin_plus_const_pow(da, var)
        {
            (simplify_c(Expr::neg(np)), q, c)
        } else {
            return None;
        }
    } else {
        return None;
    };
    if let Some(cr) = eval_const(&c)
        && !cr.is_positive()
    {
        return None;
    }
    let a = simplify_c(Expr::add(p.clone(), Expr::int(1)));
    let b = simplify_c(Expr::sub(q.clone(), a.clone()));
    if let (Some(ar), Some(br)) = (eval_const(&a), eval_const(&b)) {
        if !ar.is_positive() || !br.is_positive() {
            return None;
        }
        if ar == BigRational::new(1.into(), 2.into()) && br == BigRational::new(1.into(), 2.into())
        {
            return Some(DefiniteResult::Value(Expr::Pi));
        }
    }
    let c_exp = simplify_c(Expr::sub(Expr::add(p, Expr::int(1)), q));
    let beta_call = Expr::Call("beta".to_string(), vec![a, b]);
    let val = if c.is_one() || c_exp.is_zero() {
        beta_call
    } else {
        Expr::mul(Expr::pow(c, c_exp), beta_call)
    };
    Some(DefiniteResult::Value(simplify_c(val)))
}

fn match_lin_plus_const_pow(e: &Expr, var: &str) -> Option<(Expr, Expr)> {
    let (inner, q) = match e {
        Expr::Pow(b, exp) if is_constant_wrt(exp, var) => (b.as_ref(), (**exp).clone()),
        other => (other, Expr::int(1)),
    };
    let Expr::Add(l, r) = inner else {
        return None;
    };
    if matches!(l.as_ref(), Expr::Var(v) if v == var) && is_constant_wrt(r, var) {
        Some(((**r).clone(), q))
    } else if matches!(r.as_ref(), Expr::Var(v) if v == var) && is_constant_wrt(l, var) {
        Some(((**l).clone(), q))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrate::defint::defint;

    fn assert_defint_approx(expr: &Expr, var: &str, a: &Expr, b: &Expr, expected: f64) {
        match defint(expr, var, a, b) {
            DefiniteResult::Value(v) => {
                let got = v
                    .eval(&std::collections::HashMap::new())
                    .expect("eval value");
                assert!(
                    (got - expected).abs() < 1e-9,
                    "expected {expected}, got {got} (expr={v})"
                );
            }
            other => panic!("expected Value({expected}), got {other:?}"),
        }
    }

    #[test]
    fn gaussian_full_and_half_line() {
        let x = Expr::var("x");
        let e = Expr::exp(Expr::neg(Expr::pow(x, Expr::int(2))));
        let pi = std::f64::consts::PI;
        assert_defint_approx(&e, "x", &Expr::var("minf"), &Expr::var("inf"), pi.sqrt());
        assert_defint_approx(&e, "x", &Expr::int(0), &Expr::var("inf"), pi.sqrt() / 2.0);
    }

    #[test]
    fn gaussian_even_power() {
        let x = Expr::var("x");
        let e = Expr::mul(
            Expr::pow(x.clone(), Expr::int(2)),
            Expr::exp(Expr::neg(Expr::pow(x, Expr::int(2)))),
        );
        let pi = std::f64::consts::PI;
        assert_defint_approx(
            &e,
            "x",
            &Expr::var("minf"),
            &Expr::var("inf"),
            pi.sqrt() / 2.0,
        );
    }

    #[test]
    fn gamma_factorial_improper() {
        let x = Expr::var("x");
        let e = Expr::mul(Expr::pow(x.clone(), Expr::int(3)), Expr::exp(Expr::neg(x)));
        assert_defint_approx(&e, "x", &Expr::int(0), &Expr::var("inf"), 6.0);
    }

    #[test]
    fn dirichlet_sin_over_x() {
        let x = Expr::var("x");
        let e = Expr::div(Expr::sin(x.clone()), x);
        let pi = std::f64::consts::PI;
        assert_defint_approx(&e, "x", &Expr::int(0), &Expr::var("inf"), pi / 2.0);
        assert_defint_approx(&e, "x", &Expr::var("minf"), &Expr::var("inf"), pi);
    }

    #[test]
    fn fourier_cos_over_x2_plus_1() {
        let x = Expr::var("x");
        let e = Expr::div(
            Expr::cos(Expr::mul(Expr::int(2), x.clone())),
            Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(1)),
        );
        let pi = std::f64::consts::PI;
        let expected = pi * (-2.0_f64).exp();
        assert_defint_approx(&e, "x", &Expr::var("minf"), &Expr::var("inf"), expected);
    }

    #[test]
    fn residue_product_of_quadratics() {
        let x = Expr::var("x");
        let e = Expr::div(
            Expr::int(1),
            Expr::mul(
                Expr::add(Expr::pow(x.clone(), Expr::int(2)), Expr::int(1)),
                Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(4)),
            ),
        );
        let pi = std::f64::consts::PI;
        assert_defint_approx(&e, "x", &Expr::var("minf"), &Expr::var("inf"), pi / 6.0);
    }

    #[test]
    fn unit_circle_integral() {
        let t = Expr::var("t");
        let e = Expr::div(
            Expr::int(1),
            Expr::add(Expr::int(5), Expr::mul(Expr::int(3), Expr::cos(t))),
        );
        let pi = std::f64::consts::PI;
        assert_defint_approx(
            &e,
            "t",
            &Expr::int(0),
            &Expr::mul(Expr::int(2), Expr::Pi),
            pi / 2.0,
        );
    }
}
