//! Real logarithmic and arctangent antiderivative terms (Lazard-Rioboo-Trager).

use crate::expr::Expr;
use crate::poly::Poly;
use crate::poly::factor::factor_poly_list;
use crate::poly::gcd::poly_derivative;
use crate::poly::partfrac::partfrac;
use crate::rational::Rat;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

/// Build `∫ num_const / (a*x + b) dx = (num_const / a) * ln(a*x + b)`.
pub(crate) fn log_over_linear(num_const: &Expr, den_linear: &Expr, a: &BigRational) -> Expr {
    Expr::div(
        Expr::mul(num_const.clone(), Expr::ln(den_linear.clone())),
        Expr::constant(a.clone()),
    )
}

/// Integrate a proper square-free rational function `num / den` in `var` over `R`
/// using Lazard-Rioboo-Trager / real partial-fraction splitting into linear `ln`
/// and irreducible quadratic `ln + atan` terms.
pub(crate) fn integrate_squarefree_rational(num: &Poly, den: &Poly, var: &str) -> Option<Expr> {
    if num.is_zero() {
        return Some(Expr::int(0));
    }
    if den.degree() == 0 {
        let c = den.leading_term()?.coeff.clone();
        return Some(super::integrate(
            &num.scale(&(BigRational::one() / c)).to_expr(),
            var,
        ));
    }

    let (_, factors) = factor_poly_list(den);
    // All factors must be irreducible of degree <= 2 (or have multiplicity 1 and degree <= 2)
    // For higher-degree square-free factors, try derivative-divides (num = k * den')
    // and then full Rothstein-Trager resultant splitting over Q.
    if factors.iter().any(|(f, _)| f.degree() > 2) {
        let dp = poly_derivative(den);
        if !dp.is_zero()
            && let (Some(ln), Some(ld)) = (num.leading_term(), dp.leading_term())
        {
            let k = &ln.coeff / &ld.coeff;
            if &dp.scale(&k) == num {
                return Some(Expr::mul(Expr::constant(k), Expr::ln(den.to_expr())));
            }
        }
        return rothstein_trager(num, den, var);
    }

    let frac_expr = Expr::div(num.to_expr(), den.to_expr());
    let pf = if factors.len() == 1 && factors[0].1 == 1 {
        frac_expr
    } else {
        partfrac(&frac_expr, var).ok()?
    };
    integrate_pf_terms(&pf, var)
}

fn integrate_pf_terms(expr: &Expr, var: &str) -> Option<Expr> {
    match expr {
        Expr::Add(a, b) => Some(Expr::add(
            integrate_pf_terms(a, var)?,
            integrate_pf_terms(b, var)?,
        )),
        Expr::Sub(a, b) => Some(Expr::sub(
            integrate_pf_terms(a, var)?,
            integrate_pf_terms(b, var)?,
        )),
        Expr::Neg(a) => Some(Expr::neg(integrate_pf_terms(a, var)?)),
        Expr::Div(num, den) => integrate_single_term(num, den, var),
        other => {
            if other.is_zero() {
                Some(Expr::int(0))
            } else {
                let res = super::integrate(other, var);
                if super::contains_integral(&res) {
                    None
                } else {
                    Some(res)
                }
            }
        }
    }
}

fn univariate_coeffs(p: &Poly, var: &str) -> Option<(BigRational, BigRational, BigRational)> {
    if p.vars().iter().any(|v| v != var) || p.degree() > 2 {
        return None;
    }
    let mut c2 = BigRational::zero();
    let mut c1 = BigRational::zero();
    let mut c0 = BigRational::zero();
    for t in p.terms() {
        match t.mono.total_degree() {
            0 => c0 = t.coeff.clone(),
            1 => c1 = t.coeff.clone(),
            2 => c2 = t.coeff.clone(),
            _ => return None,
        }
    }
    Some((c2, c1, c0))
}

fn integrate_single_term(num: &Expr, den: &Expr, var: &str) -> Option<Expr> {
    let pn = Poly::from_expr(num).ok()?;
    let pd = Poly::from_expr(den).ok()?;
    if pn.is_zero() {
        return Some(Expr::int(0));
    }
    if pd.degree() == 1 {
        let (_, a, _) = univariate_coeffs(&pd, var)?;
        if a.is_zero() {
            return None;
        }
        return Some(log_over_linear(num, den, &a));
    }
    if pd.degree() == 2 {
        let (_, a_num, b_num) = univariate_coeffs(&pn, var)?;
        let (p, q, r) = univariate_coeffs(&pd, var)?;
        let two = Rat::from_int(2);
        let four = Rat::from_int(4);
        // Split (A*x + B) / (p*x^2 + q*x + r) = (A/(2p))*(2px + q)/(px^2+qx+r) + C/(px^2+qx+r)
        let mut acc: Option<Expr> = None;
        if !a_num.is_zero() {
            let log_coeff = &a_num / (&two * &p);
            let log_term = Expr::mul(Expr::constant(log_coeff), Expr::ln(den.clone()));
            acc = Some(log_term);
        }
        let c_rem = &b_num - (&a_num * &q) / (&two * &p);
        if !c_rem.is_zero() {
            let disc = &q * &q - &four * &p * &r;
            if disc.is_negative() {
                // D = (4*p*r - q^2) / (4*p^2) > 0
                let d_rat = (-&disc) / (&four * &p * &p);
                let sqrt_d = exact_sqrt_expr(&d_rat);
                let shift = &q / (&two * &p);
                let arg_num = if shift.is_zero() {
                    Expr::var(var)
                } else {
                    Expr::add(Expr::var(var), Expr::constant(shift))
                };
                let atan_arg = Expr::div(arg_num, sqrt_d.clone());
                let atan_coeff =
                    Expr::div(Expr::constant(c_rem), Expr::mul(Expr::constant(p), sqrt_d));
                let atan_term = Expr::mul(atan_coeff, Expr::atan(atan_arg));
                acc = Some(match acc {
                    Some(prev) => Expr::add(prev, atan_term),
                    None => atan_term,
                });
            } else {
                return None;
            }
        }
        return acc.or_else(|| Some(Expr::int(0)));
    }
    None
}

fn exact_sqrt_expr(r: &BigRational) -> Expr {
    if r.is_one() {
        return Expr::int(1);
    }
    let ns = r.numer().sqrt();
    let ds = r.denom().sqrt();
    if &ns * &ns == *r.numer() && &ds * &ds == *r.denom() {
        Expr::constant(BigRational::new(ns, ds))
    } else {
        Expr::sqrt(Expr::constant(r.clone()))
    }
}

/// Full Rothstein-Trager resultant splitting for proper square-free `num / den` in `var`.
///
/// Forms `R(t) = Res_x(den(x), num(x) - t * den'(x))` and factors `R(t)` over `Q`.
/// - For each linear factor `(t - c)` (rational root `c`), contributes
///   `c * ln(gcd(den(x), num(x) - c * den'(x)))`.
/// - When `R(t)` splits into linear factors over `Q`, returns the exact elementary sum.
fn rothstein_trager(num: &Poly, den: &Poly, var: &str) -> Option<Expr> {
    use crate::poly::VarContext;
    use crate::poly::gcd::poly_gcd;
    use crate::poly::resultant::resultant;

    if crate::cancel::is_cancelled() {
        return None;
    }
    let dp = poly_derivative(den);
    if dp.is_zero() {
        return None;
    }

    // Build shared variable context containing (var, "__rt_t")
    let t_var = "__rt_t";
    let mut ctx = VarContext::new();
    ctx.add(var);
    ctx.add(t_var);

    let d_bi = Poly::from_expr_with_ctx(&den.to_expr(), &ctx).ok()?;
    let a_bi = Poly::from_expr_with_ctx(&num.to_expr(), &ctx).ok()?;
    let dp_bi = Poly::from_expr_with_ctx(&dp.to_expr(), &ctx).ok()?;
    let t_poly = Poly::from_expr_with_ctx(&Expr::var(t_var), &ctx).ok()?;
    let inner = a_bi.sub(&t_poly.mul(&dp_bi));

    let res_t = resultant(&d_bi, &inner, var);
    if res_t.is_zero() || res_t.is_constant() {
        return None;
    }

    let (_, t_factors) = factor_poly_list(&res_t);
    // Require all irreducible factors of R(t) to be linear (rational roots)
    if t_factors.iter().any(|(f, _)| f.degree() != 1) {
        return None;
    }

    let mut acc: Option<Expr> = None;
    for (fac, _) in t_factors {
        if crate::cancel::is_cancelled() {
            return None;
        }
        // fac = c1 * t + c0  =>  root = -c0 / c1
        let mut c1 = BigRational::zero();
        let mut c0 = BigRational::zero();
        for term in fac.terms() {
            match term.mono.total_degree() {
                1 => c1 = term.coeff.clone(),
                0 => c0 = term.coeff.clone(),
                _ => return None,
            }
        }
        if c1.is_zero() {
            return None;
        }
        let root = -c0 / c1;
        if root.is_zero() {
            continue;
        }
        let diff_poly = num.sub(&dp.scale(&root));
        let g = poly_gcd(den, &diff_poly);
        if g.degree() == 0 {
            continue;
        }
        let term = if root.is_one() {
            Expr::ln(g.to_expr())
        } else {
            Expr::mul(Expr::constant(root), Expr::ln(g.to_expr()))
        };
        acc = Some(match acc {
            Some(prev) => Expr::add(prev, term),
            None => term,
        });
    }
    acc.or_else(|| Some(Expr::int(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::differentiate;
    use crate::integrate::integrate;
    use crate::poly::ratsimp;

    #[test]
    fn rothstein_trager_rational_roots() {
        // ∫ (2x^2 + 1) / (x^3 + x) dx = ∫ (1/x + x/(x^2+1)) dx
        // Wait: better test irreducible cubic/quartic where num = c1*g1'/g1 + ...
        // e.g. ∫ (3x^2 - 1) / (x^3 - x + 1) dx = ln(x^3 - x + 1)
        let x = Expr::var("x");
        let den = Expr::add(
            Expr::sub(Expr::pow(x.clone(), Expr::int(3)), x.clone()),
            Expr::int(1),
        );
        let num = Expr::sub(
            Expr::mul(Expr::int(3), Expr::pow(x, Expr::int(2))),
            Expr::int(1),
        );
        let f = Expr::div(num, den);
        let antideriv = integrate(&f, "x");
        let diff = ratsimp(&Expr::sub(differentiate(&antideriv, "x"), f)).unwrap();
        assert!(diff.is_zero(), "expected 0, got {diff}");
    }
}
