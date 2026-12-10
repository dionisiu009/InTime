pub mod commands;
pub mod space;

use std::sync::{Arc, Mutex, RwLock};

use intime_scheduler::graph::KnowledgeGraph;
use intime_scheduler::storage::LocalStorage;
use space::SpaceManager;
use tauri::Manager;

pub struct AppState {
    pub space: Mutex<SpaceManager>,
    pub db: Mutex<LocalStorage>,
    pub graph: Arc<RwLock<KnowledgeGraph>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let base_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from(".intime_data"));
            let (space_mgr, storage) = SpaceManager::open_or_init(&base_dir, "default")
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

            app.manage(AppState {
                space: Mutex::new(space_mgr),
                db: Mutex::new(storage),
                graph: Arc::new(RwLock::new(KnowledgeGraph::new())),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Space
            commands::space::get_space_settings,
            commands::space::update_space_settings,
            commands::space::reset_demo_space,
            // Projects
            commands::projects::list_projects,
            commands::projects::create_project,
            commands::projects::update_project,
            commands::projects::delete_project,
            commands::projects::create_project_from_selection,
            // Objects & M:N links / Comments
            commands::objects::list_objects,
            commands::objects::get_object_detail,
            commands::objects::create_object,
            commands::objects::update_object,
            commands::objects::update_task_status,
            commands::objects::toggle_habit_day,
            commands::objects::link_object_to_projects,
            commands::objects::list_object_projects,
            commands::objects::archive_object_links,
            commands::objects::trash_object_links,
            commands::objects::restore_object_link,
            commands::objects::delete_object_link_permanently,
            commands::objects::delete_object_from_device,
            commands::objects::list_archived_or_trashed,
            commands::objects::add_comment,
            commands::objects::list_comments,
            commands::objects::list_child_objects,
            // Meta: Tags, Collections, Pinned, Buffer, Search
            commands::meta::list_tags,
            commands::meta::create_tag,
            commands::meta::list_collections,
            commands::meta::list_pinned,
            commands::meta::list_tool_configs,
            commands::meta::update_tool_config,
            commands::meta::list_bottom_bar,
            commands::meta::reorder_pinned,
            commands::meta::swap_pinned_with_bottom_bar,
            commands::meta::set_bottom_bar_slot,
            commands::meta::pin_entity,
            commands::meta::unpin_entity,
            commands::meta::list_buffer,
            commands::meta::add_to_buffer,
            commands::meta::paste_from_buffer,
            commands::meta::remove_from_buffer,
            commands::meta::search_objects,
            // Budget (CoinKeeper)
            commands::budget::get_budget_overview,
            commands::budget::create_budget_node,
            commands::budget::update_budget_node,
            commands::budget::delete_budget_node,
            commands::budget::create_budget_transaction,
            commands::budget::list_node_transactions,
            // Energy CSP Scheduler & Pomodoro
            commands::schedule::get_daily_schedule,
            commands::schedule::generate_daily_schedule,
            commands::schedule::replan_on_drift,
            commands::schedule::record_pomodoro_session,
            commands::schedule::get_pomodoro_stats,
        ])
        .run(tauri::generate_context!())
        .expect("Failed to launch InTime Tauri client");
}
