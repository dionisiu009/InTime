use std::collections::HashMap;

use crate::domain::{ScheduleSlot, SlotType, TaskStatus, UserProfile};
use crate::graph::KnowledgeGraph;
use crate::scheduler::filter::ScoredTask;

const QUANTS_PER_DAY: usize = 288; // Дискретність 5 хвилин
const MIN_USEFUL_GAP_MINUTES: u16 = 20;

#[derive(Debug, Clone)]
pub struct CspWeights {
    pub omega_energy_priority: f64,
    pub omega_cog_mismatch: f64,
    pub omega_fragmentation: f64,
    pub omega_overdue: f64,
}

impl Default for CspWeights {
    fn default() -> Self {
        Self {
            omega_energy_priority: 1.0,
            omega_cog_mismatch: 1.2,
            omega_fragmentation: 0.4,
            omega_overdue: 1.5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScheduleMetrics {
    pub hard_conflicts: u32,
    pub fragmentation_index: f64,
    pub energy_alignment_index: f64,
}

#[derive(Debug, Clone)]
pub struct ScheduleResult {
    pub slots: Vec<ScheduleSlot>,
    pub unscheduled_task_ids: Vec<String>,
    pub metrics: ScheduleMetrics,
}

/// Стадія 2: інтервальний CSP-розв'язувач з урахуванням жорстких слотів,
/// залежностей petgraph, хронотипу E_circ(t), буферів та розбиття довгих завдань.
pub fn solve_daily_schedule(
    scored_tasks: &[ScoredTask],
    hard_slots: &[ScheduleSlot],
    graph: &KnowledgeGraph,
    profile: &UserProfile,
    day_start_ts: i64,
    weights: &CspWeights,
) -> ScheduleResult {
    let mut occupied = [false; QUANTS_PER_DAY];
    let mut result = hard_slots.to_vec();

    for slot in hard_slots {
        mark_occupied(&mut occupied, slot.start_minute, slot.end_minute);
    }

    let mut task_end_minutes: HashMap<String, u16> = HashMap::new();
    let mut unscheduled_task_ids = Vec::new();
    let mut energy_diffs = Vec::new();

    let ordered = topological_priority_order(scored_tasks, graph);

    for item in ordered {
        let task = &item.task;
        if task.status == TaskStatus::Backlog {
            continue;
        }

        let earliest_start = graph
            .blockers_of(&task.id)
            .iter()
            .filter_map(|pred| task_end_minutes.get(pred).copied())
            .max()
            .unwrap_or(0);

        let buffer_min = ((task.planned_minutes as f64) * item.breakdown.sigma_err.min(0.5))
            .round()
            .clamp(5.0, 30.0) as u16;

        let chunks = split_duration(
            task.adjusted_minutes,
            profile.max_continuous_minutes,
            task.splittable,
        );

        let mut cursor_min = earliest_start;
        let mut last_end = earliest_start;
        let mut placed_all = true;

        for (part_idx, chunk_min) in chunks.iter().enumerate() {
            let chunk_buf = if part_idx + 1 == chunks.len() { buffer_min } else { 5 };
            let total_need = (*chunk_min as u16).saturating_add(chunk_buf);
            let quants_need = ((total_need + 4) / 5) as usize;

            let best_start_q = find_best_slot(
                &occupied,
                (cursor_min / 5) as usize,
                quants_need,
                item,
                profile,
                day_start_ts,
                weights,
            );

            if let Some(start_q) = best_start_q {
                let start_min = (start_q * 5) as u16;
                let work_end = start_min + (*chunk_min as u16);
                let total_end = ((start_q + quants_need) * 5).min(1440) as u16;

                mark_occupied(&mut occupied, start_min, total_end);

                let mean_e = profile.mean_energy(start_min, work_end);
                energy_diffs.push((mean_e - task.cognitive_load).abs());

                let title = if chunks.len() > 1 {
                    format!("{} (ч. {}/{})", task.title, part_idx + 1, chunks.len())
                } else {
                    task.title.clone()
                };

                result.push(ScheduleSlot {
                    id: uuid::Uuid::now_v7().to_string(),
                    start_minute: start_min,
                    end_minute: work_end,
                    slot_type: SlotType::Task,
                    ref_id: Some(task.id.clone()),
                    title,
                    is_hard: false,
                    buffer_after_minutes: total_end.saturating_sub(work_end),
                });

                cursor_min = total_end;
                last_end = total_end;
            } else {
                placed_all = false;
                break;
            }
        }

        if placed_all {
            task_end_minutes.insert(task.id.clone(), last_end);
        } else {
            unscheduled_task_ids.push(task.id.clone());
        }
    }

    result.sort_by_key(|s| s.start_minute);
    let metrics = evaluate_metrics(&result, &occupied, &energy_diffs);

    ScheduleResult {
        slots: result,
        unscheduled_task_ids,
        metrics,
    }
}

fn mark_occupied(occupied: &mut [bool; QUANTS_PER_DAY], start_min: u16, end_min: u16) {
    let start_q = (start_min / 5) as usize;
    let end_q = ((end_min + 4) / 5) as usize;
    for q in start_q..end_q.min(QUANTS_PER_DAY) {
        occupied[q] = true;
    }
}

fn split_duration(adjusted_min: u32, max_continuous: u32, splittable: bool) -> Vec<u32> {
    if !splittable || adjusted_min <= max_continuous || max_continuous == 0 {
        return vec![adjusted_min.max(5)];
    }
    let mut chunks = Vec::new();
    let mut rem = adjusted_min;
    let chunk_size = (max_continuous / 25).max(1) * 25;
    while rem > 0 {
        let take = rem.min(chunk_size);
        chunks.push(take.max(5));
        rem = rem.saturating_sub(take);
    }
    chunks
}

fn topological_priority_order<'a>(
    scored: &'a [ScoredTask],
    graph: &KnowledgeGraph,
) -> Vec<&'a ScoredTask> {
    let mut remaining: Vec<&ScoredTask> = scored.iter().collect();
    let mut ordered = Vec::with_capacity(scored.len());
    let mut placed_ids: HashMap<String, bool> = HashMap::new();

    while !remaining.is_empty() {
        let pos = remaining.iter().position(|cand| {
            graph
                .blockers_of(&cand.task.id)
                .iter()
                .all(|pred| placed_ids.contains_key(pred) || !remaining.iter().any(|r| r.task.id == *pred))
        });
        let pick_idx = pos.unwrap_or(0);
        let picked = remaining.remove(pick_idx);
        placed_ids.insert(picked.task.id.clone(), true);
        ordered.push(picked);
    }
    ordered
}

fn find_best_slot(
    occupied: &[bool; QUANTS_PER_DAY],
    earliest_q: usize,
    quants_need: usize,
    item: &ScoredTask,
    profile: &UserProfile,
    day_start_ts: i64,
    weights: &CspWeights,
) -> Option<usize> {
    if quants_need == 0 || earliest_q + quants_need > QUANTS_PER_DAY {
        return None;
    }

    let mut best_q = None;
    let mut best_score = f64::NEG_INFINITY;

    for start_q in earliest_q..=(QUANTS_PER_DAY - quants_need) {
        if occupied[start_q..(start_q + quants_need)].iter().any(|&b| b) {
            continue;
        }
        let start_min = (start_q * 5) as u16;
        let end_min = ((start_q + quants_need) * 5) as u16;
        let mean_e = profile.mean_energy(start_min, end_min);
        let cog_mismatch = (mean_e - item.task.cognitive_load).abs();
        let frag_penalty = edge_dust_penalty(occupied, start_q, start_q + quants_need);

        let overdue_penalty = match item.task.deadline_ts {
            Some(dl) if day_start_ts + (end_min as i64 * 60) > dl => 1.0,
            _ => 0.0,
        };

        let score = weights.omega_energy_priority * item.breakdown.total_w * mean_e
            - weights.omega_cog_mismatch * cog_mismatch
            - weights.omega_fragmentation * frag_penalty
            - weights.omega_overdue * overdue_penalty;

        if score > best_score {
            best_score = score;
            best_q = Some(start_q);
        }
    }
    best_q
}

fn edge_dust_penalty(occupied: &[bool; QUANTS_PER_DAY], start_q: usize, end_q: usize) -> f64 {
    let mut penalty = 0.0;
    let mut left_gap = 0usize;
    let mut idx = start_q;
    while idx > 0 && !occupied[idx - 1] {
        left_gap += 1;
        idx -= 1;
    }
    if left_gap > 0 && (left_gap * 5) < MIN_USEFUL_GAP_MINUTES as usize {
        penalty += 0.5;
    }

    let mut right_gap = 0usize;
    let mut r = end_q;
    while r < QUANTS_PER_DAY && !occupied[r] {
        right_gap += 1;
        r += 1;
    }
    if right_gap > 0 && (right_gap * 5) < MIN_USEFUL_GAP_MINUTES as usize {
        penalty += 0.5;
    }
    penalty
}

pub fn evaluate_metrics(
    slots: &[ScheduleSlot],
    occupied: &[bool; QUANTS_PER_DAY],
    energy_diffs: &[f64],
) -> ScheduleMetrics {
    let mut hard_conflicts = 0u32;
    for i in 0..slots.len() {
        for j in (i + 1)..slots.len() {
            if slots[i].end_minute > slots[j].start_minute && slots[j].end_minute > slots[i].start_minute {
                hard_conflicts += 1;
            }
        }
    }

    let mut total_free_min = 0u32;
    let mut dust_free_min = 0u32;
    let mut run = 0u16;
    for &busy in occupied {
        if !busy {
            run += 5;
        } else if run > 0 {
            total_free_min += run as u32;
            if run < MIN_USEFUL_GAP_MINUTES {
                dust_free_min += run as u32;
            }
            run = 0;
        }
    }
    if run > 0 {
        total_free_min += run as u32;
        if run < MIN_USEFUL_GAP_MINUTES {
            dust_free_min += run as u32;
        }
    }

    let fragmentation_index = if total_free_min == 0 {
        0.0
    } else {
        dust_free_min as f64 / total_free_min as f64
    };

    let energy_alignment_index = if energy_diffs.is_empty() {
        1.0
    } else {
        1.0 - (energy_diffs.iter().sum::<f64>() / energy_diffs.len() as f64)
    };

    ScheduleMetrics {
        hard_conflicts,
        fragmentation_index,
        energy_alignment_index: energy_alignment_index.clamp(0.0, 1.0),
    }
}
