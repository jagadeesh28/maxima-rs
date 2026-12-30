//! Symbolic linear/polynomial inequality elimination matching Maxima's
//! `share/fourier_elim/fourier_elim.lisp`.

use std::collections::BTreeMap;

use num_rational::BigRational;
use num_traits::{Signed, Zero};

use crate::expr::Expr;
use crate::rational::Rat;

/// Maximum number of disjunctive branches emitted before capping.
pub const MAX_CLAUSES: usize = 512;

/// Inequality/equality relation operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelKind {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

impl RelKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RelKind::Lt => "<",
            RelKind::Le => "<=",
            RelKind::Gt => ">",
            RelKind::Ge => ">=",
            RelKind::Eq => "=",
            RelKind::Ne => "#",
        }
    }

    pub fn flip(self) -> Self {
        match self {
            RelKind::Lt => RelKind::Gt,
            RelKind::Le => RelKind::Ge,
            RelKind::Gt => RelKind::Lt,
            RelKind::Ge => RelKind::Le,
            RelKind::Eq => RelKind::Eq,
            RelKind::Ne => RelKind::Ne,
        }
    }
}

/// Normalized constraint `lhs <op> rhs` (canonicalized as `expr <op> 0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constraint {
    pub expr: Expr,
    pub op: RelKind,
}

impl Constraint {
    pub fn new(lhs: Expr, op: RelKind, rhs: Expr) -> Self {
        let diff = crate::simp::simp(&Expr::sub(lhs, rhs));
        Self { expr: diff, op }
    }

    pub fn to_expr(&self) -> Expr {
        Expr::Call(
            self.op.as_str().to_string(),
            vec![self.expr.clone(), Expr::int(0)],
        )
    }
}

/// Result of Fourier-Motzkin elimination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FourierResult {
    /// True for all variable values (`all`).
    All,
    /// No feasible solutions (`emptyset`).
    EmptySet,
    /// Disjunction of conjunctive constraint clauses.
    Or(Vec<Vec<Constraint>>),
}

/// Extract linear form `expr = a * var + b` where `a` and `b` are independent of `var`.
/// Returns `None` if `expr` is nonlinear in `var`.
fn linear_coeff(expr: &Expr, var: &str) -> Option<(Expr, Expr)> {
    let e = crate::simp::simp(expr);
    if !e.variables().iter().any(|v| v == var) {
        return Some((Expr::int(0), e));
    }
    match &e {
        Expr::Var(v) if v == var => Some((Expr::int(1), Expr::int(0))),
        Expr::Neg(a) => {
            let (ca, cb) = linear_coeff(a, var)?;
            Some((
                crate::simp::simp(&Expr::neg(ca)),
                crate::simp::simp(&Expr::neg(cb)),
            ))
        }
        Expr::Add(a, b) => {
            let (ca1, cb1) = linear_coeff(a, var)?;
            let (ca2, cb2) = linear_coeff(b, var)?;
            Some((
                crate::simp::simp(&Expr::add(ca1, ca2)),
                crate::simp::simp(&Expr::add(cb1, cb2)),
            ))
        }
        Expr::Sub(a, b) => {
            let (ca1, cb1) = linear_coeff(a, var)?;
            let (ca2, cb2) = linear_coeff(b, var)?;
            Some((
                crate::simp::simp(&Expr::sub(ca1, ca2)),
                crate::simp::simp(&Expr::sub(cb1, cb2)),
            ))
        }
        Expr::Mul(a, b) => {
            let a_has = a.variables().iter().any(|v| v == var);
            let b_has = b.variables().iter().any(|v| v == var);
            match (a_has, b_has) {
                (false, false) => Some((Expr::int(0), e)),
                (false, true) => {
                    let (cb, cc) = linear_coeff(b, var)?;
                    Some((
                        crate::simp::simp(&Expr::mul((**a).clone(), cb)),
                        crate::simp::simp(&Expr::mul((**a).clone(), cc)),
                    ))
                }
                (true, false) => {
                    let (ca, cc) = linear_coeff(a, var)?;
                    Some((
                        crate::simp::simp(&Expr::mul(ca, (**b).clone())),
                        crate::simp::simp(&Expr::mul(cc, (**b).clone())),
                    ))
                }
                (true, true) => None,
            }
        }
        Expr::Div(a, b) => {
            if b.variables().iter().any(|v| v == var) {
                return None;
            }
            let (ca, cb) = linear_coeff(a, var)?;
            Some((
                crate::simp::simp(&Expr::div(ca, (**b).clone())),
                crate::simp::simp(&Expr::div(cb, (**b).clone())),
            ))
        }
        _ => None,
    }
}

/// Evaluate a constant rational constraint as `Some(true)` (tautology),
/// `Some(false)` (contradiction), or `None` (symbolic).
fn eval_const_constraint(c: &Constraint) -> Option<bool> {
    let r = crate::simp::as_const_rat(&c.expr)?;
    let cmp = r.cmp(&Rat::from_int(0));
    Some(match c.op {
        RelKind::Lt => cmp.is_lt(),
        RelKind::Le => cmp.is_le(),
        RelKind::Gt => cmp.is_gt(),
        RelKind::Ge => cmp.is_ge(),
        RelKind::Eq => cmp.is_eq(),
        RelKind::Ne => !cmp.is_eq(),
    })
}

/// Split constraints containing `abs(u)` into two branches (`u >= 0` and `u < 0`).
fn split_abs_once(clause: &[Constraint]) -> Option<Vec<Vec<Constraint>>> {
    for (idx, c) in clause.iter().enumerate() {
        if let Some(u) = find_abs(&c.expr) {
            let mut pos_branch = Vec::with_capacity(clause.len() + 1);
            let mut neg_branch = Vec::with_capacity(clause.len() + 1);
            let pos_e = replace_abs(&c.expr, &u, &u);
            let neg_e = replace_abs(&c.expr, &u, &Expr::neg(u.clone()));
            for (j, orig) in clause.iter().enumerate() {
                if j == idx {
                    pos_branch.push(Constraint {
                        expr: crate::simp::simp(&pos_e),
                        op: orig.op,
                    });
                    neg_branch.push(Constraint {
                        expr: crate::simp::simp(&neg_e),
                        op: orig.op,
                    });
                } else {
                    pos_branch.push(orig.clone());
                    neg_branch.push(orig.clone());
                }
            }
            pos_branch.push(Constraint::new(u.clone(), RelKind::Ge, Expr::int(0)));
            neg_branch.push(Constraint::new(u, RelKind::Lt, Expr::int(0)));
            return Some(vec![pos_branch, neg_branch]);
        }
    }
    None
}

fn find_abs(e: &Expr) -> Option<Expr> {
    match e {
        Expr::Abs(u) => Some((**u).clone()),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            find_abs(a).or_else(|| find_abs(b))
        }
        Expr::Neg(a) => find_abs(a),
        Expr::Call(n, args) if n == "abs" && args.len() == 1 => Some(args[0].clone()),
        _ => None,
    }
}

fn replace_abs(e: &Expr, target: &Expr, repl: &Expr) -> Expr {
    match e {
        Expr::Abs(u) if u.as_ref() == target => repl.clone(),
        Expr::Call(n, args) if n == "abs" && args.len() == 1 && &args[0] == target => repl.clone(),
        Expr::Add(a, b) => Expr::add(replace_abs(a, target, repl), replace_abs(b, target, repl)),
        Expr::Sub(a, b) => Expr::sub(replace_abs(a, target, repl), replace_abs(b, target, repl)),
        Expr::Mul(a, b) => Expr::mul(replace_abs(a, target, repl), replace_abs(b, target, repl)),
        Expr::Div(a, b) => Expr::div(replace_abs(a, target, repl), replace_abs(b, target, repl)),
        Expr::Pow(a, b) => Expr::pow(replace_abs(a, target, repl), replace_abs(b, target, repl)),
        Expr::Neg(a) => Expr::neg(replace_abs(a, target, repl)),
        _ => e.clone(),
    }
}

/// Split factored polynomial sign-chart constraints `p*q > 0`, `p*q >= 0`, `p*q < 0`, `p*q <= 0`.
fn split_factored_once(clause: &[Constraint]) -> Option<Vec<Vec<Constraint>>> {
    for (idx, c) in clause.iter().enumerate() {
        if matches!(c.op, RelKind::Eq | RelKind::Ne) {
            continue;
        }
        let factors = extract_product_factors(&c.expr);
        if factors.len() == 2 {
            let (p, q) = (factors[0].clone(), factors[1].clone());
            let (p_pos_q, p_neg_q) = match c.op {
                RelKind::Gt => ((RelKind::Gt, RelKind::Gt), (RelKind::Lt, RelKind::Lt)),
                RelKind::Ge => ((RelKind::Ge, RelKind::Ge), (RelKind::Le, RelKind::Le)),
                RelKind::Lt => ((RelKind::Gt, RelKind::Lt), (RelKind::Lt, RelKind::Gt)),
                RelKind::Le => ((RelKind::Ge, RelKind::Le), (RelKind::Le, RelKind::Ge)),
                _ => continue,
            };
            let mut b1 = Vec::with_capacity(clause.len() + 1);
            let mut b2 = Vec::with_capacity(clause.len() + 1);
            for (j, orig) in clause.iter().enumerate() {
                if j != idx {
                    b1.push(orig.clone());
                    b2.push(orig.clone());
                }
            }
            b1.push(Constraint::new(p.clone(), p_pos_q.0, Expr::int(0)));
            b1.push(Constraint::new(q.clone(), p_pos_q.1, Expr::int(0)));
            b2.push(Constraint::new(p, p_neg_q.0, Expr::int(0)));
            b2.push(Constraint::new(q, p_neg_q.1, Expr::int(0)));
            return Some(vec![b1, b2]);
        }
    }
    None
}

fn extract_product_factors(e: &Expr) -> Vec<Expr> {
    let factored = crate::poly::factor(e);
    let mut out = Vec::new();
    collect_mul_factors(&factored, &mut out);
    // Drop non-zero constant factors by normalizing sign later (only keep variable factors).
    let var_factors: Vec<Expr> = out
        .into_iter()
        .filter(|f| !f.variables().is_empty())
        .collect();
    // If factored had a negative constant factor, bail out cleanly so sign isn't inverted.
    if var_factors.len() == 2 {
        let mut const_sign = 1i32;
        let mut raw = Vec::new();
        collect_mul_factors(&factored, &mut raw);
        for f in raw {
            if let Some(r) = crate::simp::as_const_rat(&f) {
                if r.is_zero() {
                    return Vec::new();
                }
                if r.is_negative() {
                    const_sign = -const_sign;
                }
            }
        }
        if const_sign < 0 {
            return vec![
                crate::simp::simp(&Expr::neg(var_factors[0].clone())),
                var_factors[1].clone(),
            ];
        }
        return var_factors;
    }
    Vec::new()
}

fn collect_mul_factors(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Mul(a, b) => {
            collect_mul_factors(a, out);
            collect_mul_factors(b, out);
        }
        Expr::Neg(a) => {
            out.push(Expr::int(-1));
            collect_mul_factors(a, out);
        }
        _ => out.push(e.clone()),
    }
}

fn substitute_var(expr: &Expr, var: &str, repl: &Expr) -> Expr {
    crate::simp::simp(&crate::share::subst_var(repl, var, expr))
}

fn simplify_clause(clause: Vec<Constraint>) -> Option<Vec<Constraint>> {
    let mut out = Vec::new();
    for c in clause {
        if let Some(val) = eval_const_constraint(&c) {
            if !val {
                return None; // Contradiction -> drop branch
            }
            continue; // Tautology -> omit
        }
        if !out.contains(&c) {
            out.push(c);
        }
    }
    Some(out)
}

/// Eliminate a single variable `var` from a single conjunctive clause.
fn eliminate_var_clause(clause: &[Constraint], var: &str) -> Vec<Vec<Constraint>> {
    let mut lowers: Vec<(Expr, bool)> = Vec::new(); // (L, strict) meaning var > L or var >= L
    let mut uppers: Vec<(Expr, bool)> = Vec::new(); // (U, strict) meaning var < U or var <= U
    let mut eqs: Vec<Expr> = Vec::new(); // var = E
    let mut indep: Vec<Constraint> = Vec::new();
    let mut kept_nonlin: Vec<Constraint> = Vec::new();

    for c in clause {
        if crate::cancel::is_cancelled() {
            return vec![clause.to_vec()];
        }
        if !c.expr.variables().iter().any(|v| v == var) {
            indep.push(c.clone());
            continue;
        }
        let Some((a, b)) = linear_coeff(&c.expr, var) else {
            kept_nonlin.push(c.clone());
            continue;
        };
        let Some(ar) = crate::simp::as_const_rat(&a) else {
            kept_nonlin.push(c.clone());
            continue;
        };
        if ar.is_zero() {
            indep.push(Constraint { expr: b, op: c.op });
            continue;
        }
        // a * var + b <op> 0  <=>  a * var <op> -b
        let rhs = crate::simp::simp(&Expr::div(Expr::neg(b), a.clone()));
        let effective_op = if ar.is_negative() { c.op.flip() } else { c.op };
        match effective_op {
            RelKind::Eq => eqs.push(rhs),
            RelKind::Gt => lowers.push((rhs, true)),
            RelKind::Ge => lowers.push((rhs, false)),
            RelKind::Lt => uppers.push((rhs, true)),
            RelKind::Le => uppers.push((rhs, false)),
            RelKind::Ne => kept_nonlin.push(Constraint {
                expr: crate::simp::simp(&Expr::sub(Expr::var(var), rhs)),
                op: RelKind::Ne,
            }),
        }
    }

    // Substitute equality immediately if present
    if let Some(e_val) = eqs.first() {
        let mut next = indep;
        for other_eq in eqs.iter().skip(1) {
            next.push(Constraint::new(
                e_val.clone(),
                RelKind::Eq,
                other_eq.clone(),
            ));
        }
        for (l, strict) in &lowers {
            next.push(Constraint::new(
                e_val.clone(),
                if *strict { RelKind::Gt } else { RelKind::Ge },
                l.clone(),
            ));
        }
        for (u, strict) in &uppers {
            next.push(Constraint::new(
                e_val.clone(),
                if *strict { RelKind::Lt } else { RelKind::Le },
                u.clone(),
            ));
        }
        for k in kept_nonlin {
            next.push(Constraint {
                expr: substitute_var(&k.expr, var, e_val),
                op: k.op,
            });
        }
        return simplify_clause(next).into_iter().collect();
    }

    let mut result = indep;
    result.extend(kept_nonlin);

    // Pairwise Fourier-Motzkin projection: L_i < U_j (strict if either is strict)
    for (l, ls) in &lowers {
        for (u, us) in &uppers {
            if crate::cancel::is_cancelled() {
                break;
            }
            let op = if *ls || *us { RelKind::Lt } else { RelKind::Le };
            result.push(Constraint::new(l.clone(), op, u.clone()));
        }
    }

    simplify_clause(result).into_iter().collect()
}

/// Extract clean `[L < x, x < U]` bounds for a single remaining variable (when present).
fn normalize_single_var_clause(clause: Vec<Constraint>, var: &str) -> Option<Vec<Constraint>> {
    let mut lo: Option<(BigRational, bool)> = None;
    let mut hi: Option<(BigRational, bool)> = None;
    let mut others = Vec::new();
    for c in clause {
        if let Some((a, b)) = linear_coeff(&c.expr, var)
            && let Some(ar) = crate::simp::as_const_rat(&a)
            && !ar.is_zero()
            && let Some(br) = crate::simp::as_const_rat(&b)
        {
            let bound = -br / &ar;
            let op = if ar.is_negative() { c.op.flip() } else { c.op };
            match op {
                RelKind::Gt | RelKind::Ge => {
                    let strict = op == RelKind::Gt;
                    let replace = match &lo {
                        None => true,
                        Some((cur, cs)) => bound > *cur || (bound == *cur && strict && !*cs),
                    };
                    if replace {
                        lo = Some((bound, strict));
                    }
                }
                RelKind::Lt | RelKind::Le => {
                    let strict = op == RelKind::Lt;
                    let replace = match &hi {
                        None => true,
                        Some((cur, cs)) => bound < *cur || (bound == *cur && strict && !*cs),
                    };
                    if replace {
                        hi = Some((bound, strict));
                    }
                }
                _ => others.push(c),
            }
        } else {
            others.push(c);
        }
    }
    if let (Some((l, ls)), Some((u, us))) = (&lo, &hi)
        && (l > u || (l == u && (*ls || *us)))
    {
        return None;
    }
    let mut out = Vec::new();
    if let Some((l, ls)) = lo {
        out.push(Constraint {
            expr: crate::simp::simp(&Expr::sub(Expr::var(var), Expr::constant(l))),
            op: if ls { RelKind::Gt } else { RelKind::Ge },
        });
    }
    if let Some((u, us)) = hi {
        out.push(Constraint {
            expr: crate::simp::simp(&Expr::sub(Expr::var(var), Expr::constant(u))),
            op: if us { RelKind::Lt } else { RelKind::Le },
        });
    }
    out.extend(others);
    simplify_clause(out)
}

/// Perform Fourier-Motzkin elimination on `constraints` for variables `vars`.
///
/// The variables are eliminated in the given order (`vars[0]`, `vars[1]`, ..., `vars[k-1]`),
/// leaving interval constraints on the last variable (or `all` / `emptyset`).
pub fn fourier_elim(constraints: &[Constraint], vars: &[&str]) -> FourierResult {
    let mut clauses: Vec<Vec<Constraint>> = match simplify_clause(constraints.to_vec()) {
        Some(c) => vec![c],
        None => return FourierResult::EmptySet,
    };

    // Expand `abs(...)` and factored polynomial inequalities (bounded).
    let mut expanded = Vec::new();
    let mut work = clauses;
    while let Some(c) = work.pop() {
        if crate::cancel::is_cancelled() || expanded.len() + work.len() >= MAX_CLAUSES {
            expanded.push(c);
            break;
        }
        if let Some(branches) = split_abs_once(&c) {
            for b in branches {
                if let Some(sb) = simplify_clause(b) {
                    work.push(sb);
                }
            }
        } else if let Some(branches) = split_factored_once(&c) {
            for b in branches {
                if let Some(sb) = simplify_clause(b) {
                    work.push(sb);
                }
            }
        } else {
            expanded.push(c);
        }
    }
    clauses = expanded;
    if clauses.is_empty() {
        return FourierResult::EmptySet;
    }

    // Eliminate all variables in `vars` except the last when `vars` has >= 1 variable
    // and we want bounds on the final variable; or eliminate all if requested.
    let elim_count = if vars.len() > 1 { vars.len() - 1 } else { 0 };
    for &var in &vars[..elim_count] {
        let mut next = Vec::new();
        for cl in &clauses {
            if crate::cancel::is_cancelled() || next.len() >= MAX_CLAUSES {
                break;
            }
            next.extend(eliminate_var_clause(cl, var));
        }
        clauses = next;
        if clauses.is_empty() {
            return FourierResult::EmptySet;
        }
    }

    // Simplify final variable bounds
    if let Some(&last_var) = vars.last() {
        let mut final_clauses = Vec::new();
        for cl in clauses {
            if let Some(ncl) = normalize_single_var_clause(cl, last_var)
                && !final_clauses.contains(&ncl)
            {
                final_clauses.push(ncl);
            }
        }
        clauses = final_clauses;
    }

    if clauses.is_empty() {
        return FourierResult::EmptySet;
    }
    if clauses.iter().any(Vec::is_empty) {
        return FourierResult::All;
    }
    FourierResult::Or(clauses)
}

/// Helper: format a linear-bound variable map for quick feasibility checks in tests.
pub fn is_feasible(constraints: &[Constraint], vars: &[&str]) -> bool {
    let mut map: BTreeMap<&str, ()> = BTreeMap::new();
    for &v in vars {
        map.insert(v, ());
    }
    let _ = map;
    !matches!(fourier_elim(constraints, vars), FourierResult::EmptySet)
}
