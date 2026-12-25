# `maxima-rs` End-to-End Architectural Audit & Gate `G-F03` Remediation Guide

## 1. Executive Summary

- **Readiness Verdict:** **FAIL**
- **Alignment Score:** **62% (62/100)**
- **Current Scoreboard Baseline (`docs/audits/PARITY_SCOREBOARD.md`):** 4,661 pairs across 21 suites — **1,245 passed (26.7% Total Pass Rate / 68.1% Supported Pass Rate)**; **0 of 7 `G-F03` suite thresholds met**.

### Top 3 Systemic Risks

1. **Split Evaluation Architecture & Unwired F02/F03 Subsystems (`CRITICAL-002`, `CRITICAL-003`, `CRITICAL-004`):** `tests/integration/golden_parity.rs:2366` (`golden_upstream_mac_parity_scoreboard`) still dispatches all 21 suites through the legacy `MacSession` string-splitting runner instead of `sym_core::eval::Session`. Simultaneously, inside `sym-core/src/eval/control.rs`, `eval_binary` and `eval_neg` never invoke `crate::simp::simp_with_ctx`, and `env.pattern` (`tellsimp`, `tellsimpafter`, `defrule`, `defmatch`) is never invoked during expression evaluation or function call dispatch.
2. **Broken CI Feature Matrix & Duplicated Simplification Flags (`CRITICAL-001`, `HIGH-001`):** `.github/workflows/ci.yml:91-99` runs `cargo build -p maxima-rs --no-default-features --features pattern` and `--features eval`, but `maxima-rs/Cargo.toml` defines neither feature — causing guaranteed CI failure. Additionally, `DomainMode`, `RadExpandMode`, `LogExpandMode`, and `TrigInversesMode` are duplicated between `sym-core/src/rules/mod.rs` and `sym-core/src/simp/mod.rs`, while `sym-core/src/eval/env.rs:637-646` drops all four flags in `Env::simp_ctx()`.
3. **Unresolved ADR Drift & Production Panic/Resource-Bound Gaps (`CRITICAL-005`, `HIGH-003`, `MEDIUM-001`):** Implementing a full Maxima interpreter runtime (`sym-core/src/eval/`) directly contradicts Accepted ADR-0009 and `GLOSSARY.md:171-172` without the superseding `docs/adr/0015-pure-rust-maxima-eval-runtime.md` required by `AGENTS.md:114`. Production code still contains 27 `.unwrap()` calls across `maxima-web/src/service.rs` and `sym-core/src/eval/`, and `validate_session_context` does not enforce ADR-0014's 64 KB serialized JSON payload cap.

---

## 2. Traceability Matrix

| Doc/ADR ID | Summary | Status | Evidence (File:Line) | Notes |
| :--- | :--- | :--- | :--- | :--- |
| **ADR-0001** | E-graph equality saturation (`egg`) over direct Lisp port for optimization | Compliant | `sym-core/src/lang.rs:1`, `sym-core/src/saturate.rs:1` | `egg = "0.9"` drives FLOP-optimal extraction and CSE codegen. |
| **ADR-0002** | Configurable fast-math default with `#[fast_math = false]` strict mode | Compliant | `sym-core/src/rules/mod.rs:57-73`, `sym-macros/src/config.rs:1` | Preserved inside `SimpFlags::fast_math`. |
| **ADR-0003** | Hand-curated rewrite rules (Superseded by ADR-0005) | Compliant | `docs/adr/0003-hand-curated-rewrite-rules.md:3` | Properly marked Superseded; no active drift. |
| **ADR-0004** | Exact rational arithmetic (`BigRational`) for internal constants | Compliant | `sym-core/src/rational.rs:1`, `sym-core/src/expr.rs:1` | Exact rationals used throughout AST and e-graph constant folding. |
| **ADR-0005** | Systematic 1:1 Maxima rule coverage with `RuleProvenance` citations | Compliant | `sym-core/src/provenance.rs:1`, `sym-core/src/rules/mod.rs:1` | 92 rules across 7 Lisp files exposed via `all_rule_provenances()`. |
| **ADR-0006** | Hybrid e-graph vs. deterministic procedural CAS boundary | Compliant | `sym-core/src/poly/`, `integrate/`, `limit/`, `series.rs`, `solve/`, `simp/` | Clean separation maintained between `rules/` and procedural modules. |
| **ADR-0007** | WebUI typed dispatch, core `latex.rs`, offline `rust-embed`, CLI/TOML only (zero env vars) | Compliant | `maxima-web/src/app.rs:48-60`, `config.rs:1`, `sym-core/src/latex.rs:1` | Zero `env::var` calls; `scripts/verify_css_classes.py` passes with 0 missing classes. |
| **ADR-0008** | Compute isolation (`catch_unwind`, timeout, bounded `Semaphore`, HTTP status codes) | Compliant | `maxima-web/src/app.rs:145-225` | Dedicated 8 MB worker threads, `OwnedSemaphorePermit`, clean 400/408/500/503 mapping. |
| **ADR-0009** | Core Mathematical Parity scope (no `meval` interpreter) & pure-Rust `dashu-float` | Violated | `sym-core/src/eval/mod.rs:1`, `GLOSSARY.md:171-172` | `dashu-float` is compliant, but `sym-core/src/eval/` implements a full `meval` runtime without ADR-0015. |
| **ADR-0010** | First-class `Expr::I`, `Expr::Bfloat`, and fraction-free Bareiss linear algebra | Compliant | `sym-core/src/expr.rs`, `bfloat.rs`, `matrix/bareiss.rs` | Zero-allocation `Expr::I` and Bareiss $O(n^3)$ determinant/inverse implemented. |
| **ADR-0011** | Consolidated `Expr::SpecialFn`, operational Laplace/ILT, immutable `Assumptions` | Compliant | `sym-core/src/specfn/mod.rs:61`, `transform/laplace.rs`, `assume/mod.rs` | `Assumptions` passed via `Option<&Assumptions>` with zero global locks. |
| **ADR-0012** | Tri-state symbolic outcomes, zero-fake-verification, `-x^2` precedence, depth 256, truthful docs | Partial | `maxima-web/src/service.rs`, `parser/maxima.rs:178`, `README.md:9-197` | Zero hardcoded `verified: Some(true)` and depth guard present, but `README.md` omits 14 features and F01–F03 status. |
| **ADR-0013** | E-graph singularity `Condition` guards, `SimpFlags`, safe `MathAnalysis::merge` | Partial | `sym-core/src/rules/mod.rs:21-85`, `lang.rs:74-91`, `simp/mod.rs:26-60` | E-graph guards and `merge` are sound, but `SimpFlags` enums are duplicated in `simp/mod.rs` and ignored in `eval/env.rs:637`. |
| **ADR-0014** | Cooperative `CancelToken`, 8 MB worker stacks, stateless `session_context` (64 KB cap) | Partial | `sym-core/src/cancel.rs:13`, `maxima-web/src/app.rs:163`, `service.rs:2970` | `CancelToken` missing in `eval/parser.rs` & `simp/great.rs:253`; `validate_session_context` lacks 64 KB byte cap. |
| **ADR-0015** | Superseding ADR for pure-Rust `eval` runtime (`AGENTS.md:114`) | Missing | `docs/adr/` (absent) | Explicitly required by `AGENTS.md:114` for Phase F02; file was never created. |
| **REQ-F01** | `alg.rs` R3 hardening, symbolic `!!` (`Genfact`), dual-metric scoreboard, WebUI P6 ops | Partial | `solve/alg.rs:434-1207`, `parser/maxima.rs:183-197`, `service.rs:396-975` | `alg.rs` R3, `Genfact`, and dual-metric scoreboard complete; `gamma_incomplete`, `binomial`, `specfn` missing from WebUI `OPERATIONS`. |
| **REQ-F02** | Pure-Rust `eval` runtime, `nset`, `golden_parity.rs` refactored to `eval::Session`, `G-F02` | Partial | `sym-core/src/eval/`, `tests/integration/golden_parity.rs:2366,2709` | `phase_f02_parity_gates` uses `run_eval_suite`, but `golden_upstream_mac_parity_scoreboard` still uses legacy `MacSession` and omits F02 suites. |
| **REQ-F03** | Canonical `simp/`, `great`, `sqrtdenest`, `pattern/`, `G-F03` thresholds across 7 suites | Violated | `sym-core/src/simp/`, `pattern/rules.rs:322`, `eval/control.rs:482,1193` | Core modules exist, but `eval` does not call `simp_with_ctx` on arithmetic or execute `PatternEngine` rules; 0/7 `G-F03` thresholds met. |
| **REQ-CI** | Strict `fmt`, `clippy -D warnings`, `--no-default-features`, per-feature builds (`sym-core` & `maxima-rs`) | Violated | `.github/workflows/ci.yml:91-99`, `maxima-rs/Cargo.toml:11-36` | CI builds `maxima-rs` with `--features pattern` and `--features eval`, which do not exist in `maxima-rs/Cargo.toml`. |

---

## 3. Prioritized Findings

### CRITICAL

- **[CRITICAL-001] Missing `pattern` and `eval` Cargo Features in `maxima-rs/Cargo.toml` Breaks CI**
  - **Reference:** REQ-CI (`AGENTS.md` §6, `.github/workflows/ci.yml:91-99`)
  - **Location:** `maxima-rs/Cargo.toml:11-36`
  - **Action Type:** CODE_FIX
  - **Defect:** `.github/workflows/ci.yml` includes `pattern` and `eval` in the `feature-matrix` job and executes `cargo build -p maxima-rs --no-default-features --features ${{ matrix.feature }}`. `sym-core/Cargo.toml:29-30` defines both features, but `maxima-rs/Cargo.toml` defines neither `pattern` nor `eval` and omits them from `full`. Every CI run fails on those two matrix legs.
  - **Target State:** Add `pattern = ["sym-core/pattern"]` and `eval = ["sym-core/eval"]` to `maxima-rs/Cargo.toml`, and add `"pattern", "eval"` to `full = [...]` in `maxima-rs/Cargo.toml:13`.

- **[CRITICAL-002] `golden_upstream_mac_parity_scoreboard` Dispatches Through Legacy `MacSession` and Lacks `phase_f03_parity_gates`**
  - **Reference:** REQ-F02 (`docs/instructions/further_plan-02.md` §4.5), REQ-F03 (`docs/instructions/further_plan-03.md` §5)
  - **Location:** `tests/integration/golden_parity.rs:2314-2456`
  - **Action Type:** CODE_FIX
  - **Defect:** `golden_upstream_mac_parity_scoreboard` calls `run_mac_suite(&p)` (the legacy string-splitting `MacSession` at line 1016) instead of `run_eval_suite(&p)` (`sym_core::eval::Session` at line 2565). It also omits the 7 F02 suites (`rtest1a.mac`, `rtest2.mac`, `rtest_boolean.mac`, `rtest_everysome.mac`, `rtest_map.mac`, `rtest_mset.mac`, `rtestnset.mac`) and has no `phase_f03_parity_gates` test function enforcing the 7 `G-F03` thresholds. As a result, all newly implemented `eval`, `simp`, and `pattern` modules are bypassed by the official scoreboard (e.g., `rtest_sqdnst.mac` reports 12/13 `fn:sqrtdenest` unsupported at 7.7% despite `sqrtdenest` being implemented).
  - **Target State:** Route `golden_upstream_mac_parity_scoreboard` through `run_eval_suite` for F02/F03 suites (or unify `run_mac_suite` onto `sym_core::eval::Session` once zero regressions on `phase_p1/p3/p4/p5_parity_gates` are verified), include the 7 F02 suites in `suites`, and add `#[test] fn phase_f03_parity_gates()` asserting all 7 `G-F03` Total Pass Rate thresholds (`rtest_trig >= 85%`, `rtest_abs >= 75%`, `rtest_atan2 >= 80%`, `rtest_sqrt >= 70%`, `rtest_sqdnst >= 85%`, `rtest_rules >= 65%`, `rtest_great >= 90%`).

- **[CRITICAL-003] `PatternEngine` (`tellsimp`, `tellsimpafter`, `defrule`, `defmatch`) Is Never Executed During Evaluation**
  - **Reference:** REQ-F03 (`docs/instructions/further_plan-03.md` §4.4)
  - **Location:** `sym-core/src/pattern/rules.rs:322-395`, `sym-core/src/eval/control.rs:482-515`
  - **Action Type:** CODE_FIX
  - **Defect:** `PatternEngine` registers `tellsimp`, `tellsimpafter`, `defrule`, and `defmatch` definitions into `self.rules`, `self.tellsimp_order`, and `self.tellsimpafter_order`, but exposes no execution hooks (`apply_tellsimp`, `apply_tellsimpafter`, `eval_defrule`, `eval_defmatch`). `sym-core/src/eval/control.rs` has zero references to `env.pattern`, so calling a `defrule`/`defmatch` function (e.g., `r1(baz1(x))`) falls through to `Value::Call("r1", ...)` and `tellsimp`/`tellsimpafter` rules never fire on matching calls like `foo1(x)` or `bar1(x)`. Furthermore, `PatternEngine` only accepts `Expr`, whereas `rtest_rules.mac` matches arbitrary `Value::Call` heads and produces non-`Expr` values (`Value::Bool(true/false)`, `Value::List`, etc.).
  - **Target State:** Extend `PatternEngine` (or add a `Value`-aware rule layer in `eval/pattern_bridge.rs` backed by `pattern::MatchEnv`) to: (1) intercept `Stmt::Call` in `eval/control.rs:482` when `name` is a registered `defrule` or `defmatch` (returning `[var = val, ...]` or `false` for `defmatch`, and `(rewritten, true)` / `false` for `defrule`), (2) apply `tellsimp` rules before built-in simplification and `tellsimpafter` rules after built-in simplification with a cycle guard (max 64 applications + `is_cancelled()`), and (3) support `Value::Call`, `Value::Bool`, `Value::List`, and `Value::Symbol` patterns/replacements.

- **[CRITICAL-004] `eval_binary` and `eval_neg` Bypass Canonical Simplification (`simp_with_ctx`) and Singular Power Errors**
  - **Reference:** REQ-F03 (`docs/instructions/further_plan-03.md` §4.2), ADR-0013
  - **Location:** `sym-core/src/eval/control.rs:251-260`, `sym-core/src/eval/control.rs:1164-1207`
  - **Action Type:** CODE_FIX
  - **Defect:** `eval_binary` constructs raw `Expr::add`/`sub`/`mul`/`div`/`pow` AST nodes and returns `Ok(Value::Expr(expr))` without running `crate::simp::simp_with_ctx(&expr, &env.simp_ctx())` when `env.simp` is `true`. Consequently, `exp(z) + sqrt(exp(z)) + exp(z)` is never canonicalized to `2*exp(z) + sqrt(exp(z))`, `x + x` stays uncombined, `(-1)^odd`/`(-1)^even` stays unsimplified, and singular powers (`0^0`, `0^(-a)`) silently return `0^0` instead of returning `Err(EvalError::Runtime(...))` so `errcatch(0^0)` evaluates to `[]`.
  - **Target State:** In `eval_binary` and `eval_neg`, reject singular zero-base powers (`0^0`, `0^k` for `k <= 0` or negative/imaginary exponents per `rtest_power.mac`) with `Err(EvalError::Runtime(...))`, and when `env.simp` is `true`, pass the resulting `Expr` through `crate::simp::simp_with_ctx(&expr, &env.simp_ctx())` (followed by `tellsimpafter` rules).

- **[CRITICAL-005] Missing `docs/adr/0015-pure-rust-maxima-eval-runtime.md` — Unreconciled Architectural Drift Against ADR-0009**
  - **Reference:** ADR-0009 (`docs/adr/0009-maxima-5-50-core-parity-and-dashu-bfloat.md`), `AGENTS.md:114`, `GLOSSARY.md:171-172`
  - **Location:** `docs/adr/` (missing file), `GLOSSARY.md:171-172`
  - **Action Type:** ADR_UPDATE
  - **Defect:** Accepted ADR-0009 explicitly scopes `maxima-rs` to "Core Mathematical Parity... rather than emulating the Common Lisp interpreter runtime or dynamic scoping." `sym-core/src/eval/` now implements a full pure-Rust Maxima evaluator with dynamic scoping (`block`, `:=`, `for`, `meval`). `AGENTS.md:114` mandated reconciling this via `docs/adr/0015-pure-rust-maxima-eval-runtime.md` during Phase F02, but ADR-0015 was never authored and `GLOSSARY.md:171-172` still forbids an `meval` runtime.
  - **Target State:** Create `docs/adr/0015-pure-rust-maxima-eval-runtime.md` (Status: Accepted — amends ADR-0009) documenting the feature-gated pure-Rust `eval` runtime (`--features eval`), dynamic-scope `Env`, cooperative cancellation, and strict separation from compile-time `sym-macros` codegen. Update `GLOSSARY.md` ("Core Mathematical Parity") and add a cross-reference note in ADR-0009.

---

### HIGH

- **[HIGH-001] Duplicated `SimpFlags` Enums and Dropped Simplification Flags in `eval::Env::simp_ctx()`**
  - **Reference:** ADR-0013 (`docs/adr/0013-egraph-soundness-and-simp-flags.md`), REQ-F03
  - **Location:** `sym-core/src/simp/mod.rs:26-60`, `sym-core/src/rules/mod.rs:21-55`, `sym-core/src/eval/env.rs:636-646`
  - **Action Type:** CODE_FIX
  - **Defect:** `DomainMode`, `RadExpandMode`, `LogExpandMode`, and `TrigInversesMode` are defined twice (once in `sym-core/src/rules/mod.rs` under `#[cfg(feature = "egraph")]`, and again in `sym-core/src/simp/mod.rs`). Worse, `eval::Env` does not store `domain`, `radexpand`, `logexpand`, or `triginverses` fields, and `Env::simp_ctx()` uses `..SimpContext::default()`, silently ignoring Maxima assignments like `domain: complex`, `radexpand: all`, `radexpand: false`, and `logexpand: super` across `rtest_great.mac`, `rtest_sqrt.mac`, `rtest_log.mac`, and `rtest_power.mac`.
  - **Target State:** Consolidate `DomainMode`, `RadExpandMode`, `LogExpandMode`, and `TrigInversesMode` as a single canonical definition in `sym-core/src/simp/mod.rs` (always compiled) and re-export them from `sym-core/src/rules/mod.rs`. Add `domain`, `radexpand`, `logexpand`, and `triginverses` fields to `eval::Env`, handle assignments/reads/`reset(...)` in `Env::set_var`/`get_var`/`reset`, and populate all four in `Env::simp_ctx()`.

- **[HIGH-002] Missing `listarith` List-Threading on Math Builtins in `sym-core/src/eval/builtins.rs`**
  - **Reference:** REQ-F03 (`rtest_sqrt.mac:19-26`, `rtest_log.mac`, `rtest_power.mac`)
  - **Location:** `sym-core/src/eval/builtins.rs:1200-1375`
  - **Action Type:** CODE_FIX
  - **Defect:** While `eval_binary` (`control.rs:1123`) threads binary operators over `Value::List`, unary and binary math builtins (`sqrt`, `log`, `ln`, `exp`, `abs`, `sin`, `cos`, `tan`, `sinh`, `cosh`, `tanh`, `asin`, `acos`, `atan`, `atan2`, `signum`, `floor`, `ceiling`, `round`, `truncate`, `polarform`, `rectform`, `conjugate`, `cabs`, `carg`) do not distribute over `Value::List` arguments when `env.listarith` is `true` (Maxima's `distribute_over` property). Calls like `sqrt([0, 0.0, 0.0b0])`, `sqrt([-1, -1.0, -1.0b0])`, and `log([exp(1), exp(2)])` fail to distribute.
  - **Target State:** Add a `distribute_over_list` helper in `sym-core/src/eval/builtins.rs` for all `distribute_over`-enabled math builtins so `f([a, b, ...])` maps elementwise to `[f(a), f(b), ...]` when `env.listarith` is `true`.

- **[HIGH-003] 27 Production `.unwrap()` Calls Across `maxima-web/src/service.rs` and `sym-core/src/eval/`**
  - **Reference:** ADR-0008, Rust Panic & Error Safety
  - **Location:** `maxima-web/src/service.rs:1095,1099,1321,1731,1792,1839,1841,1860,1862,1865`; `sym-core/src/eval/builtins.rs:914,1805,1809,1815,1819`; `sym-core/src/eval/control.rs:159,923,960,978`; `sym-core/src/eval/nset.rs:243,256`; `sym-core/src/eval/parser.rs:322,334,581,718,730,733`
  - **Action Type:** CODE_FIX
  - **Defect:** Production code uses `.unwrap()` in 10 JSON serialization sites in `maxima-web/src/service.rs` and 17 sites in `sym-core/src/eval/` (e.g., `s.parse::<i64>().unwrap()` at `control.rs:159`, `items.pop().unwrap()` at `parser.rs:322,334,581`, `self.rest().chars().next().unwrap()` at `parser.rs:730,733`, `args.last().unwrap()` at `builtins.rs:914`). Any invariant drift converts a recoverable error into a panic.
  - **Target State:** Replace all 10 `serde_json::to_value(...).unwrap()` calls in `maxima-web/src/service.rs` with `.unwrap_or(serde_json::Value::Null)` or `map_err(...)` error propagation, and replace all 17 `.unwrap()` calls in `sym-core/src/eval/` with pattern matching (`if let Some(...)`, `let Some(...) = ... else { return Err(...) }`, or `try_fold` / `collect::<Result<_, _>>()`).

- **[HIGH-004] Incomplete Phase F01 WebUI P6 `OPERATIONS` Catalog (`gamma_incomplete`, `binomial`, `specfn`)**
  - **Reference:** REQ-F01 (`docs/instructions/further_plan-01.md` §4.4)
  - **Location:** `maxima-web/src/service.rs:395-975`
  - **Action Type:** CODE_FIX
  - **Defect:** `further_plan-01.md` §4.4 required wiring `sum`, `product`, `subst`, `divide`, `algsys`, `gamma_incomplete`, `binomial`, and `specfn` into `OPERATIONS` and `compute()` in `maxima-web/src/service.rs`. While `sum`, `product`, `subst`, `divide`, and `algsys` were added, `gamma_incomplete`, `binomial`, and `specfn` are absent from `OPERATIONS` (only appearing in the function composer palette at lines 4199–4203).
  - **Target State:** Add `gamma_incomplete`, `binomial`, and `specfn` `Operation` entries (with `notation_latex`, `short_code`, and typed `ParamSpec` schemas) to `OPERATIONS` in `maxima-web/src/service.rs`, wire their `compute()` dispatch arms with dynamic verification, and add E2E tests in `tests/integration/webui_e2e.rs`.

- **[HIGH-005] Duplicate Maxima Parser in `sym-core/src/eval/parser.rs` Lacking `is_cancelled()` Polling**
  - **Reference:** REQ-F02 (`docs/instructions/further_plan-02.md` §2), ADR-0014
  - **Location:** `sym-core/src/eval/parser.rs:1-877`
  - **Action Type:** CODE_FIX
  - **Defect:** Rather than extending `sym-core/src/parser/maxima.rs`, Phase F02 introduced a separate hand-written parser in `sym-core/src/eval/parser.rs` (877 LOC) that never polls `crate::cancel::is_cancelled()` inside its tokenization or expression parsing loops (`skip_ws`, `parse_delimited_list`, `parse_primary`). Large pathological inputs can bypass cooperative timeout cancellation during parsing.
  - **Target State:** Poll `crate::cancel::is_cancelled()` at the top of `Parser::enter_depth()` and inside `parse_delimited_list` / `parse_compound` loops, returning `Err(ParseError::Cancelled)` (or mapped `EvalError::Cancelled`). Document the statement-parser vs. expression-parser split in ADR-0015.

---

### MEDIUM

- **[MEDIUM-001] `validate_session_context` Does Not Enforce ADR-0014's 64 KB Serialized Payload Cap**
  - **Reference:** ADR-0014 (`docs/adr/0014-cooperative-cancellation-and-stateless-web-sessions.md` Decision §2)
  - **Location:** `maxima-web/src/service.rs:2964-3018`
  - **Action Type:** CODE_FIX
  - **Defect:** `validate_session_context` checks per-collection counts (`32` bindings, `64` outputs, `64` facts) and per-entry length (`2048` bytes), which permits a single `session_context` up to `(32 + 64 + 64) * 2048 ≈ 328 KB` — more than 5× ADR-0014's 64 KB serialized JSON cap.
  - **Target State:** Add `const MAX_SESSION_BYTES: usize = 65_536;` and verify `serde_json::to_vec(ctx).map(|v| v.len()).unwrap_or(usize::MAX) <= MAX_SESSION_BYTES` inside `validate_session_context`, returning a 400 error when exceeded.

- **[MEDIUM-002] Missing Cooperative Cancellation Check in `sym-core/src/simp/great.rs`**
  - **Reference:** ADR-0014 (`docs/adr/0014-cooperative-cancellation-and-stateless-web-sessions.md`)
  - **Location:** `sym-core/src/simp/great.rs:253-382`
  - **Action Type:** CODE_FIX
  - **Defect:** `cmp_great_inner` recursively sorts flattened sums and products (`ta.sort_by(...)`, `fa.sort_by(...)`) up to depth 256 without checking `crate::cancel::is_cancelled()`. Deeply nested canonicalization calls cannot abort promptly on timeout.
  - **Target State:** Add `if depth > 256 || crate::cancel::is_cancelled() { return Ordering::Equal; }` at the top of `cmp_great_inner` (`sym-core/src/simp/great.rs:254`).

- **[MEDIUM-003] Dead Code (`#[allow(dead_code)]`) and Production `unreachable!()` Branches**
  - **Reference:** Rust Correctness & Completeness Audit Dimension §1 & §3
  - **Location:** `sym-core/src/eval/builtins.rs:691,1209,1238,1323,1392,1905`; `sym-core/src/eval/control.rs:1062`; `sym-macros/src/parse_sym_fn.rs:195,241`
  - **Action Type:** CODE_FIX
  - **Defect:** `sym-core/src/eval/builtins.rs:1905` leaves unused helper `#[allow(dead_code)] fn expr_to_i64`. Additionally, 6 match arms in `sym-core/src/eval/` and 2 in `sym-macros/src/parse_sym_fn.rs` use `_ => unreachable!()` across string-matched dispatch blocks, creating latent panic surfaces if outer match arm lists are edited.
  - **Target State:** Remove dead `expr_to_i64` in `sym-core/src/eval/builtins.rs:1904-1911`. Replace string-dispatch `_ => unreachable!()` arms in `eval/builtins.rs` and `eval/control.rs` with `Err(EvalError::Unsupported(format!("unhandled op: {name}")))` (or typed enums).

- **[MEDIUM-004] `README.md` Feature Matrix and Roadmap Drift Violates ADR-0012 Truthful Capability Reporting**
  - **Reference:** ADR-0012 (`docs/adr/0012-tri-state-symbolic-outcomes-and-verification-honesty.md` Decision §5)
  - **Location:** `README.md:9-197`
  - **Action Type:** ADR_UPDATE
  - **Defect:** `README.md` still reports "Phase 53 Complete" without reflecting the F01–F03 Post-P5 roadmap status (and G-F03 incomplete state), and its Cargo Features table (lines 180–194) lists only 9 features instead of the 21 active features in `sym-core/Cargo.toml` (`poly`, `integrate`, `series`, `limit`, `solve`, `cas`, `bfloat`, `matrix`, `complex`, `specfn`, `transform`, `assume`, `pattern`, `eval`).
  - **Target State:** Update `README.md` Cargo Features table to match `sym-core/Cargo.toml` and `maxima-rs/Cargo.toml` 1:1, and add an honest Post-P5 Parity status note referencing `docs/audits/PARITY_SCOREBOARD.md` (marking F03 as `◐ Partial` until `G-F03` passes).

---

### LOW

- **[LOW-001] `maxima-rs/src/prelude.rs` Omits Re-Exports for `simp`, `pattern`, and `eval`**
  - **Reference:** REQ-F02, REQ-F03, `README.md` Facade Crate Contract
  - **Location:** `maxima-rs/src/prelude.rs:1-92`
  - **Action Type:** CODE_FIX
  - **Defect:** `sym-core/src/lib.rs` exports `simp`, `pattern`, and `eval::{EvalError, Session, Value}`, but `maxima-rs/src/prelude.rs` does not re-export `simp::{simp, simp_with_ctx, SimpContext, orderlessp, ordergreatp, sqrtdenest}`, `pattern::{PatternEngine, MatchEnv, MatchPred}`, or `eval::{Session, Value, EvalError}`.
  - **Target State:** Add feature-gated re-exports for `simp` (always), `pattern` (`#[cfg(feature = "pattern")]`), and `eval` (`#[cfg(feature = "eval")]`) in `maxima-rs/src/prelude.rs`.

- **[LOW-002] Missing Invariant & Regression Tests for `PatternEngine` Eval Hooks, `SimpFlags` Propagation, and 64 KB Session Cap**
  - **Reference:** ADR-0013, ADR-0014, REQ-F03
  - **Location:** `tests/integration/web_hardening.rs`, `tests/integration/golden_parity.rs`
  - **Action Type:** ADD_TEST
  - **Defect:** No integration test verifies (a) `tellsimp`/`tellsimpafter`/`defrule`/`defmatch` execution end-to-end through `eval::Session`, (b) `domain: complex` / `radexpand: all` / `logexpand: super` propagating from `eval::Session` into `simp_with_ctx`, or (c) `maxima-web` rejecting a `> 64 KB` `session_context` with HTTP 400.
  - **Target State:** Add dedicated invariant tests covering all three behaviors in `tests/integration/web_hardening.rs` and `sym-core/src/eval/` unit tests.

---

## 4. Execution Plan for Pass 2

Execute batches strictly in dependency order:

- [ ] **Batch 1 — Cargo Feature Matrix & Shared Core Types (`CRITICAL-001`, `HIGH-001`, `LOW-001`)**
  - Add `pattern` and `eval` features to `maxima-rs/Cargo.toml` and `full`.
  - Consolidate `DomainMode`, `RadExpandMode`, `LogExpandMode`, and `TrigInversesMode` in `sym-core/src/simp/mod.rs` and re-export in `sym-core/src/rules/mod.rs`.
  - Add `domain`, `radexpand`, `logexpand`, `triginverses` to `eval::Env` and `Env::simp_ctx()`.
  - Add `simp`, `pattern`, `eval` re-exports to `maxima-rs/src/prelude.rs`.
- [ ] **Batch 2 — Evaluator Simplification, List-Threading & Pattern Execution (`CRITICAL-003`, `CRITICAL-004`, `HIGH-002`)**
  - Wire `simp_with_ctx` and singular power errors (`0^0`, `0^(-a)`) into `eval_binary` and `eval_neg` in `sym-core/src/eval/control.rs`.
  - Add `distribute_over_list` (`listarith`) to unary/binary math builtins in `sym-core/src/eval/builtins.rs`.
  - Wire `PatternEngine` (`tellsimp`, `tellsimpafter`, `defrule`, `defmatch`, `Value`-level matching/replacements) into `sym-core/src/eval/control.rs` and `sym-core/src/pattern/rules.rs`.
- [ ] **Batch 3 — Safety, Cancellation & WebUI Hardening (`HIGH-003`, `HIGH-004`, `HIGH-005`, `MEDIUM-001`, `MEDIUM-002`, `MEDIUM-003`)**
  - Remove all 27 production `.unwrap()` calls in `maxima-web/src/service.rs` and `sym-core/src/eval/`.
  - Remove `#[allow(dead_code)] fn expr_to_i64` and replace string-dispatch `unreachable!()` arms.
  - Add `is_cancelled()` polling in `sym-core/src/eval/parser.rs` and `sym-core/src/simp/great.rs:254`.
  - Enforce `MAX_SESSION_BYTES = 65_536` in `maxima-web/src/service.rs:2970`.
  - Add `gamma_incomplete`, `binomial`, and `specfn` to `OPERATIONS` in `maxima-web/src/service.rs`.
- [ ] **Batch 4 — Harness Unification & Gate `G-F03` Closure (`CRITICAL-002`, Section 5 below)**
  - Execute the exact `G-F03` suite remediation steps in Section 5.
  - Switch `golden_upstream_mac_parity_scoreboard` to `run_eval_suite` (with F02 + F03 suites) and add `phase_f03_parity_gates`.
  - Regenerate `docs/audits/PARITY_SCOREBOARD.md`.
- [ ] **Batch 5 — Invariant Tests & ADR/Doc Reconciliation (`CRITICAL-005`, `MEDIUM-004`, `LOW-002`)**
  - Author `docs/adr/0015-pure-rust-maxima-eval-runtime.md`, update `GLOSSARY.md` and `README.md`.
  - Add invariant tests for `PatternEngine` eval hooks, `SimpFlags` propagation, and 64 KB `session_context` rejection.

---

## 5. Clear Instructions for Passing Gate `G-F03`

### Diagnosis From Antigravity Log & Scoreboard

The Antigravity run (`eb7db216-f333-4d16-ac22-6e55d392b88f.db`, Steps 125–138) implemented `sym-core/src/simp/` and `sym-core/src/pattern/` and wired them partially into `sym-core/src/eval/builtins.rs`, **but never switched `golden_upstream_mac_parity_scoreboard` off legacy `run_mac_suite` (`MacSession`) and never wired `simp_with_ctx` or `PatternEngine` into `eval/control.rs`**. As a result, all 7 `G-F03` suites missed their targets:

| Suite | Current Total Pass Rate | `G-F03` Target | Primary Blockers |
| :--- | ---: | ---: | :--- |
| `rtest_trig.mac` | 51.3% | >= 85% | Legacy runner; `complexfloatp`/loops/reciprocal trig; `halfangles` complex sign |
| `rtest_abs.mac` | 51.9% | >= 75% | Legacy runner; `abs(inf/minf/infinity/und/ind/%phi/%i/1+%i)` not reaching `simp_abs` |
| `rtest_atan2.mac` | 43.0% | >= 80% | Legacy runner; `errcatch(atan2(0,0))`, `atan2(0/zeroa/zerob, ±inf/minf)`, `makelist` |
| `rtest_sqrt.mac` | 15.8% | >= 70% | Legacy runner; 169 `fn:closeto` user-fn calls; `sqrt([...])` listarith; `domain`/`radexpand` |
| `rtest_sqdnst.mac` | 7.7% | >= 85% | Legacy runner: 12/13 pairs rejected as `fn:sqrtdenest` despite `simp::sqrtdenest` existing |
| `rtest_rules.mac` | 5.0% | >= 65% | Legacy runner + `PatternEngine` never executed in `eval/control.rs` (`tellsimp`/`defrule`/`defmatch`) |
| `rtest_great.mac` | 22.6% | >= 90% | Legacy runner: `orderlessp`, `sort`, `cardinality`, `domain: complex`, `eval_binary` unsimplified |

### Step-by-Step Remediation Instructions (Execute in Exact Order)

#### Step 1: Wire `eval_binary` and `eval_neg` to `simp_with_ctx` (`sym-core/src/eval/control.rs`)
1. In `eval_binary` (`sym-core/src/eval/control.rs:1164-1207`):
   - Before constructing `Expr::pow(le, re)`, check for `le == Expr::int(0)`:
     - If `re == Expr::int(0)` (or `0.0` / `0.0b0`), return `Err(EvalError::Runtime("0^0 is undefined".into()))`.
     - If `crate::simp::power::expr_sign(&re, &env.simp_ctx()) < 0` or `re` is purely imaginary (`%i * ...`), return `Err(EvalError::Runtime("0 to negative/imaginary power is undefined".into()))`.
   - At line 1206, when `env.simp` is `true`, return:
     ```rust
     let out = if env.simp {
         crate::simp::simp_with_ctx(&expr, &env.simp_ctx())
     } else {
         expr
     };
     Ok(Value::Expr(out))
     ```
2. In `eval_neg` (`sym-core/src/eval/control.rs`), pass `env: &Env` and simplify `Expr::neg(e)` via `crate::simp::simp_with_ctx` when `env.simp` is `true`.

#### Step 2: Propagate `domain`, `radexpand`, `logexpand`, `triginverses` in `eval::Env` (`sym-core/src/eval/env.rs`)
1. Add fields to `Env`:
   ```rust
   pub domain: crate::simp::DomainMode,
   pub radexpand: crate::simp::RadExpandMode,
   pub logexpand: crate::simp::LogExpandMode,
   pub triginverses: crate::simp::TrigInversesMode,
   ```
2. Wire reads (`get_var`), writes (`set_var`), and `reset(...)` for `"domain"` (`real` | `complex`), `"radexpand"` (`true` | `all` | `false`), `"logexpand"` (`true` | `all` | `super` | `false`), and `"triginverses"` (`true` | `all` | `false`).
3. Populate all four fields inside `Env::simp_ctx()` (`sym-core/src/eval/env.rs:637-646`) instead of relying on `..SimpContext::default()`.

#### Step 3: Add `distribute_over` (`listarith`) to Math Builtins (`sym-core/src/eval/builtins.rs`)
1. At the start of the unary math arm (`sin`, `cos`, `tan`, `exp`, `ln`, `log`, `sqrt`, `sinh`, `cosh`, `tanh`, `asin`, `acos`, `atan`, `abs`, `signum`, `floor`, `ceiling`, `round`, `truncate`, `sqrtdenest`, `polarform`, `rectform`, `conjugate`, `cabs`, `carg`):
   ```rust
   if env.listarith && args.len() == 1 && matches!(&args[0], Value::List(_)) {
       if let Value::List(items) = &args[0] {
           let mut out = Vec::with_capacity(items.len());
           for item in items {
               out.push(call_builtin(env, name, vec![item.clone()])?);
           }
           return Ok(Value::List(out));
       }
   }
   ```
2. Apply the same list-threading for `atan2(y, x)` when either argument is `Value::List`.

#### Step 4: Execute `PatternEngine` Rules in `eval/control.rs` (`rtest_rules.mac >= 65%`)
1. Extend `RuleDef` / `PatternEngine` (or add a `ValueRule` table alongside `PatternEngine`) so patterns and replacements can represent both `Expr` and `Value` (`Value::Call`, `Value::Bool`, `Value::List`, `Value::Symbol`).
2. Add two methods on `PatternEngine`:
   - `pub fn apply_tellsimp(&self, val: &Value) -> Value` — applies rules in `tellsimp_order` to fixed point (bounded to 64 iterations + `is_cancelled()`).
   - `pub fn apply_tellsimpafter(&self, val: &Value) -> Value` — applies rules in `tellsimpafter_order` to fixed point (bounded to 64 iterations + `is_cancelled()`).
   - `pub fn call_named_rule(&self, name: &str, arg: &Value) -> Option<Value>` — if `name` is a `DefRule`, returns `replacement` with bindings substituted on match or `Value::Bool(false)` on mismatch; if `DefMatch`, returns `Value::List([var = val, ...])` on match or `Value::Bool(false)` on mismatch.
3. In `sym-core/src/eval/control.rs:482` (`Stmt::Call`):
   - If `env.pattern.rules.contains_key(name)` and `args.len() == 1`, dispatch to `env.pattern.call_named_rule(name, &args[0])`.
   - Before builtin/fallback simplification of a `Stmt::Call`, apply `tellsimp` rules; after simplification, apply `tellsimpafter` rules.
4. Ensure `tellsimp`/`tellsimpafter`/`defrule`/`defmatch` in `eval/builtins.rs:113-177` do not reject non-`Expr` targets like `foo1(x)` or `Value::Bool(true/false)` replacements, and return the Maxima-expected rule name list (e.g., `[foo1rule1, false]` / `[r1]`).

#### Step 5: Close Remaining Per-Suite Gaps in `sym-core/src/simp/`
1. **`rtest_trig.mac` (`>= 85%`):**
   - Verify `halfangle_trig_sign` in `sym-core/src/simp/trig.rs` matches `References/maxima-5.50.0/src/halfangle.lisp` for complex arguments `sin((2*%pi + %i*y)/2)` and `sinh(x/2) = abs(x)/x * sqrt((cosh(x)-1)/2)`.
   - Ensure `eval/builtins.rs` supports floating-point complex evaluation for `rectform(sin(1.2 + %i))` and `floatp` (`?floatp`) used by `complexfloatp` at the top of `rtest_trig.mac`.
2. **`rtest_atan2.mac` (`>= 80%`):**
   - Verify `simp_atan2` in `sym-core/src/simp/power.rs:363` handles `atan2(0, 0) -> Err(...)`, `atan2(0|zeroa|zerob, inf) -> 0`, `atan2(0|zeroa, -inf|minf) -> %pi`, `atan2(zerob, -inf|minf) -> -%pi`, and `atan2(y, x)` quadrant reduction under `Assumptions`.
3. **`rtest_abs.mac` (`>= 75%`):**
   - `simp_abs` (`sym-core/src/simp/power.rs:267`) already handles `inf`, `minf`, `infinity`, `und`, `ind`, `%phi`, `%i`, `a + %i*b`, and `Assumptions`; verify `abs(x^2) -> x^2` when `domain == Real` and `x` is real, and `abs(bfloat)` / `abs(float)` preserves numeric type.
4. **`rtest_sqrt.mac` (`>= 70%`) & `rtest_sqdnst.mac` (`>= 85%`):**
   - In `eval/builtins.rs`, ensure `bfloat(expr)` evaluates numeric constants and elementary functions using `sym-core/src/bfloat.rs` so `rtest_sqrt.mac`'s `closeto(a, b, tol)` helper passes its 169 pairs.
   - Verify `sqrtdenest` handles all 12 pairs in `rtest_sqdnst.mac` including `(19601 - 13860*sqrt(2))^(7/4)` and nested `sqrtdenest(sqrtdenest(...))`.
5. **`rtest_great.mac` (`>= 90%`):**
   - Ensure `expand(expr, 0, 0)` (3-argument `expand(e, expop, expon)` in `eval/builtins.rs`) resimplifies without expanding sums, and `contexts` returns `Value::List([Symbol("initial"), Symbol("global")])`.

#### Step 6: Wire `phase_f03_parity_gates` & Unified `golden_upstream_mac_parity_scoreboard` (`tests/integration/golden_parity.rs`)
1. Add `#[test] fn phase_f03_parity_gates()` in `tests/integration/golden_parity.rs` running the 11 F03 suites through `run_eval_suite(&dir.join(name))` and asserting:
   - `rtest_trig.mac` Total >= 85.0%
   - `rtest_abs.mac` Total >= 75.0%
   - `rtest_atan2.mac` Total >= 80.0%
   - `rtest_sqrt.mac` Total >= 70.0%
   - `rtest_sqdnst.mac` Total >= 85.0%
   - `rtest_rules.mac` Total >= 65.0%
   - `rtest_great.mac` Total >= 90.0%
2. Update `golden_upstream_mac_parity_scoreboard` (`tests/integration/golden_parity.rs:2314`) to dispatch F02 and F03 suites through `run_eval_suite(&p)` (and include the 7 F02 suites: `rtest1a.mac`, `rtest2.mac`, `rtest_boolean.mac`, `rtest_everysome.mac`, `rtest_map.mac`, `rtest_mset.mac`, `rtestnset.mac`) while verifying zero regressions on baseline suites.

#### Step 7: Gate `G-F03` Verification Commands (All Must Exit `0`)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --no-default-features
cargo build -p maxima-rs --no-default-features --features pattern
cargo build -p maxima-rs --no-default-features --features eval
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture
cargo test --test golden_parity phase_p4_parity_gates -- --nocapture
cargo test --test golden_parity phase_p5_parity_gates -- --nocapture
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
cargo test --workspace --all-features
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```
