//! Rule definitions, AC matching for `+`/`*`, and application strategies
//! (`defmatch`, `defrule`, `tellsimp`, `tellsimpafter`, `apply1`, `apply2`, `applyb1`, `remrule`).
//!
//! References:
//! - `References/maxima-5.50.0/src/matcom.lisp`
//! - `References/maxima-5.50.0/src/matrun.lisp`

use std::collections::BTreeMap;

use crate::expr::Expr;
use crate::pattern::matchdeclare::MatchEnv;
use crate::simp::{alike1, flatten_add, flatten_mul, simp};

/// Binding map produced by a successful pattern match.
pub type Bindings = BTreeMap<String, Expr>;

/// Kind of Maxima pattern rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// Named pattern matcher returning bindings (`defmatch`).
    DefMatch,
    /// Named rewrite rule (`defrule`).
    DefRule,
    /// Simplifier rule applied before built-in simplification (`tellsimp`).
    TellSimp,
    /// Simplifier rule applied after built-in simplification (`tellsimpafter`).
    TellSimpAfter,
}

/// A compiled symbolic pattern rule.
#[derive(Debug, Clone)]
pub struct RuleDef {
    pub name: String,
    pub kind: RuleKind,
    pub pattern: Expr,
    pub replacement: Option<Expr>,
    /// Variables that were declared via `matchdeclare` at definition time.
    pub env_snapshot: MatchEnv,
}

/// Maximum rewrite applications per `apply1`/`apply2`/`applyb1` pass to prevent infinite loops.
const MAX_RULE_ITERATIONS: usize = 128;

/// Match `pattern` against `target` using the predicate declarations in `env`.
///
/// Supports literal matching, predicate-guarded pattern variables, repeated-variable
/// consistency checks (`alike1`), and associative/commutative matching on `+` and `*`.
pub fn match_expr(pattern: &Expr, target: &Expr, env: &MatchEnv) -> Option<Bindings> {
    match_expr_with_eval(pattern, target, env, &mut |_, _| false)
}

/// Match `pattern` against `target`, calling `eval_custom(pred_name, expr)` for
/// [`crate::pattern::MatchPred::Custom`] predicates.
pub fn match_expr_with_eval<F>(
    pattern: &Expr,
    target: &Expr,
    env: &MatchEnv,
    eval_custom: &mut F,
) -> Option<Bindings>
where
    F: FnMut(&str, &Expr) -> bool,
{
    let mut bindings = Bindings::new();
    if match_inner(pattern, target, env, &mut bindings, 0, eval_custom) {
        Some(bindings)
    } else {
        None
    }
}

fn match_inner<F>(
    pat: &Expr,
    tgt: &Expr,
    env: &MatchEnv,
    bindings: &mut Bindings,
    depth: usize,
    eval_custom: &mut F,
) -> bool
where
    F: FnMut(&str, &Expr) -> bool,
{
    if depth > 64 || crate::cancel::is_cancelled() {
        return false;
    }

    // Pattern variable?
    if let Expr::Var(name) = pat
        && let Some(pred) = env.get(name)
    {
        if let Some(existing) = bindings.get(name) {
            return alike1(existing, tgt);
        }
        let ok = pred.matches_with_eval(tgt, eval_custom);
        if ok {
            bindings.insert(name.clone(), tgt.clone());
            return true;
        }
        return false;
    }

    // Exact match fast path.
    if alike1(pat, tgt) {
        return true;
    }

    // Commutative / associative matching for n-ary Add.
    if matches!(pat, Expr::Add(_, _)) {
        let p_terms = flatten_add(pat);
        if matches!(tgt, Expr::Add(_, _)) {
            let t_terms = flatten_add(tgt);
            if match_ac_list(
                &p_terms,
                &t_terms,
                env,
                bindings,
                depth + 1,
                true,
                eval_custom,
            ) {
                return true;
            }
        } else {
            // Maxima identity-element fallback: `xx + yy` matches `tgt` as `0 + tgt`
            let t_terms = vec![Expr::int(0), tgt.clone()];
            if match_ac_list(
                &p_terms,
                &t_terms,
                env,
                bindings,
                depth + 1,
                true,
                eval_custom,
            ) {
                return true;
            }
        }
    }

    // Commutative / associative matching for n-ary Mul.
    if matches!(pat, Expr::Mul(_, _)) {
        let p_factors = flatten_mul(pat);
        if matches!(tgt, Expr::Mul(_, _)) {
            let t_factors = flatten_mul(tgt);
            if match_ac_list(
                &p_factors,
                &t_factors,
                env,
                bindings,
                depth + 1,
                false,
                eval_custom,
            ) {
                return true;
            }
        } else {
            // Maxima identity-element fallback: `xx * yy` matches `tgt` as `1 * tgt`
            let t_factors = vec![Expr::int(1), tgt.clone()];
            if match_ac_list(
                &p_factors,
                &t_factors,
                env,
                bindings,
                depth + 1,
                false,
                eval_custom,
            ) {
                return true;
            }
        }
    }

    // Structural recursion.
    match (pat, tgt) {
        (Expr::Sub(pa, pb), Expr::Sub(ta, tb))
        | (Expr::Div(pa, pb), Expr::Div(ta, tb))
        | (Expr::Pow(pa, pb), Expr::Pow(ta, tb))
        | (Expr::Atan2(pa, pb), Expr::Atan2(ta, tb))
        | (Expr::Derivative(pa, pb), Expr::Derivative(ta, tb))
        | (Expr::Integral(pa, pb), Expr::Integral(ta, tb)) => {
            let snap = bindings.clone();
            if match_inner(pa, ta, env, bindings, depth + 1, eval_custom)
                && match_inner(pb, tb, env, bindings, depth + 1, eval_custom)
            {
                true
            } else {
                *bindings = snap;
                false
            }
        }
        (Expr::Neg(pa), Expr::Neg(ta))
        | (Expr::Sin(pa), Expr::Sin(ta))
        | (Expr::Cos(pa), Expr::Cos(ta))
        | (Expr::Tan(pa), Expr::Tan(ta))
        | (Expr::Exp(pa), Expr::Exp(ta))
        | (Expr::Ln(pa), Expr::Ln(ta))
        | (Expr::Sqrt(pa), Expr::Sqrt(ta))
        | (Expr::Sinh(pa), Expr::Sinh(ta))
        | (Expr::Cosh(pa), Expr::Cosh(ta))
        | (Expr::Tanh(pa), Expr::Tanh(ta))
        | (Expr::Asin(pa), Expr::Asin(ta))
        | (Expr::Acos(pa), Expr::Acos(ta))
        | (Expr::Atan(pa), Expr::Atan(ta))
        | (Expr::Abs(pa), Expr::Abs(ta))
        | (Expr::Factorial(pa), Expr::Factorial(ta)) => {
            match_inner(pa, ta, env, bindings, depth + 1, eval_custom)
        }
        #[cfg(feature = "specfn")]
        (Expr::SpecialFn(kp, ap), Expr::SpecialFn(kt, at)) if kp == kt && ap.len() == at.len() => {
            let snap = bindings.clone();
            for (pa, ta) in ap.iter().zip(at.iter()) {
                if !match_inner(pa, ta, env, bindings, depth + 1, eval_custom) {
                    *bindings = snap;
                    return false;
                }
            }
            true
        }
        (Expr::Call(np, ap), Expr::Call(nt, at))
            if (np == nt || env.is_declared(np)) && ap.len() == at.len() =>
        {
            let snap = bindings.clone();
            if np != nt {
                let head_expr = Expr::var(nt);
                if let Some(prev) = bindings.get(np) {
                    if !alike1(prev, &head_expr) {
                        return false;
                    }
                } else if let Some(pred) = env.get(np)
                    && pred.matches_with_eval(&head_expr, eval_custom)
                {
                    bindings.insert(np.clone(), head_expr);
                } else {
                    return false;
                }
            }
            for (pa, ta) in ap.iter().zip(at.iter()) {
                if !match_inner(pa, ta, env, bindings, depth + 1, eval_custom) {
                    *bindings = snap;
                    return false;
                }
            }
            true
        }
        (Expr::Call(np, ap), tgt) if ap.len() == 1 && env.is_declared(np) => {
            let builtin = match tgt {
                Expr::Ln(a) => Some(("log", a.as_ref())),
                Expr::Sin(a) => Some(("sin", a.as_ref())),
                Expr::Cos(a) => Some(("cos", a.as_ref())),
                Expr::Tan(a) => Some(("tan", a.as_ref())),
                Expr::Sinh(a) => Some(("sinh", a.as_ref())),
                Expr::Cosh(a) => Some(("cosh", a.as_ref())),
                Expr::Tanh(a) => Some(("tanh", a.as_ref())),
                Expr::Asin(a) => Some(("asin", a.as_ref())),
                Expr::Acos(a) => Some(("acos", a.as_ref())),
                Expr::Atan(a) => Some(("atan", a.as_ref())),
                Expr::Exp(a) => Some(("exp", a.as_ref())),
                Expr::Sqrt(a) => Some(("sqrt", a.as_ref())),
                Expr::Abs(a) => Some(("abs", a.as_ref())),
                _ => None,
            };
            let Some((fn_name, arg)) = builtin else {
                return false;
            };
            let snap = bindings.clone();
            let head_expr = Expr::var(fn_name);
            if let Some(prev) = bindings.get(np) {
                if !alike1(prev, &head_expr) {
                    return false;
                }
            } else if let Some(pred) = env.get(np)
                && pred.matches_with_eval(&head_expr, eval_custom)
            {
                bindings.insert(np.clone(), head_expr);
            } else {
                return false;
            }
            if !match_inner(&ap[0], arg, env, bindings, depth + 1, eval_custom) {
                *bindings = snap;
                return false;
            }
            true
        }
        _ => false,
    }
}

/// Backtracking associative/commutative matcher for flattened `+` or `*` slices.
fn match_ac_list<F>(
    pat_items: &[Expr],
    tgt_items: &[Expr],
    env: &MatchEnv,
    bindings: &mut Bindings,
    depth: usize,
    is_add: bool,
    eval_custom: &mut F,
) -> bool
where
    F: FnMut(&str, &Expr) -> bool,
{
    if pat_items.is_empty() {
        return tgt_items.is_empty();
    }
    if crate::cancel::is_cancelled() || depth > 64 {
        return false;
    }
    let first_pat = &pat_items[0];
    let rest_pat = &pat_items[1..];

    // If this is the last pattern item and it's a declared pattern variable,
    // bind it to the combined remaining target items (associative catch-all).
    if rest_pat.is_empty()
        && let Expr::Var(name) = first_pat
        && let Some(pred) = env.get(name)
    {
        if tgt_items.is_empty() {
            return false;
        }
        let combined = fold_ac(tgt_items, is_add);
        if let Some(existing) = bindings.get(name) {
            return alike1(existing, &combined);
        }
        if pred.matches_with_eval(&combined, eval_custom) {
            bindings.insert(name.clone(), combined);
            return true;
        }
        return false;
    }

    // Try matching `first_pat` against each remaining target item.
    for (i, cand) in tgt_items.iter().enumerate() {
        let snap = bindings.clone();
        if match_inner(first_pat, cand, env, bindings, depth + 1, eval_custom) {
            let mut rem = Vec::with_capacity(tgt_items.len() - 1);
            rem.extend_from_slice(&tgt_items[..i]);
            rem.extend_from_slice(&tgt_items[i + 1..]);
            if match_ac_list(
                rest_pat,
                &rem,
                env,
                bindings,
                depth + 1,
                is_add,
                eval_custom,
            ) {
                return true;
            }
        }
        *bindings = snap;
    }
    false
}

fn fold_ac(items: &[Expr], is_add: bool) -> Expr {
    let first = items[0].clone();
    items[1..].iter().cloned().fold(first, |acc, x| {
        if is_add {
            Expr::add(acc, x)
        } else {
            Expr::mul(acc, x)
        }
    })
}

/// Substitute pattern variable bindings into a replacement expression.
pub fn subst_bindings(expr: &Expr, bindings: &Bindings) -> Expr {
    match expr {
        Expr::Var(s) => bindings.get(s).cloned().unwrap_or_else(|| expr.clone()),
        Expr::Const(_) | Expr::Pi | Expr::E => expr.clone(),
        #[cfg(feature = "complex")]
        Expr::I => expr.clone(),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => expr.clone(),
        Expr::Add(a, b) => Expr::add(subst_bindings(a, bindings), subst_bindings(b, bindings)),
        Expr::Sub(a, b) => Expr::sub(subst_bindings(a, bindings), subst_bindings(b, bindings)),
        Expr::Mul(a, b) => Expr::mul(subst_bindings(a, bindings), subst_bindings(b, bindings)),
        Expr::Div(a, b) => Expr::div(subst_bindings(a, bindings), subst_bindings(b, bindings)),
        Expr::Pow(a, b) => Expr::pow(subst_bindings(a, bindings), subst_bindings(b, bindings)),
        Expr::Neg(a) => Expr::neg(subst_bindings(a, bindings)),
        Expr::Sin(a) => Expr::sin(subst_bindings(a, bindings)),
        Expr::Cos(a) => Expr::cos(subst_bindings(a, bindings)),
        Expr::Tan(a) => Expr::tan(subst_bindings(a, bindings)),
        Expr::Exp(a) => Expr::exp(subst_bindings(a, bindings)),
        Expr::Ln(a) => Expr::ln(subst_bindings(a, bindings)),
        Expr::Sqrt(a) => Expr::sqrt(subst_bindings(a, bindings)),
        Expr::Sinh(a) => Expr::sinh(subst_bindings(a, bindings)),
        Expr::Cosh(a) => Expr::cosh(subst_bindings(a, bindings)),
        Expr::Tanh(a) => Expr::tanh(subst_bindings(a, bindings)),
        Expr::Asin(a) => Expr::asin(subst_bindings(a, bindings)),
        Expr::Acos(a) => Expr::acos(subst_bindings(a, bindings)),
        Expr::Atan(a) => Expr::atan(subst_bindings(a, bindings)),
        Expr::Abs(a) => Expr::abs(subst_bindings(a, bindings)),
        Expr::Atan2(y, x) => Expr::atan2(subst_bindings(y, bindings), subst_bindings(x, bindings)),
        Expr::Factorial(a) => Expr::factorial(subst_bindings(a, bindings)),
        Expr::Derivative(a, b) => {
            Expr::derivative(subst_bindings(a, bindings), subst_bindings(b, bindings))
        }
        Expr::Integral(a, b) => {
            Expr::integral(subst_bindings(a, bindings), subst_bindings(b, bindings))
        }
        Expr::Sum(e, v, lo, hi) => Expr::sum(
            subst_bindings(e, bindings),
            subst_bindings(v, bindings),
            subst_bindings(lo, bindings),
            subst_bindings(hi, bindings),
        ),
        Expr::Matrix(rows) => Expr::matrix(
            rows.iter()
                .map(|r| r.iter().map(|c| subst_bindings(c, bindings)).collect())
                .collect(),
        ),
        Expr::Tensor(_, _) => expr.clone(),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(k, args) => Expr::SpecialFn(
            *k,
            args.iter().map(|a| subst_bindings(a, bindings)).collect(),
        ),
        Expr::Call(name, args) => {
            let new_name = match bindings.get(name) {
                Some(Expr::Var(n)) => n.clone(),
                _ => name.clone(),
            };
            Expr::Call(
                new_name,
                args.iter().map(|a| subst_bindings(a, bindings)).collect(),
            )
        }
    }
}

/// Attempt to apply a single rule once at the top level.
pub fn apply_rule_once(rule: &RuleDef, expr: &Expr) -> Option<Expr> {
    apply_rule_once_with_eval(rule, expr, &mut |_, _| false)
}

/// Attempt to apply a single rule once at the top level, using `eval_custom`
/// for custom `matchdeclare` predicates.
pub fn apply_rule_once_with_eval<F>(
    rule: &RuleDef,
    expr: &Expr,
    eval_custom: &mut F,
) -> Option<Expr>
where
    F: FnMut(&str, &Expr) -> bool,
{
    let rhs = rule.replacement.as_ref()?;
    let bindings = match_expr_with_eval(&rule.pattern, expr, &rule.env_snapshot, eval_custom)?;
    Some(simp(&subst_bindings(rhs, &bindings)))
}

/// Map a transformation function to the immediate subexpressions of `expr`.
fn map_children(expr: &Expr, f: &mut dyn FnMut(&Expr) -> Expr) -> Expr {
    match expr {
        Expr::Add(a, b) => Expr::add(f(a), f(b)),
        Expr::Sub(a, b) => Expr::sub(f(a), f(b)),
        Expr::Mul(a, b) => Expr::mul(f(a), f(b)),
        Expr::Div(a, b) => Expr::div(f(a), f(b)),
        Expr::Pow(a, b) => Expr::pow(f(a), f(b)),
        Expr::Neg(a) => Expr::neg(f(a)),
        Expr::Sin(a) => Expr::sin(f(a)),
        Expr::Cos(a) => Expr::cos(f(a)),
        Expr::Tan(a) => Expr::tan(f(a)),
        Expr::Exp(a) => Expr::exp(f(a)),
        Expr::Ln(a) => Expr::ln(f(a)),
        Expr::Sqrt(a) => Expr::sqrt(f(a)),
        Expr::Sinh(a) => Expr::sinh(f(a)),
        Expr::Cosh(a) => Expr::cosh(f(a)),
        Expr::Tanh(a) => Expr::tanh(f(a)),
        Expr::Asin(a) => Expr::asin(f(a)),
        Expr::Acos(a) => Expr::acos(f(a)),
        Expr::Atan(a) => Expr::atan(f(a)),
        Expr::Abs(a) => Expr::abs(f(a)),
        Expr::Atan2(y, x) => Expr::atan2(f(y), f(x)),
        Expr::Factorial(a) => Expr::factorial(f(a)),
        Expr::Derivative(a, b) => Expr::derivative(f(a), f(b)),
        Expr::Integral(a, b) => Expr::integral(f(a), f(b)),
        Expr::Sum(e, v, lo, hi) => Expr::sum(f(e), f(v), f(lo), f(hi)),
        Expr::Matrix(rows) => {
            let mut new_rows = Vec::with_capacity(rows.len());
            for r in rows {
                let mut new_row = Vec::with_capacity(r.len());
                for c in r {
                    new_row.push(f(c));
                }
                new_rows.push(new_row);
            }
            Expr::matrix(new_rows)
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(k, args) => Expr::SpecialFn(*k, args.iter().map(f).collect()),
        Expr::Call(name, args) => Expr::Call(name.clone(), args.iter().map(f).collect()),
        _ => expr.clone(),
    }
}

/// Stateful registry of declared pattern variables and user rules.
#[derive(Debug, Clone, Default)]
pub struct PatternEngine {
    pub match_env: MatchEnv,
    pub rules: BTreeMap<String, RuleDef>,
    pub tellsimp_order: Vec<String>,
    pub tellsimpafter_order: Vec<String>,
}

impl PatternEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn defmatch(&mut self, name: impl Into<String>, pattern: Expr) {
        let name = name.into();
        let def = RuleDef {
            name: name.clone(),
            kind: RuleKind::DefMatch,
            pattern,
            replacement: None,
            env_snapshot: self.match_env.clone(),
        };
        self.rules.insert(name, def);
    }

    pub fn defrule(&mut self, name: impl Into<String>, pattern: Expr, replacement: Expr) {
        let name = name.into();
        let def = RuleDef {
            name: name.clone(),
            kind: RuleKind::DefRule,
            pattern,
            replacement: Some(replacement),
            env_snapshot: self.match_env.clone(),
        };
        self.rules.insert(name, def);
    }

    pub fn tellsimp(&mut self, name: impl Into<String>, pattern: Expr, replacement: Expr) {
        let name = name.into();
        let def = RuleDef {
            name: name.clone(),
            kind: RuleKind::TellSimp,
            pattern,
            replacement: Some(replacement),
            env_snapshot: self.match_env.clone(),
        };
        self.rules.insert(name.clone(), def);
        self.tellsimp_order.retain(|n| n != &name);
        self.tellsimp_order.push(name);
    }

    pub fn tellsimpafter(&mut self, name: impl Into<String>, pattern: Expr, replacement: Expr) {
        let name = name.into();
        let def = RuleDef {
            name: name.clone(),
            kind: RuleKind::TellSimpAfter,
            pattern,
            replacement: Some(replacement),
            env_snapshot: self.match_env.clone(),
        };
        self.rules.insert(name.clone(), def);
        self.tellsimpafter_order.retain(|n| n != &name);
        self.tellsimpafter_order.push(name);
    }

    pub fn remrule(&mut self, name: &str) -> bool {
        self.tellsimp_order.retain(|n| n != name);
        self.tellsimpafter_order.retain(|n| n != name);
        self.rules.remove(name).is_some()
    }

    pub fn apply_tellsimp(&self, expr: &Expr) -> Expr {
        let names: Vec<&str> = self.tellsimp_order.iter().map(String::as_str).collect();
        self.apply1(expr, &names)
    }

    pub fn apply_tellsimpafter(&self, expr: &Expr) -> Expr {
        let names: Vec<&str> = self
            .tellsimpafter_order
            .iter()
            .map(String::as_str)
            .collect();
        self.apply1(expr, &names)
    }

    pub fn tellsimp_rules(&self) -> Vec<RuleDef> {
        self.tellsimp_order
            .iter()
            .filter_map(|n| self.rules.get(n).cloned())
            .collect()
    }

    pub fn tellsimpafter_rules(&self) -> Vec<RuleDef> {
        self.tellsimpafter_order
            .iter()
            .filter_map(|n| self.rules.get(n).cloned())
            .collect()
    }

    /// `apply1(expr, r1, r2, ...)`: apply `r1` repeatedly top-down to fixed point, then `r2`, etc.
    pub fn apply1(&self, expr: &Expr, rule_names: &[&str]) -> Expr {
        let mut cur = expr.clone();
        for name in rule_names {
            let Some(rule) = self.rules.get(*name) else {
                continue;
            };
            cur = apply_top_down_fixed(rule, &cur);
        }
        cur
    }

    /// `apply2(expr, r1, r2, ...)`: at each node try `r1`, else `r2`, etc., top-down to fixed point.
    pub fn apply2(&self, expr: &Expr, rule_names: &[&str]) -> Expr {
        let rules: Vec<&RuleDef> = rule_names
            .iter()
            .filter_map(|n| self.rules.get(*n))
            .collect();
        let mut cur = expr.clone();
        for _ in 0..MAX_RULE_ITERATIONS {
            if crate::cancel::is_cancelled() {
                break;
            }
            let next = apply2_once(&rules, &cur);
            if next == cur {
                break;
            }
            cur = next;
        }
        cur
    }

    /// `applyb1(expr, r1, r2, ...)`: apply `r1` repeatedly bottom-up to fixed point, then `r2`, etc.
    pub fn applyb1(&self, expr: &Expr, rule_names: &[&str]) -> Expr {
        let mut cur = expr.clone();
        for name in rule_names {
            let Some(rule) = self.rules.get(*name) else {
                continue;
            };
            cur = apply_bottom_up_fixed(rule, &cur);
        }
        cur
    }
}

fn apply_top_down_fixed(rule: &RuleDef, expr: &Expr) -> Expr {
    apply_top_down_fixed_with_eval(rule, expr, &mut |_, _| false)
}

/// Apply a single rule top-down to fixed point using `eval_custom` for
/// [`crate::pattern::MatchPred::Custom`] predicates.
pub fn apply_top_down_fixed_with_eval<F>(rule: &RuleDef, expr: &Expr, eval_custom: &mut F) -> Expr
where
    F: FnMut(&str, &Expr) -> bool,
{
    let mut cur = expr.clone();
    for _ in 0..MAX_RULE_ITERATIONS {
        if crate::cancel::is_cancelled() {
            break;
        }
        let next = apply_top_down_step_with_eval(rule, &cur, eval_custom);
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

/// Apply a slice of rules in order (top-down fixed point each) using `eval_custom`.
pub fn apply_rules_with_eval<F>(rules: &[RuleDef], expr: &Expr, eval_custom: &mut F) -> Expr
where
    F: FnMut(&str, &Expr) -> bool,
{
    let mut cur = expr.clone();
    for rule in rules {
        cur = apply_top_down_fixed_with_eval(rule, &cur, eval_custom);
    }
    cur
}

fn apply_top_down_step_with_eval<F>(rule: &RuleDef, expr: &Expr, eval_custom: &mut F) -> Expr
where
    F: FnMut(&str, &Expr) -> bool,
{
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    if let Some(replaced) = apply_rule_once_with_eval(rule, expr, eval_custom) {
        return replaced;
    }
    map_children(expr, &mut |child| {
        apply_top_down_step_with_eval(rule, child, &mut *eval_custom)
    })
}

fn apply2_once(rules: &[&RuleDef], expr: &Expr) -> Expr {
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    for r in rules {
        if let Some(replaced) = apply_rule_once(r, expr) {
            return replaced;
        }
    }
    map_children(expr, &mut |child| apply2_once(rules, child))
}

fn apply_bottom_up_fixed(rule: &RuleDef, expr: &Expr) -> Expr {
    let mut cur = expr.clone();
    for _ in 0..MAX_RULE_ITERATIONS {
        if crate::cancel::is_cancelled() {
            break;
        }
        let next = apply_bottom_up_step(rule, &cur);
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

fn apply_bottom_up_step(rule: &RuleDef, expr: &Expr) -> Expr {
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    let mapped = map_children(expr, &mut |child| apply_bottom_up_step(rule, child));
    apply_rule_once(rule, &mapped).unwrap_or(mapped)
}
