//! Pure-Rust numerical ODE integrators matching Maxima's `dynamics/rk` and
//! `share/odepack/` (`dlsode`).
//!
//! Includes:
//! - Classical fixed-step RK4 (`rk4_fixed`) matching Maxima's `rk`
//! - Adaptive Dormand-Prince RK45 (`rk45_adaptive`)
//! - Implicit BDF1/BDF2 stiff ODE solver (`dlsode_bdf`) with finite-difference Jacobian
//!   and Newton-Raphson LU corrector.

/// Errors returned by numerical ODE integrators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OdeError {
    /// Non-finite state or derivative encountered.
    NonFiniteState,
    /// Invalid step size or time span.
    InvalidStep,
    /// Step limit reached before completing integration.
    StepLimitExceeded,
    /// Cooperative cancellation triggered.
    Cancelled,
    /// Newton corrector failed to converge (singular Jacobian or stiffness).
    CorrectorFailed,
}

fn add_scaled(y: &[f64], s: f64, k: &[f64], out: &mut [f64]) {
    for ((dst, &yi), &ki) in out.iter_mut().zip(y.iter()).zip(k.iter()) {
        *dst = yi + s * ki;
    }
}

/// Classical fixed-step 4th-order Runge-Kutta integrator matching Maxima's `rk`.
///
/// Returns rows `[t, y_0, y_1, ...]` from `t0` to `t1` in steps of `dt`.
pub fn rk4_fixed<F>(
    mut f: F,
    y0: &[f64],
    t0: f64,
    t1: f64,
    dt: f64,
    max_steps: usize,
) -> Result<Vec<Vec<f64>>, OdeError>
where
    F: FnMut(f64, &[f64]) -> Vec<f64>,
{
    if !t0.is_finite() || !t1.is_finite() || !dt.is_finite() || dt == 0.0 {
        return Err(OdeError::InvalidStep);
    }
    if (t1 > t0 && dt < 0.0) || (t1 < t0 && dt > 0.0) {
        return Err(OdeError::InvalidStep);
    }
    let n = y0.len();
    let mut y = y0.to_vec();
    let mut t = t0;
    let mut out = Vec::new();
    let mut row = Vec::with_capacity(n + 1);
    row.push(t);
    row.extend_from_slice(&y);
    out.push(row);

    let mut tmp = vec![0.0; n];
    let dir = if t1 >= t0 { 1.0 } else { -1.0 };

    for _ in 0..max_steps {
        if crate::cancel::is_cancelled() {
            return Err(OdeError::Cancelled);
        }
        if dir * (t1 - t) <= 1e-12 * dt.abs() {
            break;
        }
        let h = if dir * (t + dt - t1) > 0.0 {
            t1 - t
        } else {
            dt
        };
        let k1 = f(t, &y);
        add_scaled(&y, 0.5 * h, &k1, &mut tmp);
        let k2 = f(t + 0.5 * h, &tmp);
        add_scaled(&y, 0.5 * h, &k2, &mut tmp);
        let k3 = f(t + 0.5 * h, &tmp);
        add_scaled(&y, h, &k3, &mut tmp);
        let k4 = f(t + h, &tmp);
        if k1.len() != n || k2.len() != n || k3.len() != n || k4.len() != n {
            return Err(OdeError::NonFiniteState);
        }
        for i in 0..n {
            y[i] += (h / 6.0) * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
            if !y[i].is_finite() {
                return Err(OdeError::NonFiniteState);
            }
        }
        t += h;
        let mut r = Vec::with_capacity(n + 1);
        r.push(t);
        r.extend_from_slice(&y);
        out.push(r);
    }
    Ok(out)
}

/// Adaptive Dormand-Prince RK45 integrator with embedded 5(4) error control.
pub fn rk45_adaptive<F>(
    mut f: F,
    y0: &[f64],
    t0: f64,
    t1: f64,
    rtol: f64,
    atol: f64,
    max_steps: usize,
) -> Result<Vec<Vec<f64>>, OdeError>
where
    F: FnMut(f64, &[f64]) -> Vec<f64>,
{
    if !t0.is_finite() || !t1.is_finite() || t0 == t1 {
        return Err(OdeError::InvalidStep);
    }
    let n = y0.len();
    let dir = if t1 > t0 { 1.0 } else { -1.0 };
    let mut t = t0;
    let mut y = y0.to_vec();
    let mut h = ((t1 - t0).abs() * 0.01).clamp(1e-8, 0.25) * dir;
    let mut k1 = f(t, &y);
    let mut out = vec![{
        let mut r = Vec::with_capacity(n + 1);
        r.push(t);
        r.extend_from_slice(&y);
        r
    }];
    let mut tmp = vec![0.0; n];
    let mut y5 = vec![0.0; n];
    let mut y4 = vec![0.0; n];

    for _ in 0..max_steps {
        if crate::cancel::is_cancelled() {
            return Err(OdeError::Cancelled);
        }
        if dir * (t1 - t) <= 1e-12 * (1.0 + t1.abs()) {
            return Ok(out);
        }
        if dir * (t + h - t1) > 0.0 {
            h = t1 - t;
        }
        // Dormand-Prince Butcher tableau
        for i in 0..n {
            tmp[i] = y[i] + h * (1.0 / 5.0) * k1[i];
        }
        let k2 = f(t + h * (1.0 / 5.0), &tmp);
        for i in 0..n {
            tmp[i] = y[i] + h * ((3.0 / 40.0) * k1[i] + (9.0 / 40.0) * k2[i]);
        }
        let k3 = f(t + h * (3.0 / 10.0), &tmp);
        for i in 0..n {
            tmp[i] =
                y[i] + h * ((44.0 / 45.0) * k1[i] - (56.0 / 15.0) * k2[i] + (32.0 / 9.0) * k3[i]);
        }
        let k4 = f(t + h * (4.0 / 5.0), &tmp);
        for i in 0..n {
            tmp[i] = y[i]
                + h * ((19372.0 / 6561.0) * k1[i] - (25360.0 / 2187.0) * k2[i]
                    + (64448.0 / 6561.0) * k3[i]
                    - (212.0 / 729.0) * k4[i]);
        }
        let k5 = f(t + h * (8.0 / 9.0), &tmp);
        for i in 0..n {
            tmp[i] = y[i]
                + h * ((9017.0 / 3168.0) * k1[i] - (355.0 / 33.0) * k2[i]
                    + (46732.0 / 5247.0) * k3[i]
                    + (49.0 / 176.0) * k4[i]
                    - (5103.0 / 18656.0) * k5[i]);
        }
        let k6 = f(t + h, &tmp);

        for i in 0..n {
            y5[i] = y[i]
                + h * ((35.0 / 384.0) * k1[i] + (500.0 / 1113.0) * k3[i] + (125.0 / 192.0) * k4[i]
                    - (2187.0 / 6784.0) * k5[i]
                    + (11.0 / 84.0) * k6[i]);
        }
        let k7 = f(t + h, &y5);
        let mut err_norm = 0.0f64;
        for i in 0..n {
            y4[i] = y[i]
                + h * ((5179.0 / 57600.0) * k1[i]
                    + (7571.0 / 16695.0) * k3[i]
                    + (393.0 / 640.0) * k4[i]
                    - (92097.0 / 339200.0) * k5[i]
                    + (187.0 / 2100.0) * k6[i]
                    + (1.0 / 40.0) * k7[i]);
            if !y5[i].is_finite() {
                return Err(OdeError::NonFiniteState);
            }
            let sc = atol + rtol * y[i].abs().max(y5[i].abs());
            let e = ((y5[i] - y4[i]) / sc).abs();
            if e > err_norm {
                err_norm = e;
            }
        }

        if err_norm <= 1.0 || h.abs() <= 1e-13 * (1.0 + t.abs()) {
            t += h;
            y.clone_from_slice(&y5);
            k1 = k7;
            let mut r = Vec::with_capacity(n + 1);
            r.push(t);
            r.extend_from_slice(&y);
            out.push(r);
        }
        let factor = if err_norm == 0.0 {
            5.0
        } else {
            (0.9 * err_norm.powf(-0.2)).clamp(0.1, 5.0)
        };
        h *= factor;
    }
    Err(OdeError::StepLimitExceeded)
}

/// Solve a dense linear system `A x = b` via Gaussian elimination with partial pivoting.
fn solve_linear(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = b.len();
    let mut mat: Vec<Vec<f64>> = a.to_vec();
    let mut rhs = b.to_vec();
    for k in 0..n {
        let mut piv_row = k;
        let mut piv_val = mat[k][k].abs();
        for (i, row) in mat.iter().enumerate().skip(k + 1) {
            if row[k].abs() > piv_val {
                piv_val = row[k].abs();
                piv_row = i;
            }
        }
        if piv_val < 1e-15 || !piv_val.is_finite() {
            return None;
        }
        mat.swap(k, piv_row);
        rhs.swap(k, piv_row);
        let pivot = mat[k][k];
        for i in (k + 1)..n {
            let factor = mat[i][k] / pivot;
            let piv_row_tail = mat[k][k..n].to_vec();
            for (dst, src) in mat[i][k..n].iter_mut().zip(piv_row_tail.iter()) {
                *dst -= factor * src;
            }
            rhs[i] -= factor * rhs[k];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = rhs[i];
        for j in (i + 1)..n {
            s -= mat[i][j] * x[j];
        }
        x[i] = s / mat[i][i];
        if !x[i].is_finite() {
            return None;
        }
    }
    Some(x)
}

/// Implicit BDF1/BDF2 stiff ODE integrator matching `share/odepack` (`dlsode`).
///
/// Integrates `y' = f(t, y)` starting at `(t_eval[0], y0)` and returns state vectors
/// at each requested `t_eval[k]`.
pub fn dlsode_bdf<F>(
    mut f: F,
    y0: &[f64],
    t_eval: &[f64],
    rtol: f64,
    atol: f64,
    max_steps: usize,
) -> Result<Vec<Vec<f64>>, OdeError>
where
    F: FnMut(f64, &[f64]) -> Vec<f64>,
{
    if t_eval.is_empty() {
        return Ok(Vec::new());
    }
    let n = y0.len();
    let mut t = t_eval[0];
    let mut y = y0.to_vec();
    let mut y_prev = y.clone();
    let mut has_prev = false;
    let mut h_prev = 0.0f64;
    let mut results = vec![{
        let mut r = Vec::with_capacity(n + 1);
        r.push(t);
        r.extend_from_slice(&y);
        r
    }];

    for &t_target in t_eval.iter().skip(1) {
        if t_target <= t {
            return Err(OdeError::InvalidStep);
        }
        let mut h = ((t_target - t) * 0.05).clamp(1e-7, 0.1);
        let mut steps = 0usize;

        while t < t_target - 1e-13 * (1.0 + t_target.abs()) {
            if crate::cancel::is_cancelled() {
                return Err(OdeError::Cancelled);
            }
            if steps >= max_steps {
                return Err(OdeError::StepLimitExceeded);
            }
            if t + h > t_target {
                h = t_target - t;
            }
            let t_next = t + h;
            let use_bdf2 = has_prev && h_prev > 0.0;
            let (gamma, rhs_hist): (f64, Vec<f64>) = if use_bdf2 {
                let r = h / h_prev;
                let a0 = (1.0 + r).powi(2) / (1.0 + 2.0 * r);
                let a1 = -(r * r) / (1.0 + 2.0 * r);
                let g = (1.0 + r) / (1.0 + 2.0 * r);
                let hist: Vec<f64> = (0..n).map(|i| a0 * y[i] + a1 * y_prev[i]).collect();
                (g, hist)
            } else {
                (1.0, y.clone())
            };

            let mut y_new = y.clone();
            let mut converged = false;
            for _ in 0..12 {
                let fy = f(t_next, &y_new);
                if fy.len() != n || fy.iter().any(|v| !v.is_finite()) {
                    break;
                }
                // Residual G(y_new) = y_new - rhs_hist - gamma * h * f(t_next, y_new)
                let res: Vec<f64> = (0..n)
                    .map(|i| y_new[i] - rhs_hist[i] - gamma * h * fy[i])
                    .collect();
                // Build numerical Jacobian J_G = I - gamma * h * df/dy
                let mut jac = vec![vec![0.0; n]; n];
                for j in 0..n {
                    let eps = 1e-7 * (1.0 + y_new[j].abs());
                    let mut yp = y_new.clone();
                    yp[j] += eps;
                    let fyp = f(t_next, &yp);
                    for i in 0..n {
                        let df = (fyp[i] - fy[i]) / eps;
                        jac[i][j] = (if i == j { 1.0 } else { 0.0 }) - gamma * h * df;
                    }
                }
                let Some(delta) = solve_linear(&jac, &res) else {
                    break;
                };
                let mut step_norm = 0.0f64;
                for i in 0..n {
                    y_new[i] -= delta[i];
                    let sc = atol + rtol * y_new[i].abs();
                    step_norm = step_norm.max((delta[i] / sc).abs());
                }
                if step_norm < 0.05 {
                    converged = true;
                    break;
                }
            }

            if converged && y_new.iter().all(|v| v.is_finite()) {
                y_prev.clone_from_slice(&y);
                has_prev = true;
                h_prev = h;
                y.clone_from_slice(&y_new);
                t = t_next;
                steps += 1;
                if h < (t_target - t) * 0.5 && h < 0.1 {
                    h = (h * 1.4).min(0.1);
                }
            } else {
                has_prev = false;
                h *= 0.25;
                if h < 1e-14 * (1.0 + t.abs()) {
                    return Err(OdeError::CorrectorFailed);
                }
            }
        }
        let mut r = Vec::with_capacity(n + 1);
        r.push(t);
        r.extend_from_slice(&y);
        results.push(r);
    }
    Ok(results)
}
