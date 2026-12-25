//! Declaration properties (`declare`, `remove`, `featurep`, `scalarp`, `nonscalarp`).
//!
//! Citations:
//! - Maxima 5.50: `src/compar.lisp` (`$declare`, `$remove`, `$featurep`, `$scalarp`, `$nonscalarp`).
//! - Maxima 5.50: `src/db.lisp` (`kindp`).

use crate::assume::{Assumptions, PredicateResult};
use crate::expr::Expr;
use crate::rational::Rat;
use num_traits::Zero;
use std::fmt;

/// Domain and algebraic property kinds for expressions and symbols.
///
/// Covers all core Maxima 5.50 `declare`/`remove`/`featurep` properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyKind {
    /// Real number ($\mathbb{R}$).
    Real,
    /// Purely imaginary number ($i\mathbb{R}$).
    Imaginary,
    /// Complex number ($\mathbb{C}$).
    Complex,
    /// Integer ($\mathbb{Z}$).
    Integer,
    /// Non-integer.
    NonInteger,
    /// Rational number ($\mathbb{Q}$).
    Rational,
    /// Irrational number.
    Irrational,
    /// Even integer.
    Even,
    /// Odd integer.
    Odd,
    /// Strictly positive.
    Pos,
    /// Strictly negative.
    Neg,
    /// Zero.
    Zero,
    /// Non-zero.
    NonZero,
    /// Mathematical constant.
    Constant,
    /// Scalar quantity.
    Scalar,
    /// Non-scalar quantity (matrix, vector, list, etc.).
    NonScalar,
    /// Monotonically increasing function.
    Increasing,
    /// Monotonically decreasing function.
    Decreasing,
    /// Even function: $f(-x) = f(x)$.
    EvenFun,
    /// Odd function: $f(-x) = -f(x)$.
    OddFun,
    /// Positive-valued function: $f(x) > 0$.
    PosFun,
    /// Linear operator.
    Linear,
    /// Additive operator: $f(x + y) = f(x) + f(y)$.
    Additive,
    /// Multiplicative operator: $f(x y) = f(x) f(y)$.
    Multiplicative,
    /// Outative operator: $f(c x) = c f(x)$ for constant $c$.
    Outative,
    /// Symmetric operator: $f(x, y) = f(y, x)$.
    Symmetric,
    /// Antisymmetric operator: $f(x, y) = -f(y, x)$.
    Antisymmetric,
}

impl PropertyKind {
    /// Parse a Maxima property name into a [`PropertyKind`].
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "real" => Some(Self::Real),
            "imaginary" => Some(Self::Imaginary),
            "complex" => Some(Self::Complex),
            "integer" => Some(Self::Integer),
            "noninteger" => Some(Self::NonInteger),
            "rational" => Some(Self::Rational),
            "irrational" => Some(Self::Irrational),
            "even" => Some(Self::Even),
            "odd" => Some(Self::Odd),
            "pos" | "positive" => Some(Self::Pos),
            "neg" | "negative" => Some(Self::Neg),
            "zero" => Some(Self::Zero),
            "nonzero" => Some(Self::NonZero),
            "constant" => Some(Self::Constant),
            "scalar" => Some(Self::Scalar),
            "nonscalar" => Some(Self::NonScalar),
            "increasing" => Some(Self::Increasing),
            "decreasing" => Some(Self::Decreasing),
            "evenfun" => Some(Self::EvenFun),
            "oddfun" => Some(Self::OddFun),
            "posfun" => Some(Self::PosFun),
            "linear" => Some(Self::Linear),
            "additive" => Some(Self::Additive),
            "multiplicative" => Some(Self::Multiplicative),
            "outative" => Some(Self::Outative),
            "symmetric" | "commutative" => Some(Self::Symmetric),
            "antisymmetric" => Some(Self::Antisymmetric),
            _ => None,
        }
    }

    /// Returns the canonical Maxima name for this property.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Real => "real",
            Self::Imaginary => "imaginary",
            Self::Complex => "complex",
            Self::Integer => "integer",
            Self::NonInteger => "noninteger",
            Self::Rational => "rational",
            Self::Irrational => "irrational",
            Self::Even => "even",
            Self::Odd => "odd",
            Self::Pos => "pos",
            Self::Neg => "neg",
            Self::Zero => "zero",
            Self::NonZero => "nonzero",
            Self::Constant => "constant",
            Self::Scalar => "scalar",
            Self::NonScalar => "nonscalar",
            Self::Increasing => "increasing",
            Self::Decreasing => "decreasing",
            Self::EvenFun => "evenfun",
            Self::OddFun => "oddfun",
            Self::PosFun => "posfun",
            Self::Linear => "linear",
            Self::Additive => "additive",
            Self::Multiplicative => "multiplicative",
            Self::Outative => "outative",
            Self::Symmetric => "symmetric",
            Self::Antisymmetric => "antisymmetric",
        }
    }

    /// Returns the immediate super-properties implied by `self`.
    pub fn implied_by(self) -> &'static [PropertyKind] {
        match self {
            Self::Even | Self::Odd => &[
                Self::Integer,
                Self::Rational,
                Self::Real,
                Self::Complex,
                Self::Scalar,
            ],
            Self::Integer => &[Self::Rational, Self::Real, Self::Complex, Self::Scalar],
            Self::Rational => &[Self::Real, Self::Complex, Self::Scalar],
            Self::Irrational => &[Self::Real, Self::Complex, Self::Scalar, Self::NonInteger],
            Self::Real => &[Self::Complex, Self::Scalar],
            Self::Imaginary => &[Self::Complex, Self::Scalar],
            Self::Pos | Self::Neg => &[Self::Real, Self::Complex, Self::NonZero, Self::Scalar],
            Self::Zero => &[
                Self::Even,
                Self::Integer,
                Self::Rational,
                Self::Real,
                Self::Complex,
                Self::Scalar,
            ],
            Self::Constant => &[Self::Scalar],
            Self::Linear => &[Self::Additive, Self::Outative],
            _ => &[],
        }
    }
}

impl fmt::Display for PropertyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Returns `true` if `a` and `b` are mutually incompatible declarations.
pub(crate) fn are_incompatible(a: PropertyKind, b: PropertyKind) -> bool {
    const INCOMPATIBLE: &[(PropertyKind, PropertyKind)] = &[
        (PropertyKind::Integer, PropertyKind::NonInteger),
        (PropertyKind::Even, PropertyKind::Odd),
        (PropertyKind::Even, PropertyKind::NonInteger),
        (PropertyKind::Odd, PropertyKind::NonInteger),
        (PropertyKind::Rational, PropertyKind::Irrational),
        (PropertyKind::Integer, PropertyKind::Irrational),
        (PropertyKind::Real, PropertyKind::Imaginary),
        (PropertyKind::Scalar, PropertyKind::NonScalar),
        (PropertyKind::Increasing, PropertyKind::Decreasing),
        (PropertyKind::Pos, PropertyKind::Neg),
        (PropertyKind::Pos, PropertyKind::Zero),
        (PropertyKind::Neg, PropertyKind::Zero),
        (PropertyKind::Zero, PropertyKind::NonZero),
    ];
    INCOMPATIBLE
        .iter()
        .any(|&(x, y)| (a == x && b == y) || (a == y && b == x))
}

/// Check whether `expr` is declared or deduced to have property `prop` (Maxima `featurep`).
pub fn featurep(assumptions: &Assumptions, expr: &Expr, prop: PropertyKind) -> bool {
    if assumptions.has_property(expr, prop) == PredicateResult::True {
        return true;
    }
    match expr {
        Expr::Pi | Expr::E => matches!(
            prop,
            PropertyKind::Constant
                | PropertyKind::Real
                | PropertyKind::Complex
                | PropertyKind::Irrational
                | PropertyKind::NonInteger
                | PropertyKind::Scalar
                | PropertyKind::Pos
                | PropertyKind::NonZero
        ),
        #[cfg(feature = "complex")]
        Expr::I => matches!(
            prop,
            PropertyKind::Constant
                | PropertyKind::Imaginary
                | PropertyKind::Complex
                | PropertyKind::Scalar
                | PropertyKind::NonZero
        ),
        Expr::Var(v) => match v.as_str() {
            "%phi" | "%gamma" => matches!(
                prop,
                PropertyKind::Constant
                    | PropertyKind::Real
                    | PropertyKind::Complex
                    | PropertyKind::Irrational
                    | PropertyKind::NonInteger
                    | PropertyKind::Scalar
                    | PropertyKind::Pos
                    | PropertyKind::NonZero
            ),
            "inf" | "minf" | "infinity" => matches!(prop, PropertyKind::Constant),
            _ => {
                // Check transitive property implications from explicitly declared props.
                if let Some(props) = assumptions.declared_props(v) {
                    if props.contains(&prop) {
                        return true;
                    }
                    if props.iter().any(|p| p.implied_by().contains(&prop)) {
                        return true;
                    }
                }
                false
            }
        },
        Expr::Const(r) => match prop {
            PropertyKind::Constant
            | PropertyKind::Scalar
            | PropertyKind::Real
            | PropertyKind::Complex
            | PropertyKind::Rational => true,
            PropertyKind::Integer => Rat::is_integer(r),
            PropertyKind::NonInteger => !Rat::is_integer(r),
            PropertyKind::Even => Rat::is_integer(r) && &r.to_integer() % 2 == 0.into(),
            PropertyKind::Odd => Rat::is_integer(r) && &r.to_integer() % 2 != 0.into(),
            PropertyKind::Pos => r.numer() > &0.into(),
            PropertyKind::Neg => r.numer() < &0.into(),
            PropertyKind::Zero => r.is_zero(),
            PropertyKind::NonZero => !r.is_zero(),
            _ => false,
        },
        Expr::Neg(a) => match prop {
            PropertyKind::Even
            | PropertyKind::Odd
            | PropertyKind::Integer
            | PropertyKind::NonInteger
            | PropertyKind::Rational
            | PropertyKind::Irrational
            | PropertyKind::Real
            | PropertyKind::Imaginary
            | PropertyKind::Complex
            | PropertyKind::Scalar
            | PropertyKind::Constant
            | PropertyKind::Zero
            | PropertyKind::NonZero => featurep(assumptions, a, prop),
            PropertyKind::Pos => featurep(assumptions, a, PropertyKind::Neg),
            PropertyKind::Neg => featurep(assumptions, a, PropertyKind::Pos),
            _ => false,
        },
        Expr::Add(a, b) | Expr::Sub(a, b) => match prop {
            PropertyKind::Even => {
                (featurep(assumptions, a, PropertyKind::Even)
                    && featurep(assumptions, b, PropertyKind::Even))
                    || (featurep(assumptions, a, PropertyKind::Odd)
                        && featurep(assumptions, b, PropertyKind::Odd))
            }
            PropertyKind::Odd => {
                (featurep(assumptions, a, PropertyKind::Even)
                    && featurep(assumptions, b, PropertyKind::Odd))
                    || (featurep(assumptions, a, PropertyKind::Odd)
                        && featurep(assumptions, b, PropertyKind::Even))
            }
            PropertyKind::Integer
            | PropertyKind::Rational
            | PropertyKind::Real
            | PropertyKind::Imaginary
            | PropertyKind::Complex
            | PropertyKind::Constant
            | PropertyKind::Scalar => {
                featurep(assumptions, a, prop) && featurep(assumptions, b, prop)
            }
            _ => false,
        },
        Expr::Mul(a, b) => match prop {
            PropertyKind::Even => {
                (featurep(assumptions, a, PropertyKind::Even)
                    && featurep(assumptions, b, PropertyKind::Integer))
                    || (featurep(assumptions, a, PropertyKind::Integer)
                        && featurep(assumptions, b, PropertyKind::Even))
            }
            PropertyKind::Odd => {
                featurep(assumptions, a, PropertyKind::Odd)
                    && featurep(assumptions, b, PropertyKind::Odd)
            }
            PropertyKind::Integer
            | PropertyKind::Rational
            | PropertyKind::Real
            | PropertyKind::Complex
            | PropertyKind::Constant
            | PropertyKind::Scalar => {
                featurep(assumptions, a, prop) && featurep(assumptions, b, prop)
            }
            PropertyKind::Imaginary => {
                (featurep(assumptions, a, PropertyKind::Real)
                    && featurep(assumptions, b, PropertyKind::Imaginary))
                    || (featurep(assumptions, a, PropertyKind::Imaginary)
                        && featurep(assumptions, b, PropertyKind::Real))
            }
            _ => false,
        },
        Expr::Pow(base, exp) => match prop {
            PropertyKind::Integer => {
                featurep(assumptions, base, PropertyKind::Integer)
                    && featurep(assumptions, exp, PropertyKind::Integer)
                    && matches!(exp.as_ref(), Expr::Const(r) if r.numer() >= &0.into())
            }
            PropertyKind::Constant | PropertyKind::Scalar => {
                featurep(assumptions, base, prop) && featurep(assumptions, exp, prop)
            }
            PropertyKind::Real => {
                featurep(assumptions, base, PropertyKind::Real)
                    && (featurep(assumptions, exp, PropertyKind::Integer)
                        || (featurep(assumptions, exp, PropertyKind::Real)
                            && matches!(
                                assumptions.csign(base),
                                crate::assume::Sign::Pos
                                    | crate::assume::Sign::Zero
                                    | crate::assume::Sign::NonNeg
                            )))
            }
            PropertyKind::Complex => {
                featurep(assumptions, base, PropertyKind::Complex)
                    && featurep(assumptions, exp, PropertyKind::Complex)
            }
            _ => false,
        },
        _ => false,
    }
}

/// Maxima `scalarp(expr)`: true if `expr` is a scalar (number, constant, scalar symbol, or scalar op).
pub fn scalarp(assumptions: &Assumptions, expr: &Expr) -> bool {
    if nonscalarp(assumptions, expr) {
        return false;
    }
    match expr {
        Expr::Const(_) | Expr::Pi | Expr::E => true,
        #[cfg(feature = "complex")]
        Expr::I => true,
        Expr::Var(v) => match v.as_str() {
            "%phi" | "%gamma" | "%pi" | "%e" | "%i" | "inf" | "minf" | "infinity" => true,
            _ => assumptions.declared_props(v).is_some_and(|props| {
                props.contains(&PropertyKind::Scalar) || props.contains(&PropertyKind::Constant)
            }),
        },
        Expr::Neg(a) => scalarp(assumptions, a),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            scalarp(assumptions, a) && scalarp(assumptions, b)
        }
        Expr::Abs(a)
        | Expr::Sqrt(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a) => scalarp(assumptions, a),
        Expr::Call(name, args) => {
            if name == "matrix" || name == "[" || name == "list" {
                return false;
            }
            if let Some(props) = assumptions.declared_props(name)
                && props.contains(&PropertyKind::NonScalar)
            {
                return false;
            }
            args.iter().all(|a| scalarp(assumptions, a))
        }
        _ => true,
    }
}

/// Maxima `nonscalarp(expr)`: true if `expr` is declared nonscalar or is a matrix/list.
pub fn nonscalarp(assumptions: &Assumptions, expr: &Expr) -> bool {
    match expr {
        Expr::Var(v) => assumptions
            .declared_props(v)
            .is_some_and(|p| p.contains(&PropertyKind::NonScalar)),
        Expr::Call(name, _) if matches!(name.as_str(), "matrix" | "list") => true,
        Expr::Call(name, args) => {
            assumptions
                .declared_props(name)
                .is_some_and(|p| p.contains(&PropertyKind::NonScalar))
                || args.iter().any(|a| nonscalarp(assumptions, a))
        }
        Expr::Neg(a) => nonscalarp(assumptions, a),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => {
            nonscalarp(assumptions, a) || nonscalarp(assumptions, b)
        }
        _ => false,
    }
}
