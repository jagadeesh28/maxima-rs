//! `matchdeclare` predicate registry for Maxima user pattern matching.
//!
//! Reference: `References/maxima-5.50.0/src/matcom.lisp` (`$matchdeclare`).

use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_traits::{Signed, Zero};

use crate::expr::Expr;
use crate::simp::{as_const_rat, mapatom};

/// Built-in or user-named predicate attached to a pattern variable via `matchdeclare`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchPred {
    /// Matches any expression (`true`).
    True,
    /// Matches atoms (numbers, symbols, constants).
    Atom,
    /// Matches exact integers.
    IntegerP,
    /// Matches non-negative exact integers.
    NonNegIntegerP,
    /// Matches even integers.
    EvenP,
    /// Matches odd integers.
    OddP,
    /// Matches exact rational/numeric values.
    NumberP,
    /// Matches floating-point / bfloat literals.
    FloatNumP,
    /// Matches string literals (represented as quoted `Expr::Var`).
    StringP,
    /// Matches named symbols (variables).
    SymbolP,
    /// Matches mathematical constants (`Const`, `%pi`, `%e`, `%i`, `%phi`, `%gamma`).
    ConstantP,
    /// Matches expressions free of the given variable names.
    FreeOf(Vec<String>),
    /// Named predicate to be evaluated by a caller-supplied callback (e.g. `eval` user function).
    Custom(String),
}

impl MatchPred {
    /// Parse a Maxima predicate symbol name into a [`MatchPred`].
    pub fn from_name(name: &str) -> Self {
        match name {
            "true" | "all" => MatchPred::True,
            "atom" => MatchPred::Atom,
            "integerp" => MatchPred::IntegerP,
            "nonnegintegerp" => MatchPred::NonNegIntegerP,
            "evenp" => MatchPred::EvenP,
            "oddp" => MatchPred::OddP,
            "numberp" => MatchPred::NumberP,
            "floatnump" | "bfloatp" => MatchPred::FloatNumP,
            "stringp" => MatchPred::StringP,
            "symbolp" => MatchPred::SymbolP,
            "constantp" => MatchPred::ConstantP,
            other => MatchPred::Custom(other.to_string()),
        }
    }

    /// Test a core [`Expr`] against this predicate.
    /// Returns `None` if it is a [`MatchPred::Custom`] predicate that requires evaluator dispatch.
    pub fn matches_expr(&self, e: &Expr) -> Option<bool> {
        Some(match self {
            MatchPred::True => true,
            MatchPred::Atom => mapatom(e),
            MatchPred::IntegerP => as_const_rat(e).is_some_and(|r| r.is_integer()),
            MatchPred::NonNegIntegerP => {
                as_const_rat(e).is_some_and(|r| r.is_integer() && !r.is_negative())
            }
            MatchPred::EvenP => as_const_rat(e)
                .is_some_and(|r| r.is_integer() && (r.numer() % BigInt::from(2)).is_zero()),
            MatchPred::OddP => as_const_rat(e)
                .is_some_and(|r| r.is_integer() && !(r.numer() % BigInt::from(2)).is_zero()),
            MatchPred::NumberP => {
                if as_const_rat(e).is_some() {
                    true
                } else {
                    #[cfg(feature = "bfloat")]
                    {
                        matches!(e, Expr::Bfloat(_))
                    }
                    #[cfg(not(feature = "bfloat"))]
                    {
                        false
                    }
                }
            }
            MatchPred::FloatNumP => {
                #[cfg(feature = "bfloat")]
                {
                    matches!(e, Expr::Bfloat(_))
                }
                #[cfg(not(feature = "bfloat"))]
                {
                    false
                }
            }
            MatchPred::StringP => {
                matches!(e, Expr::Var(s) if s.len() >= 2 && s.starts_with('"') && s.ends_with('"'))
            }
            MatchPred::SymbolP => {
                matches!(e, Expr::Var(s) if !(s.len() >= 2 && s.starts_with('"') && s.ends_with('"')))
            }
            MatchPred::ConstantP => is_constant_expr(e),
            MatchPred::FreeOf(vars) => vars.iter().all(|v| expr_free_of(e, v)),
            MatchPred::Custom(_) => return None,
        })
    }

    /// Test a core [`Expr`] against this predicate, invoking `eval_custom(pred_name, expr)`
    /// for [`MatchPred::Custom`] predicates.
    pub fn matches_with_eval<F>(&self, e: &Expr, eval_custom: &mut F) -> bool
    where
        F: FnMut(&str, &Expr) -> bool,
    {
        match self {
            MatchPred::Custom(name) => eval_custom(name, e),
            other => other.matches_expr(e).unwrap_or(false),
        }
    }
}

fn is_constant_expr(e: &Expr) -> bool {
    match e {
        Expr::Const(_) | Expr::Pi | Expr::E => true,
        #[cfg(feature = "complex")]
        Expr::I => true,
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => true,
        Expr::Var(s) => matches!(s.as_str(), "%pi" | "%e" | "%i" | "%phi" | "%gamma"),
        Expr::Neg(a) => is_constant_expr(a),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            is_constant_expr(a) && is_constant_expr(b)
        }
        Expr::Sin(a)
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
        | Expr::Factorial(a) => is_constant_expr(a),
        _ => false,
    }
}

fn expr_free_of(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Var(s) => s != var,
        Expr::Const(_) | Expr::Pi | Expr::E => true,
        #[cfg(feature = "complex")]
        Expr::I => true,
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => true,
        Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Div(a, b)
        | Expr::Pow(a, b)
        | Expr::Atan2(a, b)
        | Expr::Derivative(a, b)
        | Expr::Integral(a, b) => expr_free_of(a, var) && expr_free_of(b, var),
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
        | Expr::Factorial(a) => expr_free_of(a, var),
        Expr::Sum(e, v, lo, hi) => {
            expr_free_of(e, var)
                && expr_free_of(v, var)
                && expr_free_of(lo, var)
                && expr_free_of(hi, var)
        }
        Expr::Matrix(rows) => rows.iter().all(|r| r.iter().all(|c| expr_free_of(c, var))),
        Expr::Tensor(_, _) => true,
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(_, args) => args.iter().all(|a| expr_free_of(a, var)),
        Expr::Call(_, args) => args.iter().all(|a| expr_free_of(a, var)),
    }
}

/// Registry mapping declared pattern variable names to their [`MatchPred`].
#[derive(Debug, Clone, Default)]
pub struct MatchEnv {
    preds: BTreeMap<String, MatchPred>,
}

impl MatchEnv {
    pub fn new() -> Self {
        Self::default()
    }

    /// Declare `var` as a pattern variable constrained by `pred`.
    pub fn declare(&mut self, var: impl Into<String>, pred: MatchPred) {
        self.preds.insert(var.into(), pred);
    }

    /// Look up the predicate for a declared pattern variable.
    pub fn get(&self, var: &str) -> Option<&MatchPred> {
        self.preds.get(var)
    }

    /// Check if `var` has been declared via `matchdeclare`.
    pub fn is_declared(&self, var: &str) -> bool {
        self.preds.contains_key(var)
    }

    /// Remove a declared pattern variable.
    pub fn remove(&mut self, var: &str) {
        self.preds.remove(var);
    }

    /// Clear all pattern variable declarations.
    pub fn clear(&mut self) {
        self.preds.clear();
    }
}
