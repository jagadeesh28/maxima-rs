//! Canonical N-Ary Simplifier (`simp.lisp` semantics).
//!
//! Runs deterministically **before** optional `egg` FLOP-optimization (preserving
//! ADR-0005 / ADR-0006), providing:
//! - Total ordering [`great::cmp_great`] / [`great::orderlessp`] / [`great::ordergreatp`]
//! - N-ary flattening and coefficient collection for `+` and `*`
//! - Exact rational power, root, log, `abs`, `signum`, `atan2`, `nummod`, and `maxmin` simplification
//! - Complete trig/hyperbolic simplification (`%piargs`, `%iargs`, `trigsign`, `halfangles`, `logarc`)
//! - Nested square root denesting ([`denest::sqrtdenest`])

pub mod denest;
pub mod great;
pub mod power;
pub mod trig;

use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::expr::Expr;

pub use denest::{sqrtdenest, sqrtdenest_fixed};
pub use great::{alike1, as_const_rat, cmp_great, great, mapatom, mnump, ordergreatp, orderlessp};

/// Domain simplification mode (`domain` option variable in Maxima).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DomainMode {
    #[default]
    Real,
    Complex,
}

/// Radical expansion mode (`radexpand` option variable in Maxima).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RadExpandMode {
    All,
    #[default]
    True,
    False,
}

/// Log expansion mode (`logexpand` option variable in Maxima).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogExpandMode {
    #[default]
    True,
    All,
    Super,
    False,
}

/// Trig inverse simplification mode (`triginverses` option variable in Maxima).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrigInversesMode {
    #[default]
    True,
    All,
    False,
}

/// Structured Maxima-aligned simplification flags (ADR-0013).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpFlags {
    pub domain: DomainMode,
    pub radexpand: RadExpandMode,
    pub logexpand: LogExpandMode,
    pub triginverses: TrigInversesMode,
    pub fast_math: bool,
}

impl Default for SimpFlags {
    fn default() -> Self {
        Self {
            domain: DomainMode::Real,
            radexpand: RadExpandMode::True,
            logexpand: LogExpandMode::True,
            triginverses: TrigInversesMode::True,
            fast_math: true,
        }
    }
}

/// Explicit, thread-safe simplification context (zero global mutable state, ADR-0013).
#[derive(Debug, Clone)]
pub struct SimpContext<'a> {
    pub domain: DomainMode,
    pub radexpand: RadExpandMode,
    pub logexpand: LogExpandMode,
    pub triginverses: TrigInversesMode,
    pub halfangles: bool,
    pub piargs: bool,
    pub iargs: bool,
    pub trigsign: bool,
    pub logarc: bool,
    #[cfg(feature = "assume")]
    pub assumptions: Option<&'a crate::assume::Assumptions>,
    #[cfg(not(feature = "assume"))]
    pub _marker: std::marker::PhantomData<&'a ()>,
}

impl Default for SimpContext<'_> {
    fn default() -> Self {
        Self {
            domain: DomainMode::Real,
            radexpand: RadExpandMode::True,
            logexpand: LogExpandMode::True,
            triginverses: TrigInversesMode::True,
            halfangles: false,
            piargs: true,
            iargs: true,
            trigsign: true,
            logarc: false,
            #[cfg(feature = "assume")]
            assumptions: None,
            #[cfg(not(feature = "assume"))]
            _marker: std::marker::PhantomData,
        }
    }
}

/// Canonically simplify `expr` with default Maxima flags.
pub fn simp(expr: &Expr) -> Expr {
    simp_with_ctx(expr, &SimpContext::default())
}

/// Canonically simplify `expr` with explicit [`SimpContext`] flags and assumptions.
pub fn simp_with_ctx(expr: &Expr, ctx: &SimpContext<'_>) -> Expr {
    simp_inner(expr, ctx, 0)
}

fn simp_inner(expr: &Expr, ctx: &SimpContext<'_>, depth: usize) -> Expr {
    if depth > 256 || crate::cancel::is_cancelled() {
        return expr.clone();
    }
    match expr {
        Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E => expr.clone(),
        #[cfg(feature = "complex")]
        Expr::I => expr.clone(),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => expr.clone(),
        Expr::Neg(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            negate_expr(&sa)
        }
        Expr::Add(_, _) | Expr::Sub(_, _) => simp_add(expr, ctx, depth + 1),
        Expr::Mul(_, _) | Expr::Div(_, _) => simp_mul_div(expr, ctx, depth + 1),
        Expr::Pow(a, b) => {
            let sa = simp_inner(a, ctx, depth + 1);
            let sb = simp_inner(b, ctx, depth + 1);
            power::simp_pow(&sa, &sb, ctx)
        }
        Expr::Sqrt(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            power::simp_sqrt(&sa, ctx)
        }
        Expr::Ln(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            power::simp_ln(&sa, ctx)
        }
        Expr::Exp(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            if great::is_zero_const(&sa) {
                Expr::int(1)
            } else if let Expr::Ln(ref inner) = sa
                && !great::is_zero_const(inner)
            {
                inner.as_ref().clone()
            } else {
                Expr::exp(sa)
            }
        }
        Expr::Abs(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            power::simp_abs(&sa, ctx)
        }
        Expr::Atan2(y, x) => {
            let sy = simp_inner(y, ctx, depth + 1);
            let sx = simp_inner(x, ctx, depth + 1);
            power::simp_atan2(&sy, &sx, ctx).unwrap_or_else(|_| Expr::atan2(sy, sx))
        }
        Expr::Sin(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_sin(&sa, ctx)
        }
        Expr::Cos(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_cos(&sa, ctx)
        }
        Expr::Tan(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_tan(&sa, ctx)
        }
        Expr::Sinh(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_sinh(&sa, ctx)
        }
        Expr::Cosh(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_cosh(&sa, ctx)
        }
        Expr::Tanh(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_tanh(&sa, ctx)
        }
        Expr::Asin(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_asin(&sa, ctx)
        }
        Expr::Acos(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_acos(&sa, ctx)
        }
        Expr::Atan(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            trig::simp_atan(&sa, ctx)
        }
        Expr::Factorial(a) => {
            let sa = simp_inner(a, ctx, depth + 1);
            Expr::factorial(sa)
        }
        Expr::Tensor(_, _) => expr.clone(),
        Expr::Derivative(a, b) => {
            Expr::derivative(simp_inner(a, ctx, depth + 1), simp_inner(b, ctx, depth + 1))
        }
        Expr::Integral(a, b) => {
            Expr::integral(simp_inner(a, ctx, depth + 1), simp_inner(b, ctx, depth + 1))
        }
        Expr::Sum(e, v, lo, hi) => Expr::sum(
            simp_inner(e, ctx, depth + 1),
            simp_inner(v, ctx, depth + 1),
            simp_inner(lo, ctx, depth + 1),
            simp_inner(hi, ctx, depth + 1),
        ),
        Expr::Matrix(rows) => Expr::matrix(
            rows.iter()
                .map(|r| r.iter().map(|c| simp_inner(c, ctx, depth + 1)).collect())
                .collect(),
        ),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => Expr::SpecialFn(
            *kind,
            args.iter().map(|a| simp_inner(a, ctx, depth + 1)).collect(),
        ),
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|a| simp_inner(a, ctx, depth + 1)).collect(),
        ),
    }
}

/// Negate a canonical expression cleanly (no `-0`, no `--x`).
pub fn negate_expr(e: &Expr) -> Expr {
    if let Some(r) = as_const_rat(e) {
        return Expr::Const(-r);
    }
    if let Expr::Neg(inner) = e {
        return inner.as_ref().clone();
    }
    if let Expr::Mul(a, b) = e
        && let Some(r) = as_const_rat(a)
    {
        let neg_r = -r;
        if neg_r.is_one() {
            return b.as_ref().clone();
        }
        return Expr::mul(Expr::Const(neg_r), b.as_ref().clone());
    }
    Expr::neg(e.clone())
}

/// Flatten an additive tree (`Add`/`Sub`) into signed terms.
pub fn flatten_add(e: &Expr) -> Vec<Expr> {
    let mut out = Vec::new();
    flatten_add_rec(e, false, &mut out);
    out
}

fn flatten_add_rec(e: &Expr, neg: bool, out: &mut Vec<Expr>) {
    match e {
        Expr::Add(a, b) => {
            flatten_add_rec(a, neg, out);
            flatten_add_rec(b, neg, out);
        }
        Expr::Sub(a, b) => {
            flatten_add_rec(a, neg, out);
            flatten_add_rec(b, !neg, out);
        }
        Expr::Neg(a) => flatten_add_rec(a, !neg, out),
        _ => {
            if neg {
                out.push(negate_expr(e));
            } else {
                out.push(e.clone());
            }
        }
    }
}

/// Flatten a multiplicative tree (`Mul`) into factors.
pub fn flatten_mul(e: &Expr) -> Vec<Expr> {
    let mut out = Vec::new();
    flatten_mul_rec(e, &mut out);
    out
}

fn flatten_mul_rec(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Mul(a, b) => {
            flatten_mul_rec(a, out);
            flatten_mul_rec(b, out);
        }
        _ => out.push(e.clone()),
    }
}

/// Split a term into `(rational_coeff, base_expr)` for additive like-term collection.
fn split_coeff(term: &Expr) -> (BigRational, Expr) {
    if let Some(r) = as_const_rat(term) {
        return (r, Expr::int(1));
    }
    if let Expr::Neg(inner) = term {
        let (c, b) = split_coeff(inner);
        return (-c, b);
    }
    if let Expr::Mul(_, _) = term {
        let factors = flatten_mul(term);
        let mut coeff = BigRational::one();
        let mut rest = Vec::new();
        for f in factors {
            if let Some(r) = as_const_rat(&f) {
                coeff *= r;
            } else {
                rest.push(f);
            }
        }
        if rest.is_empty() {
            return (coeff, Expr::int(1));
        }
        rest.sort_by(cmp_great);
        let base = build_mul_chain(rest);
        return (coeff, base);
    }
    (BigRational::one(), term.clone())
}

fn build_mul_chain(mut factors: Vec<Expr>) -> Expr {
    debug_assert!(!factors.is_empty());
    let first = factors.remove(0);
    factors.into_iter().fold(first, Expr::mul)
}

fn build_add_chain(mut terms: Vec<Expr>) -> Expr {
    debug_assert!(!terms.is_empty());
    let first = terms.remove(0);
    terms.into_iter().fold(first, Expr::add)
}

/// Canonical n-ary addition (`simpplus`).
fn simp_add(expr: &Expr, ctx: &SimpContext<'_>, depth: usize) -> Expr {
    let raw_terms = flatten_add(expr);
    let mut num_sum = BigRational::zero();
    // Group like terms by canonical base using linear merge on sorted list.
    let mut groups: Vec<(Expr, BigRational)> = Vec::new();

    for t in raw_terms {
        let st = simp_inner(&t, ctx, depth + 1);
        for sub in flatten_add(&st) {
            if let Some(r) = as_const_rat(&sub) {
                num_sum += r;
                continue;
            }
            let (c, base) = split_coeff(&sub);
            if c.is_zero() {
                continue;
            }
            if base == Expr::int(1) {
                num_sum += c;
                continue;
            }
            if let Some((_, existing_c)) = groups.iter_mut().find(|(b, _)| *b == base) {
                *existing_c += c;
            } else {
                groups.push((base, c));
            }
        }
    }

    groups.retain(|(_, c)| !c.is_zero());
    groups.sort_by(|(ba, _), (bb, _)| cmp_great(ba, bb));

    let mut out = Vec::new();
    if !num_sum.is_zero() {
        out.push(Expr::Const(num_sum));
    }
    for (base, c) in groups {
        if c.is_one() {
            out.push(base);
        } else if c == -BigRational::one() {
            out.push(negate_expr(&base));
        } else {
            out.push(Expr::mul(Expr::Const(c), base));
        }
    }

    if out.is_empty() {
        Expr::int(0)
    } else {
        build_add_chain(out)
    }
}

/// Split a factor into `(base, exp)` for multiplicative base merging.
fn split_base_exp(f: &Expr) -> (Expr, Expr) {
    match f {
        Expr::Pow(b, e) => (b.as_ref().clone(), e.as_ref().clone()),
        Expr::Sqrt(b) => (b.as_ref().clone(), Expr::frac(1, 2)),
        _ => (f.clone(), Expr::int(1)),
    }
}

/// Canonical n-ary multiplication & division (`simptimes`).
fn simp_mul_div(expr: &Expr, ctx: &SimpContext<'_>, depth: usize) -> Expr {
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    // Handle division `a / b` as `a * b^(-1)` carefully preserving ADR-0013 (0/0).
    let (raw_factors, already_simp) = match expr {
        Expr::Div(a, b) => {
            let sa = simp_inner(a, ctx, depth + 1);
            let sb = simp_inner(b, ctx, depth + 1);
            if great::is_zero_const(&sb) {
                return Expr::div(sa, sb);
            }
            if great::is_zero_const(&sa) {
                return Expr::int(0);
            }
            if let (Some(ra), Some(rb)) = (as_const_rat(&sa), as_const_rat(&sb)) {
                return Expr::Const(ra / rb);
            }
            let mut fs = flatten_mul(&sa);
            for bf in flatten_mul(&sb) {
                if let Some(r) = as_const_rat(&bf) {
                    fs.push(Expr::Const(r.recip()));
                } else if let Expr::Neg(inner) = bf {
                    fs.push(Expr::int(-1));
                    let (b2, e2) = split_base_exp(inner.as_ref());
                    fs.push(power::simp_pow(&b2, &negate_expr(&e2), ctx));
                } else {
                    let (b2, e2) = split_base_exp(&bf);
                    fs.push(power::simp_pow(&b2, &negate_expr(&e2), ctx));
                }
            }
            (fs, true)
        }
        _ => (flatten_mul(expr), false),
    };

    let mut num_prod = BigRational::one();
    let mut has_zero = false;
    let mut groups: Vec<(Expr, Expr)> = Vec::new();

    // Handle division inside product factors (`a * (b / c)` -> `a * b * c^(-1)`).
    let mut expanded_factors = Vec::with_capacity(raw_factors.len());
    for f in raw_factors {
        if crate::cancel::is_cancelled() {
            return expr.clone();
        }
        let sf = if already_simp {
            f
        } else {
            simp_inner(&f, ctx, depth + 1)
        };
        for sub in flatten_mul(&sf) {
            if let Expr::Div(num, den) = sub {
                if great::is_zero_const(&den) {
                    expanded_factors.push(Expr::div(num.as_ref().clone(), den.as_ref().clone()));
                } else {
                    expanded_factors.extend(flatten_mul(&num));
                    for df in flatten_mul(&den) {
                        if let Some(r) = as_const_rat(&df) {
                            expanded_factors.push(Expr::Const(r.recip()));
                        } else if let Expr::Neg(inner) = df {
                            expanded_factors.push(Expr::int(-1));
                            let (b2, e2) = split_base_exp(inner.as_ref());
                            expanded_factors.push(power::simp_pow(&b2, &negate_expr(&e2), ctx));
                        } else {
                            let (b2, e2) = split_base_exp(&df);
                            expanded_factors.push(power::simp_pow(&b2, &negate_expr(&e2), ctx));
                        }
                    }
                }
            } else {
                expanded_factors.push(sub);
            }
        }
    }

    for f in expanded_factors {
        for sub in flatten_mul(&f) {
            if let Some(r) = as_const_rat(&sub) {
                if r.is_zero() {
                    has_zero = true;
                } else {
                    num_prod *= r;
                }
                continue;
            }
            // Extract sign `-x` -> `-1 * x`
            let cur = if let Expr::Neg(inner) = sub {
                num_prod = -num_prod;
                inner.as_ref().clone()
            } else {
                sub
            };
            let (base, exp) = split_base_exp(&cur);
            if let Some((_, existing_e)) = groups.iter_mut().find(|(b, _)| *b == base) {
                *existing_e = simp_inner(&Expr::add(existing_e.clone(), exp), ctx, depth + 1);
            } else {
                groups.push((base, exp));
            }
        }
    }

    if has_zero {
        return Expr::int(0);
    }

    let mut pos_factors = Vec::new();
    let mut neg_factors = Vec::new();
    groups.sort_by(|(ba, _), (bb, _)| cmp_great(ba, bb));

    for (base, exp) in groups {
        if great::is_zero_const(&exp) {
            continue;
        }
        if let Some(er) = as_const_rat(&exp)
            && er.is_negative()
        {
            let pos_e = Expr::Const(-er);
            neg_factors.push(power::simp_pow(&base, &pos_e, ctx));
        } else {
            pos_factors.push(power::simp_pow(&base, &exp, ctx));
        }
    }

    // Reassemble numerator.
    let mut num_parts = Vec::new();
    if num_prod == -BigRational::one() && !pos_factors.is_empty() {
        let body = build_mul_chain(pos_factors);
        if neg_factors.is_empty() {
            return negate_expr(&body);
        }
        let denom = build_mul_chain(neg_factors);
        return negate_expr(&Expr::div(body, denom));
    }
    if !num_prod.is_one() || pos_factors.is_empty() {
        num_parts.push(Expr::Const(num_prod));
    }
    num_parts.extend(pos_factors);
    let numer = build_mul_chain(num_parts);

    if neg_factors.is_empty() {
        numer
    } else {
        let denom = build_mul_chain(neg_factors);
        Expr::div(numer, denom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_add_and_mul_collection() {
        let x = Expr::var("x");
        let y = Expr::var("y");
        // x + y + 2*x - y -> 3*x
        let e = Expr::sub(
            Expr::add(
                Expr::add(x.clone(), y.clone()),
                Expr::mul(Expr::int(2), x.clone()),
            ),
            y,
        );
        assert_eq!(simp(&e), Expr::mul(Expr::int(3), x.clone()));

        // x * x^2 * x^(-3) -> 1
        let e2 = Expr::mul(
            Expr::mul(x.clone(), Expr::pow(x.clone(), Expr::int(2))),
            Expr::pow(x, Expr::int(-3)),
        );
        assert_eq!(simp(&e2), Expr::int(1));
    }
}

#[cfg(test)]
mod like_term_tests {
    use super::*;

    #[test]
    fn distinct_radicals_are_not_collected() {
        let root = |k| Expr::sqrt(Expr::mul(Expr::int(k), Expr::var("x")));
        let out = simp(&Expr::add(root(2), root(3)));
        let env = std::collections::HashMap::from([("x".to_string(), 1.7)]);
        let want = (2.0_f64 * 1.7).sqrt() + (3.0_f64 * 1.7).sqrt();
        assert!((out.eval(&env).unwrap() - want).abs() < 1e-12, "got {out}");
    }

    #[test]
    fn exp_ln_zero_is_not_folded_to_zero() {
        let expr = Expr::exp(Expr::ln(Expr::int(0)));
        let out = simp(&expr);
        assert_ne!(out, Expr::int(0), "exp(ln(0)) must not fold to 0");
    }
}
