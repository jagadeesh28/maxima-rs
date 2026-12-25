//! User pattern matching & rule rewrite engine (`matcom.lisp` / `matrun.lisp`).
//!
//! Provides:
//! - `matchdeclare` predicate declarations ([`matchdeclare::MatchPred`], [`matchdeclare::MatchEnv`])
//! - `defmatch`, `defrule`, `tellsimp`, `tellsimpafter`, `remrule`
//! - `apply1`, `apply2`, `applyb1` with cycle guards and cooperative cancellation.

pub mod matchdeclare;
pub mod rules;

pub use matchdeclare::{MatchEnv, MatchPred};
pub use rules::{
    Bindings, PatternEngine, RuleDef, RuleKind, apply_rule_once, apply_rule_once_with_eval,
    apply_rules_with_eval, apply_top_down_fixed_with_eval, match_expr, match_expr_with_eval,
    subst_bindings,
};
