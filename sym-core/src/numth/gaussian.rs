//! Gaussian integer factorization (`gcfactor`).
//!
//! Citations:
//! - Maxima 5.50: `src/numth.lisp` (`$gcfactor`, `gcdivide`, `gctimes`, `p-sum-of-squares`).

use crate::expr::Expr;
use crate::numth::ifactor::{ifactors, mod_pow};
use crate::rational::BigRational;
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};

/// Exact division `(a + bi) / (c + di)` in `Z[i]`, returning `Some((q_re, q_im))` if exact.
fn gauss_div_exact(a: &BigInt, b: &BigInt, c: &BigInt, d: &BigInt) -> Option<(BigInt, BigInt)> {
    let norm = c * c + d * d;
    if norm.is_zero() {
        return None;
    }
    let num_re = a * c + b * d;
    let num_im = b * c - a * d;
    if (&num_re % &norm).is_zero() && (&num_im % &norm).is_zero() {
        Some((num_re / &norm, num_im / norm))
    } else {
        None
    }
}

/// Find `(u, v)` with `u^2 + v^2 = p` and `u > v > 0` for prime `p ≡ 1 (mod 4)` (Cornacchia).
fn sum_of_two_squares(p: &BigInt) -> Option<(BigInt, BigInt)> {
    let one = BigInt::one();
    let two = BigInt::from(2u8);
    let four = BigInt::from(4u8);
    let exp = (p - &one) / &four;
    let mut base = two.clone();
    let mut r = None;
    while base < *p {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let cand = mod_pow(&base, &exp, p);
        if ((&cand * &cand) % p) == p - &one {
            r = Some(cand);
            break;
        }
        base += &one;
    }
    let r = r?;
    let limit = p.sqrt();
    let mut x = p.clone();
    let mut y = r;
    while y > limit {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let rem = x % &y;
        x = y;
        y = rem;
    }
    let u = y;
    let v_sq = p - &u * &u;
    let v = v_sq.sqrt();
    if &v * &v != v_sq {
        return None;
    }
    if u >= v { Some((u, v)) } else { Some((v, u)) }
}

/// A Gaussian integer `(re, im)` representing `re + im * %i`.
pub type GaussInt = (BigInt, BigInt);

/// Factor a Gaussian integer `re + im * %i` into `(unit, Vec<(factor, exp)>)`.
pub fn gcfactor_pairs(re: &BigInt, im: &BigInt) -> (GaussInt, Vec<(GaussInt, u64)>) {
    if re.is_zero() && im.is_zero() {
        return ((BigInt::zero(), BigInt::zero()), Vec::new());
    }
    let norm = re * re + im * im;
    if norm.is_one() {
        return ((re.clone(), im.clone()), Vec::new());
    }
    let mut cur_re = re.clone();
    let mut cur_im = im.clone();
    let mut out: Vec<((BigInt, BigInt), u64)> = Vec::new();
    let one = BigInt::one();
    let two = BigInt::from(2u8);

    for (p, exp) in ifactors(&norm) {
        if crate::cancel::is_cancelled() {
            break;
        }
        if p == two {
            let mut count = 0u64;
            while let Some((qr, qi)) = gauss_div_exact(&cur_re, &cur_im, &one, &one) {
                cur_re = qr;
                cur_im = qi;
                count += 1;
            }
            if count > 0 {
                out.push(((one.clone(), one.clone()), count));
            }
        } else if (&p % BigInt::from(4u8)).to_u8() == Some(3) {
            let mut count = 0u64;
            let zero = BigInt::zero();
            while let Some((qr, qi)) = gauss_div_exact(&cur_re, &cur_im, &p, &zero) {
                cur_re = qr;
                cur_im = qi;
                count += 1;
            }
            if count > 0 {
                out.push(((p.clone(), zero), count));
            }
        } else if let Some((u, v)) = sum_of_two_squares(&p) {
            let mut c1 = 0u64;
            while let Some((qr, qi)) = gauss_div_exact(&cur_re, &cur_im, &u, &v) {
                cur_re = qr;
                cur_im = qi;
                c1 += 1;
            }
            if c1 > 0 {
                out.push(((u.clone(), v.clone()), c1));
            }
            let neg_v = -v;
            let mut c2 = 0u64;
            while let Some((qr, qi)) = gauss_div_exact(&cur_re, &cur_im, &u, &neg_v) {
                cur_re = qr;
                cur_im = qi;
                c2 += 1;
            }
            if c2 > 0 {
                out.push(((u, neg_v), c2));
            }
        } else if exp > 0 {
            // Fallback (should not happen for prime p ≡ 1 mod 4).
            break;
        }
    }
    ((cur_re, cur_im), out)
}

fn imag_unit() -> Expr {
    #[cfg(feature = "complex")]
    {
        Expr::i()
    }
    #[cfg(not(feature = "complex"))]
    {
        Expr::var("%i")
    }
}

fn gauss_to_expr(re: &BigInt, im: &BigInt) -> Expr {
    if im.is_zero() {
        return Expr::constant(BigRational::from_integer(re.clone()));
    }
    let im_term = if im.is_one() {
        imag_unit()
    } else if *im == -BigInt::one() {
        Expr::neg(imag_unit())
    } else {
        Expr::mul(
            Expr::constant(BigRational::from_integer(im.clone())),
            imag_unit(),
        )
    };
    if re.is_zero() {
        im_term
    } else {
        Expr::add(
            Expr::constant(BigRational::from_integer(re.clone())),
            im_term,
        )
    }
}

/// Factor a Gaussian integer into an unexpanded symbolic product [`Expr`].
///
/// Maxima `src/numth.lisp` (`$gcfactor`).
pub fn gcfactor_expr(re: &BigInt, im: &BigInt) -> Expr {
    if re.is_zero() && im.is_zero() {
        return Expr::int(0);
    }
    let ((u_re, u_im), factors) = gcfactor_pairs(re, im);
    if factors.is_empty() {
        return gauss_to_expr(&u_re, &u_im);
    }
    let mut terms: Vec<Expr> = Vec::new();
    let unit_is_one = u_re.is_one() && u_im.is_zero();
    let unit_is_neg_one = u_re == -BigInt::one() && u_im.is_zero();
    if !unit_is_one && !unit_is_neg_one {
        terms.push(gauss_to_expr(&u_re, &u_im));
    }
    for ((fr, fi), exp) in factors {
        let base = gauss_to_expr(&fr, &fi);
        let term = if exp == 1 {
            base
        } else {
            Expr::pow(base, Expr::int(exp as i64))
        };
        terms.push(term);
    }
    let mut prod = terms.remove(0);
    for t in terms {
        prod = Expr::mul(prod, t);
    }
    if unit_is_neg_one {
        Expr::neg(prod)
    } else {
        prod
    }
}

/// Extract `(re, im)` if `expr` represents a Gaussian integer `a + b*%i`.
pub fn extract_gaussian_int(expr: &Expr) -> Option<(BigInt, BigInt)> {
    match expr {
        Expr::Const(r) if crate::rational::Rat::is_integer(r) => {
            Some((r.to_integer(), BigInt::zero()))
        }
        #[cfg(feature = "complex")]
        Expr::I => Some((BigInt::zero(), BigInt::one())),
        Expr::Var(s) if s == "%i" => Some((BigInt::zero(), BigInt::one())),
        Expr::Neg(a) => {
            let (r, i) = extract_gaussian_int(a)?;
            Some((-r, -i))
        }
        Expr::Add(a, b) => {
            let (r1, i1) = extract_gaussian_int(a)?;
            let (r2, i2) = extract_gaussian_int(b)?;
            Some((r1 + r2, i1 + i2))
        }
        Expr::Sub(a, b) => {
            let (r1, i1) = extract_gaussian_int(a)?;
            let (r2, i2) = extract_gaussian_int(b)?;
            Some((r1 - r2, i1 - i2))
        }
        Expr::Mul(a, b) => {
            let (r1, i1) = extract_gaussian_int(a)?;
            let (r2, i2) = extract_gaussian_int(b)?;
            Some((&r1 * &r2 - &i1 * &i2, &r1 * &i2 + &i1 * &r2))
        }
        _ => None,
    }
}
