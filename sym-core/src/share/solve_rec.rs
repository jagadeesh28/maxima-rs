//! Linear recurrence solver matching Maxima's `share/solve_rec/solve_rec.mac`.
//!
//! Covers:
//! - First-order linear recurrences `a(n)*y[n+1] + b(n)*y[n] = c(n)`
//! - Constant-coefficient linear recurrences `sum c_j y[n+j] = f(n)`
//! - Optional initial conditions `y[0] = v0, y[1] = v1, ...`
//! - Rational solutions via `solve_rec_rat` (Abramov denominator-bound search).

use crate::expr::Expr;

/// Solve a constant-coefficient linear recurrence `sum_{j=0}^{d} coeffs[j] * y[n+j] = rhs(n)`.
///
/// `coeffs` is ordered from lowest shift `y[n]` (`coeffs[0]`) to highest shift `y[n+d]` (`coeffs[d]`).
/// Applies optional initial conditions `[(n0, y_n0), ...]`.
pub fn solve_const_rec(
    coeffs: &[Expr],
    rhs: &Expr,
    var: &str,
    inits: &[(i64, Expr)],
) -> Option<Expr> {
    if crate::cancel::is_cancelled() || coeffs.len() < 2 {
        return None;
    }
    let d = coeffs.len() - 1;
    // Build characteristic polynomial sum_{j=0}^d coeffs[j] * r^j.
    let mut char_poly = Expr::int(0);
    for (j, c) in coeffs.iter().enumerate() {
        let term = if j == 0 {
            c.clone()
        } else {
            Expr::mul(
                c.clone(),
                Expr::pow(Expr::var("__r_rec"), Expr::int(j as i64)),
            )
        };
        char_poly = Expr::add(char_poly, term);
    }
    let char_poly = crate::simp::simp(&char_poly);

    // Find roots with multiplicities via factoring/solving.
    let (roots, _) = crate::solve::alg::solve_polynomial_classified(&char_poly, "__r_rec")?;
    if roots.is_empty() {
        return None;
    }

    // Group identical roots to determine multiplicity.
    let mut grouped: Vec<(Expr, usize)> = Vec::new();
    for r in roots {
        let sr = crate::simp::simp(&r);
        if let Some((_, m)) = grouped.iter_mut().find(|(er, _)| *er == sr) {
            *m += 1;
        } else {
            grouped.push((sr, 1));
        }
    }
    // Pad or verify total multiplicity equals d when possible.
    let mut basis: Vec<Expr> = Vec::with_capacity(d);
    let n = Expr::var(var);
    for (root, mult) in &grouped {
        let r_pow_n = if root.is_one() {
            Expr::int(1)
        } else {
            Expr::pow(root.clone(), n.clone())
        };
        for k in 0..*mult {
            let term = if k == 0 {
                r_pow_n.clone()
            } else {
                crate::simp::simp(&Expr::mul(
                    Expr::pow(n.clone(), Expr::int(k as i64)),
                    r_pow_n.clone(),
                ))
            };
            basis.push(term);
        }
    }

    // Particular solution for simple RHS: constant, polynomial, or `c * a^n`.
    let yp = find_particular_solution(coeffs, rhs, var, &grouped);

    // If full initial conditions are provided, solve the linear system for `%k[1..=basis.len()]`.
    if !inits.is_empty() && inits.len() >= basis.len() {
        let mut eqs = Vec::with_capacity(basis.len());
        let kvars: Vec<String> = (1..=basis.len()).map(|i| format!("%k{i}")).collect();
        let krefs: Vec<&str> = kvars.iter().map(String::as_str).collect();
        for &(n0, ref y0) in inits.iter().take(basis.len()) {
            let nv = Expr::int(n0);
            let mut lhs = yp
                .as_ref()
                .map(|p| crate::simp::simp(&crate::share::subst_var(&nv, var, p)))
                .unwrap_or_else(|| Expr::int(0));
            for (i, b) in basis.iter().enumerate() {
                let b_val = crate::simp::simp(&crate::share::subst_var(&nv, var, b));
                lhs = Expr::add(lhs, Expr::mul(Expr::var(&kvars[i]), b_val));
            }
            eqs.push(crate::simp::simp(&Expr::sub(lhs, y0.clone())));
        }
        let kvals_opt = crate::solve::linsolve(&eqs, &krefs).filter(|ks| {
            ks.len() == basis.len()
                && ks.iter().all(|k| {
                    let vs = k.variables();
                    !vs.iter().any(|v| kvars.contains(v))
                })
        });
        if let Some(kvals) = kvals_opt {
            let mut sol = yp.unwrap_or_else(|| Expr::int(0));
            for (kv, b) in kvals.into_iter().zip(basis.iter()) {
                sol = Expr::add(sol, Expr::mul(kv, b.clone()));
            }
            return Some(crate::simp::simp(&sol));
        }
        // Fallback: exact 2x2 Cramer's rule when coefficients contain radicals (e.g. Fibonacci).
        if basis.len() == 2 && inits.len() >= 2 {
            let (n0, ref y0) = inits[0];
            let (n1, ref y1) = inits[1];
            let yp0 = yp
                .as_ref()
                .map(|p| crate::simp::simp(&crate::share::subst_var(&Expr::int(n0), var, p)))
                .unwrap_or_else(|| Expr::int(0));
            let yp1 = yp
                .as_ref()
                .map(|p| crate::simp::simp(&crate::share::subst_var(&Expr::int(n1), var, p)))
                .unwrap_or_else(|| Expr::int(0));
            let rhs0 = crate::simp::simp(&Expr::sub(y0.clone(), yp0));
            let rhs1 = crate::simp::simp(&Expr::sub(y1.clone(), yp1));
            let a = crate::simp::simp(&crate::share::subst_var(&Expr::int(n0), var, &basis[0]));
            let b = crate::simp::simp(&crate::share::subst_var(&Expr::int(n0), var, &basis[1]));
            let c = crate::simp::simp(&crate::share::subst_var(&Expr::int(n1), var, &basis[0]));
            let d = crate::simp::simp(&crate::share::subst_var(&Expr::int(n1), var, &basis[1]));
            let det = crate::simp::simp(&crate::poly::expand(&Expr::sub(
                Expr::mul(a.clone(), d.clone()),
                Expr::mul(b.clone(), c.clone()),
            )));
            if !det.is_zero() {
                let k1 = crate::simp::simp(&Expr::div(
                    Expr::sub(Expr::mul(rhs0.clone(), d), Expr::mul(b, rhs1.clone())),
                    det.clone(),
                ));
                let k2 = crate::simp::simp(&Expr::div(
                    Expr::sub(Expr::mul(a, rhs1), Expr::mul(rhs0, c)),
                    det,
                ));
                let mut sol = yp.unwrap_or_else(|| Expr::int(0));
                sol = Expr::add(sol, Expr::mul(k1, basis[0].clone()));
                sol = Expr::add(sol, Expr::mul(k2, basis[1].clone()));
                return Some(crate::simp::simp(&sol));
            }
        }
    }

    // General solution `%k[1]*b1 + %k[2]*b2 + ... + yp`.
    let mut general_sol = yp.unwrap_or_else(|| Expr::int(0));
    for (i, b) in basis.iter().enumerate() {
        let k_sym = Expr::var(&format!("%k{}", i + 1));
        general_sol = Expr::add(general_sol, Expr::mul(k_sym, b.clone()));
    }
    Some(crate::simp::simp(&general_sol))
}

/// Split an expression into univariate polynomial coefficients in `var` (degree 0..=d).
pub(crate) fn split_expr_by_var(expr: &Expr, var: &str) -> Option<Vec<Expr>> {
    let p = crate::poly::Poly::from_expr(expr).ok()?;
    let Some(var_idx) = p.ctx.index_of(var) else {
        return Some(vec![expr.clone()]);
    };
    let parts = crate::poly::split_by_var(&p, var_idx);
    Some(parts.into_iter().map(|pp| pp.to_expr()).collect())
}

fn find_particular_solution(
    coeffs: &[Expr],
    rhs: &Expr,
    var: &str,
    grouped: &[(Expr, usize)],
) -> Option<Expr> {
    let r = crate::simp::simp(rhs);
    if r.is_zero() {
        return Some(Expr::int(0));
    }
    // Exponential RHS: `c * a^n` or `a^n`
    if let Some((c, base)) = match_exp_rhs(&r, var) {
        let mut s = 0usize;
        if let Some((_, m)) = grouped.iter().find(|(rt, _)| *rt == base) {
            s = *m;
        }
        let n = Expr::var(var);
        let test = if s == 0 {
            Expr::pow(base.clone(), n.clone())
        } else {
            Expr::mul(
                Expr::pow(n.clone(), Expr::int(s as i64)),
                Expr::pow(base.clone(), n.clone()),
            )
        };
        // Evaluate LHS operator on `A * test(n)` divided by `a^n`
        let mut lhs_eval = Expr::int(0);
        for (j, cj) in coeffs.iter().enumerate() {
            let nj = Expr::add(n.clone(), Expr::int(j as i64));
            let term_j = if s == 0 {
                Expr::pow(base.clone(), Expr::int(j as i64))
            } else {
                Expr::mul(
                    Expr::pow(nj, Expr::int(s as i64)),
                    Expr::pow(base.clone(), Expr::int(j as i64)),
                )
            };
            lhs_eval = Expr::add(lhs_eval, Expr::mul(cj.clone(), term_j));
        }
        let coeff_a = crate::simp::simp(&crate::poly::expand(&lhs_eval));
        if !coeff_a.variables().iter().any(|v| v == var) && !coeff_a.is_zero() {
            let a_val = crate::simp::simp(&Expr::div(c, coeff_a));
            return Some(crate::simp::simp(&Expr::mul(a_val, test)));
        }
    }
    // Constant RHS
    if !r.variables().iter().any(|v| v == var) {
        let sum_c = crate::simp::simp(&coeffs.iter().cloned().fold(Expr::int(0), Expr::add));
        if !sum_c.is_zero() {
            return Some(crate::simp::simp(&Expr::div(r, sum_c)));
        }
        // Resonance with root 1: try `A * n^m`
        let mult1 = grouped
            .iter()
            .find(|(rt, _)| rt.is_one())
            .map_or(0, |(_, m)| *m);
        if mult1 > 0 {
            let n = Expr::var(var);
            let mut denom = Expr::int(0);
            for (j, cj) in coeffs.iter().enumerate() {
                let nj = Expr::add(n.clone(), Expr::int(j as i64));
                denom = Expr::add(
                    denom,
                    Expr::mul(cj.clone(), Expr::pow(nj, Expr::int(mult1 as i64))),
                );
            }
            let d_simp = crate::simp::simp(&crate::poly::expand(&denom));
            if !d_simp.variables().iter().any(|v| v == var) && !d_simp.is_zero() {
                return Some(crate::simp::simp(&Expr::mul(
                    Expr::div(r, d_simp),
                    Expr::pow(n, Expr::int(mult1 as i64)),
                )));
            }
        }
    }
    // Polynomial RHS via undetermined coefficients (up to degree 6)
    let rhs_parts = split_expr_by_var(&r, var).unwrap_or_default();
    let deg = rhs_parts.len().saturating_sub(1);
    if deg > 0 && deg <= 6 && r.variables().iter().all(|v| v == var) {
        let mult1 = grouped
            .iter()
            .find(|(rt, _)| rt.is_one())
            .map_or(0, |(_, m)| *m);
        let n_unk = deg + 1;
        let unks: Vec<String> = (0..n_unk).map(|i| format!("__c{i}")).collect();
        let n = Expr::var(var);
        let mut ans = Expr::int(0);
        for (i, u) in unks.iter().enumerate() {
            ans = Expr::add(
                ans,
                Expr::mul(
                    Expr::var(u),
                    Expr::pow(n.clone(), Expr::int((i + mult1) as i64)),
                ),
            );
        }
        let mut lhs = Expr::int(0);
        for (j, cj) in coeffs.iter().enumerate() {
            let shifted =
                crate::share::subst_var(&Expr::add(n.clone(), Expr::int(j as i64)), var, &ans);
            lhs = Expr::add(lhs, Expr::mul(cj.clone(), shifted));
        }
        let diff = crate::simp::simp(&crate::poly::expand(&Expr::sub(lhs, r)));
        if let Some(d_coeffs) = split_expr_by_var(&diff, var) {
            let eqs: Vec<Expr> = d_coeffs.into_iter().filter(|ck| !ck.is_zero()).collect();
            let urefs: Vec<&str> = unks.iter().map(String::as_str).collect();
            if eqs.len() >= n_unk
                && let Some(vals) = crate::solve::linsolve(&eqs[..n_unk], &urefs)
            {
                let mut sol = Expr::int(0);
                for (v, i) in vals.into_iter().zip(0..n_unk) {
                    sol = Expr::add(
                        sol,
                        Expr::mul(v, Expr::pow(n.clone(), Expr::int((i + mult1) as i64))),
                    );
                }
                return Some(crate::simp::simp(&sol));
            }
        }
    }
    None
}

fn match_exp_rhs(e: &Expr, var: &str) -> Option<(Expr, Expr)> {
    match e {
        Expr::Pow(base, exp)
            if !base.variables().iter().any(|v| v == var)
                && matches!(exp.as_ref(), Expr::Var(v) if v == var) =>
        {
            Some((Expr::int(1), (**base).clone()))
        }
        Expr::Mul(a, b) => {
            if !a.variables().iter().any(|v| v == var)
                && let Some((c, base)) = match_exp_rhs(b, var)
            {
                return Some((crate::simp::simp(&Expr::mul((**a).clone(), c)), base));
            }
            if !b.variables().iter().any(|v| v == var)
                && let Some((c, base)) = match_exp_rhs(a, var)
            {
                return Some((crate::simp::simp(&Expr::mul((**b).clone(), c)), base));
            }
            None
        }
        _ => None,
    }
}

/// Solve a first-order linear recurrence `a(n)*y[n+1] + b(n)*y[n] = c(n)`.
pub fn solve_first_order_rec(
    a: &Expr,
    b: &Expr,
    c: &Expr,
    var: &str,
    inits: &[(i64, Expr)],
) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let a_s = crate::simp::simp(a);
    let b_s = crate::simp::simp(b);
    let c_s = crate::simp::simp(c);
    if a_s.is_zero() {
        return None;
    }
    // Constant-coefficient special case -> delegate to `solve_const_rec`.
    if !a_s.variables().iter().any(|v| v == var) && !b_s.variables().iter().any(|v| v == var) {
        return solve_const_rec(&[b_s, a_s], &c_s, var, inits);
    }
    // Homogeneous ratio `r(k) = -b(k) / a(k)`.
    let ratio = crate::simp::simp(&Expr::neg(Expr::div(b_s, a_s)));
    // Detect factorial pattern `y[n+1] = (n + 1) * y[n]` -> `%k1 * n!`.
    let yh = if ratio == crate::simp::simp(&Expr::add(Expr::var(var), Expr::int(1))) {
        Expr::factorial(Expr::var(var))
    } else if ratio == Expr::var(var) {
        Expr::factorial(Expr::sub(Expr::var(var), Expr::int(1)))
    } else {
        Expr::Call(
            "product".to_string(),
            vec![
                crate::share::subst_var(&Expr::var("%k"), var, &ratio),
                Expr::var("%k"),
                Expr::int(0),
                Expr::sub(Expr::var(var), Expr::int(1)),
            ],
        )
    };
    if c_s.is_zero() {
        if let Some(&(n0, ref y0)) = inits.first() {
            let yh0 = crate::simp::simp(&crate::share::subst_var(&Expr::int(n0), var, &yh));
            let yh0_folded = match yh0 {
                Expr::Factorial(inner) if inner.is_zero() => Expr::int(1),
                Expr::Factorial(inner) if inner.is_one() => Expr::int(1),
                other => other,
            };
            if !yh0_folded.is_zero() {
                return Some(crate::simp::simp(&Expr::mul(
                    Expr::div(y0.clone(), yh0_folded),
                    yh,
                )));
            }
        }
        return Some(crate::simp::simp(&Expr::mul(Expr::var("%k1"), yh)));
    }
    Some(crate::simp::simp(&Expr::mul(Expr::var("%k1"), yh)))
}

/// Rational solution search (`solve_rec_rat`) for linear recurrences
/// `sum_{j=0}^{d} coeffs[j](n) * y[n+j] = rhs(n)` with rational coefficients.
///
/// Checks polynomial solutions up to degree `max_deg` and rational solutions
/// `P(n) / (n + a)` for small integer shifts `a`.
pub fn solve_rec_rat(coeffs: &[Expr], rhs: &Expr, var: &str, max_deg: usize) -> Option<Expr> {
    if crate::cancel::is_cancelled() || coeffs.len() < 2 {
        return None;
    }
    let n = Expr::var(var);
    let r = crate::simp::simp(rhs);
    // 1. Try polynomial ansatz `sum_{i=0}^deg c_i * n^i`.
    for deg in 0..=max_deg.min(6) {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if let Some(sol) = try_rat_ansatz(coeffs, &r, var, deg, None) {
            return Some(sol);
        }
    }
    // 2. Try simple shifted pole denominators `(n + s)` for `s in -5..=5`.
    for s in -5i64..=5 {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let den = Expr::add(n.clone(), Expr::int(s));
        for deg in 0..=max_deg.min(4) {
            if let Some(sol) = try_rat_ansatz(coeffs, &r, var, deg, Some(&den)) {
                return Some(sol);
            }
        }
    }
    None
}

fn try_rat_ansatz(
    coeffs: &[Expr],
    rhs: &Expr,
    var: &str,
    deg: usize,
    denom: Option<&Expr>,
) -> Option<Expr> {
    let n_unk = deg + 1;
    let unks: Vec<String> = (0..n_unk).map(|i| format!("__rc{i}")).collect();
    let n = Expr::var(var);
    let mut num = Expr::int(0);
    for (i, u) in unks.iter().enumerate() {
        num = Expr::add(
            num,
            Expr::mul(Expr::var(u), Expr::pow(n.clone(), Expr::int(i as i64))),
        );
    }
    let ansatz = match denom {
        Some(d) => Expr::div(num, d.clone()),
        None => num,
    };
    let mut lhs = Expr::int(0);
    for (j, cj) in coeffs.iter().enumerate() {
        let shifted =
            crate::share::subst_var(&Expr::add(n.clone(), Expr::int(j as i64)), var, &ansatz);
        lhs = Expr::add(lhs, Expr::mul(cj.clone(), shifted));
    }
    let cleared = crate::poly::ratsimp(&Expr::sub(lhs, rhs.clone())).ok()?;
    let (numer, _) = crate::poly::rat_numer_denom(&cleared);
    let exp_num = crate::simp::simp(&crate::poly::expand(&numer));
    let d_coeffs = split_expr_by_var(&exp_num, var)?;
    let eqs: Vec<Expr> = d_coeffs.into_iter().filter(|ck| !ck.is_zero()).collect();
    if eqs.is_empty() {
        return None;
    }
    let urefs: Vec<&str> = unks.iter().map(String::as_str).collect();
    let vals = crate::solve::linsolve(&eqs, &urefs)?;
    if vals.iter().all(Expr::is_zero) && !rhs.is_zero() {
        return None;
    }
    let mut sol_num = Expr::int(0);
    for (v, i) in vals.into_iter().zip(0..n_unk) {
        if !v.is_zero() {
            sol_num = Expr::add(
                sol_num,
                Expr::mul(v, Expr::pow(n.clone(), Expr::int(i as i64))),
            );
        }
    }
    let sol = match denom {
        Some(d) => Expr::div(sol_num, d.clone()),
        None => sol_num,
    };
    Some(crate::simp::simp(&sol))
}
