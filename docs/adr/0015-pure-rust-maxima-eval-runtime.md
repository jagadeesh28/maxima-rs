# ADR-0015: Feature-Gated Pure-Rust Maxima Evaluation Runtime (`sym-core/src/eval/`)

- **Status:** Accepted
- **Date:** 2026-12-25
- **Scope:** `sym-core/src/eval/`, `sym-core/Cargo.toml`, `maxima-rs/Cargo.toml`, `maxima-rs/src/prelude.rs`

## Context

Upstream Maxima 5.50.0 test suites (`rtest1.mac`, `rtest2.mac`, `rtest_boolean.mac`, `rtest_map.mac`, `rtest_trig.mac`, `rtest_abs.mac`, `rtest_atan2.mac`, `rtest_sqrt.mac`, `rtest_sqdnst.mac`, `rtest_rules.mac`, `rtest_great.mac`, `rtest_round.mac`, `rtest_diff_invtrig.mac`) exercise stateful evaluation, dynamic scoping (`block`, `local`, `kill`, `remvalue`), assumption contexts, pattern matching, list arithmetic, and Maxima built-ins.

Reconciling this with:
- **ADR-0009:** Pure-Rust core with zero C/FFI dependencies.
- **ADR-0008 / ADR-0014:** Cooperative cancellation, panic safety, and bounded recursion.
- **`GLOSSARY.md` ("Core Mathematical Parity"):** Keeping the core symbolic engine lean and library-grade.

## Decision

Maintain `sym-core/src/eval/` as a **pure-Rust, feature-gated (`eval`) procedural runtime** providing:
- Stateful `Session` and `Env` with dynamic scoping frames and `SimpContext` flag propagation (`domain`, `radexpand`, `logexpand`, `triginverses`, `listarith`, `simp`, `halfangles`, `%piargs`, `%iargs`, `trigsign`, `logarc`).
- Pure-Rust Maxima statement parser, control flow (`block`, `if`, `for`, `return`), `nset`, and built-in dispatch.
- Zero C/FFI dependencies and strict cooperative cancellation (`crate::cancel::is_cancelled()`) with depth capping (`Env::MAX_DEPTH = 256`).
- Optional opt-out: downstream consumers building with `--no-default-features` or individual mathematical features exclude `eval` cleanly.

## Consequences

- `sym-core` and `maxima-rs` keep `eval` (and its dependency `pattern`) in lockstep in `Cargo.toml` and `prelude.rs`.
- Golden parity harnesses (`phase_f02_parity_gates`, `phase_f03_parity_gates`, and `golden_upstream_mac_parity_scoreboard`) evaluate stateful Maxima suites through `eval::Session` without embedding any Lisp runtime or FFI.
