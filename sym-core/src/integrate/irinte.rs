//! Irrational algebraic integrals (`irinte.lisp` subset).
//!
//! Handles $\int R(x, \sqrt{a x^2 + b x + c})\,dx$ for core radical forms:
//! - $\int \frac{P(x)}{\sqrt{a x^2 + b x + c}}\,dx$ and $\int P(x) \sqrt{a x^2 + b x + c}\,dx$
//!   via exact reduction formulas
//! - $\int \frac{1}{(a x^2 + b x + c)^{3/2}}\,dx$ and $\int \frac{x}{(a x^2 + b x + c)^{3/2}}\,dx$
//! - $\int \frac{1}{x \sqrt{a x^2 + c}}\,dx$
//! - Chebyshev binomial differentials $\int x^m (a + b x^n)^p\,dx$ when $(m+1)/n \in \mathbb{Z}_{>0}$
//!
//! All antiderivatives are exact and expressible using `Expr`'s native elementary forms
//! (`ln`, `asin`, `atan`, `sqrt`, `pow`) so `diff(F, x) - f == 0` holds symbolically.

use super::{is_constant_wrt, linear_in_symbolic};
use crate::expr::Expr;
use crate::poly::{Poly, expand, ratsimp};
use crate::rational::Rat;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

/// Maximum polynomial degree for reduction loops (keeps output compact and fast).
const MAX_REDUCTION_DEG: u32 = 16;

/// Try to integrate an irrational algebraic integrand `expr` with respect to `var`.
pub(crate) fn try_irinte(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    if let Some(r) = try_chebyf(expr, var) {
        return Some(r);
    }
    if let Some(r) = try_inv_x_sqrt_quad(
        expr,
        var,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(r);
    }
    if let Some(r) = try_inv_x_quad_3_2(
        expr,
        var,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(r);
    }
    if let Some(r) = try_inv_x_pow_quad_rad(
        expr,
        var,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(r);
    }
    if let Some(r) = try_sqrt_quad_over_x_pow(
        expr,
        var,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(r);
    }
    if let Some(r) = try_poly_sqrt_quad(
        expr,
        var,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(r);
    }
    if let Some(r) = try_poly_over_sqrt_quad(
        expr,
        var,
        #[cfg(feature = "assume")]
        assumptions,
    ) {
        return Some(r);
    }
    if let Some(r) = try_over_quad_3_2(expr, var) {
        return Some(r);
    }
    if let Some(r) = try_over_quad_odd_half_pow(expr, var) {
        return Some(r);
    }
    None
}

/// Extracted quadratic polynomial `a*x^2 + b*x + c` where `a, b, c` are free of `var`.
#[derive(Debug, Clone)]
struct Quadratic {
    a: Expr,
    b: Expr,
    c: Expr,
    /// Original radicand expression `q`.
    expr: Expr,
}

impl Quadratic {
    fn disc_neg(&self) -> Expr {
        // 4*a*c - b^2
        simplify_c(Expr::sub(
            Expr::mul(Expr::int(4), Expr::mul(self.a.clone(), self.c.clone())),
            Expr::pow(self.b.clone(), Expr::int(2)),
        ))
    }

    fn const_a(&self) -> Option<BigRational> {
        eval_const(&self.a)
    }

    fn const_c(&self) -> Option<BigRational> {
        eval_const(&self.c)
    }
}

fn simplify_c(e: Expr) -> Expr {
    ratsimp(&e).unwrap_or_else(|_| expand(&e))
}

fn eval_const(e: &Expr) -> Option<BigRational> {
    match e {
        Expr::Const(r) => Some(r.clone()),
        Expr::Neg(a) => Some(-eval_const(a)?),
        Expr::Add(a, b) => Some(eval_const(a)? + eval_const(b)?),
        Expr::Sub(a, b) => Some(eval_const(a)? - eval_const(b)?),
        Expr::Mul(a, b) => Some(eval_const(a)? * eval_const(b)?),
        Expr::Div(a, b) => {
            let bv = eval_const(b)?;
            if bv.is_zero() {
                None
            } else {
                Some(eval_const(a)? / bv)
            }
        }
        Expr::Pow(a, b) => {
            let av = eval_const(a)?;
            let bv = eval_const(b)?;
            if Rat::is_integer(&bv) {
                let n = bv.numer().to_i32()?;
                if (0..=16).contains(&n) {
                    let mut acc = BigRational::one();
                    for _ in 0..n {
                        acc *= &av;
                    }
                    return Some(acc);
                }
            }
            None
        }
        _ => None,
    }
}

fn exact_sqrt_rat(r: &BigRational) -> Option<BigRational> {
    if r.is_negative() {
        return None;
    }
    if r.is_zero() {
        return Some(BigRational::zero());
    }
    let ns = r.numer().sqrt();
    let ds = r.denom().sqrt();
    if &ns * &ns == *r.numer() && &ds * &ds == *r.denom() {
        Some(BigRational::new(ns, ds))
    } else {
        None
    }
}

fn sqrt_expr(e: Expr) -> Expr {
    if let Some(r) = eval_const(&e)
        && let Some(s) = exact_sqrt_rat(&r)
    {
        return Expr::constant(s);
    }
    Expr::sqrt(e)
}

/// Extract quadratic coefficients `(a, b, c)` from `q = a*x^2 + b*x + c`.
fn extract_quadratic(q: &Expr, var: &str) -> Option<Quadratic> {
    use crate::diff::differentiate;
    if crate::cancel::is_cancelled() || is_constant_wrt(q, var) {
        return None;
    }
    let d1 = simplify_c(differentiate(q, var));
    let d2 = simplify_c(differentiate(&d1, var));
    if !is_constant_wrt(&d2, var) {
        return None;
    }
    let a = simplify_c(Expr::div(d2, Expr::int(2)));
    let two_a_x = Expr::mul(Expr::int(2), Expr::mul(a.clone(), Expr::var(var)));
    let b = simplify_c(Expr::sub(d1, two_a_x));
    if !is_constant_wrt(&b, var) {
        return None;
    }
    let a_x2 = Expr::mul(a.clone(), Expr::pow(Expr::var(var), Expr::int(2)));
    let b_x = Expr::mul(b.clone(), Expr::var(var));
    let c = simplify_c(Expr::sub(q.clone(), Expr::add(a_x2, b_x)));
    if !is_constant_wrt(&c, var) {
        return None;
    }
    if a.is_zero() && b.is_zero() {
        return None;
    }
    Some(Quadratic {
        a,
        b,
        c,
        expr: q.clone(),
    })
}

/// Match `sqrt(q)` or `q^(1/2)`.
fn match_sqrt(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Sqrt(q) => Some(q.as_ref()),
        Expr::Pow(q, p) => {
            let r = eval_const(p)?;
            if r == BigRational::new(BigInt::from(1), BigInt::from(2)) {
                Some(q.as_ref())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Match `q^(-1/2)`.
fn match_inv_sqrt(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Pow(q, p) => {
            let r = eval_const(p)?;
            if r == BigRational::new(BigInt::from(-1), BigInt::from(2)) {
                Some(q.as_ref())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Match `q^(3/2)`.
fn match_3_2(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Pow(q, p) => {
            let r = eval_const(p)?;
            if r == BigRational::new(BigInt::from(3), BigInt::from(2)) {
                Some(q.as_ref())
            } else {
                None
            }
        }
        Expr::Sqrt(inner) => match inner.as_ref() {
            Expr::Pow(q, p) => {
                let r = eval_const(p)?;
                if r == BigRational::from_integer(BigInt::from(3)) {
                    Some(q.as_ref())
                } else {
                    None
                }
            }
            _ => None,
        },
        _ => None,
    }
}

/// Match `q^(-3/2)`.
fn match_inv_3_2(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Pow(q, p) => {
            let r = eval_const(p)?;
            if r == BigRational::new(BigInt::from(-3), BigInt::from(2)) {
                Some(q.as_ref())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Base integral `∫ 1 / sqrt(a*x^2 + b*x + c) dx`.
fn int_inv_sqrt_quad(
    q: &Quadratic,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Expr> {
    let sqrt_q = Expr::sqrt(q.expr.clone());
    if q.a.is_zero() {
        // ∫ 1/sqrt(b*x + c) dx = 2*sqrt(b*x + c) / b
        if q.b.is_zero() {
            return None;
        }
        return Some(Expr::div(Expr::mul(Expr::int(2), sqrt_q), q.b.clone()));
    }

    let x = Expr::var(var);
    let two_ax_b = if q.b.is_zero() {
        Expr::mul(Expr::int(2), Expr::mul(q.a.clone(), x.clone()))
    } else {
        Expr::add(
            Expr::mul(Expr::int(2), Expr::mul(q.a.clone(), x.clone())),
            q.b.clone(),
        )
    };

    // Repeated root case: 4*a*c - b^2 == 0
    if q.disc_neg().is_zero() {
        let sqrt_a = sqrt_expr(q.a.clone());
        let shifted = simplify_c(Expr::div(
            two_ax_b.clone(),
            simplify_c(Expr::mul(Expr::int(2), q.a.clone())),
        ));
        return Some(Expr::div(
            Expr::mul(two_ax_b.clone(), Expr::ln(Expr::abs(shifted))),
            Expr::mul(sqrt_a, Expr::abs(two_ax_b)),
        ));
    }

    // Check sign of `a` when constant.
    if let Some(a_rat) = q.const_a() {
        if a_rat.is_positive() {
            let sqrt_a = sqrt_expr(Expr::constant(a_rat.clone()));
            // (1/sqrt(a)) * ln(2*a*x + b + 2*sqrt(a)*sqrt(Q))
            // Simplifies cleanly for a=1, b=0 to ln(x + sqrt(x^2 + c)).
            let inner = if a_rat.is_one() && q.b.is_zero() {
                Expr::add(x, sqrt_q)
            } else {
                Expr::add(
                    two_ax_b,
                    Expr::mul(Expr::int(2), Expr::mul(sqrt_a.clone(), sqrt_q)),
                )
            };
            let ln_term = Expr::ln(inner);
            return Some(if a_rat.is_one() {
                ln_term
            } else {
                Expr::div(ln_term, sqrt_a)
            });
        }
        if a_rat.is_negative() {
            // ∫ 1/sqrt(a*x^2 + b*x + c) dx = (1/sqrt(-a)) * asin((-2*a*x - b)/sqrt(b^2 - 4*a*c))
            let neg_a = -a_rat;
            let sqrt_neg_a = sqrt_expr(Expr::constant(neg_a.clone()));
            let disc = simplify_c(Expr::neg(q.disc_neg())); // b^2 - 4*a*c
            if let Some(d_rat) = eval_const(&disc)
                && d_rat.is_zero()
            {
                return None;
            }
            if let Some(d_rat) = eval_const(&disc)
                && d_rat.is_negative()
            {
                // 4*a*c - b^2 > 0 with a < 0: Q < 0 everywhere on R.
                // ∫ 1/sqrt(a*x^2+b*x+c) dx = (-i / sqrt(-a)) * asinh((-2*a*x - b) / sqrt(4*a*c - b^2))
                #[cfg(feature = "complex")]
                {
                    let neg_d_pos = simplify_c(q.disc_neg()); // 4*a*c - b^2 > 0
                    let sqrt_d_pos = sqrt_expr(neg_d_pos);
                    let num = simplify_c(Expr::neg(two_ax_b));
                    let arg = Expr::div(num, sqrt_d_pos);
                    let asinh_term = Expr::Call("asinh".to_string(), vec![arg]);
                    let coeff = if neg_a.is_one() {
                        Expr::neg(Expr::I)
                    } else {
                        Expr::div(Expr::neg(Expr::I), sqrt_neg_a)
                    };
                    return Some(Expr::mul(coeff, asinh_term));
                }
                #[cfg(not(feature = "complex"))]
                return None;
            }
            let sqrt_d = sqrt_expr(disc);
            let arg = if neg_a.is_one() && q.b.is_zero() {
                // Q = c - x^2 => asin(x / sqrt(c))
                let sqrt_c = sqrt_expr(q.c.clone());
                if q.c.is_one() {
                    x
                } else {
                    Expr::div(x, sqrt_c)
                }
            } else {
                let num = simplify_c(Expr::neg(two_ax_b));
                Expr::div(num, sqrt_d)
            };
            let asin_term = Expr::asin(arg);
            return Some(if neg_a.is_one() {
                asin_term
            } else {
                Expr::div(asin_term, sqrt_neg_a)
            });
        }
    }

    // When assumptions prove a > 0 and 4*a*c - b^2 > 0, emit Maxima's canonical asinh form.
    #[cfg(feature = "assume")]
    if let Some(asm) = assumptions {
        let a_simp = crate::simp::simp(&q.a);
        let d_simp = crate::simp::simp(&q.disc_neg());
        if asm.csign(&a_simp) == crate::assume::Sign::Pos
            && asm.csign(&d_simp) == crate::assume::Sign::Pos
        {
            let sqrt_a = Expr::sqrt(q.a.clone());
            let sqrt_d = Expr::sqrt(d_simp);
            let arg = Expr::div(two_ax_b, sqrt_d);
            return Some(Expr::div(
                Expr::Call("asinh".to_string(), vec![arg]),
                sqrt_a,
            ));
        }
    }

    // Symbolic nonzero `a`: logarithmic form valid on the principal branch.
    // d/dx [ ln(2*a*x + b + 2*sqrt(a)*sqrt(Q)) / sqrt(a) ] = 1/sqrt(Q).
    let sqrt_a = Expr::sqrt(q.a.clone());
    let inner = Expr::add(
        two_ax_b,
        Expr::mul(Expr::int(2), Expr::mul(sqrt_a.clone(), sqrt_q)),
    );
    Some(Expr::div(Expr::ln(inner), sqrt_a))
}

/// Extract univariate polynomial coefficients `[c_0, c_1, ..., c_d]` of `p` in `var`.
fn poly_coeffs_in_var(p: &Expr, var: &str) -> Option<Vec<Expr>> {
    if is_constant_wrt(p, var) {
        return Some(vec![p.clone()]);
    }
    if let Ok(poly) = Poly::from_expr(p)
        && poly.vars().iter().all(|v| v == var)
    {
        let deg = poly.degree();
        if deg > u64::from(MAX_REDUCTION_DEG) {
            return None;
        }
        let mut coeffs = vec![Expr::int(0); (deg + 1) as usize];
        for t in poly.terms() {
            let k = t.mono.total_degree() as usize;
            if k < coeffs.len() {
                coeffs[k] = Expr::constant(t.coeff.clone());
            }
        }
        return Some(coeffs);
    }
    // Single monomial c * var^k with symbolic constant c
    match p {
        Expr::Var(v) if v == var => Some(vec![Expr::int(0), Expr::int(1)]),
        Expr::Mul(a, b) => {
            if is_constant_wrt(a, var)
                && let Some(mut cs) = poly_coeffs_in_var(b, var)
            {
                for c in &mut cs {
                    if !c.is_zero() {
                        *c = simplify_c(Expr::mul((**a).clone(), c.clone()));
                    }
                }
                return Some(cs);
            }
            if is_constant_wrt(b, var)
                && let Some(mut cs) = poly_coeffs_in_var(a, var)
            {
                for c in &mut cs {
                    if !c.is_zero() {
                        *c = simplify_c(Expr::mul(c.clone(), (**b).clone()));
                    }
                }
                return Some(cs);
            }
            None
        }
        Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
            let r = eval_const(e)?;
            if !Rat::is_integer(&r) {
                return None;
            }
            let k = r.numer().to_u32()?;
            if k > MAX_REDUCTION_DEG {
                return None;
            }
            let mut cs = vec![Expr::int(0); (k + 1) as usize];
            cs[k as usize] = Expr::int(1);
            Some(cs)
        }
        Expr::Add(a, b) => {
            let ca = poly_coeffs_in_var(a, var)?;
            let cb = poly_coeffs_in_var(b, var)?;
            let len = ca.len().max(cb.len());
            let mut out = vec![Expr::int(0); len];
            for (i, slot) in out.iter_mut().enumerate().take(len) {
                let va = ca.get(i).cloned().unwrap_or_else(|| Expr::int(0));
                let vb = cb.get(i).cloned().unwrap_or_else(|| Expr::int(0));
                *slot = simplify_c(Expr::add(va, vb));
            }
            Some(out)
        }
        Expr::Sub(a, b) => {
            let ca = poly_coeffs_in_var(a, var)?;
            let cb = poly_coeffs_in_var(b, var)?;
            let len = ca.len().max(cb.len());
            let mut out = vec![Expr::int(0); len];
            for (i, slot) in out.iter_mut().enumerate().take(len) {
                let va = ca.get(i).cloned().unwrap_or_else(|| Expr::int(0));
                let vb = cb.get(i).cloned().unwrap_or_else(|| Expr::int(0));
                *slot = simplify_c(Expr::sub(va, vb));
            }
            Some(out)
        }
        Expr::Neg(a) => {
            let mut ca = poly_coeffs_in_var(a, var)?;
            for c in &mut ca {
                if !c.is_zero() {
                    *c = simplify_c(Expr::neg(c.clone()));
                }
            }
            Some(ca)
        }
        _ => None,
    }
}

fn x_pow(var: &str, k: u32) -> Expr {
    match k {
        0 => Expr::int(1),
        1 => Expr::var(var),
        _ => Expr::pow(Expr::var(var), Expr::int(i64::from(k))),
    }
}

/// Compute `I_k = ∫ x^k / sqrt(a*x^2 + b*x + c) dx` for `k = 0..=max_k`.
fn table_inv_sqrt_quad(
    q: &Quadratic,
    var: &str,
    max_k: u32,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Vec<Expr>> {
    if q.a.is_zero() {
        return None;
    }
    let sqrt_q = Expr::sqrt(q.expr.clone());
    let i0 = int_inv_sqrt_quad(
        q,
        var,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    let mut table = vec![i0];
    if max_k == 0 {
        return Some(table);
    }
    // I_1 = sqrt(Q)/a - (b/(2a))*I_0
    let mut i1 = Expr::div(sqrt_q.clone(), q.a.clone());
    if !q.b.is_zero() {
        let factor = simplify_c(Expr::div(q.b.clone(), Expr::mul(Expr::int(2), q.a.clone())));
        i1 = Expr::sub(i1, Expr::mul(factor, table[0].clone()));
    }
    table.push(i1);

    for n in 2..=max_k {
        if crate::cancel::is_cancelled() {
            return None;
        }
        // I_n = x^(n-1)*sqrt(Q)/(n*a) - ((2n-1)*b)/(2*n*a)*I_{n-1} - ((n-1)*c)/(n*a)*I_{n-2}
        let na = simplify_c(Expr::mul(Expr::int(i64::from(n)), q.a.clone()));
        let mut acc = Expr::div(Expr::mul(x_pow(var, n - 1), sqrt_q.clone()), na.clone());
        if !q.b.is_zero() {
            let coef_b = simplify_c(Expr::div(
                Expr::mul(Expr::int(i64::from(2 * n - 1)), q.b.clone()),
                Expr::mul(Expr::int(2), na.clone()),
            ));
            acc = Expr::sub(acc, Expr::mul(coef_b, table[(n - 1) as usize].clone()));
        }
        if !q.c.is_zero() {
            let coef_c = simplify_c(Expr::div(
                Expr::mul(Expr::int(i64::from(n - 1)), q.c.clone()),
                na,
            ));
            acc = Expr::sub(acc, Expr::mul(coef_c, table[(n - 2) as usize].clone()));
        }
        table.push(acc);
    }
    Some(table)
}

/// Compute `J_k = ∫ x^k * sqrt(a*x^2 + b*x + c) dx` for `k = 0..=max_k`.
fn table_sqrt_quad(
    q: &Quadratic,
    var: &str,
    max_k: u32,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Vec<Expr>> {
    if q.a.is_zero() {
        return None;
    }
    let inv_table = table_inv_sqrt_quad(
        q,
        var,
        max_k + 2,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    let mut table = Vec::with_capacity((max_k + 1) as usize);
    for k in 0..=max_k {
        if crate::cancel::is_cancelled() {
            return None;
        }
        // x^k * sqrt(Q) = (a*x^(k+2) + b*x^(k+1) + c*x^k) / sqrt(Q)
        let mut acc = Expr::mul(q.a.clone(), inv_table[(k + 2) as usize].clone());
        if !q.b.is_zero() {
            acc = Expr::add(
                acc,
                Expr::mul(q.b.clone(), inv_table[(k + 1) as usize].clone()),
            );
        }
        if !q.c.is_zero() {
            acc = Expr::add(acc, Expr::mul(q.c.clone(), inv_table[k as usize].clone()));
        }
        table.push(acc);
    }
    Some(table)
}

fn combine_table(coeffs: &[Expr], table: &[Expr]) -> Expr {
    let mut acc: Option<Expr> = None;
    for (c, t) in coeffs.iter().zip(table.iter()) {
        if c.is_zero() {
            continue;
        }
        let term = if c.is_one() {
            t.clone()
        } else {
            Expr::mul(c.clone(), t.clone())
        };
        acc = Some(match acc {
            Some(prev) => Expr::add(prev, term),
            None => term,
        });
    }
    acc.unwrap_or_else(|| Expr::int(0))
}

/// Integrate `P(x) / sqrt(a*x^2 + b*x + c)`.
fn try_poly_over_sqrt_quad(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Expr> {
    let (poly_expr, q_expr) = match expr {
        Expr::Div(num, den) => (num.as_ref(), match_sqrt(den)?),
        Expr::Mul(a, b) => {
            if let Some(q) = match_inv_sqrt(a) {
                (b.as_ref(), q)
            } else if let Some(q) = match_inv_sqrt(b) {
                (a.as_ref(), q)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let q = extract_quadratic(q_expr, var)?;
    if q.a.is_zero() {
        // Linear radical: handled if poly is constant
        if is_constant_wrt(poly_expr, var) {
            let base = int_inv_sqrt_quad(
                &q,
                var,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            return Some(if poly_expr.is_one() {
                base
            } else {
                Expr::mul(poly_expr.clone(), base)
            });
        }
        return None;
    }
    let coeffs = poly_coeffs_in_var(poly_expr, var)?;
    let max_k = coeffs.len().checked_sub(1)? as u32;
    let table = table_inv_sqrt_quad(
        &q,
        var,
        max_k,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    Some(combine_table(&coeffs, &table))
}

/// Integrate `P(x) * sqrt(a*x^2 + b*x + c)`.
fn try_poly_sqrt_quad(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Expr> {
    if let Some(q_expr) = match_sqrt(expr) {
        let q = extract_quadratic(q_expr, var)?;
        if q.a.is_zero() {
            return None;
        }
        // Compact classic form for ∫ sqrt(a*x^2 + b*x + c) dx
        let sqrt_q = Expr::sqrt(q.expr.clone());
        let two_ax_b = if q.b.is_zero() {
            Expr::mul(Expr::int(2), Expr::mul(q.a.clone(), Expr::var(var)))
        } else {
            Expr::add(
                Expr::mul(Expr::int(2), Expr::mul(q.a.clone(), Expr::var(var))),
                q.b.clone(),
            )
        };
        let t1 = Expr::div(
            Expr::mul(two_ax_b, sqrt_q),
            simplify_c(Expr::mul(Expr::int(4), q.a.clone())),
        );
        let d_neg = q.disc_neg();
        if d_neg.is_zero() {
            return Some(t1);
        }
        let i0 = int_inv_sqrt_quad(
            &q,
            var,
            #[cfg(feature = "assume")]
            assumptions,
        )?;
        let coef = simplify_c(Expr::div(
            d_neg,
            simplify_c(Expr::mul(Expr::int(8), q.a.clone())),
        ));
        return Some(Expr::add(t1, Expr::mul(coef, i0)));
    }
    let Expr::Mul(a, b) = expr else {
        return None;
    };
    let (poly_expr, q_expr) = if let Some(q) = match_sqrt(a) {
        (b.as_ref(), q)
    } else if let Some(q) = match_sqrt(b) {
        (a.as_ref(), q)
    } else {
        return None;
    };
    let q = extract_quadratic(q_expr, var)?;
    if q.a.is_zero() {
        return None;
    }
    let coeffs = poly_coeffs_in_var(poly_expr, var)?;
    let max_k = coeffs.len().checked_sub(1)? as u32;
    let table = table_sqrt_quad(
        &q,
        var,
        max_k,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    Some(combine_table(&coeffs, &table))
}

/// Integrate `(A*x + B) / (a*x^2 + b*x + c)^(3/2)`.
fn try_over_quad_3_2(expr: &Expr, var: &str) -> Option<Expr> {
    let (num, q_expr) = match expr {
        Expr::Div(n, d) => (n.as_ref(), match_3_2(d)?),
        Expr::Mul(a, b) => {
            if let Some(q) = match_inv_3_2(a) {
                (b.as_ref(), q)
            } else if let Some(q) = match_inv_3_2(b) {
                (a.as_ref(), q)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let q = extract_quadratic(q_expr, var)?;
    if q.a.is_zero() {
        return None;
    }
    let d_neg = q.disc_neg(); // 4*a*c - b^2
    if d_neg.is_zero() {
        // Repeated root: R = a * t^2 where t = x + b/(2*a).
        // P(x) / R^(3/2) = P(t - b/(2*a)) * sgn(t) / (a * sqrt(a) * t^3)
        let coeffs = poly_coeffs_in_var(num, var)?;
        return integrate_repeated_root_over_odd_half(&q, &coeffs, 1, var);
    }
    let coeffs = poly_coeffs_in_var(num, var)?;
    if coeffs.len() > 2 {
        return None;
    }
    let b_num = coeffs.first().cloned().unwrap_or_else(|| Expr::int(0));
    let a_num = coeffs.get(1).cloned().unwrap_or_else(|| Expr::int(0));
    let x = Expr::var(var);
    let sqrt_q = Expr::sqrt(q.expr.clone());

    // ∫ 1/Q^(3/2) dx = 2*(2*a*x + b) / ((4*a*c - b^2)*sqrt(Q))
    // ∫ x/Q^(3/2) dx = -2*(b*x + 2*c) / ((4*a*c - b^2)*sqrt(Q))
    let two_ax_b = Expr::add(
        Expr::mul(Expr::int(2), Expr::mul(q.a.clone(), x.clone())),
        q.b.clone(),
    );
    let bx_2c = Expr::add(
        Expr::mul(q.b.clone(), x),
        Expr::mul(Expr::int(2), q.c.clone()),
    );
    let numer = simplify_c(Expr::mul(
        Expr::int(2),
        Expr::sub(Expr::mul(b_num, two_ax_b), Expr::mul(a_num, bx_2c)),
    ));
    Some(Expr::div(numer, Expr::mul(d_neg, sqrt_q)))
}

/// Integrate `k / (a*x^2 + b*x + c)^((2*p + 1)/2)` for integer `p` in `2..=5`
/// using G&R 2.263 eq. 3 reduction:
/// `I_p = 2*(2*a*x + b) / ((2*p - 1)*Δ*R^((2*p - 1)/2)) + 8*a*(p - 1)/((2*p - 1)*Δ) * I_{p-1}`
/// where `Δ = 4*a*c - b^2 != 0`.
fn try_over_quad_odd_half_pow(expr: &Expr, var: &str) -> Option<Expr> {
    let (num, q_expr, p) = match expr {
        Expr::Div(n, d) => {
            let Expr::Pow(q, exp) = d.as_ref() else {
                return None;
            };
            let r = eval_const(exp)?;
            if r.denom() != &BigInt::from(2) {
                return None;
            }
            let numer = r.numer().to_i64()?;
            if numer < 5 || numer % 2 != 1 {
                return None;
            }
            (n.as_ref(), q.as_ref(), ((numer - 1) / 2) as u32)
        }
        _ => return None,
    };
    let q = extract_quadratic(q_expr, var)?;
    if q.a.is_zero() {
        return None;
    }
    let delta = q.disc_neg();
    if delta.is_zero() {
        let coeffs = poly_coeffs_in_var(num, var)?;
        return integrate_repeated_root_over_odd_half(&q, &coeffs, p, var);
    }
    let two_ax_b = Expr::add(
        Expr::mul(Expr::int(2), Expr::mul(q.a.clone(), Expr::var(var))),
        q.b.clone(),
    );
    // Base case p = 1: I_1 = 2*(2*a*x + b) / (Δ * sqrt(R))
    let mut cur = Expr::div(
        Expr::mul(Expr::int(2), two_ax_b.clone()),
        Expr::mul(delta.clone(), Expr::sqrt(q.expr.clone())),
    );
    for k in 2..=p {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let denom_k = Expr::mul(Expr::int(i64::from(2 * k - 1)), delta.clone());
        let r_pow = Expr::pow(
            q.expr.clone(),
            Expr::constant(BigRational::new(BigInt::from(2 * k - 1), BigInt::from(2))),
        );
        let t1 = Expr::div(
            Expr::mul(Expr::int(2), two_ax_b.clone()),
            Expr::mul(denom_k.clone(), r_pow),
        );
        let coef = Expr::div(
            Expr::mul(Expr::int(8 * i64::from(k - 1)), q.a.clone()),
            denom_k,
        );
        cur = Expr::add(t1, Expr::mul(coef, cur));
    }
    Some(if num.is_one() {
        cur
    } else {
        Expr::mul(num.clone(), cur)
    })
}

/// Integrate `P(x) / R^((2*m + 1)/2)` when `Δ = 4*a*c - b^2 == 0` (`R = a*(x + b/(2*a))^2`).
fn integrate_repeated_root_over_odd_half(
    q: &Quadratic,
    coeffs: &[Expr],
    m: u32,
    var: &str,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || m > 5 {
        return None;
    }
    let two_a = simplify_c(Expr::mul(Expr::int(2), q.a.clone()));
    let shift = simplify_c(Expr::div(q.b.clone(), two_a)); // b/(2*a)
    let t_expr = Expr::add(Expr::var(var), shift.clone());
    // Expand P(t - shift) in a fresh variable `__rr_t`
    let mut shifted_poly = Expr::int(0);
    let t_sym = Expr::var("__rr_t");
    let x_sub = Expr::sub(t_sym.clone(), shift);
    for (k, ck) in coeffs.iter().enumerate() {
        if ck.is_zero() {
            continue;
        }
        let term = if k == 0 {
            ck.clone()
        } else {
            Expr::mul(ck.clone(), Expr::pow(x_sub.clone(), Expr::int(k as i64)))
        };
        shifted_poly = Expr::add(shifted_poly, term);
    }
    let t_coeffs = poly_coeffs_in_var(&expand(&shifted_poly), "__rr_t")?;
    let two_m = i64::from(2 * m);
    let mut sum_t = Expr::int(0);
    for (j, cj) in t_coeffs.iter().enumerate() {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if cj.is_zero() {
            continue;
        }
        let j_i = j as i64;
        let term = if j_i == two_m {
            Expr::mul(cj.clone(), Expr::ln(Expr::abs(t_expr.clone())))
        } else {
            let new_exp = j_i - two_m;
            Expr::mul(
                cj.clone(),
                Expr::div(
                    Expr::pow(t_expr.clone(), Expr::int(new_exp)),
                    Expr::int(new_exp),
                ),
            )
        };
        sum_t = Expr::add(sum_t, term);
    }
    let sqrt_a = sqrt_expr(q.a.clone());
    let a_pow_m = if m == 0 {
        Expr::int(1)
    } else {
        Expr::pow(q.a.clone(), Expr::int(i64::from(m)))
    };
    let sgn_t = Expr::div(
        Expr::sqrt(q.expr.clone()),
        Expr::mul(sqrt_a.clone(), t_expr),
    );
    let scale = Expr::mul(sqrt_a, a_pow_m);
    Some(Expr::div(Expr::mul(sgn_t, sum_t), scale))
}

/// Integrate `k / (x^p * sqrt(R))` and `k / (x^p * R^(3/2))` for `p in {2, 3}`
/// (and `k * x^(-p) * R^(-1/2)` / `R^(-3/2)`).
fn try_inv_x_pow_quad_rad(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    // Extract (const_num, x_pow in {2, 3}, is_3_2, q_expr)
    let (num, x_pow, is_3_2, q_expr): (Expr, u32, bool, &Expr) = match expr {
        Expr::Div(n, d) if is_constant_wrt(n, var) => {
            let Expr::Mul(da, db) = d.as_ref() else {
                return None;
            };
            let parse_x_pow = |e: &Expr| -> Option<u32> {
                match e {
                    Expr::Pow(b, exp) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
                        let r = eval_const(exp)?;
                        if r == Rat::from_int(2) {
                            Some(2)
                        } else if r == Rat::from_int(3) {
                            Some(3)
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            };
            fn parse_rad(e: &Expr) -> Option<(bool, &Expr)> {
                if let Some(q) = match_3_2(e) {
                    Some((true, q))
                } else if let Some(q) = match_sqrt(e) {
                    Some((false, q))
                } else {
                    None
                }
            }
            if let (Some(k), Some((is32, q))) = (parse_x_pow(da), parse_rad(db)) {
                ((**n).clone(), k, is32, q)
            } else if let (Some(k), Some((is32, q))) = (parse_x_pow(db), parse_rad(da)) {
                ((**n).clone(), k, is32, q)
            } else {
                return None;
            }
        }
        Expr::Mul(a, b) => {
            let parse_neg_x = |e: &Expr| -> Option<u32> {
                match e {
                    Expr::Pow(b, exp) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
                        let r = eval_const(exp)?;
                        if r == Rat::from_int(-2) {
                            Some(2)
                        } else if r == Rat::from_int(-3) {
                            Some(3)
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            };
            fn parse_neg_rad(e: &Expr) -> Option<(bool, &Expr)> {
                if let Some(q) = match_inv_3_2(e) {
                    Some((true, q))
                } else if let Some(q) = match_inv_sqrt(e) {
                    Some((false, q))
                } else {
                    None
                }
            }
            if let (Some(k), Some((is32, q))) = (parse_neg_x(a), parse_neg_rad(b)) {
                (Expr::int(1), k, is32, q)
            } else if let (Some(k), Some((is32, q))) = (parse_neg_x(b), parse_neg_rad(a)) {
                (Expr::int(1), k, is32, q)
            } else {
                return None;
            }
        }
        _ => return None,
    };

    let q = extract_quadratic(q_expr, var)?;
    let x = Expr::var(var);
    let sqrt_q = Expr::sqrt(q.expr.clone());

    let res = if q.c.is_zero() {
        if q.b.is_zero() {
            return None;
        }
        if !is_3_2 {
            // u = 1/x exact closed forms for ∫ dx / (x^k * sqrt(a*x^2 + b*x))
            match x_pow {
                2 => {
                    // -2*(b - 2*a*x)*sqrt(R) / (3*b^2*x^2)
                    let num_p = Expr::sub(
                        q.b.clone(),
                        Expr::mul(Expr::int(2), Expr::mul(q.a.clone(), x.clone())),
                    );
                    let den_p = Expr::mul(
                        Expr::int(3),
                        Expr::mul(
                            Expr::pow(q.b.clone(), Expr::int(2)),
                            Expr::pow(x, Expr::int(2)),
                        ),
                    );
                    Expr::neg(Expr::div(
                        Expr::mul(Expr::int(2), Expr::mul(num_p, sqrt_q)),
                        den_p,
                    ))
                }
                3 => {
                    // -2*(3*b^2 - 4*a*b*x + 8*a^2*x^2)*sqrt(R) / (15*b^3*x^3)
                    let b2 = Expr::pow(q.b.clone(), Expr::int(2));
                    let a2 = Expr::pow(q.a.clone(), Expr::int(2));
                    let x2 = Expr::pow(x.clone(), Expr::int(2));
                    let poly = Expr::add(
                        Expr::sub(
                            Expr::mul(Expr::int(3), b2),
                            Expr::mul(
                                Expr::int(4),
                                Expr::mul(Expr::mul(q.a.clone(), q.b.clone()), x.clone()),
                            ),
                        ),
                        Expr::mul(Expr::int(8), Expr::mul(a2, x2)),
                    );
                    let den_p = Expr::mul(
                        Expr::int(15),
                        Expr::mul(
                            Expr::pow(q.b.clone(), Expr::int(3)),
                            Expr::pow(x, Expr::int(3)),
                        ),
                    );
                    Expr::neg(Expr::div(
                        Expr::mul(Expr::int(2), Expr::mul(poly, sqrt_q)),
                        den_p,
                    ))
                }
                _ => return None,
            }
        } else {
            // c = 0, b != 0, R^(-3/2): u = 1/x, w = a + b*u = (a*x + b)/x
            // -1/b^(k+2) * sum_{j=0}^{k+1} binomial(k+1, j) * (-a)^(k+1-j) * w^(j-1/2) / (j-1/2)
            let w = Expr::div(Expr::add(Expr::mul(q.a.clone(), x.clone()), q.b.clone()), x);
            let m = x_pow + 1;
            let mut binom_c = BigInt::from(1);
            let mut sum = Expr::int(0);
            for j in 0..=m {
                let half_exp =
                    BigRational::new(BigInt::from(2 * i64::from(j) - 1), BigInt::from(2));
                let neg_a_pow = if m - j == 0 {
                    Expr::int(1)
                } else {
                    Expr::pow(Expr::neg(q.a.clone()), Expr::int(i64::from(m - j)))
                };
                let term = Expr::mul(
                    Expr::mul(
                        Expr::constant(BigRational::from_integer(binom_c.clone())),
                        neg_a_pow,
                    ),
                    Expr::div(
                        Expr::pow(w.clone(), Expr::constant(half_exp.clone())),
                        Expr::constant(half_exp),
                    ),
                );
                sum = Expr::add(sum, term);
                if j < m {
                    binom_c = (&binom_c * BigInt::from(m - j)) / BigInt::from(j + 1);
                }
            }
            Expr::neg(Expr::div(
                sum,
                Expr::pow(q.b.clone(), Expr::int(i64::from(m + 1))),
            ))
        }
    } else {
        // c != 0 (Gradshteyn-Ryzhik 2.266 / 2.269 recurrences)
        let j1 = try_inv_x_sqrt_quad(
            &Expr::div(Expr::int(1), Expr::mul(x.clone(), sqrt_q.clone())),
            var,
            #[cfg(feature = "assume")]
            assumptions,
        )?;
        let c = q.c.clone();
        let b = q.b.clone();
        let a = q.a.clone();
        if !is_3_2 {
            match x_pow {
                2 => {
                    // J_2 = -sqrt(R)/(c*x) - (b/(2*c))*J_1
                    let t1 = Expr::neg(Expr::div(sqrt_q, Expr::mul(c.clone(), x)));
                    if b.is_zero() {
                        t1
                    } else {
                        Expr::sub(t1, Expr::mul(Expr::div(b, Expr::mul(Expr::int(2), c)), j1))
                    }
                }
                3 => {
                    // J_3 = -sqrt(R)/(2*c*x^2) + 3*b*sqrt(R)/(4*c^2*x) + (3*b^2 - 4*a*c)/(8*c^2)*J_1
                    let c2 = Expr::pow(c.clone(), Expr::int(2));
                    let t1 = Expr::neg(Expr::div(
                        sqrt_q.clone(),
                        Expr::mul(
                            Expr::int(2),
                            Expr::mul(c, Expr::pow(x.clone(), Expr::int(2))),
                        ),
                    ));
                    let t2 = Expr::div(
                        Expr::mul(Expr::int(3), Expr::mul(b.clone(), sqrt_q)),
                        Expr::mul(Expr::int(4), Expr::mul(c2.clone(), x)),
                    );
                    let coeff = Expr::div(
                        Expr::sub(
                            Expr::mul(Expr::int(3), Expr::pow(b, Expr::int(2))),
                            Expr::mul(Expr::int(4), Expr::mul(a, q.c)),
                        ),
                        Expr::mul(Expr::int(8), c2),
                    );
                    Expr::add(Expr::add(t1, t2), Expr::mul(coeff, j1))
                }
                _ => return None,
            }
        } else {
            let delta = q.disc_neg();
            if delta.is_zero() {
                return None;
            }
            let two_ax_b = Expr::add(
                Expr::mul(Expr::int(2), Expr::mul(a.clone(), x.clone())),
                b.clone(),
            );
            let k0 = Expr::div(
                Expr::mul(Expr::int(2), two_ax_b),
                Expr::mul(delta, sqrt_q.clone()),
            );
            let k1 = Expr::sub(
                Expr::add(
                    Expr::div(Expr::int(1), Expr::mul(c.clone(), sqrt_q.clone())),
                    Expr::div(j1, c.clone()),
                ),
                Expr::mul(
                    Expr::div(b.clone(), Expr::mul(Expr::int(2), c.clone())),
                    k0.clone(),
                ),
            );
            let k2 = Expr::sub(
                Expr::sub(
                    Expr::neg(Expr::div(
                        Expr::int(1),
                        Expr::mul(c.clone(), Expr::mul(x.clone(), sqrt_q.clone())),
                    )),
                    Expr::mul(
                        Expr::div(
                            Expr::mul(Expr::int(3), b.clone()),
                            Expr::mul(Expr::int(2), c.clone()),
                        ),
                        k1.clone(),
                    ),
                ),
                Expr::mul(Expr::div(Expr::mul(Expr::int(2), a.clone()), c.clone()), k0),
            );
            match x_pow {
                2 => k2,
                3 => Expr::sub(
                    Expr::sub(
                        Expr::neg(Expr::div(
                            Expr::int(1),
                            Expr::mul(
                                Expr::int(2),
                                Expr::mul(c.clone(), Expr::mul(Expr::pow(x, Expr::int(2)), sqrt_q)),
                            ),
                        )),
                        Expr::mul(
                            Expr::div(
                                Expr::mul(Expr::int(5), b),
                                Expr::mul(Expr::int(4), c.clone()),
                            ),
                            k2,
                        ),
                    ),
                    Expr::mul(
                        Expr::div(Expr::mul(Expr::int(3), a), Expr::mul(Expr::int(2), c)),
                        k1,
                    ),
                ),
                _ => return None,
            }
        }
    };

    Some(if num.is_one() {
        res
    } else {
        Expr::mul(num, res)
    })
}

/// Integrate `sqrt(R)/x`, `sqrt(R)/x^2`, `sqrt(R)/x^3`, `sqrt(R^3)/x`, `sqrt(R^3)/x^2`, `sqrt(R^3)/x^3`
/// where `R = a*x^2 + b*x + c` (`a != 0`).
fn try_sqrt_quad_over_x_pow(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Expr> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    let x_pow = match den.as_ref() {
        Expr::Var(v) if v == var => 1u32,
        Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
            let r = eval_const(e)?;
            if r == Rat::from_int(2) {
                2u32
            } else if r == Rat::from_int(3) {
                3u32
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let (is_3_2, q_expr) = if let Some(q) = match_3_2(num) {
        (true, q)
    } else if let Some(q) = match_sqrt(num) {
        (false, q)
    } else {
        return None;
    };
    let q = extract_quadratic(q_expr, var)?;
    if q.a.is_zero() {
        return None;
    }
    let sqrt_q = Expr::sqrt(q.expr.clone());
    let i0 = int_inv_sqrt_quad(
        &q,
        var,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    // Special case c = 0: R = a*x^2 + b*x, no 1/(x*sqrt(R)) term needed!
    if q.c.is_zero() {
        let int_z_sqrt_over_x = || -> Expr {
            let mut res = sqrt_q.clone();
            if !q.b.is_zero() {
                res = Expr::add(
                    res,
                    Expr::mul(simplify_c(Expr::div(q.b.clone(), Expr::int(2))), i0.clone()),
                );
            }
            res
        };
        let int_z_sqrt_over_x2 = || -> Expr {
            Expr::add(
                Expr::neg(Expr::div(
                    Expr::mul(Expr::int(2), sqrt_q.clone()),
                    Expr::var(var),
                )),
                Expr::mul(q.a.clone(), i0.clone()),
            )
        };
        return match (is_3_2, x_pow) {
            (false, 1) => Some(int_z_sqrt_over_x()),
            (false, 2) => Some(int_z_sqrt_over_x2()),
            (false, 3) => {
                // c == 0: ∫ sqrt(a*x^2 + b*x)/x^3 dx
                if q.b.is_zero() {
                    return Some(Expr::neg(Expr::div(sqrt_expr(q.a), Expr::var(var))));
                }
                let t1 = Expr::neg(Expr::div(
                    Expr::mul(Expr::int(2), Expr::pow(q.expr.clone(), Expr::frac(3, 2))),
                    Expr::mul(
                        Expr::int(3),
                        Expr::mul(q.b.clone(), Expr::pow(Expr::var(var), Expr::int(3))),
                    ),
                ));
                let t2 = Expr::mul(
                    Expr::div(q.a.clone(), Expr::mul(Expr::int(3), q.b.clone())),
                    int_z_sqrt_over_x2(),
                );
                Some(Expr::add(t1, t2))
            }
            (true, 1) => {
                // (a*x^2 + b*x)*sqrt(R)/x = (a*x + b)*sqrt(R)
                let poly_part = Expr::add(Expr::mul(q.a.clone(), Expr::var(var)), q.b.clone());
                try_poly_sqrt_quad(
                    &Expr::mul(poly_part, sqrt_q),
                    var,
                    #[cfg(feature = "assume")]
                    assumptions,
                )
            }
            (true, 2) => {
                // (a*x^2 + b*x)*sqrt(R)/x^2 = a*sqrt(R) + b*sqrt(R)/x
                let j0 = try_poly_sqrt_quad(
                    &sqrt_q,
                    var,
                    #[cfg(feature = "assume")]
                    assumptions,
                )?;
                let mut res = Expr::mul(q.a.clone(), j0);
                if !q.b.is_zero() {
                    res = Expr::add(res, Expr::mul(q.b.clone(), int_z_sqrt_over_x()));
                }
                Some(res)
            }
            (true, 3) => {
                // (a*x^2 + b*x)*sqrt(R)/x^3 = a*sqrt(R)/x + b*sqrt(R)/x^2
                let mut res = Expr::mul(q.a.clone(), int_z_sqrt_over_x());
                if !q.b.is_zero() {
                    res = Expr::add(res, Expr::mul(q.b.clone(), int_z_sqrt_over_x2()));
                }
                Some(res)
            }
            _ => None,
        };
    }
    let i_x_sqrt = try_inv_x_sqrt_quad(
        &Expr::div(Expr::int(1), Expr::mul(Expr::var(var), sqrt_q.clone())),
        var,
        #[cfg(feature = "assume")]
        assumptions,
    )?;

    // ∫ sqrt(R)/x dx = sqrt(R) + (b/2)*I_0 + c*∫ dx/(x*sqrt(R))
    let int_sqrt_over_x = || -> Expr {
        let mut res = sqrt_q.clone();
        if !q.b.is_zero() {
            res = Expr::add(
                res,
                Expr::mul(simplify_c(Expr::div(q.b.clone(), Expr::int(2))), i0.clone()),
            );
        }
        Expr::add(res, Expr::mul(q.c.clone(), i_x_sqrt.clone()))
    };
    // ∫ sqrt(R)/x^2 dx = -sqrt(R)/x + a*I_0 + (b/2)*∫ dx/(x*sqrt(R))
    let int_sqrt_over_x2 = || -> Expr {
        let mut res = Expr::add(
            Expr::neg(Expr::div(sqrt_q.clone(), Expr::var(var))),
            Expr::mul(q.a.clone(), i0.clone()),
        );
        if !q.b.is_zero() {
            res = Expr::add(
                res,
                Expr::mul(
                    simplify_c(Expr::div(q.b.clone(), Expr::int(2))),
                    i_x_sqrt.clone(),
                ),
            );
        }
        res
    };

    let int_sqrt_over_x3 = || -> Option<Expr> {
        // sqrt(R)/x^3 = c/(x^3*sqrt(R)) + b/(x^2*sqrt(R)) + a/(x*sqrt(R))
        let j3 = try_inv_x_pow_quad_rad(
            &Expr::div(
                Expr::int(1),
                Expr::mul(Expr::pow(Expr::var(var), Expr::int(3)), sqrt_q.clone()),
            ),
            var,
            #[cfg(feature = "assume")]
            assumptions,
        )?;
        let j2 = try_inv_x_pow_quad_rad(
            &Expr::div(
                Expr::int(1),
                Expr::mul(Expr::pow(Expr::var(var), Expr::int(2)), sqrt_q.clone()),
            ),
            var,
            #[cfg(feature = "assume")]
            assumptions,
        )?;
        let mut res = Expr::add(
            Expr::mul(q.c.clone(), j3),
            Expr::mul(q.a.clone(), i_x_sqrt.clone()),
        );
        if !q.b.is_zero() {
            res = Expr::add(res, Expr::mul(q.b.clone(), j2));
        }
        Some(res)
    };

    match (is_3_2, x_pow) {
        (false, 1) => Some(int_sqrt_over_x()),
        (false, 2) => Some(int_sqrt_over_x2()),
        (false, 3) => int_sqrt_over_x3(),
        (true, 1) => {
            // R^(3/2)/x = (a*x + b)*sqrt(R) + c*sqrt(R)/x
            let poly_part = Expr::add(Expr::mul(q.a.clone(), Expr::var(var)), q.b.clone());
            let j_part = try_poly_sqrt_quad(
                &Expr::mul(poly_part, sqrt_q.clone()),
                var,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            Some(Expr::add(j_part, Expr::mul(q.c.clone(), int_sqrt_over_x())))
        }
        (true, 2) => {
            // R^(3/2)/x^2 = a*sqrt(R) + b*sqrt(R)/x + c*sqrt(R)/x^2
            let j0 = try_poly_sqrt_quad(
                &sqrt_q,
                var,
                #[cfg(feature = "assume")]
                assumptions,
            )?;
            let mut res = Expr::add(
                Expr::mul(q.a.clone(), j0),
                Expr::mul(q.c.clone(), int_sqrt_over_x2()),
            );
            if !q.b.is_zero() {
                res = Expr::add(res, Expr::mul(q.b.clone(), int_sqrt_over_x()));
            }
            Some(res)
        }
        (true, 3) => {
            // R^(3/2)/x^3 = a*sqrt(R)/x + b*sqrt(R)/x^2 + c*sqrt(R)/x^3
            let s3 = int_sqrt_over_x3()?;
            let mut res = Expr::add(
                Expr::mul(q.a.clone(), int_sqrt_over_x()),
                Expr::mul(q.c.clone(), s3),
            );
            if !q.b.is_zero() {
                res = Expr::add(res, Expr::mul(q.b.clone(), int_sqrt_over_x2()));
            }
            Some(res)
        }
        _ => None,
    }
}

/// Integrate `k / (x * R^(3/2))` where `R = a*x^2 + b*x + c`, `c != 0`:
/// `∫ dx / (x * R^(3/2)) = 1/(c*sqrt(R)) - (b/(2c)) * ∫ dx/R^(3/2) + (1/c) * ∫ dx/(x*sqrt(R))`.
fn try_inv_x_quad_3_2(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Expr> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !is_constant_wrt(num, var) {
        return None;
    }
    let Expr::Mul(da, db) = den.as_ref() else {
        return None;
    };
    let q_expr = if matches!(da.as_ref(), Expr::Var(v) if v == var) {
        match_3_2(db)?
    } else if matches!(db.as_ref(), Expr::Var(v) if v == var) {
        match_3_2(da)?
    } else {
        return None;
    };
    let q = extract_quadratic(q_expr, var)?;
    if q.c.is_zero() {
        return None;
    }
    let t1 = Expr::div(
        Expr::int(1),
        Expr::mul(q.c.clone(), Expr::sqrt(q.expr.clone())),
    );
    let i_x_sqrt = try_inv_x_sqrt_quad(
        &Expr::div(
            Expr::int(1),
            Expr::mul(Expr::var(var), Expr::sqrt(q.expr.clone())),
        ),
        var,
        #[cfg(feature = "assume")]
        assumptions,
    )?;
    let mut base = Expr::add(t1, Expr::div(i_x_sqrt, q.c.clone()));
    if !q.b.is_zero() {
        let i_32 = try_over_quad_3_2(
            &Expr::div(Expr::int(1), Expr::pow(q.expr.clone(), Expr::frac(3, 2))),
            var,
        )?;
        let coef = simplify_c(Expr::div(q.b, Expr::mul(Expr::int(2), q.c)));
        base = Expr::sub(base, Expr::mul(coef, i_32));
    }
    Some(if num.is_one() {
        base
    } else {
        Expr::mul((**num).clone(), base)
    })
}

/// Integrate `k / (x * sqrt(a*x^2 + b*x + c))` (full `den1den1`).
fn try_inv_x_sqrt_quad(
    expr: &Expr,
    var: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<Expr> {
    let Expr::Div(num, den) = expr else {
        return None;
    };
    if !is_constant_wrt(num, var) {
        return None;
    }
    let Expr::Mul(da, db) = den.as_ref() else {
        return None;
    };
    let q_expr = if matches!(da.as_ref(), Expr::Var(v) if v == var) {
        match_sqrt(db)?
    } else if matches!(db.as_ref(), Expr::Var(v) if v == var) {
        match_sqrt(da)?
    } else {
        return None;
    };
    let q = extract_quadratic(q_expr, var)?;
    if q.a.is_zero() || q.c.is_zero() {
        return None;
    }
    if !q.b.is_zero() {
        // Full den1den1 via substitution u = 1 / x:
        // ∫ dx / (x * sqrt(a*x^2 + b*x + c)) = -∫ du / sqrt(c*u^2 + b*u + a)
        let u_name = "__ir_u";
        let u_var = Expr::var(u_name);
        let q_u_expr = Expr::add(
            Expr::add(
                Expr::mul(q.c.clone(), Expr::pow(u_var.clone(), Expr::int(2))),
                Expr::mul(q.b.clone(), u_var.clone()),
            ),
            q.a.clone(),
        );
        let q_u = Quadratic {
            a: q.c.clone(),
            b: q.b.clone(),
            c: q.a.clone(),
            expr: q_u_expr,
        };
        let int_u = int_inv_sqrt_quad(
            &q_u,
            u_name,
            #[cfg(feature = "assume")]
            assumptions,
        )?;
        let inv_x = Expr::div(Expr::int(1), Expr::var(var));
        let base = Expr::neg(subst_var_local(&int_u, u_name, &inv_x));
        return Some(if num.is_one() {
            base
        } else {
            Expr::mul(num.as_ref().clone(), base)
        });
    }
    let sqrt_q = Expr::sqrt(q.expr.clone());
    let x = Expr::var(var);
    let base = if let Some(c_rat) = q.const_c() {
        if c_rat.is_positive() {
            let sqrt_c = sqrt_expr(Expr::constant(c_rat));
            Expr::neg(Expr::div(
                Expr::ln(Expr::div(Expr::add(sqrt_c.clone(), sqrt_q), Expr::abs(x))),
                sqrt_c,
            ))
        } else {
            let sqrt_neg_c = sqrt_expr(Expr::constant(-c_rat));
            Expr::div(
                Expr::atan(Expr::div(sqrt_q, sqrt_neg_c.clone())),
                sqrt_neg_c,
            )
        }
    } else {
        let sqrt_c = Expr::sqrt(q.c.clone());
        Expr::neg(Expr::div(
            Expr::ln(Expr::div(Expr::add(sqrt_c.clone(), sqrt_q), Expr::abs(x))),
            sqrt_c,
        ))
    };
    Some(if num.is_one() {
        base
    } else {
        Expr::mul(num.as_ref().clone(), base)
    })
}

fn subst_var_local(e: &Expr, var: &str, rep: &Expr) -> Expr {
    match e {
        Expr::Var(v) if v == var => rep.clone(),
        Expr::Add(a, b) => Expr::add(subst_var_local(a, var, rep), subst_var_local(b, var, rep)),
        Expr::Sub(a, b) => Expr::sub(subst_var_local(a, var, rep), subst_var_local(b, var, rep)),
        Expr::Mul(a, b) => Expr::mul(subst_var_local(a, var, rep), subst_var_local(b, var, rep)),
        Expr::Div(a, b) => Expr::div(subst_var_local(a, var, rep), subst_var_local(b, var, rep)),
        Expr::Pow(a, b) => Expr::pow(subst_var_local(a, var, rep), subst_var_local(b, var, rep)),
        Expr::Neg(a) => Expr::neg(subst_var_local(a, var, rep)),
        Expr::Ln(a) => Expr::ln(subst_var_local(a, var, rep)),
        Expr::Sqrt(a) => Expr::sqrt(subst_var_local(a, var, rep)),
        Expr::Asin(a) => Expr::asin(subst_var_local(a, var, rep)),
        Expr::Atan(a) => Expr::atan(subst_var_local(a, var, rep)),
        Expr::Abs(a) => Expr::abs(subst_var_local(a, var, rep)),
        Expr::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter().map(|a| subst_var_local(a, var, rep)).collect(),
        ),
        _ => e.clone(),
    }
}

/// Chebyshev binomial differential (`chebyf` in `sin.lisp`):
/// `∫ x^m * (a + b*x^n)^p dx` when `(m + 1) / n` is a positive integer `k`.
///
/// Substitutes `u = a + b*x^n`, `du = b*n*x^(n-1) dx`, giving:
/// `1 / (b*n) * ∫ ((u - a)/b)^(k-1) * u^p du`.
fn try_chebyf(expr: &Expr, var: &str) -> Option<Expr> {
    let Expr::Mul(lhs, rhs) = expr else {
        return None;
    };
    try_chebyf_ordered(lhs, rhs, var).or_else(|| try_chebyf_ordered(rhs, lhs, var))
}

fn match_var_power(e: &Expr, var: &str) -> Option<BigRational> {
    match e {
        Expr::Var(v) if v == var => Some(BigRational::one()),
        Expr::Pow(b, exp) if matches!(b.as_ref(), Expr::Var(v) if v == var) => eval_const(exp),
        _ => None,
    }
}

fn match_binomial_power(e: &Expr, var: &str) -> Option<(Expr, Expr, BigRational, BigRational)> {
    let (inner, p) = match e {
        Expr::Sqrt(q) => (
            q.as_ref(),
            BigRational::new(BigInt::from(1), BigInt::from(2)),
        ),
        Expr::Pow(q, exp) => (q.as_ref(), eval_const(exp)?),
        _ => return None,
    };
    // Match a + b*x^n
    let (b_term, a_term) = match inner {
        Expr::Add(l, r) => {
            if is_constant_wrt(l, var) && !is_constant_wrt(r, var) {
                (r.as_ref(), l.as_ref().clone())
            } else if is_constant_wrt(r, var) && !is_constant_wrt(l, var) {
                (l.as_ref(), r.as_ref().clone())
            } else {
                return None;
            }
        }
        Expr::Sub(l, r) => {
            if is_constant_wrt(l, var) && !is_constant_wrt(r, var) {
                return match_binomial_sub(l.as_ref(), r.as_ref(), var, p);
            }
            if is_constant_wrt(r, var) && !is_constant_wrt(l, var) {
                (l.as_ref(), simplify_c(Expr::neg(r.as_ref().clone())))
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let (b, n) = match_coeff_var_pow(b_term, var)?;
    Some((a_term, b, n, p))
}

fn match_binomial_sub(
    a_term: &Expr,
    neg_b_term: &Expr,
    var: &str,
    p: BigRational,
) -> Option<(Expr, Expr, BigRational, BigRational)> {
    let (b_pos, n) = match_coeff_var_pow(neg_b_term, var)?;
    Some((a_term.clone(), simplify_c(Expr::neg(b_pos)), n, p))
}

fn match_coeff_var_pow(e: &Expr, var: &str) -> Option<(Expr, BigRational)> {
    if let Some(n) = match_var_power(e, var) {
        return Some((Expr::int(1), n));
    }
    if let Expr::Mul(l, r) = e {
        if is_constant_wrt(l, var)
            && let Some(n) = match_var_power(r, var)
        {
            return Some((l.as_ref().clone(), n));
        }
        if is_constant_wrt(r, var)
            && let Some(n) = match_var_power(l, var)
        {
            return Some((r.as_ref().clone(), n));
        }
    }
    if let Expr::Neg(inner) = e {
        let (b, n) = match_coeff_var_pow(inner, var)?;
        return Some((simplify_c(Expr::neg(b)), n));
    }
    None
}

fn try_chebyf_ordered(pow_x: &Expr, binom: &Expr, var: &str) -> Option<Expr> {
    let m = match_var_power(pow_x, var)?;
    let (a, b, n, p) = match_binomial_power(binom, var)?;
    if n.is_zero() || b.is_zero() || Rat::is_integer(&p) {
        return None;
    }
    // Check k = (m + 1) / n is a small positive integer
    let k_rat = (&m + BigRational::one()) / &n;
    if !Rat::is_integer(&k_rat) {
        return None;
    }
    let k = k_rat.numer().to_u32()?;
    if !(1..=8).contains(&k) {
        return None;
    }
    // Ignore trivial k=1 case only? Actually k=1 is valid u-sub: u^(p+1)/(b*n*(p+1))!
    let u = simplify_c(Expr::add(
        a.clone(),
        Expr::mul(
            b.clone(),
            Expr::pow(Expr::var(var), Expr::constant(n.clone())),
        ),
    ));
    let mut binom_coeff = BigInt::from(1);
    let km1 = k - 1;
    let mut acc: Option<Expr> = None;

    for j in 0..=km1 {
        // Term in (u - a)^(k-1): C(k-1, j) * (-a)^(k-1-j) * u^(j + p)
        let exp = BigRational::from_integer(BigInt::from(j)) + &p;
        let new_exp = &exp + BigRational::one();
        if new_exp.is_zero() {
            continue;
        }
        let u_int = Expr::div(
            Expr::pow(u.clone(), Expr::constant(new_exp.clone())),
            Expr::constant(new_exp),
        );
        let neg_a_pow = if km1 - j == 0 {
            Expr::int(1)
        } else {
            simplify_c(Expr::pow(
                Expr::neg(a.clone()),
                Expr::int(i64::from(km1 - j)),
            ))
        };
        let term = Expr::mul(
            Expr::constant(BigRational::from_integer(binom_coeff.clone())),
            Expr::mul(neg_a_pow, u_int),
        );
        acc = Some(match acc {
            Some(prev) => Expr::add(prev, term),
            None => term,
        });
        // Update binomial coefficient C(km1, j+1) = C(km1, j) * (km1 - j) / (j + 1)
        if j < km1 {
            binom_coeff = (&binom_coeff * BigInt::from(km1 - j)) / BigInt::from(j + 1);
        }
    }

    let b_pow = if k == 1 {
        b.clone()
    } else {
        Expr::pow(b, Expr::int(i64::from(k)))
    };
    let scale = Expr::mul(b_pow, Expr::constant(n));
    let _ = linear_in_symbolic;
    Some(Expr::div(acc?, scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::differentiate;
    use crate::integrate::integrate;
    use std::collections::HashMap;

    fn assert_antideriv_numeric(integrand: &Expr, var: &str, pts: &[f64]) {
        let f = integrate(integrand, var);
        let df = differentiate(&f, var);
        for &xv in pts {
            let mut env = HashMap::new();
            env.insert(var.to_string(), xv);
            let expected = integrand.eval(&env).expect("eval integrand");
            let got = df.eval(&env).expect("eval diff(F)");
            assert!(
                (expected - got).abs() < 1e-6 * (1.0 + expected.abs()),
                "mismatch at {var}={xv}: expected {expected}, got {got} (F={f})"
            );
        }
    }

    #[test]
    fn inv_sqrt_one_minus_x2() {
        let x = Expr::var("x");
        let e = Expr::div(
            Expr::int(1),
            Expr::sqrt(Expr::sub(Expr::int(1), Expr::pow(x, Expr::int(2)))),
        );
        assert_antideriv_numeric(&e, "x", &[-0.7, -0.3, 0.0, 0.4, 0.8]);
    }

    #[test]
    fn inv_sqrt_x2_plus_1() {
        let x = Expr::var("x");
        let e = Expr::div(
            Expr::int(1),
            Expr::sqrt(Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(1))),
        );
        assert_antideriv_numeric(&e, "x", &[-2.0, -0.5, 0.0, 1.0, 3.0]);
    }

    #[test]
    fn sqrt_x2_plus_1() {
        let x = Expr::var("x");
        let e = Expr::sqrt(Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(1)));
        assert_antideriv_numeric(&e, "x", &[-2.0, 0.0, 1.5, 3.0]);
    }

    #[test]
    fn x2_over_sqrt_x2_plus_4() {
        let x = Expr::var("x");
        let e = Expr::div(
            Expr::pow(x.clone(), Expr::int(2)),
            Expr::sqrt(Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(4))),
        );
        assert_antideriv_numeric(&e, "x", &[-1.5, 0.5, 2.0]);
    }

    #[test]
    fn inv_quad_3_2() {
        let x = Expr::var("x");
        let e = Expr::div(
            Expr::int(1),
            Expr::pow(
                Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(1)),
                Expr::frac(3, 2),
            ),
        );
        assert_antideriv_numeric(&e, "x", &[-2.0, -0.5, 0.0, 1.0, 2.5]);
    }

    #[test]
    fn inv_x_sqrt_x2_plus_1() {
        let x = Expr::var("x");
        let e = Expr::div(
            Expr::int(1),
            Expr::mul(
                x.clone(),
                Expr::sqrt(Expr::add(Expr::pow(x, Expr::int(2)), Expr::int(1))),
            ),
        );
        assert_antideriv_numeric(&e, "x", &[0.5, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn chebyf_x3_sqrt_1_plus_x2() {
        let x = Expr::var("x");
        let e = Expr::mul(
            Expr::pow(x.clone(), Expr::int(3)),
            Expr::sqrt(Expr::add(Expr::int(1), Expr::pow(x, Expr::int(2)))),
        );
        assert_antideriv_numeric(&e, "x", &[0.2, 0.7, 1.5, 2.0]);
    }
}
