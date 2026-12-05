use crate::models::{BacktestMetrics, ValidationSummary};
use rayon::prelude::*;

/// Anti-overfitting Pintu Reality Gate Validator:
/// - Walk-Forward Efficiency (WFE: recent 30% OOS vs first 70% IS)
/// - Parallel Stationary Block Bootstrap (Politis & Romano 1994, B=2000, E[L]=10d)
/// - Deflated Sharpe Ratio (Bailey & Lopez de Prado)
pub fn validate_pintu_gate(
    baseline_s2: &BacktestMetrics,
    stress_s3: &BacktestMetrics,
    n_trials: usize,
    bootstrap_samples: usize,
    avg_block_len: f64,
) -> ValidationSummary {
    let rets = &baseline_s2.daily_returns;
    let n = rets.len();

    let split = ((n as f64) * 0.70) as usize;
    let is_cagr = segment_cagr(rets, 1, split);
    let oos_cagr = segment_cagr(rets, split, n);
    let wfe = if is_cagr > 0.5 { oos_cagr / is_cagr } else { 0.0 };

    let p = 1.0 / avg_block_len;
    let len_eff = n.saturating_sub(1).max(1);

    let mut boot_sharpes: Vec<f64> = (0..bootstrap_samples)
        .into_par_iter()
        .map(|b| {
            let mut seed = (b as u64).wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut idx = 1 + (lcg_next(&mut seed) as usize % len_eff);
            let mut sum = 0.0f64;
            let mut sum_sq = 0.0f64;
            for i in 0..len_eff {
                if i > 0 {
                    let u = (lcg_next(&mut seed) as f64) / (u64::MAX as f64);
                    if u < p {
                        idx = 1 + (lcg_next(&mut seed) as usize % len_eff);
                    } else {
                        idx += 1;
                        if idx >= n {
                            idx = 1;
                        }
                    }
                }
                let r = rets[idx];
                sum += r;
                sum_sq += r * r;
            }
            let mean = sum / (len_eff as f64);
            let var = (sum_sq / (len_eff as f64) - mean * mean).max(0.0);
            let sd = var.sqrt();
            if sd > 1e-12 {
                (mean / sd) * 252.0_f64.sqrt()
            } else {
                0.0
            }
        })
        .collect();

    boot_sharpes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let ci_low = boot_sharpes[(0.025 * bootstrap_samples as f64) as usize];
    let ci_high = boot_sharpes[((0.975 * bootstrap_samples as f64) as usize).min(bootstrap_samples - 1)];

    let dsr = compute_dsr(rets, n_trials);

    let pass = baseline_s2.sharpe_ratio >= 0.65
        && stress_s3.sharpe_ratio >= 0.55
        && ci_low > 0.0
        && wfe >= 0.45;

    let reason = if pass {
        "PASS: Profitable net of Pintu Taker+PPh22 & Stress, 95% CI > 0".to_string()
    } else {
        format!(
            "FAIL: S2={:.2}, S3={:.2}, CI_Low={:.2}, WFE={:.2}",
            baseline_s2.sharpe_ratio, stress_s3.sharpe_ratio, ci_low, wfe
        )
    };

    ValidationSummary {
        wfe_ratio: (wfe * 100.0).round() / 100.0,
        bootstrap_sharpe_ci_low: (ci_low * 100.0).round() / 100.0,
        bootstrap_sharpe_ci_high: (ci_high * 100.0).round() / 100.0,
        deflated_sharpe_prob: (dsr * 1000.0).round() / 1000.0,
        passed_pintu_gate: pass,
        gate_reason: reason,
    }
}

#[inline(always)]
fn lcg_next(state: &mut u64) -> u64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *state
}

fn segment_cagr(rets: &[f64], start: usize, end: usize) -> f64 {
    if end <= start {
        return 0.0;
    }
    let mut eq = 1.0;
    for &r in &rets[start..end] {
        eq *= 1.0 + r;
    }
    let yrs = ((end - start) as f64) / 252.0;
    if yrs > 0.1 {
        (eq.max(1e-9).powf(1.0 / yrs) - 1.0) * 100.0
    } else {
        0.0
    }
}

fn compute_dsr(rets: &[f64], n_trials: usize) -> f64 {
    let n = rets.len().saturating_sub(1);
    if n < 30 {
        return 0.0;
    }
    let nf = n as f64;
    let mean: f64 = rets.iter().skip(1).sum::<f64>() / nf;
    let (mut m2, mut m3, mut m4) = (0.0, 0.0, 0.0);
    for &r in rets.iter().skip(1) {
        let d = r - mean;
        let d2 = d * d;
        m2 += d2;
        m3 += d2 * d;
        m4 += d2 * d2;
    }
    let var = m2 / nf;
    let sd = var.sqrt();
    if sd < 1e-12 {
        return 0.0;
    }
    let skew = (m3 / nf) / sd.powi(3);
    let kurt = (m4 / nf) / (var * var);
    let sr_daily = mean / sd;

    let nt = n_trials.max(2) as f64;
    let z1 = inv_norm_cdf(1.0 - 1.0 / nt);
    let z2 = inv_norm_cdf(1.0 - 1.0 / (nt * std::f64::consts::E));
    let euler = 0.5772156649;
    let sr0 = (1.0 / nf).sqrt() * ((1.0 - euler) * z1 + euler * z2);

    let denom = ((1.0 - skew * sr_daily + ((kurt - 1.0) / 4.0) * sr_daily * sr_daily) / (nf - 1.0))
        .max(1e-12)
        .sqrt();
    norm_cdf((sr_daily - sr0) / denom)
}

fn norm_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf_approx(x / std::f64::consts::SQRT_2))
}

fn erf_approx(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-ax * ax).exp();
    sign * y
}

fn inv_norm_cdf(p: f64) -> f64 {
    let p = p.clamp(1e-9, 1.0 - 1e-9);
    let a = [-3.969683028665376e1, 2.209460984245205e2, -2.759285104469687e2, 1.383577518672690e2, -3.066479806614716e1, 2.506628277459239e0];
    let b = [-5.447609879822406e1, 1.615858368580409e2, -1.556989798598866e2, 6.680131188771972e1, -1.328068155288572e1];
    let c = [-7.784894002430293e-3, -3.223964580411365e-1, -2.400758277161838e0, -2.549732539343734e0, 4.374664141464968e0, 2.938163982698783e0];
    let d = [7.784695709041462e-3, 3.224671290700398e-1, 2.445134137142996e0, 3.754408661907416e0];
    let p_low = 0.02425;
    let p_high = 1.0 - p_low;
    if p < p_low {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= p_high {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
            / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    }
}
