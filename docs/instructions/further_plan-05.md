# Phase F05 — Canonical Rational Expressions (CRE), Algebraic Number Fields & Multivariate Factoring

**Prerequisite:** Gate `G-F04` closed  
**Passing Gate:** `G-F05`

## 1. Objective & Rationale

`sym-core/src/poly/` is already the strongest algorithmic module in `maxima-rs`, but Maxima's algebra relies on **Canonical Rational Expressions (CRE)** (`rat3a`–`rat3e.lisp`), **algebraic number field reduction** (`algebraic: true`, `tellrat`, `nalgfa.lisp`), and **multivariate Hensel/Wang factoring** (`factor.lisp`, `ezgcd.lisp`). Without CRE and `algebraic: true`, Risch integration (F06), multivariate `algsys` (F09), and radical simplification all hit a hard ceiling.

## 2. Target Files

- **New Modules**: `sym-core/src/poly/cre.rs`, `sym-core/src/poly/algebraic.rs`, `sym-core/src/poly/ezgcd.rs`, `sym-core/src/poly/resultant.rs`
- **Updated**: `sym-core/src/poly/{mod,gcd,factor,partfrac,rat}.rs`, `sym-core/src/maxima_ops.rs`

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/rat3a.lisp` (995 LOC), `rat3b.lisp`, `rat3c.lisp`, `rat3d.lisp`, `rat3e.lisp` (1,061 LOC), `ratout.lisp` (946 LOC)
- `References/maxima-5.50.0/src/ezgcd.lisp` & `src/spgcd.lisp` — Extended Zassenhaus & sparse modular multivariate GCD
- `References/maxima-5.50.0/src/factor.lisp` (1,395 LOC) & `src/algfac.lisp` — multivariate Hensel lifting & algebraic factoring
- `References/maxima-5.50.0/src/nalgfa.lisp` — algebraic number field operations (`tellrat`, `splitfield`, `algtrace`, `algnorm`, `algfac`)
- `References/maxima-5.50.0/src/result.lisp` — subresultant PRS, Bezout & Sylvester resultants, `discriminant`
- `References/maxima-5.50.0/src/polynomialp.lisp` — `polynomialp`

## 4. Implementation Tasks

1. **CRE Engine (`poly/cre.rs`)**:
   - Implement recursive-dense / sparse CRE form with explicit `ratvars` ordering, `rat(expr, v1, ...)`, `ratdisrep`, `ratnumer`, `ratdenom`, `ratcoef`, `bothcoef`, `hipow`, `lopow`, `content`, `fullratsimp`, `ratweight`/`ratwtlvl`, `ratsubst`.
2. **Modular Multivariate GCD & Factoring (`poly/ezgcd.rs`, `poly/factor.rs`)**:
   - Replace/accelerate pure pseudo-remainder multivariate GCD with Brown/Zassenhaus modular `ezgcd` + sparse interpolation (`spgcd`) for high-degree multivariate polynomials.
   - Extend `factor` to full multivariate Hensel lifting over $\mathbb{Z}[x_1,\dots,x_n]$, Gaussian integer factoring `gfactor` over $\mathbb{Z}[i]$, and square-free `sqfr`.
3. **Algebraic Number Fields (`poly/algebraic.rs`)**:
   - Support `algebraic: true` automatic denominator rationalization (eliminating radicals and `%i` from denominators via minimal polynomials), `tellrat(p)`, `untellrat`, and `gcd`/`ratsimp` over $\mathbb{Q}(\alpha)$.
4. **Subresultant PRS & Polynomial Predicates (`poly/resultant.rs`)**:
   - Implement Collins/Brown subresultant PRS `resultant(p, q, x)`, `bezout`, `discriminant`, `poly_discriminant`, and `polynomialp(e, vars, coeffp, expp)`.

## 5. Upstream Test Suites & Passing Gate (`G-F05`)

Add `rtest_gcd.mac`, `rtest_algebraic.mac`, `rtest_polynomialp.mac`, `rtest3.mac`, `rtest4.mac`, and `rtest5.mac` to `golden_parity.rs`.

- **Gate `G-F05` Thresholds (Total Pass Rate)**:
  - `rtest_gcd.mac`: Total >= 90%
  - `rtest_algebraic.mac`: Total >= 80%
  - `rtest_polynomialp.mac`: Total >= 85%
  - `rtest3.mac`, `rtest4.mac`, `rtest5.mac`: Total >= 65%
  - Zero regressions on `poly_expand`, `poly_rat`, and `G-F01`–`G-F04`; all loops poll `is_cancelled()`.
