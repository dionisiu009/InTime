use serde::Deserialize;
use crate::domain::models::{TaskItem, TaskStatus};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskPayload {
    pub title: String,
    pub category: String,
    pub planned_minutes: u32,
    pub cognitive_load: f32,
    pub cost: f64,
    pub deadline_ts: Option<i64>,
}

#[tauri::command]
pub fn list_tasks() -> Vec<TaskItem> {
    Vec::new()
}

#[tauri::command]
pub fn create_task(payload: CreateTaskPayload) -> TaskItem {
    TaskItem {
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
    }
}
