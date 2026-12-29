//! Special Functions Engine & Centralized Table Dispatch.
//!
//! Citations:
//! - Maxima 5.50: `src/specfn.lisp`, `src/bessel.lisp`, `src/airy.lisp`, `src/gamma.lisp`,
//!   `src/expintegral.lisp`, `src/ellipt.lisp`, `src/hyp.lisp`, `src/hypgeo.lisp`,
//!   `src/hstep.lisp`, `src/sinc.lisp`, `share/orthopoly/orthopoly.lisp`.
//! - ADR-0011: Special Functions, Operational Laplace Transforms, and Scoped Assumptions Architecture.

pub mod airy;
pub mod bessel;
pub mod ellipt;
pub mod expintegral;
pub mod gamma;
pub mod hyp;
pub mod hypgeo;
pub mod lambert;
pub mod orthopoly;
pub mod zeta;

use crate::complex::numeric::C64;
use crate::expr::Expr;

/// Enumeration of non-elementary special functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SpecialFnKind {
    // ── Gamma / Beta / Error / Fresnel ──
    Gamma,
    GammaIncomplete,
    GammaIncompleteLower,
    GammaIncompleteRegularized,
    GammaIncompleteGeneralized,
    LogGamma,
    Binomial,
    Beta,
    BetaIncomplete,
    BetaIncompleteRegularized,
    BetaIncompleteGeneralized,
    Psi,
    Erf,
    Erfc,
    Erfi,
    ErfGeneralized,
    FresnelS,
    FresnelC,
    // ── Bessel / Hankel / Struve / Airy ──
    BesselJ,
    BesselY,
    BesselI,
    BesselK,
    Hankel1,
    Hankel2,
    StruveH,
    StruveL,
    AiryAi,
    AiryAiPrime,
    AiryBi,
    AiryBiPrime,
    // ── Orthogonal Polynomials ──
    LegendreP,
    ChebyshevT,
    ChebyshevU,
    HermiteH,
    LaguerreL,
    // ── Distributions / Step / Sinc / Lambert W / Zeta / Polylog ──
    Delta,
    UnitStep,
    Hstep,
    Sinc,
    Genfact,
    Zeta,
    Polylog,
    LambertW,
    GeneralizedLambertW,
    // ── Exponential Integrals ──
    ExpIntegralE,
    ExpIntegralE1,
    ExpIntegralEi,
    ExpIntegralLi,
    ExpIntegralSi,
    ExpIntegralCi,
    ExpIntegralShi,
    ExpIntegralChi,
    // ── Elliptic Integrals & Jacobi Elliptic Functions ──
    EllipticKc,
    EllipticEc,
    EllipticF,
    EllipticE,
    EllipticPi,
    JacobiSn,
    JacobiCn,
    JacobiDn,
    JacobiNs,
    JacobiSc,
    JacobiSd,
    JacobiNc,
    JacobiCs,
    JacobiCd,
    JacobiNd,
    JacobiDs,
    JacobiDc,
    JacobiAm,
    InverseJacobiSn,
    InverseJacobiCn,
    InverseJacobiDn,
    InverseJacobiNs,
    InverseJacobiNc,
    InverseJacobiNd,
    InverseJacobiSc,
    InverseJacobiSd,
    InverseJacobiCs,
    InverseJacobiCd,
    InverseJacobiDs,
    InverseJacobiDc,
    EllipticEu,
    CarlsonRc,
    CarlsonRf,
    CarlsonRd,
    CarlsonRj,
    // ── Hypergeometric ──
    Hypergeometric,
}

impl SpecialFnKind {
    /// Canonical Maxima function name.
    pub fn as_str(&self) -> &'static str {
        match self {
            SpecialFnKind::Gamma => "gamma",
            SpecialFnKind::GammaIncomplete => "gamma_incomplete",
            SpecialFnKind::GammaIncompleteLower => "gamma_incomplete_lower",
            SpecialFnKind::GammaIncompleteRegularized => "gamma_incomplete_regularized",
            SpecialFnKind::GammaIncompleteGeneralized => "gamma_incomplete_generalized",
            SpecialFnKind::LogGamma => "log_gamma",
            SpecialFnKind::Binomial => "binomial",
            SpecialFnKind::Beta => "beta",
            SpecialFnKind::BetaIncomplete => "beta_incomplete",
            SpecialFnKind::BetaIncompleteRegularized => "beta_incomplete_regularized",
            SpecialFnKind::BetaIncompleteGeneralized => "beta_incomplete_generalized",
            SpecialFnKind::Psi => "psi",
            SpecialFnKind::Erf => "erf",
            SpecialFnKind::Erfc => "erfc",
            SpecialFnKind::Erfi => "erfi",
            SpecialFnKind::ErfGeneralized => "erf_generalized",
            SpecialFnKind::FresnelS => "fresnel_s",
            SpecialFnKind::FresnelC => "fresnel_c",
            SpecialFnKind::BesselJ => "bessel_j",
            SpecialFnKind::BesselY => "bessel_y",
            SpecialFnKind::BesselI => "bessel_i",
            SpecialFnKind::BesselK => "bessel_k",
            SpecialFnKind::Hankel1 => "hankel_1",
            SpecialFnKind::Hankel2 => "hankel_2",
            SpecialFnKind::StruveH => "struve_h",
            SpecialFnKind::StruveL => "struve_l",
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
            SpecialFnKind::Hstep => "hstep",
            SpecialFnKind::Sinc => "sinc",
            SpecialFnKind::Genfact => "genfact",
            SpecialFnKind::Zeta => "zeta",
            SpecialFnKind::Polylog => "li",
            SpecialFnKind::LambertW => "lambert_w",
            SpecialFnKind::GeneralizedLambertW => "generalized_lambert_w",
            SpecialFnKind::ExpIntegralE => "expintegral_e",
            SpecialFnKind::ExpIntegralE1 => "expintegral_e1",
            SpecialFnKind::ExpIntegralEi => "expintegral_ei",
            SpecialFnKind::ExpIntegralLi => "expintegral_li",
            SpecialFnKind::ExpIntegralSi => "expintegral_si",
            SpecialFnKind::ExpIntegralCi => "expintegral_ci",
            SpecialFnKind::ExpIntegralShi => "expintegral_shi",
            SpecialFnKind::ExpIntegralChi => "expintegral_chi",
            SpecialFnKind::EllipticKc => "elliptic_kc",
            SpecialFnKind::EllipticEc => "elliptic_ec",
            SpecialFnKind::EllipticF => "elliptic_f",
            SpecialFnKind::EllipticE => "elliptic_e",
            SpecialFnKind::EllipticPi => "elliptic_pi",
            SpecialFnKind::JacobiSn => "jacobi_sn",
            SpecialFnKind::JacobiCn => "jacobi_cn",
            SpecialFnKind::JacobiDn => "jacobi_dn",
            SpecialFnKind::JacobiNs => "jacobi_ns",
            SpecialFnKind::JacobiSc => "jacobi_sc",
            SpecialFnKind::JacobiSd => "jacobi_sd",
            SpecialFnKind::JacobiNc => "jacobi_nc",
            SpecialFnKind::JacobiCs => "jacobi_cs",
            SpecialFnKind::JacobiCd => "jacobi_cd",
            SpecialFnKind::JacobiNd => "jacobi_nd",
            SpecialFnKind::JacobiDs => "jacobi_ds",
            SpecialFnKind::JacobiDc => "jacobi_dc",
            SpecialFnKind::JacobiAm => "jacobi_am",
            SpecialFnKind::InverseJacobiSn => "inverse_jacobi_sn",
            SpecialFnKind::InverseJacobiCn => "inverse_jacobi_cn",
            SpecialFnKind::InverseJacobiDn => "inverse_jacobi_dn",
            SpecialFnKind::InverseJacobiNs => "inverse_jacobi_ns",
            SpecialFnKind::InverseJacobiNc => "inverse_jacobi_nc",
            SpecialFnKind::InverseJacobiNd => "inverse_jacobi_nd",
            SpecialFnKind::InverseJacobiSc => "inverse_jacobi_sc",
            SpecialFnKind::InverseJacobiSd => "inverse_jacobi_sd",
            SpecialFnKind::InverseJacobiCs => "inverse_jacobi_cs",
            SpecialFnKind::InverseJacobiCd => "inverse_jacobi_cd",
            SpecialFnKind::InverseJacobiDs => "inverse_jacobi_ds",
            SpecialFnKind::InverseJacobiDc => "inverse_jacobi_dc",
            SpecialFnKind::EllipticEu => "elliptic_eu",
            SpecialFnKind::CarlsonRc => "carlson_rc",
            SpecialFnKind::CarlsonRf => "carlson_rf",
            SpecialFnKind::CarlsonRd => "carlson_rd",
            SpecialFnKind::CarlsonRj => "carlson_rj",
            SpecialFnKind::Hypergeometric => "hypergeometric",
        }
    }

    /// Parse from Maxima identifier string.
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "gamma" | "%gamma" => Some(SpecialFnKind::Gamma),
            "gamma_incomplete" | "%gamma_incomplete" => Some(SpecialFnKind::GammaIncomplete),
            "gamma_incomplete_lower" | "%gamma_incomplete_lower" => {
                Some(SpecialFnKind::GammaIncompleteLower)
            }
            "gamma_incomplete_regularized" | "%gamma_incomplete_regularized" => {
                Some(SpecialFnKind::GammaIncompleteRegularized)
            }
            "gamma_incomplete_generalized" | "%gamma_incomplete_generalized" => {
                Some(SpecialFnKind::GammaIncompleteGeneralized)
            }
            "log_gamma" | "%log_gamma" => Some(SpecialFnKind::LogGamma),
            "binomial" | "%binomial" => Some(SpecialFnKind::Binomial),
            "beta" | "%beta" => Some(SpecialFnKind::Beta),
            "beta_incomplete" | "%beta_incomplete" => Some(SpecialFnKind::BetaIncomplete),
            "beta_incomplete_regularized" | "%beta_incomplete_regularized" => {
                Some(SpecialFnKind::BetaIncompleteRegularized)
            }
            "beta_incomplete_generalized" | "%beta_incomplete_generalized" => {
                Some(SpecialFnKind::BetaIncompleteGeneralized)
            }
            "psi" | "%psi" => Some(SpecialFnKind::Psi),
            "erf" | "%erf" => Some(SpecialFnKind::Erf),
            "erfc" | "%erfc" => Some(SpecialFnKind::Erfc),
            "erfi" | "%erfi" => Some(SpecialFnKind::Erfi),
            "erf_generalized" | "%erf_generalized" => Some(SpecialFnKind::ErfGeneralized),
            "fresnel_s" | "%fresnel_s" => Some(SpecialFnKind::FresnelS),
            "fresnel_c" | "%fresnel_c" => Some(SpecialFnKind::FresnelC),
            "bessel_j" | "%bessel_j" => Some(SpecialFnKind::BesselJ),
            "bessel_y" | "%bessel_y" => Some(SpecialFnKind::BesselY),
            "bessel_i" | "%bessel_i" => Some(SpecialFnKind::BesselI),
            "bessel_k" | "%bessel_k" => Some(SpecialFnKind::BesselK),
            "hankel_1" | "%hankel_1" => Some(SpecialFnKind::Hankel1),
            "hankel_2" | "%hankel_2" => Some(SpecialFnKind::Hankel2),
            "struve_h" | "%struve_h" => Some(SpecialFnKind::StruveH),
            "struve_l" | "%struve_l" => Some(SpecialFnKind::StruveL),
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
            "unit_step" => Some(SpecialFnKind::UnitStep),
            "hstep" | "%hstep" => Some(SpecialFnKind::Hstep),
            "sinc" | "%sinc" => Some(SpecialFnKind::Sinc),
            "genfact" | "%genfact" => Some(SpecialFnKind::Genfact),
            "zeta" | "%zeta" => Some(SpecialFnKind::Zeta),
            "li" | "%li" => Some(SpecialFnKind::Polylog),
            "lambert_w" | "%lambert_w" => Some(SpecialFnKind::LambertW),
            "generalized_lambert_w" | "%generalized_lambert_w" => {
                Some(SpecialFnKind::GeneralizedLambertW)
            }
            "expintegral_e" | "%expintegral_e" => Some(SpecialFnKind::ExpIntegralE),
            "expintegral_e1" | "%expintegral_e1" => Some(SpecialFnKind::ExpIntegralE1),
            "expintegral_ei" | "%expintegral_ei" => Some(SpecialFnKind::ExpIntegralEi),
            "expintegral_li" | "%expintegral_li" => Some(SpecialFnKind::ExpIntegralLi),
            "expintegral_si" | "%expintegral_si" => Some(SpecialFnKind::ExpIntegralSi),
            "expintegral_ci" | "%expintegral_ci" => Some(SpecialFnKind::ExpIntegralCi),
            "expintegral_shi" | "%expintegral_shi" => Some(SpecialFnKind::ExpIntegralShi),
            "expintegral_chi" | "%expintegral_chi" => Some(SpecialFnKind::ExpIntegralChi),
            "elliptic_kc" | "%elliptic_kc" => Some(SpecialFnKind::EllipticKc),
            "elliptic_ec" | "%elliptic_ec" => Some(SpecialFnKind::EllipticEc),
            "elliptic_f" | "%elliptic_f" => Some(SpecialFnKind::EllipticF),
            "elliptic_e" | "%elliptic_e" => Some(SpecialFnKind::EllipticE),
            "elliptic_pi" | "%elliptic_pi" => Some(SpecialFnKind::EllipticPi),
            "jacobi_sn" | "%jacobi_sn" => Some(SpecialFnKind::JacobiSn),
            "jacobi_cn" | "%jacobi_cn" => Some(SpecialFnKind::JacobiCn),
            "jacobi_dn" | "%jacobi_dn" => Some(SpecialFnKind::JacobiDn),
            "jacobi_ns" | "%jacobi_ns" => Some(SpecialFnKind::JacobiNs),
            "jacobi_sc" | "%jacobi_sc" => Some(SpecialFnKind::JacobiSc),
            "jacobi_sd" | "%jacobi_sd" => Some(SpecialFnKind::JacobiSd),
            "jacobi_nc" | "%jacobi_nc" => Some(SpecialFnKind::JacobiNc),
            "jacobi_cs" | "%jacobi_cs" => Some(SpecialFnKind::JacobiCs),
            "jacobi_cd" | "%jacobi_cd" => Some(SpecialFnKind::JacobiCd),
            "jacobi_nd" | "%jacobi_nd" => Some(SpecialFnKind::JacobiNd),
            "jacobi_ds" | "%jacobi_ds" => Some(SpecialFnKind::JacobiDs),
            "jacobi_dc" | "%jacobi_dc" => Some(SpecialFnKind::JacobiDc),
            "jacobi_am" | "%jacobi_am" => Some(SpecialFnKind::JacobiAm),
            "inverse_jacobi_sn" | "%inverse_jacobi_sn" => Some(SpecialFnKind::InverseJacobiSn),
            "inverse_jacobi_cn" | "%inverse_jacobi_cn" => Some(SpecialFnKind::InverseJacobiCn),
            "inverse_jacobi_dn" | "%inverse_jacobi_dn" => Some(SpecialFnKind::InverseJacobiDn),
            "inverse_jacobi_ns" | "%inverse_jacobi_ns" => Some(SpecialFnKind::InverseJacobiNs),
            "inverse_jacobi_nc" | "%inverse_jacobi_nc" => Some(SpecialFnKind::InverseJacobiNc),
            "inverse_jacobi_nd" | "%inverse_jacobi_nd" => Some(SpecialFnKind::InverseJacobiNd),
            "inverse_jacobi_sc" | "%inverse_jacobi_sc" => Some(SpecialFnKind::InverseJacobiSc),
            "inverse_jacobi_sd" | "%inverse_jacobi_sd" => Some(SpecialFnKind::InverseJacobiSd),
            "inverse_jacobi_cs" | "%inverse_jacobi_cs" => Some(SpecialFnKind::InverseJacobiCs),
            "inverse_jacobi_cd" | "%inverse_jacobi_cd" => Some(SpecialFnKind::InverseJacobiCd),
            "inverse_jacobi_ds" | "%inverse_jacobi_ds" => Some(SpecialFnKind::InverseJacobiDs),
            "inverse_jacobi_dc" | "%inverse_jacobi_dc" => Some(SpecialFnKind::InverseJacobiDc),
            "elliptic_eu" | "%elliptic_eu" => Some(SpecialFnKind::EllipticEu),
            "carlson_rc" | "%carlson_rc" => Some(SpecialFnKind::CarlsonRc),
            "carlson_rf" | "%carlson_rf" => Some(SpecialFnKind::CarlsonRf),
            "carlson_rd" | "%carlson_rd" => Some(SpecialFnKind::CarlsonRd),
            "carlson_rj" | "%carlson_rj" => Some(SpecialFnKind::CarlsonRj),
            "hypergeometric" | "%hypergeometric" => Some(SpecialFnKind::Hypergeometric),
            _ => None,
        }
    }

    /// Expected argument arity.
    pub fn expected_arity(&self) -> usize {
        match self {
            SpecialFnKind::Gamma
            | SpecialFnKind::LogGamma
            | SpecialFnKind::Erf
            | SpecialFnKind::Erfc
            | SpecialFnKind::Erfi
            | SpecialFnKind::FresnelS
            | SpecialFnKind::FresnelC
            | SpecialFnKind::AiryAi
            | SpecialFnKind::AiryAiPrime
            | SpecialFnKind::AiryBi
            | SpecialFnKind::AiryBiPrime
            | SpecialFnKind::Delta
            | SpecialFnKind::UnitStep
            | SpecialFnKind::Hstep
            | SpecialFnKind::Sinc
            | SpecialFnKind::Zeta
            | SpecialFnKind::LambertW
            | SpecialFnKind::ExpIntegralE1
            | SpecialFnKind::ExpIntegralEi
            | SpecialFnKind::ExpIntegralLi
            | SpecialFnKind::ExpIntegralSi
            | SpecialFnKind::ExpIntegralCi
            | SpecialFnKind::ExpIntegralShi
            | SpecialFnKind::ExpIntegralChi
            | SpecialFnKind::EllipticKc
            | SpecialFnKind::EllipticEc
            | SpecialFnKind::Psi => 1,
            SpecialFnKind::Beta
            | SpecialFnKind::GammaIncomplete
            | SpecialFnKind::GammaIncompleteLower
            | SpecialFnKind::GammaIncompleteRegularized
            | SpecialFnKind::ErfGeneralized
            | SpecialFnKind::Binomial
            | SpecialFnKind::BesselJ
            | SpecialFnKind::BesselY
            | SpecialFnKind::BesselI
            | SpecialFnKind::BesselK
            | SpecialFnKind::Hankel1
            | SpecialFnKind::Hankel2
            | SpecialFnKind::StruveH
            | SpecialFnKind::StruveL
            | SpecialFnKind::LegendreP
            | SpecialFnKind::ChebyshevT
            | SpecialFnKind::ChebyshevU
            | SpecialFnKind::HermiteH
            | SpecialFnKind::LaguerreL
            | SpecialFnKind::Polylog
            | SpecialFnKind::GeneralizedLambertW
            | SpecialFnKind::ExpIntegralE
            | SpecialFnKind::EllipticF
            | SpecialFnKind::EllipticE
            | SpecialFnKind::JacobiSn
            | SpecialFnKind::JacobiCn
            | SpecialFnKind::JacobiDn
            | SpecialFnKind::JacobiNs
            | SpecialFnKind::JacobiSc
            | SpecialFnKind::JacobiSd
            | SpecialFnKind::JacobiNc
            | SpecialFnKind::JacobiCs
            | SpecialFnKind::JacobiCd
            | SpecialFnKind::JacobiNd
            | SpecialFnKind::JacobiDs
            | SpecialFnKind::JacobiDc
            | SpecialFnKind::JacobiAm
            | SpecialFnKind::InverseJacobiSn
            | SpecialFnKind::InverseJacobiCn
            | SpecialFnKind::InverseJacobiDn
            | SpecialFnKind::InverseJacobiNs
            | SpecialFnKind::InverseJacobiNc
            | SpecialFnKind::InverseJacobiNd
            | SpecialFnKind::InverseJacobiSc
            | SpecialFnKind::InverseJacobiSd
            | SpecialFnKind::InverseJacobiCs
            | SpecialFnKind::InverseJacobiCd
            | SpecialFnKind::InverseJacobiDs
            | SpecialFnKind::InverseJacobiDc
            | SpecialFnKind::EllipticEu
            | SpecialFnKind::CarlsonRc => 2,
            SpecialFnKind::Genfact
            | SpecialFnKind::GammaIncompleteGeneralized
            | SpecialFnKind::BetaIncomplete
            | SpecialFnKind::BetaIncompleteRegularized
            | SpecialFnKind::EllipticPi
            | SpecialFnKind::CarlsonRf
            | SpecialFnKind::CarlsonRd
            | SpecialFnKind::Hypergeometric => 3,
            SpecialFnKind::BetaIncompleteGeneralized | SpecialFnKind::CarlsonRj => 4,
        }
    }

    /// Evaluate known exact values.
    pub fn eval_exact(&self, args: &[Expr]) -> Option<Expr> {
        match self {
            SpecialFnKind::Gamma if !args.is_empty() => gamma::gamma_eval(&args[0]),
            SpecialFnKind::LogGamma if !args.is_empty() => gamma::log_gamma_eval(&args[0]),
            SpecialFnKind::GammaIncomplete if args.len() >= 2 => {
                gamma::gamma_incomplete_eval(&args[0], &args[1])
            }
            SpecialFnKind::GammaIncompleteLower if args.len() >= 2 => {
                gamma::gamma_incomplete_lower_eval(&args[0], &args[1])
            }
            SpecialFnKind::GammaIncompleteRegularized if args.len() >= 2 => {
                gamma::gamma_incomplete_reg_eval(&args[0], &args[1])
            }
            SpecialFnKind::Binomial if args.len() >= 2 => gamma::binomial_eval(&args[0], &args[1]),
            SpecialFnKind::Beta if args.len() >= 2 => gamma::beta_eval(&args[0], &args[1]),
            SpecialFnKind::BetaIncomplete if args.len() >= 3 => {
                gamma::beta_incomplete_eval(&args[0], &args[1], &args[2])
            }
            SpecialFnKind::BetaIncompleteRegularized if args.len() >= 3 => {
                gamma::beta_incomplete_reg_eval(&args[0], &args[1], &args[2])
            }
            SpecialFnKind::BetaIncompleteGeneralized if args.len() >= 4 => {
                gamma::beta_incomplete_gen_eval(&args[0], &args[1], &args[2], &args[3])
            }
            SpecialFnKind::Erf if !args.is_empty() => gamma::erf_eval(&args[0]),
            SpecialFnKind::Erfc if !args.is_empty() => gamma::erfc_eval(&args[0]),
            SpecialFnKind::Erfi if !args.is_empty() => {
                if args[0].is_zero() {
                    Some(Expr::int(0))
                } else if let Expr::Neg(inner) = &args[0] {
                    Some(Expr::neg(Expr::special_fn(
                        SpecialFnKind::Erfi,
                        vec![(**inner).clone()],
                    )))
                } else {
                    None
                }
            }
            SpecialFnKind::ErfGeneralized if args.len() >= 2 => {
                if args[0] == args[1] {
                    Some(Expr::int(0))
                } else if args[0].is_zero() {
                    Some(Expr::erf(args[1].clone()))
                } else if args[1].is_zero() {
                    Some(Expr::neg(Expr::erf(args[0].clone())))
                } else {
                    None
                }
            }
            SpecialFnKind::GammaIncompleteGeneralized if args.len() >= 3 => {
                if args[1] == args[2] {
                    Some(Expr::int(0))
                } else if args[1].is_zero() {
                    Some(Expr::special_fn(
                        SpecialFnKind::GammaIncompleteLower,
                        vec![args[0].clone(), args[2].clone()],
                    ))
                } else {
                    None
                }
            }
            SpecialFnKind::FresnelS if !args.is_empty() => {
                if args[0].is_zero() {
                    Some(Expr::int(0))
                } else if let Expr::Neg(inner) = &args[0] {
                    Some(Expr::neg(Expr::special_fn(
                        SpecialFnKind::FresnelS,
                        vec![(**inner).clone()],
                    )))
                } else {
                    None
                }
            }
            SpecialFnKind::FresnelC if !args.is_empty() => {
                if args[0].is_zero() {
                    Some(Expr::int(0))
                } else if let Expr::Neg(inner) = &args[0] {
                    Some(Expr::neg(Expr::special_fn(
                        SpecialFnKind::FresnelC,
                        vec![(**inner).clone()],
                    )))
                } else {
                    None
                }
            }
            SpecialFnKind::BesselJ if args.len() >= 2 => bessel::bessel_j_eval(&args[0], &args[1]),
            SpecialFnKind::BesselI if args.len() >= 2 => bessel::bessel_i_eval(&args[0], &args[1]),
            SpecialFnKind::Genfact if args.len() >= 3 => {
                gamma::genfact_eval(&args[0], &args[1], &args[2])
            }
            SpecialFnKind::Zeta if !args.is_empty() => zeta::zeta_eval(&args[0]),
            SpecialFnKind::LambertW if !args.is_empty() => lambert::lambert_w_eval(&args[0]),
            SpecialFnKind::Hstep if !args.is_empty() => hstep_eval(&args[0]),
            SpecialFnKind::Sinc if !args.is_empty() => sinc_eval(&args[0]),
            SpecialFnKind::ExpIntegralE if args.len() >= 2 => {
                expintegral::expintegral_e_eval(&args[0], &args[1])
            }
            SpecialFnKind::ExpIntegralSi if !args.is_empty() => {
                expintegral::expintegral_si_eval(&args[0])
            }
            SpecialFnKind::ExpIntegralShi if !args.is_empty() => {
                expintegral::expintegral_shi_eval(&args[0])
            }
            SpecialFnKind::ExpIntegralLi if !args.is_empty() => {
                expintegral::expintegral_li_eval(&args[0])
            }
            SpecialFnKind::EllipticKc if !args.is_empty() => ellipt::elliptic_kc_eval(&args[0]),
            SpecialFnKind::EllipticEc if !args.is_empty() => ellipt::elliptic_ec_eval(&args[0]),
            SpecialFnKind::EllipticF if args.len() >= 2 => {
                ellipt::elliptic_f_eval(&args[0], &args[1])
            }
            SpecialFnKind::EllipticE if args.len() >= 2 => {
                ellipt::elliptic_e_eval(&args[0], &args[1])
            }
            SpecialFnKind::EllipticEu if args.len() >= 2 => {
                ellipt::elliptic_eu_eval(&args[0], &args[1])
            }
            SpecialFnKind::CarlsonRc if args.len() >= 2 => {
                ellipt::carlson_rc_eval(&args[0], &args[1])
            }
            SpecialFnKind::CarlsonRf if args.len() >= 3 => {
                ellipt::carlson_rf_eval(&args[0], &args[1], &args[2])
            }
            SpecialFnKind::CarlsonRd if args.len() >= 3 => {
                ellipt::carlson_rd_eval(&args[0], &args[1], &args[2])
            }
            SpecialFnKind::CarlsonRj if args.len() >= 4 => {
                ellipt::carlson_rj_eval(&args[0], &args[1], &args[2], &args[3])
            }
            k @ (SpecialFnKind::InverseJacobiSn
            | SpecialFnKind::InverseJacobiCn
            | SpecialFnKind::InverseJacobiDn
            | SpecialFnKind::InverseJacobiNs
            | SpecialFnKind::InverseJacobiNc
            | SpecialFnKind::InverseJacobiNd
            | SpecialFnKind::InverseJacobiSc
            | SpecialFnKind::InverseJacobiSd
            | SpecialFnKind::InverseJacobiCs
            | SpecialFnKind::InverseJacobiCd
            | SpecialFnKind::InverseJacobiDs
            | SpecialFnKind::InverseJacobiDc)
                if args.len() >= 2 =>
            {
                ellipt::inverse_jacobi_eval(*k, &args[0], &args[1])
            }
            k @ (SpecialFnKind::JacobiSn
            | SpecialFnKind::JacobiCn
            | SpecialFnKind::JacobiDn
            | SpecialFnKind::JacobiNs
            | SpecialFnKind::JacobiSc
            | SpecialFnKind::JacobiSd
            | SpecialFnKind::JacobiNc
            | SpecialFnKind::JacobiCs
            | SpecialFnKind::JacobiCd
            | SpecialFnKind::JacobiNd
            | SpecialFnKind::JacobiDs
            | SpecialFnKind::JacobiDc
            | SpecialFnKind::JacobiAm)
                if args.len() >= 2 =>
            {
                ellipt::jacobi_eval(*k, &args[0], &args[1])
            }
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
            SpecialFnKind::Binomial if args.len() >= 2 => {
                let n = args[0].eval(env)?;
                let k = args[1].eval(env)?;
                return gamma::binomial_f64(n, k);
            }
            SpecialFnKind::Genfact if args.len() >= 3 => {
                let x = args[0].eval(env)?;
                let y = args[1].eval(env)?;
                let z = args[2].eval(env)?;
                return gamma::genfact_f64(x, y, z);
            }
            SpecialFnKind::Delta => return None,
            _ => {}
        }
        let cenv: std::collections::HashMap<String, C64> = env
            .iter()
            .map(|(k, &v)| (k.clone(), C64::real(v)))
            .collect();
        let cargs: Option<Vec<C64>> = args
            .iter()
            .map(|a| crate::complex::numeric::eval_complex_f64(a, &cenv))
            .collect();
        let c = crate::complex::numeric::eval_special_fn_c64(self.as_str(), &cargs?)?;
        if c.im.abs() < 1e-12 && c.re.is_finite() {
            Some(c.re)
        } else {
            None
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
            SpecialFnKind::GammaIncompleteLower => {
                format!(r"\gamma\left({}, {}\right)", fmt_arg(0), fmt_arg(1))
            }
            SpecialFnKind::LogGamma => format!(r"\ln\Gamma\left({}\right)", fmt_arg(0)),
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
            SpecialFnKind::Erfi => format!(r"\mathrm{{erfi}}\left({}\right)", fmt_arg(0)),
            SpecialFnKind::FresnelS => format!(r"\mathrm{{S}}\left({}\right)", fmt_arg(0)),
            SpecialFnKind::FresnelC => format!(r"\mathrm{{C}}\left({}\right)", fmt_arg(0)),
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
            SpecialFnKind::UnitStep | SpecialFnKind::Hstep => {
                format!(r"\theta\left({}\right)", fmt_arg(0))
            }
            SpecialFnKind::Sinc => format!(r"\operatorname{{sinc}}\left({}\right)", fmt_arg(0)),
            SpecialFnKind::Zeta => format!(r"\zeta\left({}\right)", fmt_arg(0)),
            SpecialFnKind::LambertW => format!(r"W\left({}\right)", fmt_arg(0)),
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
            _ => {
                let inner: Vec<String> = args.iter().map(crate::latex::to_latex).collect();
                format!(
                    r"\operatorname{{{}}}\left({}\right)",
                    self.as_str(),
                    inner.join(", ")
                )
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

/// Exact symbolic & numeric evaluation of `hstep(x)` (Maxima `src/hstep.lisp`).
pub fn hstep_eval(x: &Expr) -> Option<Expr> {
    if x.is_zero() {
        return Some(Expr::constant(crate::rational::BigRational::new(
            1.into(),
            2.into(),
        )));
    }
    if let Expr::Const(r) = x {
        use num_traits::Signed;
        return Some(if r.is_positive() {
            Expr::int(1)
        } else if r.is_negative() {
            Expr::int(0)
        } else {
            Expr::constant(crate::rational::BigRational::new(1.into(), 2.into()))
        });
    }
    #[cfg(feature = "bfloat")]
    if let Expr::Bfloat(bf) = x {
        return Some(if bf.is_zero() {
            Expr::constant(crate::rational::BigRational::new(1.into(), 2.into()))
        } else if bf.is_pos() {
            Expr::int(1)
        } else {
            Expr::int(0)
        });
    }
    if let Expr::Exp(_) = x {
        return Some(Expr::int(1));
    }
    if let Expr::Pow(b, _) = x
        && *b.as_ref() == Expr::e()
    {
        return Some(Expr::int(1));
    }
    if let Expr::Add(a, b) = x {
        let is_pos_const = |e: &Expr| matches!(e, Expr::Const(r) if r > &crate::rational::BigRational::from_integer(0.into()));
        let is_even_pow = |e: &Expr| matches!(e, Expr::Pow(_, exp) if matches!(exp.as_ref(), Expr::Const(r) if r == &crate::rational::BigRational::from_integer(2.into())));
        if (is_even_pow(a) && is_pos_const(b)) || (is_even_pow(b) && is_pos_const(a)) {
            return Some(Expr::int(1));
        }
    }
    if let Expr::Neg(inner) = x {
        return Some(Expr::sub(
            Expr::int(1),
            Expr::special_fn(SpecialFnKind::Hstep, vec![(**inner).clone()]),
        ));
    }
    if let Expr::Mul(a, b) = x {
        for (c_side, u_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
            if let Expr::Const(r) = c_side {
                use num_traits::Signed;
                if r.is_positive() {
                    return Some(hstep_eval(u_side).unwrap_or_else(|| {
                        Expr::special_fn(SpecialFnKind::Hstep, vec![u_side.clone()])
                    }));
                } else if r.is_negative() {
                    let inner = hstep_eval(u_side).unwrap_or_else(|| {
                        Expr::special_fn(SpecialFnKind::Hstep, vec![u_side.clone()])
                    });
                    return Some(Expr::sub(Expr::int(1), inner));
                }
            }
            if matches!(c_side, Expr::Add(x, y) if (matches!(x.as_ref(), Expr::Const(r) if r > &crate::rational::BigRational::from_integer(0.into())) && matches!(y.as_ref(), Expr::Pow(_, e) if e.as_ref() == &Expr::int(2))) || (matches!(y.as_ref(), Expr::Const(r) if r > &crate::rational::BigRational::from_integer(0.into())) && matches!(x.as_ref(), Expr::Pow(_, e) if e.as_ref() == &Expr::int(2))))
            {
                return Some(hstep_eval(u_side).unwrap_or_else(|| {
                    Expr::special_fn(SpecialFnKind::Hstep, vec![u_side.clone()])
                }));
            }
        }
    }
    None
}

/// Exact symbolic evaluation of `sinc(x)` (Maxima `src/sinc.lisp`).
pub fn sinc_eval(x: &Expr) -> Option<Expr> {
    if x.is_zero() {
        return Some(Expr::int(1));
    }
    if *x == Expr::pi() {
        return Some(Expr::int(0));
    }
    if let Expr::Mul(a, b) = x
        && ((*a.as_ref() == Expr::pi()
            && matches!(b.as_ref(), Expr::Const(r) if crate::rational::Rat::is_integer(r)))
            || (*b.as_ref() == Expr::pi()
                && matches!(a.as_ref(), Expr::Const(r) if crate::rational::Rat::is_integer(r))))
    {
        return Some(Expr::int(0));
    }
    if let Expr::Neg(inner) = x {
        return Some(Expr::special_fn(
            SpecialFnKind::Sinc,
            vec![(**inner).clone()],
        ));
    }
    None
}

/// Complex `f64` evaluation of $\operatorname{sinc}(z) = \sin(z)/z$ (with $\operatorname{sinc}(0) = 1$).
pub fn sinc_c64(z: C64) -> C64 {
    if z.abs() < 1e-8 {
        let z2 = z * z;
        return C64::ONE - z2 * C64::real(1.0 / 6.0) + z2 * z2 * C64::real(1.0 / 120.0);
    }
    z.sin().div_opt(z).unwrap_or(C64::ONE)
}

/// Differentiate `sinc(u)` -> `(cos(u) - sinc(u)) / u * du/dx`.
pub fn diff_sinc(args: &[Expr], var: &str) -> Expr {
    if args.is_empty() {
        return Expr::int(0);
    }
    let u = &args[0];
    let du = crate::diff::differentiate(u, var);
    if du.is_zero() {
        return Expr::int(0);
    }
    let sinc_u = Expr::special_fn(SpecialFnKind::Sinc, vec![u.clone()]);
    let core = Expr::div(Expr::sub(Expr::cos(u.clone()), sinc_u), u.clone());
    if du.is_one() {
        core
    } else {
        Expr::mul(core, du)
    }
}

/// Table-driven differentiation for special functions.
pub fn diff_special_fn(kind: SpecialFnKind, args: &[Expr], var: &str) -> Expr {
    match kind {
        SpecialFnKind::Gamma => gamma::diff_gamma(args, var),
        SpecialFnKind::LogGamma => gamma::diff_log_gamma(args, var),
        SpecialFnKind::GammaIncomplete => gamma::diff_gamma_incomplete(args, var),
        SpecialFnKind::GammaIncompleteLower => gamma::diff_gamma_incomplete_lower(args, var),
        SpecialFnKind::GammaIncompleteRegularized => gamma::diff_gamma_incomplete_reg(args, var),
        SpecialFnKind::GammaIncompleteGeneralized => gamma::diff_gamma_incomplete_gen(args, var),
        SpecialFnKind::Binomial => gamma::diff_binomial(args, var),
        SpecialFnKind::Beta => gamma::diff_beta(args, var),
        SpecialFnKind::BetaIncomplete => gamma::diff_beta_incomplete(args, var),
        SpecialFnKind::Psi => gamma::diff_psi(args, var),
        SpecialFnKind::Erf => gamma::diff_erf(args, var),
        SpecialFnKind::Erfc => gamma::diff_erfc(args, var),
        SpecialFnKind::Erfi => gamma::diff_erfi(args, var),
        SpecialFnKind::ErfGeneralized => gamma::diff_erf_generalized(args, var),
        SpecialFnKind::FresnelS => gamma::diff_fresnel_s(args, var),
        SpecialFnKind::FresnelC => gamma::diff_fresnel_c(args, var),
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
        SpecialFnKind::UnitStep | SpecialFnKind::Hstep => Expr::mul(
            Expr::special_fn(SpecialFnKind::Delta, vec![args[0].clone()]),
            crate::diff::differentiate(&args[0], var),
        ),
        SpecialFnKind::Sinc => diff_sinc(args, var),
        SpecialFnKind::Zeta => zeta::diff_zeta(args, var),
        SpecialFnKind::LambertW => lambert::diff_lambert_w(args, var),
        SpecialFnKind::GeneralizedLambertW => lambert::diff_generalized_lambert_w(args, var),
        SpecialFnKind::ExpIntegralE => expintegral::diff_expintegral_e(args, var),
        SpecialFnKind::ExpIntegralE1 => expintegral::diff_expintegral_e1(args, var),
        SpecialFnKind::ExpIntegralEi => expintegral::diff_expintegral_ei(args, var),
        SpecialFnKind::ExpIntegralLi => expintegral::diff_expintegral_li(args, var),
        SpecialFnKind::ExpIntegralSi => expintegral::diff_expintegral_si(args, var),
        SpecialFnKind::ExpIntegralCi => expintegral::diff_expintegral_ci(args, var),
        SpecialFnKind::ExpIntegralShi => expintegral::diff_expintegral_shi(args, var),
        SpecialFnKind::ExpIntegralChi => expintegral::diff_expintegral_chi(args, var),
        SpecialFnKind::EllipticKc => ellipt::diff_elliptic_kc(args, var),
        SpecialFnKind::EllipticEc => ellipt::diff_elliptic_ec(args, var),
        SpecialFnKind::EllipticF => ellipt::diff_elliptic_f(args, var),
        SpecialFnKind::EllipticE => ellipt::diff_elliptic_e(args, var),
        SpecialFnKind::EllipticPi => ellipt::diff_elliptic_pi(args, var),
        SpecialFnKind::JacobiSn => ellipt::diff_jacobi_sn(args, var),
        SpecialFnKind::JacobiCn => ellipt::diff_jacobi_cn(args, var),
        SpecialFnKind::JacobiDn => ellipt::diff_jacobi_dn(args, var),
        k @ (SpecialFnKind::JacobiNs
        | SpecialFnKind::JacobiNc
        | SpecialFnKind::JacobiNd
        | SpecialFnKind::JacobiSc
        | SpecialFnKind::JacobiSd
        | SpecialFnKind::JacobiCs
        | SpecialFnKind::JacobiCd
        | SpecialFnKind::JacobiDs
        | SpecialFnKind::JacobiDc) => ellipt::diff_jacobi_ratio(k, args, var),
        SpecialFnKind::InverseJacobiSn => ellipt::diff_inverse_jacobi_sn(args, var),
        SpecialFnKind::InverseJacobiCn => ellipt::diff_inverse_jacobi_cn(args, var),
        SpecialFnKind::InverseJacobiDn => ellipt::diff_inverse_jacobi_dn(args, var),
        _ => Expr::derivative(Expr::special_fn(kind, args.to_vec()), Expr::var(var)),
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
