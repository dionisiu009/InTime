use crate::domain::models::ScheduleSlot;
use crate::scheduler::drift::replan_remaining_day;

#[tauri::command]
pub fn generate_daily_schedule() -> Vec<ScheduleSlot> {
    Vec::new()
}

#[tauri::command]
pub fn replan_on_drift(task_id: String, drift_minutes: u16) -> Vec<ScheduleSlot> {
    let _ = task_id;
    replan_remaining_day(540, drift_minutes, &[], &[])
}
