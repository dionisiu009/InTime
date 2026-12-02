use rayon::prelude::*;
use std::collections::HashMap;

use crate::domain::{GoalItem, PomodoroSession, TaskItem, TaskStatus, WeightBreakdown};
use crate::graph::KnowledgeGraph;

#[derive(Debug, Clone)]
pub struct FilterConfig {
    pub alpha_urgency: f64,
    pub beta_semantic: f64,
    pub gamma_stability: f64,
    pub delta_dependency: f64,
    pub eta_goal_balance: f64,
    pub kappa_urgency_slope: f64,
    pub theta_slack_threshold: f64,
    pub dt_norm_minutes: f64,
    pub n_min_pomodoro: usize,
    pub d_max_dependencies: f64,
    pub w_min: f64,
    pub global_k_err: f64,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            alpha_urgency: 0.30,
            beta_semantic: 0.35,
            gamma_stability: 0.15,
            delta_dependency: 0.20,
            eta_goal_balance: 0.70,
            kappa_urgency_slope: 1.5,
            theta_slack_threshold: 2.0,
            dt_norm_minutes: 60.0,
            n_min_pomodoro: 5,
            d_max_dependencies: 3.0,
            w_min: 0.35,
            global_k_err: 1.15,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScoredTask {
    pub task: TaskItem,
    pub breakdown: WeightBreakdown,
}

/// Байєсівське згладжування коефіцієнта похибки K_err(cat) та розрахунок СКО σ_err(cat).
pub fn compute_pomodoro_stats(
    sessions: &[PomodoroSession],
    category: &str,
    global_k_err: f64,
    n_min: usize,
) -> (f64, f64) {
    let ratios: Vec<f64> = sessions
        .iter()
        .filter(|s| s.category == category && s.planned_minutes > 0.0)
        .map(|s| s.actual_minutes / s.planned_minutes)
        .collect();

    let n_cat = ratios.len();
    if n_cat == 0 {
        return (global_k_err, 0.2);
    }

    let k_err = ratios.iter().sum::<f64>() / n_cat as f64;
    let k_hat = if n_cat < n_min {
        (n_cat as f64 * k_err + n_min as f64 * global_k_err) / (n_cat + n_min) as f64
    } else {
        k_err
    };

    let denom = (n_cat.saturating_sub(1)).max(1) as f64;
    let variance = ratios.iter().map(|r| (r - k_err).powi(2)).sum::<f64>() / denom;
    (k_hat, variance.sqrt())
}

pub fn cosine_similarity(a: &[f64], b: &[f64]) -> f64 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let norm_b = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }
    (dot / (norm_a * norm_b)).clamp(0.0, 1.0)
}

/// Семантична узгодженість S_sem(τ_i) з цілями та soul.md.
pub fn compute_semantic_score(
    task_vec: &[f64],
    goals: &[GoalItem],
    soul_vec: &[f64],
    eta: f64,
    fallback: f64,
) -> f64 {
    if task_vec.is_empty() {
        return fallback.clamp(0.0, 1.0);
    }
    let max_goal_sim = goals
        .iter()
        .map(|g| g.priority_w * cosine_similarity(task_vec, &g.embedding))
        .fold(0.0_f64, f64::max);
    let soul_sim = cosine_similarity(task_vec, soul_vec);
    (eta * max_goal_sim + (1.0 - eta) * soul_sim).clamp(0.0, 1.0)
}

/// Сигмоїдальна функція терміновості U(τ_i) ∈ (0; 1).
pub fn compute_urgency(
    deadline_ts: Option<i64>,
    now_ts: i64,
    t_adj_minutes: f64,
    kappa: f64,
    theta: f64,
    dt_norm: f64,
) -> f64 {
    let Some(deadline) = deadline_ts else {
        return 0.35;
    };
    let minutes_until_deadline = (deadline - now_ts) as f64 / 60.0;
    let slack = minutes_until_deadline - t_adj_minutes;
    let denom = t_adj_minutes.max(dt_norm).max(1.0);
    let exponent = kappa * ((slack / denom) - theta);
    1.0 / (1.0 + exponent.exp())
}

/// Функція фінансової здійсненності F_fin(τ_i) ∈ [0; 1].
pub fn compute_financial_feasibility(cost: f64, budget_avail: f64) -> f64 {
    if cost <= 0.0 {
        1.0
    } else if budget_avail > 0.0 && cost <= budget_avail {
        1.0 - 0.5 * (cost / budget_avail)
    } else {
        0.0
    }
}

/// Стадія 1: багатокритеріальна фільтрація та есенціалістичне відсікання у Backlog.
pub fn score_and_cull(
    tasks: Vec<TaskItem>,
    goals: &[GoalItem],
    soul_vec: &[f64],
    sessions: &[PomodoroSession],
    budgets: &HashMap<String, f64>,
    graph: &KnowledgeGraph,
    now_ts: i64,
    cfg: &FilterConfig,
) -> Vec<ScoredTask> {
    let mut results: Vec<ScoredTask> = tasks
        .into_par_iter()
        .map(|mut task| {
            let (k_hat_err, sigma_err) =
                compute_pomodoro_stats(sessions, &task.category, cfg.global_k_err, cfg.n_min_pomodoro);
            let t_adj = (task.planned_minutes as f64 * k_hat_err).max(5.0);
            let adjusted_minutes = t_adj.round() as u32;

            let s_sem = compute_semantic_score(
                &task.embedding,
                goals,
                soul_vec,
                cfg.eta_goal_balance,
                task.semantic_score,
            );
            let urgency_u = compute_urgency(
                task.deadline_ts,
                now_ts,
                t_adj,
                cfg.kappa_urgency_slope,
                cfg.theta_slack_threshold,
                cfg.dt_norm_minutes,
            );
            let budget_avail = budgets.get(&task.category).copied().unwrap_or(0.0);
            let financial_f = compute_financial_feasibility(task.cost, budget_avail);
            let dependency_p = graph.blocking_score(&task.id, cfg.d_max_dependencies);
            let stability = 1.0 / (1.0 + sigma_err);

            let total_w = financial_f
                * (cfg.alpha_urgency * urgency_u
                    + cfg.beta_semantic * s_sem
                    + cfg.gamma_stability * stability
                    + cfg.delta_dependency * dependency_p);

            task.adjusted_minutes = adjusted_minutes;
            task.semantic_score = s_sem;
            task.financial_ok = financial_f > 0.0;
            task.weight_w = total_w;

            if total_w < cfg.w_min {
                task.status = TaskStatus::Backlog;
                task.culling_reason = Some(if financial_f == 0.0 {
                    "Перевищено доступний бюджет категорії".to_string()
                } else {
                    format!("Інтегральна вага W={total_w:.2} нижче порога {:.2}", cfg.w_min)
                });
            } else {
                task.culling_reason = None;
            }

            ScoredTask {
                task,
                breakdown: WeightBreakdown {
                    k_hat_err,
                    sigma_err,
                    adjusted_minutes,
                    urgency_u,
                    semantic_s: s_sem,
                    stability,
                    dependency_p,
                    financial_f,
                    total_w,
                },
            }
        })
        .collect();

    results.sort_by(|a, b| b.breakdown.total_w.total_cmp(&a.breakdown.total_w));
    results
}
