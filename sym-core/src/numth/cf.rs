//! Continued fractions: `cf`, `cfdisrep`, `cfexpand`.
//!
//! Citations:
//! - Maxima 5.50: `src/combin.lisp` (`$cf`, `$cfdisrep`, `$cfexpand`).

use crate::expr::Expr;
use crate::rational::BigRational;
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};

/// Compute the continued fraction expansion of a rational number `p / q`.
pub fn cf_rational(r: &BigRational) -> Vec<BigInt> {
    let mut num = r.numer().clone();
    let mut den = r.denom().clone();
    let mut terms = Vec::new();
    let zero = BigInt::zero();
    while !den.is_zero() {
        if crate::cancel::is_cancelled() {
            break;
        }
        // Floor division
        let mut q = &num / &den;
        let mut rem = &num % &den;
        if rem < zero {
            q -= BigInt::one();
            rem += &den;
        }
        terms.push(q);
        num = den;
        den = rem;
    }
    terms
}

/// Compute the continued fraction expansion of a floating-point value up to `max_len` terms.
pub fn cf_f64(val: f64, max_len: usize) -> Vec<i64> {
    let mut x = val;
    let mut terms = Vec::new();
    for _ in 0..max_len {
        if !x.is_finite() {
            break;
        }
        let a = x.floor();
        if a.abs() > 1e15 {
            break;
        }
        terms.push(a as i64);
        let frac = x - a;
        if frac.abs() < 1e-12 {
            break;
        }
        x = 1.0 / frac;
    }
    terms
}

/// Reconstruct the rational value from a finite continued fraction list `[a0, a1, ..., ak]`.
///
/// Maxima `src/combin.lisp` (`$cfdisrep`).
pub fn cfdisrep_rational(terms: &[BigInt]) -> Option<BigRational> {
    if terms.is_empty() {
        return None;
    }
    let mut acc = BigRational::from_integer(terms[terms.len() - 1].clone());
    for term in terms[..terms.len() - 1].iter().rev() {
        if acc.is_zero() {
            return None;
        }
        acc = BigRational::from_integer(term.clone()) + acc.recip();
    }
    Some(acc)
}

/// Reconstruct a symbolic expression from a finite continued fraction list.
pub fn cfdisrep_expr(terms: &[BigInt]) -> Expr {
    match cfdisrep_rational(terms) {
        Some(r) => Expr::constant(r),
        None => Expr::int(0),
    }
}

/// Compute the matrix of convergents `[[p_k, p_{k-1}], [q_k, q_{k-1}]]` for a continued fraction.
///
/// Maxima `src/combin.lisp` (`$cfexpand`).
pub fn cfexpand(terms: &[BigInt]) -> [[BigInt; 2]; 2] {
    let mut p_prev = BigInt::one();
    let mut p_curr = BigInt::zero();
    let mut q_prev = BigInt::zero();
    let mut q_curr = BigInt::one();
    for (i, a) in terms.iter().enumerate() {
        if i == 0 {
            p_curr = a.clone();
            q_curr = BigInt::one();
            p_prev = BigInt::one();
            q_prev = BigInt::zero();
        } else {
            let p_next = a * &p_curr + &p_prev;
            let q_next = a * &q_curr + &q_prev;
            p_prev = p_curr;
            p_curr = p_next;
            q_prev = q_curr;
            q_curr = q_next;
        }
    }
    [[p_curr, p_prev], [q_curr, q_prev]]
}

/// Helper to convert a `BigInt` continued fraction term to `i64` if it fits.
pub fn term_to_i64(t: &BigInt) -> Option<i64> {
    t.to_i64()
}
