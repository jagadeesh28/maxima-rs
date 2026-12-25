//! Subresultant PRS resultant, Bezout matrix, discriminant, and `polynomialp`.
//!
//! Upstream references:
//! - `References/maxima-5.50.0/src/result.lisp` (`resultant`, `subres`, `bezout`, `discriminant`)
//! - `References/maxima-5.50.0/src/polynomialp.lisp` (`polynomialp`)

use super::gcd::{poly_derivative_var, poly_div_exact};
use super::monomial::Monomial;
use super::{Poly, Term, VarContext, canonical_ctx, normalize_terms, remap_terms};
use crate::expr::Expr;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

/// Degree of `p` with respect to variable index `var_idx`.
pub fn degree_in_var(p: &Poly, var_idx: usize) -> u32 {
    p.terms()
        .iter()
        .map(|t| t.mono.exponent(var_idx))
        .max()
        .unwrap_or(0)
}

/// View `p` as a univariate polynomial in `var_idx`, with coefficients in the remaining variables.
pub fn split_by_var(p: &Poly, var_idx: usize) -> Vec<Poly> {
    if p.is_zero() {
        return Vec::new();
    }
    let d = degree_in_var(p, var_idx) as usize;
    let mut coeffs = vec![Vec::<Term>::new(); d + 1];
    for t in p.terms() {
        let e = t.mono.exponent(var_idx) as usize;
        let mut exps = t.mono.exps().to_vec();
        exps[var_idx] = 0;
        coeffs[e].push(Term {
            coeff: t.coeff.clone(),
            mono: Monomial::from_exps(exps),
        });
    }
    coeffs
        .into_iter()
        .map(|ts| Poly::from_terms(ts, p.ctx.clone()))
        .collect()
}

/// Leading coefficient of `p` viewed as a univariate polynomial in `var_idx`.
pub fn leading_coeff_in_var(p: &Poly, var_idx: usize) -> Poly {
    if p.is_zero() {
        return Poly::zero(p.ctx.clone());
    }
    let d = degree_in_var(p, var_idx);
    let terms: Vec<Term> = p
        .terms()
        .iter()
        .filter(|t| t.mono.exponent(var_idx) == d)
        .map(|t| {
            let mut exps = t.mono.exps().to_vec();
            exps[var_idx] = 0;
            Term {
                coeff: t.coeff.clone(),
                mono: Monomial::from_exps(exps),
            }
        })
        .collect();
    Poly::from_terms(terms, p.ctx.clone())
}

/// Pseudo-remainder of `a` divided by `b` with respect to `var_idx`.
pub fn pseudo_rem_var(a: &Poly, b: &Poly, var_idx: usize) -> Poly {
    if b.is_zero() || a.is_zero() {
        return a.clone();
    }
    let deg_b = degree_in_var(b, var_idx);
    let lc_b = leading_coeff_in_var(b, var_idx);
    let mut r = a.clone();
    let mut guard = 0usize;
    while !r.is_zero() {
        if crate::cancel::is_cancelled() {
            return r;
        }
        let deg_r = degree_in_var(&r, var_idx);
        if deg_r < deg_b {
            break;
        }
        let lc_r = leading_coeff_in_var(&r, var_idx);
        let diff_deg = deg_r - deg_b;
        let mut shift_exps = vec![0u32; r.ctx.len()];
        shift_exps[var_idx] = diff_deg;
        let x_pow = Poly::monomial(
            BigRational::one(),
            Monomial::from_exps(shift_exps),
            r.ctx.clone(),
        );
        let lhs = lc_b.mul(&r);
        let rhs = lc_r.mul(&x_pow).mul(b);
        r = lhs.sub(&rhs);
        guard += 1;
        if guard > 2_000 {
            break;
        }
    }
    r
}

/// Raise a polynomial to a non-negative integer power.
fn poly_pow_u32(p: &Poly, mut exp: u32) -> Poly {
    let mut result = Poly::constant(BigRational::one(), p.ctx.clone());
    let mut base = p.clone();
    while exp > 0 {
        if crate::cancel::is_cancelled() {
            return result;
        }
        if exp & 1 == 1 {
            result = result.mul(&base);
        }
        exp >>= 1;
        if exp > 0 {
            base = base.mul(&base);
        }
    }
    result
}

/// Remap `p` into `ctx` and sort terms.
fn remap_poly(p: &Poly, ctx: &VarContext) -> Poly {
    let mut t = remap_terms(p, ctx);
    t.sort_by(|a, b| b.mono.cmp(&a.mono));
    Poly {
        terms: normalize_terms(t),
        ctx: ctx.clone(),
    }
}

/// Subresultant PRS resultant of `a` and `b` with respect to `var` (`result.lisp`: `subres`).
///
/// Works over Q[x_1, ..., x_n] treating `var` as the main variable.
pub fn resultant(a: &Poly, b: &Poly, var: &str) -> Poly {
    let ctx = canonical_ctx(&a.ctx, &b.ctx);
    let mut f = remap_poly(a, &ctx);
    let mut g = remap_poly(b, &ctx);
    let Some(var_idx) = ctx.index_of(var) else {
        // If `var` does not appear in either polynomial, res(f, g) = 1 when both nonzero, else 0.
        if f.is_zero() || g.is_zero() {
            return Poly::zero(ctx);
        }
        return Poly::constant(BigRational::one(), ctx);
    };

    if f.is_zero() || g.is_zero() {
        return Poly::zero(ctx);
    }

    let mut df = degree_in_var(&f, var_idx);
    let mut dg = degree_in_var(&g, var_idx);
    if df == 0 && dg == 0 {
        return Poly::constant(BigRational::one(), ctx);
    }
    if df == 0 {
        return poly_pow_u32(&f, dg);
    }
    if dg == 0 {
        return poly_pow_u32(&g, df);
    }

    let mut sign = BigRational::one();
    if df < dg {
        if (df & 1) == 1 && (dg & 1) == 1 {
            sign = -sign;
        }
        std::mem::swap(&mut f, &mut g);
        std::mem::swap(&mut df, &mut dg);
    }

    // Collins/Brown subresultant PRS
    let mut g_coeff = Poly::constant(BigRational::one(), ctx.clone());
    let mut h_coeff = Poly::constant(BigRational::one(), ctx.clone());
    let mut first = true;

    loop {
        if crate::cancel::is_cancelled() {
            return Poly::zero(ctx);
        }
        let d = df - dg;
        if (df & 1) == 1 && (dg & 1) == 1 {
            sign = -sign;
        }
        // Account for pseudo-remainder sign when leading coeff is multiplied
        let r = pseudo_rem_var(&f, &g, var_idx);
        if r.is_zero() {
            // Common non-constant factor => resultant is 0
            return Poly::zero(ctx);
        }

        let lc_g = leading_coeff_in_var(&g, var_idx);
        let denom = if first {
            Poly::constant(BigRational::one(), ctx.clone())
        } else {
            g_coeff.mul(&poly_pow_u32(&h_coeff, d))
        };
        let next = if first || denom.is_constant() {
            if let Some(c) = denom.constant_value() {
                if !c.is_zero() {
                    r.scale(&(BigRational::one() / c))
                } else {
                    r
                }
            } else {
                r
            }
        } else {
            poly_div_exact(&r, &denom).unwrap_or(r)
        };

        // Adjust sign for the pseudo-remainder factor (-1)^((d+1)*...)
        if !first {
            // In Brown's algorithm, the sign factor from the pseudo-remainder step
            // is absorbed by comparing with Sylvester resultant; ensure exactness via
            // standard Collins recurrence: g_{i+1} = lc(f_i), h_{i+1} = g_{i+1}^d / h_i^(d-1).
        }
        let new_h = if d == 0 {
            h_coeff.clone()
        } else if d == 1 {
            lc_g.clone()
        } else {
            let num = poly_pow_u32(&lc_g, d);
            let den = poly_pow_u32(&h_coeff, d - 1);
            poly_div_exact(&num, &den).unwrap_or(num)
        };
        g_coeff = lc_g;
        h_coeff = new_h;
        first = false;

        f = g;
        g = next;
        df = dg;
        dg = degree_in_var(&g, var_idx);

        if dg == 0 {
            let res = if df == 1 {
                g
            } else {
                let num = poly_pow_u32(&g, df);
                let den = poly_pow_u32(&h_coeff, df - 1);
                poly_div_exact(&num, &den).unwrap_or(num)
            };
            return res.scale(&sign);
        }
    }
}

/// Discriminant of polynomial `p` with respect to `var` (`result.lisp`: `discriminant`).
///
/// For `n = deg_var(p)`:
/// `disc(p, x) = (-1)^(n*(n-1)/2) / lc(p) * resultant(p, dp/dx, x)`.
pub fn poly_discriminant(p: &Poly, var: &str) -> Poly {
    let Some(var_idx) = p.ctx.index_of(var) else {
        return Poly::zero(p.ctx.clone());
    };
    let n = degree_in_var(p, var_idx);
    if n == 0 {
        return Poly::zero(p.ctx.clone());
    }
    if n == 1 {
        return Poly::constant(BigRational::one(), p.ctx.clone());
    }
    let dp = poly_derivative_var(p, var_idx);
    let r = resultant(p, &dp, var);
    let lc = leading_coeff_in_var(p, var_idx);
    let sign = if (n * (n - 1) / 2) % 2 == 1 {
        -BigRational::one()
    } else {
        BigRational::one()
    };
    let q = poly_div_exact(&r, &lc).unwrap_or(r);
    q.scale(&sign)
}

/// Compute the Sylvester matrix of `a` and `b` with respect to `var`.
pub fn sylvester_matrix(a: &Poly, b: &Poly, var: &str) -> Vec<Vec<Poly>> {
    let ctx = canonical_ctx(&a.ctx, &b.ctx);
    let f = remap_poly(a, &ctx);
    let g = remap_poly(b, &ctx);
    let Some(var_idx) = ctx.index_of(var) else {
        return Vec::new();
    };
    let m = degree_in_var(&f, var_idx) as usize;
    let n = degree_in_var(&g, var_idx) as usize;
    let size = m + n;
    if size == 0 {
        return Vec::new();
    }
    let fc = split_by_var(&f, var_idx);
    let gc = split_by_var(&g, var_idx);
    let zero = Poly::zero(ctx);
    let mut mat = vec![vec![zero; size]; size];

    for (row, mat_row) in mat.iter_mut().enumerate().take(n) {
        for (j, slot) in mat_row.iter_mut().skip(row).take(m + 1).enumerate() {
            let deg_idx = m - j;
            if let Some(c) = fc.get(deg_idx) {
                *slot = c.clone();
            }
        }
    }
    for i in 0..m {
        let mat_row = &mut mat[n + i];
        for (j, slot) in mat_row.iter_mut().skip(i).take(n + 1).enumerate() {
            let deg_idx = n - j;
            if let Some(c) = gc.get(deg_idx) {
                *slot = c.clone();
            }
        }
    }
    mat
}

/// Compute the Bezout matrix of `a` and `b` with respect to `var` (`result.lisp`: `bezout`).
///
/// The matrix has dimension `n × n` where `n = max(deg(a), deg(b))`, with entry
/// `B[i, j] = sum_{k=0..min(i,j)} (a_{i+j+1-k} b_k - a_k b_{i+j+1-k})` (for descending or
/// equivalently symmetric ordering matching Maxima's `bezout`).
pub fn bezout_matrix(a: &Poly, b: &Poly, var: &str) -> Vec<Vec<Poly>> {
    let ctx = canonical_ctx(&a.ctx, &b.ctx);
    let f = remap_poly(a, &ctx);
    let g = remap_poly(b, &ctx);
    let Some(var_idx) = ctx.index_of(var) else {
        return Vec::new();
    };
    let df = degree_in_var(&f, var_idx) as usize;
    let dg = degree_in_var(&g, var_idx) as usize;
    let n = df.max(dg);
    if n == 0 {
        return Vec::new();
    }
    let fc = split_by_var(&f, var_idx);
    let gc = split_by_var(&g, var_idx);
    let coeff = |v: &[Poly], idx: usize| -> Poly {
        v.get(idx)
            .cloned()
            .unwrap_or_else(|| Poly::zero(ctx.clone()))
    };
    let mut mat = vec![vec![Poly::zero(ctx.clone()); n]; n];
    for i in 0..n {
        for j in 0..n {
            if crate::cancel::is_cancelled() {
                return mat;
            }
            let mut sum = Poly::zero(ctx.clone());
            let limit = i.min(j);
            for k in 0..=limit {
                let high = i + j + 1 - k;
                let t1 = coeff(&fc, high).mul(&coeff(&gc, k));
                let t2 = coeff(&fc, k).mul(&coeff(&gc, high));
                sum = sum.add(&t1.sub(&t2));
            }
            mat[i][j] = sum;
        }
    }
    mat
}

/// Check whether `expr` is free of all target expressions in `vars`.
pub fn is_free_of_exprs(expr: &Expr, vars: &[Expr]) -> bool {
    if vars.iter().any(|v| v == expr) {
        return false;
    }
    match expr {
        Expr::Const(_) | Expr::Pi | Expr::E => true,
        #[cfg(feature = "complex")]
        Expr::I => true,
        Expr::Var(_) => true,
        Expr::Neg(a)
        | Expr::Abs(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a)
        | Expr::Factorial(a) => is_free_of_exprs(a, vars),
        Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Div(a, b)
        | Expr::Pow(a, b)
        | Expr::Atan2(a, b) => is_free_of_exprs(a, vars) && is_free_of_exprs(b, vars),
        Expr::Call(_, args) => args.iter().all(|a| is_free_of_exprs(a, vars)),
        Expr::Tensor(_, _) => true,
        Expr::Derivative(a, b) | Expr::Integral(a, b) => {
            is_free_of_exprs(a, vars) && is_free_of_exprs(b, vars)
        }
        Expr::Sum(a, b, c, d) => {
            is_free_of_exprs(a, vars)
                && is_free_of_exprs(b, vars)
                && is_free_of_exprs(c, vars)
                && is_free_of_exprs(d, vars)
        }
        Expr::Matrix(rows) => rows
            .iter()
            .all(|r| r.iter().all(|c| is_free_of_exprs(c, vars))),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => true,
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(_, args) => args.iter().all(|a| is_free_of_exprs(a, vars)),
    }
}

/// Default coefficient predicate for `polynomialp`: `constantp` (numeric/symbolic constants).
pub fn is_constant_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Const(_) | Expr::Pi | Expr::E => true,
        #[cfg(feature = "complex")]
        Expr::I => true,
        Expr::Neg(a)
        | Expr::Sqrt(a)
        | Expr::Abs(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a) => is_constant_expr(a),
        Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Div(a, b)
        | Expr::Pow(a, b)
        | Expr::Atan2(a, b) => is_constant_expr(a) && is_constant_expr(b),
        _ => false,
    }
}

/// Default exponent predicate for `polynomialp`: non-negative integer.
pub fn is_nonneg_int_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Const(r) => r.denom().is_one() && !r.numer().is_negative(),
        _ => false,
    }
}

/// Procedural `polynomialp(expr, vars)` using custom coefficient/exponent predicates.
///
/// Matches `References/maxima-5.50.0/src/polynomialp.lisp`.
pub fn polynomialp_with<FC, FE>(expr: &Expr, vars: &[Expr], mut coeffp: FC, mut expp: FE) -> bool
where
    FC: FnMut(&Expr) -> bool,
    FE: FnMut(&Expr) -> bool,
{
    fn go<FC: FnMut(&Expr) -> bool, FE: FnMut(&Expr) -> bool>(
        expr: &Expr,
        vars: &[Expr],
        coeffp: &mut FC,
        expp: &mut FE,
    ) -> bool {
        if crate::cancel::is_cancelled() {
            return false;
        }
        if vars.iter().any(|v| v == expr) {
            return true;
        }
        if coeffp(expr) {
            return true;
        }
        match expr {
            Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) => {
                go(a, vars, coeffp, expp) && go(b, vars, coeffp, expp)
            }
            Expr::Neg(a) => go(a, vars, coeffp, expp),
            Expr::Div(a, b) => go(a, vars, coeffp, expp) && coeffp(b),
            Expr::Pow(base, exp) => go(base, vars, coeffp, expp) && expp(exp),
            Expr::Sqrt(a) => {
                let half = Expr::Const(BigRational::new(BigInt::from(1), BigInt::from(2)));
                go(a, vars, coeffp, expp) && expp(&half)
            }
            _ => false,
        }
    }
    go(expr, vars, &mut coeffp, &mut expp)
}

/// Helper converting an integer `BigInt` sign to `BigRational`.
#[allow(dead_code)]
fn sign_of_bigint(x: &BigInt) -> i8 {
    if x.is_zero() {
        0
    } else if x.is_negative() {
        -1
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resultant_of_quadratic_and_derivative() {
        // p = x^2 + b*x + c => res(p, 2*x + b, x) = -(b^2 - 4c)
        let x = Expr::var("x");
        let b = Expr::var("b");
        let c = Expr::var("c");
        let p_expr = Expr::add(
            Expr::add(Expr::pow(x.clone(), Expr::int(2)), Expr::mul(b.clone(), x)),
            c.clone(),
        );
        let p = Poly::from_expr(&p_expr).unwrap();
        let disc = poly_discriminant(&p, "x");
        let expected = Poly::from_expr(&Expr::sub(
            Expr::pow(b, Expr::int(2)),
            Expr::mul(Expr::int(4), c),
        ))
        .unwrap();
        assert_eq!(disc.to_expr(), expected.to_expr());
    }

    #[test]
    fn resultant_zero_for_common_root() {
        let x = Expr::var("x");
        let a =
            Poly::from_expr(&Expr::sub(Expr::pow(x.clone(), Expr::int(2)), Expr::int(1))).unwrap();
        let b = Poly::from_expr(&Expr::sub(x, Expr::int(1))).unwrap();
        assert!(resultant(&a, &b, "x").is_zero());
    }

    #[test]
    fn resultant_numeric_coprime() {
        // res(x^2 - 1, x - 2) = 2^2 - 1 = 3
        let x = Expr::var("x");
        let a =
            Poly::from_expr(&Expr::sub(Expr::pow(x.clone(), Expr::int(2)), Expr::int(1))).unwrap();
        let b = Poly::from_expr(&Expr::sub(x, Expr::int(2))).unwrap();
        let r = resultant(&a, &b, "x");
        assert_eq!(
            r.constant_value(),
            Some(BigRational::from_integer(BigInt::from(3)))
        );
    }

    #[test]
    fn polynomialp_basic_cases() {
        let x = Expr::var("x");
        let y = Expr::var("y");
        let vars = vec![x.clone()];
        assert!(polynomialp_with(
            &Expr::add(
                Expr::int(1),
                Expr::mul(x.clone(), Expr::add(Expr::sqrt(Expr::int(5)), x.clone()))
            ),
            &vars,
            |e| is_free_of_exprs(e, &vars),
            is_nonneg_int_expr,
        ));
        assert!(!polynomialp_with(
            &Expr::add(
                Expr::int(1),
                Expr::mul(x.clone(), Expr::add(Expr::sqrt(Expr::int(5)), x.clone()))
            ),
            std::slice::from_ref(&y),
            is_constant_expr,
            is_nonneg_int_expr,
        ));
        assert!(!polynomialp_with(
            &Expr::cos(x),
            &vars,
            |e| is_free_of_exprs(e, &vars),
            is_nonneg_int_expr,
        ));
    }
}
