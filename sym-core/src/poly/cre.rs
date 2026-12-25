//! Canonical Rational Expressions (CRE) engine (`rat3a`–`rat3e.lisp`).
//!
//! Provides explicit `ratvars`-ordered canonical rational expressions plus the
//! Maxima CRE inspection/manipulation routines:
//! `rat`, `ratdisrep`, `ratnumer`, `ratdenom`, `ratcoef`, `bothcoef`,
//! `hipow`, `lopow`, `content`, `fullratsimp`, and `ratsubst`.

use super::ezgcd::to_primitive_int_poly;
use super::gcd::{poly_div_exact, poly_gcd};
use super::monomial::{Monomial, VarContext};
use super::rat::{Fraction, to_fraction};
use super::resultant::{degree_in_var, split_by_var};
use super::{Poly, PolyError, Term, normalize_terms, remap_terms};
use crate::expr::Expr;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive};

/// Canonical Rational Expression `num / den` with explicit `ratvars` ordering.
#[derive(Debug, Clone)]
pub struct Cre {
    /// Reduced numerator polynomial.
    pub num: Poly,
    /// Reduced denominator polynomial (monic, non-zero).
    pub den: Poly,
    /// Variable ordering (main variable last in Maxima convention, or explicit slice).
    pub ratvars: Vec<String>,
}

impl Cre {
    /// Build a CRE from an expression with optional explicit variable ordering.
    pub fn from_expr(expr: &Expr, ratvars: &[String]) -> Result<Self, PolyError> {
        let mut vars = Vec::new();
        for v in ratvars {
            if !vars.contains(v) {
                vars.push(v.clone());
            }
        }
        let mut auto_vars = Vec::new();
        collect_vars(expr, &mut auto_vars);
        for v in auto_vars {
            if !vars.contains(&v) {
                vars.push(v);
            }
        }
        let mut ctx = VarContext::new();
        for v in &vars {
            ctx.add(v);
        }
        let frac = to_fraction(expr, &ctx)?.reduce();
        Ok(Self {
            num: frac.num,
            den: frac.den,
            ratvars: vars,
        })
    }

    /// Convert this CRE back to a general `Expr` (`ratdisrep`).
    pub fn disrep(&self) -> Expr {
        Fraction {
            num: self.num.clone(),
            den: self.den.clone(),
        }
        .to_expr()
    }

    /// Numerator as a general `Expr` (`ratnumer`).
    pub fn numer(&self) -> Expr {
        self.num.to_expr()
    }

    /// Denominator as a general `Expr` (`ratdenom`).
    pub fn denom(&self) -> Expr {
        self.den.to_expr()
    }
}

fn collect_vars(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Var(name) if !out.contains(name) => {
            out.push(name.clone());
        }
        Expr::Const(_) | Expr::Pi | Expr::E | Expr::Tensor(_, _) => {}
        #[cfg(feature = "complex")]
        Expr::I => {}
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
        | Expr::Factorial(a) => collect_vars(a, out),
        Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Div(a, b)
        | Expr::Pow(a, b)
        | Expr::Atan2(a, b) => {
            collect_vars(a, out);
            collect_vars(b, out);
        }
        Expr::Call(_, args) => {
            for a in args {
                collect_vars(a, out);
            }
        }
        Expr::Derivative(a, b) | Expr::Integral(a, b) => {
            collect_vars(a, out);
            collect_vars(b, out);
        }
        Expr::Sum(a, b, c, d) => {
            collect_vars(a, out);
            collect_vars(b, out);
            collect_vars(c, out);
            collect_vars(d, out);
        }
        Expr::Matrix(rows) => {
            for row in rows {
                for cell in row {
                    collect_vars(cell, out);
                }
            }
        }
        _ => {}
    }
}

/// Return `(numerator, denominator)` of a rational expression after reduction.
pub fn rat_numer_denom(expr: &Expr) -> (Expr, Expr) {
    match Cre::from_expr(expr, &[]) {
        Ok(cre) => (cre.numer(), cre.denom()),
        Err(_) => match expr {
            Expr::Div(n, d) => ((**n).clone(), (**d).clone()),
            other => (other.clone(), Expr::int(1)),
        },
    }
}

/// Return the coefficient of `var^exp` in `expr` (`ratcoef`).
pub fn ratcoef(expr: &Expr, var: &str, exp: i64) -> Expr {
    if exp < 0 {
        return Expr::int(0);
    }
    let Ok(p) = Poly::from_expr(expr) else {
        return Expr::int(0);
    };
    let Some(idx) = p.ctx.index_of(var) else {
        return if exp == 0 { expr.clone() } else { Expr::int(0) };
    };
    let target = exp as u32;
    let terms: Vec<Term> = p
        .terms()
        .iter()
        .filter(|t| t.mono.exponent(idx) == target)
        .map(|t| {
            let mut exps = t.mono.exps().to_vec();
            exps[idx] = 0;
            Term {
                coeff: t.coeff.clone(),
                mono: Monomial::from_exps(exps),
            }
        })
        .collect();
    Poly::from_terms(terms, p.ctx.clone()).to_expr()
}

/// Return `[coeff_of_var, remainder]` for linear extraction (`bothcoef`).
pub fn bothcoef(expr: &Expr, var: &str) -> (Expr, Expr) {
    let c = ratcoef(expr, var, 1);
    let rem = crate::simp::simp(&Expr::sub(
        expr.clone(),
        Expr::mul(c.clone(), Expr::var(var)),
    ));
    (c, rem)
}

/// Highest power of `var` occurring in polynomial `expr` (`hipow`).
pub fn hipow(expr: &Expr, var: &str) -> i64 {
    if let Ok(p) = Poly::from_expr(expr) {
        if let Some(idx) = p.ctx.index_of(var) {
            if p.is_zero() {
                return 0;
            }
            return degree_in_var(&p, idx) as i64;
        }
        return 0;
    }
    // Structural fallback for non-polynomial expressions
    hipow_structural(expr, var).unwrap_or(0)
}

/// Lowest power of `var` occurring in polynomial `expr` (`lopow`).
pub fn lopow(expr: &Expr, var: &str) -> i64 {
    if let Ok(p) = Poly::from_expr(expr) {
        if let Some(idx) = p.ctx.index_of(var) {
            if p.is_zero() {
                return 0;
            }
            return p
                .terms()
                .iter()
                .map(|t| t.mono.exponent(idx))
                .min()
                .unwrap_or(0) as i64;
        }
        return 0;
    }
    lopow_structural(expr, var).unwrap_or(0)
}

fn hipow_structural(expr: &Expr, var: &str) -> Option<i64> {
    match expr {
        Expr::Var(v) if v == var => Some(1),
        Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => match e.as_ref() {
            Expr::Const(r) if r.denom().is_one() => r.numer().to_i64(),
            _ => None,
        },
        Expr::Add(a, b) | Expr::Sub(a, b) => {
            match (hipow_structural(a, var), hipow_structural(b, var)) {
                (Some(x), Some(y)) => Some(x.max(y)),
                (Some(x), None) => Some(x.max(0)),
                (None, Some(y)) => Some(y.max(0)),
                (None, None) => Some(0),
            }
        }
        Expr::Mul(a, b) => Some(hipow_structural(a, var)? + hipow_structural(b, var)?),
        Expr::Neg(a) => hipow_structural(a, var),
        _ => Some(0),
    }
}

fn lopow_structural(expr: &Expr, var: &str) -> Option<i64> {
    match expr {
        Expr::Var(v) if v == var => Some(1),
        Expr::Pow(b, e) if matches!(b.as_ref(), Expr::Var(v) if v == var) => match e.as_ref() {
            Expr::Const(r) if r.denom().is_one() => r.numer().to_i64(),
            _ => None,
        },
        Expr::Add(a, b) | Expr::Sub(a, b) => {
            match (lopow_structural(a, var), lopow_structural(b, var)) {
                (Some(x), Some(y)) => Some(x.min(y)),
                (Some(x), None) => Some(x.min(0)),
                (None, Some(y)) => Some(y.min(0)),
                (None, None) => Some(0),
            }
        }
        Expr::Mul(a, b) => Some(lopow_structural(a, var)? + lopow_structural(b, var)?),
        Expr::Neg(a) => lopow_structural(a, var),
        _ => Some(0),
    }
}

/// Content and primitive part of `expr` with respect to `var` (`content`).
pub fn poly_content(expr: &Expr, var: &str) -> (Expr, Expr) {
    let Ok(p) = Poly::from_expr(expr) else {
        return (Expr::int(1), expr.clone());
    };
    if p.is_zero() {
        return (Expr::int(0), Expr::int(0));
    }
    let Some(idx) = p.ctx.index_of(var) else {
        return (expr.clone(), Expr::int(1));
    };
    let (num_cont, pp_int) = to_primitive_int_poly(&p);
    let p_int = Poly::from_terms(
        pp_int
            .into_iter()
            .map(|(m, c)| Term {
                coeff: BigRational::from_integer(c),
                mono: m,
            })
            .collect(),
        p.ctx.clone(),
    );
    let coeffs = split_by_var(&p_int, idx);
    let mut g: Option<Poly> = None;
    for c in coeffs {
        if c.is_zero() {
            continue;
        }
        g = Some(match g {
            None => c,
            Some(acc) => poly_gcd(&acc, &c),
        });
    }
    let poly_cont = g.unwrap_or_else(|| Poly::constant(BigRational::one(), p.ctx.clone()));
    let pp = poly_div_exact(&p_int, &poly_cont).unwrap_or(p_int);
    let full_cont = poly_cont.scale(&num_cont);
    let _ = (normalize_terms, remap_terms);
    (full_cont.to_expr(), pp.to_expr())
}

/// Fixed-point `ratsimp` (`fullratsimp`), polling cooperative cancellation.
pub fn fullratsimp(expr: &Expr) -> Expr {
    let mut cur = expr.clone();
    for _ in 0..8 {
        if crate::cancel::is_cancelled() {
            return cur;
        }
        let Ok(next) = super::rat::ratsimp(&cur) else {
            break;
        };
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

/// Apply `ratsubst(new_expr, old_expr, target)` iteratively with cancellation checks.
pub fn ratsubst(new_expr: &Expr, old_expr: &Expr, target: &Expr) -> Expr {
    fn go(new_e: &Expr, old_e: &Expr, cur: &Expr, depth: usize) -> Expr {
        if depth > 256 || crate::cancel::is_cancelled() {
            return cur.clone();
        }
        if cur == old_e {
            return new_e.clone();
        }
        match cur {
            Expr::Neg(a) => Expr::neg(go(new_e, old_e, a, depth + 1)),
            Expr::Add(a, b) => Expr::add(
                go(new_e, old_e, a, depth + 1),
                go(new_e, old_e, b, depth + 1),
            ),
            Expr::Sub(a, b) => Expr::sub(
                go(new_e, old_e, a, depth + 1),
                go(new_e, old_e, b, depth + 1),
            ),
            Expr::Mul(a, b) => Expr::mul(
                go(new_e, old_e, a, depth + 1),
                go(new_e, old_e, b, depth + 1),
            ),
            Expr::Div(a, b) => Expr::div(
                go(new_e, old_e, a, depth + 1),
                go(new_e, old_e, b, depth + 1),
            ),
            Expr::Pow(a, b) => {
                // Handle x^(k*m) when substituting x^k
                if let (Expr::Pow(ob, oe), Expr::Const(ce_r), Expr::Const(oe_r)) = (
                    old_e,
                    b.as_ref(),
                    match old_e {
                        Expr::Pow(_, oe) => oe.as_ref(),
                        _ => old_e,
                    },
                ) && a == ob
                    && ce_r.denom().is_one()
                    && oe_r.denom().is_one()
                    && let (Some(ce), Some(oe_i)) = (ce_r.numer().to_i64(), oe_r.numer().to_i64())
                    && oe_i > 0
                    && ce >= oe_i
                {
                    let _ = oe;
                    let q = ce / oe_i;
                    let r = ce % oe_i;
                    let replaced = Expr::pow(new_e.clone(), Expr::int(q));
                    return if r == 0 {
                        replaced
                    } else {
                        Expr::mul(replaced, Expr::pow((**a).clone(), Expr::int(r)))
                    };
                }
                Expr::pow(
                    go(new_e, old_e, a, depth + 1),
                    go(new_e, old_e, b, depth + 1),
                )
            }
            Expr::Abs(a) => Expr::abs(go(new_e, old_e, a, depth + 1)),
            Expr::Sin(a) => Expr::sin(go(new_e, old_e, a, depth + 1)),
            Expr::Cos(a) => Expr::cos(go(new_e, old_e, a, depth + 1)),
            Expr::Tan(a) => Expr::tan(go(new_e, old_e, a, depth + 1)),
            Expr::Exp(a) => Expr::exp(go(new_e, old_e, a, depth + 1)),
            Expr::Ln(a) => Expr::ln(go(new_e, old_e, a, depth + 1)),
            Expr::Sqrt(a) => Expr::sqrt(go(new_e, old_e, a, depth + 1)),
            Expr::Asin(a) => Expr::asin(go(new_e, old_e, a, depth + 1)),
            Expr::Acos(a) => Expr::acos(go(new_e, old_e, a, depth + 1)),
            Expr::Atan(a) => Expr::atan(go(new_e, old_e, a, depth + 1)),
            Expr::Sinh(a) => Expr::sinh(go(new_e, old_e, a, depth + 1)),
            Expr::Cosh(a) => Expr::cosh(go(new_e, old_e, a, depth + 1)),
            Expr::Tanh(a) => Expr::tanh(go(new_e, old_e, a, depth + 1)),
            Expr::Call(name, args) => Expr::Call(
                name.clone(),
                args.iter()
                    .map(|a| go(new_e, old_e, a, depth + 1))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
    let replaced = go(new_expr, old_expr, target, 0);
    super::rat::ratsimp(&replaced).unwrap_or(replaced)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cre_numer_denom_and_ratcoef() {
        let x = Expr::var("x");
        // (x^2 - 1)/(x - 1) = x + 1
        let e = Expr::div(
            Expr::sub(Expr::pow(x.clone(), Expr::int(2)), Expr::int(1)),
            Expr::sub(x.clone(), Expr::int(1)),
        );
        let (n, d) = rat_numer_denom(&e);
        assert_eq!(n, Expr::add(x.clone(), Expr::int(1)));
        assert_eq!(d, Expr::int(1));

        let p = Expr::add(
            Expr::mul(Expr::int(3), Expr::pow(x.clone(), Expr::int(2))),
            Expr::add(Expr::mul(Expr::int(5), x), Expr::int(7)),
        );
        assert_eq!(ratcoef(&p, "x", 2), Expr::int(3));
        assert_eq!(ratcoef(&p, "x", 1), Expr::int(5));
        assert_eq!(hipow(&p, "x"), 2);
        assert_eq!(lopow(&p, "x"), 0);
    }

    #[test]
    fn fullratsimp_and_content() {
        let x = Expr::var("x");
        let p = Expr::add(
            Expr::mul(Expr::int(6), Expr::pow(x.clone(), Expr::int(2))),
            Expr::mul(Expr::int(9), x),
        );
        let (c, _pp) = poly_content(&p, "x");
        assert_eq!(c, Expr::int(3));
    }
}
