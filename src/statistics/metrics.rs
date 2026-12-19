use serde::{Deserialize, Serialize};

use crate::training::session::TrainingMode;

/// Computes tracking smoothness/stability (`0..=100%`) from per-frame angular error variance.
pub fn tracking_stability_percent(
    angular_error_sum_deg: f64,
    angular_error_sq_sum_deg2: f64,
    samples: u64,
    time_on_target_pct: f64,
) -> f64 {
    if samples < 2 {
        return if time_on_target_pct > 0.0 { 100.0 } else { 0.0 };
    }
    let n = samples as f64;
    let mean = angular_error_sum_deg / n;
    let mean_sq = angular_error_sq_sum_deg2 / n;
    let variance = (mean_sq - mean * mean).max(0.0);
    let std_dev_deg = variance.sqrt();
    (100.0 * (-std_dev_deg / 2.2).exp()).clamp(0.0, 100.0)
}

/// Percentage of flick samples that overshot the target axis.
pub fn overshoot_percent(overshoot_count: u32, flick_samples: u32) -> f64 {
    if flick_samples == 0 {
        0.0
    } else {
        ((f64::from(overshoot_count) / f64::from(flick_samples)) * 100.0).clamp(0.0, 100.0)
    }
}

/// Percentage of flick samples that stopped short before reaching the target axis.
pub fn undershoot_percent(undershoot_count: u32, flick_samples: u32) -> f64 {
    if flick_samples == 0 {
        0.0
    } else {
        ((f64::from(undershoot_count) / f64::from(flick_samples)) * 100.0).clamp(0.0, 100.0)
    }
}

/// Computes target-switching transition efficiency (`0..=100%`) blending hit precision and switch speed.
pub fn transition_efficiency_percent(
    hits: u32,
    misses: u32,
    avg_switch_time_ms: Option<f64>,
) -> f64 {
    let attempts = hits + misses;
    if attempts == 0 {
        return 0.0;
    }
    let precision = (f64::from(hits) / f64::from(attempts)).clamp(0.0, 1.0);
    let speed_factor = match avg_switch_time_ms {
        Some(ms) if ms > 0.0 => (320.0 / ms.max(120.0)).clamp(0.0, 1.0),
        _ => precision,
    };
    ((precision * 0.65 + speed_factor * 0.35) * 100.0).clamp(0.0, 100.0)
}

/// Converts targets-per-second rate into targets-per-minute.
pub fn targets_per_minute(hits: u32, elapsed_secs: f32) -> f64 {
    let denom = f64::from(elapsed_secs).max(0.1);
    (f64::from(hits) / denom) * 60.0
}

/// Delta comparison between the completed run and the immediately prior run of the same mode + profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SessionComparison {
    pub previous_session_id: String,
    pub previous_timestamp_label: String,
    pub score_delta: i64,
    pub accuracy_delta_pct: f64,
    pub reaction_delta_ms: Option<f64>,
    pub targets_per_sec_delta: f64,
}

/// Personal best baseline and record-breaking flags for a `(mode, profile_id)` pair.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PersonalBestInfo {
    pub best_score: i64,
    pub best_accuracy_pct: f64,
    pub best_reaction_ms: Option<f64>,
    pub is_new_best_score: bool,
    pub is_new_best_accuracy: bool,
}

/// Summary card entry used in History mode PB strips.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModePersonalBest {
    pub mode: TrainingMode,
    pub mode_name: &'static str,
    pub best_score: i64,
    pub best_accuracy_pct: f64,
    pub best_avg_reaction_ms: Option<f64>,
    pub session_count: usize,
}

/// Single chronological point for the 10-session trend chart.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendPoint {
    pub session_id: String,
    pub timestamp_label: String,
    pub score: i64,
    pub accuracy_pct: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracking_stability_is_high_when_error_is_consistent_and_drops_with_jitter() {
        // Constant 1.0 deg angular error -> variance = 0 -> stability 100%
        let steady = tracking_stability_percent(100.0, 100.0, 100, 90.0);
        assert!((steady - 100.0).abs() < 1e-6);

        // Alternating 0 deg and 4 deg -> mean=2, mean_sq=8, std_dev=2.0 -> lower stability
        let jittery = tracking_stability_percent(200.0, 800.0, 100, 50.0);
        assert!(jittery > 20.0 && jittery < 55.0);
    }

    #[test]
    fn overshoot_undershoot_and_switch_efficiency_compute_cleanly() {
        assert!((overshoot_percent(3, 12) - 25.0).abs() < 1e-6);
        assert!((undershoot_percent(6, 12) - 50.0).abs() < 1e-6);
        assert!((overshoot_percent(1, 0) - 0.0).abs() < 1e-6);

        let eff = transition_efficiency_percent(20, 0, Some(320.0));
        assert!((eff - 100.0).abs() < 1e-6);
        let eff_slow = transition_efficiency_percent(16, 4, Some(640.0));
        assert!(eff_slow > 60.0 && eff_slow < 80.0);
        assert!((targets_per_minute(30, 30.0) - 60.0).abs() < 1e-6);
    }
}
