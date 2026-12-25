//! Integer factorization, primality testing, and multiplicative arithmetic functions.
//!
//! Citations:
//! - Maxima 5.50: `src/ifactor.lisp` (`primep`, `ifactors`, `next_prime`, `prev_prime`, `get_factor_list`).
//! - Maxima 5.50: `src/numth.lisp` (`$divisors`, `$divsum`, `$totient`, `$moebius`, `$jacobi`).

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::collections::BTreeSet;

/// Modular exponentiation `(base^exp) mod modulus` for non-negative `exp` and `modulus > 0`.
pub fn mod_pow(base: &BigInt, exp: &BigInt, modulus: &BigInt) -> BigInt {
    if modulus.is_one() {
        return BigInt::zero();
    }
    let mut result = BigInt::one();
    let mut b = ((base % modulus) + modulus) % modulus;
    let mut e = exp.clone();
    let zero = BigInt::zero();
    let two = BigInt::from(2u8);
    while e > zero {
        if (&e & BigInt::one()).is_one() {
            result = (result * &b) % modulus;
        }
        e /= &two;
        if e > zero {
            b = (&b * &b) % modulus;
        }
    }
    result
}

/// Greatest common divisor of two `BigInt`s (always non-negative).
pub fn gcd_bigint(a: &BigInt, b: &BigInt) -> BigInt {
    let mut x = a.abs();
    let mut y = b.abs();
    let zero = BigInt::zero();
    while !y.is_zero() {
        let r = x % &y;
        x = y;
        y = r;
    }
    if x < zero { -x } else { x }
}

/// Jacobi symbol `(a / n)` for odd positive `n`.
///
/// Maxima `src/numth.lisp` (`$jacobi`).
pub fn jacobi(a: &BigInt, n: &BigInt) -> i8 {
    let zero = BigInt::zero();
    let one = BigInt::one();
    let two = BigInt::from(2u8);
    if n <= &zero || (n & &one).is_zero() {
        return 0;
    }
    if n.is_one() {
        return 1;
    }
    let mut a = ((a % n) + n) % n;
    let mut n = n.clone();
    let mut result: i8 = 1;
    while !a.is_zero() {
        while (&a & &one).is_zero() {
            a /= &two;
            let r = (&n % BigInt::from(8u8)).to_u8().unwrap_or(0);
            if r == 3 || r == 5 {
                result = -result;
            }
        }
        std::mem::swap(&mut a, &mut n);
        let a_mod4 = (&a % BigInt::from(4u8)).to_u8().unwrap_or(0);
        let n_mod4 = (&n % BigInt::from(4u8)).to_u8().unwrap_or(0);
        if a_mod4 == 3 && n_mod4 == 3 {
            result = -result;
        }
        a %= &n;
    }
    if n.is_one() { result } else { 0 }
}

/// Deterministic Miller-Rabin test for a single base `a`.
fn miller_rabin_witness(n: &BigInt, d: &BigInt, s: u64, a: &BigInt) -> bool {
    let one = BigInt::one();
    let n_minus_1 = n - &one;
    let mut x = mod_pow(a, d, n);
    if x == one || x == n_minus_1 {
        return true;
    }
    for _ in 1..s {
        x = (&x * &x) % n;
        if x == n_minus_1 {
            return true;
        }
        if x == one {
            return false;
        }
    }
    false
}

/// Strong Lucas probable prime test (part of Baillie-PSW).
fn strong_lucas_prp(n: &BigInt) -> bool {
    let zero = BigInt::zero();
    let one = BigInt::one();
    let two = BigInt::from(2u8);

    // Find first D in 5, -7, 9, -11, ... with Jacobi(D, n) == -1
    let mut d = BigInt::from(5i64);
    let mut sign = 1i64;
    let mut tries = 0u32;
    loop {
        if crate::cancel::is_cancelled() {
            return false;
        }
        let j = jacobi(&d, n);
        if j == -1 {
            break;
        }
        if j == 0 && d.abs() < *n {
            return false;
        }
        sign = -sign;
        let next_abs = d.abs() + BigInt::from(2u8);
        d = if sign > 0 { next_abs } else { -next_abs };
        tries += 1;
        if tries > 1000 {
            // Perfect square check
            let root = n.sqrt();
            if &root * &root == *n {
                return false;
            }
        }
    }

    let p = BigInt::one();
    let q = (&one - &d) / BigInt::from(4u8);
    // Write n + 1 = d_luc * 2^s
    let n_plus_1 = n + &one;
    let mut d_luc = n_plus_1.clone();
    let mut s = 0u64;
    while (&d_luc & &one).is_zero() {
        d_luc /= &two;
        s += 1;
    }

    // Lucas sequence binary ladder for index d_luc
    let bits = d_luc.bits();
    let mut u = BigInt::one();
    let mut v = p.clone();
    let mut qk = ((&q % n) + n) % n;

    for i in (0..bits.saturating_sub(1)).rev() {
        if crate::cancel::is_cancelled() {
            return false;
        }
        u = (&u * &v) % n;
        v = ((&v * &v) - (&two * &qk)) % n;
        qk = (&qk * &qk) % n;
        if d_luc.bit(i) {
            let u_next = &p * &u + &v;
            let u_next = if (&u_next & &one).is_one() {
                u_next + n
            } else {
                u_next
            };
            let v_next = &d * &u + &p * &v;
            let v_next = if (&v_next & &one).is_one() {
                v_next + n
            } else {
                v_next
            };
            u = (u_next / &two) % n;
            v = (v_next / &two) % n;
            qk = (&qk * &q) % n;
        }
        if u < zero {
            u += n;
        }
        if v < zero {
            v += n;
        }
        if qk < zero {
            qk += n;
        }
    }

    if u.is_zero() || v.is_zero() {
        return true;
    }
    for _ in 1..s {
        v = ((&v * &v) - (&two * &qk)) % n;
        if v < zero {
            v += n;
        }
        if v.is_zero() {
            return true;
        }
        qk = (&qk * &qk) % n;
    }
    false
}

/// Baillie-PSW primality test (deterministic for all 64-bit integers and beyond).
///
/// Maxima `src/ifactor.lisp` (`$primep`).
pub fn primep(n: &BigInt) -> bool {
    let two = BigInt::from(2u8);
    if *n < two {
        return false;
    }
    const SMALL_PRIMES: &[u64] = &[
        2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89,
        97,
    ];
    for &p in SMALL_PRIMES {
        let bp = BigInt::from(p);
        if *n == bp {
            return true;
        }
        if (n % &bp).is_zero() {
            return false;
        }
    }

    // Write n - 1 = d * 2^s
    let one = BigInt::one();
    let mut d = n - &one;
    let mut s = 0u64;
    while (&d & &one).is_zero() {
        d /= &two;
        s += 1;
    }

    // Deterministic bases for 64-bit + strong Miller-Rabin screening
    const MR_BASES: &[u64] = &[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
    for &a in MR_BASES {
        let ba = BigInt::from(a);
        if ba >= *n {
            break;
        }
        if !miller_rabin_witness(n, &d, s, &ba) {
            return false;
        }
    }

    // For integers > 2^64, also run strong Lucas test (Baillie-PSW).
    if n.bits() > 64 {
        return strong_lucas_prp(n);
    }
    true
}

/// Return the smallest prime strictly greater than `n`.
///
/// Maxima `src/ifactor.lisp` (`$next_prime`).
pub fn next_prime(n: &BigInt) -> BigInt {
    let two = BigInt::from(2u8);
    if *n < two {
        return two;
    }
    let mut cand = n + BigInt::one();
    if (&cand & BigInt::one()).is_zero() {
        cand += BigInt::one();
    }
    while !primep(&cand) {
        if crate::cancel::is_cancelled() {
            return cand;
        }
        cand += &two;
    }
    cand
}

/// Return the largest prime strictly less than `n` (or `None` if `n <= 2`).
///
/// Maxima `src/ifactor.lisp` (`$prev_prime`).
pub fn prev_prime(n: &BigInt) -> Option<BigInt> {
    let two = BigInt::from(2u8);
    if *n <= two {
        return None;
    }
    if *n == BigInt::from(3u8) {
        return Some(two);
    }
    let mut cand = n - BigInt::one();
    if (&cand & BigInt::one()).is_zero() {
        cand -= BigInt::one();
    }
    while cand >= two {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if primep(&cand) {
            return Some(cand);
        }
        cand -= &two;
    }
    None
}

/// Pollard's Rho with Brent cycle detection for finding a non-trivial factor of odd composite `n`.
fn pollard_rho_brent(n: &BigInt) -> BigInt {
    let one = BigInt::one();
    let two = BigInt::from(2u8);
    if (n % &two).is_zero() {
        return two;
    }
    let mut c = BigInt::one();
    let max_c = BigInt::from(256u32);
    loop {
        if crate::cancel::is_cancelled() || c > max_c {
            return n.clone();
        }
        let mut y = BigInt::from(2u8);
        let mut r = 1u64;
        let mut q = BigInt::one();
        let mut g = BigInt::one();
        let mut ys = y.clone();
        let mut x = y.clone();
        let m = 128u64;

        while g.is_one() {
            if crate::cancel::is_cancelled() {
                return n.clone();
            }
            x = y.clone();
            for _ in 0..r {
                y = ((&y * &y) + &c) % n;
            }
            let mut k = 0u64;
            while k < r && g.is_one() {
                ys = y.clone();
                let limit = m.min(r - k);
                for _ in 0..limit {
                    y = ((&y * &y) + &c) % n;
                    let diff = (&x - &y).abs();
                    q = (&q * &diff) % n;
                }
                g = gcd_bigint(&q, n);
                k += m;
            }
            r = r.saturating_mul(2);
        }

        if g == *n {
            loop {
                ys = ((&ys * &ys) + &c) % n;
                g = gcd_bigint(&(&x - &ys).abs(), n);
                if g > one {
                    break;
                }
            }
        }
        if g < *n {
            return g;
        }
        c += &one;
    }
}

fn factor_recursive(n: BigInt, out: &mut Vec<BigInt>) {
    let one = BigInt::one();
    if n <= one || crate::cancel::is_cancelled() {
        return;
    }
    if primep(&n) {
        out.push(n);
        return;
    }
    let d = pollard_rho_brent(&n);
    if d == n || d == one {
        out.push(n);
        return;
    }
    factor_recursive(d.clone(), out);
    factor_recursive(n / d, out);
}

/// Prime factorization of `n` as sorted `(prime, multiplicity)` pairs.
///
/// Maxima `src/ifactor.lisp` (`$ifactors`).
pub fn ifactors(n: &BigInt) -> Vec<(BigInt, u64)> {
    let mut rem = n.abs();
    let one = BigInt::one();
    if rem <= one {
        return Vec::new();
    }

    let mut result: Vec<(BigInt, u64)> = Vec::new();
    // Trial division for small primes
    const SMALL_PRIMES: &[u64] = &[
        2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89,
        97, 101, 103, 107, 109, 113, 127, 131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181,
        191, 193, 197, 199,
    ];
    for &p in SMALL_PRIMES {
        let bp = BigInt::from(p);
        let mut count = 0u64;
        while (&rem % &bp).is_zero() {
            rem /= &bp;
            count += 1;
        }
        if count > 0 {
            result.push((bp, count));
        }
        if rem == one {
            return result;
        }
    }

    let mut primes = Vec::new();
    factor_recursive(rem, &mut primes);
    primes.sort();
    for p in primes {
        if let Some((last_p, last_e)) = result.last_mut()
            && *last_p == p
        {
            *last_e += 1;
            continue;
        }
        result.push((p, 1));
    }
    result.sort_by(|a, b| a.0.cmp(&b.0));
    result
}

/// All positive divisors of `n` in ascending order.
///
/// Maxima `src/numth.lisp` (`$divisors`).
pub fn divisors(n: &BigInt) -> BTreeSet<BigInt> {
    let mut set = BTreeSet::new();
    let abs_n = n.abs();
    if abs_n.is_zero() {
        return set;
    }
    let factors = ifactors(&abs_n);
    set.insert(BigInt::one());
    for (p, exp) in factors {
        let current: Vec<BigInt> = set.iter().cloned().collect();
        let mut p_pow = BigInt::one();
        for _ in 0..exp {
            p_pow *= &p;
            for d in &current {
                if crate::cancel::is_cancelled() {
                    return set;
                }
                set.insert(d * &p_pow);
            }
        }
    }
    set
}

/// Sum of the `k`-th powers of positive divisors of `n`: $\sigma_k(n)$.
///
/// Maxima `src/numth.lisp` (`$divsum`).
pub fn divsum(n: &BigInt, k: u32) -> BigInt {
    let abs_n = n.abs();
    if abs_n.is_zero() {
        return BigInt::zero();
    }
    if abs_n.is_one() {
        return BigInt::one();
    }
    let factors = ifactors(&abs_n);
    let mut total = BigInt::one();
    for (p, exp) in factors {
        if k == 0 {
            total *= BigInt::from(exp + 1);
        } else {
            let pk = p.pow(k);
            let mut sum = BigInt::one();
            let mut term = BigInt::one();
            for _ in 0..exp {
                term *= &pk;
                sum += &term;
            }
            total *= sum;
        }
    }
    total
}

/// Euler's totient function $\varphi(n)$.
///
/// Maxima `src/numth.lisp` (`$totient`).
pub fn totient(n: &BigInt) -> BigInt {
    let abs_n = n.abs();
    if abs_n.is_zero() {
        return BigInt::zero();
    }
    if abs_n.is_one() {
        return BigInt::one();
    }
    let mut result = abs_n;
    for (p, _) in ifactors(&result) {
        result = (result / &p) * (&p - BigInt::one());
    }
    result
}

/// Möbius function $\mu(n)$: `1` if square-free with even # of prime factors,
/// `-1` if square-free with odd # of prime factors, `0` otherwise.
///
/// Maxima `src/numth.lisp` (`$moebius`).
pub fn moebius(n: &BigInt) -> i8 {
    let abs_n = n.abs();
    if abs_n.is_zero() {
        return 0;
    }
    if abs_n.is_one() {
        return 1;
    }
    let factors = ifactors(&abs_n);
    for (_, exp) in &factors {
        if *exp > 1 {
            return 0;
        }
    }
    if factors.len().is_multiple_of(2) {
        1
    } else {
        -1
    }
}

/// All primes in the inclusive range `[lo, hi]` in ascending order.
///
/// Maxima `src/ifactor.lisp` (`$primes`).
pub fn primes_range(lo: &BigInt, hi: &BigInt) -> Vec<BigInt> {
    let two = BigInt::from(2u8);
    if hi < lo || *hi < two {
        return Vec::new();
    }
    let mut out = Vec::new();
    let start = if *lo <= two {
        out.push(two.clone());
        BigInt::from(3u8)
    } else if (lo & BigInt::one()).is_zero() {
        lo + BigInt::one()
    } else {
        lo.clone()
    };
    let mut cur = start;
    while cur <= *hi {
        if crate::cancel::is_cancelled() {
            return out;
        }
        if primep(&cur) {
            out.push(cur.clone());
        }
        cur += &two;
    }
    out
}
