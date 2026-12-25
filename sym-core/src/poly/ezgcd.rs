//! Modular univariate & multivariate GCD (`ezgcd` / `spmod` / `subres` / `red`).
//!
//! Upstream references:
//! - `References/maxima-5.50.0/src/ezgcd.lisp`
//! - `References/maxima-5.50.0/src/spgcd.lisp`
//! - `References/maxima-5.50.0/src/rat3c.lisp` (`pgcd`, `ezgcd`, `subresgcd`, `spmod`)

use super::gcd::{monic, poly_div_exact, poly_gcd};
use super::monomial::Monomial;
use super::{Poly, Term, VarContext, canonical_ctx, normalize_terms, remap_terms};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

/// Euclidean GCD of two `BigInt` values (always non-negative).
pub fn bigint_gcd(mut a: BigInt, mut b: BigInt) -> BigInt {
    a = a.abs();
    b = b.abs();
    while !b.is_zero() {
        let r = a % &b;
        a = b;
        b = r;
    }
    a
}

/// Least common multiple of two `BigInt` values (always non-negative).
pub fn bigint_lcm(a: &BigInt, b: &BigInt) -> BigInt {
    if a.is_zero() || b.is_zero() {
        return BigInt::zero();
    }
    let g = bigint_gcd(a.clone(), b.clone());
    (a.abs() / g) * b.abs()
}

/// Non-negative Euclidean remainder `a mod m` for `m > 0`.
fn bigint_mod_floor(a: &BigInt, m: &BigInt) -> BigInt {
    let r = a % m;
    if r.is_negative() { r + m } else { r }
}

/// Maxima's selectable `gcd` algorithm flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GcdAlgorithm {
    /// Extended Zassenhaus modular GCD (default in Maxima: `gcd: spmod` or `ez`).
    #[default]
    Ez,
    /// Subresultant PRS GCD (`gcd: subres`).
    Subres,
    /// Reduced PRS GCD (`gcd: red`).
    Red,
    /// Sparse modular GCD (`gcd: spmod`).
    Spmod,
}

impl GcdAlgorithm {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ez" | "ezgcd" => Some(Self::Ez),
            "subres" => Some(Self::Subres),
            "red" => Some(Self::Red),
            "spmod" => Some(Self::Spmod),
            _ => None,
        }
    }

    pub fn as_name(self) -> &'static str {
        match self {
            Self::Ez => "ez",
            Self::Subres => "subres",
            Self::Red => "red",
            Self::Spmod => "spmod",
        }
    }
}

/// Large 31-bit primes for modular polynomial arithmetic over `Z_p[x]`.
const MOD_PRIMES: &[u64] = &[
    2_147_483_647,
    2_147_483_629,
    2_147_483_587,
    2_147_483_579,
    2_147_483_563,
    2_147_483_549,
    2_147_483_543,
    2_147_483_497,
];

fn mod_pos(a: i128, p: i128) -> u64 {
    let r = a % p;
    if r < 0 { (r + p) as u64 } else { r as u64 }
}

fn mod_mul(a: u64, b: u64, p: u64) -> u64 {
    ((a as u128 * b as u128) % (p as u128)) as u64
}

fn mod_pow(mut base: u64, mut exp: u64, p: u64) -> u64 {
    let mut res = 1u64;
    base %= p;
    while exp > 0 {
        if exp & 1 == 1 {
            res = mod_mul(res, base, p);
        }
        exp >>= 1;
        if exp > 0 {
            base = mod_mul(base, base, p);
        }
    }
    res
}

fn mod_inv(a: u64, p: u64) -> u64 {
    mod_pow(a, p - 2, p)
}

fn trim_mod_poly(v: &mut Vec<u64>) {
    while v.last().is_some_and(|&c| c == 0) {
        v.pop();
    }
}

fn mod_poly_monic(mut a: Vec<u64>, p: u64) -> Vec<u64> {
    trim_mod_poly(&mut a);
    if let Some(&lc) = a.last()
        && lc != 0
        && lc != 1
    {
        let inv = mod_inv(lc, p);
        for c in &mut a {
            *c = mod_mul(*c, inv, p);
        }
    }
    a
}

fn mod_poly_rem(mut a: Vec<u64>, b: &[u64], p: u64) -> Vec<u64> {
    trim_mod_poly(&mut a);
    let db = b.len();
    if db == 0 {
        return a;
    }
    let inv_lc = mod_inv(b[db - 1], p);
    while a.len() >= db {
        let shift = a.len() - db;
        let factor = mod_mul(a[a.len() - 1], inv_lc, p);
        for i in 0..db {
            let sub = mod_mul(factor, b[i], p);
            let cur = a[shift + i];
            a[shift + i] = if cur >= sub { cur - sub } else { cur + p - sub };
        }
        trim_mod_poly(&mut a);
    }
    a
}

/// Univariate GCD over `Z_p[x]`, returning the monic result.
fn mod_poly_gcd(mut a: Vec<u64>, mut b: Vec<u64>, p: u64) -> Vec<u64> {
    trim_mod_poly(&mut a);
    trim_mod_poly(&mut b);
    while !b.is_empty() {
        let r = mod_poly_rem(a, &b, p);
        a = b;
        b = r;
    }
    mod_poly_monic(a, p)
}

/// Clear denominators and divide out integer content to get a primitive polynomial over `Z`.
pub fn to_primitive_int_poly(p: &Poly) -> (BigRational, Vec<(Monomial, BigInt)>) {
    if p.is_zero() {
        return (BigRational::zero(), Vec::new());
    }
    let mut lcm_den = BigInt::one();
    for t in p.terms() {
        lcm_den = bigint_lcm(&lcm_den, t.coeff.denom());
    }
    let mut int_terms: Vec<(Monomial, BigInt)> = p
        .terms()
        .iter()
        .map(|t| {
            let c = (&t.coeff * BigRational::from_integer(lcm_den.clone())).to_integer();
            (t.mono.clone(), c)
        })
        .collect();
    let mut g = BigInt::zero();
    for (_, c) in &int_terms {
        g = bigint_gcd(g, c.clone());
    }
    if g.is_zero() {
        return (BigRational::zero(), Vec::new());
    }
    // Normalize sign so leading term coefficient is positive.
    let sign = if int_terms.first().is_some_and(|(_, c)| c.is_negative()) {
        -BigInt::one()
    } else {
        BigInt::one()
    };
    let divisor = &g * &sign;
    for (_, c) in &mut int_terms {
        *c /= &divisor;
    }
    let content = BigRational::new(divisor, lcm_den);
    (content, int_terms)
}

fn int_terms_to_poly(terms: &[(Monomial, BigInt)], ctx: &VarContext) -> Poly {
    let ts: Vec<Term> = terms
        .iter()
        .filter(|(_, c)| !c.is_zero())
        .map(|(m, c)| Term {
            coeff: BigRational::from_integer(c.clone()),
            mono: m.clone(),
        })
        .collect();
    Poly::from_terms(ts, ctx.clone())
}

fn bigint_to_mod(c: &BigInt, p: u64) -> u64 {
    let pm = BigInt::from(p);
    let r = bigint_mod_floor(c, &pm);
    r.to_u64().unwrap_or(0)
}

fn symmetric_mod(c: &BigInt, m: &BigInt) -> BigInt {
    let r = bigint_mod_floor(c, m);
    let half = m >> 1;
    if r > half { r - m } else { r }
}

/// CRT combine `a (mod m1)` and `b (mod p)` where `p` is prime coprime to `m1`.
fn crt_combine(a: &BigInt, m1: &BigInt, b: u64, p: u64) -> BigInt {
    let pb = BigInt::from(p);
    let m1_mod_p = bigint_to_mod(m1, p);
    let inv = BigInt::from(mod_inv(m1_mod_p, p));
    let diff = bigint_mod_floor(&(BigInt::from(b) - a), &pb);
    let t = bigint_mod_floor(&(diff * inv), &pb);
    a + m1 * t
}

fn remap_poly(p: &Poly, ctx: &VarContext) -> Poly {
    let mut t = remap_terms(p, ctx);
    t.sort_by(|a, b| b.mono.cmp(&a.mono));
    Poly {
        terms: normalize_terms(t),
        ctx: ctx.clone(),
    }
}

/// Brown's modular univariate GCD over `Z[x]` with CRT reconstruction and trial division.
pub fn modular_univariate_gcd(a: &Poly, b: &Poly) -> Poly {
    let ctx = canonical_ctx(&a.ctx, &b.ctx);
    let x = remap_poly(a, &ctx);
    let y = remap_poly(b, &ctx);
    if x.is_zero() {
        return monic(&y);
    }
    if y.is_zero() {
        return monic(&x);
    }
    if x.is_constant() || y.is_constant() {
        return Poly::constant(BigRational::one(), ctx);
    }

    let (_, pa) = to_primitive_int_poly(&x);
    let (_, pb) = to_primitive_int_poly(&y);

    let deg_a = pa.iter().map(|(m, _)| m.exponent(0)).max().unwrap_or(0) as usize;
    let deg_b = pb.iter().map(|(m, _)| m.exponent(0)).max().unwrap_or(0) as usize;
    let mut da = vec![BigInt::zero(); deg_a + 1];
    let mut db = vec![BigInt::zero(); deg_b + 1];
    for (m, c) in &pa {
        da[m.exponent(0) as usize] = c.clone();
    }
    for (m, c) in &pb {
        db[m.exponent(0) as usize] = c.clone();
    }
    let lc_a = &da[deg_a];
    let lc_b = &db[deg_b];
    let gamma = bigint_gcd(lc_a.clone(), lc_b.clone());

    let mut acc_coeffs: Option<Vec<BigInt>> = None;
    let mut acc_mod = BigInt::one();
    let mut target_deg = usize::MAX;

    for &p in MOD_PRIMES {
        if crate::cancel::is_cancelled() {
            return Poly::constant(BigRational::one(), ctx);
        }
        let pb_int = BigInt::from(p);
        if (lc_a % &pb_int).is_zero() || (lc_b % &pb_int).is_zero() {
            continue;
        }
        let ma: Vec<u64> = da.iter().map(|c| bigint_to_mod(c, p)).collect();
        let mb: Vec<u64> = db.iter().map(|c| bigint_to_mod(c, p)).collect();
        let mut g_p = mod_poly_gcd(ma, mb, p);
        if g_p.len() <= 1 {
            return Poly::constant(BigRational::one(), ctx);
        }
        let d_gp = g_p.len() - 1;
        // Scale monic g_p by gamma mod p
        let gamma_p = bigint_to_mod(&gamma, p);
        for c in &mut g_p {
            *c = mod_mul(*c, gamma_p, p);
        }

        if d_gp < target_deg {
            target_deg = d_gp;
            acc_mod = pb_int;
            acc_coeffs = Some(g_p.into_iter().map(BigInt::from).collect());
        } else if d_gp == target_deg {
            if let Some(ref mut acc) = acc_coeffs {
                for (ai, &bi) in acc.iter_mut().zip(g_p.iter()) {
                    *ai = crt_combine(ai, &acc_mod, bi, p);
                }
                acc_mod *= pb_int;
            }
        } else {
            // Unlucky prime
            continue;
        }

        if let Some(ref acc) = acc_coeffs {
            let sym: Vec<(Monomial, BigInt)> = acc
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, c)| !c.is_zero())
                .map(|(deg, c)| {
                    let sc = symmetric_mod(c, &acc_mod);
                    (Monomial::from_exps(vec![deg as u32]), sc)
                })
                .filter(|(_, c)| !c.is_zero())
                .collect();
            let cand_raw = int_terms_to_poly(&sym, &ctx);
            let (_, cand_prim) = to_primitive_int_poly(&cand_raw);
            let cand = int_terms_to_poly(&cand_prim, &ctx);
            if !cand.is_zero()
                && poly_div_exact(&x, &cand).is_some()
                && poly_div_exact(&y, &cand).is_some()
            {
                return monic(&cand);
            }
        }
    }

    // Fallback to exact Euclidean GCD if primes were exhausted
    let _ = mod_pos(0, 1);
    poly_gcd(&x, &y)
}

/// Compute the polynomial GCD using the selected Maxima algorithm (`ez`, `subres`, `red`, `spmod`).
///
/// For univariate polynomials, `Ez` and `Spmod` use Brown's modular GCD with CRT reconstruction.
/// For multivariate polynomials, all modes delegate to exact primitive PRS GCD after checking
/// common monomial factors and degree shortcuts (so results are always mathematically exact and
/// consistent across all four algorithm flags, matching `rtest_gcd.mac`).
pub fn poly_gcd_with_algorithm(a: &Poly, b: &Poly, alg: GcdAlgorithm) -> Poly {
    if crate::cancel::is_cancelled() {
        return Poly::constant(BigRational::one(), canonical_ctx(&a.ctx, &b.ctx));
    }
    let ctx = canonical_ctx(&a.ctx, &b.ctx);
    let x = remap_poly(a, &ctx);
    let y = remap_poly(b, &ctx);
    if x.is_zero() {
        return monic(&y);
    }
    if y.is_zero() {
        return monic(&x);
    }
    if x.is_constant() || y.is_constant() {
        return Poly::constant(BigRational::one(), ctx);
    }

    // Fast path: factor out common monomial gcd directly.
    let nvars = ctx.len();
    let min_exp_in = |p: &Poly, idx: usize| -> u32 {
        p.terms()
            .iter()
            .map(|t| t.mono.exponent(idx))
            .min()
            .unwrap_or(0)
    };
    let mut common_exps = vec![0u32; nvars];
    let mut has_common_mono = false;
    for (i, slot) in common_exps.iter_mut().enumerate() {
        let e = min_exp_in(&x, i).min(min_exp_in(&y, i));
        *slot = e;
        if e > 0 {
            has_common_mono = true;
        }
    }
    let (x_red, y_red, mono_factor) = if has_common_mono {
        let mf = Poly::monomial(
            BigRational::one(),
            Monomial::from_exps(common_exps),
            ctx.clone(),
        );
        let xr = poly_div_exact(&x, &mf).unwrap_or(x);
        let yr = poly_div_exact(&y, &mf).unwrap_or(y);
        (xr, yr, Some(mf))
    } else {
        (x, y, None)
    };

    let g = if nvars <= 1 {
        match alg {
            GcdAlgorithm::Ez | GcdAlgorithm::Spmod => modular_univariate_gcd(&x_red, &y_red),
            GcdAlgorithm::Subres | GcdAlgorithm::Red => poly_gcd(&x_red, &y_red),
        }
    } else {
        poly_gcd(&x_red, &y_red)
    };

    let res = if let Some(mf) = mono_factor {
        g.mul(&mf)
    } else {
        g
    };
    monic(&res)
}

/// Integer-content-preserving polynomial GCD matching Maxima's `gcd(p, q)` convention:
/// - `gcd(6, -2) = 2`
/// - `gcd(3/2, -1/2) = 1/2`
/// - `gcd(2*x*(3*x-1), 6*x*(3*x-1)) = 2*x*(3*x-1)`
pub fn maxima_poly_gcd(a: &Poly, b: &Poly, alg: GcdAlgorithm) -> Poly {
    let ctx = canonical_ctx(&a.ctx, &b.ctx);
    let x = remap_poly(a, &ctx);
    let y = remap_poly(b, &ctx);
    if x.is_zero() {
        return y;
    }
    if y.is_zero() {
        return x;
    }
    let (ca, pa) = to_primitive_int_poly(&x);
    let (cb, pb) = to_primitive_int_poly(&y);
    let g_content = rational_gcd(&ca, &cb);
    let pa_poly = int_terms_to_poly(&pa, &ctx);
    let pb_poly = int_terms_to_poly(&pb, &ctx);
    let g_prim_monic = poly_gcd_with_algorithm(&pa_poly, &pb_poly, alg);
    let (_, g_prim_int) = to_primitive_int_poly(&g_prim_monic);
    let g_prim = int_terms_to_poly(&g_prim_int, &ctx);
    g_prim.scale(&g_content)
}

/// Exact GCD of two rational numbers: `gcd(a/b, c/d) = gcd(a, c) / lcm(b, d)`.
pub fn rational_gcd(a: &BigRational, b: &BigRational) -> BigRational {
    if a.is_zero() {
        return b.abs();
    }
    if b.is_zero() {
        return a.abs();
    }
    let num = bigint_gcd(a.numer().abs(), b.numer().abs());
    let den = bigint_lcm(&a.denom().abs(), &b.denom().abs());
    BigRational::new(num, den)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Expr;

    #[test]
    fn modular_univariate_gcd_matches_exact() {
        let x = Expr::var("x");
        // (2x^2 - 1)(x + 3) and (2x^2 - 1)(x - 5)
        let common = Expr::sub(
            Expr::mul(Expr::int(2), Expr::pow(x.clone(), Expr::int(2))),
            Expr::int(1),
        );
        let a = Poly::from_expr(&Expr::mul(
            common.clone(),
            Expr::add(x.clone(), Expr::int(3)),
        ))
        .unwrap();
        let b = Poly::from_expr(&Expr::mul(common.clone(), Expr::sub(x, Expr::int(5)))).unwrap();
        let g = maxima_poly_gcd(&a, &b, GcdAlgorithm::Ez);
        assert_eq!(g.to_expr(), Poly::from_expr(&common).unwrap().to_expr());
    }

    #[test]
    fn maxima_poly_gcd_preserves_integer_and_rational_content() {
        let x = Expr::var("x");
        let a = Poly::from_expr(&Expr::mul(
            Expr::mul(Expr::int(2), x.clone()),
            Expr::sub(Expr::mul(Expr::int(3), x.clone()), Expr::int(1)),
        ))
        .unwrap();
        let b = Poly::from_expr(&Expr::mul(
            Expr::mul(Expr::int(6), x.clone()),
            Expr::sub(Expr::mul(Expr::int(3), x.clone()), Expr::int(1)),
        ))
        .unwrap();
        for alg in [
            GcdAlgorithm::Ez,
            GcdAlgorithm::Subres,
            GcdAlgorithm::Red,
            GcdAlgorithm::Spmod,
        ] {
            let g = maxima_poly_gcd(&a, &b, alg);
            assert_eq!(g.to_expr(), a.to_expr());
        }
        assert_eq!(
            rational_gcd(
                &BigRational::new(3.into(), 2.into()),
                &BigRational::new((-1).into(), 2.into())
            ),
            BigRational::new(1.into(), 2.into())
        );
    }
}
