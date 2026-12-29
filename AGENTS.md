# AGENTS.md — `maxima-rs` Autonomous Engineering Guide (Active: F03 -> F10)

`maxima-rs` is a pure-Rust symbolic mathematics, Computer Algebra System (CAS), and compile-time code optimization workspace targeting **1:1 Core Parity with Maxima 5.50.0** (`References/maxima-5.50.0/src/`), paired with an offline-first Axum WebUI (`maxima-web`).

Read this file first before modifying any code. Completed P0–F02 module tables and baseline gate records have been archived in [docs/code_completed/code_completed.md](docs/code_completed/code_completed.md) to keep this guide lean.

## 1. Prime Directive & Mandatory Reading Order

1. **Active Workstream (Phase F10):** `G-F03` (9/9, incl. `rtest_round` 81/101 = 80.2%), `G-F04` (7/7, incl. `rtest_sign` 495/656 = 75.5%), `G-F05` (6/6), `G-F06` (3/3: `rtest_integrate` 755/887 = 85.1%, `rtestint` 247/356 = 69.4% scoreboard / 248/356 = 69.7% gate, `rtest_integrate_special` 50/53 = 94.3%), `G-F07` (6/6: `rtest_limit` 219/289 = 75.8%, `rtest_limit_gruntz` 79/103 = 76.7%, `rtest_limit_wester` 13/16 = 81.2%, `rtest_taylor` 171/242 = 70.7%, `rtest_powerseries` 48/73 = 65.8%, `rtestsum` 216/343 = 63.0%), `G-F08` (11/11: `rtest_ilt` 31/31 = 100.0%, `rtest_lambert_w` 59/61 = 96.7%, `rtest_zeta` 30/32 = 93.8%, `rtest_sinc` 41/48 = 85.4%, `rtest_hstep` 51/60 = 85.0%, `rtest_laplace` 88/112 = 78.6%, `rtest_gamma` 631/862 = 73.2%, `rtest_expintegral` 151/222 = 68.0%, `rtest_elliptic` 156/255 = 61.2%, `rtest_hypgeo` 170/300 = 56.7%, `rtesthyp` 235/424 = 55.4%), and `G-F09` (7/7: `rtest_tmlinsolve` 11/11 = 100.0%, `rtestode` 96/109 = 88.1%, `rtest_algsys` 60/75 = 80.0%, `rtest_dot` 56/72 = 77.8%, `rtestode_zp` 23/30 = 76.7%, `rtest8` 154/215 = 71.6%, `rtest_nfloat` 35/51 = 68.6%) are **closed** (6,141 / 9,159 = 67.0% total, 75.9% supported). Proceed with [docs/instructions/further_plan-10.md](docs/instructions/further_plan-10.md) (Display/Export, High-Value `share/` & 100-Suite CI Parity).
2. **Master Plan & Phase Cards:** Consult [docs/instructions/complete_1to1_parity_plan.md](docs/instructions/complete_1to1_parity_plan.md) and the active phase card (`docs/instructions/old/further_plan-03.md` through `further_plan-10.md`). Execute phases strictly in order.
3. **Completed Reference:** See [docs/code_completed/code_completed.md](docs/code_completed/code_completed.md) for the P0–F02 completed module map and historical phase gates.
4. **Live Parity & ADRs:** Check `docs/audits/PARITY_SCOREBOARD.md` and governing ADRs (`docs/adr/0001-*.md` through `docs/adr/0016-*.md`).
5. **Upstream Maxima Truth:** Cross-reference `References/maxima-5.50.0/src/`, `References/maxima-5.50.0/share/`, `References/maxima-5.50.0/tests/rtest*.mac`, and `GLOSSARY.md` before writing symbolic algorithms or rewrite rules.

## 2. Workspace Architecture & Active F03+ Surface

- **Toolchain:** Rust `edition = "2024"`, workspace version `0.2.0` (verify `rust-version` matches CI).
- **Workspace Members (`Cargo.toml`):**
  - `sym-core/` — Foundational symbolic engine (`full` enables 22 features: `diff`, `egraph`, `cse`, `codegen`, `parser`, `pipeline`, `tensor`, `poly`, `integrate`, `series`, `limit`, `solve`, `cas`, `bfloat`, `matrix`, `complex`, `specfn`, `transform`, `assume`, `pattern`, `numth`, `eval`).
  - `sym-macros/` — Compile-time proc macros (`sym_fn!`, `sym_eval!`).
  - `maxima-rs/` — User-facing facade crate re-exporting `sym-core` + `sym-macros` via `maxima_rs::prelude::*` (must mirror all 22 features in `Cargo.toml`).
  - `maxima-web/` — Offline-first Axum 0.8 web server & notebook UI (`rust-embed` assets in `maxima-web/static/`). Configured strictly via CLI flags (`clap`) + optional TOML (`maxima-web/src/config.rs`); **zero environment variables**.
  - `tests/` (package `maxima-tests`) — Integration tests, proptests, and the upstream `.mac` golden parity harness (`tests/integration/golden_parity.rs`).

### Active F09 Focus Modules (For P0–F02 Completed Modules, See `docs/code_completed/code_completed.md`)

| Path | Responsibility | Key Focus for G-F09 |
| :--- | :--- | :--- |
| `sym-core/src/solve/` | Algebraic & ODE solvers (`grobner.rs`, `alg.rs`, `roots_num.rs`, `ode*.rs`, `desolve.rs`) | Buchberger/subresultant `algsys`, `tmlinsolve`, `eliminate`, Sturm/`allroots`/`find_root`/`nfloat`/`quad_qags`, `ode2`, `desolve` |
| `sym-core/src/matrix/` | Exact matrices & dot algebra (`bareiss.rs`, `decomp.rs`, `eigen.rs`, `dot.rs`) | `echelon`, `triangularize`, `rank`, `nullspace`, `lu_factor`, `cholesky`, `eigenvalues`/`eigenvectors`, `matrixexp`, `.` / `^^` |
| `sym-core/src/transform/bvp.rs` | ODE boundary/initial-value solvers | `ic1`, `ic2`, `bc2` on explicit and implicit solutions |
| `sym-core/src/transform/laplace.rs` | Laplace / inverse Laplace transforms | Cooperative cancellation; backend for `desolve` |
| `sym-core/src/specfn/` | Special functions & `hypgeo` (`specint`) | Completed in `G-F08` (11/11); cooperative cancellation added in `F09.0` |
| `sym-core/src/eval/` | Pure-Rust Maxima evaluator (`env.rs`, `control.rs`, `builtins.rs`, `parser.rs`) | Exact `DBig` rounding, dot flags, `atvalues`, F09 solver/root/ODE/matrix builtins |
| `tests/integration/golden_parity.rs` | Upstream `.mac` parity harness & gates | `phase_f03`–`phase_f09_parity_gates` with `SUITE=` filter, `eval_with_deadline`, fail-closed `total_pairs == 0` |

## 3. Build, Test & CI Verification Commands

Always use `--test golden_parity` for upstream `.mac` parity gates (never `--test integration`).

```bash
# Formatting & strict lints (zero warnings allowed)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings

# Feature-flag isolation (required by CI; keep sym-core, maxima-rs & ci.yml in lockstep)
cargo build --workspace --all-features
cargo build --workspace --no-default-features
cargo build -p sym-core --no-default-features --features <feature>
cargo build -p maxima-rs --no-default-features --features <feature>

# Full test suite & doctests
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc

# Fast single-suite G-F03 iteration (replace <suite> with rtest_trig, rtest_sqrt, etc.)
SUITE=<suite> cargo test --test golden_parity phase_f03_parity_gates -- --nocapture

# Active phase gates & scoreboard regeneration
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test golden_parity phase_f07_parity_gates -- --nocapture
cargo test --test golden_parity phase_f08_parity_gates -- --nocapture
cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# WebUI JS syntax & CSS class integrity (zero undefined classes allowed)
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```

## 4. Non-Negotiable Architectural Invariants (ADR-0001 to ADR-0016)

Violating any of these rules is an automatic review rejection:

1. **Hybrid E-Graph vs. Procedural Boundary (ADR-0005, ADR-0006):** Use `egg` e-graphs (`rules/`) strictly for equivalence-preserving algebraic/trig/log simplification and FLOP extraction. Keep CAS algorithms, canonical simplification (`simp/`), pattern rules (`pattern/`), and evaluation (`eval/`) deterministic and procedural.
2. **Maxima Rule Provenance (ADR-0003, ADR-0005):** Every new `egg` rule MUST include a `RuleProvenance` entry citing its upstream file and function in `References/maxima-5.50.0/src/*.lisp`.
3. **Singularity, Domain & Ordering Soundness (ADR-0013):** Never fold `0/0`, `0^0`, `0^(-1)`, `exp(ln(0))`, or branch-cut identities unconditionally. Respect `SimpFlags` (`domain`, `radexpand`, `logexpand`, `triginverses`) with zero global mutable state. Enforce `cmp_great(a, b) == Equal <=> a == b`.
4. **Tri-State Outcomes & Zero-Fake-Verification (ADR-0012):** Distinguish `Solved(Expr)`, `ProvenNonElementary`, and `Unsupported(String)`. Never hardcode `verified: Some(true)` in `maxima-web/src/service.rs` or any solver. Preserve `-x^2 == -(x^2)` and recursion depth cap (`256`).
5. **Pure-Rust Core, Scoped Assumptions & Generic Calls (ADR-0009–0011, ADR-0015, ADR-0016):** Zero C/FFI dependencies. Pass assumptions explicitly via `Option<&Assumptions>`. Keep `eval` feature-gated (ADR-0015) and represent uninterpreted symbolic function calls via `Expr::Call(String, Vec<Expr>)` (ADR-0016), never string-mangled `Expr::Var`.
6. **Cooperative Cancellation, Panic Safety & Compute Isolation (ADR-0008, ADR-0014):** Poll `crate::cancel::is_cancelled()` in every potentially long-running CAS, `rectform`, `diff`, `pattern`, and `eval` loop. Zero production `.unwrap()` / `.expect()`. `maxima-web` runs compute on `>= 8 MB` worker threads with an independent `<= 64 KB` serialized `session_context` JSON cap.
7. **Offline-First WebUI & XSS/CSP Hygiene (ADR-0007, ADR-0014):** Zero external CDN links, fonts, or scripts in `maxima-web/static/`. `python3 scripts/verify_css_classes.py` MUST report `Missing count: 0`. Escape all untrusted text; never inject raw user expressions into `innerHTML`.

## 5. Active Roadmap (F03 -> F10)

**Do not advance to Phase `F{N+1}` until Phase `F{N}`'s Passing Gate (`G-F{N}`) is green and `docs/audits/PARITY_SCOREBOARD.md` is regenerated.** (Completed phases P0–F02 are archived in `docs/code_completed/code_completed.md`.)

| Phase | Plan File | Core Scope | Primary Maxima 5.50.0 Sources | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **F03** | [docs/instructions/old/f03_remediation_instructions.md](docs/instructions/old/f03_remediation_instructions.md) (`further_plan-03.md`) | Canonical N-Ary Simplifier, Ordering (`great`), Branch Cuts, `round`, `diff_invtrig` & Pattern Rules (9 suites) | `simp.lisp`, `trigi.lisp`, `trigo.lisp`, `sqrtdenest.lisp`, `nummod.lisp`, `matcom.lisp`, `matrun.lisp` | `G-F03` |
| **F04** | [docs/instructions/old/further_plan-04.md](docs/instructions/old/further_plan-04.md) | Deductive Assumptions Contexts, Complex Split & Number Theory | `compar.lisp`, `db.lisp`, `rpart.lisp`, `conjugate.lisp`, `numth.lisp`, `ifactor.lisp` | `G-F04` |
| **F05** | [docs/instructions/old/further_plan-05.md](docs/instructions/old/further_plan-05.md) | Canonical Rational Expressions (CRE), Algebraic Number Fields & Multivariate Factoring | `rat3a`–`rat3e.lisp`, `ezgcd.lisp`, `factor.lisp`, `algfac.lisp`, `nalgfa.lisp`, `result.lisp` | `G-F05` |
| **F06** | [docs/instructions/old/further_plan-06.md](docs/instructions/old/further_plan-06.md) | Full Transcendental Risch, Irrational Integrals & Contour Definite Integration | `risch.lisp`, `sin.lisp`, `sinint.lisp`, `irinte.lisp`, `defint.lisp`, `residu.lisp` | `G-F06` |
| **F07** | [docs/instructions/further_plan-07.md](docs/instructions/further_plan-07.md) | Full Gruntz/Tlimit Limits, Multivariate Puiseux Series, Padé & Symbolic Sums | `limit.lisp`, `tlimit.lisp`, `hayat.lisp`, `pade.lisp`, `series.lisp`, `asum.lisp`, `combin.lisp` | `G-F07` |
| **F08** | [docs/instructions/further_plan-08.md](docs/instructions/further_plan-08.md) | Special Functions, Elliptic, ExpIntegral, Hypergeometric (`hgfred`/`specint`) & Laplace/ILT | `gamma.lisp`, `bessel.lisp`, `ellipt.lisp`, `expintegral.lisp`, `hyp.lisp`, `hypgeo.lisp`, `laplac.lisp` | `G-F08` |
| **F09** | [docs/instructions/further_plan-09.md](docs/instructions/further_plan-09.md) | Groebner/Subresultant `algsys`, Numerical Roots, Full ODE/Desolve & Matrix/Dot Algebra | `algsys.lisp`, `solve.lisp`, `cpoly.lisp`, `ode2.mac`, `desoln.lisp`, `matrix.lisp`, `mdot.lisp` | `G-F09` |
| **F10** | [docs/instructions/further_plan-10.md](docs/instructions/further_plan-10.md) | Display/Export (`tex`/`displa`/`grind`/`fortran`), High-Value `share/` & 100-Suite CI Parity | `mactex.lisp`, `displa.lisp`, `grind.lisp`, `fortra.lisp`, `testsuite.lisp`, `share/` | `G-F10` |

## 6. Agent Operating Protocol & Hard Stop Rules

- **Batch Discipline:** Work one batch at a time; run targeted unit tests and `SUITE=<name>` before and after every edit.
- **Zero Failure Masking:** Never return `Err(...)` or add skip rules to inflate Supported Pass Rate while stagnating Total Pass Rate. Never delete, `#[ignore]`, or weaken assertions in `tests/`.
- **Feature Lockstep:** Whenever adding or modifying a Cargo feature (`pattern`, `eval`, `numth`, `sum`, `display`, `share`), update `sym-core/Cargo.toml`, `maxima-rs/Cargo.toml`, `maxima-rs/src/prelude.rs`, and `.github/workflows/ci.yml` together.
- **Honest Docs (ADR-0012):** Only update parity percentages or operation counts in `README.md` after regenerating `docs/audits/PARITY_SCOREBOARD.md` with green CI gates.
