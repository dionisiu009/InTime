use crate::domain::models::{ScheduleSlot, TaskItem};
use crate::scheduler::csp::solve_daily_schedule;

/// Реактивний контролер дрейфу тривалості активної сесії Pomodoro.
pub fn replan_remaining_day(
    current_minute: u16,
    drift_minutes: u16,
    tasks: &[TaskItem],
    existing_slots: &[ScheduleSlot],
) -> Vec<ScheduleSlot> {
    let cutoff = current_minute.saturating_add(drift_minutes);
    let frozen_or_hard: Vec<ScheduleSlot> = existing_slots
        .iter()
        .filter(|s| s.is_hard || s.end_minute <= cutoff)
        .cloned()
        .collect();

    solve_daily_schedule(tasks, &frozen_or_hard)
}
