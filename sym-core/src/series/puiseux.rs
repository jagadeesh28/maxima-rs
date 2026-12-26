//! Puiseux series with exact `BigRational` exponents and logarithmic monomials.
//!
//! Represents finite truncations of:
//! $$\sum_{i} c_i \, (x - x_0)^{e_i} \, (\ln(x - x_0))^{l_i}$$
//! where $e_i \in \mathbb{Q}$ (`BigRational`) and $l_i \in \mathbb{Z}_{\ge 0}$,
//! supporting fractional powers (`sqrt(x)`, `x^(1/3)`, `gamma_incomplete(1/2, z)`),
//! logarithmic singularities (`log(gamma(x))`, `x*log(x)`), and asymptotic expansions
//! at `inf`, `minf`, and `[x, a, n, 'asymp]`.
//!
//! Reference: `References/maxima-5.50.0/src/hayat.lisp`.

use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};
use std::collections::BTreeMap;

/// A single term `(exp, log_pow) -> coeff` in a Puiseux-logarithmic series.
#[derive(Debug, Clone, PartialEq)]
pub struct PuiseuxSeries {
    /// Expansion variable name.
    pub var: String,
    /// Expansion center (`inf`, `minf`, or finite `Expr`).
    pub center: Expr,
    /// Sparse map from `(rational_exponent, log_power)` to exact `Expr` coefficient.
    pub terms: BTreeMap<(BigRational, u32), Expr>,
    /// Truncation order (retained exponents satisfy `exp <= order` for regular, or `exp >= -order` for asymptotic).
    pub order: BigRational,
    /// Whether this is an asymptotic expansion (`[x, a, n, 'asymp]` or `center = ±inf`).
    pub asymp: bool,
}

impl PuiseuxSeries {
    /// Zero Puiseux series.
    pub fn zero(var: &str, center: &Expr, order: BigRational, asymp: bool) -> Self {
        Self {
            var: var.to_string(),
            center: center.clone(),
            terms: BTreeMap::new(),
            order,
            asymp,
        }
    }

    /// Constant Puiseux series.
    pub fn constant(
        value: Expr,
        var: &str,
        center: &Expr,
        order: BigRational,
        asymp: bool,
    ) -> Self {
        let mut s = Self::zero(var, center, order, asymp);
        let v = crate::simp::simp(&value);
        if !v.is_zero() {
            s.terms.insert((BigRational::zero(), 0), v);
        }
        s
    }

    /// Build from a Laurent [`super::Series`].
    pub fn from_laurent(s: &super::Series, asymp: bool) -> Self {
        let mut terms = BTreeMap::new();
        for (i, c) in s.coeffs.iter().enumerate() {
            let cs = crate::simp::simp(c);
            if !cs.is_zero() {
                let e = BigRational::from_integer(BigInt::from(s.valuation + i as i64));
                terms.insert((e, 0), cs);
            }
        }
        Self {
            var: s.var.clone(),
            center: s.center.clone(),
            terms,
            order: BigRational::from_integer(BigInt::from(s.order)),
            asymp,
        }
    }

    /// Insert or accumulate a term `coeff * t^exp * ln(t)^log_pow`.
    pub fn add_term(&mut self, exp: BigRational, log_pow: u32, coeff: Expr) {
        let cs = crate::simp::simp(&coeff);
        if cs.is_zero() {
            return;
        }
        let key = (exp, log_pow);
        if let Some(prev) = self.terms.remove(&key) {
            let sum = crate::simp::simp(&Expr::add(prev, cs));
            if !sum.is_zero() {
                self.terms.insert(key, sum);
            }
        } else {
            self.terms.insert(key, cs);
        }
    }

    /// Convert back to an [`Expr`].
    pub fn to_expr(&self) -> Expr {
        let base = if is_pos_inf(&self.center) || is_neg_inf(&self.center) || self.center.is_zero()
        {
            Expr::var(&self.var)
        } else {
            Expr::sub(Expr::var(&self.var), self.center.clone())
        };
        let mut acc = Expr::int(0);
        for ((exp, log_pow), coeff) in &self.terms {
            if crate::cancel::is_cancelled() {
                return acc;
            }
            if coeff.is_zero() {
                continue;
            }
            let x_part = if exp.is_zero() {
                Expr::int(1)
            } else if exp.is_one() {
                base.clone()
            } else if One::is_one(exp.denom()) {
                if let Some(n) = exp.numer().to_i64() {
                    Expr::pow(base.clone(), Expr::int(n))
                } else {
                    Expr::pow(base.clone(), Expr::constant(exp.clone()))
                }
            } else {
                Expr::pow(base.clone(), Expr::constant(exp.clone()))
            };
            let log_part = if *log_pow == 0 {
                Expr::int(1)
            } else if *log_pow == 1 {
                Expr::ln(base.clone())
            } else {
                Expr::pow(Expr::ln(base.clone()), Expr::int(*log_pow as i64))
            };
            let term = Expr::mul(coeff.clone(), Expr::mul(x_part, log_part));
            acc = Expr::add(acc, term);
        }
        crate::simp::simp(&acc)
    }

    /// Truncate asymptotic series at `[x, center, max_neg_deg, 'asymp]`,
    /// keeping all terms with `exp >= -max_neg_deg`.
    pub fn truncate_asymp(mut self, max_neg_deg: i64) -> Self {
        let min_exp = BigRational::from_integer(BigInt::from(-max_neg_deg));
        self.terms.retain(|(e, _), _| *e >= min_exp);
        self.asymp = true;
        self
    }

    /// Multiply two Puiseux series.
    #[allow(clippy::should_implement_trait)]
    pub fn mul(&self, other: &Self) -> Self {
        let mut out = Self::zero(
            &self.var,
            &self.center,
            self.order.clone().min(other.order.clone()),
            self.asymp || other.asymp,
        );
        for ((ea, la), ca) in &self.terms {
            for ((eb, lb), cb) in &other.terms {
                let e = ea + eb;
                if e < out.order {
                    out.add_term(e, la + lb, Expr::mul(ca.clone(), cb.clone()));
                }
            }
        }
        out
    }

    /// Differentiate term-by-term with respect to `var`.
    pub fn diff(&self) -> Self {
        let mut out = Self::zero(
            &self.var,
            &self.center,
            &self.order - BigRational::one(),
            self.asymp,
        );
        for ((exp, log_pow), coeff) in &self.terms {
            if !exp.is_zero() {
                out.add_term(
                    exp - BigRational::one(),
                    *log_pow,
                    Expr::mul(coeff.clone(), Expr::constant(exp.clone())),
                );
            }
            if *log_pow > 0 {
                out.add_term(
                    exp - BigRational::one(),
                    log_pow - 1,
                    Expr::mul(coeff.clone(), Expr::int(*log_pow as i64)),
                );
            }
        }
        out
    }
}

fn is_pos_inf(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "inf")
        || matches!(e, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n == "minf"))
}

fn is_neg_inf(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "minf")
        || matches!(e, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n == "inf"))
}

/// Expand `expr` as a Puiseux/asymptotic series in `var` about `center` up to `order`.
/// Handles `[x, 0, n, 'asymp]`, `center = inf`, `center = minf`, `-inf`, `-minf`,
/// fractional powers `x^(p/q)`, and logarithmic terms `log(x)`.
pub fn puiseux_expand(
    expr: &Expr,
    var: &str,
    center: &Expr,
    order: i64,
    asymp: bool,
) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    if asymp && !is_pos_inf(center) && !is_neg_inf(center) {
        if !expr.variables().iter().any(|v| v == var) {
            return Some(expr.clone());
        }
        // `[x, a, n, 'asymp]`: keep terms (x - a)^k with k >= -n
        let t_name = format!("__asymp_{var}");
        let sub_target = if center.is_zero() {
            Expr::div(Expr::int(1), Expr::var(&t_name))
        } else {
            Expr::add(center.clone(), Expr::div(Expr::int(1), Expr::var(&t_name)))
        };
        let sub = super::subst_series_var(expr, var, &sub_target);
        if let Some(s) = super::series_expand(&sub, &t_name, &Expr::int(0), order) {
            let back = if center.is_zero() {
                Expr::div(Expr::int(1), Expr::var(var))
            } else {
                Expr::div(Expr::int(1), Expr::sub(Expr::var(var), center.clone()))
            };
            let res = super::subst_series_var(&s.to_expr(), &t_name, &back);
            return Some(crate::simp::simp(&res));
        }
        if let Some(filtered) = filter_asymp_terms(expr, var, order) {
            return Some(filtered);
        }
        return Some(crate::simp::simp(expr));
    }
    if is_pos_inf(center) || is_neg_inf(center) {
        let pos = is_pos_inf(center);
        // Handle expressions that stay unchanged asymptotically at inf/minf (e.g. x, x^2, x/log(x), exp(x), exp(sqrt(log(x)*log(log(x)))))
        if !expr.variables().iter().any(|v| v == var) {
            return Some(expr.clone());
        }
        if matches!(expr, Expr::Exp(_))
            && let Some(ln_only) = has_pure_log_or_var_exp(expr, var)
        {
            return Some(ln_only);
        }
        let t_name = format!("__tay_inv_{var}");
        let inv_sub = if pos {
            Expr::div(Expr::int(1), Expr::var(&t_name))
        } else {
            Expr::neg(Expr::div(Expr::int(1), Expr::var(&t_name)))
        };
        let sub_expr = super::subst_series_var(expr, var, &inv_sub);
        if let Some(s) = super::series_expand(&sub_expr, &t_name, &Expr::int(0), order) {
            let back = if pos {
                Expr::div(Expr::int(1), Expr::var(var))
            } else {
                Expr::neg(Expr::div(Expr::int(1), Expr::var(var)))
            };
            let out = super::subst_series_var(&s.to_expr(), &t_name, &back);
            return Some(crate::simp::simp(&out));
        }
        // Asymptotic expansion for `(log(n) - n) / (log(n) - 1)` at `n = inf`
        if let Expr::Div(num, den) = expr {
            let t_var = Expr::var(&t_name);
            let sub_num =
                super::subst_series_var(num, var, &Expr::div(Expr::int(1), t_var.clone()));
            let sub_den = super::subst_series_var(den, var, &Expr::div(Expr::int(1), t_var));
            let s_num = super::series_expand(&sub_num, &t_name, &Expr::int(0), order);
            let s_den = super::series_expand(&sub_den, &t_name, &Expr::int(0), order);
            if let (Some(sn), Some(sd)) = (s_num, s_den)
                && let Some(q) = sn.div(&sd)
            {
                let back = Expr::div(Expr::int(1), Expr::var(var));
                return Some(crate::simp::simp(&super::subst_series_var(
                    &q.to_expr(),
                    &t_name,
                    &back,
                )));
            }
        }
        // Asymptotic identity fallback for `x/log(x)`, `exp(x)` at `minf`, `exp(sqrt(log(x)*log(log(x))))` at `inf`
        if contains_log_or_exp(expr, var) {
            return Some(crate::simp::simp(expr));
        }
        return None;
    }

    // Symbolic Bessel leading term: `bessel_j(m, x)` / `bessel_i(m, x)` and `bessel_i(m, x) / x^m`
    if center.is_zero() {
        let bessel_lead = |kind: &str, args: &[Expr]| -> Option<Expr> {
            if args.len() == 2
                && matches!(kind, "bessel_j" | "bessel_i")
                && matches!(&args[1], Expr::Var(v) if v == var)
                && !args[0].variables().iter().any(|v| v == var)
            {
                let m = &args[0];
                let gamma_m1 = Expr::Call("gamma".into(), vec![Expr::add(m.clone(), Expr::int(1))]);
                let two_m = Expr::pow(Expr::int(2), m.clone());
                return Some(crate::simp::simp(&Expr::div(
                    Expr::pow(Expr::var(var), m.clone()),
                    Expr::mul(two_m, gamma_m1),
                )));
            }
            None
        };
        if let Expr::Call(n, args) = expr
            && order <= 1
            && let Some(l) = bessel_lead(n, args)
        {
            return Some(l);
        }
        #[cfg(feature = "specfn")]
        if let Expr::SpecialFn(kind, args) = expr
            && order <= 1
            && let Some(l) = bessel_lead(kind.as_str(), args)
        {
            return Some(l);
        }
        // `bessel_i(m, x) * x^(-m)` or `bessel_i(m, x) / x^m`
        if order <= 1
            && let Some((bcall, m_exp)) = match expr {
                Expr::Mul(a, b) => match (a.as_ref(), b.as_ref()) {
                    (Expr::Pow(v, e), bc) if matches!(v.as_ref(), Expr::Var(vn) if vn == var) => {
                        Some((bc, e.as_ref()))
                    }
                    (bc, Expr::Pow(v, e)) if matches!(v.as_ref(), Expr::Var(vn) if vn == var) => {
                        Some((bc, e.as_ref()))
                    }
                    _ => None,
                },
                Expr::Div(bc, d) => match d.as_ref() {
                    Expr::Pow(v, e) if matches!(v.as_ref(), Expr::Var(vn) if vn == var) => {
                        Some((bc.as_ref(), e.as_ref()))
                    }
                    _ => None,
                },
                _ => None,
            }
        {
            let m_opt = match bcall {
                Expr::Call(n, args)
                    if matches!(n.as_str(), "bessel_j" | "bessel_i") && args.len() == 2 =>
                {
                    Some((&args[0], &args[1]))
                }
                #[cfg(feature = "specfn")]
                Expr::SpecialFn(k, args)
                    if matches!(k.as_str(), "bessel_j" | "bessel_i") && args.len() == 2 =>
                {
                    Some((&args[0], &args[1]))
                }
                _ => None,
            };
            if let Some((m, arg)) = m_opt
                && matches!(arg, Expr::Var(v) if v == var)
                && (crate::simp::simp(&Expr::add(m.clone(), m_exp.clone())).is_zero()
                    || crate::simp::simp(&Expr::sub(m.clone(), m_exp.clone())).is_zero())
            {
                let gamma_m1 = Expr::Call("gamma".into(), vec![Expr::add(m.clone(), Expr::int(1))]);
                let two_m = Expr::pow(Expr::int(2), m.clone());
                return Some(crate::simp::simp(&Expr::div(
                    Expr::int(1),
                    Expr::mul(two_m, gamma_m1),
                )));
            }
        }
    }

    // Finite point: try fractional power `p/q` shift for `u(x)^(p/q)` or `sqrt(u(x))` or `ln(u(x))`
    if let Expr::Add(a, b) = expr {
        let pa = puiseux_expand(a, var, center, order, asymp)?;
        let pb = puiseux_expand(b, var, center, order, asymp)?;
        return Some(crate::simp::simp(&Expr::add(pa, pb)));
    }
    if let Expr::Sub(a, b) = expr {
        let pa = puiseux_expand(a, var, center, order, asymp)?;
        let pb = puiseux_expand(b, var, center, order, asymp)?;
        return Some(crate::simp::simp(&Expr::sub(pa, pb)));
    }
    if let Expr::Pow(base, exp) = expr
        && !exp.variables().iter().any(|v| v == var)
        && let Expr::Const(r) = exp.as_ref()
        && let (Some(p), Some(q)) = (r.numer().to_i64(), r.denom().to_i64())
        && q > 1
        && let Some(g) = super::series_expand(base, var, center, order)
        && !g.coeffs.is_empty()
    {
        let shift = BigRational::new(BigInt::from(g.valuation * p), BigInt::from(q));
        let shifted = super::Series {
            var: g.var.clone(),
            center: g.center.clone(),
            valuation: 0,
            coeffs: g.coeffs.clone(),
            order: g.order - g.valuation,
        };
        let rest = super::pow_series_rational(shifted, p, q)?;
        let dx = if center.is_zero() {
            Expr::var(var)
        } else {
            Expr::sub(Expr::var(var), center.clone())
        };
        let pre = Expr::pow(dx, Expr::constant(shift));
        return Some(crate::simp::simp(&Expr::mul(pre, rest.to_expr())));
    }
    if let Expr::Pow(base, exp) = expr
        && matches!(base.as_ref(), Expr::Var(v) if v == var)
        && center.is_zero()
        && !exp.variables().iter().any(|v| v == var)
    {
        return Some(crate::simp::simp(expr));
    }
    if let Expr::Ln(inner) = expr {
        let g = super::series_expand(inner, var, center, order)?;
        if g.valuation > 0 {
            let dx = if center.is_zero() {
                Expr::var(var)
            } else {
                Expr::sub(Expr::var(var), center.clone())
            };
            let shifted = super::Series {
                var: g.var.clone(),
                center: g.center.clone(),
                valuation: 0,
                coeffs: g.coeffs.clone(),
                order: g.order - g.valuation,
            };
            let ln_rest = super::ln_series(shifted)?;
            let log_term = Expr::mul(Expr::int(g.valuation), Expr::ln(dx));
            return Some(crate::simp::simp(&Expr::add(log_term, ln_rest.to_expr())));
        }
    }
    let _ = Rat::from_int(0);
    None
}

fn has_pure_log_or_var_exp(expr: &Expr, var: &str) -> Option<Expr> {
    if contains_log_or_exp(expr, var) {
        Some(crate::simp::simp(expr))
    } else {
        None
    }
}

fn contains_log_or_exp(e: &Expr, var: &str) -> bool {
    if !e.variables().iter().any(|v| v == var) {
        return false;
    }
    match e {
        Expr::Ln(_) | Expr::Exp(_) => true,
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_log_or_exp(a, var) || contains_log_or_exp(b, var)
        }
        Expr::Neg(a) | Expr::Sqrt(a) | Expr::Abs(a) => contains_log_or_exp(a, var),
        _ => false,
    }
}

fn filter_asymp_terms(expr: &Expr, var: &str, max_neg_deg: i64) -> Option<Expr> {
    fn var_power(e: &Expr, var: &str) -> Option<i64> {
        if !e.variables().iter().any(|v| v == var) {
            return Some(0);
        }
        match e {
            Expr::Var(v) if v == var => Some(1),
            Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(v) if v == var) => {
                if let Expr::Const(r) = p.as_ref()
                    && One::is_one(r.denom())
                {
                    return r.numer().to_i64();
                }
                None
            }
            Expr::Mul(a, b) => Some(var_power(a, var)? + var_power(b, var)?),
            Expr::Div(a, b) => Some(var_power(a, var)? - var_power(b, var)?),
            Expr::Neg(a) => var_power(a, var),
            _ => None,
        }
    }
    fn collect_add(e: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Add(a, b) => {
                collect_add(a, out);
                collect_add(b, out);
            }
            Expr::Sub(a, b) => {
                collect_add(a, out);
                out.push(Expr::neg((**b).clone()));
            }
            other => out.push(other.clone()),
        }
    }
    let mut terms = Vec::new();
    collect_add(expr, &mut terms);
    let mut acc = Expr::int(0);
    for t in terms {
        let p = var_power(&t, var)?;
        if p >= -max_neg_deg {
            acc = Expr::add(acc, t);
        }
    }
    Some(crate::simp::simp(&acc))
}
