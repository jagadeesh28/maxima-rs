# Phase F03 Remediation & Gate G-F03 Instructions (Gemini Helium Medium)

**Target Model:** Gemini Helium Medium (Antigravity)  
**Objective:** Resolve all CRITICAL, HIGH, and MEDIUM findings from the Post-F03 exhaustive audit and pass **Gate G-F03** across all **9 upstream Maxima 5.50.0 suites**, with full CI feature-matrix, lint, and ADR compliance.

---

## 0. Operating Rules (Read Before Executing)

1. **Execute strictly in batch order (`Batch 0` -> `Batch 10`).** Do not skip ahead or combine batches.
2. **Never mask failures as `Unsupported`.** Do not add skip rules, loosen test tolerances, `#[ignore]` tests, or lower gate thresholds.
3. **Iterate on one suite at a time** using `SUITE=<name>` before running the full 9-suite gate:
   ```bash
   SUITE=rtest_trig cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
   ```
4. **Stop-and-Report Rule:** If a batch gate fails after **3 focused fix attempts**, stop, print the exact failing pairs (`input`, `expected`, `actual`), and report the blocker instead of hacking around it.
5. **No production `.unwrap()` or `.expect()`.** Use typed `Result` / `Option` handling everywhere outside `#[cfg(test)]`.
6. **Zero external env vars in `maxima-web`.** Configuration stays strictly CLI flags + TOML.

---

## 1. Current Telemetry Baseline & G-F03 Target Thresholds

`complete_1to1_parity_plan.md` defines **9 suites** for `G-F03` (including `rtest_round.mac` and `rtest_diff_invtrig.mac`). All 9 are mandatory:

| Suite | G-F03 Target | Legacy `execute_cas` | Routed to `Session` | After Batch 0 Patch | Remaining Gap |
| :--- | :---: | :---: | :---: | :---: | :--- |
| `rtest_atan2.mac` | `>= 80%` | 43.0% | 73.4% | **86.1% PASS** | 0 pairs (keep green) |
| `rtest_sqdnst.mac` | `>= 85%` | 7.7% | 69.2% | **100.0% PASS** | 0 pairs (keep green) |
| `rtest_diff_invtrig.mac` | `>= 85%` | 27.3% | HANG (pair 17) | HANG (pair 17) | Fix hang + invtrig derivs |
| `rtest_abs.mac` | `>= 75%` | 51.9% | 63.0% | 68.2% | ~11 pairs |
| `rtest_great.mac` | `>= 90%` | 22.6% | 54.8% | 51.6% | ~12 pairs |
| `rtest_trig.mac` | `>= 85%` | 51.3% | 65.8% | 67.9% | ~32 pairs |
| `rtest_round.mac` | `>= 80%` | 12.9% | 47.5% | 47.5% | ~33 pairs |
| `rtest_rules.mac` | `>= 65%` | 5.0% | 36.1% | 36.1% | ~70 pairs |
| `rtest_sqrt.mac` | `>= 70%` | 15.8% | 16.5% | 36.1% (~47s) | ~108 pairs + speed |

---

## Batch 0 — Apply Verified Baseline Patch (`claude_g-f03-verified-fixes.patch`)

**What this patch already fixes (do not re-apply manually):**
- Fixes evaluator scope-frame leak in `sym-core/src/eval/control.rs` (`while env.stack.len() > frames { env.pop_frame(); }`).
- Wires `simp_with_ctx` into `eval_stmt` for `Value::Expr` (with `<= 200` node cap).
- Fixes `simp_add` / `simp_mul_div` like-term grouping in `sym-core/src/simp/mod.rs` to check structural equality `*b == base`.
- Wires 11 CAS builtins (`realpart`, `imagpart`, `rectform`, `conjugate`, `cabs`, `carg`, `trigreduce`, `trigsimp`, `trigexpand`, `exponentialize`, `demoivre`) with list-threading in `sym-core/src/eval/builtins.rs`.
- Adds `eval_with_deadline` (10s watchdog) and `phase_f03_parity_gates` (9 suites + `SUITE=` filter) in `tests/integration/golden_parity.rs`.

### Steps
1. Place `claude_g-f03-verified-fixes.patch` at the repository root and apply it:
   ```bash
   git apply --check claude_g-f03-verified-fixes.patch
   git apply claude_g-f03-verified-fixes.patch
   ```
2. Verify the two already-passing suites:
   ```bash
   SUITE=rtest_atan2 cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
   SUITE=rtest_sqdnst cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
   ```

**Batch 0 Passing Gate:** `rtest_atan2` >= 80% and `rtest_sqdnst` >= 85%.

---

## Batch 1 — CI Feature Matrix, MSRV, Soundness Fixes & Unified `SimpFlags`

### 1.1 Fix `maxima-rs` Feature Matrix & Prelude Exports
- **File:** `maxima-rs/Cargo.toml`
  - Add missing features `pattern` and `eval` and include them in `full`:
    ```toml
    pattern = ["sym-core/pattern"]
    eval = ["sym-core/eval"]
    ```
    Add `"pattern"` and `"eval"` to the `full = [...]` feature list.
- **File:** `maxima-rs/src/prelude.rs`
  - Re-export the F02/F03 modules behind their feature gates:
    ```rust
    pub use sym_core::simp;
    #[cfg(feature = "pattern")]
    pub use sym_core::pattern;
    #[cfg(feature = "eval")]
    pub use sym_core::eval;
    ```
- **File:** `sym-core/Cargo.toml`
  - Verify `pattern` compiles in isolation (`cargo build -p sym-core --no-default-features --features pattern`). If `pattern` uses `parser` or `assume` items, declare `pattern = ["parser", "assume"]`.

### 1.2 Fix Declared MSRV Compatibility (`transform/laplace.rs:183` & `Cargo.toml:8`)
- **File:** `sym-core/src/transform/laplace.rs` (around line 183)
  - Replace the `if let` match guard (which fails on Rust < 1.95) with a standard nested `if let` inside the match arm, OR update `Cargo.toml` line 8 `rust-version` to match the CI toolchain (`"1.96"`). Prefer fixing the `if let` guard first so older toolchains build cleanly:
    ```rust
    // Instead of: Pat if let Some(x) = expr => { ... }
    Pat => {
        if let Some(x) = expr {
            // existing body
        } else {
            // fallback arm body
        }
    }
    ```

### 1.3 Fix Unsound `exp(ln(0)) -> 0` in `sym-core/src/simp/mod.rs`
- **File:** `sym-core/src/simp/mod.rs` (around lines 137–145, `Expr::Exp` match arm)
- **Defect:** Unconditionally rewrites `exp(ln(inner))` to `inner`, turning singular `exp(ln(0))` into `0`.
- **Target Fix:** Guard the reduction so `inner` cannot be zero:
  ```rust
  Expr::Exp(inner) => {
      let s = simp_inner(inner, ctx);
      match &s {
          Expr::Ln(arg) if !is_known_zero(arg) => (**arg).clone(),
          Expr::Const(r) if r.is_zero() => Expr::one(),
          _ => Expr::Exp(Box::new(s)),
      }
  }
  ```
  where `is_known_zero(e: &Expr) -> bool` returns `true` for `Expr::Const(r)` when `r.is_zero()` (and `Expr::Float(f)` when `f == 0.0`). Add a unit test asserting `simp(exp(ln(0)))` does **not** return `0`.

### 1.4 Fix `cmp_great` Strict Weak Ordering Invariant
- **File:** `sym-core/src/simp/great.rs` (around line 213)
- **Invariant:** `cmp_great(a, b) == Ordering::Equal` **MUST** imply `a == b` structurally.
- **Defect:** Comparing products/powers/radicals with differing numeric coefficients inside the base (e.g., `sqrt(2*x)` vs `sqrt(3*x)`) currently returns `Ordering::Equal`.
- **Target Fix:** Whenever two expressions compare equal by their primary Maxima `great` keys (base, exponent, factor list), fall through to a deterministic structural tie-breaker (comparing exact coefficient/constant values, then variant discriminant and recursive children) so `cmp_great(a, b) == Equal <=> a == b`.
- **Add Test:** In `sym-core/src/simp/great.rs` (and `tests/proptest/`), add tests for:
  - `cmp_great(&sqrt(2*x), &sqrt(3*x)) != Ordering::Equal`
  - Antisymmetry: `cmp_great(a, b) == cmp_great(b, a).reverse()`
  - Transitivity and reflexivity across random `Expr` trees.

### 1.5 Unify `SimpFlags` & Propagate Flags in `eval::Env::simp_ctx()`
- **Files:** `sym-core/src/rules/mod.rs`, `sym-core/src/simp/mod.rs`, `sym-core/src/eval/env.rs`, `sym-core/src/eval/control.rs`
- **Target Fix:**
  1. Keep one canonical definition of `DomainMode`, `RadExpandMode`, `LogExpandMode`, `TrigInversesMode`, and `SimpFlags` (in `sym-core/src/simp/flags.rs` or `sym-core/src/simp/mod.rs`) and re-export it from `rules/mod.rs` (removing the duplicate enum definitions).
  2. Add fields `domain`, `radexpand`, `logexpand`, `triginverses`, `listarith`, `piargs`, `iargs`, `halfangles` to `eval::Env` (handling Maxima assignments like `domain: complex`, `radexpand: all`, `triginverses: all`, `simp: false`).
  3. Update `Env::simp_ctx()` to populate `SimpContext` from those live `Env` fields.
  4. In `eval_stmt` (`sym-core/src/eval/control.rs`), skip `simp_with_ctx` when `env.simp == false` (respecting `simp: false` in `rtest_great` and `rtest_rules`).

### Batch 1 Passing Gate
```bash
cargo build -p sym-core --no-default-features --features pattern
cargo build -p sym-core --no-default-features --features eval
cargo build -p maxima-rs --no-default-features --features pattern
cargo build -p maxima-rs --no-default-features --features eval
cargo build --workspace --all-features
cargo test -p sym-core --all-features
```

---

## Batch 2 — Unblock `rtest_diff_invtrig.mac` (Fix Pair 17 Hang -> `>= 85%`)

### 2.1 Root Cause of Pair 17 Hang
Pair 17 evaluates:
```maxima
diff(acsch(x + %i*y), x, 2) + diff(acsch(x + %i*y), y, 2);
```
Repeated symbolic differentiation (`n >= 2`) of nested inverse hyperbolic/trig functions produces exponentially large unsimplified quotient/radical trees that stall `simp_with_ctx` or `ratsimp`.

### 2.2 Verbatim Fixes
1. **File:** `sym-core/src/eval/builtins.rs` (in `diff` builtin implementation)
   - Simplify between each derivative order step and poll `crate::cancel::is_cancelled()`:
     ```rust
     let mut current = expr;
     for _ in 0..order {
         if crate::cancel::is_cancelled() {
             return Err(EvalError::Cancelled);
         }
         current = crate::diff::diff(&current, &var);
         current = crate::simp::simp_with_ctx(&current, &env.simp_ctx());
     }
     ```
2. **File:** `sym-core/src/diff.rs`
   - Verify all 12 inverse trig & inverse hyperbolic derivative formulas match Maxima 5.50.0 (`comm2.lisp` / `trigi.lisp`) exactly:
     - `d/du asin(u) = 1 / sqrt(1 - u^2)`
     - `d/du acos(u) = -1 / sqrt(1 - u^2)`
     - `d/du atan(u) = 1 / (1 + u^2)`
     - `d/du acot(u) = -1 / (1 + u^2)`
     - `d/du asec(u) = 1 / (u * sqrt(u^2 - 1))` (check Maxima's exact sign/abs convention in `References/maxima-5.50.0/tests/rtest_diff_invtrig.mac`)
     - `d/du acsc(u) = -1 / (u * sqrt(u^2 - 1))`
     - `d/du asinh(u) = 1 / sqrt(u^2 + 1)`
     - `d/du acosh(u) = 1 / (sqrt(u - 1) * sqrt(u + 1))`
     - `d/du atanh(u) = 1 / (1 - u^2)`
     - `d/du acoth(u) = 1 / (1 - u^2)`
     - `d/du asech(u) = -1 / (u * sqrt(1 - u^2))` (or `-1 / (u * sqrt(1 - u) * sqrt(1 + u))` — check `rtest_diff_invtrig.mac`!)
     - `d/du acsch(u) = -1 / (u^2 * sqrt(1/u^2 + 1))` (check `rtest_diff_invtrig.mac`!)
     - `d/dx atan2(y, x) = (x * dy - y * dx) / (x^2 + y^2)`
   - Notice: for `acsch(x + %i*y)`, because it is holomorphic in `z = x + %i*y`, `d^2/dx^2 f(z) + d^2/dy^2 f(z) = f''(z) + i^2 * f''(z) = 0`. Once `i^2 = -1` cancels `f''(z) - f''(z) = 0` inside `simp_add`, Pair 17 finishes in milliseconds! Ensure `simp_mul` folds `(%i)^2 -> -1` cleanly before `simp_add` collects like terms.

### Batch 2 Passing Gate
```bash
SUITE=rtest_diff_invtrig cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_diff_invtrig.mac >= 85%` and completes in `< 5s`.

---

## Batch 3 — Complete `rtest_round.mac` (`47.5% -> >= 80%`)

### 3.1 Pre-Decoded Maxima Semantics (`nummod.lisp`)
- **`round(x)`** — Round to nearest integer; **halfway ties round to nearest EVEN integer** (banker's rounding):
  - `round(1/2) = 0`, `round(3/2) = 2`, `round(-1/2) = 0`, `round(-3/2) = -2`, `round(5/2) = 2`, `round(7/2) = 4`.
- **`truncate(x)`** — Round toward zero:
  - `truncate(3/2) = 1`, `truncate(-3/2) = -1`, `truncate(0) = 0`.
- **Symbolic & Assumption Rules (both `round` and `truncate`):**
  1. **Exact rational / integer:** compute using exact `BigInt` arithmetic (never cast large `BigInt` through `f64`).
  2. **Numeric constant expression** (no free variables, e.g. `sqrt(2)`, `%pi`, `%e`, `log(5)`, `cos(1)`):
     - Evaluate to `f64` via `eval_float`.
     - **Boundary guard (`1e-9`):** For `round(x)`, if `(val - 0.5).fract().abs() < 1e-9`, do **not** trust `f64` alone — leave symbolic (or refine with `bfloat`). For `truncate(x)`, if `(val - val.round()).abs() < 1e-9` and `x` is not proven exact integer, leave symbolic.
     - Otherwise return exact integer `Expr::Const(BigRational::from_integer(...))`.
  3. **Infinitesimals & infinities:**
     - `round(zeroa) = 0`, `round(zerob) = 0`, `truncate(zeroa) = 0`, `truncate(zerob) = 0`.
     - `round(inf) = inf`, `round(minf) = minf`, `round(ind) = ind`, `round(und) = und` (same for `truncate`).
  4. **Integer assumptions (`declare(n, integer)`):**
     - `round(n) = n`, `truncate(n) = n`.
     - `round(n + x) = n + round(x)` when `n` is proven integer.
  5. **Idempotence & Symmetry:**
     - `round(round(x)) = round(x)`, `round(floor(x)) = floor(x)`, `round(ceiling(x)) = ceiling(x)`, `round(truncate(x)) = truncate(x)`.
     - `round(-x) = -round(x)` (odd function — normalize negated argument).
     - `truncate(-x) = -truncate(x)` (odd function).
     - `truncate(truncate(x)) = truncate(x)`.
  6. **List-threading:** When `env.listarith` is true, `round([a, b]) = [round(a), round(b)]` and `truncate([a, b]) = [truncate(a), truncate(b)]`.

### 3.2 Implementation Target
- **File:** `sym-core/src/eval/builtins.rs` (around line 1311) and `sym-core/src/simp/mod.rs` (so nested `round(...)` inside algebraic expressions simplifies too).

### Batch 3 Passing Gate
```bash
SUITE=rtest_round cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_round.mac >= 80%`.

---

## Batch 4 — Complete `rtest_great.mac` (`51.6% -> >= 90%`)

### 4.1 Diagnostic Step First
Run `SUITE=rtest_great cargo test --test golden_parity phase_f03_parity_gates -- --nocapture` and inspect the ~12 failing pairs directly against `References/maxima-5.50.0/tests/rtest_great.mac` and `References/maxima-5.50.0/src/simp.lisp` (`great`, `ordfn`, `ordmexpt`).

### 4.2 Key Upstream `great` Rules to Verify in `sym-core/src/simp/great.rs`
1. **Atom hierarchy:** Numbers < Constants (`%e`, `%pi`, `%i`, `true`, `false`) < Variables (lexicographic) < Compound expressions.
2. **Power comparison (`ordmexpt`):** Compare base first; if bases are equal, compare exponents (`x^2` > `x`, `x^a` > `x^b` iff `great(a, b)`). Comparing `x^n` vs `y`: compare `x` vs `y` first; if `x == y`, compare `n` vs `1`.
3. **Products & Sums:** Compare factors/terms from the **most significant (rightmost/greatest)** element backward (reverse lexicographic order on sorted factors).
4. **Function calls & Special functions:** Compare function name, then argument list element-by-element.
5. **Builtins in `eval/builtins.rs`:** Ensure `orderlessp(a, b)` returns `cmp_great(a, b) == Ordering::Less`, `ordergreatp(a, b)` returns `cmp_great(a, b) == Ordering::Greater`, and `sort(list)` / `sort(list, pred)` uses `cmp_great` by default.

### Batch 4 Passing Gate
```bash
SUITE=rtest_great cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_great.mac >= 90%`.

---

## Batch 5 — Complete `rtest_abs.mac` (`68.2% -> >= 75%`)

### 5.1 Diagnostic & Targeted Rules (`sym-core/src/simp/mod.rs` & `sym-core/src/eval/builtins.rs`)
Inspect the ~11 failing pairs from `SUITE=rtest_abs` and implement the missing rules in `simp_abs` / `eval_abs`:
1. **Assumptions integration:** Query `ctx.assumptions` via `sign`/`csign`:
   - `Sign::Pos | Sign::Pz` -> `x`
   - `Sign::Neg | Sign::Nz` -> `-x`
   - `Sign::Zero` -> `0`
2. **Multiplicative & power splitting:**
   - `abs(a * b) -> abs(a) * abs(b)`
   - `abs(a^n) -> abs(a)^n` when `n` is an integer or `a` is real
   - `abs(a^(2*k)) -> a^(2*k)` when `a` is real and `2*k` is an even integer
3. **Complex & exponential identities:**
   - `abs(%i) -> 1`, `abs(-x) -> abs(x)`, `abs(abs(x)) -> abs(x)`
   - `abs(exp(x)) -> exp(realpart(x))` (and `exp(x)` when `x` is real)
   - `abs(x + %i*y) -> sqrt(x^2 + y^2)` when `x, y` are real (and not declared `complex`)
   - Respect `declare(z, complex)`: `abs(z^2)` does **not** collapse to `z^2`.
4. **List-threading:** `abs([a, b]) -> [abs(a), abs(b)]`, `signum([a, b]) -> [signum(a), signum(b)]`.

### Batch 5 Passing Gate
```bash
SUITE=rtest_abs cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_abs.mac >= 75%`.

---

## Batch 6 — Complete `rtest_trig.mac` (`67.9% -> >= 85%`)

### 6.1 Wire Remaining Missing Builtins & `listarith` Threading
- **File:** `sym-core/src/eval/builtins.rs`
  - Add missing CAS dispatch entries: `polarform`, `trigrat`, `bfloat`, `ratsubst`, `limit`, `taylor`, `ode2`.
  - Add a shared helper `thread_unary_list(env, arg, f)` so when `env.listarith` is true and `arg` is `Value::List(items)`, unary math builtins (`sin`, `cos`, `tan`, `cot`, `sec`, `csc`, `sinh`, `cosh`, `tanh`, `coth`, `sech`, `csch`, `asin`, `acos`, `atan`, `acot`, `asec`, `acsc`, `asinh`, `acosh`, `atanh`, `acoth`, `asech`, `acsch`, `exp`, `log`, `ln`, `sqrt`, `abs`, `signum`, `floor`, `ceiling`, `round`, `truncate`) map element-wise over lists.

### 6.2 Complete Trig & Inverse-Trig Simplification (`sym-core/src/simp/trig.rs`)
Run `SUITE=rtest_trig` and inspect the ~32 failing pairs. Focus on:
1. **Special `%pi` multiples (`%piargs: true`):** Reduce `k * %pi / n` for `n in {1, 2, 3, 4, 6}` (and `8`, `12` if tested) by normalizing `k mod (2*n)` first, handling negative angles via parity (`sin(-x) = -sin(x)`, `cos(-x) = cos(x)`, `tan(-x) = -tan(x)`).
2. **Imaginary arguments (`%iargs: true`):**
   - `sin(%i*x) -> %i*sinh(x)`, `cos(%i*x) -> cosh(x)`, `tan(%i*x) -> %i*tanh(x)`
   - `sinh(%i*x) -> %i*sin(x)`, `cosh(%i*x) -> cos(x)`, `tanh(%i*x) -> %i*tan(x)`
3. **Inverse trig flags (`triginverses`):**
   - `all`: `asin(sin(x)) -> x`, `acos(cos(x)) -> x`, `atan(tan(x)) -> x`
   - `true`: `sin(asin(x)) -> x`, `cos(acos(x)) -> x`, `tan(atan(x)) -> x`, etc.
   - `false`: suppress inverse cancellation.
4. **Special values of inverse trig/hyperbolic:** `asin(0)=0`, `asin(1/2)=%pi/6`, `asin(1/sqrt(2))=%pi/4`, `asin(sqrt(3)/2)=%pi/3`, `asin(1)=%pi/2`, and corresponding `acos`, `atan`, `asinh`, `acosh`, `atanh` values.
5. **Half-angle & `trigexpand`/`trigreduce`/`trigsimp`:** Verify `halfangles: true` (`sin(x/2)`, `cos(x/2)`) and Pythagorean reductions (`sin(x)^2 + cos(x)^2 -> 1`, `cosh(x)^2 - sinh(x)^2 -> 1`).

### Batch 6 Passing Gate
```bash
SUITE=rtest_trig cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_trig.mac >= 85%`.

---

## Batch 7 — Complete `rtest_sqrt.mac` (`36.1% -> >= 70%`) & Fix Performance

### 7.1 Direct Complex `f64` Evaluator for `float(...)` & `float(rectform(...))`
**Why:** ~152 failures in `rtest_sqrt.mac` (and ~47s runtime) come from `float(rectform(expr))` on constant nested radicals/powers blowing up symbolically.
- **File:** `sym-core/src/complex/mod.rs` (or `sym-core/src/eval/builtins.rs`)
- Add `pub fn eval_complex_f64(expr: &Expr) -> Option<(f64, f64)>`:
  - Evaluates constant expressions directly in complex `f64` (`(re, im)`) using **principal branches**:
    - `Const(r)` -> `(r.to_f64()?, 0.0)`
    - `Pi` -> `(std::f64::consts::PI, 0.0)`, `E` -> `(std::f64::consts::E, 0.0)`, `I` -> `(0.0, 1.0)`
    - `Add`, `Sub`, `Mul`, `Div`, `Neg` -> standard complex arithmetic
    - `Sqrt(a)` -> `z = (r, i)`: `m = r.hypot(i)`, `re = ((m + r) / 2.0).max(0.0).sqrt()`, `im = ((m - r) / 2.0).max(0.0).sqrt().copysign(if i == 0.0 { 1.0 } else { i })`
    - `Pow(a, b)` -> `exp(b * ln(a))` where `ln(z) = (z.re.hypot(z.im).ln(), z.im.atan2(z.re))` (special-casing exact integer exponents for accuracy, and `a = (0,0)` returning `(0,0)` for `re(b) > 0`).
    - `Exp`, `Ln`, `Sin`, `Cos`, `Tan`, `Atan2`, `Abs` -> standard principal complex formulas.
    - Any `Var` or unsupported node -> `None` (fall back to symbolic).
- **Wire into `float` builtin (`sym-core/src/eval/builtins.rs`):**
  - If `eval_complex_f64(&expr)` returns `Some((re, im))` with both finite:
    - If `im.abs() < 1e-15 * re.abs().max(1.0)` -> return `Expr::Float(re)`
    - Else if `re.abs() < 1e-15 * im.abs().max(1.0)` -> return `Expr::Float(im) * Expr::I`
    - Else -> return `Expr::Float(re) + Expr::Float(im) * Expr::I`.
- **Add cancellation & node cap in `sym-core/src/complex/mod.rs` (`rectform`):**
  - Poll `crate::cancel::is_cancelled()` at entry of `rectform_inner` and bail out if `expr.node_count() > 2000`.

### 7.2 `radexpand` & `domain` Rules in `sym-core/src/simp/power.rs`
- Respect `ctx.flags.domain` (`Real` vs `Complex`) and `ctx.flags.radexpand` (`True`, `All`, `False`):
  - `sqrt(x^2)` / `(x^2)^(1/2)`:
    - `radexpand == All` -> `x`
    - `radexpand == True && domain == Real` -> `abs(x)` (further simplified via `assumptions`: `x` if `x >= 0`, `-x` if `x <= 0`)
    - `radexpand == False` or `domain == Complex` -> keep `(x^2)^(1/2)` unexpanded (unless `x` is proven non-negative real).
  - `(a * b)^(1/n)`:
    - Split out factors with known positive real sign (`a > 0` -> `a^(1/n) * b^(1/n)`).
    - Pull perfect integer `n`-th powers out of rational/integer constants (e.g., `sqrt(12) -> 2*sqrt(3)`, `sqrt(-4) -> 2*%i`).
  - Nested powers `(x^a)^b`:
    - Only multiply exponents `(x^a)^b -> x^(a*b)` when `b` is an integer, OR `x` is proven positive real, OR `radexpand == All`.

### Batch 7 Passing Gate
```bash
SUITE=rtest_sqrt cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_sqrt.mac >= 70%` and completes in `< 10s`.

---

## Batch 8 — Generic `Expr::Call` + Pattern Rule Engine (`rtest_rules.mac`: `36.1% -> >= 65%`)

### 8.1 Author `docs/adr/0016-generic-call-node.md`
Document the decision to add `Expr::Call(String, Vec<Expr>)` to `sym-core/src/expr.rs` for symbolic uninterpreted function applications (`f(x)`, `foo1(a, b)`) required by Maxima pattern matching (`tellsimp`, `defrule`, `defmatch`) and symbolic algebra, replacing the legacy `Expr::var("foo1(x)")` string-mangling fallback.

### 8.2 Add `Expr::Call(String, Vec<Expr>)` to `sym-core/src/expr.rs`
1. Add variant `Call(String, Vec<Expr>)` to `Expr`.
2. Update all exhaustive `match` arms across `sym-core/`:
   - `Display`: format as `"{name}({})"` with comma-separated args.
   - `node_count`: `1 + args.iter().map(Expr::node_count).sum::<usize>()`.
   - `subst_expr`: recursively substitute inside `args`.
   - `diff`: apply chain rule for single-arg or leave symbolic `Derivative` noun form.
   - `simp_inner`: recursively simplify each argument (`args.iter().map(|a| simp_inner(a, ctx)).collect()`).
   - `cmp_great`: compare `Call` name then `args` lexicographically.
   - `egraph` bridge (if active): opaque leaf or interned symbol so `egg` builds cleanly.
3. **File:** `sym-core/src/eval/builtins.rs` (lines 139–172)
   - Replace the `Expr::var(&format!("{name}(...)"))` fallback with `Expr::Call(name.to_string(), expr_args)`.

### 8.3 Wire `tellsimp`, `tellsimpafter`, `defmatch`, `defrule`, `remrule`, `matchdeclare`
1. **Custom Predicates (`sym-core/src/pattern/matchdeclare.rs`):**
   - Pass an optional evaluator callback (or `&mut Env`) into `matches_predicate`: when a `matchdeclare` predicate is a user-defined Maxima function or lambda (not a built-in predicate like `integerp`, `atom`, `numberp`, `freeof`), invoke it via the evaluator and treat `Value::Bool(true)` as match.
2. **Callable `defmatch` & `defrule` (`sym-core/src/eval/control.rs`):**
   - In `eval_call`, before falling back to `Expr::Call`, check:
     - If `name` is a registered `defmatch` in `env.pattern_db`: run the pattern matcher on the argument(s); on match, bind matched pattern variables in `env` and return the list of `[var = val, ...]` equations (or `Value::Bool(true)` if no pattern vars); on mismatch return `Value::Bool(false)`.
     - If `name` is a registered `defrule` in `env.pattern_db`: run the rule once on the argument; return the rewritten `Value::Expr` on match or `Value::Bool(false)` on mismatch.
3. **`tellsimp` & `tellsimpafter` Dispatch (`sym-core/src/eval/control.rs` & `sym-core/src/simp/mod.rs`):**
   - When `env.simp == true`, apply registered `tellsimp` rules before built-in simplification and `tellsimpafter` rules after built-in simplification, guarded by a recursion depth cap (`<= 32`) and `crate::cancel::is_cancelled()`.
   - Ensure `remrule(op, rulename)` and `remrule(op, all)` remove rules cleanly from `env.pattern_db`.
4. **Cancellation in `sym-core/src/pattern/rules.rs` (lines 452–486):**
   - Add `if crate::cancel::is_cancelled() { return expr.clone(); }` at the top of `apply_top_down_step`, `apply2_once`, and `apply_bottom_up_step` (used by `apply1`, `apply2`, `applyb1`).

### Batch 8 Passing Gate
```bash
SUITE=rtest_rules cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_rules.mac >= 65%`.

---

## Batch 9 — Golden Harness, Scoreboard Unification & Full G-F03 Gate

### 9.1 Fix `tests/integration/golden_parity.rs`
1. **Route F02 & F03 scoreboard suites through `run_eval_suite`:**
   - Ensure `rtest_round.mac` and `rtest_diff_invtrig.mac` are present in `SCOREBOARD_SUITES`.
   - Route the F02/F03 suites through the stateful `Session` evaluator (`run_eval_suite`) in the scoreboard runner so `PARITY_SCOREBOARD.md` reflects real F02/F03 parity rather than legacy `execute_cas`.
2. **Fail closed on missing `.mac` files:**
   - If `total_pairs == 0` in any gate test, panic with a clear message (`"Suite {name} loaded 0 pairs — check References/maxima-5.50.0/tests/"`).
3. **Deterministic legacy `egg` baseline:**
   - Raise the legacy e-graph `time_limit_secs` from `0.005` to `0.05` so baseline runs do not flake across CPU speeds.

### Batch 9 Passing Gate (Full 9-Suite G-F03)
```bash
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
```
**Required:** All 9 suites in `phase_f03_parity_gates` PASS simultaneously, and `phase_f02_parity_gates` stays green.

---

## Batch 10 — Safety Hardening, WebUI P6 Parity, ADR-0015 & Final Certification

### 10.1 Eliminate Production `.unwrap()` & Dead Code
- **Files:**
  - `maxima-web/src/service.rs` (lines 1095, 1099, 1321, 1731, 1792, 1839–1865): replace `.unwrap()` with `?`, `ok_or_else(...)`, or explicit match.
  - `sym-core/src/eval/` (17 production `.unwrap()` calls): replace with `Result` / `Option` propagation.
  - `sym-core/src/eval/builtins.rs:1905`: remove dead `#[allow(dead_code)] fn expr_to_i64` (or wire it into callers).
  - `maxima-web/src/main.rs:32–34`: log or handle the `Result` from `tokio::signal::ctrl_c().await` instead of `let _ = ...`.

### 10.2 Enforce Independent 64 KB `session_context` Cap (ADR-0014)
- **File:** `maxima-web/src/service.rs` (around line 2970)
- Check the serialized JSON byte size of `session_context` independently of the full request body limit; reject payloads `> 65_536` bytes with `400 Bad Request` / `413 Payload Too Large` and add a unit test.

### 10.3 Complete WebUI P6 `OPERATIONS` Parity
- **Files:** `maxima-web/src/app.rs` & `maxima-web/src/service.rs`
- Add `gamma_incomplete`, `binomial`, and `specfn` to `OPERATIONS` and wire their service dispatch, keeping `python3 scripts/verify_css_classes.py` at `Missing count: 0`.

### 10.4 Author `docs/adr/0015-pure-rust-maxima-eval-runtime.md`
- Document the feature-gated pure-Rust `eval` runtime (`sym-core/src/eval/`), reconciling `GLOSSARY.md` ("Core Mathematical Parity") and ADR-0009 (pure-Rust core, zero C/FFI).

### 10.5 Final Certification Checklist (All Must Pass)
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --all-features
cargo build --workspace --no-default-features
for feat in diff egraph cse codegen parser pipeline tensor poly integrate series limit solve cas bfloat matrix complex specfn transform assume pattern eval; do
  cargo build -p sym-core --no-default-features --features "$feat" || exit 1
  cargo build -p maxima-rs --no-default-features --features "$feat" || exit 1
done
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```
