# `maxima-rs` — Comprehensive 1:1 Maxima 5.50.0 Parity Implementation Plan

**Status:** Master Implementation Blueprint (Post-P5 → F10 Certification)  
**Target Standard:** Maxima 5.50.0 (`References/maxima-5.50.0/`) + Offline-First `maxima-web` Studio  
**Companion Phase Cards:** `docs/instructions/further_plan-01.md` through `docs/instructions/further_plan-10.md`  
**Verbatim F01 (P5.5 + P6) Patch Source:** `docs/instructions/further_phase_instructions.md`  
**Prior Audits Synthesized:** `docs/recommendations/maxima_550_parity_instructions.md`, `docs/recommendations/audit_UI_recommendations.md`, `docs/instructions/p3_*.md`, `docs/instructions/p4_*.md`, `docs/instructions/p5_*.md`, `docs/audits/PARITY_SCOREBOARD.md`

---

## 1. Executive Summary & Verified Baseline Snapshot

`maxima-rs` has completed Phases 1–53 (v0.2.0) and P0–P5 partial parity. This document is the single authoritative engineering plan for closing every remaining gap to achieve **1:1 Maxima 5.50.0 parity** across language evaluation, simplification, assumptions, algebraic/polynomial computation, integration, limits/series/summation, special functions/transforms, solvers/ODEs/linear algebra, display/export, high-value `share/` packages, WebUI Studio parity, and the full 100-suite upstream `.mac` golden corpus.

### 1.1 Verified Repository & Upstream Footprint

| Component | Verified Count / Size | Key Contents |
| :--- | :--- | :--- |
| `sym-core/src/` | **25,243 LOC** | AST (`expr.rs`), 92 provenanced `egg` rules (`rules/`), parsers (`parser/`), `assume/`, `complex/`, `specfn/`, `poly/`, `integrate/`, `solve/`, `limit/`, `series.rs`, `transform/`, `matrix/`, `bfloat.rs` |
| `maxima-web/src/` | **4,771 LOC** | Offline Axum 0.8 server, 56 `OPERATIONS` entries (`service.rs:335`), 28 `functions_catalog()` entries (`service.rs:3785`), `rust-embed` static assets |
| `tests/` (`maxima-tests`) | **7,896 LOC** | Integration suites, proptests, `golden_parity.rs` (2,375 LOC including inline `MacSession` at line 1011) |
| `sym-macros/src/` | **520 LOC** | `sym_fn!`, `sym_eval!` |
| `maxima-rs/src/` | **130 LOC** | Facade crate & prelude re-exports |
| **Rust Workspace Total** | **38,560 LOC** | Rust `edition = "2024"`, MSRV `1.88`, 19 Cargo features in `sym-core/Cargo.toml` (`full`) |
| `References/maxima-5.50.0/src/*.lisp` | **199 files / 124,233 LOC** | Authoritative Common Lisp reference implementation |
| `References/maxima-5.50.0/share/` | **66 directories** | Official add-on packages (`diffequations`, `fourier_elim`, `simplex`, `solve_rec`, `distrib`, `stats`, `odepack`, `fftpack5`, `to_poly_solve`, ...) |
| `References/maxima-5.50.0/tests/rtest*.mac` | **100 files / 58,226 lines** | 2,031,157 bytes, 27,015 `;` tokens (`src/testsuite.lisp` lists 159 `rtest` references across `$testsuite_files` and `$share_testsuite_files`) |

### 1.2 Live Dual-Metric Parity Baseline (`docs/audits/PARITY_SCOREBOARD.md`)

> **Important:** Current `PARITY_SCOREBOARD.md` reports only **Supported Pass Rate** (`passed / (passed + failed)`). Table below adds the true **Total Pass Rate** (`passed / total_pairs`), which Phase F01 promotes into the generated scoreboard.

| Suite | Total Pairs | Passed | Failed | Unsupported | Total Pass Rate | Supported Pass Rate | Dominant Blocker |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :--- |
| `rtest1.mac` | 208 | 19 | 1 | 188 | **9.1%** | 95.0% | Language runtime (`orderlessp`, `symbolp`, `string`, `ev`, `sort`, `block`) |
| `rtest_trig.mac` | 187 | 96 | 23 | 68 | **51.3%** | 80.7% | `halfangles` complex sign factors, `atan2`, reciprocal trig/hyp (`csch`, `acoth`, `acsch`) |
| `rtest_integrate.mac` | 887 | 230 | 211 | 446 | **25.9%** | 52.2% | `sin.lisp`/`irinte.lisp`/`risch_de.rs` gaps, `expand`/`diffcheck`/`multthru`, `sqrt(z^2)` |
| `rtest_limit.mac` | 289 | 36 | 6 | 247 | **12.5%** | 85.7% | `tlimit`, `gruntz`, nested MRV towers, `newcontext`/`killcontext`, branch-cut `log(-1±0i)` |
| `rtest_taylor.mac` | 242 | 48 | 15 | 179 | **19.8%** | 76.2% | Asymptotic `inf`/`minf`, Puiseux fractional powers, `taylorinfo`, `pade`, multivariate `taylor` |
| `rtest_carg.mac` | 55 | 45 | 0 | 10 | **81.8%** | 100.0% | `abs`/`signum` & parse forms |
| `rtest_sign.mac` | 656 | 301 | 171 | 184 | **45.9%** | 63.8% | Transcendental signs (`x^(1/4)`, `asin`, `acos`, `acosh`, `atanh`), `declare`, contexts, `map` |
| `rtest_laplace.mac` | 112 | 4 | 1 | 107 | **3.6%** | 80.0% | `MacSession` missing `laplace` dispatch (57 `fn:laplace`), `mycompare`, `specint` |
| `rtestode.mac` | 109 | 53 | 15 | 41 | **48.6%** | 77.9% | `ode2` method priority (`exact` vs `separable`), `intfactor`/`yp` vars, `atvalue`/`ic2`, `ratsimp` |
| `rtest_algsys.mac` | 75 | 10 | 0 | 65 | **13.3%** | 100.0% | Unhardened `alg.rs` R3 (`v=0` loop, `Poly::from_expr`-only, `ratsimp`-only residual filter) |
| **Total (10 suites)** | **2,820** | **842** | **443** | **1,535** | **29.9%** | **65.5%** | **54.4% of pairs fail as `Unsupported`** |

---

## 2. Forensic Gap Analysis (Code-Verified Synthesis)

Auditing the live workspace against `docs/recommendations/*` and `docs/instructions/*` confirms **six structural root causes** blocking 1:1 parity:

1. **Unapplied Phase P5 Remediation & Parser Defect (`F01`)**:
   - `sym-core/src/solve/alg.rs:429-748`: Still uses `Poly::from_expr`-only `poly_coeffs_in` (breaks on `sqrt`/`%i`), unpruned `sylvester_resultant` (`m + n > 6`, no node budget), `v = 0` recursion hazard, `ratsimp`-only residual verification (deletes valid radical/complex roots), and swallows `None` instead of propagating `?` (ADR-0012 violation). `quadratic_expr_roots` (`alg.rs:186-214`) does not simplify zero-discriminant double roots.
   - `sym-core/src/parser/maxima.rs:191`: Symbolic double factorial `n!!` desugars to `Expr::factorial(Expr::factorial(base))` (`(n!)!`), violating mathematics (`5!! = 15` vs `(5!)! = 120!`).
   - `tests/integration/golden_parity.rs:2266-2375`: Scoreboard lacks `Total Pass Rate` and `strict_symbolic` vs `numeric_probe` split; `MacSession` does not route `laplace` directly with session bindings and `assumptions`.
2. **Unapplied Phase P6 WebUI Studio Parity (`F01`)**:
   - `maxima-web/src/api.rs`: `Operation` still lacks `notation_latex` and `short_code`.
   - `maxima-web/src/service.rs:335, 2277, 3785`: Still exposes 56 `OPERATIONS` and 28 `functions_catalog()` entries; `subst`/`divide`/`quotient`/`remainder`/`sum`/`product` require raw Maxima call syntax rather than direct palette dispatch; `algsys` and `specfn` templates are absent.
   - `maxima-web/static/`: Stitch UI-1 (math notation tiles + pure math rail), UI-2 (coupled input/preview + 15-key symbol keypad + matrix builder + top-bar `fpprec`/`fast_math` pills), and UI-3 (compact cell actions + searchable KaTeX rules drawer) from `docs/recommendations/audit_UI_recommendations.md` and `docs/instructions/further_phase_instructions.md` remain unapplied.
3. **No First-Class Maxima Language Runtime (`F02`)**:
   - `tests/integration/golden_parity.rs:1011` hosts a test-only ad-hoc `MacSession`. Over 54% of tracked pairs (and the bulk of the remaining 90 `rtest*.mac` suites) fail because `sym-core` lacks `meval`, `:=` functions, `lambda`, `block([...], ...)`, `if/then/elseif/else`, `for/while/do`, lists/sets (`nset`), `map`/`apply`/`ev`, dynamic scoping, and `errcatch`.
   - `sym-core/src/parser/maxima.rs:949-1002`: `CasCommand` currently covers 52 top-level commands, not a general Maxima statement/expression AST.
4. **No Deterministic Canonical Simplifier / Total Order / Pattern Engine (`F03`)**:
   - `sym-core/src/rules/` holds 92 provenanced `egg` rules across 7 modules (`arithmetic`, `trigonometric`, `exponential`, `logarithmic`, `hyperbolic`, `rational`, `factorial`), but lacks Maxima's canonical n-ary simplifier (`simp.lisp`, 3,234 LOC), total term order `great`/`orderlessp` (breaking `rtest1.mac` and `rtest_great.mac`), nested radical denesting (`sqrtdenest.lisp`), numeric rounding/mod (`maxmin.lisp`/`nummod.lisp`), and pattern rules (`matcom.lisp`/`matrun.lisp`).
5. **Algorithmic Depth Gaps Across Core CAS Subsystems (`F04`–`F09`)**:
   - `assume/mod.rs` (1,319 LOC): Lacks named contexts (`newcontext`/`supcontext`/`killcontext`/`activate`), full `declare`/`featurep` matrix, and transcendental/radical sign propagation. `numth/` is absent (`numth.lisp`: 4,359 LOC).
   - `poly/` (2,574 LOC total): Strong baseline, but lacks recursive CRE (`rat3a`–`rat3e.lisp`), `ratvars`/`ratweight`/`ratsubst`, modular `ezgcd`/`spgcd`, full multivariate Hensel + `gfactor`, `algebraic: true`/`tellrat`, and subresultant PRS `resultant`.
   - `integrate/` (2,595 LOC total): `risch_de.rs` is a **38-line stub** (`f=0`/`g=0` only); `risch.rs` (219 LOC) is pattern u-substitution rather than the Risch tower; `irinte.rs` and contour `defint` (`residu.lisp`) are absent.
   - `limit/` (976 LOC) & `series.rs` (1,254 LOC): Missing `tlimit`, nested Gruntz towers, `BigRational` Puiseux + `log(x)` asymptotic expansions at `inf`/`minf`, multivariate `taylor`, `pade`, `powerseries`, and `sum/` (`simpsum`, Gosper `nusum`).
   - `specfn/` (1,469 LOC, 22 `SpecialFnKind` variants) & `transform/` (1,003 LOC): Missing incomplete lower/regularized/generalized Gamma, Beta incomplete, Fresnel, `expintegral_*`, Jacobi/elliptic integrals (`ellipt.lisp`: 4,400 LOC), `zeta`, `li[s]`, `lambert_w`, `hankel`/`struve`, `hgfred` (`hyp.lisp`: 3,406 LOC), `specint` (`hypgeo.lisp`: 3,504 LOC), and complex `f64`/`bfloat` evaluation.
   - `solve/` (2,609 LOC) & `matrix/` (918 LOC): Missing Groebner/F4 triangularization, Sturm `realroots`, Jenkins-Traub `allroots`, Brent `find_root`, `desolve` + `atvalue`, full `ode2` side-effect variables (`method`/`intfactor`/`yp`/`odeindex`), matrix decompositions (`lu_factor`, `cholesky`, `echelon`, `nullspace`, `eigenvectors`, `matrixexp`), and non-commutative dot algebra (`.`, `^^`, `mdot.lisp`).
6. **Display, Export, `share/` Packages & Full 100-Suite Harness (`F10`)**:
   - Missing 2D display (`displa.lisp`: 1,572 LOC), re-parseable `grind`, `fortran`, `texput`, `optimize` CLI/CAS hook, pure-Rust `share/` equivalents (`fourier_elim`, `simplex`, `solve_rec`, `distrib`/`stats`, `quadpack`, `odepack`, `fft`), interactive WebUI plotting endpoints, and 90 unwired `rtest*.mac` suites.

---

## 3. Architecture Evolution, Feature Matrix & Binding Invariants

### 3.1 Phase Dependency DAG & Target Engine Layering

```mermaid
flowchart TD
    F01["F01: Gate G5 Closure (alg.rs R3, n!!), Dual-Metric Harness & WebUI P6"] --> F02
    F02["F02: Maxima Language Runtime, Evaluator, Control Flow & nset (eval)"] --> F03
    F03["F03: Canonical N-Ary Simplifier (great/simp), Branch Cuts & Pattern Rules"] --> F04
    F04["F04: Named Assumption Contexts, Complex/Conjugate & Number Theory (numth)"] --> F05
    F05["F05: CRE, Algebraic Number Fields (tellrat), EZGCD & Subresultant PRS"] --> F06
    F06["F06: Full Transcendental Risch, Irrational Integrals & Contour Defint"] --> F07
    F07["F07: Full Gruntz/Tlimit, Puiseux/Asymptotic Series, Pade & Sums (sum)"] --> F08
    F08["F08: SpecFn, ExpIntegral, Elliptic, Hyp/Specint & Complete Laplace/ILT"] --> F09
    F09["F09: Groebner algsys, Num Roots, Full ODE/Desolve & Matrix/Dot Algebra"] --> F10
    F10["F10: Display/Export (tex/displa/grind/fortran), share/ & 100-Suite CI"]
```

**Execution Pipeline Inside `sym-core` (Post-F03 Hybrid Architecture):**

```mermaid
flowchart LR
    Src["Maxima / LaTeX Input"] --> Parse["parser/ (full AST + RecursionDepthGuard 256)"]
    Parse --> Eval["eval/ (Session, block, :=, nset, CancelToken)"]
    Eval --> Simp["simp/ (canonical great ordering, power/trig/denest, SimpFlags, Assumptions)"]
    Simp --> Proc["Procedural CAS: assume | complex | numth | poly/cre | integrate | limit | series | sum | specfn | transform | solve | matrix"]
    Simp --> Pat["pattern/ (matchdeclare, tellsimp/tellsimpafter, apply1/2/b1)"]
    Simp --> EGraph["rules/ (92+ provenanced egg rules for FLOP-optimal extraction)"]
    EGraph --> Out["cse/codegen (Rust) | display/ (tex, displa2d, grind, fortran)"]
    Proc --> Out
```

### 3.2 Deliberate Scope Evolution (`GLOSSARY.md` & `ADR-0015`)

- `GLOSSARY.md:171-173` previously defined **Core Mathematical Parity** as excluding Maxima's interpreter (`meval`). Achieving true 1:1 parity across Maxima's 100 `rtest*.mac` suites requires executing compound expressions, `block`, `:=`, `lambda`, loops, `errcatch`, `nset`, and `ev`.
- **Action (start of F02):** Draft `docs/adr/0015-pure-rust-maxima-eval-runtime.md` and update `GLOSSARY.md` to establish **Bounded Pure-Rust Evaluator Parity** — isolated behind Cargo feature `eval`, strictly pure Rust, dynamically scoped within a `Session` struct (zero global mutable state), with `RecursionDepthGuard = 256` and `CancelToken` polling on every call/loop iteration.

### 3.3 Cargo Feature Matrix & CI Lockstep (`.github/workflows/ci.yml`)

Current `sym-core/Cargo.toml` defines **19 features** mirrored verbatim in `.github/workflows/ci.yml:77-96`. New features MUST be added in lockstep to `sym-core/Cargo.toml`, `maxima-rs/Cargo.toml` (if forwarded), `full`, and `.github/workflows/ci.yml`:

| Phase | New Feature Flag(s) | Dependencies | Included in `full`? |
| :--- | :--- | :--- | :--- |
| F02 | `eval` | `parser`, `assume` (optional integration with all CAS features via `#[cfg(feature = "...")]`) | Yes |
| F03 | `pattern` | `parser`, `assume` (canonical `simp/` lives in core/poly/rules-aware layer) | Yes |
| F04 | `numth` | `num-bigint`, `num-rational`, `num-traits` (pure Rust, zero FFI) | Yes |
| F07 | `sum` | `poly`, `numth`, `specfn`, `limit` | Yes |
| F10 | `display` | core `Expr` only (plus optional `cse` for `optimize`) | Yes |
| F10 | `share` | `poly`, `solve`, `matrix`, `bfloat`, `complex` (sub-modules individually gated where heavy) | Yes (or opt-in feature bundle if compile time warrants — verify in F10) |

### 3.4 Non-Negotiable Invariants Across Every Phase (ADR-0001 to ADR-0014)

1. **Hybrid Boundary (ADR-0005/0006):** `egg` e-graphs handle equivalence-preserving algebraic/trig/log/hyperbolic simplification and FLOP extraction only. All procedural CAS routines (`simp`, `poly`, `integrate`, `limit`, `series`, `sum`, `solve`, `matrix`, `complex`, `specfn`, `transform`, `assume`, `numth`, `eval`) live outside the e-graph.
2. **Rule Provenance (ADR-0003/0005):** Every new `egg` rewrite rule carries a `RuleProvenance` struct and doc comment citing exact `References/maxima-5.50.0/src/*.lisp` file + function.
3. **Domain & Branch-Cut Soundness (ADR-0013):** Zero unconditional folding of `0/0`, `0^0`, `0^(-1)`, negative factorials, or principal-branch identities. Guard with `egg::Condition` and `SimpFlags`. Zero global mutable simplification flags.
4. **Tri-State Outcomes & Verification Honesty (ADR-0012):** Return `Solved(Expr)` / `ProvenNonElementary` / `Unsupported(String)`. Never hardcode `verified: Some(true)`. Never swallow `None` as `[]` or mask failures as `Unsupported` to inflate Supported Pass Rate.
5. **Pure Rust & Immutable Scoped Contexts (ADR-0009/0010/0011):** Zero C/FFI crates. Use `dashu-float`, `num-bigint`, `num-rational`. Thread `Option<&Assumptions>` and `&mut Session` explicitly; zero global mutable assumption DBs or locks.
6. **Cancellation, Stack & Resource Bounds (ADR-0008/0014):** Poll `crate::cancel::is_cancelled()` in every loop (Risch, `risch_de`, Groebner, `algsys`, `ezgcd`, Hensel, `defint`, Gruntz, Puiseux, Gosper, rootfinders, `eval`, `pattern`). Enforce `RecursionDepthGuard = 256` and explicit node/term/time budgets. `maxima-web` keeps `>= 8 MB` worker stacks and stateless `session_context` JSON (`<= 64 KB`).
7. **Offline-First WebUI & Zero Env Vars (ADR-0007/0014):** Zero CDN references, fonts, or external scripts; `rust-embed` assets; `scripts/verify_css_classes.py` reports `Missing count: 0`; strict `escapeHtml`/`.textContent`; configuration strictly via CLI (`clap`) + optional TOML (`maxima-web/src/config.rs`).
8. **Unary Minus & Feature Isolation:** `-x^2 == -(x^2)` preserved across every parser change. `--no-default-features` and every individual feature build remain green in CI.

---

## 4. Sequential 10-Phase Implementation Blueprint (`F01`–`F10`)

> **Rule:** Never advance to Phase `F{N+1}` until Phase `F{N}`'s Passing Gate (`G-F{N}`) exits `0`, `docs/audits/PARITY_SCOREBOARD.md` is regenerated, and both **Total Pass Rate** and **Supported Pass Rate** meet or exceed thresholds without regressions on prior gates.

---

### Phase F01 — Gate G5 Closure (P5.5), Dual-Metric Harness & WebUI Studio Parity (P6)

- **Phase Card:** [`docs/instructions/further_plan-01.md`](further_plan-01.md)  
- **Exact Line-Level Patch Guide:** [`docs/instructions/further_phase_instructions.md`](further_phase_instructions.md) (Phase P5.5 & P6.1–P6.5)  
- **Upstream References:** `src/algsys.lisp` (822 LOC), `src/result.lisp`, `src/asum.lisp` (`genfact`), `docs/UI/stitch_maxima_rs/`, `docs/UI/maxima_stitch_design_pack/01`–`04`  
- **Target Files:**
  - Core: `sym-core/src/solve/alg.rs`, `sym-core/src/parser/maxima.rs`, `sym-core/src/specfn/mod.rs`, `sym-core/src/specfn/gamma.rs`, `sym-core/src/diff.rs` (if `Genfact` arm needed), `sym-core/src/expr.rs` / `latex.rs` (display of `Genfact`)
  - Harness: `tests/integration/golden_parity.rs`, `docs/audits/PARITY_SCOREBOARD.md`
  - WebUI: `maxima-web/src/api.rs`, `maxima-web/src/service.rs`, `maxima-web/static/index.html`, `maxima-web/static/js/{palette,preview,notebook,main}.js`, `maxima-web/static/vendor/app.css`, `tests/integration/webui_e2e.rs`

#### Implementation Workstreams
1. **F01.1 — Harden `algsys` (`sym-core/src/solve/alg.rs`) [Task R3]:**
   - Simplify zero-discriminant double roots in `quadratic_expr_roots` (`alg.rs:186-214`).
   - Replace `clear_denom_num`..`algsys` (`alg.rs:429-748`) with:
     - Hard bounds: `MAX_ALGSYS_DEPTH = 12`, `MAX_ALGSYS_NODES = 256`, `MAX_ALGSYS_AST_NODES = 800`, plus `crate::cancel::is_cancelled()`.
     - Structural `poly_coeffs_in` supporting coefficients containing `sqrt(...)`, `%i`, and symbolic parameters (fixing B5).
     - `v = 0` self-recursion guard & product-factor splitting **before** expanding products (fixing B2, B6).
     - Quadratic-difference elimination fast path & zero-pruned Sylvester determinant (fixing B3).
     - Complex/radical residual verifier `expr_residual_is_zero` using exact simplification + multi-point numeric fallback over $\mathbb{C}$ (fixing B4).
     - Propagate `None` with `?` rather than swallowing into `Vec::new()` (ADR-0012).
2. **F01.2 — Fix Symbolic Double Factorial `!!` (`parser/maxima.rs:179-200`, `specfn/`):**
   - Add `SpecialFnKind::Genfact` (representing `genfact(n, k, s)` with Maxima semantics: `n!!` desugars to `genfact(n, n/2, 2)` when `n` is non-constant; constant non-negative integers continue folding via `double_factorial`).
   - Handle `Genfact` across `specfn/mod.rs` (`as_str`, `from_name`, `eval_f64`, `diff_special_fn`), `latex.rs`, and parser round-trip tests. Verify `5!! = 15` and `n!! != (n!)!`.
3. **F01.3 — Dual-Metric Golden Harness & `laplace` Wiring (`tests/integration/golden_parity.rs`):**
   - Add `Total Pass Rate` (`passed / total_pairs`) column and per-suite `strict_symbolic` vs `numeric_probe` match counters to `PARITY_SCOREBOARD.md`.
   - Wire `laplace` directly inside `MacSession::eval_statement` so session variable bindings and `assumptions` flow into `try_laplace` (eliminating the 57 `fn:laplace` parse fallbacks).
   - Regenerate `docs/audits/PARITY_SCOREBOARD.md`.
4. **F01.4 — WebUI Studio Parity (Phase P6: UI-1, UI-2, UI-3):**
   - **Backend (P6.1):** Add `notation_latex: &'static str` and `short_code: &'static str` to `Operation` (`maxima-web/src/api.rs`). Add `PARAM_SUM_PROD`, `PARAM_SUBST`, `PARAM_DIVIDE`. Expose `sum`, `product`, `subst`, `divide`, `algsys`, `gamma_incomplete`, `binomial`, and `specfn` in `OPERATIONS` and direct palette execution in `compute()` (`service.rs:2277`) with dynamic verification only. Expand `functions_catalog()` (`service.rs:3785`). Add contract tests in `tests/integration/webui_e2e.rs`.
   - **UI-1 (P6.2):** Pure math category rail (`∑`, `∫`, `=`, `[A]`, `ℒ`, `ℂ`, `∇`, `≷`, `rs`), zero emojis, `.math-btn` tiles with local KaTeX glyphs + `short_code` + `title`/`aria-label`.
   - **UI-2 (P6.3):** Side-by-side `exprInput` + `previewBox` composer card, 15-key math symbol/wrapper keypad (`xⁿ`, `√□`, `a/b`, `eˣ`, `ln`, `sin`, `cos`, `tan`, `n!`, `|z|`, `π`, `e`, `i`, `∞`, `−∞`), visual `2×2`/`3×3`/`m×n` Matrix Builder serializing to `matrix([...])`, and promoted top-bar `fpprec` & `Fast-Math` pills. Preserve all existing tested element IDs (`further_phase_instructions.md:37`).
   - **UI-3 (P6.4):** Compact notebook cell controls (`✎`, `↑ In`, `⧉`, `.md`, `.tex`, `×`) with `aria-label`/`title`; right-hand slide-over Rules Drawer with live search, `.lisp` filter pills (`by_file`), and KaTeX-rendered identities.

#### Gate `G-F01`
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` all exit `0`.
- `phase_p1_parity_gates`, `phase_p3_parity_gates`, `phase_p4_parity_gates`, `phase_p5_parity_gates` exit `0`.
- Thresholds: `rtest_algsys.mac` >= 70% supported & >= 20 passed; `rtest_laplace.mac` >= 70% supported & >= 30 passed; `rtest_limit.mac` >= 60% supported & >= 36 passed; `rtest_taylor.mac` >= 75% supported & >= 48 passed.
- `for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done` and `python3 scripts/verify_css_classes.py` (`Missing count: 0`).
- `PARITY_SCOREBOARD.md` regenerated with both **Total Pass Rate** and **Supported Pass Rate**.

---

### Phase F02 — Maxima Language Runtime, Evaluator, Control Flow & `nset` Collections

- **Phase Card:** [`docs/instructions/further_plan-02.md`](further_plan-02.md)  
- **New Cargo Feature:** `eval` (added to `sym-core/Cargo.toml`, `full`, and `.github/workflows/ci.yml`)  
- **ADR Update:** Create `docs/adr/0015-pure-rust-maxima-eval-runtime.md` & update `GLOSSARY.md:171-173`.  
- **Upstream References:** `src/mlisp.lisp` (2,427 LOC), `src/nparse.lisp` (1,680 LOC), `src/nset.lisp` (1,214 LOC), `src/comm.lisp` (1,104 LOC), `src/mstuff.lisp`, `src/suprv1.lisp`  
- **Target Files:**
  - New: `sym-core/src/eval/{mod.rs, value.rs, stmt.rs, env.rs, builtins.rs, nset.rs, control.rs, ev.rs}`
  - Updated: `sym-core/src/parser/maxima.rs` (general statement/expression grammar + operator table), `sym-core/src/lib.rs`, `sym-core/Cargo.toml`, `.github/workflows/ci.yml`
  - Refactored: `tests/integration/golden_parity.rs` (delegate `MacSession` to `sym_core::eval::Session`)

#### Implementation Workstreams
1. **F02.1 — Core `Value` & Dynamic Scoped `Session` (`eval/value.rs`, `eval/env.rs`):**
   - `Value` enum: `Expr(Expr)`, `List(Vec<Value>)`, `Set(BTreeSet<Value>)` (using deterministic structural total order fallback before F03 `great`), `Eq(Box<Value>, Box<Value>)`, `Bool(bool)`, `Str(String)`, `Symbol(String)`, `Lambda(Vec<String>, Stmt)`, `UserFn { params, varargs, body }`, `Struct(String, Vec<(String, Value)>)`, `Subscripted(String, Vec<Value>)`, `Done`, `Inf`/`Minf`/`Infinity`/`Ind`/`Und` (or mapped cleanly to `Expr` constants).
   - `Session` holds: variable bindings stack (Maxima dynamic scoping for `block([x, y: 1], ...)`, `local(...)`), user functions map, macro/struct defs (`defstruct`, `@`), option flags (`SimpFlags`, `fpprec`, `numer`, `float`, `halfangles`, `algebraic`, `simp`, `prederror`, `domain`, `realonly`, `listarith`, etc.), active `Assumptions` context handle (upgraded to multi-context in F04), output history (`%`, `%oN`, `labels`), `reset(...)`, and `kill(...)`.
   - Zero global mutable state; multiple `Session` instances run concurrently across threads.
2. **F02.2 — Full Statement & Expression Parser (`parser/maxima.rs`, `eval/stmt.rs`):**
   - Parse: `:=` functions (including variadic `[x]` rest args), `::=` macros, `lambda([x], body)`, `:` assignment, `::` indirect assignment, compound `(e1, e2, ...)`, `block([locals], s1, s2, ...)`, `if c then a elseif c2 then b else d`, `for i: a thru b step s do body`, `for i: a while c next e do body`, `for x in list do body`, `while c do body`, `unless c do body`, `return(val)`, `go(tag)` / label tags inside `block`, quoting `'expr` (noun/quote) and `''expr` (parse-time/eval-time double quote), `and`/`or`/`not`, `=`/`#`/`<`/`<=`/`>`/`>=`, `is(...)`, string literals `"..."` with escapes, list literals `[...]`, set literals `{...}`, subscripted indexing/assignment `a[i]` and hash-arrays `h[k]: v`, `/* nested */` block comments, line continuation tokens (`cr`, `crnl`, `nl`).
   - Enforce `RecursionDepthGuard = 256` and preserve `-x^2 == -(x^2)`.
3. **F02.3 — Control Flow, `errcatch` & `ev` (`eval/control.rs`, `eval/ev.rs`):**
   - Poll `crate::cancel::is_cancelled()` on every loop step, `map`/`apply` iteration, and function entry.
   - `errcatch(expr)` catches structured `EvalError` (never swallowing panics silently unless explicitly guarded) and returns `[val]` on success or `[]` on error (fixing `rtest1.mac` Pair #198!).
   - `ev(expr, flags/bindings...)`: `eval`, `noeval`, `nouns`, `numer`, `float`, `expand`, `ratsimp`, `factor`, `simp`, `infeval`, `x=val`, predicate flags, and list of local rules/equations.
   - `defstruct`, `new`, `@` field access (`rtestdefstruct.mac`), `infix`/`prefix`/`postfix`/`matchfix`/`nofix` user operator hook stubs (expanded in F03/F10).
4. **F02.4 — List, Structural & Predicate Builtins (`eval/builtins.rs`):**
   - Lists: `append`, `cons`, `endcons`, `first`..`tenth`, `last`, `rest`, `length`, `reverse`, `sort` (optional predicate), `unique`, `sublist`, `sublist_indices`, `member`, `delete`, `assoc`, `makelist`, `create_list`, `join`, `flatten`, `full_listify`, `push`, `pop`, `copy`.
   - Functional: `map`, `maplist`, `fullmap`, `apply`, `scanmap`, `subst`, `psubst`, `sublis`, `at`, `ev`.
   - Introspection & Predicates: `op`, `args`, `part`, `inpart`, `substpart`, `atom`, `symbolp`, `numberp`, `integerp`, `floatnump`, `bfloatp`, `ratnump`, `evenp`, `oddp`, `listp`, `setp`, `matrixp`, `mapatom`, `freeof`, `listofvars`, `string`, `concat`, `errormsg`, `is`, `equal`, `notequal`, `maybe`.
   - Wire `cas` ops (`diff`, `integrate`, `limit`, `taylor`, `solve`, `algsys`, `ode2`, `laplace`, `ilt`, `expand`, `factor`, `ratsimp`, `partfrac`, `radcan`, `trigexpand`, `trigreduce`, `trigsimp`, `demoivre`, `exponentialize`, `rectform`, `polarform`, `carg`, `cabs`, `conjugate`, `bfloat`, `float`, matrix ops) through a clean registry.
5. **F02.5 — Full `nset` Collections (`eval/nset.rs`):**
   - `setify`, `listify`, `union`, `intersection`, `intersect`, `setdifference`, `symmdifference`, `subset`, `subsetp`, `disjointp`, `elementp`, `adjoin`, `disjoin`, `cardinality`, `powerset`, `permutations`, `cartesian_product`, `extremal_subset`, `equiv_classes`, `partition_set`, `every`, `some`, `makeset`, `setequalp`, `integer_partitions`, `num_partitions`, `stirling1`, `stirling2`, `belln`, `kron_delta`, `charfun`.
6. **F02.6 — Refactor `golden_parity.rs`:**
   - Replace ad-hoc `MacSession` parsing/dispatch with `sym_core::eval::Session`. Preserve exact dual-metric reporting and add the F02 test suites.

#### New Upstream Suites & Gate `G-F02`
- **Add:** `rtest1a.mac`, `rtest2.mac`, `rtest_boolean.mac`, `rtest_everysome.mac`, `rtest_map.mac`, `rtest_mset.mac`, `rtestnset.mac`, `rtestdefstruct.mac`, `rtestlabels.mac`, `rtest_operators.mac`, `rtest_setvar.mac`, `rtestparser_continuations_cr.mac`, `rtestparser_continuations_crnl.mac`, `rtestparser_continuations_nl.mac`.
- **Thresholds (Total Pass Rate = `passed / total_pairs`):**
  - `rtest1.mac`: Total >= 65% (up from 9.1%), Supported >= 85%
  - `rtest_boolean.mac` >= 80%, `rtest_everysome.mac` >= 80%, `rtest_map.mac` >= 75%, `rtestnset.mac` >= 70%, `rtestdefstruct.mac` >= 70%, `rtestparser_continuations_*.mac` == 100%
  - Zero regressions on `G-F01`; `cargo build -p sym-core --no-default-features --features eval` & `cargo clippy --workspace --all-targets --all-features -- -D warnings` exit `0`.

---

### Phase F03 — Canonical N-Ary Simplifier, Ordering (`great`), Branch Cuts & Pattern Rules

- **Phase Card:** [`docs/instructions/further_plan-03.md`](further_plan-03.md)  
- **New Cargo Feature:** `pattern` (in `sym-core/Cargo.toml`, `full`, `.github/workflows/ci.yml`)  
- **Upstream References:** `src/simp.lisp` (3,234 LOC), `src/trigi.lisp` (1,038 LOC), `src/trigo.lisp`, `src/halfangle.lisp`, `src/logarc.lisp`, `src/trgred.lisp`, `src/sqrtdenest.lisp`, `src/maxmin.lisp`, `src/nummod.lisp`, `src/matcom.lisp`, `src/matrun.lisp`  
- **Target Files:**
  - New: `sym-core/src/simp/{mod.rs, great.rs, nary.rs, power.rs, trig.rs, denest.rs, nummod.rs}`, `sym-core/src/pattern/{mod.rs, matchdeclare.rs, rules.rs}`
  - Updated: `sym-core/src/rules/` (add provenanced `egg` rules with `RuleProvenance` only for sound identities), `sym-core/src/maxima_ops.rs`, `sym-core/src/specfn/mod.rs` (reciprocal trig/hyp if modeled in `SpecialFnKind` or `Expr`), `sym-core/src/eval/{builtins.rs, nset.rs}` (upgrade `Value` ordering to `great`)

#### Implementation Workstreams
1. **F03.1 — Canonical Total Order (`simp/great.rs`):**
   - Port `great(a, b)`, `alike1(a, b)`, `orderlessp`, `ordergreatp`, `orderless`/`ordergreat`/`unorder` (stored in `Session`, never globals).
   - Ensure strict weak ordering (antisymmetry, transitivity, irreflexivity) validated by proptests against random ASTs so `rtest_great.mac` and `rtest_great_slow.mac` finish cleanly with zero cycles/hangs.
   - Plug `great` into `eval/nset.rs` set canonicalization (`BTreeSet`) and `simpplus`/`simptimes` term ordering.
2. **F03.2 — Deterministic Canonical Simplifier (`simp/{mod, nary, power, denest}.rs`):**
   - N-ary flattening and coefficient collection for `+` and `*` with exact `BigRational` arithmetic and `great`-sorted term lists (`simpplus`, `simptimes`, `simpexpt`).
   - Flag-respecting rules (`SimpFlags`):
     - `radexpand` (`False`/`True`/`All`): `(a*b)^r`, `sqrt(x^2) -> abs(x)` (or `x`/`-x` under `Assumptions`, never unconditionally!).
     - `logexpand` (`False`/`True`/`All`/`Super`): `log(a*b)`, `log(a^b)`, `log(1/a)`.
     - `domain` (`Real`/`Complex`): `(-1)^(1/3)` real vs principal complex root; `sqrt(-x^2)`.
     - `m1pbranch`, `negdistrib`, `expop`/`expon`, `numer`, `simp: false`.
   - `abs(x)` and `signum(x)` simplification querying `Option<&Assumptions>` (`simpabs`, `simpsignum`).
   - Nested radical denesting (`sqrtdenest.lisp`, `rtest_sqdnst.mac`), including Landau/Borodin-Fagin-Hopcroft-Tompa nested square-root reduction.
   - Zero-singularity safety: preserve `0^0` error/indeterminate semantics, `log(0)` error under `errcatch`, `0^(-n)` division-by-zero error, and `inf`/`minf`/`infinity`/`ind`/`und` arithmetic.
3. **F03.3 — `maxmin`, `nummod` & `atan2` (`simp/nummod.rs`):**
   - Exact & symbolic `floor`, `ceiling`, `round`, `truncate`, `mod`, `quotient`, `charfun`, `min`, `max`, `compare` (querying `Option<&Assumptions>`).
   - Full 4-quadrant `atan2(y, x)` simplification under `Assumptions` (`rtest_atan2.mac`), including `atan2(sin(x), cos(x))` and `atan2(0, 0)` error semantics.
4. **F03.4 — Complete Trig & Hyperbolic Parity (`simp/trig.rs`):**
   - Support all 12 trig/hyperbolic functions (`sin`, `cos`, `tan`, `csc`, `sec`, `cot`, `sinh`, `cosh`, `tanh`, `csch`, `sech`, `coth`) and all 12 inverses (`asin`..`acoth`), fixing `rtest_trig.mac` mismatches.
   - Fix `halfangles: true` sign factors on complex arguments (`sin((2*%pi+%i*y2)/2)`, `cos((%pi+%i*y2)/2)`, `sinh((xneg+%i*x1)/2)` — `rtest_trig.mac` pairs #91–#118!).
   - Implement `%piargs`, `%iargs`, `trigsign`, `triginverses` (`False`/`True`/`All`), `trigexpand`, `trigreduce`, `trigsimp`, `trigrat`, `logarc`, `exponentialize`, `demoivre`, `halfangles`.
   - Complete inverse-trig derivatives (`rtest_diff_invtrig.mac`).
5. **F03.5 — Pattern Matching & User Rules (`pattern/`):**
   - Implement `matchdeclare(var, pred)`, `defmatch`, `defrule`, `tellsimp`, `tellsimpafter`, `let`/`letsimp`, `apply1`, `apply2`, `applyb1`, `remrule`, `disprule`, `rules`, `clear_rules`.
   - Support associative/commutative `+` and `*` matching, partition-based matching (`matcom.lisp`), cycle detection (`MAX_RULE_STEPS`), and `is_cancelled()` polling.
   - Keep `tellsimp`/`tellsimpafter` rules stored inside `Session` (never globals).

#### New Upstream Suites & Gate `G-F03`
- **Add:** `rtest_abs.mac`, `rtest_atan2.mac`, `rtest_log.mac`, `rtest_power.mac`, `rtest_sqrt.mac`, `rtest_sqdnst.mac`, `rtest_signum.mac`, `rtest_maxmin.mac`, `rtest_allnummod.mac`, `rtest_round.mac`, `rtest_diff_invtrig.mac`, `rtest_rules.mac`, `rtest_great.mac`, `rtest_great_slow.mac`.
- **Thresholds (Total Pass Rate):**
  - `rtest_trig.mac` >= 85% (up from 51.3%)
  - `rtest_abs.mac` >= 75%, `rtest_atan2.mac` >= 80%, `rtest_sqrt.mac` >= 70%, `rtest_sqdnst.mac` >= 85%, `rtest_rules.mac` >= 65%, `rtest_great.mac` >= 90%, `rtest_diff_invtrig.mac` >= 85%, `rtest_round.mac` >= 80%.
  - Zero regressions on `G-F01`–`G-F02`; `all_rule_provenances` passes; `great` proptest (strict weak order) passes; `--no-default-features --features pattern` compiles.

---

### Phase F04 — Deductive Assumptions Contexts, Complex Split & Number Theory

- **Phase Card:** [`docs/instructions/further_plan-04.md`](further_plan-04.md)  
- **New Cargo Feature:** `numth` (in `sym-core/Cargo.toml`, `full`, `.github/workflows/ci.yml`)  
- **Upstream References:** `src/compar.lisp` (2,930 LOC), `src/db.lisp`, `src/rpart.lisp`, `src/conjugate.lisp`, `src/ifactor.lisp`, `src/numth.lisp` (4,359 LOC)  
- **Target Files:**
  - Refactored: `sym-core/src/assume/{mod.rs, context.rs, db.rs, sign.rs, declare.rs}` (from `assume/mod.rs` 1,319 LOC)
  - Updated: `sym-core/src/complex/mod.rs` (997 LOC), `sym-core/src/eval/env.rs` (wire context tree)
  - New: `sym-core/src/numth/{mod.rs, ifactor.rs, modular.rs, cf.rs, sequences.rs}`

#### Implementation Workstreams
1. **F04.1 — Immutable Layered Context Tree (`assume/context.rs`, `assume/db.rs`):**
   - Context tree rooted at `global` -> `initial` -> user contexts (`newcontext`, `supcontext`, `killcontext`, `activate`, `deactivate`, `contexts`, `facts`, `activecontexts`, `assuming([facts], body)`).
   - Stored explicitly in `Session` / `ContextStore` (zero global mutable state per ADR-0011).
   - Support `asksign`/`askinteger` non-interactive assumption resolution via `Session` callback/queue for `rtest_ask1.mac` (with safe default `Unsupported`/noun when interactive input unavailable).
   - Support `assume_pos`, `assume_pos_pred`, inconsistent-assumption detection (`inconsistent`).
2. **F04.2 — Complete `declare`/`remove`/`featurep` (`assume/declare.rs`):**
   - Properties: `real`, `imaginary`, `complex`, `integer`, `even`, `odd`, `rational`, `irrational`, `noninteger`, `constant`, `scalar`, `nonscalar`, `increasing`, `decreasing`, `evenfun`, `oddfun`, `posfun`, `linear`, `additive`, `multiplicative`, `outative`, `commutative`, `symmetric`, `antisymmetric`, `lassociative`, `rassociative`, `nary`, `idempotent`, `alphabetic`, `mainvar`, `bindtest`, `noun`, `evfun`, `evflag`, `integervalued`.
   - Implement `properties(x)`, `featurep(e, p)`, `scalarp`/`nonscalarp` (`rtest_scalarp.mac`), `constantp`, `index_properties` (`rtest_index_properties.mac`).
3. **F04.3 — Deductive Sign & Equality Engine (`assume/sign.rs`):**
   - Fix `rtest_sign.mac` failures: rational even/odd powers (`x^(1/4) -> pz`, `x^(1/4)+1 -> pos`, `-(x^(1/4)+1) -> neg`), inverse trig/hyp (`asin`, `acos`, `atan`, `asinh`, `acosh`, `atanh`), `abs`/`signum`, products/sums with interval arithmetic, and radical zero-testing (`sqrt(2)/2 - 1/sqrt(2) -> zero`).
   - Implement Fourier-Motzkin / Bellman-Ford difference-constraint closure for linear inequalities (`a < b`, `b <= c`, `a + b > 0`).
   - Full `sign`, `csign`, `compare`, `equal`, `notequal` (`rtest_equal.mac`) combining canonical `simp`, `ratsimp`/`radcan`, and interval bounds.
4. **F04.4 — Complete `rpart` & `conjugate` (`complex/mod.rs`):**
   - Port `conjugate.lisp` respecting `declare(z, real|imaginary|complex)`, branch-cut guards (`conjugate(log(z))` invalid on negative real axis unless known off cut, `conjugate(sqrt(z))`, `conjugate(asin(z))`, `conjugate(z^w)`, `conjugate(gamma(z))`, matrix/list mapping).
   - Harden `rectform`, `polarform`, `realpart`, `imagpart`, `cabs`, `carg` using `assume/sign.rs` + `atan2` (`rtest_carg.mac` >= 95%).
5. **F04.5 — Pure-Rust Number Theory (`sym-core/src/numth/`):**
   - Primality & factoring (`ifactor.rs`): Deterministic Miller-Rabin (< $2^{64}$) + Baillie-PSW (Miller-Rabin + strong Lucas) for arbitrary `BigInt`; trial division + Pollard-Rho (Brent) + Pollard $p-1$ + Lenstra ECM fallback (`primep`, `next_prime`, `prev_prime`, `ifactors`, `ifactor`, `divisors`, `divsum`, `totient`, `moebius`, `primes`, `ifactors_min`, `igcdex`). Poll `is_cancelled()`.
   - Modular & quadratic (`modular.rs`): `power_mod`, `inv_mod`, `chinese`, `jacobi`, `zn_order`, `zn_primroot`, `zn_primroot_p`, `zn_log`, `zn_nth_root`, `zn_characteristic_factors`, `zn_carmichael_lambda`, `gf_*` basics.
   - Continued fractions & sequences (`cf.rs`, `sequences.rs`): `cf`, `cfdisrep`, `cfexpand`, `cflength`, `fib`, `fibtophi`, `lucas`, `bern`, `bernpoly`, `euler`, `eulerpoly`, `stirling1`, `stirling2`, `zeta` (even integers exact via Bernoulli).

#### New Upstream Suites & Gate `G-F04`
- **Add:** `rtest_equal.mac`, `rtestconjugate.mac`, `rtest_scalarp.mac`, `rtestifactor.mac`, `rtest_numth.mac`, `rtest_ask1.mac`, `rtest_index_properties.mac`.
- **Thresholds (Total Pass Rate):**
  - `rtest_carg.mac` >= 95%, `rtest_sign.mac` >= 75% (up from 45.9%), `rtest_equal.mac` >= 75%, `rtestconjugate.mac` >= 75%, `rtestifactor.mac` >= 85%, `rtest_numth.mac` >= 75%, `rtest_scalarp.mac` >= 80%.
  - Zero regressions on `G-F01`–`G-F03`; zero global mutable assumption state; `--no-default-features --features numth` builds cleanly.

---

### Phase F05 — Canonical Rational Expressions (CRE), Algebraic Number Fields & Multivariate Factoring

- **Phase Card:** [`docs/instructions/further_plan-05.md`](further_plan-05.md)  
- **Upstream References:** `src/rat3a.lisp` (910 LOC), `src/rat3b.lisp`, `src/rat3c.lisp`, `src/rat3d.lisp`, `src/rat3e.lisp`, `src/ratout.lisp`, `src/ezgcd.lisp`, `src/spgcd.lisp`, `src/factor.lisp` (1,262 LOC), `src/algfac.lisp`, `src/nalgfa.lisp`, `src/result.lisp`, `src/polynomialp.lisp`  
- **Target Files:**
  - New: `sym-core/src/poly/{cre.rs, algebraic.rs, ezgcd.rs, resultant.rs, hensels.rs}`
  - Updated: `sym-core/src/poly/{mod.rs, gcd.rs, factor.rs, partfrac.rs, rat.rs}`, `sym-core/src/maxima_ops.rs`

#### Implementation Workstreams
1. **F05.1 — Recursive CRE Engine (`poly/cre.rs`):**
   - Recursive sparse representation `CrePoly` parameterized by ordered kernel list (`varlist` / `ratvars`) with exact `BigInt` / `BigRational` coefficients + optional algebraic modulus tower + optional truncation weights (`ratweight`, `ratwtlvl`).
   - Operations: `rat(e, v1, ...)`, `ratdisrep`, `ratnumer`, `ratdenom`, `ratcoef`, `bothcoef`, `hipow`, `lopow`, `coeff`, `content`, `ratp`, `fullratsimp`, `ratsubst`, `xthru`, `sratsimp`, `ratexpand`, `ratdiff`, `combine`, `multthru`, `gfactor`, `sqfr`, `divide`, `quotient`, `remainder`, `poly_divide`.
   - Respect `keepfloat`, `ratfac`, `ratmx`, `modulus` (finite field $\mathbb{Z}_p$ arithmetic when `modulus` is prime!).
2. **F05.2 — Modular Multivariate GCD (`poly/ezgcd.rs`):**
   - Brown's dense modular GCD (univariate & low-variable), Extended Zassenhaus GCD (`ezgcd`), and Zippel sparse interpolation (`spgcd`) with Chinese Remainder reconstruction and trial-division verification.
   - Automatic fallback to subresultant PRS when prime choices collide or coefficient swell is tiny; poll `is_cancelled()`.
3. **F05.3 — Full Multivariate Factoring & `gfactor` (`poly/factor.rs`, `poly/hensels.rs`):**
   - Univariate $\mathbb{Z}[x]$: Yun square-free -> Cantor-Zassenhaus mod $p$ -> quadratic/linear Hensel lifting -> recombination (with LLL/van Hoeij speedup optional for high degree).
   - Multivariate $\mathbb{Z}[x_1,\dots,x_n]$: Wang's EEZ / multivariate Hensel lifting with leading-coefficient pre-distribution.
   - Gaussian integers $\mathbb{Z}[i]$ (`gfactor`), finite fields $\mathbb{Z}_p[x]$ (`factor(p, modulus)`), and `sqfr`.
4. **F05.4 — Algebraic Number Fields (`poly/algebraic.rs`):**
   - `tellrat(p)` / `untellrat(p)` / `tellrat()` stored explicitly in `Session` / `AlgebraicTower` (zero global state).
   - `algebraic: true`: automatic radical & `%i` denominator rationalization via minimal polynomial extended Euclidean inverse over $\mathbb{Q}(\alpha_1, \dots, \alpha_k)$.
   - `gcd`/`ratsimp`/`factor` over algebraic extensions (`algfac.lisp`, `nalgfa.lisp`: `splitfield`, `algtrace`, `algnorm`, `bdiscr`).
5. **F05.5 — Subresultant PRS & Polynomial Predicates (`poly/resultant.rs`):**
   - Collins/Brown subresultant PRS `resultant(p, q, x)` (plus modular/Sylvester verification fallback), `bezout`, `discriminant`, `poly_discriminant`, `subresultants`.
   - Full `polynomialp(e, vars, coeffp, expp)` (`rtest_polynomialp.mac`).

#### New Upstream Suites & Gate `G-F05`
- **Add:** `rtest_gcd.mac`, `rtest_algebraic.mac`, `rtest_polynomialp.mac`, `rtest3.mac`, `rtest4.mac`, `rtest5.mac`.
- **Thresholds (Total Pass Rate):**
  - `rtest_gcd.mac` >= 90%, `rtest_algebraic.mac` >= 80%, `rtest_polynomialp.mac` >= 85%, `rtest3.mac` >= 65%, `rtest4.mac` >= 65%, `rtest5.mac` >= 65%.
  - Zero regressions on `poly_expand`, `poly_rat`, and `G-F01`–`G-F04`; property test `factor(p)` multiplies back to `p` and `gcd` divides both inputs cleanly; all loops poll `is_cancelled()`.

---

### Phase F06 — Full Transcendental Risch, Irrational Integrals & Contour Definite Integration

- **Phase Card:** [`docs/instructions/further_plan-06.md`](further_plan-06.md)  
- **Upstream References:** `src/risch.lisp` (1,360 LOC), `src/sin.lisp` (3,092 LOC), `src/sinint.lisp`, `src/irinte.lisp` (1,660 LOC), `src/defint.lisp` (3,787 LOC), `src/residu.lisp`  
- **Target Files:**
  - Updated: `sym-core/src/integrate/{mod.rs, sin.rs, hermite.rs, lrt.rs, risch.rs, risch_de.rs, ibp.rs, defint.rs}`
  - New: `sym-core/src/integrate/{irinte.rs, contour.rs}`

#### Implementation Workstreams
1. **F06.1 — Full Rothstein-Trager / Lazard-Rioboo-Trager (`integrate/lrt.rs`, `hermite.rs`):**
   - Use Phase F05 subresultant PRS `resultant(A - t*D', D, x)` and `gcd` over irreducible factors of arbitrary degree (quadratic/cubic/quartic explicit radical roots + `RootSum` / `log` representation for irreducible degree >= 5).
   - Ensure full Hermite reduction handles repeated irreducible factors of arbitrary multiplicity without full factoring.
2. **F06.2 — Full Risch Differential Equation & Transcendental Tower (`integrate/risch_de.rs`, `risch.rs`):**
   - Replace the 38-line `risch_de.rs` stub with Bronstein's complete Risch DE solver for $y' + f y = g$:
     - Normal/special denominator bounds (`den(y)`).
     - Weak normalization & polynomial degree bound estimation.
     - SPDE / parametric linear system solving (`solve/alg.rs`) for polynomial solutions.
     - Parametric Risch DE (`risch_de` with `c_i` constants) for logarithmic extension steps.
   - Differential field tower builder in `risch.rs`: primitive (logarithmic $\theta' = u'/u$) and hyperexponential ($\theta' = u' \theta$) extensions, structure theorem checks for algebraic independence of $\log$/$\exp$ generators, Laurent/polynomial decomposition, recursive Hermite + Risch DE dispatch.
   - Emit formal `IntegrationResult::ProvenNonElementary` **only** when the Risch decision procedure proves non-existence (e.g. $\int e^{x^2}\,dx$, $\int e^x/x\,dx$, $\int 1/\ln(x)\,dx$, $\int \sin(x)/x\,dx$ in elementary field); otherwise return `Unsupported(reason)` or special-function form (`erf`, `gamma_incomplete`, `expintegral_*`) when matched.
3. **F06.3 — Complete `sin.lisp` Heuristics & `irinte.lisp` (`integrate/sin.rs`, `irinte.rs`):**
   - Complete `sin.lisp` stages: `intform`, `monstertrig` (trig/hyp products, linear arg combinations, Weierstrass $t = \tan(x/2)$), `ratroot`, `chebyf` (Chebyshev binomial differentials $x^m(a+bx^n)^p$ — all 3 integrability conditions), `superexpt` ($a^{b z^r + d} z^v \to$ `gamma_incomplete`), `elem`, `exp`-$x^n$ rational forms (resolving `rtest_integrate.mac` pairs #103–#123!).
   - Implement `irinte.rs`: $\int R(x, \sqrt{a x^2 + b x + c})\,dx$ via Euler substitutions / trig-hyp completion of square / Chebyshev reduction, respecting `Option<&Assumptions>` for `sqrt(z^2) -> z | -z | abs(z)`.
   - Wire `diffcheck` helper (and `risch(expr, var)` top-level call in `eval/builtins.rs` clearing 11 `fn:risch` skips).
4. **F06.4 — Contour, Residue & Discontinuity Definite Integration (`integrate/defint.rs`, `contour.rs`):**
   - Antiderivative discontinuity detector: scan for internal poles & `atan`/`log`/`floor`/`abs` branch-cut jumps along $[a, b]$ before applying FTC.
   - Contour engines (`residu.lisp`, `defint.lisp`):
     - $(-\infty, \infty)$: rational & `exp(i*k*x)*R(x)` upper half-plane residue closure (Jordan's lemma).
     - $[0, \infty)$: keyhole contour for $x^\alpha R(x)$ and $\log(x) R(x)$, plus even-symmetry halving.
     - $[0, 2\pi]$: unit circle $z = e^{i\theta}$ for $R(\sin\theta, \cos\theta)$.
   - Classic improper tables: Gaussian, Gamma/Beta ($\int_0^\infty x^{m} e^{-a x^n}\,dx$, $\int_0^1 x^{p-1}(1-x)^{q-1}\,dx$), Dirichlet/Fourier ($\int_0^\infty \sin(ax)/x\,dx$, $\int_0^\infty \cos(ax)/(x^2+b^2)\,dx$).
   - Cauchy principal value (`intanalysis`, `principal` option), `assume`-driven convergence checks (returning `Divergent` / error or conditional result honestly).
   - Dynamic numerical quadrature cross-check for `verified: Some(true)` (ADR-0012).

#### New Upstream Suites & Gate `G-F06`
- **Add:** `rtestint.mac`, `rtest_integrate_special.mac`.
- **Thresholds (Total Pass Rate):**
  - `rtest_integrate.mac` >= 70% (up from 25.9%), Supported >= 85%
  - `rtestint.mac` >= 65%
  - `rtest_integrate_special.mac` >= 55%
  - **Soundness:** 100% of passing indefinite integrals verify `diff(F, x) - f == 0` (exact or multi-point complex oracle); zero regressions on `integrate_elementary`, `integrate_risch`, `integrate_defint`, `proptest/integrate_correctness`, and `G-F01`–`G-F05`.

---

### Phase F07 — Full Gruntz/Tlimit Limits, Multivariate Puiseux Series, Padé & Symbolic Sums

- **Phase Card:** [`docs/instructions/further_plan-07.md`](further_plan-07.md)  
- **New Cargo Feature:** `sum` (in `sym-core/Cargo.toml`, `full`, `.github/workflows/ci.yml`)  
- **Upstream References:** `src/limit.lisp` (4,275 LOC), `src/tlimit.lisp`, `src/hayat.lisp` (3,110 LOC), `src/pade.lisp`, `src/series.lisp` (971 LOC), `src/asum.lisp` (959 LOC), `src/combin.lisp` (1,486 LOC), `src/sumcon.lisp`  
- **Target Files:**
  - Updated: `sym-core/src/limit/{mod.rs, mrv.rs, zero.rs}`, `sym-core/src/series.rs` (migrate into `sym-core/src/series/` directory)
  - New: `sym-core/src/limit/tlimit.rs`, `sym-core/src/series/{mod.rs, puiseux.rs, pade.rs, powerseries.rs}`, `sym-core/src/sum/{mod.rs, simpsum.rs, gosper.rs, transform.rs}`

#### Implementation Workstreams
1. **F07.1 — Full Gruntz MRV & `tlimit` Engine (`limit/`):**
   - `limit/tlimit.rs`: Taylor/Puiseux-backed limit driver delegating to `series/puiseux.rs` with adaptive truncation order growth (bounded by `MAX_LIMIT_ORDER` and `is_cancelled()`).
   - Full recursive `gruntz1` in `limit/mrv.rs`: nested `exp`/`log`/power/trig/hyperbolic towers, `rewrite` against most rapidly varying $\omega \to 0^+$, `sign` via recursive limit call + `Option<&Assumptions>`, `zeroa`/`zerob` infinitesimal arithmetic.
   - `limit/mod.rs`: `limsubst`, L'Hôpital (`lhospital`) with oscillation guard (`oscip`), directional `plus`/`minus`, branch-cut aware `log(-1 ± %i*0)`, `atan`, `atan2`, `abs`, `signum`, `floor`/`ceiling`, special functions (`gamma`, `gamma_incomplete`, `erf`, `erfc`, `bessel_*`).
   - Exact indeterminate/infinite algebra: `inf`, `minf`, `infinity`, `ind`, `und`, `zeroa`, `zerob` (fixing `rtest_limit.mac` pairs #106, #107, #183, #225!).
2. **F07.2 — Puiseux, Asymptotic & Multivariate Series (`series/`):**
   - Upgrade series exponents from `i64` to `BigRational` (`series/puiseux.rs`) to support true fractional powers ($\sqrt{x}$, $x^{1/3}$, etc.) and logarithmic monomials $\ln(x)^k$ for asymptotic expansions at `inf`/`minf` via $x \mapsto 1/t, t \to 0^+$ (fixing `rtest_taylor.mac` pairs #20, #26, #28, #64, #65, #117–#133!).
   - Keep `taylor` / `ratdisrep(tp)` round-trip algebraic semantics (note `tp^2` truncation order retention in pairs #26/#28!).
   - Multivariate `taylor(f, [x, x0, nx], [y, y0, ny], ...)` with nested series composition, `taylorinfo`, `taylorp`, `trunc`, `taytorat`, `taylordepth`.
   - `series/pade.rs`: Padé rational approximants `pade(taylor_series, num_deg, den_deg)` via linear solve / continued fraction.
   - `series/powerseries.rs`: closed-form symbolic `powerseries(expr, x, x0)` emitting `sum(...)` (rational partial fractions, geometric/log/atan/exp/sin/cos/binomial series, `niceindices`).
3. **F07.3 — Symbolic Summation & Products (`sym-core/src/sum/`):**
   - `simpsum.rs`: `simpsum: true` handling polynomial Faulhaber sums (using `numth::bern` from F04), geometric sums (finite & infinite with convergence sign check), rational telescoping, partial-fraction harmonic/digamma (`psi`) sums, and binomial identities.
   - `gosper.rs`: Gosper's algorithm (`nusum`) for hypergeometric indefinite sums $a_k$ where $a_{k+1}/a_k \in \mathbb{Q}(k)$, returning closed form or proving no hypergeometric antiderivative.
   - `transform.rs`: `sumcontract`, `intosum`, `niceindices`, `unsum`, `simpproduct`, `product`, `genfact`, `minfactorial`, `factcomb`, `makefact`, `makegamma`.

#### New Upstream Suites & Gate `G-F07`
- **Add:** `rtest_limit_extra.mac`, `rtest_limit_gruntz.mac`, `rtest_limit_wester.mac`, `rtest_powerseries.mac`, `rtestsum.mac`.
- **Thresholds (Total Pass Rate):**
  - `rtest_limit.mac` >= 75% (up from 12.5%), `rtest_limit_gruntz.mac` >= 75%, `rtest_limit_wester.mac` >= 75%, `rtest_limit_extra.mac` >= 60%
  - `rtest_taylor.mac` >= 70% (up from 19.8%), `rtest_powerseries.mac` >= 65%, `rtestsum.mac` >= 60%.
  - Zero regressions on `G-F01`–`G-F06`; `--no-default-features --features sum` builds cleanly.

---

### Phase F08 — Special Functions, Elliptic, ExpIntegral, Hypergeometric & Laplace/ILT

- **Phase Card:** [`docs/instructions/further_plan-08.md`](further_plan-08.md)  
- **Upstream References:** `src/gamma.lisp` (3,570 LOC), `src/expintegral.lisp` (1,790 LOC), `src/ellipt.lisp` (4,400 LOC), `src/bessel.lisp` (2,121 LOC), `src/specfn.lisp` (1,296 LOC), `src/hyp.lisp` (3,406 LOC), `src/hypgeo.lisp` (3,504 LOC), `src/laplac.lisp`, `src/hstep.lisp`, `src/sinc.lisp`  
- **Target Files:**
  - Updated: `sym-core/src/specfn/{mod.rs, gamma.rs, bessel.rs, airy.rs, orthopoly.rs}`, `sym-core/src/transform/laplace.rs`, `sym-core/src/bfloat.rs`, `sym-core/src/diff.rs`
  - New: `sym-core/src/specfn/{expintegral.rs, ellipt.rs, zeta.rs, lambert.rs, hyp.rs, hypgeo.rs}`, `sym-core/src/complex/numeric.rs`

#### Implementation Workstreams
1. **F08.1 — Complex `f64` & `bfloat` Special-Function Numerical Core (`complex/numeric.rs`, `bfloat.rs`):**
   - Pure-Rust complex `f64` and arbitrary-precision `dashu-float` `bfloat` evaluators (target `< 1e-13` relative accuracy for `f64`, full `fpprec` digits for `bfloat`).
   - Support IEEE edge cases & signed infinity/NaN semantics (`rtest_float_inf.mac`).
2. **F08.2 — Gamma, Beta, Error, Fresnel, ExpIntegral, Zeta, Polylog, Lambert W & Distributions (`specfn/`):**
   - `gamma.rs`: `gamma_incomplete_lower`, `gamma_incomplete_regularized`, `gamma_incomplete_generalized`, `log_gamma`, `beta_incomplete`, `beta_incomplete_regularized`, `beta_incomplete_generalized`, `erf_generalized`, `erfi`, `inverse_erf`, `inverse_erfc`, `fresnel_s`, `fresnel_c`, `pochhammer`, `double_factorial`/`genfact`, reflection/duplication/recurrence flags (`gamma_expand`, `factlim`, `gammalim`).
   - `expintegral.rs`: `expintegral_e`, `expintegral_e1`, `expintegral_ei`, `expintegral_li`, `expintegral_si`, `expintegral_ci`, `expintegral_shi`, `expintegral_chi`, `expintegral_e_simplify`, `expintrep`, `expintexpand`.
   - `bessel.rs`: `hankel_1`, `hankel_2`, `struve_h`, `struve_l`, `besselexpand` half-integer reductions, Wronskians, derivatives, `scaled_bessel_i`.
   - `zeta.rs`: `zeta`, `hurwitz_zeta`, `li[s]` (polylogarithm `s = 2, 3, ...`), `psi[n]` (polygamma), Euler-Maclaurin numeric eval.
   - `lambert.rs`: `lambert_w`, `generalized_lambert_w` (branch $k \in \mathbb{Z}$), Halley's method numeric eval (`f64` & `bfloat`), derivative & identities (`w*e^w = x`, `lambert_w(-ln(2)/2) = -ln(2)`).
   - `hstep`, `sinc` (`rtest_hstep.mac`, `rtest_sinc.mac`), `bfpsi`/`bffac`.
3. **F08.3 — Elliptic Functions & Integrals (`specfn/ellipt.rs`):**
   - All 12 Jacobi elliptic functions (`jacobi_sn`, `cn`, `dn`, `ns`, `nc`, `nd`, `sc`, `cs`, `sd`, `ds`, `cd`, `dc`), all 12 inverses (`inverse_jacobi_*`), `jacobi_am`, `elliptic_kc`, `elliptic_ec`, `elliptic_f`, `elliptic_e`, `elliptic_pi`.
   - Symbolic identities, special values (`m=0`, `m=1`, `u=0`), exact derivatives, and AGM + Carlson symmetric forms ($R_F, R_D, R_J, R_C$) for `f64`/`bfloat` evaluation.
4. **F08.4 — Hypergeometric Reduction & `specint` (`specfn/hyp.rs`, `specfn/hypgeo.rs`):**
   - `hgfred([a...], [b...], z)` for ${}_0F_1$, ${}_1F_1$ (Kummer/Whittaker/Laguerre/erf/incomplete gamma), ${}_2F_1$ (elementary, log, inverse trig, Legendre/Chebyshev/Jacobi, complete elliptic, contiguous relations).
   - `hypergeometric([a...], [b...], z)` symbolic & series evaluation (`rtest_hg.mac`).
   - `specint(exp(-s*t) * f(t), t)` for `t^a`, `bessel_*`, `erf`, `erfc`, `gamma_incomplete`, `log(t)`, `sin`/`cos`/`sinh`/`cosh`, products, and orthogonal polynomials.
5. **F08.5 — Complete `laplace` & `ilt` (`transform/laplace.rs`):**
   - Delegate unhandled `laplace` integrands to `specint`.
   - Full `at('diff(y(t), t), t=0)` initial-value notation, `atvalue` table lookup from `Session`, convolution theorem, periodic/step/delay (`unit_step`, `hstep`, `delta`) transforms, `defint` fallback.
   - Complete `ilt` with arbitrary-degree denominator factoring (via F05), irreducible quadratic/cubic/quartic partial fractions, repeated poles, and `exp(-a*s)` shift inversion (`rtest_ilt.mac`).

#### New Upstream Suites & Gate `G-F08`
- **Add:** `rtest_gamma.mac`, `rtest_expintegral.mac`, `rtest_elliptic.mac`, `rtest_lambert_w.mac`, `rtest_zeta.mac`, `rtest_hstep.mac`, `rtest_sinc.mac`, `rtest_ilt.mac`, `rtesthyp.mac`, `rtest_hypgeo.mac`, `rtest_hg.mac`, `rtest_float_inf.mac`.
- **Thresholds (Total Pass Rate):**
  - `rtest_laplace.mac` >= 75%, `rtest_ilt.mac` >= 80%, `rtest_gamma.mac` >= 65%, `rtest_expintegral.mac` >= 65%, `rtest_elliptic.mac` >= 60%, `rtest_lambert_w.mac` >= 75%, `rtest_zeta.mac` >= 80%, `rtest_hstep.mac` >= 80%, `rtest_sinc.mac` >= 80%, `rtesthyp.mac` >= 55%, `rtest_hypgeo.mac` >= 55%, `rtest_hg.mac` >= 55%, `rtest_float_inf.mac` >= 75%.
  - Numerical accuracy `< 1e-12` on real/complex reference grids; zero regressions on `G-F01`–`G-F07`.

---

### Phase F09 — Groebner/Subresultant `algsys`, Numerical Roots, Full ODE/Desolve & Matrix/Dot Algebra

- **Phase Card:** [`docs/instructions/further_plan-09.md`](further_plan-09.md)  
- **Upstream References:** `src/algsys.lisp` (822 LOC), `src/solve.lisp` (857 LOC), `src/psolve.lisp`, `src/elim.lisp`, `src/cpoly.lisp` (1,960 LOC), `src/polyrz.lisp`, `src/intpol.lisp`, `share/diffequations/ode2.mac`, `src/desoln.lisp`, `src/matrix.lisp`, `src/mat.lisp`, `src/newdet.lisp`, `src/newinv.lisp`, `src/mdot.lisp`, `share/matrix/eigen.mac`  
- **Target Files:**
  - Updated: `sym-core/src/solve/{mod.rs, alg.rs, isolate.rs, ode.rs, ode_first.rs, ode_second.rs}`, `sym-core/src/matrix/{mod.rs, bareiss.rs}`, `sym-core/src/transform/bvp.rs`
  - New: `sym-core/src/solve/{grobner.rs, roots_num.rs, desolve.rs, to_poly.rs}`, `sym-core/src/matrix/{decomp.rs, eigen.rs, dot.rs}`

#### Implementation Workstreams
1. **F09.1 — Groebner-Backed `algsys`, `solve` & `linsolve` (`solve/{alg, grobner, to_poly}.rs`):**
   - Pure-Rust Buchberger / sugar-selection + Gebauer-Möller criteria Groebner basis (`lex`, `grevlex`) with strict term/degree/time budgets and `is_cancelled()` polling; triangularize zero-dimensional ideals and fall back to F05 subresultant PRS elimination.
   - Support `realonly`, `polyfactor`, `algexact`, `multiplicities` (stored in `Session`), `%r1, %r2, ...` free parameters for underdetermined `linsolve`/`algsys` (`rtest_tmlinsolve.mac`), `eliminate([eqs], [vars])`, `linsolve_by_lu`, `globalsolve`.
   - `to_poly.rs`: radical/abs/max/min/trig-rewrite elimination with automatic extraneous-root rejection against original equations.
2. **F09.2 — Exact & Numerical Rootfinding (`solve/roots_num.rs`):**
   - Sturm sequence real-root isolation (`realroots`, `nroots` from `polyrz.lisp`) returning exact rational intervals at precision `rootsepsilon` / `ratepsilon`.
   - Jenkins-Traub 3-stage complex/real polynomial rootfinder (`allroots`, `bfallroots` from `cpoly.lisp`, using `dashu-float` for `bfallroots`).
   - Brent's method bracketing rootfinder (`find_root`, `bf_find_root` from `intpol.lisp`).
   - `nfloat` high-precision evaluation (`rtest_nfloat.mac`).
3. **F09.3 — Complete `ode2`, `desolve` & `atvalue` (`solve/{ode, ode_first, ode_second, desolve}.rs`):**
   - Record exact Maxima side-effect variables in `Session`: `method`, `intfactor`, `yp`, `odeindex` (fixing `rtestode.mac` pairs #14, #16, #17, #48, #49, #51, #53!).
   - Match exact `ode2.mac` cascade order (`separable` vs `exact`, `cc2`, `varp`, `bessel`, `freeofy`, `freeofx`) plus Riccati, Clairaut, Lagrange, Abel, and generalized homogeneous 1st-order ODEs (`rtestode_zp.mac`).
   - Implement `atvalue(expr, [var=val], value)` in `Session` and `desolve([odes], [fns])` via Laplace + `linsolve` + `ilt`.
   - Support `ic1`, `ic2`, `bc2` on both explicit (`y = ...`) and implicit (`F(x, y) = %c`) ODE solutions.
4. **F09.4 — Matrix Decompositions, Eigenvalues & Non-Commutative `.` (`matrix/`):**
   - `decomp.rs`: `echelon`, `triangularize`, `rank`, `nullspace`, `columnspace`, `lu_factor`, `lu_backsub`, `cholesky`, `submatrix`, `addrow`, `addcol`, `genmatrix`, `minor`, `row`, `col`, `coefmatrix`, `augcoefmatrix`, `entermatrix`, `ident`, `diag_matrix`, `zeromatrix`, `ematrix`.
   - `eigen.rs`: `eigenvectors`, `uniteigenvectors`, `similaritytransform`, `gramschmidt`, `innerproduct`, `matrixexp`, `spectral_rep`.
   - `dot.rs`: non-commutative `.` (`MNCtimes`) and `^^` (`MNCexpt`) algebra (`mdot.lisp`) respecting `dotassoc`, `dotdistrib`, `dotexptsimp`, `dotident`, `dotscrules`, `dotsimps`, `dot0nscsimp`, `dot0simp`, `dot1simp`, `scalarp`/`nonscalarp` (`rtest_dot.mac`).

#### New Upstream Suites & Gate `G-F09`
- **Add:** `rtest_tmlinsolve.mac`, `rtestode_zp.mac`, `rtest_dot.mac`, `rtest8.mac`, `rtest_nfloat.mac`.
- **Thresholds (Total Pass Rate):**
  - `rtest_algsys.mac` >= 80%, `rtest_tmlinsolve.mac` >= 85%, `rtestode.mac` >= 85% (up from 48.6%), `rtestode_zp.mac` >= 75%, `rtest_dot.mac` >= 75%, `rtest8.mac` >= 70%, `rtest_nfloat.mac` >= 75%.
  - **Soundness:** 100% residual verification on all solved algebraic systems and ODEs (`ode2` + `desolve`); zero regressions on `G-F01`–`G-F08`.

---

### Phase F10 — Display/Export, High-Value `share/` Packages, WebUI Completion & 100-Suite CI Parity

- **Phase Card:** [`docs/instructions/further_plan-10.md`](further_plan-10.md)  
- **New Cargo Features:** `display` (and feature-gated `share` sub-modules) in `sym-core/Cargo.toml`, `full`, `.github/workflows/ci.yml`  
- **Upstream References:** `src/mactex.lisp` (1,082 LOC), `src/displa.lisp` (1,572 LOC), `src/grind.lisp`, `src/fortra.lisp`, `src/optim.lisp`, `src/testsuite.lisp`, `share/{fourier_elim, simplex, solve_rec, distrib, stats, fftpack5, odepack, to_poly_solve, linearalgebra}/`  
- **Target Files:**
  - New: `sym-core/src/display/{mod.rs, displa2d.rs, grind.rs, fortran.rs}`, `sym-core/src/share/{mod.rs, fourier_elim.rs, simplex.rs, solve_rec.rs, stats.rs, quadpack.rs, odepack.rs, fft.rs}`
  - Updated: `sym-core/src/latex.rs` (`tex(...)`, `texput` overrides), `sym-core/src/cse.rs` (`optimize(...)`), `maxima-web/src/service.rs` (expose post-F09 op catalog + offline SVG/Canvas `plot2d`/`plot3d` sampling endpoint), `tests/integration/golden_parity.rs` (wire all 100 `rtest*.mac` suites), `benches/` (Criterion benchmarks vs Maxima 5.50.0 SBCL if installed locally), `README.md`

#### Implementation Workstreams
1. **F10.1 — Display & Export Parity (`display/`, `latex.rs`, `cse.rs`):**
   - `tex(expr)` / `tex1(expr)` / `texput(op, str, fix)` matching `mactex.lisp` (`rtest_tex.mac`).
   - 2D ASCII & Unicode box/fraction/integral pretty-printer (`displa.lisp`, `rtest_unicode_display.mac`, `rtestmcond_display.mac`).
   - Canonical re-parseable `grind` (proptest round-trip with `parse_maxima`), `fortran` emitter (`fortra.lisp`), and `optimize(expr)` backed by `sym-core/src/cse.rs`.
2. **F10.2 — High-Value Pure-Rust `share/` Packages (`sym-core/src/share/`):**
   - `fourier_elim`: symbolic linear/rational inequality elimination (`fourier_elim`).
   - `simplex`: exact `BigRational` two-phase simplex (`minimize_lp`, `maximize_lp`).
   - `solve_rec`: linear recurrence solver via characteristic eq + Gosper/hypergeometric Petkovsek (`solve_rec`, `solve_rec_rat`).
   - `quadpack`: adaptive Gauss-Kronrod quadrature (`quad_qags`, `quad_qagi`, `quad_qagp`, `quad_qag`, `romberg`) in pure Rust.
   - `odepack`: RK4, adaptive Dormand-Prince RK45 (`rk`), and stiff BDF integrator (`dlsode` equivalent).
   - `distrib`/`stats`: core continuous/discrete PDFs, CDFs, quantiles, means, variances, descriptive stats.
   - `fft`: radix-2 Cooley-Tukey + Bluestein arbitrary-length FFT / inverse FFT / real FFT.
3. **F10.3 — Full 100-Suite Golden Harness & Regression Sweep:**
   - Register all 100 `References/maxima-5.50.0/tests/rtest*.mac` files in `golden_parity.rs` with per-suite wall-clock timeout (via `CancelToken`!), panic catching (`catch_unwind` reported as **failure**, never hidden!), and categorized reporting:
     - **Core Mathematical + Language + Display Suites** (primary certification metric)
     - **Host-Specific / External-Tool / Unscoped Suites** (explicitly labeled with justification: `rtest_translator.mac`, `rtest_plot.mac`, `rtest_plotoptions.mac`, `rtest_lapack.mac`, `rtestmt19937.mac`, `rtest_trace.mac` — still executed for 0-panic/0-hang certification!)
   - Add Criterion benchmarks (`benches/`) for factoring, Risch integration, limits, Taylor, Bareiss det, and ODEs.
   - Update `maxima-web/src/service.rs` and `static/` to expose post-F09 operations + pure JSON sampling data for offline Canvas/SVG `plot2d`/`plot3d` (zero external charting CDN).
   - Update `README.md` with verified post-F10 scoreboard numbers (ADR-0012).

#### Gate `G-F10` — Final Release Parity Certification
- `cargo fmt --all -- --check` exits `0`.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` exits `0`.
- `cargo build --workspace --no-default-features` and full per-feature CI matrix (all 24+ features including `eval`, `pattern`, `numth`, `sum`, `display`, `share`) exit `0`.
- `cargo test --workspace --all-features` and `cargo test -p sym-core --all-features --doc` exit `0`.
- `cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture` executes all **100** `rtest*.mac` suites with **0 panics and 0 timeouts**.
- Thresholds: `rtest_tex.mac` >= 85%, `rtest_unicode_display.mac` >= 75%; aggregate Core Math/Language/Display **Total Pass Rate >= 75%** and **Supported Pass Rate >= 90%**.
- `for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done` and `python3 scripts/verify_css_classes.py` (`Missing count: 0`).

---

## 5. Complete 100-Suite Upstream `rtest*.mac` Coverage Matrix

Every single one of the **100** `rtest*.mac` files present in `References/maxima-5.50.0/tests/` is accounted for below (zero omitted files):

| Phase | Category | Assigned Suites | Count |
| :--- | :--- | :--- | ---: |
| **F01** (existing baseline, hardened) | Core Baseline | `rtest1.mac`, `rtest_trig.mac`, `rtest_integrate.mac`, `rtest_limit.mac`, `rtest_taylor.mac`, `rtest_carg.mac`, `rtest_sign.mac`, `rtest_laplace.mac`, `rtestode.mac`, `rtest_algsys.mac` | 10 |
| **F02** | Language / Runtime / `nset` / Parser | `rtest1a.mac`, `rtest2.mac`, `rtest_boolean.mac`, `rtest_everysome.mac`, `rtest_map.mac`, `rtest_mset.mac`, `rtestnset.mac`, `rtestdefstruct.mac`, `rtestlabels.mac`, `rtest_operators.mac`, `rtest_setvar.mac`, `rtestparser_continuations_cr.mac`, `rtestparser_continuations_crnl.mac`, `rtestparser_continuations_nl.mac` | 14 |
| **F03** | Simplifier / `great` / Trig / Rules | `rtest_abs.mac`, `rtest_atan2.mac`, `rtest_log.mac`, `rtest_power.mac`, `rtest_sqrt.mac`, `rtest_sqdnst.mac`, `rtest_signum.mac`, `rtest_maxmin.mac`, `rtest_allnummod.mac`, `rtest_round.mac`, `rtest_diff_invtrig.mac`, `rtest_rules.mac`, `rtest_great.mac`, `rtest_great_slow.mac` | 14 |
| **F04** | Assumptions / Complex / Number Theory | `rtest_equal.mac`, `rtestconjugate.mac`, `rtest_scalarp.mac`, `rtestifactor.mac`, `rtest_numth.mac`, `rtest_ask1.mac`, `rtest_index_properties.mac` | 7 |
| **F05** | CRE / Algebraic / GCD / Factor | `rtest_gcd.mac`, `rtest_algebraic.mac`, `rtest_polynomialp.mac`, `rtest3.mac`, `rtest4.mac`, `rtest5.mac` | 6 |
| **F06** | Integration / Risch / Defint | `rtestint.mac`, `rtest_integrate_special.mac` | 2 |
| **F07** | Limits / Series / Sums | `rtest_limit_extra.mac`, `rtest_limit_gruntz.mac`, `rtest_limit_wester.mac`, `rtest_powerseries.mac`, `rtestsum.mac` | 5 |
| **F08** | Special Functions / Hyp / Laplace / ILT | `rtest_gamma.mac`, `rtest_expintegral.mac`, `rtest_elliptic.mac`, `rtest_lambert_w.mac`, `rtest_zeta.mac`, `rtest_hstep.mac`, `rtest_sinc.mac`, `rtest_ilt.mac`, `rtesthyp.mac`, `rtest_hypgeo.mac`, `rtest_hg.mac`, `rtest_float_inf.mac` | 12 |
| **F09** | Solvers / ODE / Matrix / Dot | `rtest_tmlinsolve.mac`, `rtestode_zp.mac`, `rtest_dot.mac`, `rtest8.mac`, `rtest_nfloat.mac` | 5 |
| **F10** | Display & Cross-Cutting Regression | `rtest_tex.mac`, `rtest_unicode_display.mac`, `rtestmcond_display.mac`, `rtest_extensions.mac`, `rtest_extra.mac`, `rtest6.mac`, `rtest6a.mac`, `rtest6b.mac`, `rtest7.mac`, `rtest9.mac`, `rtest9a.mac`, `rtest10.mac`, `rtest11.mac`, `rtest12.mac`, `rtest13.mac`, `rtest13s.mac`, `rtest14.mac`, `rtest15.mac`, `rtest16.mac` | 19 |
| **F10** | Non-Core / Host / External-Tool (0-panic tracked separately) | `rtest_translator.mac`, `rtest_plot.mac`, `rtest_plotoptions.mac`, `rtest_lapack.mac`, `rtestmt19937.mac`, `rtest_trace.mac` | 6 |
| **Total** | | **All `References/maxima-5.50.0/tests/rtest*.mac` files** | **100** |

*Post-F10 Stretch Track (`$share_testsuite_files` in `src/testsuite.lisp`):* Once `G-F10` certifies core parity, selectively wire `rtest_fourier_elim.mac`, `rtest_simplex.mac`, `rtest_solve_rec.mac`, `rtest_fft.mac`, `rtest_rfft.mac`, `rtest_distrib.mac`, `rtest_stats.mac`, `rtest_cholesky.mac`, `rtest_lu.mac`, `rtest_linalg.mac`, `rtest_matrixexp.mac`, `rtest_grobner.mac`, `rtest_raddenest.mac`, `rtest_orthopoly.mac`, `rtest_to_poly.mac`, `rtest_to_poly_solve.mac`, and `rtest_dlsode.mac`.

---

## 6. Cross-Phase Risks, Failure Modes & Mitigations

| Risk / Failure Mode | Affected Phases | Mitigation |
| :--- | :--- | :--- |
| **Supported Pass Rate Gaming** (marking hard cases `Unsupported` to boost %) | F01–F10 | Gate on **both** `Total Pass Rate = passed / total_pairs` and `Supported Pass Rate`; track `unsupported` delta in every PR/phase review. |
| **Combinatorial Hang / Blowup** (Sylvester, Groebner, `ezgcd`, Hensel, Gruntz, `eval` loops) | F01, F02, F05–F09 | Mandatory `crate::cancel::is_cancelled()` checks, explicit depth/node/degree/term budgets, per-suite harness timeouts using `CancelToken`. |
| **E-Graph Collapse / Branch-Cut Unsoundness** (`0/0`, `0^0`, `sqrt(z^2)->z`) | F01, F03, F06 | `egg::Condition` guards, `SimpFlags` gating, `Option<&Assumptions>` checks, and mandatory `diff(F, x) - f == 0` / ODE residual oracles. |
| **Stack Overflow on Deep ASTs or Recursion** | F01–F10 | Enforce `RecursionDepthGuard = 256` in parser, `eval`, `simp`, `diff`, `integrate`, `limit`, and keep `>= 8 MB` worker stacks in `maxima-web`. |
| **Global Mutable State Creep** (`assume`, `tellrat`, `ratvars`, `tellsimp`, `method`/`intfactor`) | F02–F09 | Store all mutable session state inside `Session` / explicit structs; reject `OnceLock`/`Mutex`/`static mut` globals in code review (ADR-0011/0013). |
| **Feature-Matrix / `--no-default-features` Breakage** | F02–F10 | Gate every cross-module call with `#[cfg(feature = "...")]` and update `.github/workflows/ci.yml` whenever adding a Cargo feature. |
| **Weak Equivalence Oracle (False Positives / Negatives)** | F01–F10 | Report `strict_symbolic` vs `numeric_probe` counts separately; ban ad-hoc constant-renaming hacks inside `exprs_equivalent`; verify ODEs by back-substitution and integrals by differentiation. |
| **WebUI XSS / CSS Drift / Broken Element IDs** | F01, F10 | Run `scripts/verify_css_classes.py` (`Missing count: 0`), `node --check` on every JS file, preserve all tested DOM IDs, forbid external CDNs and raw `innerHTML`. |
| **Compile-Time / Binary Size Growth** | F07–F10 | Keep `eval`, `pattern`, `numth`, `sum`, `display`, and `share` feature-gated so downstream users of `sym-core` (`sym_fn!`) stay lightweight. |

---

## 7. Scoreboard Evolution Targets & Verification Protocol

### 7.1 Target Total Pass Rate Trajectory (`passed / total_pairs`)

| Milestone | `rtest1` | `rtest_trig` | `rtest_integrate` | `rtest_limit` | `rtest_taylor` | `rtest_carg` | `rtest_sign` | `rtest_laplace` | `rtestode` | `rtest_algsys` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Current Baseline** | 9.1% | 51.3% | 25.9% | 12.5% | 19.8% | 81.8% | 45.9% | 3.6% | 48.6% | 13.3% |
| **After F01** (`G-F01`) | ≥ 9.1% | ≥ 51.3% | ≥ 25.9% | ≥ 12.5% | ≥ 19.8% | ≥ 81.8% | ≥ 45.9% | ≥ 26.8% | ≥ 48.6% | ≥ 26.7% |
| **After F02** (`G-F02`) | **≥ 65%** | ≥ 55% | ≥ 30% | ≥ 20% | ≥ 25% | ≥ 85% | ≥ 55% | ≥ 35% | ≥ 52% | ≥ 35% |
| **After F03** (`G-F03`) | ≥ 70% | **≥ 85%** | ≥ 35% | ≥ 25% | ≥ 30% | ≥ 88% | ≥ 62% | ≥ 40% | ≥ 55% | ≥ 40% |
| **After F04** (`G-F04`) | ≥ 75% | ≥ 85% | ≥ 40% | ≥ 35% | ≥ 35% | **≥ 95%** | **≥ 75%** | ≥ 45% | ≥ 58% | ≥ 45% |
| **After F05** (`G-F05`) | ≥ 78% | ≥ 85% | ≥ 45% | ≥ 40% | ≥ 40% | ≥ 95% | ≥ 75% | ≥ 50% | ≥ 62% | ≥ 55% |
| **After F06** (`G-F06`) | ≥ 78% | ≥ 85% | **≥ 70%** | ≥ 45% | ≥ 42% | ≥ 95% | ≥ 75% | ≥ 55% | ≥ 68% | ≥ 55% |
| **After F07** (`G-F07`) | ≥ 80% | ≥ 85% | ≥ 72% | **≥ 75%** | **≥ 70%** | ≥ 95% | ≥ 76% | ≥ 58% | ≥ 70% | ≥ 55% |
| **After F08** (`G-F08`) | ≥ 80% | ≥ 86% | ≥ 75% | ≥ 78% | ≥ 72% | ≥ 95% | ≥ 78% | **≥ 75%** | ≥ 72% | ≥ 58% |
| **After F09** (`G-F09`) | ≥ 82% | ≥ 86% | ≥ 78% | ≥ 80% | ≥ 74% | ≥ 95% | ≥ 80% | ≥ 78% | **≥ 85%** | **≥ 80%** |
| **After F10** (`G-F10`) | ≥ 85% | ≥ 88% | ≥ 80% | ≥ 82% | ≥ 78% | ≥ 95% | ≥ 82% | ≥ 80% | ≥ 88% | ≥ 82% |

*(Per-phase additional suite thresholds are specified in each phase's `Gate G-F0N` section above. Final `G-F10` aggregate certification covers all Core Math/Language/Display suites: **≥ 75% Total Pass Rate**, **≥ 90% Supported Pass Rate**, **0 panics**, **0 timeouts** across all 100 `rtest*.mac` files.)*

### 7.2 Standard Per-Phase Execution Loop

For every phase `F01`–`F10`:
1. **Baseline Run:** Run the phase's targeted test suites and `golden_upstream_mac_parity_scoreboard`.
2. **Cross-Reference Upstream:** Read exact Maxima 5.50.0 functions in `References/maxima-5.50.0/src/` (and `share/` / `tests/`) before designing each module.
3. **Implement Incrementally:** Keep functions cohesive, enforce `RecursionDepthGuard`, `is_cancelled()`, `SimpFlags`, `Option<&Assumptions>`, and `RuleProvenance`. Add unit tests + proptests alongside every module.
4. **Update CI Feature Matrix:** If a new Cargo feature was added, update `sym-core/Cargo.toml`, `maxima-rs/Cargo.toml` (if applicable), and `.github/workflows/ci.yml`.
5. **Gate & Scoreboard:** Run the full gate command list from `AGENTS.md §3`, regenerate `docs/audits/PARITY_SCOREBOARD.md`, verify both **Total Pass Rate** and **Supported Pass Rate** rose (zero regressions, zero skipped/weakened tests), and only then proceed to `F{N+1}` (updating `README.md` truthfully per ADR-0012).
