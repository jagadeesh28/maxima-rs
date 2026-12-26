//! Truncated Laurent, Puiseux, Padé, and closed-form power series arithmetic.
//!
//! A [`Series`] represents `Σ c_k (x - center)^(valuation + k)` truncated to
//! exponents below `order`. Negative valuations model poles (Laurent series).
//! Coefficients are exact [`Expr`] values, so elementary-function expansions stay
//! exact (rationals, `π`, etc.).

pub mod pade;
pub mod powerseries;
pub mod puiseux;

pub use pade::{pade, pade_expr};
pub use powerseries::powerseries;
pub use puiseux::{PuiseuxSeries, puiseux_expand};

use crate::expr::Expr;
use crate::rational::Rat;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

/// A truncated Laurent (or Taylor) series about `center`.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    /// Expansion variable name.
    pub var: String,
    /// Expansion center (as an [`Expr`]).
    pub center: Expr,
    /// Lowest exponent retained (may be negative).
    pub valuation: i64,
    /// Coefficient of exponent `valuation + index`.
    pub coeffs: Vec<Expr>,
    /// Truncation order: exponents kept are `< order`.
    pub order: i64,
}

/// Fold constant-only arithmetic and algebraic zero/one identities so coefficient cancellation works.
fn fold(e: Expr) -> Expr {
    match e {
        Expr::Neg(a) => {
            let a = fold(*a);
            match a {
                Expr::Const(r) => Expr::constant(-r),
                Expr::Neg(inner) => *inner,
                other => Expr::Neg(Box::new(other)),
            }
        }
        Expr::Add(a, b) => {
            let a = fold(*a);
            let b = fold(*b);
            if a.is_zero() {
                return b;
            }
            if b.is_zero() {
                return a;
            }
            if let Expr::Neg(inner) = &b
                && **inner == a
            {
                return Expr::int(0);
            }
            if let Expr::Neg(inner) = &a
                && **inner == b
            {
                return Expr::int(0);
            }
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x + y),
                _ => Expr::Add(Box::new(a), Box::new(b)),
            }
        }
        Expr::Sub(a, b) => {
            let a = fold(*a);
            let b = fold(*b);
            if b.is_zero() {
                return a;
            }
            if a.is_zero() {
                return fold(Expr::Neg(Box::new(b)));
            }
            if a == b {
                return Expr::int(0);
            }
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x - y),
                _ => Expr::Sub(Box::new(a), Box::new(b)),
            }
        }
        Expr::Mul(a, b) => {
            let a = fold(*a);
            let b = fold(*b);
            if a.is_zero() || b.is_zero() {
                return Expr::int(0);
            }
            if a.is_one() {
                return b;
            }
            if b.is_one() {
                return a;
            }
            if matches!(&a, Expr::Const(r) if *r == Rat::from_int(-1)) {
                return fold(Expr::Neg(Box::new(b)));
            }
            if matches!(&b, Expr::Const(r) if *r == Rat::from_int(-1)) {
                return fold(Expr::Neg(Box::new(a)));
            }
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) => Expr::constant(x * y),
                _ => Expr::Mul(Box::new(a), Box::new(b)),
            }
        }
        Expr::Div(a, b) => {
            let a = fold(*a);
            let b = fold(*b);
            if a.is_zero() && !b.is_zero() {
                return Expr::int(0);
            }
            if b.is_one() {
                return a;
            }
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) if !y.is_zero() => Expr::constant(x / y),
                _ => Expr::Div(Box::new(a), Box::new(b)),
            }
        }
        Expr::Pow(a, b) => {
            let a = fold(*a);
            let b = fold(*b);
            if b.is_zero() && !a.is_zero() {
                return Expr::int(1);
            }
            if b.is_one() {
                return a;
            }
            if a.is_one() {
                return Expr::int(1);
            }
            match (&a, &b) {
                (Expr::Const(x), Expr::Const(y)) if Rat::is_integer(y) => {
                    if let Some(res) = Rat::pow_int(x, y) {
                        return Expr::constant(res);
                    }
                    Expr::Pow(Box::new(a), Box::new(b))
                }
                _ => Expr::Pow(Box::new(a), Box::new(b)),
            }
        }
        other => other,
    }
}

const MAX_SERIES_COEFF_NODES: usize = 2_048;

impl Series {
    /// Trim leading/trailing zero coefficients, adjusting the valuation.
    fn normalized(mut self) -> Series {
        if crate::cancel::is_cancelled() {
            return self;
        }
        self.coeffs = std::mem::take(&mut self.coeffs)
            .into_iter()
            .map(|c| {
                let f = fold(c);
                if f.node_count() > 128 {
                    crate::simp::simp(&f)
                } else {
                    f
                }
            })
            .collect();
        while !self.coeffs.is_empty() && self.coeffs[0].is_zero() {
            self.coeffs.remove(0);
            self.valuation += 1;
        }
        while self.coeffs.last().map(|c| c.is_zero()).unwrap_or(false) {
            self.coeffs.pop();
        }
        self
    }

    /// The zero series.
    pub fn zero(var: &str, center: &Expr, order: i64) -> Series {
        Series {
            var: var.to_string(),
            center: center.clone(),
            valuation: 0,
            coeffs: Vec::new(),
            order,
        }
    }

    /// A constant series.
    pub fn constant(value: Expr, var: &str, center: &Expr, order: i64) -> Series {
        Series {
            var: var.to_string(),
            center: center.clone(),
            valuation: 0,
            coeffs: vec![value],
            order,
        }
        .normalized()
    }

    /// The coefficient of `x^exp` (zero if outside the retained range).
    pub fn coeff_at(&self, exp: i64) -> Expr {
        if exp >= self.valuation && exp < self.order {
            let idx = (exp - self.valuation) as usize;
            self.coeffs
                .get(idx)
                .cloned()
                .unwrap_or_else(|| Expr::int(0))
        } else {
            Expr::int(0)
        }
    }

    /// The constant term, or `None` if the series has a pole at the center.
    pub fn constant_term(&self) -> Option<Expr> {
        if self.valuation > 0 {
            Some(Expr::int(0))
        } else if self.valuation == 0 {
            Some(self.coeff_at(0))
        } else {
            None
        }
    }

    /// Multiply every coefficient by `k`.
    pub fn scale(&self, k: &Expr) -> Series {
        Series {
            var: self.var.clone(),
            center: self.center.clone(),
            valuation: self.valuation,
            coeffs: self
                .coeffs
                .iter()
                .map(|c| Expr::mul(c.clone(), k.clone()))
                .collect(),
            order: self.order,
        }
        .normalized()
    }

    /// Convert back into an [`Expr`].
    pub fn to_expr(&self) -> Expr {
        let base = if self.center.is_zero() {
            Expr::var(&self.var)
        } else {
            Expr::sub(Expr::var(&self.var), self.center.clone())
        };
        let mut acc = Expr::int(0);
        for (i, c) in self.coeffs.iter().enumerate() {
            if crate::cancel::is_cancelled() {
                return acc;
            }
            if c.is_zero() {
                continue;
            }
            let e = self.valuation + i as i64;
            let xpow = if e == 0 {
                Expr::int(1)
            } else {
                Expr::pow(base.clone(), Expr::int(e))
            };
            acc = Expr::add(acc, Expr::mul(c.clone(), xpow));
        }
        acc
    }

    /// Series addition.
    #[allow(clippy::should_implement_trait)]
    pub fn add(&self, other: &Series) -> Series {
        let order = self.order.min(other.order);
        let v = self.valuation.min(other.valuation);
        let n = (order - v).max(0) as usize;
        let mut coeffs = Vec::with_capacity(n);
        for k in 0..n {
            let e = v + k as i64;
            coeffs.push(Expr::add(self.coeff_at(e), other.coeff_at(e)));
        }
        Series {
            var: self.var.clone(),
            center: self.center.clone(),
            valuation: v,
            coeffs,
            order,
        }
        .normalized()
    }

    /// Series subtraction.
    #[allow(clippy::should_implement_trait)]
    pub fn sub(&self, other: &Series) -> Series {
        self.add(&other.neg())
    }

    /// Series negation.
    #[allow(clippy::should_implement_trait)]
    pub fn neg(&self) -> Series {
        Series {
            var: self.var.clone(),
            center: self.center.clone(),
            valuation: self.valuation,
            coeffs: self.coeffs.iter().map(|c| Expr::neg(c.clone())).collect(),
            order: self.order,
        }
        .normalized()
    }

    /// Series multiplication (truncated convolution).
    ///
    /// Valid truncation order is `min(order_a + val_b, order_b + val_a)`.
    #[allow(clippy::should_implement_trait)]
    pub fn mul(&self, other: &Series) -> Series {
        if self.coeffs.is_empty() || other.coeffs.is_empty() {
            return Series::zero(&self.var, &self.center, self.order.min(other.order));
        }
        let order = (self.order + other.valuation).min(other.order + self.valuation);
        let v = self.valuation + other.valuation;
        let n = (order - v).max(0) as usize;
        let mut coeffs = vec![Expr::int(0); n];
        for i in 0..self.coeffs.len() {
            if crate::cancel::is_cancelled() {
                return Series::zero(&self.var, &self.center, order);
            }
            let ea = self.valuation + i as i64;
            for j in 0..other.coeffs.len() {
                let eb = other.valuation + j as i64;
                let e = ea + eb;
                if e >= v && e < order {
                    let idx = (e - v) as usize;
                    coeffs[idx] = Expr::add(
                        coeffs[idx].clone(),
                        Expr::mul(self.coeffs[i].clone(), other.coeffs[j].clone()),
                    );
                }
            }
        }
        Series {
            var: self.var.clone(),
            center: self.center.clone(),
            valuation: v,
            coeffs,
            order,
        }
        .normalized()
    }

    /// Multiplicative inverse, if the leading coefficient is non-zero.
    ///
    /// For `f = c_0 x^v + ... + O(x^order)`, `1/f = x^{-v}/c_0 + ... + O(x^{order - 2*v})`.
    pub fn inv(&self) -> Option<Series> {
        if self.coeffs.is_empty() {
            return None;
        }
        let c0 = self.coeff_at(self.valuation);
        if c0.is_zero() {
            return None;
        }
        let v = self.valuation;
        let new_v = -v;
        let new_order = self.order - 2 * v;
        let n = (new_order - new_v).max(0) as usize;
        if n == 0 {
            return Some(Series {
                var: self.var.clone(),
                center: self.center.clone(),
                valuation: new_v,
                coeffs: Vec::new(),
                order: new_order,
            });
        }
        let mut d = vec![Expr::int(0); n];
        d[0] = Expr::div(Expr::int(1), c0.clone());
        for k in 1..n {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let mut sum = Expr::int(0);
            for j in 1..=k {
                sum = Expr::add(
                    sum,
                    Expr::mul(self.coeff_at(v + j as i64), d[k - j].clone()),
                );
            }
            d[k] = fold(Expr::neg(Expr::mul(
                Expr::div(Expr::int(1), c0.clone()),
                sum,
            )));
            if d[k].node_count() > 256 {
                d[k] = crate::simp::simp(&d[k]);
            }
            if d[k].node_count() > MAX_SERIES_COEFF_NODES {
                return None;
            }
        }
        Some(
            Series {
                var: self.var.clone(),
                center: self.center.clone(),
                valuation: new_v,
                coeffs: d,
                order: new_order,
            }
            .normalized(),
        )
    }

    /// Series division.
    #[allow(clippy::should_implement_trait)]
    pub fn div(&self, other: &Series) -> Option<Series> {
        Some(self.mul(&other.inv()?))
    }

    /// Integer power of a series.
    pub fn pow_int(&self, n: i64) -> Option<Series> {
        if n == 0 {
            return Some(Series::constant(
                Expr::int(1),
                &self.var,
                &self.center,
                self.order,
            ));
        }
        if n < 0 {
            return self.inv()?.pow_int(-n);
        }
        let mut result = Series::constant(Expr::int(1), &self.var, &self.center, self.order);
        let mut base = self.clone();
        let mut e = n as u64;
        while e > 0 {
            if crate::cancel::is_cancelled() {
                return None;
            }
            if e & 1 == 1 {
                result = result.mul(&base);
            }
            e >>= 1;
            if e > 0 {
                base = base.mul(&base);
            }
        }
        Some(result)
    }

    /// Term-by-term derivative with respect to `var`.
    ///
    /// Differentiating a series truncated at `O(x^order)` yields truncation `O(x^(order - 1))`.
    pub fn diff(&self) -> Series {
        let new_v = self.valuation - 1;
        let order = self.order - 1;
        let n = (order - new_v).max(0) as usize;
        let mut coeffs = vec![Expr::int(0); n];
        for i in 0..self.coeffs.len() {
            let e = self.valuation + i as i64;
            let de = e - 1;
            if de >= new_v && de < order {
                let idx = (de - new_v) as usize;
                coeffs[idx] = Expr::add(
                    coeffs[idx].clone(),
                    Expr::mul(self.coeffs[i].clone(), Expr::int(e)),
                );
            }
        }
        Series {
            var: self.var.clone(),
            center: self.center.clone(),
            valuation: new_v,
            coeffs,
            order,
        }
        .normalized()
    }

    /// Compose `self(g(x))`, requiring `g` to vanish at the center (`valuation ≥ 1`).
    pub fn compose(&self, g: &Series) -> Option<Series> {
        if self.valuation < 0 || g.valuation < 1 {
            return None;
        }
        let order = self.order.min(g.order);
        let mut acc = Series::zero(&self.var, &self.center, order);
        for (i, c) in self.coeffs.iter().enumerate() {
            if crate::cancel::is_cancelled() {
                return None;
            }
            if c.is_zero() {
                continue;
            }
            let e = self.valuation + i as i64;
            if e < 0 {
                continue;
            }
            let gp = g.pow_int(e)?;
            acc = acc.add(&gp.scale(c));
        }
        Some(acc.normalized())
    }
}

/// Expand `expr` as a truncated Laurent/Taylor series about `center`, retaining powers
/// up to and including degree `order` (truncation cutoff `order + 1`).
pub fn series_expand(expr: &Expr, var: &str, center: &Expr, order: i64) -> Option<Series> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    expand(expr, var, center, order + 1)
}

/// Convenience wrapper: expand a series and convert it back into an [`Expr`].
///
/// Supports Puiseux (`sqrt(x)`) and logarithmic (`ln(x)`) terms at `center = 0`
/// when `series_expand` cannot represent non-integer or logarithmic valuations directly.
pub fn taylor(expr: &Expr, var: &str, center: &Expr, order: i64) -> Option<Expr> {
    let is_inf_center = matches!(center, Expr::Var(n) if n == "inf")
        || matches!(center, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n == "minf"));
    let is_minf_center = matches!(center, Expr::Var(n) if n == "minf")
        || matches!(center, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n == "inf"));
    if is_inf_center || is_minf_center {
        return puiseux::puiseux_expand(expr, var, center, order, true);
    }
    if let Some(s) = series_expand(expr, var, center, order) {
        return Some(s.to_expr());
    }
    if let Some(p) = puiseux::puiseux_expand(expr, var, center, order, false) {
        return Some(p);
    }
    if center.is_zero() {
        match expr {
            Expr::Ln(inner) => {
                let g = series_expand(inner, var, center, order)?;
                if g.valuation > 0 {
                    let c0 = g.coeff_at(g.valuation);
                    let shifted = Series {
                        var: g.var.clone(),
                        center: g.center.clone(),
                        valuation: 0,
                        coeffs: g.coeffs.clone(),
                        order: g.order - g.valuation,
                    };
                    let ln_shifted = ln_series(shifted)?;
                    let log_term = Expr::mul(Expr::int(g.valuation), Expr::ln(Expr::var(var)));
                    let mut out = Expr::add(log_term, ln_shifted.to_expr());
                    if !c0.is_one() {
                        // ln_shifted already includes const_ln(c0)
                    }
                    out = fold(out);
                    return Some(out);
                }
            }
            Expr::Sqrt(inner) => {
                let g = series_expand(inner, var, center, order)?;
                if g.valuation % 2 != 0 {
                    let shifted = Series {
                        var: g.var.clone(),
                        center: g.center.clone(),
                        valuation: 0,
                        coeffs: g.coeffs.clone(),
                        order: g.order - g.valuation,
                    };
                    let root_shifted = pow_series_rational(shifted, 1, 2)?;
                    let k = (g.valuation - 1).div_euclid(2);
                    let puiseux = if k == 0 {
                        Expr::sqrt(Expr::var(var))
                    } else {
                        Expr::mul(
                            Expr::pow(Expr::var(var), Expr::int(k)),
                            Expr::sqrt(Expr::var(var)),
                        )
                    };
                    return Some(fold(Expr::mul(puiseux, root_shifted.to_expr())));
                }
            }
            Expr::Pow(inner, exp) => {
                if let Some(r) = const_rat(exp)
                    && let (Some(p), Some(q)) = (r.numer().to_i64(), r.denom().to_i64())
                    && q > 1
                {
                    let g = series_expand(inner, var, center, order)?;
                    if (g.valuation * p) % q != 0 {
                        let shifted = Series {
                            var: g.var.clone(),
                            center: g.center.clone(),
                            valuation: 0,
                            coeffs: g.coeffs.clone(),
                            order: g.order - g.valuation,
                        };
                        let root_shifted = pow_series_rational(shifted, p, q)?;
                        let puiseux = Expr::pow(
                            Expr::var(var),
                            Expr::constant(BigRational::new((g.valuation * p).into(), q.into())),
                        );
                        return Some(fold(Expr::mul(puiseux, root_shifted.to_expr())));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

pub(crate) fn subst_series_var(expr: &Expr, var: &str, val: &Expr) -> Expr {
    if let Expr::Var(name) = expr
        && name == var
    {
        return val.clone();
    }
    match expr {
        Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E => expr.clone(),
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => expr.clone(),
        #[cfg(feature = "complex")]
        Expr::I => Expr::I,
        Expr::Neg(a) => Expr::neg(subst_series_var(a, var, val)),
        Expr::Add(a, b) => Expr::add(subst_series_var(a, var, val), subst_series_var(b, var, val)),
        Expr::Sub(a, b) => Expr::sub(subst_series_var(a, var, val), subst_series_var(b, var, val)),
        Expr::Mul(a, b) => Expr::mul(subst_series_var(a, var, val), subst_series_var(b, var, val)),
        Expr::Div(a, b) => Expr::div(subst_series_var(a, var, val), subst_series_var(b, var, val)),
        Expr::Pow(a, b) => Expr::pow(subst_series_var(a, var, val), subst_series_var(b, var, val)),
        Expr::Sin(a) => Expr::sin(subst_series_var(a, var, val)),
        Expr::Cos(a) => Expr::cos(subst_series_var(a, var, val)),
        Expr::Tan(a) => Expr::tan(subst_series_var(a, var, val)),
        Expr::Exp(a) => Expr::exp(subst_series_var(a, var, val)),
        Expr::Ln(a) => Expr::ln(subst_series_var(a, var, val)),
        Expr::Sqrt(a) => Expr::sqrt(subst_series_var(a, var, val)),
        Expr::Sinh(a) => Expr::sinh(subst_series_var(a, var, val)),
        Expr::Cosh(a) => Expr::cosh(subst_series_var(a, var, val)),
        Expr::Tanh(a) => Expr::tanh(subst_series_var(a, var, val)),
        Expr::Asin(a) => Expr::asin(subst_series_var(a, var, val)),
        Expr::Acos(a) => Expr::acos(subst_series_var(a, var, val)),
        Expr::Atan(a) => Expr::atan(subst_series_var(a, var, val)),
        Expr::Abs(a) => Expr::abs(subst_series_var(a, var, val)),
        Expr::Atan2(a, b) => {
            Expr::atan2(subst_series_var(a, var, val), subst_series_var(b, var, val))
        }
        Expr::Factorial(a) => Expr::factorial(subst_series_var(a, var, val)),
        Expr::Tensor(name, idx) => Expr::Tensor(name.clone(), idx.clone()),
        Expr::Derivative(a, b) => {
            Expr::derivative(subst_series_var(a, var, val), subst_series_var(b, var, val))
        }
        Expr::Integral(a, b) => {
            Expr::integral(subst_series_var(a, var, val), subst_series_var(b, var, val))
        }
        Expr::Sum(a, b, c, d) => Expr::sum(
            subst_series_var(a, var, val),
            subst_series_var(b, var, val),
            subst_series_var(c, var, val),
            subst_series_var(d, var, val),
        ),
        Expr::Matrix(rows) => Expr::matrix(
            rows.iter()
                .map(|row| row.iter().map(|e| subst_series_var(e, var, val)).collect())
                .collect(),
        ),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => Expr::special_fn(
            *kind,
            args.iter().map(|e| subst_series_var(e, var, val)).collect(),
        ),
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|e| subst_series_var(e, var, val)).collect(),
        ),
    }
}

fn const_rat(e: &Expr) -> Option<BigRational> {
    match e {
        Expr::Const(r) => Some(r.clone()),
        _ => None,
    }
}

fn factorial_expr(k: i64) -> Expr {
    let mut acc = BigRational::one();
    for i in 2..=k {
        acc *= Rat::from_int(i);
    }
    Expr::constant(acc)
}

fn sin_kernel(var: &str, center: &Expr, order: i64) -> Series {
    let n = order.max(0) as usize;
    let mut coeffs = vec![Expr::int(0); n];
    let mut k = 0i64;
    while 2 * k + 1 < order {
        let e = (2 * k + 1) as usize;
        let sign = if k % 2 == 0 { 1 } else { -1 };
        coeffs[e] = Expr::div(Expr::int(sign), factorial_expr(2 * k + 1));
        k += 1;
    }
    Series {
        var: var.to_string(),
        center: center.clone(),
        valuation: 0,
        coeffs,
        order,
    }
    .normalized()
}

fn cos_kernel(var: &str, center: &Expr, order: i64) -> Series {
    let n = order.max(0) as usize;
    let mut coeffs = vec![Expr::int(0); n];
    let mut k = 0i64;
    while 2 * k < order {
        let e = (2 * k) as usize;
        let sign = if k % 2 == 0 { 1 } else { -1 };
        coeffs[e] = Expr::div(Expr::int(sign), factorial_expr(2 * k));
        k += 1;
    }
    Series {
        var: var.to_string(),
        center: center.clone(),
        valuation: 0,
        coeffs,
        order,
    }
    .normalized()
}

fn exp_kernel(var: &str, center: &Expr, order: i64) -> Series {
    let n = order.max(0) as usize;
    let mut coeffs = vec![Expr::int(0); n];
    for (idx, slot) in coeffs.iter_mut().enumerate() {
        *slot = Expr::div(Expr::int(1), factorial_expr(idx as i64));
    }
    Series {
        var: var.to_string(),
        center: center.clone(),
        valuation: 0,
        coeffs,
        order,
    }
    .normalized()
}

fn ln1p_kernel(var: &str, center: &Expr, order: i64) -> Series {
    let n = order.max(0) as usize;
    let mut coeffs = vec![Expr::int(0); n];
    for (idx, slot) in coeffs.iter_mut().enumerate() {
        if idx == 0 {
            continue;
        }
        let e = idx as i64;
        let sign = if e % 2 == 1 { 1 } else { -1 };
        *slot = Expr::frac(sign, e);
    }
    Series {
        var: var.to_string(),
        center: center.clone(),
        valuation: 0,
        coeffs,
        order,
    }
    .normalized()
}

/// Check if `e` is a rational multiple of `pi`, returning `Some(k)` where `e = k * pi`.
fn pi_multiple(e: &Expr) -> Option<BigRational> {
    match e {
        Expr::Pi => Some(BigRational::one()),
        Expr::Neg(a) => pi_multiple(a).map(|k| -k),
        Expr::Mul(a, b) => {
            if let Some(k) = pi_multiple(a)
                && let Some(r) = const_rat(b)
            {
                return Some(k * r);
            }
            if let Some(k) = pi_multiple(b)
                && let Some(r) = const_rat(a)
            {
                return Some(k * r);
            }
            None
        }
        Expr::Div(a, b) => {
            let k = pi_multiple(a)?;
            let r = const_rat(b)?;
            if r.is_zero() { None } else { Some(k / r) }
        }
        _ => None,
    }
}

fn const_sin(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_zero() {
        return Expr::int(0);
    }
    if let Some(k) = pi_multiple(&c) {
        // Reduce k modulo 2
        let two = Rat::from_int(2);
        let q = (&k / &two).floor();
        let rem = k - q * &two;
        if rem.is_zero() || rem == Rat::from_int(1) {
            return Expr::int(0);
        }
        if rem == Rat::from_pair(1, 2) {
            return Expr::int(1);
        }
        if rem == Rat::from_pair(3, 2) {
            return Expr::int(-1);
        }
        if rem == Rat::from_pair(1, 6) || rem == Rat::from_pair(5, 6) {
            return Expr::frac(1, 2);
        }
        if rem == Rat::from_pair(7, 6) || rem == Rat::from_pair(11, 6) {
            return Expr::frac(-1, 2);
        }
        if rem == Rat::from_pair(1, 4) || rem == Rat::from_pair(3, 4) {
            return Expr::div(Expr::sqrt(Expr::int(2)), Expr::int(2));
        }
        if rem == Rat::from_pair(5, 4) || rem == Rat::from_pair(7, 4) {
            return Expr::neg(Expr::div(Expr::sqrt(Expr::int(2)), Expr::int(2)));
        }
        if rem == Rat::from_pair(1, 3) || rem == Rat::from_pair(2, 3) {
            return Expr::div(Expr::sqrt(Expr::int(3)), Expr::int(2));
        }
        if rem == Rat::from_pair(4, 3) || rem == Rat::from_pair(5, 3) {
            return Expr::neg(Expr::div(Expr::sqrt(Expr::int(3)), Expr::int(2)));
        }
    }
    Expr::sin(c)
}

fn const_cos(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_zero() {
        return Expr::int(1);
    }
    if let Some(k) = pi_multiple(&c) {
        let two = Rat::from_int(2);
        let q = (&k / &two).floor();
        let rem = k - q * &two;
        if rem.is_zero() {
            return Expr::int(1);
        }
        if rem == Rat::from_int(1) {
            return Expr::int(-1);
        }
        if rem == Rat::from_pair(1, 2) || rem == Rat::from_pair(3, 2) {
            return Expr::int(0);
        }
        if rem == Rat::from_pair(1, 3) || rem == Rat::from_pair(5, 3) {
            return Expr::frac(1, 2);
        }
        if rem == Rat::from_pair(2, 3) || rem == Rat::from_pair(4, 3) {
            return Expr::frac(-1, 2);
        }
        if rem == Rat::from_pair(1, 4) || rem == Rat::from_pair(7, 4) {
            return Expr::div(Expr::sqrt(Expr::int(2)), Expr::int(2));
        }
        if rem == Rat::from_pair(3, 4) || rem == Rat::from_pair(5, 4) {
            return Expr::neg(Expr::div(Expr::sqrt(Expr::int(2)), Expr::int(2)));
        }
        if rem == Rat::from_pair(1, 6) || rem == Rat::from_pair(11, 6) {
            return Expr::div(Expr::sqrt(Expr::int(3)), Expr::int(2));
        }
        if rem == Rat::from_pair(5, 6) || rem == Rat::from_pair(7, 6) {
            return Expr::neg(Expr::div(Expr::sqrt(Expr::int(3)), Expr::int(2)));
        }
    }
    Expr::cos(c)
}

fn const_exp(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_zero() {
        Expr::int(1)
    } else if c.is_one() {
        Expr::e()
    } else if let Expr::Ln(inner) = c {
        *inner
    } else {
        Expr::exp(c)
    }
}

fn const_ln(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_one() {
        Expr::int(0)
    } else if matches!(c, Expr::E) {
        Expr::int(1)
    } else {
        Expr::ln(c)
    }
}

fn const_sinh(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_zero() {
        Expr::int(0)
    } else {
        Expr::sinh(c)
    }
}

fn const_cosh(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_zero() {
        Expr::int(1)
    } else {
        Expr::cosh(c)
    }
}

fn const_asin(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_zero() {
        Expr::int(0)
    } else if c.is_one() {
        Expr::div(Expr::pi(), Expr::int(2))
    } else if matches!(&c, Expr::Const(r) if *r == Rat::from_int(-1)) {
        Expr::neg(Expr::div(Expr::pi(), Expr::int(2)))
    } else {
        Expr::asin(c)
    }
}

fn const_acos(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_one() {
        Expr::int(0)
    } else if c.is_zero() {
        Expr::div(Expr::pi(), Expr::int(2))
    } else if matches!(&c, Expr::Const(r) if *r == Rat::from_int(-1)) {
        Expr::pi()
    } else {
        Expr::acos(c)
    }
}

fn const_atan(c: &Expr) -> Expr {
    let c = fold(c.clone());
    if c.is_zero() {
        Expr::int(0)
    } else if c.is_one() {
        Expr::div(Expr::pi(), Expr::int(4))
    } else if matches!(&c, Expr::Const(r) if *r == Rat::from_int(-1)) {
        Expr::neg(Expr::div(Expr::pi(), Expr::int(4)))
    } else {
        Expr::atan(c)
    }
}

fn const_pow(base: &Expr, exp: &Expr) -> Expr {
    let base = fold(base.clone());
    let exp = fold(exp.clone());
    if exp.is_zero() && !base.is_zero() {
        return Expr::int(1);
    }
    if exp.is_one() {
        return base;
    }
    if base.is_one() {
        return Expr::int(1);
    }
    if let (Expr::Const(b), Expr::Const(e)) = (&base, &exp)
        && *e == Rat::from_pair(1, 2)
        && *b >= BigRational::zero()
    {
        let num_sqrt = b.numer().sqrt();
        let den_sqrt = b.denom().sqrt();
        if &num_sqrt * &num_sqrt == *b.numer() && &den_sqrt * &den_sqrt == *b.denom() {
            return Expr::constant(BigRational::new(num_sqrt, den_sqrt));
        }
    }
    Expr::pow(base, exp)
}

fn sin_series(g: Series) -> Option<Series> {
    if g.valuation < 0 {
        return None;
    }
    let var = g.var.clone();
    let center = g.center.clone();
    let order = g.order;
    let c = g.constant_term()?;
    let h = g.sub(&Series::constant(c.clone(), &var, &center, order));
    let (sinh, cosh) = if h.coeffs.is_empty() {
        (
            Series::zero(&var, &center, order),
            Series::constant(Expr::int(1), &var, &center, order),
        )
    } else {
        (
            sin_kernel(&var, &center, order).compose(&h)?,
            cos_kernel(&var, &center, order).compose(&h)?,
        )
    };
    Some(cosh.scale(&const_sin(&c)).add(&sinh.scale(&const_cos(&c))))
}

fn cos_series(g: Series) -> Option<Series> {
    if g.valuation < 0 {
        return None;
    }
    let var = g.var.clone();
    let center = g.center.clone();
    let order = g.order;
    let c = g.constant_term()?;
    let h = g.sub(&Series::constant(c.clone(), &var, &center, order));
    let (sinh, cosh) = if h.coeffs.is_empty() {
        (
            Series::zero(&var, &center, order),
            Series::constant(Expr::int(1), &var, &center, order),
        )
    } else {
        (
            sin_kernel(&var, &center, order).compose(&h)?,
            cos_kernel(&var, &center, order).compose(&h)?,
        )
    };
    Some(cosh.scale(&const_cos(&c)).sub(&sinh.scale(&const_sin(&c))))
}

fn exp_series(g: Series) -> Option<Series> {
    if g.valuation < 0 {
        return None;
    }
    let var = g.var.clone();
    let center = g.center.clone();
    let order = g.order;
    let c = g.constant_term()?;
    let h = g.sub(&Series::constant(c.clone(), &var, &center, order));
    let exph = if h.coeffs.is_empty() {
        Series::constant(Expr::int(1), &var, &center, order)
    } else {
        exp_kernel(&var, &center, order).compose(&h)?
    };
    let ec = const_exp(&c);
    Some(exph.scale(&ec))
}

pub(crate) fn ln_series(g: Series) -> Option<Series> {
    if g.valuation < 0 {
        return None;
    }
    let var = g.var.clone();
    let center = g.center.clone();
    let order = g.order;
    let c = g.constant_term()?;
    if c.is_zero() {
        return None;
    }
    let h = g.sub(&Series::constant(c.clone(), &var, &center, order));
    let ln1ph = if h.coeffs.is_empty() {
        Series::zero(&var, &center, order)
    } else {
        let hc = h.scale(&Expr::div(Expr::int(1), c.clone()));
        ln1p_kernel(&var, &center, order).compose(&hc)?
    };
    let lnc = const_ln(&c);
    Some(ln1ph.add(&Series::constant(lnc, &var, &center, order)))
}

fn sinh_series(g: Series) -> Option<Series> {
    if g.valuation < 0 {
        return None;
    }
    let var = g.var.clone();
    let center = g.center.clone();
    let order = g.order;
    let c = g.constant_term()?;
    let h = g.sub(&Series::constant(c.clone(), &var, &center, order));
    let (sh, ch) = if h.coeffs.is_empty() {
        (
            Series::zero(&var, &center, order),
            Series::constant(Expr::int(1), &var, &center, order),
        )
    } else {
        let ep = exp_kernel(&var, &center, order).compose(&h)?;
        let em = exp_kernel(&var, &center, order).compose(&h.neg())?;
        let half = Expr::frac(1, 2);
        (ep.sub(&em).scale(&half), ep.add(&em).scale(&half))
    };
    Some(ch.scale(&const_sinh(&c)).add(&sh.scale(&const_cosh(&c))))
}

fn cosh_series(g: Series) -> Option<Series> {
    if g.valuation < 0 {
        return None;
    }
    let var = g.var.clone();
    let center = g.center.clone();
    let order = g.order;
    let c = g.constant_term()?;
    let h = g.sub(&Series::constant(c.clone(), &var, &center, order));
    let (sh, ch) = if h.coeffs.is_empty() {
        (
            Series::zero(&var, &center, order),
            Series::constant(Expr::int(1), &var, &center, order),
        )
    } else {
        let ep = exp_kernel(&var, &center, order).compose(&h)?;
        let em = exp_kernel(&var, &center, order).compose(&h.neg())?;
        let half = Expr::frac(1, 2);
        (ep.sub(&em).scale(&half), ep.add(&em).scale(&half))
    };
    Some(ch.scale(&const_cosh(&c)).add(&sh.scale(&const_sinh(&c))))
}

/// Term-by-term formal integral of a non-singular series (valuation >= 0) with constant term `c0`.
fn integrate_series(s: &Series, c0: Expr) -> Option<Series> {
    if s.valuation < 0 {
        return None;
    }
    let new_order = s.order + 1;
    let mut coeffs = vec![Expr::int(0); new_order.max(0) as usize];
    if new_order > 0 {
        coeffs[0] = c0;
    }
    for (i, c) in s.coeffs.iter().enumerate() {
        let e = s.valuation + i as i64;
        let ne = e + 1;
        if ne >= 0 && ne < new_order {
            coeffs[ne as usize] = Expr::div(c.clone(), Expr::int(ne));
        }
    }
    Some(
        Series {
            var: s.var.clone(),
            center: s.center.clone(),
            valuation: 0,
            coeffs,
            order: new_order,
        }
        .normalized(),
    )
}

fn pow_series_symbolic(g: Series, alpha: &Expr) -> Option<Series> {
    if g.valuation != 0 {
        return None;
    }
    let var = g.var.clone();
    let center = g.center.clone();
    let order = g.order;
    let c0 = g.constant_term()?;
    if c0.is_zero() {
        return None;
    }
    let h = g
        .scale(&Expr::div(Expr::int(1), c0.clone()))
        .sub(&Series::constant(Expr::int(1), &var, &center, order));
    let mut acc = Series::constant(Expr::int(1), &var, &center, order);
    if !h.coeffs.is_empty() && order > 1 {
        let mut h_pow = Series::constant(Expr::int(1), &var, &center, order);
        let mut binom = Expr::int(1);
        for k in 1..order {
            let factor = fold(Expr::sub(alpha.clone(), Expr::int(k - 1)));
            binom = fold(Expr::div(Expr::mul(binom, factor), Expr::int(k)));
            h_pow = h_pow.mul(&h);
            if h_pow.coeffs.is_empty() {
                break;
            }
            acc = acc.add(&h_pow.scale(&binom));
        }
    }
    let c0_pow = const_pow(&c0, alpha);
    Some(acc.scale(&c0_pow))
}

pub(crate) fn pow_series_rational(g: Series, p: i64, q: i64) -> Option<Series> {
    if q <= 0 || g.coeffs.is_empty() || g.valuation % q != 0 {
        return None;
    }
    let shift = (g.valuation / q) * p;
    let shifted = Series {
        var: g.var.clone(),
        center: g.center.clone(),
        valuation: 0,
        coeffs: g.coeffs.clone(),
        order: g.order - g.valuation,
    };
    let alpha = Expr::frac(p, q);
    let mut base_res = pow_series_symbolic(shifted, &alpha)?;
    base_res.valuation += shift;
    base_res.order += shift;
    Some(base_res.normalized())
}

fn expand(expr: &Expr, var: &str, center: &Expr, order: i64) -> Option<Series> {
    if crate::cancel::is_cancelled() || expr.node_count() > MAX_SERIES_COEFF_NODES {
        return None;
    }
    if !expr.variables().contains(&var.to_string()) {
        return Some(Series::constant(expr.clone(), var, center, order));
    }
    match expr {
        Expr::Const(r) => Some(Series::constant(
            Expr::constant(r.clone()),
            var,
            center,
            order,
        )),
        Expr::Var(name) if name == var => {
            let n = order.max(0) as usize;
            let mut coeffs = vec![Expr::int(0); n];
            if order > 0 {
                coeffs[0] = center.clone();
            }
            if order > 1 {
                coeffs[1] = Expr::int(1);
            }
            Some(
                Series {
                    var: var.to_string(),
                    center: center.clone(),
                    valuation: 0,
                    coeffs,
                    order,
                }
                .normalized(),
            )
        }
        Expr::Add(a, b) => {
            Some(expand(a, var, center, order)?.add(&expand(b, var, center, order)?))
        }
        Expr::Sub(a, b) => {
            Some(expand(a, var, center, order)?.sub(&expand(b, var, center, order)?))
        }
        Expr::Mul(a, b) => {
            let sa0 = expand(a, var, center, order)?;
            let sb0 = expand(b, var, center, order)?;
            let need_a = if sb0.valuation < 0 {
                order - sb0.valuation
            } else {
                order
            };
            let need_b = if sa0.valuation < 0 {
                order - sa0.valuation
            } else {
                order
            };
            let sa = if need_a > order {
                expand(a, var, center, need_a)?
            } else {
                sa0
            };
            let sb = if need_b > order {
                expand(b, var, center, need_b)?
            } else {
                sb0
            };
            Some(sa.mul(&sb))
        }
        Expr::Div(a, b) => {
            let sb0 = expand(b, var, center, order)?;
            let sa0 = expand(a, var, center, order)?;
            let vb = sb0.valuation;
            let va = sa0.valuation;
            let extra_b = 2 * vb.max(0) + (-va).max(0);
            let extra_a = vb.max(0);
            let sb = if extra_b > 0 {
                expand(b, var, center, order + extra_b)?
            } else {
                sb0
            };
            let sa = if extra_a > 0 {
                expand(a, var, center, order + extra_a)?
            } else {
                sa0
            };
            sa.div(&sb)
        }
        Expr::Neg(a) => Some(expand(a, var, center, order)?.neg()),
        Expr::Pow(base, exp) => {
            if !exp.variables().contains(&var.to_string()) {
                if let Some(n) = const_rat(exp) {
                    if Rat::is_integer(&n) {
                        let ni = n.numer().to_i64()?;
                        if ni < 0 {
                            let sb0 = expand(base, var, center, order)?;
                            let extra = if sb0.valuation > 0 {
                                ((-ni) + 1) * sb0.valuation
                            } else {
                                0
                            };
                            let sb = if extra > 0 {
                                expand(base, var, center, order + extra)?
                            } else {
                                sb0
                            };
                            return sb.pow_int(ni);
                        }
                        return expand(base, var, center, order)?.pow_int(ni);
                    }
                    let p = n.numer().to_i64()?;
                    let q = n.denom().to_i64()?;
                    let sb = expand(base, var, center, order)?;
                    return pow_series_rational(sb, p, q);
                }
                if !base.variables().contains(&var.to_string()) {
                    let g = expand(exp, var, center, order)?;
                    return exp_series(g.scale(&const_ln(base)));
                }
                let sb = expand(base, var, center, order)?;
                return pow_series_symbolic(sb, exp);
            }
            // General u^v = exp(v * ln(u))
            let g_ln = ln_series(expand(base, var, center, order)?)?;
            let g_exp = expand(exp, var, center, order)?;
            exp_series(g_exp.mul(&g_ln))
        }
        Expr::Sqrt(arg) => {
            let sb = expand(arg, var, center, order)?;
            pow_series_rational(sb, 1, 2)
        }
        Expr::Sin(arg) => sin_series(expand(arg, var, center, order)?),
        Expr::Cos(arg) => cos_series(expand(arg, var, center, order)?),
        Expr::Tan(arg) => {
            let c0 = cos_series(expand(arg, var, center, order)?)?;
            let extra = 2 * c0.valuation.max(0);
            let g = expand(arg, var, center, order + extra)?;
            let s = sin_series(g.clone())?;
            let c = cos_series(g)?;
            s.div(&c)
        }
        Expr::Exp(arg) => exp_series(expand(arg, var, center, order)?),
        Expr::Ln(arg) => ln_series(expand(arg, var, center, order)?),
        Expr::Sinh(arg) => sinh_series(expand(arg, var, center, order)?),
        Expr::Cosh(arg) => cosh_series(expand(arg, var, center, order)?),
        Expr::Tanh(arg) => {
            let c0 = cosh_series(expand(arg, var, center, order)?)?;
            let extra = 2 * c0.valuation.max(0);
            let g = expand(arg, var, center, order + extra)?;
            let sh = sinh_series(g.clone())?;
            let ch = cosh_series(g)?;
            sh.div(&ch)
        }
        Expr::Atan(arg) => {
            let g = expand(arg, var, center, order + 1)?;
            let c = g.constant_term()?;
            let dg = g.diff();
            let g_trunc = expand(arg, var, center, order)?;
            let denom =
                Series::constant(Expr::int(1), var, center, order).add(&g_trunc.mul(&g_trunc));
            let integrand = dg.div(&denom)?;
            integrate_series(&integrand, const_atan(&c))
        }
        Expr::Asin(arg) => {
            let g = expand(arg, var, center, order + 1)?;
            let c = g.constant_term()?;
            let dg = g.diff();
            let g_trunc = expand(arg, var, center, order)?;
            let one_minus_g2 =
                Series::constant(Expr::int(1), var, center, order).sub(&g_trunc.mul(&g_trunc));
            let denom = pow_series_rational(one_minus_g2, 1, 2)?;
            let integrand = dg.div(&denom)?;
            integrate_series(&integrand, const_asin(&c))
        }
        Expr::Acos(arg) => {
            let g = expand(arg, var, center, order + 1)?;
            let c = g.constant_term()?;
            let dg = g.diff();
            let g_trunc = expand(arg, var, center, order)?;
            let one_minus_g2 =
                Series::constant(Expr::int(1), var, center, order).sub(&g_trunc.mul(&g_trunc));
            let denom = pow_series_rational(one_minus_g2, 1, 2)?;
            let integrand = dg.div(&denom)?.neg();
            integrate_series(&integrand, const_acos(&c))
        }
        Expr::Abs(arg) => {
            let g = expand(arg, var, center, order)?;
            let c = g.constant_term()?;
            let empty = std::collections::HashMap::new();
            if let Some(v) = c.eval(&empty)
                && v != 0.0
            {
                return Some(if v > 0.0 { g } else { g.neg() });
            }
            None
        }
        Expr::Atan2(y, x) => {
            // Q1/Q4/Q2/Q3 branch-aware expansion via atan(y/x) + branch offset
            let sy = expand(y, var, center, order + 2)?;
            let sx = expand(x, var, center, order + 2)?;
            if sy.coeffs.is_empty() && sx.coeffs.is_empty() {
                return None;
            }
            let empty = std::collections::HashMap::new();
            if sy.coeffs.is_empty() {
                let lx = sx.coeff_at(sx.valuation).eval(&empty)?;
                return Some(Series::constant(
                    if lx > 0.0 { Expr::int(0) } else { Expr::pi() },
                    var,
                    center,
                    order,
                ));
            }
            if sx.coeffs.is_empty() {
                let ly = sy.coeff_at(sy.valuation).eval(&empty)?;
                return Some(Series::constant(
                    if ly > 0.0 {
                        Expr::div(Expr::pi(), Expr::int(2))
                    } else {
                        Expr::neg(Expr::div(Expr::pi(), Expr::int(2)))
                    },
                    var,
                    center,
                    order,
                ));
            }
            let vy = sy.valuation;
            let vx = sx.valuation;
            let cy0 = sy.coeff_at(vy).eval(&empty)?;
            let cx0 = sx.coeff_at(vx).eval(&empty)?;
            if vy >= vx && cx0 > 0.0 {
                // Q1/Q4 continuous region
                let ratio = sy.div(&sx)?;
                let g = expand(&Expr::atan(ratio.to_expr()), var, center, order)?;
                return Some(g);
            }
            if vy > vx && cx0 < 0.0 {
                // Branch cut on negative real axis: offset = ±pi depending on sign of leading y
                let offset = if cy0 >= 0.0 {
                    Expr::pi()
                } else {
                    Expr::neg(Expr::pi())
                };
                let ratio = sy.div(&sx)?;
                let g = expand(&Expr::atan(ratio.to_expr()), var, center, order)?;
                return Some(g.add(&Series::constant(offset, var, center, order)));
            }
            if vy < vx {
                // Approaches ±y-axis: atan2(y, x) = sign(y)*pi/2 - atan(x/y)
                let offset = if cy0 >= 0.0 {
                    Expr::div(Expr::pi(), Expr::int(2))
                } else {
                    Expr::neg(Expr::div(Expr::pi(), Expr::int(2)))
                };
                let ratio = sx.div(&sy)?;
                let g = expand(&Expr::atan(ratio.to_expr()), var, center, order)?;
                return Some(Series::constant(offset, var, center, order).sub(&g));
            }
            None
        }
        Expr::Call(name, args) => expand_call_series(name, args, var, center, order),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => expand_call_series(kind.as_str(), args, var, center, order),
        _ => None,
    }
}

fn expand_call_series(
    name: &str,
    args: &[Expr],
    var: &str,
    center: &Expr,
    order: i64,
) -> Option<Series> {
    match (name, args) {
        ("sec", [arg]) => Series::constant(Expr::int(1), var, center, order)
            .div(&cos_series(expand(arg, var, center, order)?)?),
        ("csc", [arg]) => {
            let s0 = sin_series(expand(arg, var, center, order)?)?;
            let extra = 2 * s0.valuation.max(0);
            let s = sin_series(expand(arg, var, center, order + extra)?)?;
            s.inv()
        }
        ("cot", [arg]) => {
            let s0 = sin_series(expand(arg, var, center, order)?)?;
            let extra = 2 * s0.valuation.max(0);
            let g = expand(arg, var, center, order + extra)?;
            let s = sin_series(g.clone())?;
            let c = cos_series(g)?;
            c.div(&s)
        }
        ("sech", [arg]) => Series::constant(Expr::int(1), var, center, order)
            .div(&cosh_series(expand(arg, var, center, order)?)?),
        ("csch", [arg]) => {
            let s0 = sinh_series(expand(arg, var, center, order)?)?;
            let extra = 2 * s0.valuation.max(0);
            sinh_series(expand(arg, var, center, order + extra)?)?.inv()
        }
        ("coth", [arg]) => {
            let s0 = sinh_series(expand(arg, var, center, order)?)?;
            let extra = 2 * s0.valuation.max(0);
            let g = expand(arg, var, center, order + extra)?;
            let sh = sinh_series(g.clone())?;
            let ch = cosh_series(g)?;
            ch.div(&sh)
        }
        ("atanh", [arg]) => {
            let g = expand(arg, var, center, order + 1)?;
            let c = g.constant_term()?;
            let dg = g.diff();
            let gt = expand(arg, var, center, order)?;
            let den = Series::constant(Expr::int(1), var, center, order).sub(&gt.mul(&gt));
            let integrand = dg.div(&den)?;
            integrate_series(&integrand, Expr::Call("atanh".into(), vec![c]))
        }
        ("asinh", [arg]) => {
            let g = expand(arg, var, center, order + 1)?;
            let c = g.constant_term()?;
            let dg = g.diff();
            let gt = expand(arg, var, center, order)?;
            let den = pow_series_rational(
                Series::constant(Expr::int(1), var, center, order).add(&gt.mul(&gt)),
                1,
                2,
            )?;
            let integrand = dg.div(&den)?;
            integrate_series(&integrand, Expr::Call("asinh".into(), vec![c]))
        }
        ("signum", [arg]) => {
            let g = expand(arg, var, center, order)?;
            let c = g.constant_term()?;
            let empty = std::collections::HashMap::new();
            let v = c.eval(&empty)?;
            if v > 0.0 {
                Some(Series::constant(Expr::int(1), var, center, order))
            } else if v < 0.0 {
                Some(Series::constant(Expr::int(-1), var, center, order))
            } else {
                None
            }
        }
        ("sinc", [arg]) => {
            let g0 = expand(arg, var, center, order)?;
            let c = g0.constant_term()?;
            if c.is_zero() {
                let extra = g0.valuation.max(1);
                let g = expand(arg, var, center, order + extra)?;
                let s = sin_series(g.clone())?;
                return s.div(&g);
            }
            let s = sin_series(g0.clone())?;
            s.div(&g0)
        }
        ("lambert_w", [arg]) => {
            if center.is_zero() && matches!(arg, Expr::Var(v) if v == var) {
                let n = order.max(0) as usize;
                let mut coeffs = vec![Expr::int(0); n];
                for (k, slot) in coeffs.iter_mut().enumerate().take(n).skip(1) {
                    // W(x) = sum_{k>=1} (-k)^(k-1) / k! * x^k
                    let ki = k as i64;
                    let num = (-ki).pow((k - 1) as u32);
                    let f = factorial_expr(ki);
                    *slot = fold(Expr::div(Expr::int(num), f));
                }
                return Some(Series {
                    var: var.to_string(),
                    center: center.clone(),
                    valuation: 0,
                    coeffs,
                    order,
                });
            }
            None
        }
        ("expintegral_si", [arg]) => {
            if center.is_zero() && matches!(arg, Expr::Var(v) if v == var) {
                let n = order.max(0) as usize;
                let mut coeffs = vec![Expr::int(0); n];
                let mut k = 0_i64;
                while 2 * k + 1 < order {
                    let e = 2 * k + 1;
                    let sgn = if k % 2 == 0 { 1_i64 } else { -1_i64 };
                    let f = factorial_expr(e);
                    coeffs[e as usize] =
                        fold(Expr::div(Expr::int(sgn), Expr::mul(Expr::int(e), f)));
                    k += 1;
                }
                return Some(
                    Series {
                        var: var.to_string(),
                        center: center.clone(),
                        valuation: 0,
                        coeffs,
                        order,
                    }
                    .normalized(),
                );
            }
            None
        }
        ("bessel_j", [nu, arg]) => {
            if center.is_zero()
                && matches!(arg, Expr::Var(v) if v == var)
                && !nu.variables().iter().any(|v| v == var)
                && let Some(r) = const_rat(nu)
                && Rat::is_integer(&r)
                && let Some(n_int) = r.numer().to_i64()
                && n_int >= 0
            {
                let n = order.max(0) as usize;
                let mut coeffs = vec![Expr::int(0); n];
                let mut k = 0_i64;
                while 2 * k + n_int < order {
                    let e = 2 * k + n_int;
                    let sgn = if k % 2 == 0 { 1_i64 } else { -1_i64 };
                    let denom = Expr::mul(
                        Expr::pow(Expr::int(2), Expr::int(e)),
                        Expr::mul(factorial_expr(k), factorial_expr(k + n_int)),
                    );
                    coeffs[e as usize] = fold(Expr::div(Expr::int(sgn), denom));
                    k += 1;
                }
                return Some(
                    Series {
                        var: var.to_string(),
                        center: center.clone(),
                        valuation: 0,
                        coeffs,
                        order,
                    }
                    .normalized(),
                );
            }
            None
        }
        ("bessel_i", [nu, arg]) => {
            if center.is_zero()
                && matches!(arg, Expr::Var(v) if v == var)
                && let Some(r) = const_rat(nu)
                && Rat::is_integer(&r)
                && let Some(n_int) = r.numer().to_i64()
                && n_int >= 0
            {
                let n = order.max(0) as usize;
                let mut coeffs = vec![Expr::int(0); n];
                let mut k = 0_i64;
                while 2 * k + n_int < order {
                    let e = 2 * k + n_int;
                    let denom = Expr::mul(
                        Expr::pow(Expr::int(2), Expr::int(e)),
                        Expr::mul(factorial_expr(k), factorial_expr(k + n_int)),
                    );
                    coeffs[e as usize] = fold(Expr::div(Expr::int(1), denom));
                    k += 1;
                }
                return Some(
                    Series {
                        var: var.to_string(),
                        center: center.clone(),
                        valuation: 0,
                        coeffs,
                        order,
                    }
                    .normalized(),
                );
            }
            None
        }
        ("gamma", [arg]) => {
            if center.is_one() && matches!(arg, Expr::Var(v) if v == var) && order <= 3 {
                let mut coeffs = vec![Expr::int(1)];
                if order >= 2 {
                    coeffs.push(Expr::neg(Expr::var("%gamma")));
                }
                return Some(
                    Series {
                        var: var.to_string(),
                        center: center.clone(),
                        valuation: 0,
                        coeffs,
                        order,
                    }
                    .normalized(),
                );
            }
            None
        }
        ("jacobi_sn", [arg, k]) => {
            let inv_inner = match arg {
                Expr::Call(n, a) if n == "inverse_jacobi_sn" && a.len() == 2 && a[1] == *k => {
                    Some(&a[0])
                }
                #[cfg(feature = "specfn")]
                Expr::SpecialFn(crate::specfn::SpecialFnKind::InverseJacobiSn, a)
                    if a.len() == 2 && a[1] == *k =>
                {
                    Some(&a[0])
                }
                _ => None,
            };
            if let Some(inner) = inv_inner {
                return expand(inner, var, center, order);
            }
            if center.is_zero() && order <= 24 {
                let g = expand(arg, var, center, order)?;
                let (sn, _, _) = jacobi_elliptic_series(var, center, k, order)?;
                return if g.valuation >= 1 {
                    sn.compose(&g)
                } else {
                    None
                };
            }
            None
        }
        ("jacobi_cn", [arg, k]) => {
            if center.is_zero() && order <= 24 {
                let g = expand(arg, var, center, order)?;
                let (_, cn, _) = jacobi_elliptic_series(var, center, k, order)?;
                return if g.valuation >= 1 {
                    cn.compose(&g)
                } else {
                    None
                };
            }
            None
        }
        ("jacobi_dn", [arg, k]) => {
            if center.is_zero() && order <= 24 {
                let g = expand(arg, var, center, order)?;
                let (_, _, dn) = jacobi_elliptic_series(var, center, k, order)?;
                return if g.valuation >= 1 {
                    dn.compose(&g)
                } else {
                    None
                };
            }
            None
        }
        ("jacobi_cd", [arg, k]) => {
            if center.is_zero() && order <= 24 {
                let g = expand(arg, var, center, order)?;
                let (_, cn, dn) = jacobi_elliptic_series(var, center, k, order)?;
                let cd = cn.div(&dn)?;
                return if g.valuation >= 1 {
                    cd.compose(&g)
                } else {
                    None
                };
            }
            None
        }
        ("inverse_jacobi_sn", [arg, k]) => {
            let sn_inner = match arg {
                Expr::Call(n, a) if n == "jacobi_sn" && a.len() == 2 && a[1] == *k => Some(&a[0]),
                #[cfg(feature = "specfn")]
                Expr::SpecialFn(crate::specfn::SpecialFnKind::JacobiSn, a)
                    if a.len() == 2 && a[1] == *k =>
                {
                    Some(&a[0])
                }
                _ => None,
            };
            if let Some(inner) = sn_inner {
                return expand(inner, var, center, order);
            }
            None
        }
        ("zeta", [arg]) => {
            if center.is_zero() && matches!(arg, Expr::Var(v) if v == var) && order <= 2 {
                let mut coeffs = vec![Expr::frac(-1, 2)];
                if order >= 2 {
                    coeffs.push(Expr::neg(Expr::div(
                        Expr::add(Expr::ln(Expr::pi()), Expr::ln(Expr::int(2))),
                        Expr::int(2),
                    )));
                }
                return Some(
                    Series {
                        var: var.to_string(),
                        center: center.clone(),
                        valuation: 0,
                        coeffs,
                        order,
                    }
                    .normalized(),
                );
            }
            None
        }
        _ => None,
    }
}

/// Compute Jacobian elliptic Taylor series `(sn, cn, dn)` to arbitrary `order` via ODE recurrence:
/// `sn' = cn * dn`, `cn' = -sn * dn`, `dn' = -k * sn * cn`.
fn jacobi_elliptic_series(
    var: &str,
    center: &Expr,
    k: &Expr,
    order: i64,
) -> Option<(Series, Series, Series)> {
    let n = order.max(0) as usize;
    let mut sn = vec![Expr::int(0); n];
    let mut cn = vec![Expr::int(0); n];
    let mut dn = vec![Expr::int(0); n];
    if n > 0 {
        cn[0] = Expr::int(1);
        dn[0] = Expr::int(1);
    }
    for m in 0..n.saturating_sub(1) {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let mut ds = Expr::int(0);
        let mut dc = Expr::int(0);
        let mut dd = Expr::int(0);
        for j in 0..=m {
            let l = m - j;
            if !cn[j].is_zero() && !dn[l].is_zero() {
                ds = Expr::add(ds, Expr::mul(cn[j].clone(), dn[l].clone()));
            }
            if !sn[j].is_zero() && !dn[l].is_zero() {
                dc = Expr::add(dc, Expr::mul(sn[j].clone(), dn[l].clone()));
            }
            if !sn[j].is_zero() && !cn[l].is_zero() {
                dd = Expr::add(dd, Expr::mul(sn[j].clone(), cn[l].clone()));
            }
        }
        let inv_mp1 = Expr::frac(1, (m + 1) as i64);
        sn[m + 1] = crate::poly::expand(&Expr::mul(ds, inv_mp1.clone()));
        cn[m + 1] = crate::poly::expand(&Expr::neg(Expr::mul(dc, inv_mp1.clone())));
        dn[m + 1] = crate::poly::expand(&Expr::neg(Expr::mul(k.clone(), Expr::mul(dd, inv_mp1))));
    }
    let mk = |coeffs: Vec<Expr>| {
        Series {
            var: var.to_string(),
            center: center.clone(),
            valuation: 0,
            coeffs,
            order,
        }
        .normalized()
    };
    Some((mk(sn), mk(cn), mk(dn)))
}
