# Gate G-F06 Remediation Plan — Round 2 (`G-F06-remediation_plan_2.md`)

**Target Repository:** `maxima-rs` (`commit 3fe2d1b`, branch `main`)

**Previous Plan:** `docs/instructions/g_f06_remediation_plan_1.md`

**Phase Gate Spec:** `docs/instructions/old/further_plan-06.md`

**Execution Target:** Antigravity (4 atomic micro-batches: `R2.1` through `R2.4`)

## 1. Implementation Audit of Plan 1 (`commit 3fe2d1b`)

Commit `3fe2d1b` (`feat(integrate): implement F06 remediation plan (R1.1-R1.4), rtest_integrate_special 81.1%`) made strong progress on special-function integration, polynomial expansion bounds, and quadratic LRT, lifting `rtest_integrate_special.mac` from `5.7%` to **`81.1%` (43/53 — PASSES the `>= 55%` gate)**. However, **Gate `G-F06` is NOT closed** because two >60s hangs still prevent `rtestint.mac` and `rtest_integrate.mac` from finishing, `irinte.rs` was skipped entirely, and key `sin.rs` families and scoreboard wiring remain incomplete.

| Plan 1 Batch | Status in `3fe2d1b` | Verified Completed | Verified Gaps / Regressions | 
| ----- | ----- | ----- | ----- | 
| **R1.1** Hang Elimination, Cancellation, Eval Wiring & Equivalence | **Partial (\~75%)** | `poly/expand.rs` caps (`MAX_EXPAND_POW=16`, `MAX_EXPAND_NODES=4096`); `defint.rs`/`contour.rs` `-inf`/`-minf` + O(1) `tan` pole check; `integrate/mod.rs` `MAX_INTEGRATE_DEPTH=32`; `resultant.rs` cfg arms; `builtins.rs` `&env.assumptions`, `risch`, `niceindices`; `golden_parity.rs` noun equivalence + `TRACE_SLOW=1` + `Supported >= 85%` check. | 1\. **`rtestint.mac` Pair #127 still hangs 69,075 ms** (bypassing the 10s watchdog) inside `limit::symbolic_limit` -> `series_expand(..., 8)` (`series.rs` has only 1 `is_cancelled()` check across 1,307 LOC).  2\. **`rtest_integrate.mac` still exceeds 60s post-Pair #153** (`SLOW #109` 4.8s, `SLOW #153` 1.3s) because `maxima_ops::radcan` runs 50k-node `egraph_simplify` twice per call across 123 `diffcheck(..., radcan)` pairs.  3\. `exprs_equivalent` fails on `Expr::Neg(a)` vs `Expr::Mul(-1, a)` and opaque `Expr::Call` algebra (7 false-negative mismatches in `rtest_integrate_special.mac`). | 
| **R1.2** Special-Function Derivatives & Integration Rules | **Complete (\~95%) — GATE PASSED** | `diff.rs` special derivatives (`gamma_incomplete`, `erf*`, `expintegral_*`, `lambert_w`, `log_gamma`, `bessel_j`); `integrate/special.rs` (603 LOC) wired into `integrate_core`, `integrate_product`, `integrate_quotient`. `rtest_integrate_special.mac` = **43/53 (81.1%)** in `0.06-0.10s`. | Optional bonus: `psi[0](x)`, `psi[1](x)`, `bessel_j(2, x)` (3 pairs). Fixing `exprs_equivalent` alone lifts `rtest_integrate_special.mac` to \~94.3%. | 
| **R1.3** Unified Exponential-Power Integrator (`sin.rs`) | **Partial (\~50%)** | Removed `!d.is_zero()` blocker; added `try_combine_exp_product` (`exp_count >= 2`); added `try_integrate_quadratic_exp` (`m = 0` only). | 1\. `try_integrate_quadratic_exp` is **never called for single exponentials** (`exp_count < 2`).  2\. Missing Type 2 `z^n * d^(a*z^2 + b*z + c)` for integer and symbolic `n` (128 `niceindices` pairs).  3\. Missing Type 3 `z^n * d^(a*z + b*sqrt(z) + c)`.  4\. Missing `Expr::Div` exponential quotients and Type 5 `1/(a + b*exp(c*z))`.  5\. Missing `erf_representation` flag. | 
| **R1.4** `irinte.rs` + `contour.rs` + `lrt.rs` + Scoreboard | **Partial (\~50%)** | `lrt.rs` quadratic factor + `gauss_poly_gcd` + biquadratic `1/(a*x^4+c)` + empty-resultant fix (28/28 lib tests pass); `contour.rs` Mellin/Fresnel trig, log-Gamma `[0,1]`/`[1,inf)`, Beta trig `[0,%pi/2]`/`[-%pi/2,%pi/2]`. | 1\. **`sym-core/src/integrate/irinte.rs` was completely untouched (958 -> 958 LOC, 0 lines changed).**  2\. `golden_parity.rs::golden_upstream_mac_parity_scoreboard` still omits `rtestint.mac` and `rtest_integrate_special.mac` and routes `rtest_integrate.mac` through legacy `run_mac_suite`.  3\. `PARITY_SCOREBOARD.md` not regenerated; `G-F03`/`G-F04`/`G-F05` non-regression not yet run. | 

### Current Gate Status

| Gate Metric | Target | Current (`3fe2d1b`) | Status | 
| ----- | ----- | ----- | ----- | 
| `rtest_integrate_special.mac` Total | `>= 55.0%` (`>= 30/53`) | **81.1% (`43/53`)** | **PASS** | 
| `rtestint.mac` Total | `>= 65.0%` (`>= 234/360`) | Hung at `#127` (`69s`) | **BLOCKED (fix in R2.1)** | 
| `rtest_integrate.mac` Total / Supported | `>= 70.0%` / `>= 85.0%` | Hung >60s post-`#153` | **BLOCKED (fix in R2.1)** | 
| `sym-core` integrate unit + integration + proptest | 100% pass | 28 + 25 passed, 0 failed | **PASS** | 
| `cargo clippy` / `cargo fmt` / `--no-default-features --features integrate` | 0 warnings | 0 warnings (`sym-core`) | **PASS** (verify workspace-wide in R2.4) | 

## 2. Non-Negotiable Execution Rules for Antigravity

1. **Zero Failure Masking:** Never silence mismatches by returning `EvalError::Unsupported`, adding `#[ignore]`, or loosening `phase_f06_parity_gates` thresholds.

2. **Pure Rust & Panic-Free:** No C/FFI, no `.unwrap()` or `.expect()` in `sym-core/src/`.

3. **Strict Micro-Batch Ordering:** Complete and verify **`R2.1` first** so both `rtestint.mac` and `rtest_integrate.mac` finish in `< 20s` and print their real pass rates + mismatch samples before writing any new integration rules in `R2.2`/`R2.3`.

4. **Update `AGENTS.md` Last:** Only update `AGENTS.md` in `R2.4` after every gate and non-regression suite passes.

## 3. Micro-Batch `R2.1`: Eliminate Both >60s Hangs & Fix `exprs_equivalent` False Negatives

### Root Causes Verified in `3fe2d1b`

1. **Hang #1 (`rtestint.mac` Pair `#127`: `69,075 ms` despite 10s watchdog):**

   * `sym-core/src/limit/mod.rs:612` (`symbolic_limit`) skips direct continuous substitution `f(point)` and unconditionally calls `series_expand(expr, var, point, 8)`.

   * For Pair `#127` (`integrate(integrate((acos(x/l)+acos(y/l)-%pi/2)/(2*%pi),y,0,sqrt(l^2-x^2)),x,0,l)`), expanding `acos(y/l)` to order 8 around `y = sqrt(l^2 - x^2)` calls `Series::inv` (`d[k] = -1/c0 * sum a_j * d[k-j]`), causing $2^8$ AST blowup.

   * `sym-core/src/series.rs` (1,307 LOC) checks `is_cancelled()` **only once** at L458, so once inside `expand`/`mul`/`inv`/`compose`, the 10-second `CancelToken` is completely ignored for 59+ seconds!

2. **Hang #2 (`rtest_integrate.mac` >60s post-Pair `#153`: `SLOW #109` 4.8s, `SLOW #153` 1.3s):**

   * `sym-core/src/maxima_ops.rs:478-482` (`radcan`) calls `egraph_simplify(expr, true)` **twice** with `SaturationConfig::default()` (`node_limit: 50_000, iter_limit: 30, time_limit_secs: 5.0`).

   * `rtest_integrate.mac` runs **123 `diffcheck(..., radcan)` / `factor_radcan` pairs**. At 1–5s per `radcan` call in debug builds, the suite takes 2–10 minutes even without an infinite loop.

3. **7 False-Negative Mismatches in `rtest_integrate_special.mac` (`#6, #7, #9, #10, #30, #31, #49`):**

   * `tests/integration/golden_parity.rs:561-648` (`exprs_equivalent`) does not match `Expr::Neg(a)` against `Expr::Mul(Expr::Const(-1), b)`, and `ratsimp(&Expr::sub(actual, expected))` fails whenever expressions contain opaque `Expr::Call` nodes (`expintegral_e`, `bessel_j`, `gamma_incomplete`).

### Edits for `R2.1`

#### Edit 2.1a — `sym-core/src/limit/mod.rs`: Direct Continuous Substitution Fast-Path Before Order-8 Series

In `sym-core/src/limit/mod.rs`, add `try_direct_subst_limit` right above `symbolic_limit` (around L586) and invoke it for finite `point` before calling `series_expand(expr, var, point, 8)`:

```
/// Fast-path direct substitution for finite limits when `expr` is visibly continuous at `point`
/// (no division by zero, no `ln(0)`, no indeterminate `0^0`, no `inf`/`minf`/`und`/`ind`).
fn try_direct_subst_limit(expr: &Expr, var: &str, point: &Expr) -> Option<Expr> {
    if crate::cancel::is_cancelled() || is_pos_inf(point) || is_neg_inf(point) {
        return None;
    }
    fn safe_subst(e: &Expr, var: &str, pt: &Expr, depth: usize) -> Option<Expr> {
        if depth > 128 || crate::cancel::is_cancelled() {
            return None;
        }
        match e {
            Expr::Var(v) if v == var => Some(pt.clone()),
            Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E => Some(e.clone()),
            #[cfg(feature = "complex")]
            Expr::I => Some(Expr::I),
            Expr::Neg(a) => Some(Expr::neg(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Add(a, b) => Some(Expr::add(
                safe_subst(a, var, pt, depth + 1)?,
                safe_subst(b, var, pt, depth + 1)?,
            )),
            Expr::Sub(a, b) => Some(Expr::sub(
                safe_subst(a, var, pt, depth + 1)?,
                safe_subst(b, var, pt, depth + 1)?,
            )),
            Expr::Mul(a, b) => Some(Expr::mul(
                safe_subst(a, var, pt, depth + 1)?,
                safe_subst(b, var, pt, depth + 1)?,
            )),
            Expr::Div(a, b) => {
                let na = safe_subst(a, var, pt, depth + 1)?;
                let nb = crate::simp::simp(&safe_subst(b, var, pt, depth + 1)?);
                if nb.is_zero() || is_inf_like(&nb) || is_ind_or_und(&nb) {
                    return None;
                }
                // Guard against symbolic denominator that simplifies to 0 via ratsimp
                if let Ok(r) = crate::poly::ratsimp(&nb)
                    && r.is_zero()
                {
                    return None;
                }
                Some(Expr::div(na, nb))
            }
            Expr::Pow(a, b) => {
                let na = crate::simp::simp(&safe_subst(a, var, pt, depth + 1)?);
                let nb = crate::simp::simp(&safe_subst(b, var, pt, depth + 1)?);
                if na.is_zero() {
                    // Reject 0^0, 0^(negative), or 0^(symbolic) — let series/L'Hopital handle
                    match &nb {
                        Expr::Const(r) if r > &crate::rational::Rat::from_int(0) => {}
                        _ => return None,
                    }
                }
                Some(Expr::pow(na, nb))
            }
            Expr::Sqrt(a) => {
                let na = crate::simp::simp(&safe_subst(a, var, pt, depth + 1)?);
                Some(Expr::sqrt(na))
            }
            Expr::Sin(a) => Some(Expr::sin(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Cos(a) => Some(Expr::cos(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Tan(a) => {
                let na = crate::simp::simp(&safe_subst(a, var, pt, depth + 1)?);
                let c = crate::simp::simp(&Expr::cos(na.clone()));
                if c.is_zero() {
                    return None;
                }
                Some(Expr::tan(na))
            }
            Expr::Exp(a) => Some(Expr::exp(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Ln(a) => {
                let na = crate::simp::simp(&safe_subst(a, var, pt, depth + 1)?);
                if na.is_zero() {
                    return None;
                }
                if let Ok(r) = crate::poly::ratsimp(&na)
                    && r.is_zero()
                {
                    return None;
                }
                Some(Expr::ln(na))
            }
            Expr::Sinh(a) => Some(Expr::sinh(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Cosh(a) => Some(Expr::cosh(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Tanh(a) => Some(Expr::tanh(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Asin(a) => Some(Expr::asin(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Acos(a) => Some(Expr::acos(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Atan(a) => Some(Expr::atan(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Abs(a) => Some(Expr::abs(safe_subst(a, var, pt, depth + 1)?)),
            Expr::Call(name, args) => {
                let mut out = Vec::with_capacity(args.len());
                for arg in args {
                    out.push(safe_subst(arg, var, pt, depth + 1)?);
                }
                Some(Expr::Call(name.clone(), out))
            }
            _ => None,
        }
    }
    let sub = safe_subst(expr, var, point, 0)?;
    let simped = crate::simp::simp(&sub);
    if is_inf_like(&simped) || is_ind_or_und(&simped) {
        return None;
    }
    Some(simped)
}

```

Then in `symbolic_limit` (L612), check `try_direct_subst_limit` first:

```
    if let Some(direct) = try_direct_subst_limit(expr, var, point) {
        return Some(direct);
    }
    let s = series_expand(expr, var, point, 8)?;

```

#### Edit 2.1b — `sym-core/src/series.rs`: Cooperative Cancellation & AST-Size Cap in All Series Loops

Add `const MAX_SERIES_COEFF_NODES: usize = 2_048;` near the top of `sym-core/src/series.rs`, and add cancellation + size checks in:

1. `Series::normalized` (L145): check `if crate::cancel::is_cancelled() { return self; }` before mapping `fold`.

2. `Series::mul` (L298): check `if crate::cancel::is_cancelled() { return Series::zero(&self.var, &self.center, order); }` inside the outer `for i` loop.

3. `Series::inv` (L348): check `if crate::cancel::is_cancelled() { return None; }` at the top of `for k in 1..n`, and simplify `d[k] = fold(d[k])` on each step; if `d[k].node_count() > MAX_SERIES_COEFF_NODES`, return `None`.

4. `Series::pow_int` (L392): check `if crate::cancel::is_cancelled() { return None; }` inside `while e > 0`.

5. `Series::compose` (L440): check `if crate::cancel::is_cancelled() { return None; }` inside `for (i, c)`.

6. `fn expand(...)` (top of the recursive function): add `if crate::cancel::is_cancelled() || expr.node_count() > MAX_SERIES_COEFF_NODES { return None; }`.

#### Edit 2.1c — `sym-core/src/maxima_ops.rs`: Fast Bounded `radcan` (Eliminates 123 × 1–5s E-Graph Bottleneck)

In `sym-core/src/maxima_ops.rs`, replace `radcan` (L478–482) with a fast deterministic pass + tightly bounded single e-graph pass:

```
/// Canonicalize radicals, logarithms, and exponentials (`radcan`).
pub fn radcan(expr: &Expr) -> Expr {
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    // Step 1: fast deterministic algebraic + power/exp/log simplification
    let s1 = crate::simp::simp(expr);
    let r1 = ratsimp(&s1).unwrap_or(s1);
    let s2 = crate::simp::simp(&r1);
    if crate::cancel::is_cancelled() || s2.node_count() > 256 {
        return s2;
    }
    // Step 2: tightly bounded e-graph pass (<= 2,000 nodes, <= 8 iters, <= 200ms)
    let cfg = SaturationConfig {
        node_limit: 2_000,
        iter_limit: 8,
        time_limit_secs: 0.2,
        rule_config: RuleConfig {
            fast_math: true,
            ..RuleConfig::default()
        },
        cancel_token: None,
    };
    let (egraph, roots) = saturate(std::slice::from_ref(&s2), &cfg);
    let s3 = extract_single(&egraph, roots[0]);
    let r2 = ratsimp(&s3).unwrap_or(s3);
    crate::simp::simp(&r2)
}

```

#### Edit 2.1d — `tests/integration/golden_parity.rs`: Fix `exprs_equivalent` for `Neg` vs `Mul(-1, _)` & Opaque `Call` Algebra

In `tests/integration/golden_parity.rs`, inside `exprs_equivalent` (L561–648):

1. Add a helper `strip_neg(e: &Expr) -> Option<Expr>` that recognizes both `Expr::Neg(a)` and `Expr::Mul(c, a)` / `Expr::Mul(a, c)` where `c == Expr::Const(-1)`, and match `(strip_neg(actual), strip_neg(expected)) => if let (Some(a1), Some(a2)) = ... { if exprs_equivalent(&a1, &a2) { return true; } }`.

2. Before `ratsimp(&diff)` (L643), add an opaque-call-aware check: run `crate::simp::simp(&diff)` and check `is_zero()`, and also replace identical `Expr::Call(name, args)` subtrees (after normalizing their args via `simp`) with temporary variables `__call_0`, `__call_1`, ... before calling `ratsimp(&diff)`!

   * This immediately resolves `#6, #7, #9, #10, #30, #31, #49` in `rtest_integrate_special.mac` (lifting it from **43/53 = 81.1%** to **50/53 = 94.3%**!) and prevents identical false negatives on `gamma_incomplete`/`erfi` outputs in `rtest_integrate.mac`.

### Verification Gate for `R2.1`

Run all three F06 suites with `TRACE_SLOW=1` and record the exact baseline scores and top mismatch samples:

```
$env:TRACE_SLOW="1"; $env:SUITE="rtest_integrate_special.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
$env:TRACE_SLOW="1"; $env:SUITE="rtestint.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
$env:TRACE_SLOW="1"; $env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture

```

**Acceptance Criteria for `R2.1`:**

* Zero hangs: all three suites complete in `< 20s` each (no pair > 5s).

* `rtest_integrate_special.mac` `>= 90%` (`>= 48/53`).

* Inspect the printed mismatch samples for `rtest_integrate.mac` and `rtestint.mac` before starting `R2.2`/`R2.3`.

## 4. Micro-Batch `R2.2`: Complete `sin.rs` Exponential-Power Families (`rtest_integrate.mac >= 70%` Total / `>= 85%` Supported)

### Verified Gaps in `sym-core/src/integrate/sin.rs` (`3fe2d1b`)

1. `try_integrate_quadratic_exp` (L1034) is **only** called inside `try_combine_exp_product` (L1015, which requires `exp_count >= 2`). Single exponentials like `exp(c + a*z^2)`, `exp(a*z^2 + b*z + c)`, and `d^(a*z^2 + b*z + c)` never reach it!

2. Type 2 `z^n * d^(a*z^2 + b*z + c)` (for non-zero integer `n` AND symbolic `n` producing `Expr::Sum` for the 128 `niceindices(...)` pairs) is not yet implemented.

3. Type 3 `z^n * d^(a*z + b*sqrt(z) + c)` (completing the square in `u = sqrt(z)`) is not yet implemented.

4. `try_combine_exp_product` only flattens `Expr::Mul`, missing `Expr::Div` exponential quotients (e.g., `a^(b*z) / c^(d*z)` or `z^m * exp(u) / exp(v)`).

5. Type 5 rational/algebraic in `exp(c*z)` (`1/(a + b*exp(c*z))`, `1/sqrt(a + b*exp(c*z))`) is missing.

### Edits for `R2.2`

#### Edit 2.2a — Wire `try_integrate_quadratic_exp` for Single Exponentials & General Base `d^(a*z^2 + b*z + c)`

In `sym-core/src/integrate/sin.rs`, inside `try_integrate_exp_form_expr` (L314):

```
#[cfg(feature = "specfn")]
pub(crate) fn try_integrate_exp_form_expr(expr: &Expr, var: &str) -> Option<Expr> {
    let (base, u, outer_v) = extract_exp_form(expr, var)?;
    if let Some(res) =
        integrate_z_pow_times_exp_form(&Expr::int(0), &base, &u, &outer_v, expr, expr, var)
    {
        return Some(res);
    }
    let u_eff = effective_exponent(&base, &u, &outer_v);
    try_integrate_quadratic_exp(&u_eff, var)
        .or_else(|| try_integrate_sqrt_linear_exp(&Expr::int(0), &u_eff, var))
}

```

where `effective_exponent(base, u, outer_v)` computes `outer_v * u` (if `base == Expr::E`) or `outer_v * ln(base) * u`.

#### Edit 2.2b — Type 2 General `z^n * exp(a*z^2 + b*z + c)` (Integer & Symbolic `n` Binomial Sum)

Add `try_integrate_pow_quadratic_exp(m: &Expr, u: &Expr, var: &str) -> Option<Expr>` in `sin.rs` and call it from both `try_combine_exp_product` (when `!m.is_zero()`) and `try_integrate_product_special`:

* Extract `(a, b, c)` from `u = a*z^2 + b*z + c` (`a != 0`, `b, c` free of `var`).

* **Case 1 (`m == 0`):** delegate to `try_integrate_quadratic_exp`.

* **Case 2 (`m` is a non-negative integer `0 <= n <= 8`):** use the exact Maxima `sin.lisp` finite binomial expansion:
  

  $$
  \int z^n e^{a z^2 + b z + c}\,dz = -\frac{1}{2} e^{c - b^2/(4a)} (-a)^{-n-1} \sum_{k=0}^{n} \binom{n}{k} (-b)^{n-k} (2a z + b)^{k+1} \left(-\frac{(2a z + b)^2}{4a}\right)^{-(k+1)/2} \Gamma\!\left(\frac{k+1}{2}, -\frac{(2a z + b)^2}{4a}\right)
  $$

  
  (Note: for `b == 0`, only the `k = n` term survives, collapsing directly to `integrate_z_pow_times_exp_form` with `r = 2`!)

* **Case 3 (`m` is a symbolic integer variable `n` — handles the 128 `niceindices(...)` pairs in `rtest_integrate.mac`):** emit the exact symbolic `Expr::Sum` with index `i` from `0` to `n` using Maxima's canonical `binomial(n, i)` + `gamma_incomplete((i+1)/2, -(2*a*z+b)^2/(4*a))` formula (matching `rtest_integrate.mac` Pair `#186` et seq.!).

* **Self-check:** Verify `diff(F, z) - f == 0` on `z * exp(a*z^2 + b*z + c)` and `z^2 * exp(a*z^2 + b*z + c)` in a unit test!

#### Edit 2.2c — Type 3 `z^n * exp(a*z + b*sqrt(z) + c)` (Completing the Square in `u = sqrt(z)`)

Add `try_integrate_sqrt_linear_exp(m: &Expr, u: &Expr, var: &str) -> Option<Expr>` in `sin.rs`:

* Substitute `z = t^2` (`sqrt(z) = t`, `dz = 2*t dt`):
  

  $$
  \int z^m e^{a z + b \sqrt{z} + c}\,dz = 2 \int t^{2m + 1} e^{a t^2 + b t + c}\,dt
  $$

* Check if `u_sub(t)` is quadratic `a*t^2 + b*t + c` with `a != 0` and `b != 0`, and `2*m + 1` is a non-negative integer (or symbolic).

* Delegate to `try_integrate_pow_quadratic_exp(&(2*m + 1), &u_sub, "__sq_t")`, multiply by `2`, and substitute `__sq_t -> sqrt(var)` back!

#### Edit 2.2d — Quotient Combining & Type 5 `1/(a + b*exp(c*z))`

1. In `try_combine_exp_product`: also handle `Expr::Div(num, den)` by collecting numerator factors with `+` exponents and denominator factors with `-` exponents (for both `z^p` and `b^(v*u)`), so `z^m * a^(u) / b^(v)` collapses cleanly into a single `z^m_net * exp(u_net)`.

2. Add `try_integrate_rational_exp` for:

   * $\int \frac{1}{a + b e^{c z}}\,dz = \frac{z}{a} - \frac{\ln(a + b e^{c z})}{a c}$

   * $\int \frac{1}{\sqrt{a + b e^{c z}}}\,dz$: for $a > 0$ (or symbolic $a$), $-\frac{2}{c \sqrt{a}} \operatorname{atanh}\!\left(\frac{\sqrt{a + b e^{c z}}}{\sqrt{a}}\right)$ (or `ln((sqrt(a+b*e^(c*z)) - sqrt(a))/(sqrt(a+b*e^(c*z)) + sqrt(a))) / (c*sqrt(a))`).

#### Edit 2.2e — `erf_representation` Flag Support

In `sym-core/src/eval/env.rs`, add `pub erf_representation: Option<String>` (default `None`), wire `erf_representation: erfi` / `erf` / `erfc` in `eval/control.rs` (`set_option_var`), and respect it in `try_integrate_quadratic_exp` (using `erfi` by default when `a` is symbolic/positive, or `erf` when `a` is explicitly negative like `-z^2` unless `erf_representation == Some("erfi")`).

### Verification Gate for `R2.2`

```
$env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test -p sym-core --features full --lib integrate

```

**Acceptance Criteria for `R2.2`:**

* `rtest_integrate.mac` Total Pass Rate **`>= 70.0%` (`>= 621/887`)** AND Supported Pass Rate **`>= 85.0%`**.

* Zero regressions in `integrate_elementary`, `integrate_risch`, `integrate_correctness`.

## 5. Micro-Batch `R2.3`: Complete `irinte.rs` (Previously Skipped) + `contour.rs`/`defint.rs` (`rtestint.mac >= 65%`)

`sym-core/src/integrate/irinte.rs` was **100% untouched in `3fe2d1b` (958 LOC)**. Executing these four `irinte.rs` upgrades plus three high-yield `contour.rs`/`defint.rs` families directly targets `rtestint.mac`'s 53 irrational integrals and 190 definite integrals.

### Edits for `R2.3`

#### Edit 2.3a — `sym-core/src/integrate/irinte.rs` & `mod.rs`: Assumptions-Guided `1/sqrt(a*x^2 + b*x + c)` + Repeated Root

1. Update signature to `pub(crate) fn try_irinte(expr: &Expr, var: &str, #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>) -> Option<Expr>` and pass `assumptions` from `integrate_with_assumptions` (`mod.rs:300`).

2. In `integrate_inv_sqrt_quad(q: &Quadratic, var: &str, assumptions)`:

   * **Repeated root (`4*a*c - b^2 == 0`):** $\sqrt{a x^2 + b x + c} = \sqrt{a} \left\vert{}x + \frac{b}{2a}\right\vert{}$, so $\int \frac{dx}{\sqrt{a x^2 + b x + c}} = \frac{1}{\sqrt{a}} \ln\!\left(x + \frac{b}{2a}\right)$ (when `a > 0`).

   * **Query `assumptions.csign(&q.a)`** (falling back to `eval_const(&q.a)`):

     * If `Sign::Pos`: emit `ln(2*sqrt(a)*sqrt(q) + 2*a*x + b) / sqrt(a)` (or `asinh((2*a*x + b)/sqrt(4*a*c - b^2)) / sqrt(a)` when `4*a*c - b^2 > 0`).

     * If `Sign::Neg`: emit `asin((2*a*x + b)/sqrt(b^2 - 4*a*c)) / sqrt(-a)` (when `b^2 - 4*a*c > 0`).

   * **Always verify** `diff(F, x) - 1/sqrt(q) == 0` symbolically in unit tests for both positive and negative symbolic `a` under `Assumptions`!

#### Edit 2.3b — `sym-core/src/integrate/irinte.rs`: General `1/R^((2p+1)/2)` Reduction (`p >= 2`) & Full `den1den1` (`b != 0`)

1. Generalize `try_over_quad_3_2` to `try_over_quad_odd_half_pow` for $\int \frac{P(x)}{(a x^2 + b x + c)^{(2p+1)/2}}\,dx$ ($p \in \{1, 2, 3, 4, 5\}$) via the exact recurrence ($\Delta = 4ac - b^2 \ne 0$):
   

   $$
   \int \frac{dx}{R^{(2p+1)/2}} = \frac{2(2ax + b)}{(2p - 1)\Delta R^{(2p-1)/2}} + \frac{8a(p - 1)}{(2p - 1)\Delta} \int \frac{dx}{R^{(2p-1)/2}}
   $$

   
   with `crate::cancel::is_cancelled()` polled on every step.

2. Generalize `try_inv_x_sqrt_quad` to full `den1den1` for $\int \frac{1}{(e x + f)\sqrt{a x^2 + b x + c}}\,dx$:

   * Substitute $u = \frac{1}{e x + f}$ ($x = \frac{1/u - f}{e}$, $dx = -\frac{du}{e u^2}$):
     

     $$
     \int \frac{dx}{(e x + f)\sqrt{a x^2 + b x + c}} = -\operatorname{sgn}(e x + f) \int \frac{du}{\sqrt{c' u^2 + b' u + a'}}
     $$

     
     where $c' = a f^2 - b e f + c e^2$, $b' = b e - 2 a f$, $a' = a$, then dispatch to `integrate_inv_sqrt_quad` and substitute $u = 1/(e x + f)$ back!

#### Edit 2.3c — `sym-core/src/integrate/defint.rs` & `contour.rs`: Symmetric-Interval Parity, Dirichlet/Sinc & General Rational Mellin

1. **Symmetric Interval Parity (`defint.rs`, before calling `integrate`):**
   When `a == -b` (e.g., `[-1, 1]`, `[-%pi, %pi]`, `[-a, a]`, `[minf, inf]`):

   * Substitute `x -> -x` (`f_neg = subst_expr(&Expr::neg(Expr::var(var)), var, expr)`).

   * If `simp(&Expr::add(expr, f_neg)).is_zero()` (odd integrand, no interior poles): return `DefiniteResult::Value(Expr::int(0))` immediately!

   * If `simp(&Expr::sub(expr, f_neg)).is_zero()` (even integrand on `[minf, inf]` or `[-a, a]`): try `contour_defint` on `[0, b]` and multiply by `2`.

2. **Dirichlet / Sinc Integral (`contour.rs`, `[0, inf)`):**

   * $\int_0^\infty \frac{\sin(a x)}{x}\,dx = \frac{\pi}{2} \operatorname{sgn}(a)$ (for $a > 0$: $\frac{\pi}{2}$).

   * $\int_0^\infty \frac{\sin^2(a x)}{x^2}\,dx = \frac{\pi \vert{}a\vert{}}{2}$.

3. **General Rational Mellin Integral (`contour.rs`, `[0, inf)`):**

   * $\int_0^\infty \frac{x^s}{(a + b x^r)^k}\,dx = \frac{1}{r} a^{((s+1)/r) - k} b^{-(s+1)/r} \frac{\Gamma\!\left(\frac{s+1}{r}\right)\Gamma\!\left(k - \frac{s+1}{r}\right)}{\Gamma(k)}$ when $a, b > 0$, $r > 0$, $0 < \frac{s+1}{r} < k$.

   * Special case $k = 1$: $\frac{\pi}{r \sin(\pi (s+1)/r)} a^{(s+1)/r - 1} b^{-(s+1)/r}$.

### Verification Gate for `R2.3`

```
$env:SUITE="rtestint.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test integrate_defint --all-features

```

**Acceptance Criteria for `R2.3`:**

* `rtestint.mac` Total Pass Rate **`>= 65.0%` (`>= 234/360`)**.

* All `integrate_defint` and `sym-core` unit tests pass.

## 6. Micro-Batch `R2.4`: Scoreboard Regeneration, Full Non-Regression, CI Hygiene & `AGENTS.md` Closure

### Edits for `R2.4`

1. **`tests/integration/golden_parity.rs` (`golden_upstream_mac_parity_scoreboard`, L2380–2475):**

   * Add `"rtestint.mac"` and `"rtest_integrate_special.mac"` to the `suites` array.

   * Add `"rtest_integrate.mac" | "rtestint.mac" | "rtest_integrate_special.mac"` to the `run_eval_suite(&p)` match arm (L2453–2471) so the scoreboard reflects the real eval-engine pass rates instead of the legacy `run_mac_suite` stub.

2. **Regenerate `docs/audits/PARITY_SCOREBOARD.md`:**

   ```
   cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --ignored --nocapture
   
   ```

3. **Full Verification Matrix (MUST ALL PASS WITH 0 WARNINGS / 0 FAILURES):**

   ```
   cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
   cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
   cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
   cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
   cargo test --test integrate_elementary --test integrate_risch --test integrate_defint --test integrate_correctness --all-features
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   cargo check -p sym-core --no-default-features --features integrate
   cargo check -p maxima-rs --no-default-features --features integrate
   
   ```

4. **Update `AGENTS.md` (ONLY AFTER ALL COMMANDS ABOVE PASS):**

   * Mark `G-F06` as **PASS** with the exact verified pass rates for `rtest_integrate.mac`, `rtestint.mac`, and `rtest_integrate_special.mac`, and commit with `feat(integrate): close Phase F06 parity gates (G-F06)`.