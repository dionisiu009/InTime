use intime_core::{AppError, AppErrorCode, BudgetNodeDto, BudgetOverviewDto, ObjectCardDto};
use intime_scheduler::storage::budget::{
    CreateBudgetNodeInput, CreateBudgetTxInput, UpdateBudgetNodeInput,
};
use tauri::State;

use crate::AppState;

#[tauri::command]
pub fn get_budget_overview(
    state: State<'_, AppState>,
    start_ts: Option<i64>,
    end_ts: Option<i64>,
) -> Result<BudgetOverviewDto, AppError> {
    let currency = {
        let space = state
            .space
            .lock()
            .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
        space.settings.currency.clone()
    };
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.get_budget_overview_range(&currency, start_ts, end_ts)
}

#[tauri::command]
pub fn create_budget_node(
    state: State<'_, AppState>,
    input: CreateBudgetNodeInput,
) -> Result<BudgetNodeDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.create_budget_node(input)
}

#[tauri::command]
pub fn update_budget_node(
    state: State<'_, AppState>,
    input: UpdateBudgetNodeInput,
) -> Result<BudgetNodeDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.update_budget_node(input)
}

#[tauri::command]
pub fn delete_budget_node(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.delete_budget_node(&id)
}

#[tauri::command]
pub fn create_budget_transaction(
    state: State<'_, AppState>,
    input: CreateBudgetTxInput,
) -> Result<ObjectCardDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.create_budget_transaction(input)
}

#[tauri::command]
pub fn list_node_transactions(
    state: State<'_, AppState>,
    node_id: String,
    start_ts: Option<i64>,
    end_ts: Option<i64>,
) -> Result<Vec<ObjectCardDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_node_transactions(&node_id, start_ts, end_ts)
}

#[tauri::command]
pub fn toggle_budget_pinned_project(
    state: State<'_, AppState>,
    project_id: String,
    pinned: bool,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.toggle_budget_pinned_project(&project_id, pinned)
}

#[tauri::command]
pub fn toggle_budget_transaction_confirmed(
    state: State<'_, AppState>,
    object_id: String,
    confirmed: bool,
) -> Result<ObjectCardDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.toggle_budget_transaction_confirmed(&object_id, confirmed)
}

#[tauri::command]
pub fn list_project_transactions(
    state: State<'_, AppState>,
    project_id: String,
    start_ts: Option<i64>,
    end_ts: Option<i64>,
) -> Result<Vec<ObjectCardDto>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.list_project_transactions(&project_id, start_ts, end_ts)
}

#[tauri::command]
pub fn update_budget_transaction(
    state: State<'_, AppState>,
    object_id: String,
    account_node_id: String,
    signed_amount: f64,
    tx_date: Option<i64>,
    confirmed: Option<bool>,
) -> Result<ObjectCardDto, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new(AppErrorCode::LockPoisoned))?;
    db.update_budget_transaction_fields(&object_id, &account_node_id, signed_amount, tx_date, confirmed)
}
