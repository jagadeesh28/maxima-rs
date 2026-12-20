# Phase F04 — Deductive Assumptions Contexts, Complex Split & Number Theory

**Prerequisite:** Gate `G-F03` closed  
**Passing Gate:** `G-F04`

## 1. Objective & Rationale

Nearly every symbolic subsystem in Maxima (integration, limits, `carg`, `sign`, `abs`, `defint`, `laplace`) queries `compar.lisp` (`$sign`, `$csign`, `$is`, `$asksign`) and `rpart.lisp` (`risplit`, `absarg`). Currently `rtest_sign.mac` passes only 301/656 (45.9% total) because `assume/mod.rs` lacks named contexts (`newcontext`/`killcontext`), full `declare` properties, and transcendental sign propagation (`x^(1/4)`, `asin`, `acos`, `acosh`, `atanh`, `sqrt(2)/2 - 1/sqrt(2)`). Meanwhile, Maxima's number theory core (`numth.lisp` 4,916 LOC + `ifactor.lisp`) is completely absent.

## 2. Target Files

- **Updated**: `sym-core/src/assume/mod.rs` (split into `assume/{mod,context,db,sign,declare}.rs`), `sym-core/src/complex/mod.rs`
- **New Module**: `sym-core/src/numth/` (`mod.rs`, `ifactor.rs`, `modular.rs`, `cf.rs`, `sequences.rs`), gated behind feature `numth` (included in `full`).

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/compar.lisp` (3,218 LOC) & `src/db.lisp` (966 LOC) — `dcomp`, `sign1`, `csign`, `meqp`, `newcontext`, `killcontext`, `activate`, `deactivate`, `facts`, `supcontext`
- `References/maxima-5.50.0/src/rpart.lisp` (811 LOC) & `src/conjugate.lisp` — `risplit`, `absarg`, `simp-conjugate`
- `References/maxima-5.50.0/src/ifactor.lisp` & `src/numth.lisp` (4,916 LOC) — `ifactors`, `primep`, `next_prime`, `prev_prime`, `divisors`, `divsum`, `totient`, `jacobi`, `zn_order`, `zn_primroot`, `chinese`, `power_mod`, `inv_mod`, `cf`, `cfdisrep`, `fib`, `lucas`, `bern`, `euler`, `moebius`

## 4. Implementation Tasks

1. **Named Assumption Contexts & Full `declare` (`assume/context.rs`, `assume/declare.rs`)**:
   - Implement immutable layered contexts (`initial`, `global`, `newcontext`, `supcontext`, `killcontext`, `activate`, `deactivate`, `contexts`, `facts`, `assuming(...)` scoped block).
   - Support all core `declare`/`remove`/`featurep` properties: `real`, `imaginary`, `complex`, `integer`, `even`, `odd`, `rational`, `irrational`, `noninteger`, `constant`, `scalar`, `nonscalar`, `increasing`, `decreasing`, `evenfun`, `oddfun`, `posfun`, `linear`, `additive`, `multiplicative`, `outative`, `symmetric`, `antisymmetric`.
2. **Transcendental & Radical Sign Deduction (`assume/sign.rs`)**:
   - Fix `rtest_sign.mac` mismatches: even/odd rational powers `x^(1/4)`, inverse trig/hyperbolic domains (`asin`, `acos`, `atan`, `acosh`, `atanh`, `asinh`), radical zero-testing (`sqrt(2)/2 - 1/sqrt(2) -> zero`), and `equal(a, b)`/`notequal(a, b)` via `radcan`/`ratsimp` + interval bounds.
3. **Complete `conjugate` & `rpart` (`complex/mod.rs`)**:
   - Port `conjugate.lisp` rules respecting `declare(z, real|complex|imaginary)`, branch-cut guards for `conjugate(log(z))`, `conjugate(sqrt(z))`, `conjugate(asin(z))`, and full `rectform`/`polarform`/`cabs`/`carg` under `Assumptions`.
4. **Pure-Rust Number Theory (`sym-core/src/numth/`)**:
   - Implement deterministic Miller-Rabin + Lucas (Baillie-PSW) `primep`, Pollard-Rho + ECM integer factorization (`ifactors`), `divisors`, `divsum`, `totient`, `moebius`, `jacobi`, `power_mod`, `inv_mod`, `chinese`, `zn_order`, `zn_primroot`, `cf`/`cfdisrep`/`cfexpand`, `fib`, `lucas`, `bern`/`bernpoly`, `euler`/`eulerpoly`.

## 5. Upstream Test Suites & Passing Gate (`G-F04`)

Add `rtest_equal.mac`, `rtestconjugate.mac`, `rtest_scalarp.mac`, `rtestifactor.mac`, and `rtest_numth.mac` to `golden_parity.rs`.

- **Gate `G-F04` Thresholds (Total Pass Rate)**:
  - `rtest_carg.mac`: Total >= 95%
  - `rtest_sign.mac`: Total >= 75% (up from 45.9%)
  - `rtest_equal.mac`: Total >= 75%
  - `rtestconjugate.mac`: Total >= 75%
  - `rtestifactor.mac`: Total >= 85%
  - `rtest_numth.mac`: Total >= 75%
  - Zero regressions on `G-F01`–`G-F03`; no global mutable assumption state (ADR-0011).
