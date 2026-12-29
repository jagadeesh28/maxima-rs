//! Gamma, Beta, Psi, and Error functions.
//!
//! Citations:
//! - Maxima 5.50: `src/specfn.lisp`, `src/comm.lisp:481`, `src/combin.lisp:41-43`.
//! - Abramowitz & Stegun: Handbook of Mathematical Functions, Ch. 6, 7.

use crate::diff::differentiate;
use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use crate::specfn::SpecialFnKind;

/// Evaluate known exact values of the Gamma function $\Gamma(z)$.
///
/// Maxima `src/asum.lisp`, `src/combin.lisp`.
pub fn gamma_eval(z: &Expr) -> Option<Expr> {
    match z {
        Expr::Const(r) if Rat::is_integer(r) => {
            let n = r.to_integer();
            if n <= num_bigint::BigInt::from(0) {
                None // Pole at non-positive integers
            } else if n == num_bigint::BigInt::from(1) || n == num_bigint::BigInt::from(2) {
                Some(Expr::int(1))
            } else {
                // Gamma(n) = (n-1)!
                let n_minus_1 = n - 1;
                let fact = Rat::factorial(&BigRational::from_integer(n_minus_1))?;
                Some(Expr::constant(fact))
            }
        }
        Expr::Const(r) if r == &BigRational::new(1.into(), 2.into()) => {
            // Gamma(1/2) = sqrt(pi)
            Some(Expr::sqrt(Expr::pi()))
        }
        Expr::Const(r) if r == &BigRational::new(3.into(), 2.into()) => {
            // Gamma(3/2) = (1/2)*sqrt(pi)
            Some(Expr::mul(
                Expr::constant(BigRational::new(1.into(), 2.into())),
                Expr::sqrt(Expr::pi()),
            ))
        }
        Expr::Const(r) => {
            // Half-integer Gamma(k + 1/2) for -10 <= k <= 10
            let half = BigRational::new(1.into(), 2.into());
            let shifted = Rat::sub(r, &half);
            if Rat::is_integer(&shifted) {
                use num_traits::ToPrimitive;
                let k = shifted.to_integer().to_i64()?;
                if (-10..=10).contains(&k) {
                    let one = BigRational::from_integer(1.into());
                    let mut coeff = BigRational::from_integer(1.into());
                    if k > 0 {
                        let mut cur = half;
                        for _ in 0..k {
                            coeff = Rat::mul(&coeff, &cur);
                            cur = Rat::add(&cur, &one);
                        }
                    } else if k < 0 {
                        let mut cur = Rat::sub(&half, &one);
                        for _ in 0..(-k) {
                            coeff = Rat::div(&coeff, &cur)?;
                            cur = Rat::sub(&cur, &one);
                        }
                    }
                    return Some(Expr::mul(Expr::constant(coeff), Expr::sqrt(Expr::pi())));
                }
            }
            None
        }
        _ => None,
    }
}

/// Evaluate known exact values of the Beta function $\beta(a, b) = \frac{\Gamma(a)\Gamma(b)}{\Gamma(a+b)}$.
///
/// Maxima `src/combin.lisp:41-43`.
pub fn beta_eval(a: &Expr, b: &Expr) -> Option<Expr> {
    let ga = gamma_eval(a)?;
    let gb = gamma_eval(b)?;
    let sum = match (a, b) {
        (Expr::Const(ra), Expr::Const(rb)) => Expr::constant(Rat::add(ra, rb)),
        _ => Expr::add(a.clone(), b.clone()),
    };
    let g_sum = gamma_eval(&sum)?;
    match (ga, gb, g_sum) {
        (Expr::Const(ra), Expr::Const(rb), Expr::Const(rc)) if !Rat::is_zero(&rc) => {
            Some(Expr::constant(Rat::div(&Rat::mul(&ra, &rb), &rc)?))
        }
        (ea, eb, ec) => Some(Expr::div(Expr::mul(ea, eb), ec)),
    }
}

/// Evaluate known exact values of the Error function $\text{erf}(z)$.
///
/// Maxima `src/comm.lisp:481`.
pub fn erf_eval(z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        Some(Expr::int(0))
    } else if let Expr::Neg(inner) = z {
        Some(Expr::neg(Expr::erf((**inner).clone())))
    } else {
        None
    }
}

/// Evaluate known exact values of the Complementary Error function $\text{erfc}(z)$.
pub fn erfc_eval(z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        Some(Expr::int(1))
    } else {
        None
    }
}

/// Differentiate $\Gamma(u)$ with respect to `var`:
///
/// $$\frac{d}{dx} \Gamma(u) = \Gamma(u) \cdot \psi_0(u) \cdot \frac{du}{dx}$$
///
/// Maxima 5.50 `src/comm.lisp`, `src/specfn.lisp`.
pub fn diff_gamma(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let u = &args[0];
    let du = differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let gamma_term = Expr::special_fn(SpecialFnKind::Gamma, vec![u.clone()]);
    let psi_term = Expr::special_fn(SpecialFnKind::Psi, vec![Expr::int(0), u.clone()]);
    let d = Expr::mul(gamma_term, psi_term);
    if du.is_one() { d } else { Expr::mul(d, du) }
}

/// Differentiate $\beta(a, b)$ with respect to `var`:
///
/// $$\frac{d}{dx} \beta(a, b) = \beta(a, b) \left( (\psi_0(a) - \psi_0(a+b)) \frac{da}{dx} + (\psi_0(b) - \psi_0(a+b)) \frac{db}{dx} \right)$$
///
/// Maxima 5.50 `src/combin.lisp:41-43`.
pub fn diff_beta(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let a = &args[0];
    let b = &args[1];
    let da = differentiate(a, var);
    let db = differentiate(b, var);

    if da.is_zero() && db.is_zero() {
        return Expr::int(0);
    }

    let a_plus_b = Expr::add(a.clone(), b.clone());
    let psi_ab = Expr::special_fn(SpecialFnKind::Psi, vec![Expr::int(0), a_plus_b]);
    let beta_term = Expr::special_fn(SpecialFnKind::Beta, vec![a.clone(), b.clone()]);

    let mut inner_terms = Vec::new();
    if !da.is_zero() {
        let psi_a = Expr::special_fn(SpecialFnKind::Psi, vec![Expr::int(0), a.clone()]);
        let diff_a = Expr::sub(psi_a, psi_ab.clone());
        inner_terms.push(if da.is_one() {
            diff_a
        } else {
            Expr::mul(diff_a, da)
        });
    }
    if !db.is_zero() {
        let psi_b = Expr::special_fn(SpecialFnKind::Psi, vec![Expr::int(0), b.clone()]);
        let diff_b = Expr::sub(psi_b, psi_ab);
        inner_terms.push(if db.is_one() {
            diff_b
        } else {
            Expr::mul(diff_b, db)
        });
    }

    let combined = match inner_terms.len() {
        0 => Expr::int(0),
        1 => inner_terms.remove(0),
        _ => Expr::add(inner_terms.remove(0), inner_terms.remove(0)),
    };

    Expr::mul(beta_term, combined)
}

/// Differentiate Polygamma $\psi_n(u)$ with respect to `var`:
///
/// $$\frac{\partial}{\partial u} \psi_n(u) = \psi_{n+1}(u)$$
///
/// Maxima 5.50 `src/comm.lisp:496-501` (`defgrad $psi`).
pub fn diff_psi(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let (n, u) = if args.len() == 1 {
        (Expr::int(0), &args[0])
    } else {
        (args[0].clone(), &args[1])
    };
    let du = differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let next_n = match &n {
        Expr::Const(r) => Expr::constant(Rat::add(r, &Rat::from_int(1))),
        _ => Expr::add(n, Expr::int(1)),
    };
    let psi_next = Expr::special_fn(SpecialFnKind::Psi, vec![next_n, u.clone()]);
    if du.is_one() {
        psi_next
    } else {
        Expr::mul(psi_next, du)
    }
}

/// Differentiate $\text{erf}(u)$ with respect to `var`:
///
/// $$\frac{d}{dx} \text{erf}(u) = \frac{2}{\sqrt{\pi}} e^{-u^2} \frac{du}{dx}$$
///
/// Maxima 5.50 `src/comm.lisp:481-482`.
pub fn diff_erf(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let u = &args[0];
    let du = differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    // 2 / sqrt(pi) * exp(-u^2) * du
    let coeff = Expr::div(Expr::int(2), Expr::sqrt(Expr::pi()));
    let exp_term = Expr::exp(Expr::neg(Expr::pow(u.clone(), Expr::int(2))));
    let deriv = Expr::mul(coeff, exp_term);
    if du.is_one() {
        deriv
    } else {
        Expr::mul(deriv, du)
    }
}

/// Differentiate $\text{erfc}(u)$ with respect to `var`:
///
/// $$\frac{d}{dx} \text{erfc}(u) = -\frac{2}{\sqrt{\pi}} e^{-u^2} \frac{du}{dx}$$
pub fn diff_erfc(args: &[Expr], var: &str) -> Expr {
    Expr::neg(diff_erf(args, var))
}

/// Evaluate exact symbolic reductions of the upper incomplete Gamma function $\Gamma(a, z)$.
///
/// Maxima 5.50 `src/gamma.lisp` (`simp-gamma-incomplete`):
/// - $\Gamma(a, 0) = \Gamma(a)$
/// - $\Gamma(1, z) = e^{-z}$
/// - $\Gamma(n+1, z) = n\Gamma(n, z) + z^n e^{-z}$ for integer $n \ge 1$
/// - $\Gamma(1/2, z) = \sqrt{\pi}\,\operatorname{erfc}(\sqrt{z})$ and half-integer recurrences
pub fn gamma_incomplete_eval(a: &Expr, z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        return gamma_eval(a);
    }
    if let Expr::Const(r) = a {
        let one = BigRational::from_integer(1.into());
        let half = BigRational::new(1.into(), 2.into());
        if Rat::is_integer(r) {
            use num_traits::ToPrimitive;
            let n = r.to_integer().to_i64()?;
            if (1..=20).contains(&n) {
                let exp_neg_z = Expr::exp(Expr::neg(z.clone()));
                let mut cur = exp_neg_z.clone(); // Gamma(1, z) = e^{-z}
                for k in 1..n {
                    // Gamma(k+1, z) = k * Gamma(k, z) + z^k * e^{-z}
                    let z_pow = if k == 1 {
                        z.clone()
                    } else {
                        Expr::pow(z.clone(), Expr::int(k))
                    };
                    let term = Expr::mul(z_pow, exp_neg_z.clone());
                    let scaled = if k == 1 {
                        cur
                    } else {
                        Expr::mul(Expr::int(k), cur)
                    };
                    cur = Expr::add(scaled, term);
                }
                return Some(cur);
            }
        } else if r == &half {
            return Some(Expr::mul(
                Expr::sqrt(Expr::pi()),
                Expr::erfc(Expr::sqrt(z.clone())),
            ));
        } else {
            // Check half-integer a = k + 1/2 for -10 <= k <= 10
            let shifted = Rat::sub(r, &half);
            if Rat::is_integer(&shifted) {
                use num_traits::ToPrimitive;
                let k = shifted.to_integer().to_i64()?;
                if (-10..=10).contains(&k) {
                    let exp_neg_z = Expr::exp(Expr::neg(z.clone()));
                    let mut cur =
                        Expr::mul(Expr::sqrt(Expr::pi()), Expr::erfc(Expr::sqrt(z.clone())));
                    if k > 0 {
                        let mut cur_a = half.clone();
                        for _ in 0..k {
                            // Gamma(a+1, z) = a * Gamma(a, z) + z^a * e^{-z}
                            let term = Expr::mul(
                                Expr::pow(z.clone(), Expr::constant(cur_a.clone())),
                                exp_neg_z.clone(),
                            );
                            cur = Expr::add(Expr::mul(Expr::constant(cur_a.clone()), cur), term);
                            cur_a = Rat::add(&cur_a, &one);
                        }
                        return Some(cur);
                    } else {
                        // Downward: Gamma(a, z) = (Gamma(a+1, z) - z^a * e^{-z}) / a
                        let mut cur_a = half.clone();
                        for _ in 0..(-k) {
                            cur_a = Rat::sub(&cur_a, &one);
                            let term = Expr::mul(
                                Expr::pow(z.clone(), Expr::constant(cur_a.clone())),
                                exp_neg_z.clone(),
                            );
                            cur = Expr::div(Expr::sub(cur, term), Expr::constant(cur_a.clone()));
                        }
                        return Some(cur);
                    }
                }
            }
        }
    }
    None
}

/// Differentiate $\Gamma(a, z)$ with respect to `var`:
///
/// $$\frac{\partial}{\partial z}\Gamma(a, z) = -z^{a-1} e^{-z} \frac{dz}{dx}$$
///
/// Maxima 5.50 `src/gamma.lisp`.
pub fn diff_gamma_incomplete(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let a = &args[0];
    let z = &args[1];
    let da = differentiate(a, var);
    let dz = differentiate(z, var);
    if da.is_zero() && dz.is_zero() {
        return Expr::int(0);
    }
    if da.is_zero() {
        let a_minus_1 = match a {
            Expr::Const(r) => Expr::constant(Rat::sub(r, &Rat::from_int(1))),
            _ => Expr::sub(a.clone(), Expr::int(1)),
        };
        let z_pow = if a_minus_1.is_zero() {
            Expr::int(1)
        } else if a_minus_1.is_one() {
            z.clone()
        } else {
            Expr::pow(z.clone(), a_minus_1)
        };
        let core = Expr::neg(Expr::mul(z_pow, Expr::exp(Expr::neg(z.clone()))));
        return if dz.is_one() {
            core
        } else {
            Expr::mul(core, dz)
        };
    }
    Expr::derivative(
        Expr::special_fn(SpecialFnKind::GammaIncomplete, args.to_vec()),
        Expr::var(var),
    )
}

/// Evaluate exact symbolic reductions and integer values of $\binom{n}{k}$.
///
/// Maxima 5.50 `src/csimp2.lisp` & `src/combin.lisp` (`$binomial`).
pub fn binomial_eval(n: &Expr, k: &Expr) -> Option<Expr> {
    if k.is_zero() || k == n {
        return Some(Expr::int(1));
    }
    if k.is_one() {
        return Some(n.clone());
    }
    // binomial(n, n - 1) = n
    if let Expr::Sub(lhs, rhs) = k
        && lhs.as_ref() == n
        && rhs.is_one()
    {
        return Some(n.clone());
    }
    if let (Expr::Const(rn), Expr::Const(rk)) = (n, k)
        && Rat::is_integer(rn)
        && Rat::is_integer(rk)
    {
        use num_bigint::BigInt;
        use num_traits::ToPrimitive;
        let ni = rn.to_integer();
        let ki = rk.to_integer();
        if ki < BigInt::from(0) {
            return Some(Expr::int(0));
        }
        if ni >= BigInt::from(0) {
            if ki > ni {
                return Some(Expr::int(0));
            }
            let diff = &ni - &ki;
            let k_eff = if ki < diff { ki } else { diff };
            let k_u = k_eff.to_usize()?;
            if k_u > 10_000 {
                return None;
            }
            let mut acc = BigInt::from(1);
            for i in 1..=k_u {
                acc = (acc * (&ni - BigInt::from(k_u - i))) / BigInt::from(i);
            }
            return Some(Expr::constant(BigRational::from_integer(acc)));
        } else {
            // Negative integer upper index: (-1)^k * binomial(-n + k - 1, k)
            let k_u = ki.to_usize()?;
            if k_u > 10_000 {
                return None;
            }
            let upper = -&ni + &ki - BigInt::from(1);
            let mut acc = BigInt::from(1);
            for i in 1..=k_u {
                acc = (acc * (&upper - BigInt::from(k_u - i))) / BigInt::from(i);
            }
            if k_u % 2 == 1 {
                acc = -acc;
            }
            return Some(Expr::constant(BigRational::from_integer(acc)));
        }
    }
    None
}

/// Differentiate $\binom{n}{k}$ with respect to `var`.
pub fn diff_binomial(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let n = &args[0];
    let k = &args[1];
    let dn = differentiate(n, var);
    let dk = differentiate(k, var);
    if dn.is_zero() && dk.is_zero() {
        return Expr::int(0);
    }
    let binom = Expr::special_fn(SpecialFnKind::Binomial, vec![n.clone(), k.clone()]);
    let n_minus_k_p1 = Expr::add(Expr::sub(n.clone(), k.clone()), Expr::int(1));
    let psi_nmk = Expr::special_fn(SpecialFnKind::Psi, vec![Expr::int(0), n_minus_k_p1]);
    let mut terms = Vec::new();
    if !dn.is_zero() {
        let psi_n = Expr::special_fn(
            SpecialFnKind::Psi,
            vec![Expr::int(0), Expr::add(n.clone(), Expr::int(1))],
        );
        let t = Expr::sub(psi_n, psi_nmk.clone());
        terms.push(if dn.is_one() { t } else { Expr::mul(t, dn) });
    }
    if !dk.is_zero() {
        let psi_k = Expr::special_fn(
            SpecialFnKind::Psi,
            vec![Expr::int(0), Expr::add(k.clone(), Expr::int(1))],
        );
        let t = Expr::neg(Expr::sub(psi_k, psi_nmk));
        terms.push(if dk.is_one() { t } else { Expr::mul(t, dk) });
    }
    let factor = match terms.len() {
        0 => Expr::int(0),
        1 => terms.remove(0),
        _ => Expr::add(terms.remove(0), terms.remove(0)),
    };
    Expr::mul(binom, factor)
}

/// Lanczos approximation for $\ln \Gamma(x)$ for $x > 0$ (`f64`, ~15 digits).
fn lgamma_pos_f64(x: f64) -> f64 {
    const COEFFS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let z = x - 1.0;
    let mut acc = COEFFS[0];
    for (i, &c) in COEFFS.iter().enumerate().skip(1) {
        acc += c / (z + (i as f64));
    }
    let t = z + 7.5;
    0.5 * (2.0 * std::f64::consts::PI).ln() + (z + 0.5) * t.ln() - t + acc.ln()
}

pub fn gamma_f64(x: f64) -> Option<f64> {
    if !x.is_finite() {
        return None;
    }
    if x <= 0.0 && x.fract() == 0.0 {
        return None;
    }
    if x < 0.5 {
        let sin_pi = (std::f64::consts::PI * x).sin();
        if sin_pi.abs() < 1e-15 {
            return None;
        }
        Some(std::f64::consts::PI / (sin_pi * lgamma_pos_f64(1.0 - x).exp()))
    } else {
        Some(lgamma_pos_f64(x).exp())
    }
}

/// Numerical evaluation of the upper incomplete Gamma function $\Gamma(a, z)$ for $z \ge 0$.
pub fn gamma_incomplete_f64(a: f64, z: f64) -> Option<f64> {
    if !a.is_finite() || !z.is_finite() || z < 0.0 {
        return None;
    }
    if z == 0.0 {
        return gamma_f64(a);
    }
    if a <= 0.0 {
        // Recurrence: Gamma(a, z) = (Gamma(a+1, z) - z^a * e^{-z}) / a
        // For non-positive integer a, shift upward until a > 0 if a is not 0 or negative integer,
        // or use continued fraction directly when z > 0 (CF converges for all real a when z > 0!).
        if z >= 1.0 {
            return gamma_inc_cf_f64(a, z);
        }
        // Shift upward to a > 0
        if a.fract() == 0.0 {
            return None;
        }
        let g_next = gamma_incomplete_f64(a + 1.0, z)?;
        return Some((g_next - z.powf(a) * (-z).exp()) / a);
    }
    if z < a + 1.0 {
        // Regularized lower incomplete gamma series: P(a, z)
        let lga = lgamma_pos_f64(a);
        let mut ap = a;
        let mut term = 1.0 / a;
        let mut sum = term;
        for _ in 0..1000 {
            ap += 1.0;
            term *= z / ap;
            sum += term;
            if term.abs() <= sum.abs() * 1e-15 {
                break;
            }
        }
        let p = sum * (-z + a * z.ln() - lga).exp();
        Some(lga.exp() * (1.0 - p))
    } else {
        gamma_inc_cf_f64(a, z)
    }
}

fn gamma_inc_cf_f64(a: f64, z: f64) -> Option<f64> {
    // Modified Lentz continued fraction for Gamma(a, z) = e^{-z} z^a / (z + 1 - a - ...)
    const TINY: f64 = 1e-300;
    let mut b = z + 1.0 - a;
    let mut c = 1.0 / TINY;
    let mut d = if b.abs() < TINY { 1.0 / TINY } else { 1.0 / b };
    let mut h = d;
    for i in 1..=1000 {
        let an = -(i as f64) * ((i as f64) - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < TINY {
            d = TINY;
        }
        c = b + an / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() <= 1e-15 {
            break;
        }
    }
    let log_prefix = -z + a * z.ln();
    Some(log_prefix.exp() * h)
}

/// Numerical evaluation of $\binom{n}{k}$ in `f64`.
pub fn binomial_f64(n: f64, k: f64) -> Option<f64> {
    if !n.is_finite() || !k.is_finite() {
        return None;
    }
    if k.fract() == 0.0 {
        if k < 0.0 {
            return Some(0.0);
        }
        if k == 0.0 {
            return Some(1.0);
        }
        if k <= 1000.0 {
            let ku = k as usize;
            let mut acc = 1.0_f64;
            for i in 0..ku {
                acc *= (n - (i as f64)) / ((i + 1) as f64);
            }
            return Some(acc);
        }
    }
    let gn = gamma_f64(n + 1.0)?;
    let gk = gamma_f64(k + 1.0)?;
    let gnk = gamma_f64(n - k + 1.0)?;
    Some(gn / (gk * gnk))
}

/// Evaluate exact integer generalized factorial `genfact(x, y, z)`.
///
/// Maxima 5.50 `src/asum.lisp` (`def-simplifier genfact`):
/// $\operatorname{genfact}(a, b, c) = \prod_{k=0}^{\lfloor b \rfloor - 1} (a - k c)$.
/// In particular, double factorial is `genfact(n, n/2, 2)`.
pub fn genfact_eval(x: &Expr, y: &Expr, z: &Expr) -> Option<Expr> {
    use num_bigint::BigInt;
    use num_traits::{One, ToPrimitive};
    let (Expr::Const(rx), Expr::Const(ry), Expr::Const(rz)) = (x, y, z) else {
        return None;
    };
    if !Rat::is_integer(rx) || !Rat::is_integer(rz) {
        return None;
    }
    let a = rx.to_integer();
    let c = rz.to_integer();
    // Floor of rational y
    let b_int = ry.floor().to_integer();
    if a < BigInt::from(0) || b_int < BigInt::from(0) || c <= BigInt::from(0) {
        return None;
    }
    let b_u32 = b_int.to_u32()?;
    if b_u32 > 500 {
        return None;
    }
    let mut acc = BigInt::one();
    for k in 0..b_u32 {
        acc *= &a - BigInt::from(k) * &c;
    }
    Some(Expr::constant(BigRational::from_integer(acc)))
}

/// Numerical evaluation of generalized factorial `genfact(x, y, z)` in `f64`.
pub fn genfact_f64(x: f64, y: f64, z: f64) -> Option<f64> {
    if !x.is_finite() || !y.is_finite() || !z.is_finite() || z <= 0.0 {
        return None;
    }
    let b = y.floor();
    if !(0.0..=500.0).contains(&b) {
        return None;
    }
    let bu = b as usize;
    let mut acc = 1.0_f64;
    for k in 0..bu {
        acc *= x - (k as f64) * z;
        if !acc.is_finite() {
            return None;
        }
    }
    Some(acc)
}

// =========================================================================
// Phase F08: Extended Gamma / Beta / Error / Fresnel symbolic & complex f64
// =========================================================================

use crate::complex::numeric::C64;

const LANCZOS_G: f64 = 7.0;
const LANCZOS_C: [f64; 9] = [
    0.999_999_999_999_809_9,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
];

/// Complex `f64` Lanczos $\ln\Gamma(z)$ (valid for $\operatorname{Re}(z) > 0$).
fn log_gamma_lanczos_c64(z: C64) -> Option<C64> {
    let zm1 = z - C64::ONE;
    let mut x = C64::real(LANCZOS_C[0]);
    for (i, &c) in LANCZOS_C.iter().enumerate().skip(1) {
        x = x + C64::real(c).div_opt(zm1 + C64::real(i as f64))?;
    }
    let t = zm1 + C64::real(LANCZOS_G + 0.5);
    let ln_sqrt_2pi = 0.5 * (2.0 * std::f64::consts::PI).ln();
    let res = C64::real(ln_sqrt_2pi) + (zm1 + C64::real(0.5)) * t.ln()? - t + x.ln()?;
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` $\Gamma(z)$ via Lanczos approximation and Euler reflection.
pub fn gamma_c64(z: C64) -> Option<C64> {
    if !z.is_finite() {
        return None;
    }
    if z.im == 0.0 && z.re <= 0.0 && z.re.fract() == 0.0 {
        return None;
    }
    if z.re < 0.5 {
        let sin_pi_z = (C64::real(std::f64::consts::PI) * z).sin();
        if sin_pi_z.abs() < 1e-15 {
            return None;
        }
        let lg = log_gamma_lanczos_c64(C64::ONE - z)?;
        let res = C64::real(std::f64::consts::PI).div_opt(sin_pi_z * lg.exp())?;
        return if res.is_finite() { Some(res) } else { None };
    }
    let res = log_gamma_lanczos_c64(z)?.exp();
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` $\ln\Gamma(z)$ matching Maxima's `log_gamma(z)` principal branch.
pub fn log_gamma_c64(z: C64) -> Option<C64> {
    if !z.is_finite() {
        return None;
    }
    if z.im == 0.0 {
        if z.re > 0.0 {
            return log_gamma_lanczos_c64(z).map(|v| C64::real(v.re));
        }
        if z.re.fract() == 0.0 {
            return None;
        }
    }
    if z.re < 0.5 {
        let pi_z = C64::real(std::f64::consts::PI) * z;
        let sin_pi_z = pi_z.sin();
        if sin_pi_z.abs() < 1e-15 {
            return None;
        }
        let lg = log_gamma_lanczos_c64(C64::ONE - z)?;
        let lp = C64::real(std::f64::consts::PI.ln());
        let res = lp - sin_pi_z.ln()? - lg;
        return if res.is_finite() { Some(res) } else { None };
    }
    log_gamma_lanczos_c64(z)
}

/// Complex `f64` upper incomplete Gamma $\Gamma(a, z)$.
pub fn gamma_incomplete_c64(a: C64, z: C64) -> Option<C64> {
    if !a.is_finite() || !z.is_finite() {
        return None;
    }
    if z.is_zero() {
        if a.re > 0.0 {
            return gamma_c64(a);
        }
        return None;
    }
    if a.im == 0.0
        && z.im == 0.0
        && z.re > 0.0
        && let Some(v) = gamma_incomplete_f64(a.re, z.re)
    {
        return Some(C64::real(v));
    }
    // Use continued fraction when |z| is large or Re(a) <= 0
    if z.abs() > a.abs() + 2.0 || (a.re <= 0.0 && z.abs() >= 1.0) {
        return gamma_inc_cf_c64(a, z);
    }
    // Otherwise compute Gamma(a) - gamma_lower(a, z) (avoid non-positive integer poles)
    if a.im == 0.0 && a.re <= 0.0 && a.re.fract() == 0.0 {
        return gamma_inc_cf_c64(a, z);
    }
    let ga = gamma_c64(a)?;
    let gl = gamma_incomplete_lower_c64(a, z)?;
    let res = ga - gl;
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` lower incomplete Gamma $\gamma(a, z) = z^a e^{-z} \sum_{k=0}^\infty \frac{z^k}{a(a+1)\cdots(a+k)}$.
pub fn gamma_incomplete_lower_c64(a: C64, z: C64) -> Option<C64> {
    if !a.is_finite() || !z.is_finite() {
        return None;
    }
    if z.is_zero() {
        return if a.re > 0.0 { Some(C64::ZERO) } else { None };
    }
    if a.im == 0.0 && a.re <= 0.0 && a.re.fract() == 0.0 {
        return None;
    }
    let mut term = C64::ONE.div_opt(a)?;
    let mut sum = term;
    for k in 1..1000 {
        term = term * z.div_opt(a + C64::real(k as f64))?;
        sum = sum + term;
        if term.abs() <= sum.abs() * 1e-15 {
            break;
        }
    }
    let prefix = z.pow(a)? * (-z).exp();
    let res = prefix * sum;
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` regularized upper incomplete Gamma $Q(a, z) = \Gamma(a, z) / \Gamma(a)$.
pub fn gamma_incomplete_reg_c64(a: C64, z: C64) -> Option<C64> {
    if a.im == 0.0 && a.re <= 0.0 && a.re.fract() == 0.0 {
        return Some(C64::ZERO);
    }
    let ga = gamma_c64(a)?;
    gamma_incomplete_c64(a, z)?.div_opt(ga)
}

fn gamma_inc_cf_c64(a: C64, z: C64) -> Option<C64> {
    const TINY: f64 = 1e-300;
    let mut b = z + C64::ONE - a;
    let mut c = C64::real(1.0 / TINY);
    let mut d = if b.abs() < TINY {
        C64::real(1.0 / TINY)
    } else {
        b.inv()?
    };
    let mut h = d;
    for i in 1..=1000 {
        let fi = i as f64;
        let an = C64::real(-fi) * (C64::real(fi) - a);
        b = b + C64::real(2.0);
        d = an * d + b;
        if d.abs() < TINY {
            d = C64::real(TINY);
        }
        c = b + an.div_opt(c)?;
        if c.abs() < TINY {
            c = C64::real(TINY);
        }
        d = d.inv()?;
        let del = d * c;
        h = h * del;
        if (del - C64::ONE).abs() <= 1e-15 {
            break;
        }
    }
    let prefix = z.pow(a)? * (-z).exp();
    let res = prefix * h;
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` Gauss error function $\operatorname{erf}(z)$.
pub fn erf_c64(z: C64) -> Option<C64> {
    if !z.is_finite() {
        return None;
    }
    if z.is_zero() {
        return Some(C64::ZERO);
    }
    if z.re < 0.0 || (z.re == 0.0 && z.im < 0.0) {
        return erf_c64(-z).map(|v| -v);
    }
    let two_over_sqrt_pi = 2.0 / std::f64::consts::PI.sqrt();
    if z.abs() <= 3.5 {
        // Power series: erf(z) = 2/sqrt(pi) * sum_{n=0}^\infty (-1)^n z^{2n+1} / (n! (2n+1))
        let neg_z2 = -(z * z);
        let mut pow = z;
        let mut fact = 1.0_f64;
        let mut sum = z;
        for n in 1..200 {
            pow = pow * neg_z2;
            fact *= n as f64;
            let term = pow.div_opt(C64::real(fact * (2 * n + 1) as f64))?;
            sum = sum + term;
            if term.abs() <= sum.abs() * 1e-16 {
                break;
            }
        }
        let res = sum * C64::real(two_over_sqrt_pi);
        return if res.is_finite() { Some(res) } else { None };
    }
    // Use erfc(z) = Gamma(1/2, z^2) / sqrt(pi) for Re(z) > 0, large |z|
    let g = gamma_inc_cf_c64(C64::real(0.5), z * z)?;
    let erfc = g.div_opt(C64::real(std::f64::consts::PI.sqrt()))?;
    Some(C64::ONE - erfc)
}

/// Complex `f64` Fresnel sine integral $S(z) = \int_0^z \sin(\pi t^2 / 2)\,dt$.
pub fn fresnel_s_c64(z: C64) -> Option<C64> {
    if z.is_zero() {
        return Some(C64::ZERO);
    }
    let z2 = z * z;
    if z.abs() <= 3.0 {
        let half_pi = std::f64::consts::FRAC_PI_2;
        let w = C64::real(half_pi) * z2;
        let neg_w2 = -(w * w);
        let mut term = C64::real(half_pi) * z * z2; // (pi/2) * z^3
        let mut sum = term * C64::real(1.0 / 3.0);
        for k in 1..150 {
            term = term * neg_w2.div_opt(C64::real(((2 * k) * (2 * k + 1)) as f64))?;
            let add = term.div_opt(C64::real((4 * k + 3) as f64))?;
            sum = sum + add;
            if add.abs() <= sum.abs() * 1e-16 {
                break;
            }
        }
        return if sum.is_finite() { Some(sum) } else { None };
    }
    // S(z) = ((1+i)/4) * (erf(c*z) - i*erf(conj(c)*z)) where c = sqrt(pi)/2 * (1-i)
    let c = C64::new(
        0.5 * std::f64::consts::PI.sqrt(),
        -0.5 * std::f64::consts::PI.sqrt(),
    );
    let e1 = erf_c64(c * z)?;
    let e2 = erf_c64(c.conj() * z)?;
    let res = C64::new(0.25, 0.25) * (e1 - C64::I * e2);
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` Fresnel cosine integral $C(z) = \int_0^z \cos(\pi t^2 / 2)\,dt$.
pub fn fresnel_c_c64(z: C64) -> Option<C64> {
    if z.is_zero() {
        return Some(C64::ZERO);
    }
    let z2 = z * z;
    if z.abs() <= 3.0 {
        let half_pi = std::f64::consts::FRAC_PI_2;
        let w = C64::real(half_pi) * z2;
        let neg_w2 = -(w * w);
        let mut term = z;
        let mut sum = z;
        for k in 1..150 {
            term = term * neg_w2.div_opt(C64::real(((2 * k - 1) * (2 * k)) as f64))?;
            let add = term.div_opt(C64::real((4 * k + 1) as f64))?;
            sum = sum + add;
            if add.abs() <= sum.abs() * 1e-16 {
                break;
            }
        }
        return if sum.is_finite() { Some(sum) } else { None };
    }
    let c = C64::new(
        0.5 * std::f64::consts::PI.sqrt(),
        -0.5 * std::f64::consts::PI.sqrt(),
    );
    let e1 = erf_c64(c * z)?;
    let e2 = erf_c64(c.conj() * z)?;
    let res = C64::new(0.25, -0.25) * (e1 + C64::I * e2);
    if res.is_finite() { Some(res) } else { None }
}

/// Exact symbolic reductions for `log_gamma(z)`.
pub fn log_gamma_eval(z: &Expr) -> Option<Expr> {
    if let Expr::Const(r) = z
        && Rat::is_integer(r)
    {
        use num_traits::ToPrimitive;
        let n = r.to_integer().to_i64()?;
        if n == 1 || n == 2 {
            return Some(Expr::int(0));
        }
        if n > 2 {
            let g = gamma_eval(z)?;
            return Some(Expr::ln(g));
        }
    }
    None
}

/// Differentiate `log_gamma(u)` -> `psi[0](u) * du/dx`.
pub fn diff_log_gamma(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let u = &args[0];
    let du = differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let psi0 = Expr::special_fn(SpecialFnKind::Psi, vec![Expr::int(0), u.clone()]);
    if du.is_one() {
        psi0
    } else {
        Expr::mul(psi0, du)
    }
}

/// Exact symbolic reductions for `gamma_incomplete_lower(a, z)`.
pub fn gamma_incomplete_lower_eval(a: &Expr, z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        if let Expr::Const(r) = a
            && r > &BigRational::from_integer(0.into())
        {
            return Some(Expr::int(0));
        }
        return None;
    }
    if let Expr::Const(r) = a
        && r == &BigRational::new(1.into(), 2.into())
    {
        return Some(Expr::mul(
            Expr::sqrt(Expr::pi()),
            Expr::erf(Expr::sqrt(z.clone())),
        ));
    }
    if a.is_one() {
        return Some(Expr::sub(Expr::int(1), Expr::exp(Expr::neg(z.clone()))));
    }
    None
}

/// Differentiate `gamma_incomplete_lower(a, z)` -> `z^(a-1) * exp(-z) * dz/dx`.
pub fn diff_gamma_incomplete_lower(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let a = &args[0];
    let z = &args[1];
    let da = differentiate(a, var);
    let dz = differentiate(z, var);
    if da.is_zero() && dz.is_zero() {
        return Expr::int(0);
    }
    if da.is_zero() {
        let core = Expr::mul(
            Expr::pow(z.clone(), Expr::sub(a.clone(), Expr::int(1))),
            Expr::exp(Expr::neg(z.clone())),
        );
        return if dz.is_one() {
            core
        } else {
            Expr::mul(core, dz)
        };
    }
    Expr::derivative(
        Expr::special_fn(SpecialFnKind::GammaIncompleteLower, args.to_vec()),
        Expr::var(var),
    )
}

/// Exact symbolic reductions for `gamma_incomplete_regularized(a, z)`.
pub fn gamma_incomplete_reg_eval(a: &Expr, z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        if let Expr::Const(r) = a {
            if r > &BigRational::from_integer(0.into()) {
                return Some(Expr::int(1));
            }
            if Rat::is_integer(r) {
                return Some(Expr::int(0));
            }
        }
        return None;
    }
    if a.is_one() {
        return Some(Expr::exp(Expr::neg(z.clone())));
    }
    if let Expr::Const(r) = a
        && r == &BigRational::new(1.into(), 2.into())
    {
        return Some(Expr::erfc(Expr::sqrt(z.clone())));
    }
    None
}

/// Differentiate `gamma_incomplete_regularized(a, z)`.
pub fn diff_gamma_incomplete_reg(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let a = &args[0];
    let z = &args[1];
    let da = differentiate(a, var);
    let dz = differentiate(z, var);
    if da.is_zero() && dz.is_zero() {
        return Expr::int(0);
    }
    if da.is_zero() {
        let core = Expr::neg(Expr::div(
            Expr::mul(
                Expr::pow(z.clone(), Expr::sub(a.clone(), Expr::int(1))),
                Expr::exp(Expr::neg(z.clone())),
            ),
            Expr::gamma(a.clone()),
        ));
        return if dz.is_one() {
            core
        } else {
            Expr::mul(core, dz)
        };
    }
    Expr::derivative(
        Expr::special_fn(SpecialFnKind::GammaIncompleteRegularized, args.to_vec()),
        Expr::var(var),
    )
}

/// Differentiate `gamma_incomplete_generalized(a, z1, z2)`.
pub fn diff_gamma_incomplete_gen(args: &[Expr], var: &str) -> Expr {
    if args.len() < 3 {
        return Expr::int(0);
    }
    let a = &args[0];
    let z1 = &args[1];
    let z2 = &args[2];
    let t1 = diff_gamma_incomplete(&[a.clone(), z1.clone()], var);
    let t2 = diff_gamma_incomplete(&[a.clone(), z2.clone()], var);
    Expr::sub(t1, t2)
}

/// Differentiate `erfi(u)` -> `2/sqrt(pi) * exp(u^2) * du/dx`.
pub fn diff_erfi(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let u = &args[0];
    let du = differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let coeff = Expr::div(Expr::int(2), Expr::sqrt(Expr::pi()));
    let deriv = Expr::mul(coeff, Expr::exp(Expr::pow(u.clone(), Expr::int(2))));
    if du.is_one() {
        deriv
    } else {
        Expr::mul(deriv, du)
    }
}

/// Differentiate `erf_generalized(z1, z2)` = `erf(z2) - erf(z1)`.
pub fn diff_erf_generalized(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    Expr::sub(
        diff_erf(&[args[1].clone()], var),
        diff_erf(&[args[0].clone()], var),
    )
}

/// Differentiate `fresnel_s(u)` -> `sin(pi/2 * u^2) * du/dx`.
pub fn diff_fresnel_s(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let u = &args[0];
    let du = differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::sin(Expr::mul(
        Expr::div(Expr::pi(), Expr::int(2)),
        Expr::pow(u.clone(), Expr::int(2)),
    ));
    if du.is_one() {
        core
    } else {
        Expr::mul(core, du)
    }
}

/// Differentiate `fresnel_c(u)` -> `cos(pi/2 * u^2) * du/dx`.
pub fn diff_fresnel_c(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let u = &args[0];
    let du = differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::cos(Expr::mul(
        Expr::div(Expr::pi(), Expr::int(2)),
        Expr::pow(u.clone(), Expr::int(2)),
    ));
    if du.is_one() {
        core
    } else {
        Expr::mul(core, du)
    }
}

/// Differentiate `beta_incomplete(a, b, z)` with respect to `z`.
pub fn diff_beta_incomplete(args: &[Expr], var: &str) -> Expr {
    if args.len() < 3 {
        return Expr::int(0);
    }
    let (a, b, z) = (&args[0], &args[1], &args[2]);
    let dz = differentiate(z, var);
    if dz.is_zero() {
        return Expr::derivative(
            Expr::special_fn(SpecialFnKind::BetaIncomplete, args.to_vec()),
            Expr::var(var),
        );
    }
    let core = Expr::mul(
        Expr::pow(z.clone(), Expr::sub(a.clone(), Expr::int(1))),
        Expr::pow(
            Expr::sub(Expr::int(1), z.clone()),
            Expr::sub(b.clone(), Expr::int(1)),
        ),
    );
    if dz.is_one() {
        core
    } else {
        Expr::mul(core, dz)
    }
}

// =========================================================================
// Arbitrary-precision `bfloat` (`CBig`) evaluators
// =========================================================================

#[cfg(feature = "bfloat")]
pub fn erf_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = z.prec();
    let wp = prec + 24;
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    if zw.re.is_zero() && zw.im.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    if zw.re.is_neg() || (zw.re.is_zero() && zw.im.is_neg()) {
        let r = erf_cbig(&zw.neg())?;
        return Ok(r.neg());
    }
    let z_abs = zw.re.to_f64().hypot(zw.im.to_f64());
    let pi = BfloatWrapper::pi(wp);
    let sqrt_pi = pi.sqrt()?;
    if z_abs > 4.5 && zw.re.to_f64() > 0.0 && z_abs < 1000.0 {
        let half = CBig::real(BfloatWrapper::one(wp).div(&BfloatWrapper::from_i64(2, wp))?);
        let g = gamma_incomplete_cbig(&half, &zw.mul(&zw))?;
        let erfc = g.div(&CBig::real(sqrt_pi))?;
        let res = CBig::real(BfloatWrapper::one(wp)).sub(&erfc);
        return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
    }
    if z_abs > 12.0 {
        return Err("erf_cbig: argument too large for series".into());
    }
    let neg_z2 = zw.mul(&zw).neg();
    let mut pow = zw.clone();
    let mut sum = zw;
    let mut fact = BfloatWrapper::one(wp);
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    for n in 1..=250 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        pow = pow.mul(&neg_z2);
        fact = fact.mul(&BfloatWrapper::from_i64(n, wp));
        let den = fact.mul(&BfloatWrapper::from_i64(2 * n + 1, wp));
        let term = pow.div(&CBig::real(den))?;
        sum = sum.add(&term);
        let scale = sum.abs()?.add(&BfloatWrapper::one(wp));
        if term.abs()?.value < tol.mul(&scale).value {
            break;
        }
    }
    let two_over_sp = BfloatWrapper::from_i64(2, wp).div(&sqrt_pi)?;
    let res = sum.mul(&CBig::real(two_over_sp));
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn fresnel_s_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = z.prec();
    let wp = prec + 24;
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    if zw.re.is_zero() && zw.im.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    if zw.re.to_f64().hypot(zw.im.to_f64()) > 10.0 {
        return Err("fresnel_s_cbig: |z| too large for series".into());
    }
    let pi_over_2 = BfloatWrapper::pi(wp).div(&BfloatWrapper::from_i64(2, wp))?;
    let z2 = zw.mul(&zw);
    let w = z2.mul(&CBig::real(pi_over_2.clone()));
    let neg_w2 = w.mul(&w).neg();
    let mut term = zw.mul(&w);
    let mut sum = term.div(&CBig::real(BfloatWrapper::from_i64(3, wp)))?;
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    for k in 1..=180 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        term = term.mul(&neg_w2).div(&CBig::real(BfloatWrapper::from_i64(
            2 * k * (2 * k + 1),
            wp,
        )))?;
        let add = term.div(&CBig::real(BfloatWrapper::from_i64(4 * k + 3, wp)))?;
        sum = sum.add(&add);
        let scale = sum.abs()?.add(&BfloatWrapper::one(wp));
        if add.abs()?.value < tol.mul(&scale).value {
            break;
        }
    }
    Ok(CBig::new(sum.re.with_prec(prec), sum.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn fresnel_c_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = z.prec();
    let wp = prec + 24;
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    if zw.re.is_zero() && zw.im.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    if zw.re.to_f64().hypot(zw.im.to_f64()) > 10.0 {
        return Err("fresnel_c_cbig: |z| too large for series".into());
    }
    let pi_over_2 = BfloatWrapper::pi(wp).div(&BfloatWrapper::from_i64(2, wp))?;
    let w = zw.mul(&zw).mul(&CBig::real(pi_over_2));
    let neg_w2 = w.mul(&w).neg();
    let mut term = zw.clone();
    let mut sum = zw;
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    for k in 1..=180 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        term = term.mul(&neg_w2).div(&CBig::real(BfloatWrapper::from_i64(
            (2 * k - 1) * 2 * k,
            wp,
        )))?;
        let add = term.div(&CBig::real(BfloatWrapper::from_i64(4 * k + 1, wp)))?;
        sum = sum.add(&add);
        let scale = sum.abs()?.add(&BfloatWrapper::one(wp));
        if add.abs()?.value < tol.mul(&scale).value {
            break;
        }
    }
    Ok(CBig::new(sum.re.with_prec(prec), sum.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn cbig_pow(
    base: &crate::complex::numeric::CBig,
    exp: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    let l = base.ln()?;
    l.mul(exp).exp()
}

/// Arbitrary-precision $\ln\Gamma(z)$ via Stirling's asymptotic series with argument shifting.
#[cfg(feature = "bfloat")]
pub fn log_gamma_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = z.prec();
    let wp = prec + 24;
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let two = BfloatWrapper::from_i64(2, wp);
    let half = CBig::real(BfloatWrapper::one(wp).div(&two)?);
    let pi = BfloatWrapper::pi(wp);

    if zw.re.to_f64() < 0.5 {
        let one_mz = one.sub(&zw);
        let lg = log_gamma_cbig(&one_mz)?;
        let pi_z = zw.mul(&CBig::real(pi.clone()));
        let sin_pz = {
            let sx = pi_z.re.sin()?;
            let cx = pi_z.re.cos()?;
            let shy = pi_z.im.sinh();
            let chy = pi_z.im.cosh();
            CBig::new(sx.mul(&chy), cx.mul(&shy))
        };
        let res = CBig::real(pi.ln()?).sub(&sin_pz.ln()?).sub(&lg);
        return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
    }

    // Shift Re(w) >= shift_target so Stirling series converges to full precision
    let shift_target = ((wp as f64) * 0.45 + 10.0).ceil().min(90.0) as i64;
    let mut w = zw;
    let mut prod = one.clone();
    let mut shifts = 0;
    while w.re.to_f64() < (shift_target as f64) && shifts < 120 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        prod = prod.mul(&w);
        w = w.add(&one);
        shifts += 1;
    }
    let ln_w = w.ln()?;
    let two_pi = pi.mul(&two);
    let half_ln_2pi = CBig::real(two_pi.ln()?.div(&two)?);
    let mut acc = half_ln_2pi.add(&w.sub(&half).mul(&ln_w)).sub(&w);
    let inv_w = one.div(&w)?;
    let inv_w2 = inv_w.mul(&inv_w);
    let mut pow = inv_w;
    let max_k = (wp / 3 + 6).min(24);
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    for k in 1..=max_k {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let b2k = crate::specfn::zeta::bernoulli_exact(2 * k);
        let denom_int = num_bigint::BigInt::from((2 * k) as i64 * (2 * k - 1) as i64);
        let coeff_rat = b2k / num_rational::BigRational::from_integer(denom_int);
        let coeff = CBig::real(BfloatWrapper::from_rational(&coeff_rat, wp)?);
        let term = coeff.mul(&pow);
        acc = acc.add(&term);
        if term.abs()?.value < tol.value {
            break;
        }
        pow = pow.mul(&inv_w2);
    }
    let res = acc.sub(&prod.ln()?);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn gamma_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    let prec = z.prec();
    let wp = prec + 12;
    let zw = crate::complex::numeric::CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let lg = log_gamma_cbig(&zw)?;
    let res = lg.exp()?;
    Ok(crate::complex::numeric::CBig::new(
        res.re.with_prec(prec),
        res.im.with_prec(prec),
    ))
}

#[cfg(feature = "bfloat")]
pub fn gamma_incomplete_lower_cbig(
    a: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = a.prec().max(z.prec());
    let wp = prec + 24;
    let aw = CBig::new(a.re.with_prec(wp), a.im.with_prec(wp));
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let mut term = one.div(&aw)?;
    let mut sum = term.clone();
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    for k in 1..=250 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let ap_k = aw.add(&CBig::real(BfloatWrapper::from_i64(k, wp)));
        term = term.mul(&zw).div(&ap_k)?;
        sum = sum.add(&term);
        let scale = sum.abs()?.add(&BfloatWrapper::one(wp));
        if term.abs()?.value < tol.mul(&scale).value {
            break;
        }
    }
    let res = cbig_pow(&zw, &aw)?.mul(&zw.neg().exp()?).mul(&sum);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn gamma_incomplete_cbig(
    a: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = a.prec().max(z.prec());
    let wp = prec + 24;
    let aw = CBig::new(a.re.with_prec(wp), a.im.with_prec(wp));
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let z_abs = zw.re.to_f64().hypot(zw.im.to_f64());
    let a_abs = aw.re.to_f64().hypot(aw.im.to_f64());
    if z_abs > a_abs + 2.0 || (aw.re.to_f64() <= 0.0 && z_abs >= 1.0) {
        // Continued fraction
        let one = CBig::real(BfloatWrapper::one(wp));
        let two = CBig::real(BfloatWrapper::from_i64(2, wp));
        let tiny = BfloatWrapper::parse(&format!("1e-{}", wp + 10), wp)?;
        let tiny_c = CBig::real(tiny.clone());
        let mut b = zw.add(&one).sub(&aw);
        let mut c = one.div(&tiny_c)?;
        let mut d = if b.abs()?.value < tiny.value {
            one.div(&tiny_c)?
        } else {
            one.div(&b)?
        };
        let mut h = d.clone();
        let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
        for i in 1..=250 {
            if crate::cancel::is_cancelled() {
                return Err("cancelled".into());
            }
            let fi = BfloatWrapper::from_i64(i, wp);
            let an = CBig::real(fi.neg()).mul(&CBig::real(fi).sub(&aw));
            b = b.add(&two);
            d = an.mul(&d).add(&b);
            if d.abs()?.value < tiny.value {
                d = tiny_c.clone();
            }
            c = b.add(&an.div(&c)?);
            if c.abs()?.value < tiny.value {
                c = tiny_c.clone();
            }
            d = one.div(&d)?;
            let del = d.mul(&c);
            h = h.mul(&del);
            if del.sub(&one).abs()?.value < tol.value {
                break;
            }
        }
        let res = cbig_pow(&zw, &aw)?.mul(&zw.neg().exp()?).mul(&h);
        return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
    }
    let ga = gamma_cbig(&aw)?;
    let gl = gamma_incomplete_lower_cbig(&aw, &zw)?;
    let res = ga.sub(&gl);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

// =========================================================================
// Double factorial & Incomplete Beta (exact, C64, CBig)
// =========================================================================

/// Exact integer double factorial `n!!`.
/// Returns `Err` for negative even integer poles, `Ok(None)` if `|n| > 300`.
pub fn double_factorial_int(n: i64) -> Result<Option<BigRational>, &'static str> {
    if n < 0 && n % 2 == 0 {
        return Err("double_factorial: pole at negative even integer");
    }
    if n.unsigned_abs() > 300 {
        return Ok(None);
    }
    if n == 0 || n == 1 || n == -1 {
        return Ok(Some(BigRational::from_integer(1.into())));
    }
    if n > 0 {
        let mut acc = num_bigint::BigInt::from(1);
        let mut k = n;
        while k > 1 {
            acc *= k;
            k -= 2;
        }
        Ok(Some(BigRational::from_integer(acc)))
    } else {
        // n = -(2k + 1) => (-1)^k / (2k - 1)!!
        let k = (-n - 1) / 2;
        let mut den = num_bigint::BigInt::from(1);
        let mut j = 2 * k - 1;
        while j > 1 {
            den *= j;
            j -= 2;
        }
        let num = if k % 2 == 0 {
            num_bigint::BigInt::from(1)
        } else {
            num_bigint::BigInt::from(-1)
        };
        Ok(Some(BigRational::new(num, den)))
    }
}

/// Complex `f64` analytic continuation of `double_factorial(z)`:
/// `z!! = 2^(z/2) * (pi/2)^((cos(pi*z) - 1)/4) * Gamma(z/2 + 1)`.
pub fn double_factorial_c64(z: C64) -> Option<C64> {
    if !z.is_finite() {
        return None;
    }
    if z.im == 0.0 && z.re.fract() == 0.0 {
        let n = z.re as i64;
        if n < 0 && n % 2 == 0 {
            return None;
        }
        if let Ok(Some(r)) = double_factorial_int(n) {
            return num_traits::ToPrimitive::to_f64(&r).map(C64::real);
        }
    }
    let half = C64::real(0.5);
    let two_pow = C64::real(2.0).pow(z * half)?;
    let pi = std::f64::consts::PI;
    let cos_term = (C64::real(pi) * z).cos();
    let exp_term = (cos_term - C64::ONE) * C64::real(0.25);
    let pi_half_pow = C64::real(pi * 0.5).pow(exp_term)?;
    let g = gamma_c64(z * half + C64::ONE)?;
    let res = two_pow * pi_half_pow * g;
    if res.is_finite() { Some(res) } else { None }
}

#[cfg(feature = "bfloat")]
pub fn double_factorial_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = z.prec();
    let wp = prec + 24;
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    if zw.im.is_zero() && zw.re.value.clone().fract() == dashu_float::DBig::ZERO {
        let n = zw.re.to_f64() as i64;
        if n < 0 && n % 2 == 0 {
            return Err("double_factorial: pole at negative even integer".into());
        }
        if let Ok(Some(r)) = double_factorial_int(n) {
            return Ok(CBig::real(BfloatWrapper::from_rational(&r, prec)?));
        }
    }
    let one = BfloatWrapper::one(wp);
    let two = BfloatWrapper::from_i64(2, wp);
    let four = BfloatWrapper::from_i64(4, wp);
    let half = CBig::real(one.div(&two)?);
    let pi = BfloatWrapper::pi(wp);
    let two_pow = cbig_pow(&CBig::real(two.clone()), &zw.mul(&half))?;
    let cos_term = CBig::real(pi.clone()).mul(&zw).cos()?;
    let exp_term = cos_term
        .sub(&CBig::real(one.clone()))
        .div(&CBig::real(four))?;
    let pi_half = CBig::real(pi.div(&two)?);
    let pi_half_pow = cbig_pow(&pi_half, &exp_term)?;
    let g = gamma_cbig(&zw.mul(&half).add(&CBig::real(one)))?;
    let res = two_pow.mul(&pi_half_pow).mul(&g);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

/// Exact symbolic reductions for `beta_incomplete(a, b, z)`.
pub fn beta_incomplete_eval(a: &Expr, b: &Expr, z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        if let Expr::Const(r) = a
            && num_traits::Signed::is_positive(r)
        {
            return Some(Expr::int(0));
        }
        return None;
    }
    if z.is_one() {
        return Some(
            beta_eval(a, b).unwrap_or_else(|| {
                Expr::special_fn(SpecialFnKind::Beta, vec![a.clone(), b.clone()])
            }),
        );
    }
    if b.is_one() {
        return Some(Expr::div(Expr::pow(z.clone(), a.clone()), a.clone()));
    }
    if a.is_one() {
        return Some(Expr::div(
            Expr::sub(
                Expr::int(1),
                Expr::pow(Expr::sub(Expr::int(1), z.clone()), b.clone()),
            ),
            b.clone(),
        ));
    }
    // Small positive integer b in 2..=6:
    // B_z(a, b) = sum_{k=0}^{b-1} (-1)^k * C(b-1, k) * z^(a+k) / (a+k)
    if let Expr::Const(rb) = b
        && Rat::is_integer(rb)
        && let Some(bi) = num_traits::ToPrimitive::to_i64(&rb.to_integer())
        && (2..=6).contains(&bi)
    {
        let m = bi - 1;
        let mut binom = 1i64;
        let mut acc = Expr::int(0);
        for k in 0..=m {
            if k > 0 {
                binom = binom * (m - k + 1) / k;
            }
            let coeff = if k % 2 == 0 { binom } else { -binom };
            let exp = if k == 0 {
                a.clone()
            } else {
                Expr::add(a.clone(), Expr::int(k))
            };
            let term = Expr::div(
                Expr::mul(Expr::int(coeff), Expr::pow(z.clone(), exp.clone())),
                exp,
            );
            acc = if k == 0 { term } else { Expr::add(acc, term) };
        }
        return Some(acc);
    }
    None
}

/// Exact symbolic reductions for `beta_incomplete_regularized(a, b, z)`.
pub fn beta_incomplete_reg_eval(a: &Expr, b: &Expr, z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        if let Expr::Const(r) = a
            && num_traits::Signed::is_positive(r)
        {
            return Some(Expr::int(0));
        }
        return None;
    }
    if z.is_one() {
        if let Expr::Const(r) = b
            && num_traits::Signed::is_positive(r)
        {
            return Some(Expr::int(1));
        }
        return None;
    }
    if b.is_one() {
        return Some(Expr::pow(z.clone(), a.clone()));
    }
    if a.is_one() {
        return Some(Expr::sub(
            Expr::int(1),
            Expr::pow(Expr::sub(Expr::int(1), z.clone()), b.clone()),
        ));
    }
    None
}

/// Exact symbolic reductions for `beta_incomplete_generalized(a, b, z1, z2)`.
pub fn beta_incomplete_gen_eval(a: &Expr, b: &Expr, z1: &Expr, z2: &Expr) -> Option<Expr> {
    if z1 == z2 {
        return Some(Expr::int(0));
    }
    if z1.is_zero() {
        return Some(beta_incomplete_eval(a, b, z2).unwrap_or_else(|| {
            Expr::special_fn(
                SpecialFnKind::BetaIncomplete,
                vec![a.clone(), b.clone(), z2.clone()],
            )
        }));
    }
    if z2.is_zero() {
        let inner = beta_incomplete_eval(a, b, z1).unwrap_or_else(|| {
            Expr::special_fn(
                SpecialFnKind::BetaIncomplete,
                vec![a.clone(), b.clone(), z1.clone()],
            )
        });
        return Some(Expr::neg(inner));
    }
    None
}

fn betacf_c64(a: C64, b: C64, z: C64) -> Option<C64> {
    const MAX_IT: usize = 300;
    const FPMIN: f64 = 1e-300;
    const EPS: f64 = 1e-15;
    let qab = a + b;
    let qap = a + C64::ONE;
    let qam = a - C64::ONE;
    let mut c = C64::ONE;
    let mut d = C64::ONE - qab * z.div_opt(qap)?;
    if d.abs() < FPMIN {
        d = C64::real(FPMIN);
    }
    d = d.inv()?;
    let mut h = d;
    for m in 1..=MAX_IT {
        let mf = m as f64;
        let m2 = 2.0 * mf;
        // Even step
        let aa =
            C64::real(mf) * (b - C64::real(mf)) * z / ((qam + C64::real(m2)) * (a + C64::real(m2)));
        d = C64::ONE + aa * d;
        if d.abs() < FPMIN {
            d = C64::real(FPMIN);
        }
        c = C64::ONE + aa.div_opt(c)?;
        if c.abs() < FPMIN {
            c = C64::real(FPMIN);
        }
        d = d.inv()?;
        h = h * d * c;
        // Odd step
        let aa = -(a + C64::real(mf)) * (qab + C64::real(mf)) * z
            / ((a + C64::real(m2)) * (qap + C64::real(m2)));
        d = C64::ONE + aa * d;
        if d.abs() < FPMIN {
            d = C64::real(FPMIN);
        }
        c = C64::ONE + aa.div_opt(c)?;
        if c.abs() < FPMIN {
            c = C64::real(FPMIN);
        }
        d = d.inv()?;
        let del = d * c;
        h = h * del;
        if (del - C64::ONE).abs() < EPS {
            return if h.is_finite() { Some(h) } else { None };
        }
    }
    None
}

/// Complex `f64` regularized incomplete beta function `I_z(a, b)`.
pub fn beta_incomplete_reg_c64(a: C64, b: C64, z: C64) -> Option<C64> {
    if !a.is_finite() || !b.is_finite() || !z.is_finite() {
        return None;
    }
    if z.is_zero() {
        return if a.re > 0.0 { Some(C64::ZERO) } else { None };
    }
    if (z - C64::ONE).abs() < 1e-15 {
        return if b.re > 0.0 { Some(C64::ONE) } else { None };
    }
    // Use symmetry I_z(a,b) = 1 - I_{1-z}(b,a) when z is large real or Re(z) > (a+1)/(a+b+2)
    let threshold = if (a.re + b.re + 2.0).abs() > 1e-12 {
        (a.re + 1.0) / (a.re + b.re + 2.0)
    } else {
        0.5
    };
    if z.im.abs() < 1e-12
        && z.re > 0.0
        && z.re < 1.0
        && z.re > threshold
        && a.re > 0.0
        && b.re > 0.0
    {
        return Some(C64::ONE - beta_incomplete_reg_c64(b, a, C64::ONE - z)?);
    }
    let lga = log_gamma_c64(a)?;
    let lgb = log_gamma_c64(b)?;
    let lgab = log_gamma_c64(a + b)?;
    let bt = (lgab - lga - lgb + a * z.ln()? + b * (C64::ONE - z).ln()?).exp();
    let cf = betacf_c64(a, b, z)?;
    let res = bt * cf.div_opt(a)?;
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` incomplete beta function `B_z(a, b)`.
pub fn beta_incomplete_c64(a: C64, b: C64, z: C64) -> Option<C64> {
    if !a.is_finite() || !b.is_finite() || !z.is_finite() {
        return None;
    }
    if z.is_zero() {
        return if a.re > 0.0 { Some(C64::ZERO) } else { None };
    }
    if (b - C64::ONE).abs() < 1e-15 {
        return z.pow(a)?.div_opt(a);
    }
    if (a - C64::ONE).abs() < 1e-15 {
        return (C64::ONE - (C64::ONE - z).pow(b)?).div_opt(b);
    }
    let lga = log_gamma_c64(a)?;
    let lgb = log_gamma_c64(b)?;
    let lgab = log_gamma_c64(a + b)?;
    let bt = (a * z.ln()? + b * (C64::ONE - z).ln()?).exp();
    let threshold = if (a.re + b.re + 2.0).abs() > 1e-12 {
        (a.re + 1.0) / (a.re + b.re + 2.0)
    } else {
        0.5
    };
    if z.im.abs() < 1e-12
        && z.re > 0.0
        && z.re < 1.0
        && z.re > threshold
        && a.re > 0.0
        && b.re > 0.0
    {
        let beta_val = (lga + lgb - lgab).exp();
        let i_comp = beta_incomplete_reg_c64(b, a, C64::ONE - z)?;
        let res = (C64::ONE - i_comp) * beta_val;
        return if res.is_finite() { Some(res) } else { None };
    }
    let cf = betacf_c64(a, b, z)?;
    let res = bt * cf.div_opt(a)?;
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` generalized incomplete beta function `B(a, b, z1, z2) = B_{z2}(a, b) - B_{z1}(a, b)`.
pub fn beta_incomplete_gen_c64(a: C64, b: C64, z1: C64, z2: C64) -> Option<C64> {
    let b2 = beta_incomplete_c64(a, b, z2)?;
    let b1 = beta_incomplete_c64(a, b, z1)?;
    let res = b2 - b1;
    if res.is_finite() { Some(res) } else { None }
}

#[cfg(feature = "bfloat")]
fn betacf_cbig(
    a: &crate::complex::numeric::CBig,
    b: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
    wp: usize,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let one = CBig::real(BfloatWrapper::one(wp));
    let tiny = BfloatWrapper::parse(&format!("1e-{}", wp + 20), wp)?;
    let tiny_c = CBig::real(tiny.clone());
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    let qab = a.add(b);
    let qap = a.add(&one);
    let qam = a.sub(&one);
    let mut c = one.clone();
    let mut d = one.sub(&qab.mul(z).div(&qap)?);
    if d.abs()?.value < tiny.value {
        d = tiny_c.clone();
    }
    d = d.inv()?;
    let mut h = d.clone();
    for m in 1..=400 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let mc = CBig::real(BfloatWrapper::from_i64(m, wp));
        let m2 = CBig::real(BfloatWrapper::from_i64(2 * m, wp));
        // Even step
        let num_e = mc.mul(&b.sub(&mc)).mul(z);
        let den_e = qam.add(&m2).mul(&a.add(&m2));
        let aa_e = num_e.div(&den_e)?;
        d = one.add(&aa_e.mul(&d));
        if d.abs()?.value < tiny.value {
            d = tiny_c.clone();
        }
        c = one.add(&aa_e.div(&c)?);
        if c.abs()?.value < tiny.value {
            c = tiny_c.clone();
        }
        d = d.inv()?;
        h = h.mul(&d).mul(&c);
        // Odd step
        let num_o = a.add(&mc).mul(&qab.add(&mc)).mul(z).neg();
        let den_o = a.add(&m2).mul(&qap.add(&m2));
        let aa_o = num_o.div(&den_o)?;
        d = one.add(&aa_o.mul(&d));
        if d.abs()?.value < tiny.value {
            d = tiny_c.clone();
        }
        c = one.add(&aa_o.div(&c)?);
        if c.abs()?.value < tiny.value {
            c = tiny_c.clone();
        }
        d = d.inv()?;
        let del = d.mul(&c);
        h = h.mul(&del);
        if del.sub(&one).abs()?.value < tol.value {
            return Ok(h);
        }
    }
    Err("betacf_cbig: did not converge".into())
}

#[cfg(feature = "bfloat")]
pub fn beta_incomplete_reg_cbig(
    a: &crate::complex::numeric::CBig,
    b: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = a.prec().max(b.prec()).max(z.prec());
    let wp = prec + 24;
    let aw = CBig::new(a.re.with_prec(wp), a.im.with_prec(wp));
    let bw = CBig::new(b.re.with_prec(wp), b.im.with_prec(wp));
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    if zw.is_zero() {
        return if aw.re.is_pos() {
            Ok(CBig::real(BfloatWrapper::zero(prec)))
        } else {
            Err("beta_incomplete_regularized: pole at z=0".into())
        };
    }
    if zw.sub(&one).is_zero() {
        return if bw.re.is_pos() {
            Ok(CBig::real(BfloatWrapper::one(prec)))
        } else {
            Err("beta_incomplete_regularized: pole at z=1".into())
        };
    }
    let zr = zw.re.to_f64();
    let ar = aw.re.to_f64();
    let br = bw.re.to_f64();
    let threshold = if (ar + br + 2.0).abs() > 1e-12 {
        (ar + 1.0) / (ar + br + 2.0)
    } else {
        0.5
    };
    if zw.im.is_zero() && zr > 0.0 && zr < 1.0 && zr > threshold && ar > 0.0 && br > 0.0 {
        let comp = beta_incomplete_reg_cbig(&bw, &aw, &one.sub(&zw))?;
        let res = CBig::real(BfloatWrapper::one(prec)).sub(&comp);
        return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
    }
    let lga = log_gamma_cbig(&aw)?;
    let lgb = log_gamma_cbig(&bw)?;
    let lgab = log_gamma_cbig(&aw.add(&bw))?;
    let bt = lgab
        .sub(&lga)
        .sub(&lgb)
        .add(&aw.mul(&zw.ln()?))
        .add(&bw.mul(&one.sub(&zw).ln()?))
        .exp()?;
    let cf = betacf_cbig(&aw, &bw, &zw, wp)?;
    let res = bt.mul(&cf).div(&aw)?;
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn beta_incomplete_cbig(
    a: &crate::complex::numeric::CBig,
    b: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = a.prec().max(b.prec()).max(z.prec());
    let wp = prec + 24;
    let aw = CBig::new(a.re.with_prec(wp), a.im.with_prec(wp));
    let bw = CBig::new(b.re.with_prec(wp), b.im.with_prec(wp));
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    if zw.is_zero() {
        return if aw.re.is_pos() {
            Ok(CBig::real(BfloatWrapper::zero(prec)))
        } else {
            Err("beta_incomplete: pole at z=0".into())
        };
    }
    if bw.sub(&one).is_zero() {
        let res = cbig_pow(&zw, &aw)?.div(&aw)?;
        return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
    }
    if aw.sub(&one).is_zero() {
        let res = one.sub(&cbig_pow(&one.sub(&zw), &bw)?).div(&bw)?;
        return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
    }
    let zr = zw.re.to_f64();
    let ar = aw.re.to_f64();
    let br = bw.re.to_f64();
    let threshold = if (ar + br + 2.0).abs() > 1e-12 {
        (ar + 1.0) / (ar + br + 2.0)
    } else {
        0.5
    };
    if zw.im.is_zero() && zr > 0.0 && zr < 1.0 && zr > threshold && ar > 0.0 && br > 0.0 {
        let lga = log_gamma_cbig(&aw)?;
        let lgb = log_gamma_cbig(&bw)?;
        let lgab = log_gamma_cbig(&aw.add(&bw))?;
        let beta_val = lga.add(&lgb).sub(&lgab).exp()?;
        let ic = beta_incomplete_reg_cbig(&bw, &aw, &one.sub(&zw))?;
        let res = one
            .sub(&CBig::new(ic.re.with_prec(wp), ic.im.with_prec(wp)))
            .mul(&beta_val);
        return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
    }
    let bt = aw.mul(&zw.ln()?).add(&bw.mul(&one.sub(&zw).ln()?)).exp()?;
    let cf = betacf_cbig(&aw, &bw, &zw, wp)?;
    let res = bt.mul(&cf).div(&aw)?;
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn beta_incomplete_gen_cbig(
    a: &crate::complex::numeric::CBig,
    b: &crate::complex::numeric::CBig,
    z1: &crate::complex::numeric::CBig,
    z2: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    let prec = a.prec().max(b.prec()).max(z1.prec()).max(z2.prec());
    let b2 = beta_incomplete_cbig(a, b, z2)?;
    let b1 = beta_incomplete_cbig(a, b, z1)?;
    let res = b2.sub(&b1);
    Ok(crate::complex::numeric::CBig::new(
        res.re.with_prec(prec),
        res.im.with_prec(prec),
    ))
}
