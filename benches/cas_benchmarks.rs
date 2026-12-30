//! Criterion benchmarks for `maxima-rs` across the 6 core Phase F10 domains:
//! polynomial factoring, symbolic integration, limits, Taylor series,
//! 6x6 exact Bareiss Hilbert determinant, ODE solving, and 1024-point FFT.

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use sym_core::eval::Session;
use sym_core::expr::Expr;
use sym_core::matrix::{Matrix, determinant};
use sym_core::share::fft;

fn bench_factor(c: &mut Criterion) {
    let mut s = Session::new();
    c.bench_function("factor_bivariate_deg6", |b| {
        b.iter(|| black_box(s.eval_str("factor((x+y+1)^6 - (x-y)^6)")))
    });
}

fn bench_integrate(c: &mut Criterion) {
    let mut s = Session::new();
    c.bench_function("integrate_x3_exp_sin", |b| {
        b.iter(|| black_box(s.eval_str("integrate(x^3 * exp(2*x) * sin(x), x)")))
    });
}

fn bench_limit(c: &mut Criterion) {
    let mut s = Session::new();
    c.bench_function("limit_sin_taylor_x5", |b| {
        b.iter(|| black_box(s.eval_str("limit((sin(x) - x + x^3/6)/x^5, x, 0)")))
    });
}

fn bench_taylor(c: &mut Criterion) {
    let mut s = Session::new();
    c.bench_function("taylor_tan_15", |b| {
        b.iter(|| black_box(s.eval_str("taylor(tan(x), x, 0, 15)")))
    });
}

fn bench_bareiss_det(c: &mut Criterion) {
    let mut data = Vec::with_capacity(6);
    for i in 1..=6i64 {
        let mut row = Vec::with_capacity(6);
        for j in 1..=6i64 {
            row.push(Expr::frac(1, i + j - 1));
        }
        data.push(row);
    }
    let m = Matrix::new(data).expect("6x6 Hilbert matrix");
    c.bench_function("bareiss_det_hilbert_6x6", |b| {
        b.iter(|| black_box(determinant(&m)))
    });
}

fn bench_ode2(c: &mut Criterion) {
    let mut s = Session::new();
    c.bench_function("ode2_second_order_sin", |b| {
        b.iter(|| black_box(s.eval_str("ode2('diff(y,x,2) + 4*y = sin(3*x), y, x)")))
    });
}

fn bench_fft_1024(c: &mut Criterion) {
    let sig: Vec<(f64, f64)> = (0..1024)
        .map(|k| ((k as f64 * 0.13).sin(), (k as f64 * 0.07).cos()))
        .collect();
    c.bench_function("fft_1024_radix2", |b| b.iter(|| black_box(fft(&sig))));
}

criterion_group!(
    benches,
    bench_factor,
    bench_integrate,
    bench_limit,
    bench_taylor,
    bench_bareiss_det,
    bench_ode2,
    bench_fft_1024
);
criterion_main!(benches);
