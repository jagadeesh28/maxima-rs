# `G-F05-remediation_plan_1.md` — Phase F05 `rtest_gcd`, Hang Elimination & 6-Suite `G-F05` Closure Plan

**Target Agent:** Antigravity (Gemini)  
**Verified Baseline (Commit `02d7a4b`):** Four new Phase F05 modules (`sym-core/src/poly/{cre,algebraic,ezgcd,resultant}.rs`) are committed and all **37/37** `poly::` unit tests pass. However, `phase_f05_parity_gates` fails on `rtest_gcd.mac` and **hung for 14+ minutes inside `rtest3.mac`** before reaching `rtest4.mac` and `rtest5.mac`.

| Suite | Gate | Current (`02d7a4b`) | Target | Status / Exact Gap |
| :--- | :---: | :---: | :---: | :--- |
| `rtest_polynomialp.mac` | `G-F05` | **16/17 (94.1%)** | `>= 85%` | **PASS** (+1 trivial fix -> `100.0%`) |
| `rtest_algebraic.mac` | `G-F05` | **37/45 (82.2%)** | `>= 80%` | **PASS** (all 8 failures are unwired `solve`) |
| **`rtest_gcd.mac`** | **`G-F05`** | **3/28 (10.7%)** | **`>= 90%`** | **FAIL — +23 pairs needed** (target `>= 26/28`, achievable `28/28`) |
| **`rtest3.mac`** | **`G-F05`** | **HUNG (14+ min)** | **`>= 65%`** | **BLOCKED — hang in `poly/gcd.rs` + missing loop/ev support** (`>= 164/251`) |
| **`rtest4.mac`** | **`G-F05`** | **Not reached** | **`>= 65%`** | **PENDING — missing `sqfr`, `gfactor`, `ezgcd`, multivariate `factor`** (`>= 78/120`) |
| **`rtest5.mac`** | **`G-F05`** | **Not reached** | **`>= 65%`** | **PENDING — missing `depends`, `gradef`, `logcontract`, `rootscontract`** (`>= 56/85`) |

Execute strictly in micro-batch order (`R1.1` -> `R1.4`). Never mask failures as `Unsupported`, never add `#[ignore]`, never use production `.unwrap()` / `.expect()`, and poll `crate::cancel::is_cancelled()` in every loop (ADR-0008, ADR-0012, ADR-0013, ADR-0014).

## Micro-Batch R1.1 — Fix `rtest_gcd.mac` (`10.7% -> >= 90%`) & Eliminate `poly/gcd.rs` Infinite Loop / Hang

### Root Causes Verified in `02d7a4b`

1. **Lisp-2 Variable/Function Shadowing (`sym-core/src/eval/control.rs:670-679` — breaks 25/28 pairs in `rtest_gcd.mac`):**
   - `rtest_gcd.mac:4-5` executes `makelist((gcd:option, gcd(f,g)), option, [ez, subres, red, spmod])`.
   - Assigning `gcd: ez` sets `env.gcd_alg = GcdAlgorithm::Ez`, so `env.get_var("gcd")` returns `Some(Value::Symbol("ez"))`.
   - In `Stmt::Call`, `control.rs:671` checks `if let Some(bound) = env.get_var(name)` **before** calling `builtins::call_builtin`, so `gcd(1, 1)` is rewritten into `apply_value(env, &Value::Symbol("ez"), &[1, 1])` -> `ez(1, 1)`!
   - That produces `gcds = [ez(1,1), subres(1,1), red(1,1), spmod(1,1), ...]`, causing `every(lambda([e], equal(e, 1)), gcds)` to return `unknown` and every `check_gcd(...)` call to fail.
2. **Missing `%i` Handling in `gcd` (`sym-core/src/eval/builtins.rs:1390-1416` — breaks Pairs #9 & #10):**
   - `Poly::from_expr` (`sym-core/src/poly/mod.rs:304-370`) rejects `Expr::I` as `NotPolynomial`.
   - Consequently `gcd(1+%i, 2+2*%i)` (`#9`, expected `1+%i`) and `gcd(1+%i, -1/2-1/2*%i)` (`#10`, expected `1/2+1/2*%i`) fall through to unevaluated `Value::Call("gcd", ...)`.
3. **Missing 2-Arg `makelist(expr, n)` (`sym-core/src/eval/builtins.rs:327-415` — breaks Pairs #24, #25, #26):**
   - `rtest_gcd.mac:93-118` calls `makelist(block([common_factor], ...), 10)`. `eval_makelist` only matches 0, 3, 4, and 5 arguments.
4. **Missing `random(n)` Builtin (`sym-core/src/eval/env.rs` + `builtins.rs` — breaks Pairs #24, #25, #26):**
   - `rtest_gcd.mac:84` defines `random_polynomial(var)` using `random(3)` and `random(4)`. `random` is not implemented anywhere in `builtins.rs`.
5. **Integer-Only `remainder` / `quotient` (`sym-core/src/eval/builtins.rs:957-978` — breaks Pairs #24, #25, #26):**
   - `rtest_gcd.mac:87` checks `every(lambda([x], equal(remainder(x, common_factor), 0)), gcds)`.
   - `builtins.rs:957` only handles `i64` integers (`a.as_i64(), b.as_i64()`), returning unevaluated `remainder(...)` for all polynomials.
6. **Infinite Loop & Missing `is_cancelled()` in `sym-core/src/poly/gcd.rs` (causes the 14+ minute `rtest3.mac` hang & SF bug 3832 blowup at `rtest_gcd.mac:122`):**
   - `poly_divrem` (`gcd.rs:43`), `content_in_var` (`gcd.rs:186`), `pseudo_rem_var` (`gcd.rs:231`), and `multivar_gcd_var` (`gcd.rs:292`) have **zero `crate::cancel::is_cancelled()` checks**, defeating `eval_with_deadline`'s 10-second watchdog.
   - In `multivar_gcd_var` (`gcd.rs:292-304`), if `pseudo_rem_var` hits its `guard > 1_000` break (`gcd.rs:255`), `r` still has `degree_in_var(&r, var_idx) >= degree_in_var(&v, var_idx)`, turning `while !v.is_zero()` into an **unbounded infinite loop**.
   - `poly/rat.rs` (`to_fraction`, `Fraction::reduce`) and `poly/factor.rs` (`yun_square_free`, `factor_poly_list`) also lack `is_cancelled()` polling.

### Exact Fixes

1. **Prevent Option-Variable Shadowing of Builtins (`sym-core/src/eval/control.rs:670-679`):**
   Replace lines 670–679 with:
   ```rust
   // Check if `name` is bound to a lambda / callable variable in dynamic scope.
   // In Maxima (Lisp-2), option variables that share a name with a built-in function
   // (e.g. `gcd : spmod; gcd(a, b)`) must NEVER shadow the built-in function in call position.
   if let Some(bound) = env.get_var(name)
       && bound.as_symbol_name() != Some(name.as_str())
   {
       let should_invoke_bound = match &bound {
           Value::Lambda(_, _) | Value::SubscriptedFn(_, _) => true,
           Value::Symbol(_) => !builtins::is_option_named_builtin(name),
           _ => false,
       };
       if should_invoke_bound {
           return apply_value(env, &bound, &args);
       }
   }
   ```
   Add `pub fn is_option_named_builtin(name: &str) -> bool` in `sym-core/src/eval/builtins.rs`:
   ```rust
   pub fn is_option_named_builtin(name: &str) -> bool {
       matches!(
           name,
           "gcd"
               | "ratvars"
               | "algebraic"
               | "factor"
               | "expand"
               | "ratexpand"
               | "ratsimp"
               | "fullratsimp"
               | "float"
               | "bfloat"
               | "numer"
               | "diff"
               | "integrate"
               | "limit"
               | "sum"
               | "product"
               | "solve"
               | "taylor"
               | "trigsimp"
               | "trigexpand"
               | "trigreduce"
               | "radcan"
               | "exponentialize"
               | "demoivre"
               | "logexpand"
               | "radexpand"
               | "domain"
               | "abs"
               | "sign"
               | "csign"
               | "realpart"
               | "imagpart"
               | "conjugate"
               | "log"
               | "ln"
               | "sqrt"
       )
   }
   ```

2. **Handle `%i` in `"gcd"` (`sym-core/src/eval/builtins.rs:1390-1416`):**
   Add two tiny recursive helpers (`subst_i_to_marker` replacing `Expr::I` with `Expr::var("__maxima_imag_i__")`, and `subst_marker_to_i` restoring `Expr::I`) inside the `"gcd"` arm before calling `Poly::from_expr`:
   ```rust
   let ea_p = subst_i_to_marker(&ea);
   let eb_p = subst_i_to_marker(&eb);
   if let (Ok(pa), Ok(pb)) =
       (crate::poly::Poly::from_expr(&ea_p), crate::poly::Poly::from_expr(&eb_p))
   {
       let g = crate::poly::maxima_poly_gcd(&pa, &pb, env.gcd_alg);
       let g_expr = subst_marker_to_i(&g.to_expr());
       return Ok(Value::Expr(crate::simp::simp_with_ctx(
           &g_expr,
           &env.simp_ctx(),
       )));
   }
   ```
   Verify: `gcd(1+%i, 2+2*%i)` -> `1+%i`; `gcd(1+%i, -1/2-1/2*%i)` -> `1/2+1/2*%i`.

3. **Add 2-Arg `makelist(expr, n)` (`sym-core/src/eval/builtins.rs:328`):**
   Add this arm right after `[] => Ok(Value::List(vec![])),`:
   ```rust
   [expr, count_stmt] => {
       let n = eval_stmt(env, count_stmt)?.as_i64().ok_or_else(|| {
           EvalError::Runtime("makelist count must be an integer".into())
       })?;
       if n <= 0 {
           return Ok(Value::List(vec![]));
       }
       let mut out = Vec::with_capacity(n as usize);
       for _ in 0..n {
           if crate::cancel::is_cancelled() {
               return Err(EvalError::Cancelled);
           }
           out.push(eval_stmt(env, expr)?);
       }
       Ok(Value::List(out))
   }
   ```

4. **Add Deterministic Per-`Env` `random(x)` (`sym-core/src/eval/env.rs` & `builtins.rs`):**
   - In `Env` (`env.rs`), add `pub rng_state: u64` initialized to `0x9e37_79b9_7f4a_7c15` (zero global mutable state per ADR-0013) with method:
     ```rust
     pub fn next_random_u64(&mut self) -> u64 {
         self.rng_state = self.rng_state.wrapping_add(0x9e37_79b9_7f4a_7c15);
         let mut z = self.rng_state;
         z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
         z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
         z ^ (z >> 31)
     }
     ```
   - In `builtins.rs`, add `"random"`:
     ```rust
     "random" => match args.as_slice() {
         [v] => {
             if let Some(n) = v.as_i64()
                 && n > 0
             {
                 let r = (env.next_random_u64() % (n as u64)) as i64;
                 return Ok(Value::int(r));
             }
             if let Some(f) = v.as_f64()
                 && f > 0.0
                 && f.is_finite()
             {
                 let u = (env.next_random_u64() >> 11) as f64 / ((1u64 << 53) as f64);
                 if let Some(r) = crate::parser::parse_exact_rational(&format!("{}", u * f)) {
                     return Ok(Value::Expr(Expr::Const(r)));
                 }
             }
             Err(EvalError::Runtime("random expects a positive number".into()))
         }
         _ => Err(EvalError::Runtime("random expects 1 arg".into())),
     },
     ```

5. **Upgrade `"remainder"`, `"quotient"`, and `"divide"` for Polynomials (`sym-core/src/eval/builtins.rs:957-978`):**
   - Keep the fast `i64` path when both args are integers.
   - Otherwise, convert `a` and `b` via `as_expr()` + `simp_with_ctx(&env.resolve_expr(...))`, parse with `Poly::from_expr`, and call `crate::poly::gcd::poly_divrem(&pa, &pb)`:
     - `"remainder"` returns `Value::Expr(crate::simp::simp_with_ctx(&rem.to_expr(), &env.simp_ctx()))`.
     - `"quotient"` returns `Value::Expr(crate::simp::simp_with_ctx(&quot.to_expr(), &env.simp_ctx()))`.
     - `"divide"` returns `Value::List(vec![quot_val, rem_val])`.
   - Accept optional 3rd argument `[a, b, _var]` (remapping `var` to variable index 0 if present so univariate division in `var` works).

6. **Fix Infinite Loop & Add `is_cancelled()` Polling Across `poly/gcd.rs`, `poly/rat.rs`, and `poly/factor.rs`:**
   - In `sym-core/src/poly/gcd.rs`:
     - **`poly_divrem` (`gcd.rs:43`):** Check `if crate::cancel::is_cancelled() { return None; }` at top of `while let Some(lt)`.
     - **`content_in_var` (`gcd.rs:186`):** Check `if crate::cancel::is_cancelled() { return Poly::constant(BigRational::one(), p.ctx.clone()); }` at top of `for c in coeffs`.
     - **`pseudo_rem_var` (`gcd.rs:231`):** Check `if crate::cancel::is_cancelled() { return Poly::zero(r.ctx.clone()); }` at top of `while !r.is_zero()`. Also bail early if `r.terms().len() > 4_000` (prevents exponential PRS blowup from wedging the thread).
     - **`multivar_gcd_var` (`gcd.rs:262-307`):**
       1. Add fast exact-divisibility shortcut **before** the PRS loop:
          ```rust
          if poly_div_exact(&u, &v).is_some() {
              return g_cont.mul(&v);
          }
          ```
          (This solves SF bug 3832 at `rtest_gcd.mac:122` in `< 1 ms`!)
       2. In `while !v.is_zero()`: add `if crate::cancel::is_cancelled() { return g_cont; }`, add a loop bound `prs_steps += 1; if prs_steps > 256 { return g_cont; }`, AND assert strict degree decrease:
          ```rust
          let deg_v = degree_in_var(&v, var_idx);
          let r = pseudo_rem_var(&u, &v, var_idx);
          if r.is_zero() {
              u = v;
              break;
          }
          if degree_in_var(&r, var_idx) >= deg_v {
              // Guarded exit: pseudo_rem_var aborted or did not reduce degree; avoid infinite loop.
              return g_cont;
          }
          ```
   - In `sym-core/src/poly/rat.rs`:
     - Add `if crate::cancel::is_cancelled() { return Err(PolyError::NotPolynomial("cancelled")); }` at entry of `to_fraction`.
     - In `Fraction::reduce`: check `if crate::cancel::is_cancelled() { return self; }` before `poly_gcd`.
   - In `sym-core/src/poly/factor.rs`:
     - Poll `crate::cancel::is_cancelled()` in `yun_square_free` (`while !z.is_zero()`), `factor_poly_list` (`for (sf, mult) in sqf`), and `factor_square_free_cz`.

### Verification Gate R1.1

```powershell
$env:SUITE="rtest_gcd.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
$env:SUITE="rtest3.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
$env:SUITE="rtest4.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
$env:SUITE="rtest5.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
```

**Required:** `rtest_gcd.mac >= 90%` (expected `27–28/28`), and `rtest3.mac`, `rtest4.mac`, `rtest5.mac` all finish cleanly without hanging (record their exact baseline pass counts and top mismatch samples before starting `R1.2`).

## Micro-Batch R1.2 — Close `rtest_polynomialp.mac` (`100%`), Wire `solve` for `rtest_algebraic.mac` (`>= 90%`), & Upgrade `eval_ev`

### Root Causes Verified in `02d7a4b`

1. **`rtest_polynomialp.mac` Pair #17 (`sym-core/src/eval/builtins.rs:1574-1580`):**
   - `x[1]` evaluates to `Value::SubscriptedFn("x", [Value::Expr(1)])`.
   - `Value::as_expr()` (`sym-core/src/eval/value.rs:112-140`) returns `None` for `Value::SubscriptedFn`, so `polynomialp(x[1], [z])` immediately returns `false`.
2. **`rtest_algebraic.mac` Pairs #8, #11, #14, #17, #20, #23, #26, #29 (`builtins.rs`):**
   - `"solve"` is **not wired** in `builtins.rs` (even though `crate::solve::solve` exists in `sym-core/src/solve/mod.rs:49`).
   - `sol : solve(eq, z)` therefore returns `Value::Call("solve", [eq, z])`, causing `map(lambda([s], ratsimp(subst(s, eq))), sol)` to fail with `ERR(runtime error: subst 2-arg expects eq or list)`.
   - Wiring `"solve"` also unblocks `rtest4.mac:39` (`solve([exp, %])`).
3. **`eval_ev` Missing F05 Modifiers (`sym-core/src/eval/builtins.rs:223-280`):**
   - `rtest3.mac` and `rtest4.mac` heavily use `ev(e, algebraic)`, `ev(e, exponentialize)`, `ev(e, demoivre)`, `ev(e, ratexpand)`, `ev(e, trigreduce)`, `ev(e, diff)`, `ev(e, bfloat)`, and `ev(e, sin)` / `ev(e, f)`. Currently `eval_ev` ignores all of these flags.

### Exact Fixes

1. **Support `Value::SubscriptedFn` in `polynomialp` (`sym-core/src/eval/builtins.rs:1567-1600`):**
   Add a local conversion helper inside the `"polynomialp"` arm:
   ```rust
   fn val_to_poly_expr(v: &Value) -> Option<Expr> {
       match v {
           Value::SubscriptedFn(name, subs) => {
               let sub_exprs: Option<Vec<Expr>> = subs.iter().map(val_to_poly_expr).collect();
               Some(Expr::Call(format!("{name}[]"), sub_exprs?))
           }
           other => other.as_expr(),
       }
   }
   ```
   Use `val_to_poly_expr(expr_v)` and `items.iter().filter_map(val_to_poly_expr).collect()` for `vars`. Verify `rtest_polynomialp.mac` reaches **17/17 (100.0%)**.

2. **Wire `"solve"` Builtin (`sym-core/src/eval/builtins.rs`):**
   Add `"solve"` match arm:
   - **Single equation / expression (`[eq_v]` or `[eq_v, var_v]`):**
     - Convert `eq_v`: if `Value::Eq(l, r)` or `Value::Rel(RelOp::Eq, l, r)`, form `Expr::sub(l_e, r_e)`; else `eq_v.as_expr()`.
     - Determine `var`: from `var_v.as_symbol_name()`, or if 1-arg, pick the sole variable in `eq_expr.variables()`.
     - Call `crate::solve::solve(&eq_expr, var)` (feature-gated `#[cfg(feature = "solve")]`), simplify each root with `env.simp_ctx()`, and return `Value::List` of `Value::Eq(Box::new(Value::Symbol(var.to_string())), Box::new(Value::Expr(root)))`.
   - **System of equations (`[Value::List(eqs)]` or `[Value::List(eqs), Value::List(vars)]`):**
     - Collect equations as `lhs - rhs` expressions, collect variables (explicit or union of `variables()`), call `crate::solve::algsys(&eq_exprs, &var_names)`, and return `Value::List` of solution lists `[var1 = val1, var2 = val2, ...]`.

3. **Extend `eval_ev` (`sym-core/src/eval/builtins.rs:223-310`):**
   - Save `let prev_alg = env.algebraic;` and restore it before returning (including on early `Err` via a small helper or restoring before `?` returns).
   - Recognize `"algebraic"` (sets `env.algebraic = true`), `"exponentialize"`, `"demoivre"`, `"trigreduce"`, `"ratexpand"` (sets `do_expand = true`), `"diff"` (evaluates quoted `'diff(...)` / `Expr::Derivative`), and `"bfloat"` (applies `crate::bfloat::bfloat`).
   - Also allow `Stmt::Rel(RelOp::Eq, lhs, rhs)` where `lhs` is a non-variable expression (e.g. `ev(cos(x)^2 - sin(x)^2, sin(x)^2 = 1 - cos(x)^2)` at `rtest4.mac:15`) by applying `subst_value(&rhs_val, &lhs_val, &val)` after evaluating `expr_stmt`!

### Verification Gate R1.2

```powershell
$env:SUITE="rtest_polynomialp.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
$env:SUITE="rtest_algebraic.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
```

**Required:** `rtest_polynomialp.mac == 17/17 (100.0%)`, `rtest_algebraic.mac >= 85%` (keeping `>= 80%` gate green).

## Micro-Batch R1.3 — Close `rtest4.mac` (`>= 65%`) & `rtest5.mac` (`>= 65%`)

### Root Causes Verified in `02d7a4b`

1. **`rtest4.mac` (120 pairs, need `>= 78` — 47 pairs are polynomial/rational/factoring):**
   - `sqfr`, `gfactor`, `ezgcd`, `xthru`, `combine`, `multthru`, `factorsum`, `zeroequiv` are **not wired** in `builtins.rs`.
   - `poly::factor` (`sym-core/src/poly/factor.rs:23`) immediately bails on `p.nvars() != 1` (returns unfactored expression), does not factor integers (`factor(2^63-1)` at `rtest4.mac:132`), and does not factor rational quotients (`factor(num/den)` at `rtest4.mac:138, 156`).
2. **`rtest5.mac` (85 pairs, need `>= 56` — 29 pairs are `depends`/`gradef`/`diff`, 7 pairs are `logcontract`/`rootscontract`, 2 pairs are `partition`):**
   - `depends`, `gradef`, `logcontract`, `rootscontract`, and `partition` are **not wired** in `builtins.rs`.
   - `diff` in `builtins.rs:1939` ignores declared dependencies (`depends(f, [x, y], [x, y], t)`) and custom derivatives (`gradef`), does not differentiate `'integrate(f(x, y), y, g(x), h(x))` via Leibniz's rule (`rtest5.mac:82`), and does not reject constant differentiation variables (`diff(%pi, %pi)` / `diff(x, rat(2/3))` at `rtest5.mac:158-162`).

### Exact Fixes

1. **Add `sqfr`, `gfactor`, `ezgcd`, and Multivariate/Integer/Rational `factor` (`sym-core/src/poly/factor.rs` & `builtins.rs`):**
   - **`sqfr(expr)`:** Expose `pub fn sqfr(expr: &Expr) -> Expr` in `poly/factor.rs` using `yun_square_free` (and multivariate content + square-free decomposition by variable). Wire `"sqfr"` in `builtins.rs` (clears `rtest4.mac:177`).
   - **`gfactor(expr)`:** Expose `pub fn gfactor(expr: &Expr) -> Expr` in `poly/factor.rs`:
     - Factor numerator and denominator separately when `expr` is `Expr::Div(n, d)` and cancel common factors over $\mathbb{Q}[i]$ (clears `rtest4.mac:390`).
     - After factoring over $\mathbb{Q}$, split irreducible even-degree sums of squares ($u^2 + v^2 = (u - i v)(u + i v)$) and quadratic factors $a x^2 + b x + c$ whose discriminant $\Delta = b^2 - 4 a c = -k^2$ is a negative perfect square into $(2 a x + b - i k)(2 a x + b + i k) / (4 a)$ (clears `rtest4.mac:179` `x^4-1` and `rtest4.mac:193` `x^4+y^4`).
   - **`ezgcd(p, q)`:** Wire `"ezgcd"` in `builtins.rs` calling `maxima_poly_gcd(&pa, &pb, GcdAlgorithm::Ez)` and `poly_div_exact` to return `[g, p/g, q/g]` (handling `Value::SubscriptedFn` variables like `y[4], y[5]` via marker substitution so `rtest4.mac:206, 217` both pass!).
   - **Upgrade `factor` (`poly/factor.rs` & `builtins.rs:1929`):**
     - Integer constant `n` (`|n| > 1`): factor via `crate::numth::ifactors` into product of `p^e` (`rtest4.mac:132`).
     - Rational `Expr::Div(n, d)`: factor `n` and `d` separately, cancel common factors, and respect `dontfactor` list on `Env` (`rtest4.mac:138, 156`).
     - Non-polynomial kernels like `%e^(3*x) + 1`: substitute `u = %e^x` -> factor `u^3 + 1 = (u+1)(u^2-u+1)` -> substitute back (`rtest4.mac:140`).
     - Multivariate polynomials (`p.nvars() > 1`): extract variable-by-variable content (`content_in_var`), factor content and primitive part recursively, plus detect bilinear/grouping factorizations (`A(x)*B(y) + C(x)*B(y)`) and difference of squares (`rtest4.mac:134, 144, 197`).
   - **Wire `"xthru"`, `"combine"`, `"multthru"`, `"factorsum"`, `"zeroequiv"`, `"partition"` in `builtins.rs`:**
     - `"xthru"` / `"combine"`: combine fractions over common denominator without expanding numerator powers (`rtest4.mac:108, 124`).
     - `"multthru"`: distribute a factor `[a, b]` or top-level product/quotient over an additive sum (`rtest4.mac:112, 118, 120`).
     - `"partition"`: `[expr, var]` -> split additive sum or multiplicative product into `[free_of_var, depends_on_var]` (`rtest5.mac:11-14`).
     - `"zeroequiv"`: `[expr, var]` -> simplify `trigsimp(ratsimp(expr))`; if `0` return `true`; else evaluate at 3 random real points in `[0.3, 1.7]`: if any nonzero finite value -> `false`, if `expr` has extra free variables -> `dontknow` (`rtest4.mac:50-55`).

2. **Add `depends`, `gradef`, Cycle-Safe Chain Rule in `diff`, `logcontract`, and `rootscontract` (`env.rs` + `builtins.rs` — closes `rtest5.mac`):**
   - In `Env` (`sym-core/src/eval/env.rs`), add:
     - `pub dependencies: BTreeMap<String, Vec<String>>` (cleared in `kill(all)` / `kill(var)`).
     - `pub gradefs: BTreeMap<String, (Vec<String>, Vec<Expr>)>` (cleared in `kill(all)` / `kill(fn)`).
     - `pub rootsconmode: String` (default `"true"`, reset in `kill(all)`).
   - Wire `"depends"` in `builtins.rs`: takes pairs `(f1, deps1, f2, deps2, ...)` where each `f_i` or `deps_i` may be a symbol, subscripted var (`x[1]`), or list; records dependencies in `env.dependencies` and returns the list `[f1(d1, ...), ...]`.
   - Wire `"gradef"` in `builtins.rs`: `gradef(f(x, y), dx, dy)` records `(params, partials)` in `env.gradefs` and returns `f(x, y)`.
   - Upgrade `"diff"` (`builtins.rs:1939`):
     - Reject constant differentiation variables (`Expr::Const(_)`, `Expr::Pi`, `Expr::E`, `Expr::I`) with `Err(EvalError::Runtime("diff: second argument must be a variable".into()))` (fixes `rtest5.mac:158, 161`).
     - Support multi-variable syntax `diff(e, v1, n1, v2, n2, ...)` (`rtest4.mac:31`, `rtest5.mac:116`).
     - Apply `env.gradefs` when differentiating `Expr::Call(f, args)` and apply `env.dependencies` chain rule with a `visited: HashSet<String>` cycle guard (fixes `rtest5.mac:91-154` and `166-173`, ~25 pairs!).
     - Handle Leibniz's rule for `diff('integrate(f, y, g, h), x)` (`rtest5.mac:82`).
   - Wire `"logcontract"` and `"rootscontract"` in `builtins.rs`:
     - `logcontract`: combine `a*log(u) + b*log(v) -> log(u^a * v^b)` for integer coefficients and simplify `ratsimp` of products (`rtest5.mac:17-30`).
     - `rootscontract`: combine `a^(1/p) * b^(1/q)` respecting `env.rootsconmode` (`false`, `true`, `all`) (`rtest5.mac:35-66`).

### Verification Gate R1.3

```powershell
$env:SUITE="rtest4.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
$env:SUITE="rtest5.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
```

**Required:** `rtest4.mac >= 65%` (`>= 78/120`) and `rtest5.mac >= 65%` (`>= 56/85`).

## Micro-Batch R1.4 — Close `rtest3.mac` (`>= 65%`), Full `G-F05` Gate, Zero-Regression & Scoreboard Regeneration

### Root Causes Verified in `02d7a4b`

`rtest3.mac` has **251 pairs** (need `>= 164` passing = `65%`). Because **70 pairs (27.9%)** test 2D ASCII display (`print_string_2d`, scheduled for Phase F10), almost all of the remaining **181 pairs** must pass. The primary blockers in `rtest3.mac` are:

1. **Loop Syntax Gaps (`sym-core/src/eval/parser.rs:268-319, 602` — ~15 pairs):**
   - `for a from -3 step 7 thru 26 do ...` (`rtest3.mac:12, 31, 42`): `parser.rs:278` only parses `for var : start`, not `for var from start`.
   - `thru 10 while x # 0 do ...` (`rtest3.mac:46`) and `do (...)` (`rtest3.mac:52`): `parser.rs:602` does not dispatch on `thru` or `do`.
2. **Missing `define`, `ldisplay`, `ldisp`, `remvalue` / `kill(functions, values, arrays)` (`builtins.rs` — ~10 pairs):**
   - `rtest3.mac:12, 42, 60` call `ldisplay` / `ldisp` (should return `Value::Done`).
   - `rtest3.mac:51` calls `define(df(x), diff(f(x), x))` (evaluates RHS and registers `FuncDef`).
   - `rtest3.mac:50-58` runs `newton(sqr, 1000)` with `numer: true`; ensure `eval_binary` converts rationals to `f64` when `env.get_var("numer") == Some(Value::Bool(true))` so `guess` converges in ~12 steps instead of growing `BigRational` bit-lengths exponentially.
3. **Hyperbolic `trigsimp` / `trigreduce` / `sech` / `coth` (`sym-core/src/maxima_ops.rs` & `builtins.rs` — ~15 pairs):**
   - `rtest3.mac:227-265` tests `trigsimp` with `sec(x)`, `sech(x)`, `coth(x)`, `tanh(x)`.
   - `tan_to_sin_cos` (`maxima_ops.rs:448`) only converts `tan` and `tanh` — it does NOT convert `sec(u) -> 1/cos(u)`, `csc(u) -> 1/sin(u)`, `cot(u) -> cos(u)/sin(u)`, `sech(u) -> 1/cosh(u)`, `csch(u) -> 1/sinh(u)`, `coth(u) -> cosh(u)/sinh(u)`! Converting those before `ratsimp` + `egraph_simplify` clears the `trgsmp.dem` block in `rtest3.mac:225-268`.
4. **Remaining `rtest3.mac` Mismatches:**
   - After landing items 1–3, inspect the top 10 mismatch samples printed by `SUITE=rtest3.mac` and close any remaining evaluator/simplifier gaps (such as `reset(...)` returning the list of reset variable names, `throw`/`catch` unwinding cleanly inside `block`, and `sinh(acosh(x))`/`sinh(atanh(x))` under `triginverses: all` at `rtest3.mac:270-275`) until `rtest3.mac >= 65%` (`>= 164/251`).

### Exact Fixes

1. **Extend Loop Parser (`sym-core/src/eval/parser.rs`):**
   - At line 278, accept `else if self.eat(":") || self.eat_keyword("from") { start = Some(Box::new(self.parse_or()?)); }`.
   - At line 602, expand the loop trigger to:
     ```rust
     if self.peek_keyword("for")
         || self.peek_keyword("thru")
         || self.peek_keyword("while")
         || self.peek_keyword("unless")
         || self.peek_keyword("do")
     {
         return self.parse_for();
     }
     ```
2. **Add `define`, `ldisplay`, `ldisp`, and `catch`/`throw` in `builtins.rs` / `control.rs`:**
   - `ldisplay` / `ldisp`: return `Ok(Value::Done)`.
   - `define(f(args...), rhs)` in `try_eval_special_form`: evaluate `rhs` to `val`, convert back via `value_to_stmt(&val)`, and insert `FuncDef` into `env.funcs`.
3. **Expand Reciprocal Trig/Hyperbolic Functions in `maxima_ops::tan_to_sin_cos` (`sym-core/src/maxima_ops.rs:448`):**
   - Handle `Expr::Call("sec", [u]) => 1/cos(u)`, `"csc" => 1/sin(u)`, `"cot" => cos(u)/sin(u)`, `"sech" => 1/cosh(u)`, `"csch" => 1/sinh(u)`, `"coth" => cosh(u)/sinh(u)`.
4. **Add the 6 F05 Suites to `golden_upstream_mac_parity_scoreboard` (`tests/integration/golden_parity.rs`):**
   - Ensure `rtest_gcd.mac`, `rtest_algebraic.mac`, `rtest_polynomialp.mac`, `rtest3.mac`, `rtest4.mac`, and `rtest5.mac` are included in the scoreboard table, then regenerate `docs/audits/PARITY_SCOREBOARD.md` and update `AGENTS.md` to mark `G-F05` closed and advance active workstream to `F06`.

### Final Verification Gate (`G-F05` Closure Checklist)

Run every command below and confirm zero failures and zero warnings before committing:

```powershell
# 1. All 6 G-F05 suites green
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture

# 2. Zero regressions on G-F02, G-F03, G-F04 and full workspace
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc

# 3. Formatting, clippy & feature-flag isolation
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --no-default-features

# 4. Regenerate scoreboard
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
```
