# Phase F10 — Display/Export, High-Value `share/` Packages & Full 100-Suite CI Parity

**Prerequisite:** Gate `G-F09` closed  
**Passing Gate:** `G-F10` (Release Parity Certification)

## 1. Objective & Rationale

With the core mathematical engine complete across Phases F01–F09, Phase F10 closes the remaining user-facing and ecosystem gaps: Maxima's display/export printers (`tex`, 2D `displa`, `grind`, `fortran`, `optimize`), the highest-leverage pure-Rust `share/` mathematical packages, interactive plotting in `maxima-web`, and full 100-suite automated regression tracking against all of `References/maxima-5.50.0/tests/rtest*.mac`.

## 2. Target Files

- **Display & Export**: `sym-core/src/display/` (`displa2d.rs`, `grind.rs`, `fortran.rs`), `sym-core/src/latex.rs` (`tex(...)` parity), `sym-core/src/cse.rs` (`optimize(...)`)
- **Feature-Gated `share/` Modules**: `sym-core/src/share/` (`fourier_elim.rs`, `simplex.rs`, `solve_rec.rs`, `stats.rs`, `quadpack.rs`, `odepack.rs`, `fft.rs`)
- **WebUI**: `maxima-web/src/service.rs` (expose full post-F09 op catalog + offline SVG/Canvas `plot2d`/`plot3d` data endpoint)
- **Full Harness & Benchmarks**: `tests/integration/golden_parity.rs` (all 100 `rtest*.mac` suites), `benches/` (Criterion benchmarks vs. Maxima 5.50.0 SBCL)

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/mactex.lisp` (1,262 LOC), `src/displa.lisp` (1,742 LOC), `src/grind.lisp`, `src/fortra.lisp`, `src/optim.lisp`
- `References/maxima-5.50.0/src/testsuite.lisp` — canonical list of all 100 core `rtest*.mac` suites (~16,500 pairs)
- `References/maxima-5.50.0/share/{fourier_elim,simplex,solve_rec,distrib,stats,fftpack5,odepack,to_poly_solve}/`

## 4. Implementation Tasks

1. **Display & Code-Export Parity (`sym-core/src/display/`, `latex.rs`)**:
   - Align `to_latex` with `mactex.lisp` (`rtest_tex.mac`: 31 pairs) including `texput` overrides.
   - Implement 2D ASCII/Unicode pretty-printer (`displa.lisp`, `rtest_unicode_display.mac`), canonical re-parseable `grind`, `fortran` code emission (`fortra.lisp`), and `optimize(expr)` backed by `sym-core/src/cse.rs`.
2. **High-Value Pure-Rust `share/` Packages (Feature-Gated)**:
   - `fourier_elim`: symbolic linear/polynomial inequality elimination.
   - `simplex`: exact rational simplex solver (`minimize_lp`/`maximize_lp`).
   - `solve_rec`: linear recurrence solver (`solve_rec`, `solve_rec_rat`).
   - `quadpack` & `odepack`: adaptive Gauss-Kronrod quadrature (`quad_qags`, `quad_qagi`) and RK45/BDF numerical ODE integrators (`rk`, `dlsode`) in pure Rust.
   - `distrib`/`stats` & `fft`: core probability PDFs/CDFs/quantiles and radix-2/Bluestein FFT.
3. **Full 100-Suite Scoreboard & Fuzz Hardening**:
   - Wire all 100 `References/maxima-5.50.0/tests/rtest*.mac` suites into `golden_upstream_mac_parity_scoreboard` with per-suite and aggregate **Total Pass Rate**, **Supported Pass Rate**, and runtime/timeout budgets (zero panics or hangs across all ~16,500 pairs).
   - Add Criterion benchmarks comparing `maxima-rs` against Maxima 5.50.0 (SBCL) on polynomial factoring, integration, limits, Taylor, Bareiss determinants, and ODEs.
   - Update `README.md` with verified post-F10 parity metrics (ADR-0012).

## 5. Passing Gate (`G-F10` — Final Certification)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --no-default-features
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```

- **Thresholds**:
  - `rtest_tex.mac` >= 85%, `rtest_unicode_display.mac` >= 75%.
  - All 100 core `rtest*.mac` suites execute cleanly with **0 panics and 0 timeouts**.
  - Aggregate **Total Pass Rate >= 75%** across all core mathematical suites (and **Supported Pass Rate >= 90%**).
  - Full Cargo feature-isolation matrix green; `maxima-web` E2E & hardening suites green; `verify_css_classes.py` reports `Missing count: 0`.
