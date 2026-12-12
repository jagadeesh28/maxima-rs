# AGENTS.md — `maxima-rs` Autonomous Engineering Guide

`maxima-rs` is a pure-Rust symbolic mathematics, Computer Algebra System (CAS), and compile-time code optimization workspace targeting **1:1 Core Mathematical Parity with Maxima 5.50.0** (`References/maxima-5.50.0/src/`), paired with an offline-first Axum WebUI (`maxima-web`).

Read this file first before modifying any code. Every phase specification, architectural invariant, reference path, and verification gate below is binding.

## 1. Prime Directive & Mandatory Reading Order

Before starting any implementation task:

1. **Read the active phase spec** in `docs/recommendations/maxima_550_parity_instructions.md` (Phases P0–P6) and `docs/recommendations/audit_UI_recommendations.md` (UI-1 to UI-3).
2. **Check the live parity baseline** in `docs/audits/PARITY_SCOREBOARD.md` and verify current test status by running the golden parity harness (Section 3).
3. **Consult the governing ADRs** in `docs/adr/0001-*.md` through `docs/adr/0014-*.md` whenever touching e-graph rules, simplification flags, solver return types, cancellation, or the WebUI.
4. **Cross-reference upstream Maxima 5.50.0 Lisp sources** in `References/maxima-5.50.0/src/`, `References/maxima-5.50.0/share/`, and `References/maxima-5.50.0/tests/rtest*.mac` before writing symbolic algorithms or rewrite rules.
5. **Use canonical domain terminology** from `GLOSSARY.md` in code comments, docs, and API payloads.

## 2. Workspace Architecture & Crate Map

- **Toolchain**: Rust `edition = "2024"`, MSRV `rust-version = "1.88"`, workspace version `0.2.0`.
- **Workspace Members** (`Cargo.toml`):
  - `sym-core/` — Foundational symbolic engine (AST, e-graph saturation, CSE, codegen, parsers, procedural CAS). Default feature `full` enables 19 feature flags: `diff`, `egraph`, `cse`, `codegen`, `parser`, `pipeline`, `tensor`, `poly`, `integrate`, `series`, `limit`, `solve`, `cas`, `bfloat`, `matrix`, `complex`, `specfn`, `transform`, `assume`.
  - `sym-macros/` — Compile-time proc macros (`sym_fn!`, `sym_eval!`).
  - `maxima-rs/` — User-facing facade crate re-exporting `sym-core` + `sym-macros` via `maxima_rs::prelude::*`.
  - `maxima-web/` — Offline-first Axum 0.8 web server and notebook UI (`rust-embed` static assets in `maxima-web/static/`). Configured strictly via CLI flags (`clap`) and optional TOML config (`maxima-web/src/config.rs`); **zero system environment variables**.
  - `tests/` (package `maxima-tests`) — Integration tests (`tests/integration/*.rs`), property-based tests (`tests/proptest/*.rs`), and the upstream `.mac` golden parity runner (`tests/integration/golden_parity.rs`).

### Key `sym-core/src/` Modules

| Path | Responsibility | Key Types / Entrypoints |
| :--- | :--- | :--- |
| `expr.rs` | Core immutable AST & evaluator | `Expr` (`Var`, `Const`, `Pi`, `E`, `I`, `Bfloat`, `SpecialFn`, `Derivative`, `Integral`, `Sum`, `Matrix`, `Tensor`, ...) |
| `cancel.rs` | Cooperative thread-local cancellation | `CancelToken`, `with_cancel_token`, `is_cancelled()` |
| `rules/` | 92 provenanced `egg` rewrite rules (`arithmetic`, `exponential`, `factorial`, `hyperbolic`, `logarithmic`, `rational`, `trigonometric`) | `SimpFlags`, `DomainMode`, `RadExpandMode`, `LogExpandMode`, `TrigInversesMode`, `is_not_zero`, `is_positive`, `is_nonneg_int`, `get_rules`, `all_rule_provenances` |
| `provenance.rs` | 1:1 Maxima Lisp source tracking | `RuleProvenance` |
| `parser/` | Maxima & LaTeX parsers (`winnow`) | `parse_maxima`, `parse_maxima_cas`, `execute_cas`, `parse_latex`, `CasCommand` |
| `assume/mod.rs` | Immutable scoped assumptions DB (`compar.lisp`) | `Assumptions`, `Fact`, `Sign`, `PredicateResult`, `PropertyKind`, `assume`, `forget`, `is`, `asksign`, `csign` |
| `complex/mod.rs` | Complex rectangular/polar & residue (`rpart.lisp`) | `rectform`, `polarform`, `realpart`, `imagpart`, `cabs`, `carg`, `conjugate`, `residue` |
| `specfn/` | Special functions (`gamma.rs`, `bessel.rs`, `airy.rs`, `orthopoly.rs`) | `SpecialFnKind`, `diff_special_fn`, `gamma_incomplete_eval`, `binomial_eval` |
| `poly/` | Sparse distributed multivariate polynomials | `expand`, `factor`, `partfrac`, `ratsimp` |
| `integrate/` | Procedural integration (`sin.rs`, `hermite.rs`, `lrt.rs`, `risch.rs`, `risch_de.rs`, `ibp.rs`, `defint.rs`) | `IntegrationResult`, `integrate`, `integrate_result`, `defint`, `DefiniteResult` |
| `solve/` | Algebraic & ODE solvers (`alg.rs`, `isolate.rs`, `ode.rs`, `ode_first.rs`, `ode_second.rs`) | `solve`, `solve_classified`, `AlgebraicSolutions`, `ode2`, `OdeSolution` |
| `limit/` | Gruntz MRV & limit engine (`mod.rs`, `mrv.rs`, `zero.rs`) | `limit`, `limit_with_assumptions` |
| `series.rs` | Taylor/Laurent power series (`hayat.lisp`) | `taylor`, `series_expand` |
| `transform/` | Laplace, inverse Laplace, IVP/BVP (`laplace.rs`, `bvp.rs`) | `laplace`, `ilt`, `ic1`, `ic2`, `bc2` |
| `matrix/` | Fraction-free Bareiss linear algebra (`bareiss.rs`) | `Matrix`, `determinant`, `invert`, `adjoint`, `charpoly`, `eigenvalues`, `trace` |
| `maxima_ops.rs` | High-level CAS transforms | `trigexpand`, `trigreduce`, `trigsimp`, `radcan`, `demoivre`, `exponentialize`, `subst_expr`, `poly_divide`, `num_denom`, `eval_finite_aggregate`, `eval_float` |

## 3. Build, Test & CI Verification Commands

All commands mirror `.github/workflows/ci.yml`. Note: `docs/recommendations/maxima_550_parity_instructions.md` references `--test integration`, but the actual test target in `tests/Cargo.toml` is `golden_parity`. Always use `--test golden_parity`.

```bash
# Formatting & strict lints (zero warnings allowed)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings

# Feature-flag isolation (required by CI)
cargo build --workspace --all-features
cargo build --workspace --no-default-features
# When adding feature-gated code, also verify the affected feature in isolation:
cargo build -p sym-core --no-default-features --features <feature>
cargo build -p maxima-rs --no-default-features --features <feature>

# Full test suite & doctests
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc

# Golden parity scoreboard regeneration (updates docs/audits/PARITY_SCOREBOARD.md)
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# Phase-specific golden gate test
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture

# Targeted integration suites
cargo test --test assume_deduction
cargo test --test complex_analysis
cargo test --test specfn
cargo test --test solvers_ode
cargo test --test solvers_alg
cargo test --test integrate_elementary
cargo test --test integrate_risch
cargo test --test integrate_defint
cargo test --test trigonometric
cargo test --test limits
cargo test --test series
cargo test --test transform_laplace
cargo test --test webui_e2e
cargo test --test web_hardening

# WebUI JS syntax & CSS class integrity (zero undefined classes allowed)
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```

## 4. Non-Negotiable Architectural Invariants (ADR-0001 to ADR-0014)

Violating any of these rules is an automatic review rejection:

1. **Hybrid E-Graph vs. Procedural Boundary (ADR-0005, ADR-0006)**:
   - Use `egg` e-graphs (`sym-core/src/rules/`) **strictly** for equivalence-preserving algebraic/trig/log/hyperbolic simplification and FLOP-optimal extraction.
   - Use deterministic procedural AST modules (`poly`, `integrate`, `limit`, `series`, `solve`, `matrix`, `complex`, `specfn`, `transform`, `assume`) for CAS algorithms. Never force polynomial GCD, integration, limits, or ODE solving into e-graph rewrites.
2. **Maxima Rule Provenance (ADR-0003, ADR-0005)**:
   - Every new `egg` rewrite rule MUST include a `RuleProvenance` entry and doc comment citing its exact upstream file and function in `References/maxima-5.50.0/src/*.lisp`.
3. **E-Graph Singularity & Domain Soundness (ADR-0013)**:
   - Never add unconditional rules that fold `0/0`, `0^0`, `0^(-1)`, negative factorials, or branch-cut identities. Attach `egg::Condition` guards (`is_not_zero`, `is_positive`, `is_nonneg_int`, `is_positive_int`, `is_sym_or_positive_int`, `is_sym_or_nonneg_int`).
   - Respect `SimpFlags` (`domain`, `radexpand`, `logexpand`, `triginverses`, `fast_math`). Never introduce global mutable simplification flags.
4. **Tri-State Symbolic Outcomes & Zero-Fake-Verification (ADR-0012)**:
   - Distinguish `Solved(Expr)`, `ProvenNonElementary`, and `Unsupported(String)` (see `IntegrationResult`).
   - **Never hardcode `verified: Some(true)`** in `maxima-web/src/service.rs` or any solver. Only set `verified: Some(true)` when an independent analytical or numerical oracle (e.g., `diff(F, x) - f == 0`, ODE residual back-substitution) passes dynamically.
   - Preserve unary minus precedence: `-x^2 == -(x^2)`. Enforce the recursion depth guard (`256`) on parsers and recursive traversals.
5. **Pure-Rust Core & Immutable Scoped Assumptions (ADR-0009, ADR-0010, ADR-0011)**:
   - Zero C/FFI dependencies (`dashu-float` for `bfloat`, `num-rational`/`num-bigint` for exact rationals, `Expr::I` for imaginary unit, `Expr::SpecialFn(SpecialFnKind, Vec<Expr>)` for special functions).
   - Pass assumptions explicitly via `Option<&Assumptions>`. Never add global mutable assumption state or locks.
6. **Cooperative Cancellation & Compute Isolation (ADR-0008, ADR-0014)**:
   - Every new potentially long-running CAS loop (Risch, multivariate `algsys`, series, ODE search, limit MRV) MUST poll `crate::cancel::is_cancelled()` and exit cleanly on cancellation.
   - `maxima-web` runs compute on dedicated worker threads (`>= 8 MB` stack) with bounded concurrency and stateless client-carried `session_context` JSON (`<= 64 KB`).
7. **Offline-First WebUI & XSS/CSP Hygiene (ADR-0007, ADR-0014)**:
   - Zero external CDN links, fonts, or scripts in `maxima-web/static/`. All assets are embedded via `rust-embed`.
   - Every CSS class used in `maxima-web/static/index.html` and `maxima-web/static/js/*.js` MUST be defined in `maxima-web/static/vendor/app.css` (`python3 scripts/verify_css_classes.py` must report 0 missing).
   - Escape all untrusted text; never inject raw user expressions into `innerHTML`.

## 5. Current Project State & Parity Baseline (Post-Phase P1)

As of the latest `docs/audits/PARITY_SCOREBOARD.md` snapshot (generated by `golden_upstream_mac_parity_scoreboard`):

| Suite | Total Pairs | Passed | Failed | Unsupported | Supported Pass Rate |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `rtest1.mac` | 208 | 19 | 0 | 189 | 100.0% |
| `rtest_trig.mac` | 187 | 64 | 43 | 80 | 59.8% |
| `rtest_integrate.mac` | 887 | 65 | 155 | 667 | 29.5% |
| `rtest_limit.mac` | 289 | 35 | 6 | 248 | 85.4% |
| `rtest_taylor.mac` | 242 | 44 | 15 | 183 | 74.6% |
| `rtest_carg.mac` | 55 | 28 | 6 | 21 | 82.4% |
| `rtest_sign.mac` | 656 | 188 | 210 | 258 | 47.2% |
| `rtest_laplace.mac` | 112 | 3 | 1 | 108 | 75.0% |
| `rtestode.mac` | 109 | 7 | 37 | 65 | 15.9% |
| `rtest_algsys.mac` | 75 | 10 | 0 | 65 | 100.0% |
| **Total** | **2820** | **463** | **473** | **1884** | **49.5%** |

### Completed vs. Remaining Work Snapshot

- **Phase P0 (Complete)**: Golden `.mac` harness pair alignment (`idx += 2`), stateful `MacSession`, typed comparison, and automatic `docs/audits/PARITY_SCOREBOARD.md` emission.
- **Phase P1 (Implemented — Verify Gate G1 First)**: Compound comma expressions, `block`, `sign`, `equal`, `ratdisrep`, `declare`, and `rpart.lisp`-style `carg` are implemented, and `phase_p1_parity_gates` exists in `tests/integration/golden_parity.rs`. Because the committed scoreboard still shows `rtest_carg.mac` at `82.4%` (target `>= 85%`) and `rtest_sign.mac` at `47.2%` (target `>= 60%`), **run `cargo test --test golden_parity phase_p1_parity_gates -- --nocapture` before starting P2** and close any remaining P1 delta if that gate fails.
- **Phase P2 (Partially Seeded)**: `SpecialFnKind::GammaIncomplete` and `SpecialFnKind::Binomial`, their exact/numerical evaluators (`gamma_incomplete_eval`, `gamma_incomplete_f64`, `binomial_eval`, `binomial_f64`), derivatives (`diff_gamma_incomplete`, `diff_binomial`), Maxima parser hooks, and unit tests (`test_phase_p2_*` in `tests/integration/specfn.rs`) are already in place. Verify full integration with `golden_parity.rs`, `integrate`, `latex.rs`, and `rtest_integrate.mac`/`rtest1.mac` to satisfy Gate G2 completely.
- **Phases P3, P4, P5, P6 (including UI-1, UI-2, UI-3)**: Active remaining implementation roadmap below.

## 6. Phase-by-Phase Implementation Playbook

Execute phases **strictly in order**. Do not advance to the next phase until the current phase's Passing Gate is green and `docs/audits/PARITY_SCOREBOARD.md` is refreshed.

### Phase P2 — Special Functions & Combinatorics (`gamma_incomplete`, `binomial`)

- **Spec**: `docs/recommendations/maxima_550_parity_instructions.md` (Phase P2)
- **Rust Targets**: `sym-core/src/specfn/gamma.rs`, `sym-core/src/specfn/mod.rs`, `sym-core/src/parser/maxima.rs`, `sym-core/src/diff.rs`, `sym-core/src/latex.rs`, `tests/integration/specfn.rs`, `tests/integration/golden_parity.rs`
- **Maxima 5.50.0 References**: `References/maxima-5.50.0/src/gamma.lisp`, `src/csimp2.lisp`, `src/combin.lisp`
- **Checklist**:
  1. Audit existing `GammaIncomplete` and `Binomial` implementations in `sym-core/src/specfn/gamma.rs` against `gamma.lisp` (`simp-gamma-incomplete`) and `csimp2.lisp` (`simpbinocoef`): verify integer/half-integer reductions, recurrence $\Gamma(a+1, z) = a\,\Gamma(a, z) + z^a e^{-z}$, $\binom{n}{0} = \binom{n}{n} = 1$, negative/fractional upper arguments, and `diff` rules.
  2. Wire `gamma_incomplete` and `binomial` into `golden_parity.rs` (`MacSession`) and `sym-core/src/latex.rs` / `expr.rs` display so print-parse round-trip holds.
  3. Ensure `integrate` can emit/match `gamma_incomplete` where appropriate for `rtest_integrate.mac` pairs.
- **Passing Gate G2**:
  - `cargo test --test specfn` passes with recurrence + numerical accuracy `< 1e-12`.
  - Zero `fn:gamma_incomplete` or `fn:binomial` unsupported entries remain in `docs/audits/PARITY_SCOREBOARD.md` (unlocking the 396 upstream calls across `rtest_integrate.mac` and `rtest1.mac`).

### Phase P3 — Ordinary Differential Equations (`rtestode.mac`, 109 Pairs)

- **Spec**: `docs/recommendations/maxima_550_parity_instructions.md` (Phase P3)
- **Rust Targets**: `sym-core/src/solve/ode.rs`, `sym-core/src/solve/ode_first.rs`, `sym-core/src/solve/ode_second.rs`, `sym-core/src/transform/bvp.rs`, `tests/integration/solvers_ode.rs`, `tests/integration/golden_parity.rs`
- **Maxima 5.50.0 References**: `References/maxima-5.50.0/src/desoln.lisp`, `References/maxima-5.50.0/share/diffequations/ode2.mac`, `References/maxima-5.50.0/tests/rtestode.mac`
- **Checklist**:
  1. Align `ode2` output conventions with Maxima 5.50: integration constants `%c` (1st order) and `%k1`, `%k2` (2nd order), returning explicit `y = ...` equations where appropriate (verify compatibility with `ic1`, `ic2`, `bc2` in `transform/bvp.rs` and existing `solvers_ode.rs` tests).
  2. Complete 1st-order cascade in `ode_first.rs`: separable → linear (integrating factor) → exact + automatic integrating factor ($\mu(x)$ or $\mu(y)$) → homogeneous ($y = v x$) → Bernoulli ($y' + P(x)y = Q(x)y^n$).
  3. Complete 2nd-order cascade in `ode_second.rs`: constant-coefficient (real distinct, repeated, complex conjugate roots) → Euler-Cauchy ($x^2 y'' + a x y' + b y = f(x)$) → variation of parameters / undetermined coefficients for non-homogeneous forcing.
  4. Add `phase_p3_parity_gates` in `tests/integration/golden_parity.rs` with back-substitution residual verification.
- **Passing Gate G3**:
  - `rtestode.mac` supported pass rate `>= 75%` (up from `15.9%`).
  - 100% of passing ODE solutions verified via analytical or numerical back-substitution residual `== 0`.
  - Zero regressions in `cargo test --test solvers_ode`.

### Phase P4 — Integration & Trigonometric Simplification (`rtest_integrate.mac`, `rtest_trig.mac`)

- **Spec**: `docs/recommendations/maxima_550_parity_instructions.md` (Phase P4)
- **Rust Targets**: `sym-core/src/integrate/{mod,sin,hermite,lrt,risch,risch_de,ibp,defint}.rs`, `sym-core/src/rules/{trigonometric,hyperbolic,logarithmic}.rs`, `sym-core/src/maxima_ops.rs`
- **Maxima 5.50.0 References**: `References/maxima-5.50.0/src/sin.lisp`, `src/sinint.lisp`, `src/risch.lisp`, `src/defint.lisp`, `src/trigi.lisp`, `src/trigo.lisp`, `tests/rtest_integrate.mac`, `tests/rtest_trig.mac`
- **Checklist**:
  1. **Trig & Hyperbolic (`trigi.lisp`, `trigo.lisp`)**: Add exact special-angle reduction ($\frac{\pi}{6}, \frac{\pi}{4}, \frac{\pi}{3}, \frac{\pi}{2}, \dots$), half-angle / double-angle / product-to-sum identities, and `trigsimp`/`trigreduce`/`trigexpand` completeness. Every new `egg` rule MUST have `RuleProvenance` and `egg::Condition` / `SimpFlags` guards.
  2. **Symbolic Integration (`sin.lisp`, `sinint.lisp`, `risch.lisp`)**: Expand `sin.rs` derivative-divides and algebraic/trig substitutions (`chebyf`, rationalizing trig substitutions, quadratic radicals $\sqrt{ax^2+bx+c}$), strengthen Hermite + LRT rational integration, and expand transcendental Risch + IBP heuristics. Poll `is_cancelled()` in all search loops.
  3. **Definite Integration (`defint.rs`)**: Improve pole/singularity detection along `[a, b]` using `Assumptions` and contour/limit fallback.
- **Passing Gate G4**:
  - `rtest_trig.mac` supported pass rate `>= 80%` (up from `59.8%`).
  - `rtest_integrate.mac` supported pass rate `>= 50%` (up from `29.5%`), with every returned antiderivative $F$ verified via `diff(F, x) - f == 0` (analytically or numerically across domain points).
  - Zero regressions in `integrate_elementary`, `integrate_risch`, `integrate_defint`, `trigonometric`, and `proptest/integrate_correctness`.

### Phase P5 — Limits, Series, Laplace & Multivariate `algsys`

- **Spec**: `docs/recommendations/maxima_550_parity_instructions.md` (Phase P5)
- **Rust Targets**: `sym-core/src/limit/{mod,mrv,zero}.rs`, `sym-core/src/series.rs`, `sym-core/src/transform/laplace.rs`, `sym-core/src/solve/alg.rs`, `sym-core/src/solve/mod.rs`
- **Maxima 5.50.0 References**: `References/maxima-5.50.0/src/limit.lisp`, `src/hayat.lisp`, `src/laplac.lisp`, `src/algsys.lisp`, `src/result.lisp`, `tests/rtest_limit.mac`, `tests/rtest_taylor.mac`, `tests/rtest_laplace.mac`, `tests/rtest_algsys.mac`
- **Checklist**:
  1. **Multivariate `algsys` (`algsys.lisp`, `result.lisp`)**: Implement polynomial system elimination via Sylvester resultants / triangularization and back-substitution in `sym-core/src/solve/alg.rs`; expose `algsys` in `sym-core` and `maxima_rs::prelude`.
  2. **Laplace & ILT (`laplac.lisp`)**: Expand frequency-shift, time-shift (Heaviside/unit step), convolution, derivative/integral theorems, and quadratic-factor partial-fraction ILT.
  3. **Limits (`limit.lisp`)**: Harden directional limits (`plus`/`minus`), assumption-aware parameter limits (`limit_with_assumptions`), and oscillating/asymptotic MRV edge cases.
  4. **Taylor/Laurent (`hayat.lisp`)**: Support Puiseux/Laurent negative & fractional powers, composition, and division of series.
- **Passing Gate G5**:
  - `rtest_algsys.mac` `>= 70%` (with meaningful supported pair coverage, not just 10 pairs).
  - `rtest_laplace.mac` `>= 70%` (unlocking the 108 currently unsupported pairs).
  - `rtest_limit.mac` `>= 60%`.
  - `rtest_taylor.mac` `>= 75%`.

### Phase P6 — WebUI Parity & Google Stitch Studio UI (UI-1, UI-2, UI-3)

- **Specs**: `docs/recommendations/maxima_550_parity_instructions.md` (Phase P6) and `docs/recommendations/audit_UI_recommendations.md`
- **Visual Reference Screens** (Google Stitch HTML):
  - `docs/UI/stitch_maxima_rs/stitch_maxima_rs/maxima_rs_studio_academic_paper_light/code.html`
  - `docs/UI/stitch_maxima_rs/stitch_maxima_rs/maxima_rs_studio_workbench_dark/code.html`
  - `docs/UI/stitch_maxima_rs/stitch_maxima_rs/mathematical_notation_button_system_56_cas_ops/code.html`
  - `docs/UI/stitch_maxima_rs/stitch_maxima_rs/rust_codegen_1_1_maxima_lisp_rules/code.html`
- **Rust & Frontend Targets**: `maxima-web/src/api.rs`, `maxima-web/src/service.rs`, `maxima-web/src/app.rs`, `maxima-web/static/index.html`, `maxima-web/static/js/*.js`, `maxima-web/static/vendor/app.css`, `tests/integration/webui_e2e.rs`
- **Checklist**:
  1. **UI-1 — Complete Engine Dispatch (`service.rs`)**: Add missing operations to `OPERATIONS` (currently 56 ops) and `compute()` dispatch: `sum`, `product`, `subst`, `divide`, `algsys`, `gamma_incomplete`, `binomial`, and general `specfn` evaluation. Enforce Zero-Fake-Verification on every new handler.
  2. **UI-2 — Notation Metadata (`api.rs`, `service.rs`)**: Extend `Operation` struct with `pub notation_latex: &'static str` and `pub short_code: &'static str` (e.g., `∫`, `d/dx`, `Σ`, `∏`, `ℒ`) and populate all operations so `/api/operations` drives mathematical notation chips.
  3. **UI-3 — Stitch Studio Frontend (`maxima-web/static/`)**: Implement Academic Paper Light + Workbench Dark themes, Mathematical Notation button chips rendered via local KaTeX, Rust Codegen + 1:1 Maxima Lisp Rule Provenance inspector drawer, and notebook continuity (`session_context`). Keep 100% offline-first (zero external URLs/CDNs).
- **Passing Gate G6**:
  - `cargo test --workspace --all-features` passes (including `webui_e2e` and `web_hardening`).
  - `for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done` passes.
  - `python3 scripts/verify_css_classes.py` reports `Missing count: 0`.
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --all -- --check` pass.

## 7. Agent Operating Protocol & Common Pitfalls

- **Always run before and after**: Before editing a module, run its targeted test suite. After completing a phase, regenerate `docs/audits/PARITY_SCOREBOARD.md` via `cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture` and inspect both pass rate and top unsupported reasons.
- **Never weaken existing tests or gates**: Do not delete, `#[ignore]`, or loosen assertions in `tests/integration/*` or `tests/proptest/*` to make a phase pass.
- **Preserve `--no-default-features` and per-feature builds**: Any code referencing `#[cfg(feature = "...")]` variants (`Expr::I`, `Expr::Bfloat`, `Expr::SpecialFn`) or cross-feature modules (`assume`, `specfn`, `complex`) MUST be properly `#[cfg(feature = "...")]`-gated so CI's 19-feature matrix stays green.
- **Do not add environment variables to `maxima-web`**: Configuration is strictly CLI flags + optional TOML (`maxima-web/src/config.rs`).
- **Keep `README.md` honest (ADR-0012)**: Only update parity status badges or operation counts in `README.md` after the corresponding phase gate passes in CI.
