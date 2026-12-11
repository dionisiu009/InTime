use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use crate::db::now_unix_ts;
use crate::gemini::EmbedError;
use crate::ServerState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessBatchResult {
    pub processed: usize,
    pub failed: usize,
    pub remaining_pending: usize,
    pub last_error: Option<String>,
}

pub async fn process_due_batch(
    state: &Arc<ServerState>,
    space_id: Option<&str>,
    ignore_debounce: bool,
    max_items: usize,
) -> ProcessBatchResult {
    let now = now_unix_ts();
    let eff_debounce = state.effective_debounce_secs();
    let debounce = if ignore_debounce { 0 } else { eff_debounce };

    let due_rows = {
        let Ok(db) = state.db.lock() else {
            return ProcessBatchResult {
                processed: 0,
                failed: 0,
                remaining_pending: 0,
                last_error: Some("DB lock poisoned".into()),
            };
        };
        match db.list_due_objects(space_id, debounce, now, max_items) {
            Ok(rows) => rows,
            Err(e) => {
                return ProcessBatchResult {
                    processed: 0,
                    failed: 0,
                    remaining_pending: 0,
                    last_error: Some(e),
                };
            }
        }
    };

    let mut processed = 0usize;
    let mut failed = 0usize;
    let mut last_error: Option<String> = None;

    for row in due_rows {
        match state.embedder.embed_object_with_failover(&row).await {
            Ok(vector) => {
                let save_ts = now_unix_ts();
                if let Ok(db) = state.db.lock() {
                    match db.save_embedding(
                        &row.space_id,
                        &row.object_id,
                        &row.content_hash,
                        &vector,
                        save_ts,
                    ) {
                        Ok(true) => {
                            processed += 1;
                            state.push_event(
                                "ok",
                                "embed",
                                format!("Оновлено ембединг 768-dim для «{}» ({})", row.title, row.object_type),
                            );
                        }
                        Ok(false) => {}
                        Err(e) => {
                            failed += 1;
                            last_error = Some(e.clone());
                            state.push_event("err", "embed", format!("Помилка запису ембединга: {e}"));
                        }
                    }
                }
            }
            Err(EmbedError::NoKeysConfigured) => {
                let msg = "Немає жодного API-ключа Gemini для розрахунку ембедингів";
                last_error = Some(msg.to_string());
                state.push_event("warn", "keys", msg);
                break;
            }
            Err(EmbedError::AllKeysExhausted) => {
                failed += 1;
                let msg = "Усі API-ключі в cooldown (429/401/403) — черга збережена до відновлення";
                last_error = Some(msg.to_string());
                state.push_event("warn", "keys", msg);
                break;
            }
            Err(e) => {
                failed += 1;
                let msg = e.to_string();
                last_error = Some(msg.clone());
                state.push_event("err", "embed", msg);
            }
        }
    }

    let remaining_pending = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.get_status(space_id, eff_debounce, now_unix_ts()).ok())
        .map(|s| s.pending_count)
        .unwrap_or(0);

    ProcessBatchResult {
        processed,
        failed,
        remaining_pending,
        last_error,
    }
}

pub async fn process_single_object(
    state: &Arc<ServerState>,
    space_id: &str,
    object_id: &str,
) -> Result<bool, String> {
    let row = {
        let db = state.db.lock().map_err(|_| "DB lock poisoned".to_string())?;
        if !db.mark_object_for_reembed(space_id, object_id)? {
            return Ok(false);
        }
        db.get_single_due_object(space_id, object_id)?
    };

    let Some(row) = row else {
        return Ok(false);
    };

    let vector = state
        .embedder
        .embed_object_with_failover(&row)
        .await
        .map_err(|e| {
            state.push_event("err", "embed", format!("Помилка перерахунку «{}»: {e}", row.title));
            e.to_string()
        })?;

    let save_ts = now_unix_ts();
    let saved = {
        let db = state.db.lock().map_err(|_| "DB lock poisoned".to_string())?;
        db.save_embedding(
            &row.space_id,
            &row.object_id,
            &row.content_hash,
            &vector,
            save_ts,
        )?
    };
    if saved {
        state.push_event(
            "ok",
            "embed",
            format!("Ручний перерахунок «{}» виконано", row.title),
        );
    }
    Ok(saved)
}

pub fn spawn_background_worker(state: Arc<ServerState>) {
    let poll_secs = state.config.poll_interval_secs.max(1);
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(poll_secs));
        loop {
            ticker.tick().await;
            let res = process_due_batch(&state, None, false, 20).await;
            if res.processed > 0 || res.failed > 0 {
                eprintln!(
                    "[intime_server] worker tick: processed={} failed={} remaining_pending={}",
                    res.processed, res.failed, res.remaining_pending
                );
            }
        }
    });
}
