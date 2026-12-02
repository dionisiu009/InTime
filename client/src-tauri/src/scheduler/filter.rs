use rayon::prelude::*;
use crate::domain::models::{TaskItem, TaskStatus};

pub struct FilterWeights {
    pub alpha_urgency: f64,
    pub beta_semantic: f64,
    pub gamma_stability: f64,
    pub delta_dependency: f64,
    pub min_essential_w: f64,
}

impl Default for FilterWeights {
    fn default() -> Self {
        Self {
            alpha_urgency: 0.30,
            beta_semantic: 0.35,
            gamma_stability: 0.15,
            delta_dependency: 0.20,
            min_essential_w: 0.35,
        }
    }
}

/// Стадія 1: багатокритеріальне зважування та есенціалістичне відсікання у Backlog.
pub fn score_and_cull(tasks: Vec<TaskItem>, weights: &FilterWeights) -> Vec<TaskItem> {
    let mut scored: Vec<TaskItem> = tasks
        .into_par_iter()
        .map(|mut task| {
            let fin = if task.financial_ok { 1.0 } else { 0.0 };
            let raw = weights.alpha_urgency * 0.5
                + weights.beta_semantic * task.semantic_score
                + weights.gamma_stability * 0.8
                + weights.delta_dependency * 0.2;
            task.weight_w = fin * raw;
            if task.weight_w < weights.min_essential_w {
                task.status = TaskStatus::Backlog;
            }
            task
        })
        .collect();

    scored.sort_by(|a, b| b.weight_w.total_cmp(&a.weight_w));
    scored
}
