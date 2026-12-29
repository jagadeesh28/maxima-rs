//! Pure-Rust Buchberger Groebner basis & elimination engine.
//!
//! Upstream references:
//! - `References/maxima-5.50.0/src/algsys.lisp`
//! - `References/maxima-5.50.0/src/elim.lisp`
//! - `References/maxima-5.50.0/share/contrib/Grobner/grobner.lisp`
//!
//! Operates over sparse multivariate polynomials whose coefficients are simplified
//! rational or parametric `Expr`s, with cooperative cancellation and strict node/degree
//! budgets so `algsys` can always fall back cleanly to resultant elimination.

use std::cmp::Ordering;

use crate::expr::Expr;
use crate::poly::rat::ratsimp;
use crate::poly::resultant::resultant;
use crate::poly::{Poly, expand};
use crate::rational::Rat;
use num_rational::BigRational;
use num_traits::Zero;

/// Monomial ordering for Groebner basis computation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonoOrder {
    /// Pure lexicographic order (`x_0 > x_1 > ... > x_{n-1}`).
    Lex,
    /// Graded reverse lexicographic order.
    GrevLex,
}

/// Sparse multivariate polynomial in a fixed variable vector `vars`.
/// Terms are kept sorted strictly descending by `MonoOrder`, with non-zero coefficients.
#[derive(Debug, Clone)]
pub struct MPoly {
    /// `(exponents, coefficient)` pairs sorted descending by `order`.
    pub terms: Vec<(Vec<u32>, Expr)>,
    pub nvars: usize,
    pub order: MonoOrder,
}

const MAX_REDUCE_STEPS: usize = 4000;
const MAX_BASIS_SIZE: usize = 64;
const MAX_EXPR_NODES: usize = 600;

fn cmp_mono(a: &[u32], b: &[u32], order: MonoOrder) -> Ordering {
    match order {
        MonoOrder::Lex => {
            for (ea, eb) in a.iter().zip(b.iter()) {
                match ea.cmp(eb) {
                    Ordering::Equal => continue,
                    other => return other,
                }
            }
            Ordering::Equal
        }
        MonoOrder::GrevLex => {
            let da: u64 = a.iter().map(|&x| x as u64).sum();
            let db: u64 = b.iter().map(|&x| x as u64).sum();
            match da.cmp(&db) {
                Ordering::Equal => {
                    for (ea, eb) in a.iter().rev().zip(b.iter().rev()) {
                        match eb.cmp(ea) {
                            Ordering::Equal => continue,
                            other => return other,
                        }
                    }
                    Ordering::Equal
                }
                other => other,
            }
        }
    }
}

fn coeff_simp(e: &Expr) -> Expr {
    if e.is_zero() {
        return Expr::int(0);
    }
    let s = crate::simp::simp(e);
    if s.is_zero() {
        return Expr::int(0);
    }
    if s.node_count() <= 120
        && let Ok(r) = ratsimp(&s)
    {
        return r;
    }
    s
}

fn coeff_is_zero(e: &Expr) -> bool {
    if e.is_zero() {
        return true;
    }
    if let Expr::Const(r) = e {
        return r.is_zero();
    }
    if e.node_count() <= 120 {
        let s = crate::simp::simp(e);
        if s.is_zero() {
            return true;
        }
        if let Ok(r) = ratsimp(&s) {
            return r.is_zero();
        }
    }
    false
}

fn mono_divides(divisor: &[u32], dividend: &[u32]) -> bool {
    divisor.iter().zip(dividend.iter()).all(|(d, n)| *d <= *n)
}

fn mono_coprime(a: &[u32], b: &[u32]) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| *x == 0 || *y == 0)
}

fn mono_lcm(a: &[u32], b: &[u32]) -> Vec<u32> {
    a.iter().zip(b.iter()).map(|(x, y)| (*x).max(*y)).collect()
}

fn mono_sub(a: &[u32], b: &[u32]) -> Vec<u32> {
    a.iter().zip(b.iter()).map(|(x, y)| x - y).collect()
}

fn mono_add(a: &[u32], b: &[u32]) -> Vec<u32> {
    a.iter().zip(b.iter()).map(|(x, y)| x + y).collect()
}

fn total_deg(m: &[u32]) -> u32 {
    m.iter().copied().sum()
}

impl MPoly {
    pub fn zero(nvars: usize, order: MonoOrder) -> Self {
        Self {
            terms: Vec::new(),
            nvars,
            order,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn max_degree(&self) -> u32 {
        self.terms
            .iter()
            .map(|(m, _)| total_deg(m))
            .max()
            .unwrap_or(0)
    }

    pub fn node_count(&self) -> usize {
        self.terms.iter().map(|(_, c)| c.node_count() + 2).sum()
    }

    /// Leading monomial & coefficient (guaranteed non-empty if `!is_zero()`).
    pub fn leading_term(&self) -> Option<(&[u32], &Expr)> {
        self.terms.first().map(|(m, c)| (m.as_slice(), c))
    }

    /// Normalize by merging equal monomials, dropping zeros, and sorting descending.
    fn normalize(mut terms: Vec<(Vec<u32>, Expr)>, nvars: usize, order: MonoOrder) -> Self {
        terms.sort_by(|a, b| cmp_mono(&b.0, &a.0, order));
        let mut out: Vec<(Vec<u32>, Expr)> = Vec::with_capacity(terms.len());
        for (m, c) in terms {
            if let Some((lm, lc)) = out.last_mut()
                && *lm == m
            {
                *lc = Expr::add(lc.clone(), c);
                continue;
            }
            out.push((m, c));
        }
        out.retain_mut(|(_, c)| {
            let s = coeff_simp(c);
            *c = s;
            !coeff_is_zero(c)
        });
        Self {
            terms: out,
            nvars,
            order,
        }
    }

    /// Make monic by dividing all coefficients by the leading coefficient.
    pub fn make_monic(&self) -> Option<Self> {
        let (_, lc) = self.leading_term()?;
        if lc.is_one() {
            return Some(self.clone());
        }
        // Only normalize by non-zero scalar expressions of modest size.
        if lc.node_count() > 80 {
            return Some(self.clone());
        }
        let mut out = Vec::with_capacity(self.terms.len());
        for (m, c) in &self.terms {
            if crate::cancel::is_cancelled() {
                return None;
            }
            let q = coeff_simp(&Expr::div(c.clone(), lc.clone()));
            if q.node_count() > MAX_EXPR_NODES {
                return Some(self.clone());
            }
            if !coeff_is_zero(&q) {
                out.push((m.clone(), q));
            }
        }
        Some(Self {
            terms: out,
            nvars: self.nvars,
            order: self.order,
        })
    }

    /// Convert an `Expr` into an `MPoly` with respect to `vars`.
    pub fn from_expr(expr: &Expr, vars: &[String], order: MonoOrder) -> Option<Self> {
        let nvars = vars.len();
        if nvars == 0 || expr.node_count() > MAX_EXPR_NODES {
            return None;
        }
        fn collect(
            e: &Expr,
            vars: &[String],
            nvars: usize,
            order: MonoOrder,
        ) -> Option<Vec<(Vec<u32>, Expr)>> {
            if crate::cancel::is_cancelled() {
                return None;
            }
            if !e.variables().iter().any(|v| vars.iter().any(|rv| rv == v)) {
                return if coeff_is_zero(e) {
                    Some(Vec::new())
                } else {
                    Some(vec![(vec![0u32; nvars], e.clone())])
                };
            }
            match e {
                Expr::Var(name) => {
                    let idx = vars.iter().position(|v| v == name)?;
                    let mut m = vec![0u32; nvars];
                    m[idx] = 1;
                    Some(vec![(m, Expr::int(1))])
                }
                Expr::Neg(a) => {
                    let mut ts = collect(a, vars, nvars, order)?;
                    for (_, c) in &mut ts {
                        *c = Expr::neg(c.clone());
                    }
                    Some(ts)
                }
                Expr::Add(a, b) => {
                    let mut ta = collect(a, vars, nvars, order)?;
                    ta.extend(collect(b, vars, nvars, order)?);
                    Some(ta)
                }
                Expr::Sub(a, b) => {
                    let mut ta = collect(a, vars, nvars, order)?;
                    let mut tb = collect(b, vars, nvars, order)?;
                    for (_, c) in &mut tb {
                        *c = Expr::neg(c.clone());
                    }
                    ta.extend(tb);
                    Some(ta)
                }
                Expr::Mul(a, b) => {
                    let pa = MPoly::normalize(collect(a, vars, nvars, order)?, nvars, order);
                    let pb = MPoly::normalize(collect(b, vars, nvars, order)?, nvars, order);
                    if pa.terms.len() * pb.terms.len() > 256 {
                        return None;
                    }
                    let mut out = Vec::with_capacity(pa.terms.len() * pb.terms.len());
                    for (ma, ca) in &pa.terms {
                        for (mb, cb) in &pb.terms {
                            let m = mono_add(ma, mb);
                            if total_deg(&m) > 24 {
                                return None;
                            }
                            out.push((m, Expr::mul(ca.clone(), cb.clone())));
                        }
                    }
                    Some(out)
                }
                Expr::Div(a, b) => {
                    if b.variables().iter().any(|v| vars.iter().any(|rv| rv == v)) {
                        return None;
                    }
                    let mut ta = collect(a, vars, nvars, order)?;
                    for (_, c) in &mut ta {
                        *c = Expr::div(c.clone(), b.as_ref().clone());
                    }
                    Some(ta)
                }
                Expr::Pow(base, exp) => {
                    let Expr::Const(r) = exp.as_ref() else {
                        return None;
                    };
                    if !Rat::is_integer(r) || *r < BigRational::zero() {
                        return None;
                    }
                    let k = u32::try_from(&r.to_integer()).ok()?;
                    if k > 12 {
                        return None;
                    }
                    if k == 0 {
                        return Some(vec![(vec![0u32; nvars], Expr::int(1))]);
                    }
                    let pb = MPoly::normalize(collect(base, vars, nvars, order)?, nvars, order);
                    let mut acc = pb.clone();
                    for _ in 1..k {
                        if crate::cancel::is_cancelled() {
                            return None;
                        }
                        if acc.terms.len() * pb.terms.len() > 256 {
                            return None;
                        }
                        let mut prod = Vec::with_capacity(acc.terms.len() * pb.terms.len());
                        for (ma, ca) in &acc.terms {
                            for (mb, cb) in &pb.terms {
                                let m = mono_add(ma, mb);
                                if total_deg(&m) > 24 {
                                    return None;
                                }
                                prod.push((m, Expr::mul(ca.clone(), cb.clone())));
                            }
                        }
                        acc = MPoly::normalize(prod, nvars, order);
                    }
                    Some(acc.terms)
                }
                _ => None,
            }
        }
        let terms = collect(expr, vars, nvars, order)?;
        Some(Self::normalize(terms, nvars, order))
    }

    /// Convert back to an `Expr`.
    pub fn to_expr(&self, vars: &[String]) -> Expr {
        if self.terms.is_empty() {
            return Expr::int(0);
        }
        let mut acc: Option<Expr> = None;
        for (m, c) in &self.terms {
            let mut term = c.clone();
            for (i, &e) in m.iter().enumerate() {
                if e == 0 {
                    continue;
                }
                let factor = if e == 1 {
                    Expr::var(&vars[i])
                } else {
                    Expr::pow(Expr::var(&vars[i]), Expr::int(e as i64))
                };
                term = if term.is_one() {
                    factor
                } else {
                    Expr::mul(term, factor)
                };
            }
            acc = Some(match acc {
                None => term,
                Some(prev) => Expr::add(prev, term),
            });
        }
        let e = acc.unwrap_or_else(|| Expr::int(0));
        crate::simp::simp(&e)
    }

    /// Add/subtract two polynomials with the same variable vector and ordering.
    pub fn add_sub(&self, other: &Self, sub: bool) -> Self {
        let mut combined = Vec::with_capacity(self.terms.len() + other.terms.len());
        combined.extend(self.terms.iter().cloned());
        for (m, c) in &other.terms {
            combined.push((
                m.clone(),
                if sub { Expr::neg(c.clone()) } else { c.clone() },
            ));
        }
        Self::normalize(combined, self.nvars, self.order)
    }

    /// Multiply by a single term `(mono, coeff)`.
    pub fn mul_term(&self, mono: &[u32], coeff: &Expr) -> Self {
        let out = self
            .terms
            .iter()
            .map(|(m, c)| (mono_add(m, mono), Expr::mul(c.clone(), coeff.clone())))
            .collect();
        Self::normalize(out, self.nvars, self.order)
    }

    /// Variables (indices) that appear with positive exponent in `self`.
    pub fn uses_any_var_below(&self, count: usize) -> bool {
        self.terms
            .iter()
            .any(|(m, _)| m.iter().take(count).any(|&e| e > 0))
    }
}

/// Compute the S-polynomial $S(f, g)$ under `order`.
pub fn spoly(f: &MPoly, g: &MPoly, order: MonoOrder) -> Option<MPoly> {
    let (lm_f, lc_f) = f.leading_term()?;
    let (lm_g, lc_g) = g.leading_term()?;
    let lcm = mono_lcm(lm_f, lm_g);
    let mf = mono_sub(&lcm, lm_f);
    let mg = mono_sub(&lcm, lm_g);
    // Avoid introducing denominators when possible: lc_g * (x^mf * f) - lc_f * (x^mg * g)
    let lhs = f.mul_term(&mf, lc_g);
    let rhs = g.mul_term(&mg, lc_f);
    let s = lhs.add_sub(&rhs, true);
    if s.order != order {
        return Some(MPoly::normalize(s.terms, s.nvars, order));
    }
    Some(s)
}

/// Multivariate polynomial reduction (normal form) modulo `basis`.
pub fn reduce(p: &MPoly, basis: &[MPoly], order: MonoOrder) -> Option<MPoly> {
    let mut rem_terms: Vec<(Vec<u32>, Expr)> = Vec::new();
    let mut cur = p.clone();
    let mut steps = 0usize;

    while let Some((lm_c, lc_c)) = cur.leading_term().map(|(m, c)| (m.to_vec(), c.clone())) {
        if crate::cancel::is_cancelled() || steps >= MAX_REDUCE_STEPS {
            return None;
        }
        steps += 1;
        let mut divided = false;
        for b in basis {
            let Some((lm_b, lc_b)) = b.leading_term() else {
                continue;
            };
            if mono_divides(lm_b, &lm_c) {
                let mq = mono_sub(&lm_c, lm_b);
                let q = coeff_simp(&Expr::div(lc_c.clone(), lc_b.clone()));
                if q.node_count() > MAX_EXPR_NODES {
                    return None;
                }
                let sub = b.mul_term(&mq, &q);
                cur = cur.add_sub(&sub, true);
                if cur.terms.len() > 128 || cur.node_count() > MAX_EXPR_NODES * 4 {
                    return None;
                }
                divided = true;
                break;
            }
        }
        if !divided {
            let (m, c) = cur.terms.remove(0);
            rem_terms.push((m, c));
        }
    }
    Some(MPoly::normalize(rem_terms, p.nvars, order))
}

/// Compute a reduced Groebner basis under `order` using Buchberger's algorithm
/// with first (coprime LM) and second (chain) criteria.
///
/// Returns `None` cleanly if cancelled or if size/degree/node budgets are exceeded.
pub fn buchberger(
    gens: &[MPoly],
    order: MonoOrder,
    max_pairs: usize,
    max_deg: u32,
) -> Option<Vec<MPoly>> {
    let mut basis: Vec<MPoly> = Vec::new();
    for g in gens {
        if crate::cancel::is_cancelled() {
            return None;
        }
        if !g.is_zero()
            && let Some(m) = g.make_monic()
        {
            if m.max_degree() > max_deg || m.node_count() > MAX_EXPR_NODES * 4 {
                return None;
            }
            basis.push(m);
        }
    }
    if basis.is_empty() {
        return Some(basis);
    }

    // Build initial critical pairs (i, j) with i < j.
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for i in 0..basis.len() {
        for j in (i + 1)..basis.len() {
            pairs.push((i, j));
        }
    }

    let mut processed = 0usize;
    while let Some((i, j)) = pairs.pop() {
        if crate::cancel::is_cancelled() || processed >= max_pairs || basis.len() > MAX_BASIS_SIZE {
            return None;
        }
        processed += 1;
        let (Some((lm_i, _)), Some((lm_j, _))) = (basis[i].leading_term(), basis[j].leading_term())
        else {
            continue;
        };
        // Buchberger's first criterion: coprime leading monomials always reduce to 0.
        if mono_coprime(lm_i, lm_j) {
            continue;
        }
        // Buchberger's second criterion (chain criterion).
        let lcm_ij = mono_lcm(lm_i, lm_j);
        let redundant = (0..basis.len()).any(|k| {
            if k == i || k == j {
                return false;
            }
            if let Some((lm_k, _)) = basis[k].leading_term()
                && mono_divides(lm_k, &lcm_ij)
            {
                let pair_ik_done = !pairs.contains(&(i.min(k), i.max(k)));
                let pair_jk_done = !pairs.contains(&(j.min(k), j.max(k)));
                pair_ik_done && pair_jk_done
            } else {
                false
            }
        });
        if redundant {
            continue;
        }

        let s = spoly(&basis[i], &basis[j], order)?;
        if s.is_zero() {
            continue;
        }
        let r = reduce(&s, &basis, order)?;
        if r.is_zero() {
            continue;
        }
        if r.max_degree() > max_deg || r.node_count() > MAX_EXPR_NODES * 4 {
            return None;
        }
        let monic = r.make_monic()?;
        // Short-circuit if basis contains a non-zero constant (inconsistent ideal = <1>).
        if let Some((lm, _)) = monic.leading_term()
            && lm.iter().all(|&e| e == 0)
        {
            return Some(vec![monic]);
        }
        let new_idx = basis.len();
        basis.push(monic);
        for k in 0..new_idx {
            pairs.push((k, new_idx));
        }
    }

    // Minimalize & inter-reduce.
    let mut minimal: Vec<MPoly> = Vec::new();
    for (idx, g) in basis.iter().enumerate() {
        let Some((lm_g, _)) = g.leading_term() else {
            continue;
        };
        let dominated = basis.iter().enumerate().any(|(j, h)| {
            if j == idx {
                return false;
            }
            if let Some((lm_h, _)) = h.leading_term() {
                mono_divides(lm_h, lm_g) && (lm_h != lm_g || j < idx)
            } else {
                false
            }
        });
        if !dominated {
            minimal.push(g.clone());
        }
    }

    let mut reduced: Vec<MPoly> = Vec::with_capacity(minimal.len());
    for i in 0..minimal.len() {
        if crate::cancel::is_cancelled() {
            return None;
        }
        let others: Vec<MPoly> = minimal
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, p)| p.clone())
            .collect();
        if let Some(r) = reduce(&minimal[i], &others, order) {
            if !r.is_zero()
                && let Some(m) = r.make_monic()
            {
                reduced.push(m);
            }
        } else {
            reduced.push(minimal[i].clone());
        }
    }
    Some(reduced)
}

/// Convenience entry point computing a pure lexicographic Groebner basis.
pub fn buchberger_lex(
    gens: &[MPoly],
    _vars: &[String],
    max_pairs: usize,
    max_deg: u32,
) -> Option<Vec<MPoly>> {
    buchberger(gens, MonoOrder::Lex, max_pairs, max_deg)
}

/// Eliminate variables `elim_vars` from polynomial equations `eqs` (matching Maxima `eliminate`).
///
/// Orders `elim_vars` highest in a pure lexicographic Groebner basis; if Buchberger exceeds
/// its budget, falls back to iterative subresultant PRS resultant elimination.
pub fn eliminate(eqs: &[Expr], elim_vars: &[String]) -> Vec<Expr> {
    if eqs.is_empty() || elim_vars.is_empty() {
        return eqs.to_vec();
    }

    // Collect remaining variables occurring in eqs.
    let mut all_vars: Vec<String> = elim_vars.to_vec();
    for eq in eqs {
        for v in eq.variables() {
            if !all_vars.iter().any(|x| x == &v) {
                all_vars.push(v);
            }
        }
    }

    // Attempt lex Groebner basis with elim_vars ordered first (highest).
    let polys: Option<Vec<MPoly>> = eqs
        .iter()
        .map(|e| {
            let cleared = match ratsimp(e) {
                Ok(Expr::Div(num, _)) => expand(&num),
                Ok(other) => expand(&other),
                Err(_) => e.clone(),
            };
            MPoly::from_expr(&cleared, &all_vars, MonoOrder::Lex)
        })
        .collect();

    if let Some(gens) = polys
        && let Some(gb) = buchberger_lex(&gens, &all_vars, 200, 12)
    {
        let elim_count = elim_vars.len();
        let kept: Vec<Expr> = gb
            .iter()
            .filter(|p| !p.uses_any_var_below(elim_count))
            .map(|p| p.to_expr(&all_vars))
            .collect();
        if !kept.is_empty() {
            return kept;
        }
    }

    // Fallback: iterative subresultant PRS resultant elimination.
    let mut current: Vec<Expr> = eqs.to_vec();
    for v in elim_vars {
        if crate::cancel::is_cancelled() {
            break;
        }
        let mut with_v: Vec<Expr> = Vec::new();
        let mut without_v: Vec<Expr> = Vec::new();
        for eq in current {
            if eq.variables().iter().any(|x| x == v) {
                with_v.push(eq);
            } else {
                without_v.push(eq);
            }
        }
        if with_v.len() >= 2 {
            // Pivot equation with lowest degree in v
            let pivot_poly = Poly::from_expr(&with_v[0]).ok();
            if let Some(p0) = pivot_poly {
                for other in &with_v[1..] {
                    if let Ok(p1) = Poly::from_expr(other) {
                        let r = resultant(&p0, &p1, v);
                        if !r.is_zero() {
                            without_v.push(expand(&r.to_expr()));
                        }
                    }
                }
            }
        }
        current = without_v;
    }
    current
}
