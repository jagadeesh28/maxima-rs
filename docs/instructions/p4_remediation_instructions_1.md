# Phase P4 Remediation Instructions — Round 2 (`P4_remediation_instructions_1.md`)

## Current Baseline vs Gate G4 Target

| Suite / Gate | Current (Post-Remediation 1) | Gate G4 Target | Gap |
| :--- | ---: | ---: | :--- |
| `rtest_trig.mac` | **96 / 119 (80.7%)** | >= 80.0% | **PASSED** (keep green) |
| `rtest_integrate.mac` | **197 / 441 (44.7%)** | >= 50.0% | **Need +24 pairs** (221 / 441) |
| `G4 diff(F, x) - f == 0` | Wired in `phase_p4_parity_gates` | 100% | Verify 0 failures once >= 50% |
| `rtestode.mac` (Gate G3) | **53 / 68 (77.9%)** | >= 75.0% | **PASSED** (no regressions) |

### Exact 5 Bugs Blocking the Final +24 Pairs (Total Unlocked: +45 to +65 Pairs -> ~55–59%)

1. **`sym-core/src/specfn/mod.rs:157-175` & `sym-core/src/expr.rs:718-724` (+10 to +15 pairs)**:
   `gamma_incomplete_eval(k + 1/2, z)` expands half-integer `gamma_incomplete` into `sqrt(%pi) * erfc(sqrt(z))`, but `SpecialFnKind::eval_f64` returns `None` for `Erf`/`Erfc`, and `Expr::eval` does not fall back to `kind.eval_f64` when `exact.eval(env)` returns `None`. This alone causes Pairs **#47, #50, #53, #56, #59, #76** (already producing exact formulas!) to fail `exprs_equivalent`.
2. **`sym-core/src/integrate/sin.rs:347-368` (CRITICAL mathematical bug + breaks #226, #227, #236, #237)**:
   The `m.is_zero() && r.is_one()` branch multiplies `exp(d)` twice (`vd * exp(k*z + d)`) and drops `outer_v` when `base != E`. Replacing it with `return Some(div_by_coeff(orig.clone(), k));` is exact and passes `diff(F, z) - f == 0`.
3. **`sym-core/src/integrate/sin.rs:17-190`, `711-848`, `873`, `951` (+18 to +25 pairs + removes unsound bug)**:
   - Old `try_integrate_exp_special` (with the broken `q.numer() >= 2` check at line 134) was never removed, and `integrate_elementary` (lines 873, 951) still calls it instead of `try_integrate_exp_form_expr`.
   - `try_integrate_product_special` (lines 727–733) has an **unsound bug**: it matches `sqrt(z^exp)` for **any** `exp` (not only `exp == 2`) and returns `m = 1`.
   - `try_integrate_product_special` (lines 743–749) does not call `extract_exp_form(exponent, var)`, missing all `z^m * (%e^(a*z^r + b))^u` pairs (#564–#581).
4. **`sym-core/src/integrate/sin.rs:555` & `661-705` (+10 to +14 pairs)**:
   - Line 555 rejects `&& d.is_zero()` in the product-of-exponentials rule, breaking `%e^(c*x+d)*(%e^(a*x+b))^v`, `(%e^(c*x+d))^u*(%e^(a*x+b))^v`, and `a^(d*z+e)*h^(c*z+g)` (#267, #268, #312–#314, #384, #385).
   - `try_u_sub` is missing the `atan`-of-exp rule (`%e^(c*z)/(b*%e^(2*c*z)+a)` -> #435, #441) and `match_linear_exp_den` is missing `b*e^(cz) - a` (`Expr::Sub` with constant RHS).
5. **`tests/integration/golden_parity.rs:599-643` (+8 to +12 pairs)**:
   Probe Set B (`a > 1, b < 0, z > 0`) was omitted from `exprs_equivalent`, so `a^(b*z^r)` integrals (which require BOTH `ln(a) > 0` AND `-b*ln(a)*z^r > 0`) fail numerical verification (#7, #12, #23, #25, #69, #78, #238, #244).

---

## Step 1: Fix `Erf` / `Erfc` Numeric Evaluation (`sym-core/src/specfn/mod.rs` & `sym-core/src/expr.rs`)

### Edit 1A — `sym-core/src/specfn/mod.rs` (lines 157–175)

Replace `SpecialFnKind::eval_f64` with:
```rust
    /// Evaluate numerically in `f64` when exact symbolic reduction is unavailable.
    pub fn eval_f64(
        &self,
        args: &[Expr],
        env: &std::collections::HashMap<String, f64>,
    ) -> Option<f64> {
        match self {
            SpecialFnKind::GammaIncomplete if args.len() >= 2 => {
                let a = args[0].eval(env)?;
                let z = args[1].eval(env)?;
                gamma::gamma_incomplete_f64(a, z)
            }
            SpecialFnKind::Erfc if !args.is_empty() => {
                let x = args[0].eval(env)?;
                if !x.is_finite() {
                    return None;
                }
                let g = gamma::gamma_incomplete_f64(0.5, x * x)?;
                let erfc_pos = g / std::f64::consts::PI.sqrt();
                Some(if x >= 0.0 { erfc_pos } else { 2.0 - erfc_pos })
            }
            SpecialFnKind::Erf if !args.is_empty() => {
                let x = args[0].eval(env)?;
                if !x.is_finite() {
                    return None;
                }
                let g = gamma::gamma_incomplete_f64(0.5, x * x)?;
                let erfc_pos = g / std::f64::consts::PI.sqrt();
                Some(if x >= 0.0 {
                    1.0 - erfc_pos
                } else {
                    erfc_pos - 1.0
                })
            }
            SpecialFnKind::Binomial if args.len() >= 2 => {
                let n = args[0].eval(env)?;
                let k = args[1].eval(env)?;
                gamma::binomial_f64(n, k)
            }
            _ => None,
        }
    }
```

### Edit 1B — `sym-core/src/expr.rs` (lines 717–724)

Replace:
```rust
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(kind, args) => {
                if let Some(exact) = kind.eval_exact(args) {
                    exact.eval(env)
                } else {
                    kind.eval_f64(args, env)
                }
            }
```
with:
```rust
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(kind, args) => kind
                .eval_exact(args)
                .and_then(|exact| exact.eval(env))
                .or_else(|| kind.eval_f64(args, env)),
```

---

## Step 2: Restore Probe Set B (`a > 1, b < 0, z > 0`) in `tests/integration/golden_parity.rs`

In `tests/integration/golden_parity.rs`, right after the first `for pi in 0..3` loop inside `exprs_equivalent` (after line `620`), insert Probe Set B:

```rust
    // Probe set B: a > 1 (ln(a) > 0), b < 0, c < 0, z > 0 (covers a^(b*z^r) gamma_incomplete)
    for pi in 0..3 {
        let mut env = HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            let value = match v.as_str() {
                "z" | "x" => 0.8 + pi as f64 * 0.4,
                "a" | "d" | "h" => 2.2 + pi as f64 * 0.5,
                "b" | "c" => -0.4 - pi as f64 * 0.2,
                "r" => 0.5 + pi as f64 * 0.5,
                "p" | "u" | "v" => 1.5 + pi as f64 * 0.5,
                "n" => 2.0 + pi as f64,
                _ => 0.5 + pi as f64 * 0.25 + vi as f64 * 0.07,
            };
            env.insert(v.clone(), value);
        }
        if let Some(ok) = check_env(&env) {
            if !ok {
                return false;
            }
            matched += 1;
        }
    }
```

---

## Step 3: Clean Up & Fix `sym-core/src/integrate/sin.rs`

Make these exact 5 edits in `sym-core/src/integrate/sin.rs`:

### Edit 3A — Delete Dead/Buggy `as_general_power`, `try_integrate_exp_special_inner`, and `try_integrate_exp_special` (lines 17–190)

Delete lines `17–190` completely. Then at lines `873` and `951` inside `integrate_elementary`, replace both calls to `try_integrate_exp_special(expr, var)` with:
```rust
            #[cfg(feature = "specfn")]
            return try_integrate_exp_form_expr(expr, var);
```

### Edit 3B — Fix `m.is_zero() && r.is_one()` Bug in `integrate_z_pow_times_exp_form` (lines 347–368)

Replace lines `347–368` with the exact 3-line formula:
```rust
    if m.is_zero() && r.is_one() {
        return Some(div_by_coeff(orig.clone(), k));
    }
```

### Edit 3C — Fix `try_integrate_product_special` (lines 711–848)

Replace the entire `try_integrate_product_special` function (lines `711–848`) with this clean, sound version that:
- Uses `extract_var_power` (fixing the unsound `sqrt(z^exp)` bug — now `sqrt(z^exp)` computes `exp / 2`, so `sqrt(z^2)` gives `1` and `sqrt(z^3)` gives `3/2`, never `1`!).
- Uses `extract_exp_form` (unlocking all `z^m * (%e^(a*z^r + b))^u` pairs #564–#581!).

```rust
#[cfg(feature = "specfn")]
pub(crate) fn try_integrate_product_special(expr: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() || super::is_proven_non_elementary(expr, var) {
        return None;
    }
    let Expr::Mul(lhs, rhs) = expr else {
        return None;
    };
    for (pow_side, exp_side) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())] {
        if let Some(m) = extract_var_power(pow_side, var)
            && let Some((base, u, outer_v)) = extract_exp_form(exp_side, var)
            && let Some(res) =
                integrate_z_pow_times_exp_form(&m, &base, &u, &outer_v, exp_side, expr, var)
        {
            return Some(res);
        }
    }
    None
}
```

### Edit 3D — Allow Constant Offset `d` in Product-of-Exponentials (`sin.rs:552-558`)

In `try_u_sub`, replace:
```rust
                for factor in factors {
                    if let Some((base, u, outer_v)) = extract_exp_form(factor, var)
                        && let Some((c, d)) = linear_in_symbolic(&u, var)
                        && d.is_zero()
                    {
                        k = Expr::add(k, effective_rate(&base, &c, &outer_v));
```
with (removing `&& d.is_zero()`):
```rust
                for factor in factors {
                    if let Some((base, u, outer_v)) = extract_exp_form(factor, var)
                        && let Some((c, _d)) = linear_in_symbolic(&u, var)
                    {
                        k = Expr::add(k, effective_rate(&base, &c, &outer_v));
```
*(Because $\frac{d}{dz} \prod_i (b_i^{c_i z + d_i})^{v_i} = \left(\sum_i v_i c_i \ln b_i\right) \prod_i (b_i^{c_i z + d_i})^{v_i}$ regardless of $d_i$!)*

### Edit 3E — Add `Sub` Constant RHS in `match_linear_exp_den` and `atan`-of-exp + `(B*e^(cz)+A)/(b*e^(cz)+a)` in `try_u_sub`

1. In `match_linear_exp_den` (`sin.rs:519-526`), add the `is_constant_wrt(b, var)` case for `Expr::Sub(a, b)`:
```rust
        Expr::Sub(a, b) => {
            if is_constant_wrt(a, var)
                && let Some((coef, e, c)) = extract(b)
            {
                return Some((Expr::neg(coef), e, (**a).clone(), c));
            }
            if is_constant_wrt(b, var)
                && let Some((coef, e, c)) = extract(a)
            {
                return Some((coef, e, Expr::neg((**b).clone()), c));
            }
        }
```
Also in `match_linear_exp_den`'s `extract` closure (`sin.rs:494-504`), allow `Mul(b, a)` when `b` is constant w.r.t. `var` (`Expr::Mul(a, b)` with either side constant).

2. In `try_u_sub`'s `Expr::Div(num, den)` arm, right before `let du = differentiate(den, var);` (around line `697`), add:
```rust
            // exp(c*z) / (b*exp(2*c*z) + a) -> atan(b*exp(c*z)/sqrt(a*b)) / (sqrt(a*b)*c)
            if let Some((Expr::E, u_num, v_num)) = extract_exp_form(num, var)
                && v_num.is_one()
                && let Some((c_num, d_num)) = linear_in_symbolic(&u_num, var)
                && d_num.is_zero()
                && let Some((b_coef, _e2, a_const, c_den)) = match_linear_exp_den(den, var)
                && ratsimp(&Expr::sub(c_den, Expr::mul(Expr::int(2), c_num.clone())))
                    .is_ok_and(|z| z.is_zero())
            {
                let sqrt_ab = Expr::sqrt(Expr::mul(a_const, b_coef.clone()));
                let arg = Expr::div(Expr::mul(b_coef, (**num).clone()), sqrt_ab.clone());
                return Some(Expr::div(Expr::atan(arg), Expr::mul(sqrt_ab, c_num)));
            }

            // (B*exp(c*z) + A) / (b*exp(c*z) + a) = A*z/a - (A*b - B*a)*ln(b*exp(c*z) + a)/(a*b*c)
            if let Some((big_b, _en, big_a, c_num)) = match_linear_exp_den(num, var)
                && let Some((b_coef, _ed, a_const, c_den)) = match_linear_exp_den(den, var)
                && !a_const.is_zero()
                && !b_coef.is_zero()
                && !c_den.is_zero()
                && ratsimp(&Expr::sub(c_num, c_den.clone())).is_ok_and(|z| z.is_zero())
            {
                let z = Expr::var(var);
                let term1 = Expr::div(Expr::mul(big_a.clone(), z), a_const.clone());
                let coeff = Expr::sub(
                    Expr::mul(big_a, b_coef.clone()),
                    Expr::mul(big_b, a_const.clone()),
                );
                let denom = Expr::mul(Expr::mul(a_const, b_coef), c_den);
                let term2 = Expr::div(Expr::mul(coeff, Expr::ln((**den).clone())), denom);
                return Some(Expr::sub(term1, term2));
            }
```

---

## Step 4: Verification Commands (Windows + VS Studio at `E:\VS studio`)

Run every command below in order. All must exit `0`:

```powershell
& $env:ComSpec /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul && cd /d E:\Rust\Max && cargo fmt --all && cargo fmt --all -- --check'

& $env:ComSpec /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul && cd /d E:\Rust\Max && cargo clippy --workspace --all-targets --all-features -- -D warnings'

& $env:ComSpec /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul && cd /d E:\Rust\Max && cargo build -p sym-core --no-default-features --features solve,integrate && cargo build -p sym-core --no-default-features --features integrate,specfn,assume'

& $env:ComSpec /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul && cd /d E:\Rust\Max && cargo test --test trigonometric && cargo test --test integrate_elementary && cargo test --test integrate_risch && cargo test --test integrate_defint && cargo test --test integrate_correctness'

& $env:ComSpec /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul && cd /d E:\Rust\Max && cargo test --test golden_parity phase_p3_parity_gates -- --nocapture'

& $env:ComSpec /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul && cd /d E:\Rust\Max && cargo test --test golden_parity phase_p4_parity_gates -- --nocapture'

& $env:ComSpec /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul && cd /d E:\Rust\Max && cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture'

& $env:ComSpec /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul && cd /d E:\Rust\Max && cargo test --workspace --all-features'
```

### Final Gate G4 Completion Checklist

- [ ] `rtest_trig.mac` **>= 80.0%**
- [ ] `rtest_integrate.mac` **>= 50.0%**
- [ ] `G4 diff(F, x) - f == 0 check` **100%** (0 failures)
- [ ] `phase_p3_parity_gates` **>= 75.0%** (no regressions)
- [ ] `docs/audits/PARITY_SCOREBOARD.md` regenerated
- [ ] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, both feature-isolated builds, and `cargo test --workspace --all-features` all exit `0`
