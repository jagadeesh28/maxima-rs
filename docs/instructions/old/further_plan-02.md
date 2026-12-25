# Phase F02 — Maxima Language Runtime, Evaluator, Control Flow & `nset` Collections

**Prerequisite:** Gate `G-F01` closed  
**Passing Gate:** `G-F02`

## 1. Objective & Rationale

Over **54% of the 2,820 tracked pairs** (and >70% of Maxima's full 100-suite `rtest*.mac` corpus) fail as `Unsupported` not because `sym-core` lacks math, but because `maxima-rs` has no Maxima language runtime. Currently `MacSession` in `tests/integration/golden_parity.rs` is a test-only ad-hoc string dispatcher. Promoting a real, pure-Rust Maxima evaluator into `sym-core/src/eval/` unlocks user-defined functions, control flow, lists/sets, `ev`/`map`/`apply`, and eliminates the single largest bottleneck to 1:1 parity.

## 2. Target Files

- **New Module**: `sym-core/src/eval/` (`mod.rs`, `value.rs`, `env.rs`, `builtins.rs`, `nset.rs`, `control.rs`), gated behind a new Cargo feature `eval` (included in `full`).
- **Updated**: `sym-core/src/parser/maxima.rs` (full statement/expression grammar for `:=`, `block`, `if/then/elseif/else`, `for/thru/step/in/while/do`, lists `[...]`, sets `{...}`, quoting `'expr`, `''expr`, string literals `"..."`, subscripted access `a[i]`).
- **Harness**: `tests/integration/golden_parity.rs` refactored to delegate directly to `sym_core::eval::Session`.

## 3. Maxima 5.50.0 Upstream References

- `References/maxima-5.50.0/src/mlisp.lisp` (2,674 LOC) — `meval`, `mapply1`, `mbind`, `mdefine`, `mprog` (`block`), `mcond`, `mdo`, `mdoin`
- `References/maxima-5.50.0/src/nparse.lisp` (1,924 LOC) — operator precedence, prefix/infix/postfix/matchfix syntax, `'` and `''`
- `References/maxima-5.50.0/src/nset.lisp` (1,404 LOC) — finite sets `{...}`, `union`, `intersection`, `setdifference`, `symmdifference`, `powerset`, `cartesian_product`, `subset`, `cardinality`, `every`, `some`, `extremal_subset`, `equiv_classes`
- `References/maxima-5.50.0/src/mstuff.lisp` & `src/comm.lisp` (1,207 LOC) — `makelist`, `append`, `cons`, `endcons`, `first`, `second`..`tenth`, `rest`, `last`, `length`, `reverse`, `sort`, `sublist`, `map`, `maplist`, `apply`, `args`, `op`, `part`, `inpart`, `subst`, `psubst`, `sublis`, `freeof`
- `References/maxima-5.50.0/src/suprv1.lisp` (868 LOC) — `kill`, `reset`, `errcatch`, `ev`, `eval`, `nouns`, `noeval`

## 4. Implementation Tasks

1. **Core `Value` & Environment (`eval/value.rs`, `eval/env.rs`)**:
   - Define `Value`: `Expr(Expr)`, `List(Vec<Value>)`, `Set(BTreeSet<Value>)`, `Eq(Box<Value>, Box<Value>)`, `Bool(bool)`, `Str(String)`, `Symbol(String)`, `Lambda(Vec<String>, Stmt)`, `Struct(String, Vec<(String, Value)>)`, `Done`.
   - Implement scoped variable/function bindings with Maxima dynamic scoping in `block([x, y: 1], ...)`, `local(...)`, `kill(...)`, `reset(...)`, and `errcatch(...)` (returning `[]` on error, `[val]` on success).
2. **Parser & AST Extension (`parser/maxima.rs`)**:
   - Parse `:=` user function definitions, `lambda([x], body)`, `if c then a elseif c2 then b else d`, `for i: a thru b step s do body`, `for x in list do body`, `while cond do body`, `return(val)`, `and`/`or`/`not`, `#` (not equal), `<`, `<=`, `>`, `>=`, string literals, and `{a, b, c}` set literals.
   - Enforce recursion depth limit (`256`) and poll `crate::cancel::is_cancelled()` on every loop iteration and function call.
3. **List, Functional & Introspection Builtins (`eval/builtins.rs`)**:
   - Implement `map`, `maplist`, `apply`, `makelist`, `create_list`, `append`, `cons`, `endcons`, `first`..`tenth`, `last`, `rest`, `length`, `reverse`, `sort`, `unique`, `sublist`, `member`, `delete`, `assoc`, `op`, `args`, `part`, `inpart`, `atom`, `symbolp`, `numberp`, `integerp`, `evenp`, `oddp`, `listp`, `setp`, `matrixp`, `freeof`, `ev` (flags + local bindings + `nouns` + `numer` + `float` + `expand` + `ratsimp`).
4. **Full `nset` Implementation (`eval/nset.rs`)**:
   - Implement canonical set construction (`setify`, `listify`), `union`, `intersection`, `setdifference`, `symmdifference`, `subsetp`, `disjointp`, `elementp`, `adjoin`, `disjoin`, `cardinality`, `powerset`, `permutations`, `cartesian_product`, `every`, `some`, `flatten`, `full_listify`.
5. **Wire `golden_parity.rs` to `sym_core::eval::Session`**:
   - Replace ad-hoc string splitting in `MacSession` with `sym_core::eval::Session` so test behavior matches real library behavior 1:1.

## 5. Upstream Test Suites & Passing Gate (`G-F02`)

Add `rtest1a.mac`, `rtest2.mac`, `rtest_boolean.mac`, `rtest_everysome.mac`, `rtest_map.mac`, `rtest_mset.mac`, and `rtestnset.mac` to `golden_parity.rs`.

- **Gate `G-F02` Thresholds (Total Pass Rate = `passed / total_pairs`)**:
  - `rtest1.mac`: Total >= 65% (up from 9.1%), Supported >= 85%
  - `rtest_boolean.mac`: Total >= 80%
  - `rtest_everysome.mac`: Total >= 80%
  - `rtest_map.mac`: Total >= 75%
  - `rtestnset.mac`: Total >= 70%
  - Zero regressions on `G-F01` gates; `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean; `--no-default-features --features eval` builds cleanly.
