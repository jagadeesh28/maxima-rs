# Phase F01 — Gate G5 Closure (P5.5), Dual-Metric Harness & WebUI Studio Parity (P6)

**Status:** Active Next Phase (Prerequisite for all Post-P5 Phases)  
**Prerequisite:** Phase P5 partial state (`laplace.rs`, `limit/mod.rs`, `specfn/gamma.rs` complete; `solve/alg.rs` R3 & scoreboard pending)  
**Passing Gate:** `G-F01`

## 1. Objective & Rationale

Before expanding into the 100-suite Maxima 5.50.0 engine, `maxima-rs` must close two concrete post-P5 defects and finish the already-specified WebUI Studio phase (P6):

1. **Close unapplied Phase P5 remediation (`solve/alg.rs` Task R3)**: The committed `sym-core/src/solve/alg.rs` (lines 429–749) still contains the `v = 0` infinite recursion bug (`coeffs[0].is_zero()`), unpruned Sylvester determinant with no node budget, `Poly::from_expr`-only coefficient extraction (breaking on `sqrt`/`%i`), and a `ratsimp`-only residual filter that silently deletes every radical and complex solution.
2. **Fix parser semantic bug (`parser/maxima.rs:191`)**: Symbolic double factorial `n!!` currently parses as `Expr::factorial(Expr::factorial(base))` (`(n!)!`), which is mathematically wrong (`5!! = 15`, `(5!)! = 120!`). Introduce a proper `SpecialFnKind::Genfact` or `Expr` representation for symbolic `!!`.
3. **Eliminate the "Supported Pass Rate" illusion in `golden_parity.rs`**: Add a **Total Pass Rate (`passed / total_pairs`)** column to `docs/audits/PARITY_SCOREBOARD.md` alongside `Supported Pass Rate`, and track an explicit `strict_symbolic` vs `numeric_probe` match breakdown.
4. **Complete Phase P6 WebUI (UI-1, UI-2, UI-3)**: Wire the remaining engine operations (`sum`, `product`, `subst`, `divide`, `algsys`, `gamma_incomplete`, `binomial`, `specfn`), add `notation_latex`/`short_code` metadata to `/api/operations`, and ship the offline Google Stitch Studio Light/Dark UI (`docs/UI/stitch_maxima_rs/`).

## 2. Target Files

- **Rust Core**: `sym-core/src/solve/alg.rs`, `sym-core/src/parser/maxima.rs`, `sym-core/src/specfn/mod.rs`, `sym-core/src/specfn/gamma.rs`
- **Harness & Scoreboard**: `tests/integration/golden_parity.rs`, `docs/audits/PARITY_SCOREBOARD.md`
- **WebUI**: `maxima-web/src/api.rs`, `maxima-web/src/service.rs`, `maxima-web/src/app.rs`, `maxima-web/static/index.html`, `maxima-web/static/js/*.js`, `maxima-web/static/vendor/app.css`, `tests/integration/webui_e2e.rs`

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/algsys.lisp` (909 LOC) & `src/result.lisp` (321 LOC)
- `References/maxima-5.50.0/src/asum.lisp` (`genfact` / double factorial `!!`)
- `References/maxima-5.50.0/tests/rtest_algsys.mac`, `rtest_laplace.mac`, `rtest_limit.mac`, `rtest_taylor.mac`
- Existing verbatim remediation code in `docs/instructions/further_phase_instructions.md` (Phase P5.5 & Phase P6)

## 4. Implementation Tasks

1. **Apply `alg.rs` R3 Hardening**:
   - Simplify zero-discriminant double roots in `quadratic_expr_roots`.
   - Replace `clear_denom_num` through `pub fn algsys` with bounded AST/node budgets (`MAX_ALGSYS_DEPTH = 12`, `MAX_ALGSYS_NODES = 256`, `MAX_ALGSYS_AST_NODES = 800`), structural `poly_coeffs_in`, quadratic-difference fast path, pruned Sylvester determinant, complex/radical residual verifier `expr_residual_is_zero`, and ADR-0012 `?` propagation (never swallowing `None` as `[]`).
2. **Fix Symbolic Double Factorial (`!!`)**:
   - Add `SpecialFnKind::Genfact` (or `DoubleFactorial`) with `genfact(n, n/2, 2)` semantics; never desugar symbolic `n!!` to `(n!)!`.
3. **Upgrade `golden_parity.rs` Telemetry**:
   - Add `Total Pass Rate` (`passed / total_pairs`) column to `PARITY_SCOREBOARD.md`.
   - Wire `laplace` directly in `MacSession::eval_statement` so session-bound variables and `assumptions` flow into `try_laplace` (clearing the 57 `fn:laplace` parse fallbacks).
   - Regenerate `docs/audits/PARITY_SCOREBOARD.md`.
4. **Execute WebUI P6 (UI-1, UI-2, UI-3)**:
   - Expose `sum`, `product`, `subst`, `divide`, `algsys`, `gamma_incomplete`, `binomial`, and `specfn` in `OPERATIONS` and `compute()` in `maxima-web/src/service.rs` with dynamic verification (Zero-Fake-Verification).
   - Add `notation_latex: &'static str` and `short_code: &'static str` to `Operation` in `maxima-web/src/api.rs`.
   - Apply Stitch Studio Academic Paper Light & Workbench Dark themes, local KaTeX notation chips, and Provenance inspector drawer with zero external CDN requests.

## 5. Passing Gate (`G-F01`)

All commands must exit with code `0`:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture
cargo test --test golden_parity phase_p4_parity_gates -- --nocapture
cargo test --test golden_parity phase_p5_parity_gates -- --nocapture
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
cargo test --workspace --all-features
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```

- **Thresholds**: `rtest_algsys.mac` >= 70% supported & >= 20 passed; `rtest_laplace.mac` >= 70% supported & >= 30 passed; `rtest_limit.mac` >= 60% & >= 36 passed; `rtest_taylor.mac` >= 75% & >= 48 passed; `verify_css_classes.py` reports `Missing count: 0`; `PARITY_SCOREBOARD.md` shows both Total Pass Rate and Supported Pass Rate.
