//! Core assumption database types: `Sign`, `Comparison`, `PredicateResult`, `Fact`, `Bound`.
//!
//! Citations:
//! - Maxima 5.50: `src/compar.lisp` (`$pos`, `$neg`, `$zero`, `$nonneg`, `$nonpos`, `$pn`, `$complex`).
//! - Maxima 5.50: `src/db.lisp` (`dcomp`).

use crate::assume::declare::PropertyKind;
use crate::expr::Expr;
use crate::rational::BigRational;
use std::fmt;

/// Mathematical sign of an expression.
///
/// Maxima `src/compar.lisp` (`$pos`, `$neg`, `$zero`, `$nonneg`, `$nonpos`, `$pn`, `$complex`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    /// Strictly positive ($> 0$).
    Pos,
    /// Strictly negative ($< 0$).
    Neg,
    /// Identically zero ($= 0$).
    Zero,
    /// Non-negative ($\ge 0$).
    NonNeg,
    /// Non-positive ($\le 0$).
    NonPos,
    /// Non-zero ($\ne 0$, Maxima `pn`).
    NonZero,
    /// Purely imaginary number ($i\mathbb{R}$).
    Imaginary,
    /// Non-real complex number.
    Complex,
    /// Indeterminate or unknown sign.
    Unknown,
}

impl fmt::Display for Sign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Sign::Pos => write!(f, "pos"),
            Sign::Neg => write!(f, "neg"),
            Sign::Zero => write!(f, "zero"),
            Sign::NonNeg => write!(f, "nonneg"),
            Sign::NonPos => write!(f, "nonpos"),
            Sign::NonZero => write!(f, "pn"),
            Sign::Imaginary => write!(f, "imaginary"),
            Sign::Complex => write!(f, "complex"),
            Sign::Unknown => write!(f, "unknown"),
        }
    }
}

/// Comparison operators for relational facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Comparison {
    /// $>$
    GreaterThan,
    /// $\ge$
    GreaterThanOrEqual,
    /// $<$
    LessThan,
    /// $\le$
    LessThanOrEqual,
    /// $=$
    Equal,
    /// $\ne$
    NotEqual,
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Comparison::GreaterThan => write!(f, ">"),
            Comparison::GreaterThanOrEqual => write!(f, ">="),
            Comparison::LessThan => write!(f, "<"),
            Comparison::LessThanOrEqual => write!(f, "<="),
            Comparison::Equal => write!(f, "="),
            Comparison::NotEqual => write!(f, "#"),
        }
    }
}

/// Three-valued predicate logic outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PredicateResult {
    /// Proven true.
    True,
    /// Proven false.
    False,
    /// Undecided by current facts.
    Unknown,
}

impl fmt::Display for PredicateResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PredicateResult::True => write!(f, "true"),
            PredicateResult::False => write!(f, "false"),
            PredicateResult::Unknown => write!(f, "unknown"),
        }
    }
}

/// Assumed mathematical fact.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Fact {
    /// Relational fact: `lhs op rhs`.
    Rel(Expr, Comparison, Expr),
    /// Domain property fact: `kind(expr, prop)`.
    Prop(Expr, PropertyKind),
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fact::Rel(lhs, op, rhs) => write!(f, "{} {} {}", lhs, op, rhs),
            Fact::Prop(expr, prop) => write!(f, "kind({}, {})", expr, prop),
        }
    }
}

/// Interval bounds for a variable or expression.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Bound {
    /// Lower bound `(val, is_strict)`.
    pub(crate) lower: Option<(BigRational, bool)>,
    /// Upper bound `(val, is_strict)`.
    pub(crate) upper: Option<(BigRational, bool)>,
}

impl Bound {
    pub(crate) fn update_lower(&mut self, val: BigRational, strict: bool) -> Result<(), String> {
        if let Some((curr_val, curr_strict)) = &mut self.lower {
            if val > *curr_val {
                *curr_val = val;
                *curr_strict = strict;
            } else if val == *curr_val && strict {
                *curr_strict = true;
            }
        } else {
            self.lower = Some((val, strict));
        }
        self.check_contradiction()
    }

    pub(crate) fn update_upper(&mut self, val: BigRational, strict: bool) -> Result<(), String> {
        if let Some((curr_val, curr_strict)) = &mut self.upper {
            if val < *curr_val {
                *curr_val = val;
                *curr_strict = strict;
            } else if val == *curr_val && strict {
                *curr_strict = true;
            }
        } else {
            self.upper = Some((val, strict));
        }
        self.check_contradiction()
    }

    pub(crate) fn check_contradiction(&self) -> Result<(), String> {
        if let (Some((l_val, l_strict)), Some((u_val, u_strict))) = (&self.lower, &self.upper) {
            if l_val > u_val {
                return Err(format!(
                    "Contradictory bounds: lower {} > upper {}",
                    l_val, u_val
                ));
            }
            if l_val == u_val && (*l_strict || *u_strict) {
                return Err(format!(
                    "Contradictory strict bounds: lower {} == upper {}",
                    l_val, u_val
                ));
            }
        }
        Ok(())
    }
}
