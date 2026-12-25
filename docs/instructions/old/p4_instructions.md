# `P4_instructions.md` — Phase P3 Correctness Cleanup & Phase P4 (Integration + Trig Parity) Low-Level Implementation Guide

This guide is designed for step-by-step execution without guesswork. Every edit specifies the **exact file path**, **exact line numbers**, **exact Rust code**, **feature-flag guards**, and **verification commands** required to pass **Gate G4** (`rtest_trig.mac >= 80.0%` and `rtest_integrate.mac >= 50.0%` with 100% `diff(F, x) - f == 0` verification) with **zero regressions**.

## 1. Current Baseline & Phase P3 Forensic Audit Summary

From `docs/audits/PARITY_SCOREBOARD.md` (post-P3):

| Suite | Current Passed / Supported | Current Rate | Gate G4 Target | 
| ----- | ----- | ----- | ----- | 
| `rtestode.mac` (P3) | 53 / 68 (41 unsupported) | **77.9%** | Maintain `>= 75.0%` | 
| `rtest_trig.mac` (P4) | 76 / 119 (68 unsupported) | **63.9%** | **`>= 80.0%`** | 
| `rtest_integrate.mac` (P4) | 118 / 359 (528 unsupported) | **32.9%** | **`>= 50.0%`** | 

### Phase P3 Correctness Audit Findings (Fix in Step 0 Before Starting P4)

Gate G3 passed honestly (zero hardcoded answers or string-matching hacks remain), **but** auditing `sym-core/src/solve/ode.rs`, `ode_first.rs`, `ode_second.rs`, `transform/bvp.rs`, and `tests/integration/golden_parity.rs` revealed **4 concrete defects** that MUST be fixed first:

1. **Feature-flag compile bug (`sym-core/src/solve/ode.rs:11` vs `542`)**: `subst_var` is gated with `#[cfg(any(feature = "assume", feature = "specfn"))]`, yet `try_undetermined_coeffs` (gated `#[cfg(feature = "integrate")]`) calls `subst_var`. Building `cargo build -p sym-core --no-default-features --features solve,integrate` fails to compile.

2. **Wrong polynomial forcing recurrence when** $c = 0, b \neq 0$ **(`sym-core/src/solve/ode.rs:559-595`)**: For $a y'' + b y' = \sum_{k=0}^d p_k x^k$ with ansatz $y_p = \sum_{k=0}^d A_k x^{k+1}$, the coefficient of $x^k$ is $b(k+1)A_k + a(k+2)(k+1)A_{k+1} = p_k$. The current code incorrectly subtracts `b*(k+1)*ans[k+1]` and `a*(k+2)*(k+1)*ans[k+2]`, producing wrong answers for any degree $\ge 1$ polynomial forcing when $c = 0, b \neq 0$.

3. **Unsound exponential fallback (`sym-core/src/solve/ode.rs:388-395` and `656-658`)**: `extract_linear_x_coeff(arg, x).unwrap_or(...)` silently substitutes `r = 1` when `arg` is non-linear in `x` (such as `exp(x^2)`), producing an invalid particular solution instead of returning `None`.

4. **Dead duplicate `ode2` branch (`tests/integration/golden_parity.rs:1472-1514`)**: `strip_call(t, "ode2")` at lines 1413–1467 already handles all `ode2(...)` calls; remove the unreachable duplicate block in `CasCommand::Ode2` if touching `golden_parity.rs`.

## 2. Non-Negotiable Guardrails (DO NOT VIOLATE)

1. **DO NOT BREAK non-elementary Gaussian tests**:

   * `tests/integration/integrate_elementary.rs:100` (`test_non_elementary_returns_noun`) asserts `integrate(&Expr::exp(x^2), "x")` returns `Expr::Integral(_, _)`.

   * `tests/integration/integrate_risch.rs:69` (`test_non_elementary_gaussian_returns_noun`) asserts `integrate(&Expr::exp(-x^2), "x")` returns `Expr::Integral(_, _)`.

   * **Rule:** ALWAYS guard `gamma_incomplete` integration rules with `if super::is_proven_non_elementary(expr, var) { return None; }`.

2. **DO NOT BREAK `test_simp_flags_gate_branch_cut_rules` (`sym-core/src/rules/mod.rs:349`)**:

   * Never enable `asin-sin`, `acos-cos`, `atan-tan`, `pow-mul-exp`, or `ln-pow` when `SimpFlags::default()` is active.

3. **Rule Provenance (ADR-0005)**: Every new `SourcedRule` in `sym-core/src/rules/*.rs` MUST have a `RuleProvenance::new("trigi.lisp", ...)` citation.

4. **Cooperative Cancellation (ADR-0014)**: Poll `crate::cancel::is_cancelled()` at the entry of every recursive or iterative helper in `integrate/` and `maxima_ops.rs`.

5. **Feature-Flag Isolation**: Gate every reference to `Assumptions` with `#[cfg(feature = "assume")]`, every reference to `Expr::gamma_incomplete` / `SpecialFnKind` with `#[cfg(feature = "specfn")]`, and every reference to `Expr::I` with `#[cfg(feature = "complex")]`.

6. **Zero Fake Verification (ADR-0012)**: Never hardcode test outputs or weaken assertions in `tests/integration/*` or `tests/proptest/*`.

## 3. Step 0 — Fix Phase P3 Defects (`sym-core/src/solve/ode.rs`)

### Edit 0A: Fix `subst_var` feature gate (`sym-core/src/solve/ode.rs:11`)

Replace line **11**:

```
#[cfg(any(feature = "assume", feature = "specfn"))]

```

With:

```
#[cfg(any(feature = "assume", feature = "specfn", feature = "integrate"))]

```

### Edit 0B: Fix unsound `Expr::Exp` fallback (`sym-core/src/solve/ode.rs:388-413`)

Replace lines **388–413** so non-linear exponentials return `None` instead of guessing `r = 1`:

```
    if let Expr::Exp(arg) = q
        && let Some(r) = extract_linear_x_coeff(arg, x)
    {
        let denom = crate::poly::expand(&Expr::add(
            Expr::add(
                Expr::mul(a.clone(), Expr::pow(r.clone(), Expr::int(2))),
                Expr::mul(b.clone(), r),
            ),
            c.clone(),
        ));
        if !denom.is_zero() {
            let yp = Expr::div(q.clone(), denom);
            let mut sol = OdeSolution::explicit(
                Expr::add(yh, yp.clone()),
                vec!["_C1".to_string(), "_C2".to_string()],
                "variationofparameters",
            );
            sol.yp = Some(yp);
            return Some(sol);
        }
    }

```

Also at line **657** inside `try_undetermined_coeffs`, replace:

```
        Expr::Exp(arg) => {
            let r = extract_linear_x_coeff(arg, x).unwrap_or(Expr::int(1));

```

With:

```
        Expr::Exp(arg) => {
            let r = extract_linear_x_coeff(arg, x)?;

```

### Edit 0C: Fix `c == 0 && b != 0` polynomial forcing recurrence (`sym-core/src/solve/ode.rs:559-595`)

Replace lines **559–595**:

```
            let mut ans = vec![Expr::int(0); coefficients.len()];
            if !c.is_zero() {
                // Ansatz: yp = sum_{k=0}^{d} A_k * x^k
                // c*A_k + b*(k+1)*A_{k+1} + a*(k+2)*(k+1)*A_{k+2} = p_k
                for k in (0..coefficients.len()).rev() {
                    let mut rhs = coefficients[k].clone();
                    if k + 1 < coefficients.len() && !b.is_zero() {
                        rhs = Expr::sub(
                            rhs,
                            Expr::mul(
                                b.clone(),
                                Expr::mul(Expr::int((k + 1) as i64), ans[k + 1].clone()),
                            ),
                        );
                    }
                    if k + 2 < coefficients.len() && !a.is_zero() {
                        rhs = Expr::sub(
                            rhs,
                            Expr::mul(
                                a.clone(),
                                Expr::mul(
                                    Expr::int(((k + 2) * (k + 1)) as i64),
                                    ans[k + 2].clone(),
                                ),
                            ),
                        );
                    }
                    ans[k] = ratsimp(&Expr::div(rhs.clone(), c.clone()))
                        .unwrap_or_else(|_| Expr::div(rhs, c.clone()));
                }
            } else if !b.is_zero() {
                // Ansatz: yp = sum_{k=0}^{d} A_k * x^{k+1}
                // b*(k+1)*A_k + a*(k+2)*(k+1)*A_{k+1} = p_k
                for k in (0..coefficients.len()).rev() {
                    let mut rhs = coefficients[k].clone();
                    if k + 1 < coefficients.len() && !a.is_zero() {
                        rhs = Expr::sub(
                            rhs,
                            Expr::mul(
                                a.clone(),
                                Expr::mul(
                                    Expr::int(((k + 2) * (k + 1)) as i64),
                                    ans[k + 1].clone(),
                                ),
                            ),
                        );
                    }
                    let denom = Expr::mul(b.clone(), Expr::int((k + 1) as i64));
                    ans[k] = ratsimp(&Expr::div(rhs.clone(), denom.clone()))
                        .unwrap_or_else(|_| Expr::div(rhs, denom));
                }
            }

```

## 4. Step 1 — Exact Special Angles, Inverse-Trig Values & `acot(0)` (`rtest_trig.mac`)

*Upstream reference: `References/maxima-5.50.0/src/trigi.lisp` (`simp-%sin`, `simp-%cos`, `simp-%tan`, `simp-%asin`, `simp-%acos`, `simp-%atan`, `simp-%acot`).*

### Edit 1A: Fix `acot(0)` / `acot(0.0)` in `sym-core/src/parser/maxima.rs:485`

Currently line **485** rewrites `acot(u)` unconditionally to `atan(1 / u)`, which turns `acot(0)` and `acot(0.0)` into `atan(1 / 0)` (breaking `rtest_trig.mac` Pairs #75 and #145).

Replace line **485**:

```
        "acot" => arity_one(|u| Expr::atan(Expr::div(Expr::int(1), u)), &mut args),

```

With:

```
        "acot" => arity_one(
            |u| {
                if u.is_zero() {
                    Expr::div(Expr::pi(), Expr::int(2))
                } else {
                    Expr::atan(Expr::div(Expr::int(1), u))
                }
            },
            &mut args,
        ),

```

### Edit 1B: Add exact special-angle rules in `sym-core/src/rules/trigonometric.rs`

Append these `SourcedRule` entries inside `trigonometric_rules()` right after `"cos-two-pi"` (line **73**):

```
        // Maxima: trigi.lisp:simp-%sin — sin(%pi/6) -> 1/2
        SourcedRule::new(
            "sin-pi-sixth",
            RuleProvenance::new("trigi.lisp", "simp-%sin", "sin(%pi/6) -> 1/2", false),
            rewrite!("sin-pi-sixth"; "(sin (/ pi 6))" => "(/ 1 2)"),
        ),
        // Maxima: trigi.lisp:simp-%cos — cos(%pi/6) -> sqrt(3)/2
        SourcedRule::new(
            "cos-pi-sixth",
            RuleProvenance::new("trigi.lisp", "simp-%cos", "cos(%pi/6) -> sqrt(3)/2", false),
            rewrite!("cos-pi-sixth"; "(cos (/ pi 6))" => "(/ (sqrt 3) 2)"),
        ),
        // Maxima: trigi.lisp:simp-%tan — tan(%pi/6) -> 1/sqrt(3)
        SourcedRule::new(
            "tan-pi-sixth",
            RuleProvenance::new("trigi.lisp", "simp-%tan", "tan(%pi/6) -> 1/sqrt(3)", false),
            rewrite!("tan-pi-sixth"; "(tan (/ pi 6))" => "(/ 1 (sqrt 3))"),
        ),
        // Maxima: trigi.lisp:simp-%sin — sin(%pi/4) -> 1/sqrt(2)
        SourcedRule::new(
            "sin-pi-fourth",
            RuleProvenance::new("trigi.lisp", "simp-%sin", "sin(%pi/4) -> 1/sqrt(2)", false),
            rewrite!("sin-pi-fourth"; "(sin (/ pi 4))" => "(/ 1 (sqrt 2))"),
        ),
        // Maxima: trigi.lisp:simp-%cos — cos(%pi/4) -> 1/sqrt(2)
        SourcedRule::new(
            "cos-pi-fourth",
            RuleProvenance::new("trigi.lisp", "simp-%cos", "cos(%pi/4) -> 1/sqrt(2)", false),
            rewrite!("cos-pi-fourth"; "(cos (/ pi 4))" => "(/ 1 (sqrt 2))"),
        ),
        // Maxima: trigi.lisp:simp-%tan — tan(%pi/4) -> 1
        SourcedRule::new(
            "tan-pi-fourth",
            RuleProvenance::new("trigi.lisp", "simp-%tan", "tan(%pi/4) -> 1", false),
            rewrite!("tan-pi-fourth"; "(tan (/ pi 4))" => "1"),
        ),
        // Maxima: trigi.lisp:simp-%sin — sin(%pi/3) -> sqrt(3)/2
        SourcedRule::new(
            "sin-pi-third",
            RuleProvenance::new("trigi.lisp", "simp-%sin", "sin(%pi/3) -> sqrt(3)/2", false),
            rewrite!("sin-pi-third"; "(sin (/ pi 3))" => "(/ (sqrt 3) 2)"),
        ),
        // Maxima: trigi.lisp:simp-%cos — cos(%pi/3) -> 1/2
        SourcedRule::new(
            "cos-pi-third",
            RuleProvenance::new("trigi.lisp", "simp-%cos", "cos(%pi/3) -> 1/2", false),
            rewrite!("cos-pi-third"; "(cos (/ pi 3))" => "(/ 1 2)"),
        ),
        // Maxima: trigi.lisp:simp-%tan — tan(%pi/3) -> sqrt(3)
        SourcedRule::new(
            "tan-pi-third",
            RuleProvenance::new("trigi.lisp", "simp-%tan", "tan(%pi/3) -> sqrt(3)", false),
            rewrite!("tan-pi-third"; "(tan (/ pi 3))" => "(sqrt 3)"),
        ),
        // Maxima: trigi.lisp:simp-%cos — cos(x + %pi) -> -cos(x)
        SourcedRule::new(
            "cos-add-pi",
            RuleProvenance::new("trigi.lisp", "simp-%cos", "cos(x + %pi) -> -cos(x)", false),
            rewrite!("cos-add-pi"; "(cos (+ ?x pi))" => "(neg (cos ?x))"),
        ),
        // Maxima: trigi.lisp:simp-%sin — sin(x + %pi) -> -sin(x)
        SourcedRule::new(
            "sin-add-pi",
            RuleProvenance::new("trigi.lisp", "simp-%sin", "sin(x + %pi) -> -sin(x)", false),
            rewrite!("sin-add-pi"; "(sin (+ ?x pi))" => "(neg (sin ?x))"),
        ),

```

### Edit 1C: Add inverse-trig exact values & parity in `sym-core/src/rules/hyperbolic.rs`

Append these `SourcedRule` entries inside `hyperbolic_rules()` right after `"atan-zero"` (line **116**). They unlock `rtest_trig.mac` Pairs #130, #134, #135, #145–#149, #165:

```
        // Maxima: trigi.lisp:simp-%asin — asin(-x) -> -asin(x)
        SourcedRule::new(
            "asin-neg",
            RuleProvenance::new("trigi.lisp", "simp-%asin", "asin(-x) -> -asin(x)", false),
            rewrite!("asin-neg"; "(asin (neg ?x))" => "(neg (asin ?x))"),
        ),
        // Maxima: trigi.lisp:simp-%atan — atan(-x) -> -atan(x)
        SourcedRule::new(
            "atan-neg",
            RuleProvenance::new("trigi.lisp", "simp-%atan", "atan(-x) -> -atan(x)", false),
            rewrite!("atan-neg"; "(atan (neg ?x))" => "(neg (atan ?x))"),
        ),
        // Maxima: trigi.lisp:simp-%asin — asin(1) -> %pi/2
        SourcedRule::new(
            "asin-one",
            RuleProvenance::new("trigi.lisp", "simp-%asin", "asin(1) -> %pi/2", false),
            rewrite!("asin-one"; "(asin 1)" => "(/ pi 2)"),
        ),
        // Maxima: trigi.lisp:simp-%asin — asin(1/2) -> %pi/6
        SourcedRule::new(
            "asin-half",
            RuleProvenance::new("trigi.lisp", "simp-%asin", "asin(1/2) -> %pi/6", false),
            rewrite!("asin-half"; "(asin (/ 1 2))" => "(/ pi 6)"),
        ),
        // Maxima: trigi.lisp:simp-%asin — asin(1/sqrt(2)) -> %pi/4
        SourcedRule::new(
            "asin-inv-sqrt2",
            RuleProvenance::new("trigi.lisp", "simp-%asin", "asin(1/sqrt(2)) -> %pi/4", false),
            rewrite!("asin-inv-sqrt2"; "(asin (/ 1 (sqrt 2)))" => "(/ pi 4)"),
        ),
        // Maxima: trigi.lisp:simp-%asin — asin(sqrt(3)/2) -> %pi/3
        SourcedRule::new(
            "asin-sqrt3-half",
            RuleProvenance::new("trigi.lisp", "simp-%asin", "asin(sqrt(3)/2) -> %pi/3", false),
            rewrite!("asin-sqrt3-half"; "(asin (/ (sqrt 3) 2))" => "(/ pi 3)"),
        ),
        // Maxima: trigi.lisp:simp-%acos — acos(0) -> %pi/2
        SourcedRule::new(
            "acos-zero",
            RuleProvenance::new("trigi.lisp", "simp-%acos", "acos(0) -> %pi/2", false),
            rewrite!("acos-zero"; "(acos 0)" => "(/ pi 2)"),
        ),
        // Maxima: trigi.lisp:simp-%acos — acos(-1) -> %pi
        SourcedRule::new(
            "acos-neg-one",
            RuleProvenance::new("trigi.lisp", "simp-%acos", "acos(-1) -> %pi", false),
            rewrite!("acos-neg-one"; "(acos -1)" => "pi"),
        ),
        // Maxima: trigi.lisp:simp-%acos — acos(1/2) -> %pi/3
        SourcedRule::new(
            "acos-half",
            RuleProvenance::new("trigi.lisp", "simp-%acos", "acos(1/2) -> %pi/3", false),
            rewrite!("acos-half"; "(acos (/ 1 2))" => "(/ pi 3)"),
        ),
        // Maxima: trigi.lisp:simp-%acos — acos(1/sqrt(2)) -> %pi/4
        SourcedRule::new(
            "acos-inv-sqrt2",
            RuleProvenance::new("trigi.lisp", "simp-%acos", "acos(1/sqrt(2)) -> %pi/4", false),
            rewrite!("acos-inv-sqrt2"; "(acos (/ 1 (sqrt 2)))" => "(/ pi 4)"),
        ),
        // Maxima: trigi.lisp:simp-%acos — acos(sqrt(3)/2) -> %pi/6
        SourcedRule::new(
            "acos-sqrt3-half",
            RuleProvenance::new("trigi.lisp", "simp-%acos", "acos(sqrt(3)/2) -> %pi/6", false),
            rewrite!("acos-sqrt3-half"; "(acos (/ (sqrt 3) 2))" => "(/ pi 6)"),
        ),
        // Maxima: trigi.lisp:simp-%acos — acos(-sqrt(3)/2) -> 5*%pi/6
        SourcedRule::new(
            "acos-neg-sqrt3-half",
            RuleProvenance::new("trigi.lisp", "simp-%acos", "acos(-sqrt(3)/2) -> 5*%pi/6", false),
            rewrite!("acos-neg-sqrt3-half"; "(acos (neg (/ (sqrt 3) 2)))" => "(/ (* 5 pi) 6)"),
        ),
        // Maxima: trigi.lisp:simp-%atan — atan(1) -> %pi/4
        SourcedRule::new(
            "atan-one",
            RuleProvenance::new("trigi.lisp", "simp-%atan", "atan(1) -> %pi/4", false),
            rewrite!("atan-one"; "(atan 1)" => "(/ pi 4)"),
        ),
        // Maxima: trigi.lisp:simp-%atan — atan(sqrt(3)) -> %pi/3
        SourcedRule::new(
            "atan-sqrt3",
            RuleProvenance::new("trigi.lisp", "simp-%atan", "atan(sqrt(3)) -> %pi/3", false),
            rewrite!("atan-sqrt3"; "(atan (sqrt 3))" => "(/ pi 3)"),
        ),
        // Maxima: trigi.lisp:simp-%atan — atan(1/sqrt(3)) -> %pi/6
        SourcedRule::new(
            "atan-inv-sqrt3",
            RuleProvenance::new("trigi.lisp", "simp-%atan", "atan(1/sqrt(3)) -> %pi/6", false),
            rewrite!("atan-inv-sqrt3"; "(atan (/ 1 (sqrt 3)))" => "(/ pi 6)"),
        ),

```

## 5. Step 2 — Half-Angle & Assumption-Aware Trig Simplifier (`sym-core/src/maxima_ops.rs`)

*Upstream references: `References/maxima-5.50.0/src/halfangle.lisp` (`halfangle`, `halfangleaux`), `src/trigi.lisp` (`simp-%tan`, `piargs`).*

In `rtest_trig.mac`, **34 pairs (#82–#125)** test `halfangles: true`, and **Pairs #69–#70** test `tan(n*%pi) = 0` under `declare(n, integer)`.

Add the following public function at the bottom of `sym-core/src/maxima_ops.rs` (gated on `#[cfg(feature = "assume")]`):

```
/// Simplify trigonometric/hyperbolic expressions using scoped assumptions,
/// Maxima `halfangles` (`halfangle.lisp`), and integer-multiple-of-`%pi` rules (`trigi.lisp`).
#[cfg(feature = "assume")]
pub fn simplify_trig_with_assumptions(
    expr: &Expr,
    assumptions: Option<&crate::assume::Assumptions>,
    halfangles: bool,
) -> Expr {
    simplify_trig_inner(expr, assumptions, halfangles, 0)
}

#[cfg(feature = "assume")]
fn is_integer_multiple_of_pi(arg: &Expr, assumptions: Option<&crate::assume::Assumptions>) -> bool {
    use crate::assume::{PredicateResult, PropertyKind};
    let is_int_expr = |e: &Expr| -> bool {
        match e {
            Expr::Const(r) => Rat::is_integer(r),
            Expr::Neg(inner) => matches!(inner.as_ref(), Expr::Const(r) if Rat::is_integer(r)),
            _ => assumptions.is_some_and(|ctx| {
                ctx.has_property(e, PropertyKind::Integer) == PredicateResult::True
            }),
        }
    };
    match arg {
        Expr::Pi => true,
        Expr::Neg(inner) => is_integer_multiple_of_pi(inner, assumptions),
        Expr::Mul(a, b) => {
            (is_int_expr(a) && is_integer_multiple_of_pi(b, assumptions))
                || (is_int_expr(b) && is_integer_multiple_of_pi(a, assumptions))
        }
        _ => false,
    }
}

/// Extract `u` from `u / 2` or `(1/2) * u`.
#[cfg(feature = "assume")]
fn split_half_arg(arg: &Expr) -> Option<Expr> {
    let half = num_rational::BigRational::new(1.into(), 2.into());
    match arg {
        Expr::Div(num, den) if matches!(den.as_ref(), Expr::Const(r) if *r == Rat::from_int(2)) => {
            Some((**num).clone())
        }
        Expr::Mul(a, b) if matches!(a.as_ref(), Expr::Const(r) if *r == half) => Some((**b).clone()),
        Expr::Mul(a, b) if matches!(b.as_ref(), Expr::Const(r) if *r == half) => Some((**a).clone()),
        _ => None,
    }
}

/// Determine the sign (+1 or -1) for `sin(u/2)` or `cos(u/2)` under `assumptions`
/// matching Maxima `halfangle.lisp:halfangleaux`.
#[cfg(feature = "assume")]
fn halfangle_sign(
    u: &Expr,
    is_sin: bool,
    assumptions: Option<&crate::assume::Assumptions>,
) -> Option<i8> {
    use crate::assume::{Comparison, PredicateResult, Sign};
    let ctx = assumptions?;
    let two_pi = Expr::mul(Expr::int(2), Expr::pi());
    let neg_two_pi = Expr::neg(two_pi.clone());
    let pi = Expr::pi();
    let neg_pi = Expr::neg(pi.clone());

    // Split u = re + %i*im using complex::rectform when available
    #[cfg(feature = "complex")]
    let (re, im) = crate::complex::rectform(u);
    #[cfg(not(feature = "complex"))]
    let (re, im) = (u.clone(), Expr::int(0));

    let im_sign = ctx.sign(&im);
    if is_sin {
        // sin(u/2): sign is (-1)^floor(re/(2*pi)) for re not on boundary 2*k*pi.
        // On boundary re = 0: +1 if im > 0, -1 if im < 0.
        // On boundary re = 2*pi: +1 if im < 0, -1 if im > 0.
        if re.is_zero() {
            return match im_sign {
                Sign::Pos => Some(1),
                Sign::Neg => Some(-1),
                _ => None,
            };
        }
        let re_minus_2pi = ratsimp(&Expr::sub(re.clone(), two_pi.clone()))
            .unwrap_or_else(|_| Expr::sub(re.clone(), two_pi.clone()));
        if re_minus_2pi.is_zero() {
            return match im_sign {
                Sign::Neg => Some(1),
                Sign::Pos => Some(-1),
                _ => None,
            };
        }
        if ctx.is(&re, Comparison::GreaterThan, &Expr::int(0)) == PredicateResult::True
            && ctx.is(&re, Comparison::LessThan, &two_pi) == PredicateResult::True
        {
            return Some(1);
        }
        if ctx.is(&re, Comparison::GreaterThan, &neg_two_pi) == PredicateResult::True
            && ctx.is(&re, Comparison::LessThan, &Expr::int(0)) == PredicateResult::True
        {
            return Some(-1);
        }
    } else {
        // cos(u/2): sign is (-1)^floor((re + pi)/(2*pi)).
        // For -pi < re < pi (including re = 0): +1.
        // On boundary re = pi: +1 if im < 0, -1 if im > 0.
        if re.is_zero() {
            return Some(1);
        }
        let re_minus_pi = ratsimp(&Expr::sub(re.clone(), pi.clone()))
            .unwrap_or_else(|_| Expr::sub(re.clone(), pi.clone()));
        if re_minus_pi.is_zero() {
            return match im_sign {
                Sign::Neg => Some(1),
                Sign::Pos => Some(-1),
                _ => None,
            };
        }
        if ctx.is(&re, Comparison::GreaterThan, &neg_pi) == PredicateResult::True
            && ctx.is(&re, Comparison::LessThan, &pi) == PredicateResult::True
        {
            return Some(1);
        }
    }
    None
}

#[cfg(feature = "assume")]
fn simplify_trig_inner(
    expr: &Expr,
    assumptions: Option<&crate::assume::Assumptions>,
    halfangles: bool,
    depth: usize,
) -> Expr {
    if depth > 256 || crate::cancel::is_cancelled() {
        return expr.clone();
    }
    use crate::assume::Sign;
    match expr {
        Expr::Tan(arg) => {
            let a = simplify_trig_inner(arg, assumptions, halfangles, depth + 1);
            if is_integer_multiple_of_pi(&a, assumptions) {
                return Expr::int(0);
            }
            Expr::tan(a)
        }
        Expr::Atan(arg) => {
            let a = simplify_trig_inner(arg, assumptions, halfangles, depth + 1);
            match &a {
                Expr::Var(v) if v == "inf" => return Expr::div(Expr::pi(), Expr::int(2)),
                Expr::Var(v) if v == "minf" => return Expr::neg(Expr::div(Expr::pi(), Expr::int(2))),
                Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == "inf") => {
                    return Expr::neg(Expr::div(Expr::pi(), Expr::int(2)));
                }
                Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(v) if v == "minf") => {
                    return Expr::div(Expr::pi(), Expr::int(2));
                }
                _ => Expr::atan(a),
            }
        }
        Expr::Pow(base, exp) if halfangles => {
            let b = simplify_trig_inner(base, assumptions, false, depth + 1);
            let e = simplify_trig_inner(exp, assumptions, halfangles, depth + 1);
            if matches!(&e, Expr::Const(r) if *r == Rat::from_int(2)) {
                match &b {
                    Expr::Sin(arg) => {
                        if let Some(u) = split_half_arg(arg) {
                            return Expr::div(Expr::sub(Expr::int(1), Expr::cos(u)), Expr::int(2));
                        }
                    }
                    Expr::Cos(arg) => {
                        if let Some(u) = split_half_arg(arg) {
                            return Expr::div(Expr::add(Expr::int(1), Expr::cos(u)), Expr::int(2));
                        }
                    }
                    Expr::Sinh(arg) => {
                        if let Some(u) = split_half_arg(arg) {
                            return Expr::div(Expr::sub(Expr::cosh(u), Expr::int(1)), Expr::int(2));
                        }
                    }
                    Expr::Cosh(arg) => {
                        if let Some(u) = split_half_arg(arg) {
                            return Expr::div(Expr::add(Expr::cosh(u), Expr::int(1)), Expr::int(2));
                        }
                    }
                    _ => {}
                }
            }
            Expr::pow(
                simplify_trig_inner(base, assumptions, halfangles, depth + 1),
                e,
            )
        }
        Expr::Sin(arg) => {
            let a = simplify_trig_inner(arg, assumptions, halfangles, depth + 1);
            if is_integer_multiple_of_pi(&a, assumptions) {
                return Expr::int(0);
            }
            if halfangles
                && let Some(u) = split_half_arg(&a)
                && let Some(sgn) = halfangle_sign(&u, true, assumptions)
            {
                let mag = Expr::div(
                    Expr::sqrt(Expr::sub(Expr::int(1), Expr::cos(u))),
                    Expr::sqrt(Expr::int(2)),
                );
                return if sgn < 0 { Expr::neg(mag) } else { mag };
            }
            Expr::sin(a)
        }
        Expr::Cos(arg) => {
            let a = simplify_trig_inner(arg, assumptions, halfangles, depth + 1);
            if halfangles
                && let Some(u) = split_half_arg(&a)
                && let Some(sgn) = halfangle_sign(&u, false, assumptions)
            {
                let mag = Expr::div(
                    Expr::sqrt(Expr::add(Expr::int(1), Expr::cos(u))),
                    Expr::sqrt(Expr::int(2)),
                );
                return if sgn < 0 { Expr::neg(mag) } else { mag };
            }
            Expr::cos(a)
        }
        Expr::Sinh(arg) => {
            let a = simplify_trig_inner(arg, assumptions, halfangles, depth + 1);
            if halfangles && let Some(u) = split_half_arg(&a) {
                let mag = Expr::sqrt(Expr::div(
                    Expr::sub(Expr::cosh(u.clone()), Expr::int(1)),
                    Expr::int(2),
                ));
                if let Some(ctx) = assumptions {
                    match ctx.sign(&u) {
                        Sign::Pos => return mag,
                        Sign::Neg => return Expr::neg(mag),
                        _ => {}
                    }
                }
                return Expr::mul(Expr::div(Expr::abs(u.clone()), u), mag);
            }
            Expr::sinh(a)
        }
        Expr::Cosh(arg) => {
            let a = simplify_trig_inner(arg, assumptions, halfangles, depth + 1);
            if halfangles && let Some(u) = split_half_arg(&a) {
                return Expr::sqrt(Expr::div(
                    Expr::add(Expr::cosh(u), Expr::int(1)),
                    Expr::int(2),
                ));
            }
            Expr::cosh(a)
        }
        _ => map_children(expr, &|c| {
            simplify_trig_inner(c, assumptions, halfangles, depth + 1)
        }),
    }
}

```

## 6. Step 3 — Symbolic Linear Substitution & `%e^u` Normalization (`sym-core/src/integrate/`)

*Why this matters:* `linear_in` in `sym-core/src/integrate/mod.rs:37` currently rejects ANY expression containing a parameter variable (`if p.vars().iter().any(|v| v != var) { return None; }`). That single check breaks **over 200 pairs** in `rtest_integrate.mac` (`integrate(a^(c*z), z)`, `integrate(%e^(a*z+b), z)`, `integrate(%e^(a*z), z)`, etc.).

### Edit 3A: Add `linear_in_symbolic` in `sym-core/src/integrate/mod.rs`

Insert right after `linear_in` (line **52** of `sym-core/src/integrate/mod.rs`):

```
/// Interpret `expr` as a linear form `a*var + b` where `a` and `b` may contain
/// symbolic parameters independent of `var`. Returns `Some((a, b))` with `a != 0`.
pub(crate) fn linear_in_symbolic(expr: &Expr, var: &str) -> Option<(Expr, Expr)> {
    use crate::diff::differentiate;
    use crate::poly::{expand, ratsimp};

    if is_constant_wrt(expr, var) {
        return None;
    }
    let d1 = differentiate(expr, var);
    let a = ratsimp(&d1).unwrap_or_else(|_| expand(&d1));
    if a.is_zero() || !is_constant_wrt(&a, var) {
        return None;
    }
    let b_raw = Expr::sub(expr.clone(), Expr::mul(a.clone(), Expr::var(var)));
    let b = ratsimp(&b_raw).unwrap_or_else(|_| expand(&b_raw));
    if !is_constant_wrt(&b, var) {
        return None;
    }
    Some((a, b))
}

```

### Edit 3B: Upgrade `sym-core/src/integrate/sin.rs` to use `linear_in_symbolic`

In `sym-core/src/integrate/sin.rs`, replace `linear_coeff` (lines **7–10**) and `integrate_elementary` (lines **13–104**) so every elementary function handles symbolic linear arguments `a*var + b` AND `Expr::Pow(Expr::E, u)` is treated identically to `Expr::Exp(u)`:

```
use super::{Expr, is_constant_wrt, linear_in_symbolic};
use num_traits::One;

fn linear_coeff_expr(u: &Expr, var: &str) -> Option<Expr> {
    let (a, _) = linear_in_symbolic(u, var)?;
    if a.is_zero() { None } else { Some(a) }
}

fn div_by_coeff(numer: Expr, a: Expr) -> Expr {
    if a.is_one() {
        numer
    } else {
        Expr::div(numer, a)
    }
}

```

Then in `integrate_elementary(expr, var)`:

* Replace every `let a = linear_coeff(u, var)?;` with `let a = linear_coeff_expr(u, var)?;` and `Expr::constant(a)` with `a` (using `div_by_coeff` when `a == 1` so `integrate(%e^z, z)` returns `%e^z` cleanly!).

* For `Expr::Sqrt(u)`: `denom = Expr::mul(Expr::int(3), a)`.

* For `Expr::Pow(c, u) if is_constant_wrt(c, var)`:

  ```
        Expr::Pow(c, u) if is_constant_wrt(c, var) => {
            if c.is_zero() {
                return Some(Expr::int(0));
            }
            if c.is_one() {
                return Some(Expr::var(var));
            }
            if let Some(a) = linear_coeff_expr(u, var) {
                if matches!(c.as_ref(), Expr::E) {
                    return Some(div_by_coeff(expr.clone(), a));
                }
                let denom = if a.is_one() {
                    Expr::ln((**c).clone())
                } else {
                    Expr::mul(a, Expr::ln((**c).clone()))
                };
                return Some(Expr::div(expr.clone(), denom));
            }
            try_integrate_exp_special(expr, var)
        }
  
  ```

* Also call `try_integrate_exp_special(expr, var)` as the fallback inside `Expr::Exp(u)` when `linear_coeff_expr(u, var)` returns `None`!

### Edit 3C: Upgrade `integrate_quotient` & `integrate_pow` in `sym-core/src/integrate/mod.rs`

1. In `integrate_quotient` (line **367**), when `is_constant_wrt(a, var)`:

   * After the existing `linear_in(b, var)` check, add a symbolic linear fallback:

     ```
     if let Some((coef, _)) = linear_in_symbolic(b, var) {
         return Expr::mul(Expr::div(a.clone(), coef), Expr::ln(b.clone()));
     }
     
     ```

2. In `integrate_pow` (line **468**), after the existing `linear_in(base, var)` check, add:

   ```
        if let Some((coef, _)) = linear_in_symbolic(base, var) {
            if n == Rat::from_int(-1) {
                return Expr::div(Expr::ln(base.clone()), coef);
            }
            let new_exp = &n + BigRational::one();
            let scale = Expr::mul(coef, Expr::constant(new_exp.clone()));
            return Expr::div(Expr::pow(base.clone(), Expr::constant(new_exp)), scale);
        }
   
   ```

3. In `integrate_pow` (line **482**), handle `Expr::Pow(base, exp)` when `is_constant_wrt(exp, var)` and `base == var` with symbolic `exp` (e.g. `z^n` or `z^(v-1)` where `as_const(exp)` is `None`): keep existing `integrate_pow_with_assumptions`, and ensure `integrate_pow` calls `sin::integrate_elementary(expr, var)` (which now handles `a^(c*z)`, `%e^(a*z+b)`, and `try_integrate_exp_special`).

### Edit 3D: Upgrade `sym-core/src/integrate/ibp.rs`

1. Replace `linear_coeff_expr` (lines **44–51**) with:

   ```
   fn linear_coeff_expr(w: &Expr, var: &str) -> Option<Expr> {
       let (a, _) = super::linear_in_symbolic(w, var)?;
       if a.is_zero() { None } else { Some(a) }
   }
   
   ```

2. In `ibp_power_times` (line **123**), add a match arm right after `Expr::Exp(w)`:

   ```
        Expr::Pow(base, w) if matches!(base.as_ref(), Expr::E) => {
            let a = linear_coeff_expr(w, var)?;
            let e = other.clone();
            let mut acc = Expr::div(e.clone(), a.clone());
            for k in 1..=n {
                if crate::cancel::is_cancelled() {
                    return None;
                }
                let term = Expr::div(Expr::mul(x_power(var, k), e.clone()), a.clone());
                let sub = Expr::mul(Expr::div(Expr::int(i64::from(k)), a.clone()), acc);
                acc = Expr::sub(term, sub);
            }
            Some(acc)
        }
   
   ```

## 7. Step 4 — Exponential-Power, Product-of-Exponentials & `gamma_incomplete` Rules (`sym-core/src/integrate/sin.rs`)

*Upstream reference: `References/maxima-5.50.0/src/sin.lisp` (`integrate-exp-special`, `superexpt`, `monstertrig`).*

Add these helpers to `sym-core/src/integrate/sin.rs` and invoke `try_integrate_product_special(expr, var)` inside `integrate_product` in `sym-core/src/integrate/mod.rs` (right before `sin::integrate_elementary(expr, var)`):

### Exact Mathematical Formulas to Implement

1. **Non-elementary guard (MANDATORY FIRST LINE of `try_integrate_exp_special`)**:

   ```
   if crate::cancel::is_cancelled() || super::is_proven_non_elementary(expr, var) {
       return None;
   }
   
   ```

2. **Extract base and exponent** from `Expr::Exp(u)` (`base = E, log_base = 1`) or `Expr::Pow(base, u)` with `is_constant_wrt(base, var)` (`log_base = Expr::ln(base)` unless `base == E`).

   * Also flatten `(z^r)^p` into power `z^(r*p)` and `sqrt(z)` into `z^(1/2)` and `sqrt(z^2)` (when `base` is `z`)!

3. **Pattern A — Exponential of square root (`r = 1/2`, unlocks `rtest_integrate.mac` #11, #19, etc.)**:

   * Match exponent $u = c \cdot \sqrt{z} + d$ where $c, d$ are free of $z$ and $c \neq 0$.

   * Let $k = c \cdot \ln(\text{base})$ (or just $c$ if base is $e$).

   * Return:
     

     $$
     \int \text{base}^{c\sqrt{z}+d}\,dz = \frac{2\,(k\sqrt{z} - 1)\,\text{base}^{c\sqrt{z}+d}}{k^2}
     $$

4. **Pattern B — Exponential of general power (`a^(b*z^r)` and `%e^(a*z^r)`, unlocks `rtest_integrate.mac` #7, #12, #15, #20, etc.)**:

   * **Gate:** `#[cfg(feature = "specfn")]`.

   * Match exponent $u = c \cdot z^r + d$ where $c, r, d$ are free of $z$, $c \neq 0$, $r \neq 0$, $r \neq 1$, and **(CRITICAL)** do NOT match when `expr` is `Expr::Exp(_)` with numeric integer `r >= 2` (already blocked by `is_proven_non_elementary`).

   * Let $k = c \cdot \ln(\text{base})$ (or $c$ if base is $e$), $w = -k \cdot z^r$, $a_{\Gamma} = 1/r$.

   * Return (matching Maxima's exact formula in `sin.lisp` and `rtest_integrate.mac` #7/#15):
     

     $$
     \int \text{base}^{c z^r + d}\,dz = -\frac{\text{base}^d \cdot z \cdot \Gamma(1/r, -k z^r)}{r \cdot (-k z^r)^{1/r}}
     $$

     
     (omit the $\text{base}^d$ factor when $d = 0$).

5. **Pattern C — Power times exponential (`z^m * a^(b*z^r)` and `z^(v-1) * a^(b*z)`, unlocks `rtest_integrate.mac` #23, #25, #27, #28, #29, #71, #109, #111, etc.)**:

   * **Gate:** `#[cfg(feature = "specfn")]`.

   * In `try_integrate_product_special(expr, var)`: split `Expr::Mul(lhs, rhs)` into a power factor $z^m$ (where $m$ is free of $z$, including $z^1$ or $z^{v-1}$) and an exponential factor $\text{base}^{c z^r + d}$ (where $r = 1$ for linear exponent $c z + d$, or general $r$ free of $z$).

   * **Skip** if $m$ is a positive small integer AND $r = 1$ AND `base == E` (already handled cleanly by `ibp.rs` with elementary antiderivative, preserving `test_integrate_x_times_exponential`!).

   * Otherwise, let $v = m + 1$, $a_{\Gamma} = v / r$, $k = c \cdot \ln(\text{base})$ (or $c$ if base is $e$), $w = -k \cdot z^r$:
     

     $$
     \int z^m \cdot \text{base}^{c z^r + d}\,dz = -\frac{\text{base}^d \cdot z^{v} \cdot \Gamma(v/r, -k z^r)}{r \cdot (-k z^r)^{v/r}}
     $$

     
     (when $r = 1$: $-\frac{\text{base}^d \cdot z^v \cdot \Gamma(v, -k z)}{(-k z)^v}$, matching `rtest_integrate.mac` #23, #25, #27, #28 verbatim!).

6. **Pattern D — Product of two exponentials (`a^(b*z + e) * h^(c*z + g)`, unlocks 30+ pairs in `rtest_integrate.mac` #265+)**:

   * In `try_integrate_product_special(expr, var)`: if both factors of `Expr::Mul(lhs, rhs)` are exponentials $b_1^{u_1(z)}$ and $b_2^{u_2(z)}$ where $u_1 = c_1 z + d_1$ and $u_2 = c_2 z + d_2$ are linear in $z$:

   * Let $k = c_1 \ln(b_1) + c_2 \ln(b_2)$ (using $1$ for $\ln(e)$).

   * If $k$ is not zero, return:
     

     $$
     \int b_1^{u_1} b_2^{u_2}\,dz = \frac{b_1^{u_1} b_2^{u_2}}{k}
     $$

7. **Pattern E — `monstertrig` odd-power `sin`/`cos` & standard radical/reciprocal integrals (`sin.rs`)**:

   * $\int \sin(u)^m \cos(u)\,dx = \frac{\sin(u)^{m+1}}{(m+1) u'}$ and $\int \cos(u)^m \sin(u)\,dx = -\frac{\cos(u)^{m+1}}{(m+1) u'}$ (for linear $u = a x + b$).

   * $\int \frac{1}{\cos(u)^2}\,dx = \frac{\tan(u)}{u'}$ and $\int \frac{1}{\sin(u)^2}\,dx = -\frac{\cos(u)}{u' \sin(u)}$.

   * $\int \frac{1}{x^2 + a^2}\,dx = \frac{1}{a}\arctan(x/a)$ and $\int \frac{1}{\sqrt{a^2 - x^2}}\,dx = \arcsin(x/a)$ (when $a$ is free of $x$).

## 8. Step 5 — Wire Phase P4 Session Support & `phase_p4_parity_gates` (`tests/integration/golden_parity.rs`)

### Edit 5A: Extend `MacSession` flags (`tests/integration/golden_parity.rs:834-864`)

Add three boolean fields to `MacSession`:

```
    halfangles: bool,
    triginverses_all: bool,
    domain_complex: bool,

```

Initialize all three to `false` in `MacSession::new()`, and reset all three to `false` in `kill(all)` and `reset()`.

### Edit 5B: Save/restore flags in `block([locals], ...)` and assignments (`golden_parity.rs:950-985` & `1106-1112`)

When `lhs` is `"halfangles"`, `"triginverses"`, or `"domain"` in `var: expr` (both top-level and inside `block([...])`):

* `"halfangles"`: set `self.halfangles = (rhs.trim() == "true")` (and restore previous value on `block` exit).

* `"triginverses"`: set `self.triginverses_all = (rhs.trim() == "all")` (and restore on `block` exit).

* `"domain"`: set `self.domain_complex = (rhs.trim() == "complex")` (and restore on `block` exit).

### Edit 5C: Strip Maxima `ev`-style trailing modifier flags on statements (`golden_parity.rs:920`)

Many pairs in `rtest_trig.mac` and `rtest_integrate.mac` use trailing comma modifiers like:

* `integrate(a^(b*sqrt(z)),z),radcan,factor`

* `atan2(2*sin(x), 2*cos(x)), triginverses : all`

* `integrate(z^n*%e^(a*z),z),factor`

Right after `if t.is_empty()` in `eval_statement`, if `t` is NOT wrapped in `(...)` or `[...]` and `split_top_level_char(t, ',')` has length `>= 2`, temporarily apply any `flag: val` modifiers (`triginverses: all`, `domain: real`, `halfangles: true`), evaluate `parts[0]`, and apply post-simplifiers (`radcan`, `factor`, `trigexpand`, `trigsimp`) in order, then restore the temporary flags.

### Edit 5D: Wire `integrate(...)`, `diffcheck(...)`, and `simplify_trig_with_assumptions` in `MacSession`

1. Add a `strip_call(t, "integrate")` handler in `MacSession::eval_statement` (before `parse_maxima_cas`):

   * If 2 args `(expr, var)`: evaluate/parse `expr`, call `sym_core::integrate::integrate_with_assumptions(&e, &v, Some(&self.assumptions))`, return `Ok(MacValue::Expr(res))`.

   * If 4 args `(expr, var, a, b)`: call `sym_core::integrate::defint::defint_with_assumptions(&e, &v, &a, &b, Some(&self.assumptions))` and map `DefiniteResult::Value(val)` to `Ok(MacValue::Expr(val))`.

2. Add a `strip_call(t, "diffcheck")` handler:

   * `diffcheck(integral_expr, var, simplifier)` (defined in `rtest_integrate.mac:22-26`): evaluate `arg[0]` to `Expr`; if it is `Expr::Integral(_, _)`, return it unchanged; otherwise differentiate `sym_core::diff::differentiate(&e, var)` and apply `ratsimp` / `radcan`!

3. At the general expression fallback (`golden_parity.rs:1521-1526`), run `simplify_trig_with_assumptions(&in_ast, Some(&self.assumptions), self.halfangles)` BEFORE `optimize(&..., &cfg)` (and set `cfg.rule_config.simp_flags.triginverses = TrigInversesMode::All` when `self.triginverses_all` is true).

### Edit 5E: Improve `exprs_equivalent` probe points (`golden_parity.rs:496-513`)

In `exprs_equivalent`, keep the existing 5 points and add 3 positive-base / mixed-sign probe tuples so `log(a)` and `gamma_incomplete(1/r, -a*z^r)` (which require `a > 0` for `log(a)` and `-a*z^r > 0` for real `gamma_incomplete_f64`) evaluate cleanly without returning `None`:

* For each point, if `vars.len() <= 6`, test both the existing uniform grid AND 3 positive-parameter probes where `z in {0.7, 1.3, 1.9}`, `a in {0.35, 0.55, 0.75}` (so `ln(a) < 0` and `-b*z^r*ln(a) > 0`), and other vars in `{0.4, 0.8, 1.2}`.

### Edit 5F: Add `phase_p4_parity_gates` test (`tests/integration/golden_parity.rs`)

Add `#[test] fn phase_p4_parity_gates()` right after `phase_p3_parity_gates`:

1. Run `run_mac_suite(&dir.join("rtest_trig.mac"))` and assert `trig_rate >= 80.0`.

2. Run `run_mac_suite(&dir.join("rtest_integrate.mac"))` and assert `int_rate >= 50.0`.

3. **100% Antiderivative Verification (`diff(F, x) - f == 0`)**:

   * Construct a representative set of **12+ P4 integrals** covering every new family (`a^(c*z)`, `%e^(a*z+b)`, `%e^(a*sqrt(z))`, `a^(b*z^r)`, `%e^(a*z^r)`, `z^(v-1)*%e^(a*z)`, `a^(d*z)*h^(c*z)`, `sin(a*x+b)`, `cos(a*x+b)`, `x*exp(a*x)`, `sin(x)^2*cos(x)`, `1/(x^2 + a^2)`).

   * For each `(f, var)`: compute `F = integrate(&f, var)`, assert `!contains_integral(&F)`, compute `dF = differentiate(&F, var)`, and assert `exprs_equivalent(&dF, &f)` passes!

## 9. Step 6 — Verification Commands & Gate G4 Sign-Off

Run every command in exact order from the workspace root. Every command MUST exit with code `0`:

```
# 1. Verify zero regressions in P4 core unit & property suites
cargo test --test trigonometric
cargo test --test integrate_elementary
cargo test --test integrate_risch
cargo test --test integrate_defint
cargo test --test integrate_correctness

# 2. Verify Gate G4 (rtest_trig >= 80%, rtest_integrate >= 50%, 100% diff(F,x)-f==0)
cargo test --test golden_parity phase_p4_parity_gates -- --nocapture

# 3. Verify zero regressions in P1, P2, P3 gates & ODE suite
cargo test --test solvers_ode
cargo test --test specfn
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture

# 4. Regenerate docs/audits/PARITY_SCOREBOARD.md
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture

# 5. Feature-flag isolation (verifies Step 0A fix + all P4 cfg gates)
cargo build --workspace --all-features
cargo build --workspace --no-default-features
cargo build -p sym-core --no-default-features --features solve,integrate
cargo build -p sym-core --no-default-features --features integrate
cargo build -p sym-core --no-default-features --features integrate,specfn,assume
cargo build -p maxima-rs --no-default-features --features integrate

# 6. Full workspace quality gates (zero warnings allowed)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features

```

### Gate G4 Acceptance Checklist

* \[ \] Step 0 P3 defects fixed (`subst_var` cfg gate, `c == 0 && b != 0` polynomial forcing, `exp(arg)` fallback).

* \[ \] All new `egg` rules in `trigonometric.rs` and `hyperbolic.rs` include `RuleProvenance` citing `trigi.lisp`.

* \[ \] `test_non_elementary_returns_noun` (`exp(x^2)`) and `test_non_elementary_gaussian_returns_noun` (`exp(-x^2)`) remain passing.

* \[ \] `rtest_trig.mac` supported pass rate **`>= 80.0%`**.

* \[ \] `rtest_integrate.mac` supported pass rate **`>= 50.0%`**, with 100% `diff(F, x) - f == 0` verification in `phase_p4_parity_gates`.

* \[ \] `docs/audits/PARITY_SCOREBOARD.md` regenerated; `cargo fmt`, `cargo clippy -D warnings`, feature-isolation builds, and `cargo test --workspace --all-features` all green.