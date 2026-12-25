# `G-F06-remediation_plan_1.md` — Phase F06 Hang Elimination, Special-Function Integration & 3-Suite `G-F06` Closure Plan

**Target Agent:** Antigravity (Gemini)

**Verified Baseline (Commit `e88775e`):** Phase F06 kicked off with `irinte.rs`, `contour.rs`, `risch_de.rs`, `lrt.rs`, `risch.rs`, `defint.rs`, `mod.rs`, and `phase_f06_parity_gates` in `golden_parity.rs`. All **23/23** `sym-core` integrate unit tests, **24/24** integration tests, and `prop_integrate_then_differentiate` pass. However:

1. Running `phase_f06_parity_gates` (and `SUITE=rtestint.mac`) **hung for >60s** and had to be cancelled.

2. `SUITE=rtest_integrate_special.mac` scored **3/53 (5.7%)** against the `55%` gate.

3. `cargo check -p sym-core --no-default-features --features integrate` emits 1 warning (`unreachable pattern` at `sym-core/src/poly/resultant.rs:407`).

| Suite | Gate | Current (`e88775e`) | Target (`further_plan-06.md`) | Status / Exact Gap | 
| ----- | ----- | ----- | ----- | ----- | 
| **`rtest_integrate_special.mac`** | **`G-F06`** | **3/53 (5.7%)** | **`>= 55%`** (`>= 30/53`) | **FAIL — +27 pairs needed** (13 blocked by noun-form compare + 38 missing special-fn rules; achievable `~48/53 = 90%+`) | 
| **`rtest_integrate.mac`** | **`G-F06`** | **HUNG (>60s)** *(pre-F06: 230/887 = 25.9% total, 52.2% sup)* | **`>= 70%` Total** (`>= 621/887`) & **`>= 85%` Supported** | **BLOCKED — hang + unwired `assumptions`/`niceindices`/`risch` + missing `diff.rs` special-fn derivs + uncombined exp products** | 
| **`rtestint.mac`** | **`G-F06`** | **HUNG (>60s)** | **`>= 65%`** (`>= 234/360`) | **BLOCKED — hang in `expand`/`defint` + missing `irinte` assumptions/higher-power + `contour` `[0,inf]`/`[x,inf]`/`[0,1]` families** | 

Execute strictly in micro-batch order (`R1.1` -> `R1.4`). Never mask failures as `Unsupported`, never add `#[ignore]` or weaken assertions in `tests/`, never use production `.unwrap()` / `.expect()`, and poll `crate::cancel::is_cancelled()` in every loop (ADR-0008, ADR-0012, ADR-0013, ADR-0014).

## Micro-Batch R1.1 — Eliminate All `>60s` Hangs, Enforce Cooperative Cancellation & Fix Noun-Form Equivalence + Eval Wiring

### Root Causes Verified in `e88775e`

1. **Unbounded `for k in k_min..=k_max` Infinite Loop on Infinite Bounds (`sym-core/src/integrate/defint.rs:78-95`):**

   * `has_transcendental_pole` casts `((hi - pi / 2.0) / pi).floor() as i64` without checking `lo.is_finite() && hi.is_finite()`.

   * When `a = minf` or `b = inf`, `f64::INFINITY as i64` saturates to `i64::MAX` (`9_223_372_036_854_775_807`), running an unbounded loop with **zero `is_cancelled()` checks** that defeats `eval_with_deadline`'s 10s watchdog.

2. **Unbounded Exponential Blowup in `poly/expand.rs` (`sym-core/src/poly/expand.rs:54-99`):**

   * `expand_pow` loops `for _ in 1..n { acc = distribute(acc, base.clone()); }` with **zero `is_cancelled()` checks**, **zero exponent cap**, and **zero AST node-count cap**.

   * `integrate_product` (`sym-core/src/integrate/mod.rs:372`) calls `crate::poly::expand(expr)` unconditionally on every product that misses IBP/u-sub, causing exponential AST blowup on powers like `(a + b*x)^n`.

3. **Missing `is_cancelled()` Polling & Missing Recursion Depth Cap Across the Integration/Limit Stack:**

   * Zero `is_cancelled()` checks exist in `sym-core/src/integrate/defint.rs` (5 loops), `sym-core/src/integrate/hermite.rs` (8 loops), `sym-core/src/limit/mod.rs` (8 loops), `sym-core/src/limit/mrv.rs` (5 loops), and `sym-core/src/poly/partfrac.rs` (12 loops); `contour.rs` has 27 loops with only 1 check at entry.

   * `integrate_with_assumptions` / `integrate_core` has **no recursion depth cap**, allowing mutual recursion across `integrate_product` -> `expand`, `risch::try_log_tower` -> `integrate`, `risch_de::solve_integrating_factor` -> `integrate`, and `lrt::integrate_pf_terms` -> `integrate`.

4. **Unwired Assumptions & Missing `niceindices` / `risch` Builtins (`sym-core/src/eval/builtins.rs:2994-3025`):**

   * `"integrate"` calls `crate::integrate::integrate(...)` and `crate::integrate::defint::defint(...)`, **discarding `&env.assumptions`** even though `integrate_with_assumptions` and `defint_with_assumptions` already exist! Both `rtest_integrate.mac` (35 `assume` calls) and `rtestint.mac` (29 `assume` calls) rely heavily on active assumptions.

   * `"niceindices"` (**128 pairs = 14.4%** of `rtest_integrate.mac`) and `"risch"` (**10 pairs = 1.1%**) are missing from `builtins.rs`.

5. **Noun-Form Comparison Mismatch (`tests/integration/golden_parity.rs:2503-2604` — breaks 13/53 pairs in `rtest_integrate_special.mac` + 90 pairs in `rtest_integrate.mac` + 8 pairs in `rtestint.mac`):**

   * `integrate(f, z)` returns `Value::Expr(Expr::Integral(Box::new(f), Box::new(Expr::Var(z))))`.

   * Expected `'integrate(f, z)` evaluates via `eval_quoted` to `Value::Call("integrate", [Value::Expr(f), Value::Symbol(z)])`.

   * `eval_values_equivalent` does not match `(Value::Expr(Expr::Integral(f1, v1)), Value::Call("integrate", [f2, v2]))`, falling back to `to_maxima_string()` equality, which fails on trivial canonicalization differences (`z^(v-1)` vs `z^((-1)+v)` or factor order).

6. **Pre-existing Feature-Isolation Warning (`sym-core/src/poly/resultant.rs:407`) & Missing Supported-Rate Check in `phase_f06_parity_gates`:**

   * `is_free_of_exprs` matches every `Expr` variant before `_ => true,`, triggering an `unreachable_patterns` warning under `--no-default-features --features integrate`.

   * `phase_f06_parity_gates` checks Total Pass Rate for `rtest_integrate.mac` (`>= 70%`) but omits the `further_plan-06.md` requirement for `Supported >= 85%`.

### Exact Fixes

1. **Cap & Cancel-Guard `sym-core/src/poly/expand.rs` (`expand_pow`, `distribute`, `structural_expand`):**
   Add constants `const MAX_EXPAND_POW: u32 = 16;` and `const MAX_EXPAND_NODES: usize = 4_096;` and check `crate::cancel::is_cancelled()` at the top of `structural_expand`, `expand_pow`, and `distribute`:

   ```
   fn expand_pow(base: Expr, exp: &Expr) -> Expr {
       if crate::cancel::is_cancelled() {
           return Expr::pow(base, exp.clone());
       }
       if let Some(n) = integer_exponent(exp)
           && n <= MAX_EXPAND_POW
       {
           return match n {
               0 => Expr::int(1),
               1 => base,
               _ => {
                   let mut acc = base.clone();
                   for _ in 1..n {
                       if crate::cancel::is_cancelled() || acc.node_count() > MAX_EXPAND_NODES {
                           return Expr::pow(base, exp.clone());
                       }
                       acc = distribute(acc, base.clone());
                   }
                   acc
               }
           };
       }
       Expr::pow(base, structural_expand(exp))
   }
   
   ```

   *(If `Expr::node_count()` does not exist, add a tiny `pub fn node_count(&self) -> usize` or `exceeds_nodes(&self, limit: usize) -> bool` helper in `sym-core/src/expr/mod.rs` with early exit once `count > limit`.)*

2. **Fix Infinite-Bound Loop & `-inf` Classification in `sym-core/src/integrate/defint.rs` and `contour.rs`:**

   * In `defint.rs:point_f64` (lines 33–40), also recognize `-inf`:

     ```
     Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n.as_str() == "inf") => {
         Some(f64::NEG_INFINITY)
     }
     Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n.as_str() == "minf") => {
         Some(f64::INFINITY)
     }
     
     ```

   * Mirror the exact same `-inf` recognition in `contour.rs:classify_bound` (lines 33–50).

   * In `defint.rs:has_transcendental_pole` (lines 78–95), guard non-finite bounds and poll cancellation:

     ```
     if crate::cancel::is_cancelled() {
         return false;
     }
     // Inside Expr::Tan(arg) when arg == var:
     if !lo.is_finite() || !hi.is_finite() {
         return true; // tan(x) has infinitely many poles on any unbounded interval
     }
     let pi = std::f64::consts::PI;
     let k_min = ((lo - pi / 2.0) / pi).ceil() as i64;
     let k_max = ((hi - pi / 2.0) / pi).floor() as i64;
     if k_min <= k_max {
         // Analytic check: O(1) instead of iterating over huge intervals!
         for k in k_min..=k_min.saturating_add(2).min(k_max) {
             let pole = (k as f64 + 0.5) * pi;
             if pole > lo && pole < hi {
                 return true;
             }
         }
         if k_max - k_min > 2 {
             return true;
         }
     }
     
     ```

   * Add `if crate::cancel::is_cancelled() { return DefiniteResult::Unevaluated; }` at the top of `defint_impl`, before `limit_dir_with_assumptions`, and inside `rational_poles`.

   * In `contour.rs:count_tan_half_jumps` (lines 730–739), replace the `for k in k_min..=k_max` loop with O(1) arithmetic (`(k_max - k_min + 1)` adjusted at endpoints) so large finite bounds never iterate.

3. **Add Recursion Depth Cap in `sym-core/src/integrate/mod.rs` & Cancellation Polling in `hermite.rs`, `limit/`, `poly/partfrac.rs`:**

   * In `integrate/mod.rs`, add a thread-local recursion guard (`const MAX_INTEGRATE_DEPTH: usize = 32;`) using a `Cell<usize>` + RAII `Drop` guard around `integrate_with_assumptions` / `integrate_core`; return `noun(expr, var)` immediately if depth exceeds `MAX_INTEGRATE_DEPTH` or `crate::cancel::is_cancelled()`.

   * Add `if crate::cancel::is_cancelled() { return None; }` in `hermite.rs` (top of `integrate_rational` and inside the `while m > 1` loop at line 129), `limit/mod.rs` (top of `limit_dir_with_assumptions` and inside its loops), `limit/mrv.rs`, and `poly/partfrac.rs`.

4. **Fix `sym-core/src/poly/resultant.rs:407` Warning:**

   * Remove the unreachable `_ => true,` arm in `is_free_of_exprs` (if any `Expr` variant is feature-gated behind `matrix`/`tensor`, keep `#[allow(unreachable_patterns)]` or match the exact feature gates cleanly).

5. **Wire `assumptions`, `risch`, and `niceindices` in `sym-core/src/eval/builtins.rs`:**

   * In `"integrate"` (`builtins.rs:2994-3025`), replace `crate::integrate::integrate(...)` with `crate::integrate::integrate_with_assumptions(&env.resolve_expr(&fe), var, Some(&env.assumptions))` (under `#[cfg(feature = "assume")]`), and replace `crate::integrate::defint::defint(...)` with `crate::integrate::defint::defint_with_assumptions(..., Some(&env.assumptions))`.

   * Add `"risch"` arm directly below `"integrate"`:

     ```
     "risch" => match args.as_slice() {
         [f, v] => {
             if let (Some(fe), Some(var)) = (f.as_expr(), v.as_symbol_name()) {
                 let resolved = env.resolve_expr(&fe);
                 #[cfg(feature = "assume")]
                 let res = crate::integrate::integrate_with_assumptions(
                     &resolved,
                     var,
                     Some(&env.assumptions),
                 );
                 #[cfg(not(feature = "assume"))]
                 let res = crate::integrate::integrate(&resolved, var);
                 Ok(Value::Expr(res))
             } else {
                 Ok(Value::Call("risch".into(), args))
             }
         }
         _ => Ok(Value::Call("risch".into(), args)),
     },
     
     ```

   * Add `"niceindices"` arm: rename generated summation index variables (e.g. `i_1`, `i_2`, `i1`, `__idx_*`) inside `Expr::Sum(body, idx, lo, hi)` and `Expr::Call("sum", ...)` to canonical Maxima `niceindicespref` order `["i", "j", "k", "l", "m", "n"]` (avoiding any variable already free in `body`/`lo`/`hi`), and return the expression unchanged when no renaming is needed. Also add `"risch"` and `"niceindices"` to `is_option_named_builtin` if needed.

6. **Fix Noun-Form Equivalence & Slow-Pair Tracing in `tests/integration/golden_parity.rs`:**

   * In `eval_values_equivalent` (`golden_parity.rs:2511`), add explicit arms BEFORE `(a, b) =>`:

     ```
     (Value::Expr(Expr::Integral(f1, v1)), Value::Call(n, cargs))
     | (Value::Call(n, cargs), Value::Expr(Expr::Integral(f1, v1)))
         if n == "integrate" && cargs.len() == 2 =>
     {
         cargs[0].as_expr().is_some_and(|f2| exprs_equivalent(f1, &f2))
             && cargs[1].as_expr().is_some_and(|v2| exprs_equivalent(v1, &v2))
     }
     (Value::Expr(Expr::Derivative(f1, v1)), Value::Call(n, cargs))
     | (Value::Call(n, cargs), Value::Expr(Expr::Derivative(f1, v1)))
         if n == "diff" && cargs.len() == 2 =>
     {
         cargs[0].as_expr().is_some_and(|f2| exprs_equivalent(f1, &f2))
             && cargs[1].as_expr().is_some_and(|v2| exprs_equivalent(v1, &v2))
     }
     
     ```

     Also check inside `exprs_equivalent(a, b)` for `(Expr::Integral(f1, v1), Expr::Integral(f2, v2))` -> `exprs_equivalent(f1, f2) && exprs_equivalent(v1, v2)` (and `Expr::Call("integrate", [f, v])` <-> `Expr::Integral(f, v)` for nested noun integrals inside sums/products, which appear in `rtest_integrate.mac` pairs #119–123!).

   * In `run_eval_suite`, when `std::env::var("TRACE_SLOW").is_ok()`, time each pair with `Instant::now()` and print pairs taking `> 1000 ms` (`eprintln!("  SLOW #{idx} ({ms}ms): {inp}")`).

   * In `phase_f06_parity_gates`, also compute `sup_rate = st.passed * 100.0 / (st.total_pairs - st.unsupported).max(1)` and enforce `sup_rate >= 85.0` for `rtest_integrate.mac` per `further_plan-06.md`.

### R1.1 Verification Commands

```
cargo check -p sym-core --no-default-features --features integrate
TRACE_SLOW=1 SUITE=rtest_integrate_special.mac cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
TRACE_SLOW=1 SUITE=rtestint.mac cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
TRACE_SLOW=1 SUITE=rtest_integrate.mac cargo test --test golden_parity phase_f06_parity_gates -- --nocapture

```

**Exit Criteria for R1.1:** Zero warnings under `--no-default-features --features integrate`; all three suites complete without hanging (target `< 20s` per suite; fix any single pair flagged by `TRACE_SLOW=1` before moving on); `rtest_integrate_special.mac` lifts from `3/53 (5.7%)` to `~15/53 (28.3%)`.

## Micro-Batch R1.2 — Special-Function Integrals & Derivatives (`rtest_integrate_special.mac`: `~28% -> >= 85%`, Unblocks 123 `diffcheck` Pairs in `rtest_integrate.mac`)

### Root Causes Verified in `e88775e`

1. **`sym-core/src/integrate/` has zero rules for `gamma_incomplete`, `expintegral_*`, `lambert_w`, `bessel_j`, or `psi[n]`:**

   * All 38 non-noun integrals in `rtest_integrate_special.mac` fall straight through to unevaluated `integrate(...)`.

2. **`sym-core/src/diff.rs:303-307` does not differentiate ANY `Expr::Call` special function:**

   * Every `diff(gamma_incomplete(a, w), z)`, `diff(erf(u), z)`, `diff(erfi(u), z)`, `diff(expintegral_*(...), z)`, and `diff(lambert_w(u), z)` returns an unevaluated `Expr::Derivative(...)`.

   * This breaks **all 123 `diffcheck(...)` pairs** in `rtest_integrate.mac` AND prevents symbolic `diff(F, x) - f == 0` soundness verification.

### Exact Fixes

1. **Add Special-Function Chain-Rule Derivatives in `sym-core/src/diff.rs` (at `Expr::Call(name, args)` around line 303):**
   Port exact upstream `grad` properties from `References/maxima-5.50.0/src/{gamma,expintegral,bessel,specfn}.lisp`:

   | Function | Derivative wrt `var` (where `du = diff(u, var)`) | 
   | ----- | ----- | 
   | `gamma_incomplete(a, u)` (`a` free of `var`) | `-u^(a - 1) * exp(-u) * du` | 
   | `erf(u)` | `(2 / sqrt(%pi)) * exp(-u^2) * du` | 
   | `erfi(u)` | `(2 / sqrt(%pi)) * exp(u^2) * du` | 
   | `erfc(u)` | `-(2 / sqrt(%pi)) * exp(-u^2) * du` | 
   | `expintegral_ei(u)` | `(exp(u) / u) * du` | 
   | `expintegral_e(v, u)` (`v` free of `var`) | `-expintegral_e(v - 1, u) * du` | 
   | `expintegral_e1(u)` | `-(exp(-u) / u) * du` | 
   | `expintegral_li(u)` | `(1 / ln(u)) * du` | 
   | `expintegral_si(u)` | `(sin(u) / u) * du` | 
   | `expintegral_ci(u)` | `(cos(u) / u) * du` | 
   | `expintegral_shi(u)` | `(sinh(u) / u) * du` | 
   | `expintegral_chi(u)` | `(cosh(u) / u) * du` | 
   | `lambert_w(u)` | `(lambert_w(u) / (u * (1 + lambert_w(u)))) * du` | 
   | `log_gamma(u)` | `Expr::Call("psi_0", ...)` / subscripted `psi[0](u) * du` | 
   | `bessel_j(n, u)` (`n` free of `var`) | `((bessel_j(n - 1, u) - bessel_j(n + 1, u)) / 2) * du` | 

   *(Return `Expr::int(0)` immediately when all arguments are free of `var`.)*

2. **Create `sym-core/src/integrate/special.rs` and Wire Into `integrate/mod.rs`:**
   Call `special::try_integrate_special(expr, var)` inside `integrate_core` (for `Expr::Call`, `Expr::Mul`, `Expr::Div`) right after `sin::integrate_elementary` and before falling back to `noun`. Implement the exact upstream rules from `expintegral.lisp`, `gamma.lisp`, `specfn.lisp`, and `bessel.lisp`:

   * **Incomplete Gamma (`gamma.lisp`):**

     * `gamma_incomplete(a, u)` where `a` is free of `var` and `u = c*var + d` (`linear_in_symbolic`):
       `(u * gamma_incomplete(a, u) - gamma_incomplete(a + 1, u)) / c`.

     * Do **not** integrate `z^(v-1)*gamma_incomplete(a, z)` or `z^2*gamma_incomplete(2*a, z^2)` (must remain noun forms per `rtest_integrate_special.mac` pairs #4, #5).

   * **Exponential Integrals `E(v, z)` and `E1(z)` (`expintegral.lisp`):**

     * `expintegral_e(v, u)` (`v` free of `var`, `u = c*var + d`): `-expintegral_e(v + 1, u) / c`.

     * `expintegral_e1(u)` (`u = c*var + d`): `-expintegral_e(2, u) / c`.

   * **Exponential Integral `Ei(z)` (`expintegral.lisp` + `sin.lisp`):**

     * `expintegral_ei(u)` (`u = c*var + d`): `(u * expintegral_ei(u) - exp(u)) / c`.

     * `z * expintegral_ei(a*z)` (`a` free of `var`): `z^2 * expintegral_ei(a*z) / 2 - (a*z - 1) * exp(a*z) / (2 * a^2)`.

     * `expintegral_ei(a*z) / z^2`: `a * gamma_incomplete(-1, -a*z) - expintegral_ei(a*z) / z`.

     * `exp(u) * expintegral_ei(u) / u` (and `exp(a*z) * expintegral_ei(a*z) / z`): `expintegral_ei(u)^2 / 2` (exact u-sub since `d/dz(Ei(u)) = exp(u)/u * u'`).

     * Power argument `expintegral_ei((c*x + d)^r)` for rational `r != 0, 1`:

       * `r = 2`, `u = x`: `x * expintegral_ei(x^2) + sqrt(%pi) * %i * erf(%i * x)`.

       * `r = 1/2`, `u = c*x + d`: `(u * expintegral_ei(sqrt(u)) - (sqrt(u) - 1) * exp(sqrt(u))) / c`.

       * `r = -2`, `u = x`: `x * expintegral_ei(1 / x^2) + %i * gamma_incomplete(-1/2, -1 / x^2) * x / abs(x)`.

       * `r > 0` (e.g. `r = 3`): `(u * expintegral_ei(u^r) - gamma_incomplete(1/r, -u^r)) / c`.

       * `r < 0` (e.g. `r = -1/2, -3/4`): `(u * expintegral_ei(u^r) + gamma_incomplete(1/r, -u^r)) / c`.

   * **Logarithmic Integral `Li(z)` (`expintegral.lisp`):**

     * `expintegral_li(a*z)`: `(a*z * expintegral_li(a*z) - expintegral_ei(2 * ln(a*z))) / a`.

     * `z^p * expintegral_li(z)` (`p` constant rational `!= -1`, covering `z` with `p=1` and `sqrt(z)` with `p=1/2`):
       `z^(p + 1) * expintegral_li(z) / (p + 1) + gamma_incomplete(0, -(p + 2) * ln(z)) / (p + 1)`.

   * **Trig/Hyperbolic Integrals `Si, Ci, Shi, Chi` (`expintegral.lisp`):**

     * `expintegral_si(u)` (`u = c*z+d`): `(u * expintegral_si(u) + cos(u)) / c`; `z * expintegral_si(z)`: `z^2 * expintegral_si(z) / 2 - (sin(z) - z * cos(z)) / 2`.

     * `expintegral_ci(u)`: `(u * expintegral_ci(u) - sin(u)) / c`; `z * expintegral_ci(z)`: `z^2 * expintegral_ci(z) / 2 - (z * sin(z) + cos(z)) / 2`.

     * `expintegral_shi(u)`: `(u * expintegral_shi(u) - cosh(u)) / c`; `z * expintegral_shi(z)`: `z^2 * expintegral_shi(z) / 2 - ((z - 1) * exp(z) - (-z - 1) * exp(-z)) / 4`.

     * `expintegral_chi(u)`: `(u * expintegral_chi(u) - sinh(u)) / c`; `z * expintegral_chi(z)`: `z^2 * expintegral_chi(z) / 2 - ((z - 1) * exp(z) + (-z - 1) * exp(-z)) / 4`.

   * **Lambert W (`specfn.lisp`) + General Derivative-Divides Special-Fn Substitution:**

     * Base antiderivative `F_W(u) = u * (lambert_w(u)^2 - lambert_w(u) + 1) / lambert_w(u)`.

     * Linear `lambert_w(a*x + b)`: `F_W(a*x + b) / a`.

     * Product `h(x) * lambert_w(g(x))`: compute `dg = diff(g, var)`; if `h == k * dg` (via `ratsimp(h / dg)` constant wrt `var`, OR structural match when `h = Expr::Derivative(g, var)` — handles `diff(f(x), x) * lambert_w(f(x))` and `sin(x) * lambert_w(cos(x))` with `k = -1`!), return `k * F_W(g(x))`.

   * **Bessel `bessel_j` (`bessel.lisp`) & Polygamma `psi[n]` (`specfn.lisp`):**

     * `bessel_j(0, u)` (`u = c*x + d`): `u * (bessel_j(0, u) * (2 - %pi * struve_h(1, u)) + %pi * bessel_j(1, u) * struve_h(0, u)) / (2 * c)`.

     * `bessel_j(1, u)` (`u = c*x + d`): `-bessel_j(0, u) / c`.

     * `bessel_j(2, x)`: `(x^3 / 24) * hypergeometric([3/2], [5/2, 3], -x^2 / 4)` (in `eval/builtins.rs` if `hypergeometric` takes list arguments, represent cleanly as `Value::Call` or handle `bessel_j(2, x)` directly in `eval` if `Expr::Call` cannot hold `Value::List`).

     * `psi[0](x)` -> `log_gamma(x)` and `psi[1](x)` -> `psi[0](x)` (in `eval/builtins.rs` `"integrate"`, handle `Value::Call` / `SubscriptedFn("psi", [0 | 1])` applied to `x` cleanly).

   * Add unit tests in `special.rs` verifying `diff(F, x) - f == 0` for every new rule.

### R1.2 Verification Commands

```
cargo test -p sym-core --features full --lib integrate::special
SUITE=rtest_integrate_special.mac cargo test --test golden_parity phase_f06_parity_gates -- --nocapture

```

**Exit Criteria for R1.2:** `rtest_integrate_special.mac` passes `>= 55%` (target `~45–48/53`, `85%+`) with zero regressions on existing integrate tests.

## Micro-Batch R1.3 — Unified Exponential-Power Integrator & `sin.rs` (`rtest_integrate.mac`: `-> >= 70%` Total, `>= 85%` Supported)

### Root Causes Verified in `e88775e`

Empirical breakdown of all **887 pairs** in `References/maxima-5.50.0/tests/rtest_integrate.mac`:

* **406 pairs** are products of 2+ exponential/power factors (`a^(b*z^r+d*z+e) * h^(c*z^r+f*z+g)`, `%e^(...) * (%e^(...))^v`, `(%e^(...))^q * (%e^(...))^u`). Right now `sin.rs:689-706` ONLY combines products when EVERY exponent is strictly linear!

* **54+ pairs** of single `z^(v-1) * a^(d + b*z^r)` are explicitly rejected by a stale guard at `sym-core/src/integrate/sin.rs:277` (`&& (!d.is_zero() ...)`), even though lines 298–315 already compute and multiply `a^d`!

* **600 occurrences** of quadratic exponents `a^(b*z^2 + d*z + e)` and **128 `niceindices` pairs** of `z^n * d^(a*z^2 + b*z + c)` / `z^n * d^(a*z + b*sqrt(z) + c)` (where `n` is a symbolic positive integer under `assume(n > 0)`) are not yet handled by `integrate_z_pow_times_exp_form`.

* **123 `diffcheck(...)` pairs** rely on `diff.rs` (fixed in R1.2) + `radcan` / `factor` simplification of `diff(F, z)` back to the integrand.

### Exact Fixes

1. **Remove Stale `!d.is_zero()` Blocker in `sym-core/src/integrate/sin.rs:276-281`:**
   Delete the `&& (!d.is_zero() || ...)` rejection so `z^(v-1) * a^(d + b*z^r)` and `z^(v-1) * %e^(b + a*z^r)` flow directly into the `gamma_incomplete((m+1)/r, -k*z^r)` formula at lines 283–317.

2. **Add Universal Product-of-Exponentials Combiner (`sym-core/src/integrate/sin.rs`):**
   Before trying individual two-factor rules in `try_integrate_product_special` / `try_u_sub`, flatten any `Expr::Mul` tree into factors and partition them into:

   * Constant factors $C$ (free of `var`),

   * Power-of-`var` factors $z^{m_i}$ (summing exponents into a single $m = \sum m_i$),

   * Exponential factors $b_i^{v_i \cdot u_i(z)}$ via `extract_exp_form` (including `1 / exp(...)` and `sqrt(exp(...))`).
     Whenever there are `>= 2` exponential factors and **zero** unmatched non-constant factors, combine them into a single canonical base-$e$ exponential:
     

     $$
     U(z) = \sum_i v_i \cdot \ln(b_i) \cdot u_i(z) \qquad (\text{with } \ln(e) = 1)
     $$

     
     Then dispatch `(m, Expr::E, U(z), Expr::int(1))` to the unified `integrate_exp_special` below! This single algebraic normalization collapses **406 product-of-exponential pairs** onto the exact same solver as single exponentials.

3. **Port Maxima `sin.lisp` `integrate-exp-special` Types 1–6 in `sym-core/src/integrate/sin.rs`:**
   Decompose the combined exponent $U(z)$ with respect to `var` into its canonical polynomial/fractional-power form:

   * **Type 1 (`c * z^r + d`):** Already implemented via `gamma_incomplete((m+1)/r, -k*z^r)`. Also handle `(z^r)^p` -> `z^(r*p)` in `extract_power_exponent` (`rtest_integrate.mac` pairs #12, #20, lines 1252–1310).

   * **Type 2 (`a * z^2 + b * z + c`, with `m = 0` or `m = n` positive integer):**

     * Complete the square: $a z^2 + b z + c = a(z + \frac{b}{2a})^2 + (c - \frac{b^2}{4a})$.

     * For `m = 0` (`\int e^{a z^2 + b z + c}\,dz`):

       * When `erf_representation == erfi` (or default Maxima form):
         

         $$
         \frac{\sqrt{\pi}\, e^{c - b^2/(4a)}\, \operatorname{erfi}\!\left(\frac{2 a z + b}{2\sqrt{a}}\right)}{2\sqrt{a}}
         $$

         
         or equivalently $-\frac{\sqrt{\pi}\, e^{c - b^2/(4a)}\, \operatorname{erf}\!\left(\frac{2 a z + b}{2\sqrt{-a}}\right)}{2\sqrt{-a}}$ (verify equivalence numerically and via `diffcheck`).

     * For `m = n` where `n` is a symbolic positive integer (`assumptions` proves `n > 0` and `declare(n, integer)`):
       Emit the exact Maxima `sin.lisp` finite binomial sum (`Expr::Sum` over `i` from `0` to `n`):
       

       $$
       -a^{-n-1} e^{c - b^2/(4a)} \sum_{i=0}^{n} \binom{n}{i} b^{n-i} (-1)^{i-n} 2^{i-n-1} (2 a z + b)^{i+1} \left(-\frac{(2 a z + b)^2}{4a}\right)^{-\frac{i+1}{2}} \Gamma\!\left(\frac{i+1}{2}, -\frac{(2 a z + b)^2}{4a}\right)
       $$

       
       *(Verify against `References/maxima-5.50.0/src/sin.lisp` `integrate-exp-special` Type 5 and `rtest_integrate.mac:916-1080`!)*

   * **Type 3 (`a * z + b * sqrt(z) + c`, with `m = 0` or `m = n`):**
     Substitute $t = \sqrt{z}$ ($z = t^2, dz = 2t\,dt$) so $\int z^m e^{a z + b \sqrt{z} + c}\,dz = 2 \int t^{2m+1} e^{a t^2 + b t + c}\,dt$, reducing directly to Type 2!

   * **Type 4 (`z^m * exp(a*z^r + b*z + c)` where `r` is symbolic):**
     When `r` is non-numeric and `b != 0`, return `None` (unevaluated noun form, matching Maxima's `NOUN` expectations in `rtest_integrate.mac`).

   * **Type 5 (Algebraic & Rational Functions of `exp(c*z)` — `rtest_integrate.mac:2389-3060`):**

     * `(a + b * c^(d*z))^p * c^(d*z)` -> u-sub `u = a + b * c^(d*z)` (`(a + b*c^(d*z))^(p+1) / (b * d * ln(c) * (p+1))`).

     * `1 / (a + b * %e^(c*z))^n` for small positive integers `n` (via `u = %e^(c*z)` -> rational function `1 / (c * u * (a + b*u)^n)` dispatched to `hermite::integrate_rational`!).

     * `%e^(e*z) / (a * %e^(2*d*z) + b * %e^(d*z) + c)` when `e = k * d` -> substitute `u = %e^(d*z)` and dispatch to `hermite::integrate_rational`!

4. **Honor `erf_representation` Option Flag in `eval/env.rs` and `eval/builtins.rs`:**
   `rtest_integrate.mac` uses `integrate(...), erf_representation:erfi, trigsign:true;` in multiple pairs (e.g. Pair #9). Store `erf_representation` in `Env` (default `None`) so `ev(..., erf_representation: erfi)` does not error or drop the flag.

### R1.3 Verification Commands

```
SUITE=rtest_integrate.mac cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test integrate_elementary --test integrate_risch --all-features

```

**Exit Criteria for R1.3:** `rtest_integrate.mac` achieves Total `>= 70%` (`>= 621/887`) AND Supported `>= 85%`, with zero regressions on `integrate_elementary` and `integrate_risch`.

## Micro-Batch R1.4 — Complete `irinte.rs`, `contour.rs` & Quadratic `lrt.rs` (`rtestint.mac`: `-> >= 65%`) + `G-F06` Closure

### Root Causes Verified in `e88775e`

Empirical breakdown of all **360 pairs** in `References/maxima-5.50.0/tests/rtestint.mac`:

* **53 pairs** of irrational algebraic integrals (`irinte`: `1/x/sqrt(R)`, `1/sqrt(R^(2p+1))`, `x^m/sqrt(R)` with `R = c*x^2 + b*x + a` under `assume(4*a*c - b^2 > 0, c > 0, a > 0, b > 0, R > 0)`).

* **31 pairs** of `defint` `[0, inf]` with exponentials (`1/(exp(a*x)*(b/exp(a*x)+c))`, `x^m * exp(-a*x^p)`).

* **23 pairs** of `defint` `[x, inf]` tail integrals (`exp(-t)` -> `exp(-x)`, `t^m * exp(-a*t)` -> `gamma_incomplete(...)`).

* **16 pairs** of `defint` `[0, inf]` Fresnel/Mellin trig integrals (`cos(a*x^p)`, `sin(a*x^p)`).

* **13 pairs** of `defint` `[0, 1]` logarithmic integrals (`(-log(x))^k` -> `gamma(k+1)` / `k*gamma(k)`).

* **18 pairs** of `defint` `[0, inf]` / `[minf, inf]` rational functions with symbolic numerators (e.g. `(x^2 + a1*x + b1)/(x^4 + 10*x^2 + 9)`).

* **23+ pairs** of `defint` trig integrals on `[0, 2*%pi]`, `[0, %pi/2]`, `[-%pi/2, %pi/2]`, `[0, 1]` (`cos(x)^p * sin(x)^q` -> `beta(...)`, `sin(2*%pi*x)` -> `0`).

### Exact Fixes

1. **Upgrade `sym-core/src/integrate/irinte.rs` with Assumptions, Full `den1den1` & Higher-Power `1/R^((2p+1)/2)`:**

   * Thread `assumptions: Option<&Assumptions>` into `try_irinte(expr, var, assumptions)`.

   * In `int_inv_sqrt_quad(q, var, assumptions)`:

     * Check discriminant `del = 4*a*c - b^2` (note `rtestint.mac` uses `R = c*x^2 + b*x + a`!).

     * If `del == 0` (repeated root `c*(x + b/(2c))^2`): return `((2*c*x + b) * ln(abs(2*c*x + b) / (2*c))) / (sqrt(c) * abs(2*c*x + b))` (matches `rtestint.mac:53-54`!).

     * If `assumptions` proves `c > 0` and `4*a*c - b^2 > 0` (or numeric `a > 0, del > 0`): return `asinh((2*c*x + b) / sqrt(4*a*c - b^2)) / sqrt(c)` (matches `rtestint.mac:65-66`!).

     * If `c < 0` and `4*a*c - b^2 < 0`: return `-asin((2*c*x + b) / sqrt(b^2 - 4*a*c)) / sqrt(-c)`.

   * Extend `try_over_quad_3_2` to general `try_over_quad_odd_half_pow` for `1 / (c*x^2 + b*x + a)^((2*p + 1)/2)` for any integer `p >= 1` (`p = 1 -> 3/2`, `p = 2 -> 5/2`, `p = 3 -> 7/2`) via G&R 2.263 eq. 3 reduction:
     

     $$
     I_p = \frac{2(2cx + b)}{(2p - 1)\Delta R^{(2p-1)/2}} + \frac{8c(p - 1)}{(2p - 1)\Delta} I_{p-1}, \qquad \Delta = 4ac - b^2
     $$

     
     and repeated-root case `del == 0`: `-2 * sqrt(c) / ((2*c*x + b) * abs(2*c*x + b))` for `p = 1`.

   * Extend `try_inv_x_sqrt_quad` (`den1den1`) to handle `b != 0` (`1 / (x * sqrt(c*x^2 + b*x + a))`, `rtestint.mac:25-41`):

     * `a < 0, b = 0, c > 0`: `-asin(sqrt(-a) / (sqrt(c) * abs(x))) / sqrt(-a)` (for `x^2 - 1`: `-asin(1/abs(x))`).

     * `a > 0, b = 0, c > 0`: `-asinh(sqrt(a) / (sqrt(c) * abs(x))) / sqrt(a)` (for `x^2 + 1`: `-asinh(1/abs(x))`).

     * `a < 0, b != 0, del < 0`: `asin((b*x + 2*a) / (abs(x) * sqrt(b^2 - 4*a*c))) / sqrt(-a)` (for `-6 + 5x - x^2`: `asin(5*x/abs(x) - 12/abs(x))/sqrt(6)`!).

     * `a < 0, b != 0, del > 0`: `-%i * asinh((b*x + 2*a) / (sqrt(4*a*c - b^2) * abs(x))) / sqrt(-a)` (for `-x^2 + x - 1`: `-%i * asinh(x/(sqrt(3)*abs(x)) - 2/(sqrt(3)*abs(x)))`!).

2. **Expand `sym-core/src/integrate/contour.rs` & `defint.rs` for `rtestint.mac` Definite Families:**

   * **Symbolic-Parameter Numerators in `try_rational_uhp_residue` (`contour.rs:493-625`):**
     Allow numerator polynomials with symbolic parameters free of `var` (e.g. `x^2 + a1*x + b1` over `x^4 + 10*x^2 + 9`) by splitting into `sum_k coeff_k(params) * ∫ x^k / Q(x) dx`!

     * On `(-inf, inf)`: odd powers `x^(2j+1)` integrate to `0` by symmetry when `Q(x)` is even; even powers use the exact UHP residue sum.

     * On `[0, inf)`: even powers are `1/2 * ∫_{-inf}^{inf}`, and odd powers `x^(2j+1) / Q(x^2)` substitute `u = x^2` (`du = 2x dx`) -> `(1/2) * ∫_0^inf u^j / Q(u) du` (elementary rational integral via `hermite`/`lrt` + FTC!). This single upgrade solves all 18 `[0, inf]`/`[minf, inf]` rational pairs in `rtestint.mac`!

   * **Beta / Trig Power Integrals on `[0, %pi/2]` and `[-%pi/2, %pi/2]` (`contour.rs`):**

     * `∫_0^(%pi/2) cos(x)^p * sin(x)^q dx = beta((p+1)/2, (q+1)/2) / 2` (for `p > -1, q > -1`).

     * `∫_{-%pi/2}^{%pi/2} cos(x)^p * sin(x)^q dx`: `0` if `q` is an odd integer; `beta((p+1)/2, (q+1)/2)` if `q` is even.

   * **Logarithmic `[0, 1]` and `[1, inf]` Gamma Integrals (`contour.rs`):**

     * `∫_0^1 (-ln(x))^k dx = gamma(k + 1)` (or `k * gamma(k)`), and `∫_0^1 x^m * (-ln(x))^k dx = gamma(k + 1) / (m + 1)^(k + 1)` (substituting `t = -(m+1)*ln(x)`).

     * `∫_1^inf ln(x)^k / x^m dx = gamma(k + 1) / (m - 1)^(k + 1)` for `m > 1, k > -1`.

   * **Mellin / Fresnel `[0, inf]` Trig Integrals (`contour.rs`):**

     * `∫_0^inf cos(a * x^p) dx = gamma(1/p) * cos(%pi / (2*p)) / (p * a^(1/p))` (`a > 0, p > 1`).

     * `∫_0^inf sin(a * x^p) dx = gamma(1/p) * sin(%pi / (2*p)) / (p * a^(1/p))` (`a > 0, p > 1`).

   * **Exponential-Change-of-Variable on `[0, inf]` (`contour.rs`):**

     * For rational functions of `exp(a*x)` on `[0, inf]` (e.g. `1/(exp(x/3)*(5/exp(x/3)+7))`), substitute `u = exp(-a*x)` (`x in [0, inf] -> u in [0, 1]`, `dx = -du / (a*u)`) and evaluate via `defint` on `[0, 1]`!

   * **Symbolic-Endpoint Improper Integrals (`[x, inf]`):**

     * Ensure `defint_impl` applies FTC cleanly when `a` is a symbolic expression (like `x`) and `b = inf`, using `limit_dir_with_assumptions(&f, var, &Expr::var("inf"), LimitDir::Both, assumptions)` and direct substitution `f.subst(var, a)` at the finite symbolic lower bound `a` (when `limit_dir` returns `None` for a symbolic point `a` where `f` is continuous, fall back to `subst(f, var, a)`!).

3. **Complete Irreducible-Quadratic Factor Handling in `sym-core/src/integrate/lrt.rs:210-254`:**

   * In `rothstein_trager`, when `t_factors` contains an irreducible quadratic factor `c2 * t^2 + c1 * t + c0` with negative discriminant `D = 4*c2*c0 - c1^2 > 0` (complex conjugate roots `alpha ± i*beta` where `alpha = -c1/(2*c2)`, `beta = sqrt(D)/(2*c2)`):

     * Compute `gcd(den(x), num(x) - (alpha + i*beta)*den'(x)) = u(x) + i*v(x)` using polynomial Euclidean GCD over `Q[i][x]` (representing elements as pairs `(re_poly, im_poly)`).

     * Emit the exact real Lazard-Rioboo-Trager antiderivative:
       

       $$
       \alpha \ln(u(x)^2 + v(x)^2) + 2\beta \arctan\!\left(\frac{u(x)}{v(x)}\right)
       $$

     * Add a unit test in `lrt.rs` verifying `∫ 1 / (x^4 + 1) dx` differentiates back to `1 / (x^4 + 1)` via `ratsimp`.

4. **Final `G-F06` Closure, Scoreboard Regeneration & `AGENTS.md` Update:**

   * Add `"rtestint.mac"` and `"rtest_integrate_special.mac"` to the suite list in `golden_upstream_mac_parity_scoreboard` (`tests/integration/golden_parity.rs`).

   * Run all verification gates below, regenerate `docs/audits/PARITY_SCOREBOARD.md`, and ONLY after all 3 `G-F06` suites + `G-F03`/`G-F04`/`G-F05` + clippy + feature-isolation pass, update `AGENTS.md` Section 1 to mark `G-F06` closed and advance to `F07`.

### R1.4 & Final `G-F06` Closure Verification Commands

```
# 1. All 3 F06 parity gates (full run, no SUITE filter)
cargo test --test golden_parity phase_f06_parity_gates -- --nocapture

# 2. Integration & proptest soundness (zero regressions)
cargo test -p sym-core --features full --lib integrate
cargo test --test integrate_elementary --test integrate_risch --test integrate_defint --all-features
cargo test --test integrate_correctness --all-features

# 3. Prior phase non-regression & scoreboard regeneration
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# 4. Formatting, strict clippy & feature-flag isolation (zero warnings)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check -p sym-core --no-default-features --features integrate
cargo check -p maxima-rs --no-default-features --features integrate

```

**Gate `G-F06` Closure Checklist:**

* \[ \] `rtest_integrate.mac`: Total `>= 70.0%` AND Supported `>= 85.0%`

* \[ \] `rtestint.mac`: Total `>= 65.0%`

* \[ \] `rtest_integrate_special.mac`: Total `>= 55.0%`

* \[ \] 100% of passing indefinite integrals verified via `diff(F, x) - f == 0`; `proptest/integrate_correctness` green

* \[ \] `G-F03`, `G-F04`, `G-F05` green with zero regressions

* \[ \] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, and `--no-default-features --features integrate` pass with **0 warnings**

* \[ \] `docs/audits/PARITY_SCOREBOARD.md` regenerated and committed