//! Pure-Rust Galois Field (`GF(p^n)`) and Extension Field (`EF(q^m)`) arithmetic.
//!
//! Citations:
//! - Maxima 5.50: `src/numth.lisp` (`$gf_set_data`, `$gf_infolist`, `$gf_add`, `$gf_mult`,
//!   `$gf_inv`, `$gf_exp`, `$gf_index`, `$gf_primitive`, `$gf_irreducible`, `$gf_normal`,
//!   `$gf_normal_basis`, `$gf_minimal_poly`, `$gf_matmult`, `$gf_invert_by_lu`, `$ef_*`).
//! - ADR-0011: State lives inside caller-owned `Env`, zero global mutable state.

use crate::expr::Expr;
use crate::numth::ifactor::{ifactors, primep};
use crate::numth::modular::{chinese, inv_mod, zn_primroot};
use crate::rational::{BigRational, Rat};
use num_bigint::{BigInt, BigUint};
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::collections::HashMap;

/// Polynomial over `GF(p)`: index `k` is the coefficient of `x^k`, reduced to `[0, p-1]`,
/// trimmed so the leading coefficient is non-zero (`vec![]` represents `0`).
pub type FpPoly = Vec<BigInt>;

/// Trim trailing zeros from an `FpPoly`.
pub fn fp_trim(a: &mut FpPoly) {
    while a.last().is_some_and(Zero::is_zero) {
        a.pop();
    }
}

/// Degree of `a` (`None` for the zero polynomial).
pub fn fp_deg(a: &FpPoly) -> Option<usize> {
    if a.is_empty() {
        None
    } else {
        Some(a.len() - 1)
    }
}

/// Normalize every coefficient into `[0, p-1]` and trim.
pub fn fp_norm(mut a: FpPoly, p: &BigInt) -> FpPoly {
    for c in &mut a {
        *c = ((&*c % p) + p) % p;
    }
    fp_trim(&mut a);
    a
}

pub fn fp_is_zero(a: &FpPoly) -> bool {
    a.is_empty()
}

pub fn fp_is_one(a: &FpPoly) -> bool {
    a.len() == 1 && a[0].is_one()
}

pub fn fp_one() -> FpPoly {
    vec![BigInt::one()]
}

pub fn fp_x() -> FpPoly {
    vec![BigInt::zero(), BigInt::one()]
}

pub fn fp_add(a: &FpPoly, b: &FpPoly, p: &BigInt) -> FpPoly {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let ai = a.get(i).cloned().unwrap_or_else(BigInt::zero);
        let bi = b.get(i).cloned().unwrap_or_else(BigInt::zero);
        out.push((ai + bi) % p);
    }
    fp_trim(&mut out);
    out
}

pub fn fp_sub(a: &FpPoly, b: &FpPoly, p: &BigInt) -> FpPoly {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let ai = a.get(i).cloned().unwrap_or_else(BigInt::zero);
        let bi = b.get(i).cloned().unwrap_or_else(BigInt::zero);
        out.push(((ai - bi) % p + p) % p);
    }
    fp_trim(&mut out);
    out
}

pub fn fp_neg(a: &FpPoly, p: &BigInt) -> FpPoly {
    let mut out: FpPoly = a
        .iter()
        .map(|c| if c.is_zero() { BigInt::zero() } else { p - c })
        .collect();
    fp_trim(&mut out);
    out
}

pub fn fp_mul(a: &FpPoly, b: &FpPoly, p: &BigInt) -> FpPoly {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![BigInt::zero(); a.len() + b.len() - 1];
    for (i, ai) in a.iter().enumerate() {
        if ai.is_zero() {
            continue;
        }
        for (j, bj) in b.iter().enumerate() {
            if bj.is_zero() {
                continue;
            }
            out[i + j] = (&out[i + j] + ai * bj) % p;
        }
    }
    fp_trim(&mut out);
    out
}

/// Euclidean division `a = q * b + r` in `GF(p)[x]`.
pub fn fp_divrem(a: &FpPoly, b: &FpPoly, p: &BigInt) -> (FpPoly, FpPoly) {
    let Some(db) = fp_deg(b) else {
        return (Vec::new(), Vec::new());
    };
    let mut r = a.clone();
    fp_trim(&mut r);
    let Some(da) = fp_deg(&r) else {
        return (Vec::new(), Vec::new());
    };
    if da < db {
        return (Vec::new(), r);
    }
    let Some(lc_inv) = inv_mod(&b[db], p) else {
        return (Vec::new(), r);
    };
    let mut q = vec![BigInt::zero(); da - db + 1];
    while let Some(dr) = fp_deg(&r) {
        if dr < db {
            break;
        }
        let coeff = (&r[dr] * &lc_inv) % p;
        let shift = dr - db;
        q[shift] = coeff.clone();
        for (j, bj) in b.iter().enumerate() {
            if bj.is_zero() {
                continue;
            }
            let sub = (&coeff * bj) % p;
            r[j + shift] = ((&r[j + shift] - sub) % p + p) % p;
        }
        fp_trim(&mut r);
    }
    fp_trim(&mut q);
    (q, r)
}

pub fn fp_rem(a: &FpPoly, b: &FpPoly, p: &BigInt) -> FpPoly {
    fp_divrem(a, b, p).1
}

/// Make a non-zero polynomial monic over `GF(p)`.
pub fn fp_monic(a: &FpPoly, p: &BigInt) -> FpPoly {
    let Some(d) = fp_deg(a) else {
        return Vec::new();
    };
    if a[d].is_one() {
        return a.clone();
    }
    let Some(inv) = inv_mod(&a[d], p) else {
        return a.clone();
    };
    a.iter().map(|c| (c * &inv) % p).collect()
}

/// Monic GCD of two polynomials in `GF(p)[x]`.
pub fn fp_gcd(a: &FpPoly, b: &FpPoly, p: &BigInt) -> FpPoly {
    let mut x = a.clone();
    let mut y = b.clone();
    while !y.is_empty() {
        if crate::cancel::is_cancelled() {
            return fp_one();
        }
        let r = fp_rem(&x, &y, p);
        x = y;
        y = r;
    }
    fp_monic(&x, p)
}

/// Extended Euclidean algorithm in `GF(p)[x]`: returns `(u, v, g)` with `u*a + v*b = g`, monic `g`.
pub fn fp_gcdex(a: &FpPoly, b: &FpPoly, p: &BigInt) -> (FpPoly, FpPoly, FpPoly) {
    let mut old_r = a.clone();
    let mut r = b.clone();
    let mut old_s = fp_one();
    let mut s = Vec::new();
    let mut old_t = Vec::new();
    let mut t = fp_one();

    while !r.is_empty() {
        if crate::cancel::is_cancelled() {
            return (fp_one(), Vec::new(), fp_one());
        }
        let (q, rem) = fp_divrem(&old_r, &r, p);
        old_r = r;
        r = rem;
        let qs = fp_mul(&q, &s, p);
        let ns = fp_sub(&old_s, &qs, p);
        old_s = s;
        s = ns;
        let qt = fp_mul(&q, &t, p);
        let nt = fp_sub(&old_t, &qt, p);
        old_t = t;
        t = nt;
    }
    if let Some(d) = fp_deg(&old_r)
        && !old_r[d].is_one()
        && let Some(inv) = inv_mod(&old_r[d], p)
    {
        let scale = |poly: FpPoly| -> FpPoly { poly.into_iter().map(|c| (c * &inv) % p).collect() };
        return (scale(old_s), scale(old_t), scale(old_r));
    }
    (old_s, old_t, old_r)
}

/// Modular inverse of `a` modulo `modulus` in `GF(p)[x]`.
pub fn fp_invmod(a: &FpPoly, modulus: &FpPoly, p: &BigInt) -> Option<FpPoly> {
    if a.is_empty() {
        return None;
    }
    let (u, _, g) = fp_gcdex(a, modulus, p);
    if !fp_is_one(&g) {
        return None;
    }
    Some(fp_rem(&u, modulus, p))
}

/// Compute `base^exp mod modulus` in `GF(p)[x]` for `exp >= 0`.
pub fn fp_powmod(base: &FpPoly, exp: &BigUint, modulus: &FpPoly, p: &BigInt) -> FpPoly {
    if exp.is_zero() {
        return fp_one();
    }
    let mut result = fp_one();
    let mut b = fp_rem(base, modulus, p);
    let bits = exp.bits();
    for i in 0..bits {
        if crate::cancel::is_cancelled() {
            return result;
        }
        if exp.bit(i) {
            result = fp_rem(&fp_mul(&result, &b, p), modulus, p);
        }
        if i + 1 < bits {
            b = fp_rem(&fp_mul(&b, &b, p), modulus, p);
        }
    }
    result
}

/// Convert a non-negative integer `n` to a polynomial in radix `base` (`gf_n2p`).
pub fn n2p_base(mut n: BigUint, base: &BigUint) -> FpPoly {
    if n.is_zero() || base.is_zero() {
        return Vec::new();
    }
    let mut coeffs = Vec::new();
    while !n.is_zero() {
        let rem = &n % base;
        coeffs.push(BigInt::from(rem));
        n /= base;
    }
    fp_trim(&mut coeffs);
    coeffs
}

/// Convert a polynomial to its integer code in radix `base` (`gf_p2n`).
pub fn p2n_base(poly: &FpPoly, base: &BigUint) -> BigUint {
    let mut acc = BigUint::zero();
    for c in poly.iter().rev() {
        acc *= base;
        if let Some(u) = c.to_biguint() {
            acc += u;
        }
    }
    acc
}

/// Evaluate `poly` at `x` in `GF(p)`.
pub fn fp_eval(poly: &FpPoly, x: &BigInt, p: &BigInt) -> BigInt {
    let mut acc = BigInt::zero();
    for c in poly.iter().rev() {
        acc = (acc * x + c) % p;
    }
    ((acc % p) + p) % p
}

/// Rabin irreducibility test for a polynomial `f` over `GF(p)`.
pub fn fp_is_irreducible(f: &FpPoly, p: &BigInt) -> bool {
    let Some(n) = fp_deg(f) else {
        return false;
    };
    if n == 0 {
        return false;
    }
    if n == 1 {
        return true;
    }
    let fm = fp_monic(f, p);
    let Some(pu) = p.to_biguint() else {
        return false;
    };
    let x = fp_x();
    let mut h = x.clone();
    // Collect prime divisors of n
    let n_factors: Vec<usize> = ifactors(&BigInt::from(n as u64))
        .into_iter()
        .filter_map(|(q, _)| q.to_usize())
        .collect();

    let mut checks: Vec<usize> = n_factors.iter().map(|q| n / q).collect();
    checks.sort();
    checks.dedup();

    for k in 1..=n {
        if crate::cancel::is_cancelled() {
            return false;
        }
        h = fp_powmod(&h, &pu, &fm, p);
        if checks.contains(&k) {
            let diff = fp_sub(&h, &x, p);
            let g = fp_gcd(&diff, &fm, p);
            if !fp_is_one(&g) {
                return false;
            }
        }
    }
    h == x
}

/// Formal derivative `f'` in `GF(p)[x]`.
pub fn fp_deriv(f: &FpPoly, p: &BigInt) -> FpPoly {
    if f.len() <= 1 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(f.len() - 1);
    for (i, c) in f.iter().enumerate().skip(1) {
        out.push((c * BigInt::from(i as u64)) % p);
    }
    fp_trim(&mut out);
    out
}

/// Compute `p`-th root of a polynomial whose terms all have degree divisible by `p`.
fn fp_pth_root(f: &FpPoly, p_usize: usize) -> FpPoly {
    let mut out = Vec::new();
    let mut i = 0;
    while i < f.len() {
        out.push(f[i].clone());
        i += p_usize;
    }
    fp_trim(&mut out);
    out
}

/// Distinct-degree + equal-degree factorization of a monic polynomial over `GF(p)`.
pub fn fp_factor(f: &FpPoly, p: &BigInt) -> Vec<(FpPoly, u64)> {
    let f = fp_monic(f, p);
    if fp_deg(&f).is_none_or(|d| d == 0) {
        return Vec::new();
    }
    if fp_deg(&f) == Some(1) {
        return vec![(f, 1)];
    }
    // Square-free factorization (Yun's simplified algorithm for finite fields)
    let mut sqfree_parts: Vec<(FpPoly, u64)> = Vec::new();
    let mut f_cur = f;
    let mut mult = 1u64;
    let p_usize = p.to_usize();
    while fp_deg(&f_cur).is_some_and(|d| d > 0) {
        if crate::cancel::is_cancelled() {
            return sqfree_parts;
        }
        let fp = fp_deriv(&f_cur, p);
        let mut c = fp_gcd(&f_cur, &fp, p);
        let (mut w, _) = fp_divrem(&f_cur, &c, p);
        let mut i = 1u64;
        while fp_deg(&w).is_some_and(|d| d > 0) {
            if crate::cancel::is_cancelled() {
                return sqfree_parts;
            }
            let y = fp_gcd(&w, &c, p);
            let (z, _) = fp_divrem(&w, &y, p);
            if fp_deg(&z).is_some_and(|d| d > 0) {
                sqfree_parts.push((fp_monic(&z, p), i * mult));
            }
            w = y;
            let (next_c, _) = fp_divrem(&c, &w, p);
            c = next_c;
            i += 1;
        }
        f_cur = c;
        if fp_deg(&f_cur).is_some_and(|d| d > 0) {
            if let Some(pu) = p_usize {
                f_cur = fp_pth_root(&f_cur, pu);
                mult *= pu as u64;
            } else {
                break;
            }
        }
    }

    // DDF + EDF on each square-free part
    let Some(pu) = p.to_biguint() else {
        return sqfree_parts;
    };
    let mut result: Vec<(FpPoly, u64)> = Vec::new();
    for (part, e) in sqfree_parts {
        let mut rem = part;
        let mut h = fp_x();
        let mut d = 1usize;
        while let Some(dr) = fp_deg(&rem) {
            if dr < 2 * d {
                if dr > 0 {
                    result.push((fp_monic(&rem, p), e));
                }
                break;
            }
            h = fp_powmod(&h, &pu, &rem, p);
            let g = fp_gcd(&fp_sub(&h, &fp_x(), p), &rem, p);
            if let Some(dg) = fp_deg(&g)
                && dg > 0
            {
                for irr in fp_edf(&g, d, p, &pu) {
                    result.push((irr, e));
                }
                let (q, _) = fp_divrem(&rem, &g, p);
                rem = fp_monic(&q, p);
                h = fp_rem(&h, &rem, p);
            }
            d += 1;
        }
    }
    result
}

/// Equal-degree factorization (Cantor-Zassenhaus) for square-free `f` whose irreducible factors all have degree `d`.
fn fp_edf(f: &FpPoly, d: usize, p: &BigInt, pu: &BigUint) -> Vec<FpPoly> {
    let Some(df) = fp_deg(f) else {
        return Vec::new();
    };
    if df == d {
        return vec![fp_monic(f, p)];
    }
    let mut stack = vec![fp_monic(f, p)];
    let mut out = Vec::new();
    let p_is_2 = *p == BigInt::from(2u8);
    let q_pow = pu.pow(d as u32);
    let odd_exp = if p_is_2 {
        BigUint::zero()
    } else {
        (&q_pow - BigUint::one()) / BigUint::from(2u8)
    };
    let mut seed = 1u64;

    while let Some(cur) = stack.pop() {
        if crate::cancel::is_cancelled() {
            out.push(cur);
            continue;
        }
        let Some(dc) = fp_deg(&cur) else {
            continue;
        };
        if dc == d {
            out.push(fp_monic(&cur, p));
            continue;
        }
        let mut split = None;
        for _ in 0..64 {
            let mut a = Vec::new();
            let mut s = seed;
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let deg_a = 1 + ((s as usize) % dc.max(2));
            for _ in 0..=deg_a {
                s = s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let c = BigInt::from(s) % p;
                a.push(c);
            }
            fp_trim(&mut a);
            if fp_deg(&a).is_none_or(|da| da == 0) {
                continue;
            }
            let g1 = fp_gcd(&a, &cur, p);
            if let Some(dg) = fp_deg(&g1)
                && dg > 0
                && dg < dc
            {
                split = Some(g1);
                break;
            }
            let b = if p_is_2 {
                // Trace polynomial a + a^2 + a^4 + ... + a^(2^(d-1))
                let mut acc = a.clone();
                let mut term = a;
                for _ in 1..d {
                    term = fp_rem(&fp_mul(&term, &term, p), &cur, p);
                    acc = fp_add(&acc, &term, p);
                }
                acc
            } else {
                fp_sub(&fp_powmod(&a, &odd_exp, &cur, p), &fp_one(), p)
            };
            let g2 = fp_gcd(&b, &cur, p);
            if let Some(dg) = fp_deg(&g2)
                && dg > 0
                && dg < dc
            {
                split = Some(g2);
                break;
            }
        }
        if let Some(g) = split {
            let (q, _) = fp_divrem(&cur, &g, p);
            stack.push(fp_monic(&g, p));
            stack.push(fp_monic(&q, p));
        } else {
            out.push(cur);
        }
    }
    out
}

/// Active Galois Field state stored directly on `Env` (ADR-0011).
#[derive(Debug, Clone)]
pub struct GfState {
    pub p: BigInt,
    pub red: FpPoly,
    pub exp: usize,
    pub irred: bool,
    pub card: BigUint,
    pub ord: BigUint,
    pub ord_factors: Vec<(BigInt, u64)>,
    pub primitive: Option<FpPoly>,
    pub coeff_limit: u64,
}

impl GfState {
    /// Initialize `GF(p^n)` with optional reduction polynomial `red`.
    pub fn set_data(p: BigInt, red_opt: Option<FpPoly>, coeff_limit: u64) -> Result<Self, String> {
        if !primep(&p) {
            return Err(format!("gf_set_data: {p} is not prime"));
        }
        let red = match red_opt {
            Some(r) => fp_monic(&fp_norm(r, &p), &p),
            None => fp_x(),
        };
        let exp =
            fp_deg(&red).ok_or_else(|| "gf_set_data: reduction poly cannot be zero".to_string())?;
        if exp == 0 {
            return Err("gf_set_data: reduction poly must have degree >= 1".to_string());
        }
        let pu = p
            .to_biguint()
            .ok_or_else(|| "gf_set_data: invalid prime".to_string())?;
        let card = pu.pow(exp as u32);
        let irred = fp_is_irreducible(&red, &p);
        let ord = if irred {
            &card - BigUint::one()
        } else {
            let fs = fp_factor(&red, &p);
            let mut order = BigUint::one();
            for (fi, ei) in fs {
                let ni = fp_deg(&fi).unwrap_or(1) as u32;
                let q_ni = pu.pow(ni);
                let term = (&q_ni - BigUint::one()) * q_ni.pow((ei as u32).saturating_sub(1));
                order *= term;
            }
            order
        };
        let ord_factors = if irred && exp > 1 && exp <= 64 && ord.bits() <= 220 {
            factor_pm_minus_1(&pu, exp)
        } else if ord.bits() <= 96 {
            ifactors(&BigInt::from(ord.clone()))
        } else {
            Vec::new()
        };
        let mut state = Self {
            p,
            red,
            exp,
            irred,
            card,
            ord,
            ord_factors,
            primitive: None,
            coeff_limit,
        };
        if state.irred {
            state.primitive = state.find_primitive();
        }
        Ok(state)
    }

    pub fn inc(&self) -> BigUint {
        let lim = BigUint::from(self.coeff_limit);
        let pu = self.p.to_biguint().unwrap_or_else(BigUint::one);
        if pu < lim { pu } else { lim }
    }

    pub fn add(&self, a: &FpPoly, b: &FpPoly) -> FpPoly {
        fp_add(a, b, &self.p)
    }

    pub fn sub(&self, a: &FpPoly, b: &FpPoly) -> FpPoly {
        fp_sub(a, b, &self.p)
    }

    pub fn neg(&self, a: &FpPoly) -> FpPoly {
        fp_neg(a, &self.p)
    }

    pub fn mult(&self, a: &FpPoly, b: &FpPoly) -> FpPoly {
        fp_rem(&fp_mul(a, b, &self.p), &self.red, &self.p)
    }

    pub fn inv(&self, a: &FpPoly) -> Option<FpPoly> {
        let ar = fp_rem(a, &self.red, &self.p);
        fp_invmod(&ar, &self.red, &self.p)
    }

    pub fn exp_elem(&self, a: &FpPoly, e: &BigInt) -> Option<FpPoly> {
        let ar = fp_rem(a, &self.red, &self.p);
        if e.is_zero() {
            return Some(fp_one());
        }
        if e.is_positive() {
            let eu = e.to_biguint()?;
            Some(fp_powmod(&ar, &eu, &self.red, &self.p))
        } else {
            let inv = self.inv(&ar)?;
            let eu = (-e).to_biguint()?;
            Some(fp_powmod(&inv, &eu, &self.red, &self.p))
        }
    }

    pub fn is_primitive(&self, g: &FpPoly) -> bool {
        if !self.irred || g.is_empty() {
            return false;
        }
        let gr = fp_rem(g, &self.red, &self.p);
        if gr.is_empty() {
            return false;
        }
        let ord_bi = BigInt::from(self.ord.clone());
        for (q, _) in &self.ord_factors {
            if let Some(e) = (&ord_bi / q).to_biguint()
                && fp_is_one(&fp_powmod(&gr, &e, &self.red, &self.p))
            {
                return false;
            }
        }
        true
    }

    fn find_primitive(&self) -> Option<FpPoly> {
        if self.exp == 1 {
            let g = zn_primroot(&self.p)?;
            return Some(vec![g]);
        }
        if self.ord_factors.is_empty() {
            return None;
        }
        let inc = self.inc();
        let mut i = inc.clone();
        for _ in 0..5_000 {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let cand = n2p_base(i.clone(), &inc);
            if self.is_primitive(&cand) {
                return Some(cand);
            }
            i += BigUint::one();
        }
        None
    }

    /// Find the first irreducible monic polynomial of degree `n` over `GF(p)` using Maxima's search order.
    pub fn find_irreducible(p: &BigInt, n: usize, coeff_limit: u64) -> Option<FpPoly> {
        if n == 0 {
            return None;
        }
        if n == 1 {
            return Some(fp_x());
        }
        let pu = p.to_biguint()?;
        let lim = BigUint::from(coeff_limit);
        let inc = if pu < lim { pu } else { lim };
        let mut i = BigUint::one();
        for _ in 0..20_000 {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let mut f = n2p_base(i.clone(), &inc);
            if f.len() < n {
                f.resize(n, BigInt::zero());
            }
            f.push(BigInt::one());
            if fp_is_irreducible(&f, p) {
                return Some(f);
            }
            i += BigUint::one();
        }
        None
    }

    /// Minimal polynomial of `a` over `GF(p)` as a polynomial in `z`.
    pub fn minimal_poly(&self, a: &FpPoly) -> FpPoly {
        let pu = self.p.to_biguint().unwrap_or_else(BigUint::one);
        let mut cur = fp_rem(a, &self.red, &self.p);
        let mut orbit = vec![cur.clone()];
        for _ in 1..self.exp {
            if crate::cancel::is_cancelled() {
                break;
            }
            cur = fp_powmod(&cur, &pu, &self.red, &self.p);
            if cur == orbit[0] {
                break;
            }
            orbit.push(cur.clone());
        }
        // Build prod_{r in orbit} (z - r) where coefficients are elements of GF(p^n).
        let mut poly: Vec<FpPoly> = vec![fp_one()];
        for r in orbit {
            let neg_r = self.neg(&r);
            let mut next = vec![Vec::new(); poly.len() + 1];
            for (k, ck) in poly.iter().enumerate() {
                next[k + 1] = self.add(&next[k + 1], ck);
                let prod = self.mult(ck, &neg_r);
                next[k] = self.add(&next[k], &prod);
            }
            poly = next;
        }
        // Each coefficient is now a constant in GF(p).
        poly.into_iter()
            .map(|c| c.first().cloned().unwrap_or_else(BigInt::zero))
            .collect()
    }

    /// Discrete logarithm `x` with `g^x ≡ a` via Pohlig-Hellman + BSGS.
    pub fn index(&self, a: &FpPoly, g: &FpPoly) -> Option<BigInt> {
        let ar = fp_rem(a, &self.red, &self.p);
        let gr = fp_rem(g, &self.red, &self.p);
        if ar.is_empty() || gr.is_empty() {
            return None;
        }
        if fp_is_one(&ar) {
            return Some(BigInt::zero());
        }
        let ord_bi = BigInt::from(self.ord.clone());
        let mut rems = Vec::new();
        let mut mods = Vec::new();
        let g_inv = self.inv(&gr)?;

        for (q, e) in &self.ord_factors {
            let exp = u32::try_from(*e).ok()?;
            let qe = q.pow(exp);
            let alpha_exp = (&ord_bi / q).to_biguint()?;
            let alpha = fp_powmod(&gr, &alpha_exp, &self.red, &self.p);
            let mut xk = BigInt::zero();
            let mut q_pow = BigInt::one();
            for _ in 0..exp {
                let h_exp = (&ord_bi / (&q_pow * q)).to_biguint()?;
                let g_neg_xk = fp_powmod(&g_inv, &xk.to_biguint()?, &self.red, &self.p);
                let shifted = self.mult(&ar, &g_neg_xk);
                let beta = fp_powmod(&shifted, &h_exp, &self.red, &self.p);
                let d = self.gf_bsgs(&alpha, &beta, q)?;
                xk += &d * &q_pow;
                q_pow *= q;
            }
            rems.push(xk);
            mods.push(qe);
        }
        chinese(&rems, &mods)
    }

    fn gf_bsgs(&self, alpha: &FpPoly, beta: &FpPoly, order: &BigInt) -> Option<BigInt> {
        let m = order.sqrt() + BigInt::one();
        let m_usize = m.to_usize()?;
        if m_usize > 50_000 {
            return None;
        }
        let mut table: HashMap<FpPoly, usize> = HashMap::with_capacity(m_usize.min(50_000));
        let mut cur = fp_one();
        for j in 0..m_usize {
            if crate::cancel::is_cancelled() {
                return None;
            }
            table.entry(cur.clone()).or_insert(j);
            cur = self.mult(&cur, alpha);
        }
        let inv_alpha = self.inv(alpha)?;
        let factor = fp_powmod(&inv_alpha, &m.to_biguint()?, &self.red, &self.p);
        let mut gamma = beta.clone();
        for i in 0..m_usize {
            if crate::cancel::is_cancelled() {
                return None;
            }
            if let Some(&j) = table.get(&gamma) {
                return Some(BigInt::from(i) * &m + BigInt::from(j));
            }
            gamma = self.mult(&gamma, &factor);
        }
        None
    }

    /// Compute the normal basis matrix over `GF(p)`: column `j` holds coefficients of `elem^(p^j)`
    /// ordered from degree `n - 1` down to `0`.
    pub fn normal_basis_matrix(&self, elem: &FpPoly) -> Vec<Vec<FpPoly>> {
        let pu = self.p.to_biguint().unwrap_or_else(BigUint::one);
        let n = self.exp;
        let mut cols: Vec<FpPoly> = Vec::with_capacity(n);
        let mut cur = fp_rem(elem, &self.red, &self.p);
        cols.push(cur.clone());
        for _ in 1..n {
            if crate::cancel::is_cancelled() {
                break;
            }
            cur = fp_powmod(&cur, &pu, &self.red, &self.p);
            cols.push(cur.clone());
        }
        let mut mat = vec![vec![Vec::new(); n]; n];
        for (j, col) in cols.iter().enumerate() {
            for (row, mat_row) in mat.iter_mut().enumerate() {
                let deg = n - 1 - row;
                let c = col.get(deg).cloned().unwrap_or_else(BigInt::zero);
                if !c.is_zero() {
                    mat_row[j] = vec![c];
                }
            }
        }
        mat
    }

    /// Check whether `elem` generates a normal basis over `GF(p)`.
    pub fn is_normal(&self, elem: &FpPoly) -> bool {
        let mat = self.normal_basis_matrix(elem);
        !self.determinant(&mat).is_empty()
    }

    /// Find the first normal element using Maxima's search order.
    pub fn find_normal(&self) -> Option<FpPoly> {
        let inc = self.inc();
        let mut i = inc.clone();
        for _ in 0..5_000 {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let cand = n2p_base(i.clone(), &inc);
            if self.is_normal(&cand) {
                return Some(cand);
            }
            i += BigUint::one();
        }
        None
    }

    /// Compute normal basis representation `mi * coeffs(a)` over `GF(p)`.
    pub fn normal_basis_rep(&self, a: &FpPoly, mi: &[Vec<FpPoly>]) -> Option<Vec<BigInt>> {
        let n = self.exp;
        let ar = fp_rem(a, &self.red, &self.p);
        let mut out = Vec::with_capacity(n);
        for row in mi {
            let mut acc = BigInt::zero();
            for (j, mij) in row.iter().enumerate().take(n) {
                let deg = n - 1 - j;
                let aj = ar.get(deg).cloned().unwrap_or_else(BigInt::zero);
                let cij = mij.first().cloned().unwrap_or_else(BigInt::zero);
                acc = (acc + aj * cij) % &self.p;
            }
            out.push(((acc % &self.p) + &self.p) % &self.p);
        }
        Some(out)
    }

    /// Test whether `f` is a primitive polynomial of degree `n` over `GF(p)`.
    pub fn is_primitive_poly(f: &FpPoly, p: &BigInt) -> bool {
        let Some(n) = fp_deg(f) else {
            return false;
        };
        if n == 0 || !fp_is_irreducible(f, p) {
            return false;
        }
        if n == 1 {
            let c0 = f.first().cloned().unwrap_or_else(BigInt::zero);
            let root = ((p - &c0) % p + p) % p;
            return crate::numth::modular::zn_order(&root, p)
                .is_some_and(|ord| ord == p - BigInt::one());
        }
        let Some(pu) = p.to_biguint() else {
            return false;
        };
        let ord = pu.pow(n as u32) - BigUint::one();
        let factors = if ord.bits() <= 220 {
            factor_pm_minus_1(&pu, n)
        } else {
            return false;
        };
        let ord_bi = BigInt::from(ord);
        let fm = fp_monic(f, p);
        let x = fp_x();
        for (q, _) in factors {
            if let Some(e) = (&ord_bi / &q).to_biguint()
                && fp_is_one(&fp_powmod(&x, &e, &fm, p))
            {
                return false;
            }
        }
        true
    }

    /// Find the first primitive polynomial of degree `n` over `GF(p)`.
    pub fn find_primitive_poly(p: &BigInt, n: usize, coeff_limit: u64) -> Option<FpPoly> {
        let pu = p.to_biguint()?;
        let lim = BigUint::from(coeff_limit);
        let inc = if pu < lim { pu } else { lim };
        let mut i = BigUint::one();
        for _ in 0..20_000 {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let mut f = n2p_base(i.clone(), &inc);
            if f.len() < n {
                f.resize(n, BigInt::zero());
            }
            f.push(BigInt::one());
            if Self::is_primitive_poly(&f, p) {
                return Some(f);
            }
            i += BigUint::one();
        }
        None
    }

    /// Invert a square matrix over `GF(p^n)` via Gauss-Jordan elimination.
    #[allow(clippy::needless_range_loop)]
    pub fn invert_matrix(&self, mat: &[Vec<FpPoly>]) -> Option<Vec<Vec<FpPoly>>> {
        let n = mat.len();
        if n == 0 || mat.iter().any(|r| r.len() != n) {
            return None;
        }
        let mut aug: Vec<Vec<FpPoly>> = Vec::with_capacity(n);
        for (i, row) in mat.iter().enumerate() {
            let mut full = Vec::with_capacity(2 * n);
            for v in row {
                full.push(fp_rem(v, &self.red, &self.p));
            }
            for j in 0..n {
                full.push(if i == j { fp_one() } else { Vec::new() });
            }
            aug.push(full);
        }
        for k in 0..n {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let mut pivot_row = None;
            for (i, row) in aug.iter().enumerate().skip(k) {
                if !row[k].is_empty() && self.inv(&row[k]).is_some() {
                    pivot_row = Some(i);
                    break;
                }
            }
            let pr = pivot_row?;
            if pr != k {
                aug.swap(k, pr);
            }
            let inv = self.inv(&aug[k][k])?;
            for j in k..(2 * n) {
                let prod = self.mult(&aug[k][j], &inv);
                aug[k][j] = prod;
            }
            for i in 0..n {
                if i == k || aug[i][k].is_empty() {
                    continue;
                }
                let factor = aug[i][k].clone();
                for j in k..(2 * n) {
                    let sub = self.mult(&factor, &aug[k][j]);
                    aug[i][j] = self.sub(&aug[i][j], &sub);
                }
            }
        }
        Some(aug.into_iter().map(|row| row[n..].to_vec()).collect())
    }

    /// Determinant of a square matrix over `GF(p^n)`.
    #[allow(clippy::needless_range_loop)]
    pub fn determinant(&self, mat: &[Vec<FpPoly>]) -> FpPoly {
        let n = mat.len();
        if n == 0 || mat.iter().any(|r| r.len() != n) {
            return Vec::new();
        }
        let mut a: Vec<Vec<FpPoly>> = mat
            .iter()
            .map(|r| r.iter().map(|v| fp_rem(v, &self.red, &self.p)).collect())
            .collect();
        let mut det = fp_one();
        for k in 0..n {
            if crate::cancel::is_cancelled() {
                return Vec::new();
            }
            let mut pivot_row = None;
            for (i, row) in a.iter().enumerate().skip(k) {
                if !row[k].is_empty() && self.inv(&row[k]).is_some() {
                    pivot_row = Some(i);
                    break;
                }
            }
            let Some(pr) = pivot_row else {
                return Vec::new();
            };
            if pr != k {
                a.swap(k, pr);
                det = self.neg(&det);
            }
            let pivot = a[k][k].clone();
            det = self.mult(&det, &pivot);
            let Some(inv) = self.inv(&pivot) else {
                return Vec::new();
            };
            for i in (k + 1)..n {
                if a[i][k].is_empty() {
                    continue;
                }
                let factor = self.mult(&a[i][k], &inv);
                for j in k..n {
                    let sub = self.mult(&factor, &a[k][j]);
                    a[i][j] = self.sub(&a[i][j], &sub);
                }
            }
        }
        det
    }
}

/// Convert a symbolic polynomial expression in `var` into an `FpPoly` over `GF(p)`.
pub fn expr_to_fp_poly(expr: &Expr, var: &str, p: &BigInt) -> Option<FpPoly> {
    match expr {
        Expr::Const(r) if Rat::is_integer(r) => Some(fp_norm(vec![r.to_integer()], p)),
        Expr::Var(v) if v == var => Some(fp_x()),
        Expr::Neg(a) => Some(fp_neg(&expr_to_fp_poly(a, var, p)?, p)),
        Expr::Add(a, b) => Some(fp_add(
            &expr_to_fp_poly(a, var, p)?,
            &expr_to_fp_poly(b, var, p)?,
            p,
        )),
        Expr::Sub(a, b) => Some(fp_sub(
            &expr_to_fp_poly(a, var, p)?,
            &expr_to_fp_poly(b, var, p)?,
            p,
        )),
        Expr::Mul(a, b) => Some(fp_mul(
            &expr_to_fp_poly(a, var, p)?,
            &expr_to_fp_poly(b, var, p)?,
            p,
        )),
        Expr::Pow(base, exp) => {
            if let Expr::Const(r) = exp.as_ref()
                && Rat::is_integer(r)
                && !r.is_negative()
            {
                let k = r.to_integer().to_u32()?;
                let b = expr_to_fp_poly(base, var, p)?;
                let mut acc = fp_one();
                for _ in 0..k {
                    acc = fp_mul(&acc, &b, p);
                }
                return Some(acc);
            }
            None
        }
        _ => None,
    }
}

/// Factor `p^n - 1` using algebraic divisors `d | n` (`p^d - 1`) before Pollard-Rho.
fn factor_pm_minus_1(p: &BigUint, n: usize) -> Vec<(BigInt, u64)> {
    let mut parts: Vec<BigInt> = vec![BigInt::from(p.pow(n as u32) - BigUint::one())];
    for d in 1..n {
        if !n.is_multiple_of(d) {
            continue;
        }
        let sub = BigInt::from(p.pow(d as u32) - BigUint::one());
        let mut next = Vec::with_capacity(parts.len() + 1);
        for part in parts {
            let g = crate::numth::ifactor::gcd_bigint(&part, &sub);
            if g > BigInt::one() && g < part {
                next.push(part / &g);
                next.push(g);
            } else {
                next.push(part);
            }
        }
        parts = next;
    }
    let mut counts: std::collections::BTreeMap<BigInt, u64> = std::collections::BTreeMap::new();
    for part in parts {
        if part.bits() <= 80 {
            for (q, e) in ifactors(&part) {
                *counts.entry(q).or_insert(0) += e;
            }
        } else {
            *counts.entry(part).or_insert(0) += 1;
        }
    }
    counts.into_iter().collect()
}

/// Convert an `FpPoly` back to a symbolic [`Expr`] in `var` (descending degree order).
pub fn fp_poly_to_expr(poly: &FpPoly, var: &str) -> Expr {
    if poly.is_empty() {
        return Expr::int(0);
    }
    let mut terms: Vec<Expr> = Vec::new();
    for (deg, c) in poly.iter().enumerate().rev() {
        if c.is_zero() {
            continue;
        }
        let c_expr = Expr::constant(BigRational::from_integer(c.clone()));
        let term = if deg == 0 {
            c_expr
        } else if deg == 1 {
            if c.is_one() {
                Expr::var(var)
            } else {
                Expr::mul(c_expr, Expr::var(var))
            }
        } else {
            let xp = Expr::pow(Expr::var(var), Expr::int(deg as i64));
            if c.is_one() {
                xp
            } else {
                Expr::mul(c_expr, xp)
            }
        };
        terms.push(term);
    }
    let mut acc = terms.remove(0);
    for t in terms {
        acc = Expr::add(acc, t);
    }
    acc
}
