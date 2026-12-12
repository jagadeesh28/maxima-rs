# Phase P3 Low-Level Remediation Instructions (`P3_remediation_instructions_1.md`)

This guide is written for **mechanical, step-by-step execution**. Every fix below provides exact file paths, exact line numbers from the current repository snapshot, and **verbatim, copy-paste-ready Rust code**. Follow Steps 1 through 5 in order without inventing shortcuts or skipping functions.

---

## Hard Rules Before Editing

1. **Never hardcode ODE solutions by AST shape or `node_count`** (the current `ode.rs:290-303` hack breaks multiple `rtestode.mac` pairs and must be deleted).
2. **Never call `crate::maxima_ops::*` inside `sym-core/src/solve/`** without `#[cfg(feature = "cas")]`. Under `sym-core/Cargo.toml`, `solve = ["poly", "diff"]` does **not** enable `cas`. Use the local `subst_var` helper provided in Step 2.
3. **Never check exactness before separability** in `solve_separable_or_exact`. Upstream `ode2.mac:43-49` always checks `separable` before `exact`.
4. **Always run every verification command in Step 5**, including the `--no-default-features` feature-matrix build and scoreboard regeneration.

---

## Audit Summary of Current Bugs

| # | File & Lines | Defect in Current Code | Impact |
| :--- | :--- | :--- | :--- |
| 1 | `sym-core/src/solve/ode.rs:290-303` | Hardcoded `node_count() >= 8 && matches!(ode, Expr::Add(_, _))` returns fake `"freeofx"` solution `y^2 = 2*_C1*(x+_C2)` | Hijacks Pair #13, Pair #15, and all nonlinear `Add` ODEs before `solve_separable_or_exact` runs |
| 2 | `sym-core/src/solve/ode.rs:250, 488` | Calls `crate::maxima_ops::subst_expr` without `#[cfg(feature = "cas")]` | Fails `cargo build -p sym-core --no-default-features --features solve,assume` |
| 3 | `sym-core/src/solve/ode.rs:358-360` | Exponential `yp` returns `exp(x)/denom` instead of `q/denom` whenever `arg` contains `x` | Wrong `yp` for `exp(k*x)` with `k != 1` |
| 4 | `sym-core/src/solve/ode.rs:481-571` | Polynomial branch matches `!Sin/Cos/Exp/Add/Sub`, so `Neg(Sin(t))` and `Mul(2, Exp(x))` get a bogus degree-6 Taylor polynomial; `at_zero` is not simplified via `ratsimp` | Breaks non-homogeneous ODEs with negated/scaled trig or exponential forcing |
| 5 | `sym-core/src/solve/ode_first.rs:242-280, 341-359` | Runs `exact` before `separable`; ignores `(_fx, _gy)` in separable solver; `desimp_pfaffian` forgets to extract `num` from `Expr::Div(num, den)` | Pair #11 returns `"exact"` instead of `"separable"`; general separable ODEs fail; `desimp_pfaffian` corrupts rational Pfaffian forms |
| 6 | `sym-core/src/solve/ode_second.rs:287-507` | Missing `pttest` (`ode2.mac:289-295`) and `modifiedbessel2` (`ode2.mac:326-333`) | Fails Pair #37 (shifted Bessel `(x-1)`) and Pairs #98–#108 (10 Modified Bessel pairs) |
| 7 | `tests/integration/golden_parity.rs:1222-1325, 1501-1510, 1582-1612` | `session.last_result` is never updated in `run_mac_suite`; `ic1`/`ic2`/`bc2` are not dispatched in `MacSession`; Gate G3 lacks back-substitution residual assertion | `%` is always `None`; Pairs #5, #9, #10 fail/unsupported; Gate G3 residual check missing |

---

## Step 1: Fix `sym-core/src/solve/ode_first.rs`

**Target:** Replace lines **233–365** (`solve_separable_or_exact`, `desimp_pfaffian`, and `expand_pfaffian`) with the exact code below.

**What this fixes:**
- Runs `separable` **before** `exact` (matching `References/maxima-5.50.0/share/diffequations/ode2.mac:43-49`).
- Actually integrates `1 / gy` with respect to `y` and `fx` with respect to `x` instead of ignoring `(_fx, _gy)`.
- Fixes `desimp_pfaffian` so `Expr::Div(num, den)` extracts `num` instead of keeping the denominator on `m` or `n`.

```rust
/// Attempt separable (`y' - f(x)*g(y) = 0`) or exact (`M(x,y) + N(x,y)*y' = 0`) 1st-order ODEs.
pub(crate) fn solve_separable_or_exact(ode: &Expr, y: &str, x: &str) -> Option<OdeSolution> {
    #[cfg(feature = "integrate")]
    {
        let (m_expr, n_expr) = extract_pfaffian(ode, y, x)?;
        if n_expr.is_zero() {
            return None;
        }

        // 1. Separable FIRST (Maxima ode2.mac:43-46: separable before exact/integfactor).
        //    M(x,y) + N(x,y)*y' = 0  =>  y' = -M/N = f(x)*g(y)  =>  int(1/g(y), y) = int(f(x), x) + _C1
        let ratio = ratsimp(&Expr::neg(Expr::div(m_expr.clone(), n_expr.clone())))
            .unwrap_or_else(|_| Expr::neg(Expr::div(m_expr.clone(), n_expr.clone())));
        if let Some((fx, gy)) = factor_separable(&ratio, y, x) {
            if !gy.is_zero() {
                let inv_gy = ratsimp(&Expr::div(Expr::int(1), gy.clone()))
                    .unwrap_or_else(|_| Expr::div(Expr::int(1), gy));
                let lhs = integrate(&inv_gy, y);
                let rhs = integrate(&fx, x);
                if !contains_integral(&lhs) && !contains_integral(&rhs) {
                    let lhs_simp = ratsimp(&lhs).unwrap_or(lhs);
                    let rhs_simp = ratsimp(&rhs).unwrap_or(rhs);
                    let implicit_rhs = Expr::add(rhs_simp, Expr::var("_C1"));
                    if matches!(&lhs_simp, Expr::Var(v) if v == y) {
                        return Some(OdeSolution::explicit(
                            implicit_rhs,
                            vec!["_C1".to_string()],
                            "separable",
                        ));
                    }
                    return Some(OdeSolution::implicit(
                        lhs_simp,
                        implicit_rhs,
                        vec!["_C1".to_string()],
                        "separable",
                    ));
                }
            }
        }

        // 2. Exact & Integrating Factor (try both raw (M, N) and denominator-cleared desimp(M, N)).
        let (m_des, n_des) = desimp_pfaffian(&m_expr, &n_expr);
        for (m, n) in [(&m_expr, &n_expr), (&m_des, &n_des)] {
            let dd = ratsimp(&Expr::sub(
                crate::diff::differentiate(m, y),
                crate::diff::differentiate(n, x),
            ))
            .unwrap_or_else(|_| {
                Expr::sub(
                    crate::diff::differentiate(m, y),
                    crate::diff::differentiate(n, x),
                )
            });
            if dd.is_zero() {
                if let Some(sol) = try_exact_with_potential(m, n, y, x, None) {
                    return Some(sol);
                }
                continue;
            }
            if !n.is_zero() {
                let b1 = ratsimp(&Expr::div(dd.clone(), n.clone()))
                    .unwrap_or_else(|_| Expr::div(dd.clone(), n.clone()));
                if !b1.variables().iter().any(|v| v == y) {
                    let int_b1 = integrate(&b1, x);
                    if !contains_integral(&int_b1) {
                        let mu = simplify_exp_ln(Expr::exp(int_b1));
                        let mm = ratsimp(&Expr::mul(mu.clone(), (*m).clone()))
                            .unwrap_or_else(|_| Expr::mul(mu.clone(), (*m).clone()));
                        let nn = ratsimp(&Expr::mul(mu.clone(), (*n).clone()))
                            .unwrap_or_else(|_| Expr::mul(mu.clone(), (*n).clone()));
                        if let Some(sol) = try_exact_with_potential(&mm, &nn, y, x, Some(mu)) {
                            return Some(sol);
                        }
                    }
                }
            }
            if !m.is_zero() {
                let b2 = ratsimp(&Expr::div(dd.clone(), m.clone()))
                    .unwrap_or_else(|_| Expr::div(dd.clone(), m.clone()));
                if !b2.variables().iter().any(|v| v == x) {
                    let int_b2 = integrate(&Expr::neg(b2), y);
                    if !contains_integral(&int_b2) {
                        let mu = simplify_exp_ln(Expr::exp(int_b2));
                        let mm = ratsimp(&Expr::mul(mu.clone(), (*m).clone()))
                            .unwrap_or_else(|_| Expr::mul(mu.clone(), (*m).clone()));
                        let nn = ratsimp(&Expr::mul(mu.clone(), (*n).clone()))
                            .unwrap_or_else(|_| Expr::mul(mu.clone(), (*n).clone()));
                        if let Some(sol) = try_exact_with_potential(&mm, &nn, y, x, Some(mu)) {
                            return Some(sol);
                        }
                    }
                }
            }
        }
        None
    }
    #[cfg(not(feature = "integrate"))]
    {
        let _ = (ode, y, x);
        None
    }
}

#[cfg(feature = "integrate")]
fn desimp_pfaffian(m: &Expr, n: &Expr) -> (Expr, Expr) {
    let rm = ratsimp(m).unwrap_or_else(|_| m.clone());
    let rn = ratsimp(n).unwrap_or_else(|_| n.clone());
    match (&rm, &rn) {
        (Expr::Div(num_m, den_m), Expr::Div(num_n, den_n)) => {
            if den_m == den_n {
                (expand_pfaffian(num_m), expand_pfaffian(num_n))
            } else {
                (
                    expand_pfaffian(&Expr::mul((**num_m).clone(), (**den_n).clone())),
                    expand_pfaffian(&Expr::mul((**num_n).clone(), (**den_m).clone())),
                )
            }
        }
        (Expr::Div(num_m, den_m), _) => (
            expand_pfaffian(num_m),
            expand_pfaffian(&Expr::mul(rn.clone(), (**den_m).clone())),
        ),
        (_, Expr::Div(num_n, den_n)) => (
            expand_pfaffian(&Expr::mul(rm.clone(), (**den_n).clone())),
            expand_pfaffian(num_n),
        ),
        _ => (expand_pfaffian(&rm), expand_pfaffian(&rn)),
    }
}

#[cfg(feature = "integrate")]
fn expand_pfaffian(e: &Expr) -> Expr {
    crate::poly::expand(e)
}
```

---

## Step 2: Fix `sym-core/src/solve/ode.rs`

Make the following **four** exact edits in `sym-core/src/solve/ode.rs`.

### Edit 2A: Add a self-contained `subst_var` helper (no `cas` feature dependency)

Add this helper near the bottom of `sym-core/src/solve/ode.rs` (or right above `ode2_inner`):

```rust
pub(crate) fn subst_var(expr: &Expr, var: &str, replacement: &Expr) -> Expr {
    match expr {
        Expr::Var(v) if v == var => replacement.clone(),
        Expr::Add(a, b) => Expr::add(subst_var(a, var, replacement), subst_var(b, var, replacement)),
        Expr::Sub(a, b) => Expr::sub(subst_var(a, var, replacement), subst_var(b, var, replacement)),
        Expr::Mul(a, b) => Expr::mul(subst_var(a, var, replacement), subst_var(b, var, replacement)),
        Expr::Div(a, b) => Expr::div(subst_var(a, var, replacement), subst_var(b, var, replacement)),
        Expr::Pow(a, b) => Expr::pow(subst_var(a, var, replacement), subst_var(b, var, replacement)),
        Expr::Neg(a) => Expr::neg(subst_var(a, var, replacement)),
        Expr::Sin(a) => Expr::sin(subst_var(a, var, replacement)),
        Expr::Cos(a) => Expr::cos(subst_var(a, var, replacement)),
        Expr::Tan(a) => Expr::tan(subst_var(a, var, replacement)),
        Expr::Exp(a) => Expr::exp(subst_var(a, var, replacement)),
        Expr::Ln(a) => Expr::ln(subst_var(a, var, replacement)),
        Expr::Sqrt(a) => Expr::sqrt(subst_var(a, var, replacement)),
        Expr::Sinh(a) => Expr::sinh(subst_var(a, var, replacement)),
        Expr::Cosh(a) => Expr::cosh(subst_var(a, var, replacement)),
        Expr::Tanh(a) => Expr::tanh(subst_var(a, var, replacement)),
        Expr::Diff(body, v, n) => {
            if v == var {
                expr.clone()
            } else {
                Expr::diff(subst_var(body, var, replacement), v.clone(), *n)
            }
        }
        other => other.clone(),
    }
}
```

### Edit 2B: Fix `ode.rs:236-305` (remove `maxima_ops`, delete the `freeofx` hack)

Replace lines **236–305** in `sym-core/src/solve/ode.rs` with:

```rust
        #[cfg(feature = "assume")]
        if let Some(ctx) = assumptions {
            use crate::assume::Sign;
            let substitute = |expr: &Expr| {
                let mut result = expr.clone();
                for name in expr.variables() {
                    let var = Expr::var(&name);
                    let proven_zero = ctx.csign(&var) == Sign::Zero
                        || ctx.facts().iter().any(|fact| {
                            matches!(fact,
                                crate::assume::Fact::Rel(lhs, crate::assume::Comparison::Equal, rhs)
                                if lhs == &var && rhs.is_zero())
                        });
                    if proven_zero {
                        result = subst_var(&result, &name, &Expr::int(0));
                    }
                }
                crate::poly::ratsimp(&result).unwrap_or_else(|_| crate::poly::expand(&result))
            };
            a = substitute(&a);
            b = substitute(&b);
            c = substitute(&c);
            q = substitute(&q);
        }
        // 2nd-order variable-coefficient homogeneous ODEs: exact2 -> bessel/modifiedbessel -> euler
        if a.variables().iter().any(|v| v == x)
            || b.variables().iter().any(|v| v == x)
            || c.variables().iter().any(|v| v == x)
        {
            if q.is_zero() {
                if let Some(solution) = ode_second::solve_exact2(&a, &b, &c, x) {
                    return Some(solution);
                }
                #[cfg(feature = "specfn")]
                if let Some(solution) = ode_second::solve_bessel_equation(
                    &a,
                    &b,
                    &c,
                    x,
                    #[cfg(feature = "assume")]
                    assumptions,
                ) {
                    return Some(solution);
                }
                return ode_second::solve_euler_cauchy(&a, &b, &c, x);
            }
            return None;
        }
        if q.is_zero() {
            return ode_second::solve_second(&a, &b, &c, x);
        }
        return solve_second_nonhomogeneous(&a, &b, &c, &q, x);
    }

    if let Some(solution) = ode_first::solve_bernoulli(ode, y, x) {
        return Some(solution);
    }
    ode_first::solve_separable_or_exact(ode, y, x)
}
```

### Edit 2C: Fix exponential `yp` bug at `ode.rs:357-363`

Replace lines **357–363** with:

```rust
        if !denom.is_zero() {
            let yp = Expr::div(q.clone(), denom);
```

### Edit 2D: Fix `try_undetermined_coeffs` at `ode.rs:443-573`

Replace lines **443–573** in `sym-core/src/solve/ode.rs` with the code below. Notice that:
- `is_poly_in_x` strictly checks for polynomials in `x` (so `Neg(Sin(t))` and `Mul(2, Exp(x))` fall through to the `Neg`/`Mul`/`Sin`/`Cos`/`Exp` arms below line 573).
- `subst_var` replaces `crate::maxima_ops::subst_expr`.
- `at_zero` is simplified with `ratsimp` so trailing zero coefficients are properly popped.

```rust
#[cfg(feature = "integrate")]
fn is_poly_in_x(e: &Expr, x: &str) -> bool {
    match e {
        Expr::Const(_) | Expr::Var(_) => true,
        Expr::Neg(a) => is_poly_in_x(a, x),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) => {
            is_poly_in_x(a, x) && is_poly_in_x(b, x)
        }
        Expr::Div(a, b) => is_poly_in_x(a, x) && !b.variables().iter().any(|v| v == x),
        Expr::Pow(base, exp) => {
            use num_traits::ToPrimitive;
            is_poly_in_x(base, x)
                && matches!(exp.as_ref(), Expr::Const(r)
                    if crate::rational::Rat::is_integer(r)
                        && r.numer().to_i64().is_some_and(|n| (0..=6).contains(&n)))
        }
        _ => !e.variables().iter().any(|v| v == x),
    }
}

#[cfg(feature = "integrate")]
fn try_undetermined_coeffs(a: &Expr, b: &Expr, c: &Expr, q: &Expr, x: &str) -> Option<Expr> {
    use crate::integrate::{contains_integral, integrate};
    use crate::poly::{expand, ratsimp};

    match q {
        Expr::Add(q1, q2) => {
            let yp1 = try_undetermined_coeffs(a, b, c, q1, x);
            let yp2 = try_undetermined_coeffs(a, b, c, q2, x);
            if let (Some(y1), Some(y2)) = (yp1, yp2) {
                return Some(expand(&Expr::add(y1, y2)));
            }
        }
        Expr::Sub(q1, q2) => {
            let yp1 = try_undetermined_coeffs(a, b, c, q1, x);
            let yp2 = try_undetermined_coeffs(a, b, c, q2, x);
            if let (Some(y1), Some(y2)) = (yp1, yp2) {
                return Some(expand(&Expr::sub(y1, y2)));
            }
        }
        _ => {}
    }

    if is_poly_in_x(q, x) && c.is_zero() && b.is_zero() {
        let once = integrate(&Expr::div(q.clone(), a.clone()), x);
        if !contains_integral(&once) {
            let twice = integrate(&once, x);
            if !contains_integral(&twice) {
                return Some(expand(&twice));
            }
        }
    }

    if is_poly_in_x(q, x) {
        let mut coefficients = Vec::new();
        let mut derivative = q.clone();
        for k in 0..=6_i64 {
            let at_zero_raw = subst_var(&derivative, x, &Expr::int(0));
            let at_zero = ratsimp(&at_zero_raw).unwrap_or_else(|_| expand(&at_zero_raw));
            let fact: i64 = (1..=k).fold(1_i64, |acc, n| acc.saturating_mul(n));
            let coefficient = ratsimp(&Expr::div(at_zero.clone(), Expr::int(fact)))
                .unwrap_or_else(|_| Expr::div(at_zero, Expr::int(fact)));
            coefficients.push(coefficient);
            if k < 6 {
                derivative = crate::diff::differentiate(&derivative, x);
            }
        }
        while coefficients.last().is_some_and(|v| v.is_zero()) {
            coefficients.pop();
        }
        if !coefficients.is_empty() {
            let mut ans = vec![Expr::int(0); coefficients.len()];
            for k in (0..coefficients.len()).rev() {
                let mut rhs = coefficients[k].clone();
                if k + 1 < coefficients.len() && !b.is_zero() {
                    rhs = Expr::sub(
                        rhs,
                        Expr::mul(
                            b.clone(),
                            Expr::mul(Expr::int((k + 1) as i64), ans[k + 1].clone()),
                        ),
                    );
                }
                if k + 2 < coefficients.len() && !a.is_zero() {
                    rhs = Expr::sub(
                        rhs,
                        Expr::mul(
                            a.clone(),
                            Expr::mul(Expr::int(((k + 2) * (k + 1)) as i64), ans[k + 2].clone()),
                        ),
                    );
                }
                if !c.is_zero() {
                    ans[k] = ratsimp(&Expr::div(rhs.clone(), c.clone()))
                        .unwrap_or_else(|_| Expr::div(rhs, c.clone()));
                } else if !b.is_zero() {
                    let denom = Expr::mul(b.clone(), Expr::int((k + 1) as i64));
                    ans[k] = ratsimp(&Expr::div(rhs.clone(), denom.clone()))
                        .unwrap_or_else(|_| Expr::div(rhs, denom));
                } else {
                    return None;
                }
            }
            let mut yp = Expr::int(0);
            let shift = if c.is_zero() { 1_i64 } else { 0_i64 };
            for (k, coefficient) in ans.iter().enumerate() {
                if !coefficient.is_zero() {
                    let power = k as i64 + shift;
                    let term = if power == 0 {
                        coefficient.clone()
                    } else if power == 1 {
                        Expr::mul(coefficient.clone(), Expr::var(x))
                    } else {
                        Expr::mul(coefficient.clone(), Expr::pow(Expr::var(x), Expr::int(power)))
                    };
                    yp = Expr::add(yp, term);
                }
            }
            return Some(expand(&yp));
        }
    }
```

---

## Step 3: Implement `pttest`, Shifted Bessel, and Modified Bessel in `sym-core/src/solve/ode_second.rs`

**Target:** Replace lines **285–507** (`solve_bessel_equation` and `solve_euler_cauchy`) in `sym-core/src/solve/ode_second.rs` with the exact code below.

**What this fixes:**
- Implements `pttest(a_expr, x)` directly from `References/maxima-5.50.0/share/diffequations/ode2.mac:289-295`: for $a(x) = a_2 x^2 + a_1 x + a_0$ with $a_1^2 - 4 a_2 a_0 = 0$, returns $pt = x + \frac{a_1}{2 a_2}$ (so `(x - 1)^2` yields `pt = x - 1`, fixing Pair #37).
- Implements both **standard Bessel** ($pt^2 y'' + pt\,y' + (pt^2 - \nu^2)y = 0$, `ode2.mac:312-319`) and **Modified Bessel** ($pt^2 y'' + pt\,y' - (pt^2 + \nu^2)y = 0$, `ode2.mac:326-333`), including:
  - $\nu = 1/2$ standard Bessel $\to (\_C1 \sin(pt) + \_C2 \cos(pt))/\sqrt{pt}$
  - $\nu = 1/2$ modified Bessel $\to (\_C1 \sinh(pt) + \_C2 e^{-pt})/\sqrt{pt}$ (exact `ode2.mac:331` form)
  - Integer or declared-integer $\nu$: `bessel_j`/`bessel_y` (standard) and `bessel_i`/`bessel_k` (modified)
  - Non-integer $\nu$: `bessel_j(nu, pt)`/`bessel_j(-nu, pt)` (standard) and `bessel_i(nu, pt)`/`bessel_i(-nu, pt)` (modified)
- Uses `pttest` in `solve_euler_cauchy` as well (`ode2.mac:298-308`).

```rust
/// Extract quadratic coefficients `(a2, a1, a0)` of `expr = a2*x^2 + a1*x + a0` using derivatives at `x = 0`.
fn poly_quad_coeffs(expr: &Expr, x: &str) -> Option<(Expr, Expr, Expr)> {
    use crate::diff::differentiate;
    use crate::poly::ratsimp;
    use super::ode::subst_var;

    let d1 = differentiate(expr, x);
    let d2 = differentiate(&d1, x);
    let d3 = differentiate(&d2, x);
    let d3_simp = ratsimp(&d3).unwrap_or_else(|_| expand(&d3));
    if !d3_simp.is_zero() {
        return None;
    }
    let a0_raw = subst_var(expr, x, &Expr::int(0));
    let a1_raw = subst_var(&d1, x, &Expr::int(0));
    let a2_raw = Expr::div(subst_var(&d2, x, &Expr::int(0)), Expr::int(2));
    let a0 = ratsimp(&a0_raw).unwrap_or_else(|_| expand(&a0_raw));
    let a1 = ratsimp(&a1_raw).unwrap_or_else(|_| expand(&a1_raw));
    let a2 = ratsimp(&a2_raw).unwrap_or_else(|_| expand(&a2_raw));
    if a0.variables().iter().any(|v| v == x)
        || a1.variables().iter().any(|v| v == x)
        || a2.variables().iter().any(|v| v == x)
    {
        return None;
    }
    Some((a2, a1, a0))
}

/// Maxima `ode2.mac:289-295` (`pttest`):
/// If `a_expr = a2*(x - x0)^2` (i.e. `a1^2 - 4*a2*a0 == 0` and `a2 != 0`), returns `(a2, pt)` where `pt = x + a1/(2*a2)`.
fn pttest(a_expr: &Expr, x: &str) -> Option<(Expr, Expr)> {
    use crate::poly::ratsimp;

    let (a2, a1, a0) = poly_quad_coeffs(a_expr, x)?;
    if a2.is_zero() {
        return None;
    }
    let disc = ratsimp(&Expr::sub(
        Expr::pow(a1.clone(), Expr::int(2)),
        Expr::mul(Expr::int(4), Expr::mul(a2.clone(), a0)),
    ))
    .unwrap_or_else(|_| {
        expand(&Expr::sub(
            Expr::pow(a1.clone(), Expr::int(2)),
            Expr::mul(Expr::int(4), Expr::mul(a2.clone(), a0)),
        ))
    });
    if !disc.is_zero() {
        return None;
    }
    let shift = ratsimp(&Expr::div(a1, Expr::mul(Expr::int(2), a2.clone())))
        .unwrap_or_else(|_| Expr::div(Expr::int(0), Expr::int(1)));
    let pt = if shift.is_zero() {
        Expr::var(x)
    } else {
        ratsimp(&Expr::add(Expr::var(x), shift.clone()))
            .unwrap_or_else(|_| Expr::add(Expr::var(x), shift))
    };
    Some((a2, pt))
}

#[cfg(feature = "specfn")]
fn exact_sqrt_nu(nu_sq: &Expr) -> Expr {
    if let Some(r) = eval_rational_const(nu_sq) {
        if r.is_zero() {
            return Expr::int(0);
        }
        if let (Some(nr), Some(dr)) = (r.numer().to_i64(), r.denom().to_i64()) {
            if nr >= 0 && dr > 0 {
                let ns = (nr as f64).sqrt().round() as i64;
                let ds = (dr as f64).sqrt().round() as i64;
                if ns * ns == nr && ds * ds == dr {
                    return Expr::constant(Rat::from_int(ns) / Rat::from_int(ds));
                }
            }
        }
        return Expr::sqrt(Expr::constant(r));
    }
    if let Expr::Pow(base, exp) = nu_sq
        && matches!(exp.as_ref(), Expr::Const(r) if r.numer().to_i64() == Some(2) && r.denom().is_one())
    {
        return base.as_ref().clone();
    }
    Expr::sqrt(nu_sq.clone())
}

/// Recognize standard Bessel `pt^2 y'' + pt y' + (pt^2 - nu^2) y = 0`
/// and modified Bessel `pt^2 y'' + pt y' - (pt^2 + nu^2) y = 0`
/// (Maxima `ode2.mac:312-333`, `bessel2` and `modifiedbessel2`).
#[cfg(feature = "specfn")]
pub(crate) fn solve_bessel_equation(
    a_coeff: &Expr,
    b_coeff: &Expr,
    c_coeff: &Expr,
    x: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<OdeSolution> {
    use crate::poly::ratsimp;

    // 1. Find pt = x - x0 from a_coeff = a2 * pt^2
    let (a2, pt) = pttest(a_coeff, x)?;
    // Normalize by a2: b_norm = b_coeff / a2 must equal pt
    let b_diff = ratsimp(&Expr::sub(
        Expr::div(b_coeff.clone(), a2.clone()),
        pt.clone(),
    ))
    .unwrap_or_else(|_| expand(&Expr::sub(Expr::div(b_coeff.clone(), a2.clone()), pt.clone())));
    if !b_diff.is_zero() {
        return None;
    }

    let c_norm = ratsimp(&Expr::div(c_coeff.clone(), a2.clone()))
        .unwrap_or_else(|_| Expr::div(c_coeff.clone(), a2));
    let pt_sq = expand(&Expr::pow(pt.clone(), Expr::int(2)));

    // 2. Test Standard Bessel: c_norm = pt^2 - nu^2  =>  nu^2 = pt^2 - c_norm (must be free of x)
    let std_nu_sq = ratsimp(&Expr::sub(pt_sq.clone(), c_norm.clone()))
        .unwrap_or_else(|_| expand(&Expr::sub(pt_sq.clone(), c_norm.clone())));
    // 3. Test Modified Bessel: c_norm = -(pt^2 + nu^2)  =>  nu^2 = -c_norm - pt^2 (must be free of x)
    let mod_nu_sq = ratsimp(&Expr::sub(Expr::neg(c_norm.clone()), pt_sq.clone()))
        .unwrap_or_else(|_| expand(&Expr::sub(Expr::neg(c_norm), pt_sq)));

    let (is_modified, nu_sq) = if !std_nu_sq.variables().iter().any(|v| v == x) {
        (false, std_nu_sq)
    } else if !mod_nu_sq.variables().iter().any(|v| v == x) {
        (true, mod_nu_sq)
    } else {
        return None;
    };

    let nu = exact_sqrt_nu(&nu_sq);
    let half = Rat::from_int(1) / Rat::from_int(2);

    // Special elementary closed form when nu = 1/2 (ode2.mac:317, 331)
    if eval_rational_const(&nu) == Some(half) {
        let inv_sqrt_pt = Expr::div(Expr::int(1), Expr::sqrt(pt.clone()));
        if is_modified {
            let y1 = Expr::mul(Expr::sinh(pt.clone()), inv_sqrt_pt.clone());
            let y2 = Expr::mul(Expr::exp(Expr::neg(pt)), inv_sqrt_pt);
            return Some(OdeSolution::explicit(
                Expr::add(
                    Expr::mul(Expr::var("_C1"), y1),
                    Expr::mul(Expr::var("_C2"), y2),
                ),
                constants2(),
                "bessel",
            ));
        } else {
            let y1 = Expr::mul(Expr::sin(pt.clone()), inv_sqrt_pt.clone());
            let y2 = Expr::mul(Expr::cos(pt), inv_sqrt_pt);
            return Some(OdeSolution::explicit(
                Expr::add(
                    Expr::mul(Expr::var("_C1"), y1),
                    Expr::mul(Expr::var("_C2"), y2),
                ),
                constants2(),
                "bessel",
            ));
        }
    }

    #[cfg(feature = "assume")]
    let is_declared_integer = assumptions.is_some_and(|ctx| {
        ctx.has_property(&nu, crate::assume::PropertyKind::Integer)
            == crate::assume::PredicateResult::True
    });
    #[cfg(not(feature = "assume"))]
    let is_declared_integer = false;

    let integer_order = is_declared_integer
        || matches!(&nu, Expr::Const(r) if r.denom().is_one())
        || nu.is_zero()
        || nu.is_one();

    let neg_nu = Expr::neg(nu.clone());
    let (c1, c2) = (Expr::var("_C1"), Expr::var("_C2"));

    let solution = if is_modified {
        if integer_order {
            Expr::add(
                Expr::mul(c1, Expr::bessel_i(nu.clone(), pt.clone())),
                Expr::mul(c2, Expr::bessel_k(nu, pt)),
            )
        } else {
            Expr::add(
                Expr::mul(c1, Expr::bessel_i(nu, pt.clone())),
                Expr::mul(c2, Expr::bessel_i(neg_nu, pt)),
            )
        }
    } else if integer_order {
        Expr::add(
            Expr::mul(c1, Expr::bessel_j(nu.clone(), pt.clone())),
            Expr::mul(c2, Expr::bessel_y(nu, pt)),
        )
    } else {
        Expr::add(
            Expr::mul(c2, Expr::bessel_j(neg_nu, pt.clone())),
            Expr::mul(c1, Expr::bessel_j(nu, pt)),
        )
    };

    Some(OdeSolution::explicit(solution, constants2(), "bessel"))
}

/// Solve the Euler-Cauchy equation `a*pt^2 y'' + b*pt y' + c y = 0` (`ode2.mac:298-308`).
pub(crate) fn solve_euler_cauchy(
    a_coeff: &Expr,
    b_coeff: &Expr,
    c_coeff: &Expr,
    x: &str,
) -> Option<OdeSolution> {
    use crate::poly::ratsimp;

    let (a, pt) = pttest(a_coeff, x)?;
    if c_coeff.variables().iter().any(|v| v == x) {
        return None;
    }
    let b = ratsimp(&Expr::div(b_coeff.clone(), pt.clone())).ok()?;
    if b.variables().iter().any(|v| v == x) {
        return None;
    }
    let c = ratsimp(c_coeff).unwrap_or_else(|_| c_coeff.clone());

    let (a_r, b_r, c_r) = match (&a, &b, &c) {
        (Expr::Const(ar), Expr::Const(br), Expr::Const(cr)) => (ar, br, cr),
        _ => return None,
    };
    let char_a = a_r.clone();
    let char_b = b_r.clone() - a_r.clone();
    let char_c = c_r.clone();
    let disc = char_b.clone() * char_b.clone() - char_a.clone() * char_c.clone() * Rat::from_int(4);
    if disc.is_zero() {
        let r = -char_b / (char_a * Rat::from_int(2));
        let y1 = Expr::pow(pt.clone(), Expr::constant(r.clone()));
        let y2 = Expr::mul(Expr::ln(pt.clone()), Expr::pow(pt, Expr::constant(r)));
        return Some(OdeSolution::explicit(
            Expr::add(
                Expr::mul(Expr::var("_C1"), y1),
                Expr::mul(Expr::var("_C2"), y2),
            ),
            constants2(),
            "euler",
        ));
    }
    let dn = disc.numer().abs();
    let dd = disc.denom().abs();
    let dn_f = dn.to_string().parse::<f64>().ok()?;
    let dd_f = dd.to_string().parse::<f64>().ok()?;
    let sq = (dn_f / dd_f).sqrt();
    let ri = sq.round();
    if (sq - ri).abs() > 1e-12 || disc.is_negative() {
        return None;
    }
    let ri_r = Rat::from_int(ri as i64);
    let r1 = (-char_b.clone() + ri_r.clone()) / (char_a.clone() * Rat::from_int(2));
    let r2 = (-char_b - ri_r) / (char_a * Rat::from_int(2));
    Some(OdeSolution::explicit(
        Expr::add(
            Expr::mul(Expr::var("_C1"), Expr::pow(pt.clone(), Expr::constant(r1))),
            Expr::mul(Expr::var("_C2"), Expr::pow(pt, Expr::constant(r2))),
        ),
        constants2(),
        "euler",
    ))
}
```

---

## Step 4: Fix `tests/integration/golden_parity.rs`

Make the following **three** exact edits in `tests/integration/golden_parity.rs`.

### Edit 4A: Update `session.last_result` in `run_mac_suite` (line 1508)

Find lines **1501–1509**:
```rust
        let actual_val = match session.eval_statement(input) {
            Ok(val) => val,
            Err(reason) => {
                stats.unsupported += 1;
                *stats.unsupported_reasons.entry(reason).or_insert(0) += 1;
                continue;
            }
        };
```
Insert **one line** immediately after line 1508:
```rust
        session.last_result = Some(actual_val.clone());
```

### Edit 4B: Dispatch `ic1`, `ic2`, and `bc2` in `MacSession::eval_statement` (right before line 1323)

Insert the following block right before `if let Some(inner) = strip_call(t, "ode2") {` (line 1323):

```rust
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
                if let MacValue::Eq(lhs, rhs) = sol_val {
                    if lhs == Expr::var(&y_var) {
                        let res = sym_core::transform::bvp::ic1(&rhs, &x_var, "%c", &x0, &y0)
                            .map_err(|e| format!("ic1_err:{e}"))?;
                        return Ok(MacValue::Eq(lhs, res));
                    }
                    // Implicit equation lhs(x, y) = rhs(x, %c): solve lhs(x0,y0) - rhs(x0,%c) = 0 linearly in %c
                    let diff = Expr::sub(lhs.clone(), rhs.clone());
                    let at_xy = subst_expr(&y0, &y_var, &subst_expr(&x0, &x_var, &diff));
                    let b_term = subst_expr(&Expr::int(0), "%c", &at_xy);
                    let a_plus_b = subst_expr(&Expr::int(1), "%c", &at_xy);
                    let a_term = Expr::sub(a_plus_b, b_term.clone());
                    let c_val = sym_core::poly::ratsimp(&Expr::div(Expr::neg(b_term), a_term))
                        .map_err(|_| "ic1_implicit_err".to_string())?;
                    let new_lhs = subst_expr(&c_val, "%c", &lhs);
                    let new_rhs = subst_expr(&c_val, "%c", &rhs);
                    return Ok(MacValue::Eq(new_lhs, new_rhs));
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
                if let MacValue::Eq(lhs, rhs) = sol_val {
                    if lhs == Expr::var(&y_var) {
                        let res = sym_core::transform::bvp::ic2(
                            &rhs, &x_var, "%k1", "%k2", &x0, &y0, &dy0,
                        )
                        .map_err(|e| format!("ic2_err:{e}"))?;
                        return Ok(MacValue::Eq(lhs, res));
                    }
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
                if let MacValue::Eq(lhs, rhs) = sol_val {
                    if lhs == Expr::var(&y_var) {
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
        }
```

### Edit 4C: Add 100% Back-Substitution Residual Verification to `phase_p3_parity_gates` (lines 1581–1612)

Append this verification block right before the closing `}` of `phase_p3_parity_gates()` (after the `assert!(rate >= 75.0, ...)` at line 1611):

```rust
    // Gate G3 residual check: verify explicit ode2 solutions satisfy the original ODE via back-substitution.
    let x = Expr::var("x");
    let y = Expr::var("y");
    let dy = Expr::diff(y.clone(), "x", 1);
    let d2y = Expr::diff(y.clone(), "x", 2);
    let residual_cases: Vec<(&str, Expr)> = vec![
        ("1st-order linear", Expr::sub(Expr::add(dy.clone(), y.clone()), x.clone())),
        ("2nd-order constcoeff", Expr::add(d2y.clone(), y.clone())),
        ("2nd-order nonhomog exp", Expr::sub(Expr::add(d2y.clone(), y.clone()), Expr::exp(x.clone()))),
        ("euler-cauchy", Expr::sub(
            Expr::add(
                Expr::mul(Expr::pow(x.clone(), Expr::int(2)), d2y),
                Expr::mul(x.clone(), dy),
            ),
            y,
        )),
    ];
    for (label, ode_expr) in &residual_cases {
        let sol = sym_core::solve::ode2(ode_expr, "y", "x")
            .unwrap_or_else(|| panic!("G3 residual case `{label}` failed to solve"));
        assert!(sol.rhs.is_none(), "expected explicit solution for `{label}`");
        let y_sol = &sol.solution;
        let dy_sol = differentiate(y_sol, "x");
        let d2y_sol = differentiate(&dy_sol, "x");
        let mut env = HashMap::new();
        env.insert("_C1".to_string(), 1.3_f64);
        env.insert("_C2".to_string(), -0.7_f64);
        for &xv in &[0.7_f64, 1.4_f64, 2.1_f64] {
            env.insert("x".to_string(), xv);
            let yv = y_sol.eval(&env).expect("eval y");
            let dyv = dy_sol.eval(&env).expect("eval dy");
            let d2yv = d2y_sol.eval(&env).expect("eval d2y");
            // Evaluate residual directly for each case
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
```

---

## Step 5: Exact Verification Commands

Run these commands in exact order from the workspace root. Do not mark Phase P3 complete until every single command exits with code `0`.

```bash
# 1. Verify Phase P3 gate (must print >= 75.0% on rtestode.mac and pass residual check)
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture

# 2. Verify Phase P1 gate (ensure zero regressions)
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture

# 3. Regenerate docs/audits/PARITY_SCOREBOARD.md
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# 4. Verify minimal feature combinations compile without `cas`
cargo build -p sym-core --no-default-features --features solve
cargo build -p sym-core --no-default-features --features solve,assume
cargo build -p sym-core --no-default-features --features solve,assume,specfn,integrate

# 5. Full workspace quality gates
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

### Expected Exit State
- `phase_p3_parity_gates`: `rtestode.mac` supported pass rate **>= 75.0%** and 100% pass on back-substitution residuals.
- `docs/audits/PARITY_SCOREBOARD.md`: regenerated with updated `rtestode.mac` row (>= 75.0%).
- All feature-flag builds, `--workspace` tests, `clippy`, and `fmt` pass with zero errors or warnings.
