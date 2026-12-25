//! Deductive inference and assumptions engine.
//!
//! Citations:
//! - Maxima 5.50: `src/compar.lisp` (`assume`, `forget`, `is`, `csign`, `asksign`, `compar-facts`).
//! - Maxima 5.50: `src/db.lisp` (`newcontext`, `supcontext`, `killcontext`, `activate`, `deactivate`).
//! - Maxima 5.50: `src/askp.lisp` (`ask-prop`, `asksign`).
//! - ADR-0011: Special Functions, Operational Laplace Transforms, and Scoped Assumptions Architecture.

pub mod context;
pub mod db;
pub mod declare;
pub mod sign;

pub use context::ContextStore;
pub use db::{Comparison, Fact, PredicateResult, Sign};
pub use declare::{PropertyKind, featurep, nonscalarp, scalarp};

use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use db::Bound;
use num_traits::Zero;
use std::collections::{HashMap, HashSet};

/// Scoped, immutable, thread-safe mathematical assumptions context.
///
/// Contains an inequality DAG, interval bounds database, and property classification.
/// Conforms to ADR-0011 (no global mutable state, safe for concurrent execution).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Assumptions {
    facts: Vec<Fact>,
    pub(crate) var_bounds: HashMap<String, Bound>,
    pub(crate) var_props: HashMap<String, HashSet<PropertyKind>>,
    /// Normalized directed inequality edges `(u, strict, v)` meaning `u > v` (if strict) or `u >= v`.
    edges: Vec<(Expr, bool, Expr)>,
    /// Symmetric `!=` pairs.
    not_equals: HashSet<(Expr, Expr)>,
}

impl Assumptions {
    /// Create an empty assumptions context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an assumed fact, returning a new updated context or an error on contradiction.
    pub fn assume(&self, fact: Fact) -> Result<Self, String> {
        let mut new_ctx = self.clone();
        match &fact {
            Fact::Rel(lhs, op, rhs) => {
                new_ctx.apply_relation(lhs, *op, rhs)?;
            }
            Fact::Prop(expr, prop) => {
                new_ctx.apply_property(expr, *prop)?;
            }
        }
        new_ctx.facts.push(fact);
        Ok(new_ctx)
    }

    /// Assume a relational fact: `lhs op rhs`.
    pub fn assume_rel(&self, lhs: Expr, op: Comparison, rhs: Expr) -> Result<Self, String> {
        self.assume(Fact::Rel(lhs, op, rhs))
    }

    /// Assume a domain property: `kind(expr, prop)`.
    pub fn assume_prop(&self, expr: Expr, prop: PropertyKind) -> Result<Self, String> {
        self.assume(Fact::Prop(expr, prop))
    }

    /// Remove a declared property from a symbol (`remove(x, prop)`).
    pub fn remove_prop(&self, expr: &Expr, prop: PropertyKind) -> Self {
        let mut new_ctx = Assumptions::new();
        for f in &self.facts {
            if let Fact::Prop(e, p) = f
                && e == expr
                && *p == prop
            {
                continue;
            }
            if let Ok(updated) = new_ctx.assume(f.clone()) {
                new_ctx = updated;
            }
        }
        new_ctx
    }

    /// Return the explicitly declared properties for a variable name, if any.
    pub fn declared_props(&self, var: &str) -> Option<&HashSet<PropertyKind>> {
        self.var_props.get(var)
    }

    /// Remove an assumed fact, returning a new context rebuilt from remaining facts.
    pub fn forget(&self, fact: &Fact) -> Self {
        let mut new_ctx = Assumptions::new();
        for f in &self.facts {
            if f != fact
                && let Ok(updated) = new_ctx.assume(f.clone())
            {
                new_ctx = updated;
            }
        }
        new_ctx
    }

    /// List all currently assumed facts.
    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }

    /// Substitute assumed variable equalities (`equal(x, y)`) deterministically to help zero-testing.
    pub fn canonicalize_equal(&self, expr: &Expr) -> Expr {
        let mut eq_pairs: Vec<(&str, &Expr)> = Vec::new();
        for f in &self.facts {
            if let Fact::Rel(lhs, Comparison::Equal, rhs) = f {
                match (lhs, rhs) {
                    (Expr::Var(a), Expr::Var(b)) => {
                        if a > b {
                            eq_pairs.push((a.as_str(), rhs));
                        } else if b > a {
                            eq_pairs.push((b.as_str(), lhs));
                        }
                    }
                    (Expr::Var(a), other) if !other.variables().iter().any(|v| v == a) => {
                        eq_pairs.push((a.as_str(), other));
                    }
                    (other, Expr::Var(b)) if !other.variables().iter().any(|v| v == b) => {
                        eq_pairs.push((b.as_str(), other));
                    }
                    _ => {}
                }
            }
        }
        if eq_pairs.is_empty() {
            return expr.clone();
        }
        fn subst_var(expr: &Expr, var: &str, rep: &Expr) -> Expr {
            match expr {
                Expr::Var(v) if v == var => rep.clone(),
                Expr::Neg(a) => Expr::neg(subst_var(a, var, rep)),
                Expr::Abs(a) => Expr::abs(subst_var(a, var, rep)),
                Expr::Sqrt(a) => Expr::sqrt(subst_var(a, var, rep)),
                Expr::Exp(a) => Expr::exp(subst_var(a, var, rep)),
                Expr::Ln(a) => Expr::ln(subst_var(a, var, rep)),
                Expr::Sin(a) => Expr::sin(subst_var(a, var, rep)),
                Expr::Cos(a) => Expr::cos(subst_var(a, var, rep)),
                Expr::Tan(a) => Expr::tan(subst_var(a, var, rep)),
                Expr::Asin(a) => Expr::asin(subst_var(a, var, rep)),
                Expr::Acos(a) => Expr::acos(subst_var(a, var, rep)),
                Expr::Atan(a) => Expr::atan(subst_var(a, var, rep)),
                Expr::Sinh(a) => Expr::sinh(subst_var(a, var, rep)),
                Expr::Cosh(a) => Expr::cosh(subst_var(a, var, rep)),
                Expr::Tanh(a) => Expr::tanh(subst_var(a, var, rep)),
                Expr::Factorial(a) => Expr::factorial(subst_var(a, var, rep)),
                Expr::Add(a, b) => Expr::add(subst_var(a, var, rep), subst_var(b, var, rep)),
                Expr::Sub(a, b) => Expr::sub(subst_var(a, var, rep), subst_var(b, var, rep)),
                Expr::Mul(a, b) => Expr::mul(subst_var(a, var, rep), subst_var(b, var, rep)),
                Expr::Div(a, b) => Expr::div(subst_var(a, var, rep), subst_var(b, var, rep)),
                Expr::Pow(a, b) => Expr::pow(subst_var(a, var, rep), subst_var(b, var, rep)),
                Expr::Atan2(a, b) => Expr::atan2(subst_var(a, var, rep), subst_var(b, var, rep)),
                Expr::Call(name, args) => Expr::Call(
                    name.clone(),
                    args.iter().map(|a| subst_var(a, var, rep)).collect(),
                ),
                other => other.clone(),
            }
        }
        let mut cur = expr.clone();
        for _ in 0..8 {
            let mut changed = false;
            for &(var, rep) in &eq_pairs {
                let next = subst_var(&cur, var, rep);
                if next != cur {
                    cur = next;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        cur
    }

    /// Determine whether a predicate `lhs op rhs` is true, false, or unknown.
    ///
    /// Maxima `src/compar.lisp` (`$is`).
    pub fn is(&self, lhs: &Expr, op: Comparison, rhs: &Expr) -> PredicateResult {
        if lhs == rhs {
            return match op {
                Comparison::Equal
                | Comparison::GreaterThanOrEqual
                | Comparison::LessThanOrEqual => PredicateResult::True,
                Comparison::NotEqual | Comparison::GreaterThan | Comparison::LessThan => {
                    PredicateResult::False
                }
            };
        }

        // Congruence and monotonicity for unary/n-ary calls.
        if let (Expr::Call(f1, a1), Expr::Call(f2, a2)) = (lhs, rhs)
            && f1 == f2
            && a1.len() == a2.len()
        {
            if a1.len() == 1
                && let Some(props) = self.declared_props(f1)
            {
                if props.contains(&PropertyKind::Increasing) {
                    let res = self.is(&a1[0], op, &a2[0]);
                    if res != PredicateResult::Unknown {
                        return res;
                    }
                } else if props.contains(&PropertyKind::Decreasing) {
                    let res = self.is(&a2[0], op, &a1[0]);
                    if res != PredicateResult::Unknown {
                        return res;
                    }
                }
            }
            if op == Comparison::Equal
                && a1
                    .iter()
                    .zip(a2.iter())
                    .all(|(x, y)| self.is(x, Comparison::Equal, y) == PredicateResult::True)
            {
                return PredicateResult::True;
            }
        }
        // Congruence for equal(a, b) under assumed equalities (e.g. equal(f(i), f(j)) given assume(equal(i, j))).
        if op == Comparison::Equal {
            let congruent = match (lhs, rhs) {
                (Expr::Add(a1, b1), Expr::Add(a2, b2))
                | (Expr::Sub(a1, b1), Expr::Sub(a2, b2))
                | (Expr::Mul(a1, b1), Expr::Mul(a2, b2))
                | (Expr::Div(a1, b1), Expr::Div(a2, b2))
                | (Expr::Pow(a1, b1), Expr::Pow(a2, b2)) => {
                    (self.is(a1, Comparison::Equal, a2) == PredicateResult::True
                        && self.is(b1, Comparison::Equal, b2) == PredicateResult::True)
                        || (matches!(lhs, Expr::Add(_, _) | Expr::Mul(_, _))
                            && self.is(a1, Comparison::Equal, b2) == PredicateResult::True
                            && self.is(b1, Comparison::Equal, a2) == PredicateResult::True)
                }
                _ => false,
            };
            if congruent {
                return PredicateResult::True;
            }
        }

        // Direct interval check if lhs is Var and rhs is Const
        if let (Expr::Var(v), Expr::Const(r)) = (lhs, rhs)
            && let Some(b) = self.var_bounds.get(v)
        {
            if let Some((l_val, l_strict)) = &b.lower
                && l_val >= r
            {
                match op {
                    Comparison::GreaterThan if l_val > r || *l_strict => {
                        return PredicateResult::True;
                    }
                    Comparison::GreaterThanOrEqual => return PredicateResult::True,
                    Comparison::LessThan => return PredicateResult::False,
                    Comparison::LessThanOrEqual if l_val > r || *l_strict => {
                        return PredicateResult::False;
                    }
                    Comparison::Equal if l_val > r || *l_strict => {
                        return PredicateResult::False;
                    }
                    Comparison::NotEqual if l_val > r || *l_strict => {
                        return PredicateResult::True;
                    }
                    _ => {}
                }
            }
            if let Some((u_val, u_strict)) = &b.upper
                && u_val <= r
            {
                match op {
                    Comparison::LessThan if u_val < r || *u_strict => {
                        return PredicateResult::True;
                    }
                    Comparison::LessThanOrEqual => return PredicateResult::True,
                    Comparison::GreaterThan => return PredicateResult::False,
                    Comparison::GreaterThanOrEqual if u_val < r || *u_strict => {
                        return PredicateResult::False;
                    }
                    Comparison::Equal if u_val < r || *u_strict => {
                        return PredicateResult::False;
                    }
                    Comparison::NotEqual if u_val < r || *u_strict => {
                        return PredicateResult::True;
                    }
                    _ => {}
                }
            }
        }

        // Transitive DAG reachability check (supports >, >=, <, <=, =, != and negation)
        match op {
            Comparison::GreaterThan => {
                if self.dag_path(lhs, rhs) == Some(true) {
                    return PredicateResult::True;
                }
                if self.dag_path(rhs, lhs).is_some() {
                    return PredicateResult::False;
                }
            }
            Comparison::GreaterThanOrEqual => {
                if self.dag_path(lhs, rhs).is_some() {
                    return PredicateResult::True;
                }
                if self.dag_path(rhs, lhs) == Some(true) {
                    return PredicateResult::False;
                }
            }
            Comparison::LessThan => {
                if self.dag_path(rhs, lhs) == Some(true) {
                    return PredicateResult::True;
                }
                if self.dag_path(lhs, rhs).is_some() {
                    return PredicateResult::False;
                }
            }
            Comparison::LessThanOrEqual => {
                if self.dag_path(rhs, lhs).is_some() {
                    return PredicateResult::True;
                }
                if self.dag_path(lhs, rhs) == Some(true) {
                    return PredicateResult::False;
                }
            }
            Comparison::Equal => {
                if self.dag_path(lhs, rhs) == Some(false) && self.dag_path(rhs, lhs) == Some(false)
                {
                    return PredicateResult::True;
                }
                if self.dag_path(lhs, rhs) == Some(true)
                    || self.dag_path(rhs, lhs) == Some(true)
                    || self.has_not_equal(lhs, rhs)
                {
                    return PredicateResult::False;
                }
            }
            Comparison::NotEqual => {
                if self.dag_path(lhs, rhs) == Some(true)
                    || self.dag_path(rhs, lhs) == Some(true)
                    || self.has_not_equal(lhs, rhs)
                {
                    return PredicateResult::True;
                }
                if self.dag_path(lhs, rhs) == Some(false) && self.dag_path(rhs, lhs) == Some(false)
                {
                    return PredicateResult::False;
                }
            }
        }

        // Check difference sign: (lhs - rhs)
        let diff = Expr::sub(lhs.clone(), rhs.clone());
        match self.csign(&diff) {
            Sign::Pos => match op {
                Comparison::GreaterThan | Comparison::GreaterThanOrEqual | Comparison::NotEqual => {
                    PredicateResult::True
                }
                Comparison::LessThan | Comparison::LessThanOrEqual | Comparison::Equal => {
                    PredicateResult::False
                }
            },
            Sign::Neg => match op {
                Comparison::LessThan | Comparison::LessThanOrEqual | Comparison::NotEqual => {
                    PredicateResult::True
                }
                Comparison::GreaterThan | Comparison::GreaterThanOrEqual | Comparison::Equal => {
                    PredicateResult::False
                }
            },
            Sign::Zero => match op {
                Comparison::Equal
                | Comparison::GreaterThanOrEqual
                | Comparison::LessThanOrEqual => PredicateResult::True,
                Comparison::NotEqual | Comparison::GreaterThan | Comparison::LessThan => {
                    PredicateResult::False
                }
            },
            Sign::NonNeg => match op {
                Comparison::GreaterThanOrEqual => PredicateResult::True,
                Comparison::LessThan => PredicateResult::False,
                _ => PredicateResult::Unknown,
            },
            Sign::NonPos => match op {
                Comparison::LessThanOrEqual => PredicateResult::True,
                Comparison::GreaterThan => PredicateResult::False,
                _ => PredicateResult::Unknown,
            },
            Sign::NonZero => match op {
                Comparison::NotEqual => PredicateResult::True,
                Comparison::Equal => PredicateResult::False,
                _ => PredicateResult::Unknown,
            },
            _ => {
                #[cfg(feature = "poly")]
                if matches!(op, Comparison::Equal | Comparison::NotEqual) {
                    let expanded = crate::poly::expand(&diff);
                    if expanded.is_zero() {
                        return if op == Comparison::Equal {
                            PredicateResult::True
                        } else {
                            PredicateResult::False
                        };
                    }
                    if let Ok(rat) = crate::poly::ratsimp(&diff)
                        && rat.is_zero()
                    {
                        return if op == Comparison::Equal {
                            PredicateResult::True
                        } else {
                            PredicateResult::False
                        };
                    }
                }
                PredicateResult::Unknown
            }
        }
    }

    /// Check if expression possesses a domain property.
    pub fn has_property(&self, expr: &Expr, prop: PropertyKind) -> PredicateResult {
        match expr {
            Expr::Const(r) => match prop {
                PropertyKind::Real
                | PropertyKind::Rational
                | PropertyKind::Constant
                | PropertyKind::Scalar => PredicateResult::True,
                PropertyKind::Imaginary | PropertyKind::NonScalar => PredicateResult::False,
                PropertyKind::Integer => {
                    if Rat::is_integer(r) {
                        PredicateResult::True
                    } else {
                        PredicateResult::False
                    }
                }
                PropertyKind::NonInteger => {
                    if !Rat::is_integer(r) {
                        PredicateResult::True
                    } else {
                        PredicateResult::False
                    }
                }
                PropertyKind::Even => {
                    if Rat::is_integer(r) && &r.to_integer() % 2 == 0.into() {
                        PredicateResult::True
                    } else {
                        PredicateResult::False
                    }
                }
                PropertyKind::Odd => {
                    if Rat::is_integer(r) && &r.to_integer() % 2 != 0.into() {
                        PredicateResult::True
                    } else {
                        PredicateResult::False
                    }
                }
                PropertyKind::Pos => {
                    if r > &BigRational::from_integer(0.into()) {
                        PredicateResult::True
                    } else {
                        PredicateResult::False
                    }
                }
                PropertyKind::Neg => {
                    if r < &BigRational::from_integer(0.into()) {
                        PredicateResult::True
                    } else {
                        PredicateResult::False
                    }
                }
                PropertyKind::Zero => {
                    if r.is_zero() {
                        PredicateResult::True
                    } else {
                        PredicateResult::False
                    }
                }
                PropertyKind::NonZero => {
                    if !r.is_zero() {
                        PredicateResult::True
                    } else {
                        PredicateResult::False
                    }
                }
                _ => PredicateResult::Unknown,
            },
            Expr::Var(v) => {
                if let Some(props) = self.var_props.get(v)
                    && props.contains(&prop)
                {
                    return PredicateResult::True;
                }
                PredicateResult::Unknown
            }
            _ => PredicateResult::Unknown,
        }
    }

    // Helper: apply relation internally
    fn apply_relation(&mut self, lhs: &Expr, op: Comparison, rhs: &Expr) -> Result<(), String> {
        if lhs == rhs {
            return match op {
                Comparison::Equal
                | Comparison::GreaterThanOrEqual
                | Comparison::LessThanOrEqual => Ok(()),
                Comparison::GreaterThan | Comparison::LessThan | Comparison::NotEqual => {
                    Err(format!("Contradictory self-relation: {lhs} {op} {rhs}"))
                }
            };
        }

        // Check DAG contradictions before mutating
        match op {
            Comparison::GreaterThan => {
                if self.dag_path(rhs, lhs).is_some() {
                    return Err(format!("Contradictory inequality: {lhs} > {rhs}"));
                }
            }
            Comparison::GreaterThanOrEqual => {
                if self.dag_path(rhs, lhs) == Some(true) {
                    return Err(format!("Contradictory inequality: {lhs} >= {rhs}"));
                }
            }
            Comparison::LessThan => {
                if self.dag_path(lhs, rhs).is_some() {
                    return Err(format!("Contradictory inequality: {lhs} < {rhs}"));
                }
            }
            Comparison::LessThanOrEqual => {
                if self.dag_path(lhs, rhs) == Some(true) {
                    return Err(format!("Contradictory inequality: {lhs} <= {rhs}"));
                }
            }
            Comparison::Equal => {
                if self.dag_path(lhs, rhs) == Some(true)
                    || self.dag_path(rhs, lhs) == Some(true)
                    || self.has_not_equal(lhs, rhs)
                {
                    return Err(format!("Contradictory equality: {lhs} = {rhs}"));
                }
            }
            Comparison::NotEqual => {
                if self.dag_path(lhs, rhs) == Some(false) && self.dag_path(rhs, lhs) == Some(false)
                {
                    return Err(format!("Contradictory disequality: {lhs} != {rhs}"));
                }
            }
        }

        // Var op Const
        if let (Expr::Var(v), Expr::Const(r)) = (lhs, rhs) {
            let b = self.var_bounds.entry(v.clone()).or_default();
            match op {
                Comparison::GreaterThan => b.update_lower(r.clone(), true)?,
                Comparison::GreaterThanOrEqual => b.update_lower(r.clone(), false)?,
                Comparison::LessThan => b.update_upper(r.clone(), true)?,
                Comparison::LessThanOrEqual => b.update_upper(r.clone(), false)?,
                Comparison::Equal => {
                    b.update_lower(r.clone(), false)?;
                    b.update_upper(r.clone(), false)?;
                }
                Comparison::NotEqual => {}
            }
        }
        // Const op Var (inverted)
        else if let (Expr::Const(r), Expr::Var(v)) = (lhs, rhs) {
            let b = self.var_bounds.entry(v.clone()).or_default();
            match op {
                Comparison::GreaterThan => b.update_upper(r.clone(), true)?,
                Comparison::GreaterThanOrEqual => b.update_upper(r.clone(), false)?,
                Comparison::LessThan => b.update_lower(r.clone(), true)?,
                Comparison::LessThanOrEqual => b.update_lower(r.clone(), false)?,
                Comparison::Equal => {
                    b.update_lower(r.clone(), false)?;
                    b.update_upper(r.clone(), false)?;
                }
                Comparison::NotEqual => {}
            }
        }

        match op {
            Comparison::GreaterThan => self.edges.push((lhs.clone(), true, rhs.clone())),
            Comparison::GreaterThanOrEqual => self.edges.push((lhs.clone(), false, rhs.clone())),
            Comparison::LessThan => self.edges.push((rhs.clone(), true, lhs.clone())),
            Comparison::LessThanOrEqual => self.edges.push((rhs.clone(), false, lhs.clone())),
            Comparison::Equal => {
                self.edges.push((lhs.clone(), false, rhs.clone()));
                self.edges.push((rhs.clone(), false, lhs.clone()));
            }
            Comparison::NotEqual => {
                self.not_equals.insert((lhs.clone(), rhs.clone()));
                self.not_equals.insert((rhs.clone(), lhs.clone()));
            }
        }
        // Unwrap `abs(x) < c` / `abs(x) <= c` (and mirrored `c > abs(x)` / `c >= abs(x)`) into
        // two-sided bounds `-c < x < c` / `-c <= x <= c` (Maxima `compar.lisp`).
        let abs_bound = match (lhs, op, rhs) {
            (Expr::Abs(inner), Comparison::LessThan, c) => Some((inner, true, c)),
            (Expr::Abs(inner), Comparison::LessThanOrEqual, c) => Some((inner, false, c)),
            (c, Comparison::GreaterThan, Expr::Abs(inner)) => Some((inner, true, c)),
            (c, Comparison::GreaterThanOrEqual, Expr::Abs(inner)) => Some((inner, false, c)),
            _ => None,
        };
        if let Some((inner, strict, c)) = abs_bound {
            let neg_c = crate::simp::simp(&Expr::neg(c.clone()));
            self.edges.push((c.clone(), strict, inner.as_ref().clone()));
            self.edges
                .push((inner.as_ref().clone(), strict, neg_c.clone()));
            if let (Expr::Var(v), Expr::Const(r)) = (inner.as_ref(), c) {
                let b = self.var_bounds.entry(v.clone()).or_default();
                let _ = b.update_upper(r.clone(), strict);
                let _ = b.update_lower(-r.clone(), strict);
            }
        }
        Ok(())
    }

    // Helper: apply domain property internally
    fn apply_property(&mut self, expr: &Expr, prop: PropertyKind) -> Result<(), String> {
        if let Expr::Var(v) = expr {
            let props = self.var_props.entry(v.clone()).or_default();
            for existing in props.iter() {
                if declare::are_incompatible(prop, *existing) {
                    return Err(format!(
                        "Contradiction: {v} cannot be both {prop} and {existing}"
                    ));
                }
            }
            props.insert(prop);
        }
        Ok(())
    }

    pub(crate) fn has_not_equal(&self, a: &Expr, b: &Expr) -> bool {
        self.not_equals.contains(&(a.clone(), b.clone()))
    }

    pub(crate) fn edges_slice(&self) -> &[(Expr, bool, Expr)] {
        &self.edges
    }

    /// Returns `Some(true)` if `start > target` is derivable (path with >=1 strict edge),
    /// `Some(false)` if `start >= target` is derivable (non-strict path), or `None` if unreachable.
    pub(crate) fn dag_path(&self, start: &Expr, target: &Expr) -> Option<bool> {
        if start == target {
            return Some(false);
        }
        // BFS tracking best (strict=true > strict=false)
        let mut best: HashMap<Expr, bool> = HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        best.insert(start.clone(), false);
        queue.push_back((start.clone(), false));

        while let Some((curr, curr_strict)) = queue.pop_front() {
            for (u, edge_strict, v) in &self.edges {
                if *u == curr {
                    let next_strict = curr_strict || *edge_strict;
                    let should_visit = match best.get(v) {
                        None => true,
                        Some(&prev) => next_strict && !prev,
                    };
                    if should_visit {
                        best.insert(v.clone(), next_strict);
                        queue.push_back((v.clone(), next_strict));
                    }
                }
            }
        }
        best.get(target).copied()
    }
}

/// Standalone helper: assume a single fact and return an [`Assumptions`] context.
pub fn assume(lhs: Expr, op: Comparison, rhs: Expr) -> Result<Assumptions, String> {
    Assumptions::new().assume_rel(lhs, op, rhs)
}

/// Standalone helper: forget a fact from an [`Assumptions`] context.
pub fn forget(assumptions: &Assumptions, fact: &Fact) -> Assumptions {
    assumptions.forget(fact)
}

/// Standalone helper: compute sign using optional assumptions context.
pub fn csign(expr: &Expr, assumptions: Option<&Assumptions>) -> Sign {
    if let Some(ctx) = assumptions {
        ctx.csign(expr)
    } else {
        Assumptions::new().csign(expr)
    }
}

/// Standalone helper: asksign query using optional assumptions context.
pub fn asksign(expr: &Expr, assumptions: Option<&Assumptions>) -> Sign {
    csign(expr, assumptions)
}

/// Standalone helper: evaluate predicate using optional assumptions context.
pub fn is(
    lhs: &Expr,
    op: Comparison,
    rhs: &Expr,
    assumptions: Option<&Assumptions>,
) -> PredicateResult {
    if let Some(ctx) = assumptions {
        ctx.is(lhs, op, rhs)
    } else {
        Assumptions::new().is(lhs, op, rhs)
    }
}
