use intime_core::EnergyKind;

/// Returns `(k, sign)` for the energy calculation formula in Section 9.2:
/// - `neutral` -> `(0, 0)`
/// - `lotus`   -> `(1, +1)`
/// - `bolt_1`  -> `(1, -1)`
/// - `bolt_2`  -> `(2, -1)`
/// - `bolt_3`  -> `(3, -1)`
pub fn energy_coeff_and_sign(kind: EnergyKind) -> (i32, i32) {
    match kind {
        EnergyKind::Neutral => (0, 0),
        EnergyKind::Lotus => (1, 1),
        EnergyKind::Bolt1 => (1, -1),
        EnergyKind::Bolt2 => (2, -1),
        EnergyKind::Bolt3 => (3, -1),
    }
}

/// Computes `(magnitude_E, signed_delta_E)` using Section 9.2 formula:
/// If `k == 0`, returns `(0, 0)`.
/// Otherwise `E = max(1, round_half_up((D * k) / 30))`, `delta_E = sign * E`.
pub fn calculate_energy_delta(duration_min: u32, kind: EnergyKind) -> (i32, i32) {
    let (k, sign) = energy_coeff_and_sign(kind);
    if k == 0 {
        return (0, 0);
    }
    let numerator = (duration_min as i32) * k;
    // round_half_up(numerator / 30) for non-negative integers: (numerator + 15) / 30
    let magnitude = ((numerator + 15) / 30).max(1);
    (magnitude, sign * magnitude)
}

#[derive(Debug, Clone)]
pub struct PomodoroRecord {
    pub task_id: String,
    pub planned_minutes: f64,
    pub actual_minutes: f64,
    pub interruptions: u32,
}

/// Bayesian-smoothed planning error coefficient `K_hat_err` and standard deviation `sigma_err`.
pub fn calibrate_k_err(
    records: &[PomodoroRecord],
    global_k_err: f64,
    prior_weight: f64,
) -> (f64, f64) {
    let valid: Vec<f64> = records
        .iter()
        .filter(|r| r.planned_minutes > 0.0 && r.actual_minutes > 0.0)
        .map(|r| (r.actual_minutes / r.planned_minutes).clamp(0.4, 3.0))
        .collect();

    if valid.is_empty() {
        return (global_k_err, 0.15);
    }

    let n = valid.len() as f64;
    let sample_mean = valid.iter().sum::<f64>() / n;
    let k_hat = (prior_weight * global_k_err + n * sample_mean) / (prior_weight + n);

    let variance = if valid.len() > 1 {
        valid
            .iter()
            .map(|r| {
                let diff = r - k_hat;
                diff * diff
            })
            .sum::<f64>()
            / (n - 1.0)
    } else {
        0.04
    };
    let sigma = variance.sqrt().clamp(0.05, 0.6);
    (k_hat, sigma)
}

/// Scales planned duration by `k_hat_err` and computes protective buffer rounded to 5-min quanta.
pub fn adjusted_duration_and_buffer(
    planned_minutes: u32,
    k_hat_err: f64,
    sigma_err: f64,
) -> (u32, u16) {
    let raw_adj = ((planned_minutes as f64) * k_hat_err).round() as u32;
    let adj_quanta = ((raw_adj.max(5) + 4) / 5) * 5;
    let raw_buf = ((planned_minutes as f64) * sigma_err.min(0.5)).round() as u16;
    let buf_quanta = if raw_buf == 0 {
        0
    } else {
        ((raw_buf + 4) / 5) * 5
    };
    (adj_quanta, buf_quanta)
}
