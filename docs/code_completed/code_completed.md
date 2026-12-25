# `code_completed.md` — Completed Modules & Archived Phases (P0–F02)

> **Location:** Intended to live at `docs/completed/code_completed.md` (referenced from root `AGENTS.md`).  
> **Purpose:** Preserves the full completed module inventory, completed roadmap phases (P0–F02), and baseline phase gate commands moved out of `AGENTS.md` to keep the active agent context lean.

---

## 1. Completed Phases Summary (P0–P5, F01, F02)

- **Phases P0–P5:** Established the foundational symbolic AST, 92 provenanced `egg` rewrite rules, cooperative cancellation (`cancel.rs`), golden `.mac` parity harness, `carg`/`sign` baseline, `gamma_incomplete`/`binomial` special functions, `ode2`, elementary `sin.rs` integration, initial `laplace`/`limit`/`series` engines, and offline-first `maxima-web` Axum Studio UI.
- **Phase F01 (`G-F01`):** Closed Gate G5 (`alg.rs` R3 + `n!!` double-factorial fix), established the dual-metric parity harness (`Total Pass Rate` + `Supported Pass Rate`), and delivered WebUI Studio UI-1/2/3 parity (note: P6 `gamma_incomplete`/`binomial`/`specfn` WebUI `OPERATIONS` wiring is finalized in F03 Batch 10).
- **Phase F02 (`G-F02`):** Implemented the feature-gated pure-Rust Maxima language runtime (`sym-core/src/eval/`), stateful `Session`/`Env`, control flow (`block`, `if`/`then`/`else`, `for`/`thru`/`do`, `while`, `return`, `errcatch`), `nset` set/collection operations, and `mstuff`/`comm` list & expression utilities (`phase_f02_parity_gates`).

| Completed Phase | Plan File | Core Scope | Primary Maxima 5.50.0 Sources | Gate |
| :--- | :--- | :--- | :--- | :--- |
| **F01** | [docs/instructions/further\_plan-01.md](https://www.google.com/search?q=..%2Finstructions%2Ffurther_plan-01.md) | Gate G5 Closure (`alg.rs` R3 + `n!!` fix), Dual-Metric Harness, & WebUI Studio Parity (P6) | `algsys.lisp`, `maxima-web` Stitch UI-1/2/3 | `G-F01` |
| **F02** | [docs/instructions/further\_plan-02.md](https://www.google.com/search?q=..%2Finstructions%2Ffurther_plan-02.md) | Maxima Language Runtime, Evaluator, Control Flow & `nset` Collections | `mlisp.lisp`, `nparse.lisp`, `nset.lisp`, `mstuff.lisp`, `comm.lisp` | `G-F02` |

---

## 2. Completed `sym-core/src/` Module Inventory

These modules were built and verified during Phases P0–F02. Treat them as stable foundations; if an F03+ batch modifies any of them, run their targeted unit/phase tests to prevent regressions.

| Path | Responsibility | Key Types / Entrypoints |
| :--- | :--- | :--- |
| `expr.rs` | Core immutable AST & evaluator | `Expr` (`Var`, `Const`, `Pi`, `E`, `I`, `Bfloat`, `SpecialFn`, `Derivative`, `Integral`, `Sum`, `Matrix`, `Tensor`, ...; `Call` added in F03 Batch 8) |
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
| `eval/` (F02 base) | Stateful Maxima runtime, control flow & `nset` | `Session`, `Env`, `Value`, `EvalError`, `eval_stmt`, `nset` builtins (hardened & extended in F03) |

---

## 3. Baseline Phase Gate Commands (Regression Checks)

Run these commands whenever modifying shared core modules (`expr.rs`, `rules/`, `parser/`, `poly/`, `solve/`, `integrate/`, `limit/`, `series.rs`, `transform/`, `eval/`) to verify zero regressions against completed phases:

```bash
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture
cargo test --test golden_parity phase_p4_parity_gates -- --nocapture
cargo test --test golden_parity phase_p5_parity_gates -- --nocapture
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
```
