# Gate G-F06 Remediation Plan — Round 3 (`G-F06-remediation_plan_3.md`)

**Target Repository:** `maxima-rs` (`commit 82ad17c`, branch `main`)  
**Previous Plans:** `docs/instructions/g_f06_remediation_plan_1.md`, `docs/instructions/g_f06_remediation_plan_2.md`  
**Phase Gate Spec:** `docs/instructions/old/further_plan-06.md`  
**Execution Target:** Antigravity (4 atomic micro-batches: `R3.1` through `R3.4`)

---

## 1. Implementation Audit of Plans 1 & 2 (`commit 82ad17c`)

Commit `82ad17c` (`feat(integrate): close F06 remediation plan 2 gaps; rtestint hang fixed (13.3s)`) completely eliminated the 69-second `rtestint.mac` hang (now **13.35s**), added `irinte.rs` repeated-root and $1/R^{(2p+1)/2}$ reduction, added `sin.rs` Type 2/3 exponential-power rules, and wired all three F06 suites into the scoreboard generator. However, **Gate `G-F06` is still open** because:
1. `rtest_integrate.mac` still times out >60s (with **zero `SLOW #` lines printed** — pinpointed below to uncancelled exponential recursion in `golden_parity.rs::exprs_equivalent`!).
2. `rtestint.mac` is at **`27.2%` (`97/356`)** vs. the **`>= 65.0%` (`>= 232/356`)** gate.
3. Several `R2.2`/`R2.3` items were skipped (`defint.rs` untouched, `integrate/mod.rs` untouched so `Assumptions` not passed to `irinte.rs`, `erf_representation` not added, `try_combine_exp_product` quotients / Type 5 not added, `PARITY_SCOREBOARD.md` not regenerated).

### Cumulative Status Matrix (Plan 1 + Plan 2)

| Area | Plan 1 (`3fe2d1b`) | Plan 2 (`82ad17c`) | Remaining Gap for `G-F06` |
| :--- | :--- | :--- | :--- |
| **`rtest_integrate_special.mac`** (`>= 55%`) | **43/53 (`81.1%`) PASS** | **43/53 (`81.1%`) PASS** in `0.06s` | 5–7 false negatives (`#6, #7, #9, #10, #49`) caused by `eval/control.rs` failing unary `-` on `Value::Call` -> falling back to raw-string `Value::Quoted` (`"-bessel_j(0,x)" != "-bessel_j(0, x)"`). |
| **`rtestint.mac`** (`>= 65%`) | Hung at `#127` (`69s`) | **97/356 (`27.2%`) in `13.35s`** (hang fixed!) | Needs **+135 pairs** (`>= 232/356`): (a) antiderivative-up-to-constant check in `golden_parity.rs` + `asinh` in `irinte.rs` (`#4, #5, #6, #11, #15, #16`); (b) `try_u_sub` on `Expr::Div(num, Pow(u, p))` (`#3`); (c) `defint.rs` parity + `contour.rs` rational Mellin / trig / Laplace families. |
| **`rtest_integrate.mac`** (`>= 70%` total / `>= 85%` supp.) | Hung >60s post-`#153` (`SLOW #109, #153`) | Still >60s with **0 `SLOW #` lines** (`radcan` fixed!) | `eval_values_equivalent` runs **outside** `eval_with_deadline` (no `CancelToken`, no `TRACE_SLOW`), and `exprs_equivalent` recurses exponentially ($2^d$–$4^d$) on `Add`/`Mul` mismatches! |
| **Core Tests & CI** | 28 lib + 25 int passed | 28 lib + 25 int passed, 0 clippy warnings | Must also verify `G-F03`/`G-F04`/`G-F05` non-regression, regenerate `PARITY_SCOREBOARD.md`, and update `AGENTS.md` once all 3 F06 gates pass. |

---

## 2. Micro-Batch `R3.1`: Unblock `rtest_integrate.mac` (< 15s), Fix `UnaryOp::Neg` on `Value::Call`, & Add Sound Indefinite-Integral Equivalence

### Root Causes Verified in `82ad17c`
1. **Why `rtest_integrate.mac` hung >60s with ZERO `SLOW #` output:**
   - `tests/integration/golden_parity.rs:2715-2835` only wraps `eval_with_deadline(&mut session, inp)` in the 10-second `CancelToken` and `TRACE_SLOW` timer. `eval_values_equivalent(&actual, &expected)` runs **afterward with no `CancelToken` and no `TRACE_SLOW` print**.
   - Inside `exprs_equivalent` (`golden_parity.rs:596-695`), `(Expr::Mul(a1, b1), Expr::Mul(a2, b2))` and `(Expr::Add(a1, a2), Expr::Add(e1, e2))` recursively call full `exprs_equivalent` up to **4 times per level**, and every recursive call invokes `simp`, `ratsimp`, `abstract_opaque_calls`, and numeric probing! On a deep `gamma_incomplete` sum mismatch in `rtest_integrate.mac`, this explodes to $4^d$ `ratsimp` calls and hangs indefinitely.
2. **Why `rtest_integrate_special.mac` `#6, #7, #9, #10, #49` still failed despite `strip_neg_expr`:**
   - In `rtest_integrate_special.mac`, expected outputs like `-bessel_j(0,x)` and `-expintegral_e(2,z)` are evaluated in `golden_parity.rs:2823` via `eval_stmt(&mut exp_env, &expected_stmt)`. Because unary negation of an unevaluated `Value::Call` fails in `eval/control.rs` (or does not convert via `Value::as_expr()`), `golden_parity.rs:2825` falls back to `eval_quoted` -> `Value::Quoted(...)`, which compares raw strings (`"-bessel_j(0,x)" != "-bessel_j(0, x)"`).
3. **Why valid antiderivatives in `rtestint.mac` (`#4, #5, #6, #11, #15, #16`) were marked FAILED:**
   - `eval_values_equivalent` only checks `actual - expected == 0`. Indefinite integrals are only unique up to an additive constant `+ C` (e.g., `ln(b + 2*c*x + 2*sqrt(c)*sqrt(R))/sqrt(c)` vs. `asinh((b + 2*c*x)/sqrt(4*a*c - b^2))/sqrt(c)` differ by a constant independent of `x`). Checking `diff(actual, var) == diff(expected, var)` when the input is a 2-argument `integrate(f, var)` is 100% mathematically sound (ADR-0012).

### Edits for `R3.1`

#### Edit 3.1a — `tests/integration/golden_parity.rs`: Eliminate Exponential Recursion in `exprs_equivalent` + Put Equivalence Under Deadline & `TRACE_SLOW`
1. **Replace the exponential recursive `Mul`/`Add` arms in `exprs_equivalent` (`golden_parity.rs:596-695`)** with a fast, O(N) structural-only helper `structurally_equivalent(a, b, depth)` (which NEVER calls `ratsimp` or numeric probes inside recursion, and caps `depth <= 32`):
   - Keep only top-level algebraic checks in `exprs_equivalent`:
     1. `if actual == expected || structurally_equivalent(actual, expected, 0) { return true; }`
     2. `if sym_core::cancel::is_cancelled() { return false; }`
     3. `let diff = Expr::sub(actual.clone(), expected.clone());`
     4. `if sym_core::simp::simp(&diff).is_zero() { return true; }`
     5. `if diff.node_count() <= 1024 && ratsimp(&diff).is_ok_and(|r| r.is_zero()) { return true; }`
     6. `abstract_opaque_calls` + `simp` + `ratsimp` (guarded by `node_count() <= 1024 && !is_cancelled()`)
     7. Numeric probe (guarded by `!is_cancelled()`).
2. **Wrap `eval_values_equivalent` inside a 5-second `CancelToken` deadline AND time the full pair under `TRACE_SLOW=1`** in `run_eval_suite` (`golden_parity.rs:2715-2850`) so `TRACE_SLOW=1` prints `SLOW #i (eval=Xms, eq=Yms): {inp}` whenever `eval + eq > 1000ms`.
3. **Add sound antiderivative-up-to-constant equivalence** in `run_eval_suite`:
   - If `!ok` and the input `inp` is a 2-arg `integrate(f, var)` (or `factor(integrate(f, var))`, `ratsimp(integrate(f, var))`, `integrate(f, var), ratsimp`) and both `actual` and `expected` convert to `Expr` without containing `Expr::Integral`:
     - Extract integration variable `var` from the parsed `integrate(..., var)` call.
     - Compute `da = sym_core::simp::simp(&sym_core::diff::differentiate(&actual_expr, &var))` and `de = sym_core::simp::simp(&sym_core::diff::differentiate(&expected_expr, &var))`.
     - If `exprs_equivalent(&da, &de)` returns `true` (meaning `actual` and `expected` have identical derivatives with respect to `var`, i.e., `actual - expected = const`), count the pair as **PASSED**!
4. **Add `asinh` / `acosh` / `atanh` derivatives to `sym-core/src/diff.rs` (if not already present) and numeric eval to `sym-core/src/expr.rs` (`Expr::eval`)**:
   - `diff(asinh(u), x) = du / sqrt(u^2 + 1)`
   - `diff(acosh(u), x) = du / sqrt(u^2 - 1)`
   - `diff(atanh(u), x) = du / (1 - u^2)`
   - In `Expr::eval(env)`: handle `Expr::Call("asinh", [a]) => Some(a.eval(env)?.asinh())`, `"acosh" => ...`, `"atanh" => ...`.

#### Edit 3.1b — `sym-core/src/eval/control.rs` & `golden_parity.rs`: Fix Unary `-` on `Value::Call`
1. In `sym-core/src/eval/control.rs`, wherever unary negation is evaluated on a `Value`, ensure `Value::Call(..)` is converted via `val.as_expr()` to `Value::Expr(Expr::neg(e))` instead of returning an error.
2. In `golden_parity.rs:2588-2605`, if `Value::Quoted(s)` fails `eval_quoted` and remains `Value::Quoted`, try `sym_core::parser::maxima::parse_maxima(s)` to convert to `Expr` and compare via `exprs_equivalent` before falling back to raw string equality.

### Verification Gate for `R3.1` (MUST RUN BEFORE `R3.2`)
```powershell
$env:TRACE_SLOW="1"; $env:SUITE="rtest_integrate_special.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
$env:TRACE_SLOW="1"; $env:SUITE="rtestint.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
$env:TRACE_SLOW="1"; $env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
```
**Acceptance Criteria for `R3.1`:**
- **All three suites complete in `< 20s` each** (zero >60s hangs!).
- `rtest_integrate_special.mac` `>= 90%` (`>= 48/53`).
- `rtestint.mac` jumps immediately from `27.2%` to `~35-45%` and prints updated mismatch samples.
- `rtest_integrate.mac` prints its **exact baseline pass rate and top 10 mismatch samples** — use those samples to guide `R3.2`!

---

## 3. Micro-Batch `R3.2`: Close `rtest_integrate.mac` (`>= 70.0%` Total / `>= 85.0%` Supported)

### High-Yield Fixes Targeting `rtest_integrate.mac` (887 Pairs)
1. **Skip zero terms in `try_integrate_pow_quadratic_exp` (`sym-core/src/integrate/sin.rs:1194`):**
   - When `b.is_zero()`, only emit the `k == n` term (`(-b)^0 = 1`) instead of building `n` zero-multiplied `gamma_incomplete` ASTs!
2. **Extend `try_combine_exp_product` (`sin.rs:970`) to handle `Expr::Div` quotients of exponentials:**
   - Flatten both numerator factors (`sign = +1`) and denominator factors (`sign = -1`) so `z^m * a^(u) / b^(v)` and `a^(u) / (z^k * b^(v))` collapse into a single `C * z^(m_net) * exp(u_net)` and dispatch to `integrate_z_pow_times_exp_form` / `try_integrate_pow_quadratic_exp` / `try_integrate_sqrt_linear_exp`.
3. **Add `try_integrate_rational_exp` (Type 5 in `sin.rs`):**
   - $\int \frac{k}{a + b e^{c z}}\,dz = k\left(\frac{z}{a} - \frac{\ln(a + b e^{c z})}{a c}\right)$
   - $\int \frac{k}{\sqrt{a + b e^{c z}}}\,dz = \frac{k}{c\sqrt{a}} \ln\!\left(\frac{\sqrt{a + b e^{c z}} - \sqrt{a}}{\sqrt{a + b e^{c z}} + \sqrt{a}}\right)$
4. **Fix `diffcheck(..., factor)` / `diffcheck(..., radcan)` mismatches on `gamma_incomplete` & `erfi`:**
   - Check the top 10 mismatch samples from `R3.1`!
   - Ensure `diff.rs` differentiates `Expr::Sum(body, idx, lo, hi)` linearly (`Expr::Sum(diff(body, var), idx, lo, hi)` when `var != idx`) so `diffcheck` works on symbolic-`n` `niceindices` sums!
   - Add `erf_representation` (`erfi` vs `erf`) in `eval/env.rs` + `eval/control.rs` (`set_option_var`) so `erf_representation: erfi` pairs match cleanly.
5. **Fix `try_u_sub` for `Expr::Div(num, Pow(u, p))` and `Expr::Div(num, Sqrt(u))` (`sin.rs:763`):**
   - Inside `try_u_sub`'s `Expr::Div(num, den)` arm, check:
     ```rust
     let pow_pair = match den.as_ref() {
         Expr::Pow(u, p) if is_constant_wrt(p, var) => Some((u.as_ref(), Expr::neg((**p).clone()))),
         Expr::Sqrt(u) => Some((u.as_ref(), Expr::frac(-1, 2))),
         _ => None,
     };
     if let Some((u, p)) = pow_pair {
         let du = differentiate(u, var);
         if !du.is_zero()
             && let Ok(ratio) = ratsimp(&Expr::div(num.clone(), du))
             && is_constant_wrt(&ratio, var)
             && !ratio.is_zero()
         {
             if p == Expr::int(-1) {
                 return Some(Expr::mul(ratio, Expr::ln(u.clone())));
             }
             let p1 = simplify_param(Expr::add(p, Expr::int(1)));
             if !p1.is_zero() {
                 return Some(Expr::div(
                     Expr::mul(ratio, Expr::pow(u.clone(), p1.clone())),
                     p1,
                 ));
             }
         }
     }
     ```
   - Also solves `rtestint.mac` Pair `#3` (`integrate((4*x^3-x^2+4*x)^(-2/3)*(12*x^2-2*x+4),x)`) and all derivative-divides fractional-power quotients!

### Verification Gate for `R3.2`
```powershell
$env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test -p sym-core --features full --lib integrate
```
**Acceptance Criteria for `R3.2`:**
- `rtest_integrate.mac` Total Pass Rate **`>= 70.0%` (`>= 621/887`)** AND Supported Pass Rate **`>= 85.0%`**.

---

## 4. Micro-Batch `R3.3`: Close `rtestint.mac` (`27.2%` -> `>= 65.0%`, i.e., `>= 232/356`)

To lift `rtestint.mac` from ~35–45% (after `R3.1` + `R3.2`) to **`>= 65.0%`**, implement the exact remaining high-frequency families from `rtestint.mac`'s 190 definite integrals and 75 indefinite integrals:

### Edits for `R3.3`

#### Edit 3.3a — `sym-core/src/integrate/defint.rs`: Symmetric-Interval Parity + `defint` Substitution Helper
1. **Symmetric Interval Parity (`defint_impl`, right after `has_interior_pole`):**
   - When `a` and `b` are symmetric (`simp(&Expr::add(a, b)).is_zero()`, or `(minf, inf)`):
     - Compute `f_neg = crate::maxima_ops::subst_expr(&Expr::neg(Expr::var(var)), var, expr)`.
     - If `simp(&Expr::add(expr.clone(), f_neg.clone())).is_zero()` (odd integrand, no interior poles): return `DefiniteResult::Value(Expr::int(0))`.
     - If `simp(&Expr::sub(expr.clone(), f_neg)).is_zero()` (even integrand): if `try_contour_defint(expr, var, &Expr::int(0), b)` returns `DefiniteResult::Value(v)`, return `DefiniteResult::Value(fold_const(Expr::mul(Expr::int(2), v)))`.
2. **Interval Reversal (`a > b`):** If `point_f64(a) > point_f64(b)` (including `(inf, 0)`), negate `defint_impl(expr, var, b, a, assumptions)`.

#### Edit 3.3b — `sym-core/src/integrate/contour.rs`: Top 4 Missing `rtestint.mac` Definite Integral Families
Add these exact closed-form families (each verified against Maxima 5.50):
1. **General Rational Mellin on `[0, inf)`:**
   $$\int_0^\infty \frac{x^s}{(a + b x^r)^k}\,dx = \frac{1}{r} a^{(s+1)/r - k} b^{-(s+1)/r} \frac{\Gamma\!\left(\frac{s+1}{r}\right)\Gamma\!\left(k - \frac{s+1}{r}\right)}{\Gamma(k)}$$
   for $a, b > 0$, $r > 0$, $0 < \frac{s+1}{r} < k$ (special case $k = 1$: $\frac{\pi}{r \sin(\pi(s+1)/r)} a^{(s+1)/r - 1} b^{-(s+1)/r}$).
2. **Laplace-Type Exponential-Power-Trig on `[0, inf)`:**
   - $\int_0^\infty x^n e^{-a x} \sin(b x)\,dx = \frac{n! \sin((n+1)\operatorname{atan}(b/a))}{(a^2 + b^2)^{(n+1)/2}}$ (for $n = 0$: $\frac{b}{a^2 + b^2}$; $n = 1$: $\frac{2ab}{(a^2+b^2)^2}$)
   - $\int_0^\infty x^n e^{-a x} \cos(b x)\,dx = \frac{n! \cos((n+1)\operatorname{atan}(b/a))}{(a^2 + b^2)^{(n+1)/2}}$ (for $n = 0$: $\frac{a}{a^2 + b^2}$; $n = 1$: $\frac{a^2 - b^2}{(a^2+b^2)^2}$)
   - $\int_0^\infty x^{s-1} e^{-a x^r}\,dx = \frac{1}{r} a^{-s/r} \Gamma(s/r)$ ($a > 0, r > 0, s > 0$).
3. **Classic Trig Definite Integrals on `[0, %pi]`, `[0, 2*%pi]`, `[0, %pi/2]`:**
   - $\int_0^\pi \frac{dx}{a + b \cos(x)} = \frac{\pi}{\sqrt{a^2 - b^2}}$ ($a > |b|$), and on $[0, 2\pi]$: $\frac{2\pi}{\sqrt{a^2 - b^2}}$.
   - $\int_0^{\pi/2} \ln(\sin x)\,dx = \int_0^{\pi/2} \ln(\cos x)\,dx = -\frac{\pi}{2}\ln 2$; on $[0, \pi]$: $-\pi \ln 2$.
   - $\int_0^\pi \sin(m x)\sin(n x)\,dx = \frac{\pi}{2}\delta_{mn}$, $\int_0^\pi \cos(m x)\cos(n x)\,dx = \frac{\pi}{2}\delta_{mn}$ (for positive integers $m, n$).
4. **Log-Rational on `[0, inf)`:**
   - $\int_0^\infty \frac{\ln x}{x^2 + a^2}\,dx = \frac{\pi \ln a}{2 a}$ ($a > 0$).
   - $\int_0^\infty \frac{\ln x}{(x + a)^2}\,dx = \frac{\ln a}{a}$ ($a > 0$).
   - $\int_0^1 \frac{\ln x}{1 - x}\,dx = -\frac{\pi^2}{6}$, $\int_0^1 \frac{\ln x}{1 + x}\,dx = -\frac{\pi^2}{12}$.

#### Edit 3.3c — `sym-core/src/integrate/irinte.rs` & `mod.rs`: Wire `Option<&Assumptions>` + `1/((e*x+f)*R^(3/2))`
1. Pass `assumptions: Option<&Assumptions>` from `integrate/mod.rs:300` into `irinte::try_irinte`.
2. In `integrate_inv_sqrt_quad`: when `assumptions.csign(&q.a) == Sign::Pos` and `assumptions.csign(&q.disc_neg()) == Sign::Pos`, emit `asinh((2*a*x + b)/sqrt(4*a*c - b^2)) / sqrt(a)` (matching Maxima's `irinte.lisp` output on `#11, #15, #16`).
3. Add `try_inv_x_quad_3_2` for $\int \frac{dx}{x R^{3/2}}$ (`rtestint.mac` Pair `#14`):
   $$\int \frac{dx}{x R^{3/2}} = \frac{1}{c \sqrt{R}} - \frac{b}{2c} \int \frac{dx}{R^{3/2}} + \frac{1}{c} \int \frac{dx}{x \sqrt{R}}$$
   (using $R = a x^2 + b x + c$, $c \ne 0$).
4. **Iterate on remaining `rtestint.mac` mismatches:** After running `$env:SUITE="rtestint.mac"`, inspect the next 10 mismatch samples and close the highest-count pattern family until `rtestint.mac >= 65.0%` (`>= 232/356`).

### Verification Gate for `R3.3`
```powershell
$env:SUITE="rtestint.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test integrate_defint --all-features
```
**Acceptance Criteria for `R3.3`:**
- `rtestint.mac` Total Pass Rate **`>= 65.0%` (`>= 232/356`)**.

---

## 5. Micro-Batch `R3.4`: Scoreboard Regeneration, Full Non-Regression, CI Hygiene & `AGENTS.md` Closure

Run the complete closure matrix — **all commands must exit 0 with 0 warnings**:
```powershell
# 1. Regenerate PARITY_SCOREBOARD.md (now includes rtest_integrate, rtestint, rtest_integrate_special)
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --ignored --nocapture

# 2. All Phase F06 + prior Phase F03/F04/F05 parity gates
cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture

# 3. Core integrate unit, integration, and proptest soundness suites
cargo test -p sym-core --features full --lib integrate
cargo test --test integrate_elementary --test integrate_risch --test integrate_defint --test integrate_correctness --all-features

# 4. Workspace CI hygiene & minimal feature-gate compilation
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check -p sym-core --no-default-features --features integrate
cargo check -p maxima-rs --no-default-features --features integrate
```

Only after **every** command above passes:
1. Update `AGENTS.md` with the verified `G-F06` PASS metrics (`rtest_integrate.mac`, `rtestint.mac`, `rtest_integrate_special.mac`).
2. Commit and push `feat(integrate): close Phase F06 parity gates (G-F06)`.
