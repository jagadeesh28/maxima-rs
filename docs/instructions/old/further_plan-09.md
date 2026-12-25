# Phase F09 — Groebner/Subresultant `algsys`, Numerical Roots, Full ODE/Desolve & Matrix/Dot Algebra

**Prerequisite:** Gate `G-F08` closed  
**Passing Gate:** `G-F09`

## 1. Objective & Rationale

With CRE (F05), full integration (F06), and full Laplace/specint (F08) in place, Phase F09 brings Maxima's solver and linear-algebra stack to near-1:1 parity: polynomial systems (`algsys` + Groebner), numerical rootfinding (`allroots`, `realroots`, `find_root`), ODEs + coupled ODE systems (`ode2`, `desolve`), and matrix/non-commutative `.` algebra.

## 2. Target Files

- **Updated**: `sym-core/src/solve/{mod,alg,isolate,ode,ode_first,ode_second}.rs`, `sym-core/src/matrix/{mod,bareiss}.rs`, `sym-core/src/transform/bvp.rs`
- **New Modules**: `sym-core/src/solve/{grobner,roots_num,desolve}.rs`, `sym-core/src/matrix/{decomp,eigen,dot}.rs`

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/algsys.lisp` (909 LOC), `src/solve.lisp` (976 LOC), `src/psolve.lisp`, `src/elim.lisp`
- `References/maxima-5.50.0/src/cpoly.lisp` (2,020 LOC), `src/polyrz.lisp`, `src/intpol.lisp` — `allroots`, `bfallroots`, `realroots`, `nroots`, `find_root`
- `References/maxima-5.50.0/share/diffequations/ode2.mac` & `src/desoln.lisp` — full `ode2`, `desolve`, `atvalue`
- `References/maxima-5.50.0/src/matrix.lisp`, `src/mat.lisp`, `src/newdet.lisp`, `src/newinv.lisp`, `src/mdot.lisp`, `share/matrix/eigen.mac`, `share/linearalgebra/`

## 4. Implementation Tasks

1. **Industrial-Strength `algsys` & `solve` (`solve/alg.rs`, `solve/grobner.rs`)**:
   - Upgrade `algsys` with Phase F05 subresultant PRS + Buchberger/F4 Groebner basis triangularization (with cooperative cancellation & node budgets), `realonly` flag, `polyfactor`, `multiplicities` list, `eliminate([eqs], [vars])`, and `linsolve` with `%r1, %r2, ...` free parameters.
   - Implement `solve` over transcendental/radical equations (`to_poly_solve`-style squaring with extraneous-root rejection).
2. **Exact & Numerical Rootfinding (`solve/roots_num.rs`)**:
   - Port Sturm sequence real-root isolation (`realroots`, `nroots` from `polyrz.lisp`), Jenkins-Traub polynomial rootfinder (`allroots`, `bfallroots` from `cpoly.lisp`), and Brent's method (`find_root`, `bf_find_root` from `intpol.lisp`).
3. **Full ODE & Coupled System Parity (`solve/ode*.rs`, `solve/desolve.rs`)**:
   - Fix all remaining `rtestode.mac` and `rtestode_zp.mac` edge cases: exact `method`, `intfactor`, `yp`, `odeindex` side-effect reporting, Riccati/Clairaut/Lagrange/Abel 1st-order forms, `freeofy`/`freeofx` 2nd-order reductions, and `desolve` + `atvalue` for coupled linear ODE systems via Laplace/ILT.
   - Support `ic1`, `ic2`, `bc2` on both explicit (`y = ...`) and implicit (`F(x, y) = %c`) solutions.
4. **Matrix Decompositions, Eigenvalues & Non-Commutative `.` (`matrix/`)**:
   - Implement `echelon`, `triangularize`, `rank`, `nullspace`, `columnspace`, `lu_factor`, `cholesky`, `eigenvectors`, `similaritytransform`, `gramschmidt`, `matrixexp`, `genmatrix`, `submatrix`, `addrow`/`addcol`.
   - Implement non-commutative dot product `.` and `^^` (`mdot.lisp`) with `dotassoc`, `dotdistrib`, `dotexptsimp`, `dotscrules`, `scalarp`/`nonscalarp`.

## 5. Upstream Test Suites & Passing Gate (`G-F09`)

Add `rtest_tmlinsolve.mac`, `rtestode_zp.mac`, `rtest_dot.mac`, `rtest8.mac`, and `rtest_nfloat.mac` to `golden_parity.rs`.

- **Gate `G-F09` Thresholds (Total Pass Rate)**:
  - `rtest_algsys.mac`: Total >= 80%
  - `rtest_tmlinsolve.mac`: Total >= 85%
  - `rtestode.mac`: Total >= 85% (up from 48.6%)
  - `rtestode_zp.mac`: Total >= 75%
  - `rtest_dot.mac`: Total >= 75%
  - `rtest8.mac`: Total >= 70%
  - **Soundness**: 100% residual verification on all solved algebraic systems and ODEs; zero regressions on `G-F01`–`G-F08`.
