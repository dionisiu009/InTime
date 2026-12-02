use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

use intime_scheduler::domain::ScheduleSlot;
use intime_scheduler::scheduler::csp::{solve_daily_schedule, CspWeights};
use intime_scheduler::scheduler::drift::replan_remaining_day;
use intime_scheduler::scheduler::filter::{score_and_cull, FilterConfig};
use crate::AppState;

fn now_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[tauri::command]
pub fn generate_daily_schedule(state: State<'_, AppState>) -> Result<Vec<ScheduleSlot>, String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let graph = state.graph.read().map_err(|e| e.to_string())?;
    let profile = state.profile.read().map_err(|e| e.to_string())?;

    let tasks = db.list_tasks(&state.user_id).map_err(|e| e.to_string())?;
    let sessions = db.list_pomodoro_sessions().map_err(|e| e.to_string())?;
    let budgets = db.get_available_budgets(&state.user_id).map_err(|e| e.to_string())?;
    let existing_slots = db.list_schedule_slots(&state.user_id).map_err(|e| e.to_string())?;
    let hard_slots: Vec<ScheduleSlot> = existing_slots.into_iter().filter(|s| s.is_hard).collect();

    let now_ts = now_unix_ts();
    let scored = score_and_cull(
        tasks,
        &[],
        &[],
        &sessions,
        &budgets,
        &graph,
        now_ts,
        &FilterConfig::default(),
    );
    db.update_scored_tasks(&scored).map_err(|e| e.to_string())?;

    let result = solve_daily_schedule(
        &scored,
        &hard_slots,
        &graph,
        &profile,
        now_ts,
        &CspWeights::default(),
    );
    db.replace_schedule_slots(&state.user_id, &result.slots)
        .map_err(|e| e.to_string())?;

    Ok(result.slots)
}

#[tauri::command]
pub fn replan_on_drift(
    state: State<'_, AppState>,
    task_id: String,
    drift_minutes: u16,
) -> Result<Vec<ScheduleSlot>, String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let graph = state.graph.read().map_err(|e| e.to_string())?;
    let profile = state.profile.read().map_err(|e| e.to_string())?;

    let existing = db.list_schedule_slots(&state.user_id).map_err(|e| e.to_string())?;
    let active_slot_id = existing
        .iter()
        .find(|s| s.ref_id.as_deref() == Some(task_id.as_str()))
        .map(|s| s.id.clone())
        .unwrap_or_default();

    let tasks = db.list_tasks(&state.user_id).map_err(|e| e.to_string())?;
    let sessions = db.list_pomodoro_sessions().map_err(|e| e.to_string())?;
    let budgets = db.get_available_budgets(&state.user_id).map_err(|e| e.to_string())?;

    let now_ts = now_unix_ts();
    let remaining_tasks = score_and_cull(
        tasks.into_iter().filter(|t| t.id != task_id).collect(),
        &[],
        &[],
        &sessions,
        &budgets,
        &graph,
        now_ts,
        &FilterConfig::default(),
    );

    let res = replan_remaining_day(
        &active_slot_id,
        drift_minutes,
        &remaining_tasks,
        &existing,
        &graph,
        &profile,
        now_ts,
    );
    db.replace_schedule_slots(&state.user_id, &res.slots)
        .map_err(|e| e.to_string())?;
    Ok(res.slots)
}
