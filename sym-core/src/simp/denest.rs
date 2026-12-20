//! Nested square root denesting (`sqrtdenest`).
//!
//! Reference: `References/maxima-5.50.0/src/sqrtdenest.lisp`
//! (Jeffrey & Rich 1999, Theorem 4.12).
//!
//! Given $\sqrt{X + Y}$ with $X > |Y| > 0$, if $D = \sqrt{1 - (Y/X)^2}$ is rational:
//! $$\sqrt{X + Y} = \sqrt{\frac{X(1 + D)}{2}} + \operatorname{sign}(Y)\sqrt{\frac{X(1 - D)}{2}}$$

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::expr::Expr;
use crate::rational::Rat;
use crate::simp::{SimpContext, flatten_add, simp_with_ctx};

/// Compute the exact rational square root if `r >= 0` is a perfect square of rationals.
pub fn exact_rat_sqrt(r: &BigRational) -> Option<BigRational> {
    if r.is_negative() {
        return None;
    }
    if r.is_zero() {
        return Some(BigRational::zero());
    }
    let n = r.numer();
    let d = r.denom();
    let sn = exact_bigint_sqrt(n)?;
    let sd = exact_bigint_sqrt(d)?;
    Some(BigRational::new(sn, sd))
}

fn exact_bigint_sqrt(n: &BigInt) -> Option<BigInt> {
    if n.is_negative() {
        return None;
    }
    let s = n.sqrt();
    if &s * &s == *n { Some(s) } else { None }
}

/// Apply `sqrtdenest` recursively (one pass matching Maxima's `$sqrtdenest`).
pub fn sqrtdenest(expr: &Expr) -> Expr {
    let ctx = SimpContext::default();
    sqrtdenest_inner(expr, &ctx, 0)
}

/// Apply `sqrtdenest` repeatedly until a fixed point (bounded by 8 iterations).
pub fn sqrtdenest_fixed(expr: &Expr) -> Expr {
    let mut cur = expr.clone();
    for _ in 0..8 {
        if crate::cancel::is_cancelled() {
            break;
        }
        let next = sqrtdenest(&cur);
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

fn sqrtdenest_inner(expr: &Expr, ctx: &SimpContext, depth: usize) -> Expr {
    if depth > 64 || crate::cancel::is_cancelled() {
        return expr.clone();
    }
    match expr {
        Expr::Sqrt(a) => {
            let sa = simp_with_ctx(&sqrtdenest_inner(a, ctx, depth + 1), ctx);
            denest_power(&sa, &Rat::from_pair(1, 2), ctx)
        }
        Expr::Pow(a, b) => {
            let sa = simp_with_ctx(&sqrtdenest_inner(a, ctx, depth + 1), ctx);
            let sb = simp_with_ctx(&sqrtdenest_inner(b, ctx, depth + 1), ctx);
            if let Some(exp_rat) = crate::simp::great::as_const_rat(&sb) {
                let den = exp_rat.denom();
                if den % BigInt::from(2) == BigInt::zero() {
                    return denest_power(&sa, &exp_rat, ctx);
                }
            }
            simp_with_ctx(&Expr::pow(sa, sb), ctx)
        }
        Expr::Add(a, b) => simp_with_ctx(
            &Expr::add(
                sqrtdenest_inner(a, ctx, depth + 1),
                sqrtdenest_inner(b, ctx, depth + 1),
            ),
            ctx,
        ),
        Expr::Sub(a, b) => simp_with_ctx(
            &Expr::sub(
                sqrtdenest_inner(a, ctx, depth + 1),
                sqrtdenest_inner(b, ctx, depth + 1),
            ),
            ctx,
        ),
        Expr::Mul(a, b) => simp_with_ctx(
            &Expr::mul(
                sqrtdenest_inner(a, ctx, depth + 1),
                sqrtdenest_inner(b, ctx, depth + 1),
            ),
            ctx,
        ),
        Expr::Div(a, b) => simp_with_ctx(
            &Expr::div(
                sqrtdenest_inner(a, ctx, depth + 1),
                sqrtdenest_inner(b, ctx, depth + 1),
            ),
            ctx,
        ),
        Expr::Neg(a) => simp_with_ctx(&Expr::neg(sqrtdenest_inner(a, ctx, depth + 1)), ctx),
        _ => expr.clone(),
    }
}

/// Evaluate an expression to `f64` for choosing the largest positive term `x` in Theorem 4.12.
fn approx_real(e: &Expr) -> Option<f64> {
    let env = std::collections::HashMap::new();
    let v = e.eval(&env)?;
    if v.is_finite() { Some(v) } else { None }
}

/// Denest `a^exp` where `exp` has even denominator (e.g. `1/2`, `7/4`).
fn denest_power(a: &Expr, exp: &BigRational, ctx: &SimpContext) -> Expr {
    let terms = flatten_add(a);
    if terms.len() >= 2 {
        // Choose `x` as the term with the maximum real value (Maxima's `max(args(a))`).
        let mut best_idx = 0usize;
        let mut best_val = f64::NEG_INFINITY;
        let mut all_real = true;
        for (i, t) in terms.iter().enumerate() {
            if let Some(v) = approx_real(t) {
                if v > best_val {
                    best_val = v;
                    best_idx = i;
                }
            } else {
                all_real = false;
                break;
            }
        }
        if all_real && best_val > 0.0 {
            let x = terms[best_idx].clone();
            let mut y_expr = Expr::int(0);
            for (i, t) in terms.iter().enumerate() {
                if i != best_idx {
                    y_expr = Expr::add(y_expr, t.clone());
                }
            }
            let y = simp_with_ctx(&y_expr, ctx);

            // Compute 1 - (y/x)^2 and try to simplify to an exact rational.
            let disc_raw = Expr::sub(
                Expr::int(1),
                Expr::pow(Expr::div(y.clone(), x.clone()), Expr::int(2)),
            );
            let disc_simp = simp_radical_ratio(&disc_raw, ctx);

            if let Some(disc_rat) = crate::simp::great::as_const_rat(&disc_simp)
                && let Some(d_rat) = exact_rat_sqrt(&disc_rat)
            {
                let y_val = approx_real(&y).unwrap_or(0.0);
                let sign_y = if y_val < 0.0 { -1 } else { 1 };

                let half = BigRational::new(BigInt::one(), BigInt::from(2));
                let t1_in = simp_with_ctx(
                    &Expr::mul(
                        Expr::Const(half.clone()),
                        Expr::mul(x.clone(), Expr::Const(BigRational::one() + &d_rat)),
                    ),
                    ctx,
                );
                let t2_in = simp_with_ctx(
                    &Expr::mul(
                        Expr::Const(half),
                        Expr::mul(x.clone(), Expr::Const(BigRational::one() - &d_rat)),
                    ),
                    ctx,
                );
                let t1 = simp_with_ctx(&Expr::sqrt(t1_in), ctx);
                let t2 = simp_with_ctx(&Expr::sqrt(t2_in), ctx);
                let inner = if sign_y < 0 {
                    Expr::sub(t1, t2)
                } else {
                    Expr::add(t1, t2)
                };
                let two_exp = exp * BigRational::from_integer(BigInt::from(2));
                let result = if two_exp == BigRational::one() {
                    inner
                } else {
                    Expr::pow(inner, Expr::Const(two_exp))
                };
                return simp_with_ctx(&result, ctx);
            }
        }
    }

    // Fallback: could not denest at this level.
    let exp_expr = if *exp == Rat::from_pair(1, 2) {
        return simp_with_ctx(&Expr::sqrt(a.clone()), ctx);
    } else {
        Expr::Const(exp.clone())
    };
    simp_with_ctx(&Expr::pow(a.clone(), exp_expr), ctx)
}

/// Try to simplify `1 - (y/x)^2` to an exact rational when `y` is of the form `k * sqrt(m)`
/// and `x` is a rational or `c * sqrt(n)`.
fn simp_radical_ratio(expr: &Expr, ctx: &SimpContext) -> Expr {
    let s = simp_with_ctx(expr, ctx);
    if crate::simp::great::as_const_rat(&s).is_some() {
        return s;
    }
    // Check `1 - (y/x)^2` by squaring numerator and denominator separately when `y/x` is a product of radicals.
    if let Expr::Sub(lhs, rhs) = expr
        && let Expr::Pow(frac, two) = rhs.as_ref()
        && crate::simp::great::as_const_rat(two) == Some(Rat::from_int(2))
        && let Expr::Div(y, x) = frac.as_ref()
        && let (Some(y2), Some(x2)) = (exact_square_rat(y, ctx), exact_square_rat(x, ctx))
        && !x2.is_zero()
    {
        let _ = lhs;
        return Expr::Const(BigRational::one() - y2 / x2);
    }
    // Try expanding with poly::expand if available.
    #[cfg(feature = "poly")]
    {
        if let Expr::Sub(lhs, rhs) = expr
            && let Expr::Pow(frac, two) = rhs.as_ref()
            && crate::simp::great::as_const_rat(two) == Some(Rat::from_int(2))
            && let Expr::Div(y, x) = frac.as_ref()
        {
            let y2 = simp_with_ctx(
                &crate::poly::expand(&Expr::pow(y.as_ref().clone(), Expr::int(2))),
                ctx,
            );
            let x2 = simp_with_ctx(
                &crate::poly::expand(&Expr::pow(x.as_ref().clone(), Expr::int(2))),
                ctx,
            );
            let q = simp_with_ctx(&Expr::div(y2, x2), ctx);
            let d = simp_with_ctx(&Expr::sub(lhs.as_ref().clone(), q), ctx);
            if crate::simp::great::as_const_rat(&d).is_some() {
                return d;
            }
        }
    }
    s
}

/// If `e` is `c * sqrt(m)` or `c` (rational), return exact rational `e^2`.
fn exact_square_rat(e: &Expr, ctx: &SimpContext) -> Option<BigRational> {
    let s = simp_with_ctx(e, ctx);
    if let Some(r) = crate::simp::great::as_const_rat(&s) {
        return Some(&r * &r);
    }
    match &s {
        Expr::Sqrt(inner) => crate::simp::great::as_const_rat(inner),
        Expr::Pow(base, exp) => {
            let er = crate::simp::great::as_const_rat(exp)?;
            if er == Rat::from_pair(1, 2) {
                return crate::simp::great::as_const_rat(base);
            }
            if let Some(br) = crate::simp::great::as_const_rat(base)
                && er.is_integer()
                && let Some(p) = er.numer().to_i32()
            {
                let b2 = &br * &br;
                return Some(b2.pow(p));
            }
            None
        }
        Expr::Mul(a, b) => Some(exact_square_rat(a, ctx)? * exact_square_rat(b, ctx)?),
        Expr::Div(a, b) => {
            let d = exact_square_rat(b, ctx)?;
            if d.is_zero() {
                return None;
            }
            Some(exact_square_rat(a, ctx)? / d)
        }
        Expr::Neg(a) => exact_square_rat(a, ctx),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Expr;

    #[test]
    fn denests_classic_radicals() {
        // sqrt(3 + 2*sqrt(2)) = sqrt(2) + 1
        let e1 = Expr::sqrt(Expr::add(
            Expr::int(3),
            Expr::mul(Expr::int(2), Expr::sqrt(Expr::int(2))),
        ));
        let d1 = sqrtdenest(&e1);
        let env = std::collections::HashMap::new();
        assert!((d1.eval(&env).unwrap() - (2.0_f64.sqrt() + 1.0)).abs() < 1e-12);
        // Should no longer be a nested sqrt of an addition.
        assert!(!matches!(d1, Expr::Sqrt(ref inner) if matches!(**inner, Expr::Add(_, _))));

        // sqrt(5 + 2*sqrt(6)) = sqrt(3) + sqrt(2)
        let e2 = Expr::sqrt(Expr::add(
            Expr::int(5),
            Expr::mul(Expr::int(2), Expr::sqrt(Expr::int(6))),
        ));
        let d2 = sqrtdenest(&e2);
        assert!((d2.eval(&env).unwrap() - (3.0_f64.sqrt() + 2.0_f64.sqrt())).abs() < 1e-12);
        assert!(!matches!(d2, Expr::Sqrt(ref inner) if matches!(**inner, Expr::Add(_, _))));
    }
}
