# G-F03 Gate: Audit and Execution Instructions (maxima-rs)

**Audience:** execution agent. Work the batches in order. Commit after each batch.

**Scope of this audit:** deep on the F01–F03 path (`eval`, `simp`, `pattern`, golden harness, gate definitions). Other ADRs, `maxima-web`, `integrate`, `solve` and the rest of the workspace were **not** audited.

**Measurement setup:** Linux, Rust 1.96.1, debug build, single core. Upstream suites from `References/maxima-5.50.0/tests`.

## 1. Executive Summary

**Verdict: FAIL.** None of the 9 G-F03 thresholds is met today. With `g-f03-verified-fixes.patch`, 2 of 9 pass.

**Alignment score for F03: about 35%** (auditor's judgement, not a computed metric).

**Top 3 systemic risks**

1. **The canonical simplifier returns wrong math.** `simp(sqrt(2x) + sqrt(3x))` gives `2*sqrt(2x)`.
2. **The evaluator barely uses F03.** `Session` returns `x+x` as `x+x`, never fires `tellsimp` rules, and lacks many CAS builtins.
3. **The gate cannot be checked.** There is no `phase_f03_parity_gates` test, and the scoreboard runs a test-only evaluator (`MacSession`).

The previous agent's diagnosis (route the F03 suites through `Session`) is correct but **not sufficient**. Routing alone passes 0 of 9.

### Measured Total Pass Rate

| Suite | Need | Today (legacy) | Route to `Session` only | With patch | Pairs still short |
|---|---:|---:|---:|---:|---:|
| `rtest_trig` | 85 | 51.3 | 65.8 | 67.9 | 32 |
| `rtest_abs` | 75 | 51.9 | 63.0 | 68.2 | 11 |
| `rtest_atan2` | 80 | 43.0 | 73.4 | **86.1 PASS** | 0 |
| `rtest_sqrt` | 70 | 15.8 | 16.5 | 36.1 | 108 |
| `rtest_sqdnst` | 85 | 7.7 | 69.2 | **100 PASS** | 0 |
| `rtest_rules` | 65 | 5.0 | 36.1 | 36.1 | 70 |
| `rtest_great` | 90 | 22.6 | 54.8 | 51.6 | 12 |
| `rtest_round` | 80 | 12.9 | 47.5 | 47.5 | 33 |
| `rtest_diff_invtrig` | 85 | 27.3 | **hangs** | hangs | unknown |

With the patch, `rtest_sqrt` finishes in about 47 s. The gate test gives each pair a 10 s deadline, so a runaway pair fails instead of hanging (only in code that polls cancellation).

## 2. Traceability Matrix

| Doc/ADR ID | Summary | Status | Evidence | Notes |
|---|---|---|---|---|
| F03.1 | Total order `great`/`alike1` | **Violated** | `sym-core/src/simp/great.rs:51,213` | Unequal terms compare as equal |
| F03.2 | Deterministic canonical simplifier | **Violated** | `simp/mod.rs:351,477`; `eval/control.rs:40` | Unsound, and not applied to eval results |
| F03.3 | `maxmin`, `nummod`, `atan2` | Partial | `eval/builtins.rs:1311` | `round`/`truncate` fold rationals only |
| F03.4 | Trig/hyperbolic parity | Partial | `eval/builtins.rs:1180` | `trigreduce`, `trigsimp`, `trigexpand` not wired |
| F03.5 | Pattern matching and user rules | **Violated** | `eval/builtins.rs:145-172` | `tellsimp` never fires |
| G-F03 | Gate thresholds | **Missing** | `tests/integration/golden_parity.rs` | No gate test |
| G-F03 (two definitions) | Card vs master plan | Conflict | `further_plan-03.md` §5; `complete_1to1_parity_plan.md` | Card lists 7 suites, master lists 9. **Use 9.** |
| ADR-0005/0006 | Procedural simplification before `egg` | Partial | `eval/control.rs:40` | Module exists, pipeline does not call it |
| ADR-0008/0014 | Cooperative cancellation | Partial | `complex/mod.rs:283` | `rectform` does not poll |
| ADR-0012 | Honest outcomes | Partial | `eval/builtins.rs:139-167` | Failed conversion is silently replaced |
| ADR-0015 | Eval runtime decision record | **Missing** | `AGENTS.md:115`; `docs/adr/` | Referenced, file absent |
| MSRV | `rust-version = "1.88"` | **Violated** | `Cargo.toml:8` | 1.91.1 fails on `if let` guards in `transform/laplace.rs:183` |
| Other ADRs | — | Not audited | — | Out of scope |

## 3. Prioritized Findings

* [CRITICAL-001] Like-term collection merges different terms
   * Reference: F03.1, F03.2, ADR-0012
   * Location: sym-core/src/simp/mod.rs:351 and :477; sym-core/src/simp/great.rs:213
   * Action Type: CODE_FIX
   * Defect: `alike1` is `cmp_great(..) == Equal`, and `cmp_great` returns `Equal` for terms that differ by a coefficient inside a radical. Observed: `sqrt(2x)+sqrt(3x)` gives `2*sqrt(2x)`; `sqrtdenest(sqrt(3+2*sqrt(3)))` gives a value of about 3.22 (correct: 2.54); one `sqrtdenest` case divides by zero.
   * Target State: Group by structural equality (`*b == base`, in the patch). Then fix `cmp_great` so `Equal` implies `a == b`, with a proptest for that invariant. `nset` and `pattern` also depend on it. The `cmp_great` change is **not** verified.

* [CRITICAL-002] Errors leak scope frames and poison the session
   * Reference: REQ G-F03
   * Location: sym-core/src/eval/builtins.rs:186,301,330,361,426,472; eval/control.rs:40
   * Action Type: CODE_FIX
   * Defect: `push_frame()` is followed by `?` before `pop_frame()`. Leaked frames reach the 64-frame limit, after which every pair fails with "recursion depth limit". This caused 150 failures in `rtest_sqrt`.
   * Target State: `eval_stmt` records `env.stack.len()` and pops back to it (in the patch). Effect: `rtest_sqrt` 16.5% to 29.1%. An RAII frame guard is a cleaner later refactor.

* [CRITICAL-003] Canonical simplifier not applied in the evaluator
   * Reference: F03.2, ADR-0006
   * Location: sym-core/src/eval/control.rs:40
   * Action Type: CODE_FIX
   * Defect: `x+x`, `a*b-b*a` and `subst(2,x,x^2)` come back unsimplified. Only the `atan2` builtin calls `simp_with_ctx`.
   * Target State: Apply `simp_with_ctx` to `Value::Expr` results (patch caps this at 200 nodes). **Do CRITICAL-001 first**, or wrong answers spread to all output. `simp_ctx()` also needs `radexpand`, `logexpand` and `domain` passed through; it currently uses defaults for these.

* [CRITICAL-004] No gate test, and the scoreboard measures the wrong evaluator
   * Reference: G-F03
   * Location: tests/integration/golden_parity.rs:1930, :2314, :2565
   * Action Type: ADD_TEST
   * Defect: F03 suites run through `MacSession` (test-only). `run_eval_suite` uses the real `Session` but only the F02 gate calls it.
   * Target State: Add `phase_f03_parity_gates` (in the patch). In the scoreboard, send every F03 suite through `run_eval_suite`; on the suites that finish, `Session` scored at least as high as legacy. Add `rtest_round` and `rtest_diff_invtrig` to the scoreboard list.

* [HIGH-001] User rules do not work on function calls
   * Reference: F03.5
   * Location: sym-core/src/eval/builtins.rs:139-172; sym-core/src/expr.rs:49
   * Action Type: ADR_UPDATE, then CODE_FIX
   * Defect: `Expr` has no generic function-call node. `foo1(x)` is a `Value::Call`, `as_expr()` returns `None`, and the code substitutes `Expr::var("foo1(x)")`, so the pattern never matches. `tellsimp`/`tellsimpafter` rules are stored but nothing applies them. `f(x) + 1` also errors with "invalid binary operands".
   * Target State:
     1. Write `docs/adr/0016-generic-call-node.md`.
     2. Add `Expr::Call(String, Vec<Expr>)`.
     3. Handle it explicitly in every match: `great`, `diff`, `latex`, `codegen`, `lang`/egg, `cse`, `pattern`.
     4. Make `Value::as_expr` convert `Value::Call` when all arguments convert.
     5. Replace the `unwrap_or_else(Expr::var)` fallbacks with a typed error.
     6. Apply `tellsimp` before, and `tellsimpafter` after, built-in simplification of a call, with a step limit.

* [HIGH-002] CAS builtins missing from `Session`
   * Reference: F03.4, G-F03
   * Location: sym-core/src/eval/builtins.rs:1180
   * Action Type: CODE_FIX
   * Defect: These returned unevaluated: `rectform`, `realpart`, `imagpart`, `cabs`, `carg`, `conjugate`, `polarform`, `trigreduce`, `trigsimp`, `trigexpand`, `trigrat`, `exponentialize`, `demoivre`, `limit`, `taylor`, `ratsubst`, `bfloat`. `ode2` errors.
   * Target State: Wire them to the existing `complex`, `maxima_ops`, `limit` and `series` functions. The patch wires 11 of them. Still to wire: `polarform`, `limit`, `taylor`, `ratsubst`, `bfloat`, `trigrat`, `ode2`.

* [HIGH-003] Numeric checks in `rtest_sqrt` go through symbolic `rectform`
   * Reference: G-F03
   * Location: sym-core/src/complex/mod.rs:283
   * Action Type: CODE_FIX
   * Defect: About 152 failures involve `float(rectform(..))` on large inverse-trig/radical expressions. With `rectform` wired, pair 227 blows up.
   * Target State: When an expression has no free variables, `float(..)` and `float(rectform(..))` evaluate it directly in complex `f64` (principal branches) and return `a + b*%i`. Poll `is_cancelled()` and cap node count in symbolic `rectform`. With 114 passing and 222 needed, recovering most of these should close the 108 gap; this is **an estimate, not measured**.

* [HIGH-004] `rtest_diff_invtrig` hangs
   * Reference: G-F03, ADR-0014
   * Location: pair 17, `diff(acsch(x+%i*y),x,2) + diff(acsch(x+%i*y),y,2)`
   * Action Type: CODE_FIX
   * Defect: Does not finish in 20 s. Likely expression swell; the hot function was not identified. `rtest_great_slow` also hangs, at pair 7: `F(append(L, map('exp,L)))`.
   * Target State: Profile, simplify between derivative steps, poll cancellation.

* [MEDIUM-001] `round`/`truncate` handle rationals only
   * Reference: F03.3
   * Location: sym-core/src/eval/builtins.rs:1311
   * Action Type: CODE_FIX
   * Defect: `round(sqrt(2))`, `round(zeroa)` and similar stay unevaluated. `round(x)+round(-x)` errors.
   * Target State: Evaluate constant expressions numerically, with a guard when the value is within 1e-9 of a rounding boundary (leave unevaluated). Add `zeroa`/`zerob`, assumption-aware integer cases, idempotence and odd symmetry.

* [MEDIUM-002] Baseline is nondeterministic
   * Reference: G-F03 "zero regressions"
   * Location: tests/integration/golden_parity.rs:1039
   * Action Type: CODE_FIX
   * Defect: Identical runs gave `rtest_sign` 301–305 and `rtest_maxmin` 11–13. The likely cause is `time_limit_secs: 0.05` on the legacy `egg` run.
   * Target State: Raise the wall-clock limit so node and iteration limits bind first. Confirm 3 identical runs.

* [MEDIUM-003] Toolchain and agent docs are wrong
   * Reference: CI, AGENTS.md
   * Location: Cargo.toml:8; AGENTS.md §3
   * Action Type: CODE_FIX
   * Defect: Declared MSRV cannot build. AGENTS.md omits the F02 and F03 gate commands. ADR-0015 is missing.
   * Target State: Set `rust-version` to the oldest toolchain that builds (1.96.1 works; 1.95 untested). Add both gate commands. Write ADR-0015.

* [LOW-001] No test caught the unsound collection
   * Reference: F03.2
   * Location: sym-core/src/simp/
   * Action Type: ADD_TEST
   * Defect: Unit tests passed with CRITICAL-001 present.
   * Target State: Numeric property test: `eval(simp(e))` equals `eval(e)` on random ASTs, including nested radicals. The patch adds one regression case.

## 4. Execution Plan for Pass 2

### Rules (reject the change if broken)

- Do not lower a threshold, edit `References/`, or remove a pair from a suite.
- Do not special-case a suite's input or expected string.
- Do not fall back from `Session` to `MacSession` to pick up extra passes.
- Do not count an unevaluated or `Unsupported` result as a pass.
- Every new simplification rule gets a numeric soundness test.

### Batches

- [ ] **Batch 0 – Apply the verified patch** (CRITICAL-001 partial, 002, 003, 004, HIGH-002 partial)

```bash
git apply --ignore-whitespace g-f03-verified-fixes.patch
cargo test -p sym-core --all-features --lib          # expect 165 passed
cargo test --test golden_parity phase_f02_parity_gates
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
```

Run one suite at a time while iterating. In PowerShell:

```powershell
$env:SUITE="rtest_abs.mac"; cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
Remove-Item Env:SUITE   # required before the final gate run
```

- [ ] **Batch 1 – Soundness:** finish CRITICAL-001 (`cmp_great`), add LOW-001. Re-measure; counts may move.
- [ ] **Batch 2 – Harness:** finish CRITICAL-004 (scoreboard routing), MEDIUM-002, MEDIUM-003.
- [ ] **Batch 3 – `abs` (11 short):** most failures are `abs` over products, lists, `conjugate`, `exp` and special symbols.
- [ ] **Batch 4 – `round` (33 short):** MEDIUM-001.
- [ ] **Batch 5 – Call node:** HIGH-001. Largest change. Unblocks `rules` (70 short) and the noun-operand errors in `great`.
- [ ] **Batch 6 – `sqrt` (108 short):** HIGH-003, then `limit`, `taylor` and `integrate` pass-through.
- [ ] **Batch 7 – `trig` (32 short):** finish HIGH-002. Then fix: `atan2(2 sin x, 2 cos x)` identity, `halfangles` and `%iargs` set as comma flags, `is()` returning `unknown` inside `float_trig_test`, `trigexpand` flag.
- [ ] **Batch 8 – `great` (12 short):** `orderlessp` returns `false` where `true` is expected; `sort` and `xreduce` reject some inputs. At 90% you can afford only 3 non-passes, so triage every pair.
- [ ] **Batch 9 – `diff_invtrig`:** HIGH-004.
- [ ] **Batch 10 – Close the gate**

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build -p sym-core --no-default-features --features pattern
cargo test --workspace --all-features
cargo test --test golden_parity phase_f03_parity_gates -- --nocapture
cargo test --test golden_parity golden_upstream_mac_parity_scoreboard
```

**Exit criteria:** all 9 thresholds met with `SUITE` unset; G-F01/F02 and `all_rule_provenances` green; a `great` strict-weak-order proptest passes; `PARITY_SCOREBOARD.md` regenerated and committed. Do not start F04 before this.

### Stop and report

If a batch ends and its suite is still short, report the suite, the pass count and the top failure groups. Do not continue by weakening the test.
