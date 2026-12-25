# `G-F03-remediation_plan_1.md` — Pending G-F03 Corrections (Gemini Helium Medium)

**Target Model:** Gemini Helium Medium (Antigravity)  
**Audit Basis:** Direct inspection of updated `maxima-rs.zip` against `F03_remediation_instructions.md` (Batches 0–10).  
**Note on Uploaded DB:** `06ea43be-652c-4c4e-b307-07e2fff86b69.db` belongs to `e:\Rust\local_agent` (R10 remediation), not `maxima-rs`. All status items below are verified directly against the current `maxima-rs` source tree.

---

## 1. Implementation Status Summary (Batches 0–10)

| Batch | Scope | Status | Notes |
| :---: | :--- | :---: | :--- |
| **0** | Baseline patch (`claude_g-f03-verified-fixes.patch`) | **DONE** | Applied (`eval_with_deadline`, 9-suite `phase_f03_parity_gates`, frame unwind, `*b == base`, 11 builtins) |
| **1** | CI feature matrix, MSRV guard, `exp(ln(0))`, `cmp_great`, unified `SimpFlags` | **DONE** | `maxima-rs/Cargo.toml`, `prelude.rs`, `laplace.rs:182-186`, `simp/mod.rs:159-169`, `great.rs`, `rules/mod.rs:19`, `env.rs` all updated |
| **2** | `rtest_diff_invtrig.mac` hang fix | **DONE** | `builtins.rs:1263-1281` simplifies per derivative step and polls `is_cancelled()` |
| **3** | `rtest_round.mac` (`round`/`truncate`) | **DONE** | `builtins.rs:1637-1746` (`round_ties_even`, `zeroa`/`zerob`, `near_boundary`) |
| **4–6** | `rtest_great`, `rtest_abs`, `rtest_trig`, CAS builtins | **PARTIAL** | Core rules & `ratsubst`/`polarform`/`trigrat`/`taylor`/`limit` done; **`bfloat` & `ode2` builtins missing** (`PEND-008`) |
| **7** | `rtest_sqrt.mac` (`eval_complex_f64` + `rectform` cap) | **DONE** | `complex/mod.rs:284,748` + `builtins.rs:1345` wired |
| **8** | `Expr::Call`, ADR-0016, `tellsimp`/`defmatch`/`defrule` | **PARTIAL** | `Expr::Call` + `0016-generic-call-node.md` + `tellsimp`/`remrule` done; **`MatchPred::Custom` evaluator callback missing** (`PEND-008`) |
| **9** | Golden scoreboard unification & regeneration | **PENDING** | `golden_upstream_mac_parity_scoreboard` still uses legacy `run_mac_suite`, omits `rtest_round`/`rtest_diff_invtrig`, and `PARITY_SCOREBOARD.md` is stale (`PEND-007`) |
| **10** | Safety (`.unwrap()`), `ctrl_c`, 64 KB cap, WebUI P6, ADR-0015, CI sign-off | **PENDING** | All Batch 10 items remain unimplemented (`PEND-001`–`PEND-006`, `PEND-009`, `PEND-010`) |

---

## 2. Pending Corrections (Execute Strictly in Micro-Batch Order)

### Micro-Batch R1.1 (`PEND-001`, `PEND-010`) — Author ADR-0015 & Fix `AGENTS.md` Links

1. **Create `docs/adr/0015-pure-rust-maxima-eval-runtime.md`:**
   - Status: `Accepted`
   - Context: Reconciles `ADR-0009` (pure-Rust core, zero C/FFI) and `GLOSSARY.md` ("Core Mathematical Parity") with the feature-gated pure-Rust Maxima language evaluator (`sym-core/src/eval/`, feature `eval`).
   - Decision: Maintain `sym-core/src/eval/` as a pure-Rust, feature-gated (`eval`) procedural runtime providing stateful `Session`/`Env`, control flow, `nset`, and Maxima builtin dispatch, with zero C/FFI and strict cooperative cancellation (`ADR-0008`/`ADR-0014`).
2. **Fix `AGENTS.md` broken links & path mismatch (lines 5, 9, 11, 25, 85):**
   - Replace every mangled `https://www.google.com/search?q=docs%2F...` URL with clean relative Markdown paths.
   - Standardize the completed-code archive path to match the actual file location: either move `docs/code_completed/code_completed.md` to `docs/completed/code_completed.md` OR update `AGENTS.md` links to `docs/code_completed/code_completed.md`.

---

### Micro-Batch R1.2 (`PEND-002`, `PEND-003`, `PEND-004`) — Eliminate All 27 Production `.unwrap()` Calls, Dead Code & Ignored `ctrl_c`

1. **`maxima-web/src/service.rs` (10 production `.unwrap()` calls):**
   - Lines `1095`, `1099`, `1321`, `1731`, `1792`, `1839`, `1841`, `1860`, `1862`, `1865`: replace `serde_json::to_value(&...).unwrap()` with `serde_json::to_value(&...).map_err(|e| ...)?` (or `.unwrap_or(serde_json::Value::Null)` where infallible serialization is converted into an output map).
2. **`sym-core/src/eval/` (17 production `.unwrap()` calls):**
   - `sym-core/src/eval/builtins.rs` lines `953`, `2269`, `2273`, `2279`, `2283`: replace `.unwrap()` with `let Some(...) = ... else { return Err(EvalError::Runtime(...)); };`.
   - `sym-core/src/eval/control.rs` lines `199`, `1031`, `1068`, `1086`: replace `.unwrap()` with `map_err` / `if let Some(...)`.
   - `sym-core/src/eval/nset.rs` lines `243`, `256`: replace `iter.next().unwrap()` with `iter.next().ok_or_else(|| EvalError::Runtime(...))?`.
   - `sym-core/src/eval/parser.rs` lines `322`, `334`, `581`, `718`, `730`: replace `.unwrap()` with `ok_or_else(|| ParseError::...)` / `if let Some(...)`.
3. **Remove dead code (`sym-core/src/eval/builtins.rs:2369-2370`):**
   - Delete `#[allow(dead_code)] fn expr_to_i64(...)` (or remove `#[allow(dead_code)]` and wire it into callers).
4. **Handle `ctrl_c()` error (`maxima-web/src/main.rs:33`):**
   - Replace `let _ = tokio::signal::ctrl_c().await;` with:
     ```rust
     if let Err(err) = tokio::signal::ctrl_c().await {
         tracing::warn!(error = %err, "failed to listen for ctrl_c shutdown signal");
     }
     ```

**Inner Verification:**
```bash
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test -p sym-core --all-features
cargo test -p maxima-web --all-features
```

---

### Micro-Batch R1.3 (`PEND-005`, `PEND-006`) — Enforce 64 KB `session_context` Cap & Wire WebUI P6 `OPERATIONS`

1. **Independent 64 KB `session_context` byte cap (`maxima-web/src/service.rs:2970`):**
   - Add `const MAX_SESSION_CONTEXT_BYTES: usize = 65_536;` next to `MAX_SESSION_BINDINGS` (`line 2964`).
   - At the top of `validate_session_context(ctx: &SessionContext) -> Result<(), String>`:
     ```rust
     let serialized_len = serde_json::to_vec(ctx)
         .map_err(|e| format!("failed to serialize session_context: {e}"))?
         .len();
     if serialized_len > MAX_SESSION_CONTEXT_BYTES {
         return Err(format!(
             "session_context serialized size ({serialized_len} bytes) exceeds maximum of {MAX_SESSION_CONTEXT_BYTES} bytes"
         ));
     }
     ```
   - Add a unit test in `maxima-web/src/service.rs` confirming a `session_context` > 65,536 bytes is rejected.
2. **Add P6 `OPERATIONS` (`maxima-web/src/service.rs:393`):**
   - Add `gamma_incomplete`, `binomial`, and `specfn` entries to `pub static OPERATIONS: &[Operation]` and ensure their dispatch arms are wired in `execute_operation`.
   - Verify JS & CSS integrity:
     ```bash
     for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
     python3 scripts/verify_css_classes.py
     ```

---

### Micro-Batch R1.4 (`PEND-008`, `PEND-009`) — Wire `bfloat`, `ode2`, Custom `matchdeclare` Predicates & Remaining Cancellation Polls

1. **Wire `bfloat` and `ode2` builtins (`sym-core/src/eval/builtins.rs`):**
   - `"bfloat"` (behind `#[cfg(feature = "bfloat")]`): evaluate argument expression via `crate::bfloat::bfloat(&resolved, env.fpprec_or_default())` with `listarith` list-threading.
   - `"ode2"` (behind `#[cfg(feature = "solve")]`): accept 3 args `[ode, y, x]`, call `crate::solve::ode2(...)`, and return the formatted solution expression (or `Value::Bool(false)` if unsolved).
2. **Wire `MatchPred::Custom` evaluator callback (`sym-core/src/pattern/matchdeclare.rs`, `sym-core/src/pattern/rules.rs`, `sym-core/src/eval/control.rs`):**
   - Add a `matches_with_eval<F>(&self, expr: &Expr, eval_custom: &mut F) -> bool` helper (where `F: FnMut(&str, &Expr) -> bool`) so `MatchPred::Custom(pred_name)` invokes the user-defined Maxima predicate or lambda in `env` instead of returning `None -> false`.
   - Thread `&mut Env` into `defmatch`, `defrule`, `apply1`, `apply2`, `applyb1`, `tellsimp`, and `tellsimpafter` invocations in `control.rs` and `builtins.rs`.
3. **Add `is_cancelled()` polling (`sym-core/src/simp/great.rs` & `sym-core/src/eval/parser.rs`):**
   - Poll `crate::cancel::is_cancelled()` in recursive/looping entrypoints of `cmp_great` (bail out cleanly with `Ordering::Equal` or fast-path on cancellation) and inside the statement/expression loop in `sym-core/src/eval/parser.rs` (returning `Err(ParseError::Cancelled)` or equivalent).

**Inner Verification:**
```bash
SUITE=rtest_rules cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
SUITE=rtest_trig cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```

---

### Micro-Batch R1.5 (`PEND-007`) — Unify `golden_upstream_mac_parity_scoreboard` & Regenerate `PARITY_SCOREBOARD.md`

1. **File:** `tests/integration/golden_parity.rs` (lines `2320–2366`)
   - Add `"rtest_round.mac"` and `"rtest_diff_invtrig.mac"` to `suites` in `golden_upstream_mac_parity_scoreboard()`.
   - Route the F02/F03 suites (`rtest_trig.mac`, `rtest_abs.mac`, `rtest_atan2.mac`, `rtest_sqrt.mac`, `rtest_sqdnst.mac`, `rtest_rules.mac`, `rtest_great.mac`, `rtest_round.mac`, `rtest_diff_invtrig.mac`) through `run_eval_suite(&p)` instead of legacy `run_mac_suite(&p)`.
   - Assert `st.total_pairs > 0` inside the scoreboard loop so missing `.mac` files fail closed.
2. **Regenerate `docs/audits/PARITY_SCOREBOARD.md`:**
   ```bash
   cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
   ```

---

## 3. Final G-F03 Certification Checklist (All Commands Must Exit 0)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --all-features
cargo build --workspace --no-default-features
for feat in diff egraph cse codegen parser pipeline tensor poly integrate series limit solve cas bfloat matrix complex specfn transform assume pattern eval; do
  cargo build -p sym-core --no-default-features --features "$feat" || exit 1
  cargo build -p maxima-rs --no-default-features --features "$feat" || exit 1
done
cargo test --workspace --all-features
cargo test -p sym-core --all-features --doc
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```
