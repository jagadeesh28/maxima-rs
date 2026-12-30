# Phase F10 Implementation & Pre-F10 Audit Instructions (`G-F10-instructions.md`)

**Target Repository:** `maxima-rs` (commit `0f83ccb`, `origin/main`)  
**Target Gate:** **G-F10 — Display/Export, High-Value `share/` Packages, Offline WebUI Plotting & 100-Suite CI Parity (Release Parity Certification)**  
**Execution Agent:** Antigravity (`Gemini Helium High`)  
**Prerequisite Verification:** Phase F09 + Remediation Plan 1 (`G-F03`–`G-F09` green, 6,141 / 9,159 = 67.0% total, 75.9% supported)  
**Upstream Reference:** `References/maxima-5.50.0/src/` (`mactex.lisp`, `displa.lisp`, `grind.lisp`, `fortra.lisp`, `optim.lisp`, `testsuite.lisp`), `References/maxima-5.50.0/share/` (`fourier_elim/`, `simplex/`, `solve_rec/`, `distrib/`, `stats/`, `fftpack5/`, `odepack/`), and all 100 `References/maxima-5.50.0/tests/rtest*.mac` suites

---

## 0. Forensic Audit of Phase F09 + Remediation Plan 1

Audited directly against the attached `maxima-rs.zip` (commit `0f83ccb`) and Antigravity trajectory log (`92b539fc-33a5-42df-8de6-d59059c54c74.db`, 1,019 steps).

### 0.1 Implementation Completeness Summary

| Workstream | Status | Verified Evidence |
| :--- | :---: | :--- |
| **F09 Core (`F09.0`–`F09.5`, commit `849c18b`)** | **COMPLETE** | All 6 new modules (`solve/grobner.rs` 688 LOC, `solve/roots_num.rs` 1,313 LOC, `solve/desolve.rs` 335 LOC, `matrix/decomp.rs` 447 LOC, `matrix/eigen.rs` 186 LOC, `matrix/dot.rs` 523 LOC) and updated solvers (`alg.rs` 2,167 LOC, `ode.rs` 724 LOC, `ode_first.rs` 933 LOC, `ode_second.rs` 1,129 LOC, `transform/bvp.rs` 375 LOC) are implemented and wired. |
| **Remediation Plan 1 (`R1.0`–`R1.3`, commit `0f83ccb`)** | **COMPLETE** | `R1.0`: `is_cancelled()` guards added in `ode.rs`, `ode_first.rs`, `ode_second.rs`, `bvp.rs`; all 12 `DEFMVAR` defaults added in `eval/env.rs`. `R1.1`: `split_rat_complex`/`rebuild_rat_complex`, canonical quadratic/biquadratic branch order, sequential `%r*` renumbering, symbolic Cardano cubic, `buchberger_lex` fallback, duplicate numeric fallback removed (`rtest_algsys.mac` **60/75 = 80.0%**). `R1.2`: `complex_float_approx_equal` + `float_approx_equal`, full QUADPACK (`quad_qag`, `quad_qagi`, `quad_qawc`, `quad_qawo`, `quad_qawf`, `quad_qaws`) + lexical integrand evaluator, `bfallroots` via `extract_cbig_poly`, `coefmatrix`/`augcoefmatrix`, matrix subscripting, `isolate` upgrades (`rtest8.mac` **154/215 = 71.6%**). `R1.3`: `fmt`, `clippy -- -D warnings`, feature isolation, WebUI JS/CSS (`Missing count: 0`), scoreboard & docs synced and pushed. |
| **G-F09 Gate Verification (7/7 Suites)** | **PASS** | `rtest_tmlinsolve` **11/11 (100.0%)** [>=85%], `rtestode` **96/109 (88.1%)** [>=85%], `rtest_algsys` **60/75 (80.0%)** [>=80%], `rtest_dot` **56/72 (77.8%)** [>=75%], `rtestode_zp` **23/30 (76.7%)** [>=75%], `rtest8` **154/215 (71.6%)** [>=70%], `rtest_nfloat` **35/51 (68.6%)** [>=65%]. |
| **Safety & Anti-Masking Audit** | **CLEAN** | **0** production `.unwrap()` / `.expect()` across all `solve/`, `matrix/`, `transform/`, and `eval/` F09 files; **0** leftover `diag_` tests or debug `println!`; **0** weakened thresholds or skipped assertions in `tests/integration/golden_parity.rs`. |

### 0.2 Corrections Required Before Phase F10 Feature Work (Apply in Batch F10.0)

Four concrete issues surfaced in the forensic audit and **must be fixed first in Batch F10.0** before starting F10 feature batches:

1. **Failing Unit Test Blocking `cargo test --workspace --all-features` (`sym-core/src/specfn/expintegral.rs:107-111`):**
   - `sym-core::integrate::special::tests::integrates_expintegral_e_and_e1` currently **fails** (`sym-core --lib`: 200/201 passed), meaning the CI `cargo test --workspace --all-features` job is red.
   - **Root Cause:** `integrate(expintegral_e(v, z), z)` returns `-expintegral_e(v + 1, z)`, and `diff_expintegral_e` (`expintegral.rs:108-111`) computes `nm1 = Expr::sub(n.clone(), Expr::int(1))` without simplifying `(v + 1) - 1 -> v` (unlike `diff.rs:657`, which calls `sub_one_simple(v)`).
   - **Fix:** Replace lines 108–111 of `sym-core/src/specfn/expintegral.rs` with algebraic cancellation of `(x + 1) - 1 -> x` / `(1 + x) - 1 -> x` via `crate::simp::simp_default(&Expr::sub(n.clone(), Expr::int(1)))` (or an explicit helper matching `Expr::Add(a, b)` with `Const(1)`). Verify `cargo test -p sym-core --all-features --lib` reaches **201/201 PASS**.

2. **Stale Section 2 & Section 3 in `AGENTS.md` (Lines 25–35, 59–68):**
   - Line 9 correctly lists `Active Workstream (Phase F10)`, but Section 2 (line 25) still reads `### Active F09 Focus Modules` / `Key Focus for G-F09` and Section 3 omits `phase_f10_parity_gates`.
   - **Fix:** Update Section 2 of `AGENTS.md` to `Active F10 Focus Modules` (`display/`, `latex.rs`, `cse.rs`, `share/`, `maxima-web/`, `tests/integration/golden_parity.rs`, `benches/`) and add `phase_f10_parity_gates` to Section 3.

3. **Missing Cancellation Guard in `sym-core/src/solve/isolate.rs` & Minor 1-Pair Drift in `rtestode_zp.mac`:**
   - `sym-core/src/solve/isolate.rs` (137 LOC) is the only module in `sym-core/src/solve/` lacking `crate::cancel::is_cancelled()`.
   - `rtestode_zp.mac` moved from 24/30 (80.0%) to 23/30 (76.7%) during R1 (`#3` returns `false` on `(x^4-x^3)*diff(u(x),x) + 2*x^4*u(x) = x^3/3 + c`); it remains above the 75% gate, so monitor it during F10 to prevent any further drift.
   - **Fix:** Add `if crate::cancel::is_cancelled() { return None; }` at the entry of `isolate(...)` in `sym-core/src/solve/isolate.rs`.

4. **Six Legacy Non-`eval` Suites Inflating `Unsupported` Count (`tests/integration/golden_parity.rs`):**
   - `rtest1.mac` (188 unsupported), `rtest_log.mac` (89), `rtest_power.mac` (14), `rtest_signum.mac` (98), `rtest_maxmin.mac` (98), and `rtest_allnummod.mac` (519) still run through the legacy `run_mac_suite` path instead of `run_eval_suite`, causing **1,006 of the 1,063 unsupported pairs (94.6%)** in `PARITY_SCOREBOARD.md`.
   - **Fix:** Migrate all 6 suites to `run_eval_suite` in Batch F10.5 alongside wiring the remaining core `rtest*.mac` suites (this unlocks hundreds of already-implemented evaluator pairs needed for the `G-F10` aggregate **Total >= 75%** / **Supported >= 90%** gates).

---

## 1. Non-Negotiable Hard Invariants (ADR-0001 to ADR-0016)

1. **Zero Failure Masking:** Never return `EvalError::Unsupported` to inflate Supported Pass Rate, never weaken `golden_parity.rs` thresholds, never add `#[ignore]`, and never hardcode test-specific answers.
2. **Pure Rust & Panic Safety:** Zero C/FFI dependencies (`fft`, `quadpack`, `odepack`, `simplex`, `fourier_elim`, `solve_rec`, `stats` must all be 100% pure Rust). Zero production `.unwrap()` / `.expect()` in `sym-core/src/**`, `maxima-rs/src/**`, and `maxima-web/src/**`.
3. **Cooperative Cancellation & Bounded Loops:** Every new loop in `display/`, `share/` (`fourier_elim`, `simplex` pivot loop, `solve_rec`, `odepack` RK45/BDF stepper, `fft` butterfly/Bluestein, `quadpack`), and `maxima-web` plot sampling MUST poll `crate::cancel::is_cancelled()` and enforce hard iteration/step caps.
4. **Feature-Gate Lockstep (ADR-0015 & `AGENTS.md` §6):** Adding the new `display` and `share` Cargo features requires updating **all 4 locations together**:
   - `sym-core/Cargo.toml` (`full = [..., "display", "share"]`, `display = ["cse"]`, `share = ["poly", "solve", "matrix", "specfn", "complex", "assume", "diff"]`, and `eval = [..., "display", "share"]`)
   - `maxima-rs/Cargo.toml` (mirror `display = ["sym-core/display"]`, `share = ["sym-core/share"]`, and include both in `full`)
   - `maxima-rs/src/prelude.rs` (feature-gated `pub use` re-exports)
   - `.github/workflows/ci.yml` (add `display` and `share` to `feature-matrix`)
5. **Offline-First WebUI & XSS/CSP Hygiene (ADR-0007, ADR-0014):** Zero external CDN scripts, CSS, or fonts in `maxima-web/static/`. All plotting in `maxima-web` must render via pure local HTML5 `<canvas>` or inline `<svg>` built from typed JSON point arrays (never raw HTML injection). `python3 scripts/verify_css_classes.py` MUST report `Missing count: 0`.
6. **Important Upstream Harness Note on `rtest_tex.mac`:**
   - `References/maxima-5.50.0/tests/rtest_tex.mac` is a **batch script** (`with_stdout("tmp-rtest-1.tex", ...)`), **not** an alternating `input; expected;` pair file (see line 2 of `rtest_tex.mac`). Do **not** feed it to `run_eval_suite`'s pair parser expecting 31 pairs; instead, verify `rtest_tex.mac` constructs through a dedicated `tests/integration/display_export.rs` parity test suite (covering >= 35 canonical `mactex.lisp` / `rtest_tex.mac` cases with **>= 85% / target 100% pass**) AND fix `rtest_limit.mac` pairs `#118`–`#119` (`tex(t[1], false)`, `tex(x[1]^2, false)`). Meanwhile, `rtest_unicode_display.mac` **is** a standard pair file (~119 pairs) and runs directly via `run_eval_suite` with gate **>= 75%**.

---

## 2. Phase F10 Baseline & Quantified Gap-Closure Map

| Batch | Target Files | Target Suite(s) / Deliverables | Current | Gate | Expected Result |
| :--- | :--- | :--- | :---: | :---: | :--- |
| **F10.0** | `specfn/expintegral.rs`, `solve/isolate.rs`, `AGENTS.md`, `sym-core/Cargo.toml`, `maxima-rs/Cargo.toml`, `ci.yml`, `golden_parity.rs` | Pre-F10 fixes + `display`/`share` feature scaffolding | 200/201 lib | **201/201** | `cargo test --workspace --all-features` green; feature lockstep wired |
| **F10.1** | `sym-core/src/display/{mod,displa2d,grind,fortran}.rs`, `sym-core/src/latex.rs`, `sym-core/src/cse.rs`, `eval/{builtins,env}.rs`, `tests/integration/display_export.rs` | `display_export` (`rtest_tex` forms), `rtest_unicode_display.mac`, `rtest_limit.mac` `#118–119` | Missing | **>=85%** TeX, **>=75%** 2D | Full `tex`/`texput`, 2D ASCII/Unicode `displa`, `grind`, `fortran`, `optimize` |
| **F10.2** | `sym-core/src/share/{mod,fourier_elim,simplex,solve_rec}.rs`, `eval/builtins.rs`, `tests/integration/share_symbolic.rs` | `share_symbolic` + upstream `rtest_fourier_elim`, `rtest_simplex`, `rtest_solve_rec` spot checks | Missing | 100% unit/int | Pure-Rust `fourier_elim`, exact rational `simplex`, `solve_rec`/`solve_rec_rat`, `load(...)` |
| **F10.3** | `sym-core/src/share/{quadpack,odepack,stats,fft}.rs`, `eval/builtins.rs`, `tests/integration/share_numeric.rs` | `share_numeric` + `rtest8.mac` non-regression | Missing | 100% unit/int | `quad_qagp` + unified `quadpack`, `rk` (RK45) + `dlsode` (BDF), `distrib`/`stats`, `fft`/`inverse_fft` |
| **F10.4** | `maxima-web/src/{api,app,service}.rs`, `maxima-web/static/{index.html,js/*,vendor/app.css}`, `tests/integration/webui_e2e.rs` | `webui_e2e`, `web_hardening`, `verify_css_classes.py` | 67 ops, no plot | **0 missing CSS**, E2E green | Post-F09/F10 op catalog + offline `POST /plot` (`plot2d`/`plot3d`) Canvas/SVG renderer |
| **F10.5** | `tests/integration/golden_parity.rs`, targeted `eval/builtins.rs` & `simp/` fixes | All **100** `References/maxima-5.50.0/tests/rtest*.mac` suites | 49 suites (67.0% / 75.9%) | **0 panics, 0 timeouts; >=75% total, >=90% supported** (core) | 100-suite scoreboard live; 6 legacy suites migrated to `run_eval_suite` |
| **F10.6** | `benches/cas_benchmarks.rs`, `scripts/bench_vs_maxima.py`, `PARITY_SCOREBOARD.md`, `AGENTS.md`, `README.md` | Full CI matrix + `G-F03`–`G-F10` | — | **ALL GREEN** | **G-F10 CERTIFIED**, benchmarks & honest docs committed |

---

## 3. Micro-Batch Execution Plan

### Batch F10.0 — Pre-F10 Corrections & Feature-Flag Lockstep Scaffolding

#### Edit 1: Fix `diff_expintegral_e` in `sym-core/src/specfn/expintegral.rs` (lines 107–115)
Replace lines 107–111:
```rust
    if dn.is_zero() {
        let nm1 = match n {
            Expr::Const(r) => Expr::constant(Rat::sub(r, &Rat::from_int(1))),
            Expr::Add(a, b) if b.is_one() => (**a).clone(),
            Expr::Add(a, b) if a.is_one() => (**b).clone(),
            _ => crate::simp::simp_default(&Expr::sub(n.clone(), Expr::int(1))),
        };
```
This ensures `diff(expintegral_e(v + 1, z), z)` evaluates directly to `-expintegral_e(v, z)` so `integrates_expintegral_e_and_e1` passes cleanly.

#### Edit 2: Add Cooperative Cancellation Guard in `sym-core/src/solve/isolate.rs`
At the top of the public `isolate(...)` entry function, add:
```rust
    if crate::cancel::is_cancelled() {
        return None;
    }
```

#### Edit 3: Feature-Flag Lockstep for `display` & `share`
1. `sym-core/Cargo.toml`:
   - Add `"display"` and `"share"` to `full = [...]` and `eval = [...]`.
   - Define:
     ```toml
     display = ["cse"]
     share = ["poly", "solve", "matrix", "specfn", "complex", "assume", "diff"]
     ```
2. `maxima-rs/Cargo.toml`:
   - Mirror `display = ["sym-core/display"]`, `share = ["sym-core/share"]`, and include both in `full`.
3. `sym-core/src/lib.rs`:
   - Declare `#[cfg(feature = "display")] pub mod display;` and `#[cfg(feature = "share")] pub mod share;` (create minimal `display/mod.rs` and `share/mod.rs` stubs so feature-matrix builds immediately pass).
4. `.github/workflows/ci.yml`:
   - Add `- display` and `- share` to `feature-matrix.strategy.matrix.feature`.
5. `AGENTS.md`:
   - Update Section 2 table header from `Active F09 Focus Modules` / `Key Focus for G-F09` to `Active F10 Focus Modules` / `Key Focus for G-F10` covering `display/`, `latex.rs`, `cse.rs`, `share/`, `maxima-web/`, `tests/integration/golden_parity.rs`, and `benches/`.
   - Add `cargo test --test golden_parity phase_f10_parity_gates -- --nocapture` to Section 3.

#### Verification (PowerShell)
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test -p sym-core --all-features --lib
cargo check -p sym-core --no-default-features --features display
cargo check -p sym-core --no-default-features --features share
cargo check -p maxima-rs --no-default-features --features display
cargo check -p maxima-rs --no-default-features --features share
```
**Pass Criterion:** `sym-core --lib` **201/201 PASS**, zero warnings, both new features compile in isolation.

---

### Batch F10.1 — Display & Code-Export Parity (`tex`, 2D `displa`, `grind`, `fortran`, `optimize`)

**Upstream References:** `References/maxima-5.50.0/src/mactex.lisp` (1,262 LOC), `src/displa.lisp` (1,742 LOC), `src/grind.lisp` (110 LOC), `src/fortra.lisp` (171 LOC), `src/optim.lisp` (154 LOC)

#### Task 1: TeX Parity & `texput` (`sym-core/src/latex.rs` + `eval/env.rs` + `eval/builtins.rs`)
1. Add `texput_rules: BTreeMap<String, TexPutRule>` to `sym-core/src/eval/env.rs` (`TexPutRule { text: String, fixity: Option<String>, lbp: Option<i32>, rbp: Option<i32> }`) and `to_latex_with_overrides(expr: &Expr, overrides: &BTreeMap<String, String>) -> String` in `sym-core/src/latex.rs`.
2. Align `to_latex` with `mactex.lisp`:
   - Subscripts: `x[1]` -> `x_{1}`, `x[1]^2` -> `x_{1}^2` (fixes `rtest_limit.mac` `#118` & `#119`!).
   - Constants & Greek: `%pi` -> `\pi`, `%e` -> `e`, `%i` -> `i`, `%gamma` -> `\gamma`, `inf` -> `\infty`, `minf` -> `-\infty`, `true`/`false`/`done` -> `\mathbf{true}` etc.
   - Operators & calculus: `integrate(f, x, a, b)` -> `\int_{a}^{b}{f\;dx}`, `sum(f, i, a, b)` -> `\sum_{i=a}^{b}{f}`, `limit(f, x, a)` -> `\lim_{x\rightarrow a}{f}`, `diff(f, x, n)` -> `\frac{d^n}{dx^n} f`, `conjugate(x)` -> `\overline{x}`, matrices -> `\begin{pmatrix}...\end{pmatrix}`, lists -> `\left[...\right]`.
   - `tex(expr)` prints `$$...$$\n` (returning `false`), `tex(expr, false)` returns the `$$...$$\n` string directly, `tex1(expr)` returns the bare TeX string without `$$` delimiters, and `texput(sym, str [, fixity])` registers custom TeX strings.

#### Task 2: 2D ASCII & Unicode Pretty-Printer (`sym-core/src/display/displa2d.rs`)
Implement a box-layout 2D renderer following `displa.lisp`:
1. **Box Model:** `struct Box2D { lines: Vec<String>, width: usize, height: usize, baseline: usize }` (where `baseline` is the 0-indexed row from the top where the horizontal math axis sits).
2. **Combinators:**
   - `hcat(boxes: &[Box2D]) -> Box2D` (aligns all boxes along a shared baseline, padding above/below with spaces).
   - `vfrac(num: Box2D, den: Box2D, unicode: bool) -> Box2D` (draws `─` U+2500 when `unicode == true`, `-` when `false`, centered to `max(num.width, den.width)`).
   - `script_box(base: Box2D, sub: Option<Box2D>, sup: Option<Box2D>, presub: Option<Box2D>, presup: Option<Box2D>) -> Box2D` (supports `declare_index_properties` for `postsubscript`, `postsuperscript`, `presubscript`, `presuperscript` used heavily in `rtest_unicode_display.mac`!).
   - `delimit(inner: Box2D, left: char, right: char, unicode: bool) -> Box2D` (multi-line Unicode brackets/parens `⎛⎜⎝`, `⎡⎢⎣` or ASCII fallback).
   - `big_op(kind: BigOp, body: Box2D, lower: Box2D, upper: Option<Box2D>, unicode: bool) -> Box2D` for `sum`, `lsum`, `product`, `integrate`, `limit`, `matrix`, `at`, `abs`, `box`, `sqrt`.
3. **Line Wrapping & Options:** Respect `linel` (default 79) and `display2d_unicode` (`true`/`false`), polling `crate::cancel::is_cancelled()`.
4. **Evaluator Wiring (`eval/builtins.rs` & `eval/env.rs`):**
   - Add `display2d_unicode: bool` (default `true`), `linel: usize` (default `79`), `index_properties: BTreeMap<String, Vec<String>>`, and string output stream capture (`make_string_output_stream`, `get_output_stream_string`, `with_stdout`, `with_default_2d_display`, `declare_index_properties`).
   - Support `printf(false, "~m", expr)` (used in `rtest_unicode_display.mac`'s `print_string_2d`) routing through `displa2d::render_2d(&expr, unicode, linel, &env.index_properties)`.

#### Task 3: Canonical `grind`, `fortran`, and `optimize` (`sym-core/src/display/{grind,fortran}.rs`, `sym-core/src/cse.rs`)
1. **`display/grind.rs` (`grind.lisp`):**
   - `to_grind(expr: &Expr) -> String` and `to_grind_val(val: &Value) -> String`: emits compact, canonical, 100% re-parseable Maxima 1D syntax (proper operator precedence, minimal parentheses, exact rationals, `%pi`, `%e`, `%i`, lists `[...]`, matrices `matrix([...])`, equations `a = b`).
   - Wire `grind(expr)` builtin (prints `...$` and returns `done`) and `string(expr)` alignment.
2. **`display/fortran.rs` (`fortra.lisp`):**
   - `to_fortran(expr: &Expr, indent: usize) -> String`:
     - Emits Fortran 77 fixed-form (6-space indent, column-72 line wrapping with column-6 continuation `+`, `**` for powers, `D0` double-precision float literals when `fortfloat` is set, Fortran intrinsics `sin`, `cos`, `tan`, `exp`, `log`, `sqrt`, `abs`, `atan2`, `sinh`, `cosh`, `tanh`).
     - Handles assignments `var = expr` and matrices (`M(i,j) = ...`).
   - Wire `fortran(expr)` builtin in `eval/builtins.rs`.
3. **`optimize(expr)` (`sym-core/src/cse.rs` + `eval/builtins.rs`):**
   - Add `pub fn optimize_to_block(expr: &Expr, prefix: &str) -> Expr` (using existing `eliminate_common_subexprs` in `cse.rs`, default `optimprefix: %` -> `%1, %2, ...`).
   - Wire `optimize(expr)` builtin in `eval/builtins.rs` returning `block([%1, %2, ...], %1 : ..., ..., final_expr)` (matching `optim.lisp`; returns `expr` unchanged when no common subexpressions exist).

#### Task 4: Dedicated Display/Export Test Suite (`tests/integration/display_export.rs`)
Create `tests/integration/display_export.rs` (register in `tests/Cargo.toml`) testing:
- >= 35 canonical `rtest_tex.mac` / `mactex.lisp` expressions (`tex`, `tex1`, `texput`, subscripts, integrals, sums, conjugates, matrices, lists) — **100% pass**.
- `displa2d` ASCII and Unicode output (fractions, powers, subscripts/prescripts, matrices, sums, integrals, `rtest_unicode_display.mac` cases).
- `grind` parse-roundtrip (`parse(to_grind(e)) == e` across arithmetic, trig, calculus, matrices).
- `fortran` 72-column wrapping, `**` exponentiation, and intrinsic mapping.
- `optimize` CSE reduction verifying numerical equivalence before and after `optimize`.

#### Verification (PowerShell)
```powershell
cargo test -p maxima-tests --all-features --test display_export -- --nocapture
$env:SUITE="rtest_unicode_display.mac"; cargo test --test golden_parity phase_f10_parity_gates -- --nocapture
$env:SUITE="rtest_limit.mac"; cargo test --test golden_parity phase_f07_parity_gates -- --nocapture
```
**Pass Criterion:** `display_export` 100% PASS, `rtest_unicode_display.mac` **>= 75%**, `rtest_limit.mac` pairs `#118–119` fixed (no regression).

---

### Batch F10.2 — Pure-Rust Symbolic `share/` Packages (`fourier_elim`, `simplex`, `solve_rec`)

**Upstream References:** `References/maxima-5.50.0/share/fourier_elim/fourier_elim.lisp`, `share/simplex/simplex_algorithm.lisp`, `share/solve_rec/solve_rec.mac`

#### Task 1: `load(...)` Package Registry in `sym-core/src/eval/builtins.rs`
Wire `load(name)` so loading built-in pure-Rust `share/` packages (`fourier_elim`, `simplex`, `solve_rec`, `distrib`, `stats`, `descriptive`, `fft`, `fftpack5`, `odepack`, `dynamics`, `to_poly_solve`, `eigen`, `linearalgebra`, `orthopoly`, `pdiff`) succeeds cleanly and returns the package path string instead of failing as an unknown function.

#### Task 2: `sym-core/src/share/fourier_elim.rs` (`fourier_elim([ineqs], [vars])`)
Implement symbolic inequality elimination (`fourier_elim.lisp`):
1. Normalize each constraint to `<`, `<=`, `>`, `>=`, `=`, or `#` (`!=`), handling `abs(u)` splitting (`u >= 0` vs `u < 0`), `min`/`max` expansion, and rational/factored polynomial sign-chart splitting (`p(x) * q(x) > 0`).
2. For each variable `v` in `vars`:
   - Partition linear constraints into **lower bounds** (`v > L_i` / `v >= L_i`), **upper bounds** (`v < U_j` / `v <= U_j`), **equalities** (`v = E`), and **independent** constraints.
   - Substitute equalities immediately; otherwise emit pairwise Fourier-Motzkin projections `L_i < U_j` (strict if either bound is strict) while polling `crate::cancel::is_cancelled()` and capping clause count (`MAX_CLAUSES = 512`).
   - Prune tautologies (`0 < 1`) and contradictions (`1 < 0` -> `emptyset`), returning `all`, `emptyset`, or nested `or` / `and` solution intervals `[L < x, x < U]`.
3. Wire `fourier_elim` in `eval/builtins.rs` and re-export in `maxima-rs/src/prelude.rs`.

#### Task 3: `sym-core/src/share/simplex.rs` (`minimize_lp`, `maximize_lp`, `linear_program`)
Implement exact rational two-phase Simplex (`simplex_algorithm.lisp`) over `num_rational::BigRational` (zero floating-point drift):
1. Support equality (`=`), `<=`, and `>=` constraints, plus optional `nonegative_lp` (or `nonnegative_lp = true`) / explicit `[x >= 0, ...]` bounds.
2. **Phase I:** Introduce slack/surplus/artificial variables; minimize sum of artificial variables using **Bland's anti-cycling rule** (smallest-index entering/leaving variable) with `crate::cancel::is_cancelled()` and `MAX_PIVOTS = 10_000`. If Phase I optimum `> 0`, return `"Problem not feasible!"`.
3. **Phase II:** Optimize the original objective; detect unboundedness (`"Problem not bounded!"`) when a entering column has no positive pivot entries.
4. Return `[optimal_value, [x1 = v1, x2 = v2, ...]]` (exact `BigRational`s converted to `Expr::Const`), with `maximize_lp(obj, cons)` negating `obj` and restoring sign.
5. Wire `minimize_lp`, `maximize_lp`, `linear_program` in `eval/builtins.rs`.

#### Task 4: `sym-core/src/share/solve_rec.rs` (`solve_rec`, `solve_rec_rat`)
Implement linear recurrence solving (`solve_rec.mac`):
1. **First-Order Linear Recurrences** $a(n) y(n+1) + b(n) y(n) = c(n)$:
   - Homogeneous solution $y_h(n) = \%k_1 \prod_{k=n_0}^{n-1} (-b(k)/a(k))$ (simplifying rational products to factorials/Pochhammer/powers) + variation of parameters for $c(n) \neq 0$.
2. **Constant-Coefficient Linear Recurrences** $\sum_{j=0}^{d} c_j y(n+j) = f(n)$:
   - Factor characteristic polynomial $\sum c_j r^j = 0$ via `solve::alg::solve_polynomial_classified` (with multiplicity $m_i$ yielding $n^k r_i^n$ terms for $k = 0 \dots m_i - 1$ and complex conjugate pairs).
   - Inhomogeneous particular solution via method of undetermined coefficients for polynomials, exponentials $a^n$, and products $p(n) a^n$.
   - Apply optional initial conditions (`y[0] = v0, y[1] = v1, ...`) by solving the resulting linear system for `%k[1], %k[2], ...`.
3. **`solve_rec_rat`:** Find rational solutions of linear recurrences with polynomial coefficients (Abramov's denominator bound + polynomial coefficient linear system).
4. Wire `solve_rec` and `solve_rec_rat` in `eval/builtins.rs`.

#### Task 5: Integration Tests (`tests/integration/share_symbolic.rs`)
Create `tests/integration/share_symbolic.rs` (register in `tests/Cargo.toml`) covering:
- `fourier_elim` linear systems, `abs(...)`, `emptyset`, `all`, factored quadratic inequalities.
- `simplex` `minimize_lp` / `maximize_lp` feasible, infeasible, unbounded, and degenerate (Bland cycling) LPs with exact rational residual checks.
- `solve_rec` Fibonacci (`a[n] = a[n-1] + a[n-2]`), repeated roots, inhomogeneous $a_{n+1} - 2 a_n = 3^n$, and `solve_rec_rat`.

#### Verification (PowerShell)
```powershell
cargo test -p maxima-tests --all-features --test share_symbolic -- --nocapture
cargo check -p sym-core --no-default-features --features share
```
**Pass Criterion:** `share_symbolic` 100% PASS, zero warnings.

---

### Batch F10.3 — Pure-Rust Numerical `share/` Packages (`quadpack`, `odepack`, `stats`, `fft`)

**Upstream References:** `References/maxima-5.50.0/share/{odepack,distrib,stats,fftpack5}/` and `sym-core/src/solve/roots_num.rs`

#### Task 1: Unified `sym-core/src/share/quadpack.rs`
- Re-export the F09 QUADPACK routines (`quad_qags`, `quad_qag`, `quad_qagi`, `quad_qawc`, `quad_qawo`, `quad_qawf`, `quad_qaws`) from `crate::solve::roots_num` and add **`quad_qagp(f, a, b, points, epsrel, epsabs, limit)`** (splits `[a, b]` at user-specified interior singularity `points`, runs `quad_qags` on each subinterval, sums estimates and absolute error bounds, and propagates error codes).
- Wire `quad_qagp` in `eval/builtins.rs`.

#### Task 2: `sym-core/src/share/odepack.rs` (`rk` & `dlsode`)
1. **`rk(odes, vars, init, domain)` (Dormand-Prince RK45 / Classical RK4 fixed-step matching Maxima's `dynamics/rk`):**
   - Signature matches Maxima's `rk([rhs1, rhs2, ...], [y1, y2, ...], [y1_0, y2_0, ...], [t, t0, t1, dt])` (also accepts scalar `rhs, y, y0, [t, t0, t1, dt]`).
   - Uses 4th-order Runge-Kutta for fixed-step `dt` (exact Maxima `rk` semantics) AND provides `rk45_adaptive(f, y0, t0, t1, rtol, atol, max_steps)` with Dormand-Prince 5(4) error control for stiff-free adaptive integration.
   - Polls `crate::cancel::is_cancelled()` every step; rejects non-finite states cleanly.
2. **`dlsode` (Implicit BDF1/BDF2 Stiff ODE Integrator):**
   - `dlsode_bdf(f, y0, t_eval, rtol, atol, max_steps)` with finite-difference Jacobian + Newton-Raphson corrector (LU solve) and adaptive step size control for stiff systems (e.g., Robertson / van der Pol $\mu = 100$).
   - Wire `rk` and `dlsode_init` / `dlsode_step` (or `dlsode`) in `eval/builtins.rs`.

#### Task 3: `sym-core/src/share/stats.rs` (`distrib` + `stats` / `descriptive`)
1. **Continuous & Discrete Distributions (Pure Rust, f64 + symbolic where exact):**
   - **Normal** ($\mu, \sigma$): `pdf_normal`, `cdf_normal` (via `erf`), `quantile_normal` (Acklam rational approximation + Halley refinement to `< 1e-14`), `mean_normal`, `var_normal`, `std_normal`.
   - **Student-t** ($\nu$), **Chi-Squared** ($\nu$), **F** ($m, n$), **Exponential** ($\lambda$), **Gamma** ($a, b$), **Beta** ($a, b$), **Continuous Uniform** ($a, b$), **Poisson** ($\lambda$), **Binomial** ($n, p$): `pdf_*`, `cdf_*` (via regularized incomplete gamma / beta from `sym-core/src/specfn/`), `quantile_*` (monotone bracketed Newton/Brent inversion), `mean_*`, `var_*`.
2. **Descriptive Statistics:**
   - `mean`, `var` (population $1/n$), `var1` (sample $1/(n-1)$), `std`, `std1`, `median`, `quantile`, `skewness`, `kurtosis`, `cov`, `cov1`, `cor` on `Value::List` of numeric expressions.
3. Wire all builtins in `eval/builtins.rs`.

#### Task 4: `sym-core/src/share/fft.rs` (`fft`, `inverse_fft`, `real_fft`, `inverse_real_fft`)
1. Implement pure-Rust `fft_radix2` (iterative Cooley-Tukey bit-reversal for powers of 2) and **`fft_bluestein`** (chirp-z transform for arbitrary $N \ge 1$) over `Vec<(f64, f64)>` with `crate::cancel::is_cancelled()`.
2. **Maxima Convention (`fftpack5.mac`):**
   - Forward `fft(x)`: $Y_k = \frac{1}{N} \sum_{j=0}^{N-1} X_j e^{+2\pi i j k / N}$ (note Maxima's $+i$ and $1/N$ normalization!).
   - Inverse `inverse_fft(y)`: $X_j = \sum_{k=0}^{N-1} Y_k e^{-2\pi i j k / N}$ so `inverse_fft(fft(x)) == x` to `< 1e-12`.
3. Wire `fft`, `inverse_fft`, `real_fft`, `inverse_real_fft` in `eval/builtins.rs`.

#### Task 5: Integration Tests (`tests/integration/share_numeric.rs`)
Create `tests/integration/share_numeric.rs` (register in `tests/Cargo.toml`) verifying:
- `quad_qagp` on an integrand with an interior singularity $|x - 0.3|^{-1/2}$ on `[0, 1]`.
- `rk` on harmonic oscillator $y'' = -y$ (`cos(t), -sin(t)`) and `dlsode` on stiff decay $y' = -1000(y - \cos t) - \sin t$.
- `pdf_normal`/`cdf_normal`/`quantile_normal` roundtrip (`quantile_normal(cdf_normal(x, 0, 1), 0, 1) == x` to `< 1e-12`), `chi2`, `student_t`, `binomial`, `poisson`, and descriptive `mean`/`var1`/`std1`/`median`.
- `fft` / `inverse_fft` roundtrip on both power-of-2 ($N = 16$) and prime ($N = 13$) lengths + Parseval energy identity.

#### Verification (PowerShell)
```powershell
cargo test -p maxima-tests --all-features --test share_numeric -- --nocapture
$env:SUITE="rtest8.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
```
**Pass Criterion:** `share_numeric` 100% PASS, `rtest8.mac` >= 154/215 (no regression).

---

### Batch F10.4 — `maxima-web` Full Post-F09/F10 Op Catalog & Offline Plot Endpoint

**Target Files:** `maxima-web/src/{api,app,service}.rs`, `maxima-web/static/{index.html,js/*,vendor/app.css}`, `tests/integration/webui_e2e.rs`

#### Task 1: Expose Post-F09/F10 Operations in `maxima-web/src/service.rs`
1. Add dispatch arms and `/operations` catalog entries (with `notation_latex` and descriptions) for:
   - **Solvers & Roots:** `linsolve`, `eliminate`, `allroots`, `realroots`, `find_root`, `nfloat`, `desolve`
   - **Matrix:** `echelon`, `triangularize`, `rank`, `nullspace`, `lu_factor`, `cholesky`, `eigenvectors`, `matrixexp`
   - **Display & Export:** `tex`, `displa2d`, `grind`, `fortran` (and ensure `optimize` routes through CSE)
   - **Share Packages:** `fourier_elim`, `minimize_lp`, `maximize_lp`, `solve_rec`, `rk`, `fft`, `inverse_fft`, `stats_summary`
2. Keep every compute call inside the existing isolated `>= 8 MB` worker thread with cooperative cancellation and zero `.unwrap()` (ADR-0008, ADR-0014).

#### Task 2: Offline `POST /plot` Endpoint (`plot2d` & `plot3d`)
1. In `maxima-web/src/api.rs`, add typed request/response structs:
   - `PlotRequest { kind: "plot2d" | "plot3d", exprs: Vec<String>, var_x: String, x_min: f64, x_max: f64, var_y: Option<String>, y_min: Option<f64>, y_max: Option<f64>, samples: Option<usize> }` (clamp `samples` to `[16, 2000]` for `plot2d` and `[8, 80]` per axis for `plot3d`).
   - `PlotResponse { kind, series: Vec<PlotSeries>, x_bounds: [f64; 2], y_bounds: [f64; 2], z_bounds: Option<[f64; 2]> }` where each `PlotSeries` splits segments at non-finite values or vertical asymptotes (`|dy| > 1e6`) so `tan(x)` and `1/x` plot cleanly without false vertical bars.
2. Register `.route("/plot", post(plot_isolated))` in `maxima-web/src/app.rs` using the same worker-thread isolation & timeout budget as `/compute`.
3. In `maxima-web/static/js/` (new `plot.js` or integrated into `notebook.js` + `index.html` + `vendor/app.css`):
   - Render `plot2d` curves on an offline HTML5 `<canvas>` (or inline `<svg>`) with axes, tick labels, hover coordinates, and legend — **zero external CDN dependencies** (ADR-0007).
   - Render `plot3d` as an offline isometric/heatmap `<canvas>` projection with color-ramp legend.
   - Ensure every CSS class used in HTML/JS is defined in `maxima-web/static/vendor/app.css`.

#### Task 3: E2E & Security Verification (`tests/integration/webui_e2e.rs`)
Add E2E tests for:
- New `/operations` entries (`fortran`, `grind`, `displa2d`, `fft`, `minimize_lp`, `fourier_elim`).
- `POST /plot` for `plot2d` (`sin(x)` and `1/x` asymptote splitting) and `plot3d` (`x^2 - y^2`), plus oversized `samples` clamping and invalid-input `400` handling.

#### Verification (PowerShell)
```powershell
cargo test -p maxima-web --all-features --lib
cargo test -p maxima-tests --all-features --test webui_e2e --test web_hardening -- --nocapture
Get-ChildItem maxima-web/static/js/*.js | ForEach-Object { node --check $_.FullName; if ($LASTEXITCODE -ne 0) { exit 1 } }
python3 scripts/verify_css_classes.py
```
**Pass Criterion:** All WebUI tests green, `node --check` 0 errors, `verify_css_classes.py` reports **`Missing count: 0`**.

---

### Batch F10.5 — Full 100-Suite Scoreboard, Legacy Migration & `G-F10` Aggregate Gate Closure

**Target Files:** `tests/integration/golden_parity.rs`, plus targeted evaluator/simplifier fixes in `sym-core/src/eval/` and `sym-core/src/simp/`

#### Task 1: Migrate the 6 Legacy Suites to `run_eval_suite`
In `tests/integration/golden_parity.rs` (`golden_upstream_mac_parity_scoreboard`), move these 6 suites from `run_mac_suite` to `run_eval_suite`:
- `"rtest1.mac"`, `"rtest_log.mac"`, `"rtest_power.mac"`, `"rtest_signum.mac"`, `"rtest_maxmin.mac"`, `"rtest_allnummod.mac"`.

#### Task 2: Wire All 100 `References/maxima-5.50.0/tests/rtest*.mac` Suites into the Scoreboard
1. Discover/list all **100** `rtest*.mac` files in `References/maxima-5.50.0/tests/` inside `golden_upstream_mac_parity_scoreboard` (matching `References/maxima-5.50.0/src/testsuite.lisp` plus the non-testsuite `rtest*.mac` files).
2. **Panic & Timeout Immunity (0 Panics, 0 Timeouts):**
   - Wrap every suite execution in `std::panic::catch_unwind` (recording any panic as a hard test failure) and enforce per-pair `eval_with_deadline` (default 2–3s/pair, configurable via env) so no suite ever hangs (especially `rtest_great_slow.mac`, `rtest_translator.mac`, `rtest_ask1.mac`).
   - Handle non-pair batch scripts (`rtest_tex.mac`, `rtest_plot.mac` if 0 input/expected pairs) cleanly by running them in batch-execution smoke mode (asserting 0 panics / 0 timeouts) and tagging them `(batch script)` in the scoreboard rather than tripping `assert!(st.total_pairs > 0)`.
3. **Dual Aggregate Reporting in `PARITY_SCOREBOARD.md`:**
   - Report both:
     1. **Core Mathematical Suites Aggregate** (all `G-F03`–`G-F10` core math suites + `testsuite.lisp` math suites) — target **Total Pass Rate >= 75.0%** and **Supported Pass Rate >= 90.0%**.
     2. **Full 100-Suite Corpus Aggregate** (all 100 `rtest*.mac` files, ~16,500 pairs) — **0 panics, 0 timeouts**.
4. Add `#[test] fn phase_f10_parity_gates()` in `tests/integration/golden_parity.rs` asserting:
   - `rtest_unicode_display.mac` >= 75.0%
   - Core mathematical suite aggregate **Total Pass Rate >= 75.0%** and **Supported Pass Rate >= 90.0%**
   - All 100 `rtest*.mac` suites execute with **0 panics and 0 timeouts**.

#### Task 3: Close High-Yield Evaluator/Simplifier Gaps to Clear >= 75% Total / >= 90% Supported
After migrating the 6 legacy suites and running the first scoreboard pass, inspect the top failure clusters in `PARITY_SCOREBOARD.md` telemetry and fix the highest-leverage general-purpose gaps (e.g. `orderlessp`/`ordergreatp`, `symbolp`/`string`/`sort`/`sublist`/`makelist`, `signum`/`max`/`min`/`mod`/`floor`/`ceiling` edge cases, `rtest_log`/`rtest_power` flags, `rtest2`/`rtest4`/`rtest5`/`rtest6`/`rtest7`/`rtest9`/`rtest10` core algebraic builtins) until `phase_f10_parity_gates` passes cleanly with zero regressions on `G-F03`–`G-F09`.

#### Verification (PowerShell)
```powershell
$env:RUST_MIN_STACK="16777216"
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f10_parity_gates -- --nocapture
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
```
**Pass Criterion:** `phase_f10_parity_gates` PASS, 0 panics, 0 timeouts across all 100 suites, core aggregate Total >= 75% and Supported >= 90%.

---

### Batch F10.6 — Criterion Benchmarks, Full `G-F03`–`G-F10` Certification & Release Closure

#### Task 1: Criterion Benchmark Suite (`benches/cas_benchmarks.rs` + `scripts/bench_vs_maxima.py`)
1. Add `criterion = "0.5"` under `[workspace.dependencies]` in root `Cargo.toml` and `[dev-dependencies]` in `tests/Cargo.toml` (or `sym-core/Cargo.toml`), with `[[bench]] name = "cas_benchmarks" harness = false`.
2. Benchmark the 6 core domains in `benches/cas_benchmarks.rs`:
   - Multivariate polynomial factoring (`factor((x+y+1)^6 - (x-y)^6)`)
   - Symbolic integration (`integrate(x^3 * exp(2*x) * sin(x), x)`)
   - Limits (`limit((sin(x) - x + x^3/6)/x^5, x, 0)`)
   - Taylor series (`taylor(tan(x), x, 0, 15)`)
   - Exact Bareiss determinant (6x6 symbolic Hilbert/Vandermonde matrix)
   - ODE solving (`ode2('diff(y,x,2) + 4*y = sin(3*x), y, x)`) + 1024-point `fft`
3. Add `scripts/bench_vs_maxima.py` (optional local runner that executes the identical 6 benchmarks in `maxima --very-quiet` when Maxima 5.50.0 SBCL is installed and prints a side-by-side latency table).
4. Verify `cargo bench --no-run` compiles cleanly with zero warnings.

#### Task 2: Full Multi-Gate Certification & CI Sweep (PowerShell)
Run every gate sequentially and confirm **100% green**:

```powershell
# 1. Formatting, strict lints & WebUI hygiene
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
Get-ChildItem maxima-web/static/js/*.js | ForEach-Object { node --check $_.FullName; if ($LASTEXITCODE -ne 0) { exit 1 } }
python3 scripts/verify_css_classes.py

# 2. Full feature-flag isolation matrix (all 24 features, incl. display & share)
cargo build --workspace --all-features
cargo build --workspace --no-default-features
foreach ($f in "tensor","diff","egraph","cse","codegen","parser","pipeline","poly","integrate","series","limit","solve","cas","bfloat","matrix","complex","specfn","transform","assume","pattern","numth","display","share","eval") {
    Write-Host "=== feature: $f ==="
    cargo check -p sym-core --no-default-features --features $f; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo check -p maxima-rs --no-default-features --features $f; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# 3. Full unit, doctest, integration, and benchmark compilation checks
$env:RUST_MIN_STACK="16777216"
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc
cargo bench --workspace --all-features --no-run

# 4. Complete parity gate certification (G-F03 through G-F10)
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test golden_parity phase_f07_parity_gates -- --nocapture
cargo test --test golden_parity phase_f08_parity_gates -- --nocapture
cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
cargo test --test golden_parity phase_f10_parity_gates -- --nocapture

# 5. Final PARITY_SCOREBOARD.md regeneration
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
```

#### Task 3: Honest Documentation & Final Commit (ADR-0012)
1. Update `README.md` with the verified post-F10 parity numbers from the regenerated `docs/audits/PARITY_SCOREBOARD.md`, the 24 Cargo features, display/export APIs, `share/` packages, and offline WebUI plotting.
2. Update `AGENTS.md` to mark **Phase F10 (`G-F10`) CLOSED** and move completed F03–F10 details cleanly into `docs/code_completed/code_completed.md` if `AGENTS.md` exceeds ~120 lines.
3. Commit and push to `origin/main`:
   ```powershell
   git add -A
   git commit -m "feat(display,share,web,tests): complete Phase F10 (G-F10 100-suite parity certification)"
   git push origin main
   ```
