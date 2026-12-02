pub mod commands;

use std::sync::{Arc, Mutex, RwLock};
use intime_scheduler::domain::UserProfile;
use intime_scheduler::graph::KnowledgeGraph;
use intime_scheduler::storage::LocalStorage;

pub struct AppState {
    pub user_id: String,
    pub db: Mutex<LocalStorage>,
    pub graph: Arc<RwLock<KnowledgeGraph>>,
    pub profile: RwLock<UserProfile>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let storage = LocalStorage::open("intime_local.sqlite3")
        .expect("Не вдалося ініціалізувати локальну БД SQLite");

    let state = AppState {
        user_id: "local-default-user".to_string(),
        db: Mutex::new(storage),
        graph: Arc::new(RwLock::new(KnowledgeGraph::new())),
        profile: RwLock::new(UserProfile::default()),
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
