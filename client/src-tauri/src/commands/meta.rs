use intime_core::{
    AppError, AppErrorCode, BufferItemDto, BufferOperation, CollectionDto, NavStateDto,
    ObjectCardDto, ObjectType, PinnedEntityType, PinnedItemDto, TagDto, ToolConfigDto,
};
use intime_scheduler::storage::meta::CreateTagInput;
use tauri::State;

use crate::AppState;

#[tauri::command]
pub fn list_tags(state: State<'_, AppState>) -> Result<Vec<TagDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_tags()
}

#[tauri::command]
pub fn create_tag(state: State<'_, AppState>, input: CreateTagInput) -> Result<TagDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.create_tag(input)
}

#[tauri::command]
pub fn list_collections(state: State<'_, AppState>) -> Result<Vec<CollectionDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_collections()
}

#[tauri::command]
pub fn list_pinned(state: State<'_, AppState>) -> Result<Vec<PinnedItemDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_pinned()
}

#[tauri::command]
pub fn list_tool_configs(state: State<'_, AppState>) -> Result<Vec<ToolConfigDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_tool_configs()
}

#[tauri::command]
pub fn update_tool_config(
    state: State<'_, AppState>,
    tool_id: String,
    icon: String,
    color: String,
) -> Result<ToolConfigDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.update_tool_config(&tool_id, &icon, &color)
}

#[tauri::command]
pub fn list_bottom_bar(state: State<'_, AppState>) -> Result<Vec<PinnedItemDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_bottom_bar()
}

#[tauri::command]
pub fn reorder_pinned(
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<Vec<PinnedItemDto>, AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.reorder_pinned(&ordered_ids)
}

#[tauri::command]
pub fn swap_pinned_with_bottom_bar(
    state: State<'_, AppState>,
    pinned_id: String,
    bottom_slot_index: i32,
) -> Result<NavStateDto, AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.swap_pinned_with_bottom_bar(&pinned_id, bottom_slot_index)
}

#[tauri::command]
pub fn set_bottom_bar_slot(
    state: State<'_, AppState>,
    slot_index: i32,
    entity_type: PinnedEntityType,
    entity_id: String,
) -> Result<NavStateDto, AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.set_bottom_bar_slot(slot_index, entity_type, &entity_id)
}

#[tauri::command]
pub fn pin_entity(
    state: State<'_, AppState>,
    entity_type: PinnedEntityType,
    entity_id: String,
) -> Result<Vec<PinnedItemDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.pin_entity(entity_type, &entity_id)
}

#[tauri::command]
pub fn unpin_entity(
    state: State<'_, AppState>,
    entity_type: PinnedEntityType,
    entity_id: String,
) -> Result<Vec<PinnedItemDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.unpin_entity(entity_type, &entity_id)
}

#[tauri::command]
pub fn list_buffer(state: State<'_, AppState>) -> Result<Vec<BufferItemDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_buffer()
}

#[tauri::command]
pub fn add_to_buffer(
    state: State<'_, AppState>,
    object_ids: Vec<String>,
    source_project_id: Option<String>,
    operation: BufferOperation,
) -> Result<Vec<BufferItemDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.add_to_buffer(&object_ids, source_project_id.as_deref(), operation)
}

#[tauri::command]
pub fn paste_from_buffer(
    state: State<'_, AppState>,
    buffer_item_id: String,
    target_project_id: String,
) -> Result<Vec<BufferItemDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.paste_from_buffer(&buffer_item_id, &target_project_id)
}

#[tauri::command]
pub fn remove_from_buffer(
    state: State<'_, AppState>,
    buffer_item_id: String,
) -> Result<Vec<BufferItemDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.remove_from_buffer(&buffer_item_id)
}

#[tauri::command]
pub fn search_objects(
    state: State<'_, AppState>,
    query: String,
    object_type: Option<ObjectType>,
) -> Result<Vec<ObjectCardDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.search_objects(&query, object_type)
}
