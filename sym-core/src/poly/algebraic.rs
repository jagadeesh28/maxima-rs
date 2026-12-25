//! Algebraic number fields: `tellrat`, `untellrat`, and `algebraic: true` reduction.
//!
//! Upstream references:
//! - `References/maxima-5.50.0/src/nalgfa.lisp` (`tellrat`, `untellrat`, `algnorm`, `algtrace`)
//! - `References/maxima-5.50.0/src/rat3a.lisp` (`pgcd`, `pquotient`, `algord`)
//! - `References/maxima-5.50.0/src/algfac.lisp`

use super::gcd::{monic, poly_divrem};
use super::monomial::{Monomial, VarContext};
use super::rat::ratsimp;
use super::{Poly, Term};
use crate::expr::Expr;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};
use std::collections::BTreeMap;

/// Explicit per-session database of `tellrat` minimal polynomials (zero global mutable state).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TellratDb {
    /// Map from generator variable name (e.g. `"x"`) to its monic minimal polynomial in `x`.
    pub rules: BTreeMap<String, Poly>,
}

impl TellratDb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Register a `tellrat(p)` minimal polynomial for `var`.
    pub fn add_poly(&mut self, var: &str, minpoly: Poly) -> Result<(), &'static str> {
        if minpoly.is_zero() || minpoly.is_constant() {
            return Err("tellrat: polynomial must be non-constant");
        }
        let m = monic(&minpoly);
        self.rules.insert(var.to_string(), m);
        Ok(())
    }

    /// Remove `untellrat(var)`. Returns `true` if a rule was removed.
    pub fn remove(&mut self, var: &str) -> bool {
        self.rules.remove(var).is_some()
    }

    /// Clear all `tellrat` rules.
    pub fn clear(&mut self) {
        self.rules.clear();
    }

    /// Reduce a polynomial `p` modulo all active `tellrat` minimal polynomials.
    pub fn reduce_poly(&self, p: &Poly) -> Poly {
        let mut cur = p.clone();
        for (var, minpoly) in &self.rules {
            if cur.ctx.index_of(var).is_none() {
                continue;
            }
            cur = reduce_poly_mod_var(&cur, var, minpoly);
        }
        cur
    }
}

/// Reduce `p` modulo a univariate monic `minpoly` in variable `var`.
///
/// Works even when `p` has extra parameter variables (e.g. `a + b*x + c*x^2 + d*x^3`
/// mod `x^2 + 5*x + 1`), by iteratively replacing `var^d` (for `d >= deg(minpoly)`).
pub fn reduce_poly_mod_var(p: &Poly, var: &str, minpoly: &Poly) -> Poly {
    let Some(p_idx) = p.ctx.index_of(var) else {
        return p.clone();
    };
    let Some(m_idx) = minpoly.ctx.index_of(var) else {
        return p.clone();
    };
    let m = monic(minpoly);
    let deg_m = m
        .terms()
        .iter()
        .map(|t| t.mono.exponent(m_idx))
        .max()
        .unwrap_or(0);
    if deg_m == 0 {
        return Poly::zero(p.ctx.clone());
    }
    let lower: Vec<(u32, BigRational)> = m
        .terms()
        .iter()
        .filter_map(|t| {
            let e = t.mono.exponent(m_idx);
            if e < deg_m {
                Some((e, -t.coeff.clone()))
            } else {
                None
            }
        })
        .collect();

    let mut cur = p.clone();
    let mut guard = 0usize;
    while guard < 10_000 {
        if crate::cancel::is_cancelled() {
            return cur;
        }
        let Some(max_deg) = cur.terms().iter().map(|t| t.mono.exponent(p_idx)).max() else {
            break;
        };
        if max_deg < deg_m {
            break;
        }
        let mut next_terms = Vec::with_capacity(cur.terms().len() + lower.len());
        for t in cur.terms() {
            let e = t.mono.exponent(p_idx);
            if e >= deg_m {
                let extra = e - deg_m;
                for (lk, lc) in &lower {
                    let mut exps = t.mono.exps().to_vec();
                    exps[p_idx] = extra + *lk;
                    next_terms.push(Term {
                        coeff: &t.coeff * lc,
                        mono: Monomial::from_exps(exps),
                    });
                }
            } else {
                next_terms.push(t.clone());
            }
        }
        cur = Poly::from_terms(next_terms, cur.ctx.clone());
        guard += 1;
    }
    cur
}

/// Extended Euclidean algorithm for univariate polynomials over `Q[t]`.
/// Returns `(g, s, u)` such that `s * a + u * b = g` with `g` monic.
pub fn poly_ext_gcd(a: &Poly, b: &Poly) -> (Poly, Poly, Poly) {
    let ctx = a.ctx.clone();
    let mut old_r = a.clone();
    let mut r = b.clone();
    let mut old_s = Poly::constant(BigRational::one(), ctx.clone());
    let mut s = Poly::zero(ctx.clone());
    let mut old_t = Poly::zero(ctx.clone());
    let mut t = Poly::constant(BigRational::one(), ctx.clone());

    let mut guard = 0usize;
    while !r.is_zero() && guard < 1_000 {
        if crate::cancel::is_cancelled() {
            break;
        }
        let Some((q, rem)) = poly_divrem(&old_r, &r) else {
            break;
        };
        old_r = r;
        r = rem;

        let new_s = old_s.sub(&q.mul(&s));
        old_s = s;
        s = new_s;

        let new_t = old_t.sub(&q.mul(&t));
        old_t = t;
        t = new_t;
        guard += 1;
    }

    if let Some(lt) = old_r.leading_term()
        && !lt.coeff.is_zero()
    {
        let inv = BigRational::one() / lt.coeff.clone();
        return (old_r.scale(&inv), old_s.scale(&inv), old_t.scale(&inv));
    }
    (old_r, old_s, old_t)
}

/// Compute the multiplicative inverse of `a` modulo univariate irreducible `minpoly` in `Q[t]`.
pub fn alg_inv_mod(a: &Poly, minpoly: &Poly) -> Option<Poly> {
    let (g, s, _) = poly_ext_gcd(a, minpoly);
    if g.degree() == 0 && !g.is_zero() {
        Some(poly_divrem(&s, minpoly)?.1)
    } else {
        None
    }
}

/// Simplify an expression under `algebraic: true` and optional `TellratDb`.
pub fn algebraic_ratsimp(expr: &Expr, db: &TellratDb, algebraic: bool) -> Expr {
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    let mut cur = expr.clone();

    if !db.is_empty() {
        cur = apply_tellrat_to_expr(&cur, db);
    }

    if algebraic {
        cur = simplify_imag_powers(&cur);
        if let Some(r) = rationalize_complex_div(&cur) {
            cur = r;
        }
        if let Some(r) = rationalize_radical_div(&cur) {
            cur = r;
        }
    }

    if !db.is_empty() {
        if let Some(reduced) = try_tellrat_rational(&cur, db) {
            return crate::simp::simp(&reduced);
        }
        if let Ok(p) = Poly::from_expr(&cur) {
            let r = db.reduce_poly(&p);
            return crate::simp::simp(&r.to_expr());
        }
    }

    let r = ratsimp(&cur).unwrap_or(cur);
    if algebraic {
        let r = simplify_imag_powers(&r);
        if let Some(rat) = rationalize_complex_div(&r) {
            return crate::simp::simp(&rat);
        }
        if let Some(rat) = rationalize_radical_div(&r) {
            return crate::simp::simp(&rat);
        }
    }
    r
}

fn apply_tellrat_to_expr(expr: &Expr, db: &TellratDb) -> Expr {
    if let Ok(p) = Poly::from_expr(expr) {
        let r = db.reduce_poly(&p);
        if r != p {
            return r.to_expr();
        }
    }
    match expr {
        Expr::Neg(a) => Expr::neg(apply_tellrat_to_expr(a, db)),
        Expr::Add(a, b) => Expr::add(apply_tellrat_to_expr(a, db), apply_tellrat_to_expr(b, db)),
        Expr::Sub(a, b) => Expr::sub(apply_tellrat_to_expr(a, db), apply_tellrat_to_expr(b, db)),
        Expr::Mul(a, b) => Expr::mul(apply_tellrat_to_expr(a, db), apply_tellrat_to_expr(b, db)),
        Expr::Div(a, b) => Expr::div(apply_tellrat_to_expr(a, db), apply_tellrat_to_expr(b, db)),
        Expr::Pow(a, b) => Expr::pow(apply_tellrat_to_expr(a, db), apply_tellrat_to_expr(b, db)),
        Expr::Sin(a) => Expr::sin(apply_tellrat_to_expr(a, db)),
        Expr::Cos(a) => Expr::cos(apply_tellrat_to_expr(a, db)),
        Expr::Tan(a) => Expr::tan(apply_tellrat_to_expr(a, db)),
        Expr::Exp(a) => Expr::exp(apply_tellrat_to_expr(a, db)),
        Expr::Ln(a) => Expr::ln(apply_tellrat_to_expr(a, db)),
        Expr::Sqrt(a) => Expr::sqrt(apply_tellrat_to_expr(a, db)),
        Expr::Abs(a) => Expr::abs(apply_tellrat_to_expr(a, db)),
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|a| apply_tellrat_to_expr(a, db)).collect(),
        ),
        other => other.clone(),
    }
}

fn try_tellrat_rational(expr: &Expr, db: &TellratDb) -> Option<Expr> {
    let (num_e, den_e) = match expr {
        Expr::Div(n, d) => ((**n).clone(), (**d).clone()),
        Expr::Pow(b, e) => {
            if let Expr::Const(r) = e.as_ref()
                && r.denom().is_one()
                && let Some(k) = r.numer().to_i64()
                && k < 0
            {
                (Expr::int(1), Expr::pow((**b).clone(), Expr::int(-k)))
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let num_p = Poly::from_expr(&num_e).ok()?;
    let den_p = Poly::from_expr(&den_e).ok()?;
    for (var, minpoly) in &db.rules {
        if den_p.ctx.index_of(var).is_none() {
            continue;
        }
        let d_red = reduce_poly_mod_var(&den_p, var, minpoly);
        let n_red = reduce_poly_mod_var(&num_p, var, minpoly);
        if d_red.ctx.len() == 1 {
            let ctx = d_red.ctx.clone();
            let mp_idx = minpoly.ctx.index_of(var).unwrap_or(0);
            let mp_terms: Vec<Term> = minpoly
                .terms()
                .iter()
                .map(|t| Term {
                    coeff: t.coeff.clone(),
                    mono: Monomial::from_exps(vec![t.mono.exponent(mp_idx)]),
                })
                .collect();
            let mp_local = Poly::from_terms(mp_terms, ctx);
            if let Some(inv) = alg_inv_mod(&d_red, &mp_local) {
                let prod = reduce_poly_mod_var(&n_red.mul(&inv), var, minpoly);
                return Some(prod.to_expr());
            }
        }
    }
    None
}

/// Reduce integer powers of `%i`: `%i^(4k+r)`.
#[cfg(feature = "complex")]
pub fn simplify_imag_powers(expr: &Expr) -> Expr {
    match expr {
        Expr::Pow(b, e) if matches!(b.as_ref(), Expr::I) => {
            if let Expr::Const(r) = e.as_ref()
                && r.denom().is_one()
                && let Some(k) = r.numer().to_i64()
            {
                return match k.rem_euclid(4) {
                    0 => Expr::int(1),
                    1 => Expr::I,
                    2 => Expr::int(-1),
                    _ => Expr::neg(Expr::I),
                };
            }
            expr.clone()
        }
        Expr::Neg(a) => Expr::neg(simplify_imag_powers(a)),
        Expr::Add(a, b) => Expr::add(simplify_imag_powers(a), simplify_imag_powers(b)),
        Expr::Sub(a, b) => Expr::sub(simplify_imag_powers(a), simplify_imag_powers(b)),
        Expr::Mul(a, b) => Expr::mul(simplify_imag_powers(a), simplify_imag_powers(b)),
        Expr::Div(a, b) => Expr::div(simplify_imag_powers(a), simplify_imag_powers(b)),
        Expr::Pow(a, b) => Expr::pow(simplify_imag_powers(a), simplify_imag_powers(b)),
        other => other.clone(),
    }
}

#[cfg(not(feature = "complex"))]
pub fn simplify_imag_powers(expr: &Expr) -> Expr {
    expr.clone()
}

/// Rationalize `(a + b*%i) / (c + d*%i)` when `d != 0`.
#[cfg(feature = "complex")]
fn rationalize_complex_div(expr: &Expr) -> Option<Expr> {
    let Expr::Div(n, d) = expr else {
        return None;
    };
    if !contains_imag(d) {
        return None;
    }
    let (ar, ai) = split_real_imag(n)?;
    let (br, bi) = split_real_imag(d)?;
    let norm2 = crate::simp::simp(&Expr::add(
        Expr::mul(br.clone(), br.clone()),
        Expr::mul(bi.clone(), bi.clone()),
    ));
    if matches!(&norm2, Expr::Const(r) if r.is_zero()) {
        return None;
    }
    let re_num = crate::simp::simp(&Expr::add(
        Expr::mul(ar.clone(), br.clone()),
        Expr::mul(ai.clone(), bi.clone()),
    ));
    let im_num = crate::simp::simp(&Expr::sub(Expr::mul(ai, br), Expr::mul(ar, bi)));
    let num = crate::simp::simp(&Expr::add(re_num, Expr::mul(im_num, Expr::I)));
    Some(crate::simp::simp(&Expr::div(num, norm2)))
}

#[cfg(not(feature = "complex"))]
fn rationalize_complex_div(_expr: &Expr) -> Option<Expr> {
    None
}

#[cfg(feature = "complex")]
fn contains_imag(expr: &Expr) -> bool {
    match expr {
        Expr::I => true,
        Expr::Neg(a) | Expr::Sqrt(a) | Expr::Abs(a) => contains_imag(a),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_imag(a) || contains_imag(b)
        }
        _ => false,
    }
}

#[cfg(feature = "complex")]
fn split_real_imag(expr: &Expr) -> Option<(Expr, Expr)> {
    match expr {
        Expr::I => Some((Expr::int(0), Expr::int(1))),
        Expr::Neg(a) => {
            let (r, i) = split_real_imag(a)?;
            Some((Expr::neg(r), Expr::neg(i)))
        }
        Expr::Add(a, b) => {
            let (r1, i1) = split_real_imag(a)?;
            let (r2, i2) = split_real_imag(b)?;
            Some((Expr::add(r1, r2), Expr::add(i1, i2)))
        }
        Expr::Sub(a, b) => {
            let (r1, i1) = split_real_imag(a)?;
            let (r2, i2) = split_real_imag(b)?;
            Some((Expr::sub(r1, r2), Expr::sub(i1, i2)))
        }
        Expr::Mul(a, b) => {
            let (r1, i1) = split_real_imag(a)?;
            let (r2, i2) = split_real_imag(b)?;
            let re = Expr::sub(
                Expr::mul(r1.clone(), r2.clone()),
                Expr::mul(i1.clone(), i2.clone()),
            );
            let im = Expr::add(Expr::mul(r1, i2), Expr::mul(i1, r2));
            Some((re, im))
        }
        other if !contains_imag(other) => Some((other.clone(), Expr::int(0))),
        _ => None,
    }
}

fn expr_to_bigrat(expr: &Expr) -> Option<BigRational> {
    match expr {
        Expr::Const(r) => Some(r.clone()),
        Expr::Neg(a) => expr_to_bigrat(a).map(|r| -r),
        _ => None,
    }
}

fn extract_sqrt_int(expr: &Expr) -> Option<(BigRational, BigInt)> {
    match expr {
        Expr::Sqrt(a) => {
            let r = expr_to_bigrat(a)?;
            if r.denom().is_one() && r.numer() > &BigInt::zero() {
                Some((BigRational::one(), r.numer().clone()))
            } else {
                None
            }
        }
        Expr::Pow(a, e) => {
            let er = expr_to_bigrat(e)?;
            if er == BigRational::new(BigInt::from(1), BigInt::from(2)) {
                let r = expr_to_bigrat(a)?;
                if r.denom().is_one() && r.numer() > &BigInt::zero() {
                    return Some((BigRational::one(), r.numer().clone()));
                }
            }
            None
        }
        Expr::Neg(a) => {
            let (c, n) = extract_sqrt_int(a)?;
            Some((-c, n))
        }
        Expr::Mul(a, b) => {
            if let Some(ca) = expr_to_bigrat(a) {
                let (cb, n) = extract_sqrt_int(b)?;
                return Some((ca * cb, n));
            }
            if let Some(cb) = expr_to_bigrat(b) {
                let (ca, n) = extract_sqrt_int(a)?;
                return Some((ca * cb, n));
            }
            None
        }
        _ => None,
    }
}

/// Rationalize simple radical denominators (`c / (a*sqrt(d))`, `c / (a ± b*sqrt(d))`,
/// `c / (a*sqrt(d1) ± b*sqrt(d2))`).
fn rationalize_radical_div(expr: &Expr) -> Option<Expr> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    let c_num = expr_to_bigrat(num)?;

    if let Some((a, d)) = extract_sqrt_int(den) {
        let d_rat = BigRational::from_integer(d);
        let coeff = &c_num / (&a * &d_rat);
        return Some(crate::simp::simp(&Expr::mul(
            Expr::Const(coeff),
            Expr::sqrt(Expr::Const(d_rat)),
        )));
    }

    let (u, v, is_sub) = match den.as_ref() {
        Expr::Add(a, b) => ((**a).clone(), (**b).clone(), false),
        Expr::Sub(a, b) => ((**a).clone(), (**b).clone(), true),
        _ => return None,
    };

    if let (Some(a), Some((b, d))) = (expr_to_bigrat(&u), extract_sqrt_int(&v)) {
        let d_rat = BigRational::from_integer(d);
        let b_signed = if is_sub { -b } else { b };
        let denom = &a * &a - &b_signed * &b_signed * &d_rat;
        if denom.is_zero() {
            return None;
        }
        let scale = &c_num / &denom;
        let term1 = Expr::Const(&scale * &a);
        let term2 = Expr::mul(
            Expr::Const(-&scale * &b_signed),
            Expr::sqrt(Expr::Const(d_rat)),
        );
        return Some(crate::simp::simp(&Expr::add(term1, term2)));
    }
    if let (Some((b, d)), Some(a)) = (extract_sqrt_int(&u), expr_to_bigrat(&v)) {
        let d_rat = BigRational::from_integer(d);
        let a_signed = if is_sub { -a } else { a };
        let denom = &b * &b * &d_rat - &a_signed * &a_signed;
        if denom.is_zero() {
            return None;
        }
        let scale = &c_num / &denom;
        let term1 = Expr::mul(Expr::Const(&scale * &b), Expr::sqrt(Expr::Const(d_rat)));
        let term2 = Expr::Const(-&scale * &a_signed);
        return Some(crate::simp::simp(&Expr::add(term1, term2)));
    }

    if let (Some((a, d1)), Some((b, d2))) = (extract_sqrt_int(&u), extract_sqrt_int(&v)) {
        let d1_rat = BigRational::from_integer(d1);
        let d2_rat = BigRational::from_integer(d2);
        let b_signed = if is_sub { -b } else { b };
        let denom = &a * &a * &d1_rat - &b_signed * &b_signed * &d2_rat;
        if denom.is_zero() {
            return None;
        }
        let scale = &c_num / &denom;
        let t1 = Expr::mul(Expr::Const(&scale * &a), Expr::sqrt(Expr::Const(d1_rat)));
        let t2 = Expr::mul(
            Expr::Const(-&scale * &b_signed),
            Expr::sqrt(Expr::Const(d2_rat)),
        );
        return Some(crate::simp::simp(&Expr::add(t1, t2)));
    }

    None
}

/// Helper to build a univariate `Poly` in `var` from dense ascending coefficients `[c0, c1, ...]`.
#[allow(dead_code)]
pub fn univariate_poly(var: &str, coeffs: &[BigRational]) -> Poly {
    let mut ctx = VarContext::new();
    ctx.add(var);
    let terms: Vec<Term> = coeffs
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_zero())
        .map(|(d, c)| Term {
            coeff: c.clone(),
            mono: Monomial::from_exps(vec![d as u32]),
        })
        .collect();
    Poly::from_terms(terms, ctx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tellrat_reduces_powers_and_inverses() {
        let x = Expr::var("x");
        let minpoly_expr = Expr::add(
            Expr::add(
                Expr::pow(x.clone(), Expr::int(2)),
                Expr::mul(Expr::int(5), x.clone()),
            ),
            Expr::int(1),
        );
        let minpoly = Poly::from_expr(&minpoly_expr).unwrap();
        let mut db = TellratDb::new();
        db.add_poly("x", minpoly).unwrap();

        let x2 = algebraic_ratsimp(&Expr::pow(x.clone(), Expr::int(2)), &db, true);
        let expected_x2 = crate::simp::simp(&Expr::sub(
            Expr::mul(Expr::int(-5), x.clone()),
            Expr::int(1),
        ));
        assert_eq!(x2, expected_x2);

        let inv = algebraic_ratsimp(
            &Expr::div(Expr::int(1), Expr::add(x.clone(), Expr::int(1))),
            &db,
            true,
        );
        let expected_inv = crate::simp::simp(&Expr::add(
            Expr::Const(BigRational::new(BigInt::from(4), BigInt::from(3))),
            Expr::mul(
                Expr::Const(BigRational::new(BigInt::from(1), BigInt::from(3))),
                x,
            ),
        ));
        assert_eq!(inv, expected_inv);
    }

    #[test]
    fn algebraic_rationalizes_sqrt_and_i() {
        let db = TellratDb::new();
        let r = algebraic_ratsimp(
            &Expr::div(Expr::int(2), Expr::sqrt(Expr::int(2))),
            &db,
            true,
        );
        assert_eq!(r, Expr::sqrt(Expr::int(2)));

        let r2 = algebraic_ratsimp(
            &Expr::div(
                Expr::int(1),
                Expr::add(Expr::int(1), Expr::sqrt(Expr::int(2))),
            ),
            &db,
            true,
        );
        assert_eq!(r2, Expr::add(Expr::sqrt(Expr::int(2)), Expr::int(-1)));

        #[cfg(feature = "complex")]
        {
            let ci = algebraic_ratsimp(
                &Expr::div(
                    Expr::add(Expr::int(1), Expr::I),
                    Expr::sub(Expr::int(1), Expr::I),
                ),
                &db,
                true,
            );
            assert_eq!(ci, Expr::I);
        }
    }
}
