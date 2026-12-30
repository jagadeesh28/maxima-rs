//! Exponential Integral family (`expintegral_e`, `expintegral_e1`, `expintegral_ei`,
//! `expintegral_li`, `expintegral_si`, `expintegral_ci`, `expintegral_shi`, `expintegral_chi`).
//!
//! Citations:
//! - Maxima 5.50: `src/expintegral.lisp` (2,004 LOC).
//! - Abramowitz & Stegun: Handbook of Mathematical Functions, Ch. 5.

use crate::complex::numeric::C64;
use crate::diff::differentiate;
use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use crate::specfn::SpecialFnKind;

const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;

// =========================================================================
// Exact symbolic reductions
// =========================================================================

pub fn expintegral_e_eval(n: &Expr, z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        if let Expr::Const(r) = n
            && r > &BigRational::from_integer(1.into())
        {
            return Some(Expr::constant(
                BigRational::from_integer(1.into()) / (r - BigRational::from_integer(1.into())),
            ));
        }
        return None;
    }
    if n.is_zero() {
        // E_0(z) = exp(-z) / z
        return Some(Expr::div(Expr::exp(Expr::neg(z.clone())), z.clone()));
    }
    if let Expr::Const(r) = n
        && Rat::is_integer(r)
    {
        use num_traits::ToPrimitive;
        let k = r.to_integer().to_i64()?;
        if (-10..0).contains(&k) {
            // E_{-m}(z) = m! * exp(-z) / z^{m+1} * sum_{j=0}^{m} z^j / j!
            let m = (-k) as usize;
            let mut sum = Expr::int(1);
            let mut fact = 1i64;
            for j in 1..=m {
                fact *= j as i64;
                let term = Expr::div(Expr::pow(z.clone(), Expr::int(j as i64)), Expr::int(fact));
                sum = Expr::add(sum, term);
            }
            let prefix = Expr::div(
                Expr::mul(Expr::int(fact), Expr::exp(Expr::neg(z.clone()))),
                Expr::pow(z.clone(), Expr::int((m + 1) as i64)),
            );
            return Some(Expr::mul(prefix, sum));
        }
    }
    None
}

pub fn expintegral_si_eval(z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        return Some(Expr::int(0));
    }
    if let Expr::Neg(inner) = z {
        return Some(Expr::neg(Expr::special_fn(
            SpecialFnKind::ExpIntegralSi,
            vec![(**inner).clone()],
        )));
    }
    None
}

pub fn expintegral_shi_eval(z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        return Some(Expr::int(0));
    }
    if let Expr::Neg(inner) = z {
        return Some(Expr::neg(Expr::special_fn(
            SpecialFnKind::ExpIntegralShi,
            vec![(**inner).clone()],
        )));
    }
    None
}

pub fn expintegral_li_eval(z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        return Some(Expr::int(0));
    }
    None
}

// =========================================================================
// Derivatives (Maxima `src/expintegral.lisp`)
// =========================================================================

pub fn diff_expintegral_e(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (n, z) = (&args[0], &args[1]);
    let dn = differentiate(n, var);
    let dz = differentiate(z, var);
    if dn.is_zero() && dz.is_zero() {
        return Expr::int(0);
    }
    if dn.is_zero() {
        let nm1 = match n {
            Expr::Const(r) => Expr::constant(Rat::sub(r, &Rat::from_int(1))),
            Expr::Add(a, b) if b.is_one() => (**a).clone(),
            Expr::Add(a, b) if a.is_one() => (**b).clone(),
            _ => crate::simp::simp(&Expr::sub(n.clone(), Expr::int(1))),
        };
        let core = Expr::neg(Expr::special_fn(
            SpecialFnKind::ExpIntegralE,
            vec![nm1, z.clone()],
        ));
        return if dz.is_one() {
            core
        } else {
            Expr::mul(core, dz)
        };
    }
    Expr::derivative(
        Expr::special_fn(SpecialFnKind::ExpIntegralE, args.to_vec()),
        Expr::var(var),
    )
}

pub fn diff_expintegral_e1(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let z = &args[0];
    let dz = differentiate(z, var);
    if dz.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::neg(Expr::div(Expr::exp(Expr::neg(z.clone())), z.clone()));
    if dz.is_one() {
        core
    } else {
        Expr::mul(core, dz)
    }
}

pub fn diff_expintegral_ei(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let z = &args[0];
    let dz = differentiate(z, var);
    if dz.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::div(Expr::exp(z.clone()), z.clone());
    if dz.is_one() {
        core
    } else {
        Expr::mul(core, dz)
    }
}

pub fn diff_expintegral_li(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let z = &args[0];
    let dz = differentiate(z, var);
    if dz.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::div(Expr::int(1), Expr::ln(z.clone()));
    if dz.is_one() {
        core
    } else {
        Expr::mul(core, dz)
    }
}

pub fn diff_expintegral_si(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let z = &args[0];
    let dz = differentiate(z, var);
    if dz.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::div(Expr::sin(z.clone()), z.clone());
    if dz.is_one() {
        core
    } else {
        Expr::mul(core, dz)
    }
}

pub fn diff_expintegral_ci(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let z = &args[0];
    let dz = differentiate(z, var);
    if dz.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::div(Expr::cos(z.clone()), z.clone());
    if dz.is_one() {
        core
    } else {
        Expr::mul(core, dz)
    }
}

pub fn diff_expintegral_shi(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let z = &args[0];
    let dz = differentiate(z, var);
    if dz.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::div(Expr::sinh(z.clone()), z.clone());
    if dz.is_one() {
        core
    } else {
        Expr::mul(core, dz)
    }
}

pub fn diff_expintegral_chi(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let z = &args[0];
    let dz = differentiate(z, var);
    if dz.is_zero() {
        return Expr::int(0);
    }
    let core = Expr::div(Expr::cosh(z.clone()), z.clone());
    if dz.is_one() {
        core
    } else {
        Expr::mul(core, dz)
    }
}

// =========================================================================
// Complex `f64` numerical evaluators (< 1e-13 accuracy)
// =========================================================================

/// Compute $E_n(z)$ via continued fraction (valid for $|z| > 1$ or $\operatorname{Re}(z) > 0$).
fn expintegral_e_cf_c64(n: C64, z: C64) -> Option<C64> {
    const TINY: f64 = 1e-300;
    let mut b = z + n;
    let mut c = C64::real(1.0 / TINY);
    let mut d = if b.abs() < TINY {
        C64::real(1.0 / TINY)
    } else {
        b.inv()?
    };
    let mut h = d;
    let nm1 = n - C64::ONE;
    for i in 1..=500 {
        let fi = i as f64;
        let a = C64::real(-fi) * (nm1 + C64::real(fi));
        b = b + C64::real(2.0);
        d = a * d + b;
        if d.abs() < TINY {
            d = C64::real(TINY);
        }
        c = b + a.div_opt(c)?;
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
    let res = (-z).exp() * h;
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` $E_1(z)$.
pub fn expintegral_e1_c64(z: C64) -> Option<C64> {
    if !z.is_finite() || z.is_zero() {
        return None;
    }
    // Use continued fraction whenever Re(z) > 0 and |z| > 1.5, OR |z| > 25 (away from negative real axis)
    if (z.re > 0.0 && z.abs() > 1.5) || (z.abs() > 12.0 && z.im.abs() > 1.0) {
        return expintegral_e_cf_c64(C64::ONE, z);
    }
    if z.abs() <= 16.0 {
        // Series: E_1(z) = -gamma - ln(z) - sum_{k=1}^\infty (-z)^k / (k * k!)
        let mut pow = C64::ONE;
        let mut fact = 1.0_f64;
        let mut sum = C64::ZERO;
        let neg_z = -z;
        for k in 1..250 {
            pow = pow * neg_z;
            fact *= k as f64;
            let term = pow.div_opt(C64::real((k as f64) * fact))?;
            sum = sum + term;
            if term.abs() <= sum.abs().max(1.0) * 1e-16 {
                break;
            }
        }
        let res = -C64::real(EULER_GAMMA) - z.ln()? - sum;
        return if res.is_finite() { Some(res) } else { None };
    }
    expintegral_e_cf_c64(C64::ONE, z)
}

/// Complex `f64` $E_n(z)$.
pub fn expintegral_e_c64(n: C64, z: C64) -> Option<C64> {
    if !n.is_finite() || !z.is_finite() {
        return None;
    }
    if z.is_zero() {
        return if n.re > 1.0 {
            C64::ONE.div_opt(n - C64::ONE)
        } else {
            None
        };
    }
    if n.is_zero() {
        return (-z).exp().div_opt(z);
    }
    if n.im == 0.0 && n.re == 1.0 {
        return expintegral_e1_c64(z);
    }
    if z.abs() > 2.5 || (z.re > 1.0 && z.abs() > 1.5) {
        return expintegral_e_cf_c64(n, z);
    }
    // Check if n is a positive integer k >= 2
    if n.im == 0.0 && n.re >= 2.0 && n.re.fract() == 0.0 && n.re <= 40.0 {
        let k = n.re as usize;
        // Series (DLMF 8.19.8)
        let mut psi = -EULER_GAMMA;
        for j in 1..k {
            psi += 1.0 / (j as f64);
        }
        let neg_z = -z;
        let mut fact = 1.0_f64;
        for j in 1..k {
            fact *= j as f64;
        }
        let lead = neg_z
            .pow(C64::real((k - 1) as f64))?
            .div_opt(C64::real(fact))?
            * (C64::real(psi) - z.ln()?);
        let mut sum = C64::ZERO;
        let mut pow = C64::ONE;
        let mut mfact = 1.0_f64;
        for m in 0..200 {
            if m > 0 {
                pow = pow * neg_z;
                mfact *= m as f64;
            }
            if m != k - 1 {
                let term = pow.div_opt(C64::real(((m as f64) - ((k - 1) as f64)) * mfact))?;
                sum = sum + term;
                if term.abs() <= sum.abs().max(1.0) * 1e-16 {
                    break;
                }
            }
        }
        let res = lead - sum;
        return if res.is_finite() { Some(res) } else { None };
    }
    // General order n: E_n(z) = z^{n-1} * Gamma(1-n, z)
    let g = crate::specfn::gamma::gamma_incomplete_c64(C64::ONE - n, z)?;
    let res = z.pow(n - C64::ONE)? * g;
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` $\operatorname{Ei}(z)$.
pub fn expintegral_ei_c64(z: C64) -> Option<C64> {
    if !z.is_finite() || z.is_zero() {
        return None;
    }
    if z.abs() <= 10.0 {
        // Ei(z) = gamma + ln(z) + sum_{k=1}^\infty z^k / (k * k!) (with real principal value on z > 0)
        let mut pow = C64::ONE;
        let mut fact = 1.0_f64;
        let mut sum = C64::ZERO;
        for k in 1..250 {
            pow = pow * z;
            fact *= k as f64;
            let term = pow.div_opt(C64::real((k as f64) * fact))?;
            sum = sum + term;
            if term.abs() <= sum.abs().max(1.0) * 1e-16 {
                break;
            }
        }
        let lz = if z.im == 0.0 && z.re < 0.0 {
            C64::real((-z.re).ln())
        } else {
            z.ln()?
        };
        let res = C64::real(EULER_GAMMA) + lz + sum;
        return if res.is_finite() { Some(res) } else { None };
    }
    // Relation to E_1(-z)
    let e1 = expintegral_e1_c64(-z)?;
    if z.im == 0.0 {
        Some(C64::real(-e1.re))
    } else if z.im > 0.0 {
        Some(-e1 + C64::new(0.0, std::f64::consts::PI))
    } else {
        Some(-e1 - C64::new(0.0, std::f64::consts::PI))
    }
}

/// Complex `f64` $\operatorname{li}(z) = \operatorname{Ei}(\ln z)$.
pub fn expintegral_li_c64(z: C64) -> Option<C64> {
    if z.is_zero() {
        return Some(C64::ZERO);
    }
    expintegral_ei_c64(z.ln()?)
}

/// Complex `f64` $\operatorname{Si}(z)$.
pub fn expintegral_si_c64(z: C64) -> Option<C64> {
    if z.is_zero() {
        return Some(C64::ZERO);
    }
    if z.abs() <= 12.0 {
        let neg_z2 = -(z * z);
        let mut pow = z;
        let mut fact = 1.0_f64;
        let mut sum = z;
        for k in 1..200 {
            pow = pow * neg_z2;
            fact *= ((2 * k) * (2 * k + 1)) as f64;
            let term = pow.div_opt(C64::real(fact * (2 * k + 1) as f64))?;
            sum = sum + term;
            if term.abs() <= sum.abs().max(1.0) * 1e-16 {
                break;
            }
        }
        return if sum.is_finite() { Some(sum) } else { None };
    }
    // Si(z) = (1/(2i)) * (E_1(i*z) - E_1(-i*z)) + pi/2 * sign(Re(z))
    if z.re < 0.0 {
        return expintegral_si_c64(-z).map(|v| -v);
    }
    let ep = expintegral_e1_c64(C64::I * z)?;
    let em = expintegral_e1_c64(-C64::I * z)?;
    let res = (ep - em).div_opt(C64::new(0.0, 2.0))? + C64::real(std::f64::consts::FRAC_PI_2);
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` $\operatorname{Ci}(z)$.
pub fn expintegral_ci_c64(z: C64) -> Option<C64> {
    if !z.is_finite() || z.is_zero() {
        return None;
    }
    if z.abs() <= 12.0 {
        let neg_z2 = -(z * z);
        let mut pow = C64::ONE;
        let mut fact = 1.0_f64;
        let mut sum = C64::ZERO;
        for k in 1..200 {
            pow = pow * neg_z2;
            fact *= ((2 * k - 1) * (2 * k)) as f64;
            let term = pow.div_opt(C64::real(fact * (2 * k) as f64))?;
            sum = sum + term;
            if term.abs() <= sum.abs().max(1.0) * 1e-16 {
                break;
            }
        }
        let res = C64::real(EULER_GAMMA) + z.ln()? + sum;
        return if res.is_finite() { Some(res) } else { None };
    }
    let ep = expintegral_e1_c64(C64::I * z)?;
    let em = expintegral_e1_c64(-C64::I * z)?;
    let res = -(ep + em) * C64::real(0.5);
    if res.is_finite() { Some(res) } else { None }
}

/// Complex `f64` $\operatorname{Shi}(z) = -i \operatorname{Si}(iz)$.
pub fn expintegral_shi_c64(z: C64) -> Option<C64> {
    if z.is_zero() {
        return Some(C64::ZERO);
    }
    if z.abs() <= 12.0 {
        let z2 = z * z;
        let mut pow = z;
        let mut fact = 1.0_f64;
        let mut sum = z;
        for k in 1..200 {
            pow = pow * z2;
            fact *= ((2 * k) * (2 * k + 1)) as f64;
            let term = pow.div_opt(C64::real(fact * (2 * k + 1) as f64))?;
            sum = sum + term;
            if term.abs() <= sum.abs().max(1.0) * 1e-16 {
                break;
            }
        }
        return if sum.is_finite() { Some(sum) } else { None };
    }
    let s = expintegral_si_c64(C64::I * z)?;
    Some(-C64::I * s)
}

/// Complex `f64` $\operatorname{Chi}(z)$.
pub fn expintegral_chi_c64(z: C64) -> Option<C64> {
    if !z.is_finite() || z.is_zero() {
        return None;
    }
    if z.abs() <= 12.0 {
        let z2 = z * z;
        let mut pow = C64::ONE;
        let mut fact = 1.0_f64;
        let mut sum = C64::ZERO;
        for k in 1..200 {
            pow = pow * z2;
            fact *= ((2 * k - 1) * (2 * k)) as f64;
            let term = pow.div_opt(C64::real(fact * (2 * k) as f64))?;
            sum = sum + term;
            if term.abs() <= sum.abs().max(1.0) * 1e-16 {
                break;
            }
        }
        let res = C64::real(EULER_GAMMA) + z.ln()? + sum;
        return if res.is_finite() { Some(res) } else { None };
    }
    let ep = expintegral_e1_c64(z)?;
    let em = expintegral_e1_c64(-z)?;
    let res = -(ep + em) * C64::real(0.5);
    if res.is_finite() { Some(res) } else { None }
}

// =========================================================================
// Arbitrary-precision `bfloat` (`CBig`) evaluators
// =========================================================================

#[cfg(feature = "bfloat")]
fn euler_gamma_bfloat(prec: usize) -> Result<crate::bfloat::BfloatWrapper, String> {
    // 100-digit Euler-Mascheroni constant
    const GAMMA_100: &str = "0.5772156649015328606065120900824024310421593359399235988057672348848677267776646709369470632917467495";
    crate::bfloat::BfloatWrapper::parse(GAMMA_100, prec)
}

#[cfg(feature = "bfloat")]
fn expintegral_e_cf_cbig(
    n: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let wp = n.prec().max(z.prec()) + 24;
    let n = CBig::new(n.re.with_prec(wp), n.im.with_prec(wp));
    let z = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let two = CBig::real(BfloatWrapper::from_i64(2, wp));
    let tiny = BfloatWrapper::parse(&format!("1e-{}", wp + 10), wp)?;
    let tiny_c = CBig::real(tiny.clone());
    let inv_tiny = one.div(&tiny_c)?;
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;

    let mut b = z.add(&n);
    let mut c = inv_tiny;
    let mut d = if b.abs()?.value < tiny.value {
        CBig::real(BfloatWrapper::one(wp).div(&tiny)?)
    } else {
        one.div(&b)?
    };
    let mut h = d.clone();
    let nm1 = n.sub(&one);
    for i in 1..=600 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let fi = CBig::real(BfloatWrapper::from_i64(i, wp));
        let a = fi.neg().mul(&nm1.add(&fi));
        b = b.add(&two);
        d = a.mul(&d).add(&b);
        if d.abs()?.value < tiny.value {
            d = tiny_c.clone();
        }
        c = b.add(&a.div(&c)?);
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
    let res = z.neg().exp()?.mul(&h);
    let p = n.prec().min(z.prec()).max(1);
    Ok(CBig::new(res.re.with_prec(p), res.im.with_prec(p)))
}

#[cfg(feature = "bfloat")]
pub fn expintegral_e1_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = z.prec();
    let wp = prec + 24;
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let z_f64 = zw.re.to_f64().hypot(zw.im.to_f64());
    if (zw.re.is_pos() && z_f64 > 2.5) || (z_f64 > 14.0 && zw.im.abs().to_f64() > 1.0) {
        let r = expintegral_e_cf_cbig(&CBig::real(BfloatWrapper::one(wp)), &zw)?;
        return Ok(CBig::new(r.re.with_prec(prec), r.im.with_prec(prec)));
    }
    let neg_z = zw.neg();
    let mut pow = CBig::real(BfloatWrapper::one(wp));
    let mut sum = CBig::real(BfloatWrapper::zero(wp));
    let mut fact = BfloatWrapper::one(wp);
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    for k in 1..=500 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        pow = pow.mul(&neg_z);
        let kf = BfloatWrapper::from_i64(k, wp);
        fact = fact.mul(&kf);
        let term = pow.div(&CBig::real(kf.mul(&fact)))?;
        sum = sum.add(&term);
        let scale = sum.abs()?.add(&BfloatWrapper::one(wp));
        if term.abs()?.value < tol.mul(&scale).value {
            break;
        }
    }
    let gamma = CBig::real(euler_gamma_bfloat(wp)?);
    let res = gamma.neg().sub(&zw.ln()?).sub(&sum);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn expintegral_e_cbig(
    n: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = n.prec().max(z.prec());
    if n.im.is_zero() && n.re.is_one() {
        return expintegral_e1_cbig(z);
    }
    let wp = prec + 24;
    let nw = CBig::new(n.re.with_prec(wp), n.im.with_prec(wp));
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    if zw.re.is_zero() && zw.im.is_zero() {
        if nw.re.to_f64() > 1.0 {
            let one = CBig::real(BfloatWrapper::one(wp));
            let r = one.div(&nw.sub(&one))?;
            return Ok(CBig::new(r.re.with_prec(prec), r.im.with_prec(prec)));
        }
        return Err("expintegral_e pole at z=0".into());
    }
    if nw.re.is_zero() && nw.im.is_zero() {
        let r = zw.neg().exp()?.div(&zw)?;
        return Ok(CBig::new(r.re.with_prec(prec), r.im.with_prec(prec)));
    }
    // Use continued fraction
    let r = expintegral_e_cf_cbig(&nw, &zw)?;
    Ok(CBig::new(r.re.with_prec(prec), r.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn expintegral_si_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = z.prec();
    let wp = prec + 24;
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let neg_z2 = zw.mul(&zw).neg();
    let mut pow = zw.clone();
    let mut sum = zw;
    let mut fact = BfloatWrapper::one(wp);
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    for k in 1..=400 {
        pow = pow.mul(&neg_z2);
        let d1 = BfloatWrapper::from_i64(2 * k, wp);
        let d2 = BfloatWrapper::from_i64(2 * k + 1, wp);
        fact = fact.mul(&d1).mul(&d2);
        let term = pow.div(&CBig::real(fact.mul(&d2)))?;
        sum = sum.add(&term);
        let scale = sum.abs()?.add(&BfloatWrapper::one(wp));
        if term.abs()?.value < tol.mul(&scale).value {
            break;
        }
    }
    Ok(CBig::new(sum.re.with_prec(prec), sum.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn expintegral_ei_cbig(
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = z.prec();
    let wp = prec + 24;
    let zw = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let mut pow = CBig::real(BfloatWrapper::one(wp));
    let mut sum = CBig::real(BfloatWrapper::zero(wp));
    let mut fact = BfloatWrapper::one(wp);
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(6)), wp)?;
    for k in 1..=500 {
        pow = pow.mul(&zw);
        let kf = BfloatWrapper::from_i64(k, wp);
        fact = fact.mul(&kf);
        let term = pow.div(&CBig::real(kf.mul(&fact)))?;
        sum = sum.add(&term);
        let scale = sum.abs()?.add(&BfloatWrapper::one(wp));
        if term.abs()?.value < tol.mul(&scale).value {
            break;
        }
    }
    let lz = if zw.im.is_zero() && zw.re.is_neg() {
        CBig::real(zw.re.neg().ln()?)
    } else {
        zw.ln()?
    };
    let gamma = CBig::real(euler_gamma_bfloat(wp)?);
    let res = gamma.add(&lz).add(&sum);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}
