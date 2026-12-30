//! Canonical simplification for powers, roots, logs, `abs`, `signum`, `atan2`,
//! `floor`, `ceiling`, `round`, `truncate`, `mod`, `min`, and `max`.
//!
//! References:
//! - `References/maxima-5.50.0/src/simp.lisp` (`simpexpt`, `simpabs`, `simpsignum`, `simpln`)
//! - `References/maxima-5.50.0/src/comm2.lisp` (`atan2`)
//! - `References/maxima-5.50.0/src/nummod.lisp` (`floor`, `ceiling`, `round`, `truncate`, `mod`)
//! - `References/maxima-5.50.0/src/maxmin.lisp` (`min`, `max`)

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::expr::Expr;
use crate::rational::Rat;
use crate::simp::great::{as_const_rat, cmp_great, is_zero_const};
use crate::simp::{DomainMode, LogExpandMode, RadExpandMode, SimpContext, simp_with_ctx};

/// Integer exponent helper: compute exact rational `r^n` for small integer `n`.
pub fn rat_pow_i64(r: &BigRational, n: i64) -> Option<BigRational> {
    if n == 0 {
        return if r.is_zero() {
            None // 0^0 is undefined (ADR-0013)
        } else {
            Some(BigRational::one())
        };
    }
    if n < 0 && r.is_zero() {
        return None; // 0^(-k) is undefined (ADR-0013)
    }
    let exp = n.checked_abs()?.to_u32()?;
    if exp > 1000 {
        return None;
    }
    let pos = r.pow(exp as i32);
    if n < 0 { Some(pos.recip()) } else { Some(pos) }
}

/// Extract the largest square factor of a positive integer `n <= 10^12`:
/// returns `(out, inside)` such that `n = out^2 * inside` and `inside` is square-free.
fn extract_square_factor(n: &BigInt) -> (BigInt, BigInt) {
    let one = BigInt::one();
    let Some(mut rem) = n.to_u64() else {
        let s = n.sqrt();
        if &s * &s == *n {
            return (s, one);
        }
        return (one, n.clone());
    };
    if rem <= 1 {
        return (BigInt::from(rem), one);
    }
    let mut out: u64 = 1;
    let mut inside: u64 = 1;
    let mut p: u64 = 2;
    while p * p <= rem && p <= 1_000_000 {
        if rem.is_multiple_of(p) {
            let mut cnt = 0u32;
            while rem.is_multiple_of(p) {
                rem /= p;
                cnt += 1;
            }
            out *= p.pow(cnt / 2);
            if cnt % 2 == 1 {
                inside *= p;
            }
        }
        p = if p == 2 { 3 } else { p + 2 };
    }
    inside *= rem;
    (BigInt::from(out), BigInt::from(inside))
}

/// Canonical simplification of `sqrt(arg)`.
pub fn simp_sqrt(arg: &Expr, ctx: &SimpContext) -> Expr {
    if is_zero_const(arg) {
        return Expr::int(0);
    }
    if let Some(r) = as_const_rat(arg) {
        if r.is_one() {
            return Expr::int(1);
        }
        if r == Rat::from_int(-1) {
            #[cfg(feature = "complex")]
            return Expr::i();
            #[cfg(not(feature = "complex"))]
            return Expr::sqrt(Expr::int(-1));
        }
        if r.is_negative() {
            #[cfg(feature = "complex")]
            {
                let pos = simp_sqrt(&Expr::Const(-r), ctx);
                return simp_with_ctx(&Expr::mul(Expr::i(), pos), ctx);
            }
            #[cfg(not(feature = "complex"))]
            {
                return Expr::sqrt(Expr::Const(r));
            }
        }
        // Positive rational: extract square factors from numerator and denominator.
        let (no, ni) = extract_square_factor(r.numer());
        let (do_, di) = extract_square_factor(r.denom());
        if no == BigInt::one() && do_ == BigInt::one() && di == BigInt::one() {
            return Expr::sqrt(Expr::Const(r));
        }
        let coeff = BigRational::new(no, do_);
        let rem = BigRational::new(ni, di);
        if rem.is_one() {
            return Expr::Const(coeff);
        }
        if coeff.is_one() {
            return Expr::sqrt(Expr::Const(rem));
        }
        return Expr::mul(Expr::Const(coeff), Expr::sqrt(Expr::Const(rem)));
    }

    // sqrt(x^2) -> abs(x) when radexpand == True && domain == Real, x if radexpand == All.
    if let Expr::Pow(b, e) = arg
        && as_const_rat(e) == Some(Rat::from_int(2))
    {
        if ctx.radexpand == RadExpandMode::All {
            return b.as_ref().clone();
        }
        if ctx.radexpand == RadExpandMode::True && ctx.domain == DomainMode::Real {
            return simp_abs(b, ctx);
        }
        if is_known_nonneg(b, ctx) {
            return b.as_ref().clone();
        }
    }

    // sqrt(a * b): pull out positive real factors when radexpand != False.
    if let Expr::Mul(a, b) = arg
        && ctx.radexpand != RadExpandMode::False
    {
        if is_known_pos(a, ctx) {
            return simp_with_ctx(&Expr::mul(simp_sqrt(a, ctx), simp_sqrt(b, ctx)), ctx);
        }
        if is_known_pos(b, ctx) {
            return simp_with_ctx(&Expr::mul(simp_sqrt(b, ctx), simp_sqrt(a, ctx)), ctx);
        }
    }

    // sqrt(sqrt(x)) -> x^(1/4)
    if let Expr::Sqrt(inner) = arg {
        return Expr::pow(inner.as_ref().clone(), Expr::frac(1, 4));
    }

    // sqrt(%e^x) -> %e^(x/2) in real domain / radexpand: all
    if let Expr::Exp(x) = arg
        && (ctx.domain == DomainMode::Real || ctx.radexpand == RadExpandMode::All)
    {
        return Expr::exp(simp_with_ctx(
            &Expr::div(x.as_ref().clone(), Expr::int(2)),
            ctx,
        ));
    }

    Expr::sqrt(arg.clone())
}

/// Canonical simplification of `base ^ exp` (`simpexpt`).
pub fn simp_pow(base: &Expr, exp: &Expr, ctx: &SimpContext) -> Expr {
    if crate::cancel::is_cancelled() {
        return Expr::pow(base.clone(), exp.clone());
    }
    // Singularity soundness (ADR-0013): never fold 0^0 or 0^(-k).
    if is_zero_const(base) {
        if let Some(er) = as_const_rat(exp)
            && er.is_positive()
        {
            return Expr::int(0);
        }
        return Expr::pow(base.clone(), exp.clone());
    }
    if is_zero_const(exp) {
        return Expr::int(1);
    }
    if as_const_rat(exp) == Some(BigRational::one()) {
        return base.clone();
    }
    if as_const_rat(base) == Some(BigRational::one()) {
        return Expr::int(1);
    }
    if as_const_rat(exp) == Some(Rat::from_pair(1, 2)) {
        return simp_sqrt(base, ctx);
    }
    if matches!(base, Expr::E) {
        return Expr::exp(exp.clone());
    }
    // Powers of %i: %i^n cyclic mod 4
    #[cfg(feature = "complex")]
    if matches!(base, Expr::I)
        && let Some(er) = as_const_rat(exp)
        && er.is_integer()
        && let Some(n) = er.numer().to_i64()
    {
        return match n.rem_euclid(4) {
            0 => Expr::int(1),
            1 => Expr::i(),
            2 => Expr::int(-1),
            _ => Expr::neg(Expr::i()),
        };
    }
    // Exact rational base ^ exact integer exponent.
    if let (Some(br), Some(er)) = (as_const_rat(base), as_const_rat(exp)) {
        if er.is_integer()
            && let Some(n) = er.numer().to_i64()
            && let Some(res) = rat_pow_i64(&br, n)
        {
            return Expr::Const(res);
        }
        // Negative exact base ^ (1/2) already handled; rational^frac exact root check:
        if br.is_positive()
            && !er.is_integer()
            && er.denom() == &BigInt::from(2)
            && let Some(num) = er.numer().to_i64()
        {
            let sq = simp_sqrt(base, ctx);
            if let Some(sr) = as_const_rat(&sq)
                && let Some(res) = rat_pow_i64(&sr, num)
            {
                return Expr::Const(res);
            }
        }
    }
    // (-1)^(2*k) -> 1 for integer k or `2 * floor(...)`, and (-1)^(even/odd) via assumptions.
    if as_const_rat(base) == Some(Rat::from_int(-1)) {
        let factors = crate::simp::flatten_mul(exp);
        if factors.iter().any(|f| {
            as_const_rat(f)
                .is_some_and(|r| r.is_integer() && (r.numer() % BigInt::from(2)).is_zero())
        }) {
            return Expr::int(1);
        }
        #[cfg(feature = "assume")]
        if let Some(a) = ctx.assumptions {
            let mut is_even_exp = false;
            let mut is_odd_exp = false;
            if matches!(
                a.has_property(exp, crate::assume::PropertyKind::Even),
                crate::assume::PredicateResult::True
            ) {
                is_even_exp = true;
            } else if matches!(
                a.has_property(exp, crate::assume::PropertyKind::Odd),
                crate::assume::PredicateResult::True
            ) {
                is_odd_exp = true;
            } else {
                let terms = crate::simp::flatten_add(exp);
                if terms.len() > 1 {
                    let mut parity = 0i8;
                    let mut all_known = true;
                    for t in &terms {
                        if let Some(r) = as_const_rat(t)
                            && r.is_integer()
                        {
                            if !(r.numer() % BigInt::from(2)).is_zero() {
                                parity ^= 1;
                            }
                        } else if matches!(
                            a.has_property(t, crate::assume::PropertyKind::Even),
                            crate::assume::PredicateResult::True
                        ) {
                            // +0
                        } else if matches!(
                            a.has_property(t, crate::assume::PropertyKind::Odd),
                            crate::assume::PredicateResult::True
                        ) {
                            parity ^= 1;
                        } else {
                            all_known = false;
                            break;
                        }
                    }
                    if all_known {
                        if parity == 0 {
                            is_even_exp = true;
                        } else {
                            is_odd_exp = true;
                        }
                    }
                }
            }
            if is_even_exp {
                return Expr::int(1);
            }
            if is_odd_exp {
                return Expr::int(-1);
            }
        }
    }
    // Distribute exact square over half-angle `((-1)^floor(...) * sqrt(...)) / sqrt(2)` forms.
    fn has_floor_pow(e: &Expr) -> bool {
        match e {
            Expr::Call(n, _) => n == "floor",
            Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
                has_floor_pow(a) || has_floor_pow(b)
            }
            Expr::Neg(a) => has_floor_pow(a),
            _ => false,
        }
    }
    if has_floor_pow(base)
        && let Some(er) = as_const_rat(exp)
        && er.is_integer()
        && er.numer().to_i64() == Some(2)
    {
        if let Expr::Mul(a, b) = base {
            return simp_with_ctx(
                &Expr::mul(simp_pow(a, exp, ctx), simp_pow(b, exp, ctx)),
                ctx,
            );
        }
        if let Expr::Div(a, b) = base
            && !is_zero_const(b)
        {
            return simp_with_ctx(
                &Expr::div(simp_pow(a, exp, ctx), simp_pow(b, exp, ctx)),
                ctx,
            );
        }
    }
    // (a^m)^n -> a^(m*n) when m or n is integer, or radexpand: all
    if let Expr::Pow(inner_b, inner_e) = base {
        let can_combine = ctx.radexpand == RadExpandMode::All
            || as_const_rat(exp).is_some_and(|e| e.is_integer())
            || (ctx.domain == DomainMode::Real
                && ctx.radexpand == RadExpandMode::True
                && is_known_nonneg(inner_b, ctx));
        if can_combine {
            let new_e = simp_with_ctx(&Expr::mul(inner_e.as_ref().clone(), exp.clone()), ctx);
            return simp_pow(inner_b, &new_e, ctx);
        }
    }
    // sqrt(a)^n -> a^(n/2)
    if let Expr::Sqrt(inner_b) = base
        && let Some(er) = as_const_rat(exp)
        && (er.is_integer() || ctx.radexpand == RadExpandMode::All)
    {
        let new_e = Expr::Const(er / BigRational::from_integer(BigInt::from(2)));
        return simp_pow(inner_b, &new_e, ctx);
    }
    // exp(u)^n -> exp(n*u) for exact integer n (always valid, no branch cut)
    if let Expr::Exp(u) = base
        && let Some(er) = as_const_rat(exp)
        && er.is_integer()
    {
        return Expr::exp(simp_with_ctx(
            &Expr::mul(Expr::Const(er), u.as_ref().clone()),
            ctx,
        ));
    }
    // (sqrt(a) * b)^(2k) -> a^k * b^(2k) for exact even integer 2k
    if let Expr::Mul(a, b) = base
        && let Some(er) = as_const_rat(exp)
        && er.is_integer()
        && let Some(n) = er.numer().to_i64()
        && n != 0
        && n % 2 == 0
        && (matches!(a.as_ref(), Expr::Sqrt(_)) || matches!(b.as_ref(), Expr::Sqrt(_)))
    {
        return simp_with_ctx(
            &Expr::mul(simp_pow(a, exp, ctx), simp_pow(b, exp, ctx)),
            ctx,
        );
    }

    Expr::pow(base.clone(), exp.clone())
}

/// Canonical simplification of `log(arg)` (`simpln`).
pub fn simp_ln(arg: &Expr, ctx: &SimpContext) -> Expr {
    // ADR-0013: never fold ln(0).
    if is_zero_const(arg) {
        return Expr::ln(arg.clone());
    }
    if as_const_rat(arg) == Some(BigRational::one()) {
        return Expr::int(0);
    }
    if matches!(arg, Expr::E) {
        return Expr::int(1);
    }
    if let Expr::Exp(x) = arg
        && (ctx.domain == DomainMode::Real || ctx.logexpand == LogExpandMode::All)
    {
        return x.as_ref().clone();
    }
    if let Expr::Pow(b, e) = arg
        && (ctx.logexpand == LogExpandMode::All
            || ctx.logexpand == LogExpandMode::Super
            || (ctx.logexpand == LogExpandMode::True && is_known_pos(b, ctx)))
    {
        return simp_with_ctx(&Expr::mul(e.as_ref().clone(), simp_ln(b, ctx)), ctx);
    }
    if let Expr::Sqrt(b) = arg
        && (ctx.logexpand == LogExpandMode::All
            || ctx.logexpand == LogExpandMode::Super
            || (ctx.logexpand == LogExpandMode::True && is_known_pos(b, ctx)))
    {
        return simp_with_ctx(&Expr::mul(Expr::frac(1, 2), simp_ln(b, ctx)), ctx);
    }
    Expr::ln(arg.clone())
}

/// Canonical simplification of `abs(arg)` (`simpabs`).
pub fn simp_abs(arg: &Expr, ctx: &SimpContext) -> Expr {
    if let Some(r) = as_const_rat(arg) {
        return Expr::Const(r.abs());
    }
    if matches!(arg, Expr::Pi | Expr::E) {
        return arg.clone();
    }
    #[cfg(feature = "complex")]
    if matches!(arg, Expr::I) {
        return Expr::int(1);
    }
    if let Expr::Var(name) = arg {
        match name.as_str() {
            "%pi" | "%e" | "%phi" | "%gamma" | "inf" => return arg.clone(),
            "minf" | "infinity" => return Expr::var("inf"),
            "und" | "ind" => return arg.clone(),
            _ => {}
        }
    }
    // Reflection: abs(-x) -> abs(x)
    if let Expr::Neg(inner) = arg {
        return simp_abs(inner, ctx);
    }
    // abs(abs(x)) -> abs(x)
    if let Expr::Abs(_) = arg {
        return arg.clone();
    }
    // abs(x * y) -> abs(x) * abs(y)
    if let Expr::Mul(a, b) = arg {
        return simp_with_ctx(&Expr::mul(simp_abs(a, ctx), simp_abs(b, ctx)), ctx);
    }
    // abs(x / y) -> abs(x) / abs(y)
    if let Expr::Div(a, b) = arg {
        return simp_with_ctx(&Expr::div(simp_abs(a, ctx), simp_abs(b, ctx)), ctx);
    }
    // abs(x^n) -> abs(x)^n when n is an integer or x is known real
    if let Expr::Pow(b, e) = arg
        && let Some(er) = as_const_rat(e)
        && er.is_integer()
    {
        let abs_b = simp_abs(b, ctx);
        return simp_pow(&abs_b, e, ctx);
    }
    // abs(exp(x)) -> exp(realpart(x)) when complex feature is enabled
    #[cfg(feature = "complex")]
    if let Expr::Exp(x) = arg {
        let re = crate::complex::realpart(x);
        return Expr::exp(simp_with_ctx(&re, ctx));
    }
    // Complex literal norm: abs(a + %i*b) -> sqrt(a^2 + b^2)
    #[cfg(feature = "complex")]
    {
        if let Some((re, im)) = split_const_complex(arg) {
            let norm_sq = &re * &re + &im * &im;
            return simp_sqrt(&Expr::Const(norm_sq), ctx);
        }
    }
    // Assumption-driven simplification.
    #[cfg(feature = "assume")]
    if let Some(a) = ctx.assumptions {
        match crate::assume::csign(arg, Some(a)) {
            crate::assume::Sign::Pos | crate::assume::Sign::NonNeg | crate::assume::Sign::Zero => {
                return arg.clone();
            }
            crate::assume::Sign::Neg | crate::assume::Sign::NonPos => {
                return simp_with_ctx(&Expr::neg(arg.clone()), ctx);
            }
            _ => {}
        }
    }
    Expr::abs(arg.clone())
}

/// Canonical simplification of `signum(arg)`.
/// Returns `Some(expr)` when `signum` simplifies to a known value (`-1`, `0`, `1`).
pub fn simp_signum(arg: &Expr, ctx: &SimpContext) -> Option<Expr> {
    if let Some(r) = as_const_rat(arg) {
        return Some(if r.is_zero() {
            Expr::int(0)
        } else if r.is_positive() {
            Expr::int(1)
        } else {
            Expr::int(-1)
        });
    }
    if matches!(arg, Expr::Pi | Expr::E) {
        return Some(Expr::int(1));
    }
    if let Expr::Var(name) = arg {
        match name.as_str() {
            "%pi" | "%e" | "%phi" | "%gamma" | "inf" | "zeroa" => return Some(Expr::int(1)),
            "minf" | "zerob" => return Some(Expr::int(-1)),
            _ => {}
        }
    }
    if let Expr::Sqrt(inner) = arg
        && simp_signum(inner, ctx) == Some(Expr::int(1))
    {
        return Some(Expr::int(1));
    }
    if let Expr::Exp(inner) = arg {
        #[cfg(feature = "assume")]
        let is_real = ctx.assumptions.is_none_or(|a| {
            !matches!(
                a.csign_mode(inner),
                crate::assume::Sign::Complex | crate::assume::Sign::Imaginary
            )
        });
        #[cfg(not(feature = "assume"))]
        let is_real = true;
        if is_real && !format!("{inner}").contains("%i") {
            return Some(Expr::int(1));
        }
    }
    if arg.variables().is_empty()
        && !format!("{arg}").contains("%i")
        && let Some(v) = arg.eval(&std::collections::HashMap::new())
        && v.is_finite()
        && v != 0.0
    {
        return Some(if v > 0.0 { Expr::int(1) } else { Expr::int(-1) });
    }
    #[cfg(feature = "assume")]
    if let Some(a) = ctx.assumptions {
        match crate::assume::csign(arg, Some(a)) {
            crate::assume::Sign::Pos => return Some(Expr::int(1)),
            crate::assume::Sign::Neg => return Some(Expr::int(-1)),
            crate::assume::Sign::Zero => return Some(Expr::int(0)),
            _ => {}
        }
    }
    let _ = ctx;
    None
}

/// Canonical simplification of `atan2(y, x)` quadrant rules (`rtest_atan2.mac`).
/// Returns `Err("atan2(0, 0) is undefined")` for `(0, 0)`.
pub fn simp_atan2(y: &Expr, x: &Expr, ctx: &SimpContext) -> Result<Expr, &'static str> {
    let ys = simp_with_ctx(y, ctx);
    let xs = simp_with_ctx(x, ctx);

    // Handle infinities and infinitesimals (`zeroa`, `zerob`, `inf`, `minf`).
    let y_sym = if let Expr::Var(s) = &ys {
        Some(s.as_str())
    } else {
        None
    };
    let x_sym = if let Expr::Var(s) = &xs {
        Some(s.as_str())
    } else {
        None
    };
    let y_neg_inf = y_sym == Some("minf")
        || matches!(&ys, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(s) if s == "inf"));
    let x_neg_inf = x_sym == Some("minf")
        || matches!(&xs, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(s) if s == "inf"));
    let y_pos_inf = y_sym == Some("inf");
    let x_pos_inf = x_sym == Some("inf");

    if is_zero_const(&ys) && is_zero_const(&xs) {
        return Err("atan2: atan2(0, 0) is undefined");
    }
    if x_pos_inf && !y_pos_inf && !y_neg_inf {
        return Ok(Expr::int(0));
    }
    if x_neg_inf && !y_pos_inf && !y_neg_inf {
        if y_sym == Some("zerob") || expr_sign(&ys, ctx) < 0 {
            return Ok(Expr::neg(Expr::pi()));
        }
        return Ok(Expr::pi());
    }
    if y_pos_inf && !x_pos_inf && !x_neg_inf {
        return Ok(Expr::div(Expr::pi(), Expr::int(2)));
    }
    if y_neg_inf && !x_pos_inf && !x_neg_inf {
        return Ok(Expr::neg(Expr::div(Expr::pi(), Expr::int(2))));
    }

    // Exact numeric zero/quadrant rules.
    if is_zero_const(&ys) {
        let sx = expr_sign(&xs, ctx);
        if sx > 0 {
            return Ok(Expr::int(0));
        }
        if sx < 0 {
            return Ok(Expr::pi());
        }
    }
    if is_zero_const(&xs) {
        let sy = expr_sign(&ys, ctx);
        if sy > 0 {
            return Ok(Expr::div(Expr::pi(), Expr::int(2)));
        }
        if sy < 0 {
            return Ok(Expr::neg(Expr::div(Expr::pi(), Expr::int(2))));
        }
    }

    // Factor out common positive numeric scale: atan2(k*y, k*x) -> atan2(y, x).
    let split_num = |e: &Expr| -> (BigRational, Expr) {
        match e {
            Expr::Neg(inner) => (-BigRational::one(), inner.as_ref().clone()),
            Expr::Mul(a, b) => {
                if let Some(r) = as_const_rat(a) {
                    (r, b.as_ref().clone())
                } else if let Some(r) = as_const_rat(b) {
                    (r, a.as_ref().clone())
                } else {
                    (BigRational::one(), e.clone())
                }
            }
            _ => (BigRational::one(), e.clone()),
        }
    };
    let (ky, by) = split_num(&ys);
    let (kx, bx) = split_num(&xs);
    let ay = ky.abs();
    let ax = kx.abs();
    if ay == ax && ay > BigRational::one() {
        let ny = if ky.is_negative() {
            Expr::neg(by.clone())
        } else {
            by.clone()
        };
        let nx = if kx.is_negative() {
            Expr::neg(bx.clone())
        } else {
            bx.clone()
        };
        return simp_atan2(&ny, &nx, ctx);
    }
    // With `triginverses: all`, simplify atan2(±sin(u), ±cos(u)) and atan2(±cos(u), ±sin(u)).
    if ctx.triginverses == crate::simp::TrigInversesMode::All {
        let half_pi = Expr::div(Expr::pi(), Expr::int(2));
        match (&by, &bx) {
            (Expr::Sin(a), Expr::Cos(b)) if a == b => {
                let u = a.as_ref().clone();
                let res = match (ky.is_negative(), kx.is_negative()) {
                    (false, false) => u,
                    (false, true) => Expr::sub(Expr::pi(), u),
                    (true, false) => Expr::neg(u),
                    (true, true) => Expr::sub(u, Expr::pi()),
                };
                return Ok(simp_with_ctx(&res, ctx));
            }
            (Expr::Cos(a), Expr::Sin(b)) if a == b => {
                let u = a.as_ref().clone();
                let res = match (ky.is_negative(), kx.is_negative()) {
                    (false, false) => Expr::sub(half_pi, u),
                    (false, true) => Expr::add(half_pi, u),
                    (true, false) => Expr::sub(u, half_pi),
                    (true, true) => Expr::sub(Expr::neg(u), half_pi),
                };
                return Ok(simp_with_ctx(&res, ctx));
            }
            _ => {}
        }
    }

    // Equal magnitudes: atan2(±a, ±a) -> ±π/4, ±3π/4
    if ys == xs {
        let s = expr_sign(&xs, ctx);
        if s > 0 {
            return Ok(Expr::div(Expr::pi(), Expr::int(4)));
        }
        if s < 0 {
            return Ok(Expr::mul(Expr::frac(-3, 4), Expr::pi()));
        }
    }
    if let (Some(ry), Some(rx)) = (as_const_rat(&ys), as_const_rat(&xs))
        && ry == -rx.clone()
    {
        if ry.is_positive() {
            return Ok(Expr::mul(Expr::frac(3, 4), Expr::pi()));
        }
        return Ok(Expr::neg(Expr::div(Expr::pi(), Expr::int(4))));
    }

    // General quadrant reduction when x has known sign.
    let sx = expr_sign(&xs, ctx);
    let sy = expr_sign(&ys, ctx);
    if sx > 0 {
        let q = simp_with_ctx(&Expr::div(ys.clone(), xs.clone()), ctx);
        let at = crate::simp::trig::simp_atan(&q, ctx);
        if !matches!(at, Expr::Atan(_)) {
            return Ok(at);
        }
    } else if sx < 0 {
        let q = simp_with_ctx(&Expr::div(ys.clone(), xs.clone()), ctx);
        let at = crate::simp::trig::simp_atan(&q, ctx);
        if !matches!(at, Expr::Atan(_)) {
            if sy > 0 {
                return Ok(simp_with_ctx(&Expr::add(at, Expr::pi()), ctx));
            }
            if sy < 0 {
                return Ok(simp_with_ctx(&Expr::sub(at, Expr::pi()), ctx));
            }
        }
    }

    Ok(Expr::atan2(ys, xs))
}

/// Exact `floor(r)` for rational constants.
pub fn floor_rat(r: &BigRational) -> BigInt {
    let (q, rem) = num_integer_div_rem(r.numer(), r.denom());
    if rem.is_negative() {
        q - BigInt::one()
    } else {
        q
    }
}

/// Exact `ceiling(r)` for rational constants.
pub fn ceiling_rat(r: &BigRational) -> BigInt {
    let (q, rem) = num_integer_div_rem(r.numer(), r.denom());
    if rem.is_positive() {
        q + BigInt::one()
    } else {
        q
    }
}

/// Exact `truncate(r)` toward zero for rational constants.
pub fn truncate_rat(r: &BigRational) -> BigInt {
    num_integer_div_rem(r.numer(), r.denom()).0
}

/// Exact `round(r)` (round half to even, matching Maxima's `round` in `nummod.lisp`).
pub fn round_rat(r: &BigRational) -> BigInt {
    let f = floor_rat(r);
    let frac = r - BigRational::from_integer(f.clone());
    let half = BigRational::new(BigInt::one(), BigInt::from(2));
    if frac < half {
        f
    } else if frac > half {
        f + BigInt::one()
    } else if (&f % BigInt::from(2)).is_zero() {
        f
    } else {
        f + BigInt::one()
    }
}

/// Exact `mod(x, y) = x - y * floor(x / y)` for rational constants.
pub fn mod_rat(x: &BigRational, y: &BigRational) -> Option<BigRational> {
    if y.is_zero() {
        return None;
    }
    let q = floor_rat(&(x / y));
    Some(x - y * BigRational::from_integer(q))
}

fn num_integer_div_rem(n: &BigInt, d: &BigInt) -> (BigInt, BigInt) {
    (n / d, n % d)
}

/// Canonical ordering key for `min`/`max` constants (`minf < negative < zerob < 0 < zeroa < positive < inf`).
fn ord_const_value(e: &Expr) -> Option<f64> {
    match e {
        Expr::Var(s) => match s.as_str() {
            "minf" => Some(f64::NEG_INFINITY),
            "inf" => Some(f64::INFINITY),
            "zerob" => Some(-1e-300),
            "zeroa" => Some(1e-300),
            "%pi" => Some(std::f64::consts::PI),
            "%e" => Some(std::f64::consts::E),
            "%phi" => Some(0.5 * (1.0 + 5.0f64.sqrt())),
            "%gamma" => Some(0.5772156649015329),
            _ => None,
        },
        Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(s) if s == "inf") => {
            Some(f64::NEG_INFINITY)
        }
        Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(s) if s == "minf") => {
            Some(f64::INFINITY)
        }
        Expr::Const(r) => r.to_f64(),
        Expr::Pi => Some(std::f64::consts::PI),
        Expr::E => Some(std::f64::consts::E),
        _ => None,
    }
}

fn flatten_minmax_args(name: &str, args: &[Expr], out: &mut Vec<Expr>) {
    for a in args {
        if let Expr::Call(n, inner) = a
            && n == name
        {
            flatten_minmax_args(name, inner, out);
        } else {
            out.push(a.clone());
        }
    }
}

fn is_always_nonneg_expr(e: &Expr) -> bool {
    if let Some(r) = as_const_rat(e) {
        return !r.is_negative();
    }
    match e {
        Expr::Abs(_) => true,
        Expr::Pow(_, exp) => as_const_rat(exp).is_some_and(|r| {
            r.is_integer() && (r.numer() % BigInt::from(2)).is_zero() && !r.is_negative()
        }),
        Expr::Mul(a, b) if a == b => true,
        _ => false,
    }
}

fn is_always_nonpos_expr(e: &Expr) -> bool {
    if let Expr::Neg(inner) = e {
        return is_always_nonneg_expr(inner);
    }
    if let Some(r) = as_const_rat(e) {
        return !r.is_positive();
    }
    false
}

/// Canonical `min` of a slice of expressions (exact numeric reduction + inf/zeroa/zerob + flatten + dedup).
pub fn simp_min(args: &[Expr]) -> Option<Expr> {
    if args.is_empty() {
        return None;
    }
    let mut flat = Vec::with_capacity(args.len());
    flatten_minmax_args("min", args, &mut flat);
    let norm_inf = |e: &Expr| -> Option<&'static str> {
        match e {
            Expr::Var(s) if s == "inf" => Some("inf"),
            Expr::Var(s) if s == "minf" => Some("minf"),
            Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(s) if s == "inf") => {
                Some("minf")
            }
            Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(s) if s == "minf") => {
                Some("inf")
            }
            Expr::Add(a, b) | Expr::Sub(a, b) => {
                let sa = matches!(a.as_ref(), Expr::Var(s) if s == "inf");
                let sb = matches!(b.as_ref(), Expr::Var(s) if s == "inf");
                let ma = matches!(a.as_ref(), Expr::Var(s) if s == "minf");
                let mb = matches!(b.as_ref(), Expr::Var(s) if s == "minf");
                if (sa && !mb) || (sb && !ma) {
                    Some("inf")
                } else if (ma && !sb) || (mb && !sa) {
                    Some("minf")
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    let mut best_rat: Option<BigRational> = None;
    let mut best_const: Option<(f64, Expr)> = None;
    let mut syms: Vec<Expr> = Vec::new();
    for a in &flat {
        if let Some(inf_s) = norm_inf(a) {
            if inf_s == "minf" {
                return Some(Expr::var("minf"));
            }
            continue;
        }
        if let Some(r) = as_const_rat(a) {
            best_rat = Some(match best_rat {
                Some(b) => b.min(r),
                None => r,
            });
        } else if let Some(v) = ord_const_value(a) {
            if v == f64::NEG_INFINITY {
                return Some(Expr::var("minf"));
            }
            if v == f64::INFINITY {
                continue;
            }
            best_const = Some(match best_const {
                Some((bv, be)) if bv <= v => (bv, be),
                _ => (v, a.clone()),
            });
        } else if !syms.contains(a) {
            syms.push(a.clone());
        }
    }
    let mut folded: Vec<Expr> = Vec::new();
    let mut skip = vec![false; syms.len()];
    for i in 0..syms.len() {
        if skip[i] {
            continue;
        }
        let neg_i = match &syms[i] {
            Expr::Neg(inner) => (**inner).clone(),
            other => Expr::neg(other.clone()),
        };
        if let Some(j) = (i + 1..syms.len()).find(|&j| !skip[j] && syms[j] == neg_i) {
            skip[j] = true;
            let base = match &syms[i] {
                Expr::Neg(inner) => (**inner).clone(),
                other => other.clone(),
            };
            folded.push(Expr::neg(Expr::abs(base)));
        } else {
            folded.push(syms[i].clone());
        }
    }
    if let Some(ref r) = best_rat
        && !r.is_positive()
    {
        folded.retain(|e| !is_always_nonneg_expr(e));
    }
    let mut combined: Vec<Expr> = folded;
    match (best_rat, best_const) {
        (Some(r), Some((cv, ce))) => {
            if r.to_f64().is_some_and(|rv| rv <= cv) {
                combined.push(Expr::Const(r));
            } else {
                combined.push(ce);
            }
        }
        (Some(r), None) => combined.push(Expr::Const(r)),
        (None, Some((_, ce))) => combined.push(ce),
        (None, None) => {}
    }
    if combined.is_empty() {
        return Some(Expr::var("inf"));
    }
    if combined.len() == 1 {
        return combined.into_iter().next();
    }
    combined.sort_by(cmp_great);
    Some(Expr::Call("min".to_string(), combined))
}

/// Canonical `max` of a slice of expressions (exact numeric reduction + inf/zeroa/zerob + flatten + dedup).
pub fn simp_max(args: &[Expr]) -> Option<Expr> {
    if args.is_empty() {
        return None;
    }
    let mut flat = Vec::with_capacity(args.len());
    flatten_minmax_args("max", args, &mut flat);
    let norm_inf = |e: &Expr| -> Option<&'static str> {
        match e {
            Expr::Var(s) if s == "inf" => Some("inf"),
            Expr::Var(s) if s == "minf" => Some("minf"),
            Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(s) if s == "inf") => {
                Some("minf")
            }
            Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(s) if s == "minf") => {
                Some("inf")
            }
            Expr::Add(a, b) | Expr::Sub(a, b) => {
                let sa = matches!(a.as_ref(), Expr::Var(s) if s == "inf");
                let sb = matches!(b.as_ref(), Expr::Var(s) if s == "inf");
                let ma = matches!(a.as_ref(), Expr::Var(s) if s == "minf");
                let mb = matches!(b.as_ref(), Expr::Var(s) if s == "minf");
                if (sa && !mb) || (sb && !ma) {
                    Some("inf")
                } else if (ma && !sb) || (mb && !sa) {
                    Some("minf")
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    let mut best_rat: Option<BigRational> = None;
    let mut best_const: Option<(f64, Expr)> = None;
    let mut syms: Vec<Expr> = Vec::new();
    for a in &flat {
        if let Some(inf_s) = norm_inf(a) {
            if inf_s == "inf" {
                return Some(Expr::var("inf"));
            }
            continue;
        }
        if let Some(r) = as_const_rat(a) {
            best_rat = Some(match best_rat {
                Some(b) => b.max(r),
                None => r,
            });
        } else if let Some(v) = ord_const_value(a) {
            if v == f64::INFINITY {
                return Some(Expr::var("inf"));
            }
            if v == f64::NEG_INFINITY {
                continue;
            }
            best_const = Some(match best_const {
                Some((bv, be)) if bv >= v => (bv, be),
                _ => (v, a.clone()),
            });
        } else if !syms.contains(a) {
            syms.push(a.clone());
        }
    }
    let mut folded: Vec<Expr> = Vec::new();
    let mut skip = vec![false; syms.len()];
    for i in 0..syms.len() {
        if skip[i] {
            continue;
        }
        let neg_i = match &syms[i] {
            Expr::Neg(inner) => (**inner).clone(),
            other => Expr::neg(other.clone()),
        };
        if let Some(j) = (i + 1..syms.len()).find(|&j| !skip[j] && syms[j] == neg_i) {
            skip[j] = true;
            let base = match &syms[i] {
                Expr::Neg(inner) => (**inner).clone(),
                other => other.clone(),
            };
            folded.push(Expr::abs(base));
        } else {
            folded.push(syms[i].clone());
        }
    }
    if let Some(ref r) = best_rat
        && !r.is_negative()
    {
        folded.retain(|e| !is_always_nonpos_expr(e));
    }
    let mut combined: Vec<Expr> = folded;
    match (best_rat, best_const) {
        (Some(r), Some((cv, ce))) => {
            if r.to_f64().is_some_and(|rv| rv >= cv) {
                combined.push(Expr::Const(r));
            } else {
                combined.push(ce);
            }
        }
        (Some(r), None) => combined.push(Expr::Const(r)),
        (None, Some((_, ce))) => combined.push(ce),
        (None, None) => {}
    }
    if combined.is_empty() {
        return Some(Expr::var("minf"));
    }
    if combined.len() == 1 {
        return combined.into_iter().next();
    }
    combined.sort_by(cmp_great);
    Some(Expr::Call("max".to_string(), combined))
}

/// Return `+1`, `-1`, or `0` (unknown) for the sign of `e`.
pub fn expr_sign(e: &Expr, ctx: &SimpContext) -> i8 {
    if let Some(r) = as_const_rat(e) {
        return if r.is_positive() {
            1
        } else if r.is_negative() {
            -1
        } else {
            0
        };
    }
    if matches!(e, Expr::Pi | Expr::E) {
        return 1;
    }
    #[cfg(feature = "assume")]
    if let Some(a) = ctx.assumptions {
        match crate::assume::csign(e, Some(a)) {
            crate::assume::Sign::Pos => return 1,
            crate::assume::Sign::Neg => return -1,
            _ => {}
        }
    }
    let _ = ctx;
    let env = std::collections::HashMap::new();
    if let Some(v) = e.eval(&env)
        && v.is_finite()
        && v != 0.0
    {
        return if v > 0.0 { 1 } else { -1 };
    }
    0
}

fn is_known_pos(e: &Expr, ctx: &SimpContext) -> bool {
    expr_sign(e, ctx) > 0
}

fn is_known_nonneg(e: &Expr, ctx: &SimpContext) -> bool {
    if is_zero_const(e) {
        return true;
    }
    expr_sign(e, ctx) > 0
}

#[cfg(feature = "complex")]
fn split_const_complex(e: &Expr) -> Option<(BigRational, BigRational)> {
    let mut re = BigRational::zero();
    let mut im = BigRational::zero();
    for term in crate::simp::flatten_add(e) {
        if let Some(r) = as_const_rat(&term) {
            re += r;
        } else if matches!(term, Expr::I) {
            im += BigRational::one();
        } else if let Expr::Neg(inner) = &term
            && matches!(inner.as_ref(), Expr::I)
        {
            im -= BigRational::one();
        } else if let Expr::Mul(a, b) = &term {
            if matches!(b.as_ref(), Expr::I)
                && let Some(r) = as_const_rat(a)
            {
                im += r;
            } else if matches!(a.as_ref(), Expr::I)
                && let Some(r) = as_const_rat(b)
            {
                im += r;
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
    Some((re, im))
}
