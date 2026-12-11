use intime_core::{
    AppError, AppErrorCode, PomodoroStatsDto, ScheduleResultDto, ScheduleSlotDto,
};
use intime_scheduler::scheduler::csp::{solve_daily_schedule, SchedulerConfig};
use intime_scheduler::scheduler::drift::replan_remaining_day;
use intime_scheduler::scheduler::energy::calibrate_k_err;
use intime_scheduler::storage::now_unix_ts;
use tauri::State;

use crate::AppState;

fn build_scheduler_config(
    state: &State<'_, AppState>,
    k_hat: f64,
    sigma: f64,
    now_minute: Option<u16>,
    day_start_ts: Option<i64>,
) -> Result<SchedulerConfig, AppError> {
    let space = state
        .space
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    let now = now_unix_ts();
    let day_start = day_start_ts.unwrap_or(now - (now % 86_400));
    let raw_min = now_minute.unwrap_or_else(|| (((now - day_start).clamp(0, 1435)) / 60) as u16);
    let snapped_now = (((raw_min.min(1435) + 4) / 5) * 5).min(1435);
    let mut cfg = SchedulerConfig::default();
    cfg.day_start_ts = day_start;
    cfg.now_ts = now;
    cfg.sleep_start_min = space.settings.sleep_start_min;
    cfg.sleep_end_min = space.settings.sleep_end_min;
    cfg.wake_buffer_min = 45;
    cfg.sleep_buffer_min = 45;
    cfg.start_from_minute = snapped_now.max(space.settings.sleep_end_min.saturating_add(cfg.wake_buffer_min));
    cfg.daily_energy_budget = space.settings.daily_energy_budget;
    cfg.global_k_err = k_hat;
    cfg.sigma_err = sigma;
    cfg.only_overdue_and_today = true;
    Ok(cfg)
}

#[tauri::command]
pub fn get_daily_schedule(state: State<'_, AppState>) -> Result<Vec<ScheduleSlotDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_schedule_slots()
}

#[tauri::command]
pub fn generate_daily_schedule(
    state: State<'_, AppState>,
    now_minute: Option<u16>,
    day_start_ts: Option<i64>,
) -> Result<ScheduleResultDto, AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;

    let loaded_graph = db.load_knowledge_graph()?;
    if let Ok(mut guard) = state.graph.write() {
        *guard = loaded_graph;
    }
    let graph = state
        .graph
        .read()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;

    let records = db.list_pomodoro_records()?;
    let (k_hat, sigma) = calibrate_k_err(&records, 1.15, 3.0);
    let tasks = db.list_schedulable_tasks()?;
    let mut cfg = build_scheduler_config(&state, k_hat, sigma, now_minute, day_start_ts)?;
    cfg.account_balances = db.get_account_balances()?;

    let res = solve_daily_schedule(&tasks, &[], &graph, &cfg);
    db.replace_schedule_slots(&res.slots)?;
    db.sync_schedule_to_tasks(&res.slots, cfg.day_start_ts)?;
    Ok(res)
}

#[tauri::command]
pub fn replan_on_drift(
    state: State<'_, AppState>,
    task_id: String,
    drift_minutes: u16,
    now_minute: Option<u16>,
    day_start_ts: Option<i64>,
) -> Result<ScheduleResultDto, AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;

    let loaded_graph = db.load_knowledge_graph()?;
    if let Ok(mut guard) = state.graph.write() {
        *guard = loaded_graph;
    }
    let graph = state
        .graph
        .read()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;

    let existing = db.list_schedule_slots()?;
    let records = db.list_pomodoro_records()?;
    let (k_hat, sigma) = calibrate_k_err(&records, 1.15, 3.0);
    let tasks = db.list_schedulable_tasks()?;
    let mut cfg = build_scheduler_config(&state, k_hat, sigma, now_minute, day_start_ts)?;
    cfg.account_balances = db.get_account_balances()?;

    let res = replan_remaining_day(&task_id, drift_minutes, &tasks, &existing, &graph, &cfg);
    db.replace_schedule_slots(&res.slots)?;
    db.sync_schedule_to_tasks(&res.slots, cfg.day_start_ts)?;
    Ok(res)
}

#[tauri::command]
pub fn record_pomodoro_session(
    state: State<'_, AppState>,
    task_object_id: Option<String>,
    t_planned: f64,
    t_actual: f64,
    interruptions: u32,
) -> Result<PomodoroStatsDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.record_pomodoro_session(task_object_id.as_deref(), t_planned, t_actual, interruptions)
}

#[tauri::command]
pub fn get_pomodoro_stats(state: State<'_, AppState>) -> Result<PomodoroStatsDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.get_pomodoro_stats()
}
