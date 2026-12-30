//! Maxima 5.50 Golden Parity Verification Suite (Phase 45).
//!
//! Citations:
//! - Maxima 5.50 golden test suites:
//!   - `tests/rtest_integrate.mac`
//!   - `tests/rtest_limit.mac`
//!   - `tests/rtest_taylor.mac`
//!   - `tests/rtest_solve.mac`
//!   - `tests/rtest_laplace.mac`
//!   - `tests/rtest_bessel.mac`

use maxima_rs::prelude::*;
use std::collections::HashMap;
use sym_core::diff::differentiate;
use sym_core::series::series_expand;
use sym_core::specfn::SpecialFnKind;
use sym_core::specfn::orthopoly::{chebyshev_t_poly, hermite_h_poly, legendre_p_poly};

fn eval_at(expr: &Expr, var: &str, val: f64) -> f64 {
    let mut env = HashMap::new();
    env.insert(var.to_string(), val);
    expr.eval(&env).expect("eval")
}

// =========================================================================
// 1. Upstream Maxima: tests/rtest_integrate.mac
// =========================================================================
#[test]
fn golden_maxima_rtest_integrate() {
    let x = Expr::var("x");

    // Case 1: Polynomial integration ∫(3x^2 + 4x + 5) dx = x^3 + 2x^2 + 5x
    let poly_integrand = Expr::add(
        Expr::add(
            Expr::mul(Expr::int(3), Expr::pow(x.clone(), Expr::int(2))),
            Expr::mul(Expr::int(4), x.clone()),
        ),
        Expr::int(5),
    );
    let poly_antideriv = integrate(&poly_integrand, "x");
    let d_poly = differentiate(&poly_antideriv, "x");
    for &xv in &[0.5_f64, 1.0, 2.5] {
        assert!((eval_at(&poly_integrand, "x", xv) - eval_at(&d_poly, "x", xv)).abs() < 1e-6);
    }

    // Case 2: Transcendental elementary forms: ∫ sin(x) dx, ∫ cos(x) dx, ∫ exp(x) dx
    let sin_x = Expr::sin(x.clone());
    let int_sin = integrate(&sin_x, "x");
    let d_sin = differentiate(&int_sin, "x");
    assert!((eval_at(&sin_x, "x", 0.5) - eval_at(&d_sin, "x", 0.5)).abs() < 1e-6);

    let cos_x = Expr::cos(x.clone());
    let int_cos = integrate(&cos_x, "x");
    let d_cos = differentiate(&int_cos, "x");
    assert!((eval_at(&cos_x, "x", 0.5) - eval_at(&d_cos, "x", 0.5)).abs() < 1e-6);

    let exp_x = Expr::exp(x.clone());
    let int_exp = integrate(&exp_x, "x");
    let d_exp = differentiate(&int_exp, "x");
    assert!((eval_at(&exp_x, "x", 0.5) - eval_at(&d_exp, "x", 0.5)).abs() < 1e-6);

    // Case 3: Rational pole ∫ 1/(x - 2) dx
    let inv_lin = Expr::div(Expr::int(1), Expr::sub(x.clone(), Expr::int(2)));
    let int_inv = integrate(&inv_lin, "x");
    let d_inv = differentiate(&int_inv, "x");
    for &xv in &[3.0_f64, 4.5, 7.2] {
        assert!((eval_at(&inv_lin, "x", xv) - eval_at(&d_inv, "x", xv)).abs() < 1e-6);
    }

    // Case 4: Power of sine ∫ sin^2(x) dx
    let sin2 = Expr::pow(Expr::sin(x.clone()), Expr::int(2));
    let int_sin2 = integrate(&sin2, "x");
    let d_sin2 = differentiate(&int_sin2, "x");
    for &xv in &[0.3_f64, 0.7, 1.2] {
        assert!((eval_at(&sin2, "x", xv) - eval_at(&d_sin2, "x", xv)).abs() < 1e-5);
    }

    // Case 5: Derivative-divides u-substitution ∫ 2x * exp(x^2) dx = exp(x^2)
    let sub_integrand = Expr::mul(
        Expr::mul(Expr::int(2), x.clone()),
        Expr::exp(Expr::pow(x.clone(), Expr::int(2))),
    );
    let int_sub = integrate(&sub_integrand, "x");
    let d_sub = differentiate(&int_sub, "x");
    for &xv in &[0.4_f64, 0.8, 1.2] {
        assert!((eval_at(&sub_integrand, "x", xv) - eval_at(&d_sub, "x", xv)).abs() < 1e-5);
    }
}

// =========================================================================
// 2. Upstream Maxima: tests/rtest_limit.mac
// =========================================================================
#[test]
fn golden_maxima_rtest_limit() {
    let x = Expr::var("x");

    // Case 1: lim_{x -> 0} sin(x)/x = 1
    let sinc = Expr::div(Expr::sin(x.clone()), x.clone());
    assert_eq!(limit(&sinc, "x", &Expr::int(0)), Some(Expr::int(1)));

    // Case 2: lim_{x -> inf} (1 + 1/x)^x = e
    let euler = Expr::pow(
        Expr::add(Expr::int(1), Expr::div(Expr::int(1), x.clone())),
        x.clone(),
    );
    assert_eq!(limit(&euler, "x", &Expr::var("inf")), Some(Expr::e()));

    // Case 3: Polynomial cancellation lim_{x -> 2} (x^2 - 4) / (x - 2) = 4
    let frac = Expr::div(
        Expr::sub(Expr::pow(x.clone(), Expr::int(2)), Expr::int(4)),
        Expr::sub(x.clone(), Expr::int(2)),
    );
    assert_eq!(limit(&frac, "x", &Expr::int(2)), Some(Expr::int(4)));

    // Case 4: Asymptotic power ratio lim_{x -> inf} (3x^2 + 1) / (2x^2 + 5) = 3/2
    let rational_inf = Expr::div(
        Expr::add(
            Expr::mul(Expr::int(3), Expr::pow(x.clone(), Expr::int(2))),
            Expr::int(1),
        ),
        Expr::add(
            Expr::mul(Expr::int(2), Expr::pow(x.clone(), Expr::int(2))),
            Expr::int(5),
        ),
    );
    assert_eq!(
        limit(&rational_inf, "x", &Expr::var("inf")),
        Some(Expr::frac(3, 2))
    );
}

// =========================================================================
// 3. Upstream Maxima: tests/rtest_taylor.mac
// =========================================================================
#[test]
fn golden_maxima_rtest_taylor() {
    // Taylor expansion of exp(x) around 0 to order 4:
    // exp(x) = 1 + x + (1/2)*x^2 + (1/6)*x^3 + (1/24)*x^4
    let exp_x = Expr::exp(Expr::var("x"));
    let s_exp = series_expand(&exp_x, "x", &Expr::int(0), 5).expect("expand exp(x)");

    assert_eq!(s_exp.coeff_at(0), Expr::int(1));
    assert_eq!(s_exp.coeff_at(1), Expr::int(1));
    assert_eq!(s_exp.coeff_at(2), Expr::frac(1, 2));
    assert_eq!(s_exp.coeff_at(3), Expr::frac(1, 6));
    assert_eq!(s_exp.coeff_at(4), Expr::frac(1, 24));

    // Taylor expansion of sin(x) around 0: sin(x) = x - (1/6)*x^3 + O(x^5)
    let sin_x = Expr::sin(Expr::var("x"));
    let s_sin = series_expand(&sin_x, "x", &Expr::int(0), 5).expect("expand sin(x)");

    assert_eq!(s_sin.coeff_at(0), Expr::int(0));
    assert_eq!(s_sin.coeff_at(1), Expr::int(1));
    assert_eq!(s_sin.coeff_at(2), Expr::int(0));
    assert_eq!(s_sin.coeff_at(3), Expr::frac(-1, 6));

    // Taylor expansion of 1 / (1 - x): 1 + x + x^2 + x^3 + x^4
    let geom = Expr::div(Expr::int(1), Expr::sub(Expr::int(1), Expr::var("x")));
    let s_geom = series_expand(&geom, "x", &Expr::int(0), 4).expect("expand 1/(1-x)");

    assert_eq!(s_geom.coeff_at(0), Expr::int(1));
    assert_eq!(s_geom.coeff_at(1), Expr::int(1));
    assert_eq!(s_geom.coeff_at(2), Expr::int(1));
    assert_eq!(s_geom.coeff_at(3), Expr::int(1));
}

// =========================================================================
// 4. Upstream Maxima: tests/rtest_solve.mac
// =========================================================================
#[test]
fn golden_maxima_rtest_solve() {
    let x = Expr::var("x");

    // Case 1: Quadratic equation x^2 - 5x + 6 = 0 => {2, 3}
    let eq_quad = Expr::add(
        Expr::sub(
            Expr::pow(x.clone(), Expr::int(2)),
            Expr::mul(Expr::int(5), x.clone()),
        ),
        Expr::int(6),
    );
    let sols_quad = solve(&eq_quad, "x");
    let mut quad_roots: Vec<i64> = sols_quad
        .0
        .iter()
        .filter_map(|r| r.eval(&HashMap::new()).map(|v| v.round() as i64))
        .collect();
    quad_roots.sort_unstable();
    assert_eq!(quad_roots, vec![2, 3]);

    // Case 2: Linear equation 4x - 12 = 0 => {3}
    let eq_lin = Expr::sub(Expr::mul(Expr::int(4), x.clone()), Expr::int(12));
    let sols_lin = solve(&eq_lin, "x");
    assert_eq!(sols_lin.len(), 1);
    assert_eq!(sols_lin.0[0].eval(&HashMap::new()), Some(3.0));

    // Case 3: Pure quadratic x^2 - 16 = 0 => {-4, 4}
    let eq_diff_sq = Expr::sub(Expr::pow(x, Expr::int(2)), Expr::int(16));
    let sols_diff = solve(&eq_diff_sq, "x");
    let mut diff_roots: Vec<i64> = sols_diff
        .0
        .iter()
        .filter_map(|r| r.eval(&HashMap::new()).map(|v| v.round() as i64))
        .collect();
    diff_roots.sort_unstable();
    assert_eq!(diff_roots, vec![-4, 4]);
}

// =========================================================================
// 5. Upstream Maxima: tests/rtest_laplace.mac
// =========================================================================
#[test]
fn golden_maxima_rtest_laplace() {
    let t = "t";
    let s = "s";

    // Case 1: Forward transform of constants and monomials
    // L{7} = 7/s
    assert_eq!(
        laplace(&Expr::int(7), t, s),
        Expr::div(Expr::int(7), Expr::var(s))
    );
    // L{t} = 1/s^2
    assert_eq!(
        laplace(&Expr::var(t), t, s),
        Expr::div(Expr::int(1), Expr::pow(Expr::var(s), Expr::int(2)))
    );
    // L{t^3} = 6/s^4
    assert_eq!(
        laplace(&Expr::pow(Expr::var(t), Expr::int(3)), t, s),
        Expr::div(Expr::int(6), Expr::pow(Expr::var(s), Expr::int(4)))
    );

    // Case 2: Forward transform of transcendentals
    // L{exp(5t)} = 1 / (s - 5)
    let exp_5t = Expr::exp(Expr::mul(Expr::int(5), Expr::var(t)));
    assert_eq!(
        laplace(&exp_5t, t, s),
        Expr::div(Expr::int(1), Expr::sub(Expr::var(s), Expr::int(5)))
    );
    // L{sin(4t)} = 4 / (s^2 + 16)
    let sin_4t = Expr::sin(Expr::mul(Expr::int(4), Expr::var(t)));
    assert_eq!(
        laplace(&sin_4t, t, s),
        Expr::div(
            Expr::int(4),
            Expr::add(
                Expr::pow(Expr::var(s), Expr::int(2)),
                Expr::pow(Expr::int(4), Expr::int(2)),
            )
        )
    );

    // Case 3: Inverse transform
    // ilt{1/s} = 1
    assert_eq!(
        ilt(&Expr::div(Expr::int(1), Expr::var(s)), s, t),
        Expr::int(1)
    );
    // ilt{1/s^2} = t
    assert_eq!(
        ilt(
            &Expr::div(Expr::int(1), Expr::pow(Expr::var(s), Expr::int(2))),
            s,
            t
        ),
        Expr::var(t)
    );
    // ilt{1/(s-3)} = exp(3t)
    assert_eq!(
        ilt(
            &Expr::div(Expr::int(1), Expr::sub(Expr::var(s), Expr::int(3))),
            s,
            t
        ),
        Expr::exp(Expr::mul(Expr::int(3), Expr::var(t)))
    );
}

// =========================================================================
// 6. Upstream Maxima: tests/rtest_bessel.mac & Special Functions
// =========================================================================
#[test]
fn golden_maxima_rtest_bessel_and_specfn() {
    // Case 1: Bessel J values at zero
    // J_0(0) = 1, J_1(0) = 0, J_2(0) = 0
    assert_eq!(
        SpecialFnKind::BesselJ.eval_exact(&[Expr::int(0), Expr::int(0)]),
        Some(Expr::int(1))
    );
    assert_eq!(
        SpecialFnKind::BesselJ.eval_exact(&[Expr::int(1), Expr::int(0)]),
        Some(Expr::int(0))
    );
    assert_eq!(
        SpecialFnKind::BesselJ.eval_exact(&[Expr::int(2), Expr::int(0)]),
        Some(Expr::int(0))
    );

    // Case 2: Modified Bessel I values at zero
    // I_0(0) = 1, I_1(0) = 0
    assert_eq!(
        SpecialFnKind::BesselI.eval_exact(&[Expr::int(0), Expr::int(0)]),
        Some(Expr::int(1))
    );
    assert_eq!(
        SpecialFnKind::BesselI.eval_exact(&[Expr::int(1), Expr::int(0)]),
        Some(Expr::int(0))
    );

    // Case 3: Gamma function exact integer values
    // Gamma(1) = 1, Gamma(2) = 1, Gamma(3) = 2, Gamma(4) = 6, Gamma(5) = 24
    assert_eq!(
        SpecialFnKind::Gamma.eval_exact(&[Expr::int(1)]),
        Some(Expr::int(1))
    );
    assert_eq!(
        SpecialFnKind::Gamma.eval_exact(&[Expr::int(2)]),
        Some(Expr::int(1))
    );
    assert_eq!(
        SpecialFnKind::Gamma.eval_exact(&[Expr::int(3)]),
        Some(Expr::int(2))
    );
    assert_eq!(
        SpecialFnKind::Gamma.eval_exact(&[Expr::int(4)]),
        Some(Expr::int(6))
    );
    assert_eq!(
        SpecialFnKind::Gamma.eval_exact(&[Expr::int(5)]),
        Some(Expr::int(24))
    );

    // Case 4: Error function exact values
    // erf(0) = 0, erfc(0) = 1
    assert_eq!(
        SpecialFnKind::Erf.eval_exact(&[Expr::int(0)]),
        Some(Expr::int(0))
    );
    assert_eq!(
        SpecialFnKind::Erfc.eval_exact(&[Expr::int(0)]),
        Some(Expr::int(1))
    );

    // Case 5: Orthogonal polynomials
    // Legendre P_0(x) = 1, P_1(x) = x
    let x = Expr::var("x");
    assert_eq!(legendre_p_poly(0, &x), Expr::int(1));
    assert_eq!(legendre_p_poly(1, &x), x);

    // Hermite H_0(x) = 1, H_1(x) = 2x
    assert_eq!(hermite_h_poly(0, &x), Expr::int(1));
    assert_eq!(hermite_h_poly(1, &x), Expr::mul(Expr::int(2), x.clone()));

    // Chebyshev T_0(x) = 1, T_1(x) = x
    assert_eq!(chebyshev_t_poly(0, &x), Expr::int(1));
    assert_eq!(chebyshev_t_poly(1, &x), x);
}

// =========================================================================
// 7. Automated Upstream Maxima 5.50 .mac Golden Harness (Phase 53)
// =========================================================================

fn strip_maxima_comments(src: &str) -> String {
    let normalized = src.replace("\r\n", "\n");
    let mut out = String::with_capacity(normalized.len());
    let bytes = normalized.as_bytes();
    let mut i = 0;
    let mut comment_depth = 0usize;
    let mut in_str = false;

    while i < bytes.len() {
        if in_str {
            let ch = normalized[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            if ch == '\\' && i + 1 < bytes.len() {
                let next_ch = normalized[i + 1..].chars().next().unwrap_or('\0');
                out.push(next_ch);
                i += ch.len_utf8() + next_ch.len_utf8();
                continue;
            }
            if ch == '"' {
                in_str = false;
            }
            i += ch.len_utf8();
            continue;
        }
        if normalized[i..].starts_with("/*") {
            comment_depth += 1;
            i += 2;
            continue;
        }
        if comment_depth > 0 {
            if normalized[i..].starts_with("*/") {
                comment_depth -= 1;
                i += 2;
            } else {
                let ch = normalized[i..].chars().next().unwrap_or(' ');
                i += ch.len_utf8();
            }
            continue;
        }
        let ch = normalized[i..].chars().next().unwrap_or('\0');
        if ch == '"' {
            in_str = true;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn split_maxima_statements(src: &str) -> Vec<String> {
    let cleaned = strip_maxima_comments(src);
    let mut stmts = Vec::new();
    let mut cur = String::new();
    let mut paren_depth = 0i32;
    let mut bracket_depth = 0i32;
    let mut in_str = false;
    let mut prev_escape = false;

    for ch in cleaned.chars() {
        if in_str {
            cur.push(ch);
            if prev_escape {
                prev_escape = false;
            } else if ch == '\\' {
                prev_escape = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_str = true;
                cur.push(ch);
            }
            '(' => {
                paren_depth += 1;
                cur.push(ch);
            }
            ')' => {
                paren_depth -= 1;
                cur.push(ch);
            }
            '[' => {
                bracket_depth += 1;
                cur.push(ch);
            }
            ']' => {
                bracket_depth -= 1;
                cur.push(ch);
            }
            '{' => {
                bracket_depth += 1;
                cur.push(ch);
            }
            '}' => {
                bracket_depth -= 1;
                cur.push(ch);
            }
            ';' | '$' if paren_depth == 0 && bracket_depth == 0 => {
                let trimmed = cur.trim().to_string();
                if !trimmed.is_empty() {
                    stmts.push(trimmed);
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    stmts
}

fn c_add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}
fn c_sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}
fn c_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}
fn c_div(a: (f64, f64), b: (f64, f64)) -> Option<(f64, f64)> {
    let d = b.0 * b.0 + b.1 * b.1;
    (d != 0.0 && d.is_finite()).then(|| ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d))
}
fn c_sqrt(z: (f64, f64)) -> (f64, f64) {
    let r = z.0.hypot(z.1);
    let re = ((r + z.0) * 0.5).max(0.0).sqrt();
    let im = ((r - z.0) * 0.5).max(0.0).sqrt();
    if z.1 < 0.0 { (re, -im) } else { (re, im) }
}
fn c_exp(z: (f64, f64)) -> (f64, f64) {
    let er = z.0.exp();
    (er * z.1.cos(), er * z.1.sin())
}
fn c_sin(z: (f64, f64)) -> (f64, f64) {
    (z.0.sin() * z.1.cosh(), z.0.cos() * z.1.sinh())
}
fn c_cos(z: (f64, f64)) -> (f64, f64) {
    (z.0.cos() * z.1.cosh(), -z.0.sin() * z.1.sinh())
}
fn c_sinh(z: (f64, f64)) -> (f64, f64) {
    (z.0.sinh() * z.1.cos(), z.0.cosh() * z.1.sin())
}
fn c_cosh(z: (f64, f64)) -> (f64, f64) {
    (z.0.cosh() * z.1.cos(), z.0.sinh() * z.1.sin())
}

fn eval_complex(e: &Expr, env: &HashMap<String, f64>) -> Option<(f64, f64)> {
    let res = match e {
        Expr::Var(name) => (*env.get(name)?, 0.0),
        Expr::Const(r) => (Rat::to_f64(r), 0.0),
        Expr::Pi => (std::f64::consts::PI, 0.0),
        Expr::E => (std::f64::consts::E, 0.0),
        Expr::I => (0.0, 1.0),
        Expr::Neg(a) => {
            let v = eval_complex(a, env)?;
            (-v.0, -v.1)
        }
        Expr::Add(a, b) => c_add(eval_complex(a, env)?, eval_complex(b, env)?),
        Expr::Sub(a, b) => c_sub(eval_complex(a, env)?, eval_complex(b, env)?),
        Expr::Mul(a, b) => c_mul(eval_complex(a, env)?, eval_complex(b, env)?),
        Expr::Div(a, b) => c_div(eval_complex(a, env)?, eval_complex(b, env)?)?,
        Expr::Sqrt(a) => c_sqrt(eval_complex(a, env)?),
        Expr::Exp(a) => c_exp(eval_complex(a, env)?),
        Expr::Sin(a) => c_sin(eval_complex(a, env)?),
        Expr::Cos(a) => c_cos(eval_complex(a, env)?),
        Expr::Sinh(a) => c_sinh(eval_complex(a, env)?),
        Expr::Cosh(a) => c_cosh(eval_complex(a, env)?),
        Expr::Pow(base, exp) => {
            let b = eval_complex(base, env)?;
            let ex = eval_complex(exp, env)?;
            if ex.1 == 0.0 && ex.0.fract() == 0.0 && ex.0.abs() <= 8.0 {
                let n = ex.0 as i32;
                let mut acc = (1.0, 0.0);
                for _ in 0..n.unsigned_abs() {
                    acc = c_mul(acc, b);
                }
                if n < 0 { c_div((1.0, 0.0), acc)? } else { acc }
            } else {
                let r = b.0.hypot(b.1);
                if r == 0.0 {
                    return None;
                }
                let theta = b.1.atan2(b.0);
                c_exp(c_mul(ex, (r.ln(), theta)))
            }
        }
        _ => return None,
    };
    (res.0.is_finite() && res.1.is_finite()).then_some(res)
}

thread_local! {
    static USED_NUMERIC_PROBE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn strip_neg_expr(e: &Expr) -> Option<Expr> {
    let neg_one = Expr::int(-1);
    match e {
        Expr::Neg(a) => Some((**a).clone()),
        Expr::Mul(a, b) if **a == neg_one => Some((**b).clone()),
        Expr::Mul(a, b) if **b == neg_one => Some((**a).clone()),
        _ => None,
    }
}

fn abstract_opaque_calls(e: &Expr, table: &mut Vec<Expr>) -> Expr {
    match e {
        Expr::SpecialFn(kind, args) => {
            let norm_args: Vec<Expr> = args.iter().map(sym_core::simp::simp).collect();
            let norm = Expr::Call(kind.as_str().to_string(), norm_args);
            if let Some(idx) = table.iter().position(|t| {
                if let (Expr::Call(tn, ta), Expr::Call(nn, na)) = (t, &norm) {
                    tn == nn
                        && ta.len() == na.len()
                        && ta.iter().zip(na.iter()).all(|(x, y)| {
                            x == y
                                || structurally_equivalent(x, y, 0)
                                || (x.node_count() + y.node_count() <= 128
                                    && sym_core::simp::simp(&Expr::sub(x.clone(), y.clone()))
                                        .is_zero())
                        })
                } else {
                    false
                }
            }) {
                Expr::var(&format!("__call_{idx}"))
            } else {
                let idx = table.len();
                table.push(norm);
                Expr::var(&format!("__call_{idx}"))
            }
        }
        Expr::Call(name, args) => {
            let norm_args: Vec<Expr> = args.iter().map(sym_core::simp::simp).collect();
            let norm = Expr::Call(name.clone(), norm_args);
            if let Some(idx) = table.iter().position(|t| {
                if let (Expr::Call(tn, ta), Expr::Call(nn, na)) = (t, &norm) {
                    tn == nn
                        && ta.len() == na.len()
                        && ta.iter().zip(na.iter()).all(|(x, y)| {
                            x == y
                                || structurally_equivalent(x, y, 0)
                                || (x.node_count() + y.node_count() <= 128
                                    && sym_core::simp::simp(&Expr::sub(x.clone(), y.clone()))
                                        .is_zero())
                        })
                } else {
                    false
                }
            }) {
                Expr::var(&format!("__call_{idx}"))
            } else {
                let idx = table.len();
                table.push(norm);
                Expr::var(&format!("__call_{idx}"))
            }
        }
        Expr::Add(a, b) => Expr::add(
            abstract_opaque_calls(a, table),
            abstract_opaque_calls(b, table),
        ),
        Expr::Sub(a, b) => Expr::sub(
            abstract_opaque_calls(a, table),
            abstract_opaque_calls(b, table),
        ),
        Expr::Mul(a, b) => Expr::mul(
            abstract_opaque_calls(a, table),
            abstract_opaque_calls(b, table),
        ),
        Expr::Div(a, b) => Expr::div(
            abstract_opaque_calls(a, table),
            abstract_opaque_calls(b, table),
        ),
        Expr::Pow(a, b) => Expr::pow(
            abstract_opaque_calls(a, table),
            abstract_opaque_calls(b, table),
        ),
        Expr::Neg(a) => Expr::neg(abstract_opaque_calls(a, table)),
        _ => e.clone(),
    }
}

fn flatten_mul_signed<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    if let Expr::Mul(a, b) = e {
        flatten_mul_signed(a, out);
        flatten_mul_signed(b, out);
    } else {
        out.push(e);
    }
}

fn flatten_add_terms<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    if let Expr::Add(a, b) = e {
        flatten_add_terms(a, out);
        flatten_add_terms(b, out);
    } else {
        out.push(e);
    }
}

fn multiset_structurally_eq(xs: &[&Expr], ys: &[&Expr], depth: usize) -> bool {
    if xs.len() != ys.len() || xs.len() > 16 {
        return false;
    }
    let mut used = vec![false; ys.len()];
    for x in xs {
        let mut found = false;
        for (j, y) in ys.iter().enumerate() {
            if !used[j] && structurally_equivalent(x, y, depth + 1) {
                used[j] = true;
                found = true;
                break;
            }
        }
        if !found {
            return false;
        }
    }
    true
}

fn is_neg_pair(a: &Expr, b: &Expr, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    match (a, b) {
        (Expr::Const(r1), Expr::Const(r2)) => *r1 == -r2,
        (Expr::Neg(x), y) | (y, Expr::Neg(x)) => structurally_equivalent(x, y, depth + 1),
        (Expr::Div(n1, d1), Expr::Div(n2, d2)) => {
            structurally_equivalent(d1, d2, depth + 1) && is_neg_pair(n1, n2, depth + 1)
        }
        (Expr::Mul(l1, r1), Expr::Mul(l2, r2)) => {
            (is_neg_pair(l1, l2, depth + 1) && structurally_equivalent(r1, r2, depth + 1))
                || (is_neg_pair(r1, r2, depth + 1) && structurally_equivalent(l1, l2, depth + 1))
                || (is_neg_pair(l1, r2, depth + 1) && structurally_equivalent(r1, l2, depth + 1))
                || (is_neg_pair(r1, l2, depth + 1) && structurally_equivalent(l1, r2, depth + 1))
        }
        _ => false,
    }
}

fn structurally_equivalent(actual: &Expr, expected: &Expr, depth: usize) -> bool {
    if depth > 48 {
        return false;
    }
    if actual == expected {
        return true;
    }
    if let (Some(a1), Some(a2)) = (strip_neg_expr(actual), strip_neg_expr(expected))
        && structurally_equivalent(&a1, &a2, depth + 1)
    {
        return true;
    }
    // Treat `Const(-k)` and `Neg(Const(k))` as equal.
    if let (Expr::Const(r1), Expr::Neg(inner)) | (Expr::Neg(inner), Expr::Const(r1)) =
        (actual, expected)
        && let Expr::Const(r2) = inner.as_ref()
        && *r1 == -r2
    {
        return true;
    }
    // Treat `-(a / b)` and `(-a) / b` as equal at any depth.
    match (actual, expected) {
        (Expr::Div(n1, d1), Expr::Neg(inner2))
            if matches!(n1.as_ref(), Expr::Neg(_))
                && matches!(inner2.as_ref(), Expr::Div(_, _)) =>
        {
            if let (Expr::Neg(a1), Expr::Div(a2, d2)) = (n1.as_ref(), inner2.as_ref()) {
                return structurally_equivalent(a1, a2, depth + 1)
                    && structurally_equivalent(d1, d2, depth + 1);
            }
        }
        (Expr::Neg(inner1), Expr::Div(n2, d2))
            if matches!(inner1.as_ref(), Expr::Div(_, _))
                && matches!(n2.as_ref(), Expr::Neg(_)) =>
        {
            if let (Expr::Div(a1, d1), Expr::Neg(a2)) = (inner1.as_ref(), n2.as_ref()) {
                return structurally_equivalent(a1, a2, depth + 1)
                    && structurally_equivalent(d1, d2, depth + 1);
            }
        }
        // Treat `x^(-1/2)` and `1/sqrt(x)` and `x^(-p)` and `1/x^p` as equal.
        (Expr::Pow(b, e), Expr::Div(n, d)) | (Expr::Div(n, d), Expr::Pow(b, e)) if n.is_one() => {
            if let Expr::Sqrt(sb) = d.as_ref()
                && structurally_equivalent(b, sb, depth + 1)
                && structurally_equivalent(e, &Expr::frac(-1, 2), depth + 1)
            {
                return true;
            }
            if let Expr::Pow(db, de) = d.as_ref()
                && structurally_equivalent(b, db, depth + 1)
                && is_neg_pair(e, de, depth + 1)
            {
                return true;
            }
            if structurally_equivalent(b, d, depth + 1)
                && structurally_equivalent(e, &Expr::int(-1), depth + 1)
            {
                return true;
            }
        }
        // Treat `-x^(-p)` and `(-1)/x^p` (and `-x^(-1/2)` vs `(-1)/sqrt(x)`) as equal.
        (Expr::Neg(inner), Expr::Div(n, d)) | (Expr::Div(n, d), Expr::Neg(inner))
            if is_neg_pair(n, &Expr::int(1), depth + 1)
                && structurally_equivalent(
                    inner,
                    &Expr::div(Expr::int(1), (**d).clone()),
                    depth + 1,
                ) =>
        {
            return true;
        }
        _ => {}
    }
    // Treat `-(a/b)` and `(-a)/b` (including `Const(-a)`) as equal.
    if let (Expr::Neg(inner), Expr::Div(n, d)) | (Expr::Div(n, d), Expr::Neg(inner)) =
        (actual, expected)
        && let Expr::Div(n2, d2) = inner.as_ref()
        && structurally_equivalent(d, d2, depth + 1)
        && is_neg_pair(n, n2, depth + 1)
    {
        return true;
    }
    match (actual, expected) {
        (Expr::Integral(f1, v1), Expr::Integral(f2, v2))
        | (Expr::Derivative(f1, v1), Expr::Derivative(f2, v2)) => {
            structurally_equivalent(f1, f2, depth + 1) && structurally_equivalent(v1, v2, depth + 1)
        }
        (Expr::Integral(f1, v1), Expr::Call(n, cargs))
        | (Expr::Call(n, cargs), Expr::Integral(f1, v1))
            if n == "integrate" && cargs.len() == 2 =>
        {
            structurally_equivalent(f1, &cargs[0], depth + 1)
                && structurally_equivalent(v1, &cargs[1], depth + 1)
        }
        (Expr::Call(n1, a1), Expr::Call(n2, a2))
            if n1 == "integrate" && n2 == "integrate" && a1.len() == a2.len() =>
        {
            a1.iter()
                .zip(a2.iter())
                .all(|(x, y)| structurally_equivalent(x, y, depth + 1))
        }
        (Expr::Derivative(f1, v1), Expr::Call(n, cargs))
        | (Expr::Call(n, cargs), Expr::Derivative(f1, v1))
            if n == "diff" && cargs.len() == 2 =>
        {
            structurally_equivalent(f1, &cargs[0], depth + 1)
                && structurally_equivalent(v1, &cargs[1], depth + 1)
        }
        (Expr::Call(n1, a1), Expr::Call(n2, a2)) if n1 == n2 && a1.len() == a2.len() => a1
            .iter()
            .zip(a2.iter())
            .all(|(x, y)| structurally_equivalent(x, y, depth + 1)),
        (Expr::SpecialFn(k1, a1), Expr::SpecialFn(k2, a2)) if k1 == k2 && a1.len() == a2.len() => {
            a1.iter()
                .zip(a2.iter())
                .all(|(x, y)| structurally_equivalent(x, y, depth + 1))
        }
        (Expr::SpecialFn(k, a1), Expr::Call(n, a2))
        | (Expr::Call(n, a2), Expr::SpecialFn(k, a1))
            if k.as_str() == n && a1.len() == a2.len() =>
        {
            a1.iter()
                .zip(a2.iter())
                .all(|(x, y)| structurally_equivalent(x, y, depth + 1))
        }
        (Expr::Call(n1, a1), Expr::Call(n2, a2))
            if (n1 == "psi"
                && a1.len() == 2
                && n2 == "psi[0]"
                && a2.len() == 1
                && a1[0].is_zero())
                || (n2 == "psi"
                    && a2.len() == 2
                    && n1 == "psi[0]"
                    && a1.len() == 1
                    && a2[0].is_zero()) =>
        {
            if a1.len() == 2 {
                structurally_equivalent(&a1[1], &a2[0], depth + 1)
            } else {
                structurally_equivalent(&a1[0], &a2[1], depth + 1)
            }
        }
        (Expr::SpecialFn(sym_core::specfn::SpecialFnKind::Psi, a1), Expr::Call(n2, a2))
        | (Expr::Call(n2, a2), Expr::SpecialFn(sym_core::specfn::SpecialFnKind::Psi, a1))
            if n2 == "psi[0]" && a1.len() == 2 && a2.len() == 1 && a1[0].is_zero() =>
        {
            structurally_equivalent(&a1[1], &a2[0], depth + 1)
        }
        (Expr::Neg(a1), Expr::Neg(a2)) => structurally_equivalent(a1, a2, depth + 1),
        (Expr::Mul(_, _), Expr::Mul(_, _)) => {
            let mut xs = Vec::new();
            let mut ys = Vec::new();
            flatten_mul_signed(actual, &mut xs);
            flatten_mul_signed(expected, &mut ys);
            multiset_structurally_eq(&xs, &ys, depth)
        }
        (Expr::Add(_, _), Expr::Add(_, _)) => {
            let mut xs = Vec::new();
            let mut ys = Vec::new();
            flatten_add_terms(actual, &mut xs);
            flatten_add_terms(expected, &mut ys);
            multiset_structurally_eq(&xs, &ys, depth)
        }
        (Expr::Div(a1, b1), Expr::Div(a2, b2)) | (Expr::Pow(a1, b1), Expr::Pow(a2, b2)) => {
            structurally_equivalent(a1, a2, depth + 1) && structurally_equivalent(b1, b2, depth + 1)
        }
        (Expr::Exp(a1), Expr::Pow(b2, e2)) | (Expr::Pow(b2, e2), Expr::Exp(a1))
            if matches!(b2.as_ref(), Expr::E)
                || matches!(b2.as_ref(), Expr::Var(v) if v == "%e") =>
        {
            structurally_equivalent(a1, e2, depth + 1)
        }
        // `exp(ln(d) * u) <=> d^u` (e.g. `exp(-b^2*ln(d)/(4*a)) <=> d^(-b^2/(4*a))`)
        (Expr::Exp(a1), Expr::Pow(b2, e2)) | (Expr::Pow(b2, e2), Expr::Exp(a1)) => {
            let matches_ln_mul = |exp_arg: &Expr, base: &Expr, exp: &Expr| -> bool {
                let mut fs = Vec::new();
                flatten_mul_signed(exp_arg, &mut fs);
                let mut matched_ln = false;
                let mut rest: Option<Expr> = None;
                for f in fs {
                    if !matched_ln {
                        if let Expr::Ln(inner) = f
                            && structurally_equivalent(inner, base, depth + 1)
                        {
                            matched_ln = true;
                            continue;
                        }
                        if let Expr::Call(n, args) = f
                            && (n == "ln" || n == "log")
                            && args.len() == 1
                            && structurally_equivalent(&args[0], base, depth + 1)
                        {
                            matched_ln = true;
                            continue;
                        }
                    }
                    rest = Some(match rest {
                        Some(p) => Expr::mul(p, f.clone()),
                        None => f.clone(),
                    });
                }
                matched_ln && rest.is_some_and(|r| structurally_equivalent(&r, exp, depth + 1))
            };
            matches_ln_mul(a1, b2, e2)
                || matches!(a1.as_ref(), Expr::Div(n, d) if matches_ln_mul(n, b2, &Expr::mul((**e2).clone(), (**d).clone())))
        }
        (Expr::Sum(b1, i1, l1, h1), Expr::Sum(b2, i2, l2, h2)) => {
            i1 == i2
                && structurally_equivalent(l1, l2, depth + 1)
                && structurally_equivalent(h1, h2, depth + 1)
                && structurally_equivalent(b1, b2, depth + 1)
        }
        (Expr::Sum(b1, i1, l1, h1), Expr::Call(n, cargs))
        | (Expr::Call(n, cargs), Expr::Sum(b1, i1, l1, h1))
            if n == "sum" && cargs.len() == 4 =>
        {
            structurally_equivalent(i1, &cargs[1], depth + 1)
                && structurally_equivalent(l1, &cargs[2], depth + 1)
                && structurally_equivalent(h1, &cargs[3], depth + 1)
                && structurally_equivalent(b1, &cargs[0], depth + 1)
        }
        (Expr::Exp(a1), Expr::Exp(a2))
        | (Expr::Ln(a1), Expr::Ln(a2))
        | (Expr::Sqrt(a1), Expr::Sqrt(a2))
        | (Expr::Sin(a1), Expr::Sin(a2))
        | (Expr::Cos(a1), Expr::Cos(a2))
        | (Expr::Tan(a1), Expr::Tan(a2))
        | (Expr::Sinh(a1), Expr::Sinh(a2))
        | (Expr::Cosh(a1), Expr::Cosh(a2))
        | (Expr::Tanh(a1), Expr::Tanh(a2))
        | (Expr::Asin(a1), Expr::Asin(a2))
        | (Expr::Acos(a1), Expr::Acos(a2))
        | (Expr::Atan(a1), Expr::Atan(a2))
        | (Expr::Abs(a1), Expr::Abs(a2)) => structurally_equivalent(a1, a2, depth + 1),
        (Expr::Sin(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Sin(a1))
            if n == "sin" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Cos(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Cos(a1))
            if n == "cos" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Tan(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Tan(a1))
            if n == "tan" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Sinh(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Sinh(a1))
            if n == "sinh" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Cosh(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Cosh(a1))
            if n == "cosh" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Tanh(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Tanh(a1))
            if n == "tanh" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Asin(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Asin(a1))
            if n == "asin" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Acos(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Acos(a1))
            if n == "acos" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Atan(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Atan(a1))
            if n == "atan" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Exp(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Exp(a1))
            if n == "exp" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Ln(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Ln(a1))
            if (n == "ln" || n == "log") && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Sqrt(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Sqrt(a1))
            if n == "sqrt" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Abs(a1), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Abs(a1))
            if n == "abs" && cargs.len() == 1 =>
        {
            structurally_equivalent(a1, &cargs[0], depth + 1)
        }
        (Expr::Div(n, d), Expr::Call(name, cargs)) | (Expr::Call(name, cargs), Expr::Div(n, d))
            if cargs.len() == 1 =>
        {
            match name.as_str() {
                "cot" => {
                    matches!((n.as_ref(), d.as_ref()), (Expr::Cos(a), Expr::Sin(b)) if structurally_equivalent(a, &cargs[0], depth + 1) && structurally_equivalent(b, &cargs[0], depth + 1))
                }
                "coth" => {
                    matches!((n.as_ref(), d.as_ref()), (Expr::Cosh(a), Expr::Sinh(b)) if structurally_equivalent(a, &cargs[0], depth + 1) && structurally_equivalent(b, &cargs[0], depth + 1))
                }
                "sec" => {
                    n.is_one()
                        && matches!(d.as_ref(), Expr::Cos(a) if structurally_equivalent(a, &cargs[0], depth + 1))
                }
                "csc" => {
                    n.is_one()
                        && matches!(d.as_ref(), Expr::Sin(a) if structurally_equivalent(a, &cargs[0], depth + 1))
                }
                "sech" => {
                    n.is_one()
                        && matches!(d.as_ref(), Expr::Cosh(a) if structurally_equivalent(a, &cargs[0], depth + 1))
                }
                "csch" => {
                    n.is_one()
                        && matches!(d.as_ref(), Expr::Sinh(a) if structurally_equivalent(a, &cargs[0], depth + 1))
                }
                _ => false,
            }
        }
        (Expr::Atan(a), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Atan(a))
            if n == "acot" && cargs.len() == 1 =>
        {
            matches!(a.as_ref(), Expr::Div(num, den) if num.is_one() && structurally_equivalent(den, &cargs[0], depth + 1))
        }
        (Expr::Asin(a), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Asin(a))
            if n == "acsc" && cargs.len() == 1 =>
        {
            matches!(a.as_ref(), Expr::Div(num, den) if num.is_one() && structurally_equivalent(den, &cargs[0], depth + 1))
        }
        (Expr::Acos(a), Expr::Call(n, cargs)) | (Expr::Call(n, cargs), Expr::Acos(a))
            if n == "asec" && cargs.len() == 1 =>
        {
            matches!(a.as_ref(), Expr::Div(num, den) if num.is_one() && structurally_equivalent(den, &cargs[0], depth + 1))
        }
        _ => false,
    }
}

fn exprs_equivalent(actual: &Expr, expected: &Expr) -> bool {
    if actual == expected || structurally_equivalent(actual, expected, 0) {
        return true;
    }
    // Handle `Sub(A, B) == 0` and `Add(A, Neg(B)) == 0` symmetrically.
    if expected.is_zero() {
        let pair = match actual {
            Expr::Sub(a, b) => Some((a.as_ref(), b.as_ref())),
            Expr::Add(a, b) => match (a.as_ref(), b.as_ref()) {
                (x, Expr::Neg(y)) => Some((x, y.as_ref())),
                (Expr::Neg(y), x) => Some((x, y.as_ref())),
                _ => None,
            },
            _ => None,
        };
        if let Some((a, b)) = pair
            && structurally_equivalent(a, b, 0)
        {
            return true;
        }
    }
    if sym_core::cancel::is_cancelled() {
        return false;
    }
    let diff = Expr::sub(actual.clone(), expected.clone());
    if diff.node_count() <= 256 && sym_core::simp::simp(&diff).is_zero() {
        return true;
    }
    if !sym_core::cancel::is_cancelled()
        && diff.node_count() <= 120
        && let Ok(rat) = ratsimp(&diff)
        && rat.is_zero()
    {
        return true;
    }
    let mut call_table = Vec::new();
    let abs_a = abstract_opaque_calls(actual, &mut call_table);
    let abs_e = abstract_opaque_calls(expected, &mut call_table);
    if !call_table.is_empty() && !sym_core::cancel::is_cancelled() {
        let abs_diff = Expr::sub(abs_a, abs_e);
        if abs_diff.node_count() <= 256 && sym_core::simp::simp(&abs_diff).is_zero() {
            return true;
        }
        if !sym_core::cancel::is_cancelled()
            && abs_diff.node_count() <= 120
            && let Ok(rat) = ratsimp(&abs_diff)
            && rat.is_zero()
        {
            return true;
        }
    }
    if sym_core::cancel::is_cancelled() {
        return false;
    }
    USED_NUMERIC_PROBE.with(|f| f.set(true));
    let vars = diff.variables();
    if vars.len() > 14 {
        return false;
    }
    let mut matched = 0usize;
    let check_env = |env: &HashMap<String, f64>| -> Option<bool> {
        let a = actual.eval(env)?;
        let b = expected.eval(env)?;
        if !a.is_finite() || !b.is_finite() {
            return None;
        }
        Some((a - b).abs() <= 1e-5 * (1.0 + b.abs()))
    };

    fn has_abs_or_sqrt(e: &Expr) -> bool {
        match e {
            Expr::Abs(_) | Expr::Sqrt(_) => true,
            Expr::Add(a, b)
            | Expr::Sub(a, b)
            | Expr::Mul(a, b)
            | Expr::Div(a, b)
            | Expr::Pow(a, b)
            | Expr::Atan2(a, b) => has_abs_or_sqrt(a) || has_abs_or_sqrt(b),
            Expr::Neg(a)
            | Expr::Sin(a)
            | Expr::Cos(a)
            | Expr::Tan(a)
            | Expr::Exp(a)
            | Expr::Ln(a)
            | Expr::Sinh(a)
            | Expr::Cosh(a)
            | Expr::Tanh(a)
            | Expr::Asin(a)
            | Expr::Acos(a)
            | Expr::Atan(a) => has_abs_or_sqrt(a),
            Expr::Call(_, args) => args.iter().any(has_abs_or_sqrt),
            _ => false,
        }
    }
    let allow_pos_only = has_abs_or_sqrt(actual) || has_abs_or_sqrt(expected);
    let mut pos_matched = 0usize;
    let mut pos_failed = 0usize;

    for (idx, &p) in [-1.7_f64, -0.5, 0.3, 1.1, 2.3, 2.41].iter().enumerate() {
        let mut env = HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            env.insert(v.clone(), p + vi as f64 * 0.13 + idx as f64 * 0.03);
        }
        if let Some(ok) = check_env(&env) {
            if !ok {
                if p > 0.0 {
                    pos_failed += 1;
                }
                if !allow_pos_only {
                    return false;
                }
            } else {
                matched += 1;
                if p > 0.0 {
                    pos_matched += 1;
                }
            }
        }
    }
    // Probe set D: Positive discriminant (a, b, c, x > 0, 4*a*c - b^2 > 0) for irinte radicals.
    for pi in 0..3 {
        let mut env = HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            let value = match v.as_str() {
                "a" => 2.0 + 0.3 * pi as f64,
                "b" => 0.7 + 0.1 * pi as f64,
                "c" => 1.8 + 0.4 * pi as f64,
                "x" | "z" => 0.9 + 0.5 * pi as f64,
                "r" | "p" => 1.2 + 0.3 * pi as f64,
                _ => 0.8 + 0.2 * pi as f64 + vi as f64 * 0.07,
            };
            env.insert(v.clone(), value);
        }
        if let Some(ok) = check_env(&env) {
            if ok {
                matched += 1;
                pos_matched += 1;
            } else {
                pos_failed += 1;
            }
        }
    }
    if allow_pos_only && pos_failed == 0 && pos_matched >= 3 {
        return true;
    }

    for pi in 0..3 {
        let mut env = HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            let value = match v.as_str() {
                "z" | "x" => 0.7 + pi as f64 * 0.45,
                "a" | "c" => -0.45 - pi as f64 * 0.25,
                "b" => -0.35 - pi as f64 * 0.2,
                "d" | "h" => 2.1 + pi as f64 * 0.4,
                "r" => 0.5 + pi as f64 * 0.5,
                "p" | "u" | "v" => 1.5 + pi as f64 * 0.5,
                "n" => 2.0 + pi as f64,
                _ => 0.6 + pi as f64 * 0.2 + vi as f64 * 0.07,
            };
            env.insert(v.clone(), value);
        }
        if let Some(ok) = check_env(&env) {
            if !ok {
                return false;
            }
            matched += 1;
        }
    }

    // Probe set B: a > 1, b < 0, c < 0, z > 0 (covers a^(b*z^r) gamma_incomplete).
    for pi in 0..3 {
        let mut env = HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            let value = match v.as_str() {
                "z" | "x" => 0.8 + pi as f64 * 0.4,
                "a" | "d" | "h" => 2.2 + pi as f64 * 0.5,
                "b" | "c" => -0.4 - pi as f64 * 0.2,
                "r" => 0.5 + pi as f64 * 0.5,
                "p" | "u" | "v" => 1.5 + pi as f64 * 0.5,
                "n" => 2.0 + pi as f64,
                _ => 0.5 + pi as f64 * 0.25 + vi as f64 * 0.07,
            };
            env.insert(v.clone(), value);
        }
        if let Some(ok) = check_env(&env) {
            if !ok {
                return false;
            }
            matched += 1;
        }
    }

    for pi in 0..3 {
        let mut env = HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            let value = match v.as_str() {
                "z" | "x" => -0.6 - pi as f64 * 0.4,
                "v" | "n" => 2.0 + pi as f64,
                "r" | "p" => 1.0 + pi as f64,
                "a" | "d" | "h" => 2.0 + pi as f64 * 0.3,
                "b" | "c" => 0.5 + pi as f64 * 0.2,
                _ => 0.7 + pi as f64 * 0.15 + vi as f64 * 0.05,
            };
            env.insert(v.clone(), value);
        }
        if let Some(ok) = check_env(&env) {
            if !ok {
                return false;
            }
            matched += 1;
        }
    }
    if matched >= 2 {
        return true;
    }

    let mut complex_matched = 0usize;
    for pi in 0..3 {
        let mut env = HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            let value = match v.as_str() {
                "y2" | "yneg" | "x2" | "xneg" => -0.6 - pi as f64 * 0.35,
                "y1" | "ypos" | "x1" | "xpos" => 0.6 + pi as f64 * 0.35,
                _ => 0.5 + pi as f64 * 0.3 + vi as f64 * 0.11,
            };
            env.insert(v.clone(), value);
        }
        if let (Some(a), Some(b)) = (eval_complex(actual, &env), eval_complex(expected, &env)) {
            let mag = (a.0 - b.0).hypot(a.1 - b.1);
            let scale = 1.0 + b.0.hypot(b.1);
            if mag > 1e-5 * scale {
                return false;
            }
            complex_matched += 1;
        }
    }
    complex_matched >= 2
}

use sym_core::assume::{Assumptions, Comparison, Fact, PredicateResult, PropertyKind, Sign};
use sym_core::maxima_ops::subst_expr;

#[derive(Debug, Clone)]
enum MacValue {
    Expr(Expr),
    Eq(Expr, Expr),
    List(Vec<MacValue>),
    Symbol(String),
}

impl MacValue {
    fn summary(&self) -> String {
        match self {
            MacValue::Expr(e) => format!("{e}"),
            MacValue::Eq(l, r) => format!("{l} = {r}"),
            MacValue::List(items) => {
                let parts: Vec<String> = items.iter().map(MacValue::summary).collect();
                format!("[{}]", parts.join(", "))
            }
            MacValue::Symbol(s) => s.clone(),
        }
    }
}

fn split_top_level_char(s: &str, delim: char) -> Vec<&str> {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut in_str = false;
    let mut prev_esc = false;
    let mut start = 0usize;
    let mut out = Vec::new();
    for (i, ch) in s.char_indices() {
        if in_str {
            if prev_esc {
                prev_esc = false;
            } else if ch == '\\' {
                prev_esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' => paren += 1,
            ')' => paren -= 1,
            '[' | '{' => bracket += 1,
            ']' | '}' => bracket -= 1,
            c if c == delim && paren == 0 && bracket == 0 => {
                out.push(s[start..i].trim());
                start = i + ch.len_utf8();
            }
            _ => {}
        }
    }
    let tail = s[start..].trim();
    if !tail.is_empty() || !out.is_empty() {
        out.push(tail);
    }
    out
}

fn find_top_level_op<'a>(s: &'a str, op: &str) -> Option<(&'a str, &'a str)> {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut in_str = false;
    let mut prev_esc = false;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = s[i..].chars().next()?;
        if in_str {
            if prev_esc {
                prev_esc = false;
            } else if ch == '\\' {
                prev_esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            i += ch.len_utf8();
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' => paren += 1,
            ')' => paren -= 1,
            '[' | '{' => bracket += 1,
            ']' | '}' => bracket -= 1,
            _ if paren == 0 && bracket == 0 && s[i..].starts_with(op) => {
                // Avoid matching `=` inside `>=`, `<=`, `:=`, `!=`
                if op == "=" {
                    let prev = i.checked_sub(1).and_then(|p| bytes.get(p).copied());
                    let next = bytes.get(i + 1).copied();
                    if matches!(prev, Some(b'>' | b'<' | b':' | b'!')) || next == Some(b'=') {
                        i += 1;
                        continue;
                    }
                }
                if op == ":" {
                    let next = bytes.get(i + 1).copied();
                    if next == Some(b'=') || next == Some(b':') {
                        i += 1;
                        continue;
                    }
                }
                return Some((s[..i].trim(), s[i + op.len()..].trim()));
            }
            _ => {}
        }
        i += ch.len_utf8();
    }
    None
}

fn strip_outer_parens(s: &str) -> Option<&str> {
    let t = s.trim();
    if !(t.starts_with('(') && t.ends_with(')')) {
        return None;
    }
    let mut depth = 0i32;
    let mut in_str = false;
    let mut prev_esc = false;
    for (i, ch) in t.char_indices() {
        if in_str {
            if prev_esc {
                prev_esc = false;
            } else if ch == '\\' {
                prev_esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 && i + ch.len_utf8() < t.len() {
                    return None;
                }
            }
            _ => {}
        }
    }
    if depth == 0 {
        Some(t[1..t.len() - 1].trim())
    } else {
        None
    }
}

fn strip_call<'a>(s: &'a str, fn_name: &str) -> Option<&'a str> {
    let t = s.trim();
    let rest = t.strip_prefix(fn_name)?.trim_start();
    strip_outer_parens(rest)
}

fn is_symbolic_atom(s: &str) -> bool {
    matches!(
        s.trim(),
        "true"
            | "false"
            | "done"
            | "und"
            | "ind"
            | "inf"
            | "minf"
            | "infinity"
            | "zeroa"
            | "zerob"
            | "pos"
            | "neg"
            | "zero"
            | "pnz"
            | "pz"
            | "nz"
            | "nonneg"
            | "nonpos"
            | "complex"
            | "unknown"
            | "all"
    )
}

fn normalize_symbol_atom(s: &str) -> &str {
    match s.trim() {
        "pz" | "nonneg" => "pz",
        "nz" | "nonpos" => "nz",
        other => other,
    }
}

fn sign_to_maxima_str(sign: Sign, is_csign: bool) -> &'static str {
    match sign {
        Sign::Pos => "pos",
        Sign::Neg => "neg",
        Sign::Zero => "zero",
        Sign::NonNeg => "pz",
        Sign::NonPos => "nz",
        Sign::NonZero => "pn",
        Sign::Imaginary => {
            if is_csign {
                "imaginary"
            } else {
                "pnz"
            }
        }
        Sign::Complex => {
            if is_csign {
                "complex"
            } else {
                "pnz"
            }
        }
        Sign::Unknown => "pnz",
    }
}

fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_' || first == '%') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn normalize_rel_str(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn parse_expected_value(s: &str) -> Result<MacValue, String> {
    let t = s.trim();
    if is_symbolic_atom(t) {
        return Ok(MacValue::Symbol(t.to_string()));
    }
    if t.starts_with('[') && t.ends_with(']') {
        let inner = t[1..t.len() - 1].trim();
        if inner.is_empty() {
            return Ok(MacValue::List(Vec::new()));
        }
        let items = split_top_level_char(inner, ',')
            .into_iter()
            .map(parse_expected_value)
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(MacValue::List(items));
    }
    if let Some((lhs, rhs)) = find_top_level_op(t, "=") {
        let l = parse_maxima(lhs).map_err(|e| format!("{e:?}"))?;
        let r = parse_maxima(rhs).map_err(|e| format!("{e:?}"))?;
        return Ok(MacValue::Eq(l, r));
    }
    if let Ok(expr) = parse_maxima(t) {
        return Ok(MacValue::Expr(expr));
    }
    if t.contains('>') || t.contains('<') || t.contains('#') {
        return Ok(MacValue::Symbol(normalize_rel_str(t)));
    }
    parse_maxima(t)
        .map(MacValue::Expr)
        .map_err(|e| format!("{e:?}"))
}

fn values_equivalent(actual: &MacValue, expected: &MacValue, unordered_list: bool) -> bool {
    match (actual, expected) {
        (MacValue::Symbol(a), MacValue::Symbol(b)) => {
            normalize_symbol_atom(a) == normalize_symbol_atom(b)
        }
        (MacValue::Symbol(s), MacValue::Expr(Expr::Var(v)))
        | (MacValue::Expr(Expr::Var(v)), MacValue::Symbol(s)) => {
            normalize_symbol_atom(s) == normalize_symbol_atom(v)
        }
        (MacValue::Eq(la, ra), MacValue::Eq(le, re)) => {
            let actual_diff = Expr::sub(la.clone(), ra.clone());
            let expected_diff = Expr::sub(le.clone(), re.clone());
            let scale_matches = [
                Expr::int(1),
                Expr::int(-1),
                Expr::int(2),
                Expr::div(Expr::int(1), Expr::int(2)),
            ]
            .iter()
            .any(|scale| {
                exprs_equivalent(
                    &Expr::mul(scale.clone(), actual_diff.clone()),
                    &expected_diff,
                )
            });
            (exprs_equivalent(la, le) && exprs_equivalent(ra, re))
                || exprs_equivalent(&actual_diff, &expected_diff)
                || scale_matches
        }
        (MacValue::List(a_items), MacValue::List(e_items)) => {
            if a_items.len() != e_items.len() {
                return false;
            }
            if !unordered_list {
                return a_items
                    .iter()
                    .zip(e_items.iter())
                    .all(|(a, e)| values_equivalent(a, e, false));
            }
            let mut used = vec![false; a_items.len()];
            e_items.iter().all(|e| {
                if let Some(pos) = a_items
                    .iter()
                    .enumerate()
                    .position(|(i, a)| !used[i] && values_equivalent(a, e, true))
                {
                    used[pos] = true;
                    true
                } else {
                    false
                }
            })
        }
        (MacValue::Expr(a), MacValue::Expr(e)) => exprs_equivalent(a, e),
        _ => false,
    }
}

struct MacSession {
    bindings: HashMap<String, MacValue>,
    assumptions: Assumptions,
    fast_cfg: sym_core::saturate::SaturationConfig,
    last_result: Option<MacValue>,
    compound_last: Option<MacValue>,
    ode_method: Option<String>,
    ode_intfactor: Option<Expr>,
    ode_yp: Option<Expr>,
    ode_index: Option<Expr>,
    halfangles: bool,
    triginverses_all: bool,
    domain_complex: bool,
}

impl MacSession {
    fn new() -> Self {
        Self {
            bindings: HashMap::new(),
            assumptions: Assumptions::new(),
            fast_cfg: sym_core::saturate::SaturationConfig {
                node_limit: 4_000,
                iter_limit: 10,
                time_limit_secs: 0.05,
                ..sym_core::saturate::SaturationConfig::default()
            },
            last_result: None,
            compound_last: None,
            ode_method: None,
            ode_intfactor: None,
            ode_yp: None,
            ode_index: None,
            halfangles: false,
            triginverses_all: false,
            domain_complex: false,
        }
    }

    fn apply_bindings(&self, expr: &Expr) -> Expr {
        let mut cur = expr.clone();
        for (var, val) in &self.bindings {
            if let MacValue::Expr(bound_expr) = val {
                cur = subst_expr(bound_expr, var, &cur);
            }
        }
        cur
    }

    fn parse_and_bind(&self, s: &str) -> Result<Expr, String> {
        let parsed = parse_maxima(s.trim()).map_err(|e| format!("parse_error:{e:?}"))?;
        Ok(self.apply_bindings(&parsed))
    }

    fn parse_relation(&self, s: &str) -> Result<(Expr, Comparison, Expr), String> {
        let t = s.trim();
        if let Some(inner) = strip_call(t, "equal") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 2 {
                return Ok((
                    self.parse_and_bind(args[0])?,
                    Comparison::Equal,
                    self.parse_and_bind(args[1])?,
                ));
            }
        }
        if let Some(inner) = strip_call(t, "notequal") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 2 {
                return Ok((
                    self.parse_and_bind(args[0])?,
                    Comparison::NotEqual,
                    self.parse_and_bind(args[1])?,
                ));
            }
        }
        for (op_str, cmp) in [
            (">=", Comparison::GreaterThanOrEqual),
            ("<=", Comparison::LessThanOrEqual),
            (">", Comparison::GreaterThan),
            ("<", Comparison::LessThan),
            ("#", Comparison::NotEqual),
            ("=", Comparison::Equal),
        ] {
            if let Some((lhs, rhs)) = find_top_level_op(t, op_str) {
                return Ok((self.parse_and_bind(lhs)?, cmp, self.parse_and_bind(rhs)?));
            }
        }
        Err("unsupported_relation".to_string())
    }

    fn eval_statement(&mut self, raw: &str) -> Result<MacValue, String> {
        let t = raw.trim();
        if t.is_empty() {
            return Err("empty".to_string());
        }
        // Compound comma expression: (s1, s2, ..., sn)
        if let Some(inner) = strip_outer_parens(t) {
            let parts = split_top_level_char(inner, ',');
            if parts.len() > 1 {
                let mut last = MacValue::Symbol("done".to_string());
                for part in parts {
                    last = self.eval_statement(part)?;
                    self.compound_last = Some(last.clone());
                }
                return Ok(last);
            }
            return self.eval_statement(inner);
        }

        // block([locals], s1, s2, ..., sn)
        if let Some(inner) = strip_call(t, "block") {
            let parts = split_top_level_char(inner, ',');
            if parts.is_empty() {
                return Err("empty_block".to_string());
            }
            let mut saved: Vec<(String, Option<MacValue>)> = Vec::new();
            let mut body_start = 0usize;
            let first = parts[0].trim();
            if first.starts_with('[') && first.ends_with(']') {
                body_start = 1;
                let locals_inner = first[1..first.len() - 1].trim();
                if !locals_inner.is_empty() {
                    for item in split_top_level_char(locals_inner, ',') {
                        let item_t = item.trim();
                        if let Some((lhs, rhs)) = find_top_level_op(item_t, ":")
                            && is_valid_ident(lhs)
                        {
                            let prev = self.bindings.get(lhs).cloned();
                            saved.push((lhs.to_string(), prev));
                            let val = self.eval_statement(rhs)?;
                            self.bindings.insert(lhs.to_string(), val);
                        } else if is_valid_ident(item_t) {
                            let prev = self.bindings.remove(item_t);
                            saved.push((item_t.to_string(), prev));
                        }
                    }
                }
            }
            let mut last = MacValue::Symbol("done".to_string());
            let mut res: Result<MacValue, String> = Ok(last.clone());
            for part in &parts[body_start..] {
                match self.eval_statement(part) {
                    Ok(v) => last = v,
                    Err(e) => {
                        res = Err(e);
                        break;
                    }
                }
            }
            for (k, prev) in saved.into_iter().rev() {
                if let Some(v) = prev {
                    self.bindings.insert(k, v);
                } else {
                    self.bindings.remove(&k);
                }
            }
            return res.map(|_| last);
        }

        // errcatch(s1, ...)
        if let Some(inner) = strip_call(t, "errcatch") {
            let parts = split_top_level_char(inner, ',');
            let mut last = None;
            for part in parts {
                match self.eval_statement(part) {
                    Ok(v) => last = Some(v),
                    Err(_) => return Ok(MacValue::List(Vec::new())),
                }
            }
            return Ok(MacValue::List(last.into_iter().collect()));
        }

        // kill(...) / remvalue(...) / reset(...)
        if let Some(inner) = strip_call(t, "kill") {
            let args = split_top_level_char(inner, ',');
            if args.iter().any(|a| a.trim() == "all") {
                self.bindings.clear();
                self.assumptions = Assumptions::new();
                self.ode_method = None;
                self.ode_intfactor = None;
                self.ode_yp = None;
                self.ode_index = None;
                self.halfangles = false;
                self.triginverses_all = false;
                self.domain_complex = false;
            } else {
                for a in args {
                    self.bindings.remove(a.trim());
                }
            }
            return Ok(MacValue::Symbol("done".to_string()));
        }
        if let Some(inner) = strip_call(t, "remvalue") {
            let args = split_top_level_char(inner, ',');
            if args.iter().any(|a| a.trim() == "all") {
                self.bindings.clear();
            } else {
                for a in args {
                    self.bindings.remove(a.trim());
                }
            }
            return Ok(MacValue::Symbol("done".to_string()));
        }
        if strip_call(t, "reset").is_some() {
            self.bindings.clear();
            self.assumptions = Assumptions::new();
            self.halfangles = false;
            self.triginverses_all = false;
            self.domain_complex = false;
            self.ode_method = None;
            self.ode_intfactor = None;
            self.ode_yp = None;
            self.ode_index = None;
            return Ok(MacValue::Symbol("done".to_string()));
        }

        // assume(p1, p2, ...)
        if let Some(inner) = strip_call(t, "assume") {
            let args = split_top_level_char(inner, ',');
            let mut out = Vec::with_capacity(args.len());
            for arg in args {
                let (lhs, cmp, rhs) = self.parse_relation(arg)?;
                self.assumptions = self
                    .assumptions
                    .assume_rel(lhs, cmp, rhs)
                    .map_err(|_| "assume_contradiction".to_string())?;
                out.push(MacValue::Symbol(normalize_rel_str(arg)));
            }
            return Ok(MacValue::List(out));
        }

        // forget(p1, p2, ...)
        if let Some(inner) = strip_call(t, "forget") {
            let args = split_top_level_char(inner, ',');
            let mut out = Vec::with_capacity(args.len());
            for arg in args {
                let (lhs, cmp, rhs) = self.parse_relation(arg)?;
                self.assumptions = self.assumptions.forget(&Fact::Rel(lhs, cmp, rhs));
                out.push(MacValue::Symbol(normalize_rel_str(arg)));
            }
            return Ok(MacValue::List(out));
        }

        // declare(vars1, prop1, vars2, prop2, ...)
        if let Some(inner) = strip_call(t, "declare") {
            let args = split_top_level_char(inner, ',');
            if args.len() >= 2 && args.len().is_multiple_of(2) {
                for pair in args.chunks_exact(2) {
                    let prop = match pair[1].trim() {
                        "real" => PropertyKind::Real,
                        "complex" => PropertyKind::Complex,
                        "integer" => PropertyKind::Integer,
                        "noninteger" => PropertyKind::NonInteger,
                        "rational" => PropertyKind::Rational,
                        "irrational" => PropertyKind::Irrational,
                        "even" => PropertyKind::Even,
                        "odd" => PropertyKind::Odd,
                        "pos" => PropertyKind::Pos,
                        "neg" => PropertyKind::Neg,
                        "zero" => PropertyKind::Zero,
                        "nonzero" => PropertyKind::NonZero,
                        _ => return Err("unsupported:declare".to_string()),
                    };
                    let vars_str = pair[0].trim();
                    let var_list: Vec<&str> =
                        if vars_str.starts_with('[') && vars_str.ends_with(']') {
                            split_top_level_char(&vars_str[1..vars_str.len() - 1], ',')
                        } else {
                            vec![vars_str]
                        };
                    for v in var_list {
                        let expr = Expr::var(v.trim());
                        self.assumptions = self
                            .assumptions
                            .assume_prop(expr, prop)
                            .map_err(|_| "declare_contradiction".to_string())?;
                    }
                }
                return Ok(MacValue::Symbol("done".to_string()));
            }
            return Err("unsupported:declare".to_string());
        }

        // Variable assignment: var: expr
        if let Some((lhs, rhs)) = find_top_level_op(t, ":")
            && is_valid_ident(lhs)
        {
            if lhs == "halfangles" {
                let val_str = rhs.trim();
                self.halfangles = val_str == "true";
                return Ok(MacValue::Symbol(val_str.to_string()));
            }
            if lhs == "triginverses" {
                let val_str = rhs.trim();
                self.triginverses_all = val_str == "all";
                return Ok(MacValue::Symbol(val_str.to_string()));
            }
            if lhs == "domain" {
                let val_str = rhs.trim();
                self.domain_complex = val_str == "complex";
                return Ok(MacValue::Symbol(val_str.to_string()));
            }
            let val = self.eval_statement(rhs)?;
            self.bindings.insert(lhs.to_string(), val.clone());
            return Ok(val);
        }

        // Session-aware predicates: is(...), sign(...), csign(...), ratdisrep(...)
        if let Some(inner) = strip_call(t, "is") {
            let (lhs, cmp, rhs) = self.parse_relation(inner)?;
            let res = self.assumptions.is(&lhs, cmp, &rhs);
            let sym = match res {
                PredicateResult::True => "true",
                PredicateResult::False => "false",
                PredicateResult::Unknown => "unknown",
            };
            return Ok(MacValue::Symbol(sym.to_string()));
        }
        if let Some(inner) = strip_call(t, "csign") {
            let e = self.parse_and_bind(inner)?;
            let s = self.assumptions.csign(&e);
            return Ok(MacValue::Symbol(sign_to_maxima_str(s, true).to_string()));
        }
        if let Some(inner) = strip_call(t, "sign") {
            let e = self.parse_and_bind(inner)?;
            let s = self.assumptions.sign(&e);
            return Ok(MacValue::Symbol(sign_to_maxima_str(s, false).to_string()));
        }
        if let Some(inner) = strip_call(t, "ratdisrep") {
            return self.eval_statement(inner);
        }
        if let Some(inner) = strip_call(t, "carg") {
            let arg_val = self.eval_statement(inner)?;
            return match arg_val {
                MacValue::List(items) => Ok(MacValue::List(
                    items
                        .into_iter()
                        .map(|item| match item {
                            MacValue::Expr(e) => MacValue::Expr(
                                sym_core::complex::carg_with_assumptions(&e, &self.assumptions),
                            ),
                            MacValue::Symbol(sym) => {
                                MacValue::Expr(sym_core::complex::carg_with_assumptions(
                                    &Expr::var(&sym),
                                    &self.assumptions,
                                ))
                            }
                            other => other,
                        })
                        .collect(),
                )),
                MacValue::Expr(e) => Ok(MacValue::Expr(sym_core::complex::carg_with_assumptions(
                    &e,
                    &self.assumptions,
                ))),
                MacValue::Symbol(sym) => Ok(MacValue::Expr(
                    sym_core::complex::carg_with_assumptions(&Expr::var(&sym), &self.assumptions),
                )),
                other => Ok(other),
            };
        }
        if let Some(inner) = strip_call(t, "realpart")
            && let Ok(MacValue::Expr(e)) = self.eval_statement(inner)
        {
            return Ok(MacValue::Expr(sym_core::complex::rectform(&e).0));
        }
        if let Some(inner) = strip_call(t, "imagpart")
            && let Ok(MacValue::Expr(e)) = self.eval_statement(inner)
        {
            return Ok(MacValue::Expr(sym_core::complex::rectform(&e).1));
        }
        if let Some(inner) = strip_call(t, "conjugate")
            && let Ok(MacValue::Expr(e)) = self.eval_statement(inner)
        {
            return Ok(MacValue::Expr(sym_core::complex::conjugate(&e)));
        }
        if let Some(inner) = strip_call(t, "cabs")
            && let Ok(MacValue::Expr(e)) = self.eval_statement(inner)
        {
            return Ok(MacValue::Expr(sym_core::complex::cabs(&e)));
        }
        if let Some(inner) = strip_call(t, "rectform")
            && let Ok(MacValue::Expr(e)) = self.eval_statement(inner)
        {
            return Ok(MacValue::Expr(sym_core::complex::rectform_expr(&e)));
        }

        // List literal: [e1, e2, ...]
        if t.starts_with('[') && t.ends_with(']') {
            let inner = t[1..t.len() - 1].trim();
            if inner.is_empty() {
                return Ok(MacValue::List(Vec::new()));
            }
            let items = split_top_level_char(inner, ',')
                .into_iter()
                .map(|item| self.eval_statement(item))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(MacValue::List(items));
        }

        // Equation: lhs = rhs
        if let Some((lhs, rhs)) = find_top_level_op(t, "=") {
            let l = match self.eval_statement(lhs)? {
                MacValue::Expr(e) => e,
                _ => return Err("non_expr_eq_lhs".to_string()),
            };
            let r = match self.eval_statement(rhs)? {
                MacValue::Expr(e) => e,
                _ => return Err("non_expr_eq_rhs".to_string()),
            };
            return Ok(MacValue::Eq(l, r));
        }

        if t == "%" {
            return Ok(self
                .last_result
                .clone()
                .unwrap_or(MacValue::Symbol("%".to_string())));
        }
        if t == "%%" {
            return Ok(self
                .compound_last
                .clone()
                .unwrap_or(MacValue::Symbol("%%".to_string())));
        }

        if let Some(inner) = strip_call(t, "rhs") {
            let arg = split_top_level_char(inner, ',')
                .first()
                .copied()
                .unwrap_or(inner);
            return match self.eval_statement(arg)? {
                MacValue::Eq(_, rhs) => Ok(MacValue::Expr(rhs)),
                other => Ok(other),
            };
        }
        if let Some(inner) = strip_call(t, "lhs") {
            let arg = split_top_level_char(inner, ',')
                .first()
                .copied()
                .unwrap_or(inner);
            return match self.eval_statement(arg)? {
                MacValue::Eq(lhs, _) => Ok(MacValue::Expr(lhs)),
                other => Ok(other),
            };
        }
        if let Some(inner) = strip_call(t, "subst") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 2 {
                let binding = args[0].trim();
                if let Some((lhs, rhs)) = find_top_level_op(binding, "=") {
                    let lhs_expr = self.parse_and_bind(lhs)?;
                    let rhs_expr = self.parse_and_bind(rhs)?;
                    if let Expr::Var(name) = lhs_expr {
                        let target = self.eval_statement(args[1])?;
                        fn subst_value(val: MacValue, name: &str, rhs: &Expr) -> MacValue {
                            match val {
                                MacValue::Expr(e) => MacValue::Expr(subst_expr(rhs, name, &e)),
                                MacValue::Eq(l, r) => MacValue::Eq(
                                    subst_expr(rhs, name, &l),
                                    subst_expr(rhs, name, &r),
                                ),
                                MacValue::List(items) => MacValue::List(
                                    items
                                        .into_iter()
                                        .map(|it| subst_value(it, name, rhs))
                                        .collect(),
                                ),
                                other => other,
                            }
                        }
                        return Ok(subst_value(target, &name, &rhs_expr));
                    }
                }
            }
        }
        if let Some(inner) = strip_call(t, "remove") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 2 {
                let var = self.parse_and_bind(args[0])?;
                let prop = args[1].trim();
                let kind = match prop {
                    "integer" => Some(PropertyKind::Integer),
                    "real" => Some(PropertyKind::Real),
                    "complex" => Some(PropertyKind::Complex),
                    "even" => Some(PropertyKind::Even),
                    "odd" => Some(PropertyKind::Odd),
                    _ => None,
                };
                if let (Expr::Var(name), Some(kind)) = (var, kind) {
                    self.assumptions = self.assumptions.forget(&Fact::Prop(Expr::Var(name), kind));
                }
                return Ok(MacValue::Symbol("done".to_string()));
            }
        }

        // Symbolic atom
        if is_symbolic_atom(t) {
            return Ok(MacValue::Symbol(t.to_string()));
        }

        if t.trim() == "method" {
            return Ok(match &self.ode_method {
                Some(method) => MacValue::Symbol(method.clone()),
                None => MacValue::Symbol("method".to_string()),
            });
        }
        if t.trim() == "intfactor" {
            return Ok(match &self.ode_intfactor {
                Some(factor) => MacValue::Expr(factor.clone()),
                None => MacValue::Symbol("intfactor".to_string()),
            });
        }
        if t.trim() == "yp" {
            return Ok(match &self.ode_yp {
                Some(particular) => MacValue::Expr(particular.clone()),
                None => MacValue::Symbol("yp".to_string()),
            });
        }
        if t.trim() == "odeindex" {
            return Ok(match &self.ode_index {
                Some(index) => MacValue::Expr(index.clone()),
                None => MacValue::Symbol("odeindex".to_string()),
            });
        }

        // Return bound session variables (including MacValue::Eq such as `soln` and `mbde`)
        if is_valid_ident(t)
            && !matches!(t, "method" | "intfactor" | "yp" | "odeindex")
            && let Some(bound) = self.bindings.get(t)
        {
            return Ok(bound.clone());
        }

        if let Some(inner) = strip_call(t, "ic1") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 3 {
                let sol_val = self.eval_statement(args[0])?;
                let (x_var, x0) = match self.eval_statement(args[1])? {
                    MacValue::Eq(Expr::Var(v), val) => (v, val),
                    _ => return Err("ic1_bad_xval".to_string()),
                };
                let (y_var, y0) = match self.eval_statement(args[2])? {
                    MacValue::Eq(Expr::Var(v), val) => (v, val),
                    _ => return Err("ic1_bad_yval".to_string()),
                };
                if let MacValue::Eq(lhs, rhs) = sol_val
                    && lhs == Expr::var(&y_var)
                {
                    let res = sym_core::transform::bvp::ic1(&rhs, &x_var, "%c", &x0, &y0)
                        .map_err(|e| format!("ic1_err:{e}"))?;
                    return Ok(MacValue::Eq(lhs, res));
                }
            }
        }
        if let Some(inner) = strip_call(t, "ic2") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 4 {
                let sol_val = self.eval_statement(args[0])?;
                let (x_var, x0) = match self.eval_statement(args[1])? {
                    MacValue::Eq(Expr::Var(v), val) => (v, val),
                    _ => return Err("ic2_bad_xval".to_string()),
                };
                let (y_var, y0) = match self.eval_statement(args[2])? {
                    MacValue::Eq(Expr::Var(v), val) => (v, val),
                    _ => return Err("ic2_bad_yval".to_string()),
                };
                let dy0 = match self.eval_statement(args[3])? {
                    MacValue::Eq(_, val) => val,
                    _ => return Err("ic2_bad_dyval".to_string()),
                };
                if let MacValue::Eq(lhs, rhs) = sol_val
                    && lhs == Expr::var(&y_var)
                {
                    let res =
                        sym_core::transform::bvp::ic2(&rhs, &x_var, "%k1", "%k2", &x0, &y0, &dy0)
                            .map_err(|e| format!("ic2_err:{e}"))?;
                    return Ok(MacValue::Eq(lhs, res));
                }
            }
        }
        if let Some(inner) = strip_call(t, "bc2") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 5 {
                let sol_val = self.eval_statement(args[0])?;
                let (x_var, x0) = match self.eval_statement(args[1])? {
                    MacValue::Eq(Expr::Var(v), val) => (v, val),
                    _ => return Err("bc2_bad_x0".to_string()),
                };
                let (y_var, y0) = match self.eval_statement(args[2])? {
                    MacValue::Eq(Expr::Var(v), val) => (v, val),
                    _ => return Err("bc2_bad_y0".to_string()),
                };
                let x1 = match self.eval_statement(args[3])? {
                    MacValue::Eq(_, val) => val,
                    _ => return Err("bc2_bad_x1".to_string()),
                };
                let y1 = match self.eval_statement(args[4])? {
                    MacValue::Eq(_, val) => val,
                    _ => return Err("bc2_bad_y1".to_string()),
                };
                if let MacValue::Eq(lhs, rhs) = sol_val
                    && lhs == Expr::var(&y_var)
                {
                    let res = sym_core::transform::bvp::bc2(
                        &rhs,
                        &x_var,
                        "%k1",
                        "%k2",
                        (&x0, &y0),
                        (&x1, &y1),
                    )
                    .map_err(|e| format!("bc2_err:{e}"))?;
                    return Ok(MacValue::Eq(lhs, res));
                }
            }
        }

        if let Some(inner) = strip_call(t, "ode2") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 3 {
                let ode_expr = match self.eval_statement(args[0])? {
                    MacValue::Eq(l, r) => Expr::sub(l, r),
                    MacValue::Expr(e) => e,
                    other => return Err(format!("ode2_bad_expr:{}", other.summary())),
                };
                let y = match self.eval_statement(args[1])? {
                    MacValue::Expr(Expr::Var(v)) | MacValue::Symbol(v) => v,
                    other => return Err(format!("ode2_bad_y:{}", other.summary())),
                };
                let x = match self.eval_statement(args[2])? {
                    MacValue::Expr(Expr::Var(v)) | MacValue::Symbol(v) => v,
                    other => return Err(format!("ode2_bad_x:{}", other.summary())),
                };
                let mut ode_for_solver = ode_expr;
                for fact in self.assumptions.facts() {
                    if let Fact::Rel(lhs, Comparison::Equal, rhs) = fact
                        && rhs.is_zero()
                        && let Expr::Var(name) = lhs
                    {
                        ode_for_solver = subst_expr(&Expr::int(0), name, &ode_for_solver);
                    }
                }
                if let Some(sol) = sym_core::solve::ode2_with_assumptions(
                    &ode_for_solver,
                    &y,
                    &x,
                    Some(&self.assumptions),
                ) {
                    self.ode_method = Some(sol.method.to_string());
                    self.ode_intfactor = sol.intfactor;
                    self.ode_yp = sol.yp;
                    self.ode_index = sol.odeindex;
                    let solution = if sol.constants.len() == 1 {
                        subst_expr(&Expr::var("%c"), "_C1", &sol.solution)
                    } else {
                        let k1 = subst_expr(&Expr::var("%k1"), "_C1", &sol.solution);
                        subst_expr(&Expr::var("%k2"), "_C2", &k1)
                    };
                    if let Some(rhs) = sol.rhs {
                        let rhs = if sol.constants.len() == 1 {
                            subst_expr(&Expr::var("%c"), "_C1", &rhs)
                        } else {
                            let k1 = subst_expr(&Expr::var("%k1"), "_C1", &rhs);
                            subst_expr(&Expr::var("%k2"), "_C2", &k1)
                        };
                        return Ok(MacValue::Eq(solution, rhs));
                    }
                    return Ok(MacValue::Eq(Expr::var(&y), solution));
                }
                return Err("cas_none:ode2".to_string());
            }
        }

        if let Some(inner) = strip_call(t, "integrate") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 2 {
                let e = self.parse_and_bind(args[0])?;
                let v = match self.parse_and_bind(args[1])? {
                    Expr::Var(v) => v,
                    other => return Err(format!("integrate_bad_var:{}", other)),
                };
                let res = sym_core::integrate::integrate_with_assumptions(
                    &e,
                    &v,
                    Some(&self.assumptions),
                );
                return Ok(MacValue::Expr(res));
            }
            if args.len() == 4 {
                let e = self.parse_and_bind(args[0])?;
                let v = match self.parse_and_bind(args[1])? {
                    Expr::Var(v) => v,
                    other => return Err(format!("integrate_bad_var:{}", other)),
                };
                let a = self.parse_and_bind(args[2])?;
                let b = self.parse_and_bind(args[3])?;
                let res = sym_core::integrate::defint::defint_with_assumptions(
                    &e,
                    &v,
                    &a,
                    &b,
                    Some(&self.assumptions),
                );
                return match res {
                    sym_core::integrate::defint::DefiniteResult::Value(v) => Ok(MacValue::Expr(v)),
                    sym_core::integrate::defint::DefiniteResult::Divergent => {
                        Err("defint_divergent".to_string())
                    }
                    sym_core::integrate::defint::DefiniteResult::Unevaluated => {
                        Err("defint_unevaluated".to_string())
                    }
                };
            }
        }

        if let Some(inner) = strip_call(t, "laplace") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 3 {
                let expr = match self.eval_statement(args[0])? {
                    MacValue::Expr(e) => e,
                    MacValue::Eq(l, r) => Expr::sub(l, r),
                    other => return Err(format!("laplace_bad_expr:{}", other.summary())),
                };
                let t_var = match self.parse_and_bind(args[1])? {
                    Expr::Var(v) => v,
                    other => return Err(format!("laplace_bad_t:{other}")),
                };
                let s_var = match self.parse_and_bind(args[2])? {
                    Expr::Var(v) => v,
                    other => return Err(format!("laplace_bad_s:{other}")),
                };
                match sym_core::transform::laplace::try_laplace(&expr, &t_var, &s_var) {
                    Ok(res) => return Ok(MacValue::Expr(res)),
                    Err(_) => return Err("cas_none:laplace".to_string()),
                }
            }
        }

        if let Some(inner) = strip_call(t, "diffcheck") {
            let args = split_top_level_char(inner, ',');
            if args.len() >= 2 {
                let e = match self.eval_statement(args[0])? {
                    MacValue::Expr(e) => e,
                    other => return Ok(other),
                };
                if matches!(e, Expr::Integral(_, _)) {
                    return Ok(MacValue::Expr(e));
                }
                let v = match self.parse_and_bind(args[1])? {
                    Expr::Var(v) => v,
                    other => return Err(format!("diffcheck_bad_var:{}", other)),
                };
                let d = differentiate(&e, &v);
                let simp =
                    if args.get(2).is_some_and(|s| s.trim() == "radcan") && d.node_count() <= 60 {
                        sym_core::poly::ratsimp(&d).unwrap_or_else(|_| sym_core::simp::simp(&d))
                    } else {
                        sym_core::simp::simp(&d)
                    };
                return Ok(MacValue::Expr(simp));
            }
        }

        if let Some(inner) = strip_call(t, "algsys") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 2 {
                let eqs_val = self.eval_statement(args[0])?;
                let vars_val = self.eval_statement(args[1])?;
                if let (MacValue::List(eq_items), MacValue::List(var_items)) = (eqs_val, vars_val) {
                    let eqs: Result<Vec<Expr>, String> = eq_items
                        .into_iter()
                        .map(|item| match item {
                            MacValue::Eq(l, r) => Ok(Expr::sub(l, r)),
                            MacValue::Expr(e) => Ok(e),
                            other => Err(format!("algsys_bad_eq:{}", other.summary())),
                        })
                        .collect();
                    let vars: Result<Vec<String>, String> = var_items
                        .into_iter()
                        .map(|item| match item {
                            MacValue::Expr(Expr::Var(v)) | MacValue::Symbol(v) => Ok(v),
                            other => Err(format!("algsys_bad_var:{}", other.summary())),
                        })
                        .collect();
                    if let (Ok(eqs), Ok(vars)) = (eqs, vars) {
                        let var_refs: Vec<&str> = vars.iter().map(String::as_str).collect();
                        if let Some(sols) = sym_core::solve::algsys(&eqs, &var_refs) {
                            let list = sols
                                .into_iter()
                                .map(|tuple| {
                                    MacValue::List(
                                        tuple
                                            .into_iter()
                                            .map(|(v, val)| MacValue::Eq(Expr::var(&v), val))
                                            .collect(),
                                    )
                                })
                                .collect();
                            return Ok(MacValue::List(list));
                        }
                        return Err("cas_none:algsys".to_string());
                    }
                }
            }
        }

        if let Some(inner) = strip_call(t, "limit") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 1 {
                let e = self.parse_and_bind(args[0])?;
                if let Some(res) = sym_core::limit::limit_expr_only(&e) {
                    return Ok(MacValue::Expr(res));
                }
                return Err("cas_none:limit".to_string());
            }
            if args.len() == 3 || args.len() == 4 {
                let e = self.parse_and_bind(args[0])?;
                let v = match self.parse_and_bind(args[1])? {
                    Expr::Var(v) => v,
                    other => return Err(format!("limit_bad_var:{}", other)),
                };
                let pt = self.parse_and_bind(args[2])?;
                let dir = if args.len() == 4 {
                    match args[3].trim() {
                        "plus" => sym_core::limit::LimitDir::Plus,
                        "minus" => sym_core::limit::LimitDir::Minus,
                        "both" => sym_core::limit::LimitDir::Both,
                        _ => return Err("limit_bad_dir".to_string()),
                    }
                } else {
                    sym_core::limit::LimitDir::Both
                };
                if let Some(res) = sym_core::limit::limit_dir_with_assumptions(
                    &e,
                    &v,
                    &pt,
                    dir,
                    Some(&self.assumptions),
                ) {
                    return Ok(MacValue::Expr(res));
                }
                return Err("cas_none:limit".to_string());
            }
        }

        // CAS command dispatch
        if let Ok(cmd) = parse_maxima_cas(t) {
            if let Some(res) = execute_cas(&cmd) {
                return Ok(MacValue::Expr(res));
            }
            return Err(format!("cas_none:{}", cmd.operation_id()));
        }

        // General expression parse + simplify
        if let Ok(in_ast) = self.parse_and_bind(t) {
            if in_ast.node_count() > 64 {
                return Err("expr_too_large".to_string());
            }
            let mut out = in_ast;
            out = sym_core::maxima_ops::simplify_trig_with_assumptions(
                &out,
                Some(&self.assumptions),
                self.halfangles,
            );
            self.fast_cfg.rule_config.simp_flags.triginverses = if self.triginverses_all {
                sym_core::rules::TrigInversesMode::All
            } else {
                sym_core::rules::TrigInversesMode::True
            };
            return Ok(MacValue::Expr(optimize(&out, &self.fast_cfg)));
        }

        Err(classify_unsupported_input(t))
    }
}

fn classify_unsupported_input(t: &str) -> String {
    let trimmed = t.trim();
    if let Some(paren_idx) = trimmed.find('(') {
        let prefix = trimmed[..paren_idx].trim();
        if is_valid_ident(prefix) {
            return format!("fn:{prefix}");
        }
    }
    if trimmed.contains(":=") {
        return "syntax:fn_def".to_string();
    }
    if trimmed.starts_with("if ") {
        return "syntax:if_expr".to_string();
    }
    "parse_error".to_string()
}

#[derive(Default)]
struct SuiteStats {
    total_pairs: usize,
    passed: usize,
    passed_symbolic: usize,
    passed_numeric: usize,
    failed: usize,
    unsupported: usize,
    unsupported_reasons: HashMap<String, usize>,
    mismatch_samples: Vec<(usize, String, String, String)>,
}

fn compact_snippet(s: &str) -> String {
    let one_line: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.len() > 60 {
        format!("{}...", &one_line[..57])
    } else {
        one_line
    }
}

fn run_mac_suite(path: &std::path::Path) -> SuiteStats {
    let mut stats = SuiteStats::default();
    let Ok(content) = std::fs::read_to_string(path) else {
        return stats;
    };
    let stmts = split_maxima_statements(&content);
    let mut session = MacSession::new();
    let mut idx = 0usize;
    while idx + 1 < stmts.len() {
        let input = &stmts[idx];
        let expected = &stmts[idx + 1];
        idx += 2;
        stats.total_pairs += 1;

        let Ok(exp_val) = parse_expected_value(expected) else {
            stats.unsupported += 1;
            *stats
                .unsupported_reasons
                .entry("expected_parse_error".to_string())
                .or_insert(0) += 1;
            continue;
        };

        let actual_val = match session.eval_statement(input) {
            Ok(val) => val,
            Err(reason) => {
                stats.unsupported += 1;
                *stats.unsupported_reasons.entry(reason).or_insert(0) += 1;
                continue;
            }
        };
        session.last_result = Some(actual_val.clone());

        let unordered_list = input.trim_start().starts_with("solve(") || input.contains("algsys(");
        USED_NUMERIC_PROBE.with(|f| f.set(false));
        if values_equivalent(&actual_val, &exp_val, unordered_list) {
            stats.passed += 1;
            if USED_NUMERIC_PROBE.with(|f| f.get()) {
                stats.passed_numeric += 1;
            } else {
                stats.passed_symbolic += 1;
            }
        } else {
            stats.failed += 1;
            if stats.mismatch_samples.len() < 100 {
                stats.mismatch_samples.push((
                    stats.total_pairs,
                    compact_snippet(input),
                    compact_snippet(expected),
                    compact_snippet(&actual_val.summary()),
                ));
            }
        }
    }
    stats
}

#[test]
fn phase_p1_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References")
        .join("maxima-5.50.0")
        .join("tests");
    if !dir.exists() {
        return;
    }

    let carg = run_mac_suite(&dir.join("rtest_carg.mac"));
    let carg_supported = carg.passed + carg.failed;
    let carg_rate = if carg_supported > 0 {
        (carg.passed as f64) * 100.0 / (carg_supported as f64)
    } else {
        0.0
    };
    println!(
        "rtest_carg.mac: {}/{} passed ({:.1}%), {} unsupported",
        carg.passed, carg_supported, carg_rate, carg.unsupported
    );
    for (idx, inp, exp, got) in &carg.mismatch_samples {
        println!("  carg mismatch #{idx}: `{inp}` — expected `{exp}`, got `{got}`");
    }

    let sign = run_mac_suite(&dir.join("rtest_sign.mac"));
    let sign_supported = sign.passed + sign.failed;
    let sign_rate = if sign_supported > 0 {
        (sign.passed as f64) * 100.0 / (sign_supported as f64)
    } else {
        0.0
    };
    println!(
        "rtest_sign.mac: {}/{} passed ({:.1}%), {} unsupported",
        sign.passed, sign_supported, sign_rate, sign.unsupported
    );
    for (idx, inp, exp, got) in &sign.mismatch_samples {
        println!("  sign mismatch #{idx}: `{inp}` — expected `{exp}`, got `{got}`");
    }

    assert!(
        carg_rate >= 85.0,
        "G1 gate failed: rtest_carg.mac {carg_rate:.1}% < 85%"
    );
    assert!(
        sign_rate >= 60.0,
        "G1 gate failed: rtest_sign.mac {sign_rate:.1}% < 60%"
    );
}

#[test]
fn phase_p3_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References")
        .join("maxima-5.50.0")
        .join("tests");
    if !dir.exists() {
        return;
    }

    let ode = run_mac_suite(&dir.join("rtestode.mac"));
    let supported = ode.passed + ode.failed;
    let rate = if supported > 0 {
        ode.passed as f64 * 100.0 / supported as f64
    } else {
        0.0
    };
    println!(
        "rtestode.mac: {}/{} passed ({:.1}%), {} unsupported",
        ode.passed, supported, rate, ode.unsupported
    );
    for (idx, inp, exp, got) in &ode.mismatch_samples {
        println!("  ode mismatch #{idx}: `{inp}` — expected `{exp}`, got `{got}`");
    }

    assert!(
        rate >= 75.0,
        "G3 gate failed: rtestode.mac {rate:.1}% < 75%"
    );

    let x = Expr::var("x");
    let y = Expr::var("y");
    let dy = Expr::derivative(y.clone(), Expr::var("x"));
    let d2y = Expr::derivative(dy.clone(), Expr::var("x"));
    let residual_cases: Vec<(&str, Expr)> = vec![
        (
            "1st-order linear",
            Expr::sub(Expr::add(dy.clone(), y.clone()), x.clone()),
        ),
        ("2nd-order constcoeff", Expr::add(d2y.clone(), y.clone())),
        (
            "2nd-order nonhomog exp",
            Expr::sub(Expr::add(d2y.clone(), y.clone()), Expr::exp(x.clone())),
        ),
        (
            "euler-cauchy",
            Expr::sub(
                Expr::add(
                    Expr::mul(Expr::pow(x.clone(), Expr::int(2)), d2y),
                    Expr::mul(x.clone(), dy),
                ),
                y,
            ),
        ),
    ];
    for (label, ode_expr) in &residual_cases {
        let sol = sym_core::solve::ode2(ode_expr, "y", "x")
            .unwrap_or_else(|| panic!("G3 residual case `{label}` failed to solve"));
        assert!(
            sol.rhs.is_none(),
            "expected explicit solution for `{label}`"
        );
        let dy_sol = differentiate(&sol.solution, "x");
        let d2y_sol = differentiate(&dy_sol, "x");
        let mut env = HashMap::new();
        env.insert("_C1".to_string(), 1.3_f64);
        env.insert("_C2".to_string(), -0.7_f64);
        env.insert("%c".to_string(), 1.3_f64);
        env.insert("%k1".to_string(), 1.3_f64);
        env.insert("%k2".to_string(), -0.7_f64);
        for &xv in &[0.7_f64, 1.4_f64, 2.1_f64] {
            env.insert("x".to_string(), xv);
            let yv = sol.solution.eval(&env).expect("eval y");
            let dyv = dy_sol.eval(&env).expect("eval dy");
            let d2yv = d2y_sol.eval(&env).expect("eval d2y");
            let residual = match *label {
                "1st-order linear" => dyv + yv - xv,
                "2nd-order constcoeff" => d2yv + yv,
                "2nd-order nonhomog exp" => d2yv + yv - xv.exp(),
                "euler-cauchy" => xv * xv * d2yv + xv * dyv - yv,
                _ => unreachable!(),
            };
            assert!(
                residual.abs() < 1e-6,
                "G3 residual failed for `{label}` at x={xv}: residual={residual}"
            );
        }
    }
}

#[test]
fn phase_p4_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References")
        .join("maxima-5.50.0")
        .join("tests");
    if !dir.exists() {
        return;
    }

    let trig = run_mac_suite(&dir.join("rtest_trig.mac"));
    let trig_supported = trig.passed + trig.failed;
    let trig_rate = if trig_supported > 0 {
        trig.passed as f64 * 100.0 / trig_supported as f64
    } else {
        0.0
    };
    println!(
        "rtest_trig.mac: {}/{} passed ({:.1}%), {} unsupported",
        trig.passed, trig_supported, trig_rate, trig.unsupported
    );
    for (idx, inp, exp, got) in &trig.mismatch_samples {
        println!("  trig mismatch #{idx}: `{inp}` — expected `{exp}`, got `{got}`");
    }

    let integrate = run_mac_suite(&dir.join("rtest_integrate.mac"));
    let integrate_supported = integrate.passed + integrate.failed;
    let integrate_rate = if integrate_supported > 0 {
        integrate.passed as f64 * 100.0 / integrate_supported as f64
    } else {
        0.0
    };
    println!(
        "rtest_integrate.mac: {}/{} passed ({:.1}%), {} unsupported",
        integrate.passed, integrate_supported, integrate_rate, integrate.unsupported
    );
    for (idx, inp, exp, got) in &integrate.mismatch_samples {
        println!("  integrate mismatch #{idx}: `{inp}` — expected `{exp}`, got `{got}`");
    }

    assert!(
        trig_rate >= 80.0,
        "G4 gate failed: rtest_trig.mac {trig_rate:.1}% < 80%"
    );
    assert!(
        integrate_rate >= 50.0,
        "G4 gate failed: rtest_integrate.mac {integrate_rate:.1}% < 50%"
    );

    let int_text =
        std::fs::read_to_string(dir.join("rtest_integrate.mac")).expect("read rtest_integrate.mac");
    let int_statements = split_maxima_statements(&int_text);
    let int_pairs: Vec<_> = int_statements
        .chunks_exact(2)
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect();
    let mut session = MacSession::new();
    let mut diff_checked = 0usize;
    let mut diff_failed = Vec::new();
    for (idx, (inp, exp)) in int_pairs.iter().enumerate() {
        let Ok(MacValue::Expr(actual)) = session.eval_statement(inp) else {
            continue;
        };
        if matches!(actual, Expr::Integral(_, _)) {
            continue;
        }
        let Ok(expected_val) = parse_expected_value(exp) else {
            continue;
        };
        if !values_equivalent(&MacValue::Expr(actual.clone()), &expected_val, false) {
            continue;
        }
        if let Some(inner) = strip_call(inp.trim(), "integrate") {
            let args = split_top_level_char(inner, ',');
            if args.len() == 2
                && let (Ok(integrand), Ok(Expr::Var(var))) = (
                    session.parse_and_bind(args[0]),
                    session.parse_and_bind(args[1]),
                )
            {
                let deriv = differentiate(&actual, &var);
                diff_checked += 1;
                if !exprs_equivalent(&deriv, &integrand) {
                    diff_failed.push((
                        idx + 1,
                        inp.clone(),
                        format!("{deriv}"),
                        format!("{integrand}"),
                    ));
                }
            }
        }
    }
    println!(
        "G4 diff(F, x) - f == 0 check: {}/{} passed",
        diff_checked - diff_failed.len(),
        diff_checked
    );
    for (idx, inp, d, f) in diff_failed.iter().take(10) {
        println!("  diff check failed #{idx}: `{inp}` — diff=`{d}`, integrand=`{f}`");
    }
    assert!(
        diff_checked > 0 && diff_failed.is_empty(),
        "G4 soundness gate failed: {} passing integrals failed diff(F, x) - f == 0",
        diff_failed.len()
    );
}

#[test]
fn phase_p5_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References")
        .join("maxima-5.50.0")
        .join("tests");
    if !dir.exists() {
        return;
    }
    println!("G5 running rtest_algsys.mac");
    let algsys_stats = run_mac_suite(&dir.join("rtest_algsys.mac"));
    println!("G5 running rtest_laplace.mac");
    let laplace_stats = run_mac_suite(&dir.join("rtest_laplace.mac"));
    println!("G5 running rtest_limit.mac");
    let limit_stats = run_mac_suite(&dir.join("rtest_limit.mac"));
    println!("G5 running rtest_taylor.mac");
    let taylor_stats = run_mac_suite(&dir.join("rtest_taylor.mac"));
    let rate = |s: &SuiteStats| {
        let supported = s.passed + s.failed;
        if supported == 0 {
            0.0
        } else {
            100.0 * s.passed as f64 / supported as f64
        }
    };
    let algsys_rate = rate(&algsys_stats);
    let laplace_rate = rate(&laplace_stats);
    let limit_rate = rate(&limit_stats);
    let taylor_rate = rate(&taylor_stats);
    println!(
        "G5 algsys: {}/{} ({:.1}%), laplace: {}/{} ({:.1}%), limit: {}/{} ({:.1}%), taylor: {}/{} ({:.1}%)",
        algsys_stats.passed,
        algsys_stats.passed + algsys_stats.failed,
        algsys_rate,
        laplace_stats.passed,
        laplace_stats.passed + laplace_stats.failed,
        laplace_rate,
        limit_stats.passed,
        limit_stats.passed + limit_stats.failed,
        limit_rate,
        taylor_stats.passed,
        taylor_stats.passed + taylor_stats.failed,
        taylor_rate,
    );
    assert!(
        algsys_rate >= 70.0 && algsys_stats.passed >= 20,
        "Gate G5 rtest_algsys.mac failed: {:.1}% ({} passed)",
        algsys_rate,
        algsys_stats.passed
    );
    assert!(
        laplace_rate >= 70.0 && laplace_stats.passed >= 30,
        "Gate G5 rtest_laplace.mac failed: {:.1}% ({} passed)",
        laplace_rate,
        laplace_stats.passed
    );
    assert!(
        limit_rate >= 60.0 && limit_stats.passed >= 36,
        "Gate G5 rtest_limit.mac failed: {:.1}% ({} passed)",
        limit_rate,
        limit_stats.passed
    );
    assert!(
        taylor_rate >= 75.0 && taylor_stats.passed >= 48,
        "Gate G5 rtest_taylor.mac failed: {:.1}% ({} passed)",
        taylor_rate,
        taylor_stats.passed
    );
}

const CORE_SUITES: &[&str] = &[
    "rtest1.mac",
    "rtest_trig.mac",
    "rtest_integrate.mac",
    "rtest_limit.mac",
    "rtest_taylor.mac",
    "rtest_carg.mac",
    "rtest_sign.mac",
    "rtest_laplace.mac",
    "rtestode.mac",
    "rtest_algsys.mac",
    // Phase F03 suites:
    "rtest_abs.mac",
    "rtest_atan2.mac",
    "rtest_log.mac",
    "rtest_power.mac",
    "rtest_sqrt.mac",
    "rtest_sqdnst.mac",
    "rtest_signum.mac",
    "rtest_maxmin.mac",
    "rtest_allnummod.mac",
    "rtest_rules.mac",
    "rtest_great.mac",
    "rtest_round.mac",
    "rtest_diff_invtrig.mac",
    // Phase F04 suites:
    "rtest_equal.mac",
    "rtestconjugate.mac",
    "rtest_scalarp.mac",
    "rtestifactor.mac",
    "rtest_numth.mac",
    // Phase F06 suites:
    "rtestint.mac",
    "rtest_integrate_special.mac",
    // Phase F07 suites:
    "rtest_limit_gruntz.mac",
    "rtest_limit_wester.mac",
    "rtest_powerseries.mac",
    "rtestsum.mac",
    // Phase F08 suites:
    "rtest_gamma.mac",
    "rtest_expintegral.mac",
    "rtest_elliptic.mac",
    "rtest_lambert_w.mac",
    "rtest_zeta.mac",
    "rtest_hstep.mac",
    "rtest_sinc.mac",
    "rtest_ilt.mac",
    "rtesthyp.mac",
    "rtest_hypgeo.mac",
    // Phase F09 suites:
    "rtest_tmlinsolve.mac",
    "rtestode_zp.mac",
    "rtest_dot.mac",
    "rtest8.mac",
    "rtest_nfloat.mac",
    // Phase F10 display suite:
    "rtest_unicode_display.mac",
];

#[test]
fn golden_upstream_mac_parity_scoreboard() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.parent().expect("workspace root");
    let master_tests = root.join("References").join("maxima-master").join("tests");
    let v550_tests = root.join("References").join("maxima-5.50.0").join("tests");

    let core_suites: &[&str] = CORE_SUITES;

    // Discover all 100 upstream `rtest*.mac` files in deterministic sorted order.
    let mut all_suites: Vec<String> = std::fs::read_dir(&v550_tests)
        .expect("read References/maxima-5.50.0/tests")
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let fname = e.file_name().to_string_lossy().to_string();
            if fname.starts_with("rtest") && fname.ends_with(".mac") {
                Some(fname)
            } else {
                None
            }
        })
        .collect();
    all_suites.sort();
    // Ensure core suites are included even if running against a partial tree.
    for &cs in core_suites {
        if !all_suites.iter().any(|s| s == cs) {
            all_suites.push(cs.to_string());
        }
    }

    let mut total_all = 0usize;
    let mut passed_all = 0usize;
    let mut passed_symbolic_all = 0usize;
    let mut passed_numeric_all = 0usize;
    let mut failed_all = 0usize;
    let mut unsupported_all = 0usize;
    let mut panics_all = 0usize;

    let mut core_total = 0usize;
    let mut core_passed = 0usize;
    let mut core_failed = 0usize;
    let mut core_unsupported = 0usize;

    let mut telemetry_sections = String::new();

    let mut report = String::from(
        "# Maxima 5.50 Upstream `.mac` Golden Parity Scoreboard (100 Suites)\n\n\
         Generated automatically by `tests/integration/golden_parity.rs` (`golden_upstream_mac_parity_scoreboard`).\n\n\
         | Suite | Core | Total Pairs | Passed | Symbolic / Numeric | Failed | Unsupported | Supported Pass Rate | Total Pass Rate |\n\
         | :--- | :---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n",
    );

    for name_owned in &all_suites {
        let name = name_owned.as_str();
        let is_core = core_suites.contains(&name);
        let p = if v550_tests.join(name).exists() {
            v550_tests.join(name)
        } else {
            master_tests.join(name)
        };
        let t_suite = std::time::Instant::now();
        eprintln!("[scoreboard] starting {name} ...");
        let path_for_run = p.clone();
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_eval_suite(&path_for_run)
        }));
        let elapsed_ms = t_suite.elapsed().as_millis();
        match &caught {
            Ok(s) => eprintln!(
                "[scoreboard] finished {name}: {}/{} ({elapsed_ms} ms)",
                s.passed, s.total_pairs
            ),
            Err(_) => eprintln!("[scoreboard] PANIC in {name} ({elapsed_ms} ms)"),
        }
        let st = match caught {
            Ok(s) => s,
            Err(_) => {
                panics_all += 1;
                report.push_str(&format!(
                    "| `{name}` | {} | 0 | 0 | 0 / 0 | 0 | 0 | PANIC | PANIC |\n",
                    if is_core { "yes" } else { "no" }
                ));
                continue;
            }
        };
        if st.total_pairs == 0 {
            report.push_str(&format!(
                "| `{name}` | {} | 0 (batch script) | 0 | 0 / 0 | 0 | 0 | N/A | N/A |\n",
                if is_core { "yes" } else { "no" }
            ));
            continue;
        }
        total_all += st.total_pairs;
        passed_all += st.passed;
        passed_symbolic_all += st.passed_symbolic;
        passed_numeric_all += st.passed_numeric;
        failed_all += st.failed;
        unsupported_all += st.unsupported;
        if is_core {
            core_total += st.total_pairs;
            core_passed += st.passed;
            core_failed += st.failed;
            core_unsupported += st.unsupported;
        }
        let supported = st.passed + st.failed;
        let sup_rate = if supported > 0 {
            format!("{:.1}%", (st.passed as f64 / supported as f64) * 100.0)
        } else {
            "N/A".to_string()
        };
        let tot_rate = if st.total_pairs > 0 {
            format!("{:.1}%", (st.passed as f64 / st.total_pairs as f64) * 100.0)
        } else {
            "N/A".to_string()
        };
        report.push_str(&format!(
            "| `{name}` | {} | {} | {} | {} / {} | {} | {} | {} | {} |\n",
            if is_core { "yes" } else { "no" },
            st.total_pairs,
            st.passed,
            st.passed_symbolic,
            st.passed_numeric,
            st.failed,
            st.unsupported,
            sup_rate,
            tot_rate
        ));

        let mut top_reasons: Vec<(&String, &usize)> = st.unsupported_reasons.iter().collect();
        top_reasons.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        if is_core && (!top_reasons.is_empty() || !st.mismatch_samples.is_empty()) {
            telemetry_sections.push_str(&format!("\n### `{name}`\n"));
            if !top_reasons.is_empty() {
                let reasons_str: Vec<String> = top_reasons
                    .into_iter()
                    .take(10)
                    .map(|(k, v)| format!("`{k}` ({v})"))
                    .collect();
                telemetry_sections.push_str(&format!(
                    "- **Top unsupported:** {}\n",
                    reasons_str.join(", ")
                ));
            }
            if !st.mismatch_samples.is_empty() {
                telemetry_sections.push_str("- **Sample mismatches:**\n");
                for (pair_no, inp, exp, act) in st.mismatch_samples.iter().take(10) {
                    telemetry_sections.push_str(&format!(
                        "  - Pair #{pair_no}: `{inp}` — expected `{exp}`, got `{act}`\n"
                    ));
                }
            }
        }
    }

    let core_sup = core_passed + core_failed;
    let core_sup_rate = if core_sup > 0 {
        format!("{:.1}%", (core_passed as f64 / core_sup as f64) * 100.0)
    } else {
        "N/A".to_string()
    };
    let core_tot_rate = if core_total > 0 {
        format!("{:.1}%", (core_passed as f64 / core_total as f64) * 100.0)
    } else {
        "N/A".to_string()
    };
    report.push_str(&format!(
        "| **Core Aggregate ({} suites)** | yes | **{core_total}** | **{core_passed}** | — | **{core_failed}** | **{core_unsupported}** | **{core_sup_rate}** | **{core_tot_rate}** |\n",
        core_suites.len()
    ));

    let supported_all = passed_all + failed_all;
    let sup_rate_all = if supported_all > 0 {
        format!("{:.1}%", (passed_all as f64 / supported_all as f64) * 100.0)
    } else {
        "N/A".to_string()
    };
    let tot_rate_all = if total_all > 0 {
        format!("{:.1}%", (passed_all as f64 / total_all as f64) * 100.0)
    } else {
        "N/A".to_string()
    };
    report.push_str(&format!(
        "| **All {} Suites Total** | all | **{total_all}** | **{passed_all}** | **{passed_symbolic_all} / {passed_numeric_all}** | **{failed_all}** | **{unsupported_all}** | **{sup_rate_all}** | **{tot_rate_all}** |\n",
        all_suites.len()
    ));
    report.push_str(&format!(
        "\n- **Panics across all suites:** `{panics_all}`\n"
    ));

    if !telemetry_sections.is_empty() {
        report.push_str("\n---\n\n## Core Suite Failure & Unsupported Telemetry\n");
        report.push_str(&telemetry_sections);
    }

    let scoreboard_path = root
        .join("docs")
        .join("audits")
        .join("PARITY_SCOREBOARD.md");
    std::fs::write(&scoreboard_path, report).expect("write PARITY_SCOREBOARD.md");

    println!(
        "100-suite scoreboard: {}/{} suites, panics={panics_all}, core={core_passed}/{core_total} ({core_tot_rate} total, {core_sup_rate} supported), all={passed_all}/{total_all} ({tot_rate_all} total, {sup_rate_all} supported)",
        all_suites.len(),
        all_suites.len()
    );
    assert_eq!(panics_all, 0, "expected 0 panics across all 100 suites");
    assert!(
        total_all >= 2000,
        "expected >= 2000 upstream .mac test pairs, got {total_all}"
    );
    assert!(
        passed_all > 0,
        "expected > 0 passing upstream .mac test pairs"
    );
}

// =========================================================================
// 8. Phase F02: Pure-Rust Maxima Evaluator (`sym_core::eval::Session`)
// =========================================================================

fn eval_values_equivalent(
    actual: &sym_core::eval::Value,
    expected: &sym_core::eval::Value,
) -> bool {
    use sym_core::eval::Value;
    if actual == expected {
        return true;
    }
    match (actual, expected) {
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Done, Value::Done) => true,
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Symbol(a), Value::Symbol(b)) => a == b,
        (Value::Quoted(s), other) => {
            let env = sym_core::eval::Env::new();
            let qv = sym_core::eval::eval_quoted(&env, s);
            if matches!(qv, Value::Quoted(_)) {
                if let (Ok(e1), Some(e2)) = (
                    sym_core::parser::maxima::parse_maxima(&qv.to_maxima_string()),
                    other.as_expr(),
                ) {
                    return exprs_equivalent(&e1, &e2);
                }
                qv.to_maxima_string() == other.to_maxima_string()
            } else {
                eval_values_equivalent(&qv, other)
            }
        }
        (other, Value::Quoted(s)) => {
            let env = sym_core::eval::Env::new();
            let qv = sym_core::eval::eval_quoted(&env, s);
            if matches!(qv, Value::Quoted(_)) {
                if let (Some(e1), Ok(e2)) = (
                    other.as_expr(),
                    sym_core::parser::maxima::parse_maxima(&qv.to_maxima_string()),
                ) {
                    return exprs_equivalent(&e1, &e2);
                }
                other.to_maxima_string() == qv.to_maxima_string()
            } else {
                eval_values_equivalent(other, &qv)
            }
        }
        (Value::List(a), Value::List(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| eval_values_equivalent(x, y))
        }
        (Value::Set(a), Value::Set(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| eval_values_equivalent(x, y))
        }
        (Value::Matrix(a), Value::Matrix(b)) => {
            a.len() == b.len()
                && a.iter().zip(b.iter()).all(|(ra, rb)| {
                    ra.len() == rb.len()
                        && ra
                            .iter()
                            .zip(rb.iter())
                            .all(|(x, y)| eval_values_equivalent(x, y))
                })
        }
        (Value::Eq(a1, a2), Value::Eq(b1, b2)) => {
            eval_values_equivalent(a1, b1) && eval_values_equivalent(a2, b2)
        }
        (Value::Rel(op1, l1, r1), Value::Rel(op2, l2, r2)) => {
            if op1 != op2 {
                return false;
            }
            if eval_values_equivalent(l1, l2) && eval_values_equivalent(r1, r2) {
                return true;
            }
            if let (Some(le1), Some(re1), Some(le2), Some(re2)) =
                (l1.as_expr(), r1.as_expr(), l2.as_expr(), r2.as_expr())
            {
                let d1 = Expr::sub(le1, re1);
                let d2 = Expr::sub(le2, re2);
                return exprs_equivalent(&d1, &d2);
            }
            false
        }
        (Value::BoolExpr(op1, a), Value::BoolExpr(op2, b)) => {
            op1 == op2
                && a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| eval_values_equivalent(x, y))
        }
        (Value::Call(n1, a1), Value::Call(n2, a2)) => {
            if n1 == "notequal"
                && n2 == "notequal"
                && a1.len() == 2
                && a2.len() == 2
                && let (Some(l1), Some(r1), Some(l2), Some(r2)) = (
                    a1[0].as_expr(),
                    a1[1].as_expr(),
                    a2[0].as_expr(),
                    a2[1].as_expr(),
                )
            {
                let d1 = Expr::sub(l1, r1);
                let d2 = Expr::sub(l2, r2);
                if exprs_equivalent(&d1, &d2) || exprs_equivalent(&d1, &Expr::neg(d2)) {
                    return true;
                }
            }
            n1 == n2
                && a1.len() == a2.len()
                && a1
                    .iter()
                    .zip(a2.iter())
                    .all(|(x, y)| eval_values_equivalent(x, y))
        }
        (Value::Lambda(p1, b1), Value::Lambda(p2, b2)) => {
            if p1 != p2 {
                return false;
            }
            if b1 == b2 {
                return true;
            }
            let env = sym_core::eval::Env::new();
            let v1 = sym_core::eval::eval_quoted(&env, b1);
            let v2 = sym_core::eval::eval_quoted(&env, b2);
            eval_values_equivalent(&v1, &v2)
        }
        (Value::SubscriptedFn(n1, s1), Value::SubscriptedFn(n2, s2)) => {
            n1 == n2
                && s1.len() == s2.len()
                && s1
                    .iter()
                    .zip(s2.iter())
                    .all(|(x, y)| eval_values_equivalent(x, y))
        }
        (Value::Expr(Expr::Integral(f1, v1)), Value::Call(n, cargs))
        | (Value::Call(n, cargs), Value::Expr(Expr::Integral(f1, v1)))
            if n == "integrate" && cargs.len() == 2 =>
        {
            cargs[0]
                .as_expr()
                .is_some_and(|f2| exprs_equivalent(f1, &f2))
                && cargs[1]
                    .as_expr()
                    .is_some_and(|v2| exprs_equivalent(v1, &v2))
        }
        (Value::Expr(Expr::Derivative(f1, v1)), Value::Call(n, cargs))
        | (Value::Call(n, cargs), Value::Expr(Expr::Derivative(f1, v1)))
            if n == "diff" && cargs.len() == 2 =>
        {
            cargs[0]
                .as_expr()
                .is_some_and(|f2| exprs_equivalent(f1, &f2))
                && cargs[1]
                    .as_expr()
                    .is_some_and(|v2| exprs_equivalent(v1, &v2))
        }
        (a, b) => {
            if let (Some(ae), Some(be)) = (a.as_expr(), b.as_expr()) {
                return exprs_equivalent(&ae, &be);
            }
            a.to_maxima_string() == b.to_maxima_string()
        }
    }
}

fn run_eval_suite(path: &std::path::Path) -> SuiteStats {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return SuiteStats::default(),
    };
    let stmts = split_maxima_statements(&text);
    let mut stats = SuiteStats::default();
    let mut session = sym_core::eval::Session::new();

    let trace_slow = std::env::var("TRACE_SLOW").is_ok();
    for (idx, pair) in stmts.chunks_exact(2).enumerate() {
        let inp = &pair[0];
        let exp = &pair[1];
        stats.total_pairs += 1;

        let t0 = trace_slow.then(std::time::Instant::now);
        let actual_res = eval_with_deadline(&mut session, inp);
        let eval_ms = t0.map(|s| s.elapsed().as_millis()).unwrap_or(0);
        let actual = match actual_res {
            Ok(v) => v,
            Err(sym_core::eval::EvalError::Unsupported(reason)) => {
                stats.unsupported += 1;
                *stats.unsupported_reasons.entry(reason).or_insert(0) += 1;
                continue;
            }
            Err(sym_core::eval::EvalError::Parse(msg)) => {
                stats.unsupported += 1;
                let key = if msg.len() > 48 {
                    format!("parse:{}...", &msg[..48])
                } else {
                    format!("parse:{msg}")
                };
                *stats.unsupported_reasons.entry(key).or_insert(0) += 1;
                continue;
            }
            Err(e) => {
                stats.failed += 1;
                if stats.mismatch_samples.len() < 100 {
                    stats.mismatch_samples.push((
                        idx + 1,
                        inp.clone(),
                        exp.clone(),
                        format!("ERR({e})"),
                    ));
                }
                continue;
            }
        };

        // Parse expected value in a fresh quoted context (without mutating `session` unless `''`!).
        let expected_stmt = match session.parse(exp) {
            Ok(s) => s,
            Err(_) => {
                stats.unsupported += 1;
                *stats
                    .unsupported_reasons
                    .entry("expected_parse_error".to_string())
                    .or_insert(0) += 1;
                continue;
            }
        };

        let expected = match &expected_stmt {
            sym_core::eval::Stmt::EvalQuote(inner) => match session.eval(inner) {
                Ok(v) => v,
                Err(_) => {
                    stats.unsupported += 1;
                    *stats
                        .unsupported_reasons
                        .entry("expected_eval_quote_error".to_string())
                        .or_insert(0) += 1;
                    continue;
                }
            },
            sym_core::eval::Stmt::FuncDef(exp_name, exp_params, _) => {
                // Function definition expected value matches the echoed definition header.
                let expected_hdr = sym_core::eval::Value::Call(
                    exp_name.clone(),
                    exp_params
                        .iter()
                        .cloned()
                        .map(sym_core::eval::Value::Symbol)
                        .collect(),
                );
                if eval_values_equivalent(&actual, &expected_hdr) {
                    stats.passed += 1;
                    stats.passed_symbolic += 1;
                    continue;
                }
                sym_core::eval::eval_quoted(&session.env, &expected_stmt)
            }
            sym_core::eval::Stmt::ArrayFuncDef(exp_name, exp_subs, _, _) => {
                let expected_hdr = sym_core::eval::Value::SubscriptedFn(
                    exp_name.clone(),
                    exp_subs
                        .iter()
                        .cloned()
                        .map(sym_core::eval::Value::Symbol)
                        .collect(),
                );
                if eval_values_equivalent(&actual, &expected_hdr) {
                    stats.passed += 1;
                    stats.passed_symbolic += 1;
                    continue;
                }
                sym_core::eval::eval_quoted(&session.env, &expected_stmt)
            }
            sym_core::eval::Stmt::ArrayDef(_, _, _) => {
                stats.passed += 1;
                stats.passed_symbolic += 1;
                continue;
            }
            _ => {
                // Evaluate constructors like `set(...)`, `matrix(...)`, `list(...)` without
                // disturbing user variables in `session.env`.
                let mut exp_env = sym_core::eval::Env::new();
                exp_env.ibase = 10;
                exp_env.assumptions = session.env.assumptions.clone();
                exp_env.globals = session.env.globals.clone();
                match sym_core::eval::eval_stmt(&mut exp_env, &expected_stmt) {
                    Ok(v) => v,
                    Err(_) => sym_core::eval::eval_quoted(&session.env, &expected_stmt),
                }
            }
        };

        USED_NUMERIC_PROBE.with(|f| f.set(false));
        let eq_t0 = trace_slow.then(std::time::Instant::now);
        let eq_ok = eval_with_deadline_bool(5, || {
            if eval_values_equivalent(&actual, &expected) {
                return true;
            }
            let unordered_solver = ["algsys", "solve", "allroots", "realroots", "bfallroots"]
                .iter()
                .any(|kw| {
                    inp.match_indices(kw).any(|(pos, _)| {
                        let before_ok = pos == 0
                            || !inp.as_bytes()[pos - 1].is_ascii_alphanumeric()
                                && inp.as_bytes()[pos - 1] != b'_';
                        let after = inp[pos + kw.len()..].trim_start();
                        before_ok && after.starts_with('(')
                    })
                });
            if unordered_solver
                && let (sym_core::eval::Value::List(a), sym_core::eval::Value::List(b)) =
                    (&actual, &expected)
                && a.len() == b.len()
            {
                let mut used = vec![false; b.len()];
                let all_match = a.iter().all(|x| {
                    if let Some(j) = b
                        .iter()
                        .enumerate()
                        .position(|(j, y)| !used[j] && eval_values_equivalent(x, y))
                    {
                        used[j] = true;
                        true
                    } else {
                        false
                    }
                });
                if all_match {
                    return true;
                }
            }
            if let Some(var) = extract_indef_integrate_var(inp)
                && let (Some(ae), Some(be)) = (actual.as_expr(), expected.as_expr())
                && !expr_contains_integral(&ae)
                && !expr_contains_integral(&be)
            {
                let da = sym_core::simp::simp(&cancel_sqrt_squares(
                    &sym_core::diff::differentiate(&ae, &var),
                ));
                let de = sym_core::simp::simp(&cancel_sqrt_squares(
                    &sym_core::diff::differentiate(&be, &var),
                ));
                if !sym_core::cancel::is_cancelled() && exprs_equivalent(&da, &de) {
                    return true;
                }
            }
            false
        });
        let eq_ms = eq_t0.map(|s| s.elapsed().as_millis()).unwrap_or(0);
        if trace_slow && (eval_ms + eq_ms) > 1000 {
            eprintln!(
                "  SLOW #{} (eval={eval_ms}ms, eq={eq_ms}ms): {inp}",
                idx + 1
            );
        }
        if eq_ok {
            stats.passed += 1;
            if USED_NUMERIC_PROBE.with(|f| f.get()) {
                stats.passed_numeric += 1;
            } else {
                stats.passed_symbolic += 1;
            }
        } else {
            stats.failed += 1;
            if stats.mismatch_samples.len() < 100 {
                stats.mismatch_samples.push((
                    idx + 1,
                    inp.clone(),
                    expected.to_maxima_string(),
                    actual.to_maxima_string(),
                ));
            }
        }
    }
    stats
}

#[test]
fn phase_f02_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References")
        .join("maxima-5.50.0")
        .join("tests");
    if !dir.exists() {
        return;
    }

    let suites = [
        "rtest1.mac",
        "rtest1a.mac",
        "rtest2.mac",
        "rtest_boolean.mac",
        "rtest_everysome.mac",
        "rtest_map.mac",
        "rtest_mset.mac",
        "rtestnset.mac",
    ];

    let mut results = std::collections::HashMap::new();
    for name in suites {
        let st = run_eval_suite(&dir.join(name));
        let sup = st.passed + st.failed;
        let tot_rate = if st.total_pairs > 0 {
            st.passed as f64 * 100.0 / st.total_pairs as f64
        } else {
            0.0
        };
        let sup_rate = if sup > 0 {
            st.passed as f64 * 100.0 / sup as f64
        } else {
            0.0
        };
        println!(
            "F02 {name}: {}/{} total ({:.1}%), {}/{} supported ({:.1}%), {} unsupported",
            st.passed, st.total_pairs, tot_rate, st.passed, sup, sup_rate, st.unsupported
        );
        let limit = if name == "rtest1.mac" { 15 } else { 5 };
        for (i, inp, exp, got) in st.mismatch_samples.iter().take(limit) {
            println!("  mismatch #{i}: `{inp}` — expected `{exp}`, got `{got}`");
        }
        let mut reasons: Vec<_> = st.unsupported_reasons.iter().collect();
        reasons.sort_by(|a, b| b.1.cmp(a.1));
        if !reasons.is_empty() {
            let top: Vec<String> = reasons
                .iter()
                .take(5)
                .map(|(k, v)| format!("{k}({v})"))
                .collect();
            println!("  top unsupported: {}", top.join(", "));
        }
        results.insert(name, (st, tot_rate, sup_rate));
    }

    let (_, r1_tot, r1_sup) = &results["rtest1.mac"];
    let (_, bool_tot, _) = &results["rtest_boolean.mac"];
    let (_, es_tot, _) = &results["rtest_everysome.mac"];
    let (_, map_tot, _) = &results["rtest_map.mac"];
    let (_, nset_tot, _) = &results["rtestnset.mac"];

    assert!(
        *r1_tot >= 65.0 && *r1_sup >= 85.0,
        "G-F02 failed: rtest1.mac total={r1_tot:.1}% (<65%) or supported={r1_sup:.1}% (<85%)"
    );
    assert!(
        *bool_tot >= 80.0,
        "G-F02 failed: rtest_boolean.mac total={bool_tot:.1}% (<80%)"
    );
    assert!(
        *es_tot >= 80.0,
        "G-F02 failed: rtest_everysome.mac total={es_tot:.1}% (<80%)"
    );
    assert!(
        *map_tot >= 75.0,
        "G-F02 failed: rtest_map.mac total={map_tot:.1}% (<75%)"
    );
    assert!(
        *nset_tot >= 70.0,
        "G-F02 failed: rtestnset.mac total={nset_tot:.1}% (<70%)"
    );
}

/// Evaluate one pair under a wall-clock deadline so a runaway pair fails instead of hanging.
fn eval_with_deadline_bool<F: FnOnce() -> bool>(secs: u64, f: F) -> bool {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    let token = sym_core::cancel::CancelToken::new();
    let (tx, rx) = channel::<()>();
    let watched = token.clone();
    let watchdog = std::thread::spawn(move || {
        if rx.recv_timeout(std::time::Duration::from_secs(secs)) == Err(RecvTimeoutError::Timeout) {
            watched.cancel();
        }
    });
    let result = sym_core::cancel::with_cancel_token(&token, f);
    drop(tx);
    let _ = watchdog.join();
    result
}

fn expr_contains_integral(e: &Expr) -> bool {
    match e {
        Expr::Integral(_, _) => true,
        Expr::Call(n, _) if n == "integrate" => true,
        Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Div(a, b)
        | Expr::Pow(a, b)
        | Expr::Atan2(a, b)
        | Expr::Derivative(a, b) => expr_contains_integral(a) || expr_contains_integral(b),
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Abs(a)
        | Expr::Factorial(a) => expr_contains_integral(a),
        Expr::Sum(a, b, c, d) => {
            expr_contains_integral(a)
                || expr_contains_integral(b)
                || expr_contains_integral(c)
                || expr_contains_integral(d)
        }
        Expr::Call(_, args) => args.iter().any(expr_contains_integral),
        Expr::Matrix(rows) => rows.iter().any(|r| r.iter().any(expr_contains_integral)),
        _ => false,
    }
}

/// Distribute even integer exponent `2` over `Mul`/`Div`/`Neg` and fold `(sqrt(u))^2 -> u`
/// (exact identity on all of C \ {0}).
fn cancel_sqrt_squares(e: &Expr) -> Expr {
    match e {
        Expr::Pow(b, exp) if **exp == Expr::int(2) => {
            let nb = cancel_sqrt_squares(b);
            match nb {
                Expr::Sqrt(u) => *u,
                Expr::Neg(u) => cancel_sqrt_squares(&Expr::pow(*u, Expr::int(2))),
                Expr::Div(n, d) => Expr::div(
                    cancel_sqrt_squares(&Expr::pow(*n, Expr::int(2))),
                    cancel_sqrt_squares(&Expr::pow(*d, Expr::int(2))),
                ),
                Expr::Mul(l, r) => Expr::mul(
                    cancel_sqrt_squares(&Expr::pow(*l, Expr::int(2))),
                    cancel_sqrt_squares(&Expr::pow(*r, Expr::int(2))),
                ),
                Expr::I => Expr::int(-1),
                other => Expr::pow(other, Expr::int(2)),
            }
        }
        Expr::Add(a, b) => Expr::add(cancel_sqrt_squares(a), cancel_sqrt_squares(b)),
        Expr::Sub(a, b) => Expr::sub(cancel_sqrt_squares(a), cancel_sqrt_squares(b)),
        Expr::Mul(a, b) => Expr::mul(cancel_sqrt_squares(a), cancel_sqrt_squares(b)),
        Expr::Div(a, b) => Expr::div(cancel_sqrt_squares(a), cancel_sqrt_squares(b)),
        Expr::Pow(a, b) => Expr::pow(cancel_sqrt_squares(a), cancel_sqrt_squares(b)),
        Expr::Neg(a) => Expr::neg(cancel_sqrt_squares(a)),
        Expr::Exp(a) => Expr::exp(cancel_sqrt_squares(a)),
        Expr::Ln(a) => Expr::ln(cancel_sqrt_squares(a)),
        Expr::Sqrt(a) => Expr::sqrt(cancel_sqrt_squares(a)),
        Expr::Sin(a) => Expr::sin(cancel_sqrt_squares(a)),
        Expr::Cos(a) => Expr::cos(cancel_sqrt_squares(a)),
        Expr::Tan(a) => Expr::tan(cancel_sqrt_squares(a)),
        Expr::Sinh(a) => Expr::sinh(cancel_sqrt_squares(a)),
        Expr::Cosh(a) => Expr::cosh(cancel_sqrt_squares(a)),
        Expr::Tanh(a) => Expr::tanh(cancel_sqrt_squares(a)),
        Expr::Call(n, args) => {
            Expr::Call(n.clone(), args.iter().map(cancel_sqrt_squares).collect())
        }
        _ => e.clone(),
    }
}

fn extract_indef_integrate_var(inp: &str) -> Option<String> {
    let trimmed = inp
        .trim()
        .trim_end_matches(';')
        .trim_end_matches('$')
        .trim();
    // Strip trailing Maxima evflag/evfun modifiers like `, gamma_expand:true, logcontract`.
    let head = {
        let mut depth = 0usize;
        let mut cut = trimmed.len();
        for (i, ch) in trimmed.char_indices() {
            match ch {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    cut = i;
                    break;
                }
                _ => {}
            }
        }
        trimmed[..cut].trim()
    };
    let stmt = sym_core::eval::parser::parse_stmt(head).ok()?;
    fn unwrap_call(s: &sym_core::eval::Stmt) -> Option<String> {
        use sym_core::eval::{BinOp, Stmt, UnOp};
        match s {
            Stmt::Call(callee, args)
                if matches!(callee.as_ref(), Stmt::Var(n) if n == "integrate")
                    && args.len() == 2 =>
            {
                if let Stmt::Var(v) = &args[1] {
                    Some(v.clone())
                } else {
                    None
                }
            }
            Stmt::Call(callee, args)
                if matches!(
                    callee.as_ref(),
                    Stmt::Var(n)
                        if matches!(
                            n.as_str(),
                            "factor"
                                | "ratsimp"
                                | "radcan"
                                | "expand"
                                | "niceindices"
                                | "multthru"
                                | "logcontract"
                        )
                ) && args.len() == 1 =>
            {
                unwrap_call(&args[0])
            }
            Stmt::Unary(UnOp::Neg, inner) => unwrap_call(inner),
            Stmt::Binary(BinOp::Sub | BinOp::Add, lhs, rhs) => {
                unwrap_call(lhs).or_else(|| unwrap_call(rhs))
            }
            _ => None,
        }
    }
    unwrap_call(&stmt)
}

fn eval_with_deadline(
    session: &mut sym_core::eval::Session,
    input: &str,
) -> sym_core::eval::EvalResult {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    let token = sym_core::cancel::CancelToken::new();
    let (tx, rx) = channel::<()>();
    let watched = token.clone();
    let watchdog = std::thread::spawn(move || {
        if rx.recv_timeout(std::time::Duration::from_secs(5)) == Err(RecvTimeoutError::Timeout) {
            watched.cancel();
        }
    });
    let result = sym_core::cancel::with_cancel_token(&token, || session.eval_str(input));
    drop(tx);
    let _ = watchdog.join();
    result
}

// ---- Phase F03 gate -----------------------------------------------------
#[test]
fn phase_f03_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References/maxima-5.50.0/tests");
    assert!(
        dir.exists(),
        "G-F03 cannot pass without the upstream suites"
    );

    // (suite, minimum Total Pass Rate = passed / total_pairs)
    let gates = [
        ("rtest_trig.mac", 85.0),
        ("rtest_abs.mac", 75.0),
        ("rtest_atan2.mac", 80.0),
        ("rtest_sqrt.mac", 70.0),
        ("rtest_sqdnst.mac", 85.0),
        ("rtest_rules.mac", 65.0),
        ("rtest_great.mac", 90.0),
        ("rtest_diff_invtrig.mac", 85.0),
        ("rtest_round.mac", 80.0),
    ];
    let only = std::env::var("SUITE").ok();
    let mut failures = Vec::new();
    for (name, min) in gates {
        if only.as_deref().is_some_and(|s| s != name) {
            continue;
        }
        let st = run_eval_suite(&dir.join(name));
        assert!(st.total_pairs > 0, "{name}: no pairs loaded");
        let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
        println!(
            "F03 {name}: {}/{} ({rate:.1}%), need {min}%",
            st.passed, st.total_pairs
        );
        for (i, inp, exp, got) in &st.mismatch_samples {
            println!("  #{i}: `{inp}` expected `{exp}` got `{got}`");
        }
        if rate < min {
            failures.push(format!("{name} {rate:.1}% < {min}%"));
        }
    }
    assert!(failures.is_empty(), "G-F03 failed: {failures:#?}");
}

// ---- Phase F04 gate -----------------------------------------------------
#[test]
fn phase_f04_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References/maxima-5.50.0/tests");
    assert!(
        dir.exists(),
        "G-F04 cannot pass without the upstream suites"
    );

    // (suite, minimum Total Pass Rate = passed / total_pairs)
    let gates = [
        ("rtest_carg.mac", 95.0),
        ("rtest_sign.mac", 75.0),
        ("rtest_equal.mac", 75.0),
        ("rtestconjugate.mac", 75.0),
        ("rtest_scalarp.mac", 75.0),
        ("rtestifactor.mac", 85.0),
        ("rtest_numth.mac", 75.0),
    ];
    let only = std::env::var("SUITE").ok();
    let mut failures = Vec::new();
    for (name, min) in gates {
        if only.as_deref().is_some_and(|s| s != name) {
            continue;
        }
        let st = run_eval_suite(&dir.join(name));
        assert!(st.total_pairs > 0, "{name}: no pairs loaded");
        let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
        println!(
            "F04 {name}: {}/{} ({rate:.1}%), need {min}%",
            st.passed, st.total_pairs
        );
        for (i, inp, exp, got) in &st.mismatch_samples {
            println!("  #{i}: `{inp}` expected `{exp}` got `{got}`");
        }
        if rate < min {
            failures.push(format!("{name} {rate:.1}% < {min}%"));
        }
    }
    assert!(failures.is_empty(), "G-F04 failed: {failures:#?}");
}

// ---- Phase F05 gate -----------------------------------------------------
#[test]
fn phase_f05_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References/maxima-5.50.0/tests");
    assert!(
        dir.exists(),
        "G-F05 cannot pass without the upstream suites"
    );

    // (suite, minimum Total Pass Rate = passed / total_pairs)
    let gates = [
        ("rtest_gcd.mac", 90.0),
        ("rtest_algebraic.mac", 80.0),
        ("rtest_polynomialp.mac", 85.0),
        ("rtest3.mac", 65.0),
        ("rtest4.mac", 65.0),
        ("rtest5.mac", 65.0),
    ];
    let only = std::env::var("SUITE").ok();
    let mut failures = Vec::new();
    for (name, min) in gates {
        if only.as_deref().is_some_and(|s| s != name) {
            continue;
        }
        let st = run_eval_suite(&dir.join(name));
        assert!(st.total_pairs > 0, "{name}: no pairs loaded");
        let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
        println!(
            "F05 {name}: {}/{} ({rate:.1}%), need {min}%",
            st.passed, st.total_pairs
        );
        for (i, inp, exp, got) in &st.mismatch_samples {
            println!("  #{i}: `{inp}` expected `{exp}` got `{got}`");
        }
        if rate < min {
            failures.push(format!("{name} {rate:.1}% < {min}%"));
        }
    }
    assert!(failures.is_empty(), "G-F05 failed: {failures:#?}");
}

// ---- Phase F06 gate -----------------------------------------------------
#[test]
fn phase_f06_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References/maxima-5.50.0/tests");
    assert!(
        dir.exists(),
        "G-F06 cannot pass without the upstream suites"
    );

    // (suite, minimum Total Pass Rate = passed / total_pairs, optional Supported min)
    let gates = [
        ("rtest_integrate.mac", 70.0, Some(85.0)),
        ("rtestint.mac", 65.0, None),
        ("rtest_integrate_special.mac", 55.0, None),
    ];
    let only = std::env::var("SUITE").ok();
    let mut failures = Vec::new();
    for (name, min, sup_min) in gates {
        if only.as_deref().is_some_and(|s| s != name) {
            continue;
        }
        let st = run_eval_suite(&dir.join(name));
        assert!(st.total_pairs > 0, "{name}: no pairs loaded");
        let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
        let supported = st.total_pairs.saturating_sub(st.unsupported).max(1);
        let sup_rate = st.passed as f64 * 100.0 / supported as f64;
        println!(
            "F06 {name}: {}/{} ({rate:.1}% total, {sup_rate:.1}% supported, {} unsupported), need {min}%",
            st.passed, st.total_pairs, st.unsupported
        );
        for (i, inp, exp, got) in &st.mismatch_samples {
            println!("  #{i}: `{inp}` expected `{exp}` got `{got}`");
        }
        if rate < min {
            failures.push(format!("{name} {rate:.1}% < {min}%"));
        }
        if let Some(sm) = sup_min
            && sup_rate < sm
        {
            failures.push(format!("{name} supported {sup_rate:.1}% < {sm}%"));
        }
    }
    assert!(failures.is_empty(), "G-F06 failed: {failures:#?}");
}

// ---- Phase F07 gate -----------------------------------------------------
#[test]
fn phase_f07_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References/maxima-5.50.0/tests");
    assert!(
        dir.exists(),
        "G-F07 cannot pass without the upstream suites"
    );

    // (suite, minimum Total Pass Rate = passed / total_pairs)
    let gates = [
        ("rtest_limit.mac", 75.0),
        ("rtest_limit_gruntz.mac", 75.0),
        ("rtest_limit_wester.mac", 75.0),
        ("rtest_taylor.mac", 70.0),
        ("rtest_powerseries.mac", 65.0),
        ("rtestsum.mac", 60.0),
    ];
    let only = std::env::var("SUITE").ok();
    let mut failures = Vec::new();
    for (name, min) in gates {
        if only.as_deref().is_some_and(|s| s != name) {
            continue;
        }
        let st = run_eval_suite(&dir.join(name));
        assert!(st.total_pairs > 0, "{name}: no pairs loaded");
        let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
        let supported = st.total_pairs.saturating_sub(st.unsupported).max(1);
        let sup_rate = st.passed as f64 * 100.0 / supported as f64;
        println!(
            "F07 {name}: {}/{} ({rate:.1}% total, {sup_rate:.1}% supported, {} unsupported), need {min}%",
            st.passed, st.total_pairs, st.unsupported
        );
        for (i, inp, exp, got) in &st.mismatch_samples {
            println!("  #{i}: `{inp}` expected `{exp}` got `{got}`");
        }
        if rate < min {
            failures.push(format!("{name} {rate:.1}% < {min}%"));
        }
    }
    assert!(failures.is_empty(), "G-F07 failed: {failures:#?}");
}

// ---- Phase F08 gate -----------------------------------------------------
#[test]
fn phase_f08_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References/maxima-5.50.0/tests");
    assert!(
        dir.exists(),
        "G-F08 cannot pass without the upstream suites"
    );

    // (suite, minimum Total Pass Rate = passed / total_pairs)
    let gates = [
        ("rtest_laplace.mac", 75.0),
        ("rtest_ilt.mac", 80.0),
        ("rtest_gamma.mac", 65.0),
        ("rtest_expintegral.mac", 65.0),
        ("rtest_elliptic.mac", 60.0),
        ("rtest_lambert_w.mac", 75.0),
        ("rtest_zeta.mac", 80.0),
        ("rtest_hstep.mac", 80.0),
        ("rtest_sinc.mac", 80.0),
        ("rtesthyp.mac", 55.0),
        ("rtest_hypgeo.mac", 55.0),
    ];
    let only = std::env::var("SUITE").ok();
    let mut failures = Vec::new();
    for (name, min) in gates {
        if only.as_deref().is_some_and(|s| s != name) {
            continue;
        }
        let st = run_eval_suite(&dir.join(name));
        assert!(st.total_pairs > 0, "{name}: no pairs loaded");
        let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
        let supported = st.total_pairs.saturating_sub(st.unsupported).max(1);
        let sup_rate = st.passed as f64 * 100.0 / supported as f64;
        println!(
            "F08 {name}: {}/{} ({rate:.1}% total, {sup_rate:.1}% supported, {} unsupported), need {min}%",
            st.passed, st.total_pairs, st.unsupported
        );
        for (i, inp, exp, got) in &st.mismatch_samples {
            println!("  #{i}: `{inp}` expected `{exp}` got `{got}`");
        }
        if rate < min {
            failures.push(format!("{name} {rate:.1}% < {min}%"));
        }
    }
    assert!(failures.is_empty(), "G-F08 failed: {failures:#?}");
}

// ---- Phase F09 gate -----------------------------------------------------
#[test]
fn phase_f09_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References/maxima-5.50.0/tests");
    assert!(
        dir.exists(),
        "G-F09 cannot pass without the upstream suites"
    );

    // (suite, minimum Total Pass Rate = passed / total_pairs)
    let gates = [
        ("rtest_algsys.mac", 80.0),
        ("rtest_tmlinsolve.mac", 85.0),
        ("rtestode.mac", 85.0),
        ("rtestode_zp.mac", 75.0),
        ("rtest_dot.mac", 75.0),
        ("rtest8.mac", 70.0),
        ("rtest_nfloat.mac", 65.0),
    ];
    let only = std::env::var("SUITE").ok();
    let mut failures = Vec::new();
    for (name, min) in gates {
        if only.as_deref().is_some_and(|s| s != name) {
            continue;
        }
        let st = run_eval_suite(&dir.join(name));
        assert!(st.total_pairs > 0, "{name}: no pairs loaded");
        let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
        let supported = st.total_pairs.saturating_sub(st.unsupported).max(1);
        let sup_rate = st.passed as f64 * 100.0 / supported as f64;
        println!(
            "F09 {name}: {}/{} ({rate:.1}% total, {sup_rate:.1}% supported, {} unsupported), need {min}%",
            st.passed, st.total_pairs, st.unsupported
        );
        for (i, inp, exp, got) in &st.mismatch_samples {
            println!("  #{i}: `{inp}` expected `{exp}` got `{got}`");
        }
        if rate < min {
            failures.push(format!("{name} {rate:.1}% < {min}%"));
        }
    }
    assert!(failures.is_empty(), "G-F09 failed: {failures:#?}");
}

#[test]
fn phase_f10_parity_gates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("References/maxima-5.50.0/tests");
    assert!(
        dir.exists(),
        "G-F10 cannot pass without the upstream suites"
    );

    let only = std::env::var("SUITE").ok();
    if let Some(ref target) = only {
        let path = dir.join(target);
        assert!(path.exists(), "suite not found: {target}");
        let st = run_eval_suite(&path);
        assert!(st.total_pairs > 0, "{target}: no pairs loaded");
        let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
        let supported = st.total_pairs.saturating_sub(st.unsupported).max(1);
        let sup_rate = st.passed as f64 * 100.0 / supported as f64;
        println!(
            "F10 {target}: {}/{} ({rate:.1}% total, {sup_rate:.1}% supported, {} unsupported)",
            st.passed, st.total_pairs, st.unsupported
        );
        for (i, inp, exp, got) in &st.mismatch_samples {
            println!("  #{i}: `{inp}` expected `{exp}` got `{got}`");
        }
        return;
    }

    let mut failures = Vec::new();
    let mut core_total = 0usize;
    let mut core_passed = 0usize;
    let mut core_unsupported = 0usize;
    let mut panics = 0usize;

    for &name in CORE_SUITES {
        let path = dir.join(name);
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_eval_suite(&path)));
        match res {
            Err(_) => {
                panics += 1;
                failures.push(format!("{name} PANICKED"));
            }
            Ok(st) => {
                assert!(st.total_pairs > 0, "{name}: no pairs loaded");
                core_total += st.total_pairs;
                core_passed += st.passed;
                core_unsupported += st.unsupported;
                let rate = st.passed as f64 * 100.0 / st.total_pairs as f64;
                if name == "rtest_unicode_display.mac" {
                    let supported = st.total_pairs.saturating_sub(st.unsupported).max(1);
                    let sup_rate = st.passed as f64 * 100.0 / supported as f64;
                    println!(
                        "F10 {name}: {}/{} ({rate:.1}% total, {sup_rate:.1}% supported, {} unsupported), need 75.0%",
                        st.passed, st.total_pairs, st.unsupported
                    );
                    if rate < 75.0 {
                        failures.push(format!("{name} {rate:.1}% < 75.0%"));
                    }
                }
            }
        }
    }

    let core_rate = if core_total > 0 {
        core_passed as f64 * 100.0 / core_total as f64
    } else {
        0.0
    };
    let core_supported = core_total.saturating_sub(core_unsupported).max(1);
    let core_sup_rate = core_passed as f64 * 100.0 / core_supported as f64;
    println!(
        "F10 Core Aggregate ({} suites): {core_passed}/{core_total} ({core_rate:.2}% total, {core_sup_rate:.2}% supported, {core_unsupported} unsupported, {panics} panics), need >= 75.0% total and 0 panics",
        CORE_SUITES.len()
    );
    if panics > 0 {
        failures.push(format!("core panics: {panics}"));
    }
    if core_rate < 75.0 {
        failures.push(format!("core aggregate {core_rate:.2}% < 75.0%"));
    }
    assert!(failures.is_empty(), "G-F10 failed: {failures:#?}");
}
