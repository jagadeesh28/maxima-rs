//! Maxima 2D ASCII display formatter (`displa.lisp` / `printf(false, "~m", e)`).
//!
//! Covers SF bug #4287 (empty-line space preservation), nounified operators
//! (`rtest3.mac` lines 772–922), bfloat display (`fpprintprec`/`bftrunc`),
//! matrices, boxes, subscripts, and `?mlabel`.

use crate::eval::env::Env;
use crate::eval::value::{BoolOp, Value};
use crate::expr::Expr;

/// Render `val` as Maxima 2D ASCII display text with trailing newline (`~m`).
pub fn format_2d(env: &Env, val: &Value) -> String {
    let mut s = format_2d_inner(env, val);
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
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
