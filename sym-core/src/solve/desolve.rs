//! Coupled linear ODE system solver via Laplace transform (`desolve`).
//!
//! Upstream reference: `References/maxima-5.50.0/src/desoln.lisp` (`$desolve`).

use std::collections::BTreeMap;
#[cfg(feature = "transform")]
use std::collections::BTreeSet;

use crate::expr::Expr;
#[cfg(feature = "transform")]
use crate::solve::alg::linsolve_with_opts;

/// Substitute initial-condition `atvalues` into a Laplace-transformed expression.
#[cfg(feature = "transform")]
fn subst_atvalues(expr: &Expr, atvalues: &BTreeMap<(String, usize, String), Expr>) -> Expr {
    match expr {
        Expr::Call(name, args) if args.len() == 1 => {
            if let Some(val) = atvalues.get(&(name.clone(), 0, args[0].to_string())) {
                return val.clone();
            }
            if args[0].is_zero()
                && let Some(val) = atvalues.get(&(name.clone(), 0, "0".to_string()))
            {
                return val.clone();
            }
            Expr::Call(
                name.clone(),
                args.iter().map(|a| subst_atvalues(a, atvalues)).collect(),
            )
        }
        Expr::Call(name, args) if name == "at" && args.len() == 2 => {
            if let Expr::Call(dn, dargs) = &args[0]
                && dn == "diff"
                && (dargs.len() == 2 || dargs.len() == 3)
                && let Expr::Call(fn_name, _) = &dargs[0]
                && let Expr::Call(eq_op, eq_args) = &args[1]
                && eq_op == "="
                && eq_args.len() == 2
            {
                let ord = if dargs.len() == 3 {
                    match &dargs[2] {
                        Expr::Const(r) if crate::rational::Rat::is_integer(r) => {
                            num_traits::ToPrimitive::to_usize(&r.to_integer()).unwrap_or(1)
                        }
                        _ => 1,
                    }
                } else {
                    1
                };
                let pt_key = if eq_args[1].is_zero() {
                    "0".to_string()
                } else {
                    eq_args[1].to_string()
                };
                if let Some(val) = atvalues.get(&(fn_name.clone(), ord, pt_key)) {
                    return val.clone();
                }
            }
            Expr::Call(
                name.clone(),
                args.iter().map(|a| subst_atvalues(a, atvalues)).collect(),
            )
        }
        Expr::Neg(a) => Expr::neg(subst_atvalues(a, atvalues)),
        Expr::Add(a, b) => Expr::add(subst_atvalues(a, atvalues), subst_atvalues(b, atvalues)),
        Expr::Sub(a, b) => Expr::sub(subst_atvalues(a, atvalues), subst_atvalues(b, atvalues)),
        Expr::Mul(a, b) => Expr::mul(subst_atvalues(a, atvalues), subst_atvalues(b, atvalues)),
        Expr::Div(a, b) => Expr::div(subst_atvalues(a, atvalues), subst_atvalues(b, atvalues)),
        Expr::Pow(a, b) => Expr::pow(subst_atvalues(a, atvalues), subst_atvalues(b, atvalues)),
        Expr::Sin(a) => Expr::sin(subst_atvalues(a, atvalues)),
        Expr::Cos(a) => Expr::cos(subst_atvalues(a, atvalues)),
        Expr::Exp(a) => Expr::exp(subst_atvalues(a, atvalues)),
        Expr::Ln(a) => Expr::ln(subst_atvalues(a, atvalues)),
        Expr::Sqrt(a) => Expr::sqrt(subst_atvalues(a, atvalues)),
        Expr::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter().map(|a| subst_atvalues(a, atvalues)).collect(),
        ),
        _ => expr.clone(),
    }
}

/// Replace `laplace(f_i(t), t, s)` calls with dummy variable `__Lf_i` so `linsolve`
/// can solve the resulting linear algebraic system cleanly.
#[cfg(feature = "transform")]
fn replace_laplace_calls(expr: &Expr, funcs: &[(String, String)], s_var: &str) -> Expr {
    if let Expr::Call(name, args) = expr
        && name == "laplace"
        && args.len() == 3
        && matches!(&args[2], Expr::Var(sv) if sv == s_var)
        && let Expr::Call(fn_name, fargs) = &args[0]
        && fargs.len() == 1
        && let Expr::Var(t_arg) = &fargs[0]
        && let Some((idx, _)) = funcs
            .iter()
            .enumerate()
            .find(|(_, (f, t))| f == fn_name && t == t_arg)
    {
        return Expr::var(&format!("__desolve_L_{idx}"));
    }
    match expr {
        Expr::Neg(a) => Expr::neg(replace_laplace_calls(a, funcs, s_var)),
        Expr::Add(a, b) => Expr::add(
            replace_laplace_calls(a, funcs, s_var),
            replace_laplace_calls(b, funcs, s_var),
        ),
        Expr::Sub(a, b) => Expr::sub(
            replace_laplace_calls(a, funcs, s_var),
            replace_laplace_calls(b, funcs, s_var),
        ),
        Expr::Mul(a, b) => Expr::mul(
            replace_laplace_calls(a, funcs, s_var),
            replace_laplace_calls(b, funcs, s_var),
        ),
        Expr::Div(a, b) => Expr::div(
            replace_laplace_calls(a, funcs, s_var),
            replace_laplace_calls(b, funcs, s_var),
        ),
        Expr::Pow(a, b) => Expr::pow(
            replace_laplace_calls(a, funcs, s_var),
            replace_laplace_calls(b, funcs, s_var),
        ),
        Expr::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter()
                .map(|a| replace_laplace_calls(a, funcs, s_var))
                .collect(),
        ),
        _ => expr.clone(),
    }
}

/// Convert `Expr::Derivative(f(t), t)` (including nested) and `f(t)` to quoted `'diff(f(t), t, k)`
/// so `transform::laplace::try_laplace` applies the exact derivative rule.
#[cfg(feature = "transform")]
fn normalize_ode_calls_for_laplace(expr: &Expr, t_var: &str) -> Expr {
    match expr {
        Expr::Derivative(inner, dv) if matches!(dv.as_ref(), Expr::Var(v) if v == t_var) => {
            let mut order = 1i64;
            let mut cur = inner.as_ref();
            while let Expr::Derivative(i2, dv2) = cur
                && matches!(dv2.as_ref(), Expr::Var(v) if v == t_var)
            {
                order += 1;
                cur = i2.as_ref();
            }
            Expr::Call(
                "diff".to_string(),
                vec![cur.clone(), Expr::var(t_var), Expr::int(order)],
            )
        }
        Expr::Neg(a) => Expr::neg(normalize_ode_calls_for_laplace(a, t_var)),
        Expr::Add(a, b) => Expr::add(
            normalize_ode_calls_for_laplace(a, t_var),
            normalize_ode_calls_for_laplace(b, t_var),
        ),
        Expr::Sub(a, b) => Expr::sub(
            normalize_ode_calls_for_laplace(a, t_var),
            normalize_ode_calls_for_laplace(b, t_var),
        ),
        Expr::Mul(a, b) => Expr::mul(
            normalize_ode_calls_for_laplace(a, t_var),
            normalize_ode_calls_for_laplace(b, t_var),
        ),
        Expr::Div(a, b) => Expr::div(
            normalize_ode_calls_for_laplace(a, t_var),
            normalize_ode_calls_for_laplace(b, t_var),
        ),
        Expr::Pow(a, b) => Expr::pow(
            normalize_ode_calls_for_laplace(a, t_var),
            normalize_ode_calls_for_laplace(b, t_var),
        ),
        _ => expr.clone(),
    }
}

/// Apply `laplace` term-by-term to an expression containing `f_i(t)` and `'diff(f_i(t), t, k)`.
#[cfg(feature = "transform")]
fn laplace_ode_expr(
    expr: &Expr,
    t_var: &str,
    s_var: &str,
    funcs: &[(String, String)],
) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    // Check if this is directly one of the unknown functions f_i(t)
    if let Expr::Call(fn_name, fargs) = expr
        && fargs.len() == 1
        && matches!(&fargs[0], Expr::Var(v) if v == t_var)
        && funcs.iter().any(|(f, t)| f == fn_name && t == t_var)
    {
        return Some(Expr::Call(
            "laplace".to_string(),
            vec![expr.clone(), Expr::var(t_var), Expr::var(s_var)],
        ));
    }
    match expr {
        Expr::Add(a, b) => Some(Expr::add(
            laplace_ode_expr(a, t_var, s_var, funcs)?,
            laplace_ode_expr(b, t_var, s_var, funcs)?,
        )),
        Expr::Sub(a, b) => Some(Expr::sub(
            laplace_ode_expr(a, t_var, s_var, funcs)?,
            laplace_ode_expr(b, t_var, s_var, funcs)?,
        )),
        Expr::Neg(a) => Some(Expr::neg(laplace_ode_expr(a, t_var, s_var, funcs)?)),
        Expr::Mul(a, b) => {
            if !a.variables().iter().any(|v| v == t_var) && !contains_unknown_func(a, funcs) {
                return Some(Expr::mul(
                    a.as_ref().clone(),
                    laplace_ode_expr(b, t_var, s_var, funcs)?,
                ));
            }
            if !b.variables().iter().any(|v| v == t_var) && !contains_unknown_func(b, funcs) {
                return Some(Expr::mul(
                    b.as_ref().clone(),
                    laplace_ode_expr(a, t_var, s_var, funcs)?,
                ));
            }
            crate::transform::laplace::try_laplace(expr, t_var, s_var).ok()
        }
        Expr::Div(a, b)
            if !b.variables().iter().any(|v| v == t_var) && !contains_unknown_func(b, funcs) =>
        {
            Some(Expr::div(
                laplace_ode_expr(a, t_var, s_var, funcs)?,
                b.as_ref().clone(),
            ))
        }
        _ => crate::transform::laplace::try_laplace(expr, t_var, s_var).ok(),
    }
}

#[cfg(feature = "transform")]
fn contains_unknown_func(expr: &Expr, funcs: &[(String, String)]) -> bool {
    match expr {
        Expr::Call(n, args) => {
            (args.len() == 1 && funcs.iter().any(|(f, _)| f == n))
                || args.iter().any(|a| contains_unknown_func(a, funcs))
        }
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a) => contains_unknown_func(a, funcs),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_unknown_func(a, funcs) || contains_unknown_func(b, funcs)
        }
        _ => false,
    }
}

/// Solve a single linear ODE or coupled linear ODE system `eqs[i] = 0` for `funcs = [(f, t), ...]`
/// using forward Laplace transform, linear system solve, and inverse Laplace transform.
///
/// Returns `Some(vec![(f_1(t), sol_1), ...])` on success.
pub fn desolve(
    eqs: &[Expr],
    funcs: &[(String, String)],
    atvalues: &BTreeMap<(String, usize, String), Expr>,
) -> Option<Vec<(Expr, Expr)>> {
    #[cfg(feature = "transform")]
    {
        if eqs.is_empty() || funcs.is_empty() || eqs.len() != funcs.len() {
            return None;
        }
        let t_var = &funcs[0].1;
        if !funcs.iter().all(|(_, t)| t == t_var) {
            return None;
        }

        // Pick a fresh Laplace variable name free of all symbols in eqs.
        let mut used = BTreeSet::new();
        for eq in eqs {
            for v in eq.variables() {
                used.insert(v);
            }
        }
        let mut s_var = "__desolve_s".to_string();
        let mut k = 0usize;
        while used.contains(&s_var) {
            k += 1;
            s_var = format!("__desolve_s{k}");
        }

        // Step 1: Forward Laplace transform of each equation, substituting atvalues.
        let mut alg_eqs = Vec::with_capacity(eqs.len());
        let dummy_vars: Vec<String> = (0..funcs.len())
            .map(|i| format!("__desolve_L_{i}"))
            .collect();
        let dummy_refs: Vec<&str> = dummy_vars.iter().map(String::as_str).collect();
        for eq in eqs {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let norm = normalize_ode_calls_for_laplace(eq, t_var);
            let lap = laplace_ode_expr(&norm, t_var, &s_var, funcs)?;
            let with_ic = subst_atvalues(&lap, atvalues);
            let replaced = replace_laplace_calls(&with_ic, funcs, &s_var);
            alg_eqs.push(crate::simp::simp(&replaced));
        }

        // Step 2: Solve the linear algebraic system in s-domain.
        let (sol_pairs, _) = linsolve_with_opts(&alg_eqs, &dummy_refs, 0)?;
        if sol_pairs.len() != funcs.len() {
            return None;
        }

        // Step 3: Invert each Laplace-domain solution back to t-domain.
        let mut out = Vec::with_capacity(funcs.len());
        for (i, (fn_name, t_name)) in funcs.iter().enumerate() {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let dummy = &dummy_vars[i];
            let f_s = sol_pairs
                .iter()
                .find(|(v, _)| v == dummy)
                .map(|(_, e)| e.clone())?;
            let f_t = crate::transform::laplace::try_ilt(&f_s, &s_var, t_name).ok()?;
            let lhs = Expr::Call(fn_name.clone(), vec![Expr::var(t_name)]);
            out.push((lhs, crate::simp::simp(&f_t)));
        }
        Some(out)
    }
    #[cfg(not(feature = "transform"))]
    {
        let _ = (eqs, funcs, atvalues);
        None
    }
}
