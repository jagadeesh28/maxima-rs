//! Integration tests for Phase F10.2 pure-Rust symbolic `share/` packages:
//! `load(...)`, `fourier_elim`, `simplex` (`minimize_lp`, `maximize_lp`),
//! and `solve_rec` / `solve_rec_rat`.

use sym_core::BigRational;

use sym_core::eval::{Session, Value};
use sym_core::expr::Expr;
use sym_core::share::{
    Constraint, FourierResult, LpConstraint, LpOutcome, LpSense, RelKind, fourier_elim,
    maximize_lp, minimize_lp, solve_const_rec, solve_first_order_rec, solve_rec_rat,
};

fn rat(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

#[test]
fn load_recognizes_builtin_share_packages() {
    let mut s = Session::new();
    for pkg in [
        "fourier_elim",
        "simplex",
        "solve_rec",
        "distrib",
        "fft",
        "odepack",
    ] {
        let res = s
            .eval_str(&format!("load({pkg})"))
            .unwrap_or_else(|e| panic!("load({pkg}) failed: {e:?}"));
        assert_eq!(res, Value::Str(format!("share/{pkg}")));
    }
}

#[test]
fn fourier_elim_linear_abs_empty_and_quadratic() {
    // 1 < x, x < 5  => feasible interval (1, 5)
    let x = Expr::var("x");
    let y = Expr::var("y");
    let res = fourier_elim(
        &[
            Constraint::new(x.clone(), RelKind::Gt, Expr::int(1)),
            Constraint::new(x.clone(), RelKind::Lt, Expr::int(5)),
        ],
        &["x"],
    );
    assert!(matches!(res, FourierResult::Or(ref cls) if cls.len() == 1 && cls[0].len() == 2));

    // x > 5 and x < 1 => emptyset
    let empty = fourier_elim(
        &[
            Constraint::new(x.clone(), RelKind::Gt, Expr::int(5)),
            Constraint::new(x.clone(), RelKind::Lt, Expr::int(1)),
        ],
        &["x"],
    );
    assert_eq!(empty, FourierResult::EmptySet);

    // Eliminate y from: y >= x, y <= 4 - x  => 2x <= 4 => x <= 2
    let elim = fourier_elim(
        &[
            Constraint::new(y.clone(), RelKind::Ge, x.clone()),
            Constraint::new(y, RelKind::Le, Expr::sub(Expr::int(4), x.clone())),
        ],
        &["y", "x"],
    );
    assert!(matches!(elim, FourierResult::Or(ref cls) if !cls.is_empty()));

    // abs(x) < 2 => two feasible branches (-2 < x < 0, 0 <= x < 2)
    let abs_res = fourier_elim(
        &[Constraint::new(
            Expr::abs(x.clone()),
            RelKind::Lt,
            Expr::int(2),
        )],
        &["x"],
    );
    assert!(matches!(abs_res, FourierResult::Or(ref cls) if cls.len() == 2));

    // Factored quadratic: (x - 1)*(x - 3) < 0 => feasible (1 < x < 3)
    let quad = Expr::mul(
        Expr::sub(x.clone(), Expr::int(1)),
        Expr::sub(x, Expr::int(3)),
    );
    let qres = fourier_elim(&[Constraint::new(quad, RelKind::Lt, Expr::int(0))], &["x"]);
    assert!(matches!(qres, FourierResult::Or(ref cls) if !cls.is_empty()));

    // Evaluator test
    let mut s = Session::new();
    let ev = s
        .eval_str("fourier_elim([x > 5, x < 1], [x])")
        .expect("fourier_elim eval");
    assert_eq!(ev, Value::Symbol("emptyset".into()));
}

#[test]
fn simplex_feasible_infeasible_unbounded_and_degenerate() {
    // Maximize 3*x + 2*y subject to x + y <= 4, x <= 2, y <= 3, x, y >= 0
    // Optimal: x = 2, y = 2, value = 10
    let obj = vec![rat(3, 1), rat(2, 1)];
    let cons = vec![
        LpConstraint {
            coeffs: vec![rat(1, 1), rat(1, 1)],
            sense: LpSense::Le,
            rhs: rat(4, 1),
        },
        LpConstraint {
            coeffs: vec![rat(1, 1), rat(0, 1)],
            sense: LpSense::Le,
            rhs: rat(2, 1),
        },
        LpConstraint {
            coeffs: vec![rat(0, 1), rat(1, 1)],
            sense: LpSense::Le,
            rhs: rat(3, 1),
        },
    ];
    match maximize_lp(&obj, &cons, true) {
        LpOutcome::Optimal { value, solution } => {
            assert_eq!(value, rat(10, 1));
            assert_eq!(solution, vec![rat(2, 1), rat(2, 1)]);
        }
        other => panic!("expected Optimal, got {other:?}"),
    }

    // Infeasible: x >= 5, x <= 2
    let infeas = minimize_lp(
        &[rat(1, 1)],
        &[
            LpConstraint {
                coeffs: vec![rat(1, 1)],
                sense: LpSense::Ge,
                rhs: rat(5, 1),
            },
            LpConstraint {
                coeffs: vec![rat(1, 1)],
                sense: LpSense::Le,
                rhs: rat(2, 1),
            },
        ],
        true,
    );
    assert_eq!(infeas, LpOutcome::Infeasible);

    // Unbounded: minimize -x subject to x >= 0
    let unb = minimize_lp(&[rat(-1, 1)], &[], true);
    assert_eq!(unb, LpOutcome::Unbounded);

    // Classic Beale degenerate cycling LP (Bland's rule must terminate cleanly with value -1/20)
    let beale_obj = vec![rat(-3, 4), rat(20, 1), rat(-1, 2), rat(6, 1)];
    let beale_cons = vec![
        LpConstraint {
            coeffs: vec![rat(1, 4), rat(-8, 1), rat(-1, 1), rat(9, 1)],
            sense: LpSense::Le,
            rhs: rat(0, 1),
        },
        LpConstraint {
            coeffs: vec![rat(1, 2), rat(-12, 1), rat(-1, 2), rat(3, 1)],
            sense: LpSense::Le,
            rhs: rat(0, 1),
        },
        LpConstraint {
            coeffs: vec![rat(0, 1), rat(0, 1), rat(1, 1), rat(0, 1)],
            sense: LpSense::Le,
            rhs: rat(1, 1),
        },
    ];
    match minimize_lp(&beale_obj, &beale_cons, true) {
        LpOutcome::Optimal { value, .. } => assert_eq!(value, rat(-5, 4)),
        other => panic!("Bland's rule failed on Beale LP: {other:?}"),
    }

    // Evaluator check
    let mut s = Session::new();
    let ev = s
        .eval_str("minimize_lp(x + y, [x + y >= 3, x >= 1, y >= 0])")
        .expect("minimize_lp eval");
    assert!(ev.to_maxima_string().starts_with("[3,"), "got {ev}");
}

#[test]
fn solve_rec_fibonacci_inhomogeneous_and_rat() {
    // Fibonacci: a[n+2] - a[n+1] - a[n] = 0 with a[0]=0, a[1]=1
    let fib = solve_const_rec(
        &[Expr::int(-1), Expr::int(-1), Expr::int(1)],
        &Expr::int(0),
        "n",
        &[(0, Expr::int(0)), (1, Expr::int(1))],
    )
    .expect("Fibonacci closed form");
    // Verify F_6 = 8 numerically via f64 evaluation
    let mut env = std::collections::HashMap::new();
    env.insert("n".to_string(), 6.0);
    let f6 = fib
        .eval(&env)
        .unwrap_or_else(|| panic!("eval F_6 failed for {fib}"));
    assert!(
        (f6 - 8.0).abs() < 1e-9,
        "expected F_6 = 8, got {f6} from {fib}"
    );

    // Repeated root: a[n+2] - 2*a[n+1] + a[n] = 0 with a[0]=1, a[1]=4 => 1 + 3*n
    let rep = solve_const_rec(
        &[Expr::int(1), Expr::int(-2), Expr::int(1)],
        &Expr::int(0),
        "n",
        &[(0, Expr::int(1)), (1, Expr::int(4))],
    )
    .expect("repeated root recurrence");
    env.insert("n".to_string(), 5.0);
    let r5 = rep.eval(&env).expect("eval rep(5)");
    assert!((r5 - 16.0).abs() < 1e-9, "expected 16, got {r5} from {rep}");

    // Inhomogeneous: a[n+1] - 2*a[n] = 3^n with a[0] = 1 => a[n] = 3^n
    let inhom = solve_const_rec(
        &[Expr::int(-2), Expr::int(1)],
        &Expr::pow(Expr::int(3), Expr::var("n")),
        "n",
        &[(0, Expr::int(1))],
    )
    .expect("inhomogeneous recurrence");
    env.insert("n".to_string(), 4.0);
    let i4 = inhom.eval(&env).expect("eval inhom(4)");
    assert!(
        (i4 - 81.0).abs() < 1e-9,
        "expected 81, got {i4} from {inhom}"
    );

    // First-order factorial: y[n+1] - (n+1)*y[n] = 0, y[0] = 1 => n!
    let fac = solve_first_order_rec(
        &Expr::int(1),
        &Expr::neg(Expr::add(Expr::var("n"), Expr::int(1))),
        &Expr::int(0),
        "n",
        &[(0, Expr::int(1))],
    )
    .expect("factorial recurrence");
    assert_eq!(fac, Expr::factorial(Expr::var("n")));

    // Rational solution: y[n+1] - y[n] = 1/(n*(n+1)) -> -1/n
    let rat_sol = solve_rec_rat(
        &[Expr::int(-1), Expr::int(1)],
        &Expr::div(
            Expr::int(1),
            Expr::mul(Expr::var("n"), Expr::add(Expr::var("n"), Expr::int(1))),
        ),
        "n",
        3,
    )
    .expect("rational recurrence");
    env.insert("n".to_string(), 4.0);
    let rs4 = rat_sol.eval(&env).expect("eval rat_sol(4)");
    // Note: shift by constant is also a solution; verify difference y(5) - y(4) == 1/20
    env.insert("n".to_string(), 5.0);
    let rs5 = rat_sol.eval(&env).expect("eval rat_sol(5)");
    assert!(
        ((rs5 - rs4) - 0.05).abs() < 1e-9,
        "expected diff 1/20, got {} from {rat_sol}",
        rs5 - rs4
    );

    // Evaluator check
    let mut s = Session::new();
    let ev = s
        .eval_str("solve_rec(a[n+1] - 2*a[n] = 3^n, a[n], a[0] = 1)")
        .expect("solve_rec eval");
    assert!(ev.to_maxima_string().contains("3^n"), "got {ev}");
}
