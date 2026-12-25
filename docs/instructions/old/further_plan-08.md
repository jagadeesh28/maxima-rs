# Phase F08 — Special Functions, Elliptic, ExpIntegral, Hypergeometric & Laplace/ILT

**Prerequisite:** Gate `G-F07` closed  
**Passing Gate:** `G-F08`

## 1. Objective & Rationale

Special functions and transforms represent over **22,000 LOC** of Maxima 5.50.0 (`gamma.lisp`, `bessel.lisp`, `ellipt.lisp`, `expintegral.lisp`, `hyp.lisp`, `hypgeo.lisp`, `laplac.lisp`, `specfn.lisp`). Currently `sym-core/src/specfn/` covers 22 `SpecialFnKind` variants with partial real-only `f64` evaluation, leaving `rtest_gamma.mac`, `rtest_elliptic.mac`, `rtest_expintegral.mac`, `rtesthyp.mac`, `rtest_hypgeo.mac`, and most of `rtest_laplace.mac` uncovered.

## 2. Target Files

- **Updated**: `sym-core/src/specfn/{mod,gamma,bessel,airy,orthopoly}.rs`, `sym-core/src/transform/laplace.rs`, `sym-core/src/bfloat.rs`
- **New Modules**: `sym-core/src/specfn/{expintegral,ellipt,zeta,lambert,hyp,hypgeo}.rs`, `sym-core/src/complex/numeric.rs` (complex `f64` & `bfloat` special-function evaluators)

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/gamma.lisp` (4,009 LOC) — `gamma_incomplete_lower`, `gamma_incomplete_regularized`, `gamma_incomplete_generalized`, `log_gamma`, `beta_incomplete`, `erf_generalized`, `fresnel_s`, `fresnel_c`
- `References/maxima-5.50.0/src/expintegral.lisp` (2,004 LOC) — `expintegral_e`, `expintegral_e1`, `expintegral_ei`, `expintegral_li`, `expintegral_si`, `expintegral_ci`, `expintegral_shi`, `expintegral_chi`
- `References/maxima-5.50.0/src/ellipt.lisp` (4,560 LOC) — Jacobi elliptic functions (`jacobi_sn/cn/dn/...`), inverse Jacobi, `elliptic_kc`, `elliptic_ec`, `elliptic_f`, `elliptic_e`, `elliptic_pi`
- `References/maxima-5.50.0/src/bessel.lisp` (2,248 LOC), `src/specfn.lisp` (1,377 LOC), `src/hstep.lisp`, `src/sinc.lisp` — `hankel_1/2`, `struve_h/l`, `lambert_w`, `zeta`, `li[s]`, `psi[n]`, `hstep`, `sinc`
- `References/maxima-5.50.0/src/hyp.lisp` (3,616 LOC) & `src/hypgeo.lisp` (3,870 LOC) — `hgfred`, `hypergeometric`, `specint`
- `References/maxima-5.50.0/src/laplac.lisp` (979 LOC) — full `laplace` + `ilt` + `specint` delegation

## 4. Implementation Tasks

1. **Gamma, Zeta, Polylog, Lambert W & ExpIntegral (`specfn/gamma.rs`, `expintegral.rs`, `zeta.rs`, `lambert.rs`)**:
   - Add exact reductions, reflection/duplication formulas, derivatives, series, and real/complex `f64` + `bfloat` numerical evaluators (`< 1e-13` accuracy) for all incomplete Gamma/Beta, Fresnel, `expintegral_*`, `zeta`, `li[s]`, `psi[n]`, `lambert_w`, `hstep`, and `sinc`.
2. **Elliptic Functions & Integrals (`specfn/ellipt.rs`)**:
   - Implement symbolic identities, derivatives, special values (`m=0`, `m=1`, `u=0`), AGM/Carlson RF/RD/RJ numerical evaluators (`f64` and `bfloat`) for Jacobi elliptic functions and complete/incomplete elliptic integrals.
3. **Hypergeometric Reduction & `specint` (`specfn/hyp.rs`, `specfn/hypgeo.rs`)**:
   - Port `hgfred([a...], [b...], z)` for ${}_0F_1$, ${}_1F_1$, ${}_2F_1$ elementary/Bessel/orthogonal-polynomial reductions.
   - Port `specint(exp(-s*t) * f(t), t)` for Laplace transforms of `t^a`, `bessel_*`, `erf`, `gamma_incomplete`, `log(t)`, and orthogonal polynomials.
4. **Complete `laplace` & `ilt` (`transform/laplace.rs`)**:
   - Wire `specint` fallback into `laplace`, add `at`/`diff` initial-value notation (`at('diff(y(t),t),t=0)`), convolution theorem, periodic/step transforms, and full `ilt` with irreducible quadratic/cubic/quartic denominators and repeated poles.

## 5. Upstream Test Suites & Passing Gate (`G-F08`)

Add `rtest_gamma.mac`, `rtest_expintegral.mac`, `rtest_elliptic.mac`, `rtest_lambert_w.mac`, `rtest_zeta.mac`, `rtest_hstep.mac`, `rtest_sinc.mac`, `rtest_ilt.mac`, `rtesthyp.mac`, and `rtest_hypgeo.mac` to `golden_parity.rs`.

- **Gate `G-F08` Thresholds (Total Pass Rate)**:
  - `rtest_laplace.mac`: Total >= 75%
  - `rtest_ilt.mac`: Total >= 80%
  - `rtest_gamma.mac`: Total >= 65%
  - `rtest_expintegral.mac`: Total >= 65%
  - `rtest_elliptic.mac`: Total >= 60%
  - `rtest_lambert_w.mac`: Total >= 75%
  - `rtest_zeta.mac`: Total >= 80%
  - `rtest_hstep.mac` & `rtest_sinc.mac`: Total >= 80%
  - `rtesthyp.mac` & `rtest_hypgeo.mac`: Total >= 55%
  - Zero regressions on `G-F01`–`G-F07`.
