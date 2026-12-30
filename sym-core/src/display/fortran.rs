//! Fortran 77 fixed-form code emitter mirroring Maxima `src/fortra.lisp`.

use num_traits::{One, Signed};

use crate::expr::Expr;

const PREC_NONE: u8 = 0;
const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_NEG: u8 = 3;
const PREC_POW: u8 = 4;

/// Format an [`Expr`] as fixed-form Fortran 77 lines (6-space indent, column-72 wrapping).
pub fn to_fortran(expr: &Expr, indent: usize) -> String {
    to_fortran_with_options(expr, indent, true)
}

/// Format an [`Expr`] as fixed-form Fortran 77 with configurable `fortfloat` (`D0` suffixes).
pub fn to_fortran_with_options(expr: &Expr, indent: usize, fortfloat: bool) -> String {
    let base_indent = if indent == 0 { 6 } else { indent };
    match expr {
        Expr::Matrix(rows) => {
            let mut out = String::new();
            for (i, row) in rows.iter().enumerate() {
                for (j, cell) in row.iter().enumerate() {
                    let rhs = format_fortran(cell, PREC_NONE, false, fortfloat);
                    let stmt = format!("M({}, {}) = {rhs}", i + 1, j + 1);
                    out.push_str(&wrap_fortran_line(&stmt, base_indent));
                    out.push('\n');
                }
            }
            out
        }
        Expr::Call(name, args) if (name == "eq" || name == "=") && args.len() == 2 => {
            let lhs = format_fortran(&args[0], PREC_NONE, false, fortfloat);
            let rhs = format_fortran(&args[1], PREC_NONE, false, fortfloat);
            format!(
                "{}\n",
                wrap_fortran_line(&format!("{lhs} = {rhs}"), base_indent)
            )
        }
        _ => {
            let body = format_fortran(expr, PREC_NONE, false, fortfloat);
            format!("{}\n", wrap_fortran_line(&body, base_indent))
        }
    }
}

/// Wrap a Fortran statement to column 72 using column-6 `+` continuation lines.
fn wrap_fortran_line(stmt: &str, indent: usize) -> String {
    const MAX_COL: usize = 72;
    let first_pad = " ".repeat(indent);
    if indent + stmt.len() <= MAX_COL {
        return format!("{first_pad}{stmt}");
    }
    let cont_pad = "     +   ";
    let mut lines = Vec::new();
    let mut remaining = stmt;
    let mut first = true;
    while !remaining.is_empty() {
        let prefix = if first { first_pad.as_str() } else { cont_pad };
        let avail = MAX_COL.saturating_sub(prefix.len()).max(16);
        if remaining.len() <= avail {
            lines.push(format!("{prefix}{remaining}"));
            break;
        }
        let mut split_max = avail.min(remaining.len());
        while split_max > 0 && !remaining.is_char_boundary(split_max) {
            split_max -= 1;
        }
        let slice = &remaining[..split_max];
        let break_at = slice
            .rfind(['+', '-', '*', ' ', ','])
            .filter(|&idx| idx > 8)
            .map_or(split_max, |idx| idx + 1);
        let (head, tail) = remaining.split_at(break_at);
        lines.push(format!("{prefix}{head}"));
        remaining = tail.trim_start();
        first = false;
    }
    lines.join("\n")
}

fn format_fortran(expr: &Expr, parent_prec: u8, is_right: bool, fortfloat: bool) -> String {
    if crate::cancel::is_cancelled() {
        return "0".to_string();
    }
    match expr {
        Expr::Var(name) => name.clone(),
        Expr::Pi => "3.141592653589793D0".to_string(),
        Expr::E => "2.718281828459045D0".to_string(),
        #[cfg(feature = "complex")]
        Expr::I => "(0.0D0, 1.0D0)".to_string(),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(bf) => format_f64_fortran(bf.to_f64()),
        Expr::Const(r) => {
            if r.denom().is_one() {
                if fortfloat {
                    format!("{}.0D0", r.numer())
                } else {
                    r.numer().to_string()
                }
            } else {
                let s = if fortfloat {
                    format!("{}.0D0/{}.0D0", r.numer(), r.denom())
                } else {
                    format!("({}.0D0/{}.0D0)", r.numer(), r.denom())
                };
                if parent_prec >= PREC_MUL {
                    format!("({s})")
                } else {
                    s
                }
            }
        }
        Expr::Add(a, b) => {
            let left = format_fortran(a, PREC_ADD, false, fortfloat);
            let body = match b.as_ref() {
                Expr::Neg(inner) => format!(
                    "{left} - {}",
                    format_fortran(inner, PREC_ADD, true, fortfloat)
                ),
                Expr::Const(r) if r.is_negative() => format!(
                    "{left} - {}",
                    format_fortran(&Expr::Const(-r.clone()), PREC_ADD, true, fortfloat)
                ),
                _ => format!("{left} + {}", format_fortran(b, PREC_ADD, true, fortfloat)),
            };
            if parent_prec > PREC_ADD || (parent_prec == PREC_ADD && is_right) {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Sub(a, b) => {
            let left = format_fortran(a, PREC_ADD, false, fortfloat);
            let right = format_fortran(b, PREC_ADD + 1, true, fortfloat);
            let body = format!("{left} - {right}");
            if parent_prec > PREC_ADD || (parent_prec == PREC_ADD && is_right) {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Mul(a, b) => {
            let left = format_fortran(a, PREC_MUL, false, fortfloat);
            let right = format_fortran(b, PREC_MUL, true, fortfloat);
            let body = format!("{left}*{right}");
            if parent_prec >= PREC_POW {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Div(a, b) => {
            let left = format_fortran(a, PREC_MUL, false, fortfloat);
            let right = format_fortran(b, PREC_MUL + 1, true, fortfloat);
            let body = format!("{left}/{right}");
            if parent_prec >= PREC_POW {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Pow(a, b) => {
            let left = format_fortran(a, PREC_POW, false, fortfloat);
            let right = format_fortran(b, PREC_POW, true, fortfloat);
            let body = format!("{left}**{right}");
            if parent_prec >= PREC_POW && !is_right {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Neg(a) => {
            let inner = match a.as_ref() {
                Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Neg(_) => {
                    format!("({})", format_fortran(a, PREC_NONE, false, fortfloat))
                }
                _ => format_fortran(a, PREC_NEG, false, fortfloat),
            };
            let body = format!("-{inner}");
            if parent_prec >= PREC_POW {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Sin(a) => format!("sin({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Cos(a) => format!("cos({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Tan(a) => format!("tan({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Sinh(a) => format!("sinh({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Cosh(a) => format!("cosh({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Tanh(a) => format!("tanh({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Asin(a) => format!("asin({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Acos(a) => format!("acos({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Atan(a) => format!("atan({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Abs(a) => format!("abs({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Exp(a) => format!("exp({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Ln(a) => format!("log({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Sqrt(a) => format!("sqrt({})", format_fortran(a, PREC_NONE, false, fortfloat)),
        Expr::Atan2(y, x) => format!(
            "atan2({}, {})",
            format_fortran(y, PREC_NONE, false, fortfloat),
            format_fortran(x, PREC_NONE, false, fortfloat)
        ),
        Expr::Factorial(a) => format!(
            "gamma({} + 1.0D0)",
            format_fortran(a, PREC_NONE, false, fortfloat)
        ),
        Expr::Call(name, args) => {
            let f_name = name.as_str();
            let inner: Vec<String> = args
                .iter()
                .map(|a| format_fortran(a, PREC_NONE, false, fortfloat))
                .collect();
            format!("{f_name}({})", inner.join(", "))
        }
        other => crate::display::grind::to_grind(other),
    }
}

#[cfg(feature = "bfloat")]
fn format_f64_fortran(v: f64) -> String {
    let s = format!("{v:e}");
    s.replace('e', "D")
}
