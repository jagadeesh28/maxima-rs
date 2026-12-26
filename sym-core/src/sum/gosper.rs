//! Gosper's algorithm (1978) for indefinite hypergeometric summation (`nusum`).
//!
//! Reference: `References/maxima-5.50.0/share/algebra/nusum.mac` &
//! R. W. Gosper, Jr., "Decision procedure for indefinite hypergeometric summation",
//! Proc. Natl. Acad. Sci. USA 75(1), 40–42 (1978).

use crate::expr::Expr;
use crate::rational::{BigRational, Rat};
use num_traits::{One, ToPrimitive, Zero};

/// Dense univariate polynomial over `BigRational`, lowest degree first (`c[0] + c[1]*k + ...`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct UPoly {
    coeffs: Vec<BigRational>,
}

impl UPoly {
    fn zero() -> Self {
        Self { coeffs: Vec::new() }
    }
    fn one() -> Self {
        Self {
            coeffs: vec![BigRational::one()],
        }
    }
    fn var() -> Self {
        Self {
            coeffs: vec![BigRational::zero(), BigRational::one()],
        }
    }
    fn constant(c: BigRational) -> Self {
        if c.is_zero() {
            Self::zero()
        } else {
            Self { coeffs: vec![c] }
        }
    }
    fn normalize(mut self) -> Self {
        while self.coeffs.last().is_some_and(Zero::is_zero) {
            self.coeffs.pop();
        }
        self
    }
    fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }
    fn deg(&self) -> isize {
        self.coeffs.len() as isize - 1
    }
    fn lead(&self) -> BigRational {
        self.coeffs
            .last()
            .cloned()
            .unwrap_or_else(BigRational::zero)
    }
    fn coeff(&self, i: usize) -> BigRational {
        self.coeffs
            .get(i)
            .cloned()
            .unwrap_or_else(BigRational::zero)
    }
    fn add(&self, rhs: &Self) -> Self {
        let n = self.coeffs.len().max(rhs.coeffs.len());
        let mut c = Vec::with_capacity(n);
        for i in 0..n {
            c.push(self.coeff(i) + rhs.coeff(i));
        }
        Self { coeffs: c }.normalize()
    }
    fn sub(&self, rhs: &Self) -> Self {
        let n = self.coeffs.len().max(rhs.coeffs.len());
        let mut c = Vec::with_capacity(n);
        for i in 0..n {
            c.push(self.coeff(i) - rhs.coeff(i));
        }
        Self { coeffs: c }.normalize()
    }
    fn mul(&self, rhs: &Self) -> Self {
        if self.is_zero() || rhs.is_zero() {
            return Self::zero();
        }
        let mut c = vec![BigRational::zero(); self.coeffs.len() + rhs.coeffs.len() - 1];
        for (i, a) in self.coeffs.iter().enumerate() {
            for (j, b) in rhs.coeffs.iter().enumerate() {
                c[i + j] += a * b;
            }
        }
        Self { coeffs: c }.normalize()
    }
    fn div_rem(&self, d: &Self) -> (Self, Self) {
        if d.is_zero() || self.deg() < d.deg() {
            return (Self::zero(), self.clone());
        }
        let d_deg = d.deg() as usize;
        let d_lc = d.lead();
        let mut r = self.coeffs.clone();
        let mut q = vec![BigRational::zero(); (self.deg() - d.deg()) as usize + 1];
        while r.len() > d_deg {
            let cur_deg = r.len() - 1;
            let coef = r[cur_deg].clone() / &d_lc;
            let shift = cur_deg - d_deg;
            q[shift] += &coef;
            for i in 0..=d_deg {
                r[shift + i] -= &coef * &d.coeffs[i];
            }
            while r.last().is_some_and(Zero::is_zero) {
                r.pop();
            }
        }
        (
            Self { coeffs: q }.normalize(),
            Self { coeffs: r }.normalize(),
        )
    }
    fn gcd(&self, rhs: &Self) -> Self {
        let mut a = self.clone().normalize();
        let mut b = rhs.clone().normalize();
        let mut steps = 0;
        while !b.is_zero() && steps < 200 {
            if crate::cancel::is_cancelled() {
                return Self::one();
            }
            let (_, r) = a.div_rem(&b);
            a = b;
            b = r;
            steps += 1;
        }
        if a.is_zero() {
            Self::one()
        } else {
            let lc = a.lead();
            let c = a.coeffs.into_iter().map(|x| x / &lc).collect();
            Self { coeffs: c }
        }
    }
    fn shift(&self, delta: i64) -> Self {
        if delta == 0 || self.is_zero() {
            return self.clone();
        }
        let k_plus_d = Self {
            coeffs: vec![Rat::from_int(delta), BigRational::one()],
        };
        let mut acc = Self::zero();
        let mut pow = Self::one();
        for c in &self.coeffs {
            if !c.is_zero() {
                acc = acc.add(&Self::constant(c.clone()).mul(&pow));
            }
            pow = pow.mul(&k_plus_d);
        }
        acc
    }
    fn from_expr(e: &Expr, var: &str) -> Option<Self> {
        match e {
            Expr::Const(r) => Some(Self::constant(r.clone())),
            Expr::Var(v) if v == var => Some(Self::var()),
            Expr::Neg(a) => Some(Self::zero().sub(&Self::from_expr(a, var)?)),
            Expr::Add(a, b) => Some(Self::from_expr(a, var)?.add(&Self::from_expr(b, var)?)),
            Expr::Sub(a, b) => Some(Self::from_expr(a, var)?.sub(&Self::from_expr(b, var)?)),
            Expr::Mul(a, b) => Some(Self::from_expr(a, var)?.mul(&Self::from_expr(b, var)?)),
            Expr::Pow(b, p) => {
                let bp = Self::from_expr(b, var)?;
                let Expr::Const(r) = p.as_ref() else {
                    return None;
                };
                if !One::is_one(r.denom()) {
                    return None;
                }
                let n = r.numer().to_i64()?;
                if !(0..=20).contains(&n) {
                    return None;
                }
                let mut acc = Self::one();
                for _ in 0..n {
                    acc = acc.mul(&bp);
                }
                Some(acc)
            }
            _ => None,
        }
    }
    fn to_expr(&self, var: &str) -> Expr {
        let mut acc = Expr::int(0);
        for (i, c) in self.coeffs.iter().enumerate() {
            if c.is_zero() {
                continue;
            }
            let term = match i {
                0 => Expr::constant(c.clone()),
                1 => Expr::mul(Expr::constant(c.clone()), Expr::var(var)),
                _ => Expr::mul(
                    Expr::constant(c.clone()),
                    Expr::pow(Expr::var(var), Expr::int(i as i64)),
                ),
            };
            acc = Expr::add(acc, term);
        }
        crate::simp::simp(&acc)
    }
}

/// Extract the rational ratio `r(k) = t(k+1) / t(k)` as `(num, den)` univariate polynomials in `var`.
fn term_ratio(term: &Expr, var: &str) -> Option<(UPoly, UPoly)> {
    let shift = super::simpsum::intosum(&subst_simple(
        term,
        var,
        &Expr::add(Expr::var(var), Expr::int(1)),
    ));
    let ratio = simplify_hyper_ratio(&shift, term, var)?;
    rat_to_upoly_pair(&ratio, var)
}

fn subst_simple(e: &Expr, var: &str, val: &Expr) -> Expr {
    if let Expr::Var(n) = e
        && n == var
    {
        return val.clone();
    }
    match e {
        Expr::Neg(a) => Expr::neg(subst_simple(a, var, val)),
        Expr::Add(a, b) => Expr::add(subst_simple(a, var, val), subst_simple(b, var, val)),
        Expr::Sub(a, b) => Expr::sub(subst_simple(a, var, val), subst_simple(b, var, val)),
        Expr::Mul(a, b) => Expr::mul(subst_simple(a, var, val), subst_simple(b, var, val)),
        Expr::Div(a, b) => Expr::div(subst_simple(a, var, val), subst_simple(b, var, val)),
        Expr::Pow(a, b) => Expr::pow(subst_simple(a, var, val), subst_simple(b, var, val)),
        Expr::Factorial(a) => Expr::factorial(subst_simple(a, var, val)),
        _ => e.clone(),
    }
}

/// Simplify `(t(k+1)) / (t(k))` for hypergeometric factorials and powers (e.g. `(k+1)!/k! -> k+1`, `2^(k+1)/2^k -> 2`).
fn simplify_hyper_ratio(t_next: &Expr, t_cur: &Expr, var: &str) -> Option<Expr> {
    fn factor_parts(e: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Mul(a, b) => {
                factor_parts(a, out);
                factor_parts(b, out);
            }
            Expr::Div(a, b) => {
                factor_parts(a, out);
                out.push(Expr::pow((**b).clone(), Expr::int(-1)));
            }
            other => out.push(other.clone()),
        }
    }
    let mut num = Vec::new();
    let mut den = Vec::new();
    factor_parts(t_next, &mut num);
    factor_parts(t_cur, &mut den);
    let mut expr = crate::simp::simp(&Expr::div(t_next.clone(), t_cur.clone()));

    // Check factorial ratio pattern: `((k+a)!) / ((k+b)!)`
    let mut num_f = Vec::new();
    let mut den_f = Vec::new();
    for f in &num {
        if let Expr::Factorial(arg) = f {
            num_f.push((**arg).clone());
        } else if let Expr::Pow(b, p) = f
            && matches!(p.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1))
            && let Expr::Factorial(arg) = b.as_ref()
        {
            den_f.push((**arg).clone());
        }
    }
    for f in &den {
        if let Expr::Factorial(arg) = f {
            den_f.push((**arg).clone());
        } else if let Expr::Pow(b, p) = f
            && matches!(p.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1))
            && let Expr::Factorial(arg) = b.as_ref()
        {
            num_f.push((**arg).clone());
        }
    }
    if !num_f.is_empty() || !den_f.is_empty() {
        let mut rebuilt = Expr::int(1);
        for f in &num {
            if !matches!(f, Expr::Factorial(_))
                && !matches!(f, Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Factorial(_)) && matches!(p.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1)))
            {
                rebuilt = Expr::mul(rebuilt, f.clone());
            }
        }
        for f in &den {
            if !matches!(f, Expr::Factorial(_))
                && !matches!(f, Expr::Pow(b, p) if matches!(b.as_ref(), Expr::Factorial(_)) && matches!(p.as_ref(), Expr::Const(r) if *r == Rat::from_int(-1)))
            {
                rebuilt = Expr::div(rebuilt, f.clone());
            }
        }
        let mut used_den = vec![false; den_f.len()];
        for na in &num_f {
            let mut matched = false;
            for (j, da) in den_f.iter().enumerate() {
                if used_den[j] {
                    continue;
                }
                let diff = crate::simp::simp(&Expr::sub(na.clone(), da.clone()));
                if let Expr::Const(r) = &diff
                    && One::is_one(r.denom())
                    && let Some(d) = r.numer().to_i64()
                    && (-4..=4).contains(&d)
                {
                    used_den[j] = true;
                    matched = true;
                    if d > 0 {
                        for i in 1..=d {
                            rebuilt = Expr::mul(rebuilt, Expr::add(da.clone(), Expr::int(i)));
                        }
                    } else if d < 0 {
                        for i in 1..=(-d) {
                            rebuilt = Expr::div(rebuilt, Expr::add(na.clone(), Expr::int(i)));
                        }
                    }
                    break;
                }
            }
            if !matched {
                return None;
            }
        }
        if used_den.iter().any(|&u| !u) {
            return None;
        }
        expr = crate::simp::simp(&rebuilt);
    }
    if !expr.variables().iter().all(|v| v == var) {
        return None;
    }
    Some(expr)
}

fn rat_to_upoly_pair(e: &Expr, var: &str) -> Option<(UPoly, UPoly)> {
    match e {
        Expr::Div(a, b) => {
            let n = UPoly::from_expr(a, var)?;
            let d = UPoly::from_expr(b, var)?;
            if d.is_zero() { None } else { Some((n, d)) }
        }
        Expr::Pow(b, p) => {
            if let Expr::Const(r) = p.as_ref()
                && One::is_one(r.denom())
                && let Some(k) = r.numer().to_i64()
                && (-12..0).contains(&k)
            {
                let d_base = UPoly::from_expr(b, var)?;
                let mut d = UPoly::one();
                for _ in 0..(-k) {
                    d = d.mul(&d_base);
                }
                return Some((UPoly::one(), d));
            }
            Some((UPoly::from_expr(e, var)?, UPoly::one()))
        }
        Expr::Mul(a, b) => {
            let (n1, d1) = rat_to_upoly_pair(a, var)?;
            let (n2, d2) = rat_to_upoly_pair(b, var)?;
            Some((n1.mul(&n2), d1.mul(&d2)))
        }
        Expr::Add(a, b) => {
            let (n1, d1) = rat_to_upoly_pair(a, var)?;
            let (n2, d2) = rat_to_upoly_pair(b, var)?;
            Some((n1.mul(&d2).add(&n2.mul(&d1)), d1.mul(&d2)))
        }
        Expr::Sub(a, b) => {
            let (n1, d1) = rat_to_upoly_pair(a, var)?;
            let (n2, d2) = rat_to_upoly_pair(b, var)?;
            Some((n1.mul(&d2).sub(&n2.mul(&d1)), d1.mul(&d2)))
        }
        Expr::Neg(a) => {
            let (n, d) = rat_to_upoly_pair(a, var)?;
            Some((UPoly::zero().sub(&n), d))
        }
        _ => Some((UPoly::from_expr(e, var)?, UPoly::one())),
    }
}

/// Solve an exact rational linear system `A * x = b` via Gaussian elimination.
fn solve_linear_rat(
    mut a: Vec<Vec<BigRational>>,
    mut b: Vec<BigRational>,
) -> Option<Vec<BigRational>> {
    let m = a.len();
    if m == 0 {
        return Some(Vec::new());
    }
    let n = a[0].len();
    let mut piv_cols = Vec::new();
    let mut row = 0;
    for col in 0..n {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let mut found = None;
        for (r, ar) in a.iter().enumerate().skip(row) {
            if !ar[col].is_zero() {
                found = Some(r);
                break;
            }
        }
        let Some(p) = found else {
            continue;
        };
        a.swap(row, p);
        b.swap(row, p);
        let piv = a[row][col].clone();
        for slot in a[row].iter_mut().take(n).skip(col) {
            *slot = &*slot / &piv;
        }
        b[row] = &b[row] / &piv;
        let piv_row = a[row].clone();
        for (r, ar) in a.iter_mut().enumerate() {
            if r != row && !ar[col].is_zero() {
                let factor = ar[col].clone();
                for (slot, pv) in ar.iter_mut().zip(piv_row.iter()).take(n).skip(col) {
                    *slot -= &factor * pv;
                }
                let bsub = &factor * &b[row];
                b[r] -= bsub;
            }
        }
        piv_cols.push((row, col));
        row += 1;
        if row == m {
            break;
        }
    }
    // Check consistency on zero rows
    for (r, br) in b.iter().enumerate().skip(row) {
        if !br.is_zero() {
            let _ = r;
            return None;
        }
    }
    let mut x = vec![BigRational::zero(); n];
    for (r, c) in piv_cols {
        x[c] = b[r].clone();
    }
    Some(x)
}

/// Gosper's indefinite summation: returns `g(k)` such that `g(k+1) - g(k) = term(k)`.
pub fn gosper(term: &Expr, var: &str) -> Option<Expr> {
    if crate::cancel::is_cancelled() {
        return None;
    }
    let (r_num, r_den) = term_ratio(term, var)?;
    if r_num.is_zero() || r_den.is_zero() {
        return None;
    }
    // Normalize common factors
    let g0 = r_num.gcd(&r_den);
    let (mut a, _) = r_num.div_rem(&g0);
    let (mut b, _) = r_den.div_rem(&g0);
    let lc = a.lead() / b.lead();
    let a_lc = a.lead();
    let b_lc = b.lead();
    a = UPoly {
        coeffs: a.coeffs.into_iter().map(|x| x / &a_lc).collect(),
    };
    b = UPoly {
        coeffs: b.coeffs.into_iter().map(|x| x / &b_lc).collect(),
    };
    // Multiply leading ratio `lc` back into `a`
    a = a.mul(&UPoly::constant(lc));

    // Step 1: Gosper normal form (a(k)/b(k)) * (c(k+1)/c(k)) with gcd(a(k), b(k+h)) = 1 for all h >= 0
    let mut c = UPoly::one();
    for h in 0..=8_i64 {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let b_shift = b.shift(h);
        let g = a.gcd(&b_shift);
        if g.deg() > 0 {
            let (new_a, _) = a.div_rem(&g);
            let (new_b_shift, _) = b_shift.div_rem(&g);
            a = new_a;
            b = new_b_shift.shift(-h);
            for j in 1..=h {
                c = c.mul(&g.shift(-j));
            }
        }
    }

    // Step 2: solve `a(k)*f(k+1) - b(k-1)*f(k) = c(k)` for polynomial `f(k)`
    let b_prev = b.shift(-1);
    let max_deg = (c.deg() + 4).max(4) as usize;
    // Try candidate degrees 0..=max_deg (capped at 10 for safety)
    let deg_cap = max_deg.min(10);
    for d in 0..=deg_cap {
        let n_vars = d + 1;
        let eq_deg = (a.deg().max(b_prev.deg()) + d as isize).max(c.deg()).max(0) as usize;
        let n_eqs = eq_deg + 1;
        let mut mat = vec![vec![BigRational::zero(); n_vars]; n_eqs];
        let mut rhs = vec![BigRational::zero(); n_eqs];
        for (i, slot) in rhs.iter_mut().enumerate() {
            *slot = c.coeff(i);
        }
        for j in 0..n_vars {
            let mut basis = vec![BigRational::zero(); j + 1];
            basis[j] = BigRational::one();
            let fj = UPoly { coeffs: basis };
            let lhs = a.mul(&fj.shift(1)).sub(&b_prev.mul(&fj));
            for (i, row) in mat.iter_mut().enumerate() {
                row[j] = lhs.coeff(i);
            }
        }
        if let Some(sol) = solve_linear_rat(mat, rhs) {
            let f = UPoly { coeffs: sol }.normalize();
            let check = a.mul(&f.shift(1)).sub(&b_prev.mul(&f));
            if check == c {
                // g(k) = (b(k-1) * f(k) / c(k)) * term(k)
                let num = b_prev.mul(&f).to_expr(var);
                let den = c.to_expr(var);
                let g = crate::simp::simp(&Expr::mul(Expr::div(num, den), term.clone()));
                return Some(g);
            }
        }
    }
    None
}

/// Definite hypergeometric sum `nusum(term, var, lo, hi) = g(hi + 1) - g(lo)`.
pub fn nusum(term: &Expr, var: &str, lo: &Expr, hi: &Expr) -> Option<Expr> {
    let g = gosper(term, var)?;
    let hi1 = Expr::add(hi.clone(), Expr::int(1));
    let g_hi1 = subst_simple(&g, var, &hi1);
    let g_lo = subst_simple(&g, var, lo);
    Some(crate::simp::simp(&Expr::sub(g_hi1, g_lo)))
}
