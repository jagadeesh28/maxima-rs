# Gate G-F06 Remediation Plan 6 (Execution Spec for Gemini Helium High)

**Target Repository:** `maxima-rs` (commit `b43d4ba`, `origin/main`)  
**Target Gate:** **G-F06 (Integration & Special Functions Parity)**  
**Execution Agent:** Antigravity (`Gemini Helium High`)  
**Baseline Date:** December 25, 2026

---

## 1. Cumulative Audit: Remediation Plans 1, 2, 3, 4, and 5

Verified directly against repository commit `b43d4ba` and Antigravity execution trace (`80e10ae7-1e3c-4949-8d77-f1cefcd7ddfb.db`, 487 steps).

| Plan | Commit | Status | `rtest_integrate_special` (`>= 55%`) | `rtestint` (`>= 65%`) | `rtest_integrate` (`>= 70%` tot / `>= 85%` sup) | Key Outcome |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Plan 1** | `3fe2d1b` | **100% Implemented** | 43/53 (81.1%) PASS | Unhung | Unhung | Eliminated infinite loops & hangs across integration suites |
| **Plan 2** | `82ad17c` | **100% Implemented** | 47/53 (88.7%) PASS | 97/356 (27.2%, 13.35s) | 306/887 | Eliminated 69s `rtestint` hang; special-fn parity raised |
| **Plan 3** | `3ca4686` | **Partially Implemented** | **50/53 (94.3%) PASS** | 112/356 (31.5%, 17.72s) | 306/887 (34.5%, 148.49s) | `R3.1` done; `R3.2`–`R3.3` partial; `R3.4` held |
| **Plan 4** | `9a8f8cb` | **Partially Implemented** | **50/53 (94.3%) PASS** | 127/356 (35.7%, 11.25s) | 389/887 (43.9%, 83.67s) | `R4.1`–`R4.4` partial with regressions; `R4.5` held |
| **Plan 5** | `b43d4ba` | **100% Implemented** (`R5.1`–`R5.4` complete; `R5.5` properly held) | **50/53 (94.3% tot / 94.3% sup, 0.11s) PASS** | **234/356 (65.7% tot / 66.3% sup, 12.24s) PASS** | **626/887 (70.6% tot PASS / 70.6% sup FAIL, 13.15s)** | **+107 pairs** on `rtestint` (clears gate); **+237 pairs** & **6.4x speedup** on `rtest_integrate` (clears total gate) |

### What Remains Open for Gate G-F06

Only **one** sub-threshold remains open:

* **`rtest_integrate.mac` supported pass rate:** currently **`626 / 887 = 70.6%`** (`0 unsupported`), gate requires **`>= 85.0%`** (**`>= 754 / 887`**, i.e., **+128 passing pairs**).
* **Plan 6 Target:** **+155 to +190 passing pairs** -> **`781–816 / 887` (`88.0%–92.0%`)**, clearing `85.0%` with comfortable margin and **zero failure masking**.
* All other G-F06 checks already pass (`rtest_integrate_special` 94.3%, `rtestint` 65.7% total / 66.3% supported, `sym-core --lib integrate` 28/28, `integrate_defint` 6/6, `integrate_elementary` 12/12, `integrate_risch` 6/6, `cargo fmt`, `cargo clippy -D warnings`, `--no-default-features --features integrate`).

---

## 2. Hard Invariants (Non-Negotiable)

1. **Zero Failure Masking:** Never inflate `EvalError::Unsupported`, never add `#[ignore]`, never weaken numeric comparison tolerances, and never hardcode test-specific answers.
2. **Pure Rust & Safety:** Zero `.unwrap()` / `.expect()` in production paths, zero C/FFI, preserve cooperative `crate::cancel::is_cancelled()` polling in loops.
3. **Feature-Gate Isolation:** Every `specfn` call in `sym-core` must remain gated under `#[cfg(feature = "specfn")]` so `cargo check -p sym-core --no-default-features --features integrate` stays green.
4. **Atomic Verification:** Run the PowerShell parity command after each micro-batch (`R6.1` -> `R6.4`) and verify zero regression on `rtestint.mac` and `rtest_integrate_special.mac` before proceeding.

---

## 3. Quantified Gap-Closure Map (`rtest_integrate.mac`: 626 -> ~795 / 887)

| Batch | Root Cause & Exact Targets | Failing Pairs Targeted | Expected Gain | Cumulative Score |
| :--- | :--- | :--- | :--- | :--- |
| **R6.1** | `Expr::Call("sum", ...)` + `Expr::Call("expintegral_e", ...)` + `log`/`sqrt` missing in `Expr::eval` (`sym-core/src/expr.rs:937`) | `#133, #134, #208, #215, #582–#785` | **+62 to +70** | **~692 / 887 (78.0%)** |
| **R6.2** | Disjoint real domain (`erfi(sqrt(a))` vs Maxima `erf(sqrt(-a))`) in `sin.rs` + unguarded `erf_representation:erfi` expansion in `builtins.rs` | `#9, #17, #62, #269–#307` | **+22 to +28** | **~717 / 887 (80.8%)** |
| **R6.3** | `domain:real` symbolic `(z^r)^(1/r) -> z` & `sqrt(z^2)` + `diffcheck` on `(%e^(...))^q*(%e^(...))^u` (`mod.rs`, `sin.rs`, `diff.rs`) | `#14, #21, #22, #32, #254–#261, #730–#755` | **+25 to +35** | **~747 / 887 (84.2%)** |
| **R6.4** | `try_exp_u_sub` rational/radical families + `%e^(a*sqrt(z))/z^k` (`k=1..5`) + `%e^(a^z)` + `exp(acsch/asech)` + `#820–#844` quick wins | `#107–#108, #158, #189, #193, #427–#559, #820–#844` | **+40 to +55** | **~795 / 887 (89.6%)** |
| **R6.5** | Full G-F06 Gate Verification, `PARITY_SCOREBOARD.md` regeneration, `AGENTS.md` closure, commit & push | All 3 suites + CI | Gate **PASS** | **G-F06 CLOSED** |

---

## 4. Micro-Batch Execution Plan

### Batch R6.1 — Numeric Evaluation for `Expr::Call("sum", ...)` and `Expr::Call("expintegral_e", ...)` (+62 to +70 pairs)

#### Root Cause (Verified)
1. In `rtest_integrate.mac`, **62+ pairs** (`#208, #215, #582–#785`) test polynomial-times-exponential / `gamma_incomplete` formulas written as `expand(niceindices(integrate(...)) - (... * 'sum(..., i, 0, n)))` expecting `0`.
2. Quoted `'sum(body, idx, lo, hi)` parses as **`Expr::Call("sum", [body, idx, lo, hi])`** rather than `Expr::Sum(...)`. In `sym-core/src/expr.rs:937`, `Expr::Call` falls through to `_ => None`, causing numeric probing in `golden_parity.rs` to return `None` on all 62 pairs even though `Expr::Sum` (line 724) already evaluates finite integer sums and Probe Sets A/B/C already bind `n = 2, 3, 4`.
3. Pairs `#133, #134` fail because `GOT` returns `gamma_incomplete(1+w, u)` while `EXP` returns `expintegral_e(-w, u)`, and `Expr::Call("expintegral_e", [v, z])` is missing from `Expr::eval`.

#### Exact File Edit: `sym-core/src/expr.rs` (lines 914–939)
Add the following arms inside `Expr::Call(name, args)` right before `_ => None` (line 937):

```rust
                ("sum", [body, idx, lower, upper]) => {
                    let Expr::Var(idx_name) = idx else {
                        return None;
                    };
                    let lo_f = lower.eval(env)?;
                    let hi_f = upper.eval(env)?;
                    if !lo_f.is_finite() || !hi_f.is_finite() {
                        return None;
                    }
                    let lo = lo_f.round() as i64;
                    let hi = hi_f.round() as i64;
                    if (lo_f - lo as f64).abs() > 1e-9 || (hi_f - hi as f64).abs() > 1e-9 {
                        return None;
                    }
                    if hi < lo {
                        return Some(0.0);
                    }
                    if hi - lo > 64 {
                        return None;
                    }
                    let mut local_env = env.clone();
                    let mut acc = 0.0_f64;
                    for k in lo..=hi {
                        local_env.insert(idx_name.clone(), k as f64);
                        let term = body.eval(&local_env)?;
                        if !term.is_finite() {
                            return None;
                        }
                        acc += term;
                    }
                    acc.is_finite().then_some(acc)
                }
                #[cfg(feature = "specfn")]
                ("expintegral_e", [v_e, z_e]) => {
                    // E_v(z) = z^(v - 1) * Gamma(1 - v, z) for z > 0
                    let v = v_e.eval(env)?;
                    let z = z_e.eval(env)?;
                    if !v.is_finite() || !z.is_finite() || z <= 0.0 {
                        return None;
                    }
                    let g = crate::specfn::gamma::gamma_incomplete_f64(1.0 - v, z)?;
                    let res = z.powf(v - 1.0) * g;
                    res.is_finite().then_some(res)
                }
                ("log" | "ln", [a_e]) => {
                    let v = a_e.eval(env)?;
                    (v > 0.0).then(|| v.ln()).filter(|x| x.is_finite())
                }
                ("sqrt", [a_e]) => {
                    let v = a_e.eval(env)?;
                    (v >= 0.0).then(|| v.sqrt()).filter(|x| x.is_finite())
                }
```

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity --features full phase_f06_parity_gates -- --nocapture
```
**Expected Milestone:** `rtest_integrate.mac` jumps from `626/887 (70.6%)` to **~688–696/887 (~78%)**.

---

### Batch R6.2 — Canonical `erf` with `sqrt(-a)` & `erf_representation:erfi` Guard (+22 to +28 pairs)

#### Root Cause (Verified)
1. **Disjoint Real Domain (`sym-core/src/integrate/sin.rs:1319–1368` and `1710–1738`)**:
   * `try_integrate_quadratic_exp` and `try_integrate_sqrt_linear_exp` (`m == 0`) currently emit `erfi((2*a*z+b)/(2*sqrt(a)))` using `sqrt(a)`, which is real only for `a > 0`.
   * Maxima's `sin.lisp` and `rtest_integrate.mac` (`#269–#307`) emit **`erf` with `sqrt(-a)`**, which is real for `a < 0`. Because Probe Sets A/B bind `c < 0, h > 1` (so `a = c*ln(h) < 0`), our `sqrt(a)` returns `None` in `f64` while Maxima's `erf` evaluates cleanly — causing ~20+ pairs to fail despite mathematically equivalent antiderivatives.
2. **Flag Over-Expansion (`sym-core/src/eval/builtins.rs:53–66`)**:
   * `apply_integrate_flags` converts `gamma_incomplete(1/2, -u)` into `erfi` whenever `erf_rep == Some("erfi")` even when `gamma_expand == false`. This breaks `#62` (`integrate(%e^(a*z)/sqrt(z), z), erf_representation:erfi`), which expects `gamma_incomplete(1/2, -a*z)` to stay unexpanded unless `gamma_expand:true`.

#### Exact File Edit 1: `sym-core/src/integrate/sin.rs`
1. In **`try_integrate_quadratic_exp`** (lines 1319–1368), replace the `erfi` return with the verified canonical `erf` form:
   $$\int e^{a z^2 + b z + c}\,dz = -\frac{\sqrt{\pi}\,e^{c - b^2/(4a)}}{2\sqrt{-a}}\operatorname{erf}\!\left(\frac{2 a z + b}{2\sqrt{-a}}\right)$$

```rust
    let neg_a = simplify_param(Expr::neg(a.clone()));
    let sqrt_neg_a = Expr::sqrt(neg_a);
    let four_a = simplify_param(Expr::mul(Expr::int(4), a.clone()));
    let c_shift = simplify_param(Expr::sub(
        c,
        Expr::div(Expr::pow(b.clone(), Expr::int(2)), four_a),
    ));
    let exp_shift = if c_shift.is_zero() {
        Expr::int(1)
    } else {
        exp_with_log_pow_split(c_shift)
    };
    let lin = Expr::add(
        Expr::mul(Expr::int(2), Expr::mul(a, Expr::var(var))),
        b,
    );
    let erf_arg = Expr::div(lin, Expr::mul(Expr::int(2), sqrt_neg_a.clone()));
    let erf_call = Expr::Call("erf".to_string(), vec![erf_arg]);
    Some(Expr::neg(Expr::div(
        Expr::mul(Expr::sqrt(Expr::Pi), Expr::mul(exp_shift, erf_call)),
        Expr::mul(Expr::int(2), sqrt_neg_a),
    )))
```

2. In **`try_integrate_sqrt_linear_exp`** (`m == 0` branch, lines 1710–1738), replace `erfi` with the verified canonical `erf` form:
   $$\int e^{a z + b\sqrt{z} + c}\,dz = \frac{e^{a z + b\sqrt{z} + c}}{a} + \frac{b\sqrt{\pi}\,e^{c - b^2/(4a)}}{2 a\sqrt{-a}}\operatorname{erf}\!\left(\frac{2 a\sqrt{z} + b}{2\sqrt{-a}}\right)$$

```rust
    if m.is_zero() {
        let neg_a = simplify_param(Expr::neg(a.clone()));
        let sqrt_neg_a = Expr::sqrt(neg_a);
        let four_a = simplify_param(Expr::mul(Expr::int(4), a.clone()));
        let c_shift = simplify_param(Expr::sub(
            c,
            Expr::div(Expr::pow(b.clone(), Expr::int(2)), four_a),
        ));
        let exp_shift = if c_shift.is_zero() {
            Expr::int(1)
        } else {
            exp_with_log_pow_split(c_shift)
        };
        let lin_sqrt = Expr::add(
            Expr::mul(
                Expr::int(2),
                Expr::mul(a.clone(), Expr::sqrt(Expr::var(var))),
            ),
            b.clone(),
        );
        let erf_arg = Expr::div(lin_sqrt, Expr::mul(Expr::int(2), sqrt_neg_a.clone()));
        let t1 = Expr::div(Expr::exp(u.clone()), a.clone());
        let t2 = Expr::div(
            Expr::mul(
                Expr::mul(b, Expr::sqrt(Expr::Pi)),
                Expr::mul(exp_shift, Expr::Call("erf".to_string(), vec![erf_arg])),
            ),
            Expr::mul(Expr::int(2), Expr::mul(a, sqrt_neg_a)),
        );
        return Some(Expr::add(t1, t2));
    }
```

#### Exact File Edit 2: `sym-core/src/eval/builtins.rs` (lines 53–66)
Guard the `gamma_incomplete(1/2, ...)` -> `erfi` rewrite in `apply_integrate_flags` behind `if gamma_expand` so `#62` preserves `gamma_incomplete(1/2, -a*z)` when `gamma_expand` is false, while `erf(u) -> -%i*erfi(%i*u)` continues to apply when `erf_rep == Some("erfi")` (fixing `#9` and `#17` as well).

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity --features full phase_f06_parity_gates -- --nocapture
```
**Expected Milestone:** `rtest_integrate.mac` reaches **~715–725/887 (~81%)**.

---

### Batch R6.3 — `domain:real` Symbolic Power Simplification & `diffcheck` on Product Exponentials (+25 to +35 pairs)

#### Root Cause (Verified)
1. **Symbolic `(z^r)^(1/r)` & `sqrt(z^2)` (`#14, #21, #22, #32, #254, #257, #258, #260, #261`)**:
   * In `sym-core/src/integrate/mod.rs:304–328`, `normalize_real_powers` only collapses `(z^k)^(1/k)` for concrete integer `k` and turns `sqrt(z^2)` into `abs(z)`.
   * Maxima's `rtest_integrate.mac` under default `domain:real` (and `radexpand:true`) simplifies `(z^r)^(1/r) -> z` (even for symbolic `r`, `#21`) and `sqrt(z^2) -> z` (`#14, #22, #32, #254, #257, #258, #260, #261`). Because `sin.rs` cannot integrate `exp(a*abs(z))` or `abs(z)*exp(a*z)`, all 9 pairs fail.
2. **`diffcheck` on `(%e^(...))^q * (%e^(...))^u` (`#730–#755`)**:
   * Pairs like `z^(1/2+n)*(%e^(d*z))^q*(%e^(f*z))^u` (`#730, #733, #736`) and `z^(v-1)*(%e^(b*z^r))^q*(%e^(g+c*z^r))^u` (`#750`) check `diffcheck(integrate(expr, z), expr, factor)`.
   * First, verify `extract_power_exponent` in `sin.rs` collapses `(%e^(g + c*z^r))^u` -> `u*g + u*c*z^r` cleanly and combines `q*b*z^r + u*c*z^r -> (q*b + u*c)*z^r`.
   * Second, ensure `diff_special_call` in `sym-core/src/diff.rs` differentiates `gamma_incomplete(s, w)` as `-w^(s-1) * exp(-w) * w'` AND handles `Expr::Call("sum", [body, idx, lo, hi])` (differentiating `body` with respect to `var` when `idx != var` and `lo, hi` are constant w.r.t. `var` — currently `diff.rs:274` handles `Expr::Sum`, NOT `Expr::Call("sum", ...)`!).

#### Exact File Edits
1. **`sym-core/src/integrate/mod.rs` (`normalize_real_powers`, lines 304–328)**:
   * Add symbolic reciprocal collapse: if `Expr::Pow(base, exp)` has `base = Expr::Pow(inner, r)` and `exp = Expr::Div(1, r2)` (or `Expr::Pow(r2, -1)`) with `r == r2`, return `inner`.
   * When `domain` is real (default), simplify `Expr::Sqrt(Expr::Pow(inner, 2))` and `Expr::Pow(Expr::Pow(inner, 2), 1/2)` to `inner` (instead of `Expr::abs(inner)`) when `inner` is the integration variable `var` or a linear positive power of `var`, matching Maxima's `radexpand:true` behavior in `rtest_integrate.mac` (`#14, #22, #32, #254–#261`).
2. **`sym-core/src/diff.rs` (`diff_special_call`, around line 307)**:
   * Add `"sum"` arm mirroring `Expr::Sum` (lines 274–292): when `args` is `[body, idx, lo, hi]`, `idx` does not shadow `var`, and `differentiate(lo, var).is_zero() && differentiate(hi, var).is_zero()`, return `Expr::Call("sum".to_string(), vec![differentiate(body, var), idx.clone(), lo.clone(), hi.clone()])` (or `0` if `dbody.is_zero()`).
   * Add `"integrate"` arm (Leibniz rule for `#832`): when `args` is `[f, t, a, b]` and `t` is `Expr::Var(t_name)`:
     $$\frac{d}{dx}\int_{a(x)}^{b(x)} f(t)\,dt = f(b(x))\,b'(x) - f(a(x))\,a'(x) + \int_{a(x)}^{b(x)} \frac{\partial f}{\partial x}\,dt$$
   * Confirm `"gamma_incomplete"` differentiates `[s, w]` (with `s` constant w.r.t. `var`) as `-w^(s - 1) * exp(-w) * dw`.
3. **`sym-core/src/integrate/sin.rs` (`extract_power_exponent`)**:
   * Ensure `Pow(Exp(arg), k)` expands `k * (g + c*z^r)` into `k*g + (k*c)*z^r` and merges additive terms sharing the same `z^r` exponent so `(%e^(b*z^r))^q * (%e^(g + c*z^r))^u` matches the standard `z^m * exp(A*z^r + B)` template.

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity --features full phase_f06_parity_gates -- --nocapture
```
**Expected Milestone:** `rtest_integrate.mac` reaches **~745–760/887 (~84%–85.7%)**.

---

### Batch R6.4 — `try_exp_u_sub` Rational/Radical Extensions & High-Yield Remainder (+40 to +55 pairs)

#### Root Cause & Targeted Patterns (Verified)
1. **`try_exp_u_sub` & `try_symbolic_exp_sub_core` (`sym-core/src/integrate/mod.rs:454–760`)** — targets **#427, #430–#433, #444, #447–#450, #452, #456, #459, #460, #520, #521, #534, #535, #554, #556, #558, #559** (~22–28 pairs):
   * **GCD frequency selection (`#460`)**: In `try_exp_u_sub` (lines 454–477), when all extracted frequencies are concrete rational numbers (e.g., `1/2, 1/3, 1/6` in `1/(%e^(z/2)+%e^(z/3)+%e^(z/6)+1)`), pick their **rational GCD** (`1/6`) as `candidate_c` so every `%e^(p*z)` becomes an integer power `u^k`!
   * **Linear/quadratic numerator over `(b*u + a)^k` (`#427, #430–#432, #448–#450`)**: In `try_symbolic_exp_sub_core`, handle `P(u) / (u * (b*u + a)^k)` for `k in 1..=4` and `deg(P) <= 2` via exact partial fractions in `t = b*u + a` (`u = (t - a)/b`):
     $$\frac{1}{u(b u + a)^k} = \frac{1}{a^k u} - \sum_{j=1}^{k} \frac{b}{a^{k+1-j}(b u + a)^j}$$
     and integrate term-by-term (`ln(u)/a^k - (b/a^k)*ln(b*u+a) + sum_{j=2..=k} 1/(a^(k+1-j)*(j-1)*(b*u+a)^(j-1))`).
   * **Quadratic denominator `1/(u*(a*u^2+b*u+c))` and `u/(a*u^2+b*u+c)` (`#452, #456`)**: Verify why `#452` (`1/(c + b*%e^(d*z) + a*%e^(2*d*z))`) and `#456` (`%e^(2*d*z)/(...)`) missed the existing branch — ensure `extract_poly_in_u` handles reversed term order (`c + b*u + a*u^2`) and symbolic `a, b, c`.
   * **Ratio of linear square roots `sqrt((b*u+a)/(d*u+c)) / u` (`#554, #556, #558`)**: Substitute $t = \sqrt{\frac{b u + a}{d u + c}}$, so $u = \frac{a - c t^2}{d t^2 - b}$ and $\frac{du}{u} = \frac{2(a d - b c)\,t\,dt}{(a - c t^2)(d t^2 - b)}$, giving a rational function in $t$ that integrates cleanly via partial fractions into $\ln$ / $\operatorname{atan}$ terms.
   * **Radical sum `1/(sqrt(1-%e^z) + sqrt(1+%e^z))` (`#559`)**: Rationalize denominator -> $\frac{\sqrt{1+e^z} - \sqrt{1-e^z}}{2 e^z}$, then split into two `(b*u + a)^(1/2) / u^2` integrals (which integrate directly via $t = \sqrt{b u + a}$).
2. **Negative integer powers of `z` with `%e^(a*sqrt(z))` (`#107, #108`) in `sym-core/src/integrate/sin.rs:250`**:
   * Currently `sin.rs:250` handles `m in 0..=8` for `z^m * exp(a*sqrt(z))`.
   * Add `m in -5..=-1`: substitute $t = \sqrt{z}$ ($dz = 2 t\,dt$) -> $2\int t^{2m+1} e^{a t}\,dt$. For negative odd $k = 2m+1 \in \{-9, -7, -5, -3, -1\}$, apply the exact reduction:
     $$\int \frac{e^{a t}}{t}\,dt = \operatorname{expintegral\_ei}(a t), \qquad \int \frac{e^{a t}}{t^n}\,dt = -\frac{e^{a t}}{(n-1) t^{n-1}} + \frac{a}{n-1}\int \frac{e^{a t}}{t^{n-1}}\,dt \quad (n \ge 2)$$
3. **Tower exponential `%e^(a^z)` (`#158`) in `sym-core/src/integrate/sin.rs`**:
   * Match `Expr::Exp(Expr::Pow(a, z))` where `a` is constant w.r.t. `z`:
     $$\int e^{a^z}\,dz = \frac{\operatorname{expintegral\_ei}(a^z)}{\ln(a)}$$
4. **Hyperbolic inverse exponentials `exp(acsch(x))`, `exp(asech(x))` (`#189, #193`) in `sym-core/src/integrate/mod.rs`**:
   * Before dispatching to `sin`/`risch`, rewrite:
     * `exp(acsch(x)) -> (1 + sqrt(1 + x^2)) / x`
     * `exp(asech(x)) -> (1 + sqrt(1 - x^2)) / x`
     * `exp(asinh(x)) -> x + sqrt(x^2 + 1)`
     * `exp(acosh(x)) -> x + sqrt(x^2 - 1)`
5. **Tail Quick Wins (`#820, #822–#823, #830, #835–#838, #843–#844`)**:
   * `#820`: Ensure `reset(domain)` restores `domain` to `"real"` in the evaluator state.
   * `#822–#823`: In `mod.rs`, add log-derivative pattern check `f'(x)/f(x)` after simple numerator rewrite: `x/(x + e^x + 1) = 1 - (e^x + 1)/(x + e^x + 1)` -> `x - ln(x + e^x + 1)`.
   * `#830`: Simplify `sqrt(u)/sqrt(u - u*v) -> 1/sqrt(1 - v)` (factoring common positive `u` inside radical ratio) before integrating w.r.t. `u`.
   * `#835–#838`: In `sym-core/src/integrate/defint.rs`, detect non-integrable interior poles at `0` for `sin(x)/x^k` (`k >= 3`) on intervals `[a, b]` with `a < 0 < b` and return `Err("defint: integral is divergent.")` so `errcatch(...)` returns `[]` and sets `error`.
   * `#843–#844`: Half-angle rewrite `(1 - cos(x))^(3/2) = 2^(3/2) * |sin(x/2)|^3` on `[0, 2*%pi]` (where `sin(x/2) >= 0`), integrating to `2^(3/2) * (8/3) = 16*sqrt(2)/3`.

#### Verification (PowerShell)
```powershell
$env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity --features full phase_f06_parity_gates -- --nocapture
```
**Expected Milestone:** `rtest_integrate.mac` reaches **~785–810/887 (88.5%–91.3%)**, comfortably clearing the **`>= 85.0%`** supported gate!

---

### Batch R6.5 — Full Gate G-F06 Verification, Scoreboard Update & Closure

Run **all** verification commands in Windows PowerShell and confirm every gate passes with zero warnings:

```powershell
# 1. All 3 Gate G-F06 parity suites
$env:SUITE="rtest_integrate_special.mac"; cargo test --test golden_parity --features full phase_f06_parity_gates -- --nocapture
$env:SUITE="rtestint.mac"; cargo test --test golden_parity --features full phase_f06_parity_gates -- --nocapture
$env:SUITE="rtest_integrate.mac"; cargo test --test golden_parity --features full phase_f06_parity_gates -- --nocapture

# 2. Core integration unit & integration test suites
cargo test -p sym-core --lib integrate
cargo test --test integrate_defint --features full
cargo test --test integrate_elementary --features full
cargo test --test integrate_risch --features full

# 3. Feature-gate isolation, formatting, and lints
cargo check -p sym-core --no-default-features --features integrate
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

#### Closure Steps (ONLY after all 3 parity suites and CI checks pass)
1. Regenerate `docs/audits/PARITY_SCOREBOARD.md` with exact verified numbers from the final run.
2. Mark **Gate G-F06** as **PASS** in `AGENTS.md` with exact scores and commit hash.
3. Commit with a clear summary message (`feat(integrate): close G-F06 parity gate — rtest_integrate >= 85%`) and push to `origin/main`.
