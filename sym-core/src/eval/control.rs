//! Evaluator and control flow engine (`meval`, `mcond`, `mdo`, `mprog`, `mapply1`).
//!
//! Reference: `References/maxima-5.50.0/src/mlisp.lisp`.

use std::collections::BTreeSet;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

use crate::eval::builtins;
use crate::eval::env::{ArrayFuncDef, BinOp, Env, FuncDef, Stmt, UnOp};
use crate::eval::value::{BoolOp, RelOp, Value};
use crate::expr::Expr;
use crate::rational::Rat;

/// Errors produced during Maxima language evaluation.
#[derive(Debug, Clone, thiserror::Error)]
pub enum EvalError {
    #[error("evaluation cancelled")]
    Cancelled,
    #[error("throw")]
    Throw(Value),
    #[error("recursion depth limit ({}) exceeded", Env::MAX_DEPTH)]
    RecursionLimit,
    #[error("parse error: {0}")]
    Parse(String),
    #[error("runtime error: {0}")]
    Runtime(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
    /// Internal control-flow signal for `return(val)` inside `block`.
    #[error("return outside block")]
    Return(Value),
}

pub type EvalResult = Result<Value, EvalError>;

const MAX_LOOP_ITERS: usize = 10_000;

fn run_pattern_rules(env: &mut Env, rules: &[crate::pattern::RuleDef], expr: &Expr) -> Expr {
    let mut eval_custom = |pred_name: &str, e: &Expr| -> bool {
        let arg_val = Value::Expr(e.clone());
        let r = if let Some(fn_def) = env.funcs.get(pred_name).cloned() {
            call_func_def(env, &fn_def, &[arg_val])
        } else if pred_name.starts_with("lambda(") {
            if let Ok(stmt) = crate::eval::parser::parse_stmt(pred_name) {
                eval_stmt(env, &stmt).and_then(|lam| apply_value(env, &lam, &[arg_val]))
            } else {
                return false;
            }
        } else {
            builtins::call_builtin(env, pred_name, vec![arg_val])
        };
        match r {
            Ok(v) => eval_predicate(env, &v) == Some(true),
            Err(_) => false,
        }
    };
    crate::pattern::apply_rules_with_eval(rules, expr, &mut eval_custom)
}

fn expr_call_to_rel(e: &Expr) -> Option<Value> {
    if let Expr::Call(op_s, rargs) = e
        && rargs.len() == 2
    {
        let rel = match op_s.as_str() {
            "<" => RelOp::Lt,
            "<=" => RelOp::Le,
            ">" => RelOp::Gt,
            ">=" => RelOp::Ge,
            "=" => RelOp::Eq,
            "#" => RelOp::Ne,
            _ => return None,
        };
        return Some(Value::Rel(
            rel,
            Box::new(Value::Expr(rargs[0].clone())),
            Box::new(Value::Expr(rargs[1].clone())),
        ));
    }
    None
}

/// Evaluate a Maxima AST statement in the given environment.
pub fn eval_stmt(env: &mut Env, stmt: &Stmt) -> EvalResult {
    if crate::cancel::is_cancelled() {
        return Err(EvalError::Cancelled);
    }
    if env.depth >= Env::MAX_DEPTH || env.stack.len() >= 64 {
        return Err(EvalError::RecursionLimit);
    }
    env.depth += 1;
    let frames = env.stack.len();
    let res = eval_stmt_inner(env, stmt);
    while env.stack.len() > frames {
        env.pop_frame();
    }
    env.depth -= 1;
    match res {
        Ok(Value::Expr(e)) if env.simp && e.node_count() <= 200 => {
            let mut cur = e;
            if env.depth <= 16 && !env.pattern.tellsimp_order.is_empty() {
                let rules = env.pattern.tellsimp_rules();
                cur = run_pattern_rules(env, &rules, &cur);
            }
            let ctx = env.simp_ctx();
            cur = crate::simp::simp_with_ctx(&cur, &ctx);
            if env.depth <= 16 && !env.pattern.tellsimpafter_order.is_empty() {
                let rules = env.pattern.tellsimpafter_rules();
                cur = run_pattern_rules(env, &rules, &cur);
            }
            Ok(Value::Expr(cur))
        }
        Ok(Value::Call(ref name, ref cargs))
            if env.simp
                && env.depth <= 16
                && (!env.pattern.tellsimp_order.is_empty()
                    || !env.pattern.tellsimpafter_order.is_empty()) =>
        {
            if let Some(e) = Value::Call(name.clone(), cargs.clone()).as_expr()
                && e.node_count() <= 200
            {
                let mut cur = e.clone();
                if !env.pattern.tellsimp_order.is_empty() {
                    let rules = env.pattern.tellsimp_rules();
                    cur = run_pattern_rules(env, &rules, &cur);
                }
                if !env.pattern.tellsimpafter_order.is_empty() {
                    let rules = env.pattern.tellsimpafter_rules();
                    cur = run_pattern_rules(env, &rules, &cur);
                }
                if cur != e {
                    return Ok(expr_call_to_rel(&cur).unwrap_or(Value::Expr(cur)));
                }
            }
            res
        }
        Ok(Value::Rel(op, ref l, ref r))
            if env.simp
                && env.depth <= 16
                && (!env.pattern.tellsimp_order.is_empty()
                    || !env.pattern.tellsimpafter_order.is_empty()) =>
        {
            if let (Some(le), Some(re)) = (l.as_expr(), r.as_expr()) {
                let e = Expr::Call(op.as_str().to_string(), vec![le, re]);
                if e.node_count() <= 200 {
                    let mut cur = e.clone();
                    if !env.pattern.tellsimp_order.is_empty() {
                        let rules = env.pattern.tellsimp_rules();
                        cur = run_pattern_rules(env, &rules, &cur);
                    }
                    if !env.pattern.tellsimpafter_order.is_empty() {
                        let rules = env.pattern.tellsimpafter_rules();
                        cur = run_pattern_rules(env, &rules, &cur);
                    }
                    if cur != e {
                        return Ok(expr_call_to_rel(&cur).unwrap_or(Value::Expr(cur)));
                    }
                }
            }
            res
        }
        other => other,
    }
}

fn eval_stmt_inner(env: &mut Env, stmt: &Stmt) -> EvalResult {
    match stmt {
        Stmt::Number(e) => Ok(Value::Expr(e.clone())),
        Stmt::BfloatLit(raw) => {
            #[cfg(feature = "bfloat")]
            {
                let prec = env.get_fpprec();
                if let Ok(bf) = crate::bfloat::BfloatWrapper::parse(raw, prec) {
                    return Ok(Value::Expr(Expr::Bfloat(bf)));
                }
            }
            let normalized = raw.replace(['b', 'B'], "e");
            if let Some(r) = crate::parser::parse_exact_rational(&normalized) {
                return Ok(Value::Expr(Expr::Const(r)));
            }
            Ok(Value::Symbol(raw.clone()))
        }
        Stmt::Str(s) => Ok(Value::Str(s.clone())),
        Stmt::Bool(b) => Ok(Value::Bool(*b)),
        Stmt::LispVar(name) => Err(EvalError::Unsupported(format!("lisp:{name}"))),
        Stmt::Var(name) => {
            if let Some(val) = env.get_var(name) {
                return Ok(val);
            }
            Ok(match name.as_str() {
                "%pi" => Value::Expr(Expr::pi()),
                "%e" => Value::Expr(Expr::e()),
                #[cfg(feature = "complex")]
                "%i" => Value::Expr(Expr::i()),
                _ => Value::Symbol(name.clone()),
            })
        }
        Stmt::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for it in items {
                out.push(eval_stmt(env, it)?);
            }
            Ok(Value::List(out))
        }
        Stmt::Set(items) => {
            let mut set = BTreeSet::new();
            for it in items {
                set.insert(eval_stmt(env, it)?);
            }
            Ok(Value::Set(set))
        }
        Stmt::Quote(inner) => Ok(eval_quoted(env, inner)),
        Stmt::EvalQuote(inner) => eval_stmt(env, inner),
        Stmt::Assign(lhs, rhs) => {
            let val = eval_stmt(env, rhs)?;
            match lhs.as_ref() {
                Stmt::Var(name) => {
                    env.set_var(name, val.clone());
                    Ok(val)
                }
                Stmt::List(targets) => {
                    let Value::List(ref vals) = val else {
                        return Err(EvalError::Runtime(
                            "multiple assignment expects a list on RHS".into(),
                        ));
                    };
                    if targets.len() != vals.len() {
                        return Err(EvalError::Runtime(
                            "multiple assignment length mismatch".into(),
                        ));
                    }
                    for (t, v) in targets.iter().zip(vals.iter()) {
                        match t {
                            Stmt::Var(n) => env.set_var(n, v.clone()),
                            _ => {
                                return Err(EvalError::Runtime(
                                    "invalid multiple assignment target".into(),
                                ));
                            }
                        }
                    }
                    Ok(val)
                }
                Stmt::Subscript(base, subs) => {
                    let base_name = match base.as_ref() {
                        Stmt::Var(n) => n.clone(),
                        _ => return Err(EvalError::Runtime("invalid subscript target".into())),
                    };
                    let mut key = Vec::with_capacity(subs.len());
                    for s in subs {
                        key.push(eval_stmt(env, s)?);
                    }
                    // If modifying a bound list element `a[i] : val` (1-indexed)
                    if key.len() == 1
                        && let Some(idx) = key[0].as_i64()
                        && idx >= 1
                        && let Some(Value::List(mut items)) = env.get_var(&base_name)
                        && (idx as usize) <= items.len()
                    {
                        items[idx as usize - 1] = val.clone();
                        env.set_var(&base_name, Value::List(items));
                        return Ok(val);
                    }
                    env.arrays.insert((base_name, key), val.clone());
                    Ok(val)
                }
                _ => Err(EvalError::Runtime("invalid assignment target".into())),
            }
        }
        Stmt::FuncDef(name, params, body) => {
            let def = FuncDef {
                name: name.clone(),
                params: params.clone(),
                body: body.as_ref().clone(),
            };
            env.funcs.insert(name.clone(), def);
            let p_vals = params.iter().cloned().map(Value::Symbol).collect();
            Ok(Value::Call(name.clone(), p_vals))
        }
        Stmt::ArrayFuncDef(name, sub_params, params, body) => {
            // Check if all subscripts are literal numbers/values (specialization like `t[0](x) := 1`).
            if let Some(key) = sub_params
                .iter()
                .map(|s| s.parse::<i64>().ok().map(Value::int))
                .collect::<Option<Vec<_>>>()
            {
                let def = FuncDef {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.as_ref().clone(),
                };
                env.array_func_specs.insert((name.clone(), key), def);
            } else {
                let def = ArrayFuncDef {
                    name: name.clone(),
                    sub_params: sub_params.clone(),
                    params: params.clone(),
                    body: body.as_ref().clone(),
                };
                env.array_funcs.insert(name.clone(), def);
            }
            let subs = sub_params.iter().cloned().map(Value::Symbol).collect();
            Ok(Value::SubscriptedFn(name.clone(), subs))
        }
        Stmt::ArrayDef(name, sub_params, body) => {
            let def = ArrayFuncDef {
                name: name.clone(),
                sub_params: sub_params.clone(),
                params: Vec::new(),
                body: body.as_ref().clone(),
            };
            env.array_funcs.insert(name.clone(), def);
            Ok(Value::Done)
        }
        Stmt::Subscript(base, subs) => {
            let mut sub_vals = Vec::with_capacity(subs.len());
            for s in subs {
                sub_vals.push(eval_stmt(env, s)?);
            }
            // Subscript on a list value directly: `[10, 20, 30][2]` -> `20`
            let base_val = eval_stmt(env, base)?;
            if let Value::List(ref items) = base_val
                && sub_vals.len() == 1
                && let Some(idx) = sub_vals[0].as_i64()
            {
                if idx >= 1 && (idx as usize) <= items.len() {
                    return Ok(items[idx as usize - 1].clone());
                }
                return Err(EvalError::Runtime(format!(
                    "subscript out of bounds: {idx}"
                )));
            }
            if let Value::Matrix(ref rows) = base_val {
                if sub_vals.len() == 1
                    && let Some(r) = sub_vals[0].as_i64()
                {
                    if r >= 1 && (r as usize) <= rows.len() {
                        return Ok(Value::List(rows[r as usize - 1].clone()));
                    }
                    return Err(EvalError::Runtime(format!("subscript out of bounds: {r}")));
                }
                if sub_vals.len() == 2
                    && let (Some(r), Some(c)) = (sub_vals[0].as_i64(), sub_vals[1].as_i64())
                {
                    if r >= 1
                        && (r as usize) <= rows.len()
                        && c >= 1
                        && (c as usize) <= rows[r as usize - 1].len()
                    {
                        return Ok(rows[r as usize - 1][c as usize - 1].clone());
                    }
                    return Err(EvalError::Runtime(format!(
                        "matrix subscript out of bounds: [{r}, {c}]"
                    )));
                }
            }
            if let Some(name) = base_val.as_symbol_name() {
                if let Some(v) = env.arrays.get(&(name.to_string(), sub_vals.clone())) {
                    return Ok(v.clone());
                }
                // Check if array function specialization or generic exists -> return Lambda or SubscriptedFn
                if let Some(spec) = env
                    .array_func_specs
                    .get(&(name.to_string(), sub_vals.clone()))
                {
                    return Ok(Value::Lambda(
                        spec.params.clone(),
                        Box::new(spec.body.clone()),
                    ));
                }
                if let Some(af) = env.array_funcs.get(name).cloned()
                    && af.sub_params.len() == sub_vals.len()
                {
                    if af.params.is_empty() {
                        env.push_frame();
                        for (p, v) in af.sub_params.iter().zip(sub_vals.iter()) {
                            env.bind_local(p, v.clone());
                        }
                        let res = eval_stmt(env, &af.body);
                        env.pop_frame();
                        return res;
                    }
                    // Instantiate the body with subscript bindings for `p[2]` -> `lambda([x], ...)`.
                    env.push_frame();
                    for (p, v) in af.sub_params.iter().zip(sub_vals.iter()) {
                        env.bind_local(p, v.clone());
                    }
                    let instantiated = instantiate_array_fn_body(env, name, &af, &sub_vals);
                    env.pop_frame();
                    if let Ok(lam) = instantiated {
                        return Ok(lam);
                    }
                }
                return Ok(Value::SubscriptedFn(name.to_string(), sub_vals));
            }
            Err(EvalError::Runtime("invalid subscript base".into()))
        }
        Stmt::Lambda(params, body) => Ok(Value::Lambda(params.clone(), body.clone())),
        Stmt::Unary(UnOp::Pos, inner) => eval_stmt(env, inner),
        Stmt::Unary(UnOp::Neg, inner) => {
            let v = eval_stmt(env, inner)?;
            eval_neg(v)
        }
        Stmt::Binary(op, lhs, rhs) => {
            let l = eval_stmt(env, lhs)?;
            let r = eval_stmt(env, rhs)?;
            eval_binary(env, *op, l, r)
        }
        Stmt::Factorial(inner, double) => {
            let v = eval_stmt(env, inner)?;
            eval_factorial(v, *double)
        }
        Stmt::Rel(op, lhs, rhs) => {
            let l = eval_stmt(env, lhs)?;
            let r = eval_stmt(env, rhs)?;
            Ok(Value::Rel(*op, Box::new(l), Box::new(r)))
        }
        Stmt::BoolOp(op, args) => {
            let mut vals = Vec::with_capacity(args.len());
            for a in args {
                let v = eval_stmt(env, a)?;
                if let Value::Rel(RelOp::Eq | RelOp::Ne, _, _) = &v
                    && let Some(b) = eval_predicate(env, &v)
                {
                    vals.push(Value::Bool(b));
                } else {
                    vals.push(v);
                }
            }
            Ok(simplify_bool_expr(*op, vals))
        }
        Stmt::Compound(stmts) => {
            if stmts.is_empty() {
                return Ok(Value::Done);
            }
            let mut last = Value::Done;
            for s in stmts {
                last = eval_stmt(env, s)?;
                env.last_compound = Some(last.clone());
            }
            Ok(last)
        }
        Stmt::Block(binds, body) => {
            env.push_frame();
            for (name, init) in binds {
                let val = match init {
                    Some(e) => match eval_stmt(env, e) {
                        Ok(v) => v,
                        Err(e) => {
                            env.pop_frame();
                            return Err(e);
                        }
                    },
                    None => Value::Symbol(name.clone()),
                };
                env.bind_local(name, val);
            }
            let mut last = Value::Bool(false);
            for s in body {
                match eval_stmt(env, s) {
                    Ok(v) => {
                        last = v;
                        env.last_compound = Some(last.clone());
                    }
                    Err(EvalError::Return(v)) => {
                        env.pop_frame();
                        return Ok(v);
                    }
                    Err(e) => {
                        env.pop_frame();
                        return Err(e);
                    }
                }
            }
            env.pop_frame();
            Ok(last)
        }
        Stmt::Return(inner) => {
            let v = eval_stmt(env, inner)?;
            Err(EvalError::Return(v))
        }
        Stmt::If(branches, else_br) => {
            for (cond, body) in branches {
                let cv = eval_stmt(env, cond)?;
                match eval_predicate(env, &cv) {
                    Some(true) => return eval_stmt(env, body),
                    Some(false) => continue,
                    None => {
                        if env.is_prederror() {
                            return Err(EvalError::Runtime(format!(
                                "cannot determine truth value of {cv}"
                            )));
                        }
                        let mut out_args = vec![cv, eval_quoted(env, body)];
                        if let Some(eb) = else_br {
                            out_args.push(eval_quoted(env, eb));
                        }
                        return Ok(Value::Call("if".to_string(), out_args));
                    }
                }
            }
            if let Some(eb) = else_br {
                eval_stmt(env, eb)
            } else {
                Ok(Value::Bool(false))
            }
        }
        Stmt::ForRange {
            var,
            start,
            step,
            next,
            thru,
            while_cond,
            unless_cond,
            body,
        } => {
            let init_val = match start {
                Some(s) => eval_stmt(env, s)?,
                None => Value::int(1),
            };
            let step_val = match step {
                Some(s) => eval_stmt(env, s)?,
                None => Value::int(1),
            };
            let thru_val = match thru {
                Some(t) => Some(eval_stmt(env, t)?),
                None => None,
            };
            let mut cur = init_val;
            let saved = var.as_ref().and_then(|v| env.get_var(v));
            let mut iters = 0usize;
            loop {
                if crate::cancel::is_cancelled() {
                    return Err(EvalError::Cancelled);
                }
                iters += 1;
                if iters > MAX_LOOP_ITERS {
                    return Err(EvalError::Runtime("loop iteration limit exceeded".into()));
                }
                if let Some(vname) = var {
                    env.bind_local(vname, cur.clone());
                }
                if let (Some(c), Some(t)) =
                    (cur.as_f64(), thru_val.as_ref().and_then(Value::as_f64))
                    && let Some(st) = step_val.as_f64()
                    && ((st >= 0.0 && c > t + 1e-12) || (st < 0.0 && c < t - 1e-12))
                {
                    break;
                }
                if let Some(wc) = while_cond {
                    let wv = eval_stmt(env, wc)?;
                    if eval_predicate(env, &wv) != Some(true) {
                        break;
                    }
                }
                if let Some(uc) = unless_cond {
                    let uv = eval_stmt(env, uc)?;
                    if eval_predicate(env, &uv) == Some(true) {
                        break;
                    }
                }
                match eval_stmt(env, body) {
                    Ok(_) => {}
                    Err(EvalError::Return(v)) => {
                        restore_var(env, var, saved);
                        return Ok(v);
                    }
                    Err(e) => {
                        restore_var(env, var, saved);
                        return Err(e);
                    }
                }
                if let Some(nx) = next {
                    cur = eval_stmt(env, nx)?;
                } else {
                    cur = eval_binary(env, BinOp::Add, cur, step_val.clone())?;
                }
            }
            restore_var(env, var, saved);
            Ok(Value::Done)
        }
        Stmt::ForIn {
            var,
            collection,
            while_cond,
            unless_cond,
            body,
        } => {
            let coll = eval_stmt(env, collection)?;
            let items = match coll {
                Value::List(v) => v,
                Value::Set(s) => s.into_iter().collect(),
                _ => {
                    return Err(EvalError::Runtime("for..in requires a list or set".into()));
                }
            };
            let saved = env.get_var(var);
            for item in items {
                if crate::cancel::is_cancelled() {
                    return Err(EvalError::Cancelled);
                }
                env.bind_local(var, item);
                if let Some(wc) = while_cond {
                    let wv = eval_stmt(env, wc)?;
                    if eval_predicate(env, &wv) != Some(true) {
                        break;
                    }
                }
                if let Some(uc) = unless_cond {
                    let uv = eval_stmt(env, uc)?;
                    if eval_predicate(env, &uv) == Some(true) {
                        break;
                    }
                }
                match eval_stmt(env, body) {
                    Ok(_) => {}
                    Err(EvalError::Return(v)) => {
                        if let Some(prev) = saved {
                            env.bind_local(var, prev);
                        }
                        return Ok(v);
                    }
                    Err(e) => {
                        if let Some(prev) = saved {
                            env.bind_local(var, prev);
                        }
                        return Err(e);
                    }
                }
            }
            if let Some(prev) = saved {
                env.bind_local(var, prev);
            }
            Ok(Value::Done)
        }
        Stmt::EvMod(expr_stmt, mods) => builtins::eval_ev(env, expr_stmt, mods),
        Stmt::Call(callee, raw_args) => {
            // Internal Lisp comparator `?great(a, b)` used by upstream `.mac` tests (e.g. `rtest_great.mac`).
            if let Stmt::LispVar(name) = callee.as_ref()
                && (name == "?great" || name == "great")
                && raw_args.len() == 2
            {
                let lhs = eval_stmt(env, &raw_args[0])?;
                let rhs = eval_stmt(env, &raw_args[1])?;
                if let (Some(le), Some(re)) = (lhs.as_expr(), rhs.as_expr()) {
                    return Ok(Value::Bool(
                        crate::simp::great::cmp_great(&le, &re) == std::cmp::Ordering::Greater,
                    ));
                }
            }
            // Special forms that control argument evaluation!
            if let Stmt::Var(name) = callee.as_ref() {
                if let Some(res) = builtins::try_eval_special_form(env, name, raw_args)? {
                    return Ok(res);
                }
                // Fast-path `float(rectform(inner))` directly in complex f64 so nested
                // constant radicals never trigger exponential symbolic `rectform`.
                if name == "float"
                    && raw_args.len() == 1
                    && let Stmt::Call(inner_callee, inner_args) = &raw_args[0]
                    && matches!(inner_callee.as_ref(), Stmt::Var(s) if s == "rectform")
                    && inner_args.len() == 1
                {
                    let inner_val = eval_stmt(env, &inner_args[0])?;
                    if let Some(e) = inner_val.as_expr() {
                        let resolved = env.resolve_expr(&e);
                        if let Some((re, im)) = crate::complex::eval_complex_f64(&resolved)
                            && re.is_finite()
                            && im.is_finite()
                        {
                            let rat_expr = |x: f64| -> Option<Expr> {
                                crate::parser::parse_exact_rational(&format!("{x}"))
                                    .map(Expr::Const)
                            };
                            if im.abs() < 1e-15 * re.abs().max(1.0)
                                && let Some(re_e) = rat_expr(re)
                            {
                                return Ok(Value::Expr(re_e));
                            } else if re.abs() < 1e-15 * im.abs().max(1.0)
                                && let Some(im_e) = rat_expr(im)
                            {
                                return Ok(Value::Expr(Expr::mul(im_e, Expr::i())));
                            } else if let (Some(re_e), Some(im_e)) = (rat_expr(re), rat_expr(im)) {
                                return Ok(Value::Expr(Expr::add(
                                    re_e,
                                    Expr::mul(im_e, Expr::i()),
                                )));
                            }
                        }
                    }
                    let rect = builtins::call_builtin(env, "rectform", vec![inner_val])?;
                    return builtins::call_builtin(env, "float", vec![rect]);
                }
                if let Some(fn_def) = env.funcs.get(name).cloned()
                    && func_arity_matches(&fn_def.params, raw_args.len())
                {
                    let mut args = Vec::with_capacity(raw_args.len());
                    for a in raw_args {
                        args.push(eval_stmt(env, a)?);
                    }
                    return call_func_def(env, &fn_def, &args);
                }
                let mut args = Vec::with_capacity(raw_args.len());
                for a in raw_args {
                    args.push(eval_stmt(env, a)?);
                }
                // Check if `name` is bound to a lambda / callable variable in dynamic scope.
                // In Maxima (Lisp-2), option variables that share a name with a built-in function
                // (e.g. `gcd : spmod; gcd(a, b)`) must NEVER shadow the built-in function in call position.
                if let Some(bound) = env.get_var(name)
                    && bound.as_symbol_name() != Some(name.as_str())
                {
                    let should_invoke_bound = match &bound {
                        Value::Lambda(_, _) | Value::SubscriptedFn(_, _) => true,
                        Value::Symbol(_) => !builtins::is_option_named_builtin(name),
                        _ => false,
                    };
                    if should_invoke_bound {
                        return apply_value(env, &bound, &args);
                    }
                }
                if let Some(rule) = env.pattern.rules.get(name).cloned()
                    && args.len() == 1
                    && let Some(target) = args[0].as_expr().or_else(|| match &args[0] {
                        Value::Str(s) => Some(Expr::Var(format!("\"{s}\""))),
                        Value::Rel(op, l, r) => Some(Expr::Call(
                            op.as_str().to_string(),
                            vec![l.as_expr()?, r.as_expr()?],
                        )),
                        _ => None,
                    })
                {
                    let mut eval_custom = |pred_name: &str, expr: &Expr| -> bool {
                        let arg_val = Value::Expr(expr.clone());
                        let res = if let Some(fn_def) = env.funcs.get(pred_name).cloned() {
                            call_func_def(env, &fn_def, &[arg_val])
                        } else if pred_name.starts_with("lambda(") {
                            if let Ok(stmt) = crate::eval::parser::parse_stmt(pred_name) {
                                eval_stmt(env, &stmt)
                                    .and_then(|lam| apply_value(env, &lam, &[arg_val]))
                            } else {
                                return false;
                            }
                        } else {
                            builtins::call_builtin(env, pred_name, vec![arg_val])
                        };
                        match res {
                            Ok(v) => eval_predicate(env, &v) == Some(true),
                            Err(_) => false,
                        }
                    };
                    match rule.kind {
                        crate::pattern::RuleKind::DefRule => {
                            if let Some(bindings) = crate::pattern::match_expr_with_eval(
                                &rule.pattern,
                                &target,
                                &rule.env_snapshot,
                                &mut eval_custom,
                            ) {
                                if let Some(rhs_stmt) = env.rule_rhs_stmts.get(name).cloned() {
                                    env.push_frame();
                                    for (k, v) in &bindings {
                                        let bv = match v {
                                            Expr::Var(s) if s == "true" => Value::Bool(true),
                                            Expr::Var(s) if s == "false" => Value::Bool(false),
                                            Expr::Var(s)
                                                if s.len() >= 2
                                                    && s.starts_with('"')
                                                    && s.ends_with('"') =>
                                            {
                                                Value::Str(s[1..s.len() - 1].to_string())
                                            }
                                            Expr::Var(s) => Value::Symbol(s.clone()),
                                            other => Value::Expr(other.clone()),
                                        };
                                        env.bind_local(k, bv);
                                    }
                                    let evaluated = eval_stmt(env, &rhs_stmt);
                                    env.pop_frame();
                                    if let Ok(val) = evaluated {
                                        return Ok(val);
                                    }
                                }
                                let replaced = rule
                                    .replacement
                                    .as_ref()
                                    .map(|rhs| {
                                        crate::simp::simp(&crate::pattern::subst_bindings(
                                            rhs, &bindings,
                                        ))
                                    })
                                    .unwrap_or(target);
                                return Ok(
                                    expr_call_to_rel(&replaced).unwrap_or(Value::Expr(replaced))
                                );
                            }
                            return Ok(Value::Bool(false));
                        }
                        crate::pattern::RuleKind::DefMatch => {
                            if let Some(bindings) = crate::pattern::match_expr_with_eval(
                                &rule.pattern,
                                &target,
                                &rule.env_snapshot,
                                &mut eval_custom,
                            ) {
                                if bindings.is_empty() {
                                    return Ok(Value::Bool(true));
                                }
                                let mut eqs = Vec::with_capacity(bindings.len());
                                for (k, v) in bindings {
                                    eqs.push(Value::Eq(
                                        Box::new(Value::Symbol(k)),
                                        Box::new(Value::Expr(v)),
                                    ));
                                }
                                return Ok(Value::List(eqs));
                            }
                            return Ok(Value::Bool(false));
                        }
                        _ => {}
                    }
                }
                return builtins::call_builtin(env, name, args);
            }

            // Subscripted function call `f[2](x)` or `t[n](x)`
            if let Stmt::Subscript(base, subs) = callee.as_ref() {
                let name = match base.as_ref() {
                    Stmt::Var(n) => n.clone(),
                    _ => return Err(EvalError::Runtime("invalid call target".into())),
                };
                let mut sub_vals = Vec::with_capacity(subs.len());
                for s in subs {
                    sub_vals.push(eval_stmt(env, s)?);
                }
                let mut args = Vec::with_capacity(raw_args.len());
                for a in raw_args {
                    args.push(eval_stmt(env, a)?);
                }
                return call_subscripted_fn(env, &name, &sub_vals, &args);
            }

            let cval = eval_stmt(env, callee)?;
            let mut args = Vec::with_capacity(raw_args.len());
            for a in raw_args {
                args.push(eval_stmt(env, a)?);
            }
            apply_value(env, &cval, &args)
        }
    }
}

fn restore_var(env: &mut Env, var: &Option<String>, saved: Option<Value>) {
    if let Some(v) = var
        && let Some(prev) = saved
    {
        env.bind_local(v, prev);
    }
}

fn instantiate_array_fn_body(
    env: &mut Env,
    _name: &str,
    af: &ArrayFuncDef,
    _sub_vals: &[Value],
) -> EvalResult {
    // Evaluate body with dummy symbol args for params so `p[2]` evaluates `ratsimp(...)`.
    let dummy_vals: Vec<Value> = af.params.iter().cloned().map(Value::Symbol).collect();
    for (p, dv) in af.params.iter().zip(dummy_vals.iter()) {
        env.bind_local(p, dv.clone());
    }
    let val = eval_stmt(env, &af.body)?;
    Ok(Value::Lambda(
        af.params.clone(),
        Box::new(value_to_stmt(&val)),
    ))
}

pub(crate) fn expr_to_stmt(e: &Expr) -> Stmt {
    match e {
        Expr::Var(s) => Stmt::Var(s.clone()),
        Expr::Const(_) | Expr::Pi | Expr::E | Expr::I => Stmt::Number(e.clone()),
        Expr::Neg(a) => Stmt::Unary(UnOp::Neg, Box::new(expr_to_stmt(a))),
        Expr::Add(a, b) => Stmt::Binary(
            BinOp::Add,
            Box::new(expr_to_stmt(a)),
            Box::new(expr_to_stmt(b)),
        ),
        Expr::Sub(a, b) => Stmt::Binary(
            BinOp::Sub,
            Box::new(expr_to_stmt(a)),
            Box::new(expr_to_stmt(b)),
        ),
        Expr::Mul(a, b) => Stmt::Binary(
            BinOp::Mul,
            Box::new(expr_to_stmt(a)),
            Box::new(expr_to_stmt(b)),
        ),
        Expr::Div(a, b) => Stmt::Binary(
            BinOp::Div,
            Box::new(expr_to_stmt(a)),
            Box::new(expr_to_stmt(b)),
        ),
        Expr::Pow(a, b) => Stmt::Binary(
            BinOp::Pow,
            Box::new(expr_to_stmt(a)),
            Box::new(expr_to_stmt(b)),
        ),
        Expr::Sin(a) => Stmt::Call(Box::new(Stmt::Var("sin".into())), vec![expr_to_stmt(a)]),
        Expr::Cos(a) => Stmt::Call(Box::new(Stmt::Var("cos".into())), vec![expr_to_stmt(a)]),
        Expr::Tan(a) => Stmt::Call(Box::new(Stmt::Var("tan".into())), vec![expr_to_stmt(a)]),
        Expr::Exp(a) => Stmt::Call(Box::new(Stmt::Var("exp".into())), vec![expr_to_stmt(a)]),
        Expr::Ln(a) => Stmt::Call(Box::new(Stmt::Var("ln".into())), vec![expr_to_stmt(a)]),
        Expr::Sqrt(a) => Stmt::Call(Box::new(Stmt::Var("sqrt".into())), vec![expr_to_stmt(a)]),
        other => Stmt::Number(other.clone()),
    }
}

fn value_to_stmt(v: &Value) -> Stmt {
    match v {
        Value::Expr(e) => expr_to_stmt(e),
        Value::Bool(b) => Stmt::Bool(*b),
        Value::Str(s) => Stmt::Str(s.clone()),
        Value::Symbol(s) => Stmt::Var(s.clone()),
        Value::List(items) => Stmt::List(items.iter().map(value_to_stmt).collect()),
        Value::Set(items) => Stmt::Set(items.iter().map(value_to_stmt).collect()),
        Value::Call(name, args) => Stmt::Call(
            Box::new(Stmt::Var(name.clone())),
            args.iter().map(value_to_stmt).collect(),
        ),
        Value::Rel(op, l, r) => {
            Stmt::Rel(*op, Box::new(value_to_stmt(l)), Box::new(value_to_stmt(r)))
        }
        Value::BoolExpr(op, args) => Stmt::BoolOp(*op, args.iter().map(value_to_stmt).collect()),
        Value::Quoted(s) => s.as_ref().clone(),
        _ => Stmt::Var(v.to_maxima_string()),
    }
}

pub fn func_arity_matches(params: &[String], arg_count: usize) -> bool {
    if let Some(last) = params.last()
        && last.starts_with('[')
        && last.ends_with(']')
    {
        return arg_count >= params.len() - 1;
    }
    params.len() == arg_count
}

pub fn call_func_def(env: &mut Env, def: &FuncDef, args: &[Value]) -> EvalResult {
    if crate::cancel::is_cancelled() {
        return Err(EvalError::Cancelled);
    }
    if env.depth >= Env::MAX_DEPTH || env.stack.len() >= 64 {
        return Err(EvalError::RecursionLimit);
    }
    env.push_frame();
    if let Some(last) = def.params.last()
        && last.starts_with('[')
        && last.ends_with(']')
    {
        let fixed = def.params.len() - 1;
        for (p, a) in def.params[..fixed].iter().zip(args.iter()) {
            env.bind_local(p, a.clone());
        }
        let rest_name = &last[1..last.len() - 1];
        let rest_vals = if args.len() >= fixed {
            args[fixed..].to_vec()
        } else {
            vec![]
        };
        env.bind_local(rest_name, Value::List(rest_vals));
    } else {
        for (p, a) in def.params.iter().zip(args.iter()) {
            env.bind_local(p, a.clone());
        }
    }
    let res = eval_stmt(env, &def.body);
    env.pop_frame();
    match res {
        Err(EvalError::Return(v)) => Ok(v),
        other => other,
    }
}

fn call_subscripted_fn(
    env: &mut Env,
    name: &str,
    sub_vals: &[Value],
    args: &[Value],
) -> EvalResult {
    if let Some(spec) = env
        .array_func_specs
        .get(&(name.to_string(), sub_vals.to_vec()))
        .cloned()
        && spec.params.len() == args.len()
    {
        return call_func_def(env, &spec, args);
    }
    if let Some(af) = env.array_funcs.get(name).cloned()
        && af.sub_params.len() == sub_vals.len()
        && af.params.len() == args.len()
    {
        env.push_frame();
        for (p, v) in af.sub_params.iter().zip(sub_vals.iter()) {
            env.bind_local(p, v.clone());
        }
        // First instantiate the body with formal parameter symbols (Maxima memoizing semantics:
        // `p[2](y+1)` computes `p[2] = lambda([x], ...)` then applies it to `y+1`).
        let instantiated = instantiate_array_fn_body(env, name, &af, sub_vals);
        env.pop_frame();
        if let Ok(lam) = instantiated {
            return apply_value(env, &lam, args);
        }
        env.push_frame();
        for (p, v) in af.sub_params.iter().zip(sub_vals.iter()) {
            env.bind_local(p, v.clone());
        }
        for (p, v) in af.params.iter().zip(args.iter()) {
            env.bind_local(p, v.clone());
        }
        let res = eval_stmt(env, &af.body);
        env.pop_frame();
        return match res {
            Err(EvalError::Return(v)) => Ok(v),
            other => other,
        };
    }
    Ok(Value::Call(
        format!(
            "{name}[{}]",
            sub_vals
                .iter()
                .map(Value::to_maxima_string)
                .collect::<Vec<_>>()
                .join(",")
        ),
        args.to_vec(),
    ))
}

/// Apply any callable `Value` (lambda, symbol, function name, operator string) to `args`.
pub fn apply_value(env: &mut Env, callee: &Value, args: &[Value]) -> EvalResult {
    match callee {
        Value::Lambda(params, body) => {
            if params.len() != args.len() {
                return Err(EvalError::Runtime(format!(
                    "lambda expected {} args, got {}",
                    params.len(),
                    args.len()
                )));
            }
            env.push_frame();
            for (p, a) in params.iter().zip(args.iter()) {
                env.bind_local(p, a.clone());
            }
            let res = eval_stmt(env, body);
            env.pop_frame();
            match res {
                Err(EvalError::Return(v)) => Ok(v),
                other => other,
            }
        }
        Value::SubscriptedFn(name, subs) => call_subscripted_fn(env, name, subs, args),
        Value::Symbol(name) | Value::Str(name) => {
            // Operator strings used in `every("=", a, b)`, `map("+", ...)`, etc.
            match name.as_str() {
                "+" if args.len() == 2 => {
                    eval_binary(env, BinOp::Add, args[0].clone(), args[1].clone())
                }
                "-" if args.len() == 1 => eval_neg(args[0].clone()),
                "-" if args.len() == 2 => {
                    eval_binary(env, BinOp::Sub, args[0].clone(), args[1].clone())
                }
                "*" if args.len() == 2 => {
                    eval_binary(env, BinOp::Mul, args[0].clone(), args[1].clone())
                }
                "/" if args.len() == 2 => {
                    eval_binary(env, BinOp::Div, args[0].clone(), args[1].clone())
                }
                "^" if args.len() == 2 => {
                    eval_binary(env, BinOp::Pow, args[0].clone(), args[1].clone())
                }
                "=" if args.len() == 2 => Ok(Value::Rel(
                    RelOp::Eq,
                    Box::new(args[0].clone()),
                    Box::new(args[1].clone()),
                )),
                "is" if args.len() == 1 => Ok(match eval_predicate(env, &args[0]) {
                    Some(b) => Value::Bool(b),
                    None => Value::Symbol("unknown".into()),
                }),
                "#" if args.len() == 2 => Ok(Value::Rel(
                    RelOp::Ne,
                    Box::new(args[0].clone()),
                    Box::new(args[1].clone()),
                )),
                "<" if args.len() == 2 => Ok(Value::Rel(
                    RelOp::Lt,
                    Box::new(args[0].clone()),
                    Box::new(args[1].clone()),
                )),
                "<=" if args.len() == 2 => Ok(Value::Rel(
                    RelOp::Le,
                    Box::new(args[0].clone()),
                    Box::new(args[1].clone()),
                )),
                ">" if args.len() == 2 => Ok(Value::Rel(
                    RelOp::Gt,
                    Box::new(args[0].clone()),
                    Box::new(args[1].clone()),
                )),
                ">=" if args.len() == 2 => Ok(Value::Rel(
                    RelOp::Ge,
                    Box::new(args[0].clone()),
                    Box::new(args[1].clone()),
                )),
                "and" => Ok(simplify_bool_expr(BoolOp::And, args.to_vec())),
                "or" => Ok(simplify_bool_expr(BoolOp::Or, args.to_vec())),
                "not" => Ok(simplify_bool_expr(BoolOp::Not, args.to_vec())),
                other => {
                    if let Some(def) = env.funcs.get(other).cloned()
                        && func_arity_matches(&def.params, args.len())
                    {
                        return call_func_def(env, &def, args);
                    }
                    builtins::call_builtin(env, other, args.to_vec())
                }
            }
        }
        Value::Expr(Expr::Var(name)) => apply_value(env, &Value::Symbol(name.clone()), args),
        _ => Err(EvalError::Runtime(format!("cannot apply {callee}"))),
    }
}

/// Evaluate a quoted expression `'expr` — suppresses variable/call evaluation,
/// while applying Maxima's simplification for booleans (`and`, `or`, `not`).
#[allow(clippy::only_used_in_recursion)]
pub fn eval_quoted(env: &Env, stmt: &Stmt) -> Value {
    match stmt {
        Stmt::Number(e) => Value::Expr(e.clone()),
        Stmt::BfloatLit(raw) => {
            #[cfg(feature = "bfloat")]
            {
                let prec = env.get_fpprec();
                if let Ok(bf) = crate::bfloat::BfloatWrapper::parse(raw, prec) {
                    return Value::Expr(Expr::Bfloat(bf));
                }
            }
            let normalized = raw.replace(['b', 'B'], "e");
            if let Some(r) = crate::parser::parse_exact_rational(&normalized) {
                return Value::Expr(Expr::Const(r));
            }
            Value::Symbol(raw.clone())
        }
        Stmt::Str(s) => Value::Str(s.clone()),
        Stmt::Bool(b) => Value::Bool(*b),
        Stmt::Var(s) => match s.as_str() {
            "%pi" => Value::Expr(Expr::pi()),
            "%e" => Value::Expr(Expr::e()),
            #[cfg(feature = "complex")]
            "%i" => Value::Expr(Expr::i()),
            _ => Value::Symbol(s.clone()),
        },
        Stmt::List(items) => Value::List(items.iter().map(|i| eval_quoted(env, i)).collect()),
        Stmt::Set(items) => Value::Set(items.iter().map(|i| eval_quoted(env, i)).collect()),
        Stmt::Quote(inner) => {
            let inner_v = eval_quoted(env, inner);
            Value::Quoted(Box::new(value_to_stmt(&inner_v)))
        }
        Stmt::BoolOp(op, args) => {
            let vals = args.iter().map(|a| eval_quoted(env, a)).collect();
            simplify_bool_expr(*op, vals)
        }
        Stmt::Rel(op, l, r) => Value::Rel(
            *op,
            Box::new(eval_quoted(env, l)),
            Box::new(eval_quoted(env, r)),
        ),
        Stmt::Unary(UnOp::Neg, a) => {
            let v = eval_quoted(env, a);
            eval_neg(v).unwrap_or_else(|_| Value::Quoted(Box::new(stmt.clone())))
        }
        Stmt::Binary(op, l, r) => {
            let lv = eval_quoted(env, l);
            let rv = eval_quoted(env, r);
            if let (Some(le), Some(re)) = (lv.as_expr(), rv.as_expr()) {
                let expr = match op {
                    BinOp::Add => Expr::add(le, re),
                    BinOp::Sub => Expr::sub(le, re),
                    BinOp::Mul => Expr::mul(le, re),
                    BinOp::Div => Expr::div(le, re),
                    BinOp::Pow => Expr::pow(le, re),
                    _ => {
                        let sym = match op {
                            BinOp::Dot => ".",
                            BinOp::NCExpt => "^^",
                            _ => "?",
                        };
                        return Value::Call(sym.to_string(), vec![lv, rv]);
                    }
                };
                return Value::Expr(expr);
            }
            let sym = match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
                BinOp::Pow => "^",
                BinOp::Dot => ".",
                BinOp::NCExpt => "^^",
            };
            Value::Call(sym.to_string(), vec![lv, rv])
        }
        Stmt::Call(callee, args) => {
            if let Stmt::LispVar(name) = callee.as_ref() {
                let qargs = args.iter().map(|a| eval_quoted(env, a)).collect();
                return Value::Call(name.clone(), qargs);
            }
            if let Stmt::Var(name) = callee.as_ref() {
                // Support quoted `"and"()`, `"or"()`, `"not"()` from `rtest_boolean.mac`!
                match name.as_str() {
                    "and" => {
                        let vals = args.iter().map(|a| eval_quoted(env, a)).collect();
                        return simplify_bool_expr(BoolOp::And, vals);
                    }
                    "or" => {
                        let vals = args.iter().map(|a| eval_quoted(env, a)).collect();
                        return simplify_bool_expr(BoolOp::Or, vals);
                    }
                    "not" => {
                        let vals = args.iter().map(|a| eval_quoted(env, a)).collect();
                        return simplify_bool_expr(BoolOp::Not, vals);
                    }
                    "set" => {
                        let set: BTreeSet<Value> =
                            args.iter().map(|a| eval_quoted(env, a)).collect();
                        return Value::Set(set);
                    }
                    "is" | "maybe" if args.len() == 1 => {
                        let inner = eval_quoted(env, &args[0]);
                        return match inner {
                            Value::Bool(b) => Value::Bool(b),
                            other => Value::Call(name.clone(), vec![other]),
                        };
                    }
                    "hstep" if args.len() == 1 => {
                        let inner = eval_quoted(env, &args[0]);
                        if let Some(e) = inner.as_expr() {
                            #[cfg(feature = "specfn")]
                            if let Some(ev) = crate::specfn::hstep_eval(&e) {
                                return Value::Expr(ev);
                            }
                        }
                        return Value::Call(name.clone(), vec![inner]);
                    }
                    "min" | "max" => {
                        let qargs: Vec<Value> = args.iter().map(|a| eval_quoted(env, a)).collect();
                        let exprs: Option<Vec<Expr>> = qargs.iter().map(Value::as_expr).collect();
                        if let Some(es) = exprs {
                            let res = if name == "min" {
                                crate::simp::power::simp_min(&es)
                            } else {
                                crate::simp::power::simp_max(&es)
                            };
                            if let Some(e) = res {
                                return Value::Expr(e);
                            }
                        }
                        return Value::Call(name.clone(), qargs);
                    }
                    "diff" if args.len() == 2 => {
                        let mut qargs: Vec<Value> =
                            args.iter().map(|a| eval_quoted(env, a)).collect();
                        qargs.push(Value::int(1));
                        return Value::Call(name.clone(), qargs);
                    }
                    _ => {}
                }
                let qargs = args.iter().map(|a| eval_quoted(env, a)).collect();
                return Value::Call(name.clone(), qargs);
            }
            Value::Quoted(Box::new(stmt.clone()))
        }
        Stmt::Subscript(base, subs) => {
            if let Stmt::Var(name) = base.as_ref() {
                let s: Vec<Value> = subs.iter().map(|x| eval_quoted(env, x)).collect();
                return Value::SubscriptedFn(name.clone(), s);
            }
            Value::Quoted(Box::new(stmt.clone()))
        }
        _ => Value::Quoted(Box::new(stmt.clone())),
    }
}

/// Simplification of boolean expressions matching `rtest_boolean.mac` and `simp.lisp`:
/// - `and()` -> `true`, `or()` -> `false`
/// - Flatten nested `and`/`or` preserving order
/// - Identity/annihilator (`true`/`false`)
/// - Double negation `not not a -> a`
/// - De Morgan's laws `not(a and b) -> (not a) or (not b)`, `not(a or b) -> (not a) and (not b)`
pub fn simplify_bool_expr(op: BoolOp, args: Vec<Value>) -> Value {
    match op {
        BoolOp::Not => {
            let Some(arg) = args.into_iter().next() else {
                return Value::BoolExpr(BoolOp::Not, vec![]);
            };
            match arg {
                Value::Bool(b) => Value::Bool(!b),
                Value::BoolExpr(BoolOp::Not, mut inner) if inner.len() == 1 => {
                    if let Some(v) = inner.pop() {
                        v
                    } else {
                        Value::BoolExpr(BoolOp::Not, inner)
                    }
                }
                Value::BoolExpr(BoolOp::And, items) => {
                    let negated = items
                        .into_iter()
                        .map(|it| simplify_bool_expr(BoolOp::Not, vec![it]))
                        .collect();
                    simplify_bool_expr(BoolOp::Or, negated)
                }
                Value::BoolExpr(BoolOp::Or, items) => {
                    let negated = items
                        .into_iter()
                        .map(|it| simplify_bool_expr(BoolOp::Not, vec![it]))
                        .collect();
                    simplify_bool_expr(BoolOp::And, negated)
                }
                Value::Rel(RelOp::Gt, l, r) => Value::Rel(RelOp::Le, l, r),
                Value::Rel(RelOp::Ge, l, r) => Value::Rel(RelOp::Lt, l, r),
                Value::Rel(RelOp::Lt, l, r) => Value::Rel(RelOp::Ge, l, r),
                Value::Rel(RelOp::Le, l, r) => Value::Rel(RelOp::Gt, l, r),
                Value::Rel(RelOp::Equal, l, r) => Value::Rel(RelOp::NotEq, l, r),
                Value::Rel(RelOp::NotEq, l, r) => Value::Rel(RelOp::Equal, l, r),
                other => Value::BoolExpr(BoolOp::Not, vec![other]),
            }
        }
        BoolOp::And => {
            let mut flat = Vec::new();
            for a in args {
                match a {
                    Value::Bool(false) => return Value::Bool(false),
                    Value::Bool(true) => continue,
                    Value::BoolExpr(BoolOp::And, nested) => flat.extend(nested),
                    other => flat.push(other),
                }
            }
            if flat.is_empty() {
                Value::Bool(true)
            } else if flat.len() == 1 {
                flat.pop().unwrap_or(Value::Bool(true))
            } else {
                Value::BoolExpr(BoolOp::And, flat)
            }
        }
        BoolOp::Or => {
            let mut flat = Vec::new();
            for a in args {
                match a {
                    Value::Bool(true) => return Value::Bool(true),
                    Value::Bool(false) => continue,
                    Value::BoolExpr(BoolOp::Or, nested) => flat.extend(nested),
                    other => flat.push(other),
                }
            }
            if flat.is_empty() {
                Value::Bool(false)
            } else if flat.len() == 1 {
                flat.pop().unwrap_or(Value::Bool(false))
            } else {
                Value::BoolExpr(BoolOp::Or, flat)
            }
        }
    }
}

/// Evaluate a boolean/relational predicate to `Some(true)`, `Some(false)`, or `None` (`unknown`).
pub fn eval_predicate(env: &Env, v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Symbol(s) if s == "true" => Some(true),
        Value::Symbol(s) if s == "false" => Some(false),
        Value::BoolExpr(BoolOp::Not, args) if args.len() == 1 => {
            eval_predicate(env, &args[0]).map(|b| !b)
        }
        Value::BoolExpr(BoolOp::And, args) => {
            let mut unknown = false;
            for a in args {
                match eval_predicate(env, a) {
                    Some(false) => return Some(false),
                    None => unknown = true,
                    Some(true) => {}
                }
            }
            if unknown { None } else { Some(true) }
        }
        Value::BoolExpr(BoolOp::Or, args) => {
            let mut unknown = false;
            for a in args {
                match eval_predicate(env, a) {
                    Some(true) => return Some(true),
                    None => unknown = true,
                    Some(false) => {}
                }
            }
            if unknown { None } else { Some(false) }
        }
        Value::Rel(op, l, r) => eval_rel(env, *op, l, r),
        Value::Eq(l, r) => Some(l == r),
        _ => None,
    }
}

fn eval_equal_values(env: &Env, l: &Value, r: &Value) -> Option<bool> {
    // Booleans and strings
    match (l, r) {
        (Value::Rel(_, _, _), Value::Rel(_, _, _)) => {
            return if l == r { Some(true) } else { None };
        }
        (Value::Bool(a), Value::Bool(b)) => return Some(a == b),
        (Value::Str(a), Value::Str(b)) => return Some(a == b),
        (Value::List(a), Value::List(b)) => {
            if a.len() != b.len() {
                return Some(false);
            }
            let mut unknown = false;
            for (x, y) in a.iter().zip(b.iter()) {
                match eval_equal_values(env, x, y) {
                    Some(false) => return Some(false),
                    None => unknown = true,
                    Some(true) => {}
                }
            }
            return if unknown { None } else { Some(true) };
        }
        (Value::Matrix(a), Value::Matrix(b)) => {
            if a.len() != b.len() {
                return Some(false);
            }
            let mut unknown = false;
            for (ra, rb) in a.iter().zip(b.iter()) {
                if ra.len() != rb.len() {
                    return Some(false);
                }
                for (x, y) in ra.iter().zip(rb.iter()) {
                    match eval_equal_values(env, x, y) {
                        Some(false) => return Some(false),
                        None => unknown = true,
                        Some(true) => {}
                    }
                }
            }
            return if unknown { None } else { Some(true) };
        }
        (Value::Set(a), Value::Set(b)) => {
            if a == b {
                return Some(true);
            }
            // Sets containing symbolic elements could collapse if elements are equal (e.g. {a,b,c} vs {a,b}).
            let has_symbolic = |s: &std::collections::BTreeSet<Value>| {
                s.iter()
                    .any(|v| v.as_expr().is_some_and(|e| !e.variables().is_empty()))
            };
            if a.len() != b.len() && !has_symbolic(a) && !has_symbolic(b) {
                return Some(false);
            }
            return None;
        }
        _ => {}
    }

    // Special Maxima infinity/indeterminate symbols
    let is_ind_und = |v: &Value| {
        matches!(v.as_symbol_name(), Some("ind" | "und"))
            || matches!(v.as_expr(), Some(Expr::Var(s)) if s == "ind" || s == "und")
    };
    let is_inf_kind = |v: &Value| -> Option<&'static str> {
        let name = match v.as_symbol_name() {
            Some(s) => s.to_string(),
            None => match v.as_expr() {
                Some(Expr::Var(s)) => s,
                _ => return None,
            },
        };
        match name.as_str() {
            "inf" => Some("inf"),
            "minf" => Some("minf"),
            "infinity" => Some("infinity"),
            "ind" => Some("ind"),
            "und" => Some("und"),
            _ => None,
        }
    };
    if is_ind_und(l) || is_ind_und(r) {
        return Some(false);
    }
    if let (Some(il), Some(ir)) = (is_inf_kind(l), is_inf_kind(r)) {
        return Some(il == ir);
    }
    // Finite symbolic variable or number is never equal to inf / minf / infinity.
    if is_inf_kind(l).is_some() || is_inf_kind(r).is_some() {
        return Some(false);
    }

    if l == r {
        return Some(true);
    }

    // Compare symbolic expressions via assumptions DB + radcan/ratsimp + numeric check
    if let (Some(le), Some(re)) = (l.as_expr(), r.as_expr()) {
        let lr = env.resolve_expr(&le);
        let rr = env.resolve_expr(&re);
        if lr == rr {
            return Some(true);
        }
        // Pure real vs non-zero pure imaginary -> false.
        let (l_re, l_im) = crate::complex::rectform(&lr);
        let (r_re, r_im) = crate::complex::rectform(&rr);
        let l_is_real = l_im.is_zero()
            && !crate::assume::featurep(
                &env.assumptions,
                &lr,
                crate::assume::PropertyKind::Complex,
            );
        let r_is_real = r_im.is_zero()
            && !crate::assume::featurep(
                &env.assumptions,
                &rr,
                crate::assume::PropertyKind::Complex,
            );
        let l_nonreal = !l_im.is_zero()
            && matches!(
                crate::assume::csign(&l_im, Some(&env.assumptions)),
                crate::assume::Sign::Pos | crate::assume::Sign::Neg | crate::assume::Sign::NonZero
            );
        let r_nonreal = !r_im.is_zero()
            && matches!(
                crate::assume::csign(&r_im, Some(&env.assumptions)),
                crate::assume::Sign::Pos | crate::assume::Sign::Neg | crate::assume::Sign::NonZero
            );
        if (l_is_real && r_nonreal) || (r_is_real && l_nonreal) {
            return Some(false);
        }
        let _ = (l_re, r_re);
        match env
            .assumptions
            .is(&lr, crate::assume::Comparison::Equal, &rr)
        {
            crate::assume::PredicateResult::True => return Some(true),
            crate::assume::PredicateResult::False => return Some(false),
            crate::assume::PredicateResult::Unknown => {}
        }
        // Substitute assumed variable equalities (e.g. equal(x, z)) and re-check difference.
        let (lr_s, rr_s) = (
            env.assumptions.canonicalize_equal(&lr),
            env.assumptions.canonicalize_equal(&rr),
        );
        if lr_s == rr_s {
            return Some(true);
        }
        let diff = Expr::sub(lr_s, rr_s);
        let simp_diff = crate::simp::simp(&diff);
        if simp_diff.is_zero() {
            return Some(true);
        }
        let rad = crate::maxima_ops::radcan(&simp_diff);
        if rad.is_zero() {
            return Some(true);
        }
        if let Ok(rat) = crate::poly::ratsimp(&rad) {
            if rat.is_zero() {
                return Some(true);
            }
            if let Some(val) = rat.eval(&std::collections::HashMap::new()) {
                return Some(val.abs() < 1e-12);
            }
            if let Some((re, im)) = crate::complex::eval_complex_f64(&rat) {
                return Some(re.hypot(im) < 1e-12);
            }
        }
        if let Some(val) = diff.eval(&std::collections::HashMap::new()) {
            return Some(val.abs() < 1e-12);
        }
        if let Some((re, im)) = crate::complex::eval_complex_f64(&diff) {
            return Some(re.hypot(im) < 1e-12);
        }
        return None;
    }

    Some(false)
}

pub fn eval_rel(env: &Env, op: RelOp, l: &Value, r: &Value) -> Option<bool> {
    match op {
        RelOp::Eq => Some(l == r),
        RelOp::Ne => Some(l != r),
        RelOp::Equal | RelOp::NotEq => {
            let eq = eval_equal_values(env, l, r);
            eq.map(|b| if op == RelOp::Equal { b } else { !b })
        }
        RelOp::Lt | RelOp::Le | RelOp::Gt | RelOp::Ge => {
            if let (Some(le), Some(re)) = (l.as_expr(), r.as_expr()) {
                let lr = env.resolve_expr(&le);
                let rr = env.resolve_expr(&re);
                if let (Some(a), Some(b)) = (
                    lr.eval(&std::collections::HashMap::new()),
                    rr.eval(&std::collections::HashMap::new()),
                ) && a.is_finite()
                    && b.is_finite()
                {
                    return Some(match op {
                        RelOp::Lt => a < b,
                        RelOp::Le => a <= b,
                        RelOp::Gt => a > b,
                        RelOp::Ge => a >= b,
                        _ => unreachable!(),
                    });
                }
                if let (Some((ar, ai)), Some((br, bi))) = (
                    crate::complex::eval_complex_f64(&lr),
                    crate::complex::eval_complex_f64(&rr),
                ) && ar.is_finite()
                    && br.is_finite()
                    && ai.abs() < 1e-15 * ar.abs().max(1.0)
                    && bi.abs() < 1e-15 * br.abs().max(1.0)
                {
                    return Some(match op {
                        RelOp::Lt => ar < br,
                        RelOp::Le => ar <= br,
                        RelOp::Gt => ar > br,
                        RelOp::Ge => ar >= br,
                        _ => unreachable!(),
                    });
                }
                // Try assumptions DB sign check on `lr - rr`
                let diff = Expr::sub(lr, rr);
                let sign = crate::assume::csign(&diff, Some(&env.assumptions));
                return match (op, sign) {
                    (RelOp::Lt, crate::assume::Sign::Neg) => Some(true),
                    (
                        RelOp::Lt,
                        crate::assume::Sign::Pos
                        | crate::assume::Sign::Zero
                        | crate::assume::Sign::NonNeg,
                    ) => Some(false),
                    (
                        RelOp::Le,
                        crate::assume::Sign::Neg
                        | crate::assume::Sign::Zero
                        | crate::assume::Sign::NonPos,
                    ) => Some(true),
                    (RelOp::Le, crate::assume::Sign::Pos) => Some(false),
                    (RelOp::Gt, crate::assume::Sign::Pos) => Some(true),
                    (
                        RelOp::Gt,
                        crate::assume::Sign::Neg
                        | crate::assume::Sign::Zero
                        | crate::assume::Sign::NonPos,
                    ) => Some(false),
                    (
                        RelOp::Ge,
                        crate::assume::Sign::Pos
                        | crate::assume::Sign::Zero
                        | crate::assume::Sign::NonNeg,
                    ) => Some(true),
                    (RelOp::Ge, crate::assume::Sign::Neg) => Some(false),
                    _ => None,
                };
            }
            None
        }
    }
}

pub fn eval_neg(v: Value) -> EvalResult {
    match v {
        Value::Expr(Expr::Const(r)) => Ok(Value::Expr(Expr::Const(-r))),
        Value::Expr(e) => Ok(Value::Expr(Expr::neg(e))),
        Value::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for it in items {
                out.push(eval_neg(it)?);
            }
            Ok(Value::List(out))
        }
        Value::Symbol(s) => Ok(Value::Expr(Expr::neg(Expr::var(&s)))),
        Value::Call(name, args) => {
            let mut expr_args = Vec::with_capacity(args.len());
            for a in &args {
                match a.as_expr() {
                    Some(e) => expr_args.push(e),
                    None => {
                        return Err(EvalError::Runtime(format!(
                            "cannot negate {}",
                            Value::Call(name, args)
                        )));
                    }
                }
            }
            Ok(Value::Expr(Expr::neg(Expr::Call(name, expr_args))))
        }
        other => Err(EvalError::Runtime(format!("cannot negate {other}"))),
    }
}

pub fn eval_binary(env: &Env, op: BinOp, l: Value, r: Value) -> EvalResult {
    // List arithmetic when `listarith` is true
    if env.listarith {
        match (&l, &r) {
            (Value::List(ls), Value::List(rs)) if ls.len() == rs.len() => {
                let mut out = Vec::with_capacity(ls.len());
                for (a, b) in ls.iter().zip(rs.iter()) {
                    out.push(eval_binary(env, op, a.clone(), b.clone())?);
                }
                return Ok(Value::List(out));
            }
            (Value::List(ls), scalar) if !matches!(scalar, Value::List(_)) => {
                let mut out = Vec::with_capacity(ls.len());
                for a in ls {
                    out.push(eval_binary(env, op, a.clone(), scalar.clone())?);
                }
                return Ok(Value::List(out));
            }
            (scalar, Value::List(rs)) if !matches!(scalar, Value::List(_)) => {
                let mut out = Vec::with_capacity(rs.len());
                for b in rs {
                    out.push(eval_binary(env, op, scalar.clone(), b.clone())?);
                }
                return Ok(Value::List(out));
            }
            _ => {}
        }
    }

    // Equation arithmetic: `a = b` with scalar/expr
    if matches!(op, BinOp::Pow)
        && let Value::Set(_) = r
    {
        return Ok(Value::Call("^".to_string(), vec![l, r]));
    }

    if matches!(op, BinOp::Dot) {
        #[cfg(feature = "matrix")]
        {
            return crate::matrix::dot::eval_dot(env, l, r);
        }
        #[cfg(not(feature = "matrix"))]
        {
            return Ok(Value::Call(".".to_string(), vec![l, r]));
        }
    }
    if matches!(op, BinOp::NCExpt) {
        #[cfg(feature = "matrix")]
        {
            return crate::matrix::dot::eval_ncpow(env, l, r);
        }
        #[cfg(not(feature = "matrix"))]
        {
            return Ok(Value::Call("^^".to_string(), vec![l, r]));
        }
    }

    // Taylor-series arithmetic: preserve truncation order from `Value::Taylor` metadata.
    if matches!(
        op,
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Pow
    ) && (matches!(&l, Value::Taylor(_, _)) || matches!(&r, Value::Taylor(_, _)))
        && let (Some(le), Some(re)) = (l.as_expr(), r.as_expr())
    {
        let info = match (&l, &r) {
            (Value::Taylor(_, i), _) => (**i).clone(),
            (_, Value::Taylor(_, i)) => (**i).clone(),
            _ => Vec::new(),
        };
        let combined = match op {
            BinOp::Add => Expr::add(le.clone(), re.clone()),
            BinOp::Sub => Expr::sub(le.clone(), re.clone()),
            BinOp::Mul => Expr::mul(le.clone(), re.clone()),
            BinOp::Div => Expr::div(le.clone(), re.clone()),
            BinOp::Pow => Expr::pow(le.clone(), re.clone()),
            _ => unreachable!(),
        };
        let specs: Vec<(String, Expr, i64, bool)> = if info.len() >= 3
            && let (Value::List(vs), Value::List(ps), Value::List(os)) =
                (&info[0], &info[1], &info[2])
        {
            vs.iter()
                .zip(ps.iter())
                .zip(os.iter())
                .filter_map(|((v, p), o)| {
                    Some((
                        v.as_symbol_name()?.to_string(),
                        p.as_expr()?,
                        o.as_i64()?,
                        false,
                    ))
                })
                .collect()
        } else if let Some(Value::List(xs)) = info.first()
            && xs.len() >= 3
            && let (Some(var), Some(pt), Some(ord)) =
                (xs[0].as_symbol_name(), xs[1].as_expr(), xs[2].as_i64())
        {
            let asymp = xs
                .get(3)
                .and_then(Value::as_symbol_name)
                .is_some_and(|s| s == "asymp");
            vec![(var.to_string(), pt, ord, asymp)]
        } else {
            Vec::new()
        };
        if !specs.is_empty() {
            let mut cur = combined;
            let mut ok = true;
            for (var, pt, ord, asymp) in &specs {
                let expanded = if *asymp {
                    crate::series::puiseux::puiseux_expand(&cur, var, pt, *ord, true)
                } else {
                    crate::series::taylor(&cur, var, pt, *ord)
                };
                if let Some(ex) = expanded {
                    cur = crate::simp::simp_with_ctx(&ex, &env.simp_ctx());
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                return Ok(Value::Taylor(Box::new(cur), Box::new(info)));
            }
        }
    }

    // Matrix element-wise +/- and scalar-matrix */÷ arithmetic.
    match (&l, &r) {
        (Value::Matrix(a), Value::Matrix(b))
            if a.len() == b.len()
                && a.iter().zip(b.iter()).all(|(ra, rb)| ra.len() == rb.len())
                && matches!(op, BinOp::Add | BinOp::Sub) =>
        {
            let mut out = Vec::with_capacity(a.len());
            for (ra, rb) in a.iter().zip(b.iter()) {
                let mut row = Vec::with_capacity(ra.len());
                for (ea, eb) in ra.iter().zip(rb.iter()) {
                    row.push(eval_binary(env, op, ea.clone(), eb.clone())?);
                }
                out.push(row);
            }
            return Ok(Value::Matrix(out));
        }
        (Value::Matrix(m), scalar)
            if !matches!(scalar, Value::Matrix(_) | Value::List(_))
                && matches!(op, BinOp::Mul | BinOp::Div) =>
        {
            let mut out = Vec::with_capacity(m.len());
            for rm in m {
                let mut row = Vec::with_capacity(rm.len());
                for em in rm {
                    row.push(eval_binary(env, op, em.clone(), scalar.clone())?);
                }
                out.push(row);
            }
            return Ok(Value::Matrix(out));
        }
        (scalar, Value::Matrix(m))
            if !matches!(scalar, Value::Matrix(_) | Value::List(_)) && matches!(op, BinOp::Mul) =>
        {
            let mut out = Vec::with_capacity(m.len());
            for rm in m {
                let mut row = Vec::with_capacity(rm.len());
                for em in rm {
                    row.push(eval_binary(env, op, scalar.clone(), em.clone())?);
                }
                out.push(row);
            }
            return Ok(Value::Matrix(out));
        }
        _ => {}
    }

    // Element-wise arithmetic on matching relational equations (e.g., `(x = a) - (x = b) -> 0 = a - b`)
    if let (Value::Rel(op1, l1, r1), Value::Rel(op2, l2, r2)) = (&l, &r)
        && op1 == op2
        && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div)
    {
        let nl = eval_binary(env, op, (**l1).clone(), (**l2).clone())?;
        let nr = eval_binary(env, op, (**r1).clone(), (**r2).clone())?;
        return Ok(Value::Rel(*op1, Box::new(nl), Box::new(nr)));
    }

    // Symbolic fallback when a subscripted variable (`x[1]`, `t[k]`) or non-Expr call appears in arithmetic.
    if (l.as_expr().is_none() || r.as_expr().is_none())
        && (matches!(l, Value::SubscriptedFn(_, _))
            || matches!(r, Value::SubscriptedFn(_, _))
            || matches!(&l, Value::Call(n, _) if matches!(n.as_str(), "+" | "-" | "*" | "/" | "^" | "^^" | "."))
            || matches!(&r, Value::Call(n, _) if matches!(n.as_str(), "+" | "-" | "*" | "/" | "^" | "^^" | ".")))
        && matches!(
            op,
            BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::Pow
                | BinOp::Dot
                | BinOp::NCExpt
        )
        && (l.as_expr().is_some() || matches!(l, Value::SubscriptedFn(_, _) | Value::Call(_, _)))
        && (r.as_expr().is_some() || matches!(r, Value::SubscriptedFn(_, _) | Value::Call(_, _)))
    {
        if matches!(op, BinOp::Add) && l.as_i64() == Some(0) {
            return Ok(r);
        }
        if matches!(op, BinOp::Add) && r.as_i64() == Some(0) {
            return Ok(l);
        }
        let sym = match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Pow => "^",
            BinOp::Dot => ".",
            BinOp::NCExpt => "^^",
        };
        return Ok(Value::Call(sym.to_string(), vec![l, r]));
    }

    let (Some(le), Some(re)) = (l.as_expr(), r.as_expr()) else {
        return Err(EvalError::Runtime(format!(
            "invalid binary operands: {l}, {r}"
        )));
    };

    // BigFloat folding when either operand is a bfloat
    #[cfg(feature = "bfloat")]
    {
        let bf_pair: Option<(crate::bfloat::BfloatWrapper, crate::bfloat::BfloatWrapper)> =
            match (&le, &re) {
                (Expr::Bfloat(a), Expr::Bfloat(b)) => Some((a.clone(), b.clone())),
                (Expr::Bfloat(a), Expr::Const(b)) => {
                    crate::bfloat::BfloatWrapper::from_rational(b, a.prec)
                        .ok()
                        .map(|bb| (a.clone(), bb))
                }
                (Expr::Const(a), Expr::Bfloat(b)) => {
                    crate::bfloat::BfloatWrapper::from_rational(a, b.prec)
                        .ok()
                        .map(|ba| (ba, b.clone()))
                }
                _ => None,
            };
        if let Some((a, b)) = bf_pair {
            let res = match op {
                BinOp::Add => Some(a.add(&b)),
                BinOp::Sub => Some(a.sub(&b)),
                BinOp::Mul => Some(a.mul(&b)),
                BinOp::Div => a.div(&b).ok(),
                BinOp::Pow => a.pow(&b).ok(),
                _ => None,
            };
            if let Some(bf) = res {
                return Ok(Value::Expr(Expr::Bfloat(bf)));
            }
        }
    }

    // Raise on undefined 0^e (e <= 0 or pure-imaginary) so `errcatch(...)` catches it.
    if matches!(op, BinOp::Pow) {
        let base_is_zero = match &le {
            Expr::Const(r) => r.is_zero(),
            #[cfg(feature = "bfloat")]
            Expr::Bfloat(bf) => bf.value == dashu_float::DBig::ZERO,
            _ => false,
        };
        if base_is_zero {
            let exp_is_nonpos = match &re {
                Expr::Const(r) => !num_traits::Signed::is_positive(r),
                #[cfg(feature = "bfloat")]
                Expr::Bfloat(bf) => bf.value <= dashu_float::DBig::ZERO,
                _ => matches!(
                    env.assumptions.csign_mode(&re),
                    crate::assume::Sign::Zero
                        | crate::assume::Sign::Neg
                        | crate::assume::Sign::NonPos
                ),
            };
            let exp_is_imag = matches!(
                env.assumptions.csign_mode(&re),
                crate::assume::Sign::Imaginary
            ) || {
                #[cfg(feature = "complex")]
                {
                    let (rp, ip) = crate::complex::rectform(&re);
                    rp.is_zero() && !ip.is_zero()
                }
                #[cfg(not(feature = "complex"))]
                {
                    false
                }
            };
            if exp_is_nonpos || exp_is_imag {
                return Err(EvalError::Runtime(
                    "expt: undefined: 0 to a nonpositive exponent".into(),
                ));
            }
        }
    }

    // Exact rational folding for constants (use f64 fast path when `numer: true` to avoid blowup)
    if let (Expr::Const(a), Expr::Const(b)) = (&le, &re) {
        if env.is_numer()
            && let (Some(af), Some(bf)) = (a.to_f64(), b.to_f64())
        {
            let rf = match op {
                BinOp::Add => Some(af + bf),
                BinOp::Sub => Some(af - bf),
                BinOp::Mul => Some(af * bf),
                BinOp::Div if bf != 0.0 => Some(af / bf),
                BinOp::Pow => Some(af.powf(bf)),
                _ => None,
            };
            if let Some(res) = rf
                && res.is_finite()
                && let Some(r) = crate::parser::parse_exact_rational(&format!("{res}"))
            {
                return Ok(Value::Expr(Expr::Const(r)));
            }
        }
        let folded = match op {
            BinOp::Add => Some(a + b),
            BinOp::Sub => Some(a - b),
            BinOp::Mul => Some(a * b),
            BinOp::Div if !b.is_zero() => Some(a / b),
            BinOp::Pow if Rat::is_integer(b) => b.numer().to_i32().and_then(|exp| {
                if exp <= 0 && a.is_zero() {
                    None
                } else if exp.unsigned_abs() <= 256 {
                    Some(pow_rat(a, exp))
                } else {
                    None
                }
            }),
            _ => None,
        };
        if let Some(res) = folded {
            return Ok(Value::Expr(Expr::Const(res)));
        }
    }

    let expr = match op {
        BinOp::Add => Expr::add(le, re),
        BinOp::Sub => Expr::sub(le, re),
        BinOp::Mul => Expr::mul(le, re),
        BinOp::Div => Expr::div(le, re),
        BinOp::Pow => Expr::pow(le, re),
        BinOp::Dot => {
            return Ok(Value::Call(".".to_string(), vec![l, r]));
        }
        BinOp::NCExpt => {
            return Ok(Value::Call("^^".to_string(), vec![l, r]));
        }
    };
    if env.simp && expr.node_count() <= 200 {
        Ok(Value::Expr(crate::simp::simp_with_ctx(
            &expr,
            &env.simp_ctx(),
        )))
    } else {
        Ok(Value::Expr(expr))
    }
}

fn pow_rat(base: &BigRational, exp: i32) -> BigRational {
    if exp == 0 {
        return BigRational::one();
    }
    let pos = exp.unsigned_abs();
    let mut acc = BigRational::one();
    let mut cur = base.clone();
    let mut p = pos;
    while p > 0 {
        if p & 1 == 1 {
            acc *= &cur;
        }
        p >>= 1;
        if p > 0 {
            cur = &cur * &cur;
        }
    }
    if exp < 0 { acc.recip() } else { acc }
}

fn eval_factorial(v: Value, double: bool) -> EvalResult {
    let Some(e) = v.as_expr() else {
        return Err(EvalError::Runtime("factorial requires expression".into()));
    };
    if let Expr::Const(ref r) = e
        && Rat::is_integer(r)
        && let Some(n) = r.numer().to_u32()
        && n <= 200
    {
        let mut acc = BigInt::one();
        let step = if double { 2 } else { 1 };
        let mut k = n;
        while k > 1 {
            acc *= BigInt::from(k);
            k = k.saturating_sub(step);
        }
        return Ok(Value::Expr(Expr::Const(BigRational::from_integer(acc))));
    }
    if double {
        let half = Expr::div(e.clone(), Expr::int(2));
        Ok(Value::Expr(Expr::special_fn(
            crate::specfn::SpecialFnKind::Genfact,
            vec![e, half, Expr::int(2)],
        )))
    } else {
        Ok(Value::Expr(Expr::factorial(e)))
    }
}
