//! Symbolic summation and product engine (`asum.lisp`, `combin.lisp`, `sumcon.lisp`).
//!
//! Provides:
//! - [`simpsum`] — closed-form symbolic summation (Faulhaber polynomials via Bernoulli numbers,
//!   geometric series, Basel/zeta p-series, telescoping differences, partial fractions, linearity).
//! - [`simpproduct`] — closed-form symbolic products (factorials, powers, telescoping ratios).
//! - [`gosper`] / [`nusum`] — Gosper's algorithm (1978) for hypergeometric summation.
//! - [`sumcontract`] / [`intosum`] — sum contraction and inward constant pushing.

pub mod gosper;
pub mod simpsum;

pub use gosper::{gosper, nusum};
pub use simpsum::{intosum, simpproduct, simpsum, sumcontract};
