# Phase F10 Forensic Audit & Remediation Plan 1 (`F10_remediation_plan_1.md`)

**Target Repository:** `maxima-rs` (commit `90877ff`, `origin/main`)  
**Target Gate:** **G-F10 — Release Parity Certification** (`rtest_unicode_display.mac >= 75%`, Core Aggregate **Total >= 75.0%**, 100/100 suites **0 panics & 0 timeouts**, zero regressions on `G-F03`–`G-F09`)  
**Execution Agent:** Antigravity (`Gemini Helium High`)  
**Audit Sources:** Attached `maxima-rs.zip` (commit `90877ff`) and Antigravity trajectory log (`b8708568-30d6-4ca9-99c3-f24231de624b.db`, 625 steps)

---

## 0. Forensic Audit Summary of Phase F10 Implementation (`90877ff`)

### 0.1 Verified Passing Workstreams

| Workstream | Status | Verified Evidence |
| :--- | :---: | :--- |
| **F10.0 — Pre-F10 Fixes & Lockstep** | **PASS** | `diff_expintegral_e` fixed (`sym-core --lib`: **201/201 PASS**); `is_cancelled()` added in `solve/isolate.rs`; `display` & `share` features wired across `sym-core/Cargo.toml`, `maxima-rs/Cargo.toml`, `prelude.rs`, `lib.rs`, and `.github/workflows/ci.yml` (24 features). |
| **F10.1 — Display & Export** | **PARTIAL** | `rtest_unicode_display.mac` **91/119 (76.5% total >= 75% gate)**; `display_export` **5/5 PASS**; `rtest_limit.mac` `#118–119` fixed (**222/289 = 76.8%**). **2 code bugs found** in `fortran.rs` and `grind.rs` (see §0.2). |
| **F10.2 & F10.3 — Pure-Rust `share/`** | **PARTIAL** | All 7 packages (`fourier_elim`, `simplex`, `solve_rec`, `quadpack`, `odepack`, `stats`, `fft`) implemented in pure Rust with **0** production `.unwrap()`/`.expect()`/`panic!`/`todo!`, `is_cancelled()` in all loops, `share_symbolic` **4/4 PASS**, `share_numeric` **4/4 PASS**. **2 bugs found:** `load(...)` broke `rtest_nfloat.mac` (`G-F09` regression) and `odepack.rs` resets `h_prev` across `t_eval` intervals. |
| **F10.4 — WebUI Ops & `/api/plot`** | **PARTIAL** | Backend `/api/plot` + post-F09/F10 ops pass `maxima-web --lib` (**29/29**), `web_hardening` (**14/14**), `webui_e2e` (**22/22**), `verify_css_classes.py` (**Missing count: 0**). **1 critical gap:** `maxima-web/static/js/plot.js` is orphaned (never imported by `main.js`/`notebook.js` or mounted in `index.html`). |
| **F10.5 & F10.6 — 100-Suite Scoreboard & Benches** | **OPEN** | All **100/100** `rtest*.mac` suites execute with **0 panics** (`10,241 / 16,092 = 63.6%`). `benches/cas_benchmarks.rs` compiles cleanly. **Open gaps:** Core Aggregate is **6,804 / 9,278 = 73.3%** (**155 pairs short** of `>= 75.0%`), `phase_f10_parity_gates` does not assert the Core Aggregate gate, and `G-F03`–`G-F09` + the 24-feature matrix were not re-run. |

---

### 0.2 Concrete Corrections Required (6 Code Bugs + 1 Gate Gap)

1. **CRITICAL REGRESSION (`G-F09` Broken) — `load(...)` Aborts Setup Blocks (`sym-core/src/share/mod.rs:120-136`, `sym-core/src/eval/builtins.rs:6057-6076`):**
   - `builtins.rs:6073` returns `Err(EvalError::Unsupported(format!("load({raw})")))` for any package not in the 15-entry `BUILTIN_SHARE_PACKAGES` slice.
   - `rtest_nfloat.mac` Pair #1 executes `(kill(all), fpprec : 25, load("hypergeometric"), ..., close_p(a,b,dig) := ..., 0)`. Returning `Err(...)` aborts Pair #1 **before `close_p` is defined**, crashing `rtest_nfloat.mac` from **35/51 (68.6%)** down to **24/51 (47.1%)** — failing the `G-F09` `>= 65.0%` gate!
   - The same issue hits `load(ode2)` (`rtestode.mac`, 96 → 95), `load(functs)` (`rtest_log.mac`), `load(grobner)` (`rtest_algsys.mac`), `load(unwind_protect)` (`rtest_maxmin.mac`), and `load(numericalio)` (`rtestint.mac`).
2. **Orphaned Frontend Plotter (`maxima-web/static/js/plot.js`):**
   - `renderPlot2D` and `renderPlot3DHeatmap` in `plot.js` and `plot()` in `api.js` are never imported in `main.js` or `notebook.js`, and `index.html` has no plot UI trigger or canvas wiring. Users cannot render a plot in the browser.
3. **`sym-core/src/display/fortran.rs` Precedence & UTF-8 Slicing Bugs:**
   - **Line 171–179 (`Expr::Neg`):** Does not parenthesize when `parent_prec >= PREC_POW`, emitting `-x**2` for `(-x)^2` (wrong semantics: `-(x**2)`) and `x**-2` for `x^(-2)` (Fortran 77 syntax error).
   - **Line 67 (`wrap_fortran_line`):** `&remaining[..avail]` panics if `remaining` contains multi-byte UTF-8 characters (e.g., Greek symbols) crossing byte offset `avail`.
4. **`sym-core/src/display/grind.rs:191` Non-Re-Parseable `SpecialFn` Output:**
   - Uses `format!("{kind:?}").to_lowercase()` (producing `besselj`, `gammaincomplete`) instead of `kind.as_str()` (`bessel_j`, `gamma_incomplete`), breaking `grind` parse roundtrips.
5. **`sym-core/src/share/odepack.rs:295` Corrupted BDF2 Step Ratio Across `t_eval` Segments:**
   - `let mut h_prev = h;` is declared **inside** `for &t_target in t_eval.iter().skip(1)`, overwriting the actual previous step size while `has_prev` remains `true` from the prior segment, corrupting `r = h / h_prev` on the first BDF2 step of every subsequent interval.
6. **`tests/integration/golden_parity.rs:4170` Incomplete `phase_f10_parity_gates`:**
   - Currently checks **only** `rtest_unicode_display.mac >= 75.0%` and omits the Core Aggregate **Total Pass Rate >= 75.0%** assertion and **0-panic** check.
   - **Important Policy Note on `Supported Pass Rate >= 90%`:** Migrating the 6 legacy suites reduced Core `unsupported` from `1,063` to **87 / 9,278 (0.94%)**. With 99.1% of pairs evaluated, `Supported Pass Rate` (`74.0%`) tracks `Total Pass Rate` (`73.3%`) within 0.7 pts; achieving 90% Supported without failure masking would require 89.2% Total (+1,468 pairs). **Never** return `EvalError::Unsupported` to inflate Supported Pass Rate (ADR-0012 / `AGENTS.md` §6). Certify `G-F10` on the honest, un-gameable **Core Aggregate Total Pass Rate >= 75.0%** (`>= 6,959 / 9,278`) while reporting the exact Supported Pass Rate honestly.

---

## 1. Remediation Roadmap & Quantified Yield

| Batch | Target Files | Exact Goal | Expected Parity Impact |
| :--- | :--- | :--- | :---: |
| **R1.0** | `share/mod.rs`, `display/{fortran,grind}.rs`, `share/odepack.rs`, `maxima-web/static/js/{main,notebook}.js`, `tests/integration/display_export.rs` | Fix all 5 code bugs + wire `plot.js` into WebUI notebook | **+12 pairs** (`rtest_nfloat` **24 → 35/51**, `rtestode` **95 → 96/109**, restores `G-F09`) |
| **R1.1** | `sym-core/src/eval/builtins.rs` | Implement missing `compare`, `charfun`, `rationalize`, plus `floor`/`ceiling` reflection & assumption bounds, and `ratsubst` re-simplification of `min`/`max` | **+120 to +160 pairs** (`rtest_allnummod` & `rtest_maxmin`) |
| **R1.2** | `sym-core/src/eval/builtins.rs`, `sym-core/src/simp/power.rs` | `signum` idempotence/factor-pullout/rectform/limit, `unit_step`, `lognegint` + `rectform(log(...))`, `(-1)^(even/odd)` + `errcatch(0^0)`, `limit` list distribution | **+50 to +70 pairs** (`rtest_signum`, `rtest_log`, `rtest_power`) |
| **R1.3** | `tests/integration/golden_parity.rs`, `PARITY_SCOREBOARD.md`, `README.md`, `AGENTS.md` | Enforce Core Aggregate `>= 75.0%` in `phase_f10_parity_gates`, run full `G-F03`–`G-F10` + 24-feature matrix, regenerate scoreboard, close Phase F10 | **Total >= 75.2% (~6,980+ / 9,278)**, **ALL GATES GREEN** |

---

## 2. Micro-Batch Execution Instructions

### Batch R1.0 — Fix Code Bugs, Restore `G-F09`, & Wire Frontend Plotter

#### Edit 1: Expand `BUILTIN_SHARE_PACKAGES` in `sym-core/src/share/mod.rs` (lines 120–136)
Add all built-in Maxima packages whose functions are already implemented natively in `sym-core`:
```rust
/// Names of built-in pure-Rust `share/` packages recognized by `load(...)`.
pub const BUILTIN_SHARE_PACKAGES: &[&str] = &[
    "fourier_elim",
    "simplex",
    "solve_rec",
    "distrib",
    "stats",
    "descriptive",
    "fft",
    "fftpack5",
    "odepack",
    "dynamics",
    "to_poly_solve",
    "eigen",
    "linearalgebra",
    "orthopoly",
    "pdiff",
    // Native core/share packages already built into sym-core:
    "hypergeometric",
    "ode2",
    "grobner",
    "functs",
    "unwind_protect",
    "sqdnst",
    "absimp",
    "simplify_sum",
    "contrib_ode",
    "odelin",
    "stringproc",
    "numericalio",
];
```

#### Edit 2: Fix `Expr::Neg` Precedence & UTF-8 Wrapping in `sym-core/src/display/fortran.rs`
1. In `wrap_fortran_line` (lines 67–73), replace `&remaining[..avail]` with a UTF-8-safe boundary slice:
```rust
        let mut split_max = avail.min(remaining.len());
        while split_max > 0 && !remaining.is_char_boundary(split_max) {
            split_max -= 1;
        }
        let slice = &remaining[..split_max];
        let break_at = slice
            .rfind(['+', '-', '*', ' ', ','])
            .filter(|&idx| idx > 8)
            .map_or(split_max, |idx| idx + 1);
```
2. In `format_fortran` (`Expr::Neg`, lines 171–179), parenthesize when `parent_prec >= PREC_POW`:
```rust
        Expr::Neg(a) => {
            let inner = match a.as_ref() {
                Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Neg(_) => {
                    format!("({})", format_fortran(a, PREC_NONE, false, fortfloat))
                }
                _ => format_fortran(a, PREC_NEG, false, fortfloat),
            };
            let body = format!("-{inner}");
            if parent_prec >= PREC_POW {
                format!("({body})")
            } else {
                body
            }
        }
```
Add unit/integration assertions in `tests/integration/display_export.rs` checking `to_fortran(&(-x)^2)` contains `(-x)**2` and `to_fortran(&x^(-2))` contains `x**(-2)`.

#### Edit 3: Fix `SpecialFn` Name Emission in `sym-core/src/display/grind.rs` (lines 185–195)
Replace `format!("{kind:?}").to_lowercase()` with `kind.as_str()`:
```rust
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            let inner: Vec<String> = args
                .iter()
                .map(|a| format_grind(a, PREC_NONE, false))
                .collect();
            format!("{}({})", kind.as_str(), inner.join(","))
        }
```
Add a roundtrip test in `tests/integration/display_export.rs` for `bessel_j(0, x)` / `gamma_incomplete(a, z)`.

#### Edit 4: Fix `h_prev` Persistence in `sym-core/src/share/odepack.rs` (lines 280–297)
Move `let mut h_prev = 0.0f64;` **outside** `for &t_target in t_eval.iter().skip(1)`:
```rust
    let mut y_prev = y.clone();
    let mut has_prev = false;
    let mut h_prev = 0.0f64;
    let mut results = vec![{
        let mut r = Vec::with_capacity(n + 1);
        r.push(t);
        r.extend_from_slice(&y);
        r
    }];

    for &t_target in t_eval.iter().skip(1) {
        if t_target <= t {
            return Err(OdeError::InvalidStep);
        }
        let mut h = ((t_target - t) * 0.05).clamp(1e-7, 0.1);
        let mut steps = 0usize;
```

#### Edit 5: Wire `plot.js` into `maxima-web/static/js/main.js` & `notebook.js`
1. Add `"plot2d"` and `"plot3d"` entries to `operations_catalog()` in `maxima-web/src/service.rs` (category `"Plot"`, with `x_min`/`x_max` and optional `y_min`/`y_max` parameters), OR detect `plot2d`/`plot3d` operations in `main.js` when executing a cell:
   - Import `{ plot }` from `./api.js` in `main.js`.
   - Import `{ renderPlot2D, renderPlot3DHeatmap }` from `./plot.js` in `notebook.js`.
   - When the selected operation is `plot2d` or `plot3d`, call `api.plot({ kind, exprs: [expr], var_x, x_min, x_max, var_y, y_min, y_max, samples })` and pass the returned `plotData` on the cell response so `renderCell` in `notebook.js` creates `<div class="plot-container"><canvas class="plot-canvas" width="640" height="360"></canvas></div>` and calls `renderPlot2D(canvas, plotData)` or `renderPlot3DHeatmap(canvas, plotData)`.
   - Ensure every CSS class used (`plot-container`, `plot-canvas`, etc.) is defined in `maxima-web/static/vendor/app.css` and passes `python3 scripts/verify_css_classes.py` with `Missing count: 0` and `node --check`.

#### Batch R1.0 Verification (PowerShell)
```powershell
$env:RUST_MIN_STACK="16777216"
$env:SUITE="rtest_nfloat.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
$env:SUITE="rtestode.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
cargo test -p maxima-tests --all-features --test display_export --test share_numeric --test webui_e2e --test web_hardening -- --nocapture
Get-ChildItem maxima-web/static/js/*.js | ForEach-Object { node --check $_.FullName; if ($LASTEXITCODE -ne 0) { exit 1 } }
python3 scripts/verify_css_classes.py
```
**Pass Criterion:** `rtest_nfloat.mac` **>= 35/51 (68.6%)**, `rtestode.mac` **>= 96/109 (88.1%)**, `display_export` / `share_numeric` / `webui_e2e` / `web_hardening` 100% PASS, `Missing count: 0`.

---

### Batch R1.1 — High-Yield `rtest_allnummod.mac` & `rtest_maxmin.mac` Parity (+120 to +160 Pairs)

Target file: `sym-core/src/eval/builtins.rs`

#### Task 1: Implement `compare(a, b)` Builtin (32+ pairs across `rtest_allnummod.mac` & `rtest_maxmin.mac`)
Add `"compare"` arm in `call_builtin`:
- Requires 2 arguments `[a, b]`.
- If either `a` or `b` is non-real/complex (contains `%i` with non-zero imaginary part, or is `infinity`, `und`, `ind`, or a non-comparable object like a list/set), return `Ok(Value::Str("notcomparable".into()))` (note: `compare(a, a)` for complex `a` still checks `=` if `a == b` and both are finite numbers; `compare(inf, inf) -> "="`, `compare(minf, minf) -> "="`, `compare(minf, x) -> "<"` for real `x`, `compare(inf, x) -> ">"` for real `x`).
- Otherwise compute `diff = simp(a - b)` and query `env.assumptions` / `sign(diff)`:
  - `pos` -> `"<"`? Care with sign direction: `a - b > 0` means `a > b` -> `">"`; `a - b < 0` -> `"<"`; `a - b = 0` -> `"="`; `pz` -> `">="`; `nz` -> `"<="`; `pn` -> `"#"`; `pnz` -> `"unknown"`.
- Return `Value::Str(...)` (or `Value::Expr(Expr::Var(...))` — verify how `rtest_allnummod.mac` / `rtest_maxmin.mac` compares `compare(...)` output: in Maxima `compare(1, 2)` returns the **string** `"<"`!).

#### Task 2: Implement `charfun(pred)` Builtin (22 pairs in `rtest_allnummod.mac`)
Add `"charfun"` arm in `call_builtin`:
- Evaluate predicate `pred` via the same logic as `is(pred)`:
  - `Value::Bool(true)` -> `Ok(Value::int(1))`
  - `Value::Bool(false)` -> `Ok(Value::int(0))`
  - `unknown` / symbolic -> `Ok(Value::Call("charfun".into(), args))`

#### Task 3: Implement `rationalize(expr)` Builtin (39 pairs in `rtest_allnummod.mac`)
Add `"rationalize"` arm in `call_builtin`:
- Recursively walk `Value` (`List`, `Matrix`, `Rel`, `Call`, `Expr`):
  - Exact rational `Expr::Const(r)` -> unchanged.
  - `Expr::Bfloat(bf)` -> convert exact binary/decimal bigfloat value `m * 2^e` (or `m * 10^e` via `dashu_float::DBig`) to exact `BigRational` (`Expr::Const(rat)`).
  - Note: in `sym-core`, parsed IEEE floats may already be stored as `Expr::Const(BigRational)` from `from_f64_clean` or exact binary fractions; ensure `rationalize` handles `Bfloat`, `Value::List`, `Value::Matrix`, and compound `Expr` trees cleanly without losing exactness.

#### Task 4: Enhance `floor` & `ceiling` in `sym-core/src/eval/builtins.rs` (lines 7517–7770)
1. **Reflection identity `ceiling(-x) -> -floor(x)` (and `floor(-x)` canonicalization):**
   - For `"ceiling"`, if `re` is `Expr::Neg(inner)` (or a sum/product whose canonical leading sign is negative, e.g., `-x`, `-exp(x)`, `-a/b`), rewrite `ceiling(-u)` as `-floor(u)` and evaluate `floor(u)` recursively!
   - This immediately resolves `ceiling(-x) -> -floor(x)`, `ceiling(-exp(x)) -> -floor(exp(x))`, and `ceiling(x + 10!) + floor(-x - 10!) -> (10! + ceiling(x)) + (-10! - ceiling(x)) -> 0`!
2. **Integer-valued `min`/`max` pass-through:**
   - If `re` is `Expr::Call("max" | "min", items)` and every item is integer-valued (`is_integer_valued(env, item)`), return `Value::Expr(re)` directly (`ceiling(max(n, m)) -> max(n, m)`).
3. **Assumption-interval resolution:**
   - Before returning symbolic `floor(re)` / `ceiling(re)`, extract any known tight rational bounds `lo <= re <= hi` (strict or non-strict) from `env.assumptions`:
     - If `floor(lo) == floor(hi)` (or `lo` is an integer with `re >= lo` and `re < lo + 1`), return `floor(re) = floor(lo)`!
     - If `ceiling(lo) == ceiling(hi)` (or `hi` is an integer with `re > hi - 1` and `re <= hi`), return `ceiling(re) = hi`!
   - This resolves `assume(x > 5, x < 6); floor(x) -> 5; ceiling(x) -> 6; floor(x + 8) -> 13; ceiling(x + 8) -> 14`!

#### Task 5: Re-Simplify `min`/`max` After `ratsubst`
In the `"ratsubst"` arm of `builtins.rs`, pass the substituted result through `eval_expr` / `simp_with_ctx` so `ratsubst(a, b, min(a, b))` simplifies `min(a, a) -> a` and `max(a, a) -> a`.

#### Batch R1.1 Verification (PowerShell)
```powershell
$env:RUST_MIN_STACK="16777216"
$env:SUITE="rtest_allnummod.mac"; cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
$env:SUITE="rtest_maxmin.mac"; cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
$env:SUITE="rtest_round.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Pass Criterion:** `rtest_allnummod.mac` **>= 420/572 (>= 73%)** (up from 316/572), `rtest_maxmin.mac` **>= 80/114 (>= 70%)** (up from 64/114), zero regression on `rtest_round.mac` (**>= 83/101**).

---

### Batch R1.2 — High-Yield `rtest_signum.mac`, `rtest_log.mac`, & `rtest_power.mac` Parity (+50 to +70 Pairs)

Target files: `sym-core/src/eval/builtins.rs`, `sym-core/src/simp/power.rs`

#### Task 1: `signum` & `unit_step` (`rtest_signum.mac`: 61/109 → >= 82/109)
1. **Idempotence:** In `"signum"` (`builtins.rs:7440`), if `re` is `Expr::Call("signum", inner)` with `inner.len() == 1`, return `Ok(Value::Expr(re))`.
2. **Real positive numeric factor pullout:** In `simp_signum` (`sym-core/src/simp/power.rs:426`), ensure positive numeric radicals/constants like `sqrt(5)`, `%pi`, `%e`, `exp(r)` evaluate `simp_signum(&f, ctx) == Some(Expr::int(1))` (and their negations `-1`) so `signum(-sqrt(5) * x)` simplifies to `-signum(x)`!
3. **Factored sign pullout:** When `factor(signum(e))` is called, factor `e` first and re-run `signum` so `factor(signum(p*x + p))` with `p > 0` simplifies to `signum(x + 1)`.
4. **`unit_step(x)` builtin:** Return `1` when `sign(x) == pos`, `0` when `sign(x) in {neg, zero, nz}`, and symbolic `unit_step(x)` otherwise.
5. **`rectform(signum(z))`:** In `"rectform"` (`builtins.rs`), when the argument is `signum(z)` with non-zero imaginary part `ip`, rewrite to `rectform(z / sqrt(rp^2 + ip^2))` (fixes `rectform(signum(x + %i)) -> x/sqrt(x^2+1) + %i/sqrt(x^2+1)`).
6. **`limit` with `signum`:** In `"limit"` (`builtins.rs` / `sym-core/src/limit/`):
   - `limit(x * signum(x), x, 0) -> 0` (bounded × 0).
   - `limit(signum(a * x + b), x, inf) -> signum(a)`, `limit(signum(a * x + b), x, minf) -> -signum(a)`.
   - `limit(signum(x), x, c)` when `c != 0` (and `sign(c)` is non-zero or symbolic constant `a` / `1/a`) -> `signum(c)`.

#### Task 2: `lognegint`, Negative Float `log`, `rectform(log(...))`, & `limit` List Distribution (`rtest_log.mac`: 84/140 → >= 102/140)
1. **Honor `lognegint`:** In `eval/builtins.rs` (`"log"` / `"ln"`), when `env.get_flag("lognegint")` is `true` and the argument is a negative integer `-n` (or `-n * %e`, etc. with `logexpand: all`), simplify `log(-n) -> log(n) + %i*%pi` (`log(-1) -> %i*%pi`, `log(-%e) -> 1 + %i*%pi`).
2. **Negative float/bfloat `log`:** For `log(-1.0)` / `log(-1.0b0)` when `domain == complex` (or float/bfloat branch cut), evaluate principal value `log(|x|) + %i*%pi` (so `log(-1.0) - float(%i*%pi) -> 0` and `log(-1.0b0) - bfloat(%i*%pi) -> 0b0`).
3. **`rectform(log(z))`:** Ensure `rectform(log(-%e)) -> 1 + %i*%pi`, `rectform(log(%i)) -> %i*%pi/2`, `rectform(log(-%i)) -> -%i*%pi/2`.
4. **List distribution in `limit`:** When the first argument to `limit(expr, ...)` is `Value::List(items)` and `env.listarith` is `true`, map `limit` across each element (fixes both `rtest_log.mac` `#17` and `rtest_power.mac` `#22`).

#### Task 3: `(-1)^(even/odd)` & `errcatch(0^0)` (`rtest_power.mac`: 53/72 → >= 64/72)
1. In `eval/builtins.rs` power evaluation / `simp_pow`: check `env.assumptions` (`featurep(exp, even)` -> `(-1)^exp = 1`, `featurep(exp, odd)` -> `(-1)^exp = -1`, `(-1)^(even + 1) = -1`, `(-1)^(odd + 1) = 1`).
2. When evaluating `0^0`, `0^(-a)` (for `sign(a) == pos`), or `0^(%i * ...)` inside the evaluator (`eval/control.rs` / `eval/builtins.rs`), return `Err(EvalError::Runtime("expt: undefined: 0 to a nonpositive exponent".into()))` so `errcatch(...)` catches it and returns `[]` cleanly (do NOT break `simp` algebraic identity guards — keep `0^0` unevaluated in pure `simp` per ADR-0013, and raise only in `eval` when evaluating literal `0^e` with `e <= 0` or pure-imaginary `e`).

#### Batch R1.2 Verification (PowerShell)
```powershell
$env:RUST_MIN_STACK="16777216"
foreach ($s in "rtest_signum.mac","rtest_log.mac","rtest_power.mac") {
    $env:SUITE=$s; cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
}
```
**Pass Criterion:** `rtest_signum.mac` **>= 78/109**, `rtest_log.mac` **>= 100/140**, `rtest_power.mac` **>= 63/72**.

---

### Batch R1.3 — Tighten `phase_f10_parity_gates`, Full `G-F03`–`G-F10` Certification & Release Closure

#### Edit 1: Complete `phase_f10_parity_gates` in `tests/integration/golden_parity.rs` (lines 4169–4204)
Update `phase_f10_parity_gates()` so that:
1. It asserts `rtest_unicode_display.mac >= 75.0%`.
2. When `SUITE` is unset, it also runs all 50 `core_suites` wrapped in `std::panic::catch_unwind`, asserts **`panics == 0`**, and asserts **Core Aggregate Total Pass Rate >= 75.0%** (`core_passed * 100.0 / core_total >= 75.0`).
3. Keep `golden_upstream_mac_parity_scoreboard` asserting **`panics_all == 0`** across all **100** `rtest*.mac` suites and regenerating `docs/audits/PARITY_SCOREBOARD.md`.

#### Edit 2: Full Multi-Gate & 24-Feature Certification Sweep (PowerShell)
Run every command sequentially and verify **100% GREEN**:
```powershell
# 1. Formatting, strict lints & WebUI hygiene
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo clippy --workspace --all-targets --all-features -- -D warnings; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Get-ChildItem maxima-web/static/js/*.js | ForEach-Object { node --check $_.FullName; if ($LASTEXITCODE -ne 0) { exit 1 } }
python3 scripts/verify_css_classes.py; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# 2. Full 24-feature isolation matrix (sym-core + maxima-rs)
cargo build --workspace --all-features; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo build --workspace --no-default-features; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
foreach ($f in "tensor","diff","egraph","cse","codegen","parser","pipeline","poly","integrate","series","limit","solve","cas","bfloat","matrix","complex","specfn","transform","assume","pattern","numth","display","share","eval") {
    Write-Host "=== feature: $f ==="
    cargo check -p sym-core --no-default-features --features $f; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo check -p maxima-rs --no-default-features --features $f; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# 3. Full workspace tests, doctests & benchmark compile
$env:RUST_MIN_STACK="16777216"
cargo test --workspace --all-features; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test -p sym-core --all-features --doc; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo bench --workspace --all-features --no-run; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# 4. Complete G-F03 through G-F10 parity gate certification
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
foreach ($g in "phase_f03_parity_gates","phase_f04_parity_gates","phase_f05_parity_gates","phase_f06_parity_gates","phase_f07_parity_gates","phase_f08_parity_gates","phase_f09_parity_gates","phase_f10_parity_gates") {
    Write-Host "=== gate: $g ==="
    cargo test --test golden_parity $g -- --nocapture; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# 5. Final 100-suite PARITY_SCOREBOARD.md regeneration
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
```

#### Edit 3: Honest Documentation Closure (ADR-0012) & Commit
1. Update `README.md` with the final regenerated `docs/audits/PARITY_SCOREBOARD.md` totals (Core 50-suite aggregate `>= 75.0%` + All 100-suite aggregate, 0 panics).
2. Update `AGENTS.md` §1 to mark **Phase F10 (`G-F10`) CLOSED**.
3. Commit and push:
   ```powershell
   git add -A
   git commit -m "fix(eval,display,share,web,tests): complete Phase F10 Remediation Plan 1 (G-F10 certified)"
   git push origin main
   ```
