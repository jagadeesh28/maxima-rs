# Maxima 5.50.0 → `maxima-rs` 1:1 Parity Implementation Guide

**Upstream Reference Audited (`interfaces.zip`):** Maxima 5.50.0 `src/` (459 files), `tests/` (154 files), `interfaces/` (170 files), `lisp-utils/` (5 files).  
**Tracked Golden Suites (10 `.mac` files):** **2,820 real `(input; expected;)` pairs** total (previously truncated at 927 and shifted off-by-1).

---

## Executive Diagnosis: Why `PARITY_SCOREBOARD.md` Reads 15.9% (13 / 927)

Auditing your uploaded Maxima 5.50.0 `tests/*.mac` files against `tests/integration/golden_parity.rs` revealed **three structural blockers** that account for almost all 845 "Unsupported" and 69 "Failed" entries:

1. **Off-by-1 Statement Desynchronization (`golden_parity.rs:536-544`)**:
   - Every Maxima `.mac` test file begins with a `(setup_stmt; expected_result;)` pair — e.g., `kill(all); done;` (`rtest_carg.mac`, `rtestode.mac`) or `(kill(all), 0); 0;` (`rtest_trig.mac`, `rtest_limit.mac`, `rtest_taylor.mac`, `rtest_sign.mac`).
   - `golden_parity.rs` currently runs `if is_setup_statement(input) { idx += 1; continue; }`, skipping only the input without skipping `done`, which shifts every subsequent pair off by 1 for the entire file.
2. **Missing Compound Expression & Session Evaluation in the Harness/Parser**:
   - The top constructs across the 10 `.mac` suites are compound comma expressions `(stmt1, stmt2, ...)`, `block([...], ...)`, `assume` (204 calls), `forget` (155), `is` (114), `sign` (226), `csign` (127), `equal` (66), `ratdisrep` (58), `declare` (37), and `errcatch` (47).
3. **High-Frequency Mathematical Gaps in `sym-core`**:
   - `gamma_incomplete(a, z)` (**220 calls**, `src/gamma.lisp`: 4,009 lines / 44 defuns) — missing from `SpecialFnKind`.
   - `binomial(n, k)` (**176 calls**, `src/csimp2.lisp` + `src/combin.lisp`) — missing from `Expr`/`SpecialFnKind`.
   - `algsys([eqs], [vars])` (**58 calls**, `src/algsys.lisp`: 909 lines / 65 defuns) — `sym-core/src/solve/alg.rs` is univariate-only.
   - `ode2` (`rtestode.mac`: 109 pairs, 39 `ode2` calls) — expects `%c`, `%k1`, `%k2` constants and `y = ...` equations, plus full 1st/2nd-order cascade from `share/diffequations/ode2.mac`.
   - `integrate` (**826 calls** in `rtest_integrate.mac` alone, 887 pairs) — needs `src/sin.lisp` (3,316 lines) heuristic stages + `src/defint.lisp` (4,042 lines) residue/improper integral rules.

---

## Phased 1:1 Parity Roadmap (P0–P6)

Place your extracted Maxima 5.50.0 `src/` and `tests/` directories at `References/maxima-5.50.0/` so `golden_parity.rs` resolves them automatically.

### Phase P0 — Fix the `.mac` Golden Harness & True Baseline (Highest Leverage)
- **Rust Targets:** `tests/integration/golden_parity.rs`
- **Upstream Reference:** All 10 `References/maxima-5.50.0/tests/rtest*.mac` suites (2,820 pairs)
- **Implementation Tasks:**
  1. **Fix pair alignment**: Always advance `idx += 2` per `(input, expected)` pair. Never skip 1 statement on `is_setup_statement`.
  2. **Stateful runner**: Carry a `SessionContext` + `Assumptions` across pairs within each `.mac` file. Execute `kill(all)`, `assume(...)`, `forget(...)`, `declare(...)`, and `var: expr` bindings (and compound `(s1, s2, ...)` lists, returning the last value).
  3. **Typed expected comparison**: Support comparing:
     - Lists (`[r1, r2, ...]`) as unordered sets for `solve`/`algsys` or ordered lists for matrices/outputs.
     - Equations (`lhs = rhs`) by checking `lhs - rhs` equivalence.
     - Symbolic predicates (`true`, `false`, `pos`, `neg`, `zero`, `pnz`, `pz`, `nz`, `complex`, `done`, `und`, `ind`, `inf`, `minf`).
  4. **Failure-cluster telemetry**: Emit a breakdown of top 10 unsupported function names and top 10 mathematical mismatches per suite into `docs/audits/PARITY_SCOREBOARD.md`.
- **Passing Gate (G0):** `cargo test --test integration golden_upstream_mac_parity_scoreboard` passes with **0 pair-shift desyncs** and reports true pass/fail/unsupported counts across all 10 suites (all 2,820 pairs).

---

### Phase P1 — Parser & Core Language Constructs (`rtest1.mac`, `rtest_sign.mac`, `rtest_carg.mac`)
- **Rust Targets:** `sym-core/src/parser/maxima.rs`, `sym-core/src/assume/mod.rs`, `sym-core/src/complex/mod.rs`
- **Maxima 5.50.0 Lisp Sources:**
  - `src/compar.lisp` (3,218 lines, 188 defuns) — `$sign`, `$csign`, `$assume`, `$forget`, `$is`, `dcomp`
  - `src/rpart.lisp` (811 lines, 35 defuns) — `$rectform`, `$polarform`, `$carg`, `$cabs`, `risplit`, `absarg`
- **Implementation Tasks:**
  1. Parse compound comma expressions `(e1, e2, ...)` and `block([locals], ...)` blocks.
  2. Wire `sign(x)` (real sign returning `pos`/`neg`/`zero`/`pz`/`nz`/`pnz`), `equal(a, b)`, `ratdisrep(x)` (identity on `Expr`), and `declare(var, real|complex|integer|even|odd)` into `Assumptions`.
  3. Port `rpart.lisp`'s `absarg` principal-branch rules for `carg(x + %i*y)` under `Assumptions` (`x > 0`, `y < 0`, `z` complex) so `rtest_carg.mac` (55 pairs) passes.
- **Passing Gate (G1):** `rtest_carg.mac` >= 85% pass rate; `rtest_sign.mac` >= 60% pass rate; zero regressions in `assume_deduction` and `complex_analysis` tests.

---

### Phase P2 — Special Functions & Combinatorics (`gamma_incomplete`, `binomial`)
- **Rust Targets:** `sym-core/src/specfn/gamma.rs`, `sym-core/src/specfn/mod.rs`, `sym-core/src/parser/maxima.rs`, `sym-core/src/diff.rs`
- **Maxima 5.50.0 Lisp Sources:**
  - `src/gamma.lisp` (4,009 lines, 44 defuns) — `simp-gamma-incomplete`, recurrence relations, derivatives
  - `src/csimp2.lisp` & `src/combin.lisp` — `$binomial` simplification & identities
- **Implementation Tasks:**
  1. Add `SpecialFnKind::GammaIncomplete` (`gamma_incomplete(a, z)`) with exact reductions for integer $a$ ($\Gamma(1, z) = e^{-z}$, $\Gamma(n+1, z) = n\Gamma(n, z) + z^n e^{-z}$), half-integer $a$ ($\Gamma(1/2, z) = \sqrt{\pi}\,\operatorname{erfc}(\sqrt{z})$), and analytical derivative $\frac{\partial}{\partial z}\Gamma(a, z) = -z^{a-1} e^{-z}$.
  2. Add `SpecialFnKind::Binomial` (`binomial(n, k)`) with exact integer evaluation, symmetry $\binom{n}{k} = \binom{n}{n-k}$, and boundary identities $\binom{n}{0} = \binom{n}{n} = 1$.
- **Passing Gate (G2):** Unlocks 396 test calls (`gamma_incomplete` + `binomial`) across `rtest_integrate.mac` and `rtest1.mac`; unit tests verify exact recurrence and numerical agreement to `< 1e-12`.

---

### Phase P3 — ODE Parity (`rtestode.mac`, 109 pairs)
- **Rust Targets:** `sym-core/src/solve/ode.rs`, `sym-core/src/solve/ode_first.rs`, `sym-core/src/solve/ode_second.rs`
- **Maxima 5.50.0 Reference Sources:**
  - `src/desoln.lisp` (38 lines) + upstream `share/diffequations/ode2.mac` *(note: `share/` was not in `interfaces.zip`; copy `share/diffequations/ode2.mac` from your Maxima 5.50.0 tree)*
- **Implementation Tasks:**
  1. Match Maxima's exact integration constant names (`%c` for 1st-order, `%k1`/`%k2` for 2nd-order) and return `y = ...` equations when called via Maxima CAS syntax.
  2. Complete the 1st-order `ode2` cascade: separable → linear → exact + integrating factor ($\mu(x)$ or $\mu(y)$) → homogeneous ($y = vx$) → Bernoulli ($y' + P(x)y = Q(x)y^n$).
  3. Complete the 2nd-order `ode2` cascade: constant-coefficient (real/repeated/complex) → Euler-Cauchy ($x^2 y'' + a x y' + b y = g(x)$) → variation of parameters for non-homogeneous forcing terms.
- **Passing Gate (G3):** `rtestode.mac` rises from `0/34` to `>= 75%` pass rate, with 100% back-substitution residual verification.

---

### Phase P4 — Integration & Trig Simplification (`rtest_integrate.mac`, `rtest_trig.mac`)
- **Rust Targets:** `sym-core/src/integrate/{sin,sinint,risch,defint}.rs`, `sym-core/src/rules/{trigonometric,hyperbolic,logarithmic}.rs`
- **Maxima 5.50.0 Lisp Sources:**
  - `src/sin.lisp` (3,316 lines, 100 defuns) — `integrator`, `intform`, `monstertrig`, `ratroot`, `chebyf`, `superexpt`
  - `src/sinint.lisp` (569 lines, 17 defuns) — rational integration
  - `src/risch.lisp` (1,424 lines, 48 defuns) — transcendental Risch
  - `src/defint.lisp` (4,042 lines, 170 defuns) — definite integrals & residue contours
  - `src/trigi.lisp` (1,159 lines, 50 defuns) & `src/trigo.lisp` (536 lines, 12 defuns)
- **Implementation Tasks:**
  1. Port `sin.lisp`'s `monstertrig` (products/powers of `sin`/`cos`/`tan`/`sec`), `ratroot` ($\sqrt{ax^2+bx+c}$ substitutions), and `chebyf` (Chebyshev binomial differentials $x^m(a+bx^n)^p$).
  2. Connect `gamma_incomplete` from P2 for exponential-power integrals ($\int x^n e^{a x^k}\,dx$).
  3. Expand `trigi.lisp`/`trigo.lisp` provenanced rules (half-angle, product-to-sum, inverse-trig domain identities).
- **Passing Gate (G4):** `rtest_trig.mac` >= 80% supported pass rate; `rtest_integrate.mac` >= 50% supported pass rate (verified via symbolic differentiation `diff(F, x) - f == 0`).

---

### Phase P5 — Limits, Series, Laplace & Multivariate `algsys`
- **Rust Targets:** `sym-core/src/limit/`, `sym-core/src/series.rs`, `sym-core/src/transform/laplace.rs`, `sym-core/src/solve/alg.rs`
- **Maxima 5.50.0 Lisp Sources:**
  - `src/limit.lisp` (4,662 lines, 230 defuns), `src/hayat.lisp` (3,423 lines, 233 defuns), `src/laplac.lisp` (979 lines, 33 defuns), `src/algsys.lisp` (909 lines, 65 defuns), `src/result.lisp` (321 lines, 19 defuns)
- **Implementation Tasks:**
  1. Implement `algsys([eq_1, ..., eq_m], [x_1, ..., x_n])` using subresultant polynomial elimination (`result.lisp`) + back-substitution (`e-baksubst` in `algsys.lisp`).
  2. Port `limit.lisp` oscillatory/indeterminate outcomes (`ind`, `und`, `infinity`, `zeroa`, `zerob`) and `hayat.lisp` fractional Puiseux exponents.
  3. Port `laplac.lisp` `lapshift`, `lapdiff`, `lapint`, and `delta`/`unit_step` transforms.
- **Passing Gate (G5):** `rtest_algsys.mac` >= 70%, `rtest_laplace.mac` >= 70%, `rtest_limit.mac` >= 60%, `rtest_taylor.mac` >= 75%.

---

### Phase P6 — Expose Missing Engine Ops in `maxima-web` & Wire Google Stitch UI
- **Rust & Frontend Targets:** `maxima-web/src/api.rs`, `maxima-web/src/service.rs`, `maxima-web/static/`
- **Implementation Tasks:**
  1. Add `sum`, `product`, `subst`, `divide`, `algsys`, `gamma_incomplete`, `binomial`, and `specfn` templates to `OPERATIONS` and `functions_catalog()` in `maxima-web/src/service.rs`.
  2. Add `notation_latex` and `short_code` to `Operation` in `maxima-web/src/api.rs` and apply the Google Stitch mathematical-notation UI (`01`–`04` reference screens).
- **Passing Gate (G6):** `cargo test --workspace`, `scripts/verify_css_classes.py` (0 missing), and `webui_e2e` all pass cleanly.
