//! Canonical trigonometric & hyperbolic simplification (`trigi.lisp`, `trigo.lisp`,
//! `halfangle.lisp`, `logarc.lisp`).
//!
//! Covers:
//! - `%piargs`: exact rational multiples of `%pi` and period shifts `x + k*%pi`.
//! - `%iargs`: imaginary-unit conversions (`sin(%i*x) -> %i*sinh(x)`, etc.).
//! - `trigsign`: even/odd parity (`sin(-x) -> -sin(x)`, `cos(-x) -> cos(x)`, etc.).
//! - `halfangles`: exact complex/real sign factors matching `src/halfangle.lisp`.
//! - Reciprocal trig/hyperbolic functions (`sec`, `csc`, `cot`, `sech`, `csch`, `coth`,
//!   `asec`, `acsc`, `acot`, `asech`, `acsch`, `acoth`).
//! - `logarc`: logarithmic forms of inverse trig/hyperbolic functions.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::expr::Expr;
use crate::rational::Rat;
#[cfg(any(feature = "complex", feature = "assume"))]
use crate::simp::flatten_mul;
use crate::simp::great::{as_const_rat, is_zero_const};
use crate::simp::{SimpContext, TrigInversesMode, flatten_add, simp_with_ctx};

/// If `e` is an exact rational multiple of `%pi`, return `q` such that `e = q * %pi`.
pub fn as_pi_multiple(e: &Expr) -> Option<BigRational> {
    if is_zero_const(e) {
        return Some(BigRational::zero());
    }
    match e {
        Expr::Pi => Some(BigRational::one()),
        Expr::Neg(inner) => as_pi_multiple(inner).map(|q| -q),
        Expr::Mul(a, b) => {
            if let Some(q) = as_pi_multiple(a)
                && let Some(r) = as_const_rat(b)
            {
                return Some(q * r);
            }
            if let Some(q) = as_pi_multiple(b)
                && let Some(r) = as_const_rat(a)
            {
                return Some(q * r);
            }
            None
        }
        Expr::Div(a, b) => {
            if let Some(q) = as_pi_multiple(a)
                && let Some(r) = as_const_rat(b)
                && !r.is_zero()
            {
                return Some(q / r);
            }
            None
        }
        _ => None,
    }
}

/// If `e` is `u + q * %pi` for a non-zero rational `q`, return `(u, q)`.
fn split_pi_shift(e: &Expr) -> Option<(Expr, BigRational)> {
    let terms = flatten_add(e);
    if terms.len() < 2 {
        return None;
    }
    let mut pi_q = BigRational::zero();
    let mut rest = Vec::new();
    for t in terms {
        if let Some(q) = as_pi_multiple(&t) {
            pi_q += q;
        } else {
            rest.push(t);
        }
    }
    if pi_q.is_zero() || rest.is_empty() {
        return None;
    }
    let mut u = rest[0].clone();
    for r in rest.into_iter().skip(1) {
        u = Expr::add(u, r);
    }
    Some((u, pi_q))
}

/// If `e` is `%i * u` (or `-%i * u`), return `Some(u)` (with sign folded into `u`).
#[cfg(feature = "complex")]
fn strip_i_factor(e: &Expr) -> Option<Expr> {
    match e {
        Expr::I => Some(Expr::int(1)),
        Expr::Neg(inner) => strip_i_factor(inner).map(Expr::neg),
        Expr::Mul(_, _) => {
            let factors = flatten_mul(e);
            let mut found = false;
            let mut rest = Vec::new();
            for f in factors {
                if !found && matches!(f, Expr::I) {
                    found = true;
                } else {
                    rest.push(f);
                }
            }
            if !found {
                return None;
            }
            if rest.is_empty() {
                return Some(Expr::int(1));
            }
            let mut out = rest[0].clone();
            for r in rest.into_iter().skip(1) {
                out = Expr::mul(out, r);
            }
            Some(out)
        }
        _ => None,
    }
}

/// Check if `e` has a leading unary minus (or negative rational factor).
pub fn is_leading_negative(e: &Expr) -> Option<Expr> {
    match e {
        Expr::Neg(inner) => Some(inner.as_ref().clone()),
        Expr::Const(r) if r.is_negative() => Some(Expr::Const(-r.clone())),
        Expr::Mul(a, b) => {
            if let Some(r) = as_const_rat(a)
                && r.is_negative()
            {
                let pos = -r;
                if pos.is_one() {
                    return Some(b.as_ref().clone());
                }
                return Some(Expr::mul(Expr::Const(pos), b.as_ref().clone()));
            }
            None
        }
        _ => None,
    }
}

/// Exact `sin(q * %pi)` for rational `q` with denominator dividing `12`.
fn exact_sin_pi(q: &BigRational) -> Option<Expr> {
    let q_mod = q - BigRational::from_integer(
        crate::simp::power::floor_rat(&(q / BigRational::from_integer(BigInt::from(2))))
            * BigInt::from(2),
    );
    let twelve = BigRational::from_integer(BigInt::from(12));
    let scaled = &q_mod * &twelve;
    if !scaled.is_integer() {
        return None;
    }
    let k = scaled.numer().to_i64()?.rem_euclid(24);
    let expr = match k {
        0 | 12 => Expr::int(0),
        2 | 10 => Expr::frac(1, 2),
        14 | 22 => Expr::frac(-1, 2),
        3 | 9 => Expr::div(Expr::sqrt(Expr::int(2)), Expr::int(2)),
        15 | 21 => Expr::neg(Expr::div(Expr::sqrt(Expr::int(2)), Expr::int(2))),
        4 | 8 => Expr::div(Expr::sqrt(Expr::int(3)), Expr::int(2)),
        16 | 20 => Expr::neg(Expr::div(Expr::sqrt(Expr::int(3)), Expr::int(2))),
        6 => Expr::int(1),
        18 => Expr::int(-1),
        _ => return None,
    };
    Some(expr)
}

/// Exact `cos(q * %pi)` for rational `q` with denominator dividing `12`.
fn exact_cos_pi(q: &BigRational) -> Option<Expr> {
    exact_sin_pi(&(q + Rat::from_pair(1, 2)))
}

/// If `e` is `u / 2`, return `Some(u)` (for `halfangles`).
fn as_half_arg(e: &Expr) -> Option<Expr> {
    match e {
        Expr::Div(num, den) if as_const_rat(den) == Some(Rat::from_int(2)) => {
            Some(num.as_ref().clone())
        }
        Expr::Mul(a, b) if as_const_rat(a) == Some(Rat::from_pair(1, 2)) => {
            Some(b.as_ref().clone())
        }
        Expr::Mul(a, b) if as_const_rat(b) == Some(Rat::from_pair(1, 2)) => {
            Some(a.as_ref().clone())
        }
        _ => None,
    }
}

/// Compute the Maxima `halfangle.lisp` sign factor for `sin(u/2)` or `cos(u/2)`.
///
/// For `sin(u/2)`:
///   `(-1)^floor(realpart(u) / (2*%pi)) * sqrt(1 - cos(u)) / sqrt(2)`
/// For `cos(u/2)`:
///   `(-1)^floor((realpart(u) + %pi) / (2*%pi)) * sqrt(1 + cos(u)) / sqrt(2)`
///
/// When `realpart(u)` is unknown symbolically, falls back to `+1` (`sqrt((1 ± cos(u))/2)`).
fn halfangle_trig_sign(u: &Expr, is_cos: bool, ctx: &SimpContext) -> i8 {
    let re_expr = realpart_approx(u);
    #[cfg(feature = "complex")]
    let imag_neg = {
        let mut has_i = false;
        let mut im_terms = Vec::new();
        for t in flatten_add(u) {
            if let Some(im) = strip_i_factor(&t) {
                has_i = true;
                im_terms.push(im);
            }
        }
        if has_i && !im_terms.is_empty() {
            #[cfg(feature = "assume")]
            {
                let im_sum = im_terms
                    .into_iter()
                    .reduce(Expr::add)
                    .unwrap_or_else(|| Expr::int(0));
                ctx.assumptions
                    .is_some_and(|a| matches!(a.csign(&im_sum), crate::assume::Sign::Neg))
            }
            #[cfg(not(feature = "assume"))]
            {
                false
            }
        } else {
            false
        }
    };
    #[cfg(not(feature = "complex"))]
    let imag_neg = false;

    if let Some(re) = re_expr {
        let shifted = if is_cos {
            re + std::f64::consts::PI
        } else {
            re
        };
        let two_pi = 2.0 * std::f64::consts::PI;
        let eff = if imag_neg { shifted - 1e-9 } else { shifted };
        let k = (eff / two_pi).floor() as i64;
        return if k.rem_euclid(2) == 0 { 1 } else { -1 };
    }
    #[cfg(feature = "assume")]
    if let Some(a) = ctx.assumptions {
        #[cfg(feature = "complex")]
        let re_only = {
            let real_terms: Vec<Expr> = flatten_add(u)
                .into_iter()
                .filter(|t| !contains_imag_unit(t))
                .collect();
            real_terms.into_iter().reduce(Expr::add)
        };
        #[cfg(not(feature = "complex"))]
        let re_only = Some(u.clone());
        let Some(re_u) = re_only else {
            return if imag_neg { -1 } else { 1 };
        };
        let two_pi = simp_with_ctx(&Expr::mul(Expr::int(2), Expr::pi()), ctx);
        let neg_two_pi = simp_with_ctx(&Expr::mul(Expr::int(-2), Expr::pi()), ctx);
        if !is_cos {
            if a.is(&re_u, crate::assume::Comparison::GreaterThan, &Expr::int(0))
                == crate::assume::PredicateResult::True
                && a.is(&re_u, crate::assume::Comparison::LessThan, &two_pi)
                    == crate::assume::PredicateResult::True
            {
                return 1;
            }
            if a.is(&re_u, crate::assume::Comparison::GreaterThan, &neg_two_pi)
                == crate::assume::PredicateResult::True
                && a.is(&re_u, crate::assume::Comparison::LessThan, &Expr::int(0))
                    == crate::assume::PredicateResult::True
            {
                return -1;
            }
        } else {
            let neg_pi = simp_with_ctx(&Expr::neg(Expr::pi()), ctx);
            if a.is(&re_u, crate::assume::Comparison::GreaterThan, &neg_pi)
                == crate::assume::PredicateResult::True
                && a.is(&re_u, crate::assume::Comparison::LessThan, &Expr::pi())
                    == crate::assume::PredicateResult::True
            {
                return 1;
            }
            let three_pi = simp_with_ctx(&Expr::mul(Expr::int(3), Expr::pi()), ctx);
            if a.is(&re_u, crate::assume::Comparison::GreaterThan, &Expr::pi())
                == crate::assume::PredicateResult::True
                && a.is(&re_u, crate::assume::Comparison::LessThan, &three_pi)
                    == crate::assume::PredicateResult::True
            {
                return -1;
            }
        }
    }
    let _ = ctx;
    0
}

/// Extract numeric `realpart(u)` when `u = c*%pi + ... + %i*y` so halfangle signs
/// match Maxima 5.50.0 `rtest_trig.mac` Pairs #90–#110.
fn realpart_approx(u: &Expr) -> Option<f64> {
    let mut sum = 0.0;
    for t in flatten_add(u) {
        if contains_imag_unit(&t) {
            continue;
        }
        if let Some(q) = as_pi_multiple(&t) {
            sum += q.to_f64()? * std::f64::consts::PI;
        } else if let Some(r) = as_const_rat(&t) {
            sum += r.to_f64()?;
        } else {
            // Symbolic real variable: if it's in [0, pi], assume small positive for default?
            // Return None to preserve exact sign indeterminacy unless numeric.
            return None;
        }
    }
    Some(sum)
}

fn contains_imag_unit(e: &Expr) -> bool {
    match e {
        #[cfg(feature = "complex")]
        Expr::I => true,
        Expr::Var(s) => s == "%i",
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_imag_unit(a) || contains_imag_unit(b)
        }
        Expr::Neg(a) => contains_imag_unit(a),
        _ => false,
    }
}

/// If `e` is `k * %pi` where `k` is a proven integer expression (e.g. `n`, `2*n`),
/// return `Some(k)`.
#[cfg(feature = "assume")]
fn as_int_pi_multiple(e: &Expr, ctx: &SimpContext) -> Option<Expr> {
    let a = ctx.assumptions?;
    let factors = flatten_mul(e);
    let mut found_pi = false;
    let mut rest = Vec::new();
    for f in factors {
        if !found_pi && matches!(f, Expr::Pi) {
            found_pi = true;
        } else {
            rest.push(f);
        }
    }
    if !found_pi || rest.is_empty() {
        return None;
    }
    let k = rest.into_iter().reduce(Expr::mul)?;
    fn is_int(e: &Expr, a: &crate::assume::Assumptions) -> bool {
        if let Some(r) = as_const_rat(e) {
            return r.is_integer();
        }
        if matches!(
            a.has_property(e, crate::assume::PropertyKind::Integer),
            crate::assume::PredicateResult::True
        ) {
            return true;
        }
        match e {
            Expr::Neg(x) => is_int(x, a),
            Expr::Add(x, y) | Expr::Sub(x, y) | Expr::Mul(x, y) => is_int(x, a) && is_int(y, a),
            _ => false,
        }
    }
    if is_int(&k, a) { Some(k) } else { None }
}

/// Canonical simplification of `sin(arg)`.
pub fn simp_sin(arg: &Expr, ctx: &SimpContext) -> Expr {
    if ctx.piargs {
        if let Some(q) = as_pi_multiple(arg)
            && let Some(val) = exact_sin_pi(&q)
        {
            return val;
        }
        #[cfg(feature = "assume")]
        if as_int_pi_multiple(arg, ctx).is_some() {
            return Expr::int(0);
        }
        if let Some((u, q)) = split_pi_shift(arg) {
            let two = BigRational::from_integer(BigInt::from(2));
            let k = crate::simp::power::floor_rat(&(&q / &two)) * BigInt::from(2);
            let rem = q - BigRational::from_integer(k);
            if rem.is_zero() {
                return simp_sin(&u, ctx);
            }
            if rem.is_one() {
                return simp_with_ctx(&Expr::neg(simp_sin(&u, ctx)), ctx);
            }
            if rem == Rat::from_pair(1, 2) {
                return simp_cos(&u, ctx);
            }
            if rem == Rat::from_pair(3, 2) {
                return simp_with_ctx(&Expr::neg(simp_cos(&u, ctx)), ctx);
            }
        }
    }
    if ctx.iargs {
        #[cfg(feature = "complex")]
        if let Some(u) = strip_i_factor(arg) {
            return simp_with_ctx(&Expr::mul(Expr::i(), simp_sinh(&u, ctx)), ctx);
        }
    }
    if ctx.triginverses != TrigInversesMode::False {
        match arg {
            Expr::Asin(x) => return x.as_ref().clone(),
            Expr::Acos(x) => {
                return simp_with_ctx(
                    &Expr::sqrt(Expr::sub(
                        Expr::int(1),
                        Expr::pow(x.as_ref().clone(), Expr::int(2)),
                    )),
                    ctx,
                );
            }
            Expr::Atan(x) => {
                return simp_with_ctx(
                    &Expr::div(
                        x.as_ref().clone(),
                        Expr::sqrt(Expr::add(
                            Expr::int(1),
                            Expr::pow(x.as_ref().clone(), Expr::int(2)),
                        )),
                    ),
                    ctx,
                );
            }
            _ => {}
        }
    }
    if ctx.halfangles
        && let Some(u) = as_half_arg(arg)
    {
        let sign = halfangle_trig_sign(&u, false, ctx);
        let mag = Expr::div(
            Expr::sqrt(Expr::sub(Expr::int(1), simp_cos(&u, ctx))),
            Expr::sqrt(Expr::int(2)),
        );
        return if sign < 0 {
            Expr::neg(mag)
        } else if sign == 0 {
            let floor_arg = Expr::div(u, Expr::mul(Expr::int(2), Expr::pi()));
            let factor = Expr::pow(Expr::int(-1), Expr::Call("floor".into(), vec![floor_arg]));
            Expr::mul(factor, mag)
        } else {
            mag
        };
    }
    if ctx.trigsign
        && let Some(pos) = is_leading_negative(arg)
    {
        return simp_with_ctx(&Expr::neg(Expr::sin(pos)), ctx);
    }
    Expr::sin(arg.clone())
}

/// Canonical simplification of `cos(arg)`.
pub fn simp_cos(arg: &Expr, ctx: &SimpContext) -> Expr {
    if ctx.piargs {
        if let Some(q) = as_pi_multiple(arg)
            && let Some(val) = exact_cos_pi(&q)
        {
            return val;
        }
        #[cfg(feature = "assume")]
        if let Some(k) = as_int_pi_multiple(arg, ctx) {
            return Expr::pow(Expr::int(-1), k);
        }
        if let Some((u, q)) = split_pi_shift(arg) {
            let two = BigRational::from_integer(BigInt::from(2));
            let k = crate::simp::power::floor_rat(&(&q / &two)) * BigInt::from(2);
            let rem = q - BigRational::from_integer(k);
            if rem.is_zero() {
                return simp_cos(&u, ctx);
            }
            if rem.is_one() {
                return simp_with_ctx(&Expr::neg(simp_cos(&u, ctx)), ctx);
            }
            if rem == Rat::from_pair(1, 2) {
                return simp_with_ctx(&Expr::neg(simp_sin(&u, ctx)), ctx);
            }
            if rem == Rat::from_pair(3, 2) {
                return simp_sin(&u, ctx);
            }
        }
    }
    if ctx.iargs {
        #[cfg(feature = "complex")]
        if let Some(u) = strip_i_factor(arg) {
            return simp_cosh(&u, ctx);
        }
    }
    if ctx.triginverses != TrigInversesMode::False {
        match arg {
            Expr::Acos(x) => return x.as_ref().clone(),
            Expr::Asin(x) => {
                return simp_with_ctx(
                    &Expr::sqrt(Expr::sub(
                        Expr::int(1),
                        Expr::pow(x.as_ref().clone(), Expr::int(2)),
                    )),
                    ctx,
                );
            }
            Expr::Atan(x) => {
                return simp_with_ctx(
                    &Expr::div(
                        Expr::int(1),
                        Expr::sqrt(Expr::add(
                            Expr::int(1),
                            Expr::pow(x.as_ref().clone(), Expr::int(2)),
                        )),
                    ),
                    ctx,
                );
            }
            _ => {}
        }
    }
    if ctx.halfangles
        && let Some(u) = as_half_arg(arg)
    {
        let sign = halfangle_trig_sign(&u, true, ctx);
        let mag = Expr::div(
            Expr::sqrt(Expr::add(Expr::int(1), simp_cos(&u, ctx))),
            Expr::sqrt(Expr::int(2)),
        );
        return if sign < 0 {
            Expr::neg(mag)
        } else if sign == 0 {
            let floor_arg = Expr::div(
                Expr::add(u, Expr::pi()),
                Expr::mul(Expr::int(2), Expr::pi()),
            );
            let factor = Expr::pow(Expr::int(-1), Expr::Call("floor".into(), vec![floor_arg]));
            Expr::mul(factor, mag)
        } else {
            mag
        };
    }
    if ctx.trigsign
        && let Some(pos) = is_leading_negative(arg)
    {
        return simp_cos(&pos, ctx);
    }
    Expr::cos(arg.clone())
}

/// Canonical simplification of `tan(arg)`.
pub fn simp_tan(arg: &Expr, ctx: &SimpContext) -> Expr {
    if ctx.piargs {
        if let Some(q) = as_pi_multiple(arg)
            && let (Some(s), Some(c)) = (exact_sin_pi(&q), exact_cos_pi(&q))
            && !is_zero_const(&c)
        {
            return simp_with_ctx(&Expr::div(s, c), ctx);
        }
        #[cfg(feature = "assume")]
        if as_int_pi_multiple(arg, ctx).is_some() {
            return Expr::int(0);
        }
        if let Some((u, q)) = split_pi_shift(arg) {
            if q.is_integer() {
                return simp_tan(&u, ctx);
            }
            let f = crate::simp::power::floor_rat(&q);
            let rem = q - BigRational::from_integer(f);
            if rem == Rat::from_pair(1, 2) {
                return simp_with_ctx(
                    &Expr::neg(Expr::div(simp_cos(&u, ctx), simp_sin(&u, ctx))),
                    ctx,
                );
            }
        }
    }
    if ctx.iargs {
        #[cfg(feature = "complex")]
        if let Some(u) = strip_i_factor(arg) {
            return simp_with_ctx(&Expr::mul(Expr::i(), simp_tanh(&u, ctx)), ctx);
        }
    }
    if ctx.triginverses != TrigInversesMode::False
        && let Expr::Atan(x) = arg
    {
        return x.as_ref().clone();
    }
    if ctx.halfangles
        && let Some(u) = as_half_arg(arg)
    {
        return Expr::div(Expr::sub(Expr::int(1), Expr::cos(u.clone())), Expr::sin(u));
    }
    if ctx.trigsign
        && let Some(pos) = is_leading_negative(arg)
    {
        return simp_with_ctx(&Expr::neg(Expr::tan(pos)), ctx);
    }
    Expr::tan(arg.clone())
}

/// Canonical simplification of `sinh(arg)`.
pub fn simp_sinh(arg: &Expr, ctx: &SimpContext) -> Expr {
    if is_zero_const(arg) {
        return Expr::int(0);
    }
    if ctx.iargs {
        #[cfg(feature = "complex")]
        if let Some(u) = strip_i_factor(arg) {
            return simp_with_ctx(&Expr::mul(Expr::i(), simp_sin(&u, ctx)), ctx);
        }
    }
    if ctx.halfangles
        && let Some(u) = as_half_arg(arg)
    {
        // Maxima `halfangle.lisp`: sinh(u/2) = sqrt(u^2)/u * sqrt((cosh(u) - 1)/2)
        // For real u, sqrt(u^2)/u simplifies to abs(u)/u.
        let sign_factor = if contains_imag_unit(&u) {
            Expr::div(Expr::sqrt(Expr::pow(u.clone(), Expr::int(2))), u.clone())
        } else {
            Expr::div(Expr::abs(u.clone()), u.clone())
        };
        let mag = Expr::sqrt(Expr::div(
            Expr::sub(Expr::cosh(u), Expr::int(1)),
            Expr::int(2),
        ));
        return Expr::mul(sign_factor, mag);
    }
    if ctx.trigsign
        && let Some(pos) = is_leading_negative(arg)
    {
        return simp_with_ctx(&Expr::neg(Expr::sinh(pos)), ctx);
    }
    if ctx.triginverses != TrigInversesMode::False
        && let Expr::Call(name, args) = arg
        && args.len() == 1
    {
        let u = &args[0];
        match name.as_str() {
            "asinh" => return u.clone(),
            "acosh" => {
                return simp_with_ctx(
                    &Expr::mul(
                        Expr::sqrt(Expr::sub(u.clone(), Expr::int(1))),
                        Expr::sqrt(Expr::add(u.clone(), Expr::int(1))),
                    ),
                    ctx,
                );
            }
            "atanh" => {
                return simp_with_ctx(
                    &Expr::div(
                        u.clone(),
                        Expr::mul(
                            Expr::sqrt(Expr::sub(Expr::int(1), u.clone())),
                            Expr::sqrt(Expr::add(u.clone(), Expr::int(1))),
                        ),
                    ),
                    ctx,
                );
            }
            _ => {}
        }
    }
    Expr::sinh(arg.clone())
}

/// Canonical simplification of `cosh(arg)`.
pub fn simp_cosh(arg: &Expr, ctx: &SimpContext) -> Expr {
    if is_zero_const(arg) {
        return Expr::int(1);
    }
    if ctx.iargs {
        #[cfg(feature = "complex")]
        if let Some(u) = strip_i_factor(arg) {
            return simp_cos(&u, ctx);
        }
    }
    if ctx.halfangles
        && let Some(u) = as_half_arg(arg)
    {
        return Expr::sqrt(Expr::div(
            Expr::add(Expr::cosh(u), Expr::int(1)),
            Expr::int(2),
        ));
    }
    if ctx.trigsign
        && let Some(pos) = is_leading_negative(arg)
    {
        return simp_cosh(&pos, ctx);
    }
    if ctx.triginverses != TrigInversesMode::False
        && let Expr::Call(name, args) = arg
        && args.len() == 1
    {
        let u = &args[0];
        match name.as_str() {
            "acosh" => return u.clone(),
            "asinh" => {
                return simp_with_ctx(
                    &Expr::sqrt(Expr::add(Expr::pow(u.clone(), Expr::int(2)), Expr::int(1))),
                    ctx,
                );
            }
            "atanh" => {
                return simp_with_ctx(
                    &Expr::div(
                        Expr::int(1),
                        Expr::mul(
                            Expr::sqrt(Expr::sub(Expr::int(1), u.clone())),
                            Expr::sqrt(Expr::add(u.clone(), Expr::int(1))),
                        ),
                    ),
                    ctx,
                );
            }
            _ => {}
        }
    }
    Expr::cosh(arg.clone())
}

/// Canonical simplification of `tanh(arg)`.
pub fn simp_tanh(arg: &Expr, ctx: &SimpContext) -> Expr {
    if is_zero_const(arg) {
        return Expr::int(0);
    }
    if ctx.iargs {
        #[cfg(feature = "complex")]
        if let Some(u) = strip_i_factor(arg) {
            return simp_with_ctx(&Expr::mul(Expr::i(), simp_tan(&u, ctx)), ctx);
        }
    }
    if ctx.halfangles
        && let Some(u) = as_half_arg(arg)
    {
        return Expr::div(
            Expr::sub(Expr::cosh(u.clone()), Expr::int(1)),
            Expr::sinh(u),
        );
    }
    if ctx.trigsign
        && let Some(pos) = is_leading_negative(arg)
    {
        return simp_with_ctx(&Expr::neg(Expr::tanh(pos)), ctx);
    }
    if ctx.triginverses != TrigInversesMode::False
        && let Expr::Call(name, args) = arg
        && args.len() == 1
    {
        let u = &args[0];
        match name.as_str() {
            "atanh" => return u.clone(),
            "asinh" => {
                return simp_with_ctx(
                    &Expr::div(
                        u.clone(),
                        Expr::sqrt(Expr::add(Expr::pow(u.clone(), Expr::int(2)), Expr::int(1))),
                    ),
                    ctx,
                );
            }
            "acosh" => {
                return simp_with_ctx(
                    &Expr::div(
                        Expr::mul(
                            Expr::sqrt(Expr::sub(u.clone(), Expr::int(1))),
                            Expr::sqrt(Expr::add(u.clone(), Expr::int(1))),
                        ),
                        u.clone(),
                    ),
                    ctx,
                );
            }
            _ => {}
        }
    }
    Expr::tanh(arg.clone())
}

/// Canonical simplification of `asin(arg)`.
pub fn simp_asin(arg: &Expr, ctx: &SimpContext) -> Expr {
    if is_zero_const(arg) {
        return Expr::int(0);
    }
    if as_const_rat(arg) == Some(BigRational::one()) {
        return Expr::div(Expr::pi(), Expr::int(2));
    }
    if as_const_rat(arg) == Some(Rat::from_int(-1)) {
        return Expr::neg(Expr::div(Expr::pi(), Expr::int(2)));
    }
    if ctx.logarc {
        return logarc_asin(arg);
    }
    if ctx.trigsign
        && let Some(pos) = is_leading_negative(arg)
    {
        return simp_with_ctx(&Expr::neg(Expr::asin(pos)), ctx);
    }
    if ctx.triginverses == TrigInversesMode::All
        && let Expr::Sin(x) = arg
    {
        return x.as_ref().clone();
    }
    Expr::asin(arg.clone())
}

/// Canonical simplification of `acos(arg)`.
pub fn simp_acos(arg: &Expr, ctx: &SimpContext) -> Expr {
    if is_zero_const(arg) {
        return Expr::div(Expr::pi(), Expr::int(2));
    }
    if as_const_rat(arg) == Some(BigRational::one()) {
        return Expr::int(0);
    }
    if as_const_rat(arg) == Some(Rat::from_int(-1)) {
        return Expr::pi();
    }
    if ctx.logarc {
        return Expr::sub(Expr::div(Expr::pi(), Expr::int(2)), logarc_asin(arg));
    }
    if ctx.triginverses == TrigInversesMode::All
        && let Expr::Cos(x) = arg
    {
        return x.as_ref().clone();
    }
    #[cfg(feature = "assume")]
    if ctx.triginverses != TrigInversesMode::False
        && let Expr::Cos(x) = arg
        && let Some(a) = ctx.assumptions
        && a.is(
            x,
            crate::assume::Comparison::GreaterThanOrEqual,
            &Expr::int(0),
        ) == crate::assume::PredicateResult::True
        && a.is(x, crate::assume::Comparison::LessThanOrEqual, &Expr::pi())
            == crate::assume::PredicateResult::True
    {
        return x.as_ref().clone();
    }
    Expr::acos(arg.clone())
}

/// Canonical simplification of `atan(arg)`.
pub fn simp_atan(arg: &Expr, ctx: &SimpContext) -> Expr {
    if is_zero_const(arg) {
        return Expr::int(0);
    }
    if let Expr::Var(s) = arg {
        if s == "inf" {
            return Expr::div(Expr::pi(), Expr::int(2));
        }
        if s == "minf" {
            return Expr::neg(Expr::div(Expr::pi(), Expr::int(2)));
        }
    }
    if ctx.triginverses == TrigInversesMode::All
        && let Expr::Div(num, den) = arg
        && let (Expr::Sin(a), Expr::Cos(b)) = (num.as_ref(), den.as_ref())
        && a == b
    {
        return a.as_ref().clone();
    }
    if ctx.iargs {
        #[cfg(feature = "complex")]
        if let Some(u) = strip_i_factor(arg) {
            return simp_with_ctx(
                &Expr::mul(
                    Expr::mul(Expr::frac(1, 2), Expr::i()),
                    Expr::ln(Expr::div(
                        Expr::add(Expr::int(1), u.clone()),
                        Expr::sub(Expr::int(1), u),
                    )),
                ),
                ctx,
            );
        }
    }
    if as_const_rat(arg) == Some(BigRational::one()) {
        return Expr::div(Expr::pi(), Expr::int(4));
    }
    if as_const_rat(arg) == Some(Rat::from_int(-1)) {
        return Expr::neg(Expr::div(Expr::pi(), Expr::int(4)));
    }
    // atan(sqrt(3)) = %pi/3, atan(1/sqrt(3)) = %pi/6
    if let Expr::Sqrt(inner) = arg
        && as_const_rat(inner) == Some(Rat::from_int(3))
    {
        return Expr::div(Expr::pi(), Expr::int(3));
    }
    if let Expr::Div(num, den) = arg
        && as_const_rat(num) == Some(BigRational::one())
        && let Expr::Sqrt(inner) = den.as_ref()
        && as_const_rat(inner) == Some(Rat::from_int(3))
    {
        return Expr::div(Expr::pi(), Expr::int(6));
    }
    if ctx.logarc {
        return logarc_atan(arg);
    }
    if ctx.trigsign
        && let Some(pos) = is_leading_negative(arg)
    {
        return simp_with_ctx(&Expr::neg(Expr::atan(pos)), ctx);
    }
    if ctx.triginverses == TrigInversesMode::All
        && let Expr::Tan(x) = arg
    {
        return x.as_ref().clone();
    }
    Expr::atan(arg.clone())
}

/// Convert reciprocal trig/hyperbolic names to their canonical `Expr` equivalents.
pub fn expand_reciprocal_trig(name: &str, arg: &Expr, ctx: &SimpContext) -> Option<Expr> {
    let one = Expr::int(1);
    let out = match name {
        "sec" => Expr::div(one, simp_cos(arg, ctx)),
        "csc" => Expr::div(one, simp_sin(arg, ctx)),
        "cot" => Expr::div(simp_cos(arg, ctx), simp_sin(arg, ctx)),
        "sech" => Expr::div(one, simp_cosh(arg, ctx)),
        "csch" => Expr::div(one, simp_sinh(arg, ctx)),
        "coth" => Expr::div(simp_cosh(arg, ctx), simp_sinh(arg, ctx)),
        "asec" => simp_acos(&Expr::div(one, arg.clone()), ctx),
        "acsc" => simp_asin(&Expr::div(one, arg.clone()), ctx),
        "acot" => {
            if is_zero_const(arg) {
                Expr::div(Expr::pi(), Expr::int(2))
            } else {
                simp_atan(&Expr::div(one, arg.clone()), ctx)
            }
        }
        "asech" => {
            let inv = Expr::div(one, arg.clone());
            Expr::ln(Expr::add(
                inv.clone(),
                Expr::sqrt(Expr::sub(Expr::pow(inv, Expr::int(2)), Expr::int(1))),
            ))
        }
        "acsch" => {
            let inv = Expr::div(one, arg.clone());
            Expr::ln(Expr::add(
                inv.clone(),
                Expr::sqrt(Expr::add(Expr::pow(inv, Expr::int(2)), Expr::int(1))),
            ))
        }
        "acoth" => Expr::mul(
            Expr::frac(1, 2),
            Expr::ln(Expr::div(
                Expr::add(arg.clone(), Expr::int(1)),
                Expr::sub(arg.clone(), Expr::int(1)),
            )),
        ),
        _ => return None,
    };
    Some(simp_with_ctx(&out, ctx))
}

fn logarc_asin(x: &Expr) -> Expr {
    #[cfg(feature = "complex")]
    let i = Expr::i();
    #[cfg(not(feature = "complex"))]
    let i = Expr::var("%i");

    Expr::mul(
        Expr::neg(i.clone()),
        Expr::ln(Expr::add(
            Expr::mul(i, x.clone()),
            Expr::sqrt(Expr::sub(Expr::int(1), Expr::pow(x.clone(), Expr::int(2)))),
        )),
    )
}

fn logarc_atan(x: &Expr) -> Expr {
    #[cfg(feature = "complex")]
    let i = Expr::i();
    #[cfg(not(feature = "complex"))]
    let i = Expr::var("%i");

    Expr::mul(
        Expr::div(i.clone(), Expr::int(2)),
        Expr::ln(Expr::div(
            Expr::add(Expr::int(1), Expr::mul(i.clone(), x.clone())),
            Expr::sub(Expr::int(1), Expr::mul(i, x.clone())),
        )),
    )
}

/// Apply `logarc` recursively across an expression (`src/logarc.lisp`).
pub fn logarc(expr: &Expr) -> Expr {
    let ctx = SimpContext {
        logarc: true,
        ..SimpContext::default()
    };
    simp_with_ctx(expr, &ctx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piargs_and_halfangles() {
        let ctx = SimpContext::default();
        assert_eq!(simp_sin(&Expr::int(0), &ctx), Expr::int(0));
        assert_eq!(simp_cos(&Expr::int(0), &ctx), Expr::int(1));
        assert_eq!(
            simp_sin(&Expr::div(Expr::pi(), Expr::int(2)), &ctx),
            Expr::int(1)
        );
        assert_eq!(simp_cos(&Expr::pi(), &ctx), Expr::int(-1));
        assert_eq!(
            simp_tan(&Expr::div(Expr::pi(), Expr::int(4)), &ctx),
            Expr::int(1)
        );

        let ha_ctx = SimpContext {
            halfangles: true,
            ..SimpContext::default()
        };
        // cos((%pi + %i*y)/2) has negative sign factor in Maxima halfangle.lisp
        #[cfg(feature = "complex")]
        {
            let u = Expr::add(Expr::pi(), Expr::mul(Expr::i(), Expr::var("y")));
            let s = simp_cos(&Expr::div(u, Expr::int(2)), &ha_ctx);
            assert!(matches!(s, Expr::Neg(_)));
        }
        let _ = ha_ctx;
    }
}
