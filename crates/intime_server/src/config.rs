use std::fs;
use std::path::PathBuf;

use intime_core::GEMINI_EMBEDDING_2_MODEL;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub bind_addr: String,
    pub db_path: PathBuf,
    pub debounce_secs: i64,
    pub poll_interval_secs: u64,
    pub api_keys: Vec<String>,
    pub embedding_model: String,
}

impl ServerConfig {
    pub fn from_env() -> Self {
        let bind_addr =
            std::env::var("INTIME_SERVER_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
        let db_path = std::env::var("INTIME_SERVER_DB")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("server_data/intime_server.db"));
        let debounce_secs = std::env::var("EMBEDDING_DEBOUNCE_SECONDS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|&v| v >= 0)
            .unwrap_or(3600);
        let poll_interval_secs = std::env::var("EMBEDDING_WORKER_POLL_SECONDS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&v| v >= 1)
            .unwrap_or(15);
        let api_keys = load_keys_from_env_or_dotenv();

        Self {
            bind_addr,
            db_path,
            debounce_secs,
            poll_interval_secs,
            api_keys,
            embedding_model: GEMINI_EMBEDDING_2_MODEL.to_string(),
        }
    }
}

pub fn load_keys_from_env_or_dotenv() -> Vec<String> {
    let mut raw_val = std::env::var("GEMINI_API_KEYS").ok();
    if raw_val.as_deref().map(str::trim).unwrap_or("").is_empty() {
        raw_val = None;
    }
    if raw_val.is_none() {
        if let Ok(mut dir) = std::env::current_dir() {
            for _ in 0..5 {
                let candidate = dir.join(".env.local");
                if candidate.exists() {
                    if let Ok(contents) = fs::read_to_string(&candidate) {
                        for line in contents.lines() {
                            let trimmed = line.trim();
                            if let Some(rest) = trimmed.strip_prefix("GEMINI_API_KEYS=") {
                                raw_val = Some(
                                    rest.trim()
                                        .trim_matches('"')
                                        .trim_matches('\'')
                                        .to_string(),
                                );
                                break;
                            }
                        }
                    }
                }
                if raw_val.is_some() || !dir.pop() {
                    break;
                }
            }
        }
    }
    raw_val
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}
