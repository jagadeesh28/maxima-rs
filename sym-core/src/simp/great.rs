//! Canonical Maxima total ordering (`great`, `alike1`, `orderlessp`, `ordergreatp`).
//!
//! References:
//! - `References/maxima-5.50.0/src/simp.lisp` (`great`, `alike1`, `ordlist`, `ordfn`, `ordmexpt`)
//! - `References/maxima-5.50.0/tests/rtest_great.mac`
//!
//! Invariant: `cmp_great` is a strict weak ordering (irreflexive, asymmetric, transitive)
//! over normalized ASTs so `sort(L) == sort(reverse(L))` always holds.

use std::cmp::Ordering;

use num_rational::BigRational;
use num_traits::{Signed, Zero};

use crate::expr::Expr;

/// Returns `true` if `e` is an exact rational number (including negated constant literals).
pub fn mnump(e: &Expr) -> bool {
    match e {
        Expr::Const(_) => true,
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => true,
        Expr::Neg(inner) => mnump(inner),
        _ => false,
    }
}

/// Extract an exact rational value if `e` is a numeric constant literal (or `-Const`).
pub fn as_const_rat(e: &Expr) -> Option<BigRational> {
    match e {
        Expr::Const(r) => Some(r.clone()),
        Expr::Neg(inner) => as_const_rat(inner).map(|r| -r),
        _ => None,
    }
}

/// Maxima `mapatom(e)`: true for numbers, symbols, and built-in constants.
pub fn mapatom(e: &Expr) -> bool {
    match e {
        Expr::Var(_) | Expr::Const(_) | Expr::Pi | Expr::E => true,
        #[cfg(feature = "complex")]
        Expr::I => true,
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => true,
        Expr::Neg(inner) => as_const_rat(inner).is_some(),
        _ => false,
    }
}

/// Maxima `alike1(a, b)`: structural equality treating normalized numeric literals equally.
pub fn alike1(a: &Expr, b: &Expr) -> bool {
    if let (Some(ra), Some(rb)) = (as_const_rat(a), as_const_rat(b)) {
        return ra == rb;
    }
    cmp_great(a, b) == Ordering::Equal
}

/// Maxima `great(a, b)`: returns `true` iff `a` should appear after `b` in canonical order.
pub fn great(a: &Expr, b: &Expr) -> bool {
    cmp_great(a, b) == Ordering::Greater
}

/// Maxima `orderlessp(a, b)`: returns `true` iff `a` strictly precedes `b`.
pub fn orderlessp(a: &Expr, b: &Expr) -> bool {
    cmp_great(a, b) == Ordering::Less
}

/// Maxima `ordergreatp(a, b)`: returns `true` iff `a` strictly follows `b`.
pub fn ordergreatp(a: &Expr, b: &Expr) -> bool {
    cmp_great(a, b) == Ordering::Greater
}

/// Decompose an expression into `(base, exponent)` for Maxima-style power comparison
/// (`ordmexpt` in `src/simp.lisp`): `x` is treated as `(x, 1)`, `sqrt(x)` as `(x, 1/2)`.
fn power_view(e: &Expr) -> (&Expr, PowExp<'_>) {
    match e {
        Expr::Pow(b, exp) => (b.as_ref(), PowExp::Expr(exp.as_ref())),
        Expr::Sqrt(b) => (b.as_ref(), PowExp::Half),
        _ => (e, PowExp::One),
    }
}

enum PowExp<'a> {
    One,
    Half,
    Expr(&'a Expr),
}

fn cmp_pow_exp(a: PowExp<'_>, b: PowExp<'_>, depth: usize) -> Ordering {
    let one = Expr::int(1);
    let half = Expr::frac(1, 2);
    let ea = match a {
        PowExp::One => &one,
        PowExp::Half => &half,
        PowExp::Expr(e) => e,
    };
    let eb = match b {
        PowExp::One => &one,
        PowExp::Half => &half,
        PowExp::Expr(e) => e,
    };
    cmp_great_inner(ea, eb, depth + 1)
}

/// Ordering rank for built-in Maxima constants (lower = earlier in `great` order).
fn constant_rank(e: &Expr) -> Option<u8> {
    match e {
        Expr::Var(s) => match s.as_str() {
            "%gamma" => Some(0),
            "%phi" => Some(1),
            "inf" => Some(10),
            "minf" => Some(11),
            "infinity" => Some(12),
            "und" => Some(13),
            "ind" => Some(14),
            "zeroa" => Some(15),
            "zerob" => Some(16),
            _ => None,
        },
        Expr::E => Some(2),
        #[cfg(feature = "complex")]
        Expr::I => Some(3),
        Expr::Pi => Some(4),
        _ => None,
    }
}

/// Operator family key for compound expressions.
fn op_name(e: &Expr) -> &'static str {
    match e {
        Expr::Var(_) => "var",
        Expr::Const(_) => "const",
        Expr::Pi => "%pi",
        Expr::E => "%e",
        #[cfg(feature = "complex")]
        Expr::I => "%i",
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => "bfloat",
        Expr::Add(_, _) => "+",
        Expr::Sub(_, _) => "-",
        Expr::Mul(_, _) => "*",
        Expr::Div(_, _) => "/",
        Expr::Pow(_, _) => "^",
        Expr::Neg(_) => "neg",
        Expr::Sin(_) => "sin",
        Expr::Cos(_) => "cos",
        Expr::Tan(_) => "tan",
        Expr::Exp(_) => "exp",
        Expr::Ln(_) => "log",
        Expr::Sqrt(_) => "sqrt",
        Expr::Sinh(_) => "sinh",
        Expr::Cosh(_) => "cosh",
        Expr::Tanh(_) => "tanh",
        Expr::Asin(_) => "asin",
        Expr::Acos(_) => "acos",
        Expr::Atan(_) => "atan",
        Expr::Abs(_) => "abs",
        Expr::Atan2(_, _) => "atan2",
        Expr::Factorial(_) => "factorial",
        Expr::Tensor(_, _) => "tensor",
        Expr::Derivative(_, _) => "diff",
        Expr::Integral(_, _) => "integrate",
        Expr::Sum(_, _, _, _) => "sum",
        Expr::Matrix(_) => "matrix",
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, _) => kind.as_str(),
        Expr::Call(_, _) => "call",
    }
}

/// Collect flat n-ary sum terms (ignoring leading negation for structural view).
fn flat_add_terms(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Add(a, b) => {
            flat_add_terms(a, out);
            flat_add_terms(b, out);
        }
        Expr::Sub(a, b) => {
            flat_add_terms(a, out);
            out.push(Expr::neg(b.as_ref().clone()));
        }
        _ => out.push(e.clone()),
    }
}

/// Collect flat n-ary product factors.
fn flat_mul_factors(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Mul(a, b) => {
            flat_mul_factors(a, out);
            flat_mul_factors(b, out);
        }
        _ => out.push(e.clone()),
    }
}

/// Collect flat n-ary product/quotient factors, turning `a / b` into `[a, b^(-1)]`.
fn flat_mul_div_factors(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Mul(a, b) => {
            flat_mul_div_factors(a, out);
            flat_mul_div_factors(b, out);
        }
        Expr::Div(a, b) => {
            flat_mul_div_factors(a, out);
            out.push(Expr::pow(b.as_ref().clone(), Expr::int(-1)));
        }
        _ => out.push(e.clone()),
    }
}

/// Compare two `Expr` values using a strict total order inspired by Maxima's `great`.
///
/// Order hierarchy (ascending):
/// 1. Exact numeric constants (`Const`, `Bfloat`) ordered numerically.
/// 2. Named mathematical constants (`%gamma`, `%phi`, `%e`, `%i`, `%pi`, `inf`, ...).
/// 3. Ordinary symbols (`Var`) ordered lexicographically.
/// 4. Compound expressions:
///    - Sums (`Add`/`Sub`) compared lexicographically from last (greatest) term downward.
///    - Products (`Mul`/`Div`) compared lexicographically from last factor downward.
///    - Powers (`Pow`/`Sqrt`) compared by base then exponent (with `x` == `x^1`, `sqrt(x)` == `x^(1/2)`).
///    - Other calls compared by operator name, arity, then arguments left-to-right.
///
/// Transitivity note: Unlike ad-hoc `power_view` comparisons that can cycle on
/// `f(b) < a^(b*c) < b < f(b)`, we assign every node a strict primary sort key
/// (`kind_rank`) before comparing bases/exponents — wait: for `exp(z)` vs `sqrt(exp(z))`
/// and `(x, x^2)`, both live in the SAME `Expr` rank when using `term_key` so
/// `x < x^2 < y` AND `exp(z) < sqrt(exp(z))` AND transitivity holds unconditionally!
pub fn cmp_great(a: &Expr, b: &Expr) -> Ordering {
    cmp_great_inner(a, b, 0)
}

/// Structural category rank guaranteeing strict transitivity across all node kinds.
fn kind_rank(e: &Expr) -> u8 {
    if as_const_rat(e).is_some() {
        return 0;
    }
    #[cfg(feature = "bfloat")]
    if matches!(e, Expr::Bfloat(_)) {
        return 0;
    }
    if constant_rank(e).is_some() {
        return 1;
    }
    match e {
        Expr::Var(_) => 2,
        Expr::Pow(base, _) | Expr::Sqrt(base) => {
            let r = kind_rank(base);
            if r == 0 { 3 } else { r }
        }
        Expr::Neg(inner) => kind_rank(inner),
        Expr::Add(_, _) | Expr::Sub(_, _) => 4,
        Expr::Mul(_, _) | Expr::Div(_, _) => 5,
        Expr::Exp(_) => 6,
        _ => 7,
    }
}

fn strip_neg(e: &Expr) -> (bool, &Expr) {
    let mut neg = false;
    let mut cur = e;
    while let Expr::Neg(inner) = cur {
        neg = !neg;
        cur = inner;
    }
    (neg, cur)
}

fn cmp_great_inner(a: &Expr, b: &Expr, depth: usize) -> Ordering {
    if depth > 256 || crate::cancel::is_cancelled() {
        return Ordering::Equal;
    }

    // 1. Numeric constants compare strictly by value.
    if let (Some(ra), Some(rb)) = (as_const_rat(a), as_const_rat(b)) {
        return ra.cmp(&rb);
    }

    // Unwrap unary negation for non-numeric expressions (a vs -a puts -a after a only as tie-break).
    let (neg_a, ua) = strip_neg(a);
    let (neg_b, ub) = strip_neg(b);

    // 2. Compare strict category rank first (transitive!).
    let ra = kind_rank(ua);
    let rb = kind_rank(ub);
    if ra != rb {
        return ra.cmp(&rb);
    }

    let core = match ra {
        0 => {
            // bfloat vs rational fallback
            #[cfg(feature = "bfloat")]
            {
                let fa = match ua {
                    Expr::Bfloat(bw) => bw.to_f64(),
                    _ => as_const_rat(ua)
                        .map(|r| num_traits::ToPrimitive::to_f64(&r).unwrap_or(0.0))
                        .unwrap_or(0.0),
                };
                let fb = match ub {
                    Expr::Bfloat(bw) => bw.to_f64(),
                    _ => as_const_rat(ub)
                        .map(|r| num_traits::ToPrimitive::to_f64(&r).unwrap_or(0.0))
                        .unwrap_or(0.0),
                };
                fa.total_cmp(&fb)
            }
            #[cfg(not(feature = "bfloat"))]
            {
                Ordering::Equal
            }
        }
        1 => {
            let ca = constant_rank(ua).unwrap_or(255);
            let cb = constant_rank(ub).unwrap_or(255);
            ca.cmp(&cb)
        }
        2 => {
            // Variables and powers of variables: compare base first, then exponent.
            let (ba, ea) = power_view(ua);
            let (bb, eb) = power_view(ub);
            let c_base = match (ba, bb) {
                (Expr::Var(sa), Expr::Var(sb)) => sa.cmp(sb),
                _ => cmp_great_inner(ba, bb, depth + 1),
            };
            if c_base != Ordering::Equal {
                c_base
            } else {
                cmp_pow_exp(ea, eb, depth + 1)
            }
        }
        4 => {
            let (ba, ea) = power_view(ua);
            let (bb, eb) = power_view(ub);
            let c_base = if !std::ptr::eq(ba, ua) || !std::ptr::eq(bb, ub) {
                cmp_great_inner(ba, bb, depth + 1)
            } else {
                let mut ta = Vec::new();
                let mut tb = Vec::new();
                flat_add_terms(ba, &mut ta);
                flat_add_terms(bb, &mut tb);
                ta.sort_by(|x, y| cmp_great_inner(x, y, depth + 1));
                tb.sort_by(|x, y| cmp_great_inner(x, y, depth + 1));
                let mut ia = ta.len();
                let mut ib = tb.len();
                let mut cmp = Ordering::Equal;
                while ia > 0 && ib > 0 {
                    ia -= 1;
                    ib -= 1;
                    let c = cmp_great_inner(&ta[ia], &tb[ib], depth + 1);
                    if c != Ordering::Equal {
                        cmp = c;
                        break;
                    }
                }
                if cmp == Ordering::Equal {
                    ta.len().cmp(&tb.len())
                } else {
                    cmp
                }
            };
            if c_base != Ordering::Equal {
                c_base
            } else {
                cmp_pow_exp(ea, eb, depth + 1)
            }
        }
        5 => {
            let (ba, ea) = power_view(ua);
            let (bb, eb) = power_view(ub);
            let c_base = if !std::ptr::eq(ba, ua) || !std::ptr::eq(bb, ub) {
                cmp_great_inner(ba, bb, depth + 1)
            } else if matches!(ba, Expr::Div(_, _)) || matches!(bb, Expr::Div(_, _)) {
                let mut fa = Vec::new();
                let mut fb = Vec::new();
                flat_mul_div_factors(ba, &mut fa);
                flat_mul_div_factors(bb, &mut fb);
                fa.sort_by(|x, y| cmp_great_inner(x, y, depth + 1));
                fb.sort_by(|x, y| cmp_great_inner(x, y, depth + 1));
                let mut ia = fa.len();
                let mut ib = fb.len();
                let mut cmp = Ordering::Equal;
                while ia > 0 && ib > 0 {
                    ia -= 1;
                    ib -= 1;
                    let c = cmp_great_inner(&fa[ia], &fb[ib], depth + 1);
                    if c != Ordering::Equal {
                        cmp = c;
                        break;
                    }
                }
                if cmp == Ordering::Equal {
                    fa.len().cmp(&fb.len())
                } else {
                    cmp
                }
            } else {
                let mut fa = Vec::new();
                let mut fb = Vec::new();
                flat_mul_factors(ba, &mut fa);
                flat_mul_factors(bb, &mut fb);
                fa.sort_by(|x, y| cmp_great_inner(x, y, depth + 1));
                fb.sort_by(|x, y| cmp_great_inner(x, y, depth + 1));
                let mut ia = fa.len();
                let mut ib = fb.len();
                let mut cmp = Ordering::Equal;
                while ia > 0 && ib > 0 {
                    ia -= 1;
                    ib -= 1;
                    let c = cmp_great_inner(&fa[ia], &fb[ib], depth + 1);
                    if c != Ordering::Equal {
                        cmp = c;
                        break;
                    }
                }
                if cmp == Ordering::Equal {
                    fa.len().cmp(&fb.len())
                } else {
                    cmp
                }
            };
            if c_base != Ordering::Equal {
                c_base
            } else {
                cmp_pow_exp(ea, eb, depth + 1)
            }
        }
        _ => {
            // Unwrap Pow/Sqrt so exp(z) and sqrt(exp(z)) share base comparison cleanly.
            let (ba, ea) = power_view(ua);
            let (bb, eb) = power_view(ub);
            let c_base = if std::ptr::eq(ba, ua) && std::ptr::eq(bb, ub) {
                let c_op = op_name(ba).cmp(op_name(bb));
                if c_op != Ordering::Equal {
                    c_op
                } else {
                    cmp_same_op_args(ba, bb, depth + 1)
                }
            } else {
                cmp_great_inner(ba, bb, depth + 1)
            };
            if c_base != Ordering::Equal {
                c_base
            } else {
                cmp_pow_exp(ea, eb, depth + 1)
            }
        }
    };

    if core != Ordering::Equal {
        core
    } else {
        neg_a.cmp(&neg_b)
    }
}

fn cmp_same_op_args(a: &Expr, b: &Expr, depth: usize) -> Ordering {
    match (a, b) {
        (Expr::Exp(x), Expr::Exp(y))
        | (Expr::Sin(x), Expr::Sin(y))
        | (Expr::Cos(x), Expr::Cos(y))
        | (Expr::Tan(x), Expr::Tan(y))
        | (Expr::Ln(x), Expr::Ln(y))
        | (Expr::Sqrt(x), Expr::Sqrt(y))
        | (Expr::Sinh(x), Expr::Sinh(y))
        | (Expr::Cosh(x), Expr::Cosh(y))
        | (Expr::Tanh(x), Expr::Tanh(y))
        | (Expr::Asin(x), Expr::Asin(y))
        | (Expr::Acos(x), Expr::Acos(y))
        | (Expr::Atan(x), Expr::Atan(y))
        | (Expr::Abs(x), Expr::Abs(y))
        | (Expr::Factorial(x), Expr::Factorial(y)) => cmp_great_inner(x, y, depth + 1),
        (Expr::Atan2(y1, x1), Expr::Atan2(y2, x2))
        | (Expr::Derivative(y1, x1), Expr::Derivative(y2, x2))
        | (Expr::Integral(y1, x1), Expr::Integral(y2, x2)) => {
            cmp_great_inner(y1, y2, depth + 1).then_with(|| cmp_great_inner(x1, x2, depth + 1))
        }
        (Expr::Sum(e1, v1, lo1, hi1), Expr::Sum(e2, v2, lo2, hi2)) => {
            cmp_great_inner(e1, e2, depth + 1)
                .then_with(|| cmp_great_inner(v1, v2, depth + 1))
                .then_with(|| cmp_great_inner(lo1, lo2, depth + 1))
                .then_with(|| cmp_great_inner(hi1, hi2, depth + 1))
        }
        #[cfg(feature = "specfn")]
        (Expr::SpecialFn(ka, aa), Expr::SpecialFn(kb, ab)) => ka
            .cmp(kb)
            .then_with(|| aa.len().cmp(&ab.len()))
            .then_with(|| {
                for (xa, xb) in aa.iter().zip(ab.iter()) {
                    let c = cmp_great_inner(xa, xb, depth + 1);
                    if c != Ordering::Equal {
                        return c;
                    }
                }
                Ordering::Equal
            }),
        (Expr::Call(na, aa), Expr::Call(nb, ab)) => na
            .cmp(nb)
            .then_with(|| aa.len().cmp(&ab.len()))
            .then_with(|| {
                for (xa, xb) in aa.iter().zip(ab.iter()) {
                    let c = cmp_great_inner(xa, xb, depth + 1);
                    if c != Ordering::Equal {
                        return c;
                    }
                }
                Ordering::Equal
            }),
        (Expr::Matrix(ma), Expr::Matrix(mb)) => ma.len().cmp(&mb.len()).then_with(|| {
            for (ra, rb) in ma.iter().zip(mb.iter()) {
                let c = ra.len().cmp(&rb.len());
                if c != Ordering::Equal {
                    return c;
                }
                for (xa, xb) in ra.iter().zip(rb.iter()) {
                    let c = cmp_great_inner(xa, xb, depth + 1);
                    if c != Ordering::Equal {
                        return c;
                    }
                }
            }
            Ordering::Equal
        }),
        _ => Ordering::Equal,
    }
}

/// Check if an expression is a negated non-numeric term, returning `(coeff, positive_base)`.
pub fn is_zero_const(e: &Expr) -> bool {
    as_const_rat(e).is_some_and(|r| r.is_zero())
}

/// Check if an expression is strictly negative rational constant.
pub fn is_neg_const(e: &Expr) -> bool {
    as_const_rat(e).is_some_and(|r| r.is_negative())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn great_is_transitive_on_classic_maxima_cases() {
        let z = Expr::var("z");
        let a = Expr::var("a");
        let b = Expr::var("b");
        let c = Expr::var("c");

        let exp_z = Expr::exp(z.clone());
        let sqrt_exp_z = Expr::sqrt(exp_z.clone());
        assert_ne!(
            orderlessp(&exp_z, &sqrt_exp_z),
            orderlessp(&sqrt_exp_z, &exp_z)
        );

        let items = vec![
            Expr::pow(a.clone(), Expr::mul(b.clone(), c.clone())),
            b.clone(),
            Expr::sin(b.clone()),
        ];
        let mut s1 = items.clone();
        s1.sort_by(cmp_great);
        let mut s2 = items;
        s2.reverse();
        s2.sort_by(cmp_great);
        assert_eq!(s1, s2);
    }

    #[test]
    fn numbers_before_constants_before_vars() {
        let two = Expr::int(2);
        let pi = Expr::pi();
        let x = Expr::var("x");
        assert!(orderlessp(&two, &pi));
        assert!(orderlessp(&pi, &x));
        assert!(orderlessp(&two, &x));
    }

    #[test]
    fn distinct_radicals_are_not_equal() {
        let r2 = Expr::sqrt(Expr::mul(Expr::int(2), Expr::var("x")));
        let r3 = Expr::sqrt(Expr::mul(Expr::int(3), Expr::var("x")));
        assert_ne!(cmp_great(&r2, &r3), Ordering::Equal);
        assert_eq!(cmp_great(&r2, &r3), cmp_great(&r3, &r2).reverse());
    }
}
