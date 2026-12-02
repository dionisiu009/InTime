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
    pub cognitive_load: f64,
    pub cost: f64,
    pub status: TaskStatus,
    pub weight_w: f64,
    pub semantic_score: f64,
    pub financial_ok: bool,
    #[serde(default)]
    pub embedding: Vec<f64>,
    #[serde(default)]
    pub splittable: bool,
    #[serde(default)]
    pub culling_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightBreakdown {
    pub k_hat_err: f64,
    pub sigma_err: f64,
    pub adjusted_minutes: u32,
    pub urgency_u: f64,
    pub semantic_s: f64,
    pub stability: f64,
    pub dependency_p: f64,
    pub financial_f: f64,
    pub total_w: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalItem {
    pub id: String,
    pub title: String,
    pub priority_w: f64,
    pub embedding: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PomodoroSession {
    pub id: String,
    pub task_id: String,
    pub category: String,
    pub planned_minutes: f64,
    pub actual_minutes: f64,
    pub interruptions: u32,
    pub ended_at: i64,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    /// Погодинний циркадний профіль енергії E_circ(t) ∈ [0; 1] (24 значення).
    pub hourly_energy: [f64; 24],
    pub w_min: f64,
    pub global_k_err: f64,
    pub max_continuous_minutes: u32,
}

impl Default for UserProfile {
    fn default() -> Self {
        Self {
            hourly_energy: [
                0.15, 0.10, 0.10, 0.10, 0.10, 0.20,
                0.45, 0.65, 0.85, 0.95, 0.95, 0.90,
                0.75, 0.55, 0.50, 0.65, 0.75, 0.80,
                0.70, 0.60, 0.45, 0.35, 0.25, 0.15,
            ],
            w_min: 0.35,
            global_k_err: 1.15,
            max_continuous_minutes: 90,
        }
    }
}

impl UserProfile {
    pub fn mean_energy(&self, start_minute: u16, end_minute: u16) -> f64 {
        if end_minute <= start_minute {
            return 0.0;
        }
        let mut sum = 0.0;
        let mut count = 0u32;
        for m in start_minute..end_minute.min(1440) {
            let hour = (m / 60) as usize;
            sum += self.hourly_energy[hour.min(23)];
            count += 1;
        }
        if count == 0 { 0.0 } else { sum / count as f64 }
    }
}
