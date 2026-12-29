# G-F09 Remediation Plan 1 — Audit Findings, Corrections & Gate Closure

> **Target Agent:** Antigravity (`Gemini Helium High`)
> **Baseline Audited:** Commit `849c18b` (`feat(solve,matrix,eval): Phase F09 core implementation (5/7 G-F09 gates passing)`)
> **Goal:** Close the remaining 2 open `G-F09` parity gates (`rtest_algsys.mac` >= 80%, `rtest8.mac` >= 70%), apply minor audit hygiene fixes, verify full `G-F03`–`G-F09` non-regression, and finalize Phase F09.

---

## 1. Phase F09 Code Audit & Status of Task 6

### Clarification on Task 6 ("Implement matrix decompositions and eigen")

**Task 6 is already implemented and passing.** Antigravity completed all 6 core implementation batches (`F09.0`–`F09.5`) in commit `849c18b`, including:

- `sym-core/src/matrix/decomp.rs` (447 LOC, 0 `.unwrap()`, 7 `is_cancelled()` guards): `echelon`, `rref`, `triangularize`, `rank`, `nullspace`, `columnspace`, `lu_factor`, `cholesky`, `gramschmidt`, `ematrix`, `col`, `row`, `setelmx`, `submatrix`, `addrow`, `addcol`.
- `sym-core/src/matrix/eigen.rs` (186 LOC, 0 `.unwrap()`, 2 `is_cancelled()` guards): `eigenvalues_with_mult`, `eigenvectors`, `similaritytransform`, `matrixexp`.
- `sym-core/src/eval/builtins.rs` (25 matrix builtins wired) and `maxima-rs/src/prelude.rs` re-exports.
- Verification confirmed in the run log: `matrix_bareiss` **11/11 PASS**, `matrix_fidelity` **7/7 PASS**, and `rtest8.mac` matrix tests (`echelon`, `triangularize`, `rank`, `charpoly`) all PASS. Antigravity simply left Task 6 unchecked in its internal scratch checklist while pivoting to close `rtest_algsys.mac` and `rtest8.mac`.

### Current `G-F09` Parity Gate Scoreboard (Commit `849c18b`)

| Suite | Current Score | Gate Target | Gap | Status |
| :--- | :---: | :---: | :---: | :---: |
| `rtest_tmlinsolve.mac` | 11/11 (100.0%) | >= 85% | +15.0% | PASS |
| `rtestode.mac` | 96/109 (88.1%) | >= 85% | +3.1% | PASS |
| `rtestode_zp.mac` | 24/30 (80.0%) | >= 75% | +5.0% | PASS |
| `rtest_dot.mac` | 56/72 (77.8%) | >= 75% | +2.8% | PASS |
| `rtest_nfloat.mac` | 35/51 (68.6%) | >= 65% | +3.6% | PASS |
| `rtest_algsys.mac` | 56/75 (74.7%) | >= 80% (60/75) | **-4 pairs** | **OPEN** |
| `rtest8.mac` | 117/215 (54.4%) | >= 70% (151/215) | **-34 pairs** | **OPEN** |

### Code Quality & Safety Audit Findings

1. **Zero production `.unwrap()` / `.expect()`** across all 17 audited F09 files (`solve/*.rs`, `matrix/*.rs`, `transform/{bvp,laplace}.rs`, `specfn/hypgeo.rs`).
2. **Zero leftover `diag_` tests** or debug `println!` statements.
3. **Pre-F09 cancellation fixes verified:** `specfn/hypgeo.rs` has 10 `is_cancelled()` guards and `transform/laplace.rs` has 8.
4. **Minor hygiene gap (Batch R1.0):** `sym-core/src/solve/ode.rs`, `sym-core/src/solve/ode_first.rs`, `sym-core/src/solve/ode_second.rs`, and `sym-core/src/transform/bvp.rs` have **0** `is_cancelled()` guards. Add entry-point checks in Batch R1.0.
5. **Root causes blocking the 2 open gates:**
   - **`rtest_algsys.mac` (-4 pairs):**
     - `#11`: Mathematically correct 4-branch `%r1..%r4` solution, but branch order (`z = -2` before `z = 2` and `+sqrt` before `-sqrt`) flips `%r` indices.
     - `#51`: Exact complex roots are found, but complex quotients like `(-16/9 + 32/9*%i) / (-32/9 - 16/9*%i)` are not rationalized (`-> -%i`) before deduping.
     - `#24` (`p1, p2` degree-4 system) & `#33`/`#46`/`#49`/`#50`: Resultant elimination stalls without invoking the existing `grobner::reduced_grobner_basis` fallback.
   - **`rtest8.mac` (-34 pairs):**
     - **QUADPACK family missing (~20–28 pairs):** `quad_qag`, `quad_qagi`, `quad_qawc`, `quad_qawo`, `quad_qawf`, and `quad_qaws` are unimplemented (0 hits in `sym-core/src/`). In addition, `quad_qags` (lines 3370–3433 of `builtins.rs`) only evaluates pure `Expr::eval(&m)` and fails on nested `find_root(...)` or user-defined functions (`g(z)`).
     - **Comparison & `reset(...)` bugs (~10–15 pairs):** `complex_float_approx_equal` (lines 5842–5848) fails when an imaginary part is `1e-16` vs `0.0` (`tol * 1e-16 = 1e-28 < 1e-16`); `float_approx_equal` (lines 5891–5909) rejects `Value::List` and `Expr::Bfloat`; `Env::defmvar_default` (`env.rs:626`) is missing `float_approx_equal_tolerance` and `find_root_*` defaults.
     - **`bfallroots` complex/bfloat bug (~10–14 pairs):** `builtins.rs:3103` uses `Poly::from_expr` (rational-only!), so every `bfallroots` call with `%i` or bfloat coefficients returns unevaluated.
     - **`augcoefmatrix` / `coefmatrix` & `solve` edge cases (~6–8 pairs):** `augcoefmatrix` (`#52`) is missing; `algsys([x^4+1],[x])` (`#30`) falls back to floats instead of symbolic roots; `solve` misses factored products with non-`x` factors (`#36`), non-symbol targets like `f(x)` (`#37`), and symbolic Cardano cubics (`#41`).

---

## 2. Strict Execution Rules

- Execute batches **strictly in order**: `R1.0 -> R1.1 -> R1.2 -> R1.3`.
- Never weaken or bypass any parity gate threshold in `tests/integration/golden_parity.rs`.
- Never add `.unwrap()` or `.expect()` in production library code (`sym-core/src/**`).
- Keep all edits gated cleanly behind `#[cfg(feature = "...")]` (`complex`, `bfloat`) so `--no-default-features` compiles cleanly.
- After every batch, run its exact PowerShell verification command before moving on.

---

## 3. Batch R1.0 — Cancellation Hygiene (`ode*.rs`, `bvp.rs`) & Missing `defmvar_default` Entries

### 3.1 Add `is_cancelled()` Entry Guards

Add `if crate::cancel::is_cancelled() { return None; }` (or the matching `Err`/empty return) at the top of the main entry functions in:

1. `sym-core/src/solve/ode.rs` — top of `ode2(...)` and `ic1(...)` / `ic2(...)` / `bc2(...)`.
2. `sym-core/src/solve/ode_first.rs` — top of `solve_first_order(...)` and inside its integrating-factor search loop.
3. `sym-core/src/solve/ode_second.rs` — top of `solve_second_order(...)`.
4. `sym-core/src/transform/bvp.rs` — top of `solve_bvp(...)` and inside its shooting/iteration loop.

### 3.2 Register Missing Numeric & Root-Finding `DEFMVAR` Defaults

In `sym-core/src/eval/env.rs` inside `Env::defmvar_default(name: &str)` (right before `_ => None,` at line 672), add:

```rust
            "float_approx_equal_tolerance" => Some(Value::Expr(Expr::constant(
                crate::rational::Rat::from_f64(1e-12),
            ))),
            "find_root_abs" => Some(Value::Expr(Expr::constant(
                crate::rational::Rat::from_f64(0.0),
            ))),
            "find_root_rel" => Some(Value::Expr(Expr::constant(
                crate::rational::Rat::from_f64(0.0),
            ))),
            "find_root_error" => Some(Value::Bool(true)),
            "bf_find_root_abs" => Some(Value::Expr(Expr::int(0))),
            "bf_find_root_rel" => Some(Value::Expr(Expr::int(0))),
            "bf_find_root_error" => Some(Value::Bool(true)),
            "polyfactor" => Some(Value::Bool(false)),
            "rootsepsilon" => Some(Value::Expr(Expr::constant(
                crate::rational::Rat::from_f64(1e-7),
            ))),
            "programmode" => Some(Value::Bool(true)),
            "solveradcan" => Some(Value::Bool(false)),
            "realonly" => Some(Value::Bool(false)),
```

### Verification (Batch R1.0)

```powershell
cargo check --workspace --all-targets
```

---

## 4. Batch R1.1 — Close `rtest_algsys.mac` (56/75 -> >= 62/75, Gate >= 80%)

You only need **+4 pairs** to pass the 80% (60/75) gate. Implement these 4 targeted fixes in `sym-core/src/solve/alg.rs`:

### 4.1 Rationalize Complex Quotients & Simplify Solutions Before Deduplication (Fixes `#51`, +1 pair)

In `sym-core/src/solve/alg.rs`, add a helper `simplify_algsys_value(e: &Expr) -> Expr` that rationalizes constant complex quotients `Div(a + b*%i, c + d*%i) -> ((a*c + b*d) + (b*c - a*d)*%i) / (c^2 + d^2)` using exact `BigRational` arithmetic when `num` and `den` have no free variables:

```rust
fn split_rat_complex(e: &Expr) -> Option<(BigRational, BigRational)> {
    match e {
        Expr::Const(r) => Some((r.clone(), BigRational::zero())),
        Expr::I => Some((BigRational::zero(), BigRational::one())),
        Expr::Neg(a) => {
            let (r, i) = split_rat_complex(a)?;
            Some((-r, -i))
        }
        Expr::Add(a, b) => {
            let (r1, i1) = split_rat_complex(a)?;
            let (r2, i2) = split_rat_complex(b)?;
            Some((r1 + r2, i1 + i2))
        }
        Expr::Sub(a, b) => {
            let (r1, i1) = split_rat_complex(a)?;
            let (r2, i2) = split_rat_complex(b)?;
            Some((r1 - r2, i1 - i2))
        }
        Expr::Mul(a, b) => {
            let (r1, i1) = split_rat_complex(a)?;
            let (r2, i2) = split_rat_complex(b)?;
            Some((&r1 * &r2 - &i1 * &i2, &r1 * &i2 + &i1 * &r2))
        }
        Expr::Div(a, b) => {
            let (r1, i1) = split_rat_complex(a)?;
            let (r2, i2) = split_rat_complex(b)?;
            let denom = &r2 * &r2 + &i2 * &i2;
            if denom.is_zero() {
                return None;
            }
            Some((
                (&r1 * &r2 + &i1 * &i2) / &denom,
                (&i1 * &r2 - &r1 * &i2) / &denom,
            ))
        }
        _ => None,
    }
}

fn rebuild_rat_complex(re: BigRational, im: BigRational) -> Expr {
    if im.is_zero() {
        Expr::constant(re)
    } else if re.is_zero() {
        if im.is_one() {
            Expr::i()
        } else if im == -BigRational::one() {
            Expr::neg(Expr::i())
        } else {
            Expr::mul(Expr::constant(im), Expr::i())
        }
    } else {
        let im_part = if im.is_one() {
            Expr::i()
        } else if im == -BigRational::one() {
            Expr::neg(Expr::i())
        } else {
            Expr::mul(Expr::constant(im), Expr::i())
        };
        Expr::add(Expr::constant(re), im_part)
    }
}
```

In `algsys_with_opts` (around line 1760, right before `solutions.retain(...)`), map every `(v, val)` through `if let Some((re, im)) = split_rat_complex(&val) { rebuild_rat_complex(re, im) } else { val }`.

For example, in `#51`:
`((-16/9 + 32/9*%i) / (-32/9 - 16/9*%i))` simplifies cleanly to `-%i`, matching Maxima's exact root set and letting `dedup_by` remove duplicates.

### 4.2 Canonical Branch Order & Sequential `%r` Renumbering (Fixes `#11`, +1 pair)

In `rtest_algsys.mac` `#11`, `algsys([x^2+y^2-1, x^2+y^2+z^2-5=0], [x,y,z])` expects:
`[[x=%r1, y=-sqrt(1-%r1^2), z=2], [x=%r2, y=sqrt(1-%r2^2), z=2], [x=%r3, y=-sqrt(1-%r3^2), z=-2], [x=%r4, y=sqrt(1-%r4^2), z=-2]]`.

Fix in `sym-core/src/solve/alg.rs`:
1. In the quadratic root emitter inside `solve_polynomial_classified`, emit `(-b - sqrt(disc))/(2*a)` first and `(-b + sqrt(disc))/(2*a)` second for radical roots (matching Maxima's `solvequad`), and for `z^2 - c = 0` with rational square root `s > 0`, emit `s` and `-s`.
2. Right after `solutions.dedup_by(...)` (around line 1780 in `algsys_with_opts`), add a pass that renumbers `%r*` parameters sequentially starting from `opts.rnum_start + 1` in the final solution list order (so each solution branch gets consecutive `%r1, %r2, ...` matching `rnum_end`).

### 4.3 Symbolic Binomial Roots Before Numeric Fallback (Fixes `rtest8.mac` `#30` + `rtest_algsys`)

In `sym-core/src/solve/alg.rs` around line 1320 (right before `if use_num`), detect pure binomial polynomials `c_n * x^n + c_0 = 0` (with `n == 3` or `n == 4` and constant `c_0, c_n`):
- For `x^4 + 1 = 0`: return the 4 exact symbolic roots `[(-1)^(1/4), -((-1)^(1/4)*%i), -(-1)^(1/4), (-1)^(1/4)*%i]` (or `sqrt(-%i)` — all algebraically equal under `ratsimp`/`rectform`).
- Keep `use_num = false` whenever a polynomial is a pure binomial `a*x^n + b` with `n <= 4` or biquadratic `a*x^4 + b*x^2 + c`.

### 4.4 Gröbner Basis Fallback When Resultant Elimination Returns Empty (Fixes `#24`, `#33`, `#46`, `#49`, `#50`, +2 to +5 pairs)

In `sym-core/src/solve/alg.rs` inside `algsys_with_opts` (around line 1759):
If `algsys_rec` returns `None` or an empty `Vec` on a system of 2–5 rational polynomial equations (all equations convertible via `Poly::from_expr` with total degree `<= 6`), call the already-implemented `crate::solve::grobner::reduced_grobner_basis(&polys, &vars)` (with a `is_cancelled()` check):
1. If the reduced Gröbner basis contains a constant non-zero polynomial `1`, return `Some(AlgsysResult { solutions: vec![], .. })` immediately (proves inconsistency cleanly).
2. Otherwise, convert the Gröbner basis polynomials back to `Vec<Expr>` (which is now triangularized in lex order, e.g. for `#24` it yields the univariate `4096*y^10 - 10440*y^7 + 7073*y^4 - 729*y = 0` plus linear-in-`x` equation!) and call `algsys_rec` once on the triangularized basis with a fresh node budget.
3. For univariate factors of degree `>= 5` inside the triangularized basis: extract all rational roots via `distinct_rational_roots` first (for `#24`, this finds `y = 0, 1/2, 9/8, 1` and yields the exact 4 rational solutions!), and if `polys` has no symbolic parameters and `#5`-style numeric roots are needed, fall back to `allroots_c64` on the deflated factor.

### Verification (Batch R1.1)

```powershell
$env:SUITE="rtest_algsys.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
```

Target: **>= 60/75 (80.0%) PASS**.

---

## 5. Batch R1.2 — Close `rtest8.mac` (117/215 -> >= 160/215, Gate >= 70%)

You need **+34 pairs** (from 117/215 to >= 151/215). The 4 clusters below yield **+45 to +60 pairs**.

### 5.1 Fix `complex_float_approx_equal` & `float_approx_equal` (+10 to +15 pairs)

In `sym-core/src/eval/builtins.rs`:

1. **`complex_float_approx_equal` (lines 5842–5848):**
   Replace the `close` closure so tiny floating-point noise near `0.0` (e.g. `1.25 + 1e-16*%i` vs `1.25`) compares against the complex magnitude scale `|z|`:
   ```rust
   let close = |x: (f64, f64), y: (f64, f64)| -> bool {
       let dr = (x.0 - y.0).abs();
       let di = (x.1 - y.1).abs();
       let mag = x.0.hypot(x.1).max(y.0.hypot(y.1)).max(1.0);
       let br = tol * x.0.abs().max(y.0.abs()).max(if x.0 == 0.0 || y.0 == 0.0 { mag } else { 1e-300 });
       let bi = tol * x.1.abs().max(y.1.abs()).max(if x.1 == 0.0 || y.1 == 0.0 { mag } else { 1e-300 });
       dr <= br && di <= bi
   };
   ```

2. **`float_approx_equal` (lines 5891–5909):**
   Upgrade to recursively handle `Value::List`, `Value::Rel(RelOp::Eq, ..)`, and `Expr::Bfloat` (resolving via `env.resolve_expr` and `eval(&HashMap::new())` when `as_f64()` is `None`):
   ```rust
   "float_approx_equal" => match args.as_slice() {
       [a, b] => {
           let tol = env
               .get_var("float_approx_equal_tolerance")
               .and_then(|v| v.as_f64())
               .unwrap_or(1e-12);
           fn f64_of(env: &Env, v: &Value) -> Option<f64> {
               if let Some(x) = v.as_f64() {
                   return Some(x);
               }
               let e = env.resolve_expr(&v.as_expr()?);
               e.eval(&std::collections::HashMap::new())
           }
           fn approx_eq(env: &Env, a: &Value, b: &Value, tol: f64) -> Option<bool> {
               match (a, b) {
                   (Value::List(xs), Value::List(ys)) => {
                       if xs.len() != ys.len() {
                           return Some(false);
                       }
                       for (x, y) in xs.iter().zip(ys.iter()) {
                           if !approx_eq(env, x, y, tol)? {
                               return Some(false);
                           }
                       }
                       Some(true)
                   }
                   (Value::Rel(RelOp::Eq, lx, rx), Value::Rel(RelOp::Eq, ly, ry)) => {
                       Some(lx == ly && approx_eq(env, rx, ry, tol)?)
                   }
                   _ => {
                       let x = f64_of(env, a)?;
                       let y = f64_of(env, b)?;
                       if x == y {
                           return Some(true);
                       }
                       let diff = (x - y).abs();
                       let bound = tol * x.abs().max(y.abs()).max(1e-300);
                       Some(diff <= bound)
                   }
               }
           }
           match approx_eq(env, a, b, tol) {
               Some(ok) => Ok(Value::Bool(ok)),
               None => Ok(Value::Call("float_approx_equal".into(), args)),
           }
       }
       _ => Err(EvalError::Runtime(
           "float_approx_equal expects 2 args".into(),
       )),
   },
   ```

### 5.2 Complete QUADPACK Family + General Integrand Evaluation (+20 to +28 pairs)

#### A. General Integrand Evaluator Helper in `sym-core/src/eval/builtins.rs`

Currently `quad_qags` (lines 3403–3422) calls `e_raw.eval(&m)`, which fails whenever the integrand is `find_root(x^a - 5, x, 0, 10)` or a user-defined function `g(z)`.

Create a shared helper `eval_quad_integrand(env: &Env, expr_v: &Value, var: &str, x: f64) -> Option<f64>`:
1. Fast path: if `expr_v` has an `Expr` with no unknown function calls (`e_raw.eval(&m)` returns `Some(y)`), return `Some(y)`.
2. General path: clone/scope `env`, bind `var` to `Value::Expr(Expr::constant(Rat::from_f64(x)))`, evaluate `expr_v` via `eval_value_in_scope` (re-evaluating `Value::Call` such as nested `find_root(...)` or user-defined functions `g(z)`), and convert the resulting `Value` to `f64`.
3. Also support the 3-argument function form `quad_qags(fn_or_lambda, a, b, ...)` via `crate::eval::control::apply_value` (mirroring `find_root` lines 3202–3221).

#### B. Implement `quad_qag`, `quad_qagi`, `quad_qawc`, `quad_qawo`, `quad_qawf`, `quad_qaws` in `sym-core/src/solve/roots_num.rs`

All 6 routines build directly on the existing `quad_qags_f64` engine:

1. **`quad_qag(expr, var, a, b, key, ...)`:** Parse `key` (1..6, ignored or used to select rule order) and delegate to `quad_qags_f64(f, a, b, epsrel, epsabs, limit)`.
2. **`quad_qagi(expr, var, a, b, ...)`:** Recognize `inf` (`+∞`) and `minf` (`-∞`) bounds (and legacy `both` flag):
   - `[a, inf]`: substitute $x = a + \frac{1 - t}{t}$, $dx = -\frac{dt}{t^2}$ on $t \in (0, 1]$:
     $$\int_a^\infty f(x)\,dx = \int_0^1 f\!\left(a + \frac{1-t}{t}\right)\frac{dt}{t^2}$$
   - `[minf, b]`: substitute $x = b - \frac{1 - t}{t}$ on $t \in (0, 1]$:
     $$\int_{-\infty}^b f(x)\,dx = \int_0^1 f\!\left(b - \frac{1-t}{t}\right)\frac{dt}{t^2}$$
   - `[minf, inf]`: combine both halves around $0$:
     $$\int_{-\infty}^\infty f(x)\,dx = \int_0^1 \left[f\!\left(\frac{1-t}{t}\right) + f\!\left(-\frac{1-t}{t}\right)\right]\frac{dt}{t^2}$$
   - Guard $t \le 10^{-300}$ by returning `Some(0.0)` so endpoint evaluation never divides by zero.
3. **`quad_qawc(expr, var, c, a, b, ...)`:** Cauchy principal value $\text{P.V.}\int_a^b \frac{f(x)}{x-c}\,dx$:
   - If $c \in (a, b)$, let $\delta = \min(c - a, b - c)$, compute:
     - Symmetric singularity integral $\int_0^\delta \frac{f(c + t) - f(c - t)}{t}\,dt$ via `quad_qags_f64` (smooth at $t = 0$!).
     - Remainder tail $\int_a^{c-\delta} \frac{f(x)}{x-c}\,dx$ (if $c - \delta > a$) or $\int_{c+\delta}^b \frac{f(x)}{x-c}\,dx$ (if $c + \delta < b$).
     - Sum the values, errors, and `neval`.
   - If $c \notin [a, b]$, integrate $\frac{f(x)}{x-c}$ directly with `quad_qags_f64`.
4. **`quad_qawo(expr, var, a, b, omega, trig, ...)`:** Oscillatory integral $\int_a^b f(x)\,\text{trig}(\omega x)\,dx$ where `trig` is `"cos"` or `"sin"`:
   - If $|\omega (b - a)| \le 4\pi$, integrate `f(x) * trig(omega * x)` directly with `quad_qags_f64`.
   - Otherwise, split $[a, b]$ into subintervals of width $\le \pi / |\omega|$ (capped at `limit`) and sum `quad_qags_f64` over each half-period.
5. **`quad_qawf(expr, var, a, omega, trig, ...)`:** Semi-infinite Fourier integral $\int_a^\infty f(x)\,\text{trig}(\omega x)\,dx$:
   - If $\omega == 0$: for `sin` return `(0.0, 0.0, 0, 0)`; for `cos` delegate to `quad_qagi` on `[a, inf]`.
   - Otherwise compute half-period partial integrals $I_k = \int_{a + k h}^{a + (k+1)h} f(x)\,\text{trig}(\omega x)\,dx$ with $h = \pi / |\omega|$ for $k = 0, 1, \dots, 40$, and accelerate the alternating partial sums using the Euler/Wynn-epsilon table until consecutive estimates agree within `epsabs.max(1e-10)`.
6. **`quad_qaws(expr, var, a, b, alpha, beta, wfun, ...)`:** Endpoint-weighted integral $\int_a^b f(x)(x-a)^\alpha(b-x)^\beta w_{\text{log}}(x)\,dx$ where:
   - `wfun == 1`: $w_{\text{log}} = 1$
   - `wfun == 2`: $w_{\text{log}} = \ln(x - a)$
   - `wfun == 3`: $w_{\text{log}} = \ln(b - x)$
   - `wfun == 4`: $w_{\text{log}} = \ln(x - a)\ln(b - x)$
   Delegate directly to `quad_qags_f64` (its adaptive subdivision + Wynn-epsilon handles integrable algebraic-log endpoint singularities cleanly).

Wire all 6 names (`"quad_qag"`, `"quad_qagi"`, `"quad_qawc"`, `"quad_qawo"`, `"quad_qawf"`, `"quad_qaws"`) in `sym-core/src/eval/builtins.rs` right below `"quad_qags"` (line 3433).

### 5.3 Fix `bfallroots` Complex & Bfloat Polynomial Extraction (+10 to +14 pairs)

In `sym-core/src/eval/builtins.rs` lines 3103–3128 (`"bfallroots"`):
Replace the rational-only `Poly::from_expr(&expr_e)` block with a recursive `extract_cbig_poly(e: &Expr, var: &str, prec: usize) -> Option<Vec<crate::complex::numeric::CBig>>` mirroring `extract_c64_poly` (lines 2926–3015):
- Constant (no `var`): evaluate via `crate::bfloat::bfloat(e, Some(prec))` / complex bfloat evaluator into `vec![c]`.
- `Expr::I` -> `CBig::imag(BfloatWrapper::one(prec))`.
- `Expr::Var(v) if v == var` -> `[0, 1]`.
- `Add`, `Sub`, `Neg`, `Mul`, `Div` (by constant), `Pow` (by non-negative integer exponent).

This unlocks all `bfallroots(...)` tests in `rtest8.mac` with complex or bfloat coefficients.

### 5.4 Implement `coefmatrix`, `augcoefmatrix`, and 3 Targeted `solve` Fixes (+6 to +8 pairs)

1. **`coefmatrix(eqs, vars)` and `augcoefmatrix(eqs, vars)` in `sym-core/src/eval/builtins.rs` (Fixes `#52`):**
   - For each equation `eq` in `eqs`: normalize `L = R` to `L - R` (or keep expression `e`), expand, and for each variable `v` in `vars` extract the linear coefficient `diff(eq, v)` (verified independent of all `vars`).
   - For `augcoefmatrix`, append one extra column with the constant term obtained by substituting `v = 0` for all `v in vars`.
   - Return `Value::Matrix(Matrix::from_rows(rows))`.

2. **Factored product splitting in `solve` (Fixes `#36`):**
   - In `sym-core/src/eval/builtins.rs` (inside `"solve"`), when solving a single expression `Expr::Mul(a, b)` for `var`, split into top-level factors `factors = flatten_mul(expr)`.
   - For each factor `f`: if `f` depends on `var`, solve `f = 0` for `var`; if `f` does not depend on `var` and is non-constant (e.g. `f(x) - 1` where `f` is an applied function or another expression), check if `f = c` can be emitted as `lhs = rhs` (e.g. `f(x) - 1` -> `f(x) = 1`).

3. **Non-symbol solve target (Fixes `#37`):**
   - In `"solve"` (`builtins.rs`), if the second argument is a function call `Value::Call(name, call_args)` (like `f(x)` in `solve(5^f(x) = 125, f(x))`), substitute every occurrence of that exact subexpression in the equation with a fresh temporary variable `__solve_target__`, solve for `__solve_target__`, and substitute `__solve_target__` back to `f(x)` in the returned equations.

4. **Symbolic Cardano cubic (Fixes `#41`):**
   - Verify `solve_cubic` in `sym-core/src/solve/alg.rs` is invoked for depressed/general cubics with symbolic parameters (like `x^3 + a*x + 1 = 0`), returning all 3 symbolic roots `[r1, r2, r3]` instead of `[]`.

### Verification (Batch R1.2)

```powershell
$env:SUITE="rtest8.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
```

Target: **>= 151/215 (70.0%) PASS**.

---

## 6. Batch R1.3 — Full Multi-Gate Verification, Scoreboard & Clean Final Commit

Run the complete verification sequence in order:

```powershell
# 1. All 7 G-F09 parity gates together
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f09_parity_gates -- --nocapture

# 2. Full G-F03 through G-F08 non-regression sweep
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test golden_parity phase_f07_parity_gates -- --nocapture
cargo test --test golden_parity phase_f08_parity_gates -- --nocapture

# 3. Matrix & F09 fidelity suites + full workspace tests
cargo test --test matrix_bareiss --test matrix_fidelity -- --nocapture
cargo test --workspace

# 4. Feature-flag isolation & strict CI hygiene
cargo check --no-default-features -p sym-core
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

### Final Housekeeping

1. Regenerate `docs/PARITY_SCOREBOARD.md` with the final `G-F09` numbers (run the scoreboard generator test / script).
2. Update `AGENTS.md` and `README.md` to mark **Phase F09 COMPLETE (7/7 `G-F09` gates passing)** with exact final percentages.
3. Save a copy of this remediation plan at `docs/instructions/g_f09_remediation_plan_1.md`.
4. Commit and push cleanly:
   ```powershell
   git status
   git add -A
   git commit -m "feat(solve,eval,matrix): complete Phase F09 (7/7 G-F09 parity gates passing)"
   git push
   ```
