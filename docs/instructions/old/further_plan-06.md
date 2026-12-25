# Phase F06 — Full Transcendental Risch, Irrational Integrals & Contour Definite Integration

**Prerequisite:** Gate `G-F05` closed (CRE + `algebraic: true` + `ezgcd` required for Risch & Rothstein-Trager)  
**Passing Gate:** `G-F06`

## 1. Objective & Rationale

Integration is the flagship CAS benchmark. Post-P4/P5, `rtest_integrate.mac` stands at 230/887 (**25.9% total**), `risch_de.rs` is a 38-line stub (`f=0`/`g=0` only), `risch.rs` is pattern-based u-substitution rather than the Risch decision procedure, and `defint.rs` only handles FTC + rational pole scanning. Phase F06 builds a genuine Risch + `sin.lisp` + `irinte.lisp` + `defint.lisp` integration stack.

## 2. Target Files

- **Updated**: `sym-core/src/integrate/{mod,sin,hermite,lrt,risch,risch_de,ibp,defint}.rs`
- **New Modules**: `sym-core/src/integrate/irinte.rs`, `sym-core/src/integrate/contour.rs`

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/risch.lisp` (1,424 LOC) — transcendental Risch tower, logarithmic/exponential extensions, Risch DE, Liouville non-elementary certificates
- `References/maxima-5.50.0/src/sin.lisp` (3,316 LOC) — `integrator`, `intform`, `monstertrig`, `ratroot`, `chebyf`, `superexpt`, `elem`
- `References/maxima-5.50.0/src/sinint.lisp` (569 LOC) — full Rothstein-Trager rational integration
- `References/maxima-5.50.0/src/irinte.lisp` (1,764 LOC) — irrational algebraic integrals $\int R(x, \sqrt{ax^2+bx+c})\,dx$
- `References/maxima-5.50.0/src/defint.lisp` (4,042 LOC) & `src/residu.lisp` — contour/residue definite integration, `keyhole`, `ztoinf`, `mtoinf`, `scaxn`, `logx1`, Cauchy principal value, Newton-Leibniz discontinuity detection

## 4. Implementation Tasks

1. **Full Rational & Transcendental Risch (`integrate/lrt.rs`, `risch.rs`, `risch_de.rs`)**:
   - Complete Rothstein-Trager resultant splitting in `lrt.rs` (handling arbitrary-degree irreducible denominators over $\mathbb{Q}$ and quadratic/algebraic extensions via Phase F05 CRE).
   - Replace the 38-line `risch_de.rs` stub with the full Risch differential equation solver $y' + f y = g$ (weak normalization, degree bounds, parametric linear systems in `solve/alg.rs`).
   - Implement logarithmic and exponential differential-field towers in `risch.rs` with formal `IntegrationResult::ProvenNonElementary` certificates.
2. **Complete `sin.lisp` & `irinte.lisp` (`integrate/sin.rs`, `integrate/irinte.rs`)**:
   - Complete `monstertrig` (trig products/powers + Weierstrass substitution), `chebyf` (Chebyshev binomial differentials $x^m(a+bx^n)^p$), `superexpt` ($a^{b z^r + d} z^v$ via `gamma_incomplete`), and `irinte.rs` Euler/radical substitutions for $\sqrt{ax^2+bx+c}$.
   - Handle `assume`-guided simplification of `sqrt(z^2)` -> `z` / `-z` and partial-integration reductions.
3. **Contour & Residue Definite Integration (`integrate/defint.rs`, `integrate/contour.rs`)**:
   - Port `defint.lisp` core methods:
     - Discontinuity/branch-cut jump detector for `atan`/`log` antiderivatives along $[a, b]$.
     - Residue theorem over $(-\infty, \infty)$ (upper half-plane poles), $[0, \infty)$ (keyhole contour for $x^\alpha R(x)$ and $\log(x) R(x)$), and $[0, 2\pi]$ (unit circle $z = e^{i\theta}$).
     - Gaussian, Gamma/Beta, and Fourier-type improper integrals ($\int_0^\infty e^{-a x^n} x^m dx$, $\int_0^\infty \frac{\sin(ax)}{x} dx$, $\int_0^\infty \frac{\cos(ax)}{x^2+b^2} dx$).
     - Cauchy principal value handling and assumption-driven convergence checks.

## 5. Upstream Test Suites & Passing Gate (`G-F06`)

Add `rtestint.mac` (376 pairs) and `rtest_integrate_special.mac` (54 pairs) to `golden_parity.rs`.

- **Gate `G-F06` Thresholds (Total Pass Rate)**:
  - `rtest_integrate.mac`: Total >= 70% (up from 25.9%), Supported >= 85%
  - `rtestint.mac`: Total >= 65%
  - `rtest_integrate_special.mac`: Total >= 55%
  - **Soundness**: 100% of passing indefinite integrals verified via `diff(F, x) - f == 0`; zero regressions on `integrate_elementary`, `integrate_risch`, `integrate_defint`, and `proptest/integrate_correctness`.
