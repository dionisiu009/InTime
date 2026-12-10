use intime_core::{AppError, AppErrorCode, SpaceSettings};
use tauri::State;

use crate::AppState;

#[tauri::command]
pub fn get_space_settings(state: State<'_, AppState>) -> Result<SpaceSettings, AppError> {
    let space = state
        .space
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    Ok(space.settings.clone())
}

#[tauri::command]
pub fn update_space_settings(
    state: State<'_, AppState>,
    settings: SpaceSettings,
) -> Result<SpaceSettings, AppError> {
    let mut space = state
        .space
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    space.save_settings(settings)
}

#[tauri::command]
pub fn reset_demo_space(state: State<'_, AppState>) -> Result<(), AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.reset_and_seed_demo()
}
