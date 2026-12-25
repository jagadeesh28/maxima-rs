//! Classic integer and polynomial sequences: `fib`, `lucas`, `bern`, `bernpoly`, `euler`, `eulerpoly`.
//!
//! Citations:
//! - Maxima 5.50: `src/combin.lisp` (`$fib`, `$bern`, `$bernpoly`, `$euler`).
//! - Maxima 5.50: `src/numth.lisp` (`$lucas`).

use crate::expr::Expr;
use crate::rational::BigRational;
use num_bigint::BigInt;
use num_traits::{One, Zero};

/// Compute the `n`-th Fibonacci number (supports negative indices: $F_{-n} = (-1)^{n+1} F_n$).
///
/// Maxima `src/combin.lisp` (`$fib`).
pub fn fib(n: i64) -> BigInt {
    if n == 0 {
        return BigInt::zero();
    }
    let abs_n = n.unsigned_abs();
    let (f, _) = fib_fast_doubling(abs_n);
    if n < 0 && abs_n.is_multiple_of(2) {
        -f
    } else {
        f
    }
}

/// Compute the `n`-th Lucas number (supports negative indices: $L_{-n} = (-1)^n L_n$).
///
/// Maxima `src/numth.lisp` (`$lucas`).
pub fn lucas(n: i64) -> BigInt {
    if n == 0 {
        return BigInt::from(2u8);
    }
    let abs_n = n.unsigned_abs();
    let (f_n, f_n1) = fib_fast_doubling(abs_n);
    // L_n = 2*F_{n+1} - F_n
    let l = BigInt::from(2u8) * f_n1 - f_n;
    if n < 0 && !abs_n.is_multiple_of(2) {
        -l
    } else {
        l
    }
}

/// Fast doubling returning `(F_n, F_{n+1})`.
fn fib_fast_doubling(n: u64) -> (BigInt, BigInt) {
    if n == 0 {
        return (BigInt::zero(), BigInt::one());
    }
    let (a, b) = fib_fast_doubling(n / 2);
    let two_b_minus_a = BigInt::from(2u8) * &b - &a;
    let c = &a * &two_b_minus_a;
    let d = &a * &a + &b * &b;
    if n.is_multiple_of(2) {
        (c, d)
    } else {
        let next = &c + &d;
        (d, next)
    }
}

/// Compute binomial coefficient `C(n, k)`.
pub fn binomial(n: u64, k: u64) -> BigInt {
    if k > n {
        return BigInt::zero();
    }
    let k = k.min(n - k);
    let mut result = BigInt::one();
    for i in 0..k {
        result *= BigInt::from(n - i);
        result /= BigInt::from(i + 1);
    }
    result
}

/// Compute the `n`-th Bernoulli number $B_n$ (convention: $B_1 = -1/2$).
///
/// Maxima `src/combin.lisp` (`$bern`).
pub fn bern(n: u32) -> BigRational {
    if n == 0 {
        return BigRational::one();
    }
    if n == 1 {
        return BigRational::new(BigInt::from(-1i8), BigInt::from(2u8));
    }
    if n % 2 == 1 {
        return BigRational::zero();
    }
    // Akiyama-Tanigawa algorithm
    let mut a = vec![BigRational::zero(); (n as usize) + 1];
    for m in 0..=(n as usize) {
        if crate::cancel::is_cancelled() {
            return BigRational::zero();
        }
        a[m] = BigRational::new(BigInt::one(), BigInt::from((m + 1) as u64));
        for j in (1..=m).rev() {
            let diff = &a[j - 1] - &a[j];
            a[j - 1] = BigRational::from_integer(BigInt::from(j as u64)) * diff;
        }
    }
    // Convert B_1 from +1/2 to -1/2 convention (even n >= 2 are identical)
    a[0].clone()
}

/// Compute the `n`-th Bernoulli polynomial $B_n(x)$.
///
/// Maxima `src/combin.lisp` (`$bernpoly`).
pub fn bernpoly(x: &Expr, n: u32) -> Expr {
    let mut acc = Expr::int(0);
    for k in 0..=n {
        let bk = bern(k);
        if bk.is_zero() {
            continue;
        }
        let coeff = BigRational::from_integer(binomial(n as u64, k as u64)) * bk;
        let deg = n - k;
        let term = if deg == 0 {
            Expr::constant(coeff)
        } else if deg == 1 {
            Expr::mul(Expr::constant(coeff), x.clone())
        } else {
            Expr::mul(
                Expr::constant(coeff),
                Expr::pow(x.clone(), Expr::int(deg as i64)),
            )
        };
        acc = if acc.is_zero() {
            term
        } else {
            Expr::add(acc, term)
        };
    }
    acc
}

/// Compute the `n`-th Euler number $E_n$ ($E_0 = 1, E_2 = -1, E_4 = 5, E_{2k+1} = 0$).
///
/// Maxima `src/combin.lisp` (`$euler`).
pub fn euler(n: u32) -> BigInt {
    if n == 0 {
        return BigInt::one();
    }
    if n % 2 == 1 {
        return BigInt::zero();
    }
    let mut e = vec![BigInt::zero(); (n as usize) + 1];
    e[0] = BigInt::one();
    for m in (2..=(n as usize)).step_by(2) {
        if crate::cancel::is_cancelled() {
            return BigInt::zero();
        }
        let mut sum = BigInt::zero();
        for k in (0..m).step_by(2) {
            sum += binomial(m as u64, k as u64) * &e[k];
        }
        e[m] = -sum;
    }
    e[n as usize].clone()
}

/// Compute the `n`-th Euler polynomial $E_n(x)$.
pub fn eulerpoly(x: &Expr, n: u32) -> Expr {
    // E_n(x) = (2/(n+1)) * (B_{n+1}(x) - 2^{n+1} * B_{n+1}(x/2))
    let half_x = Expr::div(x.clone(), Expr::int(2));
    let bn1_x = bernpoly(x, n + 1);
    let bn1_half = bernpoly(&half_x, n + 1);
    let two_pow = BigInt::from(2u8).pow(n + 1);
    let scale = BigRational::new(BigInt::from(2u8), BigInt::from((n + 1) as u64));
    let inner = Expr::sub(
        bn1_x,
        Expr::mul(Expr::constant(BigRational::from_integer(two_pow)), bn1_half),
    );
    let raw = Expr::mul(Expr::constant(scale), inner);
    #[cfg(feature = "poly")]
    {
        crate::poly::expand(&raw)
    }
    #[cfg(not(feature = "poly"))]
    {
        crate::simp::simp(&raw)
    }
}
