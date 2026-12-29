# Gate G-F06 Remediation Plan 5 — Closing `rtest_integrate.mac` & `rtestint.mac`

**Target Executor:** Antigravity (Gemini Helium High)

**Repository:** `maxima-rs`

**Gate:** `G-F06` (Integration Engine Parity)

**Predecessors:** Plan 1 (`3fe2d1b`), Plan 2 (`82ad17c`), Plan 3 (`3ca4686`), Plan 4 (uncommitted working tree)

## 1. Cumulative Audit of Plans 1–4

| Plan | Commit / State | Overall Status | Verified Scoreboard Impact | What Remains Open / Broken | 
| ----- | ----- | ----- | ----- | ----- | 
| **Plan 1** | `3fe2d1b` (22 files) | **Implemented (100%)** | Unhung suites; `rtest_integrate_special` **43/53 (81.1%)** | — | 
| **Plan 2** | `82ad17c` (12 files) | **Implemented (100%)** | Fixed 69s `rtestint` hang (**13.35s**, **97/356 = 27.2%**); `rtest_integrate_special` **47/53 (88.7%)** | — | 
| **Plan 3** | `3ca4686` (10 files, `+1342/-113`) | **Partially Implemented** (`R3.1` done; `R3.2`–`R3.3` partial; `R3.4` held) | `rtest_integrate_special` **50/53 (94.3%) — PASS**; `rtest_integrate` unhung **306/887 (34.5%, 148.49s)**; `rtestint` **112/356 (31.5%, 17.72s)** | Symbolic-`n` / `sqrt(z)` exponentials, `irinte` higher powers, `defint`/`contour` coverage | 
| **Plan 4** | Uncommitted working tree | **Partially Implemented** (`R4.1`–`R4.4` partial with critical bugs; `R4.5` properly held) | `rtest_integrate_special` **50/53 (94.3%, 0.04s) — PASS**; `rtest_integrate` **389/887 (43.9%, 83.67s)**; `rtestint` **127/356 (35.7%, 11.25s)** | See Plan 4 Defect & Omission Ledger below | 

### Plan 4 Defect & Omission Ledger (Verified Directly Against Current Codebase)

1. **`R4.1` (`diffcheck` / `radcan` hang) — Wrong Call Site Edited:**

   Plan 4 added a `node_count() <= 512` cap to legacy `MacSession` (`tests/integration/golden_parity.rs:2143`), **not** to `sym-core/src/eval/builtins.rs:1775` (`"radcan"`). As a result, `diffcheck(..., radcan)` still stalls 5–10s per pair (`SLOW #206 eval=5949ms`, `#207 eval=10170ms`), and `exprs_equivalent` (`golden_parity.rs:853`) still runs `ratsimp` up to `1024` nodes, burning the 5s deadline (`eq=5082ms`) before the derivative fallback on line 3148 can run.

2. **`R4.2` (Gaussian / `sqrt(z)` exponentials & `domain:real`) — 3 Critical Bugs Introduced + 1 Omission:**

   * **Bug A (`sym-core/src/integrate/sin.rs:1378–1401`):** `subst_var_expr` substitutes `Expr::Call` and `Expr::Sum`, but has **no `Expr::SpecialFn` arm** (`_ => e.clone()`). Because `try_integrate_pow_quadratic_exp` emits `Expr::gamma_incomplete(...)` (which is `Expr::SpecialFn(SpecialFn::GammaIncomplete, ...)`), `try_integrate_sqrt_linear_exp` leaves unbound `__sq_t` inside `gamma_incomplete(...)` on **\~180 `sqrt(z)` exponential integrals** (`NEW 5/6/8/9/10`).

   * **Bug B (`sym-core/src/integrate/sin.rs:1288 & 1305`):** Uses `(-2*a)^(-n-1)` instead of `(2*a)^(-n-1)`. This injects a spurious factor $(-1)^{n+1}$, flipping the sign for **every even `n` (`0, 2, 4, ...`) and symbolic `n`**.

   * **Bug C (`sym-core/src/integrate/sin.rs:1294`):** Checks `if matches!(m, Expr::Var(_))`, rejecting `new_m = 2*m + 1` (`Expr::Add`) passed from `try_integrate_sqrt_linear_exp` (line 1331). Breaks **\~60+ symbolic-`n` `sqrt(z)` integrals** (`NEW 6 / NEW 10`).

   * **Omission:** `domain:real` nested-power normalization `(z^r)^(1/r)` / `sqrt(z^2)` was not implemented (`#13, #14, #21, #22, #32`).

   * **Harnesses/Eval Bottlenecks:** `golden_parity.rs:880` rejects numeric probing when `vars.len() > 7` (blocks all 8–10 variable `NEW 9/10` integrals), and `expr.rs:765–790` lacks `f64` evaluation for `erfi` and `expintegral_ei`.

3. **`R4.3` (`irinte.rs` quadratic radicals) — Shadowing Bug + Skipped Families:**

   * **Bug (`sym-core/src/integrate/irinte.rs:895–901`):** `match_sqrt(num)` runs **before** `match_3_2(num)`. Because `R^(3/2)` is represented as `Sqrt(Pow(R, 3))`, `match_sqrt` steals it as `sqrt(degree-6)` and fails on `#21, #23, #25, #27, #28`.

   * **Omissions:** `x_pow == 3` (`#28`), `1/(x^k * R^(m/2))` for `k = 2, 3` (`#29–#36`), repeated-root `P(x) / R^((2m+1)/2)` (`#17–#19`), `abs(x)` reciprocal substitution (`#6`), and `a < 0, disc < 0` complex `asinh` (`#7, #115`).

4. **`R4.4` (`defint.rs` / `contour.rs` / `builtins.rs`) — Partially Skipped:**

   * `assumptions` was **not** threaded into `try_contour_defint` (`defint.rs:307, 312`).

   * `builtins.rs:3171` still swallows `DefiniteResult::Divergent` as a noun instead of returning `Err(EvalError::DomainError("integral is divergent".into()))` (breaks 11 `errcatch` pairs), and `"defint"` 4-arg alias (`#343–#346`) is missing.

   * `contour.rs` still lacks tail/partial Gamma-exponential integrals (`[x, inf)`, `[0, 1]`, `(minf, x]`, negative `q`), log-weighted Gamma integrals (`t^p*exp(-a*t^q)*log(t)^m`), Borwein sinc products, exponential-rational `exp(r*x)/(p*exp(s*x)+q)`, symbolic Fourier/Euler `exp(%i*k*x)`, Poisson/Cauchy kernels, and `0..1` log-power integrals.

## 2. Gate G-F06 Targets & Quantified Closure Projection

| Suite | Gate Target | Current Score | Deficit | Plan 5 Target | Primary Unlocking Batches | 
| ----- | ----- | ----- | ----- | ----- | ----- | 
| `rtest_integrate_special.mac` | `>= 55.0%` | **50/53 (94.3%, 0.04s)** | **0 (PASS)** | **50/53 (94.3%)** | Hold green (zero regressions) | 
| `rtest_integrate.mac` | `>= 70.0%` (`>= 621/887`) & `>= 85.0%` supported | **389/887 (43.9%, 83.67s)** | **+232 pairs** | **>= 665/887 (>= 75.0%, < 20s)** | `R5.1` (+240–270 pairs), `R5.2` (+40–60 pairs, -65s runtime) | 
| `rtestint.mac` | `>= 65.0%` (`>= 232/356`) | **127/356 (35.7%, 11.25s)** | **+105 pairs** | **>= 245/356 (>= 68.8%, < 12s)** | `R5.2` (+3), `R5.3` (+24–28), `R5.4` (+90–105) | 

### Mandatory Engineering Invariants (Apply to Every Batch)

* Pure Rust only (no C/FFI).

* Zero `.unwrap()` / `.expect()` in production paths (`sym-core/src/**`).

* Cooperative cancellation: poll `crate::cancel::is_cancelled()` in every loop or recursive helper.

* Zero failure masking: never emit `EvalError::Unsupported`, never add `#[ignore]`, never weaken numeric tolerance (`1e-5`), never relax assertions.

* Feature-gate hygiene: `cargo check -p sym-core --no-default-features --features integrate` must compile cleanly (guard `specfn` and `assume` code with `#[cfg(feature = "specfn")]` / `#[cfg(feature = "assume")]`).

## 3. Atomic Micro-Batch Implementation Plan

Execute batches strictly in order (`R5.1` -> `R5.2` -> `R5.3` -> `R5.4` -> `R5.5`). Run the verification command at the end of each batch before moving to the next.

### Batch `R5.1` — Fix the 3 `sin.rs` Exponential Bugs + `domain:real` Power Normalization

**Expected Yield:** `+240 to +270` pairs on `rtest_integrate.mac` (immediately pushing `rtest_integrate.mac` near or past `70%` once paired with `R5.2`).

#### 1. Fix `subst_var_expr` missing `Expr::SpecialFn` arm (`sym-core/src/integrate/sin.rs:1378–1402`)

Add the `Expr::SpecialFn` arm (plus `Expr::Abs`, `Expr::Sin`, `Expr::Cos`, `Expr::Tan`, `Expr::Sinh`, `Expr::Cosh`, `Expr::Tanh` for completeness) inside `subst_var_expr`:

```
        Expr::SpecialFn(kind, args) => Expr::SpecialFn(
            *kind,
            args.iter().map(|a| subst_var_expr(a, var, rep)).collect(),
        ),
        Expr::Abs(a) => Expr::abs(subst_var_expr(a, var, rep)),
        Expr::Sin(a) => Expr::sin(subst_var_expr(a, var, rep)),
        Expr::Cos(a) => Expr::cos(subst_var_expr(a, var, rep)),
        Expr::Tan(a) => Expr::tan(subst_var_expr(a, var, rep)),
        Expr::Sinh(a) => Expr::sinh(subst_var_expr(a, var, rep)),
        Expr::Cosh(a) => Expr::cosh(subst_var_expr(a, var, rep)),
        Expr::Tanh(a) => Expr::tanh(subst_var_expr(a, var, rep)),

```

#### 2. Fix the `(-2*a)` -> `(2*a)` Sign Error (`sym-core/src/integrate/sin.rs:1286–1313`)

**Mathematical Verification:**

Let $u = 2 a z + b$ and $w = -\frac{u^2}{4a}$, so $\frac{du}{dz} = 2a$ and $\frac{dw}{dz} = -u$. For each term $T_k(z) = u^{k+1} w^{-(k+1)/2} \Gamma(\frac{k+1}{2}, w)$:

* The factor $u^{k+1} w^{-(k+1)/2} = (-4a)^{(k+1)/2}$ has zero derivative w.r.t. $z$.

* $\frac{d}{dz} \Gamma(\frac{k+1}{2}, w) = -w^{(k-1)/2} e^{-w} \frac{dw}{dz} = w^{(k-1)/2} u e^{-w}$.

* Therefore $\frac{d T_k}{dz} = u^{k+2} w^{-1} e^{-w} = -4a\, u^k e^{-w}$.

* Multiplying by $-\frac{1}{2} e^{c - b^2/(4a)} (2a)^{-n-1}$ gives:
  

  $$
  \frac{d}{dz}\left[-\frac{1}{2} e^{c - b^2/(4a)} (2a)^{-n-1} \sum_{k=0}^{n} \binom{n}{k} (-b)^{n-k} T_k(z)\right] = (2a)^{-n} (u - b)^n e^{a z^2 + b z + c} = z^n e^{a z^2 + b z + c}.
  $$

Change `Expr::int(-2)` to `Expr::int(2)` at **both** line 1288 and line 1305:

```
        // Line 1288 (concrete non-negative integer n):
        let prefix = Expr::mul(
            Expr::mul(Expr::frac(-1, 2), exp_shift),
            Expr::pow(Expr::mul(Expr::int(2), a), Expr::int(-(i64::from(n)) - 1)),
        );

```

```
        // Line 1305 (symbolic non-negative integer m):
        let prefix = Expr::mul(
            Expr::mul(Expr::frac(-1, 2), exp_shift),
            Expr::pow(
                Expr::mul(Expr::int(2), a),
                Expr::sub(Expr::neg(m.clone()), Expr::int(1)),
            ),
        );

```

#### 3. Accept Symbolic Non-Negative Integer Expressions (`2*n + 1`, `n`, `2*n`) (`sym-core/src/integrate/sin.rs:1294`)

Replace `if matches!(m, Expr::Var(_))` on line 1294 with a helper `is_symbolic_nonneg_int_expr(m, var)` that accepts any `var`-free expression built from integer constants and a symbolic integer parameter (such as `n`, `2*n + 1`, `2*n`, `n + 1`, `n + 2`):

```
#[cfg(feature = "specfn")]
fn is_symbolic_nonneg_int_expr(e: &Expr, var: &str) -> bool {
    if e.contains_var(var) {
        return false;
    }
    match e {
        Expr::Var(v) => v != "inf" && v != "minf" && v != "%pi" && v != "%e" && v != "%i",
        Expr::Add(a, b) => {
            (is_symbolic_nonneg_int_expr(a, var) && eval_const_nonneg_int(b).is_some())
                || (is_symbolic_nonneg_int_expr(b, var) && eval_const_nonneg_int(a).is_some())
        }
        Expr::Mul(a, b) => {
            (is_symbolic_nonneg_int_expr(a, var) && eval_const_nonneg_int(b).is_some())
                || (is_symbolic_nonneg_int_expr(b, var) && eval_const_nonneg_int(a).is_some())
        }
        _ => false,
    }
}

```

Update line 1294 to:

```
    if is_symbolic_nonneg_int_expr(m, var) {

```

Also verify that `try_integrate_pow_quadratic_exp` is called for `z^n * c^(a*z^2 + b*z + d)` (base `c != e`, rewritten via `c^u = exp(log(c)*u)`) — check `try_sin_special_exp` so `a*z^2 + b*z + d` and `a*z + b*sqrt(z) + d` both route through `log(base) * u`.

#### 4. `domain:real` Nested-Power Normalization (`sym-core/src/integrate/mod.rs` or `sin.rs`)

Add a pre-integration helper `normalize_real_powers(expr: &Expr, var: &str) -> Expr` called only when `domain == Domain::Real` (default) before dispatching to `sin`/`risch`:

* `Pow(Pow(z, r), inv_r)` where `r * inv_r == 1`:

  * If `r` is an even positive integer (e.g., `(z^2)^(1/2)` or `sqrt(z^2)`): rewrite to `Expr::abs(z)` (so `integrate(sqrt(z^2), z) = z*abs(z)/2` or `z^2*signum(z)/2` matching `#13, #14, #21, #22, #32`).

  * If `r` is an odd positive integer (e.g., `(z^3)^(1/3)`): rewrite to `z`.

* `Sqrt(Pow(z, 2))` -> `Expr::abs(z)`.

* Ensure `integrate(abs(z), z)` returns `z * abs(z) / 2` and `integrate(z^n * abs(z), z)` returns `z^(n+1) * abs(z) / (n + 2)` for integer `n != -2`.

#### Verification (`R5.1`)

```
cargo test -p sym-core --features full --lib integrate -- --nocapture
cargo check -p sym-core --no-default-features --features integrate

```

### Batch `R5.2` — Unblock Equivalence, Numeric Probing & `radcan` Speedups

**Expected Yield:** `+40 to +60` additional pairs on `rtest_integrate.mac`, `-65s` wall-clock runtime (`83.67s -> < 20s`), and `+3` pairs on `rtestint.mac` (`#6, #15`).

#### 1. Cap `radcan` Complexity in `sym-core/src/eval/builtins.rs:1775–1777`

Replace lines 1775–1776:

```
                    if name == "radcan" {
                        if r.node_count() <= 120 {
                            Value::Expr(crate::maxima_ops::radcan(&r))
                        } else {
                            Value::Expr(r)
                        }
                    } else if name == "fullratsimp" {

```

This eliminates the `5949ms` and `10170ms` `diffcheck(..., radcan)` stalls on `#206` and `#207` while preserving full `radcan` behavior on normal expressions.

#### 2. Cap `ratsimp` and Raise `vars.len()` Limit in `tests/integration/golden_parity.rs:848–882`

* Change `diff.node_count() <= 512` -> `diff.node_count() <= 256` (lines 849, 864).

* Change `diff.node_count() <= 1024` -> `diff.node_count() <= 120` (lines 853, 868).

  * **Why:** Prevents `ratsimp` from burning the entire 5-second `eval_with_deadline_bool` budget on large `gamma_incomplete` sums (`#211, #287, #289, #297, #299, #790`), leaving the deadline clean for numeric probing and `diff(actual, var) == diff(expected, var)`.

* Change `if vars.len() > 7` (line 880) -> `if vars.len() > 14`.

  * **Why:** Unblocks 8–10 variable `rtest_integrate.mac` `NEW 9` / `NEW 10` identities (`a, b, c, d, e, f, g, h, n, u, v, q, z`).

* Add a `(2.0, 3.0)` probe point (e.g., `2.41`) to the positive probe vector in `exprs_equivalent` so radicands like `-6 + 5*x - x^2 = -(x-2)(x-3)` (real only on `(2, 3)`) evaluate cleanly (`rtestint.mac #6`).

#### 3. Copy `session.env.vars` into `exp_env` (`tests/integration/golden_parity.rs:3127–3130`)

Add one line right after line 3129:

```
                let mut exp_env = sym_core::eval::Env::new();
                exp_env.ibase = 10;
                exp_env.assumptions = session.env.assumptions.clone();
                exp_env.vars = session.env.vars.clone();

```

This fixes `sqrt(''R)/c` in `rtestint.mac #15` where `R` is bound in `session.env.vars` before the pair runs.

#### 4. Add `erfi`, `expintegral_ei`, and `gamma_incomplete` Numeric Evaluation (`sym-core/src/expr.rs:765–790`)

In `Expr::eval`, inside the `Expr::Call(name, args)` match:

* **`"erfi"`** (1 arg `x`):

  * For $\vert{}x\vert{} \le 4.0$: convergent Maclaurin series $\operatorname{erfi}(x) = \frac{2}{\sqrt{\pi}} \sum_{k=0}^{50} \frac{x^{2k+1}}{k!\,(2k+1)}$ (stop when `|term| < 1e-15 * |sum|`).

  * For $\vert{}x\vert{} > 4.0$: asymptotic expansion $\operatorname{erfi}(x) \approx \operatorname{sgn}(x)\frac{e^{x^2}}{\sqrt{\pi} \vert{}x\vert{}} \left(1 + \frac{1}{2 x^2} + \frac{3}{4 x^4} + \frac{15}{8 x^6}\right)$ (return `None` if `!val.is_finite()`).

* **`"expintegral_ei"`** (1 arg `x`, `x != 0.0`):

  * For $x < 0$: return `-expintegral_e1(-x)` (use existing `expintegral_e(1, -x)` helper).

  * For $0 < x \le 20.0$: $\operatorname{Ei}(x) = \gamma + \ln(x) + \sum_{k=1}^{80} \frac{x^k}{k \cdot k!}$ where $\gamma = 0.5772156649015329$.

  * For $x > 20.0$: asymptotic $\frac{e^x}{x}\sum_{k=0}^{10} \frac{k!}{x^k}$.

* **`"gamma_incomplete"`** (2 args `[a, z]`): delegate directly to the same evaluator used by `Expr::SpecialFn(SpecialFn::GammaIncomplete, [a, z])` so `Call("gamma_incomplete", ...)` and `SpecialFn(GammaIncomplete, ...)` probe identically.

#### Verification (`R5.2`)

```
$env:SUITE="rtest_integrate.mac"; $env:TRACE_SLOW="1"
cargo test --test golden_parity --features full run_single_suite -- --ignored --nocapture

```

**Checkpoint Gate:** `rtest_integrate.mac` must now report **`>= 621/887 (>= 70.0% total)`** and **`>= 85.0% supported`** in **`< 25s`** with zero `SLOW > 5000ms` timeouts. If still between 65% and 70%, inspect the top 15 failing `rtest_integrate.mac` pair indices before proceeding to `R5.3`.

### Batch `R5.3` — Close `irinte.rs` Quadratic Radical Families (`rtestint.mac` +24–28 pairs)

**Target File:** `sym-core/src/integrate/irinte.rs`

#### 1. Swap `match_3_2` Before `match_sqrt` + Add `x_pow == 3` (`irinte.rs:885–905`)

* On line 887, allow `r == Rat::from_int(2)` (`2u32`) **and** `r == Rat::from_int(3)` (`3u32`).

* On lines 895–901, **check `match_3_2(num)` FIRST**:

```
    let (is_3_2, q_expr) = if let Some(q) = match_3_2(num) {
        (true, q)
    } else if let Some(q) = match_sqrt(num) {
        (false, q)
    } else {
        return None;
    };

```

* **Formula for `x_pow == 3` (`sqrt(R)/x^3` and `R^(3/2)/x^3`, fixes `#28`):**

  * For `c != 0`:
    

    $$
    \int \frac{\sqrt{R}}{x^3}\,dx = -\frac{\sqrt{R}}{2 x^2} + \frac{b}{4 c}\left(-\frac{\sqrt{R}}{x} + \frac{b}{2}\int\frac{dx}{x\sqrt{R}} + a\int\frac{dx}{\sqrt{R}}\right) + \frac{a}{2}\int\frac{dx}{x\sqrt{R}}
    $$

    
    Simplifying via $\frac{\sqrt{R}}{x^3} = \frac{c}{x^3\sqrt{R}} + \frac{b}{x^2\sqrt{R}} + \frac{a}{x\sqrt{R}}$ and reusing the `int_inv_x2_sqrt` / `int_inv_x3_sqrt` helpers below keeps the formula exact and avoids algebraic drift.

  * For `R^(3/2)/x^3`: expand $R\sqrt{R}/x^3 = a\frac{\sqrt{R}}{x} + b\frac{\sqrt{R}}{x^2} + c\frac{\sqrt{R}}{x^3}$ and sum the three existing branches.

  * For `c == 0` ($R = a x^2 + b x$):
    

    $$
    \int \frac{\sqrt{a x^2 + b x}}{x^3}\,dx = -\frac{2(a x^2 + b x)^{3/2}}{3 b x^3} + \frac{a}{3 b}\int \frac{\sqrt{a x^2 + b x}}{x^2}\,dx \quad (b \ne 0)
    $$

    
    (and for $b = 0$: $\int \frac{\sqrt{a} x}{x^3}dx = -\frac{\sqrt{a}}{x}$).

#### 2. Add `1 / (x^k * sqrt(R))` and `1 / (x^k * R^(3/2))` for `k = 2, 3` (`#29–#36`, 8 pairs)

Add a dedicated dispatcher `try_inv_x_pow_quad_rad(expr, var, assumptions)` called from `try_irinte`:

* Recognize `1 / (x^k * sqrt(R))` and `1 / (x^k * R^(3/2))` for `k in {1, 2, 3}` (also `x^(-k) * R^(-1/2)` and `x^(-k) * R^(-3/2)`).

* **Case `c != 0` (exact Gradshteyn-Ryzhik 2.266 / 2.269 recurrences):**

  * Let $I_0 = \int \frac{dx}{\sqrt{R}}$ (`int_inv_sqrt_quad`) and $J_1 = \int \frac{dx}{x\sqrt{R}}$ (`try_inv_x_sqrt_quad`).

  * $J_2 = \int \frac{dx}{x^2\sqrt{R}} = -\frac{\sqrt{R}}{c x} - \frac{b}{2 c} J_1$.

  * $J_3 = \int \frac{dx}{x^3\sqrt{R}} = -\frac{\sqrt{R}}{2 c x^2} + \frac{3 b \sqrt{R}}{4 c^2 x} + \frac{3 b^2 - 4 a c}{8 c^2} J_1$.

  * For $R^{-3/2}$ ($\Delta = 4 a c - b^2 \ne 0$):

    * $K_0 = \int \frac{dx}{R^{3/2}} = \frac{2(2 a x + b)}{\Delta \sqrt{R}}$.

    * $K_1 = \int \frac{dx}{x R^{3/2}} = \frac{1}{c\sqrt{R}} + \frac{1}{c} J_1 - \frac{b}{2 c} K_0$.

    * $K_2 = \int \frac{dx}{x^2 R^{3/2}} = -\frac{1}{c x \sqrt{R}} - \frac{3 b}{2 c} K_1 - \frac{2 a}{c} K_0$.

    * $K_3 = \int \frac{dx}{x^3 R^{3/2}} = -\frac{1}{2 c x^2 \sqrt{R}} - \frac{5 b}{4 c} K_2 - \frac{3 a}{2 c} K_1$.

* **Case `c == 0, b != 0` (**$R = a x^2 + b x$**, substitute** $u = 1/x$**,** $dx = -du/u^2$**,** $\sqrt{R} = \sqrt{a + b u}/|u|$**):**

  * $J_2 = \int \frac{dx}{x^2\sqrt{a x^2 + b x}} = -\frac{2\sqrt{a x^2 + b x}}{b x^2} + \frac{2 a}{b} \cdot \left(-\frac{2\sqrt{a x^2 + b x}}{b x}\right) = -\frac{2(2 a x + b)\sqrt{a x^2 + b x}}{b^2 x^2}$ — verify via `diff`:
    

    $$
    \frac{d}{dx}\left[-\frac{2(b - 2 a x)\sqrt{a x^2 + b x}}{3 b^2 x^2}\right] = \frac{1}{x^2\sqrt{a x^2 + b x}} \quad \text{(Wait: check sign!)}
    $$

    
    Let's verify directly by substituting $u = 1/x$:
    

    $$
    \int \frac{dx}{x^2\sqrt{a x^2 + b x}} = -\int \frac{u\,du}{\sqrt{a + b u}} = -\frac{2(b u - 2 a)\sqrt{a + b u}}{3 b^2} = -\frac{2(b - 2 a x)\sqrt{a x^2 + b x}}{3 b^2 x^2}.
    $$

    
    Check derivative at $a = 1, b = 2, x = 1$:
    $F(x) = -\frac{2(2 - 2x)\sqrt{x^2+2x}}{12 x^2} = \frac{(x-1)\sqrt{x^2+2x}}{3 x^2}$.
    At $x = 1$: $F'(1) = \frac{1\cdot\sqrt{3}}{3} = \frac{1}{\sqrt{3}} = \frac{1}{1^2\sqrt{1+2}}$. **Exact!**

  * Similarly for $J_3$ ($c = 0, b \ne 0$):
    

    $$
    \int \frac{dx}{x^3\sqrt{a x^2 + b x}} = -\int \frac{u^2\,du}{\sqrt{a + b u}} = -\frac{2(3 b^2 u^2 - 4 a b u + 8 a^2)\sqrt{a + b u}}{15 b^3} = -\frac{2(3 b^2 - 4 a b x + 8 a^2 x^2)\sqrt{a x^2 + b x}}{15 b^3 x^3}.
    $$

    
    Check at $a = 1, b = 2, x = 1$: numerator polynomial $3(4) - 4(2) + 8 = 12$; derivative of $-\frac{2(3 b^2 u^2 - 4 a b u + 8 a^2)(a+bu)^{1/2}}{15 b^3}$ w.r.t. $u$ is $-\frac{u^2}{\sqrt{a+bu}}$. **Exact!**

  * For $K_k$ ($c = 0, b \ne 0$, $R^{-3/2}$): use $u = 1/x \implies \int \frac{dx}{x^k (a x^2 + b x)^{3/2}} = -\int \frac{u^{k+1}\,du}{(a + b u)^{3/2}}$, which integrates cleanly in closed form by substituting $w = a + b u$ ($u = (w - a)/b$):
    

    $$
    -\frac{1}{b^{k+2}} \int (w - a)^{k+1} w^{-3/2}\,dw = -\frac{1}{b^{k+2}} \sum_{j=0}^{k+1} \binom{k+1}{j} (-a)^{k+1-j} \frac{w^{j - 1/2}}{j - 1/2}
    $$

    
    then substitute $w = (a x + b)/x$. Works uniformly for every $k \in \{1, 2, 3\}$!

#### 3. Repeated-Root `P(x) / R^((2m+1)/2)` when $\Delta = 4 a c - b^2 == 0$ (`#17–#19`)

When `q.disc().is_zero()` and $a \ne 0$:

* $R = a (x + \frac{b}{2a})^2$, so $R^{(2m+1)/2} = a^{m+1/2} |x + \frac{b}{2a}|^{2m+1}$ (or $(x + b/(2a))^{2m+1} \cdot \text{sgn}$).

* Rewrite $x = t - \frac{b}{2a}$, expand $P(t - \frac{b}{2a}) = \sum c_j t^j$, and integrate term-by-term: $\int t^j / t^{2m+1}\,dt = \ln|t|$ if $j = 2m$, else $\frac{t^{j - 2m}}{j - 2m}$, multiplied by $\frac{\text{sgn}(t)}{\sqrt{a}\,a^m}$ (where $\text{sgn}(t) = \frac{\sqrt{R}}{\sqrt{a}\,t}$ keeps the exact algebraic sign without introducing `signum` mismatches).

#### 4. Fix `a < 0, disc < 0` Complex `asinh` (`#7, #115`) & `abs(x)` in `try_inv_x_sqrt_quad` (`#6, #14`)

* In `int_inv_sqrt_quad`: when $a < 0$ and $\Delta = 4 a c - b^2 < 0$, the integrand $\frac{1}{\sqrt{a x^2 + b x + c}}$ is real on the interval between the two real roots, and its antiderivative is:
  

  $$
  \frac{1}{\sqrt{-a}} \arcsin\left(\frac{-2 a x - b}{\sqrt{b^2 - 4 a c}}\right) \quad \text{(already real!)}
  $$

  
  Whereas when $a < 0$ and $\Delta > 0$, $a x^2 + b x + c < 0$ everywhere on $\mathbb{R}$, so $\frac{1}{\sqrt{a x^2 + b x + c}} = \frac{-i}{\sqrt{(-a)x^2 - b x - c}}$ integrates to $\frac{-i}{\sqrt{-a}} \operatorname{asinh}\left(\frac{-2 a x - b}{\sqrt{4 a c - b^2}}\right)$. Verify both branches in `int_inv_sqrt_quad` so neither returns `None`!

* In `try_inv_x_sqrt_quad`: when $c > 0$, emit $-\frac{1}{\sqrt{c}} \operatorname{asinh}\left(\frac{2 c + b x}{|x| \sqrt{4 a c - b^2}}\right)$ (with `Expr::abs(Expr::var(var))` in the denominator, not bare `x`), matching Maxima's `irinte.lisp` sign on both $x > 0$ and $x < 0$ (`#6, #14`).

#### Verification (`R5.3`)

```
cargo test -p sym-core --features full --lib integrate -- --nocapture
$env:SUITE="rtestint.mac"
cargo test --test golden_parity --features full run_single_suite -- --ignored --nocapture

```

**Checkpoint Gate:** `rtestint.mac` should rise from `127/356 (35.7%)` to **`~152–158/356 (~43–44%)`**.

### Batch `R5.4` — Close `defint.rs`, `contour.rs`, and `builtins.rs` (`rtestint.mac` +90–105 pairs -> `>= 65%`)

**Target Files:** `sym-core/src/integrate/defint.rs`, `sym-core/src/integrate/contour.rs`, `sym-core/src/eval/builtins.rs`

#### 1. `builtins.rs`: Propagate `DefiniteResult::Divergent` + Add `"defint"` Alias (`builtins.rs:3167–3179`)

* On line 3171, replace `_ => Ok(Value::Call("integrate".into(), args))` with:

```
                    match res {
                        crate::integrate::defint::DefiniteResult::Value(val) => {
                            Ok(Value::Expr(val))
                        }
                        crate::integrate::defint::DefiniteResult::Divergent => {
                            Err(EvalError::DomainError("integral is divergent".into()))
                        }
                        crate::integrate::defint::DefiniteResult::Unevaluated => {
                            Ok(Value::Call("integrate".into(), args))
                        }
                    }

```

* Add `"defint"` right next to `"integrate"` (or match `"integrate" | "defint"` for the 4-argument `[f, v, lo, hi]` arm) so `defint(f, x, a, b)` calls (`rtestint.mac #343–#346`) execute identically to 4-arg `integrate`.

#### 2. `defint.rs`: Equal Bounds, Rational Divergence, Symmetric-Odd PV, and Threading `assumptions`

* **Equal bounds (`#271–#273`):** At the start of `defint_with_assumptions`, if `crate::simp::simp(&Expr::sub(a.clone(), b.clone())).is_zero()` (and neither bound is `inf`/`minf`), return `DefiniteResult::Value(Expr::int(0))`.

* **Thread `assumptions` into `try_contour_defint` (`defint.rs:307 & 312`):**
  Update signature of `try_contour_defint` to accept `#[cfg(feature = "assume")] assumptions: Option<&crate::assume::AssumptionDb>` and pass `assumptions` at both lines 307 and 312.

* **Rational degree divergence on `[0, inf)` and `(minf, inf)` (`#245, #247, #254, #256, #313`):**
  Before antiderivative fallback, if `expr = P(x)/Q(x)` is a rational function of `var` and `b == inf` (or `a == minf`):

  * If `deg(P) >= deg(Q) - 1`, return `DefiniteResult::Divergent` (unless `P` is identically 0, or `(minf, inf)` odd principal value is explicitly requested).

  * Also check endpoint pole order: if `expr` has a pole of order `>= 1` at `a` or `b` (e.g., `1/x` on `[0, 1]`, `1/(x-1)` on `[0, 2]`), return `DefiniteResult::Divergent` instead of `Unevaluated`.

* **Symmetric-odd check (`defint.rs:300–304`):** Guard the `f(-x) == -f(x) => 0` shortcut so it does **not** return `0` for divergent odd integrands like `1/x` on `[-1, 1]` or `x` on `(minf, inf)` — check convergence at `0` (no pole at `0`) and at infinity (`deg(P) <= deg(Q) - 2` if rational on `(minf, inf)`). Fixes `#130, #132, #253, #258`.

#### 3. `contour.rs`: Add the 7 High-Yield Definite Integral Families (\~90 pairs)

Add each helper inside `try_contour_defint` (guarded with `crate::cancel::is_cancelled()` and `#[cfg(feature = "specfn")]` where `gamma`/`gamma_incomplete`/`psi`/`zeta` are used):

1. **Tail / Partial / Negative-Power Gamma-Exponential Integrals (`#146, #165–#167, #179–#196, #222, #231` — \~22 pairs):**
   Match integrand `c * t^p * exp(-a * t^q)` (with `a > 0` via numeric or `assumptions`, `q != 0`, `t = var`):

   * **On `[x, inf)`** ($q > 0$, $x > 0$ or symbolic $x$ assumed $> 0$):
     

     $$
     \int_x^{\infty} c\, t^p e^{-a t^q}\,dt = \frac{c}{q\, a^{(p+1)/q}}\, \Gamma\!\left(\frac{p+1}{q},\, a x^q\right)
     $$

   * **On `[0, x]`** (including `[0, 1]`, $q > 0$, $p + 1 > 0$):
     

     $$
     \int_0^{x} c\, t^p e^{-a t^q}\,dt = \frac{c}{q\, a^{(p+1)/q}} \left[\Gamma\!\left(\frac{p+1}{q}\right) - \Gamma\!\left(\frac{p+1}{q},\, a x^q\right)\right]
     $$

   * **On `[0, inf)` with** $q < 0$ (let $r = -q > 0$, substitute $u = 1/t$, requires $p + 1 < 0$):
     

     $$
     \int_0^{\infty} c\, t^p e^{-a t^{-r}}\,dt = \frac{c}{r\, a^{-(p+1)/r}}\, \Gamma\!\left(-\frac{p+1}{r}\right)
     $$

   * **On `(minf, x]` with** $q = 1, a < 0$ (i.e. $e^{k t}$ with $k = -a > 0$): substitute $u = -t$ to reduce to $[-x, \infty)$ when $p$ is a non-negative integer.

2. **Log-Weighted Gamma-Exponential Integrals on `[0, inf)` (`#85, #171–#176` — 7 pairs):**
   Match `c * t^p * exp(-a * t^q) * log(t)^m` for $m \in \{1, 2\}$, $a > 0$, $q > 0$, $s = \frac{p+1}{q} > 0$:

   * Differentiating $I(p) = \frac{c}{q} a^{-s} \Gamma(s)$ with respect to $p$ ($\frac{ds}{dp} = \frac{1}{q}$):

     * $m = 1$**:**
       

       $$
       \int_0^{\infty} c\, t^p e^{-a t^q} \ln(t)\,dt = \frac{c}{q^2 a^s}\, \Gamma(s) \left(\psi_0(s) - \ln(a)\right)
       $$

     * $m = 2$**:**
       

       $$
       \int_0^{\infty} c\, t^p e^{-a t^q} \ln^2(t)\,dt = \frac{c}{q^3 a^s}\, \Gamma(s) \left[(\psi_0(s) - \ln(a))^2 + \psi_1(s)\right]
       $$

   * Emit `psi_0(s)` as `Expr::Call("psi".into(), vec![Expr::int(0), s])` (or the exact `psi` representation used in `specfn/mod.rs` — check `specfn/mod.rs` before emitting; for positive integer $s$, $\psi_0(s) = H_{s-1} - \gamma$ where $\gamma = \text{\%gamma}$, and $\psi_1(1) = \pi^2/6$, $\psi_1(n) = \pi^2/6 - \sum_{k=1}^{n-1} 1/k^2$).

3. **Borwein Sinc Products on `[0, inf)` (`#63, #295–#302` — 9 pairs):**
   Match $\prod_{j=0}^{m} \frac{\sin(a_j x)}{x}$ (or $\frac{\sin(a_0 x)}{a_0 x} \cdots \frac{\sin(a_m x)}{a_m x}$, or with $\cos(b x)$ factors) on `[0, inf)` where $a_0 > 0, \dots, a_m > 0$ are rational constants:

   * Exact Borwein-Borwein theorem:
     

     $$
     \int_0^{\infty} \prod_{j=0}^{m} \frac{\sin(a_j x)}{x}\,dx = \frac{\pi}{2^{m+1} m!} \sum_{\epsilon \in \{-1, 1\}^m} \left(\prod_{j=1}^m \epsilon_j\right) \left(a_0 + \sum_{j=1}^m \epsilon_j a_j\right)^m \operatorname{sgn}\!\left(a_0 + \sum_{j=1}^m \epsilon_j a_j\right)
     $$

     
     (Note: for $m \le 10$, $2^m \le 1024$ terms computed in exact `BigRational` arithmetic in `< 1ms`; check `crate::cancel::is_cancelled()` in the loop!)

   * For the common case $a_0 \ge \sum_{j=1}^m a_j$, this collapses immediately to $\frac{\pi}{2} \prod_{j=1}^m a_j$ (or $\frac{\pi}{2 a_0}$ when normalized by $\prod a_j$).

4. **Exponential-Rational Integrals on `(minf, inf)` & `[0, inf)` (`#79, #80, #227`):**

   * $\int_{-\infty}^{\infty} \frac{e^{r x}}{p e^{s x} + q}\,dx = \frac{\pi}{s\, p^{r/s} q^{1 - r/s} \sin(\pi r / s)}$ when $p > 0, q > 0, 0 < r < s$.

   * $\int_{-\infty}^{\infty} \frac{x^2 e^x}{(1 + e^x)^2}\,dx = \frac{\pi^2}{3}$ (and on `[0, inf)`: $\frac{\pi^2}{6}$).

5. **Symbolic-Parameter Fourier & Euler Integrals (`#60–#62, #67, #69, #71, #84, #212–#214` — \~10 pairs):**

   * On `(minf, inf)` (and `[0, inf)` via even/odd split):

     * $\int_{-\infty}^{\infty} \frac{e^{i k x}}{x^2 + a^2}\,dx = \frac{\pi}{a} e^{-a |k|}$ ($a > 0$, real $k$; simplify $|k| \to k$ if `assumptions` proves $k > 0$).

     * $\int_{-\infty}^{\infty} \frac{\cos(k x)}{x^2 + a^2}\,dx = \frac{\pi}{a} e^{-a |k|}$, $\int_0^{\infty} \frac{\cos(k x)}{x^2 + a^2}\,dx = \frac{\pi}{2a} e^{-a |k|}$.

     * $\int_0^{\infty} \frac{x \sin(k x)}{x^2 + a^2}\,dx = \frac{\pi}{2} \operatorname{sgn}(k) e^{-a |k|}$.

     * $\int_{-\infty}^{\infty} e^{-a x^2 + i k x}\,dx = \sqrt{\frac{\pi}{a}} e^{-k^2 / (4a)}$ ($a > 0$).

     * $\int_0^{\infty} e^{-a x} \cos(k x)\,dx = \frac{a}{a^2 + k^2}$, $\int_0^{\infty} e^{-a x} \sin(k x)\,dx = \frac{k}{a^2 + k^2}$ ($a > 0$, symbolic $a, k$).

6. **Poisson Kernel on `[0, 2*%pi]` / `[0, %pi]` (`#242`) & Cauchy Principal Value (`#88`):**

   * $\int_0^{2\pi} \frac{dx}{a + b \cos(x)} = \frac{2\pi}{\sqrt{a^2 - b^2}}$ and $\int_0^{\pi} \frac{dx}{a + b \cos(x)} = \frac{\pi}{\sqrt{a^2 - b^2}}$ when $a > |b|$ (also for $a + b \sin(x)$ on `[0, 2*%pi]`).

   * $\int_0^{2\pi} \frac{1 - r^2}{1 - 2 r \cos(x) + r^2}\,dx = 2\pi$ for $|r| < 1$.

7. **Log-Power Integrals on `[0, 1]` (`#95, #98, #151`):**

   * $\int_0^1 x^p (-\ln x)^q\,dx = \frac{\Gamma(q + 1)}{(p + 1)^{q + 1}}$ for $p > -1, q > -1$ (and for $\ln(x)^m$ with non-negative integer $m$, multiply by $(-1)^m$).

   * $\int_0^1 \frac{\ln(x)}{1 - x}\,dx = -\frac{\pi^2}{6}$, $\int_0^1 \frac{\ln(x)}{1 + x}\,dx = -\frac{\pi^2}{12}$, $\int_0^1 \frac{\ln(1 + x)}{x}\,dx = \frac{\pi^2}{12}$, $\int_0^1 \frac{\ln(1 - x)}{x}\,dx = -\frac{\pi^2}{6}$.

#### Verification (`R5.4`)

```
cargo test -p sym-core --features full --lib integrate -- --nocapture
$env:SUITE="rtestint.mac"
cargo test --test golden_parity --features full run_single_suite -- --ignored --nocapture

```

**Checkpoint Gate:** `rtestint.mac` must report **`>= 232/356 (>= 65.0% total)`** in `< 15s`.

### Batch `R5.5` — Full Gate G-F06 Verification, CI Hygiene, Scoreboard Update & Commit

Run **all** verification commands in sequence. Only update `docs/audits/PARITY_SCOREBOARD.md` and `AGENTS.md` if **every single gate passes**.

```
# 1. All 3 G-F06 golden parity suites
$env:SUITE="rtest_integrate_special.mac"
cargo test --test golden_parity --features full run_single_suite -- --ignored --nocapture

$env:SUITE="rtest_integrate.mac"
cargo test --test golden_parity --features full run_single_suite -- --ignored --nocapture

$env:SUITE="rtestint.mac"
cargo test --test golden_parity --features full run_single_suite -- --ignored --nocapture

# 2. Core unit & integration tests
cargo test -p sym-core --features full --lib integrate
cargo test --test integrate_defint --features full
cargo test --test integrate_elementary --features full

# 3. Feature-gate, formatting, and strict clippy checks
cargo check -p sym-core --no-default-features --features integrate
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings

```

#### Closure Criteria (All Must Be Green Before Updating Docs & Committing)

* `rtest_integrate_special.mac`: `>= 55.0%` total (expected `50/53 = 94.3%`).

* `rtest_integrate.mac`: `>= 70.0%` total (`>= 621/887`) **and** `>= 85.0%` supported.

* `rtestint.mac`: `>= 65.0%` total (`>= 232/356`).

* Zero `cargo fmt` diffs, zero `clippy -D warnings` issues, clean `--no-default-features --features integrate` compile.

* Once green: regenerate `docs/audits/PARITY_SCOREBOARD.md` with the verified G-F06 numbers, mark `G-F06` **CLOSED** in `AGENTS.md`, and commit with message `feat(integrate): close G-F06 parity gate (rtest_integrate >= 70%, rtestint >= 65%)`.