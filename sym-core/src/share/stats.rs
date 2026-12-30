//! Probability distributions and descriptive statistics matching Maxima's
//! `share/distrib/` and `share/descriptive/`.
//!
//! All routines are 100% pure Rust using `f64` precision and existing `specfn`
//! gamma/error functions where available.

use std::f64::consts::{PI, SQRT_2};

/// Error function `erf(x)` (Abramowitz & Stegun 7.1.26, max error < 1.5e-7; refined via series/CF).
pub fn erf_f64(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    if ax < 3.5 {
        // Convergent power series: erf(x) = (2/sqrt(pi)) * e^(-x^2) * sum x^(2k+1)/( (2k+1)!! / 2^k )
        let mut sum = ax;
        let mut term = ax;
        for k in 1..200 {
            term *= (2.0 * ax * ax) / (2.0 * k as f64 + 1.0);
            sum += term;
            if term <= sum * 1e-16 {
                break;
            }
        }
        let val = (2.0 / PI.sqrt()) * (-ax * ax).exp() * sum;
        sign * val.clamp(0.0, 1.0)
    } else {
        sign * (1.0 - erfc_cf_pos(ax))
    }
}

fn erfc_cf_pos(x: f64) -> f64 {
    // Continued fraction for erfc(x) for large x >= 1
    let mut b = x + 0.5;
    let mut c = 1.0 / 1e-300;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..100 {
        let a = -(i as f64) * (i as f64 - 0.5);
        b += 2.0;
        d = a * d + b;
        if d.abs() < 1e-300 {
            d = 1e-300;
        }
        c = b + a / c;
        if c.abs() < 1e-300 {
            c = 1e-300;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    (-x * x).exp() / PI.sqrt() * h
}

/// Natural log of the Gamma function `ln(Gamma(x))` for `x > 0` (Lanczos approximation).
pub fn lgamma_f64(x: f64) -> f64 {
    const COEFFS: [f64; 9] = [
        0.9999999999998099,
        676.5203681218851,
        -1259.1392167224028,
        771.3234287776531,
        -176.6150291621406,
        12.507343278686905,
        -0.13857109526572012,
        9.984369578019572e-6,
        1.5056327351493116e-7,
    ];
    if x < 0.5 {
        return PI.ln() - (PI * x).sin().abs().ln() - lgamma_f64(1.0 - x);
    }
    let xm1 = x - 1.0;
    let mut sum = COEFFS[0];
    for (i, &c) in COEFFS.iter().enumerate().skip(1) {
        sum += c / (xm1 + i as f64);
    }
    let t = xm1 + 7.5;
    0.5 * (2.0 * PI).ln() + (xm1 + 0.5) * t.ln() - t + sum.ln()
}

/// Regularized lower incomplete gamma `P(a, x)` (`a > 0, x >= 0`).
pub fn gamma_p_f64(a: f64, x: f64) -> f64 {
    if x <= 0.0 || a <= 0.0 {
        return 0.0;
    }
    if x < a + 1.0 {
        let mut ap = a;
        let mut sum = 1.0 / a;
        let mut del = sum;
        for _ in 0..500 {
            ap += 1.0;
            del *= x / ap;
            sum += del;
            if del.abs() <= sum.abs() * 1e-15 {
                break;
            }
        }
        (sum * (-x + a * x.ln() - lgamma_f64(a)).exp()).clamp(0.0, 1.0)
    } else {
        // Continued fraction for Q(a, x) = 1 - P(a, x)
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / 1e-300;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..500 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < 1e-300 {
                d = 1e-300;
            }
            c = b + an / c;
            if c.abs() < 1e-300 {
                c = 1e-300;
            }
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1e-15 {
                break;
            }
        }
        let q = ((-x + a * x.ln() - lgamma_f64(a)).exp() * h).clamp(0.0, 1.0);
        (1.0 - q).clamp(0.0, 1.0)
    }
}

/// Regularized incomplete beta function `I_x(a, b)` (`a > 0, b > 0, 0 <= x <= 1`).
pub fn beta_inc_f64(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let bt =
        (lgamma_f64(a + b) - lgamma_f64(a) - lgamma_f64(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        (bt * betacf(a, b, x) / a).clamp(0.0, 1.0)
    } else {
        (1.0 - bt * betacf(b, a, 1.0 - x) / b).clamp(0.0, 1.0)
    }
}

fn betacf(a: f64, b: f64, x: f64) -> f64 {
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < 1e-300 {
        d = 1e-300;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..400 {
        let mf = m as f64;
        let m2 = 2.0 * mf;
        let aa = mf * (b - mf) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < 1e-300 {
            d = 1e-300;
        }
        c = 1.0 + aa / c;
        if c.abs() < 1e-300 {
            c = 1e-300;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa2 = -(a + mf) * (qab + mf) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa2 * d;
        if d.abs() < 1e-300 {
            d = 1e-300;
        }
        c = 1.0 + aa2 / c;
        if c.abs() < 1e-300 {
            c = 1e-300;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h
}

/// Bracketed bisection/secant quantile inverter for strictly monotone CDFs.
fn invert_cdf<F>(mut cdf: F, p: f64, mut lo: f64, mut hi: f64) -> Option<f64>
where
    F: FnMut(f64) -> f64,
{
    if !(0.0..=1.0).contains(&p) || !p.is_finite() {
        return None;
    }
    for _ in 0..80 {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if cdf(hi) >= p {
            break;
        }
        hi = hi * 2.0 + 1.0;
    }
    for _ in 0..80 {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if cdf(lo) <= p {
            break;
        }
        lo = lo * 2.0 - 1.0;
    }
    for _ in 0..120 {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let mid = 0.5 * (lo + hi);
        let cm = cdf(mid);
        if (cm - p).abs() <= 1e-14 || (hi - lo).abs() <= 1e-14 * (1.0 + mid.abs()) {
            return Some(mid);
        }
        if cm < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}

// ── Normal distribution ─────────────────────────────────────────────────────

pub fn pdf_normal(x: f64, mu: f64, sigma: f64) -> f64 {
    let z = (x - mu) / sigma;
    (-0.5 * z * z).exp() / (sigma * (2.0 * PI).sqrt())
}

pub fn cdf_normal(x: f64, mu: f64, sigma: f64) -> f64 {
    0.5 * (1.0 + erf_f64((x - mu) / (sigma * SQRT_2)))
}

/// Normal quantile (Acklam rational approximation + Halley refinement to `< 1e-14`).
pub fn quantile_normal(p: f64, mu: f64, sigma: f64) -> Option<f64> {
    if p <= 0.0 || p >= 1.0 || sigma <= 0.0 || !p.is_finite() {
        return None;
    }
    const A: [f64; 6] = [
        -3.969683028665376e1,
        2.209460984245205e2,
        -2.759285104469687e2,
        1.383_577_518_672_69e2,
        -3.066479806614716e1,
        2.506628277459239e0,
    ];
    const B: [f64; 5] = [
        -5.447609879822406e1,
        1.615858368580409e2,
        -1.556989798598866e2,
        6.680131188771972e1,
        -1.328068155288572e1,
    ];
    const C: [f64; 6] = [
        -7.784894002430293e-3,
        -3.223964580411365e-1,
        -2.400758277161838e0,
        -2.549732539343734e0,
        4.374664141464968e0,
        2.938163982698783e0,
    ];
    const D: [f64; 4] = [
        7.784695709041462e-3,
        3.224671290700398e-1,
        2.445134137142996e0,
        3.754408661907416e0,
    ];
    let p_low = 0.02425;
    let p_high = 1.0 - p_low;
    let mut z = if p < p_low {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= p_high {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    };
    // Halley refinement
    for _ in 0..4 {
        let e = cdf_normal(z, 0.0, 1.0) - p;
        let u = e / pdf_normal(z, 0.0, 1.0);
        z -= u / (1.0 + 0.5 * z * u);
    }
    Some(mu + sigma * z)
}

// ── Chi-squared, Student-t, F, Exponential, Gamma, Beta, Uniform ────────────

pub fn pdf_chi2(x: f64, df: f64) -> f64 {
    if x <= 0.0 || df <= 0.0 {
        return 0.0;
    }
    let k2 = 0.5 * df;
    ((k2 - 1.0) * x.ln() - 0.5 * x - k2 * 2.0f64.ln() - lgamma_f64(k2)).exp()
}

pub fn cdf_chi2(x: f64, df: f64) -> f64 {
    gamma_p_f64(0.5 * df, 0.5 * x)
}

pub fn quantile_chi2(p: f64, df: f64) -> Option<f64> {
    if p <= 0.0 || p >= 1.0 || df <= 0.0 {
        return None;
    }
    invert_cdf(|x| cdf_chi2(x, df), p, 0.0, df.max(1.0) * 2.0)
}

pub fn pdf_student_t(x: f64, df: f64) -> f64 {
    if df <= 0.0 {
        return 0.0;
    }
    let c = (lgamma_f64(0.5 * (df + 1.0)) - lgamma_f64(0.5 * df) - 0.5 * (df * PI).ln()).exp();
    c * (1.0 + x * x / df).powf(-0.5 * (df + 1.0))
}

pub fn cdf_student_t(x: f64, df: f64) -> f64 {
    let t2 = x * x;
    let ib = beta_inc_f64(0.5 * df, 0.5, df / (df + t2));
    if x >= 0.0 { 1.0 - 0.5 * ib } else { 0.5 * ib }
}

pub fn quantile_student_t(p: f64, df: f64) -> Option<f64> {
    if p <= 0.0 || p >= 1.0 || df <= 0.0 {
        return None;
    }
    invert_cdf(|x| cdf_student_t(x, df), p, -10.0, 10.0)
}

pub fn pdf_f(x: f64, m: f64, n: f64) -> f64 {
    if x <= 0.0 || m <= 0.0 || n <= 0.0 {
        return 0.0;
    }
    let lnum = 0.5 * m * m.ln() + 0.5 * n * n.ln() + (0.5 * m - 1.0) * x.ln();
    let lden = 0.5 * (m + n) * (m * x + n).ln() + lgamma_f64(0.5 * m) + lgamma_f64(0.5 * n)
        - lgamma_f64(0.5 * (m + n));
    (lnum - lden).exp()
}

pub fn cdf_f(x: f64, m: f64, n: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    beta_inc_f64(0.5 * m, 0.5 * n, (m * x) / (m * x + n))
}

pub fn pdf_exp(x: f64, lambda: f64) -> f64 {
    if x < 0.0 || lambda <= 0.0 {
        0.0
    } else {
        lambda * (-lambda * x).exp()
    }
}

pub fn cdf_exp(x: f64, lambda: f64) -> f64 {
    if x < 0.0 || lambda <= 0.0 {
        0.0
    } else {
        1.0 - (-lambda * x).exp()
    }
}

pub fn pdf_gamma(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 || a <= 0.0 || b <= 0.0 {
        return 0.0;
    }
    ((a - 1.0) * x.ln() - x / b - a * b.ln() - lgamma_f64(a)).exp()
}

pub fn cdf_gamma(x: f64, a: f64, b: f64) -> f64 {
    gamma_p_f64(a, x / b)
}

pub fn pdf_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 || a <= 0.0 || b <= 0.0 {
        return 0.0;
    }
    (lgamma_f64(a + b) - lgamma_f64(a) - lgamma_f64(b)
        + (a - 1.0) * x.ln()
        + (b - 1.0) * (1.0 - x).ln())
    .exp()
}

pub fn cdf_beta(x: f64, a: f64, b: f64) -> f64 {
    beta_inc_f64(a, b, x)
}

// ── Discrete distributions: Poisson & Binomial ──────────────────────────────

pub fn pdf_poisson(k: u64, lambda: f64) -> f64 {
    if lambda <= 0.0 {
        return if k == 0 { 1.0 } else { 0.0 };
    }
    (k as f64 * lambda.ln() - lambda - lgamma_f64(k as f64 + 1.0)).exp()
}

pub fn cdf_poisson(k: u64, lambda: f64) -> f64 {
    if lambda <= 0.0 {
        return 1.0;
    }
    let mut s = 0.0;
    for i in 0..=k {
        s += pdf_poisson(i, lambda);
    }
    s.clamp(0.0, 1.0)
}

pub fn pdf_binomial(k: u64, n: u64, p: f64) -> f64 {
    if k > n || !(0.0..=1.0).contains(&p) {
        return 0.0;
    }
    if p == 0.0 {
        return if k == 0 { 1.0 } else { 0.0 };
    }
    if p == 1.0 {
        return if k == n { 1.0 } else { 0.0 };
    }
    let log_comb =
        lgamma_f64(n as f64 + 1.0) - lgamma_f64(k as f64 + 1.0) - lgamma_f64((n - k) as f64 + 1.0);
    (log_comb + k as f64 * p.ln() + (n - k) as f64 * (1.0 - p).ln()).exp()
}

pub fn cdf_binomial(k: u64, n: u64, p: f64) -> f64 {
    if k >= n {
        return 1.0;
    }
    let mut s = 0.0;
    for i in 0..=k {
        s += pdf_binomial(i, n, p);
    }
    s.clamp(0.0, 1.0)
}

// ── Descriptive statistics ──────────────────────────────────────────────────

pub fn mean(xs: &[f64]) -> Option<f64> {
    if xs.is_empty() {
        None
    } else {
        Some(xs.iter().sum::<f64>() / xs.len() as f64)
    }
}

/// Population variance (`1/n`).
pub fn var_pop(xs: &[f64]) -> Option<f64> {
    let m = mean(xs)?;
    Some(xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / xs.len() as f64)
}

/// Sample variance (`1/(n-1)`).
pub fn var_sample(xs: &[f64]) -> Option<f64> {
    if xs.len() < 2 {
        return None;
    }
    let m = mean(xs)?;
    Some(xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (xs.len() - 1) as f64)
}

pub fn std_pop(xs: &[f64]) -> Option<f64> {
    var_pop(xs).map(f64::sqrt)
}

pub fn std_sample(xs: &[f64]) -> Option<f64> {
    var_sample(xs).map(f64::sqrt)
}

pub fn median(xs: &[f64]) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len();
    if n % 2 == 1 {
        Some(s[n / 2])
    } else {
        Some(0.5 * (s[n / 2 - 1] + s[n / 2]))
    }
}

pub fn quantile(xs: &[f64], p: f64) -> Option<f64> {
    if xs.is_empty() || !(0.0..=1.0).contains(&p) {
        return None;
    }
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let pos = p * (s.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    Some(s[lo] * (1.0 - frac) + s[hi] * frac)
}

pub fn skewness(xs: &[f64]) -> Option<f64> {
    let m = mean(xs)?;
    let sd = std_pop(xs)?;
    if sd == 0.0 {
        return None;
    }
    Some(xs.iter().map(|x| ((x - m) / sd).powi(3)).sum::<f64>() / xs.len() as f64)
}

pub fn kurtosis(xs: &[f64]) -> Option<f64> {
    let m = mean(xs)?;
    let sd = std_pop(xs)?;
    if sd == 0.0 {
        return None;
    }
    Some(xs.iter().map(|x| ((x - m) / sd).powi(4)).sum::<f64>() / xs.len() as f64 - 3.0)
}

pub fn cov_pop(xs: &[f64], ys: &[f64]) -> Option<f64> {
    if xs.is_empty() || xs.len() != ys.len() {
        return None;
    }
    let mx = mean(xs)?;
    let my = mean(ys)?;
    Some(
        xs.iter()
            .zip(ys.iter())
            .map(|(x, y)| (x - mx) * (y - my))
            .sum::<f64>()
            / xs.len() as f64,
    )
}

pub fn cov_sample(xs: &[f64], ys: &[f64]) -> Option<f64> {
    if xs.len() < 2 || xs.len() != ys.len() {
        return None;
    }
    let mx = mean(xs)?;
    let my = mean(ys)?;
    Some(
        xs.iter()
            .zip(ys.iter())
            .map(|(x, y)| (x - mx) * (y - my))
            .sum::<f64>()
            / (xs.len() - 1) as f64,
    )
}

pub fn cor(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let c = cov_pop(xs, ys)?;
    let sx = std_pop(xs)?;
    let sy = std_pop(ys)?;
    if sx == 0.0 || sy == 0.0 {
        return None;
    }
    Some(c / (sx * sy))
}
