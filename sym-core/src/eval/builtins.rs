//! Built-in functions, special forms, introspection, list/map/apply, and CAS bridges.
//!
//! References:
//! - `References/maxima-5.50.0/src/mstuff.lisp`
//! - `References/maxima-5.50.0/src/comm.lisp`
//! - `References/maxima-5.50.0/src/suprv1.lisp`

use std::collections::BTreeSet;

use crate::assume::{Comparison, Fact, PredicateResult, PropertyKind, Sign};
use crate::eval::control::{
    EvalError, EvalResult, apply_value, eval_predicate, eval_quoted, eval_stmt,
};
use crate::eval::env::{Env, Stmt};
use crate::eval::nset;
use crate::eval::value::{BoolOp, RelOp, Value, ordergreatp, orderlessp};
use crate::expr::Expr;

fn apply_integrate_flags(
    expr: &Expr,
    gamma_expand: bool,
    erf_rep: Option<&str>,
    radexpand_all: bool,
) -> Expr {
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    let strip_neg = |e: &Expr| -> Option<Expr> {
        match e {
            Expr::Neg(inner) => Some((**inner).clone()),
            Expr::Mul(a, b) if matches!(a.as_ref(), Expr::Const(r) if *r == crate::rational::Rat::from_int(-1)) => {
                Some((**b).clone())
            }
            Expr::Mul(a, b) if matches!(b.as_ref(), Expr::Const(r) if *r == crate::rational::Rat::from_int(-1)) => {
                Some((**a).clone())
            }
            _ => None,
        }
    };
    // Under `erf_representation: erfi` + `radexpand: all`, rewrite
    // `-(... * erf(lin / (2*sqrt(-a))) / (2*sqrt(-a)))` -> `(... * erfi(lin / (2*sqrt(a))) / (2*sqrt(a)))`
    // (since `sqrt(-a) = %i * sqrt(a)` cancels `%i` in `erf(u) = -%i * erfi(%i * u)`).
    if radexpand_all
        && erf_rep == Some("erfi")
        && let Expr::Neg(inner) = expr
        && let Expr::Div(numer, den) = inner.as_ref()
        && let Expr::Mul(two, sq_neg_a) = den.as_ref()
        && matches!(two.as_ref(), Expr::Const(r) if *r == crate::rational::Rat::from_int(2))
        && let Expr::Sqrt(neg_a) = sq_neg_a.as_ref()
    {
        let a_expr = match neg_a.as_ref() {
            Expr::Neg(a) => (**a).clone(),
            Expr::Mul(l, r) if matches!(l.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(-1)) => {
                (**r).clone()
            }
            Expr::Mul(l, r) if matches!(r.as_ref(), Expr::Const(c) if *c == crate::rational::Rat::from_int(-1)) => {
                (**l).clone()
            }
            other => Expr::neg(other.clone()),
        };
        let mut replaced = false;
        fn replace_erf_rad(e: &Expr, target_sq: &Expr, a_expr: &Expr, replaced: &mut bool) -> Expr {
            match e {
                Expr::Call(name, args) if name == "erf" && args.len() == 1 => {
                    if let Expr::Div(lin, d) = &args[0]
                        && let Expr::Mul(two, sq) = d.as_ref()
                        && matches!(two.as_ref(), Expr::Const(r) if *r == crate::rational::Rat::from_int(2))
                        && sq.as_ref() == target_sq
                    {
                        *replaced = true;
                        let new_arg = Expr::div(
                            (**lin).clone(),
                            Expr::mul(Expr::int(2), Expr::sqrt(a_expr.clone())),
                        );
                        return Expr::Call("erfi".to_string(), vec![new_arg]);
                    }
                    e.clone()
                }
                Expr::Mul(l, r) => Expr::mul(
                    replace_erf_rad(l, target_sq, a_expr, replaced),
                    replace_erf_rad(r, target_sq, a_expr, replaced),
                ),
                _ => e.clone(),
            }
        }
        let new_numer = replace_erf_rad(numer, sq_neg_a.as_ref(), &a_expr, &mut replaced);
        if replaced {
            return Expr::div(
                apply_integrate_flags(&new_numer, gamma_expand, erf_rep, radexpand_all),
                Expr::mul(Expr::int(2), Expr::sqrt(a_expr)),
            );
        }
    }
    let rewrite_gamma = |a: &Expr, z: &Expr| -> Option<Expr> {
        if gamma_expand {
            if a.is_zero()
                && let Some(u) = strip_neg(z)
            {
                return Some(Expr::neg(Expr::Call("expintegral_ei".to_string(), vec![u])));
            }
            if a.is_one() {
                return Some(Expr::exp(Expr::neg(z.clone())));
            }
            if matches!(a, Expr::Const(r) if *r == crate::rational::Rat::from_int(2)) {
                return Some(Expr::mul(
                    Expr::add(z.clone(), Expr::int(1)),
                    Expr::exp(Expr::neg(z.clone())),
                ));
            }
        }
        let half = num_rational::BigRational::new(1.into(), 2.into());
        if gamma_expand
            && matches!(a, Expr::Const(r) if *r == half)
            && erf_rep == Some("erfi")
            && let Some(u) = strip_neg(z)
        {
            let w = Expr::sqrt(u);
            #[cfg(feature = "complex")]
            let erfi_term = Expr::mul(Expr::i(), Expr::Call("erfi".to_string(), vec![w]));
            #[cfg(not(feature = "complex"))]
            let erfi_term = Expr::Call("erfi".to_string(), vec![w]);
            return Some(Expr::mul(
                Expr::sqrt(Expr::Pi),
                Expr::sub(Expr::int(1), erfi_term),
            ));
        }
        if gamma_expand && matches!(a, Expr::Const(r) if *r == half) {
            return Some(Expr::mul(
                Expr::sqrt(Expr::Pi),
                Expr::Call("erfc".to_string(), vec![Expr::sqrt(z.clone())]),
            ));
        }
        None
    };

    match expr {
        Expr::Add(a, b) => Expr::add(
            apply_integrate_flags(a, gamma_expand, erf_rep, radexpand_all),
            apply_integrate_flags(b, gamma_expand, erf_rep, radexpand_all),
        ),
        Expr::Sub(a, b) => Expr::sub(
            apply_integrate_flags(a, gamma_expand, erf_rep, radexpand_all),
            apply_integrate_flags(b, gamma_expand, erf_rep, radexpand_all),
        ),
        Expr::Mul(a, b) => Expr::mul(
            apply_integrate_flags(a, gamma_expand, erf_rep, radexpand_all),
            apply_integrate_flags(b, gamma_expand, erf_rep, radexpand_all),
        ),
        Expr::Div(a, b) => Expr::div(
            apply_integrate_flags(a, gamma_expand, erf_rep, radexpand_all),
            apply_integrate_flags(b, gamma_expand, erf_rep, radexpand_all),
        ),
        Expr::Pow(a, b) => Expr::pow(
            apply_integrate_flags(a, gamma_expand, erf_rep, radexpand_all),
            apply_integrate_flags(b, gamma_expand, erf_rep, radexpand_all),
        ),
        Expr::Neg(a) => Expr::neg(apply_integrate_flags(
            a,
            gamma_expand,
            erf_rep,
            radexpand_all,
        )),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(crate::specfn::SpecialFnKind::GammaIncomplete, args) if args.len() == 2 => {
            let a = apply_integrate_flags(&args[0], gamma_expand, erf_rep, radexpand_all);
            let z = apply_integrate_flags(&args[1], gamma_expand, erf_rep, radexpand_all);
            rewrite_gamma(&a, &z).unwrap_or_else(|| {
                Expr::SpecialFn(crate::specfn::SpecialFnKind::GammaIncomplete, vec![a, z])
            })
        }
        Expr::Call(name, args) if name == "gamma_incomplete" && args.len() == 2 => {
            let a = apply_integrate_flags(&args[0], gamma_expand, erf_rep, radexpand_all);
            let z = apply_integrate_flags(&args[1], gamma_expand, erf_rep, radexpand_all);
            rewrite_gamma(&a, &z).unwrap_or_else(|| Expr::Call(name.clone(), vec![a, z]))
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(crate::specfn::SpecialFnKind::Erf, args)
            if args.len() == 1 && erf_rep == Some("erfi") =>
        {
            let u = apply_integrate_flags(&args[0], gamma_expand, erf_rep, radexpand_all);
            #[cfg(feature = "complex")]
            {
                Expr::neg(Expr::mul(
                    Expr::i(),
                    Expr::Call("erfi".to_string(), vec![Expr::mul(Expr::i(), u)]),
                ))
            }
            #[cfg(not(feature = "complex"))]
            {
                Expr::SpecialFn(crate::specfn::SpecialFnKind::Erf, vec![u])
            }
        }
        Expr::Call(name, args) if name == "erf" && args.len() == 1 && erf_rep == Some("erfi") => {
            let u = apply_integrate_flags(&args[0], gamma_expand, erf_rep, radexpand_all);
            #[cfg(feature = "complex")]
            {
                Expr::neg(Expr::mul(
                    Expr::i(),
                    Expr::Call("erfi".to_string(), vec![Expr::mul(Expr::i(), u)]),
                ))
            }
            #[cfg(not(feature = "complex"))]
            {
                Expr::Call(name.clone(), vec![u])
            }
        }
        _ => expr.clone(),
    }
}

fn stmt_to_pattern_expr(env: &mut Env, stmt: &Stmt) -> Result<Expr, EvalError> {
    let val = eval_stmt(env, stmt)?;
    Ok(value_to_pattern_expr(&val).unwrap_or_else(|| Expr::var(&stmt.to_maxima_string())))
}

fn value_to_pattern_expr(v: &Value) -> Option<Expr> {
    if let Some(e) = v.as_expr() {
        return Some(e);
    }
    match v {
        Value::Str(s) => Some(Expr::Var(format!("\"{s}\""))),
        Value::Rel(op, l, r) => Some(Expr::Call(
            op.as_str().to_string(),
            vec![value_to_pattern_expr(l)?, value_to_pattern_expr(r)?],
        )),
        _ => None,
    }
}

/// Evaluate special forms whose arguments are NOT eagerly evaluated.
pub fn try_eval_special_form(
    env: &mut Env,
    name: &str,
    args: &[Stmt],
) -> Result<Option<Value>, EvalError> {
    match name {
        "with_default_2d_display" => {
            env.push_frame();
            env.bind_local("display2d", Value::Bool(true));
            let mut last = Value::Done;
            for a in args {
                match eval_stmt(env, a) {
                    Ok(v) => last = v,
                    Err(e) => {
                        env.pop_frame();
                        return Err(e);
                    }
                }
            }
            env.pop_frame();
            Ok(Some(last))
        }
        "with_stdout" => {
            if args.is_empty() {
                return Err(EvalError::Runtime(
                    "with_stdout expects at least 1 argument".into(),
                ));
            }
            let target = eval_stmt(env, &args[0])?;
            let prev = env.active_stdout_stream;
            if let Some(sid) = target.as_i64().map(|n| n as usize)
                && env.string_streams.contains_key(&sid)
            {
                env.active_stdout_stream = Some(sid);
            }
            let mut last = Value::Done;
            let mut err_out = None;
            for a in &args[1..] {
                match eval_stmt(env, a) {
                    Ok(v) => last = v,
                    Err(e) => {
                        err_out = Some(e);
                        break;
                    }
                }
            }
            env.active_stdout_stream = prev;
            if let Some(e) = err_out {
                return Err(e);
            }
            Ok(Some(last))
        }
        "errcatch" => {
            if args.len() != 1 {
                return Err(EvalError::Runtime("errcatch expects 1 argument".into()));
            }
            match eval_stmt(env, &args[0]) {
                Ok(v) => Ok(Some(Value::List(vec![v]))),
                Err(EvalError::Cancelled) => Err(EvalError::Cancelled),
                Err(e) => {
                    env.set_var(
                        "error",
                        Value::List(vec![Value::Str(match e {
                            EvalError::Runtime(msg) => msg,
                            other => other.to_string(),
                        })]),
                    );
                    Ok(Some(Value::List(vec![])))
                }
            }
        }
        "unwind_protect" => {
            if args.is_empty() {
                return Err(EvalError::Runtime(
                    "unwind_protect expects at least 1 argument".into(),
                ));
            }
            let body_res = eval_stmt(env, &args[0]);
            for cleanup in &args[1..] {
                let _ = eval_stmt(env, cleanup);
            }
            body_res.map(Some)
        }
        "define" => {
            if args.len() != 2 {
                return Err(EvalError::Runtime("define expects 2 arguments".into()));
            }
            let rhs_val = eval_stmt(env, &args[1])?;
            let rhs_stmt = if let Some(e) = rhs_val.as_expr() {
                super::control::expr_to_stmt(&e)
            } else {
                args[1].clone()
            };
            if let Stmt::Call(fname_stmt, fparams) = &args[0]
                && let Stmt::Var(fname) = fname_stmt.as_ref()
            {
                let params: Vec<String> = fparams
                    .iter()
                    .filter_map(|p| match p {
                        Stmt::Var(s) => Some(s.clone()),
                        _ => None,
                    })
                    .collect();
                let fn_def = super::env::FuncDef {
                    name: fname.clone(),
                    params,
                    body: rhs_stmt,
                };
                env.funcs.insert(fname.clone(), fn_def.clone());
                return Ok(Some(Value::Quoted(Box::new(Stmt::FuncDef(
                    fname.clone(),
                    fn_def.params,
                    Box::new(fn_def.body),
                )))));
            }
            Ok(Some(rhs_val))
        }
        "catch" => {
            let mut last = Value::Done;
            for a in args {
                match eval_stmt(env, a) {
                    Ok(v) => last = v,
                    Err(EvalError::Throw(thrown)) => return Ok(Some(thrown)),
                    Err(e) => return Err(e),
                }
            }
            Ok(Some(last))
        }
        "kill" => {
            for a in args {
                if let Stmt::Var(n) = a {
                    env.kill_name(n);
                }
            }
            Ok(Some(Value::Done))
        }
        "reset" => {
            if args.is_empty() {
                env.reset_flags();
                Ok(Some(Value::List(vec![])))
            } else {
                let mut reset_names = Vec::new();
                for a in args {
                    if let Stmt::Var(n) = a
                        && let Some(def) = Env::defmvar_default(n)
                    {
                        env.globals.remove(n);
                        env.set_var(n, def);
                        reset_names.push(Value::Symbol(n.clone()));
                    }
                }
                Ok(Some(Value::List(reset_names)))
            }
        }
        "local" => {
            for a in args {
                if let Stmt::Var(n) = a {
                    env.save_local_func(n);
                }
            }
            Ok(Some(Value::Done))
        }
        "ev" => {
            if args.is_empty() {
                return Err(EvalError::Runtime("ev expects at least 1 argument".into()));
            }
            Ok(Some(eval_ev(env, &args[0], &args[1..])?))
        }
        "makelist" => Ok(Some(eval_makelist(env, args)?)),
        "sum" => Ok(Some(eval_sum_or_product(env, args, true)?)),
        "product" => Ok(Some(eval_sum_or_product(env, args, false)?)),
        "push" => {
            if args.len() != 2 {
                return Err(EvalError::Runtime("push expects 2 arguments".into()));
            }
            let val = eval_stmt(env, &args[0])?;
            let Stmt::Var(list_name) = &args[1] else {
                return Err(EvalError::Runtime("push target must be a variable".into()));
            };
            let mut items = match env.get_var(list_name) {
                Some(Value::List(v)) => v,
                _ => return Err(EvalError::Runtime(format!("{list_name} is not a list"))),
            };
            items.insert(0, val);
            let out = Value::List(items);
            env.set_var(list_name, out.clone());
            Ok(Some(out))
        }
        "quote" => {
            if args.len() == 1 {
                Ok(Some(eval_quoted(env, &args[0])))
            } else {
                Err(EvalError::Runtime("quote expects 1 argument".into()))
            }
        }
        "assume" => Ok(Some(eval_assume(env, args)?)),
        "assuming" => {
            if args.len() < 2 {
                return Err(EvalError::Runtime(
                    "assuming expects at least 2 args".into(),
                ));
            }
            let saved = env.assumptions.clone();
            let _ = eval_assume(env, &args[..args.len() - 1]);
            let res = eval_stmt(env, &args[args.len() - 1]);
            env.assumptions = saved;
            Ok(Some(res?))
        }
        "forget" => Ok(Some(eval_forget(env, args)?)),
        "is" | "maybe" => {
            if args.len() != 1 {
                return Err(EvalError::Runtime(format!("{name} expects 1 argument")));
            }
            let val = eval_stmt(env, &args[0])?;
            match eval_predicate(env, &val) {
                Some(b) => Ok(Some(Value::Bool(b))),
                None => Ok(Some(Value::Symbol("unknown".to_string()))),
            }
        }
        "declare" => Ok(Some(eval_declare(env, args)?)),
        "matchdeclare" => {
            let mut i = 0;
            while i + 1 < args.len() {
                let pred = match &args[i + 1] {
                    Stmt::Call(pname, pargs)
                        if pargs.is_empty() && matches!(pname.as_ref(), Stmt::Var(_)) =>
                    {
                        if let Stmt::Var(pn) = pname.as_ref() {
                            crate::pattern::MatchPred::from_name(pn)
                        } else {
                            crate::pattern::MatchPred::from_name(&pname.to_maxima_string())
                        }
                    }
                    Stmt::Call(pname, pargs) if matches!(pname.as_ref(), Stmt::Var(pn) if pn == "freeof") =>
                    {
                        let vars = pargs.iter().map(Stmt::to_maxima_string).collect();
                        crate::pattern::MatchPred::FreeOf(vars)
                    }
                    other => crate::pattern::MatchPred::from_name(&other.to_maxima_string()),
                };
                match &args[i] {
                    Stmt::Var(v) => env.pattern.match_env.declare(v.clone(), pred),
                    Stmt::List(items) => {
                        for it in items {
                            if let Stmt::Var(v) = it {
                                env.pattern.match_env.declare(v.clone(), pred.clone());
                            }
                        }
                    }
                    _ => {}
                }
                i += 2;
            }
            Ok(Some(Value::Done))
        }
        "defmatch" => {
            if args.len() >= 2
                && let Stmt::Var(rname) = &args[0]
            {
                let pat = stmt_to_pattern_expr(env, &args[1])?;
                env.pattern.defmatch(rname.clone(), pat);
                return Ok(Some(Value::Symbol(rname.clone())));
            }
            Ok(Some(Value::Bool(false)))
        }
        "defrule" => {
            if args.len() == 3
                && let Stmt::Var(rname) = &args[0]
            {
                let pat = stmt_to_pattern_expr(env, &args[1])?;
                let rep = stmt_to_pattern_expr(env, &args[2])?;
                env.pattern.defrule(rname.clone(), pat, rep);
                env.rule_rhs_stmts.insert(rname.clone(), args[2].clone());
                return Ok(Some(Value::Symbol(rname.clone())));
            }
            Ok(Some(Value::Bool(false)))
        }
        "tellsimp" | "tellsimpafter" => {
            if args.len() == 2 {
                let pat = stmt_to_pattern_expr(env, &args[0])?;
                let rep = stmt_to_pattern_expr(env, &args[1])?;
                let rname = format!("{}rule{}", name, env.pattern.rules.len() + 1);
                if name == "tellsimp" {
                    env.pattern.tellsimp(rname.clone(), pat, rep);
                } else {
                    env.pattern.tellsimpafter(rname.clone(), pat, rep);
                }
                return Ok(Some(Value::List(vec![Value::Symbol(rname)])));
            }
            Ok(Some(Value::List(vec![])))
        }
        "genmatrix" => Ok(Some(eval_genmatrix(env, args)?)),
        "create_list" => Ok(Some(eval_create_list(env, args)?)),
        "remvalue" => {
            let mut removed = Vec::new();
            for a in args {
                if let Stmt::Var(n) = a {
                    if env.globals.remove(n).is_some() {
                        removed.push(Value::Symbol(n.clone()));
                    }
                } else if let Ok(v) = eval_stmt(env, a)
                    && let Some(n) = v.as_symbol_name()
                    && env.globals.remove(n).is_some()
                {
                    removed.push(Value::Symbol(n.to_string()));
                }
            }
            Ok(Some(Value::List(removed)))
        }
        _ => Ok(None),
    }
}

/// Evaluate `ev(expr, mod1, mod2, ...)` and comma-modifier syntax `expr, k: v, flag`.
pub fn eval_ev(env: &mut Env, expr_stmt: &Stmt, mods: &[Stmt]) -> EvalResult {
    env.push_frame();
    let prev_alg = env.algebraic;
    let prev_logexpand = env.logexpand;
    let mut do_numer = false;
    let mut do_float = false;
    let mut do_bfloat = false;
    let mut do_expand = false;
    let mut do_ratsimp = false;
    let mut do_factor = false;
    let mut do_noeval = false;
    let mut do_eval = false;
    let mut do_nouns = false;
    let mut do_pred = false;
    let mut do_diff = false;
    let mut do_rectform = false;
    let mut do_exponentialize = false;
    let mut do_demoivre = false;
    let mut do_trigreduce = false;
    let mut eq_substs: Vec<(Value, Value)> = Vec::new();

    let mut var_substs: Vec<(String, Value)> = Vec::new();
    for m in mods {
        match m {
            Stmt::Assign(lhs, rhs) => {
                if let Stmt::Var(k) = lhs.as_ref() {
                    let v = match eval_stmt(env, rhs) {
                        Ok(v) => v,
                        Err(e) => {
                            env.algebraic = prev_alg;
                            env.pop_frame();
                            return Err(e);
                        }
                    };
                    var_substs.push((k.clone(), v.clone()));
                    if k == "logexpand"
                        && let Some(mode) = match &v {
                            Value::Bool(true) => Some(crate::simp::LogExpandMode::True),
                            Value::Bool(false) => Some(crate::simp::LogExpandMode::False),
                            Value::Symbol(s) if s == "all" => Some(crate::simp::LogExpandMode::All),
                            Value::Symbol(s) if s == "super" => {
                                Some(crate::simp::LogExpandMode::Super)
                            }
                            _ => None,
                        }
                    {
                        env.logexpand = mode;
                    }
                    env.bind_local(k, v);
                }
            }
            Stmt::Rel(RelOp::Eq, lhs, rhs) => {
                if let Stmt::Var(k) = lhs.as_ref() {
                    let v = match eval_stmt(env, rhs) {
                        Ok(v) => v,
                        Err(e) => {
                            env.algebraic = prev_alg;
                            env.pop_frame();
                            return Err(e);
                        }
                    };
                    var_substs.push((k.clone(), v.clone()));
                    if k == "logexpand"
                        && let Some(mode) = match &v {
                            Value::Bool(true) => Some(crate::simp::LogExpandMode::True),
                            Value::Bool(false) => Some(crate::simp::LogExpandMode::False),
                            Value::Symbol(s) if s == "all" => Some(crate::simp::LogExpandMode::All),
                            Value::Symbol(s) if s == "super" => {
                                Some(crate::simp::LogExpandMode::Super)
                            }
                            _ => None,
                        }
                    {
                        env.logexpand = mode;
                    }
                    env.bind_local(k, v);
                } else {
                    let lv = match eval_stmt(env, lhs) {
                        Ok(v) => v,
                        Err(e) => {
                            env.algebraic = prev_alg;
                            env.pop_frame();
                            return Err(e);
                        }
                    };
                    let rv = match eval_stmt(env, rhs) {
                        Ok(v) => v,
                        Err(e) => {
                            env.algebraic = prev_alg;
                            env.pop_frame();
                            return Err(e);
                        }
                    };
                    eq_substs.push((lv, rv));
                }
            }
            Stmt::Var(flag) => match flag.as_str() {
                "numer" => {
                    do_numer = true;
                    env.bind_local("numer", Value::Bool(true));
                }
                "float" => do_float = true,
                "bfloat" => do_bfloat = true,
                "expand" | "ratexpand" => do_expand = true,
                "ratsimp" => do_ratsimp = true,
                "factor" => do_factor = true,
                "noeval" => do_noeval = true,
                "eval" => do_eval = true,
                "nouns" => do_nouns = true,
                "pred" => do_pred = true,
                "diff" => do_diff = true,
                "rectform" => do_rectform = true,
                "lognegint" => env.bind_local("lognegint", Value::Bool(true)),
                "algebraic" => env.algebraic = true,
                "exponentialize" => do_exponentialize = true,
                "demoivre" => do_demoivre = true,
                "trigreduce" => do_trigreduce = true,
                other => {
                    // Variable whose value is an equation `x = v` or list of equations `[x = v, ...]`.
                    if let Some(bound) = env.get_var(other) {
                        fn bind_eq_or_list(
                            env: &mut Env,
                            eq_substs: &mut Vec<(Value, Value)>,
                            v: Value,
                        ) {
                            match v {
                                Value::Rel(RelOp::Eq, l, r) | Value::Eq(l, r) => {
                                    if let Some(k) = l.as_symbol_name() {
                                        env.bind_local(k, *r);
                                    } else {
                                        eq_substs.push((*l, *r));
                                    }
                                }
                                Value::List(items) => {
                                    for it in items {
                                        bind_eq_or_list(env, eq_substs, it);
                                    }
                                }
                                _ => {}
                            }
                        }
                        bind_eq_or_list(env, &mut eq_substs, bound);
                    }
                }
            },
            other_mod => {
                // Handle modifiers like `%[1]`, `sol[2]`, etc. evaluating to an equation or list of equations.
                if let Ok(mv) = eval_stmt(env, other_mod) {
                    fn bind_eq_or_list(
                        env: &mut Env,
                        eq_substs: &mut Vec<(Value, Value)>,
                        v: Value,
                    ) {
                        match v {
                            Value::Rel(RelOp::Eq, l, r) | Value::Eq(l, r) => {
                                if let Some(k) = l.as_symbol_name() {
                                    env.bind_local(k, *r);
                                } else {
                                    eq_substs.push((*l, *r));
                                }
                            }
                            Value::List(items) => {
                                for it in items {
                                    bind_eq_or_list(env, eq_substs, it);
                                }
                            }
                            _ => {}
                        }
                    }
                    bind_eq_or_list(env, &mut eq_substs, mv);
                }
            }
        }
    }

    let mut val = if do_noeval {
        eval_quoted(env, expr_stmt)
    } else {
        match eval_stmt(env, expr_stmt) {
            Ok(v) => v,
            Err(e) => {
                env.algebraic = prev_alg;
                env.pop_frame();
                return Err(e);
            }
        }
    };
    if do_pred && let Some(b) = eval_predicate(env, &val) {
        val = Value::Bool(b);
    }
    if do_eval || do_nouns {
        if let Value::Quoted(inner) = val {
            match eval_stmt(env, &inner) {
                Ok(v) => val = v,
                Err(e) => {
                    env.algebraic = prev_alg;
                    env.pop_frame();
                    return Err(e);
                }
            }
        }
    } else if let Stmt::Var(_) = expr_stmt {
        match val {
            Value::Expr(ref e)
                if !matches!(
                    e,
                    Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E | Expr::I
                ) =>
            {
                let re_expr = env.resolve_expr(e);
                if let Some(f) = re_expr.eval(&std::collections::HashMap::new())
                    && f.is_finite()
                    && let Some(r) = crate::parser::parse_exact_rational(&format!("{f}"))
                {
                    val = Value::Expr(Expr::Const(r));
                } else {
                    val = Value::Expr(re_expr);
                }
            }
            Value::Rel(op, l, r) => {
                let res_side = |s: Box<Value>| -> Box<Value> {
                    if let Some(e) = s.as_expr() {
                        Box::new(Value::Expr(env.resolve_expr(&e)))
                    } else {
                        s
                    }
                };
                val = Value::Rel(op, res_side(l), res_side(r));
            }
            _ => {}
        }
    }
    for (lv, rv) in eq_substs {
        val = subst_value(&rv, &lv, &val);
    }
    if matches!(
        &val,
        Value::Call(n, _)
            if matches!(
                n.as_str(),
                "quad_qag"
                    | "quad_qags"
                    | "quad_qagi"
                    | "quad_qawc"
                    | "quad_qawo"
                    | "quad_qawf"
                    | "quad_qaws"
                    | "find_root"
                    | "bf_find_root"
            )
    ) {
        for (k, v) in &var_substs {
            val = subst_value(v, &Value::Symbol(k.clone()), &val);
        }
        if let Value::Call(n, cargs) = val {
            match call_builtin(env, &n, cargs) {
                Ok(v) => val = v,
                Err(e) => {
                    env.algebraic = prev_alg;
                    env.pop_frame();
                    return Err(e);
                }
            }
        }
    }
    let active_alg = env.algebraic;
    env.algebraic = prev_alg;
    env.logexpand = prev_logexpand;
    env.pop_frame();

    fn map_rel_or_expr(v: Value, mut f: impl FnMut(&Expr) -> Expr) -> Value {
        match v {
            Value::Rel(op, l, r) => {
                let nl = match *l {
                    Value::Expr(e) => Value::Expr(f(&e)),
                    other => other,
                };
                let nr = match *r {
                    Value::Expr(e) => Value::Expr(f(&e)),
                    other => other,
                };
                Value::Rel(op, Box::new(nl), Box::new(nr))
            }
            other => {
                if let Some(e) = other.as_expr() {
                    Value::Expr(f(&e))
                } else {
                    other
                }
            }
        }
    }
    if do_diff {
        val = map_rel_or_expr(val, |e| {
            let d = eval_expr_derivatives(env, e);
            crate::simp::simp_with_ctx(&d, &env.simp_ctx())
        });
    }
    if do_exponentialize {
        val = map_rel_or_expr(val, crate::maxima_ops::exponentialize);
    }
    if do_demoivre {
        val = map_rel_or_expr(val, crate::maxima_ops::demoivre);
    }
    if do_trigreduce {
        val = map_rel_or_expr(val, crate::maxima_ops::trigreduce);
    }
    if do_expand {
        val = map_rel_or_expr(val, crate::poly::expand);
    }
    if do_ratsimp {
        val = map_rel_or_expr(val, |e| {
            if active_alg || !env.tellrat.is_empty() {
                crate::poly::algebraic_ratsimp(e, &env.tellrat, active_alg)
            } else {
                crate::poly::ratsimp(e).unwrap_or_else(|_| e.clone())
            }
        });
    }
    if do_factor {
        val = map_rel_or_expr(val, crate::poly::factor);
    }
    #[cfg(feature = "complex")]
    if do_rectform {
        val = map_rel_or_expr(val, crate::complex::rectform_expr);
    }
    if do_bfloat
        && let Some(e) = val.as_expr()
        && let Some(f) = env.resolve_expr(&e).eval(&std::collections::HashMap::new())
        && f.is_finite()
        && let Some(r) = crate::parser::parse_exact_rational(&format!("{f}"))
    {
        val = Value::Expr(Expr::Const(r));
    }
    if (do_numer || do_float)
        && let Some(e) = val.as_expr()
    {
        let resolved = env.resolve_expr(&e);
        if let Some(f) = resolved.eval(&std::collections::HashMap::new())
            && f.is_finite()
            && let Some(r) = crate::parser::parse_exact_rational(&format!("{f}"))
        {
            val = Value::Expr(Expr::Const(r));
        }
    }
    Ok(val)
}

fn eval_expr_derivatives(env: &Env, expr: &Expr) -> Expr {
    match expr {
        Expr::Derivative(body, var) => {
            if let Expr::Var(v) = var.as_ref() {
                let b = eval_expr_derivatives(env, body);
                return crate::simp::simp_with_ctx(
                    &crate::diff::differentiate(&b, v),
                    &env.simp_ctx(),
                );
            }
            expr.clone()
        }
        Expr::Call(name, args) if name == "diff" && args.len() >= 2 => {
            let mut cur = eval_expr_derivatives(env, &args[0]);
            let mut idx = 1usize;
            while idx < args.len() {
                let Expr::Var(var) = &args[idx] else {
                    return expr.clone();
                };
                let order = if idx + 1 < args.len()
                    && let Expr::Const(r) = &args[idx + 1]
                    && num_traits::One::is_one(r.denom())
                {
                    let n = num_traits::ToPrimitive::to_i64(r.numer()).unwrap_or(1);
                    idx += 2;
                    n
                } else {
                    idx += 1;
                    1
                };
                for _ in 0..order {
                    cur = crate::simp::simp_with_ctx(
                        &crate::diff::differentiate(&cur, var),
                        &env.simp_ctx(),
                    );
                }
            }
            cur
        }
        Expr::Neg(a) => Expr::neg(eval_expr_derivatives(env, a)),
        Expr::Add(a, b) => Expr::add(eval_expr_derivatives(env, a), eval_expr_derivatives(env, b)),
        Expr::Sub(a, b) => Expr::sub(eval_expr_derivatives(env, a), eval_expr_derivatives(env, b)),
        Expr::Mul(a, b) => Expr::mul(eval_expr_derivatives(env, a), eval_expr_derivatives(env, b)),
        Expr::Div(a, b) => Expr::div(eval_expr_derivatives(env, a), eval_expr_derivatives(env, b)),
        Expr::Pow(a, b) => Expr::pow(eval_expr_derivatives(env, a), eval_expr_derivatives(env, b)),
        other => other.clone(),
    }
}

/// Option variables that share a name with a built-in function (Lisp-2).
/// Assigning `gcd : spmod` must never shadow `gcd(a, b)` in call position.
pub fn is_option_named_builtin(name: &str) -> bool {
    matches!(
        name,
        "gcd"
            | "ratvars"
            | "algebraic"
            | "factor"
            | "expand"
            | "ratexpand"
            | "ratsimp"
            | "fullratsimp"
            | "float"
            | "bfloat"
            | "numer"
            | "diff"
            | "integrate"
            | "limit"
            | "tlimit"
            | "gruntz"
            | "sum"
            | "product"
            | "simpsum"
            | "simpproduct"
            | "solve"
            | "taylor"
            | "taylor_logexpand"
            | "trigsimp"
            | "trigexpand"
            | "trigreduce"
            | "radcan"
            | "exponentialize"
            | "demoivre"
            | "logexpand"
            | "radexpand"
            | "domain"
            | "abs"
            | "sign"
            | "csign"
            | "realpart"
            | "imagpart"
            | "conjugate"
            | "log"
            | "ln"
            | "sqrt"
    )
}

fn eval_makelist(env: &mut Env, args: &[Stmt]) -> EvalResult {
    match args {
        [] => Ok(Value::List(vec![])),
        [expr, var_stmt, lo_stmt, hi_stmt] => {
            let Stmt::Var(var) = var_stmt else {
                return Err(EvalError::Runtime(
                    "makelist variable must be a symbol".into(),
                ));
            };
            let lo = eval_stmt(env, lo_stmt)?.as_i64().ok_or_else(|| {
                EvalError::Runtime("makelist lower bound must be an integer".into())
            })?;
            let hi = eval_stmt(env, hi_stmt)?.as_i64().ok_or_else(|| {
                EvalError::Runtime("makelist upper bound must be an integer".into())
            })?;
            let mut out = Vec::new();
            env.push_frame();
            for i in lo..=hi {
                if crate::cancel::is_cancelled() {
                    env.pop_frame();
                    return Err(EvalError::Cancelled);
                }
                env.bind_local(var, Value::int(i));
                out.push(eval_stmt(env, expr)?);
            }
            env.pop_frame();
            Ok(Value::List(out))
        }
        [expr, var_stmt, lo_stmt, hi_stmt, step_stmt] => {
            let Stmt::Var(var) = var_stmt else {
                return Err(EvalError::Runtime(
                    "makelist variable must be a symbol".into(),
                ));
            };
            let lo = eval_stmt(env, lo_stmt)?.as_i64().ok_or_else(|| {
                EvalError::Runtime("makelist lower bound must be an integer".into())
            })?;
            let hi = eval_stmt(env, hi_stmt)?.as_i64().ok_or_else(|| {
                EvalError::Runtime("makelist upper bound must be an integer".into())
            })?;
            let step = eval_stmt(env, step_stmt)?.as_i64().unwrap_or(1);
            if step == 0 {
                return Err(EvalError::Runtime("makelist step cannot be 0".into()));
            }
            let mut out = Vec::new();
            env.push_frame();
            let mut i = lo;
            while (step > 0 && i <= hi) || (step < 0 && i >= hi) {
                if crate::cancel::is_cancelled() {
                    env.pop_frame();
                    return Err(EvalError::Cancelled);
                }
                env.bind_local(var, Value::int(i));
                out.push(eval_stmt(env, expr)?);
                i += step;
            }
            env.pop_frame();
            Ok(Value::List(out))
        }
        [expr, var_stmt, list_stmt] => {
            let Stmt::Var(var) = var_stmt else {
                return Err(EvalError::Runtime(
                    "makelist variable must be a symbol".into(),
                ));
            };
            let coll = eval_stmt(env, list_stmt)?;
            let items = match coll {
                Value::List(v) => v,
                Value::Set(s) => s.into_iter().collect(),
                _ => {
                    return Err(EvalError::Runtime(
                        "makelist collection must be a list or set".into(),
                    ));
                }
            };
            let mut out = Vec::with_capacity(items.len());
            env.push_frame();
            for it in items {
                if crate::cancel::is_cancelled() {
                    env.pop_frame();
                    return Err(EvalError::Cancelled);
                }
                env.bind_local(var, it);
                out.push(eval_stmt(env, expr)?);
            }
            env.pop_frame();
            Ok(Value::List(out))
        }
        [expr, n_stmt] => {
            let n = eval_stmt(env, n_stmt)?.as_i64().unwrap_or(0);
            let mut out = Vec::with_capacity(n.max(0) as usize);
            for _ in 0..n {
                if crate::cancel::is_cancelled() {
                    return Err(EvalError::Cancelled);
                }
                out.push(eval_stmt(env, expr)?);
            }
            Ok(Value::List(out))
        }
        _ => Err(EvalError::Runtime("invalid makelist arguments".into())),
    }
}

fn eval_create_list(env: &mut Env, args: &[Stmt]) -> EvalResult {
    if args.len() < 4 {
        return Err(EvalError::Runtime(
            "create_list expects at least 4 args".into(),
        ));
    }
    let expr = &args[0];
    let mut specs = Vec::new();
    let mut idx = 1;
    while idx < args.len() {
        let Stmt::Var(v) = &args[idx] else {
            return Err(EvalError::Runtime("create_list var must be symbol".into()));
        };
        if idx + 1 >= args.len() {
            return Err(EvalError::Runtime("create_list incomplete spec".into()));
        }
        let next = eval_stmt(env, &args[idx + 1])?;
        match next {
            Value::List(items) => {
                specs.push((v.clone(), items));
                idx += 2;
            }
            lo_val => {
                if idx + 2 >= args.len() {
                    return Err(EvalError::Runtime("create_list missing upper bound".into()));
                }
                let hi_val = eval_stmt(env, &args[idx + 2])?;
                let (Some(lo), Some(hi)) = (lo_val.as_i64(), hi_val.as_i64()) else {
                    return Err(EvalError::Runtime(
                        "create_list bounds must be integers".into(),
                    ));
                };
                specs.push((v.clone(), (lo..=hi).map(Value::int).collect()));
                idx += 3;
            }
        }
    }
    let mut out = Vec::new();
    env.push_frame();
    create_list_rec(env, expr, &specs, 0, &mut out)?;
    env.pop_frame();
    Ok(Value::List(out))
}

fn create_list_rec(
    env: &mut Env,
    expr: &Stmt,
    specs: &[(String, Vec<Value>)],
    idx: usize,
    out: &mut Vec<Value>,
) -> Result<(), EvalError> {
    if crate::cancel::is_cancelled() {
        return Err(EvalError::Cancelled);
    }
    if idx >= specs.len() {
        out.push(eval_stmt(env, expr)?);
        return Ok(());
    }
    let (var, items) = &specs[idx];
    for item in items {
        env.bind_local(var, item.clone());
        create_list_rec(env, expr, specs, idx + 1, out)?;
    }
    Ok(())
}

fn eval_sum_or_product(env: &mut Env, args: &[Stmt], is_sum: bool) -> EvalResult {
    let [body, var_stmt, lo_stmt, hi_stmt] = args else {
        return Err(EvalError::Runtime(format!(
            "{} expects 4 arguments",
            if is_sum { "sum" } else { "product" }
        )));
    };
    let Stmt::Var(var) = var_stmt else {
        return Err(EvalError::Runtime("index variable must be a symbol".into()));
    };
    let lo_v = eval_stmt(env, lo_stmt)?;
    let hi_v = eval_stmt(env, hi_stmt)?;
    if let (Some(lo), Some(hi)) = (lo_v.as_i64(), hi_v.as_i64()) {
        if hi < lo {
            return Ok(Value::int(if is_sum { 0 } else { 1 }));
        }
        if (hi - lo) <= 5000 {
            let mut acc = Value::int(if is_sum { 0 } else { 1 });
            env.push_frame();
            for i in lo..=hi {
                if crate::cancel::is_cancelled() {
                    env.pop_frame();
                    return Err(EvalError::Cancelled);
                }
                env.bind_local(var, Value::int(i));
                let term = eval_stmt(env, body)?;
                let op = if is_sum {
                    crate::eval::env::BinOp::Add
                } else {
                    crate::eval::env::BinOp::Mul
                };
                acc = crate::eval::control::eval_binary(env, op, acc, term)?;
            }
            env.pop_frame();
            return Ok(acc);
        }
    }
    // Check empty infinite ranges first (always 0 for sum, 1 for product)
    if let (Some(lo_e), Some(hi_e)) = (lo_v.as_expr(), hi_v.as_expr()) {
        let is_inf_lo = matches!(&lo_e, Expr::Var(s) if s == "inf");
        let is_minf_hi = matches!(&hi_e, Expr::Var(s) if s == "minf")
            || matches!(&hi_e, Expr::Neg(a) if matches!(a.as_ref(), Expr::Var(s) if s == "inf"));
        if is_inf_lo && is_minf_hi {
            return Ok(Value::int(if is_sum { 0 } else { 1 }));
        }
        if is_minf_hi && !matches!(&lo_e, Expr::Var(s) if s == "minf") {
            return Ok(Value::int(if is_sum { 0 } else { 1 }));
        }
        let diff = crate::simp::simp(&Expr::sub(hi_e, lo_e));
        if let Expr::Const(r) = &diff
            && num_traits::One::is_one(r.denom())
            && num_traits::ToPrimitive::to_i64(r.numer()).is_some_and(|d| d < 0)
        {
            return Ok(Value::int(if is_sum { 0 } else { 1 }));
        }
    }
    // Evaluate body without binding index variable to a concrete number
    env.push_frame();
    let body_v = eval_stmt(env, body);
    env.pop_frame();
    let body_v = body_v?;
    let flag_on = if is_sum {
        matches!(env.get_var("simpsum"), Some(Value::Bool(true)))
    } else {
        matches!(env.get_var("simpproduct"), Some(Value::Bool(true)))
    };
    // Distribute over lists: `sum([1, k], k, 1, n)` -> `[sum(1, ...), sum(k, ...)]`
    if let Value::List(items) = &body_v {
        let mut out = Vec::with_capacity(items.len());
        for it in items {
            if let (Some(be), Some(le), Some(he)) = (it.as_expr(), lo_v.as_expr(), hi_v.as_expr())
                && flag_on
            {
                let res = if is_sum {
                    crate::sum::simpsum::simpsum_with_assumptions(
                        &be,
                        var,
                        &le,
                        &he,
                        Some(&env.assumptions),
                    )
                } else {
                    crate::sum::simpproduct(&be, var, &le, &he)
                };
                if let Some(r) = res {
                    out.push(Value::Expr(r));
                    continue;
                }
            }
            out.push(Value::Call(
                if is_sum { "sum" } else { "product" }.to_string(),
                vec![
                    it.clone(),
                    Value::Symbol(var.clone()),
                    lo_v.clone(),
                    hi_v.clone(),
                ],
            ));
        }
        return Ok(Value::List(out));
    }
    if let (Some(be), Some(le), Some(he)) = (body_v.as_expr(), lo_v.as_expr(), hi_v.as_expr()) {
        let be_r = env.resolve_expr(&be);
        let le_r = env.resolve_expr(&le);
        let he_r = env.resolve_expr(&he);
        // Always simplify constant 0/1 summand/multiplicand or constant free of var
        if is_sum && be_r.is_zero() {
            return Ok(Value::int(0));
        }
        if !is_sum && be_r.is_one() {
            return Ok(Value::int(1));
        }
        if !be_r.variables().iter().any(|v| v == var) {
            let res = if is_sum {
                crate::sum::simpsum::simpsum_with_assumptions(
                    &be_r,
                    var,
                    &le_r,
                    &he_r,
                    Some(&env.assumptions),
                )
            } else {
                crate::sum::simpproduct(&be_r, var, &le_r, &he_r)
            };
            if let Some(r) = res {
                return Ok(Value::Expr(r));
            }
        }
        if flag_on {
            let res = if is_sum {
                crate::sum::simpsum::simpsum_with_assumptions(
                    &be_r,
                    var,
                    &le_r,
                    &he_r,
                    Some(&env.assumptions),
                )
            } else {
                crate::sum::simpproduct(&be_r, var, &le_r, &he_r)
            };
            if let Some(r) = res {
                return Ok(Value::Expr(r));
            }
        }
        // `sin(%pi*k)` -> 0, `cos(2*%pi*k)` -> 1
        if is_sum
            && let Expr::Sin(a) = &be_r
            && crate::simp::simp(&Expr::div((**a).clone(), Expr::pi())) == Expr::var(var)
        {
            return Ok(Value::int(0));
        }
        if !is_sum
            && let Expr::Cos(a) = &be_r
            && crate::simp::simp(&Expr::div(
                (**a).clone(),
                Expr::mul(Expr::int(2), Expr::pi()),
            )) == Expr::var(var)
        {
            return Ok(Value::int(1));
        }
    }
    Ok(Value::Call(
        if is_sum { "sum" } else { "product" }.to_string(),
        vec![body_v, Value::Symbol(var.clone()), lo_v, hi_v],
    ))
}

fn eval_genmatrix(env: &mut Env, args: &[Stmt]) -> EvalResult {
    if args.len() < 3 {
        return Err(EvalError::Runtime(
            "genmatrix expects at least 3 args".into(),
        ));
    }
    let f = eval_stmt(env, &args[0])?;
    let rows = eval_stmt(env, &args[1])?
        .as_i64()
        .ok_or_else(|| EvalError::Runtime("genmatrix rows must be integer".into()))?;
    let cols = eval_stmt(env, &args[2])?
        .as_i64()
        .ok_or_else(|| EvalError::Runtime("genmatrix cols must be integer".into()))?;
    let (r0, c0) = if args.len() >= 5 {
        (
            eval_stmt(env, &args[3])?.as_i64().unwrap_or(1),
            eval_stmt(env, &args[4])?.as_i64().unwrap_or(1),
        )
    } else if args.len() == 4 {
        let start = eval_stmt(env, &args[3])?.as_i64().unwrap_or(1);
        (start, start)
    } else {
        (1, 1)
    };
    let mut mat = Vec::new();
    for i in r0..=rows {
        let mut row = Vec::new();
        for j in c0..=cols {
            if crate::cancel::is_cancelled() {
                return Err(EvalError::Cancelled);
            }
            let val = if let Some(fname) = f.as_symbol_name()
                && !env.funcs.contains_key(fname)
                && (env.arrays.keys().any(|(n, _)| n == fname)
                    || env.array_funcs.contains_key(fname))
            {
                eval_stmt(
                    env,
                    &Stmt::Subscript(
                        Box::new(Stmt::Var(fname.to_string())),
                        vec![Stmt::Number(Expr::int(i)), Stmt::Number(Expr::int(j))],
                    ),
                )?
            } else {
                apply_value(env, &f, &[Value::int(i), Value::int(j)])?
            };
            row.push(val);
        }
        mat.push(row);
    }
    Ok(Value::Matrix(mat))
}

fn assume_one_value(env: &mut Env, val: Value, accepted: &mut Vec<Value>) {
    match val {
        Value::BoolExpr(BoolOp::And, items) => {
            for it in items {
                assume_one_value(env, it, accepted);
            }
        }
        Value::Rel(op, l, r) => {
            if let (Some(le), Some(re)) = (l.as_expr(), r.as_expr()) {
                let cmp = match op {
                    RelOp::Lt => Comparison::LessThan,
                    RelOp::Le => Comparison::LessThanOrEqual,
                    RelOp::Gt => Comparison::GreaterThan,
                    RelOp::Ge => Comparison::GreaterThanOrEqual,
                    RelOp::Eq | RelOp::Equal => Comparison::Equal,
                    RelOp::Ne | RelOp::NotEq => Comparison::NotEqual,
                };
                let fact = Fact::Rel(le, cmp, re);
                if env.context_store.assume_fact(fact).is_ok() {
                    env.sync_assumptions();
                    accepted.push(Value::Rel(op, l, r));
                } else {
                    accepted.push(Value::Symbol("inconsistent".to_string()));
                }
            }
        }
        Value::Call(name, args) if (name == "equal" || name == "notequal") && args.len() == 2 => {
            let op = if name == "equal" {
                RelOp::Equal
            } else {
                RelOp::NotEq
            };
            assume_one_value(
                env,
                Value::Rel(op, Box::new(args[0].clone()), Box::new(args[1].clone())),
                accepted,
            );
        }
        _ => {}
    }
}

fn eval_assume(env: &mut Env, args: &[Stmt]) -> EvalResult {
    let mut accepted = Vec::new();
    for a in args {
        if let Stmt::BoolOp(BoolOp::And, sub_stmts) = a {
            for sub in sub_stmts {
                let val = eval_stmt(env, sub)?;
                assume_one_value(env, val, &mut accepted);
            }
        } else {
            let val = eval_stmt(env, a)?;
            assume_one_value(env, val, &mut accepted);
        }
    }
    Ok(Value::List(accepted))
}

fn forget_one_value(env: &mut Env, val: Value, removed: &mut Vec<Value>) {
    match val {
        Value::List(items) => {
            for it in items {
                forget_one_value(env, it, removed);
            }
        }
        Value::Rel(op, l, r) => {
            if let (Some(le), Some(re)) = (l.as_expr(), r.as_expr()) {
                let cmp = match op {
                    RelOp::Lt => Comparison::LessThan,
                    RelOp::Le => Comparison::LessThanOrEqual,
                    RelOp::Gt => Comparison::GreaterThan,
                    RelOp::Ge => Comparison::GreaterThanOrEqual,
                    RelOp::Eq | RelOp::Equal => Comparison::Equal,
                    RelOp::Ne | RelOp::NotEq => Comparison::NotEqual,
                };
                let fact = Fact::Rel(le, cmp, re);
                env.context_store.forget_fact(&fact);
                env.sync_assumptions();
                removed.push(Value::Rel(op, l, r));
            }
        }
        Value::Call(name, args) if name == "kind" && args.len() == 2 => {
            if let (Some(var_name), Some(prop_name)) =
                (args[0].as_symbol_name(), args[1].as_symbol_name())
                && let Some(prop) = PropertyKind::from_name(prop_name)
                && let Some(cur) = env.context_store.current_assumptions()
            {
                let next = cur.remove_prop(&Expr::var(var_name), prop);
                env.context_store.set_current_assumptions(next);
                env.sync_assumptions();
                removed.push(Value::Call(name, args));
            }
        }
        Value::Call(name, args) if (name == "equal" || name == "notequal") && args.len() == 2 => {
            let op = if name == "equal" {
                RelOp::Equal
            } else {
                RelOp::NotEq
            };
            forget_one_value(
                env,
                Value::Rel(op, Box::new(args[0].clone()), Box::new(args[1].clone())),
                removed,
            );
        }
        _ => {}
    }
}

fn eval_forget(env: &mut Env, args: &[Stmt]) -> EvalResult {
    let mut removed = Vec::new();
    for a in args {
        let val = eval_stmt(env, a)?;
        forget_one_value(env, val, &mut removed);
    }
    Ok(Value::List(removed))
}

fn eval_declare(env: &mut Env, args: &[Stmt]) -> EvalResult {
    if args.len() < 2 {
        return Ok(Value::Done);
    }
    let mut i = 0;
    while i + 1 < args.len() {
        let vars = match eval_stmt(env, &args[i])? {
            Value::List(vs) => vs,
            v => vec![v],
        };
        let props = match &args[i + 1] {
            Stmt::List(ps) => ps
                .iter()
                .filter_map(|s| match s {
                    Stmt::Var(p) => Some(p.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            Stmt::Var(s) => vec![s.as_str()],
            _ => Vec::new(),
        };
        for prop_name in props {
            if let Some(p) = PropertyKind::from_name(prop_name) {
                for v in &vars {
                    if let Some(name) = v.as_symbol_name()
                        && env
                            .context_store
                            .assume_fact(Fact::Prop(Expr::var(name), p))
                            .is_ok()
                    {
                        env.sync_assumptions();
                    }
                }
            }
        }
        i += 2;
    }
    Ok(Value::Done)
}

/// Dispatch all standard built-in functions (lists, maps, predicates, introspection, CAS).
pub fn call_builtin(env: &mut Env, name: &str, args: Vec<Value>) -> EvalResult {
    // 1. Check `nset` functions first
    if let Some(res) = nset::try_call_nset(env, name, &args) {
        return res;
    }

    // 2. Check `numth` / `ifactor` / `gf` functions
    #[cfg(feature = "numth")]
    if let Some(res) = try_call_numth(env, name, &args) {
        return res;
    }

    match name {
        // ── Identity / printing ──
        "identity" => args
            .into_iter()
            .next()
            .ok_or_else(|| EvalError::Runtime("identity expects 1 arg".into())),
        "print" => {
            let last = args.last().cloned().unwrap_or(Value::Done);
            if env.active_stdout_stream.is_some() {
                let mut bx = super::display2d::format_2d_box(env, &last);
                if args.len() > 1 {
                    let parts: Vec<_> = args
                        .iter()
                        .map(|a| super::display2d::format_2d_box(env, a))
                        .collect();
                    bx = crate::display::displa2d::hcat(&parts);
                }
                // Maxima `print(...)` appends a trailing space on the baseline row.
                let mut rendered = String::new();
                for (i, line) in bx.lines.iter().enumerate() {
                    let trimmed = line.trim_end();
                    rendered.push_str(trimmed);
                    if i == bx.baseline && bx.height > 1 {
                        rendered.push(' ');
                    }
                    rendered.push('\n');
                }
                env.write_stdout(&rendered);
            }
            Ok(last)
        }
        "?terpri" | "newline" => {
            env.write_stdout("\n");
            Ok(Value::Done)
        }
        "make_string_output_stream" => {
            let sid = env.next_stream_id;
            env.next_stream_id += 1;
            env.string_streams.insert(sid, String::new());
            Ok(Value::int(sid as i64))
        }
        "get_output_stream_string" => match args.as_slice() {
            [stream_v] => {
                if let Some(sid) = stream_v.as_i64().map(|n| n as usize)
                    && let Some(buf) = env.string_streams.get_mut(&sid)
                {
                    return Ok(Value::Str(std::mem::take(buf)));
                }
                Ok(Value::Str(String::new()))
            }
            _ => Err(EvalError::Runtime(
                "get_output_stream_string expects 1 arg".into(),
            )),
        },
        "close" => match args.as_slice() {
            [stream_v] => {
                if let Some(sid) = stream_v.as_i64().map(|n| n as usize) {
                    env.string_streams.remove(&sid);
                }
                Ok(Value::Bool(true))
            }
            _ => Ok(Value::Bool(true)),
        },
        "tex1" => match args.as_slice() {
            [val] => Ok(Value::Str(value_to_mactex(env, val))),
            _ => Err(EvalError::Runtime("tex1 expects 1 arg".into())),
        },
        "tex" => match args.as_slice() {
            [val] => {
                let s = format!("$${}$$\n", value_to_mactex(env, val));
                env.write_stdout(&s);
                Ok(Value::Bool(false))
            }
            [val, dest] => {
                let s = format!("$${}$$\n", value_to_mactex(env, val));
                if matches!(dest, Value::Bool(false)) {
                    Ok(Value::Str(s))
                } else if let Some(sid) = dest.as_i64().map(|n| n as usize)
                    && let Some(buf) = env.string_streams.get_mut(&sid)
                {
                    buf.push_str(&s);
                    Ok(Value::Bool(false))
                } else {
                    env.write_stdout(&s);
                    Ok(Value::Bool(false))
                }
            }
            _ => Err(EvalError::Runtime("tex expects 1 or 2 args".into())),
        },
        "texput" => match args.as_slice() {
            [sym_v, text_v] => {
                let key = sym_v
                    .as_symbol_name()
                    .map(str::to_string)
                    .or_else(|| match sym_v {
                        Value::Str(s) => Some(s.clone()),
                        _ => None,
                    });
                let txt = match text_v {
                    Value::Str(s) => s.clone(),
                    Value::List(items) => items
                        .first()
                        .and_then(|v| match v {
                            Value::Str(s) => Some(s.clone()),
                            _ => None,
                        })
                        .unwrap_or_default(),
                    other => other.to_maxima_string(),
                };
                if let Some(k) = key {
                    env.texput_rules.insert(
                        k,
                        crate::eval::env::TexPutRule {
                            text: txt.clone(),
                            fixity: None,
                            lbp: None,
                            rbp: None,
                        },
                    );
                }
                Ok(Value::Str(txt))
            }
            [sym_v, text_v, fixity_v] => {
                let key = sym_v
                    .as_symbol_name()
                    .map(str::to_string)
                    .or_else(|| match sym_v {
                        Value::Str(s) => Some(s.clone()),
                        _ => None,
                    });
                let txt = match text_v {
                    Value::Str(s) => s.clone(),
                    other => other.to_maxima_string(),
                };
                let fixity = fixity_v.as_symbol_name().map(str::to_string);
                if let Some(k) = key {
                    env.texput_rules.insert(
                        k,
                        crate::eval::env::TexPutRule {
                            text: txt.clone(),
                            fixity,
                            lbp: None,
                            rbp: None,
                        },
                    );
                }
                Ok(Value::Str(txt))
            }
            _ => Err(EvalError::Runtime("texput expects 2 or 3 args".into())),
        },
        "grind" => match args.as_slice() {
            [val] => {
                let s = match val {
                    Value::Expr(e) => crate::display::grind::to_grind(e),
                    other => other.to_maxima_string(),
                };
                env.write_stdout(&format!("{s}$\n"));
                Ok(Value::Done)
            }
            _ => Err(EvalError::Runtime("grind expects 1 arg".into())),
        },
        "fortran" => match args.as_slice() {
            [val] => {
                let fortfloat = env.get_fortfloat();
                let s = match val {
                    Value::Expr(e) => {
                        crate::display::fortran::to_fortran_with_options(e, 6, fortfloat)
                    }
                    Value::Matrix(rows) => {
                        let mat_expr = Expr::Matrix(
                            rows.iter()
                                .map(|r| {
                                    r.iter()
                                        .map(|c| c.as_expr().unwrap_or_else(|| Expr::int(0)))
                                        .collect()
                                })
                                .collect(),
                        );
                        crate::display::fortran::to_fortran_with_options(&mat_expr, 6, fortfloat)
                    }
                    Value::Rel(crate::eval::value::RelOp::Eq, l, r) => {
                        if let (Some(le), Some(re)) = (l.as_expr(), r.as_expr()) {
                            let eq = Expr::Call("eq".to_string(), vec![le, re]);
                            crate::display::fortran::to_fortran_with_options(&eq, 6, fortfloat)
                        } else {
                            format!(
                                "      {} = {}\n",
                                l.to_maxima_string(),
                                r.to_maxima_string()
                            )
                        }
                    }
                    other => format!("      {}\n", other.to_maxima_string()),
                };
                env.write_stdout(&s);
                Ok(Value::Done)
            }
            _ => Err(EvalError::Runtime("fortran expects 1 arg".into())),
        },
        "optimize" => match args.as_slice() {
            [val] => {
                let prefix = env.get_optimprefix();
                if let Some(e) = val.as_expr() {
                    Ok(Value::Expr(crate::cse::optimize_to_block(&e, &prefix)))
                } else {
                    Ok(val.clone())
                }
            }
            _ => Err(EvalError::Runtime("optimize expects 1 arg".into())),
        },
        "string" => match args.as_slice() {
            [v] => {
                #[cfg(feature = "bfloat")]
                if let Value::Expr(Expr::Bfloat(bf)) = v {
                    return Ok(Value::Str(bf.to_maxima_string_formatted(
                        env.get_fpprintprec(),
                        env.get_bftrunc(),
                    )));
                }
                if env.obase != 10
                    && let Some(n) = v.as_i64()
                {
                    return Ok(Value::Str(format_in_base(n, env.obase)));
                }
                Ok(Value::Str(v.to_maxima_string()))
            }
            _ => Err(EvalError::Runtime("string expects 1 arg".into())),
        },

        // ── List / sequence operations ──
        "append" => {
            let mut out = Vec::new();
            for a in args {
                match a {
                    Value::List(items) => out.extend(items),
                    _ => return Err(EvalError::Runtime("append expects lists".into())),
                }
            }
            Ok(Value::List(out))
        }
        "cons" => match args.as_slice() {
            [elem, Value::List(items)] => {
                let mut out = Vec::with_capacity(items.len() + 1);
                out.push(elem.clone());
                out.extend(items.iter().cloned());
                Ok(Value::List(out))
            }
            _ => Err(EvalError::Runtime("cons expects (elem, list)".into())),
        },
        "endcons" => match args.as_slice() {
            [elem, Value::List(items)] => {
                let mut out = items.clone();
                out.push(elem.clone());
                Ok(Value::List(out))
            }
            _ => Err(EvalError::Runtime("endcons expects (elem, list)".into())),
        },
        "first" | "second" | "third" | "fourth" | "fifth" | "sixth" | "seventh" | "eighth"
        | "ninth" | "tenth" => {
            let idx = match name {
                "first" => 0,
                "second" => 1,
                "third" => 2,
                "fourth" => 3,
                "fifth" => 4,
                "sixth" => 5,
                "seventh" => 6,
                "eighth" => 7,
                "ninth" => 8,
                "tenth" => 9,
                _ => unreachable!(),
            };
            let [v] = args.as_slice() else {
                return Err(EvalError::Runtime(format!("{name} expects 1 arg")));
            };
            let items = value_args(env, v);
            items
                .get(idx)
                .cloned()
                .ok_or_else(|| EvalError::Runtime(format!("{name}: index out of bounds")))
        }
        "last" => {
            let [v] = args.as_slice() else {
                return Err(EvalError::Runtime("last expects 1 arg".into()));
            };
            value_args(env, v)
                .last()
                .cloned()
                .ok_or_else(|| EvalError::Runtime("last: empty expression".into()))
        }
        "rest" => {
            let (v, n) = match args.as_slice() {
                [v] => (v, 1i64),
                [v, k] => (v, k.as_i64().unwrap_or(1)),
                _ => return Err(EvalError::Runtime("rest expects 1 or 2 args".into())),
            };
            match v {
                Value::List(items) => {
                    if n >= 0 {
                        let start = (n as usize).min(items.len());
                        Ok(Value::List(items[start..].to_vec()))
                    } else {
                        let drop = (-n) as usize;
                        let end = items.len().saturating_sub(drop);
                        Ok(Value::List(items[..end].to_vec()))
                    }
                }
                _ => Err(EvalError::Runtime("rest expects a list".into())),
            }
        }
        "length" => match args.as_slice() {
            [Value::List(items)] => Ok(Value::int(items.len() as i64)),
            [Value::Set(s)] => Ok(Value::int(s.len() as i64)),
            [Value::Matrix(rows)] => Ok(Value::int(rows.len() as i64)),
            [v] => Ok(Value::int(value_args(env, v).len() as i64)),
            _ => Err(EvalError::Runtime("length expects 1 arg".into())),
        },
        "reverse" => match args.as_slice() {
            [Value::List(items)] => {
                let mut out = items.clone();
                out.reverse();
                Ok(Value::List(out))
            }
            _ => Err(EvalError::Runtime("reverse expects a list".into())),
        },
        "sort" => eval_sort(env, &args),
        "outermap" => match args.as_slice() {
            [f, Value::List(xs), Value::List(ys)] => {
                let mut rows = Vec::with_capacity(xs.len());
                for x in xs {
                    let mut row = Vec::with_capacity(ys.len());
                    for y in ys {
                        row.push(apply_value(env, f, &[x.clone(), y.clone()])?);
                    }
                    rows.push(Value::List(row));
                }
                Ok(Value::List(rows))
            }
            _ => Ok(Value::Call("outermap".into(), args)),
        },
        "unique" => match args.as_slice() {
            [Value::List(items)] => {
                let set: BTreeSet<Value> = items.iter().cloned().collect();
                Ok(Value::List(set.into_iter().collect()))
            }
            _ => Err(EvalError::Runtime("unique expects a list".into())),
        },
        "sublist" => {
            let [Value::List(items), pred] = args.as_slice() else {
                return Err(EvalError::Runtime("sublist expects (list, pred)".into()));
            };
            let mut out = Vec::new();
            for it in items {
                let r = apply_value(env, pred, std::slice::from_ref(it))?;
                if eval_predicate(env, &r) == Some(true) {
                    out.push(it.clone());
                }
            }
            Ok(Value::List(out))
        }
        "member" => match args.as_slice() {
            [elem, Value::List(items)] => Ok(Value::Bool(items.contains(elem))),
            [elem, Value::Set(s)] => Ok(Value::Bool(s.contains(elem))),
            _ => Err(EvalError::Runtime("member expects (elem, list|set)".into())),
        },
        "delete" => match args.as_slice() {
            [elem, Value::List(items)] => Ok(Value::List(
                items.iter().filter(|x| *x != elem).cloned().collect(),
            )),
            _ => Err(EvalError::Runtime("delete expects (elem, list)".into())),
        },
        "assoc" => {
            let (key, alist, default) = match args.as_slice() {
                [k, Value::List(items)] => (k, items, Value::Bool(false)),
                [k, Value::List(items), d] => (k, items, d.clone()),
                _ => {
                    return Err(EvalError::Runtime(
                        "assoc expects (key, alist[, default])".into(),
                    ));
                }
            };
            for item in alist {
                if let Value::Rel(RelOp::Eq, l, r) = item
                    && l.as_ref() == key
                {
                    return Ok(r.as_ref().clone());
                }
                if let Value::Eq(l, r) = item
                    && l.as_ref() == key
                {
                    return Ok(r.as_ref().clone());
                }
            }
            Ok(default)
        }

        // ── Higher-order functional builtins ──
        "map" => eval_map(env, &args, false),
        "fullmap" => eval_map(env, &args, true),
        "maplist" => eval_maplist(env, &args),
        "matrixmap" => eval_matrixmap(env, &args),
        "apply" => match args.as_slice() {
            [f, Value::List(list_args)] => apply_value(env, f, list_args),
            _ => Err(EvalError::Runtime("apply expects (fn, list)".into())),
        },

        // ── Introspection (`op`, `args`, `part`, `inpart`) ──
        "op" => match args.as_slice() {
            [v] => Ok(Value::Str(value_op(v))),
            _ => Err(EvalError::Runtime("op expects 1 arg".into())),
        },
        "args" => match args.as_slice() {
            [v] => Ok(Value::List(value_args(env, v))),
            _ => Err(EvalError::Runtime("args expects 1 arg".into())),
        },
        "part" | "inpart" => eval_part(env, &args),

        "random" => match args.as_slice() {
            [v] => {
                if let Some(n) = v.as_i64()
                    && n > 0
                {
                    let r = (env.next_random_u64() % (n as u64)) as i64;
                    return Ok(Value::int(r));
                }
                if let Some(f) = v.as_f64()
                    && f > 0.0
                    && f.is_finite()
                {
                    let u = (env.next_random_u64() >> 11) as f64 / ((1u64 << 53) as f64);
                    if let Some(r) = num_rational::BigRational::from_float(u * f) {
                        return Ok(Value::Expr(Expr::Const(r)));
                    }
                }
                Err(EvalError::Runtime(
                    "random expects a positive number".into(),
                ))
            }
            _ => Err(EvalError::Runtime("random expects 1 arg".into())),
        },
        "remainder" | "quotient" | "divide" => match args.as_slice() {
            [a, b] | [a, b, _] => {
                if args.len() == 2
                    && let (Some(x), Some(y)) = (a.as_i64(), b.as_i64())
                    && y != 0
                {
                    return match name {
                        "remainder" => Ok(Value::int(x % y)),
                        "quotient" => Ok(Value::int(x / y)),
                        _ => Ok(Value::List(vec![Value::int(x / y), Value::int(x % y)])),
                    };
                }
                if let (Some(ea), Some(eb)) = (a.as_expr(), b.as_expr()) {
                    let ea = crate::simp::simp_with_ctx(&env.resolve_expr(&ea), &env.simp_ctx());
                    let eb = crate::simp::simp_with_ctx(&env.resolve_expr(&eb), &env.simp_ctx());
                    if let (Ok(pa), Ok(pb)) = (
                        crate::poly::Poly::from_expr(&ea),
                        crate::poly::Poly::from_expr(&eb),
                    ) && let Some((q, r)) = crate::poly::gcd::poly_divrem(&pa, &pb)
                    {
                        let qv =
                            Value::Expr(crate::simp::simp_with_ctx(&q.to_expr(), &env.simp_ctx()));
                        let rv =
                            Value::Expr(crate::simp::simp_with_ctx(&r.to_expr(), &env.simp_ctx()));
                        return match name {
                            "remainder" => Ok(rv),
                            "quotient" => Ok(qv),
                            _ => Ok(Value::List(vec![qv, rv])),
                        };
                    }
                }
                Ok(Value::Call(name.to_string(), args))
            }
            _ => Err(EvalError::Runtime(format!("{name} expects 2 or 3 args"))),
        },
        // ── Predicates ──
        "atom" => match args.as_slice() {
            [v] => Ok(Value::Bool(is_atom(v))),
            _ => Err(EvalError::Runtime("atom expects 1 arg".into())),
        },
        "mapatom" => match args.as_slice() {
            [v] => Ok(Value::Bool(is_mapatom(v))),
            _ => Err(EvalError::Runtime("mapatom expects 1 arg".into())),
        },
        "symbolp" => match args.as_slice() {
            [Value::Symbol(_)] | [Value::Expr(Expr::Var(_))] => Ok(Value::Bool(true)),
            [Value::Bool(_)] => Ok(Value::Bool(true)),
            [_] => Ok(Value::Bool(false)),
            _ => Err(EvalError::Runtime("symbolp expects 1 arg".into())),
        },
        "numberp" => match args.as_slice() {
            [Value::Expr(Expr::Const(_))] => Ok(Value::Bool(true)),
            [Value::Expr(Expr::Neg(inner))] => {
                Ok(Value::Bool(matches!(inner.as_ref(), Expr::Const(_))))
            }
            [_] => Ok(Value::Bool(false)),
            _ => Err(EvalError::Runtime("numberp expects 1 arg".into())),
        },
        "integerp" => match args.as_slice() {
            [v] => Ok(Value::Bool(v.as_i64().is_some())),
            _ => Err(EvalError::Runtime("integerp expects 1 arg".into())),
        },
        "ratnump" => match args.as_slice() {
            [Value::Expr(Expr::Const(_))] => Ok(Value::Bool(true)),
            [Value::Expr(Expr::Neg(inner))] => {
                Ok(Value::Bool(matches!(inner.as_ref(), Expr::Const(_))))
            }
            [_] => Ok(Value::Bool(false)),
            _ => Err(EvalError::Runtime("ratnump expects 1 arg".into())),
        },
        "floatnump" => Ok(Value::Bool(false)),
        "evenp" => match args.as_slice() {
            [v] => Ok(Value::Bool(v.as_i64().is_some_and(|n| n % 2 == 0))),
            _ => Err(EvalError::Runtime("evenp expects 1 arg".into())),
        },
        "oddp" => match args.as_slice() {
            [v] => Ok(Value::Bool(v.as_i64().is_some_and(|n| n % 2 != 0))),
            _ => Err(EvalError::Runtime("oddp expects 1 arg".into())),
        },
        "listp" => match args.as_slice() {
            [v] => Ok(Value::Bool(matches!(v, Value::List(_)))),
            _ => Err(EvalError::Runtime("listp expects 1 arg".into())),
        },
        "matrixp" => match args.as_slice() {
            [v] => Ok(Value::Bool(matches!(v, Value::Matrix(_)))),
            _ => Err(EvalError::Runtime("matrixp expects 1 arg".into())),
        },
        "stringp" => match args.as_slice() {
            [v] => Ok(Value::Bool(matches!(v, Value::Str(_)))),
            _ => Err(EvalError::Runtime("stringp expects 1 arg".into())),
        },
        "featurep" => match args.as_slice() {
            [expr_v, feat_v] => {
                let Some(feat) = feat_v.as_symbol_name() else {
                    return Ok(Value::Bool(false));
                };
                if let Some(prop) = PropertyKind::from_name(feat) {
                    if let Some(e) = expr_v.as_expr()
                        && crate::assume::featurep(&env.assumptions, &e, prop)
                    {
                        return Ok(Value::Bool(true));
                    }
                    // Built-in increasing functions fallback
                    if prop == PropertyKind::Increasing {
                        let s = expr_v.as_symbol_name().unwrap_or("");
                        return Ok(Value::Bool(matches!(
                            s,
                            "log" | "ln" | "sinh" | "atan" | "asinh" | "atanh" | "exp" | "sqrt"
                        )));
                    }
                }
                Ok(Value::Bool(false))
            }
            _ => Err(EvalError::Runtime("featurep expects 2 args".into())),
        },
        "scalarp" => match args.as_slice() {
            [expr_v] => {
                if let Some(e) = expr_v.as_expr() {
                    Ok(Value::Bool(crate::assume::scalarp(&env.assumptions, &e)))
                } else {
                    Ok(Value::Bool(!matches!(
                        expr_v,
                        Value::List(_) | Value::Matrix(_)
                    )))
                }
            }
            _ => Err(EvalError::Runtime("scalarp expects 1 arg".into())),
        },
        "nonscalarp" => match args.as_slice() {
            [expr_v] => {
                if let Some(e) = expr_v.as_expr() {
                    Ok(Value::Bool(crate::assume::nonscalarp(&env.assumptions, &e)))
                } else {
                    Ok(Value::Bool(matches!(
                        expr_v,
                        Value::List(_) | Value::Matrix(_)
                    )))
                }
            }
            _ => Err(EvalError::Runtime("nonscalarp expects 1 arg".into())),
        },
        "remove" => {
            if args.len() < 2 || !args.len().is_multiple_of(2) {
                return Err(EvalError::Runtime(
                    "remove expects an even number of args".into(),
                ));
            }
            for pair in args.chunks(2) {
                let vars = match &pair[0] {
                    Value::List(vs) => vs.clone(),
                    v => vec![v.clone()],
                };
                if let Some(prop_name) = pair[1].as_symbol_name() {
                    if prop_name == "atvalue" {
                        for v in vars {
                            if let Some(name) = v.as_symbol_name() {
                                env.atvalues.retain(|(f, _, _), _| f != name);
                            }
                        }
                    } else if let Some(prop) = PropertyKind::from_name(prop_name) {
                        for v in vars {
                            if let Some(name) = v.as_symbol_name()
                                && let Some(cur) = env.context_store.current_assumptions()
                            {
                                let next = cur.remove_prop(&Expr::var(name), prop);
                                env.context_store.set_current_assumptions(next);
                                env.sync_assumptions();
                            }
                        }
                    }
                }
            }
            Ok(Value::Done)
        }
        "bfloatp" => match args.as_slice() {
            #[cfg(feature = "bfloat")]
            [v] => Ok(Value::Bool(matches!(v, Value::Expr(Expr::Bfloat(_))))),
            #[cfg(not(feature = "bfloat"))]
            [_] => Ok(Value::Bool(false)),
            _ => Err(EvalError::Runtime("bfloatp expects 1 arg".into())),
        },
        "nounify" => match args.as_slice() {
            [v] => {
                if let Some(s) = v.as_symbol_name() {
                    Ok(Value::Symbol(s.to_string()))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("nounify expects 1 arg".into())),
        },
        "orderlessp" => match args.as_slice() {
            [a, b] => Ok(Value::Bool(orderlessp(a, b))),
            _ => Err(EvalError::Runtime("orderlessp expects 2 args".into())),
        },
        "ordergreatp" => match args.as_slice() {
            [a, b] => Ok(Value::Bool(ordergreatp(a, b))),
            _ => Err(EvalError::Runtime("ordergreatp expects 2 args".into())),
        },
        "freeof" => {
            let Some(target) = args.last() else {
                return Err(EvalError::Runtime("freeof expects >= 2 args".into()));
            };
            if args.len() < 2 {
                return Err(EvalError::Runtime("freeof expects >= 2 args".into()));
            }
            let needles = &args[..args.len() - 1];
            let target_s = target.to_maxima_string();
            let is_free = needles.iter().all(|n| {
                let ns = n.as_symbol_name().unwrap_or("");
                if ns.is_empty() {
                    true
                } else if let Some(e) = target.as_expr() {
                    !e.variables().iter().any(|v| v == ns)
                } else {
                    !target_s.contains(ns)
                }
            });
            Ok(Value::Bool(is_free))
        }

        // ── Matrix constructor ──
        "matrix" => {
            let mut rows = Vec::with_capacity(args.len());
            for a in args {
                match a {
                    Value::List(r) => rows.push(r),
                    _ => return Err(EvalError::Runtime("matrix rows must be lists".into())),
                }
            }
            Ok(Value::Matrix(rows))
        }
        "echelon"
        | "triangularize"
        | "rank"
        | "nullspace"
        | "columnspace"
        | "lu_factor"
        | "cholesky"
        | "eigenvalues"
        | "eigenvectors"
        | "similaritytransform"
        | "gramschmidt"
        | "matrixexp"
        | "submatrix"
        | "addrow"
        | "addcol"
        | "invert"
        | "charpoly"
        | "adjoint"
        | "transpose"
        | "ident"
        | "zeromatrix"
        | "ematrix"
        | "col"
        | "row"
        | "setelmx" => {
            #[cfg(feature = "matrix")]
            {
                use crate::matrix::{self, Matrix};
                fn val_to_mat(env: &Env, v: &Value) -> Option<Matrix> {
                    let Value::Matrix(rows) = v else {
                        return None;
                    };
                    let mut data = Vec::with_capacity(rows.len());
                    for r in rows {
                        let mut nr = Vec::with_capacity(r.len());
                        for it in r {
                            nr.push(env.resolve_expr(&it.as_expr()?));
                        }
                        data.push(nr);
                    }
                    Matrix::new(data).ok()
                }
                fn mat_to_val(m: Matrix) -> Value {
                    Value::Matrix(
                        m.data
                            .into_iter()
                            .map(|r| r.into_iter().map(Value::Expr).collect())
                            .collect(),
                    )
                }
                fn vecs_to_val(vecs: Vec<Vec<Expr>>) -> Value {
                    Value::List(
                        vecs.into_iter()
                            .map(|v| Value::List(v.into_iter().map(Value::Expr).collect()))
                            .collect(),
                    )
                }
                fn arg_usize(v: &Value) -> Option<usize> {
                    let n = v.as_i64()?;
                    if n >= 0 { Some(n as usize) } else { None }
                }
                match (name, args.as_slice()) {
                    ("ident", [nv]) => {
                        if let Some(n) = arg_usize(nv) {
                            return Ok(mat_to_val(Matrix::identity(n)));
                        }
                    }
                    ("zeromatrix", [rv, cv]) => {
                        if let (Some(r), Some(c)) = (arg_usize(rv), arg_usize(cv)) {
                            return Ok(mat_to_val(Matrix::zeros(r, c)));
                        }
                    }
                    ("ematrix", [rv, cv, val_v, i_v, j_v]) => {
                        if let (Some(r), Some(c), Some(val), Some(i), Some(j)) = (
                            arg_usize(rv),
                            arg_usize(cv),
                            val_v.as_expr().map(|e| env.resolve_expr(&e)),
                            arg_usize(i_v),
                            arg_usize(j_v),
                        ) {
                            return Ok(mat_to_val(matrix::ematrix(r, c, val, i, j)));
                        }
                    }
                    ("transpose", [Value::Matrix(rows)]) => {
                        if rows.is_empty() {
                            return Ok(Value::Matrix(Vec::new()));
                        }
                        let nrows = rows.len();
                        let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
                        let mut out = vec![Vec::with_capacity(nrows); ncols];
                        for row in rows {
                            for (c, col) in out.iter_mut().enumerate().take(ncols) {
                                col.push(row.get(c).cloned().unwrap_or(Value::int(0)));
                            }
                        }
                        return Ok(Value::Matrix(out));
                    }
                    ("transpose", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv) {
                            return Ok(mat_to_val(m.transpose()));
                        }
                    }
                    ("echelon", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv) {
                            return Ok(mat_to_val(matrix::echelon(&m)));
                        }
                    }
                    ("triangularize", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv) {
                            return Ok(mat_to_val(matrix::triangularize(&m)));
                        }
                    }
                    ("rank", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv) {
                            return Ok(Value::Expr(Expr::int(matrix::rank(&m) as i64)));
                        }
                    }
                    ("nullspace", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv) {
                            return Ok(vecs_to_val(matrix::nullspace(&m)));
                        }
                    }
                    ("columnspace", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv) {
                            return Ok(vecs_to_val(matrix::columnspace(&m)));
                        }
                    }
                    ("lu_factor", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv)
                            && let Ok((l, u, perm)) = matrix::lu_factor(&m)
                        {
                            return Ok(Value::List(vec![
                                mat_to_val(l),
                                mat_to_val(u),
                                Value::List(
                                    perm.into_iter()
                                        .map(|p| Value::Expr(Expr::int((p + 1) as i64)))
                                        .collect(),
                                ),
                            ]));
                        }
                    }
                    ("cholesky", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv)
                            && let Ok(l) = matrix::cholesky(&m)
                        {
                            return Ok(mat_to_val(l));
                        }
                    }
                    ("adjoint", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv)
                            && let Ok(adj) = matrix::adjoint(&m)
                        {
                            return Ok(mat_to_val(adj));
                        }
                    }
                    ("invert", [mv]) => {
                        if let Some(m) = val_to_mat(env, mv)
                            && let Ok(inv) = matrix::invert(&m)
                        {
                            return Ok(mat_to_val(inv));
                        }
                    }
                    ("charpoly", [mv, var_v]) => {
                        if let (Some(m), Some(var)) = (val_to_mat(env, mv), var_v.as_symbol_name())
                            && let Ok(cp) = matrix::charpoly(&m, var)
                        {
                            return Ok(Value::Expr(crate::simp::simp_with_ctx(
                                &cp,
                                &env.simp_ctx(),
                            )));
                        }
                    }
                    ("eigenvalues", [mv]) => {
                        #[cfg(feature = "solve")]
                        if let Some(m) = val_to_mat(env, mv)
                            && let Ok((vals, mults)) = matrix::eigenvalues_with_mult(&m)
                        {
                            return Ok(Value::List(vec![
                                Value::List(vals.into_iter().map(Value::Expr).collect()),
                                Value::List(
                                    mults
                                        .into_iter()
                                        .map(|k| Value::Expr(Expr::int(k as i64)))
                                        .collect(),
                                ),
                            ]));
                        }
                    }
                    ("eigenvectors", [mv]) => {
                        #[cfg(feature = "solve")]
                        if let Some(m) = val_to_mat(env, mv)
                            && let Ok((vals, mults, spaces)) = matrix::eigenvectors(&m)
                        {
                            return Ok(Value::List(vec![
                                Value::List(vec![
                                    Value::List(vals.into_iter().map(Value::Expr).collect()),
                                    Value::List(
                                        mults
                                            .into_iter()
                                            .map(|k| Value::Expr(Expr::int(k as i64)))
                                            .collect(),
                                    ),
                                ]),
                                Value::List(spaces.into_iter().map(vecs_to_val).collect()),
                            ]));
                        }
                    }
                    ("similaritytransform", [mv]) => {
                        #[cfg(feature = "solve")]
                        if let Some(m) = val_to_mat(env, mv)
                            && let Ok((p, p_inv, d)) = matrix::similaritytransform(&m)
                        {
                            return Ok(Value::List(vec![
                                mat_to_val(p),
                                mat_to_val(p_inv),
                                mat_to_val(d),
                            ]));
                        }
                    }
                    ("matrixexp", [mv]) => {
                        #[cfg(feature = "solve")]
                        if let Some(m) = val_to_mat(env, mv)
                            && let Ok(res) = matrix::matrixexp(&m, &Expr::int(1))
                        {
                            return Ok(mat_to_val(res));
                        }
                    }
                    ("matrixexp", [mv, tv]) => {
                        #[cfg(feature = "solve")]
                        if let (Some(m), Some(t)) = (
                            val_to_mat(env, mv),
                            tv.as_expr().map(|e| env.resolve_expr(&e)),
                        ) && let Ok(res) = matrix::matrixexp(&m, &t)
                        {
                            return Ok(mat_to_val(res));
                        }
                    }
                    ("gramschmidt", [Value::List(items)]) => {
                        let vecs: Option<Vec<Vec<Expr>>> = items
                            .iter()
                            .map(|it| match it {
                                Value::List(xs) => xs
                                    .iter()
                                    .map(|x| x.as_expr().map(|e| env.resolve_expr(&e)))
                                    .collect(),
                                _ => None,
                            })
                            .collect();
                        if let Some(vs) = vecs {
                            return Ok(vecs_to_val(matrix::gramschmidt(&vs)));
                        }
                    }
                    ("col", [mv, cv]) => {
                        if let (Some(m), Some(c)) = (val_to_mat(env, mv), arg_usize(cv))
                            && let Ok(res) = matrix::col(&m, c)
                        {
                            return Ok(mat_to_val(res));
                        }
                    }
                    ("row", [mv, rv]) => {
                        if let (Some(m), Some(r)) = (val_to_mat(env, mv), arg_usize(rv))
                            && let Ok(res) = matrix::row(&m, r)
                        {
                            return Ok(mat_to_val(res));
                        }
                    }
                    ("setelmx", [val_v, rv, cv, mv]) => {
                        if let (Some(val), Some(r), Some(c), Some(m)) = (
                            val_v.as_expr().map(|e| env.resolve_expr(&e)),
                            arg_usize(rv),
                            arg_usize(cv),
                            val_to_mat(env, mv),
                        ) && let Ok(res) = matrix::setelmx(val, r, c, &m)
                        {
                            return Ok(mat_to_val(res));
                        }
                    }
                    ("submatrix", all) if !all.is_empty() => {
                        if let Some(mat_pos) =
                            all.iter().position(|v| matches!(v, Value::Matrix(_)))
                            && let Some(m) = val_to_mat(env, &all[mat_pos])
                        {
                            let drop_rows: Vec<usize> =
                                all[..mat_pos].iter().filter_map(arg_usize).collect();
                            let drop_cols: Vec<usize> =
                                all[(mat_pos + 1)..].iter().filter_map(arg_usize).collect();
                            return Ok(mat_to_val(matrix::submatrix(&m, &drop_rows, &drop_cols)));
                        }
                    }
                    ("addrow", all) if all.len() >= 2 => {
                        if let Some(m) = val_to_mat(env, &all[0]) {
                            let extra: Option<Vec<Vec<Expr>>> = all[1..]
                                .iter()
                                .map(|it| match it {
                                    Value::List(xs) => xs
                                        .iter()
                                        .map(|x| x.as_expr().map(|e| env.resolve_expr(&e)))
                                        .collect(),
                                    _ => None,
                                })
                                .collect();
                            if let Some(rows) = extra
                                && let Ok(res) = matrix::addrow(&m, &rows)
                            {
                                return Ok(mat_to_val(res));
                            }
                        }
                    }
                    ("addcol", all) if all.len() >= 2 => {
                        if let Some(m) = val_to_mat(env, &all[0]) {
                            let extra: Option<Vec<Vec<Expr>>> = all[1..]
                                .iter()
                                .map(|it| match it {
                                    Value::List(xs) => xs
                                        .iter()
                                        .map(|x| x.as_expr().map(|e| env.resolve_expr(&e)))
                                        .collect(),
                                    _ => None,
                                })
                                .collect();
                            if let Some(cols) = extra
                                && let Ok(res) = matrix::addcol(&m, &cols)
                            {
                                return Ok(mat_to_val(res));
                            }
                        }
                    }
                    _ => {}
                }
                Ok(Value::Call(name.to_string(), args))
            }
            #[cfg(not(feature = "matrix"))]
            Ok(Value::Call(name.to_string(), args))
        }

        // ── Substitution ──
        "subst" => {
            fn simp_if_enabled(env: &Env, v: Value) -> Value {
                if !env.simp {
                    return v;
                }
                match v {
                    Value::Call(ref n, ref cargs) if n == "charfun" && cargs.len() == 1 => {
                        match crate::eval::control::eval_predicate(env, &cargs[0]) {
                            Some(true) => Value::int(1),
                            Some(false) => Value::int(0),
                            None => v,
                        }
                    }
                    Value::Expr(e) if e.node_count() <= 200 => {
                        Value::Expr(crate::simp::simp_with_ctx(&e, &env.simp_ctx()))
                    }
                    Value::List(items) => Value::List(
                        items
                            .into_iter()
                            .map(|it| simp_if_enabled(env, it))
                            .collect(),
                    ),
                    Value::Rel(op, l, r) => Value::Rel(
                        op,
                        Box::new(simp_if_enabled(env, *l)),
                        Box::new(simp_if_enabled(env, *r)),
                    ),
                    other => other,
                }
            }
            match args.as_slice() {
                [eq_or_list, target] => {
                    let pairs: Vec<(Value, Value)> = match eq_or_list {
                        Value::Rel(RelOp::Eq, l, r) | Value::Eq(l, r) => {
                            vec![(l.as_ref().clone(), r.as_ref().clone())]
                        }
                        Value::List(items) => items
                            .iter()
                            .filter_map(|it| match it {
                                Value::Rel(RelOp::Eq, l, r) | Value::Eq(l, r) => {
                                    Some((l.as_ref().clone(), r.as_ref().clone()))
                                }
                                _ => None,
                            })
                            .collect(),
                        _ => {
                            return Err(EvalError::Runtime(
                                "subst 2-arg expects eq or list".into(),
                            ));
                        }
                    };
                    let mut cur = target.clone();
                    for (old_v, new_v) in pairs {
                        cur = subst_value(&new_v, &old_v, &cur);
                    }
                    Ok(simp_if_enabled(env, cur))
                }
                [new_v, old_v, target] => {
                    Ok(simp_if_enabled(env, subst_value(new_v, old_v, target)))
                }
                _ => Err(EvalError::Runtime("subst expects 2 or 3 args".into())),
            }
        }

        // ── Context / facts ──
        "facts" => {
            let fact_to_val = |f: &Fact| match f {
                Fact::Rel(lhs, op, rhs) => {
                    let rel = match op {
                        Comparison::GreaterThan => RelOp::Gt,
                        Comparison::GreaterThanOrEqual => RelOp::Ge,
                        Comparison::LessThan => RelOp::Lt,
                        Comparison::LessThanOrEqual => RelOp::Le,
                        Comparison::Equal => RelOp::Eq,
                        Comparison::NotEqual => RelOp::Ne,
                    };
                    Value::Rel(
                        rel,
                        Box::new(Value::Expr(lhs.clone())),
                        Box::new(Value::Expr(rhs.clone())),
                    )
                }
                Fact::Prop(expr, prop) => Value::Call(
                    "kind".to_string(),
                    vec![Value::Expr(expr.clone()), Value::Symbol(prop.to_string())],
                ),
            };
            let items: Vec<Value> = if let Some(sym) = args.first().and_then(Value::as_symbol_name)
            {
                if env.context_store.contexts().iter().any(|c| c == sym) {
                    env.context_store
                        .facts(Some(sym))
                        .iter()
                        .map(fact_to_val)
                        .collect()
                } else {
                    env.assumptions
                        .facts()
                        .iter()
                        .filter(|f| match f {
                            Fact::Rel(lhs, _, rhs) => {
                                lhs.variables().iter().any(|v| v == sym)
                                    || rhs.variables().iter().any(|v| v == sym)
                            }
                            Fact::Prop(expr, _) => expr == &Expr::var(sym),
                        })
                        .map(fact_to_val)
                        .collect()
                }
            } else {
                env.context_store
                    .facts(None)
                    .iter()
                    .map(fact_to_val)
                    .collect()
            };
            Ok(Value::List(items))
        }
        "newcontext" => {
            let opt_name = args
                .first()
                .and_then(Value::as_symbol_name)
                .map(ToString::to_string);
            let name = env.context_store.newcontext(opt_name);
            env.sync_assumptions();
            Ok(Value::Symbol(name))
        }
        "supcontext" => {
            let opt_name = args
                .first()
                .and_then(Value::as_symbol_name)
                .map(ToString::to_string);
            let parent = args.get(1).and_then(Value::as_symbol_name);
            let name = env.context_store.supcontext(opt_name, parent);
            env.sync_assumptions();
            Ok(Value::Symbol(name))
        }
        "activate" => {
            for a in &args {
                if let Some(n) = a.as_symbol_name() {
                    let _ = env.context_store.activate(n);
                }
            }
            env.sync_assumptions();
            Ok(Value::Done)
        }
        "deactivate" => {
            for a in &args {
                if let Some(n) = a.as_symbol_name() {
                    let _ = env.context_store.deactivate(n);
                }
            }
            env.sync_assumptions();
            Ok(Value::Done)
        }
        "killcontext" => {
            for a in &args {
                if let Some(n) = a.as_symbol_name()
                    && n != "learndata"
                {
                    let _ = env.context_store.killcontext(n);
                }
            }
            env.sync_assumptions();
            Ok(Value::Done)
        }

        // ── CAS & Math bridges ──
        "expand" | "ratexpand" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(crate::poly::expand(&env.resolve_expr(&e))))
                } else {
                    Ok(v.clone())
                }
            }
            [v, expop, expon] if expop.as_i64() == Some(0) && expon.as_i64() == Some(0) => {
                Ok(v.clone())
            }
            [v, ..] => {
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(crate::poly::expand(&env.resolve_expr(&e))))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("expand expects >= 1 arg".into())),
        },
        "ratsimp" | "radcan" | "rat" | "fullratsimp" => {
            fn apply_rat(env: &Env, name: &str, v: &Value) -> Value {
                if env.listarith
                    && let Value::List(items) = v
                {
                    return Value::List(items.iter().map(|it| apply_rat(env, name, it)).collect());
                }
                if let Value::Rel(op, l, r) = v {
                    return Value::Rel(
                        *op,
                        Box::new(apply_rat(env, name, l)),
                        Box::new(apply_rat(env, name, r)),
                    );
                }
                if let Value::Matrix(rows) = v {
                    return Value::Matrix(
                        rows.iter()
                            .map(|row| row.iter().map(|it| apply_rat(env, name, it)).collect())
                            .collect(),
                    );
                }
                if let Some(e) = v.as_expr() {
                    let r = env.resolve_expr(&e);
                    let r = crate::simp::simp_with_ctx(&r, &env.simp_ctx());
                    if name == "radcan" {
                        if r.node_count() <= 120 {
                            Value::Expr(crate::maxima_ops::radcan(&r))
                        } else {
                            Value::Expr(r)
                        }
                    } else if name == "fullratsimp" {
                        let base = crate::poly::fullratsimp(&r);
                        if env.algebraic || !env.tellrat.is_empty() {
                            Value::Expr(crate::poly::algebraic_ratsimp(
                                &base,
                                &env.tellrat,
                                env.algebraic,
                            ))
                        } else {
                            Value::Expr(base)
                        }
                    } else if env.algebraic || !env.tellrat.is_empty() {
                        Value::Expr(crate::poly::algebraic_ratsimp(
                            &r,
                            &env.tellrat,
                            env.algebraic,
                        ))
                    } else {
                        Value::Expr(crate::poly::ratsimp(&r).unwrap_or(r))
                    }
                } else {
                    v.clone()
                }
            }
            match args.as_slice() {
                [v] => Ok(apply_rat(env, name, v)),
                [v, ..] if name == "rat" => Ok(apply_rat(env, name, v)),
                _ => Err(EvalError::Runtime(format!("{name} expects 1 arg"))),
            }
        }
        "gcd" => match args.as_slice() {
            [a, b] => {
                let Some(ea) = a.as_expr() else {
                    return Ok(Value::Call("gcd".to_string(), args));
                };
                let Some(eb) = b.as_expr() else {
                    return Ok(Value::Call("gcd".to_string(), args));
                };
                let ea = crate::simp::simp_with_ctx(&env.resolve_expr(&ea), &env.simp_ctx());
                let eb = crate::simp::simp_with_ctx(&env.resolve_expr(&eb), &env.simp_ctx());
                // Check constant rationals directly
                if let (Expr::Const(ra), Expr::Const(rb)) = (&ea, &eb) {
                    return Ok(Value::Expr(Expr::Const(crate::poly::rational_gcd(ra, rb))));
                }
                // Handle `%i` by substituting a temporary marker variable so Gaussian
                // integers (e.g. `gcd(1+%i, 2+2*%i)`) work through the polynomial GCD.
                #[cfg(feature = "complex")]
                fn subst_i_to_marker(e: &Expr) -> Expr {
                    match e {
                        Expr::I => Expr::var("__maxima_imag_i__"),
                        Expr::Neg(a) => Expr::neg(subst_i_to_marker(a)),
                        Expr::Add(a, b) => Expr::add(subst_i_to_marker(a), subst_i_to_marker(b)),
                        Expr::Sub(a, b) => Expr::sub(subst_i_to_marker(a), subst_i_to_marker(b)),
                        Expr::Mul(a, b) => Expr::mul(subst_i_to_marker(a), subst_i_to_marker(b)),
                        Expr::Div(a, b) => Expr::div(subst_i_to_marker(a), subst_i_to_marker(b)),
                        Expr::Pow(a, b) => Expr::pow(subst_i_to_marker(a), subst_i_to_marker(b)),
                        other => other.clone(),
                    }
                }
                #[cfg(feature = "complex")]
                fn subst_marker_to_i(e: &Expr) -> Expr {
                    match e {
                        Expr::Var(s) if s == "__maxima_imag_i__" => Expr::I,
                        Expr::Neg(a) => Expr::neg(subst_marker_to_i(a)),
                        Expr::Add(a, b) => Expr::add(subst_marker_to_i(a), subst_marker_to_i(b)),
                        Expr::Sub(a, b) => Expr::sub(subst_marker_to_i(a), subst_marker_to_i(b)),
                        Expr::Mul(a, b) => Expr::mul(subst_marker_to_i(a), subst_marker_to_i(b)),
                        Expr::Div(a, b) => Expr::div(subst_marker_to_i(a), subst_marker_to_i(b)),
                        Expr::Pow(a, b) => Expr::pow(subst_marker_to_i(a), subst_marker_to_i(b)),
                        other => other.clone(),
                    }
                }
                #[cfg(not(feature = "complex"))]
                fn subst_i_to_marker(e: &Expr) -> Expr {
                    e.clone()
                }
                #[cfg(not(feature = "complex"))]
                fn subst_marker_to_i(e: &Expr) -> Expr {
                    e.clone()
                }
                let ea_p = subst_i_to_marker(&ea);
                let eb_p = subst_i_to_marker(&eb);
                if let (Ok(pa), Ok(pb)) = (
                    crate::poly::Poly::from_expr(&ea_p),
                    crate::poly::Poly::from_expr(&eb_p),
                ) {
                    let g = crate::poly::maxima_poly_gcd(&pa, &pb, env.gcd_alg);
                    let g_expr = subst_marker_to_i(&g.to_expr());
                    return Ok(Value::Expr(crate::simp::simp_with_ctx(
                        &g_expr,
                        &env.simp_ctx(),
                    )));
                }
                Ok(Value::Call("gcd".to_string(), args))
            }
            _ => Err(EvalError::Runtime("gcd expects 2 args".into())),
        },
        "resultant" => match args.as_slice() {
            [a, b, v] => {
                let (Some(ea), Some(eb), Some(var)) =
                    (a.as_expr(), b.as_expr(), v.as_symbol_name())
                else {
                    return Ok(Value::Call("resultant".to_string(), args));
                };
                let ea = crate::simp::simp_with_ctx(&env.resolve_expr(&ea), &env.simp_ctx());
                let eb = crate::simp::simp_with_ctx(&env.resolve_expr(&eb), &env.simp_ctx());
                if let (Ok(pa), Ok(pb)) = (
                    crate::poly::Poly::from_expr(&ea),
                    crate::poly::Poly::from_expr(&eb),
                ) {
                    let r = crate::poly::resultant(&pa, &pb, var);
                    return Ok(Value::Expr(crate::simp::simp_with_ctx(
                        &r.to_expr(),
                        &env.simp_ctx(),
                    )));
                }
                Ok(Value::Call("resultant".to_string(), args))
            }
            _ => Err(EvalError::Runtime("resultant expects 3 args".into())),
        },
        "bezout" => match args.as_slice() {
            [a, b, v] => {
                let (Some(ea), Some(eb), Some(var)) =
                    (a.as_expr(), b.as_expr(), v.as_symbol_name())
                else {
                    return Ok(Value::Call("bezout".to_string(), args));
                };
                if let (Ok(pa), Ok(pb)) = (
                    crate::poly::Poly::from_expr(&ea),
                    crate::poly::Poly::from_expr(&eb),
                ) {
                    let m = crate::poly::bezout_matrix(&pa, &pb, var);
                    let rows = m
                        .into_iter()
                        .map(|r| r.into_iter().map(|c| Value::Expr(c.to_expr())).collect())
                        .collect();
                    return Ok(Value::Matrix(rows));
                }
                Ok(Value::Call("bezout".to_string(), args))
            }
            _ => Err(EvalError::Runtime("bezout expects 3 args".into())),
        },
        "discriminant" | "poly_discriminant" => match args.as_slice() {
            [a, v] => {
                let (Some(ea), Some(var)) = (a.as_expr(), v.as_symbol_name()) else {
                    return Ok(Value::Call(name.to_string(), args));
                };
                if let Ok(pa) = crate::poly::Poly::from_expr(&ea) {
                    let d = crate::poly::poly_discriminant(&pa, var);
                    return Ok(Value::Expr(crate::simp::simp_with_ctx(
                        &d.to_expr(),
                        &env.simp_ctx(),
                    )));
                }
                Ok(Value::Call(name.to_string(), args))
            }
            _ => Err(EvalError::Runtime(format!("{name} expects 2 args"))),
        },
        "ratnumer" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    let (n, _) = crate::poly::rat_numer_denom(&e);
                    Ok(Value::Expr(n))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("ratnumer expects 1 arg".into())),
        },
        "ratdenom" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    let (_, d) = crate::poly::rat_numer_denom(&e);
                    Ok(Value::Expr(d))
                } else {
                    Ok(Value::Expr(Expr::int(1)))
                }
            }
            _ => Err(EvalError::Runtime("ratdenom expects 1 arg".into())),
        },
        "ratcoef" => match args.as_slice() {
            [e_v, var_v] => {
                if let (Some(e), Some(var)) = (e_v.as_expr(), var_v.as_symbol_name()) {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    Ok(Value::Expr(crate::poly::ratcoef(&e, var, 1)))
                } else {
                    Ok(Value::Expr(Expr::int(0)))
                }
            }
            [e_v, var_v, exp_v] => {
                if let (Some(e), Some(var), Some(k)) =
                    (e_v.as_expr(), var_v.as_symbol_name(), exp_v.as_i64())
                {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    Ok(Value::Expr(crate::poly::ratcoef(&e, var, k)))
                } else {
                    Ok(Value::Expr(Expr::int(0)))
                }
            }
            _ => Err(EvalError::Runtime("ratcoef expects 2 or 3 args".into())),
        },
        "bothcoef" => match args.as_slice() {
            [e_v, var_v] => {
                if let (Some(e), Some(var)) = (e_v.as_expr(), var_v.as_symbol_name()) {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    let (c, r) = crate::poly::bothcoef(&e, var);
                    Ok(Value::List(vec![Value::Expr(c), Value::Expr(r)]))
                } else {
                    Ok(Value::List(vec![Value::Expr(Expr::int(0)), e_v.clone()]))
                }
            }
            _ => Err(EvalError::Runtime("bothcoef expects 2 args".into())),
        },
        "hipow" => match args.as_slice() {
            [e_v, var_v] => {
                if let (Some(e), Some(var)) = (e_v.as_expr(), var_v.as_symbol_name()) {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    Ok(Value::Expr(Expr::int(crate::poly::hipow(&e, var))))
                } else {
                    Ok(Value::Expr(Expr::int(0)))
                }
            }
            _ => Err(EvalError::Runtime("hipow expects 2 args".into())),
        },
        "lopow" => match args.as_slice() {
            [e_v, var_v] => {
                if let (Some(e), Some(var)) = (e_v.as_expr(), var_v.as_symbol_name()) {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    Ok(Value::Expr(Expr::int(crate::poly::lopow(&e, var))))
                } else {
                    Ok(Value::Expr(Expr::int(0)))
                }
            }
            _ => Err(EvalError::Runtime("lopow expects 2 args".into())),
        },
        "content" => match args.as_slice() {
            [e_v, var_v] => {
                if let (Some(e), Some(var)) = (e_v.as_expr(), var_v.as_symbol_name()) {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    let (c, pp) = crate::poly::poly_content(&e, var);
                    Ok(Value::List(vec![Value::Expr(c), Value::Expr(pp)]))
                } else {
                    Ok(Value::List(vec![Value::Expr(Expr::int(1)), e_v.clone()]))
                }
            }
            _ => Err(EvalError::Runtime("content expects 2 args".into())),
        },
        "constantp" => match args.as_slice() {
            [v] => {
                let res = match v.as_expr() {
                    Some(e) => crate::poly::is_constant_expr(&env.resolve_expr(&e)),
                    None => false,
                };
                Ok(Value::Bool(res))
            }
            _ => Err(EvalError::Runtime("constantp expects 1 argument".into())),
        },
        "polynomialp" => {
            fn val_to_poly_expr(v: &Value) -> Option<Expr> {
                match v {
                    Value::SubscriptedFn(name, subs) => {
                        let sub_exprs: Option<Vec<Expr>> =
                            subs.iter().map(val_to_poly_expr).collect();
                        Some(Expr::Call(format!("{name}[]"), sub_exprs?))
                    }
                    other => other.as_expr(),
                }
            }
            let (expr_v, vars_v, coeff_pred_opt, exp_pred_opt) = match args.as_slice() {
                [e, vs] => (e, vs, None, None),
                [e, vs, cp] => (e, vs, Some(cp), None),
                [e, vs, cp, ep] => (e, vs, Some(cp), Some(ep)),
                _ => return Err(EvalError::Runtime("polynomialp expects 2..=4 args".into())),
            };
            let Some(expr) = val_to_poly_expr(expr_v) else {
                return Ok(Value::Bool(false));
            };
            let vars: Vec<Expr> = match vars_v {
                Value::List(items) => items.iter().filter_map(val_to_poly_expr).collect(),
                _ => return Ok(Value::Bool(false)),
            };
            let eval_pred = |env: &mut Env, pred: &Value, arg: &Expr| -> bool {
                let arg_v = Value::Expr(arg.clone());
                match pred {
                    Value::Symbol(s) => match s.as_str() {
                        "constantp" => crate::poly::is_constant_expr(arg),
                        "numberp" => matches!(arg, Expr::Const(_)),
                        "integerp" => {
                            matches!(arg, Expr::Const(r) if num_traits::One::is_one(r.denom()))
                        }
                        "nonnegintegerp" => crate::poly::is_nonneg_int_expr(arg),
                        _ => apply_value(env, pred, &[arg_v])
                            .map(|v| matches!(v, Value::Bool(true)))
                            .unwrap_or(false),
                    },
                    _ => apply_value(env, pred, &[arg_v])
                        .map(|v| matches!(v, Value::Bool(true)))
                        .unwrap_or(false),
                }
            };
            // Separate borrow-safe check: default fast path vs custom predicates.
            if coeff_pred_opt.is_none() && exp_pred_opt.is_none() {
                let ok = crate::poly::polynomialp_with(
                    &expr,
                    &vars,
                    crate::poly::is_constant_expr,
                    crate::poly::is_nonneg_int_expr,
                );
                return Ok(Value::Bool(ok));
            }
            let env_cell = std::cell::RefCell::new(env);
            let ok = crate::poly::polynomialp_with(
                &expr,
                &vars,
                |e| match coeff_pred_opt {
                    Some(cp) => eval_pred(*env_cell.borrow_mut(), cp, e),
                    None => crate::poly::is_constant_expr(e),
                },
                |e| match exp_pred_opt {
                    Some(ep) => eval_pred(*env_cell.borrow_mut(), ep, e),
                    None => crate::poly::is_nonneg_int_expr(e),
                },
            );
            Ok(Value::Bool(ok))
        }
        "charfun2" => match args.as_slice() {
            [xv, av, bv] => {
                let (Some(x), Some(a), Some(b)) = (xv.as_expr(), av.as_expr(), bv.as_expr()) else {
                    return Ok(Value::Call("charfun2".into(), args));
                };
                let (x, a, b) = (
                    env.resolve_expr(&x),
                    env.resolve_expr(&a),
                    env.resolve_expr(&b),
                );
                let m = std::collections::HashMap::new();
                if let (Some(xf), Some(af), Some(bf)) = (x.eval(&m), a.eval(&m), b.eval(&m)) {
                    return Ok(Value::Expr(Expr::int(if af <= xf && xf < bf {
                        1
                    } else {
                        0
                    })));
                }
                Ok(Value::Call("charfun2".into(), args))
            }
            _ => Err(EvalError::Runtime("charfun2 expects 3 args".into())),
        },
        "realroots" => {
            fn extract_rat_poly(
                env: &Env,
                v: &Value,
                var: &str,
            ) -> Option<Vec<num_rational::BigRational>> {
                let e = match v {
                    Value::Rel(RelOp::Eq, l, r) => Expr::sub(
                        env.resolve_expr(&l.as_expr()?),
                        env.resolve_expr(&r.as_expr()?),
                    ),
                    other => env.resolve_expr(&other.as_expr()?),
                };
                let p = crate::poly::Poly::from_expr(&e).ok()?;
                let vi = p.ctx.index_of(var)?;
                let deg = p
                    .terms()
                    .iter()
                    .map(|t| t.mono.exponent(vi))
                    .max()
                    .unwrap_or(0) as usize;
                let mut cs = vec![num_rational::BigRational::from_integer(0.into()); deg + 1];
                for t in p.terms() {
                    if p.vars()
                        .iter()
                        .enumerate()
                        .any(|(i, _)| i != vi && t.mono.exponent(i) > 0)
                    {
                        return None;
                    }
                    cs[t.mono.exponent(vi) as usize] += t.coeff.clone();
                }
                Some(cs)
            }
            let Some(poly_v) = args.first() else {
                return Err(EvalError::Runtime("realroots expects 1 or 2 args".into()));
            };
            let expr_e = match poly_v {
                Value::Rel(RelOp::Eq, l, r) => match (l.as_expr(), r.as_expr()) {
                    (Some(le), Some(re)) => Expr::sub(env.resolve_expr(&le), env.resolve_expr(&re)),
                    _ => return Ok(Value::Call("realroots".into(), args)),
                },
                other => match other.as_expr() {
                    Some(e) => env.resolve_expr(&e),
                    None => return Ok(Value::Call("realroots".into(), args)),
                },
            };
            let vars = expr_e.variables();
            let Some(var) = vars.first().cloned() else {
                return Ok(Value::List(vec![]));
            };
            let bound = args
                .get(1)
                .and_then(Value::as_expr)
                .and_then(|e| crate::simp::as_const_rat(&e))
                .unwrap_or_else(|| {
                    if let Some(Value::Expr(re)) = env.get_var("rootsepsilon")
                        && let Some(r) = crate::simp::as_const_rat(&re)
                    {
                        r
                    } else {
                        num_rational::BigRational::new(1.into(), 10_000_000.into())
                    }
                });
            let Some(coeffs) = extract_rat_poly(env, poly_v, &var) else {
                return Ok(Value::Call("realroots".into(), args));
            };
            let roots = crate::solve::roots_num::realroots(&coeffs, bound);
            let mults: Vec<Value> = roots
                .iter()
                .map(|(_, m)| Value::Expr(Expr::int(*m as i64)))
                .collect();
            env.set_var("multiplicities", Value::List(mults));
            Ok(Value::List(
                roots
                    .into_iter()
                    .map(|(r, _)| {
                        Value::Rel(
                            RelOp::Eq,
                            Box::new(Value::Symbol(var.clone())),
                            Box::new(Value::Expr(Expr::constant(r))),
                        )
                    })
                    .collect(),
            ))
        }
        "nroots" => {
            let (Some(poly_v), lo_v, hi_v) = (args.first(), args.get(1), args.get(2)) else {
                return Err(EvalError::Runtime("nroots expects 1 to 3 args".into()));
            };
            let expr_e = match poly_v {
                Value::Rel(RelOp::Eq, l, r) => match (l.as_expr(), r.as_expr()) {
                    (Some(le), Some(re)) => Expr::sub(env.resolve_expr(&le), env.resolve_expr(&re)),
                    _ => return Ok(Value::Call("nroots".into(), args)),
                },
                other => match other.as_expr() {
                    Some(e) => env.resolve_expr(&e),
                    None => return Ok(Value::Call("nroots".into(), args)),
                },
            };
            let vars = expr_e.variables();
            let Some(var) = vars.first() else {
                return Ok(Value::Expr(Expr::int(0)));
            };
            let Ok(p) = crate::poly::Poly::from_expr(&expr_e) else {
                return Ok(Value::Call("nroots".into(), args));
            };
            let Some(vi) = p.ctx.index_of(var) else {
                return Ok(Value::Expr(Expr::int(0)));
            };
            let deg = p
                .terms()
                .iter()
                .map(|t| t.mono.exponent(vi))
                .max()
                .unwrap_or(0) as usize;
            let mut coeffs = vec![num_rational::BigRational::from_integer(0.into()); deg + 1];
            for t in p.terms() {
                coeffs[t.mono.exponent(vi) as usize] += t.coeff.clone();
            }
            let parse_bound = |ov: Option<&Value>| -> Option<num_rational::BigRational> {
                let v = ov?;
                if matches!(v.as_symbol_name(), Some("minf" | "inf")) {
                    return None;
                }
                v.as_expr().and_then(|e| crate::simp::as_const_rat(&e))
            };
            let count =
                crate::solve::roots_num::nroots(&coeffs, parse_bound(lo_v), parse_bound(hi_v));
            Ok(Value::Expr(Expr::int(count as i64)))
        }
        "allroots" => {
            #[cfg(feature = "complex")]
            {
                fn extract_c64_poly(
                    e: &Expr,
                    var: &str,
                ) -> Option<Vec<crate::complex::numeric::C64>> {
                    use crate::complex::numeric::C64;
                    if !e.variables().iter().any(|v| v == var) {
                        let c = crate::complex::numeric::eval_complex_f64(
                            e,
                            &std::collections::HashMap::new(),
                        )?;
                        return Some(vec![c]);
                    }
                    match e {
                        Expr::Var(v) if v == var => Some(vec![C64::ZERO, C64::ONE]),
                        Expr::Neg(a) => {
                            let mut p = extract_c64_poly(a, var)?;
                            for c in &mut p {
                                *c = -*c;
                            }
                            Some(p)
                        }
                        Expr::Add(a, b) | Expr::Sub(a, b) => {
                            let pa = extract_c64_poly(a, var)?;
                            let pb = extract_c64_poly(b, var)?;
                            let n = pa.len().max(pb.len());
                            let sub = matches!(e, Expr::Sub(_, _));
                            let mut out = vec![C64::ZERO; n];
                            for (i, c) in out.iter_mut().enumerate() {
                                let av = pa.get(i).copied().unwrap_or(C64::ZERO);
                                let bv = pb.get(i).copied().unwrap_or(C64::ZERO);
                                *c = if sub { av - bv } else { av + bv };
                            }
                            Some(out)
                        }
                        Expr::Mul(a, b) => {
                            let pa = extract_c64_poly(a, var)?;
                            let pb = extract_c64_poly(b, var)?;
                            let mut out = vec![C64::ZERO; pa.len() + pb.len() - 1];
                            for (i, ca) in pa.iter().enumerate() {
                                for (j, cb) in pb.iter().enumerate() {
                                    out[i + j] = out[i + j] + *ca * *cb;
                                }
                            }
                            Some(out)
                        }
                        Expr::Div(a, b) if !b.variables().iter().any(|v| v == var) => {
                            let bv = crate::complex::numeric::eval_complex_f64(
                                b,
                                &std::collections::HashMap::new(),
                            )?;
                            if bv.abs() == 0.0 {
                                return None;
                            }
                            let mut pa = extract_c64_poly(a, var)?;
                            for c in &mut pa {
                                *c = *c / bv;
                            }
                            Some(pa)
                        }
                        Expr::Pow(base, exp) => {
                            let Expr::Const(r) = exp.as_ref() else {
                                return None;
                            };
                            if !crate::rational::Rat::is_integer(r) {
                                return None;
                            }
                            let k = num_traits::ToPrimitive::to_usize(&r.to_integer())?;
                            if k > 64 {
                                return None;
                            }
                            if k == 0 {
                                return Some(vec![C64::ONE]);
                            }
                            let pb = extract_c64_poly(base, var)?;
                            let mut acc = vec![C64::ONE];
                            for _ in 0..k {
                                let mut next = vec![C64::ZERO; acc.len() + pb.len() - 1];
                                for (i, ca) in acc.iter().enumerate() {
                                    for (j, cb) in pb.iter().enumerate() {
                                        next[i + j] = next[i + j] + *ca * *cb;
                                    }
                                }
                                acc = next;
                            }
                            Some(acc)
                        }
                        _ => None,
                    }
                }
                let Some(poly_v) = args.first() else {
                    return Err(EvalError::Runtime("allroots expects 1 arg".into()));
                };
                let expr_e = match poly_v {
                    Value::Rel(RelOp::Eq, l, r) => match (l.as_expr(), r.as_expr()) {
                        (Some(le), Some(re)) => {
                            Expr::sub(env.resolve_expr(&le), env.resolve_expr(&re))
                        }
                        _ => return Ok(Value::Call("allroots".into(), args)),
                    },
                    other => match other.as_expr() {
                        Some(e) => env.resolve_expr(&e),
                        None => return Ok(Value::Call("allroots".into(), args)),
                    },
                };
                let vars = expr_e.variables();
                let Some(var) = vars.first().cloned() else {
                    return Ok(Value::List(vec![]));
                };
                let Some(coeffs) = extract_c64_poly(&expr_e, &var) else {
                    return Ok(Value::Call("allroots".into(), args));
                };
                let roots = crate::solve::roots_num::allroots_c64(&coeffs);
                let out = roots
                    .into_iter()
                    .map(|z| {
                        let snap = |x: f64| -> Expr {
                            if (x - x.round()).abs() <= 1e-12 && x.abs() < 1e12 {
                                Expr::int(x.round() as i64)
                            } else {
                                Expr::constant(crate::rational::Rat::from_f64(x))
                            }
                        };
                        let val = if z.im.abs() <= 1e-12 * (1.0 + z.re.abs()) {
                            snap(z.re)
                        } else if z.re.abs() <= 1e-12 * (1.0 + z.im.abs()) {
                            if (z.im - 1.0).abs() <= 1e-12 {
                                Expr::i()
                            } else if (z.im + 1.0).abs() <= 1e-12 {
                                Expr::neg(Expr::i())
                            } else {
                                Expr::mul(snap(z.im), Expr::i())
                            }
                        } else {
                            let im_term = if (z.im - 1.0).abs() <= 1e-12 {
                                Expr::i()
                            } else if (z.im + 1.0).abs() <= 1e-12 {
                                Expr::neg(Expr::i())
                            } else {
                                Expr::mul(snap(z.im), Expr::i())
                            };
                            Expr::add(snap(z.re), im_term)
                        };
                        Value::Rel(
                            RelOp::Eq,
                            Box::new(Value::Symbol(var.clone())),
                            Box::new(Value::Expr(val)),
                        )
                    })
                    .collect();
                Ok(Value::List(out))
            }
            #[cfg(not(feature = "complex"))]
            Ok(Value::Call("allroots".into(), args))
        }
        "bfallroots" => {
            #[cfg(all(feature = "complex", feature = "bfloat"))]
            {
                use crate::bfloat::BfloatWrapper;
                use crate::complex::numeric::CBig;
                fn cbig_const(e: &Expr, prec: usize) -> Option<CBig> {
                    match e {
                        Expr::Bfloat(b) => Some(CBig::real(b.with_prec(prec))),
                        Expr::Const(r) => {
                            Some(CBig::real(BfloatWrapper::from_rational(r, prec).ok()?))
                        }
                        Expr::I => Some(CBig::new(
                            BfloatWrapper::zero(prec),
                            BfloatWrapper::one(prec),
                        )),
                        Expr::Neg(a) => Some(cbig_const(a, prec)?.neg()),
                        Expr::Add(a, b) => Some(cbig_const(a, prec)?.add(&cbig_const(b, prec)?)),
                        Expr::Sub(a, b) => Some(cbig_const(a, prec)?.sub(&cbig_const(b, prec)?)),
                        Expr::Mul(a, b) => Some(cbig_const(a, prec)?.mul(&cbig_const(b, prec)?)),
                        Expr::Div(a, b) => cbig_const(a, prec)?.div(&cbig_const(b, prec)?).ok(),
                        _ => match crate::bfloat::bfloat(e, Some(prec)) {
                            Expr::Bfloat(b) => Some(CBig::real(b)),
                            Expr::Const(r) => {
                                Some(CBig::real(BfloatWrapper::from_rational(&r, prec).ok()?))
                            }
                            _ => None,
                        },
                    }
                }
                fn extract_cbig_poly(e: &Expr, var: &str, prec: usize) -> Option<Vec<CBig>> {
                    if !e.variables().iter().any(|v| v == var) {
                        return Some(vec![cbig_const(e, prec)?]);
                    }
                    match e {
                        Expr::Var(v) if v == var => Some(vec![
                            CBig::real(BfloatWrapper::zero(prec)),
                            CBig::real(BfloatWrapper::one(prec)),
                        ]),
                        Expr::Neg(a) => Some(
                            extract_cbig_poly(a, var, prec)?
                                .into_iter()
                                .map(|c| c.neg())
                                .collect(),
                        ),
                        Expr::Add(a, b) | Expr::Sub(a, b) => {
                            let pa = extract_cbig_poly(a, var, prec)?;
                            let pb = extract_cbig_poly(b, var, prec)?;
                            let n = pa.len().max(pb.len());
                            let sub = matches!(e, Expr::Sub(_, _));
                            let mut out = vec![CBig::real(BfloatWrapper::zero(prec)); n];
                            for (i, slot) in out.iter_mut().enumerate() {
                                let av = pa
                                    .get(i)
                                    .cloned()
                                    .unwrap_or_else(|| CBig::real(BfloatWrapper::zero(prec)));
                                let bv = pb
                                    .get(i)
                                    .cloned()
                                    .unwrap_or_else(|| CBig::real(BfloatWrapper::zero(prec)));
                                *slot = if sub { av.sub(&bv) } else { av.add(&bv) };
                            }
                            Some(out)
                        }
                        Expr::Mul(a, b) => {
                            let pa = extract_cbig_poly(a, var, prec)?;
                            let pb = extract_cbig_poly(b, var, prec)?;
                            let mut out = vec![
                                CBig::real(BfloatWrapper::zero(prec));
                                pa.len() + pb.len() - 1
                            ];
                            for (i, ca) in pa.iter().enumerate() {
                                for (j, cb) in pb.iter().enumerate() {
                                    out[i + j] = out[i + j].add(&ca.mul(cb));
                                }
                            }
                            Some(out)
                        }
                        Expr::Div(a, b) if !b.variables().iter().any(|v| v == var) => {
                            let bv = cbig_const(b, prec)?;
                            let pa = extract_cbig_poly(a, var, prec)?;
                            let mut out = Vec::with_capacity(pa.len());
                            for c in pa {
                                out.push(c.div(&bv).ok()?);
                            }
                            Some(out)
                        }
                        Expr::Pow(base, exp) => {
                            let Expr::Const(r) = exp.as_ref() else {
                                return None;
                            };
                            if !crate::rational::Rat::is_integer(r) {
                                return None;
                            }
                            let k = num_traits::ToPrimitive::to_usize(&r.to_integer())?;
                            if k > 64 {
                                return None;
                            }
                            if k == 0 {
                                return Some(vec![CBig::real(BfloatWrapper::one(prec))]);
                            }
                            let pb = extract_cbig_poly(base, var, prec)?;
                            let mut acc = vec![CBig::real(BfloatWrapper::one(prec))];
                            for _ in 0..k {
                                let mut next = vec![
                                    CBig::real(BfloatWrapper::zero(prec));
                                    acc.len() + pb.len() - 1
                                ];
                                for (i, ca) in acc.iter().enumerate() {
                                    for (j, cb) in pb.iter().enumerate() {
                                        next[i + j] = next[i + j].add(&ca.mul(cb));
                                    }
                                }
                                acc = next;
                            }
                            Some(acc)
                        }
                        _ => None,
                    }
                }
                let Some(poly_v) = args.first() else {
                    return Err(EvalError::Runtime("bfallroots expects 1 arg".into()));
                };
                let expr_e = match poly_v {
                    Value::Rel(RelOp::Eq, l, r) => match (l.as_expr(), r.as_expr()) {
                        (Some(le), Some(re)) => {
                            Expr::sub(env.resolve_expr(&le), env.resolve_expr(&re))
                        }
                        _ => return Ok(Value::Call("bfallroots".into(), args)),
                    },
                    other => match other.as_expr() {
                        Some(e) => env.resolve_expr(&e),
                        None => return Ok(Value::Call("bfallroots".into(), args)),
                    },
                };
                let vars = expr_e.variables();
                let Some(var) = vars.first().cloned() else {
                    return Ok(Value::List(vec![]));
                };
                let prec = env.get_fpprec();
                let Some(mut coeffs) = extract_cbig_poly(&expr_e, &var, prec) else {
                    return Ok(Value::Call("bfallroots".into(), args));
                };
                while coeffs.len() > 1
                    && coeffs
                        .last()
                        .is_some_and(|c| c.re.is_zero() && c.im.is_zero())
                {
                    coeffs.pop();
                }
                if coeffs.len() < 2 {
                    return Ok(Value::List(vec![]));
                }
                let roots = crate::solve::roots_num::bfallroots_cbig(&coeffs, prec);
                let out = roots
                    .into_iter()
                    .map(|z| {
                        Value::Rel(
                            RelOp::Eq,
                            Box::new(Value::Symbol(var.clone())),
                            Box::new(Value::Expr(z.to_expr())),
                        )
                    })
                    .collect();
                Ok(Value::List(out))
            }
            #[cfg(not(all(feature = "complex", feature = "bfloat")))]
            Ok(Value::Call("bfallroots".into(), args))
        }
        "find_root" => {
            let mut abserr = 0.0_f64;
            let mut relerr = 0.0_f64;
            let mut pos_args: Vec<Value> = Vec::new();
            for a in &args {
                if let Value::Rel(RelOp::Eq, k, v) = a
                    && let (Some(ks), Some(ve)) = (k.as_symbol_name(), v.as_expr())
                    && let Some(vf) = ve.eval(&std::collections::HashMap::new())
                {
                    if ks == "abserr" {
                        abserr = vf;
                        continue;
                    } else if ks == "relerr" {
                        relerr = vf;
                        continue;
                    }
                }
                pos_args.push(a.clone());
            }
            let num_of = |v: &Value| -> Option<f64> {
                v.as_expr()
                    .map(|e| env.resolve_expr(&e))
                    .and_then(|e| e.eval(&std::collections::HashMap::new()))
            };
            let res = match pos_args.as_slice() {
                [expr_v, var_v, a_v, b_v] => {
                    let (Some(e_raw), Some(var), Some(a), Some(b)) = (
                        match expr_v {
                            Value::Rel(RelOp::Eq, l, r) => match (l.as_expr(), r.as_expr()) {
                                (Some(le), Some(re)) => {
                                    Some(Expr::sub(env.resolve_expr(&le), env.resolve_expr(&re)))
                                }
                                _ => None,
                            },
                            other => other.as_expr().map(|e| env.resolve_expr(&e)),
                        },
                        var_v.as_symbol_name().map(str::to_string),
                        num_of(a_v),
                        num_of(b_v),
                    ) else {
                        return Ok(Value::Call("find_root".into(), args));
                    };
                    let has_nested_call = matches!(expr_v, Value::Call(_, _))
                        || matches!(
                            expr_v,
                            Value::Rel(RelOp::Eq, l, r)
                                if matches!(l.as_ref(), Value::Call(_, _))
                                    || matches!(r.as_ref(), Value::Call(_, _))
                        );
                    let has_free_var =
                        !has_nested_call && e_raw.variables().iter().any(|v| v != &var);
                    if has_free_var {
                        return Ok(Value::Call("find_root".into(), args));
                    }
                    let mut env_c = env.clone();
                    let expr_str = match expr_v {
                        Value::Rel(RelOp::Eq, l, r) => {
                            format!("({}) - ({})", l.to_maxima_string(), r.to_maxima_string())
                        }
                        other => other.to_maxima_string(),
                    };
                    crate::solve::roots_num::find_root_f64(
                        |x| {
                            if !has_nested_call {
                                let mut m = std::collections::HashMap::new();
                                m.insert(var.clone(), x);
                                if let Some(y) = e_raw.eval(&m) {
                                    return Some(y);
                                }
                            }
                            let src = format!("block([{var}: {}], {expr_str})", x);
                            let stmt = crate::eval::parse_stmt(&src).ok()?;
                            let val = crate::eval::eval_stmt(&mut env_c, &stmt).ok()?;
                            val.as_f64()
                                .or_else(|| val.as_expr()?.eval(&std::collections::HashMap::new()))
                        },
                        a,
                        b,
                        abserr,
                        relerr,
                    )
                }
                [fn_v, a_v, b_v] => {
                    let (Some(a), Some(b)) = (num_of(a_v), num_of(b_v)) else {
                        return Ok(Value::Call("find_root".into(), args));
                    };
                    let fn_clone = fn_v.clone();
                    let mut env_clone = env.clone();
                    crate::solve::roots_num::find_root_f64(
                        |x| {
                            let xv = Value::Expr(Expr::constant(crate::rational::Rat::from_f64(x)));
                            let out =
                                crate::eval::control::apply_value(&mut env_clone, &fn_clone, &[xv])
                                    .ok()?;
                            out.as_expr()?.eval(&std::collections::HashMap::new())
                        },
                        a,
                        b,
                        abserr,
                        relerr,
                    )
                }
                _ => return Err(EvalError::Runtime("find_root expects 3 or 4 args".into())),
            };
            match res {
                Ok(r) => Ok(Value::Expr(Expr::constant(crate::rational::Rat::from_f64(
                    r,
                )))),
                Err(msg) => {
                    if let Some(fre) = env.get_var("find_root_error") {
                        match fre {
                            Value::Bool(false) => Ok(Value::Call("find_root".into(), args)),
                            Value::Bool(true) => {
                                Err(EvalError::Runtime(format!("find_root: {msg}")))
                            }
                            other => Ok(other),
                        }
                    } else {
                        Err(EvalError::Runtime(format!("find_root: {msg}")))
                    }
                }
            }
        }
        "bf_find_root" => {
            #[cfg(feature = "bfloat")]
            {
                use crate::bfloat::{BfloatWrapper, bfloat};
                let prec = env.get_fpprec();
                let wp = prec.max(16) + 8;
                let mut abserr = BfloatWrapper::parse(&format!("1e-{}", prec + 2), wp)
                    .unwrap_or_else(|_| BfloatWrapper::zero(wp));
                let mut relerr = BfloatWrapper::parse(&format!("1e-{}", prec + 2), wp)
                    .unwrap_or_else(|_| BfloatWrapper::zero(wp));
                let mut pos_args: Vec<Value> = Vec::new();
                for a in &args {
                    if let Value::Rel(RelOp::Eq, k, v) = a
                        && let (Some(ks), Some(ve)) = (k.as_symbol_name(), v.as_expr())
                        && let Expr::Bfloat(bf) = bfloat(&env.resolve_expr(&ve), Some(wp))
                    {
                        if ks == "abserr" || ks == "bf_find_root_abs" {
                            abserr = bf;
                            continue;
                        } else if ks == "relerr" || ks == "bf_find_root_rel" {
                            relerr = bf;
                            continue;
                        }
                    }
                    pos_args.push(a.clone());
                }
                let bf_of = |v: &Value| -> Option<BfloatWrapper> {
                    let e = env.resolve_expr(&v.as_expr()?);
                    match bfloat(&e, Some(wp)) {
                        Expr::Bfloat(bf) => Some(bf),
                        _ => None,
                    }
                };
                let res = match pos_args.as_slice() {
                    [expr_v, var_v, a_v, b_v] => {
                        let (Some(e_raw), Some(var), Some(a), Some(b)) = (
                            match expr_v {
                                Value::Rel(RelOp::Eq, l, r) => match (l.as_expr(), r.as_expr()) {
                                    (Some(le), Some(re)) => Some(Expr::sub(
                                        env.resolve_expr(&le),
                                        env.resolve_expr(&re),
                                    )),
                                    _ => None,
                                },
                                other => other.as_expr().map(|e| env.resolve_expr(&e)),
                            },
                            var_v.as_symbol_name().map(str::to_string),
                            bf_of(a_v),
                            bf_of(b_v),
                        ) else {
                            return Ok(Value::Call("bf_find_root".into(), args));
                        };
                        if e_raw.variables().iter().any(|v| v != &var) {
                            return Ok(Value::Call("bf_find_root".into(), args));
                        }
                        crate::solve::roots_num::bf_find_root_dbig(
                            |x| {
                                let sub = crate::transform::laplace::subst(
                                    &e_raw,
                                    &var,
                                    &Expr::Bfloat(x.clone()),
                                );
                                match bfloat(&sub, Some(wp)) {
                                    Expr::Bfloat(bf) => Some(bf),
                                    _ => None,
                                }
                            },
                            a,
                            b,
                            abserr,
                            relerr,
                            prec,
                        )
                    }
                    [fn_v, a_v, b_v] => {
                        let (Some(a), Some(b)) = (bf_of(a_v), bf_of(b_v)) else {
                            return Ok(Value::Call("bf_find_root".into(), args));
                        };
                        let fn_clone = fn_v.clone();
                        let mut env_clone = env.clone();
                        crate::solve::roots_num::bf_find_root_dbig(
                            |x| {
                                let xv = Value::Expr(Expr::Bfloat(x.clone()));
                                let out = crate::eval::control::apply_value(
                                    &mut env_clone,
                                    &fn_clone,
                                    &[xv],
                                )
                                .ok()?;
                                match bfloat(&out.as_expr()?, Some(wp)) {
                                    Expr::Bfloat(bf) => Some(bf),
                                    _ => None,
                                }
                            },
                            a,
                            b,
                            abserr,
                            relerr,
                            prec,
                        )
                    }
                    _ => {
                        return Err(EvalError::Runtime(
                            "bf_find_root expects 3 or 4 args".into(),
                        ));
                    }
                };
                match res {
                    Ok(r) => Ok(Value::Expr(Expr::Bfloat(r))),
                    Err(msg) => {
                        if let Some(fre) = env.get_var("find_root_error") {
                            match fre {
                                Value::Bool(false) => Ok(Value::Call("bf_find_root".into(), args)),
                                Value::Bool(true) => {
                                    Err(EvalError::Runtime(format!("bf_find_root: {msg}")))
                                }
                                other => Ok(other),
                            }
                        } else {
                            Err(EvalError::Runtime(format!("bf_find_root: {msg}")))
                        }
                    }
                }
            }
            #[cfg(not(feature = "bfloat"))]
            Ok(Value::Call("bf_find_root".into(), args))
        }
        "quad_qags" | "quad_qag" | "quad_qagi" | "quad_qawc" | "quad_qawo" | "quad_qawf"
        | "quad_qaws" => {
            let mut epsrel = 1e-8_f64;
            let mut epsabs = 0.0_f64;
            let mut limit = 200usize;
            let mut maxp1 = 100usize;
            let mut limlst = 10usize;
            let mut pos_args: Vec<Value> = Vec::new();
            for a in &args {
                if let Value::Rel(RelOp::Eq, k, v) = a
                    && let (Some(ks), Some(ve)) = (k.as_symbol_name(), v.as_expr())
                    && let Some(vf) = ve.eval(&std::collections::HashMap::new())
                {
                    match ks {
                        "epsrel" => {
                            epsrel = vf;
                            continue;
                        }
                        "epsabs" => {
                            epsabs = vf;
                            continue;
                        }
                        "limit" => {
                            limit = vf.max(1.0) as usize;
                            continue;
                        }
                        "maxp1" => {
                            maxp1 = vf.max(1.0) as usize;
                            continue;
                        }
                        "limlst" => {
                            limlst = vf.max(1.0) as usize;
                            continue;
                        }
                        _ => {}
                    }
                }
                pos_args.push(a.clone());
            }
            let num_of = |v: &Value| -> Option<f64> {
                v.as_expr()
                    .map(|e| env.resolve_expr(&e))
                    .and_then(|e| e.eval(&std::collections::HashMap::new()))
            };
            let is_pos_inf = |v: &Value| -> bool {
                match v.as_symbol_name() {
                    Some("inf") | Some("infinity") => true,
                    _ => matches!(v.as_expr(), Some(Expr::Mul(a, b))
                        if matches!(a.as_ref(), Expr::Var(x) if x == "inf")
                            && matches!(b.as_ref(), Expr::Var(y) if y == "inf")),
                }
            };
            let is_neg_inf = |v: &Value| -> bool {
                match v.as_symbol_name() {
                    Some("minf") => true,
                    _ => matches!(v.as_expr(), Some(Expr::Neg(inner))
                        if matches!(inner.as_ref(), Expr::Var(x) if x == "inf")),
                }
            };
            let mk_res = |val: f64, err: f64, neval: usize, code: i32| -> Value {
                Value::List(vec![
                    Value::Expr(Expr::constant(crate::rational::Rat::from_f64(val))),
                    Value::Expr(Expr::constant(crate::rational::Rat::from_f64(err))),
                    Value::Expr(Expr::int(neval as i64)),
                    Value::Expr(Expr::int(code as i64)),
                ])
            };
            let make_opt_list = |pos: Vec<Value>| -> Vec<Value> {
                let mut out = pos;
                out.push(Value::Rel(
                    RelOp::Eq,
                    Box::new(Value::Symbol("epsrel".into())),
                    Box::new(Value::Expr(Expr::constant(crate::rational::Rat::from_f64(
                        epsrel,
                    )))),
                ));
                out.push(Value::Rel(
                    RelOp::Eq,
                    Box::new(Value::Symbol("epsabs".into())),
                    Box::new(Value::Expr(Expr::constant(crate::rational::Rat::from_f64(
                        epsabs,
                    )))),
                ));
                out.push(Value::Rel(
                    RelOp::Eq,
                    Box::new(Value::Symbol("limit".into())),
                    Box::new(Value::Expr(Expr::int(limit as i64))),
                ));
                if name == "quad_qawf" {
                    out.push(Value::Rel(
                        RelOp::Eq,
                        Box::new(Value::Symbol("maxp1".into())),
                        Box::new(Value::Expr(Expr::int(maxp1 as i64))),
                    ));
                    out.push(Value::Rel(
                        RelOp::Eq,
                        Box::new(Value::Symbol("limlst".into())),
                        Box::new(Value::Expr(Expr::int(limlst as i64))),
                    ));
                } else if name == "quad_qawo" {
                    out.push(Value::Rel(
                        RelOp::Eq,
                        Box::new(Value::Symbol("maxp1".into())),
                        Box::new(Value::Expr(Expr::int(maxp1 as i64))),
                    ));
                }
                out
            };
            let eval_at_x = |expr_v: &Value, var: &str, x: f64, env_c: &mut Env| -> Option<f64> {
                if let Some(e) = expr_v.as_expr() {
                    let resolved = env_c.resolve_expr(&e);
                    let mut m = std::collections::HashMap::new();
                    m.insert(var.to_string(), x);
                    if let Some(y) = resolved.eval(&m) {
                        return Some(y);
                    }
                }
                // Try callable / lambda form `expr_v(x)` first if no `var` matches
                let xv = Value::Expr(Expr::constant(crate::rational::Rat::from_f64(x)));
                if matches!(expr_v, Value::Symbol(_) | Value::Lambda(_, _))
                    && let Ok(out) =
                        crate::eval::control::apply_value(env_c, expr_v, std::slice::from_ref(&xv))
                    && let Some(y) = out.as_f64().or_else(|| {
                        out.as_expr()
                            .and_then(|e| e.eval(&std::collections::HashMap::new()))
                    })
                {
                    return Some(y);
                }
                let src = format!("block([{var}: {}], {})", x, expr_v.to_maxima_string());
                if let Ok(stmt) = crate::eval::parse_stmt(&src)
                    && let Ok(val) = crate::eval::eval_stmt(env_c, &stmt)
                {
                    return val.as_f64().or_else(|| {
                        val.as_expr()
                            .and_then(|e| e.eval(&std::collections::HashMap::new()))
                    });
                }
                None
            };
            match name {
                "quad_qags" => {
                    if let [expr_v, var_v, a_v, b_v] = pos_args.as_slice()
                        && let (Some(var), Some(a), Some(b)) = (
                            var_v.as_symbol_name().map(str::to_string),
                            num_of(a_v),
                            num_of(b_v),
                        )
                    {
                        let mut env_c = env.clone();
                        let (val, err, neval, code) = crate::solve::roots_num::quad_qags_f64(
                            |x| eval_at_x(expr_v, &var, x, &mut env_c),
                            a,
                            b,
                            epsrel,
                            epsabs,
                            limit,
                        );
                        if val.is_finite() {
                            return Ok(mk_res(val, err, neval, code));
                        }
                    }
                    Ok(Value::Call(name.into(), make_opt_list(pos_args)))
                }
                "quad_qag" => {
                    if let [expr_v, var_v, a_v, b_v, key_v] = pos_args.as_slice()
                        && let (Some(var), Some(a), Some(b), Some(key)) = (
                            var_v.as_symbol_name().map(str::to_string),
                            num_of(a_v),
                            num_of(b_v),
                            key_v.as_i64(),
                        )
                    {
                        let mut env_c = env.clone();
                        let (val, err, neval, code) = crate::solve::roots_num::quad_qag_f64(
                            |x| eval_at_x(expr_v, &var, x, &mut env_c),
                            a,
                            b,
                            key as i32,
                            epsrel,
                            epsabs,
                            limit,
                        );
                        if val.is_finite() {
                            return Ok(mk_res(val, err, neval, code));
                        }
                    }
                    if pos_args.len() != 5 {
                        return Err(EvalError::Runtime(
                            "quad_qag expects 5 positional args".into(),
                        ));
                    }
                    Ok(Value::Call(name.into(), make_opt_list(pos_args)))
                }
                "quad_qagi" => {
                    if let [expr_v, var_v, a_v, b_v] = pos_args.as_slice()
                        && let Some(var) = var_v.as_symbol_name().map(str::to_string)
                    {
                        let bounds = if is_neg_inf(a_v) && is_pos_inf(b_v) {
                            Some(crate::solve::roots_num::QagiBounds::BothInf)
                        } else if is_neg_inf(a_v) {
                            num_of(b_v).map(crate::solve::roots_num::QagiBounds::FromNegInf)
                        } else if is_pos_inf(b_v) {
                            num_of(a_v).map(crate::solve::roots_num::QagiBounds::ToPosInf)
                        } else {
                            None
                        };
                        if let Some(bds) = bounds {
                            let mut env_c = env.clone();
                            let (val, err, neval, code) = crate::solve::roots_num::quad_qagi_f64(
                                |x| eval_at_x(expr_v, &var, x, &mut env_c),
                                bds,
                                epsrel,
                                epsabs,
                                limit,
                            );
                            if val.is_finite() {
                                return Ok(mk_res(val, err, neval, code));
                            }
                        }
                    }
                    Ok(Value::Call(name.into(), make_opt_list(pos_args)))
                }
                "quad_qawc" => {
                    if let [expr_v, var_v, c_v, a_v, b_v] = pos_args.as_slice()
                        && let (Some(var), Some(c), Some(a), Some(b)) = (
                            var_v.as_symbol_name().map(str::to_string),
                            num_of(c_v),
                            num_of(a_v),
                            num_of(b_v),
                        )
                    {
                        let mut env_c = env.clone();
                        let (val, err, neval, code) = crate::solve::roots_num::quad_qawc_f64(
                            |x| eval_at_x(expr_v, &var, x, &mut env_c),
                            c,
                            a,
                            b,
                            epsrel,
                            epsabs,
                            limit,
                        );
                        if val.is_finite() {
                            return Ok(mk_res(val, err, neval, code));
                        }
                    }
                    Ok(Value::Call(name.into(), make_opt_list(pos_args)))
                }
                "quad_qawo" => {
                    if let [expr_v, var_v, a_v, b_v, w_v, trig_v] = pos_args.as_slice()
                        && let (Some(var), Some(a), Some(b), Some(omega), Some(ts)) = (
                            var_v.as_symbol_name().map(str::to_string),
                            num_of(a_v),
                            num_of(b_v),
                            num_of(w_v),
                            trig_v.as_symbol_name(),
                        )
                    {
                        let is_sin = ts == "sin";
                        let mut env_c = env.clone();
                        let (val, err, neval, code) = crate::solve::roots_num::quad_qawo_f64(
                            |x| eval_at_x(expr_v, &var, x, &mut env_c),
                            a,
                            b,
                            omega,
                            is_sin,
                            epsrel,
                            epsabs,
                            limit,
                        );
                        if val.is_finite() {
                            return Ok(mk_res(val, err, neval, code));
                        }
                    }
                    Ok(Value::Call(name.into(), make_opt_list(pos_args)))
                }
                "quad_qawf" => {
                    if let [expr_v, var_v, a_v, w_v, trig_v] = pos_args.as_slice()
                        && let (Some(var), Some(a), Some(omega), Some(ts)) = (
                            var_v.as_symbol_name().map(str::to_string),
                            num_of(a_v),
                            num_of(w_v),
                            trig_v.as_symbol_name(),
                        )
                    {
                        let is_sin = ts == "sin";
                        let mut env_c = env.clone();
                        let (val, err, neval, code) = crate::solve::roots_num::quad_qawf_f64(
                            |x| eval_at_x(expr_v, &var, x, &mut env_c),
                            a,
                            omega,
                            is_sin,
                            epsabs,
                            limit,
                        );
                        if val.is_finite() {
                            return Ok(mk_res(val, err, neval, code));
                        }
                    }
                    Ok(Value::Call(name.into(), make_opt_list(pos_args)))
                }
                "quad_qaws" => {
                    if let [expr_v, var_v, a_v, b_v, al_v, be_v, wf_v] = pos_args.as_slice()
                        && let (Some(var), Some(a), Some(b), Some(alpha), Some(beta), Some(wf)) = (
                            var_v.as_symbol_name().map(str::to_string),
                            num_of(a_v),
                            num_of(b_v),
                            num_of(al_v),
                            num_of(be_v),
                            wf_v.as_i64(),
                        )
                    {
                        let mut env_c = env.clone();
                        let (val, err, neval, code) = crate::solve::roots_num::quad_qaws_f64(
                            |x| eval_at_x(expr_v, &var, x, &mut env_c),
                            a,
                            b,
                            alpha,
                            beta,
                            wf as i32,
                            epsrel,
                            epsabs,
                            limit,
                        );
                        if val.is_finite() {
                            return Ok(mk_res(val, err, neval, code));
                        }
                    }
                    Ok(Value::Call(name.into(), make_opt_list(pos_args)))
                }
                _ => Ok(Value::Call(name.into(), args)),
            }
        }
        "nfloat" => {
            fn eval_nfloat_val(
                env: &mut Env,
                v: &Value,
                substs: &[(Value, Value)],
                digits: usize,
            ) -> Value {
                match v {
                    Value::List(items) => Value::List(
                        items
                            .iter()
                            .map(|it| eval_nfloat_val(env, it, substs, digits))
                            .collect(),
                    ),
                    Value::Matrix(rows) => Value::Matrix(
                        rows.iter()
                            .map(|row| {
                                row.iter()
                                    .map(|it| eval_nfloat_val(env, it, substs, digits))
                                    .collect()
                            })
                            .collect(),
                    ),
                    Value::Rel(op, l, r) => Value::Rel(
                        *op,
                        Box::new(eval_nfloat_val(env, l, substs, digits)),
                        Box::new(eval_nfloat_val(env, r, substs, digits)),
                    ),
                    _ => {
                        let Some(mut e) = v.as_expr() else {
                            return v.clone();
                        };
                        e = env.resolve_expr(&e);
                        for (old_k, new_v) in substs {
                            if let (Some(ks), Some(ne)) = (old_k.as_symbol_name(), new_v.as_expr())
                            {
                                e = crate::transform::laplace::subst(&e, ks, &ne);
                            }
                        }
                        e = crate::simp::simp_with_ctx(&e, &env.simp_ctx());
                        #[cfg(feature = "complex")]
                        if let Expr::Call(n, cargs) = &e
                            && cargs.len() == 1
                            && matches!(n.as_str(), "conjugate" | "realpart" | "imagpart")
                        {
                            let (re, im) = crate::complex::rectform(&cargs[0]);
                            e = match n.as_str() {
                                "realpart" => re,
                                "imagpart" => im,
                                "conjugate" => Expr::sub(re, Expr::mul(im, Expr::i())),
                                _ => e,
                            };
                        }
                        #[cfg(feature = "bfloat")]
                        {
                            let max_p = match env.get_var("max_fpprec") {
                                Some(Value::Expr(me)) => crate::simp::as_const_rat(&me)
                                    .and_then(|r| {
                                        num_traits::ToPrimitive::to_usize(&r.to_integer())
                                    })
                                    .unwrap_or(1000),
                                _ => 1000,
                            };
                            let mut p = (digits + 16).max(32);
                            let mut last = crate::bfloat::bfloat(&e, Some(p));
                            while p < max_p {
                                if crate::cancel::is_cancelled() {
                                    break;
                                }
                                let next_p = (p * 2).min(max_p);
                                let next = crate::bfloat::bfloat(&e, Some(next_p));
                                let close = match (&last, &next) {
                                    (Expr::Bfloat(a), Expr::Bfloat(b)) => {
                                        let diff = a.sub(b).abs().to_f64();
                                        let scale = b.abs().to_f64().max(1.0);
                                        diff <= 10f64.powi(-(digits as i32)) * scale
                                    }
                                    _ => last == next,
                                };
                                last = next;
                                p = next_p;
                                if close {
                                    break;
                                }
                            }
                            if digits <= 16
                                && let Expr::Bfloat(bf) = &last
                            {
                                let fv = bf.to_f64();
                                if fv.is_finite() {
                                    return Value::Expr(Expr::constant(
                                        crate::rational::Rat::from_f64(fv),
                                    ));
                                }
                            }
                            if let Expr::Bfloat(bf) = last {
                                return Value::Expr(Expr::Bfloat(bf.with_prec(digits)));
                            }
                            Value::Expr(last)
                        }
                        #[cfg(not(feature = "bfloat"))]
                        {
                            if let Some(fv) = e.eval(&std::collections::HashMap::new()) {
                                Value::Expr(Expr::constant(crate::rational::Rat::from_f64(fv)))
                            } else {
                                Value::Expr(e)
                            }
                        }
                    }
                }
            }
            let Some(expr_v) = args.first() else {
                return Err(EvalError::Runtime("nfloat expects 1 to 3 args".into()));
            };
            let substs: Vec<(Value, Value)> = match args.get(1) {
                Some(Value::List(items)) => items
                    .iter()
                    .filter_map(|it| match it {
                        Value::Rel(RelOp::Eq, k, v) => {
                            Some((k.as_ref().clone(), v.as_ref().clone()))
                        }
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let digits = args
                .get(2)
                .and_then(Value::as_expr)
                .and_then(|e| crate::simp::as_const_rat(&e))
                .and_then(|r| num_traits::ToPrimitive::to_usize(&r.to_integer()))
                .unwrap_or_else(|| env.get_fpprec());
            Ok(eval_nfloat_val(env, expr_v, &substs, digits.max(1)))
        }
        "algsys" => {
            fn val_to_eq_expr(env: &Env, v: &Value) -> Option<Expr> {
                match v {
                    Value::Rel(RelOp::Eq, l, r) => {
                        let le = env.resolve_expr(&l.as_expr()?);
                        let re = env.resolve_expr(&r.as_expr()?);
                        Some(Expr::sub(le, re))
                    }
                    other => other.as_expr().map(|e| env.resolve_expr(&e)),
                }
            }
            let [Value::List(eq_items), Value::List(var_items)] = args.as_slice() else {
                return Ok(Value::Call("algsys".to_string(), args));
            };
            let eq_exprs: Vec<Expr> = eq_items
                .iter()
                .filter_map(|it| val_to_eq_expr(env, it))
                .collect();
            let var_names: Vec<String> = var_items
                .iter()
                .filter_map(|v| v.as_symbol_name().map(str::to_string))
                .collect();
            let var_refs: Vec<&str> = var_names.iter().map(String::as_str).collect();
            if eq_exprs.is_empty() || var_refs.is_empty() {
                return Ok(Value::List(vec![]));
            }
            let realonly = matches!(env.get_var("realonly"), Some(Value::Bool(true)));
            let polyfactor = matches!(env.get_var("polyfactor"), Some(Value::Bool(true)));
            let rnum_start = match env.get_var("%rnum") {
                Some(Value::Expr(e)) => crate::simp::as_const_rat(&e)
                    .and_then(|r| {
                        if r.is_integer() {
                            num_traits::ToPrimitive::to_usize(&r.to_integer())
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0),
                _ => 0,
            };
            let opts = crate::solve::AlgsysOptions {
                realonly,
                polyfactor,
                rnum_start,
                #[cfg(feature = "assume")]
                assumptions: Some(&env.assumptions),
                #[cfg(not(feature = "assume"))]
                _phantom: std::marker::PhantomData,
            };
            if let Some(res) = crate::solve::algsys_with_opts(&eq_exprs, &var_refs, &opts) {
                env.set_var("%rnum", Value::Expr(Expr::int(res.rnum_end as i64)));
                let mult_vals: Vec<Value> = res
                    .multiplicities
                    .iter()
                    .map(|&m| Value::Expr(Expr::int(m as i64)))
                    .collect();
                env.set_var("multiplicities", Value::List(mult_vals));
                let out = res
                    .solutions
                    .into_iter()
                    .map(|sol| {
                        let eqs = sol
                            .into_iter()
                            .map(|(v, val)| {
                                Value::Rel(
                                    RelOp::Eq,
                                    Box::new(Value::Symbol(v)),
                                    Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                        &val,
                                        &env.simp_ctx(),
                                    ))),
                                )
                            })
                            .collect();
                        Value::List(eqs)
                    })
                    .collect();
                return Ok(Value::List(out));
            }
            Ok(Value::List(vec![]))
        }
        "linsolve" | "tmlinsolve" => {
            fn val_to_eq_expr(env: &Env, v: &Value) -> Option<Expr> {
                match v {
                    Value::Rel(RelOp::Eq, l, r) => {
                        let le = env.resolve_expr(&l.as_expr()?);
                        let re = env.resolve_expr(&r.as_expr()?);
                        Some(Expr::sub(le, re))
                    }
                    other => other.as_expr().map(|e| env.resolve_expr(&e)),
                }
            }
            let (eq_items, var_items) = match args.as_slice() {
                [Value::List(es), Value::List(vs)] => (es.as_slice(), vs.as_slice()),
                [eq_single, Value::List(vs)] => (std::slice::from_ref(eq_single), vs.as_slice()),
                _ => return Ok(Value::Call(name.to_string(), args)),
            };
            let eq_exprs: Vec<Expr> = eq_items
                .iter()
                .filter_map(|it| val_to_eq_expr(env, it))
                .collect();
            let var_names: Vec<String> = var_items
                .iter()
                .filter_map(|v| v.as_symbol_name().map(str::to_string))
                .collect();
            let var_refs: Vec<&str> = var_names.iter().map(String::as_str).collect();
            let rnum_start = match env.get_var("%rnum") {
                Some(Value::Expr(e)) => crate::simp::as_const_rat(&e)
                    .and_then(|r| {
                        if r.is_integer() {
                            num_traits::ToPrimitive::to_usize(&r.to_integer())
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0),
                _ => 0,
            };
            if let Some((pairs, rnum_end)) =
                crate::solve::linsolve_with_opts(&eq_exprs, &var_refs, rnum_start)
            {
                env.set_var("%rnum", Value::Expr(Expr::int(rnum_end as i64)));
                let out = pairs
                    .into_iter()
                    .map(|(v, val)| {
                        Value::Rel(
                            RelOp::Eq,
                            Box::new(Value::Symbol(v)),
                            Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                &val,
                                &env.simp_ctx(),
                            ))),
                        )
                    })
                    .collect();
                return Ok(Value::List(out));
            }
            Ok(Value::List(vec![]))
        }
        "eliminate" => {
            fn val_to_eq_expr(env: &Env, v: &Value) -> Option<Expr> {
                match v {
                    Value::Rel(RelOp::Eq, l, r) => {
                        let le = env.resolve_expr(&l.as_expr()?);
                        let re = env.resolve_expr(&r.as_expr()?);
                        Some(Expr::sub(le, re))
                    }
                    other => other.as_expr().map(|e| env.resolve_expr(&e)),
                }
            }
            let [Value::List(eq_items), Value::List(var_items)] = args.as_slice() else {
                return Ok(Value::Call("eliminate".to_string(), args));
            };
            let eq_exprs: Vec<Expr> = eq_items
                .iter()
                .filter_map(|it| val_to_eq_expr(env, it))
                .collect();
            let elim_vars: Vec<String> = var_items
                .iter()
                .filter_map(|v| v.as_symbol_name().map(str::to_string))
                .collect();
            let kept = crate::solve::grobner::eliminate(&eq_exprs, &elim_vars);
            Ok(Value::List(kept.into_iter().map(Value::Expr).collect()))
        }
        "coefmatrix" | "augcoefmatrix" => match args.as_slice() {
            [Value::List(eqs), Value::List(vars)] => {
                let is_aug = name == "augcoefmatrix";
                let var_names: Option<Vec<String>> = vars
                    .iter()
                    .map(|v| v.as_symbol_name().map(str::to_string))
                    .collect();
                let Some(var_names) = var_names else {
                    return Ok(Value::Call(name.into(), args));
                };
                let mut rows = Vec::with_capacity(eqs.len());
                for eq in eqs {
                    let e = match eq {
                        Value::Rel(RelOp::Eq, l, r) => match (l.as_expr(), r.as_expr()) {
                            (Some(le), Some(re)) => {
                                Expr::sub(env.resolve_expr(&le), env.resolve_expr(&re))
                            }
                            _ => return Ok(Value::Call(name.into(), args)),
                        },
                        other => match other.as_expr() {
                            Some(e) => env.resolve_expr(&e),
                            None => return Ok(Value::Call(name.into(), args)),
                        },
                    };
                    let e_exp = crate::poly::expand(&e);
                    let mut row = Vec::with_capacity(var_names.len() + usize::from(is_aug));
                    let mut rem = e_exp.clone();
                    for v in &var_names {
                        let c = crate::simp::simp_with_ctx(
                            &crate::diff::differentiate(&e_exp, v),
                            &env.simp_ctx(),
                        );
                        rem = crate::transform::laplace::subst(&rem, v, &Expr::int(0));
                        row.push(Value::Expr(c));
                    }
                    if is_aug {
                        row.push(Value::Expr(crate::simp::simp_with_ctx(
                            &rem,
                            &env.simp_ctx(),
                        )));
                    }
                    rows.push(row);
                }
                Ok(Value::Matrix(rows))
            }
            _ => Err(EvalError::Runtime(format!("{name} expects 2 list args"))),
        },
        "solve" => {
            fn value_to_eq_expr(env: &Env, v: &Value) -> Option<Expr> {
                match v {
                    Value::Rel(RelOp::Eq, l, r) => {
                        let le = env.resolve_expr(&l.as_expr()?);
                        let re = env.resolve_expr(&r.as_expr()?);
                        Some(Expr::sub(le, re))
                    }
                    other => other.as_expr().map(|e| env.resolve_expr(&e)),
                }
            }
            fn flatten_mul_solve(e: &Expr, out: &mut Vec<Expr>) {
                match e {
                    Expr::Mul(a, b) => {
                        flatten_mul_solve(a, out);
                        flatten_mul_solve(b, out);
                    }
                    _ => out.push(e.clone()),
                }
            }
            fn replace_subexpr(e: &Expr, target: &Expr, rep: &Expr) -> Expr {
                if e == target {
                    return rep.clone();
                }
                match e {
                    Expr::Neg(a) => Expr::neg(replace_subexpr(a, target, rep)),
                    Expr::Add(a, b) => Expr::add(
                        replace_subexpr(a, target, rep),
                        replace_subexpr(b, target, rep),
                    ),
                    Expr::Sub(a, b) => Expr::sub(
                        replace_subexpr(a, target, rep),
                        replace_subexpr(b, target, rep),
                    ),
                    Expr::Mul(a, b) => Expr::mul(
                        replace_subexpr(a, target, rep),
                        replace_subexpr(b, target, rep),
                    ),
                    Expr::Div(a, b) => Expr::div(
                        replace_subexpr(a, target, rep),
                        replace_subexpr(b, target, rep),
                    ),
                    Expr::Pow(a, b) => Expr::pow(
                        replace_subexpr(a, target, rep),
                        replace_subexpr(b, target, rep),
                    ),
                    Expr::Sin(a) => Expr::sin(replace_subexpr(a, target, rep)),
                    Expr::Cos(a) => Expr::cos(replace_subexpr(a, target, rep)),
                    Expr::Tan(a) => Expr::tan(replace_subexpr(a, target, rep)),
                    Expr::Exp(a) => Expr::exp(replace_subexpr(a, target, rep)),
                    Expr::Ln(a) => Expr::ln(replace_subexpr(a, target, rep)),
                    Expr::Sqrt(a) => Expr::sqrt(replace_subexpr(a, target, rep)),
                    Expr::Call(n, cargs) => Expr::Call(
                        n.clone(),
                        cargs
                            .iter()
                            .map(|a| replace_subexpr(a, target, rep))
                            .collect(),
                    ),
                    _ => e.clone(),
                }
            }
            match args.as_slice() {
                [eq_v] | [eq_v, _] => {
                    if let Value::List(eq_items) = eq_v {
                        let eq_exprs: Vec<Expr> = eq_items
                            .iter()
                            .filter_map(|it| value_to_eq_expr(env, it))
                            .collect();
                        let mut var_names: Vec<String> = if let Some(Value::List(vs)) = args.get(1)
                        {
                            let mut seen = Vec::new();
                            for v in vs {
                                if let Some(s) = v.as_symbol_name()
                                    && !seen.iter().any(|x: &String| x == s)
                                {
                                    seen.push(s.to_string());
                                }
                            }
                            seen
                        } else {
                            let mut set = std::collections::BTreeSet::new();
                            for e in &eq_exprs {
                                for v in e.variables() {
                                    set.insert(v);
                                }
                            }
                            set.into_iter().collect()
                        };
                        if var_names.len() == 1 && eq_exprs.len() == 1 {
                            let v = var_names.remove(0);
                            let sols = crate::solve::solve(&eq_exprs[0], &v);
                            let out = sols
                                .into_vec()
                                .into_iter()
                                .map(|root| {
                                    Value::Rel(
                                        RelOp::Eq,
                                        Box::new(Value::Symbol(v.clone())),
                                        Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                            &root,
                                            &env.simp_ctx(),
                                        ))),
                                    )
                                })
                                .collect();
                            return Ok(Value::List(out));
                        }
                        let var_refs: Vec<&str> = var_names.iter().map(String::as_str).collect();
                        if !eq_exprs.is_empty() && !var_refs.is_empty() {
                            if let Some(sols) = crate::solve::algsys(&eq_exprs, &var_refs) {
                                let out = sols
                                    .into_iter()
                                    .map(|sol| {
                                        let eqs = sol
                                            .into_iter()
                                            .map(|(v, val)| {
                                                Value::Rel(
                                                    RelOp::Eq,
                                                    Box::new(Value::Symbol(v)),
                                                    Box::new(Value::Expr(
                                                        crate::simp::simp_with_ctx(
                                                            &val,
                                                            &env.simp_ctx(),
                                                        ),
                                                    )),
                                                )
                                            })
                                            .collect();
                                        Value::List(eqs)
                                    })
                                    .collect();
                                return Ok(Value::List(out));
                            }
                            return Ok(Value::List(vec![]));
                        }
                        return Ok(Value::Call("solve".to_string(), args));
                    }
                    let Some(eq_expr) = value_to_eq_expr(env, eq_v) else {
                        return Ok(Value::Call("solve".to_string(), args));
                    };
                    // Handle non-symbol solve target like `solve(5^f(x) = 125, f(x))` (#37).
                    if let Some(target_v) = args.get(1)
                        && let Value::Call(_, _) = target_v
                        && let Some(target_e) = target_v.as_expr().map(|e| env.resolve_expr(&e))
                    {
                        let tmp = "__solve_target__";
                        let rewritten = replace_subexpr(&eq_expr, &target_e, &Expr::var(tmp));
                        let sols = crate::solve::solve(&rewritten, tmp);
                        let out = sols
                            .into_vec()
                            .into_iter()
                            .map(|root| {
                                Value::Rel(
                                    RelOp::Eq,
                                    Box::new(Value::Expr(target_e.clone())),
                                    Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                        &root,
                                        &env.simp_ctx(),
                                    ))),
                                )
                            })
                            .collect();
                        return Ok(Value::List(out));
                    }
                    let var_owned: Option<String> = if let Some(vv) = args.get(1) {
                        vv.as_symbol_name().map(str::to_string)
                    } else {
                        let vars = eq_expr.variables();
                        if vars.len() == 1 {
                            Some(vars[0].clone())
                        } else {
                            None
                        }
                    };
                    let Some(var) = var_owned else {
                        return Ok(Value::Call("solve".to_string(), args));
                    };
                    // Handle factored products containing non-var factors like
                    // `solve(asin(cos(3*x))*(f(x)-1), x)` (#36).
                    fn has_uninterpreted_call(e: &Expr) -> bool {
                        match e {
                            Expr::Call(n, _) => !matches!(
                                n.as_str(),
                                "sin"
                                    | "cos"
                                    | "tan"
                                    | "asin"
                                    | "acos"
                                    | "atan"
                                    | "exp"
                                    | "log"
                                    | "ln"
                                    | "sqrt"
                                    | "sinh"
                                    | "cosh"
                                    | "tanh"
                            ),
                            Expr::Add(a, b)
                            | Expr::Sub(a, b)
                            | Expr::Mul(a, b)
                            | Expr::Div(a, b)
                            | Expr::Pow(a, b) => {
                                has_uninterpreted_call(a) || has_uninterpreted_call(b)
                            }
                            Expr::Neg(a) => has_uninterpreted_call(a),
                            _ => false,
                        }
                    }
                    let mut factors = Vec::new();
                    flatten_mul_solve(&eq_expr, &mut factors);
                    if factors.len() >= 2
                        && factors.iter().any(|f| {
                            has_uninterpreted_call(f)
                                && matches!(f, Expr::Sub(_, _) | Expr::Add(_, _))
                        })
                    {
                        let mut out = Vec::new();
                        for f in factors {
                            if !has_uninterpreted_call(&f)
                                && f.variables().iter().any(|v| v == &var)
                            {
                                for root in crate::solve::solve(&f, &var).into_vec() {
                                    out.push(Value::Rel(
                                        RelOp::Eq,
                                        Box::new(Value::Symbol(var.clone())),
                                        Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                            &root,
                                            &env.simp_ctx(),
                                        ))),
                                    ));
                                }
                            } else if let Expr::Sub(a, b) = &f {
                                out.push(Value::Rel(
                                    RelOp::Eq,
                                    Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                        a,
                                        &env.simp_ctx(),
                                    ))),
                                    Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                        b,
                                        &env.simp_ctx(),
                                    ))),
                                ));
                            } else if let Expr::Add(a, b) = &f {
                                out.push(Value::Rel(
                                    RelOp::Eq,
                                    Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                        a,
                                        &env.simp_ctx(),
                                    ))),
                                    Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                        &Expr::neg(b.as_ref().clone()),
                                        &env.simp_ctx(),
                                    ))),
                                ));
                            }
                        }
                        if !out.is_empty() {
                            return Ok(Value::List(out));
                        }
                    }
                    let sols = crate::solve::solve(&eq_expr, &var);
                    let out = sols
                        .into_vec()
                        .into_iter()
                        .map(|root| {
                            Value::Rel(
                                RelOp::Eq,
                                Box::new(Value::Symbol(var.clone())),
                                Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                    &root,
                                    &env.simp_ctx(),
                                ))),
                            )
                        })
                        .collect();
                    Ok(Value::List(out))
                }
                _ => Err(EvalError::Runtime("solve expects 1 or 2 args".into())),
            }
        }
        "tellrat" => {
            if args.is_empty() {
                let items = env
                    .tellrat
                    .rules
                    .values()
                    .map(|p| Value::Expr(p.to_expr()))
                    .collect();
                return Ok(Value::List(items));
            }
            for a in &args {
                if let Some(e) = a.as_expr() {
                    let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    if let Ok(p) = crate::poly::Poly::from_expr(&e)
                        && let Some(var) = p.vars().first()
                    {
                        let _ = env.tellrat.add_poly(var, p.clone());
                    }
                }
            }
            let items = env
                .tellrat
                .rules
                .values()
                .map(|p| Value::Expr(p.to_expr()))
                .collect();
            Ok(Value::List(items))
        }
        "untellrat" => {
            if args.is_empty() {
                env.tellrat.clear();
            } else {
                for a in &args {
                    if let Some(s) = a.as_symbol_name() {
                        env.tellrat.remove(s);
                    }
                }
            }
            let items = env
                .tellrat
                .rules
                .values()
                .map(|p| Value::Expr(p.to_expr()))
                .collect();
            Ok(Value::List(items))
        }
        "ratsubst" => match args.as_slice() {
            [new_v, old_v, target] => {
                fn apply_ratsubst(
                    env: &Env,
                    new_v: &Value,
                    old_v: &Value,
                    target: &Value,
                ) -> Value {
                    if env.listarith
                        && let Value::List(items) = target
                    {
                        return Value::List(
                            items
                                .iter()
                                .map(|it| apply_ratsubst(env, new_v, old_v, it))
                                .collect(),
                        );
                    }
                    let sub = subst_value(new_v, old_v, target);
                    fn resimp_minmax(e: Expr) -> Expr {
                        match e {
                            Expr::Neg(a) => Expr::neg(resimp_minmax(*a)),
                            Expr::Add(a, b) => Expr::add(resimp_minmax(*a), resimp_minmax(*b)),
                            Expr::Sub(a, b) => Expr::sub(resimp_minmax(*a), resimp_minmax(*b)),
                            Expr::Mul(a, b) => Expr::mul(resimp_minmax(*a), resimp_minmax(*b)),
                            Expr::Div(a, b) => Expr::div(resimp_minmax(*a), resimp_minmax(*b)),
                            Expr::Pow(a, b) => Expr::pow(resimp_minmax(*a), resimp_minmax(*b)),
                            Expr::Call(name, items) if name == "min" || name == "max" => {
                                let mapped: Vec<Expr> =
                                    items.into_iter().map(resimp_minmax).collect();
                                let simp = if name == "min" {
                                    crate::simp::power::simp_min(&mapped)
                                } else {
                                    crate::simp::power::simp_max(&mapped)
                                };
                                simp.unwrap_or_else(|| Expr::Call(name, mapped))
                            }
                            Expr::Call(name, items) => {
                                Expr::Call(name, items.into_iter().map(resimp_minmax).collect())
                            }
                            other => other,
                        }
                    }
                    if let Some(e) = sub.as_expr() {
                        let e = resimp_minmax(e);
                        let s = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                        let s = resimp_minmax(s);
                        Value::Expr(crate::poly::ratsimp(&s).unwrap_or(s))
                    } else {
                        sub
                    }
                }
                Ok(apply_ratsubst(env, new_v, old_v, target))
            }
            _ => Err(EvalError::Runtime("ratsubst expects 3 args".into())),
        },
        "taylor" => {
            #[derive(Clone)]
            struct TaylorSpec {
                vars: Vec<String>,
                centers: Vec<Expr>,
                orders: Vec<Value>,
                asymp: bool,
                grouped: bool,
            }
            fn parse_taylor_specs(rest: &[Value]) -> Option<Vec<TaylorSpec>> {
                let mut specs = Vec::new();
                let mut i = 0;
                while i < rest.len() {
                    if let Value::List(list_items) = &rest[i] {
                        // Either `[x, x0, n]` / `[x, x0, n, 'asymp]` OR `[x, y], pt, ord`
                        let all_syms = list_items.iter().all(|v| v.as_symbol_name().is_some());
                        if !all_syms && (list_items.len() == 3 || list_items.len() == 4) {
                            let v = list_items[0].as_symbol_name()?.to_string();
                            let pt = list_items[1].as_expr()?;
                            let ord = list_items[2].clone();
                            let asymp = list_items
                                .get(3)
                                .and_then(Value::as_symbol_name)
                                .is_some_and(|s| s == "asymp");
                            specs.push(TaylorSpec {
                                vars: vec![v],
                                centers: vec![pt],
                                orders: vec![ord],
                                asymp,
                                grouped: false,
                            });
                            i += 1;
                            continue;
                        }
                        if all_syms && i + 2 < rest.len() {
                            let vars: Vec<String> = list_items
                                .iter()
                                .filter_map(|v| v.as_symbol_name().map(str::to_string))
                                .collect();
                            let centers: Vec<Expr> = match &rest[i + 1] {
                                Value::List(ps) => {
                                    let opt: Option<Vec<Expr>> =
                                        ps.iter().map(Value::as_expr).collect();
                                    opt?
                                }
                                other => vec![other.as_expr()?; vars.len()],
                            };
                            let orders: Vec<Value> = match &rest[i + 2] {
                                Value::List(os) => os.clone(),
                                other => vec![other.clone(); vars.len()],
                            };
                            specs.push(TaylorSpec {
                                vars,
                                centers,
                                orders,
                                asymp: false,
                                grouped: list_items.len() > 1,
                            });
                            i += 3;
                            continue;
                        }
                        return None;
                    }
                    if i + 2 < rest.len() {
                        let v = rest[i].as_symbol_name()?.to_string();
                        let pt = rest[i + 1].as_expr()?;
                        let ord = rest[i + 2].clone();
                        specs.push(TaylorSpec {
                            vars: vec![v],
                            centers: vec![pt],
                            orders: vec![ord],
                            asymp: false,
                            grouped: false,
                        });
                        i += 3;
                    } else {
                        return None;
                    }
                }
                if specs.is_empty() { None } else { Some(specs) }
            }
            fn spec_to_info_items(spec: &TaylorSpec) -> Vec<Value> {
                if spec.grouped {
                    let vs = Value::List(spec.vars.iter().cloned().map(Value::Symbol).collect());
                    let cs = Value::List(spec.centers.iter().cloned().map(Value::Expr).collect());
                    let os = Value::List(spec.orders.clone());
                    vec![vs, cs, os]
                } else {
                    let mut entry = vec![
                        Value::Symbol(spec.vars[0].clone()),
                        Value::Expr(spec.centers[0].clone()),
                        spec.orders[0].clone(),
                    ];
                    if spec.asymp {
                        entry.push(Value::Symbol("asymp".into()));
                    }
                    vec![Value::List(entry)]
                }
            }
            if args.len() < 2 {
                return Ok(Value::Call("taylor".into(), args));
            }
            let expr_v = &args[0];
            if env.listarith
                && let Value::List(items) = expr_v
            {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    let mut sub = vec![it.clone()];
                    sub.extend_from_slice(&args[1..]);
                    out.push(call_builtin(env, "taylor", sub)?);
                }
                return Ok(Value::List(out));
            }
            let Some(specs) = parse_taylor_specs(&args[1..]) else {
                // Handle `taylor(x[2], x[1], 0, 2)` constant subscripted expr
                if args.len() == 4
                    && let Value::SubscriptedFn(ref fn_name, ref fn_args) = args[0]
                    && let Value::SubscriptedFn(ref v_name, ref v_args) = args[1]
                    && (fn_name != v_name || fn_args != v_args)
                {
                    return Ok(args[0].clone());
                }
                return Ok(Value::Call("taylor".into(), args));
            };
            let existing_info = match expr_v {
                Value::Taylor(_, info) => (**info).clone(),
                _ => Vec::new(),
            };
            let Some(e) = expr_v.as_expr() else {
                return Ok(Value::Call("taylor".into(), args));
            };
            let mut cur = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
            let mut info_entries: Vec<Value> = Vec::new();
            for spec in &specs {
                info_entries.extend(spec_to_info_items(spec));
                for ((v, pt), ord_v) in spec
                    .vars
                    .iter()
                    .zip(spec.centers.iter())
                    .zip(spec.orders.iter())
                {
                    let pt_r = env.resolve_expr(pt);
                    // Handle order `inf` (keep exact polynomial/expression unchanged)
                    if ord_v.as_symbol_name() == Some("inf") {
                        continue;
                    }
                    let Some(ord_i) = ord_v.as_i64() else {
                        return Ok(Value::Call("taylor".into(), args));
                    };
                    if ord_i < 0 {
                        return Ok(Value::Call("taylor".into(), args));
                    }
                    let expanded = if spec.asymp {
                        crate::series::puiseux::puiseux_expand(&cur, v, &pt_r, ord_i, true)
                    } else {
                        crate::series::taylor(&cur, v, &pt_r, ord_i)
                    };
                    let Some(next) = expanded else {
                        return Ok(Value::Call("taylor".into(), args));
                    };
                    cur = crate::simp::simp_with_ctx(&next, &env.simp_ctx());
                }
            }
            // Match Maxima `taylorinfo(taylor(taylor(x, x, a, 7), y, b, 9))` -> `[[y, b, 9], [x, a, 7]]`
            info_entries.extend(existing_info);
            Ok(Value::Taylor(Box::new(cur), Box::new(info_entries)))
        }
        "taylorinfo" => match args.as_slice() {
            [Value::Taylor(_, info)] => Ok(Value::List((**info).clone())),
            [_] => Ok(Value::Bool(false)),
            _ => Err(EvalError::Runtime("taylorinfo expects 1 arg".into())),
        },
        "taylorp" => match args.as_slice() {
            [Value::Taylor(_, _)] => Ok(Value::Bool(true)),
            [_] => Ok(Value::Bool(false)),
            _ => Err(EvalError::Runtime("taylorp expects 1 arg".into())),
        },
        "taytorat" | "trunc" => match args.as_slice() {
            [Value::Taylor(e, _)] => Ok(Value::Expr((**e).clone())),
            [v] => Ok(v.clone()),
            _ => Err(EvalError::Runtime(format!("{name} expects 1 arg"))),
        },
        "pade" => match args.as_slice() {
            [ser_v, m_v, n_v] => {
                let (Some(m), Some(n)) = (m_v.as_i64(), n_v.as_i64()) else {
                    return Ok(Value::Call("pade".into(), args));
                };
                if m < 0 || n < 0 {
                    return Ok(Value::List(vec![]));
                }
                let (expr, var, center, ord) = match ser_v {
                    Value::Taylor(e, info) => {
                        let first = info.first().and_then(|v| match v {
                            Value::List(xs) if xs.len() >= 3 => Some((
                                xs[0].as_symbol_name()?.to_string(),
                                xs[1].as_expr()?,
                                xs[2].as_i64()?,
                            )),
                            _ => None,
                        });
                        match first {
                            Some((v, c, o)) => ((**e).clone(), v, c, o),
                            None => return Ok(Value::Call("pade".into(), args)),
                        }
                    }
                    _ => match ser_v.as_expr() {
                        Some(e) => {
                            let vs = e.variables();
                            let v = vs.first().cloned().unwrap_or_else(|| "x".to_string());
                            (e, v, Expr::int(0), m + n)
                        }
                        None => return Ok(Value::Call("pade".into(), args)),
                    },
                };
                let max_ord = ord.max(m + n);
                let Some(s) = crate::series::series_expand(&expr, &var, &center, max_ord) else {
                    return Ok(Value::List(vec![]));
                };
                match crate::series::pade::pade(&s, m as usize, n as usize) {
                    Some(pq) => Ok(Value::List(vec![Value::Expr(pq)])),
                    None => Ok(Value::List(vec![])),
                }
            }
            _ => Err(EvalError::Runtime("pade expects 3 args".into())),
        },
        "powerseries" => match args.as_slice() {
            [expr_v, var_v, pt_v] => {
                // Reject numeric or string expansion variables (rtest_powerseries #4, #5)
                if matches!(var_v, Value::Str(_) | Value::Bool(_))
                    || matches!(var_v, Value::Expr(Expr::Const(_)))
                {
                    return Err(EvalError::Runtime(
                        "powerseries: second argument must be a variable".into(),
                    ));
                }
                if let Value::List(items) = expr_v {
                    let mut out = Vec::with_capacity(items.len());
                    for it in items {
                        if let (Some(ie), Some(ve), Some(pe)) =
                            (it.as_expr(), var_v.as_expr(), pt_v.as_expr())
                            && let Some(ps) =
                                crate::series::powerseries::powerseries(&ie, &ve, &pe, "i")
                        {
                            out.push(Value::Expr(ps));
                        } else {
                            out.push(Value::Call(
                                "powerseries".into(),
                                vec![it.clone(), var_v.clone(), pt_v.clone()],
                            ));
                        }
                    }
                    return Ok(Value::List(out));
                }
                let (Some(e), Some(ve), Some(pe)) =
                    (expr_v.as_expr(), var_v.as_expr(), pt_v.as_expr())
                else {
                    return Ok(Value::Call("powerseries".into(), args));
                };
                let idx = match env.get_var("gensumnum") {
                    Some(Value::Bool(false)) => "i".to_string(),
                    Some(v) if v.as_i64().is_some() => {
                        let k = v.as_i64().unwrap_or(0) + 1;
                        env.set_var("gensumnum", Value::int(k));
                        format!("i{k}")
                    }
                    _ => "i".to_string(),
                };
                let mut er = env.resolve_expr(&e);
                let pr = env.resolve_expr(&pe);
                // Apply `equal(z, 0)` assumptions (rtest_powerseries #19–#21)
                for fact in env.assumptions.facts() {
                    if let Fact::Rel(lhs, Comparison::Equal, rhs) = fact
                        && rhs.is_zero()
                        && let Expr::Var(vn) = lhs
                        && ve != Expr::var(vn)
                    {
                        er = crate::maxima_ops::subst_expr(&Expr::int(0), vn, &er);
                    }
                }
                er = crate::simp::simp_with_ctx(&er, &env.simp_ctx());
                if let Some(ps) = crate::series::powerseries::powerseries(&er, &ve, &pr, &idx) {
                    return Ok(Value::Expr(ps));
                }
                Ok(Value::Call("powerseries".into(), args))
            }
            _ => Err(EvalError::Runtime("powerseries expects 3 args".into())),
        },
        "nusum" => match args.as_slice() {
            [body_v, var_v, lo_v, hi_v] => {
                if let (Some(be), Some(var), Some(le), Some(he)) = (
                    body_v.as_expr(),
                    var_v.as_symbol_name(),
                    lo_v.as_expr(),
                    hi_v.as_expr(),
                ) && let Some(res) = crate::sum::gosper::nusum(
                    &env.resolve_expr(&be),
                    var,
                    &env.resolve_expr(&le),
                    &env.resolve_expr(&he),
                ) {
                    return Ok(Value::Expr(res));
                }
                Ok(Value::Call("sum".into(), args))
            }
            _ => Err(EvalError::Runtime("nusum expects 4 args".into())),
        },
        "sumcontract" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(crate::sum::sumcontract(&env.resolve_expr(&e))))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("sumcontract expects 1 arg".into())),
        },
        "intosum" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(crate::sum::intosum(&env.resolve_expr(&e))))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("intosum expects 1 arg".into())),
        },
        "polarform" => {
            fn apply_polar(env: &Env, v: &Value) -> Value {
                if env.listarith
                    && let Value::List(items) = v
                {
                    return Value::List(items.iter().map(|it| apply_polar(env, it)).collect());
                }
                if let Some(e) = v.as_expr() {
                    Value::Expr(crate::complex::polarform_expr(&env.resolve_expr(&e)))
                } else {
                    Value::Call("polarform".into(), vec![v.clone()])
                }
            }
            match args.as_slice() {
                [v] => Ok(apply_polar(env, v)),
                _ => Err(EvalError::Runtime("polarform expects 1 arg".into())),
            }
        }
        #[cfg(feature = "bfloat")]
        "bfloat" => {
            fn apply_bfloat(env: &Env, prec: Option<usize>, v: &Value) -> Value {
                if env.listarith
                    && let Value::List(items) = v
                {
                    return Value::List(
                        items.iter().map(|it| apply_bfloat(env, prec, it)).collect(),
                    );
                }
                if let Some(e) = v.as_expr() {
                    let resolved = env.resolve_expr(&e);
                    Value::Expr(crate::bfloat::bfloat(&resolved, prec))
                } else {
                    Value::Call("bfloat".into(), vec![v.clone()])
                }
            }
            let prec = env
                .get_var("fpprec")
                .and_then(|v| v.as_i64())
                .filter(|&n| n > 0)
                .map(|n| n as usize);
            match args.as_slice() {
                [v] => Ok(apply_bfloat(env, prec, v)),
                _ => Err(EvalError::Runtime("bfloat expects 1 arg".into())),
            }
        }
        "ode2" => match args.as_slice() {
            [ode_v, y_v, x_v] => {
                fn normalize_diff_calls(e: &Expr, y_call: Option<&(String, String)>) -> Expr {
                    if let Some((f_name, f_arg)) = y_call
                        && let Expr::Call(n, cargs) = e
                        && n == f_name
                        && cargs.len() == 1
                        && matches!(&cargs[0], Expr::Var(v) if v == f_arg)
                    {
                        return Expr::var("__ode_y");
                    }
                    match e {
                        Expr::Call(n, cargs)
                            if n == "diff" && (cargs.len() == 2 || cargs.len() == 3) =>
                        {
                            let inner = normalize_diff_calls(&cargs[0], y_call);
                            let dv = cargs[1].clone();
                            let ord = if cargs.len() == 3 {
                                crate::simp::as_const_rat(&cargs[2])
                                    .and_then(|r| {
                                        if r.is_integer() {
                                            num_traits::ToPrimitive::to_usize(&r.to_integer())
                                        } else {
                                            None
                                        }
                                    })
                                    .unwrap_or(1)
                            } else {
                                1
                            };
                            let mut cur = inner;
                            for _ in 0..ord.min(4) {
                                cur = Expr::derivative(cur, dv.clone());
                            }
                            cur
                        }
                        Expr::Derivative(a, b) => {
                            Expr::derivative(normalize_diff_calls(a, y_call), b.as_ref().clone())
                        }
                        Expr::Neg(a) => Expr::neg(normalize_diff_calls(a, y_call)),
                        Expr::Add(a, b) => Expr::add(
                            normalize_diff_calls(a, y_call),
                            normalize_diff_calls(b, y_call),
                        ),
                        Expr::Sub(a, b) => Expr::sub(
                            normalize_diff_calls(a, y_call),
                            normalize_diff_calls(b, y_call),
                        ),
                        Expr::Mul(a, b) => Expr::mul(
                            normalize_diff_calls(a, y_call),
                            normalize_diff_calls(b, y_call),
                        ),
                        Expr::Div(a, b) => Expr::div(
                            normalize_diff_calls(a, y_call),
                            normalize_diff_calls(b, y_call),
                        ),
                        Expr::Pow(a, b) => Expr::pow(
                            normalize_diff_calls(a, y_call),
                            normalize_diff_calls(b, y_call),
                        ),
                        _ => e.clone(),
                    }
                }
                let Some(x_var) = x_v.as_symbol_name().map(str::to_string) else {
                    return Ok(Value::Call("ode2".into(), args));
                };
                let (y_name, y_call_info, y_lhs_expr): (String, Option<(String, String)>, Expr) =
                    match y_v {
                        Value::Symbol(s) => (s.clone(), None, Expr::var(s)),
                        Value::Call(f, cargs) if cargs.len() == 1 => {
                            let arg_s = cargs[0].as_symbol_name().unwrap_or(&x_var).to_string();
                            (
                                "__ode_y".to_string(),
                                Some((f.clone(), arg_s.clone())),
                                Expr::Call(f.clone(), vec![Expr::var(&arg_s)]),
                            )
                        }
                        _ => return Ok(Value::Call("ode2".into(), args)),
                    };
                let ode_expr = match ode_v {
                    Value::Rel(RelOp::Eq, l, r) | Value::Eq(l, r) => {
                        match (l.as_expr(), r.as_expr()) {
                            (Some(le), Some(re)) => {
                                let le_r = env.resolve_expr(&le);
                                let re_r = env.resolve_expr(&re);
                                if re_r.is_zero() {
                                    le_r
                                } else if le_r.is_zero() {
                                    Expr::neg(re_r)
                                } else {
                                    Expr::sub(le_r, re_r)
                                }
                            }
                            _ => return Ok(Value::Call("ode2".into(), args)),
                        }
                    }
                    other => match other.as_expr() {
                        Some(e) => env.resolve_expr(&e),
                        None => return Ok(Value::Call("ode2".into(), args)),
                    },
                };
                let norm_ode = normalize_diff_calls(&ode_expr, y_call_info.as_ref());
                #[cfg(feature = "assume")]
                let sol_opt = crate::solve::ode2_with_assumptions(
                    &norm_ode,
                    &y_name,
                    &x_var,
                    Some(&env.assumptions),
                );
                #[cfg(not(feature = "assume"))]
                let sol_opt = crate::solve::ode2(&norm_ode, &y_name, &x_var);
                match sol_opt {
                    Some(sol) => {
                        let mapped_intfactor;
                        let mapped_yp;
                        let mapped_idx;
                        let mapped_sol;
                        let mapped_rhs;
                        {
                            let simp_ctx = env.simp_ctx();
                            let map_consts = |mut e: Expr| -> Expr {
                                if sol.constants.len() == 1 {
                                    e = crate::transform::laplace::subst(
                                        &e,
                                        "_C1",
                                        &Expr::var("%c"),
                                    );
                                } else {
                                    e = crate::transform::laplace::subst(
                                        &e,
                                        "_C1",
                                        &Expr::var("%k1"),
                                    );
                                    e = crate::transform::laplace::subst(
                                        &e,
                                        "_C2",
                                        &Expr::var("%k2"),
                                    );
                                }
                                if y_call_info.is_some() {
                                    e = crate::transform::laplace::subst(
                                        &e,
                                        "__ode_y",
                                        &y_lhs_expr,
                                    );
                                }
                                crate::simp::simp_with_ctx(&e, &simp_ctx)
                            };
                            mapped_intfactor = sol.intfactor.map(map_consts);
                            mapped_yp = sol.yp.map(map_consts);
                            mapped_idx = sol.odeindex.map(map_consts);
                            mapped_sol = map_consts(sol.solution);
                            mapped_rhs = sol.rhs.map(map_consts);
                        }
                        env.set_var("method", Value::Symbol(sol.method.to_string()));
                        if let Some(mu) = mapped_intfactor {
                            env.set_var("intfactor", Value::Expr(mu));
                        }
                        if let Some(yp) = mapped_yp {
                            env.set_var("yp", Value::Expr(yp));
                        }
                        if let Some(idx) = mapped_idx {
                            env.set_var("odeindex", Value::Expr(idx));
                        }
                        match mapped_rhs {
                            Some(rhs) => Ok(Value::Rel(
                                RelOp::Eq,
                                Box::new(Value::Expr(mapped_sol)),
                                Box::new(Value::Expr(rhs)),
                            )),
                            None => Ok(Value::Rel(
                                RelOp::Eq,
                                Box::new(Value::Expr(y_lhs_expr)),
                                Box::new(Value::Expr(mapped_sol)),
                            )),
                        }
                    }
                    None => Ok(Value::Bool(false)),
                }
            }
            _ => Err(EvalError::Runtime("ode2 expects 3 args".into())),
        },
        "ic1" => match args.as_slice() {
            [sol_v, x_eq, y_eq] => {
                #[cfg(feature = "transform")]
                {
                    let (
                        Value::Rel(RelOp::Eq, sl, sr),
                        Value::Rel(RelOp::Eq, xv, x0v),
                        Value::Rel(RelOp::Eq, yv, y0v),
                    ) = (sol_v, x_eq, y_eq)
                    else {
                        return Ok(Value::Call("ic1".into(), args));
                    };
                    let (Some(sle), Some(sre), Some(x_var), Some(x0), Some(y_var), Some(y0)) = (
                        sl.as_expr(),
                        sr.as_expr(),
                        xv.as_symbol_name(),
                        x0v.as_expr(),
                        yv.as_symbol_name(),
                        y0v.as_expr(),
                    ) else {
                        return Ok(Value::Call("ic1".into(), args));
                    };
                    if let Ok((nl, nr)) =
                        crate::transform::bvp::ic1_eq(&sle, &sre, x_var, y_var, "%c", &x0, &y0)
                    {
                        return Ok(Value::Rel(
                            RelOp::Eq,
                            Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                &nl,
                                &env.simp_ctx(),
                            ))),
                            Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                &nr,
                                &env.simp_ctx(),
                            ))),
                        ));
                    }
                }
                Ok(Value::Call("ic1".into(), args))
            }
            _ => Err(EvalError::Runtime("ic1 expects 3 args".into())),
        },
        "ic2" => match args.as_slice() {
            [sol_v, x_eq, y_eq, dy_eq] => {
                #[cfg(feature = "transform")]
                {
                    fn apply_ic2(
                        sol_v: &Value,
                        x_eq: &Value,
                        y_eq: &Value,
                        dy_eq: &Value,
                        ctx: &crate::simp::SimpContext,
                    ) -> Value {
                        if let Value::List(items) = sol_v {
                            return Value::List(
                                items
                                    .iter()
                                    .map(|it| apply_ic2(it, x_eq, y_eq, dy_eq, ctx))
                                    .collect(),
                            );
                        }
                        let (
                            Value::Rel(RelOp::Eq, sl, sr),
                            Value::Rel(RelOp::Eq, xv, x0v),
                            Value::Rel(RelOp::Eq, yv, y0v),
                            Value::Rel(RelOp::Eq, _, dy0v),
                        ) = (sol_v, x_eq, y_eq, dy_eq)
                        else {
                            return Value::Call(
                                "ic2".into(),
                                vec![sol_v.clone(), x_eq.clone(), y_eq.clone(), dy_eq.clone()],
                            );
                        };
                        let (
                            Some(sle),
                            Some(sre),
                            Some(x_var),
                            Some(x0),
                            Some(y_var),
                            Some(y0),
                            Some(dy0),
                        ) = (
                            sl.as_expr(),
                            sr.as_expr(),
                            xv.as_symbol_name(),
                            x0v.as_expr(),
                            yv.as_symbol_name(),
                            y0v.as_expr(),
                            dy0v.as_expr(),
                        )
                        else {
                            return Value::Call(
                                "ic2".into(),
                                vec![sol_v.clone(), x_eq.clone(), y_eq.clone(), dy_eq.clone()],
                            );
                        };
                        if let Ok((nl, nr)) = crate::transform::bvp::ic2_eq(
                            &sle, &sre, x_var, y_var, "%k1", "%k2", &x0, &y0, &dy0,
                        ) {
                            return Value::Rel(
                                RelOp::Eq,
                                Box::new(Value::Expr(crate::simp::simp_with_ctx(&nl, ctx))),
                                Box::new(Value::Expr(crate::simp::simp_with_ctx(&nr, ctx))),
                            );
                        }
                        Value::Call(
                            "ic2".into(),
                            vec![sol_v.clone(), x_eq.clone(), y_eq.clone(), dy_eq.clone()],
                        )
                    }
                    let ctx = env.simp_ctx();
                    Ok(apply_ic2(sol_v, x_eq, y_eq, dy_eq, &ctx))
                }
                #[cfg(not(feature = "transform"))]
                Ok(Value::Call("ic2".into(), args))
            }
            _ => Err(EvalError::Runtime("ic2 expects 4 args".into())),
        },
        "bc2" => match args.as_slice() {
            [sol_v, x0_eq, y0_eq, x1_eq, y1_eq] => {
                #[cfg(feature = "transform")]
                {
                    let (
                        Value::Rel(RelOp::Eq, sl, sr),
                        Value::Rel(RelOp::Eq, xv, x0v),
                        Value::Rel(RelOp::Eq, yv, y0v),
                        Value::Rel(RelOp::Eq, _, x1v),
                        Value::Rel(RelOp::Eq, _, y1v),
                    ) = (sol_v, x0_eq, y0_eq, x1_eq, y1_eq)
                    else {
                        return Ok(Value::Call("bc2".into(), args));
                    };
                    let (
                        Some(sle),
                        Some(sre),
                        Some(x_var),
                        Some(x0),
                        Some(y_var),
                        Some(y0),
                        Some(x1),
                        Some(y1),
                    ) = (
                        sl.as_expr(),
                        sr.as_expr(),
                        xv.as_symbol_name(),
                        x0v.as_expr(),
                        yv.as_symbol_name(),
                        y0v.as_expr(),
                        x1v.as_expr(),
                        y1v.as_expr(),
                    )
                    else {
                        return Ok(Value::Call("bc2".into(), args));
                    };
                    if let Ok((nl, nr)) = crate::transform::bvp::bc2_eq(
                        &sle,
                        &sre,
                        x_var,
                        y_var,
                        "%k1",
                        "%k2",
                        (&x0, &y0),
                        (&x1, &y1),
                    ) {
                        return Ok(Value::Rel(
                            RelOp::Eq,
                            Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                &nl,
                                &env.simp_ctx(),
                            ))),
                            Box::new(Value::Expr(crate::simp::simp_with_ctx(
                                &nr,
                                &env.simp_ctx(),
                            ))),
                        ));
                    }
                }
                Ok(Value::Call("bc2".into(), args))
            }
            _ => Err(EvalError::Runtime("bc2 expects 5 args".into())),
        },
        "atvalue" => match args.as_slice() {
            [target_v, pt_eq, val_v] => {
                let Some(val_e) = val_v.as_expr().map(|e| env.resolve_expr(&e)) else {
                    return Ok(val_v.clone());
                };
                let pt_key = match pt_eq {
                    Value::Rel(RelOp::Eq, _, r) => match r.as_expr() {
                        Some(e) if e.is_zero() => "0".to_string(),
                        Some(e) => e.to_string(),
                        None => "0".to_string(),
                    },
                    _ => "0".to_string(),
                };
                match target_v {
                    Value::Call(f, cargs) if cargs.len() == 1 && f != "diff" => {
                        env.atvalues.insert((f.clone(), 0, pt_key), val_e);
                    }
                    Value::Call(dn, dargs) if dn == "diff" && dargs.len() >= 2 => {
                        if let Value::Call(f, _) = &dargs[0] {
                            let ord =
                                dargs.get(2).and_then(Value::as_i64).unwrap_or(1).max(0) as usize;
                            env.atvalues.insert((f.clone(), ord, pt_key), val_e);
                        }
                    }
                    _ => {}
                }
                Ok(val_v.clone())
            }
            _ => Err(EvalError::Runtime("atvalue expects 3 args".into())),
        },
        "desolve" => match args.as_slice() {
            [eq_v, fn_v] => {
                let eq_list: Vec<Value> = match eq_v {
                    Value::List(items) => items.clone(),
                    other => vec![other.clone()],
                };
                let is_system = matches!(eq_v, Value::List(_));
                let fn_list: Vec<Value> = match fn_v {
                    Value::List(items) => items.clone(),
                    other => vec![other.clone()],
                };
                let eq_exprs: Option<Vec<Expr>> = eq_list
                    .iter()
                    .map(|it| match it {
                        Value::Rel(RelOp::Eq, l, r) | Value::Eq(l, r) => Some(Expr::sub(
                            env.resolve_expr(&l.as_expr()?),
                            env.resolve_expr(&r.as_expr()?),
                        )),
                        other => other.as_expr().map(|e| env.resolve_expr(&e)),
                    })
                    .collect();
                let funcs: Vec<(String, String)> = match fn_list
                    .iter()
                    .map(|it| match it {
                        Value::Call(f, cargs) if cargs.len() == 1 => {
                            Some((f.clone(), cargs[0].as_symbol_name()?.to_string()))
                        }
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()
                {
                    Some(fs) => fs,
                    None => {
                        return Err(EvalError::Runtime(
                            "desolve: expected a function call or list of function calls".into(),
                        ));
                    }
                };
                if let Some(es) = eq_exprs
                    && let Some(sols) = crate::solve::desolve::desolve(&es, &funcs, &env.atvalues)
                {
                    let rels: Vec<Value> = sols
                        .into_iter()
                        .map(|(l, r)| {
                            Value::Rel(
                                RelOp::Eq,
                                Box::new(Value::Expr(l)),
                                Box::new(Value::Expr(r)),
                            )
                        })
                        .collect();
                    return Ok(if is_system {
                        Value::List(rels)
                    } else {
                        rels.into_iter().next().unwrap_or(Value::Bool(false))
                    });
                }
                Ok(Value::Call("desolve".into(), args))
            }
            _ => Err(EvalError::Runtime("desolve expects 2 args".into())),
        },
        "trigrat" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    let s = crate::maxima_ops::trigsimp(&env.resolve_expr(&e));
                    Ok(Value::Expr(crate::poly::ratsimp(&s).unwrap_or(s)))
                } else {
                    Ok(Value::Call("trigrat".into(), args))
                }
            }
            _ => Err(EvalError::Runtime("trigrat expects 1 arg".into())),
        },
        "limit" | "tlimit" | "gruntz" => {
            fn parse_limit_dir(v: &Value) -> Option<crate::limit::LimitDir> {
                match v.as_symbol_name()? {
                    "plus" => Some(crate::limit::LimitDir::Plus),
                    "minus" => Some(crate::limit::LimitDir::Minus),
                    "both" => Some(crate::limit::LimitDir::Both),
                    _ => None,
                }
            }
            let eval_limit_call = |fe: &Expr,
                                   var: &str,
                                   pte: &Expr,
                                   dir: crate::limit::LimitDir|
             -> Option<Expr> {
                let mut fe_r = env.resolve_expr(fe);
                if env.logarc {
                    fn rewrite_logarc_atanh(e: &Expr) -> Expr {
                        match e {
                            Expr::Call(n, a) if n == "atanh" && a.len() == 1 => {
                                let u = rewrite_logarc_atanh(&a[0]);
                                Expr::mul(
                                    Expr::frac(1, 2),
                                    Expr::ln(Expr::div(
                                        Expr::add(Expr::int(1), u.clone()),
                                        Expr::sub(Expr::int(1), u),
                                    )),
                                )
                            }
                            Expr::Add(a, b) => {
                                Expr::add(rewrite_logarc_atanh(a), rewrite_logarc_atanh(b))
                            }
                            Expr::Sub(a, b) => {
                                Expr::sub(rewrite_logarc_atanh(a), rewrite_logarc_atanh(b))
                            }
                            Expr::Mul(a, b) => {
                                Expr::mul(rewrite_logarc_atanh(a), rewrite_logarc_atanh(b))
                            }
                            Expr::Div(a, b) => {
                                Expr::div(rewrite_logarc_atanh(a), rewrite_logarc_atanh(b))
                            }
                            Expr::Neg(a) => Expr::neg(rewrite_logarc_atanh(a)),
                            _ => e.clone(),
                        }
                    }
                    fe_r =
                        crate::simp::simp_with_ctx(&rewrite_logarc_atanh(&fe_r), &env.simp_ctx());
                }
                let pte_r = env.resolve_expr(pte);
                // Signum limit rules (`rtest_signum.mac`).
                if matches!(
                    &fe_r,
                    Expr::Mul(a, b)
                        if (matches!(a.as_ref(), Expr::Var(s) if s == var)
                            && matches!(b.as_ref(), Expr::Call(n, xs) if n == "signum" && xs.len() == 1 && matches!(&xs[0], Expr::Var(s) if s == var)))
                        || (matches!(b.as_ref(), Expr::Var(s) if s == var)
                            && matches!(a.as_ref(), Expr::Call(n, xs) if n == "signum" && xs.len() == 1 && matches!(&xs[0], Expr::Var(s) if s == var)))
                ) && pte_r.is_zero()
                {
                    return Some(Expr::int(0));
                }
                if let Expr::Call(n, xs) = &fe_r
                    && n == "signum"
                    && xs.len() == 1
                {
                    let inner = &xs[0];
                    if matches!(inner, Expr::Var(s) if s == var)
                        && !pte_r.variables().iter().any(|v| v == var)
                        && !pte_r.is_zero()
                    {
                        return Some(
                            crate::simp::power::simp_signum(&pte_r, &env.simp_ctx())
                                .unwrap_or_else(|| {
                                    Expr::Call("signum".to_string(), vec![pte_r.clone()])
                                }),
                        );
                    }
                    let is_pos_inf = matches!(&pte_r, Expr::Var(s) if s == "inf");
                    let is_neg_inf = matches!(&pte_r, Expr::Var(s) if s == "minf");
                    if is_pos_inf || is_neg_inf {
                        let a_coeff = crate::simp::simp_with_ctx(
                            &crate::diff::differentiate(inner, var),
                            &env.simp_ctx(),
                        );
                        if !a_coeff.is_zero() && !a_coeff.variables().iter().any(|v| v == var) {
                            let s = crate::simp::power::simp_signum(&a_coeff, &env.simp_ctx())
                                .unwrap_or_else(|| Expr::Call("signum".to_string(), vec![a_coeff]));
                            return Some(if is_neg_inf {
                                crate::simp::simp_with_ctx(&Expr::neg(s), &env.simp_ctx())
                            } else {
                                s
                            });
                        }
                    }
                }
                if matches!(&fe_r, Expr::Sqrt(a) if matches!(a.as_ref(), Expr::Var(s) if s == var))
                {
                    match &pte_r {
                        Expr::Var(s) if s == "inf" => return Some(Expr::var("inf")),
                        Expr::Neg(x) if matches!(x.as_ref(), Expr::Var(s) if s == "minf") => {
                            return Some(Expr::var("inf"));
                        }
                        Expr::Var(s) if s == "minf" || s == "infinity" => {
                            return Some(Expr::var("infinity"));
                        }
                        Expr::Neg(x) if matches!(x.as_ref(), Expr::Var(s) if s == "inf") => {
                            return Some(Expr::var("infinity"));
                        }
                        _ => {}
                    }
                }
                match name {
                    "tlimit" => crate::limit::tlimit::tlimit_dir_with_assumptions(
                        &fe_r,
                        var,
                        &pte_r,
                        dir,
                        Some(&env.assumptions),
                    ),
                    "gruntz" => {
                        crate::limit::mrv::gruntz(&fe_r, var, &pte_r, dir, Some(&env.assumptions))
                    }
                    _ => crate::limit::limit_dir_with_assumptions(
                        &fe_r,
                        var,
                        &pte_r,
                        dir,
                        Some(&env.assumptions),
                    ),
                }
            };
            match args.as_slice() {
                [Value::List(items)] => {
                    let mut out = Vec::with_capacity(items.len());
                    for it in items {
                        if let Some(e) = it.as_expr()
                            && let Some(res) = crate::limit::limit_expr_only(&env.resolve_expr(&e))
                        {
                            out.push(Value::Expr(res));
                        } else {
                            out.push(Value::Call(name.to_string(), vec![it.clone()]));
                        }
                    }
                    Ok(Value::List(out))
                }
                [f] => {
                    if matches!(f, Value::Bool(_)) {
                        return Ok(f.clone());
                    }
                    if let Some(e) = f.as_expr()
                        && let Some(res) = crate::limit::limit_expr_only(&env.resolve_expr(&e))
                    {
                        Ok(Value::Expr(res))
                    } else {
                        Ok(Value::Call(name.to_string(), args))
                    }
                }
                [f, v, pt] => {
                    if env.listarith
                        && let Value::List(items) = f
                    {
                        let mut out = Vec::with_capacity(items.len());
                        for it in items {
                            out.push(call_builtin(
                                env,
                                name,
                                vec![it.clone(), v.clone(), pt.clone()],
                            )?);
                        }
                        return Ok(Value::List(out));
                    }
                    if let (Some(fe), Some(var), Some(pte)) =
                        (f.as_expr(), v.as_symbol_name(), pt.as_expr())
                        && let Some(res) =
                            eval_limit_call(&fe, var, &pte, crate::limit::LimitDir::Both)
                    {
                        return Ok(Value::Expr(res));
                    }
                    Ok(Value::Call(name.to_string(), args))
                }
                [f, v, pt, dir_v] => {
                    if env.listarith
                        && let Value::List(items) = f
                    {
                        let mut out = Vec::with_capacity(items.len());
                        for it in items {
                            out.push(call_builtin(
                                env,
                                name,
                                vec![it.clone(), v.clone(), pt.clone(), dir_v.clone()],
                            )?);
                        }
                        return Ok(Value::List(out));
                    }
                    if let (Some(fe), Some(var), Some(pte), Some(dir)) = (
                        f.as_expr(),
                        v.as_symbol_name(),
                        pt.as_expr(),
                        parse_limit_dir(dir_v),
                    ) && let Some(res) = eval_limit_call(&fe, var, &pte, dir)
                    {
                        return Ok(Value::Expr(res));
                    }
                    Ok(Value::Call(name.to_string(), args))
                }
                _ => Ok(Value::Call(name.to_string(), args)),
            }
        }
        "ratdisrep" => match args.as_slice() {
            [Value::Taylor(e, _)] => Ok(Value::Expr((**e).clone())),
            [v] => Ok(v.clone()),
            _ => Err(EvalError::Runtime("ratdisrep expects 1 arg".into())),
        },
        "factor" => match args.as_slice() {
            [Value::Call(fn_name, fn_args)] if fn_name == "signum" && fn_args.len() == 1 => {
                if let Some(e) = fn_args[0].as_expr() {
                    let factored = crate::poly::factor(&env.resolve_expr(&e));
                    call_builtin(env, "signum", vec![Value::Expr(factored)])
                } else {
                    Ok(Value::Call(fn_name.clone(), fn_args.clone()))
                }
            }
            [v] => {
                if let Some(e) = v.as_expr() {
                    let e = env.resolve_expr(&e);
                    if let Expr::Const(r) = &e
                        && num_traits::One::is_one(r.denom())
                    {
                        #[cfg(feature = "numth")]
                        {
                            let n = r.numer().clone();
                            let factors = crate::numth::ifactors(&n);
                            if !factors.is_empty() {
                                let mut prod = Expr::int(1);
                                let mut first = true;
                                for (p, exp) in factors {
                                    let term = if exp == 1 {
                                        Expr::Const(num_rational::BigRational::from_integer(p))
                                    } else {
                                        Expr::pow(
                                            Expr::Const(num_rational::BigRational::from_integer(p)),
                                            Expr::int(exp as i64),
                                        )
                                    };
                                    prod = if first {
                                        first = false;
                                        term
                                    } else {
                                        Expr::mul(prod, term)
                                    };
                                }
                                return Ok(Value::Expr(prod));
                            }
                        }
                    }
                    Ok(Value::Expr(crate::poly::factor(&e)))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("factor expects 1 arg".into())),
        },
        "throw" => match args.as_slice() {
            [v] => Err(EvalError::Throw(v.clone())),
            _ => Err(EvalError::Runtime("throw expects 1 arg".into())),
        },
        "::" => match args.as_slice() {
            [lhs, rhs] => match (lhs, rhs) {
                (Value::List(ls), Value::List(rs)) => {
                    let mut out = Vec::new();
                    for (lv, rv) in ls.iter().zip(rs.iter()) {
                        if let Some(name) = lv.as_symbol_name() {
                            env.set_var(name, rv.clone());
                        }
                        out.push(rv.clone());
                    }
                    Ok(Value::List(out))
                }
                (lv, rv) => {
                    if let Some(name) = lv.as_symbol_name() {
                        env.set_var(name, rv.clone());
                    }
                    Ok(rv.clone())
                }
            },
            _ => Err(EvalError::Runtime(":: expects 2 args".into())),
        },
        "arrayinfo" => match args.as_slice() {
            [v] => {
                let Some(name) = v.as_symbol_name() else {
                    return Ok(Value::Call("arrayinfo".to_string(), args));
                };
                let mut keys: Vec<Vec<Value>> = env
                    .arrays
                    .keys()
                    .filter(|(n, _)| n == name)
                    .map(|(_, k)| k.clone())
                    .collect();
                keys.sort_by_key(|k| k.iter().map(Value::to_maxima_string).collect::<Vec<_>>());
                let arity = keys.first().map(|k| k.len() as i64).unwrap_or(1);
                let mut out = vec![Value::Symbol("hashed".into()), Value::int(arity)];
                for k in keys {
                    out.push(Value::List(k));
                }
                Ok(Value::List(out))
            }
            _ => Err(EvalError::Runtime("arrayinfo expects 1 arg".into())),
        },
        "declare_index_properties" => {
            if args.is_empty() || !args.len().is_multiple_of(2) {
                return Err(EvalError::Runtime(
                    "declare_index_properties expects (symbol, list) pairs".into(),
                ));
            }
            for pair in args.chunks_exact(2) {
                if let [sym_v, Value::List(props)] = pair
                    && let Some(name) = sym_v.as_symbol_name()
                {
                    let ps: Vec<String> = props
                        .iter()
                        .filter_map(|p| p.as_symbol_name().map(str::to_string))
                        .collect();
                    env.index_properties.insert(name.to_string(), ps);
                } else {
                    return Err(EvalError::Runtime(
                        "declare_index_properties expects (symbol, list) pairs".into(),
                    ));
                }
            }
            Ok(Value::Done)
        }
        "get_index_properties" => match args.as_slice() {
            [sym_v] => {
                let props = sym_v
                    .as_symbol_name()
                    .and_then(|n| env.index_properties.get(n))
                    .cloned()
                    .unwrap_or_default();
                Ok(Value::List(props.into_iter().map(Value::Symbol).collect()))
            }
            _ => Err(EvalError::Runtime(
                "get_index_properties expects 1 arg".into(),
            )),
        },
        "remove_index_properties" => match args.as_slice() {
            [sym_v] => {
                if let Some(name) = sym_v.as_symbol_name() {
                    env.index_properties.remove(name);
                }
                Ok(Value::Done)
            }
            _ => Err(EvalError::Runtime(
                "remove_index_properties expects 1 arg".into(),
            )),
        },
        "box" => Ok(Value::Call("box".to_string(), args)),
        "dpart" => {
            if args.is_empty() {
                return Err(EvalError::Runtime("dpart expects at least 1 arg".into()));
            }
            let idxs: Vec<i64> = args[1..].iter().filter_map(Value::as_i64).collect();
            Ok(apply_dpart(&args[0], &idxs))
        }
        "printf" => {
            if args.len() >= 2
                && let Value::Str(ref fmt) = args[1]
            {
                let to_string = matches!(args[0], Value::Bool(false));
                let target_sid = if !to_string {
                    args[0]
                        .as_i64()
                        .map(|n| n as usize)
                        .filter(|sid| env.string_streams.contains_key(sid))
                } else {
                    None
                };
                if to_string && fmt == "~m" && args.len() >= 3 {
                    return Ok(Value::Str(super::display2d::format_2d(env, &args[2])));
                }
                let mut lines: Vec<Vec<crate::display::displa2d::Box2D>> = vec![Vec::new()];
                let mut cur_text = String::new();
                let mut arg_idx = 2usize;
                let mut used_2d = false;
                let mut chars = fmt.chars().peekable();
                let flush_text =
                    |buf: &mut String, rows: &mut Vec<Vec<crate::display::displa2d::Box2D>>| {
                        if !buf.is_empty() {
                            if let Some(row) = rows.last_mut() {
                                row.push(crate::display::displa2d::Box2D::text(buf));
                            }
                            buf.clear();
                        }
                    };
                while let Some(ch) = chars.next() {
                    if ch == '~' {
                        let mut colon = false;
                        let mut at = false;
                        while let Some(&flag) = chars.peek() {
                            if flag == ':' {
                                colon = true;
                                chars.next();
                            } else if flag == '@' {
                                at = true;
                                chars.next();
                            } else {
                                break;
                            }
                        }
                        if let Some(spec) = chars.next() {
                            match spec {
                                '%' => {
                                    flush_text(&mut cur_text, &mut lines);
                                    lines.push(Vec::new());
                                }
                                '~' => cur_text.push('~'),
                                'm' => {
                                    if let Some(v) = args.get(arg_idx) {
                                        if colon && !at {
                                            cur_text.push_str(&format_printf_1d(v));
                                        } else {
                                            used_2d = true;
                                            flush_text(&mut cur_text, &mut lines);
                                            if let Some(row) = lines.last_mut() {
                                                row.push(super::display2d::format_2d_box(env, v));
                                            }
                                        }
                                        arg_idx += 1;
                                    }
                                }
                                'a' | 's' | 'd' => {
                                    if let Some(v) = args.get(arg_idx) {
                                        match v {
                                            Value::Str(s) => cur_text.push_str(s),
                                            other => cur_text.push_str(&format_printf_1d(other)),
                                        }
                                        arg_idx += 1;
                                    }
                                }
                                other => {
                                    cur_text.push('~');
                                    cur_text.push(other);
                                }
                            }
                        }
                    } else {
                        cur_text.push(ch);
                    }
                }
                flush_text(&mut cur_text, &mut lines);
                let out = if used_2d {
                    let mut s = String::new();
                    let trailing_nl = lines.last().is_some_and(Vec::is_empty) && lines.len() > 1;
                    let eff = if trailing_nl {
                        &lines[..lines.len() - 1]
                    } else {
                        &lines[..]
                    };
                    for row in eff {
                        if !row.is_empty() {
                            s.push_str(&crate::display::displa2d::hcat(row).render());
                        }
                        s.push('\n');
                    }
                    s
                } else {
                    lines
                        .into_iter()
                        .map(|r| crate::display::displa2d::hcat(&r).render())
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                if to_string {
                    return Ok(Value::Str(out));
                }
                if let Some(sid) = target_sid
                    && let Some(buf) = env.string_streams.get_mut(&sid)
                {
                    buf.push_str(&out);
                    return Ok(Value::Bool(false));
                }
                env.write_stdout(&out);
                return Ok(Value::Bool(false));
            }
            Ok(Value::Done)
        }
        "ldisplay" | "ldisp" => Ok(Value::Done),
        "load" => match args.as_slice() {
            [pkg_v] => {
                let raw = match pkg_v {
                    Value::Str(s) => s.clone(),
                    other => other.as_symbol_name().unwrap_or("").to_string(),
                };
                let stem = raw
                    .trim_matches('"')
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or(&raw)
                    .trim_end_matches(".mac")
                    .trim_end_matches(".lisp");
                if crate::share::BUILTIN_SHARE_PACKAGES.contains(&stem) {
                    Ok(Value::Str(format!("share/{stem}")))
                } else {
                    Err(EvalError::Unsupported(format!("load({raw})")))
                }
            }
            _ => Err(EvalError::Runtime("load expects 1 arg".into())),
        },
        "fourier_elim" => match args.as_slice() {
            [Value::List(ineqs), Value::List(vars)] => {
                let mut cons = Vec::with_capacity(ineqs.len());
                for ineq in ineqs {
                    match ineq {
                        Value::Rel(op, l, r) => {
                            let Some(le) = l.as_expr() else {
                                return Err(EvalError::Runtime("invalid inequality lhs".into()));
                            };
                            let Some(re) = r.as_expr() else {
                                return Err(EvalError::Runtime("invalid inequality rhs".into()));
                            };
                            let rk = match op {
                                crate::eval::value::RelOp::Lt => crate::share::RelKind::Lt,
                                crate::eval::value::RelOp::Le => crate::share::RelKind::Le,
                                crate::eval::value::RelOp::Gt => crate::share::RelKind::Gt,
                                crate::eval::value::RelOp::Ge => crate::share::RelKind::Ge,
                                crate::eval::value::RelOp::Eq
                                | crate::eval::value::RelOp::Equal => crate::share::RelKind::Eq,
                                crate::eval::value::RelOp::Ne
                                | crate::eval::value::RelOp::NotEq => crate::share::RelKind::Ne,
                            };
                            cons.push(crate::share::Constraint::new(
                                env.resolve_expr(&le),
                                rk,
                                env.resolve_expr(&re),
                            ));
                        }
                        _ => {
                            return Err(EvalError::Runtime(
                                "fourier_elim expects relational constraints".into(),
                            ));
                        }
                    }
                }
                let var_names: Vec<String> = vars
                    .iter()
                    .filter_map(|v| v.as_symbol_name().map(str::to_string))
                    .collect();
                let var_refs: Vec<&str> = var_names.iter().map(String::as_str).collect();
                match crate::share::fourier_elim(&cons, &var_refs) {
                    crate::share::FourierResult::All => Ok(Value::Symbol("all".into())),
                    crate::share::FourierResult::EmptySet => Ok(Value::Symbol("emptyset".into())),
                    crate::share::FourierResult::Or(clauses) => {
                        let to_clause_val = |cl: Vec<crate::share::Constraint>| {
                            Value::List(
                                cl.into_iter()
                                    .map(|c| {
                                        let rop = match c.op {
                                            crate::share::RelKind::Lt => {
                                                crate::eval::value::RelOp::Lt
                                            }
                                            crate::share::RelKind::Le => {
                                                crate::eval::value::RelOp::Le
                                            }
                                            crate::share::RelKind::Gt => {
                                                crate::eval::value::RelOp::Gt
                                            }
                                            crate::share::RelKind::Ge => {
                                                crate::eval::value::RelOp::Ge
                                            }
                                            crate::share::RelKind::Eq => {
                                                crate::eval::value::RelOp::Eq
                                            }
                                            crate::share::RelKind::Ne => {
                                                crate::eval::value::RelOp::Ne
                                            }
                                        };
                                        Value::Rel(
                                            rop,
                                            Box::new(Value::Expr(c.expr)),
                                            Box::new(Value::int(0)),
                                        )
                                    })
                                    .collect(),
                            )
                        };
                        if clauses.len() == 1 {
                            Ok(to_clause_val(
                                clauses.into_iter().next().unwrap_or_default(),
                            ))
                        } else {
                            Ok(Value::BoolExpr(
                                crate::eval::value::BoolOp::Or,
                                clauses.into_iter().map(to_clause_val).collect(),
                            ))
                        }
                    }
                }
            }
            _ => Err(EvalError::Runtime(
                "fourier_elim expects ([constraints], [vars])".into(),
            )),
        },
        "minimize_lp" | "maximize_lp" | "linear_program" => eval_simplex_builtin(env, name, &args),
        "solve_rec" | "solve_rec_rat" => eval_solve_rec_builtin(env, name, &args),
        "quad_qagp" => eval_quad_qagp_builtin(env, &args),
        "rk" => eval_rk_builtin(env, &args),
        "fft" | "inverse_fft" | "real_fft" | "inverse_real_fft" => {
            eval_fft_builtin(env, name, &args)
        }
        "pdf_normal" | "cdf_normal" | "quantile_normal" | "pdf_chi2" | "cdf_chi2"
        | "quantile_chi2" | "pdf_student_t" | "cdf_student_t" | "quantile_student_t" | "pdf_f"
        | "cdf_f" | "pdf_exp" | "cdf_exp" | "pdf_gamma" | "cdf_gamma" | "pdf_beta" | "cdf_beta"
        | "pdf_poisson" | "cdf_poisson" | "pdf_binomial" | "cdf_binomial" | "mean" | "var"
        | "var1" | "std" | "std1" | "median" | "quantile" | "skewness" | "kurtosis" | "cov"
        | "cov1" | "cor" => eval_stats_builtin(env, name, &args),
        "sqfr" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(crate::poly::sqfr(&env.resolve_expr(&e))))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("sqfr expects 1 arg".into())),
        },
        "gfactor" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(crate::poly::gfactor(&env.resolve_expr(&e))))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("gfactor expects 1 arg".into())),
        },
        "ezgcd" => match args.as_slice() {
            [a, b] => {
                let (Some(ea), Some(eb)) = (a.as_expr(), b.as_expr()) else {
                    return Ok(Value::Call("ezgcd".to_string(), args));
                };
                let ea = crate::simp::simp_with_ctx(&env.resolve_expr(&ea), &env.simp_ctx());
                let eb = crate::simp::simp_with_ctx(&env.resolve_expr(&eb), &env.simp_ctx());
                if let (Ok(pa), Ok(pb)) = (
                    crate::poly::Poly::from_expr(&ea),
                    crate::poly::Poly::from_expr(&eb),
                ) {
                    let g = crate::poly::maxima_poly_gcd(&pa, &pb, crate::poly::GcdAlgorithm::Ez);
                    let qa = crate::poly::poly_div_exact(&pa, &g).unwrap_or(pa);
                    let qb = crate::poly::poly_div_exact(&pb, &g).unwrap_or(pb);
                    let ctx = env.simp_ctx();
                    return Ok(Value::List(vec![
                        Value::Expr(crate::simp::simp_with_ctx(&g.to_expr(), &ctx)),
                        Value::Expr(crate::simp::simp_with_ctx(&qa.to_expr(), &ctx)),
                        Value::Expr(crate::simp::simp_with_ctx(&qb.to_expr(), &ctx)),
                    ]));
                }
                Ok(Value::Call("ezgcd".to_string(), args))
            }
            _ => Err(EvalError::Runtime("ezgcd expects 2 args".into())),
        },
        "xthru" | "combine" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    let e = env.resolve_expr(&e);
                    let e_simp = crate::simp::simp_with_ctx(&e, &env.simp_ctx());
                    // Guard against expanding huge polynomial powers (e.g. (x+y)^20 in rtest4.mac #58)
                    let max_pow = {
                        fn max_int_exp(ex: &Expr) -> i64 {
                            match ex {
                                Expr::Pow(_, p) => {
                                    if let Expr::Const(r) = p.as_ref()
                                        && num_traits::One::is_one(r.denom())
                                    {
                                        return num_traits::ToPrimitive::to_i64(r.numer())
                                            .unwrap_or(0)
                                            .abs();
                                    }
                                    0
                                }
                                Expr::Neg(a) | Expr::Abs(a) | Expr::Sqrt(a) => max_int_exp(a),
                                Expr::Add(a, b)
                                | Expr::Sub(a, b)
                                | Expr::Mul(a, b)
                                | Expr::Div(a, b) => max_int_exp(a).max(max_int_exp(b)),
                                _ => 0,
                            }
                        }
                        max_int_exp(&e_simp)
                    };
                    if max_pow > 10 {
                        Ok(Value::Expr(e_simp))
                    } else {
                        Ok(Value::Expr(crate::poly::ratsimp(&e_simp).unwrap_or(e_simp)))
                    }
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime(format!("{name} expects 1 arg"))),
        },
        "multthru" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    let e = env.resolve_expr(&e);
                    Ok(Value::Expr(crate::poly::expand(&e)))
                } else {
                    Ok(v.clone())
                }
            }
            [a, b] => {
                if let (Some(ea), Some(eb)) = (a.as_expr(), b.as_expr()) {
                    let ea = env.resolve_expr(&ea);
                    let eb = env.resolve_expr(&eb);
                    Ok(Value::Expr(crate::simp::simp_with_ctx(
                        &crate::poly::expand(&Expr::mul(ea, eb)),
                        &env.simp_ctx(),
                    )))
                } else {
                    Ok(Value::Call("multthru".to_string(), args))
                }
            }
            _ => Err(EvalError::Runtime("multthru expects 1 or 2 args".into())),
        },
        "partition" => match args.as_slice() {
            [expr_v, var_v] => {
                let (Some(e), Some(var)) = (expr_v.as_expr(), var_v.as_symbol_name()) else {
                    return Ok(Value::Call("partition".to_string(), args));
                };
                let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                let is_free = |sub: &Expr| !sub.variables().iter().any(|v| v == var);
                fn flatten_add(e: &Expr, out: &mut Vec<Expr>) {
                    match e {
                        Expr::Add(a, b) => {
                            flatten_add(a, out);
                            flatten_add(b, out);
                        }
                        other => out.push(other.clone()),
                    }
                }
                fn flatten_mul(e: &Expr, out: &mut Vec<Expr>) {
                    match e {
                        Expr::Mul(a, b) => {
                            flatten_mul(a, out);
                            flatten_mul(b, out);
                        }
                        other => out.push(other.clone()),
                    }
                }
                if matches!(e, Expr::Mul(_, _)) {
                    let mut factors = Vec::new();
                    flatten_mul(&e, &mut factors);
                    let (free, dep): (Vec<_>, Vec<_>) = factors.into_iter().partition(is_free);
                    let f_expr = free
                        .into_iter()
                        .reduce(Expr::mul)
                        .unwrap_or_else(|| Expr::int(1));
                    let d_expr = dep
                        .into_iter()
                        .reduce(Expr::mul)
                        .unwrap_or_else(|| Expr::int(1));
                    let ctx = env.simp_ctx();
                    return Ok(Value::List(vec![
                        Value::Expr(crate::simp::simp_with_ctx(&f_expr, &ctx)),
                        Value::Expr(crate::simp::simp_with_ctx(&d_expr, &ctx)),
                    ]));
                }
                let mut terms = Vec::new();
                flatten_add(&e, &mut terms);
                let (free, dep): (Vec<_>, Vec<_>) = terms.into_iter().partition(is_free);
                let f_expr = free
                    .into_iter()
                    .reduce(Expr::add)
                    .unwrap_or_else(|| Expr::int(0));
                let d_expr = dep
                    .into_iter()
                    .reduce(Expr::add)
                    .unwrap_or_else(|| Expr::int(0));
                let ctx = env.simp_ctx();
                Ok(Value::List(vec![
                    Value::Expr(crate::simp::simp_with_ctx(&f_expr, &ctx)),
                    Value::Expr(crate::simp::simp_with_ctx(&d_expr, &ctx)),
                ]))
            }
            _ => Err(EvalError::Runtime("partition expects 2 args".into())),
        },
        "logcontract" => match args.as_slice() {
            [v] => {
                fn contract_logs(e: &Expr) -> Expr {
                    let e = match e {
                        Expr::Neg(a) => Expr::neg(contract_logs(a)),
                        Expr::Add(a, b) => Expr::add(contract_logs(a), contract_logs(b)),
                        Expr::Sub(a, b) => Expr::sub(contract_logs(a), contract_logs(b)),
                        Expr::Mul(a, b) => Expr::mul(contract_logs(a), contract_logs(b)),
                        Expr::Div(a, b) => Expr::div(contract_logs(a), contract_logs(b)),
                        Expr::Pow(a, b) => Expr::pow(contract_logs(a), contract_logs(b)),
                        other => other.clone(),
                    };
                    match &e {
                        Expr::Mul(c, l) => {
                            if let (Expr::Const(r), Expr::Ln(arg)) = (c.as_ref(), l.as_ref())
                                && num_traits::One::is_one(r.denom())
                            {
                                return Expr::ln(Expr::pow(
                                    (**arg).clone(),
                                    Expr::Const(r.clone()),
                                ));
                            }
                            if let (Expr::Ln(arg), Expr::Const(r)) = (c.as_ref(), l.as_ref())
                                && num_traits::One::is_one(r.denom())
                            {
                                return Expr::ln(Expr::pow(
                                    (**arg).clone(),
                                    Expr::Const(r.clone()),
                                ));
                            }
                            e
                        }
                        Expr::Add(a, b) => {
                            if let (Expr::Ln(u), Expr::Ln(v)) = (a.as_ref(), b.as_ref()) {
                                return Expr::ln(Expr::mul((**u).clone(), (**v).clone()));
                            }
                            e
                        }
                        Expr::Sub(a, b) => {
                            if let (Expr::Ln(u), Expr::Ln(v)) = (a.as_ref(), b.as_ref()) {
                                return Expr::ln(Expr::div((**u).clone(), (**v).clone()));
                            }
                            e
                        }
                        _ => e,
                    }
                }
                if let Some(e) = v.as_expr() {
                    let e = env.resolve_expr(&e);
                    let contracted = contract_logs(&e);
                    Ok(Value::Expr(crate::simp::simp_with_ctx(
                        &contracted,
                        &env.simp_ctx(),
                    )))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("logcontract expects 1 arg".into())),
        },
        "rootscontract" => match args.as_slice() {
            [v] => {
                fn contract_roots(e: &Expr) -> Expr {
                    let e = match e {
                        Expr::Neg(a) => Expr::neg(contract_roots(a)),
                        Expr::Add(a, b) => Expr::add(contract_roots(a), contract_roots(b)),
                        Expr::Sub(a, b) => Expr::sub(contract_roots(a), contract_roots(b)),
                        Expr::Mul(a, b) => Expr::mul(contract_roots(a), contract_roots(b)),
                        Expr::Div(a, b) => Expr::div(contract_roots(a), contract_roots(b)),
                        Expr::Pow(a, b) => Expr::pow(contract_roots(a), contract_roots(b)),
                        other => other.clone(),
                    };
                    match &e {
                        Expr::Mul(a, b) => {
                            let as_root = |x: &Expr| -> Option<(Expr, i64, i64)> {
                                match x {
                                    Expr::Sqrt(u) => Some(((**u).clone(), 1, 2)),
                                    Expr::Pow(u, ex) => {
                                        if let Expr::Const(r) = ex.as_ref()
                                            && let (Some(n), Some(d)) = (
                                                num_traits::ToPrimitive::to_i64(r.numer()),
                                                num_traits::ToPrimitive::to_i64(r.denom()),
                                            )
                                            && d > 1
                                        {
                                            return Some(((**u).clone(), n, d));
                                        }
                                        None
                                    }
                                    _ => None,
                                }
                            };
                            if let (Some((u, n1, d1)), Some((w, n2, d2))) = (as_root(a), as_root(b))
                                && d1 == d2
                            {
                                let inner = Expr::mul(
                                    if n1 == 1 {
                                        u
                                    } else {
                                        Expr::pow(u, Expr::int(n1))
                                    },
                                    if n2 == 1 {
                                        w
                                    } else {
                                        Expr::pow(w, Expr::int(n2))
                                    },
                                );
                                return if d1 == 2 {
                                    Expr::sqrt(inner)
                                } else {
                                    Expr::pow(
                                        inner,
                                        Expr::Const(num_rational::BigRational::new(
                                            1.into(),
                                            d1.into(),
                                        )),
                                    )
                                };
                            }
                            e
                        }
                        _ => e,
                    }
                }
                if let Some(e) = v.as_expr() {
                    let e = env.resolve_expr(&e);
                    let contracted = contract_roots(&e);
                    Ok(Value::Expr(crate::simp::simp_with_ctx(
                        &contracted,
                        &env.simp_ctx(),
                    )))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("rootscontract expects 1 arg".into())),
        },
        "depends" => {
            if !args.len().is_multiple_of(2) {
                return Err(EvalError::Runtime(
                    "depends expects pairs of arguments".into(),
                ));
            }
            let mut out = Vec::new();
            for pair in args.chunks_exact(2) {
                let funcs: Vec<String> = match &pair[0] {
                    Value::List(items) => items
                        .iter()
                        .filter_map(|v| v.as_symbol_name().map(str::to_string))
                        .collect(),
                    v => v
                        .as_symbol_name()
                        .map(|s| vec![s.to_string()])
                        .unwrap_or_default(),
                };
                let deps: Vec<String> = match &pair[1] {
                    Value::List(items) => items
                        .iter()
                        .filter_map(|v| v.as_symbol_name().map(str::to_string))
                        .collect(),
                    v => v
                        .as_symbol_name()
                        .map(|s| vec![s.to_string()])
                        .unwrap_or_default(),
                };
                for f in funcs {
                    let entry = env.dependencies.entry(f.clone()).or_default();
                    for d in &deps {
                        if !entry.contains(d) {
                            entry.push(d.clone());
                        }
                    }
                    let dep_vals = entry.iter().cloned().map(Value::Symbol).collect();
                    out.push(Value::Call(f, dep_vals));
                }
            }
            Ok(Value::List(out))
        }
        "gradef" => {
            if args.is_empty() {
                return Err(EvalError::Runtime("gradef expects >= 1 arg".into()));
            }
            if let Value::Call(fname, fargs) = &args[0] {
                let params: Vec<String> = fargs
                    .iter()
                    .filter_map(|v| v.as_symbol_name().map(str::to_string))
                    .collect();
                let partials: Vec<Expr> = args[1..].iter().filter_map(|v| v.as_expr()).collect();
                env.gradefs.insert(fname.clone(), (params, partials));
            }
            Ok(args[0].clone())
        }
        "zeroequiv" => match args.as_slice() {
            [e_v, var_v] => {
                let (Some(e), Some(var)) = (e_v.as_expr(), var_v.as_symbol_name()) else {
                    return Ok(Value::Symbol("dontknow".into()));
                };
                let e = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                if matches!(&e, Expr::Const(r) if num_traits::Zero::is_zero(r)) {
                    return Ok(Value::Bool(true));
                }
                let simp_e = crate::poly::ratsimp(&e).unwrap_or(e.clone());
                if matches!(&simp_e, Expr::Const(r) if num_traits::Zero::is_zero(r)) {
                    return Ok(Value::Bool(true));
                }
                let vars = simp_e.variables();
                if vars.iter().any(|v| v != var) {
                    return Ok(Value::Symbol("dontknow".into()));
                }
                let mut map = std::collections::HashMap::new();
                for pt in [0.37_f64, 0.83, 1.41] {
                    map.insert(var.to_string(), pt);
                    if let Some(val) = simp_e.eval(&map)
                        && val.is_finite()
                        && val.abs() > 1e-8
                    {
                        return Ok(Value::Bool(false));
                    }
                }
                Ok(Value::Bool(true))
            }
            _ => Err(EvalError::Runtime("zeroequiv expects 2 args".into())),
        },
        "diff" => {
            if args.is_empty() {
                return Err(EvalError::Runtime("diff expects >= 1 arg".into()));
            }
            let Some(e) = args[0].as_expr() else {
                return Ok(Value::Call("diff".into(), args));
            };
            // Parse (var, order) pairs: diff(e, x, 2, y, 1)
            let mut spec: Vec<(String, i64)> = Vec::new();
            let mut idx = 1usize;
            if args.len() == 1 {
                spec.push(("x".to_string(), 1));
            } else {
                while idx < args.len() {
                    let v_arg = &args[idx];
                    if let Some(ve) = v_arg.as_expr()
                        && matches!(ve, Expr::Const(_) | Expr::Pi | Expr::E | Expr::I)
                    {
                        return Err(EvalError::Runtime(
                            "diff: second argument must be a variable".into(),
                        ));
                    }
                    let Some(var) = v_arg.as_symbol_name() else {
                        return Ok(Value::Call("diff".into(), args));
                    };
                    let order = if idx + 1 < args.len()
                        && let Some(n) = args[idx + 1].as_i64()
                    {
                        idx += 2;
                        n
                    } else {
                        idx += 1;
                        1
                    };
                    spec.push((var.to_string(), order));
                }
            }
            let mut cur = env.resolve_expr(&e);
            let ctx = env.simp_ctx();
            for (var, order) in spec {
                for _ in 0..order {
                    if crate::cancel::is_cancelled() {
                        return Err(EvalError::Cancelled);
                    }
                    let mut d = crate::diff::differentiate(&cur, &var);
                    // Apply declared `depends` chain rule for free variables if d == 0
                    if !env.dependencies.is_empty()
                        && matches!(&cur, Expr::Var(name) if name != &var)
                        && let Expr::Var(name) = &cur
                        && let Some(deps) = env.dependencies.get(name)
                        && deps.contains(&var)
                    {
                        d = Expr::Derivative(Box::new(cur.clone()), Box::new(Expr::var(&var)));
                    }
                    cur = crate::simp::simp_with_ctx(&d, &ctx);
                }
            }
            Ok(Value::Expr(cur))
        }
        "integrate" => match args.as_slice() {
            [f, v] => {
                if let (Some(fe), Some(var)) = (f.as_expr(), v.as_symbol_name()) {
                    let resolved = env.resolve_expr(&fe);
                    #[cfg(feature = "specfn")]
                    if let Some(sp_res) = try_integrate_specfn(&resolved, var) {
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &sp_res,
                            &env.simp_ctx(),
                        )));
                    }
                    #[cfg(feature = "assume")]
                    let res = crate::integrate::integrate_with_assumptions(
                        &resolved,
                        var,
                        Some(&env.assumptions),
                    );
                    #[cfg(not(feature = "assume"))]
                    let res = crate::integrate::integrate(&resolved, var);
                    let gamma_expand = env.effective_gamma_expand();
                    let erf_rep = env.effective_erf_representation();
                    let radexpand_all = env.simp_ctx().radexpand == crate::simp::RadExpandMode::All;
                    let res = if gamma_expand || erf_rep.is_some() {
                        apply_integrate_flags(&res, gamma_expand, erf_rep.as_deref(), radexpand_all)
                    } else {
                        res
                    };
                    Ok(Value::Expr(res))
                } else {
                    Ok(Value::Call("integrate".into(), args))
                }
            }
            [f, v, lo, hi] => {
                if let (Some(fe), Some(var), Some(loe), Some(hie)) =
                    (f.as_expr(), v.as_symbol_name(), lo.as_expr(), hi.as_expr())
                {
                    let resolved_f = env.resolve_expr(&fe);
                    let resolved_lo = env.resolve_expr(&loe);
                    let resolved_hi = env.resolve_expr(&hie);
                    #[cfg(feature = "specfn")]
                    if let Some(sp_val) =
                        try_defint_hstep(&resolved_f, var, &resolved_lo, &resolved_hi)
                    {
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &sp_val,
                            &env.simp_ctx(),
                        )));
                    }
                    #[cfg(feature = "assume")]
                    let res = crate::integrate::defint::defint_with_assumptions(
                        &resolved_f,
                        var,
                        &resolved_lo,
                        &resolved_hi,
                        Some(&env.assumptions),
                    );
                    #[cfg(not(feature = "assume"))]
                    let res = crate::integrate::defint::defint(
                        &resolved_f,
                        var,
                        &resolved_lo,
                        &resolved_hi,
                    );
                    match res {
                        crate::integrate::defint::DefiniteResult::Value(val) => {
                            Ok(Value::Expr(val))
                        }
                        crate::integrate::defint::DefiniteResult::Divergent => {
                            Err(EvalError::Runtime("defint: integral is divergent.".into()))
                        }
                        crate::integrate::defint::DefiniteResult::Unevaluated => {
                            Ok(Value::Call("integrate".into(), args))
                        }
                    }
                } else {
                    Ok(Value::Call("integrate".into(), args))
                }
            }
            _ => Ok(Value::Call("integrate".into(), args)),
        },
        "defint" => match args.as_slice() {
            [f, v, lo, hi] => {
                if let (Some(fe), Some(var), Some(loe), Some(hie)) =
                    (f.as_expr(), v.as_symbol_name(), lo.as_expr(), hi.as_expr())
                {
                    let resolved_f = env.resolve_expr(&fe);
                    let resolved_lo = env.resolve_expr(&loe);
                    let resolved_hi = env.resolve_expr(&hie);
                    #[cfg(feature = "specfn")]
                    if let Some(sp_val) =
                        try_defint_hstep(&resolved_f, var, &resolved_lo, &resolved_hi)
                    {
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &sp_val,
                            &env.simp_ctx(),
                        )));
                    }
                    #[cfg(feature = "assume")]
                    let res = crate::integrate::defint::defint_with_assumptions(
                        &resolved_f,
                        var,
                        &resolved_lo,
                        &resolved_hi,
                        Some(&env.assumptions),
                    );
                    #[cfg(not(feature = "assume"))]
                    let res = crate::integrate::defint::defint(
                        &resolved_f,
                        var,
                        &resolved_lo,
                        &resolved_hi,
                    );
                    match res {
                        crate::integrate::defint::DefiniteResult::Value(val) => {
                            Ok(Value::Expr(val))
                        }
                        crate::integrate::defint::DefiniteResult::Divergent => {
                            Err(EvalError::Runtime("defint: integral is divergent.".into()))
                        }
                        crate::integrate::defint::DefiniteResult::Unevaluated => {
                            Ok(Value::Call("integrate".into(), args))
                        }
                    }
                } else {
                    Ok(Value::Call("defint".into(), args))
                }
            }
            _ => Ok(Value::Call("defint".into(), args)),
        },
        "risch" => match args.as_slice() {
            [f, v] => {
                if let (Some(fe), Some(var)) = (f.as_expr(), v.as_symbol_name()) {
                    let resolved = env.resolve_expr(&fe);
                    #[cfg(feature = "specfn")]
                    if let Some(sp_res) = try_integrate_specfn(&resolved, var) {
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &sp_res,
                            &env.simp_ctx(),
                        )));
                    }
                    #[cfg(feature = "assume")]
                    let res = crate::integrate::integrate_with_assumptions(
                        &resolved,
                        var,
                        Some(&env.assumptions),
                    );
                    #[cfg(not(feature = "assume"))]
                    let res = crate::integrate::integrate(&resolved, var);
                    let gamma_expand = env.effective_gamma_expand();
                    let erf_rep = env.effective_erf_representation();
                    let radexpand_all = env.simp_ctx().radexpand == crate::simp::RadExpandMode::All;
                    let res = if gamma_expand || erf_rep.is_some() {
                        apply_integrate_flags(&res, gamma_expand, erf_rep.as_deref(), radexpand_all)
                    } else {
                        res
                    };
                    Ok(Value::Expr(res))
                } else {
                    Ok(Value::Call("risch".into(), args))
                }
            }
            _ => Ok(Value::Call("risch".into(), args)),
        },
        "niceindices" => match args.as_slice() {
            [Value::List(items)] => Ok(Value::List(
                items
                    .iter()
                    .map(|it| match it.as_expr() {
                        Some(e) => Value::Expr(niceindices_expr(&e)),
                        None => it.clone(),
                    })
                    .collect(),
            )),
            [v] => {
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(niceindices_expr(&e)))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Ok(Value::Call("niceindices".into(), args)),
        },
        "sign" | "csign" | "asksign" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    let resolved = e;
                    if matches!(&resolved, Expr::Var(s) if s == "und" || s == "ind") {
                        return Err(EvalError::Runtime(format!(
                            "{name}: argument cannot be und or ind"
                        )));
                    }
                    if name == "asksign" && matches!(&resolved, Expr::Var(s) if s == "infinity") {
                        return Err(EvalError::Runtime(
                            "asksign: sign of infinity is undefined".into(),
                        ));
                    }
                    if let Expr::Pow(b, exp) = &resolved
                        && env.assumptions.csign(b) == Sign::Zero
                        && matches!(
                            env.assumptions.csign(exp),
                            Sign::Zero | Sign::Neg | Sign::NonPos
                        )
                    {
                        return Err(EvalError::Runtime(
                            "expt: undefined 0^0 or 0^negative".into(),
                        ));
                    }
                    let s = if name == "csign" {
                        env.assumptions.csign_mode(&resolved)
                    } else {
                        crate::assume::csign(&resolved, Some(&env.assumptions))
                    };
                    if (name == "sign" || name == "asksign")
                        && matches!(s, Sign::Complex | Sign::Imaginary)
                    {
                        return Err(EvalError::Runtime(format!(
                            "{name}: argument cannot be imaginary; found {resolved}"
                        )));
                    }
                    let label = match s {
                        Sign::Pos => "pos",
                        Sign::Neg => "neg",
                        Sign::Zero => "zero",
                        Sign::NonNeg => "pz",
                        Sign::NonPos => "nz",
                        Sign::NonZero => "pn",
                        Sign::Imaginary => "imaginary",
                        Sign::Complex => "complex",
                        Sign::Unknown => "pnz",
                    };
                    Ok(Value::Symbol(label.to_string()))
                } else {
                    Ok(Value::Symbol("pnz".to_string()))
                }
            }
            _ => Err(EvalError::Runtime(format!("{name} expects 1 arg"))),
        },
        "float" => {
            fn eval_float_val(env: &Env, v: &Value) -> Value {
                if env.listarith
                    && let Value::List(items) = v
                {
                    return Value::List(items.iter().map(|it| eval_float_val(env, it)).collect());
                }
                if let Value::Rel(op, l, r) = v {
                    return Value::Rel(
                        *op,
                        Box::new(eval_float_val(env, l)),
                        Box::new(eval_float_val(env, r)),
                    );
                }
                if let Value::Matrix(rows) = v {
                    return Value::Matrix(
                        rows.iter()
                            .map(|row| row.iter().map(|it| eval_float_val(env, it)).collect())
                            .collect(),
                    );
                }
                if let Some(e) = v.as_expr() {
                    let resolved = env.resolve_expr(&e);
                    if let Some((re, im)) = crate::complex::eval_complex_f64(&resolved)
                        && re.is_finite()
                        && im.is_finite()
                    {
                        let rat_expr = |x: f64| -> Option<Expr> {
                            crate::parser::parse_exact_rational(&format!("{x}")).map(Expr::Const)
                        };
                        if im.abs() < 1e-15 * re.abs().max(1.0) {
                            if let Some(re_e) = rat_expr(re) {
                                return Value::Expr(re_e);
                            }
                        } else if re.abs() < 1e-15 * im.abs().max(1.0) {
                            if let Some(im_e) = rat_expr(im) {
                                return Value::Expr(Expr::mul(im_e, Expr::i()));
                            }
                        } else if let (Some(re_e), Some(im_e)) = (rat_expr(re), rat_expr(im)) {
                            return Value::Expr(Expr::add(re_e, Expr::mul(im_e, Expr::i())));
                        }
                    }
                    if let Some(f) = resolved.eval(&std::collections::HashMap::new())
                        && f.is_finite()
                        && let Some(r) = crate::parser::parse_exact_rational(&format!("{f}"))
                    {
                        return Value::Expr(Expr::Const(r));
                    }
                }
                v.clone()
            }
            match args.as_slice() {
                [v] => Ok(eval_float_val(env, v)),
                _ => Err(EvalError::Runtime("float expects 1 arg".into())),
            }
        }
        "float_eps" => Ok(Value::Expr(
            crate::parser::parse_exact_rational(&format!("{}", f64::EPSILON))
                .map(Expr::Const)
                .unwrap_or_else(|| Expr::int(0)),
        )),
        "lhs" => match args.as_slice() {
            [v] => match v {
                Value::Rel(_, l, _) | Value::Eq(l, _) => Ok((**l).clone()),
                _ => Ok(Value::Call("lhs".into(), args)),
            },
            _ => Err(EvalError::Runtime("lhs expects 1 arg".into())),
        },
        "rhs" => match args.as_slice() {
            [v] => match v {
                Value::Rel(_, _, r) | Value::Eq(_, r) => Ok((**r).clone()),
                _ => Ok(Value::Call("rhs".into(), args)),
            },
            _ => Err(EvalError::Runtime("rhs expects 1 arg".into())),
        },
        "complex_float_approx_equal" => match args.as_slice() {
            [a, b] => {
                fn c64_of(env: &Env, v: &Value) -> Option<(f64, f64)> {
                    #[cfg(feature = "complex")]
                    {
                        let e = env.resolve_expr(&v.as_expr()?);
                        let z = crate::complex::numeric::eval_complex_f64(
                            &e,
                            &std::collections::HashMap::new(),
                        )?;
                        Some((z.re, z.im))
                    }
                    #[cfg(not(feature = "complex"))]
                    {
                        let _ = env;
                        Some((v.as_f64()?, 0.0))
                    }
                }
                let tol = env
                    .get_var("float_approx_equal_tolerance")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1e-12);
                let close = |x: (f64, f64), y: (f64, f64)| -> bool {
                    let dr = (x.0 - y.0).abs();
                    let di = (x.1 - y.1).abs();
                    let mag = x.0.hypot(x.1).max(y.0.hypot(y.1)).max(1.0);
                    let br = tol
                        * x.0.abs().max(y.0.abs()).max(if x.0 == 0.0 || y.0 == 0.0 {
                            mag
                        } else {
                            1e-300
                        });
                    let bi = tol
                        * x.1.abs().max(y.1.abs()).max(if x.1 == 0.0 || y.1 == 0.0 {
                            mag
                        } else {
                            1e-300
                        });
                    dr <= br && di <= bi
                };
                match (a, b) {
                    (Value::List(xs), Value::List(ys)) if xs.len() == ys.len() => {
                        let pair_match = |x: &Value, y: &Value| -> bool {
                            match (x, y) {
                                (Value::Rel(RelOp::Eq, lx, rx), Value::Rel(RelOp::Eq, ly, ry)) => {
                                    lx == ly
                                        && matches!(
                                            (c64_of(env, rx), c64_of(env, ry)),
                                            (Some(cx), Some(cy)) if close(cx, cy)
                                        )
                                }
                                _ => matches!(
                                    (c64_of(env, x), c64_of(env, y)),
                                    (Some(cx), Some(cy)) if close(cx, cy)
                                ),
                            }
                        };
                        let mut used = vec![false; ys.len()];
                        let ok = xs.iter().all(|x| {
                            if let Some(j) = ys
                                .iter()
                                .enumerate()
                                .position(|(j, y)| !used[j] && pair_match(x, y))
                            {
                                used[j] = true;
                                true
                            } else {
                                false
                            }
                        });
                        Ok(Value::Bool(ok))
                    }
                    _ => match (c64_of(env, a), c64_of(env, b)) {
                        (Some(cx), Some(cy)) => Ok(Value::Bool(close(cx, cy))),
                        _ => Ok(Value::Call("complex_float_approx_equal".into(), args)),
                    },
                }
            }
            _ => Err(EvalError::Runtime(
                "complex_float_approx_equal expects 2 args".into(),
            )),
        },
        "float_approx_equal" => match args.as_slice() {
            [a, b] => {
                let tol = env
                    .get_var("float_approx_equal_tolerance")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1e-12);
                fn f64_of(env: &Env, v: &Value) -> Option<f64> {
                    if let Some(x) = v.as_f64() {
                        return Some(x);
                    }
                    let e = env.resolve_expr(&v.as_expr()?);
                    e.eval(&std::collections::HashMap::new())
                }
                fn approx_eq(env: &Env, a: &Value, b: &Value, tol: f64) -> Option<bool> {
                    match (a, b) {
                        (Value::List(xs), Value::List(ys)) => {
                            if xs.len() != ys.len() {
                                return Some(false);
                            }
                            for (x, y) in xs.iter().zip(ys.iter()) {
                                if !approx_eq(env, x, y, tol)? {
                                    return Some(false);
                                }
                            }
                            Some(true)
                        }
                        (Value::Rel(RelOp::Eq, lx, rx), Value::Rel(RelOp::Eq, ly, ry)) => {
                            Some(lx == ly && approx_eq(env, rx, ry, tol)?)
                        }
                        _ => {
                            let x = f64_of(env, a)?;
                            let y = f64_of(env, b)?;
                            if x == y {
                                return Some(true);
                            }
                            let diff = (x - y).abs();
                            let bound = tol * x.abs().max(y.abs()).max(1e-300);
                            Some(diff <= bound)
                        }
                    }
                }
                match approx_eq(env, a, b, tol) {
                    Some(ok) => Ok(Value::Bool(ok)),
                    None => Ok(Value::Call("float_approx_equal".into(), args)),
                }
            }
            _ => Err(EvalError::Runtime(
                "float_approx_equal expects 2 args".into(),
            )),
        },
        "sconcat" => {
            let mut out = String::new();
            for a in args {
                out.push_str(&a.to_maxima_string());
            }
            Ok(Value::Str(out))
        }
        "concat" => {
            let mut out = String::new();
            for a in args {
                out.push_str(&a.to_maxima_string());
            }
            Ok(Value::Symbol(out))
        }
        "unicode" => match args.as_slice() {
            [v] => {
                if let Some(code) = v.as_i64()
                    && code >= 0
                    && let Some(ch) = char::from_u32(code as u32)
                {
                    return Ok(Value::Str(ch.to_string()));
                }
                Err(EvalError::Runtime(
                    "unicode expects valid code point".into(),
                ))
            }
            _ => Err(EvalError::Runtime("unicode expects 1 arg".into())),
        },
        "parse_string" => match args.as_slice() {
            [Value::Str(s)] => {
                let stmt = crate::eval::parser::parse_stmt_with_ibase(s, env.ibase)
                    .map_err(|e| EvalError::Parse(e.to_string()))?;
                Ok(Value::Quoted(Box::new(stmt)))
            }
            _ => Err(EvalError::Runtime("parse_string expects a string".into())),
        },
        "diagmatrix" if args.len() == 2 => {
            if let Some(n) = args[0].as_i64()
                && (0..=200).contains(&n)
            {
                let n = n as usize;
                let mut rows = Vec::with_capacity(n);
                for i in 0..n {
                    let mut row = Vec::with_capacity(n);
                    for j in 0..n {
                        row.push(if i == j {
                            args[1].clone()
                        } else {
                            Value::Expr(Expr::int(0))
                        });
                    }
                    rows.push(row);
                }
                Ok(Value::Matrix(rows))
            } else {
                Ok(Value::Call("diagmatrix".to_string(), args))
            }
        }
        "determinant" if args.len() == 1 => match &args[0] {
            Value::Matrix(rows) => {
                let expr_rows: Option<Vec<Vec<Expr>>> = rows
                    .iter()
                    .map(|r| r.iter().map(Value::as_expr).collect())
                    .collect();
                if let Some(er) = expr_rows
                    && let Ok(m) = crate::matrix::Matrix::new(er)
                    && let Ok(d) = crate::matrix::determinant(&m)
                {
                    Ok(Value::Expr(d))
                } else {
                    Ok(Value::Call("determinant".to_string(), args))
                }
            }
            v => {
                if let Some(e) = v.as_expr()
                    && crate::assume::scalarp(&env.assumptions, &e)
                {
                    Ok(v.clone())
                } else {
                    Ok(Value::Call("determinant".to_string(), args))
                }
            }
        },
        "realpart" | "imagpart" | "rectform" | "conjugate" | "cabs" | "carg" | "trigreduce"
        | "trigsimp" | "trigexpand" | "exponentialize" | "demoivre"
            if args.len() == 1 =>
        {
            fn go(env: &mut Env, name: &str, v: &Value) -> Value {
                if let Value::List(items) = v {
                    return Value::List(items.iter().map(|i| go(env, name, i)).collect());
                }
                let Some(e) = v.as_expr() else {
                    return Value::Call(name.to_string(), vec![v.clone()]);
                };
                let e = env.resolve_expr(&e);
                Value::Expr(match name {
                    "realpart" => {
                        if matches!(&e, Expr::Var(_))
                            && crate::assume::featurep(&env.assumptions, &e, PropertyKind::Complex)
                            && !crate::assume::featurep(&env.assumptions, &e, PropertyKind::Real)
                        {
                            if crate::assume::featurep(
                                &env.assumptions,
                                &e,
                                PropertyKind::Imaginary,
                            ) {
                                Expr::int(0)
                            } else {
                                Expr::Call("realpart".to_string(), vec![e])
                            }
                        } else {
                            crate::complex::realpart(&e)
                        }
                    }
                    "imagpart" => {
                        if matches!(&e, Expr::Var(_))
                            && crate::assume::featurep(&env.assumptions, &e, PropertyKind::Complex)
                            && !crate::assume::featurep(&env.assumptions, &e, PropertyKind::Real)
                        {
                            Expr::Call("imagpart".to_string(), vec![e])
                        } else {
                            crate::complex::imagpart(&e)
                        }
                    }
                    "rectform" => match &e {
                        Expr::Call(n, xs) if n == "signum" && xs.len() == 1 => {
                            let z = &xs[0];
                            let (rp, ip) = crate::complex::rectform(z);
                            if !ip.is_zero() {
                                let norm = Expr::sqrt(Expr::add(
                                    Expr::pow(rp, Expr::int(2)),
                                    Expr::pow(ip, Expr::int(2)),
                                ));
                                crate::complex::rectform_expr(&Expr::div(z.clone(), norm))
                            } else {
                                e.clone()
                            }
                        }
                        _ => crate::complex::rectform_expr(&e),
                    },
                    "conjugate" => crate::complex::conjugate_with_assumptions(&e, &env.assumptions),
                    "cabs" => crate::complex::cabs(&e),
                    "carg" => crate::complex::carg_with_assumptions(&e, &env.assumptions),
                    "trigreduce" => crate::maxima_ops::trigreduce(&e),
                    "trigsimp" => crate::maxima_ops::trigsimp(&e),
                    "trigexpand" => crate::maxima_ops::trigexpand(&e),
                    "exponentialize" => crate::maxima_ops::exponentialize(&e),
                    _ => crate::maxima_ops::demoivre(&e),
                })
            }
            Ok(go(env, name, &args[0]))
        }
        "sin" | "cos" | "tan" | "exp" | "ln" | "log" | "sqrt" | "sinh" | "cosh" | "tanh"
        | "asin" | "acos" | "atan" | "asinh" | "acosh" | "atanh" | "abs" => {
            if args.len() != 1 {
                return Ok(Value::Call(name.to_string(), args));
            }
            if env.listarith
                && let Value::List(ref items) = args[0]
            {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    out.push(call_builtin(env, name, vec![it.clone()])?);
                }
                return Ok(Value::List(out));
            }
            if name == "abs"
                && let Value::Rel(op, ref l, ref r) = args[0]
            {
                let lv = call_builtin(env, name, vec![l.as_ref().clone()])?;
                let rv = call_builtin(env, name, vec![r.as_ref().clone()])?;
                return Ok(Value::Rel(op, Box::new(lv), Box::new(rv)));
            }
            let Some(e) = args[0].as_expr() else {
                return Ok(Value::Call(name.to_string(), args));
            };
            let arg = env.resolve_expr(&e);
            #[cfg(feature = "bfloat")]
            if matches!(arg, Expr::Bfloat(_)) {
                let raw_expr = match name {
                    "sin" => Expr::sin(arg),
                    "cos" => Expr::cos(arg),
                    "tan" => Expr::tan(arg),
                    "exp" => Expr::exp(arg),
                    "ln" | "log" => Expr::ln(arg),
                    "sqrt" => Expr::sqrt(arg),
                    "sinh" => Expr::sinh(arg),
                    "cosh" => Expr::cosh(arg),
                    "tanh" => Expr::tanh(arg),
                    "asin" => Expr::asin(arg),
                    "acos" => Expr::acos(arg),
                    "atan" => Expr::atan(arg),
                    "abs" => Expr::abs(arg),
                    _ => return Ok(Value::Call(name.to_string(), vec![Value::Expr(arg)])),
                };
                let prec = env
                    .get_var("fpprec")
                    .and_then(|v| v.as_i64())
                    .filter(|&n| n > 0)
                    .map(|n| n as usize);
                return Ok(Value::Expr(crate::bfloat::bfloat(&raw_expr, prec)));
            }
            if env.is_numer()
                && let Some(val) = arg.eval(&std::collections::HashMap::new())
            {
                let f = match name {
                    "sin" => val.sin(),
                    "cos" => val.cos(),
                    "tan" => val.tan(),
                    "exp" => val.exp(),
                    "ln" | "log" => val.ln(),
                    "sqrt" => val.sqrt(),
                    "sinh" => val.sinh(),
                    "cosh" => val.cosh(),
                    "tanh" => val.tanh(),
                    "asin" => val.asin(),
                    "acos" => val.acos(),
                    "atan" => val.atan(),
                    "asinh" => val.asinh(),
                    "acosh" => val.acosh(),
                    "atanh" => val.atanh(),
                    "abs" => val.abs(),
                    _ => unreachable!(),
                };
                if f.is_finite()
                    && let Some(r) = crate::parser::parse_exact_rational(&format!("{f}"))
                {
                    return Ok(Value::Expr(Expr::Const(r)));
                }
            }
            if (name == "log" || name == "ln") && arg == Expr::int(0) {
                return Err(EvalError::Runtime("log(0) is undefined".into()));
            }
            #[cfg(feature = "complex")]
            if name == "log" || name == "ln" {
                let lognegint = matches!(env.get_var("lognegint"), Some(Value::Bool(true)));
                if lognegint {
                    if let Some(r) = crate::simp::as_const_rat(&arg)
                        && num_traits::Signed::is_negative(&r)
                        && r.is_integer()
                    {
                        let pos = Expr::Const(-r);
                        let ctx = env.simp_ctx();
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &Expr::add(Expr::ln(pos), Expr::mul(Expr::i(), Expr::pi())),
                            &ctx,
                        )));
                    }
                    if let Expr::Neg(inner) = &arg
                        && matches!(inner.as_ref(), Expr::E)
                        && env.logexpand != crate::simp::LogExpandMode::False
                    {
                        let ctx = env.simp_ctx();
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &Expr::add(Expr::int(1), Expr::mul(Expr::i(), Expr::pi())),
                            &ctx,
                        )));
                    }
                }
                #[cfg(feature = "bfloat")]
                if let Expr::Neg(inner) = &arg
                    && let Expr::Bfloat(bf) = inner.as_ref()
                    && bf.value > dashu_float::DBig::ZERO
                {
                    let prec = env
                        .get_var("fpprec")
                        .and_then(|v| v.as_i64())
                        .filter(|&n| n > 0)
                        .map(|n| n as usize);
                    let mag = crate::bfloat::bfloat(&Expr::ln(inner.as_ref().clone()), prec);
                    let ipi = Expr::mul(crate::bfloat::bfloat(&Expr::pi(), prec), Expr::i());
                    let ctx = env.simp_ctx();
                    return Ok(Value::Expr(crate::simp::simp_with_ctx(
                        &Expr::add(mag, ipi),
                        &ctx,
                    )));
                }
            }
            let ctx = env.simp_ctx();
            let raw_expr = match name {
                "sin" => Expr::sin(arg),
                "cos" => Expr::cos(arg),
                "tan" => Expr::tan(arg),
                "exp" => Expr::exp(arg),
                "ln" | "log" => Expr::ln(arg),
                "sqrt" => Expr::sqrt(arg),
                "sinh" => Expr::sinh(arg),
                "cosh" => Expr::cosh(arg),
                "tanh" => Expr::tanh(arg),
                "asin" => Expr::asin(arg),
                "acos" => Expr::acos(arg),
                "atan" => Expr::atan(arg),
                "asinh" => {
                    if env.logarc {
                        Expr::ln(Expr::add(
                            arg.clone(),
                            Expr::sqrt(Expr::add(Expr::pow(arg, Expr::int(2)), Expr::int(1))),
                        ))
                    } else {
                        Expr::Call("asinh".to_string(), vec![arg])
                    }
                }
                "acosh" => {
                    if env.logarc {
                        Expr::ln(Expr::add(
                            arg.clone(),
                            Expr::sqrt(Expr::sub(Expr::pow(arg, Expr::int(2)), Expr::int(1))),
                        ))
                    } else {
                        Expr::Call("acosh".to_string(), vec![arg])
                    }
                }
                "atanh" => {
                    if env.logarc {
                        Expr::mul(
                            Expr::frac(1, 2),
                            Expr::ln(Expr::div(
                                Expr::add(Expr::int(1), arg.clone()),
                                Expr::sub(Expr::int(1), arg),
                            )),
                        )
                    } else {
                        Expr::Call("atanh".to_string(), vec![arg])
                    }
                }
                "abs" => Expr::abs(arg),
                _ => unreachable!(),
            };
            if let Value::Taylor(_, ref info) = args[0]
                && let Some(Value::List(xs)) = info.first()
                && xs.len() >= 3
                && let (Some(var), Some(pt), Some(ord)) =
                    (xs[0].as_symbol_name(), xs[1].as_expr(), xs[2].as_i64())
                && let Some(expanded) = crate::series::taylor(&raw_expr, var, &pt, ord)
            {
                return Ok(Value::Taylor(
                    Box::new(crate::simp::simp_with_ctx(&expanded, &ctx)),
                    info.clone(),
                ));
            }
            let simplified = crate::simp::simp_with_ctx(&raw_expr, &ctx);
            Ok(Value::Expr(simplified))
        }
        "sec" | "csc" | "cot" | "sech" | "csch" | "coth" | "asec" | "acsc" | "acot" | "asech"
        | "acsch" | "acoth" => {
            if args.len() != 1 {
                return Ok(Value::Call(name.to_string(), args));
            }
            if env.listarith
                && let Value::List(ref items) = args[0]
            {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    out.push(call_builtin(env, name, vec![it.clone()])?);
                }
                return Ok(Value::List(out));
            }
            let Some(e) = args[0].as_expr() else {
                return Ok(Value::Call(name.to_string(), args));
            };
            let arg = env.resolve_expr(&e);
            let ctx = env.simp_ctx();
            if let Some(res) = crate::simp::trig::expand_reciprocal_trig(name, &arg, &ctx) {
                Ok(Value::Expr(res))
            } else {
                Ok(Value::Call(name.to_string(), args))
            }
        }
        "atan2" => {
            if args.len() != 2 {
                return Err(EvalError::Runtime("atan2 expects 2 args".into()));
            }
            if let (Some(y), Some(x)) = (args[0].as_expr(), args[1].as_expr()) {
                let ry = env.resolve_expr(&y);
                let rx = env.resolve_expr(&x);
                let ctx = env.simp_ctx();
                match crate::simp::power::simp_atan2(&ry, &rx, &ctx) {
                    Ok(e) => Ok(Value::Expr(e)),
                    Err(msg) => Err(EvalError::Runtime(msg.to_string())),
                }
            } else {
                Ok(Value::Call("atan2".to_string(), args))
            }
        }
        "sqrtdenest" => {
            if args.len() != 1 {
                return Err(EvalError::Runtime("sqrtdenest expects 1 arg".into()));
            }
            if let Some(e) = args[0].as_expr() {
                let re = env.resolve_expr(&e);
                Ok(Value::Expr(crate::simp::sqrtdenest(&re)))
            } else {
                Ok(args[0].clone())
            }
        }
        "logarc" => {
            if args.len() != 1 {
                return Err(EvalError::Runtime("logarc expects 1 arg".into()));
            }
            if let Some(e) = args[0].as_expr() {
                let re = env.resolve_expr(&e);
                Ok(Value::Expr(crate::simp::trig::logarc(&re)))
            } else {
                Ok(args[0].clone())
            }
        }
        "compare" => match args.as_slice() {
            [a, b] => {
                fn normalize_inf_expr(e: &Expr) -> Expr {
                    match e {
                        Expr::Neg(inner) => match inner.as_ref() {
                            Expr::Var(s) if s == "minf" => Expr::Var("inf".to_string()),
                            Expr::Var(s) if s == "inf" => Expr::Var("minf".to_string()),
                            _ => e.clone(),
                        },
                        Expr::Add(l, r) => {
                            let ln = normalize_inf_expr(l);
                            let rn = normalize_inf_expr(r);
                            let l_inf = matches!(&ln, Expr::Var(s) if s == "inf");
                            let r_inf = matches!(&rn, Expr::Var(s) if s == "inf");
                            let l_minf = matches!(&ln, Expr::Var(s) if s == "minf");
                            let r_minf = matches!(&rn, Expr::Var(s) if s == "minf");
                            if (l_inf && !r_minf) || (r_inf && !l_minf) {
                                return Expr::Var("inf".to_string());
                            }
                            if (l_minf && !r_inf) || (r_minf && !l_inf) {
                                return Expr::Var("minf".to_string());
                            }
                            e.clone()
                        }
                        _ => e.clone(),
                    }
                }
                fn contains_imag_atom(e: &Expr) -> bool {
                    match e {
                        #[cfg(feature = "complex")]
                        Expr::I => true,
                        Expr::Var(s) if s == "%i" => true,
                        Expr::Neg(x)
                        | Expr::Abs(x)
                        | Expr::Sqrt(x)
                        | Expr::Exp(x)
                        | Expr::Ln(x)
                        | Expr::Sin(x)
                        | Expr::Cos(x)
                        | Expr::Tan(x)
                        | Expr::Sinh(x)
                        | Expr::Cosh(x)
                        | Expr::Tanh(x)
                        | Expr::Asin(x)
                        | Expr::Acos(x)
                        | Expr::Atan(x)
                        | Expr::Factorial(x) => contains_imag_atom(x),
                        Expr::Add(l, r)
                        | Expr::Sub(l, r)
                        | Expr::Mul(l, r)
                        | Expr::Div(l, r)
                        | Expr::Pow(l, r)
                        | Expr::Atan2(l, r) => contains_imag_atom(l) || contains_imag_atom(r),
                        Expr::Call(_, xs) => xs.iter().any(contains_imag_atom),
                        _ => false,
                    }
                }
                if matches!(a, Value::Rel(_, _, _) | Value::Eq(_, _))
                    || matches!(b, Value::Rel(_, _, _) | Value::Eq(_, _))
                {
                    return Ok(if a == b {
                        Value::Str("=".to_string())
                    } else {
                        Value::Symbol("notcomparable".to_string())
                    });
                }
                if matches!(
                    a,
                    Value::List(_)
                        | Value::Matrix(_)
                        | Value::Set(_)
                        | Value::Bool(_)
                        | Value::Str(_)
                ) || matches!(
                    b,
                    Value::List(_)
                        | Value::Matrix(_)
                        | Value::Set(_)
                        | Value::Bool(_)
                        | Value::Str(_)
                ) {
                    return Ok(Value::Symbol("notcomparable".to_string()));
                }
                let (Some(ea_raw), Some(eb_raw)) = (a.as_expr(), b.as_expr()) else {
                    return Ok(Value::Symbol("unknown".to_string()));
                };
                let ctx = env.simp_ctx();
                let ea = normalize_inf_expr(&crate::simp::simp_with_ctx(
                    &env.resolve_expr(&ea_raw),
                    &ctx,
                ));
                let eb = normalize_inf_expr(&crate::simp::simp_with_ctx(
                    &env.resolve_expr(&eb_raw),
                    &ctx,
                ));
                let is_bad = |e: &Expr| matches!(e, Expr::Var(s) if matches!(s.as_str(), "infinity" | "und" | "ind"));
                if is_bad(&ea) || is_bad(&eb) {
                    return Ok(Value::Symbol("notcomparable".to_string()));
                }
                if ea == eb {
                    return Ok(Value::Str("=".to_string()));
                }
                let a_is_inf = matches!(&ea, Expr::Var(s) if s == "inf");
                let a_is_minf = matches!(&ea, Expr::Var(s) if s == "minf");
                let b_is_inf = matches!(&eb, Expr::Var(s) if s == "inf");
                let b_is_minf = matches!(&eb, Expr::Var(s) if s == "minf");

                let sa = env.assumptions.csign_mode(&ea);
                let sb = env.assumptions.csign_mode(&eb);
                let is_nonreal = |e: &Expr, s: Sign| -> bool {
                    if matches!(s, Sign::Complex | Sign::Imaginary) {
                        return true;
                    }
                    #[cfg(feature = "complex")]
                    {
                        if contains_imag_atom(e) {
                            let ip = crate::simp::simp_with_ctx(&crate::complex::imagpart(e), &ctx);
                            if !ip.is_zero() {
                                return true;
                            }
                            if matches!(e, Expr::Call(n, _) if n == "max" || n == "min")
                                || format!("{e}").contains("max(")
                                || format!("{e}").contains("min(")
                            {
                                return true;
                            }
                        }
                    }
                    let _ = e;
                    false
                };
                if is_nonreal(&ea, sa) || is_nonreal(&eb, sb) {
                    return Ok(Value::Symbol("notcomparable".to_string()));
                }
                if a_is_inf {
                    return Ok(Value::Str(">".to_string()));
                }
                if a_is_minf {
                    return Ok(Value::Str("<".to_string()));
                }
                if b_is_inf {
                    return Ok(Value::Str("<".to_string()));
                }
                if b_is_minf {
                    return Ok(Value::Str(">".to_string()));
                }
                let diff = crate::simp::simp_with_ctx(&Expr::sub(ea.clone(), eb.clone()), &ctx);
                if matches!(&eb, Expr::Abs(x) if **x == ea) {
                    return Ok(Value::Str("<=".to_string()));
                }
                if matches!(&ea, Expr::Abs(x) if **x == eb) {
                    return Ok(Value::Str(">=".to_string()));
                }
                let s = env.assumptions.csign_mode(&diff);
                let out = match s {
                    Sign::Pos => Value::Str(">".to_string()),
                    Sign::Neg => Value::Str("<".to_string()),
                    Sign::Zero => Value::Str("=".to_string()),
                    Sign::NonNeg => Value::Str(">=".to_string()),
                    Sign::NonPos => Value::Str("<=".to_string()),
                    Sign::NonZero => Value::Str("#".to_string()),
                    Sign::Complex | Sign::Imaginary => Value::Symbol("notcomparable".to_string()),
                    Sign::Unknown => Value::Symbol("unknown".to_string()),
                };
                Ok(out)
            }
            _ => Err(EvalError::Runtime("compare expects 2 args".into())),
        },
        "charfun" => match args.as_slice() {
            [pred] => match crate::eval::control::eval_predicate(env, pred) {
                Some(true) => Ok(Value::int(1)),
                Some(false) => Ok(Value::int(0)),
                None => {
                    let arg = match pred {
                        Value::Expr(e) => {
                            Value::Expr(crate::simp::simp_with_ctx(e, &env.simp_ctx()))
                        }
                        other => other.clone(),
                    };
                    Ok(Value::Call("charfun".to_string(), vec![arg]))
                }
            },
            _ => Err(EvalError::Runtime("charfun expects 1 arg".into())),
        },
        "rationalize" => match args.as_slice() {
            [v] => {
                fn rat_expr(e: &Expr) -> Expr {
                    match e {
                        #[cfg(feature = "bfloat")]
                        Expr::Bfloat(bf) => {
                            crate::parser::parse_exact_rational(&bf.value.to_string())
                                .map(Expr::Const)
                                .unwrap_or_else(|| Expr::Bfloat(bf.clone()))
                        }
                        Expr::Neg(a) => Expr::neg(rat_expr(a)),
                        Expr::Abs(a) => Expr::abs(rat_expr(a)),
                        Expr::Sqrt(a) => Expr::sqrt(rat_expr(a)),
                        Expr::Exp(a) => Expr::exp(rat_expr(a)),
                        Expr::Ln(a) => Expr::ln(rat_expr(a)),
                        Expr::Sin(a) => Expr::sin(rat_expr(a)),
                        Expr::Cos(a) => Expr::cos(rat_expr(a)),
                        Expr::Tan(a) => Expr::tan(rat_expr(a)),
                        Expr::Sinh(a) => Expr::sinh(rat_expr(a)),
                        Expr::Cosh(a) => Expr::cosh(rat_expr(a)),
                        Expr::Tanh(a) => Expr::tanh(rat_expr(a)),
                        Expr::Asin(a) => Expr::asin(rat_expr(a)),
                        Expr::Acos(a) => Expr::acos(rat_expr(a)),
                        Expr::Atan(a) => Expr::atan(rat_expr(a)),
                        Expr::Factorial(a) => Expr::Factorial(Box::new(rat_expr(a))),
                        Expr::Add(a, b) => Expr::add(rat_expr(a), rat_expr(b)),
                        Expr::Sub(a, b) => Expr::sub(rat_expr(a), rat_expr(b)),
                        Expr::Mul(a, b) => Expr::mul(rat_expr(a), rat_expr(b)),
                        Expr::Div(a, b) => Expr::div(rat_expr(a), rat_expr(b)),
                        Expr::Pow(a, b) => Expr::pow(rat_expr(a), rat_expr(b)),
                        Expr::Atan2(a, b) => {
                            Expr::Atan2(Box::new(rat_expr(a)), Box::new(rat_expr(b)))
                        }
                        Expr::Matrix(rows) => Expr::Matrix(
                            rows.iter()
                                .map(|r| r.iter().map(rat_expr).collect())
                                .collect(),
                        ),
                        Expr::Call(n, xs) => {
                            Expr::Call(n.clone(), xs.iter().map(rat_expr).collect())
                        }
                        other => other.clone(),
                    }
                }
                fn rat_val(env: &Env, v: &Value) -> Value {
                    match v {
                        Value::List(items) => {
                            Value::List(items.iter().map(|it| rat_val(env, it)).collect())
                        }
                        Value::Matrix(rows) => Value::Matrix(
                            rows.iter()
                                .map(|r| r.iter().map(|c| rat_val(env, c)).collect())
                                .collect(),
                        ),
                        Value::Rel(op, l, r) => {
                            Value::Rel(*op, Box::new(rat_val(env, l)), Box::new(rat_val(env, r)))
                        }
                        Value::Eq(l, r) => {
                            Value::Eq(Box::new(rat_val(env, l)), Box::new(rat_val(env, r)))
                        }
                        Value::Call(n, xs) => {
                            Value::Call(n.clone(), xs.iter().map(|x| rat_val(env, x)).collect())
                        }
                        Value::Expr(e) => {
                            let converted = rat_expr(e);
                            Value::Expr(crate::simp::simp_with_ctx(&converted, &env.simp_ctx()))
                        }
                        other => other.clone(),
                    }
                }
                Ok(rat_val(env, v))
            }
            _ => Err(EvalError::Runtime("rationalize expects 1 arg".into())),
        },
        "unit_step" => match args.as_slice() {
            [v] => {
                if env.listarith
                    && let Value::List(ref items) = *v
                {
                    let mut out = Vec::with_capacity(items.len());
                    for it in items {
                        out.push(call_builtin(env, name, vec![it.clone()])?);
                    }
                    return Ok(Value::List(out));
                }
                if let Some(e) = v.as_expr() {
                    let re = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                    return match env.assumptions.csign_mode(&re) {
                        Sign::Pos => Ok(Value::int(1)),
                        Sign::Neg | Sign::Zero | Sign::NonPos => Ok(Value::int(0)),
                        _ => Ok(Value::Call("unit_step".to_string(), vec![Value::Expr(re)])),
                    };
                }
                Ok(Value::Call("unit_step".to_string(), args))
            }
            _ => Err(EvalError::Runtime("unit_step expects 1 arg".into())),
        },
        "lmax" | "lmin" => match args.as_slice() {
            [Value::List(items)] => {
                let target_fn = if name == "lmax" { "max" } else { "min" };
                call_builtin(env, target_fn, items.clone())
            }
            [Value::Set(items)] => {
                let target_fn = if name == "lmax" { "max" } else { "min" };
                call_builtin(env, target_fn, items.iter().cloned().collect())
            }
            _ => Err(EvalError::Runtime(format!("{name} expects a list or set"))),
        },
        "signum" => {
            if args.len() != 1 {
                return Err(EvalError::Runtime("signum expects 1 arg".into()));
            }
            if let Value::Call(ref fn_name, ref fn_args) = args[0]
                && fn_name == "signum"
                && fn_args.len() == 1
            {
                return Ok(args[0].clone());
            }
            if env.listarith
                && let Value::List(ref items) = args[0]
            {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    out.push(call_builtin(env, name, vec![it.clone()])?);
                }
                return Ok(Value::List(out));
            }
            if let Some(e) = args[0].as_expr() {
                let re = crate::simp::simp_with_ctx(&env.resolve_expr(&e), &env.simp_ctx());
                let ctx = env.simp_ctx();
                if let Some(res) = crate::simp::power::simp_signum(&re, &ctx) {
                    return Ok(Value::Expr(res));
                }
                // Complex constant normalization: `signum(z) = z / |z|` for non-zero constant complex z.
                #[cfg(feature = "complex")]
                if re.variables().is_empty()
                    && crate::eval::value::expr_to_maxima_string(&re).contains("%i")
                {
                    let (rp, ip) = crate::complex::rectform(&re);
                    let norm2 = crate::simp::simp_with_ctx(
                        &Expr::add(Expr::pow(rp, Expr::int(2)), Expr::pow(ip, Expr::int(2))),
                        &ctx,
                    );
                    if !norm2.is_zero() {
                        let norm = crate::simp::simp_with_ctx(&Expr::sqrt(norm2), &ctx);
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &Expr::div(re, norm),
                            &ctx,
                        )));
                    }
                }
                // Multiplicative sign pullout: `signum(p * x) -> signum(x)`, `signum(n * x) -> -signum(x)`.
                let factors = crate::simp::flatten_mul(&re);
                if factors.len() > 1 {
                    let mut sign = 1i8;
                    let mut rest = Vec::new();
                    let mut changed = false;
                    for f in factors {
                        if let Some(s) = crate::simp::power::simp_signum(&f, &ctx) {
                            if s.is_one() {
                                changed = true;
                                continue;
                            }
                            if s == Expr::int(-1) {
                                sign = -sign;
                                changed = true;
                                continue;
                            }
                            if s.is_zero() {
                                return Ok(Value::Expr(Expr::int(0)));
                            }
                        }
                        rest.push(f);
                    }
                    if changed && !rest.is_empty() {
                        let rem = rest
                            .into_iter()
                            .reduce(Expr::mul)
                            .unwrap_or_else(|| Expr::int(1));
                        let inner = call_builtin(env, "signum", vec![Value::Expr(rem)])?;
                        return if sign < 0 {
                            crate::eval::control::eval_neg(inner)
                        } else {
                            Ok(inner)
                        };
                    }
                }
                // Canonical odd symmetry: `signum(-a) -> -signum(a)`, `signum(b - a) -> -signum(a - b)`.
                if let Expr::Neg(inner) = re {
                    return Ok(Value::Expr(Expr::neg(Expr::Call(
                        "signum".to_string(),
                        vec![*inner],
                    ))));
                }
                if let Some(neg_re) = canonical_odd_negate(&re, &ctx) {
                    return Ok(Value::Expr(Expr::neg(Expr::Call(
                        "signum".to_string(),
                        vec![neg_re],
                    ))));
                }
                return Ok(Value::Call("signum".to_string(), vec![Value::Expr(re)]));
            }
            Ok(Value::Call("signum".to_string(), args))
        }
        "floor" | "ceiling" | "round" | "truncate" => {
            if args.len() != 1 {
                return Err(EvalError::Runtime(format!("{name} expects 1 arg")));
            }
            fn eval_rounding_val(env: &Env, name: &str, v: &Value) -> Value {
                if env.listarith
                    && let Value::List(items) = v
                {
                    return Value::List(
                        items
                            .iter()
                            .map(|it| eval_rounding_val(env, name, it))
                            .collect(),
                    );
                }
                // Idempotence: round(floor(x)) = floor(x), round(round(x)) = round(x), etc.
                if let Value::Call(inner_name, inner_args) = v
                    && inner_args.len() == 1
                    && matches!(
                        inner_name.as_str(),
                        "floor" | "ceiling" | "round" | "truncate"
                    )
                {
                    return v.clone();
                }
                let Some(e) = v.as_expr() else {
                    return Value::Call(name.to_string(), vec![v.clone()]);
                };
                let re = env.resolve_expr(&e);
                let re = crate::simp::simp_with_ctx(&re, &env.simp_ctx());

                // Exact rational constant.
                if let Some(r) = crate::simp::as_const_rat(&re) {
                    let n = match name {
                        "floor" => crate::simp::power::floor_rat(&r),
                        "ceiling" => crate::simp::power::ceiling_rat(&r),
                        "round" => crate::simp::power::round_rat(&r),
                        "truncate" => crate::simp::power::truncate_rat(&r),
                        _ => unreachable!(),
                    };
                    return Value::Expr(Expr::Const(num_rational::BigRational::from_integer(n)));
                }

                // Bigfloat constant (including negated bigfloat).
                #[cfg(feature = "bfloat")]
                {
                    let bf_opt = match &re {
                        Expr::Bfloat(bf) => Some((bf, false)),
                        Expr::Neg(inner) => match inner.as_ref() {
                            Expr::Bfloat(bf) => Some((bf, true)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((bf, negated)) = bf_opt {
                        if bf.value == dashu_float::DBig::ZERO {
                            return Value::Expr(Expr::int(0));
                        }
                        let signed = if negated {
                            -bf.value.clone()
                        } else {
                            bf.value.clone()
                        };
                        let trunc_db = signed.clone().trunc();
                        let frac_db = signed.clone().fract();
                        let exact_int = trunc_db
                            .to_int()
                            .value()
                            .to_string()
                            .parse::<num_bigint::BigInt>()
                            .ok();
                        if let Some(mut n) = exact_int {
                            let is_frac_zero = frac_db == dashu_float::DBig::ZERO;
                            let is_frac_neg = frac_db < dashu_float::DBig::ZERO;
                            match name {
                                "truncate" => {}
                                "floor" if is_frac_neg => {
                                    n -= 1;
                                }
                                "ceiling" if !is_frac_zero && !is_frac_neg => {
                                    n += 1;
                                }
                                "round" => {
                                    use dashu_float::ops::Abs;
                                    use std::cmp::Ordering;
                                    use std::str::FromStr;
                                    let abs_frac = frac_db.abs();
                                    let half = dashu_float::DBig::from_str("0.5")
                                        .unwrap_or(dashu_float::DBig::ZERO);
                                    match abs_frac.cmp(&half) {
                                        Ordering::Greater => {
                                            if is_frac_neg {
                                                n -= 1;
                                            } else {
                                                n += 1;
                                            }
                                        }
                                        Ordering::Equal => {
                                            // Half-to-even rounding
                                            if (&n % 2i32) != num_bigint::BigInt::from(0) {
                                                if is_frac_neg {
                                                    n -= 1;
                                                } else {
                                                    n += 1;
                                                }
                                            }
                                        }
                                        Ordering::Less => {}
                                    }
                                }
                                _ => {}
                            }
                            return Value::Expr(Expr::Const(
                                num_rational::BigRational::from_integer(n),
                            ));
                        }
                        let val = if negated { -bf.to_f64() } else { bf.to_f64() };
                        if val.is_finite() && val.abs() < (i128::MAX as f64) {
                            let n_f64 = match name {
                                "floor" => val.floor(),
                                "ceiling" => val.ceil(),
                                "round" => val.round_ties_even(),
                                "truncate" => val.trunc(),
                                _ => unreachable!(),
                            };
                            return Value::Expr(Expr::Const(
                                num_rational::BigRational::from_integer(num_bigint::BigInt::from(
                                    n_f64 as i128,
                                )),
                            ));
                        }
                    }
                }

                // Infinitesimals & infinities.
                if let Expr::Var(sym) = &re {
                    match (name, sym.as_str()) {
                        ("round" | "truncate", "zeroa" | "zerob") => {
                            return Value::Expr(Expr::int(0));
                        }
                        ("floor", "zeroa") | ("ceiling", "zerob") => {
                            return Value::Expr(Expr::int(0));
                        }
                        ("floor", "zerob") => return Value::Expr(Expr::int(-1)),
                        ("ceiling", "zeroa") => return Value::Expr(Expr::int(1)),
                        (_, "inf" | "minf" | "ind" | "und") => return Value::Expr(re),
                        _ => {}
                    }
                }

                // Proven integer expression (including declare(n, integer), floor/ceiling/round/truncate, abs(n), n!, 5*n+7, n*(n+1)).
                fn is_proven_int(env: &Env, expr: &Expr) -> bool {
                    if let Some(r) = crate::simp::as_const_rat(expr) {
                        return r.is_integer();
                    }
                    if matches!(
                        env.assumptions
                            .has_property(expr, crate::assume::PropertyKind::Integer),
                        crate::assume::PredicateResult::True
                    ) {
                        return true;
                    }
                    match expr {
                        Expr::Call(n, args)
                            if args.len() == 1
                                && matches!(
                                    n.as_str(),
                                    "floor" | "ceiling" | "round" | "truncate" | "charfun"
                                ) =>
                        {
                            true
                        }
                        Expr::Call(n, args)
                            if !args.is_empty() && matches!(n.as_str(), "max" | "min") =>
                        {
                            args.iter().all(|it| is_proven_int(env, it))
                        }
                        Expr::Call(n, args) if args.len() == 1 && n == "abs" => {
                            is_proven_int(env, &args[0])
                        }
                        Expr::Abs(a) => is_proven_int(env, a),
                        Expr::Factorial(a) => is_proven_int(env, a),
                        Expr::Neg(a) => is_proven_int(env, a),
                        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) => {
                            is_proven_int(env, a) && is_proven_int(env, b)
                        }
                        Expr::Pow(b, e) => {
                            if !is_proven_int(env, b) {
                                return false;
                            }
                            if let Some(er) = crate::simp::as_const_rat(e) {
                                return er.is_integer() && !num_traits::Signed::is_negative(&er);
                            }
                            is_proven_int(env, e)
                                && matches!(
                                    crate::assume::csign(e, Some(&env.assumptions)),
                                    crate::assume::Sign::Pos
                                        | crate::assume::Sign::NonNeg
                                        | crate::assume::Sign::Zero
                                )
                        }
                        _ => false,
                    }
                }
                if is_proven_int(env, &re) {
                    return Value::Expr(re);
                }

                // Exact values for mathematical constants (`%phi`, `%gamma`, `%pi`, `%e`).
                if let Expr::Var(sym) = &re {
                    let cval: Option<f64> = match sym.as_str() {
                        "%phi" => Some(0.5 * (1.0 + 5.0f64.sqrt())),
                        "%gamma" => Some(0.5772156649015329),
                        "%pi" => Some(std::f64::consts::PI),
                        "%e" => Some(std::f64::consts::E),
                        _ => None,
                    };
                    if let Some(val) = cval {
                        let n_f64 = match name {
                            "floor" => val.floor(),
                            "ceiling" => val.ceil(),
                            "round" => val.round_ties_even(),
                            "truncate" => val.trunc(),
                            _ => unreachable!(),
                        };
                        return Value::Expr(Expr::Const(num_rational::BigRational::from_integer(
                            num_bigint::BigInt::from(n_f64 as i128),
                        )));
                    }
                }

                // Constant numeric expression (no free variables) with 1e-9 boundary guard.
                if re.variables().is_empty()
                    && let Some(val) = re.eval(&std::collections::HashMap::new())
                    && val.is_finite()
                    && val.abs() < 1e18
                {
                    let near_boundary = if name == "round" {
                        let shifted = val - 0.5;
                        (shifted - shifted.round()).abs() < 1e-9
                    } else {
                        (val - val.round()).abs() < 1e-9
                    };
                    if !near_boundary {
                        let n_f64 = match name {
                            "floor" => val.floor(),
                            "ceiling" => val.ceil(),
                            "round" => val.round_ties_even(),
                            "truncate" => val.trunc(),
                            _ => unreachable!(),
                        };
                        return Value::Expr(Expr::Const(num_rational::BigRational::from_integer(
                            num_bigint::BigInt::from(n_f64 as i128),
                        )));
                    }
                }

                // Shift out proven integer additive terms: op(n + x) = n + op(x).
                let terms = crate::simp::flatten_add(&re);
                if terms.len() > 1 {
                    let mut int_terms = Vec::new();
                    let mut rest_terms = Vec::new();
                    for t in terms {
                        if is_proven_int(env, &t) {
                            int_terms.push(t);
                        } else {
                            rest_terms.push(t);
                        }
                    }
                    if !int_terms.is_empty() {
                        let int_sum = int_terms
                            .into_iter()
                            .reduce(Expr::add)
                            .unwrap_or_else(|| Expr::int(0));
                        let rest_sum = rest_terms
                            .into_iter()
                            .reduce(Expr::add)
                            .unwrap_or_else(|| Expr::int(0));
                        let shifted = eval_rounding_val(env, name, &Value::Expr(rest_sum));
                        if shifted == Value::Expr(Expr::int(0)) {
                            return Value::Expr(crate::simp::simp_with_ctx(
                                &int_sum,
                                &env.simp_ctx(),
                            ));
                        }
                        if let Value::Expr(se) = shifted {
                            return Value::Expr(crate::simp::simp_with_ctx(
                                &Expr::add(int_sum, se),
                                &env.simp_ctx(),
                            ));
                        }
                        return Value::Call("+".to_string(), vec![Value::Expr(int_sum), shifted]);
                    }
                }

                // Assumption-interval resolution for `floor` and `ceiling`.
                if name == "floor" || name == "ceiling" {
                    type IntervalBounds = (
                        Option<(num_rational::BigRational, bool)>,
                        Option<(num_rational::BigRational, bool)>,
                    );
                    fn tighten_lower(
                        lo: &mut Option<(num_rational::BigRational, bool)>,
                        val: num_rational::BigRational,
                        strict: bool,
                    ) {
                        match lo {
                            None => *lo = Some((val, strict)),
                            Some((cur, cur_s)) => {
                                if val > *cur || (val == *cur && strict && !*cur_s) {
                                    *lo = Some((val, strict));
                                }
                            }
                        }
                    }
                    fn tighten_upper(
                        hi: &mut Option<(num_rational::BigRational, bool)>,
                        val: num_rational::BigRational,
                        strict: bool,
                    ) {
                        match hi {
                            None => *hi = Some((val, strict)),
                            Some((cur, cur_s)) => {
                                if val < *cur || (val == *cur && strict && !*cur_s) {
                                    *hi = Some((val, strict));
                                }
                            }
                        }
                    }
                    fn extract_bounds(env: &Env, expr: &Expr) -> IntervalBounds {
                        let mut lo = None;
                        let mut hi = None;
                        match expr {
                            Expr::Var(v) => {
                                if let Some(b) = env.assumptions.var_bounds.get(v) {
                                    if let Some((lv, ls)) = &b.lower {
                                        tighten_lower(&mut lo, lv.clone(), *ls);
                                    }
                                    if let Some((hv, hs)) = &b.upper {
                                        tighten_upper(&mut hi, hv.clone(), *hs);
                                    }
                                }
                            }
                            Expr::Neg(inner) => {
                                let (ilo, ihi) = extract_bounds(env, inner);
                                if let Some((lv, ls)) = ilo {
                                    tighten_upper(&mut hi, -lv, ls);
                                }
                                if let Some((hv, hs)) = ihi {
                                    tighten_lower(&mut lo, -hv, hs);
                                }
                            }
                            Expr::Add(a, b) => {
                                if let Some(r) = crate::simp::as_const_rat(a) {
                                    let (ilo, ihi) = extract_bounds(env, b);
                                    if let Some((lv, ls)) = ilo {
                                        tighten_lower(&mut lo, lv + &r, ls);
                                    }
                                    if let Some((hv, hs)) = ihi {
                                        tighten_upper(&mut hi, hv + &r, hs);
                                    }
                                } else if let Some(r) = crate::simp::as_const_rat(b) {
                                    let (ilo, ihi) = extract_bounds(env, a);
                                    if let Some((lv, ls)) = ilo {
                                        tighten_lower(&mut lo, lv + &r, ls);
                                    }
                                    if let Some((hv, hs)) = ihi {
                                        tighten_upper(&mut hi, hv + &r, hs);
                                    }
                                }
                            }
                            _ => {}
                        }
                        for f in env.assumptions.facts() {
                            if let crate::assume::Fact::Rel(lhs, op, rhs) = f {
                                if lhs == expr
                                    && let Some(r) = crate::simp::as_const_rat(rhs)
                                {
                                    match op {
                                        crate::assume::Comparison::GreaterThan => {
                                            tighten_lower(&mut lo, r, true)
                                        }
                                        crate::assume::Comparison::GreaterThanOrEqual => {
                                            tighten_lower(&mut lo, r, false)
                                        }
                                        crate::assume::Comparison::LessThan => {
                                            tighten_upper(&mut hi, r, true)
                                        }
                                        crate::assume::Comparison::LessThanOrEqual => {
                                            tighten_upper(&mut hi, r, false)
                                        }
                                        crate::assume::Comparison::Equal => {
                                            tighten_lower(&mut lo, r.clone(), false);
                                            tighten_upper(&mut hi, r, false);
                                        }
                                        _ => {}
                                    }
                                } else if rhs == expr
                                    && let Some(r) = crate::simp::as_const_rat(lhs)
                                {
                                    match op {
                                        crate::assume::Comparison::LessThan => {
                                            tighten_lower(&mut lo, r, true)
                                        }
                                        crate::assume::Comparison::LessThanOrEqual => {
                                            tighten_lower(&mut lo, r, false)
                                        }
                                        crate::assume::Comparison::GreaterThan => {
                                            tighten_upper(&mut hi, r, true)
                                        }
                                        crate::assume::Comparison::GreaterThanOrEqual => {
                                            tighten_upper(&mut hi, r, false)
                                        }
                                        crate::assume::Comparison::Equal => {
                                            tighten_lower(&mut lo, r.clone(), false);
                                            tighten_upper(&mut hi, r, false);
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        (lo, hi)
                    }
                    let (lo_opt, hi_opt) = extract_bounds(env, &re);
                    if let (Some((lo, lo_strict)), Some((hi, hi_strict))) = (lo_opt, hi_opt) {
                        if name == "floor" {
                            let flo = crate::simp::power::floor_rat(&lo);
                            let fhi = if hi_strict && hi.is_integer() {
                                hi.to_integer() - 1
                            } else {
                                crate::simp::power::floor_rat(&hi)
                            };
                            if flo == fhi {
                                return Value::Expr(Expr::Const(
                                    num_rational::BigRational::from_integer(flo),
                                ));
                            }
                        } else {
                            let clo = if lo_strict && lo.is_integer() {
                                lo.to_integer() + 1
                            } else {
                                crate::simp::power::ceiling_rat(&lo)
                            };
                            let chi = crate::simp::power::ceiling_rat(&hi);
                            if clo == chi {
                                return Value::Expr(Expr::Const(
                                    num_rational::BigRational::from_integer(clo),
                                ));
                            }
                        }
                    }
                }

                // Reflection identity: `ceiling(-u) -> -floor(u)`, `floor(-u) -> -ceiling(u)`.
                if (name == "ceiling" || name == "floor")
                    && let Expr::Neg(ref inner) = re
                {
                    let dual = if name == "ceiling" {
                        "floor"
                    } else {
                        "ceiling"
                    };
                    let inner_val = eval_rounding_val(env, dual, &Value::Expr((**inner).clone()));
                    return crate::eval::control::eval_neg(inner_val)
                        .unwrap_or_else(|_| Value::Call(name.to_string(), vec![Value::Expr(re)]));
                }

                Value::Call(name.to_string(), vec![Value::Expr(re)])
            }
            Ok(eval_rounding_val(env, name, &args[0]))
        }
        "mod" => {
            if args.len() != 2 {
                return Err(EvalError::Runtime("mod expects 2 args".into()));
            }
            if let (Some(a), Some(b)) = (args[0].as_expr(), args[1].as_expr()) {
                let ra = env.resolve_expr(&a);
                let rb = env.resolve_expr(&b);
                if let (Some(x), Some(y)) = (
                    crate::simp::as_const_rat(&ra),
                    crate::simp::as_const_rat(&rb),
                ) && let Some(m) = crate::simp::power::mod_rat(&x, &y)
                {
                    return Ok(Value::Expr(Expr::Const(m)));
                }
                return Ok(Value::Call(
                    "mod".to_string(),
                    vec![Value::Expr(ra), Value::Expr(rb)],
                ));
            }
            Ok(Value::Call("mod".to_string(), args))
        }
        "min" | "max" => {
            if args.is_empty() {
                return Ok(Value::Symbol(
                    if name == "min" { "inf" } else { "minf" }.to_string(),
                ));
            }
            let exprs: Option<Vec<Expr>> = args
                .iter()
                .map(|v| v.as_expr().map(|e| env.resolve_expr(&e)))
                .collect();
            if let Some(es) = exprs {
                let res = if name == "min" {
                    crate::simp::power::simp_min(&es)
                } else {
                    crate::simp::power::simp_max(&es)
                };
                if let Some(e) = res {
                    return Ok(Value::Expr(e));
                }
            }
            Ok(Value::Call(name.to_string(), args))
        }
        "apply1" | "apply2" | "applyb1" => {
            if args.is_empty() {
                return Err(EvalError::Runtime(format!("{name} expects at least 1 arg")));
            }
            let Some(e) = args[0].as_expr() else {
                return Ok(args[0].clone());
            };
            let rule_names: Vec<String> = args[1..]
                .iter()
                .filter_map(|v| v.as_symbol_name().map(str::to_string))
                .collect();
            let refs: Vec<&str> = rule_names.iter().map(String::as_str).collect();
            let out = match name {
                "apply1" => {
                    let rules: Vec<_> = rule_names
                        .iter()
                        .filter_map(|n| env.pattern.rules.get(n).cloned())
                        .collect();
                    let mut eval_custom = |pred_name: &str, expr: &Expr| -> bool {
                        let arg_val = Value::Expr(expr.clone());
                        let r = if let Some(fn_def) = env.funcs.get(pred_name).cloned() {
                            crate::eval::control::call_func_def(env, &fn_def, &[arg_val])
                        } else if pred_name.starts_with("lambda(") {
                            if let Ok(stmt) = crate::eval::parser::parse_stmt(pred_name) {
                                eval_stmt(env, &stmt)
                                    .and_then(|lam| apply_value(env, &lam, &[arg_val]))
                            } else {
                                return false;
                            }
                        } else {
                            call_builtin(env, pred_name, vec![arg_val])
                        };
                        match r {
                            Ok(v) => eval_predicate(env, &v) == Some(true),
                            Err(_) => false,
                        }
                    };
                    crate::pattern::apply_rules_with_eval(&rules, &e, &mut eval_custom)
                }
                "apply2" => env.pattern.apply2(&e, &refs),
                "applyb1" => env.pattern.applyb1(&e, &refs),
                _ => unreachable!(),
            };
            Ok(Value::Expr(out))
        }
        "remrule" => {
            if args.len() != 2 {
                return Err(EvalError::Runtime("remrule expects 2 args".into()));
            }
            if let Some(rname) = args[1].as_symbol_name() {
                if rname == "all" {
                    if let Some(op_name) = args[0].as_symbol_name() {
                        let to_remove: Vec<String> = env
                            .pattern
                            .rules
                            .iter()
                            .filter(|(_, def)| match &def.pattern {
                                Expr::Call(h, _) => h == op_name,
                                _ => false,
                            })
                            .map(|(k, _)| k.clone())
                            .collect();
                        for k in to_remove {
                            env.pattern.remrule(&k);
                        }
                    }
                    return Ok(args[0].clone());
                }
                env.pattern.remrule(rname);
                return Ok(args[0].clone());
            }
            Ok(Value::Done)
        }
        "equal" => match args.as_slice() {
            [a, b] => Ok(Value::Rel(
                RelOp::Equal,
                Box::new(a.clone()),
                Box::new(b.clone()),
            )),
            _ => Err(EvalError::Runtime("equal expects 2 args".into())),
        },
        "notequal" => match args.as_slice() {
            [a, b] => Ok(Value::Rel(
                RelOp::NotEq,
                Box::new(a.clone()),
                Box::new(b.clone()),
            )),
            _ => Err(EvalError::Runtime("notequal expects 2 args".into())),
        },
        "and" => Ok(crate::eval::control::simplify_bool_expr(BoolOp::And, args)),
        "or" => Ok(crate::eval::control::simplify_bool_expr(BoolOp::Or, args)),
        "not" => Ok(crate::eval::control::simplify_bool_expr(BoolOp::Not, args)),
        "is_zero" => match args.as_slice() {
            [v] => {
                if let Some(e) = v.as_expr() {
                    Ok(Value::Bool(
                        env.assumptions.is(&e, Comparison::Equal, &Expr::int(0))
                            == PredicateResult::True,
                    ))
                } else {
                    Ok(Value::Bool(false))
                }
            }
            _ => Err(EvalError::Runtime("is_zero expects 1 arg".into())),
        },
        #[cfg(feature = "transform")]
        "laplace" => match args.as_slice() {
            [f_v, t_v, s_v] => {
                let (Some(f_e), Some(t_name), Some(s_name)) =
                    (f_v.as_expr(), t_v.as_symbol_name(), s_v.as_symbol_name())
                else {
                    return Ok(Value::Call("laplace".to_string(), args));
                };
                let rf = env.resolve_expr(&f_e);
                let simp = env.simp_ctx();
                match crate::transform::laplace::try_laplace(&rf, t_name, s_name) {
                    Ok(res) => {
                        let s_res = crate::simp::simp_with_ctx(&res, &simp);
                        Ok(Value::Expr(s_res))
                    }
                    Err(_) => {
                        if let Some(op_res) = try_laplace_operational(&rf, t_name, s_name) {
                            let s_res = crate::simp::simp_with_ctx(&op_res, &simp);
                            Ok(Value::Expr(s_res))
                        } else {
                            Ok(Value::Call("laplace".to_string(), args))
                        }
                    }
                }
            }
            _ => Err(EvalError::Runtime("laplace expects 3 args".into())),
        },
        #[cfg(feature = "transform")]
        "ilt" => match args.as_slice() {
            [f_v, s_v, t_v] => {
                let (Some(f_e), Some(s_name), Some(t_name)) =
                    (f_v.as_expr(), s_v.as_symbol_name(), t_v.as_symbol_name())
                else {
                    return Ok(Value::Call("ilt".to_string(), args));
                };
                let rf = env.resolve_expr(&f_e);
                let simp = env.simp_ctx();
                match crate::transform::laplace::try_ilt(&rf, s_name, t_name) {
                    Ok(res) => {
                        let s_res = crate::simp::simp_with_ctx(&res, &simp);
                        Ok(Value::Expr(s_res))
                    }
                    Err(_) => Ok(Value::Call("ilt".to_string(), args)),
                }
            }
            _ => Err(EvalError::Runtime("ilt expects 3 args".into())),
        },
        #[cfg(feature = "specfn")]
        "bern" => match args.as_slice() {
            [n_v] => {
                if let Some(n) = n_v.as_i64()
                    && (0..=80).contains(&n)
                {
                    let b = crate::specfn::zeta::bernoulli_exact(n as usize);
                    return Ok(Value::Expr(Expr::constant(b)));
                }
                Ok(Value::Call("bern".to_string(), args))
            }
            _ => Err(EvalError::Runtime("bern expects 1 arg".into())),
        },
        #[cfg(feature = "specfn")]
        "makefact" => match args.as_slice() {
            [v] => {
                fn gamma_to_fact(e: &Expr) -> Expr {
                    match e {
                        Expr::SpecialFn(crate::specfn::SpecialFnKind::Gamma, args)
                            if args.len() == 1 =>
                        {
                            let inner = gamma_to_fact(&args[0]);
                            let m1 = crate::simp::simp(&Expr::sub(inner, Expr::int(1)));
                            Expr::factorial(m1)
                        }
                        Expr::Add(a, b) => Expr::add(gamma_to_fact(a), gamma_to_fact(b)),
                        Expr::Sub(a, b) => Expr::sub(gamma_to_fact(a), gamma_to_fact(b)),
                        Expr::Mul(a, b) => Expr::mul(gamma_to_fact(a), gamma_to_fact(b)),
                        Expr::Div(a, b) => Expr::div(gamma_to_fact(a), gamma_to_fact(b)),
                        Expr::Pow(a, b) => Expr::pow(gamma_to_fact(a), gamma_to_fact(b)),
                        Expr::Neg(a) => Expr::neg(gamma_to_fact(a)),
                        _ => e.clone(),
                    }
                }
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(gamma_to_fact(&env.resolve_expr(&e))))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("makefact expects 1 arg".into())),
        },
        #[cfg(feature = "specfn")]
        "makegamma" => match args.as_slice() {
            [v] => {
                fn fact_to_gamma(e: &Expr) -> Expr {
                    match e {
                        Expr::Factorial(a) => {
                            let inner = fact_to_gamma(a);
                            let p1 = crate::simp::simp(&Expr::add(inner, Expr::int(1)));
                            Expr::gamma(p1)
                        }
                        Expr::Call(name, args) if name == "double_factorial" && args.len() == 1 => {
                            let z = fact_to_gamma(&args[0]);
                            let z2 = Expr::div(z.clone(), Expr::int(2));
                            let exp_pi = Expr::div(
                                Expr::sub(Expr::cos(Expr::mul(Expr::pi(), z)), Expr::int(1)),
                                Expr::int(4),
                            );
                            Expr::mul(
                                Expr::mul(
                                    Expr::pow(Expr::int(2), z2.clone()),
                                    Expr::pow(Expr::div(Expr::pi(), Expr::int(2)), exp_pi),
                                ),
                                Expr::gamma(Expr::add(z2, Expr::int(1))),
                            )
                        }
                        Expr::Add(a, b) => Expr::add(fact_to_gamma(a), fact_to_gamma(b)),
                        Expr::Sub(a, b) => Expr::sub(fact_to_gamma(a), fact_to_gamma(b)),
                        Expr::Mul(a, b) => Expr::mul(fact_to_gamma(a), fact_to_gamma(b)),
                        Expr::Div(a, b) => Expr::div(fact_to_gamma(a), fact_to_gamma(b)),
                        Expr::Pow(a, b) => Expr::pow(fact_to_gamma(a), fact_to_gamma(b)),
                        Expr::Neg(a) => Expr::neg(fact_to_gamma(a)),
                        _ => e.clone(),
                    }
                }
                if let Some(e) = v.as_expr() {
                    Ok(Value::Expr(fact_to_gamma(&env.resolve_expr(&e))))
                } else {
                    Ok(v.clone())
                }
            }
            _ => Err(EvalError::Runtime("makegamma expects 1 arg".into())),
        },
        #[cfg(feature = "specfn")]
        "factorial" => match args.as_slice() {
            [v] => {
                if env.listarith
                    && let Value::List(items) = v
                {
                    let mut out = Vec::with_capacity(items.len());
                    for it in items {
                        out.push(call_builtin(env, "factorial", vec![it.clone()])?);
                    }
                    return Ok(Value::List(out));
                }
                let Some(e) = v.as_expr() else {
                    return Ok(Value::Call("factorial".to_string(), args));
                };
                let re = env.resolve_expr(&e);
                if let Expr::Const(r) = &re {
                    if crate::rational::Rat::is_integer(r) {
                        if num_traits::Signed::is_negative(r) {
                            return Err(EvalError::Runtime(
                                "factorial: negative integer pole".into(),
                            ));
                        }
                        if let Some(fact) = crate::rational::Rat::factorial(r) {
                            return Ok(Value::Expr(Expr::constant(fact)));
                        }
                    } else {
                        // Half-integer factorial: (k + 1/2)! = gamma(k + 3/2)
                        let two_r = r * num_rational::BigRational::from_integer(2.into());
                        if crate::rational::Rat::is_integer(&two_r) {
                            use num_traits::ToPrimitive;
                            if let Some(m) = two_r.to_integer().to_i64()
                                && (-15..=15).contains(&m)
                            {
                                let k = (m - 1) / 2; // r = k + 1/2
                                let mut coeff = num_rational::BigRational::from_integer(1.into());
                                if m == -1 {
                                    // (-1/2)! = sqrt(%pi)
                                    return Ok(Value::Expr(Expr::sqrt(Expr::pi())));
                                } else if m > 0 {
                                    // (k + 1/2)! = (1/2)*(3/2)*...*(k + 1/2)*sqrt(%pi)
                                    let mut cur =
                                        num_rational::BigRational::new(1.into(), 2.into());
                                    for _ in 0..=k {
                                        coeff *= &cur;
                                        cur += num_rational::BigRational::from_integer(1.into());
                                    }
                                    return Ok(Value::Expr(crate::simp::simp_with_ctx(
                                        &Expr::mul(Expr::constant(coeff), Expr::sqrt(Expr::pi())),
                                        &env.simp_ctx(),
                                    )));
                                } else {
                                    // (-1/2 - j)! = sqrt(%pi) / ((-1/2)*(-3/2)*...*(1/2 - j))
                                    let j = (-m - 1) / 2;
                                    let mut cur =
                                        num_rational::BigRational::new((-1).into(), 2.into());
                                    for _ in 0..j {
                                        coeff /= &cur;
                                        cur -= num_rational::BigRational::from_integer(1.into());
                                    }
                                    return Ok(Value::Expr(crate::simp::simp_with_ctx(
                                        &Expr::mul(Expr::constant(coeff), Expr::sqrt(Expr::pi())),
                                        &env.simp_ctx(),
                                    )));
                                }
                            }
                        }
                    }
                }
                #[cfg(feature = "bfloat")]
                {
                    let bf_opt = match &re {
                        Expr::Bfloat(bf) => Some(bf.clone()),
                        Expr::Neg(inner) => match inner.as_ref() {
                            Expr::Bfloat(bf) => Some(bf.neg()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(bf) = bf_opt {
                        let is_int = bf.value.clone().fract() == dashu_float::DBig::ZERO;
                        if is_int {
                            if bf.is_neg() {
                                return Err(EvalError::Runtime(
                                    "factorial: negative integer pole".into(),
                                ));
                            }
                            let n = bf.to_f64();
                            if (0.0..=170.0).contains(&n)
                                && let Some(f) = crate::rational::Rat::factorial(
                                    &num_rational::BigRational::from_integer((n as i64).into()),
                                )
                            {
                                let prec = env.get_fpprec();
                                if let Ok(bw) =
                                    crate::bfloat::BfloatWrapper::from_rational(&f, prec)
                                {
                                    return Ok(Value::Expr(Expr::Bfloat(bw)));
                                }
                            }
                        }
                        let prec = env.get_fpprec().max(bf.prec);
                        let one = crate::bfloat::BfloatWrapper::one(prec);
                        let z = crate::complex::numeric::CBig::real(bf.with_prec(prec).add(&one));
                        if let Ok(res) = crate::specfn::gamma::gamma_cbig(&z) {
                            return Ok(Value::Expr(res.to_expr()));
                        }
                    }
                }
                let fact_expand =
                    matches!(env.get_var("factorial_expand"), Some(Value::Bool(true)))
                        || matches!(
                            env.get_var("factorial_expand"),
                            Some(Value::Expr(Expr::Var(s))) | Some(Value::Symbol(s)) if s == "true"
                        );
                if fact_expand
                    && let Some((base, shift)) = split_expr_plus_int(&re)
                    && (1..=10).contains(&shift.abs())
                {
                    if shift > 0 {
                        let mut acc = Expr::factorial(base.clone());
                        for k in 1..=shift {
                            acc = Expr::mul(acc, Expr::add(base.clone(), Expr::int(k)));
                        }
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &acc,
                            &env.simp_ctx(),
                        )));
                    } else {
                        let m = -shift;
                        let mut den = base.clone();
                        for k in 1..m {
                            den = Expr::mul(den, Expr::sub(base.clone(), Expr::int(k)));
                        }
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &Expr::div(Expr::factorial(base), den),
                            &env.simp_ctx(),
                        )));
                    }
                }
                Ok(Value::Expr(Expr::factorial(re)))
            }
            _ => Err(EvalError::Runtime("factorial expects 1 arg".into())),
        },
        #[cfg(feature = "specfn")]
        "double_factorial" => match args.as_slice() {
            [v] => {
                if env.listarith
                    && let Value::List(items) = v
                {
                    let mut out = Vec::with_capacity(items.len());
                    for it in items {
                        out.push(call_builtin(env, "double_factorial", vec![it.clone()])?);
                    }
                    return Ok(Value::List(out));
                }
                let Some(e) = v.as_expr() else {
                    return Ok(Value::Call("double_factorial".to_string(), args));
                };
                let re = env.resolve_expr(&e);
                // Exact integer double factorial
                let int_val = match &re {
                    Expr::Const(r) if crate::rational::Rat::is_integer(r) => {
                        num_traits::ToPrimitive::to_i64(&r.to_integer())
                    }
                    Expr::Neg(inner) => match inner.as_ref() {
                        Expr::Const(r) if crate::rational::Rat::is_integer(r) => {
                            num_traits::ToPrimitive::to_i64(&r.to_integer()).map(|n| -n)
                        }
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(n) = int_val {
                    match crate::specfn::gamma::double_factorial_int(n) {
                        Ok(Some(r)) => return Ok(Value::Expr(Expr::constant(r))),
                        Err(msg) => return Err(EvalError::Runtime(msg.into())),
                        Ok(None) => {}
                    }
                }
                // Bfloat argument
                #[cfg(feature = "bfloat")]
                {
                    let bf_opt = match &re {
                        Expr::Bfloat(bf) => Some(bf.clone()),
                        Expr::Neg(inner) => match inner.as_ref() {
                            Expr::Bfloat(bf) => Some(bf.neg()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(bf) = bf_opt {
                        let prec = env.get_fpprec().max(bf.prec);
                        let z = crate::complex::numeric::CBig::real(bf.with_prec(prec));
                        return match crate::specfn::gamma::double_factorial_cbig(&z) {
                            Ok(res) => Ok(Value::Expr(res.to_expr())),
                            Err(msg) => Err(EvalError::Runtime(msg)),
                        };
                    }
                }
                // Complex / float evaluation when numer: true
                if env.is_numer()
                    && let Some((re_f, im_f)) = crate::complex::eval_complex_f64(&re)
                {
                    let c = crate::complex::C64::new(re_f, im_f);
                    if let Some(res) = crate::specfn::gamma::double_factorial_c64(c)
                        && let Some(out) = res.to_expr()
                    {
                        return Ok(Value::Expr(out));
                    } else if im_f == 0.0
                        && re_f.fract() == 0.0
                        && re_f < 0.0
                        && (re_f as i64) % 2 == 0
                    {
                        return Err(EvalError::Runtime(
                            "double_factorial: pole at negative even integer".into(),
                        ));
                    }
                }
                // factorial_expand: true rules for double_factorial
                let fact_expand =
                    matches!(env.get_var("factorial_expand"), Some(Value::Bool(true)))
                        || matches!(
                            env.get_var("factorial_expand"),
                            Some(Value::Expr(Expr::Var(s))) | Some(Value::Symbol(s)) if s == "true"
                        );
                if fact_expand && let Some((base, shift)) = split_expr_plus_int(&re) {
                    if shift == -1 {
                        return Ok(Value::Expr(crate::simp::simp_with_ctx(
                            &Expr::div(
                                Expr::factorial(base.clone()),
                                Expr::Call("double_factorial".to_string(), vec![base]),
                            ),
                            &env.simp_ctx(),
                        )));
                    }
                    if shift % 2 == 0 && (2..=12).contains(&shift.abs()) {
                        let k_steps = shift.abs() / 2;
                        if shift > 0 {
                            let mut acc =
                                Expr::Call("double_factorial".to_string(), vec![base.clone()]);
                            for j in 1..=k_steps {
                                acc = Expr::mul(acc, Expr::add(base.clone(), Expr::int(2 * j)));
                            }
                            return Ok(Value::Expr(crate::simp::simp_with_ctx(
                                &acc,
                                &env.simp_ctx(),
                            )));
                        } else {
                            let mut den = base.clone();
                            for j in 1..k_steps {
                                den = Expr::mul(den, Expr::sub(base.clone(), Expr::int(2 * j)));
                            }
                            return Ok(Value::Expr(crate::simp::simp_with_ctx(
                                &Expr::div(
                                    Expr::Call("double_factorial".to_string(), vec![base]),
                                    den,
                                ),
                                &env.simp_ctx(),
                            )));
                        }
                    }
                }
                Ok(Value::Expr(Expr::Call(
                    "double_factorial".to_string(),
                    vec![re],
                )))
            }
            _ => Err(EvalError::Runtime("double_factorial expects 1 arg".into())),
        },
        #[cfg(feature = "specfn")]
        "hgfred" => match args.as_slice() {
            [Value::List(a_list), Value::List(b_list), z_v] => {
                let a_exprs: Option<Vec<Expr>> = a_list
                    .iter()
                    .map(|v| v.as_expr().map(|e| env.resolve_expr(&e)))
                    .collect();
                let b_exprs: Option<Vec<Expr>> = b_list
                    .iter()
                    .map(|v| v.as_expr().map(|e| env.resolve_expr(&e)))
                    .collect();
                let z_expr = z_v.as_expr().map(|e| env.resolve_expr(&e));
                if let (Some(aa), Some(bb), Some(z)) = (a_exprs, b_exprs, z_expr)
                    && let Some(mut res) = crate::specfn::hyp::hgfred(&aa, &bb, &z)
                {
                    let bessel_expand = matches!(
                        env.get_var("besselexpand"),
                        Some(Value::Bool(true))
                    ) || matches!(
                        env.get_var("besselexpand"),
                        Some(Value::Expr(Expr::Var(s))) | Some(Value::Symbol(s)) if s == "true"
                    );
                    if bessel_expand {
                        res = expand_bessel_in_expr(&res);
                    }
                    let simp = env.simp_ctx();
                    let s_res = crate::simp::simp_with_ctx(&res, &simp);
                    return Ok(Value::Expr(s_res));
                }
                Ok(Value::Call("hgfred".to_string(), args))
            }
            _ => Ok(Value::Call("hgfred".to_string(), args)),
        },
        #[cfg(feature = "specfn")]
        "specint" => match args.as_slice() {
            [expr_v, t_v] => {
                if let (Some(e), Some(t_name)) = (expr_v.as_expr(), t_v.as_symbol_name()) {
                    let re = env.resolve_expr(&e);
                    if let Some(res) = crate::specfn::hypgeo::specint(&re, t_name) {
                        let simp = env.simp_ctx();
                        let s_res = crate::simp::simp_with_ctx(&res, &simp);
                        let simpsum = matches!(env.get_var("simpsum"), Some(Value::Bool(true)))
                            || matches!(
                                env.get_var("simpsum"),
                                Some(Value::Expr(Expr::Var(s))) | Some(Value::Symbol(s)) if s == "true"
                            );
                        let final_res = if simpsum {
                            simplify_sums_in_expr(&s_res)
                        } else {
                            s_res
                        };
                        return Ok(Value::Expr(final_res));
                    }
                }
                Ok(Value::Call("specint".to_string(), args))
            }
            _ => Ok(Value::Call("specint".to_string(), args)),
        },
        _ => {
            #[cfg(feature = "specfn")]
            if let Some(kind) = crate::specfn::SpecialFnKind::from_name(name) {
                return eval_specfn_builtin(env, kind, name, args);
            }
            Ok(Value::Call(name.to_string(), args))
        }
    }
}

#[cfg(feature = "specfn")]
fn eval_specfn_builtin(
    env: &mut Env,
    kind: crate::specfn::SpecialFnKind,
    name: &str,
    args: Vec<Value>,
) -> EvalResult {
    use crate::specfn::SpecialFnKind;

    // Arity validation for strict unary functions (e.g. sinc(), sinc(a,b))
    if kind == SpecialFnKind::Sinc && args.len() != 1 {
        return Err(EvalError::Runtime(format!(
            "sinc: expected 1 argument, got {}",
            args.len()
        )));
    }
    // Zeta(1) pole error (rtest_zeta.mac)
    if kind == SpecialFnKind::Zeta
        && args.len() == 1
        && let Some(e) = args[0].as_expr()
    {
        let re = env.resolve_expr(&e);
        #[cfg(feature = "bfloat")]
        let is_bf_one = matches!(&re, Expr::Bfloat(b) if b.is_one());
        #[cfg(not(feature = "bfloat"))]
        let is_bf_one = false;
        if re.is_one() || is_bf_one {
            return Err(EvalError::Runtime("zeta(1) is undefined".into()));
        }
    }
    // Pole errors for gamma, log_gamma, expintegral_e/ei/li/ci/chi
    if let [v] = args.as_slice()
        && let Some(e) = v.as_expr()
    {
        let re = env.resolve_expr(&e);
        #[cfg(feature = "bfloat")]
        let (bf_zero, bf_one) = (
            matches!(&re, Expr::Bfloat(b) if b.is_zero()),
            matches!(&re, Expr::Bfloat(b) if b.is_one()),
        );
        #[cfg(not(feature = "bfloat"))]
        let (bf_zero, bf_one) = (false, false);
        let is_zero = re.is_zero() || bf_zero;
        let is_one = re.is_one() || bf_one;
        let is_nonpos_int = match &re {
            Expr::Const(r) => {
                crate::rational::Rat::is_integer(r) && !num_traits::Signed::is_positive(r)
            }
            Expr::Neg(inner) => matches!(
                inner.as_ref(),
                Expr::Const(r) if crate::rational::Rat::is_integer(r) && !num_traits::Signed::is_negative(r)
            ),
            #[cfg(feature = "bfloat")]
            Expr::Bfloat(b) => b.value.clone().fract() == dashu_float::DBig::ZERO && !b.is_pos(),
            _ => false,
        };
        match kind {
            SpecialFnKind::Gamma | SpecialFnKind::LogGamma if is_nonpos_int => {
                return Err(EvalError::Runtime(format!("{name}: pole at {re}")));
            }
            SpecialFnKind::ExpIntegralEi
            | SpecialFnKind::ExpIntegralE1
            | SpecialFnKind::ExpIntegralCi
            | SpecialFnKind::ExpIntegralChi
                if is_zero =>
            {
                return Err(EvalError::Runtime(format!("{name}: pole at 0")));
            }
            SpecialFnKind::ExpIntegralLi if is_one => {
                return Err(EvalError::Runtime("expintegral_li: pole at 1".into()));
            }
            _ => {}
        }
    }
    if kind == SpecialFnKind::ExpIntegralE
        && args.len() == 2
        && let (Some(n_e), Some(z_e)) = (args[0].as_expr(), args[1].as_expr())
    {
        let rn = env.resolve_expr(&n_e);
        let rz = env.resolve_expr(&z_e);
        #[cfg(feature = "bfloat")]
        let bf_z_zero = matches!(&rz, Expr::Bfloat(b) if b.is_zero());
        #[cfg(not(feature = "bfloat"))]
        let bf_z_zero = false;
        let z_zero = rz.is_zero() || bf_z_zero;
        if z_zero && let Some((re_n, _)) = crate::complex::eval_complex_f64(&rn) {
            if re_n > 1.0 {
                let res = crate::simp::simp_with_ctx(
                    &Expr::div(Expr::int(1), Expr::sub(rn, Expr::int(1))),
                    &env.simp_ctx(),
                );
                return Ok(Value::Expr(res));
            }
            return Err(EvalError::Runtime(format!(
                "expintegral_e: undefined at ({rn}, 0)"
            )));
        }
    }
    // sinc(n * %pi) = 0 for integer n != 0, and sinc(2*n*%pi + r) = sin(r) / (2*n*%pi + r)
    if kind == SpecialFnKind::Sinc
        && args.len() == 1
        && let Some(e) = args[0].as_expr()
    {
        let re = env.resolve_expr(&e);
        // Subnormal check: |z| < 1e-100 -> 1
        if let Some((xr, xi)) = crate::complex::eval_complex_f64(&re)
            && xr.is_finite()
            && xi.is_finite()
            && xr.hypot(xi) < 1e-100
        {
            return Ok(Value::Expr(Expr::int(1)));
        }
        if let Expr::Mul(a, b) = &re {
            for (c, p) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                if *p == Expr::pi()
                    && let Expr::Var(vn) = c
                    && env
                        .assumptions
                        .has_property(&Expr::var(vn), PropertyKind::Integer)
                        == PredicateResult::True
                {
                    return Ok(Value::Expr(Expr::int(0)));
                }
            }
        }
        if let Expr::Add(a, b) = &re {
            for (pterm, rterm) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                if let Expr::Mul(x, y) = pterm {
                    let has_2pi_int = match (x.as_ref(), y.as_ref()) {
                        (Expr::Mul(c, p), Expr::Var(vn)) | (Expr::Var(vn), Expr::Mul(c, p))
                            if env
                                .assumptions
                                .has_property(&Expr::var(vn), PropertyKind::Integer)
                                == PredicateResult::True =>
                        {
                            matches!((c.as_ref(), p.as_ref()),
                                    (Expr::Const(r), Expr::Pi) | (Expr::Pi, Expr::Const(r))
                                    if crate::rational::Rat::is_integer(r) && num_traits::Zero::is_zero(&(r.to_integer() % 2)))
                        }
                        _ => false,
                    };
                    if has_2pi_int {
                        let s = crate::simp::simp_with_ctx(
                            &Expr::div(Expr::sin(rterm.clone()), re.clone()),
                            &env.simp_ctx(),
                        );
                        return Ok(Value::Expr(s));
                    }
                }
            }
        }
    }
    // Thread over lists when listarith is true
    if env.listarith
        && args.len() == 1
        && let Value::List(ref items) = args[0]
    {
        let mut out = Vec::with_capacity(items.len());
        for it in items {
            out.push(eval_specfn_builtin(env, kind, name, vec![it.clone()])?);
        }
        return Ok(Value::List(out));
    }
    let expr_args: Option<Vec<Expr>> = args
        .iter()
        .map(|v| v.as_expr().map(|e| env.resolve_expr(&e)))
        .collect();
    let Some(ea) = expr_args else {
        return Ok(Value::Call(name.to_string(), args));
    };

    // 1. Check for bfloat argument -> evaluate numerically in bfloat
    #[cfg(feature = "bfloat")]
    let has_bfloat = ea.iter().any(expr_contains_bfloat);
    #[cfg(feature = "bfloat")]
    if has_bfloat {
        let prec = env.get_fpprec();
        let node = Expr::special_fn(kind, ea.clone());
        let bf_res = crate::bfloat::bfloat(&node, Some(prec));
        if !matches!(bf_res, Expr::SpecialFn(_, _)) {
            return Ok(Value::Expr(bf_res));
        }
        // Fallback for bfloat zero on zeta/hstep/sinc/lambert_w
        if let Some(exact) = kind.eval_exact(&ea) {
            return Ok(Value::Expr(crate::bfloat::bfloat(&exact, Some(prec))));
        }
        return Ok(Value::Expr(bf_res));
    }

    // 1b. `besselexpand: true` half-integer Bessel expansion for bessel_j / bessel_i
    let bessel_expand = matches!(env.get_var("besselexpand"), Some(Value::Bool(true)))
        || matches!(
            env.get_var("besselexpand"),
            Some(Value::Expr(Expr::Var(s))) | Some(Value::Symbol(s)) if s == "true"
        );
    if bessel_expand
        && matches!(kind, SpecialFnKind::BesselJ | SpecialFnKind::BesselI)
        && ea.len() == 2
        && let Some(expanded) = expand_half_int_bessel(kind, &ea[0], &ea[1])
    {
        let simp = env.simp_ctx();
        return Ok(Value::Expr(crate::simp::simp_with_ctx(&expanded, &simp)));
    }

    // 2. Try exact symbolic reduction (respecting Maxima's `gamma_expand: false` default!)
    let skip_gamma_inc_expand = matches!(
        kind,
        SpecialFnKind::GammaIncomplete
            | SpecialFnKind::GammaIncompleteLower
            | SpecialFnKind::GammaIncompleteRegularized
    ) && !env.effective_gamma_expand()
        && ea.get(1).is_some_and(|z| !z.is_zero());
    if !skip_gamma_inc_expand && let Some(exact) = kind.eval_exact(&ea) {
        let simp = env.simp_ctx();
        let s = crate::simp::simp_with_ctx(&exact, &simp);
        if env.is_numer()
            && let Some((re, im)) = crate::complex::eval_complex_f64(&s)
            && re.is_finite()
            && im.is_finite()
            && let Some(c) = crate::complex::C64::new(re, im).to_expr()
        {
            return Ok(Value::Expr(c));
        }
        return Ok(Value::Expr(s));
    }

    // 3. When `numer: true`, evaluate numerically via complex f64
    if env.is_numer() {
        let mut cargs = Vec::with_capacity(ea.len());
        let mut all_ok = true;
        for a in &ea {
            if let Some((re, im)) = crate::complex::eval_complex_f64(a) {
                cargs.push(crate::complex::C64::new(re, im));
            } else {
                all_ok = false;
                break;
            }
        }
        if all_ok
            && let Some(res) = crate::complex::eval_special_fn_c64(kind.as_str(), &cargs)
            && let Some(e) = res.to_expr()
        {
            return Ok(Value::Expr(e));
        }
    }

    // 4. Keep canonical SpecialFn AST node
    Ok(Value::Expr(Expr::special_fn(kind, ea)))
}

#[cfg(feature = "specfn")]
fn simplify_sums_in_expr(e: &Expr) -> Expr {
    match e {
        Expr::Sum(body, var, lo, hi) => {
            if let Expr::Var(v) = var.as_ref()
                && let Some(closed) = crate::sum::simpsum::simpsum(body, v, lo, hi)
            {
                return closed;
            }
            e.clone()
        }
        Expr::Call(name, args) if name == "sum" && args.len() == 4 => {
            if let Expr::Var(v) = &args[1]
                && let Some(closed) = crate::sum::simpsum::simpsum(&args[0], v, &args[2], &args[3])
            {
                return closed;
            }
            e.clone()
        }
        Expr::Neg(a) => Expr::neg(simplify_sums_in_expr(a)),
        Expr::Add(a, b) => Expr::add(simplify_sums_in_expr(a), simplify_sums_in_expr(b)),
        Expr::Sub(a, b) => Expr::sub(simplify_sums_in_expr(a), simplify_sums_in_expr(b)),
        Expr::Mul(a, b) => Expr::mul(simplify_sums_in_expr(a), simplify_sums_in_expr(b)),
        Expr::Div(a, b) => Expr::div(simplify_sums_in_expr(a), simplify_sums_in_expr(b)),
        Expr::Pow(a, b) => Expr::pow(simplify_sums_in_expr(a), simplify_sums_in_expr(b)),
        _ => e.clone(),
    }
}

#[cfg(feature = "specfn")]
fn expand_bessel_in_expr(e: &Expr) -> Expr {
    use crate::specfn::SpecialFnKind;
    match e {
        Expr::SpecialFn(kind, args)
            if matches!(kind, SpecialFnKind::BesselJ | SpecialFnKind::BesselI)
                && args.len() == 2 =>
        {
            if let Some(ex) = expand_half_int_bessel(*kind, &args[0], &args[1]) {
                return ex;
            }
            e.clone()
        }
        Expr::Neg(a) => Expr::neg(expand_bessel_in_expr(a)),
        Expr::Add(a, b) => Expr::add(expand_bessel_in_expr(a), expand_bessel_in_expr(b)),
        Expr::Sub(a, b) => Expr::sub(expand_bessel_in_expr(a), expand_bessel_in_expr(b)),
        Expr::Mul(a, b) => Expr::mul(expand_bessel_in_expr(a), expand_bessel_in_expr(b)),
        Expr::Div(a, b) => Expr::div(expand_bessel_in_expr(a), expand_bessel_in_expr(b)),
        Expr::Pow(a, b) => Expr::pow(expand_bessel_in_expr(a), expand_bessel_in_expr(b)),
        _ => e.clone(),
    }
}

#[cfg(feature = "specfn")]
fn expand_half_int_bessel(kind: crate::specfn::SpecialFnKind, v: &Expr, z: &Expr) -> Option<Expr> {
    use crate::specfn::SpecialFnKind;
    use num_traits::ToPrimitive;
    let two_v = match v {
        Expr::Const(r) => {
            let t = r * num_rational::BigRational::from_integer(2.into());
            if crate::rational::Rat::is_integer(&t) {
                t.to_integer().to_i64()?
            } else {
                return None;
            }
        }
        Expr::Neg(inner) => match inner.as_ref() {
            Expr::Const(r) => {
                let t = r * num_rational::BigRational::from_integer(2.into());
                if crate::rational::Rat::is_integer(&t) {
                    -t.to_integer().to_i64()?
                } else {
                    return None;
                }
            }
            _ => return None,
        },
        _ => return None,
    };
    if two_v % 2 == 0 {
        return None;
    }
    let n = (two_v - 1) / 2; // v = n + 1/2
    if !(-5..=5).contains(&n) {
        return None;
    }
    let pref = Expr::sqrt(Expr::div(Expr::int(2), Expr::mul(Expr::pi(), z.clone())));
    let (mut f_m1, mut f_0) = match kind {
        SpecialFnKind::BesselJ => (
            Expr::mul(pref.clone(), Expr::cos(z.clone())), // J_{-1/2}
            Expr::mul(pref, Expr::sin(z.clone())),         // J_{1/2}
        ),
        SpecialFnKind::BesselI => (
            Expr::mul(pref.clone(), Expr::cosh(z.clone())), // I_{-1/2}
            Expr::mul(pref, Expr::sinh(z.clone())),         // I_{1/2}
        ),
        _ => return None,
    };
    if n == 0 {
        return Some(f_0);
    }
    if n == -1 {
        return Some(f_m1);
    }
    if n > 0 {
        for k in 0..n {
            // cur_v = k + 1/2 => 2*cur_v = 2*k + 1
            let two_vk = Expr::int(2 * k + 1);
            let next = match kind {
                SpecialFnKind::BesselJ => {
                    Expr::sub(Expr::mul(Expr::div(two_vk, z.clone()), f_0.clone()), f_m1)
                }
                SpecialFnKind::BesselI => {
                    Expr::sub(f_m1, Expr::mul(Expr::div(two_vk, z.clone()), f_0.clone()))
                }
                _ => unreachable!(),
            };
            f_m1 = f_0;
            f_0 = next;
        }
        Some(f_0)
    } else {
        // Step downward from v = -1/2 (f_m1) and v = 1/2 (f_0)
        // J_{v-1} = (2v/z)*J_v - J_{v+1}; I_{v-1} = (2v/z)*I_v + I_{v+1}
        let mut f_cur = f_m1; // v = -1/2
        let mut f_p1 = f_0; // v = 1/2
        for k in (n..(-1)).rev() {
            // computing v = k + 1/2 from v+1 = k + 3/2 (f_cur) and v+2 = k + 5/2 (f_p1)
            let two_vp1 = Expr::int(2 * k + 3);
            let prev = match kind {
                SpecialFnKind::BesselJ => Expr::sub(
                    Expr::mul(Expr::div(two_vp1, z.clone()), f_cur.clone()),
                    f_p1,
                ),
                SpecialFnKind::BesselI => Expr::add(
                    Expr::mul(Expr::div(two_vp1, z.clone()), f_cur.clone()),
                    f_p1,
                ),
                _ => unreachable!(),
            };
            f_p1 = f_cur;
            f_cur = prev;
        }
        Some(f_cur)
    }
}

#[cfg(feature = "specfn")]
fn split_expr_plus_int(e: &Expr) -> Option<(Expr, i64)> {
    use num_traits::ToPrimitive;
    let as_int = |x: &Expr| -> Option<i64> {
        match x {
            Expr::Const(r) if crate::rational::Rat::is_integer(r) => r.to_integer().to_i64(),
            Expr::Neg(inner) => match inner.as_ref() {
                Expr::Const(r) if crate::rational::Rat::is_integer(r) => {
                    r.to_integer().to_i64().map(|n| -n)
                }
                _ => None,
            },
            _ => None,
        }
    };
    match e {
        Expr::Add(a, b) => {
            if let Some(k) = as_int(b) {
                Some(((**a).clone(), k))
            } else {
                as_int(a).map(|k| ((**b).clone(), k))
            }
        }
        Expr::Sub(a, b) => as_int(b).map(|k| ((**a).clone(), -k)),
        _ => None,
    }
}

#[cfg(all(feature = "specfn", feature = "bfloat"))]
fn expr_contains_bfloat(e: &Expr) -> bool {
    match e {
        Expr::Bfloat(_) => true,
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Abs(a)
        | Expr::Factorial(a) => expr_contains_bfloat(a),
        Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Div(a, b)
        | Expr::Pow(a, b)
        | Expr::Atan2(a, b) => expr_contains_bfloat(a) || expr_contains_bfloat(b),
        Expr::SpecialFn(_, args) | Expr::Call(_, args) => args.iter().any(expr_contains_bfloat),
        _ => false,
    }
}

#[cfg(feature = "specfn")]
fn try_integrate_specfn(expr: &Expr, var: &str) -> Option<Expr> {
    use crate::specfn::SpecialFnKind;
    match expr {
        Expr::SpecialFn(SpecialFnKind::Hstep, args) if args.len() == 1 => {
            if matches!(&args[0], Expr::Var(v) if v == var) {
                return Some(Expr::mul(Expr::var(var), expr.clone()));
            }
            None
        }
        Expr::SpecialFn(SpecialFnKind::Sinc, args) if args.len() == 1 => {
            let arg = &args[0];
            if matches!(arg, Expr::Var(v) if v == var) {
                return Some(Expr::special_fn(
                    SpecialFnKind::ExpIntegralSi,
                    vec![Expr::var(var)],
                ));
            }
            if let Expr::Mul(a, b) = arg {
                for (c, v_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                    if matches!(v_side, Expr::Var(v) if v == var)
                        && !c.variables().iter().any(|x| x == var)
                    {
                        return Some(Expr::div(
                            Expr::special_fn(SpecialFnKind::ExpIntegralSi, vec![arg.clone()]),
                            c.clone(),
                        ));
                    }
                }
            }
            None
        }
        Expr::SpecialFn(SpecialFnKind::LambertW, args) if args.len() == 1 => {
            if matches!(&args[0], Expr::Var(v) if v == var) {
                let w = expr.clone();
                return Some(Expr::div(
                    Expr::mul(
                        Expr::var(var),
                        Expr::add(
                            Expr::sub(Expr::pow(w.clone(), Expr::int(2)), w.clone()),
                            Expr::int(1),
                        ),
                    ),
                    w,
                ));
            }
            None
        }
        Expr::SpecialFn(SpecialFnKind::GeneralizedLambertW, args) if args.len() == 2 => {
            if matches!(&args[1], Expr::Var(v) if v == var)
                && !args[0].variables().iter().any(|x| x == var)
            {
                let w = expr.clone();
                return Some(Expr::div(
                    Expr::mul(
                        Expr::var(var),
                        Expr::add(
                            Expr::sub(Expr::pow(w.clone(), Expr::int(2)), w.clone()),
                            Expr::int(1),
                        ),
                    ),
                    w,
                ));
            }
            None
        }
        Expr::SpecialFn(kind, args) if args.len() == 2 => {
            let (u, m) = (&args[0], &args[1]);
            if !matches!(u, Expr::Var(v) if v == var) || m.variables().iter().any(|x| x == var) {
                return None;
            }
            let sp = |k: SpecialFnKind| Expr::special_fn(k, vec![u.clone(), m.clone()]);
            match kind {
                SpecialFnKind::JacobiSn => {
                    let sm = Expr::sqrt(m.clone());
                    Some(Expr::div(
                        Expr::ln(Expr::sub(
                            sp(SpecialFnKind::JacobiDn),
                            Expr::mul(sm.clone(), sp(SpecialFnKind::JacobiCn)),
                        )),
                        sm,
                    ))
                }
                SpecialFnKind::JacobiCn => Some(Expr::div(
                    Expr::acos(sp(SpecialFnKind::JacobiDn)),
                    Expr::sqrt(m.clone()),
                )),
                SpecialFnKind::JacobiDn => Some(Expr::asin(sp(SpecialFnKind::JacobiSn))),
                SpecialFnKind::JacobiCd => {
                    let sm = Expr::sqrt(m.clone());
                    Some(Expr::div(
                        Expr::ln(Expr::add(
                            Expr::mul(sm.clone(), sp(SpecialFnKind::JacobiSd)),
                            sp(SpecialFnKind::JacobiNd),
                        )),
                        sm,
                    ))
                }
                SpecialFnKind::JacobiSd => {
                    let sm = Expr::sqrt(m.clone());
                    let cd = sp(SpecialFnKind::JacobiCd);
                    let dn = sp(SpecialFnKind::JacobiDn);
                    let sq = Expr::sqrt(Expr::sub(
                        Expr::int(1),
                        Expr::mul(m.clone(), Expr::pow(cd.clone(), Expr::int(2))),
                    ));
                    Some(Expr::neg(Expr::div(
                        Expr::mul(Expr::mul(sq, Expr::asin(Expr::mul(sm.clone(), cd))), dn),
                        Expr::mul(sm, Expr::sub(Expr::int(1), m.clone())),
                    )))
                }
                SpecialFnKind::JacobiNd => {
                    let cd = sp(SpecialFnKind::JacobiCd);
                    let sd = sp(SpecialFnKind::JacobiSd);
                    let sq =
                        Expr::sqrt(Expr::sub(Expr::int(1), Expr::pow(cd.clone(), Expr::int(2))));
                    Some(Expr::div(
                        Expr::mul(sq, Expr::acos(cd)),
                        Expr::mul(Expr::sub(Expr::int(1), m.clone()), sd),
                    ))
                }
                SpecialFnKind::JacobiDc => Some(Expr::ln(Expr::add(
                    sp(SpecialFnKind::JacobiNc),
                    sp(SpecialFnKind::JacobiSc),
                ))),
                SpecialFnKind::JacobiNc => {
                    let s1mm = Expr::sqrt(Expr::sub(Expr::int(1), m.clone()));
                    Some(Expr::div(
                        Expr::ln(Expr::add(
                            Expr::mul(s1mm.clone(), sp(SpecialFnKind::JacobiSc)),
                            sp(SpecialFnKind::JacobiDc),
                        )),
                        s1mm,
                    ))
                }
                SpecialFnKind::JacobiSc => {
                    let s1mm = Expr::sqrt(Expr::sub(Expr::int(1), m.clone()));
                    Some(Expr::div(
                        Expr::ln(Expr::add(
                            Expr::mul(s1mm.clone(), sp(SpecialFnKind::JacobiNc)),
                            sp(SpecialFnKind::JacobiDc),
                        )),
                        s1mm,
                    ))
                }
                SpecialFnKind::JacobiNs => Some(Expr::ln(Expr::sub(
                    sp(SpecialFnKind::JacobiDs),
                    sp(SpecialFnKind::JacobiCs),
                ))),
                SpecialFnKind::JacobiDs => Some(Expr::ln(Expr::div(
                    Expr::sub(Expr::int(1), sp(SpecialFnKind::JacobiCn)),
                    sp(SpecialFnKind::JacobiSn),
                ))),
                SpecialFnKind::JacobiCs => Some(Expr::ln(Expr::sub(
                    sp(SpecialFnKind::JacobiNs),
                    sp(SpecialFnKind::JacobiDs),
                ))),
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(feature = "specfn")]
fn try_defint_hstep(expr: &Expr, var: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    use crate::specfn::SpecialFnKind;
    let a = lo.eval(&std::collections::HashMap::new())?;
    let b = hi.eval(&std::collections::HashMap::new())?;
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    match expr {
        Expr::Add(x, y) => {
            let vx = try_defint_hstep(x, var, lo, hi)?;
            let vy = try_defint_hstep(y, var, lo, hi)?;
            Some(Expr::add(vx, vy))
        }
        Expr::SpecialFn(SpecialFnKind::Hstep, args) if args.len() == 1 => {
            let arg = &args[0];
            // Check c * x + d = 0 => root x0 = -d/c
            let (slope, offset) = match arg {
                Expr::Var(v) if v == var => (1.0, 0.0),
                Expr::Neg(i) if matches!(i.as_ref(), Expr::Var(v) if v == var) => (-1.0, 0.0),
                Expr::Sub(x, y) if matches!(x.as_ref(), Expr::Var(v) if v == var) => {
                    (1.0, -y.eval(&std::collections::HashMap::new())?)
                }
                Expr::Sub(x, y) if matches!(y.as_ref(), Expr::Var(v) if v == var) => {
                    (-1.0, x.eval(&std::collections::HashMap::new())?)
                }
                Expr::Add(x, y) if matches!(x.as_ref(), Expr::Var(v) if v == var) => {
                    (1.0, y.eval(&std::collections::HashMap::new())?)
                }
                Expr::Add(x, y) if matches!(y.as_ref(), Expr::Var(v) if v == var) => {
                    (1.0, x.eval(&std::collections::HashMap::new())?)
                }
                _ => return None,
            };
            let root = -offset / slope;
            let len = if slope > 0.0 {
                (b - root.max(a)).max(0.0)
            } else {
                (root.min(b) - a).max(0.0)
            };
            let r = crate::parser::parse_exact_rational(&format!("{len}"))?;
            Some(Expr::Const(r))
        }
        _ => None,
    }
}

/// Operational Laplace fallback for linearity with unknown functions `foo(u)` and `u^k * foo(u)`.
#[cfg(feature = "transform")]
fn try_laplace_operational(expr: &Expr, t: &str, s: &str) -> Option<Expr> {
    let noun = |e: &Expr| -> Expr {
        match crate::transform::laplace::try_laplace(e, t, s) {
            Ok(r) => r,
            Err(_) => Expr::Call(
                "laplace".to_string(),
                vec![e.clone(), Expr::var(t), Expr::var(s)],
            ),
        }
    };
    match expr {
        Expr::Add(a, b) => Some(Expr::add(
            try_laplace_operational(a, t, s).unwrap_or_else(|| noun(a)),
            try_laplace_operational(b, t, s).unwrap_or_else(|| noun(b)),
        )),
        Expr::Sub(a, b) => Some(Expr::sub(
            try_laplace_operational(a, t, s).unwrap_or_else(|| noun(a)),
            try_laplace_operational(b, t, s).unwrap_or_else(|| noun(b)),
        )),
        Expr::Neg(a) => Some(Expr::neg(
            try_laplace_operational(a, t, s).unwrap_or_else(|| noun(a)),
        )),
        Expr::Mul(a, b) => {
            let a_has_t = a.variables().iter().any(|v| v == t);
            let b_has_t = b.variables().iter().any(|v| v == t);
            if !a_has_t {
                return Some(Expr::mul(
                    (**a).clone(),
                    try_laplace_operational(b, t, s).unwrap_or_else(|| noun(b)),
                ));
            }
            if !b_has_t {
                return Some(Expr::mul(
                    (**b).clone(),
                    try_laplace_operational(a, t, s).unwrap_or_else(|| noun(a)),
                ));
            }
            // Time-shifting rule for unit_step(t - a) * g(t) => exp(-a*s) * L{g(t + a)}
            for (u_side, g_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                let u_arg = match u_side {
                    #[cfg(feature = "specfn")]
                    Expr::SpecialFn(
                        crate::specfn::SpecialFnKind::UnitStep
                        | crate::specfn::SpecialFnKind::Hstep,
                        uargs,
                    ) if uargs.len() == 1 => Some(&uargs[0]),
                    Expr::Call(name, uargs)
                        if (name == "unit_step" || name == "hstep") && uargs.len() == 1 =>
                    {
                        Some(&uargs[0])
                    }
                    _ => None,
                };
                if let Some(u_arg) = u_arg {
                    let shift = match u_arg {
                        Expr::Var(v) if v == t => Some(Expr::int(0)),
                        Expr::Sub(x, y)
                            if matches!(x.as_ref(), Expr::Var(v) if v == t)
                                && !y.variables().iter().any(|v| v == t) =>
                        {
                            Some(crate::simp::simp(y))
                        }
                        Expr::Add(x, y)
                            if matches!(x.as_ref(), Expr::Var(v) if v == t)
                                && !y.variables().iter().any(|v| v == t) =>
                        {
                            Some(crate::simp::simp(&Expr::neg((**y).clone())))
                        }
                        Expr::Add(x, y)
                            if matches!(y.as_ref(), Expr::Var(v) if v == t)
                                && !x.variables().iter().any(|v| v == t) =>
                        {
                            Some(crate::simp::simp(&Expr::neg((**x).clone())))
                        }
                        _ => None,
                    };
                    if let Some(a_shift) = shift {
                        let shifted = if a_shift.is_zero() {
                            g_side.clone()
                        } else {
                            crate::simp::simp(&crate::transform::laplace::subst(
                                g_side,
                                t,
                                &Expr::add(Expr::var(t), a_shift.clone()),
                            ))
                        };
                        let lg = try_laplace_operational(&shifted, t, s)
                            .unwrap_or_else(|| noun(&shifted));
                        return Some(if a_shift.is_zero() {
                            lg
                        } else {
                            Expr::mul(Expr::exp(Expr::neg(Expr::mul(a_shift, Expr::var(s)))), lg)
                        });
                    }
                }
            }
            // Frequency-shifting rule: exp(a*t) * g(t) => L{g(t)}(s - a)
            for (e_side, g_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                if let Expr::Exp(arg) = e_side {
                    let a_opt = match arg.as_ref() {
                        Expr::Var(v) if v == t => Some(Expr::int(1)),
                        Expr::Mul(x, y)
                            if matches!(y.as_ref(), Expr::Var(v) if v == t)
                                && !x.variables().iter().any(|v| v == t) =>
                        {
                            Some((**x).clone())
                        }
                        Expr::Mul(x, y)
                            if matches!(x.as_ref(), Expr::Var(v) if v == t)
                                && !y.variables().iter().any(|v| v == t) =>
                        {
                            Some((**y).clone())
                        }
                        _ => None,
                    };
                    if let Some(a_shift) = a_opt {
                        let s_shifted = crate::simp::simp(&Expr::sub(Expr::var(s), a_shift));
                        return Some(Expr::Call(
                            "laplace".into(),
                            vec![g_side.clone(), Expr::var(t), s_shifted],
                        ));
                    }
                }
            }
            for (t_side, g_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                let k_opt = if matches!(t_side, Expr::Var(v) if v == t) {
                    Some(1u32)
                } else if let Expr::Pow(base, exp) = t_side
                    && matches!(base.as_ref(), Expr::Var(v) if v == t)
                    && let Expr::Const(r) = exp.as_ref()
                    && crate::rational::Rat::is_integer(r)
                {
                    u32::try_from(r.to_integer())
                        .ok()
                        .filter(|&k| (1..=6).contains(&k))
                } else {
                    None
                };
                if let Some(k) = k_opt {
                    let lg = noun(g_side);
                    let d = if k == 1 {
                        Expr::Call("diff".into(), vec![lg, Expr::var(s)])
                    } else {
                        Expr::Call("diff".into(), vec![lg, Expr::var(s), Expr::int(k as i64)])
                    };
                    return Some(if k % 2 == 1 { Expr::neg(d) } else { d });
                }
                // Symbolic power t^n * g(t) => (-1)^n * 'diff('laplace(g(t), t, s), s, n)
                if let Expr::Pow(base, exp) = t_side
                    && matches!(base.as_ref(), Expr::Var(v) if v == t)
                    && !exp.variables().iter().any(|v| v == t)
                {
                    let lg = noun(g_side);
                    let d = Expr::Call("diff".into(), vec![lg, Expr::var(s), (**exp).clone()]);
                    return Some(Expr::mul(Expr::pow(Expr::int(-1), (**exp).clone()), d));
                }
            }
            None
        }
        Expr::Div(num, den) => {
            if matches!(den.as_ref(), Expr::Var(v) if v == t) {
                let lf = noun(num);
                return Some(Expr::Call(
                    "integrate".into(),
                    vec![lf, Expr::var(t), Expr::var(s), Expr::var("inf")],
                ));
            }
            if !den.variables().iter().any(|v| v == t) {
                return Some(Expr::div(
                    try_laplace_operational(num, t, s).unwrap_or_else(|| noun(num)),
                    (**den).clone(),
                ));
            }
            None
        }
        Expr::Call(fn_name, cargs) if cargs.len() == 1 => {
            let arg = &cargs[0];
            let coeff = match arg {
                Expr::Mul(a, b)
                    if matches!(b.as_ref(), Expr::Var(v) if v == t)
                        && !a.variables().iter().any(|x| x == t) =>
                {
                    Some((**a).clone())
                }
                Expr::Mul(a, b)
                    if matches!(a.as_ref(), Expr::Var(v) if v == t)
                        && !b.variables().iter().any(|x| x == t) =>
                {
                    Some((**b).clone())
                }
                _ => None,
            };
            if let Some(a) = coeff {
                let f_t = Expr::Call(fn_name.clone(), vec![Expr::var(t)]);
                let l_ft = Expr::Call("laplace".into(), vec![f_t, Expr::var(t), Expr::var(s)]);
                return Some(Expr::mul(
                    Expr::div(Expr::int(1), a.clone()),
                    Expr::Call(
                        "at".into(),
                        vec![
                            l_ft,
                            Expr::Call("=".into(), vec![Expr::var(s), Expr::div(Expr::var(s), a)]),
                        ],
                    ),
                ));
            }
            None
        }
        _ => None,
    }
}

fn eval_sort(env: &mut Env, args: &[Value]) -> EvalResult {
    let (items, pred) = match args {
        [Value::List(items)] => (items.clone(), None),
        [Value::List(items), p] => (items.clone(), Some(p.clone())),
        _ => return Err(EvalError::Runtime("sort expects (list[, pred])".into())),
    };
    let mut out = items;
    if let Some(p) = pred {
        // Simple insertion sort so we can propagate EvalError cleanly.
        for i in 1..out.len() {
            let mut j = i;
            while j > 0 {
                if crate::cancel::is_cancelled() {
                    return Err(EvalError::Cancelled);
                }
                let cmp = apply_value(env, &p, &[out[j].clone(), out[j - 1].clone()])?;
                match eval_predicate(env, &cmp) {
                    Some(true) => {
                        out.swap(j, j - 1);
                        j -= 1;
                    }
                    Some(false) => break,
                    None => {
                        return Err(EvalError::Runtime(format!(
                            "sort predicate returned non-boolean: {cmp}"
                        )));
                    }
                }
            }
        }
    } else {
        out.sort_by(crate::eval::value::cmp_great_value);
    }
    Ok(Value::List(out))
}

fn eval_map(env: &mut Env, args: &[Value], full: bool) -> EvalResult {
    if args.len() < 2 {
        return Err(EvalError::Runtime(
            "map expects at least 2 arguments".into(),
        ));
    }
    let f = &args[0];
    if args.len() == 2 {
        return map_single(env, f, &args[1], full);
    }
    // Multi-argument map across lists, sets, or expressions
    let mut seqs: Vec<(String, Vec<Value>)> = Vec::with_capacity(args.len() - 1);
    for a in &args[1..] {
        if is_mapatom(a) {
            return Err(EvalError::Runtime(format!("map: argument is an atom: {a}")));
        }
        seqs.push((value_op(a), value_args(env, a)));
    }
    let first_len = seqs[0].1.len();
    if env.is_maperror() && seqs.iter().any(|(_, s)| s.len() != first_len) {
        return Err(EvalError::Runtime(
            "map: arguments have different lengths".into(),
        ));
    }
    let n = seqs.iter().map(|(_, s)| s.len()).min().unwrap_or(0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        if crate::cancel::is_cancelled() {
            return Err(EvalError::Cancelled);
        }
        let call_args: Vec<Value> = seqs.iter().map(|(_, s)| s[i].clone()).collect();
        out.push(apply_value(env, f, &call_args)?);
    }
    Ok(rebuild_value(&seqs[0].0, out))
}

fn map_single(env: &mut Env, f: &Value, target: &Value, full: bool) -> EvalResult {
    if is_mapatom(target) {
        return Err(EvalError::Runtime(format!(
            "map: cannot map over atom {target}"
        )));
    }
    let op = value_op(target);
    let items = value_args(env, target);
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if crate::cancel::is_cancelled() {
            return Err(EvalError::Cancelled);
        }
        if full && !is_mapatom(&item) {
            out.push(map_single(env, f, &item, true)?);
        } else {
            out.push(apply_value(env, f, std::slice::from_ref(&item))?);
        }
    }
    Ok(rebuild_value(&op, out))
}

fn eval_maplist(env: &mut Env, args: &[Value]) -> EvalResult {
    if args.len() < 2 {
        return Err(EvalError::Runtime("maplist expects at least 2 args".into()));
    }
    let f = &args[0];
    let mut seqs = Vec::with_capacity(args.len() - 1);
    for a in &args[1..] {
        if is_mapatom(a) {
            return Err(EvalError::Runtime(format!(
                "maplist: argument is an atom: {a}"
            )));
        }
        seqs.push(value_args(env, a));
    }
    let n = seqs.iter().map(Vec::len).min().unwrap_or(0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        if crate::cancel::is_cancelled() {
            return Err(EvalError::Cancelled);
        }
        let call_args: Vec<Value> = seqs.iter().map(|s| s[i].clone()).collect();
        out.push(apply_value(env, f, &call_args)?);
    }
    Ok(Value::List(out))
}

fn eval_matrixmap(env: &mut Env, args: &[Value]) -> EvalResult {
    if args.len() < 2 {
        return Err(EvalError::Runtime("matrixmap expects >= 2 args".into()));
    }
    let f = &args[0];
    let mut mats = Vec::with_capacity(args.len() - 1);
    for a in &args[1..] {
        match a {
            Value::Matrix(rows) => mats.push(rows),
            _ => {
                return Err(EvalError::Runtime(
                    "matrixmap expects matrix arguments".into(),
                ));
            }
        }
    }
    let nrows = mats[0].len();
    let mut out_rows = Vec::with_capacity(nrows);
    for r in 0..nrows {
        let ncols = mats[0][r].len();
        let mut row = Vec::with_capacity(ncols);
        for c in 0..ncols {
            let call_args: Vec<Value> = mats.iter().map(|m| m[r][c].clone()).collect();
            row.push(apply_value(env, f, &call_args)?);
        }
        out_rows.push(row);
    }
    Ok(Value::Matrix(out_rows))
}

fn eval_part(env: &Env, args: &[Value]) -> EvalResult {
    if args.is_empty() {
        return Err(EvalError::Runtime("part expects at least 1 arg".into()));
    }
    let mut cur = args[0].clone();
    for idx_v in &args[1..] {
        let idx = idx_v
            .as_i64()
            .ok_or_else(|| EvalError::Runtime("part index must be integer".into()))?;
        if idx == 0 {
            cur = Value::Str(value_op(&cur));
        } else if idx > 0 {
            let items = value_args(env, &cur);
            cur = items
                .get(idx as usize - 1)
                .cloned()
                .ok_or_else(|| EvalError::Runtime(format!("part index {idx} out of range")))?;
        } else {
            return Err(EvalError::Runtime("part negative index unsupported".into()));
        }
    }
    Ok(cur)
}

fn is_atom(v: &Value) -> bool {
    matches!(
        v,
        Value::Expr(Expr::Var(_))
            | Value::Expr(Expr::Const(_))
            | Value::Expr(Expr::Pi)
            | Value::Expr(Expr::E)
            | Value::Expr(Expr::I)
            | Value::Bool(_)
            | Value::Str(_)
            | Value::Symbol(_)
            | Value::Done
    )
}

fn is_mapatom(v: &Value) -> bool {
    is_atom(v) || matches!(v, Value::SubscriptedFn(_, _))
}

fn flatten_expr_add(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Add(a, b) => {
            flatten_expr_add(a, out);
            flatten_expr_add(b, out);
        }
        Expr::Sub(a, b) => {
            flatten_expr_add(a, out);
            out.push(Expr::neg(b.as_ref().clone()));
        }
        other => out.push(other.clone()),
    }
}

fn flatten_expr_mul(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Mul(a, b) => {
            flatten_expr_mul(a, out);
            flatten_expr_mul(b, out);
        }
        other => out.push(other.clone()),
    }
}

fn value_op(v: &Value) -> String {
    match v {
        Value::List(_) => "[".to_string(),
        Value::Set(_) => "{".to_string(),
        Value::Matrix(_) => "matrix".to_string(),
        Value::Eq(_, _) => "=".to_string(),
        Value::Rel(op, _, _) => op.as_str().to_string(),
        Value::BoolExpr(op, _) => op.as_str().to_string(),
        Value::Call(name, _) => name.clone(),
        Value::Quoted(stmt) => match stmt.as_ref() {
            Stmt::If(_, _) => "if".to_string(),
            Stmt::BoolOp(op, _) => op.as_str().to_string(),
            Stmt::Rel(op, _, _) => op.as_str().to_string(),
            Stmt::Call(callee, _) => callee.to_maxima_string(),
            _ => "quote".to_string(),
        },
        Value::Expr(e) => match e {
            Expr::Add(_, _) | Expr::Sub(_, _) => "+".to_string(),
            Expr::Mul(_, _) => "*".to_string(),
            Expr::Div(_, _) => "/".to_string(),
            Expr::Pow(_, _) => "^".to_string(),
            Expr::Neg(_) => "-".to_string(),
            Expr::Sin(_) => "sin".to_string(),
            Expr::Cos(_) => "cos".to_string(),
            Expr::Tan(_) => "tan".to_string(),
            Expr::Exp(_) => "exp".to_string(),
            Expr::Ln(_) => "log".to_string(),
            Expr::Sqrt(_) => "sqrt".to_string(),
            Expr::Sinh(_) => "sinh".to_string(),
            Expr::Cosh(_) => "cosh".to_string(),
            Expr::Tanh(_) => "tanh".to_string(),
            _ => e.to_string(),
        },
        _ => v.to_maxima_string(),
    }
}

fn value_args(env: &Env, v: &Value) -> Vec<Value> {
    match v {
        Value::List(items) => items.clone(),
        Value::Set(s) => s.iter().cloned().collect(),
        Value::Matrix(rows) => rows.iter().cloned().map(Value::List).collect(),
        Value::Eq(l, r) => vec![l.as_ref().clone(), r.as_ref().clone()],
        Value::Rel(_, l, r) => vec![l.as_ref().clone(), r.as_ref().clone()],
        Value::BoolExpr(_, args) => args.clone(),
        Value::Call(_, args) => args.clone(),
        Value::Quoted(stmt) => match stmt.as_ref() {
            Stmt::If(branches, else_br) => {
                let mut out = Vec::new();
                for (c, t) in branches {
                    out.push(eval_quoted(env, c));
                    out.push(eval_quoted(env, t));
                }
                if let Some(e) = else_br {
                    out.push(eval_quoted(env, e));
                }
                out
            }
            _ => vec![],
        },
        Value::Expr(e) => match e {
            Expr::Add(_, _) => {
                let mut terms = Vec::new();
                flatten_expr_add(e, &mut terms);
                terms.into_iter().map(Value::Expr).collect()
            }
            Expr::Sub(a, b) => vec![
                Value::Expr(a.as_ref().clone()),
                Value::Expr(Expr::neg(b.as_ref().clone())),
            ],
            Expr::Mul(_, _) => {
                let mut factors = Vec::new();
                flatten_expr_mul(e, &mut factors);
                factors.into_iter().map(Value::Expr).collect()
            }
            Expr::Div(a, b) | Expr::Pow(a, b) => {
                vec![
                    Value::Expr(a.as_ref().clone()),
                    Value::Expr(b.as_ref().clone()),
                ]
            }
            Expr::Neg(a)
            | Expr::Sin(a)
            | Expr::Cos(a)
            | Expr::Tan(a)
            | Expr::Exp(a)
            | Expr::Ln(a)
            | Expr::Sqrt(a)
            | Expr::Sinh(a)
            | Expr::Cosh(a)
            | Expr::Tanh(a) => {
                vec![Value::Expr(a.as_ref().clone())]
            }
            _ => vec![],
        },
        _ => vec![],
    }
}

fn rebuild_value(op: &str, items: Vec<Value>) -> Value {
    match op {
        "[" => Value::List(items),
        "{" => Value::Set(items.into_iter().collect()),
        "matrix" => {
            let rows = items
                .into_iter()
                .map(|v| match v {
                    Value::List(r) => r,
                    other => vec![other],
                })
                .collect();
            Value::Matrix(rows)
        }
        "if" if items.len() == 3 => Value::Call("if".to_string(), items),
        "=" if items.len() == 2 => Value::Rel(
            RelOp::Eq,
            Box::new(items[0].clone()),
            Box::new(items[1].clone()),
        ),
        "#" if items.len() == 2 => Value::Rel(
            RelOp::Ne,
            Box::new(items[0].clone()),
            Box::new(items[1].clone()),
        ),
        "<" if items.len() == 2 => Value::Rel(
            RelOp::Lt,
            Box::new(items[0].clone()),
            Box::new(items[1].clone()),
        ),
        "<=" if items.len() == 2 => Value::Rel(
            RelOp::Le,
            Box::new(items[0].clone()),
            Box::new(items[1].clone()),
        ),
        ">" if items.len() == 2 => Value::Rel(
            RelOp::Gt,
            Box::new(items[0].clone()),
            Box::new(items[1].clone()),
        ),
        ">=" if items.len() == 2 => Value::Rel(
            RelOp::Ge,
            Box::new(items[0].clone()),
            Box::new(items[1].clone()),
        ),
        "+" if items.len() >= 2 => {
            if items.iter().all(|x| x.as_expr().is_some()) {
                let mut iter = items.into_iter().filter_map(|x| x.as_expr());
                if let Some(first) = iter.next() {
                    return Value::Expr(iter.fold(first, Expr::add));
                }
                return Value::Expr(Expr::int(0));
            }
            let mut iter = items.into_iter();
            let Some(first) = iter.next() else {
                return Value::Expr(Expr::int(0));
            };
            iter.fold(first, |acc, x| Value::Call("+".to_string(), vec![acc, x]))
        }
        "*" if items.len() >= 2 => {
            if items.iter().all(|x| x.as_expr().is_some()) {
                let mut iter = items.into_iter().filter_map(|x| x.as_expr());
                if let Some(first) = iter.next() {
                    return Value::Expr(iter.fold(first, Expr::mul));
                }
                return Value::Expr(Expr::int(1));
            }
            let mut iter = items.into_iter();
            let Some(first) = iter.next() else {
                return Value::Expr(Expr::int(1));
            };
            iter.fold(first, |acc, x| Value::Call("*".to_string(), vec![acc, x]))
        }
        "-" if items.len() == 1 => {
            if let Some(a) = items[0].as_expr() {
                return Value::Expr(Expr::neg(a));
            }
            Value::Call("-".to_string(), items)
        }
        "-" if items.len() == 2 => {
            if let (Some(a), Some(b)) = (items[0].as_expr(), items[1].as_expr()) {
                return Value::Expr(Expr::sub(a, b));
            }
            Value::Call("-".to_string(), items)
        }
        _ => Value::Call(op.to_string(), items),
    }
}

fn subst_value(new_v: &Value, old_v: &Value, target: &Value) -> Value {
    if target == old_v {
        return new_v.clone();
    }
    match target {
        Value::List(items) => Value::List(
            items
                .iter()
                .map(|it| subst_value(new_v, old_v, it))
                .collect(),
        ),
        Value::Set(s) => Value::Set(s.iter().map(|it| subst_value(new_v, old_v, it)).collect()),
        Value::Matrix(rows) => Value::Matrix(
            rows.iter()
                .map(|r| r.iter().map(|it| subst_value(new_v, old_v, it)).collect())
                .collect(),
        ),
        Value::Eq(l, r) => Value::Eq(
            Box::new(subst_value(new_v, old_v, l)),
            Box::new(subst_value(new_v, old_v, r)),
        ),
        Value::Rel(op, l, r) => Value::Rel(
            *op,
            Box::new(subst_value(new_v, old_v, l)),
            Box::new(subst_value(new_v, old_v, r)),
        ),
        Value::Call(op, args) => Value::Call(
            op.clone(),
            args.iter()
                .map(|it| subst_value(new_v, old_v, it))
                .collect(),
        ),
        Value::Expr(te) => {
            if let (Some(ne), Some(oe)) = (new_v.as_expr(), old_v.as_expr())
                && let Expr::Var(var_name) = oe
            {
                return Value::Expr(crate::maxima_ops::subst_expr(&ne, &var_name, te));
            }
            target.clone()
        }
        _ => target.clone(),
    }
}

fn format_in_base(n: i64, base: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let neg = n < 0;
    let mut val = n.unsigned_abs();
    let b = u64::from(base.clamp(2, 36));
    let digits = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut buf = Vec::new();
    while val > 0 {
        buf.push(digits[(val % b) as usize] as char);
        val /= b;
    }
    if base > 10 && buf.last().is_some_and(char::is_ascii_alphabetic) {
        buf.push('0');
    }
    if neg {
        buf.push('-');
    }
    buf.into_iter().rev().collect()
}

#[cfg(feature = "numth")]
fn value_to_bigint(v: &Value) -> Option<num_bigint::BigInt> {
    if let Some(Expr::Const(r)) = v.as_expr()
        && crate::rational::Rat::is_integer(&r)
    {
        return Some(r.to_integer());
    }
    None
}

#[cfg(feature = "numth")]
fn bigint_to_value(n: num_bigint::BigInt) -> Value {
    Value::Expr(Expr::constant(crate::rational::BigRational::from_integer(
        n,
    )))
}

#[cfg(feature = "numth")]
fn value_to_factors(v: &Value) -> Option<Vec<(num_bigint::BigInt, u64)>> {
    use num_traits::ToPrimitive;
    let Value::List(items) = v else {
        return None;
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Value::List(pair) = item
            && pair.len() == 2
        {
            let p = value_to_bigint(&pair[0])?;
            let e = value_to_bigint(&pair[1])?.to_u64()?;
            out.push((p, e));
        } else {
            return None;
        }
    }
    Some(out)
}

#[cfg(feature = "numth")]
fn try_call_numth(env: &mut Env, name: &str, args: &[Value]) -> Option<EvalResult> {
    use crate::numth::{self, gf};
    use num_traits::ToPrimitive;

    match name {
        "primep" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?;
            Some(Ok(Value::Bool(numth::primep(&n))))
        }
        "next_prime" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?;
            Some(Ok(bigint_to_value(numth::next_prime(&n))))
        }
        "prev_prime" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?;
            match numth::prev_prime(&n) {
                Some(p) => Some(Ok(bigint_to_value(p))),
                None => Some(Err(EvalError::Runtime("prev_prime: no prime < n".into()))),
            }
        }
        "ifactors" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?;
            let pairs = numth::ifactors(&n)
                .into_iter()
                .map(|(p, e)| {
                    Value::List(vec![
                        bigint_to_value(p),
                        bigint_to_value(num_bigint::BigInt::from(e)),
                    ])
                })
                .collect();
            Some(Ok(Value::List(pairs)))
        }
        "divisors" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?;
            let items: std::collections::BTreeSet<Value> = numth::divisors(&n)
                .into_iter()
                .map(bigint_to_value)
                .collect();
            Some(Ok(Value::Set(items)))
        }
        "divsum" => match args {
            [a] => {
                let n = value_to_bigint(a)?;
                Some(Ok(bigint_to_value(numth::divsum(&n, 1))))
            }
            [a, b] => {
                let n = value_to_bigint(a)?;
                let k = value_to_bigint(b)?.to_u32()?;
                Some(Ok(bigint_to_value(numth::divsum(&n, k))))
            }
            _ => None,
        },
        "totient" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?;
            Some(Ok(bigint_to_value(numth::totient(&n))))
        }
        "moebius" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?;
            Some(Ok(bigint_to_value(num_bigint::BigInt::from(
                numth::moebius(&n),
            ))))
        }
        "jacobi" => {
            let [a, b] = args else { return None };
            let x = value_to_bigint(a)?;
            let y = value_to_bigint(b)?;
            Some(Ok(bigint_to_value(num_bigint::BigInt::from(
                numth::jacobi(&x, &y),
            ))))
        }
        "power_mod" => {
            let [a, b, c] = args else { return None };
            let base = value_to_bigint(a)?;
            let exp = value_to_bigint(b)?;
            let modulus = value_to_bigint(c)?;
            match numth::power_mod(&base, &exp, &modulus) {
                Some(r) => Some(Ok(bigint_to_value(r))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "inv_mod" => {
            let [a, b] = args else { return None };
            let x = value_to_bigint(a)?;
            let m = value_to_bigint(b)?;
            match numth::inv_mod(&x, &m) {
                Some(r) => Some(Ok(bigint_to_value(r))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "chinese" => {
            let [Value::List(rems), Value::List(mods)] = args else {
                return None;
            };
            let rs: Option<Vec<_>> = rems.iter().map(value_to_bigint).collect();
            let ms: Option<Vec<_>> = mods.iter().map(value_to_bigint).collect();
            let (rs, ms) = (rs?, ms?);
            match numth::chinese(&rs, &ms) {
                Some(r) => Some(Ok(bigint_to_value(r))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "primes" => {
            let [a, b] = args else { return None };
            let lo = value_to_bigint(a)?;
            let hi = value_to_bigint(b)?;
            let items = numth::primes_range(&lo, &hi)
                .into_iter()
                .map(bigint_to_value)
                .collect();
            Some(Ok(Value::List(items)))
        }
        "zn_order" => match args {
            [a, b] => {
                let x = value_to_bigint(a)?;
                let n = value_to_bigint(b)?;
                match numth::zn_order(&x, &n) {
                    Some(r) => Some(Ok(bigint_to_value(r))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            [a, b, fs_v] => {
                let x = value_to_bigint(a)?;
                let n = value_to_bigint(b)?;
                let fs = value_to_factors(fs_v)?;
                match numth::zn_order_with_factors(&x, &n, &fs) {
                    Some(r) => Some(Ok(bigint_to_value(r))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            _ => None,
        },
        "zn_primroot" => match args {
            [a] => {
                let n = value_to_bigint(a)?;
                match numth::zn_primroot(&n) {
                    Some(r) => Some(Ok(bigint_to_value(r))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            [a, fs_v] => {
                let n = value_to_bigint(a)?;
                let fs = value_to_factors(fs_v)?;
                match numth::zn_primroot_with_factors(&n, &fs) {
                    Some(r) => Some(Ok(bigint_to_value(r))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            _ => None,
        },
        "zn_primroot_p" => match args {
            [g_v, n_v] => {
                let g = value_to_bigint(g_v)?;
                let n = value_to_bigint(n_v)?;
                let phi = numth::totient(&n);
                let fs = numth::ifactors(&phi);
                Some(Ok(Value::Bool(numth::zn_primroot_p_with_factors(
                    &g, &n, &fs,
                ))))
            }
            [g_v, n_v, fs_v] => {
                let g = value_to_bigint(g_v)?;
                let n = value_to_bigint(n_v)?;
                let fs = value_to_factors(fs_v)?;
                Some(Ok(Value::Bool(numth::zn_primroot_p_with_factors(
                    &g, &n, &fs,
                ))))
            }
            _ => None,
        },
        "zn_log" => match args {
            [a_v, g_v, p_v] => {
                let a = value_to_bigint(a_v)?;
                let g = value_to_bigint(g_v)?;
                let p = value_to_bigint(p_v)?;
                let phi = numth::totient(&p);
                let fs = numth::ifactors(&phi);
                match numth::zn_log_with_factors(&a, &g, &p, &fs) {
                    Some(r) => Some(Ok(bigint_to_value(r))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            [a_v, g_v, p_v, fs_v] => {
                let a = value_to_bigint(a_v)?;
                let g = value_to_bigint(g_v)?;
                let p = value_to_bigint(p_v)?;
                let fs = value_to_factors(fs_v)?;
                match numth::zn_log_with_factors(&a, &g, &p, &fs) {
                    Some(r) => Some(Ok(bigint_to_value(r))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            _ => None,
        },
        "cf" => {
            let [a] = args else { return None };
            if let Some(Expr::Const(r)) = a.as_expr() {
                let terms = numth::cf_rational(&r)
                    .into_iter()
                    .map(bigint_to_value)
                    .collect();
                Some(Ok(Value::List(terms)))
            } else {
                None
            }
        }
        "cfdisrep" => {
            let [Value::List(items)] = args else {
                return None;
            };
            let terms: Option<Vec<_>> = items.iter().map(value_to_bigint).collect();
            let terms = terms?;
            Some(Ok(Value::Expr(numth::cfdisrep_expr(&terms))))
        }
        "cfexpand" => {
            let [Value::List(items)] = args else {
                return None;
            };
            let terms: Option<Vec<_>> = items.iter().map(value_to_bigint).collect();
            let terms = terms?;
            let mat = numth::cfexpand(&terms);
            let rows = vec![
                vec![
                    bigint_to_value(mat[0][0].clone()),
                    bigint_to_value(mat[0][1].clone()),
                ],
                vec![
                    bigint_to_value(mat[1][0].clone()),
                    bigint_to_value(mat[1][1].clone()),
                ],
            ];
            Some(Ok(Value::Matrix(rows)))
        }
        "fib" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?.to_i64()?;
            Some(Ok(bigint_to_value(numth::fib(n))))
        }
        "lucas" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?.to_i64()?;
            Some(Ok(bigint_to_value(numth::lucas(n))))
        }
        "bern" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?.to_u32()?;
            Some(Ok(Value::Expr(Expr::constant(numth::bern(n)))))
        }
        "bernpoly" => {
            let [x_v, n_v] = args else { return None };
            let x = x_v.as_expr()?;
            let n = value_to_bigint(n_v)?.to_u32()?;
            Some(Ok(Value::Expr(numth::bernpoly(&x, n))))
        }
        "euler" => {
            let [a] = args else { return None };
            let n = value_to_bigint(a)?.to_u32()?;
            Some(Ok(bigint_to_value(numth::euler(n))))
        }
        "eulerpoly" => {
            let [x_v, n_v] = args else { return None };
            let x = x_v.as_expr()?;
            let n = value_to_bigint(n_v)?.to_u32()?;
            Some(Ok(Value::Expr(numth::eulerpoly(&x, n))))
        }
        "solve_congruences" => match args {
            [Value::List(rems), Value::List(mods)] => {
                let rs: Option<Vec<_>> = rems.iter().map(value_to_bigint).collect();
                let ms: Option<Vec<_>> = mods.iter().map(value_to_bigint).collect();
                let (rs, ms) = (rs?, ms?);
                match numth::chinese(&rs, &ms) {
                    Some(r) => Some(Ok(bigint_to_value(r))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            [Value::List(rems), Value::List(mods), ret_lcm] => {
                let rs: Option<Vec<_>> = rems.iter().map(value_to_bigint).collect();
                let ms: Option<Vec<_>> = mods.iter().map(value_to_bigint).collect();
                let (rs, ms) = (rs?, ms?);
                match numth::chinese(&rs, &ms) {
                    Some(r) => {
                        if matches!(ret_lcm, Value::Bool(true)) {
                            let mut lcm = num_bigint::BigInt::from(1u8);
                            for m in &ms {
                                let g = numth::gcd_bigint(&lcm, m);
                                lcm = (lcm / g) * m;
                            }
                            Some(Ok(Value::List(vec![
                                bigint_to_value(r),
                                bigint_to_value(lcm),
                            ])))
                        } else {
                            Some(Ok(bigint_to_value(r)))
                        }
                    }
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            _ => None,
        },
        "zn_determinant" => {
            let [Value::Matrix(rows), p_v] = args else {
                return None;
            };
            let p = value_to_bigint(p_v)?;
            let mat: Option<Vec<Vec<_>>> = rows
                .iter()
                .map(|r| r.iter().map(value_to_bigint).collect())
                .collect();
            Some(Ok(bigint_to_value(numth::zn_determinant(&mat?, &p))))
        }
        "zn_invert_by_lu" => {
            let [Value::Matrix(rows), p_v] = args else {
                return None;
            };
            let p = value_to_bigint(p_v)?;
            let mat: Option<Vec<Vec<_>>> = rows
                .iter()
                .map(|r| r.iter().map(value_to_bigint).collect())
                .collect();
            match numth::zn_invert_by_lu(&mat?, &p) {
                Some(inv) => Some(Ok(Value::Matrix(
                    inv.into_iter()
                        .map(|r| r.into_iter().map(bigint_to_value).collect())
                        .collect(),
                ))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gcfactor" => {
            let [a] = args else { return None };
            let e = a.as_expr()?;
            let resolved = env.resolve_expr(&e);
            if let Some((re, im)) = numth::extract_gaussian_int(&resolved) {
                Some(Ok(Value::Expr(numth::gcfactor_expr(&re, &im))))
            } else {
                Some(Ok(a.clone()))
            }
        }
        _ if name.starts_with("gf_") => try_call_gf(env, name, args),
        "ef_add" => {
            let st = env.gf_state.as_ref()?;
            let pu = st.p.to_biguint()?;
            let mut acc = Vec::new();
            for a in args {
                let p = gf::n2p_base(value_to_bigint(a)?.to_biguint()?, &pu);
                acc = st.add(&acc, &p);
            }
            Some(Ok(bigint_to_value(num_bigint::BigInt::from(gf::p2n_base(
                &acc, &pu,
            )))))
        }
        "ef_mult" => {
            let st = env.gf_state.as_ref()?;
            let pu = st.p.to_biguint()?;
            let mut acc = gf::fp_one();
            for a in args {
                let p = gf::n2p_base(value_to_bigint(a)?.to_biguint()?, &pu);
                acc = st.mult(&acc, &p);
            }
            Some(Ok(bigint_to_value(num_bigint::BigInt::from(gf::p2n_base(
                &acc, &pu,
            )))))
        }
        "ef_inv" => {
            let [a] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pu = st.p.to_biguint()?;
            let pa = gf::n2p_base(value_to_bigint(a)?.to_biguint()?, &pu);
            match st.inv(&pa) {
                Some(inv) => Some(Ok(bigint_to_value(num_bigint::BigInt::from(gf::p2n_base(
                    &inv, &pu,
                ))))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "ef_unset" => Some(Ok(Value::Bool(true))),
        "ef_set_data" | "ef_infolist" => {
            let st = env.gf_state.as_ref()?;
            let pu = st.p.to_biguint()?;
            let prim_code = st
                .primitive
                .as_ref()
                .map(|g| num_bigint::BigInt::from(gf::p2n_base(g, &pu)))
                .unwrap_or_else(|| num_bigint::BigInt::from(0u8));
            Some(Ok(Value::List(vec![
                Value::Expr(Expr::var("x")),
                bigint_to_value(prim_code),
                bigint_to_value(num_bigint::BigInt::from(st.card.clone())),
                bigint_to_value(num_bigint::BigInt::from(st.ord.clone())),
            ])))
        }
        "ef_invert_by_lu" => {
            let [Value::Matrix(rows)] = args else {
                return None;
            };
            let st = env.gf_state.as_ref()?;
            let pu = st.p.to_biguint()?;
            let mat: Option<Vec<Vec<_>>> = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|v| {
                            value_to_bigint(v)
                                .and_then(|b| b.to_biguint())
                                .map(|u| gf::n2p_base(u, &pu))
                        })
                        .collect()
                })
                .collect();
            match st.invert_matrix(&mat?) {
                Some(inv) => Some(Ok(Value::Matrix(
                    inv.into_iter()
                        .map(|r| {
                            r.into_iter()
                                .map(|p| {
                                    bigint_to_value(num_bigint::BigInt::from(gf::p2n_base(&p, &pu)))
                                })
                                .collect()
                        })
                        .collect(),
                ))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        _ => None,
    }
}

#[cfg(feature = "numth")]
fn try_call_gf(env: &mut Env, name: &str, args: &[Value]) -> Option<EvalResult> {
    use crate::numth::gf;
    use num_traits::ToPrimitive;

    let parse_poly = |v: &Value, p: &num_bigint::BigInt| -> Option<gf::FpPoly> {
        let e = v.as_expr()?;
        let var = e
            .variables()
            .into_iter()
            .next()
            .unwrap_or_else(|| "x".to_string());
        gf::expr_to_fp_poly(&e, &var, p)
    };
    let poly_to_val =
        |poly: &gf::FpPoly, var: &str| -> Value { Value::Expr(gf::fp_poly_to_expr(poly, var)) };

    match name {
        "gf_unset" => {
            env.gf_state = None;
            Some(Ok(Value::Done))
        }
        "gf_set_data" | "gf_minimal_set" => {
            let p = value_to_bigint(args.first()?)?;
            let red_opt = if let Some(rv) = args.get(1) {
                if let Some(n) = value_to_bigint(rv) {
                    if args.len() == 2 {
                        let exp = n.to_usize()?;
                        if exp == 1 {
                            Some(gf::fp_x())
                        } else {
                            gf::GfState::find_irreducible(&p, exp, env.gf_coeff_limit)
                        }
                    } else {
                        Some(parse_poly(rv, &p)?)
                    }
                } else {
                    Some(parse_poly(rv, &p)?)
                }
            } else {
                None
            };
            match gf::GfState::set_data(p, red_opt, env.gf_coeff_limit) {
                Ok(state) => {
                    let info = gf_infolist_value(&state);
                    env.gf_state = Some(state);
                    Some(Ok(info))
                }
                Err(e) => Some(Err(EvalError::Runtime(e))),
            }
        }
        "gf_infolist" => {
            let st = env.gf_state.as_ref()?;
            Some(Ok(gf_infolist_value(st)))
        }
        "gf_characteristic" => {
            let st = env.gf_state.as_ref()?;
            Some(Ok(bigint_to_value(st.p.clone())))
        }
        "gf_reduction" => {
            let st = env.gf_state.as_ref()?;
            Some(Ok(poly_to_val(&st.red, "x")))
        }
        "gf_exponent" => {
            let st = env.gf_state.as_ref()?;
            Some(Ok(bigint_to_value(num_bigint::BigInt::from(st.exp))))
        }
        "gf_cardinality" => {
            let st = env.gf_state.as_ref()?;
            Some(Ok(bigint_to_value(num_bigint::BigInt::from(
                st.card.clone(),
            ))))
        }
        "gf_order" => match args {
            [] => {
                let st = env.gf_state.as_ref()?;
                Some(Ok(bigint_to_value(num_bigint::BigInt::from(
                    st.ord.clone(),
                ))))
            }
            [a] => {
                let st = env.gf_state.as_ref()?;
                let pa = gf::fp_rem(&parse_poly(a, &st.p)?, &st.red, &st.p);
                if pa.is_empty() {
                    return Some(Ok(Value::Bool(false)));
                }
                if gf::fp_is_one(&pa) {
                    return Some(Ok(bigint_to_value(num_bigint::BigInt::from(1u8))));
                }
                let mut ord = num_bigint::BigInt::from(st.ord.clone());
                for (q, _) in &st.ord_factors {
                    while (&ord % q) == num_bigint::BigInt::from(0u8) {
                        let cand = &ord / q;
                        if let Some(cu) = cand.to_biguint()
                            && gf::fp_is_one(&gf::fp_powmod(&pa, &cu, &st.red, &st.p))
                        {
                            ord = cand;
                        } else {
                            break;
                        }
                    }
                }
                Some(Ok(bigint_to_value(ord)))
            }
            _ => None,
        },
        "gf_primitive" => {
            let st = env.gf_state.as_ref()?;
            Some(Ok(match &st.primitive {
                Some(g) => poly_to_val(g, "x"),
                None => Value::Symbol("unknown".to_string()),
            }))
        }
        "gf_primitive_p" => {
            let [a] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let g = parse_poly(a, &st.p)?;
            Some(Ok(Value::Bool(st.is_primitive(&g))))
        }
        "gf_irreducible" => {
            let [p_v, n_v] = args else { return None };
            let p = value_to_bigint(p_v)?;
            let n = value_to_bigint(n_v)?.to_usize()?;
            match gf::GfState::find_irreducible(&p, n, env.gf_coeff_limit) {
                Some(f) => Some(Ok(poly_to_val(&f, "x"))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gf_irreducible_p" => match args {
            [f_v] => {
                let st = env.gf_state.as_ref()?;
                let f = parse_poly(f_v, &st.p)?;
                Some(Ok(Value::Bool(gf::fp_is_irreducible(&f, &st.p))))
            }
            [f_v, p_v] => {
                let p = value_to_bigint(p_v)?;
                let f = parse_poly(f_v, &p)?;
                Some(Ok(Value::Bool(gf::fp_is_irreducible(&f, &p))))
            }
            _ => None,
        },
        "gf_add" => {
            let st = env.gf_state.as_ref()?;
            let mut acc = Vec::new();
            for a in args {
                let p = parse_poly(a, &st.p)?;
                acc = st.add(&acc, &p);
            }
            Some(Ok(poly_to_val(&acc, "x")))
        }
        "gf_sub" => {
            let [a, b] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            let pb = parse_poly(b, &st.p)?;
            Some(Ok(poly_to_val(&st.sub(&pa, &pb), "x")))
        }
        "gf_neg" => {
            let [a] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            Some(Ok(poly_to_val(&st.neg(&pa), "x")))
        }
        "gf_mult" => {
            let st = env.gf_state.as_ref()?;
            let mut acc = gf::fp_one();
            for a in args {
                let p = parse_poly(a, &st.p)?;
                acc = st.mult(&acc, &p);
            }
            Some(Ok(poly_to_val(&acc, "x")))
        }
        "gf_inv" => {
            let [a] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            match st.inv(&pa) {
                Some(inv) => Some(Ok(poly_to_val(&inv, "x"))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gf_div" => {
            let [a, b] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            let pb = parse_poly(b, &st.p)?;
            match st.inv(&pb) {
                Some(inv) => Some(Ok(poly_to_val(&st.mult(&pa, &inv), "x"))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gf_exp" => {
            let [a, e_v] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            let e = value_to_bigint(e_v)?;
            match st.exp_elem(&pa, &e) {
                Some(r) => Some(Ok(poly_to_val(&r, "x"))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gf_index" => {
            let [a] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let g = st.primitive.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            match st.index(&pa, g) {
                Some(idx) => Some(Ok(bigint_to_value(idx))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gf_minimal_poly" => {
            let [a] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            Some(Ok(poly_to_val(&st.minimal_poly(&pa), "z")))
        }
        "gf_n2p" => match args {
            [n_v] => {
                let st = env.gf_state.as_ref()?;
                let n = value_to_bigint(n_v)?.to_biguint()?;
                let pu = st.p.to_biguint()?;
                Some(Ok(poly_to_val(&gf::n2p_base(n, &pu), "x")))
            }
            [n_v, p_v] => {
                let n = value_to_bigint(n_v)?.to_biguint()?;
                let p = value_to_bigint(p_v)?.to_biguint()?;
                Some(Ok(poly_to_val(&gf::n2p_base(n, &p), "x")))
            }
            _ => None,
        },
        "gf_l2p" => {
            let [Value::List(items)] = args else {
                return None;
            };
            let mut coeffs: Vec<num_bigint::BigInt> = items
                .iter()
                .map(value_to_bigint)
                .collect::<Option<Vec<_>>>()?;
            coeffs.reverse();
            gf::fp_trim(&mut coeffs);
            Some(Ok(poly_to_val(&coeffs, "x")))
        }
        "gf_p2l" => {
            let (a, len_opt) = match args {
                [a] => (a, None),
                [a, len_v] => (a, Some(value_to_bigint(len_v)?.to_usize()?)),
                _ => return None,
            };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            let len = len_opt.unwrap_or(st.exp).max(pa.len());
            let mut out = Vec::with_capacity(len);
            for deg in (0..len).rev() {
                let c = pa
                    .get(deg)
                    .cloned()
                    .unwrap_or_else(|| num_bigint::BigInt::from(0u8));
                out.push(bigint_to_value(c));
            }
            Some(Ok(Value::List(out)))
        }
        "gf_p2n" => {
            let [a] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            let pu = st.p.to_biguint()?;
            Some(Ok(bigint_to_value(num_bigint::BigInt::from(gf::p2n_base(
                &pa, &pu,
            )))))
        }
        "gf_determinant" => {
            let [Value::Matrix(rows)] = args else {
                return None;
            };
            let st = env.gf_state.as_ref()?;
            let mat: Option<Vec<Vec<_>>> = rows
                .iter()
                .map(|r| r.iter().map(|v| parse_poly(v, &st.p)).collect())
                .collect();
            Some(Ok(poly_to_val(&st.determinant(&mat?), "x")))
        }
        "gf_invert_by_lu" => {
            let [Value::Matrix(rows)] = args else {
                return None;
            };
            let st = env.gf_state.as_ref()?;
            let mat: Option<Vec<Vec<_>>> = rows
                .iter()
                .map(|r| r.iter().map(|v| parse_poly(v, &st.p)).collect())
                .collect();
            match st.invert_matrix(&mat?) {
                Some(inv) => Some(Ok(Value::Matrix(
                    inv.into_iter()
                        .map(|r| r.into_iter().map(|p| poly_to_val(&p, "x")).collect())
                        .collect(),
                ))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gf_matmult" => {
            let [Value::Matrix(a_rows), Value::Matrix(b_rows)] = args else {
                return None;
            };
            let st = env.gf_state.as_ref()?;
            let m = a_rows.len();
            let k = a_rows.first()?.len();
            let n = b_rows.first()?.len();
            if b_rows.len() != k {
                return None;
            }
            let a_mat: Option<Vec<Vec<_>>> = a_rows
                .iter()
                .map(|r| r.iter().map(|v| parse_poly(v, &st.p)).collect())
                .collect();
            let b_mat: Option<Vec<Vec<_>>> = b_rows
                .iter()
                .map(|r| r.iter().map(|v| parse_poly(v, &st.p)).collect())
                .collect();
            let (a_mat, b_mat) = (a_mat?, b_mat?);
            let mut out = Vec::with_capacity(m);
            #[allow(clippy::needless_range_loop)]
            for a_row in &a_mat {
                let mut row = Vec::with_capacity(n);
                for j in 0..n {
                    let mut acc = Vec::new();
                    for (t, a_val) in a_row.iter().enumerate() {
                        let prod = st.mult(a_val, &b_mat[t][j]);
                        acc = st.add(&acc, &prod);
                    }
                    row.push(poly_to_val(&acc, "x"));
                }
                out.push(row);
            }
            Some(Ok(Value::Matrix(out)))
        }
        "gf_log" => match args {
            [a, g] => {
                let st = env.gf_state.as_ref()?;
                let pa = parse_poly(a, &st.p)?;
                let pg = parse_poly(g, &st.p)?;
                match st.index(&pa, &pg) {
                    Some(idx) => Some(Ok(bigint_to_value(idx))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            [a] => {
                let st = env.gf_state.as_ref()?;
                let g = st.primitive.as_ref()?;
                let pa = parse_poly(a, &st.p)?;
                match st.index(&pa, g) {
                    Some(idx) => Some(Ok(bigint_to_value(idx))),
                    None => Some(Ok(Value::Bool(false))),
                }
            }
            _ => None,
        },
        "gf_gcd" => {
            let [a, b] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            let pb = parse_poly(b, &st.p)?;
            Some(Ok(poly_to_val(&gf::fp_gcd(&pa, &pb, &st.p), "x")))
        }
        "gf_gcdex" => {
            let [a, b] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            let pb = parse_poly(b, &st.p)?;
            let (u, v, g) = gf::fp_gcdex(&pa, &pb, &st.p);
            Some(Ok(Value::List(vec![
                poly_to_val(&u, "x"),
                poly_to_val(&v, "x"),
                poly_to_val(&g, "x"),
            ])))
        }
        "gf_eval" => match args {
            [f_v] => {
                let st = env.gf_state.as_ref()?;
                let f = parse_poly(f_v, &st.p)?;
                let rem = gf::fp_rem(&f, &st.red, &st.p);
                Some(Ok(poly_to_val(&rem, "x")))
            }
            [f_v, x_v] => {
                let st = env.gf_state.as_ref()?;
                let f = parse_poly(f_v, &st.p)?;
                let x = value_to_bigint(x_v)?;
                Some(Ok(bigint_to_value(gf::fp_eval(&f, &x, &st.p))))
            }
            _ => None,
        },
        "gf_factor" => {
            let (f_v, p) = match args {
                [f_v] => {
                    let st = env.gf_state.as_ref()?;
                    (f_v, st.p.clone())
                }
                [f_v, p_v] => (f_v, value_to_bigint(p_v)?),
                _ => return None,
            };
            let f_expr = f_v.as_expr()?;
            let var = f_expr
                .variables()
                .into_iter()
                .next()
                .unwrap_or_else(|| "x".to_string());
            let f = gf::expr_to_fp_poly(&f_expr, &var, &p)?;
            let Some(ld) = gf::fp_deg(&f) else {
                return Some(Ok(Value::Expr(Expr::int(0))));
            };
            let lc = f[ld].clone();
            let mut factors = gf::fp_factor(&f, &p);
            factors.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)));
            let mut terms: Vec<Expr> = Vec::new();
            if lc != num_bigint::BigInt::from(1u8) {
                terms.push(Expr::constant(crate::rational::BigRational::from_integer(
                    lc,
                )));
            }
            for (fi, e) in factors {
                let fe = gf::fp_poly_to_expr(&fi, &var);
                terms.push(if e == 1 {
                    fe
                } else {
                    Expr::pow(fe, Expr::int(e as i64))
                });
            }
            if terms.is_empty() {
                return Some(Ok(Value::Expr(Expr::int(1))));
            }
            let mut prod = terms.remove(0);
            for t in terms {
                prod = Expr::mul(prod, t);
            }
            Some(Ok(Value::Expr(prod)))
        }
        "gf_make_logs" => {
            let st = env.gf_state.clone()?;
            let g = st.primitive.as_ref()?;
            let pu = st.p.to_biguint()?;
            let ord_u = st.ord.to_usize()?;
            if ord_u > 65_536 {
                return Some(Ok(Value::Bool(false)));
            }
            let mut cur = gf::fp_one();
            for k in 0..ord_u {
                if crate::cancel::is_cancelled() {
                    return Some(Err(EvalError::Cancelled));
                }
                let code = num_bigint::BigInt::from(gf::p2n_base(&cur, &pu));
                env.arrays.insert(
                    (
                        "gf_powers".to_string(),
                        vec![bigint_to_value(num_bigint::BigInt::from(k))],
                    ),
                    poly_to_val(&cur, "x"),
                );
                env.arrays.insert(
                    ("gf_logs".to_string(), vec![bigint_to_value(code)]),
                    bigint_to_value(num_bigint::BigInt::from(k)),
                );
                cur = st.mult(&cur, g);
            }
            Some(Ok(Value::Done))
        }
        "gf_normal" => {
            let st = env.gf_state.as_ref()?;
            match st.find_normal() {
                Some(e) => Some(Ok(poly_to_val(&e, "x"))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gf_normal_p" => {
            let [a] = args else { return None };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            Some(Ok(Value::Bool(st.is_normal(&pa))))
        }
        "gf_normal_basis" => {
            let st = env.gf_state.as_ref()?;
            let elem = if let Some(a) = args.first() {
                parse_poly(a, &st.p)?
            } else {
                st.find_normal()?
            };
            let mat = st.normal_basis_matrix(&elem);
            let rows = mat
                .into_iter()
                .map(|r| r.into_iter().map(|p| poly_to_val(&p, "x")).collect())
                .collect();
            Some(Ok(Value::Matrix(rows)))
        }
        "gf_normal_basis_rep" => {
            let [a, Value::Matrix(rows)] = args else {
                return None;
            };
            let st = env.gf_state.as_ref()?;
            let pa = parse_poly(a, &st.p)?;
            let mi: Option<Vec<Vec<_>>> = rows
                .iter()
                .map(|r| r.iter().map(|v| parse_poly(v, &st.p)).collect())
                .collect();
            let rep = st.normal_basis_rep(&pa, &mi?)?;
            Some(Ok(Value::List(
                rep.into_iter().map(bigint_to_value).collect(),
            )))
        }
        "gf_primitive_poly" => {
            let [p_v, n_v] = args else { return None };
            let p = value_to_bigint(p_v)?;
            let n = value_to_bigint(n_v)?.to_usize()?;
            match gf::GfState::find_primitive_poly(&p, n, env.gf_coeff_limit) {
                Some(f) => Some(Ok(poly_to_val(&f, "x"))),
                None => Some(Ok(Value::Bool(false))),
            }
        }
        "gf_primitive_poly_p" => {
            let [f_v, p_v] = args else { return None };
            let p = value_to_bigint(p_v)?;
            let f = parse_poly(f_v, &p)?;
            Some(Ok(Value::Bool(gf::GfState::is_primitive_poly(&f, &p))))
        }
        _ => None,
    }
}

#[cfg(feature = "numth")]
fn gf_infolist_value(st: &crate::numth::gf::GfState) -> Value {
    let prim_val = match &st.primitive {
        Some(g) => Value::Expr(crate::numth::gf::fp_poly_to_expr(g, "x")),
        None => Value::Symbol("unknown".to_string()),
    };
    Value::List(vec![
        bigint_to_value(st.p.clone()),
        Value::Expr(crate::numth::gf::fp_poly_to_expr(&st.red, "x")),
        prim_val,
        bigint_to_value(num_bigint::BigInt::from(st.card.clone())),
        bigint_to_value(num_bigint::BigInt::from(st.ord.clone())),
    ])
}

/// Rename generated summation index variables to canonical `niceindicespref` order
/// (`i, j, k, l, m, n`), avoiding any variable already free in the sum bounds or body.
fn niceindices_expr(expr: &Expr) -> Expr {
    fn rename_var(e: &Expr, old: &str, new: &str) -> Expr {
        match e {
            Expr::Var(v) if v == old => Expr::var(new),
            Expr::Add(a, b) => Expr::add(rename_var(a, old, new), rename_var(b, old, new)),
            Expr::Sub(a, b) => Expr::sub(rename_var(a, old, new), rename_var(b, old, new)),
            Expr::Mul(a, b) => Expr::mul(rename_var(a, old, new), rename_var(b, old, new)),
            Expr::Div(a, b) => Expr::div(rename_var(a, old, new), rename_var(b, old, new)),
            Expr::Pow(a, b) => Expr::pow(rename_var(a, old, new), rename_var(b, old, new)),
            Expr::Neg(a) => Expr::neg(rename_var(a, old, new)),
            Expr::Sin(a) => Expr::sin(rename_var(a, old, new)),
            Expr::Cos(a) => Expr::cos(rename_var(a, old, new)),
            Expr::Tan(a) => Expr::tan(rename_var(a, old, new)),
            Expr::Exp(a) => Expr::exp(rename_var(a, old, new)),
            Expr::Ln(a) => Expr::ln(rename_var(a, old, new)),
            Expr::Sqrt(a) => Expr::sqrt(rename_var(a, old, new)),
            Expr::Factorial(a) => Expr::factorial(rename_var(a, old, new)),
            Expr::Abs(a) => Expr::abs(rename_var(a, old, new)),
            Expr::Call(n, args) => Expr::Call(
                n.clone(),
                args.iter().map(|a| rename_var(a, old, new)).collect(),
            ),
            Expr::Sum(body, idx, lo, hi) => Expr::Sum(
                Box::new(rename_var(body, old, new)),
                Box::new(rename_var(idx, old, new)),
                Box::new(rename_var(lo, old, new)),
                Box::new(rename_var(hi, old, new)),
            ),
            _ => e.clone(),
        }
    }
    const PREF: [&str; 6] = ["i", "j", "k", "l", "m", "n"];
    match expr {
        Expr::Sum(body, idx, lo, hi) => {
            let nb = niceindices_expr(body);
            let nlo = niceindices_expr(lo);
            let nhi = niceindices_expr(hi);
            if let Expr::Var(old) = idx.as_ref() {
                let mut free: Vec<String> =
                    nb.variables().into_iter().filter(|v| v != old).collect();
                free.extend(nlo.variables());
                free.extend(nhi.variables());
                if let Some(&cand) = PREF.iter().find(|&&c| !free.iter().any(|v| v == c)) {
                    return Expr::Sum(
                        Box::new(rename_var(&nb, old, cand)),
                        Box::new(Expr::var(cand)),
                        Box::new(nlo),
                        Box::new(nhi),
                    );
                }
            }
            Expr::Sum(Box::new(nb), idx.clone(), Box::new(nlo), Box::new(nhi))
        }
        Expr::Add(a, b) => Expr::add(niceindices_expr(a), niceindices_expr(b)),
        Expr::Sub(a, b) => Expr::sub(niceindices_expr(a), niceindices_expr(b)),
        Expr::Mul(a, b) => Expr::mul(niceindices_expr(a), niceindices_expr(b)),
        Expr::Div(a, b) => Expr::div(niceindices_expr(a), niceindices_expr(b)),
        Expr::Pow(a, b) => Expr::pow(niceindices_expr(a), niceindices_expr(b)),
        Expr::Neg(a) => Expr::neg(niceindices_expr(a)),
        Expr::Call(n, args) if (n == "sum" || n == "product") && args.len() == 4 => {
            let nb = niceindices_expr(&args[0]);
            let nlo = niceindices_expr(&args[2]);
            let nhi = niceindices_expr(&args[3]);
            if let Expr::Var(old) = &args[1] {
                let mut free: Vec<String> =
                    nb.variables().into_iter().filter(|v| v != old).collect();
                free.extend(nlo.variables());
                free.extend(nhi.variables());
                if let Some(&cand) = PREF.iter().find(|&&c| !free.iter().any(|v| v == c)) {
                    return Expr::Call(
                        n.clone(),
                        vec![rename_var(&nb, old, cand), Expr::var(cand), nlo, nhi],
                    );
                }
            }
            Expr::Call(n.clone(), vec![nb, args[1].clone(), nlo, nhi])
        }
        Expr::Call(n, args) => Expr::Call(n.clone(), args.iter().map(niceindices_expr).collect()),
        _ => expr.clone(),
    }
}

/// If `expr`'s canonical additive form starts with a negative term (e.g. `-a + b`),
/// return `Some(-expr)` so odd functions like `signum` canonicalize `signum(b-a) = -signum(a-b)`.
fn canonical_odd_negate(expr: &Expr, ctx: &crate::simp::SimpContext<'_>) -> Option<Expr> {
    let terms = crate::simp::flatten_add(expr);
    if terms.len() < 2 {
        return None;
    }
    let first = &terms[0];
    let is_neg = match first {
        Expr::Neg(_) => true,
        Expr::Const(r) => num_traits::Signed::is_negative(r),
        Expr::Mul(a, _) => {
            matches!(a.as_ref(), Expr::Const(r) if num_traits::Signed::is_negative(r))
        }
        _ => false,
    };
    if is_neg {
        Some(crate::simp::simp_with_ctx(&Expr::neg(expr.clone()), ctx))
    } else {
        None
    }
}

/// Format a `Value` in canonical 1D Maxima syntax (matching `~a` / `~:m` in `printf`).
fn format_printf_1d(val: &Value) -> String {
    match val {
        Value::Expr(e) => {
            let mut s = format_grind_powerdisp_false(e);
            if s.starts_with('(') && s.ends_with(')') {
                // Only strip balanced outer parens
                let mut depth = 0i32;
                let mut outer_wraps = true;
                let len = s.len();
                for (i, ch) in s.char_indices() {
                    if ch == '(' {
                        depth += 1;
                    } else if ch == ')' {
                        depth -= 1;
                        if depth == 0 && i + 1 < len {
                            outer_wraps = false;
                            break;
                        }
                    }
                }
                if outer_wraps {
                    s = s[1..len - 1].to_string();
                }
            }
            s
        }
        other => other.to_maxima_string(),
    }
}

fn format_grind_powerdisp_false(e: &Expr) -> String {
    match e {
        Expr::Add(a, b) => match (a.as_ref(), b.as_ref()) {
            (Expr::Const(r), Expr::Var(v)) if !num_traits::Signed::is_negative(r) => {
                format!("{v}+{r}")
            }
            (Expr::Const(r), Expr::Neg(inner)) if !num_traits::Signed::is_negative(r) => {
                format!("{r}-{}", format_grind_powerdisp_false(inner))
            }
            (Expr::Const(r), Expr::Mul(c, rest))
                if !num_traits::Signed::is_negative(r)
                    && matches!(c.as_ref(), Expr::Const(cr) if num_traits::Signed::is_negative(cr)) =>
            {
                if let Expr::Const(cr) = c.as_ref() {
                    let pos = -cr.clone();
                    if num_traits::One::is_one(&pos) {
                        format!("{r}-{}", format_grind_powerdisp_false(rest))
                    } else {
                        format!("{r}-{pos}*{}", format_grind_powerdisp_false(rest))
                    }
                } else {
                    crate::display::grind::to_grind(e)
                }
            }
            _ => crate::display::grind::to_grind(e),
        },
        Expr::Div(a, b) => {
            let num = format_grind_powerdisp_false(a);
            let den = format_grind_powerdisp_false(b);
            let nf = if matches!(a.as_ref(), Expr::Add(_, _) | Expr::Sub(_, _)) {
                format!("({num})")
            } else {
                num
            };
            let df = if matches!(
                b.as_ref(),
                Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Mul(_, _) | Expr::Div(_, _)
            ) {
                format!("({den})")
            } else {
                den
            };
            format!("{nf}/{df}")
        }
        _ => crate::display::grind::to_grind(e),
    }
}

/// Recursively wrap the part selected by `idxs` inside `box(...)` for `dpart`.
fn apply_dpart(val: &Value, idxs: &[i64]) -> Value {
    let Some((&first, rest)) = idxs.split_first() else {
        return Value::Call("box".to_string(), vec![val.clone()]);
    };
    if first <= 0 {
        return Value::Call("box".to_string(), vec![val.clone()]);
    }
    let idx = (first - 1) as usize;
    match val {
        Value::Expr(e) => match e {
            Expr::Add(a, b) => {
                // Maxima `dpart` follows `nformat` display order (fractions/higher terms before atoms).
                let (l, r) = (Value::Expr((**a).clone()), Value::Expr((**b).clone()));
                let swap = matches!(a.as_ref(), Expr::Var(_) | Expr::Const(_))
                    && matches!(
                        b.as_ref(),
                        Expr::Div(_, _) | Expr::Pow(_, _) | Expr::Mul(_, _)
                    );
                let (first_v, second_v) = if swap { (r, l) } else { (l, r) };
                let args = if idx == 0 {
                    vec![apply_dpart(&first_v, rest), second_v]
                } else {
                    vec![first_v, apply_dpart(&second_v, rest)]
                };
                Value::Call("+".to_string(), args)
            }
            Expr::Sub(a, b) => {
                let (l, r) = (Value::Expr((**a).clone()), Value::Expr((**b).clone()));
                let args = if idx == 0 {
                    vec![apply_dpart(&l, rest), r]
                } else {
                    vec![l, apply_dpart(&r, rest)]
                };
                Value::Call("-".to_string(), args)
            }
            Expr::Div(a, b) => {
                let (l, r) = (Value::Expr((**a).clone()), Value::Expr((**b).clone()));
                let args = if idx == 0 {
                    vec![apply_dpart(&l, rest), r]
                } else {
                    vec![l, apply_dpart(&r, rest)]
                };
                Value::Call("/".to_string(), args)
            }
            Expr::Pow(a, b) => {
                let (l, r) = (Value::Expr((**a).clone()), Value::Expr((**b).clone()));
                let args = if idx == 0 {
                    vec![apply_dpart(&l, rest), r]
                } else {
                    vec![l, apply_dpart(&r, rest)]
                };
                Value::Call("^".to_string(), args)
            }
            _ => Value::Call("box".to_string(), vec![val.clone()]),
        },
        Value::Call(op, args) if idx < args.len() => {
            let mut new_args = args.clone();
            new_args[idx] = apply_dpart(&args[idx], rest);
            Value::Call(op.clone(), new_args)
        }
        _ => Value::Call("box".to_string(), vec![val.clone()]),
    }
}

/// Evaluate `minimize_lp`, `maximize_lp`, or `linear_program` using exact rational Simplex.
fn eval_simplex_builtin(env: &Env, name: &str, args: &[Value]) -> Result<Value, EvalError> {
    use num_rational::BigRational;
    use num_traits::Zero;

    if name == "linear_program" {
        if args.len() < 3 {
            return Err(EvalError::Runtime(
                "linear_program expects (A, b, c)".into(),
            ));
        }
        let (Value::Matrix(a_rows), Value::List(b_vals), Value::List(c_vals)) =
            (&args[0], &args[1], &args[2])
        else {
            return Err(EvalError::Runtime(
                "linear_program expects (matrix, list, list)".into(),
            ));
        };
        let to_rat = |v: &Value| -> Option<BigRational> {
            let e = v.as_expr()?;
            crate::simp::as_const_rat(&e)
        };
        let obj: Vec<BigRational> = c_vals.iter().filter_map(to_rat).collect();
        let mut cons = Vec::with_capacity(a_rows.len());
        for (i, r) in a_rows.iter().enumerate() {
            let coeffs: Vec<BigRational> = r.iter().filter_map(to_rat).collect();
            let rhs = b_vals
                .get(i)
                .and_then(to_rat)
                .unwrap_or_else(BigRational::zero);
            cons.push(crate::share::LpConstraint {
                coeffs,
                sense: crate::share::LpSense::Eq,
                rhs,
            });
        }
        return match crate::share::minimize_lp(&obj, &cons, true) {
            crate::share::LpOutcome::Optimal { value, solution } => Ok(Value::List(vec![
                Value::List(
                    solution
                        .into_iter()
                        .map(|r| Value::Expr(Expr::constant(r)))
                        .collect(),
                ),
                Value::Expr(Expr::constant(value)),
            ])),
            crate::share::LpOutcome::Infeasible => Ok(Value::Str("Problem not feasible!".into())),
            crate::share::LpOutcome::Unbounded => Ok(Value::Str("Problem not bounded!".into())),
            crate::share::LpOutcome::LimitExceeded => Err(EvalError::Runtime(
                "simplex iteration limit exceeded".into(),
            )),
        };
    }

    if args.len() < 2 {
        return Err(EvalError::Runtime(format!(
            "{name} expects (objective, constraints [, nonegative_lp])"
        )));
    }
    let Some(obj_raw) = args[0].as_expr() else {
        return Err(EvalError::Runtime(format!(
            "{name} expects a linear objective expression"
        )));
    };
    let obj_expr = env.resolve_expr(&obj_raw);
    let Value::List(con_vals) = &args[1] else {
        return Err(EvalError::Runtime(format!(
            "{name} expects a list of constraints"
        )));
    };
    let nonnegative = args.get(2).is_some_and(|v| {
        matches!(v, Value::Symbol(s) if s == "nonegative_lp" || s == "nonnegative_lp")
            || matches!(v, Value::Bool(true))
    });

    // Collect all decision variables deterministically.
    let mut vars: Vec<String> = obj_expr.variables();
    let mut parsed_cons = Vec::with_capacity(con_vals.len());
    for cv in con_vals {
        let Value::Rel(op, l, r) = cv else {
            return Err(EvalError::Runtime(
                "simplex constraint must be an inequality or equality".into(),
            ));
        };
        let (Some(le), Some(re)) = (l.as_expr(), r.as_expr()) else {
            return Err(EvalError::Runtime("invalid constraint expression".into()));
        };
        let diff = crate::simp::simp(&Expr::sub(env.resolve_expr(&le), env.resolve_expr(&re)));
        for v in diff.variables() {
            if !vars.contains(&v) {
                vars.push(v);
            }
        }
        let sense = match op {
            crate::eval::value::RelOp::Le | crate::eval::value::RelOp::Lt => {
                crate::share::LpSense::Le
            }
            crate::eval::value::RelOp::Ge | crate::eval::value::RelOp::Gt => {
                crate::share::LpSense::Ge
            }
            crate::eval::value::RelOp::Eq | crate::eval::value::RelOp::Equal => {
                crate::share::LpSense::Eq
            }
            _ => {
                return Err(EvalError::Runtime(
                    "unsupported relation in simplex constraint".into(),
                ));
            }
        };
        parsed_cons.push((diff, sense));
    }
    vars.sort();

    let extract_linear = |expr: &Expr| -> Option<(Vec<BigRational>, BigRational)> {
        let expanded = crate::simp::simp(&crate::poly::expand(expr));
        let mut coeffs = Vec::with_capacity(vars.len());
        let mut rem = expanded;
        for v in &vars {
            let parts = crate::share::solve_rec::split_expr_by_var(&rem, v)?;
            if parts.len() > 2 {
                return None;
            }
            let c_expr = parts.get(1).cloned().unwrap_or_else(|| Expr::int(0));
            let c_rat = crate::simp::as_const_rat(&c_expr)?;
            coeffs.push(c_rat);
            rem = parts.first().cloned().unwrap_or_else(|| Expr::int(0));
        }
        let const_rat = crate::simp::as_const_rat(&rem)?;
        Some((coeffs, const_rat))
    };

    let Some((obj_coeffs, obj_const)) = extract_linear(&obj_expr) else {
        return Err(EvalError::Runtime(format!(
            "{name}: objective is not linear"
        )));
    };
    let mut lp_cons = Vec::with_capacity(parsed_cons.len());
    for (diff, sense) in &parsed_cons {
        let Some((coeffs, const_term)) = extract_linear(diff) else {
            return Err(EvalError::Runtime(format!(
                "{name}: constraint is not linear"
            )));
        };
        lp_cons.push(crate::share::LpConstraint {
            coeffs,
            sense: *sense,
            rhs: -const_term,
        });
    }

    let outcome = if name == "maximize_lp" {
        crate::share::maximize_lp(&obj_coeffs, &lp_cons, nonnegative)
    } else {
        crate::share::minimize_lp(&obj_coeffs, &lp_cons, nonnegative)
    };
    match outcome {
        crate::share::LpOutcome::Optimal { value, solution } => {
            let total_val = value + obj_const;
            let assigns: Vec<Value> = vars
                .into_iter()
                .zip(solution)
                .map(|(v, r)| {
                    Value::Rel(
                        crate::eval::value::RelOp::Eq,
                        Box::new(Value::Expr(Expr::var(&v))),
                        Box::new(Value::Expr(Expr::constant(r))),
                    )
                })
                .collect();
            Ok(Value::List(vec![
                Value::Expr(Expr::constant(total_val)),
                Value::List(assigns),
            ]))
        }
        crate::share::LpOutcome::Infeasible => Ok(Value::Str("Problem not feasible!".into())),
        crate::share::LpOutcome::Unbounded => Ok(Value::Str("Problem not bounded!".into())),
        crate::share::LpOutcome::LimitExceeded => Err(EvalError::Runtime(
            "simplex iteration limit exceeded".into(),
        )),
    }
}

/// Evaluate `solve_rec(eq, y[n] [, init...])` and `solve_rec_rat(eq, y[n])`.
fn eval_solve_rec_builtin(env: &Env, name: &str, args: &[Value]) -> Result<Value, EvalError> {
    if args.len() < 2 {
        return Err(EvalError::Runtime(format!(
            "{name} expects (eq, fn[var] [, init...])"
        )));
    }
    let (fn_name, var_name) = match &args[1] {
        Value::SubscriptedFn(f, subs) if subs.len() == 1 => {
            let Some(v) = subs[0].as_symbol_name() else {
                return Err(EvalError::Runtime(
                    "solve_rec index must be a symbol".into(),
                ));
            };
            (f.clone(), v.to_string())
        }
        Value::Call(f, subs) if subs.len() == 1 => {
            let Some(v) = subs[0].as_symbol_name() else {
                return Err(EvalError::Runtime(
                    "solve_rec index must be a symbol".into(),
                ));
            };
            (f.clone(), v.to_string())
        }
        _ => {
            return Err(EvalError::Runtime(
                "solve_rec second arg must be like y[n]".into(),
            ));
        }
    };

    // Flatten recurrence relation `lhs = rhs` into `lhs - rhs` as a Value tree.
    let eq_val = match &args[0] {
        Value::Rel(_, l, r) => Value::Call("-".to_string(), vec![(**l).clone(), (**r).clone()]),
        other => other.clone(),
    };

    // Collect coefficient of `fn_name[var + k]` and remaining RHS.
    let mut shifts: std::collections::BTreeMap<i64, Expr> = std::collections::BTreeMap::new();
    let mut rhs = Expr::int(0);
    collect_rec_terms(
        &eq_val,
        &fn_name,
        &var_name,
        Expr::int(1),
        &mut shifts,
        &mut rhs,
    );
    if shifts.is_empty() {
        return Ok(Value::Bool(false));
    }
    let min_shift = shifts.keys().copied().min().unwrap_or(0);
    let max_shift = shifts.keys().copied().max().unwrap_or(0);
    if max_shift <= min_shift {
        return Ok(Value::Bool(false));
    }
    // Shift index so lowest shift is 0: substitute `n -> n - min_shift`.
    let shift_expr = Expr::sub(Expr::var(&var_name), Expr::int(min_shift));
    let order = (max_shift - min_shift) as usize;
    let mut coeffs = vec![Expr::int(0); order + 1];
    for (s, c) in shifts {
        let idx = (s - min_shift) as usize;
        coeffs[idx] = crate::simp::simp(&crate::maxima_ops::subst_expr(&shift_expr, &var_name, &c));
    }
    let rhs_shifted = crate::simp::simp(&crate::maxima_ops::subst_expr(
        &shift_expr,
        &var_name,
        &Expr::neg(rhs),
    ));

    // Parse optional initial conditions `y[0] = v0, y[1] = v1, ...`.
    let mut inits = Vec::new();
    for init_v in &args[2..] {
        if let Value::Rel(_, l, r) = init_v
            && let Value::SubscriptedFn(f, subs) = l.as_ref()
            && f == &fn_name
            && subs.len() == 1
            && let Some(n0) = subs[0].as_i64()
            && let Some(ve) = r.as_expr()
        {
            inits.push((n0, env.resolve_expr(&ve)));
        }
    }

    let sol = if name == "solve_rec_rat" {
        crate::share::solve_rec_rat(&coeffs, &rhs_shifted, &var_name, 6)
    } else if order == 1
        && (coeffs[0].variables().iter().any(|v| v == &var_name)
            || coeffs[1].variables().iter().any(|v| v == &var_name))
    {
        crate::share::solve_first_order_rec(&coeffs[1], &coeffs[0], &rhs_shifted, &var_name, &inits)
    } else {
        crate::share::solve_const_rec(&coeffs, &rhs_shifted, &var_name, &inits)
    };
    match sol {
        Some(expr) => Ok(Value::Rel(
            crate::eval::value::RelOp::Eq,
            Box::new(Value::SubscriptedFn(
                fn_name,
                vec![Value::Expr(Expr::var(&var_name))],
            )),
            Box::new(Value::Expr(expr)),
        )),
        None => Ok(Value::Bool(false)),
    }
}

fn collect_rec_terms(
    v: &Value,
    fn_name: &str,
    var_name: &str,
    scale: Expr,
    shifts: &mut std::collections::BTreeMap<i64, Expr>,
    rhs: &mut Expr,
) {
    match v {
        Value::SubscriptedFn(f, subs) if f == fn_name && subs.len() == 1 => {
            if let Some(se) = subs[0].as_expr() {
                let offset = crate::simp::simp(&Expr::sub(se, Expr::var(var_name)));
                if let Some(r) = crate::simp::as_const_rat(&offset)
                    && num_traits::One::is_one(r.denom())
                    && let Ok(k) = r.numer().to_string().parse::<i64>()
                {
                    let entry = shifts.entry(k).or_insert_with(|| Expr::int(0));
                    *entry = crate::simp::simp(&Expr::add(entry.clone(), scale));
                    return;
                }
            }
        }
        Value::Call(op, args) if op == "+" => {
            for a in args {
                collect_rec_terms(a, fn_name, var_name, scale.clone(), shifts, rhs);
            }
            return;
        }
        Value::Call(op, args) if op == "-" && args.len() == 1 => {
            collect_rec_terms(&args[0], fn_name, var_name, Expr::neg(scale), shifts, rhs);
            return;
        }
        Value::Call(op, args) if op == "-" && args.len() == 2 => {
            collect_rec_terms(&args[0], fn_name, var_name, scale.clone(), shifts, rhs);
            collect_rec_terms(&args[1], fn_name, var_name, Expr::neg(scale), shifts, rhs);
            return;
        }
        Value::Call(op, args) if op == "*" && args.len() == 2 => {
            if let Some(le) = args[0].as_expr() {
                collect_rec_terms(
                    &args[1],
                    fn_name,
                    var_name,
                    Expr::mul(scale, le),
                    shifts,
                    rhs,
                );
                return;
            }
            if let Some(re) = args[1].as_expr() {
                collect_rec_terms(
                    &args[0],
                    fn_name,
                    var_name,
                    Expr::mul(scale, re),
                    shifts,
                    rhs,
                );
                return;
            }
        }
        _ => {}
    }
    if let Some(e) = v.as_expr() {
        *rhs = crate::simp::simp(&Expr::add(rhs.clone(), Expr::mul(scale, e)));
    }
}

/// Evaluate `quad_qagp(f, var, a, b, points [, epsrel=..., epsabs=..., limit=...])`.
fn eval_quad_qagp_builtin(env: &Env, args: &[Value]) -> Result<Value, EvalError> {
    if args.len() < 5 {
        return Err(EvalError::Runtime(
            "quad_qagp expects (expr, var, a, b, points)".into(),
        ));
    }
    let Some(expr_raw) = args[0].as_expr() else {
        return Err(EvalError::Runtime("quad_qagp expr must be symbolic".into()));
    };
    let expr = env.resolve_expr(&expr_raw);
    let Some(var) = args[1].as_symbol_name() else {
        return Err(EvalError::Runtime("quad_qagp var must be a symbol".into()));
    };
    let a = args[2]
        .as_f64()
        .ok_or_else(|| EvalError::Runtime("quad_qagp a must be numeric".into()))?;
    let b = args[3]
        .as_f64()
        .ok_or_else(|| EvalError::Runtime("quad_qagp b must be numeric".into()))?;
    let Value::List(pt_vals) = &args[4] else {
        return Err(EvalError::Runtime("quad_qagp points must be a list".into()));
    };
    let points: Vec<f64> = pt_vals.iter().filter_map(Value::as_f64).collect();
    let var_owned = var.to_string();
    let (res, err, neval, code) = crate::share::quadpack::quad_qagp_f64(
        |x| {
            let mut m = std::collections::HashMap::new();
            m.insert(var_owned.clone(), x);
            expr.eval(&m).filter(|v| v.is_finite())
        },
        a,
        b,
        &points,
        1e-8,
        0.0,
        200,
    );
    Ok(Value::List(vec![
        Value::Expr(Expr::constant(crate::rational::Rat::from_f64(res))),
        Value::Expr(Expr::constant(crate::rational::Rat::from_f64(err))),
        Value::int(neval as i64),
        Value::int(i64::from(code)),
    ]))
}

/// Evaluate `rk(odes, vars, init, [t, t0, t1, dt])` using classical RK4.
fn eval_rk_builtin(env: &Env, args: &[Value]) -> Result<Value, EvalError> {
    if args.len() < 4 {
        return Err(EvalError::Runtime(
            "rk expects (odes, vars, init, [t, t0, t1, dt])".into(),
        ));
    }
    let odes: Vec<Expr> = match &args[0] {
        Value::List(items) => items
            .iter()
            .filter_map(Value::as_expr)
            .map(|e| env.resolve_expr(&e))
            .collect(),
        other => other
            .as_expr()
            .map(|e| vec![env.resolve_expr(&e)])
            .unwrap_or_default(),
    };
    let vars: Vec<String> = match &args[1] {
        Value::List(items) => items
            .iter()
            .filter_map(|v| v.as_symbol_name().map(str::to_string))
            .collect(),
        other => other
            .as_symbol_name()
            .map(|s| vec![s.to_string()])
            .unwrap_or_default(),
    };
    let y0: Vec<f64> = match &args[2] {
        Value::List(items) => items.iter().filter_map(Value::as_f64).collect(),
        other => other.as_f64().into_iter().collect(),
    };
    let Value::List(dom) = &args[3] else {
        return Err(EvalError::Runtime(
            "rk domain must be [t, t0, t1, dt]".into(),
        ));
    };
    if dom.len() < 4 {
        return Err(EvalError::Runtime(
            "rk domain must have 4 elements [t, t0, t1, dt]".into(),
        ));
    }
    let t_var = dom[0].as_symbol_name().unwrap_or("t").to_string();
    let (Some(t0), Some(t1), Some(dt)) = (dom[1].as_f64(), dom[2].as_f64(), dom[3].as_f64()) else {
        return Err(EvalError::Runtime(
            "rk domain bounds must be numeric".into(),
        ));
    };
    let rows = crate::share::odepack::rk4_fixed(
        |t, y| {
            let mut m = std::collections::HashMap::new();
            m.insert(t_var.clone(), t);
            for (name, &val) in vars.iter().zip(y.iter()) {
                m.insert(name.clone(), val);
            }
            odes.iter()
                .map(|ode| ode.eval(&m).unwrap_or(f64::NAN))
                .collect()
        },
        &y0,
        t0,
        t1,
        dt,
        50_000,
    )
    .map_err(|e| EvalError::Runtime(format!("rk failed: {e:?}")))?;
    Ok(Value::List(
        rows.into_iter()
            .map(|r| {
                Value::List(
                    r.into_iter()
                        .map(|x| Value::Expr(Expr::constant(crate::rational::Rat::from_f64(x))))
                        .collect(),
                )
            })
            .collect(),
    ))
}

/// Evaluate `fft`, `inverse_fft`, `real_fft`, `inverse_real_fft` (Maxima convention).
fn eval_fft_builtin(_env: &Env, name: &str, args: &[Value]) -> Result<Value, EvalError> {
    if args.is_empty() {
        return Err(EvalError::Runtime(format!(
            "{name} expects a list argument"
        )));
    }
    let Value::List(items) = &args[0] else {
        return Err(EvalError::Runtime(format!("{name} expects a list")));
    };
    let to_complex = |v: &Value| -> (f64, f64) {
        if let Some(x) = v.as_f64() {
            return (x, 0.0);
        }
        if let Some(e) = v.as_expr() {
            #[cfg(feature = "complex")]
            {
                let (re, im) = crate::complex::rectform(&e);
                let rf = re.eval(&std::collections::HashMap::new()).unwrap_or(0.0);
                let imf = im.eval(&std::collections::HashMap::new()).unwrap_or(0.0);
                return (rf, imf);
            }
        }
        (0.0, 0.0)
    };
    let from_complex = |(re, im): (f64, f64)| -> Value {
        let re_r = crate::rational::Rat::from_f64(if re.abs() < 1e-14 { 0.0 } else { re });
        let im_r = crate::rational::Rat::from_f64(if im.abs() < 1e-14 { 0.0 } else { im });
        #[cfg(feature = "complex")]
        if im.abs() >= 1e-14 {
            return Value::Expr(crate::simp::simp(&Expr::add(
                Expr::constant(re_r),
                Expr::mul(Expr::constant(im_r), Expr::I),
            )));
        }
        Value::Expr(Expr::constant(re_r))
    };
    match name {
        "fft" => {
            let input: Vec<(f64, f64)> = items.iter().map(to_complex).collect();
            let out = crate::share::fft::fft(&input);
            Ok(Value::List(out.into_iter().map(from_complex).collect()))
        }
        "inverse_fft" => {
            let input: Vec<(f64, f64)> = items.iter().map(to_complex).collect();
            let out = crate::share::fft::inverse_fft(&input);
            Ok(Value::List(out.into_iter().map(from_complex).collect()))
        }
        "real_fft" => {
            let input: Vec<f64> = items.iter().filter_map(Value::as_f64).collect();
            let out = crate::share::fft::real_fft(&input);
            Ok(Value::List(out.into_iter().map(from_complex).collect()))
        }
        "inverse_real_fft" => {
            let bins: Vec<(f64, f64)> = items.iter().map(to_complex).collect();
            let n = args
                .get(1)
                .and_then(Value::as_i64)
                .map(|k| k as usize)
                .unwrap_or_else(|| bins.len().saturating_sub(1) * 2);
            let out = crate::share::fft::inverse_real_fft(&bins, n);
            Ok(Value::List(
                out.into_iter()
                    .map(|x| Value::Expr(Expr::constant(crate::rational::Rat::from_f64(x))))
                    .collect(),
            ))
        }
        _ => Err(EvalError::Unsupported(name.to_string())),
    }
}

/// Evaluate `distrib` and `descriptive` / `stats` builtins.
fn eval_stats_builtin(_env: &Env, name: &str, args: &[Value]) -> Result<Value, EvalError> {
    use crate::share::stats;
    let f = |x: f64| Value::Expr(Expr::constant(crate::rational::Rat::from_f64(x)));
    let list_f64 = |v: &Value| -> Option<Vec<f64>> {
        let Value::List(items) = v else { return None };
        items.iter().map(Value::as_f64).collect()
    };
    let compute = || -> Option<f64> {
        let v = match (name, args) {
            ("pdf_normal", [x, mu, s]) => stats::pdf_normal(x.as_f64()?, mu.as_f64()?, s.as_f64()?),
            ("cdf_normal", [x, mu, s]) => stats::cdf_normal(x.as_f64()?, mu.as_f64()?, s.as_f64()?),
            ("quantile_normal", [p, mu, s]) => {
                stats::quantile_normal(p.as_f64()?, mu.as_f64()?, s.as_f64()?)?
            }
            ("pdf_chi2", [x, df]) => stats::pdf_chi2(x.as_f64()?, df.as_f64()?),
            ("cdf_chi2", [x, df]) => stats::cdf_chi2(x.as_f64()?, df.as_f64()?),
            ("quantile_chi2", [p, df]) => stats::quantile_chi2(p.as_f64()?, df.as_f64()?)?,
            ("pdf_student_t", [x, df]) => stats::pdf_student_t(x.as_f64()?, df.as_f64()?),
            ("cdf_student_t", [x, df]) => stats::cdf_student_t(x.as_f64()?, df.as_f64()?),
            ("quantile_student_t", [p, df]) => {
                stats::quantile_student_t(p.as_f64()?, df.as_f64()?)?
            }
            ("pdf_f", [x, m, n]) => stats::pdf_f(x.as_f64()?, m.as_f64()?, n.as_f64()?),
            ("cdf_f", [x, m, n]) => stats::cdf_f(x.as_f64()?, m.as_f64()?, n.as_f64()?),
            ("pdf_exp", [x, lam]) => stats::pdf_exp(x.as_f64()?, lam.as_f64()?),
            ("cdf_exp", [x, lam]) => stats::cdf_exp(x.as_f64()?, lam.as_f64()?),
            ("pdf_gamma", [x, a, b]) => stats::pdf_gamma(x.as_f64()?, a.as_f64()?, b.as_f64()?),
            ("cdf_gamma", [x, a, b]) => stats::cdf_gamma(x.as_f64()?, a.as_f64()?, b.as_f64()?),
            ("pdf_beta", [x, a, b]) => stats::pdf_beta(x.as_f64()?, a.as_f64()?, b.as_f64()?),
            ("cdf_beta", [x, a, b]) => stats::cdf_beta(x.as_f64()?, a.as_f64()?, b.as_f64()?),
            ("pdf_poisson", [k, lam]) => {
                stats::pdf_poisson(k.as_i64()?.max(0) as u64, lam.as_f64()?)
            }
            ("cdf_poisson", [k, lam]) => {
                stats::cdf_poisson(k.as_i64()?.max(0) as u64, lam.as_f64()?)
            }
            ("pdf_binomial", [k, n, p]) => stats::pdf_binomial(
                k.as_i64()?.max(0) as u64,
                n.as_i64()?.max(0) as u64,
                p.as_f64()?,
            ),
            ("cdf_binomial", [k, n, p]) => stats::cdf_binomial(
                k.as_i64()?.max(0) as u64,
                n.as_i64()?.max(0) as u64,
                p.as_f64()?,
            ),
            ("mean", [xs]) => stats::mean(&list_f64(xs)?)?,
            ("var", [xs]) => stats::var_pop(&list_f64(xs)?)?,
            ("var1", [xs]) => stats::var_sample(&list_f64(xs)?)?,
            ("std", [xs]) => stats::std_pop(&list_f64(xs)?)?,
            ("std1", [xs]) => stats::std_sample(&list_f64(xs)?)?,
            ("median", [xs]) => stats::median(&list_f64(xs)?)?,
            ("quantile", [xs, p]) => stats::quantile(&list_f64(xs)?, p.as_f64()?)?,
            ("skewness", [xs]) => stats::skewness(&list_f64(xs)?)?,
            ("kurtosis", [xs]) => stats::kurtosis(&list_f64(xs)?)?,
            ("cov", [xs, ys]) => stats::cov_pop(&list_f64(xs)?, &list_f64(ys)?)?,
            ("cov1", [xs, ys]) => stats::cov_sample(&list_f64(xs)?, &list_f64(ys)?)?,
            ("cor", [xs, ys]) => stats::cor(&list_f64(xs)?, &list_f64(ys)?)?,
            _ => return None,
        };
        Some(v)
    };
    let res =
        compute().ok_or_else(|| EvalError::Runtime(format!("invalid arguments to {name}")))?;
    Ok(f(res))
}

/// Convert an evaluated [`Value`] to Maxima `mactex.lisp` TeX (without `$$` delimiters).
fn value_to_mactex(env: &Env, val: &Value) -> String {
    let overrides = env.texput_text_map();
    match val {
        Value::Bool(true) => "\\mathbf{true}".to_string(),
        Value::Bool(false) => "\\mathbf{false}".to_string(),
        Value::Done => "\\mathbf{done}".to_string(),
        Value::Str(s) => format!("\\text{{{s}}}"),
        Value::Symbol(name) => crate::latex::format_mactex_symbol(name, &overrides),
        Value::Expr(e) => crate::latex::to_mactex_with_overrides(e, &overrides),
        Value::SubscriptedFn(name, subs) => {
            let base = crate::latex::format_mactex_symbol(name, &overrides);
            let sub_str: Vec<String> = subs.iter().map(|s| value_to_mactex(env, s)).collect();
            format!("{base}_{{{}}}", sub_str.join(","))
        }
        Value::List(items) => {
            let inner: Vec<String> = items.iter().map(|it| value_to_mactex(env, it)).collect();
            format!("\\left[{}\\right]", inner.join(","))
        }
        Value::Set(items) => {
            let inner: Vec<String> = items.iter().map(|it| value_to_mactex(env, it)).collect();
            format!("\\left\\{{{}\\right\\}}", inner.join(","))
        }
        Value::Matrix(rows) => {
            let rs: Vec<String> = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|c| value_to_mactex(env, c))
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect();
            format!("\\begin{{pmatrix}}{}\\end{{pmatrix}}", rs.join(" \\\\ "))
        }
        Value::Rel(op, l, r) => {
            let op_tex = match op {
                crate::eval::value::RelOp::Eq | crate::eval::value::RelOp::Equal => "=",
                crate::eval::value::RelOp::Ne | crate::eval::value::RelOp::NotEq => "\\neq",
                crate::eval::value::RelOp::Lt => "<",
                crate::eval::value::RelOp::Le => "\\leq",
                crate::eval::value::RelOp::Gt => ">",
                crate::eval::value::RelOp::Ge => "\\geq",
            };
            format!(
                "{} {op_tex} {}",
                value_to_mactex(env, l),
                value_to_mactex(env, r)
            )
        }
        Value::Call(name, args) => {
            if let Some(rule) = env.texput_rules.get(name) {
                if rule.fixity.as_deref() == Some("infix") && args.len() == 2 {
                    return format!(
                        "{} {} {}",
                        value_to_mactex(env, &args[0]),
                        rule.text,
                        value_to_mactex(env, &args[1])
                    );
                }
                let inner: Vec<String> = args.iter().map(|a| value_to_mactex(env, a)).collect();
                return format!("{}\\left({}\\right)", rule.text, inner.join(", "));
            }
            match (name.as_str(), args.as_slice()) {
                ("^", [base, exp]) => {
                    let b = value_to_mactex(env, base);
                    let e = value_to_mactex(env, exp);
                    let e_fmt = if e.chars().count() == 1 {
                        e
                    } else {
                        format!("{{{e}}}")
                    };
                    format!("{b}^{e_fmt}")
                }
                ("/", [num, den]) => format!(
                    "\\frac{{{}}}{{{}}}",
                    value_to_mactex(env, num),
                    value_to_mactex(env, den)
                ),
                ("+", parts) => parts
                    .iter()
                    .map(|p| value_to_mactex(env, p))
                    .collect::<Vec<_>>()
                    .join("+"),
                ("*", parts) => parts
                    .iter()
                    .map(|p| value_to_mactex(env, p))
                    .collect::<Vec<_>>()
                    .join("\\,"),
                ("-", [a]) => format!("-{}", value_to_mactex(env, a)),
                ("-", [a, b]) => format!("{}-{}", value_to_mactex(env, a), value_to_mactex(env, b)),
                ("conjugate", [x]) => format!("\\overline{{{}}}", value_to_mactex(env, x)),
                _ => {
                    let inner: Vec<String> = args.iter().map(|a| value_to_mactex(env, a)).collect();
                    format!(
                        "\\mathrm{{{}}}\\left({}\\right)",
                        name.replace('_', "\\_"),
                        inner.join(", ")
                    )
                }
            }
        }
        Value::Quoted(stmt) => {
            let qv = super::control::eval_quoted(env, stmt);
            if matches!(qv, Value::Quoted(_)) {
                stmt.to_maxima_string()
            } else {
                value_to_mactex(env, &qv)
            }
        }
        other => other.to_maxima_string(),
    }
}
