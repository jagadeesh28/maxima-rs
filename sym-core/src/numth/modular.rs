//! Modular arithmetic: `power_mod`, `inv_mod`, `chinese`, `zn_order`, `zn_primroot`.
//!
//! Citations:
//! - Maxima 5.50: `src/numth.lisp` (`$power_mod`, `$inv_mod`, `$chinese`, `$zn_order`, `$zn_primroot`).

use crate::numth::ifactor::{gcd_bigint, ifactors, mod_pow, totient};
use num_bigint::BigInt;
use num_traits::{One, Zero};

/// Extended Euclidean algorithm returning `(g, x, y)` such that `a*x + b*y = g`.
pub fn extended_gcd(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    let mut old_r = a.clone();
    let mut r = b.clone();
    let mut old_s = BigInt::one();
    let mut s = BigInt::zero();
    let mut old_t = BigInt::zero();
    let mut t = BigInt::one();

    while !r.is_zero() {
        let q = &old_r / &r;
        let next_r = &old_r - &q * &r;
        old_r = r;
        r = next_r;
        let next_s = &old_s - &q * &s;
        old_s = s;
        s = next_s;
        let next_t = &old_t - &q * &t;
        old_t = t;
        t = next_t;
    }
    (old_r, old_s, old_t)
}

/// Modular multiplicative inverse of `a` modulo `m`, if `gcd(a, m) == 1`.
///
/// Maxima `src/numth.lisp` (`$inv_mod`).
pub fn inv_mod(a: &BigInt, m: &BigInt) -> Option<BigInt> {
    if *m <= BigInt::zero() {
        return None;
    }
    let (g, x, _) = extended_gcd(a, m);
    if !g.is_one() && g != -BigInt::one() {
        return None;
    }
    let inv = if g.is_one() { x } else { -x };
    Some(((inv % m) + m) % m)
}

/// Compute `a^n mod m` supporting negative exponents via [`inv_mod`].
///
/// Maxima `src/numth.lisp` (`$power_mod`).
pub fn power_mod(a: &BigInt, n: &BigInt, m: &BigInt) -> Option<BigInt> {
    if *m <= BigInt::zero() {
        return None;
    }
    if *n >= BigInt::zero() {
        Some(mod_pow(a, n, m))
    } else {
        let inv = inv_mod(a, m)?;
        Some(mod_pow(&inv, &(-n), m))
    }
}

/// Solve a system of congruences `x ≡ r_i (mod m_i)` via the Chinese Remainder Theorem.
///
/// Maxima `src/numth.lisp` (`$chinese`).
pub fn chinese(remainders: &[BigInt], moduli: &[BigInt]) -> Option<BigInt> {
    if remainders.is_empty() || remainders.len() != moduli.len() {
        return None;
    }
    let mut x = BigInt::zero();
    let mut m = BigInt::one();
    for (r, modulus) in remainders.iter().zip(moduli.iter()) {
        if *modulus <= BigInt::zero() {
            return None;
        }
        let g = gcd_bigint(&m, modulus);
        let diff = r - &x;
        if (&diff % &g) != BigInt::zero() {
            return None;
        }
        let m_div_g = &m / &g;
        let mod_div_g = modulus / &g;
        let inv = inv_mod(&m_div_g, &mod_div_g)?;
        let k = ((&diff / &g) * inv) % &mod_div_g;
        x = &x + &m * k;
        m = &m * &mod_div_g;
        x = ((&x % &m) + &m) % &m;
    }
    Some(x)
}

/// Multiplicative order of `a` modulo `n` (smallest positive `k` with `a^k ≡ 1 (mod n)`).
///
/// Maxima `src/numth.lisp` (`$zn_order`).
pub fn zn_order(a: &BigInt, n: &BigInt) -> Option<BigInt> {
    if *n <= BigInt::one() {
        return None;
    }
    if !gcd_bigint(a, n).is_one() {
        return None;
    }
    let mut order = totient(n);
    let factors = ifactors(&order);
    for (p, _) in factors {
        while (&order % &p).is_zero() {
            let candidate = &order / &p;
            if mod_pow(a, &candidate, n).is_one() {
                order = candidate;
            } else {
                break;
            }
        }
    }
    Some(order)
}

/// Smallest primitive root modulo `n`, if one exists.
///
/// Maxima `src/numth.lisp` (`$zn_primroot`).
pub fn zn_primroot(n: &BigInt) -> Option<BigInt> {
    let one = BigInt::one();
    let two = BigInt::from(2u8);
    if *n < two {
        return None;
    }
    if *n == two {
        return Some(one);
    }
    if *n == BigInt::from(4u8) {
        return Some(BigInt::from(3u8));
    }
    // Primitive roots exist iff n is 1, 2, 4, p^k, or 2*p^k for odd prime p.
    let factors = ifactors(n);
    let has_primroot = match factors.len() {
        1 => factors[0].0 > two,
        2 => factors[0].0 == two && factors[0].1 == 1 && factors[1].0 > two,
        _ => false,
    };
    if !has_primroot {
        return None;
    }
    let phi = totient(n);
    let phi_factors: Vec<BigInt> = ifactors(&phi).into_iter().map(|(p, _)| p).collect();
    let mut g = two;
    while g < *n {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if gcd_bigint(&g, n).is_one() {
            let is_root = phi_factors
                .iter()
                .all(|p| !mod_pow(&g, &(&phi / p), n).is_one());
            if is_root {
                return Some(g);
            }
        }
        g += &one;
    }
    None
}

/// Multiplicative order of `a` modulo `n` given the factorization of `totient(n)`.
pub fn zn_order_with_factors(a: &BigInt, n: &BigInt, factors: &[(BigInt, u64)]) -> Option<BigInt> {
    if *n <= BigInt::one() || !gcd_bigint(a, n).is_one() {
        return None;
    }
    let mut order = BigInt::one();
    for (p, e) in factors {
        if let Ok(exp) = u32::try_from(*e) {
            order *= p.pow(exp);
        } else {
            return None;
        }
    }
    for (p, _) in factors {
        while (&order % p).is_zero() {
            let candidate = &order / p;
            if mod_pow(a, &candidate, n).is_one() {
                order = candidate;
            } else {
                break;
            }
        }
    }
    Some(order)
}

/// Test whether `g` is a primitive root modulo `n` using precomputed factorization of `totient(n)`.
pub fn zn_primroot_p_with_factors(g: &BigInt, n: &BigInt, factors: &[(BigInt, u64)]) -> bool {
    if *n < BigInt::from(2u8) {
        return false;
    }
    if *n == BigInt::from(2u8) {
        return !gcd_bigint(g, n).is_zero();
    }
    if !gcd_bigint(g, n).is_one() {
        return false;
    }
    let mut phi = BigInt::one();
    for (p, e) in factors {
        if let Ok(exp) = u32::try_from(*e) {
            phi *= p.pow(exp);
        } else {
            return false;
        }
    }
    let g_mod = ((g % n) + n) % n;
    factors
        .iter()
        .all(|(p, _)| !mod_pow(&g_mod, &(&phi / p), n).is_one())
}

/// Smallest primitive root modulo `n` given precomputed factorization of `totient(n)`.
pub fn zn_primroot_with_factors(n: &BigInt, factors: &[(BigInt, u64)]) -> Option<BigInt> {
    let one = BigInt::one();
    let two = BigInt::from(2u8);
    if *n < two {
        return None;
    }
    if *n == two {
        return Some(one);
    }
    let mut phi = BigInt::one();
    for (p, e) in factors {
        let exp = u32::try_from(*e).ok()?;
        phi *= p.pow(exp);
    }
    let mut g = two;
    while g < *n {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if gcd_bigint(&g, n).is_one()
            && factors
                .iter()
                .all(|(p, _)| !mod_pow(&g, &(&phi / p), n).is_one())
        {
            return Some(g);
        }
        g += &one;
    }
    None
}

/// Baby-step giant-step discrete logarithm in a subgroup of order `order`.
fn bsgs(alpha: &BigInt, beta: &BigInt, p: &BigInt, order: &BigInt) -> Option<BigInt> {
    use num_traits::ToPrimitive;
    use std::collections::HashMap;
    let m = order.sqrt() + BigInt::one();
    let m_usize = m.to_usize()?;
    if m_usize > 2_000_000 {
        return None;
    }
    let mut table = HashMap::with_capacity(m_usize.min(100_000));
    let mut cur = BigInt::one();
    for j in 0..m_usize {
        if crate::cancel::is_cancelled() {
            return None;
        }
        table.entry(cur.clone()).or_insert(j);
        cur = (&cur * alpha) % p;
    }
    let inv_alpha = inv_mod(alpha, p)?;
    let factor = mod_pow(&inv_alpha, &m, p);
    let mut gamma = ((beta % p) + p) % p;
    for i in 0..m_usize {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if let Some(&j) = table.get(&gamma) {
            return Some(BigInt::from(i) * &m + BigInt::from(j));
        }
        gamma = (&gamma * &factor) % p;
    }
    None
}

/// Discrete logarithm `x` such that `g^x ≡ a (mod p)` via Pohlig-Hellman + BSGS.
pub fn zn_log_with_factors(
    a: &BigInt,
    g: &BigInt,
    p: &BigInt,
    factors: &[(BigInt, u64)],
) -> Option<BigInt> {
    let order = zn_order_with_factors(g, p, factors)?;
    let ord_factors = ifactors(&order);
    let mut rems = Vec::new();
    let mut mods = Vec::new();
    for (q, e) in ord_factors {
        let exp = u32::try_from(e).ok()?;
        let qe = q.pow(exp);
        let q_sub = &order / &q;
        let alpha = mod_pow(g, &q_sub, p);
        let mut xk = BigInt::zero();
        let mut q_pow = BigInt::one();
        let g_inv = inv_mod(g, p)?;
        for _ in 0..exp {
            let h_exp = &order / (&q_pow * &q);
            let shifted = (a * mod_pow(&g_inv, &xk, p)) % p;
            let beta = mod_pow(&shifted, &h_exp, p);
            let d = bsgs(&alpha, &beta, p, &q)?;
            xk += &d * &q_pow;
            q_pow *= &q;
        }
        rems.push(xk);
        mods.push(qe);
    }
    chinese(&rems, &mods)
}

/// Exact determinant of a square matrix modulo `p` via Gaussian elimination.
///
/// Maxima `src/numth.lisp` (`$zn_determinant`).
pub fn zn_determinant(mat: &[Vec<BigInt>], p: &BigInt) -> BigInt {
    let n = mat.len();
    if n == 0 || *p <= BigInt::one() {
        return BigInt::zero();
    }
    let mut a: Vec<Vec<BigInt>> = mat
        .iter()
        .map(|row| row.iter().map(|v| ((v % p) + p) % p).collect())
        .collect();
    if a.iter().any(|row| row.len() != n) {
        return BigInt::zero();
    }
    let mut det = BigInt::one();
    for k in 0..n {
        if crate::cancel::is_cancelled() {
            return BigInt::zero();
        }
        let mut pivot_row = None;
        for (i, row) in a.iter().enumerate().skip(k) {
            if !row[k].is_zero() && gcd_bigint(&row[k], p).is_one() {
                pivot_row = Some(i);
                break;
            }
        }
        let Some(pr) = pivot_row else {
            return BigInt::zero();
        };
        if pr != k {
            a.swap(k, pr);
            det = (p - &det) % p;
        }
        let pivot = a[k][k].clone();
        det = (&det * &pivot) % p;
        let Some(inv) = inv_mod(&pivot, p) else {
            return BigInt::zero();
        };
        #[allow(clippy::needless_range_loop)]
        for i in (k + 1)..n {
            if a[i][k].is_zero() {
                continue;
            }
            let factor = (&a[i][k] * &inv) % p;
            for j in k..n {
                let sub = (&factor * &a[k][j]) % p;
                a[i][j] = ((&a[i][j] - sub) % p + p) % p;
            }
        }
    }
    ((det % p) + p) % p
}

/// Invert a square matrix modulo `p` via Gauss-Jordan elimination.
///
/// Returns `None` if the matrix is singular modulo `p`.
/// Maxima `src/numth.lisp` (`$zn_invert_by_lu`).
pub fn zn_invert_by_lu(mat: &[Vec<BigInt>], p: &BigInt) -> Option<Vec<Vec<BigInt>>> {
    let n = mat.len();
    if n == 0 || *p <= BigInt::one() {
        return None;
    }
    if mat.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut aug: Vec<Vec<BigInt>> = Vec::with_capacity(n);
    for (i, row) in mat.iter().enumerate() {
        let mut full = Vec::with_capacity(2 * n);
        for v in row {
            full.push(((v % p) + p) % p);
        }
        for j in 0..n {
            full.push(if i == j {
                BigInt::one()
            } else {
                BigInt::zero()
            });
        }
        aug.push(full);
    }
    for k in 0..n {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let mut pivot_row = None;
        for (i, row) in aug.iter().enumerate().skip(k) {
            if !row[k].is_zero() && gcd_bigint(&row[k], p).is_one() {
                pivot_row = Some(i);
                break;
            }
        }
        let pr = pivot_row?;
        if pr != k {
            aug.swap(k, pr);
        }
        let inv = inv_mod(&aug[k][k], p)?;
        #[allow(clippy::needless_range_loop)]
        for j in k..(2 * n) {
            aug[k][j] = (&aug[k][j] * &inv) % p;
        }
        #[allow(clippy::needless_range_loop)]
        for i in 0..n {
            if i == k || aug[i][k].is_zero() {
                continue;
            }
            let factor = aug[i][k].clone();
            for j in k..(2 * n) {
                let sub = (&factor * &aug[k][j]) % p;
                aug[i][j] = ((&aug[i][j] - sub) % p + p) % p;
            }
        }
    }
    Some(aug.into_iter().map(|row| row[n..].to_vec()).collect())
}
