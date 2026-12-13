//! Polynomial root finding via rational-root factoring, linear/quadratic/cubic/biquadratic,
//! parametric equations, and `linsolve` (Phase 29 / Phase 50).

use crate::expr::Expr;
use crate::poly::factor::distinct_rational_roots;
use crate::poly::gcd::poly_div_exact;
use crate::poly::rat::ratsimp;
use crate::poly::{Monomial, Poly, VarContext, expand};
use crate::rational::Rat;
use num_rational::BigRational;
use num_traits::{One, Zero};

/// Classification of an algebraic solve result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveStatus {
    /// Finite list of exact roots (complete).
    Finite,
    /// Identity `0 = 0`: every value is a solution.
    All,
    /// Contradiction `c = 0` (`c != 0`): no solutions exist.
    Empty,
    /// Partial factorization: some roots could not be expressed in closed form.
    Partial,
}

/// Solve a univariate or parametric polynomial equation `expr = 0` for `var`.
pub(crate) fn solve_polynomial(expr: &Expr, var: &str) -> Option<(Vec<Expr>, bool)> {
    let (roots, status) = solve_polynomial_classified(expr, var)?;
    Some((
        roots,
        matches!(
            status,
            SolveStatus::Finite | SolveStatus::All | SolveStatus::Empty
        ),
    ))
}

/// Solve `expr = 0` with explicit [`SolveStatus`] (`All` for `0 = 0`, `Empty` for `1 = 0`).
pub(crate) fn solve_polynomial_classified(
    expr: &Expr,
    var: &str,
) -> Option<(Vec<Expr>, SolveStatus)> {
    let p = Poly::from_expr(expr).ok()?;
    if p.is_zero() {
        return Some((Vec::new(), SolveStatus::All));
    }
    if p.vars().iter().all(|v| v != var) {
        // Non-zero constant w.r.t. `var`
        return Some((Vec::new(), SolveStatus::Empty));
    }
    // Parametric polynomial in `var` (contains other parameters)
    if p.vars().iter().any(|v| v != var) {
        return solve_parametric(&p, var);
    }

    let mut cur = p.clone();
    let mut roots: Vec<Expr> = Vec::new();

    if let Some(rationals) = distinct_rational_roots(&p) {
        for r in rationals {
            if cur.degree() == 0 {
                break;
            }
            let lin = linear_poly(&r, &cur.ctx);
            while let Some(q) = poly_div_exact(&cur, &lin) {
                cur = q;
                roots.push(Expr::constant(r.clone()));
            }
        }
    }

    match cur.degree() {
        0 => {}
        1 => {
            let a = coeff(&cur, 1);
            let b = coeff(&cur, 0);
            if !a.is_zero() {
                roots.push(Expr::constant(-&b / &a));
                cur = Poly::constant(BigRational::one(), cur.ctx.clone());
            }
        }
        2 => {
            let q_roots = quadratic_roots(&cur);
            if !q_roots.is_empty() {
                roots.extend(q_roots);
                cur = Poly::constant(BigRational::one(), cur.ctx.clone());
            }
        }
        3 => {
            let c_roots = cubic_cardano_roots(&cur);
            if !c_roots.is_empty() {
                roots.extend(c_roots);
                cur = Poly::constant(BigRational::one(), cur.ctx.clone());
            }
        }
        4 if coeff(&cur, 3).is_zero() && coeff(&cur, 1).is_zero() => {
            // Biquadratic: a*x^4 + b*x^2 + c = 0
            let a = coeff(&cur, 4);
            let b = coeff(&cur, 2);
            let c = coeff(&cur, 0);
            let u_roots =
                quadratic_expr_roots(&Expr::constant(a), &Expr::constant(b), &Expr::constant(c));
            for u in u_roots {
                let sq = Expr::sqrt(u);
                roots.push(sq.clone());
                roots.push(Expr::neg(sq));
            }
            cur = Poly::constant(BigRational::one(), cur.ctx.clone());
        }
        _ => {}
    }

    let status = if cur.degree() == 0 {
        if roots.is_empty() {
            SolveStatus::Empty
        } else {
            SolveStatus::Finite
        }
    } else {
        SolveStatus::Partial
    };
    Some((roots, status))
}

fn solve_parametric(p: &Poly, var: &str) -> Option<(Vec<Expr>, SolveStatus)> {
    let var_idx = p.ctx.index_of(var)?;
    let max_deg = p
        .terms()
        .iter()
        .map(|t| t.mono.exponent(var_idx))
        .max()
        .unwrap_or(0);
    let coeff_expr = |deg: u32| -> Expr {
        let terms: Vec<_> = p
            .terms()
            .iter()
            .filter(|t| t.mono.exponent(var_idx) == deg)
            .map(|t| {
                let mut exps = t.mono.exps().to_vec();
                exps[var_idx] = 0;
                crate::poly::Term {
                    coeff: t.coeff.clone(),
                    mono: Monomial::from_exps(exps),
                }
            })
            .collect();
        expand(&Poly::from_terms(terms, p.ctx.clone()).to_expr())
    };
    match max_deg {
        0 => Some((Vec::new(), SolveStatus::Empty)),
        1 => {
            let a = coeff_expr(1);
            let b = coeff_expr(0);
            if a.is_zero() {
                return Some((Vec::new(), SolveStatus::Empty));
            }
            let root = ratsimp(&Expr::neg(Expr::div(b, a))).unwrap_or_else(|_| Expr::int(0));
            Some((vec![root], SolveStatus::Finite))
        }
        2 => {
            let a = coeff_expr(2);
            let b = coeff_expr(1);
            let c = coeff_expr(0);
            Some((quadratic_expr_roots(&a, &b, &c), SolveStatus::Finite))
        }
        _ => None,
    }
}

fn coeff(p: &Poly, exp: u32) -> BigRational {
    for t in p.terms() {
        if t.mono.exponent(0) == exp {
            return t.coeff.clone();
        }
    }
    BigRational::zero()
}

fn linear_poly(r: &BigRational, ctx: &VarContext) -> Poly {
    let mut exps = vec![0u32; ctx.len()];
    exps[0] = 1;
    let x = Poly::monomial(BigRational::one(), Monomial::from_exps(exps), ctx.clone());
    x.add(&Poly::constant(-r.clone(), ctx.clone()))
}

fn quadratic_expr_roots(a: &Expr, b: &Expr, c: &Expr) -> Vec<Expr> {
    let disc = expand(&Expr::sub(
        Expr::pow(b.clone(), Expr::int(2)),
        Expr::mul(Expr::int(4), Expr::mul(a.clone(), c.clone())),
    ));
    let two_a = expand(&Expr::mul(Expr::int(2), a.clone()));
    let neg_b = Expr::neg(b.clone());
    if let Expr::Const(dr) = &disc
        && *dr < BigRational::zero()
    {
        #[cfg(feature = "complex")]
        {
            let imag = Expr::mul(Expr::i(), Expr::sqrt(Expr::constant(-dr.clone())));
            return vec![
                Expr::div(Expr::add(neg_b.clone(), imag.clone()), two_a.clone()),
                Expr::div(Expr::sub(neg_b, imag), two_a),
            ];
        }
        #[cfg(not(feature = "complex"))]
        {
            return Vec::new();
        }
    }
    let sqrt = Expr::sqrt(disc);
    vec![
        Expr::div(Expr::add(neg_b.clone(), sqrt.clone()), two_a.clone()),
        Expr::div(Expr::sub(neg_b, sqrt), two_a),
    ]
}

fn quadratic_roots(p: &Poly) -> Vec<Expr> {
    let a = Expr::constant(coeff(p, 2));
    let b = Expr::constant(coeff(p, 1));
    let c = Expr::constant(coeff(p, 0));
    quadratic_expr_roots(&a, &b, &c)
}

/// Cardano's formula for depressed/general cubic `a*x^3 + b*x^2 + c*x + d = 0`.
fn cubic_cardano_roots(p: &Poly) -> Vec<Expr> {
    let a = coeff(p, 3);
    if a.is_zero() {
        return Vec::new();
    }
    let b = coeff(p, 2) / &a;
    let c = coeff(p, 1) / &a;
    let d = coeff(p, 0) / &a;
    let three = Rat::from_int(3);
    let two = Rat::from_int(2);
    let twenty_seven = Rat::from_int(27);
    let four = Rat::from_int(4);

    // Depressed cubic t^3 + pp*t + qq = 0 with x = t - b/3
    let pp = &c - (&b * &b) / &three;
    let qq = (&two * &b * &b * &b) / &twenty_seven - (&b * &c) / &three + &d;
    let shift = Expr::constant(-&b / &three);

    let disc_cardano = (&qq * &qq) / &four + (&pp * &pp * &pp) / &twenty_seven;
    let half_neg_q = Expr::constant(-&qq / &two);
    let sqrt_d = Expr::sqrt(Expr::constant(disc_cardano));
    let u = Expr::pow(
        Expr::add(half_neg_q.clone(), sqrt_d.clone()),
        Expr::frac(1, 3),
    );
    let v = Expr::pow(Expr::sub(half_neg_q, sqrt_d), Expr::frac(1, 3));
    let r1 = Expr::add(Expr::add(u.clone(), v.clone()), shift.clone());

    #[cfg(feature = "complex")]
    {
        let half = Expr::frac(-1, 2);
        let sq3_2_i = Expr::mul(Expr::i(), Expr::div(Expr::sqrt(Expr::int(3)), Expr::int(2)));
        let omega = Expr::add(half.clone(), sq3_2_i.clone());
        let omega2 = Expr::sub(half, sq3_2_i);
        let r2 = Expr::add(
            Expr::add(
                Expr::mul(omega.clone(), u.clone()),
                Expr::mul(omega2.clone(), v.clone()),
            ),
            shift.clone(),
        );
        let r3 = Expr::add(Expr::add(Expr::mul(omega2, u), Expr::mul(omega, v)), shift);
        vec![r1, r2, r3]
    }
    #[cfg(not(feature = "complex"))]
    {
        vec![r1]
    }
}

/// Solve a system of linear equations `eqs[i] = 0` in variables `vars`.
///
/// Uses fraction-free Gaussian elimination over symbolic expressions (`ratsimp`).
#[allow(clippy::needless_range_loop)]
pub fn linsolve(eqs: &[Expr], vars: &[&str]) -> Option<Vec<Expr>> {
    let m = eqs.len();
    let n = vars.len();
    if m < n || n == 0 {
        return None;
    }
    // Build augmented matrix [A | b] where eq = sum(A_ij * x_j) - b_i = 0
    let mut mat: Vec<Vec<Expr>> = Vec::with_capacity(m);
    for eq in eqs {
        let p = Poly::from_expr(eq).ok()?;
        let mut row = Vec::with_capacity(n + 1);
        for &v in vars {
            let c_terms: Vec<_> = if let Some(v_idx) = p.ctx.index_of(v) {
                p.terms()
                    .iter()
                    .filter(|t| {
                        if t.mono.exponent(v_idx) != 1 {
                            return false;
                        }
                        // Ensure linear in all vars
                        vars.iter().all(|&ov| {
                            ov == v || p.ctx.index_of(ov).is_none_or(|oi| t.mono.exponent(oi) == 0)
                        })
                    })
                    .map(|t| {
                        let mut exps = t.mono.exps().to_vec();
                        exps[v_idx] = 0;
                        crate::poly::Term {
                            coeff: t.coeff.clone(),
                            mono: Monomial::from_exps(exps),
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            row.push(expand(&Poly::from_terms(c_terms, p.ctx.clone()).to_expr()));
        }
        // Constant term (independent of all `vars`), negated for RHS
        let const_terms: Vec<_> = p
            .terms()
            .iter()
            .filter(|t| {
                vars.iter()
                    .all(|&v| p.ctx.index_of(v).is_none_or(|vi| t.mono.exponent(vi) == 0))
            })
            .cloned()
            .collect();
        let rhs = expand(&Expr::neg(
            Poly::from_terms(const_terms, p.ctx.clone()).to_expr(),
        ));
        row.push(rhs);
        mat.push(row);
    }

    // Gaussian elimination with ratsimp
    for col in 0..n {
        let pivot_row = (col..m).find(|&r| !mat[r][col].is_zero())?;
        mat.swap(col, pivot_row);
        let pivot = mat[col][col].clone();
        for r in (col + 1)..m {
            if mat[r][col].is_zero() {
                continue;
            }
            let factor = ratsimp(&Expr::div(mat[r][col].clone(), pivot.clone())).ok()?;
            for c in col..=n {
                let updated = Expr::sub(
                    mat[r][c].clone(),
                    Expr::mul(factor.clone(), mat[col][c].clone()),
                );
                mat[r][c] = ratsimp(&updated).ok()?;
            }
        }
    }
    // Check overdetermined consistency
    for row in mat.iter().take(m).skip(n) {
        if !row[n].is_zero() {
            return None;
        }
    }
    // Back-substitution
    let mut sol = vec![Expr::int(0); n];
    for i in (0..n).rev() {
        let mut acc = mat[i][n].clone();
        for j in (i + 1)..n {
            acc = Expr::sub(acc, Expr::mul(mat[i][j].clone(), sol[j].clone()));
        }
        sol[i] = ratsimp(&Expr::div(acc, mat[i][i].clone())).ok()?;
    }
    Some(sol)
}

fn subst_var_alg(expr: &Expr, var: &str, val: &Expr) -> Expr {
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
        Expr::Neg(a) => Expr::neg(subst_var_alg(a, var, val)),
        Expr::Add(a, b) => Expr::add(subst_var_alg(a, var, val), subst_var_alg(b, var, val)),
        Expr::Sub(a, b) => Expr::sub(subst_var_alg(a, var, val), subst_var_alg(b, var, val)),
        Expr::Mul(a, b) => Expr::mul(subst_var_alg(a, var, val), subst_var_alg(b, var, val)),
        Expr::Div(a, b) => Expr::div(subst_var_alg(a, var, val), subst_var_alg(b, var, val)),
        Expr::Pow(a, b) => Expr::pow(subst_var_alg(a, var, val), subst_var_alg(b, var, val)),
        Expr::Sin(a) => Expr::sin(subst_var_alg(a, var, val)),
        Expr::Cos(a) => Expr::cos(subst_var_alg(a, var, val)),
        Expr::Tan(a) => Expr::tan(subst_var_alg(a, var, val)),
        Expr::Exp(a) => Expr::exp(subst_var_alg(a, var, val)),
        Expr::Ln(a) => Expr::ln(subst_var_alg(a, var, val)),
        Expr::Sqrt(a) => Expr::sqrt(subst_var_alg(a, var, val)),
        Expr::Sinh(a) => Expr::sinh(subst_var_alg(a, var, val)),
        Expr::Cosh(a) => Expr::cosh(subst_var_alg(a, var, val)),
        Expr::Tanh(a) => Expr::tanh(subst_var_alg(a, var, val)),
        Expr::Asin(a) => Expr::asin(subst_var_alg(a, var, val)),
        Expr::Acos(a) => Expr::acos(subst_var_alg(a, var, val)),
        Expr::Atan(a) => Expr::atan(subst_var_alg(a, var, val)),
        Expr::Abs(a) => Expr::abs(subst_var_alg(a, var, val)),
        Expr::Atan2(a, b) => Expr::atan2(subst_var_alg(a, var, val), subst_var_alg(b, var, val)),
        Expr::Factorial(a) => Expr::factorial(subst_var_alg(a, var, val)),
        Expr::Tensor(name, idx) => Expr::Tensor(name.clone(), idx.clone()),
        Expr::Derivative(a, b) => {
            Expr::derivative(subst_var_alg(a, var, val), subst_var_alg(b, var, val))
        }
        Expr::Integral(a, b) => {
            Expr::integral(subst_var_alg(a, var, val), subst_var_alg(b, var, val))
        }
        Expr::Sum(a, b, c, d) => Expr::sum(
            subst_var_alg(a, var, val),
            subst_var_alg(b, var, val),
            subst_var_alg(c, var, val),
            subst_var_alg(d, var, val),
        ),
        Expr::Matrix(rows) => Expr::matrix(
            rows.iter()
                .map(|row| row.iter().map(|e| subst_var_alg(e, var, val)).collect())
                .collect(),
        ),
        #[cfg(feature = "specfn")]
        Expr::SpecialFn(kind, args) => Expr::special_fn(
            *kind,
            args.iter().map(|e| subst_var_alg(e, var, val)).collect(),
        ),
    }
}

fn clear_denom_num(expr: &Expr) -> Expr {
    let simplified = ratsimp(expr).unwrap_or_else(|_| expand(expr));
    match simplified {
        Expr::Div(num, _) => expand(&num),
        other => expand(&other),
    }
}

fn poly_coeffs_in(expr: &Expr, var: &str) -> Option<Vec<Expr>> {
    let expanded = expand(expr);
    let p = Poly::from_expr(&expanded).ok()?;
    let idx = p.ctx.index_of(var)?;
    let mut max_deg = 0u32;
    for term in p.terms() {
        max_deg = max_deg.max(term.mono.exponent(idx));
    }
    let mut coeffs = Vec::with_capacity(max_deg as usize + 1);
    for deg in 0..=max_deg {
        let terms: Vec<_> = p
            .terms()
            .iter()
            .filter(|t| t.mono.exponent(idx) == deg)
            .map(|t| {
                let mut exps = t.mono.exps().to_vec();
                exps[idx] = 0;
                crate::poly::Term {
                    coeff: t.coeff.clone(),
                    mono: Monomial::from_exps(exps),
                }
            })
            .collect();
        coeffs.push(expand(&Poly::from_terms(terms, p.ctx.clone()).to_expr()));
    }
    Some(coeffs)
}

fn sylvester_resultant(p_coeffs: &[Expr], q_coeffs: &[Expr]) -> Option<Expr> {
    let m = p_coeffs.len().checked_sub(1)?;
    let n = q_coeffs.len().checked_sub(1)?;
    if m == 0 || n == 0 || m + n > 6 {
        return None;
    }
    let mut matrix = vec![vec![Expr::int(0); m + n]; m + n];
    for row in 0..n {
        for col in 0..=m {
            matrix[row][row + col] = p_coeffs[m - col].clone();
        }
    }
    for row in 0..m {
        for col in 0..=n {
            matrix[n + row][row + col] = q_coeffs[n - col].clone();
        }
    }
    fn det(matrix: &[Vec<Expr>]) -> Expr {
        if matrix.len() == 1 {
            return matrix[0][0].clone();
        }
        let mut acc = Expr::int(0);
        for col in 0..matrix.len() {
            let mut minor = Vec::with_capacity(matrix.len() - 1);
            for row in 1..matrix.len() {
                minor.push(
                    matrix[row]
                        .iter()
                        .enumerate()
                        .filter(|(c, _)| *c != col)
                        .map(|(_, e)| e.clone())
                        .collect(),
                );
            }
            let term = Expr::mul(matrix[0][col].clone(), det(&minor));
            acc = if col % 2 == 0 {
                Expr::add(acc, term)
            } else {
                Expr::sub(acc, term)
            };
        }
        acc
    }
    Some(expand(&det(&matrix)))
}

fn algsys_rec(
    eqs: Vec<Expr>,
    rem_vars: Vec<String>,
    depth: usize,
    rnum: &mut usize,
) -> Option<Vec<Vec<(String, Expr)>>> {
    if depth > 16 || crate::cancel::is_cancelled() {
        return None;
    }
    let mut normalized = Vec::new();
    for eq in eqs {
        let e = clear_denom_num(&eq);
        if !e.is_zero()
            && !normalized
                .iter()
                .any(|existing: &Expr| format!("{existing:?}") == format!("{e:?}"))
        {
            normalized.push(e);
        }
    }
    for eq in &normalized {
        if !eq
            .variables()
            .iter()
            .any(|v| rem_vars.iter().any(|rv| rv == v))
        {
            let is_zero = ratsimp(eq).is_ok_and(|z| z.is_zero());
            if !is_zero {
                return Some(Vec::new());
            }
        }
    }
    if normalized.is_empty() {
        let mut sol = Vec::new();
        for v in rem_vars {
            *rnum += 1;
            sol.push((v, Expr::var(&format!("%r{}", rnum))));
        }
        return Some(vec![sol]);
    }

    // Explicit factor splitting.
    for eq in &normalized {
        if let Expr::Mul(f, g) = eq
            && f.variables()
                .iter()
                .any(|v| rem_vars.iter().any(|rv| rv == v))
            && g.variables()
                .iter()
                .any(|v| rem_vars.iter().any(|rv| rv == v))
        {
            let mut out = Vec::new();
            let mut left = normalized.clone();
            left.retain(|e| e != eq);
            left.push(f.as_ref().clone());
            if let Some(mut sols) = algsys_rec(left, rem_vars.clone(), depth + 1, rnum) {
                out.append(&mut sols);
            }
            let mut right = normalized.clone();
            right.retain(|e| e != eq);
            right.push(g.as_ref().clone());
            if let Some(mut sols) = algsys_rec(right, rem_vars.clone(), depth + 1, rnum) {
                out.append(&mut sols);
            }
            return Some(out);
        }
    }
    for eq in &normalized {
        for v in &rem_vars {
            if let Some(coeffs) = poly_coeffs_in(eq, v)
                && !coeffs.is_empty()
                && coeffs[0].is_zero()
            {
                let mut out = Vec::new();
                let mut zero_branch = normalized.clone();
                zero_branch.retain(|e| e != eq);
                zero_branch.push(Expr::sub(Expr::var(v), Expr::int(0)));
                if let Some(mut sols) = algsys_rec(zero_branch, rem_vars.clone(), depth + 1, rnum) {
                    out.append(&mut sols);
                }
                let quotient = ratsimp(&Expr::div(eq.clone(), Expr::var(v)))
                    .unwrap_or_else(|_| Expr::div(eq.clone(), Expr::var(v)));
                let mut quotient_branch = normalized.clone();
                quotient_branch.retain(|e| e != eq);
                quotient_branch.push(quotient);
                if let Some(mut sols) =
                    algsys_rec(quotient_branch, rem_vars.clone(), depth + 1, rnum)
                {
                    out.append(&mut sols);
                }
                return Some(out);
            }
        }
    }

    // Univariate polynomial roots.
    for eq in &normalized {
        for v in &rem_vars {
            let mentions = eq
                .variables()
                .iter()
                .filter(|x| rem_vars.iter().any(|rv| rv == *x))
                .count();
            if mentions != 1 || !eq.variables().contains(v) {
                continue;
            }
            if let Some(coeffs) = poly_coeffs_in(eq, v)
                && (1..=4).contains(&(coeffs.len().saturating_sub(1)))
            {
                let (roots, status) = solve_polynomial_classified(eq, v)?;
                match status {
                    SolveStatus::Partial => return None,
                    SolveStatus::Empty => return Some(Vec::new()),
                    SolveStatus::Finite | SolveStatus::All => {}
                }
                let mut out = Vec::new();
                for root in roots {
                    let substituted: Vec<Expr> = normalized
                        .iter()
                        .map(|e| subst_var_alg(e, v, &root))
                        .collect();
                    let remaining: Vec<String> =
                        rem_vars.iter().filter(|rv| *rv != v).cloned().collect();
                    if let Some(mut tails) = algsys_rec(substituted, remaining, depth + 1, rnum) {
                        for tail in &mut tails {
                            tail.insert(0, (v.clone(), root.clone()));
                        }
                        out.append(&mut tails);
                    }
                }
                return Some(out);
            }
        }
    }

    // Linear elimination.
    for (ei, eq) in normalized.iter().enumerate() {
        for v in &rem_vars {
            if let Some(coeffs) = poly_coeffs_in(eq, v)
                && coeffs.len() == 2
                && !coeffs[1].is_zero()
            {
                let b = &coeffs[0];
                let a = &coeffs[1];
                let val = ratsimp(&Expr::neg(Expr::div(b.clone(), a.clone())))
                    .unwrap_or_else(|_| Expr::neg(Expr::div(b.clone(), a.clone())));
                let remaining: Vec<String> =
                    rem_vars.iter().filter(|rv| *rv != v).cloned().collect();
                let substituted: Vec<Expr> = normalized
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != ei)
                    .map(|(_, e)| subst_var_alg(e, v, &val))
                    .collect();
                if let Some(mut tails) = algsys_rec(substituted, remaining, depth + 1, rnum) {
                    for tail in &mut tails {
                        let mut final_val = val.clone();
                        for (k, kv) in tail.iter() {
                            final_val = subst_var_alg(&final_val, k, kv);
                        }
                        final_val = ratsimp(&final_val).unwrap_or_else(|_| expand(&final_val));
                        tail.insert(0, (v.clone(), final_val));
                    }
                    return Some(tails);
                }
            }
        }
    }

    // Resultant elimination.
    for v in &rem_vars {
        for i in 0..normalized.len() {
            for j in (i + 1)..normalized.len() {
                let Some(pc) = poly_coeffs_in(&normalized[i], v) else {
                    continue;
                };
                let Some(qc) = poly_coeffs_in(&normalized[j], v) else {
                    continue;
                };
                if pc.len() <= 4
                    && qc.len() <= 4
                    && let Some(res) = sylvester_resultant(&pc, &qc)
                    && !res.is_zero()
                {
                    let mut next = normalized.clone();
                    if normalized
                        .iter()
                        .any(|e| format!("{e:?}") == format!("{res:?}"))
                    {
                        continue;
                    }
                    next.push(res);
                    if let Some(sols) = algsys_rec(next, rem_vars.clone(), depth + 1, rnum) {
                        return Some(sols);
                    }
                }
            }
        }
    }
    None
}

pub fn algsys(eqs: &[Expr], vars: &[&str]) -> Option<Vec<Vec<(String, Expr)>>> {
    let vars_vec: Vec<String> = vars.iter().map(|v| (*v).to_string()).collect();
    if eqs.len() >= vars.len() {
        if let Some(values) = linsolve(eqs, vars) {
            let sol: Vec<(String, Expr)> = vars_vec.iter().cloned().zip(values).collect();
            let residual_ok = eqs.iter().all(|eq| {
                let mut residual = eq.clone();
                for (v, val) in &sol {
                    residual = subst_var_alg(&residual, v, val);
                }
                ratsimp(&residual).is_ok_and(|z| z.is_zero())
            });
            if residual_ok {
                return Some(vec![sol]);
            }
        }
    }
    let mut rnum = 0;
    let mut solutions = algsys_rec(eqs.to_vec(), vars_vec.clone(), 0, &mut rnum)?;
    for sol in &mut solutions {
        sol.sort_by_key(|(v, _)| vars_vec.iter().position(|x| x == v).unwrap_or(usize::MAX));
    }
    solutions.retain(|sol| {
        eqs.iter().all(|eq| {
            let mut residual = eq.clone();
            for (v, val) in sol {
                residual = subst_var_alg(&residual, v, val);
            }
            ratsimp(&residual).is_ok_and(|z| z.is_zero())
        })
    });
    solutions.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    solutions.dedup_by(|a, b| format!("{a:?}") == format!("{b:?}"));
    Some(solutions)
}
