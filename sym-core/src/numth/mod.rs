//! Pure-Rust number theory library (`numth` & `ifactor`).
//!
//! Citations:
//! - Maxima 5.50: `src/ifactor.lisp` (`primep`, `ifactors`, `next_prime`, `prev_prime`).
//! - Maxima 5.50: `src/numth.lisp` (`divisors`, `divsum`, `totient`, `moebius`, `jacobi`, `power_mod`, `inv_mod`, `chinese`, `zn_order`, `zn_primroot`, `lucas`).
//! - Maxima 5.50: `src/combin.lisp` (`cf`, `cfdisrep`, `cfexpand`, `fib`, `bern`, `bernpoly`, `euler`).

pub mod cf;
pub mod gaussian;
pub mod gf;
pub mod ifactor;
pub mod modular;
pub mod sequences;

pub use cf::{cf_f64, cf_rational, cfdisrep_expr, cfdisrep_rational, cfexpand};
pub use gaussian::{extract_gaussian_int, gcfactor_expr, gcfactor_pairs};
pub use gf::GfState;
pub use ifactor::{
    divisors, divsum, gcd_bigint, ifactors, jacobi, mod_pow, moebius, next_prime, prev_prime,
    primep, primes_range, totient,
};
pub use modular::{
    chinese, extended_gcd, inv_mod, power_mod, zn_determinant, zn_invert_by_lu,
    zn_log_with_factors, zn_order, zn_order_with_factors, zn_primroot, zn_primroot_p_with_factors,
    zn_primroot_with_factors,
};
pub use sequences::{bern, bernpoly, binomial, euler, eulerpoly, fib, lucas};
