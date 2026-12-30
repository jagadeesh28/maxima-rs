//! Unified QUADPACK numerical quadrature routines (pure Rust).
//!
//! Re-exports the F09 adaptive Gauss-Kronrod routines from `crate::solve::roots_num`
//! and adds [`quad_qagp`] for integrands with known interior singularities.

pub use crate::solve::roots_num::{
    quad_qag_f64, quad_qagi_f64, quad_qags_f64, quad_qawc_f64, quad_qawf_f64, quad_qawo_f64,
    quad_qaws_f64,
};

/// Adaptive Gauss-Kronrod quadrature with user-specified interior singularity `points`
/// (`quad_qagp`). Splits `[a, b]` at each strictly interior breakpoint, integrates each
/// subinterval with [`quad_qags_f64`], and sums the estimates and error bounds.
///
/// Returns `(result, abserr, neval, error_code)`.
pub fn quad_qagp_f64<F>(
    mut f: F,
    a: f64,
    b: f64,
    points: &[f64],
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

    let mut breaks: Vec<f64> = vec![lo];
    for &p in points {
        if p.is_finite() && p > lo && p < hi {
            breaks.push(p);
        }
    }
    breaks.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    breaks.dedup_by(|x, y| (*x - *y).abs() <= 1e-15 * (1.0 + x.abs()));
    breaks.push(hi);

    let n_seg = breaks.len().saturating_sub(1).max(1);
    let sub_abs = epsabs / (n_seg as f64);
    let sub_limit = (limit / n_seg).max(20);

    let mut total_res = 0.0;
    let mut total_err = 0.0;
    let mut total_neval = 0usize;
    let mut worst_code = 0i32;

    for w in breaks.windows(2) {
        if crate::cancel::is_cancelled() {
            worst_code = 1;
            break;
        }
        let (r, e, n, code) = quad_qags_f64(&mut f, w[0], w[1], epsrel, sub_abs, sub_limit);
        if !r.is_finite() {
            return (f64::NAN, f64::NAN, total_neval + n, code.max(5));
        }
        total_res += r;
        total_err += e;
        total_neval += n;
        if code > worst_code {
            worst_code = code;
        }
    }
    (sign * total_res, total_err, total_neval, worst_code)
}
