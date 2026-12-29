# Phase F09 Implementation & Pre-F09 Audit Instructions (`G-F09-instructions.md`)

**Target Repository:** `maxima-rs` (commit `23d16ad`, `origin/main`)  
**Target Gate:** **G-F09 — Groebner/Subresultant `algsys`, Numerical Roots, Full ODE/Desolve & Matrix/Dot Algebra**  
**Execution Agent:** Antigravity (`Gemini Helium High`)  
**Prerequisite Verification:** Phase F08 + Remediation Plans 1 & 2 (`G-F03`–`G-F08` green)  
**Upstream Reference:** `References/maxima-5.50.0/src/` (`algsys.lisp`, `solve.lisp`, `psolve.lisp`, `elim.lisp`, `linnew.lisp`, `cpoly.lisp`, `polyrz.lisp`, `intpol.lisp`, `desoln.lisp`, `matrix.lisp`, `mat.lisp`, `newdet.lisp`, `newinv.lisp`, `mdot.lisp`) & `share/` (`diffequations/ode2.mac`, `matrix/eigen.mac`, `hypergeometric/nfloat.lisp`)

---

## 0. Forensic Audit of Phase F08 + Remediation Plans 1 & 2

Audited directly against the attached `maxima-rs.zip` (commit `23d16ad`) and Antigravity trajectory log (`2a484f78-d90e-4854-93f9-1f58b0c16c4f.db`, 87 steps).

### 0.1 Implementation Completeness Summary

| Workstream | Status | Verified Evidence |
| :--- | :---: | :--- |
| **F08 Core (`further_plan-08.md`)** | **COMPLETE** | All 6 new `specfn/` modules (`expintegral.rs`, `ellipt.rs`, `zeta.rs`, `lambert.rs`, `hyp.rs`, `hypgeo.rs`), `complex/numeric.rs`, `transform/laplace.rs`, `bfloat.rs`, and `phase_f08_parity_gates` (11/11 suites) are implemented and passing. Zero production `.unwrap()` / `.expect()` across all 15 F08 modules. |
| **Remediation Plan 1 (`R1.0`–`R1.5`)** | **COMPLETE** | `normalize_limit_result` + pole-checked `safe_subst` (`limit/mod.rs`); `factorial` neg-bfloat pole + `factorial_expand` + `double_factorial` + `beta_incomplete*` (`gamma.rs`, `builtins.rs`); `carlson_{rc,rf,rd,rj}` + `elliptic_eu` + 9 `inverse_jacobi_*` (`ellipt.rs`, `specfn/mod.rs`, `bfloat.rs`); `unit_step`/`hstep` shifting + `sum` linearity + `expintegral_*`/`bessel_y` (`hypgeo.rs`); universal `a_i - b_j = n` stepping + Euler/Kummer/A&S/Gauss contiguous + `besselexpand` (`hyp.rs`, `builtins.rs`). |
| **Remediation Plan 2 (`R2.1`–`R2.5`)** | **COMPLETE** | `as_fn_call` + `Expr::SpecialFn` in `integrate/special.rs` (`rtest_integrate_special` restored `15/53 -> 50/53 = 94.3%`); `Expr::Bfloat` in `eval_rounding_val` (`rtest_round` `80/101 -> 81/101 = 80.2%`); `Expr::Bfloat` in `assume/sign.rs` (`rtest_sign` `487/656 -> 493/656 = 75.2%`); `im_sum` cfg-gating in `simp/trig.rs`; `PARITY_SCOREBOARD.md` (`5,792 / 8,780 = 66.0% total, 75.6% supported`), `AGENTS.md`, and `README.md` synced and pushed (`23d16ad`). |

### 0.2 Corrections Required Before Phase F09 Feature Work (Apply in Batch F09.0)

Four concrete hygiene/correctness gaps remain from F08 / Plan 2 and must be fixed first in **Batch F09.0**:

1. **ADR-0008 / ADR-0014 Cooperative Cancellation Gap (`sym-core/src/specfn/hypgeo.rs` & `sym-core/src/transform/laplace.rs`):**
   - `hypgeo.rs` has **0** `crate::cancel::is_cancelled()` checks despite **27 loops** and recursive `specint_core` dispatch.
   - `laplace.rs` has **0** `crate::cancel::is_cancelled()` checks despite **13 loops** (and Phase F09 `desolve` will invoke `laplace` + `ilt` inside coupled linear systems).
   - **Fix:** Poll `if crate::cancel::is_cancelled() { return None; }` at entry to `specint_core`, `try_laplace`, `try_ilt`, and inside their additive/product/partial-fraction loops.
2. **Bigfloat Rounding Precision Loss (`sym-core/src/eval/builtins.rs`, `eval_rounding_val`):**
   - Plan 2 (`R2.2`) casts `bf.to_f64()` before `floor`/`ceil`/`round_ties_even`/`trunc`. For bigfloats with `|x| >= 2^53` or high-precision values near half-integers (e.g., `0.5b0 + 1b-30`), `f64` rounds inaccurately.
   - **Fix:** Round directly on `dashu_float::DBig` (splitting integer/fractional parts via `trunc()` and `fract()` and comparing `fract().abs()` against `0.5` with `DBig`), falling back to `f64` only if integer conversion overflows.
3. **Stale Sections in `AGENTS.md` (Sections 2 & 3):**
   - Section 2 table header still reads *"Active F03 Focus Modules"* / *"Key Focus for G-F03"*.
   - Section 3 omits `phase_f04`, `phase_f05`, `phase_f06`, and `phase_f08_parity_gates` from the verification command block.
   - **Fix:** Update Section 2 to reflect F09 active modules (`solve/`, `matrix/`, `transform/bvp.rs`, `eval/`) and include `phase_f08_parity_gates` / `phase_f09_parity_gates` in Section 3.
4. **Unspecified Gate Threshold for `rtest_nfloat.mac` (`further_plan-09.md` §5):**
   - `further_plan-09.md` §5 requests adding `rtest_nfloat.mac` to `golden_parity.rs` alongside the 6 thresholded suites, without specifying a threshold.
   - **Fix:** Add `rtest_nfloat.mac` to both `golden_upstream_mac_parity_scoreboard` and `phase_f09_parity_gates` with a target gate of `>= 65.0%` (after implementing `nfloat` in Batch F09.2).

---

## 1. Non-Negotiable Hard Invariants (ADR-0001 to ADR-0016)

1. **Zero Failure Masking:** Never inflate `EvalError::Unsupported`, never weaken `golden_parity.rs` thresholds or numeric tolerances, never add `#[ignore]`, and never hardcode test-specific answers.
2. **Pure Rust & Panic Safety:** Zero C/FFI dependencies; zero `.unwrap()` / `.expect()` in production paths (`sym-core`, `maxima-rs`, `maxima-web`).
3. **Cooperative Cancellation & Budgets:** Every Groebner S-polynomial loop, subresultant PRS loop, Sturm bisection, Jenkins-Traub / Brent iteration, ODE search, and matrix elimination loop MUST poll `crate::cancel::is_cancelled()` and enforce bounded iteration/node budgets.
4. **100% Residual Verification (ADR-0012):** Never hardcode `verified: Some(true)`. Every algebraic system solution (`algsys`/`linsolve`) and ODE solution (`ode2`/`desolve`) tested in integration suites must verify residuals symbolically or numerically.
5. **Feature-Gate Lockstep:** Keep all `#[cfg(feature = "solve")]`, `#[cfg(feature = "matrix")]`, `#[cfg(feature = "transform")]`, `#[cfg(feature = "bfloat")]`, `#[cfg(feature = "assume")]`, and `#[cfg(feature = "eval")]` guards compiling cleanly under `--no-default-features` and single-feature builds with zero warnings.
6. **Atomic Batch Discipline:** Run the PowerShell verification command after **every** batch (`F09.0` -> `F09.6`) and confirm zero regressions on `G-F03`–`G-F08` before advancing.

---

## 2. Phase F09 Baseline & Quantified Gap-Closure Map

Current codebase audit shows that `rtest_algsys.mac` (37/75 = 49.3%) and `rtestode.mac` (56/109 = 51.4%) still run on the legacy non-`eval` harness in `golden_parity.rs`, and **most F09 builtins** (`algsys`, `linsolve`, `tmlinsolve`, `eliminate`, `realroots`, `nroots`, `allroots`, `bfallroots`, `find_root`, `bf_find_root`, `nfloat`, `ic1`, `ic2`, `bc2`, `desolve`, `atvalue`, `echelon`, `triangularize`, `rank`, `nullspace`, `columnspace`, `lu_factor`, `cholesky`, `eigenvalues`, `eigenvectors`, `similaritytransform`, `gramschmidt`, `matrixexp`, `invert`, `charpoly`, `adjoint`, `transpose`, `submatrix`, `addrow`, `addcol`, `.`, `^^`) are not yet wired into `sym-core/src/eval/builtins.rs` or `eval/control.rs`.

| Batch | Target Files | Target Suite(s) | Current | Gate | Expected Result |
| :--- | :--- | :--- | :---: | :---: | :--- |
| **F09.0** | `hypgeo.rs`, `laplace.rs`, `builtins.rs`, `AGENTS.md`, `golden_parity.rs` | Pre-F09 fixes + F09 harness | — | Green | Cancellation + DBig rounding + `phase_f09_parity_gates` wired |
| **F09.1** | `solve/grobner.rs` (new), `solve/alg.rs`, `solve/mod.rs`, `eval/builtins.rs` | `rtest_tmlinsolve.mac` (~11), `rtest_algsys.mac` (75) | New / 49.3% | **85%** / **80%** | `tmlinsolve` >= 90%, `algsys` >= 80% (60/75) |
| **F09.2** | `solve/roots_num.rs` (new), `eval/builtins.rs` | `rtest8.mac` (~215), `rtest_nfloat.mac` (~51) | New / New | **70%** / **65%** | `rtest8` >= 70% (151/215), `rtest_nfloat` >= 65% (34/51) |
| **F09.3** | `solve/ode*.rs`, `solve/desolve.rs` (new), `transform/bvp.rs`, `eval/{env,builtins}.rs` | `rtestode.mac` (109), `rtestode_zp.mac` (~30) | 51.4% / New | **85%** / **75%** | `rtestode` >= 85% (93/109), `rtestode_zp` >= 75% (23/30) |
| **F09.4** | `matrix/dot.rs` (new), `eval/control.rs`, `eval/builtins.rs`, `eval/env.rs` | `rtest_dot.mac` (~72) | New | **75%** | `rtest_dot` >= 75% (54/72) |
| **F09.5** | `matrix/decomp.rs` (new), `matrix/eigen.rs` (new), `matrix/mod.rs`, `eval/builtins.rs`, `maxima-rs/src/prelude.rs` | `matrix_fidelity.rs` + `rtest8.mac` matrix pairs | Partial | 100% pass | Full matrix decomposition, eigen, and linear-algebra parity |
| **F09.6** | `PARITY_SCOREBOARD.md`, `AGENTS.md`, `README.md`, CI checks | `G-F03`–`G-F09` + CI | — | **ALL GREEN** | **G-F09 CLOSED**, zero regressions |

---

## 3. Micro-Batch Execution Plan

### Batch F09.0 — Pre-F09 Corrections & `phase_f09_parity_gates` Harness Wiring

#### Edit 1: Cooperative Cancellation in `sym-core/src/specfn/hypgeo.rs` & `sym-core/src/transform/laplace.rs`
- In `sym-core/src/specfn/hypgeo.rs`:
  - Add `if crate::cancel::is_cancelled() { return None; }` at the top of `specint_core` and inside every loop over additive terms or multiplicative factors.
- In `sym-core/src/transform/laplace.rs`:
  - Add `if crate::cancel::is_cancelled() { return None; }` at the top of `try_laplace`, `try_ilt`, and inside partial-fraction / term-summation loops.

#### Edit 2: Exact `DBig` Rounding in `sym-core/src/eval/builtins.rs` (`eval_rounding_val`)
- Replace the `bf.to_f64()` rounding block in `eval_rounding_val` with exact `dashu_float::DBig` integer/fractional splitting:
  1. Construct `signed = if negated { -bf.value.clone() } else { bf.value.clone() }`.
  2. Compute `trunc = signed.trunc()` and `frac = signed.fract()`.
  3. Convert `trunc` to exact `num_bigint::BigInt` via `trunc.to_int().value()` (returning `BigInt` via string or decimal conversion without going through `f64`).
  4. Apply exact `floor` (subtract 1 if `frac < 0`), `ceiling` (add 1 if `frac > 0`), `truncate` (`trunc`), and `round` (half-to-even: compare `frac.abs()` against `0.5`, breaking ties to even `trunc`).

#### Edit 3: Wire `phase_f09_parity_gates` and Migrate `rtest_algsys` / `rtestode` in `tests/integration/golden_parity.rs`
1. Add `"rtest_algsys.mac"` and `"rtestode.mac"` to the `eval`-dispatched suite list in `golden_upstream_mac_parity_scoreboard` (so `block([%rnum:0], ...)`, `method`, `intfactor`, `yp`, `ic2`, `atvalue`, `desolve`, `ratsimp`, `float` execute in `eval::Env`).
2. Append `"rtest_tmlinsolve.mac"`, `"rtestode_zp.mac"`, `"rtest_dot.mac"`, `"rtest8.mac"`, and `"rtest_nfloat.mac"` to the scoreboard suite list (all using `run_eval_suite`).
3. Right after `phase_f08_parity_gates`, add `#[test] fn phase_f09_parity_gates()` mirroring `phase_f08_parity_gates` with `SUITE=` filtering and thresholds:
   ```rust
   let gates = [
       ("rtest_algsys.mac", 80.0),
       ("rtest_tmlinsolve.mac", 85.0),
       ("rtestode.mac", 85.0),
       ("rtestode_zp.mac", 75.0),
       ("rtest_dot.mac", 75.0),
       ("rtest8.mac", 70.0),
       ("rtest_nfloat.mac", 65.0),
   ];
   ```
4. Update `AGENTS.md` Section 2 table title (`Active F09 Focus Modules`) and Section 3 gate commands (`phase_f08_parity_gates`, `phase_f09_parity_gates`).

#### Verification (PowerShell)
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
$env:SUITE="rtest_round.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
$env:SUITE="rtest_hypgeo.mac"; cargo test --test golden_parity phase_f08_parity_gates -- --nocapture
```
**Pass Criterion:** Zero warnings, `rtest_round.mac` >= 81/101, `rtest_hypgeo.mac` >= 170/300.

---

### Batch F09.1 — Groebner/Subresultant `algsys`, `linsolve`, `tmlinsolve`, `eliminate` & `solve`

**Upstream References:** `References/maxima-5.50.0/src/algsys.lisp`, `src/solve.lisp`, `src/psolve.lisp`, `src/elim.lisp`, `src/linnew.lisp`  
**Target Suites:** `rtest_tmlinsolve.mac` (~11 pairs, gate >= 85%), `rtest_algsys.mac` (75 pairs, gate >= 80% = 60/75)

#### Task 1: New Module `sym-core/src/solve/grobner.rs`
Implement a pure-Rust Buchberger Groebner basis & subresultant triangularization engine over `Q` (and parametric rational functions via Phase F05 `crate::poly::cre` / `crate::poly::resultant`):
1. **Data Structures:**
   - `MonoOrder { Lex, GrevLex }`
   - `MPoly`: sparse multivariate polynomial `Vec<(Vec<u32>, Expr)>` sorted descending by `MonoOrder` (coefficients are simplified rational/parametric `Expr`s with non-zero leading coefficient).
2. **Core Operations:**
   - `spoly(f, g, order)` — S-polynomial $S(f, g) = \frac{\text{lcm}(\text{LM}(f), \text{LM}(g))}{\text{LT}(f)} f - \frac{\text{lcm}(\text{LM}(f), \text{LM}(g))}{\text{LT}(g)} g$.
   - `reduce(p, basis, order)` — multivariate normal form reduction with `crate::cancel::is_cancelled()` polling and step budget (`max_steps = 4000`).
   - `buchberger_lex(gens, vars, max_pairs, max_deg) -> Option<Vec<MPoly>>`:
     - Apply Buchberger's first (coprime LMs) and second (chain) criteria.
     - Abort cleanly (`return None`) if `is_cancelled()`, `basis.len() > 64`, `deg > max_deg`, or `node_count > 4000`, so `algsys` falls back to subresultant PRS elimination (`crate::poly::resultant::subresultant_prs`) without hanging.
   - `eliminate(eqs: &[Expr], vars: &[String]) -> Vec<Expr>`:
     - Compute lex Groebner basis with eliminated variables ordered highest (or iterative `subresultant_prs` resultant elimination when Buchberger hits budget), returning polynomials free of `vars`.

#### Task 2: Upgrade `sym-core/src/solve/alg.rs`
1. **Context-Aware `AlgsysOptions`:**
   ```rust
   pub struct AlgsysOptions<'a> {
       pub realonly: bool,
       pub polyfactor: bool,
       pub rnum_start: usize,
       pub assumptions: Option<&'a crate::assume::Assumptions>,
   }
   ```
   Return `AlgsysResult { solutions: Vec<Vec<(String, Expr)>>, rnum_end: usize, multiplicities: Vec<usize> }`.
2. **Triangularization Pipeline in `algsys_with_opts`:**
   - **Step 1 (Normalize & Clear Denominators):** Convert `lhs = rhs` to `lhs - rhs`, clear denominators (recording denominator non-zero guards `den != 0` to reject spurious roots!).
   - **Step 2 (Linear Fast-Path):** If all equations are linear in `vars`, run Bareiss/Gaussian elimination over `Expr` with exact pivot zero-testing (`ratsimp` + `radcan`/`sqrtdenest` so radical linear systems like `rtest_algsys` Pairs #20, #21 recognize rank deficiency `g526 + ((sqrt(a^2+4)-a)/2 + a)*g525 = 0` and emit `%r1` free parameters instead of `[0, 0]`!).
   - **Step 3 (Polynomial Factoring & Branching):** Factor each equation (`crate::poly::factor`); branch on factors (e.g., `(z - w)^2 = 0` -> `z - w = 0`, deduplicating solutions).
   - **Step 4 (Elimination):** Order variables by lowest degree/sparsity; use `grobner::buchberger_lex` (falling back to `subresultant_prs` resultant) to obtain a univariate polynomial in the last variable.
   - **Step 5 (Univariate Solve + Numerical Fallback):**
     - Solve degree 1–4 symbolically (linear, quadratic, Cardano cubic, Ferrari quartic) after factoring over `Q`.
     - If an irreducible univariate numeric polynomial of degree `>= 3` has rational/float coefficients and no clean radical form (e.g., `rtest_algsys` Pair #16 `algsys([4*x^2-y^2=12, x*y-x=2], [x,y])`), invoke `roots_num::allroots_c64` (stubbed in F09.1 or wired once F09.2 lands) to produce complex float roots.
   - **Step 6 (Back-Substitution, Underdetermined `%r1..%rk` & Filtering):**
     - Number free parameters sequentially `%r1, %r2, ...` starting from `rnum_start + 1`, honoring `block([%rnum:0], ...)`.
     - Reject any candidate violating denominator non-zero guards, `realonly: true` (reject non-zero imaginary part via `imagpart`/`csign`), or `assumptions` contradictions (e.g., `rtest_algsys` Pairs #27, #30 where `assume(...)` rules out a real/positive radical).
     - Deduplicate solution sets and verify residuals (`ratsimp(subst(sol, eq)) == 0` for symbolic solutions, `|res| < 1e-7` for numeric).
3. **Radical / Transcendental `solve` Upgrade (`solve/alg.rs` & `solve/mod.rs`):**
   - Handle `sqrt(A) = B` / `A^(1/n) = B` by isolating the radical, raising to power `n`, solving, and **filtering extraneous roots** by substituting back into the original equation.
   - Handle `a*exp(k*x) + b = 0`, `log(A) = B`, `sin(u) = c`, `cos(u) = c`, `tan(u) = c`, `sinh/cosh/tanh(u) = c` in `solve`.
   - Populate `multiplicities` list in `eval::Env` whenever `solve` runs.

#### Task 3: Wire Builtins in `sym-core/src/eval/builtins.rs`
Wire:
- `"algsys"` — accepts `([eqs], [vars])`, reads `realonly`, `polyfactor`, `%rnum` from `env`, updates `%rnum` in `env`, returns `Value::List` of `Value::List` of `Value::Rel(RelOp::Eq, ...)`.
- `"linsolve"` — linear system solver returning `[var = expr, ...]` with `%r1, %r2, ...` free parameters and updating `%rnum`.
- `"tmlinsolve"` — calls `linsolve` (returning `[var = expr, ...]`; note `rtest_tmlinsolve.mac` does `(tmlinsolve(e1, [x]), ev(%%), ev(%%), ratdisrep(%%))` which works cleanly on `[x = 1/a]`).
- `"eliminate"` — accepts `([eqs], [vars])`, delegates to `solve::grobner::eliminate`, returns `Value::List` of `Value::Expr`.

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_tmlinsolve.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
$env:SUITE="rtest_algsys.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
```
**Pass Criterion:** `rtest_tmlinsolve.mac` >= 85% (expected 100%), `rtest_algsys.mac` >= 80% (>= 60/75). *(If Pair #16 numeric roots need `allroots` from F09.2, re-verify `rtest_algsys.mac` right after F09.2 as well.)*

---

### Batch F09.2 — Exact & Numerical Rootfinding, `nfloat` & `quad_qags`

**Upstream References:** `References/maxima-5.50.0/src/cpoly.lisp`, `src/polyrz.lisp`, `src/intpol.lisp`, `share/hypergeometric/nfloat.lisp`  
**Target Suites:** `rtest8.mac` (~215 pairs, gate >= 70% = 151/215), `rtest_nfloat.mac` (~51 pairs, gate >= 65% = 34/51)

#### Task 1: New Module `sym-core/src/solve/roots_num.rs`
1. **Sturm Sequence Real-Root Isolation (`nroots`, `realroots` from `polyrz.lisp`):**
   - `sturm_chain(coeffs: &[BigRational]) -> Vec<Vec<BigRational>>`: make square-free via `p / gcd(p, p')`, then compute negative pseudo-remainders $p_{k+1} = -\text{rem}(p_{k-1}, p_k)$ with exact `BigRational` arithmetic.
   - `nroots(coeffs, lo: Option<BigRational>, hi: Option<BigRational>) -> usize`: sign variations $V(a) - V(b)$ (using Cauchy root bound $M = 1 + \max |a_i / a_n|$ for `minf`/`inf`).
   - `realroots(coeffs, bound: BigRational) -> Vec<(BigRational, usize)>`:
     - Factor out multiplicities via square-free decomposition so repeated roots are returned with exact multiplicity.
     - Bisect each isolating interval `[a, b]` containing 1 root until `b - a <= bound` (default `rootsepsilon = 10^-7`), polling `is_cancelled()`.
     - Return midpoint rational `BigRational` (exact when `p(mid) == 0`).
2. **Complex Polynomial Rootfinder (`allroots`, `bfallroots` from `cpoly.lisp`):**
   - `allroots_c64(coeffs: &[C64]) -> Vec<C64>`:
     - Strip zero roots ($z = 0$), solve degree 1 & 2 directly.
     - For degree $n \ge 3$, use **Aberth-Ehrlich simultaneous iteration** initialized on Cauchy's radius $R = 1 + \max |a_k / a_n|$ with asymmetric angles $\theta_k = \frac{2\pi k}{n} + 0.12345$ (cubic convergence, rock-solid for real and complex polynomials, with Laguerre fallback if any root stalls), followed by Newton polishing on the original undeflated polynomial.
     - For real-coefficient polynomials, snap roots with $|\text{Im}(z)| < 10^{-13} (1 + |\text{Re}(z)|)$ to real and pair complex conjugates cleanly.
   - `bfallroots_cbig(coeffs: &[CBig], prec: usize) -> Vec<CBig>`:
     - Same Aberth-Ehrlich iteration in `CBig` at `prec + 16` guard digits, converging to $10^{-(\text{prec}+4)}$, polling `is_cancelled()`.
   - Wire `allroots_c64` back into `algsys` (`solve/alg.rs`) for unsolvable degree `>= 3` numeric univariate factors (`rtest_algsys` Pair #16).
3. **Brent's Method (`find_root`, `bf_find_root` from `intpol.lisp`):**
   - `find_root_f64<F>(f: F, a: f64, b: f64, abserr: f64, relerr: f64) -> Result<f64, String>`:
     - Evaluate `fa = f(a)`, `fb = f(b)`. If `fa == 0.0` return `Ok(a)`; if `fb == 0.0` return `Ok(b)`.
     - If `fa.signum() == fb.signum()`, return `Err("function has same sign at endpoints")` (honoring `find_root_error` flag in `builtins.rs`: when `find_root_error: false`, return unevaluated `find_root(...)`; when `find_root_error` is a value, return that value; when `true`, return runtime error).
     - Standard Brent-Dekker inverse quadratic interpolation / secant / bisection loop (max 200 iterations, polling `is_cancelled()`).
   - `bf_find_root_cbig<F>(f: F, a: DBig, b: DBig, abserr: DBig, relerr: DBig, prec: usize) -> Result<DBig, String>`:
     - Same Brent-Dekker algorithm in `DBig` at `prec + 8` guard digits.
4. **Adaptive Numerical Evaluation (`nfloat` from `share/hypergeometric/nfloat.lisp`):**
   - `nfloat(expr, substs, digits, max_fpprec)`:
     - Substitute `substs` (converting `f64` values to exact rationals via `rationalize` so cancellation like `(sqrt(x+1)-1)/x` at `x=1e-10` is exact!).
     - Recurse structurally over `Value::List`, `Value::Matrix`, and `Value::Rel` (`=`, `<`, `<=`, `>`, `>=`).
     - Start at `p = (digits + 16).max(32)`. Evaluate `v1 = bfloat_eval(e, p)` and `v2 = bfloat_eval(e, p + 16)`. While `|v1 - v2| > 10^(-digits) * max(1, |v2|)` and `p < max_fpprec`, double `p` (polling `is_cancelled()`).
     - If `digits <= 16`, convert to `f64` (`Expr::Float`); else round `Bfloat` to `digits` precision.
5. **15-Point Gauss-Kronrod Adaptive Quadrature (`quad_qags` for `rtest8.mac`):**
   - Implement `quad_qags_f64<F>(f: F, a: f64, b: f64, epsrel: f64, epsabs: f64, limit: usize) -> (f64, f64, usize, i32)` using standard G7/K15 nodes & weights with adaptive interval subdivision (binary heap by error estimate, polling `is_cancelled()`). Return Maxima's 4-element list `[result, abserr, neval, error_code]`.
   - Also wire `charfun2(x, a, b)` -> `if a <= x and x < b then 1 else 0` (used 12 times in `rtest8.mac`).

#### Task 2: Wire Builtins in `sym-core/src/eval/builtins.rs`
Wire `"realroots"`, `"nroots"`, `"allroots"`, `"bfallroots"`, `"find_root"`, `"bf_find_root"`, `"nfloat"`, `"quad_qags"`, `"charfun2"`.
- For `find_root` / `bf_find_root`: support BOTH `find_root(expr, var, a, b)` AND `find_root(fn_or_lambda, a, b)` (Maxima supports both 3-arg function form and 4-arg expression form, plus optional keyword `abserr=...`, `relerr=...`).

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest8.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
$env:SUITE="rtest_nfloat.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
$env:SUITE="rtest_algsys.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
```
**Pass Criterion:** `rtest8.mac` >= 70% (>= 151/215), `rtest_nfloat.mac` >= 65% (>= 34/51), `rtest_algsys.mac` >= 80% (>= 60/75).

---

### Batch F09.3 — Full ODE (`ode2`, `ic1`, `ic2`, `bc2`) & Coupled ODE Systems (`desolve`, `atvalue`)

**Upstream References:** `References/maxima-5.50.0/share/diffequations/ode2.mac`, `src/desoln.lisp`  
**Target Suites:** `rtestode.mac` (109 pairs, gate >= 85% = 93/109), `rtestode_zp.mac` (~30 pairs, gate >= 75% = 23/30)

#### Task 1: Fix `"ode2"` Dispatch & Side-Effect Variables in `sym-core/src/eval/builtins.rs` (lines 2867–2884)
Currently `"ode2"` ignores equations (`Value::Rel(RelOp::Eq, l, r)`), ignores `u(x)` (`Value::Call`), ignores implicit solutions (`sol.rhs`), and never sets `method`, `intfactor`, `yp`, or `odeindex`!
Update `"ode2"` to:
1. Accept `ode_v` as either `Value::Rel(RelOp::Eq, l, r)` (forming `lhs - rhs`) or `Value::Expr(e)`.
2. Accept `y_v` as either `Value::Symbol(y)` or `Value::Call(f, [x])` (mapping `f(x)` and `'diff(f(x), x, k)` to a temporary dependent variable `__y`, then substituting `f(x)` back into the solution — required for `rtestode_zp.mac` Eq 1 `ode2(eqn, u(x), x)`!).
3. Call `crate::solve::ode2_with_assumptions(&resolved, y_var, x_var, Some(&env.assumptions))`.
4. Map integration constants to Maxima's standard names (`%c` for 1st-order, `%k1`, `%k2` for 2nd-order).
5. Set environment variables in `env`:
   - `env.set("method", Value::Symbol(sol.method.to_string()))`
   - If `let Some(mu) = sol.intfactor`: `env.set("intfactor", Value::Expr(mu))`
   - If `let Some(yp) = sol.yp`: `env.set("yp", Value::Expr(yp))`
   - If `let Some(idx) = sol.odeindex`: `env.set("odeindex", Value::Expr(idx))`
6. Return `Value::Rel(RelOp::Eq, lhs, rhs)`:
   - Explicit (`sol.rhs.is_none()`): `y = sol.solution`
   - Implicit (`let Some(rhs) = sol.rhs`): `sol.solution = rhs`

#### Task 2: Fix ODE Classifiers & Missing Solvers in `sym-core/src/solve/ode*.rs`
Inspecting `PARITY_SCOREBOARD.md` (`rtestode.mac` Pairs #11–#61) and `rtestode_zp.mac`:
1. **`sym-core/src/solve/ode_first.rs`:**
   - **Exact vs. Separable Priority (`rtestode` #14, #16, #17):** In Maxima `ode2.mac`, check `exact` ($\partial M/\partial y = \partial N/\partial x$) BEFORE `separable`, and when an integrating factor $\mu(x)$ or $\mu(y)$ makes it exact, set `method = "exact"` and `intfactor = Some(mu)`.
   - **Implicit normalization (`rtestode` #11):** Preserve clean integer/simplified coefficients on separable equations `(3*x^2+4*x+2) = (2*y-1)*'diff(y,x)` -> `y^2 - y = x^3 + 2*x^2 + 2*x + %c`.
   - **Homogeneous (`y' = F(y/x)`), Generalized Homogeneous, Bernoulli (`odeindex`), Riccati, Clairaut (`y = x*p + f(p)`), Lagrange (`y = x*f(p) + g(p)`):** Ensure each sets the exact Maxima `method` tag (`"linear"`, `"separable"`, `"exact"`, `"bernoulli"`, `"homogenous"`, `"genhom"`, `"riccati"`, `"clairaut"`, `"lagrange"`).
2. **`sym-core/src/solve/ode_second.rs`:**
   - **Fix False `bessel` Misclassification (`rtestode` #48, #49, #51, #53, #57, #61):** `solve_bessel_equation` was firing prematurely before `freeofy`, `freeofx`, `xformtoconstcoeff`, and `variationofparameters`!
   - **Correct Dispatch Order (matching `ode2.mac` `ode2a` / `cc2` / `exact2` / `euler2` / `bessel2`):**
     1. `freeofy` (dependent variable `y` missing: `y'' + p(x)*y' = q(x)` -> substitute `p = y'`, solve 1st-order, integrate! Clears `rtestode` #51 and `rtestode_zp` Eq 6 `y'' + 2*x*y' = 2*x` -> `y = sqrt(%pi)*%k1*erf(x)/2 + x + %k2`).
     2. `freeofx` (independent variable `x` missing: `y'' = f(y, y')` -> substitute `p(y) = y'`, `y'' = p*dp/dy`! Clears `rtestode` #53).
     3. Constant-coefficient linear (`constcoeff` homogeneous; non-homogeneous via `variationofparameters` setting `yp = Some(particular)`! Clears `rtestode` #48–#49).
     4. Exact 2nd-order (`exact2`).
     5. Euler-Cauchy AND generalized shifted Euler-Cauchy `(a*x+b)^2*y'' + c1*a*(a*x+b)*y' + c2*a^2*y = 0` (`rtestode_zp` Eq 3 -> `y = %k1*x/(a*x+b)^2 + %k2/(a*x+b)^2`).
     6. `xformtoconstcoeff` (Liouville transformation $z = \int \sqrt{|q(x)|}\,dx$ when $\frac{q' + 2 p q}{2 q^{3/2}}$ is constant! Clears `rtestode` #57, #61).
     7. `bessel` (strictly require exact Bessel / modified Bessel normal form `x^2 y'' + x y' + (a^2 x^2 - v^2) y = 0`!).
   - **Important:** Return `None` (`false`) for genuinely unsolvable non-elementary 2nd-order equations (`rtestode_zp` Eqs 4, 5, 7, 8, 9, 20 expect `false`!).

#### Task 3: Wire `ic1`, `ic2`, `bc2` (`sym-core/src/transform/bvp.rs` & `eval/builtins.rs`)
- Extend `bvp.rs` so `ic1(sol, x=x0, y=y0)`, `ic2(sol, x=x0, y=y0, 'diff(y,x)=dy0)`, and `bc2(sol, x=x0, y=y0, x=x1, y=y1)` work on BOTH explicit (`y = f(x, %c)`) and implicit (`F(x, y) = %c`) equations, solving for `%c` / `%k1`, `%k2` via `solve::linsolve` / `solve::alg::solve_polynomial`.
- Wire `"ic1"`, `"ic2"`, `"bc2"` in `eval/builtins.rs`.

#### Task 4: New Module `sym-core/src/solve/desolve.rs` (`atvalue` & `desolve`)
1. **In `sym-core/src/eval/env.rs`:** Add `pub atvalues: BTreeMap<(String, usize, String), Expr>` mapping `(func_name, deriv_order, point_repr) -> value` (cleared by `kill(all)` / `kill(func)`).
2. **Builtin `"atvalue"`:** `atvalue(f(x), x=0, v)` stores `(f, 0, "0") -> v`; `atvalue('diff(f(x), x, k), x=0, v)` stores `(f, k, "0") -> v`; returns `v`.
3. **In `sym-core/src/solve/desolve.rs`:**
   - `desolve(eqs: &[Expr], funcs: &[(String, String)], atvalues: &...) -> Option<Vec<Expr>>`:
     - Pick fresh Laplace variable `__s` (free of all symbols in `eqs`).
     - Take `crate::transform::laplace::laplace` of each equation with respect to `t` -> `__s`, substituting stored `atvalues` for `f(0)`, `at('diff(f(t),t,k), t=0)` (leaving unspecified initial values as `f(0)` / `at('diff(f(t),t,k), t=0)`).
     - Solve the resulting linear algebraic system for `[laplace(f_1(t), t, __s), ...]` using `solve::alg::linsolve`.
     - Invert each `F_i(__s)` back to `t` via `crate::transform::laplace::ilt(&F_i, "__s", t)`.
     - Return `f_i(t) = sol_i` (single equation if single ODE input, list of equations if system input).
4. Wire `"desolve"` in `eval/builtins.rs`.

#### Verification (PowerShell)
```powershell
$env:SUITE="rtestode.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
$env:SUITE="rtestode_zp.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
```
**Pass Criterion:** `rtestode.mac` >= 85% (>= 93/109), `rtestode_zp.mac` >= 75% (>= 23/30).

---

### Batch F09.4 — Non-Commutative Dot Algebra (`.` and `^^`)

**Upstream Reference:** `References/maxima-5.50.0/src/mdot.lisp`  
**Target Suite:** `rtest_dot.mac` (~72 pairs, gate >= 75% = 54/72)

#### Task 1: New Module `sym-core/src/matrix/dot.rs`
Implement Maxima's `mdot.lisp` simplifier on `Value` / `Expr` with a `DotFlags` struct populated from `eval::Env`:
- `dotassoc: bool` (default `true`): flatten nested `.` into a flat factor list `a . b . c`; when `false`, preserve binary nesting `(a . b) . c != a . (b . c)`.
- `dotdistrib: bool` (default `false`): distribute `.` over `+` / `-` (`a . (b + c) -> a . b + a . c`).
- `dotexptsimp: bool` (default `true`): combine adjacent equal bases (`a . a -> a^^2`, `a^^m . a^^n -> a^^(m+n)`, `a^^2 . a^^(-2) -> dotident`, `(a . b) . (a . b) -> (a . b)^^2`).
- `dotscrules: bool` (default `false`): pull out numeric constants and `declare(alpha, scalar)` factors into commutative `*` (`alpha . x -> alpha * x`, `a . (alpha . b) -> alpha * (a . b)`).
- `dotconstrules: bool` (default `true`): fold constant `.` constant (`(1/3) . (2/3) -> 2/9`, `1.1 . 1.1b0 -> 1.21b0`) and pull numeric factors out of `.` (`(5*a) . b -> 5 * (a . b)`).
- `dot1simp: bool` (default `true`): `1 . x -> x`, `x . 1 -> x`, `0 . x -> 0`, `x . 0 -> 0`, `dotident . x -> x`, `x . dotident -> x`.
- `dotident: Expr` (default `Expr::int(1)`): value of `x^^0` and `x . x^^(-1)`.
- Operator properties: honor `declare(".", commutative)` (sort factors canonically) and `declare(".", antisymmetric)` (sort with sign flip; `a . a -> 0`).
- **Matrix / Vector multiplication:** When both operands are `Value::Matrix` (or row/col vectors), compute exact matrix product via `crate::matrix::bareiss::Matrix::mul`.
- **String / Array safety (SF Bug #3935):** Never error on `"a" . b`, `a . "b"`, `"a"^^-1`, or `make_array(...) . make_array(...)`; keep them cleanly as unevaluated `Value::Call(".", ...)` / `Value::Call("^^", ...)`.
- **Expansion (`expand`):** Support `expand((a + b)^^n)` for positive integer `n` (non-commutative binomial expansion preserving order: `a^^2 + a.b + b.a + b^^2`) and `expand((a + b)^^(-n))` -> `(expand((a + b)^^n))^^(-1)`, plus `expand` distributing `.` over `+`/`-`.
- **Display & Equality:**
  - Ensure `string(a . b)` formats with `" . "` (and `"\"a\" . b"` for strings), `string(a^^2)` formats as `"a^^2"`.
  - In `is(equal(lhs, rhs))`, compare non-commutative expressions structurally (never equate `a . b` with `b . a` unless `commutative`, never equate `a . a` with `a * a` or `a^^2` with `a^2`, and when `dotexptsimp: false`, `is(equal(a . a, a^^2))` returns `unknown`!).

#### Task 2: Wire into `sym-core/src/eval/control.rs` & `eval/builtins.rs`
- Replace lines 1683–1688 and 1847–1852 in `eval/control.rs` so `BinOp::Dot` and `BinOp::NCExpt` call `crate::matrix::dot::eval_dot(env, l, r)` and `crate::matrix::dot::eval_ncpow(env, l, r)`.
- Initialize default dot flags in `eval/env.rs` (`dotassoc=true`, `dotexptsimp=true`, `dotconstrules=true`, `dot1simp=true`, `dotdistrib=false`, `dotscrules=false`, `dotident=1`), and support `reset(dotident)`.

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_dot.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
```
**Pass Criterion:** `rtest_dot.mac` >= 75% (>= 54/72).

---

### Batch F09.5 — Matrix Decompositions, Eigenvalues & Matrix Builtins

**Upstream References:** `References/maxima-5.50.0/src/matrix.lisp`, `src/mat.lisp`, `src/newdet.lisp`, `src/newinv.lisp`, `share/matrix/eigen.mac`, `share/linearalgebra/`

#### Task 1: New Module `sym-core/src/matrix/decomp.rs`
Build on `crate::matrix::bareiss::Matrix` (polling `crate::cancel::is_cancelled()` in all elimination loops):
- `echelon(m: &Matrix) -> Matrix`: row echelon form (each pivot normalized to `1`, zeros below).
- `triangularize(m: &Matrix) -> Matrix`: fraction-free upper-triangular form (Bareiss elimination).
- `rank(m: &Matrix) -> usize`: count of non-zero rows in `echelon(m)` (using `ratsimp` zero-test).
- `nullspace(m: &Matrix) -> Vec<Vec<Expr>>`: basis vectors for $\ker(A)$ from RREF free columns.
- `columnspace(m: &Matrix) -> Vec<Vec<Expr>>`: pivot columns of original `m` corresponding to pivot columns of `echelon(m)`.
- `lu_factor(m: &Matrix) -> Result<(Matrix, Matrix, Vec<usize>), MatrixError>`: PA = LU with partial pivoting.
- `cholesky(m: &Matrix) -> Result<Matrix, MatrixError>`: lower-triangular $L$ with $L L^T = A$ (symbolic `sqrt` for positive-definite symmetric matrices).
- `gramschmidt(vecs: &[Vec<Expr>]) -> Vec<Vec<Expr>>`: orthogonalized basis (matching Maxima `eigen.mac` unnormalized orthogonal vectors).
- Structural helpers: `submatrix`, `addrow`, `addcol`, `col`, `row`, `setelmx`, `ident`, `zeromatrix`, `ematrix`, `invert` (via Bareiss/adjugate), `adjoint`.

#### Task 2: New Module `sym-core/src/matrix/eigen.rs`
- `charpoly(m: &Matrix, var: &str) -> Result<Expr, MatrixError>`: $\det(A - \lambda I)$ (matching Maxima's `charpoly` sign convention `determinant(A - var * ident(n))`).
- `eigenvalues(m: &Matrix) -> Result<(Vec<Expr>, Vec<usize>), MatrixError>`: solve `charpoly(m, "__lam") = 0` via `solve::alg::solve_polynomial`, returning `[vals, multiplicities]`.
- `eigenvectors(m: &Matrix) -> Result<(Vec<Expr>, Vec<usize>, Vec<Vec<Vec<Expr>>>), MatrixError>`: for each distinct eigenvalue $\lambda_i$, compute `nullspace(A - \lambda_i I)`.
- `similaritytransform(m: &Matrix)`: diagonalization `P, P^-1` when geometric multiplicities sum to $n$.
- `matrixexp(m: &Matrix, t: &Expr) -> Result<Matrix, MatrixError>`:
  - For diagonalizable matrices: $P \operatorname{diag}(e^{\lambda_i t}) P^{-1}$.
  - For non-diagonalizable $2\times 2$ / $3\times 3$ matrices: Putzer's algorithm / Jordan decomposition $e^{\lambda t} \sum_{k=0}^{m-1} \frac{t^k}{k!} (A - \lambda I)^k$.

#### Task 3: Wire All Matrix Builtins & Re-Exports
- Export `pub mod decomp; pub mod eigen; pub mod dot;` in `sym-core/src/matrix/mod.rs` (gated by `#[cfg(feature = "matrix")]`).
- Wire all 25 matrix builtins (`echelon`, `triangularize`, `rank`, `nullspace`, `columnspace`, `lu_factor`, `cholesky`, `eigenvalues`, `eigenvectors`, `similaritytransform`, `gramschmidt`, `matrixexp`, `submatrix`, `addrow`, `addcol`, `invert`, `charpoly`, `adjoint`, `transpose`, `ident`, `zeromatrix`, `ematrix`, `col`, `row`, `setelmx`) in `sym-core/src/eval/builtins.rs`.
- Re-export public F09 APIs in `maxima-rs/src/prelude.rs` under matching `#[cfg(feature = "...")]` gates.
- Add comprehensive residual-verification tests in `tests/integration/matrix_fidelity.rs` (`A = P L U`, `A = L L^T`, `A v = \lambda v`, `rank + nullity = n`, `A * invert(A) = I`, `diff(matrixexp(A, t), t) = A * matrixexp(A, t)`).

#### Verification (PowerShell)
```powershell
cargo test -p maxima-tests --all-features --test matrix_fidelity --test matrix_bareiss
$env:SUITE="rtest8.mac"; cargo test --test golden_parity phase_f09_parity_gates -- --nocapture
```
**Pass Criterion:** `matrix_fidelity` & `matrix_bareiss` 100% PASS, `rtest8.mac` >= 70%.

---

### Batch F09.6 — Full Multi-Gate Verification (`G-F03`–`G-F09`), CI Hygiene & Closure

Run **every** command below; all must exit `0`:

```powershell
# 1. Formatting, strict lints & WebUI hygiene
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
Get-ChildItem maxima-web\static\js\*.js | ForEach-Object { node --check $_.FullName; if ($LASTEXITCODE -ne 0) { exit 1 } }
python3 scripts/verify_css_classes.py

# 2. Feature-flag isolation builds (zero warnings)
cargo build --workspace --all-features
cargo build --workspace --no-default-features
foreach ($feat in @("solve", "matrix", "transform", "eval", "bfloat", "specfn", "assume", "poly")) {
    cargo build -p sym-core --no-default-features --features $feat
    if ($LASTEXITCODE -ne 0) { exit 1 }
    cargo build -p maxima-rs --no-default-features --features $feat
    if ($LASTEXITCODE -ne 0) { exit 1 }
}

# 3. Full unit, doctest, and integration suites
cargo test --workspace --all-features --lib
cargo test -p sym-core --all-features --doc
cargo test -p maxima-tests --all-features --test solvers_alg --test solvers_ode --test matrix_fidelity --test matrix_bareiss --test transform_laplace --test limits

# 4. Full prior-gate + F09 gate regression sweep (G-F03 through G-F09)
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test golden_parity phase_f07_parity_gates -- --nocapture
cargo test --test golden_parity phase_f08_parity_gates -- --nocapture
cargo test --test golden_parity phase_f09_parity_gates -- --nocapture

# 5. Regenerate PARITY_SCOREBOARD.md (ONLY when all gates G-F03..G-F09 are green)
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
```

Once all checks exit `0`:
1. Update `AGENTS.md` Section 1 to mark `G-F09` (**7/7**) as **closed** and advance the active workstream to `docs/instructions/further_plan-10.md` (Phase F10).
2. Update `README.md` parity summary strictly from the regenerated `docs/audits/PARITY_SCOREBOARD.md`.
3. Save this guide to `docs/instructions/G-F09-instructions.md`, commit, and push to `origin/main`.
