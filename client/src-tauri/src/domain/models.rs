use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TaskStatus {
    Active,
    Backlog,
    Scheduled,
    Completed,
    Overdue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    pub category: String,
    pub planned_minutes: u32,
    pub adjusted_minutes: u32,
    pub deadline_ts: Option<i64>,
    pub cognitive_load: f32,
    pub cost: f64,
    pub status: TaskStatus,
    pub weight_w: f64,
    pub semantic_score: f64,
    pub financial_ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SlotType {
    FixedEvent,
    Habit,
    Task,
    Buffer,
    Rest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSlot {
    pub id: String,
    pub start_minute: u16,
    pub end_minute: u16,
    pub slot_type: SlotType,
    pub ref_id: Option<String>,
    pub title: String,
    pub is_hard: bool,
    pub buffer_after_minutes: u16,
}
