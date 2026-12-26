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
            let res = sum * C64::real(6.0) + fac * poly.div_opt(ave * ave.sqrt())?;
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
