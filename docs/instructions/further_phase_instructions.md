# `maxima-rs` — Further Phase Instructions (Phase P5.5 Closure + Phase P6 WebUI & 100% Roadmap Completion)

**Target Model:** `gemini-3.5-flash-lite`  
**Workspace Root:** `E:\Rust\Max`  
**Goal:** Close the 2 items left incomplete during Phase P5 (`sym-core/src/solve/alg.rs` hardening + `PARITY_SCOREBOARD.md` regeneration), then execute **Phase P6** (expose missing engine ops & special functions in `maxima-web` + wire the Google Stitch UI-1, UI-2, UI-3 upgrades) and pass **Gate G6** for **100% roadmap completion**.

---

## 0. Forensic Audit of Completed Phase P5

A full file-by-file diff of the post-P5 repository against the pre-P5 baseline shows:

### Verified Correct (Do Not Touch)
| File | Status | Verified Behavior |
|---|---|---|
| `sym-core/src/transform/laplace.rs` | PASS | Arm 5 (`t^n` monomial) placed before Arm 6 (non-trivial affine `(a*t+b)^k` for `2..=4`, `!b.is_zero()`, `expanded != *f`). Stack overflow eliminated. |
| `sym-core/src/specfn/gamma.rs` | PASS | `pub fn gamma_f64(x: f64) -> Option<f64>` exposed cleanly. |
| `sym-core/src/specfn/mod.rs` | PASS | `SpecialFnKind::Gamma` wired into `eval_f64`. |
| `sym-core/src/limit/mod.rs` | PASS | Unused `num_traits::Signed` removed; `extract_neg_one_plus_imag_var` runs **before** `symbolic_limit`; `log(0-)` flips sign on odd valuation; `check_oscillatory` guards `Add`/`Sub` finite siblings. |
| `tests/integration/golden_parity.rs` | PASS | Zero diff — Gate G5 assertions were **not** weakened. |

### Incomplete Items Found in Phase P5 (Fixed First in Phase P5.5)
| # | File | Finding | Impact |
|---|---|---|---|
| **G1** | `sym-core/src/solve/alg.rs` | **Task R3 was skipped.** Only 2 clippy lints (`#[allow(clippy::needless_range_loop)]` and an `if let` collapse) were applied. The old `algsys` still has `v = 0` infinite self-recursion, no `MAX_ALGSYS_NODES` budget, a `ratsimp`-only residual filter that silently deletes radical (`sqrt`) and complex (`%i`) roots, `Poly::from_expr`-only `poly_coeffs_in`, and `None`-swallowing branches violating ADR-0012. | Phase P6 exposes `algsys` directly in the WebUI; without this hardening, user inputs in the browser can hang the server or silently drop valid solutions. |
| **G2** | `docs/audits/PARITY_SCOREBOARD.md` | **Not regenerated after Phase P5.** Still identical to the Phase P4 snapshot (`rtest_laplace.mac: 4/5`, old P4 timestamp). | Audit scoreboard is out of sync with live Gate G5 parity. |

---

## 1. Hard Rules for `gemini-3.5-flash-lite`

1. **Always run Cargo via VS Developer Command Prompt (Windows x64):**
   ```powershell
   & $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && <CMD>'
   ```
2. **Execute strictly in order, one micro-task at a time.** Do NOT skip a Checkpoint command. If a checkpoint fails, fix it before starting the next task.
3. **Copy FIND and REPLACE blocks verbatim.** Do not improvise alternative APIs, do not rename existing functions, and do not remove or rename any existing HTML element `id` attributes (`exprInput`, `inputFormat`, `fastMathToggle`, `fpprecInput`, `syntaxHintBar`, `latexDetectBanner`, `switchLatexBtn`, `previewBox`, `varsContainer`, `opGrid`, `paramsContainer`, `composeFn`, `composeWrapBtn`, `composeUndoBtn`, `composeClearBtn`, `computeBtn`, `notebookStream`, `clearNotebookBtn`, `resetSessionBtn`, `sessionBar`, `rulesModal`, `openRulesBtn`, `closeRulesBtn`, `rulesList`, `statusBadge`, `themeToggle`).
4. **Zero CSS drift:** After EVERY frontend task (P6.2, P6.3, P6.4), run:
   ```powershell
   python3 scripts/verify_css_classes.py
   ```
   It MUST report `Missing count: 0`. Every class referenced in `index.html` or `maxima-web/static/js/*.js` must exist in `maxima-web/static/vendor/app.css`.
5. **Offline-first & XSS hygiene:** Never add external CDN `<script>` or `<link>` tags. Always escape dynamic text with `escapeHtml(...)` or `.textContent`. Only pass trusted math strings through `window.katex.renderToString(..., { throwOnError: false })`.
6. **Zero test weakening & zero clippy warnings:** Never relax assertions in `tests/integration/`. Every Rust checkpoint must compile cleanly under `cargo clippy --workspace --all-targets -- -D warnings`.

---

## Phase P5.5 — Close Skipped Phase P5 Items

### Task P5.5-A — Harden `algsys` in `sym-core/src/solve/alg.rs`

**File:** `E:\Rust\Max\sym-core\src\solve\alg.rs`

### Step P5.5-A.1 — Simplify zero-discriminant double roots in `quadratic_expr_roots` (around line 193)

**FIND:**

```
    let neg_b = Expr::neg(b.clone());
    if let Expr::Const(dr) = &disc
        && *dr < BigRational::zero()

```

**REPLACE WITH:**

```
    let neg_b = Expr::neg(b.clone());
    if disc.is_zero() {
        let r = ratsimp(&Expr::div(neg_b, two_a.clone()))
            .unwrap_or_else(|_| Expr::div(Expr::neg(b.clone()), two_a));
        return vec![r];
    }
    if let Expr::Const(dr) = &disc
        && *dr < BigRational::zero()

```

### Step P5.5-A.2 — Replace lines `429–747` (everything from `fn clear_denom_num` to the end of `sym-core/src/solve/alg.rs`)

Delete everything from `fn clear_denom_num(expr: &Expr) -> Expr {` (line 429) through the closing brace of `pub fn algsys` (line 747), and **PASTE THIS EXACT COMPLETE IMPLEMENTATION**:

```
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

### Step P5.5-A.3 — Checkpoint P5.5-A (Must pass before Task P5.5-B)

Run:

```
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo check --no-default-features --features "solve,integrate" && cargo test -p sym-core solve'

```

Confirm exit code `0`.


### Task P5.5-B — Regenerate `docs/audits/PARITY_SCOREBOARD.md`

Run the scoreboard test with `UPDATE_SCOREBOARD=1`:

```powershell
$env:UPDATE_SCOREBOARD="1"; & $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --ignored --nocapture'; Remove-Item Env:UPDATE_SCOREBOARD
```

**Expected:** `docs/audits/PARITY_SCOREBOARD.md` updates cleanly with the Phase P5 results and the test passes.

---

## Phase P6.1 — Backend API & Service (`maxima-web`)

### Task P6.1-A — Add `notation_latex` and `short_code` to `Operation` in `maxima-web/src/api.rs`

**File:** `maxima-web/src/api.rs` (lines 229–240)

**FIND:**
```rust
/// List of available operations (returned by GET /api/operations).
#[derive(Debug, Clone, Serialize)]
pub struct Operation {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub needs_variables: bool,
    pub needs_env: bool,
    pub params: &'static [ParamSpec],
}
```

**REPLACE WITH:**
```rust
/// List of available operations (returned by GET /api/operations).
#[derive(Debug, Clone, Serialize)]
pub struct Operation {
    pub id: &'static str,
    pub name: &'static str,
    pub notation_latex: &'static str,
    pub short_code: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub needs_variables: bool,
    pub needs_env: bool,
    pub params: &'static [ParamSpec],
}
```

---

### Task P6.1-B — Add Parameter Specs & Update `OPERATIONS` in `maxima-web/src/service.rs`

#### Step P6.1-B.1 — Add `PARAM_SUM_PROD`, `PARAM_SUBST`, `PARAM_DIVIDE`

**File:** `maxima-web/src/service.rs` (right after `PARAM_ORTHOPOLY` at line 332, before `pub static OPERATIONS`)

**FIND:**
```rust
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: false,
        default: Some("x"),
        accepts: None,
    },
];

/// Declarative, authoritative specification of all available operations.
```

**REPLACE WITH:**
```rust
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: false,
        default: Some("x"),
        accepts: None,
    },
];

static PARAM_SUM_PROD: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("k"),
        accepts: None,
    },
    ParamSpec {
        name: "lower",
        param_type: "point",
        required: true,
        default: Some("1"),
        accepts: None,
    },
    ParamSpec {
        name: "upper",
        param_type: "point",
        required: true,
        default: Some("5"),
        accepts: None,
    },
];

static PARAM_SUBST: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "value",
        param_type: "point",
        required: true,
        default: Some("0"),
        accepts: None,
    },
];

static PARAM_DIVIDE: &[ParamSpec] = &[
    ParamSpec {
        name: "divisor",
        param_type: "point",
        required: true,
        default: Some("x - 1"),
        accepts: None,
    },
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: false,
        default: Some("x"),
        accepts: None,
    },
];

/// Declarative, authoritative specification of all available operations.
```

#### Step P6.1-B.2 — Replace `pub static OPERATIONS: &[Operation]` (lines 335–850)

Replace the entire `OPERATIONS` array with the updated catalog containing `notation_latex`, `short_code`, and the 5 newly exposed operations (`sum`, `product`, `subst`, `divide`, `algsys`):

**FIND:** lines 335–850 of `maxima-web/src/service.rs` (from `pub static OPERATIONS: &[Operation] = &[` through the closing `];` right before `/// Returns the declarative list of available operations.`).

**REPLACE WITH:**
```rust
pub static OPERATIONS: &[Operation] = &[
    // ── Algebra ──────────────────────────────────────────────────────────
    Operation {
        id: "simplify",
        name: "Simplify / Optimize",
        notation_latex: r"\equiv",
        short_code: "simp",
        category: "algebra",
        description: "E-graph equality saturation + cost-optimal extraction",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "expand",
        name: "Expand",
        notation_latex: r"(a+b)^n",
        short_code: "expand",
        category: "algebra",
        description: "Expand polynomial products and powers",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "factor",
        name: "Factor",
        notation_latex: r"\prod p_i",
        short_code: "factor",
        category: "algebra",
        description: "Factor polynomial into irreducible factors over rationals",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "ratsimp",
        name: "Rational Simplify",
        notation_latex: r"\frac{P}{Q}",
        short_code: "ratsimp",
        category: "algebra",
        description: "Canonical coprime quotient reduction via polynomial GCD",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "partfrac",
        name: "Partial Fractions",
        notation_latex: r"\sum \frac{A_i}{q_i}",
        short_code: "partfrac",
        category: "algebra",
        description: "Decompose rational function into partial fractions",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VAR,
    },
    Operation {
        id: "subst",
        name: "Substitute",
        notation_latex: r"f\big|_{x=a}",
        short_code: "subst",
        category: "algebra",
        description: "Substitute a symbolic expression for a variable",
        needs_variables: true,
        needs_env: false,
        params: PARAM_SUBST,
    },
    Operation {
        id: "divide",
        name: "Polynomial Divide",
        notation_latex: r"P \div Q",
        short_code: "divide",
        category: "algebra",
        description: "Compute polynomial quotient and remainder [q, r]",
        needs_variables: false,
        needs_env: false,
        params: PARAM_DIVIDE,
    },
    Operation {
        id: "sum",
        name: "Finite Sum",
        notation_latex: r"\sum_{k=a}^{b}",
        short_code: "sum",
        category: "algebra",
        description: "Evaluate finite symbolic or numeric summation",
        needs_variables: true,
        needs_env: false,
        params: PARAM_SUM_PROD,
    },
    Operation {
        id: "product",
        name: "Finite Product",
        notation_latex: r"\prod_{k=a}^{b}",
        short_code: "product",
        category: "algebra",
        description: "Evaluate finite symbolic or numeric product",
        needs_variables: true,
        needs_env: false,
        params: PARAM_SUM_PROD,
    },
    // ── Calculus ─────────────────────────────────────────────────────────
    Operation {
        id: "differentiate",
        name: "Differentiate",
        notation_latex: r"\frac{d}{dx}",
        short_code: "diff",
        category: "calculus",
        description: "Exact symbolic derivative d/dx with respect to variable",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VAR,
    },
    Operation {
        id: "integrate",
        name: "Indefinite Integral",
        notation_latex: r"\int f\,dx",
        short_code: "int",
        category: "calculus",
        description: "Symbolic antiderivative via Risch/Hermite/LRT algorithms",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VAR,
    },
    Operation {
        id: "defint",
        name: "Definite Integral",
        notation_latex: r"\int_a^b f",
        short_code: "defint",
        category: "calculus",
        description: "Definite integral with real pole scanning and improper limits",
        needs_variables: true,
        needs_env: false,
        params: PARAM_DEFINT,
    },
    Operation {
        id: "limit",
        name: "Limit",
        notation_latex: r"\lim_{x\to a}",
        short_code: "limit",
        category: "calculus",
        description: "Two-sided limit via Dominik Gruntz's MRV algorithm",
        needs_variables: true,
        needs_env: false,
        params: PARAM_LIMIT,
    },
    Operation {
        id: "taylor",
        name: "Taylor / Series",
        notation_latex: r"\sum c_n x^n",
        short_code: "taylor",
        category: "calculus",
        description: "Truncated Taylor/Laurent series asymptotic expansion",
        needs_variables: true,
        needs_env: false,
        params: PARAM_TAYLOR,
    },
    // ── Solvers ──────────────────────────────────────────────────────────
    Operation {
        id: "solve",
        name: "Solve Equation",
        notation_latex: r"f(x)=0",
        short_code: "solve",
        category: "solve",
        description: "Find exact closed-form roots of expr = 0",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VAR,
    },
    Operation {
        id: "algsys",
        name: "Algebraic System",
        notation_latex: r"\{f_i=0\}",
        short_code: "algsys",
        category: "solve",
        description: "Solve system of polynomial equations [eq1, eq2, ...]",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "ode2",
        name: "Solve ODE",
        notation_latex: r"y''+py'=q",
        short_code: "ode2",
        category: "solve",
        description: "Solve 1st-order and 2nd-order ordinary differential equations",
        needs_variables: true,
        needs_env: false,
        params: PARAM_ODE2,
    },
    // ── Matrix ───────────────────────────────────────────────────────────
    Operation {
        id: "determinant",
        name: "Determinant",
        notation_latex: r"\det(A)",
        short_code: "det",
        category: "matrix",
        description: "Matrix determinant via Bareiss fraction-free algorithm",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "invert",
        name: "Invert Matrix",
        notation_latex: r"A^{-1}",
        short_code: "inv",
        category: "matrix",
        description: "Matrix adjoint inverse",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "charpoly",
        name: "Characteristic Polynomial",
        notation_latex: r"\det(A-\lambda I)",
        short_code: "charp",
        category: "matrix",
        description: "Characteristic polynomial det(M - λI)",
        needs_variables: true,
        needs_env: false,
        params: PARAM_CHARPOLY,
    },
    Operation {
        id: "trace",
        name: "Matrix Trace",
        notation_latex: r"\operatorname{tr}(A)",
        short_code: "trace",
        category: "matrix",
        description: "Sum of diagonal elements",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "eigenvalues",
        name: "Eigenvalues",
        notation_latex: r"\lambda_i",
        short_code: "eig",
        category: "matrix",
        description: "Exact eigenvalues from characteristic polynomial roots",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "adjoint",
        name: "Adjoint Matrix",
        notation_latex: r"\operatorname{adj}(A)",
        short_code: "adj",
        category: "matrix",
        description: "Classical adjugate matrix via Bareiss-Jordan elimination",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "transpose",
        name: "Transpose Matrix",
        notation_latex: r"A^{\top}",
        short_code: "transp",
        category: "matrix",
        description: "Matrix transpose A^T",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    // ── Transforms & IVP/BVP ─────────────────────────────────────────────
    Operation {
        id: "laplace",
        name: "Laplace Transform",
        notation_latex: r"\mathcal{L}\{f\}",
        short_code: "laplace",
        category: "transform",
        description: "Forward Laplace transform L{f(t)}(s)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_LAPLACE,
    },
    Operation {
        id: "ilt",
        name: "Inverse Laplace Transform",
        notation_latex: r"\mathcal{L}^{-1}",
        short_code: "ilt",
        category: "transform",
        description: "Inverse Laplace transform L^-1{F(s)}(t)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_ILT,
    },
    Operation {
        id: "ic1",
        name: "1st-Order IVP (ic1)",
        notation_latex: r"y(x_0)=y_0",
        short_code: "ic1",
        category: "transform",
        description: "Solve 1st-order initial value problem y(x0) = y0",
        needs_variables: false,
        needs_env: false,
        params: PARAM_IC1,
    },
    Operation {
        id: "ic2",
        name: "2nd-Order IVP (ic2)",
        notation_latex: r"y'(x_0)=d_0",
        short_code: "ic2",
        category: "transform",
        description: "Solve 2nd-order initial value problem y(x0) = y0, y'(x0) = dy0",
        needs_variables: false,
        needs_env: false,
        params: PARAM_IC2,
    },
    Operation {
        id: "bc2",
        name: "2nd-Order BVP (bc2)",
        notation_latex: r"y(x_1)=y_1",
        short_code: "bc2",
        category: "transform",
        description: "Solve 2nd-order boundary value problem y(x0) = y0, y(x1) = y1",
        needs_variables: false,
        needs_env: false,
        params: PARAM_BC2,
    },
    // ── Assumptions & Precision ──────────────────────────────────────────
    Operation {
        id: "bfloat",
        name: "Arbitrary-Precision Float",
        notation_latex: r"\mathbb{R}_{p}",
        short_code: "bfloat",
        category: "calculus",
        description: "Evaluate expression to fpprec decimal digits",
        needs_variables: false,
        needs_env: false,
        params: PARAM_BFLOAT,
    },
    Operation {
        id: "orthopoly",
        name: "Orthogonal Polynomial",
        notation_latex: r"P_n(x)",
        short_code: "ortho",
        category: "algebra",
        description: "Generate Legendre, Chebyshev, Hermite, or Laguerre polynomial",
        needs_variables: false,
        needs_env: false,
        params: PARAM_ORTHOPOLY,
    },
    Operation {
        id: "assume",
        name: "Assume Relation",
        notation_latex: r"x > 0",
        short_code: "assume",
        category: "assume",
        description: "Validate and record an inequality relation (e.g. x > 0)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "is",
        name: "Evaluate Predicate (is)",
        notation_latex: r"P \stackrel{?}{=}\top",
        short_code: "is",
        category: "assume",
        description: "Decide inequality relation (true / false / unknown)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "csign",
        name: "Complex/Real Sign (csign)",
        notation_latex: r"\operatorname{sgn}(z)",
        short_code: "csign",
        category: "assume",
        description: "Deduce sign (pos, neg, zero, nonneg, nonpos, complex, unknown)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    // ── Complex ──────────────────────────────────────────────────────────
    Operation {
        id: "rectform",
        name: "Rectangular Form",
        notation_latex: r"u + iv",
        short_code: "rect",
        category: "complex",
        description: "Decompose into real and imaginary parts u + %i*v",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "polarform",
        name: "Polar Form",
        notation_latex: r"r e^{i\theta}",
        short_code: "polar",
        category: "complex",
        description: "Convert into polar form r * %e^(%i*theta)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "realpart",
        name: "Real Part",
        notation_latex: r"\operatorname{Re}(z)",
        short_code: "Re",
        category: "complex",
        description: "Extract real component Re(z)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "imagpart",
        name: "Imaginary Part",
        notation_latex: r"\operatorname{Im}(z)",
        short_code: "Im",
        category: "complex",
        description: "Extract imaginary component Im(z)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "conjugate",
        name: "Complex Conjugate",
        notation_latex: r"\bar{z}",
        short_code: "conj",
        category: "complex",
        description: "Complex conjugate u - %i*v",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "carg",
        name: "Complex Argument",
        notation_latex: r"\arg(z)",
        short_code: "carg",
        category: "complex",
        description: "Phase angle in (-pi, pi]",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "cabs",
        name: "Complex Absolute Value",
        notation_latex: r"|z|",
        short_code: "cabs",
        category: "complex",
        description: "Modulus sqrt(u^2 + v^2)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "residue",
        name: "Residue",
        notation_latex: r"\operatorname{Res}_{z_0}",
        short_code: "res",
        category: "complex",
        description: "Laurent series residue at pole z = z0",
        needs_variables: true,
        needs_env: false,
        params: PARAM_RESIDUE,
    },
    // ── Vector ───────────────────────────────────────────────────────────
    Operation {
        id: "gradient",
        name: "Gradient",
        notation_latex: r"\nabla f",
        short_code: "grad",
        category: "vector",
        description: "Vector of partial derivatives ∇f",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "jacobian",
        name: "Jacobian",
        notation_latex: r"J_f",
        short_code: "jac",
        category: "vector",
        description: "Jacobian matrix of partial derivatives",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "hessian",
        name: "Hessian",
        notation_latex: r"H_f",
        short_code: "hess",
        category: "vector",
        description: "Hessian matrix of second-order partial derivatives",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    // ── Codegen ──────────────────────────────────────────────────────────
    Operation {
        id: "cse",
        name: "Common Subexpressions (CSE)",
        notation_latex: r"\text{let } t_i",
        short_code: "cse",
        category: "codegen",
        description: "Factor repeated subcomputations into let-bindings",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "rust_code",
        name: "Generate Rust Scalar",
        notation_latex: r"\text{fn } f()",
        short_code: "rust",
        category: "codegen",
        description: "Zero-overhead optimized Rust scalar function (CSE + codegen)",
        needs_variables: true,
        needs_env: false,
        params: PARAM_CODEGEN,
    },
    Operation {
        id: "rust_gradient",
        name: "Generate Rust Gradient",
        notation_latex: r"\text{fn } \nabla f",
        short_code: "rust∇",
        category: "codegen",
        description: "Combined value and gradient function with joint CSE",
        needs_variables: true,
        needs_env: false,
        params: PARAM_CODEGEN,
    },
    // ── Reference ────────────────────────────────────────────────────────
    Operation {
        id: "evaluate",
        name: "Evaluate Numeric",
        notation_latex: r"f(x_0)",
        short_code: "eval",
        category: "reference",
        description: "Substitute variable values and compute a number",
        needs_variables: false,
        needs_env: true,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "provenance",
        name: "Maxima Rule Coverage",
        notation_latex: r"\S\,\text{lisp}",
        short_code: "rules",
        category: "reference",
        description: "1:1 Maxima LISP citations and per-file rule counts",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "parse_maxima",
        name: "Parse Maxima",
        notation_latex: r"\text{AST}_M",
        short_code: "parseM",
        category: "reference",
        description: "Parse a Maxima-syntax expression into the symbolic AST",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "parse_latex",
        name: "Parse LaTeX",
        notation_latex: r"\text{AST}_L",
        short_code: "parseL",
        category: "reference",
        description: "Parse a LaTeX math formula into the symbolic AST",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "trigexpand",
        name: "Trig Expand",
        notation_latex: r"\sin(a+b)",
        short_code: "trigexp",
        category: "algebra",
        description: "Expand trigonometric angle sums and multiples",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "trigreduce",
        name: "Trig Reduce",
        notation_latex: r"\sin a\cos b",
        short_code: "trigred",
        category: "algebra",
        description: "Reduce products and powers of sines and cosines",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "trigsimp",
        name: "Trig Simplify",
        notation_latex: r"\sin^2+\cos^2",
        short_code: "trigsimp",
        category: "algebra",
        description: "Simplify trigonometric expressions using Pythagorean identities",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "radcan",
        name: "Radcan",
        notation_latex: r"\sqrt[n]{x^m}",
        short_code: "radcan",
        category: "algebra",
        description: "Canonicalize radicals, logarithms, and exponentials",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "demoivre",
        name: "Demoivre",
        notation_latex: r"e^{ix}\to\cos",
        short_code: "demoiv",
        category: "complex",
        description: "Convert complex exponentials to trigonometric form",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "exponentialize",
        name: "Exponentialize",
        notation_latex: r"\cos\to e^{ix}",
        short_code: "expze",
        category: "complex",
        description: "Convert trigonometric and hyperbolic functions to exponentials",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "num",
        name: "Numerator",
        notation_latex: r"\operatorname{num}",
        short_code: "num",
        category: "algebra",
        description: "Extract numerator of a rational expression",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "denom",
        name: "Denominator",
        notation_latex: r"\operatorname{den}",
        short_code: "denom",
        category: "algebra",
        description: "Extract denominator of a rational expression",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "float",
        name: "Numeric Float",
        notation_latex: r"\approx f_{64}",
        short_code: "float",
        category: "algebra",
        description: "Evaluate constant expressions to IEEE-754 f64",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
];
```

---

### Task P6.1-C — Wire Direct Palette Execution for `sum`, `product`, `subst`, `divide`, and `algsys` in `maxima-web/src/service.rs`

#### Step P6.1-C.1 — Allow bracket vector `[eq1, eq2, ...]` parsing for `algsys`

**File:** `maxima-web/src/service.rs` (around line 915)

**FIND:**
```rust
    // For jacobian, allow vector `[f1, f2, ...]` inputs in Maxima format.
    let (mut expr, mut vector_exprs) = if req.operation == "jacobian"
        && req.input_format != "latex"
        && is_bracket_vector(&req.expression)
```

**REPLACE WITH:**
```rust
    // For jacobian and algsys, allow vector `[f1, f2, ...]` inputs in Maxima format.
    let (mut expr, mut vector_exprs) = if matches!(req.operation.as_str(), "jacobian" | "algsys")
        && req.input_format != "latex"
        && is_bracket_vector(&req.expression)
```

#### Step P6.1-C.2 — Upgrade `subst`/`divide`/`sum`/`product` arm and add `algsys` arm

**File:** `maxima-web/src/service.rs` (around line 2277)

**FIND:**
```rust
        "subst" | "divide" | "quotient" | "remainder" | "sum" | "product" => {
            let cmd = cas_cmd.as_ref().ok_or_else(|| {
                (
                    format!("{op_name} requires Maxima function call syntax"),
                    None,
                )
            })?;
            let res = maxima_rs::parser::maxima::execute_cas(cmd)
                .ok_or_else(|| (format!("{op_name} evaluation failed"), None))?;
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.outputs = vec![Output::new(op_name, res_str, res_latex)];
            resp.status = Status::Ok;
        }
        other => return Err((format!("unknown operation: {other}"), None)),
```

**REPLACE WITH:**
```rust
        "subst" | "divide" | "quotient" | "remainder" | "sum" | "product" => {
            let res = if let Some(cmd) = cas_cmd.as_ref() {
                maxima_rs::parser::maxima::execute_cas(cmd)
                    .ok_or_else(|| (format!("{op_name} evaluation failed"), None))?
            } else {
                match op_name {
                    "subst" => {
                        let var = param_var(req, "variable", &detected).map_err(|e| (e, None))?;
                        let val =
                            param_point(req, "value", Some("0")).map_err(|e| (e, None))?;
                        maxima_rs::maxima_ops::subst_expr(&val, &var, &expr)
                    }
                    "divide" => {
                        let divisor = param_point(req, "divisor", Some("x - 1"))
                            .map_err(|e| (e, None))?;
                        let var = get_str_param(req, "variable").map(|s| s.to_string());
                        let (quot, rem) =
                            maxima_rs::maxima_ops::poly_divide(&expr, &divisor, var.as_deref())
                                .map_err(|e| (format!("divide failed: {e}"), None))?;
                        Expr::matrix(vec![vec![quot, rem]])
                    }
                    "sum" | "product" => {
                        let var = param_var(req, "variable", &detected).map_err(|e| (e, None))?;
                        let lo = param_point(req, "lower", Some("1")).map_err(|e| (e, None))?;
                        let hi = param_point(req, "upper", Some("5")).map_err(|e| (e, None))?;
                        let is_product = op_name == "product";
                        maxima_rs::maxima_ops::eval_finite_aggregate(
                            &expr, &var, &lo, &hi, is_product,
                        )
                        .map_err(|e| (format!("{op_name} evaluation failed: {e}"), None))?
                    }
                    _ => {
                        return Err((
                            format!("{op_name} requires Maxima function call syntax"),
                            None,
                        ));
                    }
                }
            };
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.outputs = vec![Output::new(op_name, res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "algsys" => {
            let eqs: Vec<Expr> = vector_exprs.unwrap_or_else(|| vec![expr.clone()]);
            let vars = resolve_vars(req, &detected).map_err(|e| (e, None))?;
            let var_refs: Vec<&str> = vars.iter().map(String::as_str).collect();
            match maxima_rs::solve::algsys(&eqs, &var_refs) {
                Some(solutions) if !solutions.is_empty() => {
                    let sol_strings: Vec<String> = solutions
                        .iter()
                        .map(|sol| {
                            let pairs: Vec<String> = sol
                                .iter()
                                .map(|(v, val)| format!("{v} = {val}"))
                                .collect();
                            format!("[{}]", pairs.join(", "))
                        })
                        .collect();
                    let sol_latexes: Vec<String> = solutions
                        .iter()
                        .map(|sol| {
                            let pairs: Vec<String> = sol
                                .iter()
                                .map(|(v, val)| format!("{v} = {}", latex(val)))
                                .collect();
                            format!(r"\left[{}\right]", pairs.join(", "))
                        })
                        .collect();
                    let res_str = format!("[{}]", sol_strings.join(", "));
                    let res_latex = format!(r"\left[{}\right]", sol_latexes.join(r",\; "));
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.into());
                    resp.outputs = solutions
                        .iter()
                        .enumerate()
                        .map(|(i, _)| {
                            Output::new(
                                format!("solution {}", i + 1),
                                sol_strings[i].clone(),
                                sol_latexes[i].clone(),
                            )
                        })
                        .collect();
                    resp.status = Status::Ok;
                }
                Some(_) => {
                    resp.result = "[]".into();
                    resp.result_latex = r"\emptyset".into();
                    resp.outputs = vec![Output::new("algsys", "[]", r"\emptyset")];
                    resp.status = Status::NoSolution;
                }
                None => {
                    resp.result = "algsys(...)".into();
                    resp.result_latex = r"\text{algsys (unevaluated)}".into();
                    resp.warnings
                        .push("System could not be solved in closed form within budget".into());
                    resp.status = Status::Unevaluated;
                }
            }
        }
        other => return Err((format!("unknown operation: {other}"), None)),
```

---

### Task P6.1-D — Expand `functions_catalog()` in `maxima-web/src/service.rs`

**File:** `maxima-web/src/service.rs` (lines 3860–3869)

**FIND:**
```rust
    functions.push(FunctionCatalogEntry {
        name: "taylor".to_string(),
        arity: 2,
        kind: "cas",
        maxima_template: "taylor({}, x, 0, 6)".to_string(),
        latex_template: "taylor({}, x, 0, 6)".to_string(),
    });

    FunctionCatalog { functions }
}
```

**REPLACE WITH:**
```rust
    functions.push(FunctionCatalogEntry {
        name: "taylor".to_string(),
        arity: 2,
        kind: "cas",
        maxima_template: "taylor({}, x, 0, 6)".to_string(),
        latex_template: "taylor({}, x, 0, 6)".to_string(),
    });

    // Special functions & distributions (Phase P6)
    for (name, latex_tpl) in [
        ("erf", r"\operatorname{erf}({})"),
        ("erfc", r"\operatorname{erfc}({})"),
        ("airy_ai", r"\operatorname{Ai}({})"),
        ("airy_bi", r"\operatorname{Bi}({})"),
        ("delta", r"\delta({})"),
        ("unit_step", r"\theta({})"),
    ] {
        functions.push(FunctionCatalogEntry {
            name: name.to_string(),
            arity: 1,
            kind: "unary",
            maxima_template: format!("{name}({{}})"),
            latex_template: latex_tpl.to_string(),
        });
    }
    for (name, maxima_tpl, latex_tpl) in [
        ("gamma_incomplete", "gamma_incomplete({}, x)", r"\Gamma({}, x)"),
        ("binomial", "binomial({}, k)", r"\binom{}{k}"),
        ("bessel_j", "bessel_j(0, {})", r"J_0({})"),
        ("bessel_y", "bessel_y(0, {})", r"Y_0({})"),
        ("bessel_i", "bessel_i(0, {})", r"I_0({})"),
        ("bessel_k", "bessel_k(0, {})", r"K_0({})"),
        ("psi", "psi[0]({})", r"\psi^{(0)}({})"),
    ] {
        functions.push(FunctionCatalogEntry {
            name: name.to_string(),
            arity: 2,
            kind: "unary",
            maxima_template: maxima_tpl.to_string(),
            latex_template: latex_tpl.to_string(),
        });
    }

    FunctionCatalog { functions }
}
```

---

### Task P6.1-E — Add Phase P6 Contract Tests in `tests/integration/webui_e2e.rs`

**File:** `tests/integration/webui_e2e.rs` (lines 41–70)

**FIND:**
```rust
#[test]
fn functions_catalog_contract() {
    let cat = functions_catalog();
    assert!(!cat.functions.is_empty());
    assert!(cat.functions.iter().any(|f| f.name == "sin"));
    assert!(cat.functions.iter().any(|f| f.name == "+"));
    assert!(cat.functions.iter().any(|f| f.name == "expand"));
    assert!(cat.functions.iter().any(|f| f.name == "ode2"));
}

#[test]
fn operations_catalog_contract() {
    let ops = operations_catalog();
    assert!(ops.len() >= 18);
    for op in &ops {
        assert!(!op.id.is_empty());
        assert!(!op.name.is_empty());
        assert!(!op.category.is_empty());
        assert!(!op.description.is_empty());
    }
    assert!(
        ops.iter()
            .any(|o| o.id == "expand" && o.category == "algebra")
    );
    assert!(
        ops.iter()
            .any(|o| o.id == "integrate" && o.category == "calculus")
    );
    assert!(ops.iter().any(|o| o.id == "solve" && o.category == "solve"));
}
```

**REPLACE WITH:**
```rust
#[test]
fn functions_catalog_contract() {
    let cat = functions_catalog();
    assert!(!cat.functions.is_empty());
    for expected in [
        "sin",
        "+",
        "expand",
        "ode2",
        "gamma_incomplete",
        "binomial",
        "erf",
        "erfc",
        "bessel_j",
        "bessel_y",
        "bessel_i",
        "bessel_k",
        "airy_ai",
        "airy_bi",
        "psi",
        "delta",
        "unit_step",
    ] {
        assert!(
            cat.functions.iter().any(|f| f.name == expected),
            "missing function template: {expected}"
        );
    }
}

#[test]
fn operations_catalog_contract() {
    let ops = operations_catalog();
    assert!(ops.len() >= 52);
    for op in &ops {
        assert!(!op.id.is_empty());
        assert!(!op.name.is_empty());
        assert!(!op.notation_latex.is_empty(), "empty notation_latex for {}", op.id);
        assert!(!op.short_code.is_empty(), "empty short_code for {}", op.id);
        assert!(!op.category.is_empty());
        assert!(!op.description.is_empty());
    }
    for (id, cat) in [
        ("expand", "algebra"),
        ("sum", "algebra"),
        ("product", "algebra"),
        ("subst", "algebra"),
        ("divide", "algebra"),
        ("integrate", "calculus"),
        ("solve", "solve"),
        ("algsys", "solve"),
    ] {
        assert!(
            ops.iter().any(|o| o.id == id && o.category == cat),
            "missing operation {id} in category {cat}"
        );
    }
}

#[test]
fn compute_phase_p6_operations() {
    let sum_resp = compute(&req_with_params(
        "k",
        "sum",
        &[
            ("variable", "k".into()),
            ("lower", "1".into()),
            ("upper", "4".into()),
        ],
    ));
    assert!(sum_resp.success, "sum failed: {:?}", sum_resp.error);
    assert_eq!(sum_resp.result, "10");

    let prod_resp = compute(&req_with_params(
        "k",
        "product",
        &[
            ("variable", "k".into()),
            ("lower", "1".into()),
            ("upper", "4".into()),
        ],
    ));
    assert!(prod_resp.success, "product failed: {:?}", prod_resp.error);
    assert_eq!(prod_resp.result, "24");

    let subst_resp = compute(&req_with_params(
        "x^2 + 1",
        "subst",
        &[("variable", "x".into()), ("value", "3".into())],
    ));
    assert!(subst_resp.success, "subst failed: {:?}", subst_resp.error);
    assert_eq!(subst_resp.result, "10");

    let div_resp = compute(&req_with_params(
        "x^2 - 1",
        "divide",
        &[("divisor", "x - 1".into()), ("variable", "x".into())],
    ));
    assert!(div_resp.success, "divide failed: {:?}", div_resp.error);
    assert!(div_resp.result.contains("x + 1"));

    let alg_resp = compute(&req("[x + y - 3, x - y - 1]", "algsys", &["x", "y"]));
    assert!(alg_resp.success, "algsys failed: {:?}", alg_resp.error);
    assert_eq!(alg_resp.status, Status::Ok);
    assert!(alg_resp.result.contains("x = 2") && alg_resp.result.contains("y = 1"));
}
```

### Checkpoint P6.1 (Must pass before Phase P6.2)

```powershell
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo test --test webui_e2e && cargo test -p maxima-web'
```

---

## Phase P6.2 — UI-1: Math-Notation Operation Tiles & Pure Math Category Rail

### Task P6.2-A — Update `CATEGORY_META` and `renderOperations` in `maxima-web/static/js/palette.js`

**File:** `maxima-web/static/js/palette.js` (lines 121–132)

**FIND:**
```js
const CATEGORY_META = {
  algebra: { name: 'Algebra', icon: '📐' },
  calculus: { name: 'Calculus', icon: '∫' },
  solve: { name: 'Solvers & ODEs', icon: '⚡' },
  matrix: { name: 'Matrix & Linear Algebra', icon: '▦' },
  transform: { name: 'Transforms & BVPs', icon: 'ℒ' },
  assume: { name: 'Assumptions & Signs', icon: '⚖' },
  complex: { name: 'Complex & Residues', icon: 'ℂ' },
  vector: { name: 'Vector & Multivariable', icon: '∇' },
  codegen: { name: 'Code Generation', icon: '⚙️' },
  reference: { name: 'Reference & Inspection', icon: '📖' }
};
```

**REPLACE WITH:**
```js
const CATEGORY_META = {
  algebra: { name: 'Algebra', icon: '∑' },
  calculus: { name: 'Calculus', icon: '∫' },
  solve: { name: 'Solvers & ODEs', icon: '=' },
  matrix: { name: 'Matrix & Linear Algebra', icon: '[A]' },
  transform: { name: 'Transforms & BVPs', icon: 'ℒ' },
  assume: { name: 'Assumptions & Signs', icon: '≷' },
  complex: { name: 'Complex & Residues', icon: 'ℂ' },
  vector: { name: 'Vector & Multivariable', icon: '∇' },
  codegen: { name: 'Code Generation', icon: 'rs' },
  reference: { name: 'Reference & Inspection', icon: '§' }
};
```

**File:** `maxima-web/static/js/palette.js` (lines 207–220)

**FIND:**
```js
    ops.forEach(op => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = `op-btn ${op.id === activeOp ? 'active' : ''}`;
      btn.dataset.op = op.id;
      btn.textContent = op.name || op.label || op.id;
      btn.title = op.description || '';
      btn.addEventListener('click', (e) => {
        e.preventDefault();
        if (onSelectOp) onSelectOp(op.id);
      });
      gridDiv.appendChild(btn);
    });
```

**REPLACE WITH:**
```js
    ops.forEach(op => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = `op-btn math-btn ${op.id === activeOp ? 'active' : ''}`;
      btn.dataset.op = op.id;
      const fullLabel = op.name || op.label || op.id;
      const tip = op.description ? `${fullLabel} — ${op.description}` : fullLabel;
      btn.title = tip;
      btn.setAttribute('aria-label', tip);

      const notationSpan = document.createElement('span');
      notationSpan.className = 'math-notation';
      if (op.notation_latex && window.katex) {
        try {
          notationSpan.innerHTML = window.katex.renderToString(op.notation_latex, {
            displayMode: false,
            throwOnError: false
          });
        } catch (_) {
          notationSpan.textContent = fullLabel;
        }
      } else {
        notationSpan.textContent = fullLabel;
      }

      const subSpan = document.createElement('span');
      subSpan.className = 'math-sub';
      subSpan.textContent = op.short_code || op.id;

      btn.appendChild(notationSpan);
      btn.appendChild(subSpan);

      btn.addEventListener('click', (e) => {
        e.preventDefault();
        if (onSelectOp) onSelectOp(op.id);
      });
      gridDiv.appendChild(btn);
    });
```

### Task P6.2-B — Append UI-1 Styles to `maxima-web/static/vendor/app.css`

Append the following CSS block at the very end of `maxima-web/static/vendor/app.css`:

```css
/* ── Phase P6 UI-1: Math-Notation Operation Tiles ────────────────────── */
.math-btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.2rem;
  min-height: 52px;
  padding: 0.375rem 0.5rem;
  text-align: center;
}

.math-notation {
  font-size: 0.875rem;
  line-height: 1.15;
  color: inherit;
  pointer-events: none;
}

.math-sub {
  font-size: 0.625rem;
  font-weight: 600;
  letter-spacing: 0.03em;
  text-transform: lowercase;
  opacity: 0.78;
  pointer-events: none;
}
```

### Checkpoint P6.2 (Must pass before Phase P6.3)

```powershell
python3 scripts/verify_css_classes.py
```

**Expected:** `Missing count: 0`.

---

## Phase P6.3 — UI-2: Coupled Composer, 15-Key Symbol Keypad, Matrix Builder & Top-Bar Pills

### Task P6.3-A — Update `maxima-web/static/index.html`

#### Step P6.3-A.1 — Promote `Fast-Math` and `fpprec` to compact top-bar status pills

**File:** `maxima-web/static/index.html` (lines 26–35)

**FIND:**
```html
    <div style="display:flex; align-items:center; gap:0.5rem;">
      <button id="openRulesBtn" type="button" class="btn btn-secondary btn-sm" title="Inspect 1:1 Maxima LISP rewrite rules and citations">
        Rules Catalog
      </button>
      <button id="themeToggle" type="button" class="btn btn-icon" aria-label="Toggle dark mode" title="Toggle dark mode">
        <svg width="18" height="18" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20.354 15.354A9 9 0 018.646 3.646 9.003 9.003 0 0012 21a9.003 9.003 0 008.354-5.646z"></path></svg>
      </button>
      <span id="statusBadge" class="badge badge-ok" aria-live="polite">Server Online</span>
    </div>
```

**REPLACE WITH:**
```html
    <div style="display:flex; align-items:center; gap:0.5rem; flex-wrap:wrap;">
      <label class="header-pill" for="fastMathToggle" title="Relax strict complex branch-cut guards for faster algebraic simplification">
        <input type="checkbox" id="fastMathToggle" style="width:auto; margin:0;" />
        <span>Fast-Math</span>
      </label>
      <label class="header-pill" for="fpprecInput" title="Arbitrary-precision bfloat digits (1–1000)">
        <span>fpprec</span>
        <input id="fpprecInput" class="header-pill-input" type="number" min="1" max="1000" value="32" />
      </label>
      <button id="openRulesBtn" type="button" class="btn btn-secondary btn-sm" title="Inspect 1:1 Maxima LISP rewrite rules and citations">
        Rules Catalog
      </button>
      <button id="themeToggle" type="button" class="btn btn-icon" aria-label="Toggle dark mode" title="Toggle dark mode">
        <svg width="18" height="18" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20.354 15.354A9 9 0 018.646 3.646 9.003 9.003 0 0012 21a9.003 9.003 0 008.354-5.646z"></path></svg>
      </button>
      <span id="statusBadge" class="badge badge-ok" aria-live="polite">Server Online</span>
    </div>
```

#### Step P6.3-A.2 — Couple `exprInput` + `previewBox` side-by-side, add 15-key `#mathKeypad`, and add `#matrixBuilder`

**File:** `maxima-web/static/index.html` (lines 42–143)

**FIND:**
```html
        <!-- Expression Input Area -->
        <div>
          <div class="section-title">
            <label for="exprInput">Expression Input</label>
            <div style="display:flex; align-items:center; gap:0.375rem;">
              <label for="inputFormat" class="sr-only">Input syntax format</label>
              <select id="inputFormat" style="width:auto; font-size:0.75rem; padding:0.25rem 0.5rem;">
                <option value="maxima">Maxima</option>
                <option value="latex">LaTeX</option>
              </select>
            </div>
          </div>
          <textarea id="exprInput" class="mono" rows="3" spellcheck="false" placeholder="e.g. sin(x)^2 + cos(x)^2 or a: x^2 + 1"></textarea>
          <div id="syntaxHintBar" class="syntax-hint-bar" aria-live="polite">
            Maxima syntax: use <code>*</code> for multiply (<code>2*x</code>), <code>^</code> for powers (<code>x^2</code>), <code>%pi</code>, <code>%e</code>, <code>%i</code>, <code>%</code> for last result.
          </div>
          <div id="latexDetectBanner" class="latex-banner" style="display:none;" role="status">
            <span>Looks like LaTeX math syntax.</span>
            <button id="switchLatexBtn" type="button" class="btn btn-primary btn-sm">Switch to LaTeX mode</button>
          </div>
        </div>

        <!-- Quick Examples -->
        <div>
          <div class="section-title">Quick Examples</div>
          <div style="display:flex; gap:0.375rem; overflow-x:auto; padding-bottom:0.25rem;">
            <button type="button" class="chip exampleChip" data-expr="sin(x)^2 + cos(x)^2" data-op="simplify">sin(x)² + cos(x)²</button>
            <button type="button" class="chip exampleChip" data-expr="sin(x) * cos(x)" data-op="differentiate" data-params='{"variable":"x"}'>d/dx(sin(x)·cos(x))</button>
            <button type="button" class="chip exampleChip" data-expr="x^3 * y^2" data-op="differentiate" data-params='{"variables":"x, y"}'>d/d[x,y](x³·y²)</button>
            <button type="button" class="chip exampleChip" data-expr="(x + 1)^4" data-op="expand">expand((x+1)⁴)</button>
            <button type="button" class="chip exampleChip" data-expr="x^3 - 6*x^2 + 11*x - 6" data-op="factor">factor(cubic)</button>
            <button type="button" class="chip exampleChip" data-expr="1/(x^2 - 1)" data-op="partfrac" data-params='{"variable":"x"}'>partfrac</button>
            <button type="button" class="chip exampleChip" data-expr="x * exp(x)" data-op="integrate" data-params='{"variable":"x"}'>∫ x·eˣ dx</button>
            <button type="button" class="chip exampleChip" data-expr="1/x^2" data-op="defint" data-params='{"variable":"x","lower":"1","upper":"2"}'>defint(1/x², 1, 2)</button>
            <button type="button" class="chip exampleChip" data-expr="sin(x)/x" data-op="limit" data-params='{"variable":"x","point":"0"}'>lim sin(x)/x</button>
            <button type="button" class="chip exampleChip" data-expr="exp(x)" data-op="taylor" data-params='{"variable":"x","center":"0","order":"5"}'>taylor(eˣ, 0, 5)</button>
            <button type="button" class="chip exampleChip" data-expr="x^2 - 5*x + 6" data-op="solve" data-params='{"variable":"x"}'>solve(x²-5x+6=0)</button>
            <button type="button" class="chip exampleChip" data-expr="(1 - x)^2 + 100*(y - x^2)^2" data-op="rust_gradient">Rosenbrock</button>
          </div>
        </div>

        <!-- Dynamic Operation Parameters (Variable, Limits, etc.) -->
        <div id="paramsSection" style="display:none;">
          <div class="section-title">
            <span>Operation Parameters</span>
            <span id="activeOpBadge" class="badge bg-subtle text-muted border border-app"></span>
          </div>
          <div id="paramsContainer"></div>
        </div>

        <!-- Live Typeset Preview Box -->
        <div>
          <div class="section-title">
            <span>Live Preview</span>
            <div id="varsContainer" style="display:flex; gap:0.25rem; flex-wrap:wrap;"></div>
          </div>
          <div id="previewBox" aria-live="polite" class="p-3 bg-subtle border border-app rounded-lg min-h-52 flex items-center justify-center text-center overflow-x-auto">
            <span class="text-dim text-xs">Enter expression to see live typeset preview...</span>
          </div>
        </div>

        <!-- Recursive Function Composer -->
        <div>
          <div class="section-title">
            <label for="composeFn">Recursive Function Composer</label>
          </div>
          <div style="display:flex; gap:0.375rem; align-items:center;">
            <select id="composeFn" style="flex:1; font-size:0.8125rem;"></select>
            <button id="composeWrapBtn" type="button" class="btn btn-secondary btn-sm" title="Wrap selection or expression with chosen function">Wrap</button>
            <button id="composeUndoBtn" type="button" class="btn btn-secondary btn-sm" title="Undo wrap">Undo</button>
            <button id="composeClearBtn" type="button" class="btn btn-secondary btn-sm" title="Clear expression">Clear</button>
          </div>
        </div>

        <!-- Operations Category Dropdown Accordion -->
        <div>
          <div class="section-title">
            <span>Operations Catalog</span>
            <span style="font-size:0.6875rem; color:var(--text-dim); text-transform:none;">10 Categories</span>
          </div>
          <div id="opGrid" class="op-accordion"></div>
        </div>

        <!-- Collapsible Advanced Settings Drawer -->
        <details id="advancedSettings" class="advanced-drawer">
          <summary>Advanced Engine Settings</summary>
          <div class="advanced-drawer-body">
            <label for="fastMathToggle" class="advanced-row" title="Allows algebraic rules like (x^a)^b = x^(a*b) and ln(exp(x)) = x without branch-cut guards">
              <input type="checkbox" id="fastMathToggle" style="width:auto;" />
              <span>
                <strong>Fast-Math</strong> — Relax strict complex branch-cut checks for faster simplification
              </span>
            </label>
            <div class="advanced-row">
              <label for="fpprecInput" title="Decimal precision digits used by arbitrary-precision bfloat evaluation (1–1000)">
                <strong>bfloat precision (fpprec)</strong>
              </label>
              <input id="fpprecInput" type="number" min="1" max="1000" value="32" style="width:90px; padding:0.25rem 0.5rem; font-size:0.75rem;" />
            </div>
          </div>
        </details>
```

**REPLACE WITH:**
```html
        <!-- Coupled Side-by-Side Expression Input & Live Preview -->
        <div class="composer-split">
          <div class="composer-input-col">
            <div class="section-title">
              <label for="exprInput">Expression Input</label>
              <div style="display:flex; align-items:center; gap:0.375rem;">
                <label for="inputFormat" class="sr-only">Input syntax format</label>
                <select id="inputFormat" style="width:auto; font-size:0.75rem; padding:0.25rem 0.5rem;">
                  <option value="maxima">Maxima</option>
                  <option value="latex">LaTeX</option>
                </select>
              </div>
            </div>
            <textarea id="exprInput" class="mono" rows="3" spellcheck="false" placeholder="e.g. sin(x)^2 + cos(x)^2 or a: x^2 + 1"></textarea>
          </div>
          <div class="composer-preview-col">
            <div class="section-title">
              <span>Live Preview</span>
              <div id="varsContainer" style="display:flex; gap:0.25rem; flex-wrap:wrap;"></div>
            </div>
            <div id="previewBox" aria-live="polite" class="p-3 bg-subtle border border-app rounded-lg min-h-52 flex items-center justify-center text-center overflow-x-auto">
              <span class="text-dim text-xs">Enter expression to see live typeset preview...</span>
            </div>
          </div>
        </div>

        <div id="syntaxHintBar" class="syntax-hint-bar" aria-live="polite">
          Maxima syntax: use <code>*</code> for multiply (<code>2*x</code>), <code>^</code> for powers (<code>x^2</code>), <code>%pi</code>, <code>%e</code>, <code>%i</code>, <code>%</code> for last result.
        </div>
        <div id="latexDetectBanner" class="latex-banner" style="display:none;" role="status">
          <span>Looks like LaTeX math syntax.</span>
          <button id="switchLatexBtn" type="button" class="btn btn-primary btn-sm">Switch to LaTeX mode</button>
        </div>

        <!-- 15-Key Tactile Mathematical Symbol Keypad -->
        <div id="mathKeypad" class="math-keypad" role="group" aria-label="Mathematical symbol keypad">
          <button type="button" class="keypad-btn" data-maxima="^" data-latex="^{}" title="Power">x&#x207F;</button>
          <button type="button" class="keypad-btn" data-maxima="sqrt()" data-latex="\sqrt{}" title="Square root">&radic;&#x25A1;</button>
          <button type="button" class="keypad-btn" data-maxima="()/()" data-latex="\frac{}{}" title="Fraction">a/b</button>
          <button type="button" class="keypad-btn" data-maxima="exp()" data-latex="e^{}" title="Exponential">e&#x02E3;</button>
          <button type="button" class="keypad-btn" data-maxima="ln()" data-latex="\ln()" title="Natural log">ln</button>
          <button type="button" class="keypad-btn" data-maxima="sin()" data-latex="\sin()" title="Sine">sin</button>
          <button type="button" class="keypad-btn" data-maxima="cos()" data-latex="\cos()" title="Cosine">cos</button>
          <button type="button" class="keypad-btn" data-maxima="tan()" data-latex="\tan()" title="Tangent">tan</button>
          <button type="button" class="keypad-btn" data-maxima="!" data-latex="!" title="Factorial">n!</button>
          <button type="button" class="keypad-btn" data-maxima="abs()" data-latex="|{}|" title="Absolute value / modulus">|z|</button>
          <button type="button" class="keypad-btn" data-maxima="%pi" data-latex="\pi" title="Pi">&pi;</button>
          <button type="button" class="keypad-btn" data-maxima="%e" data-latex="e" title="Euler's number">e</button>
          <button type="button" class="keypad-btn" data-maxima="%i" data-latex="i" title="Imaginary unit">i</button>
          <button type="button" class="keypad-btn" data-maxima="inf" data-latex="\infty" title="Positive infinity">&infin;</button>
          <button type="button" class="keypad-btn" data-maxima="minf" data-latex="-\infty" title="Negative infinity">&minus;&infin;</button>
        </div>

        <!-- Inline Visual Matrix Builder (shown when Matrix category is active) -->
        <div id="matrixBuilder" class="matrix-builder" style="display:none;">
          <div class="matrix-builder-header">
            <span class="text-xs font-bold text-muted">Visual Matrix Builder</span>
            <div class="matrix-dim-group">
              <button type="button" class="btn btn-sm btn-secondary matrix-dim-btn active" data-dim="2">2&times;2</button>
              <button type="button" class="btn btn-sm btn-secondary matrix-dim-btn" data-dim="3">3&times;3</button>
              <button type="button" id="matrixInsertBtn" class="btn btn-sm btn-primary">Insert Matrix</button>
            </div>
          </div>
          <div id="matrixGrid" class="matrix-grid"></div>
        </div>

        <!-- Quick Examples -->
        <div>
          <div class="section-title">Quick Examples</div>
          <div style="display:flex; gap:0.375rem; overflow-x:auto; padding-bottom:0.25rem;">
            <button type="button" class="chip exampleChip" data-expr="sin(x)^2 + cos(x)^2" data-op="simplify">sin(x)² + cos(x)²</button>
            <button type="button" class="chip exampleChip" data-expr="sin(x) * cos(x)" data-op="differentiate" data-params='{"variable":"x"}'>d/dx(sin(x)·cos(x))</button>
            <button type="button" class="chip exampleChip" data-expr="x^3 * y^2" data-op="differentiate" data-params='{"variables":"x, y"}'>d/d[x,y](x³·y²)</button>
            <button type="button" class="chip exampleChip" data-expr="(x + 1)^4" data-op="expand">expand((x+1)⁴)</button>
            <button type="button" class="chip exampleChip" data-expr="x^3 - 6*x^2 + 11*x - 6" data-op="factor">factor(cubic)</button>
            <button type="button" class="chip exampleChip" data-expr="1/(x^2 - 1)" data-op="partfrac" data-params='{"variable":"x"}'>partfrac</button>
            <button type="button" class="chip exampleChip" data-expr="x * exp(x)" data-op="integrate" data-params='{"variable":"x"}'>∫ x·eˣ dx</button>
            <button type="button" class="chip exampleChip" data-expr="1/x^2" data-op="defint" data-params='{"variable":"x","lower":"1","upper":"2"}'>defint(1/x², 1, 2)</button>
            <button type="button" class="chip exampleChip" data-expr="sin(x)/x" data-op="limit" data-params='{"variable":"x","point":"0"}'>lim sin(x)/x</button>
            <button type="button" class="chip exampleChip" data-expr="exp(x)" data-op="taylor" data-params='{"variable":"x","center":"0","order":"5"}'>taylor(eˣ, 0, 5)</button>
            <button type="button" class="chip exampleChip" data-expr="x^2 - 5*x + 6" data-op="solve" data-params='{"variable":"x"}'>solve(x²-5x+6=0)</button>
            <button type="button" class="chip exampleChip" data-expr="[x + y - 3, x - y - 1]" data-op="algsys" data-params='{"variables":"x, y"}'>algsys(2×2)</button>
            <button type="button" class="chip exampleChip" data-expr="(1 - x)^2 + 100*(y - x^2)^2" data-op="rust_gradient">Rosenbrock</button>
          </div>
        </div>

        <!-- Dynamic Operation Parameters (Variable, Limits, etc.) -->
        <div id="paramsSection" style="display:none;">
          <div class="section-title">
            <span>Operation Parameters</span>
            <span id="activeOpBadge" class="badge bg-subtle text-muted border border-app"></span>
          </div>
          <div id="paramsContainer"></div>
        </div>

        <!-- Recursive Function Composer -->
        <div>
          <div class="section-title">
            <label for="composeFn">Special Functions &amp; Wrapper</label>
          </div>
          <div style="display:flex; gap:0.375rem; align-items:center;">
            <select id="composeFn" style="flex:1; font-size:0.8125rem;"></select>
            <button id="composeWrapBtn" type="button" class="btn btn-secondary btn-sm" title="Wrap selection or expression with chosen function">Wrap</button>
            <button id="composeUndoBtn" type="button" class="btn btn-secondary btn-sm" title="Undo wrap">Undo</button>
            <button id="composeClearBtn" type="button" class="btn btn-secondary btn-sm" title="Clear expression">Clear</button>
          </div>
        </div>

        <!-- Operations Category Dropdown Accordion -->
        <div>
          <div class="section-title">
            <span>Operations Catalog</span>
            <span style="font-size:0.6875rem; color:var(--text-dim); text-transform:none;">10 Categories</span>
          </div>
          <div id="opGrid" class="op-accordion"></div>
        </div>
```

### Task P6.3-B — Wire Keypad & Matrix Builder in `maxima-web/static/js/palette.js`

**File:** `maxima-web/static/js/palette.js` (lines 72–76)

**FIND:**
```js
      renderParams(paramsContainer, activeOp, onParamsChanged, customParams);
      if (onOpChanged) onOpChanged(activeOp);
    }
  };
```

**REPLACE WITH:**
```js
      renderParams(paramsContainer, activeOp, onParamsChanged, customParams);
      syncMatrixBuilderVisibility(activeOp);
      if (onOpChanged) onOpChanged(activeOp);
    }
  };
```

**File:** `maxima-web/static/js/palette.js` (lines 115–120)

**FIND:**
```js
    });
  }

  return paletteApi;
}
```

**REPLACE WITH:**
```js
    });
  }

  initMathKeypad(inputEl, formatEl);
  initMatrixBuilder(inputEl, formatEl);

  return paletteApi;
}

function syncMatrixBuilderVisibility(opId) {
  const builder = document.getElementById('matrixBuilder');
  if (!builder) return;
  const op = operationsCatalog.find(o => o.id === opId);
  builder.style.display = (op && op.category === 'matrix') ? 'flex' : 'none';
}

function initMathKeypad(inputEl, formatEl) {
  const keypad = document.getElementById('mathKeypad');
  if (!keypad || !inputEl) return;
  keypad.querySelectorAll('.keypad-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      const isLatex = formatEl && formatEl.value === 'latex';
      const snippet = isLatex ? (btn.dataset.latex || '') : (btn.dataset.maxima || '');
      if (!snippet) return;
      undoStack.push(inputEl.value);
      const start = inputEl.selectionStart ?? inputEl.value.length;
      const end = inputEl.selectionEnd ?? inputEl.value.length;
      const selected = inputEl.value.substring(start, end);
      let insertText = snippet;
      let cursorOffset = snippet.length;
      if (selected && snippet.includes('{}')) {
        insertText = snippet.replace('{}', selected);
        cursorOffset = insertText.length;
      } else if (selected && snippet.endsWith('()')) {
        insertText = snippet.slice(0, -1) + selected + ')';
        cursorOffset = insertText.length;
      } else if (snippet.endsWith('()')) {
        cursorOffset = snippet.length - 1;
      } else if (snippet.endsWith('{}')) {
        cursorOffset = snippet.length - 1;
      }
      inputEl.value = inputEl.value.substring(0, start) + insertText + inputEl.value.substring(end);
      inputEl.focus();
      inputEl.setSelectionRange(start + cursorOffset, start + cursorOffset);
      inputEl.dispatchEvent(new Event('input'));
    });
  });
}

function initMatrixBuilder(inputEl, formatEl) {
  const builder = document.getElementById('matrixBuilder');
  const grid = document.getElementById('matrixGrid');
  const insertBtn = document.getElementById('matrixInsertBtn');
  if (!builder || !grid || !insertBtn || !inputEl) return;

  let dim = 2;
  const renderGrid = () => {
    grid.innerHTML = '';
    grid.style.gridTemplateColumns = `repeat(${dim}, 1fr)`;
    for (let r = 0; r < dim; r++) {
      for (let c = 0; c < dim; c++) {
        const inp = document.createElement('input');
        inp.type = 'text';
        inp.className = 'matrix-cell-input';
        inp.value = r === c ? '1' : '0';
        inp.dataset.row = String(r);
        inp.dataset.col = String(c);
        inp.setAttribute('aria-label', `Row ${r + 1} Column ${c + 1}`);
        grid.appendChild(inp);
      }
    }
  };

  builder.querySelectorAll('.matrix-dim-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      dim = parseInt(btn.dataset.dim || '2', 10);
      builder.querySelectorAll('.matrix-dim-btn').forEach(b => b.classList.toggle('active', b === btn));
      renderGrid();
    });
  });

  insertBtn.addEventListener('click', () => {
    const cells = Array.from(grid.querySelectorAll('.matrix-cell-input'));
    const rows = [];
    for (let r = 0; r < dim; r++) {
      const rowVals = [];
      for (let c = 0; c < dim; c++) {
        const cell = cells[r * dim + c];
        rowVals.push((cell && cell.value.trim()) ? cell.value.trim() : '0');
      }
      rows.push(`[${rowVals.join(', ')}]`);
    }
    undoStack.push(inputEl.value);
    if (formatEl) formatEl.value = 'maxima';
    inputEl.value = `matrix(${rows.join(', ')})`;
    inputEl.dispatchEvent(new Event('input'));
    inputEl.focus();
  });

  renderGrid();
}
```

### Task P6.3-C — Append UI-2 Styles to `maxima-web/static/vendor/app.css`

Append the following CSS block to the end of `maxima-web/static/vendor/app.css`:

```css
/* ── Phase P6 UI-2: Header Pills, Coupled Composer, Keypad & Matrix Builder ── */
.header-pill {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  padding: 0.25rem 0.6rem;
  border-radius: 9999px;
  border: 1px solid var(--border-app);
  background: var(--bg-subtle);
  color: var(--text-muted);
  font-size: 0.75rem;
  font-weight: 600;
  cursor: pointer;
}

.header-pill-input {
  width: 52px;
  padding: 0.1rem 0.3rem;
  font-size: 0.75rem;
  border: 1px solid var(--border-app);
  border-radius: 0.375rem;
  background: var(--bg-input);
  color: var(--text-main);
}

.composer-split {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0.625rem;
  align-items: stretch;
}

.composer-input-col,
.composer-preview-col {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.math-keypad {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 0.3rem;
}

.keypad-btn {
  padding: 0.35rem 0.25rem;
  border: 1px solid var(--border-app);
  border-radius: 0.375rem;
  background: var(--bg-surface);
  color: var(--text-main);
  font-size: 0.8125rem;
  font-weight: 600;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}

.keypad-btn:hover {
  border-color: var(--primary);
  background: var(--primary-light);
  color: var(--primary);
}

.matrix-builder {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 0.625rem;
  border: 1px solid var(--border-app);
  border-radius: 0.5rem;
  background: var(--bg-subtle);
}

.matrix-builder-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
}

.matrix-dim-group {
  display: flex;
  align-items: center;
  gap: 0.35rem;
}

.matrix-dim-btn.active {
  border-color: var(--primary);
  color: var(--primary);
  background: var(--primary-light);
}

.matrix-grid {
  display: grid;
  gap: 0.35rem;
}

.matrix-cell-input {
  width: 100%;
  text-align: center;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 0.8125rem;
  padding: 0.3rem;
  border: 1px solid var(--border-app);
  border-radius: 0.375rem;
  background: var(--bg-input);
  color: var(--text-main);
}

@media (max-width: 960px) {
  .composer-split {
    grid-template-columns: 1fr;
  }
}
```

### Checkpoint P6.3 (Must pass before Phase P6.4)

```powershell
python3 scripts/verify_css_classes.py
```

**Expected:** `Missing count: 0`.

---

## Phase P6.4 — UI-3: Compact Notebook Controls & Searchable KaTeX Rules Drawer

### Task P6.4-A — Compact Notebook Action Buttons in `maxima-web/static/js/notebook.js`

**File:** `maxima-web/static/js/notebook.js` (lines 239–248)

**FIND:**
```js
      <div class="flex items-center gap-1 flex-wrap text-xs text-muted">
        <span class="px-2">${Number(durationMs) || 0}ms</span>
        <button type="button" class="btn btn-sm btn-secondary edit-cell-btn" title="Load back into editor to edit and re-run">Edit</button>
        <button type="button" class="btn btn-sm btn-secondary use-as-input-btn" title="Promote output expression to active input">Use as input</button>
        <button type="button" class="btn btn-sm btn-secondary copy-cell-btn" title="Copy active tab content">Copy</button>
        <button type="button" class="btn btn-sm btn-secondary export-md-btn" title="Export cell as Markdown">.md</button>
        <button type="button" class="btn btn-sm btn-secondary export-tex-btn" title="Export cell as LaTeX">.tex</button>
        <button type="button" class="btn btn-sm btn-secondary delete-cell-btn" aria-label="Delete cell ${index}" title="Delete this cell">&times;</button>
      </div>
```

**REPLACE WITH:**
```js
      <div class="flex items-center gap-1 flex-wrap text-xs text-muted">
        <span class="px-2">${Number(durationMs) || 0}ms</span>
        <button type="button" class="btn btn-sm btn-secondary cell-action-btn edit-cell-btn" aria-label="Edit cell ${index}" title="Load back into editor to edit and re-run">&#x270E;</button>
        <button type="button" class="btn btn-sm btn-secondary cell-action-btn use-as-input-btn" aria-label="Promote cell ${index} output to input" title="Promote output expression to active input">&uarr; In</button>
        <button type="button" class="btn btn-sm btn-secondary cell-action-btn copy-cell-btn" aria-label="Copy cell ${index} active tab" title="Copy active tab content">&#x29C9;</button>
        <button type="button" class="btn btn-sm btn-secondary cell-action-btn export-md-btn" aria-label="Export cell ${index} as Markdown" title="Export cell as Markdown">.md</button>
        <button type="button" class="btn btn-sm btn-secondary cell-action-btn export-tex-btn" aria-label="Export cell ${index} as LaTeX" title="Export cell as LaTeX">.tex</button>
        <button type="button" class="btn btn-sm btn-secondary cell-action-btn delete-cell-btn" aria-label="Delete cell ${index}" title="Delete this cell">&times;</button>
      </div>
```

Also update the copy button reset text right below (line 337–338 of `maxima-web/static/js/notebook.js`):

**FIND:**
```js
    copyBtn.textContent = 'Copied!';
    setTimeout(() => { copyBtn.textContent = 'Copy'; }, 1500);
```

**REPLACE WITH:**
```js
    copyBtn.textContent = '✓';
    setTimeout(() => { copyBtn.textContent = '⧉'; }, 1500);
```

### Task P6.4-B — Upgrade `#rulesModal` to a Right-Hand Slide-Over Drawer in `maxima-web/static/index.html`

**File:** `maxima-web/static/index.html` (lines 181–194)

**FIND:**
```html
  <!-- Rules Catalog Modal Overlay -->
  <div id="rulesModal" role="dialog" aria-modal="true" aria-labelledby="rulesModalTitle" style="display:none; position:fixed; inset:0; background:rgba(0,0,0,0.6); backdrop-filter:blur(4px); z-index:100; align-items:center; justify-content:center; padding:1.5rem;">
    <div style="background:var(--bg-surface); border:1px solid var(--border-app); border-radius:1rem; width:100%; max-width:720px; max-height:85vh; display:flex; flex-direction:column; box-shadow:var(--shadow-lg);">
      <div style="padding:1rem 1.25rem; border-bottom:1px solid var(--border-app); display:flex; align-items:center; justify-content:space-between;">
        <div>
          <div id="rulesModalTitle" style="font-weight:700; font-size:1rem;">1:1 Maxima LISP Rewrite Rules</div>
          <div style="font-size:0.75rem; color:var(--text-muted);">Verified citations to simp.lisp, trigi.lisp, logarc.lisp, combin.lisp</div>
        </div>
        <button id="closeRulesBtn" type="button" class="btn btn-secondary btn-sm" aria-label="Close rules catalog">&times; Close</button>
      </div>
      <div id="rulesList" style="flex:1; overflow-y:auto; padding:1rem;"></div>
    </div>
  </div>
```

**REPLACE WITH:**
```html
  <!-- Rules Catalog Slide-Over Drawer -->
  <div id="rulesModal" class="rules-drawer-overlay" role="dialog" aria-modal="true" aria-labelledby="rulesModalTitle" style="display:none;">
    <div class="rules-drawer">
      <div class="rules-drawer-header">
        <div>
          <div id="rulesModalTitle" style="font-weight:700; font-size:1rem;">1:1 Maxima LISP Rewrite Rules</div>
          <div class="text-xs text-muted">Verified citations to simp.lisp, trigi.lisp, logarc.lisp, combin.lisp</div>
        </div>
        <button id="closeRulesBtn" type="button" class="btn btn-secondary btn-sm" aria-label="Close rules catalog">&times; Close</button>
      </div>
      <div class="rules-drawer-controls">
        <input id="rulesSearchInput" type="search" class="rules-search-input" placeholder="Filter rules by name, identity, or function..." aria-label="Search rewrite rules" />
        <div id="rulesFilterPills" class="rules-filter-pills" role="group" aria-label="Filter by Lisp source file"></div>
      </div>
      <div id="rulesList" class="rules-drawer-body"></div>
    </div>
  </div>
```

### Task P6.4-C — Wire Search, File Filter Pills & KaTeX Rendering in `maxima-web/static/js/main.js`

**File:** `maxima-web/static/js/main.js` (lines 299–313)

**FIND:**
```js
    openRulesBtn.addEventListener('click', async () => {
      rulesModal.style.display = 'flex';
      closeRulesBtn.focus();
      rulesList.innerHTML = '<div class="text-sm text-muted">Loading rules from engine...</div>';
      try {
        const data = await fetchRules();
        renderRulesModal(rulesList, data.rules || []);
      } catch (err) {
        const errDiv = document.createElement('div');
        errDiv.className = 'text-sm text-danger';
        errDiv.textContent = err.message || 'Failed to load rules';
        rulesList.replaceChildren(errDiv);
      }
    });
```

**REPLACE WITH:**
```js
    openRulesBtn.addEventListener('click', async () => {
      rulesModal.style.display = 'flex';
      const searchInput = document.getElementById('rulesSearchInput');
      if (searchInput) searchInput.focus();
      else closeRulesBtn.focus();
      rulesList.innerHTML = '<div class="text-sm text-muted">Loading rules from engine...</div>';
      try {
        const data = await fetchRules();
        initRulesDrawer(rulesList, data.rules || [], data.by_file || []);
      } catch (err) {
        const errDiv = document.createElement('div');
        errDiv.className = 'text-sm text-danger';
        errDiv.textContent = err.message || 'Failed to load rules';
        rulesList.replaceChildren(errDiv);
      }
    });
```

**File:** `maxima-web/static/js/main.js` (lines 393–417)

**FIND:**
```js
function renderRulesModal(container, rules) {
  if (!rules || rules.length === 0) {
    container.innerHTML = '<div class="text-sm text-muted">No rules reported.</div>';
    return;
  }
  container.innerHTML = rules.map(r => {
    const fnName = r.source_fn || r.source_function || '';
    const identity = r.identity || r.rule || '';
    const fastBadge = r.fast_math_only
      ? '<span class="badge badge-partial">fast-math</span>'
      : '';
    return `
    <div class="p-3 border-b border-app flex flex-col gap-1">
      <div class="flex items-center justify-between gap-2">
        <span class="font-bold text-sm text-primary">${escapeHtml(r.name)}</span>
        <div class="flex items-center gap-2">
          ${fastBadge}
          <span class="text-xs text-muted">${escapeHtml(r.source_file)} (${escapeHtml(fnName)})</span>
        </div>
      </div>
      <div class="text-xs font-mono bg-subtle p-2 rounded">${escapeHtml(identity)}</div>
    </div>
  `;
  }).join('');
}
```

**REPLACE WITH:**
```js
function initRulesDrawer(container, allRules, byFile) {
  const searchInput = document.getElementById('rulesSearchInput');
  const pillsContainer = document.getElementById('rulesFilterPills');
  let activeFile = 'all';

  const applyFilter = () => {
    const q = searchInput ? searchInput.value.trim().toLowerCase() : '';
    const filtered = allRules.filter(r => {
      if (activeFile !== 'all' && r.source_file !== activeFile) return false;
      if (!q) return true;
      const hay = `${r.name} ${r.source_file} ${r.source_fn || ''} ${r.identity || ''}`.toLowerCase();
      return hay.includes(q);
    });
    renderRulesModal(container, filtered);
  };

  if (pillsContainer) {
    pillsContainer.innerHTML = '';
    const makePill = (label, fileVal) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = `rules-filter-pill ${fileVal === activeFile ? 'active' : ''}`;
      btn.textContent = label;
      btn.addEventListener('click', () => {
        activeFile = fileVal;
        pillsContainer.querySelectorAll('.rules-filter-pill').forEach(b => b.classList.toggle('active', b === btn));
        applyFilter();
      });
      pillsContainer.appendChild(btn);
    };
    makePill(`All (${allRules.length})`, 'all');
    (byFile || []).forEach(entry => {
      makePill(`${entry.file} (${entry.count})`, entry.file);
    });
  }

  if (searchInput) {
    searchInput.value = '';
    searchInput.oninput = applyFilter;
  }

  applyFilter();
}

function renderRulesModal(container, rules) {
  if (!rules || rules.length === 0) {
    container.innerHTML = '<div class="text-sm text-muted">No matching rules.</div>';
    return;
  }
  container.replaceChildren();
  rules.forEach(r => {
    const fnName = r.source_fn || r.source_function || '';
    const identity = r.identity || r.rule || '';
    const card = document.createElement('div');
    card.className = 'rule-card';

    const header = document.createElement('div');
    header.className = 'flex items-center justify-between gap-2';

    const title = document.createElement('span');
    title.className = 'font-bold text-sm text-primary';
    title.textContent = r.name || '';

    const meta = document.createElement('div');
    meta.className = 'flex items-center gap-2';
    if (r.fast_math_only) {
      const badge = document.createElement('span');
      badge.className = 'badge badge-partial';
      badge.textContent = 'fast-math';
      meta.appendChild(badge);
    }
    const src = document.createElement('span');
    src.className = 'text-xs text-muted';
    src.textContent = `${r.source_file || ''} (${fnName})`;
    meta.appendChild(src);

    header.appendChild(title);
    header.appendChild(meta);

    const idBox = document.createElement('div');
    idBox.className = 'rule-identity';
    if (identity && window.katex) {
      try {
        idBox.innerHTML = window.katex.renderToString(identity, {
          displayMode: false,
          throwOnError: false
        });
      } catch (_) {
        idBox.textContent = identity;
      }
    } else {
      idBox.textContent = identity;
    }

    card.appendChild(header);
    card.appendChild(idBox);
    container.appendChild(card);
  });
}
```

### Task P6.4-D — Append UI-3 Styles to `maxima-web/static/vendor/app.css`

Append the following CSS block to the end of `maxima-web/static/vendor/app.css`:

```css
/* ── Phase P6 UI-3: Compact Cell Controls & Slide-Over Rules Drawer ──── */
.cell-action-btn {
  min-width: 28px;
  padding: 0.2rem 0.45rem;
  font-size: 0.75rem;
  line-height: 1.1;
}

.rules-drawer-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  backdrop-filter: blur(4px);
  z-index: 100;
  justify-content: flex-end;
  align-items: stretch;
}

.rules-drawer {
  background: var(--bg-surface);
  border-left: 1px solid var(--border-app);
  width: 100%;
  max-width: 560px;
  height: 100%;
  display: flex;
  flex-direction: column;
  box-shadow: var(--shadow-lg);
}

.rules-drawer-header {
  padding: 1rem 1.25rem;
  border-bottom: 1px solid var(--border-app);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
}

.rules-drawer-controls {
  padding: 0.75rem 1.25rem;
  border-bottom: 1px solid var(--border-app);
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  background: var(--bg-subtle);
}

.rules-search-input {
  width: 100%;
  padding: 0.45rem 0.65rem;
  font-size: 0.8125rem;
  border: 1px solid var(--border-app);
  border-radius: 0.5rem;
  background: var(--bg-input);
  color: var(--text-main);
}

.rules-filter-pills {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem;
}

.rules-filter-pill {
  padding: 0.2rem 0.55rem;
  font-size: 0.7rem;
  font-weight: 600;
  border-radius: 9999px;
  border: 1px solid var(--border-app);
  background: var(--bg-surface);
  color: var(--text-muted);
  cursor: pointer;
}

.rules-filter-pill.active {
  border-color: var(--primary);
  background: var(--primary-light);
  color: var(--primary);
}

.rules-drawer-body {
  flex: 1;
  overflow-y: auto;
  padding: 0.75rem 1.25rem;
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.rule-card {
  padding: 0.75rem;
  border: 1px solid var(--border-app);
  border-radius: 0.5rem;
  background: var(--bg-surface);
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
}

.rule-identity {
  font-size: 0.8125rem;
  background: var(--bg-subtle);
  padding: 0.4rem 0.6rem;
  border-radius: 0.375rem;
  overflow-x: auto;
}
```

### Checkpoint P6.4 (Must pass before Phase P6.5)

```powershell
python3 scripts/verify_css_classes.py
```

**Expected:** `Missing count: 0`.

---

## Phase P6.5 — Gate G6 & 100% Roadmap Closure

Run every verification command below **in order**. All must exit with status `0`:

```powershell
# 1. CSS class integrity (must print Missing count: 0)
python3 scripts/verify_css_classes.py

# 2. WebUI E2E & service tests
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo test --test webui_e2e && cargo test -p maxima-web'

# 3. All Parity Gates G1–G5
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo test --test golden_parity phase_p1_parity_gates -- --nocapture && cargo test --test golden_parity phase_p3_parity_gates -- --nocapture && cargo test --test golden_parity phase_p4_parity_gates -- --nocapture && cargo test --test golden_parity phase_p5_parity_gates -- --nocapture'

# 4. Regenerate PARITY_SCOREBOARD.md
$env:UPDATE_SCOREBOARD="1"; & $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --ignored --nocapture'; Remove-Item Env:UPDATE_SCOREBOARD

# 5. Full workspace test suite
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo test --workspace'

# 6. Feature-isolation compile matrix (4 configurations)
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo check -p sym-core --no-default-features && cargo check -p sym-core --no-default-features --features "parser,rules,saturate" && cargo check -p sym-core --no-default-features --features "poly,solve,integrate,limit,series" && cargo check -p sym-core --all-features'

# 7. Formatting & strict Clippy
& $env:ComSpec /d /c 'call "E:\VS studio\Common7\Tools\VsDevCmd.bat" -arch=x64 && cd /d E:\Rust\Max && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings'
```

### 100% Completion Definition of Done

| Gate / Check | Required Result |
|---|---|
| Phase P5.5 (`alg.rs` hardening) | Bounded `MAX_ALGSYS_NODES`, radical/complex residual check, no `v = 0` self-recursion, ADR-0012 `None` propagation |
| `docs/audits/PARITY_SCOREBOARD.md` | Freshly regenerated after P5.5 + P6 |
| `maxima-web` Operations Catalog | `>= 52` operations, every op has non-empty `notation_latex` & `short_code`, `sum`/`product`/`subst`/`divide`/`algsys` wired |
| `maxima-web` Functions Catalog | Includes `gamma_incomplete`, `binomial`, `erf`, `erfc`, `bessel_j/y/i/k`, `airy_ai/bi`, `psi`, `delta`, `unit_step` |
| UI-1 / UI-2 / UI-3 | Pure math rail glyphs + KaTeX tiles, coupled composer + 15-key keypad + visual matrix builder + top-bar pills, compact cell buttons + searchable KaTeX rules drawer |
| `scripts/verify_css_classes.py` | `Missing count: 0` |
| `cargo test --workspace` | 100% pass (0 failures) |
| Feature-isolated `cargo check` (4 configs) | 0 errors |
| `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` | 0 diffs, 0 warnings |
