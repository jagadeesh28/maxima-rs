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
    hgfred_inner(a, b, z, 0)
}

fn hgfred_inner(a: &[Expr], b: &[Expr], z: &Expr, depth: usize) -> Option<Expr> {
    if crate::cancel::is_cancelled() || depth > 5 {
        return None;
    }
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

    // Universal differential reduction: if a_i - b_j = n (integer 1..=3),
    // pFq(b+n, a'; b, b'; z) = (1 + (z/b) * d/dz) pFq(b+n, a'; b+1, b'; z)
    // and when n == 1, b+1 cancels with a_i leaving (p-1)F(q-1)(a'; b'; z).
    if depth < 2 && aa.len() <= 4 && bb.len() <= 4 {
        for i in 0..aa.len() {
            for j in 0..bb.len() {
                let diff = simp(Expr::sub(aa[i].clone(), bb[j].clone()));
                if let Expr::Const(r) = &diff
                    && Rat::is_integer(r)
                    && let Ok(n) = usize::try_from(r.to_integer())
                    && (1..=3).contains(&n)
                    && !bb[j].is_zero()
                    && is_neg_int(&bb[j]).is_none()
                {
                    let mut a_next = aa.clone();
                    let mut b_next = bb.clone();
                    let bj = bb[j].clone();
                    if n == 1 {
                        a_next.remove(i);
                        b_next.remove(j);
                    } else {
                        b_next[j] = simp(Expr::add(bj.clone(), Expr::int(1)));
                    }
                    let dummy = "__hyp_z";
                    let z_var = Expr::var(dummy);
                    if let Some(sub) = hgfred_inner(&a_next, &b_next, &z_var, depth + 1)
                        && sub.node_count() <= 48
                    {
                        let d_sub = crate::diff::differentiate(&sub, dummy);
                        let stepped = simp(Expr::add(sub, Expr::mul(Expr::div(z_var, bj), d_sub)));
                        return Some(simp(subst_var(&stepped, dummy, &z_s)));
                    }
                }
            }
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
        let half_1mb = simp(Expr::add(
            Expr::constant(BigRational::new(1.into(), 2.into())),
            Expr::mul(
                Expr::constant(BigRational::new((-1).into(), 2.into())),
                b.clone(),
            ),
        ));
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
    let half_1mb = simp(Expr::add(
        Expr::constant(BigRational::new(1.into(), 2.into())),
        Expr::mul(
            Expr::constant(BigRational::new((-1).into(), 2.into())),
            b.clone(),
        ),
    ));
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
    // Kummer's 1st transformation for terminating c - a = -n (0 <= n <= 12):
    // M(a, c, z) = exp(z) * M(c - a, c, -z)
    let c_minus_a = simp(Expr::sub(c.clone(), a.clone()));
    if let Some(n) = is_neg_int(&c_minus_a)
        && n <= 12
        && let Some(poly) = terminating_series(
            &[c_minus_a],
            std::slice::from_ref(c),
            &simp(Expr::neg(z.clone())),
            n,
        )
    {
        return Some(simp(Expr::mul(Expr::exp(z.clone()), poly)));
    }
    // M(a, 2a, z) = gamma(a + 1/2) * exp(z/2) * (z/4)^(1/2 - a) * bessel_i(a - 1/2, z/2)
    // Placed BEFORE the terminating gen_laguerre rule so hgfred([-n], [-2*n], 2*%i*z) emits Bessel!
    let two_a_minus_c = simp(crate::poly::expand(&Expr::sub(
        Expr::mul(Expr::int(2), a.clone()),
        c.clone(),
    )));
    if two_a_minus_c.is_zero() {
        let half = Expr::constant(BigRational::new(1.into(), 2.into()));
        let order = simp(Expr::sub(a.clone(), half.clone()));
        let g_arg = simp(Expr::add(a.clone(), half.clone()));
        let g = crate::specfn::gamma::gamma_eval(&g_arg)
            .unwrap_or_else(|| Expr::special_fn(SpecialFnKind::Gamma, vec![g_arg]));
        let z2 = simp(Expr::div(z.clone(), Expr::int(2)));
        let half_order = simp(crate::poly::expand(&Expr::mul(half.clone(), order.clone())));
        let emit_four_pow = |exp: Expr| -> Expr {
            // Rewrite 4^(1/4 + r) -> sqrt(2) * 4^r and 4^(-1/4 + r) -> 4^r / sqrt(2)
            let quarter = BigRational::new(1.into(), 4.into());
            let neg_quarter = BigRational::new((-1).into(), 4.into());
            if let Expr::Add(a, b) = &exp {
                if matches!(a.as_ref(), Expr::Const(r) if *r == quarter) {
                    return Expr::mul(
                        Expr::sqrt(Expr::int(2)),
                        Expr::pow(Expr::int(4), (**b).clone()),
                    );
                }
                if matches!(b.as_ref(), Expr::Const(r) if *r == quarter) {
                    return Expr::mul(
                        Expr::sqrt(Expr::int(2)),
                        Expr::pow(Expr::int(4), (**a).clone()),
                    );
                }
                if matches!(a.as_ref(), Expr::Const(r) if *r == neg_quarter) {
                    return Expr::div(
                        Expr::pow(Expr::int(4), (**b).clone()),
                        Expr::sqrt(Expr::int(2)),
                    );
                }
                if matches!(b.as_ref(), Expr::Const(r) if *r == neg_quarter) {
                    return Expr::div(
                        Expr::pow(Expr::int(4), (**a).clone()),
                        Expr::sqrt(Expr::int(2)),
                    );
                }
            }
            Expr::pow(Expr::int(4), exp)
        };
        // Check if z/2 = %i * w -> bessel_j(order, w)
        #[cfg(feature = "complex")]
        if let Some(w) = extract_imag_factor(&z2) {
            let exp_part = Expr::exp(z2);
            let pow_part = Expr::pow(w.clone(), simp(Expr::neg(order.clone())));
            let factor = emit_four_pow(half_order);
            let bes = Expr::special_fn(SpecialFnKind::BesselJ, vec![order, w]);
            return Some(simp(Expr::mul(
                Expr::mul(Expr::mul(factor, pow_part), exp_part),
                Expr::mul(bes, g),
            )));
        }
        // Check if z/2 = w: emit Maxima `hyp.lisp` canonical forms for 4^(order/2) * w^(-order)
        let exp_part = Expr::exp(z2.clone());
        let half_rat = BigRational::new(1.into(), 2.into());
        let neg_half_rat = BigRational::new((-1).into(), 2.into());
        if matches!(a, Expr::Const(r) if *r == half_rat) {
            // M(1/2, 1, z) = exp(z/2) * bessel_i(0, z/2)
            let bes = Expr::special_fn(SpecialFnKind::BesselI, vec![Expr::int(0), z2]);
            return Some(simp(Expr::mul(exp_part, bes)));
        }
        let x_half_opt = match &z2 {
            Expr::Div(x_num, two) if *two.as_ref() == Expr::int(2) => Some(x_num.as_ref().clone()),
            Expr::Mul(c, x_num) if matches!(c.as_ref(), Expr::Const(r) if *r == half_rat) => {
                Some(x_num.as_ref().clone())
            }
            Expr::Mul(c, x_num) if matches!(c.as_ref(), Expr::Const(r) if *r == neg_half_rat) => {
                Some(x_num.as_ref().clone())
            }
            _ => None,
        };
        let pow_part = if let Some(x_num) = x_half_opt {
            Expr::mul(
                Expr::mul(
                    Expr::constant(half_rat),
                    Expr::pow(Expr::int(16), simp(Expr::mul(half.clone(), a.clone()))),
                ),
                Expr::pow(x_num, simp(Expr::sub(half, a.clone()))),
            )
        } else {
            Expr::mul(
                emit_four_pow(half_order),
                Expr::pow(z2.clone(), simp(Expr::neg(order.clone()))),
            )
        };
        let bes = Expr::special_fn(SpecialFnKind::BesselI, vec![order, z2]);
        return Some(simp(Expr::mul(
            Expr::mul(Expr::mul(pow_part, exp_part), bes),
            g,
        )));
    }
    // 1F1(-n; 1/2; z) = ((-1)^n * n! / (2n)!) * hermite(2*n, sqrt(z))
    // 1F1(-n; 3/2; z) = ((-1)^n * n! / (2*(2n+1)!)) * hermite(2*n+1, sqrt(z)) / sqrt(z)
    if let Expr::Neg(n_expr) = a {
        let n = n_expr.as_ref().clone();
        if is_rat(c, 1, 2) {
            let two_n = simp(Expr::mul(Expr::int(2), n.clone()));
            let coeff = Expr::div(
                Expr::mul(Expr::pow(Expr::int(-1), n.clone()), Expr::factorial(n)),
                Expr::factorial(two_n.clone()),
            );
            let h = Expr::special_fn(
                SpecialFnKind::HermiteH,
                vec![two_n, simp(Expr::sqrt(z.clone()))],
            );
            return Some(simp(Expr::mul(coeff, h)));
        }
        if is_rat(c, 3, 2) {
            let two_np1 = simp(Expr::add(Expr::mul(Expr::int(2), n.clone()), Expr::int(1)));
            let sq = simp(Expr::sqrt(z.clone()));
            let coeff = Expr::div(
                Expr::mul(Expr::pow(Expr::int(-1), n.clone()), Expr::factorial(n)),
                Expr::mul(Expr::int(2), Expr::factorial(two_np1.clone())),
            );
            let h = Expr::special_fn(SpecialFnKind::HermiteH, vec![two_np1, sq.clone()]);
            return Some(simp(Expr::div(Expr::mul(coeff, h), sq)));
        }
        // 1F1(-n; b; z) = n! * gamma(b) / gamma(b + n) * gen_laguerre(n, b - 1, z)
        let bm1 = simp(Expr::sub(c.clone(), Expr::int(1)));
        let bpn = simp(Expr::add(c.clone(), n.clone()));
        let gamma_b = crate::specfn::gamma::gamma_eval(c)
            .unwrap_or_else(|| Expr::special_fn(SpecialFnKind::Gamma, vec![c.clone()]));
        let gamma_bpn = crate::specfn::gamma::gamma_eval(&bpn)
            .unwrap_or_else(|| Expr::special_fn(SpecialFnKind::Gamma, vec![bpn]));
        let lag = Expr::Call("gen_laguerre".to_string(), vec![n.clone(), bm1, z.clone()]);
        return Some(simp(Expr::div(
            Expr::mul(Expr::mul(lag, Expr::factorial(n)), gamma_b),
            gamma_bpn,
        )));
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
        if let Some(pos) = is_neg_expr(z) {
            let sq = simp(Expr::sqrt(pos));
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
    // M(1, 3/2, -w) = sqrt(pi)*exp(-w)*erfi(sqrt(w))/(2*sqrt(w))
    if a.is_one() && is_rat(c, 3, 2) {
        let half_sqrt_pi = Expr::div(Expr::sqrt(Expr::pi()), Expr::int(2));
        if let Some(w) = is_neg_expr(z) {
            let sq = simp(Expr::sqrt(w));
            return Some(simp(Expr::div(
                Expr::mul(
                    Expr::mul(half_sqrt_pi, Expr::exp(z.clone())),
                    Expr::special_fn(SpecialFnKind::Erfi, vec![sq.clone()]),
                ),
                sq,
            )));
        }
        let sq = simp(Expr::sqrt(z.clone()));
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
    // Differential stepping for M(a, c, z) when a = m + c/2 with integer m in 1..=3
    // M(a, c, z) = (1/(a-1)) * ((a-1) + z * d/dz) M(a-1, c, z)
    if let Expr::Const(ra) = a
        && let Expr::Const(rc) = c
    {
        let diff = ra - rc / BigRational::from_integer(2.into());
        if Rat::is_integer(&diff)
            && let Some(m) = diff.to_integer().to_i64()
            && (1..=3).contains(&m)
        {
            let am1 = simp(Expr::sub(a.clone(), Expr::int(1)));
            if !am1.is_zero() {
                let dummy = "__hyp_1f1_z";
                let zv = Expr::var(dummy);
                if let Some(sub) = hgfred_1f1(&am1, c, &zv) {
                    let d_sub = crate::diff::differentiate(&sub, dummy);
                    let res = simp(Expr::div(
                        Expr::add(Expr::mul(am1.clone(), sub), Expr::mul(zv, d_sub)),
                        am1,
                    ));
                    return Some(simp(subst_var(&res, dummy, z)));
                }
            }
        }
    }
    None
}

#[cfg(feature = "complex")]
fn extract_imag_factor(e: &Expr) -> Option<Expr> {
    if matches!(e, Expr::I) {
        return Some(Expr::int(1));
    }
    if let Expr::Mul(a, b) = e {
        if matches!(a.as_ref(), Expr::I) {
            return Some((**b).clone());
        }
        if matches!(b.as_ref(), Expr::I) {
            return Some((**a).clone());
        }
        if let Some(ra) = extract_imag_factor(a) {
            return Some(simp(Expr::mul(ra, (**b).clone())));
        }
        if let Some(rb) = extract_imag_factor(b) {
            return Some(simp(Expr::mul((**a).clone(), rb)));
        }
    }
    None
}

/// ${}_2F_1(a, b; c; z)$ reductions.
fn hgfred_2f1(a: &Expr, b: &Expr, c: &Expr, z: &Expr) -> Option<Expr> {
    hgfred_2f1_inner(a, b, c, z, 0)
}

fn hgfred_2f1_inner(a: &Expr, b: &Expr, c: &Expr, z: &Expr, depth: usize) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    // Check terminating polynomial in Euler's transform: c-a or c-b is -n
    let cma = simp(Expr::sub(c.clone(), a.clone()));
    let cmb = simp(Expr::sub(c.clone(), b.clone()));
    if let Some(n) = is_neg_int(&cma)
        && n <= 12
        && let Some(poly) =
            terminating_series(&[cma.clone(), cmb.clone()], std::slice::from_ref(c), z, n)
    {
        let exp = simp(Expr::sub(Expr::sub(c.clone(), a.clone()), b.clone()));
        return Some(simp(Expr::mul(
            Expr::pow(Expr::sub(Expr::int(1), z.clone()), exp),
            poly,
        )));
    }
    if let Some(n) = is_neg_int(&cmb)
        && n <= 12
        && let Some(poly) =
            terminating_series(&[cma.clone(), cmb.clone()], std::slice::from_ref(c), z, n)
    {
        let exp = simp(Expr::sub(Expr::sub(c.clone(), a.clone()), b.clone()));
        return Some(simp(Expr::mul(
            Expr::pow(Expr::sub(Expr::int(1), z.clone()), exp),
            poly,
        )));
    }

    // Try direct closed-form reductions in both (a, b) and (b, a) orderings
    if let Some(res) = hgfred_2f1_ordered(a, b, c, z).or_else(|| hgfred_2f1_ordered(b, a, c, z)) {
        return Some(res);
    }

    if depth >= 2 {
        return None;
    }

    // Euler's transformation: 2F1(a, b; c; z) = (1 - z)^(c - a - b) * 2F1(c - a, c - b; c; z)
    if depth == 0
        && let Some(sub) =
            hgfred_2f1_ordered(&cma, &cmb, c, z).or_else(|| hgfred_2f1_ordered(&cmb, &cma, c, z))
    {
        let exp = simp(Expr::sub(Expr::sub(c.clone(), a.clone()), b.clone()));
        return Some(simp(Expr::mul(
            Expr::pow(Expr::sub(Expr::int(1), z.clone()), exp),
            sub,
        )));
    }

    // Gauss contiguous stepping for half-integer / integer rational (a, b, c)
    let is_half_int = |e: &Expr| -> Option<i64> {
        if let Expr::Const(r) = e {
            let two_r = r * BigRational::from_integer(2.into());
            if Rat::is_integer(&two_r) {
                return two_r.to_integer().to_i64();
            }
        }
        None
    };
    if let (Some(ta), Some(tb), Some(tc)) = (is_half_int(a), is_half_int(b), is_half_int(c))
        && tc > 0
    {
        let dummy = "__hyp_g";
        let zv = Expr::var(dummy);
        // Raise a > 1: F(a, b; c; z) = (1/(a-1)) * ((a-1) + z*d/dz) F(a-1, b; c; z)
        if ta > 2 {
            let am1 = simp(Expr::sub(a.clone(), Expr::int(1)));
            if !am1.is_zero()
                && let Some(sub) = hgfred_2f1_inner(&am1, b, c, &zv, depth + 1)
            {
                let d_sub = crate::diff::differentiate(&sub, dummy);
                let res = simp(Expr::div(
                    Expr::add(Expr::mul(am1.clone(), sub), Expr::mul(zv, d_sub)),
                    am1,
                ));
                return Some(simp(subst_var(&res, dummy, z)));
            }
        }
        // Raise b > 1 symmetrically
        if tb > 2 {
            let bm1 = simp(Expr::sub(b.clone(), Expr::int(1)));
            if !bm1.is_zero()
                && let Some(sub) = hgfred_2f1_inner(a, &bm1, c, &zv, depth + 1)
            {
                let d_sub = crate::diff::differentiate(&sub, dummy);
                let res = simp(Expr::div(
                    Expr::add(Expr::mul(bm1.clone(), sub), Expr::mul(zv, d_sub)),
                    bm1,
                ));
                return Some(simp(subst_var(&res, dummy, z)));
            }
        }
        // Lower c < 1 (when c != 1/2): F(a, b; c; z) = (1/c) * (c + z*d/dz) F(a, b; c+1; z)
        if tc > 0 && tc < 2 && tc != 1 {
            let cp1 = simp(Expr::add(c.clone(), Expr::int(1)));
            if let Some(sub) = hgfred_2f1_inner(a, b, &cp1, &zv, depth + 1) {
                let d_sub = crate::diff::differentiate(&sub, dummy);
                let res = simp(Expr::div(
                    Expr::add(Expr::mul(c.clone(), sub), Expr::mul(zv, d_sub)),
                    c.clone(),
                ));
                return Some(simp(subst_var(&res, dummy, z)));
            }
        }
        // Raise c > 2 using Gauss contiguous relation:
        // F(a,b;c;z) = -[(c-1)*(c-2)*(z-1)*F(c-2) + (c-1)*(c-2-(2c-a-b-3)*z)*F(c-1)] / ((c-a-1)*(c-b-1)*z)
        if tc > 4 {
            let cm1 = simp(Expr::sub(c.clone(), Expr::int(1)));
            let cm2 = simp(Expr::sub(c.clone(), Expr::int(2)));
            let d1 = simp(Expr::sub(cm1.clone(), a.clone()));
            let d2 = simp(Expr::sub(cm1.clone(), b.clone()));
            if !d1.is_zero()
                && !d2.is_zero()
                && let (Some(f1), Some(f2)) = (
                    hgfred_2f1_inner(a, b, &cm1, z, depth + 1),
                    hgfred_2f1_inner(a, b, &cm2, z, depth + 1),
                )
            {
                let t1 = Expr::mul(
                    Expr::mul(cm1.clone(), cm2.clone()),
                    Expr::mul(Expr::sub(z.clone(), Expr::int(1)), f2),
                );
                let coeff = Expr::sub(
                    cm2.clone(),
                    Expr::mul(
                        Expr::sub(
                            Expr::sub(
                                Expr::sub(Expr::mul(Expr::int(2), c.clone()), a.clone()),
                                b.clone(),
                            ),
                            Expr::int(3),
                        ),
                        z.clone(),
                    ),
                );
                let t2 = Expr::mul(Expr::mul(cm1, coeff), f1);
                let den = Expr::mul(Expr::mul(d1, d2), z.clone());
                return Some(simp(Expr::neg(Expr::div(Expr::add(t1, t2), den))));
            }
        }
    }
    None
}

fn hgfred_2f1_ordered(a: &Expr, b: &Expr, c: &Expr, z: &Expr) -> Option<Expr> {
    // 2F1(1, 1; 2; z) = -log(1 - z) / z
    if a.is_one() && b.is_one() && is_rat(c, 2, 1) {
        return Some(simp(Expr::div(
            Expr::neg(Expr::ln(Expr::sub(Expr::int(1), z.clone()))),
            z.clone(),
        )));
    }
    // 2F1(1, b; 2; z) = (1 - (1 - z)^(1 - b)) / ((b - 1) * z)  (b != 1)
    if a.is_one() && is_rat(c, 2, 1) && !b.is_one() {
        let bm1 = simp(Expr::sub(b.clone(), Expr::int(1)));
        let one_mb = simp(Expr::sub(Expr::int(1), b.clone()));
        return Some(simp(Expr::div(
            Expr::sub(
                Expr::int(1),
                Expr::pow(Expr::sub(Expr::int(1), z.clone()), one_mb),
            ),
            Expr::mul(bm1, z.clone()),
        )));
    }
    // 2F1(1/2, 1/2; 3/2; z) = asin(sqrt(z)) / sqrt(z), or asinh(sqrt(w))/sqrt(w) for z = -w
    if is_rat(a, 1, 2) && is_rat(b, 1, 2) && is_rat(c, 3, 2) {
        if let Some(w) = is_neg_expr(z) {
            let sq = simp(Expr::sqrt(w));
            return Some(simp(Expr::div(
                Expr::Call("asinh".to_string(), vec![sq.clone()]),
                sq,
            )));
        }
        let sq = simp(Expr::sqrt(z.clone()));
        return Some(simp(Expr::div(Expr::asin(sq.clone()), sq)));
    }
    // 2F1(1/2, 1; 3/2; -w) = atan(sqrt(w)) / sqrt(w)
    // 2F1(1/2, 1; 3/2; z) = log((1+sqrt(z))/(1-sqrt(z))) / (2*sqrt(z))
    if is_rat(a, 1, 2) && b.is_one() && is_rat(c, 3, 2) {
        if let Some(w) = is_neg_expr(z) {
            let sq = simp(Expr::sqrt(w));
            return Some(simp(Expr::div(Expr::atan(sq.clone()), sq)));
        }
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
    let half = Expr::constant(BigRational::new(1.into(), 2.into()));
    let b_minus_a = simp(Expr::sub(b.clone(), a.clone()));
    let a_plus_b = simp(Expr::add(a.clone(), b.clone()));
    // A&S 15.1.9: 2F1(a, a + 1/2; 1/2; z) = ((1 + sqrt(z))^(-2a) + (1 - sqrt(z))^(-2a)) / 2
    if simp(Expr::sub(b_minus_a.clone(), half.clone())).is_zero() && is_rat(c, 1, 2) {
        let sq = simp(Expr::sqrt(z.clone()));
        let exp = simp(Expr::neg(Expr::mul(Expr::int(2), a.clone())));
        return Some(simp(Expr::div(
            Expr::add(
                Expr::pow(Expr::add(Expr::int(1), sq.clone()), exp.clone()),
                Expr::pow(Expr::sub(Expr::int(1), sq), exp),
            ),
            Expr::int(2),
        )));
    }
    // A&S 15.1.10: 2F1(a, a + 1/2; 3/2; z) = ((1+sqrt(z))^(1-2a) - (1-sqrt(z))^(1-2a)) / (2*(1-2a)*sqrt(z))
    if simp(Expr::sub(b_minus_a.clone(), half.clone())).is_zero()
        && is_rat(c, 3, 2)
        && !is_rat(a, 1, 2)
    {
        let sq = simp(Expr::sqrt(z.clone()));
        let exp = simp(Expr::sub(Expr::int(1), Expr::mul(Expr::int(2), a.clone())));
        return Some(simp(Expr::div(
            Expr::sub(
                Expr::pow(Expr::add(Expr::int(1), sq.clone()), exp.clone()),
                Expr::pow(Expr::sub(Expr::int(1), sq.clone()), exp.clone()),
            ),
            Expr::mul(Expr::mul(Expr::int(2), exp), sq),
        )));
    }
    // A&S 15.1.11 / 15.1.17: c = 1/2
    if is_rat(c, 1, 2) {
        if a_plus_b.is_zero() {
            if let Some(w) = is_neg_expr(z) {
                let sq = simp(Expr::sqrt(w));
                return Some(simp(Expr::cosh(Expr::mul(
                    Expr::mul(Expr::int(2), a.clone()),
                    Expr::Call("asinh".to_string(), vec![sq]),
                ))));
            }
            let sq = simp(Expr::sqrt(z.clone()));
            return Some(simp(Expr::cos(Expr::mul(
                Expr::mul(Expr::int(2), a.clone()),
                Expr::asin(sq),
            ))));
        }
        if a_plus_b.is_one() {
            let sq = simp(Expr::sqrt(z.clone()));
            let k = simp(Expr::sub(Expr::mul(Expr::int(2), a.clone()), Expr::int(1)));
            return Some(simp(Expr::div(
                Expr::cos(Expr::mul(k, Expr::asin(sq))),
                Expr::sqrt(Expr::sub(Expr::int(1), z.clone())),
            )));
        }
    }
    // A&S 15.1.12 / 15.1.18: c = 3/2
    if is_rat(c, 3, 2) {
        if a_plus_b.is_one() && !is_rat(a, 1, 2) {
            let sq = simp(Expr::sqrt(z.clone()));
            let k = simp(Expr::sub(Expr::mul(Expr::int(2), a.clone()), Expr::int(1)));
            return Some(simp(Expr::div(
                Expr::sin(Expr::mul(k.clone(), Expr::asin(sq.clone()))),
                Expr::mul(k, sq),
            )));
        }
        if is_rat(&a_plus_b, 2, 1) && !a.is_one() {
            let sq = simp(Expr::sqrt(z.clone()));
            let k = simp(Expr::sub(Expr::mul(Expr::int(2), a.clone()), Expr::int(2)));
            return Some(simp(Expr::div(
                Expr::sin(Expr::mul(k.clone(), Expr::asin(sq.clone()))),
                Expr::mul(
                    Expr::mul(k, sq),
                    Expr::sqrt(Expr::sub(Expr::int(1), z.clone())),
                ),
            )));
        }
    }
    // 2F1(a, a + 1/2; 2a; z) = (1-z)^(-1/2) * ((1 + sqrt(1-z))/2)^(1 - 2a)
    if simp(Expr::sub(b_minus_a.clone(), half.clone())).is_zero()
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
    if simp(Expr::sub(b_minus_a, half)).is_zero()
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

fn subst_var(expr: &Expr, var: &str, repl: &Expr) -> Expr {
    match expr {
        Expr::Var(v) if v == var => repl.clone(),
        Expr::Neg(a) => Expr::neg(subst_var(a, var, repl)),
        Expr::Add(a, b) => Expr::add(subst_var(a, var, repl), subst_var(b, var, repl)),
        Expr::Sub(a, b) => Expr::sub(subst_var(a, var, repl), subst_var(b, var, repl)),
        Expr::Mul(a, b) => Expr::mul(subst_var(a, var, repl), subst_var(b, var, repl)),
        Expr::Div(a, b) => Expr::div(subst_var(a, var, repl), subst_var(b, var, repl)),
        Expr::Pow(a, b) => Expr::pow(subst_var(a, var, repl), subst_var(b, var, repl)),
        Expr::Sin(a) => Expr::sin(subst_var(a, var, repl)),
        Expr::Cos(a) => Expr::cos(subst_var(a, var, repl)),
        Expr::Tan(a) => Expr::tan(subst_var(a, var, repl)),
        Expr::Exp(a) => Expr::exp(subst_var(a, var, repl)),
        Expr::Ln(a) => Expr::ln(subst_var(a, var, repl)),
        Expr::Sqrt(a) => Expr::sqrt(subst_var(a, var, repl)),
        Expr::Sinh(a) => Expr::sinh(subst_var(a, var, repl)),
        Expr::Cosh(a) => Expr::cosh(subst_var(a, var, repl)),
        Expr::Tanh(a) => Expr::tanh(subst_var(a, var, repl)),
        Expr::Asin(a) => Expr::asin(subst_var(a, var, repl)),
        Expr::Acos(a) => Expr::acos(subst_var(a, var, repl)),
        Expr::Atan(a) => Expr::atan(subst_var(a, var, repl)),
        Expr::Abs(a) => Expr::abs(subst_var(a, var, repl)),
        Expr::SpecialFn(kind, args) => Expr::special_fn(
            *kind,
            args.iter().map(|a| subst_var(a, var, repl)).collect(),
        ),
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|a| subst_var(a, var, repl)).collect(),
        ),
        _ => expr.clone(),
    }
}
