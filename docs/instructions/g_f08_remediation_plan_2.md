# Gate G-F08 Remediation Plan 2 — Prior-Gate Regression Closure (`G-F03`, `G-F04`, `G-F06`)

**Target Repository:** `maxima-rs` (commit `42737ac`, `origin/main`)  
**Target Gates:** Restore `G-F06` (`rtest_integrate_special.mac`), `G-F03` (`rtest_round.mac`), and `G-F04` (`rtest_sign.mac`) while keeping `G-F05`, `G-F07` (6/6), and `G-F08` (11/11) 100% green  
**Execution Agent:** Antigravity (`Gemini Helium High`)  
**Prerequisite Before:** Phase F09 (`docs/instructions/further_plan-09.md`)

> **Scope Note:** All `G-F08` remediation batches (`R1.0`–`R1.5`) in commit `42737ac` passed cleanly (`G-F07` 6/6, `G-F08` 11/11, `fmt`, `clippy -D warnings`, feature-isolation builds). However, cross-checking `docs/audits/PARITY_SCOREBOARD.md` against `phase_f03_parity_gates`–`phase_f06_parity_gates` in `tests/integration/golden_parity.rs` revealed **3 prior-gate regressions** introduced when Phase F08 promoted special functions to `Expr::SpecialFn` and expanded `Expr::Bfloat`:
>
> | Gate | Suite | Current Score | Required Gate | Root Cause |
> | :--- | :--- | ---: | ---: | :--- |
> | **`G-F06`** | `rtest_integrate_special.mac` | **15/53 (28.3%)** (was 50/53 = 94.3%) | **55.0%** | `sym-core/src/integrate/special.rs` only matches `Expr::Call`, missing `Expr::SpecialFn` |
> | **`G-F03`** | `rtest_round.mac` | **80/101 (79.2%)** | **80.0%** | `eval_rounding_val` (`builtins.rs:4338`) skips `Expr::Bfloat` (e.g., `truncate(0.0b0)`) |
> | **`G-F04`** | `rtest_sign.mac` | **487/656 (74.2%)** | **75.0%** | `csign_structural_mode` (`assume/sign.rs:553`) has zero `Expr::Bfloat` handling (`sign/csign(±1.0b0, 0.0b0)` → `pnz`) |

---

## 1. Hard Invariants (Non-Negotiable)

1. **Zero Failure Masking:** Never modify `tests/integration/golden_parity.rs` thresholds, never add `#[ignore]`, never inflate `Unsupported`.
2. **Pure Rust & Safety:** Zero `.unwrap()` / `.expect()` in production paths.
3. **Feature-Gate Lockstep:** Every `#[cfg(feature = "specfn")]`, `#[cfg(feature = "bfloat")]`, and `#[cfg(feature = "assume")]` guard must compile cleanly under `--no-default-features` and single-feature builds with zero warnings.
4. **Full Prior-Gate Verification:** Run `phase_f03`, `phase_f04`, `phase_f05`, `phase_f06`, `phase_f07`, and `phase_f08` parity gates before regenerating `PARITY_SCOREBOARD.md` and advancing to Phase F09.

---

## 2. Micro-Batch Execution Plan

### Batch R2.1 — Restore `G-F06` (`rtest_integrate_special.mac`: 15/53 → 50/53)

**File:** `sym-core/src/integrate/special.rs`

#### Edit 1 (lines 54–71): Unwrap both `Expr::Call` and `Expr::SpecialFn`, and emit `Expr::SpecialFn` when `specfn` is enabled

Replace `call_fn` and `try_integrate_special` (lines 54–71) with:

```rust
fn call_fn(name: &str, args: Vec<Expr>) -> Expr {
    #[cfg(feature = "specfn")]
    if let Some(kind) = crate::specfn::SpecialFnKind::from_name(name) {
        return Expr::SpecialFn(kind, args);
    }
    Expr::Call(name.to_string(), args)
}

fn as_fn_call(expr: &Expr) -> Option<(&str, &[Expr])> {
    match expr {
        Expr::Call(name, args) => Some((name.as_str(), args.as_slice())),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => Some((kind.as_str(), args.as_slice())),
        _ => None,
    }
}

/// Try to integrate a special-function expression with respect to `var`.
pub(crate) fn try_integrate_special(expr: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    if let Some((name, args)) = as_fn_call(expr) {
        return try_single_call(name, args, var);
    }
    match expr {
        Expr::Mul(a, b) => {
            try_product_special(a, b, var).or_else(|| try_product_special(b, a, var))
        }
        Expr::Div(num, den) => try_quotient_special(num, den, var),
        _ => None,
    }
}
```

#### Edit 2 (lines 287–291): Use `as_fn_call` in `try_product_special`

Replace lines 287–291:
```rust
fn try_product_special(fac: &Expr, other: &Expr, var: &str) -> Option<Expr> {
    let Some((name, args)) = as_fn_call(fac) else {
        return None;
    };
    match (name, args) {
```

#### Edit 3 (lines 445–497): Use `as_fn_call` in `try_quotient_special`

Replace lines 445–497:
```rust
fn try_quotient_special(num: &Expr, den: &Expr, var: &str) -> Option<Expr> {
    // expintegral_ei(a*z) / z^2 -> a * gamma_incomplete(-1, -a*z) - expintegral_ei(a*z) / z
    if let Some((name, args)) = as_fn_call(num)
        && name == "expintegral_ei"
        && let [u] = args
        && let Some((a, d)) = linear_in_symbolic(u, var)
        && !a.is_zero()
        && d.is_zero()
        && matches!(den, Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) && eval_const(p) == Some(Rat::from_int(2)))
    {
        let z = Expr::var(var);
        let t1 = Expr::mul(
            a,
            call_fn(
                "gamma_incomplete",
                vec![Expr::int(-1), Expr::neg(u.clone())],
            ),
        );
        let t2 = Expr::div(num.clone(), z);
        return Some(Expr::sub(t1, t2));
    }

    // exp(u) * expintegral_ei(u) / u -> Ei(u)^2 / 2
    if let Expr::Mul(a, b) = num {
        if let Some((name, args)) = as_fn_call(a.as_ref())
            && name == "expintegral_ei"
            && let [u] = args
            && let Some(k) = ei_du_match(b, den, u, var)
        {
            return Some(Expr::mul(
                k,
                Expr::div(
                    Expr::pow(call_fn("expintegral_ei", vec![u.clone()]), Expr::int(2)),
                    Expr::int(2),
                ),
            ));
        }
        if let Some((name, args)) = as_fn_call(b.as_ref())
            && name == "expintegral_ei"
            && let [u] = args
            && let Some(k) = ei_du_match(a, den, u, var)
        {
            return Some(Expr::mul(
                k,
                Expr::div(
                    Expr::pow(call_fn("expintegral_ei", vec![u.clone()]), Expr::int(2)),
                    Expr::int(2),
                ),
            ));
        }
    }
    None
}
```

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_integrate_special.mac"; cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
```
**Pass Criterion:** `rtest_integrate_special.mac` >= 50/53 (>= 94.3%, gate 55.0%).

---

### Batch R2.2 — Restore `G-F03` (`rtest_round.mac`: 80/101 → >= 81/101)

**File:** `sym-core/src/eval/builtins.rs` (lines 4365–4376, inside `eval_rounding_val`)

Right after the `if let Some(r) = crate::simp::as_const_rat(&re) { ... }` block (line 4375), add `Expr::Bfloat` / `Expr::Neg(Expr::Bfloat)` handling:

```rust
                // Bigfloat constant (including negated bigfloat).
                #[cfg(feature = "bfloat")]
                {
                    let bf_opt = match &re {
                        Expr::Bfloat(bf) => Some((bf, false)),
                        Expr::Neg(inner) => match inner.as_ref() {
                            Expr::Bfloat(bf) => Some((bf, true)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((bf, negated)) = bf_opt {
                        if bf.value == dashu_float::DBig::ZERO {
                            return Value::Expr(Expr::int(0));
                        }
                        let raw_val = bf.to_f64();
                        let val = if negated { -raw_val } else { raw_val };
                        if val.is_finite() && val.abs() < (i128::MAX as f64) {
                            let n_f64 = match name {
                                "floor" => val.floor(),
                                "ceiling" => val.ceil(),
                                "round" => val.round_ties_even(),
                                "truncate" => val.trunc(),
                                _ => unreachable!(),
                            };
                            return Value::Expr(Expr::Const(
                                num_rational::BigRational::from_integer(
                                    num_bigint::BigInt::from(n_f64 as i128),
                                ),
                            ));
                        }
                    }
                }
```

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_round.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```
**Pass Criterion:** `rtest_round.mac` >= 81/101 (>= 80.2%, gate 80.0%).

---

### Batch R2.3 — Restore `G-F04` (`rtest_sign.mac`: 487/656 → >= 493/656)

**File:** `sym-core/src/assume/sign.rs` (lines 554–566, inside `csign_structural_mode`)

Right after the `Expr::Const(r)` arm (line 563), add the `Expr::Bfloat(bf)` arm (`Expr::Neg(Expr::Bfloat(bf))` is already handled via `negate_sign`):

```rust
            #[cfg(feature = "bfloat")]
            Expr::Bfloat(bf) => {
                if bf.is_pos() {
                    Sign::Pos
                } else if bf.is_neg() {
                    Sign::Neg
                } else {
                    Sign::Zero
                }
            }
```

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_sign.mac"; cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
```
**Pass Criterion:** `rtest_sign.mac` >= 493/656 (>= 75.2%, gate 75.0%).

---

### Batch R2.4 — Minor Hygiene (`--no-default-features` Warning & `AGENTS.md` Doc Links)

1. **`sym-core/src/simp/trig.rs` (lines 205–221):** Move `im_sum` inside the `#[cfg(feature = "assume")]` block so `--no-default-features` emits zero unused-variable warnings:
   ```rust
        if has_i && !im_terms.is_empty() {
            #[cfg(feature = "assume")]
            {
                let im_sum = im_terms
                    .into_iter()
                    .reduce(Expr::add)
                    .unwrap_or_else(|| Expr::int(0));
                ctx.assumptions
                    .is_some_and(|a| matches!(a.csign(&im_sum), crate::assume::Sign::Neg))
            }
            #[cfg(not(feature = "assume"))]
            {
                false
            }
        } else {
            false
        }
   ```
2. **`AGENTS.md` (lines 89, 93–96):** Fix moved plan paths:
   - Line 89: `docs/instructions/f03_remediation_instructions.md` → `docs/instructions/old/f03_remediation_instructions.md`
   - Lines 93–96: `docs/instructions/old/further_plan-07.md`..`10.md` → `docs/instructions/further_plan-07.md`..`10.md`

---

### Batch R2.5 — Full Multi-Gate Verification (`G-F03`–`G-F08`), Scoreboard & Closure

Run **every** check below; all commands must exit `0`:

```powershell
# 1. Formatting, clippy & feature-flag isolation (zero warnings)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --no-default-features
cargo build -p sym-core --no-default-features --features specfn
cargo build -p sym-core --no-default-features --features integrate
cargo build -p sym-core --no-default-features --features assume
cargo build -p sym-core --no-default-features --features bfloat
cargo build -p maxima-rs --no-default-features --features specfn

# 2. Full prior-gate regression sweep (G-F03 through G-F08)
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
cargo test --test golden_parity phase_f06_parity_gates -- --nocapture
cargo test --test golden_parity phase_f07_parity_gates -- --nocapture
cargo test --test golden_parity phase_f08_parity_gates -- --nocapture

# 3. Regenerate PARITY_SCOREBOARD.md
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
```

Once all checks exit `0`:
1. Update `AGENTS.md` Section 1 and `README.md` parity summary strictly from the regenerated `docs/audits/PARITY_SCOREBOARD.md` (restoring `rtest_integrate_special.mac` back to `50/53 = 94.3%`).
2. Save this plan to `docs/instructions/g_f08_remediation_plan_2.md`, commit, and push to `origin/main` before starting Phase F09.
