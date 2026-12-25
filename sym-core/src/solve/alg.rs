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
    if disc.is_zero() {
        let r = ratsimp(&Expr::div(neg_b, two_a.clone()))
            .unwrap_or_else(|_| Expr::div(Expr::neg(b.clone()), two_a));
        return vec![r];
    }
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
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter().map(|e| subst_var_alg(e, var, val)).collect(),
        ),
    }
}

const MAX_ALGSYS_DEPTH: usize = 12;
const MAX_ALGSYS_NODES: usize = 256;
const MAX_ALGSYS_AST_NODES: usize = 800;

fn clear_denom_num(expr: &Expr) -> Expr {
    if expr.node_count() > MAX_ALGSYS_AST_NODES {
        return expr.clone();
    }
    if let Ok(simplified) = ratsimp(expr) {
        return match simplified {
            Expr::Div(num, _) => expand(&num),
            other => expand(&other),
        };
    }
    expr.clone()
}

fn strip_outer_power(expr: &Expr) -> Expr {
    let mut cur = expr.clone();
    while let Expr::Pow(base, exp) = &cur {
        if let Expr::Const(r) = exp.as_ref()
            && Rat::is_integer(r)
            && *r > BigRational::zero()
        {
            cur = base.as_ref().clone();
        } else {
            break;
        }
    }
    cur
}

fn trim_poly_coeffs(coeffs: &mut Vec<Expr>) {
    while coeffs.len() > 1 {
        let last_zero = coeffs
            .last()
            .is_some_and(|c| c.is_zero() || ratsimp(c).is_ok_and(|z| z.is_zero()));
        if last_zero {
            coeffs.pop();
        } else {
            break;
        }
    }
}

fn add_poly_coeffs(a: &[Expr], b: &[Expr], sub: bool) -> Vec<Expr> {
    let len = a.len().max(b.len());
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let lhs = a.get(i).cloned().unwrap_or_else(|| Expr::int(0));
        let rhs = b.get(i).cloned().unwrap_or_else(|| Expr::int(0));
        let term = if sub {
            if rhs.is_zero() {
                lhs
            } else if lhs.is_zero() {
                Expr::neg(rhs)
            } else {
                Expr::sub(lhs, rhs)
            }
        } else if lhs.is_zero() {
            rhs
        } else if rhs.is_zero() {
            lhs
        } else {
            Expr::add(lhs, rhs)
        };
        let simp = ratsimp(&term).unwrap_or(term);
        out.push(simp);
    }
    trim_poly_coeffs(&mut out);
    out
}

fn mul_poly_coeffs(a: &[Expr], b: &[Expr]) -> Option<Vec<Expr>> {
    let deg_a = a.len().saturating_sub(1);
    let deg_b = b.len().saturating_sub(1);
    if deg_a + deg_b > 6 {
        return None;
    }
    let mut out = vec![Expr::int(0); deg_a + deg_b + 1];
    for (i, ca) in a.iter().enumerate() {
        if ca.is_zero() {
            continue;
        }
        for (j, cb) in b.iter().enumerate() {
            if cb.is_zero() {
                continue;
            }
            let prod = Expr::mul(ca.clone(), cb.clone());
            out[i + j] = if out[i + j].is_zero() {
                prod
            } else {
                Expr::add(out[i + j].clone(), prod)
            };
        }
    }
    for c in &mut out {
        if !c.is_zero() {
            *c = ratsimp(c).unwrap_or_else(|_| c.clone());
        }
    }
    trim_poly_coeffs(&mut out);
    Some(out)
}

/// Extract polynomial coefficients `[c_0, c_1, ..., c_d]` of `expr` in `var`.
/// Treats any subexpression free of `var` (including `sqrt(...)`, `%i`, `cos(...)`,
/// and parameters) as a degree-0 scalar coefficient.
fn poly_coeffs_in(expr: &Expr, var: &str) -> Option<Vec<Expr>> {
    if expr.node_count() > MAX_ALGSYS_AST_NODES {
        return None;
    }
    if !expr.variables().iter().any(|v| v == var) {
        return Some(vec![expr.clone()]);
    }
    match expr {
        Expr::Var(n) if n == var => Some(vec![Expr::int(0), Expr::int(1)]),
        Expr::Neg(a) => {
            let mut c = poly_coeffs_in(a, var)?;
            for item in &mut c {
                if !item.is_zero() {
                    let neg = Expr::neg(item.clone());
                    *item = ratsimp(&neg).unwrap_or(neg);
                }
            }
            trim_poly_coeffs(&mut c);
            Some(c)
        }
        Expr::Add(a, b) => {
            let ca = poly_coeffs_in(a, var)?;
            let cb = poly_coeffs_in(b, var)?;
            Some(add_poly_coeffs(&ca, &cb, false))
        }
        Expr::Sub(a, b) => {
            let ca = poly_coeffs_in(a, var)?;
            let cb = poly_coeffs_in(b, var)?;
            Some(add_poly_coeffs(&ca, &cb, true))
        }
        Expr::Mul(a, b) => {
            let ca = poly_coeffs_in(a, var)?;
            let cb = poly_coeffs_in(b, var)?;
            mul_poly_coeffs(&ca, &cb)
        }
        Expr::Div(a, b) => {
            if b.variables().iter().any(|v| v == var) {
                return None;
            }
            let mut ca = poly_coeffs_in(a, var)?;
            for item in &mut ca {
                if !item.is_zero() {
                    let q = Expr::div(item.clone(), b.as_ref().clone());
                    *item = ratsimp(&q).unwrap_or(q);
                }
            }
            trim_poly_coeffs(&mut ca);
            Some(ca)
        }
        Expr::Pow(base, exp) => {
            let Expr::Const(r) = exp.as_ref() else {
                return None;
            };
            if !Rat::is_integer(r) || *r < BigRational::zero() {
                return None;
            }
            let k = u32::try_from(&r.to_integer()).ok()?;
            if k > 6 {
                return None;
            }
            if k == 0 {
                return Some(vec![Expr::int(1)]);
            }
            let cb = poly_coeffs_in(base, var)?;
            let mut acc = cb.clone();
            for _ in 1..k {
                acc = mul_poly_coeffs(&acc, &cb)?;
            }
            Some(acc)
        }
        _ => None,
    }
}

#[allow(clippy::needless_range_loop)]
fn sylvester_resultant(p_coeffs: &[Expr], q_coeffs: &[Expr]) -> Option<Expr> {
    let m = p_coeffs.len().checked_sub(1)?;
    let n = q_coeffs.len().checked_sub(1)?;
    if m == 0 || n == 0 || m + n > 4 {
        return None;
    }
    let size = m + n;
    let mut matrix = vec![vec![Expr::int(0); size]; size];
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
        let k = matrix.len();
        if k == 1 {
            return matrix[0][0].clone();
        }
        if k == 2 {
            return Expr::sub(
                Expr::mul(matrix[0][0].clone(), matrix[1][1].clone()),
                Expr::mul(matrix[0][1].clone(), matrix[1][0].clone()),
            );
        }
        let mut acc = Expr::int(0);
        for col in 0..k {
            if matrix[0][col].is_zero() {
                continue;
            }
            let mut minor = Vec::with_capacity(k - 1);
            for row in 1..k {
                minor.push(
                    matrix[row]
                        .iter()
                        .enumerate()
                        .filter(|(c, _)| *c != col)
                        .map(|(_, e)| e.clone())
                        .collect(),
                );
            }
            let sub_det = det(&minor);
            if sub_det.is_zero() {
                continue;
            }
            let term = Expr::mul(matrix[0][col].clone(), sub_det);
            acc = if acc.is_zero() {
                if col % 2 == 0 { term } else { Expr::neg(term) }
            } else if col % 2 == 0 {
                Expr::add(acc, term)
            } else {
                Expr::sub(acc, term)
            };
        }
        acc
    }
    let raw = det(&matrix);
    if raw.node_count() > MAX_ALGSYS_AST_NODES {
        return None;
    }
    Some(ratsimp(&raw).unwrap_or_else(|_| expand(&raw)))
}

fn eval_complex_alg(
    expr: &Expr,
    env: &std::collections::HashMap<String, f64>,
) -> Option<(f64, f64)> {
    let c_mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let c_div = |a: (f64, f64), b: (f64, f64)| -> Option<(f64, f64)> {
        let d = b.0 * b.0 + b.1 * b.1;
        if d == 0.0 || !d.is_finite() {
            return None;
        }
        Some(((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d))
    };
    let c_sqrt = |z: (f64, f64)| -> (f64, f64) {
        let r = z.0.hypot(z.1);
        let re = ((r + z.0).max(0.0) * 0.5).sqrt();
        let im_abs = ((r - z.0).max(0.0) * 0.5).sqrt();
        let im = if z.1 < 0.0 { -im_abs } else { im_abs };
        (re, im)
    };
    let res = match expr {
        Expr::Const(r) => (Rat::to_f64(r), 0.0),
        Expr::Var(name) => (*env.get(name)?, 0.0),
        Expr::Pi => (std::f64::consts::PI, 0.0),
        Expr::E => (std::f64::consts::E, 0.0),
        #[cfg(feature = "complex")]
        Expr::I => (0.0, 1.0),
        Expr::Neg(a) => {
            let v = eval_complex_alg(a, env)?;
            (-v.0, -v.1)
        }
        Expr::Add(a, b) => {
            let l = eval_complex_alg(a, env)?;
            let r = eval_complex_alg(b, env)?;
            (l.0 + r.0, l.1 + r.1)
        }
        Expr::Sub(a, b) => {
            let l = eval_complex_alg(a, env)?;
            let r = eval_complex_alg(b, env)?;
            (l.0 - r.0, l.1 - r.1)
        }
        Expr::Mul(a, b) => c_mul(eval_complex_alg(a, env)?, eval_complex_alg(b, env)?),
        Expr::Div(a, b) => c_div(eval_complex_alg(a, env)?, eval_complex_alg(b, env)?)?,
        Expr::Sqrt(a) => c_sqrt(eval_complex_alg(a, env)?),
        Expr::Sin(a) => {
            let z = eval_complex_alg(a, env)?;
            (z.0.sin() * z.1.cosh(), z.0.cos() * z.1.sinh())
        }
        Expr::Cos(a) => {
            let z = eval_complex_alg(a, env)?;
            (z.0.cos() * z.1.cosh(), -z.0.sin() * z.1.sinh())
        }
        Expr::Exp(a) => {
            let z = eval_complex_alg(a, env)?;
            let er = z.0.exp();
            (er * z.1.cos(), er * z.1.sin())
        }
        Expr::Pow(base, exp) => {
            let b = eval_complex_alg(base, env)?;
            let ex = eval_complex_alg(exp, env)?;
            if ex.1 == 0.0 && ex.0.fract() == 0.0 && ex.0.abs() <= 12.0 {
                let n = ex.0 as i32;
                let mut acc = (1.0, 0.0);
                for _ in 0..n.unsigned_abs() {
                    acc = c_mul(acc, b);
                }
                if n < 0 { c_div((1.0, 0.0), acc)? } else { acc }
            } else {
                let r = b.0.hypot(b.1);
                if r == 0.0 {
                    return if ex.0 > 0.0 { Some((0.0, 0.0)) } else { None };
                }
                let theta = b.1.atan2(b.0);
                let prod = c_mul(ex, (r.ln(), theta));
                let er = prod.0.exp();
                (er * prod.1.cos(), er * prod.1.sin())
            }
        }
        _ => return None,
    };
    (res.0.is_finite() && res.1.is_finite()).then_some(res)
}

fn expr_residual_is_zero(expr: &Expr) -> bool {
    if expr.is_zero() {
        return true;
    }
    if expr.node_count() <= MAX_ALGSYS_AST_NODES && ratsimp(expr).is_ok_and(|z| z.is_zero()) {
        return true;
    }
    let vars = expr.variables();
    let mut probed = 0usize;
    for (pi, base) in [1.37_f64, 2.11_f64].iter().enumerate() {
        let mut env = std::collections::HashMap::new();
        for (vi, v) in vars.iter().enumerate() {
            env.insert(v.clone(), base + (vi as f64) * 0.19 + (pi as f64) * 0.07);
        }
        if let Some((re, im)) = eval_complex_alg(expr, &env) {
            if re.hypot(im) > 1e-5 {
                return false;
            }
            probed += 1;
        }
    }
    probed > 0
}

fn is_linear_in_vars(eqs: &[Expr], vars: &[&str]) -> bool {
    eqs.iter().all(|eq| {
        let Ok(p) = Poly::from_expr(eq) else {
            return false;
        };
        p.terms().iter().all(|t| {
            let deg: u32 = vars
                .iter()
                .filter_map(|&v| p.ctx.index_of(v).map(|vi| t.mono.exponent(vi)))
                .sum();
            deg <= 1
        })
    })
}

fn poly_from_coeffs(coeffs: &[Expr], var: &str) -> Expr {
    let mut acc = Expr::int(0);
    for (k, c) in coeffs.iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let term = match k {
            0 => c.clone(),
            1 => Expr::mul(c.clone(), Expr::var(var)),
            _ => Expr::mul(c.clone(), Expr::pow(Expr::var(var), Expr::int(k as i64))),
        };
        acc = if acc.is_zero() {
            term
        } else {
            Expr::add(acc, term)
        };
    }
    acc
}

fn algsys_rec(
    eqs: Vec<Expr>,
    rem_vars: Vec<String>,
    depth: usize,
    nodes: &mut usize,
    rnum: &mut usize,
) -> Option<Vec<Vec<(String, Expr)>>> {
    *nodes += 1;
    if depth > MAX_ALGSYS_DEPTH || *nodes > MAX_ALGSYS_NODES || crate::cancel::is_cancelled() {
        return None;
    }

    // Step 0: Strip outer positive integer powers and split explicit unexpanded products
    // BEFORE `clear_denom_num` expands them into sums.
    let stripped: Vec<Expr> = eqs.iter().map(strip_outer_power).collect();
    for (idx, eq) in stripped.iter().enumerate() {
        if let Expr::Mul(f, g) = eq {
            let f_has = f
                .variables()
                .iter()
                .any(|v| rem_vars.iter().any(|rv| rv == v));
            let g_has = g
                .variables()
                .iter()
                .any(|v| rem_vars.iter().any(|rv| rv == v));
            if f_has && g_has {
                let mut left = stripped.clone();
                left[idx] = f.as_ref().clone();
                let mut out = algsys_rec(left, rem_vars.clone(), depth + 1, nodes, rnum)?;
                let mut right = stripped.clone();
                right[idx] = g.as_ref().clone();
                let mut right_sols = algsys_rec(right, rem_vars.clone(), depth + 1, nodes, rnum)?;
                out.append(&mut right_sols);
                return Some(out);
            }
        }
    }

    let mut normalized = Vec::new();
    for eq in stripped {
        let e = clear_denom_num(&eq);
        if e.node_count() > MAX_ALGSYS_AST_NODES {
            return None;
        }
        if !e.is_zero()
            && !normalized
                .iter()
                .any(|existing: &Expr| format!("{existing:?}") == format!("{e:?}"))
        {
            normalized.push(e);
        }
    }

    // Check constant/parameter-only equations for inconsistency.
    for eq in &normalized {
        if !eq
            .variables()
            .iter()
            .any(|v| rem_vars.iter().any(|rv| rv == v))
            && !expr_residual_is_zero(eq)
        {
            return Some(Vec::new());
        }
    }
    normalized.retain(|eq| {
        eq.variables()
            .iter()
            .any(|v| rem_vars.iter().any(|rv| rv == v))
    });

    if normalized.is_empty() {
        let mut sol = Vec::new();
        for v in rem_vars {
            *rnum += 1;
            sol.push((v, Expr::var(&format!("%r{rnum}"))));
        }
        return Some(vec![sol]);
    }

    // Step A: Common variable factor splitting (`v * Q(v, ...) = 0`), ONLY when `eq`
    // is strictly more than `c * v = 0` (prevents infinite recursion on `v = 0`).
    for (ei, eq) in normalized.iter().enumerate() {
        for v in &rem_vars {
            if let Some(coeffs) = poly_coeffs_in(eq, v)
                && coeffs.len() >= 2
                && coeffs[0].is_zero()
            {
                let has_higher_or_multivar = coeffs.len() > 2
                    || coeffs[1]
                        .variables()
                        .iter()
                        .any(|x| rem_vars.iter().any(|rv| rv == x));
                if !has_higher_or_multivar {
                    continue;
                }
                // Branch 1: v = 0 (substitute v -> 0 immediately and remove v from rem_vars)
                let sub_zero: Vec<Expr> = normalized
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != ei)
                    .map(|(_, e)| subst_var_alg(e, v, &Expr::int(0)))
                    .collect();
                let rem_without_v: Vec<String> = rem_vars
                    .iter()
                    .filter(|rv| rv.as_str() != v.as_str())
                    .cloned()
                    .collect();
                let mut out = algsys_rec(sub_zero, rem_without_v, depth + 1, nodes, rnum)?;
                for sol in &mut out {
                    sol.insert(0, (v.clone(), Expr::int(0)));
                }
                // Branch 2: Q = eq / v = 0
                let quot = poly_from_coeffs(&coeffs[1..], v);
                let mut quot_branch = normalized.clone();
                quot_branch[ei] = quot;
                let mut q_sols = algsys_rec(quot_branch, rem_vars.clone(), depth + 1, nodes, rnum)?;
                out.append(&mut q_sols);
                return Some(out);
            }
        }
    }

    // Step B: Univariate equation in a single remaining variable (prefer lowest degree).
    let mut best_uni: Option<(usize, String, Vec<Expr>)> = None;
    for (ei, eq) in normalized.iter().enumerate() {
        let eq_vars = eq.variables();
        let active: Vec<&String> = rem_vars
            .iter()
            .filter(|rv| eq_vars.iter().any(|x| x == *rv))
            .collect();
        if active.len() != 1 {
            continue;
        }
        let v = active[0];
        if let Some(coeffs) = poly_coeffs_in(eq, v) {
            let deg = coeffs.len().saturating_sub(1);
            if (1..=4).contains(&deg) {
                let replace = best_uni
                    .as_ref()
                    .is_none_or(|(_, _, bc)| coeffs.len() < bc.len());
                if replace {
                    best_uni = Some((ei, v.clone(), coeffs));
                }
            }
        }
    }
    if let Some((ei, v, coeffs)) = best_uni {
        let eq = &normalized[ei];
        let roots = if let Some((r, status)) = solve_polynomial_classified(eq, &v) {
            match status {
                SolveStatus::Partial => return None,
                SolveStatus::Empty => return Some(Vec::new()),
                SolveStatus::Finite | SolveStatus::All => r,
            }
        } else {
            // Fallback for equations with radical/complex coefficients (`sqrt`, `%i`)
            match coeffs.len() {
                2 => {
                    let root = Expr::neg(Expr::div(coeffs[0].clone(), coeffs[1].clone()));
                    vec![ratsimp(&root).unwrap_or(root)]
                }
                3 => quadratic_expr_roots(&coeffs[2], &coeffs[1], &coeffs[0]),
                _ => return None,
            }
        };
        let remaining: Vec<String> = rem_vars
            .iter()
            .filter(|rv| rv.as_str() != v.as_str())
            .cloned()
            .collect();
        let mut out = Vec::new();
        for root in roots {
            let substituted: Vec<Expr> = normalized
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != ei)
                .map(|(_, e)| subst_var_alg(e, &v, &root))
                .collect();
            let mut tails = algsys_rec(substituted, remaining.clone(), depth + 1, nodes, rnum)?;
            for tail in &mut tails {
                tail.insert(0, (v.clone(), root.clone()));
            }
            out.append(&mut tails);
        }
        return Some(out);
    }

    // Step C: Linear-in-variable elimination.
    // Pass 1: prefer `a` independent of all `rem_vars` (no zero-denominator split needed).
    let mut best_const_lin: Option<(usize, String, Expr, Expr, usize)> = None;
    let mut best_var_lin: Option<(usize, String, Expr, Expr, usize)> = None;
    for (ei, eq) in normalized.iter().enumerate() {
        for v in &rem_vars {
            if let Some(coeffs) = poly_coeffs_in(eq, v)
                && coeffs.len() == 2
                && !coeffs[1].is_zero()
            {
                let b = coeffs[0].clone();
                let a = coeffs[1].clone();
                let score = eq.node_count();
                let a_has_rem = a
                    .variables()
                    .iter()
                    .any(|x| rem_vars.iter().any(|rv| rv == x));
                if !a_has_rem {
                    if best_const_lin.as_ref().is_none_or(|x| score < x.4) {
                        best_const_lin = Some((ei, v.clone(), b, a, score));
                    }
                } else if best_var_lin.as_ref().is_none_or(|x| score < x.4) {
                    best_var_lin = Some((ei, v.clone(), b, a, score));
                }
            }
        }
    }
    if let Some((ei, v, b, a, _)) = best_const_lin {
        let val = ratsimp(&Expr::neg(Expr::div(b.clone(), a.clone())))
            .unwrap_or_else(|_| Expr::neg(Expr::div(b, a)));
        let remaining: Vec<String> = rem_vars
            .iter()
            .filter(|rv| rv.as_str() != v.as_str())
            .cloned()
            .collect();
        let substituted: Vec<Expr> = normalized
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != ei)
            .map(|(_, e)| subst_var_alg(e, &v, &val))
            .collect();
        let mut tails = algsys_rec(substituted, remaining, depth + 1, nodes, rnum)?;
        for tail in &mut tails {
            let mut final_val = val.clone();
            for (k, kv) in tail.iter() {
                final_val = subst_var_alg(&final_val, k, kv);
            }
            final_val = ratsimp(&final_val).unwrap_or(final_val);
            tail.insert(0, (v.clone(), final_val));
        }
        return Some(tails);
    }
    if let Some((ei, v, b, a, _)) = best_var_lin {
        let val = ratsimp(&Expr::neg(Expr::div(b.clone(), a.clone())))
            .unwrap_or_else(|_| Expr::neg(Expr::div(b.clone(), a.clone())));
        let remaining: Vec<String> = rem_vars
            .iter()
            .filter(|rv| rv.as_str() != v.as_str())
            .cloned()
            .collect();
        let substituted: Vec<Expr> = normalized
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != ei)
            .map(|(_, e)| subst_var_alg(e, &v, &val))
            .collect();
        let mut out = algsys_rec(substituted, remaining, depth + 1, nodes, rnum)?;
        for tail in &mut out {
            let mut final_val = val.clone();
            for (k, kv) in tail.iter() {
                final_val = subst_var_alg(&final_val, k, kv);
            }
            final_val = ratsimp(&final_val).unwrap_or(final_val);
            tail.insert(0, (v.clone(), final_val));
        }
        // Degenerate branch: a = 0 and b = 0
        let mut deg_eqs: Vec<Expr> = normalized
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != ei)
            .map(|(_, e)| e.clone())
            .collect();
        deg_eqs.push(a);
        deg_eqs.push(b);
        let mut deg_sols = algsys_rec(deg_eqs, rem_vars, depth + 1, nodes, rnum)?;
        out.append(&mut deg_sols);
        return Some(out);
    }

    // Step D1: Fast quadratic-difference cancellation (reduces circle/sphere pairs to linear).
    for v in &rem_vars {
        for i in 0..normalized.len() {
            let Some(pc) = poly_coeffs_in(&normalized[i], v) else {
                continue;
            };
            if pc.len() != 3 {
                continue;
            }
            for j in (i + 1)..normalized.len() {
                let Some(qc) = poly_coeffs_in(&normalized[j], v) else {
                    continue;
                };
                if qc.len() != 3 {
                    continue;
                }
                let diff = Expr::sub(
                    Expr::mul(qc[2].clone(), normalized[i].clone()),
                    Expr::mul(pc[2].clone(), normalized[j].clone()),
                );
                let diff = clear_denom_num(&diff);
                if !diff.is_zero()
                    && diff.node_count() <= MAX_ALGSYS_AST_NODES
                    && !normalized
                        .iter()
                        .any(|e| format!("{e:?}") == format!("{diff:?}"))
                {
                    let mut next = normalized.clone();
                    next.push(diff);
                    return algsys_rec(next, rem_vars, depth + 1, nodes, rnum);
                }
            }
        }
    }

    // Step D2: Single best bounded Sylvester resultant pair (m + n <= 4).
    let mut best_res: Option<(usize, Expr)> = None;
    for v in &rem_vars {
        for i in 0..normalized.len() {
            let Some(pc) = poly_coeffs_in(&normalized[i], v) else {
                continue;
            };
            if pc.len() < 2 || pc.len() > 3 {
                continue;
            }
            for j in (i + 1)..normalized.len() {
                let Some(qc) = poly_coeffs_in(&normalized[j], v) else {
                    continue;
                };
                if qc.len() < 2 || qc.len() > 3 {
                    continue;
                }
                if let Some(res) = sylvester_resultant(&pc, &qc)
                    && !res.is_zero()
                    && res.node_count() <= MAX_ALGSYS_AST_NODES
                    && !normalized
                        .iter()
                        .any(|e| format!("{e:?}") == format!("{res:?}"))
                {
                    let score = res.node_count();
                    if best_res.as_ref().is_none_or(|(bs, _)| score < *bs) {
                        best_res = Some((score, res));
                    }
                }
            }
        }
    }
    if let Some((_, res)) = best_res {
        let mut next = normalized;
        next.push(res);
        return algsys_rec(next, rem_vars, depth + 1, nodes, rnum);
    }

    None
}

pub fn algsys(eqs: &[Expr], vars: &[&str]) -> Option<Vec<Vec<(String, Expr)>>> {
    let vars_vec: Vec<String> = vars.iter().map(|v| (*v).to_string()).collect();
    if eqs.len() >= vars.len()
        && is_linear_in_vars(eqs, vars)
        && let Some(values) = linsolve(eqs, vars)
    {
        let sol: Vec<(String, Expr)> = vars_vec.iter().cloned().zip(values).collect();
        let residual_ok = eqs.iter().all(|eq| {
            let mut residual = eq.clone();
            for (v, val) in &sol {
                residual = subst_var_alg(&residual, v, val);
            }
            expr_residual_is_zero(&residual)
        });
        if residual_ok {
            return Some(vec![sol]);
        }
    }
    let mut nodes = 0usize;
    let mut rnum = 0usize;
    let mut solutions = algsys_rec(eqs.to_vec(), vars_vec.clone(), 0, &mut nodes, &mut rnum)?;
    for sol in &mut solutions {
        sol.sort_by_key(|(v, _)| vars_vec.iter().position(|x| x == v).unwrap_or(usize::MAX));
    }
    solutions.retain(|sol| {
        eqs.iter().all(|eq| {
            let mut residual = eq.clone();
            for (v, val) in sol {
                residual = subst_var_alg(&residual, v, val);
            }
            expr_residual_is_zero(&residual)
        })
    });
    solutions.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    solutions.dedup_by(|a, b| format!("{a:?}") == format!("{b:?}"));
    Some(solutions)
}
