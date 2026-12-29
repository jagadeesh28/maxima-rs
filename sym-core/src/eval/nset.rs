//! Finite set (`nset`) operations and quantifiers (`every`, `some`).
//!
//! Reference: `References/maxima-5.50.0/src/nset.lisp`.

use std::collections::BTreeSet;

use crate::eval::control::{EvalError, EvalResult, apply_value, eval_predicate};
use crate::eval::env::Env;
use crate::eval::value::Value;

/// Try dispatching an `nset` builtin. Returns `None` if `name` is not an `nset` function.
pub fn try_call_nset(env: &mut Env, name: &str, args: &[Value]) -> Option<EvalResult> {
    let res = match name {
        "set" => {
            let set: BTreeSet<Value> = args.iter().cloned().collect();
            Ok(Value::Set(set))
        }
        "setify" => match args {
            [Value::List(items)] => Ok(Value::Set(items.iter().cloned().collect())),
            [Value::Set(s)] => Ok(Value::Set(s.clone())),
            _ => Err(EvalError::Runtime("setify expects a list or set".into())),
        },
        "listify" => match args {
            [Value::Set(s)] => Ok(Value::List(s.iter().cloned().collect())),
            [Value::List(items)] => Ok(Value::List(items.clone())),
            _ => Err(EvalError::Runtime("listify expects a set or list".into())),
        },
        "full_listify" => match args {
            [v] => Ok(full_listify(v)),
            _ => Err(EvalError::Runtime("full_listify expects 1 argument".into())),
        },
        "fullsetify" => match args {
            [v] => Ok(fullsetify(v)),
            _ => Err(EvalError::Runtime("fullsetify expects 1 argument".into())),
        },
        "kron_delta" => eval_kron_delta(env, args),
        "rreduce" => eval_reduce(env, args, true),
        "lreduce" => eval_reduce(env, args, false),
        "xreduce" => eval_reduce(env, args, false),
        "divisors" => eval_divisors(args),
        "belln" => eval_belln(args),
        "emptyp" => match args {
            [Value::List(v)] => Ok(Value::Bool(v.is_empty())),
            [Value::Set(s)] => Ok(Value::Bool(s.is_empty())),
            [Value::Matrix(rows)] => Ok(Value::Bool(
                rows.is_empty() || rows.iter().all(Vec::is_empty),
            )),
            _ => Err(EvalError::Runtime(
                "emptyp expects a list, set, or matrix".into(),
            )),
        },
        "setp" => match args {
            [v] => Ok(Value::Bool(matches!(v, Value::Set(_)))),
            _ => Err(EvalError::Runtime("setp expects 1 argument".into())),
        },
        "adjoin" => match args {
            [elem, Value::Set(s)] => {
                let mut out = s.clone();
                out.insert(elem.clone());
                Ok(Value::Set(out))
            }
            _ => Err(EvalError::Runtime("adjoin expects (elem, set)".into())),
        },
        "disjoin" => match args {
            [elem, Value::Set(s)] => {
                let mut out = s.clone();
                out.remove(elem);
                Ok(Value::Set(out))
            }
            _ => Err(EvalError::Runtime("disjoin expects (elem, set)".into())),
        },
        "union" => {
            let mut out = BTreeSet::new();
            for a in args {
                match a {
                    Value::Set(s) => out.extend(s.iter().cloned()),
                    _ => return Some(Err(EvalError::Runtime("union expects sets".into()))),
                }
            }
            Ok(Value::Set(out))
        }
        "intersection" | "intersect" => {
            if args.is_empty() {
                return Some(Err(EvalError::Runtime(
                    "intersection expects at least 1 set".into(),
                )));
            }
            let first = match &args[0] {
                Value::Set(s) => s.clone(),
                _ => return Some(Err(EvalError::Runtime("intersection expects sets".into()))),
            };
            let mut out = first;
            for a in &args[1..] {
                match a {
                    Value::Set(s) => {
                        out.retain(|item| s.contains(item));
                    }
                    _ => return Some(Err(EvalError::Runtime("intersection expects sets".into()))),
                }
            }
            Ok(Value::Set(out))
        }
        "setdifference" => match args {
            [Value::Set(a), Value::Set(b)] => {
                let out: BTreeSet<Value> = a.difference(b).cloned().collect();
                Ok(Value::Set(out))
            }
            _ => Err(EvalError::Runtime(
                "setdifference expects (set, set)".into(),
            )),
        },
        "symmdifference" => {
            let mut out = BTreeSet::new();
            for a in args {
                match a {
                    Value::Set(s) => {
                        for item in s {
                            if !out.remove(item) {
                                out.insert(item.clone());
                            }
                        }
                    }
                    _ => {
                        return Some(Err(EvalError::Runtime(
                            "symmdifference expects sets".into(),
                        )));
                    }
                }
            }
            Ok(Value::Set(out))
        }
        "subsetp" => match args {
            [Value::Set(a), Value::Set(b)] => Ok(Value::Bool(a.is_subset(b))),
            _ => Err(EvalError::Runtime("subsetp expects (set, set)".into())),
        },
        "disjointp" => match args {
            [Value::Set(a), Value::Set(b)] => Ok(Value::Bool(a.is_disjoint(b))),
            _ => Err(EvalError::Runtime("disjointp expects (set, set)".into())),
        },
        "elementp" => match args {
            [elem, Value::Set(s)] => Ok(Value::Bool(s.contains(elem))),
            _ => Err(EvalError::Runtime("elementp expects (elem, set)".into())),
        },
        "cardinality" => match args {
            [Value::Set(s)] => Ok(Value::int(s.len() as i64)),
            _ => Err(EvalError::Runtime("cardinality expects a set".into())),
        },
        "powerset" => powerset(args),
        "permutations" => permutations(args),
        "cartesian_product" | "cartesian_product_set" => cartesian_product(args),
        "subset" => eval_subset(env, args),
        "every" => eval_every_some(env, args, true),
        "some" => eval_every_some(env, args, false),
        "flatten" => match args {
            [v] => Ok(flatten_value(v)),
            _ => Err(EvalError::Runtime("flatten expects 1 argument".into())),
        },
        "equiv_classes" => eval_equiv_classes(env, args),
        "extremal_subset" => eval_extremal_subset(env, args),
        "setequalp" => match args {
            [Value::Set(a), Value::Set(b)] => Ok(Value::Bool(a == b)),
            _ => Err(EvalError::Runtime("setequalp expects two sets".into())),
        },
        _ => return None,
    };
    Some(res)
}

fn fullsetify(v: &Value) -> Value {
    match v {
        Value::List(items) => Value::Set(items.iter().map(fullsetify).collect()),
        Value::Set(s) => Value::Set(s.iter().map(fullsetify).collect()),
        Value::Call(op, args) => Value::Call(op.clone(), args.iter().map(fullsetify).collect()),
        Value::Eq(l, r) => Value::Eq(Box::new(fullsetify(l)), Box::new(fullsetify(r))),
        Value::Rel(op, l, r) => Value::Rel(*op, Box::new(fullsetify(l)), Box::new(fullsetify(r))),
        other => other.clone(),
    }
}

fn eval_kron_delta(env: &Env, args: &[Value]) -> EvalResult {
    if args.is_empty() {
        return Ok(Value::int(1));
    }
    let first = &args[0];
    if args.len() == 1 {
        return Ok(Value::Call("kron_delta".to_string(), args.to_vec()));
    }
    let mut all_eq = true;
    for a in &args[1..] {
        if first == a {
            continue;
        }
        if let (Some(fe), Some(ae)) = (first.as_expr(), a.as_expr()) {
            let diff = crate::expr::Expr::sub(env.resolve_expr(&fe), env.resolve_expr(&ae));
            if let Ok(r) = crate::poly::ratsimp(&diff)
                && r.is_zero()
            {
                continue;
            }
            if let Some(d) = diff.eval(&std::collections::HashMap::new())
                && d.is_finite()
            {
                if d.abs() < 1e-12 {
                    continue;
                }
                return Ok(Value::int(0));
            }
        }
        all_eq = false;
    }
    if all_eq {
        Ok(Value::int(1))
    } else {
        Ok(Value::Call("kron_delta".to_string(), args.to_vec()))
    }
}

fn eval_reduce(env: &mut Env, args: &[Value], right: bool) -> EvalResult {
    let (f, coll, init) = match args {
        [f, c] => (f, c, None),
        [f, c, i] => (f, c, Some(i.clone())),
        _ => return Err(EvalError::Runtime("reduce expects 2 or 3 args".into())),
    };
    let items: Vec<Value> = match coll {
        Value::List(v) => v.clone(),
        Value::Set(s) => s.iter().cloned().collect(),
        _ => return Err(EvalError::Runtime("reduce expects a list or set".into())),
    };
    if items.is_empty() {
        if let Some(i) = init {
            return Ok(i);
        }
        return match f.as_symbol_name() {
            Some("+") => Ok(Value::int(0)),
            Some("*") => Ok(Value::int(1)),
            _ => Err(EvalError::Runtime("reduce of empty sequence".into())),
        };
    }
    if right {
        let mut iter = items.into_iter().rev();
        let mut acc = match init {
            Some(i) => i,
            None => iter
                .next()
                .ok_or_else(|| EvalError::Runtime("reduce of empty sequence".into()))?,
        };
        for x in iter {
            if crate::cancel::is_cancelled() {
                return Err(EvalError::Cancelled);
            }
            acc = apply_value(env, f, &[x, acc])?;
        }
        Ok(acc)
    } else {
        let mut iter = items.into_iter();
        let mut acc = match init {
            Some(i) => i,
            None => iter
                .next()
                .ok_or_else(|| EvalError::Runtime("reduce of empty sequence".into()))?,
        };
        for x in iter {
            if crate::cancel::is_cancelled() {
                return Err(EvalError::Cancelled);
            }
            acc = apply_value(env, f, &[acc, x])?;
        }
        Ok(acc)
    }
}

fn eval_divisors(args: &[Value]) -> EvalResult {
    let [v] = args else {
        return Err(EvalError::Runtime("divisors expects 1 arg".into()));
    };
    let Some(n) = v.as_i64() else {
        return Ok(Value::Call("divisors".to_string(), args.to_vec()));
    };
    if n == 0 {
        return Err(EvalError::Runtime("divisors(0) undefined".into()));
    }
    let m = n.unsigned_abs();
    let mut set = BTreeSet::new();
    let mut d = 1u64;
    while d * d <= m {
        if m.is_multiple_of(d) {
            set.insert(Value::int(d as i64));
            set.insert(Value::int((m / d) as i64));
        }
        d += 1;
    }
    Ok(Value::Set(set))
}

fn eval_belln(args: &[Value]) -> EvalResult {
    let [v] = args else {
        return Err(EvalError::Runtime("belln expects 1 arg".into()));
    };
    let Some(n) = v.as_i64() else {
        return Ok(Value::Call("belln".to_string(), args.to_vec()));
    };
    if !(0..=100).contains(&n) {
        return Ok(Value::Call("belln".to_string(), args.to_vec()));
    }
    let n = n as usize;
    if n == 0 {
        return Ok(Value::int(1));
    }
    let mut tri: Vec<Vec<num_bigint::BigInt>> = vec![vec![num_bigint::BigInt::from(1)]];
    for i in 1..=n {
        let mut row = Vec::with_capacity(i + 1);
        row.push(tri[i - 1][i - 1].clone());
        for j in 1..=i {
            let val = &row[j - 1] + &tri[i - 1][j - 1];
            row.push(val);
        }
        tri.push(row);
    }
    Ok(Value::Expr(crate::expr::Expr::Const(
        num_rational::BigRational::from_integer(tri[n][0].clone()),
    )))
}

fn full_listify(v: &Value) -> Value {
    match v {
        Value::Set(s) => Value::List(s.iter().map(full_listify).collect()),
        Value::List(items) => Value::List(items.iter().map(full_listify).collect()),
        Value::Matrix(rows) => Value::Matrix(
            rows.iter()
                .map(|r| r.iter().map(full_listify).collect())
                .collect(),
        ),
        Value::Call(op, args) => Value::Call(op.clone(), args.iter().map(full_listify).collect()),
        Value::Eq(l, r) => Value::Eq(Box::new(full_listify(l)), Box::new(full_listify(r))),
        Value::Rel(op, l, r) => {
            Value::Rel(*op, Box::new(full_listify(l)), Box::new(full_listify(r)))
        }
        other => other.clone(),
    }
}

fn flatten_value(v: &Value) -> Value {
    match v {
        Value::List(items) => {
            let mut out = Vec::new();
            for it in items {
                match flatten_value(it) {
                    Value::List(nested) => out.extend(nested),
                    other => out.push(other.clone()),
                }
            }
            Value::List(out)
        }
        Value::Set(s) => {
            let mut out = BTreeSet::new();
            for it in s {
                match flatten_value(it) {
                    Value::Set(nested) => out.extend(nested),
                    other => {
                        out.insert(other);
                    }
                }
            }
            Value::Set(out)
        }
        Value::Call(op, args) => {
            let mut out = Vec::new();
            for it in args {
                match it {
                    Value::Call(nop, _) if nop == op => {
                        if let Value::Call(_, nested) = flatten_value(it) {
                            out.extend(nested);
                        }
                    }
                    other => out.push(other.clone()),
                }
            }
            Value::Call(op.clone(), out)
        }
        other => other.clone(),
    }
}

fn powerset(args: &[Value]) -> EvalResult {
    let (set, target_len) = match args {
        [Value::Set(s)] => (s, None),
        [Value::Set(s), k] => (s, k.as_i64().map(|n| n as usize)),
        _ => return Err(EvalError::Runtime("powerset expects (set[, k])".into())),
    };
    if set.len() > 16 && target_len.is_none() {
        return Err(EvalError::Runtime("powerset cardinality too large".into()));
    }
    let items: Vec<Value> = set.iter().cloned().collect();
    let mut out = BTreeSet::new();
    if let Some(k) = target_len {
        let mut cur = Vec::new();
        combos(&items, k, 0, &mut cur, &mut out);
    } else {
        let count = 1usize << items.len();
        for mask in 0..count {
            if crate::cancel::is_cancelled() {
                return Err(EvalError::Cancelled);
            }
            let mut sub = BTreeSet::new();
            for (i, it) in items.iter().enumerate() {
                if (mask & (1 << i)) != 0 {
                    sub.insert(it.clone());
                }
            }
            out.insert(Value::Set(sub));
        }
    }
    Ok(Value::Set(out))
}

fn combos(
    items: &[Value],
    k: usize,
    start: usize,
    cur: &mut Vec<Value>,
    out: &mut BTreeSet<Value>,
) {
    if cur.len() == k {
        out.insert(Value::Set(cur.iter().cloned().collect()));
        return;
    }
    for i in start..items.len() {
        if crate::cancel::is_cancelled() {
            return;
        }
        cur.push(items[i].clone());
        combos(items, k, i + 1, cur, out);
        cur.pop();
    }
}

fn permutations(args: &[Value]) -> EvalResult {
    let items: Vec<Value> = match args {
        [Value::Set(s)] => s.iter().cloned().collect(),
        [Value::List(v)] => v.clone(),
        _ => {
            return Err(EvalError::Runtime(
                "permutations expects a set or list".into(),
            ));
        }
    };
    if items.len() > 7 {
        return Err(EvalError::Runtime("permutations size too large".into()));
    }
    let mut out = BTreeSet::new();
    let mut arr = items;
    permute_heaps(arr.len(), &mut arr, &mut out);
    Ok(Value::Set(out))
}

fn permute_heaps(k: usize, arr: &mut [Value], out: &mut BTreeSet<Value>) {
    if crate::cancel::is_cancelled() {
        return;
    }
    if k <= 1 {
        out.insert(Value::List(arr.to_vec()));
        return;
    }
    permute_heaps(k - 1, arr, out);
    for i in 0..(k - 1) {
        if k.is_multiple_of(2) {
            arr.swap(i, k - 1);
        } else {
            arr.swap(0, k - 1);
        }
        permute_heaps(k - 1, arr, out);
    }
}

fn cartesian_product(args: &[Value]) -> EvalResult {
    if args.is_empty() {
        return Ok(Value::Set(BTreeSet::from([Value::List(vec![])])));
    }
    let mut acc: Vec<Vec<Value>> = vec![vec![]];
    for a in args {
        let items: Vec<Value> = match a {
            Value::Set(s) => s.iter().cloned().collect(),
            _ => return Err(EvalError::Runtime("cartesian_product expects sets".into())),
        };
        let mut next = Vec::with_capacity(acc.len() * items.len());
        for prefix in &acc {
            for item in &items {
                if crate::cancel::is_cancelled() {
                    return Err(EvalError::Cancelled);
                }
                let mut row = prefix.clone();
                row.push(item.clone());
                next.push(row);
            }
        }
        acc = next;
    }
    Ok(Value::Set(acc.into_iter().map(Value::List).collect()))
}

fn eval_subset(env: &mut Env, args: &[Value]) -> EvalResult {
    let [Value::Set(s), pred] = args else {
        return Err(EvalError::Runtime("subset expects (set, pred)".into()));
    };
    let mut out = BTreeSet::new();
    for item in s {
        if crate::cancel::is_cancelled() {
            return Err(EvalError::Cancelled);
        }
        let r = apply_value(env, pred, std::slice::from_ref(item))?;
        if eval_predicate(env, &r) == Some(true) {
            out.insert(item.clone());
        }
    }
    Ok(Value::Set(out))
}

fn eval_equiv_classes(env: &mut Env, args: &[Value]) -> EvalResult {
    let [Value::Set(s), rel] = args else {
        return Err(EvalError::Runtime(
            "equiv_classes expects (set, rel)".into(),
        ));
    };
    let mut classes: Vec<BTreeSet<Value>> = Vec::new();
    for item in s {
        if crate::cancel::is_cancelled() {
            return Err(EvalError::Cancelled);
        }
        let mut placed = false;
        for class in &mut classes {
            if let Some(rep) = class.iter().next() {
                let r = apply_value(env, rel, &[item.clone(), rep.clone()])?;
                if eval_predicate(env, &r) == Some(true) {
                    class.insert(item.clone());
                    placed = true;
                    break;
                }
            }
        }
        if !placed {
            let mut c = BTreeSet::new();
            c.insert(item.clone());
            classes.push(c);
        }
    }
    Ok(Value::Set(classes.into_iter().map(Value::Set).collect()))
}

fn eval_extremal_subset(env: &mut Env, args: &[Value]) -> EvalResult {
    let (s, key_fn, is_max) = match args {
        [Value::Set(s), f, mode] => (s, f, mode.as_symbol_name() == Some("max")),
        _ => {
            return Err(EvalError::Runtime(
                "extremal_subset expects (set, fn, max|min)".into(),
            ));
        }
    };
    if s.is_empty() {
        return Ok(Value::Set(BTreeSet::new()));
    }
    let mut scored = Vec::with_capacity(s.len());
    for item in s {
        let val = apply_value(env, key_fn, std::slice::from_ref(item))?;
        scored.push((item.clone(), val));
    }
    let best = if is_max {
        scored.iter().map(|(_, v)| v).max().cloned()
    } else {
        scored.iter().map(|(_, v)| v).min().cloned()
    };
    let mut out = BTreeSet::new();
    if let Some(b) = best {
        for (item, val) in scored {
            if val == b {
                out.insert(item);
            }
        }
    }
    Ok(Value::Set(out))
}

/// Flatten a list, set, or matrix into a sequence of elements for `every` / `some`.
fn flatten_collection_for_quantifier(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::List(items) => Some(items.clone()),
        Value::Set(s) => Some(s.iter().cloned().collect()),
        Value::Matrix(rows) => {
            let mut out = Vec::new();
            for row in rows {
                out.extend(row.iter().cloned());
            }
            Some(out)
        }
        _ => None,
    }
}

/// Maxima `every(f, x1, ..., xn)` and `some(f, x1, ..., xn)`.
/// Reference: `References/maxima-5.50.0/src/nset.lisp`, `tests/rtest_everysome.mac`.
fn eval_every_some(env: &mut Env, args: &[Value], is_every: bool) -> EvalResult {
    if args.len() == 1 {
        let Some(items) = flatten_collection_for_quantifier(&args[0]) else {
            return Err(EvalError::Runtime(format!(
                "{} expects lists, sets, or matrices",
                if is_every { "every" } else { "some" }
            )));
        };
        let mut saw_unknown = false;
        for item in items {
            if crate::cancel::is_cancelled() {
                return Err(EvalError::Cancelled);
            }
            match eval_predicate(env, &item) {
                Some(true) if !is_every => return Ok(Value::Bool(true)),
                Some(false) if is_every => return Ok(Value::Bool(false)),
                Some(_) => {}
                None => saw_unknown = true,
            }
        }
        return if saw_unknown {
            Ok(Value::Symbol("unknown".to_string()))
        } else {
            Ok(Value::Bool(is_every))
        };
    }
    if args.len() < 2 {
        return Err(EvalError::Runtime(format!(
            "{} expects at least 1 argument",
            if is_every { "every" } else { "some" }
        )));
    }
    let pred = &args[0];
    let mut colls = Vec::with_capacity(args.len() - 1);
    for a in &args[1..] {
        if let Some(c) = flatten_collection_for_quantifier(a) {
            colls.push(c);
        } else {
            return Err(EvalError::Runtime(format!(
                "{} expects lists, sets, or matrices",
                if is_every { "every" } else { "some" }
            )));
        }
    }
    let min_len = colls.iter().map(Vec::len).min().unwrap_or(0);
    if min_len == 0 {
        return Ok(Value::Bool(is_every));
    }
    let mut saw_unknown = false;
    for i in 0..min_len {
        if crate::cancel::is_cancelled() {
            return Err(EvalError::Cancelled);
        }
        let call_args: Vec<Value> = colls.iter().map(|c| c[i].clone()).collect();
        let res = apply_value(env, pred, &call_args)?;
        match eval_predicate(env, &res) {
            Some(true) if !is_every => return Ok(Value::Bool(true)),
            Some(false) if is_every => return Ok(Value::Bool(false)),
            Some(_) => {}
            None => {
                saw_unknown = true;
            }
        }
    }
    if saw_unknown {
        Ok(Value::Symbol("unknown".to_string()))
    } else {
        Ok(Value::Bool(is_every))
    }
}
