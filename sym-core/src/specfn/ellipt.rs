//! Elliptic Integrals and Jacobi Elliptic Functions.
//!
//! Citations:
//! - Maxima 5.50: `src/ellipt.lisp` (4,560 LOC).
//! - Carlson, B. C. (1995): "Numerical computation of real or complex elliptic integrals".
//! - Abramowitz & Stegun: Handbook of Mathematical Functions, Ch. 16 & 17.

use crate::complex::numeric::C64;
use crate::diff::differentiate;
use crate::expr::Expr;
use crate::specfn::SpecialFnKind;

// =========================================================================
// Carlson symmetric forms R_F, R_D, R_J (real & complex f64)
// =========================================================================

pub fn carlson_rf_c64(mut x: C64, mut y: C64, mut z: C64) -> Option<C64> {
    let third = C64::real(1.0 / 3.0);
    for _ in 0..80 {
        let sx = x.sqrt();
        let sy = y.sqrt();
        let sz = z.sqrt();
        let lam = sx * (sy + sz) + sy * sz;
        x = (x + lam) * C64::real(0.25);
        y = (y + lam) * C64::real(0.25);
        z = (z + lam) * C64::real(0.25);
        let ave = (x + y + z) * third;
        if ave.is_zero() {
            return None;
        }
        let dx = (ave - x).div_opt(ave)?;
        let dy = (ave - y).div_opt(ave)?;
        let dz = (ave - z).div_opt(ave)?;
        let max_d = dx.abs().max(dy.abs()).max(dz.abs());
        if max_d < 1e-4 {
            let e2 = dx * dy - dz * dz;
            let e3 = dx * dy * dz;
            let poly = C64::ONE - e2 * C64::real(0.1)
                + e3 * C64::real(1.0 / 14.0)
                + e2 * e2 * C64::real(1.0 / 24.0)
                - e2 * e3 * C64::real(3.0 / 44.0);
            let res = poly.div_opt(ave.sqrt())?;
            return if res.is_finite() { Some(res) } else { None };
        }
    }
    None
}

pub fn carlson_rd_c64(mut x: C64, mut y: C64, mut z: C64) -> Option<C64> {
    let mut sum = C64::ZERO;
    let mut fac = C64::ONE;
    for _ in 0..80 {
        let sx = x.sqrt();
        let sy = y.sqrt();
        let sz = z.sqrt();
        let lam = sx * (sy + sz) + sy * sz;
        sum = sum + fac.div_opt(sz * (z + lam))?;
        fac = fac * C64::real(0.25);
        x = (x + lam) * C64::real(0.25);
        y = (y + lam) * C64::real(0.25);
        z = (z + lam) * C64::real(0.25);
        let ave = (x + y + z * C64::real(3.0)) * C64::real(0.2);
        if ave.is_zero() {
            return None;
        }
        let dx = (ave - x).div_opt(ave)?;
        let dy = (ave - y).div_opt(ave)?;
        let dz = (ave - z).div_opt(ave)?;
        let max_d = dx.abs().max(dy.abs()).max(dz.abs());
        if max_d < 1e-4 {
            let ea = dx * dy;
            let eb = dz * dz;
            let ec = ea - eb;
            let ed = ea - eb * C64::real(6.0);
            let ee = ed + ec + ec;
            let poly = C64::ONE
                + ed * (C64::real(-3.0 / 14.0) + dz * C64::real(9.0 / 88.0)
                    - dz * ee * C64::real(9.0 / 52.0))
                + dz * (ee * C64::real(1.0 / 6.0)
                    + dz * (ec * C64::real(-9.0 / 22.0) + dz * ea * C64::real(3.0 / 26.0)));
            let res = sum * C64::real(3.0) + fac * poly.div_opt(ave * ave.sqrt())?;
            return if res.is_finite() { Some(res) } else { None };
        }
    }
    None
}

pub fn carlson_rc_c64(x: C64, y: C64) -> Option<C64> {
    if y.is_zero() {
        return None;
    }
    // Cauchy principal value for real x >= 0 and negative real y (Carlson 1995 eq. 2.13 / DLMF 19.25.18)
    if y.im == 0.0 && y.re < 0.0 && x.im == 0.0 && x.re >= 0.0 {
        let diff = x - y;
        let w = (x.div_opt(diff)?).sqrt();
        return Some(w * carlson_rf_c64(diff, -y, -y)?);
    }
    carlson_rf_c64(x, y, y)
}

pub fn carlson_rj_c64(mut x: C64, mut y: C64, mut z: C64, mut p: C64) -> Option<C64> {
    let mut sum = C64::ZERO;
    let mut fac = C64::ONE;
    for _ in 0..80 {
        let sx = x.sqrt();
        let sy = y.sqrt();
        let sz = z.sqrt();
        let lam = sx * (sy + sz) + sy * sz;
        let alpha = p * (sx + sy + sz) + sx * sy * sz;
        let alpha2 = alpha * alpha;
        let beta = p * (p + lam) * (p + lam);
        sum = sum + fac * carlson_rc_c64(alpha2, beta)?;
        fac = fac * C64::real(0.25);
        x = (x + lam) * C64::real(0.25);
        y = (y + lam) * C64::real(0.25);
        z = (z + lam) * C64::real(0.25);
        p = (p + lam) * C64::real(0.25);
        let ave = (x + y + z + p * C64::real(2.0)) * C64::real(0.2);
        if ave.is_zero() {
            return None;
        }
        let dx = (ave - x).div_opt(ave)?;
        let dy = (ave - y).div_opt(ave)?;
        let dz = (ave - z).div_opt(ave)?;
        let dp = (ave - p).div_opt(ave)?;
        let max_d = dx.abs().max(dy.abs()).max(dz.abs()).max(dp.abs());
        if max_d < 1e-4 {
            let ea = dx * (dy + dz) + dy * dz;
            let eb = dx * dy * dz;
            let ec = dp * dp;
            let ed = ea - ec * C64::real(3.0);
            let ee = eb + dp * C64::real(2.0) * (ea - ec);
            let poly = C64::ONE
                + ed * (C64::real(-3.0 / 14.0) + ed * C64::real(9.0 / 88.0)
                    - ee * C64::real(9.0 / 52.0))
                + eb * C64::real(1.0 / 6.0)
                + dp * (ed * C64::real(-3.0 / 22.0) + dp * C64::real(3.0 / 26.0));
            let res = sum * C64::real(3.0) + fac * poly.div_opt(ave * ave.sqrt())?;
            return if res.is_finite() { Some(res) } else { None };
        }
    }
    None
}

// =========================================================================
// Elliptic integrals (complex f64)
// =========================================================================

pub fn elliptic_kc_c64(m: C64) -> Option<C64> {
    if (m - C64::ONE).abs() < 1e-15 {
        return None;
    }
    if m.is_zero() {
        return Some(C64::real(std::f64::consts::FRAC_PI_2));
    }
    carlson_rf_c64(C64::ZERO, C64::ONE - m, C64::ONE)
}

pub fn elliptic_ec_c64(m: C64) -> Option<C64> {
    if (m - C64::ONE).abs() < 1e-15 {
        return Some(C64::ONE);
    }
    if m.is_zero() {
        return Some(C64::real(std::f64::consts::FRAC_PI_2));
    }
    let rf = carlson_rf_c64(C64::ZERO, C64::ONE - m, C64::ONE)?;
    let rd = carlson_rd_c64(C64::ZERO, C64::ONE - m, C64::ONE)?;
    let res = rf - m * rd * C64::real(1.0 / 3.0);
    if res.is_finite() { Some(res) } else { None }
}

pub fn elliptic_f_c64(phi: C64, m: C64) -> Option<C64> {
    if phi.is_zero() {
        return Some(C64::ZERO);
    }
    if m.is_zero() {
        return Some(phi);
    }
    // Periodicity reduction for real phi: F(phi + k*pi, m) = F(phi, m) + 2*k*K(m)
    if phi.im == 0.0 && (phi.re.abs() > std::f64::consts::FRAC_PI_2) {
        let k = (phi.re / std::f64::consts::PI).round();
        let rem = phi.re - k * std::f64::consts::PI;
        let base = elliptic_f_c64(C64::real(rem), m)?;
        let kc = elliptic_kc_c64(m)?;
        return Some(base + kc * C64::real(2.0 * k));
    }
    let s = phi.sin();
    let c = phi.cos();
    let rf = carlson_rf_c64(c * c, C64::ONE - m * s * s, C64::ONE)?;
    Some(s * rf)
}

pub fn elliptic_e_c64(phi: C64, m: C64) -> Option<C64> {
    if phi.is_zero() {
        return Some(C64::ZERO);
    }
    if m.is_zero() {
        return Some(phi);
    }
    if phi.im == 0.0 && (phi.re.abs() > std::f64::consts::FRAC_PI_2) {
        let k = (phi.re / std::f64::consts::PI).round();
        let rem = phi.re - k * std::f64::consts::PI;
        let base = elliptic_e_c64(C64::real(rem), m)?;
        let ec = elliptic_ec_c64(m)?;
        return Some(base + ec * C64::real(2.0 * k));
    }
    let s = phi.sin();
    let c = phi.cos();
    let s2 = s * s;
    let rf = carlson_rf_c64(c * c, C64::ONE - m * s2, C64::ONE)?;
    let rd = carlson_rd_c64(c * c, C64::ONE - m * s2, C64::ONE)?;
    Some(s * rf - m * s * s2 * rd * C64::real(1.0 / 3.0))
}

pub fn elliptic_pi_c64(n: C64, phi: C64, m: C64) -> Option<C64> {
    if phi.is_zero() {
        return Some(C64::ZERO);
    }
    if n.is_zero() {
        return elliptic_f_c64(phi, m);
    }
    let s = phi.sin();
    let c = phi.cos();
    let s2 = s * s;
    let rf = carlson_rf_c64(c * c, C64::ONE - m * s2, C64::ONE)?;
    let rj = carlson_rj_c64(c * c, C64::ONE - m * s2, C64::ONE, C64::ONE - n * s2)?;
    Some(s * rf + n * s * s2 * rj * C64::real(1.0 / 3.0))
}

// =========================================================================
// Jacobi elliptic functions via AGM (real & complex f64)
// =========================================================================

/// Compute `(sn(u, m), cn(u, m), dn(u, m))` for real or complex `u, m`.
pub fn jacobi_sncndn_c64(u: C64, m: C64) -> Option<(C64, C64, C64)> {
    if !u.is_finite() || !m.is_finite() {
        return None;
    }
    if u.is_zero() {
        return Some((C64::ZERO, C64::ONE, C64::ONE));
    }
    if m.is_zero() {
        return Some((u.sin(), u.cos(), C64::ONE));
    }
    if (m - C64::ONE).abs() < 1e-15 {
        let th = u.tanh()?;
        let sech = u.cosh().inv()?;
        return Some((th, sech, sech));
    }
    // Real m in (0, 1) and real u: exact AGM algorithm (Abramowitz & Stegun 16.4)
    if m.im == 0.0 && m.re > 0.0 && m.re < 1.0 {
        if u.im == 0.0 {
            return jacobi_sncndn_real(u.re, m.re);
        }
        // Complex u = x + i*y via Jacobi addition formula (A&S 16.21.2)
        let (snx, cnx, dnx) = jacobi_sncndn_real(u.re, m.re)?;
        let (sny, cny, dny) = jacobi_sncndn_real(u.im, 1.0 - m.re)?;
        let denom = cny * cny + C64::real(m.re) * snx * snx * sny * sny;
        let sn = (snx * dny + C64::I * cnx * dnx * sny * cny).div_opt(denom)?;
        let cn = (cnx * cny - C64::I * snx * dnx * sny * dny).div_opt(denom)?;
        let dn = (dnx * cny * dny - C64::I * C64::real(m.re) * snx * cnx * sny).div_opt(denom)?;
        return Some((sn, cn, dn));
    }
    // General complex m: use reciprocal parameter transformation if |m| > 1
    if m.im == 0.0 && m.re > 1.0 {
        let k = m.re.sqrt();
        let (sn1, cn1, dn1) = jacobi_sncndn_real(k * u.re, 1.0 / m.re)?;
        if u.im == 0.0 {
            return Some((sn1.div_opt(C64::real(k))?, dn1, cn1));
        }
    }
    // Negative real m: m' = -m / (1 - m)
    if m.im == 0.0 && m.re < 0.0 {
        let mu = 1.0 - m.re;
        let smu = mu.sqrt();
        let m1 = -m.re / mu;
        let (sn1, cn1, dn1) = jacobi_sncndn_c64(u * C64::real(smu), C64::real(m1))?;
        let sn = sn1.div_opt(dn1 * C64::real(smu))?;
        let cn = cn1.div_opt(dn1)?;
        let dn = dn1.inv()?;
        return Some((sn, cn, dn));
    }
    // Fallback Taylor series for small complex |u|
    if u.abs() < 1.0 {
        let u2 = u * u;
        let u4 = u2 * u2;
        let u6 = u4 * u2;
        let m2 = m * m;
        let sn = u
            * (C64::ONE - (C64::ONE + m) * u2 * C64::real(1.0 / 6.0)
                + (C64::ONE + m * C64::real(14.0) + m2) * u4 * C64::real(1.0 / 120.0)
                - (C64::ONE + m * C64::real(135.0) + m2 * C64::real(135.0) + m2 * m)
                    * u6
                    * C64::real(1.0 / 5040.0));
        let cn = C64::ONE - u2 * C64::real(0.5)
            + (C64::ONE + m * C64::real(4.0)) * u4 * C64::real(1.0 / 24.0)
            - (C64::ONE + m * C64::real(44.0) + m2 * C64::real(16.0)) * u6 * C64::real(1.0 / 720.0);
        let dn = C64::ONE - m * u2 * C64::real(0.5)
            + m * (C64::real(4.0) + m) * u4 * C64::real(1.0 / 24.0)
            - m * (C64::real(16.0) + m * C64::real(44.0) + m2) * u6 * C64::real(1.0 / 720.0);
        return Some((sn, cn, dn));
    }
    None
}

fn jacobi_sncndn_real(u: f64, m: f64) -> Option<(C64, C64, C64)> {
    const NMAX: usize = 32;
    let mut a = [0.0_f64; NMAX];
    let mut c = [0.0_f64; NMAX];
    a[0] = 1.0;
    let mut b = (1.0 - m).sqrt();
    c[0] = m.sqrt();
    let mut n = 0usize;
    while c[n].abs() > 1e-16 && n + 1 < NMAX {
        let an = 0.5 * (a[n] + b);
        let bn = (a[n] * b).sqrt();
        c[n + 1] = 0.5 * (a[n] - b);
        a[n + 1] = an;
        b = bn;
        n += 1;
    }
    let mut phi = (1u64 << n) as f64 * a[n] * u;
    for k in (1..=n).rev() {
        let ratio = (c[k] * phi.sin() / a[k]).clamp(-1.0, 1.0);
        phi = 0.5 * (phi + ratio.asin());
    }
    let sn = phi.sin();
    let cn = phi.cos();
    let dn = (1.0 - m * sn * sn).max(0.0).sqrt();
    Some((C64::real(sn), C64::real(cn), C64::real(dn)))
}

pub fn inverse_jacobi_sn_c64(u: C64, m: C64) -> Option<C64> {
    if u.is_zero() {
        return Some(C64::ZERO);
    }
    elliptic_f_c64(u.asin()?, m)
}

pub fn inverse_jacobi_cn_c64(u: C64, m: C64) -> Option<C64> {
    if (u - C64::ONE).abs() < 1e-15 {
        return Some(C64::ZERO);
    }
    elliptic_f_c64(u.acos()?, m)
}

pub fn inverse_jacobi_dn_c64(u: C64, m: C64) -> Option<C64> {
    if (u - C64::ONE).abs() < 1e-15 {
        return Some(C64::ZERO);
    }
    let s = ((C64::ONE - u * u).div_opt(m)?).sqrt();
    elliptic_f_c64(s.asin()?, m)
}

pub fn inverse_jacobi_ns_c64(u: C64, m: C64) -> Option<C64> {
    inverse_jacobi_sn_c64(u.inv()?, m)
}

pub fn inverse_jacobi_nc_c64(u: C64, m: C64) -> Option<C64> {
    inverse_jacobi_cn_c64(u.inv()?, m)
}

pub fn inverse_jacobi_nd_c64(u: C64, m: C64) -> Option<C64> {
    inverse_jacobi_dn_c64(u.inv()?, m)
}

pub fn inverse_jacobi_sc_c64(u: C64, m: C64) -> Option<C64> {
    if u.is_zero() {
        return Some(C64::ZERO);
    }
    let u2 = u * u;
    let rf = carlson_rf_c64(C64::ONE, C64::ONE + u2, C64::ONE + (C64::ONE - m) * u2)?;
    let res = u * rf;
    if res.is_finite() { Some(res) } else { None }
}

pub fn inverse_jacobi_sd_c64(u: C64, m: C64) -> Option<C64> {
    if u.is_zero() {
        return Some(C64::ZERO);
    }
    let u2 = u * u;
    let rf = carlson_rf_c64(C64::ONE, C64::ONE + m * u2, C64::ONE - (C64::ONE - m) * u2)?;
    let res = u * rf;
    if res.is_finite() { Some(res) } else { None }
}

pub fn inverse_jacobi_cs_c64(u: C64, m: C64) -> Option<C64> {
    inverse_jacobi_sc_c64(u.inv()?, m)
}

pub fn inverse_jacobi_ds_c64(u: C64, m: C64) -> Option<C64> {
    inverse_jacobi_sd_c64(u.inv()?, m)
}

pub fn inverse_jacobi_cd_c64(u: C64, m: C64) -> Option<C64> {
    if (u - C64::ONE).abs() < 1e-15 {
        return Some(C64::ZERO);
    }
    let kc = elliptic_kc_c64(m)?;
    let sn_inv = inverse_jacobi_sn_c64(u, m)?;
    let res = kc - sn_inv;
    if res.is_finite() { Some(res) } else { None }
}

pub fn inverse_jacobi_dc_c64(u: C64, m: C64) -> Option<C64> {
    inverse_jacobi_cd_c64(u.inv()?, m)
}

pub fn elliptic_eu_c64(u: C64, m: C64) -> Option<C64> {
    if u.is_zero() {
        return Some(C64::ZERO);
    }
    if m.is_zero() {
        return Some(u);
    }
    if (m - C64::ONE).abs() < 1e-15 {
        return u.tanh();
    }
    if u.im == 0.0 && m.im == 0.0 && m.re > 0.0 && m.re < 1.0 {
        let kc = elliptic_kc_c64(m)?;
        let ec = elliptic_ec_c64(m)?;
        if u.re.abs() > kc.re {
            let period = 2.0 * kc.re;
            let k = (u.re / period).round();
            let rem = u.re - k * period;
            let base = elliptic_eu_c64(C64::real(rem), m)?;
            return Some(base + ec * C64::real(2.0 * k));
        }
    }
    let (sn, cn, dn) = jacobi_sncndn_c64(u, m)?;
    let rd = carlson_rd_c64(cn * cn, dn * dn, C64::ONE)?;
    let res = u - m * sn * sn * sn * rd * C64::real(1.0 / 3.0);
    if res.is_finite() { Some(res) } else { None }
}

pub fn carlson_rc_eval(x: &Expr, y: &Expr) -> Option<Expr> {
    if x == y && !x.is_zero() {
        return Some(Expr::div(Expr::int(1), Expr::sqrt(x.clone())));
    }
    if x.is_zero() && !y.is_zero() {
        // R_C(0, y) = pi / (2 * sqrt(y))
        return Some(Expr::div(
            Expr::pi(),
            Expr::mul(Expr::int(2), Expr::sqrt(y.clone())),
        ));
    }
    // R_C(((1+u)/2)^2, u) = log(u) / (u - 1)
    if let Expr::Pow(base, exp) = x
        && matches!(exp.as_ref(), Expr::Const(r) if *r == crate::rational::BigRational::from_integer(2.into()))
    {
        let expected =
            crate::simp::simp(&Expr::div(Expr::add(Expr::int(1), y.clone()), Expr::int(2)));
        if crate::simp::simp(&Expr::sub(base.as_ref().clone(), expected)).is_zero() && !y.is_one() {
            return Some(Expr::div(
                Expr::ln(y.clone()),
                Expr::sub(y.clone(), Expr::int(1)),
            ));
        }
    }
    // Exact positive rationals x, y:
    if let (Expr::Const(rx), Expr::Const(ry)) = (x, y) {
        use num_traits::Signed;
        if rx.is_positive() && ry.is_positive() {
            if rx > ry {
                // R_C(x, y) = log((sqrt(x) + sqrt(x - y)) / sqrt(y)) / sqrt(x - y)
                let diff = Expr::constant(rx - ry);
                let sd = Expr::sqrt(diff);
                let sx = Expr::sqrt(x.clone());
                let sy = Expr::sqrt(y.clone());
                return Some(Expr::div(
                    Expr::ln(Expr::div(Expr::add(sx, sd.clone()), sy)),
                    sd,
                ));
            } else if ry > rx {
                // R_C(x, y) = acos(sqrt(x / y)) / sqrt(y - x)
                let diff = Expr::constant(ry - rx);
                return Some(Expr::div(
                    Expr::acos(Expr::sqrt(Expr::constant(rx / ry))),
                    Expr::sqrt(diff),
                ));
            }
        }
        // Negative real y, positive real x: R_C(x, -a) = log((sqrt(x+a)+sqrt(x))/sqrt(a)) / sqrt(x+a)
        if rx.is_positive() && ry.is_negative() {
            let a = -ry;
            let sum = rx + &a;
            let ratio = rx / &sum;
            let s_ratio = Expr::sqrt(Expr::constant(ratio));
            let inner = carlson_rc_eval(&Expr::constant(sum), &Expr::constant(a))?;
            return Some(Expr::mul(s_ratio, inner));
        }
    }
    None
}

pub fn carlson_rf_eval(x: &Expr, y: &Expr, z: &Expr) -> Option<Expr> {
    if x == y && y == z && !x.is_zero() {
        return Some(Expr::div(Expr::int(1), Expr::sqrt(x.clone())));
    }
    None
}

pub fn carlson_rd_eval(x: &Expr, y: &Expr, z: &Expr) -> Option<Expr> {
    if x == y && y == z && !x.is_zero() {
        return Some(Expr::pow(
            x.clone(),
            Expr::constant(crate::rational::BigRational::new((-3).into(), 2.into())),
        ));
    }
    None
}

pub fn carlson_rj_eval(x: &Expr, y: &Expr, z: &Expr, p: &Expr) -> Option<Expr> {
    if x == y && y == z && z == p && !x.is_zero() {
        return Some(Expr::pow(
            x.clone(),
            Expr::constant(crate::rational::BigRational::new((-3).into(), 2.into())),
        ));
    }
    None
}

pub fn elliptic_eu_eval(u: &Expr, m: &Expr) -> Option<Expr> {
    if u.is_zero() {
        return Some(Expr::int(0));
    }
    if m.is_zero() {
        return Some(u.clone());
    }
    if m.is_one() {
        return Some(Expr::tanh(u.clone()));
    }
    None
}

pub fn inverse_jacobi_eval(kind: SpecialFnKind, u: &Expr, m: &Expr) -> Option<Expr> {
    match kind {
        SpecialFnKind::InverseJacobiSn => {
            if u.is_zero() {
                return Some(Expr::int(0));
            }
            if u.is_one() {
                return Some(Expr::special_fn(SpecialFnKind::EllipticKc, vec![m.clone()]));
            }
            if m.is_zero() {
                return Some(Expr::asin(u.clone()));
            }
            if m.is_one() {
                return Some(Expr::Call("atanh".to_string(), vec![u.clone()]));
            }
        }
        SpecialFnKind::InverseJacobiCn => {
            if u.is_one() {
                return Some(Expr::int(0));
            }
            if u.is_zero() {
                return Some(Expr::special_fn(SpecialFnKind::EllipticKc, vec![m.clone()]));
            }
            if m.is_zero() {
                return Some(Expr::acos(u.clone()));
            }
            if m.is_one() {
                return Some(Expr::Call("asech".to_string(), vec![u.clone()]));
            }
        }
        SpecialFnKind::InverseJacobiDn if u.is_one() => {
            return Some(Expr::int(0));
        }
        SpecialFnKind::InverseJacobiSc | SpecialFnKind::InverseJacobiSd if u.is_zero() => {
            return Some(Expr::int(0));
        }
        SpecialFnKind::InverseJacobiNs
        | SpecialFnKind::InverseJacobiNc
        | SpecialFnKind::InverseJacobiNd
        | SpecialFnKind::InverseJacobiCd
        | SpecialFnKind::InverseJacobiDc
            if u.is_one() =>
        {
            return Some(Expr::int(0));
        }
        SpecialFnKind::InverseJacobiSc if m.is_zero() => {
            return Some(Expr::atan(u.clone()));
        }
        SpecialFnKind::InverseJacobiSd if m.is_zero() => {
            return Some(Expr::asin(u.clone()));
        }
        _ => {}
    }
    None
}

// =========================================================================
// Exact symbolic reductions
// =========================================================================

pub fn elliptic_kc_eval(m: &Expr) -> Option<Expr> {
    if m.is_zero() {
        return Some(Expr::div(Expr::pi(), Expr::int(2)));
    }
    None
}

pub fn elliptic_ec_eval(m: &Expr) -> Option<Expr> {
    if m.is_zero() {
        return Some(Expr::div(Expr::pi(), Expr::int(2)));
    }
    if m.is_one() {
        return Some(Expr::int(1));
    }
    None
}

pub fn elliptic_f_eval(phi: &Expr, m: &Expr) -> Option<Expr> {
    if phi.is_zero() {
        return Some(Expr::int(0));
    }
    if m.is_zero() {
        return Some(phi.clone());
    }
    if *phi == Expr::div(Expr::pi(), Expr::int(2))
        || *phi
            == Expr::mul(
                Expr::constant(crate::rational::BigRational::new(1.into(), 2.into())),
                Expr::pi(),
            )
    {
        return Some(Expr::special_fn(SpecialFnKind::EllipticKc, vec![m.clone()]));
    }
    if m.is_one() {
        // F(phi, 1) = ln(sec(phi) + tan(phi))
        return Some(Expr::ln(Expr::add(
            Expr::div(Expr::int(1), Expr::cos(phi.clone())),
            Expr::tan(phi.clone()),
        )));
    }
    None
}

pub fn elliptic_e_eval(phi: &Expr, m: &Expr) -> Option<Expr> {
    if phi.is_zero() {
        return Some(Expr::int(0));
    }
    if m.is_zero() {
        return Some(phi.clone());
    }
    if m.is_one() {
        return Some(Expr::sin(phi.clone()));
    }
    if *phi == Expr::div(Expr::pi(), Expr::int(2))
        || *phi
            == Expr::mul(
                Expr::constant(crate::rational::BigRational::new(1.into(), 2.into())),
                Expr::pi(),
            )
    {
        return Some(Expr::special_fn(SpecialFnKind::EllipticEc, vec![m.clone()]));
    }
    None
}

pub fn jacobi_eval(kind: SpecialFnKind, u: &Expr, m: &Expr) -> Option<Expr> {
    if u.is_zero() {
        return match kind {
            SpecialFnKind::JacobiSn
            | SpecialFnKind::JacobiSc
            | SpecialFnKind::JacobiSd
            | SpecialFnKind::JacobiAm => Some(Expr::int(0)),
            SpecialFnKind::JacobiCn
            | SpecialFnKind::JacobiDn
            | SpecialFnKind::JacobiNc
            | SpecialFnKind::JacobiNd
            | SpecialFnKind::JacobiCd
            | SpecialFnKind::JacobiDc => Some(Expr::int(1)),
            _ => None,
        };
    }
    if m.is_zero() {
        return match kind {
            SpecialFnKind::JacobiSn => Some(Expr::sin(u.clone())),
            SpecialFnKind::JacobiCn | SpecialFnKind::JacobiCd => Some(Expr::cos(u.clone())),
            SpecialFnKind::JacobiDn | SpecialFnKind::JacobiNd => Some(Expr::int(1)),
            SpecialFnKind::JacobiSc => Some(Expr::tan(u.clone())),
            SpecialFnKind::JacobiSd => Some(Expr::sin(u.clone())),
            SpecialFnKind::JacobiNs | SpecialFnKind::JacobiDs => {
                Some(Expr::div(Expr::int(1), Expr::sin(u.clone())))
            }
            SpecialFnKind::JacobiNc | SpecialFnKind::JacobiDc => {
                Some(Expr::div(Expr::int(1), Expr::cos(u.clone())))
            }
            SpecialFnKind::JacobiCs => Some(Expr::div(Expr::cos(u.clone()), Expr::sin(u.clone()))),
            SpecialFnKind::JacobiAm => Some(u.clone()),
            _ => None,
        };
    }
    if m.is_one() {
        return match kind {
            SpecialFnKind::JacobiSn | SpecialFnKind::JacobiCd => Some(Expr::tanh(u.clone())),
            SpecialFnKind::JacobiCn | SpecialFnKind::JacobiDn => {
                Some(Expr::div(Expr::int(1), Expr::cosh(u.clone())))
            }
            SpecialFnKind::JacobiSc | SpecialFnKind::JacobiSd => Some(Expr::sinh(u.clone())),
            SpecialFnKind::JacobiNc | SpecialFnKind::JacobiNd => Some(Expr::cosh(u.clone())),
            SpecialFnKind::JacobiNs | SpecialFnKind::JacobiDc => {
                Some(Expr::div(Expr::cosh(u.clone()), Expr::sinh(u.clone())))
            }
            SpecialFnKind::JacobiCs | SpecialFnKind::JacobiDs => {
                Some(Expr::div(Expr::int(1), Expr::sinh(u.clone())))
            }
            _ => None,
        };
    }
    None
}

// =========================================================================
// Symbolic derivatives (matching Maxima `src/ellipt.lisp` exactly!)
// =========================================================================

fn sp(k: SpecialFnKind, args: Vec<Expr>) -> Expr {
    Expr::special_fn(k, args)
}

fn half() -> Expr {
    Expr::constant(crate::rational::BigRational::new(1.into(), 2.into()))
}

fn u_minus_e_over_1mm(u: &Expr, m: &Expr) -> Expr {
    let sn = sp(SpecialFnKind::JacobiSn, vec![u.clone(), m.clone()]);
    let e_term = sp(SpecialFnKind::EllipticE, vec![Expr::asin(sn), m.clone()]);
    Expr::sub(
        u.clone(),
        Expr::div(e_term, Expr::sub(Expr::int(1), m.clone())),
    )
}

pub fn diff_jacobi_sn(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (u, m) = (&args[0], &args[1]);
    let du = differentiate(u, var);
    let dm = differentiate(m, var);
    let sn = sp(SpecialFnKind::JacobiSn, vec![u.clone(), m.clone()]);
    let cn = sp(SpecialFnKind::JacobiCn, vec![u.clone(), m.clone()]);
    let dn = sp(SpecialFnKind::JacobiDn, vec![u.clone(), m.clone()]);
    let mut acc = Expr::int(0);
    if !du.is_zero() {
        let part_u = Expr::mul(cn.clone(), dn.clone());
        acc = Expr::add(
            acc,
            if du.is_one() {
                part_u
            } else {
                Expr::mul(part_u, du)
            },
        );
    }
    if !dm.is_zero() {
        let t1 = Expr::div(
            Expr::mul(
                Expr::mul(half(), u_minus_e_over_1mm(u, m)),
                Expr::mul(cn.clone(), dn),
            ),
            m.clone(),
        );
        let t2 = Expr::div(
            Expr::mul(half(), Expr::mul(Expr::pow(cn, Expr::int(2)), sn)),
            Expr::sub(Expr::int(1), m.clone()),
        );
        let part_m = Expr::add(t1, t2);
        acc = Expr::add(
            acc,
            if dm.is_one() {
                part_m
            } else {
                Expr::mul(part_m, dm)
            },
        );
    }
    acc
}

pub fn diff_jacobi_cn(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (u, m) = (&args[0], &args[1]);
    let du = differentiate(u, var);
    let dm = differentiate(m, var);
    let sn = sp(SpecialFnKind::JacobiSn, vec![u.clone(), m.clone()]);
    let cn = sp(SpecialFnKind::JacobiCn, vec![u.clone(), m.clone()]);
    let dn = sp(SpecialFnKind::JacobiDn, vec![u.clone(), m.clone()]);
    let mut acc = Expr::int(0);
    if !du.is_zero() {
        let part_u = Expr::neg(Expr::mul(dn.clone(), sn.clone()));
        acc = Expr::add(
            acc,
            if du.is_one() {
                part_u
            } else {
                Expr::mul(part_u, du)
            },
        );
    }
    if !dm.is_zero() {
        let t1 = Expr::neg(Expr::div(
            Expr::mul(
                Expr::mul(half(), u_minus_e_over_1mm(u, m)),
                Expr::mul(dn, sn.clone()),
            ),
            m.clone(),
        ));
        let t2 = Expr::neg(Expr::div(
            Expr::mul(half(), Expr::mul(cn, Expr::pow(sn, Expr::int(2)))),
            Expr::sub(Expr::int(1), m.clone()),
        ));
        let part_m = Expr::add(t1, t2);
        acc = Expr::add(
            acc,
            if dm.is_one() {
                part_m
            } else {
                Expr::mul(part_m, dm)
            },
        );
    }
    acc
}

pub fn diff_jacobi_dn(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (u, m) = (&args[0], &args[1]);
    let du = differentiate(u, var);
    let dm = differentiate(m, var);
    let sn = sp(SpecialFnKind::JacobiSn, vec![u.clone(), m.clone()]);
    let cn = sp(SpecialFnKind::JacobiCn, vec![u.clone(), m.clone()]);
    let dn = sp(SpecialFnKind::JacobiDn, vec![u.clone(), m.clone()]);
    let mut acc = Expr::int(0);
    if !du.is_zero() {
        let part_u = Expr::neg(Expr::mul(m.clone(), Expr::mul(cn.clone(), sn.clone())));
        acc = Expr::add(
            acc,
            if du.is_one() {
                part_u
            } else {
                Expr::mul(part_u, du)
            },
        );
    }
    if !dm.is_zero() {
        let t1 = Expr::neg(Expr::mul(
            half(),
            Expr::mul(u_minus_e_over_1mm(u, m), Expr::mul(cn, sn.clone())),
        ));
        let t2 = Expr::neg(Expr::div(
            Expr::mul(half(), Expr::mul(dn, Expr::pow(sn, Expr::int(2)))),
            Expr::sub(Expr::int(1), m.clone()),
        ));
        let part_m = Expr::add(t1, t2);
        acc = Expr::add(
            acc,
            if dm.is_one() {
                part_m
            } else {
                Expr::mul(part_m, dm)
            },
        );
    }
    acc
}

pub fn diff_jacobi_ratio(kind: SpecialFnKind, args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (u, m) = (args[0].clone(), args[1].clone());
    let sn = sp(SpecialFnKind::JacobiSn, vec![u.clone(), m.clone()]);
    let cn = sp(SpecialFnKind::JacobiCn, vec![u.clone(), m.clone()]);
    let dn = sp(SpecialFnKind::JacobiDn, vec![u, m]);
    let equiv = match kind {
        SpecialFnKind::JacobiNs => Expr::div(Expr::int(1), sn),
        SpecialFnKind::JacobiNc => Expr::div(Expr::int(1), cn),
        SpecialFnKind::JacobiNd => Expr::div(Expr::int(1), dn),
        SpecialFnKind::JacobiSc => Expr::div(sn, cn),
        SpecialFnKind::JacobiSd => Expr::div(sn, dn),
        SpecialFnKind::JacobiCs => Expr::div(cn, sn),
        SpecialFnKind::JacobiCd => Expr::div(cn, dn),
        SpecialFnKind::JacobiDs => Expr::div(dn, sn),
        SpecialFnKind::JacobiDc => Expr::div(dn, cn),
        _ => return Expr::derivative(sp(kind, args.to_vec()), Expr::var(var)),
    };
    differentiate(&equiv, var)
}

pub fn diff_elliptic_kc(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let m = &args[0];
    let dm = differentiate(m, var);
    if dm.is_zero() {
        return Expr::int(0);
    }
    let ec = sp(SpecialFnKind::EllipticEc, vec![m.clone()]);
    let kc = sp(SpecialFnKind::EllipticKc, vec![m.clone()]);
    let core = Expr::div(
        Expr::sub(ec, Expr::mul(Expr::sub(Expr::int(1), m.clone()), kc)),
        Expr::mul(
            Expr::int(2),
            Expr::mul(m.clone(), Expr::sub(Expr::int(1), m.clone())),
        ),
    );
    if dm.is_one() {
        core
    } else {
        Expr::mul(core, dm)
    }
}

pub fn diff_elliptic_ec(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let m = &args[0];
    let dm = differentiate(m, var);
    if dm.is_zero() {
        return Expr::int(0);
    }
    let ec = sp(SpecialFnKind::EllipticEc, vec![m.clone()]);
    let kc = sp(SpecialFnKind::EllipticKc, vec![m.clone()]);
    let core = Expr::div(Expr::sub(ec, kc), Expr::mul(Expr::int(2), m.clone()));
    if dm.is_one() {
        core
    } else {
        Expr::mul(core, dm)
    }
}

pub fn diff_elliptic_f(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (phi, m) = (&args[0], &args[1]);
    let dphi = differentiate(phi, var);
    let dm = differentiate(m, var);
    let mut acc = Expr::int(0);
    let sq = Expr::sqrt(Expr::sub(
        Expr::int(1),
        Expr::mul(m.clone(), Expr::pow(Expr::sin(phi.clone()), Expr::int(2))),
    ));
    if !dphi.is_zero() {
        let part = Expr::div(Expr::int(1), sq.clone());
        acc = Expr::add(
            acc,
            if dphi.is_one() {
                part
            } else {
                Expr::mul(part, dphi)
            },
        );
    }
    if !dm.is_zero() {
        let one_mm = Expr::sub(Expr::int(1), m.clone());
        let ef = sp(SpecialFnKind::EllipticF, vec![phi.clone(), m.clone()]);
        let ee = sp(SpecialFnKind::EllipticE, vec![phi.clone(), m.clone()]);
        let inner = Expr::div(Expr::sub(ee, Expr::mul(one_mm.clone(), ef)), m.clone());
        let sin_cos = Expr::div(
            Expr::mul(Expr::sin(phi.clone()), Expr::cos(phi.clone())),
            sq,
        );
        let part = Expr::div(Expr::sub(inner, sin_cos), Expr::mul(Expr::int(2), one_mm));
        acc = Expr::add(
            acc,
            if dm.is_one() {
                part
            } else {
                Expr::mul(part, dm)
            },
        );
    }
    acc
}

pub fn diff_elliptic_e(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (phi, m) = (&args[0], &args[1]);
    let dphi = differentiate(phi, var);
    let dm = differentiate(m, var);
    let mut acc = Expr::int(0);
    if !dphi.is_zero() {
        let part = Expr::sqrt(Expr::sub(
            Expr::int(1),
            Expr::mul(m.clone(), Expr::pow(Expr::sin(phi.clone()), Expr::int(2))),
        ));
        acc = Expr::add(
            acc,
            if dphi.is_one() {
                part
            } else {
                Expr::mul(part, dphi)
            },
        );
    }
    if !dm.is_zero() {
        let ef = sp(SpecialFnKind::EllipticF, vec![phi.clone(), m.clone()]);
        let ee = sp(SpecialFnKind::EllipticE, vec![phi.clone(), m.clone()]);
        let part = Expr::div(Expr::sub(ee, ef), Expr::mul(Expr::int(2), m.clone()));
        acc = Expr::add(
            acc,
            if dm.is_one() {
                part
            } else {
                Expr::mul(part, dm)
            },
        );
    }
    acc
}

pub fn diff_inverse_jacobi_sn(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (u, m) = (&args[0], &args[1]);
    let du = differentiate(u, var);
    let dm = differentiate(m, var);
    let one_mu2 = Expr::sub(Expr::int(1), Expr::pow(u.clone(), Expr::int(2)));
    let one_mmu2 = Expr::sub(
        Expr::int(1),
        Expr::mul(m.clone(), Expr::pow(u.clone(), Expr::int(2))),
    );
    let mut acc = Expr::int(0);
    if !du.is_zero() {
        let part = Expr::div(
            Expr::int(1),
            Expr::mul(Expr::sqrt(one_mu2.clone()), Expr::sqrt(one_mmu2.clone())),
        );
        acc = Expr::add(
            acc,
            if du.is_one() {
                part
            } else {
                Expr::mul(part, du)
            },
        );
    }
    if !dm.is_zero() {
        let one_mm = Expr::sub(Expr::int(1), m.clone());
        let asin_u = Expr::asin(u.clone());
        let ef = sp(SpecialFnKind::EllipticF, vec![asin_u.clone(), m.clone()]);
        let ee = sp(SpecialFnKind::EllipticE, vec![asin_u, m.clone()]);
        let term1 = Expr::div(Expr::sub(ee, Expr::mul(one_mm.clone(), ef)), m.clone());
        let term2 = Expr::div(
            Expr::mul(u.clone(), Expr::sqrt(one_mu2)),
            Expr::sqrt(one_mmu2),
        );
        let part = Expr::div(Expr::sub(term1, term2), one_mm);
        acc = Expr::add(
            acc,
            if dm.is_one() {
                part
            } else {
                Expr::mul(part, dm)
            },
        );
    }
    acc
}

pub fn diff_inverse_jacobi_cn(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (u, m) = (&args[0], &args[1]);
    let du = differentiate(u, var);
    let dm = differentiate(m, var);
    let one_mu2 = Expr::sub(Expr::int(1), Expr::pow(u.clone(), Expr::int(2)));
    let one_mm_p_mu2 = Expr::add(
        Expr::sub(Expr::int(1), m.clone()),
        Expr::mul(m.clone(), Expr::pow(u.clone(), Expr::int(2))),
    );
    let mut acc = Expr::int(0);
    if !du.is_zero() {
        let part = Expr::neg(Expr::div(
            Expr::int(1),
            Expr::mul(Expr::sqrt(one_mu2.clone()), Expr::sqrt(one_mm_p_mu2)),
        ));
        acc = Expr::add(
            acc,
            if du.is_one() {
                part
            } else {
                Expr::mul(part, du)
            },
        );
    }
    if !dm.is_zero() {
        let one_mm = Expr::sub(Expr::int(1), m.clone());
        let s = Expr::sqrt(one_mu2.clone());
        let asin_s = Expr::asin(s.clone());
        let ef = sp(SpecialFnKind::EllipticF, vec![asin_s.clone(), m.clone()]);
        let ee = sp(SpecialFnKind::EllipticE, vec![asin_s, m.clone()]);
        let term1 = Expr::div(Expr::sub(ee, Expr::mul(one_mm.clone(), ef)), m.clone());
        let term2 = Expr::div(
            Expr::mul(s, Expr::abs(u.clone())),
            Expr::sqrt(Expr::sub(Expr::int(1), Expr::mul(m.clone(), one_mu2))),
        );
        let part = Expr::div(Expr::sub(term1, term2), one_mm);
        acc = Expr::add(
            acc,
            if dm.is_one() {
                part
            } else {
                Expr::mul(part, dm)
            },
        );
    }
    acc
}

pub fn diff_inverse_jacobi_dn(args: &[Expr], var: &str) -> Expr {
    if args.len() < 2 {
        return Expr::int(0);
    }
    let (u, m) = (&args[0], &args[1]);
    let du = differentiate(u, var);
    let dm = differentiate(m, var);
    let one_mu2 = Expr::sub(Expr::int(1), Expr::pow(u.clone(), Expr::int(2)));
    let u2_m_1mm = Expr::sub(
        Expr::pow(u.clone(), Expr::int(2)),
        Expr::sub(Expr::int(1), m.clone()),
    );
    let mut acc = Expr::int(0);
    if !du.is_zero() {
        let part = Expr::div(
            Expr::int(1),
            Expr::mul(Expr::sqrt(one_mu2), Expr::sqrt(u2_m_1mm)),
        );
        acc = Expr::add(
            acc,
            if du.is_one() {
                part
            } else {
                Expr::mul(part, du)
            },
        );
    }
    if !dm.is_zero() {
        let equiv = sp(
            SpecialFnKind::InverseJacobiSn,
            vec![
                Expr::sqrt(Expr::div(
                    Expr::sub(Expr::int(1), Expr::pow(u.clone(), Expr::int(2))),
                    m.clone(),
                )),
                m.clone(),
            ],
        );
        let d = differentiate(&equiv, var);
        acc = Expr::add(acc, d);
    }
    acc
}

pub fn diff_elliptic_pi(args: &[Expr], var: &str) -> Expr {
    if args.len() < 3 {
        return Expr::int(0);
    }
    let (n, phi, m) = (&args[0], &args[1], &args[2]);
    let dn = differentiate(n, var);
    let dphi = differentiate(phi, var);
    let dm = differentiate(m, var);
    let mut acc = Expr::int(0);
    let sin_phi = Expr::sin(phi.clone());
    let sin2 = Expr::pow(sin_phi, Expr::int(2));
    let sq = Expr::sqrt(Expr::sub(Expr::int(1), Expr::mul(m.clone(), sin2.clone())));
    let one_m_ns2 = Expr::sub(Expr::int(1), Expr::mul(n.clone(), sin2));
    let pi_val = sp(
        SpecialFnKind::EllipticPi,
        vec![n.clone(), phi.clone(), m.clone()],
    );
    let ef = sp(SpecialFnKind::EllipticF, vec![phi.clone(), m.clone()]);
    let ee = sp(SpecialFnKind::EllipticE, vec![phi.clone(), m.clone()]);
    let sin_2phi = Expr::sin(Expr::mul(Expr::int(2), phi.clone()));

    if !dn.is_zero() {
        let t1 = Expr::div(Expr::mul(Expr::sub(m.clone(), n.clone()), ef), n.clone());
        let t2 = Expr::div(
            Expr::mul(
                Expr::sub(Expr::pow(n.clone(), Expr::int(2)), m.clone()),
                pi_val.clone(),
            ),
            n.clone(),
        );
        let t3 = Expr::div(
            Expr::mul(
                Expr::mul(Expr::neg(half()), n.clone()),
                Expr::mul(sq.clone(), sin_2phi.clone()),
            ),
            one_m_ns2.clone(),
        );
        let num = Expr::mul(
            half(),
            Expr::add(Expr::add(Expr::add(t1, t2), t3), ee.clone()),
        );
        let den = Expr::mul(
            Expr::sub(n.clone(), Expr::int(1)),
            Expr::sub(m.clone(), n.clone()),
        );
        let part = Expr::div(num, den);
        acc = Expr::add(
            acc,
            if dn.is_one() {
                part
            } else {
                Expr::mul(part, dn)
            },
        );
    }
    if !dphi.is_zero() {
        let part = Expr::div(Expr::int(1), Expr::mul(sq.clone(), one_m_ns2));
        acc = Expr::add(
            acc,
            if dphi.is_one() {
                part
            } else {
                Expr::mul(part, dphi)
            },
        );
    }
    if !dm.is_zero() {
        let mm1 = Expr::sub(m.clone(), Expr::int(1));
        let t1 = Expr::div(ee, mm1.clone());
        let t2 = Expr::div(
            Expr::mul(Expr::mul(Expr::neg(half()), m.clone()), sin_2phi),
            Expr::mul(mm1, sq),
        );
        let num = Expr::mul(half(), Expr::add(Expr::add(t1, t2), pi_val));
        let part = Expr::div(num, Expr::sub(n.clone(), m.clone()));
        acc = Expr::add(
            acc,
            if dm.is_one() {
                part
            } else {
                Expr::mul(part, dm)
            },
        );
    }
    acc
}

// =========================================================================
// Arbitrary-precision `bfloat` (`CBig`) evaluators for Elliptic/Jacobi
// =========================================================================

#[cfg(feature = "bfloat")]
pub fn jacobi_sncndn_cbig(
    u: &crate::bfloat::BfloatWrapper,
    m: &crate::bfloat::BfloatWrapper,
) -> Result<
    (
        crate::bfloat::BfloatWrapper,
        crate::bfloat::BfloatWrapper,
        crate::bfloat::BfloatWrapper,
    ),
    String,
> {
    use crate::bfloat::BfloatWrapper;
    let prec = u.prec.max(m.prec);
    let wp = prec + 24;
    let uw = u.with_prec(wp);
    let mw = m.with_prec(wp);
    let one = BfloatWrapper::one(wp);
    let two = BfloatWrapper::from_i64(2, wp);
    if uw.is_zero() {
        return Ok((
            BfloatWrapper::zero(prec),
            BfloatWrapper::one(prec),
            BfloatWrapper::one(prec),
        ));
    }
    if mw.is_zero() {
        return Ok((
            uw.sin()?.with_prec(prec),
            uw.cos()?.with_prec(prec),
            BfloatWrapper::one(prec),
        ));
    }
    if mw.is_one() {
        let th = uw.tanh().with_prec(prec);
        let sech = one.div(&uw.cosh())?.with_prec(prec);
        return Ok((th, sech.clone(), sech));
    }
    // AGM for real m in (0, 1)
    if mw.is_pos() && mw.value < one.value {
        let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(4)), wp)?;
        let mut a = vec![one.clone()];
        let mut c = vec![mw.sqrt()?];
        let mut b = one.sub(&mw).sqrt()?;
        let mut n = 0usize;
        while c[n].abs().value > tol.value && n < 40 {
            let an = a[n].add(&b).div(&two)?;
            let bn = a[n].mul(&b).sqrt()?;
            let cn1 = a[n].sub(&b).div(&two)?;
            a.push(an);
            c.push(cn1);
            b = bn;
            n += 1;
        }
        let mut two_pow_n = one.clone();
        for _ in 0..n {
            two_pow_n = two_pow_n.mul(&two);
        }
        let mut phi = two_pow_n.mul(&a[n]).mul(&uw);
        for k in (1..=n).rev() {
            let ratio = c[k].mul(&phi.sin()?).div(&a[k])?;
            phi = phi.add(&ratio.asin()?).div(&two)?;
        }
        let sn = phi.sin()?;
        let cn = phi.cos()?;
        let dn = one.sub(&mw.mul(&sn).mul(&sn)).sqrt()?;
        return Ok((sn.with_prec(prec), cn.with_prec(prec), dn.with_prec(prec)));
    }
    Err("jacobi_sncndn_cbig: m out of (0,1)".into())
}

#[cfg(feature = "bfloat")]
pub fn elliptic_kc_cbig(
    m: &crate::bfloat::BfloatWrapper,
) -> Result<crate::bfloat::BfloatWrapper, String> {
    use crate::bfloat::BfloatWrapper;
    let prec = m.prec;
    let wp = prec + 24;
    let mw = m.with_prec(wp);
    let one = BfloatWrapper::one(wp);
    let two = BfloatWrapper::from_i64(2, wp);
    let pi = BfloatWrapper::pi(wp);
    if mw.is_zero() {
        return Ok(pi.div(&two)?.with_prec(prec));
    }
    // K(m) = pi / (2 * AGM(1, sqrt(1 - m)))
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(4)), wp)?;
    let mut a = one.clone();
    let mut b = one.sub(&mw).sqrt()?;
    for _ in 0..50 {
        let an = a.add(&b).div(&two)?;
        let bn = a.mul(&b).sqrt()?;
        if an.sub(&bn).abs().value < tol.value {
            a = an;
            break;
        }
        a = an;
        b = bn;
    }
    Ok(pi.div(&two.mul(&a))?.with_prec(prec))
}

#[cfg(feature = "bfloat")]
pub fn elliptic_ec_cbig(
    m: &crate::bfloat::BfloatWrapper,
) -> Result<crate::bfloat::BfloatWrapper, String> {
    use crate::bfloat::BfloatWrapper;
    let prec = m.prec;
    let wp = prec + 24;
    let mw = m.with_prec(wp);
    let one = BfloatWrapper::one(wp);
    let two = BfloatWrapper::from_i64(2, wp);
    let pi = BfloatWrapper::pi(wp);
    if mw.is_zero() {
        return Ok(pi.div(&two)?.with_prec(prec));
    }
    if mw.is_one() {
        return Ok(BfloatWrapper::one(prec));
    }
    let tol = BfloatWrapper::parse(&format!("1e-{}", wp.saturating_sub(4)), wp)?;
    let mut a = one.clone();
    let mut b = one.sub(&mw).sqrt()?;
    let mut c_sum = mw.clone();
    let mut pow2 = one.clone();
    for _ in 0..50 {
        let an = a.add(&b).div(&two)?;
        let bn = a.mul(&b).sqrt()?;
        let cn = a.sub(&b).div(&two)?;
        pow2 = pow2.mul(&two);
        c_sum = c_sum.add(&pow2.mul(&cn).mul(&cn));
        a = an;
        b = bn;
        if cn.abs().value < tol.value {
            break;
        }
    }
    let kc = pi.div(&two.mul(&a))?;
    let res = kc.mul(&one.sub(&c_sum.div(&two)?));
    Ok(res.with_prec(prec))
}

// =========================================================================
// Carlson symmetric forms & incomplete elliptic / inverse Jacobi (CBig)
// =========================================================================

#[cfg(feature = "bfloat")]
pub fn carlson_rf_cbig(
    x: &crate::complex::numeric::CBig,
    y: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = x.prec().max(y.prec()).max(z.prec());
    let wp = prec + 24;
    let mut x = CBig::new(x.re.with_prec(wp), x.im.with_prec(wp));
    let mut y = CBig::new(y.re.with_prec(wp), y.im.with_prec(wp));
    let mut z = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let three = CBig::real(BfloatWrapper::from_i64(3, wp));
    let four = CBig::real(BfloatWrapper::from_i64(4, wp));
    let c10 = CBig::real(BfloatWrapper::from_i64(10, wp));
    let c14 = CBig::real(BfloatWrapper::from_i64(14, wp));
    let c24 = CBig::real(BfloatWrapper::from_i64(24, wp));
    let c44 = CBig::real(BfloatWrapper::from_i64(44, wp));
    // Convergence threshold: error is O(max_d^6), so max_d < 10^(-(wp/6 + 2))
    let exp_tol = (wp / 6) + 2;
    let tol = BfloatWrapper::parse(&format!("1e-{exp_tol}"), wp)?;
    for _ in 0..80 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let sx = x.sqrt()?;
        let sy = y.sqrt()?;
        let sz = z.sqrt()?;
        let lam = sx.mul(&sy.add(&sz)).add(&sy.mul(&sz));
        x = x.add(&lam).div(&four)?;
        y = y.add(&lam).div(&four)?;
        z = z.add(&lam).div(&four)?;
        let ave = x.add(&y).add(&z).div(&three)?;
        if ave.is_zero() {
            return Err("carlson_rf_cbig: degenerate zero average".into());
        }
        let dx = ave.sub(&x).div(&ave)?;
        let dy = ave.sub(&y).div(&ave)?;
        let dz = ave.sub(&z).div(&ave)?;
        let max_d = dx.abs()?.value.max(dy.abs()?.value).max(dz.abs()?.value);
        if max_d < tol.value {
            let e2 = dx.mul(&dy).sub(&dz.mul(&dz));
            let e3 = dx.mul(&dy).mul(&dz);
            let poly = one
                .sub(&e2.div(&c10)?)
                .add(&e3.div(&c14)?)
                .add(&e2.mul(&e2).div(&c24)?)
                .sub(&e2.mul(&e3).mul(&three).div(&c44)?);
            let res = poly.div(&ave.sqrt()?)?;
            return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
        }
    }
    Err("carlson_rf_cbig: did not converge".into())
}

#[cfg(feature = "bfloat")]
pub fn carlson_rc_cbig(
    x: &crate::complex::numeric::CBig,
    y: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    if y.is_zero() {
        return Err("carlson_rc: pole at y=0".into());
    }
    // Cauchy principal value for real x >= 0 and negative real y (Carlson 1995 eq. 2.13 / DLMF 19.25.18)
    if y.im.is_zero() && y.re.is_neg() && x.im.is_zero() && !x.re.is_neg() {
        let diff = x.sub(y);
        let w = x.div(&diff)?.sqrt()?;
        let neg_y = y.neg();
        return Ok(w.mul(&carlson_rf_cbig(&diff, &neg_y, &neg_y)?));
    }
    carlson_rf_cbig(x, y, y)
}

#[cfg(feature = "bfloat")]
pub fn carlson_rd_cbig(
    x: &crate::complex::numeric::CBig,
    y: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = x.prec().max(y.prec()).max(z.prec());
    let wp = prec + 24;
    let mut x = CBig::new(x.re.with_prec(wp), x.im.with_prec(wp));
    let mut y = CBig::new(y.re.with_prec(wp), y.im.with_prec(wp));
    let mut z = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let mut sum = CBig::real(BfloatWrapper::zero(wp));
    let mut fac = CBig::real(BfloatWrapper::one(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let two = CBig::real(BfloatWrapper::from_i64(2, wp));
    let three = CBig::real(BfloatWrapper::from_i64(3, wp));
    let four = CBig::real(BfloatWrapper::from_i64(4, wp));
    let five = CBig::real(BfloatWrapper::from_i64(5, wp));
    let six = CBig::real(BfloatWrapper::from_i64(6, wp));
    let c9 = CBig::real(BfloatWrapper::from_i64(9, wp));
    let c14 = CBig::real(BfloatWrapper::from_i64(14, wp));
    let c22 = CBig::real(BfloatWrapper::from_i64(22, wp));
    let c26 = CBig::real(BfloatWrapper::from_i64(26, wp));
    let c52 = CBig::real(BfloatWrapper::from_i64(52, wp));
    let c88 = CBig::real(BfloatWrapper::from_i64(88, wp));
    let exp_tol = (wp / 6) + 2;
    let tol = BfloatWrapper::parse(&format!("1e-{exp_tol}"), wp)?;
    for _ in 0..80 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let sx = x.sqrt()?;
        let sy = y.sqrt()?;
        let sz = z.sqrt()?;
        let lam = sx.mul(&sy.add(&sz)).add(&sy.mul(&sz));
        sum = sum.add(&fac.div(&sz.mul(&z.add(&lam)))?);
        fac = fac.div(&four)?;
        x = x.add(&lam).div(&four)?;
        y = y.add(&lam).div(&four)?;
        z = z.add(&lam).div(&four)?;
        let ave = x.add(&y).add(&z.mul(&three)).div(&five)?;
        if ave.is_zero() {
            return Err("carlson_rd_cbig: degenerate zero average".into());
        }
        let dx = ave.sub(&x).div(&ave)?;
        let dy = ave.sub(&y).div(&ave)?;
        let dz = ave.sub(&z).div(&ave)?;
        let max_d = dx.abs()?.value.max(dy.abs()?.value).max(dz.abs()?.value);
        if max_d < tol.value {
            let ea = dx.mul(&dy);
            let eb = dz.mul(&dz);
            let ec = ea.sub(&eb);
            let ed = ea.sub(&eb.mul(&six));
            let ee = ed.add(&ec.mul(&two));
            let t1 = ed.mul(
                &three
                    .neg()
                    .div(&c14)?
                    .add(&dz.mul(&c9).div(&c88)?)
                    .sub(&dz.mul(&ee).mul(&c9).div(&c52)?),
            );
            let t2 = dz.mul(
                &ee.div(&six)?.add(
                    &dz.mul(
                        &ec.mul(&c9.neg())
                            .div(&c22)?
                            .add(&dz.mul(&ea).mul(&three).div(&c26)?),
                    ),
                ),
            );
            let poly = one.add(&t1).add(&t2);
            let res = sum
                .mul(&three)
                .add(&fac.mul(&poly).div(&ave.mul(&ave.sqrt()?))?);
            return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
        }
    }
    Err("carlson_rd_cbig: did not converge".into())
}

#[cfg(feature = "bfloat")]
pub fn carlson_rj_cbig(
    x: &crate::complex::numeric::CBig,
    y: &crate::complex::numeric::CBig,
    z: &crate::complex::numeric::CBig,
    p: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = x.prec().max(y.prec()).max(z.prec()).max(p.prec());
    let wp = prec + 24;
    let mut x = CBig::new(x.re.with_prec(wp), x.im.with_prec(wp));
    let mut y = CBig::new(y.re.with_prec(wp), y.im.with_prec(wp));
    let mut z = CBig::new(z.re.with_prec(wp), z.im.with_prec(wp));
    let mut p = CBig::new(p.re.with_prec(wp), p.im.with_prec(wp));
    let mut sum = CBig::real(BfloatWrapper::zero(wp));
    let mut fac = CBig::real(BfloatWrapper::one(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let two = CBig::real(BfloatWrapper::from_i64(2, wp));
    let three = CBig::real(BfloatWrapper::from_i64(3, wp));
    let four = CBig::real(BfloatWrapper::from_i64(4, wp));
    let five = CBig::real(BfloatWrapper::from_i64(5, wp));
    let six = CBig::real(BfloatWrapper::from_i64(6, wp));
    let c9 = CBig::real(BfloatWrapper::from_i64(9, wp));
    let c14 = CBig::real(BfloatWrapper::from_i64(14, wp));
    let c22 = CBig::real(BfloatWrapper::from_i64(22, wp));
    let c26 = CBig::real(BfloatWrapper::from_i64(26, wp));
    let c52 = CBig::real(BfloatWrapper::from_i64(52, wp));
    let c88 = CBig::real(BfloatWrapper::from_i64(88, wp));
    let exp_tol = (wp / 6) + 2;
    let tol = BfloatWrapper::parse(&format!("1e-{exp_tol}"), wp)?;
    for _ in 0..80 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".into());
        }
        let sx = x.sqrt()?;
        let sy = y.sqrt()?;
        let sz = z.sqrt()?;
        let lam = sx.mul(&sy.add(&sz)).add(&sy.mul(&sz));
        let alpha = p.mul(&sx.add(&sy).add(&sz)).add(&sx.mul(&sy).mul(&sz));
        let alpha2 = alpha.mul(&alpha);
        let p_lam = p.add(&lam);
        let beta = p.mul(&p_lam).mul(&p_lam);
        sum = sum.add(&fac.mul(&carlson_rc_cbig(&alpha2, &beta)?));
        fac = fac.div(&four)?;
        x = x.add(&lam).div(&four)?;
        y = y.add(&lam).div(&four)?;
        z = z.add(&lam).div(&four)?;
        p = p.add(&lam).div(&four)?;
        let ave = x.add(&y).add(&z).add(&p.mul(&two)).div(&five)?;
        if ave.is_zero() {
            return Err("carlson_rj_cbig: degenerate zero average".into());
        }
        let dx = ave.sub(&x).div(&ave)?;
        let dy = ave.sub(&y).div(&ave)?;
        let dz = ave.sub(&z).div(&ave)?;
        let dp = ave.sub(&p).div(&ave)?;
        let max_d = dx
            .abs()?
            .value
            .max(dy.abs()?.value)
            .max(dz.abs()?.value)
            .max(dp.abs()?.value);
        if max_d < tol.value {
            let ea = dx.mul(&dy.add(&dz)).add(&dy.mul(&dz));
            let eb = dx.mul(&dy).mul(&dz);
            let ec = dp.mul(&dp);
            let ed = ea.sub(&ec.mul(&three));
            let ee = eb.add(&dp.mul(&two).mul(&ea.sub(&ec)));
            let poly = one
                .add(
                    &ed.mul(
                        &three
                            .neg()
                            .div(&c14)?
                            .add(&ed.mul(&c9).div(&c88)?)
                            .sub(&ee.mul(&c9).div(&c52)?),
                    ),
                )
                .add(&eb.div(&six)?)
                .add(
                    &dp.mul(
                        &ed.mul(&three.neg())
                            .div(&c22)?
                            .add(&dp.mul(&three).div(&c26)?),
                    ),
                );
            let res = sum
                .mul(&three)
                .add(&fac.mul(&poly).div(&ave.mul(&ave.sqrt()?))?);
            return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
        }
    }
    Err("carlson_rj_cbig: did not converge".into())
}

#[cfg(feature = "bfloat")]
pub fn elliptic_f_cbig(
    phi: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = phi.prec().max(m.prec());
    let wp = prec + 24;
    let phiw = CBig::new(phi.re.with_prec(wp), phi.im.with_prec(wp));
    let mw = CBig::new(m.re.with_prec(wp), m.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    if phiw.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    if mw.is_zero() {
        return Ok(CBig::new(phiw.re.with_prec(prec), phiw.im.with_prec(prec)));
    }
    let s = phiw.sin()?;
    let c = phiw.cos()?;
    let rf = carlson_rf_cbig(&c.mul(&c), &one.sub(&mw.mul(&s).mul(&s)), &one)?;
    let res = s.mul(&rf);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn elliptic_e_cbig(
    phi: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = phi.prec().max(m.prec());
    let wp = prec + 24;
    let phiw = CBig::new(phi.re.with_prec(wp), phi.im.with_prec(wp));
    let mw = CBig::new(m.re.with_prec(wp), m.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let three = CBig::real(BfloatWrapper::from_i64(3, wp));
    if phiw.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    if mw.is_zero() {
        return Ok(CBig::new(phiw.re.with_prec(prec), phiw.im.with_prec(prec)));
    }
    let s = phiw.sin()?;
    let c = phiw.cos()?;
    let s2 = s.mul(&s);
    let c2 = c.mul(&c);
    let y = one.sub(&mw.mul(&s2));
    let rf = carlson_rf_cbig(&c2, &y, &one)?;
    let rd = carlson_rd_cbig(&c2, &y, &one)?;
    let res = s.mul(&rf).sub(&mw.mul(&s).mul(&s2).mul(&rd).div(&three)?);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn elliptic_pi_cbig(
    n: &crate::complex::numeric::CBig,
    phi: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = n.prec().max(phi.prec()).max(m.prec());
    let wp = prec + 24;
    let nw = CBig::new(n.re.with_prec(wp), n.im.with_prec(wp));
    let phiw = CBig::new(phi.re.with_prec(wp), phi.im.with_prec(wp));
    let mw = CBig::new(m.re.with_prec(wp), m.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let three = CBig::real(BfloatWrapper::from_i64(3, wp));
    if phiw.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    if nw.is_zero() {
        return elliptic_f_cbig(phi, m);
    }
    let s = phiw.sin()?;
    let c = phiw.cos()?;
    let s2 = s.mul(&s);
    let c2 = c.mul(&c);
    let y = one.sub(&mw.mul(&s2));
    let p = one.sub(&nw.mul(&s2));
    let rf = carlson_rf_cbig(&c2, &y, &one)?;
    let rj = carlson_rj_cbig(&c2, &y, &one, &p)?;
    let res = s.mul(&rf).add(&nw.mul(&s).mul(&s2).mul(&rj).div(&three)?);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn elliptic_eu_cbig(
    u: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = u.prec().max(m.prec());
    let wp = prec + 24;
    let uw = CBig::new(u.re.with_prec(wp), u.im.with_prec(wp));
    let mw = CBig::new(m.re.with_prec(wp), m.im.with_prec(wp));
    if uw.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    if mw.is_zero() {
        return Ok(CBig::new(uw.re.with_prec(prec), uw.im.with_prec(prec)));
    }
    if uw.im.is_zero() && mw.im.is_zero() {
        let (sn, cn, dn) = jacobi_sncndn_cbig(&uw.re, &mw.re)?;
        let sn_c = CBig::real(sn);
        let cn_c = CBig::real(cn);
        let dn_c = CBig::real(dn);
        let one = CBig::real(BfloatWrapper::one(wp));
        let three = CBig::real(BfloatWrapper::from_i64(3, wp));
        let rd = carlson_rd_cbig(&cn_c.mul(&cn_c), &dn_c.mul(&dn_c), &one)?;
        let res = uw.sub(&mw.mul(&sn_c).mul(&sn_c).mul(&sn_c).mul(&rd).div(&three)?);
        return Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)));
    }
    Err("elliptic_eu_cbig: complex arguments unsupported".into())
}

#[cfg(feature = "bfloat")]
pub fn inverse_jacobi_sn_cbig(
    u: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    if u.is_zero() {
        return Ok(crate::complex::numeric::CBig::real(
            crate::bfloat::BfloatWrapper::zero(u.prec().max(m.prec())),
        ));
    }
    elliptic_f_cbig(&u.asin()?, m)
}

#[cfg(feature = "bfloat")]
pub fn inverse_jacobi_cn_cbig(
    u: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    elliptic_f_cbig(&u.acos()?, m)
}

#[cfg(feature = "bfloat")]
pub fn inverse_jacobi_dn_cbig(
    u: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    let one = crate::complex::numeric::CBig::real(crate::bfloat::BfloatWrapper::one(
        u.prec().max(m.prec()),
    ));
    let s = one.sub(&u.mul(u)).div(m)?.sqrt()?;
    elliptic_f_cbig(&s.asin()?, m)
}

#[cfg(feature = "bfloat")]
pub fn inverse_jacobi_sc_cbig(
    u: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = u.prec().max(m.prec());
    if u.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    let wp = prec + 24;
    let uw = CBig::new(u.re.with_prec(wp), u.im.with_prec(wp));
    let mw = CBig::new(m.re.with_prec(wp), m.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let u2 = uw.mul(&uw);
    let rf = carlson_rf_cbig(&one, &one.add(&u2), &one.add(&one.sub(&mw).mul(&u2)))?;
    let res = uw.mul(&rf);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn inverse_jacobi_sd_cbig(
    u: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = u.prec().max(m.prec());
    if u.is_zero() {
        return Ok(CBig::real(BfloatWrapper::zero(prec)));
    }
    let wp = prec + 24;
    let uw = CBig::new(u.re.with_prec(wp), u.im.with_prec(wp));
    let mw = CBig::new(m.re.with_prec(wp), m.im.with_prec(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let u2 = uw.mul(&uw);
    let rf = carlson_rf_cbig(
        &one,
        &one.add(&mw.mul(&u2)),
        &one.sub(&one.sub(&mw).mul(&u2)),
    )?;
    let res = uw.mul(&rf);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}

#[cfg(feature = "bfloat")]
pub fn inverse_jacobi_cd_cbig(
    u: &crate::complex::numeric::CBig,
    m: &crate::complex::numeric::CBig,
) -> Result<crate::complex::numeric::CBig, String> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let prec = u.prec().max(m.prec());
    let wp = prec + 24;
    let uw = CBig::new(u.re.with_prec(wp), u.im.with_prec(wp));
    let mw = CBig::new(m.re.with_prec(wp), m.im.with_prec(wp));
    let zero = CBig::real(BfloatWrapper::zero(wp));
    let one = CBig::real(BfloatWrapper::one(wp));
    let kc = carlson_rf_cbig(&zero, &one.sub(&mw), &one)?;
    let sn_inv = inverse_jacobi_sn_cbig(&uw, &mw)?;
    let res = kc.sub(&sn_inv);
    Ok(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)))
}
