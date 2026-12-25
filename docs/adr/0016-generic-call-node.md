# ADR-0016: Generic `Expr::Call(String, Vec<Expr>)` Node for Uninterpreted Symbolic Calls

- **Status:** Accepted
- **Date:** 2026-12-25
- **Scope:** `sym-core/src/expr.rs`, `sym-core/src/simp/`, `sym-core/src/pattern/`, `sym-core/src/eval/`

## Context

Maxima represents arbitrary uninterpreted symbolic function applications (`f(x)`, `foo1(a, b)`, `gamma(v+1)`, `a . b`, `a^^7`) as structured compound expressions whose operator and argument list remain inspectable and transformable by algebraic simplification, `orderlessp`/`great`, differentiation, substitution, and pattern matching (`tellsimp`, `tellsimpafter`, `defrule`, `defmatch`).

Previously, `sym-core/src/eval/builtins.rs` fell back to string-mangled leaves such as `Expr::var("foo1(x)")`, which prevented:
- Structural argument simplification and substitution inside calls.
- Pattern matching over operator heads and argument sub-trees.
- Accurate `great` ordering comparing operator name and argument tuples.
- Clean interoperability with arithmetic (`1 / gamma(v+1)`, `a^(b*d) / (b*f(c))`).

## Decision

Add a dedicated variant `Expr::Call(String, Vec<Expr>)` to `sym_core::expr::Expr` representing an uninterpreted symbolic function call with its operator name and argument list.

## Consequences

- `Display` formats `Expr::Call(name, args)` as `name(a1, a2, ...)`.
- `node_count`, `variables`, `subst_expr`, `simp_inner`, and `cmp_great` recurse structurally into `args`.
- `differentiate` applies the chain rule / preserves a symbolic `Derivative` noun form.
- `egg` e-graph conversion treats `Expr::Call` as an opaque symbol leaf when `egraph` is active.
- Evaluator call paths construct `Expr::Call` instead of string-mangling `Expr::Var`.
