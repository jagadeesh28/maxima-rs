//! Exact Sturm real-root isolation, Aberth-Ehrlich complex polynomial rootfinding,
//! Brent's method, adaptive `nfloat`, and Gauss-Kronrod `quad_qags` quadrature.
//!
//! Upstream references:
//! - `References/maxima-5.50.0/src/polyrz.lisp` (`realroots`, `nroots`, `sturmseq`)
//! - `References/maxima-5.50.0/src/cpoly.lisp` (`allroots`, `bfallroots`)
//! - `References/maxima-5.50.0/src/intpol.lisp` (`find_root`, `bf_find_root`)
//! - `References/maxima-5.50.0/share/hypergeometric/nfloat.lisp` (`nfloat`)
//! - `References/maxima-5.50.0/src/numerical/slatec/dqags.lisp` (`quad_qags`)

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::rational::BigRational;
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};

/// Polynomial represented as ascending coefficients `[a_0, a_1, ..., a_n]`.
fn trim_rat_poly(mut p: Vec<BigRational>) -> Vec<BigRational> {
    while p.len() > 1 && p.last().is_some_and(|c| c.is_zero()) {
        p.pop();
    }
    if p.is_empty() {
        p.push(BigRational::zero());
    }
    p
}

fn poly_deg(p: &[BigRational]) -> usize {
    let mut d = p.len().saturating_sub(1);
    while d > 0 && p[d].is_zero() {
        d -= 1;
    }
    d
}

fn poly_deriv(p: &[BigRational]) -> Vec<BigRational> {
    if p.len() <= 1 {
        return vec![BigRational::zero()];
    }
    let mut out = Vec::with_capacity(p.len() - 1);
    for (k, c) in p.iter().enumerate().skip(1) {
        out.push(c * BigRational::from_integer(BigInt::from(k)));
    }
    trim_rat_poly(out)
}

fn poly_eval_rat(p: &[BigRational], x: &BigRational) -> BigRational {
    let mut acc = BigRational::zero();
    for c in p.iter().rev() {
        acc = acc * x + c;
    }
    acc
}

fn poly_divmod_rat(a: &[BigRational], b: &[BigRational]) -> (Vec<BigRational>, Vec<BigRational>) {
    let a = trim_rat_poly(a.to_vec());
    let b = trim_rat_poly(b.to_vec());
    let db = poly_deg(&b);
    if db == 0 && b[0].is_zero() {
        return (vec![BigRational::zero()], a);
    }
    let lc_b = b[db].clone();
    let mut rem = a;
    let da = poly_deg(&rem);
    if da < db {
        return (vec![BigRational::zero()], rem);
    }
    let mut quot = vec![BigRational::zero(); da - db + 1];
    for shift in (0..=(da - db)).rev() {
        if crate::cancel::is_cancelled() {
            break;
        }
        let coeff = &rem[shift + db] / &lc_b;
        quot[shift] = coeff.clone();
        if !coeff.is_zero() {
            for j in 0..=db {
                rem[shift + j] = &rem[shift + j] - &coeff * &b[j];
            }
        }
    }
    (trim_rat_poly(quot), trim_rat_poly(rem))
}

fn poly_gcd_rat(a: &[BigRational], b: &[BigRational]) -> Vec<BigRational> {
    let mut x = trim_rat_poly(a.to_vec());
    let mut y = trim_rat_poly(b.to_vec());
    let mut steps = 0usize;
    while !(y.len() == 1 && y[0].is_zero()) && steps < 256 {
        if crate::cancel::is_cancelled() {
            break;
        }
        steps += 1;
        let (_, r) = poly_divmod_rat(&x, &y);
        x = y;
        y = r;
    }
    let d = poly_deg(&x);
    if !x[d].is_zero() {
        let lc = x[d].clone();
        for c in &mut x {
            *c = &*c / &lc;
        }
    }
    trim_rat_poly(x)
}

/// Yun / repeated-gcd square-free factorization: returns `(factor, multiplicity)` pairs.
pub fn square_free_factor(coeffs: &[BigRational]) -> Vec<(Vec<BigRational>, usize)> {
    let mut f = trim_rat_poly(coeffs.to_vec());
    if poly_deg(&f) == 0 {
        return Vec::new();
    }
    // Make monic.
    let df = poly_deg(&f);
    let lc = f[df].clone();
    for c in &mut f {
        *c = &*c / &lc;
    }

    let mut out = Vec::new();
    let fprime = poly_deriv(&f);
    let mut g = poly_gcd_rat(&f, &fprime);
    let (mut w, _) = poly_divmod_rat(&f, &g);
    let mut i = 1usize;
    while poly_deg(&w) > 0 && i <= 64 {
        if crate::cancel::is_cancelled() {
            break;
        }
        let y = poly_gcd_rat(&w, &g);
        let (z, _) = poly_divmod_rat(&w, &y);
        if poly_deg(&z) > 0 {
            out.push((z, i));
        }
        w = y;
        let (g_next, _) = poly_divmod_rat(&g, &w);
        g = g_next;
        i += 1;
    }
    out
}

/// Cauchy upper bound on the absolute value of all roots of `coeffs`.
pub fn cauchy_bound_rat(coeffs: &[BigRational]) -> BigRational {
    let p = trim_rat_poly(coeffs.to_vec());
    let n = poly_deg(&p);
    if n == 0 {
        return BigRational::one();
    }
    let lc = p[n].abs();
    let mut max_ratio = BigRational::zero();
    for c in &p[..n] {
        let r = c.abs() / &lc;
        if r > max_ratio {
            max_ratio = r;
        }
    }
    BigRational::one() + max_ratio
}

/// Construct the Sturm sequence for a square-free polynomial (ascending coefficients).
pub fn sturm_chain(coeffs: &[BigRational]) -> Vec<Vec<BigRational>> {
    let mut p0 = trim_rat_poly(coeffs.to_vec());
    if poly_deg(&p0) == 0 {
        return vec![p0];
    }
    let g = poly_gcd_rat(&p0, &poly_deriv(&p0));
    if poly_deg(&g) > 0 {
        p0 = poly_divmod_rat(&p0, &g).0;
    }
    let p1 = poly_deriv(&p0);
    let mut chain = vec![p0, p1];
    let mut steps = 0usize;
    while steps < 128 {
        if crate::cancel::is_cancelled() {
            break;
        }
        steps += 1;
        let prev = &chain[chain.len() - 2];
        let curr = &chain[chain.len() - 1];
        if poly_deg(curr) == 0 {
            break;
        }
        let (_, mut r) = poly_divmod_rat(prev, curr);
        if r.len() == 1 && r[0].is_zero() {
            break;
        }
        for c in &mut r {
            *c = -c.clone();
        }
        chain.push(trim_rat_poly(r));
    }
    chain
}

fn sign_variations(vals: &[BigRational]) -> usize {
    let mut last_sign = 0i8;
    let mut count = 0usize;
    for v in vals {
        let s = if v.is_positive() {
            1
        } else if v.is_negative() {
            -1
        } else {
            0
        };
        if s != 0 {
            if last_sign != 0 && s != last_sign {
                count += 1;
            }
            last_sign = s;
        }
    }
    count
}

fn sturm_variations_at(chain: &[Vec<BigRational>], x: &BigRational) -> usize {
    let vals: Vec<BigRational> = chain.iter().map(|p| poly_eval_rat(p, x)).collect();
    sign_variations(&vals)
}

/// Count real roots in `(lo, hi]` using Sturm's theorem (`polyrz.lisp` `nroots`).
///
/// Counts distinct real roots (if `lo` or `hi` is `None`, uses Cauchy bounds `±(M + 1)`).
pub fn nroots(coeffs: &[BigRational], lo: Option<BigRational>, hi: Option<BigRational>) -> usize {
    let p = trim_rat_poly(coeffs.to_vec());
    if poly_deg(&p) == 0 {
        return 0;
    }
    let m = cauchy_bound_rat(&p) + BigRational::one();
    let a = lo.unwrap_or_else(|| -m.clone());
    let b = hi.unwrap_or(m);
    if a >= b {
        return 0;
    }
    let mut total = 0usize;
    for (sqf, _mult) in square_free_factor(&p) {
        let chain = sturm_chain(&sqf);
        let va = sturm_variations_at(&chain, &a);
        let vb = sturm_variations_at(&chain, &b);
        total += va.saturating_sub(vb);
    }
    total
}

/// Isolate and refine all real roots of `coeffs` to width `<= bound` (`polyrz.lisp` `realroots`).
///
/// Returns sorted `(root_approx, multiplicity)` pairs. Exact rational roots are returned exactly
/// when hit at an endpoint or midpoint.
pub fn realroots(coeffs: &[BigRational], bound: BigRational) -> Vec<(BigRational, usize)> {
    let p = trim_rat_poly(coeffs.to_vec());
    if poly_deg(&p) == 0 {
        return Vec::new();
    }
    let eps = if bound.is_positive() {
        bound
    } else {
        BigRational::new(BigInt::from(1), BigInt::from(10_000_000))
    };
    let two = BigRational::from_integer(BigInt::from(2));
    let mut roots: Vec<(BigRational, usize)> = Vec::new();

    for (sqf, mult) in square_free_factor(&p) {
        if crate::cancel::is_cancelled() {
            break;
        }
        let d = poly_deg(&sqf);
        if d == 1 {
            roots.push((-&sqf[0] / &sqf[1], mult));
            continue;
        }
        let chain = sturm_chain(&sqf);
        let m = cauchy_bound_rat(&sqf) + BigRational::one();
        // Stack of (a, b, va, vb) intervals containing strictly at least one root in (a, b].
        let mut a0 = -m.clone();
        let b0 = m;
        // Shift a0 slightly left if it happens to be a root.
        while poly_eval_rat(&sqf, &a0).is_zero() {
            a0 -= BigRational::one();
        }
        let va0 = sturm_variations_at(&chain, &a0);
        let vb0 = sturm_variations_at(&chain, &b0);
        let mut stack: Vec<(BigRational, BigRational, usize, usize)> = Vec::new();
        if va0 > vb0 {
            stack.push((a0, b0, va0, vb0));
        }

        let mut isolated: Vec<(BigRational, BigRational)> = Vec::new();
        while let Some((a, b, va, vb)) = stack.pop() {
            if crate::cancel::is_cancelled() {
                break;
            }
            let count = va.saturating_sub(vb);
            if count == 0 {
                continue;
            }
            if count == 1 {
                isolated.push((a, b));
                continue;
            }
            let mid = (&a + &b) / &two;
            if poly_eval_rat(&sqf, &mid).is_zero() {
                roots.push((mid.clone(), mult));
                // Split into (a, mid) and (mid, b) while excluding exact root `mid`.
                let mut left_b = mid.clone();
                let mut right_a = mid;
                // Slightly perturb if needed; Sturm naturally excludes left endpoint.
                let step = (&b - &a) / BigRational::from_integer(BigInt::from(64));
                if step.is_positive() {
                    let vmid_l = sturm_variations_at(&chain, &(&left_b - &step));
                    if va > vmid_l {
                        left_b -= &step;
                        stack.push((a, left_b, va, vmid_l));
                    }
                    let vmid_r = sturm_variations_at(&chain, &(&right_a + &step));
                    if vmid_r > vb {
                        right_a += &step;
                        stack.push((right_a, b, vmid_r, vb));
                    }
                }
                continue;
            }
            let vm = sturm_variations_at(&chain, &mid);
            if va > vm {
                stack.push((a, mid.clone(), va, vm));
            }
            if vm > vb {
                stack.push((mid, b, vm, vb));
            }
        }

        // Refine each isolated interval with bisection.
        for (mut a, mut b) in isolated {
            let mut fa = poly_eval_rat(&sqf, &a);
            if fa.is_zero() {
                roots.push((a, mult));
                continue;
            }
            let mut fb = poly_eval_rat(&sqf, &b);
            if fb.is_zero() {
                roots.push((b, mult));
                continue;
            }
            let _ = &mut fb;
            let mut iters = 0usize;
            while (&b - &a) > eps && iters < 256 {
                if crate::cancel::is_cancelled() {
                    break;
                }
                iters += 1;
                let mid = (&a + &b) / &two;
                let fm = poly_eval_rat(&sqf, &mid);
                if fm.is_zero() {
                    a = mid.clone();
                    b = mid;
                    break;
                }
                if fa.is_positive() == fm.is_positive() {
                    a = mid;
                    fa = fm;
                } else {
                    b = mid;
                }
            }
            roots.push(((&a + &b) / &two, mult));
        }
    }

    roots.sort_by(|x, y| x.0.cmp(&y.0));
    roots
}

/// Evaluate polynomial & derivative via Horner's method in `C64`.
#[cfg(feature = "complex")]
fn horner_c64(
    coeffs: &[crate::complex::numeric::C64],
    z: crate::complex::numeric::C64,
) -> (crate::complex::numeric::C64, crate::complex::numeric::C64) {
    use crate::complex::numeric::C64;
    let mut p = C64::ZERO;
    let mut dp = C64::ZERO;
    for c in coeffs.iter().rev() {
        dp = dp * z + p;
        p = p * z + *c;
    }
    (p, dp)
}

/// Find all complex roots of a polynomial (ascending coefficients `[a_0, ..., a_n]`)
/// via Aberth-Ehrlich simultaneous iteration with Newton polishing (`cpoly.lisp`).
#[cfg(feature = "complex")]
pub fn allroots_c64(coeffs: &[crate::complex::numeric::C64]) -> Vec<crate::complex::numeric::C64> {
    use crate::complex::numeric::C64;
    let mut p = coeffs.to_vec();
    while p.len() > 1 && p.last().is_some_and(|c| c.abs() == 0.0) {
        p.pop();
    }
    let mut roots: Vec<C64> = Vec::new();
    // Strip zero roots at origin.
    while p.len() > 1 && p[0].abs() == 0.0 {
        roots.push(C64::ZERO);
        p.remove(0);
    }
    let n = p.len().saturating_sub(1);
    if n == 0 {
        return roots;
    }
    // Make monic.
    let lc = p[n];
    if !lc.is_finite() || lc.abs() == 0.0 {
        return roots;
    }
    for c in &mut p {
        *c = *c / lc;
    }
    if n == 1 {
        roots.push(-p[0]);
        return roots;
    }
    if n == 2 {
        let b = p[1];
        let c = p[0];
        let disc = (b * b - C64::real(4.0) * c).sqrt();
        roots.push((-b + disc) / C64::real(2.0));
        roots.push((-b - disc) / C64::real(2.0));
        return roots;
    }

    let is_real_poly = p.iter().all(|c| c.im.abs() <= 1e-14 * (1.0 + c.re.abs()));

    // Cauchy radius bound.
    let max_c = p[..n].iter().map(|c| c.abs()).fold(0.0_f64, f64::max);
    let radius = (1.0 + max_c).max(1.0);
    let mut z: Vec<C64> = (0..n)
        .map(|k| {
            let theta = 2.0 * std::f64::consts::PI * (k as f64) / (n as f64) + 0.12345;
            C64::new(radius * theta.cos(), radius * theta.sin())
        })
        .collect();

    // Aberth-Ehrlich simultaneous iteration (cubic convergence).
    for _iter in 0..400 {
        if crate::cancel::is_cancelled() {
            break;
        }
        let mut max_step = 0.0_f64;
        for k in 0..n {
            let (pk, dpk) = horner_c64(&p, z[k]);
            if pk.abs() <= 1e-15 * (1.0 + max_c) {
                continue;
            }
            if dpk.abs() == 0.0 || !dpk.is_finite() {
                z[k] = z[k] + C64::new(1e-5, 2e-5);
                continue;
            }
            let w = pk / dpk;
            let mut sum = C64::ZERO;
            for (j, zj) in z.iter().enumerate() {
                if j != k {
                    let diff = z[k] - *zj;
                    if diff.abs() > 1e-15 {
                        sum = sum + C64::ONE / diff;
                    }
                }
            }
            let denom = C64::ONE - w * sum;
            let delta = if denom.abs() > 1e-15 && denom.is_finite() {
                w / denom
            } else {
                w
            };
            if delta.is_finite() {
                z[k] = z[k] - delta;
                max_step = max_step.max(delta.abs() / (1.0 + z[k].abs()));
            }
        }
        if max_step < 1e-14 {
            break;
        }
    }

    // Polish each root with a few pure Newton steps.
    for zk in &mut z {
        for _ in 0..8 {
            let (pk, dpk) = horner_c64(&p, *zk);
            if dpk.abs() == 0.0 || !dpk.is_finite() {
                break;
            }
            let step = pk / dpk;
            if !step.is_finite() {
                break;
            }
            *zk = *zk - step;
            if step.abs() <= 1e-15 * (1.0 + zk.abs()) {
                break;
            }
        }
        if is_real_poly && zk.im.abs() < 1e-11 * (1.0 + zk.re.abs()) {
            zk.im = 0.0;
        }
    }

    roots.extend(z);
    roots
}

/// Arbitrary-precision complex polynomial rootfinder via Aberth-Ehrlich in `CBig` (`bfallroots`).
#[cfg(all(feature = "complex", feature = "bfloat"))]
pub fn bfallroots_cbig(
    coeffs: &[crate::complex::numeric::CBig],
    prec: usize,
) -> Vec<crate::complex::numeric::CBig> {
    use crate::bfloat::BfloatWrapper;
    use crate::complex::numeric::CBig;
    let wp = prec.max(16) + 16;
    let mut p: Vec<CBig> = coeffs
        .iter()
        .map(|c| CBig::new(c.re.with_prec(wp), c.im.with_prec(wp)))
        .collect();
    while p.len() > 1 && p.last().is_some_and(|c| c.is_zero()) {
        p.pop();
    }
    let mut roots = Vec::new();
    while p.len() > 1 && p[0].is_zero() {
        roots.push(CBig::real(BfloatWrapper::zero(prec)));
        p.remove(0);
    }
    let n = p.len().saturating_sub(1);
    if n == 0 {
        return roots;
    }
    let lc = p[n].clone();
    for c in &mut p {
        if let Ok(q) = c.div(&lc) {
            *c = q;
        }
    }
    if n == 1 {
        let r = p[0].neg();
        roots.push(CBig::new(r.re.with_prec(prec), r.im.with_prec(prec)));
        return roots;
    }

    // Seed with double-precision Aberth-Ehrlich roots when representable.
    let c64_coeffs: Vec<crate::complex::numeric::C64> = p
        .iter()
        .map(|c| crate::complex::numeric::C64::new(c.re.to_f64(), c.im.to_f64()))
        .collect();
    let seed = allroots_c64(&c64_coeffs);
    let mut z: Vec<CBig> = if seed.len() == n {
        seed.into_iter()
            .map(|s| {
                let re =
                    BfloatWrapper::from_f64(s.re, wp).unwrap_or_else(|_| BfloatWrapper::zero(wp));
                let im =
                    BfloatWrapper::from_f64(s.im, wp).unwrap_or_else(|_| BfloatWrapper::zero(wp));
                CBig::new(re, im)
            })
            .collect()
    } else {
        (0..n)
            .map(|k| {
                let theta = 2.0 * std::f64::consts::PI * (k as f64) / (n as f64) + 0.12345;
                let re = BfloatWrapper::from_f64(2.0 * theta.cos(), wp)
                    .unwrap_or_else(|_| BfloatWrapper::zero(wp));
                let im = BfloatWrapper::from_f64(2.0 * theta.sin(), wp)
                    .unwrap_or_else(|_| BfloatWrapper::zero(wp));
                CBig::new(re, im)
            })
            .collect()
    };

    let tol_exp = -((prec as i64) + 4);
    let tol = BfloatWrapper::parse(&format!("1e{tol_exp}"), wp)
        .unwrap_or_else(|_| BfloatWrapper::zero(wp));
    let one = CBig::real(BfloatWrapper::one(wp));

    for _iter in 0..150 {
        if crate::cancel::is_cancelled() {
            break;
        }
        let mut converged = true;
        for k in 0..n {
            // Horner eval p(z_k) and p'(z_k)
            let mut pk = CBig::real(BfloatWrapper::zero(wp));
            let mut dpk = CBig::real(BfloatWrapper::zero(wp));
            for c in p.iter().rev() {
                dpk = dpk.mul(&z[k]).add(&pk);
                pk = pk.mul(&z[k]).add(c);
            }
            if let Ok(ap) = pk.abs()
                && ap.value <= tol.value
            {
                continue;
            }
            let Ok(w) = pk.div(&dpk) else {
                continue;
            };
            let mut sum = CBig::real(BfloatWrapper::zero(wp));
            for (j, zj) in z.iter().enumerate() {
                if j != k
                    && let Ok(inv) = z[k].sub(zj).inv()
                {
                    sum = sum.add(&inv);
                }
            }
            let denom = one.sub(&w.mul(&sum));
            let delta = w.div(&denom).unwrap_or(w);
            z[k] = z[k].sub(&delta);
            if let Ok(da) = delta.abs()
                && da.value > tol.value
            {
                converged = false;
            }
        }
        if converged {
            break;
        }
    }

    for zk in z {
        roots.push(CBig::new(zk.re.with_prec(prec), zk.im.with_prec(prec)));
    }
    roots
}

/// Brent-Dekker rootfinding in `f64` (`intpol.lisp` `find_root`).
pub fn find_root_f64<F>(
    mut f: F,
    mut a: f64,
    mut b: f64,
    abserr: f64,
    relerr: f64,
) -> Result<f64, String>
where
    F: FnMut(f64) -> Option<f64>,
{
    let mut fa = f(a).ok_or_else(|| "cannot evaluate function at left endpoint".to_string())?;
    let mut fb = f(b).ok_or_else(|| "cannot evaluate function at right endpoint".to_string())?;
    if !fa.is_finite() || !fb.is_finite() {
        return Err("non-finite function value at endpoint".to_string());
    }
    if fa == 0.0 {
        return Ok(a);
    }
    if fb == 0.0 {
        return Ok(b);
    }
    if (fa > 0.0) == (fb > 0.0) {
        return Err("function has same sign at endpoints".to_string());
    }

    if fa.abs() < fb.abs() {
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut fa, &mut fb);
    }
    let mut c = a;
    let mut fc = fa;
    let mut d = b - a;
    let mut e = d;

    for _ in 0..200 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".to_string());
        }
        if (fb > 0.0) == (fc > 0.0) {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol = abserr
            .max(relerr * b.abs())
            .max(2.0 * f64::EPSILON * b.abs().max(1.0));
        let m = 0.5 * (c - b);
        if m.abs() <= tol || fb == 0.0 {
            return Ok(b);
        }
        if e.abs() >= tol && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (p, q) = if (a - c).abs() <= f64::EPSILON {
                (2.0 * m * s, 1.0 - s)
            } else {
                let q0 = fa / fc;
                let r0 = fb / fc;
                let p = s * (2.0 * m * q0 * (q0 - r0) - (b - a) * (r0 - 1.0));
                let q = (q0 - 1.0) * (r0 - 1.0) * (s - 1.0);
                (p, q)
            };
            let (p, q) = if p > 0.0 { (p, -q) } else { (-p, q) };
            let min1 = 3.0 * m * q - (tol * q).abs();
            let min2 = (e * q).abs();
            if 2.0 * p < min1.min(min2) {
                e = d;
                d = p / q;
            } else {
                d = m;
                e = d;
            }
        } else {
            d = m;
            e = d;
        }
        a = b;
        fa = fb;
        if d.abs() > tol {
            b += d;
        } else {
            b += if m > 0.0 { tol } else { -tol };
        }
        fb = f(b).ok_or_else(|| "cannot evaluate function during iteration".to_string())?;
        if !fb.is_finite() {
            return Err("non-finite function value during iteration".to_string());
        }
    }
    Ok(b)
}

/// Brent-Dekker rootfinding in `DBig` (`bf_find_root`).
#[cfg(feature = "bfloat")]
pub fn bf_find_root_dbig<F>(
    mut f: F,
    mut a: crate::bfloat::BfloatWrapper,
    mut b: crate::bfloat::BfloatWrapper,
    abserr: crate::bfloat::BfloatWrapper,
    relerr: crate::bfloat::BfloatWrapper,
    prec: usize,
) -> Result<crate::bfloat::BfloatWrapper, String>
where
    F: FnMut(&crate::bfloat::BfloatWrapper) -> Option<crate::bfloat::BfloatWrapper>,
{
    use crate::bfloat::BfloatWrapper;
    let wp = prec.max(16) + 8;
    a = a.with_prec(wp);
    b = b.with_prec(wp);
    let mut fa = f(&a).ok_or_else(|| "cannot evaluate function at left endpoint".to_string())?;
    let mut fb = f(&b).ok_or_else(|| "cannot evaluate function at right endpoint".to_string())?;
    if fa.is_zero() {
        return Ok(a.with_prec(prec));
    }
    if fb.is_zero() {
        return Ok(b.with_prec(prec));
    }
    if fa.is_neg() == fb.is_neg() {
        return Err("function has same sign at endpoints".to_string());
    }
    let two = BfloatWrapper::from_i64(2, wp);
    let abs_err = abserr.with_prec(wp);
    let rel_err = relerr.with_prec(wp);
    for _ in 0..300 {
        if crate::cancel::is_cancelled() {
            return Err("cancelled".to_string());
        }
        let mid = a.add(&b).div(&two)?;
        let width = b.sub(&a).abs();
        let scale = b.abs().mul(&rel_err);
        let tol = if abs_err.value > scale.value {
            abs_err.clone()
        } else {
            scale
        };
        if width.value <= tol.value {
            return Ok(mid.with_prec(prec));
        }
        let fm = f(&mid).ok_or_else(|| "cannot evaluate function during iteration".to_string())?;
        if fm.is_zero() {
            return Ok(mid.with_prec(prec));
        }
        if fa.is_neg() == fm.is_neg() {
            a = mid;
            fa = fm;
        } else {
            b = mid;
            fb = fm;
        }
        let _ = &fb;
    }
    Ok(a.add(&b).div(&two)?.with_prec(prec))
}

#[derive(Clone, Copy)]
struct QuadInterval {
    a: f64,
    b: f64,
    result: f64,
    err: f64,
}

impl PartialEq for QuadInterval {
    fn eq(&self, other: &Self) -> bool {
        self.err == other.err
    }
}
impl Eq for QuadInterval {}
impl PartialOrd for QuadInterval {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for QuadInterval {
    fn cmp(&self, other: &Self) -> Ordering {
        self.err.partial_cmp(&other.err).unwrap_or(Ordering::Equal)
    }
}

/// 15-point Gauss-Kronrod rule on `[a, b]` returning `(k15, err_est, neval)`.
fn gk15<F: FnMut(f64) -> Option<f64>>(f: &mut F, a: f64, b: f64) -> Option<(f64, f64, usize)> {
    const XGK: [f64; 8] = [
        0.991_455_371_120_812_6,
        0.949_107_912_342_758_5,
        0.864_864_423_359_769_1,
        0.741_531_185_599_394_5,
        0.586_087_235_437_691_1,
        0.405_845_151_377_397_2,
        0.207_784_955_007_898_5,
        0.0,
    ];
    const WGK: [f64; 8] = [
        0.022_935_322_010_529_224,
        0.063_092_092_629_978_55,
        0.104_790_010_322_250_2,
        0.140_653_259_715_525_9,
        0.169_004_726_639_267_9,
        0.190_350_578_064_785_4,
        0.204_432_940_075_298_9,
        0.209_482_141_084_727_8,
    ];
    const WG: [f64; 4] = [
        0.129_484_966_168_869_7,
        0.279_705_391_489_276_64,
        0.381_830_050_505_118_9,
        0.417_959_183_673_469_4,
    ];

    let center = 0.5 * (a + b);
    let half = 0.5 * (b - a);
    let fc = f(center)?;
    let mut resg = fc * WG[3];
    let mut resk = fc * WGK[7];
    let mut neval = 1usize;

    for j in 0..7 {
        let abs = half * XGK[j];
        let f1 = f(center - abs)?;
        let f2 = f(center + abs)?;
        neval += 2;
        let fsum = f1 + f2;
        resk += WGK[j] * fsum;
        if j % 2 == 1 {
            resg += WG[j / 2] * fsum;
        }
    }
    let k15 = resk * half;
    let g7 = resg * half;
    let err = (k15 - g7).abs();
    Some((k15, err, neval))
}

/// Adaptive 15-point Gauss-Kronrod quadrature (`quad_qags`).
///
/// Returns `(result, abserr, neval, error_code)` matching Maxima's `quad_qags` list.
pub fn quad_qags_f64<F>(
    mut f: F,
    a: f64,
    b: f64,
    epsrel: f64,
    epsabs: f64,
    limit: usize,
) -> (f64, f64, usize, i32)
where
    F: FnMut(f64) -> Option<f64>,
{
    if a == b {
        return (0.0, 0.0, 0, 0);
    }
    let sign = if b < a { -1.0 } else { 1.0 };
    let (lo, hi) = if b < a { (b, a) } else { (a, b) };
    let Some((r0, e0, mut neval)) = gk15(&mut f, lo, hi) else {
        return (f64::NAN, f64::NAN, 0, 5);
    };
    let mut heap = BinaryHeap::new();
    heap.push(QuadInterval {
        a: lo,
        b: hi,
        result: r0,
        err: e0,
    });
    let mut total_res = r0;
    let mut total_err = e0;
    let max_sub = limit.max(1);
    let mut err_code = 0i32;

    while heap.len() < max_sub {
        if crate::cancel::is_cancelled() {
            err_code = 1;
            break;
        }
        let tol = epsabs.max(epsrel * total_res.abs());
        if total_err <= tol {
            break;
        }
        let Some(top) = heap.pop() else {
            break;
        };
        let mid = 0.5 * (top.a + top.b);
        if mid == top.a || mid == top.b {
            err_code = 2;
            break;
        }
        let (Some((r1, e1, n1)), Some((r2, e2, n2))) =
            (gk15(&mut f, top.a, mid), gk15(&mut f, mid, top.b))
        else {
            err_code = 5;
            break;
        };
        neval += n1 + n2;
        total_res = total_res - top.result + (r1 + r2);
        total_err = (total_err - top.err + (e1 + e2)).max(0.0);
        heap.push(QuadInterval {
            a: top.a,
            b: mid,
            result: r1,
            err: e1,
        });
        heap.push(QuadInterval {
            a: mid,
            b: top.b,
            result: r2,
            err: e2,
        });
    }
    if err_code == 0 && total_err > epsabs.max(epsrel * total_res.abs()) && heap.len() >= max_sub {
        err_code = 1;
    }
    (sign * total_res, total_err, neval, err_code)
}

/// Adaptive quadrature with rule key selector (`quad_qag`).
/// Currently dispatches to the adaptive Gauss-Kronrod engine (`quad_qags_f64`).
pub fn quad_qag_f64<F>(
    f: F,
    a: f64,
    b: f64,
    _key: i32,
    epsrel: f64,
    epsabs: f64,
    limit: usize,
) -> (f64, f64, usize, i32)
where
    F: FnMut(f64) -> Option<f64>,
{
    quad_qags_f64(f, a, b, epsrel, epsabs, limit)
}

/// Infinite-interval bounds kind for [`quad_qagi_f64`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QagiBounds {
    /// `[a, +inf)`
    ToPosInf(f64),
    /// `(-inf, b]`
    FromNegInf(f64),
    /// `(-inf, +inf)`
    BothInf,
}

/// Adaptive quadrature on infinite or semi-infinite intervals (`quad_qagi`).
pub fn quad_qagi_f64<F>(
    mut f: F,
    bounds: QagiBounds,
    epsrel: f64,
    epsabs: f64,
    limit: usize,
) -> (f64, f64, usize, i32)
where
    F: FnMut(f64) -> Option<f64>,
{
    quad_qags_f64(
        |t| {
            if t <= 1e-300 {
                return Some(0.0);
            }
            let u = (1.0 - t) / t;
            let jac = 1.0 / (t * t);
            let val = match bounds {
                QagiBounds::ToPosInf(a) => f(a + u)? * jac,
                QagiBounds::FromNegInf(b) => f(b - u)? * jac,
                QagiBounds::BothInf => (f(u)? + f(-u)?) * jac,
            };
            if val.is_finite() {
                Some(val)
            } else {
                Some(0.0)
            }
        },
        0.0,
        1.0,
        epsrel,
        epsabs,
        limit,
    )
}

/// Cauchy principal-value quadrature `P.V. ∫_a^b f(x) / (x - c) dx` (`quad_qawc`).
pub fn quad_qawc_f64<F>(
    mut f: F,
    c: f64,
    a: f64,
    b: f64,
    epsrel: f64,
    epsabs: f64,
    limit: usize,
) -> (f64, f64, usize, i32)
where
    F: FnMut(f64) -> Option<f64>,
{
    if a == b {
        return (0.0, 0.0, 0, 0);
    }
    let sign = if b < a { -1.0 } else { 1.0 };
    let (lo, hi) = if b < a { (b, a) } else { (a, b) };
    if c <= lo || c >= hi {
        let (v, e, n, code) = quad_qags_f64(
            |x| {
                let d = x - c;
                if d.abs() <= 1e-300 {
                    return None;
                }
                Some(f(x)? / d)
            },
            lo,
            hi,
            epsrel,
            epsabs,
            limit,
        );
        return (sign * v, e, n, code);
    }
    let delta = (c - lo).min(hi - c);
    let (mut val, mut err, mut neval, mut code) = quad_qags_f64(
        |t| {
            if t <= 1e-14 {
                let h = 1e-7 * delta.max(1.0);
                let fp = f(c + h)?;
                let fm = f(c - h)?;
                return Some((fp - fm) / h);
            }
            let fp = f(c + t)?;
            let fm = f(c - t)?;
            Some((fp - fm) / t)
        },
        0.0,
        delta,
        epsrel,
        epsabs,
        limit,
    );
    if c - delta > lo {
        let (tv, te, tn, tc) = quad_qags_f64(
            |x| Some(f(x)? / (x - c)),
            lo,
            c - delta,
            epsrel,
            epsabs,
            limit,
        );
        val += tv;
        err += te;
        neval += tn;
        if tc != 0 && code == 0 {
            code = tc;
        }
    }
    if c + delta < hi {
        let (tv, te, tn, tc) = quad_qags_f64(
            |x| Some(f(x)? / (x - c)),
            c + delta,
            hi,
            epsrel,
            epsabs,
            limit,
        );
        val += tv;
        err += te;
        neval += tn;
        if tc != 0 && code == 0 {
            code = tc;
        }
    }
    (sign * val, err, neval, code)
}

/// Oscillatory quadrature `∫_a^b f(x) * trig(omega * x) dx` (`quad_qawo`).
#[allow(clippy::too_many_arguments)]
pub fn quad_qawo_f64<F>(
    mut f: F,
    a: f64,
    b: f64,
    omega: f64,
    is_sin: bool,
    epsrel: f64,
    epsabs: f64,
    limit: usize,
) -> (f64, f64, usize, i32)
where
    F: FnMut(f64) -> Option<f64>,
{
    if a == b {
        return (0.0, 0.0, 0, 0);
    }
    let sign = if b < a { -1.0 } else { 1.0 };
    let (lo, hi) = if b < a { (b, a) } else { (a, b) };
    let mut g = |x: f64| {
        let fx = f(x)?;
        let w = if is_sin {
            (omega * x).sin()
        } else {
            (omega * x).cos()
        };
        Some(fx * w)
    };
    if (omega * (hi - lo)).abs() <= 4.0 * std::f64::consts::PI || omega == 0.0 {
        let (v, e, n, c) = quad_qags_f64(&mut g, lo, hi, epsrel, epsabs, limit);
        return (sign * v, e, n, c);
    }
    let h = std::f64::consts::PI / omega.abs();
    let panels = (((hi - lo) / h).ceil() as usize).clamp(1, limit.max(1));
    let step = (hi - lo) / (panels as f64);
    let mut total_v = 0.0;
    let mut total_e = 0.0;
    let mut total_n = 0usize;
    let mut code = 0i32;
    for k in 0..panels {
        if crate::cancel::is_cancelled() {
            code = 1;
            break;
        }
        let x0 = lo + (k as f64) * step;
        let x1 = if k + 1 == panels {
            hi
        } else {
            lo + ((k + 1) as f64) * step
        };
        let (v, e, n, c) = quad_qags_f64(&mut g, x0, x1, epsrel, epsabs, 32);
        total_v += v;
        total_e += e;
        total_n += n;
        if c != 0 && code == 0 {
            code = c;
        }
    }
    (sign * total_v, total_e, total_n, code)
}

/// Wynn's epsilon algorithm for accelerating alternating series partial sums.
fn wynn_epsilon(partial_sums: &[f64]) -> (f64, f64) {
    let n = partial_sums.len();
    if n == 0 {
        return (0.0, f64::NAN);
    }
    if n == 1 {
        return (partial_sums[0], partial_sums[0].abs());
    }
    let mut prev = vec![0.0; n];
    let mut cur = partial_sums.to_vec();
    let mut best = cur[n - 1];
    let mut best_err = (cur[n - 1] - cur[n - 2]).abs();
    for k in 1..n {
        let len = n - k;
        let mut next = vec![0.0; len];
        for i in 0..len {
            let diff = cur[i + 1] - cur[i];
            if diff.abs() <= 1e-300 {
                next[i] = cur[i + 1];
            } else {
                next[i] = prev[i + 1] + 1.0 / diff;
            }
        }
        if k % 2 == 0 {
            let cand = next[len - 1];
            if cand.is_finite() {
                let err = (cand - best).abs();
                if err < best_err || !best.is_finite() {
                    best = cand;
                    best_err = err;
                }
            }
        }
        prev = cur;
        cur = next;
    }
    (best, best_err)
}

/// Semi-infinite Fourier quadrature `∫_a^∞ f(x) * trig(omega * x) dx` (`quad_qawf`).
pub fn quad_qawf_f64<F>(
    mut f: F,
    a: f64,
    omega: f64,
    is_sin: bool,
    epsabs: f64,
    limit: usize,
) -> (f64, f64, usize, i32)
where
    F: FnMut(f64) -> Option<f64>,
{
    if omega == 0.0 {
        if is_sin {
            return (0.0, 0.0, 0, 0);
        }
        return quad_qagi_f64(f, QagiBounds::ToPosInf(a), 1e-8, epsabs, limit);
    }
    let h = std::f64::consts::PI / omega.abs();
    let mut g = |x: f64| {
        let fx = f(x)?;
        let w = if is_sin {
            (omega * x).sin()
        } else {
            (omega * x).cos()
        };
        Some(fx * w)
    };
    let mut partials = Vec::new();
    let mut acc = 0.0;
    let mut neval = 0usize;
    let mut best_val = 0.0;
    let mut best_err = f64::INFINITY;
    let tol = epsabs.max(1e-10);
    let max_k = limit.clamp(8, 48);
    for k in 0..max_k {
        if crate::cancel::is_cancelled() {
            return (best_val, best_err, neval, 1);
        }
        let x0 = a + (k as f64) * h;
        let x1 = a + ((k + 1) as f64) * h;
        let (vk, _ek, nk, _ck) = quad_qags_f64(&mut g, x0, x1, 1e-10, 0.0, 64);
        if !vk.is_finite() {
            break;
        }
        acc += vk;
        neval += nk;
        partials.push(acc);
        if partials.len() >= 4 {
            let (est, err) = wynn_epsilon(&partials);
            if est.is_finite() {
                best_val = est;
                best_err = err;
                if k >= 6 && err <= tol {
                    return (best_val, best_err, neval, 0);
                }
            }
        } else {
            best_val = acc;
        }
    }
    let code = if best_err <= tol { 0 } else { 1 };
    (best_val, best_err, neval, code)
}

/// Endpoint-weighted quadrature `∫_a^b f(x) * (x-a)^alpha * (b-x)^beta * w_log(x) dx` (`quad_qaws`).
#[allow(clippy::too_many_arguments)]
pub fn quad_qaws_f64<F>(
    mut f: F,
    a: f64,
    b: f64,
    alpha: f64,
    beta: f64,
    wfun: i32,
    epsrel: f64,
    epsabs: f64,
    limit: usize,
) -> (f64, f64, usize, i32)
where
    F: FnMut(f64) -> Option<f64>,
{
    if a == b {
        return (0.0, 0.0, 0, 0);
    }
    quad_qags_f64(
        |x| {
            let dx = x - a;
            let db = b - x;
            if dx <= 0.0 || db <= 0.0 {
                return Some(0.0);
            }
            let w_alg = dx.powf(alpha) * db.powf(beta);
            let w_log = match wfun {
                2 => dx.ln(),
                3 => db.ln(),
                4 => dx.ln() * db.ln(),
                _ => 1.0,
            };
            let val = f(x)? * w_alg * w_log;
            if val.is_finite() {
                Some(val)
            } else {
                Some(0.0)
            }
        },
        a,
        b,
        epsrel,
        epsabs,
        limit,
    )
}
