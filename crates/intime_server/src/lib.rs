pub mod config;
pub mod db;
pub mod gemini;
pub mod http;
pub mod worker;

use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;

use config::ServerConfig;
use db::{now_unix_ts, ServerStorage};
use gemini::GeminiEmbedder;
use serde::Serialize;

const MAX_ACTIVITY_LOG: usize = 120;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEventDto {
    pub ts: i64,
    pub level: String,
    pub category: String,
    pub message: String,
}

pub struct ServerState {
    pub config: ServerConfig,
    pub db: Mutex<ServerStorage>,
    pub embedder: GeminiEmbedder,
    pub started_at: i64,
    pub debounce_secs: AtomicI64,
    pub activity_log: Mutex<VecDeque<ActivityEventDto>>,
}

impl ServerState {
    pub fn new(config: ServerConfig, storage: ServerStorage) -> Self {
        let persisted_debounce = storage
            .get_setting("debounce_secs")
            .ok()
            .flatten()
            .and_then(|s| s.parse::<i64>().ok())
            .filter(|&v| v >= 0)
            .unwrap_or(config.debounce_secs);
        let embedder = GeminiEmbedder::new(config.api_keys.clone(), config.embedding_model.clone());
        Self {
            config,
            db: Mutex::new(storage),
            embedder,
            started_at: now_unix_ts(),
            debounce_secs: AtomicI64::new(persisted_debounce),
            activity_log: Mutex::new(VecDeque::with_capacity(MAX_ACTIVITY_LOG)),
        }
    }

    pub fn effective_debounce_secs(&self) -> i64 {
        self.debounce_secs.load(Ordering::Relaxed).max(0)
    }

    pub fn set_debounce_secs(&self, secs: i64) {
        self.debounce_secs.store(secs.max(0), Ordering::Relaxed);
    }

    pub fn push_event(&self, level: &str, category: &str, message: impl Into<String>) {
        let evt = ActivityEventDto {
            ts: now_unix_ts(),
            level: level.to_string(),
            category: category.to_string(),
            message: message.into(),
        };
        if let Ok(mut log) = self.activity_log.lock() {
            if log.len() >= MAX_ACTIVITY_LOG {
                log.pop_back();
            }
            log.push_front(evt);
        }
    }

    pub fn list_events(&self) -> Vec<ActivityEventDto> {
        self.activity_log
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn soul_md_path(&self) -> PathBuf {
        let mut p = self.config.db_path.clone();
        if p.file_name().is_some() {
            p.set_file_name("soul.md");
        } else {
            p.push("soul.md");
        }
        p
    }

    pub fn read_soul_md(&self) -> String {
        let path = self.soul_md_path();
        if let Ok(content) = fs::read_to_string(&path) {
            return content;
        }
        "# InTime Server Soul & Context\n\n- Модель ембедингів: gemini-embedding-2-preview (768-dim)\n- Правило тиші: 1 година після останньої правки об'єкта\n".to_string()
    }

    pub fn write_soul_md(&self, content: &str) -> Result<(), String> {
        let path = self.soul_md_path();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("create soul dir: {e}"))?;
            }
        }
        fs::write(&path, content).map_err(|e| format!("write soul.md: {e}"))
    }
}
