//! Sign deduction engine (`csign`, `sign`, `asksign`) with radical, imaginary, interval & transcendental rules.
//!
//! Citations:
//! - Maxima 5.50: `src/compar.lisp` (`sign1`, `$sign`, `$csign`, `sign-mexpt`, `sign-mplus`, `sign-mtimes`).
//! - Maxima 5.50: `src/askp.lisp` (`asksign`).

use crate::assume::Assumptions;
use crate::assume::db::{Comparison, PredicateResult, Sign};
use crate::assume::declare::PropertyKind;
use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use num_traits::{ToPrimitive, Zero};
use std::collections::HashMap;

/// Strip unary negation or multiplication by `-1` from an expression.
fn strip_neg(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Neg(inner) => Some(inner.as_ref()),
        Expr::Mul(a, b) => {
            if matches!(a.as_ref(), Expr::Const(r) if *r == BigRational::from_integer((-1).into()))
            {
                Some(b.as_ref())
            } else if matches!(b.as_ref(), Expr::Const(r) if *r == BigRational::from_integer((-1).into()))
            {
                Some(a.as_ref())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Negate a [`Sign`].
fn negate_sign(s: Sign) -> Sign {
    match s {
        Sign::Pos => Sign::Neg,
        Sign::Neg => Sign::Pos,
        Sign::Zero => Sign::Zero,
        Sign::NonNeg => Sign::NonPos,
        Sign::NonPos => Sign::NonNeg,
        Sign::NonZero => Sign::NonZero,
        Sign::Imaginary => Sign::Imaginary,
        Sign::Complex => Sign::Complex,
        Sign::Unknown => Sign::Unknown,
    }
}

impl Assumptions {
    /// Determine the real sign of an expression under current assumptions.
    ///
    /// Maxima `src/compar.lisp` (`$sign`). Maps `Sign::Complex | Sign::Imaginary` to `Sign::Unknown`.
    pub fn sign(&self, expr: &Expr) -> Sign {
        match self.csign(expr) {
            Sign::Complex | Sign::Imaginary => Sign::Unknown,
            other => other,
        }
    }

    /// Determine the sign of an expression under current assumptions (`sign` / real mode).
    ///
    /// Maxima `src/compar.lisp` (`$sign`).
    pub fn csign(&self, expr: &Expr) -> Sign {
        self.csign_inner(expr, false)
    }

    /// Determine the complex-domain sign of an expression (`$csign` in Maxima).
    ///
    /// Unlike real-mode `sign`, `sqrt(x)` and `x^(1/4)` for unknown-sign `x` return `Sign::Complex`,
    /// and unfactored quadratics like `x^2 + x + 42` return `Sign::Unknown` (`pnz`).
    pub fn csign_mode(&self, expr: &Expr) -> Sign {
        self.csign_inner(expr, true)
    }

    fn csign_inner(&self, expr: &Expr, csign_mode: bool) -> Sign {
        let s = self.csign_structural_mode(expr, csign_mode);
        if s != Sign::Unknown {
            return s;
        }
        // Substitute assumed variable equalities (`equal(c, 0)` etc.) once.
        let canon = self.canonicalize_equal(expr);
        if canon != *expr {
            let cs = self.csign_structural_mode(&canon, csign_mode);
            if cs != Sign::Unknown {
                return cs;
            }
        }
        // Assumption-aware interval bound check (covers `0 < z < %pi`, `-1 < x < 1`, `floor`/`ceiling`).
        if let Some(ibs) = self.eval_interval_sign(expr) {
            return ibs;
        }
        // Radical/algebraic canonical simplification (catches e.g. sqrt(2)/2 - 1/sqrt(2) == 0).
        let simp = crate::simp::simp(expr);
        if simp != *expr {
            let ss = self.csign_structural_mode(&simp, csign_mode);
            if ss != Sign::Unknown {
                return ss;
            }
        }
        // Check `b^e1 - b^e2` when `b > 1`.
        if let Some(ps) = self.power_diff_sign(expr) {
            return ps;
        }
        #[cfg(feature = "poly")]
        if matches!(
            expr,
            Expr::Add(_, _) | Expr::Sub(_, _) | Expr::Mul(_, _) | Expr::Div(_, _) | Expr::Pow(_, _)
        ) {
            let expanded = crate::poly::expand(expr);
            if expanded != *expr {
                let es = self.csign_structural_mode(&expanded, csign_mode);
                if es != Sign::Unknown {
                    return es;
                }
            }
            let factored = crate::poly::factor(expr);
            if factored != *expr {
                let fs = self.csign_structural_mode(&factored, csign_mode);
                if fs != Sign::Unknown {
                    return fs;
                }
            }
            if !csign_mode && let Some(qs) = self.quadratic_sign(&expanded) {
                return qs;
            }
            // In `csign` mode, recognize exact squares (discriminant == 0) such as (x + y)^2 -> pz
            // and (x + y)^2 + 1 -> pos.
            if csign_mode
                && let Some(qs) = self.quadratic_sign(&expanded)
                && matches!(qs, Sign::NonNeg | Sign::NonPos)
            {
                return qs;
            }
            if csign_mode && let Expr::Add(l, r) = expr {
                let sl = self.csign_part_mode(l, false);
                let sr = self.csign_part_mode(r, false);
                if matches!(sl, Sign::NonNeg | Sign::Pos) && sr == Sign::Pos {
                    return Sign::Pos;
                }
                if matches!(sr, Sign::NonNeg | Sign::Pos) && sl == Sign::Pos {
                    return Sign::Pos;
                }
            }
            if let Some(ibs) = self.eval_interval_sign(&expanded) {
                return ibs;
            }
            if let Ok(rat) = crate::poly::ratsimp(expr)
                && rat != *expr
            {
                if let Expr::Div(num, den) = &rat {
                    let sn = self.csign_part_mode(num, csign_mode);
                    let sd = self.csign_part_mode(den, csign_mode);
                    let div_sign = combine_div_sign(sn, sd);
                    if div_sign != Sign::Unknown {
                        return div_sign;
                    }
                } else {
                    let rs = self.csign_part_mode(&rat, csign_mode);
                    if rs != Sign::Unknown {
                        return rs;
                    }
                }
            }
        }
        Sign::Unknown
    }

    /// Non-recursive helper used on `ratsimp` numerators/denominators.
    #[cfg(feature = "poly")]
    fn csign_part_mode(&self, expr: &Expr, csign_mode: bool) -> Sign {
        let s = self.csign_structural_mode(expr, csign_mode);
        if s != Sign::Unknown {
            return s;
        }
        let expanded = crate::poly::expand(expr);
        if expanded != *expr {
            let es = self.csign_structural_mode(&expanded, csign_mode);
            if es != Sign::Unknown {
                return es;
            }
        }
        if !csign_mode && let Some(qs) = self.quadratic_sign(&expanded) {
            return qs;
        }
        if let Some(ibs) = self.eval_interval_sign(&expanded) {
            return ibs;
        }
        Sign::Unknown
    }

    /// Compare `b^e1 - b^e2` (or canonicalized `b^e1 + (-b^e2)`) when `b > 1`.
    fn power_diff_sign(&self, expr: &Expr) -> Option<Sign> {
        let (lhs, rhs) = match expr {
            Expr::Sub(a, b) => (a.as_ref(), b.as_ref()),
            Expr::Add(a, b) => {
                if let Some(inner) = strip_neg(b) {
                    (a.as_ref(), inner)
                } else if let Some(inner) = strip_neg(a) {
                    (b.as_ref(), inner)
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        fn extract(e: &Expr) -> (&Expr, Expr) {
            match e {
                Expr::Pow(b, exp) => (b.as_ref(), exp.as_ref().clone()),
                other => (other, Expr::int(1)),
            }
        }
        let (b1, e1) = extract(lhs);
        let (b2, e2) = extract(rhs);
        if b1 == b2 && self.is(b1, Comparison::GreaterThan, &Expr::int(1)) == PredicateResult::True
        {
            let s = self.csign(&Expr::sub(e1, e2));
            if s != Sign::Unknown {
                return Some(s);
            }
        }
        None
    }

    /// Query the sign of an expression (non-interactive proxy for `csign`).
    ///
    /// Maxima `src/askp.lisp` (`asksign`).
    pub fn asksign(&self, expr: &Expr) -> Sign {
        self.csign(expr)
    }

    /// Assumption-aware interval evaluator returning `(lo, lo_strict, hi, hi_strict)`.
    pub fn eval_interval(&self, expr: &Expr) -> Option<(f64, bool, f64, bool)> {
        match expr {
            Expr::Const(r) => {
                let v = r.to_f64()?;
                if v.is_finite() {
                    Some((v, false, v, false))
                } else {
                    None
                }
            }
            Expr::Pi => Some((std::f64::consts::PI, false, std::f64::consts::PI, false)),
            Expr::E => Some((std::f64::consts::E, false, std::f64::consts::E, false)),
            Expr::Var(v) => {
                let mut lo: Option<(f64, bool)> = None;
                let mut hi: Option<(f64, bool)> = None;
                let mut update_lo = |val: f64, strict: bool| {
                    if !val.is_finite() {
                        return;
                    }
                    lo = match lo {
                        None => Some((val, strict)),
                        Some((cl, cs)) if val > cl || (val == cl && strict && !cs) => {
                            Some((val, strict))
                        }
                        Some(prev) => Some(prev),
                    };
                };
                let mut update_hi = |val: f64, strict: bool| {
                    if !val.is_finite() {
                        return;
                    }
                    hi = match hi {
                        None => Some((val, strict)),
                        Some((cu, cs)) if val < cu || (val == cu && strict && !cs) => {
                            Some((val, strict))
                        }
                        Some(prev) => Some(prev),
                    };
                };
                if let Some(b) = self.var_bounds.get(v) {
                    if let Some((lv, ls)) = &b.lower
                        && let Some(f) = lv.to_f64()
                    {
                        update_lo(f, *ls);
                    }
                    if let Some((uv, us)) = &b.upper
                        && let Some(f) = uv.to_f64()
                    {
                        update_hi(f, *us);
                    }
                }
                // Scan inequality DAG edges for symbolic constant bounds like `0 < z < %pi`.
                for (u, strict, w) in self.edges_slice() {
                    if matches!(u, Expr::Var(name) if name == v)
                        && w.variables().is_empty()
                        && let Some(val) = w.eval(&HashMap::new())
                    {
                        update_lo(val, *strict);
                    } else if matches!(w, Expr::Var(name) if name == v)
                        && u.variables().is_empty()
                        && let Some(val) = u.eval(&HashMap::new())
                    {
                        update_hi(val, *strict);
                    }
                }
                match (lo, hi) {
                    (Some((l, ls)), Some((u, us))) => Some((l, ls, u, us)),
                    (Some((l, ls)), None) => Some((l, ls, f64::INFINITY, true)),
                    (None, Some((u, us))) => Some((-f64::INFINITY, true, u, us)),
                    (None, None) => None,
                }
            }
            Expr::Neg(a) => {
                let (l, ls, u, us) = self.eval_interval(a)?;
                Some((-u, us, -l, ls))
            }
            Expr::Abs(a) => {
                let Some((l, ls, u, us)) = self.eval_interval(a) else {
                    return Some((0.0, false, f64::INFINITY, true));
                };
                if l >= 0.0 {
                    Some((l, ls, u, us))
                } else if u <= 0.0 {
                    Some((-u, us, -l, ls))
                } else {
                    let (abs_max, max_strict) = if l.abs() > u.abs() {
                        (l.abs(), ls)
                    } else if u.abs() > l.abs() {
                        (u.abs(), us)
                    } else {
                        (l.abs(), ls && us)
                    };
                    Some((0.0, false, abs_max, max_strict))
                }
            }
            Expr::Add(a, b) => {
                let (l1, ls1, u1, us1) = self.eval_interval(a)?;
                let (l2, ls2, u2, us2) = self.eval_interval(b)?;
                let lo = l1 + l2;
                let hi = u1 + u2;
                if lo.is_nan() || hi.is_nan() {
                    return None;
                }
                Some((lo, ls1 || ls2, hi, us1 || us2))
            }
            Expr::Sub(a, b) => {
                let (l1, ls1, u1, us1) = self.eval_interval(a)?;
                let (l2, ls2, u2, us2) = self.eval_interval(b)?;
                let lo = l1 - u2;
                let hi = u1 - l2;
                if lo.is_nan() || hi.is_nan() {
                    return None;
                }
                Some((lo, ls1 || us2, hi, us1 || ls2))
            }
            Expr::Mul(a, b) => {
                let (l1, ls1, u1, us1) = self.eval_interval(a)?;
                let (l2, ls2, u2, us2) = self.eval_interval(b)?;
                // Constant scalar times possibly unbounded interval
                if l1 == u1 && l1.is_finite() {
                    return if l1 > 0.0 {
                        Some((l1 * l2, ls2, l1 * u2, us2))
                    } else if l1 < 0.0 {
                        Some((l1 * u2, us2, l1 * l2, ls2))
                    } else {
                        Some((0.0, false, 0.0, false))
                    };
                }
                if l2 == u2 && l2.is_finite() {
                    return if l2 > 0.0 {
                        Some((l2 * l1, ls1, l2 * u1, us1))
                    } else if l2 < 0.0 {
                        Some((l2 * u1, us1, l2 * l1, ls1))
                    } else {
                        Some((0.0, false, 0.0, false))
                    };
                }
                if !l1.is_finite() || !u1.is_finite() || !l2.is_finite() || !u2.is_finite() {
                    return None;
                }
                let corners = [
                    (l1 * l2, ls1 || ls2),
                    (l1 * u2, ls1 || us2),
                    (u1 * l2, us1 || ls2),
                    (u1 * u2, us1 || us2),
                ];
                let mut min = corners[0];
                let mut max = corners[0];
                for c in &corners[1..] {
                    if c.0 < min.0 || (c.0 == min.0 && !c.1 && min.1) {
                        min = *c;
                    }
                    if c.0 > max.0 || (c.0 == max.0 && !c.1 && max.1) {
                        max = *c;
                    }
                }
                Some((min.0, min.1, max.0, max.1))
            }
            Expr::Pow(base, exp) => {
                if let Expr::Const(r) = exp.as_ref()
                    && Rat::is_integer(r)
                    && let Some(k) = r.to_integer().to_i32()
                    && k > 0
                {
                    let (l, ls, u, us) = self.eval_interval(base)?;
                    if !l.is_finite() || !u.is_finite() {
                        return None;
                    }
                    if k % 2 == 0 {
                        let (al, als, au, aus) = if l >= 0.0 {
                            (l, ls, u, us)
                        } else if u <= 0.0 {
                            (-u, us, -l, ls)
                        } else {
                            let (am, ams) = if l.abs() > u.abs() {
                                (l.abs(), ls)
                            } else if u.abs() > l.abs() {
                                (u.abs(), us)
                            } else {
                                (l.abs(), ls && us)
                            };
                            (0.0, false, am, ams)
                        };
                        return Some((al.powi(k), als, au.powi(k), aus));
                    } else {
                        return Some((l.powi(k), ls, u.powi(k), us));
                    }
                }
                None
            }
            Expr::Sin(a) => {
                use std::f64::consts::PI;
                if let Some((l, ls, u, us)) = self.eval_interval(a) {
                    if l >= 0.0 && u <= PI && l <= u {
                        let lo_strict = (l > 0.0 || ls) && (u < PI || us);
                        return Some((0.0, lo_strict, 1.0, false));
                    }
                    if l >= -PI && u <= 0.0 && l <= u {
                        let hi_strict = (l > -PI || ls) && (u < 0.0 || us);
                        return Some((-1.0, false, 0.0, hi_strict));
                    }
                }
                Some((-1.0, false, 1.0, false))
            }
            Expr::Cos(a) => {
                use std::f64::consts::{FRAC_PI_2, PI};
                if let Some((l, ls, u, us)) = self.eval_interval(a) {
                    if l >= -FRAC_PI_2 && u <= FRAC_PI_2 && l <= u {
                        let lo_strict = (l > -FRAC_PI_2 || ls) && (u < FRAC_PI_2 || us);
                        return Some((0.0, lo_strict, 1.0, false));
                    }
                    if l >= FRAC_PI_2 && u <= 1.5 * PI && l <= u {
                        let hi_strict = (l > FRAC_PI_2 || ls) && (u < 1.5 * PI || us);
                        return Some((-1.0, false, 0.0, hi_strict));
                    }
                }
                Some((-1.0, false, 1.0, false))
            }
            Expr::Cosh(_) => Some((1.0, false, f64::INFINITY, true)),
            Expr::Acos(_) => Some((0.0, false, std::f64::consts::PI, false)),
            Expr::Asin(_) | Expr::Atan(_) => Some((
                -std::f64::consts::FRAC_PI_2,
                false,
                std::f64::consts::FRAC_PI_2,
                false,
            )),
            Expr::Call(name, args) if args.len() == 1 => {
                let (l, ls, u, us) = self.eval_interval(&args[0])?;
                match name.as_str() {
                    "floor" => {
                        if l >= 1.0 {
                            Some((1.0, false, f64::INFINITY, true))
                        } else if l >= 0.0 {
                            Some((0.0, false, f64::INFINITY, true))
                        } else if u < 0.0 || (u == 0.0 && us) {
                            Some((-f64::INFINITY, true, -1.0, false))
                        } else if u <= 0.0 {
                            Some((-f64::INFINITY, true, 0.0, false))
                        } else {
                            None
                        }
                    }
                    "ceiling" => {
                        if l > 0.0 || (l == 0.0 && ls) {
                            Some((1.0, false, f64::INFINITY, true))
                        } else if l > -1.0 || (l == -1.0 && ls) {
                            Some((0.0, false, f64::INFINITY, true))
                        } else if u <= -1.0 {
                            Some((-f64::INFINITY, true, -1.0, false))
                        } else if u < 0.0 || (u == 0.0 && us) {
                            Some((-f64::INFINITY, true, 0.0, false))
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(crate) fn eval_interval_sign(&self, expr: &Expr) -> Option<Sign> {
        let (lo, lo_strict, hi, hi_strict) = self.eval_interval(expr)?;
        if lo > 0.0 || (lo == 0.0 && lo_strict) {
            Some(Sign::Pos)
        } else if hi < 0.0 || (hi == 0.0 && hi_strict) {
            Some(Sign::Neg)
        } else if lo == 0.0 && hi == 0.0 && !lo_strict && !hi_strict {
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
    fn quadratic_sign(&self, expanded: &Expr) -> Option<Sign> {
        let vars = expanded.variables();
        for v in vars {
            // Do not apply real-valued discriminant sign test to variables declared complex/imaginary.
            if self.var_props.get(&v).is_some_and(|p| {
                p.contains(&PropertyKind::Complex) || p.contains(&PropertyKind::Imaginary)
            }) {
                continue;
            }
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
        self.csign_structural_mode(expr, false)
    }

    fn csign_structural_mode(&self, expr: &Expr, csign_mode: bool) -> Sign {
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
            #[cfg(feature = "bfloat")]
            Expr::Bfloat(bf) => {
                if bf.is_pos() {
                    Sign::Pos
                } else if bf.is_neg() {
                    Sign::Neg
                } else {
                    Sign::Zero
                }
            }
            Expr::Pi | Expr::E => Sign::Pos,
            #[cfg(feature = "complex")]
            Expr::I => Sign::Imaginary,
            Expr::Var(v) => {
                if matches!(v.as_str(), "inf" | "%phi" | "%gamma" | "zeroa") {
                    return Sign::Pos;
                }
                if matches!(v.as_str(), "minf" | "zerob") {
                    return Sign::Neg;
                }
                if v == "infinity" {
                    return Sign::Complex;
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
                    if props.contains(&PropertyKind::Imaginary) {
                        return Sign::Imaginary;
                    }
                    if props.contains(&PropertyKind::Complex) {
                        return Sign::Complex;
                    }
                }
                Sign::Unknown
            }
            Expr::Neg(a) => negate_sign(self.csign_structural_mode(a, csign_mode)),
            Expr::Abs(a) => {
                #[cfg(feature = "complex")]
                {
                    let (_, im) = crate::complex::rectform(a);
                    if !im.is_zero()
                        && matches!(
                            self.csign_structural(&im),
                            Sign::Pos | Sign::Neg | Sign::NonZero
                        )
                    {
                        return Sign::Pos;
                    }
                }
                match self.csign_structural(a) {
                    Sign::Pos | Sign::Neg | Sign::NonZero | Sign::Imaginary | Sign::Complex => {
                        Sign::Pos
                    }
                    Sign::Zero => Sign::Zero,
                    _ => Sign::NonNeg,
                }
            }
            Expr::Add(a, b) => {
                let sa = self.csign_structural_mode(a, csign_mode);
                let sb = self.csign_structural_mode(b, csign_mode);
                if sa == Sign::Zero {
                    return sb;
                }
                if sb == Sign::Zero {
                    return sa;
                }
                if sa == Sign::Imaginary && sb == Sign::Imaginary {
                    return Sign::Imaginary;
                }
                if sa == Sign::Complex || sb == Sign::Complex {
                    return Sign::Complex;
                }
                if sa == Sign::Imaginary || sb == Sign::Imaginary {
                    return Sign::Complex;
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
                if let Some(inner) = strip_neg(b) {
                    match (self.dag_path(a, inner), self.dag_path(inner, a)) {
                        (Some(true), _) => return Sign::Pos,
                        (_, Some(true)) => return Sign::Neg,
                        (Some(false), Some(false)) => return Sign::Zero,
                        (Some(false), None) => return Sign::NonNeg,
                        (None, Some(false)) => return Sign::NonPos,
                        _ => {}
                    }
                }
                if let Some(inner) = strip_neg(a) {
                    match (self.dag_path(b, inner), self.dag_path(inner, b)) {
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
                    return negate_sign(sb);
                }
                if sa == Sign::Imaginary && sb == Sign::Imaginary {
                    return Sign::Imaginary;
                }
                if sa == Sign::Complex
                    || sb == Sign::Complex
                    || sa == Sign::Imaginary
                    || sb == Sign::Imaginary
                {
                    return Sign::Complex;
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
                    (Sign::Imaginary, Sign::Imaginary) => Sign::NonPos,
                    (Sign::Imaginary, _) | (_, Sign::Imaginary)
                        if !matches!(sa, Sign::Complex) && !matches!(sb, Sign::Complex) =>
                    {
                        Sign::Imaginary
                    }
                    (Sign::Complex, _) | (_, Sign::Complex) => Sign::Complex,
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
                    (Sign::Imaginary, Sign::Imaginary) => Sign::Unknown,
                    (Sign::Imaginary, _) | (_, Sign::Imaginary)
                        if !matches!(sa, Sign::Complex) && !matches!(sb, Sign::Complex) =>
                    {
                        Sign::Imaginary
                    }
                    (Sign::Complex, _) | (_, Sign::Complex) => Sign::Complex,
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
                        Sign::Imaginary
                    };
                }
                let sb = self.csign_structural(base);
                let se = self.csign_structural(exp);
                if sb == Sign::Imaginary
                    && let Expr::Const(r) = exp.as_ref()
                    && Rat::is_integer(r)
                    && let Some(k) = r.to_integer().to_i64()
                {
                    return match k.rem_euclid(4) {
                        0 => Sign::NonNeg,
                        2 => Sign::NonPos,
                        _ => Sign::Imaginary,
                    };
                }
                if sb == Sign::Complex || se == Sign::Complex || se == Sign::Imaginary {
                    return Sign::Complex;
                }
                if sb == Sign::Zero {
                    return match se {
                        Sign::Pos => Sign::Zero,
                        _ => Sign::Unknown,
                    };
                }
                if let Expr::Var(v) = exp.as_ref()
                    && let Some(props) = self.var_props.get(v)
                {
                    if props.contains(&PropertyKind::Even) {
                        return match sb {
                            Sign::Pos | Sign::Neg | Sign::NonZero => Sign::Pos,
                            Sign::Zero => Sign::Zero,
                            _ => Sign::NonNeg,
                        };
                    }
                    if props.contains(&PropertyKind::Odd) {
                        return sb;
                    }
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
                        if r.denom() == &2.into() && r.numer() % 2 != 0.into() {
                            return Sign::Imaginary;
                        }
                        return Sign::Complex;
                    } else if r.denom() % 2 == 0.into() && r.numer() > &0.into() {
                        return match sb {
                            Sign::Pos => Sign::Pos,
                            Sign::Zero => Sign::Zero,
                            Sign::NonNeg => Sign::NonNeg,
                            Sign::NonZero | Sign::Unknown if csign_mode => Sign::Complex,
                            Sign::NonZero | Sign::Unknown => Sign::NonNeg,
                            _ => Sign::Unknown,
                        };
                    } else if r.denom() % 2 == 0.into() && r.numer() < &0.into() {
                        return match sb {
                            Sign::Pos | Sign::NonNeg => Sign::Pos,
                            Sign::NonZero | Sign::Unknown if csign_mode => Sign::Complex,
                            Sign::NonZero | Sign::Unknown => Sign::Pos,
                            _ => Sign::Unknown,
                        };
                    } else if r.denom() % 2 != 0.into()
                        && matches!(sb, Sign::Pos | Sign::Zero | Sign::NonNeg)
                    {
                        return sb;
                    }
                }
                if sb == Sign::Pos && se != Sign::Complex {
                    return Sign::Pos;
                }
                if se == Sign::Zero && matches!(sb, Sign::Pos | Sign::Neg | Sign::NonZero) {
                    return Sign::Pos;
                }
                if sb == Sign::Neg && se != Sign::Complex && se != Sign::Imaginary {
                    if csign_mode {
                        return Sign::Complex;
                    }
                    return Sign::NonZero;
                }
                if sb == Sign::NonZero
                    && matches!(
                        se,
                        Sign::Pos
                            | Sign::Neg
                            | Sign::NonNeg
                            | Sign::NonPos
                            | Sign::NonZero
                            | Sign::Unknown
                    )
                    && !csign_mode
                {
                    return Sign::NonZero;
                }
                if sb == Sign::NonNeg && matches!(se, Sign::Pos | Sign::NonNeg | Sign::NonZero) {
                    return Sign::NonNeg;
                }
                if sb == Sign::NonNeg && matches!(se, Sign::Neg | Sign::NonPos) && !csign_mode {
                    return Sign::Pos;
                }
                if sb == Sign::NonPos && se == Sign::Zero {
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
                    Sign::Complex | Sign::Imaginary => Sign::Complex,
                    Sign::NonZero | Sign::Unknown => Sign::Pos,
                }
            }
            Expr::Sqrt(inner) => match self.csign_structural_mode(inner, csign_mode) {
                Sign::Pos => Sign::Pos,
                Sign::Zero => Sign::Zero,
                Sign::NonNeg => Sign::NonNeg,
                Sign::Unknown if csign_mode => Sign::Complex,
                Sign::Unknown => Sign::NonNeg,
                Sign::Neg => Sign::Imaginary,
                Sign::Imaginary | Sign::Complex => Sign::Complex,
                _ => Sign::Unknown,
            },
            Expr::Ln(inner) => match self.csign_structural_mode(inner, csign_mode) {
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
                Sign::Neg | Sign::Imaginary | Sign::Complex => Sign::Complex,
                _ if csign_mode => Sign::Complex,
                _ => Sign::Unknown,
            },
            Expr::Asin(inner) => {
                if csign_mode {
                    let in_unit = self.is(inner, Comparison::GreaterThanOrEqual, &Expr::int(-1))
                        == PredicateResult::True
                        && self.is(inner, Comparison::LessThanOrEqual, &Expr::int(1))
                            == PredicateResult::True;
                    if !in_unit {
                        return Sign::Complex;
                    }
                }
                match self.csign_structural_mode(inner, csign_mode) {
                    Sign::Complex | Sign::Imaginary => Sign::Complex,
                    other => other,
                }
            }
            Expr::Acos(inner) => {
                if csign_mode {
                    let in_unit = self.is(inner, Comparison::GreaterThanOrEqual, &Expr::int(-1))
                        == PredicateResult::True
                        && self.is(inner, Comparison::LessThanOrEqual, &Expr::int(1))
                            == PredicateResult::True;
                    if !in_unit {
                        return Sign::Complex;
                    }
                }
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
                    Sign::Complex | Sign::Imaginary => Sign::Complex,
                    other => other,
                }
            }
            Expr::Cosh(inner) => match self.csign_structural(inner) {
                Sign::Complex | Sign::Imaginary => Sign::Complex,
                _ => Sign::Pos,
            },
            Expr::Factorial(inner) => match self.csign_structural(inner) {
                Sign::Pos | Sign::Zero | Sign::NonNeg => Sign::Pos,
                _ => Sign::Unknown,
            },
            #[cfg(feature = "specfn")]
            Expr::SpecialFn(kind, args) => match (kind, args.as_slice()) {
                (
                    crate::specfn::SpecialFnKind::Hstep | crate::specfn::SpecialFnKind::UnitStep,
                    [arg],
                ) => {
                    let s = self.csign_structural(arg);
                    match s {
                        Sign::Pos | Sign::Zero | Sign::NonNeg => Sign::Pos,
                        Sign::Neg => Sign::Zero,
                        Sign::Complex | Sign::Imaginary => Sign::Unknown,
                        _ => Sign::NonNeg,
                    }
                }
                (crate::specfn::SpecialFnKind::Sinc, [arg]) => {
                    let neg_pi = Expr::neg(Expr::pi());
                    let pi = Expr::pi();
                    let gt_npi =
                        self.is(arg, Comparison::GreaterThan, &neg_pi) == PredicateResult::True;
                    let lt_pi = self.is(arg, Comparison::LessThan, &pi) == PredicateResult::True;
                    if gt_npi && lt_pi {
                        return Sign::Pos;
                    }
                    let ge_npi = self.is(arg, Comparison::GreaterThanOrEqual, &neg_pi)
                        == PredicateResult::True;
                    let le_pi =
                        self.is(arg, Comparison::LessThanOrEqual, &pi) == PredicateResult::True;
                    if ge_npi && le_pi {
                        return Sign::NonNeg;
                    }
                    Sign::Unknown
                }
                _ => Sign::Unknown,
            },
            Expr::Call(name, args) if args.len() == 1 => {
                let arg = &args[0];
                if let Some(props) = self.var_props.get(name) {
                    if props.contains(&PropertyKind::Imaginary) {
                        return Sign::Imaginary;
                    }
                    if props.contains(&PropertyKind::Complex) {
                        return Sign::Complex;
                    }
                    if props.contains(&PropertyKind::PosFun) {
                        return Sign::Pos;
                    }
                    if props.contains(&PropertyKind::OddFun) {
                        let sa = self.csign_structural(arg);
                        if sa == Sign::Zero {
                            return Sign::Zero;
                        }
                        if props.contains(&PropertyKind::Increasing) {
                            return sa;
                        }
                        if props.contains(&PropertyKind::Decreasing) {
                            return negate_sign(sa);
                        }
                    }
                }
                match name.as_str() {
                    "acosh" => {
                        if csign_mode
                            && self.is(arg, Comparison::GreaterThanOrEqual, &Expr::int(1))
                                != PredicateResult::True
                        {
                            Sign::Complex
                        } else if self.is(arg, Comparison::Equal, &Expr::int(1))
                            == PredicateResult::True
                        {
                            Sign::Zero
                        } else if self.is(arg, Comparison::GreaterThan, &Expr::int(1))
                            == PredicateResult::True
                        {
                            Sign::Pos
                        } else {
                            Sign::NonNeg
                        }
                    }
                    "atanh" => {
                        if csign_mode
                            && !(self.is(arg, Comparison::GreaterThanOrEqual, &Expr::int(-1))
                                == PredicateResult::True
                                && self.is(arg, Comparison::LessThanOrEqual, &Expr::int(1))
                                    == PredicateResult::True)
                        {
                            Sign::Complex
                        } else {
                            match self.csign_structural_mode(arg, csign_mode) {
                                Sign::Complex | Sign::Imaginary => Sign::Complex,
                                other => other,
                            }
                        }
                    }
                    "asinh" | "signum" => match self.csign_structural_mode(arg, csign_mode) {
                        Sign::Complex | Sign::Imaginary => Sign::Complex,
                        other => other,
                    },
                    "asin" => {
                        if csign_mode
                            && !(self.is(arg, Comparison::GreaterThanOrEqual, &Expr::int(-1))
                                == PredicateResult::True
                                && self.is(arg, Comparison::LessThanOrEqual, &Expr::int(1))
                                    == PredicateResult::True)
                        {
                            Sign::Complex
                        } else {
                            match self.csign_structural_mode(arg, csign_mode) {
                                Sign::Complex | Sign::Imaginary => Sign::Complex,
                                other => other,
                            }
                        }
                    }
                    "acos" => {
                        if csign_mode
                            && !(self.is(arg, Comparison::GreaterThanOrEqual, &Expr::int(-1))
                                == PredicateResult::True
                                && self.is(arg, Comparison::LessThanOrEqual, &Expr::int(1))
                                    == PredicateResult::True)
                        {
                            Sign::Complex
                        } else if self.is(arg, Comparison::Equal, &Expr::int(1))
                            == PredicateResult::True
                        {
                            Sign::Zero
                        } else if self.is(arg, Comparison::LessThan, &Expr::int(1))
                            == PredicateResult::True
                        {
                            Sign::Pos
                        } else {
                            Sign::NonNeg
                        }
                    }
                    "realpart" | "imagpart" => Sign::Unknown,
                    "conjugate" => self.csign_structural(arg),
                    "li" => Sign::Complex,
                    "floor" | "ceiling" => self.eval_interval_sign(expr).unwrap_or(Sign::Unknown),
                    "cabs" => match self.csign_structural(arg) {
                        Sign::Pos | Sign::Neg | Sign::NonZero | Sign::Imaginary | Sign::Complex => {
                            Sign::Pos
                        }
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
