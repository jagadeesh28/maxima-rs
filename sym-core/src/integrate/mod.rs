//! Symbolic integration (Phase 24).
//!
//! `integrate(expr, var)` computes an antiderivative using linearity, the power
//! rule, elementary-function rules, rational integration via partial fractions, and
//! guarded integration by parts. When no rule applies it returns the unevaluated
//! `Expr::integral` noun form. Results are exact (no floats).

pub mod contour;
pub mod defint;
pub mod hermite;
pub mod ibp;
pub mod irinte;
pub mod lrt;
pub mod risch;
pub mod risch_de;
pub mod sin;
pub mod special;

use std::cell::Cell;

const MAX_INTEGRATE_DEPTH: usize = 32;

thread_local! {
    static INTEGRATE_DEPTH: Cell<usize> = const { Cell::new(0) };
}

struct IntegrateDepthGuard;

impl IntegrateDepthGuard {
    fn enter() -> Option<Self> {
        INTEGRATE_DEPTH.with(|d| {
            let cur = d.get();
            if cur >= MAX_INTEGRATE_DEPTH {
                None
            } else {
                d.set(cur + 1);
                Some(Self)
            }
        })
    }
}

impl Drop for IntegrateDepthGuard {
    fn drop(&mut self) {
        INTEGRATE_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

use crate::expr::Expr;
use crate::poly::Poly;
use crate::rational::Rat;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

/// True when `expr` does not mention `var` freely (bound variables in `limit`/`sum`/`product`/`at`
/// do not count as free occurrences of `var`).
pub(crate) fn is_constant_wrt(expr: &Expr, var: &str) -> bool {
    match expr {
        Expr::Const(_) | Expr::Pi | Expr::E => true,
        #[cfg(feature = "complex")]
        Expr::I => true,
        Expr::Var(v) => v != var,
        Expr::Sum(body, idx, lo, hi) => {
            is_constant_wrt(lo, var)
                && is_constant_wrt(hi, var)
                && (matches!(idx.as_ref(), Expr::Var(v) if v == var) || is_constant_wrt(body, var))
        }
        Expr::Call(name, args) => match (name.as_str(), args.as_slice()) {
            ("limit", [body, v, pt]) => {
                is_constant_wrt(pt, var)
                    && (matches!(v, Expr::Var(vn) if vn == var) || is_constant_wrt(body, var))
            }
            ("limit", [body, v, pt, _dir]) => {
                is_constant_wrt(pt, var)
                    && (matches!(v, Expr::Var(vn) if vn == var) || is_constant_wrt(body, var))
            }
            ("sum" | "product", [body, v, lo, hi]) => {
                is_constant_wrt(lo, var)
                    && is_constant_wrt(hi, var)
                    && (matches!(v, Expr::Var(vn) if vn == var) || is_constant_wrt(body, var))
            }
            ("at", [body, pt]) => {
                if let Expr::Call(op, eq_args) = pt
                    && op == "="
                    && eq_args.len() == 2
                    && matches!(&eq_args[0], Expr::Var(vn) if vn == var)
                {
                    is_constant_wrt(&eq_args[1], var)
                } else {
                    is_constant_wrt(body, var) && is_constant_wrt(pt, var)
                }
            }
            _ => args.iter().all(|a| is_constant_wrt(a, var)),
        },
        Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Div(a, b)
        | Expr::Pow(a, b)
        | Expr::Atan2(a, b) => is_constant_wrt(a, var) && is_constant_wrt(b, var),
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Abs(a)
        | Expr::Factorial(a) => is_constant_wrt(a, var),
        _ => !expr.variables().iter().any(|v| v == var),
    }
}

/// Extract a constant rational value, if `expr` is a numeric constant.
pub(crate) fn as_const(expr: &Expr) -> Option<BigRational> {
    match expr {
        Expr::Const(r) => Some(r.clone()),
        _ => None,
    }
}

/// Interpret `expr` as a linear form `a*var + b`; returns `(a, b_expr)`.
pub(crate) fn linear_in(expr: &Expr, var: &str) -> Option<(BigRational, Expr)> {
    let p = Poly::from_expr(expr).ok()?;
    if p.vars().iter().any(|v| v != var) || p.degree() > 1 {
        return None;
    }
    let mut a = BigRational::zero();
    let mut b = BigRational::zero();
    for t in p.terms() {
        match t.mono.total_degree() {
            0 => b = t.coeff.clone(),
            1 => a = t.coeff.clone(),
            _ => return None,
        }
    }
    Some((a, Expr::constant(b)))
}

/// Interpret `expr` as `a*var + b`, with symbolic parameters allowed in `a` and `b`.
pub(crate) fn linear_in_symbolic(expr: &Expr, var: &str) -> Option<(Expr, Expr)> {
    use crate::diff::differentiate;
    use crate::poly::{expand, ratsimp};

    if crate::cancel::is_cancelled() || is_constant_wrt(expr, var) {
        return None;
    }
    let d1 =
        ratsimp(&differentiate(expr, var)).unwrap_or_else(|_| expand(&differentiate(expr, var)));
    if d1.is_zero() || !is_constant_wrt(&d1, var) {
        return None;
    }
    let b_raw = Expr::sub(expr.clone(), Expr::mul(d1.clone(), Expr::var(var)));
    let b = ratsimp(&b_raw).unwrap_or_else(|_| expand(&b_raw));
    if !is_constant_wrt(&b, var) {
        return None;
    }
    Some((d1, b))
}

/// Build the unevaluated integral noun form `∫ expr d(var)`.
pub(crate) fn noun(expr: &Expr, var: &str) -> Expr {
    Expr::integral(expr.clone(), Expr::var(var))
}

/// Outcome of an analytical integration attempt according to ADR-0012.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrationResult {
    /// An exact analytical closed-form antiderivative was found.
    Solved(Expr),
    /// Formally proven to have no elementary antiderivative (Liouville's theorem / Risch).
    ProvenNonElementary,
    /// The integrand falls outside currently implemented algorithms; returns unevaluated noun form with reason.
    Unsupported(String),
}

/// Check if an expression contains an unevaluated integral noun form.
pub fn contains_integral(e: &Expr) -> bool {
    match e {
        Expr::Integral(_, _) => true,
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_integral(a) || contains_integral(b)
        }
        Expr::Neg(a)
        | Expr::Sin(a)
        | Expr::Cos(a)
        | Expr::Tan(a)
        | Expr::Exp(a)
        | Expr::Ln(a)
        | Expr::Sqrt(a)
        | Expr::Sinh(a)
        | Expr::Cosh(a)
        | Expr::Tanh(a)
        | Expr::Asin(a)
        | Expr::Acos(a)
        | Expr::Atan(a)
        | Expr::Abs(a)
        | Expr::Factorial(a) => contains_integral(a),
        Expr::Atan2(y, x) => contains_integral(y) || contains_integral(x),
        _ => false,
    }
}

fn is_var_exact(e: &Expr, var: &str) -> bool {
    matches!(e, Expr::Var(v) if v == var)
}

fn is_linear_in_var(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Var(v) if v == var => true,
        Expr::Mul(a, b) => {
            (is_constant_wrt(a, var) && is_var_exact(b, var))
                || (is_constant_wrt(b, var) && is_var_exact(a, var))
        }
        Expr::Add(a, b) | Expr::Sub(a, b) => {
            (is_linear_in_var(a, var) && is_constant_wrt(b, var))
                || (is_linear_in_var(b, var) && is_constant_wrt(a, var))
        }
        _ => false,
    }
}

fn is_gaussian_like(arg: &Expr, var: &str) -> bool {
    match arg {
        Expr::Neg(inner) => is_gaussian_like(inner, var),
        Expr::Pow(base, exp) => {
            if is_var_exact(base, var)
                && let Expr::Const(r) = exp.as_ref()
            {
                return r.numer() >= &BigInt::from(2) && r.denom() == &BigInt::from(1);
            }
            false
        }
        Expr::Mul(a, b) => {
            (is_constant_wrt(a, var) && !a.is_zero() && is_gaussian_like(b, var))
                || (is_constant_wrt(b, var) && !b.is_zero() && is_gaussian_like(a, var))
        }
        _ => false,
    }
}

/// Check if an integrand is formally proven to have no elementary antiderivative (Liouville's theorem).
pub fn is_proven_non_elementary(expr: &Expr, var: &str) -> bool {
    // Reject constant-folded zero expressions such as exp(0*x^2)
    if let Expr::Exp(arg) = expr
        && let Ok(p) = Poly::from_expr(arg)
        && p.is_constant()
    {
        return false;
    }
    match expr {
        Expr::Exp(arg) => is_gaussian_like(arg, var),
        Expr::Div(num, den) => {
            if is_constant_wrt(num, var)
                && let Expr::Ln(inner) = den.as_ref()
                && is_linear_in_var(inner, var)
            {
                return true;
            }
            if is_var_exact(den, var) {
                match num.as_ref() {
                    Expr::Sin(arg) | Expr::Cos(arg) => is_linear_in_var(arg, var),
                    Expr::Exp(arg) => is_linear_in_var(arg, var),
                    _ => false,
                }
            } else {
                false
            }
        }
        _ => false,
    }
}

/// Integrate `expr` with respect to `var`, returning a structured [`IntegrationResult`].
pub fn integrate_result(expr: &Expr, var: &str) -> IntegrationResult {
    if is_proven_non_elementary(expr, var) {
        return IntegrationResult::ProvenNonElementary;
    }
    let res = integrate(expr, var);
    if contains_integral(&res) {
        IntegrationResult::Unsupported("no elementary antiderivative rule matched".to_string())
    } else {
        IntegrationResult::Solved(res)
    }
}

/// Normalize nested real powers under `domain: real` (`ADR-0013`).
///
/// - `sqrt(z^2)` -> `abs(z)`
/// - `(z^r)^(1/r)` with even positive integer `r` -> `abs(z)`
/// - `(z^r)^(1/r)` with odd positive integer `r` -> `z`
pub(crate) fn normalize_real_powers(expr: &Expr, _var: &str) -> Expr {
    if crate::cancel::is_cancelled() {
        return expr.clone();
    }
    match expr {
        Expr::Sqrt(inner) => {
            let n_inner = normalize_real_powers(inner, _var);
            if let Expr::Pow(base, exp) = &n_inner
                && let Some(r) = as_const(exp)
                && Rat::is_integer(&r)
                && r == Rat::from_int(2)
            {
                return Expr::abs((**base).clone());
            }
            Expr::sqrt(n_inner)
        }
        Expr::Pow(base, exp) => {
            let n_base = normalize_real_powers(base, _var);
            let n_exp = normalize_real_powers(exp, _var);
            if let Expr::Pow(inner_base, inner_exp) = &n_base
                && let (Some(r), Some(inv_r)) = (as_const(inner_exp), as_const(&n_exp))
                && Rat::is_integer(&r)
                && r.numer() > &BigInt::from(0)
                && &r * &inv_r == BigRational::one()
            {
                if (r.numer() % BigInt::from(2)).is_zero() {
                    return Expr::abs((**inner_base).clone());
                }
                return (**inner_base).clone();
            }
            Expr::pow(n_base, n_exp)
        }
        Expr::Add(a, b) => Expr::add(
            normalize_real_powers(a, _var),
            normalize_real_powers(b, _var),
        ),
        Expr::Sub(a, b) => Expr::sub(
            normalize_real_powers(a, _var),
            normalize_real_powers(b, _var),
        ),
        Expr::Mul(a, b) => Expr::mul(
            normalize_real_powers(a, _var),
            normalize_real_powers(b, _var),
        ),
        Expr::Div(a, b) => Expr::div(
            normalize_real_powers(a, _var),
            normalize_real_powers(b, _var),
        ),
        Expr::Neg(a) => Expr::neg(normalize_real_powers(a, _var)),
        Expr::Exp(a) => Expr::exp(normalize_real_powers(a, _var)),
        Expr::Ln(a) => Expr::ln(normalize_real_powers(a, _var)),
        Expr::Abs(a) => Expr::abs(normalize_real_powers(a, _var)),
        Expr::Sin(a) => Expr::sin(normalize_real_powers(a, _var)),
        Expr::Cos(a) => Expr::cos(normalize_real_powers(a, _var)),
        Expr::Tan(a) => Expr::tan(normalize_real_powers(a, _var)),
        Expr::Sinh(a) => Expr::sinh(normalize_real_powers(a, _var)),
        Expr::Cosh(a) => Expr::cosh(normalize_real_powers(a, _var)),
        Expr::Tanh(a) => Expr::tanh(normalize_real_powers(a, _var)),
        _ => expr.clone(),
    }
}

/// Integrate `abs(z)` -> `z*abs(z)/2`, and `z^n * abs(z)` -> `z^(n+1)*abs(z)/(n+2)`
/// for integer `n != -2`.
fn try_integrate_abs_power(expr: &Expr, var: &str) -> Option<Expr> {
    match expr {
        Expr::Abs(inner) if is_var_exact(inner, var) => Some(Expr::div(
            Expr::mul(Expr::var(var), Expr::abs(Expr::var(var))),
            Expr::int(2),
        )),
        Expr::Mul(a, b) => {
            let (pow_part, abs_part) = if matches!(a.as_ref(), Expr::Abs(i) if is_var_exact(i, var))
            {
                (b.as_ref(), a.as_ref())
            } else if matches!(b.as_ref(), Expr::Abs(i) if is_var_exact(i, var)) {
                (a.as_ref(), b.as_ref())
            } else {
                return None;
            };
            let n = if is_var_exact(pow_part, var) {
                BigInt::from(1)
            } else if let Expr::Pow(base, exp) = pow_part
                && is_var_exact(base, var)
                && let Some(r) = as_const(exp)
                && Rat::is_integer(&r)
            {
                r.numer().clone()
            } else {
                return None;
            };
            let denom = &n + BigInt::from(2);
            if denom.is_zero() {
                return None;
            }
            let np1 = &n + BigInt::from(1);
            let z_np1 = if np1.is_zero() {
                Expr::int(1)
            } else if np1 == BigInt::from(1) {
                Expr::var(var)
            } else {
                Expr::pow(
                    Expr::var(var),
                    Expr::constant(BigRational::from_integer(np1)),
                )
            };
            Some(Expr::div(
                Expr::mul(z_np1, abs_part.clone()),
                Expr::constant(BigRational::from_integer(denom)),
            ))
        }
        _ => None,
    }
}

/// General exponential substitution `u = exp(c * var)` (`sin.lisp` `ratroot`/`superexpt`).
///
/// Transforms pure rational or radical functions of `exp(k * c * var)` (`k in 1..=6` integers)
/// into `∫ F(u) / (c * u) du`, delegating to the full integrator (`hermite`, `lrt`, `irinte`).
fn try_exp_u_sub(expr: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    // Collect all linear homogeneous exponential frequencies `a` where `exp(a * var)` appears.
    let mut freqs: Vec<Expr> = Vec::new();
    fn collect_exp_freqs(e: &Expr, var: &str, out: &mut Vec<Expr>) -> bool {
        match e {
            Expr::Const(_) | Expr::Pi | Expr::E => true,
            #[cfg(feature = "complex")]
            Expr::I => true,
            Expr::Var(v) => v != var,
            Expr::Exp(arg) => {
                if let Some((c, off)) = linear_in_symbolic(arg, var)
                    && off.is_zero()
                    && !c.is_zero()
                {
                    if !out.contains(&c) {
                        out.push(c);
                    }
                    true
                } else {
                    false
                }
            }
            Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) => {
                collect_exp_freqs(a, var, out) && collect_exp_freqs(b, var, out)
            }
            Expr::Neg(a) | Expr::Sqrt(a) => collect_exp_freqs(a, var, out),
            Expr::Pow(b, p) => is_constant_wrt(p, var) && collect_exp_freqs(b, var, out),
            _ => false,
        }
    }
    if !collect_exp_freqs(expr, var, &mut freqs) || freqs.is_empty() {
        return None;
    }
    // Pick candidate base frequency `c` such that every `f` in `freqs` is `k * c` for integer `k` in `1..=6`.
    let mut candidate_c = freqs[0].clone();
    for f in &freqs[1..] {
        if let Ok(ratio) = crate::poly::ratsimp(&Expr::div(f.clone(), candidate_c.clone()))
            && let Some(r) = as_const(&ratio)
            && r > BigRational::zero()
            && r < BigRational::one()
        {
            candidate_c = f.clone();
        }
    }
    // Also try dividing by common rational denominator (e.g. `1/2, 1/3, 1/6` -> `1/6`).
    let mut int_ks: Vec<i64> = Vec::new();
    for f in &freqs {
        let ratio = crate::poly::ratsimp(&Expr::div(f.clone(), candidate_c.clone())).ok()?;
        let r = as_const(&ratio)?;
        if !Rat::is_integer(&r) {
            return None;
        }
        let k = r.numer().to_i64()?;
        if !(1..=6).contains(&k) {
            return None;
        }
        int_ks.push(k);
    }
    let u_name = "__eu";
    let u_var = Expr::var(u_name);
    fn replace_exps(e: &Expr, var: &str, base_c: &Expr, u_var: &Expr) -> Option<Expr> {
        match e {
            Expr::Exp(arg) => {
                let (c, off) = linear_in_symbolic(arg, var)?;
                if !off.is_zero() {
                    return None;
                }
                let ratio = crate::poly::ratsimp(&Expr::div(c, base_c.clone())).ok()?;
                let r = as_const(&ratio)?;
                let k = r.numer().to_i64()?;
                if k == 1 {
                    Some(u_var.clone())
                } else {
                    Some(Expr::pow(u_var.clone(), Expr::int(k)))
                }
            }
            Expr::Add(a, b) => Some(Expr::add(
                replace_exps(a, var, base_c, u_var)?,
                replace_exps(b, var, base_c, u_var)?,
            )),
            Expr::Sub(a, b) => Some(Expr::sub(
                replace_exps(a, var, base_c, u_var)?,
                replace_exps(b, var, base_c, u_var)?,
            )),
            Expr::Mul(a, b) => Some(Expr::mul(
                replace_exps(a, var, base_c, u_var)?,
                replace_exps(b, var, base_c, u_var)?,
            )),
            Expr::Div(a, b) => Some(Expr::div(
                replace_exps(a, var, base_c, u_var)?,
                replace_exps(b, var, base_c, u_var)?,
            )),
            Expr::Neg(a) => Some(Expr::neg(replace_exps(a, var, base_c, u_var)?)),
            Expr::Sqrt(a) => Some(Expr::sqrt(replace_exps(a, var, base_c, u_var)?)),
            Expr::Pow(b, p) => {
                let inner = replace_exps(b, var, base_c, u_var)?;
                let pr = as_const(p);
                if let (Expr::Pow(bb, bp), Some(p_rat)) = (&inner, pr)
                    && let Some(b_rat) = as_const(bp)
                    && Rat::is_integer(&b_rat)
                {
                    Some(Expr::pow((**bb).clone(), Expr::constant(b_rat * p_rat)))
                } else {
                    Some(Expr::pow(inner, (**p).clone()))
                }
            }
            other => Some(other.clone()),
        }
    }
    let f_u = replace_exps(expr, var, &candidate_c, &u_var)?;
    // Factor `1 / candidate_c` OUTSIDE so `hermite`/`lrt`/`irinte` see clean `f(u)/u`.
    let q_u_raw = match &f_u {
        Expr::Mul(l, r) if **l == u_var => (**r).clone(),
        Expr::Mul(l, r) if **r == u_var => (**l).clone(),
        Expr::Div(num, d) if matches!(num.as_ref(), Expr::Mul(l, r) if **l == u_var || **r == u_var) => {
            if let Expr::Mul(l, r) = num.as_ref() {
                if **l == u_var {
                    Expr::div((**r).clone(), (**d).clone())
                } else {
                    Expr::div((**l).clone(), (**d).clone())
                }
            } else {
                Expr::div(f_u, u_var)
            }
        }
        _ => Expr::div(f_u, u_var),
    };
    let q_u = crate::poly::ratsimp(&q_u_raw).unwrap_or(q_u_raw);
    let antideriv_u =
        try_symbolic_exp_sub_core(&q_u, u_name).unwrap_or_else(|| integrate(&q_u, u_name));
    if contains_integral(&antideriv_u) {
        return None;
    }
    let exp_cz = Expr::exp(Expr::mul(candidate_c.clone(), Expr::var(var)));
    Some(Expr::div(
        contour::subst_var(&antideriv_u, u_name, &exp_cz),
        candidate_c,
    ))
}

/// Symbolic helpers for `u`-substituted exponential integrals (`try_exp_u_sub`):
/// - `1 / (u * (b*u + a)^k)` for integer `k in 1..=4`
/// - `1 / (u * (a*u^2 + b*u + c))` and `u / (a*u^2 + b*u + c)`
/// - `(b*u + a)^(m/2)` (from `(b*e^(cz)+a)^(m/2) * e^(cz)`)
/// - `(b*u^2 + a)^(m/2)` (from `(b*e^(2cz)+a)^(m/2) * e^(cz)`)
fn try_symbolic_exp_sub_core(expr: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    // (1) `1 / (u * (b*u + a)^k)` for `k in 1..=4`
    if let Expr::Div(num, den) = expr
        && num.is_one()
        && let Expr::Mul(da, db) = den.as_ref()
    {
        let pair = if matches!(da.as_ref(), Expr::Var(v) if v == var) {
            Some(db.as_ref())
        } else if matches!(db.as_ref(), Expr::Var(v) if v == var) {
            Some(da.as_ref())
        } else {
            None
        };
        if let Some(rest) = pair {
            let (lin, k) = match rest {
                Expr::Pow(base, exp) => {
                    let kr = as_const(exp)?;
                    if !Rat::is_integer(&kr) {
                        return None;
                    }
                    let ki = kr.numer().to_i64()?;
                    if !(1..=4).contains(&ki) {
                        return None;
                    }
                    (base.as_ref(), ki)
                }
                other => (other, 1i64),
            };
            if let Some((b, a)) = linear_in_symbolic(lin, var)
                && !a.is_zero()
                && !b.is_zero()
            {
                let ak = Expr::pow(a.clone(), Expr::int(k));
                let mut acc = Expr::div(
                    Expr::sub(Expr::ln(Expr::var(var)), Expr::ln(lin.clone())),
                    ak,
                );
                for j in 2..=k {
                    let coeff = Expr::div(
                        Expr::int(1),
                        Expr::mul(Expr::int(j - 1), Expr::pow(a.clone(), Expr::int(k + 1 - j))),
                    );
                    let term = Expr::div(coeff, Expr::pow(lin.clone(), Expr::int(j - 1)));
                    acc = Expr::add(acc, term);
                }
                return Some(acc);
            }
        }
    }
    // (2) `sqrt((b*u + a)^m)` -> `(b*u + a)^(m/2 + 1) / (b * (m/2 + 1))`
    if let Expr::Sqrt(inner) = expr
        && let Expr::Pow(base, exp) = inner.as_ref()
        && let Some(mr) = as_const(exp)
        && let Some((b, _a)) = linear_in_symbolic(base, var)
        && !b.is_zero()
    {
        let p = &mr / BigRational::from_integer(BigInt::from(2));
        let pp1 = &p + BigRational::one();
        if !pp1.is_zero() {
            return Some(Expr::div(
                Expr::pow((**base).clone(), Expr::constant(pp1.clone())),
                Expr::mul(b, Expr::constant(pp1)),
            ));
        }
    }
    // (3) `sqrt((b*u^2 + a)^m)` -> `(b*u^2 + a)^(m/2)` via `irinte`
    if let Expr::Sqrt(inner) = expr
        && let Expr::Pow(base, exp) = inner.as_ref()
        && let Some(mr) = as_const(exp)
        && Rat::is_integer(&mr)
    {
        let p = mr / BigRational::from_integer(BigInt::from(2));
        let norm = Expr::pow((**base).clone(), Expr::constant(p));
        let r = integrate(&norm, var);
        if !contains_integral(&r) {
            return Some(r);
        }
    }
    // (3b) `(b*u + a)^(m/2) / u` for `m in {-3, -1, 1, 3}` via `t = sqrt(b*u + a)` (`#473, #476, #479, #485`)
    {
        let matched: Option<(Expr, i64)> = match expr {
            Expr::Div(num, den) if matches!(den.as_ref(), Expr::Var(v) if v == var) => {
                match num.as_ref() {
                    Expr::Sqrt(q) => {
                        if let Expr::Pow(b, e) = q.as_ref()
                            && as_const(e) == Some(Rat::from_int(3))
                        {
                            Some(((**b).clone(), 3))
                        } else {
                            Some(((**q).clone(), 1))
                        }
                    }
                    Expr::Pow(q, e) => {
                        let r = as_const(e)?;
                        if r == BigRational::new(1.into(), 2.into()) {
                            Some(((**q).clone(), 1))
                        } else if r == BigRational::new((-1).into(), 2.into()) {
                            Some(((**q).clone(), -1))
                        } else if r == BigRational::new((-3).into(), 2.into()) {
                            Some(((**q).clone(), -3))
                        } else if r == BigRational::new(3.into(), 2.into()) {
                            Some(((**q).clone(), 3))
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }
            Expr::Div(num, den) if num.is_one() => {
                if let Expr::Mul(da, db) = den.as_ref() {
                    let rest = if matches!(da.as_ref(), Expr::Var(v) if v == var) {
                        Some(db.as_ref())
                    } else if matches!(db.as_ref(), Expr::Var(v) if v == var) {
                        Some(da.as_ref())
                    } else {
                        None
                    };
                    match rest? {
                        Expr::Sqrt(q) => Some(((**q).clone(), -1)),
                        Expr::Pow(q, e) => {
                            let r = as_const(e)?;
                            if r == BigRational::new(1.into(), 2.into()) {
                                Some(((**q).clone(), -1))
                            } else if r == BigRational::new(3.into(), 2.into()) {
                                Some(((**q).clone(), -3))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    }
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some((lin, m)) = matched
            && let Some((b, a)) = linear_in_symbolic(&lin, var)
            && !a.is_zero()
            && !b.is_zero()
        {
            let t = Expr::sqrt(lin);
            let sq_a = Expr::sqrt(a.clone());
            // I_0 = ∫ 2/(t^2 - a) dt = (1/sqrt(a)) * ln((t - sqrt(a))/(t + sqrt(a)))
            let i0 = Expr::div(
                Expr::ln(Expr::div(
                    Expr::sub(t.clone(), sq_a.clone()),
                    Expr::add(t.clone(), sq_a.clone()),
                )),
                sq_a,
            );
            let res = match m {
                -3 => Expr::div(Expr::add(i0, Expr::div(Expr::int(2), t)), a),
                -1 => i0,
                1 => Expr::add(Expr::mul(Expr::int(2), t), Expr::mul(a, i0)),
                3 => Expr::add(
                    Expr::add(
                        Expr::div(
                            Expr::mul(Expr::int(2), Expr::pow(t.clone(), Expr::int(3))),
                            Expr::int(3),
                        ),
                        Expr::mul(Expr::int(2), Expr::mul(a.clone(), t)),
                    ),
                    Expr::mul(Expr::pow(a, Expr::int(2)), i0),
                ),
                _ => return None,
            };
            return Some(res);
        }
    }
    // (3c) `1 / (sqrt(b*u + a) * (e*u + d))` and `1 / (u * sqrt(b*u + a) * (e*u + d))` (`#520, #521`)
    if let Expr::Div(num, den) = expr
        && num.is_one()
        && let Expr::Mul(da, db) = den.as_ref()
    {
        let mut factors = Vec::new();
        fn fm<'a>(x: &'a Expr, out: &mut Vec<&'a Expr>) {
            if let Expr::Mul(l, r) = x {
                fm(l, out);
                fm(r, out);
            } else {
                out.push(x);
            }
        }
        fm(den, &mut factors);
        let _ = (da, db);
        let mut has_u = false;
        let mut sqrt_lin: Option<&Expr> = None;
        let mut lin_fac: Option<&Expr> = None;
        let mut ok = true;
        for f in factors {
            if matches!(f, Expr::Var(v) if v == var) {
                if has_u {
                    ok = false;
                } else {
                    has_u = true;
                }
            } else if let Expr::Sqrt(inner) = f {
                if sqrt_lin.is_some() {
                    ok = false;
                } else {
                    sqrt_lin = Some(inner.as_ref());
                }
            } else if let Expr::Pow(inner, e) = f
                && as_const(e) == Some(BigRational::new(1.into(), 2.into()))
            {
                if sqrt_lin.is_some() {
                    ok = false;
                } else {
                    sqrt_lin = Some(inner.as_ref());
                }
            } else {
                if lin_fac.is_some() {
                    ok = false;
                } else {
                    lin_fac = Some(f);
                }
            }
        }
        if ok
            && let (Some(sq_q), Some(lf)) = (sqrt_lin, lin_fac)
            && let (Some((b, a)), Some((e, d))) =
                (linear_in_symbolic(sq_q, var), linear_in_symbolic(lf, var))
            && !b.is_zero()
            && !e.is_zero()
        {
            let t = Expr::sqrt(sq_q.clone());
            let det = crate::poly::ratsimp(&Expr::sub(
                Expr::mul(b.clone(), d.clone()),
                Expr::mul(a.clone(), e.clone()),
            ))
            .ok()?;
            if !det.is_zero() {
                // ∫ 2*b / (e*t^2 + det) dt
                let sq_ed = Expr::sqrt(Expr::mul(e.clone(), det.clone()));
                let i_det = Expr::mul(
                    Expr::div(Expr::mul(Expr::int(2), b.clone()), sq_ed),
                    Expr::atan(Expr::div(
                        Expr::mul(e.clone(), t.clone()),
                        Expr::sqrt(Expr::mul(e.clone(), det.clone())),
                    )),
                );
                if !has_u {
                    // #521: ∫ e^(cz) / (sqrt(b*e^(cz)+a)*(e*e^(cz)+d)) dz -> 1/c * i_det
                    return Some(i_det);
                } else if !d.is_zero() && !a.is_zero() {
                    // #520: 1/(u*(e*u+d)) = (1/d) * (1/u - e/(e*u+d))
                    let sq_a = Expr::sqrt(a);
                    let i_a = Expr::div(
                        Expr::ln(Expr::div(
                            Expr::sub(t.clone(), sq_a.clone()),
                            Expr::add(t, sq_a.clone()),
                        )),
                        sq_a,
                    );
                    return Some(Expr::div(
                        Expr::sub(i_a, Expr::mul(e, Expr::div(i_det, b))),
                        d,
                    ));
                }
            }
        }
    }
    // (3d) `1 / (b*u^2 + a)^(m/2)` and `(b*u^2 + a)^(m/2)` via `irinte`
    if let Some(r) = irinte::try_irinte(
        expr,
        var,
        #[cfg(feature = "assume")]
        None,
    ) {
        return Some(r);
    }
    // (4) `1 / (u * (a*u^2 + b*u + c))` and `u / (a*u^2 + b*u + c)`
    if let Expr::Div(num, den) = expr {
        let extract_quad = |q: &Expr| -> Option<(Expr, Expr, Expr)> {
            let d1 = crate::poly::ratsimp(&crate::diff::differentiate(q, var)).ok()?;
            let d2 = crate::poly::ratsimp(&crate::diff::differentiate(&d1, var)).ok()?;
            if d2.is_zero() || !is_constant_wrt(&d2, var) {
                return None;
            }
            let a = crate::poly::ratsimp(&Expr::div(d2, Expr::int(2))).ok()?;
            let b = crate::poly::ratsimp(&Expr::sub(
                d1,
                Expr::mul(Expr::int(2), Expr::mul(a.clone(), Expr::var(var))),
            ))
            .ok()?;
            if !is_constant_wrt(&b, var) {
                return None;
            }
            let c = crate::poly::ratsimp(&Expr::sub(
                q.clone(),
                Expr::add(
                    Expr::mul(a.clone(), Expr::pow(Expr::var(var), Expr::int(2))),
                    Expr::mul(b.clone(), Expr::var(var)),
                ),
            ))
            .ok()?;
            if !is_constant_wrt(&c, var) {
                return None;
            }
            Some((a, b, c))
        };
        let int_inv_quad = |_q: &Expr, a: &Expr, b: &Expr, c: &Expr| -> Expr {
            let disc = Expr::sub(
                Expr::mul(Expr::int(4), Expr::mul(a.clone(), c.clone())),
                Expr::pow(b.clone(), Expr::int(2)),
            );
            let sq_d = Expr::sqrt(disc);
            let lin = Expr::add(
                Expr::mul(Expr::int(2), Expr::mul(a.clone(), Expr::var(var))),
                b.clone(),
            );
            Expr::div(
                Expr::mul(Expr::int(2), Expr::atan(Expr::div(lin, sq_d.clone()))),
                sq_d,
            )
        };
        if matches!(num.as_ref(), Expr::Var(v) if v == var)
            && let Some((a, b, c)) = extract_quad(den)
        {
            let i0 = int_inv_quad(den, &a, &b, &c);
            let t1 = Expr::div(
                Expr::ln((**den).clone()),
                Expr::mul(Expr::int(2), a.clone()),
            );
            let t2 = Expr::mul(Expr::div(b, Expr::mul(Expr::int(2), a)), i0);
            return Some(Expr::sub(t1, t2));
        }
        if num.is_one()
            && let Expr::Mul(da, db) = den.as_ref()
        {
            let q_opt = if matches!(da.as_ref(), Expr::Var(v) if v == var) {
                Some(db.as_ref())
            } else if matches!(db.as_ref(), Expr::Var(v) if v == var) {
                Some(da.as_ref())
            } else {
                None
            };
            if let Some(q) = q_opt
                && let Some((a, b, c)) = extract_quad(q)
                && !c.is_zero()
            {
                let i0 = int_inv_quad(q, &a, &b, &c);
                let inner = Expr::sub(
                    Expr::sub(
                        Expr::ln(Expr::var(var)),
                        Expr::div(Expr::ln(q.clone()), Expr::int(2)),
                    ),
                    Expr::mul(Expr::div(b, Expr::int(2)), i0),
                );
                return Some(Expr::div(inner, c));
            }
        }
    }
    None
}

/// Integrate `expr` with respect to `var` under an optional [`Assumptions`] context,
/// returning a structured [`IntegrationResult`].
#[cfg(feature = "assume")]
pub fn integrate_result_with_assumptions(
    expr: &Expr,
    var: &str,
    assumptions: Option<&Assumptions>,
) -> IntegrationResult {
    if is_proven_non_elementary(expr, var) {
        return IntegrationResult::ProvenNonElementary;
    }
    let res = integrate_with_assumptions(expr, var, assumptions);
    if contains_integral(&res) {
        IntegrationResult::Unsupported("no elementary antiderivative rule matched".to_string())
    } else {
        IntegrationResult::Solved(res)
    }
}

#[cfg(feature = "assume")]
use crate::assume::{Assumptions, Comparison, PredicateResult};

/// Integrate `expr` with respect to `var`, returning an antiderivative or noun.
pub fn integrate(expr: &Expr, var: &str) -> Expr {
    #[cfg(feature = "assume")]
    {
        integrate_with_assumptions(expr, var, None)
    }
    #[cfg(not(feature = "assume"))]
    {
        if crate::cancel::is_cancelled() {
            return noun(expr, var);
        }
        let Some(_guard) = IntegrateDepthGuard::enter() else {
            return noun(expr, var);
        };
        let norm_expr = normalize_real_powers(expr, var);
        let result = integrate_core(&norm_expr, var, None);
        if matches!(&result, Expr::Integral(f, v) if **f == norm_expr && **v == Expr::var(var))
            && let Some(r) = irinte::try_irinte(
                &norm_expr,
                var,
                #[cfg(feature = "assume")]
                None,
            )
        {
            return r;
        }
        if matches!(&result, Expr::Integral(f, v) if **f == norm_expr && **v == Expr::var(var))
            && let Some(r) = try_exp_u_sub(&norm_expr, var)
        {
            return r;
        }
        if matches!(&result, Expr::Integral(f, v) if **f == norm_expr && **v == Expr::var(var))
            && let Some(sub) = risch::try_risch(&norm_expr, var)
        {
            return sub;
        }
        if matches!(&result, Expr::Integral(f, v) if **f == norm_expr && **v == Expr::var(var)) {
            return noun(expr, var);
        }
        result
    }
}

/// Integrate `expr` with respect to `var` with an optional [`Assumptions`] context.
#[cfg(feature = "assume")]
pub fn integrate_with_assumptions(
    expr: &Expr,
    var: &str,
    assumptions: Option<&Assumptions>,
) -> Expr {
    if crate::cancel::is_cancelled() {
        return noun(expr, var);
    }
    let Some(_guard) = IntegrateDepthGuard::enter() else {
        return noun(expr, var);
    };
    let norm_expr = normalize_real_powers(expr, var);
    let result = integrate_core(&norm_expr, var, assumptions);
    if matches!(&result, Expr::Integral(f, v) if **f == norm_expr && **v == Expr::var(var))
        && let Some(r) = irinte::try_irinte(&norm_expr, var, assumptions)
    {
        return r;
    }
    if matches!(&result, Expr::Integral(f, v) if **f == norm_expr && **v == Expr::var(var))
        && let Some(r) = try_exp_u_sub(&norm_expr, var)
    {
        return r;
    }
    if matches!(&result, Expr::Integral(f, v) if **f == norm_expr && **v == Expr::var(var))
        && let Some(sub) = risch::try_risch(&norm_expr, var)
    {
        return sub;
    }
    if matches!(&result, Expr::Integral(f, v) if **f == norm_expr && **v == Expr::var(var)) {
        return noun(expr, var);
    }
    result
}

#[cfg(feature = "assume")]
fn integrate_core(expr: &Expr, var: &str, assumptions: Option<&Assumptions>) -> Expr {
    if crate::cancel::is_cancelled() || is_constant_wrt(expr, var) {
        if crate::cancel::is_cancelled() {
            return noun(expr, var);
        }
        return Expr::mul(expr.clone(), Expr::var(var));
    }
    match expr {
        Expr::Var(name) if name == var => {
            Expr::div(Expr::pow(expr.clone(), Expr::int(2)), Expr::int(2))
        }
        Expr::Add(a, b) => Expr::add(
            integrate_with_assumptions(a, var, assumptions),
            integrate_with_assumptions(b, var, assumptions),
        ),
        Expr::Sub(a, b) => Expr::sub(
            integrate_with_assumptions(a, var, assumptions),
            integrate_with_assumptions(b, var, assumptions),
        ),
        Expr::Neg(a) => Expr::neg(integrate_with_assumptions(a, var, assumptions)),
        Expr::Mul(a, b) => integrate_product(expr, a, b, var, assumptions),
        Expr::Div(a, b) => integrate_quotient(expr, a, b, var),
        Expr::Pow(base, exp) => integrate_pow_with_assumptions(expr, base, exp, var, assumptions),
        Expr::Abs(_) => try_integrate_abs_power(expr, var).unwrap_or_else(|| noun(expr, var)),
        _ => {
            if let Some(r) = sin::integrate_elementary(expr, var) {
                return r;
            }
            if let Some(r) = special::try_integrate_special(expr, var) {
                return r;
            }
            if let Some(r) = hermite::integrate_rational(expr, var) {
                return r;
            }
            if let Some(r) = ibp::try_ibp(expr, var) {
                return r;
            }
            if let Some(r) = sin::try_u_sub(expr, var) {
                return r;
            }
            noun(expr, var)
        }
    }
}

#[cfg(not(feature = "assume"))]
fn integrate_core(expr: &Expr, var: &str, assumptions: Option<()>) -> Expr {
    if crate::cancel::is_cancelled() {
        return noun(expr, var);
    }
    if is_constant_wrt(expr, var) {
        return Expr::mul(expr.clone(), Expr::var(var));
    }
    match expr {
        Expr::Var(name) if name == var => {
            Expr::div(Expr::pow(expr.clone(), Expr::int(2)), Expr::int(2))
        }
        Expr::Add(a, b) => Expr::add(integrate(a, var), integrate(b, var)),
        Expr::Sub(a, b) => Expr::sub(integrate(a, var), integrate(b, var)),
        Expr::Neg(a) => Expr::neg(integrate(a, var)),
        Expr::Mul(a, b) => integrate_product(expr, a, b, var, assumptions),
        Expr::Div(a, b) => integrate_quotient(expr, a, b, var),
        Expr::Pow(base, exp) => integrate_pow(expr, base, exp, var),
        Expr::Abs(_) => try_integrate_abs_power(expr, var).unwrap_or_else(|| noun(expr, var)),
        _ => {
            if let Some(r) = sin::integrate_elementary(expr, var) {
                return r;
            }
            if let Some(r) = special::try_integrate_special(expr, var) {
                return r;
            }
            if let Some(r) = hermite::integrate_rational(expr, var) {
                return r;
            }
            if let Some(r) = ibp::try_ibp(expr, var) {
                return r;
            }
            if let Some(r) = sin::try_u_sub(expr, var) {
                return r;
            }
            noun(expr, var)
        }
    }
}

#[cfg(feature = "assume")]
fn integrate_product(
    expr: &Expr,
    a: &Expr,
    b: &Expr,
    var: &str,
    assumptions: Option<&Assumptions>,
) -> Expr {
    if is_constant_wrt(a, var) {
        return Expr::mul(a.clone(), integrate_with_assumptions(b, var, assumptions));
    }
    if is_constant_wrt(b, var) {
        return Expr::mul(b.clone(), integrate_with_assumptions(a, var, assumptions));
    }
    if let Some(r) = try_integrate_abs_power(expr, var) {
        return r;
    }
    #[cfg(feature = "specfn")]
    if let Some(r) = sin::try_integrate_product_special(expr, var) {
        return r;
    }
    if let Some(r) = ibp::try_ibp(expr, var) {
        return r;
    }
    if let Some(r) = sin::try_u_sub(expr, var) {
        return r;
    }
    // Expand polynomial/distributive products such as x*(x + 1)
    let expanded = crate::poly::expand(expr);
    if expanded != *expr {
        let res = integrate_core(&expanded, var, assumptions);
        if !contains_integral(&res) {
            return res;
        }
    }
    if let Some(r) = sin::integrate_elementary(expr, var) {
        return r;
    }
    if let Some(r) = special::try_integrate_special(expr, var) {
        return r;
    }
    noun(expr, var)
}

#[cfg(not(feature = "assume"))]
fn integrate_product(expr: &Expr, a: &Expr, b: &Expr, var: &str, _assumptions: Option<()>) -> Expr {
    if is_constant_wrt(a, var) {
        return Expr::mul(a.clone(), integrate(b, var));
    }
    if is_constant_wrt(b, var) {
        return Expr::mul(b.clone(), integrate(a, var));
    }
    if let Some(r) = try_integrate_abs_power(expr, var) {
        return r;
    }
    #[cfg(feature = "specfn")]
    if let Some(r) = sin::try_integrate_product_special(expr, var) {
        return r;
    }
    if let Some(r) = ibp::try_ibp(expr, var) {
        return r;
    }
    if let Some(r) = sin::try_u_sub(expr, var) {
        return r;
    }
    let expanded = crate::poly::expand(expr);
    if expanded != *expr {
        let res = integrate_core(&expanded, var, None);
        if !contains_integral(&res) {
            return res;
        }
    }
    if let Some(r) = sin::integrate_elementary(expr, var) {
        return r;
    }
    if let Some(r) = special::try_integrate_special(expr, var) {
        return r;
    }
    noun(expr, var)
}

fn integrate_quotient(expr: &Expr, a: &Expr, b: &Expr, var: &str) -> Expr {
    if is_constant_wrt(b, var) {
        return Expr::div(integrate(a, var), b.clone());
    }
    if is_constant_wrt(a, var) {
        if let Some((coef, _)) = linear_in(b, var)
            && !coef.is_zero()
        {
            return lrt::log_over_linear(a, b, &coef);
        }
        if let Some((coef, _)) = linear_in_symbolic(b, var)
            && !coef.is_zero()
        {
            return Expr::mul(Expr::div(a.clone(), coef), Expr::ln(b.clone()));
        }
        if let Some(r) = integrate_power_denominator(a, b, var) {
            return r;
        }
    }
    if let Some(r) = sin::try_u_sub(expr, var) {
        return r;
    }
    if let Some(r) = hermite::integrate_rational(expr, var) {
        return r;
    }
    if let Some(r) = sin::integrate_elementary(expr, var) {
        return r;
    }
    if let Some(r) = special::try_integrate_special(expr, var) {
        return r;
    }
    noun(expr, var)
}

/// Handle `c / (a x + b)^n` for integer `n >= 2`.
fn integrate_power_denominator(a: &Expr, b: &Expr, var: &str) -> Option<Expr> {
    let Expr::Pow(base, exp) = b else {
        return None;
    };
    if !is_constant_wrt(exp, var) {
        return None;
    }
    let r = as_const(exp)?;
    if !Rat::is_integer(&r) {
        return None;
    }
    let n = r.numer().to_i64()?;
    if n < 2 {
        return None;
    }
    let (coef, _) = linear_in(base, var)?;
    if coef.is_zero() {
        return None;
    }
    let e1 = 1 - n;
    let scale = &coef * BigRational::from_integer(BigInt::from(e1));
    Some(Expr::mul(
        Expr::div(a.clone(), Expr::constant(scale)),
        Expr::pow((**base).clone(), Expr::int(e1)),
    ))
}

#[cfg(feature = "assume")]
fn integrate_pow_with_assumptions(
    expr: &Expr,
    base: &Expr,
    exp: &Expr,
    var: &str,
    assumptions: Option<&Assumptions>,
) -> Expr {
    if is_constant_wrt(exp, var)
        && as_const(exp).is_none()
        && let Some(ctx) = assumptions
        && matches!(base, Expr::Var(v) if v == var)
        && (ctx.is(exp, Comparison::NotEqual, &Expr::int(-1)) == PredicateResult::True
            || ctx.is(exp, Comparison::GreaterThan, &Expr::int(0)) == PredicateResult::True)
    {
        let new_exp = Expr::add(exp.clone(), Expr::int(1));
        return Expr::div(Expr::pow(base.clone(), new_exp.clone()), new_exp);
    }
    integrate_pow(expr, base, exp, var)
}

fn integrate_pow(expr: &Expr, base: &Expr, exp: &Expr, var: &str) -> Expr {
    if is_constant_wrt(exp, var)
        && let Some(n) = as_const(exp)
    {
        if n == Rat::from_int(2) {
            match base {
                Expr::Sin(u) => {
                    if let Some((coef, _)) = linear_in(u, var)
                        && !coef.is_zero()
                    {
                        // ∫ sin(a*x + b)^2 dx = x/2 - sin(2*(a*x + b))/(4*a)
                        let two_u = Expr::mul(Expr::int(2), (**u).clone());
                        let term1 = Expr::div(Expr::var(var), Expr::int(2));
                        let term2 =
                            Expr::div(Expr::sin(two_u), Expr::constant(&coef * Rat::from_int(4)));
                        return Expr::sub(term1, term2);
                    }
                }
                Expr::Cos(u) => {
                    if let Some((coef, _)) = linear_in(u, var)
                        && !coef.is_zero()
                    {
                        // ∫ cos(a*x + b)^2 dx = x/2 + sin(2*(a*x + b))/(4*a)
                        let two_u = Expr::mul(Expr::int(2), (**u).clone());
                        let term1 = Expr::div(Expr::var(var), Expr::int(2));
                        let term2 =
                            Expr::div(Expr::sin(two_u), Expr::constant(&coef * Rat::from_int(4)));
                        return Expr::add(term1, term2);
                    }
                }
                _ => {}
            }
        }
        if let Some((coef, _)) = linear_in(base, var)
            && !coef.is_zero()
        {
            if n == Rat::from_int(-1) {
                return lrt::log_over_linear(&Expr::int(1), base, &coef);
            }
            let new_exp = &n + BigRational::one();
            let scale = &coef * &new_exp;
            return Expr::div(
                Expr::pow(base.clone(), Expr::constant(new_exp)),
                Expr::constant(scale),
            );
        }
        if let Some((coef, _)) = linear_in_symbolic(base, var)
            && !coef.is_zero()
        {
            if n == Rat::from_int(-1) {
                return Expr::div(Expr::ln(base.clone()), coef);
            }
            let new_exp = &n + BigRational::one();
            let scale = Expr::mul(coef, Expr::constant(new_exp.clone()));
            return Expr::div(Expr::pow(base.clone(), Expr::constant(new_exp)), scale);
        }
    }
    if let Some(r) = sin::try_integrate_exp_half_pow(base, exp, var) {
        return r;
    }
    if let Some(r) = sin::integrate_elementary(expr, var) {
        return r;
    }
    #[cfg(feature = "specfn")]
    if let Some(r) = sin::try_integrate_exp_form_expr(expr, var) {
        return r;
    }
    noun(expr, var)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integrates_variable_to_half_square() {
        let x = Expr::var("x");
        assert_eq!(
            integrate(&x, "x"),
            Expr::div(Expr::pow(x, Expr::int(2)), Expr::int(2))
        );
    }

    #[test]
    fn integrates_independent_of_var() {
        let a = Expr::var("a");
        assert_eq!(integrate(&a, "x"), Expr::mul(a, Expr::var("x")));
    }
}
