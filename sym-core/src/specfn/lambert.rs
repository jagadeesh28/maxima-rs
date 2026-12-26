//! Lambert $W$ function and generalized branches $W_k(z)$.
//!
//! Citations:
//! - Maxima 5.50: `src/specfn.lisp` (`simp-lambert-w`, `simp-generalized-lambert-w`).
//! - Corless, Gonnet, Hare, Jeffrey, Knuth (1996): "On the Lambert W function".

use crate::complex::numeric::C64;
use crate::expr::Expr;
use crate::specfn::SpecialFnKind;

/// Exact symbolic reductions for the principal branch `lambert_w(z)`.
///
/// Maxima 5.50 `src/specfn.lisp`:
/// - `lambert_w(0) = 0`
/// - `lambert_w(%e) = 1`
/// - `lambert_w(-1/%e) = -1`
/// - `lambert_w(-log(2)/2) = -log(2)`
/// - `lambert_w(-%pi/2) = %i*%pi/2`
pub fn lambert_w_eval(z: &Expr) -> Option<Expr> {
    if z.is_zero() {
        return Some(Expr::int(0));
    }
    if *z == Expr::e() {
        return Some(Expr::int(1));
    }
    // Check -1/%e = -exp(-1) = -1 * %e^-1
    let neg_inv_e_1 = Expr::neg(Expr::exp(Expr::int(-1)));
    let neg_inv_e_2 = Expr::neg(Expr::div(Expr::int(1), Expr::e()));
    let neg_inv_e_3 = Expr::div(Expr::int(-1), Expr::e());
    let neg_inv_e_4 = Expr::neg(Expr::pow(Expr::e(), Expr::int(-1)));
    if *z == neg_inv_e_1 || *z == neg_inv_e_2 || *z == neg_inv_e_3 || *z == neg_inv_e_4 {
        return Some(Expr::int(-1));
    }
    // Check numeric/symbolic canonical match for -%pi/2 and -log(2)/2
    let half = crate::rational::BigRational::new(1.into(), 2.into());
    let neg_half = crate::rational::BigRational::new((-1).into(), 2.into());
    if *z == Expr::mul(Expr::constant(neg_half.clone()), Expr::pi())
        || *z == Expr::neg(Expr::div(Expr::pi(), Expr::int(2)))
        || *z == Expr::neg(Expr::mul(Expr::constant(half.clone()), Expr::pi()))
        || *z == Expr::div(Expr::neg(Expr::pi()), Expr::int(2))
    {
        return Some(Expr::mul(
            Expr::mul(Expr::constant(half), Expr::i()),
            Expr::pi(),
        ));
    }
    let ln2 = Expr::ln(Expr::int(2));
    if *z == Expr::mul(Expr::constant(neg_half), ln2.clone())
        || *z == Expr::neg(Expr::div(ln2.clone(), Expr::int(2)))
        || *z == Expr::neg(Expr::mul(Expr::constant(half), ln2.clone()))
        || *z == Expr::div(Expr::neg(ln2.clone()), Expr::int(2))
    {
        return Some(Expr::neg(ln2));
    }
    // Also detect exact structural difference from special points via simp
    let simp = crate::simp::SimpContext::default();
    let d = crate::simp::simp_with_ctx(
        &Expr::sub(z.clone(), Expr::neg(Expr::div(Expr::pi(), Expr::int(2)))),
        &simp,
    );
    if d.is_zero() {
        return Some(Expr::div(Expr::mul(Expr::i(), Expr::pi()), Expr::int(2)));
    }
    None
}

/// Differentiate `lambert_w(u)` with respect to `var`:
/// $\frac{d}{dx} W(u) = \frac{e^{-W(u)}}{W(u) + 1} \frac{du}{dx}$.
pub fn diff_lambert_w(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let u = &args[0];
    let du = crate::diff::differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let w = Expr::special_fn(SpecialFnKind::LambertW, vec![u.clone()]);
    let core = Expr::div(Expr::exp(Expr::neg(w.clone())), Expr::add(w, Expr::int(1)));
    if du.is_one() {
        core
    } else {
        Expr::mul(core, du)
    }
}

/// Differentiate `generalized_lambert_w(k, u)` with respect to `var`.
pub fn diff_generalized_lambert_w(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let k = &args[0];
    let u = &args[1];
    let du = crate::diff::differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let w = Expr::special_fn(
        SpecialFnKind::GeneralizedLambertW,
        vec![k.clone(), u.clone()],
    );
    let core = Expr::div(Expr::exp(Expr::neg(w.clone())), Expr::add(w, Expr::int(1)));
    if du.is_one() {
        core
    } else {
        Expr::mul(core, du)
    }
}

/// Complex `f64` evaluation of the $k$-th branch of the Lambert $W$ function $W_k(z)$
/// using Halley's method with Corless-Gonnet-Hare-Jeffrey-Knuth initial guesses.
pub fn lambert_w_c64(k: i32, z: C64) -> Option<C64> {
    if !z.is_finite() {
        return None;
    }
    if z.is_zero() {
        return if k == 0 { Some(C64::ZERO) } else { None };
    }
    let inv_e = 1.0 / std::f64::consts::E;
    // Near branch point z = -1/e
    if (z.re + inv_e).abs() < 1e-14 && z.im.abs() < 1e-14 && (k == 0 || k == -1) {
        return Some(C64::real(-1.0));
    }

    let two_pi_k = 2.0 * std::f64::consts::PI * (k as f64);
    let mut w = if k == 0 {
        if z.abs() < 0.5 {
            // Series near 0
            z - z * z + z * z * z * C64::real(1.5)
        } else if z.im == 0.0 && z.re > -inv_e && z.re < 0.0 {
            let p = (2.0 * (std::f64::consts::E * z.re + 1.0)).max(0.0).sqrt();
            C64::real(-1.0 + p - p * p / 3.0)
        } else {
            let l1 = z.ln()?;
            if z.abs() > 3.0 {
                let l2 = l1.ln()?;
                l1 - l2 + l2.div_opt(l1)?
            } else {
                l1
            }
        }
    } else if k == -1 && z.im == 0.0 && z.re > -inv_e && z.re < 0.0 {
        let p = -(2.0 * (std::f64::consts::E * z.re + 1.0)).max(0.0).sqrt();
        C64::real(-1.0 + p - p * p / 3.0)
    } else {
        let l1 = z.ln()? + C64::new(0.0, two_pi_k);
        let l2 = l1.ln()?;
        if (z + C64::real(inv_e)).abs() < 0.05 && (k == 0 || k == -1) {
            let p = (C64::real(2.0) * (C64::real(std::f64::consts::E) * z + C64::ONE)).sqrt();
            let s = if k == -1 { -p } else { p };
            -C64::ONE + s - s * s * C64::real(1.0 / 3.0)
        } else {
            l1 - l2 + l2.div_opt(l1)?
        }
    };

    // Halley's iteration: w_{n+1} = w - f / (f' - f*f''/(2*f'))
    // For f(w) = w*e^w - z:
    //   f' = e^w*(w+1)
    //   w_{n+1} = w - (w*e^w - z) / (e^w*(w+1) - (w+2)*(w*e^w - z)/(2*(w+1)))
    for _ in 0..80 {
        let ew = w.exp();
        let wew = w * ew;
        let f = wew - z;
        let wp1 = w + C64::ONE;
        if wp1.abs() < 1e-15 {
            break;
        }
        let denom = ew * wp1 - (w + C64::real(2.0)) * f.div_opt(C64::real(2.0) * wp1)?;
        if denom.abs() == 0.0 {
            break;
        }
        let step = f.div_opt(denom)?;
        w = w - step;
        if !w.is_finite() {
            return None;
        }
        if step.abs() <= 1e-15 * w.abs().max(1.0) {
            break;
        }
    }
    if w.is_finite() { Some(w) } else { None }
}

/// Real `f64` evaluation of the principal branch `lambert_w(x)`.
pub fn lambert_w_f64(x: f64) -> Option<f64> {
    let c = lambert_w_c64(0, C64::real(x))?;
    if c.im.abs() < 1e-12 { Some(c.re) } else { None }
}

/// Arbitrary-precision `bfloat` evaluation of $W_k(z)$ using Halley's method.
#[cfg(feature = "bfloat")]
pub fn lambert_w_cbig(
    k: i32,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;

    let prec = z.prec();
    let wp = prec + 24;
    let zr = z.re.with_prec(wp);
    let zi = z.im.with_prec(wp);
    if zr.is_zero() && zi.is_zero() {
        return if k == 0 {
            Ok(CBig::real(BfloatWrapper::zero(prec)))
        } else {
            Err("generalized_lambert_w(k, 0) undefined for k != 0".into())
        };
    }

    // Check if z is huge (> 1e200): compute initial guess purely in bfloat via ln(z) - ln(ln(z))
    let zc = CBig::new(zr.clone(), zi.clone());
    let two = CBig::real(BfloatWrapper::from_i64(2, wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let pi = BfloatWrapper::pi(wp);
    let two_pi_k = pi.mul(&BfloatWrapper::from_i64(2 * (k as i64), wp));

    let z_f64 = C64::new(zr.to_f64(), zi.to_f64());
    let mut w = if z_f64.is_finite() && z_f64.abs() < 1e150 && z_f64.abs() > 1e-150 {
        // Use high-quality f64 guess when in range
        if let Some(g) = lambert_w_c64(k, z_f64) {
            CBig::new(
                BfloatWrapper::from_f64(g.re, wp)?,
                BfloatWrapper::from_f64(g.im, wp)?,
            )
        } else {
            let l1 = zc.ln()?;
            let l1k = CBig::new(l1.re, l1.im.add(&two_pi_k));
            let l2 = l1k.ln()?;
            l1k.sub(&l2)
        }
    } else {
        // Asymptotic expansion for huge |z| (e.g. 1.0b1000)
        let l1 = zc.ln()?;
        let l1k = CBig::new(l1.re, l1.im.add(&two_pi_k));
        let l2 = l1k.ln()?;
        l1k.sub(&l2).add(&l2.div(&l1k)?)
    };

    // High-precision Halley iteration
    let tol_exp = -((prec as i32) + 8);
    let tol = BfloatWrapper::parse(&format!("1e{tol_exp}"), wp)?;

    for _ in 0..80 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let ew = w.exp()?;
        let wew = w.mul(&ew);
        let f = wew.sub(&zc);
        let wp1 = w.add(&one);
        if wp1.abs()?.value < tol.value {
            break;
        }
        let wp2 = w.add(&two);
        let corr = wp2.mul(&f).div(&two.mul(&wp1))?;
        let denom = ew.mul(&wp1).sub(&corr);
        let step = f.div(&denom)?;
        w = w.sub(&step);
        let w_scale = w.abs()?.add(&one.re);
        if step.abs()?.value < tol.mul(&w_scale).value {
            break;
        }
    }
    Ok(CBig::new(w.re.with_prec(prec), w.im.with_prec(prec)))
}
