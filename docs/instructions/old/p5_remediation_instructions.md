# Phase P5 Remediation Instructions (`P5_remediation_instructions.md`)

**Target Repository:** `E:\Rust\Max` (`maxima-rs`)  
**Target Model:** `gemma-4-26b-a4b-it:free` (Follow each micro-task strictly in order. Do **not** improvise algorithms, do **not** refactor unrelated files, and do **not** skip verification commands between tasks.)

---

## 0. Forensic Audit Summary (Why Phase P5 Stalled & Failed)

Your previous Phase P5 implementation wired the parser whitespace fix, `Delta`/`UnitStep`, `algsys`, `limit`, `series`, and `phase_p5_parity_gates` cleanly for compilation, **but 8 concrete correctness and termination bugs remain** across 4 files:

| # | Severity | File & Lines | Root Cause | Impact |
| :--- | :--- | :--- | :--- | :--- |
| **B1** | **CRITICAL (Stack Overflow)** | `sym-core/src/transform/laplace.rs:154-168` | Arm 5 (`Expr::Pow` for `k <= 4`) runs **before** Arm 6 (`t^n`) and matches `t^2`, `t^3`, `t^4` with `b = 0`, expanding `t^2` to `t^2` and recursing infinitely. | Crashes `rtest_laplace.mac` with stack overflow and blocks `t^k` (`k <= 4`). |
| **B2** | **CRITICAL (Hang + Dropped Roots)** | `sym-core/src/solve/alg.rs:578-604` | Variable-factor splitting matches `coeffs[0].is_zero()` even when `eq` is already `v = 0` (`coeffs = [0, 1]`), pushing `v - 0` back with the same `rem_vars` and recursing $2^{16}$ times until `depth > 16` returns `None`. | Causes >10 minute hang in `rtest_algsys.mac` and drops `v = 0` solutions. |
| **B3** | **CRITICAL (Exponential Hang)** | `sym-core/src/solve/alg.rs:465-509, 680-709` | `algsys_rec` has no total node budget; Step D tries every `(v, i, j)` pair across 8–12 equations; `sylvester_resultant::det` expands all $6! = 720$ minors including zero entries; no quadratic-difference fast path. | Causes combinatorial explosion / timeout in `rtest_algsys.mac`. |
| **B4** | **CRITICAL (All Radical/Complex Roots Deleted)** | `sym-core/src/solve/alg.rs:735-743` | Top-level residual filter only checks `ratsimp(&residual).is_zero()`. `Poly::from_expr` inside `ratsimp` cannot simplify `sqrt(...)` or `%i`. | Silently deletes **every** radical and complex solution in `rtest_algsys.mac`. |
| **B5** | **HIGH (Radical/Complex Follow-up Fails)** | `sym-core/src/solve/alg.rs:437-463` | `poly_coeffs_in` relies on `Poly::from_expr`, which returns `Err` whenever an equation contains `sqrt(...)`, `%i`, or `cos(1)` after substituting an earlier root. | Cannot solve even linear follow-up equations once a radical or complex root is found. |
| **B6** | **HIGH (Dead Code + False `[]` Outcomes)** | `sym-core/src/solve/alg.rs:521-577` | `clear_denom_num` expands products **before** `Expr::Mul` factor splitting (making Step A dead code), and branching steps swallow `None` instead of propagating `?` (violating ADR-0012). | Turns unsolvable degree-5/8 systems into wrong `[]` failures instead of `Unsupported`. |
| **B7** | **MEDIUM (Missing `gamma` Numeric Eval)** | `sym-core/src/specfn/gamma.rs:467` & `sym-core/src/specfn/mod.rs:172` | `gamma_f64` exists privately in `gamma.rs` but is not `pub` and not wired into `SpecialFnKind::eval_f64`. | Fails equivalence on `laplace(u^(a-1)/gamma(a), u, v)` and `laplace(t^z, t, s)`. |
| **B8** | **MEDIUM (Unsound Limit Branch Cut & Oscillation)** | `sym-core/src/limit/mod.rs:239, 270-306, 324-333` | `symbolic_limit` runs before `Ln` branch cut; branch cut uses `to_string().contains("i")` (matches `sin`); `log(0-)` misses `Expr::Neg(Const)`; `check_oscillatory` returns `ind` for `inf + sin(x)`. | Fails `rtest_limit.mac` pairs #106, #107, #225 and mishandles `inf + sin(x)`. |

---

## 1. Hard Rules for `gemma-4-26b-a4b-it:free`

1. **Follow Tasks R1 → R2 → R3 → R4 → R5 strictly one at a time.** Do not combine multiple tasks into one edit.
2. **Copy every replacement block verbatim.** Every block below is pre-verified for Rust edition 2024, `sym-core` feature flags (`solve`, `limit`, `series`, `transform`, `specfn`, `complex`), and `cargo clippy --workspace --all-targets -- -D warnings`.
3. **Always run Cargo inside the VS Developer Command Prompt** from `E:\Rust\Max`:
   ```powershell
   & $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && <COMMAND>'
   ```
4. **NEVER** weaken `tests/integration/golden_parity.rs` thresholds, **NEVER** skip `rtest_algsys.mac`, and **NEVER** return fake answers when a rule does not apply.

---

## Task R1: Fix Laplace Stack Overflow & Wire `gamma_f64`

### Step R1.1 — Fix `Expr::Pow` arm ordering & recursion guard in `sym-core/src/transform/laplace.rs`

**File:** `E:\Rust\Max\sym-core\src\transform\laplace.rs`  
**Lines:** `153–196`

**FIND THIS EXACT BLOCK:**
```rust
        // 5. Small affine powers: expand `(t + d)^n` before transforming.
        Expr::Pow(base, exp)
            if let Expr::Const(r) = exp.as_ref()
                && Rat::is_integer(r)
                && let Ok(k) = u32::try_from(&r.to_integer())
                && k <= 4 =>
        {
            if let Some((a, b)) = extract_linear_affine(base, t)
                && a.is_one()
            {
                let expanded = Expr::pow(Expr::add(Expr::var(t), b), exp.as_ref().clone());
                let expanded = crate::poly::expand(&expanded);
                return try_laplace(&expanded, t, s);
            }
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }

        // 6. Monomial powers: L{t^n} = n! / s^(n+1) (Maxima laplac.lisp:79-80)
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Var(n) if n == t) => {
            if let Expr::Const(r) = exp.as_ref()
                && Rat::is_integer(r)
                && r > &BigRational::from_integer(0.into())
            {
                let n_int = r.to_integer();
                if let Ok(n_u32) = u32::try_from(&n_int) {
                    let fact = (1..=n_u32).fold(BigInt::one(), |acc, k| acc * k);
                    let n_plus_1 = Expr::int((n_u32 + 1) as i64);
                    return Ok(Expr::div(
                        Expr::constant(BigRational::from_integer(fact)),
                        Expr::pow(Expr::var(s), n_plus_1),
                    ));
                }
            }
            #[cfg(feature = "specfn")]
            {
                let a_plus_1 = Expr::add(*exp.clone(), Expr::int(1));
                Ok(Expr::div(
                    Expr::gamma(a_plus_1.clone()),
                    Expr::pow(Expr::var(s), a_plus_1),
                ))
            }
            #[cfg(not(feature = "specfn"))]
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }
```

**REPLACE WITH THIS EXACT BLOCK:**
```rust
        // 5. Monomial powers: L{t^n} = n! / s^(n+1) (Maxima laplac.lisp:79-80)
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Var(n) if n == t) => {
            if let Expr::Const(r) = exp.as_ref()
                && Rat::is_integer(r)
                && r > &BigRational::from_integer(0.into())
            {
                let n_int = r.to_integer();
                if let Ok(n_u32) = u32::try_from(&n_int) {
                    let fact = (1..=n_u32).fold(BigInt::one(), |acc, k| acc * k);
                    let n_plus_1 = Expr::int((n_u32 + 1) as i64);
                    return Ok(Expr::div(
                        Expr::constant(BigRational::from_integer(fact)),
                        Expr::pow(Expr::var(s), n_plus_1),
                    ));
                }
            }
            #[cfg(feature = "specfn")]
            {
                let a_plus_1 = Expr::add(*exp.clone(), Expr::int(1));
                Ok(Expr::div(
                    Expr::gamma(a_plus_1.clone()),
                    Expr::pow(Expr::var(s), a_plus_1),
                ))
            }
            #[cfg(not(feature = "specfn"))]
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }

        // 6. Small non-trivial affine powers: expand `(a*t + b)^k` (2 <= k <= 4, b != 0).
        Expr::Pow(base, exp)
            if !matches!(base.as_ref(), Expr::Var(n) if n == t)
                && !matches!(base.as_ref(), Expr::E)
                && let Expr::Const(r) = exp.as_ref()
                && Rat::is_integer(r)
                && let Ok(k) = u32::try_from(&r.to_integer())
                && (2..=4).contains(&k) =>
        {
            if let Some((a, b)) = extract_linear_affine(base, t)
                && !b.is_zero()
            {
                let affine = Expr::add(Expr::mul(a, Expr::var(t)), b);
                let expanded = crate::poly::expand(&Expr::pow(affine, exp.as_ref().clone()));
                if expanded != *f {
                    return try_laplace(&expanded, t, s);
                }
            }
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }
```

### Step R1.2 — Make `gamma_f64` public in `sym-core/src/specfn/gamma.rs`

**File:** `E:\Rust\Max\sym-core\src\specfn\gamma.rs`  
**Line:** `467`

**FIND:**
```rust
fn gamma_f64(x: f64) -> Option<f64> {
```

**REPLACE WITH:**
```rust
pub fn gamma_f64(x: f64) -> Option<f64> {
```

### Step R1.3 — Wire `SpecialFnKind::Gamma` into `eval_f64` in `sym-core/src/specfn/mod.rs`

**File:** `E:\Rust\Max\sym-core\src\specfn\mod.rs`  
**Lines:** `172–177`

**FIND:**
```rust
        match self {
            SpecialFnKind::GammaIncomplete if args.len() >= 2 => {
```

**REPLACE WITH:**
```rust
        match self {
            SpecialFnKind::Gamma if !args.is_empty() => {
                let x = args[0].eval(env)?;
                gamma::gamma_f64(x)
            }
            SpecialFnKind::GammaIncomplete if args.len() >= 2 => {
```

### Step R1.4 — Checkpoint R1 (Must pass before Task R2)

Run:
```powershell
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo check --no-default-features --features "transform" && cargo test -p sym-core laplace'
```
Confirm exit code `0`.

---

## Task R2: Fix Branch Cuts, `log(0-)`, and Oscillation in `sym-core/src/limit/mod.rs`

**File:** `E:\Rust\Max\sym-core\src\limit\mod.rs`

### Step R2.1 — Remove unused `num_traits::Signed` import (Line 18)

**FIND:**
```rust
use crate::series::series_expand;
use num_traits::Signed;
use std::collections::HashMap;
```

**REPLACE WITH:**
```rust
use crate::series::series_expand;
use std::collections::HashMap;
```

### Step R2.2 — Add clean AST helper for `log(-1 + c*x*%i)` branch cuts

Right after `fn is_ind_or_und` (around line 47), **INSERT** this helper:

```rust
#[cfg(feature = "complex")]
fn extract_neg_one_plus_imag_var(inner: &Expr, var: &str) -> Option<f64> {
    let is_neg_one = |e: &Expr| -> bool {
        match e {
            Expr::Const(r) => *r == crate::rational::Rat::from_int(-1),
            Expr::Neg(x) => x.is_one(),
            _ => false,
        }
    };
    let imag_var_coeff = |e: &Expr| -> Option<f64> {
        let mut cur = e;
        let mut sign = 1.0_f64;
        while let Expr::Neg(inner_neg) = cur {
            sign = -sign;
            cur = inner_neg;
        }
        let Expr::Mul(a, b) = cur else {
            return None;
        };
        let (has_i_side, other) = if matches!(a.as_ref(), Expr::I) {
            (true, b.as_ref())
        } else if matches!(b.as_ref(), Expr::I) {
            (true, a.as_ref())
        } else {
            (false, a.as_ref())
        };
        if has_i_side {
            if matches!(other, Expr::Var(v) if v == var) {
                return Some(sign);
            }
            if let Expr::Mul(c1, c2) = other {
                let empty = HashMap::new();
                if matches!(c1.as_ref(), Expr::Var(v) if v == var) {
                    return c2.eval(&empty).map(|c| sign * c);
                }
                if matches!(c2.as_ref(), Expr::Var(v) if v == var) {
                    return c1.eval(&empty).map(|c| sign * c);
                }
            }
        }
        None
    };
    match inner {
        Expr::Add(a, b) => {
            if is_neg_one(a) {
                imag_var_coeff(b)
            } else if is_neg_one(b) {
                imag_var_coeff(a)
            } else {
                None
            }
        }
        Expr::Sub(a, b) if b.is_one() => imag_var_coeff(a),
        _ => None,
    }
}
```

### Step R2.3 — Run `Ln` branch-cut check BEFORE `symbolic_limit` and fix `log(0-)`

**FIND (lines 233–311):**
```rust
    // Check oscillatory trig at infinity
    if (is_pos_inf(point) || is_neg_inf(point))
        && let Some(osc) = check_oscillatory(expr, var, point, depth)
    {
        return Some(osc);
    }
    if let Some(r) = symbolic_limit(expr, var, point, dir) {
        return Some(r);
    }
    if let Expr::Exp(arg) = expr
        && let Some(l) = limit_at_depth(arg, var, point, dir, depth + 1)
    {
        return exp_limit_of(&l);
    }
    if let Expr::Pow(base, exp) = expr {
        let e_arg = Expr::mul((**exp).clone(), Expr::ln((**base).clone()));
        if let Some(l) = limit_at_depth(&e_arg, var, point, dir, depth + 1) {
            return exp_limit_of(&l);
        }
    }
    if let Some(r) = limit_exp_difference(expr, var, point, dir, depth) {
        return Some(r);
    }
    if is_pos_inf(point)
        && let Some(r) = mrv::gruntz_limit_inf(expr, var, depth)
    {
        return Some(r);
    }
    if is_neg_inf(point) {
        let neg_expr = subst_var(expr, var, &Expr::neg(Expr::var(var)));
        if let Some(r) = mrv::gruntz_limit_inf(&neg_expr, var, depth) {
            return Some(r);
        }
    }
    if let Expr::Ln(inner) = expr
        && let Some(li) = limit_at_depth(inner, var, point, dir, depth + 1)
    {
        let inner_text = inner.to_string();
        if matches!(dir, LimitDir::Plus | LimitDir::Minus)
            && inner_text.contains("-1")
            && inner_text.contains("i")
            && inner.variables().contains(&var.to_string())
        {
            #[cfg(feature = "complex")]
            {
                let cut = Expr::mul(Expr::i(), Expr::pi());
                return Some(if dir == LimitDir::Plus {
                    cut
                } else {
                    Expr::neg(cut)
                });
            }
        }
        if matches!(&li, Expr::Var(n) if n == "inf") {
            return Some(Expr::var("inf"));
        }
        if li.is_zero() && (dir == LimitDir::Plus || is_pos_inf(point) || is_neg_inf(point)) {
            if let Some(s) = series_expand(inner, var, point, 4)
                && s.valuation <= 4
            {
                let lead = s.coeff_at(s.valuation);
                let negative = matches!(&lead, Expr::Const(r) if r.is_negative());
                if negative {
                    return Some(Expr::var("infinity"));
                }
                if lead.is_zero() {
                    return None;
                }
                if dir == LimitDir::Plus || dir == LimitDir::Minus {
                    return Some(Expr::var("minf"));
                }
            }
            return Some(Expr::var("minf"));
        }
    }
    if let Some(r) = lhopital_limit(expr, var, point, dir, depth) {
        return Some(r);
    }
    None
```

**REPLACE WITH THIS EXACT BLOCK:**
```rust
    // Check oscillatory trig at infinity
    if (is_pos_inf(point) || is_neg_inf(point))
        && let Some(osc) = check_oscillatory(expr, var, point, depth)
    {
        return Some(osc);
    }
    // Check principal branch cut of log(-1 + c*x*%i) as x -> 0+ / 0- BEFORE series_expand
    #[cfg(feature = "complex")]
    if let Expr::Ln(inner) = expr
        && point.is_zero()
        && matches!(dir, LimitDir::Plus | LimitDir::Minus)
        && let Some(c) = extract_neg_one_plus_imag_var(inner, var)
        && c != 0.0
    {
        let cut = Expr::mul(Expr::i(), Expr::pi());
        let positive_imag = (dir == LimitDir::Plus) == (c > 0.0);
        return Some(if positive_imag { cut } else { Expr::neg(cut) });
    }
    if let Some(r) = symbolic_limit(expr, var, point, dir) {
        return Some(r);
    }
    if let Expr::Exp(arg) = expr
        && let Some(l) = limit_at_depth(arg, var, point, dir, depth + 1)
    {
        return exp_limit_of(&l);
    }
    if let Expr::Pow(base, exp) = expr {
        let e_arg = Expr::mul((**exp).clone(), Expr::ln((**base).clone()));
        if let Some(l) = limit_at_depth(&e_arg, var, point, dir, depth + 1) {
            return exp_limit_of(&l);
        }
    }
    if let Some(r) = limit_exp_difference(expr, var, point, dir, depth) {
        return Some(r);
    }
    if is_pos_inf(point)
        && let Some(r) = mrv::gruntz_limit_inf(expr, var, depth)
    {
        return Some(r);
    }
    if is_neg_inf(point) {
        let neg_expr = subst_var(expr, var, &Expr::neg(Expr::var(var)));
        if let Some(r) = mrv::gruntz_limit_inf(&neg_expr, var, depth) {
            return Some(r);
        }
    }
    if let Expr::Ln(inner) = expr
        && let Some(li) = limit_at_depth(inner, var, point, dir, depth + 1)
    {
        if matches!(&li, Expr::Var(n) if n == "inf") {
            return Some(Expr::var("inf"));
        }
        if li.is_zero()
            && (dir == LimitDir::Plus
                || dir == LimitDir::Minus
                || is_pos_inf(point)
                || is_neg_inf(point))
        {
            if let Some(s) = series_expand(inner, var, point, 4)
                && s.valuation <= 4
            {
                let lead = s.coeff_at(s.valuation);
                if let Some(mut sgn) = coeff_sign(&lead) {
                    if dir == LimitDir::Minus && s.valuation % 2 != 0 {
                        sgn = -sgn;
                    }
                    if sgn < 0 {
                        return Some(Expr::var("infinity"));
                    }
                    return Some(Expr::var("minf"));
                }
            }
            if dir == LimitDir::Plus || is_pos_inf(point) || is_neg_inf(point) {
                return Some(Expr::var("minf"));
            }
        }
    }
    if let Some(r) = lhopital_limit(expr, var, point, dir, depth) {
        return Some(r);
    }
    None
```

### Step R2.4 — Fix `check_oscillatory` for `Add`/`Sub` (lines 314–336)

**FIND:**
```rust
        Expr::Add(a, b) | Expr::Sub(a, b) => {
            for side in [a.as_ref(), b.as_ref()] {
                if let Some(l) = limit_at_depth(side, var, point, LimitDir::Both, depth + 1)
                    && is_ind_or_und(&l)
                {
                    return Some(l);
                }
            }
            None
        }
```

**REPLACE WITH:**
```rust
        Expr::Add(a, b) | Expr::Sub(a, b) => {
            let la = limit_at_depth(a, var, point, LimitDir::Both, depth + 1);
            let lb = limit_at_depth(b, var, point, LimitDir::Both, depth + 1);
            match (la, lb) {
                (Some(va), Some(vb))
                    if is_ind_or_und(&va) && !is_inf_like(&vb) && !is_ind_or_und(&vb) =>
                {
                    Some(va)
                }
                (Some(va), Some(vb))
                    if is_ind_or_und(&vb) && !is_inf_like(&va) && !is_ind_or_und(&va) =>
                {
                    Some(vb)
                }
                _ => None,
            }
        }
```

### Step R2.5 — Checkpoint R2 (Must pass before Task R3)

Run:
```powershell
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo check --no-default-features --features "limit,series" && cargo test -p sym-core limit'
```
Confirm exit code `0`.

---

## Task R3: Replace `algsys` Engine in `sym-core/src/solve/alg.rs` (Fixes Hang, Radical Roots, & ADR-0012 Soundness)

**File:** `E:\Rust\Max\sym-core\src\solve\alg.rs`

### Step R3.1 — Simplify zero-discriminant double roots in `quadratic_expr_roots` (around line 193)

**FIND:**
```rust
    let neg_b = Expr::neg(b.clone());
    if let Expr::Const(dr) = &disc
        && *dr < BigRational::zero()
```

**REPLACE WITH:**
```rust
    let neg_b = Expr::neg(b.clone());
    if disc.is_zero() {
        let r = ratsimp(&Expr::div(neg_b, two_a.clone()))
            .unwrap_or_else(|_| Expr::div(Expr::neg(b.clone()), two_a));
        return vec![r];
    }
    if let Expr::Const(dr) = &disc
        && *dr < BigRational::zero()
```

### Step R3.2 — Replace lines `429–747` (everything from `fn clear_denom_num` to the end of `sym-core/src/solve/alg.rs`)

Delete everything from `fn clear_denom_num(expr: &Expr) -> Expr {` (line 429) through the closing brace of `pub fn algsys` (line 747), and **PASTE THIS EXACT COMPLETE IMPLEMENTATION**:

```rust
const MAX_ALGSYS_DEPTH: usize = 12;
const MAX_ALGSYS_NODES: usize = 256;
const MAX_ALGSYS_AST_NODES: usize = 800;

fn clear_denom_num(expr: &Expr) -> Expr {
    if expr.node_count() > MAX_ALGSYS_AST_NODES {
        return expr.clone();
    }
    if let Ok(simplified) = ratsimp(expr) {
        return match simplified {
            Expr::Div(num, _) => expand(&num),
            other => expand(&other),
        };
    }
    expr.clone()
}

fn strip_outer_power(expr: &Expr) -> Expr {
    let mut cur = expr.clone();
    while let Expr::Pow(base, exp) = &cur {
        if let Expr::Const(r) = exp.as_ref()
            && Rat::is_integer(r)
            && *r > BigRational::zero()
        {
            cur = base.as_ref().clone();
        } else {
            break;
        }
    }
    cur
}

fn trim_poly_coeffs(coeffs: &mut Vec<Expr>) {
    while coeffs.len() > 1 {
        let last_zero = coeffs
            .last()
            .is_some_and(|c| c.is_zero() || ratsimp(c).is_ok_and(|z| z.is_zero()));
        if last_zero {
            coeffs.pop();
        } else {
            break;
        }
    }
}

fn add_poly_coeffs(a: &[Expr], b: &[Expr], sub: bool) -> Vec<Expr> {
    let len = a.len().max(b.len());
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let lhs = a.get(i).cloned().unwrap_or_else(|| Expr::int(0));
        let rhs = b.get(i).cloned().unwrap_or_else(|| Expr::int(0));
        let term = if sub {
            if rhs.is_zero() {
                lhs
            } else if lhs.is_zero() {
                Expr::neg(rhs)
            } else {
                Expr::sub(lhs, rhs)
            }
        } else if lhs.is_zero() {
            rhs
        } else if rhs.is_zero() {
            lhs
        } else {
            Expr::add(lhs, rhs)
        };
        let simp = ratsimp(&term).unwrap_or(term);
        out.push(simp);
    }
    trim_poly_coeffs(&mut out);
    out
}

fn mul_poly_coeffs(a: &[Expr], b: &[Expr]) -> Option<Vec<Expr>> {
    let deg_a = a.len().saturating_sub(1);
    let deg_b = b.len().saturating_sub(1);
    if deg_a + deg_b > 6 {
        return None;
    }
    let mut out = vec![Expr::int(0); deg_a + deg_b + 1];
    for (i, ca) in a.iter().enumerate() {
        if ca.is_zero() {
            continue;
        }
        for (j, cb) in b.iter().enumerate() {
            if cb.is_zero() {
                continue;
            }
            let prod = Expr::mul(ca.clone(), cb.clone());
            out[i + j] = if out[i + j].is_zero() {
                prod
            } else {
                Expr::add(out[i + j].clone(), prod)
            };
        }
    }
    for c in &mut out {
        if !c.is_zero() {
            *c = ratsimp(c).unwrap_or_else(|_| c.clone());
        }
    }
    trim_poly_coeffs(&mut out);
    Some(out)
}

/// Extract polynomial coefficients `[c_0, c_1, ..., c_d]` of `expr` in `var`.
/// Treats any subexpression free of `var` (including `sqrt(...)`, `%i`, `cos(...)`,
/// and parameters) as a degree-0 scalar coefficient.
fn poly_coeffs_in(expr: &Expr, var: &str) -> Option<Vec<Expr>> {
    if expr.node_count() > MAX_ALGSYS_AST_NODES {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(vec![expr.clone()]);
    }
    match expr {
        Expr::Var(n) if n == var => Some(vec![Expr::int(0), Expr::int(1)]),
        Expr::Neg(a) => {
            let mut c = poly_coeffs_in(a, var)?;
            for item in &mut c {
                if !item.is_zero() {
                    let neg = Expr::neg(item.clone());
                    *item = ratsimp(&neg).unwrap_or(neg);
                }
            }
            trim_poly_coeffs(&mut c);
            Some(c)
        }
        Expr::Add(a, b) => {
            let ca = poly_coeffs_in(a, var)?;
            let cb = poly_coeffs_in(b, var)?;
            Some(add_poly_coeffs(&ca, &cb, false))
        }
        Expr::Sub(a, b) => {
            let ca = poly_coeffs_in(a, var)?;
            let cb = poly_coeffs_in(b, var)?;
            Some(add_poly_coeffs(&ca, &cb, true))
        }
        Expr::Mul(a, b) => {
            let ca = poly_coeffs_in(a, var)?;
            let cb = poly_coeffs_in(b, var)?;
            mul_poly_coeffs(&ca, &cb)
        }
        Expr::Div(a, b) => {
            if b.variables().iter().any(|v| v == var) {
                return None;
            }
            let mut ca = poly_coeffs_in(a, var)?;
            for item in &mut ca {
                if !item.is_zero() {
                    let q = Expr::div(item.clone(), b.as_ref().clone());
                    *item = ratsimp(&q).unwrap_or(q);
                }
            }
            trim_poly_coeffs(&mut ca);
            Some(ca)
        }
        Expr::Pow(base, exp) => {
            let Expr::Const(r) = exp.as_ref() else {
                return None;
            };
            if !Rat::is_integer(r) || *r < BigRational::zero() {
                return None;
            }
            let k = u32::try_from(&r.to_integer()).ok()?;
            if k > 6 {
                return None;
            }
            if k == 0 {
                return Some(vec![Expr::int(1)]);
            }
            let cb = poly_coeffs_in(base, var)?;
            let mut acc = cb.clone();
            for _ in 1..k {
                acc = mul_poly_coeffs(&acc, &cb)?;
            }
            Some(acc)
        }
        _ => None,
    }
}

#[allow(clippy::needless_range_loop)]
fn sylvester_resultant(p_coeffs: &[Expr], q_coeffs: &[Expr]) -> Option<Expr> {
    let m = p_coeffs.len().checked_sub(1)?;
    let n = q_coeffs.len().checked_sub(1)?;
    if m == 0 || n == 0 || m + n > 4 {
        return None;
    }
    let size = m + n;
    let mut matrix = vec![vec![Expr::int(0); size]; size];
    for row in 0..n {
        for col in 0..=m {
            matrix[row][row + col] = p_coeffs[m - col].clone();
        }
    }
    for row in 0..m {
        for col in 0..=n {
            matrix[n + row][row + col] = q_coeffs[n - col].clone();
        }
    }
    fn det(matrix: &[Vec<Expr>]) -> Expr {
        let k = matrix.len();
        if k == 1 {
            return matrix[0][0].clone();
        }
        if k == 2 {
            return Expr::sub(
                Expr::mul(matrix[0][0].clone(), matrix[1][1].clone()),
                Expr::mul(matrix[0][1].clone(), matrix[1][0].clone()),
            );
        }
        let mut acc = Expr::int(0);
        for col in 0..k {
            if matrix[0][col].is_zero() {
                continue;
            }
            let mut minor = Vec::with_capacity(k - 1);
            for row in 1..k {
                minor.push(
                    matrix[row]
                        .iter()
                        .enumerate()
                        .filter(|(c, _)| *c != col)
                        .map(|(_, e)| e.clone())
                        .collect(),
                );
            }
            let sub_det = det(&minor);
            if sub_det.is_zero() {
                continue;
            }
            let term = Expr::mul(matrix[0][col].clone(), sub_det);
            acc = if acc.is_zero() {
                if col % 2 == 0 {
                    term
                } else {
                    Expr::neg(term)
                }
            } else if col % 2 == 0 {
                Expr::add(acc, term)
            } else {
                Expr::sub(acc, term)
            };
        }
        acc
    }
    let raw = det(&matrix);
    if raw.node_count() > MAX_ALGSYS_AST_NODES {
        return None;
    }
    Some(ratsimp(&raw).unwrap_or_else(|_| expand(&raw)))
}

fn eval_complex_alg(expr: &Expr, env: &std::collections::HashMap<String, f64>) -> Option<(f64, f64)> {
    let c_mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let c_div = |a: (f64, f64), b: (f64, f64)| -> Option<(f64, f64)> {
        let d = b.0 * b.0 + b.1 * b.1;
        if d == 0.0 || !d.is_finite() {
            return None;
        }
        Some(((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d))
    };
    let c_sqrt = |z: (f64, f64)| -> (f64, f64) {
        let r = z.0.hypot(z.1);
        let re = ((r + z.0).max(0.0) * 0.5).sqrt();
        let im_abs = ((r - z.0).max(0.0) * 0.5).sqrt();
        let im = if z.1 < 0.0 { -im_abs } else { im_abs };
        (re, im)
    };
    let res = match expr {
        Expr::Const(r) => (Rat::to_f64(r), 0.0),
        Expr::Var(name) => (*env.get(name)?, 0.0),
        Expr::Pi => (std::f64::consts::PI, 0.0),
        Expr::E => (std::f64::consts::E, 0.0),
        #[cfg(feature = "complex")]
        Expr::I => (0.0, 1.0),
        Expr::Neg(a) => {
            let v = eval_complex_alg(a, env)?;
            (-v.0, -v.1)
        }
        Expr::Add(a, b) => {
            let l = eval_complex_alg(a, env)?;
            let r = eval_complex_alg(b, env)?;
            (l.0 + r.0, l.1 + r.1)
        }
        Expr::Sub(a, b) => {
            let l = eval_complex_alg(a, env)?;
            let r = eval_complex_alg(b, env)?;
            (l.0 - r.0, l.1 - r.1)
        }
        Expr::Mul(a, b) => c_mul(eval_complex_alg(a, env)?, eval_complex_alg(b, env)?),
        Expr::Div(a, b) => c_div(eval_complex_alg(a, env)?, eval_complex_alg(b, env)?)?,
        Expr::Sqrt(a) => c_sqrt(eval_complex_alg(a, env)?),
        Expr::Sin(a) => {
            let z = eval_complex_alg(a, env)?;
            (z.0.sin() * z.1.cosh(), z.0.cos() * z.1.sinh())
        }
        Expr::Cos(a) => {
            let z = eval_complex_alg(a, env)?;
            (z.0.cos() * z.1.cosh(), -z.0.sin() * z.1.sinh())
        }
        Expr::Exp(a) => {
            let z = eval_complex_alg(a, env)?;
            let er = z.0.exp();
            (er * z.1.cos(), er * z.1.sin())
        }
        Expr::Pow(base, exp) => {
            let b = eval_complex_alg(base, env)?;
            let ex = eval_complex_alg(exp, env)?;
            if ex.1 == 0.0 && ex.0.fract() == 0.0 && ex.0.abs() <= 12.0 {
                let n = ex.0 as i32;
                let mut acc = (1.0, 0.0);
                for _ in 0..n.unsigned_abs() {
                    acc = c_mul(acc, b);
                }
                if n < 0 {
                    c_div((1.0, 0.0), acc)?
                } else {
                    acc
                }
            } else {
                let r = b.0.hypot(b.1);
                if r == 0.0 {
                    return if ex.0 > 0.0 { Some((0.0, 0.0)) } else { None };
                }
                let theta = b.1.atan2(b.0);
                let prod = c_mul(ex, (r.ln(), theta));
                let er = prod.0.exp();
                (er * prod.1.cos(), er * prod.1.sin())
            }
        }
        _ => return None,
    };
    (res.0.is_finite() && res.1.is_finite()).then_some(res)
}

fn expr_residual_is_zero(expr: &Expr) -> bool {
    if expr.is_zero() {
        return true;
    }
    if expr.node_count() <= MAX_ALGSYS_AST_NODES && ratsimp(expr).is_ok_and(|z| z.is_zero()) {
        return true;
    }
    let vars = expr.variables();
    let mut probed = 0usize;
    for (pi, base) in [1.37_f64, 2.11_f64].iter().enumerate() {
        let mut env = std::collections::HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            env.insert(v.clone(), base + (vi as f64) * 0.19 + (pi as f64) * 0.07);
        }
        if let Some((re, im)) = eval_complex_alg(expr, &env) {
            if re.hypot(im) > 1e-5 {
                return false;
            }
            probed += 1;
        }
    }
    probed > 0
}

fn is_linear_in_vars(eqs: &[Expr], vars: &[&str]) -> bool {
    eqs.iter().all(|eq| {
        let Ok(p) = Poly::from_expr(eq) else {
            return false;
        };
        p.terms().iter().all(|t| {
            let deg: u32 = vars
                .iter()
                .filter_map(|&v| p.ctx.index_of(v).map(|vi| t.mono.exponent(vi)))
                .sum();
            deg <= 1
        })
    })
}

fn poly_from_coeffs(coeffs: &[Expr], var: &str) -> Expr {
    let mut acc = Expr::int(0);
    for (k, c) in coeffs.iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let term = match k {
            0 => c.clone(),
            1 => Expr::mul(c.clone(), Expr::var(var)),
            _ => Expr::mul(c.clone(), Expr::pow(Expr::var(var), Expr::int(k as i64))),
        };
        acc = if acc.is_zero() {
            term
        } else {
            Expr::add(acc, term)
        };
    }
    acc
}

fn algsys_rec(
    eqs: Vec<Expr>,
    rem_vars: Vec<String>,
    depth: usize,
    nodes: &mut usize,
    rnum: &mut usize,
) -> Option<Vec<Vec<(String, Expr)>>> {
    *nodes += 1;
    if depth > MAX_ALGSYS_DEPTH || *nodes > MAX_ALGSYS_NODES || crate::cancel::is_cancelled() {
        return None;
    }

    // Step 0: Strip outer positive integer powers and split explicit unexpanded products
    // BEFORE `clear_denom_num` expands them into sums.
    let stripped: Vec<Expr> = eqs.iter().map(strip_outer_power).collect();
    for (idx, eq) in stripped.iter().enumerate() {
        if let Expr::Mul(f, g) = eq {
            let f_has = f
                .variables()
                .iter()
                .any(|v| rem_vars.iter().any(|rv| rv == v));
            let g_has = g
                .variables()
                .iter()
                .any(|v| rem_vars.iter().any(|rv| rv == v));
            if f_has && g_has {
                let mut left = stripped.clone();
                left[idx] = f.as_ref().clone();
                let mut out = algsys_rec(left, rem_vars.clone(), depth + 1, nodes, rnum)?;
                let mut right = stripped.clone();
                right[idx] = g.as_ref().clone();
                let mut right_sols = algsys_rec(right, rem_vars.clone(), depth + 1, nodes, rnum)?;
                out.append(&mut right_sols);
                return Some(out);
            }
        }
    }

    let mut normalized = Vec::new();
    for eq in stripped {
        let e = clear_denom_num(&eq);
        if e.node_count() > MAX_ALGSYS_AST_NODES {
            return None;
        }
        if !e.is_zero()
            && !normalized
                .iter()
                .any(|existing: &Expr| format!("{existing:?}") == format!("{e:?}"))
        {
            normalized.push(e);
        }
    }

    // Check constant/parameter-only equations for inconsistency.
    for eq in &normalized {
        if !eq
            .variables()
            .iter()
            .any(|v| rem_vars.iter().any(|rv| rv == v))
            && !expr_residual_is_zero(eq)
        {
            return Some(Vec::new());
        }
    }
    normalized.retain(|eq| {
        eq.variables()
            .iter()
            .any(|v| rem_vars.iter().any(|rv| rv == v))
    });

    if normalized.is_empty() {
        let mut sol = Vec::new();
        for v in rem_vars {
            *rnum += 1;
            sol.push((v, Expr::var(&format!("%r{rnum}"))));
        }
        return Some(vec![sol]);
    }

    // Step A: Common variable factor splitting (`v * Q(v, ...) = 0`), ONLY when `eq`
    // is strictly more than `c * v = 0` (prevents infinite recursion on `v = 0`).
    for (ei, eq) in normalized.iter().enumerate() {
        for v in &rem_vars {
            if let Some(coeffs) = poly_coeffs_in(eq, v)
                && coeffs.len() >= 2
                && coeffs[0].is_zero()
            {
                let has_higher_or_multivar = coeffs.len() > 2
                    || coeffs[1]
                        .variables()
                        .iter()
                        .any(|x| rem_vars.iter().any(|rv| rv == x));
                if !has_higher_or_multivar {
                    continue;
                }
                // Branch 1: v = 0 (substitute v -> 0 immediately and remove v from rem_vars)
                let sub_zero: Vec<Expr> = normalized
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != ei)
                    .map(|(_, e)| subst_var_alg(e, v, &Expr::int(0)))
                    .collect();
                let rem_without_v: Vec<String> =
                    rem_vars.iter().filter(|rv| rv.as_str() != v.as_str()).cloned().collect();
                let mut out = algsys_rec(sub_zero, rem_without_v, depth + 1, nodes, rnum)?;
                for sol in &mut out {
                    sol.insert(0, (v.clone(), Expr::int(0)));
                }
                // Branch 2: Q = eq / v = 0
                let quot = poly_from_coeffs(&coeffs[1..], v);
                let mut quot_branch = normalized.clone();
                quot_branch[ei] = quot;
                let mut q_sols = algsys_rec(quot_branch, rem_vars.clone(), depth + 1, nodes, rnum)?;
                out.append(&mut q_sols);
                return Some(out);
            }
        }
    }

    // Step B: Univariate equation in a single remaining variable (prefer lowest degree).
    let mut best_uni: Option<(usize, String, Vec<Expr>)> = None;
    for (ei, eq) in normalized.iter().enumerate() {
        let eq_vars = eq.variables();
        let active: Vec<&String> = rem_vars
            .iter()
            .filter(|rv| eq_vars.iter().any(|x| x == *rv))
            .collect();
        if active.len() != 1 {
            continue;
        }
        let v = active[0];
        if let Some(coeffs) = poly_coeffs_in(eq, v) {
            let deg = coeffs.len().saturating_sub(1);
            if (1..=4).contains(&deg) {
                let replace = best_uni
                    .as_ref()
                    .is_none_or(|(_, _, bc)| coeffs.len() < bc.len());
                if replace {
                    best_uni = Some((ei, v.clone(), coeffs));
                }
            }
        }
    }
    if let Some((ei, v, coeffs)) = best_uni {
        let eq = &normalized[ei];
        let roots = if let Some((r, status)) = solve_polynomial_classified(eq, &v) {
            match status {
                SolveStatus::Partial => return None,
                SolveStatus::Empty => return Some(Vec::new()),
                SolveStatus::Finite | SolveStatus::All => r,
            }
        } else {
            // Fallback for equations with radical/complex coefficients (`sqrt`, `%i`)
            match coeffs.len() {
                2 => {
                    let root = Expr::neg(Expr::div(coeffs[0].clone(), coeffs[1].clone()));
                    vec![ratsimp(&root).unwrap_or(root)]
                }
                3 => quadratic_expr_roots(&coeffs[2], &coeffs[1], &coeffs[0]),
                _ => return None,
            }
        };
        let remaining: Vec<String> = rem_vars.iter().filter(|rv| rv.as_str() != v.as_str()).cloned().collect();
        let mut out = Vec::new();
        for root in roots {
            let substituted: Vec<Expr> = normalized
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != ei)
                .map(|(_, e)| subst_var_alg(e, &v, &root))
                .collect();
            let mut tails = algsys_rec(substituted, remaining.clone(), depth + 1, nodes, rnum)?;
            for tail in &mut tails {
                tail.insert(0, (v.clone(), root.clone()));
            }
            out.append(&mut tails);
        }
        return Some(out);
    }

    // Step C: Linear-in-variable elimination.
    // Pass 1: prefer `a` independent of all `rem_vars` (no zero-denominator split needed).
    let mut best_const_lin: Option<(usize, String, Expr, Expr, usize)> = None;
    let mut best_var_lin: Option<(usize, String, Expr, Expr, usize)> = None;
    for (ei, eq) in normalized.iter().enumerate() {
        for v in &rem_vars {
            if let Some(coeffs) = poly_coeffs_in(eq, v)
                && coeffs.len() == 2
                && !coeffs[1].is_zero()
            {
                let b = coeffs[0].clone();
                let a = coeffs[1].clone();
                let score = eq.node_count();
                let a_has_rem = a
                    .variables()
                    .iter()
                    .any(|x| rem_vars.iter().any(|rv| rv == x));
                if !a_has_rem {
                    if best_const_lin.as_ref().is_none_or(|x| score < x.4) {
                        best_const_lin = Some((ei, v.clone(), b, a, score));
                    }
                } else if best_var_lin.as_ref().is_none_or(|x| score < x.4) {
                    best_var_lin = Some((ei, v.clone(), b, a, score));
                }
            }
        }
    }
    if let Some((ei, v, b, a, _)) = best_const_lin {
        let val = ratsimp(&Expr::neg(Expr::div(b.clone(), a.clone())))
            .unwrap_or_else(|_| Expr::neg(Expr::div(b, a)));
        let remaining: Vec<String> = rem_vars.iter().filter(|rv| rv.as_str() != v.as_str()).cloned().collect();
        let substituted: Vec<Expr> = normalized
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != ei)
            .map(|(_, e)| subst_var_alg(e, &v, &val))
            .collect();
        let mut tails = algsys_rec(substituted, remaining, depth + 1, nodes, rnum)?;
        for tail in &mut tails {
            let mut final_val = val.clone();
            for (k, kv) in tail.iter() {
                final_val = subst_var_alg(&final_val, k, kv);
            }
            final_val = ratsimp(&final_val).unwrap_or(final_val);
            tail.insert(0, (v.clone(), final_val));
        }
        return Some(tails);
    }
    if let Some((ei, v, b, a, _)) = best_var_lin {
        let val = ratsimp(&Expr::neg(Expr::div(b.clone(), a.clone())))
            .unwrap_or_else(|_| Expr::neg(Expr::div(b.clone(), a.clone())));
        let remaining: Vec<String> = rem_vars.iter().filter(|rv| rv.as_str() != v.as_str()).cloned().collect();
        let substituted: Vec<Expr> = normalized
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != ei)
            .map(|(_, e)| subst_var_alg(e, &v, &val))
            .collect();
        let mut out = algsys_rec(substituted, remaining, depth + 1, nodes, rnum)?;
        for tail in &mut out {
            let mut final_val = val.clone();
            for (k, kv) in tail.iter() {
                final_val = subst_var_alg(&final_val, k, kv);
            }
            final_val = ratsimp(&final_val).unwrap_or(final_val);
            tail.insert(0, (v.clone(), final_val));
        }
        // Degenerate branch: a = 0 and b = 0
        let mut deg_eqs: Vec<Expr> = normalized
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != ei)
            .map(|(_, e)| e.clone())
            .collect();
        deg_eqs.push(a);
        deg_eqs.push(b);
        let mut deg_sols = algsys_rec(deg_eqs, rem_vars, depth + 1, nodes, rnum)?;
        out.append(&mut deg_sols);
        return Some(out);
    }

    // Step D1: Fast quadratic-difference cancellation (reduces circle/sphere pairs to linear).
    for v in &rem_vars {
        for i in 0..normalized.len() {
            let Some(pc) = poly_coeffs_in(&normalized[i], v) else {
                continue;
            };
            if pc.len() != 3 {
                continue;
            }
            for j in (i + 1)..normalized.len() {
                let Some(qc) = poly_coeffs_in(&normalized[j], v) else {
                    continue;
                };
                if qc.len() != 3 {
                    continue;
                }
                let diff = Expr::sub(
                    Expr::mul(qc[2].clone(), normalized[i].clone()),
                    Expr::mul(pc[2].clone(), normalized[j].clone()),
                );
                let diff = clear_denom_num(&diff);
                if !diff.is_zero()
                    && diff.node_count() <= MAX_ALGSYS_AST_NODES
                    && !normalized
                        .iter()
                        .any(|e| format!("{e:?}") == format!("{diff:?}"))
                {
                    let mut next = normalized.clone();
                    next.push(diff);
                    return algsys_rec(next, rem_vars, depth + 1, nodes, rnum);
                }
            }
        }
    }

    // Step D2: Single best bounded Sylvester resultant pair (m + n <= 4).
    let mut best_res: Option<(usize, Expr)> = None;
    for v in &rem_vars {
        for i in 0..normalized.len() {
            let Some(pc) = poly_coeffs_in(&normalized[i], v) else {
                continue;
            };
            if pc.len() < 2 || pc.len() > 3 {
                continue;
            }
            for j in (i + 1)..normalized.len() {
                let Some(qc) = poly_coeffs_in(&normalized[j], v) else {
                    continue;
                };
                if qc.len() < 2 || qc.len() > 3 {
                    continue;
                }
                if let Some(res) = sylvester_resultant(&pc, &qc)
                    && !res.is_zero()
                    && res.node_count() <= MAX_ALGSYS_AST_NODES
                    && !normalized
                        .iter()
                        .any(|e| format!("{e:?}") == format!("{res:?}"))
                {
                    let score = res.node_count();
                    if best_res.as_ref().is_none_or(|(bs, _)| score < *bs) {
                        best_res = Some((score, res));
                    }
                }
            }
        }
    }
    if let Some((_, res)) = best_res {
        let mut next = normalized;
        next.push(res);
        return algsys_rec(next, rem_vars, depth + 1, nodes, rnum);
    }

    None
}

pub fn algsys(eqs: &[Expr], vars: &[&str]) -> Option<Vec<Vec<(String, Expr)>>> {
    let vars_vec: Vec<String> = vars.iter().map(|v| (*v).to_string()).collect();
    if eqs.len() >= vars.len()
        && is_linear_in_vars(eqs, vars)
        && let Some(values) = linsolve(eqs, vars)
    {
        let sol: Vec<(String, Expr)> = vars_vec.iter().cloned().zip(values).collect();
        let residual_ok = eqs.iter().all(|eq| {
            let mut residual = eq.clone();
            for (v, val) in &sol {
                residual = subst_var_alg(&residual, v, val);
            }
            expr_residual_is_zero(&residual)
        });
        if residual_ok {
            return Some(vec![sol]);
        }
    }
    let mut nodes = 0usize;
    let mut rnum = 0usize;
    let mut solutions = algsys_rec(eqs.to_vec(), vars_vec.clone(), 0, &mut nodes, &mut rnum)?;
    for sol in &mut solutions {
        sol.sort_by_key(|(v, _)| vars_vec.iter().position(|x| x == v).unwrap_or(usize::MAX));
    }
    solutions.retain(|sol| {
        eqs.iter().all(|eq| {
            let mut residual = eq.clone();
            for (v, val) in sol {
                residual = subst_var_alg(&residual, v, val);
            }
            expr_residual_is_zero(&residual)
        })
    });
    solutions.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    solutions.dedup_by(|a, b| format!("{a:?}") == format!("{b:?}"));
    Some(solutions)
}
```

### Step R3.3 — Checkpoint R3 (Must pass before Task R4)

Run:
```powershell
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo check --no-default-features --features "solve,integrate" && cargo test -p sym-core solve'
```
Confirm exit code `0`.

---

## Task R4: Run Gate G5 & Inspect Live Output

Run `phase_p5_parity_gates` now:
```powershell
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo fmt --all && cargo test --test golden_parity phase_p5_parity_gates -- --nocapture'
```

**Expected result:** Completes in **< 10 seconds** (no hang!) and prints all 4 suites passing:
- `rtest_algsys.mac >= 70.0%` and `passed >= 20`
- `rtest_laplace.mac >= 70.0%` and `passed >= 30`
- `rtest_limit.mac >= 60.0%` and `passed >= 36`
- `rtest_taylor.mac >= 75.0%` and `passed >= 48`

### Troubleshooting Table (Only if Gate G5 prints a failure)

| Symptom | Exact Fix |
| :--- | :--- |
| Clippy error `collapsible_if` on `if eqs.len() >= vars.len() && is_linear_in_vars(eqs, vars) { if let Some(values) = linsolve(eqs, vars) {` | Collapse into: `if eqs.len() >= vars.len() && is_linear_in_vars(eqs, vars) && let Some(values) = linsolve(eqs, vars) {` |
| `rtest_algsys.mac` passed count < 20 | Check `golden_upstream_mac_parity_scoreboard` telemetry for `rtest_algsys.mac` and verify `MAX_ALGSYS_NODES` (can safely raise to `512` if needed). |
| `rtest_laplace.mac` fails on `laplace(delta(a*u - b), u, v)` | Check `extract_linear_affine` in `laplace.rs`: ensure `Sub(x, y)` returns `(a, sub(b, y))` and `Delta` uses `Expr::exp(Expr::mul(shift, Expr::var(s)))`. |
| `rtest_limit.mac` fails on Pair #106/#107 | Verify `extract_neg_one_plus_imag_var` runs **before** `symbolic_limit` in `limit_at_depth`. |

---

## Task R5: Full Gate G5 Closure & Scoreboard Regeneration

Run **every** command below in order inside `VsDevCmd.bat -arch=x64`. All commands must exit with code `0`:

1. **Regenerate `docs/audits/PARITY_SCOREBOARD.md`:**
   ```powershell
   & $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture'
   ```
2. **Verify zero regressions on Gates G1–G5 and full workspace tests:**
   ```powershell
   & $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo test --test golden_parity phase_p1_parity_gates -- --nocapture && cargo test --test golden_parity phase_p3_parity_gates -- --nocapture && cargo test --test golden_parity phase_p4_parity_gates -- --nocapture && cargo test --test golden_parity phase_p5_parity_gates -- --nocapture && cargo test --workspace'
   ```
3. **Verify all 4 feature-isolated builds, formatting, and strict clippy:**
   ```powershell
   & $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo check --no-default-features --features "solve,integrate" && cargo check --no-default-features --features "integrate,specfn,assume" && cargo check --no-default-features --features "limit,series" && cargo check --no-default-features --features "transform" && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings'
   ```

Once all commands exit with code `0`, report the exact final pass counts and percentages for all 4 P5 suites from `docs/audits/PARITY_SCOREBOARD.md` and mark **Gate G5 CLOSED**.
