//! Pure-Rust radix-2 Cooley-Tukey and Bluestein chirp-z FFT matching Maxima's
//! `share/numeric/fftpack5.lisp` convention:
//! - Forward `fft(x)`: `Y_k = (1/N) * sum_{j=0}^{N-1} X_j * exp(+2*pi*i*j*k/N)`
//! - Inverse `inverse_fft(y)`: `X_j = sum_{k=0}^{N-1} Y_k * exp(-2*pi*i*j*k/N)`

use std::f64::consts::PI;

fn cmul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// Iterative radix-2 Cooley-Tukey FFT in place for power-of-two lengths.
/// When `forward` is `true`, uses `+i` exponent (unnormalized; caller scales by `1/N`).
pub fn fft_radix2_inplace(buf: &mut [(f64, f64)], forward: bool) {
    let n = buf.len();
    if n <= 1 || !n.is_power_of_two() {
        return;
    }
    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }
    let sign = if forward { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        if crate::cancel::is_cancelled() {
            return;
        }
        let ang = sign * 2.0 * PI / len as f64;
        let wlen = (ang.cos(), ang.sin());
        let half = len / 2;
        for i in (0..n).step_by(len) {
            let mut w = (1.0, 0.0);
            for k in 0..half {
                let u = buf[i + k];
                let v = cmul(buf[i + k + half], w);
                buf[i + k] = (u.0 + v.0, u.1 + v.1);
                buf[i + k + half] = (u.0 - v.0, u.1 - v.1);
                w = cmul(w, wlen);
            }
        }
        len <<= 1;
    }
}

/// Arbitrary-length DFT using Bluestein's chirp-z transform (unnormalized).
fn fft_bluestein_unnorm(input: &[(f64, f64)], forward: bool) -> Vec<(f64, f64)> {
    let n = input.len();
    if n <= 1 {
        return input.to_vec();
    }
    let m = (2 * n - 1).next_power_of_two();
    let sign = if forward { 1.0 } else { -1.0 };
    let mut chirp = Vec::with_capacity(n);
    for k in 0..n {
        let kk = ((k as u64 * k as u64) % (2 * n as u64)) as f64;
        let ang = sign * PI * kk / n as f64;
        chirp.push((ang.cos(), ang.sin()));
    }
    let mut a = vec![(0.0, 0.0); m];
    let mut b = vec![(0.0, 0.0); m];
    for k in 0..n {
        a[k] = cmul(input[k], (chirp[k].0, chirp[k].1));
        b[k] = (chirp[k].0, -chirp[k].1);
        if k > 0 {
            b[m - k] = b[k];
        }
    }
    fft_radix2_inplace(&mut a, true);
    fft_radix2_inplace(&mut b, true);
    for i in 0..m {
        a[i] = cmul(a[i], b[i]);
    }
    fft_radix2_inplace(&mut a, false);
    let inv_m = 1.0 / m as f64;
    (0..n)
        .map(|k| {
            let v = (a[k].0 * inv_m, a[k].1 * inv_m);
            cmul(v, chirp[k])
        })
        .collect()
}

/// Maxima-convention forward FFT: `Y_k = (1/N) * sum_j X_j * exp(+2*pi*i*j*k/N)`.
pub fn fft(input: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let n = input.len();
    if n == 0 {
        return Vec::new();
    }
    let mut out = if n.is_power_of_two() {
        let mut buf = input.to_vec();
        fft_radix2_inplace(&mut buf, true);
        buf
    } else {
        fft_bluestein_unnorm(input, true)
    };
    let scale = 1.0 / n as f64;
    for v in &mut out {
        v.0 *= scale;
        v.1 *= scale;
    }
    out
}

/// Maxima-convention inverse FFT: `X_j = sum_k Y_k * exp(-2*pi*i*j*k/N)`.
pub fn inverse_fft(input: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let n = input.len();
    if n == 0 {
        return Vec::new();
    }
    if n.is_power_of_two() {
        let mut buf = input.to_vec();
        fft_radix2_inplace(&mut buf, false);
        buf
    } else {
        fft_bluestein_unnorm(input, false)
    }
}

/// Real FFT returning the first `N/2 + 1` complex bins.
pub fn real_fft(input: &[f64]) -> Vec<(f64, f64)> {
    let c: Vec<(f64, f64)> = input.iter().map(|&x| (x, 0.0)).collect();
    let full = fft(&c);
    full.into_iter().take(input.len() / 2 + 1).collect()
}

/// Inverse real FFT reconstructing a real signal of length `out_len`.
pub fn inverse_real_fft(bins: &[(f64, f64)], out_len: usize) -> Vec<f64> {
    if out_len == 0 {
        return Vec::new();
    }
    let mut full = vec![(0.0, 0.0); out_len];
    for (k, &v) in bins.iter().enumerate() {
        if k < out_len {
            full[k] = v;
        }
        if k > 0 && k < out_len - k {
            full[out_len - k] = (v.0, -v.1);
        }
    }
    inverse_fft(&full).into_iter().map(|v| v.0).collect()
}
