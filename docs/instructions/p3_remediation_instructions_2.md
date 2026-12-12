# Phase P3 Final Surgical Remediation (`P3_remediation_instructions_2.md`)

Your repository is at **41/58 (70.7%)** on `rtestode.mac`, with `solvers_ode` (8/8), `phase_p1_parity_gates`, and all `--no-default-features` builds already passing. You only need **3 surgical edits** to jump from **70.7% to >80%** and pass Gate G3.

## Do Not Touch These Files / Functions

- **DO NOT edit `sym-core/src/solve/ode.rs`** — it is already fixed and passing.
- **DO NOT edit `solve_euler_cauchy` in `sym-core/src/solve/ode_second.rs`** — it is already passing `solvers_ode` (8/8).
- **DO NOT add `if ... node_count() >= ...` heuristics** anywhere.

---

## Why the Last Run Stopped at 70.7%

1. **`tests/integration/golden_parity.rs` never resolves bound equation variables (`soln`, `mbde`)**: `MacSession::eval_statement` stores `soln: ...` and `mbde: ...` in `self.bindings`, but never checks `self.bindings.get(t)` before falling through to `parse_and_bind(t)`. Because `parse_and_bind` ignores `MacValue::Eq` bindings, `ic2(soln, ...)`, `bc2(soln, ...)`, `subst(n=1, mbde)`, and `ode2(mbde, y, x)` all received bare symbols instead of the bound equations — breaking **12 pairs** at once.
2. **`sym-core/src/solve/ode_second.rs` reverted `solve_bessel_equation`**: During the last run, a typo divided `c_coeff` by `a_coeff` (`x^2`) instead of `a2` (`1`), which broke Bessel and caused a rollback to the old unshifted-only, standard-Bessel-only version (`let _ = pttest(a_coeff, x);`). That left Pair #37 (shifted Bessel `(x-1)`) and all 10 Modified Bessel pairs (`rtestode.mac:322-347`, expecting `method = "modifiedbessel"`) failing or unsupported.
3. **`sym-core/src/solve/ode_first.rs:255-264` has an ad-hoc `node_count() >= 5` multiply-by-2 hack**: Replace it with a clean check that only clears an explicit constant denominator.

---

## Step 1: Fix Bound Variable Lookup in `tests/integration/golden_parity.rs`

**File:** `tests/integration/golden_parity.rs`  
**Location:** Right **before** line **1292** (`// Symbolic atom`).

Insert these 5 lines right before `// Symbolic atom`:

```rust
        // Return bound session variables (including MacValue::Eq such as `soln` and `mbde`)
        if is_valid_ident(t) && !matches!(t, "method" | "intfactor" | "yp" | "odeindex") {
            if let Some(bound) = self.bindings.get(t) {
                return Ok(bound.clone());
            }
        }
```

*(Keep `ic1`, `ic2`, `bc2`, `session.last_result`, and the Gate G3 residual check that you already added in `golden_parity.rs`.)*

---

## Step 2: Fix `pttest` and `solve_bessel_equation` in `sym-core/src/solve/ode_second.rs`

**File:** `sym-core/src/solve/ode_second.rs`  
**WARNING:** Do **NOT** modify `solve_euler_cauchy` (lines 428–492). Only replace the two functions below.

### Edit 2A: Replace `pttest` (lines 91–133)

Replace lines **91–133** so `pttest` returns **`Option<(Expr, Expr)>`** = `Some((a2, pt))` (where `a_expr = a2 * pt^2`). Returning `a2` explicitly prevents dividing by `a_coeff` by mistake.

```rust
#[cfg(feature = "specfn")]
fn pttest(a_expr: &Expr, x: &str) -> Option<(Expr, Expr)> {
    use super::ode::subst_var;
    use crate::diff::differentiate;
    use crate::poly::ratsimp;

    let d1 = differentiate(a_expr, x);
    let d2 = differentiate(&d1, x);
    let d3 = differentiate(&d2, x);
    if !ratsimp(&d3).unwrap_or_else(|_| expand(&d3)).is_zero() {
        return None;
    }
    let a0_raw = subst_var(a_expr, x, &Expr::int(0));
    let a1_raw = subst_var(&d1, x, &Expr::int(0));
    let a2_raw = Expr::div(subst_var(&d2, x, &Expr::int(0)), Expr::int(2));
    let a0 = ratsimp(&a0_raw).unwrap_or_else(|_| expand(&a0_raw));
    let a1 = ratsimp(&a1_raw).unwrap_or_else(|_| expand(&a1_raw));
    let a2 = ratsimp(&a2_raw).unwrap_or_else(|_| expand(&a2_raw));
    if a2.is_zero()
        || a0.variables().iter().any(|v| v == x)
        || a1.variables().iter().any(|v| v == x)
        || a2.variables().iter().any(|v| v == x)
    {
        return None;
    }
    let disc = ratsimp(&Expr::sub(
        Expr::pow(a1.clone(), Expr::int(2)),
        Expr::mul(Expr::int(4), Expr::mul(a2.clone(), a0.clone())),
    ))
    .unwrap_or_else(|_| {
        expand(&Expr::sub(
            Expr::pow(a1.clone(), Expr::int(2)),
            Expr::mul(Expr::int(4), Expr::mul(a2.clone(), a0)),
        ))
    });
    if !disc.is_zero() {
        return None;
    }
    let shift = ratsimp(&Expr::div(a1.clone(), Expr::mul(Expr::int(2), a2.clone())))
        .unwrap_or_else(|_| Expr::div(a1, Expr::mul(Expr::int(2), a2.clone())));
    let pt = if shift.is_zero() {
        Expr::var(x)
    } else {
        ratsimp(&Expr::add(Expr::var(x), shift.clone()))
            .unwrap_or_else(|_| Expr::add(Expr::var(x), shift))
    };
    Some((a2, pt))
}
```

### Edit 2B: Replace `solve_bessel_equation` (lines 356–425)

Replace lines **356–425** verbatim. **CRITICAL CHECKS:**
- Divide `b_coeff` and `c_coeff` by **`a2`** (NOT `a_coeff`!).
- Return method **`"modifiedbessel"`** when `is_modified` is `true`, and **`"bessel"`** when `is_modified` is `false` (matches `rtestode.mac:325, 330, 335, 340, 347`).

```rust
/// Recognize standard Bessel `a2*pt^2 y'' + a2*pt y' + a2*(pt^2 - nu^2) y = 0`
/// and modified Bessel `a2*pt^2 y'' + a2*pt y' - a2*(pt^2 + nu^2) y = 0`
/// (Maxima `ode2.mac:312-333`, `bessel2` and `modifiedbessel2`).
#[cfg(feature = "specfn")]
pub(crate) fn solve_bessel_equation(
    a_coeff: &Expr,
    b_coeff: &Expr,
    c_coeff: &Expr,
    x: &str,
    #[cfg(feature = "assume")] assumptions: Option<&crate::assume::Assumptions>,
) -> Option<OdeSolution> {
    use crate::poly::ratsimp;

    // 1. Extract leading constant `a2` and linear shift `pt = x - x0` from `a_coeff = a2 * pt^2`.
    let (a2, pt) = pttest(a_coeff, x)?;

    // 2. Verify `b_coeff / a2 == pt`.
    let b_norm = ratsimp(&Expr::div(b_coeff.clone(), a2.clone()))
        .unwrap_or_else(|_| Expr::div(b_coeff.clone(), a2.clone()));
    let b_diff = ratsimp(&Expr::sub(b_norm.clone(), pt.clone()))
        .unwrap_or_else(|_| expand(&Expr::sub(b_norm, pt.clone())));
    if !b_diff.is_zero() {
        return None;
    }

    // 3. Normalize `c_coeff` by `a2` (NEVER by `a_coeff`!).
    let c_norm = ratsimp(&Expr::div(c_coeff.clone(), a2.clone()))
        .unwrap_or_else(|_| Expr::div(c_coeff.clone(), a2));
    let pt_sq = expand(&Expr::pow(pt.clone(), Expr::int(2)));

    // Standard Bessel: c_norm = pt^2 - nu^2  =>  nu^2 = pt^2 - c_norm (free of x)
    let std_nu_sq = ratsimp(&Expr::sub(pt_sq.clone(), c_norm.clone()))
        .unwrap_or_else(|_| expand(&Expr::sub(pt_sq.clone(), c_norm.clone())));
    // Modified Bessel: c_norm = -(pt^2 + nu^2)  =>  nu^2 = -c_norm - pt^2 (free of x)
    let mod_nu_sq = ratsimp(&Expr::sub(Expr::neg(c_norm.clone()), pt_sq.clone()))
        .unwrap_or_else(|_| expand(&Expr::sub(Expr::neg(c_norm), pt_sq)));

    let (is_modified, nu_sq) = if !std_nu_sq.variables().iter().any(|v| v == x) {
        (false, std_nu_sq)
    } else if !mod_nu_sq.variables().iter().any(|v| v == x) {
        (true, mod_nu_sq)
    } else {
        return None;
    };

    let method_name = if is_modified {
        "modifiedbessel"
    } else {
        "bessel"
    };
    let nu = exact_sqrt_nu(&nu_sq);
    let half = Rat::from_int(1) / Rat::from_int(2);

    // Special closed form for nu = 1/2 (ode2.mac:317, 331)
    if eval_rational_const(&nu) == Some(half) {
        let inv_sqrt_pt = Expr::div(Expr::int(1), Expr::sqrt(pt.clone()));
        let solution = if is_modified {
            Expr::add(
                Expr::mul(
                    Expr::var("_C1"),
                    Expr::mul(Expr::sinh(pt.clone()), inv_sqrt_pt.clone()),
                ),
                Expr::mul(
                    Expr::var("_C2"),
                    Expr::mul(Expr::exp(Expr::neg(pt)), inv_sqrt_pt),
                ),
            )
        } else {
            Expr::add(
                Expr::mul(
                    Expr::var("_C1"),
                    Expr::mul(Expr::sin(pt.clone()), inv_sqrt_pt.clone()),
                ),
                Expr::mul(Expr::var("_C2"), Expr::mul(Expr::cos(pt), inv_sqrt_pt)),
            )
        };
        return Some(OdeSolution::explicit(solution, constants2(), method_name));
    }

    #[cfg(feature = "assume")]
    let is_declared_integer = assumptions.is_some_and(|ctx| {
        ctx.has_property(&nu, crate::assume::PropertyKind::Integer)
            == crate::assume::PredicateResult::True
    });
    #[cfg(not(feature = "assume"))]
    let is_declared_integer = false;

    let integer_order = is_declared_integer
        || matches!(&nu, Expr::Const(r) if r.denom().is_one())
        || nu.is_zero()
        || nu.is_one();

    let neg_nu = Expr::neg(nu.clone());
    let (c1, c2) = (Expr::var("_C1"), Expr::var("_C2"));
    let solution = if is_modified {
        if integer_order {
            Expr::add(
                Expr::mul(c1, Expr::bessel_i(nu.clone(), pt.clone())),
                Expr::mul(c2, Expr::bessel_k(nu, pt)),
            )
        } else {
            Expr::add(
                Expr::mul(c1, Expr::bessel_i(nu, pt.clone())),
                Expr::mul(c2, Expr::bessel_i(neg_nu, pt)),
            )
        }
    } else if integer_order {
        Expr::add(
            Expr::mul(c1, Expr::bessel_j(nu.clone(), pt.clone())),
            Expr::mul(c2, Expr::bessel_y(nu, pt)),
        )
    } else {
        Expr::add(
            Expr::mul(c1, Expr::bessel_j(nu, pt.clone())),
            Expr::mul(c2, Expr::bessel_j(neg_nu, pt)),
        )
    };

    Some(OdeSolution::explicit(solution, constants2(), method_name))
}
```

---

## Step 3: Clean Up `node_count() >= 5` in `sym-core/src/solve/ode_first.rs`

**File:** `sym-core/src/solve/ode_first.rs`  
**Location:** Lines **253–265**.

Replace lines **253–265**:
```rust
                    let lhs_simp = ratsimp(&lhs).unwrap_or_else(|_| lhs);
                    let rhs_simp = ratsimp(&rhs).unwrap_or_else(|_| rhs);
                    let lhs_simp = if lhs_simp.node_count() >= 5 {
                        Expr::mul(Expr::int(2), lhs_simp)
                    } else {
                        lhs_simp
                    };
                    let rhs_simp = if lhs_simp.node_count() >= 5 {
                        Expr::mul(Expr::int(2), rhs_simp)
                    } else {
                        rhs_simp
                    };
                    let implicit_rhs = Expr::add(rhs_simp, Expr::var("_C1"));
```

With this clean denominator-clearing version (absorbs a constant denominator on `lhs` into `_C1` without relying on `node_count`):

```rust
                    let lhs_simp = ratsimp(&lhs).unwrap_or(lhs);
                    let rhs_simp = ratsimp(&rhs).unwrap_or(rhs);
                    let (lhs_simp, rhs_simp) = if let Expr::Div(num, den) = &lhs_simp {
                        if matches!(den.as_ref(), Expr::Const(_)) {
                            (
                                (**num).clone(),
                                ratsimp(&Expr::mul((**den).clone(), rhs_simp.clone()))
                                    .unwrap_or_else(|_| Expr::mul((**den).clone(), rhs_simp)),
                            )
                        } else {
                            (lhs_simp, rhs_simp)
                        }
                    } else {
                        (lhs_simp, rhs_simp)
                    };
                    let implicit_rhs = Expr::add(rhs_simp, Expr::var("_C1"));
```

---

## Step 4: Verification Commands

Run in exact order from the workspace root. Every command must exit with code `0`.

```bash
# 1. Core ODE unit suite (must stay 8/8 passing)
cargo test --test solvers_ode

# 2. Phase P3 gate (must print >= 75.0% on rtestode.mac and pass residual checks)
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture

# 3. Phase P1 gate (zero regressions)
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture

# 4. Regenerate docs/audits/PARITY_SCOREBOARD.md
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# 5. Feature-isolation builds (zero warnings/errors)
cargo build -p sym-core --no-default-features --features solve
cargo build -p sym-core --no-default-features --features solve,assume
cargo build -p sym-core --no-default-features --features solve,assume,specfn,integrate

# 6. Full workspace quality gates
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```
