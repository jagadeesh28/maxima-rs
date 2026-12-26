//! Closed-form symbolic summation, products, `sumcontract`, and `intosum`.
//!
//! References:
//! - `References/maxima-5.50.0/src/asum.lisp` (`simpsum`, `simpproduct`)
//! - `References/maxima-5.50.0/src/combin.lisp` (`simpsum1`, `sumsum`)
//! - `References/maxima-5.50.0/src/sumcon.lisp` (`$sumcontract`, `$intosum`)

#[cfg(feature = "assume")]
use crate::assume::{Assumptions, Sign};
use crate::expr::Expr;
use crate::rational::BigRational;
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};
use std::collections::HashMap;

fn is_pos_inf(e: &Expr) -> bool {
    matches!(e, Expr::Var(s) if s == "inf")
}

fn is_neg_inf(e: &Expr) -> bool {
    matches!(e, Expr::Var(s) if s == "minf") || matches!(e, Expr::Neg(inner) if is_pos_inf(inner))
}

fn subst_var(e: &Expr, var: &str, replacement: &Expr) -> Expr {
    if let Expr::Var(n) = e
        && n == var
    {
        return replacement.clone();
    }
    match e {
        Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E => e.clone(),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => e.clone(),
        #[cfg(feature = "complex")]
        Expr::I => Expr::I,
        Expr::Neg(a) => Expr::neg(subst_var(a, var, replacement)),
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
        Expr::Atan2(y, x) => Expr::atan2(
            subst_var(y, var, replacement),
            subst_var(x, var, replacement),
        ),
        Expr::Factorial(a) => Expr::factorial(subst_var(a, var, replacement)),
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
        other => other.clone(),
    }
}

fn free_of(e: &Expr, var: &str) -> bool {
    !e.variables().iter().any(|v| v == var)
}

fn make_noun_sum(body: Expr, var: &str, lo: Expr, hi: Expr) -> Expr {
    Expr::Call("sum".to_string(), vec![body, Expr::var(var), lo, hi])
}

fn make_noun_prod(body: Expr, var: &str, lo: Expr, hi: Expr) -> Expr {
    Expr::Call("product".to_string(), vec![body, Expr::var(var), lo, hi])
}

fn as_i64(e: &Expr) -> Option<i64> {
    match e {
        Expr::Const(r) if One::is_one(r.denom()) => r.numer().to_i64(),
        Expr::Neg(a) => as_i64(a).map(|v| -v),
        _ => None,
    }
}

fn is_empty_range(lo: &Expr, hi: &Expr) -> bool {
    if (is_pos_inf(lo) && is_neg_inf(hi))
        || (is_neg_inf(hi) && !is_neg_inf(lo))
        || (is_pos_inf(lo) && !is_pos_inf(hi))
    {
        return true;
    }
    let diff = crate::simp::simp(&Expr::sub(hi.clone(), lo.clone()));
    if let Some(d) = as_i64(&diff) {
        return d < 0;
    }
    false
}

/// Evaluate `sum(body, var, lo, hi)` symbolically (`simpsum: true`).
///
/// Returns `Some(closed_form)` when simplified or partially simplified, or `None` if unchanged.
pub fn simpsum(body: &Expr, var: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    #[cfg(feature = "assume")]
    {
        simpsum_with_assumptions(body, var, lo, hi, None)
    }
    #[cfg(not(feature = "assume"))]
    {
        simpsum_inner(body, var, lo, hi, 0)
    }
}

/// Evaluate `sum(body, var, lo, hi)` symbolically with optional assumptions context.
#[cfg(feature = "assume")]
pub fn simpsum_with_assumptions(
    body: &Expr,
    var: &str,
    lo: &Expr,
    hi: &Expr,
    assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    simpsum_inner(body, var, lo, hi, assumptions, 0)
}

fn simpsum_inner(
    body: &Expr,
    var: &str,
    lo: &Expr,
    hi: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
    depth: usize,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 10 {
        return None;
    }
    let body = crate::simp::simp(body);
    let lo = crate::simp::simp(lo);
    let hi = crate::simp::simp(hi);

    // 1. Zero summand or empty range
    if body.is_zero() || is_empty_range(&lo, &hi) {
        return Some(Expr::int(0));
    }

    // 2. Finite small integer range
    if let (Some(l), Some(h)) = (as_i64(&lo), as_i64(&hi))
        && (h - l) >= 0
        && (h - l) <= 200
    {
        let mut acc = Expr::int(0);
        for i in l..=h {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let term = subst_var(&body, var, &Expr::int(i));
            acc = crate::simp::simp(&Expr::add(acc, term));
        }
        return Some(acc);
    }

    // 3. Constant summand (free of index var)
    if free_of(&body, var) {
        if is_pos_inf(&hi) || is_neg_inf(&lo) {
            let sgn = expr_sign_simple(
                &body,
                #[cfg(feature = "assume")]
                assumptions,
            );
            return if sgn > 0 {
                Some(Expr::var("inf"))
            } else if sgn < 0 {
                Some(Expr::var("minf"))
            } else {
                None
            };
        }
        let count = crate::simp::simp(&Expr::add(Expr::sub(hi, lo), Expr::int(1)));
        return Some(crate::simp::simp(&Expr::mul(count, body)));
    }

    // 4. `sin(%pi * k)` -> 0 (for integer index k)
    if let Expr::Sin(arg) = &body {
        let ratio = crate::simp::simp(&Expr::div((**arg).clone(), Expr::pi()));
        if ratio == Expr::var(var) {
            return Some(Expr::int(0));
        }
    }

    // 5. Negation
    if let Expr::Neg(inner) = &body
        && let Some(r) = simpsum_inner(
            inner,
            var,
            &lo,
            &hi,
            #[cfg(feature = "assume")]
            assumptions,
            depth + 1,
        )
    {
        return Some(crate::simp::simp(&Expr::neg(r)));
    }

    // 6. Nested sum: `sum(sum(body, j, lo1, hi1), k, lo2, hi2)`
    if let Expr::Call(n, args) = &body
        && n == "sum"
        && args.len() == 4
        && let Expr::Var(inner_var) = &args[1]
        && let Some(inner_s) = simpsum_inner(
            &args[0],
            inner_var,
            &args[2],
            &args[3],
            #[cfg(feature = "assume")]
            assumptions,
            depth + 1,
        )
        && inner_s != body
    {
        return simpsum_inner(
            &inner_s,
            var,
            &lo,
            &hi,
            #[cfg(feature = "assume")]
            assumptions,
            depth + 1,
        )
        .or(Some(make_noun_sum(inner_s, var, lo, hi)));
    }

    // 7. Linearity over sums/differences (only commit if at least one term simplifies!)
    let terms = flatten_add(&body);
    if terms.len() > 1 {
        let mut any_changed = false;
        let mut acc = Expr::int(0);
        for t in &terms {
            if let Some(st) = simpsum_single(
                t,
                var,
                &lo,
                &hi,
                #[cfg(feature = "assume")]
                assumptions,
                depth + 1,
            ) {
                any_changed = true;
                acc = Expr::add(acc, st);
            } else {
                acc = Expr::add(acc, make_noun_sum(t.clone(), var, lo.clone(), hi.clone()));
            }
        }
        if any_changed {
            return Some(crate::simp::simp(&acc));
        }
    }

    // 8. Pull out constant factor free of `var`
    let (const_f, var_part) = split_const_factor(&body, var);
    if !const_f.is_one() {
        let inner_opt = simpsum_inner(
            &var_part,
            var,
            &lo,
            &hi,
            #[cfg(feature = "assume")]
            assumptions,
            depth + 1,
        );
        if let Some(inner) = inner_opt {
            return Some(crate::simp::simp(&Expr::mul(const_f, inner)));
        }
        return Some(crate::simp::simp(&Expr::mul(
            const_f,
            make_noun_sum(var_part, var, lo, hi),
        )));
    }

    // 9. Single-term closed forms: polynomial (Faulhaber), geometric, Basel/zeta, telescoping, partial fractions, Gosper
    simpsum_single(
        &body,
        var,
        &lo,
        &hi,
        #[cfg(feature = "assume")]
        assumptions,
        depth,
    )
}

fn simpsum_single(
    body: &Expr,
    var: &str,
    lo: &Expr,
    hi: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
    depth: usize,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 12 {
        return None;
    }
    // Constant term
    if free_of(body, var) {
        if is_pos_inf(hi) || is_neg_inf(lo) {
            let sgn = expr_sign_simple(
                body,
                #[cfg(feature = "assume")]
                assumptions,
            );
            return if sgn > 0 {
                Some(Expr::var("inf"))
            } else if sgn < 0 {
                Some(Expr::var("minf"))
            } else {
                None
            };
        }
        let count = crate::simp::simp(&Expr::add(Expr::sub(hi.clone(), lo.clone()), Expr::int(1)));
        return Some(crate::simp::simp(&Expr::mul(count, body.clone())));
    }
    // Negation
    if let Expr::Neg(inner) = body
        && let Some(r) = simpsum_single(
            inner,
            var,
            lo,
            hi,
            #[cfg(feature = "assume")]
            assumptions,
            depth + 1,
        )
    {
        return Some(crate::simp::simp(&Expr::neg(r)));
    }
    // Pull out constant factor
    let (const_f, var_part) = split_const_factor(body, var);
    if !const_f.is_one() {
        let r = simpsum_single(
            &var_part,
            var,
            lo,
            hi,
            #[cfg(feature = "assume")]
            assumptions,
            depth + 1,
        )?;
        return Some(crate::simp::simp(&Expr::mul(const_f, r)));
    }
    // Polynomial sum via Faulhaber / Bernoulli numbers
    if !is_pos_inf(hi)
        && !is_neg_inf(lo)
        && let Some(faul) = sum_monomial_or_poly(body, var, lo, hi)
    {
        return Some(faul);
    }
    // Geometric sum: `r^(c*k + d)`
    if let Some(geo) = sum_geometric(
        body,
        var,
        lo,
        hi,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(geo);
    }
    // Basel / zeta p-series: `1 / k^p`
    if is_pos_inf(hi)
        && let Some(zeta) = sum_zeta_series(body, var, lo)
    {
        return Some(zeta);
    }
    // Direct telescoping: `f(k + 1) - f(k)` or `f(k) - f(k - 1)` or `f(k) - f(k + 1)`
    if !is_pos_inf(hi)
        && !is_neg_inf(lo)
        && let Some(tel) = sum_telescoping(body, var, lo, hi)
    {
        return Some(tel);
    }
    // Partial fraction telescoping (e.g. `1/(k*(k+1))`, `1/(k*(k+2))`)
    if let Some(pf) = sum_rational_partfrac(body, var, lo, hi) {
        return Some(pf);
    }
    // Gosper's algorithm fallback
    if let Some(g) = super::gosper::nusum(body, var, lo, hi) {
        return Some(g);
    }
    None
}

/// Flatten top-level additions/subtractions into signed terms.
fn flatten_add(e: &Expr) -> Vec<Expr> {
    let mut out = Vec::new();
    fn rec(e: &Expr, neg: bool, out: &mut Vec<Expr>) {
        match e {
            Expr::Add(a, b) => {
                rec(a, neg, out);
                rec(b, neg, out);
            }
            Expr::Sub(a, b) => {
                rec(a, neg, out);
                rec(b, !neg, out);
            }
            Expr::Neg(a) => rec(a, !neg, out),
            other => {
                out.push(if neg {
                    crate::simp::simp(&Expr::neg(other.clone()))
                } else {
                    other.clone()
                });
            }
        }
    }
    rec(e, false, &mut out);
    out
}

/// Split `expr` into `(const_factor, var_part)` where `const_factor` is free of `var`.
fn split_const_factor(e: &Expr, var: &str) -> (Expr, Expr) {
    fn collect_mul(e: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Mul(a, b) => {
                collect_mul(a, out);
                collect_mul(b, out);
            }
            Expr::Div(a, b) => {
                collect_mul(a, out);
                out.push(Expr::pow((**b).clone(), Expr::int(-1)));
            }
            other => out.push(other.clone()),
        }
    }
    let mut factors = Vec::new();
    collect_mul(e, &mut factors);
    let mut const_f = Expr::int(1);
    let mut var_f = Expr::int(1);
    for f in factors {
        if free_of(&f, var) {
            const_f = Expr::mul(const_f, f);
        } else {
            var_f = Expr::mul(var_f, f);
        }
    }
    (crate::simp::simp(&const_f), crate::simp::simp(&var_f))
}

/// Closed-form Faulhaber sum `Σ_{k=1}^{n} k^p` using Bernoulli polynomials (`numth::bernpoly`).
///
/// Uses the convention $B_1 = -1/2$ in `sym-core/src/numth/sequences.rs`:
/// $$\sum_{k=1}^{n} k^p = \frac{B_{p+1}(n+1) - B_{p+1}(1)}{p+1}.$$
fn faulhaber_from_1(n: &Expr, p: u32) -> Expr {
    if p == 0 {
        return n.clone();
    }
    if p == 1 {
        // n*(n+1)/2
        return crate::simp::simp(&Expr::div(
            Expr::mul(n.clone(), Expr::add(n.clone(), Expr::int(1))),
            Expr::int(2),
        ));
    }
    if p == 2 {
        // n*(n+1)*(2*n+1)/6 = (2*n^3 + 3*n^2 + n)/6
        return crate::simp::simp(&Expr::div(
            Expr::add(
                Expr::add(
                    Expr::mul(Expr::int(2), Expr::pow(n.clone(), Expr::int(3))),
                    Expr::mul(Expr::int(3), Expr::pow(n.clone(), Expr::int(2))),
                ),
                n.clone(),
            ),
            Expr::int(6),
        ));
    }
    if p == 3 {
        // n^2 * (n+1)^2 / 4
        return crate::simp::simp(&Expr::div(
            Expr::mul(
                Expr::pow(n.clone(), Expr::int(2)),
                Expr::pow(Expr::add(n.clone(), Expr::int(1)), Expr::int(2)),
            ),
            Expr::int(4),
        ));
    }
    #[cfg(feature = "numth")]
    {
        let np1 = Expr::add(n.clone(), Expr::int(1));
        let b_hi = crate::numth::sequences::bernpoly(&np1, p + 1);
        let b_lo = crate::numth::sequences::bernpoly(&Expr::int(1), p + 1);
        let diff = Expr::sub(b_hi, b_lo);
        crate::simp::simp(&Expr::div(diff, Expr::int((p + 1) as i64)))
    }
    #[cfg(not(feature = "numth"))]
    {
        let _ = n;
        Expr::int(0)
    }
}

fn sum_monomial_or_poly(body: &Expr, var: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    let p_opt = match body {
        Expr::Var(v) if v == var => Some(1_u32),
        Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => as_i64(e)
            .filter(|&k| (0..=20).contains(&k))
            .map(|k| k as u32),
        _ => None,
    };
    if let Some(p) = p_opt {
        let s_hi = faulhaber_from_1(hi, p);
        if lo.is_one() {
            return Some(s_hi);
        }
        if lo.is_zero() {
            return if p == 0 {
                Some(crate::simp::simp(&Expr::add(hi.clone(), Expr::int(1))))
            } else {
                Some(s_hi)
            };
        }
        let lo_m1 = crate::simp::simp(&Expr::sub(lo.clone(), Expr::int(1)));
        let s_lo = faulhaber_from_1(&lo_m1, p);
        return Some(crate::simp::simp(&Expr::sub(s_hi, s_lo)));
    }
    // Check general univariate polynomial in `var`
    #[cfg(feature = "poly")]
    {
        let expanded = crate::poly::expand(body);
        let terms = flatten_add(&expanded);
        if terms.len() > 1 {
            let mut acc = Expr::int(0);
            for t in &terms {
                let (c, vp) = split_const_factor(t, var);
                let st = if free_of(&vp, var) {
                    let count = crate::simp::simp(&Expr::add(
                        Expr::sub(hi.clone(), lo.clone()),
                        Expr::int(1),
                    ));
                    crate::simp::simp(&Expr::mul(count, vp))
                } else {
                    sum_monomial_or_poly(&vp, var, lo, hi)?
                };
                acc = Expr::add(acc, Expr::mul(c, st));
            }
            return Some(crate::simp::simp(&acc));
        }
    }
    None
}

/// Extract linear form `a*var + b` from `expr`.
fn extract_linear(e: &Expr, var: &str) -> Option<(Expr, Expr)> {
    if free_of(e, var) {
        return Some((Expr::int(0), e.clone()));
    }
    match e {
        Expr::Var(v) if v == var => Some((Expr::int(1), Expr::int(0))),
        Expr::Neg(a) => {
            let (c, d) = extract_linear(a, var)?;
            Some((
                crate::simp::simp(&Expr::neg(c)),
                crate::simp::simp(&Expr::neg(d)),
            ))
        }
        Expr::Add(a, b) => {
            let (c1, d1) = extract_linear(a, var)?;
            let (c2, d2) = extract_linear(b, var)?;
            Some((
                crate::simp::simp(&Expr::add(c1, c2)),
                crate::simp::simp(&Expr::add(d1, d2)),
            ))
        }
        Expr::Sub(a, b) => {
            let (c1, d1) = extract_linear(a, var)?;
            let (c2, d2) = extract_linear(b, var)?;
            Some((
                crate::simp::simp(&Expr::sub(c1, c2)),
                crate::simp::simp(&Expr::sub(d1, d2)),
            ))
        }
        Expr::Mul(a, b) if free_of(a, var) => {
            let (c, d) = extract_linear(b, var)?;
            Some((
                crate::simp::simp(&Expr::mul((**a).clone(), c)),
                crate::simp::simp(&Expr::mul((**a).clone(), d)),
            ))
        }
        Expr::Mul(a, b) if free_of(b, var) => {
            let (c, d) = extract_linear(a, var)?;
            Some((
                crate::simp::simp(&Expr::mul((**b).clone(), c)),
                crate::simp::simp(&Expr::mul((**b).clone(), d)),
            ))
        }
        _ => None,
    }
}

fn sum_geometric(
    body: &Expr,
    var: &str,
    lo: &Expr,
    hi: &Expr,
    #[cfg(feature = "assume")] assumptions: Option<&Assumptions>,
) -> Option<Expr> {
    // Match `base^(c*var + d)` or `1 / base^(c*var + d)`
    let (base, c, d) = match body {
        Expr::Pow(b, e) if free_of(b, var) => {
            let (c, d) = extract_linear(e, var)?;
            if c.is_zero() {
                return None;
            }
            ((**b).clone(), c, d)
        }
        Expr::Exp(e) => {
            let (c, d) = extract_linear(e, var)?;
            if c.is_zero() {
                return None;
            }
            (Expr::e(), c, d)
        }
        Expr::Div(num, den) if free_of(num, var) => {
            if let Expr::Pow(b, e) = den.as_ref()
                && free_of(b, var)
            {
                let (c, d) = extract_linear(e, var)?;
                if c.is_zero() || !num.is_one() {
                    return None;
                }
                (
                    (**b).clone(),
                    crate::simp::simp(&Expr::neg(c)),
                    crate::simp::simp(&Expr::neg(d)),
                )
            } else {
                return None;
            }
        }
        _ => return None,
    };

    let r = crate::simp::simp(&Expr::pow(base.clone(), c.clone()));
    let first = crate::simp::simp(&Expr::pow(
        base.clone(),
        Expr::add(Expr::mul(c.clone(), lo.clone()), d.clone()),
    ));
    if is_pos_inf(hi) {
        // Check |r| < 1 numerically or via assumptions
        let empty = HashMap::new();
        let abs_lt_1 = if let Some(rv) = r.eval(&empty) {
            rv.is_finite() && rv.abs() < 1.0
        } else {
            #[cfg(feature = "assume")]
            {
                let ctx = assumptions.cloned().unwrap_or_default();
                ctx.csign(&Expr::sub(Expr::abs(r.clone()), Expr::int(1))) == Sign::Neg
            }
            #[cfg(not(feature = "assume"))]
            {
                false
            }
        };
        if abs_lt_1 {
            return Some(crate::simp::simp(&Expr::div(
                first,
                Expr::sub(Expr::int(1), r),
            )));
        }
        return None;
    }
    if r.is_one() {
        let count = crate::simp::simp(&Expr::add(Expr::sub(hi.clone(), lo.clone()), Expr::int(1)));
        return Some(crate::simp::simp(&Expr::mul(count, first)));
    }
    let count = crate::simp::simp(&Expr::add(Expr::sub(hi.clone(), lo.clone()), Expr::int(1)));
    let num = Expr::mul(first, Expr::sub(Expr::pow(r.clone(), count), Expr::int(1)));
    let den = Expr::sub(r, Expr::int(1));
    Some(crate::simp::simp(&Expr::div(num, den)))
}

fn sum_zeta_series(body: &Expr, var: &str, lo: &Expr) -> Option<Expr> {
    let lo_i = as_i64(lo)?;
    if lo_i < 1 {
        return None;
    }
    let p_i = match body {
        Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
            let k = as_i64(e)?;
            if k <= -2 { (-k) as u32 } else { return None }
        }
        Expr::Div(one, den) if one.is_one() => match den.as_ref() {
            Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
                let k = as_i64(e)?;
                if k >= 2 { k as u32 } else { return None }
            }
            _ => return None,
        },
        _ => return None,
    };
    let zeta_val = match p_i {
        2 => Expr::div(Expr::pow(Expr::pi(), Expr::int(2)), Expr::int(6)),
        4 => Expr::div(Expr::pow(Expr::pi(), Expr::int(4)), Expr::int(90)),
        6 => Expr::div(Expr::pow(Expr::pi(), Expr::int(6)), Expr::int(945)),
        8 => Expr::div(Expr::pow(Expr::pi(), Expr::int(8)), Expr::int(9450)),
        10 => Expr::div(Expr::pow(Expr::pi(), Expr::int(10)), Expr::int(93555)),
        p => Expr::Call("zeta".to_string(), vec![Expr::int(p as i64)]),
    };
    if lo_i == 1 {
        return Some(zeta_val);
    }
    if lo_i > 200 {
        return None;
    }
    let mut head = BigRational::zero();
    for k in 1..lo_i {
        let denom = BigInt::from(k).pow(p_i);
        head += BigRational::new(BigInt::one(), denom);
    }
    Some(crate::simp::simp(&Expr::sub(
        zeta_val,
        Expr::constant(head),
    )))
}

fn sum_telescoping(body: &Expr, var: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    let (a, b) = match body {
        Expr::Sub(p, q) => ((**p).clone(), (**q).clone()),
        Expr::Add(p, q) => {
            if let Expr::Neg(inner) = q.as_ref() {
                ((**p).clone(), (**inner).clone())
            } else if let Expr::Neg(inner) = p.as_ref() {
                ((**q).clone(), (**inner).clone())
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let kp1 = Expr::add(Expr::var(var), Expr::int(1));
    let km1 = Expr::sub(Expr::var(var), Expr::int(1));
    // a = f(k+1), b = f(k) => f(hi+1) - f(lo)
    let b_shift = crate::simp::simp(&subst_var(&b, var, &kp1));
    if crate::simp::simp(&a) == b_shift {
        let f_hi1 = subst_var(&b, var, &Expr::add(hi.clone(), Expr::int(1)));
        let f_lo = subst_var(&b, var, lo);
        return Some(crate::simp::simp(&Expr::sub(f_hi1, f_lo)));
    }
    // b = f(k+1), a = f(k) => f(lo) - f(hi+1)
    let a_shift = crate::simp::simp(&subst_var(&a, var, &kp1));
    if crate::simp::simp(&b) == a_shift {
        let f_lo = subst_var(&a, var, lo);
        let f_hi1 = subst_var(&a, var, &Expr::add(hi.clone(), Expr::int(1)));
        return Some(crate::simp::simp(&Expr::sub(f_lo, f_hi1)));
    }
    // a = f(k), b = f(k-1) => f(hi) - f(lo-1)
    let a_back = crate::simp::simp(&subst_var(&a, var, &km1));
    if crate::simp::simp(&b) == a_back {
        let f_hi = subst_var(&a, var, hi);
        let f_lo1 = subst_var(&a, var, &Expr::sub(lo.clone(), Expr::int(1)));
        return Some(crate::simp::simp(&Expr::sub(f_hi, f_lo1)));
    }
    // b = f(k), a = f(k-1) => f(lo-1) - f(hi)
    let b_back = crate::simp::simp(&subst_var(&b, var, &km1));
    if crate::simp::simp(&a) == b_back {
        let f_lo1 = subst_var(&b, var, &Expr::sub(lo.clone(), Expr::int(1)));
        let f_hi = subst_var(&b, var, hi);
        return Some(crate::simp::simp(&Expr::sub(f_lo1, f_hi)));
    }
    None
}

fn sum_rational_partfrac(
    body: &Expr,
    #[cfg_attr(not(feature = "poly"), allow(unused_variables))] var: &str,
    #[cfg_attr(not(feature = "poly"), allow(unused_variables))] lo: &Expr,
    #[cfg_attr(not(feature = "poly"), allow(unused_variables))] hi: &Expr,
) -> Option<Expr> {
    if !matches!(body, Expr::Div(_, _)) {
        return None;
    }
    #[cfg(feature = "poly")]
    {
        let pf = crate::poly::partfrac(body, var).ok()?;
        if pf == *body {
            return None;
        }
        if !is_pos_inf(hi)
            && !is_neg_inf(lo)
            && let Some(tel) = sum_telescoping(&pf, var, lo, hi)
        {
            return Some(tel);
        }
        // Handle `c / (k + a) - c / (k + b)` with positive integer `b - a = d`
        let terms = flatten_add(&pf);
        if terms.len() == 2 {
            let parse_pole = |t: &Expr| -> Option<(Expr, Expr)> {
                let (c, vp) = split_const_factor(t, var);
                match vp {
                    Expr::Pow(b, e) if matches!(e.as_ref(), Expr::Const(r) if *r == crate::rational::Rat::from_int(-1)) =>
                    {
                        let (a1, a0) = extract_linear(&b, var)?;
                        if a1.is_one() { Some((c, a0)) } else { None }
                    }
                    _ => None,
                }
            };
            if let (Some((c1, a1)), Some((c2, a2))) = (parse_pole(&terms[0]), parse_pole(&terms[1]))
                && crate::simp::simp(&Expr::add(c1.clone(), c2)).is_zero()
            {
                let diff = crate::simp::simp(&Expr::sub(a2.clone(), a1.clone()));
                if let Some(d) = as_i64(&diff)
                    && d > 0
                    && d <= 10
                {
                    // sum_{k=lo}^{hi} (1/(k+a1) - 1/(k+a1+d))
                    let mut head = Expr::int(0);
                    for j in 0..d {
                        let term = Expr::div(
                            Expr::int(1),
                            Expr::add(Expr::add(lo.clone(), a1.clone()), Expr::int(j)),
                        );
                        head = Expr::add(head, term);
                    }
                    if is_pos_inf(hi) {
                        return Some(crate::simp::simp(&Expr::mul(c1, head)));
                    }
                    let mut tail = Expr::int(0);
                    for j in 1..=d {
                        let term = Expr::div(
                            Expr::int(1),
                            Expr::add(Expr::add(hi.clone(), a1.clone()), Expr::int(j)),
                        );
                        tail = Expr::add(tail, term);
                    }
                    return Some(crate::simp::simp(&Expr::mul(c1, Expr::sub(head, tail))));
                }
            }
        }
    }
    None
}

/// Evaluate `product(body, var, lo, hi)` symbolically (`simpproduct: true`).
pub fn simpproduct(body: &Expr, var: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    let body = crate::simp::simp(body);
    let lo = crate::simp::simp(lo);
    let hi = crate::simp::simp(hi);

    if body.is_one() || is_empty_range(&lo, &hi) {
        return Some(Expr::int(1));
    }
    // Finite small integer range
    if let (Some(l), Some(h)) = (as_i64(&lo), as_i64(&hi))
        && (h - l) >= 0
        && (h - l) <= 100
    {
        let mut acc = Expr::int(1);
        for i in l..=h {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let term = subst_var(&body, var, &Expr::int(i));
            acc = crate::simp::simp(&Expr::mul(acc, term));
        }
        return Some(acc);
    }
    // Constant factor free of index
    if free_of(&body, var) {
        if body.is_zero() {
            return Some(Expr::int(0));
        }
        if is_pos_inf(&hi) || is_neg_inf(&lo) {
            let empty = HashMap::new();
            if let Some(v) = body.eval(&empty) {
                if v > 1.0 {
                    return Some(Expr::var("inf"));
                }
                if v > 0.0 && v < 1.0 {
                    return Some(Expr::int(0));
                }
                if (v + 1.0).abs() < 1e-15 {
                    return Some(Expr::var("und"));
                }
                if v < -1.0 {
                    return Some(Expr::var("infinity"));
                }
                if v < 0.0 && v > -1.0 {
                    return Some(Expr::int(0));
                }
            }
            return None;
        }
        let count = crate::simp::simp(&Expr::add(Expr::sub(hi, lo), Expr::int(1)));
        return Some(crate::simp::simp(&Expr::pow(body, count)));
    }
    // `cos(2 * %pi * k)` -> 1
    if let Expr::Cos(arg) = &body {
        let ratio = crate::simp::simp(&Expr::div(
            (**arg).clone(),
            Expr::mul(Expr::int(2), Expr::pi()),
        ));
        if ratio == Expr::var(var) {
            return Some(Expr::int(1));
        }
    }
    // `k` from `lo` to `hi` -> `hi! / (lo - 1)!`
    if let Expr::Var(v) = &body
        && v == var
        && !is_pos_inf(&hi)
        && !is_neg_inf(&lo)
    {
        if lo.is_one() {
            return Some(Expr::factorial(hi));
        }
        let lo_m1 = crate::simp::simp(&Expr::sub(lo, Expr::int(1)));
        return Some(crate::simp::simp(&Expr::div(
            Expr::factorial(hi),
            Expr::factorial(lo_m1),
        )));
    }
    // Telescoping ratio: `f(k + 1) / f(k)` -> `f(hi + 1) / f(lo)`
    if let Expr::Div(num, den) = &body
        && !is_pos_inf(&hi)
        && !is_neg_inf(&lo)
    {
        let kp1 = Expr::add(Expr::var(var), Expr::int(1));
        if crate::simp::simp(&subst_var(den, var, &kp1)) == crate::simp::simp(num) {
            let f_hi1 = subst_var(den, var, &Expr::add(hi, Expr::int(1)));
            let f_lo = subst_var(den, var, &lo);
            return Some(crate::simp::simp(&Expr::div(f_hi1, f_lo)));
        }
        if crate::simp::simp(&subst_var(num, var, &kp1)) == crate::simp::simp(den) {
            let f_lo = subst_var(num, var, &lo);
            let f_hi1 = subst_var(num, var, &Expr::add(hi, Expr::int(1)));
            return Some(crate::simp::simp(&Expr::div(f_lo, f_hi1)));
        }
    }
    // Power: `f(k)^p` -> `(product(f(k)))^p`
    if let Expr::Pow(b, e) = &body
        && free_of(e, var)
        && let Some(inner) = simpproduct(b, var, &lo, &hi)
    {
        return Some(crate::simp::simp(&Expr::pow(inner, (**e).clone())));
    }
    // `a^f(k)` -> `a^(sum(f(k)))`
    if let Expr::Pow(b, e) = &body
        && free_of(b, var)
        && let Some(s) = simpsum(e, var, &lo, &hi)
    {
        return Some(crate::simp::simp(&Expr::pow((**b).clone(), s)));
    }
    // Multiplicative splitting
    if let Expr::Mul(a, b) = &body {
        let pa = simpproduct(a, var, &lo, &hi);
        let pb = simpproduct(b, var, &lo, &hi);
        if pa.is_some() || pb.is_some() {
            let va =
                pa.unwrap_or_else(|| make_noun_prod((**a).clone(), var, lo.clone(), hi.clone()));
            let vb = pb.unwrap_or_else(|| make_noun_prod((**b).clone(), var, lo, hi));
            return Some(crate::simp::simp(&Expr::mul(va, vb)));
        }
    }
    None
}

/// Pull factors free of the summation index inside `sum(...)` (port of `sumcon.lisp` `$intosum`).
pub fn intosum(expr: &Expr) -> Expr {
    match expr {
        Expr::Mul(a, b) => {
            let a = intosum(a);
            let b = intosum(b);
            if let Expr::Call(n, args) = &b
                && n == "sum"
                && args.len() == 4
            {
                return make_noun_sum(
                    crate::simp::simp(&Expr::mul(a, args[0].clone())),
                    &args[1].to_string(),
                    args[2].clone(),
                    args[3].clone(),
                );
            }
            if let Expr::Call(n, args) = &a
                && n == "sum"
                && args.len() == 4
            {
                return make_noun_sum(
                    crate::simp::simp(&Expr::mul(args[0].clone(), b)),
                    &args[1].to_string(),
                    args[2].clone(),
                    args[3].clone(),
                );
            }
            Expr::mul(a, b)
        }
        Expr::Neg(a) => {
            let a = intosum(a);
            if let Expr::Call(ref n, ref args) = a
                && n == "sum"
                && args.len() == 4
            {
                return make_noun_sum(
                    crate::simp::simp(&Expr::neg(args[0].clone())),
                    &args[1].to_string(),
                    args[2].clone(),
                    args[3].clone(),
                );
            }
            Expr::neg(a)
        }
        Expr::Add(a, b) => Expr::add(intosum(a), intosum(b)),
        Expr::Sub(a, b) => Expr::sub(intosum(a), intosum(b)),
        _ => expr.clone(),
    }
}

/// Contract sums with matching (or shifted by small integer) bounds (port of `sumcon.lisp` `$sumcontract`).
pub fn sumcontract(expr: &Expr) -> Expr {
    let e = intosum(expr);
    let terms = flatten_add(&e);
    if terms.len() <= 1 {
        return e;
    }
    let mut groups: Vec<(String, Expr, Expr, Expr)> = Vec::new();
    let mut rest: Vec<Expr> = Vec::new();

    for t in terms {
        if let Expr::Call(n, args) = &t
            && n == "sum"
            && args.len() == 4
            && let Expr::Var(idx) = &args[1]
        {
            let body = args[0].clone();
            let lo = args[2].clone();
            let hi = args[3].clone();
            if let Some(g) = groups.iter_mut().find(|(gi, gl, gh, _)| {
                let d_lo = crate::simp::simp(&Expr::sub(lo.clone(), gl.clone()));
                let d_hi = crate::simp::simp(&Expr::sub(hi.clone(), gh.clone()));
                gi == idx && d_lo.is_zero() && d_hi.is_zero()
            }) {
                g.3 = crate::simp::simp(&Expr::add(g.3.clone(), body));
            } else if let Some(g) = groups.iter_mut().find(|(gi, gl, gh, _)| {
                let d_lo = as_i64(&crate::simp::simp(&Expr::sub(lo.clone(), gl.clone())));
                let d_hi = as_i64(&crate::simp::simp(&Expr::sub(hi.clone(), gh.clone())));
                gi == idx && d_lo == Some(0) && matches!(d_hi, Some(1) | Some(-1))
            }) {
                let d_hi =
                    as_i64(&crate::simp::simp(&Expr::sub(hi.clone(), g.2.clone()))).unwrap_or(0);
                if d_hi == 1 {
                    let extra = subst_var(&body, idx, &hi);
                    rest.push(crate::simp::simp(&extra));
                    g.3 = crate::simp::simp(&Expr::add(g.3.clone(), body));
                } else {
                    let extra = subst_var(&g.3, idx, &g.2);
                    rest.push(crate::simp::simp(&extra));
                    g.2 = hi;
                    g.3 = crate::simp::simp(&Expr::add(g.3.clone(), body));
                }
            } else {
                groups.push((idx.clone(), lo, hi, body));
            }
        } else {
            rest.push(t);
        }
    }

    let mut acc = Expr::int(0);
    for (idx, lo, hi, body) in groups {
        let s_body = crate::simp::simp(&body);
        if !s_body.is_zero() {
            acc = Expr::add(acc, make_noun_sum(s_body, &idx, lo, hi));
        }
    }
    for r in rest {
        acc = Expr::add(acc, r);
    }
    crate::simp::simp(&acc)
}

fn expr_sign_simple(e: &Expr, #[cfg(feature = "assume")] assumptions: Option<&Assumptions>) -> i8 {
    let empty = HashMap::new();
    if let Some(v) = e.eval(&empty)
        && v.is_finite()
        && v != 0.0
    {
        return if v > 0.0 { 1 } else { -1 };
    }
    #[cfg(feature = "assume")]
    {
        let ctx = assumptions.cloned().unwrap_or_default();
        match ctx.csign(e) {
            Sign::Pos => return 1,
            Sign::Neg => return -1,
            _ => {}
        }
    }
    0
}
