//! Maxima 2D ASCII display formatter (`displa.lisp` / `printf(false, "~m", e)`).
//!
//! Covers SF bug #4287 (empty-line space preservation), nounified operators
//! (`rtest3.mac` lines 772–922), bfloat display (`fpprintprec`/`bftrunc`),
//! matrices, boxes, subscripts, and `?mlabel`.

use crate::eval::env::Env;
use crate::eval::value::{BoolOp, Value};
use crate::expr::Expr;

/// Render `val` as Maxima 2D ASCII/Unicode display text with trailing newline (`~m`).
pub fn format_2d(env: &Env, val: &Value) -> String {
    let unicode = env.get_display2d_unicode();
    let mut s = if unicode {
        format_2d_with_mode(env, val, true)
    } else if matches!(val, Value::Expr(Expr::Div(_, _)) | Value::Matrix(_)) {
        format_2d_with_mode(env, val, false)
    } else {
        format_2d_inner(env, val)
    };
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Expose box layout for `print(...)` trailing baseline space handling.
pub fn format_2d_box(env: &Env, val: &Value) -> crate::display::displa2d::Box2D {
    value_to_box(env, val, env.get_display2d_unicode())
}

/// Wrap a wide matrix into `Col k = [...]` blocks fitting within `linel`.
fn wrap_matrix_columns(
    rows: &[Vec<crate::display::displa2d::Box2D>],
    unicode: bool,
    linel: usize,
) -> crate::display::displa2d::Box2D {
    use crate::display::displa2d::{Box2D, hcat, matrix_box};
    let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let col_boxes: Vec<Box2D> = (0..ncols)
        .map(|c| {
            let single_col: Vec<Vec<Box2D>> = rows
                .iter()
                .map(|r| vec![r.get(c).cloned().unwrap_or_else(Box2D::empty)])
                .collect();
            let lbl = format!(" Col {} = ", c + 1);
            hcat(&[Box2D::text(&lbl), matrix_box(&single_col, unicode)])
        })
        .collect();
    let mut lines = Vec::new();
    let mut cur_row: Vec<Box2D> = Vec::new();
    let mut cur_w = 0usize;
    for cb in col_boxes {
        if !cur_row.is_empty() && cur_w + cb.width > linel {
            let joined = hcat(&cur_row);
            lines.extend(joined.lines);
            cur_row.clear();
            cur_w = 0;
        }
        cur_w += cb.width;
        cur_row.push(cb);
    }
    if !cur_row.is_empty() {
        let joined = hcat(&cur_row);
        lines.extend(joined.lines);
    }
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let height = lines.len().max(1);
    Box2D {
        lines,
        width,
        height,
        baseline: height.saturating_sub(1) / 2,
    }
}

/// Convert a [`Value`] to a [`crate::display::displa2d::Box2D`] tree.
fn value_to_box(env: &Env, val: &Value, unicode: bool) -> crate::display::displa2d::Box2D {
    use crate::display::displa2d::{
        BigOp, Box2D, big_op, delimit, format_subscripted, hcat, matrix_box, vfrac,
    };
    match val {
        Value::Str(s) => {
            let normalized = s.replace("\r\n", "\n");
            let lines: Vec<&str> = normalized.split('\n').collect();
            let effective = if normalized.ends_with('\n') && lines.len() > 1 {
                &lines[..lines.len() - 1]
            } else {
                &lines[..]
            };
            let rendered: Vec<String> = effective
                .iter()
                .map(|l| {
                    if l.is_empty() {
                        " ".to_string()
                    } else {
                        (*l).to_string()
                    }
                })
                .collect();
            let width = rendered
                .iter()
                .map(|l| l.chars().count())
                .max()
                .unwrap_or(0);
            let height = rendered.len().max(1);
            Box2D {
                lines: rendered,
                width,
                height,
                baseline: height.saturating_sub(1) / 2,
            }
        }
        #[cfg(feature = "bfloat")]
        Value::Expr(Expr::Bfloat(bf)) => {
            Box2D::text(&bf.to_maxima_string_formatted(env.get_fpprintprec(), env.get_bftrunc()))
        }
        Value::Expr(e) => crate::display::displa2d::layout_expr_opts(
            e,
            0,
            unicode,
            env.get_powerdisp(),
            &env.index_properties,
        ),
        Value::SubscriptedFn(name, subs) => {
            let sub_boxes: Vec<Box2D> =
                subs.iter().map(|s| value_to_box(env, s, unicode)).collect();
            format_subscripted(name, &sub_boxes, &env.index_properties)
        }
        Value::Matrix(rows) => {
            let mrows: Vec<Vec<Box2D>> = rows
                .iter()
                .map(|r| r.iter().map(|c| value_to_box(env, c, unicode)).collect())
                .collect();
            let mb = matrix_box(&mrows, unicode);
            let linel = env.get_linel();
            if mb.width > linel && mrows.first().is_some_and(|r| r.len() > 1) {
                wrap_matrix_columns(&mrows, unicode, linel)
            } else {
                mb
            }
        }
        Value::List(items) => {
            let mut inner = Vec::new();
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    inner.push(Box2D::text(", "));
                }
                inner.push(value_to_box(env, it, unicode));
            }
            let ib = hcat(&inner);
            if ib.height <= 1 {
                delimit(ib, '[', ']', false)
            } else {
                let (ih, ibl) = (ib.height, ib.baseline);
                let mut lp = vec![" ".to_string(); ih];
                let mut rp = vec![" ".to_string(); ih];
                if let Some(l) = lp.get_mut(ibl) {
                    *l = "[".to_string();
                }
                if let Some(r) = rp.get_mut(ibl) {
                    *r = "]".to_string();
                }
                hcat(&[
                    Box2D {
                        lines: lp,
                        width: 1,
                        height: ih,
                        baseline: ibl,
                    },
                    ib,
                    Box2D {
                        lines: rp,
                        width: 1,
                        height: ih,
                        baseline: ibl,
                    },
                ])
            }
        }
        Value::Rel(op, l, r) => {
            let sep = format!(" {} ", op.as_str());
            hcat(&[
                value_to_box(env, l, unicode),
                Box2D::text(&sep),
                value_to_box(env, r, unicode),
            ])
        }
        Value::Call(name, args) => match (name.as_str(), args.as_slice()) {
            ("/" | "?rat", [a, b]) => vfrac(
                value_to_box(env, a, unicode),
                value_to_box(env, b, unicode),
                unicode,
            ),
            ("abs", [inner]) | ("?mabs", [inner]) => big_op(
                BigOp::Abs,
                value_to_box(env, inner, unicode),
                Box2D::empty(),
                None,
                unicode,
            ),
            ("box", [body]) => big_op(
                BigOp::Box,
                value_to_box(env, body, unicode),
                Box2D::empty(),
                None,
                unicode,
            ),
            ("box", [body, lbl]) => big_op(
                BigOp::Box,
                value_to_box(env, body, unicode),
                value_to_box(env, lbl, unicode),
                None,
                unicode,
            ),
            ("sum", [body, var, lo, hi]) => big_op(
                BigOp::Sum,
                value_to_box(env, body, unicode),
                hcat(&[
                    value_to_box(env, var, unicode),
                    Box2D::text(" = "),
                    value_to_box(env, lo, unicode),
                ]),
                Some(value_to_box(env, hi, unicode)),
                unicode,
            ),
            ("lsum", [body, var, set]) => big_op(
                BigOp::Lsum,
                value_to_box(env, body, unicode),
                hcat(&[
                    value_to_box(env, var, unicode),
                    Box2D::text(" in "),
                    value_to_box(env, set, unicode),
                ]),
                None,
                unicode,
            ),
            ("product", [body, var, lo, hi]) => big_op(
                BigOp::Product,
                value_to_box(env, body, unicode),
                hcat(&[
                    value_to_box(env, var, unicode),
                    Box2D::text(" = "),
                    value_to_box(env, lo, unicode),
                ]),
                Some(value_to_box(env, hi, unicode)),
                unicode,
            ),
            ("integrate", [body, var]) => big_op(
                BigOp::Integrate,
                hcat(&[
                    value_to_box(env, body, unicode),
                    Box2D::text(" d"),
                    value_to_box(env, var, unicode),
                ]),
                Box2D::empty(),
                None,
                unicode,
            ),
            ("integrate", [body, var, lo, hi]) => big_op(
                BigOp::Integrate,
                hcat(&[
                    value_to_box(env, body, unicode),
                    Box2D::text(" d"),
                    value_to_box(env, var, unicode),
                ]),
                value_to_box(env, lo, unicode),
                Some(value_to_box(env, hi, unicode)),
                unicode,
            ),
            ("at", [body, cond]) => {
                let cond_box = match cond {
                    Value::List(items) => {
                        let mut parts = Vec::new();
                        for (i, it) in items.iter().enumerate() {
                            if i > 0 {
                                parts.push(Box2D::text(", "));
                            }
                            parts.push(delimit(value_to_box(env, it, unicode), '(', ')', false));
                        }
                        hcat(&parts)
                    }
                    other => value_to_box(env, other, unicode),
                };
                crate::display::displa2d::at_box(
                    value_to_box(env, body, unicode),
                    cond_box,
                    unicode,
                )
            }
            ("diff", dargs) if dargs.len() >= 2 => {
                let raw_body = &dargs[0];
                let resolved_owned;
                let body = if let Some(bname) = raw_body.as_symbol_name()
                    && !env.dependencies.contains_key(bname)
                    && let Some(bound) = env.get_var(bname)
                {
                    resolved_owned = bound;
                    &resolved_owned
                } else {
                    raw_body
                };
                let body_is_symbol = matches!(body, Value::Symbol(_) | Value::Expr(Expr::Var(_)));
                let mut pairs: Vec<(Box2D, Box2D, bool)> = Vec::new();
                let mut dvar_names: Vec<String> = Vec::new();
                let mut total_int = 0i64;
                let mut all_int = true;
                let mut i = 1usize;
                while i < dargs.len() {
                    let v = &dargs[i];
                    if let Some(vn) = v.as_symbol_name() {
                        dvar_names.push(vn.to_string());
                    }
                    let (ord_v, is_one) = if i + 1 < dargs.len() {
                        let o = &dargs[i + 1];
                        let one = o.as_i64() == Some(1);
                        if let Some(n) = o.as_i64() {
                            total_int += n;
                        } else {
                            all_int = false;
                        }
                        i += 2;
                        (value_to_box(env, o, unicode), one)
                    } else {
                        total_int += 1;
                        i += 1;
                        (Box2D::text("1"), true)
                    };
                    pairs.push((value_to_box(env, v, unicode), ord_v, is_one));
                }
                let is_partial = pairs.len() > 1
                    || if let Some(bname) = body.as_symbol_name() {
                        env.dependencies.get(bname).is_some_and(|ds| ds.len() > 1)
                    } else if let Some(be) = body.as_expr() {
                        let vs = be.variables();
                        vs.len() > 1
                            || (vs.len() == 1 && !dvar_names.is_empty() && vs[0] != dvar_names[0])
                    } else {
                        false
                    };
                let tot_box = if all_int && total_int > 1 {
                    Some(Box2D::text(&total_int.to_string()))
                } else if !all_int {
                    let mut sum_parts = Vec::new();
                    for (k, (_, ob, _)) in pairs.iter().enumerate() {
                        if k > 0 {
                            sum_parts.push(Box2D::text(" + "));
                        }
                        sum_parts.push(ob.clone());
                    }
                    Some(hcat(&sum_parts))
                } else {
                    None
                };
                crate::display::displa2d::diff_box(
                    value_to_box(env, body, unicode),
                    body_is_symbol,
                    &pairs,
                    is_partial,
                    tot_box,
                    unicode,
                )
            }
            ("matrix", rows) => {
                let mrows: Vec<Vec<Box2D>> = rows
                    .iter()
                    .filter_map(|r| match r {
                        Value::List(cs) => {
                            Some(cs.iter().map(|c| value_to_box(env, c, unicode)).collect())
                        }
                        _ => None,
                    })
                    .collect();
                matrix_box(&mrows, unicode)
            }
            ("^", [Value::SubscriptedFn(name, subs), exp]) => {
                let sub_boxes: Vec<Box2D> =
                    subs.iter().map(|s| value_to_box(env, s, unicode)).collect();
                let mut joined = Vec::new();
                for (i, s) in sub_boxes.into_iter().enumerate() {
                    if i > 0 {
                        joined.push(Box2D::text(", "));
                    }
                    joined.push(s);
                }
                crate::display::displa2d::script_box(
                    Box2D::text(name),
                    Some(hcat(&joined)),
                    Some(value_to_box(env, exp, unicode)),
                    None,
                    None,
                )
            }
            ("^", [base, exp]) => crate::display::displa2d::script_box(
                value_to_box(env, base, unicode),
                None,
                Some(value_to_box(env, exp, unicode)),
                None,
                None,
            ),
            ("'", [inner]) => hcat(&[Box2D::text("'"), value_to_box(env, inner, unicode)]),
            ("-" | "minus", [inner]) => {
                hcat(&[Box2D::text("- "), value_to_box(env, inner, unicode)])
            }
            ("-" | "minus", [a, b]) => hcat(&[
                value_to_box(env, a, unicode),
                Box2D::text(" - "),
                value_to_box(env, b, unicode),
            ]),
            ("+", parts) => {
                let mut seq = Vec::new();
                for (i, p) in parts.iter().enumerate() {
                    if i > 0 {
                        seq.push(Box2D::text(" + "));
                    }
                    seq.push(value_to_box(env, p, unicode));
                }
                hcat(&seq)
            }
            ("*", parts) => {
                let mut seq = Vec::new();
                for (i, p) in parts.iter().enumerate() {
                    if i > 0 {
                        seq.push(Box2D::text(" "));
                    }
                    seq.push(value_to_box(env, p, unicode));
                }
                hcat(&seq)
            }
            ("?mlabel", _) | ("__subscript__", _) => {
                Box2D::text(format_call_2d(env, name, args).trim_end_matches('\n'))
            }
            (fname, fargs)
                if !matches!(
                    fname,
                    "^^" | "."
                        | ":"
                        | "::"
                        | ":="
                        | "::="
                        | "!"
                        | "?marrow"
                        | ">"
                        | ">="
                        | "="
                        | "#"
                        | "<="
                        | "<"
                        | "not"
                        | "and"
                        | "or"
                        | "?mprogn"
                        | "?mlist"
                        | "?mangle"
                        | "?mcomma"
                        | "?mabs"
                        | "?mtext"
                ) =>
            {
                let mut inner = Vec::new();
                for (i, a) in fargs.iter().enumerate() {
                    if i > 0 {
                        inner.push(Box2D::text(", "));
                    }
                    inner.push(value_to_box(env, a, unicode));
                }
                let ib = hcat(&inner);
                let arg_b = if ib.height <= 1 {
                    delimit(ib, '(', ')', false)
                } else {
                    let (ih, ibl) = (ib.height, ib.baseline);
                    let mut lp = vec![" ".to_string(); ih];
                    let mut rp = vec![" ".to_string(); ih];
                    if let Some(l) = lp.get_mut(ibl) {
                        *l = "(".to_string();
                    }
                    if let Some(r) = rp.get_mut(ibl) {
                        *r = ")".to_string();
                    }
                    hcat(&[
                        Box2D {
                            lines: lp,
                            width: 1,
                            height: ih,
                            baseline: ibl,
                        },
                        ib,
                        Box2D {
                            lines: rp,
                            width: 1,
                            height: ih,
                            baseline: ibl,
                        },
                    ])
                };
                let head_box = if let Some(bidx) = fname.find('[')
                    && let Some(inner_sub) = fname[bidx + 1..].strip_suffix(']')
                    && let Ok(sub_val) = crate::eval::Session::new().eval_str(inner_sub)
                {
                    let base = &fname[..bidx];
                    let sub_b = value_to_box(env, &sub_val, unicode);
                    format_subscripted(base, &[sub_b], &env.index_properties)
                } else {
                    Box2D::text(fname)
                };
                hcat(&[head_box, arg_b])
            }
            _ => Box2D::text(format_call_2d(env, name, args).trim_end_matches('\n')),
        },
        Value::Quoted(stmt) => {
            let qv = crate::eval::eval_quoted(env, stmt);
            if matches!(qv, Value::Quoted(_)) {
                Box2D::text(&stmt.to_maxima_string())
            } else {
                value_to_box(env, &qv, unicode)
            }
        }
        other => Box2D::text(&format_inline(env, other)),
    }
}

fn format_2d_with_mode(env: &Env, val: &Value, unicode: bool) -> String {
    match val {
        Value::Str(_) | Value::BoolExpr(_, _) | Value::Rel(_, _, _) => format_2d_inner(env, val),
        Value::Call(name, _)
            if name == "?mlabel"
                || name == "?mtext"
                || name == "?mprogn"
                || name == "?mlist"
                || name == "?mangle"
                || name == "?mcomma"
                || name == "?mabs"
                || name == "^^"
                || name == "."
                || name == ":"
                || name == "::"
                || name == ":="
                || name == "::="
                || name == "!"
                || name == "?marrow"
                || name == ">"
                || name == ">="
                || name == "="
                || name == "#"
                || name == "<="
                || name == "<"
                || name == "not"
                || name == "and"
                || name == "or" =>
        {
            format_2d_inner(env, val)
        }
        _ => format!("{}\n", value_to_box(env, val, unicode).render()),
    }
}

fn format_inline(env: &Env, val: &Value) -> String {
    match val {
        Value::Str(s) => s.clone(),
        Value::Symbol(s) => s.clone(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Taylor(e, _) => format!("{}", e),
        Value::Done => "done".to_string(),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(|i| format_inline(env, i)).collect();
            format!("[{}]", parts.join(", "))
        }
        #[cfg(feature = "bfloat")]
        Value::Expr(Expr::Bfloat(bf)) => {
            bf.to_maxima_string_formatted(env.get_fpprintprec(), env.get_bftrunc())
        }
        Value::Expr(e) => format_expr_inline(env, e),
        Value::Call(name, args) => {
            let parts: Vec<String> = args.iter().map(|a| format_inline(env, a)).collect();
            format!("{name}({})", parts.join(", "))
        }
        Value::Rel(op, l, r) => {
            format!(
                "{} {} {}",
                format_inline(env, l),
                op.as_str(),
                format_inline(env, r)
            )
        }
        Value::BoolExpr(BoolOp::Not, args) => {
            let a = args
                .first()
                .map(|v| format_inline(env, v))
                .unwrap_or_default();
            format!("not {a}")
        }
        Value::BoolExpr(op, args) => {
            let parts: Vec<String> = args.iter().map(|a| format_inline(env, a)).collect();
            parts.join(&format!(" {} ", op.as_str()))
        }
        other => other.to_maxima_string(),
    }
}

fn format_expr_inline(env: &Env, e: &Expr) -> String {
    #[cfg(not(feature = "bfloat"))]
    let _ = env;
    match e {
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(bf) => bf.to_maxima_string_formatted(env.get_fpprintprec(), env.get_bftrunc()),
        Expr::Var(s) => s.clone(),
        Expr::Const(r) => {
            if num_traits::One::is_one(r.denom()) {
                r.numer().to_string()
            } else {
                format!("{}/{}", r.numer(), r.denom())
            }
        }
        _ => crate::eval::value::expr_to_maxima_string(e),
    }
}

fn format_2d_inner(env: &Env, val: &Value) -> String {
    match val {
        // SF bug #4287: empty lines in printed strings contain a single space `" "`.
        Value::Str(s) => {
            let normalized = s.replace("\r\n", "\n");
            let lines: Vec<&str> = normalized.split('\n').collect();
            let effective = if normalized.ends_with('\n') && lines.len() > 1 {
                &lines[..lines.len() - 1]
            } else {
                &lines[..]
            };
            let rendered: Vec<&str> = effective
                .iter()
                .map(|l| if l.is_empty() { " " } else { *l })
                .collect();
            format!("{}\n", rendered.join("\n"))
        }
        #[cfg(feature = "bfloat")]
        Value::Expr(Expr::Bfloat(bf)) => {
            format!(
                "{}\n",
                bf.to_maxima_string_formatted(env.get_fpprintprec(), env.get_bftrunc())
            )
        }
        Value::BoolExpr(BoolOp::Not, args) => {
            let a = args
                .first()
                .map(|v| format_inline(env, v))
                .unwrap_or_default();
            format!("not {a}\n")
        }
        Value::BoolExpr(op, args) => {
            let parts: Vec<String> = args.iter().map(|a| format_inline(env, a)).collect();
            format!("{}\n", parts.join(&format!(" {} ", op.as_str())))
        }
        Value::Rel(op, l, r) => {
            format!(
                "{} {} {}\n",
                format_inline(env, l),
                op.as_str(),
                format_inline(env, r)
            )
        }
        Value::SubscriptedFn(name, subs) => {
            let sub: Vec<String> = subs.iter().map(|s| format_inline(env, s)).collect();
            let pad = " ".repeat(name.len());
            format!("{name}\n{pad}{}\n", sub.join(", "))
        }
        Value::Matrix(rows) => format_matrix_2d(env, rows),
        Value::Call(name, args) => format_call_2d(env, name, args),
        Value::Quoted(stmt) => {
            let qv = crate::eval::eval_quoted(env, stmt);
            if matches!(qv, Value::Quoted(_)) {
                format!("{}\n", stmt.to_maxima_string())
            } else {
                format_2d_inner(env, &qv)
            }
        }
        other => format!("{}\n", format_inline(env, other)),
    }
}

fn format_matrix_2d(env: &Env, rows: &[Vec<Value>]) -> String {
    let mut out = String::new();
    for row in rows {
        let cells: Vec<String> = row.iter().map(|c| format_inline(env, c)).collect();
        out.push_str(&format!("[ {} ]\n", cells.join("  ")));
    }
    out
}

fn format_fraction_2d(num: &str, den: &str) -> String {
    let w = num.len().max(den.len()).max(1);
    let bar = "-".repeat(w);
    format!("{num}\n{bar}\n{den}\n")
}

fn format_call_2d(env: &Env, name: &str, args: &[Value]) -> String {
    let parts: Vec<String> = args.iter().map(|a| format_inline(env, a)).collect();
    match name {
        "'" if parts.len() == 1 => format!("'{}\n", parts[0]),
        ":" | "::" | ":=" | "::=" if parts.len() == 2 => {
            format!("{} {name} {}\n", parts[0], parts[1])
        }
        "!" if parts.len() == 1 => format!("{}!\n", parts[0]),
        "^" if parts.len() == 2 => {
            let pad = " ".repeat(parts[0].len());
            format!("{pad}{}\n{}\n", parts[1], parts[0])
        }
        "^^" if parts.len() == 2 => {
            let pad = " ".repeat(parts[0].len());
            format!("{pad}<{}>\n{}\n", parts[1], parts[0])
        }
        "." => format!("{}\n", parts.join(" . ")),
        "/" | "?rat" if parts.len() == 2 => format_fraction_2d(&parts[0], &parts[1]),
        "*" => format!("{}\n", parts.join(" ")),
        "+" => format!("{}\n", parts.join(" + ")),
        "-" if parts.len() == 1 => format!("- {}\n", parts[0]),
        "-" if parts.len() == 2 => format!("{} - {}\n", parts[0], parts[1]),
        "?marrow" if parts.len() == 2 => format!("{} -> {}\n", parts[0], parts[1]),
        ">" | ">=" | "=" | "#" | "<=" | "<" if parts.len() == 2 => {
            format!("{} {name} {}\n", parts[0], parts[1])
        }
        "not" if parts.len() == 1 => format!("not {}\n", parts[0]),
        "and" | "or" => format!("{}\n", parts.join(&format!(" {name} "))),
        "?mprogn" => format!("({})\n", parts.join(", ")),
        "?mlist" => format!("[{}]\n", parts.join(", ")),
        "?mangle" => format!("<{}>\n", parts.join(", ")),
        "?mcomma" => format!("{}\n", parts.join(", ")),
        "?mabs" if parts.len() == 1 => format!("abs({})\n", parts[0]),
        "?mtext" if parts.len() == 1 => format!("{}\n", parts[0]),
        "__subscript__" if parts.len() >= 2 => {
            let base = &parts[0];
            let sub = parts[1..].join(", ");
            let pad = " ".repeat(base.len());
            format!("{base}\n{pad}{sub}\n")
        }
        "matrix" => {
            let rows: Vec<Vec<Value>> = args
                .iter()
                .filter_map(|a| match a {
                    Value::List(r) => Some(r.clone()),
                    _ => None,
                })
                .collect();
            format_matrix_2d(env, &rows)
        }
        "box" if !parts.is_empty() => {
            let body = &parts[0];
            let inner_w = body.len() + 2;
            let top = if parts.len() >= 2 {
                let lbl = &parts[1];
                let rem = inner_w.saturating_sub(lbl.len());
                format!("{lbl}{}", "\"".repeat(rem))
            } else {
                "\"".repeat(inner_w)
            };
            let bot = "\"".repeat(inner_w);
            format!("{top}\n\"{body}\"\n{bot}\n")
        }
        "?mlabel" if parts.len() == 2 => {
            let linel = env.get_linel();
            let lbl = format!("({})", parts[0]);
            let body = &parts[1];
            let center_col = linel.saturating_sub(body.len()) / 2;
            let spaces = center_col.saturating_sub(lbl.len()).max(1);
            format!("{lbl}{}{body}\n", " ".repeat(spaces))
        }
        _ => format!("{name}({})\n", parts.join(", ")),
    }
}
