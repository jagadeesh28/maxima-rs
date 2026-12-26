//! Generalized Hypergeometric function reduction (`hgfred`, `hypergeometric`).
//!
//! Citations:
//! - Maxima 5.50: `src/hyp.lisp` (3,616 LOC) (`$hgfred`, `hgfsimp-exec`, `hypredinc`, `simp2f1`).

use num_traits::ToPrimitive;

use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use crate::simp::{SimpContext, simp_with_ctx};
use crate::specfn::SpecialFnKind;

fn simp(e: Expr) -> Expr {
    simp_with_ctx(&e, &SimpContext::default())
}

fn is_neg_int(e: &Expr) -> Option<usize> {
    match e {
        Expr::Const(r) if Rat::is_integer(r) => {
            let n = r.to_integer().to_i64()?;
            if (-25..=0).contains(&n) {
                Some((-n) as usize)
            } else {
                None
            }
        }
        Expr::Neg(inner) => match inner.as_ref() {
            Expr::Const(r) if Rat::is_integer(r) => {
                let n = r.to_integer().to_i64()?;
                if (0..=25).contains(&n) {
                    Some(n as usize)
                } else {
                    None
                }
            }
            _ => None,
        },
        _ => None,
    }
}

fn is_rat(e: &Expr, num: i64, den: i64) -> bool {
    matches!(e, Expr::Const(r) if *r == BigRational::new(num.into(), den.into()))
}

fn pochhammer(a: &Expr, k: usize) -> Expr {
    let mut acc = Expr::int(1);
    for j in 0..k {
        let factor = if j == 0 {
            a.clone()
        } else {
            Expr::add(a.clone(), Expr::int(j as i64))
        };
        acc = Expr::mul(acc, factor);
    }
    simp(acc)
}

/// Evaluate finite polynomial sum for terminating hypergeometric series where an upper parameter is `-n`.
fn terminating_series(a: &[Expr], b: &[Expr], z: &Expr, n: usize) -> Option<Expr> {
    if n > 20 {
        return None;
    }
    let mut sum = Expr::int(1);
    let mut fact = 1i64;
    for k in 1..=n {
        fact = fact.checked_mul(k as i64)?;
        let mut num = Expr::pow(z.clone(), Expr::int(k as i64));
        for ai in a {
            num = Expr::mul(num, pochhammer(ai, k));
        }
        let mut den = Expr::int(fact);
        for bi in b {
            den = Expr::mul(den, pochhammer(bi, k));
        }
        sum = Expr::add(sum, Expr::div(num, den));
    }
    Some(simp(sum))
}

/// Cancel common parameters between upper list `a` and lower list `b`.
fn cancel_common(a: &[Expr], b: &[Expr]) -> (Vec<Expr>, Vec<Expr>) {
    let mut aa = a.to_vec();
    let mut bb = b.to_vec();
    let mut i = 0;
    while i < aa.len() {
        if let Some(j) = bb
            .iter()
            .position(|x| simp(Expr::sub(x.clone(), aa[i].clone())).is_zero())
        {
            aa.remove(i);
            bb.remove(j);
        } else {
            i += 1;
        }
    }
    (aa, bb)
}

/// Reduce `hgfred(a, b, z)` matching Maxima 5.50 `src/hyp.lisp`.
/// Returns `Some(expr)` when a closed-form reduction is found, or `None` if irreducible.
pub fn hgfred(a: &[Expr], b: &[Expr], z: &Expr) -> Option<Expr> {
    let z_s = simp(z.clone());
    // Trivial case z = 0 => 1
    if z_s.is_zero() {
        return Some(Expr::int(1));
    }
    // Any upper parameter is 0 => 1
    if a.iter().any(|x| simp(x.clone()).is_zero()) {
        return Some(Expr::int(1));
    }

    let (aa, bb) = cancel_common(a, b);
    let aa: Vec<Expr> = aa.into_iter().map(simp).collect();
    let bb: Vec<Expr> = bb.into_iter().map(simp).collect();

    // Check for terminating polynomial (negative integer upper param, no non-positive lower param >= upper)
    for ai in &aa {
        if let Some(n) = is_neg_int(ai)
            && let Some(poly) = terminating_series(&aa, &bb, &z_s, n)
        {
            return Some(poly);
        }
    }

    match (aa.as_slice(), bb.as_slice()) {
        // 0F0(;; z) = exp(z)
        ([], []) => Some(simp(Expr::exp(z_s))),

        // 1F0(a;; z) = (1 - z)^(-a)
        ([a0], []) => Some(simp(Expr::pow(
            Expr::sub(Expr::int(1), z_s),
            Expr::neg(a0.clone()),
        ))),

        // 0F1(; b; z)
        ([], [b0]) => hgfred_0f1(b0, &z_s),

        // 1F1(a; c; z)
        ([a0], [c0]) => hgfred_1f1(a0, c0, &z_s),

        // 2F1(a, b; c; z)
        ([a0, a1], [c0]) => hgfred_2f1(a0, a1, c0, &z_s),

        _ => None,
    }
}

fn is_neg_expr(e: &Expr) -> Option<Expr> {
    match e {
        Expr::Neg(inner) => Some((**inner).clone()),
        Expr::Const(r) if num_traits::Signed::is_negative(r) => Some(Expr::constant(-r)),
        Expr::Mul(a, b) => {
            if let Some(na) = is_neg_expr(a) {
                Some(simp(Expr::mul(na, (**b).clone())))
            } else {
                is_neg_expr(b).map(|nb| simp(Expr::mul((**a).clone(), nb)))
            }
        }
        _ => None,
    }
}

/// ${}_0F_1(; b; z)$ reductions.
fn hgfred_0f1(b: &Expr, z: &Expr) -> Option<Expr> {
    // Check negative argument: 0F1(; b; -x) = x^((1-b)/2) * bessel_j(b-1, 2*sqrt(x)) * gamma(b)
    if let Some(pos_x) = is_neg_expr(z) {
        if is_rat(b, 1, 2) {
            return Some(simp(Expr::cos(Expr::mul(Expr::int(2), Expr::sqrt(pos_x)))));
        }
        if is_rat(b, 3, 2) {
            let s = Expr::mul(Expr::int(2), Expr::sqrt(pos_x));
            return Some(simp(Expr::div(Expr::sin(s.clone()), s)));
        }
        let bm1 = simp(Expr::sub(b.clone(), Expr::int(1)));
        let half_1mb = simp(Expr::div(Expr::sub(Expr::int(1), b.clone()), Expr::int(2)));
        let gamma_b = crate::specfn::gamma::gamma_eval(b)
            .unwrap_or_else(|| Expr::special_fn(SpecialFnKind::Gamma, vec![b.clone()]));
        let bes = Expr::special_fn(
            SpecialFnKind::BesselJ,
            vec![bm1, Expr::mul(Expr::int(2), Expr::sqrt(pos_x.clone()))],
        );
        return Some(simp(Expr::mul(
            Expr::mul(Expr::pow(pos_x, half_1mb), bes),
            gamma_b,
        )));
    }
    // b = 1/2: cosh(2*sqrt(z))
    if is_rat(b, 1, 2) {
        return Some(simp(Expr::cosh(Expr::mul(
            Expr::int(2),
            Expr::sqrt(z.clone()),
        ))));
    }
    // b = 3/2: sinh(2*sqrt(z)) / (2*sqrt(z))
    if is_rat(b, 3, 2) {
        let two_sq = Expr::mul(Expr::int(2), Expr::sqrt(z.clone()));
        return Some(simp(Expr::div(Expr::sinh(two_sq.clone()), two_sq)));
    }
    // b = 5/2: 3 * (2*sqrt(z)*cosh(2*sqrt(z)) - sinh(2*sqrt(z))) / (4*z^(3/2))
    if is_rat(b, 5, 2) {
        let s = Expr::mul(Expr::int(2), Expr::sqrt(z.clone()));
        let num = Expr::mul(
            Expr::int(3),
            Expr::sub(
                Expr::mul(s.clone(), Expr::cosh(s.clone())),
                Expr::sinh(s.clone()),
            ),
        );
        return Some(simp(Expr::div(num, Expr::pow(s, Expr::int(3)))));
    }
    // General 0F1(; b; z) = gamma(b) * z^((1-b)/2) * bessel_i(b-1, 2*sqrt(z))
    let bm1 = simp(Expr::sub(b.clone(), Expr::int(1)));
    let half_1mb = simp(Expr::div(Expr::sub(Expr::int(1), b.clone()), Expr::int(2)));
    let gamma_b = crate::specfn::gamma::gamma_eval(b)
        .unwrap_or_else(|| Expr::special_fn(SpecialFnKind::Gamma, vec![b.clone()]));
    let bes = Expr::special_fn(
        SpecialFnKind::BesselI,
        vec![bm1, Expr::mul(Expr::int(2), Expr::sqrt(z.clone()))],
    );
    Some(simp(Expr::mul(
        Expr::mul(Expr::pow(z.clone(), half_1mb), bes),
        gamma_b,
    )))
}

/// ${}_1F_1(a; c; z)$ (Kummer's confluent hypergeometric $M(a, c, z)$).
fn hgfred_1f1(a: &Expr, c: &Expr, z: &Expr) -> Option<Expr> {
    if simp(Expr::sub(a.clone(), c.clone())).is_zero() {
        return Some(simp(Expr::exp(z.clone())));
    }
    // M(1, 2, z) = (exp(z) - 1) / z
    if a.is_one() && is_rat(c, 2, 1) {
        return Some(simp(Expr::div(
            Expr::sub(Expr::exp(z.clone()), Expr::int(1)),
            z.clone(),
        )));
    }
    // M(1/2, 3/2, -z^2) = sqrt(pi)*erf(z)/(2*z)
    if is_rat(a, 1, 2) && is_rat(c, 3, 2) {
        let half_sqrt_pi = Expr::div(Expr::sqrt(Expr::pi()), Expr::int(2));
        if let Expr::Neg(inner) = z {
            let sq = simp(Expr::sqrt((**inner).clone()));
            return Some(simp(Expr::div(
                Expr::mul(half_sqrt_pi, Expr::erf(sq.clone())),
                sq,
            )));
        }
        let sq = simp(Expr::sqrt(z.clone()));
        return Some(simp(Expr::div(
            Expr::mul(
                half_sqrt_pi,
                Expr::special_fn(SpecialFnKind::Erfi, vec![sq.clone()]),
            ),
            sq,
        )));
    }
    // M(1, 3/2, z) = sqrt(pi)*exp(z)*erf(sqrt(z))/(2*sqrt(z))
    if a.is_one() && is_rat(c, 3, 2) {
        let sq = simp(Expr::sqrt(z.clone()));
        let half_sqrt_pi = Expr::div(Expr::sqrt(Expr::pi()), Expr::int(2));
        return Some(simp(Expr::div(
            Expr::mul(
                Expr::mul(half_sqrt_pi, Expr::exp(z.clone())),
                Expr::erf(sq.clone()),
            ),
            sq,
        )));
    }
    // M(a, a + 1, z) = a * (-z)^(-a) * gamma_incomplete_lower(a, -z)
    if simp(Expr::sub(Expr::sub(c.clone(), a.clone()), Expr::int(1))).is_zero() {
        let w = is_neg_expr(z).unwrap_or_else(|| simp(Expr::neg(z.clone())));
        return Some(simp(Expr::mul(
            Expr::mul(a.clone(), Expr::pow(w.clone(), Expr::neg(a.clone()))),
            Expr::special_fn(SpecialFnKind::GammaIncompleteLower, vec![a.clone(), w]),
        )));
    }
    // M(a, a + 2, -w) = w^(-1-a) * (w*a*(a+1)*gamma_incomplete_lower(a,w) - a*(a+1)*gamma_incomplete_lower(a+1,w))
    if simp(Expr::sub(Expr::sub(c.clone(), a.clone()), Expr::int(2))).is_zero() {
        let w = is_neg_expr(z).unwrap_or_else(|| simp(Expr::neg(z.clone())));
        let ap1 = simp(Expr::add(a.clone(), Expr::int(1)));
        let aa1 = Expr::mul(a.clone(), ap1.clone());
        let g0 = Expr::special_fn(
            SpecialFnKind::GammaIncompleteLower,
            vec![a.clone(), w.clone()],
        );
        let g1 = Expr::special_fn(SpecialFnKind::GammaIncompleteLower, vec![ap1, w.clone()]);
        return Some(simp(Expr::mul(
            Expr::pow(w.clone(), Expr::sub(Expr::int(-1), a.clone())),
            Expr::sub(Expr::mul(Expr::mul(w, aa1.clone()), g0), Expr::mul(aa1, g1)),
        )));
    }
    // M(1, c, z) = (c-1) * exp(z) * z^(1-c) * gamma_incomplete_lower(c-1, z)
    if a.is_one() && !c.is_one() {
        let cm1 = simp(Expr::sub(c.clone(), Expr::int(1)));
        return Some(simp(Expr::mul(
            Expr::mul(cm1.clone(), Expr::exp(z.clone())),
            Expr::mul(
                Expr::pow(z.clone(), Expr::neg(cm1.clone())),
                Expr::special_fn(SpecialFnKind::GammaIncompleteLower, vec![cm1, z.clone()]),
            ),
        )));
    }
    // M(a, 2a, z) = gamma(a + 1/2) * exp(z/2) * (z/4)^(1/2 - a) * bessel_i(a - 1/2, z/2)
    let two_a_minus_c = simp(Expr::sub(Expr::mul(Expr::int(2), a.clone()), c.clone()));
    if two_a_minus_c.is_zero() {
        let half = Expr::constant(BigRational::new(1.into(), 2.into()));
        let order = simp(Expr::sub(a.clone(), half.clone()));
        let g_arg = simp(Expr::add(a.clone(), half.clone()));
        let g = crate::specfn::gamma::gamma_eval(&g_arg)
            .unwrap_or_else(|| Expr::special_fn(SpecialFnKind::Gamma, vec![g_arg]));
        let z2 = simp(Expr::div(z.clone(), Expr::int(2)));
        let z4 = simp(Expr::div(z.clone(), Expr::int(4)));
        let exp_part = Expr::exp(z2.clone());
        let pow_part = Expr::pow(z4, simp(Expr::sub(half, a.clone())));
        let bes = Expr::special_fn(SpecialFnKind::BesselI, vec![order, z2]);
        return Some(simp(Expr::mul(
            Expr::mul(g, exp_part),
            Expr::mul(pow_part, bes),
        )));
    }
    None
}

/// ${}_2F_1(a, b; c; z)$ reductions.
fn hgfred_2f1(a: &Expr, b: &Expr, c: &Expr, z: &Expr) -> Option<Expr> {
    // Try both orderings (a, b) and (b, a) by symmetry
    hgfred_2f1_ordered(a, b, c, z).or_else(|| hgfred_2f1_ordered(b, a, c, z))
}

fn hgfred_2f1_ordered(a: &Expr, b: &Expr, c: &Expr, z: &Expr) -> Option<Expr> {
    // 2F1(1, 1; 2; z) = -log(1 - z) / z
    if a.is_one() && b.is_one() && is_rat(c, 2, 1) {
        return Some(simp(Expr::div(
            Expr::neg(Expr::ln(Expr::sub(Expr::int(1), z.clone()))),
            z.clone(),
        )));
    }
    // 2F1(1/2, 1/2; 3/2; z) = asin(sqrt(z)) / sqrt(z)
    if is_rat(a, 1, 2) && is_rat(b, 1, 2) && is_rat(c, 3, 2) {
        let sq = simp(Expr::sqrt(z.clone()));
        return Some(simp(Expr::div(Expr::asin(sq.clone()), sq)));
    }
    // 2F1(1/2, 1; 3/2; z) = atanh(sqrt(z)) / sqrt(z) = log((1+sqrt(z))/(1-sqrt(z))) / (2*sqrt(z))
    if is_rat(a, 1, 2) && b.is_one() && is_rat(c, 3, 2) {
        let sq = simp(Expr::sqrt(z.clone()));
        return Some(simp(Expr::div(
            Expr::ln(Expr::div(
                Expr::add(Expr::int(1), sq.clone()),
                Expr::sub(Expr::int(1), sq.clone()),
            )),
            Expr::mul(Expr::int(2), sq),
        )));
    }
    // 2F1(1/2, 1/2; 1; z) = 2/%pi * elliptic_kc(z)
    if is_rat(a, 1, 2) && is_rat(b, 1, 2) && c.is_one() {
        return Some(simp(Expr::mul(
            Expr::div(Expr::int(2), Expr::pi()),
            Expr::special_fn(SpecialFnKind::EllipticKc, vec![z.clone()]),
        )));
    }
    // 2F1(-1/2, 1/2; 1; z) = 2/%pi * elliptic_ec(z)
    if is_rat(a, -1, 2) && is_rat(b, 1, 2) && c.is_one() {
        return Some(simp(Expr::mul(
            Expr::div(Expr::int(2), Expr::pi()),
            Expr::special_fn(SpecialFnKind::EllipticEc, vec![z.clone()]),
        )));
    }
    // 2F1(1/2, 1; 2; z) = 2*(1 - sqrt(1 - z)) / z
    if is_rat(a, 1, 2) && b.is_one() && is_rat(c, 2, 1) {
        return Some(simp(Expr::div(
            Expr::mul(
                Expr::int(2),
                Expr::sub(Expr::int(1), Expr::sqrt(Expr::sub(Expr::int(1), z.clone()))),
            ),
            z.clone(),
        )));
    }
    // 2F1(a, a + 1/2; 2a; z) = (1-z)^(-1/2) * ((1 + sqrt(1-z))/2)^(1 - 2a)
    let half = Expr::constant(BigRational::new(1.into(), 2.into()));
    if simp(Expr::sub(Expr::sub(b.clone(), a.clone()), half.clone())).is_zero()
        && simp(Expr::sub(c.clone(), Expr::mul(Expr::int(2), a.clone()))).is_zero()
    {
        let root = Expr::sqrt(Expr::sub(Expr::int(1), z.clone()));
        let base = Expr::div(Expr::add(Expr::int(1), root.clone()), Expr::int(2));
        return Some(simp(Expr::mul(
            Expr::pow(root, Expr::int(-1)),
            Expr::pow(
                base,
                Expr::sub(Expr::int(1), Expr::mul(Expr::int(2), a.clone())),
            ),
        )));
    }
    // 2F1(a, a + 1/2; 2a + 1; z) = ((1 + sqrt(1-z))/2)^(-2a)
    if simp(Expr::sub(Expr::sub(b.clone(), a.clone()), half)).is_zero()
        && simp(Expr::sub(
            c.clone(),
            Expr::add(Expr::mul(Expr::int(2), a.clone()), Expr::int(1)),
        ))
        .is_zero()
    {
        let root = Expr::sqrt(Expr::sub(Expr::int(1), z.clone()));
        let base = Expr::div(Expr::add(Expr::int(1), root), Expr::int(2));
        return Some(simp(Expr::pow(
            base,
            Expr::neg(Expr::mul(Expr::int(2), a.clone())),
        )));
    }
    None
}
