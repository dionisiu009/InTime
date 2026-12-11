use intime_core::{EnergyKind, TaskStatus};

use crate::graph::KnowledgeGraph;
use crate::scheduler::energy::calculate_energy_delta;

#[derive(Debug, Clone, PartialEq)]
pub struct TaskCashflow {
    pub account_id: String,
    pub amount: f64,
}

#[derive(Debug, Clone)]
pub struct SchedulableTask {
    pub id: String,
    pub title: String,
    pub priority: u8,
    pub status: TaskStatus,
    pub deadline_ts: Option<i64>,
    pub is_all_day: bool,
    pub has_fixed_time: bool,
    pub scheduled_start_ts: Option<i64>,
    pub scheduled_end_ts: Option<i64>,
    pub duration_min: Option<u32>,
    pub energy_kind: EnergyKind,
    pub energy_value: Option<i32>,
    pub project_id: Option<String>,
    pub tag_ids: Vec<String>,
    pub linked_expenses: Vec<TaskCashflow>,
    pub linked_incomes: Vec<TaskCashflow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterBucket {
    AllDay,
    FixedToday,
    CspCandidate,
    Unscheduled,
}

/// 6 Date-Color Echelons from Section 9.3 & 3.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DateTier {
    Overdue = 1,
    Today = 2,
    Within7Days = 3,
    Within30Days = 4,
    Within360Days = 5,
    BeyondOrNone = 6,
}

impl DateTier {
    pub fn base_weight(&self) -> f64 {
        match self {
            Self::Overdue => 1000.0,
            Self::Today => 700.0,
            Self::Within7Days => 400.0,
            Self::Within30Days => 250.0,
            Self::Within360Days => 120.0,
            Self::BeyondOrNone => 50.0,
        }
    }

    pub fn is_high_echelon(&self) -> bool {
        matches!(self, Self::Overdue | Self::Today)
    }
}

#[derive(Debug, Clone)]
pub struct ScoredCandidate {
    pub task: SchedulableTask,
    pub duration_min: u32,
    pub buffer_min: u16,
    pub energy_magnitude: i32,
    pub energy_delta: i32,
    pub tier: DateTier,
    pub score: f64,
}

#[derive(Debug, Clone)]
pub struct FixedObstacle {
    pub task_id: String,
    pub title: String,
    pub start_minute: u16,
    pub end_minute: u16,
    pub energy_kind: EnergyKind,
    pub energy_delta: i32,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PartitionedTasks {
    pub fixed_today: Vec<FixedObstacle>,
    pub candidates: Vec<ScoredCandidate>,
    pub ignored_all_day: usize,
    pub ignored_unplanned: usize,
}

pub fn classify_bucket(
    task: &SchedulableTask,
    day_start_ts: i64,
    day_end_ts: i64,
) -> Option<FilterBucket> {
    if task.status == TaskStatus::WontDo {
        return None;
    }
    if task.is_all_day {
        return Some(FilterBucket::AllDay);
    }
    // Tasks already placed on today's timeline (regardless of has_fixed_time or Done) stay fixed in place.
    if let Some(start_ts) = task.scheduled_start_ts {
        if start_ts >= day_start_ts && start_ts < day_end_ts {
            return Some(FilterBucket::FixedToday);
        }
        if task.status == TaskStatus::Done {
            return None;
        }
        if start_ts >= day_end_ts {
            return Some(FilterBucket::Unscheduled);
        }
        // Overdue task with an older scheduled time from a previous day can be rescheduled onto today.
        return Some(FilterBucket::CspCandidate);
    }
    if task.status == TaskStatus::Done {
        return None;
    }
    if task.has_fixed_time {
        if task.deadline_ts.map_or(false, |dl| dl < day_start_ts) {
            return Some(FilterBucket::CspCandidate);
        }
        // Fixed time on a different day is not scheduled into today's soft slots.
        return Some(FilterBucket::Unscheduled);
    }
    if task.duration_min.is_some()
        || task.energy_kind != EnergyKind::Neutral
        || task.deadline_ts.is_some()
    {
        return Some(FilterBucket::CspCandidate);
    }
    Some(FilterBucket::Unscheduled)
}

pub fn classify_date_tier(
    deadline_ts: Option<i64>,
    now_ts: i64,
    day_end_ts: i64,
) -> DateTier {
    let Some(dl) = deadline_ts else {
        return DateTier::BeyondOrNone;
    };
    if dl < now_ts {
        return DateTier::Overdue;
    }
    if dl < day_end_ts {
        return DateTier::Today;
    }
    let delta_days = (dl - now_ts) / 86_400;
    if delta_days <= 7 {
        DateTier::Within7Days
    } else if delta_days <= 30 {
        DateTier::Within30Days
    } else if delta_days <= 360 {
        DateTier::Within360Days
    } else {
        DateTier::BeyondOrNone
    }
}

pub fn priority_weight(priority: u8) -> f64 {
    match priority {
        1 => 30.0,
        2 => 70.0,
        3 => 120.0,
        _ => 0.0,
    }
}

pub fn partition_and_score(
    tasks: &[SchedulableTask],
    graph: &KnowledgeGraph,
    day_start_ts: i64,
    now_ts: i64,
    k_hat_err: f64,
    sigma_err: f64,
) -> PartitionedTasks {
    let day_end_ts = day_start_ts + 86_400;
    let mut fixed_today = Vec::new();
    let mut candidates = Vec::new();
    let mut ignored_all_day = 0usize;
    let mut ignored_unplanned = 0usize;

    for task in tasks {
        let Some(bucket) = classify_bucket(task, day_start_ts, day_end_ts) else {
            continue;
        };
        match bucket {
            FilterBucket::AllDay => {
                ignored_all_day += 1;
            }
            FilterBucket::Unscheduled => {
                ignored_unplanned += 1;
            }
            FilterBucket::FixedToday => {
                let start_ts = task.scheduled_start_ts.unwrap_or(day_start_ts);
                let end_ts = task
                    .scheduled_end_ts
                    .unwrap_or_else(|| start_ts + (task.duration_min.unwrap_or(30) as i64) * 60);
                let start_min = (((start_ts - day_start_ts).max(0)) / 60).min(1435) as u16;
                let end_min = (((end_ts - day_start_ts).max(5)) / 60)
                    .min(1440)
                    .max(start_min as i64 + 5) as u16;
                let dur = (end_min - start_min) as u32;
                let delta_e = task
                    .energy_value
                    .unwrap_or_else(|| calculate_energy_delta(dur, task.energy_kind).1);
                fixed_today.push(FixedObstacle {
                    task_id: task.id.clone(),
                    title: task.title.clone(),
                    start_minute: (start_min / 5) * 5,
                    end_minute: ((end_min + 4) / 5) * 5,
                    energy_kind: task.energy_kind,
                    energy_delta: delta_e,
                    project_id: task.project_id.clone(),
                });
            }
            FilterBucket::CspCandidate => {
                let base_dur = task.duration_min.unwrap_or(30).max(5);
                // Apply Pomodoro K_err scaling if we have a custom duration; default 30m stays clean if untouched
                let (adj_dur, buf_min) = if task.duration_min.is_some() {
                    let scaled = ((base_dur as f64) * k_hat_err).round() as u32;
                    let rounded = ((scaled.max(5) + 4) / 5) * 5;
                    let raw_buf = ((base_dur as f64) * sigma_err.min(0.5)).round() as u16;
                    let buf = if raw_buf == 0 {
                        0
                    } else {
                        ((raw_buf + 4) / 5) * 5
                    };
                    (rounded, buf)
                } else {
                    (30, 0)
                };

                let (mag_e, delta_e) = if adj_dur == base_dur {
                    if let Some(stored_e) = task.energy_value {
                        (stored_e.abs(), stored_e)
                    } else {
                        calculate_energy_delta(adj_dur, task.energy_kind)
                    }
                } else {
                    calculate_energy_delta(adj_dur, task.energy_kind)
                };
                let effective_dl = match (task.deadline_ts, task.scheduled_start_ts) {
                    (Some(dl), Some(st)) if st < day_start_ts => Some(dl.min(st)),
                    _ => task.deadline_ts.or(task.scheduled_start_ts),
                };
                let tier = classify_date_tier(effective_dl, now_ts, day_end_ts);
                let b_tier = tier.base_weight();
                let p_prio = priority_weight(task.priority);
                let bonus_blocks = graph.blocking_score(&task.id, 3.0) * 60.0;
                let bonus_days = match (tier, effective_dl) {
                    (DateTier::Overdue, Some(dl)) => {
                        let overdue_hours = ((now_ts - dl).max(0) as f64) / 3600.0;
                        overdue_hours.min(100.0) * 1.5
                    }
                    (DateTier::Today, Some(dl)) => {
                        let rem_hours = ((dl - now_ts).max(0) as f64) / 3600.0;
                        (24.0 - rem_hours.min(24.0)) * 1.2
                    }
                    (DateTier::Within7Days, Some(dl)) => {
                        let rem_days = ((dl - now_ts).max(0) as f64) / 86_400.0;
                        (7.0 - rem_days.min(7.0)) * 4.0
                    }
                    _ => 0.0,
                };
                let score = b_tier + p_prio + bonus_blocks + bonus_days;

                candidates.push(ScoredCandidate {
                    task: task.clone(),
                    duration_min: adj_dur,
                    buffer_min: buf_min,
                    energy_magnitude: mag_e,
                    energy_delta: delta_e,
                    tier,
                    score,
                });
            }
        }
    }

    // Sort by Score descending, tie-break by duration descending (MRV heuristic).
    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.duration_min.cmp(&a.duration_min))
    });

    PartitionedTasks {
        fixed_today,
        candidates,
        ignored_all_day,
        ignored_unplanned,
    }
}
