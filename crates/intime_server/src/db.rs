use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use intime_core::GEMINI_EMBEDDING_2_MODEL;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub fn now_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn normalize_l2(vec: &mut [f64]) {
    let norm = vec.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm > 1e-12 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncObjectPayload {
    pub object_id: String,
    pub object_type: String,
    pub project_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub metadata_json: String,
    #[serde(default)]
    pub attachment_mime: Option<String>,
    #[serde(default)]
    pub attachment_base64: Option<String>,
    pub content_hash: String,
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncObjectsResponse {
    pub accepted: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub deleted: usize,
    pub pending_embeddings: usize,
    pub server_time: i64,
}

#[derive(Debug, Clone)]
pub struct DueObjectRow {
    pub space_id: String,
    pub object_id: String,
    pub object_type: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub metadata_json: String,
    pub attachment_mime: Option<String>,
    pub attachment_base64: Option<String>,
    pub content_hash: String,
    pub last_modified_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerEmbeddingItem {
    pub object_id: String,
    pub model: String,
    pub vector: Vec<f64>,
    pub content_hash: String,
    pub embedded_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStatusStats {
    pub total_objects: usize,
    pub embedded_count: usize,
    pub pending_count: usize,
    pub ready_now_count: usize,
    pub next_eligible_in_sec: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedDeviceDto {
    pub client_id: String,
    pub device_name: String,
    pub space_id: String,
    pub role: String,
    pub status: String,
    pub sync_count: i64,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingTokenDto {
    pub code: String,
    pub space_id: String,
    pub expires_at: i64,
    pub used_by: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardObjectRow {
    pub space_id: String,
    pub object_id: String,
    pub object_type: String,
    pub project_id: String,
    pub title: String,
    pub status: String,
    pub remaining_debounce_sec: i64,
    pub has_attachment: bool,
    pub attachment_mime: Option<String>,
    pub embedded_at: Option<i64>,
    pub last_modified_at: i64,
    pub last_client_id: String,
    pub content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceSummaryDto {
    pub space_id: String,
    pub total_objects: usize,
    pub embedded_count: usize,
    pub pending_count: usize,
    pub ready_now_count: usize,
    pub attachments_count: usize,
    pub last_activity_at: i64,
}

pub struct ServerStorage {
    conn: Connection,
}

impl ServerStorage {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("create server db dir: {e}"))?;
            }
        }
        let conn = Connection::open(db_path).map_err(|e| format!("open server db: {e}"))?;
        let storage = Self { conn };
        storage.init_schema()?;
        Ok(storage)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("open memory db: {e}"))?;
        let storage = Self { conn };
        storage.init_schema()?;
        Ok(storage)
    }

    fn init_schema(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA foreign_keys = ON;
                 PRAGMA busy_timeout = 5000;

                 CREATE TABLE IF NOT EXISTS synced_objects (
                   space_id TEXT NOT NULL,
                   object_id TEXT NOT NULL,
                   object_type TEXT NOT NULL,
                   project_id TEXT NOT NULL,
                   title TEXT NOT NULL,
                   description TEXT NOT NULL,
                   tags_json TEXT NOT NULL,
                   metadata_json TEXT NOT NULL,
                   attachment_mime TEXT,
                   attachment_base64 TEXT,
                   content_hash TEXT NOT NULL,
                   last_modified_at INTEGER NOT NULL,
                   last_client_id TEXT NOT NULL,
                   embedding_needed INTEGER NOT NULL DEFAULT 1,
                   deleted_at INTEGER,
                   PRIMARY KEY (space_id, object_id)
                 );

                 CREATE TABLE IF NOT EXISTS server_embeddings (
                   space_id TEXT NOT NULL,
                   object_id TEXT NOT NULL,
                   model TEXT NOT NULL,
                   dim INTEGER NOT NULL,
                   vector_json TEXT NOT NULL,
                   embedded_content_hash TEXT NOT NULL,
                   embedded_at INTEGER NOT NULL,
                   PRIMARY KEY (space_id, object_id)
                 );

                 CREATE INDEX IF NOT EXISTS idx_synced_objects_due
                   ON synced_objects(embedding_needed, deleted_at, last_modified_at);

                 CREATE TABLE IF NOT EXISTS trusted_devices (
                   client_id TEXT PRIMARY KEY,
                   device_name TEXT NOT NULL,
                   space_id TEXT NOT NULL,
                   role TEXT NOT NULL DEFAULT 'member',
                   status TEXT NOT NULL DEFAULT 'active',
                   sync_count INTEGER NOT NULL DEFAULT 0,
                   first_seen_at INTEGER NOT NULL,
                   last_seen_at INTEGER NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS pairing_tokens (
                   code TEXT PRIMARY KEY,
                   space_id TEXT NOT NULL,
                   expires_at INTEGER NOT NULL,
                   used_by TEXT,
                   created_at INTEGER NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS server_settings (
                   key TEXT PRIMARY KEY,
                   value TEXT NOT NULL,
                   updated_at INTEGER NOT NULL
                 );",
            )
            .map_err(|e| format!("init server schema: {e}"))?;
        Ok(())
    }

    pub fn sync_objects(
        &mut self,
        space_id: &str,
        client_id: &str,
        objects: &[SyncObjectPayload],
        now_ts: i64,
    ) -> Result<SyncObjectsResponse, String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("begin sync tx: {e}"))?;

        let mut updated = 0usize;
        let mut unchanged = 0usize;
        let mut deleted = 0usize;

        for obj in objects {
            let tags_json =
                serde_json::to_string(&obj.tags).unwrap_or_else(|_| "[]".to_string());
            let meta_json = if obj.metadata_json.trim().is_empty() {
                "{}".to_string()
            } else {
                obj.metadata_json.clone()
            };

            if obj.deleted {
                tx.execute(
                    "INSERT INTO synced_objects (
                       space_id, object_id, object_type, project_id, title, description,
                       tags_json, metadata_json, attachment_mime, attachment_base64,
                       content_hash, last_modified_at, last_client_id, embedding_needed, deleted_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, ?9, ?10, ?11, 0, ?10)
                     ON CONFLICT(space_id, object_id) DO UPDATE SET
                       last_modified_at = excluded.last_modified_at,
                       last_client_id = excluded.last_client_id,
                       embedding_needed = 0,
                       deleted_at = excluded.deleted_at",
                    params![
                        space_id,
                        obj.object_id,
                        obj.object_type,
                        obj.project_id,
                        obj.title,
                        obj.description,
                        tags_json,
                        meta_json,
                        obj.content_hash,
                        now_ts,
                        client_id
                    ],
                )
                .map_err(|e| format!("mark synced object deleted: {e}"))?;

                tx.execute(
                    "DELETE FROM server_embeddings WHERE space_id = ?1 AND object_id = ?2",
                    params![space_id, obj.object_id],
                )
                .map_err(|e| format!("delete server embedding: {e}"))?;

                deleted += 1;
                continue;
            }

            let existing: Option<(String, Option<i64>, Option<String>)> = tx
                .query_row(
                    "SELECT content_hash, deleted_at, attachment_base64
                     FROM synced_objects
                     WHERE space_id = ?1 AND object_id = ?2",
                    params![space_id, obj.object_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(|e| format!("query existing synced object: {e}"))?;

            let embedded_hash: Option<String> = tx
                .query_row(
                    "SELECT embedded_content_hash
                     FROM server_embeddings
                     WHERE space_id = ?1 AND object_id = ?2 AND model = ?3",
                    params![space_id, obj.object_id, GEMINI_EMBEDDING_2_MODEL],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("query existing server embedding: {e}"))?;

            let is_changed = match &existing {
                None => true,
                Some((prev_hash, prev_deleted, _)) => {
                    prev_deleted.is_some() || prev_hash != &obj.content_hash
                }
            };

            if is_changed {
                let needs_embedding = if embedded_hash.as_deref() == Some(&obj.content_hash) {
                    0i64
                } else {
                    1i64
                };
                tx.execute(
                    "INSERT INTO synced_objects (
                       space_id, object_id, object_type, project_id, title, description,
                       tags_json, metadata_json, attachment_mime, attachment_base64,
                       content_hash, last_modified_at, last_client_id, embedding_needed, deleted_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, NULL)
                     ON CONFLICT(space_id, object_id) DO UPDATE SET
                       object_type = excluded.object_type,
                       project_id = excluded.project_id,
                       title = excluded.title,
                       description = excluded.description,
                       tags_json = excluded.tags_json,
                       metadata_json = excluded.metadata_json,
                       attachment_mime = COALESCE(excluded.attachment_mime, synced_objects.attachment_mime),
                       attachment_base64 = COALESCE(excluded.attachment_base64, synced_objects.attachment_base64),
                       content_hash = excluded.content_hash,
                       last_modified_at = excluded.last_modified_at,
                       last_client_id = excluded.last_client_id,
                       embedding_needed = excluded.embedding_needed,
                       deleted_at = NULL",
                    params![
                        space_id,
                        obj.object_id,
                        obj.object_type,
                        obj.project_id,
                        obj.title,
                        obj.description,
                        tags_json,
                        meta_json,
                        obj.attachment_mime,
                        obj.attachment_base64,
                        obj.content_hash,
                        now_ts,
                        client_id,
                        needs_embedding
                    ],
                )
                .map_err(|e| format!("upsert synced object: {e}"))?;
                updated += 1;
            } else {
                // Content hash did not change: do NOT reset last_modified_at so the 1h idle timer stays intact!
                if let (Some(mime), Some(b64), Some((_, _, None))) =
                    (&obj.attachment_mime, &obj.attachment_base64, existing)
                {
                    tx.execute(
                        "UPDATE synced_objects
                         SET attachment_mime = ?3, attachment_base64 = ?4
                         WHERE space_id = ?1 AND object_id = ?2",
                        params![space_id, obj.object_id, mime, b64],
                    )
                    .map_err(|e| format!("backfill attachment: {e}"))?;
                }
                unchanged += 1;
            }
        }

        let pending_embeddings: i64 = tx
            .query_row(
                "SELECT COUNT(*)
                 FROM synced_objects
                 WHERE space_id = ?1 AND deleted_at IS NULL AND embedding_needed = 1",
                params![space_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("count pending embeddings: {e}"))?;

        tx.commit().map_err(|e| format!("commit sync tx: {e}"))?;

        Ok(SyncObjectsResponse {
            accepted: objects.len(),
            updated,
            unchanged,
            deleted,
            pending_embeddings: pending_embeddings.max(0) as usize,
            server_time: now_ts,
        })
    }

    pub fn list_due_objects(
        &self,
        space_id: Option<&str>,
        debounce_secs: i64,
        now_ts: i64,
        limit: usize,
    ) -> Result<Vec<DueObjectRow>, String> {
        let cutoff = now_ts - debounce_secs.max(0);
        let lim = (limit.max(1)) as i64;
        let sql = if space_id.is_some() {
            "SELECT space_id, object_id, object_type, title, description,
                    tags_json, metadata_json, attachment_mime, attachment_base64,
                    content_hash, last_modified_at
             FROM synced_objects
             WHERE space_id = ?1
               AND deleted_at IS NULL
               AND embedding_needed = 1
               AND last_modified_at <= ?2
             ORDER BY last_modified_at ASC
             LIMIT ?3"
        } else {
            "SELECT space_id, object_id, object_type, title, description,
                    tags_json, metadata_json, attachment_mime, attachment_base64,
                    content_hash, last_modified_at
             FROM synced_objects
             WHERE deleted_at IS NULL
               AND embedding_needed = 1
               AND last_modified_at <= ?1
             ORDER BY last_modified_at ASC
             LIMIT ?2"
        };

        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| format!("prepare list_due_objects: {e}"))?;

        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<DueObjectRow> {
            let tags_raw: String = r.get(5)?;
            let tags = serde_json::from_str::<Vec<String>>(&tags_raw).unwrap_or_default();
            Ok(DueObjectRow {
                space_id: r.get(0)?,
                object_id: r.get(1)?,
                object_type: r.get(2)?,
                title: r.get(3)?,
                description: r.get(4)?,
                tags,
                metadata_json: r.get(6)?,
                attachment_mime: r.get(7)?,
                attachment_base64: r.get(8)?,
                content_hash: r.get(9)?,
                last_modified_at: r.get(10)?,
            })
        };

        let rows = if let Some(sid) = space_id {
            stmt.query_map(params![sid, cutoff, lim], map_row)
                .map_err(|e| format!("query due objects: {e}"))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("collect due objects: {e}"))?
        } else {
            stmt.query_map(params![cutoff, lim], map_row)
                .map_err(|e| format!("query due objects: {e}"))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("collect due objects: {e}"))?
        };

        Ok(rows)
    }

    /// Saves the newly computed `gemini-embedding-2-preview` vector, overwriting any previous embedding.
    /// Uses Compare-And-Swap against `synced_objects.content_hash` so concurrent edits by another
    /// connected client keep `embedding_needed = 1` with their newer `last_modified_at`.
    pub fn save_embedding(
        &self,
        space_id: &str,
        object_id: &str,
        content_hash: &str,
        vector: &[f64],
        now_ts: i64,
    ) -> Result<bool, String> {
        if vector.is_empty() {
            return Err("Refusing to store empty embedding vector".to_string());
        }
        let current: Option<(String, Option<i64>)> = self
            .conn
            .query_row(
                "SELECT content_hash, deleted_at
                 FROM synced_objects
                 WHERE space_id = ?1 AND object_id = ?2",
                params![space_id, object_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("check object before save_embedding: {e}"))?;

        let Some((current_hash, deleted_at)) = current else {
            return Ok(false);
        };
        if deleted_at.is_some() {
            return Ok(false);
        }
        // If object already moved to a newer hash while embedding was computed, do not overwrite with stale vector
        if current_hash != content_hash {
            return Ok(false);
        }

        let mut norm = vector.to_vec();
        normalize_l2(&mut norm);
        let json = serde_json::to_string(&norm).map_err(|e| format!("serialize vector: {e}"))?;

        self.conn
            .execute(
                "INSERT INTO server_embeddings (
                   space_id, object_id, model, dim, vector_json, embedded_content_hash, embedded_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(space_id, object_id) DO UPDATE SET
                   model = excluded.model,
                   dim = excluded.dim,
                   vector_json = excluded.vector_json,
                   embedded_content_hash = excluded.embedded_content_hash,
                   embedded_at = excluded.embedded_at",
                params![
                    space_id,
                    object_id,
                    GEMINI_EMBEDDING_2_MODEL,
                    norm.len() as i64,
                    json,
                    content_hash,
                    now_ts
                ],
            )
            .map_err(|e| format!("upsert server_embedding: {e}"))?;

        self.conn
            .execute(
                "UPDATE synced_objects
                 SET embedding_needed = 0
                 WHERE space_id = ?1 AND object_id = ?2 AND content_hash = ?3",
                params![space_id, object_id, content_hash],
            )
            .map_err(|e| format!("clear embedding_needed: {e}"))?;

        Ok(true)
    }

    pub fn list_embeddings_since(
        &self,
        space_id: &str,
        since_ts: Option<i64>,
    ) -> Result<Vec<ServerEmbeddingItem>, String> {
        let min_ts = since_ts.unwrap_or(0);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT e.object_id, e.model, e.vector_json, e.embedded_content_hash, e.embedded_at
                 FROM server_embeddings e
                 INNER JOIN synced_objects o
                   ON o.space_id = e.space_id AND o.object_id = e.object_id
                 WHERE e.space_id = ?1
                   AND e.model = ?2
                   AND e.embedded_at >= ?3
                   AND o.deleted_at IS NULL
                 ORDER BY e.embedded_at ASC",
            )
            .map_err(|e| format!("prepare list_embeddings_since: {e}"))?;

        let rows = stmt
            .query_map(params![space_id, GEMINI_EMBEDDING_2_MODEL, min_ts], |r| {
                let object_id: String = r.get(0)?;
                let model: String = r.get(1)?;
                let json_str: String = r.get(2)?;
                let content_hash: String = r.get(3)?;
                let embedded_at: i64 = r.get(4)?;
                Ok((object_id, model, json_str, content_hash, embedded_at))
            })
            .map_err(|e| format!("query list_embeddings_since: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("collect embeddings: {e}"))?;

        let mut out = Vec::with_capacity(rows.len());
        for (object_id, model, json_str, content_hash, embedded_at) in rows {
            if let Ok(vector) = serde_json::from_str::<Vec<f64>>(&json_str) {
                if !vector.is_empty() {
                    out.push(ServerEmbeddingItem {
                        object_id,
                        model,
                        vector,
                        content_hash,
                        embedded_at,
                    });
                }
            }
        }
        Ok(out)
    }

    pub fn get_status(
        &self,
        space_id: Option<&str>,
        debounce_secs: i64,
        now_ts: i64,
    ) -> Result<QueueStatusStats, String> {
        let cutoff = now_ts - debounce_secs.max(0);
        let (total_objects, embedded_count, pending_count, ready_now_count, oldest_pending): (
            i64,
            i64,
            i64,
            i64,
            Option<i64>,
        ) = if let Some(sid) = space_id {
            let total: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM synced_objects WHERE space_id = ?1 AND deleted_at IS NULL",
                    params![sid],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status total: {e}"))?;
            let embedded: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*)
                     FROM server_embeddings e
                     JOIN synced_objects o ON o.space_id = e.space_id AND o.object_id = e.object_id
                     WHERE e.space_id = ?1 AND e.model = ?2 AND o.deleted_at IS NULL",
                    params![sid, GEMINI_EMBEDDING_2_MODEL],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status embedded: {e}"))?;
            let pending: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM synced_objects
                     WHERE space_id = ?1 AND deleted_at IS NULL AND embedding_needed = 1",
                    params![sid],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status pending: {e}"))?;
            let ready: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM synced_objects
                     WHERE space_id = ?1 AND deleted_at IS NULL AND embedding_needed = 1
                       AND last_modified_at <= ?2",
                    params![sid, cutoff],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status ready: {e}"))?;
            let oldest: Option<i64> = self
                .conn
                .query_row(
                    "SELECT MIN(last_modified_at) FROM synced_objects
                     WHERE space_id = ?1 AND deleted_at IS NULL AND embedding_needed = 1",
                    params![sid],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status oldest: {e}"))?;
            (total, embedded, pending, ready, oldest)
        } else {
            let total: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM synced_objects WHERE deleted_at IS NULL",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status total: {e}"))?;
            let embedded: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*)
                     FROM server_embeddings e
                     JOIN synced_objects o ON o.space_id = e.space_id AND o.object_id = e.object_id
                     WHERE e.model = ?1 AND o.deleted_at IS NULL",
                    params![GEMINI_EMBEDDING_2_MODEL],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status embedded: {e}"))?;
            let pending: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM synced_objects
                     WHERE deleted_at IS NULL AND embedding_needed = 1",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status pending: {e}"))?;
            let ready: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM synced_objects
                     WHERE deleted_at IS NULL AND embedding_needed = 1
                       AND last_modified_at <= ?1",
                    params![cutoff],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status ready: {e}"))?;
            let oldest: Option<i64> = self
                .conn
                .query_row(
                    "SELECT MIN(last_modified_at) FROM synced_objects
                     WHERE deleted_at IS NULL AND embedding_needed = 1",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| format!("status oldest: {e}"))?;
            (total, embedded, pending, ready, oldest)
        };

        let next_eligible_in_sec = oldest_pending.map(|min_ts| {
            let due_at = min_ts + debounce_secs.max(0);
            (due_at - now_ts).max(0)
        });

        Ok(QueueStatusStats {
            total_objects: total_objects.max(0) as usize,
            embedded_count: embedded_count.max(0) as usize,
            pending_count: pending_count.max(0) as usize,
            ready_now_count: ready_now_count.max(0) as usize,
            next_eligible_in_sec,
        })
    }

    pub fn is_device_revoked(&self, client_id: &str) -> Result<bool, String> {
        let status: Option<String> = self
            .conn
            .query_row(
                "SELECT status FROM trusted_devices WHERE client_id = ?1",
                params![client_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("check device status: {e}"))?;
        Ok(matches!(status.as_deref(), Some("revoked")))
    }

    pub fn record_device_sync(
        &self,
        client_id: &str,
        space_id: &str,
        device_name: Option<&str>,
        now_ts: i64,
    ) -> Result<bool, String> {
        if self.is_device_revoked(client_id)? {
            return Ok(false);
        }
        let clean_name = device_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(64).collect::<String>())
            .unwrap_or_else(|| format!("InTime Client ({})", &client_id.chars().take(8).collect::<String>()));

        self.conn
            .execute(
                "INSERT INTO trusted_devices (
                   client_id, device_name, space_id, role, status, sync_count, first_seen_at, last_seen_at
                 ) VALUES (?1, ?2, ?3, 'member', 'active', 1, ?4, ?4)
                 ON CONFLICT(client_id) DO UPDATE SET
                   space_id = excluded.space_id,
                   device_name = CASE
                     WHEN trusted_devices.device_name LIKE 'InTime Client (%' AND excluded.device_name NOT LIKE 'InTime Client (%'
                     THEN excluded.device_name
                     ELSE trusted_devices.device_name
                   END,
                   sync_count = trusted_devices.sync_count + 1,
                   last_seen_at = excluded.last_seen_at",
                params![client_id, clean_name, space_id, now_ts],
            )
            .map_err(|e| format!("record device sync: {e}"))?;
        Ok(true)
    }

    pub fn list_devices(&self) -> Result<Vec<TrustedDeviceDto>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT client_id, device_name, space_id, role, status, sync_count, first_seen_at, last_seen_at
                 FROM trusted_devices
                 ORDER BY last_seen_at DESC",
            )
            .map_err(|e| format!("prepare list_devices: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(TrustedDeviceDto {
                    client_id: r.get(0)?,
                    device_name: r.get(1)?,
                    space_id: r.get(2)?,
                    role: r.get(3)?,
                    status: r.get(4)?,
                    sync_count: r.get(5)?,
                    first_seen_at: r.get(6)?,
                    last_seen_at: r.get(7)?,
                })
            })
            .map_err(|e| format!("query list_devices: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("collect list_devices: {e}"))?;
        Ok(rows)
    }

    pub fn set_device_status(&self, client_id: &str, status: &str) -> Result<bool, String> {
        if status != "active" && status != "revoked" {
            return Err("Invalid device status; expected 'active' or 'revoked'".to_string());
        }
        let changed = self
            .conn
            .execute(
                "UPDATE trusted_devices SET status = ?2 WHERE client_id = ?1",
                params![client_id, status],
            )
            .map_err(|e| format!("set_device_status: {e}"))?;
        Ok(changed > 0)
    }

    pub fn create_pairing_token(
        &self,
        space_id: &str,
        now_ts: i64,
    ) -> Result<PairingTokenDto, String> {
        self.conn
            .execute(
                "DELETE FROM pairing_tokens WHERE expires_at <= ?1",
                params![now_ts],
            )
            .map_err(|e| format!("cleanup expired pairing tokens: {e}"))?;

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(1337);
        let mut seed = (now_ts as u64).wrapping_mul(6364136223846793005) ^ nanos;
        for b in space_id.as_bytes() {
            seed = seed.wrapping_mul(16777619) ^ (*b as u64);
        }

        let mut code = String::new();
        for attempt in 0..32u64 {
            let candidate_num = ((seed.wrapping_add(attempt * 7919)) % 900_000) + 100_000;
            let candidate = format!("{candidate_num:06}");
            let exists: Option<String> = self
                .conn
                .query_row(
                    "SELECT code FROM pairing_tokens WHERE code = ?1",
                    params![candidate],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("check pairing token collision: {e}"))?;
            if exists.is_none() {
                code = candidate;
                break;
            }
        }
        if code.is_empty() {
            return Err("Failed to allocate unique pairing token".to_string());
        }

        let expires_at = now_ts + 600;
        self.conn
            .execute(
                "INSERT INTO pairing_tokens (code, space_id, expires_at, used_by, created_at)
                 VALUES (?1, ?2, ?3, NULL, ?4)",
                params![code, space_id, expires_at, now_ts],
            )
            .map_err(|e| format!("insert pairing token: {e}"))?;

        Ok(PairingTokenDto {
            code,
            space_id: space_id.to_string(),
            expires_at,
            used_by: None,
            created_at: now_ts,
        })
    }

    pub fn list_active_pairing_tokens(&self, now_ts: i64) -> Result<Vec<PairingTokenDto>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT code, space_id, expires_at, used_by, created_at
                 FROM pairing_tokens
                 WHERE expires_at > ?1
                 ORDER BY created_at DESC",
            )
            .map_err(|e| format!("prepare list_active_pairing_tokens: {e}"))?;
        let rows = stmt
            .query_map(params![now_ts], |r| {
                Ok(PairingTokenDto {
                    code: r.get(0)?,
                    space_id: r.get(1)?,
                    expires_at: r.get(2)?,
                    used_by: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })
            .map_err(|e| format!("query pairing tokens: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("collect pairing tokens: {e}"))?;
        Ok(rows)
    }

    pub fn list_dashboard_objects(
        &self,
        space_id: Option<&str>,
        debounce_secs: i64,
        now_ts: i64,
    ) -> Result<Vec<DashboardObjectRow>, String> {
        let sql = if space_id.is_some() {
            "SELECT o.space_id, o.object_id, o.object_type, o.project_id, o.title,
                    o.embedding_needed, o.last_modified_at, o.last_client_id, o.content_hash,
                    o.attachment_mime, (o.attachment_base64 IS NOT NULL) AS has_att,
                    e.embedded_at, e.embedded_content_hash
             FROM synced_objects o
             LEFT JOIN server_embeddings e
               ON e.space_id = o.space_id AND e.object_id = o.object_id AND e.model = ?1
             WHERE o.space_id = ?2 AND o.deleted_at IS NULL
             ORDER BY o.embedding_needed DESC, o.last_modified_at DESC
             LIMIT 300"
        } else {
            "SELECT o.space_id, o.object_id, o.object_type, o.project_id, o.title,
                    o.embedding_needed, o.last_modified_at, o.last_client_id, o.content_hash,
                    o.attachment_mime, (o.attachment_base64 IS NOT NULL) AS has_att,
                    e.embedded_at, e.embedded_content_hash
             FROM synced_objects o
             LEFT JOIN server_embeddings e
               ON e.space_id = o.space_id AND e.object_id = o.object_id AND e.model = ?1
             WHERE o.deleted_at IS NULL
             ORDER BY o.embedding_needed DESC, o.last_modified_at DESC
             LIMIT 300"
        };

        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| format!("prepare list_dashboard_objects: {e}"))?;

        let eff_debounce = debounce_secs.max(0);
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<DashboardObjectRow> {
            let space_id: String = r.get(0)?;
            let object_id: String = r.get(1)?;
            let object_type: String = r.get(2)?;
            let project_id: String = r.get(3)?;
            let title: String = r.get(4)?;
            let embedding_needed: i64 = r.get(5)?;
            let last_modified_at: i64 = r.get(6)?;
            let last_client_id: String = r.get(7)?;
            let content_hash: String = r.get(8)?;
            let attachment_mime: Option<String> = r.get(9)?;
            let has_attachment: bool = r.get::<_, i64>(10)? != 0;
            let embedded_at: Option<i64> = r.get(11)?;
            let embedded_hash: Option<String> = r.get(12)?;

            let due_at = last_modified_at + eff_debounce;
            let remaining = (due_at - now_ts).max(0);
            let status = if embedding_needed == 0 && embedded_hash.as_deref() == Some(&content_hash) {
                "embedded"
            } else if remaining == 0 {
                "ready_now"
            } else {
                "waiting_debounce"
            };

            Ok(DashboardObjectRow {
                space_id,
                object_id,
                object_type,
                project_id,
                title,
                status: status.to_string(),
                remaining_debounce_sec: if status == "waiting_debounce" { remaining } else { 0 },
                has_attachment,
                attachment_mime,
                embedded_at,
                last_modified_at,
                last_client_id,
                content_hash,
            })
        };

        let rows = if let Some(sid) = space_id {
            stmt.query_map(params![GEMINI_EMBEDDING_2_MODEL, sid], map_row)
                .map_err(|e| format!("query dashboard objects: {e}"))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("collect dashboard objects: {e}"))?
        } else {
            stmt.query_map(params![GEMINI_EMBEDDING_2_MODEL], map_row)
                .map_err(|e| format!("query dashboard objects: {e}"))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("collect dashboard objects: {e}"))?
        };
        Ok(rows)
    }

    pub fn mark_object_for_reembed(&self, space_id: &str, object_id: &str) -> Result<bool, String> {
        let changed = self
            .conn
            .execute(
                "UPDATE synced_objects
                 SET embedding_needed = 1, last_modified_at = 0
                 WHERE space_id = ?1 AND object_id = ?2 AND deleted_at IS NULL",
                params![space_id, object_id],
            )
            .map_err(|e| format!("mark_object_for_reembed: {e}"))?;
        Ok(changed > 0)
    }

    pub fn get_single_due_object(
        &self,
        space_id: &str,
        object_id: &str,
    ) -> Result<Option<DueObjectRow>, String> {
        self.conn
            .query_row(
                "SELECT space_id, object_id, object_type, title, description,
                        tags_json, metadata_json, attachment_mime, attachment_base64,
                        content_hash, last_modified_at
                 FROM synced_objects
                 WHERE space_id = ?1 AND object_id = ?2 AND deleted_at IS NULL",
                params![space_id, object_id],
                |r| {
                    let tags_raw: String = r.get(5)?;
                    let tags = serde_json::from_str::<Vec<String>>(&tags_raw).unwrap_or_default();
                    Ok(DueObjectRow {
                        space_id: r.get(0)?,
                        object_id: r.get(1)?,
                        object_type: r.get(2)?,
                        title: r.get(3)?,
                        description: r.get(4)?,
                        tags,
                        metadata_json: r.get(6)?,
                        attachment_mime: r.get(7)?,
                        attachment_base64: r.get(8)?,
                        content_hash: r.get(9)?,
                        last_modified_at: r.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(|e| format!("get_single_due_object: {e}"))
    }

    pub fn list_spaces_summary(
        &self,
        debounce_secs: i64,
        now_ts: i64,
    ) -> Result<Vec<SpaceSummaryDto>, String> {
        let cutoff = now_ts - debounce_secs.max(0);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT o.space_id,
                        COUNT(*) AS total_objects,
                        SUM(CASE WHEN e.object_id IS NOT NULL THEN 1 ELSE 0 END) AS embedded_count,
                        SUM(CASE WHEN o.embedding_needed = 1 THEN 1 ELSE 0 END) AS pending_count,
                        SUM(CASE WHEN o.embedding_needed = 1 AND o.last_modified_at <= ?1 THEN 1 ELSE 0 END) AS ready_now_count,
                        SUM(CASE WHEN o.attachment_base64 IS NOT NULL THEN 1 ELSE 0 END) AS attachments_count,
                        MAX(o.last_modified_at) AS last_activity_at
                 FROM synced_objects o
                 LEFT JOIN server_embeddings e
                   ON e.space_id = o.space_id AND e.object_id = o.object_id AND e.model = ?2
                 WHERE o.deleted_at IS NULL
                 GROUP BY o.space_id
                 ORDER BY last_activity_at DESC",
            )
            .map_err(|e| format!("prepare list_spaces_summary: {e}"))?;

        let rows = stmt
            .query_map(params![cutoff, GEMINI_EMBEDDING_2_MODEL], |r| {
                Ok(SpaceSummaryDto {
                    space_id: r.get(0)?,
                    total_objects: r.get::<_, i64>(1)?.max(0) as usize,
                    embedded_count: r.get::<_, i64>(2)?.max(0) as usize,
                    pending_count: r.get::<_, i64>(3)?.max(0) as usize,
                    ready_now_count: r.get::<_, i64>(4)?.max(0) as usize,
                    attachments_count: r.get::<_, i64>(5)?.max(0) as usize,
                    last_activity_at: r.get::<_, i64>(6)?,
                })
            })
            .map_err(|e| format!("query spaces summary: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("collect spaces summary: {e}"))?;
        Ok(rows)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM server_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("get_setting({key}): {e}"))
    }

    pub fn set_setting(&self, key: &str, value: &str, now_ts: i64) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO server_settings (key, value, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET
                   value = excluded.value,
                   updated_at = excluded.updated_at",
                params![key, value, now_ts],
            )
            .map_err(|e| format!("set_setting({key}): {e}"))?;
        Ok(())
    }

    pub fn count_deleted_tombstones(&self) -> Result<usize, String> {
        let count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM synced_objects WHERE deleted_at IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .map_err(|e| format!("count tombstones: {e}"))?;
        Ok(count.max(0) as usize)
    }

    pub fn compact_storage(&self) -> Result<usize, String> {
        let purged = self
            .conn
            .execute("DELETE FROM synced_objects WHERE deleted_at IS NOT NULL", [])
            .map_err(|e| format!("delete tombstones: {e}"))?;
        self.conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")
            .map_err(|e| format!("vacuum server storage: {e}"))?;
        Ok(purged)
    }
}
