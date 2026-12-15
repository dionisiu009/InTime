pub mod budget;
pub mod embeddings;
pub mod meta;
pub mod objects;
pub mod projects;
pub mod seed;

use std::time::{SystemTime, UNIX_EPOCH};

use intime_core::{AppError, AppErrorCode};
use rusqlite::Connection;
use serde::{Deserialize, Deserializer, Serialize};

pub(crate) fn deserialize_double_option<'de, T, D>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

const INIT_SQL: &str = include_str!("migrations/001_v2_schema.sql");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OplogEntry {
    pub seq_id: i64,
    pub hlc_ts: String,
    pub entity_table: String,
    pub entity_id: String,
    pub op_type: String,
    pub payload_json: String,
}

pub fn now_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn map_sql_err(err: rusqlite::Error) -> AppError {
    match err {
        rusqlite::Error::QueryReturnedNoRows => AppError::new(AppErrorCode::NotFound),
        other => AppError::with_details(AppErrorCode::DatabaseError, other.to_string()),
    }
}

pub fn new_uuid() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// Local SQLite v2 storage (WAL mode, FTS5, M:N projects, sync_oplog triggers).
pub struct LocalStorage {
    pub(crate) conn: Connection,
}

impl LocalStorage {
    pub fn open(path: &str) -> Result<Self, AppError> {
        let conn = Connection::open(path).map_err(map_sql_err)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory().map_err(map_sql_err)?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, AppError> {
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")
            .map_err(map_sql_err)?;
        conn.execute_batch(INIT_SQL).map_err(map_sql_err)?;
        // Safe upgrade for existing local SQLite files
        let _ = conn.execute(
            "ALTER TABLE objects ADD COLUMN parent_object_id TEXT REFERENCES objects(id) ON DELETE SET NULL",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE projects ADD COLUMN budget_pinned INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE projects ADD COLUMN schedule_json TEXT",
            [],
        );
        conn.execute_batch(
            "CREATE TRIGGER IF NOT EXISTS trg_projects_oplog_update AFTER UPDATE ON projects
             BEGIN
                 INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
                 VALUES (
                     strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0002',
                     'projects',
                     NEW.id,
                     'UPDATE',
                     json_object(
                         'title', NEW.title,
                         'parent_project_id', NEW.parent_project_id,
                         'schedule_json', NEW.schedule_json,
                         'updated_at', NEW.updated_at,
                         'deleted_at', NEW.deleted_at
                     ),
                     0
                 );
             END;",
        )
        .map_err(map_sql_err)?;
        let _ = conn.execute(
            "ALTER TABLE schedule_slots ADD COLUMN parent_object_id TEXT",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE objects ADD COLUMN project_id TEXT NOT NULL DEFAULT 'inbox'",
            [],
        );
        let _ = conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS object_relations (
                 parent_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
                 child_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
                 created_at INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (parent_id, child_id)
             );
             CREATE INDEX IF NOT EXISTS idx_obj_rel_parent ON object_relations(parent_id);
             CREATE INDEX IF NOT EXISTS idx_obj_rel_child ON object_relations(child_id);
             INSERT OR IGNORE INTO object_relations (parent_id, child_id, created_at)
             SELECT parent_object_id, id, created_at FROM objects
             WHERE parent_object_id IS NOT NULL AND deleted_at IS NULL;",
        );
        let _ = conn.execute(
            "ALTER TABLE object_relations ADD COLUMN source TEXT NOT NULL DEFAULT 'manual'",
            [],
        );
        let _ = conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS object_embeddings (
                 object_id TEXT PRIMARY KEY REFERENCES objects(id) ON DELETE CASCADE,
                 model TEXT NOT NULL,
                 dim INTEGER NOT NULL,
                 vector_json TEXT NOT NULL,
                 content_hash TEXT NOT NULL DEFAULT '',
                 updated_at INTEGER NOT NULL DEFAULT 0
             );",
        );
        // Clean up any legacy duplicate active project links and deleted-project orphans.
        let _ = conn.execute(
            "DELETE FROM project_objects WHERE project_id IN (SELECT id FROM projects WHERE deleted_at IS NOT NULL)",
            [],
        );
        let _ = conn.execute(
            "DELETE FROM project_objects
             WHERE link_status = 'active'
               AND rowid NOT IN (
                   SELECT MAX(rowid)
                   FROM project_objects
                   WHERE link_status = 'active'
                   GROUP BY object_id
               )",
            [],
        );
        // Backfill & keep objects.project_id strictly synced ('inbox' or active non-deleted project id).
        let _ = conn.execute(
            "UPDATE objects
             SET project_id = COALESCE(
                 (SELECT po.project_id
                  FROM project_objects po
                  JOIN projects p ON p.id = po.project_id
                  WHERE po.object_id = objects.id
                    AND po.link_status = 'active'
                    AND p.deleted_at IS NULL
                  ORDER BY po.rowid DESC
                  LIMIT 1),
                 'inbox'
             )
             WHERE project_id IS NULL
                OR TRIM(project_id) = ''
                OR (project_id = 'inbox' AND EXISTS (
                    SELECT 1 FROM project_objects po
                    JOIN projects p ON p.id = po.project_id
                    WHERE po.object_id = objects.id
                      AND po.link_status = 'active'
                      AND p.deleted_at IS NULL
                ))
                OR (project_id != 'inbox' AND NOT EXISTS (
                    SELECT 1 FROM projects p
                    WHERE p.id = objects.project_id AND p.deleted_at IS NULL
                ))",
            [],
        );
        let storage = Self { conn };
        storage.ensure_default_nav_configs()?;
        storage.migrate_ukrainian_demo_content()?;
        Ok(storage)
    }

    /// Renames any legacy English demo titles in an existing DB to Ukrainian and seeds
    /// additional rich Ukrainian demo tasks once if they have not been added yet.
    fn migrate_ukrainian_demo_content(&self) -> Result<(), AppError> {
        let renames = [
            (
                "Finalize Energy CSP Solver invariants",
                "Завершити інваріанти енерго-CSP планувальника",
                "Перевірити пріоритет ешелонів 1–2 та авто-вставку Лотоса при падінні енергії нижче 25%.",
            ),
            (
                "Verify AMOLED card borders & snake gesture",
                "Перевірити рамки карток AMOLED та жест змійки",
                "Протестувати 5 станів рамки й плавну анімацію утримання 150–480 мс.",
            ),
            (
                "Architecture sync call (Fixed slot)",
                "Архітектурний синк-дзвінок (фіксований час)",
                "Переглянути коди помилок Tauri IPC та схему пошуку SQLite FTS5.",
            ),
            (
                "Mindful walk & espresso break",
                "Усвідомлена прогулянка та перерва на каву",
                "Відновити концентрацію між складними блоками коду на Rust.",
            ),
            (
                "Maintain Inbox zero habits daily",
                "Підтримувати дисципліну порожніх Вхідних весь день",
                "Фонове завдання на весь день, яке ігнорується часовою сіткою CSP.",
            ),
            (
                "Prepare Android ADB Wi-Fi test checklist",
                "Підготувати чек-лист тестування Android через ADB Wi-Fi",
                "Описати кроки перевірки міграції QUIC-з'єднання між Wi-Fi та 4G для Post-MVP.",
            ),
        ];
        for (old_title, new_title, new_desc) in renames {
            let _ = self.conn.execute(
                "UPDATE objects SET title = ?1, description = ?2 WHERE title = ?3 AND deleted_at IS NULL",
                rusqlite::params![new_title, new_desc, old_title],
            );
        }

        // Only top up rich demo tasks if DB already has demo projects and lacks the new marker task
        let proj_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))
            .unwrap_or(0);
        if proj_count > 0 {
            let has_extra: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM objects WHERE title = 'Оптимізувати рендер вертикального таймлайну'",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if has_extra == 0 {
                let first_proj: String = self
                    .conn
                    .query_row("SELECT id FROM projects ORDER BY sort_order ASC LIMIT 1", [], |r| r.get(0))
                    .unwrap_or_default();
                if !first_proj.is_empty() {
                    let second_proj: String = self
                        .conn
                        .query_row(
                            "SELECT id FROM projects ORDER BY sort_order ASC LIMIT 1 OFFSET 1",
                            [],
                            |r| r.get(0),
                        )
                        .unwrap_or_else(|_| first_proj.clone());
                    let third_proj: String = self
                        .conn
                        .query_row(
                            "SELECT id FROM projects ORDER BY sort_order ASC LIMIT 1 OFFSET 2",
                            [],
                            |r| r.get(0),
                        )
                        .unwrap_or_else(|_| first_proj.clone());
                    let now = now_unix_ts();
                    let day_start = now - (now % 86_400);
                    let _ = self.seed_extra_ukrainian_tasks_for_projects(
                        &first_proj,
                        &second_proj,
                        &third_proj,
                        now,
                        day_start,
                    );
                }
            }
        }
        Ok(())
    }

    pub fn ensure_default_nav_configs(&self) -> Result<(), AppError> {
        let default_tools = [
            ("search", "search", "#4B8BFF", 1),
            ("tasks", "calendar", "#FF7A00", 2),
            ("focus", "timer", "#F5B731", 3),
            ("budget", "wallet", "#6BD968", 4),
            ("graph", "waypoints", "#A78BFA", 5),
            ("tests", "activity", "#38BDF8", 6),
            ("unread_comments", "message-square-dot", "#38BDF8", 7),
            ("archive", "archive", "#8E8E93", 8),
            ("trash", "trash-2", "#EF4444", 9),
        ];
        for (id, icon, color, order) in default_tools {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO tool_configs (tool_id, icon, color, sort_order) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![id, icon, color, order],
                )
                .map_err(map_sql_err)?;
        }

        let bottom_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM bottom_bar_items", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        if bottom_count == 0 {
            let defaults = [
                (0, "object_type", "task"),
                (1, "tool", "tasks"),
                (2, "tool", "focus"),
                (3, "tool", "budget"),
            ];
            for (idx, et, eid) in defaults {
                self.conn
                    .execute(
                        "INSERT INTO bottom_bar_items (slot_index, entity_type, entity_id) VALUES (?1, ?2, ?3)",
                        rusqlite::params![idx, et, eid],
                    )
                    .map_err(map_sql_err)?;
            }
        }
        Ok(())
    }

    pub fn is_empty(&self) -> Result<bool, AppError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM objects", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        Ok(count == 0)
    }

    pub fn fetch_unsynced_oplog(&self, limit: usize) -> Result<Vec<OplogEntry>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT seq_id, hlc_ts, entity_table, entity_id, op_type, payload_json
                 FROM sync_oplog
                 WHERE is_synced = 0
                 ORDER BY seq_id ASC
                 LIMIT ?1",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([limit as i64], |row| {
                Ok(OplogEntry {
                    seq_id: row.get(0)?,
                    hlc_ts: row.get(1)?,
                    entity_table: row.get(2)?,
                    entity_id: row.get(3)?,
                    op_type: row.get(4)?,
                    payload_json: row.get(5)?,
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }
}
