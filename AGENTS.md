# AGENTS.md — `maxima-rs` Autonomous Engineering Guide (Post-P5)

`maxima-rs` is a pure-Rust symbolic mathematics, Computer Algebra System (CAS), and compile-time code optimization workspace targeting **maximum 1:1 Core Parity with Maxima 5.50.0** (`References/maxima-5.50.0/src/`), paired with an offline-first Axum WebUI (`maxima-web`).

Read this file first before modifying any code. Every architectural invariant, reference path, and verification gate below is binding.

## 1. Prime Directive & Mandatory Reading Order

Before starting any implementation task:

1. **Read the master implementation plan** [`docs/instructions/complete_1to1_parity_plan.md`](docs/instructions/complete_1to1_parity_plan.md) and the active phase card in the **10-Phase Post-P5 Master Roadmap** (Section 5: `docs/instructions/further_plan-01.md` through `docs/instructions/further_plan-10.md`; for Phase F01's verbatim P5.5/P6 patches, also read `docs/instructions/further_phase_instructions.md`). Execute phases strictly in order.
2. **Check the live parity baseline** in `docs/audits/PARITY_SCOREBOARD.md` and verify both **Total Pass Rate** (`passed / total_pairs`) and **Supported Pass Rate** (`passed / (passed + failed)`) by running the golden parity harness (Section 3).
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
| `rules/` | 92 provenanced `egg` rewrite rules | `SimpFlags`, `DomainMode`, `RadExpandMode`, `LogExpandMode`, `TrigInversesMode`, `get_rules`, `all_rule_provenances` |
| `provenance.rs` | 1:1 Maxima Lisp source tracking | `RuleProvenance` |
| `parser/` | Maxima & LaTeX parsers (`winnow`) | `parse_maxima`, `parse_maxima_cas`, `execute_cas`, `parse_latex`, `CasCommand` |
| `assume/mod.rs` | Immutable scoped assumptions DB (`compar.lisp`) | `Assumptions`, `Fact`, `Sign`, `PredicateResult`, `PropertyKind`, `assume`, `forget`, `is`, `asksign`, `csign` |
| `complex/mod.rs` | Complex rectangular/polar & residue (`rpart.lisp`) | `rectform`, `polarform`, `realpart`, `imagpart`, `cabs`, `carg`, `conjugate`, `residue` |
| `specfn/` | Special functions (`gamma`, `bessel`, `airy`, `orthopoly`) | `SpecialFnKind`, `diff_special_fn`, `gamma_incomplete_eval`, `binomial_eval`, `gamma_f64` |
| `poly/` | Sparse distributed multivariate polynomials | `expand`, `factor`, `partfrac`, `ratsimp`, `poly_gcd` |
| `integrate/` | Procedural integration (`sin`, `hermite`, `lrt`, `risch`, `risch_de`, `ibp`, `defint`) | `IntegrationResult`, `integrate`, `integrate_result`, `defint`, `DefiniteResult` |
| `solve/` | Algebraic & ODE solvers (`alg`, `isolate`, `ode`, `ode_first`, `ode_second`) | `solve`, `solve_classified`, `algsys`, `ode2`, `OdeSolution` |
| `limit/` | Gruntz MRV & directional limit engine (`mod`, `mrv`, `zero`) | `limit`, `limit_dir`, `limit_with_assumptions`, `limit_dir_with_assumptions` |
| `series.rs` | Taylor/Laurent power series (`hayat.lisp`) | `taylor`, `series_expand` |
| `transform/` | Laplace, inverse Laplace, IVP/BVP (`laplace`, `bvp`) | `laplace`, `try_laplace`, `ilt`, `try_ilt`, `ic1`, `ic2`, `bc2` |
| `matrix/` | Fraction-free Bareiss linear algebra (`bareiss`) | `Matrix`, `determinant`, `invert`, `adjoint`, `charpoly`, `eigenvalues`, `trace` |
| `maxima_ops.rs` | High-level CAS transforms | `trigexpand`, `trigreduce`, `trigsimp`, `radcan`, `demoivre`, `exponentialize`, `subst_expr`, `poly_divide`, `num_denom`, `eval_finite_aggregate`, `eval_float` |

## 3. Build, Test & CI Verification Commands

Always use `--test golden_parity` for upstream `.mac` parity gates (never `--test integration`).

```bash
# Formatting & strict lints (zero warnings allowed)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings

# Feature-flag isolation (required by CI)
cargo build --workspace --all-features
cargo build --workspace --no-default-features
cargo build -p sym-core --no-default-features --features <feature>
cargo build -p maxima-rs --no-default-features --features <feature>

# Full test suite & doctests
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc

# Golden parity scoreboard regeneration (updates docs/audits/PARITY_SCOREBOARD.md)
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# Phase gate tests
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture
cargo test --test golden_parity phase_p4_parity_gates -- --nocapture
cargo test --test golden_parity phase_p5_parity_gates -- --nocapture

# WebUI JS syntax & CSS class integrity (zero undefined classes allowed)
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```

## 4. Non-Negotiable Architectural Invariants (ADR-0001 to ADR-0014)

Violating any of these rules is an automatic review rejection:

1. **Hybrid E-Graph vs. Procedural Boundary (ADR-0005, ADR-0006)**:
   - Use `egg` e-graphs (`sym-core/src/rules/`) strictly for equivalence-preserving algebraic/trig/log/hyperbolic simplification and FLOP-optimal extraction.
   - Use deterministic procedural AST modules (`poly`, `integrate`, `limit`, `series`, `solve`, `matrix`, `complex`, `specfn`, `transform`, `assume`, `eval`, `numth`) for CAS algorithms. Never force polynomial GCD, integration, limits, or ODE solving into e-graph rewrites.
2. **Maxima Rule Provenance (ADR-0003, ADR-0005)**:
   - Every new `egg` rewrite rule MUST include a `RuleProvenance` entry and doc comment citing its exact upstream file and function in `References/maxima-5.50.0/src/*.lisp`.
3. **E-Graph Singularity & Domain Soundness (ADR-0013)**:
   - Never add unconditional rules that fold `0/0`, `0^0`, `0^(-1)`, negative factorials, or branch-cut identities. Attach `egg::Condition` guards and respect `SimpFlags`. Never introduce global mutable simplification flags.
4. **Tri-State Symbolic Outcomes & Zero-Fake-Verification (ADR-0012)**:
   - Distinguish `Solved(Expr)`, `ProvenNonElementary`, and `Unsupported(String)`.
   - Never hardcode `verified: Some(true)` in `maxima-web/src/service.rs` or any solver. Only set `verified: Some(true)` when an independent analytical or numerical oracle passes dynamically.
   - Preserve unary minus precedence (`-x^2 == -(x^2)`) and enforce the recursion depth guard (`256`).
5. **Pure-Rust Core & Immutable Scoped Assumptions (ADR-0009, ADR-0010, ADR-0011)**:
   - Zero C/FFI dependencies (`dashu-float` for `bfloat`, `num-rational`/`num-bigint` for exact rationals).
   - Pass assumptions explicitly via `Option<&Assumptions>`. Never add global mutable assumption state or locks.
6. **Cooperative Cancellation & Compute Isolation (ADR-0008, ADR-0014)**:
   - Every potentially long-running CAS loop (Risch, multivariate `algsys`/Groebner, series, ODE search, limit MRV, evaluator loops) MUST poll `crate::cancel::is_cancelled()` and exit cleanly on cancellation.
   - `maxima-web` runs compute on dedicated worker threads (`>= 8 MB` stack) with bounded concurrency and stateless client-carried `session_context` JSON (`<= 64 KB`).
7. **Offline-First WebUI & XSS/CSP Hygiene (ADR-0007, ADR-0014)**:
   - Zero external CDN links, fonts, or scripts in `maxima-web/static/`. All assets are embedded via `rust-embed`.
   - Every CSS class used in `maxima-web/static/index.html` and `maxima-web/static/js/*.js` MUST exist in `maxima-web/static/vendor/app.css` (`python3 scripts/verify_css_classes.py` reports `Missing count: 0`).
   - Escape all untrusted text; never inject raw user expressions into `innerHTML`.

## 5. Post-P5 Master Roadmap (10-Phase 1:1 Maxima 5.50.0 Parity Plan)

> **Authoritative Master Plan:** [`docs/instructions/complete_1to1_parity_plan.md`](docs/instructions/complete_1to1_parity_plan.md) — full architecture evolution, gap analysis (synthesizing `docs/recommendations/*`, `docs/instructions/*`, and the live codebase), Cargo feature matrix & `.github/workflows/ci.yml` updates, per-phase engineering workstreams, complete 100-suite `rtest*.mac` coverage matrix, risk register, and dual-metric pass-rate trajectory (`29.9% Total / 65.5% Supported` baseline → `≥ 75% Total / ≥ 90% Supported` certification at `G-F10`).

Phases P0–P5 established the initial golden harness, `carg`/`sign` baseline, `gamma_incomplete`/`binomial`, `ode2`, elementary `sin.rs` integration, and initial `laplace`/`limit`/`series` hooks. All remaining work toward **1:1 Maxima 5.50.0 parity** is organized into **10 sequential phases** (`F01`–`F10`).

**Do not advance to Phase `F{N+1}` until Phase `F{N}`'s Passing Gate (`G-F{N}`) is green and `docs/audits/PARITY_SCOREBOARD.md` is regenerated.**

*Note on Phase F02 scope evolution:* Reconcile `GLOSSARY.md` ("Core Mathematical Parity") via `docs/adr/0015-pure-rust-maxima-eval-runtime.md` when introducing the feature-gated pure-Rust `eval` runtime (`sym-core/src/eval/`).

| Phase | Plan File | Core Scope | Primary Maxima 5.50.0 Sources | Passing Gate |
| :--- | :--- | :--- | :--- | :--- |
| **F01** | [`docs/instructions/further_plan-01.md`](docs/instructions/further_plan-01.md) | Gate G5 Closure (`alg.rs` R3 + `n!!` fix), Dual-Metric Harness, & WebUI Studio Parity (P6) | `algsys.lisp`, `maxima-web` Stitch UI-1/2/3 | `G-F01` |
| **F02** | [`docs/instructions/further_plan-02.md`](docs/instructions/further_plan-02.md) | Maxima Language Runtime, Evaluator, Control Flow & `nset` Collections | `mlisp.lisp`, `nparse.lisp`, `nset.lisp`, `mstuff.lisp`, `comm.lisp` | `G-F02` |
| **F03** | [`docs/instructions/further_plan-03.md`](docs/instructions/further_plan-03.md) | Canonical N-Ary Simplifier, Ordering (`great`), Branch Cuts & Pattern Rules | `simp.lisp`, `trigi.lisp`, `trigo.lisp`, `sqrtdenest.lisp`, `matcom.lisp`, `matrun.lisp` | `G-F03` |
| **F04** | [`docs/instructions/further_plan-04.md`](docs/instructions/further_plan-04.md) | Deductive Assumptions Contexts, Complex Split & Number Theory | `compar.lisp`, `db.lisp`, `rpart.lisp`, `conjugate.lisp`, `numth.lisp`, `ifactor.lisp` | `G-F04` |
| **F05** | [`docs/instructions/further_plan-05.md`](docs/instructions/further_plan-05.md) | Canonical Rational Expressions (CRE), Algebraic Number Fields & Multivariate Factoring | `rat3a`–`rat3e.lisp`, `ezgcd.lisp`, `factor.lisp`, `algfac.lisp`, `nalgfa.lisp`, `result.lisp` | `G-F05` |
| **F06** | [`docs/instructions/further_plan-06.md`](docs/instructions/further_plan-06.md) | Full Transcendental Risch, Irrational Integrals & Contour Definite Integration | `risch.lisp`, `sin.lisp`, `sinint.lisp`, `irinte.lisp`, `defint.lisp`, `residu.lisp` | `G-F06` |
| **F07** | [`docs/instructions/further_plan-07.md`](docs/instructions/further_plan-07.md) | Full Gruntz/Tlimit Limits, Multivariate Puiseux Series, Padé & Symbolic Sums | `limit.lisp`, `tlimit.lisp`, `hayat.lisp`, `pade.lisp`, `series.lisp`, `asum.lisp`, `combin.lisp` | `G-F07` |
| **F08** | [`docs/instructions/further_plan-08.md`](docs/instructions/further_plan-08.md) | Special Functions, Elliptic, ExpIntegral, Hypergeometric (`hgfred`/`specint`) & Laplace/ILT | `gamma.lisp`, `bessel.lisp`, `ellipt.lisp`, `expintegral.lisp`, `hyp.lisp`, `hypgeo.lisp`, `laplac.lisp` | `G-F08` |
| **F09** | [`docs/instructions/further_plan-09.md`](docs/instructions/further_plan-09.md) | Groebner/Subresultant `algsys`, Numerical Roots, Full ODE/Desolve & Matrix/Dot Algebra | `algsys.lisp`, `solve.lisp`, `cpoly.lisp`, `ode2.mac`, `desoln.lisp`, `matrix.lisp`, `mdot.lisp` | `G-F09` |
| **F10** | [`docs/instructions/further_plan-10.md`](docs/instructions/further_plan-10.md) | Display/Export (`tex`/`displa`/`grind`/`fortran`), High-Value `share/` & 100-Suite CI Parity | `mactex.lisp`, `displa.lisp`, `grind.lisp`, `fortra.lisp`, `testsuite.lisp`, `share/` | `G-F10` |

## 6. Agent Operating Protocol & Common Pitfalls

- **Always run before and after**: Before editing a module, run its targeted test suite. After completing a phase, regenerate `docs/audits/PARITY_SCOREBOARD.md` via `cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture` and inspect **Total Pass Rate**, **Supported Pass Rate**, and top unsupported reasons.
- **Never mask failures as `Unsupported`**: Returning `Err(...)` or adding a skip rule to inflate "Supported Pass Rate" while lowering or stagnating Total Pass Rate is a gate violation.
- **Never weaken existing tests or gates**: Do not delete, `#[ignore]`, or loosen assertions in `tests/integration/*` or `tests/proptest/*` to pass a phase.
- **Preserve `--no-default-features` and per-feature builds**: Any code referencing `#[cfg(feature = "...")]` variants or cross-feature modules MUST be properly feature-gated so CI's feature matrix stays green. Whenever a new Cargo feature (`eval`, `pattern`, `numth`, `sum`, `display`, `share`) is added, update `sym-core/Cargo.toml` and `.github/workflows/ci.yml` in lockstep.
- **Do not add environment variables to `maxima-web`**: Configuration is strictly CLI flags + optional TOML (`maxima-web/src/config.rs`).
- **Keep `README.md` honest (ADR-0012)**: Only update parity status or operation counts in `README.md` after the corresponding phase gate passes in CI.
