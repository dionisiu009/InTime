pub mod commands;
pub mod domain;
pub mod graph;
pub mod privacy;
pub mod scheduler;
pub mod storage;

use std::sync::{Arc, RwLock};
use graph::knowledge::KnowledgeGraph;

pub struct AppState {
    pub graph: Arc<RwLock<KnowledgeGraph>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = AppState {
        graph: Arc::new(RwLock::new(KnowledgeGraph::new())),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::tasks::list_tasks,
            commands::tasks::create_task,
            commands::schedule::generate_daily_schedule,
            commands::schedule::replan_on_drift,
        ])
        .run(tauri::generate_context!())
        .expect("Помилка запуску клієнта Tauri InTime");
}
