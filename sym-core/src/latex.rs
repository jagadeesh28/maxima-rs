//! Precedence-aware LaTeX formatter for symbolic expressions.
//!
//! Converts [`Expr`] trees into clean, idiomatic LaTeX formulas with minimal,
//! mathematically necessary parentheses according to standard operator precedence:
//! - Precedence 1: Addition (`+`) and Subtraction (`-`)
//! - Precedence 2: Multiplication (`\cdot`)
//! - Precedence 3: Unary negation (`-`)
//! - Precedence 4: Exponentiation (`^`)
//! - Precedence 5: Fractions, functions, delimiters, and atoms

use crate::expr::Expr;
use num_traits::{One, Signed};
use std::collections::BTreeMap;

/// Operator precedence levels.
pub const PREC_NONE: u8 = 0;
pub const PREC_ADD_SUB: u8 = 1;
pub const PREC_MUL: u8 = 2;
pub const PREC_NEG: u8 = 3;
pub const PREC_POW: u8 = 4;
pub const PREC_ATOM: u8 = 5;

/// Convert an [`Expr`] AST into a precedence-aware LaTeX formatted string.
///
/// # Examples
/// ```
/// use sym_core::{to_latex, Expr};
///
/// let expr = Expr::add(Expr::var("x"), Expr::int(1));
/// assert_eq!(to_latex(&expr), "x + 1");
///
/// let prod = Expr::mul(Expr::add(Expr::var("x"), Expr::int(1)), Expr::var("y"));
/// assert_eq!(to_latex(&prod), r"\left( x + 1 \right) \cdot y");
///
/// let frac = Expr::div(Expr::add(Expr::var("x"), Expr::int(1)), Expr::int(2));
/// assert_eq!(to_latex(&frac), r"\frac{x + 1}{2}");
/// ```
pub fn to_latex(expr: &Expr) -> String {
    format_expr(expr, PREC_NONE, false)
}

/// Convert an [`Expr`] to LaTeX with custom symbol/function `texput` overrides.
pub fn to_latex_with_overrides(expr: &Expr, overrides: &BTreeMap<String, String>) -> String {
    if overrides.is_empty() {
        return to_latex(expr);
    }
    format_expr_with_overrides(expr, PREC_NONE, false, overrides)
}

fn format_expr_with_overrides(
    expr: &Expr,
    parent_prec: u8,
    is_right: bool,
    overrides: &BTreeMap<String, String>,
) -> String {
    match expr {
        Expr::Var(name) => overrides
            .get(name)
            .cloned()
            .unwrap_or_else(|| format_var_name(name)),
        Expr::Call(name, args) => {
            let head = overrides
                .get(name)
                .cloned()
                .unwrap_or_else(|| format!("\\operatorname{{{name}}}"));
            let rendered: Vec<String> = args
                .iter()
                .map(|a| format_expr_with_overrides(a, PREC_NONE, false, overrides))
                .collect();
            format!("{head}\\left({}\\right)", rendered.join(", "))
        }
        Expr::Add(a, b) => {
            let left = format_expr_with_overrides(a, PREC_ADD_SUB, false, overrides);
            let body = match b.as_ref() {
                Expr::Neg(inner) => format!(
                    "{left} - {}",
                    format_expr_with_overrides(inner, PREC_ADD_SUB, true, overrides)
                ),
                Expr::Const(r) if r.is_negative() => format!(
                    "{left} - {}",
                    format_expr_with_overrides(
                        &Expr::Const(-r.clone()),
                        PREC_ADD_SUB,
                        true,
                        overrides
                    )
                ),
                _ => format!(
                    "{left} + {}",
                    format_expr_with_overrides(b, PREC_ADD_SUB, true, overrides)
                ),
            };
            if parent_prec > PREC_ADD_SUB || (parent_prec == PREC_ADD_SUB && is_right) {
                format!("\\left( {body} \\right)")
            } else {
                body
            }
        }
        Expr::Sub(a, b) => {
            let left = format_expr_with_overrides(a, PREC_ADD_SUB, false, overrides);
            let right = format_expr_with_overrides(b, PREC_ADD_SUB + 1, true, overrides);
            let body = format!("{left} - {right}");
            if parent_prec > PREC_ADD_SUB || (parent_prec == PREC_ADD_SUB && is_right) {
                format!("\\left( {body} \\right)")
            } else {
                body
            }
        }
        Expr::Mul(a, b) => {
            let left = format_expr_with_overrides(a, PREC_MUL, false, overrides);
            let right = format_expr_with_overrides(b, PREC_MUL, true, overrides);
            let body = format!("{left} \\cdot {right}");
            if parent_prec >= PREC_POW {
                format!("\\left( {body} \\right)")
            } else {
                body
            }
        }
        Expr::Div(a, b) => {
            let num = format_expr_with_overrides(a, PREC_NONE, false, overrides);
            let den = format_expr_with_overrides(b, PREC_NONE, false, overrides);
            let frac = format!("\\frac{{{num}}}{{{den}}}");
            if parent_prec >= PREC_POW && !is_right {
                format!("\\left( {frac} \\right)")
            } else {
                frac
            }
        }
        Expr::Pow(a, b) => {
            let base = format_expr_with_overrides(a, PREC_POW, false, overrides);
            let exp = format_expr_with_overrides(b, PREC_NONE, false, overrides);
            let body = format!("{{{base}}}^{{{exp}}}");
            if parent_prec >= PREC_POW && !is_right {
                format!("\\left( {body} \\right)")
            } else {
                body
            }
        }
        Expr::Neg(a) => match a.as_ref() {
            Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Neg(_) => {
                format!(
                    "-\\left( {} \\right)",
                    format_expr_with_overrides(a, PREC_NONE, false, overrides)
                )
            }
            Expr::Div(n, d) => {
                let frac = format!(
                    "-\\frac{{{}}}{{{}}}",
                    format_expr_with_overrides(n, PREC_NONE, false, overrides),
                    format_expr_with_overrides(d, PREC_NONE, false, overrides)
                );
                if parent_prec >= PREC_POW && !is_right {
                    format!("\\left( {frac} \\right)")
                } else {
                    frac
                }
            }
            _ => {
                let body = format!(
                    "-{}",
                    format_expr_with_overrides(a, PREC_NEG, false, overrides)
                );
                if parent_prec >= PREC_POW || (parent_prec == PREC_MUL && is_right) {
                    format!("\\left( {body} \\right)")
                } else {
                    body
                }
            }
        },
        Expr::Sin(a) => format!(
            "\\sin\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Cos(a) => format!(
            "\\cos\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Tan(a) => format!(
            "\\tan\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Sinh(a) => format!(
            "\\sinh\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Cosh(a) => format!(
            "\\cosh\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Tanh(a) => format!(
            "\\tanh\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Asin(a) => format!(
            "\\arcsin\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Acos(a) => format!(
            "\\arccos\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Atan(a) => format!(
            "\\arctan\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Abs(a) => format!(
            "\\left| {} \\right|",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Exp(a) => format!(
            "e^{{{}}}",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Ln(a) => format!(
            "\\ln\\left( {} \\right)",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Sqrt(a) => format!(
            "\\sqrt{{{}}}",
            format_expr_with_overrides(a, PREC_NONE, false, overrides)
        ),
        Expr::Matrix(rows) => {
            let rendered_rows: Vec<String> = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|elem| format_expr_with_overrides(elem, PREC_NONE, false, overrides))
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect();
            format!(
                "\\begin{{pmatrix}} {} \\end{{pmatrix}}",
                rendered_rows.join(" \\\\ ")
            )
        }
        other => format_expr(other, parent_prec, is_right),
    }
}

/// Convert an [`Expr`] to Maxima `mactex.lisp`-style TeX (without `$$` delimiters).
pub fn to_mactex(expr: &Expr) -> String {
    let empty = BTreeMap::new();
    to_mactex_with_overrides(expr, &empty)
}

/// Convert an [`Expr`] to Maxima `mactex.lisp`-style TeX honoring `texput` overrides.
pub fn to_mactex_with_overrides(expr: &Expr, overrides: &BTreeMap<String, String>) -> String {
    format_mactex(expr, PREC_NONE, false, overrides)
}

/// Format a symbol name according to Maxima `mactex.lisp` (`tex-stripdollar`).
pub fn format_mactex_symbol(name: &str, overrides: &BTreeMap<String, String>) -> String {
    if let Some(custom) = overrides.get(name) {
        return custom.clone();
    }
    match name {
        "inf" | "$inf" => "\\infty".to_string(),
        "minf" | "$minf" => "-\\infty".to_string(),
        "infinity" => "\\infty".to_string(),
        "true" => "\\mathbf{true}".to_string(),
        "false" => "\\mathbf{false}".to_string(),
        "done" => "\\mathbf{done}".to_string(),
        "%pi" => "\\pi".to_string(),
        "%e" => "e".to_string(),
        "%i" => "i".to_string(),
        "%gamma" => "\\gamma".to_string(),
        "%phi" => "\\phi".to_string(),
        "gamma" => "\\gamma".to_string(),
        "Gamma" => "\\Gamma".to_string(),
        "Alpha" => "A".to_string(),
        "Beta" => "B".to_string(),
        "Epsilon" => "E".to_string(),
        "Zeta" => "Z".to_string(),
        "Eta" => "H".to_string(),
        "Iota" => "I".to_string(),
        "Kappa" => "K".to_string(),
        "Mu" => "M".to_string(),
        "Nu" => "N".to_string(),
        "Omicron" => "O".to_string(),
        "omicron" => "o".to_string(),
        "Rho" => "P".to_string(),
        "Tau" => "T".to_string(),
        "Chi" => "X".to_string(),
        _ => {
            if let Some(rest) = name
                .strip_prefix("_C")
                .filter(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))
            {
                return format!("C_{{{rest}}}");
            }
            if let Some(rest) = name.strip_prefix("%gamma")
                && !rest.is_empty()
                && rest
                    .trim_start_matches('_')
                    .chars()
                    .all(|c| c.is_ascii_digit())
            {
                let digits = rest.trim_start_matches('_');
                return format!("\\gamma_{{{digits}}}");
            }
            if let Some((base, sub)) = name.split_once('_')
                && !base.is_empty()
                && !sub.is_empty()
                && !base.starts_with("embedded")
                && sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                let sub_clean = sub.trim_start_matches('_');
                let base_tex = if is_greek(base) {
                    format!("\\{base}")
                } else if let Some(b) = base.strip_prefix('%') {
                    format!("\\%{b}")
                } else {
                    escape_latex(base)
                };
                if !sub_clean.is_empty() {
                    let parts: Vec<&str> = sub_clean.split('_').filter(|s| !s.is_empty()).collect();
                    let joined = parts.join(",");
                    return format!("{base_tex}_{{{joined}}}");
                }
            }
            if is_greek(name) {
                format!("\\{name}")
            } else {
                escape_latex(name)
            }
        }
    }
}

fn format_mactex_atom_or_group(s: &str) -> String {
    if s.chars().count() == 1 {
        s.to_string()
    } else {
        format!("{{{s}}}")
    }
}

fn format_mactex(
    expr: &Expr,
    parent_prec: u8,
    is_right: bool,
    overrides: &BTreeMap<String, String>,
) -> String {
    match expr {
        Expr::Var(name) => format_mactex_symbol(name, overrides),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(b) => b.to_latex(),
        Expr::Const(r) => {
            if r.denom().is_one() {
                let n = r.numer();
                if n.is_negative()
                    && (parent_prec >= PREC_POW || (parent_prec == PREC_MUL && is_right))
                {
                    format!("\\left({n}\\right)")
                } else {
                    format!("{n}")
                }
            } else if r.is_negative() {
                let s = format!("-\\frac{{{}}}{{{}}}", r.numer().abs(), r.denom());
                if parent_prec >= PREC_POW || (parent_prec == PREC_MUL && is_right) {
                    format!("\\left({s}\\right)")
                } else {
                    s
                }
            } else {
                format!("\\frac{{{}}}{{{}}}", r.numer(), r.denom())
            }
        }
        Expr::Pi => "\\pi".to_string(),
        Expr::E => "e".to_string(),
        #[cfg(feature = "complex")]
        Expr::I => "i".to_string(),
        Expr::Add(a, b) => {
            let left = format_mactex(a, PREC_ADD_SUB, false, overrides);
            let body = match b.as_ref() {
                Expr::Neg(inner) => format!(
                    "{left}-{}",
                    format_mactex(inner, PREC_ADD_SUB, true, overrides)
                ),
                Expr::Const(r) if r.is_negative() => format!(
                    "{left}-{}",
                    format_mactex(&Expr::Const(-r.clone()), PREC_ADD_SUB, true, overrides)
                ),
                _ => format!("{left}+{}", format_mactex(b, PREC_ADD_SUB, true, overrides)),
            };
            if parent_prec > PREC_ADD_SUB || (parent_prec == PREC_ADD_SUB && is_right) {
                format!("\\left({body}\\right)")
            } else {
                body
            }
        }
        Expr::Sub(a, b) => {
            let left = format_mactex(a, PREC_ADD_SUB, false, overrides);
            let right = format_mactex(b, PREC_ADD_SUB + 1, true, overrides);
            let body = format!("{left}-{right}");
            if parent_prec > PREC_ADD_SUB || (parent_prec == PREC_ADD_SUB && is_right) {
                format!("\\left({body}\\right)")
            } else {
                body
            }
        }
        Expr::Mul(a, b) => {
            let left = format_mactex(a, PREC_MUL, false, overrides);
            let right = format_mactex(b, PREC_MUL, true, overrides);
            let sep = "\\,";
            let body = format!("{left}{sep}{right}");
            if parent_prec >= PREC_POW {
                format!("\\left({body}\\right)")
            } else {
                body
            }
        }
        Expr::Div(a, b) => {
            let num = format_mactex(a, PREC_NONE, false, overrides);
            let den = format_mactex(b, PREC_NONE, false, overrides);
            format!("\\frac{{{num}}}{{{den}}}")
        }
        Expr::Pow(a, b) => {
            let base = format_mactex(a, PREC_POW, false, overrides);
            let exp = format_mactex(b, PREC_NONE, false, overrides);
            format!("{base}^{}", format_mactex_atom_or_group(&exp))
        }
        Expr::Neg(a) => match a.as_ref() {
            Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Neg(_) => {
                format!(
                    "-\\left({}\\right)",
                    format_mactex(a, PREC_NONE, false, overrides)
                )
            }
            Expr::Div(n, d) => format!(
                "-\\frac{{{}}}{{{}}}",
                format_mactex(n, PREC_NONE, false, overrides),
                format_mactex(d, PREC_NONE, false, overrides)
            ),
            _ => format!("-{}", format_mactex(a, PREC_NEG, false, overrides)),
        },
        Expr::Sin(a) => format!("\\sin {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Cos(a) => format!("\\cos {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Tan(a) => format!("\\tan {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Sinh(a) => format!("\\sinh {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Cosh(a) => format!("\\cosh {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Tanh(a) => format!("\\tanh {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Asin(a) => format!("\\arcsin {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Acos(a) => format!("\\arccos {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Atan(a) => format!("\\arctan {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Abs(a) => format!(
            "\\left|{}\\right|",
            format_mactex(a, PREC_NONE, false, overrides)
        ),
        Expr::Atan2(y, x) => format!(
            "\\mathrm{{atan2}}\\left({}, {}\\right)",
            format_mactex(y, PREC_NONE, false, overrides),
            format_mactex(x, PREC_NONE, false, overrides)
        ),
        Expr::Exp(a) => format!(
            "e^{}",
            format_mactex_atom_or_group(&format_mactex(a, PREC_NONE, false, overrides))
        ),
        Expr::Ln(a) => format!("\\log {}", format_mactex(a, PREC_MUL, false, overrides)),
        Expr::Sqrt(a) => format!(
            "\\sqrt{{{}}}",
            format_mactex(a, PREC_NONE, false, overrides)
        ),
        Expr::Factorial(a) => format!("{}!", format_mactex(a, PREC_POW, false, overrides)),
        Expr::Derivative(body, var) => format!(
            "\\frac{{d}}{{d{}}}{{{}}}",
            format_mactex(var, PREC_NONE, false, overrides),
            format_mactex(body, PREC_NONE, false, overrides)
        ),
        Expr::Integral(body, var) => format!(
            "\\int {{{}\\;d{}}}",
            format_mactex(body, PREC_NONE, false, overrides),
            format_mactex(var, PREC_NONE, false, overrides)
        ),
        Expr::Sum(body, var, low, high) => format!(
            "\\sum_{{{}={}}}^{{{}}}{{{}}}",
            format_mactex(var, PREC_NONE, false, overrides),
            format_mactex(low, PREC_NONE, false, overrides),
            format_mactex(high, PREC_NONE, false, overrides),
            format_mactex(body, PREC_NONE, false, overrides)
        ),
        Expr::Matrix(rows) => {
            let rendered_rows: Vec<String> = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|elem| format_mactex(elem, PREC_NONE, false, overrides))
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect();
            format!(
                "\\begin{{pmatrix}}{}\\end{{pmatrix}}",
                rendered_rows.join(" \\\\ ")
            )
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => kind.to_latex(args),
        Expr::Call(name, args) => {
            if let Some(custom) = overrides.get(name) {
                let rendered: Vec<String> = args
                    .iter()
                    .map(|a| format_mactex(a, PREC_NONE, false, overrides))
                    .collect();
                return format!("{custom}\\left({}\\right)", rendered.join(", "));
            }
            match (name.as_str(), args.as_slice()) {
                ("conjugate", [x]) => format!(
                    "\\overline{{{}}}",
                    format_mactex(x, PREC_NONE, false, overrides)
                ),
                ("integrate", [f, x]) => format!(
                    "\\int {{{}\\;d{}}}",
                    format_mactex(f, PREC_NONE, false, overrides),
                    format_mactex(x, PREC_NONE, false, overrides)
                ),
                ("integrate", [f, x, a, b]) => format!(
                    "\\int_{{{}}}^{{{}}}{{{}\\;d{}}}",
                    format_mactex(a, PREC_NONE, false, overrides),
                    format_mactex(b, PREC_NONE, false, overrides),
                    format_mactex(f, PREC_NONE, false, overrides),
                    format_mactex(x, PREC_NONE, false, overrides)
                ),
                ("limit", [f, x, a]) => format!(
                    "\\lim_{{{}\\rightarrow {}}}{{{}}}",
                    format_mactex(x, PREC_NONE, false, overrides),
                    format_mactex(a, PREC_NONE, false, overrides),
                    format_mactex(f, PREC_NONE, false, overrides)
                ),
                ("diff", [f, x]) => format!(
                    "\\frac{{d}}{{d{}}}{{{}}}",
                    format_mactex(x, PREC_NONE, false, overrides),
                    format_mactex(f, PREC_NONE, false, overrides)
                ),
                ("diff", [f, x, n]) => format!(
                    "\\frac{{d^{{{}}}}}{{d{}^{{{}}}}}{{{}}}",
                    format_mactex(n, PREC_NONE, false, overrides),
                    format_mactex(x, PREC_NONE, false, overrides),
                    format_mactex(n, PREC_NONE, false, overrides),
                    format_mactex(f, PREC_NONE, false, overrides)
                ),
                ("sum", [f, i, a, b]) => format!(
                    "\\sum_{{{}={}}}^{{{}}}{{{}}}",
                    format_mactex(i, PREC_NONE, false, overrides),
                    format_mactex(a, PREC_NONE, false, overrides),
                    format_mactex(b, PREC_NONE, false, overrides),
                    format_mactex(f, PREC_NONE, false, overrides)
                ),
                ("product", [f, i, a, b]) => format!(
                    "\\prod_{{{}={}}}^{{{}}}{{{}}}",
                    format_mactex(i, PREC_NONE, false, overrides),
                    format_mactex(a, PREC_NONE, false, overrides),
                    format_mactex(b, PREC_NONE, false, overrides),
                    format_mactex(f, PREC_NONE, false, overrides)
                ),
                ("binomial", [n, k]) => format!(
                    "{{{n_tex} \\choose {k_tex}}}",
                    n_tex = format_mactex(n, PREC_NONE, false, overrides),
                    k_tex = format_mactex(k, PREC_NONE, false, overrides),
                ),
                ("gamma", [z]) => format!(
                    "\\Gamma\\left({}\\right)",
                    format_mactex(z, PREC_NONE, false, overrides)
                ),
                ("log", [z]) => format!("\\log {}", format_mactex(z, PREC_MUL, false, overrides)),
                ("realpart", [z]) => format!(
                    "\\mathrm{{Re}}\\left({}\\right)",
                    format_mactex(z, PREC_NONE, false, overrides)
                ),
                ("imagpart", [z]) => format!(
                    "\\mathrm{{Im}}\\left({}\\right)",
                    format_mactex(z, PREC_NONE, false, overrides)
                ),
                _ => {
                    let rendered: Vec<String> = args
                        .iter()
                        .map(|a| format_mactex(a, PREC_NONE, false, overrides))
                        .collect();
                    format!(
                        "\\mathrm{{{}}}\\left({}\\right)",
                        escape_latex(name),
                        rendered.join(", ")
                    )
                }
            }
        }
        Expr::Tensor(name, indices) => format_expr(
            &Expr::Tensor(name.clone(), indices.clone()),
            parent_prec,
            is_right,
        ),
    }
}

/// Recursively formats an [`Expr`] considering parent operator precedence and associativity.
fn format_expr(expr: &Expr, parent_prec: u8, is_right: bool) -> String {
    match expr {
        Expr::Var(name) => format_var_name(name),

        #[cfg(feature = "bfloat")]
        Expr::Bfloat(b) => {
            let s = b.to_latex();
            let needs_parens = (s.starts_with('-')
                && (parent_prec >= PREC_POW
                    || parent_prec == PREC_NEG
                    || (parent_prec == PREC_MUL && is_right)))
                || (s.contains("\\times") && parent_prec >= PREC_POW);
            if needs_parens {
                format!("\\left( {s} \\right)")
            } else {
                s
            }
        }

        Expr::Const(r) => {
            if r.denom().is_one() {
                let n = r.numer();
                if n.is_negative() {
                    let s = format!("{n}");
                    if parent_prec >= PREC_POW || (parent_prec == PREC_MUL && is_right) {
                        format!("\\left( {s} \\right)")
                    } else {
                        s
                    }
                } else {
                    format!("{n}")
                }
            } else if r.is_negative() {
                let s = format!("-\\frac{{{}}}{{{}}}", r.numer().abs(), r.denom());
                if parent_prec >= PREC_POW || (parent_prec == PREC_MUL && is_right) {
                    format!("\\left( {s} \\right)")
                } else {
                    s
                }
            } else {
                let s = format!("\\frac{{{}}}{{{}}}", r.numer(), r.denom());
                if parent_prec >= PREC_POW && !is_right {
                    format!("\\left( {s} \\right)")
                } else {
                    s
                }
            }
        }

        Expr::Pi => "\\pi".to_string(),
        Expr::E => "e".to_string(),
        #[cfg(feature = "complex")]
        Expr::I => "i".to_string(),

        Expr::Tensor(name, indices) => {
            let base = format_var_name(name);
            let mut s = base;
            for idx in indices {
                let idx_str = format_var_name(&idx.name);
                match idx.idx_type {
                    crate::tensor::IndexType::Covariant => s.push_str(&format!("_{{{idx_str}}}")),
                    crate::tensor::IndexType::Contravariant => {
                        s.push_str(&format!("^{{{idx_str}}}"))
                    }
                }
            }
            s
        }

        Expr::Add(a, b) => {
            let left = format_expr(a, PREC_ADD_SUB, false);
            let body = match b.as_ref() {
                Expr::Neg(inner) => {
                    let right = format_expr(inner, PREC_ADD_SUB, true);
                    format!("{left} - {right}")
                }
                Expr::Const(r) if r.is_negative() => {
                    let pos_r = -r.clone();
                    let right = format_expr(&Expr::Const(pos_r), PREC_ADD_SUB, true);
                    format!("{left} - {right}")
                }
                _ => {
                    let right = format_expr(b, PREC_ADD_SUB, true);
                    format!("{left} + {right}")
                }
            };
            if parent_prec > PREC_ADD_SUB || (parent_prec == PREC_ADD_SUB && is_right) {
                format!("\\left( {body} \\right)")
            } else {
                body
            }
        }

        Expr::Sub(a, b) => {
            let left = format_expr(a, PREC_ADD_SUB, false);
            // In subtraction, right child with prec <= PREC_ADD_SUB needs parentheses: a - (b + c)
            let right = format_expr(b, PREC_ADD_SUB + 1, true);
            let body = format!("{left} - {right}");
            if parent_prec > PREC_ADD_SUB || (parent_prec == PREC_ADD_SUB && is_right) {
                format!("\\left( {body} \\right)")
            } else {
                body
            }
        }

        Expr::Mul(a, b) => {
            let left = format_expr(a, PREC_MUL, false);
            let right = format_expr(b, PREC_MUL, true);
            let body = format!("{left} \\cdot {right}");
            if parent_prec >= PREC_POW {
                format!("\\left( {body} \\right)")
            } else {
                body
            }
        }

        Expr::Div(a, b) => {
            let num = format_expr(a, PREC_NONE, false);
            let den = format_expr(b, PREC_NONE, false);
            let frac = format!("\\frac{{{num}}}{{{den}}}");
            if parent_prec >= PREC_POW && !is_right {
                format!("\\left( {frac} \\right)")
            } else {
                frac
            }
        }

        Expr::Pow(a, b) => {
            let base = format_expr(a, PREC_POW, false);
            let exp = format_expr(b, PREC_NONE, false);
            let body = format!("{{{base}}}^{{{exp}}}");
            if parent_prec >= PREC_POW && !is_right {
                format!("\\left( {body} \\right)")
            } else {
                body
            }
        }

        Expr::Neg(a) => match a.as_ref() {
            Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Neg(_) => {
                let inner = format_expr(a, PREC_NONE, false);
                format!("-\\left( {inner} \\right)")
            }
            Expr::Div(n, d) => {
                let num = format_expr(n, PREC_NONE, false);
                let den = format_expr(d, PREC_NONE, false);
                let frac = format!("-\\frac{{{num}}}{{{den}}}");
                if parent_prec >= PREC_POW && !is_right {
                    format!("\\left( {frac} \\right)")
                } else {
                    frac
                }
            }
            _ => {
                let inner = format_expr(a, PREC_NEG, false);
                let body = format!("-{inner}");
                if parent_prec >= PREC_POW || (parent_prec == PREC_MUL && is_right) {
                    format!("\\left( {body} \\right)")
                } else {
                    body
                }
            }
        },

        Expr::Sin(a) => format!("\\sin\\left( {} \\right)", format_expr(a, PREC_NONE, false)),
        Expr::Cos(a) => format!("\\cos\\left( {} \\right)", format_expr(a, PREC_NONE, false)),
        Expr::Tan(a) => format!("\\tan\\left( {} \\right)", format_expr(a, PREC_NONE, false)),
        Expr::Sinh(a) => format!(
            "\\sinh\\left( {} \\right)",
            format_expr(a, PREC_NONE, false)
        ),
        Expr::Cosh(a) => format!(
            "\\cosh\\left( {} \\right)",
            format_expr(a, PREC_NONE, false)
        ),
        Expr::Tanh(a) => format!(
            "\\tanh\\left( {} \\right)",
            format_expr(a, PREC_NONE, false)
        ),
        Expr::Asin(a) => format!(
            "\\arcsin\\left( {} \\right)",
            format_expr(a, PREC_NONE, false)
        ),
        Expr::Acos(a) => format!(
            "\\arccos\\left( {} \\right)",
            format_expr(a, PREC_NONE, false)
        ),
        Expr::Atan(a) => format!(
            "\\arctan\\left( {} \\right)",
            format_expr(a, PREC_NONE, false)
        ),
        Expr::Abs(a) => format!("\\left| {} \\right|", format_expr(a, PREC_NONE, false)),
        Expr::Atan2(y, x) => format!(
            "\\operatorname{{atan2}}\\left( {}, {} \\right)",
            format_expr(y, PREC_NONE, false),
            format_expr(x, PREC_NONE, false)
        ),

        Expr::Exp(a) => format!("e^{{{}}}", format_expr(a, PREC_NONE, false)),
        Expr::Ln(a) => format!("\\ln\\left( {} \\right)", format_expr(a, PREC_NONE, false)),
        Expr::Sqrt(a) => format!("\\sqrt{{{}}}", format_expr(a, PREC_NONE, false)),

        Expr::Factorial(a) => {
            let inner = match a.as_ref() {
                #[cfg(feature = "complex")]
                Expr::I => format_expr(a, PREC_ATOM, false),
                Expr::Var(_) | Expr::Pi | Expr::E => format_expr(a, PREC_ATOM, false),
                Expr::Const(r) if r.denom().is_one() && !r.is_negative() => {
                    format_expr(a, PREC_ATOM, false)
                }
                _ => format!("\\left( {} \\right)", format_expr(a, PREC_NONE, false)),
            };
            format!("{inner}!")
        }

        Expr::Derivative(body, var) => {
            if let Expr::Var(_) = body.as_ref() {
                format!(
                    "\\frac{{d {}}}{{d {}}}",
                    format_expr(body, PREC_NONE, false),
                    format_expr(var, PREC_NONE, false)
                )
            } else {
                format!(
                    "\\frac{{d}}{{d {}}} \\left( {} \\right)",
                    format_expr(var, PREC_NONE, false),
                    format_expr(body, PREC_NONE, false)
                )
            }
        }

        Expr::Integral(body, var) => {
            let body_str = match body.as_ref() {
                Expr::Add(_, _) | Expr::Sub(_, _) => {
                    format!("\\left( {} \\right)", format_expr(body, PREC_NONE, false))
                }
                _ => format_expr(body, PREC_NONE, false),
            };
            format!(
                "\\int {} \\, d{}",
                body_str,
                format_expr(var, PREC_NONE, false)
            )
        }

        Expr::Sum(body, var, low, high) => {
            let body_str = match body.as_ref() {
                Expr::Add(_, _) | Expr::Sub(_, _) => {
                    format!("\\left( {} \\right)", format_expr(body, PREC_NONE, false))
                }
                _ => format_expr(body, PREC_NONE, false),
            };
            format!(
                "\\sum_{{{}={}}}^{{{}}} {}",
                format_expr(var, PREC_NONE, false),
                format_expr(low, PREC_NONE, false),
                format_expr(high, PREC_NONE, false),
                body_str
            )
        }

        Expr::Matrix(rows) => {
            let rendered_rows: Vec<String> = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|elem| format_expr(elem, PREC_NONE, false))
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect();
            format!(
                "\\begin{{pmatrix}} {} \\end{{pmatrix}}",
                rendered_rows.join(" \\\\ ")
            )
        }

        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => kind.to_latex(args),
        Expr::Call(name, args) => {
            let rendered_args: Vec<String> = args
                .iter()
                .map(|a| format_expr(a, PREC_NONE, false))
                .collect();
            format!(
                "\\operatorname{{{name}}}\\left({}\\right)",
                rendered_args.join(", ")
            )
        }
    }
}

/// Checks whether an identifier is a standard Greek symbol name.
fn is_greek(name: &str) -> bool {
    matches!(
        name,
        "alpha"
            | "beta"
            | "gamma"
            | "delta"
            | "epsilon"
            | "zeta"
            | "eta"
            | "theta"
            | "iota"
            | "kappa"
            | "lambda"
            | "mu"
            | "nu"
            | "xi"
            | "pi"
            | "rho"
            | "sigma"
            | "tau"
            | "upsilon"
            | "phi"
            | "chi"
            | "psi"
            | "omega"
            | "Gamma"
            | "Delta"
            | "Theta"
            | "Lambda"
            | "Xi"
            | "Pi"
            | "Sigma"
            | "Upsilon"
            | "Phi"
            | "Psi"
            | "Omega"
            | "varepsilon"
            | "vartheta"
            | "varpi"
            | "varrho"
            | "varsigma"
            | "varphi"
    )
}

/// Formats a variable or identifier name into clean LaTeX.
///
/// Handles Greek symbols (`alpha` -> `\alpha`), solver constants (`_C1` -> `C_{1}`),
/// and subscripts (`x_0` -> `x_{0}`, `theta_1` -> `\theta_{1}`).
pub fn format_var_name(name: &str) -> String {
    if let Some(rest) = name
        .strip_prefix("_C")
        .filter(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))
    {
        return format!("C_{{{rest}}}");
    }
    if let Some(rest) = name
        .strip_prefix("_c")
        .filter(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))
    {
        return format!("c_{{{rest}}}");
    }
    if let Some((base, sub)) = name.split_once('_') {
        let base_fmt = if is_greek(base) {
            format!("\\{base}")
        } else {
            escape_latex(base)
        };
        let sub_fmt = if is_greek(sub) {
            format!("\\{sub}")
        } else {
            escape_latex(sub)
        };
        return format!("{base_fmt}_{{{sub_fmt}}}");
    }
    if is_greek(name) {
        format!("\\{name}")
    } else {
        escape_latex(name)
    }
}

/// Escapes LaTeX special characters if needed.
fn escape_latex(s: &str) -> String {
    s.replace('\\', "\\backslash ")
        .replace('#', "\\#")
        .replace('$', "\\$")
        .replace('%', "\\%")
        .replace('&', "\\&")
        .replace('_', "\\_")
        .replace('^', "\\^{}")
        .replace('{', "\\{")
        .replace('}', "\\}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_precedence_arithmetic() {
        // x + 1
        let e1 = Expr::add(Expr::var("x"), Expr::int(1));
        assert_eq!(to_latex(&e1), "x + 1");

        // (x + 1) * y
        let e2 = Expr::mul(e1.clone(), Expr::var("y"));
        assert_eq!(to_latex(&e2), r"\left( x + 1 \right) \cdot y");

        // x * y + z
        let e3 = Expr::add(Expr::mul(Expr::var("x"), Expr::var("y")), Expr::var("z"));
        assert_eq!(to_latex(&e3), r"x \cdot y + z");

        // x - (y + z)
        let e4 = Expr::sub(Expr::var("x"), Expr::add(Expr::var("y"), Expr::var("z")));
        assert_eq!(to_latex(&e4), r"x - \left( y + z \right)");

        // x - (y - z)
        let e5 = Expr::sub(Expr::var("x"), Expr::sub(Expr::var("y"), Expr::var("z")));
        assert_eq!(to_latex(&e5), r"x - \left( y - z \right)");
    }

    #[test]
    fn test_powers_and_fractions() {
        // (x + 1)^2
        let p1 = Expr::pow(Expr::add(Expr::var("x"), Expr::int(1)), Expr::int(2));
        assert_eq!(to_latex(&p1), r"{\left( x + 1 \right)}^{2}");

        // (x * y)^2
        let p2 = Expr::pow(Expr::mul(Expr::var("x"), Expr::var("y")), Expr::int(2));
        assert_eq!(to_latex(&p2), r"{\left( x \cdot y \right)}^{2}");

        // (1/2)^2
        let p3 = Expr::pow(Expr::frac(1, 2), Expr::int(2));
        assert_eq!(to_latex(&p3), r"{\left( \frac{1}{2} \right)}^{2}");

        // Fraction: (x + 1) / (y - 1)
        let f1 = Expr::div(
            Expr::add(Expr::var("x"), Expr::int(1)),
            Expr::sub(Expr::var("y"), Expr::int(1)),
        );
        assert_eq!(to_latex(&f1), r"\frac{x + 1}{y - 1}");
    }

    #[test]
    fn test_greek_and_subscripts() {
        assert_eq!(to_latex(&Expr::var("alpha")), r"\alpha");
        assert_eq!(to_latex(&Expr::var("theta_1")), r"\theta_{1}");
        assert_eq!(to_latex(&Expr::var("_C1")), r"C_{1}");
        assert_eq!(to_latex(&Expr::var("_C2")), r"C_{2}");
        assert_eq!(to_latex(&Expr::var("x_0")), r"x_{0}");
    }

    #[test]
    fn test_matrix_and_sum() {
        let mat = Expr::Matrix(vec![
            vec![Expr::int(1), Expr::var("x")],
            vec![Expr::var("y"), Expr::int(2)],
        ]);
        assert_eq!(
            to_latex(&mat),
            r"\begin{pmatrix} 1 & x \\ y & 2 \end{pmatrix}"
        );

        let summ = Expr::Sum(
            Box::new(Expr::var("i")),
            Box::new(Expr::var("i")),
            Box::new(Expr::int(1)),
            Box::new(Expr::var("n")),
        );
        assert_eq!(to_latex(&summ), r"\sum_{i=1}^{n} i");

        let summ_compound = Expr::Sum(
            Box::new(Expr::add(Expr::var("i"), Expr::int(1))),
            Box::new(Expr::var("i")),
            Box::new(Expr::int(1)),
            Box::new(Expr::var("n")),
        );
        assert_eq!(
            to_latex(&summ_compound),
            r"\sum_{i=1}^{n} \left( i + 1 \right)"
        );
    }
}
