# maxima-rs — Exhaustive Repository Audit & Pass 2 Correction Plan

**Audit basis:** `maxima-rs.zip` as supplied in this conversation; Antigravity conversation database `eb7db216-f333-4d16-ac22-6e55d392b88f.db`.

**Repository snapshot:** commit `4636e12` (`feat: implement F01-F03 ...`) as represented by the archive.

**Audit scope:** workspace manifests and feature graph; `AGENTS.md`, `README.md`, `GLOSSARY.md`; all 14 files in `docs/adr/`; phase instructions and parity roadmap; public crate exports and web entry points; F03 simplifier, evaluator and pattern engine; golden harness, scoreboard and provenance tests; relevant compute isolation and session-context code.

**Verification limitation:** this audit environment has Node.js and Python but no `rustc` or `cargo` executable. Rust compilation, Clippy and Rust test commands therefore could not be independently re-run here. Antigravity's recorded command results are reported as transcript claims, not as independently verified results. The JavaScript syntax check and CSS class verification were run in this environment and passed.

## 1. Executive Summary

**Readiness verdict: FAIL — F03 is not gate-complete.**

**Provisional alignment score: 55/100.** This is a static source-alignment estimate, not a test-derived quality score. The repository has the expected workspace shape, major architectural components and many of the accepted ADR patterns. It does not currently prove F03 parity: the scoreboard exercises the legacy `MacSession` path, the explicit `G-F03` threshold test is absent, and the new evaluator/pattern/simplifier path has material semantic and cancellation gaps.

### Top 3 systemic risks

1. **The reported F03 parity numbers do not measure the F03 implementation.** `golden_upstream_mac_parity_scoreboard` routes every suite through `run_mac_suite`, which evaluates with `MacSession` and `parse_maxima_cas`. The newer `run_eval_suite` uses `sym_core::eval::Session`, but it is currently used by the F02 gate only. The current F03 scoreboard therefore cannot establish whether the new `Session`-based F03 work meets its targets.
2. **F03 semantics are only partially integrated.** Normal evaluator arithmetic constructs AST nodes without applying the canonical `simp` pass; `Env::simp_ctx` does not carry the `domain`, `radexpand`, `logexpand` or `triginverses` modes; `tellsimp` registrations are not consumed by simplification; `defmatch` is stored but not callable; and custom `matchdeclare` predicates are reduced to `false`.
3. **The public feature contract and architectural record are out of sync.** `sym-core` has `pattern` and `eval`, but `maxima-rs` does not forward them or include them in `full`, while CI asks Cargo to build those missing facade features. The plan also explicitly required ADR-0015 before introducing dynamic evaluator parity, but ADR-0015 is absent and `GLOSSARY.md` still defines the old, narrower parity scope.

### What is already confirmed

- Workspace members are `sym-core`, `sym-macros`, `maxima-rs`, `tests` (package `maxima-tests`) and `maxima-web`.
- The archive contains ADR-0001 through ADR-0014; there is no ADR-0015.
- The Antigravity trace records 4,661 golden pairs, 1,245 passes (26.7% Total Pass Rate; 68.1% Supported Pass Rate) and explicitly reports that all seven F03 thresholds are below target.
- The published F03 rows are: `rtest_trig` 51.3% vs 85%; `rtest_abs` 51.9% vs 75%; `rtest_atan2` 43.0% vs 80%; `rtest_sqrt` 15.8% vs 70%; `rtest_sqdnst` 7.7% vs 85%; `rtest_rules` 5.0% vs 65%; `rtest_great` 22.6% vs 90%. **These figures are not a valid measurement of the new F03 evaluator until the runner mismatch is corrected.**
- The current code has F03 modules and builtins, but the presence of a function or builtin is not evidence that it is reached by the test harness or integrated into ordinary expression evaluation.
- JavaScript syntax validation passed: `node --check` for all `maxima-web/static/js/*.js`.
- CSS class verification passed: `Missing count: 0` from `scripts/verify_css_classes.py`.

### Requirement ID convention used in this report

The source phase card does not assign formal `REQ-XXX` identifiers. To make the findings machine-referenceable, this report uses **audit aliases**:

- `REQ-F03-01` = `docs/instructions/further_plan-03.md`, §4.1 (canonical ordering).
- `REQ-F03-02` = the same file, §4.2 (canonical simplifier, flags, power/log/abs/numeric operations and denesting).
- `REQ-F03-03` = the same file, §4.3 (trigonometric and hyperbolic simplification).
- `REQ-F03-04` = the same file, §4.4 (user pattern matching and rule application).
- `REQ-G-F03` = the same file, §5 (seven Total Pass Rate thresholds and zero regressions).
- `REQ-PLAN-3.2`, `REQ-PLAN-3.3`, `REQ-PLAN-3.4.x` = the corresponding sections in `docs/instructions/complete_1to1_parity_plan.md`.

These are labels for the execution agent; they are not claimed to be IDs already present in the repository.

### Workspace and API map

| Crate | Role and key dependencies | Audit notes |
|---|---|---|
| `sym-core` | Foundational AST, rational arithmetic, parsers, e-graph rules, procedural CAS modules, `simp`, `pattern`, `eval`; default feature is `full`. | `full` currently enables 21 features, including `pattern` and `eval`. |
| `sym-macros` | Proc-macro crate; depends on `sym-core` with `diff`, `egraph`, `cse`, `codegen`. | Build-time macro path remains separated from runtime evaluator. |
| `maxima-rs` | Public facade; depends on `sym-core` with `default-features = false`; optional `sym-macros`. | `full` and explicit feature map omit `pattern` and `eval`. |
| `tests` / `maxima-tests` | Integration and property tests; depends on `maxima-rs` `full` **and directly on `sym-core` `full`**. | Direct `sym-core` dependency can mask a missing facade feature. |
| `maxima-web` | Axum web server; depends on `maxima-rs` `full`, `tokio`, serde, `rust-embed`, CLI/TOML config. | Its current `full` façade dependency does not enable the absent evaluator/pattern features. |

Main public/API path: `sym_core::lib` conditionally exports `pattern` and `eval`; `maxima_rs::lib` re-exports `sym_core`; `maxima_rs::prelude` exposes the existing CAS and parsing operations but has no explicit `Session`/`Value` prelude export. Web entry point is `maxima-web/src/main.rs`; routes are built in `maxima-web/src/app.rs` (`/api/health`, `/api/operations`, `/api/rules`, `/api/functions`, `/api/compute`, `/api/parse`). Golden integration tests live in `tests/integration/golden_parity.rs`.

## 2. Traceability Matrix

| Doc/ADR ID | Summary | Status | Evidence (File:Line) | Notes |
|---|---|---|---|---|
| `AGENTS.md` / workspace contract | Rust 2024, MSRV 1.88, five workspace members, standalone feature builds, golden gates and architectural invariants. | Partial | `Cargo.toml:1-9`; `AGENTS.md:17-25,48-78,81-105` | Workspace shape matches, but AGENTS still documents 19 core features and omits `pattern`/`eval` at `AGENTS.md:20-24`; façade feature forwarding is incomplete. |
| `README.md` | Project capabilities and completed phase status. | Partial | `README.md:56-92`; `docs/audits/PARITY_SCOREBOARD.md:5-28` | README still says Phase 53 is a 927-case golden harness; current scoreboard has 4,661 pairs and F01-F03 work is not reflected in the phase table. |
| `REQ-PLAN-3.2` | Dynamic evaluator scope expansion must be ratified through ADR-0015 and glossary update. | Violated | `docs/instructions/complete_1to1_parity_plan.md:110-114`; `GLOSSARY.md:171-173` | ADR-0015 is absent. Glossary still defines parity as excluding `meval`, while `sym-core/src/eval/` implements the evaluator/dynamic-scoping runtime. |
| `REQ-PLAN-3.3` | Feature additions mirrored into core, façade, `full` and CI. | Violated | `sym-core/Cargo.toml:7-30`; `maxima-rs/Cargo.toml:11-33`; `.github/workflows/ci.yml:71-107` | Core has `pattern`/`eval`; façade feature map does not; CI invokes both features against `maxima-rs`. `pattern` also has no declared `parser`/`assume` feature dependencies although the plan lists them. |
| `REQ-PLAN-3.4.1` / ADR-0005/0006 | Preserve hybrid e-graph/procedural-CAS boundary. | Compliant | `sym-core/src/lib.rs:28-119`; `sym-core/src/rules/`; `sym-core/src/simp/`; `sym-core/src/pattern/` | E-graph and procedural modules are separated. The new evaluator/simplifier must remain procedural rather than being moved into the e-graph. |
| `REQ-PLAN-3.4.2` / ADR-0005 | New e-graph rules require exact Maxima source provenance. | Partial | `tests/integration/maxima_coverage.rs:5-52`; `sym-core/src/provenance.rs` | Test checks non-empty registry, known source files, non-empty metadata and a minimum of 92 rules. It does not compare a complete expected upstream identity set, so it does not by itself prove 1:1 coverage. |
| `REQ-PLAN-3.4.3` / ADR-0013 | Domain/branch-cut soundness and structured simplification flags. | Violated | `docs/adr/0013-egraph-soundness-and-simp-flags.md:11-24`; `sym-core/src/simp/mod.rs:137-145`; `sym-core/src/eval/env.rs:287-319,636-646` | `exp(ln(0))` becomes `0`; evaluator does not propagate required flag values into `SimpContext`. |
| `REQ-PLAN-3.4.4` / ADR-0012 | Tri-state outcomes and no fabricated verification. | Partial | `sym-core/src/eval/control.rs:17-35`; `docs/adr/0012-tri-state-symbolic-outcomes-and-verification-honesty.md:11-16` | Evaluator has typed errors including `Unsupported`, `Cancelled` and `RecursionLimit`. No literal `verified: Some(true)` assignment was found in the scanned `sym-core/src` and `maxima-web/src`; simplifier/pattern cancellation can nevertheless be hidden as a successful unchanged/partial expression. |
| `REQ-PLAN-3.4.5` / ADR-0009/0010/0011 | Pure-Rust exact math, first-class complex atom, bfloat and scoped assumptions. | Partial | `Cargo.toml:11-26`; `sym-core/src/expr.rs`; `sym-core/src/assume/`; `sym-core/src/bfloat/`; `sym-core/src/matrix/` | The key module/dependency choices are present. ADR-0009 parity scope conflicts with the newly added dynamic evaluator until ADR-0015 exists. |
| `REQ-PLAN-3.4.6` / ADR-0014 | Cooperative cancellation, 256 recursion guard, dedicated 8 MB workers and stateless session context capped at 64 KB. | Partial | `sym-core/src/eval/control.rs:39-50`; `sym-core/src/simp/mod.rs:108-111`; `sym-core/src/pattern/rules.rs:452-486`; `maxima-web/src/app.rs:155-205`; `maxima-web/src/service.rs:2964-3018` | Worker stack, timeout and owned semaphore lifetime match the decision. New simplifier/pattern traversals hide or ignore cancellation; aggregate 64 KB session-context bound is not enforced independently of configurable request-body size. |
| `REQ-PLAN-3.4.7` / ADR-0007 | Offline-first WebUI, embedded assets, XSS/CSP controls and typed API dispatch. | Compliant (static checks) | `maxima-web/src/app.rs:43-64,67-75`; `.github/workflows/ci.yml:109-120` | Current JS syntax and CSS class checks passed in this audit environment. This does not replace the unavailable Rust workspace build. |
| `REQ-PLAN-3.4.8` | Unary-minus precedence and feature isolation. | Partial | `tests/integration/golden_parity.rs`; `.github/workflows/ci.yml:71-107`; `maxima-rs/Cargo.toml:11-33` | Existing parser tests cover precedence; `pattern`/`eval` facade builds are inconsistent with CI's requested matrix. |
| ADR-0001 | Use `egg` equality saturation rather than direct Lisp port; bounded saturation. | Compliant (architecture) | `Cargo.toml:11-16`; `sym-core/src/rules/`; `sym-core/src/saturate.rs` | `egg` is a workspace dependency and e-graph implementation is in the designated rule/saturation modules. |
| ADR-0002 | Configurable fast-math behavior with real-number default. | Partial | `sym-core/src/rules/mod.rs`; `sym-core/src/rules/`; `docs/adr/0002-configurable-fast-math-default.md` | E-graph configuration exists, but evaluator-side `SimpContext` configuration is not fully sourced from its session flags (see HIGH-002). |
| ADR-0003 | Original hand-curated rule selection. | Compliant (superseded) | `docs/adr/0003-hand-curated-rewrite-rules.md:3`; `docs/adr/0005-systematic-maxima-rule-coverage.md:3-5` | Explicitly superseded by ADR-0005; do not reintroduce the old selection approach. |
| ADR-0004 | Exact rational constants. | Compliant | `Cargo.toml:13-15`; `sym-core/src/rational.rs`; `sym-core/src/expr.rs` | `num-rational`/`num-bigint` types are used in the expression and simplification paths. |
| ADR-0005 | Systematic Maxima source-backed rewrite coverage. | Partial | `docs/adr/0005-systematic-maxima-rule-coverage.md:1-5`; `tests/integration/maxima_coverage.rs:5-52` | Provenance metadata and minimum count test exist; exact full upstream identity coverage is not asserted by this test. |
| ADR-0006 | Hybrid e-graph and procedural CAS boundary. | Compliant | `docs/adr/0006-hybrid-egraph-and-procedural-cas.md`; `sym-core/src/lib.rs:28-119` | The codebase retains distinct rule/saturation and procedural CAS modules. |
| ADR-0007 | Typed web dispatch, precedence-aware LaTeX and offline UI. | Compliant (static architecture) | `maxima-web/src/app.rs:43-64`; `maxima-web/Cargo.toml:10-21`; CI `:109-120` | Typed route structure and embedded-asset dependency are present; static JS/CSS checks passed. |
| ADR-0008 | Compute isolation, panic containment, timeouts and concurrency bounds. | Partial (updated by ADR-0014) | `docs/adr/0008-compute-isolation-and-service-concurrency.md`; `maxima-web/src/app.rs:132-205` | Current implementation uses a dedicated OS thread, not `spawn_blocking`, per ADR-0014's later worker decision. Panic/timeout/semaphore handling remain present. |
| ADR-0009 | Core mathematical parity excludes Lisp `meval`/dynamic scoping. | Violated / unratified scope change | `docs/adr/0009-maxima-5-50-core-parity-and-dashu-bfloat.md`; `sym-core/src/eval/env.rs:386-400`; `GLOSSARY.md:171-173` | Evaluator adds dynamic scoping; the parity plan explicitly required ADR-0015 and glossary update, neither is present. |
| ADR-0010 | `Expr::I`, bfloat AST and Bareiss matrix design. | Compliant (structure present) | `sym-core/src/expr.rs`; `sym-core/src/bfloat/`; `sym-core/src/matrix/` | The prescribed representations/modules exist. |
| ADR-0011 | Special functions, Laplace transforms and scoped assumptions. | Partial | `sym-core/src/specfn/`; `sym-core/src/transform/`; `sym-core/src/assume/` | Major target modules exist. This audit did not execute the full Maxima suite coverage for these broad capabilities. |
| ADR-0012 | Tri-state outcomes, verification honesty, recursion safety and typed service failures. | Partial | `sym-core/src/eval/control.rs:17-35`; `maxima-web/src/service.rs`; `sym-core/src/simp/mod.rs:108-111` | Evaluator outcomes are typed, but silent cancellation/depth fallbacks in F03 code undermine the contract. Production service serialization also uses `unwrap()` (MEDIUM-003). |
| ADR-0013 | Guard singularities and use `SimpFlags`/Maxima-aligned modes. | Violated | `docs/adr/0013-egraph-soundness-and-simp-flags.md:11-24`; `sym-core/src/simp/mod.rs:137-145`; `sym-core/src/eval/env.rs:636-646` | One explicit inverse identity is unsound at zero; evaluator does not bind all modes. |
| ADR-0014 | Cooperative cancellation and stateless 64 KB session context. | Partial | `maxima-web/src/app.rs:155-205`; `maxima-web/src/service.rs:2964-3018`; `sym-core/src/pattern/rules.rs:452-486` | Web worker model is aligned; pattern/simplifier cancellation and aggregate payload cap need correction. |
| `REQ-F03-01` | Maxima total ordering / `great`, `orderlessp`, `ordergreatp`. | Partial | `sym-core/src/simp/great.rs:18-69,213-253,453-485`; `tests/integration/golden_parity.rs:2331-2343` | Implementation and two local tests exist, but the reported upstream rate is below target and currently measured through the wrong runner. |
| `REQ-F03-02` | Canonical simplifier, power/log/abs, flags, numeric operations and `sqrtdenest`. | Partial / unsafe edge case | `sym-core/src/simp/mod.rs:103-154`; `sym-core/src/simp/power.rs:75-264`; `sym-core/src/eval/builtins.rs:1275-1374` | Code exists but has an `exp(ln(0))` defect, missing session flag state and missing generic evaluator integration. |
| `REQ-F03-03` | Trig/hyperbolic simplification and Maxima trig switches. | Partial | `sym-core/src/simp/trig.rs:244-398`; `sym-core/src/eval/env.rs:308-317,636-646`; `sym-core/src/eval/builtins.rs:1240-1257` | Trig module and selected builtins exist; evaluator carries only a subset of required switches; local tests are sparse. |
| `REQ-F03-04` | `matchdeclare`, `defmatch`, `defrule`, `tellsimp`, `tellsimpafter`, `apply1/2/b1`, `remrule`, AC matching and cycle guards. | Violated / partial | `sym-core/src/pattern/matchdeclare.rs:42-102`; `sym-core/src/pattern/rules.rs:320-435,452-486`; `sym-core/src/eval/builtins.rs:113-176,1376-1403` | Registry methods exist, but custom predicates fail closed, `defmatch` has no invocation path, and tell-simp rule lists are not consumed by simplification. |
| `REQ-G-F03` | Seven per-suite Total Pass Rate thresholds, zero F01-F02 regressions and provenance test. | Violated | `docs/instructions/further_plan-03.md:35-47`; `tests/integration/golden_parity.rs:2313-2455`; no `phase_f03_parity_gates` function | Scoreboard has only broad aggregate assertions; all seven published rows miss thresholds; measurements use legacy runner. |

## 3. Prioritized Findings

### CRITICAL

- [CRITICAL-001] `exp(ln(0))` is reduced to zero
  - Reference: ADR-0013; REQ-F03-02; REQ-PLAN-3.4.3
  - Location: `sym-core/src/simp/mod.rs:137-145` (`sym_core::simp::simp_inner`)
  - Action Type: CODE_FIX
  - Defect: The `Expr::Exp` arm returns the inner expression whenever its simplified argument is `Expr::Ln(inner)`. `simp_ln(0)` deliberately preserves `Ln(0)` as an undefined/singular expression (`sym-core/src/simp/power.rs:232-236`), but the outer branch then rewrites `exp(ln(0))` to `0`. This turns an undefined expression into a valid numeric result and violates the domain/singularity invariant.
  - Target State: Before applying `exp(ln(x)) -> x`, prove `x != 0` in the active domain using exact constants and available assumptions. If nonzero cannot be established, preserve the expression or return a typed domain/unsupported result; never return `0` for `exp(ln(0))`. Add regression tests for zero, positive/negative real constants, symbolic nonzero assumptions, and complex principal-branch cases. Run these through both `simp_with_ctx` and `Session::eval_str`.

- [CRITICAL-002] F03 scoreboard measures the legacy `MacSession`, not the F03 evaluator
  - Reference: REQ-G-F03; REQ-F03-01 through REQ-F03-04; ADR-0005/0006
  - Location: `tests/integration/golden_parity.rs:1930-1960,2313-2367` (`maxima_tests::integration::golden_parity`)
  - Action Type: CODE_FIX
  - Defect: `golden_upstream_mac_parity_scoreboard` sends all 21 suites to `run_mac_suite`. That function creates `MacSession` and calls `session.eval_statement`; `MacSession::eval_statement` dispatches CAS calls through `parse_maxima_cas` at `tests/integration/golden_parity.rs:1861-1866`. The new F03 builtins are registered under `sym_core::eval`, and `run_eval_suite` already exists at line 2565 using `sym_core::eval::Session::new()` and `eval_str`. Consequently the scoreboard reports `fn:sqrtdenest`, `fn:orderlessp`, `fn:floor`, `fn:defrule`, `fn:matchdeclare` and `fn:max` as unsupported even though evaluator builtins exist. The Antigravity transcript itself identifies this mismatch (STEP 138/139).
  - Target State: Add a dedicated `run_f03_eval_suite` or generalize `run_eval_suite` so each F03 gate suite runs through one fresh `sym_core::eval::Session` per `.mac` file, preserving state within the file. Use this Session-based runner for the seven gated suites and the additional F03 suites. Keep the legacy `MacSession` scoreboard separate and clearly label its engine; do not silently merge its numbers with Session results. Report Total Pass Rate as `passed / total_pairs`, with unsupported inputs remaining in the denominator. Re-run all seven target suites only after this runner change, then triage actual Session-engine failures.

- [CRITICAL-003] There is no executable `G-F03` threshold gate
  - Reference: REQ-G-F03; `docs/instructions/complete_1to1_parity_plan.md:143`
  - Location: `tests/integration/golden_parity.rs:2313-2455`; F02 gate at `:2708-2792`
  - Action Type: ADD_TEST
  - Defect: `golden_upstream_mac_parity_scoreboard` asserts only `total_all >= 2000` and `passed_all > 0` (`:2448-2455`). Those assertions do not test any of the seven F03 suite thresholds. A source scan finds `phase_f02_parity_gates`, P1/P3/P4/P5 gates, but no `phase_f03_parity_gates`. The phase card explicitly requires seven separate Total Pass Rate thresholds and zero regressions on F01-F02 plus rule provenance.
  - Target State: Add `#[test] fn phase_f03_parity_gates()` that runs the Session-based F03 suites and asserts each individual threshold from `further_plan-03.md:39-47`: trig >=85%, abs >=75%, atan2 >=80%, sqrt >=70%, sqdnst >=85%, rules >=65%, great >=90%. Treat `total_pairs == 0` as a hard failure. Keep F01-F02 gate tests and `test_all_rules_have_maxima_citations` as mandatory prerequisites. The gate must exit non-zero when any one suite misses its threshold.

### HIGH

- [HIGH-001] `pattern` and `eval` are not forwarded through the public facade; CI requests nonexistent features
  - Reference: REQ-PLAN-3.3; `AGENTS.md:57-65`; ADR-0007/0009
  - Location: `sym-core/Cargo.toml:7-30`; `maxima-rs/Cargo.toml:11-36`; `.github/workflows/ci.yml:97-107`; `maxima-web/Cargo.toml:10-12`; `tests/Cargo.toml:8-12`
  - Action Type: CODE_FIX
  - Defect: `sym-core` defines `pattern` and `eval` and includes both in `full`, but `maxima-rs` declares neither feature and omits both from its `full` feature. CI's feature matrix nevertheless runs `cargo build -p maxima-rs --no-default-features --features pattern` and the same for `eval`, which Cargo cannot resolve because those package features do not exist. The tests crate directly depends on `sym-core` with `features = ["full"]`, which can mask the facade problem. In addition, `complete_1to1_parity_plan.md:117-123` specifies `pattern` dependencies on `parser` and `assume`, while `sym-core/Cargo.toml:29` currently declares `pattern = []`.
  - Target State: Add `pattern = ["sym-core/pattern", "parser", "assume"]` (or the exact dependency alias mapping consistent with the core feature) and `eval = ["sym-core/eval"]` to `maxima-rs/Cargo.toml`; include both in facade `full`. Align the core `pattern` feature's dependencies with the plan or revise the plan through an ADR if the dependencies are intentionally unnecessary. Add feature-gated prelude exports for `Session`, `EvalError`, `Value` and the public pattern APIs if those are intended as user-facing entry points. Build every CI matrix feature against both `sym-core` and `maxima-rs`.

- [HIGH-002] Session simplification state omits Maxima `SimpFlags`
  - Reference: ADR-0013; REQ-F03-02; REQ-F03-03
  - Location: `sym-core/src/eval/env.rs:287-319,324-364,617-646`; `sym-core/src/simp/mod.rs:24-75`
  - Action Type: CODE_FIX
  - Defect: `SimpContext` defines `domain`, `radexpand`, `logexpand` and `triginverses`, but `Env` stores only `halfangles`, `piargs`, `iargs`, `trigsign` and `logarc` among the F03 simplification controls. `Env::simp_ctx()` fills those five values and uses `..SimpContext::default()` for everything else. Thus session assignments cannot control the four required modes, and simplification silently uses defaults regardless of the Maxima option values.
  - Target State: Add typed `domain`, `radexpand`, `logexpand`, `triginverses` fields to `Env`; implement parsing/assignment for supported Maxima option forms, defaults and `reset_flags`; populate every corresponding `SimpContext` field. Preserve scoped semantics for `block`/dynamic frames, and add round-trip tests showing each flag changes relevant results while defaults stay stable.

- [HIGH-003] Ordinary evaluator arithmetic bypasses the canonical simplifier
  - Reference: REQ-F03-02; ADR-0006; `docs/instructions/further_plan-03.md:8,27-29`
  - Location: `sym-core/src/eval/control.rs:255-259,1121-1206` (`sym_core::eval::eval_stmt` / `eval_binary`)
  - Action Type: CODE_FIX
  - Defect: Binary expressions evaluate operands, perform constant-only rational folding, then construct `Expr::add/sub/mul/div/pow` and return the raw AST. This path does not call `simp_with_ctx` or otherwise invoke the new canonical simplifier. The F03 canonical simplifier therefore is not the default simplification pass for ordinary expressions; it is reached only by selected builtins that call it explicitly.
  - Target State: Route normal symbolic arithmetic through a single evaluator simplification boundary that consults `Env::simp` and the complete `Env::simp_ctx()`. Apply canonical simplification before any optional e-graph optimization, in accordance with F03 and ADR-0006. Preserve unevaluated/noun forms where required. Add `Session::eval_str` tests for n-ary flattening, coefficient collection, canonical ordering and flag-dependent power/log behavior.

- [HIGH-004] `tellsimp` and `tellsimpafter` rules are registered but never applied automatically
  - Reference: REQ-F03-04; ADR-0005/0006
  - Location: `sym-core/src/pattern/rules.rs:320-327,358-384`; `sym-core/src/eval/builtins.rs:160-176`
  - Action Type: CODE_FIX
  - Defect: The registry appends rule names to `tellsimp_order` and `tellsimpafter_order`, but those lists are not consumed by the simplification path. The builtin only stores the rule and returns its generated name. No automatic pre/post simplification pass invokes these user rules, so Maxima-style tell-simp declarations do not affect later expressions.
  - Target State: Add deterministic execution of `tellsimp_order` before the built-in canonical rules and `tellsimpafter_order` after them (or the exact Maxima ordering verified against the referenced Lisp behavior). Integrate both lists into the normal `simp` path, preserve registration order, respect scoped environments and `remrule`, and add tests proving a declared tell-simp changes subsequent evaluation while a removed rule no longer does.

- [HIGH-005] `defmatch` declarations are stored but cannot be invoked
  - Reference: REQ-F03-04
  - Location: `sym-core/src/eval/builtins.rs:133-143`; `sym-core/src/pattern/rules.rs:334-343`
  - Action Type: CODE_FIX
  - Defect: The `defmatch` builtin only creates a `RuleDef { kind: DefMatch, replacement: None }` and inserts it into the rules map. There is no invocation path that looks up `RuleKind::DefMatch`, calls the matcher, or returns its bindings. The `DefMatch` kind is created but not consumed by an evaluator dispatch path, so the advertised matcher is not callable.
  - Target State: Implement named matcher invocation with Maxima-compatible return values/bindings. Dispatch `RuleKind::DefMatch` separately from rewrite rules, preserve the declared `MatchEnv` snapshot and return a typed no-match/match result. Add integration tests for a declared variable, AC pattern, failed predicate and repeated matcher invocation.

- [HIGH-006] Custom `matchdeclare` predicates always fail
  - Reference: REQ-F03-04
  - Location: `sym-core/src/pattern/matchdeclare.rs:42-57,60-102`; `sym-core/src/pattern/rules.rs:68-80,174-190`; `sym-core/src/eval/builtins.rs:113-130`
  - Action Type: CODE_FIX
  - Defect: Every predicate name not in the hard-coded built-in list becomes `MatchPred::Custom`. `matches_expr` returns `None` for `Custom`; both pattern-matching call sites convert that `None` to `false` with `unwrap_or(false)`. No evaluator callback or dispatch parameter is supplied. Thus any user-defined Maxima predicate declared through `matchdeclare` can never match.
  - Target State: Carry a predicate evaluator/callback from `Session` into matching, or explicitly reject unsupported predicates at declaration time with `EvalError::Unsupported` rather than silently making them false. Implement standard predicates required by the phase card (including `freeof` if it is part of the supported Maxima subset). Add positive and negative tests for built-in and custom predicates, including the associative catch-all path.

- [HIGH-007] Simplifier and pattern cancellation/depth limits return ordinary expressions instead of typed cancellation/depth errors
  - Reference: ADR-0012; ADR-0014; REQ-PLAN-3.4.6
  - Location: `sym-core/src/simp/mod.rs:103-111`; `sym-core/src/simp/denest.rs:46-64`; `sym-core/src/pattern/rules.rs:57-65,437-486`
  - Action Type: CODE_FIX
  - Defect: `simp_inner` returns the original subtree when depth exceeds 256 or cancellation is requested. `sqrtdenest_inner` behaves similarly. Pattern matching returns `false` on cancellation/depth, and recursive `apply_top_down_step`, `apply2_once` and `apply_bottom_up_step` do not poll cancellation or carry an explicit recursion depth. Callers receive an ordinary `Expr` and cannot distinguish a complete result from a cancelled/partially traversed result. Deep public ASTs can also recurse through `map_children` without a bound.
  - Target State: Make simplification and pattern operations return typed `Result`/outcome values (for example `SimpError::Cancelled` and `SimpError::RecursionLimit`). Thread the cancellation token and depth budget through every recursive traversal; stop promptly and propagate cancellation instead of returning a success-shaped partial expression. Add tests that cancel during deep `simp`, `sqrtdenest`, AC matching, `apply1`, `apply2` and `applyb1`, and tests that exceed the depth limit deterministically.

- [HIGH-008] Dynamic evaluator scope expansion was implemented without the required ADR-0015
  - Reference: ADR-0009; `REQ-PLAN-3.2`
  - Location: `docs/instructions/complete_1to1_parity_plan.md:110-114`; `GLOSSARY.md:171-173`; `sym-core/src/eval/env.rs:386-400`
  - Action Type: ADR_UPDATE
  - Defect: ADR-0009 explicitly excludes emulating the Lisp `meval` runtime and dynamic scoping. The parity plan explicitly directs the implementer to create `docs/adr/0015-pure-rust-maxima-eval-runtime.md` and update the glossary at the start of F02. The repository contains only ADR-0001 through ADR-0014, while `Env` now implements dynamic variable lookup and evaluator/session behavior. The old glossary definition remains unchanged.
  - Target State: Add ADR-0015 documenting the bounded pure-Rust evaluator, dynamic-scope/session boundary, feature dependency contract, 256 depth guard, cancellation behavior, stateless web serialization and explicit non-goals. Update ADR-0009's status/scope reference and `GLOSSARY.md` to define the approved new parity boundary. Do not mark F02/F03 complete until this architecture record and affected docs agree with code.

### MEDIUM

- [MEDIUM-001] Missing golden files silently become zero-stat suites; gates can pass without all reference inputs
  - Reference: REQ-G-F03; ADR-0012; `AGENTS.md:50,67-74`
  - Location: `tests/integration/golden_parity.rs:1930-1934,2565-2569,2710-2718`
  - Action Type: ADD_TEST
  - Defect: Both `run_mac_suite` and `run_eval_suite` return `SuiteStats::default()` when a file cannot be read. `phase_f02_parity_gates` also returns successfully when the reference test directory does not exist. Aggregate scoreboard assertions can still pass when one or more required suites are missing, so missing fixtures are hidden as zero-work rather than a gate failure.
  - Target State: Return `Result<SuiteStats, TestDataError>` from suite runners; assert the reference directory exists; explicitly assert every mandatory suite path exists and contains at least one input/expected pair. Fail with the exact missing path and do not classify missing fixture data as `Unsupported` or zero pairs.

- [MEDIUM-002] Session context has per-field caps but no independent serialized 64 KB cap
  - Reference: ADR-0014; `AGENTS.md:99-101`; `REQ-PLAN-3.4.6`
  - Location: `maxima-web/src/service.rs:2964-3018`; `maxima-web/src/config.rs:48-71,84-99`; `maxima-web/src/app.rs:43-64`
  - Action Type: CODE_FIX
  - Defect: `validate_session_context` checks counts and individual string lengths but never checks the aggregate serialized size. The default HTTP body cap is 64 KB, but `max_body_size` can be increased through CLI/TOML configuration; the ADR requires a strict session-context payload cap independent of request configuration. The number of individually permitted 2 KB fields can exceed 64 KB in aggregate.
  - Target State: Serialize or size-account the `session_context` itself before accepting/deserializing it and reject payloads above 65,536 bytes regardless of `max_body_size`. Add boundary tests at 65,536 and 65,537 bytes and a test with an overridden larger request body limit.

- [MEDIUM-003] Production service serialization uses `unwrap()` in request-handling code
  - Reference: ADR-0012; Rust panic/error-path audit
  - Location: `maxima-web/src/service.rs:1095,1099,1321,1731,1792,1839-1865`
  - Action Type: CODE_FIX
  - Defect: Several `serde_json::to_value(...)` calls are unwrapped while constructing service responses. The worker boundary catches panics, so these are likely converted into generic engine-panic responses rather than crashing the process, but serialization failures are still converted into panics instead of a typed service error with operation context.
  - Target State: Propagate serialization failures through the service's typed error/response path. Keep panic containment as a final boundary, not as the normal serialization error mechanism. Add a test for the failure mapping where a serializable output can intentionally fail or where a boundary conversion rejects an invalid value.

- [MEDIUM-004] Provenance test proves a minimum count, not complete 1:1 upstream coverage
  - Reference: ADR-0005; `AGENTS.md:88-89`
  - Location: `tests/integration/maxima_coverage.rs:20-52`
  - Action Type: ADD_TEST
  - Defect: The test verifies that each provenance entry has a non-empty name/source/identity, that a fixed set of files appears, and that the total is at least 92. It does not compare the registry against an expected inventory of Maxima source functions/identities. Missing upstream rules can therefore remain undetected while the test still passes.
  - Target State: Add a checked-in expected provenance inventory (source file + source function + identity key) generated from the scoped upstream reference and compare both directions: every expected identity exists exactly once, and every registered identity is expected. Keep the 92 minimum only as a supplementary guard.

- [MEDIUM-005] F03 simplifier and pattern unit-test coverage is too sparse for the semantic surface
  - Reference: REQ-F03-01 through REQ-F03-04; ADR-0013/0014
  - Location: `sym-core/src/simp/great.rs:453-485`; `sym-core/src/simp/trig.rs:700-712`; `sym-core/src/simp/denest.rs:285-309`; `sym-core/src/pattern/matchdeclare.rs`; `sym-core/src/pattern/rules.rs`
  - Action Type: ADD_TEST
  - Defect: The current local tests are very small: `great.rs` has two tests; `trig.rs` one basic-value test; `denest.rs` one test; `power.rs` has no local `#[test]`; neither pattern file has local tests. The high-risk branch-cut, flag, rational-power, AC matcher, cycle, ordering, cancellation and rule-scoping cases are not covered by module tests. The golden harness currently does not exercise the F03 Session path, so it does not close this gap.
  - Target State: Add targeted unit/property tests for: total-order antisymmetry/transitivity/equality consistency; exact rational powers and zero/negative bases; log/radical flag modes; inverse and reciprocal trig principal branches; `atan2` quadrants; `sqrtdenest` fixed points; AC matching with repeated variables; rule cycles and deterministic precedence; `defmatch` bindings; `tellsimp`/`tellsimpafter` ordering; and cancellation/depth failure. Keep Maxima `.mac` suites as the independent oracle.

- [MEDIUM-006] `expr_to_i64` is explicitly suppressed dead code
  - Reference: `AGENTS.md:27-46` (module hygiene); unfinished-code audit
  - Location: `sym-core/src/eval/builtins.rs:1904-1910`
  - Action Type: CODE_FIX
  - Defect: `expr_to_i64` is annotated with `#[allow(dead_code)]` and its own comment says it is an unused warning-guard helper. It is not part of a demonstrated evaluator contract.
  - Target State: Remove the helper if obsolete, or use it in the intended numeric conversion path and cover its range/overflow behavior. Do not retain dead-code suppression as a way to keep an unused implementation fragment.

- [MEDIUM-007] Project status/feature documentation is stale after F01-F03 changes
  - Reference: `AGENTS.md:17-25`; `README.md:56-92`; `REQ-PLAN-3.2/3.3`
  - Location: `AGENTS.md:20-24`; `README.md:84-92`; `GLOSSARY.md:171-173`; `docs/audits/PARITY_SCOREBOARD.md:5-28`
  - Action Type: ADR_UPDATE
  - Defect: `AGENTS.md` still describes 19 `sym-core` features and does not list `pattern`/`eval`; README still declares a 927-case Phase 53 scoreboard while the current scoreboard contains 4,661 pairs and newer F01-F03 work; glossary still excludes interpreter parity even though evaluator scope has expanded.
  - Target State: After the implementation and ADR corrections are accepted, update the workspace map, feature count, public API map, phase table, golden-case count, gate commands and parity-scope glossary in one documentation batch. README must distinguish completed module implementation from a passed parity gate.

## 4. Execution Plan for Pass 2

**Rule:** do not proceed to the next batch until all checks in the current batch pass. Keep the first Session-based F03 scoreboard run as a diagnostic baseline; do not tune the implementation against legacy-runner results.

### Batch 0 — Reconcile architecture and feature contracts

- [ ] HIGH-008: Write ADR-0015 for bounded pure-Rust evaluator parity; reconcile ADR-0009 and update `GLOSSARY.md`.
- [ ] HIGH-001: Add `pattern` and `eval` forwarding to `maxima-rs`; include in `full`; align the `pattern` dependency list with `complete_1to1_parity_plan.md:117-123`.
- [ ] HIGH-001: Add evaluator/pattern prelude exports if those are intended public APIs; document exact feature requirements.
- [ ] MEDIUM-007: Update `AGENTS.md` workspace feature count and README only after the approved feature/ADR design is final.

**Batch 0 passing gate:**

```bash
cargo build -p sym-core --no-default-features
cargo build -p sym-core --no-default-features --features pattern
cargo build -p sym-core --no-default-features --features eval
cargo build -p maxima-rs --no-default-features --features pattern
cargo build -p maxima-rs --no-default-features --features eval
cargo build -p maxima-rs --no-default-features --features full
cargo check -p maxima-web
```

Every command must succeed independently. This specifically prevents the direct `sym-core` dependency in `maxima-tests` from masking a broken `maxima-rs` public feature.

### Batch 1 — Repair the F03 measurement path and fail-closed fixture handling

- [ ] CRITICAL-002: Add a Session-backed F03 runner using `sym_core::eval::Session::eval_str`; retain `MacSession` metrics separately and label each engine in the generated report.
- [ ] MEDIUM-001: Make missing reference directories/files and empty suites hard errors.
- [ ] CRITICAL-003: Add `phase_f03_parity_gates` with the seven exact thresholds and `total_pairs > 0` checks.
- [ ] Ensure each F03 `.mac` file receives one fresh Session and maintains state across statements inside that file.
- [ ] Ensure every input/expected pair contributes to `total_pairs`; unsupported evaluation is not removed from the denominator.

**Batch 1 diagnostic command:**

```bash
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
```

The generated report must show a distinct Session-backed result for each F03 suite. At this point it is acceptable for G-F03 to fail; the purpose is to establish valid failure telemetry. Confirm the unsupported reason counters no longer reflect the old CAS dispatcher for F03-only builtins.

### Batch 2 — Restore simplifier soundness, flag behavior and evaluator integration

- [ ] CRITICAL-001: Guard `exp(ln(x))` with a proven nonzero condition; preserve undefined/singular cases.
- [ ] HIGH-002: Add `domain`, `radexpand`, `logexpand`, `triginverses` to `Env`, assignment/reset behavior and `simp_ctx` propagation.
- [ ] HIGH-003: Apply canonical `simp_with_ctx` at the normal evaluator arithmetic boundary when `env.simp` is enabled; keep noun/unevaluated semantics and apply simplification before any e-graph optimization.
- [ ] Add F03-specific tests for `exp(ln(0))`, `0^0`, `0^(-1)`, negative/rational powers, `sqrt(x^2)`, `ln(a*b)`, `abs`, `signum`, `atan2` quadrants, and every mode in the `SimpContext`.

**Batch 2 passing gate:**

```bash
cargo test -p sym-core --all-features --lib simp::
cargo test -p sym-core --all-features --lib eval::
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
```

Add explicit regression tests for the named edge cases; a generic module test count is not sufficient.

### Batch 3 — Complete user pattern-rule semantics

- [ ] HIGH-004: Apply `tellsimp` rules in the correct deterministic position and `tellsimpafter` rules after canonical simplification.
- [ ] HIGH-005: Implement a callable `defmatch` path that returns bindings/match results.
- [ ] HIGH-006: Implement evaluator callback semantics for custom predicates or reject unsupported predicates explicitly; do not silently coerce `None` to `false`.
- [ ] Add tests for AC `+`/`*` matching, repeated pattern variables, catch-all bindings, no-match cases, recursive trees, cycle guards, registration order, rule removal and environment snapshots.

**Batch 3 passing gate:**

```bash
cargo test -p sym-core --all-features --lib pattern::
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```

The pattern unit tests must prove both direct API behavior and full `Session::eval_str` behavior. A registry-only test is not enough.

### Batch 4 — Make cancellation and depth limits observable and complete

- [ ] HIGH-007: Convert simplifier/denester/pattern APIs that can stop early to typed `Result`/outcome APIs.
- [ ] Add cancellation polling and recursion-depth accounting to every recursive pattern traversal (`apply_top_down_step`, `apply2_once`, `apply_bottom_up_step`, child mapping).
- [ ] Ensure evaluator and web boundaries return an explicit cancelled/timeout outcome and never count a partial simplification as a successful parity match.
- [ ] MEDIUM-002: Enforce the `session_context` serialized-size cap of 64 KB independent of request-body configuration.

**Batch 4 passing gate:**

```bash
cargo test -p sym-core --all-features --lib cancel::
cargo test -p sym-core --all-features --lib pattern::
cargo test -p maxima-web --all-features
```

Include deterministic tests that cancel during a recursive operation and verify prompt typed termination, bounded depth and no partial-success value.

### Batch 5 — Close the F03 gate and preserve prior phases

- [ ] Run the Session-backed seven-suite `phase_f03_parity_gates` until all thresholds pass:
  - [ ] `rtest_trig.mac` >= 85% Total Pass Rate.
  - [ ] `rtest_abs.mac` >= 75%.
  - [ ] `rtest_atan2.mac` >= 80%.
  - [ ] `rtest_sqrt.mac` >= 70%.
  - [ ] `rtest_sqdnst.mac` >= 85%.
  - [ ] `rtest_rules.mac` >= 65%.
  - [ ] `rtest_great.mac` >= 90%.
- [ ] Keep the other F03 suites (`rtest_log`, `rtest_power`, `rtest_signum`, `rtest_maxmin`, `rtest_allnummod`) in the Session-backed scoreboard and inspect all failures/unsupported reasons even though they are not individually thresholded in §5.
- [ ] Verify zero regressions on G-F01 through G-F02 and all prior required P1/P3/P4/P5 gates.
- [ ] MEDIUM-004: Strengthen exact rule-provenance inventory test.
- [ ] MEDIUM-005: Complete high-risk unit/property tests.
- [ ] MEDIUM-003 and MEDIUM-006: Remove panic-shaped serialization and obsolete dead helper.
- [ ] MEDIUM-007: Regenerate README/AGENTS/glossary status from the actual passed gates; do not set F03 to Complete until the test command exits 0.

**Final Pass 2 verification commands:**

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --all-features
cargo build --workspace --no-default-features
cargo build -p sym-core --no-default-features --features pattern
cargo build -p sym-core --no-default-features --features eval
cargo build -p maxima-rs --no-default-features --features pattern
cargo build -p maxima-rs --no-default-features --features eval
cargo test -p sym-core --all-features --doc
cargo test --test golden_parity phase_p1_parity_gates -- --nocapture
cargo test --test golden_parity phase_p3_parity_gates -- --nocapture
cargo test --test golden_parity phase_p4_parity_gates -- --nocapture
cargo test --test golden_parity phase_p5_parity_gates -- --nocapture
cargo test --test golden_parity phase_f02_parity_gates -- --nocapture
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test maxima_coverage test_all_rules_have_maxima_citations
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard -- --nocapture
cargo test --workspace --all-features
for f in maxima-web/static/js/*.js; do node --check "$f" || exit 1; done
python3 scripts/verify_css_classes.py
```

If a command is not valid for the current test target naming, correct the command and document the canonical test target in `AGENTS.md`; do not remove the underlying check. The feature matrix must build each CI feature through both core and facade packages.

### Exact criteria for declaring `G-F03` passed

`G-F03` is **not** passed because F03 modules compile, Clippy is clean, or the aggregate 21-suite test contains more than 2,000 pairs. It is passed only when all of the following are true:

1. The seven suite thresholds above are asserted by an executable test against `sym_core::eval::Session` results and the test exits 0.
2. Each suite has a non-zero, verified fixture pair count; missing files fail the test.
3. Unsupported statements remain in the Total Pass Rate denominator.
4. The report clearly labels which engine ran each suite; no legacy `MacSession` result is presented as an F03 Session result.
5. G-F01/G-F02 and all required prior gates pass with zero regressions.
6. `test_all_rules_have_maxima_citations` passes, with strengthened completeness testing for the 1:1 provenance requirement.
7. Workspace all-feature/no-default-feature builds, façade feature isolation, Clippy and full tests pass.
8. `docs/audits/PARITY_SCOREBOARD.md`, README, AGENTS and ADR scope accurately reflect the verified results.

### LOW

- [LOW-001] Ctrl-C shutdown registration failure is silently ignored
  - Reference: ADR-0007/0008 operational reliability; panic and swallowed-error audit
  - Location: `maxima-web/src/main.rs:32-34` (`shutdown_signal`)
  - Action Type: CODE_FIX
  - Defect: `tokio::signal::ctrl_c().await` returns a `Result`, but the result is discarded. If signal-handler registration fails, the graceful-shutdown future may never resolve and the server can remain running without an actionable diagnostic.
  - Target State: Handle the error explicitly (log/report it and choose a documented fallback shutdown policy). Keep expected Ctrl-C behavior unchanged and add a small test or startup-level diagnostic for the failure path where practical.

## 5. Additional Audit Notes

### Unfinished-code scan

- No `todo!()` or `unimplemented!()` macro was found in the Rust workspace source scan.
- One explicit `#[allow(dead_code)]` was found: `sym-core/src/eval/builtins.rs:1905` (`expr_to_i64`), recorded as MEDIUM-006.
- The `unreachable!()` occurrences found are in constrained match branches after discriminant/arity filtering; no separate defect is asserted without a reproducible reachable path.
- `let _ = tx.send(res)` at `maxima-web/src/app.rs:167` is intentional: a timed-out request may have dropped the one-shot receiver. It is not treated as a swallowed computation error.
- Some `unwrap()` calls in evaluator/parser code are preceded by checks that establish the expected non-empty/valid state. The service response `serde_json::to_value(...).unwrap()` calls are the production error-path finding recorded as MEDIUM-003.

### Async/concurrency review

`maxima-web/src/app.rs:132-205` uses an owned semaphore permit moved into a dedicated named worker thread, an explicit 8 MB stack, `catch_unwind`, a one-shot result channel and timeout-triggered cooperative cancellation. This is consistent with ADR-0014's chosen worker model, even though it differs from ADR-0008's earlier `spawn_blocking` mechanism. The key remaining concurrency/resource issue is not a Tokio lock held across `.await`; it is incomplete cancellation propagation in newly added recursive simplifier/pattern code and the session payload-size cap.

### Static checks executed in this audit environment

```text
node --check maxima-web/static/js/*.js       PASS
python3 scripts/verify_css_classes.py         PASS — Missing count: 0
rustc / cargo available                       NO — Rust verification not independently executable here
```

The Antigravity conversation records successful `cargo fmt`, strict Clippy and selected `sym-core` simplifier test/feature checks. Those are retained as transcript evidence only. They do not override the recorded G-F03 threshold failure or the static feature mismatch in `maxima-rs/Cargo.toml`.
