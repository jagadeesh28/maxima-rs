# Phase F03 — Canonical N-Ary Simplifier, Ordering (`great`), Branch Cuts & Pattern Rules

**Prerequisite:** Gate `G-F02` closed  
**Passing Gate:** `G-F03`

## 1. Objective & Rationale

Maxima's core identity is its canonical simplifier (`simp.lisp`, 3,449 LOC). Right now `maxima-rs` relies on 92 `egg` rewrite rules plus ad-hoc simplification inside individual modules, causing duplicate term ordering, missed branch-cut reductions, and failures in `rtest_trig.mac`, `rtest_abs.mac`, `rtest_sqrt.mac`, `rtest_log.mac`, and `rtest_rules.mac`. Phase F03 adds a deterministic canonical simplification pass (`simp.lisp` semantics) that works **before** optional `egg` FLOP-optimization (preserving ADR-0005/0006), plus Maxima's user pattern-matching engine (`matcom.lisp`/`matrun.lisp`).

## 2. Target Files

- **New Modules**: `sym-core/src/simp/` (`mod.rs`, `great.rs`, `power.rs`, `trig.rs`, `denest.rs`), `sym-core/src/pattern/` (`mod.rs`, `matchdeclare.rs`, `rules.rs`).
- **Updated**: `sym-core/src/rules/` (add provenanced rules with `RuleProvenance` where appropriate), `sym-core/src/maxima_ops.rs`, `sym-core/src/eval/builtins.rs`.

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/simp.lisp` (3,449 LOC) — `great`, `alike1`, `simpplus`, `simptimes`, `simpexpt`, `simpabs`, `simpsignum`
- `References/maxima-5.50.0/src/trigi.lisp` (1,159 LOC), `src/trigo.lisp` (536 LOC), `src/halfangle.lisp`, `src/logarc.lisp`, `src/trgred.lisp`
- `References/maxima-5.50.0/src/sqrtdenest.lisp` — nested radical denesting
- `References/maxima-5.50.0/src/maxmin.lisp` & `src/nummod.lisp` — `min`, `max`, `floor`, `ceiling`, `round`, `truncate`, `mod`, `charfun`
- `References/maxima-5.50.0/src/matcom.lisp` & `src/matrun.lisp` — `matchdeclare`, `defmatch`, `defrule`, `tellsimp`, `tellsimpafter`, `apply1`, `apply2`, `applyb1`, `remrule`

## 4. Implementation Tasks

1. **Canonical Ordering (`simp/great.rs`)**:
   - Port Maxima's total order `great(a, b)` / `orderlessp(a, b)` / `ordergreatp(a, b)` so sums and products canonicalize identically to Maxima 5.50.0 (fixing `fn:orderlessp` in `rtest1.mac` and `rtest_great.mac`).
2. **Canonical Simplifier (`simp/mod.rs`, `simp/power.rs`)**:
   - Implement n-ary flattening and coefficient collection for `+` and `*`, exact rational power simplification (`a^m * a^n`, `(a*b)^n` respecting `radexpand` & `domain`), `log(a*b)` respecting `logexpand`, `abs(x)` and `signum(x)` under `Assumptions`, and `sqrtdenest`.
   - Implement `floor`, `ceiling`, `round`, `truncate`, `min`, `max`, `mod`, `atan2(y, x)` quadrant rules (`rtest_atan2.mac`, `rtest_allnummod.mac`, `rtest_maxmin.mac`).
3. **Complete Trig & Hyperbolic Simplification (`simp/trig.rs`)**:
   - Fix all remaining `rtest_trig.mac` mismatches: `halfangles: true` sign factors on complex arguments (`sin((x+%i*y)/2)`, `cos(...)`, `sinh(...)`), reciprocal trig/hyperbolic functions (`sec`, `csc`, `cot`, `sech`, `csch`, `coth`, `asec`, `acsc`, `acot`, `asech`, `acsch`, `acoth`), `%piargs`, `%iargs`, `trigsign`, `logarc`, `trigrat`.
4. **User Pattern Matching (`pattern/`)**:
   - Implement `matchdeclare(var, pred)`, `defmatch`, `defrule`, `tellsimp`, `tellsimpafter`, `apply1`, `apply2`, `applyb1`, `remrule` with associative/commutative sum & product matching and cycle guards.

## 5. Upstream Test Suites & Passing Gate (`G-F03`)

Add `rtest_abs.mac`, `rtest_atan2.mac`, `rtest_log.mac`, `rtest_power.mac`, `rtest_sqrt.mac`, `rtest_sqdnst.mac`, `rtest_signum.mac`, `rtest_maxmin.mac`, `rtest_allnummod.mac`, `rtest_rules.mac`, and `rtest_great.mac` to `golden_parity.rs`.

- **Gate `G-F03` Thresholds (Total Pass Rate)**:
  - `rtest_trig.mac`: Total >= 85% (up from 51.3%)
  - `rtest_abs.mac`: Total >= 75%
  - `rtest_atan2.mac`: Total >= 80%
  - `rtest_sqrt.mac`: Total >= 70%
  - `rtest_sqdnst.mac`: Total >= 85%
  - `rtest_rules.mac`: Total >= 65%
  - `rtest_great.mac`: Total >= 90%
  - Zero regressions on `G-F01`–`G-F02` and `rules` provenance tests (`all_rule_provenances`).
