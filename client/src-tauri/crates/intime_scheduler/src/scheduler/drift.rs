use crate::domain::{ScheduleSlot, UserProfile};
use crate::graph::KnowledgeGraph;
use crate::scheduler::csp::{solve_daily_schedule, CspWeights, ScheduleResult};
use crate::scheduler::filter::ScoredTask;

/// Реактивний контролер дрейфу тривалості активної сесії Pomodoro.
pub fn replan_remaining_day(
    active_slot_id: &str,
    drift_minutes: u16,
    remaining_tasks: &[ScoredTask],
    existing_slots: &[ScheduleSlot],
    graph: &KnowledgeGraph,
    profile: &UserProfile,
    day_start_ts: i64,
) -> ScheduleResult {
    if let Some(active) = existing_slots.iter().find(|s| s.id == active_slot_id) {
        if drift_minutes <= active.buffer_after_minutes {
            let mut updated = existing_slots.to_vec();
            if let Some(slot) = updated.iter_mut().find(|s| s.id == active_slot_id) {
                slot.end_minute = slot.end_minute.saturating_add(drift_minutes);
                slot.buffer_after_minutes = slot.buffer_after_minutes.saturating_sub(drift_minutes);
            }
            return ScheduleResult {
                slots: updated,
                unscheduled_task_ids: Vec::new(),
                metrics: crate::scheduler::csp::ScheduleMetrics {
                    hard_conflicts: 0,
                    fragmentation_index: 0.0,
                    energy_alignment_index: 1.0,
                },
            };
        }
    }

    let mut frozen = Vec::new();
    let mut cutoff = 0u16;
    for slot in existing_slots {
        if slot.id == active_slot_id {
            let mut extended = slot.clone();
            extended.end_minute = extended.end_minute.saturating_add(drift_minutes).min(1440);
            extended.buffer_after_minutes = 0;
            extended.is_hard = true;
            cutoff = extended.end_minute;
            frozen.push(extended);
        } else if slot.is_hard {
            frozen.push(slot.clone());
        }
    }

    for slot in existing_slots {
        if !slot.is_hard && slot.id != active_slot_id && slot.end_minute <= cutoff {
            let mut past = slot.clone();
            past.is_hard = true;
            frozen.push(past);
        }
    }

    solve_daily_schedule(
        remaining_tasks,
        &frozen,
        graph,
        profile,
        day_start_ts,
        &CspWeights::default(),
    )
}
