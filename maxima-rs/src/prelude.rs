//! Ergonomic prelude for `maxima-rs`.
//!
//! Conveniently imports core expression types, differentiation functions,
//! high-level pipelines, multi-format parsers, and procedural macros.
//!
//! # Usage
//!
//! ```rust
//! use maxima_rs::prelude::*;
//! ```

// Core AST & exact rational constants
pub use sym_core::cancel::{CancelToken, is_cancelled, with_cancel_token};
pub use sym_core::expr::Expr;
pub use sym_core::latex::to_latex;
pub use sym_core::rational::{BigRational, Rat};

// Analytical calculus
#[cfg(feature = "diff")]
pub use sym_core::diff::{differentiate, gradient, hessian, jacobian};

// Multi-format parsers
#[cfg(feature = "parser")]
pub use sym_core::parser::{ParseError, parse_latex, parse_maxima};

// High-level pipeline and optimization
#[cfg(feature = "pipeline")]
pub use sym_core::pipeline::{Pipeline, optimize, optimize_gradient};

// Code generation target types
#[cfg(feature = "codegen")]
pub use sym_core::codegen::FloatType;

// Procedural macros
#[cfg(feature = "macros")]
pub use sym_macros::{sym_eval, sym_fn};

// ── CAS operations (Phases 22–31) ─────────────────────────────────
#[cfg(feature = "poly")]
pub use sym_core::poly::{expand, factor, partfrac, ratsimp};

#[cfg(feature = "integrate")]
pub use sym_core::integrate::{
    IntegrationResult, contains_integral, defint::DefiniteResult, defint::defint, integrate,
    integrate_result, is_proven_non_elementary,
};
#[cfg(all(feature = "integrate", feature = "assume"))]
pub use sym_core::integrate::{defint::defint_with_assumptions, integrate_result_with_assumptions};

#[cfg(feature = "series")]
pub use sym_core::series::taylor;

#[cfg(feature = "limit")]
pub use sym_core::limit::limit;
#[cfg(all(feature = "limit", feature = "assume"))]
pub use sym_core::limit::limit_with_assumptions;

#[cfg(feature = "solve")]
pub use sym_core::solve::{AlgebraicSolutions, OdeSolution, ode2, solve};

#[cfg(feature = "cas")]
pub use sym_core::maxima_ops::{
    demoivre, eval_finite_aggregate, eval_float, exponentialize, num_denom, poly_divide, radcan,
    subst_expr, trigexpand, trigreduce, trigsimp,
};

#[cfg(all(feature = "parser", feature = "cas"))]
pub use sym_core::parser::maxima::{CasCommand, execute_cas, parse_maxima_cas};

#[cfg(feature = "bfloat")]
pub use sym_core::bfloat::{BfloatContext, BfloatWrapper, DEFAULT_FPPREC, bfloat, bfloat_from_str};

#[cfg(feature = "matrix")]
pub use sym_core::matrix::{
    Matrix, MatrixError, addcol, addrow, adjoint, charpoly, cholesky, col, columnspace,
    determinant, echelon, eigenvalues, ematrix, gramschmidt, invert, lu_factor, nullspace, rank,
    row, rref, setelmx, submatrix, trace, triangularize,
};
#[cfg(all(feature = "matrix", feature = "solve"))]
pub use sym_core::matrix::{eigenvalues_with_mult, eigenvectors, matrixexp, similaritytransform};

#[cfg(feature = "complex")]
pub use sym_core::complex::{
    cabs, carg, conjugate, imagpart, polarform, polarform_expr, realpart, rectform, rectform_expr,
    residue,
};

#[cfg(feature = "specfn")]
pub use sym_core::specfn::{SpecialFnKind, airy, bessel, diff_special_fn, gamma, orthopoly};

#[cfg(feature = "transform")]
pub use sym_core::transform::{bc2, bc2_ode, ic1, ic1_ode, ic2, ic2_ode, ilt, laplace};

#[cfg(feature = "assume")]
pub use sym_core::assume::{
    Assumptions, Comparison, Fact, PredicateResult, PropertyKind, Sign, asksign, assume, csign,
    forget, is,
};

pub use sym_core::simp;

#[cfg(feature = "pattern")]
pub use sym_core::pattern;

#[cfg(feature = "numth")]
pub use sym_core::numth;

#[cfg(feature = "display")]
pub use sym_core::display;

#[cfg(feature = "share")]
pub use sym_core::share;

#[cfg(feature = "eval")]
pub use sym_core::eval;
