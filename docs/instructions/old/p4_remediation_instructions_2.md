# Phase P4 Gate G4 Final Remediation Instructions (`P4_remediation_instructions_2.md`)

**Target Repository:** `E:\Rust\Max` (`maxima-rs`)  
**Current Scoreboard (after Round 2):**
- `rtest_trig.mac`: **96 / 119 = 80.7%** (Gate G4 >= 80.0% — **PASSED**, keep green)
- `rtest_integrate.mac`: **211 / 441 = 47.8%** (Gate G4 >= 50.0% — **10 pairs short**, need >= 221 / 441)
- `rtestode.mac`: **53 / 68 = 77.9%** (Gate G3 >= 75.0% — **PASSED**, zero regressions)

**Projected Score After These 4 Edits:** **~237–242 / 441 (53.7%–54.9%)**, with **100% of passing indefinite integrals satisfying `diff(F, z) - f == 0`**.

---

## 1. Round-2 Correctness Audit Summary

1. **What worked cleanly in Round 2 (keep as-is):**
   - `Erf`/`Erfc` `eval_f64` in `sym-core/src/specfn/mod.rs` and `.or_else(|| kind.eval_f64(args, env))` in `sym-core/src/expr.rs` are correct.
   - Probe Set B in `tests/integration/golden_parity.rs` is correct.
   - Fixing `m.is_zero() && r.is_one()` to `div_by_coeff(orig.clone(), k)` and removing `&& d.is_zero()` in `sym-core/src/integrate/sin.rs` resolved almost all pairs `#1–#118`.
2. **Why Round 2 stopped at 211/441 (47.8%):**
   - You reached **220/441 (49.9%)**, then hit a `G4 diff(F, x) - f == 0` failure caused **solely** by the temporary `sqrt(z^2) -> z` rewrite (which is mathematically unsound at negative probe points where `sqrt((-1.7)^2) = +1.7 != -1.7`).
   - When rolling back `sqrt(z^2)`, you also added `&& outer_v.is_one()` at `sym-core/src/integrate/sin.rs:554` in `try_integrate_product_special`, which unnecessarily discarded **6–9 sound passing pairs** (`#564, #567, #570, #572, #573, #576`).
3. **Hard Rules for Round 3:**
   - **NEVER** rewrite `sqrt(z^2) -> z` without positive-real assumptions.
   - **NEVER** weaken `tests/integration/golden_parity.rs`, `phase_p4_parity_gates`, or the `diff(F, x) - f == 0` check.
   - **Remember how `parse_maxima` parses exponents:** `5/2`, `((-1)/2)`, and `(-3/2)` may parse as `Expr::Div`, `Expr::Neg`, or `Expr::Const(Rat)`. Always use the `eval_const_rat` helper below instead of matching only `Expr::Const`.
   - **Do NOT put the new helpers behind `#[cfg(feature = "specfn")]`** — they use only elementary functions (`sqrt`, `ln`, `atan`) and must compile cleanly under both `--features "solve,integrate"` and `--features "integrate,specfn,assume"` with zero dead-code warnings under `clippy -D warnings`.

---

## 2. Exact Code Changes

Only **2 files** need edits:
1. `sym-core/src/integrate/sin.rs`
2. `sym-core/src/integrate/mod.rs`

### Task 1: Restore `outer_v` in `try_integrate_product_special` (+6 to +9 pairs: `#564, #567, #570, #572, #573, #576`)

**File:** `sym-core/src/integrate/sin.rs` (around lines 551–560)

Remove the `&& outer_v.is_one()` guard that was added during rollback:

```rust
    for (pow_side, exp_side) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())] {
        if let Some(m) = extract_var_power(pow_side, var)
            && let Some((base, u, outer_v)) = extract_exp_form(exp_side, var)
            && let Some(res) =
                integrate_z_pow_times_exp_form(&m, &base, &u, &outer_v, exp_side, expr, var)
        {
            return Some(res);
        }
    }
```

---

### Task 2: Add Half-Integer Exponential Power Helpers to `sym-core/src/integrate/sin.rs` (+20 pairs)

**File:** `sym-core/src/integrate/sin.rs`

Insert the following 4 helper functions right **after** `match_linear_exp_den` (around line 332, right before `pub(crate) fn try_u_sub`):

```rust
fn eval_const_rat(e: &Expr) -> Option<num_rational::BigRational> {
    use num_traits::Zero;
    match e {
        Expr::Const(r) => Some(r.clone()),
        Expr::Neg(a) => Some(-eval_const_rat(a)?),
        Expr::Add(a, b) => Some(eval_const_rat(a)? + eval_const_rat(b)?),
        Expr::Sub(a, b) => Some(eval_const_rat(a)? - eval_const_rat(b)?),
        Expr::Mul(a, b) => Some(eval_const_rat(a)? * eval_const_rat(b)?),
        Expr::Div(a, b) => {
            let denom = eval_const_rat(b)?;
            if denom.is_zero() {
                None
            } else {
                Some(eval_const_rat(a)? / denom)
            }
        }
        _ => None,
    }
}

/// Returns `Some(m)` when `e` is a half-integer `m / 2` with odd `m` in `[-5, 5]`.
fn half_int_odd_numer(e: &Expr) -> Option<i64> {
    use num_traits::ToPrimitive;
    let r = eval_const_rat(e)?;
    if r.denom().to_i64()? != 2 {
        return None;
    }
    let m = r.numer().to_i64()?;
    if matches!(m, -5 | -3 | -1 | 1 | 3 | 5) {
        Some(m)
    } else {
        None
    }
}

/// Match `b * base^(c*var + d) + a` (any constant `base`, including `%e`).
/// Returns `(b_coef, exp_expr, a_const, eff_rate)` where `eff_rate = c` for `%e`
/// and `c * ln(base)` for general `base`.
fn match_linear_general_exp(expr: &Expr, var: &str) -> Option<(Expr, Expr, Expr, Expr)> {
    let extract = |term: &Expr| -> Option<(Expr, Expr, Expr)> {
        if let Some((base, u, outer)) = extract_exp_form(term, var)
            && outer.is_one()
            && let Some((c, _d)) = linear_in_symbolic(&u, var)
        {
            let rate = effective_rate(&base, &c, &outer);
            if !rate.is_zero() {
                return Some((Expr::int(1), term.clone(), rate));
            }
        }
        if let Expr::Mul(lhs, rhs) = term {
            for (const_side, exp_side) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())]
            {
                if is_constant_wrt(const_side, var)
                    && let Some((base, u, outer)) = extract_exp_form(exp_side, var)
                    && outer.is_one()
                    && let Some((c, _d)) = linear_in_symbolic(&u, var)
                {
                    let rate = effective_rate(&base, &c, &outer);
                    if !rate.is_zero() {
                        return Some((const_side.clone(), exp_side.clone(), rate));
                    }
                }
            }
        }
        None
    };

    match expr {
        Expr::Add(lhs, rhs) => {
            if is_constant_wrt(lhs, var)
                && let Some((b_coef, e_expr, rate)) = extract(rhs)
            {
                return Some((b_coef, e_expr, (**lhs).clone(), rate));
            }
            if is_constant_wrt(rhs, var)
                && let Some((b_coef, e_expr, rate)) = extract(lhs)
            {
                return Some((b_coef, e_expr, (**rhs).clone(), rate));
            }
            None
        }
        Expr::Sub(lhs, rhs) => {
            if is_constant_wrt(lhs, var)
                && let Some((b_coef, e_expr, rate)) = extract(rhs)
            {
                return Some((Expr::neg(b_coef), e_expr, (**lhs).clone(), rate));
            }
            if is_constant_wrt(rhs, var)
                && let Some((b_coef, e_expr, rate)) = extract(lhs)
            {
                return Some((b_coef, e_expr, Expr::neg((**rhs).clone()), rate));
            }
            None
        }
        _ => None,
    }
}

/// Integrate `(b * base^(c*z + d) + a)^(m / 2)` for odd `m in {-5, -3, -1, 1, 3, 5}`.
/// Covers rtest_integrate.mac #463, #469-#472, #474-#475, #477-#478, #480, #486-#487.
pub(crate) fn try_integrate_exp_half_pow(base: &Expr, exp: &Expr, var: &str) -> Option<Expr> {
    let m = half_int_odd_numer(exp)?;
    let (_b_coef, _exp_expr, a_const, rate) = match_linear_general_exp(base, var)?;
    if a_const.is_zero() || rate.is_zero() {
        return None;
    }

    let w = Expr::sqrt(base.clone());
    let sqrt_a = Expr::sqrt(a_const.clone());
    let log_arg = Expr::div(
        Expr::sub(w.clone(), sqrt_a.clone()),
        Expr::add(w.clone(), sqrt_a.clone()),
    );
    // Base: I_{-1/2} = ln((w - sqrt(a)) / (w + sqrt(a))) / (rate * sqrt(a))
    let i_neg_half = Expr::div(Expr::ln(log_arg), Expr::mul(rate.clone(), sqrt_a));

    let res = match m {
        -1 => i_neg_half,
        1 => {
            // I_{1/2} = 2*w/rate + a*I_{-1/2}
            let t = Expr::div(Expr::mul(Expr::int(2), w), rate);
            Expr::add(t, Expr::mul(a_const, i_neg_half))
        }
        3 => {
            // I_{3/2} = 2*w^3/(3*rate) + a*(2*w/rate + a*I_{-1/2})
            let i_half = Expr::add(
                Expr::div(Expr::mul(Expr::int(2), w.clone()), rate.clone()),
                Expr::mul(a_const.clone(), i_neg_half),
            );
            let t = Expr::div(
                Expr::mul(Expr::int(2), Expr::pow(w, Expr::int(3))),
                Expr::mul(Expr::int(3), rate),
            );
            Expr::add(t, Expr::mul(a_const, i_half))
        }
        5 => {
            // I_{5/2} = 2*w^5/(5*rate) + a*I_{3/2}
            let i_half = Expr::add(
                Expr::div(Expr::mul(Expr::int(2), w.clone()), rate.clone()),
                Expr::mul(a_const.clone(), i_neg_half),
            );
            let i_3half = Expr::add(
                Expr::div(
                    Expr::mul(Expr::int(2), Expr::pow(w.clone(), Expr::int(3))),
                    Expr::mul(Expr::int(3), rate.clone()),
                ),
                Expr::mul(a_const.clone(), i_half),
            );
            let t = Expr::div(
                Expr::mul(Expr::int(2), Expr::pow(w, Expr::int(5))),
                Expr::mul(Expr::int(5), rate),
            );
            Expr::add(t, Expr::mul(a_const, i_3half))
        }
        -3 => {
            // I_{-3/2} = (I_{-1/2} + 2/(rate*w)) / a
            let term = Expr::div(Expr::int(2), Expr::mul(rate, w));
            Expr::div(Expr::add(i_neg_half, term), a_const)
        }
        -5 => {
            // I_{-5/2} = (I_{-3/2} + 2/(3*rate*w^3)) / a
            let i_neg_3half = Expr::div(
                Expr::add(
                    i_neg_half,
                    Expr::div(Expr::int(2), Expr::mul(rate.clone(), w.clone())),
                ),
                a_const.clone(),
            );
            let term = Expr::div(
                Expr::int(2),
                Expr::mul(Expr::int(3), Expr::mul(rate, Expr::pow(w, Expr::int(3)))),
            );
            Expr::div(Expr::add(i_neg_3half, term), a_const)
        }
        _ => return None,
    };
    Some(res)
}

/// Integrate `(b * %e^(2*c*z) + a)^(m / 2) * %e^(c*z)` for odd `m in {-5, -3, -1, 1, 3, 5}`.
/// Covers rtest_integrate.mac #525-#530, #537-#538.
fn try_integrate_exp_quad_half_pow(f: &Expr, h: &Expr, var: &str) -> Option<Expr> {
    let (base, exp_expr) = match f {
        Expr::Pow(b, e) if is_constant_wrt(e, var) => (b.as_ref(), (**e).clone()),
        Expr::Sqrt(b) => (b.as_ref(), Expr::frac(1, 2)),
        _ => return None,
    };
    let m = half_int_odd_numer(&exp_expr)?;
    let (Expr::E, u_h, v_h) = extract_exp_form(h, var)? else {
        return None;
    };
    if !v_h.is_one() {
        return None;
    }
    let (c_h, d_h) = linear_in_symbolic(&u_h, var)?;
    if c_h.is_zero() || !d_h.is_zero() {
        return None;
    }
    let (b_coef, _e2, a_const, c_base) = match_linear_exp_den(base, var)?;
    if a_const.is_zero() || b_coef.is_zero() {
        return None;
    }
    if !crate::poly::ratsimp(&Expr::sub(c_base, Expr::mul(Expr::int(2), c_h.clone())))
        .is_ok_and(|z| z.is_zero())
    {
        return None;
    }

    let u = h.clone();
    let r = Expr::sqrt(base.clone());
    let sqrt_b = Expr::sqrt(b_coef.clone());
    let sqrt_a = Expr::sqrt(a_const.clone());
    let j_neg_half = Expr::div(
        Expr::ln(Expr::div(
            Expr::add(Expr::mul(sqrt_b.clone(), u.clone()), r.clone()),
            sqrt_a,
        )),
        Expr::mul(c_h.clone(), sqrt_b),
    );

    let res = match m {
        -1 => j_neg_half,
        1 => {
            // J_{1/2} = u*R/(2*c) + (a/2)*J_{-1/2}
            let t1 = Expr::div(Expr::mul(u, r), Expr::mul(Expr::int(2), c_h));
            let t2 = Expr::mul(Expr::div(a_const, Expr::int(2)), j_neg_half);
            Expr::add(t1, t2)
        }
        3 => {
            // J_{3/2} = u*base^(3/2)/(4*c) + (3*a/4)*J_{1/2}
            let j_half = Expr::add(
                Expr::div(Expr::mul(u.clone(), r), Expr::mul(Expr::int(2), c_h.clone())),
                Expr::mul(Expr::div(a_const.clone(), Expr::int(2)), j_neg_half),
            );
            let t1 = Expr::div(
                Expr::mul(u, Expr::pow(base.clone(), Expr::frac(3, 2))),
                Expr::mul(Expr::int(4), c_h),
            );
            let t2 = Expr::mul(
                Expr::div(Expr::mul(Expr::int(3), a_const), Expr::int(4)),
                j_half,
            );
            Expr::add(t1, t2)
        }
        5 => {
            // J_{5/2} = u*base^(5/2)/(6*c) + (5*a/6)*J_{3/2}
            let j_half = Expr::add(
                Expr::div(Expr::mul(u.clone(), r), Expr::mul(Expr::int(2), c_h.clone())),
                Expr::mul(Expr::div(a_const.clone(), Expr::int(2)), j_neg_half),
            );
            let j_3half = Expr::add(
                Expr::div(
                    Expr::mul(u.clone(), Expr::pow(base.clone(), Expr::frac(3, 2))),
                    Expr::mul(Expr::int(4), c_h.clone()),
                ),
                Expr::mul(
                    Expr::div(Expr::mul(Expr::int(3), a_const.clone()), Expr::int(4)),
                    j_half,
                ),
            );
            let t1 = Expr::div(
                Expr::mul(u, Expr::pow(base.clone(), Expr::frac(5, 2))),
                Expr::mul(Expr::int(6), c_h),
            );
            let t2 = Expr::mul(
                Expr::div(Expr::mul(Expr::int(5), a_const), Expr::int(6)),
                j_3half,
            );
            Expr::add(t1, t2)
        }
        -3 => {
            // J_{-3/2} = u / (a*c*R)
            Expr::div(u, Expr::mul(Expr::mul(a_const, c_h), r))
        }
        -5 => {
            // J_{-5/2} = u/(3*a*c*R^3) + 2*u/(3*a^2*c*R)
            let t1 = Expr::div(
                u.clone(),
                Expr::mul(
                    Expr::mul(Expr::int(3), Expr::mul(a_const.clone(), c_h.clone())),
                    Expr::pow(r.clone(), Expr::int(3)),
                ),
            );
            let t2 = Expr::div(
                Expr::mul(Expr::int(2), u),
                Expr::mul(
                    Expr::mul(
                        Expr::int(3),
                        Expr::mul(Expr::pow(a_const, Expr::int(2)), c_h),
                    ),
                    r,
                ),
            );
            Expr::add(t1, t2)
        }
        _ => return None,
    };
    Some(res)
}
```

---

### Task 3: Wire the 4 Families into `sin.rs` and `mod.rs`

#### 3A. Wire `try_integrate_exp_quad_half_pow` into `try_u_sub` (`Expr::Mul` arm)
**File:** `sym-core/src/integrate/sin.rs` (inside `try_u_sub` -> `Expr::Mul(lhs, rhs)` loop `for (f, h) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())]`, right at the top of the `for` loop body):

```rust
            for (f, h) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())] {
                if let Some(res) = try_integrate_exp_quad_half_pow(f, h, var) {
                    return Some(res);
                }
```

#### 3B. Add the 2 exponential quotient rules in `try_u_sub` (`Expr::Div` arm) (+2 pairs: `#439`, `#514`)
**File:** `sym-core/src/integrate/sin.rs` (inside `try_u_sub` -> `Expr::Div(num, den)`, right **after** the `atan` block around line 474):

```rust
            // #439: %e^(2*c*z) / (b*%e^(c*z) + a)
            //   = (b*%e^(c*z) + a)/(b^2*c) - a*ln(b*%e^(c*z) + a)/(b^2*c)
            if let Some((Expr::E, u_num, v_num)) = extract_exp_form(num, var)
                && v_num.is_one()
                && let Some((c_num, d_num)) = linear_in_symbolic(&u_num, var)
                && d_num.is_zero()
                && let Some((b_coef, _ed, a_const, c_den)) = match_linear_exp_den(den, var)
                && !b_coef.is_zero()
                && !c_den.is_zero()
                && ratsimp(&Expr::sub(c_num, Expr::mul(Expr::int(2), c_den.clone())))
                    .is_ok_and(|z| z.is_zero())
            {
                let b2c = Expr::mul(Expr::pow(b_coef, Expr::int(2)), c_den);
                let t1 = Expr::div((**den).clone(), b2c.clone());
                let t2 = Expr::div(Expr::mul(a_const, Expr::ln((**den).clone())), b2c);
                return Some(Expr::sub(t1, t2));
            }
            // #514: (%e^(c*z))^(1/2) / (b*%e^(c*z) + a)
            //   = 2*atan(b*sqrt(%e^(c*z))/sqrt(a*b)) / (c*sqrt(a*b))
            if let Some((Expr::E, u_num, v_num)) = extract_exp_form(num, var)
                && let Some((c_num, d_num)) = linear_in_symbolic(&u_num, var)
                && d_num.is_zero()
                && let Some((b_coef, _ed, a_const, c_den)) = match_linear_exp_den(den, var)
                && !a_const.is_zero()
                && !b_coef.is_zero()
                && !c_den.is_zero()
                && ratsimp(&Expr::sub(
                    Expr::mul(Expr::int(2), Expr::mul(v_num, c_num)),
                    c_den.clone(),
                ))
                .is_ok_and(|z| z.is_zero())
            {
                let sqrt_ab = Expr::sqrt(Expr::mul(a_const, b_coef.clone()));
                let arg = Expr::div(Expr::mul(b_coef, (**num).clone()), sqrt_ab.clone());
                return Some(Expr::div(
                    Expr::mul(Expr::int(2), Expr::atan(arg)),
                    Expr::mul(c_den, sqrt_ab),
                ));
            }
```

#### 3C. Wire `try_integrate_exp_half_pow` into `Expr::Sqrt` in `sin::integrate_elementary`
**File:** `sym-core/src/integrate/sin.rs` (lines 609–619, inside `Expr::Sqrt(u)`):

```rust
        Expr::Sqrt(u) => {
            if let Some(a) = linear_coeff_expr(u, var) {
                let uu = (**u).clone();
                let numer = Expr::mul(Expr::int(2), Expr::pow(uu, Expr::frac(3, 2)));
                return Some(Expr::div(numer, Expr::mul(Expr::int(3), a)));
            }
            if let Some(r) = try_integrate_exp_half_pow(u, &Expr::frac(1, 2), var) {
                return Some(r);
            }
            #[cfg(feature = "specfn")]
            return try_integrate_exp_form_expr(expr, var);
            #[cfg(not(feature = "specfn"))]
            None
        }
```

#### 3D. Wire `try_integrate_exp_half_pow` into `integrate_pow` in `sym-core/src/integrate/mod.rs`
**File:** `sym-core/src/integrate/mod.rs` (around line 540, inside `fn integrate_pow`, right **before** `if let Some(r) = sin::integrate_elementary(expr, var)`):

```rust
    if let Some(r) = sin::try_integrate_exp_half_pow(base, exp, var) {
        return r;
    }
```

---

## 3. Verification & Gate G4 Checklist (Windows VS Studio Toolchain)

Run these commands from `E:\Rust\Max` inside a VS Developer Command Prompt (or via `cmd /c "call \"E:\VS studio\Common7\Tools\VsDevCmd.bat\" -arch=x64 && ..."`):

1. **Run the Gate G4 parity test first** (confirms `rtest_trig >= 80.0%`, `rtest_integrate >= 50.0%`, and **100% `diff(F, x) - f == 0`**):
   ```bat
   cargo test --test golden_parity -- --ignored phase_p4_parity_gates --nocapture
   ```
2. **Regenerate `docs/audits/PARITY_SCOREBOARD.md`** (using the existing parity scoreboard generator/test if present, or update the recorded numbers from `golden_parity`).
3. **Run all regression and feature-matrix checks:**
   ```bat
   cargo test --test golden_parity -- --ignored phase_p3_parity_gates --nocapture
   cargo test --test integrate_elementary --test integrate_risch --test integrate_defint --test integrate_correctness --test trigonometric
   cargo check --no-default-features --features "solve,integrate"
   cargo check --no-default-features --features "integrate,specfn,assume"
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   ```

All 6 commands must exit with code `0`. If `phase_p4_parity_gates` passes with `rtest_integrate.mac >= 50.0%` and `rtest_trig.mac >= 80.0%`, Gate G4 is **100% complete**.
