//! Integration tests for Phase F10.3 pure-Rust numerical `share/` packages:
//! `quad_qagp`, `rk` / `dlsode`, `distrib` / `stats`, and `fft` / `inverse_fft`.

use sym_core::eval::{Session, Value};
use sym_core::share::{
    dlsode_bdf, fft, inverse_fft, quad_qagp_f64, rk4_fixed, rk45_adaptive, stats,
};

#[test]
fn quad_qagp_handles_interior_singularity() {
    // Integral of |x - 0.3|^(-1/2) on [0, 1] = 2*sqrt(0.3) + 2*sqrt(0.7)
    let expected = 2.0 * (0.3f64.sqrt() + 0.7f64.sqrt());
    let (res, err, neval, code) = quad_qagp_f64(
        |x| {
            let d = (x - 0.3).abs();
            if d == 0.0 { None } else { Some(d.powf(-0.5)) }
        },
        0.0,
        1.0,
        &[0.3],
        1e-8,
        1e-10,
        400,
    );
    assert_eq!(
        code, 0,
        "expected clean convergence, got code {code}, err {err}"
    );
    assert!(neval > 0);
    assert!(
        (res - expected).abs() < 1e-6,
        "expected {expected}, got {res} (err {err})"
    );
}

#[test]
fn odepack_rk_harmonic_and_dlsode_stiff() {
    // Harmonic oscillator: y0' = y1, y1' = -y0, y(0) = [1, 0] => [cos(t), -sin(t)]
    let rows =
        rk4_fixed(|_t, y| vec![y[1], -y[0]], &[1.0, 0.0], 0.0, 1.0, 0.01, 500).expect("rk4_fixed");
    let last = rows.last().expect("non-empty rows");
    assert!((last[0] - 1.0).abs() < 1e-12);
    assert!((last[1] - 1.0f64.cos()).abs() < 1e-7);
    assert!((last[2] + 1.0f64.sin()).abs() < 1e-7);

    // Adaptive RK45
    let rows45 = rk45_adaptive(
        |_t, y| vec![y[1], -y[0]],
        &[1.0, 0.0],
        0.0,
        2.0,
        1e-9,
        1e-11,
        2000,
    )
    .expect("rk45_adaptive");
    let last45 = rows45.last().expect("non-empty");
    assert!((last45[1] - 2.0f64.cos()).abs() < 1e-7);

    // Stiff decay: y' = -1000*(y - cos(t)) - sin(t), y(0) = 1 => y(t) = cos(t)
    let stiff = dlsode_bdf(
        |t, y| vec![-1000.0 * (y[0] - t.cos()) - t.sin()],
        &[1.0],
        &[0.0, 0.5, 1.0, 1.5],
        1e-6,
        1e-8,
        5000,
    )
    .expect("dlsode_bdf stiff");
    for row in stiff {
        assert!(
            (row[1] - row[0].cos()).abs() < 1e-3,
            "stiff drift at t={}: got {}, expected {}",
            row[0],
            row[1],
            row[0].cos()
        );
    }

    // Evaluator `rk` check
    let mut s = Session::new();
    let v = s
        .eval_str("rk([y, -x], [x, y], [1, 0], [t, 0, 0.5, 0.1])")
        .expect("rk eval");
    assert!(matches!(v, Value::List(ref rs) if rs.len() == 6));
}

#[test]
fn stats_distributions_and_descriptive_metrics() {
    // Normal roundtrip: quantile(cdf(x)) == x to < 1e-12
    for x in [-3.5, -1.96, -0.5, 0.0, 0.5, 1.96, 3.5] {
        let p = stats::cdf_normal(x, 0.0, 1.0);
        let q = stats::quantile_normal(p, 0.0, 1.0).expect("quantile_normal");
        assert!((q - x).abs() < 1e-11, "x={x}, p={p}, q={q}");
    }
    assert!((stats::cdf_normal(1.959963984540054, 0.0, 1.0) - 0.975).abs() < 1e-10);
    assert!((stats::cdf_chi2(3.841458820694124, 1.0) - 0.95).abs() < 1e-6);
    assert!((stats::cdf_student_t(0.0, 10.0) - 0.5).abs() < 1e-12);
    assert!((stats::pdf_poisson(0, 2.0) - (-2.0f64).exp()).abs() < 1e-12);
    assert!((stats::cdf_binomial(10, 10, 0.4) - 1.0).abs() < 1e-12);

    let xs = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
    assert!((stats::mean(&xs).unwrap_or(0.0) - 5.0).abs() < 1e-12);
    assert!((stats::var_pop(&xs).unwrap_or(0.0) - 4.0).abs() < 1e-12);
    assert!((stats::std_pop(&xs).unwrap_or(0.0) - 2.0).abs() < 1e-12);
    assert!((stats::median(&xs).unwrap_or(0.0) - 4.5).abs() < 1e-12);
    assert!((stats::cor(&xs, &xs).unwrap_or(0.0) - 1.0).abs() < 1e-12);

    let mut s = Session::new();
    let m = s
        .eval_str("mean([2, 4, 4, 4, 5, 5, 7, 9])")
        .expect("mean eval");
    assert!((m.as_f64().unwrap_or(0.0) - 5.0).abs() < 1e-12);
}

#[test]
fn fft_radix2_and_bluestein_roundtrip_and_parseval() {
    for n in [16usize, 13usize] {
        let input: Vec<(f64, f64)> = (0..n)
            .map(|k| ((k as f64 * 0.7).sin(), (k as f64 * 0.3).cos()))
            .collect();
        let freq = fft(&input);
        let back = inverse_fft(&freq);
        for (orig, rec) in input.iter().zip(back.iter()) {
            assert!(
                (orig.0 - rec.0).abs() < 1e-11 && (orig.1 - rec.1).abs() < 1e-11,
                "FFT roundtrip mismatch for N={n}: {orig:?} vs {rec:?}"
            );
        }
        // Parseval identity for Maxima's (1/N) forward FFT:
        // sum |X_j|^2 == N * sum |Y_k|^2
        let e_time: f64 = input.iter().map(|v| v.0 * v.0 + v.1 * v.1).sum();
        let e_freq: f64 = freq.iter().map(|v| v.0 * v.0 + v.1 * v.1).sum();
        assert!(
            (e_time - (n as f64) * e_freq).abs() < 1e-10,
            "Parseval failed for N={n}: {e_time} vs {}",
            (n as f64) * e_freq
        );
    }

    let mut s = Session::new();
    let v = s
        .eval_str("inverse_fft(fft([1, 2, 3, 4]))")
        .expect("fft eval");
    assert!(matches!(v, Value::List(ref xs) if xs.len() == 4));
}
