# Phase P5 Implementation Instructions (`P5_instructions.md`)

**Target Repository:** `E:\Rust\Max` (`maxima-rs`)

**Phase P5 Scope:** Limits (`rtest_limit.mac`), Taylor/Puiseux Series (`rtest_taylor.mac`), Laplace Transforms (`rtest_laplace.mac`), and Multivariate Algebraic Systems (`rtest_algsys.mac`).

**Gate G5 Passing Criteria (`phase_p5_parity_gates`):**

* `rtest_algsys.mac >= 70.0%` supported pass rate **and** `passed >= 20` (real multivariate `algsys` evaluations, not setup-only pairs)

* `rtest_laplace.mac >= 70.0%` supported pass rate **and** `passed >= 30` (real `laplace` evaluations, not setup-only pairs)

* `rtest_limit.mac >= 60.0%` supported pass rate **and** `passed >= 36`

* `rtest_taylor.mac >= 75.0%` supported pass rate **and** `passed >= 48`

* **Zero regressions** on Gates G1–G4 (`phase_p1_parity_gates`, `phase_p3_parity_gates`, `phase_p4_parity_gates`), all unit/integration tests, feature-isolated builds, `cargo fmt --all -- --check`, and `cargo clippy --workspace --all-targets -- -D warnings`.

**Hard Rules (Avoid Past Pitfalls):**

1. **Never** weaken `golden_parity.rs` equivalence checks or return fake/approximate answers when an exact rule does not apply — return `None` / `Err(...)` cleanly so unimplemented forms stay `Unsupported`.

2. **Respect feature flags:** `sym-core/Cargo.toml` defines `limit = ["series", "poly"]`, `solve = ["poly", "diff"]`, `transform = ["diff", "poly", "solve", "specfn", "dep:thiserror"]`. Guard any `SpecialFnKind` or `Expr::I` code with `#[cfg(feature = "specfn")]` / `#[cfg(feature = "complex")]` when inside `solve`, `limit`, or `series`.

3. **Always run Cargo inside the VS Developer Command Prompt** (`E:\VS studio\Common7\Tools\VsDevCmd.bat -arch=x64`) so the MSVC linker is on `PATH`.

## Task 1: Fix `parse_maxima_cas` Whitespace Bug & Add `Delta`/`UnitStep` Special Functions

### 1A. Fix whitespace before `(` in `parse_maxima_cas`

**File:** `sym-core/src/parser/maxima.rs` (lines 1148 and 1158)

`rtest_laplace.mac` writes `laplace (0, u, v)` with a space before `(`. Currently line 1148 slices `&s[..open]` without `.trim()`, causing all 57 `laplace (...)` calls to fail parsing!

Change lines 1148 and 1158 from:

```
        let name = &s[..open];
        let args = split_top_level(&s[open + 1..close]);
        ...
        let v = |i: usize| args[i].to_string();

```

to:

```
        let name = s[..open].trim();
        let args = split_top_level(&s[open + 1..close]);
        ...
        let v = |i: usize| args[i].trim().to_string();

```

### 1B. Add `Delta` and `UnitStep` to `SpecialFnKind`

**File:** `sym-core/src/specfn/mod.rs`

1. Add two variants to `pub enum SpecialFnKind`:

```
    /// Dirac delta distribution $\delta(x)$.
    Delta,
    /// Heaviside unit step function $\theta(x)$ (`unit_step` / `hstep`).
    UnitStep,

```

2. Add match arms in every exhaustive `match` inside `sym-core/src/specfn/mod.rs`:

   * `as_str`:

     ```
     Self::Delta => "delta",
     Self::UnitStep => "unit_step",
     
     ```

   * `from_name`:

     ```
     "delta" => Some(Self::Delta),
     "unit_step" | "hstep" => Some(Self::UnitStep),
     
     ```

   * `expected_arity`:

     ```
     Self::Delta | Self::UnitStep => 1,
     
     ```

   * `eval_exact`:

     ```
     Self::Delta | Self::UnitStep => None,
     
     ```

   * `eval_f64`:

     ```
     Self::Delta => None,
     Self::UnitStep => {
         let x = args.first()?.eval(env)?;
         if x > 0.0 {
             Some(1.0)
         } else if x < 0.0 {
             Some(0.0)
         } else {
             None
         }
     }
     
     ```

   * `to_latex`:

     ```
     Self::Delta => format!("\\delta\\left({}\\right)", args[0].to_latex()),
     Self::UnitStep => format!("\\theta\\left({}\\right)", args[0].to_latex()),
     
     ```

   * `diff_special_fn`:

     ```
     SpecialFnKind::UnitStep => Expr::mul(
         Expr::special_fn(SpecialFnKind::Delta, vec![args[0].clone()]),
         crate::diff::differentiate(&args[0], var),
     ),
     SpecialFnKind::Delta => Expr::derivative(
         Expr::special_fn(SpecialFnKind::Delta, vec![args[0].clone()]),
         Expr::var(var),
     ),
     
     ```

3. **File:** `sym-core/src/parser/maxima.rs` (inside `build_call`, near `"erf"` / `"erfc"` around line 615):

```
        #[cfg(feature = "specfn")]
        "delta" => {
            if args.len() != 1 {
                return cut();
            }
            Ok(Expr::special_fn(crate::specfn::SpecialFnKind::Delta, args))
        }
        #[cfg(feature = "specfn")]
        "unit_step" | "hstep" => {
            if args.len() != 1 {
                return cut();
            }
            Ok(Expr::special_fn(
                crate::specfn::SpecialFnKind::UnitStep,
                args,
            ))
        }

```

## Task 2: Expand Forward Laplace Engine (`sym-core/src/transform/laplace.rs`)

**File:** `sym-core/src/transform/laplace.rs`

### 2A. Add affine linear extractor `extract_linear_affine(expr, t)`

Add this helper right after `extract_linear_coeff` (around line 473):

```
/// Extract `(a, b)` from an affine expression `a*t + b` where `a, b` do not depend on `t`
/// and `a` is non-zero.
fn extract_linear_affine(expr: &Expr, t: &str) -> Option<(Expr, Expr)> {
    if !expr.variables().contains(&t.to_string()) {
        return None;
    }
    if let Some(a) = extract_linear_coeff(expr, t) {
        return Some((a, Expr::int(0)));
    }
    match expr {
        Expr::Neg(inner) => {
            let (a, b) = extract_linear_affine(inner, t)?;
            Some((Expr::neg(a), Expr::neg(b)))
        }
        Expr::Add(x, y) => {
            let x_has = x.variables().contains(&t.to_string());
            let y_has = y.variables().contains(&t.to_string());
            match (x_has, y_has) {
                (true, false) => {
                    let (a, b) = extract_linear_affine(x, t)?;
                    Some((a, Expr::add(b, (**y).clone())))
                }
                (false, true) => {
                    let (a, b) = extract_linear_affine(y, t)?;
                    Some((a, Expr::add((**x).clone(), b)))
                }
                _ => None,
            }
        }
        Expr::Sub(x, y) => {
            let x_has = x.variables().contains(&t.to_string());
            let y_has = y.variables().contains(&t.to_string());
            match (x_has, y_has) {
                (true, false) => {
                    let (a, b) = extract_linear_affine(x, t)?;
                    Some((a, Expr::sub(b, (**y).clone())))
                }
                (false, true) => {
                    let (a, b) = extract_linear_affine(y, t)?;
                    Some((Expr::neg(a), Expr::sub((**x).clone(), b)))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Extract `(c, d)` from `exp(c*t + d)` or `%e^(c*t + d)`.
fn extract_exp_affine(expr: &Expr, t: &str) -> Option<(Expr, Expr)> {
    match expr {
        Expr::Exp(arg) => extract_linear_affine(arg, t),
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::E) => {
            extract_linear_affine(exp, t)
        }
        _ => None,
    }
}

/// If `expr` is `unit_step(t - a)` or `unit_step(t)` (with `a` independent of `t`),
/// return `Some(a)` (with `a = 0` for `unit_step(t)`).
#[cfg(feature = "specfn")]
fn extract_unit_step_shift(expr: &Expr, t: &str) -> Option<Expr> {
    let Expr::SpecialFn(crate::specfn::SpecialFnKind::UnitStep, args) = expr else {
        return None;
    };
    let arg = args.first()?;
    let (a, b) = extract_linear_affine(arg, t)?;
    if a.is_one() {
        // arg = t + b = t - (-b), so shift is -b
        if b.is_zero() {
            Some(Expr::int(0))
        } else {
            Some(Expr::neg(b))
        }
    } else {
        None
    }
}

```

### 2B. Upgrade `try_laplace` match arms in `sym-core/src/transform/laplace.rs`

Update `try_laplace` as follows:

1. **In `Expr::Mul(a, b)`** (around lines 66–89):

   * Add `lapshift` (`f(t) * unit_step(t - shift) = exp(-shift * s) * L{f(t + shift)}`) **before** frequency shift:

     ```
            // Time shift (Heaviside step): L{g(t) * unit_step(t - shift)} = exp(-shift*s) * L{g(t + shift)}
            #[cfg(feature = "specfn")]
            if let Some(shift) = extract_unit_step_shift(a, t) {
                let shifted_g = if shift.is_zero() {
                    (**b).clone()
                } else {
                    subst(b, t, &Expr::add(Expr::var(t), shift.clone()))
                };
                let g_s = try_laplace(&shifted_g, t, s)?;
                return Ok(if shift.is_zero() {
                    g_s
                } else {
                    Expr::mul(Expr::exp(Expr::neg(Expr::mul(shift, Expr::var(s)))), g_s)
                });
            }
            #[cfg(feature = "specfn")]
            if let Some(shift) = extract_unit_step_shift(b, t) {
                let shifted_g = if shift.is_zero() {
                    (**a).clone()
                } else {
                    subst(a, t, &Expr::add(Expr::var(t), shift.clone()))
                };
                let g_s = try_laplace(&shifted_g, t, s)?;
                return Ok(if shift.is_zero() {
                    g_s
                } else {
                    Expr::mul(Expr::exp(Expr::neg(Expr::mul(shift, Expr::var(s)))), g_s)
                });
            }
     
     ```

   * Upgrade frequency shift to use `extract_exp_affine` so `exp(c*t + d) * g(t)` multiplies by `exp(d)`:

     ```
            if let Some((c, d)) = extract_exp_affine(a, t) {
                let g_s = try_laplace(b, t, s)?;
                let shifted = subst(&g_s, s, &Expr::sub(Expr::var(s), c));
                return Ok(if d.is_zero() {
                    shifted
                } else {
                    Expr::mul(Expr::exp(d), shifted)
                });
            }
            if let Some((c, d)) = extract_exp_affine(b, t) {
                let g_s = try_laplace(a, t, s)?;
                let shifted = subst(&g_s, s, &Expr::sub(Expr::var(s), c));
                return Ok(if d.is_zero() {
                    shifted
                } else {
                    Expr::mul(Expr::exp(d), shifted)
                });
            }
     
     ```

   * Add `t^k * g(t)` (for integer `2 <= k <= 6`) right after the `t * g(t)` check:

     ```
            for (pow_side, other_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                if let Expr::Pow(base, exp) = pow_side
                    && matches!(base.as_ref(), Expr::Var(n) if n == t)
                    && let Expr::Const(r) = exp.as_ref()
                    && Rat::is_integer(r)
                    && let Ok(k) = u32::try_from(&r.to_integer())
                    && (2..=6).contains(&k)
                {
                    let mut acc = try_laplace(other_side, t, s)?;
                    for _ in 0..k {
                        acc = Expr::neg(differentiate(&acc, s));
                    }
                    return Ok(acc);
                }
            }
     
     ```

2. **In `Expr::Exp(arg)` and `Expr::Pow(base, exp)`** (around lines 130–139):

   * Handle `exp(c*t + d)` -> `exp(d) / (s - c)` (and same for `Expr::Pow(Expr::E, arg)`):

     ```
        Expr::Exp(arg) => {
            if let Some((c, d)) = extract_linear_affine(arg, t) {
                let denom = Expr::sub(Expr::var(s), c);
                let num = if d.is_zero() {
                    Expr::int(1)
                } else {
                    Expr::exp(d)
                };
                return Ok(Expr::div(num, denom));
            }
            #[cfg(feature = "specfn")]
            if let Expr::Mul(lhs, rhs) = arg.as_ref() {
                for (c_side, e_side) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())]
                {
                    if !c_side.variables().contains(&t.to_string())
                        && matches!(e_side, Expr::Exp(u) if matches!(u.as_ref(), Expr::Var(v) if v == t))
                    {
                        // exp(-a * exp(t)) => a^s * gamma_incomplete(-s, a)
                        let a = Expr::neg(c_side.clone());
                        return Ok(Expr::mul(
                            Expr::pow(a.clone(), Expr::var(s)),
                            Expr::gamma_incomplete(Expr::neg(Expr::var(s)), a),
                        ));
                    }
                }
            }
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::E) => {
            try_laplace(&Expr::exp((**exp).clone()), t, s)
        }
     
     ```

   * Also handle `Expr::Pow(base, exp)` where `base` is `(t + d)` or `(t - a)` and `exp` is a small positive integer (e.g., `expand` first if `base` is affine and `exp` is integer `<= 4`), or when `base` is `Expr::Var(t)`: already handled.

3. **In `Expr::Sin`, `Expr::Cos`, `Expr::Sinh`, `Expr::Cosh`** (lines 140–178):
   Use `extract_linear_affine(arg, t)`:

   * `sin(w*t + phi) = sin(w*t)*cos(phi) + cos(w*t)*sin(phi)` -> `(w*cos(phi) + s*sin(phi)) / (s^2 + w^2)` (reduces to `w / (s^2 + w^2)` when `phi.is_zero()`).

   * `cos(w*t + phi) = cos(w*t)*cos(phi) - sin(w*t)*sin(phi)` -> `(s*cos(phi) - w*sin(phi)) / (s^2 + w^2)` (reduces to `s / (s^2 + w^2)` when `phi.is_zero()`).

   * `sinh(a*t + b)` -> `(a*cosh(b) + s*sinh(b)) / (s^2 - a^2)`.

   * `cosh(a*t + b)` -> `(s*cosh(b) + a*sinh(b)) / (s^2 - a^2)`.

4. **Add `Expr::Ln(arg)` and `#[cfg(feature = "specfn")] Expr::SpecialFn(kind, args)` arms** right before `_ => Err(...)`:

   ```
        Expr::Ln(arg) => {
            let Some(a) = extract_linear_coeff(arg, t) else {
                return Err(TransformError::UnsupportedLaplace(f.to_string()));
            };
            // L{log(a*t)} = -(log(s/a) + %gamma) / s
            let s_over_a = if a.is_one() {
                Expr::var(s)
            } else {
                Expr::div(Expr::var(s), a)
            };
            Ok(Expr::div(
                Expr::neg(Expr::add(Expr::ln(s_over_a), Expr::var("%gamma"))),
                Expr::var(s),
            ))
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => match kind {
            crate::specfn::SpecialFnKind::Erf => {
                let arg = args
                    .first()
                    .ok_or_else(|| TransformError::UnsupportedLaplace(f.to_string()))?;
                let Some(a) = extract_linear_coeff(arg, t) else {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                };
                // L{erf(a*t)} = exp(s^2 / (4*a^2)) * (1 - erf(s / (2*a))) / s
                let s_expr = Expr::var(s);
                let exp_arg = Expr::div(
                    Expr::pow(s_expr.clone(), Expr::int(2)),
                    Expr::mul(Expr::int(4), Expr::pow(a.clone(), Expr::int(2))),
                );
                let erf_arg = Expr::div(s_expr.clone(), Expr::mul(Expr::int(2), a));
                Ok(Expr::div(
                    Expr::mul(Expr::exp(exp_arg), Expr::sub(Expr::int(1), Expr::erf(erf_arg))),
                    s_expr,
                ))
            }
            crate::specfn::SpecialFnKind::Delta => {
                let arg = args
                    .first()
                    .ok_or_else(|| TransformError::UnsupportedLaplace(f.to_string()))?;
                let Some((a, b)) = extract_linear_affine(arg, t) else {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                };
                // delta(a*t + b) has impulse at t0 = -b/a:
                // L{delta(a*t + b)} = exp(-t0 * s) / abs(a) = exp((b/a) * s) / abs(a)
                let exp_factor = if b.is_zero() {
                    Expr::int(1)
                } else {
                    let shift = if a.is_one() {
                        b
                    } else {
                        Expr::div(b, a.clone())
                    };
                    Expr::exp(Expr::mul(shift, Expr::var(s)))
                };
                if a.is_one() {
                    Ok(exp_factor)
                } else {
                    Ok(Expr::div(exp_factor, Expr::abs(a)))
                }
            }
            crate::specfn::SpecialFnKind::UnitStep => {
                let Some(shift) = extract_unit_step_shift(f, t) else {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                };
                if shift.is_zero() {
                    Ok(Expr::div(Expr::int(1), Expr::var(s)))
                } else {
                    Ok(Expr::div(
                        Expr::exp(Expr::neg(Expr::mul(shift, Expr::var(s)))),
                        Expr::var(s),
                    ))
                }
            }
            _ => Err(TransformError::UnsupportedLaplace(f.to_string())),
        },
   
   ```

## Task 3: Implement Multivariate `algsys` with Sylvester Resultant Elimination (`sym-core/src/solve/alg.rs`)

**Files:** `sym-core/src/solve/alg.rs` and `sym-core/src/solve/mod.rs`

1. In `sym-core/src/solve/mod.rs`, update line 9:

   ```
   pub use alg::{SolveStatus, algsys, linsolve};
   
   ```

2. In `sym-core/src/solve/alg.rs`, add `pub fn algsys(eqs: &[Expr], vars: &[&str]) -> Option<Vec<Vec<(String, Expr)>>>` and its clean helpers at the bottom of the file:

   * **Core building blocks (keep every helper concise and guarded):**

     1. **`subst_var_alg(expr, var, val) -> Expr`**: Recursive substitution of `var` with `val` in `Expr`.

     2. **`clear_denom_num(expr) -> Expr`**: Calls `ratsimp(expr).unwrap_or_else(|_| expand(expr))` and if the result is `Expr::Div(num, _)` returns `expand(num)` (so rational equations become polynomial equations in the remaining variables).

     3. **`poly_coeffs_in(expr, var) -> Option<Vec<Expr>>`**: Uses `Poly::from_expr(&expand(expr))` to collect `[c_0, c_1, ..., c_d]` where `expr = sum(c_k * var^k)` and each `c_k` is independent of `var`. Returns `None` if `expr` is not polynomial in `var`.

     4. **`sylvester_resultant(p_coeffs: &[Expr], q_coeffs: &[Expr]) -> Option<Expr>`**:

        * Let `m = p_coeffs.len() - 1`, `n = q_coeffs.len() - 1`. If `m == 0 || n == 0 || m + n > 6`, return `None`.

        * Build the `(m + n) x (m + n)` matrix where rows `0..n` contain `[p_m, p_{m-1}, ..., p_0]` shifted right by `row`, and rows `n..n+m` contain `[q_n, q_{n-1}, ..., q_0]` shifted right by `row - n`.

        * Compute exact determinant via recursive Laplace expansion (since size `<= 6`, this is tiny and exact over `Expr`), simplifying with `expand`.

     5. **`algsys_rec(eqs: Vec<Expr>, rem_vars: Vec<String>, depth: usize, rnum: &mut usize) -> Option<Vec<Vec<(String, Expr)>>>`**:

        * Guard: `if depth > 16 || crate::cancel::is_cancelled() { return None; }`.

        * Normalize each equation with `clear_denom_num`, dropping equations where `e.is_zero()`.

        * If any equation has NO variables from `rem_vars`:

          * Check if it simplifies to `0` (`ratsimp(&e).is_ok_and(|z| z.is_zero())`). If not, return `Some(Vec::new())` (inconsistent system: empty solution list `[]`).

        * If `eqs.is_empty()`:

          * Assign each remaining variable `v` in `rem_vars` to a fresh `%r1, %r2, ...` (`*rnum += 1; Expr::var(&format!("%r{}", *rnum))`) and return `Some(vec![assignments])`.

        * **Step A (Explicit Factor Splitting):** If any equation is `Expr::Mul(f, g)` (where both `f` and `g` depend on `rem_vars`), split into two branches (`f = 0` and `g = 0`), recurse on both, and union the solution lists! Also check if any equation has a common variable factor `v` (`c_0.is_zero()` in `poly_coeffs_in(eq, v)`): branch on `v = 0` and `eq / v = 0`.

        * **Step B (Univariate Equation):** Find an equation mentioning only **1** variable `v` from `rem_vars` with degree `1..=4`:

          * Call `solve_polynomial_classified(&eq, &v)`.

          * If status is `SolveStatus::Partial`, return `None` (higher-degree irreducible equation; do not emit partial/wrong roots).

          * If status is `SolveStatus::Empty`, return `Some(Vec::new())`.

          * For each root `r`, substitute `v -> r` into all remaining equations, recurse on `rem_vars \ {v}`, and prepend `(v, r)` to every returned solution.

        * **Step C (Linear-in-Variable Elimination):** Find a pair `(eq_idx, v)` where `poly_coeffs_in(&eq, &v)` has degree `1` (`[b, a]` with `!a.is_zero()`), preferring `a` that is independent of all `rem_vars` (a pure constant or parameter):

          * Compute `val = ratsimp(&Expr::neg(Expr::div(b, a))).unwrap_or_else(|_| Expr::neg(Expr::div(b, a)))`.

          * Substitute `v -> val` into the other equations and recurse on `rem_vars \ {v}`.

          * For each sub-solution `sol`, evaluate `val` by substituting every `(k, v_val)` in `sol` into `val`, simplify with `ratsimp`, and prepend `(v, final_val)`.

          * *(Note: If `a` depends on other `rem_vars`, also branch on `a = 0, b = 0` so zero-denominator solutions like `x = 0, y = 0` in `#4` or `#17` are not missed!)*

        * **Step D (Quadratic Difference / Resultant Elimination):**

          * Pick a variable `v` appearing in at least two equations `p, q` with `deg_v(p) <= 3` and `deg_v(q) <= 3`.

          * Compute `res = sylvester_resultant(&p_c, &q_c)?`.

          * If `res` is nonzero, add `res` to `eqs` (or solve `res` directly if univariate in another variable!) and recurse with `depth + 1`.

        * **Step E (Fallback):** If none of Steps A–D apply, return `None`.

     6. **Top-level `algsys(eqs, vars)`:**

        * Call `algsys_rec(eqs.to_vec(), vars_vec, 0, &mut 0)?`.

        * Order each solution tuple to match `vars` order.

        * **Residual Filter:** For every candidate solution tuple, substitute all `(v, val)` into each original equation `orig_eq`. Keep the tuple only if every residual simplifies to `0` (`ratsimp(&res).is_ok_and(|z| z.is_zero())`) or evaluates to `< 1e-6` on a finite numeric probe (with non-trivial values for any parameters).

        * Deduplicate identical/equivalent solution tuples and return `Some(solutions)`.

## Task 4: Upgrade `sym-core/src/limit/mod.rs` and `sym-core/src/series.rs`

### 4A. `sym-core/src/limit/mod.rs`

1. **Fix `is_neg_inf` (line 35)** so `-inf` (`Expr::Neg(Expr::Var("inf"))`) is recognized identically to `minf`:

   ```
   fn is_neg_inf(point: &Expr) -> bool {
       match point {
           Expr::Var(n) if n.as_str() == "minf" => true,
           Expr::Neg(inner) => is_pos_inf(inner),
           _ => false,
       }
   }
   
   ```

   *(This immediately fixes Pair #183 `limit(x / (x + 2^x + cos(x)), x, -inf)` and all other `-inf` limits!)*

2. **Add 1-argument infinitesimal/infinity algebra `pub fn limit_expr_only(expr: &Expr) -> Option<Expr>`:**
   Handles `rtest_limit.mac` 1-arg `limit(...)` calls:

   ```
   /// Evaluate 1-argument Maxima `limit(expr)` over infinitesimals (`zeroa`, `zerob`)
   /// and infinities (`inf`, `minf`, `infinity`, `ind`, `und`).
   pub fn limit_expr_only(expr: &Expr) -> Option<Expr> {
       let is_zero_infinitesimal =
           |e: &Expr| matches!(e, Expr::Var(n) if n == "zeroa" || n == "zerob");
       match expr {
           Expr::Var(n) if matches!(n.as_str(), "zeroa" | "zerob") => Some(Expr::int(0)),
           Expr::Var(n) if matches!(n.as_str(), "inf" | "minf" | "infinity" | "ind" | "und") => {
               Some(expr.clone())
           }
           Expr::Abs(inner) => match inner.as_ref() {
               Expr::Var(n) if matches!(n.as_str(), "inf" | "minf" | "infinity") => {
                   Some(Expr::var("inf"))
               }
               _ => None,
           },
           Expr::Mul(a, b) => {
               if (is_zero_infinitesimal(a) && is_inf_like(b))
                   || (is_inf_like(a) && is_zero_infinitesimal(b))
               {
                   return Some(Expr::var("und"));
               }
               None
           }
           Expr::Pow(a, b) => {
               if is_zero_infinitesimal(a) && is_zero_infinitesimal(b) {
                   return Some(Expr::var("und"));
               }
               None
           }
           Expr::Sub(a, b) if is_pos_inf(a) && is_pos_inf(b) => Some(Expr::var("und")),
           Expr::Add(a, b)
               if (is_pos_inf(a) && is_neg_inf(b)) || (is_neg_inf(a) && is_pos_inf(b)) =>
           {
               Some(Expr::var("und"))
           }
           _ => None,
       }
   }
   
   ```

3. **Fix `Expr::Ln(inner)` branch cuts and `log(0-)` in `limit_at_depth` (lines 226–235):**

   * When `dir == LimitDir::Plus` or `Minus` and `inner` is `-1 + c*var*%i` (or `var*%i - 1`) approaching `0`:

     * As `x -> 0+` with `c > 0`, `log(-1 + x*%i) -> %i*%pi` (Pair #106).

     * As `x -> 0-` with `c > 0`, `log(-1 + x*%i) -> -%i*%pi` (Pair #107).

   * When `li.is_zero()` and `dir == LimitDir::Plus` (or `Minus`): check the sign of `inner` as `var -> point` using `series_expand(inner, var, point, 4)`. If the leading term is **negative** on the approach side (e.g. `1 - exp(x) = -x - x^2/2 - ... < 0` for `x -> 0+`), return `Some(Expr::var("infinity"))` (Pair #225); if positive, return `Some(Expr::var("minf"))`!

4. **Extend `check_oscillatory` (lines 242–254)** for `Add(a, b)` / `Sub(a, b)`:

   * If one side approaches a finite constant (e.g. `1/x -> 0`) and the other side is `ind` (e.g. `sin(x)` as `x -> inf`), return `Some(Expr::var("ind"))` (covers `limit(1/x + sin(x), x, inf) = ind`).

### 4B. `sym-core/src/series.rs`

1. **Handle `center = inf`, `minf`, or `-inf` in `pub fn taylor(expr, var, center, order)` (lines 468–472):**
   Add this block at the very top of `taylor`:

   ```
    let is_inf_center = matches!(center, Expr::Var(n) if n == "inf");
    let is_minf_center = matches!(center, Expr::Var(n) if n == "minf")
        || matches!(center, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n == "inf"));
    if is_inf_center || is_minf_center {
        let t_name = format!("__tay_inv_{var}");
        let inv_sub = if is_inf_center {
            Expr::div(Expr::int(1), Expr::var(&t_name))
        } else {
            Expr::neg(Expr::div(Expr::int(1), Expr::var(&t_name)))
        };
        let sub_expr = crate::transform::subst(expr, var, &inv_sub);
        let s = series_expand(&sub_expr, &t_name, &Expr::int(0), order)?;
        let back = if is_inf_center {
            Expr::div(Expr::int(1), Expr::var(var))
        } else {
            Expr::neg(Expr::div(Expr::int(1), Expr::var(var)))
        };
        return Some(fold(crate::transform::subst(&s.to_expr(), &t_name, &back)));
    }
   
   ```

   *(Important: Check feature gating! `series` does NOT depend on `transform` in `sym-core/Cargo.toml`! So write a local `subst_series_var(expr, var, val)` helper inside `series.rs` instead of calling `crate::transform::subst` so `--no-default-features --features "series"` compiles cleanly!)*

2. **Generalize Puiseux fractional powers in `taylor` at `center = 0` (around line 518):**
   Right after the `Expr::Sqrt(inner)` arm, add an `Expr::Pow(inner, exp)` arm for rational exponents `p / q` (`q > 1`):

   ```
            Expr::Pow(inner, exp) => {
                if let Some(r) = const_rat(exp)
                    && let (Some(p), Some(q)) = (r.numer().to_i64(), r.denom().to_i64())
                    && q > 1
                {
                    let g = series_expand(inner, var, center, order)?;
                    if (g.valuation * p) % q != 0 {
                        let shifted = Series {
                            var: g.var.clone(),
                            center: g.center.clone(),
                            valuation: 0,
                            coeffs: g.coeffs.clone(),
                            order: g.order - g.valuation,
                        };
                        let root_shifted = pow_series_rational(shifted, p, q)?;
                        let puiseux = Expr::pow(
                            Expr::var(var),
                            Expr::constant(BigRational::new((g.valuation * p).into(), q.into())),
                        );
                        return Some(fold(Expr::mul(puiseux, root_shifted.to_expr())));
                    }
                }
            }
   
   ```

## Task 5: Wire P5 Operations & Add `phase_p5_parity_gates` in `tests/integration/golden_parity.rs`

**File:** `tests/integration/golden_parity.rs`

1. **Wire `algsys([eqs], [vars])`** inside `MacSession::eval_statement` (right before `// CAS command dispatch` around line 1738):

   ```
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
   
   ```

2. **Wire `limit(...)`** inside `MacSession::eval_statement` (right next to `algsys`) so 1-arg `limit(expr)` uses `limit_expr_only` and 3/4-arg `limit` passes `Some(&self.assumptions)`:

   ```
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
   
   ```

3. **Broaden `unordered_list`** at line 1840 of `tests/integration/golden_parity.rs`:

   ```
        let unordered_list =
            input.trim_start().starts_with("solve(") || input.contains("algsys(");
   
   ```

4. **Add `phase_p5_parity_gates` test** right after `phase_p4_parity_gates` in `tests/integration/golden_parity.rs`:

   ```
   #[test]
   fn phase_p5_parity_gates() {
       let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
           .join("References/maxima-5.50.0/tests");
       if !dir.exists() {
           return;
       }
       let algsys_stats = run_mac_suite(&dir.join("rtest_algsys.mac"));
       let laplace_stats = run_mac_suite(&dir.join("rtest_laplace.mac"));
       let limit_stats = run_mac_suite(&dir.join("rtest_limit.mac"));
       let taylor_stats = run_mac_suite(&dir.join("rtest_taylor.mac"));
   
       let rate = |s: &SuiteStats| {
           let sup = s.passed + s.failed;
           if sup == 0 {
               0.0
           } else {
               100.0 * (s.passed as f64) / (sup as f64)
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
   
   ```

## Verification & Gate G5 Checklist (Windows VS Studio Toolchain)

Run from `E:\Rust\Max` inside the VS Developer Command Prompt (`cmd /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && ...'`):

1. **Run Gate G5 first:**

   ```
   cargo test --test golden_parity phase_p5_parity_gates -- --nocapture
   
   ```

2. **Regenerate `docs/audits/PARITY_SCOREBOARD.md`:**

   ```
   cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
   
   ```

3. **Verify zero regressions on Gates G1–G4 and unit/integration suites:**

   ```
   cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
   cargo test --test golden_parity phase_p3_parity_gates -- --nocapture
   cargo test --test golden_parity phase_p4_parity_gates -- --nocapture
   cargo test --workspace
   
   ```

4. **Verify feature-isolated builds, formatting, and strict clippy:**

   ```
   cargo check --no-default-features --features "solve,integrate"
   cargo check --no-default-features --features "integrate,specfn,assume"
   cargo check --no-default-features --features "limit,series"
   cargo check --no-default-features --features "transform"
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   
   ```

All commands must exit with code `0`.