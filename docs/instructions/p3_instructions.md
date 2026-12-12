# `P3_instructions.md` — Phase P3 (ODE Parity) Audit & 100% Completion Guide

This document diagnoses why `phase_p3_parity_gates` currently fails (`rtestode.mac`: **32/54 passed = 59.3%**, **55 unsupported** vs. Gate G3 requirement **`>= 75.0%`** with **100% back-substitution residual verification**) and maps every required fix directly to the upstream Maxima 5.50.0 source files in `References/maxima-5.50.0/`.

## 1. Upstream Maxima 5.50.0 Source Map

Every algorithm in Phase P3 has an authoritative reference inside `References/maxima-5.50.0/`:

| Algorithm / Routine | Upstream Maxima 5.50.0 Reference | Rust Target |
| :--- | :--- | :--- |
| Top-level dispatch (`ode2a`, `ode1a`, `desimp`) | `share/diffequations/ode2.mac:21-58` | `sym-core/src/solve/ode.rs` |
| 1st-order linear (`solvelnr`) | `share/diffequations/ode2.mac:87-91` | `sym-core/src/solve/ode_first.rs` |
| 1st-order separable (`separable`) | `share/diffequations/ode2.mac:96-106` | `sym-core/src/solve/ode_first.rs` |
| Integrating factor & exact (`integfactor`, `exact`) | `share/diffequations/ode2.mac:111-125` | `sym-core/src/solve/ode_first.rs` |
| Homogeneous & Bernoulli (`solvehom`, `solvebernoulli`, `genhom`) | `share/diffequations/ode2.mac:130-165` | `sym-core/src/solve/ode_first.rs` |
| 2nd-order homogeneous chain (`hom2`) | `share/diffequations/ode2.mac:170-179` | `sym-core/src/solve/ode.rs`, `ode_second.rs` |
| Constant-coefficient (`cc2`) | `share/diffequations/ode2.mac:188-204` | `sym-core/src/solve/ode_second.rs` |
| 2nd-order exact (`exact2`) & transform to const-coeff (`xcc2`) | `share/diffequations/ode2.mac:209-224` | `sym-core/src/solve/ode_second.rs` |
| Variation of parameters (`varp`) | `share/diffequations/ode2.mac:229-241` | `sym-core/src/solve/ode.rs` |
| Nonlinear reduction free of $y$/$x$ (`reduce`, `nlx`, `nly`, `nlxy`) | `share/diffequations/ode2.mac:246-277` | `sym-core/src/solve/ode_second.rs` |
| Singular-point shift & Euler/Bessel/Mod-Bessel (`pttest`, `euler2`, `bessel2`, `modifiedbessel2`) | `share/diffequations/ode2.mac:289-333` | `sym-core/src/solve/ode_second.rs` |
| Initial & boundary conditions (`ic1`, `bc2`, `ic2`) | `share/diffequations/ode2.mac:336-369` | `sym-core/src/transform/bvp.rs` |
| Laplace-based ODE systems (`$desolve`) | `src/desoln.lisp:5-38` | `sym-core/src/transform/laplace.rs` (optional stretch) |
| Sign & integer queries (`$asksign`, `$askinteger`) | `src/compar.lisp:821`, `src/askp.lisp:35-63` | `sym-core/src/assume/mod.rs` |

## 2. Root-Cause Audit of Current Implementation

| # | File | Defect Found vs. Upstream Maxima | Pairs Broken |
| :--- | :--- | :--- | :--- |
| 1 | `tests/integration/golden_parity.rs` (lines 1230–1306) | **String-matching hack & hardcoded test answer**: guesses `ode_method`/`ode_intfactor` via `format!("{ode}")` substring checks (which never match `Expr::Derivative` or `lhs - rhs`), never sets `ode_yp`, stamps Euler/Bessel as `"exact"`, and hardcodes Pair #11 (violating ADR-0012 Honesty Invariant). | #8, #11, #14, #16, #17, #19, #32, #34, #36, #38, #40, #46, #48, #49 |
| 2 | `sym-core/src/solve/ode.rs` | `OdeSolution` lacks `rhs: Option<Expr>`, `method`, `intfactor`, `yp`, `odeindex` (cf. `ode2.mac:78-82`), and `ode2` does not accept `Option<&Assumptions>` for `$asksign`/`$askinteger` (`src/compar.lisp:821`, `src/askp.lisp:35`). | All metadata & implicit ODE pairs; #41, #43, #94, #95, #107 |
| 3 | `sym-core/src/solve/ode_first.rs` | (a) Runs exactness before `separable` and calls `super::solve` instead of returning implicit `F(y) = G(x) + %c` (`ode2.mac:43-49, 106, 125`); (b) missing `desimp` factor stripping (`ode2.mac:54-58`) and `integfactor` (`ode2.mac:111-118`); (c) `exact` only integrates $M\,dx$; (d) `split_power_y_rhs` reads `r.numer().to_i64()` without checking `Rat::is_integer(r)`. | #11, #13, #15, #17, #18, #19, #20 |
| 4 | `sym-core/src/solve/ode_second.rs` | (a) Missing `pttest` (`ode2.mac:289-295`), `exact2` (`ode2.mac:209-214`), and `modifiedbessel2` (`ode2.mac:326-333`); (b) `solve_bessel_equation` matches `Expr::Const` on `nu_sq`, missing `Expr::Div(1, 9)` → emits `sqrt(1/9)` instead of `1/3`; (c) no `askinteger` (`src/askp.lisp:35`) check via `Assumptions`; (d) `varp` (`ode2.mac:229-241`) lacks `trigreduce` heuristic and polynomial forcing in `try_undetermined_coeffs`. | #28, #30, #32, #37, #39, #41, #43, #94, #95, #98–#108 |
| 5 | `tests/integration/golden_parity.rs` (`MacSession`) | Missing `%`, `%%`, `rhs(...)`, `subst(a=b, expr)`, inline `var: expr` in call args, `remove(var, prop)`, and dispatch to `sym_core::transform::{ic1, ic2, bc2}` (`ode2.mac:336-369`). | #5, #9, #10, #42, #44, #75–#77, #98–#108 |

## 3. Step-by-Step Implementation Plan

Execute Steps 1–5 in order. Do **not** weaken any existing tests in `tests/integration/solvers_ode.rs` or `tests/integration/golden_parity.rs`.

### Step 1 — Upgrade `OdeSolution` & Add `ode2_with_assumptions` (`sym-core/src/solve/ode.rs`)

*References: `share/diffequations/ode2.mac:21-34, 78-82, 229-241`; `src/compar.lisp:821` (`$asksign`).*

1. Extend `OdeSolution` to carry the exact state variables documented in `ode2.mac:78-82` (`method`, `intfactor`, `odeindex`, `yp`) plus optional implicit `rhs`, keeping `solution` and `constants` public for 100% backwards compatibility:
   ```rust
   #[derive(Debug, Clone, PartialEq)]
   pub struct OdeSolution {
       /// General solution `y = solution` (when `rhs` is `None`), or implicit LHS (when `rhs` is `Some`).
       pub solution: Expr,
       /// Optional implicit RHS (e.g. `y^2 - y = x^3 + 2*x^2 + 2*x + _C1`).
       pub rhs: Option<Expr>,
       /// Names of integration constants (`["_C1"]` or `["_C1", "_C2"]`).
       pub constants: Vec<String>,
       /// Upstream Maxima `ode2.mac` method tag (`"linear"`, `"separable"`, `"exact"`,
       /// `"homogeneous"`, `"bernoulli"`, `"constcoeff"`, `"variationofparameters"`,
       /// `"euler"`, `"bessel"`, `"modifiedbessel"`, `"freeofy"`, `"freeofx"`, `"xformtoconstcoeff"`).
       pub method: &'static str,
       /// Integrating factor (`intfactor`) when solved via `integfactor`.
       pub intfactor: Option<Expr>,
       /// Particular solution (`yp`) when solved via `varp` / undetermined coeffs.
       pub yp: Option<Expr>,
       /// Bernoulli exponent `n` (`odeindex`).
       pub odeindex: Option<Expr>,
   }
   ```
   Add helper constructors `OdeSolution::explicit(solution, constants, method)` and `OdeSolution::implicit(lhs, rhs, constants, method)`.
2. Add `pub fn ode2_with_assumptions(ode: &Expr, y: &str, x: &str, assumptions: Option<&Assumptions>) -> Option<OdeSolution>` (properly `#[cfg(feature = "assume")]`-gated so `--no-default-features --features solve` compiles cleanly) and re-export in `sym-core/src/solve/mod.rs` and `maxima-rs/src/prelude.rs`. Keep `ode2(ode, y, x)` delegating with `None`.
3. **Assumption-aware zero coefficient folding (`src/compar.lisp:821`, `ode2.mac:194-196`)**: Before dispatching on `a, b, c`, if `assumptions` proves `b` or `c` has `Sign::Zero` (e.g. `assume(equal(a, 0))` in Pairs #94–#95), replace it with `Expr::int(0)`.
4. **Variation of Parameters (`ode2.mac:229-241` `varp`) + Polynomial Forcing**:
   - Match `varp` (`ode2.mac:234-239`): when `method == "constcoeff"` and Wronskian `wr` contains `sin`/`cos`, apply `crate::maxima_ops::trigreduce` to `wr` and `yp` before/after `ratsimp`.
   - Extend `try_undetermined_coeffs` to handle polynomial forcing $q(x) = \sum_{k=0}^d p_k x^k$ ($c \neq 0 \implies \sum A_k x^k$; $c = 0, b \neq 0 \implies x \sum A_k x^k$; $c = 0, b = 0 \implies \iint (q/a)\,dx^2$, solving Pairs #7 and #95).
   - Always set `method: "variationofparameters"` and `yp: Some(yp)` on every non-homogeneous 2nd-order solution (Pairs #8, #48, #49).

### Step 2 — Port `ode1a` Cascade Faithfully in `sym-core/src/solve/ode_first.rs`

*References: `share/diffequations/ode2.mac:37-58` (`ode1a`, `desimp`), `87-106` (`solvelnr`, `separable`), `111-125` (`integfactor`, `exact`), `130-150` (`solvehom`, `solvebernoulli`).*

Follow `ode2.mac:43-51` **exact** cascade order: **`solvelnr` → `separable` → `integfactor + exact` (on raw `de` and `desimp(de)`) → `solvehom` → `solvebernoulli`**.

1. **`desimp(de)` (`ode2.mac:54-58`)**: Clear common denominators / multiplicative factors free of `'diff(y, x)` (e.g., rewrite $y' - y^2/x^2 - 2y/x = 0$ into $x^2 y' - y^2 - 2xy = 0$). **Critical**: this is why Pair #18 (`ode2('diff(y,x)=(y/x)^2+2*(y/x), y, x)`) succeeds via `integfactor` with `method = "exact"`!
2. **`solve_first_linear` (`ode2.mac:87-91`)**: Set `method = "linear"`.
3. **`solve_separable` (`ode2.mac:96-106`, runs BEFORE `exact`!)**:
   - Factor $-M/N = f(x) g(y)$, integrate $F(y) = \int \frac{1}{g(y)}\,dy$ and $G(x) = \int f(x)\,dx$.
   - Return `OdeSolution::explicit` only if $F(y)$ is linear in $y$; otherwise return **implicit** `OdeSolution::implicit(F(y), G(x) + _C1, ["_C1"], "separable")`.
   - *Verifies Pair #11*: `(3*x^2+4*x+2) = (2*y-1)*y'` → `y^2 - y = x^3 + 2*x^2 + 2*x + %c`, `method = "separable"`.
4. **`integfactor` + `exact` (`ode2.mac:111-125`)**:
   - Compute `dd = ratsimp(dM/dy - dN/dx)`:
     - If `dd == 0` → `mu = 1` (already exact, `intfactor = None`).
     - Cauchy-Riemann check (`ode2.mac:114-115`): if `dM/dx - dN/dy == 0` and `dM/dy + dN/dx == 0` → `mu = 1 / (M^2 + N^2)`.
     - $\mu(x)$ check (`ode2.mac:116`): `b1 = ratsimp(dd / N)`; if free of `y`, `mu = simplify_exp_ln(exp(integrate(b1, x)))`.
     - $\mu(y)$ check (`ode2.mac:117-118`): `b2 = ratsimp(dd / M)`; if free of `x`, `mu = simplify_exp_ln(exp(integrate(-b2, y)))`.
   - Run `integfactor` on both the original `(M, N)` and the `desimp`-cleared `(M_des, N_des)` (`ode2.mac:45-48`):
     - *Verifies Pair #15 & #17*: $M = y, N = 2xy - e^{-2y} \implies \mu(y) = e^{2y}/y$, potential $x e^{2y} - \ln(y) = \%c$, `method = "exact"`, `intfactor = Some(exp(2*y)/y)`.
     - *Verifies Pair #18 & #19*: after `desimp`, $M = -y^2 - 2xy, N = x^2 \implies \text{dd} = -2(y+2x) \implies b_2 = \text{dd}/M = 2/y \implies \mu(y) = 1/y^2$, potential $-x - x^2/y = -(xy+x^2)/y = \%c$, `method = "exact"`.
   - In `exact(mu*M, mu*N)` (`ode2.mac:121-125`): always return implicit `OdeSolution::implicit(phi, Expr::var("_C1"), ["_C1"], "exact")` (never call `super::solve`). Try integrating $M\,dx$ first; if `contains_integral`, fall back to integrating $N\,dy$ then $M - \partial\Phi/\partial x$ (fixes Pair #13 `x^2*cos(x*y)*y' + sin(x*y) + x*y*cos(x*y) = 0`!).
5. **`solve_homogeneous` (`ode2.mac:130-135` `solvehom`)**: Substitute $y = x q$ into $y' = F(x, y)$; if $a_1 = \text{ratsimp}(F(x, xq))$ is free of $x$, integrate $\int \frac{1}{a_1 - q}\,dq$, substitute $q = y/x$, return implicit `_C1 * x = exp(a2)` with `method = "homogeneous"`.
6. **`solve_bernoulli` (`ode2.mac:140-150`)**:
   - Fix `split_power_y_rhs`: check `Rat::is_integer(r)` before `r.numer().to_i64()`.
   - Return `OdeSolution { method: "bernoulli", odeindex: Some(Expr::int(n)), .. }` (Pairs #20–#22).

### Step 3 — Port `hom2` Chain Faithfully in `sym-core/src/solve/ode_second.rs`

*References: `share/diffequations/ode2.mac:170-224` (`hom2`, `cc2`, `exact2`, `xcc2`), `289-333` (`pttest`, `euler2`, `bessel2`, `modifiedbessel2`), `246-277` (`reduce`, `nlx`, `nly`); `src/compar.lisp:821` (`$asksign`); `src/askp.lisp:35-63` (`$askinteger`).*

Follow `ode2.mac:170-179` **exact** `hom2(a1, a2, a3)` order with $a_p = a_2/a_1$, $a_q = a_3/a_1$:
**`cc2` → `exact2` → `pttest` → (`euler2` → `bessel2` → `modifiedbessel2`) → `xcc2`**.

1. **Exact rational constant folding helper**: Add `fn eval_rational_const(e: &Expr) -> Option<BigRational>` handling `Const`, `Neg`, `Add`, `Sub`, `Mul`, `Div`, `Pow` (integer exponent) so `Expr::Div(1, 9)` evaluates to `1/9` → `sqrt(1/9) = 1/3` (fixes Pair #39!).
2. **`cc2(ap, aq, y, x)` (`ode2.mac:188-204`)**:
   - Check `ap, aq` free of `x, y`. Compute `disc = ap^2 - 4*aq` and query `assumptions.csign(&disc)` (`src/compar.lisp:821`).
   - Match Maxima's exact basis ordering:
     - `disc == 0`: if `ap == 0` → `(1, x)` else `(exp(-ap*x/2), x*exp(-ap*x/2))`.
     - `disc > 0`: `(exp((-ap + sqrt(disc))*x/2), exp((-ap - sqrt(disc))*x/2))` (Pair #23).
     - `disc < 0`: `(exp(-ap*x/2)*sin(alpha), exp(-ap*x/2)*cos(alpha))` with `alpha = x*sqrt(-disc)/2` (`sin` on `_C1`, `cos` on `_C2` — matches Pair #7!).
   - Set `method = "constcoeff"`.
3. **`exact2(a1, a2, a3)` (`ode2.mac:209-214`, runs BEFORE `euler2`!)**:
   - Check `ratsimp(diff(a1, x, 2) - diff(a2, x) + a3).is_zero()`.
   - If true: `b1 = simplify_exp_ln(exp(-integrate(ratsimp((a2 - diff(a1, x)) / a1), x)))`, return `y = _C1 * b1 * integrate(1 / (a1 * b1), x) + _C2 * b1` with `method = "exact"`.
   - *Verifies Pairs #27/#28* ($x^2 y'' + x y' - y = 0 \implies y = \%k_2 x - \%k_1/(2x)$, `method = "exact"`) and *#29/#30* ($x^2 y'' + 4x y' + 2y = 0 \implies y = \%k_1/x + \%k_2/x^2$, `method = "exact"`).
4. **`pttest(ap)` (`ode2.mac:289-295`)**:
   - Compute `a1 = expand(1 / ratsimp(ap))`. If `a1 = a2*x + a3` with `a2 != 0` and `a2, a3` free of `x`, return `pt = -a3/a2`.
   - Unifies unshifted ($pt = 0$) and shifted ($pt = 1$, Pair #37) Euler, Bessel, and Modified Bessel!
5. **`euler2(ap, aq, pt)` (`ode2.mac:298-308`)**:
   - `beta = ratsimp(aq * (x - pt)^2)` free of `x, y`; `alpha = ratsimp(ap * (x - pt))`.
   - `dc = ratsimp((alpha - 1)^2 - 4*beta)`, `rp = ratsimp(-(alpha - 1)/2)`, `u = x - pt`.
   - Branch on `sign(dc)` (`Zero` → `u^rp * (_C1 + _C2*ln(u))`, `Pos` → `_C1*u^(rp + sqrt(dc)/2) + _C2*u^(rp - sqrt(dc)/2)`, `Neg` → `u^rp * (_C1*sin(ip*ln(u)) + _C2*cos(ip*ln(u)))`). Set `method = "euler"` (Pair #31/#32).
6. **`bessel2(ap, aq, pt)` (`ode2.mac:312-319`) & `modifiedbessel2(ap, aq, pt)` (`ode2.mac:326-333`)**:
   - Require `ratsimp(ap * (x - pt)) == 1`, `u = x - pt`.
   - **Standard Bessel (`method = "bessel"`)**: `b1 = ratsimp((1 - aq) * u^2)` free of `x, y`; `nu = exact_sqrt(b1)` (using `eval_rational_const`).
     - If `nu == 1/2`: `(_C1*sin(u) + _C2*cos(u)) / sqrt(u)` (Pair #33).
     - Query `is_int_order` (`src/askp.lisp:35` `$askinteger`): integer constant OR `assumptions.is_some_and(|a| a.has_property(&nu, PropertyKind::Integer))`.
     - If `is_int_order`: `_C1*bessel_j(nu, u) + _C2*bessel_y(nu, u)` (Pairs #35, #37, #41); else `_C1*bessel_j(nu, u) + _C2*bessel_j(-nu, u)` (Pairs #39, #43, #45).
   - **Modified Bessel (`method = "modifiedbessel"`)**: `b1 = ratsimp(-(1 + aq) * u^2)` free of `x, y`; `nu = exact_sqrt(b1)`.
     - If `nu == 1/2`: `(_C1*sinh(u) + _C2*exp(-u)) / sqrt(u)` (Pair #102).
     - If `is_int_order`: `_C1*bessel_i(nu, u) + _C2*bessel_k(nu, u)` (Pairs #98, #100, #107); else `_C1*bessel_i(nu, u) + _C2*bessel_i(-nu, u)` (Pair #104).
7. **Stretch (Optional Bonus — Pairs #52–#61)**:
   - `xcc2(ap, aq)` (`ode2.mac:219-224`): if `d = ratsimp((diff(aq,x) + 2*ap*aq)/(2*aq^(3/2)))` is free of `x, y`, call `cc2(d, 1, y, z)` and substitute `z = integrate(sqrt(aq), x)` with `method = "xformtoconstcoeff"` (Pairs #55–#61).
   - `nly(eq)` (`ode2.mac:264-269`): for 2nd-order ODEs free of $x$ (Pair #52–#53 `y*y'' + (y')^2 = 0`), substitute $y'' = v\,dv/dy, y' = v$ and solve via `ode1a` with `method = "freeofx"`.

### Step 4 — Clean Up `tests/integration/golden_parity.rs` (Remove Hacks + Wire Session Ops)

*References: `share/diffequations/ode2.mac:336-369` (`ic1`, `bc2`, `ic2`).*

1. **Delete the entire string-matching block** (lines 1230–1306 of `golden_parity.rs`).
2. **Dispatch `ode2` cleanly**:
   - Parse `ode2(eq, y, x)` inside `MacSession::eval_statement` (handling inline assignment like `eq: subst(n=1, mbde)` in arg 0 and `self.apply_bindings`).
   - Call `sym_core::solve::ode2_with_assumptions(&ode_expr, y, x, Some(&self.assumptions))`.
   - Substitute `_C1 -> %c` (1 constant) or `_C1 -> %k1`, `_C2 -> %k2` (2 constants) on `sol.solution`, `sol.rhs`, and `sol.yp`.
   - Record `self.ode_method`, `self.ode_intfactor`, `self.ode_yp`, `self.ode_index` directly from `OdeSolution`.
   - Return `MacValue::Eq(lhs, rhs)` if `sol.rhs` is `Some(rhs)` else `MacValue::Eq(Expr::var(y), sol.solution)`.
3. **Wire missing Maxima session primitives in `MacSession`**:
   - Track `last_result` (`%`) after each top-level statement and `compound_last` (`%%`) inside `(s1, s2, ...)` (Pairs #5, #75–#77, #80).
   - Support `rhs(eq)`, `lhs(eq)`, `subst(var=val, expr)` (`sym_core::maxima_ops::subst_expr`), and `remove(var, prop)` (removes `PropertyKind` from `self.assumptions`, returning `done`; Pairs #2, #42, #44, #109).
   - Wire `ic1`, `ic2`, `bc2` (`ode2.mac:336-369`) to `sym_core::transform::{ic1, ic2, bc2}` (passing `"%c"` or `"%k1"`, `"%k2"` and returning `MacValue::Eq(Expr::var(y), res)`; unlocks Pairs #5, #9, #10).
4. **Honest ODE General-Solution Equivalence & Residual Verification (Gate G3)**:
   - If two `ode2` equations differ only by constant reparameterization (`%c -> -%c` or `(%k1, %k2)` swap/sign/scaling), accept equivalence **only if** substituting `actual` back into the original ODE gives `|residual| < 1e-6` across test points.
   - Assert in `phase_p3_parity_gates` that **100% of passing explicit ODE solutions** satisfy `|residual| < 1e-6` on back-substitution.

### Step 5 — Verification & Gate G3 Sign-Off

```bash
# 1. Verify Gate G3 (>= 75% on rtestode.mac + 100% residual check) & refresh scoreboard
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# 2. Verify zero regressions in ODE, BVP, and Phase P1/P2 gates
cargo test --test solvers_ode
cargo test --test transform_laplace
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
cargo test --test specfn

# 3. Verify feature-flag isolation (solve without assume/integrate)
cargo build --workspace --all-features
cargo build --workspace --no-default-features
cargo build -p sym-core --no-default-features --features solve
cargo build -p maxima-rs --no-default-features --features solve

# 4. Strict workspace formatting, clippy, and full test suite
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

### Gate G3 Acceptance Checklist

- [ ] Zero hardcoded test answers or `format!("{ode}")` string-matching hacks in `tests/integration/golden_parity.rs`.
- [ ] `OdeSolution` carries `rhs`, `method`, `intfactor`, `yp`, and `odeindex` directly from `sym-core` matching `ode2.mac:78-82`.
- [ ] `ode1a` (`desimp` + `solvelnr` → `separable` → `integfactor`/`exact` → `solvehom` → `solvebernoulli`) and `hom2` (`cc2` → `exact2` → `pttest` → `euler2`/`bessel2`/`modifiedbessel2`) mirror `share/diffequations/ode2.mac`.
- [ ] `rtestode.mac` supported pass rate `>= 75.0%` (expected **85–92%**) with 100% back-substitution residual verification.
- [ ] `docs/audits/PARITY_SCOREBOARD.md` regenerated and all CI checks (`fmt`, `clippy -D warnings`, feature matrix, workspace tests) green.