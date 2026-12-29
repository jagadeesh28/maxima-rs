# `G-F03-remediation_plan_2.md` — Final 3-Suite Gate Closure Plan (Gemini Helium Medium)

**Target Model:** Gemini Helium Medium (Antigravity)  
**Verified Baseline (Commit `f33d6c8`):** All 10 items from `G-F03-remediation_plan_1.md` (`R1.1`–`R1.5`) are **100% implemented and verified** (`ADR-0015`, `ADR-0016`, `0` production `.unwrap()` calls, `ctrl_c` handled, `64 KB` cap, WebUI P6 `OPERATIONS` at `service.rs:865-890`, `clippy` 0 warnings, `verify_css_classes.py` 0 missing classes, `PARITY_SCOREBOARD.md` regenerated at `1751/4784`).

**Remaining Blocker:** `phase_f03_parity_gates` is at **6 / 9 suites passing**. Only **3 suites** remain below threshold:

| Suite | Current (`PARITY_SCOREBOARD.md`) | G-F03 Target | Exact Gap |
| :--- | :---: | :---: | :--- |
| `rtest_atan2.mac` | 68/79 (86.1%) | `>= 80%` | **PASS** (keep green) |
| `rtest_sqdnst.mac` | 13/13 (100.0%) | `>= 85%` | **PASS** (keep green) |
| `rtest_diff_invtrig.mac` | 22/22 (100.0%) | `>= 85%` | **PASS** (keep green) |
| `rtest_round.mac` | 81/101 (80.2%) | `>= 80%` | **PASS** (keep green) |
| `rtest_abs.mac` | 124/154 (80.5%) | `>= 75%` | **PASS** (keep green) |
| `rtest_great.mac` | 28/31 (90.3%) | `>= 90%` | **PASS** (keep green) |
| **`rtest_rules.mac`** | **142/241 (58.9%)** | `>= 65%` | **+15 pairs needed** (target `>= 157/241`) |
| **`rtest_trig.mac`** | **143/187 (76.5%)** | `>= 85%` | **+16 pairs needed** (target `>= 159/187`) |
| **`rtest_sqrt.mac`** | **167/316 (52.8%)** | `>= 70%` | **+55 pairs needed** (target `>= 222/316`) + 32s runtime |

Execute strictly in micro-batch order (`R2.1` -> `R2.4`). Never mask failures as `Unsupported` or weaken assertions.

---

## Micro-Batch R2.1 — Close `rtest_rules.mac` (`58.9% -> >= 65%`, +15 pairs)

### Root Causes Observed in `954a203d` & `PARITY_SCOREBOARD.md`
1. **`tellsimp`/`tellsimpafter` in `sym-core/src/eval/control.rs:58,63,78,81` bypasses custom `matchdeclare` predicates:**
   - `matches_with_eval` was added in `R1.4`, but `control.rs:58,63,78,81` still calls `env.pattern.apply_tellsimp(&cur)` and `env.pattern.apply_tellsimpafter(&cur)` without passing an evaluator callback, leaving `fb2`–`fb7` (Pair #32) and `fc1`–`fc6` (Pair #37) unmatched.
2. **Type predicate bugs (Pairs #11–#14):**
   - `integerp(17290.0)` incorrectly returns `true` (must be `false` for floats in Maxima).
   - `floatnump(17.29)` / `floatnump(1729.0)` fails to match `Expr::Float` / float values (`floatnump(1729)` must be `false`, `floatnump(1729.0)` must be `true`).
   - `booleanp(false)` fails to match `Value::Bool(false)` (must be `true` for `true`/`false`).
3. **`defrule` replacement evaluation (Pair #11):**
   - `ra(foobar)` returns `[[aa]]` instead of `[[foobar]]`, `rs("foobar")` returns `concat(ss, "1729")` instead of `foobar1729`, and `rb(false)` returns `if(false, 1, 0)` instead of `0`. After substituting matched bindings into the replacement AST/Stmt, **evaluate** the substituted replacement in `env`!
4. **Unary operator pattern matching on built-ins + relations (Pairs #17, #18, #23, #24):**
   - `log(u+v) < log(u-v)` and `sinh(u+v) > sinh(u*v)` fail to match `f(x) < f(y)` because `log`/`sinh` are `Expr::Ln`/`Expr::Sinh` rather than `Expr::Call("log", [..])`.

### Exact Fixes
1. **`sym-core/src/pattern/rules.rs` & `sym-core/src/eval/control.rs:55-88`:**
   - Add `apply_tellsimp_with_eval` and `apply_tellsimpafter_with_eval` (accepting `eval_custom: &mut impl FnMut(&str, &Expr) -> bool`) in `pattern/rules.rs` (cloning the rule list first so `env` can be mutably borrowed by the callback without borrow conflicts).
   - Update `control.rs:58,63,78,81` to call `apply_tellsimp_with_eval` / `apply_tellsimpafter_with_eval` using the `env` custom-predicate callback.
2. **`sym-core/src/pattern/matchdeclare.rs` & `sym-core/src/eval/builtins.rs`:**
   - Fix `integerp`: return `true` ONLY for exact integer `Expr::Const(r)` (`r.is_integer()`), **never** for `Expr::Float(_)`.
   - Fix `floatnump`: return `true` for `Expr::Float(_)` (and `Value::Float(_)` if present), `false` for exact `Expr::Const(_)`.
   - Fix `booleanp`: return `true` for `Expr::Var("true" | "false")` and `Value::Bool(_)`.
3. **`sym-core/src/eval/control.rs` (`defrule` invocation):**
   - Store the original `Stmt` replacement alongside `Expr` (or convert the substituted replacement back to `Stmt`/evaluate `Expr::Call` nodes such as `concat`, `if`, list literals `[aa]`) so `ra(foobar) -> [foobar]`, `rs("foobar") -> "foobar1729"`, and `rb(false) -> 0`.
4. **`sym-core/src/pattern/rules.rs` (pattern matching `Expr::Call(f, [x])` against built-in unary ops):**
   - When pattern is `Expr::Call(op_name, [pat_arg])` and `op_name` is a declared pattern variable in `match_env`, allow matching unary built-in `Expr` variants (`Expr::Ln(a)` -> `"log"`, `Expr::Sin(a)` -> `"sin"`, `Expr::Cos(a)` -> `"cos"`, `Expr::Sinh(a)` -> `"sinh"`, `Expr::Cosh(a)` -> `"cosh"`, `Expr::Exp(a)` -> `"exp"`, `Expr::Sqrt(a)` -> `"sqrt"`), testing the `op_name` predicate against `Expr::var(fn_name)` and matching `pat_arg` against `a`.

### Verification Gate R2.1
```powershell
$env:SUITE="rtest_rules.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_rules.mac >= 65%` (`>= 157/241`).

---

## Micro-Batch R2.2 — Close `rtest_trig.mac` (`76.5% -> >= 85%`, +16 pairs)

### Root Causes Observed in `954a203d` & `PARITY_SCOREBOARD.md`
1. **Half-angle sign factor & `%i` normalization (Pairs #82, #87, #91, #95, #98, ~12–16 pairs):**
   - When `halfangles: true`:
     - `sin(x/2)` MUST expand to `(-1)^floor(x/(2*%pi)) * sqrt(1 - cos(x)) / sqrt(2)` (not dropping the `(-1)^floor(...)` sign factor).
     - `cos(x/2)` MUST expand to `(-1)^floor((x + %pi)/(2*%pi)) * sqrt(1 + cos(x)) / sqrt(2)`.
     - Simplify `floor(...)` using `ctx.assumptions` (e.g., if `0 < x < 2*%pi` -> `floor(x/(2*%pi)) = 0` -> `+1`; if `2*%pi < x2 < 4*%pi` -> `floor(x2/(2*%pi)) = 1` -> `-1`).
     - Re-simplify the expanded expression (`simp_inner`) so `cos(%i*y2)` reduces to `cosh(y2)` when `%iargs: true` (fixing Pairs #91, #95).
2. **`rectform(log(u))` for real unknown-sign `u` (Pair #77):**
   - In `sym-core/src/complex/mod.rs`, `rectform(&Expr::Ln(u))`: when `u` is real (not proven positive), return `(Expr::ln(Expr::abs(u)), Expr::atan2(Expr::int(0), u))`, producing `ln(abs(u)) + %i * atan2(0, u)`.
3. **`bfloat` evaluation of trig/hyperbolic/invtrig + `bfloatp` (Pairs #11, #63):**
   - In `sym-core/src/eval/builtins.rs`, ensure `bfloat(expr)` recursively evaluates `sin`, `cos`, `tan`, `cot`, `sec`, `csc`, `sinh`, `cosh`, `tanh`, `coth`, `sech`, `csch`, `asin`, `acos`, `atan`, `asinh`, `acosh`, `atanh`, `exp`, `ln`, `sqrt` on numeric/bfloat arguments into `Expr::Bfloat(...)`, and ensure `bfloatp(x)` returns `Value::Bool(true)` when `x` is `Expr::Bfloat(_)`.
4. **`nounify(f)` callable in `map` / `apply` (Pairs #53, #55):**
   - `nounify(cabs)` currently returns `Value::Call("nounify", ...)` which `map`/`apply` rejects with `cannot apply nounify(cabs)`.
   - In `sym-core/src/eval/builtins.rs`, make `nounify(sym)` return `Value::Symbol(name)` (or a noun-tagged symbol that `map`/`apply` wraps into an unevaluated `Value::Call(name, args)` and `ev(..., nouns)` evaluates).

### Verification Gate R2.2
```powershell
$env:SUITE="rtest_trig.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_trig.mac >= 85%` (`>= 159/187`).

---

## Micro-Batch R2.3 — Close `rtest_sqrt.mac` (`52.8% -> >= 70%`, +55 pairs) & Cut Runtime `< 5s`

### Root Causes Observed in `954a203d` & `rtest_sqrt.mac`
1. **Primary Bottleneck (~114 pairs + 32s runtime): Eager symbolic `rectform(res)` inside `float(rectform(res))`!**
   - `rtest_sqrt.mac` lines `426–978` run 19 nested radical examples with ~6 numeric checks each:
     ```maxima
     closeto(float(rectform(res)), 0.0, 1e-15), z = 1/2;
     closeto(float(rectform(res)), 0.0, 1e-15), z = -%i/2;
     closeto(float(rectform(res)), 0.0, 1e-15), z = -1/2 - %i;
     ```
   - Because `eval_call` evaluates `rectform(res)` **before** passing the result to `float(...)`, symbolic `rectform` explodes on nested `sqrt(1/z)`/`sqrt(-1/z)` trees (burning ~32s and failing ~100+ pairs!).
   - **Exact Fix (`sym-core/src/eval/control.rs` in `eval_call` before evaluating args of `"float"`):**
     - When evaluating `float(rectform(inner))` (i.e. `name == "float"` and `args.len() == 1` and `args[0]` is `Stmt::Call("rectform", [inner])`):
       1. Evaluate `inner` to `val` (resolving `res` and the `ev(..., z=...)` binding).
       2. If `val.as_expr()` is `Some(expr)` and `crate::complex::eval_complex_f64(&env.resolve_expr(&expr))` returns `Some((re, im))` with both finite: return the complex float `Expr` directly **without ever calling symbolic `rectform`**!
       3. Only fall back to symbolic `rectform` if `eval_complex_f64` returns `None` (symbolic free variable remains).
     - Also ensure `closeto` / `ev(expr, z = val)` binds `z` cleanly before evaluating `float(rectform(res))`, and ensure `eval_complex_f64` handles `Expr::Bfloat` and `abs(a + b*%i)` -> `(a.hypot(b), 0.0)`.
2. **`limit` of `sqrt` at `inf`/`-inf`/`minf`/`-minf`/`infinity` (Pairs #9–#13):**
   - Normalize `-minf -> inf` and `-inf -> minf` before dispatching `limit`.
   - Support 1-arg `limit(expr)` with `listarith` list-threading (`limit([a, b]) -> [limit(a), limit(b)]`) and `sqrt` at infinities:
     - `sqrt(inf) -> inf`, `sqrt(-minf) -> inf`
     - `sqrt(-inf) -> infinity`, `sqrt(minf) -> infinity`, `sqrt(infinity) -> infinity`.
   - In `limit(sqrt(x), x, pt)` (`sym-core/src/limit/mod.rs` / `eval/builtins.rs`): return `inf` for `pt = inf | -minf` and `infinity` for `pt = minf | -inf | infinity` directly (preventing Pair #13's giant Taylor expansion).
3. **`conjugate(sqrt(z))` Mirror Symmetry (Pairs #33, #37, ~8 pairs):**
   - In `sym-core/src/complex/mod.rs` (`conjugate`): for `Expr::Sqrt(z)` (and `Expr::Pow(z, 1/2)`), do **not** expand via `rectform`! Instead:
     - If `z` is proven NOT on the negative real axis (e.g., `realpart(z) > 0`, or `imagpart(z) != 0`, or `z` is `x + %i*y` where `y` is non-zero or symbolic real with `x` positive/symbolic unless `z` is on `(-inf, 0]`): return `Expr::sqrt(conjugate(z))` (e.g., `conjugate(sqrt(2 + %i*y)) -> sqrt(2 - %i*y)`).
     - If `z` could lie on the negative real axis and is purely real/unknown sign, keep `Expr::Call("conjugate", vec![Expr::sqrt(z)])` (matching Maxima's `conjugate.lisp`).
4. **`bfloat` complex evaluation for `closeto(..., 1.0b-72)` (Pair #26, ~8 pairs):**
   - Ensure `bfloat(expr)` evaluates `sqrt(%i)`, `sqrt(1/2)`, and `abs(a + b*%i)` numerically in `bfloat` (or high-precision `dashu-float`) so `closeto(..., 1.0b-72)` evaluates to `true`.

### Verification Gate R2.3
```powershell
$env:SUITE="rtest_sqrt.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_sqrt.mac >= 70%` (`>= 222/316`) and completes in `< 10s`.

---

## Micro-Batch R2.4 — Final 9/9 `G-F03` Gate Verification, Scoreboard Regeneration & CI Sign-Off

Run every command below and confirm **0 failures, 0 warnings, and 9/9 `G-F03` suites passing**:

```powershell
# 1. Full 9-suite G-F03 gate & F02 regression check
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture

# 2. Regenerate PARITY_SCOREBOARD.md with the 9/9 passing numbers
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# 3. Formatting, strict clippy, full workspace & doctests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc

# 4. Feature-flag isolation check
cargo build --workspace --no-default-features
foreach ($feat in @("diff","egraph","cse","codegen","parser","pipeline","tensor","poly","integrate","series","limit","solve","cas","bfloat","matrix","complex","specfn","transform","assume","pattern","eval")) {
  cargo build -p sym-core --no-default-features --features $feat
  if ($LASTEXITCODE -ne 0) { exit 1 }
  cargo build -p maxima-rs --no-default-features --features $feat
  if ($LASTEXITCODE -ne 0) { exit 1 }
}

# 5. WebUI JS & CSS integrity
Get-ChildItem maxima-web/static/js/*.js | ForEach-Object { node --check $_.FullName; if ($LASTEXITCODE -ne 0) { exit 1 } }
python3 scripts/verify_css_classes.py
```
