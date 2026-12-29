//! Non-commutative dot product (`.`) and non-commutative exponentiation (`^^`).
//!
//! Upstream reference: `References/maxima-5.50.0/src/mdot.lisp`.

use crate::eval::EvalError;
use crate::eval::control::eval_binary;
use crate::eval::env::{BinOp, Env};
use crate::eval::value::Value;
use crate::expr::Expr;
use crate::rational::Rat;
use num_traits::ToPrimitive;

/// Snapshot of dot-simplification flags from `eval::Env`.
#[derive(Debug, Clone)]
pub struct DotFlags {
    pub dotassoc: bool,
    pub dotdistrib: bool,
    pub dotexptsimp: bool,
    pub dotscrules: bool,
    pub dotconstrules: bool,
    pub dot1simp: bool,
    pub dotident: Expr,
    pub commutative: bool,
    pub antisymmetric: bool,
}

impl DotFlags {
    pub fn from_env(env: &Env) -> Self {
        let get_bool = |name: &str, default: bool| -> bool {
            match env.get_var(name) {
                Some(Value::Bool(b)) => b,
                _ => default,
            }
        };
        let dotident = match env.get_var("dotident") {
            Some(Value::Expr(e)) => e,
            Some(Value::Symbol(s)) => Expr::var(&s),
            _ => env.dotident.clone(),
        };
        #[cfg(feature = "assume")]
        let (commutative, antisymmetric) = (
            env.assumptions
                .has_property(&Expr::var("."), crate::assume::PropertyKind::Symmetric)
                == crate::assume::PredicateResult::True,
            env.assumptions
                .has_property(&Expr::var("."), crate::assume::PropertyKind::Antisymmetric)
                == crate::assume::PredicateResult::True,
        );
        #[cfg(not(feature = "assume"))]
        let (commutative, antisymmetric) = (false, false);

        Self {
            dotassoc: get_bool("dotassoc", env.dotassoc),
            dotdistrib: get_bool("dotdistrib", env.dotdistrib),
            dotexptsimp: get_bool("dotexptsimp", env.dotexptsimp),
            dotscrules: get_bool("dotscrules", env.dotscrules),
            dotconstrules: get_bool("dotconstrules", env.dotconstrules),
            dot1simp: get_bool("dot1simp", env.dot1simp),
            dotident,
            commutative,
            antisymmetric,
        }
    }
}

fn is_numeric_value(v: &Value) -> bool {
    match v {
        Value::Expr(Expr::Const(_)) => true,
        #[cfg(feature = "bfloat")]
        Value::Expr(Expr::Bfloat(_)) => true,
        _ => false,
    }
}

fn is_declared_scalar(env: &Env, v: &Value) -> bool {
    if is_numeric_value(v) {
        return true;
    }
    #[cfg(feature = "assume")]
    if let Some(name) = v.as_symbol_name() {
        return env
            .assumptions
            .has_property(&Expr::var(name), crate::assume::PropertyKind::Scalar)
            == crate::assume::PredicateResult::True;
    }
    let _ = env;
    false
}

fn is_one_val(v: &Value) -> bool {
    matches!(v, Value::Expr(e) if e.is_one())
}

fn is_zero_val(v: &Value) -> bool {
    matches!(v, Value::Expr(e) if e.is_zero())
}

fn is_dotident_val(v: &Value, flags: &DotFlags) -> bool {
    match v {
        Value::Expr(e) => *e == flags.dotident,
        Value::Symbol(s) => matches!(&flags.dotident, Expr::Var(d) if d == s),
        _ => false,
    }
}

fn dotident_val(flags: &DotFlags) -> Value {
    Value::Expr(flags.dotident.clone())
}

/// Extract `(scalar_opt, nonscalar_part)` from `k * x` when `dotconstrules` or `dotscrules` applies.
fn peel_scalar(env: &Env, v: &Value, flags: &DotFlags) -> (Option<Value>, Value) {
    let Expr::Mul(a, b) = (match v {
        Value::Expr(e) => e,
        _ => return (None, v.clone()),
    }) else {
        return (None, v.clone());
    };
    let va = Value::Expr(a.as_ref().clone());
    let vb = Value::Expr(b.as_ref().clone());
    let a_pull = (flags.dotconstrules && is_numeric_value(&va))
        || (flags.dotscrules && is_declared_scalar(env, &va));
    let b_pull = (flags.dotconstrules && is_numeric_value(&vb))
        || (flags.dotscrules && is_declared_scalar(env, &vb));
    if a_pull {
        let (sc_more, rest) = peel_scalar(env, &vb, flags);
        let sc = match sc_more {
            Some(s) => eval_binary(env, BinOp::Mul, va, s).unwrap_or(Value::Expr(Expr::int(1))),
            None => va,
        };
        return (Some(sc), rest);
    }
    if b_pull {
        let (sc_more, rest) = peel_scalar(env, &va, flags);
        let sc = match sc_more {
            Some(s) => eval_binary(env, BinOp::Mul, vb, s).unwrap_or(Value::Expr(Expr::int(1))),
            None => vb,
        };
        return (Some(sc), rest);
    }
    (None, v.clone())
}

/// Split a value into `(base, exponent_expr)` for `dotexptsimp`.
fn as_nc_power(v: &Value) -> (Value, Expr) {
    if let Value::Call(name, args) = v
        && name == "^^"
        && args.len() == 2
        && let Some(e) = args[1].as_expr()
    {
        return (args[0].clone(), e);
    }
    (v.clone(), Expr::int(1))
}

fn make_nc_pow(base: Value, exp: Expr, flags: &DotFlags) -> Value {
    let es = crate::simp::simp(&exp);
    if es.is_zero() {
        return dotident_val(flags);
    }
    if es.is_one() {
        return base;
    }
    Value::Call("^^".to_string(), vec![base, Value::Expr(es)])
}

/// Flatten nested `.` calls when `dotassoc` is enabled.
fn flatten_dot(v: &Value, assoc: bool, out: &mut Vec<Value>) {
    if assoc
        && let Value::Call(name, args) = v
        && name == "."
    {
        for a in args {
            flatten_dot(a, assoc, out);
        }
        return;
    }
    out.push(v.clone());
}

/// Combine an exact flat list of dot factors applying `dot1simp`, `dotexptsimp`,
/// `commutative`/`antisymmetric` sorting, and building the canonical `.` value.
fn fold_dot_factors(
    env: &Env,
    mut factors: Vec<Value>,
    flags: &DotFlags,
) -> Result<Value, EvalError> {
    if crate::cancel::is_cancelled() {
        return Err(EvalError::Cancelled);
    }
    // Check for zero absorption & strip 1 / dotident.
    if flags.dot1simp {
        if factors.iter().any(is_zero_val) {
            return Ok(Value::Expr(Expr::int(0)));
        }
        factors.retain(|f| !is_one_val(f) && !is_dotident_val(f, flags));
    }
    if factors.is_empty() {
        return Ok(dotident_val(flags));
    }

    // Commutative or antisymmetric sorting.
    let mut sign = 1i32;
    if flags.commutative || flags.antisymmetric {
        let n = factors.len();
        for i in 0..n {
            for j in 0..(n - 1 - i) {
                if factors[j].to_maxima_string() > factors[j + 1].to_maxima_string() {
                    factors.swap(j, j + 1);
                    if flags.antisymmetric {
                        sign = -sign;
                    }
                }
            }
        }
        if flags.antisymmetric {
            for w in factors.windows(2) {
                if w[0] == w[1] {
                    return Ok(Value::Expr(Expr::int(0)));
                }
            }
        }
    }

    // Combine adjacent equal bases when `dotexptsimp` is true.
    if flags.dotexptsimp {
        let mut combined: Vec<Value> = Vec::with_capacity(factors.len());
        for f in factors {
            if let Some(prev) = combined.last().cloned() {
                let (b1, e1) = as_nc_power(&prev);
                let (b2, e2) = as_nc_power(&f);
                if b1 == b2 {
                    combined.pop();
                    let new_e = crate::simp::simp(&Expr::add(e1, e2));
                    let merged = make_nc_pow(b1, new_e, flags);
                    if !(flags.dot1simp && is_dotident_val(&merged, flags)) {
                        combined.push(merged);
                    }
                    continue;
                }
            }
            combined.push(f);
        }
        factors = combined;

        // Also detect repeating even pattern: a . b . a . b -> (a . b)^^2
        if factors.len() >= 4 && factors.len().is_multiple_of(2) {
            let half = factors.len() / 2;
            if factors[..half] == factors[half..] {
                let inner = fold_dot_factors(env, factors[..half].to_vec(), flags)?;
                let res = make_nc_pow(inner, Expr::int(2), flags);
                return if sign < 0 {
                    eval_binary(env, BinOp::Mul, Value::Expr(Expr::int(-1)), res)
                } else {
                    Ok(res)
                };
            }
        }
    }

    let core = match factors.len() {
        0 => dotident_val(flags),
        1 => factors.pop().unwrap_or_else(|| dotident_val(flags)),
        _ => Value::Call(".".to_string(), factors),
    };
    if sign < 0 {
        eval_binary(env, BinOp::Mul, Value::Expr(Expr::int(-1)), core)
    } else {
        Ok(core)
    }
}

/// Evaluate `l . r` according to Maxima `mdot.lisp` semantics.
pub fn eval_dot(env: &Env, l: Value, r: Value) -> Result<Value, EvalError> {
    let flags = DotFlags::from_env(env);

    // String / array safety (SF Bug #3935): never error or treat as scalars.
    if matches!(&l, Value::Str(_)) || matches!(&r, Value::Str(_)) {
        return Ok(Value::Call(".".to_string(), vec![l, r]));
    }

    // Exact matrix multiplication when both operands are Value::Matrix.
    if let (Value::Matrix(a), Value::Matrix(b)) = (&l, &r) {
        let a_rows = a.len();
        let a_cols = a.first().map_or(0, Vec::len);
        let b_rows = b.len();
        let b_cols = b.first().map_or(0, Vec::len);
        if a_cols == b_rows {
            let mut out = Vec::with_capacity(a_rows);
            for a_row in a.iter().take(a_rows) {
                let mut row = Vec::with_capacity(b_cols);
                for j in 0..b_cols {
                    let mut acc = Value::Expr(Expr::int(0));
                    for (k, b_row) in b.iter().enumerate().take(a_cols) {
                        let prod = eval_dot(env, a_row[k].clone(), b_row[j].clone())?;
                        acc = eval_binary(env, BinOp::Add, acc, prod)?;
                    }
                    row.push(acc);
                }
                out.push(row);
            }
            return Ok(Value::Matrix(out));
        }
        return Err(EvalError::Runtime(format!(
            "matrix multiplication dimension mismatch: {a_rows}x{a_cols} . {b_rows}x{b_cols}"
        )));
    }

    // Constant . constant or constant . expr -> commutative multiplication (when dotconstrules is true).
    if flags.dotconstrules && (is_numeric_value(&l) || is_numeric_value(&r)) {
        return eval_binary(env, BinOp::Mul, l, r);
    }

    // dot1simp: 0 . x = 0, x . 0 = 0, 1 . x = x, x . 1 = x, dotident . x = x
    if flags.dot1simp {
        if is_zero_val(&l) || is_zero_val(&r) {
            return Ok(Value::Expr(Expr::int(0)));
        }
        if is_one_val(&l) || is_dotident_val(&l, &flags) {
            return Ok(r);
        }
        if is_one_val(&r) || is_dotident_val(&r, &flags) {
            return Ok(l);
        }
    }

    // dotscrules: pull declared scalar factors out of `.`.
    if flags.dotscrules {
        if is_declared_scalar(env, &l) {
            return eval_binary(env, BinOp::Mul, l, r);
        }
        if is_declared_scalar(env, &r) {
            return eval_binary(env, BinOp::Mul, r, l);
        }
    }

    // Pull scalar coefficients from products like `(5*a) . b -> 5 * (a . b)`.
    let (sc_l, nl) = peel_scalar(env, &l, &flags);
    let (sc_r, nr) = peel_scalar(env, &r, &flags);
    if sc_l.is_some() || sc_r.is_some() {
        let coeff = match (sc_l, sc_r) {
            (Some(a), Some(b)) => eval_binary(env, BinOp::Mul, a, b)?,
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => unreachable!(),
        };
        let inner = eval_dot(env, nl, nr)?;
        return eval_binary(env, BinOp::Mul, coeff, inner);
    }

    // dotdistrib: distribute `.` over `+` / `-`.
    if flags.dotdistrib {
        if let Some(Expr::Add(a, b)) = l.as_expr() {
            let p1 = eval_dot(env, Value::Expr(*a), r.clone())?;
            let p2 = eval_dot(env, Value::Expr(*b), r)?;
            return eval_binary(env, BinOp::Add, p1, p2);
        }
        if let Some(Expr::Sub(a, b)) = l.as_expr() {
            let p1 = eval_dot(env, Value::Expr(*a), r.clone())?;
            let p2 = eval_dot(env, Value::Expr(*b), r)?;
            return eval_binary(env, BinOp::Sub, p1, p2);
        }
        if let Some(Expr::Add(a, b)) = r.as_expr() {
            let p1 = eval_dot(env, l.clone(), Value::Expr(*a))?;
            let p2 = eval_dot(env, l, Value::Expr(*b))?;
            return eval_binary(env, BinOp::Add, p1, p2);
        }
        if let Some(Expr::Sub(a, b)) = r.as_expr() {
            let p1 = eval_dot(env, l.clone(), Value::Expr(*a))?;
            let p2 = eval_dot(env, l, Value::Expr(*b))?;
            return eval_binary(env, BinOp::Sub, p1, p2);
        }
    }

    let mut factors = Vec::new();
    flatten_dot(&l, flags.dotassoc, &mut factors);
    flatten_dot(&r, flags.dotassoc, &mut factors);
    fold_dot_factors(env, factors, &flags)
}

/// Evaluate `base ^^ exp` according to Maxima `mdot.lisp` semantics.
pub fn eval_ncpow(env: &Env, base: Value, exp: Value) -> Result<Value, EvalError> {
    let flags = DotFlags::from_env(env);

    // String safety (SF Bug #3935)
    if matches!(&base, Value::Str(_)) {
        return Ok(Value::Call("^^".to_string(), vec![base, exp]));
    }

    let Some(exp_e) = exp.as_expr() else {
        return Ok(Value::Call("^^".to_string(), vec![base, exp]));
    };
    let es = crate::simp::simp(&exp_e);
    if es.is_zero() {
        return Ok(dotident_val(&flags));
    }
    if es.is_one() {
        return Ok(base);
    }

    // Matrix integer powers.
    if let Value::Matrix(ref rows) = base
        && let Some(r) = crate::simp::as_const_rat(&es)
        && Rat::is_integer(&r)
        && let Some(k) = r.to_integer().to_i64()
        && rows.len() == rows.first().map_or(0, Vec::len)
    {
        let n = rows.len();
        if k == 0 {
            let mut id = vec![vec![Value::Expr(Expr::int(0)); n]; n];
            for (i, row) in id.iter_mut().enumerate() {
                row[i] = Value::Expr(Expr::int(1));
            }
            return Ok(Value::Matrix(id));
        }
        if k > 0 {
            let mut acc = base.clone();
            for _ in 1..k {
                acc = eval_dot(env, acc, base.clone())?;
            }
            return Ok(acc);
        }
    }

    Ok(make_nc_pow(base, es, &flags))
}

/// Non-commutative expansion of `(a + b)^^n` (preserving factor order!) and `.` over `+`/`-`.
pub fn expand_nc(env: &Env, v: &Value) -> Result<Value, EvalError> {
    let flags = DotFlags::from_env(env);
    match v {
        Value::Call(name, args) if name == "." && args.len() >= 2 => {
            let expanded_args: Vec<Value> = args
                .iter()
                .map(|a| expand_nc(env, a))
                .collect::<Result<_, _>>()?;
            let mut acc = expanded_args[0].clone();
            for next in &expanded_args[1..] {
                acc = distribute_dot(env, acc, next.clone(), &flags)?;
            }
            Ok(acc)
        }
        Value::Call(name, args) if name == "^^" && args.len() == 2 => {
            let base = expand_nc(env, &args[0])?;
            let Some(exp_e) = args[1].as_expr() else {
                return Ok(v.clone());
            };
            let es = crate::simp::simp(&exp_e);
            if let Some(r) = crate::simp::as_const_rat(&es)
                && Rat::is_integer(&r)
                && let Some(n) = r.to_integer().to_i64()
                && n.unsigned_abs() <= 8
            {
                if n == 0 {
                    return Ok(dotident_val(&flags));
                }
                if n > 0 {
                    let mut acc = base.clone();
                    for _ in 1..n {
                        acc = distribute_dot(env, acc, base.clone(), &flags)?;
                    }
                    return Ok(acc);
                }
                // Negative integer power: expand((a+b)^(-n)) = (expand((a+b)^n))^^(-1)
                let mut acc = base.clone();
                for _ in 1..(-n) {
                    acc = distribute_dot(env, acc, base.clone(), &flags)?;
                }
                return eval_ncpow(env, acc, Value::Expr(Expr::int(-1)));
            }
            Ok(Value::Call("^^".to_string(), vec![base, args[1].clone()]))
        }
        _ => Ok(v.clone()),
    }
}

fn split_additive(v: &Value) -> Vec<Value> {
    let Some(e) = v.as_expr() else {
        return vec![v.clone()];
    };
    let mut out = Vec::new();
    fn go(e: &Expr, neg: bool, out: &mut Vec<Value>) {
        match e {
            Expr::Add(a, b) => {
                go(a, neg, out);
                go(b, neg, out);
            }
            Expr::Sub(a, b) => {
                go(a, neg, out);
                go(b, !neg, out);
            }
            Expr::Neg(a) => go(a, !neg, out),
            _ => out.push(Value::Expr(if neg {
                Expr::neg(e.clone())
            } else {
                e.clone()
            })),
        }
    }
    go(&e, false, &mut out);
    out
}

fn distribute_dot(env: &Env, l: Value, r: Value, _flags: &DotFlags) -> Result<Value, EvalError> {
    let lt = split_additive(&l);
    let rt = split_additive(&r);
    let mut acc = Value::Expr(Expr::int(0));
    let mut first = true;
    for a in &lt {
        for b in &rt {
            if crate::cancel::is_cancelled() {
                return Err(EvalError::Cancelled);
            }
            let prod = eval_dot(env, a.clone(), b.clone())?;
            if first {
                acc = prod;
                first = false;
            } else {
                acc = eval_binary(env, BinOp::Add, acc, prod)?;
            }
        }
    }
    Ok(acc)
}
