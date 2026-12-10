use intime_core::{ScheduleResultDto, ScheduleSlotDto};

use crate::graph::KnowledgeGraph;
use crate::scheduler::csp::{solve_daily_schedule, SchedulerConfig};
use crate::scheduler::scoring::SchedulableTask;

/// Reactive Pomodoro drift controller (Section 3.3 / 9):
/// Freezes past & hard slots, extends the active task's slot by `drift_minutes`,
/// and re-solves remaining soft tasks from the new end minute without shifting hard obstacles.
pub fn replan_remaining_day(
    active_task_id: &str,
    drift_minutes: u16,
    all_tasks: &[SchedulableTask],
    existing_slots: &[ScheduleSlotDto],
    graph: &KnowledgeGraph,
    config: &SchedulerConfig,
) -> ScheduleResultDto {
    let active_slot = existing_slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some(active_task_id) && !s.is_hard);

    let (frozen_end_minute, frozen_slots) = if let Some(active) = active_slot {
        let new_end = (active.end_minute + drift_minutes).min(1440);
        let mut frozen: Vec<ScheduleSlotDto> = existing_slots
            .iter()
            .filter(|s| s.is_hard || s.end_minute <= active.start_minute)
            .cloned()
            .map(|mut s| {
                s.is_hard = true;
                s
            })
            .collect();

        let mut extended = active.clone();
        extended.end_minute = new_end;
        extended.is_hard = true;
        frozen.push(extended);
        (new_end, frozen)
    } else {
        let new_floor = (config.start_from_minute + drift_minutes).min(1440);
        let frozen: Vec<ScheduleSlotDto> = existing_slots
            .iter()
            .filter(|s| s.is_hard)
            .cloned()
            .collect();
        (new_floor, frozen)
    };

    let frozen_task_ids: std::collections::HashSet<&str> = frozen_slots
        .iter()
        .filter_map(|s| s.ref_id.as_deref())
        .collect();

    let remaining_tasks: Vec<SchedulableTask> = all_tasks
        .iter()
        .filter(|t| t.id != active_task_id && !frozen_task_ids.contains(t.id.as_str()))
        .cloned()
        .collect();

    let mut next_config = config.clone();
    next_config.start_from_minute = frozen_end_minute;
    // Account for energy already reflected in frozen slots via solve_daily_schedule's external_hard_slots
    solve_daily_schedule(&remaining_tasks, &frozen_slots, graph, &next_config)
}
