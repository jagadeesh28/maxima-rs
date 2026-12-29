//! Pure-Rust real/complex `f64` and `bfloat` numerical evaluation for expressions
//! and special functions (Phase F08).
//!
//! Zero external crate dependencies: implements compact `C64` (`f64 + i*f64`)
//! and optional `CBig` (`bfloat + i*bfloat`) arithmetic, elementary functions,
//! and recursive expression evaluators that handle `Expr::I`, `Expr::Bfloat`,
//! and `Expr::SpecialFn` / `Expr::Call`.

use std::collections::HashMap;
use std::ops::{Add, Div, Mul, Neg, Sub};

use crate::expr::Expr;
use crate::rational::Rat;

/// Compact pure-Rust IEEE-754 complex number (`re + im * %i`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct C64 {
    pub re: f64,
    pub im: f64,
}

impl C64 {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };
    pub const I: Self = Self { re: 0.0, im: 1.0 };

    #[inline]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    pub const fn real(re: f64) -> Self {
        Self { re, im: 0.0 }
    }

    #[inline]
    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    #[inline]
    pub fn is_zero(self) -> bool {
        self.re == 0.0 && self.im == 0.0
    }

    #[inline]
    pub fn is_real(self, tol: f64) -> bool {
        self.im.abs() <= tol
    }

    #[inline]
    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    #[inline]
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    #[inline]
    pub fn norm_sqr(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    #[inline]
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    #[inline]
    pub fn exp(self) -> Self {
        let er = self.re.exp();
        let (s, c) = self.im.sin_cos();
        Self {
            re: er * c,
            im: er * s,
        }
    }

    #[inline]
    pub fn ln(self) -> Option<Self> {
        let r = self.abs();
        if r == 0.0 || !r.is_finite() {
            return None;
        }
        Some(Self {
            re: r.ln(),
            im: self.arg(),
        })
    }

    #[inline]
    pub fn sqrt(self) -> Self {
        if self.im == 0.0 {
            if self.re >= 0.0 {
                return Self::real(self.re.sqrt());
            }
            return Self::new(0.0, (-self.re).sqrt());
        }
        let r = self.abs();
        let re = ((r + self.re) * 0.5).max(0.0).sqrt();
        let im_mag = ((r - self.re) * 0.5).max(0.0).sqrt();
        let im = if self.im < 0.0 { -im_mag } else { im_mag };
        Self { re, im }
    }

    #[inline]
    pub fn pow(self, exp: Self) -> Option<Self> {
        if self.is_zero() {
            if exp.re > 0.0 {
                return Some(Self::ZERO);
            }
            if exp.re == 0.0 && exp.im == 0.0 {
                return Some(Self::ONE);
            }
            return None;
        }
        if exp.im == 0.0 && exp.re.fract() == 0.0 && exp.re.abs() <= 64.0 {
            let n = exp.re as i32;
            let mut base = if n < 0 { self.inv()? } else { self };
            let mut k = n.unsigned_abs();
            let mut acc = Self::ONE;
            while k > 0 {
                if k & 1 == 1 {
                    acc = acc * base;
                }
                k >>= 1;
                if k > 0 {
                    base = base * base;
                }
            }
            return if acc.is_finite() { Some(acc) } else { None };
        }
        let l = self.ln()?;
        let res = (l * exp).exp();
        if res.is_finite() { Some(res) } else { None }
    }

    #[inline]
    pub fn inv(self) -> Option<Self> {
        let a = self.re.abs();
        let b = self.im.abs();
        if a == 0.0 && b == 0.0 {
            return None;
        }
        if a >= b {
            let r = self.im / self.re;
            let denom = self.re + self.im * r;
            Some(Self::new(1.0 / denom, -r / denom))
        } else {
            let r = self.re / self.im;
            let denom = self.im + self.re * r;
            Some(Self::new(r / denom, -1.0 / denom))
        }
    }

    #[inline]
    pub fn sin(self) -> Self {
        let (s, c) = self.re.sin_cos();
        Self {
            re: s * self.im.cosh(),
            im: c * self.im.sinh(),
        }
    }

    #[inline]
    pub fn cos(self) -> Self {
        let (s, c) = self.re.sin_cos();
        Self {
            re: c * self.im.cosh(),
            im: -s * self.im.sinh(),
        }
    }

    #[inline]
    pub fn tan(self) -> Option<Self> {
        self.sin().div_opt(self.cos())
    }

    #[inline]
    pub fn sinh(self) -> Self {
        let (s, c) = self.im.sin_cos();
        Self {
            re: self.re.sinh() * c,
            im: self.re.cosh() * s,
        }
    }

    #[inline]
    pub fn cosh(self) -> Self {
        let (s, c) = self.im.sin_cos();
        Self {
            re: self.re.cosh() * c,
            im: self.re.sinh() * s,
        }
    }

    #[inline]
    pub fn tanh(self) -> Option<Self> {
        self.sinh().div_opt(self.cosh())
    }

    #[inline]
    pub fn asin(self) -> Option<Self> {
        // -i * ln(i*z + sqrt(1 - z^2))
        let iz = Self::I * self;
        let root = (Self::ONE - self * self).sqrt();
        let l = (iz + root).ln()?;
        Some(-Self::I * l)
    }

    #[inline]
    pub fn acos(self) -> Option<Self> {
        let a = self.asin()?;
        Some(Self::real(std::f64::consts::FRAC_PI_2) - a)
    }

    #[inline]
    pub fn atan(self) -> Option<Self> {
        // (i/2) * ln((i + z) / (i - z))
        let num = Self::I + self;
        let den = Self::I - self;
        let q = num.div_opt(den)?;
        let l = q.ln()?;
        Some(Self::new(0.0, 0.5) * l)
    }

    #[inline]
    pub fn asinh(self) -> Option<Self> {
        let root = (self * self + Self::ONE).sqrt();
        (self + root).ln()
    }

    #[inline]
    pub fn acosh(self) -> Option<Self> {
        let r1 = (self + Self::ONE).sqrt();
        let r2 = (self - Self::ONE).sqrt();
        (self + r1 * r2).ln()
    }

    #[inline]
    pub fn atanh(self) -> Option<Self> {
        let q = (Self::ONE + self).div_opt(Self::ONE - self)?;
        Some(q.ln()? * Self::real(0.5))
    }

    #[inline]
    pub fn div_opt(self, rhs: Self) -> Option<Self> {
        let a = rhs.re.abs();
        let b = rhs.im.abs();
        if a == 0.0 && b == 0.0 {
            return None;
        }
        let res = if a >= b {
            let r = rhs.im / rhs.re;
            let denom = rhs.re + rhs.im * r;
            Self::new(
                (self.re + self.im * r) / denom,
                (self.im - self.re * r) / denom,
            )
        } else {
            let r = rhs.re / rhs.im;
            let denom = rhs.im + rhs.re * r;
            Self::new(
                (self.re * r + self.im) / denom,
                (self.im * r - self.re) / denom,
            )
        };
        if res.is_finite() { Some(res) } else { None }
    }

    /// Convert back to an `Expr` using exact rational approximations for finite components.
    pub fn to_expr(self) -> Option<Expr> {
        if !self.is_finite() {
            return None;
        }
        let re_expr = f64_to_const_expr(self.re)?;
        if self.im.abs() <= 1e-300 {
            return Some(re_expr);
        }
        let im_expr = f64_to_const_expr(self.im)?;
        let imag_part = Expr::mul(im_expr, Expr::i());
        if self.re.abs() <= 1e-300 {
            Some(imag_part)
        } else {
            Some(Expr::add(re_expr, imag_part))
        }
    }
}

impl Add for C64 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.re + rhs.re, self.im + rhs.im)
    }
}

impl Sub for C64 {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.re - rhs.re, self.im - rhs.im)
    }
}

impl Mul for C64 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self::new(
            self.re * rhs.re - self.im * rhs.im,
            self.re * rhs.im + self.im * rhs.re,
        )
    }
}

impl Div for C64 {
    type Output = Self;
    #[inline]
    fn div(self, rhs: Self) -> Self {
        self.div_opt(rhs).unwrap_or(Self::new(f64::NAN, f64::NAN))
    }
}

impl Neg for C64 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.re, -self.im)
    }
}

fn f64_to_const_expr(x: f64) -> Option<Expr> {
    if !x.is_finite() {
        return None;
    }
    if x == 0.0 {
        return Some(Expr::int(0));
    }
    #[cfg(feature = "parser")]
    let s = format!("{x}");
    #[cfg(feature = "parser")]
    let r = crate::parser::parse_exact_rational(&s)
        .or_else(|| num_rational::BigRational::from_float(x))?;
    #[cfg(not(feature = "parser"))]
    let r = num_rational::BigRational::from_float(x)?;
    Some(Expr::Const(r))
}

/// Evaluate an `Expr` to a complex `f64` (`C64`), including constants (`%pi`, `%e`, `%i`,
/// `%gamma`, `%phi`), `Expr::Bfloat`, and special functions.
pub fn eval_complex_f64(expr: &Expr, env: &HashMap<String, C64>) -> Option<C64> {
    match expr {
        Expr::Const(r) => Some(C64::real(Rat::to_f64(r))),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(b) => Some(C64::real(b.to_f64())),
        Expr::Pi => Some(C64::real(std::f64::consts::PI)),
        Expr::E => Some(C64::real(std::f64::consts::E)),
        Expr::I => Some(C64::I),
        Expr::Var(name) => match name.as_str() {
            "%pi" => Some(C64::real(std::f64::consts::PI)),
            "%e" => Some(C64::real(std::f64::consts::E)),
            "%i" => Some(C64::I),
            "%gamma" => Some(C64::real(0.577_215_664_901_532_9)),
            "%phi" => Some(C64::real(1.618_033_988_749_895)),
            "%catalan" => Some(C64::real(0.915_965_594_177_219)),
            _ => env.get(name).copied(),
        },
        Expr::Add(a, b) => Some(eval_complex_f64(a, env)? + eval_complex_f64(b, env)?),
        Expr::Sub(a, b) => Some(eval_complex_f64(a, env)? - eval_complex_f64(b, env)?),
        Expr::Mul(a, b) => Some(eval_complex_f64(a, env)? * eval_complex_f64(b, env)?),
        Expr::Div(a, b) => eval_complex_f64(a, env)?.div_opt(eval_complex_f64(b, env)?),
        Expr::Pow(a, b) => eval_complex_f64(a, env)?.pow(eval_complex_f64(b, env)?),
        Expr::Neg(a) => Some(-eval_complex_f64(a, env)?),
        Expr::Sin(a) => Some(eval_complex_f64(a, env)?.sin()),
        Expr::Cos(a) => Some(eval_complex_f64(a, env)?.cos()),
        Expr::Tan(a) => eval_complex_f64(a, env)?.tan(),
        Expr::Exp(a) => Some(eval_complex_f64(a, env)?.exp()),
        Expr::Ln(a) => eval_complex_f64(a, env)?.ln(),
        Expr::Sqrt(a) => Some(eval_complex_f64(a, env)?.sqrt()),
        Expr::Sinh(a) => Some(eval_complex_f64(a, env)?.sinh()),
        Expr::Cosh(a) => Some(eval_complex_f64(a, env)?.cosh()),
        Expr::Tanh(a) => eval_complex_f64(a, env)?.tanh(),
        Expr::Asin(a) => eval_complex_f64(a, env)?.asin(),
        Expr::Acos(a) => eval_complex_f64(a, env)?.acos(),
        Expr::Atan(a) => eval_complex_f64(a, env)?.atan(),
        Expr::Abs(a) => Some(C64::real(eval_complex_f64(a, env)?.abs())),
        Expr::Atan2(y, x) => {
            let yv = eval_complex_f64(y, env)?;
            let xv = eval_complex_f64(x, env)?;
            if yv.im == 0.0 && xv.im == 0.0 {
                Some(C64::real(yv.re.atan2(xv.re)))
            } else {
                yv.div_opt(xv)?.atan()
            }
        }
        Expr::Factorial(a) => {
            let z = eval_complex_f64(a, env)?;
            eval_special_fn_c64("gamma", &[z + C64::ONE])
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            let cargs: Option<Vec<C64>> = args.iter().map(|a| eval_complex_f64(a, env)).collect();
            eval_special_fn_c64(kind.as_str(), &cargs?)
        }
        Expr::Call(name, args) => {
            let cargs: Option<Vec<C64>> = args.iter().map(|a| eval_complex_f64(a, env)).collect();
            let cargs = cargs?;
            match name.as_str() {
                "asinh" if cargs.len() == 1 => cargs[0].asinh(),
                "acosh" if cargs.len() == 1 => cargs[0].acosh(),
                "atanh" if cargs.len() == 1 => cargs[0].atanh(),
                "sec" if cargs.len() == 1 => cargs[0].cos().inv(),
                "csc" if cargs.len() == 1 => cargs[0].sin().inv(),
                "cot" if cargs.len() == 1 => cargs[0].cos().div_opt(cargs[0].sin()),
                "sech" if cargs.len() == 1 => cargs[0].cosh().inv(),
                "csch" if cargs.len() == 1 => cargs[0].sinh().inv(),
                "coth" if cargs.len() == 1 => cargs[0].cosh().div_opt(cargs[0].sinh()),
                "cabs" if cargs.len() == 1 => Some(C64::real(cargs[0].abs())),
                "carg" if cargs.len() == 1 => Some(C64::real(cargs[0].arg())),
                "realpart" if cargs.len() == 1 => Some(C64::real(cargs[0].re)),
                "imagpart" if cargs.len() == 1 => Some(C64::real(cargs[0].im)),
                "conjugate" if cargs.len() == 1 => Some(cargs[0].conj()),
                "log" if cargs.len() == 1 => cargs[0].ln(),
                "factorial" if cargs.len() == 1 => {
                    eval_special_fn_c64("gamma", &[cargs[0] + C64::ONE])
                }
                _ => eval_special_fn_c64(name, &cargs),
            }
        }
        _ => None,
    }
}

/// Dispatch complex `f64` evaluation for special functions by canonical Maxima name.
pub fn eval_special_fn_c64(name: &str, args: &[C64]) -> Option<C64> {
    #[cfg(feature = "specfn")]
    match (name, args) {
        ("sinc", [z]) => Some(crate::specfn::sinc_c64(*z)),
        ("hstep", [z]) if z.im == 0.0 => Some(C64::real(if z.re > 0.0 {
            1.0
        } else if z.re < 0.0 {
            0.0
        } else {
            0.5
        })),
        ("unit_step", [z]) if z.im == 0.0 => Some(C64::real(if z.re > 0.0 { 1.0 } else { 0.0 })),
        ("gamma", [z]) => crate::specfn::gamma::gamma_c64(*z),
        ("log_gamma", [z]) => crate::specfn::gamma::log_gamma_c64(*z),
        ("gamma_incomplete", [a, z]) => crate::specfn::gamma::gamma_incomplete_c64(*a, *z),
        ("gamma_incomplete_lower", [a, z]) => {
            crate::specfn::gamma::gamma_incomplete_lower_c64(*a, *z)
        }
        ("gamma_incomplete_regularized", [a, z]) => {
            crate::specfn::gamma::gamma_incomplete_reg_c64(*a, *z)
        }
        ("gamma_incomplete_generalized", [a, z1, z2]) => {
            let g1 = crate::specfn::gamma::gamma_incomplete_c64(*a, *z1)?;
            let g2 = crate::specfn::gamma::gamma_incomplete_c64(*a, *z2)?;
            Some(g1 - g2)
        }
        ("beta", [a, b]) => {
            let ga = crate::specfn::gamma::gamma_c64(*a)?;
            let gb = crate::specfn::gamma::gamma_c64(*b)?;
            let gab = crate::specfn::gamma::gamma_c64(*a + *b)?;
            (ga * gb).div_opt(gab)
        }
        ("beta_incomplete", [a, b, z]) => crate::specfn::gamma::beta_incomplete_c64(*a, *b, *z),
        ("beta_incomplete_regularized", [a, b, z]) => {
            crate::specfn::gamma::beta_incomplete_reg_c64(*a, *b, *z)
        }
        ("beta_incomplete_generalized", [a, b, z1, z2]) => {
            crate::specfn::gamma::beta_incomplete_gen_c64(*a, *b, *z1, *z2)
        }
        ("double_factorial", [z]) => crate::specfn::gamma::double_factorial_c64(*z),
        ("erf", [z]) => crate::specfn::gamma::erf_c64(*z),
        ("erfc", [z]) => Some(C64::ONE - crate::specfn::gamma::erf_c64(*z)?),
        ("erfi", [z]) => {
            let e = crate::specfn::gamma::erf_c64(C64::I * *z)?;
            Some(-C64::I * e)
        }
        ("erf_generalized", [z1, z2]) => {
            let e1 = crate::specfn::gamma::erf_c64(*z1)?;
            let e2 = crate::specfn::gamma::erf_c64(*z2)?;
            Some(e2 - e1)
        }
        ("fresnel_s", [z]) => crate::specfn::gamma::fresnel_s_c64(*z),
        ("fresnel_c", [z]) => crate::specfn::gamma::fresnel_c_c64(*z),
        ("zeta", [s]) => crate::specfn::zeta::zeta_c64(*s),
        ("lambert_w", [z]) => crate::specfn::lambert::lambert_w_c64(0, *z),
        ("generalized_lambert_w", [k, z]) if k.im == 0.0 && k.re.fract() == 0.0 => {
            crate::specfn::lambert::lambert_w_c64(k.re as i32, *z)
        }
        ("expintegral_e", [n, z]) => crate::specfn::expintegral::expintegral_e_c64(*n, *z),
        ("expintegral_e1", [z]) => crate::specfn::expintegral::expintegral_e1_c64(*z),
        ("expintegral_ei", [z]) => crate::specfn::expintegral::expintegral_ei_c64(*z),
        ("expintegral_li", [z]) => crate::specfn::expintegral::expintegral_li_c64(*z),
        ("expintegral_si", [z]) => crate::specfn::expintegral::expintegral_si_c64(*z),
        ("expintegral_ci", [z]) => crate::specfn::expintegral::expintegral_ci_c64(*z),
        ("expintegral_shi", [z]) => crate::specfn::expintegral::expintegral_shi_c64(*z),
        ("expintegral_chi", [z]) => crate::specfn::expintegral::expintegral_chi_c64(*z),
        ("elliptic_kc", [m]) => crate::specfn::ellipt::elliptic_kc_c64(*m),
        ("elliptic_ec", [m]) => crate::specfn::ellipt::elliptic_ec_c64(*m),
        ("elliptic_f", [phi, m]) => crate::specfn::ellipt::elliptic_f_c64(*phi, *m),
        ("elliptic_e", [phi, m]) => crate::specfn::ellipt::elliptic_e_c64(*phi, *m),
        ("elliptic_pi", [n, phi, m]) => crate::specfn::ellipt::elliptic_pi_c64(*n, *phi, *m),
        ("jacobi_sn", [u, m]) => crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m).map(|t| t.0),
        ("jacobi_cn", [u, m]) => crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m).map(|t| t.1),
        ("jacobi_dn", [u, m]) => crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m).map(|t| t.2),
        ("jacobi_ns", [u, m]) => crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?.0.inv(),
        ("jacobi_nc", [u, m]) => crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?.1.inv(),
        ("jacobi_nd", [u, m]) => crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?.2.inv(),
        ("jacobi_sc", [u, m]) => {
            let (s, c, _) = crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?;
            s.div_opt(c)
        }
        ("jacobi_sd", [u, m]) => {
            let (s, _, d) = crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?;
            s.div_opt(d)
        }
        ("jacobi_cs", [u, m]) => {
            let (s, c, _) = crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?;
            c.div_opt(s)
        }
        ("jacobi_cd", [u, m]) => {
            let (_, c, d) = crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?;
            c.div_opt(d)
        }
        ("jacobi_ds", [u, m]) => {
            let (s, _, d) = crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?;
            d.div_opt(s)
        }
        ("jacobi_dc", [u, m]) => {
            let (_, c, d) = crate::specfn::ellipt::jacobi_sncndn_c64(*u, *m)?;
            d.div_opt(c)
        }
        ("inverse_jacobi_sn", [u, m]) => crate::specfn::ellipt::inverse_jacobi_sn_c64(*u, *m),
        ("inverse_jacobi_cn", [u, m]) => crate::specfn::ellipt::inverse_jacobi_cn_c64(*u, *m),
        ("inverse_jacobi_dn", [u, m]) => crate::specfn::ellipt::inverse_jacobi_dn_c64(*u, *m),
        ("inverse_jacobi_ns", [u, m]) => crate::specfn::ellipt::inverse_jacobi_ns_c64(*u, *m),
        ("inverse_jacobi_nc", [u, m]) => crate::specfn::ellipt::inverse_jacobi_nc_c64(*u, *m),
        ("inverse_jacobi_nd", [u, m]) => crate::specfn::ellipt::inverse_jacobi_nd_c64(*u, *m),
        ("inverse_jacobi_sc", [u, m]) => crate::specfn::ellipt::inverse_jacobi_sc_c64(*u, *m),
        ("inverse_jacobi_sd", [u, m]) => crate::specfn::ellipt::inverse_jacobi_sd_c64(*u, *m),
        ("inverse_jacobi_cs", [u, m]) => crate::specfn::ellipt::inverse_jacobi_cs_c64(*u, *m),
        ("inverse_jacobi_cd", [u, m]) => crate::specfn::ellipt::inverse_jacobi_cd_c64(*u, *m),
        ("inverse_jacobi_ds", [u, m]) => crate::specfn::ellipt::inverse_jacobi_ds_c64(*u, *m),
        ("inverse_jacobi_dc", [u, m]) => crate::specfn::ellipt::inverse_jacobi_dc_c64(*u, *m),
        ("elliptic_eu", [u, m]) => crate::specfn::ellipt::elliptic_eu_c64(*u, *m),
        ("carlson_rc", [x, y]) => crate::specfn::ellipt::carlson_rc_c64(*x, *y),
        ("carlson_rf", [x, y, z]) => crate::specfn::ellipt::carlson_rf_c64(*x, *y, *z),
        ("carlson_rd", [x, y, z]) => crate::specfn::ellipt::carlson_rd_c64(*x, *y, *z),
        ("carlson_rj", [x, y, z, p]) => crate::specfn::ellipt::carlson_rj_c64(*x, *y, *z, *p),
        _ => None,
    }
    #[cfg(not(feature = "specfn"))]
    {
        let _ = (name, args);
        None
    }
}

/// Arbitrary-precision complex number backed by `BfloatWrapper`.
#[cfg(feature = "bfloat")]
#[derive(Debug, Clone)]
pub struct CBig {
    pub re: crate::bfloat::BfloatWrapper,
    pub im: crate::bfloat::BfloatWrapper,
}

#[cfg(feature = "bfloat")]
impl CBig {
    pub fn new(re: crate::bfloat::BfloatWrapper, im: crate::bfloat::BfloatWrapper) -> Self {
        let p = re.prec.max(im.prec);
        Self {
            re: re.with_prec(p),
            im: im.with_prec(p),
        }
    }

    pub fn real(re: crate::bfloat::BfloatWrapper) -> Self {
        let p = re.prec;
        Self {
            im: crate::bfloat::BfloatWrapper::zero(p),
            re,
        }
    }

    pub fn prec(&self) -> usize {
        self.re.prec.max(self.im.prec)
    }

    pub fn add(&self, rhs: &Self) -> Self {
        Self::new(self.re.add(&rhs.re), self.im.add(&rhs.im))
    }

    pub fn sub(&self, rhs: &Self) -> Self {
        Self::new(self.re.sub(&rhs.re), self.im.sub(&rhs.im))
    }

    pub fn mul(&self, rhs: &Self) -> Self {
        let p = self.prec().max(rhs.prec());
        let a = self.re.with_prec(p);
        let b = self.im.with_prec(p);
        let c = rhs.re.with_prec(p);
        let d = rhs.im.with_prec(p);
        Self::new(a.mul(&c).sub(&b.mul(&d)), a.mul(&d).add(&b.mul(&c)))
    }

    pub fn div(&self, rhs: &Self) -> Result<Self, String> {
        let p = self.prec().max(rhs.prec());
        let a = self.re.with_prec(p);
        let b = self.im.with_prec(p);
        let c = rhs.re.with_prec(p);
        let d = rhs.im.with_prec(p);
        let denom = c.mul(&c).add(&d.mul(&d));
        let re = a.mul(&c).add(&b.mul(&d)).div(&denom)?;
        let im = b.mul(&c).sub(&a.mul(&d)).div(&denom)?;
        Ok(Self::new(re, im))
    }

    pub fn neg(&self) -> Self {
        Self::new(self.re.neg(), self.im.neg())
    }

    pub fn abs(&self) -> Result<crate::bfloat::BfloatWrapper, String> {
        self.re.mul(&self.re).add(&self.im.mul(&self.im)).sqrt()
    }

    pub fn exp(&self) -> Result<Self, String> {
        let er = self.re.exp();
        let c = self.im.cos()?;
        let s = self.im.sin()?;
        Ok(Self::new(er.mul(&c), er.mul(&s)))
    }

    pub fn ln(&self) -> Result<Self, String> {
        let r = self.abs()?;
        let re = r.ln()?;
        let im = crate::bfloat::BfloatWrapper::atan2(&self.im, &self.re)?;
        Ok(Self::new(re, im))
    }

    pub fn is_zero(&self) -> bool {
        self.re.is_zero() && self.im.is_zero()
    }

    pub fn inv(&self) -> Result<Self, String> {
        let p = self.prec();
        Self::real(crate::bfloat::BfloatWrapper::one(p)).div(self)
    }

    pub fn sqrt(&self) -> Result<Self, String> {
        use crate::bfloat::BfloatWrapper;
        let p = self.prec();
        if self.im.is_zero() {
            if !self.re.is_neg() {
                return Ok(Self::real(self.re.sqrt()?));
            }
            return Ok(Self::new(BfloatWrapper::zero(p), self.re.neg().sqrt()?));
        }
        let two = BfloatWrapper::from_i64(2, p);
        let r = self.abs()?;
        let re_sq = r.add(&self.re).div(&two)?;
        let re = if re_sq.is_neg() {
            BfloatWrapper::zero(p)
        } else {
            re_sq.sqrt()?
        };
        let im_sq = r.sub(&self.re).div(&two)?;
        let im_mag = if im_sq.is_neg() {
            BfloatWrapper::zero(p)
        } else {
            im_sq.sqrt()?
        };
        let im = if self.im.is_neg() {
            im_mag.neg()
        } else {
            im_mag
        };
        Ok(Self::new(re, im))
    }

    pub fn sin(&self) -> Result<Self, String> {
        let sx = self.re.sin()?;
        let cx = self.re.cos()?;
        let sy = self.im.sinh();
        let cy = self.im.cosh();
        Ok(Self::new(sx.mul(&cy), cx.mul(&sy)))
    }

    pub fn cos(&self) -> Result<Self, String> {
        let sx = self.re.sin()?;
        let cx = self.re.cos()?;
        let sy = self.im.sinh();
        let cy = self.im.cosh();
        Ok(Self::new(cx.mul(&cy), sx.mul(&sy).neg()))
    }

    pub fn asin(&self) -> Result<Self, String> {
        let p = self.prec();
        let one = Self::real(crate::bfloat::BfloatWrapper::one(p));
        let i = Self::new(
            crate::bfloat::BfloatWrapper::zero(p),
            crate::bfloat::BfloatWrapper::one(p),
        );
        let iz = i.mul(self);
        let root = one.sub(&self.mul(self)).sqrt()?;
        let l = iz.add(&root).ln()?;
        Ok(i.neg().mul(&l))
    }

    pub fn acos(&self) -> Result<Self, String> {
        let p = self.prec();
        let pi = crate::bfloat::BfloatWrapper::pi(p);
        let half_pi = Self::real(pi.div(&crate::bfloat::BfloatWrapper::from_i64(2, p))?);
        Ok(half_pi.sub(&self.asin()?))
    }

    pub fn to_expr(&self) -> Expr {
        let p = self.prec();
        let re_e = Expr::Bfloat(self.re.clone());
        if self.im.is_zero() {
            return re_e;
        }
        let im_e = Expr::mul(Expr::Bfloat(self.im.clone()), Expr::i());
        if self.re.is_zero() {
            im_e
        } else {
            let _ = p;
            Expr::add(re_e, im_e)
        }
    }
}
