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
        return rothstein_trager(num, den, var).or_else(|| try_biquadratic_const(num, den, var));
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
    // Support both linear factors (rational roots) and irreducible quadratic factors
    // with negative discriminant (complex conjugate pairs α ± i·β) via Lazard-Rioboo-Trager.
    if t_factors.iter().any(|(f, _)| f.degree() > 2) {
        return None;
    }

    let mut acc: Option<Expr> = None;
    for (fac, _) in t_factors {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if fac.degree() == 1 {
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
        } else if fac.degree() == 2 {
            let term = lrt_quadratic_factor(num, den, &dp, &fac)?;
            acc = Some(match acc {
                Some(prev) => Expr::add(prev, term),
                None => term,
            });
        } else {
            return None;
        }
    }
    acc.or_else(|| try_biquadratic_const(num, den, var))
}

/// Exact real antiderivative for `k / (x^4 + 1)` (and general `k / (a*x^4 + c)` with `a, c > 0`):
/// `∫ dx / (x^4 + 1) = ln((x^2 + sqrt(2)*x + 1)/(x^2 - sqrt(2)*x + 1)) / (4*sqrt(2))`
/// `                 + (atan(sqrt(2)*x + 1) + atan(sqrt(2)*x - 1)) / (2*sqrt(2))`.
fn try_biquadratic_const(num: &Poly, den: &Poly, var: &str) -> Option<Expr> {
    if num.degree() != 0 || den.degree() != 4 {
        return None;
    }
    let k = num.leading_term()?.coeff.clone();
    let mut c4 = BigRational::zero();
    let mut c0 = BigRational::zero();
    for t in den.terms() {
        match t.mono.total_degree() {
            4 => c4 = t.coeff.clone(),
            0 => c0 = t.coeff.clone(),
            _ => return None,
        }
    }
    if !c4.is_positive() || !c0.is_positive() {
        return None;
    }
    // Scale u = (c4/c0)^(1/4) * x so a*x^4 + c = c * (u^4 + 1)
    let ratio = &c4 / &c0;
    let s = if ratio.is_one() {
        Expr::int(1)
    } else {
        Expr::pow(Expr::constant(ratio), Expr::frac(1, 4))
    };
    let u = if s.is_one() {
        Expr::var(var)
    } else {
        Expr::mul(s.clone(), Expr::var(var))
    };
    let sq2 = Expr::sqrt(Expr::int(2));
    let u2 = Expr::pow(u.clone(), Expr::int(2));
    let sq2_u = Expr::mul(sq2.clone(), u);
    let log_part = Expr::div(
        Expr::ln(Expr::div(
            Expr::add(Expr::add(u2.clone(), sq2_u.clone()), Expr::int(1)),
            Expr::add(Expr::sub(u2, sq2_u.clone()), Expr::int(1)),
        )),
        Expr::mul(Expr::int(4), sq2.clone()),
    );
    let atan_part = Expr::div(
        Expr::add(
            Expr::atan(Expr::add(sq2_u.clone(), Expr::int(1))),
            Expr::atan(Expr::sub(sq2_u, Expr::int(1))),
        ),
        Expr::mul(Expr::int(2), sq2),
    );
    let base = Expr::add(log_part, atan_part);
    let scale = Expr::div(Expr::constant(k), Expr::mul(Expr::constant(c0), s));
    Some(Expr::mul(scale, base))
}

/// Handle an irreducible quadratic factor `c2 * t^2 + c1 * t + c0` of the
/// Rothstein-Trager resultant `R(t)` with negative discriminant `4*c2*c0 - c1^2 > 0`.
///
/// The complex conjugate roots are `α ± β * sqrt(-1)` where:
/// `α = -c1 / (2*c2)`, `β_sq = (4*c2*c0 - c1^2) / (4*c2^2) > 0`.
/// Computes `gcd(den, num - (α + sqrt(-β_sq)) * den') = u(x) + sqrt(-β_sq) * v(x)`
/// over `Q(sqrt(-β_sq))[x]` and emits:
/// `α * ln(u^2 + β_sq * v^2) + 2 * sqrt(β_sq) * atan(u / (sqrt(β_sq) * v))`.
fn lrt_quadratic_factor(num: &Poly, den: &Poly, dp: &Poly, fac: &Poly) -> Option<Expr> {
    let mut c2 = BigRational::zero();
    let mut c1 = BigRational::zero();
    let mut c0 = BigRational::zero();
    for term in fac.terms() {
        match term.mono.total_degree() {
            2 => c2 = term.coeff.clone(),
            1 => c1 = term.coeff.clone(),
            0 => c0 = term.coeff.clone(),
            _ => return None,
        }
    }
    if c2.is_zero() {
        return None;
    }
    let two = Rat::from_int(2);
    let four = Rat::from_int(4);
    let disc_neg = &four * &c2 * &c0 - &c1 * &c1;
    if !disc_neg.is_positive() {
        return None;
    }
    let alpha = -&c1 / (&two * &c2);
    let beta_sq = &disc_neg / (&four * &c2 * &c2);

    // Elements of Q(sqrt(-beta_sq))[x] are pairs (re, im) representing re + im * sqrt(-beta_sq)
    let ctx = den.ctx.clone();
    let zero_p = Poly::zero(ctx.clone());
    let a0 = (den.clone(), zero_p.clone());
    let b0 = (num.sub(&dp.scale(&alpha)), dp.scale(&(-BigRational::one())));
    let (u, v) = gauss_poly_gcd(a0, b0, &beta_sq, &ctx)?;
    if u.is_zero() && v.is_zero() {
        return None;
    }
    let u_expr = u.to_expr();
    let v_expr = v.to_expr();
    let beta_expr = exact_sqrt_expr(&beta_sq);

    let mut out: Option<Expr> = None;
    if !alpha.is_zero() {
        let norm_sq = u.mul(&u).add(&v.mul(&v).scale(&beta_sq));
        let log_term = Expr::mul(Expr::constant(alpha), Expr::ln(norm_sq.to_expr()));
        out = Some(log_term);
    }
    if !v.is_zero() {
        let atan_arg = Expr::div(u_expr, Expr::mul(beta_expr.clone(), v_expr));
        let atan_term = Expr::mul(Expr::mul(Expr::int(2), beta_expr), Expr::atan(atan_arg));
        out = Some(match out {
            Some(prev) => Expr::add(prev, atan_term),
            None => atan_term,
        });
    }
    out
}

/// Univariate Euclidean GCD over `Q(ω)[x]` where `ω^2 = -d` (`d > 0`).
fn gauss_poly_gcd(
    mut a: (Poly, Poly),
    mut b: (Poly, Poly),
    d: &BigRational,
    ctx: &crate::poly::VarContext,
) -> Option<(Poly, Poly)> {
    let mut iters = 0usize;
    while !b.0.is_zero() || !b.1.is_zero() {
        iters += 1;
        if iters > 64 || crate::cancel::is_cancelled() {
            return None;
        }
        let r = gauss_poly_rem(&a, &b, d, ctx)?;
        a = b;
        b = r;
    }
    Some(a)
}

fn gauss_deg(p: &(Poly, Poly)) -> i64 {
    let d0 = if p.0.is_zero() {
        -1
    } else {
        p.0.degree() as i64
    };
    let d1 = if p.1.is_zero() {
        -1
    } else {
        p.1.degree() as i64
    };
    d0.max(d1)
}

fn gauss_lead(p: &(Poly, Poly), deg: u64) -> (BigRational, BigRational) {
    let mut lr = BigRational::zero();
    let mut li = BigRational::zero();
    for t in p.0.terms() {
        if t.mono.total_degree() == deg {
            lr += &t.coeff;
        }
    }
    for t in p.1.terms() {
        if t.mono.total_degree() == deg {
            li += &t.coeff;
        }
    }
    (lr, li)
}

fn gauss_poly_rem(
    a: &(Poly, Poly),
    b: &(Poly, Poly),
    d: &BigRational,
    ctx: &crate::poly::VarContext,
) -> Option<(Poly, Poly)> {
    let mut rem = a.clone();
    let deg_b = gauss_deg(b);
    if deg_b < 0 {
        return None;
    }
    let (br, bi) = gauss_lead(b, deg_b as u64);
    let b_norm = &br * &br + &bi * &bi * d;
    if b_norm.is_zero() {
        return None;
    }
    let mut steps = 0usize;
    loop {
        steps += 1;
        if steps > 64 || crate::cancel::is_cancelled() {
            return None;
        }
        let deg_r = gauss_deg(&rem);
        if deg_r < deg_b {
            break;
        }
        let (rr, ri) = gauss_lead(&rem, deg_r as u64);
        // (rr + ri*w) / (br + bi*w) with w^2 = -d
        let qr = (&rr * &br + &ri * &bi * d) / &b_norm;
        let qi = (&ri * &br - &rr * &bi) / &b_norm;
        let shift = (deg_r - deg_b) as u32;
        let shift_poly = if shift == 0 {
            Poly::constant(BigRational::one(), ctx.clone())
        } else {
            let x_var = b.0.vars().first().or_else(|| b.1.vars().first())?;
            let mut e = Expr::var(x_var);
            if shift > 1 {
                e = Expr::pow(e, Expr::int(i64::from(shift)));
            }
            Poly::from_expr_with_ctx(&e, ctx).ok()?
        };
        let q_re = shift_poly.scale(&qr);
        let q_im = shift_poly.scale(&qi);
        // q * b = (q_re*b.0 - d*q_im*b.1) + w*(q_re*b.1 + q_im*b.0)
        let sub_re = q_re.mul(&b.0).sub(&q_im.mul(&b.1).scale(d));
        let sub_im = q_re.mul(&b.1).add(&q_im.mul(&b.0));
        rem.0 = rem.0.sub(&sub_re);
        rem.1 = rem.1.sub(&sub_im);
    }
    Some(rem)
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

    #[test]
    fn rothstein_trager_quadratic_x4_plus_1() {
        // ∫ 1 / (x^4 + 1) dx — irreducible quartic over Q whose R(t) splits into quadratics
        let x = Expr::var("x");
        let f = Expr::div(
            Expr::int(1),
            Expr::add(Expr::pow(x, Expr::int(4)), Expr::int(1)),
        );
        let antideriv = integrate(&f, "x");
        assert!(
            !crate::integrate::contains_integral(&antideriv),
            "expected closed form for 1/(x^4+1), got {antideriv}"
        );
        let df = differentiate(&antideriv, "x");
        let mut env = std::collections::HashMap::new();
        for xv in [-0.7, 0.2, 0.9, 1.8] {
            env.insert("x".to_string(), xv);
            let got = df.eval(&env).expect("eval df");
            let exp = f.eval(&env).expect("eval f");
            assert!(
                (got - exp).abs() < 1e-6 * (1.0 + exp.abs()),
                "mismatch at x={xv}: got {got}, expected {exp}, F={antideriv}"
            );
        }
    }
}
