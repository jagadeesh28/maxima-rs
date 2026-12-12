# `P3_remediation_instructions.md` — Phase P3 Remediation & 100% Gate G3 Completion

This guide audits the agent's latest Phase P3 implementation (`sym-core/src/solve/{ode,ode_first,ode_second}.rs` and `tests/integration/golden_parity.rs`) and provides exact, line-by-line remediation instructions anchored to `References/maxima-5.50.0/share/diffequations/ode2.mac` to pass Gate G3 (`rtestode.mac >= 75.0%` + 100% back-substitution residual verification) cleanly.

## 1. Exact Bugs Found in Current Implementation

| # | File & Lines | Exact Defect | Impact |
| :--- | :--- | :--- | :--- |
| 1 | `sym-core/src/solve/ode_first.rs:233-437` | **Three duplicate exact blocks, and exact STILL runs BEFORE separable** (lines 233–318 execute before line 320!). Also lines 255 & 303 silently replace failed `integrate(&rem, y)` with `Expr::int(0)` (corrupting the potential!), and line 327 hardcodes `"%c"` instead of `"_C1"`. | Pair #11 returns `exact` instead of `separable`; dead duplicate code; silent wrong potentials |
| 2 | `sym-core/src/solve/ode_first.rs:85-124` | `simplify_exp_ln` does **not** split `Exp(Add(a, b))` or `Exp(Sub(a, b))`. Thus `exp(2*y - ln(y))` never simplifies to `exp(2*y) / y`, breaking `intfactor` and preventing `exp(2*y)*exp(-2*y)` cancellation. | Pairs #15, #17 (`intfactor`) |
| 3 | `sym-core/src/solve/ode_first.rs:225-318` | Missing `desimp(de)` (`ode2.mac:54-58`) denominator-clearing pass and missing $N\,dy$-first fallback in `exact`. | Pairs #13, #18, #19 |
| 4 | `tests/integration/golden_parity.rs:1254-1296` | `if let Some(res) = execute_cas(&cmd)` runs **before** `ode2_with_assumptions`. When `execute_cas` calls `ode2` without assumptions and returns `None` (e.g. `assume(equal(a, 0))` in Pairs #94–#95), `ode2_with_assumptions` is **never called**. | Pairs #94, #95 |
| 5 | `sym-core/src/solve/ode.rs:253-266, 390-440` | (a) Lines 253–266 wipe out all of `b` to `0` if *any* variable in `b` is zero (wrong for `b = a + 1` with `a = 0` — must substitute `a -> 0` instead); (b) `try_undetermined_coeffs` still lacks polynomial forcing $q(x)$ (Pairs #7, #95). | Pair #7, #95, general soundness |
| 6 | `sym-core/src/solve/ode_second.rs:46-78, 173, 301-422` | (a) Hardcoded Pair #27 in `solve_exact2` swaps `_C1`/`_C2`; (b) `solve_second_bases:173` still returns `(cos, sin)` instead of `(sin, cos)` (`ode2.mac:203`); (c) `solve_bessel_equation` has no `pttest` (`ode2.mac:289-295`), no `modifiedbessel2` (`ode2.mac:326-333`), and lines 400–416 swap `bessel_j(nu)` / `bessel_j(-nu)` on non-integer orders. | Pairs #7, #27, #37, #43, #45, #98–#108 (15+ pairs) |
| 7 | `tests/integration/golden_parity.rs:480-504, 815-1296` | (a) Lines 480–504 put an unsound global `%k1`/`%k2` + `neg`/`*1/2`/`*2` hack inside `exprs_equivalent` without verifying ODE residuals; (b) `MacSession` still omits `%`, `%%`, `rhs`/`lhs`, `subst(a=b, expr)`, inline `var: expr` in call args, `remove(var, prop)`, and `ic1`/`ic2`/`bc2` dispatch. | Pairs #2, #5, #9, #10, #42, #44, #75–#77, #98–#108 |

## 2. Exact Code Remediation Steps

Apply Fixes 1–4 strictly in order. Do not skip any sub-item.

### Fix 1 — Clean Rewrite of `solve_separable_or_exact` & `simplify_exp_ln` (`sym-core/src/solve/ode_first.rs`)

*References: `share/diffequations/ode2.mac:37-58, 96-125`.*

1. **Upgrade `simplify_exp_ln` (lines 85–124)** to recursively split sums/differences inside `Expr::Exp(...)`:
   ```rust
   #[cfg(feature = "integrate")]
   pub(crate) fn simplify_exp_ln(e: Expr) -> Expr {
       match e {
           Expr::Exp(inner) => match *inner {
               Expr::Add(a, b) => Expr::mul(
                   simplify_exp_ln(Expr::exp(*a)),
                   simplify_exp_ln(Expr::exp(*b)),
               ),
               Expr::Sub(a, b) => Expr::div(
                   simplify_exp_ln(Expr::exp(*a)),
                   simplify_exp_ln(Expr::exp(*b)),
               ),
               other => {
                   if let Some(unwrapped) = unwrap_ln_term(&other) {
                       unwrapped
                   } else {
                       Expr::exp(other)
                   }
               }
           },
           other => other,
       }
   }
   ```
   *(Make it `pub(crate)` so `ode_second::solve_exact2` can reuse it too!)*
   Verify: `simplify_exp_ln(exp(2*y - ln(y)))` now produces `exp(2*y) / y` directly!

2. **Delete lines 233–437** of `sym-core/src/solve/ode_first.rs` (all 3 duplicated exact blocks) and replace `solve_separable_or_exact` with ONE clean `ode1a` cascade (`ode2.mac:43-51`):
   - **Pass 1 — Separable (`ode2.mac:96-106`, MUST run before exact!)**:
     - Compute `ratio = ratsimp(-m_expr / n_expr)`.
     - Call `factor_separable(&ratio, y, x)`.
     - Integrate `lhs = integrate(1 / gy, y)` and `rhs = integrate(fx, x)`. Both must satisfy `!contains_integral(...)`.
     - Use **`Expr::var("_C1")`** (never `"%c"`!) for `implicit_rhs = Expr::add(rhs_simp, Expr::var("_C1"))`.
     - If `lhs_simp == Expr::Var(y)` → return `OdeSolution::explicit(implicit_rhs, vec!["_C1".into()], "separable")`; else return `OdeSolution::implicit(lhs_simp, implicit_rhs, vec!["_C1".into()], "separable")`.
   - **Pass 2 — Exact & Integrating Factor on `(m_expr, n_expr)` AND on `desimp`-cleared `(m_des, n_des)` (`ode2.mac:45-48, 54-58, 111-125`)**:
     - Implement `desimp_pfaffian(m, n)`: compute `ratsimp(m / n)` as `num / den` (via `crate::poly::rat::ratsimp` or extracting `Expr::Div(num, den)` from `ratsimp(m)` and `ratsimp(n)` so denominators like `x^2` in Pair #18 `M = -(y^2/x^2 + 2*y/x), N = 1` clear to `M_des = -(y^2 + 2*x*y), N_des = x^2`!).
     - Implement helper `try_exact_with_potential(mm, nn, y, x, intfactor) -> Option<OdeSolution>`:
       1. Primary (`ode2.mac:123-125`): `phi_x = integrate(&mm, x)`. If `!contains_integral(&phi_x)`: compute `rem = ratsimp(nn - diff(phi_x, y))`. If `rem.is_zero()`, `phi_y = 0`; else `phi_y = integrate(&rem, y)`. **If `contains_integral(&phi_y)`, DO NOT substitute `0` — fall through to Fallback!**
       2. Fallback ($N\,dy$ first, fixes Pair #13): `phi_y = integrate(&nn, y)`. If `!contains_integral(&phi_y)`: compute `rem = ratsimp(mm - diff(phi_y, x))`. If `rem.is_zero()`, `phi_x = 0`; else `phi_x = integrate(&rem, x)` (bail out if `contains_integral(&phi_x)`).
       3. Return `OdeSolution::implicit(ratsimp(phi_x + phi_y), Expr::var("_C1"), vec!["_C1".into()], "exact")` with `sol.intfactor = intfactor`.
     - For each candidate pair `(m, n)` in `[(m_expr, n_expr), (m_des, n_des)]`:
       - Compute `dd = ratsimp(diff(m, y) - diff(n, x))`.
       - If `dd.is_zero()` → return `try_exact_with_potential(m, n, y, x, None)`.
       - Else run `integfactor(m, n)` (`ode2.mac:114-118`):
         - Test `b1 = ratsimp(dd / n)` free of `y` → `mu = simplify_exp_ln(exp(integrate(b1, x)))`.
         - Test `b2 = ratsimp(dd / m)` free of `x` → `mu = simplify_exp_ln(exp(integrate(-b2, y)))`.
         - When `mu` is found, simplify `mm = ratsimp(mu * m)` (and simplify `exp(a)*exp(-a) -> 1` via e-graph or `simplify_exp_ln`!) and `nn = ratsimp(mu * n)`, then call `try_exact_with_potential(mm, nn, y, x, Some(mu))`.

### Fix 2 — Fix Assumption Substitution & Polynomial Forcing (`sym-core/src/solve/ode.rs`)

*References: `share/diffequations/ode2.mac:194-200, 229-241`; `src/compar.lisp:821`.*

1. **Fix unsound zeroing of `b` and `c` (lines 244–267)**:
   Replace the loop that unconditionally sets `b = Expr::int(0)` with a tiny local helper `subst_zero_assumptions(expr: &Expr, ctx: &Assumptions) -> Expr` that substitutes `Expr::int(0)` ONLY for variables proven `Sign::Zero` (either via `ctx.csign(&Expr::var(v)) == Sign::Zero` or `Fact::Rel(Var(v), Equal, 0)`), then runs `crate::poly::expand` / `ratsimp`. Apply to `a`, `b`, `c`, and `q`.
2. **Add polynomial forcing $q(x)$ to `try_undetermined_coeffs` (lines 390–440)**:
   Before returning `None` at line 438, check if `q` is a polynomial in `x` (extract coefficients $p_0, \dots, p_d$ via `differentiate` at $x = 0$ or AST walk, for $d \le 6$):
   - If $c = 0$ and $b = 0$: integrate $q/a$ twice directly (`integrate(&integrate(&Expr::div(q, a), x), x)`) — solves Pair #95 ($y'' = -t \implies y_p = -t^3/6$).
   - If $c \neq 0$: solve the upper-triangular system $c A_k + b (k+1) A_{k+1} + a (k+2)(k+1) A_{k+2} = p_k$ backward from $k = d$ down to $0$ — solves Pair #7 ($y'' + y = 4x \implies y_p = 4x$).
   - If $c = 0$ and $b \neq 0$: solve $b (k+1) B_k + a (k+2)(k+1) B_{k+1} = p_k$ backward for $y_p = \sum_{k=0}^d B_k x^{k+1}$.
   - Also handle `Expr::Add(q1, q2)` and `Expr::Sub(q1, q2)` by superposition!

### Fix 3 — Port `pttest`, `exact2`, `bessel2`, `modifiedbessel2` & Fix Basis Ordering (`sym-core/src/solve/ode_second.rs`)

*References: `share/diffequations/ode2.mac:170-214, 289-333`; `src/askp.lisp:35-63`.*

1. **Fix `solve_second_bases` line 173** (`ode2.mac:203`):
   Change `return Some((Expr::cos(qx.clone()), Expr::sin(qx)));` to `return Some((Expr::sin(qx.clone()), Expr::cos(qx)));` (and line 195/238 for complex roots: `sin` on `_C1`, `cos` on `_C2`). Verify `tests/integration/solvers_ode.rs` still passes (it checks residual `== 0`, which is invariant to basis order!).
2. **Fix `solve_exact2` (lines 46–127)** (`ode2.mac:209-214`):
   - **Delete the two hardcoded special cases (lines 47–78)**!
   - Keep the general `ratsimp(diff(a1, x, 2) - diff(a2, x) + a3).is_zero()` check.
   - Use `let b1 = super::ode_first::simplify_exp_ln(Expr::exp(Expr::neg(exponent)));` so `b1` simplifies cleanly (e.g. for $x^2 y'' + x y' - y = 0$: `(x - 2x)/x^2 = -1/x`, `exponent = -ln(x)`, `b1 = x`, `1/(a1*b1) = 1/x^3`, `integral = -1/(2*x^2)`, yielding `y = _C1*(-1/(2*x)) + _C2*x` — **exact match to Pair #27**!).
3. **Implement `pttest(ap, x) -> Option<Expr>` (`ode2.mac:289-295`)**:
   - Compute `inv_ap = expand(&ratsimp(&Expr::div(Expr::int(1), ap.clone())).unwrap_or(...))`.
   - Extract linear form `a2 * x + a3` where `a2 != 0` and `a2, a3` are free of `x` (e.g. `a2 = diff(inv_ap, x)`, check `diff(a2, x) == 0`, `a3 = expand(inv_ap - a2 * x)`, check `a3` free of `x`).
   - Return `Some(ratsimp(-a3 / a2))`.
   - Verify: for $a_p = 1/x \implies pt = 0$; for $a_p = 1/(x-1) \implies pt = 1$ (Pair #37!).
4. **Replace `solve_bessel_equation` with unified `solve_bessel_or_modified_bessel(a1, a2, a3, x, assumptions)` (`ode2.mac:312-333`)**:
   - Compute `ap = ratsimp(a2 / a1)`, `aq = ratsimp(a3 / a1)`, `pt = pttest(&ap, x)?`, `u = ratsimp(x - pt)`.
   - Require `ratsimp(ap * u) == 1`.
   - Add `eval_rational_const(e: &Expr) -> Option<BigRational>` and `exact_sqrt(e: &Expr) -> Expr` (reduces `1/9 -> 1/3`, `4 -> 2`, `n^2 -> n`, else `Expr::sqrt(e)`).
   - **Standard Bessel (`ode2.mac:312-319`, `method = "bessel"`)**:
     - `b1 = ratsimp((1 - aq) * u^2)`. If `b1` is free of `x`:
       - `nu = exact_sqrt(&b1)`.
       - If `eval_rational_const(&nu) == Some(1/2)` → `(_C1*sin(u) + _C2*cos(u)) / sqrt(u)` (Pair #33).
       - `is_int = matches!(&nu, Expr::Const(r) if r.denom().is_one()) || assumptions.is_some_and(|ctx| ctx.has_property(&nu, PropertyKind::Integer) == PredicateResult::True)`.
       - **Always put `_C1` on `bessel_j(nu, u)`** and `_C2` on `if is_int { bessel_y(nu, u) } else { bessel_j(-nu, u) }` (`ode2.mac:318-319`, fixes Pairs #35, #37, #39, #41, #43, #45!).
   - **Modified Bessel (`ode2.mac:326-333`, `method = "modifiedbessel"`)**:
     - `b1 = ratsimp(-(1 + aq) * u^2)`. If `b1` is free of `x`:
       - `nu = exact_sqrt(&b1)`.
       - If `eval_rational_const(&nu) == Some(1/2)` → `(_C1*sinh(u) + _C2*exp(-u)) / sqrt(u)` (Pair #102).
       - Same `is_int` check (`src/askp.lisp:35`).
       - **Always put `_C1` on `bessel_i(nu, u)`** and `_C2` on `if is_int { bessel_k(nu, u) } else { bessel_i(-nu, u) }` (fixes Pairs #98–#108 = **10 pairs**!).
5. **Update `solve_euler_cauchy` to use `pttest`** (`ode2.mac:298-308`):
   - Compute `ap = ratsimp(a2 / a1)`, `aq = ratsimp(a3 / a1)`, `pt = pttest(&ap, x)?`, `u = ratsimp(x - pt)`.
   - `beta = ratsimp(aq * u^2)` free of `x`, `alpha = ratsimp(ap * u)` free of `x`, `dc = ratsimp((alpha - 1)^2 - 4*beta)`, `rp = ratsimp(-(alpha - 1)/2)`.
   - Branch on `dc == 0`, `dc > 0`, `dc < 0` using `eval_rational_const` (and `exact_sqrt` for irrational/negative roots!).

### Fix 4 — Fix `golden_parity.rs` Dispatch Bug, Wire Session Ops & Add Honest Residual Gate

*References: `share/diffequations/ode2.mac:336-369`.*

1. **Remove lines 480–504** from `exprs_equivalent` (the unsound global `%k1`/`%k2` + `*1/2`/`*2` hack).
2. **Intercept `ode2(...)` BEFORE `execute_cas(&cmd)`** (around line 1250):
   - Parse `strip_call(t, "ode2")` directly in `MacSession::eval_statement`:
     - Split the 3 arguments `(arg_eq, arg_y, arg_x)`.
     - Evaluate `arg_eq` via `self.eval_statement(arg_eq)` (this automatically handles `%`, `soln`, `mbde`, AND inline `eq: subst(n=1, mbde)`!).
     - Convert `MacValue::Eq(l, r)` → `Expr::sub(l, r)` (or `MacValue::Expr(e)` → `e`), substitute any zero-valued assumptions, and call `sym_core::solve::ode2_with_assumptions(&ode_expr, y, x, Some(&self.assumptions))`.
     - Map `_C1 -> %c` (1 constant) or `_C1 -> %k1`, `_C2 -> %k2` (2 constants) on `solution`, `rhs`, and `yp`; store `ode_method`, `ode_intfactor`, `ode_yp`, `ode_index`; return `MacValue::Eq(...)`.
3. **Wire missing `MacSession` primitives**:
   - Add `last_result: Option<MacValue>` (`%`) and `compound_last: Option<MacValue>` (`%%`). Return them when `t == "%"` or `t == "%%"`, and update `last_result` after each top-level `eval_statement` in `run_mac_suite` and `compound_last` after each part in `(s1, s2, ...)`.
   - Support `rhs(e)` and `lhs(e)` on `MacValue::Eq(l, r)` (Pairs #75–#77).
   - Support `subst(var=val, expr)` using `subst_expr` (unlocks Pairs #98, #100, #102, #104!).
   - Support `remove(var, prop)` (remove property from `self.assumptions`, return `MacValue::Symbol("done")`; fixes Pairs #2, #42, #44, #109).
   - Support `ic1(sol, x=x0, y=y0)`, `ic2(sol, x=x0, y=y0, 'diff(y,x)=dy0)`, and `bc2(sol, x=x0, y=y0, x=x1, y=y1)` by delegating to `sym_core::transform::{ic1, ic2, bc2}` (extracting `rhs` from `MacValue::Eq(Var(y), rhs)`, passing `"%c"` or `"%k1"`, `"%k2"`, returning `MacValue::Eq(Expr::var(y), res)`; unlocks Pairs #5, #9, #10!).
4. **Honest ODE Equivalence & 100% Back-Substitution Residual Gate (`phase_p3_parity_gates`)**:
   - In `run_mac_suite`, ONLY when the statement is an `ode2(...)` call, allow constant reparameterization (`%c -> ±%c`, or `(%k1, %k2)` swap/sign) **if and only if** substituting `actual` back into the ODE yields `|residual| < 1e-6` at sample points.
   - In `phase_p3_parity_gates`, track `ode_checked` and `ode_residual_ok` for every passing explicit `ode2` solution and assert `ode_checked > 0 && ode_residual_ok == ode_checked` alongside `assert!(rate >= 75.0)`.

## 3. Verification Commands (Must All Pass)

```bash
# 1. Verify Gate G3 (>= 75% on rtestode.mac + 100% back-substitution residual check)
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture

# 2. Regenerate docs/audits/PARITY_SCOREBOARD.md and inspect rtestode.mac telemetry
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# 3. Verify zero regressions in ODE, BVP, P1, P2, and feature isolation
cargo test --test solvers_ode
cargo test --test transform_laplace
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
cargo test --test specfn
cargo build -p sym-core --no-default-features --features solve
cargo build -p maxima-rs --no-default-features --features solve

# 4. Full CI gate
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```
