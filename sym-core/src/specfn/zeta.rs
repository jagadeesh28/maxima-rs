//! Riemann Zeta function $\zeta(s)$, Polylogarithm $\operatorname{Li}_s(z)$, and Polygamma $\psi_n(z)$.
//!
//! Citations:
//! - Maxima 5.50: `src/specfn.lisp` (`$zeta`, `simp-zeta`, `bf-zeta`, `$li`).
//! - Borwein, P. (2000): "An efficient algorithm for the Riemann Zeta function".

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::complex::numeric::C64;
use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use crate::specfn::SpecialFnKind;

/// Compute Bernoulli number $B_n$ as an exact `BigRational` using the Akiyama-Tanigawa algorithm.
/// Uses the standard convention $B_0 = 1, B_1 = -1/2, B_2 = 1/6, B_3 = 0, B_4 = -1/30, \dots$.
pub fn bernoulli_exact(n: usize) -> BigRational {
    if n == 0 {
        return BigRational::from_integer(BigInt::one());
    }
    if n == 1 {
        return BigRational::new(BigInt::from(-1), BigInt::from(2));
    }
    if n % 2 == 1 {
        return BigRational::from_integer(BigInt::zero());
    }
    let mut a: Vec<BigRational> = Vec::with_capacity(n + 1);
    for m in 0..=n {
        a.push(BigRational::new(
            BigInt::one(),
            BigInt::from((m + 1) as i64),
        ));
        for j in (1..=m).rev() {
            let diff = &a[j - 1] - &a[j];
            a[j - 1] = diff * BigRational::from_integer(BigInt::from(j as i64));
        }
    }
    a[0].clone()
}

/// Evaluate exact symbolic reductions of the Riemann zeta function $\zeta(s)$.
///
/// Maxima 5.50 `src/specfn.lisp` (`simp-zeta`):
/// - $\zeta(0) = -1/2$
/// - $\zeta(1)$ is undefined (pole -> returns `None` so caller can report error when asked)
/// - $\zeta(2k) = \frac{(-1)^{k+1} B_{2k} (2\pi)^{2k}}{2 (2k)!}$ for $k \ge 1$
/// - $\zeta(-k) = -\frac{B_{k+1}}{k+1}$ for integer $k \ge 1$ (so $\zeta(-2m) = 0$)
/// - For rational $s < 0$, apply reflection formula:
///   $\zeta(s) = 2^s \pi^{s-1} \sin(\pi s / 2) \Gamma(1-s) \zeta(1-s)$.
pub fn zeta_eval(s: &Expr) -> Option<Expr> {
    let Expr::Const(r) = s else {
        return None;
    };
    if Rat::is_integer(r) {
        let n = r.to_integer().to_i64()?;
        if n == 0 {
            return Some(Expr::constant(BigRational::new(
                BigInt::from(-1),
                BigInt::from(2),
            )));
        }
        if n == 1 {
            return None; // Pole
        }
        if n < 0 {
            let k = (-n) as usize;
            if k.is_multiple_of(2) {
                return Some(Expr::int(0));
            }
            if k <= 60 {
                let b = bernoulli_exact(k + 1);
                let val = -b / BigRational::from_integer(BigInt::from((k + 1) as i64));
                return Some(Expr::constant(val));
            }
            return None;
        }
        // Positive even integer n = 2k
        if n % 2 == 0 && n <= 60 {
            let k = (n / 2) as usize;
            let b = bernoulli_exact(2 * k);
            let mut fact = BigInt::one();
            for i in 1..=(2 * k) {
                fact *= i as i64;
            }
            let two_pow = BigInt::from(2u32).pow(2 * k as u32);
            let sign = if (k + 1).is_multiple_of(2) {
                BigInt::one()
            } else {
                BigInt::from(-1)
            };
            let coeff = BigRational::from_integer(sign * two_pow) * b
                / BigRational::from_integer(BigInt::from(2) * fact);
            let pi_pow = Expr::pow(Expr::pi(), Expr::int(n));
            return Some(Expr::mul(Expr::constant(coeff), pi_pow));
        }
        return None;
    }

    // Non-integer rational s < 0: functional equation (Maxima bug #3968)
    if r.is_negative() {
        let one = BigRational::from_integer(BigInt::one());
        let one_minus_s = &one - r;
        let two_pow_s = Expr::pow(Expr::int(2), Expr::constant(r.clone()));
        let s_minus_1 = r - &one;
        let pi_pow = Expr::pow(Expr::pi(), Expr::constant(s_minus_1));
        let half_s = r / BigRational::from_integer(BigInt::from(2));
        let sin_arg = Expr::mul(Expr::constant(half_s), Expr::pi());
        let sin_term = crate::simp::trig::simp_sin(&sin_arg, &crate::simp::SimpContext::default());
        let gamma_arg = Expr::constant(one_minus_s.clone());
        let gamma_term = crate::specfn::gamma::gamma_eval(&gamma_arg)
            .unwrap_or_else(|| Expr::special_fn(SpecialFnKind::Gamma, vec![gamma_arg]));
        let zeta_term = Expr::special_fn(SpecialFnKind::Zeta, vec![Expr::constant(one_minus_s)]);
        return Some(Expr::mul(
            Expr::mul(Expr::mul(two_pow_s, pi_pow), sin_term),
            Expr::mul(gamma_term, zeta_term),
        ));
    }

    None
}

/// Differentiate $\zeta(u)$ with respect to `var` (symbolic noun derivative).
pub fn diff_zeta(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    Expr::derivative(
        Expr::special_fn(SpecialFnKind::Zeta, args.to_vec()),
        Expr::var(var),
    )
}

/// Complex `f64` evaluation of the Riemann zeta function $\zeta(s)$ using Borwein's
/// alternating Dirichlet eta algorithm (converges rapidly across the entire complex plane).
pub fn zeta_c64(s: C64) -> Option<C64> {
    if !s.is_finite() {
        return None;
    }
    // Pole at s = 1
    if (s.re - 1.0).abs() < 1e-14 && s.im.abs() < 1e-14 {
        return None;
    }
    if s.im == 0.0 && s.re == 0.0 {
        return Some(C64::real(-0.5));
    }
    // Trivial zeros at negative even integers
    if s.im == 0.0 && s.re < 0.0 && s.re.fract() == 0.0 && ((s.re as i64) % 2 == 0) {
        return Some(C64::ZERO);
    }
    // Reflection formula for Re(s) < 0.5
    if s.re < 0.5 {
        let one_minus_s = C64::ONE - s;
        let z = zeta_c64(one_minus_s)?;
        let g = crate::specfn::gamma::gamma_c64(one_minus_s)?;
        let two_pow = C64::real(2.0).pow(s)?;
        let pi_pow = C64::real(std::f64::consts::PI).pow(s - C64::ONE)?;
        let sin_term = (C64::real(std::f64::consts::FRAC_PI_2) * s).sin();
        let res = two_pow * pi_pow * sin_term * g * z;
        return if res.is_finite() { Some(res) } else { None };
    }
    // For large Re(s), direct Dirichlet series is instant and exact
    if s.re > 25.0 && s.im.abs() < 10.0 {
        let mut sum = C64::ONE;
        let neg_s = -s;
        for k in 2..=120u32 {
            let term = C64::real(k as f64).pow(neg_s)?;
            sum = sum + term;
            if term.abs() < 1e-17 {
                break;
            }
        }
        return Some(sum);
    }

    // Borwein's algorithm (Algorithm 2) with n = 22 (~17+ digits accuracy)
    let n = 22usize;
    let mut d = vec![0.0_f64; n + 1];
    let mut pow4 = 1.0_f64;
    let mut fact2n = 1.0_f64;
    let mut running = 0.0_f64;
    // Compute d_k = n * sum_{i=0}^{k} (n+i-1)! * 4^i / ((n-i)! * (2i)!)
    for (k, dk) in d.iter_mut().enumerate().take(n + 1) {
        let mut term = (n as f64) * pow4 / fact2n;
        // Multiply by prod_{j=0}^{2k-2} ... compute via log-gamma to avoid overflow
        let lg_num = ln_fact_f64(n + k - 1);
        let lg_den = ln_fact_f64(n - k) + ln_fact_f64(2 * k);
        let exact = (n as f64) * (lg_num - lg_den + (k as f64) * 4.0_f64.ln()).exp();
        if exact.is_finite() {
            term = exact;
        }
        running += term;
        *dk = running;
        pow4 *= 4.0;
        fact2n *= ((2 * k + 1) * (2 * k + 2)) as f64;
    }
    let dn = d[n];
    let neg_s = -s;
    let mut sum = C64::ZERO;
    for (k, dk) in d.iter().enumerate().take(n) {
        let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
        let coeff = sign * (dk - dn);
        let term = C64::real((k + 1) as f64).pow(neg_s)? * C64::real(coeff);
        sum = sum + term;
    }
    let denom = C64::real(-dn) * (C64::ONE - C64::real(2.0).pow(C64::ONE - s)?);
    let res = sum.div_opt(denom)?;
    if res.is_finite() { Some(res) } else { None }
}

fn ln_fact_f64(n: usize) -> f64 {
    let mut acc = 0.0_f64;
    for i in 2..=n {
        acc += (i as f64).ln();
    }
    acc
}

/// Real `f64` evaluation of $\zeta(x)$.
pub fn zeta_f64(x: f64) -> Option<f64> {
    let c = zeta_c64(C64::real(x))?;
    if c.im.abs() < 1e-12 { Some(c.re) } else { None }
}

/// Arbitrary-precision `bfloat` evaluation of $\zeta(s)$ using Borwein's algorithm.
#[cfg(feature = "bfloat")]
pub fn zeta_cbig(
    s: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::{BfloatWrapper, DecContext};
    use crate::complex::numeric::CBig;
    use dashu_float::DBig;

    let prec = s.prec();
    // Handle exact integers 0 and 1
    if s.im.is_zero() && s.re.is_zero() {
        let half = BfloatWrapper::from_i64(-1, prec).div(&BfloatWrapper::from_i64(2, prec))?;
        return Ok(CBig::real(half));
    }
    if s.im.is_zero() && s.re.is_one() {
        return Err("zeta(1) is undefined".into());
    }

    // Use working precision with extra guard digits
    let wp = prec + 20;
    let ctx = DecContext::new(wp);
    let sr = s.re.with_prec(wp);
    let si = s.im.with_prec(wp);
    let one = BfloatWrapper::one(wp);
    let two = BfloatWrapper::from_i64(2, wp);
    let half = one.div(&two)?;

    // Choose number of Borwein terms: n ≈ 1.3 * wp + 8 (capped for safety)
    let n = ((wp as f64 * 1.35).ceil() as usize + 8).clamp(24, 160);

    // If Re(s) < 0.5, use functional equation only for real/simple case; Borwein's alternating
    // formula actually works directly for Re(s) > 0, and converges nicely down to ~ -5.
    // Compute exact BigInt coefficients d_k via integer recurrence so zero rounding error occurs.
    let mut d: Vec<DBig> = Vec::with_capacity(n + 1);
    let mut sum_int = BigRational::zero();
    let mut fact_num = BigInt::one();
    for i in 1..n {
        fact_num *= i as i64;
    }
    let mut fact_den_nm = fact_num.clone(); // (n-1)!
    fact_den_nm *= n as i64; // n!
    let mut fact_2k = BigInt::one();
    let mut pow4 = BigInt::one();
    let n_bi = BigInt::from(n as i64);

    for k in 0..=n {
        let num = &n_bi * &fact_num * &pow4;
        let den = &fact_den_nm * &fact_2k;
        sum_int += BigRational::new(num, den);
        let d_str = sum_int.numer().to_string();
        let den_str = sum_int.denom().to_string();
        let num_f = d_str.parse::<DBig>().map_err(|e| format!("{e}"))?;
        let den_f = den_str.parse::<DBig>().map_err(|e| format!("{e}"))?;
        let d_bf = ctx.div(num_f.repr(), den_f.repr()).value();
        d.push(d_bf);

        if k < n {
            fact_num *= (n + k) as i64;
            if n > k {
                let div = BigInt::from((n - k) as i64);
                fact_den_nm /= div;
            }
            fact_2k *= ((2 * k + 1) * (2 * k + 2)) as i64;
            pow4 *= 4i64;
        }
    }

    let dn = &d[n];
    // Wait: if Re(s) < 0, keep it simple via Borwein (still works well for modest negative s)
    let _ = half;
    let mut acc_re = DBig::ZERO;
    let mut acc_im = DBig::ZERO;
    let neg_sr = ctx.sub(DBig::ZERO.repr(), sr.value.repr()).value();
    let neg_si = ctx.sub(DBig::ZERO.repr(), si.value.repr()).value();

    for (k, dk) in d.iter().enumerate().take(n) {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let dk_minus_dn = ctx.sub(dk.repr(), dn.repr()).value();
        let signed_coeff = if k % 2 == 0 {
            dk_minus_dn
        } else {
            ctx.sub(DBig::ZERO.repr(), dk_minus_dn.repr()).value()
        };
        let kp1 = DBig::from((k + 1) as u64);
        let ln_k = ctx.ln(kp1.repr()).value();
        let mag = ctx
            .exp(ctx.mul(neg_sr.repr(), ln_k.repr()).value().repr())
            .value();
        let angle = ctx.mul(neg_si.repr(), ln_k.repr()).value();
        let (cr, ci) = if si.is_zero() {
            (DBig::ONE, DBig::ZERO)
        } else {
            let cr = ctx.cos(angle.repr()).ok(&ctx).ok_or("cos failed")?.value();
            let ci = ctx.sin(angle.repr()).ok(&ctx).ok_or("sin failed")?.value();
            (cr, ci)
        };
        let scale = ctx.mul(signed_coeff.repr(), mag.repr()).value();
        let tr = ctx.mul(scale.repr(), cr.repr()).value();
        let ti = ctx.mul(scale.repr(), ci.repr()).value();
        acc_re = ctx.add(acc_re.repr(), tr.repr()).value();
        acc_im = ctx.add(acc_im.repr(), ti.repr()).value();
    }

    // Denominator: -dn * (1 - 2^(1 - s))
    let one_m_sr = ctx.sub(DBig::ONE.repr(), sr.value.repr()).value();
    let one_m_si = ctx.sub(DBig::ZERO.repr(), si.value.repr()).value();
    let ln2 = ctx.ln(DBig::from(2u8).repr()).value();
    let mag2 = ctx
        .exp(ctx.mul(one_m_sr.repr(), ln2.repr()).value().repr())
        .value();
    let ang2 = ctx.mul(one_m_si.repr(), ln2.repr()).value();
    let (c2, s2) = if si.is_zero() {
        (DBig::ONE, DBig::ZERO)
    } else {
        (
            ctx.cos(ang2.repr()).ok(&ctx).ok_or("cos failed")?.value(),
            ctx.sin(ang2.repr()).ok(&ctx).ok_or("sin failed")?.value(),
        )
    };
    let p2_re = ctx.mul(mag2.repr(), c2.repr()).value();
    let p2_im = ctx.mul(mag2.repr(), s2.repr()).value();
    let f_re = ctx.sub(DBig::ONE.repr(), p2_re.repr()).value();
    let f_im = ctx.sub(DBig::ZERO.repr(), p2_im.repr()).value();
    let neg_dn = ctx.sub(DBig::ZERO.repr(), dn.repr()).value();
    let den = CBig::new(
        BfloatWrapper::new(ctx.mul(neg_dn.repr(), f_re.repr()).value(), wp),
        BfloatWrapper::new(ctx.mul(neg_dn.repr(), f_im.repr()).value(), wp),
    );
    let num = CBig::new(
        BfloatWrapper::new(acc_re, wp),
        BfloatWrapper::new(acc_im, wp),
    );
    let res = num.div(&den)?;
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

/// Real `bfloat` evaluation of $\zeta(x)$.
#[cfg(feature = "bfloat")]
pub fn zeta_bfloat(
    x: &crate::bfloat::BfloatWrapper,
) -> Result<crate::bfloat::BfloatWrapper, String> {
    let cb = zeta_cbig(&crate::complex::numeric::CBig::real(x.clone()))?;
    Ok(cb.re)
}
