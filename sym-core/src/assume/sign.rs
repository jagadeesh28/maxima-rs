//! Sign deduction engine (`csign`, `sign`, `asksign`) with radical & transcendental rules.
//!
//! Citations:
//! - Maxima 5.50: `src/compar.lisp` (`sign1`, `$sign`, `$csign`, `sign-mexpt`, `sign-mplus`, `sign-mtimes`).
//! - Maxima 5.50: `src/askp.lisp` (`asksign`).

use crate::assume::Assumptions;
use crate::assume::db::{Comparison, PredicateResult, Sign};
use crate::assume::declare::PropertyKind;
use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use num_traits::Zero;
use std::collections::HashMap;

impl Assumptions {
    /// Determine the real sign of an expression under current assumptions.
    ///
    /// Maxima `src/compar.lisp` (`$sign`). Maps `Sign::Complex` to `Sign::Unknown`.
    pub fn sign(&self, expr: &Expr) -> Sign {
        match self.csign(expr) {
            Sign::Complex => Sign::Unknown,
            other => other,
        }
    }

    /// Determine the sign of an expression under current assumptions.
    ///
    /// Maxima `src/compar.lisp` (`$csign`).
    pub fn csign(&self, expr: &Expr) -> Sign {
        let s = self.csign_structural(expr);
        if s != Sign::Unknown {
            return s;
        }
        // Radical/algebraic canonical simplification (catches e.g. sqrt(2)/2 - 1/sqrt(2) == 0).
        let simp = crate::simp::simp(expr);
        if simp != *expr {
            let ss = self.csign_structural(&simp);
            if ss != Sign::Unknown {
                return ss;
            }
        }
        #[cfg(feature = "poly")]
        if matches!(
            expr,
            Expr::Add(_, _)
                | Expr::Sub(_, _)
                | Expr::Mul(_, _)
                | Expr::Div(_, _)
                | Expr::Pow(_, _)
        ) {
            let expanded = crate::poly::expand(expr);
            if expanded != *expr {
                let es = self.csign_structural(&expanded);
                if es != Sign::Unknown {
                    return es;
                }
            }
            let factored = crate::poly::factor(expr);
            if factored != *expr {
                let fs = self.csign_structural(&factored);
                if fs != Sign::Unknown {
                    return fs;
                }
            }
            if let Some(qs) = self.quadratic_sign(&expanded) {
                return qs;
            }
            if let Some(ibs) = interval_bound_sign(expr) {
                return ibs;
            }
            if let Ok(rat) = crate::poly::ratsimp(expr)
                && rat != *expr
            {
                if let Expr::Div(num, den) = &rat {
                    let sn = self.csign_structural(num);
                    let sd = self.csign_structural(den);
                    let div_sign = combine_div_sign(sn, sd);
                    if div_sign != Sign::Unknown {
                        return div_sign;
                    }
                } else {
                    let rs = self.csign_structural(&rat);
                    if rs != Sign::Unknown {
                        return rs;
                    }
                }
            }
        }
        Sign::Unknown
    }

    /// Query the sign of an expression (non-interactive proxy for `csign`).
    ///
    /// Maxima `src/askp.lisp` (`asksign`).
    pub fn asksign(&self, expr: &Expr) -> Sign {
        self.csign(expr)
    }

    #[cfg(feature = "poly")]
    fn quadratic_sign(&self, expanded: &Expr) -> Option<Sign> {
        let vars = expanded.variables();
        for v in vars {
            if let Some((a, b, c)) = extract_quadratic_coeffs(expanded, &v)
                && !a.is_zero()
            {
                let sa = self.csign_structural(&a);
                if !matches!(sa, Sign::Pos | Sign::Neg) {
                    continue;
                }
                let disc = crate::poly::expand(&Expr::sub(
                    Expr::pow(b, Expr::int(2)),
                    Expr::mul(Expr::int(4), Expr::mul(a.clone(), c)),
                ));
                let sdisc = self.csign_structural(&disc);
                match sdisc {
                    Sign::Neg => return Some(sa),
                    Sign::Zero => {
                        return Some(if sa == Sign::Pos {
                            Sign::NonNeg
                        } else {
                            Sign::NonPos
                        });
                    }
                    _ => {}
                }
            }
        }
        None
    }

    pub(crate) fn csign_structural(&self, expr: &Expr) -> Sign {
        match expr {
            Expr::Const(r) => {
                if r.is_zero() {
                    Sign::Zero
                } else if r > &BigRational::from_integer(0.into()) {
                    Sign::Pos
                } else {
                    Sign::Neg
                }
            }
            Expr::Pi | Expr::E => Sign::Pos,
            #[cfg(feature = "complex")]
            Expr::I => Sign::Complex,
            Expr::Var(v) => {
                if matches!(v.as_str(), "inf" | "%phi" | "%gamma") {
                    return Sign::Pos;
                }
                if v == "minf" {
                    return Sign::Neg;
                }
                if v == "zeroa" {
                    return Sign::Pos;
                }
                if v == "zerob" {
                    return Sign::Neg;
                }
                if let Some(b) = self.var_bounds.get(v) {
                    let zero = BigRational::from_integer(0.into());
                    if let Some((l_val, l_strict)) = &b.lower {
                        if l_val > &zero || (l_val == &zero && *l_strict) {
                            return Sign::Pos;
                        }
                        if l_val == &zero && !l_strict {
                            if let Some((u_val, _)) = &b.upper
                                && u_val == &zero
                            {
                                return Sign::Zero;
                            }
                            return Sign::NonNeg;
                        }
                    }
                    if let Some((u_val, u_strict)) = &b.upper {
                        if u_val < &zero || (u_val == &zero && *u_strict) {
                            return Sign::Neg;
                        }
                        if u_val == &zero && !u_strict {
                            if let Some((l_val, _)) = &b.lower
                                && l_val == &zero
                            {
                                return Sign::Zero;
                            }
                            return Sign::NonPos;
                        }
                    }
                }
                if let Some(props) = self.var_props.get(v) {
                    if props.contains(&PropertyKind::Pos) {
                        return Sign::Pos;
                    }
                    if props.contains(&PropertyKind::Neg) {
                        return Sign::Neg;
                    }
                    if props.contains(&PropertyKind::Zero) {
                        return Sign::Zero;
                    }
                    if props.contains(&PropertyKind::NonZero) {
                        return Sign::NonZero;
                    }
                    if props.contains(&PropertyKind::Imaginary)
                        || props.contains(&PropertyKind::Complex)
                    {
                        return Sign::Complex;
                    }
                }
                Sign::Unknown
            }
            Expr::Neg(a) => match self.csign_structural(a) {
                Sign::Pos => Sign::Neg,
                Sign::Neg => Sign::Pos,
                Sign::Zero => Sign::Zero,
                Sign::NonNeg => Sign::NonPos,
                Sign::NonPos => Sign::NonNeg,
                Sign::NonZero => Sign::NonZero,
                Sign::Complex => Sign::Complex,
                Sign::Unknown => Sign::Unknown,
            },
            Expr::Abs(a) => match self.csign_structural(a) {
                Sign::Pos | Sign::Neg | Sign::NonZero => Sign::Pos,
                Sign::Zero => Sign::Zero,
                _ => Sign::NonNeg,
            },
            Expr::Add(a, b) => {
                let sa = self.csign_structural(a);
                let sb = self.csign_structural(b);
                if sa == Sign::Zero {
                    return sb;
                }
                if sb == Sign::Zero {
                    return sa;
                }
                if sa == Sign::Pos && sb == Sign::Pos {
                    return Sign::Pos;
                }
                if sa == Sign::Neg && sb == Sign::Neg {
                    return Sign::Neg;
                }
                if sa == Sign::NonNeg && sb == Sign::NonNeg {
                    return Sign::NonNeg;
                }
                if (sa == Sign::Pos && sb == Sign::NonNeg)
                    || (sa == Sign::NonNeg && sb == Sign::Pos)
                {
                    return Sign::Pos;
                }
                if (sa == Sign::Neg && sb == Sign::NonPos)
                    || (sa == Sign::NonPos && sb == Sign::Neg)
                {
                    return Sign::Neg;
                }
                if sa == Sign::NonPos && sb == Sign::NonPos {
                    return Sign::NonPos;
                }
                if let Expr::Neg(inner) = b.as_ref() {
                    match (self.dag_path(a, inner), self.dag_path(inner, a)) {
                        (Some(true), _) => return Sign::Pos,
                        (_, Some(true)) => return Sign::Neg,
                        (Some(false), Some(false)) => return Sign::Zero,
                        (Some(false), None) => return Sign::NonNeg,
                        (None, Some(false)) => return Sign::NonPos,
                        _ => {}
                    }
                }
                if let Some(s) = eval_constant_sign(expr) {
                    return s;
                }
                Sign::Unknown
            }
            Expr::Sub(a, b) => {
                if let (Expr::Const(ra), Expr::Const(rb)) = (a.as_ref(), b.as_ref()) {
                    return self.csign_structural(&Expr::constant(ra - rb));
                }
                if a == b {
                    return Sign::Zero;
                }
                match (self.dag_path(a, b), self.dag_path(b, a)) {
                    (Some(true), _) => return Sign::Pos,
                    (_, Some(true)) => return Sign::Neg,
                    (Some(false), Some(false)) => return Sign::Zero,
                    (Some(false), None) => return Sign::NonNeg,
                    (None, Some(false)) => return Sign::NonPos,
                    _ => {}
                }
                if self.has_not_equal(a, b) {
                    return Sign::NonZero;
                }
                let sa = self.csign_structural(a);
                let sb = self.csign_structural(b);
                if sb == Sign::Zero {
                    return sa;
                }
                if sa == Sign::Zero {
                    return match sb {
                        Sign::Pos => Sign::Neg,
                        Sign::Neg => Sign::Pos,
                        Sign::NonNeg => Sign::NonPos,
                        Sign::NonPos => Sign::NonNeg,
                        other => other,
                    };
                }
                if (sa == Sign::Pos && (sb == Sign::Neg || sb == Sign::NonPos))
                    || (sa == Sign::NonNeg && sb == Sign::Neg)
                {
                    return Sign::Pos;
                }
                if (sa == Sign::Neg && (sb == Sign::Pos || sb == Sign::NonNeg))
                    || (sa == Sign::NonPos && sb == Sign::Pos)
                {
                    return Sign::Neg;
                }
                if sa == Sign::NonNeg && sb == Sign::NonPos {
                    return Sign::NonNeg;
                }
                if sa == Sign::NonPos && sb == Sign::NonNeg {
                    return Sign::NonPos;
                }
                if let Some(s) = eval_constant_sign(expr) {
                    return s;
                }
                Sign::Unknown
            }
            Expr::Mul(a, b) => {
                let sa = self.csign_structural(a);
                let sb = self.csign_structural(b);
                if sa == Sign::Zero || sb == Sign::Zero {
                    return Sign::Zero;
                }
                match (sa, sb) {
                    (Sign::Pos, Sign::Pos) | (Sign::Neg, Sign::Neg) => Sign::Pos,
                    (Sign::Pos, Sign::Neg) | (Sign::Neg, Sign::Pos) => Sign::Neg,
                    (Sign::Pos, Sign::NonNeg) | (Sign::NonNeg, Sign::Pos) => Sign::NonNeg,
                    (Sign::Pos, Sign::NonPos)
                    | (Sign::NonPos, Sign::Pos)
                    | (Sign::Neg, Sign::NonNeg)
                    | (Sign::NonNeg, Sign::Neg) => Sign::NonPos,
                    (Sign::Neg, Sign::NonPos) | (Sign::NonPos, Sign::Neg) => Sign::NonNeg,
                    (Sign::NonNeg, Sign::NonNeg) | (Sign::NonPos, Sign::NonPos) => Sign::NonNeg,
                    (Sign::NonNeg, Sign::NonPos) | (Sign::NonPos, Sign::NonNeg) => Sign::NonPos,
                    (Sign::NonZero, Sign::Pos | Sign::Neg | Sign::NonZero)
                    | (Sign::Pos | Sign::Neg, Sign::NonZero) => Sign::NonZero,
                    (Sign::Complex, Sign::Pos | Sign::Neg | Sign::NonZero)
                    | (Sign::Pos | Sign::Neg | Sign::NonZero, Sign::Complex) => Sign::Complex,
                    _ => Sign::Unknown,
                }
            }
            Expr::Div(a, b) => {
                let sb = self.csign_structural(b);
                if sb == Sign::Zero {
                    return Sign::Unknown;
                }
                let sa = self.csign_structural(a);
                if sa == Sign::Zero {
                    return Sign::Zero;
                }
                match (sa, sb) {
                    (Sign::Pos, Sign::Pos) | (Sign::Neg, Sign::Neg) => Sign::Pos,
                    (Sign::Pos, Sign::Neg) | (Sign::Neg, Sign::Pos) => Sign::Neg,
                    (Sign::NonNeg, Sign::Pos) => Sign::NonNeg,
                    (Sign::NonNeg, Sign::Neg) => Sign::NonPos,
                    (Sign::NonPos, Sign::Pos) => Sign::NonPos,
                    (Sign::NonPos, Sign::Neg) => Sign::NonNeg,
                    (Sign::Pos | Sign::Neg | Sign::NonZero, Sign::NonZero | Sign::Unknown)
                    | (Sign::NonZero, Sign::Pos | Sign::Neg) => Sign::NonZero,
                    _ => Sign::Unknown,
                }
            }
            Expr::Pow(base, exp) => {
                #[cfg(feature = "complex")]
                if matches!(base.as_ref(), Expr::I)
                    && let Expr::Const(r) = exp.as_ref()
                    && Rat::is_integer(r)
                {
                    let (u, v) = crate::complex::rectform(expr);
                    return if v.is_zero() {
                        self.csign_structural(&u)
                    } else {
                        Sign::Complex
                    };
                }
                let sb = self.csign_structural(base);
                let se = self.csign_structural(exp);
                #[cfg(feature = "complex")]
                if sb == Sign::Complex || se == Sign::Complex {
                    return Sign::Complex;
                }
                if sb == Sign::Zero {
                    return match se {
                        Sign::Pos => Sign::Zero,
                        _ => Sign::Unknown,
                    };
                }
                if let Expr::Const(r) = exp.as_ref() {
                    if Rat::is_integer(r) {
                        let int_val = r.to_integer();
                        if &int_val % 2 == 0.into() {
                            return match sb {
                                Sign::Pos | Sign::Neg | Sign::NonZero => Sign::Pos,
                                Sign::Zero => Sign::Zero,
                                _ => Sign::NonNeg,
                            };
                        } else {
                            return sb;
                        }
                    } else if sb == Sign::Neg {
                        return Sign::Complex;
                    } else if r.denom() % 2 == 0.into() && r.numer() > &0.into() {
                        return match sb {
                            Sign::Pos => Sign::Pos,
                            Sign::Zero => Sign::Zero,
                            Sign::NonNeg | Sign::Unknown => Sign::NonNeg,
                            Sign::NonZero => Sign::NonNeg,
                            _ => Sign::Unknown,
                        };
                    } else if r.denom() % 2 == 0.into() && r.numer() < &0.into() {
                        return match sb {
                            Sign::Pos => Sign::Pos,
                            Sign::NonNeg | Sign::Unknown => Sign::NonNeg,
                            _ => Sign::Unknown,
                        };
                    } else if r.denom() % 2 != 0.into() {
                        // Odd denominator rational power (e.g. x^(1/3)): preserves sign when real.
                        if matches!(sb, Sign::Pos | Sign::Zero | Sign::NonNeg) {
                            return sb;
                        }
                    }
                }
                if sb == Sign::Pos && se != Sign::Complex {
                    return Sign::Pos;
                }
                Sign::Unknown
            }
            Expr::Exp(inner) => {
                #[cfg(feature = "complex")]
                {
                    let (u, v) = crate::complex::rectform(expr);
                    if !v.is_zero() {
                        return Sign::Complex;
                    }
                    if u != *expr {
                        return self.csign_structural(&u);
                    }
                }
                match self.csign_structural(inner) {
                    Sign::Pos | Sign::Neg | Sign::Zero | Sign::NonNeg | Sign::NonPos => Sign::Pos,
                    Sign::Complex => Sign::Complex,
                    Sign::NonZero | Sign::Unknown => Sign::Pos,
                }
            }
            Expr::Sqrt(inner) => match self.csign_structural(inner) {
                Sign::Pos => Sign::Pos,
                Sign::Zero => Sign::Zero,
                Sign::NonNeg | Sign::Unknown => Sign::NonNeg,
                Sign::Neg => Sign::Complex,
                _ => Sign::Unknown,
            },
            Expr::Ln(inner) => match self.csign_structural(inner) {
                Sign::Pos => {
                    if self.is(inner, Comparison::GreaterThan, &Expr::int(1))
                        == PredicateResult::True
                    {
                        Sign::Pos
                    } else if self.is(inner, Comparison::Equal, &Expr::int(1))
                        == PredicateResult::True
                    {
                        Sign::Zero
                    } else if self.is(inner, Comparison::LessThan, &Expr::int(1))
                        == PredicateResult::True
                    {
                        Sign::Neg
                    } else if self.is(inner, Comparison::GreaterThanOrEqual, &Expr::int(1))
                        == PredicateResult::True
                    {
                        Sign::NonNeg
                    } else if self.is(inner, Comparison::LessThanOrEqual, &Expr::int(1))
                        == PredicateResult::True
                    {
                        Sign::NonPos
                    } else {
                        Sign::Unknown
                    }
                }
                Sign::Neg => Sign::Complex,
                _ => Sign::Unknown,
            },
            Expr::Asin(inner) => match self.csign_structural(inner) {
                Sign::Complex => Sign::Complex,
                other => other,
            },
            Expr::Acos(inner) => {
                if self.is(inner, Comparison::Equal, &Expr::int(1)) == PredicateResult::True {
                    Sign::Zero
                } else if self.is(inner, Comparison::LessThan, &Expr::int(1))
                    == PredicateResult::True
                {
                    Sign::Pos
                } else {
                    Sign::NonNeg
                }
            }
            Expr::Atan(inner) | Expr::Sinh(inner) | Expr::Tanh(inner) => {
                match self.csign_structural(inner) {
                    Sign::Complex => Sign::Complex,
                    other => other,
                }
            }
            Expr::Cosh(inner) => match self.csign_structural(inner) {
                Sign::Complex => Sign::Complex,
                _ => Sign::Pos,
            },
            Expr::Factorial(inner) => match self.csign_structural(inner) {
                Sign::Pos | Sign::Zero | Sign::NonNeg => Sign::Pos,
                _ => Sign::Unknown,
            },
            Expr::Call(name, args) if args.len() == 1 => {
                let arg = &args[0];
                match name.as_str() {
                    "acosh" => {
                        if self.is(arg, Comparison::Equal, &Expr::int(1)) == PredicateResult::True {
                            Sign::Zero
                        } else if self.is(arg, Comparison::GreaterThan, &Expr::int(1))
                            == PredicateResult::True
                        {
                            Sign::Pos
                        } else {
                            Sign::NonNeg
                        }
                    }
                    "asinh" | "atanh" | "signum" => match self.csign_structural(arg) {
                        Sign::Complex => Sign::Complex,
                        other => other,
                    },
                    "asin" => match self.csign_structural(arg) {
                        Sign::Complex => Sign::Complex,
                        other => other,
                    },
                    "acos" => {
                        if self.is(arg, Comparison::Equal, &Expr::int(1)) == PredicateResult::True {
                            Sign::Zero
                        } else if self.is(arg, Comparison::LessThan, &Expr::int(1))
                            == PredicateResult::True
                        {
                            Sign::Pos
                        } else {
                            Sign::NonNeg
                        }
                    }
                    "cabs" => match self.csign_structural(arg) {
                        Sign::Pos | Sign::Neg | Sign::NonZero | Sign::Complex => Sign::Pos,
                        Sign::Zero => Sign::Zero,
                        _ => Sign::NonNeg,
                    },
                    "unit_step" => match self.csign_structural(arg) {
                        Sign::Pos => Sign::Pos,
                        Sign::Neg | Sign::NonPos | Sign::Zero => Sign::Zero,
                        _ => Sign::NonNeg,
                    },
                    _ => Sign::Unknown,
                }
            }
            _ => Sign::Unknown,
        }
    }
}

/// Evaluate a variable-free real expression numerically with a tight zero tolerance.
///
/// Catches radical identities such as `sqrt(2)/2 - 1/sqrt(2) -> zero`.
fn eval_constant_sign(expr: &Expr) -> Option<Sign> {
    if !expr.variables().is_empty() {
        return None;
    }
    let val = expr.eval(&HashMap::new())?;
    if !val.is_finite() {
        return None;
    }
    if val.abs() < 1e-13 {
        Some(Sign::Zero)
    } else if val > 1e-9 {
        Some(Sign::Pos)
    } else if val < -1e-9 {
        Some(Sign::Neg)
    } else {
        None
    }
}

#[cfg(feature = "poly")]
pub(crate) fn interval_bound_sign(expr: &Expr) -> Option<Sign> {
    fn bounds(e: &Expr) -> Option<(f64, f64)> {
        match e {
            Expr::Const(r) => {
                use num_traits::ToPrimitive;
                let v = r.to_f64()?;
                if v.is_finite() { Some((v, v)) } else { None }
            }
            Expr::Pi => Some((std::f64::consts::PI, std::f64::consts::PI)),
            Expr::E => Some((std::f64::consts::E, std::f64::consts::E)),
            Expr::Sin(_) | Expr::Cos(_) => Some((-1.0, 1.0)),
            Expr::Cosh(_) => Some((1.0, f64::INFINITY)),
            Expr::Acos(_) => Some((0.0, std::f64::consts::PI)),
            Expr::Asin(_) => Some((-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2)),
            Expr::Atan(_) => Some((-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2)),
            Expr::Neg(a) => {
                let (l, u) = bounds(a)?;
                Some((-u, -l))
            }
            Expr::Add(a, b) => {
                let (l1, u1) = bounds(a)?;
                let (l2, u2) = bounds(b)?;
                Some((l1 + l2, u1 + u2))
            }
            Expr::Sub(a, b) => {
                let (l1, u1) = bounds(a)?;
                let (l2, u2) = bounds(b)?;
                Some((l1 - u2, u1 - l2))
            }
            _ => None,
        }
    }

    let (lo, hi) = bounds(expr)?;
    if lo > 0.0 {
        Some(Sign::Pos)
    } else if hi < 0.0 {
        Some(Sign::Neg)
    } else if lo == 0.0 && hi == 0.0 {
        Some(Sign::Zero)
    } else if lo >= 0.0 {
        Some(Sign::NonNeg)
    } else if hi <= 0.0 {
        Some(Sign::NonPos)
    } else {
        None
    }
}

#[cfg(feature = "poly")]
pub(crate) fn combine_div_sign(sa: Sign, sb: Sign) -> Sign {
    if sb == Sign::Zero {
        return Sign::Unknown;
    }
    if sa == Sign::Zero {
        return Sign::Zero;
    }
    match (sa, sb) {
        (Sign::Pos, Sign::Pos) | (Sign::Neg, Sign::Neg) => Sign::Pos,
        (Sign::Pos, Sign::Neg) | (Sign::Neg, Sign::Pos) => Sign::Neg,
        (Sign::NonNeg, Sign::Pos) => Sign::NonNeg,
        (Sign::NonNeg, Sign::Neg) => Sign::NonPos,
        (Sign::NonPos, Sign::Pos) => Sign::NonPos,
        (Sign::NonPos, Sign::Neg) => Sign::NonNeg,
        (Sign::Pos | Sign::Neg | Sign::NonZero, Sign::NonZero | Sign::Unknown)
        | (Sign::NonZero, Sign::Pos | Sign::Neg) => Sign::NonZero,
        _ => Sign::Unknown,
    }
}

#[cfg(feature = "poly")]
pub(crate) fn extract_quadratic_coeffs(expr: &Expr, var: &str) -> Option<(Expr, Expr, Expr)> {
    fn collect_terms(e: &Expr, sign: bool, out: &mut Vec<(bool, Expr)>) {
        match e {
            Expr::Add(l, r) => {
                collect_terms(l, sign, out);
                collect_terms(r, sign, out);
            }
            Expr::Sub(l, r) => {
                collect_terms(l, sign, out);
                collect_terms(r, !sign, out);
            }
            Expr::Neg(inner) => collect_terms(inner, !sign, out),
            other => out.push((sign, other.clone())),
        }
    }

    fn split_var_power(e: &Expr, var: &str) -> Option<(usize, Expr)> {
        if !e.variables().iter().any(|v| v == var) {
            return Some((0, e.clone()));
        }
        match e {
            Expr::Var(v) if v == var => Some((1, Expr::int(1))),
            Expr::Pow(b, exp) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
                if let Expr::Const(r) = exp.as_ref()
                    && Rat::is_integer(r)
                {
                    use num_traits::ToPrimitive;
                    let d = r.to_integer().to_usize()?;
                    if d <= 2 {
                        return Some((d, Expr::int(1)));
                    }
                }
                None
            }
            Expr::Mul(l, r) => {
                let (dl, cl) = split_var_power(l, var)?;
                let (dr, cr) = split_var_power(r, var)?;
                let deg = dl + dr;
                if deg > 2 {
                    return None;
                }
                let coeff = if cl.is_one() {
                    cr
                } else if cr.is_one() {
                    cl
                } else {
                    Expr::mul(cl, cr)
                };
                Some((deg, coeff))
            }
            _ => None,
        }
    }

    let mut terms = Vec::new();
    collect_terms(expr, true, &mut terms);
    let mut a = Expr::int(0);
    let mut b = Expr::int(0);
    let mut c = Expr::int(0);
    for (pos, term) in terms {
        let (deg, coeff) = split_var_power(&term, var)?;
        let signed = if pos { coeff } else { Expr::neg(coeff) };
        let target = match deg {
            2 => &mut a,
            1 => &mut b,
            0 => &mut c,
            _ => return None,
        };
        *target = if target.is_zero() {
            signed
        } else {
            Expr::add(target.clone(), signed)
        };
    }
    Some((a, b, c))
}
