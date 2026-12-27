// optimizer.rs - High-Performance D-dimensional Nelder-Mead & Conjugate Gradient with Rayon
use rayon::prelude::*;
use rand::RngExt;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptimizationAlgorithm {
    NelderMead,
    ConjugateGradient,
}

impl OptimizationAlgorithm {
    pub fn name(&self) -> &'static str {
        match self {
            OptimizationAlgorithm::NelderMead => "Nelder-Mead",
            OptimizationAlgorithm::ConjugateGradient => "Conjugate Gradient",
        }
    }

    pub fn short_name(&self) -> &'static str {
        match self {
            OptimizationAlgorithm::NelderMead => "Nelder-Mead",
            OptimizationAlgorithm::ConjugateGradient => "Conj. Gradient",
        }
    }

    pub fn toggle(&self) -> Self {
        match self {
            OptimizationAlgorithm::NelderMead => OptimizationAlgorithm::ConjugateGradient,
            OptimizationAlgorithm::ConjugateGradient => OptimizationAlgorithm::NelderMead,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ObjectiveFunction {
    Rosenbrock,
    Sphere,
    Rastrigin,
    Ackley,
}

impl ObjectiveFunction {
    #[allow(dead_code)]
    pub const ALL: [ObjectiveFunction; 4] = [
        ObjectiveFunction::Rosenbrock,
        ObjectiveFunction::Sphere,
        ObjectiveFunction::Rastrigin,
        ObjectiveFunction::Ackley,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            ObjectiveFunction::Rosenbrock => "Rosenbrock",
            ObjectiveFunction::Sphere => "Sphere",
            ObjectiveFunction::Rastrigin => "Rastrigin",
            ObjectiveFunction::Ackley => "Ackley",
        }
    }

    pub fn formula(&self, dim: usize) -> String {
        match self {
            ObjectiveFunction::Rosenbrock => {
                format!("f(x) = \u{2211}_{{i=1}}^{{{}}} [100(x_{{i+1}} - x_i\u{00b2})\u{00b2} + (1 - x_i)\u{00b2}]", dim - 1)
            }
            ObjectiveFunction::Sphere => {
                format!("f(x) = \u{2211}_{{i=1}}^{{{}}} x_i\u{00b2}", dim)
            }
            ObjectiveFunction::Rastrigin => {
                format!("f(x) = 10\u{00d7}{} + \u{2211}_{{i=1}}^{{{}}} [x_i\u{00b2} - 10cos(2\u{03c0}x_i)]", dim, dim)
            }
            ObjectiveFunction::Ackley => {
                format!("f(x) = -20exp(-0.2\u{221a}(\u{2211}x_i\u{00b2}/{})) - exp(\u{2211}cos(2\u{03c0}x_i)/{}) + 20 + e", dim, dim)
            }
        }
    }

    pub fn domain_bounds(&self) -> (f64, f64) {
        match self {
            ObjectiveFunction::Rosenbrock => (-2.0, 2.0),
            ObjectiveFunction::Sphere => (-3.0, 3.0),
            ObjectiveFunction::Rastrigin => (-5.12, 5.12),
            ObjectiveFunction::Ackley => (-5.0, 5.0),
        }
    }

    pub fn z_params(&self) -> (bool, f64) {
        match self {
            ObjectiveFunction::Rosenbrock => (true, 0.55),
            ObjectiveFunction::Sphere => (false, 0.20),
            ObjectiveFunction::Rastrigin => (false, 0.10),
            ObjectiveFunction::Ackley => (false, 0.25),
        }
    }

    pub fn eval_z(&self, x: f64, y: f64) -> f64 {
        let (z_log, z_scale) = self.z_params();
        let val = match self {
            ObjectiveFunction::Rosenbrock => {
                let a = 1.0 - x;
                let b = y - x * x;
                a * a + 100.0 * b * b
            }
            ObjectiveFunction::Sphere => x * x + y * y,
            ObjectiveFunction::Rastrigin => {
                20.0 + (x * x - 10.0 * (2.0 * std::f64::consts::PI * x).cos())
                     + (y * y - 10.0 * (2.0 * std::f64::consts::PI * y).cos())
            }
            ObjectiveFunction::Ackley => {
                let sum_sq = x * x + y * y;
                let sum_cos = (2.0 * std::f64::consts::PI * x).cos() + (2.0 * std::f64::consts::PI * y).cos();
                -20.0 * (-0.2 * (0.5 * sum_sq).sqrt()).exp() - (0.5 * sum_cos).exp() + 20.0 + std::f64::consts::E
            }
        };
        if z_log {
            (1.0 + val.max(0.0)).ln() * z_scale
        } else {
            val.max(0.0) * z_scale
        }
    }

    pub fn evaluate(&self, x: &[f64]) -> f64 {
        let d = x.len();
        match self {
            ObjectiveFunction::Rosenbrock => {
                let mut sum = 0.0;
                for i in 0..d - 1 {
                    let a = 1.0 - x[i];
                    let b = x[i + 1] - x[i] * x[i];
                    sum += a * a + 100.0 * b * b;
                }
                sum
            }
            ObjectiveFunction::Sphere => {
                let mut sum = 0.0;
                for &val in x {
                    sum += val * val;
                }
                sum
            }
            ObjectiveFunction::Rastrigin => {
                let mut sum = 10.0 * d as f64;
                for &val in x {
                    sum += val * val - 10.0 * (2.0 * std::f64::consts::PI * val).cos();
                }
                sum
            }
            ObjectiveFunction::Ackley => {
                let mut sum_sq = 0.0;
                let mut sum_cos = 0.0;
                for &val in x {
                    sum_sq += val * val;
                    sum_cos += (2.0 * std::f64::consts::PI * val).cos();
                }
                let inv_d = 1.0 / (d as f64);
                let t1 = -20.0 * (-0.2 * (inv_d * sum_sq).sqrt()).exp();
                let t2 = -(inv_d * sum_cos).exp();
                t1 + t2 + 20.0 + std::f64::consts::E
            }
        }
    }

    /// Computes the exact analytical gradient of f(x) in-place without heap allocation.
    pub fn gradient(&self, x: &[f64], grad: &mut [f64]) {
        let d = x.len();
        grad.fill(0.0);
        match self {
            ObjectiveFunction::Rosenbrock => {
                for i in 0..d - 1 {
                    let a = 1.0 - x[i];
                    let b = x[i + 1] - x[i] * x[i];
                    grad[i] += -2.0 * a - 400.0 * x[i] * b;
                    grad[i + 1] += 200.0 * b;
                }
            }
            ObjectiveFunction::Sphere => {
                for i in 0..d {
                    grad[i] = 2.0 * x[i];
                }
            }
            ObjectiveFunction::Rastrigin => {
                let two_pi = 2.0 * std::f64::consts::PI;
                for i in 0..d {
                    grad[i] = 2.0 * x[i] + 10.0 * two_pi * (two_pi * x[i]).sin();
                }
            }
            ObjectiveFunction::Ackley => {
                let two_pi = 2.0 * std::f64::consts::PI;
                let inv_d = 1.0 / (d as f64);
                let mut sum_sq = 0.0;
                let mut sum_cos = 0.0;
                for &val in x {
                    sum_sq += val * val;
                    sum_cos += (two_pi * val).cos();
                }
                let r = (inv_d * sum_sq).sqrt();
                let c1 = if r > 1e-12 {
                    4.0 * (-0.2 * r).exp() * inv_d / r
                } else {
                    0.0
                };
                let c2 = two_pi * inv_d * (inv_d * sum_cos).exp();
                for i in 0..d {
                    grad[i] = c1 * x[i] + c2 * (two_pi * x[i]).sin();
                }
            }
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct CandidateResult {
    pub candidate_id: usize,
    pub start_point: Vec<f64>,
    pub best_point: Vec<f64>,
    pub best_f: f64,
    pub iterations: usize,
    pub convergence_curve: Vec<(f64, f64)>, // (iteration, log10(best_f))
    pub simplex_history: Vec<[[f64; 2]; 3]>, // [B, M, W] di 2 koordinat pertama untuk visualisasi 2D/3D (Nelder-Mead)
    pub path_history: Vec<[f64; 2]>,         // Jejak titik (x0, x1) per iterasi (Conjugate Gradient)
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct BatchOptimizationResult {
    pub algorithm: OptimizationAlgorithm,
    pub candidates: Vec<CandidateResult>,
    pub elapsed_ms: f64,
    pub total_evaluations: usize,
    pub cpu_threads: usize,
    pub throughput: f64,
    pub global_best_f: f64,
    pub global_best_idx: usize,
    pub max_steps: usize,
}

pub struct OptimizerConfig {
    pub algorithm: OptimizationAlgorithm,
    pub func: ObjectiveFunction,
    pub dim: usize,
    pub num_candidates: usize,
    pub max_iter: usize,
    pub tol: f64,
    pub use_adaptive_params: bool,
}

#[allow(dead_code)]
pub type NelderMeadConfig = OptimizerConfig;

impl OptimizerConfig {
    pub fn run_parallel(&self) -> BatchOptimizationResult {
        let t0 = Instant::now();
        let d = self.dim;
        let bounds = self.func.domain_bounds();
        let cpu_threads = rayon::current_num_threads();

        // 1. Generate N starting points
        let mut rng = rand::rng();
        let starts: Vec<Vec<f64>> = (0..self.num_candidates)
            .map(|_| (0..d).map(|_| rng.random_range(bounds.0..bounds.1)).collect())
            .collect();

        // 2. Parallel optimization across all CPU cores using Rayon
        let mut candidates: Vec<CandidateResult> = starts
            .par_iter()
            .enumerate()
            .map(|(cid, start)| self.optimize_single(cid, start))
            .collect();

        let elapsed = t0.elapsed();
        let elapsed_ms = elapsed.as_secs_f64() * 1000.0;

        // 3. Sort candidates by best_f ascending (rank 1 = best)
        candidates.sort_by(|a, b| a.best_f.partial_cmp(&b.best_f).unwrap_or(std::cmp::Ordering::Equal));

        let global_best_f = candidates.first().map(|c| c.best_f).unwrap_or(f64::NAN);
        let total_evaluations: usize = candidates.iter().map(|c| c.iterations).sum();
        let max_steps = candidates
            .iter()
            .map(|c| c.simplex_history.len().max(c.path_history.len()))
            .max()
            .unwrap_or(1);
        let throughput = if elapsed.as_secs_f64() > 0.0 {
            self.num_candidates as f64 / elapsed.as_secs_f64()
        } else {
            0.0
        };

        BatchOptimizationResult {
            algorithm: self.algorithm,
            candidates,
            elapsed_ms,
            total_evaluations,
            cpu_threads,
            throughput,
            global_best_f,
            global_best_idx: 0,
            max_steps,
        }
    }

    fn optimize_single(&self, cid: usize, start: &[f64]) -> CandidateResult {
        match self.algorithm {
            OptimizationAlgorithm::NelderMead => self.optimize_nelder_mead(cid, start),
            OptimizationAlgorithm::ConjugateGradient => self.optimize_conjugate_gradient(cid, start),
        }
    }

    fn optimize_nelder_mead(&self, cid: usize, start: &[f64]) -> CandidateResult {
        let d = self.dim;
        let n_vertices = d + 1;

        // Zero-allocation buffer layout: flat array of size (D + 1) * D
        let mut simplex = vec![0.0f64; n_vertices * d];
        let mut f_vals = vec![0.0f64; n_vertices];

        // Vertex 0 = start
        simplex[..d].copy_from_slice(&start[..d]);
        f_vals[0] = self.func.evaluate(&simplex[0..d]);

        // Vertices 1..=D (standard orthogonal perturbation)
        let bounds = self.func.domain_bounds();
        let step_size = (bounds.1 - bounds.0) * 0.05;
        for i in 1..=d {
            let offset = i * d;
            simplex[offset..offset + d].copy_from_slice(&start[..d]);
            simplex[offset + (i - 1)] += step_size;
            f_vals[i] = self.func.evaluate(&simplex[offset..offset + d]);
        }

        let mut centroid = vec![0.0f64; d];
        let mut xr = vec![0.0f64; d];
        let mut xe = vec![0.0f64; d];
        let mut xc = vec![0.0f64; d];

        let (alpha, gamma, rho, sigma) = if self.use_adaptive_params && d > 10 {
            (
                1.0,
                1.0 + 2.0 / (d as f64),
                0.75 - 1.0 / (2.0 * d as f64),
                1.0 - 1.0 / (d as f64),
            )
        } else {
            (1.0, 2.0, 0.5, 0.5)
        };

        let mut iters = 0;
        let mut curve = Vec::with_capacity(self.max_iter.min(300));
        let mut history = Vec::with_capacity(self.max_iter.min(500));

        for it in 0..self.max_iter {
            iters = it;

            let mut best_idx = 0;
            let mut worst_idx = 0;

            for i in 1..n_vertices {
                if f_vals[i] < f_vals[best_idx] {
                    best_idx = i;
                }
                if f_vals[i] > f_vals[worst_idx] {
                    worst_idx = i;
                }
            }

            let mut sec_worst_idx = best_idx;
            for i in 0..n_vertices {
                if i != worst_idx && (i == sec_worst_idx || f_vals[i] > f_vals[sec_worst_idx]) {
                    sec_worst_idx = i;
                }
            }

            let fb = f_vals[best_idx];
            let f_sec = f_vals[sec_worst_idx];
            let fw = f_vals[worst_idx];

            // Record simplex visual coordinates for 2D/3D (B, M, W)
            let b_off = best_idx * d;
            let m_off = sec_worst_idx * d;
            let w_off = worst_idx * d;
            history.push([
                [simplex[b_off], if d > 1 { simplex[b_off + 1] } else { 0.0 }],
                [simplex[m_off], if d > 1 { simplex[m_off + 1] } else { 0.0 }],
                [simplex[w_off], if d > 1 { simplex[w_off + 1] } else { 0.0 }],
            ]);

            // Sample convergence curve
            if it % 10 == 0 || it < 20 {
                let log_f = if fb > 0.0 { fb.log10() } else { -16.0 };
                curve.push((it as f64, log_f));
            }

            // Centroid
            centroid.fill(0.0);
            for i in 0..n_vertices {
                if i != worst_idx {
                    let off = i * d;
                    for j in 0..d {
                        centroid[j] += simplex[off + j];
                    }
                }
            }
            let inv_d = 1.0 / (d as f64);
            for j in 0..d {
                centroid[j] *= inv_d;
            }

            // Reflection
            for j in 0..d {
                xr[j] = centroid[j] + alpha * (centroid[j] - simplex[w_off + j]);
            }
            let fr = self.func.evaluate(&xr);

            if fr < fb {
                // Expansion
                for j in 0..d {
                    xe[j] = centroid[j] + gamma * (xr[j] - centroid[j]);
                }
                let fe = self.func.evaluate(&xe);
                if fe < fr {
                    simplex[w_off..w_off + d].copy_from_slice(&xe[..d]);
                    f_vals[worst_idx] = fe;
                } else {
                    simplex[w_off..w_off + d].copy_from_slice(&xr[..d]);
                    f_vals[worst_idx] = fr;
                }
            } else if fr < f_sec {
                for j in 0..d { simplex[w_off + j] = xr[j]; }
                f_vals[worst_idx] = fr;
            } else if fr < fw {
                // Outside contraction
                for j in 0..d {
                    xc[j] = centroid[j] + rho * (xr[j] - centroid[j]);
                }
                let fc = self.func.evaluate(&xc);
                if fc <= fr {
                    simplex[w_off..w_off + d].copy_from_slice(&xc[..d]);
                    f_vals[worst_idx] = fc;
                } else {
                    // Shrink
                    for i in 0..n_vertices {
                        if i != best_idx {
                            let off = i * d;
                            for j in 0..d {
                                simplex[off + j] = simplex[b_off + j] + sigma * (simplex[off + j] - simplex[b_off + j]);
                            }
                            f_vals[i] = self.func.evaluate(&simplex[off..off + d]);
                        }
                    }
                }
            } else {
                // Inside contraction
                for j in 0..d {
                    xc[j] = centroid[j] - rho * (centroid[j] - simplex[w_off + j]);
                }
                let fc = self.func.evaluate(&xc);
                if fc < fw {
                    for j in 0..d { simplex[w_off + j] = xc[j]; }
                    f_vals[worst_idx] = fc;
                } else {
                    // Shrink
                    for i in 0..n_vertices {
                        if i != best_idx {
                            let off = i * d;
                            for j in 0..d {
                                simplex[off + j] = simplex[b_off + j] + sigma * (simplex[off + j] - simplex[b_off + j]);
                            }
                            f_vals[i] = self.func.evaluate(&simplex[off..off + d]);
                        }
                    }
                }
            }

            // Tolerance check
            if (fw - fb).abs() < self.tol {
                break;
            }
        }

        let mut final_best_idx = 0;
        for i in 1..n_vertices {
            if f_vals[i] < f_vals[final_best_idx] {
                final_best_idx = i;
            }
        }
        let b_off = final_best_idx * d;
        let best_point = simplex[b_off..b_off + d].to_vec();
        let best_f = f_vals[final_best_idx];

        let log_f = if best_f > 0.0 { best_f.log10() } else { -16.0 };
        curve.push((iters as f64, log_f));

        CandidateResult {
            candidate_id: cid,
            start_point: start.to_vec(),
            best_point,
            best_f,
            iterations: iters,
            convergence_curve: curve,
            simplex_history: history,
            path_history: Vec::new(),
        }
    }

    /// Nonlinear Conjugate Gradient (Polak-Ribière+ or Fletcher-Reeves) with Strong Wolfe line search.
    fn optimize_conjugate_gradient(&self, cid: usize, start: &[f64]) -> CandidateResult {
        let d = self.dim;
        let mut x = start.to_vec();
        let mut g = vec![0.0f64; d];
        let mut g_new = vec![0.0f64; d];
        let mut d_dir = vec![0.0f64; d];
        let mut x_trial = vec![0.0f64; d];
        let mut g_trial = vec![0.0f64; d];

        let mut f_cur = self.func.evaluate(&x);
        self.func.gradient(&x, &mut g);

        let mut best_x = x.clone();
        let mut best_f = f_cur;

        let mut g_norm_sq: f64 = g.iter().map(|v| v * v).sum();
        for j in 0..d {
            d_dir[j] = -g[j];
        }

        let mut curve = Vec::with_capacity(self.max_iter.min(300));
        let mut path_history = Vec::with_capacity(self.max_iter.min(500));

        let mut iters = 0;
        let mut prev_alpha = 1.0f64;
        let mut prev_slope = -g_norm_sq;
        let mut is_steepest = true;

        for it in 0..self.max_iter {
            iters = it;
            path_history.push([x[0], if d > 1 { x[1] } else { 0.0 }]);

            if it % 10 == 0 || it < 20 {
                let log_f = if f_cur > 0.0 { f_cur.log10() } else { -16.0 };
                curve.push((it as f64, log_f));
            }

            let g_norm = g_norm_sq.sqrt();
            if !g_norm.is_finite() || g_norm <= self.tol {
                break;
            }

            let mut slope: f64 = g.iter().zip(d_dir.iter()).map(|(gi, di)| gi * di).sum();
            if slope >= 0.0 || !slope.is_finite() {
                for j in 0..d {
                    d_dir[j] = -g[j];
                }
                slope = -g_norm_sq;
                is_steepest = true;
            }

            let alpha_init = if is_steepest || prev_slope >= 0.0 {
                (1.0 / g_norm.max(1.0)).clamp(1e-3, 1.0)
            } else {
                (prev_alpha * (prev_slope / slope)).clamp(1e-8, 10.0)
            };

            let mut ls_res = self.strong_wolfe_line_search(
                &x,
                f_cur,
                slope,
                &d_dir,
                alpha_init,
                &mut x_trial,
                &mut g_trial,
            );

            // If CG direction failed to produce a valid step, fall back once to steepest descent
            if ls_res.is_none() && !is_steepest {
                for j in 0..d {
                    d_dir[j] = -g[j];
                }
                slope = -g_norm_sq;
                let sd_alpha = (1.0 / g_norm.max(1.0)).clamp(1e-4, 1.0);
                ls_res = self.strong_wolfe_line_search(
                    &x,
                    f_cur,
                    slope,
                    &d_dir,
                    sd_alpha,
                    &mut x_trial,
                    &mut g_trial,
                );
            }

            let (alpha, f_next) = match ls_res {
                Some(res) => res,
                None => break,
            };

            // Commit step
            x.copy_from_slice(&x_trial);
            let f_prev = f_cur;
            f_cur = f_next;
            g_new.copy_from_slice(&g_trial);

            if f_cur < best_f {
                best_f = f_cur;
                best_x.copy_from_slice(&x);
            }

            let g_new_norm_sq: f64 = g_new.iter().map(|v| v * v).sum();
            let d_norm = d_dir.iter().map(|v| v * v).sum::<f64>().sqrt();

            // Convergence check
            let f_diff = (f_prev - f_cur).abs();
            if g_new_norm_sq.sqrt() <= self.tol || (f_diff == 0.0 && alpha * d_norm < self.tol) {
                iters = it + 1;
                path_history.push([x[0], if d > 1 { x[1] } else { 0.0 }]);
                break;
            }

            // Powell orthogonality restart check + beta (PR+ vs FR)
            let g_dot_g_old: f64 = g_new.iter().zip(g.iter()).map(|(gn, go)| gn * go).sum();
            let orthog_restart = g_dot_g_old.abs() >= 0.2 * g_new_norm_sq;
            let beta = if orthog_restart || g_norm_sq <= 1e-30 {
                0.0
            } else if self.use_adaptive_params {
                // Polak-Ribière+ (PR+)
                ((g_new_norm_sq - g_dot_g_old) / g_norm_sq).max(0.0)
            } else {
                // Fletcher-Reeves (FR)
                g_new_norm_sq / g_norm_sq
            };

            for j in 0..d {
                d_dir[j] = -g_new[j] + beta * d_dir[j];
            }

            prev_alpha = alpha;
            prev_slope = slope;
            is_steepest = beta == 0.0;
            g.copy_from_slice(&g_new);
            g_norm_sq = g_new_norm_sq;
        }

        let log_f = if best_f > 0.0 { best_f.log10() } else { -16.0 };
        curve.push((iters as f64, log_f));

        CandidateResult {
            candidate_id: cid,
            start_point: start.to_vec(),
            best_point: best_x,
            best_f,
            iterations: iters,
            convergence_curve: curve,
            simplex_history: Vec::new(),
            path_history,
        }
    }

    /// Strong Wolfe line search (Nocedal & Wright Algorithms 3.5 & 3.6) with zero inner allocations.
    #[allow(clippy::too_many_arguments)]
    fn strong_wolfe_line_search(
        &self,
        x: &[f64],
        f0: f64,
        g0_dot_d: f64,
        d_dir: &[f64],
        alpha_init: f64,
        x_out: &mut [f64],
        g_out: &mut [f64],
    ) -> Option<(f64, f64)> {
        const C1: f64 = 1e-4;
        const C2: f64 = 0.2;
        const ALPHA_MAX: f64 = 64.0;
        const MAX_BRACKET: usize = 25;
        const MAX_ZOOM: usize = 25;

        let dim = x.len();
        let eval_phi = |alpha: f64, xo: &mut [f64], go: &mut [f64]| -> (f64, f64) {
            for j in 0..dim {
                xo[j] = x[j] + alpha * d_dir[j];
            }
            let f = self.func.evaluate(xo);
            if !f.is_finite() {
                return (f64::INFINITY, f64::NAN);
            }
            self.func.gradient(xo, go);
            let slope: f64 = go.iter().zip(d_dir.iter()).map(|(gi, di)| gi * di).sum();
            (f, slope)
        };

        let mut alpha_prev = 0.0;
        let mut f_prev = f0;
        let mut slope_prev = g0_dot_d;
        let mut alpha = alpha_init.clamp(1e-10, ALPHA_MAX);

        let mut bracket: Option<(f64, f64, f64, f64, f64, f64)> = None;

        for i in 0..MAX_BRACKET {
            let (f_cur, slope_cur) = eval_phi(alpha, x_out, g_out);
            if !f_cur.is_finite() || f_cur > f0 + C1 * alpha * g0_dot_d || (i > 0 && f_cur >= f_prev) {
                bracket = Some((alpha_prev, f_prev, slope_prev, alpha, f_cur, slope_cur));
                break;
            }
            if slope_cur.abs() <= -C2 * g0_dot_d {
                return Some((alpha, f_cur));
            }
            if slope_cur >= 0.0 {
                bracket = Some((alpha, f_cur, slope_cur, alpha_prev, f_prev, slope_prev));
                break;
            }
            alpha_prev = alpha;
            f_prev = f_cur;
            slope_prev = slope_cur;
            if alpha >= ALPHA_MAX {
                return if f_cur < f0 { Some((alpha, f_cur)) } else { None };
            }
            alpha = (alpha * 2.0).min(ALPHA_MAX);
        }

        let (mut a_lo, mut f_lo, mut s_lo, mut a_hi, mut f_hi, _s_hi) = bracket?;

        for _ in 0..MAX_ZOOM {
            let a_mid = 0.5 * (a_lo + a_hi);
            if (a_hi - a_lo).abs() <= 1e-14 * (1.0 + a_lo.abs()) {
                break;
            }
            let (f_mid, s_mid) = eval_phi(a_mid, x_out, g_out);
            if !f_mid.is_finite() || f_mid > f0 + C1 * a_mid * g0_dot_d || f_mid >= f_lo {
                a_hi = a_mid;
                f_hi = f_mid;
            } else {
                if s_mid.abs() <= -C2 * g0_dot_d {
                    return Some((a_mid, f_mid));
                }
                if s_mid * (a_hi - a_lo) >= 0.0 {
                    a_hi = a_lo;
                    f_hi = f_lo;
                }
                a_lo = a_mid;
                f_lo = f_mid;
                s_lo = s_mid;
            }
            let _ = (f_hi, s_lo);
        }

        // Fallback to best endpoint in bracket if zoom hit precision limit
        if a_lo > 0.0 && f_lo < f0 {
            let (f_final, _) = eval_phi(a_lo, x_out, g_out);
            if f_final.is_finite() && f_final < f0 {
                return Some((a_lo, f_final));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analytical_gradients_match_finite_diff() {
        let eps = 1e-6;
        let test_vec = [0.7, -1.2, 0.35, 1.4, -0.5];
        for func in ObjectiveFunction::ALL {
            for &dim in &[2usize, 5usize] {
                let x = &test_vec[..dim];
                let mut grad = vec![0.0; dim];
                func.gradient(x, &mut grad);

                let mut x_pert = x.to_vec();
                for i in 0..dim {
                    x_pert[i] = x[i] + eps;
                    let f_plus = func.evaluate(&x_pert);
                    x_pert[i] = x[i] - eps;
                    let f_minus = func.evaluate(&x_pert);
                    x_pert[i] = x[i];
                    let fd = (f_plus - f_minus) / (2.0 * eps);
                    assert!(
                        (grad[i] - fd).abs() < 1e-5,
                        "Gradient mismatch for {:?} dim {} idx {}: analytic={}, fd={}",
                        func,
                        dim,
                        i,
                        grad[i],
                        fd
                    );
                }
            }
        }
    }

    #[test]
    fn test_conjugate_gradient_converges_on_sphere_and_rosenbrock() {
        for &use_pr_plus in &[true, false] {
            let sphere_cfg = OptimizerConfig {
                algorithm: OptimizationAlgorithm::ConjugateGradient,
                func: ObjectiveFunction::Sphere,
                dim: 10,
                num_candidates: 3,
                max_iter: 1500,
                tol: 1e-8,
                use_adaptive_params: use_pr_plus,
            };
            let sphere_res = sphere_cfg.run_parallel();
            assert!(
                sphere_res.global_best_f < 1e-10,
                "CG (PR+={}) failed on Sphere: best_f={}",
                use_pr_plus,
                sphere_res.global_best_f
            );
            assert!(!sphere_res.candidates[0].path_history.is_empty());

            let rosen_cfg = OptimizerConfig {
                algorithm: OptimizationAlgorithm::ConjugateGradient,
                func: ObjectiveFunction::Rosenbrock,
                dim: 4,
                num_candidates: 4,
                max_iter: 1500,
                tol: 1e-8,
                use_adaptive_params: use_pr_plus,
            };
            let rosen_res = rosen_cfg.run_parallel();
            assert!(
                rosen_res.global_best_f < 1e-6,
                "CG (PR+={}) failed on Rosenbrock: best_f={}",
                use_pr_plus,
                rosen_res.global_best_f
            );
        }
    }

    #[test]
    fn test_nelder_mead_still_populates_simplex_history() {
        let nm_cfg = OptimizerConfig {
            algorithm: OptimizationAlgorithm::NelderMead,
            func: ObjectiveFunction::Sphere,
            dim: 3,
            num_candidates: 2,
            max_iter: 300,
            tol: 1e-8,
            use_adaptive_params: true,
        };
        let res = nm_cfg.run_parallel();
        assert!(res.global_best_f < 1e-6);
        assert!(!res.candidates[0].simplex_history.is_empty());
        assert!(res.candidates[0].path_history.is_empty());
    }
}
