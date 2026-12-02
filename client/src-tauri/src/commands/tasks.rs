use serde::Deserialize;
use tauri::State;

use intime_scheduler::domain::{TaskItem, TaskStatus};
use crate::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskPayload {
    pub title: String,
    pub category: String,
    pub planned_minutes: u32,
    pub cognitive_load: f64,
    pub cost: f64,
    pub deadline_ts: Option<i64>,
}

#[tauri::command]
pub fn list_tasks(state: State<'_, AppState>) -> Result<Vec<TaskItem>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_tasks(&state.user_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_task(
    state: State<'_, AppState>,
    payload: CreateTaskPayload,
) -> Result<TaskItem, String> {
    let task = TaskItem {
        id: uuid::Uuid::now_v7().to_string(),
        title: payload.title,
        category: payload.category,
        planned_minutes: payload.planned_minutes,
        adjusted_minutes: payload.planned_minutes,
        deadline_ts: payload.deadline_ts,
        cognitive_load: payload.cognitive_load,
        cost: payload.cost,
        status: TaskStatus::Active,
        weight_w: 0.5,
        semantic_score: 0.5,
        financial_ok: true,
        embedding: Vec::new(),
        splittable: true,
        culling_reason: None,
    };

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.create_task(&state.user_id, &task).map_err(|e| e.to_string())?;
    Ok(task)
}
