//! Symbolic forward and inverse Laplace transform engine.
//!
//! Citations:
//! - Maxima 5.50: `src/laplac.lisp` (`laplace`, `laplus`, `laptimes`, `lapexpt`, `lapsin`, `lapsinh`, `lapdiff`, `ilt0`).
//! - ADR-0011: Special Functions, Operational Laplace Transforms, and Scoped Assumptions Architecture.

use crate::diff::differentiate;
use crate::expr::Expr;
use crate::poly::partfrac::partfrac;
use crate::rational::{BigRational, Rat};
use num_bigint::BigInt;
use num_traits::{One, Signed};

/// Strongly typed error for symbolic Laplace / inverse Laplace transforms.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum TransformError {
    #[error("unsupported forward Laplace transform for: {0}")]
    UnsupportedLaplace(String),
    #[error("unsupported inverse Laplace transform for: {0}")]
    UnsupportedIlt(String),
}

/// Compute the forward Laplace transform $\mathcal{L}\{f(t)\} = F(s)$.
///
/// Maxima `src/laplac.lisp:60` (`defun laplace`).
/// Returns the formal Laplace integral noun $\int f(t) e^{-st}\,dt$ when unmatched.
pub fn laplace(f: &Expr, t: &str, s: &str) -> Expr {
    try_laplace(f, t, s).unwrap_or_else(|_| {
        Expr::integral(
            Expr::mul(
                f.clone(),
                Expr::exp(Expr::neg(Expr::mul(Expr::var(s), Expr::var(t)))),
            ),
            Expr::var(t),
        )
    })
}

/// Compute the forward Laplace transform, returning `Err(TransformError)` on unsupported inputs.
pub fn try_laplace(f: &Expr, t: &str, s: &str) -> Result<Expr, TransformError> {
    if crate::cancel::is_cancelled() {
        return Err(TransformError::UnsupportedLaplace("cancelled".into()));
    }
    // 0. If f is independent of t: L{c} = c/s (Maxima laplac.lisp:69-71)
    if !f.variables().contains(&t.to_string()) {
        if f.is_zero() {
            return Ok(Expr::int(0));
        }
        return Ok(Expr::div(f.clone(), Expr::var(s)));
    }

    // 1. Linearity: L{a + b} = L{a} + L{b}, L{a - b} = L{a} - L{b}, L{-a} = -L{a}
    match f {
        Expr::Add(a, b) => Ok(Expr::add(try_laplace(a, t, s)?, try_laplace(b, t, s)?)),
        Expr::Sub(a, b) => Ok(Expr::sub(try_laplace(a, t, s)?, try_laplace(b, t, s)?)),
        Expr::Neg(a) => Ok(Expr::neg(try_laplace(a, t, s)?)),

        // 2. Scalar multiplication: L{c * g(t)} = c * L{g(t)} (Maxima laplac.lisp:77-78)
        Expr::Mul(a, b) => {
            let a_has_t = a.variables().contains(&t.to_string());
            let b_has_t = b.variables().contains(&t.to_string());
            if !a_has_t {
                return Ok(Expr::mul(*a.clone(), try_laplace(b, t, s)?));
            }
            if !b_has_t {
                return Ok(Expr::mul(*b.clone(), try_laplace(a, t, s)?));
            }

            if let Some(shift) = extract_unit_step_shift(a, t) {
                let shifted_g = if shift.is_zero() {
                    (**b).clone()
                } else {
                    crate::simp::simp(&subst(b, t, &Expr::add(Expr::var(t), shift.clone())))
                };
                let g_s = try_laplace(&shifted_g, t, s)?;
                return Ok(if shift.is_zero() {
                    g_s
                } else {
                    Expr::mul(Expr::exp(Expr::neg(Expr::mul(shift, Expr::var(s)))), g_s)
                });
            }
            if let Some(shift) = extract_unit_step_shift(b, t) {
                let shifted_g = if shift.is_zero() {
                    (**a).clone()
                } else {
                    crate::simp::simp(&subst(a, t, &Expr::add(Expr::var(t), shift.clone())))
                };
                let g_s = try_laplace(&shifted_g, t, s)?;
                return Ok(if shift.is_zero() {
                    g_s
                } else {
                    Expr::mul(Expr::exp(Expr::neg(Expr::mul(shift, Expr::var(s)))), g_s)
                });
            }

            if let Some((c, d)) = extract_exp_affine(a, t) {
                let g_s = try_laplace(b, t, s)?;
                let shifted = subst(&g_s, s, &Expr::sub(Expr::var(s), c));
                return Ok(if d.is_zero() {
                    shifted
                } else {
                    Expr::mul(Expr::exp(d), shifted)
                });
            }
            if let Some((c, d)) = extract_exp_affine(b, t) {
                let g_s = try_laplace(a, t, s)?;
                let shifted = subst(&g_s, s, &Expr::sub(Expr::var(s), c));
                return Ok(if d.is_zero() {
                    shifted
                } else {
                    Expr::mul(Expr::exp(d), shifted)
                });
            }

            // Multiplication by t rule: L{t * g(t)} = - d/ds (L{g(t)})
            if matches!(a.as_ref(), Expr::Var(n) if n == t) {
                let g_s = try_laplace(b, t, s)?;
                return Ok(Expr::neg(differentiate(&g_s, s)));
            }
            if matches!(b.as_ref(), Expr::Var(n) if n == t) {
                let g_s = try_laplace(a, t, s)?;
                return Ok(Expr::neg(differentiate(&g_s, s)));
            }
            for (pow_side, other_side) in [(a.as_ref(), b.as_ref()), (b.as_ref(), a.as_ref())] {
                if let Expr::Pow(base, exp) = pow_side
                    && matches!(base.as_ref(), Expr::Var(n) if n == t)
                    && let Expr::Const(r) = exp.as_ref()
                    && Rat::is_integer(r)
                    && let Ok(k) = u32::try_from(&r.to_integer())
                    && (2..=6).contains(&k)
                {
                    let mut acc = try_laplace(other_side, t, s)?;
                    for _ in 0..k {
                        if crate::cancel::is_cancelled() {
                            return Err(TransformError::UnsupportedLaplace("cancelled".into()));
                        }
                        acc = Expr::neg(differentiate(&acc, s));
                    }
                    return Ok(acc);
                }
            }

            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }

        // 3. Division by constant
        Expr::Div(a, b) if !b.variables().contains(&t.to_string()) => {
            Ok(Expr::div(try_laplace(a, t, s)?, *b.clone()))
        }

        // 4. Time variable itself: L{t} = 1/s^2 (Maxima laplac.lisp:68)
        Expr::Var(n) if n == t => Ok(Expr::div(
            Expr::int(1),
            Expr::pow(Expr::var(s), Expr::int(2)),
        )),

        // 5. Monomial powers: L{t^n} = n! / s^(n+1) (Maxima laplac.lisp:79-80)
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::Var(n) if n == t) => {
            if let Expr::Const(r) = exp.as_ref()
                && Rat::is_integer(r)
                && r > &BigRational::from_integer(0.into())
            {
                let n_int = r.to_integer();
                if let Ok(n_u32) = u32::try_from(&n_int) {
                    let fact = (1..=n_u32).fold(BigInt::one(), |acc, k| acc * k);
                    let n_plus_1 = Expr::int((n_u32 + 1) as i64);
                    return Ok(Expr::div(
                        Expr::constant(BigRational::from_integer(fact)),
                        Expr::pow(Expr::var(s), n_plus_1),
                    ));
                }
            }
            #[cfg(feature = "specfn")]
            {
                let a_plus_1 = Expr::add(*exp.clone(), Expr::int(1));
                Ok(Expr::div(
                    Expr::gamma(a_plus_1.clone()),
                    Expr::pow(Expr::var(s), a_plus_1),
                ))
            }
            #[cfg(not(feature = "specfn"))]
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }

        // 6. Small non-trivial affine powers: expand `(a*t + b)^k` (2 <= k <= 4, b != 0).
        Expr::Pow(base, exp)
            if !matches!(base.as_ref(), Expr::Var(n) if n == t)
                && !matches!(base.as_ref(), Expr::E) =>
        {
            if let Expr::Const(r) = exp.as_ref()
                && Rat::is_integer(r)
                && let Ok(k) = u32::try_from(&r.to_integer())
                && (2..=4).contains(&k)
                && let Some((a, b)) = extract_linear_affine(base, t)
                && !b.is_zero()
            {
                let affine = Expr::add(Expr::mul(a, Expr::var(t)), b);
                let expanded = crate::poly::expand(&Expr::pow(affine, exp.as_ref().clone()));
                if expanded != *f {
                    return try_laplace(&expanded, t, s);
                }
            }
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }

        // 6. Exponential: L{exp(c*t)} = 1 / (s - c) (Maxima laplac.lisp:79-80)
        Expr::Exp(arg) => {
            if let Some((c, d)) = extract_linear_affine(arg, t) {
                let denom = Expr::sub(Expr::var(s), c);
                let num = if d.is_zero() {
                    Expr::int(1)
                } else {
                    Expr::exp(d)
                };
                return Ok(Expr::div(num, denom));
            }
            #[cfg(feature = "specfn")]
            {
                let extract_exp_of_exp = |e: &Expr| -> Option<(Expr, bool)> {
                    let inner = match e {
                        Expr::Neg(x) => x.as_ref(),
                        _ => e,
                    };
                    let negated = matches!(e, Expr::Neg(_));
                    let Expr::Mul(lhs, rhs) = inner else {
                        return None;
                    };
                    for (c_side, e_side) in
                        [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())]
                    {
                        if c_side.variables().contains(&t.to_string()) {
                            continue;
                        }
                        let exp_inner = match e_side {
                            Expr::Exp(u) => Some(u.as_ref()),
                            Expr::Pow(b, u) if matches!(b.as_ref(), Expr::E) => Some(u.as_ref()),
                            _ => None,
                        };
                        if let Some(u) = exp_inner {
                            let a = if negated {
                                c_side.clone()
                            } else {
                                Expr::neg(c_side.clone())
                            };
                            if matches!(u, Expr::Var(v) if v == t) {
                                return Some((a, false)); // exp(-a * exp(t))
                            }
                            if let Expr::Neg(nu) = u
                                && matches!(nu.as_ref(), Expr::Var(v) if v == t)
                            {
                                return Some((a, true)); // exp(-a * exp(-t))
                            }
                        }
                    }
                    None
                };
                if let Some((a, is_neg_t)) = extract_exp_of_exp(arg) {
                    if is_neg_t {
                        return Ok(Expr::div(
                            Expr::special_fn(
                                crate::specfn::SpecialFnKind::GammaIncompleteLower,
                                vec![Expr::var(s), a.clone()],
                            ),
                            Expr::pow(a, Expr::var(s)),
                        ));
                    } else {
                        return Ok(Expr::mul(
                            Expr::pow(a.clone(), Expr::var(s)),
                            Expr::gamma_incomplete(Expr::neg(Expr::var(s)), a),
                        ));
                    }
                }
            }
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::E) => {
            try_laplace(&Expr::exp((**exp).clone()), t, s)
        }

        // 7. Sine: L{sin(w*t)} = w / (s^2 + w^2) (Maxima laplac.lisp:81-82)
        Expr::Sin(arg) => {
            let Some((w, phi)) = extract_linear_affine(arg, t) else {
                return Err(TransformError::UnsupportedLaplace(f.to_string()));
            };
            let s_sq = Expr::pow(Expr::var(s), Expr::int(2));
            let w_sq = Expr::pow(w.clone(), Expr::int(2));
            if phi.is_zero() {
                Ok(Expr::div(w, Expr::add(s_sq, w_sq)))
            } else {
                let num = Expr::add(
                    Expr::mul(w.clone(), Expr::cos(phi.clone())),
                    Expr::mul(Expr::var(s), Expr::sin(phi)),
                );
                Ok(Expr::div(num, Expr::add(s_sq, w_sq)))
            }
        }

        // 8. Cosine: L{cos(w*t)} = s / (s^2 + w^2) (Maxima laplac.lisp:83-84)
        Expr::Cos(arg) => {
            let Some((w, phi)) = extract_linear_affine(arg, t) else {
                return Err(TransformError::UnsupportedLaplace(f.to_string()));
            };
            let s_sq = Expr::pow(Expr::var(s), Expr::int(2));
            let w_sq = Expr::pow(w.clone(), Expr::int(2));
            if phi.is_zero() {
                Ok(Expr::div(Expr::var(s), Expr::add(s_sq, w_sq)))
            } else {
                let num = Expr::sub(
                    Expr::mul(Expr::var(s), Expr::cos(phi.clone())),
                    Expr::mul(w, Expr::sin(phi)),
                );
                Ok(Expr::div(num, Expr::add(s_sq, w_sq)))
            }
        }

        // 9. Sinh: L{sinh(a*t)} = a / (s^2 - a^2) (Maxima laplac.lisp:85-86)
        Expr::Sinh(arg) => {
            let Some((a, b)) = extract_linear_affine(arg, t) else {
                return Err(TransformError::UnsupportedLaplace(f.to_string()));
            };
            let s_sq = Expr::pow(Expr::var(s), Expr::int(2));
            let a_sq = Expr::pow(a.clone(), Expr::int(2));
            if b.is_zero() {
                Ok(Expr::div(a, Expr::sub(s_sq, a_sq)))
            } else {
                let num = Expr::add(
                    Expr::mul(a.clone(), Expr::cosh(b.clone())),
                    Expr::mul(Expr::var(s), Expr::sinh(b)),
                );
                Ok(Expr::div(num, Expr::sub(s_sq, a_sq)))
            }
        }

        // 10. Cosh: L{cosh(a*t)} = s / (s^2 - a^2) (Maxima laplac.lisp:87-88)
        Expr::Cosh(arg) => {
            let Some((a, b)) = extract_linear_affine(arg, t) else {
                return Err(TransformError::UnsupportedLaplace(f.to_string()));
            };
            let s_sq = Expr::pow(Expr::var(s), Expr::int(2));
            let a_sq = Expr::pow(a.clone(), Expr::int(2));
            if b.is_zero() {
                Ok(Expr::div(Expr::var(s), Expr::sub(s_sq, a_sq)))
            } else {
                let num = Expr::add(
                    Expr::mul(Expr::var(s), Expr::cosh(b.clone())),
                    Expr::mul(a, Expr::sinh(b)),
                );
                Ok(Expr::div(num, Expr::sub(s_sq, a_sq)))
            }
        }

        Expr::Ln(arg) => {
            let Some(a) = extract_linear_coeff(arg, t) else {
                return Err(TransformError::UnsupportedLaplace(f.to_string()));
            };
            let s_over_a = if a.is_one() {
                Expr::var(s)
            } else {
                Expr::div(Expr::var(s), a)
            };
            Ok(Expr::div(
                Expr::neg(Expr::add(Expr::ln(s_over_a), Expr::var("%gamma"))),
                Expr::var(s),
            ))
        }
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => match kind {
            crate::specfn::SpecialFnKind::Erf => {
                let arg = args
                    .first()
                    .ok_or_else(|| TransformError::UnsupportedLaplace(f.to_string()))?;
                let Some(a) = extract_linear_coeff(arg, t) else {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                };
                let s_expr = Expr::var(s);
                let exp_arg = Expr::div(
                    Expr::pow(s_expr.clone(), Expr::int(2)),
                    Expr::mul(Expr::int(4), Expr::pow(a.clone(), Expr::int(2))),
                );
                let erf_arg = Expr::div(s_expr.clone(), Expr::mul(Expr::int(2), a));
                Ok(Expr::div(
                    Expr::mul(
                        Expr::exp(exp_arg),
                        Expr::sub(Expr::int(1), Expr::erf(erf_arg)),
                    ),
                    s_expr,
                ))
            }
            crate::specfn::SpecialFnKind::BesselK if args.len() == 2 && args[0].is_zero() => {
                let Some((a, b)) = extract_linear_affine(&args[1], t) else {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                };
                if !b.is_zero() {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                }
                Ok(Expr::div(
                    Expr::Call(
                        "acosh".to_string(),
                        vec![Expr::div(Expr::var(s), a.clone())],
                    ),
                    Expr::sqrt(Expr::sub(
                        Expr::pow(Expr::var(s), Expr::int(2)),
                        Expr::pow(a, Expr::int(2)),
                    )),
                ))
            }
            crate::specfn::SpecialFnKind::Delta => {
                let arg = args
                    .first()
                    .ok_or_else(|| TransformError::UnsupportedLaplace(f.to_string()))?;
                let Some((a, b)) = extract_linear_affine(arg, t) else {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                };
                let exp_factor = if b.is_zero() {
                    Expr::int(1)
                } else {
                    let shift = if a.is_one() {
                        b
                    } else {
                        Expr::div(b, a.clone())
                    };
                    Expr::exp(Expr::mul(shift, Expr::var(s)))
                };
                if a.is_one() {
                    Ok(exp_factor)
                } else {
                    Ok(Expr::div(exp_factor, Expr::abs(a)))
                }
            }
            crate::specfn::SpecialFnKind::UnitStep | crate::specfn::SpecialFnKind::Hstep => {
                let Some(shift) = extract_unit_step_shift(f, t) else {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                };
                if shift.is_zero() {
                    Ok(Expr::div(Expr::int(1), Expr::var(s)))
                } else {
                    Ok(Expr::div(
                        Expr::exp(Expr::neg(Expr::mul(shift, Expr::var(s)))),
                        Expr::var(s),
                    ))
                }
            }
            _ => {
                if let Some(res) = crate::specfn::hypgeo::specint_no_laplace_fallback(
                    &Expr::mul(
                        f.clone(),
                        Expr::exp(Expr::neg(Expr::mul(Expr::var(s), Expr::var(t)))),
                    ),
                    t,
                ) {
                    return Ok(res);
                }
                Err(TransformError::UnsupportedLaplace(f.to_string()))
            }
        },

        // 11. Derivatives: L{y'(t)} = s*Y(s) - y(0) (Maxima laplac.lisp:91-92)
        Expr::Derivative(inner, var) if matches!(var.as_ref(), Expr::Var(n) if n == t) => {
            match inner.as_ref() {
                Expr::Var(y) => {
                    let y_s = Expr::var(&format!("{y}_{s}"));
                    let s_term = Expr::mul(Expr::var(s), y_s);
                    let init_val = Expr::var(&format!("{y}_0"));
                    Ok(Expr::sub(s_term, init_val))
                }
                Expr::Derivative(i2, v2) if matches!(v2.as_ref(), Expr::Var(n) if n == t) => {
                    if let Expr::Var(y) = i2.as_ref() {
                        let y_s = Expr::var(&format!("{y}_{s}"));
                        let s2_term = Expr::mul(Expr::pow(Expr::var(s), Expr::int(2)), y_s);
                        let s_y0 = Expr::mul(Expr::var(s), Expr::var(&format!("{y}_0")));
                        let dy0 = Expr::var(&format!("d{y}_0"));
                        Ok(Expr::sub(Expr::sub(s2_term, s_y0), dy0))
                    } else {
                        Err(TransformError::UnsupportedLaplace(f.to_string()))
                    }
                }
                _ => {
                    if let Some(res) = crate::specfn::hypgeo::specint_no_laplace_fallback(
                        &Expr::mul(
                            f.clone(),
                            Expr::exp(Expr::neg(Expr::mul(Expr::var(s), Expr::var(t)))),
                        ),
                        t,
                    ) {
                        return Ok(res);
                    }
                    Err(TransformError::UnsupportedLaplace(f.to_string()))
                }
            }
        }

        // Operational rules on quoted Call nodes: 'diff, 'integrate, 'sum, 'ilt
        Expr::Call(name, cargs) => match (name.as_str(), cargs.as_slice()) {
            ("unit_step" | "hstep", [_]) => {
                let Some(shift) = extract_unit_step_shift(f, t) else {
                    return Err(TransformError::UnsupportedLaplace(f.to_string()));
                };
                if shift.is_zero() {
                    Ok(Expr::div(Expr::int(1), Expr::var(s)))
                } else {
                    Ok(Expr::div(
                        Expr::exp(Expr::neg(Expr::mul(shift, Expr::var(s)))),
                        Expr::var(s),
                    ))
                }
            }
            ("ilt", [f_s, s_var, t_var])
                if matches!(s_var, Expr::Var(sv) if sv == s)
                    && matches!(t_var, Expr::Var(tv) if tv == t) =>
            {
                Ok(f_s.clone())
            }
            ("integrate", [body, w_var, lo, hi])
                if lo.is_zero()
                    && matches!(hi, Expr::Var(hv) if hv == t)
                    && matches!(w_var, Expr::Var(_)) =>
            {
                let w_name = match w_var {
                    Expr::Var(w) => w.as_str(),
                    _ => unreachable!(),
                };
                // Convolution theorem: L{∫_0^t f(w) * g(t - w) dw} = L{f(t)} * L{g(t)}
                if let Expr::Mul(lhs, rhs) = body {
                    let is_shifted = |e: &Expr| -> Option<Expr> {
                        let s_e = crate::simp::simp(&subst(
                            e,
                            t,
                            &Expr::add(Expr::var(t), Expr::var(w_name)),
                        ));
                        if !s_e.variables().contains(&w_name.to_string()) {
                            Some(s_e)
                        } else {
                            None
                        }
                    };
                    let conv = if !lhs.variables().contains(&t.to_string()) {
                        is_shifted(rhs).map(|g_t| (subst(lhs, w_name, &Expr::var(t)), g_t))
                    } else if !rhs.variables().contains(&t.to_string()) {
                        is_shifted(lhs).map(|g_t| (subst(rhs, w_name, &Expr::var(t)), g_t))
                    } else {
                        None
                    };
                    if let Some((f_t, g_t)) = conv {
                        let lf = try_laplace(&f_t, t, s).unwrap_or_else(|_| {
                            Expr::Call("laplace".into(), vec![f_t, Expr::var(t), Expr::var(s)])
                        });
                        let lg = try_laplace(&g_t, t, s).unwrap_or_else(|_| {
                            Expr::Call("laplace".into(), vec![g_t, Expr::var(t), Expr::var(s)])
                        });
                        return Ok(Expr::mul(lf, lg));
                    }
                }
                let body_t = subst(body, w_name, &Expr::var(t));
                Ok(Expr::div(
                    Expr::Call(
                        "laplace".to_string(),
                        vec![body_t, Expr::var(t), Expr::var(s)],
                    ),
                    Expr::var(s),
                ))
            }
            ("sum", [body, idx, lo, hi]) => Ok(Expr::Call(
                "sum".to_string(),
                vec![
                    Expr::Call(
                        "laplace".to_string(),
                        vec![body.clone(), Expr::var(t), Expr::var(s)],
                    ),
                    idx.clone(),
                    lo.clone(),
                    hi.clone(),
                ],
            )),
            ("diff", [fx, Expr::Var(v)]) if v == t => {
                let f0 = match fx {
                    Expr::Call(fn_name, _) => Expr::Call(fn_name.clone(), vec![Expr::int(0)]),
                    _ => subst(fx, t, &Expr::int(0)),
                };
                let l_fx = Expr::Call(
                    "laplace".to_string(),
                    vec![fx.clone(), Expr::var(t), Expr::var(s)],
                );
                Ok(Expr::sub(Expr::mul(Expr::var(s), l_fx), f0))
            }
            ("diff", [fx, Expr::Var(v), ord]) if v == t => {
                let l_fx = Expr::Call(
                    "laplace".to_string(),
                    vec![fx.clone(), Expr::var(t), Expr::var(s)],
                );
                let f0 = match fx {
                    Expr::Call(fn_name, _) => Expr::Call(fn_name.clone(), vec![Expr::int(0)]),
                    _ => subst(fx, t, &Expr::int(0)),
                };
                if let Expr::Const(r) = ord
                    && Rat::is_integer(r)
                    && let Ok(n) = u32::try_from(&r.to_integer())
                    && (1..=6).contains(&n)
                {
                    let mut acc = Expr::mul(
                        l_fx,
                        if n == 1 {
                            Expr::var(s)
                        } else {
                            Expr::pow(Expr::var(s), Expr::int(n as i64))
                        },
                    );
                    for k in 0..n {
                        if crate::cancel::is_cancelled() {
                            return Err(TransformError::UnsupportedLaplace("cancelled".into()));
                        }
                        let s_pow = n - 1 - k;
                        let init_k = if k == 0 {
                            f0.clone()
                        } else {
                            let d_expr = if k == 1 {
                                Expr::Call(
                                    "diff".into(),
                                    vec![fx.clone(), Expr::var(t), Expr::int(1)],
                                )
                            } else {
                                Expr::Call(
                                    "diff".into(),
                                    vec![fx.clone(), Expr::var(t), Expr::int(k as i64)],
                                )
                            };
                            Expr::Call(
                                "at".into(),
                                vec![
                                    d_expr,
                                    Expr::Call("=".into(), vec![Expr::var(t), Expr::int(0)]),
                                ],
                            )
                        };
                        let term = if s_pow == 0 {
                            init_k
                        } else if s_pow == 1 {
                            Expr::mul(init_k, Expr::var(s))
                        } else {
                            Expr::mul(init_k, Expr::pow(Expr::var(s), Expr::int(s_pow as i64)))
                        };
                        acc = Expr::sub(acc, term);
                    }
                    return Ok(acc);
                }
                // Symbolic order n: v^n * laplace(f(u), u, v) - sum(at(diff(f(u), u, k), u=0) * v^(n-1-k), k, 0, n-1)
                let s_n = Expr::pow(Expr::var(s), ord.clone());
                let sum_term = Expr::Call(
                    "sum".into(),
                    vec![
                        Expr::mul(
                            Expr::Call(
                                "at".into(),
                                vec![
                                    Expr::Call(
                                        "diff".into(),
                                        vec![fx.clone(), Expr::var(t), Expr::var("k")],
                                    ),
                                    Expr::Call("=".into(), vec![Expr::var(t), Expr::int(0)]),
                                ],
                            ),
                            Expr::pow(
                                Expr::var(s),
                                Expr::sub(Expr::sub(ord.clone(), Expr::int(1)), Expr::var("k")),
                            ),
                        ),
                        Expr::var("k"),
                        Expr::int(0),
                        Expr::sub(ord.clone(), Expr::int(1)),
                    ],
                );
                Ok(Expr::sub(Expr::mul(l_fx, s_n), sum_term))
            }
            _ => {
                #[cfg(feature = "specfn")]
                if let Some(res) = crate::specfn::hypgeo::specint_no_laplace_fallback(
                    &Expr::mul(
                        f.clone(),
                        Expr::exp(Expr::neg(Expr::mul(Expr::var(s), Expr::var(t)))),
                    ),
                    t,
                ) {
                    return Ok(res);
                }
                Err(TransformError::UnsupportedLaplace(f.to_string()))
            }
        },
        _ => {
            #[cfg(feature = "specfn")]
            if let Some(res) = crate::specfn::hypgeo::specint_no_laplace_fallback(
                &Expr::mul(
                    f.clone(),
                    Expr::exp(Expr::neg(Expr::mul(Expr::var(s), Expr::var(t)))),
                ),
                t,
            ) {
                return Ok(res);
            }
            Err(TransformError::UnsupportedLaplace(f.to_string()))
        }
    }
}

/// Compute the inverse Laplace transform $\mathcal{L}^{-1}\{F(s)\} = f(t)$.
///
/// Maxima `src/laplac.lisp:746` (`defun ilt0`).
/// Returns a formal integral noun when unmatched instead of fabricating bogus expressions.
pub fn ilt(f: &Expr, s: &str, t: &str) -> Expr {
    try_ilt(f, s, t).unwrap_or_else(|_| Expr::integral(f.clone(), Expr::var(s)))
}

/// Compute the inverse Laplace transform, returning `Err(TransformError)` on unsupported inputs.
pub fn try_ilt(f: &Expr, s: &str, t: &str) -> Result<Expr, TransformError> {
    if crate::cancel::is_cancelled() {
        return Err(TransformError::UnsupportedIlt("cancelled".into()));
    }
    // 0. If F is independent of s: ilt{c} = c * delta(t)
    if !f.variables().contains(&s.to_string()) {
        if f.is_zero() {
            return Ok(Expr::int(0));
        }
        #[cfg(feature = "specfn")]
        let delta_t = Expr::special_fn(crate::specfn::SpecialFnKind::Delta, vec![Expr::var(t)]);
        #[cfg(not(feature = "specfn"))]
        let delta_t = Expr::Call("delta".to_string(), vec![Expr::var(t)]);
        return if f.is_one() {
            Ok(delta_t)
        } else {
            Ok(Expr::mul(f.clone(), delta_t))
        };
    }

    // 1. Linearity: ilt{A + B} = ilt{A} + ilt{B}, ilt{A - B} = ilt{A} - ilt{B}
    match f {
        Expr::Add(a, b) => Ok(Expr::add(try_ilt(a, s, t)?, try_ilt(b, s, t)?)),
        Expr::Sub(a, b) => Ok(Expr::sub(try_ilt(a, s, t)?, try_ilt(b, s, t)?)),
        Expr::Neg(a) => Ok(Expr::neg(try_ilt(a, s, t)?)),

        // 2. Multiplication by constant independent of s
        Expr::Mul(a, b) => {
            let a_has_s = a.variables().contains(&s.to_string());
            let b_has_s = b.variables().contains(&s.to_string());
            if !a_has_s {
                return Ok(Expr::mul(*a.clone(), try_ilt(b, s, t)?));
            }
            if !b_has_s {
                return Ok(Expr::mul(*b.clone(), try_ilt(a, s, t)?));
            }
            ilt_rational(f, s, t)
        }

        // 3. Division: rational Laplace transfer functions
        Expr::Div(num, den) => {
            if !den.variables().contains(&s.to_string()) {
                return Ok(Expr::div(try_ilt(num, s, t)?, *den.clone()));
            }
            ilt_rational(f, s, t)
        }

        _ => ilt_rational(f, s, t),
    }
}

/// Extract `(A, B)` from linear expression `A*s + B` where `A, B` do not depend on `s`.
fn extract_linear_s(expr: &Expr, s: &str) -> Option<(Expr, Expr)> {
    if !expr.variables().contains(&s.to_string()) {
        return Some((Expr::int(0), expr.clone()));
    }
    match expr {
        Expr::Var(v) if v == s => Some((Expr::int(1), Expr::int(0))),
        Expr::Neg(inner) => {
            let (a, b) = extract_linear_s(inner, s)?;
            Some((Expr::neg(a), Expr::neg(b)))
        }
        Expr::Mul(x, y) => {
            if matches!(x.as_ref(), Expr::Var(v) if v == s)
                && !y.variables().contains(&s.to_string())
            {
                return Some(((**y).clone(), Expr::int(0)));
            }
            if matches!(y.as_ref(), Expr::Var(v) if v == s)
                && !x.variables().contains(&s.to_string())
            {
                return Some(((**x).clone(), Expr::int(0)));
            }
            None
        }
        Expr::Add(x, y) => {
            let (ax, bx) = extract_linear_s(x, s)?;
            let (ay, by) = extract_linear_s(y, s)?;
            Some((Expr::add(ax, ay), Expr::add(bx, by)))
        }
        Expr::Sub(x, y) => {
            let (ax, bx) = extract_linear_s(x, s)?;
            let (ay, by) = extract_linear_s(y, s)?;
            Some((Expr::sub(ax, ay), Expr::sub(bx, by)))
        }
        _ => None,
    }
}

/// Invert rational Laplace expressions $P(s)/Q(s)$.
fn ilt_rational(expr: &Expr, s: &str, t: &str) -> Result<Expr, TransformError> {
    if crate::cancel::is_cancelled() {
        return Err(TransformError::UnsupportedIlt("cancelled".into()));
    }
    let (mut num, mut den) = match expr {
        Expr::Div(n, d) => (n.as_ref().clone(), d.as_ref().clone()),
        _ => (expr.clone(), Expr::int(1)),
    };

    // Flatten nested divisions: (a / b) / c => a / (b * c)
    while let Expr::Div(inner_n, inner_d) = num {
        if crate::cancel::is_cancelled() {
            return Err(TransformError::UnsupportedIlt("cancelled".into()));
        }
        num = inner_n.as_ref().clone();
        den = Expr::mul(inner_d.as_ref().clone(), den);
    }

    // Simplify numerator and denominator structurally for reliable matching
    let num = crate::simp::simp(&num);
    let den = crate::simp::simp(&den);

    // Case 0: Handle `exp(-b) / (s + a)` style constant numerator factor
    if !num.variables().contains(&s.to_string())
        && !matches!(&num, Expr::Const(r) if r.is_one())
        && let Ok(base) = ilt_rational(&Expr::div(Expr::int(1), den.clone()), s, t)
    {
        return Ok(crate::simp::simp(&Expr::mul(num, base)));
    }

    // Case 1: c / s => c (only when numerator is independent of s!)
    if matches!(&den, Expr::Var(v) if v == s) && !num.variables().contains(&s.to_string()) {
        return Ok(num);
    }

    // Case 2: c / s^n => c * t^(n-1) / (n-1)!
    if let Expr::Pow(base, exp) = &den
        && let (Expr::Var(v), Expr::Const(r)) = (base.as_ref(), exp.as_ref())
        && v == s
        && !num.variables().contains(&s.to_string())
        && Rat::is_integer(r)
        && r > &BigRational::from_integer(1.into())
    {
        let n = r.to_integer();
        if let Ok(n_u32) = u32::try_from(&n) {
            let n_minus_1 = n_u32 - 1;
            let fact = (1..=n_minus_1).fold(BigInt::one(), |acc, k| acc * k);
            let t_pow = if n_minus_1 == 1 {
                Expr::var(t)
            } else {
                Expr::pow(Expr::var(t), Expr::int(n_minus_1 as i64))
            };
            let res = if fact.is_one() {
                t_pow
            } else {
                Expr::div(t_pow, Expr::constant(BigRational::from_integer(fact)))
            };
            return Ok(if num.is_one() {
                res
            } else {
                Expr::mul(num, res)
            });
        }
    }

    // Case 3: Linear denominator `s + a` or `a + s` or `s - a` => exp(-a*t) / exp(a*t)
    if let Some((a_coeff, b_coeff)) = extract_linear_s(&den, s) {
        let a_coeff = crate::simp::simp(&a_coeff);
        let b_coeff = crate::simp::simp(&b_coeff);
        if !a_coeff.is_zero() && !num.variables().contains(&s.to_string()) {
            let shift = crate::simp::simp(&Expr::div(b_coeff, a_coeff.clone()));
            let exp_arg = crate::simp::simp(&Expr::neg(Expr::mul(shift, Expr::var(t))));
            let exp_term = Expr::exp(exp_arg);
            let scaled = if a_coeff.is_one() {
                exp_term
            } else {
                Expr::div(exp_term, a_coeff)
            };
            return Ok(if num.is_one() {
                scaled
            } else {
                Expr::mul(num, scaled)
            });
        }
    }

    // Case 3b: Repeated linear pole P(s) / (s + b)^k
    if let Expr::Pow(base, exp) = &den
        && let Expr::Const(r) = exp.as_ref()
        && Rat::is_integer(r)
        && let Ok(k) = u32::try_from(&r.to_integer())
        && (2..=8).contains(&k)
        && let Some((a_coeff, b_coeff)) = extract_linear_s(base.as_ref(), s)
        && a_coeff.is_one()
    {
        // Shift s -> u - b so denominator is u^k
        let u_var = "__ilt_u";
        let shifted_num = crate::poly::expand(&subst(
            &num,
            s,
            &Expr::sub(Expr::var(u_var), b_coeff.clone()),
        ));
        if let Ok(inv_u) = ilt_rational(
            &Expr::div(
                shifted_num,
                Expr::pow(Expr::var(u_var), Expr::int(k as i64)),
            ),
            u_var,
            t,
        ) {
            let exp_factor = Expr::exp(Expr::neg(Expr::mul(b_coeff, Expr::var(t))));
            let combined = Expr::mul(exp_factor, inv_u);
            return Ok(crate::simp::simp(&combined));
        }
    }

    // Case 3c: Repeated quadratic pole (c1*s + c0) / (s^2 + w^2)^k (k = 2..=6)
    if let Expr::Pow(base, exp) = &den
        && let Expr::Const(r) = exp.as_ref()
        && Rat::is_integer(r)
        && let Ok(k) = u32::try_from(&r.to_integer())
        && (2..=6).contains(&k)
        && let Some(w_sq) = extract_s2_plus_const(base.as_ref(), s)
        && let Some((c1, c0)) = extract_linear_s(&num, s)
    {
        let w = match &w_sq {
            Expr::Const(wr) => sqrt_exact_rational(wr)
                .map(Expr::constant)
                .unwrap_or_else(|| Expr::sqrt(w_sq.clone())),
            _ => Expr::sqrt(w_sq.clone()),
        };
        let wt = Expr::mul(w.clone(), Expr::var(t));
        // Known exact closed forms for k = 2, 3, 4
        let s_part = if !c1.is_zero() {
            let expr_s = match k {
                // L^-1{s / (s^2 + w^2)^2} = t*sin(w*t) / (2*w)
                2 => Expr::div(
                    Expr::mul(Expr::var(t), Expr::sin(wt.clone())),
                    Expr::mul(Expr::int(2), w.clone()),
                ),
                // L^-1{s / (s^2 + w^2)^3} = (t*sin(w*t) - w*t^2*cos(w*t)) / (8*w^3)
                3 => Expr::div(
                    Expr::sub(
                        Expr::mul(Expr::var(t), Expr::sin(wt.clone())),
                        Expr::mul(
                            Expr::mul(w.clone(), Expr::pow(Expr::var(t), Expr::int(2))),
                            Expr::cos(wt.clone()),
                        ),
                    ),
                    Expr::mul(Expr::int(8), Expr::pow(w.clone(), Expr::int(3))),
                ),
                // L^-1{s / (s^2 + w^2)^4} = t*sin(w*t)/(16*w^5) - t^2*cos(w*t)/(16*w^4) - t^3*sin(w*t)/(48*w^3)
                4 => {
                    let t_var = Expr::var(t);
                    let t1 = Expr::div(
                        Expr::mul(t_var.clone(), Expr::sin(wt.clone())),
                        Expr::mul(Expr::int(16), Expr::pow(w.clone(), Expr::int(5))),
                    );
                    let t2 = Expr::div(
                        Expr::mul(
                            Expr::pow(t_var.clone(), Expr::int(2)),
                            Expr::cos(wt.clone()),
                        ),
                        Expr::mul(Expr::int(16), Expr::pow(w.clone(), Expr::int(4))),
                    );
                    let t3 = Expr::div(
                        Expr::mul(Expr::pow(t_var, Expr::int(3)), Expr::sin(wt.clone())),
                        Expr::mul(Expr::int(48), Expr::pow(w.clone(), Expr::int(3))),
                    );
                    Expr::sub(Expr::sub(t1, t2), t3)
                }
                _ => return Err(TransformError::UnsupportedIlt(expr.to_string())),
            };
            Expr::mul(c1, expr_s)
        } else {
            Expr::int(0)
        };
        let c_part = if !c0.is_zero() {
            let expr_c = match k {
                // L^-1{1 / (s^2 + w^2)^2} = (sin(w*t) - w*t*cos(w*t)) / (2*w^3)
                2 => Expr::div(
                    Expr::sub(
                        Expr::sin(wt.clone()),
                        Expr::mul(Expr::mul(w.clone(), Expr::var(t)), Expr::cos(wt)),
                    ),
                    Expr::mul(Expr::int(2), Expr::pow(w, Expr::int(3))),
                ),
                _ => return Err(TransformError::UnsupportedIlt(expr.to_string())),
            };
            Expr::mul(c0, expr_c)
        } else {
            Expr::int(0)
        };
        let sum = Expr::add(s_part, c_part);
        return Ok(crate::simp::simp(&sum));
    }

    // Case 3d: Factored polynomial denominator over Q(s) with potentially symbolic numerator
    // coefficients (e.g., `f(0)`, `at('diff(g(x),x,1), x=0)` from `desolve`).
    if den.variables() == [s.to_string()]
        && let Ok(res) = ilt_factored_symbolic_num(&num, &den, s, t)
    {
        return Ok(res);
    }

    // Case 4: General quadratic denominator a*s^2 + b*s + c (completed square!)
    if let Some((qa, qb, qc)) = extract_quadratic_s(&den, s)
        && !qa.is_zero()
        && let Some((nc1, nc0)) = extract_linear_s(&num, s)
    {
        let simp = |e: Expr| crate::simp::simp(&e);
        // Normalize monic: s^2 + p*s + q
        let p = simp(Expr::div(qb, qa.clone()));
        let q = simp(Expr::div(qc, qa.clone()));
        let nc1 = simp(Expr::div(nc1, qa.clone()));
        let nc0 = simp(Expr::div(nc0, qa));
        // Shift u = s + p/2  =>  s = u - p/2,  denom = u^2 + (q - p^2/4)
        let alpha = simp(Expr::div(p.clone(), Expr::int(2)));
        let disc = simp(Expr::sub(q, Expr::pow(alpha.clone(), Expr::int(2))));
        let uc0 = simp(Expr::sub(nc0, Expr::mul(nc1.clone(), alpha.clone())));
        let alpha_is_zero = alpha.is_zero();
        let exp_factor = if alpha_is_zero {
            Expr::int(1)
        } else {
            Expr::exp(Expr::neg(Expr::mul(alpha, Expr::var(t))))
        };
        // Check if disc == 0 => (u)^2 repeated real pole
        if disc.is_zero() {
            let core = Expr::add(nc1, Expr::mul(uc0, Expr::var(t)));
            return Ok(simp(Expr::mul(exp_factor, core)));
        }
        // Check if disc < 0 => hyperbolic (u^2 - w^2)
        if let Expr::Neg(neg_disc) = &disc {
            let w = simp(Expr::sqrt(neg_disc.as_ref().clone()));
            let wt = Expr::mul(w.clone(), Expr::var(t));
            let cosh_part = Expr::mul(nc1, Expr::cosh(wt.clone()));
            let sinh_part = Expr::mul(Expr::div(uc0, w), Expr::sinh(wt));
            return Ok(simp(Expr::mul(exp_factor, Expr::add(cosh_part, sinh_part))));
        }
        if let Expr::Const(r) = &disc
            && r.is_negative()
        {
            let pos_r = -r;
            let w = sqrt_exact_rational(&pos_r)
                .map(Expr::constant)
                .unwrap_or_else(|| Expr::sqrt(Expr::constant(pos_r)));
            let wt = Expr::mul(w.clone(), Expr::var(t));
            let cosh_part = Expr::mul(nc1, Expr::cosh(wt.clone()));
            let sinh_part = Expr::mul(Expr::div(uc0, w), Expr::sinh(wt));
            return Ok(simp(Expr::mul(exp_factor, Expr::add(cosh_part, sinh_part))));
        }
        // Default: trigonometric (u^2 + w^2)
        let w = match &disc {
            Expr::Const(r) => sqrt_exact_rational(r)
                .map(Expr::constant)
                .unwrap_or_else(|| Expr::sqrt(disc.clone())),
            Expr::Pow(b, e) if e.as_ref() == &Expr::int(2) => b.as_ref().clone(),
            _ => Expr::sqrt(disc.clone()),
        };
        let wt = Expr::mul(w.clone(), Expr::var(t));
        if alpha_is_zero && nc1.is_zero() && uc0.is_one() {
            return Ok(Expr::div(Expr::sin(wt), w));
        }
        if alpha_is_zero && uc0.is_zero() && nc1.is_one() {
            return Ok(Expr::cos(wt));
        }
        let cos_part = Expr::mul(nc1, Expr::cos(wt.clone()));
        let sin_part = Expr::mul(Expr::div(uc0, w), Expr::sin(wt));
        return Ok(simp(Expr::mul(exp_factor, Expr::add(cos_part, sin_part))));
    }

    // Case 5: Cubic sum/diff `s^3 + a^3` => exact closed form (Matches `rtest_ilt.mac`)
    if let Expr::Add(x, y) = &den
        && !num.variables().contains(&s.to_string())
    {
        for (s_side, a_side) in [(x.as_ref(), y.as_ref()), (y.as_ref(), x.as_ref())] {
            if let Expr::Pow(sb, se) = s_side
                && matches!(sb.as_ref(), Expr::Var(v) if v == s)
                && **se == Expr::int(3)
                && let Expr::Pow(ab, ae) = a_side
                && !ab.variables().contains(&s.to_string())
                && **ae == Expr::int(3)
            {
                let a = (**ab).clone();
                let a2 = Expr::pow(a.clone(), Expr::int(2));
                let three_a2 = Expr::mul(Expr::int(3), a2.clone());
                let half_at = Expr::div(Expr::mul(a.clone(), Expr::var(t)), Expr::int(2));
                let rt3_half_at = Expr::div(
                    Expr::mul(Expr::mul(Expr::sqrt(Expr::int(3)), a.clone()), Expr::var(t)),
                    Expr::int(2),
                );
                let exp_pos = Expr::exp(half_at);
                let osc = Expr::sub(
                    Expr::div(
                        Expr::sin(rt3_half_at.clone()),
                        Expr::mul(Expr::sqrt(Expr::int(3)), a2),
                    ),
                    Expr::div(Expr::cos(rt3_half_at), three_a2.clone()),
                );
                let exp_neg = Expr::div(Expr::exp(Expr::neg(Expr::mul(a, Expr::var(t)))), three_a2);
                let res = Expr::mul(num, Expr::add(Expr::mul(exp_pos, osc), exp_neg));
                return Ok(crate::simp::simp(&res));
            }
        }
    }

    // Case 6: Partial-fraction decomposition via `partfrac`
    if let Ok(pf) = partfrac(expr, s)
        && pf != *expr
    {
        return try_ilt(&pf, s, t);
    }

    Err(TransformError::UnsupportedIlt(expr.to_string()))
}

fn extract_s2_plus_const(expr: &Expr, s: &str) -> Option<Expr> {
    if let Expr::Add(a, b) = expr {
        if extract_s_squared(a, s).is_some() && !b.variables().contains(&s.to_string()) {
            return Some((**b).clone());
        }
        if extract_s_squared(b, s).is_some() && !a.variables().contains(&s.to_string()) {
            return Some((**a).clone());
        }
    }
    None
}

/// Decompose `num(s) / den(s)` when `den` is a pure polynomial in `s` over `Q`
/// that factors into >= 2 distinct factors, allowing `num` to hold arbitrary
/// `s`-free symbolic coefficients (including `Expr::Call` like `f(0)` or `at(...)`).
fn ilt_factored_symbolic_num(
    num: &Expr,
    den: &Expr,
    s: &str,
    t: &str,
) -> Result<Expr, TransformError> {
    let mut ctx = crate::poly::VarContext::new();
    ctx.add(s);
    let den_frac = crate::poly::rat::to_fraction(den, &ctx)
        .map_err(|e| TransformError::UnsupportedIlt(e.to_string()))?
        .reduce();
    if den_frac.den.degree() != 0 || den_frac.num.degree() < 2 {
        return Err(TransformError::UnsupportedIlt(
            "not a degree>=2 polynomial denominator".into(),
        ));
    }
    let (_, factors) = crate::poly::factor::factor_poly_list(&den_frac.num);
    if factors.len() < 2 {
        return Err(TransformError::UnsupportedIlt(
            "denominator has fewer than 2 distinct factors".into(),
        ));
    }
    // Expand numerator and collect coefficients of each power s^k.
    let num_exp = crate::poly::expand(num);
    let mut coeffs: std::collections::BTreeMap<u32, Expr> = std::collections::BTreeMap::new();
    fn collect_terms(e: &Expr, neg: bool, out: &mut Vec<(bool, Expr)>) {
        match e {
            Expr::Add(a, b) => {
                collect_terms(a, neg, out);
                collect_terms(b, neg, out);
            }
            Expr::Sub(a, b) => {
                collect_terms(a, neg, out);
                collect_terms(b, !neg, out);
            }
            Expr::Neg(a) => collect_terms(a, !neg, out),
            _ => out.push((neg, e.clone())),
        }
    }
    fn collect_mul(e: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Mul(a, b) => {
                collect_mul(a, out);
                collect_mul(b, out);
            }
            Expr::Neg(a) => {
                out.push(Expr::int(-1));
                collect_mul(a, out);
            }
            _ => out.push(e.clone()),
        }
    }
    let mut terms = Vec::new();
    collect_terms(&num_exp, false, &mut terms);
    for (neg, term) in terms {
        if crate::cancel::is_cancelled() {
            return Err(TransformError::UnsupportedIlt("cancelled".into()));
        }
        let mut factors_t = Vec::new();
        collect_mul(&term, &mut factors_t);
        let mut deg = 0u32;
        let mut c_parts = Vec::new();
        for f in factors_t {
            if matches!(&f, Expr::Var(v) if v == s) {
                deg = deg.saturating_add(1);
            } else if let Expr::Pow(b, e) = &f
                && matches!(b.as_ref(), Expr::Var(v) if v == s)
            {
                let Expr::Const(r) = e.as_ref() else {
                    return Err(TransformError::UnsupportedIlt(
                        "non-const s exponent".into(),
                    ));
                };
                if !Rat::is_integer(r) {
                    return Err(TransformError::UnsupportedIlt("non-int s exponent".into()));
                }
                let d = u32::try_from(&r.to_integer())
                    .map_err(|_| TransformError::UnsupportedIlt("bad s exponent".into()))?;
                deg = deg.saturating_add(d);
            } else if !f.variables().contains(&s.to_string()) {
                c_parts.push(f);
            } else {
                return Err(TransformError::UnsupportedIlt(
                    "non-polynomial numerator in s".into(),
                ));
            }
        }
        let mut c_expr = c_parts
            .into_iter()
            .reduce(Expr::mul)
            .unwrap_or_else(|| Expr::int(1));
        if neg {
            c_expr = Expr::neg(c_expr);
        }
        coeffs
            .entry(deg)
            .and_modify(|prev| *prev = Expr::add(prev.clone(), c_expr.clone()))
            .or_insert(c_expr);
    }

    let mut acc = Expr::int(0);
    for (deg, c_raw) in coeffs {
        if crate::cancel::is_cancelled() {
            return Err(TransformError::UnsupportedIlt("cancelled".into()));
        }
        let c = crate::simp::simp(&c_raw);
        if c.is_zero() {
            continue;
        }
        let s_pow = if deg == 0 {
            Expr::int(1)
        } else if deg == 1 {
            Expr::var(s)
        } else {
            Expr::pow(Expr::var(s), Expr::int(deg as i64))
        };
        let pf = partfrac(&Expr::div(s_pow, den.clone()), s)
            .map_err(|e| TransformError::UnsupportedIlt(e.to_string()))?;
        let ilt_k = try_ilt(&pf, s, t)?;
        let scaled = if c.is_one() {
            ilt_k
        } else {
            Expr::mul(c, ilt_k)
        };
        acc = Expr::add(acc, scaled);
    }
    Ok(crate::simp::simp(&crate::poly::expand(&acc)))
}

/// Extract `(a, b, c)` from polynomial `a*s^2 + b*s + c` with `a, b, c` free of `s`.
fn extract_quadratic_s(expr: &Expr, s: &str) -> Option<(Expr, Expr, Expr)> {
    let e = crate::poly::expand(expr);
    let mut terms = Vec::new();
    fn collect_add(e: &Expr, neg: bool, out: &mut Vec<(bool, Expr)>) {
        match e {
            Expr::Add(a, b) => {
                collect_add(a, neg, out);
                collect_add(b, neg, out);
            }
            Expr::Sub(a, b) => {
                collect_add(a, neg, out);
                collect_add(b, !neg, out);
            }
            Expr::Neg(a) => collect_add(a, !neg, out),
            _ => out.push((neg, e.clone())),
        }
    }
    collect_add(&e, false, &mut terms);
    let mut c2 = Expr::int(0);
    let mut c1 = Expr::int(0);
    let mut c0 = Expr::int(0);
    for (neg, t) in terms {
        let signed = |x: Expr| if neg { Expr::neg(x) } else { x };
        if !t.variables().contains(&s.to_string()) {
            c0 = Expr::add(c0, signed(t));
            continue;
        }
        // Check degree in s
        let mut factors = Vec::new();
        fn collect_mul(e: &Expr, out: &mut Vec<Expr>) {
            match e {
                Expr::Mul(a, b) => {
                    collect_mul(a, out);
                    collect_mul(b, out);
                }
                _ => out.push(e.clone()),
            }
        }
        collect_mul(&t, &mut factors);
        let mut deg = 0i64;
        let mut coeff_parts = Vec::new();
        for f in factors {
            if matches!(&f, Expr::Var(v) if v == s) {
                deg += 1;
            } else if let Expr::Pow(b, exp) = &f
                && matches!(b.as_ref(), Expr::Var(v) if v == s)
            {
                if let Expr::Const(r) = exp.as_ref()
                    && Rat::is_integer(r)
                {
                    use num_traits::ToPrimitive;
                    let d = r.to_integer().to_i64()?;
                    if !(0..=2).contains(&d) {
                        return None;
                    }
                    deg += d;
                } else {
                    return None;
                }
            } else if !f.variables().contains(&s.to_string()) {
                coeff_parts.push(f);
            } else {
                return None;
            }
        }
        let coeff = coeff_parts
            .into_iter()
            .reduce(Expr::mul)
            .unwrap_or_else(|| Expr::int(1));
        match deg {
            0 => c0 = Expr::add(c0, signed(coeff)),
            1 => c1 = Expr::add(c1, signed(coeff)),
            2 => c2 = Expr::add(c2, signed(coeff)),
            _ => return None,
        }
    }
    let c2 = crate::simp::simp(&c2);
    let c1 = crate::simp::simp(&c1);
    let c0 = crate::simp::simp(&c0);
    if c2.is_zero() {
        None
    } else {
        Some((c2, c1, c0))
    }
}

/// Helper: check if `expr` is of the form $s^2$
fn extract_s_squared(expr: &Expr, s: &str) -> Option<Expr> {
    match expr {
        Expr::Pow(b, e) => match (b.as_ref(), e.as_ref()) {
            (Expr::Var(v), Expr::Const(r))
                if v == s && r == &BigRational::from_integer(2.into()) =>
            {
                Some(Expr::int(1))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Helper: extract linear coefficient $c$ from $c \cdot t$ or $-c \cdot t$ or $t$.
fn extract_linear_coeff(expr: &Expr, t: &str) -> Option<Expr> {
    match expr {
        Expr::Var(n) if n == t => Some(Expr::int(1)),
        Expr::Neg(inner) => {
            let c = extract_linear_coeff(inner, t)?;
            Some(Expr::neg(c))
        }
        Expr::Mul(a, b) => {
            if matches!(b.as_ref(), Expr::Var(n) if n == t)
                && !a.variables().contains(&t.to_string())
            {
                Some(*a.clone())
            } else if matches!(a.as_ref(), Expr::Var(n) if n == t)
                && !b.variables().contains(&t.to_string())
            {
                Some(*b.clone())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Helper: extract coefficient $c$ from $e^{c \cdot t}$.
fn extract_linear_affine(expr: &Expr, t: &str) -> Option<(Expr, Expr)> {
    if !expr.variables().contains(&t.to_string()) {
        return None;
    }
    if let Some(a) = extract_linear_coeff(expr, t) {
        return Some((a, Expr::int(0)));
    }
    match expr {
        Expr::Neg(inner) => {
            let (a, b) = extract_linear_affine(inner, t)?;
            Some((Expr::neg(a), Expr::neg(b)))
        }
        Expr::Add(x, y) => {
            let x_has = x.variables().contains(&t.to_string());
            let y_has = y.variables().contains(&t.to_string());
            match (x_has, y_has) {
                (true, false) => {
                    let (a, b) = extract_linear_affine(x, t)?;
                    Some((a, Expr::add(b, y.as_ref().clone())))
                }
                (false, true) => {
                    let (a, b) = extract_linear_affine(y, t)?;
                    Some((a, Expr::add(x.as_ref().clone(), b)))
                }
                _ => None,
            }
        }
        Expr::Sub(x, y) => {
            let x_has = x.variables().contains(&t.to_string());
            let y_has = y.variables().contains(&t.to_string());
            match (x_has, y_has) {
                (true, false) => {
                    let (a, b) = extract_linear_affine(x, t)?;
                    Some((a, Expr::sub(b, y.as_ref().clone())))
                }
                (false, true) => {
                    let (a, b) = extract_linear_affine(y, t)?;
                    Some((Expr::neg(a), Expr::sub(x.as_ref().clone(), b)))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn extract_exp_affine(expr: &Expr, t: &str) -> Option<(Expr, Expr)> {
    match expr {
        Expr::Exp(arg) => extract_linear_affine(arg, t),
        Expr::Pow(base, exp) if matches!(base.as_ref(), Expr::E) => extract_linear_affine(exp, t),
        _ => None,
    }
}

fn extract_unit_step_shift(expr: &Expr, t: &str) -> Option<Expr> {
    let arg = match expr {
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(
            crate::specfn::SpecialFnKind::UnitStep | crate::specfn::SpecialFnKind::Hstep,
            args,
        ) => args.first()?,
        Expr::Call(name, args) if name == "unit_step" || name == "hstep" => args.first()?,
        _ => return None,
    };
    let (a, b) = extract_linear_affine(arg, t)?;
    if a.is_one() {
        let shift = crate::simp::simp(&Expr::neg(b));
        if shift.is_zero() {
            Some(Expr::int(0))
        } else {
            Some(shift)
        }
    } else {
        None
    }
}

/// Substitute variable `var` with `val` in `expr`.
pub fn subst(expr: &Expr, var: &str, val: &Expr) -> Expr {
    match expr {
        Expr::Var(n) if n == var => val.clone(),
        Expr::Const(_) | Expr::Var(_) | Expr::Pi | Expr::E => expr.clone(),
        #[cfg(feature = "complex")]
        Expr::I => Expr::I,
        #[cfg(feature = "bfloat")]
        Expr::Bfloat(_) => expr.clone(),
        Expr::Add(a, b) => Expr::add(subst(a, var, val), subst(b, var, val)),
        Expr::Sub(a, b) => Expr::sub(subst(a, var, val), subst(b, var, val)),
        Expr::Mul(a, b) => Expr::mul(subst(a, var, val), subst(b, var, val)),
        Expr::Div(a, b) => Expr::div(subst(a, var, val), subst(b, var, val)),
        Expr::Pow(a, b) => Expr::pow(subst(a, var, val), subst(b, var, val)),
        Expr::Neg(a) => Expr::neg(subst(a, var, val)),
        Expr::Sin(a) => Expr::sin(subst(a, var, val)),
        Expr::Cos(a) => Expr::cos(subst(a, var, val)),
        Expr::Tan(a) => Expr::tan(subst(a, var, val)),
        Expr::Exp(a) => Expr::exp(subst(a, var, val)),
        Expr::Ln(a) => Expr::ln(subst(a, var, val)),
        Expr::Sqrt(a) => Expr::sqrt(subst(a, var, val)),
        Expr::Sinh(a) => Expr::sinh(subst(a, var, val)),
        Expr::Cosh(a) => Expr::cosh(subst(a, var, val)),
        Expr::Tanh(a) => Expr::tanh(subst(a, var, val)),
        Expr::Asin(a) => Expr::asin(subst(a, var, val)),
        Expr::Acos(a) => Expr::acos(subst(a, var, val)),
        Expr::Atan(a) => Expr::atan(subst(a, var, val)),
        Expr::Abs(a) => Expr::abs(subst(a, var, val)),
        Expr::Atan2(y, x) => Expr::atan2(subst(y, var, val), subst(x, var, val)),
        Expr::Factorial(a) => Expr::factorial(subst(a, var, val)),
        Expr::Tensor(name, idx) => Expr::tensor(name, idx.clone()),
        Expr::Derivative(a, b) => Expr::derivative(subst(a, var, val), subst(b, var, val)),
        Expr::Integral(a, b) => Expr::integral(subst(a, var, val), subst(b, var, val)),
        Expr::Sum(a, b, c, d) => Expr::sum(
            subst(a, var, val),
            subst(b, var, val),
            subst(c, var, val),
            subst(d, var, val),
        ),
        Expr::Matrix(rows) => Expr::matrix(
            rows.iter()
                .map(|r| r.iter().map(|e| subst(e, var, val)).collect())
                .collect(),
        ),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => {
            Expr::SpecialFn(*kind, args.iter().map(|a| subst(a, var, val)).collect())
        }
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|a| subst(a, var, val)).collect(),
        ),
    }
}

/// Helper: exact rational square root if a perfect square
fn sqrt_exact_rational(r: &BigRational) -> Option<BigRational> {
    if r.is_negative() {
        return None;
    }
    let num_sqrt = r.numer().sqrt();
    let den_sqrt = r.denom().sqrt();
    if &num_sqrt * &num_sqrt == *r.numer() && &den_sqrt * &den_sqrt == *r.denom() {
        Some(BigRational::new(num_sqrt, den_sqrt))
    } else {
        None
    }
}
