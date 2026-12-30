//! Core computation service for the maxima-rs webUI.
//!
//! Translates JSON API requests into maxima-rs pipeline operations
//! (parse, simplify, differentiate, CAS algorithms, CSE, codegen, evaluate) and back.

use std::collections::HashMap;
use std::time::Instant;

use maxima_rs::codegen::{CodegenConfig, FloatType};
use maxima_rs::cse::eliminate_common_subexprs;
use maxima_rs::prelude::*;
use maxima_rs::rules::RuleConfig;
use maxima_rs::saturate::SaturationConfig;

use crate::api::{
    ComputeRequest, ComputeResponse, ErrorSpan, FileRuleCount, Operation, Output, ParamSpec,
    ParseRequest, ParseResponse, PlotRequest, PlotResponse, PlotSeries, RuleEntry, RulesResponse,
    SessionContext, Status,
};

static PARAM_VAR: &[ParamSpec] = &[ParamSpec {
    name: "variable",
    param_type: "variable",
    required: true,
    default: Some("x"),
    accepts: None,
}];

static PARAM_VARS: &[ParamSpec] = &[ParamSpec {
    name: "variables",
    param_type: "variables",
    required: false,
    default: None,
    accepts: None,
}];

static PARAM_DEFINT: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "lower",
        param_type: "point",
        required: true,
        default: Some("0"),
        accepts: Some(&["minf", "-inf"]),
    },
    ParamSpec {
        name: "upper",
        param_type: "point",
        required: true,
        default: Some("1"),
        accepts: Some(&["inf"]),
    },
];

static PARAM_LIMIT: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "point",
        param_type: "point",
        required: true,
        default: Some("0"),
        accepts: Some(&["inf", "minf"]),
    },
    ParamSpec {
        name: "dir",
        param_type: "enum",
        required: false,
        default: Some("both"),
        accepts: Some(&["both", "plus", "minus"]),
    },
];

static PARAM_TAYLOR: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "center",
        param_type: "point",
        required: false,
        default: Some("0"),
        accepts: None,
    },
    ParamSpec {
        name: "order",
        param_type: "int",
        required: false,
        default: Some("5"),
        accepts: None,
    },
];

static PARAM_ODE2: &[ParamSpec] = &[
    ParamSpec {
        name: "dependent",
        param_type: "variable",
        required: true,
        default: Some("y"),
        accepts: None,
    },
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("x"),
        accepts: None,
    },
];

static PARAM_CODEGEN: &[ParamSpec] = &[
    ParamSpec {
        name: "variables",
        param_type: "variables",
        required: false,
        default: None,
        accepts: None,
    },
    ParamSpec {
        name: "float_type",
        param_type: "enum",
        required: false,
        default: Some("f64"),
        accepts: Some(&["f64", "f32"]),
    },
];

static PARAM_CHARPOLY: &[ParamSpec] = &[ParamSpec {
    name: "variable",
    param_type: "variable",
    required: false,
    default: Some("%lambda"),
    accepts: None,
}];

static PARAM_RESIDUE: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("z"),
        accepts: None,
    },
    ParamSpec {
        name: "point",
        param_type: "point",
        required: true,
        default: Some("0"),
        accepts: None,
    },
];

static PARAM_PLOT2D: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "x_min",
        param_type: "number",
        required: false,
        default: Some("-5"),
        accepts: None,
    },
    ParamSpec {
        name: "x_max",
        param_type: "number",
        required: false,
        default: Some("5"),
        accepts: None,
    },
    ParamSpec {
        name: "samples",
        param_type: "number",
        required: false,
        default: Some("240"),
        accepts: None,
    },
];

static PARAM_PLOT3D: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "x_min",
        param_type: "number",
        required: false,
        default: Some("-3"),
        accepts: None,
    },
    ParamSpec {
        name: "x_max",
        param_type: "number",
        required: false,
        default: Some("3"),
        accepts: None,
    },
    ParamSpec {
        name: "var_y",
        param_type: "variable",
        required: false,
        default: Some("y"),
        accepts: None,
    },
    ParamSpec {
        name: "y_min",
        param_type: "number",
        required: false,
        default: Some("-3"),
        accepts: None,
    },
    ParamSpec {
        name: "y_max",
        param_type: "number",
        required: false,
        default: Some("3"),
        accepts: None,
    },
    ParamSpec {
        name: "samples",
        param_type: "number",
        required: false,
        default: Some("48"),
        accepts: None,
    },
];

static PARAM_EMPTY: &[ParamSpec] = &[];

static PARAM_LAPLACE: &[ParamSpec] = &[
    ParamSpec {
        name: "t",
        param_type: "variable",
        required: false,
        default: Some("t"),
        accepts: None,
    },
    ParamSpec {
        name: "s",
        param_type: "variable",
        required: false,
        default: Some("s"),
        accepts: None,
    },
];

static PARAM_ILT: &[ParamSpec] = &[
    ParamSpec {
        name: "s",
        param_type: "variable",
        required: false,
        default: Some("s"),
        accepts: None,
    },
    ParamSpec {
        name: "t",
        param_type: "variable",
        required: false,
        default: Some("t"),
        accepts: None,
    },
];

static PARAM_IC1: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: false,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "x0",
        param_type: "point",
        required: false,
        default: Some("0"),
        accepts: None,
    },
    ParamSpec {
        name: "y0",
        param_type: "point",
        required: false,
        default: Some("1"),
        accepts: None,
    },
];

static PARAM_IC2: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: false,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "x0",
        param_type: "point",
        required: false,
        default: Some("0"),
        accepts: None,
    },
    ParamSpec {
        name: "y0",
        param_type: "point",
        required: false,
        default: Some("1"),
        accepts: None,
    },
    ParamSpec {
        name: "dy0",
        param_type: "point",
        required: false,
        default: Some("0"),
        accepts: None,
    },
];

static PARAM_BC2: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: false,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "x0",
        param_type: "point",
        required: false,
        default: Some("0"),
        accepts: None,
    },
    ParamSpec {
        name: "y0",
        param_type: "point",
        required: false,
        default: Some("0"),
        accepts: None,
    },
    ParamSpec {
        name: "x1",
        param_type: "point",
        required: false,
        default: Some("1"),
        accepts: None,
    },
    ParamSpec {
        name: "y1",
        param_type: "point",
        required: false,
        default: Some("1"),
        accepts: None,
    },
];

static PARAM_BFLOAT: &[ParamSpec] = &[ParamSpec {
    name: "fpprec",
    param_type: "int",
    required: false,
    default: Some("32"),
    accepts: None,
}];

static PARAM_ORTHOPOLY: &[ParamSpec] = &[
    ParamSpec {
        name: "kind",
        param_type: "enum",
        required: false,
        default: Some("legendre_p"),
        accepts: Some(&[
            "legendre_p",
            "chebyshev_t",
            "chebyshev_u",
            "hermite_h",
            "laguerre_l",
        ]),
    },
    ParamSpec {
        name: "degree",
        param_type: "int",
        required: false,
        default: Some("3"),
        accepts: None,
    },
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: false,
        default: Some("x"),
        accepts: None,
    },
];

static PARAM_SUM_PROD: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("k"),
        accepts: None,
    },
    ParamSpec {
        name: "lower",
        param_type: "point",
        required: true,
        default: Some("1"),
        accepts: None,
    },
    ParamSpec {
        name: "upper",
        param_type: "point",
        required: true,
        default: Some("5"),
        accepts: None,
    },
];

static PARAM_SUBST: &[ParamSpec] = &[
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: true,
        default: Some("x"),
        accepts: None,
    },
    ParamSpec {
        name: "value",
        param_type: "point",
        required: true,
        default: Some("0"),
        accepts: None,
    },
];

static PARAM_DIVIDE: &[ParamSpec] = &[
    ParamSpec {
        name: "divisor",
        param_type: "point",
        required: true,
        default: Some("x - 1"),
        accepts: None,
    },
    ParamSpec {
        name: "variable",
        param_type: "variable",
        required: false,
        default: Some("x"),
        accepts: None,
    },
];

/// Declarative, authoritative specification of all available operations.
pub static OPERATIONS: &[Operation] = &[
    // ── Algebra ──────────────────────────────────────────────────────────
    Operation {
        id: "simplify",
        name: "Simplify / Optimize",
        notation_latex: r"\equiv",
        short_code: "simp",
        category: "algebra",
        description: "E-graph equality saturation + cost-optimal extraction",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "expand",
        name: "Expand",
        notation_latex: r"(a+b)^n",
        short_code: "expand",
        category: "algebra",
        description: "Expand polynomial products and powers",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "factor",
        name: "Factor",
        notation_latex: r"\prod p_i",
        short_code: "factor",
        category: "algebra",
        description: "Factor polynomial into irreducible factors over rationals",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "ratsimp",
        name: "Rational Simplify",
        notation_latex: r"\frac{P}{Q}",
        short_code: "ratsimp",
        category: "algebra",
        description: "Canonical coprime quotient reduction via polynomial GCD",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "partfrac",
        name: "Partial Fractions",
        notation_latex: r"\sum \frac{A_i}{q_i}",
        short_code: "partfrac",
        category: "algebra",
        description: "Decompose rational function into partial fractions",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VAR,
    },
    Operation {
        id: "subst",
        name: "Substitute",
        notation_latex: r"f\big|_{x=a}",
        short_code: "subst",
        category: "algebra",
        description: "Substitute a symbolic expression for a variable",
        needs_variables: true,
        needs_env: false,
        params: PARAM_SUBST,
    },
    Operation {
        id: "divide",
        name: "Polynomial Divide",
        notation_latex: r"P \div Q",
        short_code: "divide",
        category: "algebra",
        description: "Compute polynomial quotient and remainder [q, r]",
        needs_variables: false,
        needs_env: false,
        params: PARAM_DIVIDE,
    },
    Operation {
        id: "sum",
        name: "Finite Sum",
        notation_latex: r"\sum_{k=a}^{b}",
        short_code: "sum",
        category: "algebra",
        description: "Evaluate finite symbolic or numeric summation",
        needs_variables: true,
        needs_env: false,
        params: PARAM_SUM_PROD,
    },
    Operation {
        id: "product",
        name: "Finite Product",
        notation_latex: r"\prod_{k=a}^{b}",
        short_code: "product",
        category: "algebra",
        description: "Evaluate finite symbolic or numeric product",
        needs_variables: true,
        needs_env: false,
        params: PARAM_SUM_PROD,
    },
    // ── Calculus ─────────────────────────────────────────────────────────
    Operation {
        id: "differentiate",
        name: "Differentiate",
        notation_latex: r"\frac{d}{dx}",
        short_code: "diff",
        category: "calculus",
        description: "Exact symbolic derivative d/dx with respect to variable",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VAR,
    },
    Operation {
        id: "integrate",
        name: "Indefinite Integral",
        notation_latex: r"\int f\,dx",
        short_code: "int",
        category: "calculus",
        description: "Symbolic antiderivative via Risch/Hermite/LRT algorithms",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VAR,
    },
    Operation {
        id: "defint",
        name: "Definite Integral",
        notation_latex: r"\int_a^b f",
        short_code: "defint",
        category: "calculus",
        description: "Definite integral with real pole scanning and improper limits",
        needs_variables: true,
        needs_env: false,
        params: PARAM_DEFINT,
    },
    Operation {
        id: "limit",
        name: "Limit",
        notation_latex: r"\lim_{x\to a}",
        short_code: "limit",
        category: "calculus",
        description: "Two-sided limit via Dominik Gruntz's MRV algorithm",
        needs_variables: true,
        needs_env: false,
        params: PARAM_LIMIT,
    },
    Operation {
        id: "taylor",
        name: "Taylor / Series",
        notation_latex: r"\sum c_n x^n",
        short_code: "taylor",
        category: "calculus",
        description: "Truncated Taylor/Laurent series asymptotic expansion",
        needs_variables: true,
        needs_env: false,
        params: PARAM_TAYLOR,
    },
    // ── Solvers ──────────────────────────────────────────────────────────
    Operation {
        id: "solve",
        name: "Solve Equation",
        notation_latex: r"f(x)=0",
        short_code: "solve",
        category: "solve",
        description: "Find exact closed-form roots of expr = 0",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VAR,
    },
    Operation {
        id: "algsys",
        name: "Algebraic System",
        notation_latex: r"\{f_i=0\}",
        short_code: "algsys",
        category: "solve",
        description: "Solve system of polynomial equations [eq1, eq2, ...]",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "ode2",
        name: "Solve ODE",
        notation_latex: r"y''+py'=q",
        short_code: "ode2",
        category: "solve",
        description: "Solve 1st-order and 2nd-order ordinary differential equations",
        needs_variables: true,
        needs_env: false,
        params: PARAM_ODE2,
    },
    // ── Matrix ───────────────────────────────────────────────────────────
    Operation {
        id: "determinant",
        name: "Determinant",
        notation_latex: r"\det(A)",
        short_code: "det",
        category: "matrix",
        description: "Matrix determinant via Bareiss fraction-free algorithm",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "invert",
        name: "Invert Matrix",
        notation_latex: r"A^{-1}",
        short_code: "inv",
        category: "matrix",
        description: "Matrix adjoint inverse",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "charpoly",
        name: "Characteristic Polynomial",
        notation_latex: r"\det(A-\lambda I)",
        short_code: "charp",
        category: "matrix",
        description: "Characteristic polynomial det(M - λI)",
        needs_variables: true,
        needs_env: false,
        params: PARAM_CHARPOLY,
    },
    Operation {
        id: "trace",
        name: "Matrix Trace",
        notation_latex: r"\operatorname{tr}(A)",
        short_code: "trace",
        category: "matrix",
        description: "Sum of diagonal elements",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "eigenvalues",
        name: "Eigenvalues",
        notation_latex: r"\lambda_i",
        short_code: "eig",
        category: "matrix",
        description: "Exact eigenvalues from characteristic polynomial roots",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "adjoint",
        name: "Adjoint Matrix",
        notation_latex: r"\operatorname{adj}(A)",
        short_code: "adj",
        category: "matrix",
        description: "Classical adjugate matrix via Bareiss-Jordan elimination",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "transpose",
        name: "Transpose Matrix",
        notation_latex: r"A^{\top}",
        short_code: "transp",
        category: "matrix",
        description: "Matrix transpose A^T",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    // ── Transforms & IVP/BVP ─────────────────────────────────────────────
    Operation {
        id: "laplace",
        name: "Laplace Transform",
        notation_latex: r"\mathcal{L}\{f\}",
        short_code: "laplace",
        category: "transform",
        description: "Forward Laplace transform L{f(t)}(s)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_LAPLACE,
    },
    Operation {
        id: "ilt",
        name: "Inverse Laplace Transform",
        notation_latex: r"\mathcal{L}^{-1}",
        short_code: "ilt",
        category: "transform",
        description: "Inverse Laplace transform L^-1{F(s)}(t)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_ILT,
    },
    Operation {
        id: "ic1",
        name: "1st-Order IVP (ic1)",
        notation_latex: r"y(x_0)=y_0",
        short_code: "ic1",
        category: "transform",
        description: "Solve 1st-order initial value problem y(x0) = y0",
        needs_variables: false,
        needs_env: false,
        params: PARAM_IC1,
    },
    Operation {
        id: "ic2",
        name: "2nd-Order IVP (ic2)",
        notation_latex: r"y'(x_0)=d_0",
        short_code: "ic2",
        category: "transform",
        description: "Solve 2nd-order initial value problem y(x0) = y0, y'(x0) = dy0",
        needs_variables: false,
        needs_env: false,
        params: PARAM_IC2,
    },
    Operation {
        id: "bc2",
        name: "2nd-Order BVP (bc2)",
        notation_latex: r"y(x_1)=y_1",
        short_code: "bc2",
        category: "transform",
        description: "Solve 2nd-order boundary value problem y(x0) = y0, y(x1) = y1",
        needs_variables: false,
        needs_env: false,
        params: PARAM_BC2,
    },
    // ── Assumptions & Precision ──────────────────────────────────────────
    Operation {
        id: "bfloat",
        name: "Arbitrary-Precision Float",
        notation_latex: r"\mathbb{R}_{p}",
        short_code: "bfloat",
        category: "calculus",
        description: "Evaluate expression to fpprec decimal digits",
        needs_variables: false,
        needs_env: false,
        params: PARAM_BFLOAT,
    },
    Operation {
        id: "orthopoly",
        name: "Orthogonal Polynomial",
        notation_latex: r"P_n(x)",
        short_code: "ortho",
        category: "algebra",
        description: "Generate Legendre, Chebyshev, Hermite, or Laguerre polynomial",
        needs_variables: false,
        needs_env: false,
        params: PARAM_ORTHOPOLY,
    },
    Operation {
        id: "assume",
        name: "Assume Relation",
        notation_latex: r"x > 0",
        short_code: "assume",
        category: "assume",
        description: "Validate and record an inequality relation (e.g. x > 0)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "is",
        name: "Evaluate Predicate (is)",
        notation_latex: r"P \stackrel{?}{=}\top",
        short_code: "is",
        category: "assume",
        description: "Decide inequality relation (true / false / unknown)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "csign",
        name: "Complex/Real Sign (csign)",
        notation_latex: r"\operatorname{sgn}(z)",
        short_code: "csign",
        category: "assume",
        description: "Deduce sign (pos, neg, zero, nonneg, nonpos, complex, unknown)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    // ── Complex ──────────────────────────────────────────────────────────
    Operation {
        id: "rectform",
        name: "Rectangular Form",
        notation_latex: r"u + iv",
        short_code: "rect",
        category: "complex",
        description: "Decompose into real and imaginary parts u + %i*v",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "polarform",
        name: "Polar Form",
        notation_latex: r"r e^{i\theta}",
        short_code: "polar",
        category: "complex",
        description: "Convert into polar form r * %e^(%i*theta)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "realpart",
        name: "Real Part",
        notation_latex: r"\operatorname{Re}(z)",
        short_code: "Re",
        category: "complex",
        description: "Extract real component Re(z)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "imagpart",
        name: "Imaginary Part",
        notation_latex: r"\operatorname{Im}(z)",
        short_code: "Im",
        category: "complex",
        description: "Extract imaginary component Im(z)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "conjugate",
        name: "Complex Conjugate",
        notation_latex: r"\bar{z}",
        short_code: "conj",
        category: "complex",
        description: "Complex conjugate u - %i*v",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "carg",
        name: "Complex Argument",
        notation_latex: r"\arg(z)",
        short_code: "carg",
        category: "complex",
        description: "Phase angle in (-pi, pi]",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "cabs",
        name: "Complex Absolute Value",
        notation_latex: r"|z|",
        short_code: "cabs",
        category: "complex",
        description: "Modulus sqrt(u^2 + v^2)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "residue",
        name: "Residue",
        notation_latex: r"\operatorname{Res}_{z_0}",
        short_code: "res",
        category: "complex",
        description: "Laurent series residue at pole z = z0",
        needs_variables: true,
        needs_env: false,
        params: PARAM_RESIDUE,
    },
    // ── Special Functions ────────────────────────────────────────────────
    Operation {
        id: "gamma_incomplete",
        name: "Incomplete Gamma",
        notation_latex: r"\Gamma(a, z)",
        short_code: "Γ(a,z)",
        category: "special",
        description: "Upper incomplete gamma function Γ(a, z)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "binomial",
        name: "Binomial",
        notation_latex: r"\binom{n}{k}",
        short_code: "binom",
        category: "special",
        description: "Exact binomial coefficient C(n, k)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "specfn",
        name: "Special Function",
        notation_latex: r"F(z)",
        short_code: "specfn",
        category: "special",
        description: "Evaluate gamma, erf, erfc, Bessel, Airy, or orthogonal polynomial expressions",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    // ── Vector ───────────────────────────────────────────────────────────
    Operation {
        id: "gradient",
        name: "Gradient",
        notation_latex: r"\nabla f",
        short_code: "grad",
        category: "vector",
        description: "Vector of partial derivatives ∇f",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "jacobian",
        name: "Jacobian",
        notation_latex: r"J_f",
        short_code: "jac",
        category: "vector",
        description: "Jacobian matrix of partial derivatives",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "hessian",
        name: "Hessian",
        notation_latex: r"H_f",
        short_code: "hess",
        category: "vector",
        description: "Hessian matrix of second-order partial derivatives",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    // ── Codegen ──────────────────────────────────────────────────────────
    Operation {
        id: "cse",
        name: "Common Subexpressions (CSE)",
        notation_latex: r"\text{let } t_i",
        short_code: "cse",
        category: "codegen",
        description: "Factor repeated subcomputations into let-bindings",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "rust_code",
        name: "Generate Rust Scalar",
        notation_latex: r"\text{fn } f()",
        short_code: "rust",
        category: "codegen",
        description: "Zero-overhead optimized Rust scalar function (CSE + codegen)",
        needs_variables: true,
        needs_env: false,
        params: PARAM_CODEGEN,
    },
    Operation {
        id: "rust_gradient",
        name: "Generate Rust Gradient",
        notation_latex: r"\text{fn } \nabla f",
        short_code: "rust∇",
        category: "codegen",
        description: "Combined value and gradient function with joint CSE",
        needs_variables: true,
        needs_env: false,
        params: PARAM_CODEGEN,
    },
    // ── Reference ────────────────────────────────────────────────────────
    Operation {
        id: "evaluate",
        name: "Evaluate Numeric",
        notation_latex: r"f(x_0)",
        short_code: "eval",
        category: "reference",
        description: "Substitute variable values and compute a number",
        needs_variables: false,
        needs_env: true,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "provenance",
        name: "Maxima Rule Coverage",
        notation_latex: r"\S\,\text{lisp}",
        short_code: "rules",
        category: "reference",
        description: "1:1 Maxima LISP citations and per-file rule counts",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "parse_maxima",
        name: "Parse Maxima",
        notation_latex: r"\text{AST}_M",
        short_code: "parseM",
        category: "reference",
        description: "Parse a Maxima-syntax expression into the symbolic AST",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "parse_latex",
        name: "Parse LaTeX",
        notation_latex: r"\text{AST}_L",
        short_code: "parseL",
        category: "reference",
        description: "Parse a LaTeX math formula into the symbolic AST",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "trigexpand",
        name: "Trig Expand",
        notation_latex: r"\sin(a+b)",
        short_code: "trigexp",
        category: "algebra",
        description: "Expand trigonometric angle sums and multiples",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "trigreduce",
        name: "Trig Reduce",
        notation_latex: r"\sin a\cos b",
        short_code: "trigred",
        category: "algebra",
        description: "Reduce products and powers of sines and cosines",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "trigsimp",
        name: "Trig Simplify",
        notation_latex: r"\sin^2+\cos^2",
        short_code: "trigsimp",
        category: "algebra",
        description: "Simplify trigonometric expressions using Pythagorean identities",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "radcan",
        name: "Radcan",
        notation_latex: r"\sqrt[n]{x^m}",
        short_code: "radcan",
        category: "algebra",
        description: "Canonicalize radicals, logarithms, and exponentials",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "demoivre",
        name: "Demoivre",
        notation_latex: r"e^{ix}\to\cos",
        short_code: "demoiv",
        category: "complex",
        description: "Convert complex exponentials to trigonometric form",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "exponentialize",
        name: "Exponentialize",
        notation_latex: r"\cos\to e^{ix}",
        short_code: "expze",
        category: "complex",
        description: "Convert trigonometric and hyperbolic functions to exponentials",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "num",
        name: "Numerator",
        notation_latex: r"\operatorname{num}",
        short_code: "num",
        category: "algebra",
        description: "Extract numerator of a rational expression",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "denom",
        name: "Denominator",
        notation_latex: r"\operatorname{den}",
        short_code: "denom",
        category: "algebra",
        description: "Extract denominator of a rational expression",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "float",
        name: "Numeric Float",
        notation_latex: r"\approx f_{64}",
        short_code: "float",
        category: "algebra",
        description: "Evaluate constant expressions to IEEE-754 f64",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    // ── Post-F09 Solvers & Roots ──
    Operation {
        id: "linsolve",
        name: "Linear Solve",
        notation_latex: r"Ax = b",
        short_code: "linslv",
        category: "solve",
        description: "Solve a system of linear equations exactly",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "eliminate",
        name: "Eliminate Vars",
        notation_latex: r"\operatorname{elim}",
        short_code: "elim",
        category: "solve",
        description: "Eliminate variables from a polynomial system via resultants",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "allroots",
        name: "All Roots",
        notation_latex: r"\text{roots}_{\mathbb{C}}",
        short_code: "allrt",
        category: "solve",
        description: "Compute all complex numerical roots of a univariate polynomial",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "realroots",
        name: "Real Roots",
        notation_latex: r"\text{roots}_{\mathbb{R}}",
        short_code: "realrt",
        category: "solve",
        description: "Isolate exact rational approximations of real polynomial roots",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "find_root",
        name: "Find Root",
        notation_latex: r"f(x^*)=0",
        short_code: "froot",
        category: "solve",
        description: "Numerically bracket and refine a root on an interval [a, b]",
        needs_variables: true,
        needs_env: false,
        params: PARAM_DEFINT,
    },
    Operation {
        id: "nfloat",
        name: "Bigfloat Eval",
        notation_latex: r"\text{nfloat}",
        short_code: "nfloat",
        category: "algebra",
        description: "High-precision floating-point evaluation",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "desolve",
        name: "ODE System (Laplace)",
        notation_latex: r"\mathcal{L}\{\text{ODE}\}",
        short_code: "deslv",
        category: "solve",
        description: "Solve linear ODEs and systems via Laplace transform",
        needs_variables: true,
        needs_env: false,
        params: PARAM_ODE2,
    },
    // ── Post-F09 Matrix Operations ──
    Operation {
        id: "echelon",
        name: "Row Echelon",
        notation_latex: r"\operatorname{REF}",
        short_code: "ech",
        category: "matrix",
        description: "Compute row echelon form of a matrix",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "triangularize",
        name: "Triangularize",
        notation_latex: r"\triangle A",
        short_code: "tri",
        category: "matrix",
        description: "Fraction-free upper triangularization of a matrix",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "rank",
        name: "Matrix Rank",
        notation_latex: r"\operatorname{rank}(A)",
        short_code: "rank",
        category: "matrix",
        description: "Compute exact symbolic rank of a matrix",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "nullspace",
        name: "Nullspace",
        notation_latex: r"\ker(A)",
        short_code: "null",
        category: "matrix",
        description: "Compute basis of the kernel (nullspace) of a matrix",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "lu_factor",
        name: "LU Factor",
        notation_latex: r"PA = LU",
        short_code: "lu",
        category: "matrix",
        description: "Compute LU factorization of a square matrix",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "cholesky",
        name: "Cholesky",
        notation_latex: r"A = LL^T",
        short_code: "chol",
        category: "matrix",
        description: "Compute Cholesky decomposition of a symmetric positive-definite matrix",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "eigenvectors",
        name: "Eigenvectors",
        notation_latex: r"Av = \lambda v",
        short_code: "eigv",
        category: "matrix",
        description: "Compute eigenvalues, multiplicities, and eigenvectors",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "matrixexp",
        name: "Matrix Exp",
        notation_latex: r"e^{A}",
        short_code: "matexp",
        category: "matrix",
        description: "Compute matrix exponential exp(A)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    // ── Phase F10 Display & Export ──
    Operation {
        id: "tex",
        name: "Maxima TeX",
        notation_latex: r"\TeX",
        short_code: "tex",
        category: "codegen",
        description: "Emit Maxima mactex.lisp TeX markup",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "displa2d",
        name: "2D Unicode Display",
        notation_latex: r"\text{2D}",
        short_code: "2d",
        category: "codegen",
        description: "Render expression using the 2D Unicode pretty-printer",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "grind",
        name: "Grind (1D)",
        notation_latex: r"\text{1D}",
        short_code: "grind",
        category: "codegen",
        description: "Format canonical re-parseable 1D Maxima syntax",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "fortran",
        name: "Fortran 77",
        notation_latex: r"\text{F77}",
        short_code: "fort",
        category: "codegen",
        description: "Emit fixed-form Fortran 77 code with 72-column wrapping",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    // ── Phase F10 Share Packages ──
    Operation {
        id: "fourier_elim",
        name: "Fourier Elim",
        notation_latex: r"\exists x\,\Phi",
        short_code: "felim",
        category: "solve",
        description: "Eliminate variables from linear/polynomial inequalities",
        needs_variables: true,
        needs_env: false,
        params: PARAM_VARS,
    },
    Operation {
        id: "minimize_lp",
        name: "Minimize LP",
        notation_latex: r"\min c^T x",
        short_code: "minlp",
        category: "solve",
        description: "Exact rational two-phase Simplex minimization",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "maximize_lp",
        name: "Maximize LP",
        notation_latex: r"\max c^T x",
        short_code: "maxlp",
        category: "solve",
        description: "Exact rational two-phase Simplex maximization",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "solve_rec",
        name: "Solve Recurrence",
        notation_latex: r"a_{n+1}",
        short_code: "srec",
        category: "solve",
        description: "Solve linear recurrence relations with optional initial conditions",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "rk",
        name: "Runge-Kutta (RK4)",
        notation_latex: r"\text{RK}_4",
        short_code: "rk4",
        category: "solve",
        description: "Numerical ODE integration via 4th-order Runge-Kutta",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "fft",
        name: "FFT",
        notation_latex: r"\mathcal{F}",
        short_code: "fft",
        category: "transform",
        description: "Forward radix-2/Bluestein FFT (Maxima 1/N convention)",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "inverse_fft",
        name: "Inverse FFT",
        notation_latex: r"\mathcal{F}^{-1}",
        short_code: "ifft",
        category: "transform",
        description: "Inverse radix-2/Bluestein FFT",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "stats_summary",
        name: "Stats Summary",
        notation_latex: r"\bar{x}, s",
        short_code: "stats",
        category: "reference",
        description: "Compute mean, population/sample variance, std, and median for a list",
        needs_variables: false,
        needs_env: false,
        params: PARAM_EMPTY,
    },
    Operation {
        id: "plot2d",
        name: "Plot 2D",
        notation_latex: r"f(x)",
        short_code: "p2d",
        category: "plot",
        description: "Offline HTML5 Canvas 2D curve plot with asymptote splitting",
        needs_variables: true,
        needs_env: false,
        params: PARAM_PLOT2D,
    },
    Operation {
        id: "plot3d",
        name: "Plot 3D",
        notation_latex: r"f(x,y)",
        short_code: "p3d",
        category: "plot",
        description: "Offline HTML5 Canvas 3D heatmap plot",
        needs_variables: true,
        needs_env: false,
        params: PARAM_PLOT3D,
    },
];

/// Returns the declarative list of available operations.
pub fn operations_catalog() -> Vec<Operation> {
    OPERATIONS.to_vec()
}

/// Run a single compute operation, mutating [`ComputeResponse`] in place.
fn run_operation(
    req: &ComputeRequest,
    resp: &mut ComputeResponse,
) -> Result<(), (String, Option<ErrorSpan>)> {
    let start = Instant::now();

    // Provenance does not require an input expression.
    if req.operation == "provenance" {
        let catalog = rules_catalog();
        resp.extra.insert("total".into(), catalog.total.into());
        resp.extra.insert(
            "by_file".into(),
            serde_json::to_value(&catalog.by_file).unwrap_or(serde_json::Value::Null),
        );
        resp.extra.insert(
            "rules".into(),
            serde_json::to_value(&catalog.rules).unwrap_or(serde_json::Value::Null),
        );
        resp.extra
            .insert("variables".into(), serde_json::Value::Array(vec![]));
        let desc = format!(
            "{} provenanced rules across {} Maxima Lisp files",
            catalog.total,
            catalog.by_file.len()
        );
        let latex_desc = format!("{}\\text{{ rules}}", catalog.total);
        resp.result = desc.clone();
        resp.result_latex = latex_desc.clone();
        resp.extra.insert("result".into(), desc.clone().into());
        resp.extra
            .insert("result_latex".into(), latex_desc.clone().into());
        resp.outputs = vec![Output::new("rules", desc, latex_desc)];
        resp.status = Status::Ok;
        resp.elapsed_ms = start.elapsed().as_millis() as u64;
        return Ok(());
    }

    validate_request_bounds(req).map_err(|e| (e, None))?;

    let mut session_ctx = req.session_context.clone();
    let mut assumptions = if let Some(ref ctx) = session_ctx {
        validate_session_context(ctx).map_err(|e| (e, None))?;
        build_session_assumptions(ctx).map_err(|e| (e, None))?
    } else {
        Assumptions::new()
    };

    // Handle Maxima session commands (`kill(...)`, `facts()`, `forget(...)`, `a: expr`)
    if req.input_format != "latex"
        && let Some(handled) =
            try_handle_session_command(req, resp, &mut session_ctx, &mut assumptions, start)?
        && handled
    {
        resp.session_context = session_ctx;
        return Ok(());
    }

    // Bypass single-expr parse failure for evaluator-dispatched F09/F10 commands.
    let raw_passthrough = matches!(
        req.operation.as_str(),
        "linsolve"
            | "eliminate"
            | "allroots"
            | "realroots"
            | "find_root"
            | "nfloat"
            | "desolve"
            | "echelon"
            | "triangularize"
            | "rank"
            | "nullspace"
            | "lu_factor"
            | "cholesky"
            | "eigenvectors"
            | "matrixexp"
            | "fourier_elim"
            | "minimize_lp"
            | "maximize_lp"
            | "solve_rec"
            | "rk"
            | "fft"
            | "inverse_fft"
            | "stats_summary"
    );

    // For jacobian and algsys, allow vector `[f1, f2, ...]` inputs in Maxima format.
    let (mut expr, mut vector_exprs) = if raw_passthrough {
        (Expr::int(0), None)
    } else if matches!(req.operation.as_str(), "jacobian" | "algsys")
        && req.input_format != "latex"
        && is_bracket_vector(&req.expression)
    {
        let vec_exprs = parse_bracket_vector(&req.expression)?;
        let first = vec_exprs.first().cloned().unwrap_or_else(|| Expr::int(0));
        (first, Some(vec_exprs))
    } else {
        (parse_input(req)?, None)
    };

    if let Some(ref ctx) = session_ctx {
        let exclude = collect_excluded_session_vars(req);
        let subst_map = build_session_subst_map(ctx, &exclude);
        if !subst_map.is_empty() {
            expr = subst_expr_map(&expr, &subst_map, 0);
            if let Some(ref mut vecs) = vector_exprs {
                for item in vecs.iter_mut() {
                    *item = subst_expr_map(item, &subst_map, 0);
                }
            }
        }
    }

    let detected: Vec<String> = if let Some(ref vec_exprs) = vector_exprs {
        let mut set = std::collections::BTreeSet::new();
        for e in vec_exprs {
            for v in e.variables() {
                set.insert(v);
            }
        }
        set.into_iter().collect()
    } else {
        expr.variables()
    };
    resp.extra
        .insert("variables".into(), serde_json::json!(detected));

    let cas_cmd = if req.input_format != "latex" {
        maxima_rs::parser::maxima::parse_maxima_cas(&req.expression).ok()
    } else {
        None
    };
    let op_name = if req.operation == "simplify" || req.operation.is_empty() {
        let trimmed = req.expression.trim();
        if trimmed.starts_with("assume(") {
            "assume"
        } else if trimmed.starts_with("is(") {
            "is"
        } else if let Some(ref cmd) = cas_cmd {
            cmd.operation_id()
        } else {
            req.operation.as_str()
        }
    } else {
        req.operation.as_str()
    };
    resp.operation = op_name.to_string();

    let sat_cfg = saturation_config(req);

    match op_name {
        "simplify" => {
            let opt = optimize(&expr, &sat_cfg);
            let res_str = opt.to_string();
            let res_latex = latex(&opt);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra.insert("result_latex".into(), latex(&opt).into());
            resp.outputs = vec![Output::new("simplified", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "optimize" => {
            let opt_block = maxima_rs::cse::optimize_to_block(&expr, "%");
            if opt_block == expr {
                let opt = optimize(&expr, &sat_cfg);
                let res_str = opt.to_string();
                let res_latex = latex(&opt);
                resp.result = res_str.clone();
                resp.result_latex = res_latex.clone();
                resp.extra.insert("result".into(), res_str.clone().into());
                resp.outputs = vec![Output::new("optimize", res_str, res_latex)];
            } else {
                let res_str = maxima_rs::display::to_grind(&opt_block);
                let res_latex = latex(&opt_block);
                resp.result = res_str.clone();
                resp.result_latex = res_latex.clone();
                resp.extra.insert("result".into(), res_str.clone().into());
                resp.outputs = vec![Output::new("optimize", res_str, res_latex)];
            }
            resp.status = Status::Ok;
        }
        "expand" => {
            let expanded = expand(&expr);
            let res_str = expanded.to_string();
            let res_latex = latex(&expanded);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("expanded", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "factor" => {
            let factored = factor(&expr);
            let res_str = factored.to_string();
            let res_latex = latex(&factored);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("factored", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "ratsimp" => {
            let simplified = ratsimp(&expr).map_err(|e| (format!("ratsimp error: {e}"), None))?;
            let res_str = simplified.to_string();
            let res_latex = latex(&simplified);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("ratsimp", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "partfrac" => {
            let detected_v =
                if let Some(maxima_rs::parser::maxima::CasCommand::Partfrac(_, ref v)) = cas_cmd {
                    Some(v.clone())
                } else {
                    None
                };
            let v = if let Some(v_str) = get_str_param(req, "variable") {
                v_str.to_string()
            } else if let Some(v_str) = detected_v {
                v_str
            } else {
                param_var(req, "variable", &detected).map_err(|e| (e, None))?
            };
            let decomp = partfrac(&expr, &v).map_err(|e| (format!("partfrac error: {e}"), None))?;
            let res_str = decomp.to_string();
            let res_latex = latex(&decomp);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new(format!("partfrac({v})"), res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "parse_maxima" | "parse_latex" => {
            let res_str = expr.to_string();
            let res_latex = latex(&expr);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("parsed", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "differentiate" => {
            let vars = resolve_vars(req, &detected).map_err(|e| (e, None))?;
            if vars.is_empty() {
                return Err(("differentiate requires at least one variable".into(), None));
            }
            let derivs: Vec<Expr> = vars.iter().map(|v| differentiate(&expr, v)).collect();
            let outputs: Vec<Output> = derivs
                .iter()
                .zip(vars.iter())
                .map(|(d, v)| {
                    Output::new(
                        format!("d/d{v}"),
                        d.to_string(),
                        format!("\\frac{{d}}{{d {v}}} = {}", latex(d)),
                    )
                })
                .collect();
            let out_json: Vec<serde_json::Value> = derivs
                .iter()
                .zip(vars.iter())
                .map(|(d, v)| {
                    serde_json::json!({
                        "variable": v,
                        "result": d.to_string(),
                        "result_latex": latex(d),
                    })
                })
                .collect();
            if let Some(first) = outputs.first() {
                resp.result = first.result.clone();
                resp.result_latex = first.result_latex.clone();
            }
            resp.outputs = outputs;
            resp.extra.insert(
                "results".into(),
                serde_json::to_value(&out_json).unwrap_or(serde_json::Value::Null),
            );
            resp.status = Status::Ok;
        }
        "integrate" => {
            let detected_v =
                if let Some(maxima_rs::parser::maxima::CasCommand::Integrate(_, ref v)) = cas_cmd {
                    Some(v.clone())
                } else {
                    None
                };
            let v = if let Some(v_str) = get_str_param(req, "variable") {
                v_str.to_string()
            } else if let Some(v_str) = detected_v {
                v_str
            } else {
                param_var(req, "variable", &detected).map_err(|e| (e, None))?
            };
            match integrate_result_with_assumptions(&expr, &v, Some(&assumptions)) {
                IntegrationResult::Solved(res) => {
                    let res_str = res.to_string();
                    let res_latex = latex(&res);
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.clone().into());
                    resp.extra
                        .insert("result_latex".into(), res_latex.clone().into());
                    resp.status = Status::Ok;
                    let is_verified = verify_integral(&expr, &res, &v);
                    resp.verified = Some(is_verified);
                    if is_verified {
                        resp.verification =
                            Some("numerical derivative matches integrand (d/dv F ≈ f)".into());
                    }
                    resp.outputs = vec![Output::new(format!("∫ d{v}"), res_str, res_latex)];
                }
                IntegrationResult::ProvenNonElementary => {
                    let res_str = format!("integrate({}, {})", expr, v);
                    let res_latex = format!("\\int {} \\, d{}", latex(&expr), v);
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.clone().into());
                    resp.extra
                        .insert("result_latex".into(), res_latex.clone().into());
                    resp.status = Status::Unevaluated;
                    resp.warnings.push(
                        "proven non-elementary: no elementary antiderivative exists (Liouville's theorem)".into(),
                    );
                    resp.verified = Some(false);
                    resp.outputs = vec![Output::new(format!("∫ d{v}"), res_str, res_latex)];
                }
                IntegrationResult::Unsupported(reason) => {
                    let res_str = format!("integrate({}, {})", expr, v);
                    let res_latex = format!("\\int {} \\, d{}", latex(&expr), v);
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.clone().into());
                    resp.extra
                        .insert("result_latex".into(), res_latex.clone().into());
                    resp.status = Status::Unevaluated;
                    resp.warnings.push(format!("unsupported: {reason}"));
                    resp.verified = Some(false);
                    resp.outputs = vec![Output::new(format!("∫ d{v}"), res_str, res_latex)];
                }
            }
        }
        "defint" => {
            let mut detected_var = None;
            let mut detected_a = None;
            let mut detected_b = None;
            if let Some(maxima_rs::parser::maxima::CasCommand::Defint(
                _,
                ref v,
                ref a_expr,
                ref b_expr,
            )) = cas_cmd
            {
                detected_var = Some(v.clone());
                detected_a = Some(a_expr.to_string());
                detected_b = Some(b_expr.to_string());
            }

            let v = if let Some(v_str) = get_str_param(req, "variable") {
                v_str.to_string()
            } else if let Some(v_str) = detected_var {
                v_str
            } else {
                param_var(req, "variable", &detected).map_err(|e| (e, None))?
            };

            let a = if let Some(a_str) = get_str_param(req, "lower") {
                parse_point_str(a_str, &req.input_format)
                    .map_err(|e| (format!("invalid lower limit '{a_str}': {e}"), None))?
            } else if let Some(a_str) = detected_a {
                parse_point_str(&a_str, &req.input_format)
                    .map_err(|e| (format!("invalid lower limit '{a_str}': {e}"), None))?
            } else {
                param_point(req, "lower", Some("0")).map_err(|e| (e, None))?
            };

            let b = if let Some(b_str) = get_str_param(req, "upper") {
                parse_point_str(b_str, &req.input_format)
                    .map_err(|e| (format!("invalid upper limit '{b_str}': {e}"), None))?
            } else if let Some(b_str) = detected_b {
                parse_point_str(&b_str, &req.input_format)
                    .map_err(|e| (format!("invalid upper limit '{b_str}': {e}"), None))?
            } else {
                param_point(req, "upper", Some("1")).map_err(|e| (e, None))?
            };

            let outcome = defint_with_assumptions(&expr, &v, &a, &b, Some(&assumptions));
            match outcome {
                DefiniteResult::Value(val) => {
                    let res_str = val.to_string();
                    let res_latex = latex(&val);
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.clone().into());
                    resp.extra
                        .insert("result_latex".into(), res_latex.clone().into());
                    resp.outputs = vec![Output::new(
                        format!("∫_{{{}}}^{{{}}} d{v}", a, b),
                        res_str,
                        res_latex,
                    )];
                    resp.status = Status::Ok;
                    let is_verified = verify_defint(&expr, &val, &v, &a, &b);
                    resp.verified = Some(is_verified);
                    if is_verified {
                        resp.verification =
                            Some("composite Simpson numerical quadrature matches analytical definite integral".into());
                    }
                }
                DefiniteResult::Divergent => {
                    resp.status = Status::Divergent;
                    resp.result = "divergent".into();
                    resp.result_latex = "\\text{divergent}".into();
                    resp.warnings.push(
                        "integral diverges (real pole in interval or divergent bound)".into(),
                    );
                    resp.outputs = vec![Output::new(
                        format!("∫_{{{}}}^{{{}}} d{v}", a, b),
                        "divergent",
                        "\\text{divergent}",
                    )];
                }
                DefiniteResult::Unevaluated => {
                    resp.status = Status::Unevaluated;
                    resp.result = "unevaluated".into();
                    resp.result_latex = "\\text{unevaluated}".into();
                    resp.warnings
                        .push("could not compute closed-form definite integral".into());
                    resp.outputs = vec![Output::new(
                        format!("∫_{{{}}}^{{{}}} d{v}", a, b),
                        "unevaluated",
                        "\\text{unevaluated}",
                    )];
                }
            }
        }
        "limit" => {
            let (detected_v, detected_pt, detected_dir) = match cas_cmd {
                Some(maxima_rs::parser::maxima::CasCommand::Limit(_, ref v, ref pt)) => {
                    (Some(v.clone()), Some(pt.clone()), None)
                }
                Some(maxima_rs::parser::maxima::CasCommand::LimitDir(_, ref v, ref pt, d)) => {
                    (Some(v.clone()), Some(pt.clone()), Some(d))
                }
                _ => (None, None, None),
            };
            let v = if let Some(v_str) = get_str_param(req, "variable") {
                v_str.to_string()
            } else if let Some(v_str) = detected_v {
                v_str
            } else {
                param_var(req, "variable", &detected).map_err(|e| (e, None))?
            };
            let pt = if let Some(pt_str) = get_str_param(req, "point") {
                parse_point_str(pt_str, &req.input_format)
                    .map_err(|e| (format!("invalid limit point '{pt_str}': {e}"), None))?
            } else if let Some(p) = detected_pt {
                p
            } else {
                param_point(req, "point", Some("0")).map_err(|e| (e, None))?
            };
            let dir = if let Some(d_str) = get_str_param(req, "dir") {
                match d_str.trim() {
                    "plus" => maxima_rs::limit::LimitDir::Plus,
                    "minus" => maxima_rs::limit::LimitDir::Minus,
                    "both" | "" => maxima_rs::limit::LimitDir::Both,
                    other => {
                        return Err((
                            format!(
                                "invalid limit direction '{other}'; expected both, plus, or minus"
                            ),
                            None,
                        ));
                    }
                }
            } else if let Some(d) = detected_dir {
                d
            } else {
                maxima_rs::limit::LimitDir::Both
            };
            let pt_str = pt.to_string();
            match maxima_rs::limit::limit_dir_with_assumptions(
                &expr,
                &v,
                &pt,
                dir,
                Some(&assumptions),
            ) {
                Some(lim) => {
                    let res_str = lim.to_string();
                    let res_latex = latex(&lim);
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.clone().into());
                    resp.extra
                        .insert("result_latex".into(), res_latex.clone().into());
                    resp.outputs = vec![Output::new(
                        format!("lim({v} → {pt_str})"),
                        res_str,
                        res_latex,
                    )];
                    resp.status = Status::Ok;
                }
                None => {
                    resp.status = Status::NoSolution;
                    resp.result = "no limit found".into();
                    resp.result_latex = "\\text{undefined or indeterminate}".into();
                    resp.warnings
                        .push("could not determine closed-form asymptotic limit".into());
                    resp.outputs = vec![Output::new(
                        format!("lim({v} → {pt_str})"),
                        "no limit found",
                        "\\text{indeterminate}",
                    )];
                }
            }
        }
        "taylor" => {
            let (detected_v, detected_c, detected_order) =
                if let Some(maxima_rs::parser::maxima::CasCommand::Taylor(_, ref v, ref c, o)) =
                    cas_cmd
                {
                    (Some(v.clone()), Some(c.clone()), Some(o))
                } else {
                    (None, None, None)
                };
            let v = if let Some(v_str) = get_str_param(req, "variable") {
                v_str.to_string()
            } else if let Some(v_str) = detected_v {
                v_str
            } else {
                param_var(req, "variable", &detected).map_err(|e| (e, None))?
            };
            let center = if let Some(c_str) = get_str_param(req, "center") {
                parse_point_str(c_str, &req.input_format)
                    .map_err(|e| (format!("invalid center '{c_str}': {e}"), None))?
            } else if let Some(c) = detected_c {
                c
            } else {
                param_point(req, "center", Some("0")).map_err(|e| (e, None))?
            };
            let order = if let Some(ord) = detected_order {
                param_int(req, "order", ord).map_err(|e| (e, None))?
            } else {
                param_int(req, "order", 5).map_err(|e| (e, None))?
            };
            if !(0..=64).contains(&order) {
                return Err((
                    format!("taylor order must be between 0 and 64, got {order}"),
                    None,
                ));
            }
            match taylor(&expr, &v, &center, order) {
                Some(series_expr) => {
                    let (base_str, base_latex) = if center.is_zero() {
                        (v.clone(), v.clone())
                    } else {
                        (
                            format!("({v} - {center})"),
                            format!("\\left({v} - {}\\right)", latex(&center)),
                        )
                    };
                    let res_str = format!("{series_expr} + O({base_str}^{})", order + 1);
                    let res_latex = format!(
                        "{} + \\mathcal{{O}}\\left({base_latex}^{{{}}}\\right)",
                        latex(&series_expr),
                        order + 1
                    );
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.clone().into());
                    resp.extra
                        .insert("result_latex".into(), res_latex.clone().into());
                    resp.outputs = vec![Output::new(
                        format!("taylor({v}, order={order})"),
                        res_str,
                        res_latex,
                    )];
                    resp.status = Status::Ok;
                }
                None => {
                    resp.status = Status::NoSolution;
                    resp.result = "expansion failed".into();
                    resp.result_latex = "\\text{expansion failed}".into();
                    resp.warnings
                        .push("could not expand series around specified center".into());
                    resp.outputs =
                        vec![Output::new("taylor", "expansion failed", "\\text{failed}")];
                }
            }
        }
        "solve" => {
            let detected_v =
                if let Some(maxima_rs::parser::maxima::CasCommand::Solve(_, ref v)) = cas_cmd {
                    Some(v.clone())
                } else {
                    None
                };
            let v = if let Some(v_str) = get_str_param(req, "variable") {
                v_str.to_string()
            } else if let Some(v_str) = detected_v {
                v_str
            } else {
                param_var(req, "variable", &detected).map_err(|e| (e, None))?
            };
            let solution_set = solve(&expr, &v);
            let is_complete = solution_set.is_complete();
            let roots = solution_set.into_vec();
            if roots.is_empty() {
                resp.status = Status::NoSolution;
                resp.result = "no closed-form roots found".into();
                resp.result_latex = "\\emptyset".into();
                resp.outputs = vec![Output::new(v.clone(), "no roots", "\\emptyset")];
            } else {
                let all_verified = roots.iter().all(|r| verify_root(&expr, &v, r));
                let outputs: Vec<Output> = roots
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        Output::new(
                            format!("{v}{}", subscript(i + 1)),
                            r.to_string(),
                            format!("{v}_{{{}}} = {}", i + 1, latex(r)),
                        )
                    })
                    .collect();
                let joined_str = roots
                    .iter()
                    .map(|r| r.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                let joined_latex = roots.iter().map(latex).collect::<Vec<_>>().join(", ");
                resp.result = joined_str.clone();
                resp.result_latex = joined_latex.clone();
                resp.extra.insert("result".into(), joined_str.into());
                resp.extra
                    .insert("result_latex".into(), joined_latex.into());
                resp.outputs = outputs;
                if is_complete {
                    resp.status = Status::Ok;
                } else {
                    resp.status = Status::Partial;
                    resp.warnings.push(
                        "partial factorization: higher-degree irreducible factors remain".into(),
                    );
                }
                resp.verified = Some(all_verified);
                if all_verified {
                    resp.verification =
                        Some("all found roots back-substitute to zero residual".into());
                }
            }
        }
        "ode2" => {
            let (detected_dep, detected_indep) =
                if let Some(maxima_rs::parser::maxima::CasCommand::Ode2(_, ref dep, ref indep)) =
                    cas_cmd
                {
                    (Some(dep.clone()), Some(indep.clone()))
                } else {
                    (None, None)
                };
            let dep = if let Some(d_str) = get_str_param(req, "dependent") {
                d_str.to_string()
            } else if let Some(d_str) = detected_dep {
                d_str
            } else {
                param_var(req, "dependent", &["y".to_string()]).map_err(|e| (e, None))?
            };
            let indep = if let Some(i_str) = get_str_param(req, "variable") {
                i_str.to_string()
            } else if let Some(i_str) = detected_indep {
                i_str
            } else {
                param_var(req, "variable", &detected).map_err(|e| (e, None))?
            };
            match ode2(&expr, &dep, &indep) {
                Some(sol) => {
                    let res_str = format!("{dep} = {}", sol.solution);
                    let res_latex = format!("{dep} = {}", latex(&sol.solution));
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.clone().into());
                    resp.extra
                        .insert("result_latex".into(), res_latex.clone().into());
                    resp.extra.insert(
                        "constants".into(),
                        serde_json::to_value(&sol.constants).unwrap_or(serde_json::Value::Null),
                    );
                    resp.outputs = vec![Output::new(format!("{dep}({indep})"), res_str, res_latex)];
                    resp.status = Status::Ok;
                    let is_verified = verify_ode(&expr, &sol.solution, &dep, &indep);
                    resp.verified = Some(is_verified);
                    if is_verified {
                        resp.verification = Some(
                            "ODE solution satisfies differential equation at sample points".into(),
                        );
                    }
                }
                None => {
                    resp.status = Status::NoSolution;
                    resp.result = "no ODE solution found".into();
                    resp.result_latex = "\\text{no solution}".into();
                    resp.warnings
                        .push("ODE form not recognized or non-integrable".into());
                    resp.outputs = vec![Output::new(
                        format!("{dep}({indep})"),
                        "no solution",
                        "\\text{no solution}",
                    )];
                }
            }
        }
        "gradient" => {
            let vars = resolve_vars(req, &detected).map_err(|e| (e, None))?;
            if vars.is_empty() {
                return Err(("gradient requires at least one variable".into(), None));
            }
            let var_refs: Vec<&str> = vars.iter().map(|s| s.as_str()).collect();
            let grads = gradient(&expr, &var_refs);
            let outputs: Vec<Output> = grads
                .iter()
                .zip(vars.iter())
                .map(|(g, v)| {
                    Output::new(
                        format!("∂f/∂{v}"),
                        g.to_string(),
                        format!("\\frac{{\\partial f}}{{\\partial {v}}} = {}", latex(g)),
                    )
                })
                .collect();
            let out_json: Vec<serde_json::Value> = grads
                .iter()
                .zip(vars.iter())
                .map(|(g, v)| {
                    serde_json::json!({
                        "variable": v,
                        "result": g.to_string(),
                        "result_latex": latex(g),
                    })
                })
                .collect();
            if let Some(first) = outputs.first() {
                resp.result = first.result.clone();
                resp.result_latex = first.result_latex.clone();
            }
            resp.outputs = outputs;
            resp.extra.insert(
                "results".into(),
                serde_json::to_value(&out_json).unwrap_or(serde_json::Value::Null),
            );
            resp.status = Status::Ok;
        }
        "jacobian" | "hessian" => {
            let vars = resolve_vars(req, &detected).map_err(|e| (e, None))?;
            if vars.is_empty() {
                return Err((
                    format!("{} requires at least one variable", req.operation),
                    None,
                ));
            }
            let var_refs: Vec<&str> = vars.iter().map(|s| s.as_str()).collect();
            let matrix = match req.operation.as_str() {
                "jacobian" => {
                    if let Some(ref vec_exprs) = vector_exprs {
                        jacobian(vec_exprs, &var_refs)
                    } else if let Expr::Matrix(ref rows) = expr {
                        let flat: Vec<Expr> = rows.iter().flatten().cloned().collect();
                        jacobian(&flat, &var_refs)
                    } else {
                        jacobian(std::slice::from_ref(&expr), &var_refs)
                    }
                }
                _ => hessian(&expr, &var_refs),
            };
            let matrix_latex = format_matrix_latex(&matrix);
            let matrix_str = format_matrix_string(&matrix);
            let rows: Vec<Vec<serde_json::Value>> = matrix
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|e| {
                            serde_json::json!({
                                "result": e.to_string(),
                                "result_latex": latex(e),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
            resp.result = matrix_str.clone();
            resp.result_latex = matrix_latex.clone();
            resp.extra
                .insert("result".into(), matrix_str.clone().into());
            resp.extra
                .insert("result_latex".into(), matrix_latex.clone().into());
            resp.extra.insert(
                "matrix".into(),
                serde_json::to_value(&rows).unwrap_or(serde_json::Value::Null),
            );
            resp.extra.insert(
                "vars".into(),
                serde_json::to_value(&vars).unwrap_or(serde_json::Value::Null),
            );
            resp.outputs = vec![Output::new(req.operation.clone(), matrix_str, matrix_latex)];
            resp.status = Status::Ok;
        }
        "cse" => {
            let opt = optimize(&expr, &sat_cfg);
            let cse = eliminate_common_subexprs(&[opt]);
            let bindings: Vec<CseBinding> = cse
                .bindings
                .iter()
                .map(|b| CseBinding {
                    name: b.name.clone(),
                    expr: b.expr.to_string(),
                    latex: latex(&b.expr),
                })
                .collect();
            let outputs: Vec<String> = cse.outputs.iter().map(|e| e.to_string()).collect();
            let out_latex: Vec<String> = cse.outputs.iter().map(latex).collect();
            resp.extra.insert(
                "bindings".into(),
                serde_json::to_value(&bindings).unwrap_or(serde_json::Value::Null),
            );
            resp.extra.insert(
                "outputs".into(),
                serde_json::to_value(&outputs).unwrap_or(serde_json::Value::Null),
            );
            resp.extra.insert(
                "outputs_latex".into(),
                serde_json::to_value(&out_latex).unwrap_or(serde_json::Value::Null),
            );
            let res_str = outputs.join(", ");
            let res_latex = out_latex.join(", ");
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("cse_output", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "rust_code" => {
            let float_type = parse_float_type(req).map_err(|e| (e, None))?;
            let vars = resolve_vars(req, &detected).map_err(|e| (e, None))?;
            validate_rust_idents(&vars).map_err(|e| (e, None))?;
            let var_refs: Vec<&str> = vars.iter().map(|s| s.as_str()).collect();
            let opt = optimize(&expr, &sat_cfg);
            let code = emit_rust_fn(&opt, &var_refs, "compute", float_type);
            resp.rust_code = Some(code.clone());
            let res_str = opt.to_string();
            let res_latex = latex(&opt);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.extra
                .insert("variables".into(), serde_json::json!(vars));
            resp.outputs = vec![Output::new("rust_code", code, res_latex)];
            resp.status = Status::Ok;
        }
        "rust_gradient" => {
            let float_type = parse_float_type(req).map_err(|e| (e, None))?;
            let vars = resolve_vars(req, &detected).map_err(|e| (e, None))?;
            if vars.is_empty() {
                return Err(("rust_gradient requires at least one variable".into(), None));
            }
            validate_rust_idents(&vars).map_err(|e| (e, None))?;
            let var_refs: Vec<&str> = vars.iter().map(|s| s.as_str()).collect();
            let (opt_val, opt_grads) = optimize_gradient(&expr, &var_refs, &sat_cfg);
            let mut all_exprs = Vec::with_capacity(1 + opt_grads.len());
            all_exprs.push(opt_val.clone());
            all_exprs.extend(opt_grads.clone());

            let cse = eliminate_common_subexprs(&all_exprs);
            let cfg = CodegenConfig { float_type };
            let ty = match float_type {
                FloatType::F64 => "f64",
                FloatType::F32 => "f32",
            };
            let mut bindings = String::new();
            for b in &cse.bindings {
                let ts = maxima_rs::codegen::emit_expr(&b.expr, &cfg);
                bindings.push_str(&format!("        let {} = {};\n", b.name, ts));
            }
            let val_ts = maxima_rs::codegen::emit_expr(&cse.outputs[0], &cfg);
            let grad_elems = cse.outputs[1..]
                .iter()
                .map(|e| maxima_rs::codegen::emit_expr(e, &cfg).to_string())
                .collect::<Vec<_>>()
                .join(", ");
            let params = vars
                .iter()
                .map(|v| format!("{}: {}", v, ty))
                .collect::<Vec<_>>()
                .join(", ");
            let n = vars.len();
            let code = format!(
                "pub fn compute_gradient({params}) -> ({ty}, [{ty}; {n}]) {{\n{bindings}        ({val_ts}, [{grad_elems}])\n    }}"
            );
            resp.rust_code = Some(code.clone());
            let res_str = format!(
                "value: {}, gradient: [{}]",
                opt_val,
                opt_grads
                    .iter()
                    .map(|g| g.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let res_latex = format!(
                "f = {}, \\quad \\nabla f = \\begin{{pmatrix}} {} \\end{{pmatrix}}",
                latex(&opt_val),
                opt_grads
                    .iter()
                    .map(latex)
                    .collect::<Vec<_>>()
                    .join(" \\\\ ")
            );
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.into());
            resp.extra.insert("result_latex".into(), res_latex.into());
            resp.outputs = vec![Output::new(
                "rust_gradient",
                code,
                resp.result_latex.clone(),
            )];
            resp.status = Status::Ok;
        }
        "evaluate" => {
            let env = parse_env(&req.env).map_err(|e| (e, None))?;
            let val = expr.eval(&env).ok_or_else(|| {
                (
                    "evaluation failed (undefined variable or domain error)".to_string(),
                    None,
                )
            })?;
            let res_str = format!("{:.10}", val);
            let res_latex = latex_const(val);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("value", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "determinant" => {
            let mat = Matrix::from_expr(&expr).map_err(|e| (e.to_string(), None))?;
            let det = determinant(&mat).map_err(|e| (e.to_string(), None))?;
            let res_str = det.to_string();
            let res_latex = latex(&det);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("determinant", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "invert" => {
            let mat = Matrix::from_expr(&expr).map_err(|e| (e.to_string(), None))?;
            let inv = invert(&mat).map_err(|e| (e.to_string(), None))?;
            let inv_expr = inv.to_expr();
            let res_str = inv_expr.to_string();
            let res_latex = latex(&inv_expr);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("invert", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "charpoly" => {
            let mat = Matrix::from_expr(&expr).map_err(|e| (e.to_string(), None))?;
            let v = param_var(req, "variable", &[]).unwrap_or_else(|_| "%lambda".to_string());
            let cp = charpoly(&mat, &v).map_err(|e| (e.to_string(), None))?;
            let res_str = cp.to_string();
            let res_latex = latex(&cp);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new(format!("charpoly({v})"), res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "trace" => {
            let mat = Matrix::from_expr(&expr).map_err(|e| (e.to_string(), None))?;
            let tr = trace(&mat).map_err(|e| (e.to_string(), None))?;
            let res_str = tr.to_string();
            let res_latex = latex(&tr);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("trace", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "eigenvalues" => {
            let mat = Matrix::from_expr(&expr).map_err(|e| (e.to_string(), None))?;
            let evs = eigenvalues(&mat).map_err(|e| (e.to_string(), None))?;
            let res_str = format!(
                "[{}]",
                evs.iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let res_latex = format!(
                "\\left[ {} \\right]",
                evs.iter().map(latex).collect::<Vec<_>>().join(", ")
            );
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("eigenvalues", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "rectform" => {
            let res = rectform_expr(&expr);
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("rectform", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "polarform" => {
            let res = polarform_expr(&expr);
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("polarform", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "realpart" => {
            let res = realpart(&expr);
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("realpart", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "imagpart" => {
            let res = imagpart(&expr);
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("imagpart", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "conjugate" => {
            let res = conjugate(&expr);
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("conjugate", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "carg" => {
            let res = carg(&expr);
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("carg", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "cabs" => {
            let res = cabs(&expr);
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("cabs", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "residue" => {
            let v = param_var(req, "variable", &[]).unwrap_or_else(|_| "z".to_string());
            let pt = param_point(req, "point", Some("0")).map_err(|e| (e, None))?;
            let res = residue(&expr, &v, &pt).map_err(|e| (e, None))?;
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new(
                format!("residue({v}={pt})"),
                res_str,
                res_latex,
            )];
            resp.status = Status::Ok;
        }
        "adjoint" => {
            let mat = Matrix::from_expr(&expr).map_err(|e| (format!("{e}"), None))?;
            let adj = adjoint(&mat).map_err(|e| (format!("{e}"), None))?;
            let res_expr = adj.to_expr();
            let res_str = format_matrix_string(&adj.data);
            let res_latex = latex(&res_expr);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("adjoint", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "transpose" => {
            let mat = Matrix::from_expr(&expr).map_err(|e| (format!("{e}"), None))?;
            let tr = mat.transpose();
            let res_expr = tr.to_expr();
            let res_str = format_matrix_string(&tr.data);
            let res_latex = latex(&res_expr);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("transpose", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "laplace" => {
            let (t_var, s_var) =
                if let Some(maxima_rs::parser::maxima::CasCommand::Laplace(_, ref t, ref s)) =
                    cas_cmd
                {
                    (t.clone(), s.clone())
                } else {
                    let t = param_var(req, "t", &[]).unwrap_or_else(|_| "t".to_string());
                    let s = param_var(req, "s", &[]).unwrap_or_else(|_| "s".to_string());
                    (t, s)
                };
            let res = maxima_rs::transform::try_laplace(&expr, &t_var, &s_var)
                .map_err(|e| (format!("{e}"), None))?;
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("laplace", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "ilt" => {
            let (s_var, t_var) = if let Some(maxima_rs::parser::maxima::CasCommand::Ilt(
                _,
                ref s,
                ref t,
            )) = cas_cmd
            {
                (s.clone(), t.clone())
            } else {
                let s = param_var(req, "s", &[]).unwrap_or_else(|_| "s".to_string());
                let t = param_var(req, "t", &[]).unwrap_or_else(|_| "t".to_string());
                (s, t)
            };
            let res = maxima_rs::transform::try_ilt(&expr, &s_var, &t_var)
                .map_err(|e| (format!("{e}"), None))?;
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("ilt", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "ic1" => {
            let (x_var, x0, y0) =
                if let Some(maxima_rs::parser::maxima::CasCommand::Ic1(_, ref x, ref x0, ref y0)) =
                    cas_cmd
                {
                    (x.clone(), x0.clone(), y0.clone())
                } else {
                    let x = param_var(req, "variable", &[]).unwrap_or_else(|_| "x".to_string());
                    let x0 = param_point(req, "x0", Some("0")).map_err(|e| (e, None))?;
                    let y0 = param_point(req, "y0", Some("1")).map_err(|e| (e, None))?;
                    (x, x0, y0)
                };
            let res =
                maxima_rs::transform::ic1(&expr, &x_var, "_C1", &x0, &y0).map_err(|e| (e, None))?;
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("ic1", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "ic2" => {
            let (x_var, x0, y0, dy0) = if let Some(maxima_rs::parser::maxima::CasCommand::Ic2(
                _,
                ref x,
                ref x0,
                ref y0,
                ref dy0,
            )) = cas_cmd
            {
                (x.clone(), x0.clone(), y0.clone(), dy0.clone())
            } else {
                let x = param_var(req, "variable", &[]).unwrap_or_else(|_| "x".to_string());
                let x0 = param_point(req, "x0", Some("0")).map_err(|e| (e, None))?;
                let y0 = param_point(req, "y0", Some("1")).map_err(|e| (e, None))?;
                let dy0 = param_point(req, "dy0", Some("0")).map_err(|e| (e, None))?;
                (x, x0, y0, dy0)
            };
            let res = maxima_rs::transform::ic2(&expr, &x_var, "_C1", "_C2", &x0, &y0, &dy0)
                .map_err(|e| (e, None))?;
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("ic2", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "bc2" => {
            let (x_var, x0, y0, x1, y1) = if let Some(maxima_rs::parser::maxima::CasCommand::Bc2(
                _,
                ref x,
                ref x0,
                ref y0,
                ref x1,
                ref y1,
            )) = cas_cmd
            {
                (x.clone(), x0.clone(), y0.clone(), x1.clone(), y1.clone())
            } else {
                let x = param_var(req, "variable", &[]).unwrap_or_else(|_| "x".to_string());
                let x0 = param_point(req, "x0", Some("0")).map_err(|e| (e, None))?;
                let y0 = param_point(req, "y0", Some("0")).map_err(|e| (e, None))?;
                let x1 = param_point(req, "x1", Some("1")).map_err(|e| (e, None))?;
                let y1 = param_point(req, "y1", Some("1")).map_err(|e| (e, None))?;
                (x, x0, y0, x1, y1)
            };
            let res =
                maxima_rs::transform::bc2(&expr, &x_var, "_C1", "_C2", (&x0, &y0), (&x1, &y1))
                    .map_err(|e| (e, None))?;
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("bc2", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "bfloat" => {
            let prec = if let Some(maxima_rs::parser::maxima::CasCommand::Bfloat(_, p)) = cas_cmd {
                p
            } else {
                req.params
                    .get("fpprec")
                    .and_then(|v| {
                        v.as_u64()
                            .map(|n| n as usize)
                            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<usize>().ok()))
                    })
                    .unwrap_or(32)
            };
            let res_expr = maxima_rs::bfloat::bfloat(&expr, Some(prec.clamp(1, 200)));
            let res_str = res_expr.to_string();
            let res_latex = latex(&res_expr);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new("bfloat", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "orthopoly" => {
            let (kind, deg, arg) = if let Some(maxima_rs::parser::maxima::CasCommand::Orthopoly(
                ref k,
                d,
                ref x_expr,
            )) = cas_cmd
            {
                (k.clone(), d, x_expr.clone())
            } else {
                let k = req
                    .params
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("legendre_p")
                    .to_string();
                let d = req
                    .params
                    .get("degree")
                    .and_then(|v| {
                        v.as_u64()
                            .map(|n| n as usize)
                            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<usize>().ok()))
                    })
                    .unwrap_or(3);
                (k, d, expr.clone())
            };
            if deg > 100 {
                return Err((format!("orthopoly degree {deg} exceeds maximum 100"), None));
            }
            let res = match kind.as_str() {
                "legendre_p" => maxima_rs::specfn::orthopoly::legendre_p_poly(deg, &arg),
                "chebyshev_t" => maxima_rs::specfn::orthopoly::chebyshev_t_poly(deg, &arg),
                "chebyshev_u" => maxima_rs::specfn::orthopoly::chebyshev_u_poly(deg, &arg),
                "hermite_h" => maxima_rs::specfn::orthopoly::hermite_h_poly(deg, &arg),
                "laguerre_l" => maxima_rs::specfn::orthopoly::laguerre_l_poly(deg, &arg),
                other => return Err((format!("unknown orthopoly kind: {other}"), None)),
            };
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new(format!("{kind}({deg})"), res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "gamma_incomplete" | "binomial" | "specfn" => {
            let ctx = maxima_rs::simp::SimpContext::default();
            let res = maxima_rs::simp::simp_with_ctx(&expr, &ctx);
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new(req.operation.clone(), res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "assume" => {
            let raw = req.expression.trim();
            let inner = raw
                .strip_prefix("assume(")
                .and_then(|s| s.strip_suffix(')'))
                .unwrap_or(raw);
            let (lhs, cmp, rhs) = parse_relation(inner).map_err(|e| (e, None))?;
            assumptions = assumptions
                .assume_rel(lhs.clone(), cmp, rhs.clone())
                .map_err(|e| (e.to_string(), None))?;
            if let Some(ref mut ctx) = session_ctx {
                let fact_str = inner.trim().to_string();
                if !ctx.facts.contains(&fact_str) {
                    if ctx.facts.len() >= MAX_SESSION_FACTS {
                        return Err((
                            format!("too many session facts (maximum is {MAX_SESSION_FACTS})"),
                            None,
                        ));
                    }
                    ctx.facts.push(fact_str);
                }
            }
            let sign = format!("{:?}", assumptions.csign(&lhs)).to_lowercase();
            let res_str = format!("[{lhs} {cmp:?} {rhs}] (csign({lhs}) = {sign})");
            resp.result = res_str.clone();
            resp.result_latex = format!(r"\text{{{res_str}}}");
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.outputs = vec![Output::new(
                "assume",
                res_str.clone(),
                resp.result_latex.clone(),
            )];
            resp.status = Status::Ok;
        }
        "is" => {
            let raw = req.expression.trim();
            let inner = raw
                .strip_prefix("is(")
                .and_then(|s| s.strip_suffix(')'))
                .unwrap_or(raw);
            let (lhs, cmp, rhs) = parse_relation(inner).map_err(|e| (e, None))?;
            let pred = assumptions.is(&lhs, cmp, &rhs);
            let res_str = match pred {
                PredicateResult::True => "true",
                PredicateResult::False => "false",
                PredicateResult::Unknown => "unknown",
            }
            .to_string();
            resp.result = res_str.clone();
            resp.result_latex = format!(r"\text{{{res_str}}}");
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.outputs = vec![Output::new("is", res_str, resp.result_latex.clone())];
            resp.status = Status::Ok;
        }
        "csign" => {
            let sign = assumptions.csign(&expr);
            let res_str = format!("{sign:?}").to_lowercase();
            resp.result = res_str.clone();
            resp.result_latex = format!(r"\text{{{res_str}}}");
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.outputs = vec![Output::new("csign", res_str, resp.result_latex.clone())];
            resp.status = Status::Ok;
        }
        "trigexpand" | "trigreduce" | "trigsimp" | "radcan" | "demoivre" | "exponentialize" => {
            let res = match op_name {
                "trigexpand" => trigexpand(&expr),
                "trigreduce" => trigreduce(&expr),
                "trigsimp" => trigsimp(&expr),
                "radcan" => radcan(&expr),
                "demoivre" => demoivre(&expr),
                _ => exponentialize(&expr),
            };
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.extra
                .insert("result_latex".into(), res_latex.clone().into());
            resp.outputs = vec![Output::new(op_name, res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "num" | "denom" => {
            let (n, d) = num_denom(&expr).map_err(|e| (format!("{op_name} error: {e}"), None))?;
            let res = if op_name == "num" { n } else { d };
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.outputs = vec![Output::new(op_name, res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "float" => {
            let res = eval_float(&expr).ok_or_else(|| {
                (
                    "expression cannot be evaluated to a constant float".to_string(),
                    None,
                )
            })?;
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.outputs = vec![Output::new("float", res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "subst" | "divide" | "quotient" | "remainder" | "sum" | "product" => {
            let res = if let Some(cmd) = cas_cmd.as_ref() {
                maxima_rs::parser::maxima::execute_cas(cmd)
                    .ok_or_else(|| (format!("{op_name} evaluation failed"), None))?
            } else {
                match op_name {
                    "subst" => {
                        let var = param_var(req, "variable", &detected).map_err(|e| (e, None))?;
                        let val = param_point(req, "value", Some("0")).map_err(|e| (e, None))?;
                        let raw = maxima_rs::maxima_ops::subst_expr(&val, &var, &expr);
                        maxima_rs::poly::ratsimp(&raw).unwrap_or(raw)
                    }
                    "divide" => {
                        let divisor =
                            param_point(req, "divisor", Some("x - 1")).map_err(|e| (e, None))?;
                        let var = get_str_param(req, "variable").map(|s| s.to_string());
                        let (quot, rem) =
                            maxima_rs::maxima_ops::poly_divide(&expr, &divisor, var.as_deref())
                                .map_err(|e| (format!("divide failed: {e}"), None))?;
                        Expr::matrix(vec![vec![quot, rem]])
                    }
                    "sum" | "product" => {
                        let var = param_var(req, "variable", &detected).map_err(|e| (e, None))?;
                        let lo = param_point(req, "lower", Some("1")).map_err(|e| (e, None))?;
                        let hi = param_point(req, "upper", Some("5")).map_err(|e| (e, None))?;
                        let is_product = op_name == "product";
                        maxima_rs::maxima_ops::eval_finite_aggregate(
                            &expr, &var, &lo, &hi, is_product,
                        )
                        .map_err(|e| (format!("{op_name} evaluation failed: {e}"), None))?
                    }
                    _ => {
                        return Err((
                            format!("{op_name} requires Maxima function call syntax"),
                            None,
                        ));
                    }
                }
            };
            let res_str = res.to_string();
            let res_latex = latex(&res);
            resp.result = res_str.clone();
            resp.result_latex = res_latex.clone();
            resp.extra.insert("result".into(), res_str.clone().into());
            resp.outputs = vec![Output::new(op_name, res_str, res_latex)];
            resp.status = Status::Ok;
        }
        "algsys" => {
            let eqs: Vec<Expr> = vector_exprs.unwrap_or_else(|| vec![expr.clone()]);
            let vars = resolve_vars(req, &detected).map_err(|e| (e, None))?;
            let var_refs: Vec<&str> = vars.iter().map(String::as_str).collect();
            match maxima_rs::solve::algsys(&eqs, &var_refs) {
                Some(solutions) if !solutions.is_empty() => {
                    let sol_strings: Vec<String> = solutions
                        .iter()
                        .map(|sol| {
                            let pairs: Vec<String> =
                                sol.iter().map(|(v, val)| format!("{v} = {val}")).collect();
                            format!("[{}]", pairs.join(", "))
                        })
                        .collect();
                    let sol_latexes: Vec<String> = solutions
                        .iter()
                        .map(|sol| {
                            let pairs: Vec<String> = sol
                                .iter()
                                .map(|(v, val)| format!("{v} = {}", latex(val)))
                                .collect();
                            format!(r"\left[{}\right]", pairs.join(", "))
                        })
                        .collect();
                    let res_str = format!("[{}]", sol_strings.join(", "));
                    let res_latex = format!(r"\left[{}\right]", sol_latexes.join(r",\; "));
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.into());
                    resp.outputs = solutions
                        .iter()
                        .enumerate()
                        .map(|(i, _)| {
                            Output::new(
                                format!("solution {}", i + 1),
                                sol_strings[i].clone(),
                                sol_latexes[i].clone(),
                            )
                        })
                        .collect();
                    resp.status = Status::Ok;
                }
                Some(_) => {
                    resp.result = "[]".into();
                    resp.result_latex = r"\emptyset".into();
                    resp.outputs = vec![Output::new("algsys", "[]", r"\emptyset")];
                    resp.status = Status::NoSolution;
                }
                None => {
                    resp.result = "algsys(...)".into();
                    resp.result_latex = r"\text{algsys (unevaluated)}".into();
                    resp.warnings
                        .push("System could not be solved in closed form within budget".into());
                    resp.status = Status::Unevaluated;
                }
            }
        }
        "tex" => {
            let tex = format!("$${}$$", maxima_rs::latex::to_mactex(&expr));
            resp.result = tex.clone();
            resp.result_latex = maxima_rs::latex::to_mactex(&expr);
            resp.outputs = vec![Output::new("tex", tex, resp.result_latex.clone())];
            resp.status = Status::Ok;
        }
        "displa2d" => {
            let rendered =
                maxima_rs::display::render_2d(&expr, true, 79, &std::collections::BTreeMap::new());
            resp.result = rendered.clone();
            resp.result_latex = r"\text{2D}".to_string();
            resp.outputs = vec![Output::new("displa2d", rendered, latex(&expr))];
            resp.status = Status::Ok;
        }
        "grind" => {
            let g = maxima_rs::display::to_grind(&expr);
            let l = latex(&expr);
            resp.result = g.clone();
            resp.result_latex = l.clone();
            resp.outputs = vec![Output::new("grind", g, l)];
            resp.status = Status::Ok;
        }
        "fortran" => {
            let f = maxima_rs::display::to_fortran(&expr, 6);
            resp.result = f.clone();
            resp.result_latex = latex(&expr);
            resp.rust_code = Some(f.clone());
            resp.outputs = vec![Output::new("fortran", f, latex(&expr))];
            resp.status = Status::Ok;
        }
        "linsolve" | "eliminate" | "allroots" | "realroots" | "find_root" | "nfloat"
        | "desolve" | "echelon" | "triangularize" | "rank" | "nullspace" | "lu_factor"
        | "cholesky" | "eigenvectors" | "matrixexp" | "fourier_elim" | "minimize_lp"
        | "maximize_lp" | "solve_rec" | "rk" | "fft" | "inverse_fft" | "stats_summary" => {
            let mut session = maxima_rs::eval::Session::new();
            let raw = req.expression.trim();
            let cmd_str = if op_name == "stats_summary" {
                format!(
                    "[mean({raw}), var({raw}), var1({raw}), std({raw}), std1({raw}), median({raw})]"
                )
            } else if raw.starts_with(&format!("{op_name}(")) {
                raw.to_string()
            } else if matches!(op_name, "linsolve" | "eliminate" | "fourier_elim")
                && !req.variables.is_empty()
            {
                let vlist = req.variables.join(", ");
                format!("{op_name}({raw}, [{vlist}])")
            } else {
                format!("{op_name}({raw})")
            };
            match session.eval_str(&cmd_str) {
                Ok(val) => {
                    let res_str = val.to_maxima_string();
                    let res_latex = val
                        .as_expr()
                        .map(|e| latex(&e))
                        .unwrap_or_else(|| format!(r"\text{{{}}}", res_str.replace('_', r"\_")));
                    resp.result = res_str.clone();
                    resp.result_latex = res_latex.clone();
                    resp.extra.insert("result".into(), res_str.clone().into());
                    resp.outputs = vec![Output::new(op_name, res_str, res_latex)];
                    resp.status = Status::Ok;
                }
                Err(e) => {
                    return Err((format!("{op_name} failed: {e}"), None));
                }
            }
        }
        other => return Err((format!("unknown operation: {other}"), None)),
    }

    if let Some(mut ctx) = session_ctx {
        if !matches!(op_name, "assume" | "is" | "provenance")
            && resp.status != Status::Error
            && !resp.result.is_empty()
        {
            record_session_output(&mut ctx, &resp.result);
        }
        resp.session_context = Some(ctx);
    }

    resp.elapsed_ms = start.elapsed().as_millis() as u64;
    Ok(())
}

/// Sample expressions for offline Canvas/SVG plotting (`plot2d` & `plot3d`).
pub fn plot(req: &PlotRequest) -> Result<PlotResponse, String> {
    if req.exprs.is_empty() || req.exprs.len() > 8 {
        return Err("exprs must contain between 1 and 8 expressions".into());
    }
    if !req.x_min.is_finite() || !req.x_max.is_finite() || req.x_max <= req.x_min {
        return Err("x_min and x_max must be finite with x_max > x_min".into());
    }
    let var_x = if req.var_x.trim().is_empty() {
        "x"
    } else {
        req.var_x.trim()
    };
    let parsed_exprs: Vec<(String, Expr)> = req
        .exprs
        .iter()
        .map(|s| {
            let e = parse_maxima(s).map_err(|err| format!("parse error in `{s}`: {err}"))?;
            Ok((s.clone(), e))
        })
        .collect::<Result<Vec<_>, String>>()?;

    match req.kind.as_str() {
        "plot2d" => {
            let n = req.samples.unwrap_or(240).clamp(16, 2000);
            let mut y_min = f64::INFINITY;
            let mut y_max = f64::NEG_INFINITY;
            let mut series = Vec::with_capacity(parsed_exprs.len());

            for (label, expr) in parsed_exprs {
                let mut segments: Vec<Vec<[f64; 2]>> = Vec::new();
                let mut cur: Vec<[f64; 2]> = Vec::new();
                let mut prev_y: Option<f64> = None;

                for i in 0..n {
                    if maxima_rs::cancel::is_cancelled() {
                        return Err("plot sampling cancelled".into());
                    }
                    let t = i as f64 / (n - 1).max(1) as f64;
                    let x = req.x_min + t * (req.x_max - req.x_min);
                    let mut env = HashMap::new();
                    env.insert(var_x.to_string(), x);
                    let y = expr.eval(&env).filter(|v| v.is_finite() && v.abs() < 1e9);
                    match y {
                        Some(yv) => {
                            let jump = prev_y.is_some_and(|py| {
                                let dy = (yv - py).abs();
                                dy > 1e6
                                    || (py * yv < 0.0
                                        && dy > 100.0
                                        && py.abs().min(yv.abs()) > 50.0)
                            });
                            if jump && !cur.is_empty() {
                                segments.push(std::mem::take(&mut cur));
                            }
                            y_min = y_min.min(yv);
                            y_max = y_max.max(yv);
                            cur.push([x, yv]);
                            prev_y = Some(yv);
                        }
                        None => {
                            if !cur.is_empty() {
                                segments.push(std::mem::take(&mut cur));
                            }
                            prev_y = None;
                        }
                    }
                }
                if !cur.is_empty() {
                    segments.push(cur);
                }
                series.push(PlotSeries {
                    label,
                    segments,
                    grid: None,
                });
            }
            if !y_min.is_finite() || !y_max.is_finite() {
                y_min = -1.0;
                y_max = 1.0;
            } else if (y_max - y_min).abs() < 1e-12 {
                y_min -= 1.0;
                y_max += 1.0;
            }
            Ok(PlotResponse {
                kind: "plot2d".into(),
                series,
                x_bounds: [req.x_min, req.x_max],
                y_bounds: [y_min, y_max],
                z_bounds: None,
                samples_used: n,
            })
        }
        "plot3d" => {
            let var_y = req.var_y.as_deref().unwrap_or("y").trim();
            let y_lo = req.y_min.unwrap_or(req.x_min);
            let y_hi = req.y_max.unwrap_or(req.x_max);
            if !y_lo.is_finite() || !y_hi.is_finite() || y_hi <= y_lo {
                return Err("y_min and y_max must be finite with y_max > y_min".into());
            }
            let n = req.samples.unwrap_or(32).clamp(8, 80);
            let mut z_min = f64::INFINITY;
            let mut z_max = f64::NEG_INFINITY;
            let mut series = Vec::with_capacity(parsed_exprs.len());

            for (label, expr) in parsed_exprs {
                let mut grid = Vec::with_capacity(n);
                for j in 0..n {
                    if maxima_rs::cancel::is_cancelled() {
                        return Err("plot3d sampling cancelled".into());
                    }
                    let ty = j as f64 / (n - 1).max(1) as f64;
                    let y = y_lo + ty * (y_hi - y_lo);
                    let mut row = Vec::with_capacity(n);
                    for i in 0..n {
                        let tx = i as f64 / (n - 1).max(1) as f64;
                        let x = req.x_min + tx * (req.x_max - req.x_min);
                        let mut env = HashMap::new();
                        env.insert(var_x.to_string(), x);
                        env.insert(var_y.to_string(), y);
                        let z = expr.eval(&env).filter(|v| v.is_finite() && v.abs() < 1e9);
                        if let Some(zv) = z {
                            z_min = z_min.min(zv);
                            z_max = z_max.max(zv);
                        }
                        row.push(z);
                    }
                    grid.push(row);
                }
                series.push(PlotSeries {
                    label,
                    segments: Vec::new(),
                    grid: Some(grid),
                });
            }
            if !z_min.is_finite() || !z_max.is_finite() {
                z_min = -1.0;
                z_max = 1.0;
            }
            Ok(PlotResponse {
                kind: "plot3d".into(),
                series,
                x_bounds: [req.x_min, req.x_max],
                y_bounds: [y_lo, y_hi],
                z_bounds: Some([z_min, z_max]),
                samples_used: n,
            })
        }
        other => Err(format!(
            "unsupported plot kind: {other} (expected plot2d or plot3d)"
        )),
    }
}

/// Compute a request, producing a [`ComputeResponse`].
pub fn compute(req: &ComputeRequest) -> ComputeResponse {
    let mut resp = ComputeResponse::ok();
    resp.operation = req.operation.clone();
    if let Err((e, span)) = run_operation(req, &mut resp) {
        resp.success = false;
        resp.status = Status::Error;
        resp.error = Some(e);
        resp.error_span = span;
    }
    resp
}

/// Parse an expression and return live typeset and detected variables.
pub fn parse(req: &ParseRequest) -> ParseResponse {
    if req.input_format != "latex"
        && let Some(resp) = try_parse_session_preview(&req.expression)
    {
        return resp;
    }
    let parsed = match req.input_format.as_str() {
        "latex" => parse_latex(&req.expression),
        _ => {
            if let Ok(cmd) = maxima_rs::parser::maxima::parse_maxima_cas(&req.expression) {
                match cmd {
                    maxima_rs::parser::maxima::CasCommand::Defint(e, v, a, b) => {
                        let latex_str = format!(
                            "\\int_{{{}}}^{{{}}} {} \\, d{}",
                            latex(&a),
                            latex(&b),
                            latex(&e),
                            v
                        );
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("defint({}, {}, {}, {})", e, v, a, b)),
                            variables: vec![v],
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Integrate(e, v) => {
                        let latex_str = format!("\\int {} \\, d{}", latex(&e), v);
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("integrate({}, {})", e, v)),
                            variables: vec![v],
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Limit(e, v, pt) => {
                        let latex_str =
                            format!("\\lim_{{{} \\to {}}} {}", v, latex(&pt), latex(&e));
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("limit({}, {}, {})", e, v, pt)),
                            variables: vec![v],
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Taylor(e, v, c, n) => {
                        let latex_str = format!(
                            "\\text{{taylor}}\\left({}, {}, {}, {}\\right)",
                            latex(&e),
                            v,
                            latex(&c),
                            n
                        );
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("taylor({}, {}, {}, {})", e, v, c, n)),
                            variables: vec![v],
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Solve(e, v) => {
                        let latex_str =
                            format!("\\text{{solve}}\\left({} = 0, {}\\right)", latex(&e), v);
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("solve({}, {})", e, v)),
                            variables: vec![v],
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Partfrac(e, v) => {
                        let latex_str =
                            format!("\\text{{partfrac}}\\left({}, {}\\right)", latex(&e), v);
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("partfrac({}, {})", e, v)),
                            variables: vec![v],
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Ode2(e, dep, indep) => {
                        let latex_str = format!(
                            "\\text{{ode2}}\\left({}, {}, {}\\right)",
                            latex(&e),
                            dep,
                            indep
                        );
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("ode2({}, {}, {})", e, dep, indep)),
                            variables: vec![dep, indep],
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Expand(e) => {
                        let latex_str = format!("\\text{{expand}}\\left({}\\right)", latex(&e));
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("expand({})", e)),
                            variables: e.variables(),
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Factor(e) => {
                        let latex_str = format!("\\text{{factor}}\\left({}\\right)", latex(&e));
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("factor({})", e)),
                            variables: e.variables(),
                            error: None,
                            error_span: None,
                        };
                    }
                    maxima_rs::parser::maxima::CasCommand::Ratsimp(e) => {
                        let latex_str = format!("\\text{{ratsimp}}\\left({}\\right)", latex(&e));
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(format!("ratsimp({})", e)),
                            variables: e.variables(),
                            error: None,
                            error_span: None,
                        };
                    }
                    other => {
                        let op = other.operation_id();
                        let e = other.primary_expr();
                        let latex_str = format!("\\text{{{op}}}\\left({}\\right)", latex(e));
                        return ParseResponse {
                            ok: true,
                            latex: Some(latex_str),
                            maxima: Some(req.expression.clone()),
                            variables: e.variables(),
                            error: None,
                            error_span: None,
                        };
                    }
                }
            } else {
                parse_maxima(&req.expression)
            }
        }
    };

    match parsed {
        Ok(expr) => ParseResponse {
            ok: true,
            latex: Some(latex(&expr)),
            maxima: Some(expr.to_string()),
            variables: expr
                .variables()
                .into_iter()
                .filter(|v| !is_session_output_ref(v))
                .collect(),
            error: None,
            error_span: None,
        },
        Err(e) => {
            let span = extract_error_span(&e, &req.expression);
            ParseResponse {
                ok: false,
                latex: None,
                maxima: None,
                variables: vec![],
                error: Some(format!("{e}")),
                error_span: Some(span),
            }
        }
    }
}

/// Build the 1:1 Maxima rule coverage report surfaced by `GET /api/rules`.
pub fn rules_catalog() -> RulesResponse {
    let provenances = maxima_rs::rules::all_rule_provenances();
    let total = provenances.len();

    let mut rules: Vec<RuleEntry> = provenances
        .into_iter()
        .map(|(name, prov)| RuleEntry {
            name,
            source_file: prov.source_file,
            source_fn: prov.source_fn,
            identity: prov.identity,
            fast_math_only: prov.fast_math_only,
        })
        .collect();
    rules.sort_by(|a, b| {
        a.source_file
            .cmp(b.source_file)
            .then_with(|| a.name.cmp(b.name))
    });

    let mut counts: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    for rule in &rules {
        *counts.entry(rule.source_file).or_insert(0) += 1;
    }
    let by_file = counts
        .into_iter()
        .map(|(file, count)| FileRuleCount { file, count })
        .collect();

    RulesResponse {
        total,
        by_file,
        rules,
    }
}

fn extract_error_span(err: &ParseError, input: &str) -> ErrorSpan {
    match err {
        ParseError::Syntax { remaining, .. } => {
            let start = input.len().saturating_sub(remaining.len());
            ErrorSpan {
                start,
                end: input.len(),
            }
        }
        ParseError::UnexpectedToken { token, position } => {
            let start = *position;
            let end = (start + token.len()).min(input.len());
            ErrorSpan { start, end }
        }
        ParseError::EmptyInput => ErrorSpan { start: 0, end: 0 },
        ParseError::RecursionLimitExceeded => ErrorSpan {
            start: 0,
            end: input.len(),
        },
    }
}

fn parse_relation(s: &str) -> Result<(Expr, maxima_rs::assume::Comparison, Expr), String> {
    use maxima_rs::assume::Comparison;
    for (op, cmp) in [
        (">=", Comparison::GreaterThanOrEqual),
        ("<=", Comparison::LessThanOrEqual),
        ("!=", Comparison::NotEqual),
        ("/=", Comparison::NotEqual),
        (">", Comparison::GreaterThan),
        ("<", Comparison::LessThan),
        ("=", Comparison::Equal),
    ] {
        if let Some((lhs_s, rhs_s)) = s.split_once(op) {
            let lhs = parse_maxima(lhs_s.trim()).map_err(|e| format!("bad LHS: {e}"))?;
            let rhs = parse_maxima(rhs_s.trim()).map_err(|e| format!("bad RHS: {e}"))?;
            return Ok((lhs, cmp, rhs));
        }
    }
    Err(format!("expected relation (<, <=, >, >=, =, !=) in '{s}'"))
}

fn parse_input(req: &ComputeRequest) -> Result<Expr, (String, Option<ErrorSpan>)> {
    let trimmed = req.expression.trim();
    if req.operation == "assume"
        || req.operation == "is"
        || trimmed.starts_with("assume(")
        || trimmed.starts_with("is(")
    {
        return Ok(Expr::int(0));
    }
    match req.input_format.as_str() {
        "latex" => parse_latex(&req.expression).map_err(|e| {
            let span = extract_error_span(&e, &req.expression);
            (format!("LaTeX parse error: {e}"), Some(span))
        }),
        _ => {
            if let Ok(cmd) = maxima_rs::parser::maxima::parse_maxima_cas(&req.expression) {
                Ok(cmd.primary_expr().clone())
            } else {
                parse_maxima(&req.expression).map_err(|e| {
                    let span = extract_error_span(&e, &req.expression);
                    (format!("Maxima parse error: {e}"), Some(span))
                })
            }
        }
    }
}

fn validate_request_bounds(req: &ComputeRequest) -> Result<(), String> {
    if req.variables.len() > 16 {
        return Err(format!(
            "too many variables ({}; maximum is 16)",
            req.variables.len()
        ));
    }
    if req.env.len() > 64 {
        return Err(format!(
            "too many environment bindings ({}; maximum is 64)",
            req.env.len()
        ));
    }
    if req.params.len() > 32 {
        return Err(format!(
            "too many parameters ({}; maximum is 32)",
            req.params.len()
        ));
    }
    for (k, v) in &req.params {
        if k.len() > 64 {
            return Err(format!("parameter name '{k}' exceeds 64 bytes"));
        }
        if let Some(s) = v.as_str()
            && s.len() > 1024
        {
            return Err(format!("parameter '{k}' exceeds 1024 bytes"));
        }
    }
    Ok(())
}

const MAX_SESSION_BINDINGS: usize = 32;
const MAX_SESSION_OUTPUTS: usize = 64;
const MAX_SESSION_FACTS: usize = 64;
const MAX_SESSION_VALUE_LEN: usize = 2048;
const MAX_SESSION_KEY_LEN: usize = 64;
const MAX_SESSION_CONTEXT_BYTES: usize = 65_536;

fn validate_session_context(ctx: &SessionContext) -> Result<(), String> {
    let serialized_len = serde_json::to_vec(ctx)
        .map_err(|e| format!("failed to serialize session_context: {e}"))?
        .len();
    if serialized_len > MAX_SESSION_CONTEXT_BYTES {
        return Err(format!(
            "session_context serialized size ({serialized_len} bytes) exceeds maximum of {MAX_SESSION_CONTEXT_BYTES} bytes"
        ));
    }
    if ctx.bindings.len() > MAX_SESSION_BINDINGS {
        return Err(format!(
            "session_context bindings ({}) exceeds maximum of {MAX_SESSION_BINDINGS}",
            ctx.bindings.len()
        ));
    }
    if ctx.outputs.len() > MAX_SESSION_OUTPUTS {
        return Err(format!(
            "session_context outputs ({}) exceeds maximum of {MAX_SESSION_OUTPUTS}",
            ctx.outputs.len()
        ));
    }
    if ctx.facts.len() > MAX_SESSION_FACTS {
        return Err(format!(
            "session_context facts ({}) exceeds maximum of {MAX_SESSION_FACTS}",
            ctx.facts.len()
        ));
    }
    if ctx.next_index == 0 || ctx.next_index > 100_000 {
        return Err("session_context next_index out of bounds (1..=100000)".to_string());
    }
    if let Some(ref last) = ctx.last_result
        && last.len() > MAX_SESSION_VALUE_LEN
    {
        return Err("session_context last_result exceeds 2048 bytes".to_string());
    }
    for (k, v) in &ctx.bindings {
        if k.is_empty() || k.len() > MAX_SESSION_KEY_LEN || !is_valid_session_ident(k) {
            return Err(format!("invalid session binding name '{k}'"));
        }
        if v.len() > MAX_SESSION_VALUE_LEN {
            return Err(format!("session binding '{k}' exceeds 2048 bytes"));
        }
    }
    for (k, v) in &ctx.outputs {
        if k.is_empty() || k.len() > MAX_SESSION_KEY_LEN {
            return Err(format!("invalid session output key '{k}'"));
        }
        if v.len() > MAX_SESSION_VALUE_LEN {
            return Err(format!("session output '{k}' exceeds 2048 bytes"));
        }
    }
    for f in &ctx.facts {
        if f.len() > MAX_SESSION_VALUE_LEN {
            return Err("session fact exceeds 2048 bytes".to_string());
        }
    }
    Ok(())
}

fn is_valid_session_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_session_output_ref(v: &str) -> bool {
    v == "%"
        || v.strip_prefix("%o")
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

fn build_session_assumptions(ctx: &SessionContext) -> Result<Assumptions, String> {
    let mut assumptions = Assumptions::new();
    for fact in &ctx.facts {
        let (lhs, cmp, rhs) = parse_relation(fact)?;
        assumptions = assumptions
            .assume_rel(lhs, cmp, rhs)
            .map_err(|e| e.to_string())?;
    }
    Ok(assumptions)
}

fn collect_excluded_session_vars(req: &ComputeRequest) -> Vec<String> {
    let mut out = Vec::new();
    if !req.variable.trim().is_empty() {
        out.push(req.variable.trim().to_string());
    }
    for v in &req.variables {
        let vt = v.trim();
        if !vt.is_empty() {
            out.push(vt.to_string());
        }
    }
    for key in ["variable", "dependent", "t", "s"] {
        if let Some(val) = get_str_param(req, key) {
            out.push(val.to_string());
        }
    }
    if let Some(vars) = get_str_param(req, "variables") {
        for v in vars.split(',') {
            let vt = v.trim();
            if !vt.is_empty() {
                out.push(vt.to_string());
            }
        }
    }
    out
}

fn build_session_subst_map(ctx: &SessionContext, exclude_vars: &[String]) -> HashMap<String, Expr> {
    let mut map = HashMap::new();
    if let Some(ref last) = ctx.last_result
        && let Ok(e) = parse_maxima(last)
    {
        map.insert("%".to_string(), e);
    }
    for (k, v) in &ctx.outputs {
        if let Ok(e) = parse_maxima(v) {
            map.insert(k.clone(), e);
        }
    }
    for (k, v) in &ctx.bindings {
        if !exclude_vars.iter().any(|ex| ex == k)
            && let Ok(e) = parse_maxima(v)
        {
            map.insert(k.clone(), e);
        }
    }
    map
}

fn subst_expr_map(e: &Expr, map: &HashMap<String, Expr>, depth: usize) -> Expr {
    if depth > 256 {
        return e.clone();
    }
    match e {
        Expr::Var(name) => map.get(name).cloned().unwrap_or_else(|| e.clone()),
        Expr::Const(_) | Expr::Pi | Expr::E | Expr::Bfloat(_) | Expr::I => e.clone(),
        Expr::Add(a, b) => Expr::add(
            subst_expr_map(a, map, depth + 1),
            subst_expr_map(b, map, depth + 1),
        ),
        Expr::Sub(a, b) => Expr::sub(
            subst_expr_map(a, map, depth + 1),
            subst_expr_map(b, map, depth + 1),
        ),
        Expr::Mul(a, b) => Expr::mul(
            subst_expr_map(a, map, depth + 1),
            subst_expr_map(b, map, depth + 1),
        ),
        Expr::Div(a, b) => Expr::div(
            subst_expr_map(a, map, depth + 1),
            subst_expr_map(b, map, depth + 1),
        ),
        Expr::Pow(a, b) => Expr::pow(
            subst_expr_map(a, map, depth + 1),
            subst_expr_map(b, map, depth + 1),
        ),
        Expr::Neg(a) => Expr::neg(subst_expr_map(a, map, depth + 1)),
        Expr::Sin(a) => Expr::sin(subst_expr_map(a, map, depth + 1)),
        Expr::Cos(a) => Expr::cos(subst_expr_map(a, map, depth + 1)),
        Expr::Tan(a) => Expr::tan(subst_expr_map(a, map, depth + 1)),
        Expr::Exp(a) => Expr::exp(subst_expr_map(a, map, depth + 1)),
        Expr::Ln(a) => Expr::ln(subst_expr_map(a, map, depth + 1)),
        Expr::Sqrt(a) => Expr::sqrt(subst_expr_map(a, map, depth + 1)),
        Expr::Sinh(a) => Expr::sinh(subst_expr_map(a, map, depth + 1)),
        Expr::Cosh(a) => Expr::cosh(subst_expr_map(a, map, depth + 1)),
        Expr::Tanh(a) => Expr::tanh(subst_expr_map(a, map, depth + 1)),
        Expr::Asin(a) => Expr::asin(subst_expr_map(a, map, depth + 1)),
        Expr::Acos(a) => Expr::acos(subst_expr_map(a, map, depth + 1)),
        Expr::Atan(a) => Expr::atan(subst_expr_map(a, map, depth + 1)),
        Expr::Abs(a) => Expr::abs(subst_expr_map(a, map, depth + 1)),
        Expr::Atan2(y, x) => Expr::atan2(
            subst_expr_map(y, map, depth + 1),
            subst_expr_map(x, map, depth + 1),
        ),
        Expr::Factorial(a) => Expr::factorial(subst_expr_map(a, map, depth + 1)),
        Expr::Tensor(n, idx) => Expr::Tensor(n.clone(), idx.clone()),
        Expr::Derivative(a, b) => Expr::derivative(
            subst_expr_map(a, map, depth + 1),
            subst_expr_map(b, map, depth + 1),
        ),
        Expr::Integral(a, b) => Expr::integral(
            subst_expr_map(a, map, depth + 1),
            subst_expr_map(b, map, depth + 1),
        ),
        Expr::Sum(a, b, c, d) => Expr::sum(
            subst_expr_map(a, map, depth + 1),
            subst_expr_map(b, map, depth + 1),
            subst_expr_map(c, map, depth + 1),
            subst_expr_map(d, map, depth + 1),
        ),
        Expr::Matrix(m) => Expr::matrix(
            m.iter()
                .map(|row| {
                    row.iter()
                        .map(|x| subst_expr_map(x, map, depth + 1))
                        .collect()
                })
                .collect(),
        ),
        Expr::SpecialFn(kind, args) => Expr::SpecialFn(
            *kind,
            args.iter()
                .map(|x| subst_expr_map(x, map, depth + 1))
                .collect(),
        ),
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter()
                .map(|x| subst_expr_map(x, map, depth + 1))
                .collect(),
        ),
    }
}

fn record_session_output(ctx: &mut SessionContext, result_str: &str) {
    if result_str.len() <= MAX_SESSION_VALUE_LEN {
        ctx.last_result = Some(result_str.to_string());
        if ctx.outputs.len() >= MAX_SESSION_OUTPUTS {
            // Evict the smallest %oK key to stay bounded
            let oldest = ctx
                .outputs
                .keys()
                .filter_map(|k| {
                    k.strip_prefix("%o")
                        .and_then(|n| n.parse::<usize>().ok())
                        .map(|n| (n, k.clone()))
                })
                .min_by_key(|(n, _)| *n)
                .map(|(_, k)| k);
            if let Some(k) = oldest {
                ctx.outputs.remove(&k);
            }
        }
        let label = format!("%o{}", ctx.next_index);
        ctx.outputs.insert(label, result_str.to_string());
        ctx.next_index = ctx.next_index.saturating_add(1).min(100_000);
    }
}

fn split_assignment(raw: &str) -> Option<(&str, &str)> {
    let trimmed = raw.trim();
    let idx = trimmed.find(':')?;
    if trimmed[idx..].starts_with(":=") {
        return None;
    }
    let lhs = trimmed[..idx].trim();
    let rhs = trimmed[idx + 1..].trim();
    if is_valid_session_ident(lhs) && !rhs.is_empty() {
        Some((lhs, rhs))
    } else {
        None
    }
}

fn try_parse_session_preview(raw: &str) -> Option<ParseResponse> {
    let trimmed = raw.trim();
    if let Some((lhs, rhs)) = split_assignment(trimmed)
        && let Ok(rhs_expr) = parse_maxima(rhs)
    {
        return Some(ParseResponse {
            ok: true,
            latex: Some(format!("{lhs} \\mathrel{{:=}} {}", latex(&rhs_expr))),
            maxima: Some(format!("{lhs}: {rhs_expr}")),
            variables: rhs_expr.variables(),
            error: None,
            error_span: None,
        });
    }
    if let Some(inner) = trimmed
        .strip_prefix("assume(")
        .and_then(|s| s.strip_suffix(')'))
        && parse_relation(inner).is_ok()
    {
        return Some(ParseResponse {
            ok: true,
            latex: Some(format!(r"\text{{assume}}\left({inner}\right)")),
            maxima: Some(trimmed.to_string()),
            variables: vec![],
            error: None,
            error_span: None,
        });
    }
    if let Some(inner) = trimmed
        .strip_prefix("forget(")
        .and_then(|s| s.strip_suffix(')'))
        && parse_relation(inner).is_ok()
    {
        return Some(ParseResponse {
            ok: true,
            latex: Some(format!(r"\text{{forget}}\left({inner}\right)")),
            maxima: Some(trimmed.to_string()),
            variables: vec![],
            error: None,
            error_span: None,
        });
    }
    if trimmed == "facts()"
        || trimmed == "facts"
        || (trimmed.starts_with("kill(") && trimmed.ends_with(')'))
    {
        return Some(ParseResponse {
            ok: true,
            latex: Some(format!(r"\text{{{trimmed}}}")),
            maxima: Some(trimmed.to_string()),
            variables: vec![],
            error: None,
            error_span: None,
        });
    }
    None
}

fn try_handle_session_command(
    req: &ComputeRequest,
    resp: &mut ComputeResponse,
    session_ctx: &mut Option<SessionContext>,
    _assumptions: &mut Assumptions,
    start: Instant,
) -> Result<Option<bool>, (String, Option<ErrorSpan>)> {
    let trimmed = req.expression.trim();
    let allow_auto = req.operation == "simplify" || req.operation.is_empty();

    if allow_auto && (trimmed == "facts()" || trimmed == "facts") {
        let facts = session_ctx
            .as_ref()
            .map(|c| c.facts.clone())
            .unwrap_or_default();
        let res_str = format!("[{}]", facts.join(", "));
        resp.operation = "facts".to_string();
        resp.result = res_str.clone();
        resp.result_latex = format!(r"\text{{{res_str}}}");
        resp.extra.insert("facts".into(), serde_json::json!(facts));
        resp.outputs = vec![Output::new("facts", res_str, resp.result_latex.clone())];
        resp.status = Status::Ok;
        resp.elapsed_ms = start.elapsed().as_millis() as u64;
        return Ok(Some(true));
    }

    if allow_auto
        && let Some(inner) = trimmed
            .strip_prefix("kill(")
            .and_then(|s| s.strip_suffix(')'))
    {
        let targets: Vec<&str> = inner
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if let Some(ctx) = session_ctx.as_mut() {
            if targets.is_empty() || targets.contains(&"all") {
                *ctx = SessionContext::default();
            } else {
                for t in targets {
                    ctx.bindings.remove(t);
                    ctx.facts.retain(|f| {
                        !f.split(|c: char| !c.is_alphanumeric() && c != '_')
                            .any(|tok| tok == t)
                    });
                }
            }
        }
        resp.operation = "kill".to_string();
        resp.result = "done".to_string();
        resp.result_latex = r"\text{done}".to_string();
        resp.outputs = vec![Output::new("kill", "done", r"\text{done}")];
        resp.status = Status::Ok;
        resp.elapsed_ms = start.elapsed().as_millis() as u64;
        return Ok(Some(true));
    }

    if allow_auto
        && let Some(inner) = trimmed
            .strip_prefix("forget(")
            .and_then(|s| s.strip_suffix(')'))
    {
        let _ = parse_relation(inner).map_err(|e| (e, None))?;
        let target = inner.trim();
        if let Some(ctx) = session_ctx.as_mut() {
            ctx.facts.retain(|f| f.trim() != target);
        }
        resp.operation = "forget".to_string();
        resp.result = "done".to_string();
        resp.result_latex = r"\text{done}".to_string();
        resp.outputs = vec![Output::new("forget", "done", r"\text{done}")];
        resp.status = Status::Ok;
        resp.elapsed_ms = start.elapsed().as_millis() as u64;
        return Ok(Some(true));
    }

    if allow_auto && let Some((lhs, rhs)) = split_assignment(trimmed) {
        let mut rhs_expr = parse_maxima(rhs).map_err(|e| {
            let span = extract_error_span(&e, rhs);
            (format!("Maxima parse error: {e}"), Some(span))
        })?;
        if let Some(ctx) = session_ctx.as_ref() {
            let map = build_session_subst_map(ctx, &[]);
            if !map.is_empty() {
                rhs_expr = subst_expr_map(&rhs_expr, &map, 0);
            }
        }
        let sat_cfg = saturation_config(req);
        let opt = optimize(&rhs_expr, &sat_cfg);
        let res_str = opt.to_string();
        let res_latex = latex(&opt);
        if let Some(ctx) = session_ctx.as_mut() {
            if !ctx.bindings.contains_key(lhs) && ctx.bindings.len() >= MAX_SESSION_BINDINGS {
                return Err((
                    format!("too many session bindings (maximum is {MAX_SESSION_BINDINGS})"),
                    None,
                ));
            }
            ctx.bindings.insert(lhs.to_string(), res_str.clone());
            record_session_output(ctx, &res_str);
        }
        resp.operation = "assign".to_string();
        resp.result = res_str.clone();
        resp.result_latex = res_latex.clone();
        resp.extra.insert(
            "binding".into(),
            serde_json::json!({ "name": lhs, "value": res_str }),
        );
        resp.outputs = vec![Output::new(lhs, res_str, res_latex)];
        resp.status = Status::Ok;
        resp.elapsed_ms = start.elapsed().as_millis() as u64;
        return Ok(Some(true));
    }

    Ok(None)
}

fn saturation_config(req: &ComputeRequest) -> SaturationConfig {
    SaturationConfig {
        rule_config: RuleConfig {
            fast_math: req.fast_math,
            ..RuleConfig::default()
        },
        ..SaturationConfig::default()
    }
}

fn is_bracket_vector(input: &str) -> bool {
    let trimmed = input.trim();
    trimmed.starts_with('[') && trimmed.ends_with(']')
}

fn parse_bracket_vector(input: &str) -> Result<Vec<Expr>, (String, Option<ErrorSpan>)> {
    let trimmed = input.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or("")
        .trim();
    if inner.is_empty() {
        return Err(("empty vector expression '[]'".into(), None));
    }
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (idx, ch) in inner.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(inner[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(inner[start..].trim());
    let mut exprs = Vec::with_capacity(parts.len());
    for part in parts {
        if part.is_empty() {
            return Err(("empty element in vector expression".into(), None));
        }
        let e = parse_maxima(part).map_err(|e| {
            let span = extract_error_span(&e, part);
            (
                format!("Maxima parse error in vector element: {e}"),
                Some(span),
            )
        })?;
        exprs.push(e);
    }
    Ok(exprs)
}

fn is_rust_keyword(s: &str) -> bool {
    matches!(
        s,
        "as" | "async"
            | "await"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "dyn"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "try"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
    )
}

fn validate_rust_idents(vars: &[String]) -> Result<(), String> {
    for v in vars {
        let mut chars = v.chars();
        let Some(first) = chars.next() else {
            return Err("empty Rust identifier is not allowed".into());
        };
        if !(first.is_ascii_alphabetic() || first == '_') || v == "_" {
            return Err(format!("invalid Rust identifier '{v}'"));
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("invalid Rust identifier '{v}'"));
        }
        if is_rust_keyword(v) {
            return Err(format!(
                "Rust keyword '{v}' cannot be used as an identifier"
            ));
        }
    }
    Ok(())
}

fn get_str_param<'a>(req: &'a ComputeRequest, key: &str) -> Option<&'a str> {
    let val = req.params.get(key)?;
    let s = val.as_str()?;
    let trimmed = s.trim();
    if !trimmed.is_empty() {
        Some(trimmed)
    } else {
        None
    }
}

fn param_var(req: &ComputeRequest, key: &str, detected: &[String]) -> Result<String, String> {
    if let Some(v) = get_str_param(req, key) {
        return Ok(v.to_string());
    }
    if key == "variable" {
        if !req.variable.trim().is_empty() {
            return Ok(req.variable.trim().to_string());
        }
        if !req.variables.is_empty() {
            return Ok(req.variables[0].trim().to_string());
        }
        if let Some(first) = detected.first() {
            return Ok(first.clone());
        }
    }
    Err(format!(
        "missing required parameter '{key}' for operation '{}'",
        req.operation
    ))
}

fn parse_point_str(val_str: &str, input_format: &str) -> Result<Expr, String> {
    match val_str.trim() {
        "inf" | "\\infty" | "+inf" | "+infinity" => Ok(Expr::var("inf")),
        "minf" | "-\\infty" | "-inf" | "-infinity" => Ok(Expr::var("minf")),
        other => {
            let parsed = match input_format {
                "latex" => parse_latex(other)
                    .map_err(|e| format!("invalid point (LaTeX parse error: {e})"))?,
                _ => parse_maxima(other)
                    .map_err(|e| format!("invalid point (Maxima parse error: {e})"))?,
            };
            Ok(fold_const_expr(parsed))
        }
    }
}

fn param_point(req: &ComputeRequest, key: &str, default: Option<&str>) -> Result<Expr, String> {
    let val_str = if let Some(v) = get_str_param(req, key) {
        v
    } else if let Some(d) = default {
        d
    } else {
        return Err(format!(
            "missing required parameter '{key}' for operation '{}'",
            req.operation
        ));
    };

    parse_point_str(val_str, &req.input_format).map_err(|e| format!("{e} for '{key}'"))
}

fn fold_const_expr(e: Expr) -> Expr {
    use num_traits::Zero;
    match e {
        Expr::Const(_) => e,
        Expr::Neg(a) => {
            let a = fold_const_expr(*a);
            match a {
                Expr::Const(r) => Expr::constant(-r),
                other => Expr::Neg(Box::new(other)),
            }
        }
        Expr::Add(a, b) => {
            let a = fold_const_expr(*a);
            let b = fold_const_expr(*b);
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x + y),
                _ => Expr::Add(Box::new(a), Box::new(b)),
            }
        }
        Expr::Sub(a, b) => {
            let a = fold_const_expr(*a);
            let b = fold_const_expr(*b);
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x - y),
                _ => Expr::Sub(Box::new(a), Box::new(b)),
            }
        }
        Expr::Mul(a, b) => {
            let a = fold_const_expr(*a);
            let b = fold_const_expr(*b);
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x * y),
                _ => Expr::Mul(Box::new(a), Box::new(b)),
            }
        }
        Expr::Div(a, b) => {
            let a = fold_const_expr(*a);
            let b = fold_const_expr(*b);
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) if !y.is_zero() => Expr::constant(x / y),
                _ => Expr::Div(Box::new(a), Box::new(b)),
            }
        }
        other => other,
    }
}

fn param_int(req: &ComputeRequest, key: &str, default: i64) -> Result<i64, String> {
    if let Some(val) = req.params.get(key) {
        if let Some(n) = val.as_i64() {
            return Ok(n);
        }
        if let Some(n) = val
            .as_str()
            .map(str::trim)
            .and_then(|s| s.parse::<i64>().ok())
        {
            return Ok(n);
        }
        return Err(format!("param '{key}' must be an integer, got {val}"));
    }
    Ok(default)
}

fn resolve_vars(req: &ComputeRequest, detected: &[String]) -> Result<Vec<String>, String> {
    let vars: Vec<String> = if !req.variables.is_empty() {
        req.variables.clone()
    } else if let Some(val) = req.params.get("variables") {
        if let Some(arr) = val.as_array() {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        } else if let Some(s) = val.as_str() {
            s.split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect()
        } else {
            Vec::new()
        }
    } else if !req.variable.trim().is_empty() {
        vec![req.variable.trim().to_string()]
    } else if let Some(v) = get_str_param(req, "variable") {
        vec![v.to_string()]
    } else {
        detected.to_vec()
    };

    if vars.len() > 16 {
        return Err(format!(
            "too many variables ({}; maximum is 16)",
            vars.len()
        ));
    }
    Ok(vars)
}

fn parse_float_type(req: &ComputeRequest) -> Result<FloatType, String> {
    let raw = get_str_param(req, "float_type").unwrap_or(req.float_type.as_str());
    match raw.trim() {
        "f64" | "" => Ok(FloatType::F64),
        "f32" => Ok(FloatType::F32),
        other => Err(format!(
            "invalid float_type '{other}'; expected 'f64' or 'f32'"
        )),
    }
}

fn parse_env(env: &HashMap<String, String>) -> Result<HashMap<String, f64>, String> {
    let mut out = HashMap::new();
    for (k, v) in env {
        let f: f64 = v
            .parse()
            .map_err(|_| format!("invalid numeric value for variable '{k}': {v}"))?;
        out.insert(k.clone(), f);
    }
    Ok(out)
}

fn emit_rust_fn(expr: &Expr, vars: &[&str], fn_name: &str, float_type: FloatType) -> String {
    let cse = eliminate_common_subexprs(std::slice::from_ref(expr));
    let cfg = CodegenConfig { float_type };
    let ty = match float_type {
        FloatType::F64 => "f64",
        FloatType::F32 => "f32",
    };

    let mut bindings = String::new();
    for b in &cse.bindings {
        let ts = maxima_rs::codegen::emit_expr(&b.expr, &cfg);
        bindings.push_str(&format!("        let {} = {};\n", b.name, ts));
    }

    let ret_ts = maxima_rs::codegen::emit_expr(&cse.outputs[0], &cfg);

    let params = vars
        .iter()
        .map(|v| format!("{}: {}", v, ty))
        .collect::<Vec<_>>()
        .join(", ");

    format!("pub fn {fn_name}({params}) -> {ty} {{\n{bindings}        {ret_ts}\n    }}")
}

fn verify_integral(integrand: &Expr, antideriv: &Expr, var: &str) -> bool {
    let deriv = differentiate(antideriv, var);
    let test_points = [-1.25, -0.5, 0.25, 0.5, 0.75, 1.25];
    let mut tested = 0;
    for &pt in &test_points {
        let mut env = HashMap::new();
        env.insert(var.to_string(), pt);
        for v in integrand.variables().into_iter().chain(deriv.variables()) {
            env.entry(v).or_insert(1.3);
        }
        if let (Some(v1), Some(v2)) = (integrand.eval(&env), deriv.eval(&env))
            && v1.is_finite()
            && v2.is_finite()
        {
            if (v1 - v2).abs() > 1e-3 {
                return false;
            }
            tested += 1;
        }
    }
    tested > 0
}

fn verify_root(expr: &Expr, var: &str, root: &Expr) -> bool {
    let empty_env = HashMap::new();
    if let Some(r_num) = root.eval(&empty_env) {
        let mut env = HashMap::new();
        env.insert(var.to_string(), r_num);
        if let Some(val) = expr.eval(&env) {
            return val.abs() < 1e-4;
        }
    }
    let sub = substitute(expr, var, root);
    let opt = optimize(&sub, &SaturationConfig::default());
    opt.is_zero()
}

fn substitute(e: &Expr, var: &str, rep: &Expr) -> Expr {
    match e {
        Expr::Var(v) if v == var => rep.clone(),
        Expr::Add(a, b) => Expr::add(substitute(a, var, rep), substitute(b, var, rep)),
        Expr::Sub(a, b) => Expr::sub(substitute(a, var, rep), substitute(b, var, rep)),
        Expr::Mul(a, b) => Expr::mul(substitute(a, var, rep), substitute(b, var, rep)),
        Expr::Div(a, b) => Expr::div(substitute(a, var, rep), substitute(b, var, rep)),
        Expr::Pow(a, b) => Expr::pow(substitute(a, var, rep), substitute(b, var, rep)),
        Expr::Neg(a) => Expr::neg(substitute(a, var, rep)),
        Expr::Sin(a) => Expr::sin(substitute(a, var, rep)),
        Expr::Cos(a) => Expr::cos(substitute(a, var, rep)),
        Expr::Tan(a) => Expr::tan(substitute(a, var, rep)),
        Expr::Exp(a) => Expr::exp(substitute(a, var, rep)),
        Expr::Ln(a) => Expr::ln(substitute(a, var, rep)),
        Expr::Sqrt(a) => Expr::sqrt(substitute(a, var, rep)),
        Expr::Sinh(a) => Expr::sinh(substitute(a, var, rep)),
        Expr::Cosh(a) => Expr::cosh(substitute(a, var, rep)),
        Expr::Tanh(a) => Expr::tanh(substitute(a, var, rep)),
        Expr::Asin(a) => Expr::asin(substitute(a, var, rep)),
        Expr::Acos(a) => Expr::acos(substitute(a, var, rep)),
        Expr::Atan(a) => Expr::atan(substitute(a, var, rep)),
        Expr::Factorial(a) => Expr::factorial(substitute(a, var, rep)),
        other => other.clone(),
    }
}

fn eval_bound(e: &Expr) -> Option<f64> {
    let empty = HashMap::new();
    e.eval(&empty)
}

fn is_pos_inf(e: &Expr) -> bool {
    match e {
        Expr::Var(s) => s == "inf" || s == "infinity",
        _ => false,
    }
}

fn composite_simpson(integrand: &Expr, var: &str, a: f64, b: f64, n: usize) -> Option<f64> {
    if n == 0 || !n.is_multiple_of(2) {
        return None;
    }
    let h = (b - a) / (n as f64);
    let mut env = HashMap::new();

    env.insert(var.to_string(), a);
    let fa = integrand.eval(&env)?;
    if !fa.is_finite() {
        return None;
    }

    env.insert(var.to_string(), b);
    let fb = integrand.eval(&env)?;
    if !fb.is_finite() {
        return None;
    }

    let mut sum = fa + fb;
    for i in 1..n {
        let x = a + (i as f64) * h;
        env.insert(var.to_string(), x);
        let fx = integrand.eval(&env)?;
        if !fx.is_finite() {
            return None;
        }
        if i % 2 == 1 {
            sum += 4.0 * fx;
        } else {
            sum += 2.0 * fx;
        }
    }

    Some(sum * h / 3.0)
}

fn improper_quad_inf(integrand: &Expr, var: &str, a: f64) -> Option<f64> {
    let n = 200;
    let t_min = 0.0005;
    let t_max = 0.9995;
    let dt = (t_max - t_min) / (n as f64);
    let mut sum = 0.0;
    let mut env = HashMap::new();

    for i in 0..n {
        let t = t_min + (i as f64 + 0.5) * dt;
        let one_minus_t = 1.0 - t;
        let x = a + t / one_minus_t;
        let dx_dt = 1.0 / (one_minus_t * one_minus_t);

        env.insert(var.to_string(), x);
        let fx = integrand.eval(&env)?;
        if !fx.is_finite() {
            return None;
        }
        sum += fx * dx_dt * dt;
    }

    Some(sum)
}

fn is_neg_inf(e: &Expr) -> bool {
    match e {
        Expr::Var(s) => s == "minf",
        Expr::Neg(inner) => is_pos_inf(inner),
        _ => false,
    }
}

fn improper_quad_minf(integrand: &Expr, var: &str, b: f64) -> Option<f64> {
    let n = 200;
    let t_min = 0.0005;
    let t_max = 0.9995;
    let dt = (t_max - t_min) / (n as f64);
    let mut sum = 0.0;
    let mut env = HashMap::new();
    for i in 0..n {
        let t = t_min + (i as f64 + 0.5) * dt;
        let one_minus_t = 1.0 - t;
        let x = b - t / one_minus_t;
        let dx_dt = 1.0 / (one_minus_t * one_minus_t);
        env.insert(var.to_string(), x);
        let fx = integrand.eval(&env)?;
        if !fx.is_finite() {
            return None;
        }
        sum += fx * dx_dt * dt;
    }
    Some(sum)
}

fn verify_defint(integrand: &Expr, result: &Expr, var: &str, a: &Expr, b: &Expr) -> bool {
    if let (Some(a_num), Some(b_num)) = (eval_bound(a), eval_bound(b)) {
        if (b_num - a_num).abs() < 1e-12
            && let Some(res_num) = eval_bound(result)
        {
            return res_num.abs() < 1e-6;
        }
        if a_num < b_num
            && let Some(num_int) = composite_simpson(integrand, var, a_num, b_num, 100)
            && let Some(res_num) = eval_bound(result)
        {
            let diff = (num_int - res_num).abs();
            let scale = 1.0 + res_num.abs();
            return diff / scale < 2e-2;
        } else if a_num > b_num
            && let Some(num_int) = composite_simpson(integrand, var, b_num, a_num, 100)
            && let Some(res_num) = eval_bound(result)
        {
            let diff = (-num_int - res_num).abs();
            let scale = 1.0 + res_num.abs();
            return diff / scale < 2e-2;
        }
    } else if is_pos_inf(b)
        && let Some(a_num) = eval_bound(a)
        && let Some(num_int) = improper_quad_inf(integrand, var, a_num)
        && let Some(res_num) = eval_bound(result)
    {
        let diff = (num_int - res_num).abs();
        let scale = 1.0 + res_num.abs();
        return diff / scale < 2e-2;
    } else if is_neg_inf(a)
        && let Some(b_num) = eval_bound(b)
        && let Some(num_int) = improper_quad_minf(integrand, var, b_num)
        && let Some(res_num) = eval_bound(result)
    {
        let diff = (num_int - res_num).abs();
        let scale = 1.0 + res_num.abs();
        return diff / scale < 2e-2;
    }
    false
}

fn substitute_ode(e: &Expr, y: &Expr, yp: &Expr, ypp: &Expr, dep: &str, indep: &str) -> Expr {
    match e {
        Expr::Derivative(inner, var) => {
            if let Expr::Var(v) = var.as_ref()
                && v == indep
            {
                match inner.as_ref() {
                    Expr::Var(n) if n == dep => return yp.clone(),
                    Expr::Derivative(i2, v2) => {
                        if let Expr::Var(vv) = v2.as_ref()
                            && vv == indep
                            && matches!(i2.as_ref(), Expr::Var(n) if n == dep)
                        {
                            return ypp.clone();
                        }
                    }
                    _ => {}
                }
            }
            Expr::Derivative(
                Box::new(substitute_ode(inner, y, yp, ypp, dep, indep)),
                var.clone(),
            )
        }
        Expr::Var(n) if n == dep => y.clone(),
        Expr::Add(a, b) => Expr::add(
            substitute_ode(a, y, yp, ypp, dep, indep),
            substitute_ode(b, y, yp, ypp, dep, indep),
        ),
        Expr::Sub(a, b) => Expr::sub(
            substitute_ode(a, y, yp, ypp, dep, indep),
            substitute_ode(b, y, yp, ypp, dep, indep),
        ),
        Expr::Mul(a, b) => Expr::mul(
            substitute_ode(a, y, yp, ypp, dep, indep),
            substitute_ode(b, y, yp, ypp, dep, indep),
        ),
        Expr::Div(a, b) => Expr::div(
            substitute_ode(a, y, yp, ypp, dep, indep),
            substitute_ode(b, y, yp, ypp, dep, indep),
        ),
        Expr::Pow(a, b) => Expr::pow(
            substitute_ode(a, y, yp, ypp, dep, indep),
            substitute_ode(b, y, yp, ypp, dep, indep),
        ),
        Expr::Neg(a) => Expr::neg(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Sin(a) => Expr::sin(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Cos(a) => Expr::cos(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Tan(a) => Expr::tan(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Exp(a) => Expr::exp(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Ln(a) => Expr::ln(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Sqrt(a) => Expr::sqrt(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Sinh(a) => Expr::sinh(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Cosh(a) => Expr::cosh(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Tanh(a) => Expr::tanh(substitute_ode(a, y, yp, ypp, dep, indep)),
        Expr::Abs(a) => Expr::abs(substitute_ode(a, y, yp, ypp, dep, indep)),
        other => other.clone(),
    }
}

fn verify_ode(ode_expr: &Expr, solution: &Expr, dep: &str, indep: &str) -> bool {
    let yp = differentiate(solution, indep);
    let ypp = differentiate(&yp, indep);
    let residual = substitute_ode(ode_expr, solution, &yp, &ypp, dep, indep);

    let test_points = [0.2, 0.5, 0.8];
    let mut tested = 0;
    for &pt in &test_points {
        let mut env = HashMap::new();
        env.insert(indep.to_string(), pt);
        env.insert("_C1".to_string(), 1.0);
        env.insert("_C2".to_string(), 1.0);
        env.insert("C1".to_string(), 1.0);
        env.insert("C2".to_string(), 1.0);
        for v in residual.variables() {
            env.entry(v).or_insert(1.0);
        }
        if let Some(val) = residual.eval(&env)
            && val.is_finite()
        {
            if val.abs() > 1e-3 {
                return false;
            }
            tested += 1;
        }
    }
    tested > 0
}

fn subscript(i: usize) -> String {
    let s = i.to_string();
    s.chars()
        .map(|c| match c {
            '0' => '₀',
            '1' => '₁',
            '2' => '₂',
            '3' => '₃',
            '4' => '₄',
            '5' => '₅',
            '6' => '₆',
            '7' => '₇',
            '8' => '₈',
            '9' => '₉',
            _ => c,
        })
        .collect()
}

fn format_matrix_string(m: &[Vec<Expr>]) -> String {
    let rows: Vec<String> = m
        .iter()
        .map(|r| {
            let cells: Vec<String> = r.iter().map(|c| c.to_string()).collect();
            format!("[{}]", cells.join(", "))
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

fn format_matrix_latex(m: &[Vec<Expr>]) -> String {
    let rows: Vec<String> = m
        .iter()
        .map(|r| {
            let cells: Vec<String> = r.iter().map(latex).collect();
            cells.join(" & ")
        })
        .collect();
    format!(
        "\\begin{{pmatrix}} {} \\end{{pmatrix}}",
        rows.join(" \\\\ ")
    )
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CseBinding {
    pub name: String,
    pub expr: String,
    pub latex: String,
}

pub fn latex(e: &Expr) -> String {
    maxima_rs::to_latex(e)
}

fn latex_const(v: f64) -> String {
    if v == v.floor() && v.is_finite() {
        format!("{}", v as i64)
    } else {
        format!("{:.6}", v)
    }
}

/// Catalog of composable functions/operators for the webUI recursive composer.
pub fn functions_catalog() -> crate::api::FunctionCatalog {
    use crate::api::{FunctionCatalog, FunctionCatalogEntry};

    let mut functions = Vec::new();

    for name in [
        "sin", "cos", "tan", "sinh", "cosh", "tanh", "asin", "acos", "atan", "exp", "ln", "sqrt",
    ] {
        functions.push(FunctionCatalogEntry {
            name: name.to_string(),
            arity: 1,
            kind: "unary",
            maxima_template: format!("{name}({{}})"),
            latex_template: format!("\\{name}({{}})"),
        });
    }
    functions.push(FunctionCatalogEntry {
        name: "factorial".to_string(),
        arity: 1,
        kind: "unary",
        maxima_template: "({})!".to_string(),
        latex_template: "({})!".to_string(),
    });
    for op in ["+", "-", "*", "/", "^"] {
        functions.push(FunctionCatalogEntry {
            name: op.to_string(),
            arity: 2,
            kind: "binary",
            maxima_template: format!("({{}}) {op} ({{}})"),
            latex_template: format!("({{}}) {op} ({{}})"),
        });
    }
    for name in ["expand", "factor", "ratsimp"] {
        functions.push(FunctionCatalogEntry {
            name: name.to_string(),
            arity: 1,
            kind: "cas",
            maxima_template: format!("{name}({{}})"),
            latex_template: format!("{name}({{}})"),
        });
    }
    for name in ["diff", "integrate", "solve"] {
        functions.push(FunctionCatalogEntry {
            name: name.to_string(),
            arity: 2,
            kind: "cas",
            maxima_template: format!("{name}({{}}, x)"),
            latex_template: if name == "diff" {
                "\\frac{d}{dx}({})".to_string()
            } else {
                format!("{name}({{}}, x)")
            },
        });
    }
    functions.push(FunctionCatalogEntry {
        name: "limit".to_string(),
        arity: 3,
        kind: "cas",
        maxima_template: "limit({}, x, 0)".to_string(),
        latex_template: "\\lim_{x \\to 0} {}".to_string(),
    });
    functions.push(FunctionCatalogEntry {
        name: "defint".to_string(),
        arity: 4,
        kind: "cas",
        maxima_template: "defint({}, x, 0, 1)".to_string(),
        latex_template: "\\int_{0}^{1} {} \\, dx".to_string(),
    });
    functions.push(FunctionCatalogEntry {
        name: "ode2".to_string(),
        arity: 3,
        kind: "cas",
        maxima_template: "ode2({}, y, x)".to_string(),
        latex_template: "ode2({}, y, x)".to_string(),
    });
    functions.push(FunctionCatalogEntry {
        name: "taylor".to_string(),
        arity: 2,
        kind: "cas",
        maxima_template: "taylor({}, x, 0, 6)".to_string(),
        latex_template: "taylor({}, x, 0, 6)".to_string(),
    });

    // Special functions & distributions (Phase P6)
    for (name, latex_tpl) in [
        ("erf", r"\operatorname{erf}({})"),
        ("erfc", r"\operatorname{erfc}({})"),
        ("airy_ai", r"\operatorname{Ai}({})"),
        ("airy_bi", r"\operatorname{Bi}({})"),
        ("delta", r"\delta({})"),
        ("unit_step", r"\theta({})"),
    ] {
        functions.push(FunctionCatalogEntry {
            name: name.to_string(),
            arity: 1,
            kind: "unary",
            maxima_template: format!("{name}({{}})"),
            latex_template: latex_tpl.to_string(),
        });
    }
    for (name, maxima_tpl, latex_tpl) in [
        (
            "gamma_incomplete",
            "gamma_incomplete({}, x)",
            r"\Gamma({}, x)",
        ),
        ("binomial", "binomial({}, k)", r"\binom{}{k}"),
        ("bessel_j", "bessel_j(0, {})", r"J_0({})"),
        ("bessel_y", "bessel_y(0, {})", r"Y_0({})"),
        ("bessel_i", "bessel_i(0, {})", r"I_0({})"),
        ("bessel_k", "bessel_k(0, {})", r"K_0({})"),
        ("psi", "psi[0]({})", r"\psi^{(0)}({})"),
    ] {
        functions.push(FunctionCatalogEntry {
            name: name.to_string(),
            arity: 2,
            kind: "unary",
            maxima_template: maxima_tpl.to_string(),
            latex_template: latex_tpl.to_string(),
        });
    }

    FunctionCatalog { functions }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ComputeRequest;

    fn request(expression: &str, operation: &str) -> ComputeRequest {
        ComputeRequest {
            expression: expression.into(),
            input_format: "maxima".into(),
            operation: operation.into(),
            variables: Vec::new(),
            variable: String::new(),
            float_type: "f64".into(),
            fast_math: true,
            env: HashMap::new(),
            params: HashMap::new(),
            session_context: None,
        }
    }

    fn result_of(resp: &ComputeResponse) -> &str {
        &resp.result
    }

    #[test]
    fn test_simplify_operation() {
        let resp = compute(&request("sin(x)^2 + cos(x)^2", "simplify"));
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(result_of(&resp), "1");
        assert_eq!(resp.status, Status::Ok);
    }

    #[test]
    fn test_optimize_alias_operation() {
        let resp = compute(&request("x + 0", "optimize"));
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(result_of(&resp), "x");
        assert_eq!(resp.status, Status::Ok);
    }

    #[test]
    fn test_expand_operation() {
        let resp = compute(&request("(x + y)^2", "expand"));
        assert!(resp.success, "error: {:?}", resp.error);
        assert!(resp.result.contains("x") && resp.result.contains("y"));
        assert_eq!(resp.status, Status::Ok);
    }

    #[test]
    fn test_factor_operation() {
        let resp = compute(&request("x^2 - 1", "factor"));
        assert!(resp.success, "error: {:?}", resp.error);
        assert!(resp.result.contains("(x - 1)") || resp.result.contains("(x + 1)"));
        assert_eq!(resp.status, Status::Ok);
    }

    #[test]
    fn test_ratsimp_operation() {
        let resp = compute(&request("(x^2 - 1)/(x - 1)", "ratsimp"));
        assert!(resp.success, "error: {:?}", resp.error);
        assert!(resp.result.contains("x + 1"));
        assert_eq!(resp.status, Status::Ok);
    }

    #[test]
    fn test_partfrac_operation() {
        let mut req = request("1/(x^2 - 1)", "partfrac");
        req.variable = "x".into();
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
    }

    #[test]
    fn test_integrate_operation() {
        let mut req = request("x^2", "integrate");
        req.variable = "x".into();
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.verified, Some(true));
    }

    #[test]
    fn test_integrate_unevaluated() {
        let mut req = request("exp(-x^2)", "integrate");
        req.variable = "x".into();
        let resp = compute(&req);
        assert!(resp.success);
        assert_eq!(resp.status, Status::Unevaluated);
        assert!(!resp.warnings.is_empty());
    }

    #[test]
    fn test_defint_operation() {
        let mut req = request("x^2", "defint");
        req.params.insert("variable".into(), serde_json::json!("x"));
        req.params.insert("lower".into(), serde_json::json!("0"));
        req.params.insert("upper".into(), serde_json::json!("1"));
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.result, "1/3");
    }

    #[test]
    fn test_defint_divergent() {
        let mut req = request("1/x^2", "defint");
        req.params.insert("variable".into(), serde_json::json!("x"));
        req.params.insert("lower".into(), serde_json::json!("-1"));
        req.params.insert("upper".into(), serde_json::json!("1"));
        let resp = compute(&req);
        assert!(resp.success);
        assert_eq!(resp.status, Status::Divergent);
    }

    #[test]
    fn test_defint_embedded_command() {
        let req = request("defint(1/x^2, x, 1, 2)", "defint");
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.result, "1/2");
    }

    #[test]
    fn test_cas_embedded_commands_dispatch() {
        // integrate(x^3, x)
        let resp = compute(&request("integrate(x^3, x)", "simplify"));
        assert!(resp.success, "integrate error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert!(resp.result.contains("x ^ 4") || resp.result.contains("x^4"));

        // limit(sin(x)/x, x, 0)
        let resp = compute(&request("limit(sin(x)/x, x, 0)", "simplify"));
        assert!(resp.success, "limit error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.result, "1");

        // taylor(sin(x), x, 0, 5)
        let resp = compute(&request("taylor(sin(x), x, 0, 5)", "simplify"));
        assert!(resp.success, "taylor error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);

        // solve(x^2 - 4, x)
        let resp = compute(&request("solve(x^2 - 4, x)", "simplify"));
        assert!(resp.success, "solve error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.outputs.len(), 2);

        // ode2(diff(y, x) + y, y, x)
        let resp = compute(&request("ode2(diff(y, x) + y, y, x)", "simplify"));
        assert!(resp.success, "ode2 error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert!(resp.extra.contains_key("constants"));

        // partfrac(1/(x^2 - 1), x)
        let resp = compute(&request("partfrac(1/(x^2 - 1), x)", "simplify"));
        assert!(resp.success, "partfrac error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
    }

    #[test]
    fn test_limit_operation() {
        let mut req = request("sin(x)/x", "limit");
        req.params.insert("variable".into(), serde_json::json!("x"));
        req.params.insert("point".into(), serde_json::json!("0"));
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.result, "1");
    }

    #[test]
    fn test_taylor_operation() {
        let mut req = request("sin(x)", "taylor");
        req.params.insert("variable".into(), serde_json::json!("x"));
        req.params.insert("order".into(), serde_json::json!(5));
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
    }

    #[test]
    fn test_solve_operation() {
        let mut req = request("x^2 - 1", "solve");
        req.variable = "x".into();
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.outputs.len(), 2);
        assert_eq!(resp.verified, Some(true));
    }

    #[test]
    fn test_solve_no_solution() {
        let mut req = request("1", "solve");
        req.variable = "x".into();
        let resp = compute(&req);
        assert!(resp.success);
        assert_eq!(resp.status, Status::NoSolution);
    }

    #[test]
    fn test_ode2_operation() {
        let mut req = request("diff(y, x) + y", "ode2");
        req.params
            .insert("dependent".into(), serde_json::json!("y"));
        req.params.insert("variable".into(), serde_json::json!("x"));
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.verified, Some(true));
        assert!(resp.extra.contains_key("constants"));
    }

    #[test]
    fn test_ode2_hard_stop_verification() {
        let mut req = request("diff(y, x) + 2*y", "ode2");
        req.params
            .insert("dependent".into(), serde_json::json!("y"));
        req.params.insert("variable".into(), serde_json::json!("x"));
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert_eq!(resp.verified, Some(true));
        assert!(
            resp.result.contains("_C1")
                && resp.result.contains("exp")
                && (resp.result.contains("-2") || resp.result.contains("(-(2 / 1))")),
            "resp.result was: {}",
            resp.result
        );
    }

    #[test]
    fn test_integrate_proven_non_elementary() {
        let mut req = request("exp(-x^2)", "integrate");
        req.params.insert("variable".into(), serde_json::json!("x"));
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Unevaluated);
        assert_eq!(resp.verified, Some(false));
        assert!(
            resp.warnings
                .iter()
                .any(|w| w.contains("proven non-elementary")),
            "expected proven non-elementary warning, got {:?}",
            resp.warnings
        );
    }

    #[test]
    fn test_solve_partial_status() {
        // x * (x^5 + x + 1) = x^6 + x^2 + x has root x = 0, leaving unsolvable quintic x^5 + x + 1
        let mut req = request("x^6 + x^2 + x", "solve");
        req.variable = "x".into();
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Partial);
        assert_eq!(resp.verified, Some(true));
        assert_eq!(resp.outputs.len(), 1);
        assert!(
            resp.warnings
                .iter()
                .any(|w| w.contains("partial factorization")),
            "expected partial factorization warning, got {:?}",
            resp.warnings
        );
    }

    #[test]
    fn test_taylor_nonzero_center() {
        let mut req = request("sin(x)", "taylor");
        req.params.insert("variable".into(), serde_json::json!("x"));
        req.params.insert("center".into(), serde_json::json!("1"));
        req.params.insert("order".into(), serde_json::json!(2));
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert!(
            resp.result.contains("O((x - 1)^3)"),
            "expected O((x - 1)^3) in result, got: {}",
            resp.result
        );
    }

    #[test]
    fn test_differentiate_operation() {
        let mut req = request("x^2", "differentiate");
        req.variables = vec!["x".into()];
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        let results = resp
            .extra
            .get("results")
            .and_then(|v| v.as_array())
            .expect("results array");
        assert_eq!(results.len(), 1);
        let derivative = results[0]
            .get("result")
            .and_then(|v| v.as_str())
            .expect("derivative string");
        assert!(
            derivative.contains('x'),
            "unexpected derivative: {derivative}"
        );
    }

    #[test]
    fn test_rust_gradient_operation() {
        let mut req = request("x^2 + y^2", "rust_gradient");
        req.variables = vec!["x".into(), "y".into()];
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert_eq!(resp.status, Status::Ok);
        assert!(resp.rust_code.is_some());
        assert!(resp.rust_code.unwrap().contains("compute_gradient"));
    }

    #[test]
    fn test_evaluate_operation() {
        let mut req = request("x + 1", "evaluate");
        req.env.insert("x".into(), "2".into());
        let resp = compute(&req);
        assert!(resp.success, "error: {:?}", resp.error);
        assert!(
            result_of(&resp).starts_with('3'),
            "unexpected value: {}",
            result_of(&resp)
        );
    }

    #[test]
    fn test_parse_endpoint() {
        let req = ParseRequest {
            expression: "sin(x) + y".into(),
            input_format: "maxima".into(),
        };
        let resp = parse(&req);
        assert!(resp.ok);
        assert!(resp.variables.contains(&"x".to_string()));
        assert!(resp.variables.contains(&"y".to_string()));
        assert!(resp.latex.is_some());

        let bad_req = ParseRequest {
            expression: "sin(x +".into(),
            input_format: "maxima".into(),
        };
        let bad_resp = parse(&bad_req);
        assert!(!bad_resp.ok);
        assert!(bad_resp.error_span.is_some());
    }

    #[test]
    fn test_unknown_operation_is_error() {
        let resp = compute(&request("x", "does-not-exist"));
        assert!(!resp.success);
        assert_eq!(resp.status, Status::Error);
        assert!(resp.error.is_some());
    }

    #[test]
    fn test_rules_catalog_shape() {
        let catalog = rules_catalog();
        assert!(catalog.total >= 92, "expected >= 92 rules");
        assert_eq!(catalog.total, catalog.rules.len());

        let summed: usize = catalog.by_file.iter().map(|f| f.count).sum();
        assert_eq!(summed, catalog.total);

        for file in [
            "simp.lisp",
            "trigi.lisp",
            "sinh.lisp",
            "nrat4.lisp",
            "sfacts.lisp",
        ] {
            assert!(
                catalog.by_file.iter().any(|f| f.file == file),
                "missing file {file}"
            );
        }

        for rule in &catalog.rules {
            assert!(!rule.name.is_empty());
            assert!(!rule.source_file.is_empty());
            assert!(!rule.source_fn.is_empty());
            assert!(!rule.identity.is_empty());
        }
    }

    #[test]
    fn test_provenance_operation() {
        let resp = compute(&request("", "provenance"));
        assert!(resp.success, "error: {:?}", resp.error);
        let total = resp
            .extra
            .get("total")
            .and_then(|v| v.as_u64())
            .expect("total");
        assert!(total >= 92);
        assert!(resp.extra.contains_key("by_file"));
        assert!(resp.extra.contains_key("rules"));
    }

    #[test]
    fn test_session_context_64kb_cap() {
        let mut ctx = SessionContext::default();
        for i in 0..40 {
            ctx.outputs.insert(format!("o{i}"), "x".repeat(2000));
        }
        let err = validate_session_context(&ctx).expect_err("must reject > 64KB session_context");
        assert!(
            err.contains("65536"),
            "expected byte limit in error, got: {err}"
        );
    }
}
