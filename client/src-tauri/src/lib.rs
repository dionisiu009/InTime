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
        .register_uri_scheme_protocol("intime-file", |ctx, request| {
            let file_id = request.uri().path().trim_start_matches('/').to_string();
            let lookup = {
                let state = ctx.app_handle().state::<AppState>();
                let Ok(db) = state.db.lock() else {
                    return tauri::http::Response::builder()
                        .status(500)
                        .body(Vec::new())
                        .unwrap();
                };
                db.get_local_file_path(&file_id).ok()
            };
            let Some((path, ext)) = lookup else {
                return tauri::http::Response::builder()
                    .status(404)
                    .body(Vec::new())
                    .unwrap();
            };
            let Ok(bytes) = std::fs::read(&path) else {
                return tauri::http::Response::builder()
                    .status(404)
                    .body(Vec::new())
                    .unwrap();
            };
            let mime = match ext.to_ascii_lowercase().as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                "gif" => "image/gif",
                "svg" => "image/svg+xml",
                "bmp" => "image/bmp",
                "avif" => "image/avif",
                "pdf" => "application/pdf",
                _ => "application/octet-stream",
            };
            tauri::http::Response::builder()
                .status(200)
                .header("Content-Type", mime)
                .header("Access-Control-Allow-Origin", "*")
                .header("Cache-Control", "public, max-age=31536000")
                .body(bytes)
                .unwrap()
        })
        .setup(|app| {
            let base_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from(".intime_data"));
            let (space_mgr, storage) = SpaceManager::open_or_init(&base_dir, "default")
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
            let initial_graph = storage.load_knowledge_graph().unwrap_or_else(|_| KnowledgeGraph::new());

            app.manage(AppState {
                space: Mutex::new(space_mgr),
                db: Mutex::new(storage),
                graph: Arc::new(RwLock::new(initial_graph)),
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
            commands::objects::set_object_project,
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
            commands::objects::link_object_relation,
            commands::objects::unlink_object_relation,
            commands::objects::list_object_relations,
            commands::objects::list_all_object_relations,
            commands::objects::sync_object_mentions,
            commands::objects::upsert_object_embedding,
            commands::objects::upsert_object_embeddings_batch,
            commands::objects::list_embedded_hashes,
            commands::objects::list_semantic_edges,
            commands::objects::list_project_gravities,
            commands::objects::pin_semantic_edge,
            commands::objects::save_object_file,
            // Benchmarks
            commands::benchmarks::run_nfr_benchmarks,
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
            commands::budget::toggle_budget_pinned_project,
            commands::budget::toggle_budget_transaction_confirmed,
            commands::budget::list_project_transactions,
            commands::budget::update_budget_transaction,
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
