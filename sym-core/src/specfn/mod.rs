//! Special Functions Engine & Centralized Table Dispatch.
//!
//! Citations:
//! - Maxima 5.50: `src/specfn.lisp`, `src/bessel.lisp`, `src/airy.lisp`, `share/orthopoly/orthopoly.lisp`.
//! - ADR-0011: Special Functions, Operational Laplace Transforms, and Scoped Assumptions Architecture.

pub mod airy;
pub mod bessel;
pub mod gamma;
pub mod orthopoly;

use crate::expr::Expr;

/// Enumeration of non-elementary special functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SpecialFnKind {
    /// $\Gamma(z)$ — Euler Gamma function
    Gamma,
    /// $\Gamma(a, z)$ — Upper incomplete Gamma function
    GammaIncomplete,
    /// $\binom{n}{k}$ — Binomial coefficient
    Binomial,
    /// $\beta(a, b)$ — Euler Beta function
    Beta,
    /// $\psi(n, z)$ — Polygamma function (or digamma if $n=0$)
    Psi,
    /// $\text{erf}(z)$ — Gauss Error function
    Erf,
    /// $\text{erfc}(z)$ — Complementary Error function
    Erfc,
    /// $J_\nu(z)$ — Bessel function of the first kind
    BesselJ,
    /// $Y_\nu(z)$ — Bessel function of the second kind
    BesselY,
    /// $I_\nu(z)$ — Modified Bessel function of the first kind
    BesselI,
    /// $K_\nu(z)$ — Modified Bessel function of the second kind
    BesselK,
    /// $\text{Ai}(z)$ — Airy function of the first kind
    AiryAi,
    /// $\text{Ai}'(z)$ — Derivative of the Airy Ai function
    AiryAiPrime,
    /// $\text{Bi}(z)$ — Airy function of the second kind
    AiryBi,
    /// $\text{Bi}'(z)$ — Derivative of the Airy Bi function
    AiryBiPrime,
    /// $P_n(x)$ — Legendre polynomial of degree $n$
    LegendreP,
    /// $T_n(x)$ — Chebyshev polynomial of the first kind
    ChebyshevT,
    /// $U_n(x)$ — Chebyshev polynomial of the second kind
    ChebyshevU,
    /// $H_n(x)$ — Hermite polynomial (physicist's convention)
    HermiteH,
    /// $L_n(x)$ — Laguerre polynomial
    LaguerreL,
    /// Dirac delta distribution $\delta(x)$.
    Delta,
    /// Heaviside unit step function $\theta(x)$.
    UnitStep,
    /// Generalized factorial $\operatorname{genfact}(x, y, z)$ (used for double factorial $n!! = \operatorname{genfact}(n, n/2, 2)$).
    Genfact,
}

impl SpecialFnKind {
    /// Canonical Maxima function name.
    pub fn as_str(&self) -> &'static str {
        match self {
            SpecialFnKind::Gamma => "gamma",
            SpecialFnKind::GammaIncomplete => "gamma_incomplete",
            SpecialFnKind::Binomial => "binomial",
            SpecialFnKind::Beta => "beta",
            SpecialFnKind::Psi => "psi",
            SpecialFnKind::Erf => "erf",
            SpecialFnKind::Erfc => "erfc",
            SpecialFnKind::BesselJ => "bessel_j",
            SpecialFnKind::BesselY => "bessel_y",
            SpecialFnKind::BesselI => "bessel_i",
            SpecialFnKind::BesselK => "bessel_k",
            SpecialFnKind::AiryAi => "airy_ai",
            SpecialFnKind::AiryAiPrime => "airy_dai",
            SpecialFnKind::AiryBi => "airy_bi",
            SpecialFnKind::AiryBiPrime => "airy_dbi",
            SpecialFnKind::LegendreP => "legendre_p",
            SpecialFnKind::ChebyshevT => "chebyshev_t",
            SpecialFnKind::ChebyshevU => "chebyshev_u",
            SpecialFnKind::HermiteH => "hermite",
            SpecialFnKind::LaguerreL => "laguerre",
            SpecialFnKind::Delta => "delta",
            SpecialFnKind::UnitStep => "unit_step",
            SpecialFnKind::Genfact => "genfact",
        }
    }

    /// Parse from Maxima identifier string.
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "gamma" | "%gamma" => Some(SpecialFnKind::Gamma),
            "gamma_incomplete" | "%gamma_incomplete" => Some(SpecialFnKind::GammaIncomplete),
            "binomial" | "%binomial" => Some(SpecialFnKind::Binomial),
            "beta" | "%beta" => Some(SpecialFnKind::Beta),
            "psi" | "%psi" => Some(SpecialFnKind::Psi),
            "erf" | "%erf" => Some(SpecialFnKind::Erf),
            "erfc" | "%erfc" => Some(SpecialFnKind::Erfc),
            "bessel_j" | "%bessel_j" => Some(SpecialFnKind::BesselJ),
            "bessel_y" | "%bessel_y" => Some(SpecialFnKind::BesselY),
            "bessel_i" | "%bessel_i" => Some(SpecialFnKind::BesselI),
            "bessel_k" | "%bessel_k" => Some(SpecialFnKind::BesselK),
            "airy_ai" | "%airy_ai" => Some(SpecialFnKind::AiryAi),
            "airy_dai" | "%airy_dai" => Some(SpecialFnKind::AiryAiPrime),
            "airy_bi" | "%airy_bi" => Some(SpecialFnKind::AiryBi),
            "airy_dbi" | "%airy_dbi" => Some(SpecialFnKind::AiryBiPrime),
            "legendre_p" | "$legendre_p" => Some(SpecialFnKind::LegendreP),
            "chebyshev_t" | "$chebyshev_t" => Some(SpecialFnKind::ChebyshevT),
            "chebyshev_u" | "$chebyshev_u" => Some(SpecialFnKind::ChebyshevU),
            "hermite" | "$hermite" => Some(SpecialFnKind::HermiteH),
            "laguerre" | "$laguerre" => Some(SpecialFnKind::LaguerreL),
            "delta" => Some(SpecialFnKind::Delta),
            "unit_step" | "hstep" => Some(SpecialFnKind::UnitStep),
            "genfact" | "%genfact" => Some(SpecialFnKind::Genfact),
            _ => None,
        }
    }

    /// Expected argument arity.
    pub fn expected_arity(&self) -> usize {
        match self {
            SpecialFnKind::Gamma
            | SpecialFnKind::Erf
            | SpecialFnKind::Erfc
            | SpecialFnKind::AiryAi
            | SpecialFnKind::AiryAiPrime
            | SpecialFnKind::AiryBi
            | SpecialFnKind::AiryBiPrime => 1,
            SpecialFnKind::Beta
            | SpecialFnKind::GammaIncomplete
            | SpecialFnKind::Binomial
            | SpecialFnKind::BesselJ
            | SpecialFnKind::BesselY
            | SpecialFnKind::BesselI
            | SpecialFnKind::BesselK
            | SpecialFnKind::LegendreP
            | SpecialFnKind::ChebyshevT
            | SpecialFnKind::ChebyshevU
            | SpecialFnKind::HermiteH
            | SpecialFnKind::LaguerreL => 2,
            SpecialFnKind::Delta | SpecialFnKind::UnitStep => 1,
            SpecialFnKind::Psi => 1, // Can be 1 (digamma) or 2 (polygamma)
            SpecialFnKind::Genfact => 3,
        }
    }

    /// Evaluate known exact values.
    pub fn eval_exact(&self, args: &[Expr]) -> Option<Expr> {
        match self {
            SpecialFnKind::Gamma if !args.is_empty() => gamma::gamma_eval(&args[0]),
            SpecialFnKind::GammaIncomplete if args.len() >= 2 => {
                gamma::gamma_incomplete_eval(&args[0], &args[1])
            }
            SpecialFnKind::Binomial if args.len() >= 2 => gamma::binomial_eval(&args[0], &args[1]),
            SpecialFnKind::Beta if args.len() >= 2 => gamma::beta_eval(&args[0], &args[1]),
            SpecialFnKind::Erf if !args.is_empty() => gamma::erf_eval(&args[0]),
            SpecialFnKind::Erfc if !args.is_empty() => gamma::erfc_eval(&args[0]),
            SpecialFnKind::BesselJ if args.len() >= 2 => bessel::bessel_j_eval(&args[0], &args[1]),
            SpecialFnKind::BesselI if args.len() >= 2 => bessel::bessel_i_eval(&args[0], &args[1]),
            SpecialFnKind::Genfact if args.len() >= 3 => {
                gamma::genfact_eval(&args[0], &args[1], &args[2])
            }
            SpecialFnKind::Delta | SpecialFnKind::UnitStep => None,
            _ => None,
        }
    }

    /// Evaluate numerically in `f64` when exact symbolic reduction is unavailable.
    pub fn eval_f64(
        &self,
        args: &[Expr],
        env: &std::collections::HashMap<String, f64>,
    ) -> Option<f64> {
        match self {
            SpecialFnKind::Gamma if !args.is_empty() => {
                let x = args[0].eval(env)?;
                gamma::gamma_f64(x)
            }
            SpecialFnKind::GammaIncomplete if args.len() >= 2 => {
                let a = args[0].eval(env)?;
                let z = args[1].eval(env)?;
                gamma::gamma_incomplete_f64(a, z)
            }
            SpecialFnKind::Erfc if !args.is_empty() => {
                let x = args[0].eval(env)?;
                if !x.is_finite() {
                    return None;
                }
                let g = gamma::gamma_incomplete_f64(0.5, x * x)?;
                let erfc_pos = g / std::f64::consts::PI.sqrt();
                Some(if x >= 0.0 { erfc_pos } else { 2.0 - erfc_pos })
            }
            SpecialFnKind::Erf if !args.is_empty() => {
                let x = args[0].eval(env)?;
                if !x.is_finite() {
                    return None;
                }
                let g = gamma::gamma_incomplete_f64(0.5, x * x)?;
                let erfc_pos = g / std::f64::consts::PI.sqrt();
                Some(if x >= 0.0 {
                    1.0 - erfc_pos
                } else {
                    erfc_pos - 1.0
                })
            }
            SpecialFnKind::Binomial if args.len() >= 2 => {
                let n = args[0].eval(env)?;
                let k = args[1].eval(env)?;
                gamma::binomial_f64(n, k)
            }
            SpecialFnKind::Delta => None,
            SpecialFnKind::UnitStep => {
                let x = args.first()?.eval(env)?;
                if x > 0.0 {
                    Some(1.0)
                } else if x < 0.0 {
                    Some(0.0)
                } else {
                    None
                }
            }
            SpecialFnKind::Genfact if args.len() >= 3 => {
                let x = args[0].eval(env)?;
                let y = args[1].eval(env)?;
                let z = args[2].eval(env)?;
                gamma::genfact_f64(x, y, z)
            }
            _ => None,
        }
    }

    /// Render to LaTeX format.
    pub fn to_latex(&self, args: &[Expr]) -> String {
        let fmt_arg = |i: usize| -> String {
            if i < args.len() {
                crate::latex::to_latex(&args[i])
            } else {
                String::new()
            }
        };
        match self {
            SpecialFnKind::Gamma => format!(r"\Gamma\left({}\right)", fmt_arg(0)),
            SpecialFnKind::GammaIncomplete => {
                format!(r"\Gamma\left({}, {}\right)", fmt_arg(0), fmt_arg(1))
            }
            SpecialFnKind::Binomial => {
                format!(r"\binom{{{}}}{{{}}}", fmt_arg(0), fmt_arg(1))
            }
            SpecialFnKind::Beta => {
                format!(r"\mathrm{{B}}\left({}, {}\right)", fmt_arg(0), fmt_arg(1))
            }
            SpecialFnKind::Psi => {
                if args.len() <= 1 {
                    format!(r"\psi\left({}\right)", fmt_arg(0))
                } else {
                    format!(r"\psi^{{({})}}\left({}\right)", fmt_arg(0), fmt_arg(1))
                }
            }
            SpecialFnKind::Erf => format!(r"\mathrm{{erf}}\left({}\right)", fmt_arg(0)),
            SpecialFnKind::Erfc => format!(r"\mathrm{{erfc}}\left({}\right)", fmt_arg(0)),
            SpecialFnKind::BesselJ => format!(r"J_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1)),
            SpecialFnKind::BesselY => format!(r"Y_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1)),
            SpecialFnKind::BesselI => format!(r"I_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1)),
            SpecialFnKind::BesselK => format!(r"K_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1)),
            SpecialFnKind::AiryAi => format!(r"\mathrm{{Ai}}\left({}\right)", fmt_arg(0)),
            SpecialFnKind::AiryAiPrime => format!(r"\mathrm{{Ai}}'\left({}\right)", fmt_arg(0)),
            SpecialFnKind::AiryBi => format!(r"\mathrm{{Bi}}\left({}\right)", fmt_arg(0)),
            SpecialFnKind::AiryBiPrime => format!(r"\mathrm{{Bi}}'\left({}\right)", fmt_arg(0)),
            SpecialFnKind::LegendreP => format!(r"P_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1)),
            SpecialFnKind::ChebyshevT => {
                format!(r"T_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1))
            }
            SpecialFnKind::ChebyshevU => {
                format!(r"U_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1))
            }
            SpecialFnKind::HermiteH => format!(r"H_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1)),
            SpecialFnKind::LaguerreL => format!(r"L_{{{}}}\left({}\right)", fmt_arg(0), fmt_arg(1)),
            SpecialFnKind::Delta => format!(r"\delta\left({}\right)", fmt_arg(0)),
            SpecialFnKind::UnitStep => format!(r"\theta\left({}\right)", fmt_arg(0)),
            SpecialFnKind::Genfact => {
                if args.len() >= 3
                    && let Expr::Const(step) = &args[2]
                    && *step == crate::rational::BigRational::from_integer(2.into())
                    && matches!(&args[1], Expr::Div(n, d) if n.as_ref() == &args[0] && d.as_ref() == &Expr::int(2))
                {
                    format!(r"\left({}\right)!!", fmt_arg(0))
                } else {
                    format!(
                        r"\operatorname{{genfact}}\left({}, {}, {}\right)",
                        fmt_arg(0),
                        fmt_arg(1),
                        fmt_arg(2)
                    )
                }
            }
        }
    }
}

impl std::str::FromStr for SpecialFnKind {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_name(s).ok_or(())
    }
}

/// Table-driven differentiation for special functions:
///
/// Dispatches to the corresponding module using the chain rule.
pub fn diff_special_fn(kind: SpecialFnKind, args: &[Expr], var: &str) -> Expr {
    match kind {
        SpecialFnKind::Gamma => gamma::diff_gamma(args, var),
        SpecialFnKind::GammaIncomplete => gamma::diff_gamma_incomplete(args, var),
        SpecialFnKind::Binomial => gamma::diff_binomial(args, var),
        SpecialFnKind::Beta => gamma::diff_beta(args, var),
        SpecialFnKind::Psi => gamma::diff_psi(args, var),
        SpecialFnKind::Erf => gamma::diff_erf(args, var),
        SpecialFnKind::Erfc => gamma::diff_erfc(args, var),
        SpecialFnKind::BesselJ => bessel::diff_bessel_j(args, var),
        SpecialFnKind::BesselY => bessel::diff_bessel_y(args, var),
        SpecialFnKind::BesselI => bessel::diff_bessel_i(args, var),
        SpecialFnKind::BesselK => bessel::diff_bessel_k(args, var),
        SpecialFnKind::AiryAi => airy::diff_airy_ai(args, var),
        SpecialFnKind::AiryAiPrime => airy::diff_airy_ai_prime(args, var),
        SpecialFnKind::AiryBi => airy::diff_airy_bi(args, var),
        SpecialFnKind::AiryBiPrime => airy::diff_airy_bi_prime(args, var),
        SpecialFnKind::LegendreP => orthopoly::diff_legendre_p(args, var),
        SpecialFnKind::ChebyshevT => orthopoly::diff_chebyshev_t(args, var),
        SpecialFnKind::ChebyshevU => orthopoly::diff_chebyshev_u(args, var),
        SpecialFnKind::HermiteH => orthopoly::diff_hermite_h(args, var),
        SpecialFnKind::LaguerreL => orthopoly::diff_laguerre_l(args, var),
        SpecialFnKind::UnitStep => Expr::mul(
            Expr::special_fn(SpecialFnKind::Delta, vec![args[0].clone()]),
            crate::diff::differentiate(&args[0], var),
        ),
        SpecialFnKind::Delta => Expr::derivative(
            Expr::special_fn(SpecialFnKind::Delta, vec![args[0].clone()]),
            Expr::var(var),
        ),
        SpecialFnKind::Genfact => Expr::derivative(
            Expr::special_fn(SpecialFnKind::Genfact, args.to_vec()),
            Expr::var(var),
        ),
    }
}

/// Decode a serialized special function symbol.
pub fn decode_special_fn(s: &str) -> Option<Expr> {
    let mut parts = s.splitn(2, ':');
    let kind_str = parts.next()?;
    let kind = SpecialFnKind::from_name(kind_str)?;
    let args_str = parts.next().unwrap_or("");
    if args_str.is_empty() {
        return Some(Expr::special_fn(kind, Vec::new()));
    }
    let arg_tokens: Vec<&str> = args_str.split(',').collect();
    let mut args = Vec::with_capacity(arg_tokens.len());
    for tok in arg_tokens {
        args.push(Expr::var(tok.trim()));
    }
    Some(Expr::special_fn(kind, args))
}
