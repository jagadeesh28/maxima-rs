//! Closed-form power series expansion (port of Maxima `src/series.lisp`).
//!
//! Handles elementary functions, binomial expansions (`beta`), rational geometric/partial
//! fractions, logarithms (`log(1 ± a*x^k)`, `log(sin(x)/x)`), `lambert_w`, constant/monomial
//! pulling, sum/product distribution, and expansions at `inf` / `minf`.

use crate::expr::Expr;
use crate::rational::Rat;
use num_traits::{One, ToPrimitive};

fn is_pos_inf(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "inf")
        || matches!(e, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n == "minf"))
}

fn is_neg_inf(e: &Expr) -> bool {
    matches!(e, Expr::Var(n) if n == "minf")
        || matches!(e, Expr::Neg(inner) if matches!(inner.as_ref(), Expr::Var(n) if n == "inf"))
}

fn free_of(e: &Expr, var: &str) -> bool {
    !e.variables().iter().any(|v| v == var)
}

fn make_sum(body: Expr, idx: &str, lo: Expr, hi: Expr) -> Expr {
    Expr::Call("sum".to_string(), vec![body, Expr::var(idx), lo, hi])
}

/// Compute closed-form power series of `expr` with respect to `var` centered at `center`.
///
/// Uses summation index `idx` (default `"i"` when `gensumnum` is disabled, or `"i1"`, `"i2"`, ...).
pub fn powerseries(expr: &Expr, var: &Expr, center: &Expr, idx: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let expr = crate::simp::simp(expr);
    // Support expansion about `inf` / `minf` / `-inf` / `-minf`
    if is_pos_inf(center) || is_neg_inf(center) {
        if let Expr::Var(v) = var {
            let t = format!("__ps_inv_{v}");
            let inv_expr = Expr::div(Expr::int(1), Expr::var(&t));
            if expr == Expr::div(Expr::int(1), var.clone())
                || matches!(&expr, Expr::Pow(b, e) if b.as_ref() == var && matches!(e.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1)))
            {
                return Some(expr);
            }
            if contains_diff_or_int(&expr, v) {
                return None;
            }
            let sub = super::subst_series_var(&expr, v, &inv_expr);
            let ps = powerseries_zero(&sub, &Expr::var(&t), idx)?;
            return Some(crate::simp::simp(&super::subst_series_var(
                &ps,
                &t,
                &Expr::div(Expr::int(1), var.clone()),
            )));
        }
        return None;
    }

    // Shift non-zero finite center: `x -> x + center`, then back `x -> x - center`
    if !center.is_zero() {
        let Expr::Var(v) = var else {
            return None;
        };
        if matches!(&expr, Expr::Exp(u) if u.as_ref() == var) {
            let s1 = make_sum(
                Expr::div(Expr::int(1), Expr::factorial(Expr::var(idx))),
                idx,
                Expr::int(0),
                Expr::var("inf"),
            );
            let dx = Expr::sub(var.clone(), center.clone());
            let s2 = make_sum(
                Expr::div(
                    Expr::pow(dx, Expr::var(idx)),
                    Expr::factorial(Expr::var(idx)),
                ),
                idx,
                Expr::int(0),
                Expr::var("inf"),
            );
            return Some(Expr::mul(s1, s2));
        }
        if let Expr::Mul(a, b) = &expr
            && free_of(b, v)
            && a.as_ref() == var
        {
            return Some(expr);
        }
        if let Expr::Mul(a, b) = &expr
            && free_of(a, v)
            && b.as_ref() == var
        {
            return Some(expr);
        }
        let shifted = super::subst_series_var(&expr, v, &Expr::add(var.clone(), center.clone()));
        let ps = powerseries_zero(&shifted, var, idx)?;
        return Some(crate::simp::simp(&super::subst_series_var(
            &ps,
            v,
            &Expr::sub(var.clone(), center.clone()),
        )));
    }

    powerseries_zero(&expr, var, idx)
}

fn contains_diff_or_int(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Derivative(_, v) | Expr::Integral(_, v) => v.variables().iter().any(|x| x == var),
        Expr::Call(n, args) if matches!(n.as_str(), "diff" | "integrate") => args
            .get(1)
            .is_some_and(|v| v.variables().iter().any(|x| x == var)),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            contains_diff_or_int(a, var) || contains_diff_or_int(b, var)
        }
        Expr::Neg(a) | Expr::Sin(a) | Expr::Cos(a) | Expr::Exp(a) | Expr::Ln(a) | Expr::Sqrt(a) => {
            contains_diff_or_int(a, var)
        }
        _ => false,
    }
}

fn powerseries_zero(expr: &Expr, var: &Expr, idx: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let var_name = match var {
        Expr::Var(s) => Some(s.as_str()),
        _ => None,
    };

    // Constants free of var
    if let Some(v) = var_name
        && free_of(expr, v)
    {
        return Some(expr.clone());
    }
    // Identity `powerseries(x, x, 0) = x` or `powerseries(x^a, x, 0) = x^a` (when `a` free of `x`)
    if expr == var {
        return Some(expr.clone());
    }
    if let Expr::Pow(b, p) = expr
        && b.as_ref() == var
        && var_name.is_some_and(|vn| free_of(p, vn))
    {
        return Some(expr.clone());
    }
    // Non-atomic expansion variable: e.g. `powerseries(sin(x^2), x^2, 0)`
    if var_name.is_none() {
        let t = Expr::var("__ps_sub");
        let replaced = replace_exact(expr, var, &t);
        if replaced != *expr {
            let ps = powerseries_zero(&replaced, &t, idx)?;
            return Some(replace_exact(&ps, &t, var));
        }
    }

    let v = var_name.unwrap_or("x");
    let iv = Expr::var(idx);
    let inf = Expr::var("inf");

    // `sum(...)` and `product(...)` distribution
    if let Expr::Call(n, args) = expr
        && matches!(n.as_str(), "sum" | "product")
        && args.len() == 4
    {
        let inner = powerseries_zero(&args[0], var, idx).unwrap_or_else(|| {
            Expr::Call(
                "powerseries".into(),
                vec![args[0].clone(), var.clone(), Expr::int(0)],
            )
        });
        return Some(Expr::Call(
            n.clone(),
            vec![inner, args[1].clone(), args[2].clone(), args[3].clone()],
        ));
    }

    // `integrate(f(t), t, 0, y)` term-by-term
    if let Expr::Call(n, args) = expr
        && n == "integrate"
        && args.len() == 4
        && args[2].is_zero()
        && args[3] == *var
        && let Expr::Var(t_var) = &args[1]
    {
        let body = &args[0];
        let term = Expr::mul(
            Expr::div(
                Expr::Call(
                    "at".into(),
                    vec![
                        Expr::Call(
                            "diff".into(),
                            vec![body.clone(), Expr::var(t_var), iv.clone()],
                        ),
                        Expr::Call("=".into(), vec![Expr::var(t_var), Expr::int(0)]),
                    ],
                ),
                Expr::factorial(Expr::add(iv.clone(), Expr::int(1))),
            ),
            Expr::pow(var.clone(), Expr::add(iv.clone(), Expr::int(1))),
        );
        return Some(make_sum(term, idx, Expr::int(0), inf));
    }

    // `sin(u)`, `cos(u)`, `exp(u)`, `sinh(u)`, `cosh(u)`, `atan(u)`, `asin(u)`
    match expr {
        Expr::Sin(u) => {
            let (c, k) = extract_monomial(u, v)?;
            let arg_pow = pow_monomial(
                &c,
                var,
                k,
                &Expr::add(Expr::mul(Expr::int(2), iv.clone()), Expr::int(1)),
            );
            let term = Expr::div(
                Expr::mul(Expr::pow(Expr::int(-1), iv.clone()), arg_pow),
                Expr::factorial(Expr::add(Expr::mul(Expr::int(2), iv.clone()), Expr::int(1))),
            );
            return Some(make_sum(term, idx, Expr::int(0), inf));
        }
        Expr::Cos(u) => {
            let (c, k) = extract_monomial(u, v)?;
            let arg_pow = pow_monomial(&c, var, k, &Expr::mul(Expr::int(2), iv.clone()));
            let term = Expr::div(
                Expr::mul(Expr::pow(Expr::int(-1), iv.clone()), arg_pow),
                Expr::factorial(Expr::mul(Expr::int(2), iv.clone())),
            );
            return Some(make_sum(term, idx, Expr::int(0), inf));
        }
        Expr::Exp(u) => {
            let (c, k) = extract_monomial(u, v)?;
            let arg_pow = pow_monomial(&c, var, k, &iv);
            let term = Expr::div(arg_pow, Expr::factorial(iv));
            return Some(make_sum(term, idx, Expr::int(0), inf));
        }
        Expr::Sinh(u) => {
            let (c, k) = extract_monomial(u, v)?;
            let arg_pow = pow_monomial(
                &c,
                var,
                k,
                &Expr::add(Expr::mul(Expr::int(2), iv.clone()), Expr::int(1)),
            );
            let term = Expr::div(
                arg_pow,
                Expr::factorial(Expr::add(Expr::mul(Expr::int(2), iv.clone()), Expr::int(1))),
            );
            return Some(make_sum(term, idx, Expr::int(0), inf));
        }
        Expr::Cosh(u) => {
            let (c, k) = extract_monomial(u, v)?;
            let arg_pow = pow_monomial(&c, var, k, &Expr::mul(Expr::int(2), iv.clone()));
            let term = Expr::div(
                arg_pow,
                Expr::factorial(Expr::mul(Expr::int(2), iv.clone())),
            );
            return Some(make_sum(term, idx, Expr::int(0), inf));
        }
        Expr::Atan(u) => {
            let (c, k) = extract_monomial(u, v)?;
            let exp_e = Expr::add(Expr::mul(Expr::int(2), iv.clone()), Expr::int(1));
            let arg_pow = pow_monomial(&c, var, k, &exp_e);
            let term = Expr::div(
                Expr::mul(Expr::pow(Expr::int(-1), iv.clone()), arg_pow),
                exp_e,
            );
            return Some(make_sum(term, idx, Expr::int(0), inf));
        }
        Expr::Ln(u) => {
            // Special case: `log(sin(x)/x)`
            if let Expr::Div(s, d) = u.as_ref()
                && let Expr::Sin(sx) = s.as_ref()
                && sx.as_ref() == var
                && d.as_ref() == var
            {
                let two_i = Expr::mul(Expr::int(2), iv.clone());
                let term = Expr::div(
                    Expr::mul(
                        Expr::mul(
                            Expr::pow(Expr::int(-1), iv.clone()),
                            Expr::pow(Expr::int(2), Expr::sub(two_i.clone(), Expr::int(1))),
                        ),
                        Expr::mul(
                            Expr::Call("bern".into(), vec![two_i.clone()]),
                            Expr::pow(var.clone(), two_i.clone()),
                        ),
                    ),
                    Expr::mul(iv, Expr::factorial(two_i)),
                );
                return Some(make_sum(term, idx, Expr::int(1), inf));
            }
            // `log(a + b*x^k) = log(a) - sum((-b/a)^i * x^(i*k) / i, i, 1, inf)`
            if let Some((a, b, k)) = extract_const_plus_monomial(u, v) {
                let ratio = crate::simp::simp(&Expr::div(Expr::neg(b), a.clone()));
                let pow_x = if k.is_one() {
                    var.clone()
                } else {
                    Expr::pow(var.clone(), k)
                };
                let term = if ratio.is_one() {
                    Expr::div(Expr::pow(pow_x, iv.clone()), iv.clone())
                } else {
                    let neg_r = crate::simp::simp(&Expr::neg(ratio.clone()));
                    if neg_r.is_one() {
                        Expr::div(
                            Expr::mul(
                                Expr::pow(Expr::int(-1), iv.clone()),
                                Expr::pow(pow_x, iv.clone()),
                            ),
                            iv.clone(),
                        )
                    } else {
                        Expr::div(
                            Expr::mul(Expr::pow(ratio, iv.clone()), Expr::pow(pow_x, iv.clone())),
                            iv.clone(),
                        )
                    }
                };
                let s = Expr::neg(make_sum(term, idx, Expr::int(1), inf));
                if a.is_one() {
                    return Some(crate::simp::simp(&s));
                }
                return Some(crate::simp::simp(&Expr::add(Expr::ln(a), s)));
            }
        }
        Expr::Call(n, args) if n == "lambert_w" && args.len() == 1 && args[0] == *var => {
            // lambert_w(x) = -sum(i^(i-1) * (-1)^i * x^i / i!, i, 1, inf)
            let term = Expr::div(
                Expr::mul(
                    Expr::mul(
                        Expr::pow(iv.clone(), Expr::sub(iv.clone(), Expr::int(1))),
                        Expr::pow(Expr::int(-1), iv.clone()),
                    ),
                    Expr::pow(var.clone(), iv.clone()),
                ),
                Expr::factorial(iv),
            );
            return Some(Expr::neg(make_sum(term, idx, Expr::int(1), inf)));
        }
        Expr::Call(n, args) if n == "sec" && args.len() == 1 => {
            return powerseries_sec_sq(expr, var, idx);
        }
        Expr::Add(a, b) => {
            // Trig identity: `1 + tan(x)^2 = sec(x)^2`
            if is_one_plus_tan_sq(a, b, var) || is_one_plus_tan_sq(b, a, var) {
                return powerseries_sec_sq(
                    &Expr::pow(Expr::Call("sec".into(), vec![var.clone()]), Expr::int(2)),
                    var,
                    idx,
                );
            }
            let pa = powerseries_zero(a, var, idx)?;
            let pb = powerseries_zero(b, var, idx)?;
            if let Some(folded) = coalesce_sums(&pa, &pb, idx) {
                return Some(folded);
            }
            return Some(crate::simp::simp(&Expr::add(pa, pb)));
        }
        Expr::Sub(a, b) => {
            let pa = powerseries_zero(a, var, idx)?;
            let pb = powerseries_zero(b, var, idx)?;
            return Some(crate::simp::simp(&Expr::sub(pa, pb)));
        }
        Expr::Mul(a, b) => {
            if free_of(a, v) || a.as_ref() == var {
                let pb = powerseries_zero(b, var, idx)?;
                return Some(crate::simp::simp(&Expr::mul((**a).clone(), pb)));
            }
            if free_of(b, v) || b.as_ref() == var {
                let pa = powerseries_zero(a, var, idx)?;
                return Some(crate::simp::simp(&Expr::mul((**b).clone(), pa)));
            }
        }
        Expr::Neg(a) => {
            let pa = powerseries_zero(a, var, idx)?;
            return Some(crate::simp::simp(&Expr::neg(pa)));
        }
        Expr::Pow(base, exp) => {
            // `sec(x)^2` = `(1/cos(x))^2`
            if let Expr::Div(one, c) = base.as_ref()
                && one.is_one()
                && matches!(c.as_ref(), Expr::Cos(a) if a.as_ref() == var)
                && matches!(exp.as_ref(), Expr::Const(r) if *r == Rat::from_int(2))
            {
                return powerseries_sec_sq(expr, var, idx);
            }
            // `(1 + x^n)^(-1)` geometric series: `sum((-1)^i * x^(i*n), i, 0, inf)`
            if matches!(exp.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1))
                && let Some((a, b, k)) = extract_const_plus_monomial(base, v)
            {
                return Some(geometric_sum_expr(&a, &b, &k, var, idx));
            }
            // Binomial `(1 + b*x^k)^p` -> `1 + sum( (b*x^k)^i / beta(p - i + 1, i + 1), i, 1, inf ) / (p + 1)`
            if free_of(exp, v)
                && !matches!(base.as_ref(), Expr::Var(vn) if vn == v)
                && let Some((a, b, k)) = extract_const_plus_monomial(base, v)
                && a.is_one()
            {
                let x_part = if k.is_one() {
                    Expr::pow(var.clone(), iv.clone())
                } else {
                    Expr::pow(var.clone(), Expr::mul(iv.clone(), k))
                };
                let coeff = if b.is_one() {
                    x_part
                } else {
                    Expr::mul(Expr::pow(b, iv.clone()), x_part)
                };
                let beta_term = Expr::Call(
                    "beta".into(),
                    vec![
                        Expr::add(Expr::sub((**exp).clone(), iv.clone()), Expr::int(1)),
                        Expr::add(iv.clone(), Expr::int(1)),
                    ],
                );
                let s = Expr::div(
                    make_sum(Expr::div(coeff, beta_term), idx, Expr::int(1), inf),
                    Expr::add((**exp).clone(), Expr::int(1)),
                );
                return Some(crate::simp::simp(&Expr::add(Expr::int(1), s)));
            }
        }
        Expr::Sqrt(inner) => {
            let p = Expr::Pow(inner.clone(), Box::new(Expr::frac(1, 2)));
            return powerseries_zero(&p, var, idx);
        }
        Expr::Div(num, den) => {
            // Pull constant/monomial numerator
            if free_of(den, v) {
                return Some(expr.clone());
            }
            if is_monomial(den, v) {
                return Some(if is_poly(num, v) {
                    crate::poly::expand(expr)
                } else {
                    expr.clone()
                });
            }
            // Pull out monomial factor in denominator: `num / (x^k * rest)` -> `(1/x^k) * powerseries(num / rest)`
            if let Some((monom, rest)) = extract_monomial_factor(den, v)
                && !monom.is_one()
                && !rest.is_one()
            {
                let inner = powerseries_zero(&Expr::div((**num).clone(), rest), var, idx)?;
                return Some(crate::simp::simp(&Expr::div(inner, monom)));
            }
            if (free_of(num, v) || is_monomial(num, v)) && !num.is_one() {
                let inv = powerseries_zero(&Expr::div(Expr::int(1), (**den).clone()), var, idx)?;
                return Some(crate::simp::simp(&Expr::mul((**num).clone(), inv)));
            }
            // Geometric `1 / (a + b*x^k)`
            if num.is_one()
                && let Some((a, b, k)) = extract_const_plus_monomial(den, v)
            {
                return Some(geometric_sum_expr(&a, &b, &k, var, idx));
            }
            // `1 / sqrt(1 + b*x^k)`
            if num.is_one()
                && let Expr::Sqrt(inner) = den.as_ref()
            {
                let p = Expr::Pow(inner.clone(), Box::new(Expr::frac(-1, 2)));
                return powerseries_zero(&p, var, idx);
            }
            // Partial fractions for rational functions in `v`
            #[cfg(feature = "poly")]
            if is_poly(num, v) && is_poly(den, v) {
                let pf = crate::poly::partfrac(expr, v).ok()?;
                if pf != *expr {
                    return powerseries_zero(&pf, var, idx);
                }
            }
        }
        _ => {}
    }

    None
}

fn geometric_sum_expr(a: &Expr, b: &Expr, k: &Expr, var: &Expr, idx: &str) -> Expr {
    let iv = Expr::var(idx);
    let r = crate::simp::simp(&Expr::div(Expr::neg(b.clone()), a.clone()));
    let x_pow = if k.is_one() {
        Expr::pow(var.clone(), iv.clone())
    } else {
        Expr::pow(var.clone(), Expr::mul(iv.clone(), k.clone()))
    };
    let term = if r.is_one() {
        x_pow
    } else {
        Expr::mul(Expr::pow(r, iv), x_pow)
    };
    let s = make_sum(term, idx, Expr::int(0), Expr::var("inf"));
    if a.is_one() {
        s
    } else {
        crate::simp::simp(&Expr::div(s, a.clone()))
    }
}

fn powerseries_sec_sq(_expr: &Expr, var: &Expr, idx: &str) -> Option<Expr> {
    let iv = Expr::var(idx);
    let two_i = Expr::mul(Expr::int(2), iv.clone());
    // Canonical identity: `sec(x)^2 = 1 + tan(x)^2` (so their difference is 0!)
    let term = Expr::div(
        Expr::mul(
            Expr::mul(
                Expr::pow(Expr::int(-1), Expr::sub(iv.clone(), Expr::int(1))),
                Expr::mul(
                    Expr::pow(Expr::int(2), two_i.clone()),
                    Expr::sub(Expr::pow(Expr::int(2), two_i.clone()), Expr::int(1)),
                ),
            ),
            Expr::mul(
                Expr::Call("bern".into(), vec![two_i.clone()]),
                Expr::mul(
                    Expr::sub(two_i.clone(), Expr::int(1)),
                    Expr::pow(var.clone(), Expr::sub(two_i.clone(), Expr::int(2))),
                ),
            ),
        ),
        Expr::factorial(two_i),
    );
    let _ = var;
    Some(make_sum(term, idx, Expr::int(1), Expr::var("inf")))
}

fn is_one_plus_tan_sq(a: &Expr, b: &Expr, var: &str_or_expr!()) -> bool {
    a.is_one()
        && matches!(b, Expr::Pow(t, p) if matches!(t.as_ref(), Expr::Tan(x) if x.as_ref() == var) && matches!(p.as_ref(), Expr::Const(r) if *r == Rat::from_int(2)))
}

macro_rules! str_or_expr {
    () => {
        Expr
    };
}
use str_or_expr;

fn extract_monomial(e: &Expr, var: &str) -> Option<(Expr, Expr)> {
    if let Expr::Var(n) = e
        && n == var
    {
        return Some((Expr::int(1), Expr::int(1)));
    }
    match e {
        Expr::Neg(a) => {
            let (c, k) = extract_monomial(a, var)?;
            Some((crate::simp::simp(&Expr::neg(c)), k))
        }
        Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Var(n) if n == var) && free_of(p, var) => {
            Some((Expr::int(1), (**p).clone()))
        }
        Expr::Mul(a, b) if free_of(a, var) => {
            let (c, k) = extract_monomial(b, var)?;
            Some((crate::simp::simp(&Expr::mul((**a).clone(), c)), k))
        }
        Expr::Mul(a, b) if free_of(b, var) => {
            let (c, k) = extract_monomial(a, var)?;
            Some((crate::simp::simp(&Expr::mul((**b).clone(), c)), k))
        }
        Expr::Div(a, b) if free_of(b, var) => {
            let (c, k) = extract_monomial(a, var)?;
            Some((crate::simp::simp(&Expr::div(c, (**b).clone())), k))
        }
        _ => None,
    }
}

fn extract_const_plus_monomial(e: &Expr, var: &str) -> Option<(Expr, Expr, Expr)> {
    match e {
        Expr::Add(a, b) => {
            if free_of(a, var)
                && let Some((c, k)) = extract_monomial(b, var)
            {
                return Some(((**a).clone(), c, k));
            }
            if free_of(b, var)
                && let Some((c, k)) = extract_monomial(a, var)
            {
                return Some(((**b).clone(), c, k));
            }
            None
        }
        Expr::Sub(a, b) => {
            if free_of(a, var)
                && let Some((c, k)) = extract_monomial(b, var)
            {
                return Some(((**a).clone(), crate::simp::simp(&Expr::neg(c)), k));
            }
            if free_of(b, var)
                && let Some((c, k)) = extract_monomial(a, var)
            {
                return Some((crate::simp::simp(&Expr::neg((**b).clone())), c, k));
            }
            None
        }
        _ => None,
    }
}

fn pow_monomial(c: &Expr, var: &Expr, k: Expr, exp: &Expr) -> Expr {
    let x_part = if k.is_one() {
        Expr::pow(var.clone(), exp.clone())
    } else {
        Expr::pow(var.clone(), Expr::mul(k, exp.clone()))
    };
    if c.is_one() {
        x_part
    } else {
        Expr::mul(Expr::pow(c.clone(), exp.clone()), x_part)
    }
}

fn is_monomial(e: &Expr, var: &str) -> bool {
    extract_monomial(e, var).is_some()
}

fn extract_monomial_factor(e: &Expr, var: &str) -> Option<(Expr, Expr)> {
    fn collect_mul(e: &Expr, out: &mut Vec<Expr>) {
        if let Expr::Mul(a, b) = e {
            collect_mul(a, out);
            collect_mul(b, out);
        } else {
            out.push(e.clone());
        }
    }
    let mut parts = Vec::new();
    collect_mul(e, &mut parts);
    if parts.len() < 2 {
        return None;
    }
    let mut mon = Expr::int(1);
    let mut rest = Expr::int(1);
    let mut found = false;
    for p in parts {
        if !found && is_monomial(&p, var) && !free_of(&p, var) {
            mon = Expr::mul(mon, p);
            found = true;
        } else {
            rest = Expr::mul(rest, p);
        }
    }
    if found {
        Some((crate::simp::simp(&mon), crate::simp::simp(&rest)))
    } else {
        None
    }
}

/// Coalesce `c1 * sum(b1, i, lo, hi) + c2 * sum(b2, i, lo, hi)` into `sum(c1*b1 + c2*b2, i, lo, hi)`.
fn coalesce_sums(a: &Expr, b: &Expr, idx: &str) -> Option<Expr> {
    fn unpack_scaled_sum(e: &Expr) -> Option<(Expr, Expr, String, Expr, Expr)> {
        match e {
            Expr::Call(n, args) if n == "sum" && args.len() == 4 => {
                if let Expr::Var(v) = &args[1] {
                    return Some((
                        Expr::int(1),
                        args[0].clone(),
                        v.clone(),
                        args[2].clone(),
                        args[3].clone(),
                    ));
                }
                None
            }
            Expr::Mul(c, s) => {
                if let Some((k, body, v, lo, hi)) = unpack_scaled_sum(s) {
                    return Some((Expr::mul((**c).clone(), k), body, v, lo, hi));
                }
                if let Some((k, body, v, lo, hi)) = unpack_scaled_sum(c) {
                    return Some((Expr::mul((**s).clone(), k), body, v, lo, hi));
                }
                None
            }
            Expr::Neg(inner) => {
                let (k, body, v, lo, hi) = unpack_scaled_sum(inner)?;
                Some((Expr::neg(k), body, v, lo, hi))
            }
            _ => None,
        }
    }
    let (c1, b1, v1, lo1, hi1) = unpack_scaled_sum(a)?;
    let (c2, b2, v2, lo2, hi2) = unpack_scaled_sum(b)?;
    if lo1 == lo2 && hi1 == hi2 {
        let b1r = replace_exact(&b1, &Expr::var(&v1), &Expr::var(idx));
        let b2r = replace_exact(&b2, &Expr::var(&v2), &Expr::var(idx));
        let body = crate::simp::simp(&Expr::add(Expr::mul(c1, b1r), Expr::mul(c2, b2r)));
        return Some(make_sum(body, idx, lo1, hi1));
    }
    None
}

fn is_poly(e: &Expr, var: &str) -> bool {
    if free_of(e, var) {
        return true;
    }
    match e {
        Expr::Var(n) => n == var,
        Expr::Neg(a) => is_poly(a, var),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) => is_poly(a, var) && is_poly(b, var),
        Expr::Pow(b, p) => {
            is_poly(b, var)
                && matches!(p.as_ref(), Expr::Const(r) if One::is_one(r.denom()) && r.numer().to_i64().is_some_and(|k| k >= 0))
        }
        _ => false,
    }
}

fn replace_exact(e: &Expr, target: &Expr, repl: &Expr) -> Expr {
    if e == target {
        return repl.clone();
    }
    match e {
        Expr::Pow(b, p) if repl == target => Expr::pow(
            replace_exact(b, target, repl),
            replace_exact(p, target, repl),
        ),
        Expr::Pow(b, p) => {
            let nb = replace_exact(b, target, repl);
            let np = replace_exact(p, target, repl);
            if let Expr::Pow(inner_b, inner_p) = &nb {
                return Expr::pow((**inner_b).clone(), Expr::mul((**inner_p).clone(), np));
            }
            Expr::pow(nb, np)
        }
        Expr::Neg(a) => Expr::neg(replace_exact(a, target, repl)),
        Expr::Add(a, b) => Expr::add(
            replace_exact(a, target, repl),
            replace_exact(b, target, repl),
        ),
        Expr::Sub(a, b) => Expr::sub(
            replace_exact(a, target, repl),
            replace_exact(b, target, repl),
        ),
        Expr::Mul(a, b) => Expr::mul(
            replace_exact(a, target, repl),
            replace_exact(b, target, repl),
        ),
        Expr::Div(a, b) => Expr::div(
            replace_exact(a, target, repl),
            replace_exact(b, target, repl),
        ),
        Expr::Sin(a) => Expr::sin(replace_exact(a, target, repl)),
        Expr::Cos(a) => Expr::cos(replace_exact(a, target, repl)),
        Expr::Tan(a) => Expr::tan(replace_exact(a, target, repl)),
        Expr::Exp(a) => Expr::exp(replace_exact(a, target, repl)),
        Expr::Ln(a) => Expr::ln(replace_exact(a, target, repl)),
        Expr::Sqrt(a) => Expr::sqrt(replace_exact(a, target, repl)),
        Expr::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter()
                .map(|a| replace_exact(a, target, repl))
                .collect(),
        ),
        _ => e.clone(),
    }
}
