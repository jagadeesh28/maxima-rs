//! Exact rational two-phase Simplex solver matching Maxima's
//! `share/simplex/simplex_algorithm.lisp`.
//!
//! Uses `num_rational::BigRational` exclusively (zero floating-point drift)
//! with Bland's anti-cycling pivot rule and cooperative cancellation.

use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

/// Hard cap on pivot iterations per phase to guarantee termination.
pub const MAX_PIVOTS: usize = 10_000;

/// Constraint sense in a linear program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LpSense {
    Le,
    Ge,
    Eq,
}

/// A single linear constraint `sum_j coeffs[j] * x[j] <sense> rhs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LpConstraint {
    pub coeffs: Vec<BigRational>,
    pub sense: LpSense,
    pub rhs: BigRational,
}

/// Result of solving a linear program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LpOutcome {
    /// Optimal objective value and assignment `[x_0, x_1, ...]`.
    Optimal {
        value: BigRational,
        solution: Vec<BigRational>,
    },
    /// No feasible point satisfies all constraints.
    Infeasible,
    /// Objective is unbounded below (for minimization) or above (for maximization).
    Unbounded,
    /// Iteration cap or cancellation reached before optimality.
    LimitExceeded,
}

fn r_zero() -> BigRational {
    BigRational::zero()
}

fn r_one() -> BigRational {
    BigRational::one()
}

/// Pivot tableau around `(pivot_row, pivot_col)` in place.
fn pivot(
    tableau: &mut [Vec<BigRational>],
    basis: &mut [usize],
    pivot_row: usize,
    pivot_col: usize,
) {
    let piv = tableau[pivot_row][pivot_col].clone();
    let ncols = tableau[pivot_row].len();
    for cell in tableau[pivot_row].iter_mut().take(ncols) {
        *cell /= &piv;
    }
    let nrows = tableau.len();
    for i in 0..nrows {
        if i == pivot_row {
            continue;
        }
        let factor = tableau[i][pivot_col].clone();
        if factor.is_zero() {
            continue;
        }
        let row_copy = tableau[pivot_row].clone();
        for (dst, src) in tableau[i].iter_mut().zip(row_copy.iter()) {
            *dst -= &factor * src;
        }
    }
    basis[pivot_row] = pivot_col;
}

/// Run Simplex iterations using Bland's anti-cycling rule.
/// Minimizes the last row (`tableau[m]`, where RHS = `-objective_value` when reduced costs `>= 0`).
/// Wait: standard convention here: row `m` stores `z - c^T x = 0`, so entering column has
/// `tableau[m][j] > 0` for minimization (`min c^T x` => `z = c^T x`, rewrite `z - c^T x = 0`,
/// increasing `x_j` when `-c_j < 0` i.e. `c_j < 0` => row stores `c_j` directly and we enter on `c_j < 0`).
fn simplex_phase(
    tableau: &mut [Vec<BigRational>],
    basis: &mut [usize],
    n_vars_total: usize,
) -> Result<(), LpOutcome> {
    let m = basis.len();
    let rhs_col = n_vars_total;

    for _ in 0..MAX_PIVOTS {
        if crate::cancel::is_cancelled() {
            return Err(LpOutcome::LimitExceeded);
        }
        // Bland's rule: choose smallest column index j with reduced cost < 0.
        let Some(enter_col) = (0..n_vars_total).find(|&j| tableau[m][j].is_negative()) else {
            return Ok(());
        };
        // Ratio test: choose row i with a[i][enter_col] > 0 minimizing b[i]/a[i][enter_col],
        // breaking ties by smallest basis variable index (Bland's rule).
        let mut best: Option<(usize, BigRational)> = None;
        for i in 0..m {
            let a = &tableau[i][enter_col];
            if a.is_positive() {
                let ratio = &tableau[i][rhs_col] / a;
                let replace = match &best {
                    None => true,
                    Some((bi, br)) => ratio < *br || (ratio == *br && basis[i] < basis[*bi]),
                };
                if replace {
                    best = Some((i, ratio));
                }
            }
        }
        let Some((leave_row, _)) = best else {
            return Err(LpOutcome::Unbounded);
        };
        pivot(tableau, basis, leave_row, enter_col);
    }
    Err(LpOutcome::LimitExceeded)
}

/// Minimize `obj · x` subject to `constraints` using exact rational two-phase Simplex.
///
/// When `nonnegative` is `true`, all decision variables satisfy `x_j >= 0`.
/// When `nonnegative` is `false`, each free variable `x_j` is split into `x_j^+ - x_j^-`
/// with `x_j^+, x_j^- >= 0`.
pub fn minimize_lp(
    obj: &[BigRational],
    constraints: &[LpConstraint],
    nonnegative: bool,
) -> LpOutcome {
    let n_orig = obj.len();
    if n_orig == 0 {
        return LpOutcome::Optimal {
            value: r_zero(),
            solution: Vec::new(),
        };
    }

    // Expand free variables if `nonnegative == false`.
    let n_dec = if nonnegative { n_orig } else { n_orig * 2 };
    let mut c_ext = vec![r_zero(); n_dec];
    if nonnegative {
        c_ext.clone_from_slice(obj);
    } else {
        for j in 0..n_orig {
            c_ext[2 * j] = obj[j].clone();
            c_ext[2 * j + 1] = -&obj[j];
        }
    }

    // Normalize each constraint so RHS >= 0.
    let m = constraints.len();
    let mut norm_a: Vec<Vec<BigRational>> = Vec::with_capacity(m);
    let mut norm_b: Vec<BigRational> = Vec::with_capacity(m);
    let mut norm_s: Vec<LpSense> = Vec::with_capacity(m);

    for con in constraints {
        let mut row = vec![r_zero(); n_dec];
        if nonnegative {
            let k = n_orig.min(con.coeffs.len());
            row[..k].clone_from_slice(&con.coeffs[..k]);
        } else {
            for j in 0..n_orig.min(con.coeffs.len()) {
                row[2 * j] = con.coeffs[j].clone();
                row[2 * j + 1] = -&con.coeffs[j];
            }
        }
        let mut rhs = con.rhs.clone();
        let mut sense = con.sense;
        if rhs.is_negative() {
            for v in &mut row {
                *v = -&*v;
            }
            rhs = -rhs;
            sense = match sense {
                LpSense::Le => LpSense::Ge,
                LpSense::Ge => LpSense::Le,
                LpSense::Eq => LpSense::Eq,
            };
        }
        norm_a.push(row);
        norm_b.push(rhs);
        norm_s.push(sense);
    }

    // Count slack/surplus and artificial columns.
    let mut n_slack = 0usize;
    let mut n_art = 0usize;
    for &s in &norm_s {
        match s {
            LpSense::Le => n_slack += 1,
            LpSense::Ge => {
                n_slack += 1;
                n_art += 1;
            }
            LpSense::Eq => n_art += 1,
        }
    }

    let n_total_p1 = n_dec + n_slack + n_art;
    let mut tableau = vec![vec![r_zero(); n_total_p1 + 1]; m + 1];
    let mut basis = vec![0usize; m];
    let mut slack_idx = n_dec;
    let mut art_idx = n_dec + n_slack;
    let art_start = art_idx;

    for i in 0..m {
        for j in 0..n_dec {
            tableau[i][j] = norm_a[i][j].clone();
        }
        tableau[i][n_total_p1] = norm_b[i].clone();
        match norm_s[i] {
            LpSense::Le => {
                tableau[i][slack_idx] = r_one();
                basis[i] = slack_idx;
                slack_idx += 1;
            }
            LpSense::Ge => {
                tableau[i][slack_idx] = -r_one();
                slack_idx += 1;
                tableau[i][art_idx] = r_one();
                basis[i] = art_idx;
                art_idx += 1;
            }
            LpSense::Eq => {
                tableau[i][art_idx] = r_one();
                basis[i] = art_idx;
                art_idx += 1;
            }
        }
    }

    // Phase I: minimize sum of artificial variables.
    if n_art > 0 {
        for cell in tableau[m].iter_mut().take(n_total_p1).skip(art_start) {
            *cell = r_one();
        }
        // Eliminate basic artificial variables from the Phase I objective row.
        for i in 0..m {
            if basis[i] >= art_start {
                let row_copy = tableau[i].clone();
                for (dst, src) in tableau[m].iter_mut().zip(row_copy.iter()) {
                    *dst -= src;
                }
            }
        }
        if let Err(err) = simplex_phase(&mut tableau, &mut basis, n_total_p1) {
            return err;
        }
        // Row m RHS holds `-min(sum artificials)`. If positive artificial sum > 0, infeasible.
        if !tableau[m][n_total_p1].is_zero() {
            return LpOutcome::Infeasible;
        }
        // Pivot any degenerate artificial variable still in the basis out if possible.
        for i in 0..m {
            if basis[i] >= art_start
                && let Some(col) = (0..art_start).find(|&j| !tableau[i][j].is_zero())
            {
                pivot(&mut tableau, &mut basis, i, col);
            }
        }
    }

    // Phase II: build reduced tableau without artificial columns and optimize original objective.
    let n_total_p2 = n_dec + n_slack;
    let mut tab2 = vec![vec![r_zero(); n_total_p2 + 1]; m + 1];
    let mut keep_rows = Vec::with_capacity(m);
    for (i, &b) in basis.iter().enumerate().take(m) {
        if b < art_start {
            keep_rows.push(i);
        }
    }
    let m2 = keep_rows.len();
    let mut basis2 = Vec::with_capacity(m2);
    tab2.truncate(m2 + 1);
    for (new_i, &old_i) in keep_rows.iter().enumerate() {
        for j in 0..n_total_p2 {
            tab2[new_i][j] = tableau[old_i][j].clone();
        }
        tab2[new_i][n_total_p2] = tableau[old_i][n_total_p1].clone();
        basis2.push(basis[old_i]);
    }
    tab2[m2][..n_dec].clone_from_slice(&c_ext[..n_dec]);
    // Price out basic variables from the objective row: z - sum(c_B * x_B) = 0.
    for i in 0..m2 {
        let cb = tab2[m2][basis2[i]].clone();
        if !cb.is_zero() {
            let row_copy = tab2[i].clone();
            for (dst, src) in tab2[m2].iter_mut().zip(row_copy.iter()) {
                *dst -= &cb * src;
            }
        }
    }

    if let Err(err) = simplex_phase(&mut tab2, &mut basis2, n_total_p2) {
        return err;
    }

    // Extract primal solution.
    let mut x_ext = vec![r_zero(); n_dec];
    for i in 0..m2 {
        if basis2[i] < n_dec {
            x_ext[basis2[i]] = tab2[i][n_total_p2].clone();
        }
    }
    let solution = if nonnegative {
        x_ext
    } else {
        (0..n_orig)
            .map(|j| &x_ext[2 * j] - &x_ext[2 * j + 1])
            .collect()
    };
    let value = -tab2[m2][n_total_p2].clone();
    LpOutcome::Optimal { value, solution }
}

/// Maximize `obj · x` subject to `constraints` using exact rational two-phase Simplex.
pub fn maximize_lp(
    obj: &[BigRational],
    constraints: &[LpConstraint],
    nonnegative: bool,
) -> LpOutcome {
    let neg_obj: Vec<BigRational> = obj.iter().map(|c| -c).collect();
    match minimize_lp(&neg_obj, constraints, nonnegative) {
        LpOutcome::Optimal { value, solution } => LpOutcome::Optimal {
            value: -value,
            solution,
        },
        other => other,
    }
}
