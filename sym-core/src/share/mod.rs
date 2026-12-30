//! Pure-Rust implementations of high-value Maxima `share/` packages.

pub mod fft;
pub mod fourier_elim;
pub mod odepack;
pub mod quadpack;
pub mod simplex;
pub mod solve_rec;
pub mod stats;

pub use fft::{fft, fft_radix2_inplace, inverse_fft, inverse_real_fft, real_fft};
pub use fourier_elim::{Constraint, FourierResult, RelKind, fourier_elim, is_feasible};
pub use odepack::{OdeError, dlsode_bdf, rk4_fixed, rk45_adaptive};
pub use quadpack::quad_qagp_f64;
pub use simplex::{LpConstraint, LpOutcome, LpSense, maximize_lp, minimize_lp};
pub use solve_rec::{solve_const_rec, solve_first_order_rec, solve_rec_rat};

/// Feature-independent recursive variable substitution helper for `share/` modules.
pub(crate) fn subst_var(
    new_val: &crate::expr::Expr,
    var: &str,
    expr: &crate::expr::Expr,
) -> crate::expr::Expr {
    fn inner(
        new_val: &crate::expr::Expr,
        var: &str,
        expr: &crate::expr::Expr,
        depth: usize,
    ) -> crate::expr::Expr {
        use crate::expr::Expr;
        if depth > 256 {
            return expr.clone();
        }
        match expr {
            Expr::Var(n) if n == var => new_val.clone(),
            Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E => expr.clone(),
            #[cfg(feature = "complex")]
            Expr::I => Expr::I,
            #[cfg(feature = "bfloat")]
            Expr::Bfloat(_) => expr.clone(),
            Expr::Tensor(_, _) => expr.clone(),
            Expr::Add(a, b) => Expr::add(
                inner(new_val, var, a, depth + 1),
                inner(new_val, var, b, depth + 1),
            ),
            Expr::Sub(a, b) => Expr::sub(
                inner(new_val, var, a, depth + 1),
                inner(new_val, var, b, depth + 1),
            ),
            Expr::Mul(a, b) => Expr::mul(
                inner(new_val, var, a, depth + 1),
                inner(new_val, var, b, depth + 1),
            ),
            Expr::Div(a, b) => Expr::div(
                inner(new_val, var, a, depth + 1),
                inner(new_val, var, b, depth + 1),
            ),
            Expr::Pow(a, b) => Expr::pow(
                inner(new_val, var, a, depth + 1),
                inner(new_val, var, b, depth + 1),
            ),
            Expr::Neg(a) => Expr::neg(inner(new_val, var, a, depth + 1)),
            Expr::Sin(a) => Expr::sin(inner(new_val, var, a, depth + 1)),
            Expr::Cos(a) => Expr::cos(inner(new_val, var, a, depth + 1)),
            Expr::Tan(a) => Expr::tan(inner(new_val, var, a, depth + 1)),
            Expr::Sinh(a) => Expr::sinh(inner(new_val, var, a, depth + 1)),
            Expr::Cosh(a) => Expr::cosh(inner(new_val, var, a, depth + 1)),
            Expr::Tanh(a) => Expr::tanh(inner(new_val, var, a, depth + 1)),
            Expr::Asin(a) => Expr::asin(inner(new_val, var, a, depth + 1)),
            Expr::Acos(a) => Expr::acos(inner(new_val, var, a, depth + 1)),
            Expr::Atan(a) => Expr::atan(inner(new_val, var, a, depth + 1)),
            Expr::Atan2(y, x) => Expr::atan2(
                inner(new_val, var, y, depth + 1),
                inner(new_val, var, x, depth + 1),
            ),
            Expr::Abs(a) => Expr::abs(inner(new_val, var, a, depth + 1)),
            Expr::Exp(a) => Expr::exp(inner(new_val, var, a, depth + 1)),
            Expr::Ln(a) => Expr::ln(inner(new_val, var, a, depth + 1)),
            Expr::Sqrt(a) => Expr::sqrt(inner(new_val, var, a, depth + 1)),
            Expr::Factorial(a) => Expr::factorial(inner(new_val, var, a, depth + 1)),
            Expr::Derivative(a, b) => {
                Expr::derivative(inner(new_val, var, a, depth + 1), b.as_ref().clone())
            }
            Expr::Integral(a, b) => {
                Expr::integral(inner(new_val, var, a, depth + 1), b.as_ref().clone())
            }
            Expr::Sum(a, b, c, d) => Expr::sum(
                inner(new_val, var, a, depth + 1),
                b.as_ref().clone(),
                inner(new_val, var, c, depth + 1),
                inner(new_val, var, d, depth + 1),
            ),
            Expr::Matrix(rows) => Expr::Matrix(
                rows.iter()
                    .map(|r| {
                        r.iter()
                            .map(|e| inner(new_val, var, e, depth + 1))
                            .collect()
                    })
                    .collect(),
            ),
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(k, args) => Expr::SpecialFn(
                *k,
                args.iter()
                    .map(|a| inner(new_val, var, a, depth + 1))
                    .collect(),
            ),
            Expr::Call(n, args) => Expr::Call(
                n.clone(),
                args.iter()
                    .map(|a| inner(new_val, var, a, depth + 1))
                    .collect(),
            ),
        }
    }
    inner(new_val, var, expr, 0)
}

/// Names of built-in pure-Rust `share/` packages recognized by `load(...)`.
pub const BUILTIN_SHARE_PACKAGES: &[&str] = &[
    "fourier_elim",
    "simplex",
    "solve_rec",
    "distrib",
    "stats",
    "descriptive",
    "fft",
    "fftpack5",
    "odepack",
    "dynamics",
    "to_poly_solve",
    "eigen",
    "linearalgebra",
    "orthopoly",
    "pdiff",
    // Native core/share packages already built into sym-core:
    "hypergeometric",
    "ode2",
    "grobner",
    "functs",
    "unwind_protect",
    "sqdnst",
    "absimp",
    "simplify_sum",
    "contrib_ode",
    "odelin",
    "stringproc",
    "numericalio",
];
