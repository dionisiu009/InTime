use std::sync::Mutex;

use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::db::{now_unix_ts, DueObjectRow};

pub const RATE_LIMIT_COOLDOWN_SECS: i64 = 60;
pub const AUTH_ERROR_COOLDOWN_SECS: i64 = 600;

pub fn mask_api_key(raw: &str) -> String {
    let trimmed = raw.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 12 {
        return "••••••••".to_string();
    }
    let head: String = chars[..6].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••••{tail}")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeySlotSummaryDto {
    pub index: usize,
    pub masked_key: String,
    pub status: String,
    pub cooldown_remaining_sec: i64,
    pub ok_count: u64,
    pub rate_limit_count: u64,
    pub auth_error_count: u64,
}

#[derive(Debug, Clone)]
pub struct KeySlot {
    pub key: String,
    pub cooldown_until: i64,
    pub ok_count: u64,
    pub rate_limit_count: u64,
    pub auth_error_count: u64,
}

#[derive(Debug)]
pub struct GeminiKeyPool {
    slots: Vec<KeySlot>,
    cursor: usize,
}

impl GeminiKeyPool {
    pub fn new(keys: Vec<String>) -> Self {
        let mut pool = Self {
            slots: Vec::new(),
            cursor: 0,
        };
        pool.merge_keys(&keys);
        pool
    }

    pub fn merge_keys(&mut self, extra_keys: &[String]) {
        for raw in extra_keys {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !self.slots.iter().any(|s| s.key == trimmed) {
                self.slots.push(KeySlot {
                    key: trimmed.to_string(),
                    cooldown_until: 0,
                    ok_count: 0,
                    rate_limit_count: 0,
                    auth_error_count: 0,
                });
            }
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn pick_key(&mut self, now_ts: i64) -> Option<(usize, String)> {
        let len = self.slots.len();
        if len == 0 {
            return None;
        }
        for offset in 0..len {
            let idx = (self.cursor + offset) % len;
            if self.slots[idx].cooldown_until <= now_ts {
                self.cursor = (idx + 1) % len;
                return Some((idx, self.slots[idx].key.clone()));
            }
        }
        None
    }

    pub fn mark_success(&mut self, idx: usize) {
        if let Some(slot) = self.slots.get_mut(idx) {
            slot.ok_count += 1;
            slot.cooldown_until = 0;
        }
    }

    pub fn mark_rate_limited(&mut self, idx: usize, now_ts: i64, cooldown_secs: i64) {
        if let Some(slot) = self.slots.get_mut(idx) {
            slot.rate_limit_count += 1;
            slot.cooldown_until = now_ts + cooldown_secs.max(1);
        }
    }

    pub fn mark_auth_failed(&mut self, idx: usize, now_ts: i64, cooldown_secs: i64) {
        if let Some(slot) = self.slots.get_mut(idx) {
            slot.auth_error_count += 1;
            slot.cooldown_until = now_ts + cooldown_secs.max(1);
        }
    }

    pub fn stats(&self, now_ts: i64) -> (usize, usize) {
        let total = self.slots.len();
        let healthy = self
            .slots
            .iter()
            .filter(|s| s.cooldown_until <= now_ts)
            .count();
        (total, healthy)
    }

    pub fn list_summaries(&self, now_ts: i64) -> Vec<KeySlotSummaryDto> {
        self.slots
            .iter()
            .enumerate()
            .map(|(index, s)| {
                let remaining = (s.cooldown_until - now_ts).max(0);
                let status = if remaining == 0 {
                    "healthy"
                } else if s.auth_error_count > 0 && remaining > RATE_LIMIT_COOLDOWN_SECS {
                    "auth_cooldown"
                } else {
                    "rate_limited"
                };
                KeySlotSummaryDto {
                    index,
                    masked_key: mask_api_key(&s.key),
                    status: status.to_string(),
                    cooldown_remaining_sec: remaining,
                    ok_count: s.ok_count,
                    rate_limit_count: s.rate_limit_count,
                    auth_error_count: s.auth_error_count,
                }
            })
            .collect()
    }

    pub fn remove_key(&mut self, index: usize) -> bool {
        if index >= self.slots.len() {
            return false;
        }
        self.slots.remove(index);
        if !self.slots.is_empty() {
            self.cursor %= self.slots.len();
        } else {
            self.cursor = 0;
        }
        true
    }

    pub fn reset_cooldowns(&mut self) {
        for slot in &mut self.slots {
            slot.cooldown_until = 0;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbedError {
    NoKeysConfigured,
    AllKeysExhausted,
    RequestFailed(String),
}

impl std::fmt::Display for EmbedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoKeysConfigured => write!(f, "No Gemini API keys configured"),
            Self::AllKeysExhausted => write!(f, "All Gemini API keys are in cooldown"),
            Self::RequestFailed(msg) => write!(f, "Gemini embed request failed: {msg}"),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EmbedRequest<'a> {
    model: String,
    content: EmbedContent<'a>,
    output_dimensionality: usize,
}

#[derive(Serialize)]
struct EmbedContent<'a> {
    parts: Vec<EmbedPart<'a>>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum EmbedPart<'a> {
    Text {
        text: String,
    },
    InlineData {
        #[serde(rename = "inlineData")]
        inline_data: InlineBlob<'a>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InlineBlob<'a> {
    mime_type: &'a str,
    data: &'a str,
}

#[derive(Deserialize)]
struct EmbedResponse {
    embedding: Option<EmbedValues>,
}

#[derive(Deserialize)]
struct EmbedValues {
    values: Option<Vec<f64>>,
}

pub struct GeminiEmbedder {
    client: Client,
    pub model: String,
    pub pool: Mutex<GeminiKeyPool>,
}

impl GeminiEmbedder {
    pub fn new(keys: Vec<String>, model: String) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            model,
            pool: Mutex::new(GeminiKeyPool::new(keys)),
        }
    }

    pub fn merge_keys(&self, extra: &[String]) {
        if let Ok(mut pool) = self.pool.lock() {
            pool.merge_keys(extra);
        }
    }

    pub fn key_stats(&self) -> (usize, usize) {
        let now = now_unix_ts();
        self.pool
            .lock()
            .map(|p| p.stats(now))
            .unwrap_or((0, 0))
    }

    pub fn list_key_summaries(&self) -> Vec<KeySlotSummaryDto> {
        let now = now_unix_ts();
        self.pool
            .lock()
            .map(|p| p.list_summaries(now))
            .unwrap_or_default()
    }

    pub fn remove_key(&self, index: usize) -> bool {
        self.pool
            .lock()
            .map(|mut p| p.remove_key(index))
            .unwrap_or(false)
    }

    pub fn reset_cooldowns(&self) {
        if let Ok(mut pool) = self.pool.lock() {
            pool.reset_cooldowns();
        }
    }

    pub async fn embed_object_with_failover(&self, row: &DueObjectRow) -> Result<Vec<f64>, EmbedError> {
        let max_attempts = {
            let pool = self
                .pool
                .lock()
                .map_err(|_| EmbedError::RequestFailed("key pool poisoned".into()))?;
            if pool.is_empty() {
                return Err(EmbedError::NoKeysConfigured);
            }
            pool.len()
        };

        let tags_line = row
            .tags
            .iter()
            .map(|t| format!("#{t}"))
            .collect::<Vec<_>>()
            .join(" ");
        let ext = serde_json::from_str::<serde_json::Value>(&row.metadata_json)
            .ok()
            .and_then(|v| v.get("ext").and_then(|e| e.as_str()).map(str::to_string))
            .unwrap_or_default();

        let text_payload = [
            format!("[{}] {}", row.object_type, row.title),
            row.description.clone(),
            tags_line,
            ext,
        ]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");

        let mut parts = vec![EmbedPart::Text { text: text_payload }];
        if let (Some(mime), Some(data)) = (&row.attachment_mime, &row.attachment_base64) {
            if !mime.is_empty() && !data.is_empty() {
                parts.push(EmbedPart::InlineData {
                    inline_data: InlineBlob {
                        mime_type: mime.as_str(),
                        data: data.as_str(),
                    },
                });
            }
        }

        let body = EmbedRequest {
            model: format!("models/{}", self.model),
            content: EmbedContent { parts },
            output_dimensionality: 768,
        };

        let mut last_err = String::new();
        for _ in 0..max_attempts {
            let now = now_unix_ts();
            let picked = {
                let mut pool = self
                    .pool
                    .lock()
                    .map_err(|_| EmbedError::RequestFailed("key pool poisoned".into()))?;
                pool.pick_key(now)
            };

            let Some((idx, api_key)) = picked else {
                return Err(EmbedError::AllKeysExhausted);
            };

            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{}:embedContent?key={}",
                self.model, api_key
            );

            match self.client.post(&url).json(&body).send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if status == 200 {
                        match resp.json::<EmbedResponse>().await {
                            Ok(parsed) => {
                                if let Some(values) = parsed.embedding.and_then(|e| e.values) {
                                    if !values.is_empty() {
                                        if let Ok(mut pool) = self.pool.lock() {
                                            pool.mark_success(idx);
                                        }
                                        return Ok(values);
                                    }
                                }
                                last_err = "Empty embedding values returned".to_string();
                            }
                            Err(e) => {
                                last_err = format!("Decode error: {e}");
                            }
                        }
                    } else if status == 429 {
                        let fail_ts = now_unix_ts();
                        if let Ok(mut pool) = self.pool.lock() {
                            pool.mark_rate_limited(idx, fail_ts, RATE_LIMIT_COOLDOWN_SECS);
                        }
                        last_err = format!("HTTP 429 on key #{idx}, rolled over");
                    } else if status == 401 || status == 403 {
                        let fail_ts = now_unix_ts();
                        if let Ok(mut pool) = self.pool.lock() {
                            pool.mark_auth_failed(idx, fail_ts, AUTH_ERROR_COOLDOWN_SECS);
                        }
                        last_err = format!("HTTP {status} on key #{idx}, rolled over");
                    } else {
                        last_err = format!("HTTP {status} from Gemini API");
                    }
                }
                Err(e) => {
                    last_err = format!("Network error: {e}");
                }
            }
        }

        // Check if all keys are now in cooldown
        let (_, healthy) = self.key_stats();
        if healthy == 0 {
            Err(EmbedError::AllKeysExhausted)
        } else {
            Err(EmbedError::RequestFailed(last_err))
        }
    }
}
