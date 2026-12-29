# Gate G-F08 Remediation Plan 1 (Execution Spec for Gemini Helium High)

**Target Repository:** `maxima-rs` (commit `181fcaa`, `origin/main`)  
**Target Gate:** **G-F08 (Special Functions, Elliptic, ExpIntegral, Hypergeometric & Laplace/ILT)** + **2 G-F07 / Limits Regressions**  
**Execution Agent:** Antigravity (`Gemini Helium High`)  
**Baseline Date:** December 26, 2026

> **Scope Note:** `G-F06` (3/3) and `G-F07` (6/6) were already closed prior to commit `181fcaa`, which implemented Phase F08 core (**7/11** `G-F08` suites passing). This remediation plan closes the **2 regressions** introduced on `G-F07`/`limits.rs` during F08 work (**Batch R1.0**) and clears all **4 remaining open `G-F08` suites** (**Batches R1.1–R1.4**) to close `G-F08` cleanly (**Batch R1.5**).

## 1. Current State & Audit of Commit `181fcaa`

Verified directly against `maxima-rs.zip` (commit `181fcaa`) and the Antigravity execution trace (`9a2bc2da-bbac-416b-8fd8-3e5c44729fc1.db`, 562 steps).

| Suite / Check | Current Score | Gate | Gap | Status |
| :--- | ---: | ---: | ---: | :---: |
| `rtest_ilt.mac` | **31/31 (100.0%)** | 80% | — | PASS |
| `rtest_lambert_w.mac` | **59/61 (96.7%)** | 75% | — | PASS |
| `rtest_zeta.mac` | **30/32 (93.8%)** | 80% | — | PASS |
| `rtest_sinc.mac` | **41/48 (85.4%)** | 80% | — | PASS |
| `rtest_hstep.mac` | **51/60 (85.0%)** | 80% | — | PASS |
| `rtest_laplace.mac` | **87/112 (77.7%)** | 75% | — | PASS |
| `rtest_expintegral.mac` | **151/222 (68.0%)** | 65% | — | PASS |
| **`rtest_gamma.mac`** | **510/862 (59.2%)** | **65%** | **-51 pairs** | **OPEN** |
| **`rtest_elliptic.mac`** | **95/255 (37.3%)** | **60%** | **-58 pairs** | **OPEN** |
| **`rtest_hypgeo.mac`** | **112/300 (37.3%)** | **55%** | **-53 pairs** | **OPEN** |
| **`rtesthyp.mac`** | **131/424 (30.9%)** | **55%** | **-103 pairs** | **OPEN** |
| **`rtest_limit_gruntz.mac`** (`G-F07`) | **76/103 (73.8%)** | **75%** | **-2 pairs** | **REGRESSION** |
| **`limits::test_limit_one_plus_inv_x_pow_x_is_e`** | `Some(Exp(1))` vs `Some(E)` | PASS | 1 test | **REGRESSION** |

## 2. Hard Invariants (Non-Negotiable)

1. **Zero Failure Masking:** Never inflate `EvalError::Unsupported`, never add `#[ignore]`, never weaken numeric comparison tolerances, and never hardcode test-specific answers.
2. **Pure Rust & Safety:** Zero `.unwrap()` / `.expect()` in production paths, zero C/FFI, preserve cooperative `crate::cancel::is_cancelled()` polling in loops.
3. **Feature-Gate Lockstep:** Every `specfn` / `bfloat` / `complex` / `transform` reference must stay properly `#[cfg(feature = "...")]`-gated so `--no-default-features` and single-feature builds stay green.
4. **Atomic Batch Discipline:** Run the PowerShell verification command after each micro-batch (`R1.0` -> `R1.4`) and confirm zero regressions on the 7 already-passing `G-F08` suites and all 6 `G-F07` suites before advancing.

## 3. Quantified Gap-Closure Map

| Batch | Target Suite(s) | Root Causes & Exact Changes | Expected Gain | Target Score |
| :--- | :--- | :--- | :--- | :--- |
| **R1.0** | `limits.rs`, `rtest_limit_gruntz.mac` | Normalize `Expr::Exp(1) -> Expr::E` in `limit_dir_with_assumptions`/`limit_at_depth`; allow regular-point `safe_subst` for `SpecialFnKind::{Gamma, LogGamma, Zeta}` in `limit/mod.rs` | +2–3 pairs + 1 test | `limits` 7/7, `gruntz` **>= 78/103 (75.7%)** |
| **R1.1** | `rtest_gamma.mac` (510/862) | Fix `Expr::Neg(Expr::Bfloat(_))` pole check in `factorial`; add `factorial_expand`; add `double_factorial` builtin (72 refs); add `beta_incomplete` / `beta_incomplete_regularized` / `beta_incomplete_generalized` symbolic + `C64`/`CBig` Lentz CF (108 refs) | **+80 to +110** | **~590–620/862 (68.4%–71.9% PASS)** |
| **R1.2** | `rtest_elliptic.mac` (95/255) | Expose `carlson_{rf,rc,rd,rj}`, `elliptic_eu`, and the 9 missing `inverse_jacobi_{ns,nc,nd,sc,sd,cs,cd,ds,dc}` in `SpecialFnKind`, `ellipt.rs`, `numeric.rs`, `bfloat.rs`, and `builtins.rs`; add `CBig` Carlson/incomplete elliptic/inverse Jacobi evaluators | **+80 to +95** | **~175–190/255 (68.6%–74.5% PASS)** |
| **R1.3** | `rtest_hypgeo.mac` (112/300) | Add `unit_step`/`hstep` second shifting theorem + `sum` linearity (39 refs); allow `t^k * SpecialFn` differentiation; add `bessel_{j,i}/t`, `t^(v/2)*bessel_{j,i}(v, 2*sqrt(a*t))`, `bessel_y(0, a*t)`, `expintegral_{e1,ei,si,ci}`, `sin/sinh(a*t)/t`, and `sin/cos(a*sqrt(t))` rules in `hypgeo.rs` | **+65 to +85** | **~177–197/300 (59.0%–65.7% PASS)** |
| **R1.4** | `rtesthyp.mac` (131/424) | Add universal `a_i - b_j = n ∈ Z^+` differential stepping in `hgfred` (clears `2F2`, `3F2`, `2F1`, `1F1`); add Euler's `${}_2F_1` transform, A&S 15.1.9–15.1.18 families, Gauss contiguous stepping for half-integer/integer `(a,b,c)`, Kummer's `${}_1F_1` transform, and `besselexpand` | **+125 to +155** | **~256–286/424 (60.4%–67.5% PASS)** |
| **R1.5** | Full `G-F07` + `G-F08` + CI | Run all gates, regenerate `PARITY_SCOREBOARD.md`, update `AGENTS.md`/`README.md`, `cargo fmt`/`clippy`/feature-isolation, commit & push | Gate **PASS** | **G-F08 CLOSED (11/11)** |

## 4. Micro-Batch Execution Plan

### Batch R1.0 — Fix the 2 G-F07 / Limits Regressions (Zero-Regression Prerequisite)

#### Root Cause (Verified)
1. **`tests/integration/limits.rs:26` (`test_limit_one_plus_inv_x_pow_x_is_e`)**: `limit((1 + 1/x)^x, x, inf)` returns `Some(Expr::Exp(Box::new(Expr::Const(1))))` instead of `Some(Expr::E)`, because `sym-core/src/simp/mod.rs:159` leaves `Expr::Exp(1)` unreduced and `limit_dir_with_assumptions` (`sym-core/src/limit/mod.rs:514`) returns the raw `Exp(1)`.
2. **`rtest_limit_gruntz.mac` (76/103 vs 75% = 78/103)**: During F08, `safe_subst` (`sym-core/src/limit/mod.rs:3871–3889`) was changed to return `None` unconditionally for `SpecialFnKind::Gamma`, `LogGamma`, `Zeta`, and `ExpIntegral*`, blocking direct substitution at regular non-pole points such as `limit(gamma(x), x, 3, 'plus) = 2` (line 295) and `limit(gamma(1/7 + 1/x), x, inf) = (-6/7)!` (line 298).

#### Exact File Edit 1: `sym-core/src/limit/mod.rs` (lines 513–570)
Add a small post-normalization helper right above `limit_dir_with_assumptions` and wrap the return values of `limit_dir_with_assumptions` and `limit_at_depth`:

```rust
fn normalize_limit_result(res: Expr) -> Expr {
    match res {
        Expr::Exp(inner) if inner.is_one() => Expr::e(),
        other => other,
    }
}
```

In `limit_dir_with_assumptions` (lines 544–551):
```rust
    // Special/step/atan2/oscillatory/complex-exp checks with assumptions
    if let Some(res) = limit_special_rules(&expr, var, point, dir, assumptions, 0) {
        return Some(normalize_limit_result(res));
    }
    if let Some(res) = limit_at_depth_ctx(&expr, var, point, dir, 0, assumptions) {
        return Some(normalize_limit_result(res));
    }
    None
```

And wrap the `#[cfg(not(feature = "assume"))]` branch of `limit_dir` (line 470):
```rust
    #[cfg(not(feature = "assume"))]
    {
        limit_at_depth(expr, var, point, dir, 0).map(normalize_limit_result)
    }
```

#### Exact File Edit 2: `sym-core/src/limit/mod.rs` (lines 3871–3895, inside `safe_subst`)
Replace the unconditional `=> None` for `Gamma`, `LogGamma`, and `Zeta` with pole-checked substitution:

```rust
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(kind, args) => match kind {
                crate::specfn::SpecialFnKind::Gamma if args.len() == 1 => {
                    let na = crate::simp::simp(&safe_subst(&args[0], var, pt, depth + 1)?);
                    if let Expr::Const(r) = &na
                        && Rat::is_integer(r)
                        && !num_traits::Signed::is_positive(r)
                    {
                        return None; // pole at 0, -1, -2, ...
                    }
                    if is_inf_like(&na) || is_zero_infinitesimal(&na) {
                        return None;
                    }
                    Some(
                        crate::specfn::gamma::gamma_eval(&na)
                            .unwrap_or_else(|| Expr::SpecialFn(*kind, vec![na])),
                    )
                }
                crate::specfn::SpecialFnKind::LogGamma if args.len() == 1 => {
                    let na = crate::simp::simp(&safe_subst(&args[0], var, pt, depth + 1)?);
                    if let Expr::Const(r) = &na
                        && !num_traits::Signed::is_positive(r)
                    {
                        return None;
                    }
                    if is_inf_like(&na) || is_zero_infinitesimal(&na) {
                        return None;
                    }
                    Some(
                        crate::specfn::gamma::log_gamma_eval(&na)
                            .unwrap_or_else(|| Expr::SpecialFn(*kind, vec![na])),
                    )
                }
                crate::specfn::SpecialFnKind::Zeta if args.len() == 1 => {
                    let na = crate::simp::simp(&safe_subst(&args[0], var, pt, depth + 1)?);
                    if na.is_one() || is_inf_like(&na) {
                        return None;
                    }
                    Some(
                        crate::specfn::zeta::zeta_eval(&na)
                            .unwrap_or_else(|| Expr::SpecialFn(*kind, vec![na])),
                    )
                }
                crate::specfn::SpecialFnKind::Hstep
                | crate::specfn::SpecialFnKind::UnitStep
                | crate::specfn::SpecialFnKind::Sinc
                | crate::specfn::SpecialFnKind::ExpIntegralEi
                | crate::specfn::SpecialFnKind::ExpIntegralSi
                | crate::specfn::SpecialFnKind::ExpIntegralShi
                | crate::specfn::SpecialFnKind::ExpIntegralChi
                | crate::specfn::SpecialFnKind::ExpIntegralCi
                | crate::specfn::SpecialFnKind::ExpIntegralE1
                | crate::specfn::SpecialFnKind::ExpIntegralLi
                | crate::specfn::SpecialFnKind::ExpIntegralE => None,
                _ => {
                    let mut out = Vec::with_capacity(args.len());
                    for arg in args {
                        out.push(safe_subst(arg, var, pt, depth + 1)?);
                    }
                    Some(Expr::SpecialFn(*kind, out))
                }
            },
```

#### Verification (PowerShell)
```powershell
cargo test -p maxima-tests --all-features --test limits
$env:SUITE="rtest_limit_gruntz.mac"; cargo test --test golden_parity phase_f07_parity_gates -- --nocapture
```
**Pass Criterion:** `limits` 7/7 PASS, `rtest_limit_gruntz.mac` >= 78/103 (>= 75.7%).

---

### Batch R1.1 — Close `rtest_gamma.mac` (510/862 -> >= 590/862, Gate >= 65% = 561)

#### Root Cause (Verified)
1. **Negative `Bfloat` factorial pole check (`sym-core/src/eval/builtins.rs:4828`)**: `-1.0b0` and `-10.0b0` arrive as `Expr::Neg(Box::new(Expr::Bfloat(bf)))` (not a bare `Expr::Bfloat(bf)`), so `factorial(-1.0b0)` and `factorial(-10.0b0)` skip the pole error (Pairs #22, #25).
2. **`factorial_expand` missing (`sym-core/src/eval/builtins.rs:4849`)**: When `factorial_expand: true`, Maxima expands `factorial(z + k)` (`1 <= k <= 10`) to `(z+1)*...*(z+k)*z!` and `factorial(z - k)` to `z! / (z*(z-1)*...*(z-k+1))` (Pairs #33–#45).
3. **`double_factorial(z)` missing (`rtest_gamma.mac`: 72 occurrences)**: No builtin exists in `builtins.rs` and no `SpecialFnKind::DoubleFactorial` evaluator exists.
4. **`beta_incomplete`, `beta_incomplete_regularized`, `beta_incomplete_generalized` unimplemented (`rtest_gamma.mac`: 108 occurrences)**: Only `diff_beta_incomplete` exists in `specfn/gamma.rs`; exact reductions, `f64`/`C64` Lentz continued fraction, and `CBig` evaluation are all missing.

#### Exact File Edit 1: `sym-core/src/eval/builtins.rs` (lines 4826–4852, inside `"factorial"`)
1. Unwrap `Expr::Neg(Expr::Bfloat(bf))` as well as `Expr::Bfloat(bf)` for negative integer pole detection and `gamma_cbig(z + 1)` evaluation for non-integer bigfloats:

```rust
                #[cfg(feature = "bfloat")]
                {
                    let bf_opt = match &re {
                        Expr::Bfloat(bf) => Some((bf.clone(), false)),
                        Expr::Neg(inner) => match inner.as_ref() {
                            Expr::Bfloat(bf) => Some((bf.clone(), true)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((bf_raw, negated)) = bf_opt {
                        let bf = if negated {
                            crate::bfloat::BfloatWrapper {
                                value: -bf_raw.value.clone(),
                                precision: bf_raw.precision,
                            }
                        } else {
                            bf_raw
                        };
                        let is_int = bf.value.clone().fract() == dashu_float::DBig::ZERO;
                        if is_int {
                            if bf.is_neg() {
                                return Err(EvalError::Runtime(
                                    "factorial: negative integer pole".into(),
                                ));
                            }
                            let n = bf.to_f64();
                            if (0.0..=170.0).contains(&n)
                                && let Some(f) = crate::rational::Rat::factorial(
                                    &num_rational::BigRational::from_integer((n as i64).into()),
                                )
                            {
                                let prec = env.get_fpprec();
                                if let Ok(bw) = crate::bfloat::BfloatWrapper::from_rational(&f, prec)
                                {
                                    return Ok(Value::Expr(Expr::Bfloat(bw)));
                                }
                            }
                        }
                        #[cfg(feature = "specfn")]
                        {
                            let prec = env.get_fpprec().max(bf.precision);
                            let one = crate::bfloat::BfloatWrapper::from_i64(1, prec).value;
                            let z = crate::complex::numeric::CBig::real(bf.value + one);
                            if let Some(res) = crate::specfn::gamma::gamma_cbig(z, prec) {
                                return Ok(Value::Expr(res.to_expr(prec)));
                            }
                        }
                    }
                }
```

2. Right before `Ok(Value::Expr(Expr::factorial(re)))` (line 4849), add `factorial_expand` support:
```rust
                let fact_expand = matches!(
                    env.get("factorial_expand"),
                    Some(Value::Bool(true)) | Some(Value::Expr(Expr::Var(s))) if s == "true"
                );
                if fact_expand {
                    if let Some((base, shift)) = split_expr_plus_int(&re)
                        && (1..=10).contains(&shift.abs())
                    {
                        if shift > 0 {
                            let mut acc = Expr::factorial(base.clone());
                            for k in 1..=shift {
                                acc = Expr::mul(acc, Expr::add(base.clone(), Expr::int(k)));
                            }
                            return Ok(Value::Expr(crate::simp::simp_with_ctx(
                                &acc,
                                &env.simp_ctx(),
                            )));
                        } else {
                            let m = -shift;
                            let mut den = base.clone();
                            for k in 1..m {
                                den = Expr::mul(den, Expr::sub(base.clone(), Expr::int(k)));
                            }
                            return Ok(Value::Expr(crate::simp::simp_with_ctx(
                                &Expr::div(Expr::factorial(base), den),
                                &env.simp_ctx(),
                            )));
                        }
                    }
                }
```
Add helper `split_expr_plus_int(e: &Expr) -> Option<(Expr, i64)>` (handles `Add(base, Const(k))`, `Add(Const(k), base)`, `Sub(base, Const(k))`, `Add(base, Neg(Const(k)))` where `k` is an integer).

#### Exact File Edit 2: Add `double_factorial` in `sym-core/src/specfn/gamma.rs` and `sym-core/src/eval/builtins.rs`
In `sym-core/src/specfn/gamma.rs`, add:
- `pub fn double_factorial_int(n: i64) -> Result<Option<BigRational>, &'static str>`:
  - `n >= 0 && n <= 300`: product of `n * (n-2) * ... * (1 or 2)` (`0!! = 1`, `1!! = 1`).
  - `n < 0 && n % 2 == 0`: `Err("double_factorial: pole at negative even integer")`.
  - `n < 0 && n % 2 != 0`: `k = (-n - 1) / 2`; `(-1)^k / (2k - 1)!!` (`(-1)!! = 1`, `(-3)!! = -1`, `(-5)!! = 1/3`, ...).
- `pub fn double_factorial_c64(z: C64) -> Option<C64>` (Maxima `gamma.lisp:simp-double-factorial`):
  $$z!! = 2^{z/2} \cdot \left(\frac{\pi}{2}\right)^{(\cos(\pi z) - 1)/4} \cdot \Gamma\left(\frac{z}{2} + 1\right)$$
- `pub fn double_factorial_cbig(z: CBig, prec: usize) -> Option<CBig>` using the same analytic continuation via `gamma_cbig`, `cbig_pow`, and `CBig::cos`.
- Wire `"double_factorial"` in `sym-core/src/eval/builtins.rs` (handling `listarith`, integer `Expr::Const`, `Expr::Bfloat`/`Expr::Neg(Bfloat)`, complex floats, `makegamma` conversion, and returning `Expr::Call("double_factorial", vec![re])` otherwise).

#### Exact File Edit 3: Implement `beta_incomplete*` in `sym-core/src/specfn/gamma.rs`, `sym-core/src/specfn/mod.rs`, `sym-core/src/complex/numeric.rs`, and `sym-core/src/bfloat.rs`
In `sym-core/src/specfn/gamma.rs`, add:
1. **`beta_incomplete_eval(a: &Expr, b: &Expr, z: &Expr) -> Option<Expr>`**:
   - `z == 0` -> `0` (when `Re(a) > 0` or `a` not non-positive int)
   - `z == 1` -> `beta_eval(a, b).unwrap_or_else(|| Expr::special_fn(SpecialFnKind::Beta, vec![a, b]))`
   - `b == 1` -> `z^a / a`
   - `a == 1` -> `(1 - (1 - z)^b) / b`
   - `b` is a small positive integer `2..=6`: expand $B_z(a, b) = \sum_{k=0}^{b-1} (-1)^k \binom{b-1}{k} \frac{z^{a+k}}{a+k}$.
2. **`beta_incomplete_reg_eval(a: &Expr, b: &Expr, z: &Expr) -> Option<Expr>`**:
   - `z == 0` -> `0`, `z == 1` -> `1`, `b == 1` -> `z^a`, `a == 1` -> `1 - (1 - z)^b`.
3. **`beta_incomplete_gen_eval(a: &Expr, b: &Expr, z1: &Expr, z2: &Expr) -> Option<Expr>`**:
   - `z1 == z2` -> `0`, `z1 == 0` -> `beta_incomplete(a, b, z2)`, `z2 == 0` -> `-beta_incomplete(a, b, z1)`.
4. **`beta_incomplete_c64(a: C64, b: C64, z: C64) -> Option<C64>`** and **`beta_incomplete_reg_c64(a: C64, b: C64, z: C64) -> Option<C64>`**:
   - Use Modified Lentz's algorithm for the standard continued fraction of $I_z(a, b)$ (DLMF 8.17.22 / Numerical Recipes §6.4):
     - If `z.re > (a.re + 1.0) / (a.re + b.re + 2.0)` (and `z.im.abs() < 1e-12`), apply symmetry $I_z(a, b) = 1 - I_{1-z}(b, a)$.
     - Front factor: $\exp(a \ln z + b \ln(1 - z) + \ln\Gamma(a+b) - \ln\Gamma(a) - \ln\Gamma(b)) / a$.
     - Continued fraction coefficients:
       - Even $m$: $d_{2m} = \frac{m(b - m)z}{(a + 2m - 1)(a + 2m)}$
       - Odd $m$: $d_{2m+1} = -\frac{(a + m)(a + b + m)z}{(a + 2m)(a + 2m + 1)}$
     - $B_z(a, b) = I_z(a, b) \cdot \exp(\ln\Gamma(a) + \ln\Gamma(b) - \ln\Gamma(a + b))$.
     - $B(a, b, z_1, z_2) = B_{z_2}(a, b) - B_{z_1}(a, b)$.
5. **`beta_incomplete_cbig` / `beta_incomplete_reg_cbig` / `beta_incomplete_gen_cbig`**: Same Lentz CF in `CBig` at `prec + 16` guard digits, wired into `bfloat_eval_specfn` (`sym-core/src/bfloat.rs:866`).
6. Wire `BetaIncomplete`, `BetaIncompleteRegularized`, `BetaIncompleteGeneralized` in `specfn/mod.rs` (`eval_special_fn`, `eval_special_fn_f64`) and `complex/numeric.rs` (`eval_special_fn_c64`).

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_gamma.mac"; cargo test --test golden_parity phase_f08_parity_gates -- --nocapture 2>&1 | Select-String "F08 |  #"
```
**Pass Criterion:** `rtest_gamma.mac` >= 561/862 (>= 65.0% PASS).

---

### Batch R1.2 — Close `rtest_elliptic.mac` (95/255 -> >= 175/255, Gate >= 60% = 153)

#### Root Cause (Verified)
In `References/maxima-5.50.0/tests/rtest_elliptic.mac`:
- **~30 pairs** test `complex_floatp(f(u1, k1))` across all 30 elliptic functions (`jacobi_*`, `inverse_jacobi_*`, `elliptic_{e,ec,eu,f,kc,pi}`).
- **~30 pairs** test `complex_bfloatp(f(u1, k1))` across all 30 elliptic functions.
- **~20 pairs** test `carlson_rf`, `carlson_rc`, `carlson_rd`, `carlson_rj` (lines 246–343), which already have `*_c64` implementations in `ellipt.rs:17–139` but are not wired into `SpecialFnKind` or `builtins.rs` and lack `*_cbig` evaluators.
- **~15 pairs** test `inverse_jacobi_{ns,nc,nd,sc,sd,cs,cd,ds,dc}` and `elliptic_eu`, which are currently missing from `SpecialFnKind`, `ellipt.rs`, `numeric.rs`, and `bfloat.rs`.

#### Exact File Edit 1: `sym-core/src/specfn/mod.rs`
Add the 14 missing variants to `SpecialFnKind` (and their `name()`, `from_name()`, `arity()`, `eval_special_fn()`, `eval_special_fn_f64()`, `diff_special_fn()`, and LaTeX display arms):
- `CarlsonRc` (arity 2: `"carlson_rc"`), `CarlsonRf` (arity 3: `"carlson_rf"`), `CarlsonRd` (arity 3: `"carlson_rd"`), `CarlsonRj` (arity 4: `"carlson_rj"`)
- `EllipticEu` (arity 2: `"elliptic_eu"`)
- `InverseJacobiNs`, `InverseJacobiNc`, `InverseJacobiNd`, `InverseJacobiSc`, `InverseJacobiSd`, `InverseJacobiCs`, `InverseJacobiCd`, `InverseJacobiDs`, `InverseJacobiDc` (all arity 2: `"inverse_jacobi_*"`)

#### Exact File Edit 2: `sym-core/src/specfn/ellipt.rs`
1. **Add all 9 `inverse_jacobi_*_c64(u: C64, m: C64) -> Option<C64>`** using Maxima `src/ellipt.lisp` algebraic identities:
   - `inverse_jacobi_ns(u, m) = inverse_jacobi_sn(1/u, m)`
   - `inverse_jacobi_nc(u, m) = inverse_jacobi_cn(1/u, m)`
   - `inverse_jacobi_nd(u, m) = inverse_jacobi_dn(1/u, m)`
   - `inverse_jacobi_sc(u, m) = u * carlson_rf(1, 1 + u^2, 1 + (1 - m)*u^2)`
   - `inverse_jacobi_sd(u, m) = u * carlson_rf(1, 1 - m*(1 - m)*u^2, 1 + m*u^2)` — verify exact sign from `ellipt.lisp`: `inverse_jacobi_sd(u, m) = u * carlson_rf(1 - (1 - m)*u^2, 1 + m*u^2, 1)` (Wait: since $\text{sd} = \text{sn}/\text{dn}$, $\text{sn} = u/\sqrt{1 + m u^2}$ and $\text{cn}^2 = (1 - (1-m)u^2)/(1 + m u^2)$, so `inverse_jacobi_sn(u / sqrt(1 + m*u^2), m)`!)
   - `inverse_jacobi_cs(u, m) = carlson_rf(u^2, u^2 + 1, u^2 + 1 - m)` (or `inverse_jacobi_sc(1/u, m)`)
   - `inverse_jacobi_cd(u, m) = inverse_jacobi_sn(u, m)`? NO — $\text{cd}(w) = \text{cn}(w)/\text{dn}(w)$, so $\text{sn}^2 = (1 - u^2)/(1 - m u^2)$ and `inverse_jacobi_cd(u, m) = elliptic_kc(m) - inverse_jacobi_sn(u, m)` (or `(1 - u) * ...`, specifically `inverse_jacobi_cn(u * sqrt((1 - m) / (1 - m*u^2)), m)` / Carlson `carlson_rf(u^2, (1 - m)/(1 - m*u^2), ...)` — in Maxima `ellipt.lisp`: `inverse_jacobi_cd(u, m) = (1 - u) ...` -> use `elliptic_kc_c64(m) - inverse_jacobi_sn_c64(u, m)` for `u` near real axis, or directly `inverse_jacobi_sn(sqrt((1 - u^2)/(1 - m*u^2)), m)`!).
   - `inverse_jacobi_dc(u, m) = inverse_jacobi_cd(1/u, m)`
   - `inverse_jacobi_ds(u, m) = inverse_jacobi_sd(1/u, m)`
   - `elliptic_eu_c64(u, m)`: compute `(sn, cn, dn) = jacobi_sncndn_c64(u, m)?`; for small/general `u`, `phi = sn.asin()`, return `elliptic_e_c64(phi, m)` (or directly `u - m/3 * sn^3 * carlson_rd(cn^2, dn^2, 1)` when `|Re(u)| <= K(m)`, which avoids `asin` branch-cut jumps!).
2. **Add `CBig` Carlson duplication evaluators (`carlson_rf_cbig`, `carlson_rc_cbig`, `carlson_rd_cbig`, `carlson_rj_cbig`)**:
   Mirror `carlson_rf_c64`/`carlson_rc_c64`/`carlson_rd_c64`/`carlson_rj_c64` (lines 17–139) directly in `CBig` at `prec + 16` guard digits (loop until `max(|X|, |Y|, |Z|) < 10^(-(prec/6 + 2))`, max 60 iterations, polling `crate::cancel::is_cancelled()`).
3. **Add `CBig` incomplete elliptic & inverse Jacobi evaluators**:
   - `elliptic_f_cbig(phi, m, prec)`, `elliptic_e_cbig(phi, m, prec)`, `elliptic_eu_cbig(u, m, prec)`, `elliptic_pi_cbig(n, phi, m, prec)`
   - `inverse_jacobi_sn_cbig`, `inverse_jacobi_cn_cbig`, `inverse_jacobi_dn_cbig`, plus the 9 ratio wrappers (`ns, nc, nd, sc, sd, cs, cd, ds, dc`) all delegating to `carlson_rf_cbig`.
4. **Add exact symbolic special values in `ellipt.rs`**:
   - `carlson_rf(x, x, x) -> 1/sqrt(x)`, `carlson_rc(x, x) -> 1/sqrt(x)`, `carlson_rd(x, x, x) -> x^(-3/2)`, `carlson_rj(x, x, x, x) -> x^(-3/2)`
   - `inverse_jacobi_sn(0, m) -> 0`, `inverse_jacobi_sn(1, m) -> elliptic_kc(m)`, `inverse_jacobi_sn(x, 0) -> asin(x)`, `inverse_jacobi_sn(x, 1) -> atanh(x)`
   - `inverse_jacobi_cn(1, m) -> 0`, `inverse_jacobi_cn(0, m) -> elliptic_kc(m)`, `inverse_jacobi_cn(x, 0) -> acos(x)`, `inverse_jacobi_cn(x, 1) -> asech(x)`
   - `inverse_jacobi_dn(1, m) -> 0`, `inverse_jacobi_sd(1/sqrt(1-m), m) -> elliptic_kc(m)`, `inverse_jacobi_ds(sqrt(1-m), m) -> elliptic_kc(m)`
   - `elliptic_eu(0, m) -> 0`, `elliptic_eu(u, 0) -> u`, `elliptic_eu(u, 1) -> tanh(u)`
5. **Wire all 14 new variants** in `sym-core/src/complex/numeric.rs` (`eval_special_fn_c64`) and `sym-core/src/bfloat.rs` (`bfloat_eval_specfn`).

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_elliptic.mac"; cargo test --test golden_parity phase_f08_parity_gates -- --nocapture 2>&1 | Select-String "F08 |  #"
```
**Pass Criterion:** `rtest_elliptic.mac` >= 153/255 (>= 60.0% PASS).

---

### Batch R1.3 — Close `rtest_hypgeo.mac` (112/300 -> >= 177/300, Gate >= 55% = 165)

#### Root Cause (Verified)
Inspecting `sym-core/src/specfn/hypgeo.rs` (lines 520–860) against `References/maxima-5.50.0/tests/rtest_hypgeo.mac`:
1. **`unit_step` / `hstep` completely missing (`rtest_hypgeo.mac`: 39 occurrences, lines 614–710)**: Neither `unit_step(t - k)` nor `f(t - k) * unit_step(t - k)` nor `sum(... * unit_step(t - n*k), n, lo, hi)` is handled in `specint_core`.
2. **`t^k * SpecialFn` explicitly blocked (`hypgeo.rs:531`)**: `&& !matches!(f_side, Expr::SpecialFn(_, _))` prevents `t * bessel_i(0, a*t)` (line 525), `t * expintegral_ci(a*t)` (line 997), and `t * erf(...)` from using the `(-1)^k * d^k/ds^k` rule.
3. **Missing high-frequency `specint` transforms**:
   - `bessel_j(v, a*t) / t` and `bessel_i(v, a*t) / t` (lines 533, 544)
   - `t^(v/2) * bessel_i(v, 2*sqrt(a*t))` and `t^(v/2) * bessel_j(v, 2*sqrt(a*t))` (line 776)
   - `bessel_y(0, a*t)` (5 occurrences)
   - `expintegral_e1(a*t)`, `expintegral_ei(-a*t)`, `expintegral_si(a*t)`, `expintegral_ci(a*t)` (13 occurrences, lines 937–1029)
   - `sin(a*t)/t`, `sinh(a*t)/t`, `sin(a*sqrt(t))`, `cos(a*sqrt(t))/sqrt(t)`, `exp(-a^2/(4*t))/sqrt(t)`

#### Exact File Edit: `sym-core/src/specfn/hypgeo.rs`
1. **In `specint_core` (before step 8, around line 520), add `sum` linearity and `unit_step`/`hstep` second shifting theorem**:
```rust
    // 7a. Linearity over symbolic sums: L{sum(body, idx, lo, hi)} = sum(L{body}, idx, lo, hi)
    if let Expr::Sum(body, idx, lo, hi) = core
        && idx != t
        && let Some(inner_res) = specint_core(body, t, s, allow_laplace_fallback)
    {
        return Some(simp(Expr::Sum(
            Box::new(inner_res),
            idx.clone(),
            lo.clone(),
            hi.clone(),
        )));
    }
    if let Expr::Call(name, args) = core
        && name == "sum"
        && args.len() == 4
        && let Expr::Var(idx) = &args[1]
        && idx != t
        && let Some(inner_res) = specint_core(&args[0], t, s, allow_laplace_fallback)
    {
        return Some(simp(Expr::Call(
            "sum".to_string(),
            vec![inner_res, args[1].clone(), args[2].clone(), args[3].clone()],
        )));
    }

    // 7b. Unit step / Heaviside second shifting theorem:
    // L{unit_step(t - k) * g(t)} = exp(-k*s) * L{g(t + k)} (k >= 0)
    if let Some((k_shift, rest)) = extract_unit_step_shift(core, t) {
        let shifted = if k_shift.is_zero() {
            rest
        } else {
            simp(subst_var_expr(&rest, t, &Expr::add(Expr::var(t), k_shift.clone())))
        };
        if let Some(base_l) = specint_core(&shifted, t, s, allow_laplace_fallback) {
            if k_shift.is_zero() {
                return Some(base_l);
            }
            return Some(simp(Expr::mul(
                Expr::exp(Expr::neg(Expr::mul(k_shift, s.clone()))),
                base_l,
            )));
        }
    }
```
Where `extract_unit_step_shift(core, t)` recognizes `SpecialFn(UnitStep | Hstep, [arg])` or `Call("unit_step" | "hstep", [arg])` either standalone (`rest = 1`) or as a factor in `Expr::Mul`, extracting `arg = t - k` (`extract_linear_in_t(arg, t)` with slope `a == 1` and shift `k = -b`).

2. **In `specint_core` step 8 (line 531)**: Remove `&& !matches!(f_side, Expr::SpecialFn(_, _))` and move the `t^k` differentiation rule **after** the specialized `t^v * bessel_j/i` and `t^alpha * log(t)` checks so those exact formulas fire first, while `t * bessel_i(0, a*t)` and `t * expintegral_ci(a*t)` fall through to `(-1)^k * d^k/ds^k`!
3. **In `specint_core` step 8 (division by `t`, i.e., `alpha == -1`, and `t^(v/2) * bessel_{j,i}(v, 2*sqrt(a*t))`)**:
   - `bessel_j(v, a*t) / t` -> `(sqrt(s^2 + a^2) - s)^v / (v * a^v)`
   - `bessel_i(v, a*t) / t` -> `(s - sqrt(s^2 - a^2))^v / (v * a^v)`
   - `sin(a*t) / t` -> `atan(a / s)`, `sinh(a*t) / t` -> `atanh(a / s)`
   - `t^p * bessel_j(v, c*sqrt(t))` when `2*p == v` -> `(c/2)^v * exp(-c^2 / (4*s)) / s^(v + 1)`
   - `t^p * bessel_i(v, c*sqrt(t))` when `2*p == v` -> `(c/2)^v * exp(c^2 / (4*s)) / s^(v + 1)`
   - `t^(-1/2) * cos(a*sqrt(t))` -> `sqrt(%pi / s) * exp(-a^2 / (4*s))`
4. **In `specint_special_fn` (lines 640–840)**, add:
   - `(SpecialFnKind::BesselY, [v, arg]) if v.is_zero()` with `arg = a*t`: `-2/%pi * asinh(s/a) / sqrt(s^2 + a^2)`
   - `(SpecialFnKind::ExpIntegralE1, [arg])` with `arg = a*t`: `ln(s/a + 1) / s`
   - `(SpecialFnKind::ExpIntegralEi, [arg])` with `arg = -a*t`: `-ln(s/a + 1) / s`
   - `(SpecialFnKind::ExpIntegralSi, [arg])` with `arg = a*t`: `atan(a / s) / s`
   - `(SpecialFnKind::ExpIntegralCi, [arg])` with `arg = a*t`: `-ln(s^2 / a^2 + 1) / (2 * s)`
   - `(SpecialFnKind::UnitStep | SpecialFnKind::Hstep, [arg])` with `arg = t - k`: `exp(-k*s) / s`

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_hypgeo.mac"; cargo test --test golden_parity phase_f08_parity_gates -- --nocapture 2>&1 | Select-String "F08 |  #"
```
**Pass Criterion:** `rtest_hypgeo.mac` >= 165/300 (>= 55.0% PASS).

---

### Batch R1.4 — Close `rtesthyp.mac` (131/424 -> >= 256/424, Gate >= 55% = 234)

#### Root Cause (Verified)
Profiling all 397 `hgfred` calls in `References/maxima-5.50.0/tests/rtesthyp.mac` shows:
- `2F1`: 241 calls, `3F2`: 49 calls, `1F1`: 41 calls, `2F2`: 27 calls, `0F1`: 13 calls, `1F0`: 11 calls, `0F0`: 7 calls.
- **`sym-core/src/specfn/hyp.rs`** (410 lines) currently lacks:
  1. **Universal `a_i - b_j = n ∈ Z^+` differential stepping** (Maxima `hyp.lisp` `simpg-exec` / `step4`), which single-handedly reduces almost all 27 `2F2` calls, 49 `3F2` calls, and dozens of `2F1`/`1F1` calls!
  2. **Euler's `${}_2F_1` transformation** `(1-z)^(c-a-b) * 2F1(c-a, c-b; c; z)` and **Kummer's `${}_1F_1` transformation** `exp(z) * 1F1(c-a; c; -z)`.
  3. **Abramowitz & Stegun 15.1.9–15.1.18 closed-form `${}_2F_1` families** (`c = 1/2`, `c = 3/2`, `c = a + b ± 1/2`, `a = 1, c = 2`, `1/2, 1; 3/2; -z -> atan(sqrt(z))/sqrt(z)`).
  4. **Gauss contiguous stepping (`a ± 1`, `b ± 1`, `c ± 1`)** for half-integer/integer rational `(a, b, c)` triples.
  5. **`besselexpand: true`** half-integer Bessel expansion (`bessel_j(n+1/2, z)`, `bessel_i(n+1/2, z)`) in `eval/builtins.rs` (9 occurrences in `rtesthyp.mac`).

#### Exact File Edit 1: `sym-core/src/specfn/hyp.rs`
1. **Add universal `a_i - b_j = n ∈ Z^+` differential stepping inside `hgfred` (right after `cancel_common`, around line 120)**:
```rust
    // Universal differential reduction: if a_i - b_j = n (integer 1..=6),
    // pFq(b+n, a'; b, b'; z) = (1 + (z/b) * d/dz) pFq(b+n, a'; b+1, b'; z)
    // and when n == 1, b+1 cancels with a_i leaving (p-1)F(q-1)(a'; b'; z).
    for i in 0..a_rem.len() {
        for j in 0..b_rem.len() {
            let diff = simp(Expr::sub(a_rem[i].clone(), b_rem[j].clone()));
            if let Expr::Const(r) = &diff
                && Rat::is_integer(r)
                && let Ok(n) = usize::try_from(r.to_integer())
                && (1..=6).contains(&n)
                && !b_rem[j].is_zero()
            {
                let mut a_next = a_rem.clone();
                let mut b_next = b_rem.clone();
                let bj = b_rem[j].clone();
                if n == 1 {
                    a_next.remove(i);
                    b_next.remove(j);
                } else {
                    b_next[j] = simp(Expr::add(bj.clone(), Expr::int(1)));
                }
                let dummy = "__hyp_z";
                let z_var = Expr::var(dummy);
                if let Some(sub) = hgfred(&a_next, &b_next, &z_var) {
                    let d_sub = crate::diff::differentiate(&sub, dummy);
                    let stepped = simp(Expr::add(
                        sub,
                        Expr::mul(Expr::div(z_var, bj), d_sub),
                    ));
                    return Some(simp(subst_var(&stepped, dummy, z)));
                }
            }
        }
    }
```
*(Add a 15-line `subst_var(expr: &Expr, var: &str, repl: &Expr) -> Expr` helper in `hyp.rs`, recursing over all `Expr` variants including `SpecialFn` and `Call`.)*

2. **Add Kummer's 1st transformation in `hgfred_1f1`**:
   - If `c - a` is a non-positive integer `-n` (`0 <= n <= 12`): return `exp(z) * terminating_series(&[-n], &[c], &-z, n)`.
   - Fix `M(1, 3/2, -w)` (when `z` is negated): `sqrt(%pi) * exp(-w) * erfi(sqrt(w)) / (2 * sqrt(w))`.

3. **Expand `hgfred_2f1_ordered` with A&S 15.1.9–15.1.18, Euler's transform, and Gauss contiguous stepping**:
   - **Negative-argument `atan`**: `2F1(1/2, 1; 3/2; -w) = atan(sqrt(w)) / sqrt(w)` (check `is_neg_expr(z)` before the `log` branch!).
   - **`2F1(1, b; 2; z)`** (`b != 1`): `(1 - (1 - z)^(1 - b)) / ((b - 1) * z)`.
   - **A&S 15.1.9**: `2F1(a, a + 1/2; 1/2; z) = ((1 + sqrt(z))^(-2a) + (1 - sqrt(z))^(-2a)) / 2`.
   - **A&S 15.1.10**: `2F1(a, a + 1/2; 3/2; z) = ((1 + sqrt(z))^(1 - 2a) - (1 - sqrt(z))^(1 - 2a)) / (2*(1 - 2a)*sqrt(z))`.
   - **A&S 15.1.11 / 15.1.17 (`c = 1/2`)**:
     - `a + b == 0`: `cos(2*a*asin(sqrt(z)))` (or `cosh(2*a*asinh(sqrt(w)))` for `z = -w`).
     - `a + b == 1`: `cos((2*a - 1)*asin(sqrt(z))) / sqrt(1 - z)`.
   - **A&S 15.1.12 / 15.1.18 (`c = 3/2`)**:
     - `a + b == 1` (`2*a != 1`): `sin((2*a - 1)*asin(sqrt(z))) / ((2*a - 1)*sqrt(z))`.
     - `a + b == 2` (`a != 1`): `sin((2*a - 2)*asin(sqrt(z))) / ((2*a - 2)*sqrt(z)*sqrt(1 - z))`.
   - **A&S 15.1.13–15.1.14 / Quadratic (`c = a + b + 1/2` and `c = a + b - 1/2`)** when `a` or `b` is a small integer/half-integer, plus **Euler's transformation**:
     - If `c - a` or `c - b` is a non-positive integer `-n` (`0 <= n <= 12`): return `(1 - z)^(c - a - b) * terminating_series(&[c - a, c - b], &[c], z, n)`.
     - If `(c - a, c - b, c)` matches a base case (pass `depth: usize` capped at `1` to prevent cycles), return `(1 - z)^(c - a - b) * hgfred_2f1_inner(c - a, c - b, c, z, depth + 1)`.
   - **Gauss contiguous stepping for half-integer/integer rational `(a, b, c)`** (with `depth <= 4` cap):
     - If `a, b, c` are rational multiples of `1/2` (and `c` is not a non-positive integer):
       - Step `a` toward `{1/2, 1}` using:
         - Raise (`a > 1`): `2F1(a, b; c; z) = (1/(a-1)) * ((a-1) + z*d/dz) 2F1(a-1, b; c; z)`.
         - Lower (`a < 0`, non-integer): use Euler or `((c - 2a - 2 - (b - a - 1)z) * F(a+1) + (a+1)(1-z) * F(a+2)) / (c - a - 1)`.
       - Step `c` toward `{1, 3/2, 2}` using:
         - Lower (`c < 1` and `c != 1/2`): `2F1(a, b; c; z) = (1/c) * (c + z*d/dz) 2F1(a, b; c+1; z)`.
         - Raise (`c > 2`): algebraic Gauss relation expressing `F(a, b; c; z)` from `F(a, b; c-1; z)` and `F(a, b; c-2; z)`.

#### Exact File Edit 2: `besselexpand: true` in `sym-core/src/eval/builtins.rs` (inside `eval_specfn_builtin`, around line 5080)
When `env.get("besselexpand")` is `true` and `kind` is `BesselJ` or `BesselI` with `args = [v, z]` where `2*v` is an odd integer `2*n + 1` (`-5 <= n <= 5`):
- Expand `bessel_j(1/2, z) = sqrt(2/(%pi*z)) * sin(z)`, `bessel_j(-1/2, z) = sqrt(2/(%pi*z)) * cos(z)`, and step via `J_{v+1}(z) = (2v/z)*J_v(z) - J_{v-1}(z)`.
- Expand `bessel_i(1/2, z) = sqrt(2/(%pi*z)) * sinh(z)`, `bessel_i(-1/2, z) = sqrt(2/(%pi*z)) * cosh(z)`, and step via `I_{v+1}(z) = I_{v-1}(z) - (2v/z)*I_v(z)`.

#### Verification (PowerShell)
```powershell
$env:SUITE="rtesthyp.mac"; cargo test --test golden_parity phase_f08_parity_gates -- --nocapture 2>&1 | Select-String "F08 |  #"
```
**Pass Criterion:** `rtesthyp.mac` >= 234/424 (>= 55.0% PASS).

---

### Batch R1.5 — Full Gate Verification, Scoreboard Regeneration & G-F08 Closure

Run the complete verification sequence **only after Batches R1.0–R1.4 all pass**:

```powershell
# 1. Formatting & strict lints
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings

# 2. Feature-flag isolation builds
cargo build --workspace --no-default-features
cargo build -p sym-core --no-default-features --features specfn
cargo build -p sym-core --no-default-features --features transform
cargo build -p maxima-rs --no-default-features --features specfn
cargo build -p maxima-rs --no-default-features --features transform

# 3. Full unit, doctest, and integration suites
cargo test --workspace --all-features --lib
cargo test -p sym-core --all-features --doc
cargo test -p maxima-tests --all-features --test limits --test specfn --test transform_laplace --test series --test bfloat --test complex_analysis --test assume_deduction

# 4. Zero regressions on G-F07 and full 11/11 pass on G-F08
cargo test --test golden_parity phase_f07_parity_gates -- --nocapture
cargo test --test golden_parity phase_f08_parity_gates -- --nocapture

# 5. Regenerate scoreboard (ONLY when G-F07 and G-F08 are 100% green)
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
```

Once all checks exit `0`:
1. Update `AGENTS.md` Section 1 to mark `G-F08` (**11/11**) as **closed** and advance the active workstream to `docs/instructions/old/further_plan-09.md` (Phase F09).
2. Update `README.md` parity summary strictly from the regenerated `docs/audits/PARITY_SCOREBOARD.md`.
3. Save this plan to `docs/instructions/g_f08_remediation_plan_1.md`, commit, and push to `origin/main`.
