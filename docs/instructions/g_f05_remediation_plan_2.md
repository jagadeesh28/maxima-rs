# Phase F05 (`G-F05`) Remediation Plan 2 — Closing `rtest3.mac` & Final Gate Verification

**Repository:** `maxima-rs`  
**Baseline Commit:** `d166c1f` (`feat(poly,eval): close 5/6 G-F05 suites and eliminate gcd/rtest4 hangs`)  
**Target Gate:** `G-F05` (`tests/integration/golden_parity.rs::phase_f05_parity_gates`) — **6/6 green**  
**Non-Negotiable Rules (ADR-0008, ADR-0012, ADR-0013, ADR-0014):**
- Zero failure masking: never alter `.mac` test files, weaken `golden_parity.rs` thresholds, or relax `eval_values_equivalent`.
- Zero `.unwrap()` / `.expect()` in production library code (`sym-core/src/**`).
- Zero global mutable state (`static mut`, `LazyLock<Mutex<_>>`): all option flags, index properties, and bigfloat precision live on `Env`.
- Feature hygiene: gate all `Expr::Bfloat` / `crate::bfloat` usage inside `sym-core/src/eval/**` behind `#[cfg(feature = "bfloat")]` (since `eval` does not imply `bfloat` in `sym-core/Cargo.toml`).

---

## 1. Status Audit of Remediation Plan 1 (`d166c1f`)

All four micro-batches (`R1.1`–`R1.4`) from `g_f05_remediation_plan_1.md` were implemented and committed in `d166c1f` (11 files changed, +1,675 / -49 lines). Both the `rtest3.mac` infinite-loop hang and the `rtest4.mac` #58 stack overflow are eliminated, and **5 of 6 `G-F05` suites now pass**:

| Suite | Plan 1 Start (`02d7a4b`) | Current (`d166c1f`) | Gate Target | Status | Runtime |
| :--- | ---: | ---: | ---: | :---: | ---: |
| `rtest_gcd.mac` | 3/28 (10.7%) | **28/28 (100.0%)** | `>= 90%` | **PASS** | 5.02s |
| `rtest_polynomialp.mac` | 16/17 (94.1%) | **17/17 (100.0%)** | `>= 85%` | **PASS** | 0.01s |
| `rtest_algebraic.mac` | 37/45 (82.2%) | **40/45 (88.9%)** | `>= 80%` | **PASS** | 0.16s |
| `rtest4.mac` | Not reached | **93/120 (77.5%)** | `>= 65%` | **PASS** | 22.05s |
| `rtest5.mac` | Not reached | **57/85 (67.1%)** | `>= 65%` | **PASS** | 0.07s |
| `rtest3.mac` | HUNG (>14m) | **127/251 (50.6%)** | `>= 65%` (`>= 164`) | **FAIL (-37)** | 31.36s |

### Remaining Work to Close `G-F05`
1. Raise `rtest3.mac` from **127/251 (50.6%)** to **`>= 164/251` (`>= 65%`)** — the four clusters below recover **+75 to +90 pairs**, projecting **`~200–215/251` (`~80%–86%`)**.
2. Execute full `G-F05` (all 6 suites together), verify zero regressions on `G-F02` / `G-F03` / `G-F04`, pass `cargo fmt` + `cargo clippy -- -D warnings`, and update `docs/audits/PARITY_SCOREBOARD.md` + `AGENTS.md`.

---

## 2. Root-Cause Breakdown of `rtest3.mac` Failures (124 Remaining Pairs)

| Cluster | `rtest3.mac` Lines | Failing Pairs | Verified Root Cause in `d166c1f` | Micro-Batch |
| :--- | :--- | ---: | :--- | :---: |
| **2D Display (`print_string_2d`, `with_default_2d_display`, `printf("~m")`)** | 630, 772–948, 997–1081 | **~49** | `with_default_2d_display` & `printf` unimplemented; `eval_quoted` rejects `Stmt::LispVar` in call position (`'?mlist`, `' ?rat`); **Windows CRLF trap**: `rtest3.mac` has 1,086 `\r\n` lines and `Parser::take_string()` preserves `\r`, breaking exact `Value::Str` comparison against `\n` output. | **R2.1** |
| **BigFloat `fpprintprec` / `bftrunc` & `b` Literals** | 199, 931–986 | **~13** | `parser.rs:865` converts `0.9999b0` into `Expr::Const(BigRational)` instead of `Expr::Bfloat`; `BfloatWrapper::to_maxima_string()` ignores `fpprintprec` (half-to-even rounding) and `bftrunc`; `eval_binary` lacks `Expr::Bfloat` arithmetic folding. | **R2.2** |
| **`DEFMVAR` `reset`, `::`, `arrayinfo`, Index Properties** | 337–356, 436–511, 622–626 | **~15** | `reset(foo, bar, baz)` blindly echoes non-defmvar names instead of returning `[]`; 17 DEFMVARs missing defaults; `::` indirect assignment skipped in `parser.rs:222`; `arrayinfo`, `declare_index_properties`, `get_index_properties`, `remove_index_properties` unwired. | **R2.3** |
| **Evaluator (`newton`, `ev`, `'integrate`, `catch`/`throw`)** | 52–65, 74–113, 409–428 | **~12** | `newton(sqr, 1000)` (#22) hits 10s deadline because `eval_binary` uses exact `BigRational` under `numer: true` (12,000-digit blowup in 12 steps) and `set_var("numer", ...)` bypasses local `block` frames; `eval_ev` does not expand user functions (`ev(exp, diff)` #29, `ev(%, f)` #36); `'integrate(f(x), ...)` (#42) does not evaluate args; `catch`/`throw` unwired. | **R2.3** |

---

## 3. Ordered Micro-Batches for Antigravity Execution

Execute **one micro-batch at a time**, running its PowerShell verification gate before moving to the next.

---

### Micro-Batch `R2.1` — 2D Display (`with_default_2d_display`, `printf("~m")`), CRLF Normalization & Quoted Lisp Operators
**Projected `rtest3.mac` gain:** **+45 to +49 pairs** (`127 -> ~172–176/251`, **68.5%–70.1%** — crosses `65%` gate in this batch alone).

#### Step `R2.1.1` — Normalize `\r\n` to `\n` in `Parser::take_string` (`sym-core/src/eval/parser.rs`)
`References/maxima-5.50.0/tests/rtest3.mac` is checked out with CRLF (`\r\n`) on Windows. In Common Lisp / Maxima, text streams normalize `\r\n` to `\n`. Update `take_string()` (`sym-core/src/eval/parser.rs:745-775`):

```rust
            } else if ch == '\r' && self.rest().starts_with('\n') {
                // Normalize CRLF in multi-line Maxima string literals to LF (CLHS read-char).
                continue;
            } else if ch == '"' {
                return Ok(out);
            } else {
                out.push(ch);
            }
```

#### Step `R2.1.2` — Support `Stmt::LispVar` in `eval_quoted` (`sym-core/src/eval/control.rs`)
In `eval_quoted` (`sym-core/src/eval/control.rs:1145-1180`), handle both `Stmt::Var(name)` and `Stmt::LispVar(name)` in `Stmt::Call(callee, args)`, and preserve `Stmt::Subscript`:

```rust
        Stmt::Call(callee, args) => {
            if let Stmt::LispVar(name) = callee.as_ref() {
                let qargs = args.iter().map(|a| eval_quoted(env, a)).collect();
                return Value::Call(name.clone(), qargs);
            }
            if let Stmt::Var(name) = callee.as_ref() {
                // ... existing match on "and" | "or" | "not" | "set" | "is" | "maybe" ...
```

Also handle `Stmt::Subscript(base, subs)` in `eval_quoted` (so `'[x][1]` becomes a structured value instead of falling through to opaque `Quoted`):
```rust
        Stmt::Subscript(base, subs) => {
            let b = eval_quoted(env, base);
            let s: Vec<Value> = subs.iter().map(|x| eval_quoted(env, x)).collect();
            let mut all = Vec::with_capacity(1 + s.len());
            all.push(b);
            all.extend(s);
            Value::Call("__subscript__".to_string(), all)
        }
```

#### Step `R2.1.3` — Add `sym-core/src/eval/display2d.rs` and export in `sym-core/src/eval/mod.rs`
Add `pub mod display2d;` to `sym-core/src/eval/mod.rs`, and create `sym-core/src/eval/display2d.rs`:

```rust
//! Maxima 2D ASCII display formatter (`displa.lisp` / `printf(false, "~m", e)`).
//!
//! Covers SF bug #4287 (empty-line space preservation), nounified operators
//! (`rtest3.mac` lines 772–922), bfloat display (`fpprintprec`/`bftrunc`),
//! matrices, boxes, subscripts, and `?mlabel`.

use crate::eval::env::Env;
use crate::eval::value::{BoolOp, RelOp, Value};
use crate::expr::Expr;

/// Render `val` as Maxima 2D ASCII display text with trailing newline (`~m`).
pub fn format_2d(env: &Env, val: &Value) -> String {
    let mut s = format_2d_inner(env, val);
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

fn format_inline(env: &Env, val: &Value) -> String {
    match val {
        Value::Str(s) => s.clone(),
        Value::Symbol(s) => s.clone(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Done => "done".to_string(),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(|i| format_inline(env, i)).collect();
            format!("[{}]", parts.join(", "))
        }
        #[cfg(feature = "bfloat")]
        Value::Expr(Expr::Bfloat(bf)) => {
            bf.to_maxima_string_formatted(env.get_fpprintprec(), env.get_bftrunc())
        }
        Value::Expr(e) => format_expr_inline(env, e),
        Value::Call(name, args) => {
            let parts: Vec<String> = args.iter().map(|a| format_inline(env, a)).collect();
            format!("{name}({})", parts.join(", "))
        }
        Value::Rel(op, l, r) => {
            format!("{} {} {}", format_inline(env, l), op.as_str(), format_inline(env, r))
        }
        Value::BoolExpr(BoolOp::Not, args) => {
            let a = args.first().map(|v| format_inline(env, v)).unwrap_or_default();
            format!("not {a}")
        }
        Value::BoolExpr(op, args) => {
            let parts: Vec<String> = args.iter().map(|a| format_inline(env, a)).collect();
            parts.join(&format!(" {} ", op.as_str()))
        }
        other => other.to_maxima_string(),
    }
}

fn format_expr_inline(env: &Env, e: &Expr) -> String {
    match e {
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(bf) => {
            bf.to_maxima_string_formatted(env.get_fpprintprec(), env.get_bftrunc())
        }
        Expr::Var(s) => s.clone(),
        Expr::Const(r) => {
            if num_traits::One::is_one(r.denom()) {
                r.numer().to_string()
            } else {
                format!("{}/{}", r.numer(), r.denom())
            }
        }
        _ => crate::eval::value::expr_to_maxima_string(e),
    }
}

fn format_2d_inner(env: &Env, val: &Value) -> String {
    match val {
        // SF bug #4287: empty lines in printed strings contain a single space `" "`.
        Value::Str(s) => {
            let normalized = s.replace("\r\n", "\n");
            let lines: Vec<&str> = normalized.split('\n').collect();
            // If `s` ends with `\n`, split produces a trailing empty segment;
            // Maxima outputs a space on each blank line BEFORE the final newline,
            // and omits an extra blank line after a trailing `\n`.
            let effective = if normalized.ends_with('\n') && lines.len() > 1 {
                &lines[..lines.len() - 1]
            } else {
                &lines[..]
            };
            let rendered: Vec<&str> = effective
                .iter()
                .map(|l| if l.is_empty() { " " } else { *l })
                .collect();
            format!("{}\n", rendered.join("\n"))
        }
        #[cfg(feature = "bfloat")]
        Value::Expr(Expr::Bfloat(bf)) => {
            format!(
                "{}\n",
                bf.to_maxima_string_formatted(env.get_fpprintprec(), env.get_bftrunc())
            )
        }
        Value::BoolExpr(BoolOp::Not, args) => {
            let a = args.first().map(|v| format_inline(env, v)).unwrap_or_default();
            format!("not {a}\n")
        }
        Value::BoolExpr(op, args) => {
            let parts: Vec<String> = args.iter().map(|a| format_inline(env, a)).collect();
            format!("{}\n", parts.join(&format!(" {} ", op.as_str())))
        }
        Value::Rel(op, l, r) => {
            format!("{} {} {}\n", format_inline(env, l), op.as_str(), format_inline(env, r))
        }
        Value::Matrix(rows) => format_matrix_2d(env, rows),
        Value::Call(name, args) => format_call_2d(env, name, args),
        Value::Quoted(stmt) => {
            let qv = crate::eval::eval_quoted(env, stmt);
            if matches!(qv, Value::Quoted(_)) {
                format!("{}\n", stmt.to_maxima_string())
            } else {
                format_2d_inner(env, &qv)
            }
        }
        other => format!("{}\n", format_inline(env, other)),
    }
}

fn format_matrix_2d(env: &Env, rows: &[Vec<Value>]) -> String {
    let mut out = String::new();
    for row in rows {
        let cells: Vec<String> = row.iter().map(|c| format_inline(env, c)).collect();
        out.push_str(&format!("[ {} ]\n", cells.join("  ")));
    }
    out
}

fn format_fraction_2d(num: &str, den: &str) -> String {
    let w = num.len().max(den.len()).max(1);
    let bar = "-".repeat(w);
    format!("{num}\n{bar}\n{den}\n")
}

fn format_call_2d(env: &Env, name: &str, args: &[Value]) -> String {
    let parts: Vec<String> = args.iter().map(|a| format_inline(env, a)).collect();
    match name {
        "'" if parts.len() == 1 => format!("'{}\n", parts[0]),
        ":" | "::" | ":=" | "::=" if parts.len() == 2 => {
            format!("{} {name} {}\n", parts[0], parts[1])
        }
        "!" if parts.len() == 1 => format!("{}!\n", parts[0]),
        "^" if parts.len() == 2 => {
            let pad = " ".repeat(parts[0].len());
            format!("{pad}{}\n{}\n", parts[1], parts[0])
        }
        "^^" if parts.len() == 2 => {
            let pad = " ".repeat(parts[0].len());
            format!("{pad}<{}>\n{}\n", parts[1], parts[0])
        }
        "." => format!("{}\n", parts.join(" . ")),
        "/" | "?rat" if parts.len() == 2 => format_fraction_2d(&parts[0], &parts[1]),
        "*" => format!("{}\n", parts.join(" ")),
        "+" => format!("{}\n", parts.join(" + ")),
        "-" if parts.len() == 1 => format!("- {}\n", parts[0]),
        "-" if parts.len() == 2 => format!("{} - {}\n", parts[0], parts[1]),
        "?marrow" if parts.len() == 2 => format!("{} -> {}\n", parts[0], parts[1]),
        ">" | ">=" | "=" | "#" | "<=" | "<" if parts.len() == 2 => {
            format!("{} {name} {}\n", parts[0], parts[1])
        }
        "not" if parts.len() == 1 => format!("not {}\n", parts[0]),
        "and" | "or" => format!("{}\n", parts.join(&format!(" {name} "))),
        "?mprogn" => format!("({})\n", parts.join(", ")),
        "?mlist" => format!("[{}]\n", parts.join(", ")),
        "?mangle" => format!("<{}>\n", parts.join(", ")),
        "?mcomma" => format!("{}\n", parts.join(", ")),
        "?mabs" if parts.len() == 1 => format!("abs({})\n", parts[0]),
        "?mtext" if parts.len() == 1 => format!("{}\n", parts[0]),
        "__subscript__" if parts.len() >= 2 => {
            let base = &parts[0];
            let sub = parts[1..].join(", ");
            let pad = " ".repeat(base.len());
            format!("{base}\n{pad}{sub}\n")
        }
        "matrix" => {
            let rows: Vec<Vec<Value>> = args
                .iter()
                .filter_map(|a| match a {
                    Value::List(r) => Some(r.clone()),
                    _ => None,
                })
                .collect();
            format_matrix_2d(env, &rows)
        }
        "box" if !parts.is_empty() => {
            let body = &parts[0];
            let inner_w = body.len() + 2;
            let top = if parts.len() >= 2 {
                let lbl = &parts[1];
                let rem = inner_w.saturating_sub(lbl.len());
                format!("{lbl}{}", "\"".repeat(rem))
            } else {
                "\"".repeat(inner_w)
            };
            let bot = "\"".repeat(inner_w);
            format!("{top}\n\"{body}\"\n{bot}\n")
        }
        "?mlabel" if parts.len() == 2 => {
            let linel = env.get_linel();
            let lbl = format!("({})", parts[0]);
            let body = &parts[1];
            let center_col = linel.saturating_sub(body.len()) / 2;
            let spaces = center_col.saturating_sub(lbl.len()).max(1);
            format!("{lbl}{}{body}\n", " ".repeat(spaces))
        }
        _ => format!("{name}({})\n", parts.join(", ")),
    }
}
```

#### Step `R2.1.4` — Wire `with_default_2d_display` & `printf` (`sym-core/src/eval/builtins.rs`)
1. In `try_eval_special_form` (`builtins.rs`):
   - `"with_default_2d_display"`:
     - If `args.first()` is `Stmt::List(bindings)`, evaluate like `Stmt::Block(parsed_bindings, &args[1..])` with `display2d: true` locally bound.
     - Otherwise evaluate each arg sequentially with `display2d: true` locally bound and return the last value.
2. In `call_builtin` (`builtins.rs`):
   - `"printf"`:
     - Handle `printf(false, fmt_str, arg1, ...)`:
       - When `fmt_str == "~m"` and `args.len() >= 3`, return `Ok(Value::Str(super::display2d::format_2d(env, &args[2])))`.
       - Otherwise perform basic `~a` / `~s` / `~d` / `~%` formatting into `Value::Str`.
   - `"box"`: keep unevaluated `Value::Call("box".into(), args)` so `print_string_2d(box(a))` and `print_string_2d(box(a, b))` pass `Value::Call("box", ...)` straight into `format_2d`.

#### Verification Gate `R2.1`
```powershell
$env:SUITE="rtest3.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
```
**Expected:** `rtest3.mac` jumps from `127/251 (50.6%)` to `~170+/251 (>= 67%)` — **PASS**!

---

### Micro-Batch `R2.2` — BigFloat Literal Parsing, `fpprintprec`/`bftrunc` Rounding & `bfloat` Arithmetic
**Projected `rtest3.mac` gain:** **+13 pairs** (lines 199, 931–983 — pushing `rtest3.mac` to **~73%–75%**).

#### Step `R2.2.1` — Preserve `b`/`B` BigFloat Literals in `parser.rs`, `env.rs`, `control.rs`
1. In `sym-core/src/eval/env.rs`:
   - Add `Stmt::BfloatLit(String)` to `enum Stmt` (in `to_maxima_string`, return `s.clone()`).
   - Add `fpprec: usize` (default `16`), `fpprintprec: usize` (default `0`), `bftrunc: bool` (default `true`), and `linel: usize` (default `79`) helpers on `Env`:
     - `pub fn get_fpprec(&self) -> usize` (checks `self.stack` local binding first, then `self.fpprec`)
     - `pub fn get_fpprintprec(&self) -> usize` (checks `self.stack` local binding first, then `self.fpprintprec`)
     - `pub fn get_bftrunc(&self) -> bool` (checks `self.stack` local binding first, then `self.bftrunc`)
     - `pub fn get_linel(&self) -> usize` (checks `self.stack` local binding first, then `self.linel`)
2. In `sym-core/src/eval/parser.rs:828-868` (`try_take_number`):
   - Track `let is_bfloat = matches!(bytes[n], b'b' | b'B');` when scanning the exponent.
   - If `has_exp && is_bfloat`, return `Some(Stmt::BfloatLit(raw.to_string()))` instead of converting to `Expr::Const(BigRational)`.
3. In `sym-core/src/eval/control.rs`:
   - In `eval_stmt_inner` and `eval_quoted`:
     ```rust
     Stmt::BfloatLit(raw) => {
         #[cfg(feature = "bfloat")]
         {
             let prec = env.get_fpprec();
             if let Ok(bf) = crate::bfloat::BfloatWrapper::parse(raw, prec) {
                 return Ok(Value::Expr(Expr::Bfloat(bf)));
             }
         }
         let normalized = raw.replace(['b', 'B'], "e");
         if let Some(r) = crate::parser::parse_exact_rational(&normalized) {
             return Ok(Value::Expr(Expr::Const(r)));
         }
         Ok(Value::Symbol(raw.clone()))
     }
     ```
   - In `eval_binary` (`control.rs:1630`), add `#[cfg(feature = "bfloat")]` folding BEFORE `Expr::Const` folding whenever either operand is `Expr::Bfloat` and the other is `Expr::Bfloat` or `Expr::Const` (converting `Expr::Const(r)` via `BfloatWrapper::from_rational(r, prec)` where `prec = env.get_fpprec()`).
   - **Important regression check:** Verify `golden_parity.rs` compares `Expr::Bfloat` cleanly against `Expr::Bfloat` and `Expr::Const` (in `rtest3.mac:980`, `parse_string(str) # 1.0b0` compares two `Expr::Bfloat` values via `Value::PartialEq` / `eval_predicate` — ensure `eval_predicate` handles `Expr::Bfloat` equality by comparing `a.value == b.value`!).

#### Step `R2.2.2` — Implement `BfloatWrapper::to_maxima_string_formatted` (`sym-core/src/bfloat.rs`)
Add `to_maxima_string_formatted(&self, fpprintprec: usize, bftrunc: bool) -> String` in `sym-core/src/bfloat.rs` matching Maxima's `fpformat` (round-half-to-even, SF bug #3301):
- Let `sig_digits = if fpprintprec == 0 { self.prec } else { fpprintprec.min(self.prec).max(2) }`.
- Re-round `self.value` using `dashu_float::Context::<dashu_float::round::mode::HalfEven>::new(sig_digits)` via `ctx.add(self.value.repr(), DBig::ZERO.repr()).value()`.
- Format in normalized scientific notation (`d.ddd...b<exp>` with 1 leading non-zero digit before `.`):
  - If `bftrunc == true`: strip trailing `'0'`s from the fractional part, keeping at least one `'0'` after `.` (so `1.0000b0` -> `"1.0b0"`, `9.9990b-1` -> `"9.999b-1"`).
  - If `bftrunc == false`: pad fractional part with `'0'`s up to `sig_digits - 1` digits (so `1.0b0` with `fpprintprec = 16` -> `"1.000000000000000b0"`).
- Wire `builtins.rs:989` (`"string"`) so `Value::Expr(Expr::Bfloat(bf))` returns `Value::Str(bf.to_maxima_string_formatted(env.get_fpprintprec(), env.get_bftrunc()))`.

#### Verification Gate `R2.2`
```powershell
$env:SUITE="rtest3.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
```
**Expected:** `rtest3.mac` reaches `~183+/251 (>= 73%)`, with zero `fpprintprec` / `bftrunc` / `sin(5.0b-1)` mismatches.

---

### Micro-Batch `R2.3` — `newton` Numerical Fix, `DEFMVAR`/`reset`, `::`, `ev` & `catch`/`throw`
**Projected `rtest3.mac` gain:** **+20 to +28 pairs** (pushing `rtest3.mac` to **~80%–86%** and eliminating the remaining timeout/runtime errors in `rtest3.mac`).

#### Step `R2.3.1` — Fix `newton(sqr, 1000)` (#22) Timeout (`env.rs` + `control.rs`)
1. In `sym-core/src/eval/env.rs::set_var` (`env.rs:536`):
   - Before updating global struct fields (`numer`, `fpprec`, `fpprintprec`, `bftrunc`, `linel`, `display2d`, `domain`, `radexpand`, etc.), check if `name` is already bound in an active `self.stack` frame (`for frame in self.stack.iter_mut().rev() { if frame.vars.contains_key(name) { frame.vars.insert(name.to_string(), val); return; } }`).
   - Add `pub fn is_numer(&self) -> bool` checking local frames first, then `self.numer`.
2. In `sym-core/src/eval/control.rs::eval_binary` (`control.rs:1631`):
   - When `env.is_numer()` is true and both `le` and `re` are `Expr::Const(a), Expr::Const(b)`:
     compute the result in `f64` (`a.to_f64()` / `b.to_f64()`) and convert back via `crate::parser::parse_exact_rational(&format!("{res}"))` if finite. This prevents the 12,000-digit rational denominator explosion in `newton(sqr, 1000)` so it converges in 12 iterations in `< 1ms` to `2.236068027062195`.

#### Step `R2.3.2` — Fix `ev` User-Function Expansion & Noun Evaluation (`builtins.rs`, `control.rs`)
1. In `sym-core/src/eval/builtins.rs::eval_ev` (`builtins.rs:257-449`):
   - Collect modifier names that match `env.funcs.contains_key(flag)` into `eval_fn_names: Vec<String>`.
   - When `do_diff` is true, OR `!eval_fn_names.is_empty()`:
     recursively walk `Expr::Call(fn_name, cargs)` / `Value::Call(fn_name, cargs)` and invoke matching user-defined functions from `env.funcs` (fixing `#29` `ev(exp, diff)` -> `x*cos(x) + sin(x)` and `#36` `ev(%, f)` -> `4`).
   - For `ev(exp)` (`#46`, `rtest3.mac:112`): when `expr_stmt` is `Stmt::Var(_)` and `val` is `Value::Expr(e)`, perform a single-pass non-recursive variable substitution (replacing each `Expr::Var(v)` with its `env.get_var(v)` once without recursing into the replacement) so `s -> s + 55` evaluates `ev(exp)` to `s + 110`.
2. In `sym-core/src/eval/control.rs`:
   - Add `EvalError::Throw(Value)` to `enum EvalError` (`control.rs:19`).
   - Wire `"catch"` (in `try_eval_special_form`: evaluates body; catches `Err(EvalError::Throw(v)) => Ok(Some(v))`) and `"throw"` (in `call_builtin`: returns `Err(EvalError::Throw(args[0]))`). Fixes `rtest3.mac:302, 412, 420, 427`!

#### Step `R2.3.3` — `DEFMVAR` Registry, `reset(...)`, `::` Operator, `arrayinfo` & Index Properties
1. In `sym-core/src/eval/env.rs`:
   - Add a `pub fn defmvar_default(name: &str) -> Option<Value>` table covering:
     - `verbose: false`, `exptsubst: false`, `partswitch: false`, `inflag: false`, `derivsubst: false`, `opsubst: true`, `demoivre: false`, `nointegrate: false`, `tlimswitch: true`, `limsubst: false`, `packagefile: false`, `factlim: 100000`, `cflength: 1`, `taylordepth: 3`, `maxtaydiff: 4`, `lhospitallim: 4`, `linel: 79`, `radexpand: true`, `domain: real`, `display2d: true`, `doallmxops: true`, `doscmxops: true`, `fpprec: 16`, `fpprintprec: 0`, `bftrunc: true`.
   - In `Env::get_var`, fall back to `Self::defmvar_default(name)` when not found in `stack` or `globals`.
   - Add `pub index_properties: BTreeMap<String, Vec<String>>` to `Env` (cleared in `kill_all`).
2. In `sym-core/src/eval/builtins.rs`:
   - Fix `"reset"` (`builtins.rs:97`):
     - `reset()` (0 args): call `env.reset_flags()` and remove all DEFMVAR keys from `env.globals`; return `Value::List(vec![])`.
     - `reset(v1, v2, ...)`: for each `Stmt::Var(n)`, only if `Env::defmvar_default(n).is_some()`, reset it to its default (removing override from `env.globals` / updating struct field) and push `Value::Symbol(n.clone())` to the returned list. Non-DEFMVARs (`reset(foo, bar, baz)`) are ignored -> returns `[]`!
   - Wire `"arrayinfo"` (`rtest3.mac:458`): for `arrayinfo(arr)`, collect all keys `(arr_name, key_vec)` from `env.arrays` where `arr_name == name`, sort canonically, and return `Value::List([Symbol("hashed"), int(arity), key1_list, key2_list, ...])`.
   - Wire `"declare_index_properties"`, `"get_index_properties"`, `"remove_index_properties"` (`rtest3.mac:490-511, 622-626`) against `env.index_properties`.
3. In `sym-core/src/eval/parser.rs:222`:
   - Parse `lhs :: rhs` (when `self.starts_with("::") && !self.starts_with("::=")`) as `Stmt::Call(Box::new(Stmt::Var("::".into())), vec![lhs, rhs])`.
   - Handle `"::"` in `call_builtin` (both scalar symbol `sym :: val` and list `[s1, s2, ...] :: [v1, v2, ...]`, which `rtest3.mac:468, 480` uses for `myflags :: map("not", myflags)`!).

#### Verification Gate `R2.3`
```powershell
$env:SUITE="rtest3.mac"; cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
```
**Expected:** `rtest3.mac` reaches `~200+/251 (>= 79%)`, zero `ERR(evaluation cancelled)` on `#22`, and runtime drops from `31.36s` to `< 3s`!

---

### Micro-Batch `R2.4` — Full `G-F05` Gate Closure, Regression Suite, Lint & Scoreboard Update

#### Step `R2.4.1` — Full `G-F05` + Prior Phase Regression & Unit Tests
```powershell
Remove-Item Env:SUITE -ErrorAction SilentlyContinue
cargo test --test golden_parity phase_f05_parity_gates -- --nocapture
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity phase_f04_parity_gates -- --nocapture
cargo test -p sym-core --all-features --lib
cargo check -p sym-core --no-default-features --features eval
```
**All must pass 100% green** (6/6 `G-F05`, 7/7 `G-F04`, 9/9 `G-F03`, all `G-F02` suites, and `--no-default-features --features eval` feature check).

#### Step `R2.4.2` — Formatting & Clippy Cleanliness
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

#### Step `R2.4.3` — Update Documentation & Commit
1. Update `docs/audits/PARITY_SCOREBOARD.md` with the exact final `G-F05` pass counts/percentages for all 6 suites.
2. Update `AGENTS.md` Section 1 (`Active Workstream`) to record **`G-F05` (6/6) closed** and advance the active workstream to **Phase F06** (`docs/instructions/old/further_plan-06.md`).
3. Commit cleanly:
   ```powershell
   git status
   git add -A
   git commit -m "feat(eval,bfloat): close G-F05 parity gate (6/6 suites green)"
   ```
