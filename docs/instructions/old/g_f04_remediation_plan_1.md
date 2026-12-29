# `G-F04-remediation_plan_1.md` — Final 2-Suite `G-F04` Closure & `G-F03` Regression Remediation Plan

**Target Agent:** Antigravity (Gemini)  
**Verified Baseline (Commit `cf29096`):** Phase F04 core modules (`sym-core/src/assume/{context,db,declare,sign,mod}.rs`, `sym-core/src/numth/{ifactor,modular,cf,sequences,mod}.rs`), `conjugate_with_assumptions` / `carg_with_assumptions`, and the `numth` feature flag are implemented with **0 clippy warnings** and **5 / 7 `G-F04` suites passing**.

**Remaining Blockers:**
1. **1 `G-F03` regression:** `rtest_great.mac` dropped from `28/31 (90.3%)` to `27/31 (87.1% < 90%)`.
2. **2 `G-F04` suites below threshold:** `rtest_sign.mac` (`52.3% < 75%`) and `rtest_numth.mac` (`21.5% < 75%`).
3. **Unwired `ContextStore`:** `sym-core/src/assume/context.rs` was created but is not yet wired into `Env`, causing `newcontext`/`killcontext`/`facts(x)` to leak facts across tests.

| Suite | Gate | Current (`cf29096`) | Target | Exact Gap |
| :--- | :---: | :---: | :---: | :--- |
| `rtest_carg.mac` | `G-F04` | **55/55 (100.0%)** | `>= 95%` | **PASS** (keep green) |
| `rtestifactor.mac` | `G-F04` | **33/34 (97.1%)** | `>= 85%` | **PASS** (keep green) |
| `rtest_scalarp.mac` | `G-F04` | **17/20 (85.0%)** | `>= 75%` | **PASS** (keep green) |
| `rtestconjugate.mac` | `G-F04` | **205/272 (75.4%)** | `>= 75%` | **PASS** (keep green) |
| `rtest_equal.mac` | `G-F04` | **156/208 (75.0%)** | `>= 75%` | **PASS** (keep green) |
| **`rtest_great.mac`** | **`G-F03`** | **27/31 (87.1%)** | **`>= 90%`** | **+1 pair needed** (`>= 28/31`; fix clears +2 -> `93.5%`) |
| **`rtest_sign.mac`** | **`G-F04`** | **343/656 (52.3%)** | **`>= 75%`** | **+149 pairs needed** (target `>= 492/656`) |
| **`rtest_numth.mac`** | **`G-F04`** | **48/223 (21.5%)** | **`>= 75%`** | **+120 pairs needed** (target `>= 168/223`) |

Execute strictly in micro-batch order (`R1.1` -> `R1.4`). Never mask failures as `Unsupported`, never add `#[ignore]`, never use production `.unwrap()`/`.expect()`, and poll `crate::cancel::is_cancelled()` in all new loops (ADR-0008, ADR-0011, ADR-0012, ADR-0014).

## Micro-Batch R1.1 — Clear `rtest_great.mac` Regression & Wire `ContextStore` into `Env`

### Root Causes Verified in `cf29096`
1. **`rtest_great.mac` Pair #29 & Pair #30 (`sym-core/src/eval/control.rs:171`, `builtins.rs:1042`):**
   - Pair #29 (`rtest_great.mac:111-118`) executes `declare(M, constant)`, then calls `?great(first(p), second(p))`, then calls `remove(M, constant)`.
   - Because `Stmt::LispVar("?great")` returns `Err(EvalError::Unsupported("lisp:?great"))` at `control.rs:171`, the `block(...)` aborts **before** `remove(M, constant)` runs. Now that `facts()` returns `[kind(M, constant)]`, Pair #30 (`facts()` -> `[]`) fails.
2. **Dead `ContextStore` & stubbed context builtins (`sym-core/src/eval/env.rs:278-282`, `builtins.rs:1134-1186`):**
   - `Env` still uses flat `assumptions: Assumptions` + `contexts: Vec<String>` instead of `crate::assume::ContextStore`.
   - `newcontext`, `supcontext`, `activate`, `deactivate`, and `killcontext` do not isolate or discard per-context facts, leaking assumptions across test blocks in `rtest_sign.mac`.
   - `facts(x)` ignores its argument `x` and returns all facts instead of filtering facts mentioning symbol `x` (or facts belonging to context `x`).
   - `eval_forget` (`builtins.rs:602-624`) only handles `Value::Rel(...)`; it ignores `Value::List(...)` (breaking `forget(facts(x))` used throughout `rtest_sign.mac:1850-1880`) and ignores `Value::Call("kind", [x, prop])` (breaking `forget(kind(f, imaginary))` at `rtest_sign.mac:1680`).
3. **Static `OnceLock` hygiene (`sym-core/src/assume/context.rs:221`):**
   - Replace `static EMPTY: std::sync::OnceLock<Assumptions>` with a direct lookup on `self.contexts` (or return `Option<&Assumptions>`) so `sym-core/src/assume/` has zero `static` items.

### Exact Fixes
1. **Implement `?great(a, b)` in `sym-core/src/eval/control.rs` (`eval_call`):**
   - When the callee is `Stmt::LispVar(name)` with `name == "?great"` (or `"great"` after stripping `?`) and `args.len() == 2`:
     - Evaluate both arguments to `lhs` and `rhs`.
     - If both convert via `.as_expr()`, return `Ok(Value::Bool(crate::simp::great::cmp_great(&lhs_e, &rhs_e) == std::cmp::Ordering::Greater))` (verify polarity matches `ordergreatp` in `builtins.rs:1042`: in Maxima, `?great(a, b)` is `true` iff `a` is strictly greater than `b` in canonical order, so for sorted 2-element subsets `p` of `{3, M, M^3, 3^M}`, `?great(first(p), second(p))` is `false`).
   - This makes **both** Pair #29 and Pair #30 pass (`29/31 = 93.5%`).
2. **Wire `ContextStore` into `Env` (`sym-core/src/eval/env.rs` & `sym-core/src/eval/builtins.rs`):**
   - Add `pub context_store: crate::assume::ContextStore` to `Env` (initialized via `ContextStore::new()`) and keep `env.assumptions` synchronized as `env.context_store.merged()` after every `assume`, `forget`, `declare`, `remove`, `newcontext`, `supcontext`, `killcontext`, `activate`, `deactivate`, and `kill(all)`.
   - Wire `builtins.rs:1166-1186`:
     - `"newcontext"`: call `env.context_store.newcontext(opt_name)` (auto-generate `context1`, `context2`, ... when called with 0 args), sync `env.assumptions = env.context_store.merged()`, return `Value::Symbol(ctx_name)`.
     - `"supcontext"`: call `env.context_store.supcontext(name, parent)`, sync `env.assumptions`, return `Value::Symbol(ctx_name)`.
     - `"activate"` / `"deactivate"`: call `env.context_store.activate(name)` / `deactivate(name)` for each symbol arg, sync `env.assumptions`, return `Value::Done`.
     - `"killcontext"`: for each symbol arg (ignore unknown/built-in `"learndata"` gracefully as no-op), call `env.context_store.killcontext(name)`, sync `env.assumptions`, return `Value::Done`.
     - `"contexts"` variable lookup in `Env::get_var`: return `Value::List` of `env.context_store.contexts()` as symbols (`[initial, global]` when clean).
   - Upgrade `"facts"` (`builtins.rs:1134-1165`):
     - `facts()` (0 args): return facts in the current context (excluding built-in empty `global`/`initial` noise).
     - `facts(arg)` (1 arg): if `arg` is a context name in `env.context_store`, return facts in that context; otherwise if `arg` is a symbol `v`, filter `env.assumptions.facts()` to only those where `lhs.variables().contains(v) || rhs.variables().contains(v)` (for `Fact::Rel`) or `expr == &Expr::var(v)` (for `Fact::Prop`).
   - Upgrade `eval_forget` (`builtins.rs:602-624`):
     - Recursively flatten `Value::List(items)` so `forget(facts(x))` forgets every fact in the returned list.
     - Handle `Value::Call("kind", [var_val, prop_val])` by calling `remove_prop` on the active context and syncing `env.assumptions`.
     - Also handle `Value::Call("equal" | "notequal", [l, r])` as `Comparison::Equal` / `Comparison::NotEqual`.

### Verification Gate R1.1
```powershell
$env:SUITE="rtest_great.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_great.mac >= 90%` (`>= 28/31`, expected `29/31 = 93.5%`) and all **9 / 9** `G-F03` suites passing.

## Micro-Batch R1.2 — Close `rtest_sign.mac` (`52.3% -> >= 75%`, +149 pairs)

### Root Causes Verified in `sym-core/src/assume/sign.rs`, `db.rs`, `mod.rs`, and `eval/builtins.rs`
1. **Canonicalized subtraction bug (`sign.rs:254-263`, ~40+ pairs):**
   - `simp` canonicalizes `b - a` to `(-a) + b` (`Expr::Add(Expr::Neg(a), b)` or `Expr::Add(Expr::Mul(Const(-1), a), b)`).
   - `csign_structural` only checks `if let Expr::Neg(inner) = b.as_ref()` — never `a`, and never `Mul(-1, inner)`. This causes `sign(b-a)`, `sign(c-a)`, `sign(d-b)`, `sign(7*(c-a)+%pi*(d-b))`, `sign((b-a)*(d-a))`, `sign((b-a)/(c-b))`, and their `csign` mirrors to all return `pnz`.
2. **Eager `asinh`/`acosh`/`atanh` expansion (`builtins.rs:1828-1842`, ~18 pairs):**
   - `builtins.rs:1828-1842` eagerly converts `asinh(x)`, `acosh(x)`, `atanh(x)` into `ln(...)` formulas, so `sign.rs:517-531` (`"acosh"`, `"asinh"`, `"atanh"`) is unreachable dead code!
3. **`ratsimp` numerator/denominator bypasses `quadratic_sign` (`sign.rs:71-87`, ~10 pairs):**
   - `ratsimp(1 + x/(1+x^2))` yields `(1 + x + x^2) / (1 + x^2)`, but `sign.rs:75` calls `self.csign_structural(num)` instead of `quadratic_sign` / recursive `csign`, returning `pnz` instead of `pos`.
4. **Missing `Sign::Imaginary` & `sign` vs `csign` conflation (`assume/db.rs`, `assume/sign.rs`, `eval/builtins.rs:1554`, ~55+ pairs):**
   - `Sign` has no `Imaginary` variant, so `csign(%i)`, `csign(j)`, `csign(10*%i)`, `csign(x*%i)`, `csign((-1)^(1/2))`, `csign(xneg^(1/2))`, `csign(1/j)`, `csign(log(%i)+%i)`, and `csign(a*%i+b*j)` return `complex` instead of `imaginary`.
   - `builtins.rs:1554` routes `"sign"`, `"csign"`, and `"asksign"` to the exact same `csign` branch. In Maxima:
     - `csign(expr)` returns `imaginary` or `complex` for non-real expressions.
     - `sign(expr)` / `asksign(expr)` raises an error on imaginary/complex arguments (`errcatch(sign(%i)) -> []`, `errcatch(sign(log(-1-x^2))) -> []`) and on `und`/`ind`/`infinity` (`errcatch(asksign(infinity)) -> []`).
   - Negative even-denominator rational powers (`sign.rs:414-419`): `1/sqrt(x)` and `x^(-3/4)` return `pz` (`Sign::NonNeg`) instead of `pos` (`Sign::Pos`); a reciprocal `1 / x^(p/q)` cannot equal `0`.
   - `abs(x + %i)` returns `pz` instead of `pos` because `Expr::Abs` doesn't check whether `imagpart(arg)` is provably non-zero.
5. **Context-blind `interval_bound_sign` (`sign.rs:588-635`, ~80+ pairs):**
   - `interval_bound_sign(expr)` does not take `&self` (`Assumptions`), so it ignores `self.var_bounds` and `self.edges`.
   - It lacks bounds for `Var`, `Abs`, `Mul`, `Div`, `Pow`, `Floor`, `Ceiling`, and quadrant-aware `Sin`/`Cos` with closed/open endpoints (`0 < z < %pi` -> `pos`, `0 < z <= %pi` -> `pz`, `-%pi/2 < z < %pi/2` -> `pos`, `%pi/2 < z <= 3*%pi/2` -> `nz`, `-1 < x < 1` -> `sign(x^2-1) = neg`, `sign(x^2-2) = neg`, `sign(x^4-2) = neg`, `sign(x^3+1) = pos`, `is(abs(cos(x)) <= 1) = true`).
6. **Missing `oddfun`/`increasing`/`decreasing` & `x^a - x^b` deduction (~25 pairs):**
   - `declare(o, oddfun)` with `assume(equal(q, 0))` -> `sign(o(q)) = zero`.
   - `declare(i, increasing, d, decreasing)` with `assume(r > q)` -> `is(i(r) > i(q)) = true`, `is(d(r) < d(q)) = true`.
   - `declare(i, [oddfun, increasing])` -> `sign(i(q)) = sign(q)`; `[oddfun, decreasing]` -> `sign(d(q)) = -sign(q)`.
   - `assume(x > 1, a > 1)` -> `sign(x^a - x) = pos`, `sign(x^(1/a) - x) = neg`; `assume(x > 1, a < b)` -> `sign(x^a - x^b) = neg`.

### Exact Fixes
1. **Add `Sign::Imaginary` (`sym-core/src/assume/db.rs`):**
   - Add `Imaginary` to `pub enum Sign` (Display as `"imaginary"`).
   - Update `Assumptions::sign(&self, expr: &Expr)` in `sign.rs:19` to map `Sign::Complex | Sign::Imaginary => Sign::Unknown` (while `eval/builtins.rs` enforces Maxima's error semantics for `sign`/`asksign` on `Complex`/`Imaginary`/`und`/`ind`/`infinity` when called from Maxima code).
2. **Fix `csign_structural` in `sym-core/src/assume/sign.rs`:**
   - **Helper `strip_neg(e: &Expr) -> Option<&Expr>`:** matches `Expr::Neg(u)`, `Expr::Mul(c, u)` where `c == -1`, or `Expr::Mul(u, c)` where `c == -1`.
   - **In `Expr::Add(a, b)`:**
     - Check `if let Some(inner) = strip_neg(b)` -> `dag_path(a, inner)` / `dag_path(inner, a)`.
     - Check `if let Some(inner) = strip_neg(a)` -> `dag_path(b, inner)` / `dag_path(inner, b)`.
     - Handle `Sign::Imaginary`:
       - `(Imaginary, Imaginary) => Imaginary`
       - `(Imaginary, Zero) | (Zero, Imaginary) => Imaginary`
       - `(Imaginary, Pos | Neg | NonNeg | NonPos | NonZero | Unknown) | (Pos | Neg | NonNeg | NonPos | NonZero | Unknown, Imaginary) => Complex`
       - `(Complex, _) | (_, Complex) => Complex`
     - Before returning `Unknown` on `Add`/`Sub`, substitute `self.canonicalize_equal(expr)` once so `assume(equal(c, 0))` makes `csign(a*%i + b*j + c*k)` reduce to `csign(a*%i + b*j) = Imaginary`!
   - **In `Expr::I`:** return `Sign::Imaginary` (not `Sign::Complex`).
   - **In `Expr::Var(v)`:**
     - `"infinity"` -> `Sign::Complex`.
     - If `props.contains(&PropertyKind::Imaginary)` -> `Sign::Imaginary`.
     - Else if `props.contains(&PropertyKind::Complex)` -> `Sign::Complex`.
   - **In `Expr::Mul(a, b)` & `Expr::Div(a, b)`:**
     - `Zero * anything (including Imaginary/Complex)` -> `Sign::Zero` (except `0/0`).
     - `(Imaginary, Imaginary)` -> `NonPos` (or `Neg` if both are `%i` or known non-zero imaginary; check `sa == Sign::Imaginary && sb == Sign::Imaginary`).
     - `(Imaginary, Pos | Neg | NonNeg | NonPos | NonZero | Unknown)` and symmetric -> `Sign::Imaginary` (for `Div`: `Real / Imaginary => Imaginary`, `Imaginary / Real => Imaginary`).
     - `(Complex, non-zero real | Imaginary | Complex)` -> `Sign::Complex`.
   - **In `Expr::Pow(base, exp)`:**
     - If `sb == Sign::Imaginary` and `exp` is integer `k`:
       - `k % 4 == 0`: `Pos` (for `%i`) / `NonNeg` (for symbolic `j`, or `Pos` if `j != 0`)
       - `k % 4 == 2`: `Neg` (for `%i`) / `NonPos` (for symbolic `j`)
       - `k` odd: `Sign::Imaginary`
     - If `sb == Sign::Neg` and `exp` is rational `p/q` with `q == 2` and `p` odd (`1/2, 3/2, 5/2, ...`): return `Sign::Imaginary`! (Fixes `(-1)^(1/2)`, `xneg^(1/2)`, `(-xpos)^(3/2)` -> `imaginary`.)
     - If `r.denom() % 2 == 0 && r.numer() < 0` (e.g. `x^(-1/2)`, `x^(-3/4)`): when `sb` is `Pos | NonNeg | NonZero | Unknown`, return **`Sign::Pos`** (cannot be zero!).
     - If `exp` is `Expr::Var(v)` with `v` declared `even`: `sb == Pos | Neg | NonZero => Pos`, `Zero => Zero`, else `NonNeg`. If declared `odd`: preserves `sb`.
   - **In `Expr::Sqrt(inner)`:** `Sign::Neg => Sign::Imaginary` (matches `csign(sqrt(-1)) = imaginary`).
   - **In `Expr::Abs(inner)`:** if `#[cfg(feature = "complex")]` and `let (_, im) = crate::complex::rectform_with_assumptions(inner, Some(self))` has `self.csign_structural(&im)` in `Pos | Neg | NonZero`, return `Sign::Pos` (fixes `sign(abs(x + %i)) = pos`).
   - **In `Expr::Call(name, args)`:**
     - `"realpart" | "imagpart"` -> `Sign::Unknown` (`pnz`, always real!).
     - `"conjugate"` -> `self.csign_structural(&args[0])` (real stays real, `complex` stays `complex`, `imaginary` stays `imaginary`).
     - `"floor"` / `"ceiling"` -> delegate to interval bounds (step 5 below).
     - `"li"` (or subscripted `f[n](x)`): if `name == "li"`, return `Sign::Complex`; if `self.declared_props(name)` contains `Imaginary` -> `Sign::Imaginary`, if `Complex` -> `Sign::Complex`.
     - If `self.declared_props(name)` contains `OddFun`:
       - `arg` has sign `Zero` -> `Sign::Zero`.
       - Also `Increasing` -> `self.csign_structural(arg)`.
       - Also `Decreasing` -> negate `self.csign_structural(arg)`.
   - **In `csign` (`sign.rs:71-88`):**
     - When `ratsimp(expr)` yields `Expr::Div(num, den)`, compute `sn` via `self.csign_structural(num)` falling back to `self.quadratic_sign(&crate::poly::expand(num))` and `self.eval_interval_sign(num)` (and likewise for `den`), preventing infinite recursion while solving `1 + x/(1+x^2) -> pos`!
     - Add `x^a - x` / `x^a - x^b` comparison helper: for `Expr::Sub(lhs, rhs)` (or canonicalized `Add`), if `lhs = b^e1` and `rhs = b^e2` (treating `b` as `b^1`) and `self.is(b, GreaterThan, &Expr::int(1)) == True`, return `self.csign(&Expr::sub(e1, e2))`! (Fixes `sign(x^a - x) = pos`, `sign(x^(1/a) - x) = neg`, `sign(x^a - x^b) = neg`.)
3. **Preserve `asinh`/`acosh`/`atanh` as `Expr::Call` (`sym-core/src/eval/builtins.rs:1828-1842`):**
   - Replace the eager `Expr::ln(...)` expansion for `"asinh"`, `"acosh"`, `"atanh"` with `Expr::Call(name.to_string(), vec![arg])` (only expand to `ln` if `env.logarc` is enabled). Verify `rtest_trig.mac` stays `>= 85%`.
4. **Separate `sign` vs `csign` in `sym-core/src/eval/builtins.rs:1554-1574`:**
   - First check if resolved expr is `Expr::Var("und" | "ind")` -> return `Err(EvalError::Runtime("sign: argument cannot be und/ind".into()))`.
   - For `"asksign"` on `Expr::Var("infinity")` -> return `Err(EvalError::Runtime("asksign: sign of infinity is undefined".into()))`.
   - Compute `s = crate::assume::csign(&resolved, Some(&env.assumptions))`.
   - If `name == "sign" || name == "asksign"` and `matches!(s, Sign::Complex | Sign::Imaginary)`:
     - Check Maxima exception: `sign((-1)^xpos)` returns `pn` in `rtest_sign.mac:801` (real sign of `(-1)^x` if treated via `sign` rather than `csign`); for pure imaginary/complex constants & `log(neg)` (e.g., `%i`, `log(-1-x^2)`), return `Err(EvalError::Runtime("sign: argument cannot be imaginary".into()))`.
   - Map `Sign::Imaginary => "imaginary"` for `"csign"`.
5. **Assumption-aware interval arithmetic (`Assumptions::eval_interval(&self, expr: &Expr) -> Option<(f64, bool, f64, bool)>` in `sign.rs`):**
   - Replace `interval_bound_sign(expr)` with `self.eval_interval_sign(expr)` using `(lo, lo_strict, hi, hi_strict)`:
     - `Var(v)`: read `self.var_bounds.get(v)` (converting `BigRational` to `f64`), AND scan `self.edges` for `(Var(v), strict, const_expr)` / `(const_expr, strict, Var(v))` where `const_expr.variables().is_empty()` and `const_expr.eval(&HashMap::new())` is finite (this captures `0 < z < %pi`, `-%pi/2 <= z <= %pi/2`, `%pi/2 < z <= 3*%pi/2`!).
     - `Abs(a)`: if `lo >= 0` -> `(lo, lo_strict, hi, hi_strict)`; if `hi <= 0` -> `(-hi, hi_strict, -lo, lo_strict)`; else `(0.0, false, lo.abs().max(hi.abs()), if lo.abs() > hi.abs() { lo_strict } else if hi.abs() > lo.abs() { hi_strict } else { lo_strict && hi_strict })`.
     - `Pow(a, Const(k))` for positive integer `k`:
       - Even `k`: compute `[a_abs_lo^k, a_abs_hi^k]` using `Abs(a)` interval! (Immediately proves `x^2 < 1`, `x^2 < 2`, `x^4 < 2` for `-1 < x < 1`!)
       - Odd `k`: monotonic -> `(lo.powi(k), lo_strict, hi.powi(k), hi_strict)`! (Immediately proves `x^3 - 1 < 0`, `x^3 + 1 > 0` for `-1 < x < 1`!)
     - `Sin(a)`:
       - If `lo >= 0.0 && hi <= PI`: `(0.0, lo > 0.0 && hi < PI || (lo == 0.0 && lo_strict && hi < PI) || (lo > 0.0 && hi == PI && hi_strict) || (lo == 0.0 && lo_strict && hi == PI && hi_strict), 1.0, false)` -> `Pos` on `(0, %pi)`, `NonNeg` on `[0, %pi]` or `(0, %pi]`!
       - If `lo >= -PI && hi <= 0.0`: `Neg` on `(-%pi, 0)`, `NonPos` on `[-%pi, 0]` or `[-%pi, 0)`!
       - Fallback: `(-1.0, false, 1.0, false)`.
     - `Cos(a)`:
       - If `lo >= -FRAC_PI_2 && hi <= FRAC_PI_2`: `Pos` on `(-%pi/2, %pi/2)`, `NonNeg` when either endpoint is closed!
       - If `lo >= FRAC_PI_2 && hi <= 1.5 * PI`: `Neg` on `(%pi/2, 3*%pi/2)`, `NonPos` when either endpoint is closed!
       - Fallback: `(-1.0, false, 1.0, false)`.
     - `Call("floor", [a])`: if `lo >= 1.0` -> `(1.0, false, f64::INFINITY, true)` (`Pos`); if `lo >= 0.0` -> `(0.0, false, f64::INFINITY, true)` (`NonNeg`); if `hi < 0.0 || (hi == 0.0 && hi_strict)` -> `(-f64::INFINITY, true, -1.0, false)` (`Neg`); if `hi <= 0.0` -> `(-f64::INFINITY, true, 0.0, false)` (`NonPos`).
     - `Call("ceiling", [a])`: if `lo > 0.0 || (lo == 0.0 && lo_strict)` -> `Pos`; if `lo > -1.0 || (lo == -1.0 && lo_strict)` -> `NonNeg`; if `hi <= -1.0` -> `Neg`; if `hi < 0.0 || (hi == 0.0 && hi_strict)` -> `NonPos`.
     - `Add`, `Sub`, `Neg`, `Mul` (with constant or bounded intervals).
6. **Monotonicity in `Assumptions::is` (`sym-core/src/assume/mod.rs`) & `eval_assume` conjunctions (`builtins.rs:575`):**
   - In `Assumptions::is`: if `lhs = Expr::Call(f, [a])` and `rhs = Expr::Call(g, [b])` with `f == g`:
     - If `f` is declared `Increasing`: return `self.is(a, op, b)`.
     - If `f` is declared `Decreasing`: return `self.is(b, op, a)`.
   - In `eval_assume` (`builtins.rs:575`):
     - If an argument is `Stmt::BoolOp(BoolOp::And, sub_stmts)`, recursively assume each sub-statement.
     - If an evaluated arg is `Value::Call("equal", [l, r])` -> `Fact::Rel(le, Comparison::Equal, re)`; `"notequal"` -> `Fact::Rel(le, Comparison::NotEqual, re)`.

### Verification Gate R1.2
```powershell
$env:SUITE="rtest_sign.mac"; cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
$env:SUITE="rtest_equal.mac"; cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
$env:SUITE="rtest_trig.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Required:** `rtest_sign.mac >= 75%` (`>= 492/656`), `rtest_equal.mac >= 75%`, and `rtest_trig.mac >= 85%`.

## Micro-Batch R1.3 — Close `rtest_numth.mac` (`21.5% -> >= 75%`, +120 pairs)

### Root Causes Verified in `rtest_numth.mac` & `sym-core/src/eval/builtins.rs`
1. **Missing `gf_*` & `ef_*` Galois Field engine (~135+ pairs in `rtest_numth.mac:80-668`):**
   - `builtins.rs:1677` currently stubs `"gf_set_data"` to `Err("gf_set_data error")`, failing almost the entire middle of `rtest_numth.mac`.
2. **Missing `zn_determinant`, `zn_invert_by_lu`, `solve_congruences`, and `gcfactor` (~25+ pairs in `rtest_numth.mac:70, 503-516, 670-816`):**
   - `solve_congruences(rems, mods)` is not wired (whereas `chinese(rems, mods)` already exists).
   - `zn_determinant(M, p)` and `zn_invert_by_lu(M, p)` are missing (10 exhaustive matrix test pairs at lines 749–805 + 4 pairs at lines 503–516).
   - `gcfactor(z)` (Gaussian integer factorization) is missing (7 pairs at lines 672–696 + Bug #4623 exhaustive check at lines 814–816).

### Exact Fixes
1. **Wire `solve_congruences`, `zn_determinant`, `zn_invert_by_lu` (`sym-core/src/numth/modular.rs` & `eval/builtins.rs`):**
   - **`solve_congruences(rems, mods[, return_lcm])`:** call `numth::chinese(&rs, &ms)` — return `x` (single integer `BigInt`) by default, or `[x, lcm]` if 3rd arg is `true` (`numth.lisp:502`).
   - **`zn_determinant(mat: &[Vec<BigInt>], p: &BigInt) -> BigInt`:** exact Gaussian elimination modulo `p` (for prime `p`, invert pivot via `inv_mod`; if no invertible pivot in column `k`, return `0`; track row swap sign; reduce result to `[0, p-1]`).
   - **`zn_invert_by_lu(mat: &[Vec<BigInt>], p: &BigInt) -> Option<Vec<Vec<BigInt>>>`:** Gauss-Jordan / LU inversion modulo `p` (augment `[M | I]`, find pivot with `gcd(pivot, p) == 1`, multiply row by `inv_mod(pivot, p)`, eliminate column; return `None` -> `Value::Bool(false)` if singular).
   - Wire both in `try_call_numth` (`builtins.rs:2755`), accepting `Value::Matrix` and returning `Value::Matrix` / `Value::Bool(false)`.
2. **Add Gaussian Integer Factorization `sym-core/src/numth/gaussian.rs` (`gcfactor`):**
   - Export `pub mod gaussian;` from `sym-core/src/numth/mod.rs`.
   - For `z = a + b*%i` (`a, b: BigInt`):
     - If `a == 0 && b == 0` -> return `Expr::int(0)`.
     - Factor `N = a^2 + b^2` via `ifactor::ifactors(&N)`.
     - For each prime factor `p` of `N`:
       - `p == 2`: divide `z` repeatedly by `(1 + %i)` (multiplying unit by `-%i` as needed, or tracking `(1+%i)` multiplicity).
       - `p % 4 == 3`: `p` is inert in `Z[i]`; divide both `a` and `b` by `p` (exponent in `z` is half its exponent in `N`).
       - `p % 4 == 1`: find `r` with `r^2 ≡ -1 (mod p)` (using Tonelli-Shanks / `power_mod(g, (p-1)/4, p)`), then run Euclidean GCD of `p` and `r` stopping at `<= sqrt(p)` (Cornacchia's algorithm) to get `p = u^2 + v^2` with `u > v > 0`. Divide `z` by `u + v*%i` and `u - v*%i` as many times as exact division succeeds.
     - Remaining unit is in `{1, -1, %i, -%i}`. Assemble unexpanded product of `factor^exp` (so `gcfactor(3+4*%i) = (2+%i)^2`, `gcfactor(9) = 3^2`, `gcfactor(343) = 7^3`, and `expand(gcfactor(a+b*%i)) == a+b*%i`).
     - For non-Gaussian inputs (symbols like `x*%i` or fractions like `%i/2`), return the input unchanged (matches `rtest_numth.mac:692-696`).
3. **Add Pure-Rust Galois Field & Extension Field Module `sym-core/src/numth/gf.rs`:**
   - Export `pub mod gf;` from `sym-core/src/numth/mod.rs` (gated by `#[cfg(feature = "numth")]`).
   - Store `pub gf_state: Option<crate::numth::gf::GfState>` and `pub ef_state: Option<crate::numth::gf::EfState>` and `pub gf_coeff_limit: u64` (default `256`) directly on `Env` (`sym-core/src/eval/env.rs`) — **zero global mutable state** (ADR-0011).
   - **Polynomial Representation over `GF(p)`:** `type FpPoly = Vec<BigInt>` (index `k` = coefficient of `x^k`, reduced to `[0, p-1]`, trimmed so highest coefficient is non-zero; `vec![]` = zero polynomial).
   - **Core `FpPoly` Operations (all polling `crate::cancel::is_cancelled()` in loops):**
     - `fp_add`, `fp_sub`, `fp_neg`, `fp_mul`, `fp_divrem`, `fp_rem`, `fp_gcd` (monic), `fp_gcdex` (returns `(u, v, g)` with `u*a + v*b = g`, monic `g`), `fp_powmod(base, exp: &BigUint, modulus, p)`, `fp_invmod(a, modulus, p) -> Option<FpPoly>`, `fp_compose(a, b, modulus, p)`.
     - **Fast `GF(2)` / small-`p` path:** For `p == 2` and `deg <= 120`, use `BigUint` bit-polynomials or `u128` XOR/shift arithmetic so `gf_set_data(2, x^102+x^29+1)`, `gf_set_data(2, x^20+x^3+1)`, and AES `GF(2^8)` run in milliseconds.
     - **Rabin Irreducibility Test (`fp_is_irreducible(f, p)`):** compute `x^(p^k) mod f` via repeated Frobenius squaring (`powmod`); check `gcd(x^(p^(n/q)) - x, f) == 1` for every prime divisor `q` of `n = deg(f)` and `x^(p^n) ≡ x (mod f)`.
     - **Distinct-Degree + Equal-Degree (Cantor-Zassenhaus) Factorization (`fp_factor(f, p)`):** square-free decomposition (`gcd(f, f')`), DDF (`gcd(f, x^(p^d) - x)`), EDF (random/deterministic splitting via `gcd(g, a^((p^d-1)/2) - 1)` for odd `p` or trace polynomial for `p == 2`). Used by `gf_factor` and `gf_group_order` when `red` is reducible!
     - **Group Order (`gf_group_order`):** if `red` is irreducible of degree `n`, `ord = p^n - 1`; if reducible, factor `red = prod(f_i^{e_i})` with `n_i = deg(f_i)` and compute `ord = prod((p^{n_i} - 1) * p^{n_i * (e_i - 1)})` (matches `numth.lisp`: `gf_set_data(2, x^8+1) -> ord = 128`, `gf_set_data(3, x^8+1) -> ord = 6400`, `gf_set_data(3, x^8+x+1) -> ord = 4368`).
   - **Deterministic Maxima 5.50.0 Search Order (`numth.lisp` 1:1 parity):**
     - `inc = min(gf_coeff_limit, p)` (with `gf_coeff_limit = 256` default).
     - `n2p_base(i, base)`: interpret integer `i` in radix `base` as polynomial coefficients (`i = base` -> `x`, `i = base + 4` -> `x + 4`).
     - **`gf_irreducible(p, n)`:** for `n == 1` return `x`; otherwise scan `i = 1, 2, ...` forming `x^n + n2p_base(i, inc)` and return the first irreducible polynomial.
     - **`gf_primitive()` (computed in `gf_set_data`):** if `!irred`, set `primitive = None` (`unknown` in `gf_infolist()`). If `n == 1`, use `zn_primroot(p)`. Otherwise scan `i = inc, inc+1, ...` forming `g = n2p_base(i, inc)` and return the first `g` with `gf_primitive_p(g)` (`g^(ord/q) != 1` for all prime divisors `q` of `ord = p^n - 1`, using precomputed `factors(ord)`).
     - **`gf_primitive_poly(p, n)`:** scan `i = inc + 1, ...` forming `f = x^n + n2p_base(i, inc)`; check `(-1)^n * f(0)` is a primitive root mod `p`, `f` is irreducible, and `x^(r/q) mod f` is non-constant for all prime divisors `q` of `r = (p^n - 1)/(p - 1)` not dividing `p - 1`.
     - **`gf_normal()`:** scan `i = inc, inc+1, ...` forming `a = n2p_base(i, inc)` and return the first `a` whose Frobenius matrix `[a, a^p, a^(p^2), ..., a^(p^(n-1))]` has full rank `n` over `GF(p)`.
   - **Discrete Log (`gf_index(a)` / `gf_log(a, g)`):** Pohlig-Hellman using `factors(ord)` + Baby-Step Giant-Step for each prime-power factor `q^e`, combined via CRT (`numth::chinese`). Also support `gf_make_logs()` populating `env.arrays` for `gf_logs[k]` and `gf_powers[k]` (used in `rtest_numth.mac:206-210` and `564-602`).
   - **Minimal Polynomial (`gf_minimal_poly(a)`):** compute Frobenius orbit `a, a^p, a^(p^2), ...` until it repeats (period `d | n`), then expand `prod_{k=0}^{d-1} (z - a^(p^k))` in `GF(p)[z]` (coefficients lie in `GF(p)`, variable is `z`!).
   - **Normal Basis & Matrix Ops:**
     - `gf_normal_basis(elem)`: `n x n` matrix over `GF(p)` whose columns (or rows — verify `rtest_numth.mac:306, 377, 495`: column `j` is the coefficient vector of `elem^(p^j)` from degree `n-1` down to `0`!).
     - `gf_normal_basis_rep(a, mi)`: multiply `mi` by the coefficient column vector of `a` (from degree `n-1` down to `0`) mod `p`, returning a list of length `n`.
     - `gf_matmult(A, B)`, `gf_invert_by_lu(M)`, `gf_determinant(M)`: exact matrix algebra over the active `GF(p^n)` (entries are polynomials reduced mod `(p, red)`, using `gf_add`/`gf_mult`/`gf_inv`).
   - **Extension Field (`ef_*`, `rtest_numth.mac:479-662`):**
     - Elements of `EF` are polynomials in `x` whose coefficients are integers in `[0, p^n - 1]` representing elements of the active base `GF(p^n)` via `gf_n2p`/`gf_p2n`!
     - Implement `ef_set_data(red)`, `ef_minimal_set(red)`, `ef_unset()`, `ef_infolist()` (`[red, prim, card, ord]`), `ef_irreducible_p(f)` (Rabin irreducibility over `GF(q)` where `q = p^n`!), `ef_add`, `ef_sub`, `ef_mult`, `ef_inv`, `ef_div`, `ef_exp`, `ef_l2p`, `ef_p2l`, `ef_invert_by_lu`.
   - **Formatting note:** Convert `FpPoly` back to `Expr` in descending degree order (`c_d*x^d + ... + c_0`) with coefficients in `[0, p-1]` (or formatted via `env.obase` when `obase == 16`!).

### Verification Gate R1.3
```powershell
$env:SUITE="rtest_numth.mac"; cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
```
**Required:** `rtest_numth.mac >= 75%` (`>= 168/223`) and completes in `< 15s`.

## Micro-Batch R1.4 — Full `G-F04` Closure, Scoreboard Update, `AGENTS.md` Update & CI Sign-Off

1. **Add the 5 new F04 suites to `golden_upstream_mac_parity_scoreboard` (`tests/integration/golden_parity.rs:2320-2346`):**
   - Append `"rtest_equal.mac"`, `"rtestconjugate.mac"`, `"rtest_scalarp.mac"`, `"rtestifactor.mac"`, `"rtest_numth.mac"` under `// Phase F04 suites:`.
2. **Update `AGENTS.md`:**
   - Update feature count from `21` to `22` (adding `numth`).
   - Update Section 1 Prime Directive & Active Focus Modules from `G-F03` to **`F05`** once `G-F04` is green (archiving completed `F03`–`F04` summaries into `docs/code_completed/code_completed.md`).
3. **Run the complete verification gate and confirm 0 failures and 0 warnings:**

```powershell
# 1. Full G-F04, G-F03, and G-F02 parity gates (0 failures, 0 regressions)
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture

# 2. Regenerate PARITY_SCOREBOARD.md with all 28 tracked suites
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# 3. Formatting, strict clippy, full workspace tests & doctests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc

# 4. Feature-flag isolation check (all 22 features including numth)
cargo build --workspace --no-default-features
foreach ($feat in @("diff","egraph","cse","codegen","parser","pipeline","tensor","poly","integrate","series","limit","solve","cas","bfloat","matrix","complex","specfn","transform","assume","pattern","eval","numth")) {
  cargo build -p sym-core --no-default-features --features $feat
  if ($LASTEXITCODE -ne 0) { exit 1 }
  cargo build -p maxima-rs --no-default-features --features $feat
  if ($LASTEXITCODE -ne 0) { exit 1 }
}

# 5. WebUI JS & CSS integrity
Get-ChildItem maxima-web/static/js/*.js | ForEach-Object { node --check $_.FullName; if ($LASTEXITCODE -ne 0) { exit 1 } }
python3 scripts/verify_css_classes.py
```
