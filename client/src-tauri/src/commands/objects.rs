use intime_core::{
    AppError, AppErrorCode, CommentDto, EmbeddingUpsertDto, LinkStatus, ObjectCardDto,
    ObjectRelationEdgeDto, ObjectRelationsDto, ProjectGravityDto, ProjectLinkEntry,
    SemanticEdgeDto, TaskStatus, TrashedOrArchivedEntry,
};
use intime_scheduler::storage::objects::{
    CreateObjectInput, ObjectQueryFilter, UpdateObjectInput,
};
use tauri::{AppHandle, Manager, State};

use crate::AppState;

#[tauri::command]
pub fn list_objects(
    state: State<'_, AppState>,
    filter: Option<ObjectQueryFilter>,
) -> Result<Vec<ObjectCardDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_objects(&filter.unwrap_or_default())
}

#[tauri::command]
pub fn get_object_detail(
    state: State<'_, AppState>,
    id: String,
) -> Result<ObjectCardDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.hydrate_object(&id)
}

#[tauri::command]
pub fn create_object(
    state: State<'_, AppState>,
    input: CreateObjectInput,
) -> Result<ObjectCardDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.create_object(input)
}

#[tauri::command]
pub fn update_object(
    state: State<'_, AppState>,
    input: UpdateObjectInput,
) -> Result<ObjectCardDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.update_object(input)
}

#[tauri::command]
pub fn update_task_status(
    state: State<'_, AppState>,
    object_id: String,
    status: TaskStatus,
) -> Result<ObjectCardDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.update_task_status(&object_id, status)
}

#[tauri::command]
pub fn toggle_habit_day(
    state: State<'_, AppState>,
    object_id: String,
    day_index: usize,
) -> Result<ObjectCardDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.toggle_habit_day(&object_id, day_index)
}

#[tauri::command]
pub fn link_object_to_projects(
    state: State<'_, AppState>,
    object_id: String,
    project_ids: Vec<String>,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.link_object_to_projects(&object_id, &project_ids)
}

#[tauri::command]
pub fn set_object_project(
    state: State<'_, AppState>,
    object_id: String,
    project_id: Option<String>,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.set_object_project(&object_id, project_id.as_deref())
}

#[tauri::command]
pub fn list_object_projects(
    state: State<'_, AppState>,
    object_id: String,
) -> Result<Vec<ProjectLinkEntry>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_object_projects(&object_id)
}

#[tauri::command]
pub fn archive_object_links(
    state: State<'_, AppState>,
    object_id: String,
    project_ids: Vec<String>,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.archive_object_links(&object_id, &project_ids)
}

#[tauri::command]
pub fn trash_object_links(
    state: State<'_, AppState>,
    object_id: String,
    project_ids: Vec<String>,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.trash_object_links(&object_id, &project_ids)
}

#[tauri::command]
pub fn restore_object_link(
    state: State<'_, AppState>,
    object_id: String,
    project_id: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.restore_object_link(&object_id, &project_id)
}

#[tauri::command]
pub fn delete_object_link_permanently(
    state: State<'_, AppState>,
    object_id: String,
    project_id: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.delete_object_link_permanently(&object_id, &project_id)
}

#[tauri::command]
pub fn delete_object_from_device(
    state: State<'_, AppState>,
    object_id: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.delete_object_from_device(&object_id)
}

#[tauri::command]
pub fn list_archived_or_trashed(
    state: State<'_, AppState>,
    status: LinkStatus,
) -> Result<Vec<TrashedOrArchivedEntry>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_archived_or_trashed(status)
}

#[tauri::command]
pub fn add_comment(
    state: State<'_, AppState>,
    object_id: String,
    body: String,
) -> Result<CommentDto, AppError> {
    let author = {
        let space = state
            .space
            .lock()
            .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
        space.settings.profile_nickname.clone()
    };
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.add_comment(&object_id, &author, &body)
}

#[tauri::command]
pub fn list_comments(
    state: State<'_, AppState>,
    object_id: String,
) -> Result<Vec<CommentDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_comments(&object_id)
}

#[tauri::command]
pub fn list_child_objects(
    state: State<'_, AppState>,
    parent_object_id: String,
) -> Result<Vec<ObjectCardDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_child_objects(&parent_object_id)
}

#[tauri::command]
pub fn link_object_relation(
    state: State<'_, AppState>,
    parent_id: String,
    child_id: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.link_object_relation(&parent_id, &child_id)
}

#[tauri::command]
pub fn unlink_object_relation(
    state: State<'_, AppState>,
    parent_id: String,
    child_id: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.unlink_object_relation(&parent_id, &child_id)
}

#[tauri::command]
pub fn list_object_relations(
    state: State<'_, AppState>,
    object_id: String,
) -> Result<ObjectRelationsDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_object_relations(&object_id)
}

#[tauri::command]
pub fn list_all_object_relations(
    state: State<'_, AppState>,
) -> Result<Vec<ObjectRelationEdgeDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_all_object_relations()
}

#[tauri::command]
pub fn sync_object_mentions(
    state: State<'_, AppState>,
    source_id: String,
    target_ids: Vec<String>,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.sync_object_mentions(&source_id, &target_ids)
}

#[tauri::command]
pub fn upsert_object_embedding(
    state: State<'_, AppState>,
    object_id: String,
    model: String,
    vector: Vec<f64>,
    content_hash: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.upsert_object_embedding(&object_id, &model, &vector, &content_hash)
}

#[tauri::command]
pub fn upsert_object_embeddings_batch(
    state: State<'_, AppState>,
    items: Vec<EmbeddingUpsertDto>,
) -> Result<usize, AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.upsert_object_embeddings_batch(&items)
}

#[tauri::command]
pub fn list_embedded_hashes(
    state: State<'_, AppState>,
) -> Result<std::collections::HashMap<String, (String, String)>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_embedded_hashes()
}

#[tauri::command]
pub fn list_semantic_edges(
    state: State<'_, AppState>,
    min_similarity: f64,
) -> Result<Vec<SemanticEdgeDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_semantic_edges(min_similarity)
}

#[tauri::command]
pub fn list_project_gravities(
    state: State<'_, AppState>,
) -> Result<Vec<ProjectGravityDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_project_gravities()
}

#[tauri::command]
pub fn pin_semantic_edge(
    state: State<'_, AppState>,
    source_id: String,
    target_id: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.pin_semantic_edge(&source_id, &target_id)
}

#[tauri::command]
pub fn save_object_file(
    app: AppHandle,
    state: State<'_, AppState>,
    object_id: String,
    file_name: String,
    bytes: Vec<u8>,
) -> Result<ObjectCardDto, AppError> {
    let ext = file_name
        .rsplit_once('.')
        .map(|(_, e)| e.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let is_image = matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "avif"
    );
    let file_id = uuid::Uuid::now_v7().to_string();
    let base_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from(".intime_data"));
    let files_dir = base_dir.join("files");
    std::fs::create_dir_all(&files_dir)
        .map_err(|e| AppError::with_details(AppErrorCode::DatabaseError, e.to_string()))?;

    let disk_name = if ext.is_empty() {
        file_id.clone()
    } else {
        format!("{file_id}.{ext}")
    };
    let dest_path = files_dir.join(disk_name);
    std::fs::write(&dest_path, &bytes)
        .map_err(|e| AppError::with_details(AppErrorCode::DatabaseError, e.to_string()))?;

    let size_bytes = bytes.len() as i64;
    let local_path = dest_path.to_string_lossy().to_string();

    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.attach_local_file(
        &object_id,
        &file_id,
        &file_name,
        &ext,
        size_bytes,
        &local_path,
        is_image,
    )
}
