use intime_core::{AppError, AppErrorCode, CardViewMode, ProjectDto};
use intime_scheduler::storage::projects::{CreateProjectInput, UpdateProjectInput};
use tauri::State;

use crate::AppState;

#[tauri::command]
pub fn list_projects(state: State<'_, AppState>) -> Result<Vec<ProjectDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_projects()
}

#[tauri::command]
pub fn create_project(
    state: State<'_, AppState>,
    input: CreateProjectInput,
) -> Result<ProjectDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.create_project(input)
}

#[tauri::command]
pub fn update_project(
    state: State<'_, AppState>,
    input: UpdateProjectInput,
) -> Result<ProjectDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.update_project(input)
}

#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.delete_project(&id)
}

#[tauri::command]
pub fn create_project_from_selection(
    state: State<'_, AppState>,
    parent_project_id: Option<String>,
    title: String,
    object_ids: Vec<String>,
    source_project_id: Option<String>,
) -> Result<ProjectDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    let proj = db.create_project(CreateProjectInput {
        parent_project_id,
        title,
        icon: Some("folder".into()),
        color: Some("#FF7A00".into()),
        card_view_mode: Some(CardViewMode::Medium),
    })?;
    for oid in &object_ids {
        db.link_object_to_projects(oid, &[proj.id.clone()])?;
        if let Some(ref src) = source_project_id {
            if src != &proj.id {
                db.delete_object_link_permanently(oid, src)?;
            }
        }
    }
    db.get_project(&proj.id)
}
