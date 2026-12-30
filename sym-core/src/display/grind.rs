//! Canonical, re-parseable 1D Maxima printer mirroring `src/grind.lisp`.

use num_traits::{One, Signed};

use crate::expr::Expr;

const PREC_NONE: u8 = 0;
const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_NEG: u8 = 3;
const PREC_POW: u8 = 4;

/// Format an [`Expr`] as compact, canonical, re-parseable Maxima 1D syntax.
pub fn to_grind(expr: &Expr) -> String {
    format_grind(expr, PREC_NONE, false)
}

fn format_grind(expr: &Expr, parent_prec: u8, is_right: bool) -> String {
    if crate::cancel::is_cancelled() {
        return "0".to_string();
    }
    match expr {
        Expr::Var(name) => name.clone(),
        Expr::Pi => "%pi".to_string(),
        Expr::E => "%e".to_string(),
        #[cfg(feature = "complex")]
        Expr::I => "%i".to_string(),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(bf) => bf.to_maxima_string(),
        Expr::Const(r) => {
            if r.denom().is_one() {
                let s = r.numer().to_string();
                if r.is_negative()
                    && (parent_prec >= PREC_POW || (parent_prec == PREC_MUL && is_right))
                {
                    format!("({s})")
                } else {
                    s
                }
            } else {
                let s = if r.is_negative() {
                    format!("-{}/{}", r.numer().abs(), r.denom())
                } else {
                    format!("{}/{}", r.numer(), r.denom())
                };
                if parent_prec >= PREC_MUL {
                    format!("({s})")
                } else {
                    s
                }
            }
        }
        Expr::Add(a, b) => {
            let left = format_grind(a, PREC_ADD, false);
            let body = match b.as_ref() {
                Expr::Neg(inner) => format!("{left}-{}", format_grind(inner, PREC_ADD, true)),
                Expr::Const(r) if r.is_negative() => {
                    format!(
                        "{left}-{}",
                        format_grind(&Expr::Const(-r.clone()), PREC_ADD, true)
                    )
                }
                _ => format!("{left}+{}", format_grind(b, PREC_ADD, true)),
            };
            if parent_prec > PREC_ADD || (parent_prec == PREC_ADD && is_right) {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Sub(a, b) => {
            let left = format_grind(a, PREC_ADD, false);
            let right = format_grind(b, PREC_ADD + 1, true);
            let body = format!("{left}-{right}");
            if parent_prec > PREC_ADD || (parent_prec == PREC_ADD && is_right) {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Mul(a, b) => {
            let left = format_grind(a, PREC_MUL, false);
            let right = format_grind(b, PREC_MUL, true);
            let body = format!("{left}*{right}");
            if parent_prec >= PREC_POW
                || (parent_prec == PREC_MUL && is_right && matches!(a.as_ref(), Expr::Div(_, _)))
            {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Div(a, b) => {
            let left = format_grind(a, PREC_MUL, false);
            let right = format_grind(b, PREC_MUL + 1, true);
            let body = format!("{left}/{right}");
            if parent_prec >= PREC_POW {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Pow(a, b) => {
            let left = format_grind(a, PREC_POW, false);
            let right = format_grind(b, PREC_POW, true);
            let body = format!("{left}^{right}");
            if parent_prec >= PREC_POW && !is_right {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Neg(a) => {
            let inner = match a.as_ref() {
                Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Neg(_) => {
                    format!("({})", format_grind(a, PREC_NONE, false))
                }
                Expr::Div(_, _) => format!("({})", format_grind(a, PREC_NONE, false)),
                _ => format_grind(a, PREC_NEG, false),
            };
            let body = format!("-{inner}");
            if parent_prec >= PREC_POW {
                format!("({body})")
            } else {
                body
            }
        }
        Expr::Sin(a) => format!("sin({})", format_grind(a, PREC_NONE, false)),
        Expr::Cos(a) => format!("cos({})", format_grind(a, PREC_NONE, false)),
        Expr::Tan(a) => format!("tan({})", format_grind(a, PREC_NONE, false)),
        Expr::Sinh(a) => format!("sinh({})", format_grind(a, PREC_NONE, false)),
        Expr::Cosh(a) => format!("cosh({})", format_grind(a, PREC_NONE, false)),
        Expr::Tanh(a) => format!("tanh({})", format_grind(a, PREC_NONE, false)),
        Expr::Asin(a) => format!("asin({})", format_grind(a, PREC_NONE, false)),
        Expr::Acos(a) => format!("acos({})", format_grind(a, PREC_NONE, false)),
        Expr::Atan(a) => format!("atan({})", format_grind(a, PREC_NONE, false)),
        Expr::Abs(a) => format!("abs({})", format_grind(a, PREC_NONE, false)),
        Expr::Exp(a) => format!("exp({})", format_grind(a, PREC_NONE, false)),
        Expr::Ln(a) => format!("log({})", format_grind(a, PREC_NONE, false)),
        Expr::Sqrt(a) => format!("sqrt({})", format_grind(a, PREC_NONE, false)),
        Expr::Atan2(y, x) => format!(
            "atan2({},{})",
            format_grind(y, PREC_NONE, false),
            format_grind(x, PREC_NONE, false)
        ),
        Expr::Factorial(a) => {
            let inner = match a.as_ref() {
                Expr::Var(_) | Expr::Const(_) => format_grind(a, PREC_POW, false),
                _ => format!("({})", format_grind(a, PREC_NONE, false)),
            };
            format!("{inner}!")
        }
        Expr::Derivative(body, var) => format!(
            "'diff({},{})",
            format_grind(body, PREC_NONE, false),
            format_grind(var, PREC_NONE, false)
        ),
        Expr::Integral(body, var) => format!(
            "'integrate({},{})",
            format_grind(body, PREC_NONE, false),
            format_grind(var, PREC_NONE, false)
        ),
        Expr::Sum(body, var, lo, hi) => format!(
            "'sum({},{},{},{})",
            format_grind(body, PREC_NONE, false),
            format_grind(var, PREC_NONE, false),
            format_grind(lo, PREC_NONE, false),
            format_grind(hi, PREC_NONE, false)
        ),
        Expr::Matrix(rows) => {
            let rs: Vec<String> = rows
                .iter()
                .map(|r| {
                    let cs: Vec<String> = r
                        .iter()
                        .map(|e| format_grind(e, PREC_NONE, false))
                        .collect();
                    format!("[{}]", cs.join(","))
                })
                .collect();
            format!("matrix({})", rs.join(","))
        }
        Expr::Tensor(name, _) => name.clone(),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            let inner: Vec<String> = args
                .iter()
                .map(|a| format_grind(a, PREC_NONE, false))
                .collect();
            format!(
                "{}({})",
                format!("{kind:?}").to_lowercase(),
                inner.join(",")
            )
        }
        Expr::Call(name, args) => {
            if name == "mlist" {
                let inner: Vec<String> = args
                    .iter()
                    .map(|a| format_grind(a, PREC_NONE, false))
                    .collect();
                return format!("[{}]", inner.join(","));
            }
            if name == "msetq" && args.len() == 2 {
                return format!(
                    "{}:{}",
                    format_grind(&args[0], PREC_NONE, false),
                    format_grind(&args[1], PREC_NONE, false)
                );
            }
            if name == "eq" && args.len() == 2 {
                return format!(
                    "{}={}",
                    format_grind(&args[0], PREC_NONE, false),
                    format_grind(&args[1], PREC_NONE, false)
                );
            }
            let inner: Vec<String> = args
                .iter()
                .map(|a| format_grind(a, PREC_NONE, false))
                .collect();
            format!("{name}({})", inner.join(","))
        }
    }
}
