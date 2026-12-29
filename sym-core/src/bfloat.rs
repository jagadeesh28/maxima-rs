//! Pure-Rust arbitrary-precision floating-point numbers (`bfloat`) (Phase 39).
//!
//! Mirrors Maxima's `float.lisp` `bfloat` representation and `fpprec` precision control,
//! backed by pure-Rust [`dashu_float::DBig`].

use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

use dashu_float::round::mode::HalfAway;
use dashu_float::{Context, DBig};
use num_rational::BigRational;

use crate::expr::Expr;

/// Default decimal precision matching Maxima's `$fpprec = 16`.
pub const DEFAULT_FPPREC: usize = 16;

/// Concrete decimal context type alias.
pub type DecContext = Context<HalfAway>;

/// Precision context for bigfloat operations, tracking decimal precision `fpprec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BfloatContext {
    pub fpprec: usize,
}

impl Default for BfloatContext {
    fn default() -> Self {
        Self {
            fpprec: DEFAULT_FPPREC,
        }
    }
}

impl BfloatContext {
    pub fn new(fpprec: usize) -> Self {
        Self {
            fpprec: fpprec.max(1),
        }
    }

    pub fn dashu_context(&self) -> DecContext {
        DecContext::new(self.fpprec.max(1))
    }

    pub fn pi(&self) -> DBig {
        self.dashu_context().pi::<10>().value()
    }

    pub fn e(&self) -> DBig {
        let ctx = self.dashu_context();
        ctx.exp(DBig::ONE.repr()).value()
    }
}

/// An arbitrary-precision floating-point number, wrapping [`dashu_float::DBig`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BfloatWrapper {
    pub value: DBig,
    pub prec: usize,
}

impl Hash for BfloatWrapper {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.prec.hash(state);
        self.to_maxima_string().hash(state);
    }
}

impl BfloatWrapper {
    /// Create a new `BfloatWrapper` rounding to `prec` decimal digits (clamped to `>= 1`).
    pub fn new(value: DBig, prec: usize) -> Self {
        let prec = prec.max(1);
        let ctx = DecContext::new(prec);
        let rounded = ctx.add(value.repr(), DBig::ZERO.repr()).value();
        Self {
            value: rounded,
            prec,
        }
    }

    /// Construct from an `f64`.
    pub fn from_f64(val: f64, prec: usize) -> Result<Self, String> {
        if !val.is_finite() {
            return Err(format!(
                "non-finite f64 cannot be converted to bfloat: {val}"
            ));
        }
        let s = val.to_string();
        Self::parse(&s, prec)
    }

    /// Construct from an exact rational constant `BigRational`.
    pub fn from_rational(r: &BigRational, prec: usize) -> Result<Self, String> {
        let prec = prec.max(1);
        let num_str = r.numer().to_string();
        let den_str = r.denom().to_string();
        let num = DBig::from_str(&num_str)
            .map_err(|e| format!("invalid rational numerator '{num_str}': {e}"))?;
        let den = DBig::from_str(&den_str)
            .map_err(|e| format!("invalid rational denominator '{den_str}': {e}"))?;
        if den == DBig::ZERO {
            return Err("division by zero in rational to bfloat conversion".into());
        }
        let ctx = DecContext::new(prec);
        let val = ctx.div(num.repr(), den.repr()).value();
        Ok(Self { value: val, prec })
    }

    /// Parse a bigfloat from string (supporting Maxima's `b` / `B` exponent notation).
    pub fn parse(s: &str, prec: usize) -> Result<Self, String> {
        let prec = prec.max(1);
        let cleaned = s.trim().replace(['b', 'B'], "e");
        let d =
            DBig::from_str(&cleaned).map_err(|e| format!("invalid bfloat string '{s}': {e}"))?;
        let ctx = DecContext::new(prec);
        let rounded = ctx.add(d.repr(), DBig::ZERO.repr()).value();
        Ok(Self {
            value: rounded,
            prec,
        })
    }

    /// Convert to machine `f64` without panicking on extreme exponents or precision mismatches.
    pub fn to_f64(&self) -> f64 {
        if self.value == DBig::ZERO {
            return 0.0;
        }
        // Round to 20 significant decimal digits first and parse decimal string so dashu-float
        // 0.4.5's `convert_base<10, 2>` never panics on `lhs.digits() <= self.precision + rhs.digits()`.
        let ctx = DecContext::new(20);
        let rounded = ctx.add(self.value.repr(), DBig::ZERO.repr()).value();
        let s = format!("{rounded:e}");
        if let Ok(v) = s.parse::<f64>() {
            return v;
        }
        let s2 = format!("{:e}", self.value);
        s2.parse::<f64>().unwrap_or(f64::NAN)
    }

    /// Absolute value of a bigfloat.
    pub fn abs(&self) -> Self {
        if self.value < DBig::ZERO {
            self.neg()
        } else {
            self.clone()
        }
    }

    /// Check if strictly negative.
    pub fn is_neg(&self) -> bool {
        self.value < DBig::ZERO
    }

    /// Check if strictly positive.
    pub fn is_pos(&self) -> bool {
        self.value > DBig::ZERO
    }

    /// Construct pi at precision `prec`.
    pub fn pi(prec: usize) -> Self {
        let p = prec.max(1);
        let ctx = DecContext::new(p);
        Self {
            value: ctx.pi::<10>().value(),
            prec: p,
        }
    }

    /// Construct Euler's number e at precision `prec`.
    pub fn e(prec: usize) -> Self {
        let p = prec.max(1);
        let ctx = DecContext::new(p);
        Self {
            value: ctx.exp(DBig::ONE.repr()).value(),
            prec: p,
        }
    }

    /// Construct from integer at precision `prec`.
    pub fn from_i64(n: i64, prec: usize) -> Self {
        let p = prec.max(1);
        let ctx = DecContext::new(p);
        let raw = DBig::from(n);
        Self {
            value: ctx.add(raw.repr(), DBig::ZERO.repr()).value(),
            prec: p,
        }
    }

    /// Construct exact zero at precision `prec`.
    pub fn zero(prec: usize) -> Self {
        Self {
            value: DBig::ZERO,
            prec: prec.max(1),
        }
    }

    /// Construct exact one at precision `prec`.
    pub fn one(prec: usize) -> Self {
        Self {
            value: DBig::ONE,
            prec: prec.max(1),
        }
    }

    /// Round to precision `prec`.
    pub fn with_prec(&self, prec: usize) -> Self {
        Self::new(self.value.clone(), prec)
    }

    /// Floor of a bigfloat.
    pub fn floor(&self) -> Self {
        let rounded = self.value.clone().floor();
        Self::new(rounded, self.prec)
    }

    /// Ceil of a bigfloat.
    pub fn ceil(&self) -> Self {
        let rounded = self.value.clone().ceil();
        Self::new(rounded, self.prec)
    }

    /// Two-argument arctangent `atan2(y, x)` at `self` = y, `x` = x.
    pub fn atan2(y: &Self, x: &Self) -> Result<Self, String> {
        let prec = y.prec.max(x.prec);
        let y = y.with_prec(prec);
        let x = x.with_prec(prec);
        let pi = Self::pi(prec);
        let two = Self::from_i64(2, prec);
        let half_pi = pi.div(&two)?;
        if x.is_pos() {
            y.div(&x)?.atan()
        } else if x.is_neg() {
            let a = y.div(&x)?.atan()?;
            if y.is_neg() {
                Ok(a.sub(&pi))
            } else {
                Ok(a.add(&pi))
            }
        } else if y.is_pos() {
            Ok(half_pi)
        } else if y.is_neg() {
            Ok(half_pi.neg())
        } else {
            Ok(Self::zero(prec))
        }
    }

    /// Check if zero.
    pub fn is_zero(&self) -> bool {
        self.value == DBig::ZERO
    }

    /// Check if one.
    pub fn is_one(&self) -> bool {
        self.value == DBig::ONE
    }

    /// Format using canonical Maxima notation with `b` exponent indicator (e.g. `1.2345b0`, `2.5b-3`).
    pub fn to_maxima_string(&self) -> String {
        let s = format!("{:e}", self.value);
        s.replace('e', "b")
    }

    /// Format matching Maxima's `fpformat` with `fpprintprec` (round-half-to-even) and `bftrunc`.
    pub fn to_maxima_string_formatted(&self, fpprintprec: usize, bftrunc: bool) -> String {
        let sig_digits = if fpprintprec == 0 {
            self.prec
        } else {
            fpprintprec.min(self.prec).max(2)
        };
        let ctx = Context::<dashu_float::round::mode::HalfEven>::new(sig_digits);
        let rounded = ctx.add(self.value.repr(), DBig::ZERO.repr()).value();
        let s = format!("{rounded:e}");
        let (sign, rest) = if let Some(stripped) = s.strip_prefix('-') {
            ("-", stripped)
        } else {
            ("", s.as_str())
        };
        let Some((mant, exp_str)) = rest.split_once('e') else {
            return format!("{sign}{rest}b0");
        };
        let mut exp: i64 = exp_str.parse().unwrap_or(0);
        let (int_part, frac_part) = mant.split_once('.').unwrap_or((mant, ""));
        let mut digits: String = format!("{int_part}{frac_part}");
        // Adjust exponent for normalized single leading digit d.ddd...
        if int_part.len() > 1 {
            exp += (int_part.len() - 1) as i64;
        }
        // Strip leading zeros for non-zero numbers
        while digits.len() > 1 && digits.starts_with('0') {
            digits.remove(0);
            exp -= 1;
        }
        let is_zero = digits.chars().all(|c| c == '0');
        if is_zero {
            let frac = if bftrunc {
                "0".to_string()
            } else {
                "0".repeat(sig_digits.saturating_sub(1).max(1))
            };
            return format!("{sign}0.{frac}b0");
        }
        // Truncate or pad to sig_digits
        if digits.len() > sig_digits {
            digits.truncate(sig_digits);
        } else if digits.len() < sig_digits {
            digits.push_str(&"0".repeat(sig_digits - digits.len()));
        }
        let lead = &digits[..1];
        let mut frac = digits[1..].to_string();
        if bftrunc {
            while frac.len() > 1 && frac.ends_with('0') {
                frac.pop();
            }
            if frac.is_empty() {
                frac.push('0');
            }
        } else if frac.is_empty() {
            frac.push('0');
        }
        format!("{sign}{lead}.{frac}b{exp}")
    }

    /// Format in LaTeX.
    pub fn to_latex(&self) -> String {
        let s = format!("{:e}", self.value);
        if let Some((mant, exp)) = s.split_once('e') {
            if exp == "0" {
                mant.to_string()
            } else {
                format!("{mant} \\times 10^{{{exp}}}")
            }
        } else {
            s
        }
    }

    // ── Arithmetic Operations ──────────────────────────────────────────

    pub fn add(&self, other: &Self) -> Self {
        let prec = self.prec.max(other.prec);
        let ctx = DecContext::new(prec);
        let res = ctx.add(self.value.repr(), other.value.repr()).value();
        Self { value: res, prec }
    }

    pub fn sub(&self, other: &Self) -> Self {
        let prec = self.prec.max(other.prec);
        let ctx = DecContext::new(prec);
        let res = ctx.sub(self.value.repr(), other.value.repr()).value();
        Self { value: res, prec }
    }

    pub fn mul(&self, other: &Self) -> Self {
        let prec = self.prec.max(other.prec);
        let ctx = DecContext::new(prec);
        let res = ctx.mul(self.value.repr(), other.value.repr()).value();
        Self { value: res, prec }
    }

    pub fn div(&self, other: &Self) -> Result<Self, String> {
        if other.is_zero() {
            return Err("division by zero in bfloat".into());
        }
        let prec = self.prec.max(other.prec).max(1);
        let ctx = DecContext::new(prec);
        // Normalize operands to `prec` so dashu-float never trips precision assertions.
        let lhs = ctx.add(self.value.repr(), DBig::ZERO.repr()).value();
        let rhs = ctx.add(other.value.repr(), DBig::ZERO.repr()).value();
        let res = ctx.div(lhs.repr(), rhs.repr()).value();
        Ok(Self { value: res, prec })
    }

    pub fn neg(&self) -> Self {
        let ctx = DecContext::new(self.prec);
        let res = ctx.sub(DBig::ZERO.repr(), self.value.repr()).value();
        Self {
            value: res,
            prec: self.prec,
        }
    }

    pub fn pow(&self, other: &Self) -> Result<Self, String> {
        if self.value == DBig::ZERO && other.value <= DBig::ZERO {
            return Err("0^p is undefined for non-positive exponent p".into());
        }
        let prec = self.prec.max(other.prec).max(1);
        if self.value < DBig::ZERO {
            if other.value.clone().fract() != DBig::ZERO {
                return Err("negative base with non-integer exponent in bfloat".into());
            }
            let abs_base = self.neg();
            let ctx = DecContext::new(prec);
            let mag = ctx.powf(abs_base.value.repr(), other.value.repr()).value();
            let k = other.to_f64();
            if k.is_finite() && k.fract() == 0.0 && ((k as i64).abs() % 2 == 1) {
                return Ok(Self { value: mag, prec }.neg());
            }
            return Ok(Self { value: mag, prec });
        }
        let ctx = DecContext::new(prec);
        let res = ctx.powf(self.value.repr(), other.value.repr()).value();
        Ok(Self { value: res, prec })
    }

    pub fn sqrt(&self) -> Result<Self, String> {
        if self.value < DBig::ZERO {
            return Err("square root of negative bfloat".into());
        }
        let ctx = DecContext::new(self.prec);
        let res = ctx.sqrt(self.value.repr()).value();
        Ok(Self {
            value: res,
            prec: self.prec,
        })
    }

    pub fn exp(&self) -> Self {
        let ctx = DecContext::new(self.prec);
        let res = ctx.exp(self.value.repr()).value();
        Self {
            value: res,
            prec: self.prec,
        }
    }

    pub fn ln(&self) -> Result<Self, String> {
        if self.value <= DBig::ZERO {
            return Err("logarithm of non-positive bfloat".into());
        }
        let ctx = DecContext::new(self.prec);
        let res = ctx.ln(self.value.repr()).value();
        Ok(Self {
            value: res,
            prec: self.prec,
        })
    }

    pub fn sin(&self) -> Result<Self, String> {
        let ctx = DecContext::new(self.prec);
        match ctx.sin(self.value.repr()).ok(&ctx) {
            Some(r) => Ok(Self {
                value: r.value(),
                prec: self.prec,
            }),
            None => Err(format!(
                "sin({}) precision loss or domain error",
                self.to_maxima_string()
            )),
        }
    }

    pub fn cos(&self) -> Result<Self, String> {
        let ctx = DecContext::new(self.prec);
        match ctx.cos(self.value.repr()).ok(&ctx) {
            Some(r) => Ok(Self {
                value: r.value(),
                prec: self.prec,
            }),
            None => Err(format!(
                "cos({}) precision loss or domain error",
                self.to_maxima_string()
            )),
        }
    }

    pub fn tan(&self) -> Result<Self, String> {
        let ctx = DecContext::new(self.prec);
        match ctx.tan(self.value.repr()).ok(&ctx) {
            Some(r) => Ok(Self {
                value: r.value(),
                prec: self.prec,
            }),
            None => Err(format!(
                "tan({}) precision loss or domain error",
                self.to_maxima_string()
            )),
        }
    }

    pub fn sinh(&self) -> Self {
        if self.is_zero() {
            return self.clone();
        }
        // Use extended working precision to avoid catastrophic cancellation near 0 (e.g. 1b-10)
        let work_prec = self.prec.saturating_mul(2).saturating_add(32);
        let work_ctx = DecContext::new(work_prec);
        let ep = work_ctx.exp(self.value.repr()).value();
        let neg_val = work_ctx.sub(DBig::ZERO.repr(), self.value.repr()).value();
        let em = work_ctx.exp(neg_val.repr()).value();
        let diff = work_ctx.sub(ep.repr(), em.repr()).value();
        let two = DBig::from(2u8);
        let raw = work_ctx.div(diff.repr(), two.repr()).value();
        Self::new(raw, self.prec)
    }

    pub fn cosh(&self) -> Self {
        let work_prec = self.prec.saturating_mul(2).saturating_add(16);
        let work_ctx = DecContext::new(work_prec);
        let ep = work_ctx.exp(self.value.repr()).value();
        let neg_val = work_ctx.sub(DBig::ZERO.repr(), self.value.repr()).value();
        let em = work_ctx.exp(neg_val.repr()).value();
        let sum = work_ctx.add(ep.repr(), em.repr()).value();
        let two = DBig::from(2u8);
        let raw = work_ctx.div(sum.repr(), two.repr()).value();
        Self::new(raw, self.prec)
    }

    pub fn tanh(&self) -> Self {
        if self.is_zero() {
            return self.clone();
        }
        let work_prec = self.prec.saturating_mul(2).saturating_add(32);
        let work_ctx = DecContext::new(work_prec);
        let ep = work_ctx.exp(self.value.repr()).value();
        let neg_val = work_ctx.sub(DBig::ZERO.repr(), self.value.repr()).value();
        let em = work_ctx.exp(neg_val.repr()).value();
        let diff = work_ctx.sub(ep.repr(), em.repr()).value();
        let sum = work_ctx.add(ep.repr(), em.repr()).value();
        let raw = work_ctx.div(diff.repr(), sum.repr()).value();
        Self::new(raw, self.prec)
    }

    pub fn asin(&self) -> Result<Self, String> {
        let ctx = DecContext::new(self.prec);
        match ctx.asin(self.value.repr()).ok(&ctx) {
            Some(r) => Ok(Self {
                value: r.value(),
                prec: self.prec,
            }),
            None => Err(format!("domain error in asin({})", self.to_maxima_string())),
        }
    }

    pub fn acos(&self) -> Result<Self, String> {
        let ctx = DecContext::new(self.prec);
        match ctx.acos(self.value.repr()).ok(&ctx) {
            Some(r) => Ok(Self {
                value: r.value(),
                prec: self.prec,
            }),
            None => Err(format!("domain error in acos({})", self.to_maxima_string())),
        }
    }

    pub fn atan(&self) -> Result<Self, String> {
        let ctx = DecContext::new(self.prec);
        match ctx.atan(self.value.repr()).ok(&ctx) {
            Some(r) => Ok(Self {
                value: r.value(),
                prec: self.prec,
            }),
            None => Err(format!(
                "atan({}) precision loss or domain error",
                self.to_maxima_string()
            )),
        }
    }
}

impl fmt::Display for BfloatWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_maxima_string())
    }
}

impl fmt::Debug for BfloatWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bfloat({}, prec={})", self.to_maxima_string(), self.prec)
    }
}

// ── High-Level Conversion Function (bfloat) ─────────────────────────

/// Convert an expression to a Bigfloat with precision `prec` (defaulting to [`DEFAULT_FPPREC`]).
///
/// Mirrors Maxima's `$bfloat` in `float.lisp`. Numeric constants, rationals, and algebraic
/// operations between constants are evaluated numerically into bigfloats.
pub fn bfloat(expr: &Expr, prec: Option<usize>) -> Expr {
    let p = prec.unwrap_or(DEFAULT_FPPREC);
    bfloat_eval(expr, p)
}

/// Parse a string directly into an `Expr::Bfloat` with given precision.
pub fn bfloat_from_str(s: &str, prec: Option<usize>) -> Result<Expr, String> {
    let p = prec.unwrap_or(DEFAULT_FPPREC);
    let bw = BfloatWrapper::parse(s, p)?;
    Ok(Expr::Bfloat(bw))
}

fn bfloat_eval(expr: &Expr, p: usize) -> Expr {
    match expr {
        Expr::Const(r) => match BfloatWrapper::from_rational(r, p) {
            Ok(bw) => Expr::Bfloat(bw),
            Err(_) => expr.clone(),
        },
        Expr::Bfloat(bw) => {
            if bw.prec == p {
                Expr::Bfloat(bw.clone())
            } else {
                Expr::Bfloat(BfloatWrapper::new(bw.value.clone(), p))
            }
        }
        Expr::Pi => {
            let ctx = DecContext::new(p);
            Expr::Bfloat(BfloatWrapper {
                value: ctx.pi::<10>().value(),
                prec: p,
            })
        }
        Expr::E => {
            let ctx = DecContext::new(p);
            Expr::Bfloat(BfloatWrapper {
                value: ctx.exp(DBig::ONE.repr()).value(),
                prec: p,
            })
        }
        Expr::Var(v) if v == "%phi" => {
            let five = BfloatWrapper::from_i64(5, p);
            if let Ok(sq5) = five.sqrt() {
                let one = BfloatWrapper::one(p);
                let two = BfloatWrapper::from_i64(2, p);
                if let Ok(phi) = one.add(&sq5).div(&two) {
                    return Expr::Bfloat(phi);
                }
            }
            expr.clone()
        }
        Expr::Var(_) | Expr::Tensor(_, _) => expr.clone(),
        #[cfg(feature = "complex")]
        Expr::I => expr.clone(),
        Expr::Neg(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                Expr::Bfloat(ba.neg())
            } else {
                Expr::Neg(Box::new(ea))
            }
        }
        Expr::Add(a, b) => {
            let ea = bfloat_eval(a, p);
            let eb = bfloat_eval(b, p);
            if let (Expr::Bfloat(ba), Expr::Bfloat(bb)) = (&ea, &eb) {
                Expr::Bfloat(ba.add(bb))
            } else {
                Expr::Add(Box::new(ea), Box::new(eb))
            }
        }
        Expr::Sub(a, b) => {
            let ea = bfloat_eval(a, p);
            let eb = bfloat_eval(b, p);
            if let (Expr::Bfloat(ba), Expr::Bfloat(bb)) = (&ea, &eb) {
                Expr::Bfloat(ba.sub(bb))
            } else {
                Expr::Sub(Box::new(ea), Box::new(eb))
            }
        }
        Expr::Mul(a, b) => {
            let ea = bfloat_eval(a, p);
            let eb = bfloat_eval(b, p);
            if let (Expr::Bfloat(ba), Expr::Bfloat(bb)) = (&ea, &eb) {
                Expr::Bfloat(ba.mul(bb))
            } else {
                Expr::Mul(Box::new(ea), Box::new(eb))
            }
        }
        Expr::Div(a, b) => {
            let ea = bfloat_eval(a, p);
            let eb = bfloat_eval(b, p);
            if let (Expr::Bfloat(ba), Expr::Bfloat(bb)) = (&ea, &eb) {
                if let Ok(res) = ba.div(bb) {
                    Expr::Bfloat(res)
                } else {
                    Expr::Div(Box::new(ea), Box::new(eb))
                }
            } else {
                Expr::Div(Box::new(ea), Box::new(eb))
            }
        }
        Expr::Pow(a, b) => {
            let ea = bfloat_eval(a, p);
            let eb = bfloat_eval(b, p);
            if let (Expr::Bfloat(ba), Expr::Bfloat(bb)) = (&ea, &eb) {
                if let Ok(res) = ba.pow(bb) {
                    Expr::Bfloat(res)
                } else {
                    Expr::Pow(Box::new(ea), Box::new(eb))
                }
            } else {
                Expr::Pow(Box::new(ea), Box::new(eb))
            }
        }
        Expr::Sin(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if let Ok(res) = ba.sin() {
                    Expr::Bfloat(res)
                } else {
                    Expr::Sin(Box::new(Expr::Bfloat(ba)))
                }
            } else {
                Expr::Sin(Box::new(ea))
            }
        }
        Expr::Cos(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if let Ok(res) = ba.cos() {
                    Expr::Bfloat(res)
                } else {
                    Expr::Cos(Box::new(Expr::Bfloat(ba)))
                }
            } else {
                Expr::Cos(Box::new(ea))
            }
        }
        Expr::Tan(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if let Ok(res) = ba.tan() {
                    Expr::Bfloat(res)
                } else {
                    Expr::Tan(Box::new(Expr::Bfloat(ba)))
                }
            } else {
                Expr::Tan(Box::new(ea))
            }
        }
        Expr::Exp(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                Expr::Bfloat(ba.exp())
            } else {
                Expr::Exp(Box::new(ea))
            }
        }
        Expr::Ln(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if let Ok(res) = ba.ln() {
                    Expr::Bfloat(res)
                } else {
                    Expr::Ln(Box::new(Expr::Bfloat(ba)))
                }
            } else {
                Expr::Ln(Box::new(ea))
            }
        }
        Expr::Sqrt(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if let Ok(res) = ba.sqrt() {
                    Expr::Bfloat(res)
                } else {
                    Expr::Sqrt(Box::new(Expr::Bfloat(ba)))
                }
            } else {
                Expr::Sqrt(Box::new(ea))
            }
        }
        Expr::Sinh(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                Expr::Bfloat(ba.sinh())
            } else {
                Expr::Sinh(Box::new(ea))
            }
        }
        Expr::Cosh(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                Expr::Bfloat(ba.cosh())
            } else {
                Expr::Cosh(Box::new(ea))
            }
        }
        Expr::Tanh(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                Expr::Bfloat(ba.tanh())
            } else {
                Expr::Tanh(Box::new(ea))
            }
        }
        Expr::Asin(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if let Ok(res) = ba.asin() {
                    Expr::Bfloat(res)
                } else {
                    Expr::Asin(Box::new(Expr::Bfloat(ba)))
                }
            } else {
                Expr::Asin(Box::new(ea))
            }
        }
        Expr::Acos(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if let Ok(res) = ba.acos() {
                    Expr::Bfloat(res)
                } else {
                    Expr::Acos(Box::new(Expr::Bfloat(ba)))
                }
            } else {
                Expr::Acos(Box::new(ea))
            }
        }
        Expr::Atan(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if let Ok(res) = ba.atan() {
                    Expr::Bfloat(res)
                } else {
                    Expr::Atan(Box::new(Expr::Bfloat(ba)))
                }
            } else {
                Expr::Atan(Box::new(ea))
            }
        }
        Expr::Abs(a) => {
            let ea = bfloat_eval(a, p);
            if let Expr::Bfloat(ba) = ea {
                if ba.value < DBig::ZERO {
                    Expr::Bfloat(ba.neg())
                } else {
                    Expr::Bfloat(ba)
                }
            } else {
                Expr::Abs(Box::new(ea))
            }
        }
        Expr::Atan2(y, x) => Expr::Atan2(Box::new(bfloat_eval(y, p)), Box::new(bfloat_eval(x, p))),
        Expr::Factorial(a) => Expr::Factorial(Box::new(bfloat_eval(a, p))),
        Expr::Matrix(rows) => {
            let new_rows = rows
                .iter()
                .map(|r| r.iter().map(|c| bfloat_eval(c, p)).collect())
                .collect();
            Expr::Matrix(new_rows)
        }
        Expr::Derivative(body, var) => {
            Expr::Derivative(Box::new(bfloat_eval(body, p)), var.clone())
        }
        Expr::Integral(body, var) => Expr::Integral(Box::new(bfloat_eval(body, p)), var.clone()),
        Expr::Sum(body, var, low, high) => Expr::Sum(
            Box::new(bfloat_eval(body, p)),
            var.clone(),
            Box::new(bfloat_eval(low, p)),
            Box::new(bfloat_eval(high, p)),
        ),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            let new_args: Vec<Expr> = args.iter().map(|a| bfloat_eval(a, p)).collect();
            if let Some(res) = bfloat_eval_specfn(*kind, &new_args, p) {
                return res;
            }
            Expr::SpecialFn(*kind, new_args)
        }
        Expr::Call(name, args) => {
            let new_args: Vec<Expr> = args.iter().map(|a| bfloat_eval(a, p)).collect();
            #[cfg(feature = "specfn")]
            if name == "double_factorial"
                && new_args.len() == 1
                && let Some(cz) = match &new_args[0] {
                    Expr::Bfloat(b) => Some(crate::complex::numeric::CBig::real(b.with_prec(p))),
                    Expr::Neg(inner) => match inner.as_ref() {
                        Expr::Bfloat(b) => {
                            Some(crate::complex::numeric::CBig::real(b.with_prec(p).neg()))
                        }
                        _ => None,
                    },
                    _ => None,
                }
                && let Ok(res) = crate::specfn::gamma::double_factorial_cbig(&cz)
            {
                return res.to_expr();
            }
            #[cfg(feature = "specfn")]
            if let Some(kind) = crate::specfn::SpecialFnKind::from_name(name)
                && let Some(res) = bfloat_eval_specfn(kind, &new_args, p)
            {
                return res;
            }
            Expr::Call(name.clone(), new_args)
        }
    }
}

#[cfg(feature = "specfn")]
fn bfloat_eval_specfn(
    kind: crate::specfn::SpecialFnKind,
    args: &[Expr],
    prec: usize,
) -> Option<Expr> {
    use crate::complex::numeric::CBig;
    use crate::specfn::SpecialFnKind;

    let extract_cbig = |e: &Expr| -> Option<CBig> { extract_cbig_inner(e, prec) };
    fn extract_cbig_inner(e: &Expr, prec: usize) -> Option<CBig> {
        match e {
            Expr::Bfloat(b) => Some(CBig::real(b.with_prec(prec))),
            Expr::Const(r) => Some(CBig::real(BfloatWrapper::from_rational(r, prec).ok()?)),
            Expr::Pi => Some(CBig::real(BfloatWrapper::pi(prec))),
            Expr::E => Some(CBig::real(BfloatWrapper::e(prec))),
            Expr::Var(v) if v == "%phi" => {
                let five = BfloatWrapper::from_i64(5, prec);
                let sq5 = five.sqrt().ok()?;
                let one = BfloatWrapper::one(prec);
                let two = BfloatWrapper::from_i64(2, prec);
                Some(CBig::real(one.add(&sq5).div(&two).ok()?))
            }
            #[cfg(feature = "complex")]
            Expr::I => Some(CBig::new(
                BfloatWrapper::zero(prec),
                BfloatWrapper::one(prec),
            )),
            Expr::Neg(a) => Some(extract_cbig_inner(a, prec)?.neg()),
            Expr::Add(a, b) => {
                Some(extract_cbig_inner(a, prec)?.add(&extract_cbig_inner(b, prec)?))
            }
            Expr::Sub(a, b) => {
                Some(extract_cbig_inner(a, prec)?.sub(&extract_cbig_inner(b, prec)?))
            }
            Expr::Mul(a, b) => {
                Some(extract_cbig_inner(a, prec)?.mul(&extract_cbig_inner(b, prec)?))
            }
            Expr::Div(a, b) => extract_cbig_inner(a, prec)?
                .div(&extract_cbig_inner(b, prec)?)
                .ok(),
            Expr::Sqrt(a) => extract_cbig_inner(a, prec)?.sqrt().ok(),
            _ => None,
        }
    }

    match (kind, args) {
        (SpecialFnKind::Zeta, [s]) => {
            let cs = extract_cbig(s)?;
            crate::specfn::zeta::zeta_cbig(&cs)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::LambertW, [z]) => {
            let cz = extract_cbig(z)?;
            crate::specfn::lambert::lambert_w_cbig(0, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::GeneralizedLambertW, [k, z]) => {
            let k_i32 = match k {
                Expr::Bfloat(b) if b.value.fract() == DBig::ZERO => b.to_f64() as i32,
                Expr::Const(r) if crate::rational::Rat::is_integer(r) => {
                    use num_traits::ToPrimitive;
                    r.to_integer().to_i32()?
                }
                Expr::Neg(inner) => match inner.as_ref() {
                    Expr::Bfloat(b) if b.value.fract() == DBig::ZERO => -(b.to_f64() as i32),
                    Expr::Const(r) if crate::rational::Rat::is_integer(r) => {
                        use num_traits::ToPrimitive;
                        -r.to_integer().to_i32()?
                    }
                    _ => return None,
                },
                _ => return None,
            };
            let cz = extract_cbig(z)?;
            crate::specfn::lambert::lambert_w_cbig(k_i32, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::Sinc, [z]) => {
            let cz = extract_cbig(z)?;
            if cz.re.is_zero() && cz.im.is_zero() {
                return Some(Expr::Bfloat(BfloatWrapper::one(prec)));
            }
            if cz.im.is_zero() {
                let s = cz.re.sin().ok()?;
                return Some(Expr::Bfloat(s.div(&cz.re).ok()?));
            }
            let wp = prec + 12;
            let x = cz.re.with_prec(wp);
            let y = cz.im.with_prec(wp);
            let sin_x = x.sin().ok()?;
            let cos_x = x.cos().ok()?;
            let sinh_y = y.sinh();
            let cosh_y = y.cosh();
            let num = CBig::new(sin_x.mul(&cosh_y), cos_x.mul(&sinh_y));
            let res = num.div(&CBig::new(x, y)).ok()?;
            Some(CBig::new(res.re.with_prec(prec), res.im.with_prec(prec)).to_expr())
        }
        (SpecialFnKind::Hstep, [x]) => {
            if let Expr::Bfloat(b) = x {
                let two = BfloatWrapper::from_i64(2, prec);
                return Some(Expr::Bfloat(if b.is_zero() {
                    BfloatWrapper::one(prec).div(&two).ok()?
                } else if b.is_pos() {
                    BfloatWrapper::one(prec)
                } else {
                    BfloatWrapper::zero(prec)
                }));
            }
            None
        }
        (SpecialFnKind::ExpIntegralE1, [z]) => {
            let cz = extract_cbig(z)?;
            crate::specfn::expintegral::expintegral_e1_cbig(&cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::ExpIntegralE, [n, z]) => {
            let cn = extract_cbig(n)?;
            let cz = extract_cbig(z)?;
            crate::specfn::expintegral::expintegral_e_cbig(&cn, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::ExpIntegralEi, [z]) => {
            let cz = extract_cbig(z)?;
            crate::specfn::expintegral::expintegral_ei_cbig(&cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::ExpIntegralSi, [z]) => {
            let cz = extract_cbig(z)?;
            crate::specfn::expintegral::expintegral_si_cbig(&cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::ExpIntegralLi, [z]) => {
            let cz = extract_cbig(z)?;
            if cz.re.is_zero() && cz.im.is_zero() {
                return Some(Expr::Bfloat(BfloatWrapper::zero(prec)));
            }
            let l = cz.ln().ok()?;
            crate::specfn::expintegral::expintegral_ei_cbig(&l)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::Gamma, [z]) => {
            if prec > 84 {
                return None;
            }
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::gamma_cbig(&cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::LogGamma, [z]) => {
            if prec > 84 {
                return None;
            }
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::log_gamma_cbig(&cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::Erf, [z]) => {
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::erf_cbig(&cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::Erfc, [z]) => {
            let cz = extract_cbig(z)?;
            let e = crate::specfn::gamma::erf_cbig(&cz).ok()?;
            Some(CBig::real(BfloatWrapper::one(prec)).sub(&e).to_expr())
        }
        (SpecialFnKind::Erfi, [z]) => {
            let cz = extract_cbig(z)?;
            let iz = CBig::new(cz.im.neg(), cz.re);
            let e = crate::specfn::gamma::erf_cbig(&iz).ok()?;
            Some(CBig::new(e.im, e.re.neg()).to_expr())
        }
        (SpecialFnKind::FresnelS, [z]) => {
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::fresnel_s_cbig(&cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::FresnelC, [z]) => {
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::fresnel_c_cbig(&cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::GammaIncomplete, [a, z]) => {
            let ca = extract_cbig(a)?;
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::gamma_incomplete_cbig(&ca, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::GammaIncompleteLower, [a, z]) => {
            let ca = extract_cbig(a)?;
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::gamma_incomplete_lower_cbig(&ca, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::GammaIncompleteRegularized, [a, z]) => {
            let ca = extract_cbig(a)?;
            let cz = extract_cbig(z)?;
            let g = crate::specfn::gamma::gamma_incomplete_cbig(&ca, &cz).ok()?;
            let ga = crate::specfn::gamma::gamma_cbig(&ca).ok()?;
            Some(g.div(&ga).ok()?.to_expr())
        }
        (SpecialFnKind::BetaIncomplete, [a, b, z]) => {
            let ca = extract_cbig(a)?;
            let cb = extract_cbig(b)?;
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::beta_incomplete_cbig(&ca, &cb, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::BetaIncompleteRegularized, [a, b, z]) => {
            let ca = extract_cbig(a)?;
            let cb = extract_cbig(b)?;
            let cz = extract_cbig(z)?;
            crate::specfn::gamma::beta_incomplete_reg_cbig(&ca, &cb, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::BetaIncompleteGeneralized, [a, b, z1, z2]) => {
            let ca = extract_cbig(a)?;
            let cb = extract_cbig(b)?;
            let cz1 = extract_cbig(z1)?;
            let cz2 = extract_cbig(z2)?;
            crate::specfn::gamma::beta_incomplete_gen_cbig(&ca, &cb, &cz1, &cz2)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::EllipticKc, [m]) => {
            let cm = extract_cbig(m)?;
            if !cm.im.is_zero() {
                let zero = CBig::real(BfloatWrapper::zero(prec));
                let one = CBig::real(BfloatWrapper::one(prec));
                return crate::specfn::ellipt::carlson_rf_cbig(&zero, &one.sub(&cm), &one)
                    .ok()
                    .map(|v| v.to_expr());
            }
            Some(Expr::Bfloat(
                crate::specfn::ellipt::elliptic_kc_cbig(&cm.re).ok()?,
            ))
        }
        (SpecialFnKind::EllipticEc, [m]) => {
            let cm = extract_cbig(m)?;
            if !cm.im.is_zero() {
                let zero = CBig::real(BfloatWrapper::zero(prec));
                let one = CBig::real(BfloatWrapper::one(prec));
                let three = CBig::real(BfloatWrapper::from_i64(3, prec));
                let rf = crate::specfn::ellipt::carlson_rf_cbig(&zero, &one.sub(&cm), &one).ok()?;
                let rd = crate::specfn::ellipt::carlson_rd_cbig(&zero, &one.sub(&cm), &one).ok()?;
                return Some(rf.sub(&cm.mul(&rd).div(&three).ok()?).to_expr());
            }
            Some(Expr::Bfloat(
                crate::specfn::ellipt::elliptic_ec_cbig(&cm.re).ok()?,
            ))
        }
        (SpecialFnKind::EllipticF, [phi, m]) => {
            let cp = extract_cbig(phi)?;
            let cm = extract_cbig(m)?;
            crate::specfn::ellipt::elliptic_f_cbig(&cp, &cm)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::EllipticE, [phi, m]) => {
            let cp = extract_cbig(phi)?;
            let cm = extract_cbig(m)?;
            crate::specfn::ellipt::elliptic_e_cbig(&cp, &cm)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::EllipticEu, [u, m]) => {
            let cu = extract_cbig(u)?;
            let cm = extract_cbig(m)?;
            crate::specfn::ellipt::elliptic_eu_cbig(&cu, &cm)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::EllipticPi, [n, phi, m]) => {
            let cn = extract_cbig(n)?;
            let cp = extract_cbig(phi)?;
            let cm = extract_cbig(m)?;
            crate::specfn::ellipt::elliptic_pi_cbig(&cn, &cp, &cm)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::CarlsonRc, [x, y]) => {
            let cx = extract_cbig(x)?;
            let cy = extract_cbig(y)?;
            crate::specfn::ellipt::carlson_rc_cbig(&cx, &cy)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::CarlsonRf, [x, y, z]) => {
            let cx = extract_cbig(x)?;
            let cy = extract_cbig(y)?;
            let cz = extract_cbig(z)?;
            crate::specfn::ellipt::carlson_rf_cbig(&cx, &cy, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::CarlsonRd, [x, y, z]) => {
            let cx = extract_cbig(x)?;
            let cy = extract_cbig(y)?;
            let cz = extract_cbig(z)?;
            crate::specfn::ellipt::carlson_rd_cbig(&cx, &cy, &cz)
                .ok()
                .map(|v| v.to_expr())
        }
        (SpecialFnKind::CarlsonRj, [x, y, z, p]) => {
            let cx = extract_cbig(x)?;
            let cy = extract_cbig(y)?;
            let cz = extract_cbig(z)?;
            let cp = extract_cbig(p)?;
            crate::specfn::ellipt::carlson_rj_cbig(&cx, &cy, &cz, &cp)
                .ok()
                .map(|v| v.to_expr())
        }
        (k, [u, m])
            if matches!(
                k,
                SpecialFnKind::InverseJacobiSn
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
            ) =>
        {
            let cu = extract_cbig(u)?;
            let cm = extract_cbig(m)?;
            let res = match k {
                SpecialFnKind::InverseJacobiSn => {
                    crate::specfn::ellipt::inverse_jacobi_sn_cbig(&cu, &cm)
                }
                SpecialFnKind::InverseJacobiCn => {
                    crate::specfn::ellipt::inverse_jacobi_cn_cbig(&cu, &cm)
                }
                SpecialFnKind::InverseJacobiDn => {
                    crate::specfn::ellipt::inverse_jacobi_dn_cbig(&cu, &cm)
                }
                SpecialFnKind::InverseJacobiNs => {
                    crate::specfn::ellipt::inverse_jacobi_sn_cbig(&cu.inv().ok()?, &cm)
                }
                SpecialFnKind::InverseJacobiNc => {
                    crate::specfn::ellipt::inverse_jacobi_cn_cbig(&cu.inv().ok()?, &cm)
                }
                SpecialFnKind::InverseJacobiNd => {
                    crate::specfn::ellipt::inverse_jacobi_dn_cbig(&cu.inv().ok()?, &cm)
                }
                SpecialFnKind::InverseJacobiSc => {
                    crate::specfn::ellipt::inverse_jacobi_sc_cbig(&cu, &cm)
                }
                SpecialFnKind::InverseJacobiSd => {
                    crate::specfn::ellipt::inverse_jacobi_sd_cbig(&cu, &cm)
                }
                SpecialFnKind::InverseJacobiCs => {
                    crate::specfn::ellipt::inverse_jacobi_sc_cbig(&cu.inv().ok()?, &cm)
                }
                SpecialFnKind::InverseJacobiDs => {
                    crate::specfn::ellipt::inverse_jacobi_sd_cbig(&cu.inv().ok()?, &cm)
                }
                SpecialFnKind::InverseJacobiCd => {
                    crate::specfn::ellipt::inverse_jacobi_cd_cbig(&cu, &cm)
                }
                SpecialFnKind::InverseJacobiDc => {
                    crate::specfn::ellipt::inverse_jacobi_cd_cbig(&cu.inv().ok()?, &cm)
                }
                _ => unreachable!(),
            };
            res.ok().map(|v| v.to_expr())
        }
        (k, [u, m])
            if matches!(
                k,
                SpecialFnKind::JacobiSn
                    | SpecialFnKind::JacobiCn
                    | SpecialFnKind::JacobiDn
                    | SpecialFnKind::JacobiNs
                    | SpecialFnKind::JacobiNc
                    | SpecialFnKind::JacobiNd
                    | SpecialFnKind::JacobiSc
                    | SpecialFnKind::JacobiSd
                    | SpecialFnKind::JacobiCs
                    | SpecialFnKind::JacobiCd
                    | SpecialFnKind::JacobiDs
                    | SpecialFnKind::JacobiDc
            ) =>
        {
            let cu = extract_cbig(u)?;
            let cm = extract_cbig(m)?;
            let one = CBig::real(BfloatWrapper::one(prec));
            let (sn, cn, dn) = if cu.im.is_zero() && cm.im.is_zero() {
                let (s, c, d) = crate::specfn::ellipt::jacobi_sncndn_cbig(&cu.re, &cm.re).ok()?;
                (CBig::real(s), CBig::real(c), CBig::real(d))
            } else if cm.im.is_zero()
                && cm.re.is_pos()
                && cm.re.value < BfloatWrapper::one(prec).value
            {
                // Jacobi addition formula for complex u = x + i*y, real m in (0, 1)
                let (snx, cnx, dnx) =
                    crate::specfn::ellipt::jacobi_sncndn_cbig(&cu.re, &cm.re).ok()?;
                let m_comp = BfloatWrapper::one(prec).sub(&cm.re);
                let (sny, cny, dny) =
                    crate::specfn::ellipt::jacobi_sncndn_cbig(&cu.im, &m_comp).ok()?;
                let snx = CBig::real(snx);
                let cnx = CBig::real(cnx);
                let dnx = CBig::real(dnx);
                let sny = CBig::real(sny);
                let cny = CBig::real(cny);
                let dny = CBig::real(dny);
                let mc = CBig::real(cm.re.clone());
                let i = CBig::new(BfloatWrapper::zero(prec), BfloatWrapper::one(prec));
                let denom = cny
                    .mul(&cny)
                    .add(&mc.mul(&snx).mul(&snx).mul(&sny).mul(&sny));
                let sn = snx
                    .mul(&dny)
                    .add(&i.mul(&cnx).mul(&dnx).mul(&sny).mul(&cny))
                    .div(&denom)
                    .ok()?;
                let cn = cnx
                    .mul(&cny)
                    .sub(&i.mul(&snx).mul(&dnx).mul(&sny).mul(&dny))
                    .div(&denom)
                    .ok()?;
                let dn = dnx
                    .mul(&cny)
                    .mul(&dny)
                    .sub(&i.mul(&mc).mul(&snx).mul(&cnx).mul(&sny))
                    .div(&denom)
                    .ok()?;
                (sn, cn, dn)
            } else {
                return None;
            };
            let res = match k {
                SpecialFnKind::JacobiSn => sn,
                SpecialFnKind::JacobiCn => cn,
                SpecialFnKind::JacobiDn => dn,
                SpecialFnKind::JacobiNs => one.div(&sn).ok()?,
                SpecialFnKind::JacobiNc => one.div(&cn).ok()?,
                SpecialFnKind::JacobiNd => one.div(&dn).ok()?,
                SpecialFnKind::JacobiSc => sn.div(&cn).ok()?,
                SpecialFnKind::JacobiSd => sn.div(&dn).ok()?,
                SpecialFnKind::JacobiCs => cn.div(&sn).ok()?,
                SpecialFnKind::JacobiCd => cn.div(&dn).ok()?,
                SpecialFnKind::JacobiDs => dn.div(&sn).ok()?,
                SpecialFnKind::JacobiDc => dn.div(&cn).ok()?,
                _ => unreachable!(),
            };
            Some(res.to_expr())
        }
        _ => None,
    }
}
