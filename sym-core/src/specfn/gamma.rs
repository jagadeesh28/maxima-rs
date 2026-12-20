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
