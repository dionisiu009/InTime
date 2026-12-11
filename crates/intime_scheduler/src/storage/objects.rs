use intime_core::{
    AppError, AppErrorCode, CommentDto, EnergyKind, HabitExtDto, LinkStatus, ObjectCardDto,
    ObjectRelationEdgeDto, ObjectRelationsDto, ObjectType, ProjectLinkEntry, ReminderInfo,
    ScheduleState, SecretExtDto, TagDto, TaskExtDto, TaskStatus, TransactionExtDto,
    TrashedOrArchivedEntry,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Deserializer};

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

use crate::graph::{EdgeRelation, KnowledgeGraph};
use crate::scheduler::energy::calculate_energy_delta;

use super::{map_sql_err, new_uuid, now_unix_ts, LocalStorage};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateObjectInput {
    #[serde(rename = "type")]
    pub object_type: ObjectType,
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<u8>,
    pub accent_color: Option<String>,
    pub custom_icon: Option<String>,
    pub progress_pct: Option<f64>,
    pub reminders: Option<Vec<ReminderInfo>>,
    pub project_ids: Option<Vec<String>>,
    pub tag_ids: Option<Vec<String>>,
    pub parent_object_id: Option<String>,
    pub allow_empty_title: Option<bool>,
    pub metadata: Option<serde_json::Value>,
    // Task fields
    pub status: Option<TaskStatus>,
    pub deadline_ts: Option<i64>,
    pub is_all_day: Option<bool>,
    pub has_fixed_time: Option<bool>,
    pub scheduled_start_ts: Option<i64>,
    pub scheduled_end_ts: Option<i64>,
    pub duration_min: Option<u32>,
    pub energy_kind: Option<EnergyKind>,
    pub energy_value: Option<i32>,
    pub cost: Option<f64>,
    // Habit fields
    pub rule_freq: Option<String>,
    pub target_duration_min: Option<u32>,
    // Secret fields
    pub host_or_login: Option<String>,
    pub secret_payload: Option<String>,
    // File fields
    pub file_missing: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateObjectInput {
    pub id: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<u8>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub accent_color: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub custom_icon: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub progress_pct: Option<Option<f64>>,
    pub reminders: Option<Vec<ReminderInfo>>,
    pub tag_ids: Option<Vec<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub parent_object_id: Option<Option<String>>,
    pub metadata: Option<serde_json::Value>,
    // Task updates
    pub status: Option<TaskStatus>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub deadline_ts: Option<Option<i64>>,
    pub is_all_day: Option<bool>,
    pub has_fixed_time: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub scheduled_start_ts: Option<Option<i64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub scheduled_end_ts: Option<Option<i64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub duration_min: Option<Option<u32>>,
    pub energy_kind: Option<EnergyKind>,
    pub energy_value: Option<i32>,
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectQueryFilter {
    pub project_id: Option<String>,
    pub object_type: Option<ObjectType>,
    pub tag_id: Option<String>,
    pub inbox_only: Option<bool>,
    pub unread_comments_only: Option<bool>,
}

struct ObjectRow {
    id: String,
    type_str: String,
    title: String,
    description: String,
    priority: i32,
    accent_color: Option<String>,
    custom_icon: Option<String>,
    progress_pct: Option<f64>,
    reminders_json: String,
    created_by: String,
    created_at: i64,
    updated_at: i64,
    created_platform: String,
    file_id: Option<String>,
    parent_object_id: Option<String>,
    project_id: String,
    metadata_json: String,
}

impl LocalStorage {
    pub fn hydrate_object(&self, object_id: &str) -> Result<ObjectCardDto, AppError> {
        let row = self
            .conn
            .query_row(
                "SELECT o.id, o.type, o.title, o.description, o.priority, o.accent_color,
                        o.custom_icon, o.progress_pct, o.reminders_json, o.created_by,
                        o.created_at, o.updated_at, o.created_platform, o.file_id,
                        o.parent_object_id, COALESCE(NULLIF(TRIM(o.project_id), ''), 'inbox'),
                        o.metadata_json
                 FROM objects o
                 WHERE o.id = ?1 AND o.deleted_at IS NULL",
                params![object_id],
                |r| {
                    Ok(ObjectRow {
                        id: r.get(0)?,
                        type_str: r.get(1)?,
                        title: r.get(2)?,
                        description: r.get(3)?,
                        priority: r.get(4)?,
                        accent_color: r.get(5)?,
                        custom_icon: r.get(6)?,
                        progress_pct: r.get(7)?,
                        reminders_json: r.get(8)?,
                        created_by: r.get(9)?,
                        created_at: r.get(10)?,
                        updated_at: r.get(11)?,
                        created_platform: r.get(12)?,
                        file_id: r.get(13)?,
                        parent_object_id: r.get(14)?,
                        project_id: r.get(15)?,
                        metadata_json: r.get(16)?,
                    })
                },
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| AppError::new(AppErrorCode::NotFound))?;

        let ObjectRow {
            id,
            type_str,
            title,
            description,
            priority,
            accent_color,
            custom_icon,
            progress_pct,
            reminders_json,
            created_by,
            created_at,
            updated_at,
            created_platform,
            file_id,
            parent_object_id,
            project_id,
            metadata_json,
        } = row;

        let parent_object_title: Option<String> = if let Some(ref poid) = parent_object_id {
            self.conn
                .query_row(
                    "SELECT title FROM objects WHERE id = ?1 AND deleted_at IS NULL",
                    params![poid],
                    |r| r.get(0),
                )
                .optional()
                .map_err(map_sql_err)?
        } else {
            None
        };

        let object_type = ObjectType::from_str(&type_str).unwrap_or(ObjectType::Note);
        let reminders: Vec<ReminderInfo> = serde_json::from_str(&reminders_json).unwrap_or_default();
        let metadata: serde_json::Value =
            serde_json::from_str(&metadata_json).unwrap_or_else(|_| serde_json::json!({}));

        let file_missing = metadata
            .get("fileMissing")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let is_cut_in_buffer: bool = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM buffer_items WHERE object_id = ?1 AND operation = 'cut')",
                params![&id],
                |r| r.get::<_, i32>(0),
            )
            .map_err(map_sql_err)?
            != 0;

        let comments_count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM comments WHERE object_id = ?1",
                params![&id],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;

        let tags = self.get_object_tags(&id)?;

        let mut proj_stmt = self
            .conn
            .prepare(
                "SELECT project_id FROM project_objects WHERE object_id = ?1 AND link_status = 'active'",
            )
            .map_err(map_sql_err)?;
        let project_ids: Vec<String> = proj_stmt
            .query_map(params![&id], |r| r.get(0))
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let task = if object_type == ObjectType::Task {
            self.conn
                .query_row(
                    "SELECT status, schedule_state, deadline_ts, is_all_day, has_fixed_time,
                            scheduled_start_ts, scheduled_end_ts, duration_min, energy_kind,
                            energy_value, cost, priority_w, parent_task_id
                     FROM tasks_ext WHERE object_id = ?1",
                    params![&id],
                    |r| {
                        let st: String = r.get(0)?;
                        let ss: String = r.get(1)?;
                        let ek: String = r.get(8)?;
                        Ok(TaskExtDto {
                            status: TaskStatus::from_str(&st),
                            schedule_state: ScheduleState::from_str(&ss),
                            deadline_ts: r.get(2)?,
                            is_all_day: r.get::<_, i32>(3)? != 0,
                            has_fixed_time: r.get::<_, i32>(4)? != 0,
                            scheduled_start_ts: r.get(5)?,
                            scheduled_end_ts: r.get(6)?,
                            duration_min: r.get::<_, Option<i64>>(7)?.map(|v| v.max(0) as u32),
                            energy_kind: EnergyKind::from_str(&ek),
                            energy_value: r.get(9)?,
                            cost: r.get(10)?,
                            priority_w: r.get(11)?,
                            parent_task_id: r.get(12)?,
                        })
                    },
                )
                .optional()
                .map_err(map_sql_err)?
        } else {
            None
        };

        let habit = if object_type == ObjectType::Habit {
            self.conn
                .query_row(
                    "SELECT rule_freq, current_streak, best_streak, week_log_json, target_duration_min
                     FROM habits_ext WHERE object_id = ?1",
                    params![&id],
                    |r| {
                        let log_str: String = r.get(3)?;
                        let parsed: Vec<bool> = serde_json::from_str(&log_str).unwrap_or_default();
                        let mut week_log = [false; 7];
                        for (i, v) in parsed.into_iter().take(7).enumerate() {
                            week_log[i] = v;
                        }
                        Ok(HabitExtDto {
                            rule_freq: r.get(0)?,
                            current_streak: r.get(1)?,
                            best_streak: r.get(2)?,
                            week_log,
                            target_duration_min: r.get::<_, i64>(4)?.max(5) as u32,
                        })
                    },
                )
                .optional()
                .map_err(map_sql_err)?
        } else {
            None
        };

        let transaction = if object_type == ObjectType::Transaction {
            self.conn
                .query_row(
                    "SELECT bt.from_node_id, fn.name, fn.kind, bt.to_node_id, tn.name, tn.kind,
                            bt.amount, bt.currency, bt.is_planned, bt.planned_date,
                            bt.counterparty_name, bt.tx_date, bt.confirmed
                     FROM budget_transactions bt
                     JOIN budget_nodes fn ON fn.id = bt.from_node_id
                     JOIN budget_nodes tn ON tn.id = bt.to_node_id
                     WHERE bt.object_id = ?1",
                    params![&id],
                    |r| {
                        let from_kind: String = r.get(2)?;
                        let to_kind: String = r.get(5)?;
                        let direction = if from_kind == "income" || from_kind == "debt_in" {
                            "income"
                        } else if to_kind == "expense" || to_kind == "debt_out" {
                            "expense"
                        } else {
                            "transfer"
                        };
                        Ok(TransactionExtDto {
                            from_node_id: r.get(0)?,
                            from_node_name: r.get(1)?,
                            to_node_id: r.get(3)?,
                            to_node_name: r.get(4)?,
                            direction: direction.to_string(),
                            amount: r.get(6)?,
                            currency: r.get(7)?,
                            is_planned: r.get::<_, i32>(8)? != 0,
                            planned_date: r.get(9)?,
                            counterparty_name: r.get(10)?,
                            tx_date: r.get(11)?,
                            confirmed: r.get::<_, i32>(12)? != 0,
                        })
                    },
                )
                .optional()
                .map_err(map_sql_err)?
        } else {
            None
        };

        let secret = if object_type == ObjectType::Secret {
            self.conn
                .query_row(
                    "SELECT encrypted_payload, require_biometrics, sync_to_cloud, rotation_date, next_check_date
                     FROM secrets_ext WHERE object_id = ?1",
                    params![&id],
                    |r| {
                        let payload: String = r.get(0)?;
                        let host = metadata
                            .get("hostOrLogin")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        Ok(SecretExtDto {
                            host_or_login: host,
                            masked_preview: if payload.is_empty() {
                                "••••••".to_string()
                            } else {
                                "••••••••••••".to_string()
                            },
                            require_biometrics: r.get::<_, i32>(1)? != 0,
                            sync_to_cloud: r.get::<_, i32>(2)? != 0,
                            rotation_date: r.get(3)?,
                            next_check_date: r.get(4)?,
                        })
                    },
                )
                .optional()
                .map_err(map_sql_err)?
        } else {
            None
        };

        Ok(ObjectCardDto {
            id,
            object_type,
            title,
            description,
            priority: priority.clamp(0, 3) as u8,
            accent_color,
            custom_icon,
            progress_pct,
            reminders,
            created_by,
            created_at,
            updated_at,
            created_platform,
            file_id,
            parent_object_id,
            parent_object_title,
            file_missing,
            is_cut_in_buffer,
            comments_count,
            tags,
            project_id,
            project_ids,
            metadata,
            task,
            habit,
            transaction,
            secret,
        })
    }

    pub(crate) fn get_object_tags(&self, object_id: &str) -> Result<Vec<TagDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.id, t.parent_tag_id, t.name, t.icon, t.color
                 FROM tags t
                 JOIN object_tags ot ON ot.tag_id = t.id
                 WHERE ot.object_id = ?1
                 ORDER BY t.name ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![object_id], |r| {
                Ok(TagDto {
                    id: r.get(0)?,
                    parent_tag_id: r.get(1)?,
                    name: r.get(2)?,
                    icon: r.get(3)?,
                    color: r.get(4)?,
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn list_objects(&self, filter: &ObjectQueryFilter) -> Result<Vec<ObjectCardDto>, AppError> {
        let ids: Vec<String> = if let Some(ref project_id) = filter.project_id {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT o.id FROM objects o
                     JOIN project_objects po ON po.object_id = o.id
                     WHERE po.project_id = ?1 AND po.link_status = 'active' AND o.deleted_at IS NULL
                     ORDER BY po.sort_order ASC, o.created_at ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![project_id], |r| r.get(0))
                .map_err(map_sql_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)?
        } else if filter.inbox_only == Some(true) {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT o.id FROM objects o
                     WHERE o.deleted_at IS NULL
                       AND o.project_id = 'inbox'
                       AND NOT EXISTS (
                           SELECT 1 FROM project_objects po
                           WHERE po.object_id = o.id AND po.link_status IN ('archived', 'trashed')
                       )
                     ORDER BY o.updated_at DESC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], |r| r.get(0))
                .map_err(map_sql_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)?
        } else if let Some(ref tag_id) = filter.tag_id {
            let descendant_ids = self.descendant_tag_ids(tag_id)?;
            if descendant_ids.is_empty() {
                Vec::new()
            } else {
                let placeholders: Vec<String> =
                    (1..=descendant_ids.len()).map(|i| format!("?{i}")).collect();
                let sql = format!(
                    "SELECT DISTINCT o.id FROM objects o
                     JOIN object_tags ot ON ot.object_id = o.id
                     WHERE o.deleted_at IS NULL AND ot.tag_id IN ({})
                     ORDER BY o.updated_at DESC",
                    placeholders.join(",")
                );
                let mut stmt = self.conn.prepare(&sql).map_err(map_sql_err)?;
                let rows = stmt
                    .query_map(rusqlite::params_from_iter(descendant_ids.iter()), |r| {
                        r.get(0)
                    })
                    .map_err(map_sql_err)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)?
            }
        } else if filter.unread_comments_only == Some(true) {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT DISTINCT o.id FROM objects o
                     JOIN comments c ON c.object_id = o.id
                     WHERE o.deleted_at IS NULL
                       AND NOT EXISTS (
                           SELECT 1 FROM comment_reads cr WHERE cr.comment_id = c.id
                       )
                     ORDER BY o.updated_at DESC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], |r| r.get(0))
                .map_err(map_sql_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)?
        } else if let Some(obj_type) = filter.object_type {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id FROM objects
                     WHERE type = ?1 AND deleted_at IS NULL
                     ORDER BY updated_at DESC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![obj_type.as_str()], |r| r.get(0))
                .map_err(map_sql_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)?
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id FROM objects WHERE deleted_at IS NULL ORDER BY updated_at DESC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], |r| r.get(0))
                .map_err(map_sql_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)?
        };

        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let card = self.hydrate_object(&id)?;
            if let Some(ot) = filter.object_type {
                if card.object_type != ot {
                    continue;
                }
            }
            out.push(card);
        }
        Ok(out)
    }

    pub fn create_object(&self, input: CreateObjectInput) -> Result<ObjectCardDto, AppError> {
        let title = input.title.trim();
        if title.is_empty() && input.allow_empty_title != Some(true) {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                "empty_title",
            ));
        }

        let id = new_uuid();
        let now = now_unix_ts();
        let desc = input.description.unwrap_or_default();
        let priority = input.priority.unwrap_or(0).min(3);
        let reminders_json =
            serde_json::to_string(&input.reminders.unwrap_or_default()).unwrap_or_else(|_| "[]".into());
        let mut metadata = input.metadata.unwrap_or_else(|| serde_json::json!({}));
        if input.file_missing == Some(true) {
            if let Some(obj) = metadata.as_object_mut() {
                obj.insert("fileMissing".into(), serde_json::Value::Bool(true));
            }
        }
        if let Some(ref host) = input.host_or_login {
            if let Some(obj) = metadata.as_object_mut() {
                obj.insert("hostOrLogin".into(), serde_json::Value::String(host.clone()));
            }
        }
        let metadata_json = serde_json::to_string(&metadata).unwrap_or_else(|_| "{}".into());

        let initial_project_id: String = input
            .project_ids
            .as_ref()
            .and_then(|pids| {
                pids.iter()
                    .map(|p| p.trim())
                    .find(|p| !p.is_empty() && *p != "inbox")
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "inbox".to_string());

        self.conn
            .execute(
                "INSERT INTO objects (
                    id, type, title, description, priority, accent_color, custom_icon,
                    progress_pct, reminders_json, created_by, created_at, updated_at,
                    created_platform, parent_object_id, project_id, metadata_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'dionisiu', ?10, ?10, 'linux', ?11, ?12, ?13)",
                params![
                    id,
                    input.object_type.as_str(),
                    title,
                    desc,
                    priority as i32,
                    input.accent_color,
                    input.custom_icon,
                    input.progress_pct,
                    reminders_json,
                    now,
                    input.parent_object_id,
                    initial_project_id,
                    metadata_json,
                ],
            )
            .map_err(map_sql_err)?;

        match input.object_type {
            ObjectType::Task => {
                let status = input.status.unwrap_or(TaskStatus::Todo);
                let energy_kind = input.energy_kind.unwrap_or(EnergyKind::Neutral);
                let dur_for_energy = input.duration_min.unwrap_or(30);
                let energy_delta = input
                    .energy_value
                    .unwrap_or_else(|| calculate_energy_delta(dur_for_energy, energy_kind).1);

                self.conn
                    .execute(
                        "INSERT INTO tasks_ext (
                            object_id, status, schedule_state, deadline_ts, is_all_day,
                            has_fixed_time, scheduled_start_ts, scheduled_end_ts, duration_min,
                            energy_kind, energy_value, cost, priority_w
                         ) VALUES (?1, ?2, 'unscheduled', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0.5)",
                        params![
                            id,
                            status.as_str(),
                            input.deadline_ts,
                            input.is_all_day.unwrap_or(false) as i32,
                            input.has_fixed_time.unwrap_or(false) as i32,
                            input.scheduled_start_ts,
                            input.scheduled_end_ts,
                            input.duration_min.map(|d| d as i64),
                            energy_kind.as_str(),
                            energy_delta,
                            input.cost.unwrap_or(0.0),
                        ],
                    )
                    .map_err(map_sql_err)?;
            }
            ObjectType::Habit => {
                self.conn
                    .execute(
                        "INSERT INTO habits_ext (
                            object_id, rule_freq, current_streak, best_streak, week_log_json, target_duration_min
                         ) VALUES (?1, ?2, 0, 0, '[false,false,false,false,false,false,false]', ?3)",
                        params![
                            id,
                            input.rule_freq.unwrap_or_else(|| "daily".into()),
                            input.target_duration_min.unwrap_or(15) as i64,
                        ],
                    )
                    .map_err(map_sql_err)?;
            }
            ObjectType::Secret => {
                self.conn
                    .execute(
                        "INSERT INTO secrets_ext (object_id, encrypted_payload, require_biometrics, sync_to_cloud)
                         VALUES (?1, ?2, 1, 0)",
                        params![id, input.secret_payload.unwrap_or_default()],
                    )
                    .map_err(map_sql_err)?;
            }
            ObjectType::Transaction => {
                self.ensure_system_budget_nodes()?;
                let default_acc: String = self
                    .conn
                    .query_row(
                        "SELECT id FROM budget_nodes WHERE kind = 'account' ORDER BY sort_order ASC LIMIT 1",
                        [],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_sql_err)?
                    .unwrap_or_else(|| "sys-proj-income".to_string());
                self.conn
                    .execute(
                        "INSERT INTO budget_transactions (
                            object_id, from_node_id, to_node_id, amount, currency,
                            is_planned, planned_date, counterparty_name, tx_date, confirmed
                         ) VALUES (?1, ?2, 'sys-proj-expense', 0.0, 'UAH', 0, NULL, NULL, ?3, 1)",
                        params![id, default_acc, now],
                    )
                    .map_err(map_sql_err)?;
            }
            _ => {}
        }

        if let Some(ref pid) = input.parent_object_id {
            if pid != &id && !pid.trim().is_empty() {
                self.conn
                    .execute(
                        "INSERT OR IGNORE INTO object_relations (parent_id, child_id, created_at)
                         VALUES (?1, ?2, ?3)",
                        params![pid, id, now],
                    )
                    .map_err(map_sql_err)?;
            }
        }

        if let Some(project_ids) = input.project_ids {
            let valid_pids: Vec<String> = project_ids
                .into_iter()
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty() && p != "inbox")
                .collect();
            if !valid_pids.is_empty() {
                self.link_object_to_projects(&id, &valid_pids)?;
            }
        }
        if let Some(tag_ids) = input.tag_ids {
            for tid in tag_ids {
                self.conn
                    .execute(
                        "INSERT OR IGNORE INTO object_tags (object_id, tag_id) VALUES (?1, ?2)",
                        params![id, tid],
                    )
                    .map_err(map_sql_err)?;
            }
        }

        self.hydrate_object(&id)
    }

    pub fn update_object(&self, input: UpdateObjectInput) -> Result<ObjectCardDto, AppError> {
        let existing = self.hydrate_object(&input.id)?;
        let now = now_unix_ts();

        let title = match input.title {
            Some(ref t) => t.trim().to_string(),
            None => existing.title.clone(),
        };
        let desc = input.description.unwrap_or(existing.description);
        let priority = input.priority.unwrap_or(existing.priority).min(3);
        let accent_color = input.accent_color.unwrap_or(existing.accent_color);
        let custom_icon = input.custom_icon.unwrap_or(existing.custom_icon);
        let progress_pct = input.progress_pct.unwrap_or(existing.progress_pct);
        let reminders = input.reminders.unwrap_or(existing.reminders);
        let reminders_json = serde_json::to_string(&reminders).unwrap_or_else(|_| "[]".into());
        let parent_object_id = input.parent_object_id.unwrap_or(existing.parent_object_id);
        let metadata = input.metadata.unwrap_or(existing.metadata);
        let metadata_json = serde_json::to_string(&metadata).unwrap_or_else(|_| "{}".into());

        self.conn
            .execute(
                "UPDATE objects
                 SET title = ?1, description = ?2, priority = ?3, accent_color = ?4,
                     custom_icon = ?5, progress_pct = ?6, reminders_json = ?7,
                     parent_object_id = ?8, metadata_json = ?9, updated_at = ?10
                 WHERE id = ?11",
                params![
                    title,
                    desc,
                    priority as i32,
                    accent_color,
                    custom_icon,
                    progress_pct,
                    reminders_json,
                    parent_object_id,
                    metadata_json,
                    now,
                    input.id,
                ],
            )
            .map_err(map_sql_err)?;

        if existing.object_type == ObjectType::Task {
            if let Some(t) = existing.task {
                let status = input.status.unwrap_or(t.status);
                let deadline_ts = input.deadline_ts.unwrap_or(t.deadline_ts);
                let is_all_day = input.is_all_day.unwrap_or(t.is_all_day);
                let has_fixed_time = input.has_fixed_time.unwrap_or(t.has_fixed_time);
                let scheduled_start_ts = input.scheduled_start_ts.unwrap_or(t.scheduled_start_ts);
                let scheduled_end_ts = input.scheduled_end_ts.unwrap_or(t.scheduled_end_ts);
                let duration_min = input.duration_min.unwrap_or(t.duration_min);
                let energy_kind = input.energy_kind.unwrap_or(t.energy_kind);
                let cost = input.cost.unwrap_or(t.cost);
                let energy_val = input.energy_value.unwrap_or_else(|| {
                    calculate_energy_delta(duration_min.unwrap_or(30), energy_kind).1
                });

                self.conn
                    .execute(
                        "UPDATE tasks_ext
                         SET status = ?1, deadline_ts = ?2, is_all_day = ?3, has_fixed_time = ?4,
                             scheduled_start_ts = ?5, scheduled_end_ts = ?6, duration_min = ?7,
                             energy_kind = ?8, energy_value = ?9, cost = ?10
                         WHERE object_id = ?11",
                        params![
                            status.as_str(),
                            deadline_ts,
                            is_all_day as i32,
                            has_fixed_time as i32,
                            scheduled_start_ts,
                            scheduled_end_ts,
                            duration_min.map(|d| d as i64),
                            energy_kind.as_str(),
                            energy_val,
                            cost,
                            input.id,
                        ],
                    )
                    .map_err(map_sql_err)?;
            }
        }

        if let Some(tag_ids) = input.tag_ids {
            self.conn
                .execute("DELETE FROM object_tags WHERE object_id = ?1", params![input.id])
                .map_err(map_sql_err)?;
            for tid in tag_ids {
                self.conn
                    .execute(
                        "INSERT OR IGNORE INTO object_tags (object_id, tag_id) VALUES (?1, ?2)",
                        params![input.id, tid],
                    )
                    .map_err(map_sql_err)?;
            }
        }

        self.hydrate_object(&input.id)
    }

    pub fn update_task_status(
        &self,
        object_id: &str,
        status: TaskStatus,
    ) -> Result<ObjectCardDto, AppError> {
        let now = now_unix_ts();
        let changed = self
            .conn
            .execute(
                "UPDATE tasks_ext SET status = ?1 WHERE object_id = ?2",
                params![status.as_str(), object_id],
            )
            .map_err(map_sql_err)?;
        if changed == 0 {
            return Err(AppError::new(AppErrorCode::NotFound));
        }
        self.conn
            .execute(
                "UPDATE objects SET updated_at = ?1 WHERE id = ?2",
                params![now, object_id],
            )
            .map_err(map_sql_err)?;
        self.hydrate_object(object_id)
    }

    pub fn toggle_habit_day(
        &self,
        object_id: &str,
        day_index: usize,
    ) -> Result<ObjectCardDto, AppError> {
        if day_index >= 7 {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                "invalid_day_index",
            ));
        }
        let existing = self.hydrate_object(object_id)?;
        let mut habit = existing
            .habit
            .ok_or_else(|| AppError::new(AppErrorCode::InvalidOperation))?;

        habit.week_log[day_index] = !habit.week_log[day_index];
        // Recompute streak as consecutive trues ending at last checked day (or total trues in week)
        let active_count = habit.week_log.iter().filter(|&&b| b).count() as i32;
        let new_streak = if active_count == 0 {
            0
        } else {
            let mut streak = 0;
            for &b in habit.week_log.iter().rev() {
                if b {
                    streak += 1;
                } else if streak > 0 {
                    break;
                }
            }
            streak.max(active_count)
        };
        let best = habit.best_streak.max(new_streak);
        let json = serde_json::to_string(&habit.week_log.to_vec()).unwrap_or_else(|_| "[]".into());

        self.conn
            .execute(
                "UPDATE habits_ext SET week_log_json = ?1, current_streak = ?2, best_streak = ?3 WHERE object_id = ?4",
                params![json, new_streak, best, object_id],
            )
            .map_err(map_sql_err)?;
        self.hydrate_object(object_id)
    }

    pub fn link_object_to_projects(
        &self,
        object_id: &str,
        project_ids: &[String],
    ) -> Result<(), AppError> {
        let now = now_unix_ts();
        let valid_pids: Vec<&str> = project_ids
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty() && *p != "inbox")
            .collect();
        for pid in &valid_pids {
            self.conn
                .execute(
                    "INSERT INTO project_objects (project_id, object_id, sort_order, link_status, trashed_at)
                     VALUES (?1, ?2, ?3, 'active', NULL)
                     ON CONFLICT(project_id, object_id) DO UPDATE SET link_status = 'active', trashed_at = NULL",
                    params![pid, object_id, format!("0|{:010}:", now)],
                )
                .map_err(map_sql_err)?;
        }
        if let Some(last_pid) = valid_pids.last() {
            self.conn
                .execute(
                    "UPDATE objects SET project_id = ?1, updated_at = ?2 WHERE id = ?3",
                    params![last_pid, now, object_id],
                )
                .map_err(map_sql_err)?;
        }
        Ok(())
    }

    /// Assigns an object to strictly one project (`Some(project_id)`) or moves it to Inbox (`None` / `"inbox"`).
    /// Clears any prior project links inside a single transaction and keeps `objects.project_id` strictly synced.
    pub fn set_object_project(
        &self,
        object_id: &str,
        project_id: Option<&str>,
    ) -> Result<(), AppError> {
        let normalized = project_id
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "inbox");
        let target_project_col = normalized.unwrap_or("inbox");
        let now = now_unix_ts();
        let tx = self.conn.unchecked_transaction().map_err(map_sql_err)?;
        tx.execute(
            "DELETE FROM project_objects WHERE object_id = ?1",
            params![object_id],
        )
        .map_err(map_sql_err)?;
        if let Some(pid) = normalized {
            let exists: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM projects WHERE id = ?1 AND deleted_at IS NULL",
                    params![pid],
                    |r| r.get(0),
                )
                .map_err(map_sql_err)?;
            if exists == 0 {
                return Err(AppError::new(AppErrorCode::NotFound));
            }
            tx.execute(
                "INSERT INTO project_objects (project_id, object_id, sort_order, link_status, trashed_at)
                 VALUES (?1, ?2, ?3, 'active', NULL)",
                params![pid, object_id, format!("0|{:010}:", now)],
            )
            .map_err(map_sql_err)?;
        }
        tx.execute(
            "UPDATE objects SET project_id = ?1, updated_at = ?2 WHERE id = ?3",
            params![target_project_col, now, object_id],
        )
        .map_err(map_sql_err)?;
        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    pub fn list_object_projects(&self, object_id: &str) -> Result<Vec<ProjectLinkEntry>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.id, p.title, p.icon, p.color, po.link_status, po.trashed_at
                 FROM project_objects po
                 JOIN projects p ON p.id = po.project_id
                 WHERE po.object_id = ?1 AND p.deleted_at IS NULL
                 ORDER BY p.sort_order ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![object_id], |r| {
                let status_str: String = r.get(4)?;
                Ok(ProjectLinkEntry {
                    project_id: r.get(0)?,
                    project_title: r.get(1)?,
                    project_icon: r.get(2)?,
                    project_color: r.get(3)?,
                    link_status: LinkStatus::from_str(&status_str),
                    trashed_at: r.get(5)?,
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn archive_object_links(
        &self,
        object_id: &str,
        project_ids: &[String],
    ) -> Result<(), AppError> {
        for pid in project_ids {
            self.conn
                .execute(
                    "UPDATE project_objects SET link_status = 'archived', trashed_at = NULL
                     WHERE project_id = ?1 AND object_id = ?2",
                    params![pid, object_id],
                )
                .map_err(map_sql_err)?;
        }
        Ok(())
    }

    pub fn trash_object_links(
        &self,
        object_id: &str,
        project_ids: &[String],
    ) -> Result<(), AppError> {
        let now = now_unix_ts();
        for pid in project_ids {
            self.conn
                .execute(
                    "UPDATE project_objects SET link_status = 'trashed', trashed_at = ?1
                     WHERE project_id = ?2 AND object_id = ?3",
                    params![now, pid, object_id],
                )
                .map_err(map_sql_err)?;
        }
        Ok(())
    }

    pub fn restore_object_link(&self, object_id: &str, project_id: &str) -> Result<(), AppError> {
        self.conn
            .execute(
                "UPDATE project_objects SET link_status = 'active', trashed_at = NULL
                 WHERE project_id = ?1 AND object_id = ?2",
                params![project_id, object_id],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "UPDATE objects SET project_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![project_id, now_unix_ts(), object_id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn delete_object_link_permanently(
        &self,
        object_id: &str,
        project_id: &str,
    ) -> Result<(), AppError> {
        self.conn
            .execute(
                "DELETE FROM project_objects WHERE project_id = ?1 AND object_id = ?2",
                params![project_id, object_id],
            )
            .map_err(map_sql_err)?;
        let active_rem: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM project_objects WHERE object_id = ?1 AND link_status = 'active'",
                params![object_id],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        if active_rem == 0 {
            self.conn
                .execute(
                    "UPDATE objects SET project_id = 'inbox', updated_at = ?1 WHERE id = ?2",
                    params![now_unix_ts(), object_id],
                )
                .map_err(map_sql_err)?;
        }
        Ok(())
    }

    pub fn delete_object_from_device(&self, object_id: &str) -> Result<(), AppError> {
        self.conn
            .execute("DELETE FROM objects WHERE id = ?1", params![object_id])
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn list_archived_or_trashed(
        &self,
        status: LinkStatus,
    ) -> Result<Vec<TrashedOrArchivedEntry>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT po.project_id, p.title, po.link_status, po.trashed_at, po.object_id
                 FROM project_objects po
                 JOIN projects p ON p.id = po.project_id
                 JOIN objects o ON o.id = po.object_id
                 WHERE po.link_status = ?1 AND p.deleted_at IS NULL AND o.deleted_at IS NULL
                 ORDER BY COALESCE(po.trashed_at, o.updated_at) DESC",
            )
            .map_err(map_sql_err)?;

        let rows = stmt
            .query_map(params![status.as_str()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for (pid, ptitle, st, trashed_at, oid) in rows {
            let object = self.hydrate_object(&oid)?;
            out.push(TrashedOrArchivedEntry {
                project_id: pid,
                project_title: ptitle,
                link_status: LinkStatus::from_str(&st),
                trashed_at,
                object,
            });
        }
        Ok(out)
    }

    pub fn add_comment(
        &self,
        object_id: &str,
        author_id: &str,
        body: &str,
    ) -> Result<CommentDto, AppError> {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                "empty_comment",
            ));
        }
        let id = new_uuid();
        let now = now_unix_ts();
        self.conn
            .execute(
                "INSERT INTO comments (id, object_id, author_id, body, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, object_id, author_id, trimmed, now],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "INSERT OR IGNORE INTO comment_reads (comment_id, user_id, read_at) VALUES (?1, ?2, ?3)",
                params![id, author_id, now],
            )
            .map_err(map_sql_err)?;
        Ok(CommentDto {
            id,
            object_id: object_id.to_string(),
            author_id: author_id.to_string(),
            body: trimmed.to_string(),
            created_at: now,
            is_unread: false,
        })
    }

    pub fn list_comments(&self, object_id: &str) -> Result<Vec<CommentDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT c.id, c.object_id, c.author_id, c.body, c.created_at,
                        NOT EXISTS(SELECT 1 FROM comment_reads cr WHERE cr.comment_id = c.id) AS is_unread
                 FROM comments c
                 WHERE c.object_id = ?1
                 ORDER BY c.created_at ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![object_id], |r| {
                Ok(CommentDto {
                    id: r.get(0)?,
                    object_id: r.get(1)?,
                    author_id: r.get(2)?,
                    body: r.get(3)?,
                    created_at: r.get(4)?,
                    is_unread: r.get::<_, i32>(5)? != 0,
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn search_objects(
        &self,
        query: &str,
        object_type: Option<ObjectType>,
    ) -> Result<Vec<ObjectCardDto>, AppError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.list_objects(&ObjectQueryFilter {
                object_type,
                ..Default::default()
            });
        }

        // Escape FTS5 special characters by wrapping tokens in quotes with prefix wildcard
        let fts_terms: Vec<String> = trimmed
            .split_whitespace()
            .map(|w| format!("\"{}\"*", w.replace('"', "")))
            .collect();
        let fts_query = fts_terms.join(" ");

        let ids: Vec<String> = if let Some(ot) = object_type {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT o.id FROM objects o
                     JOIN objects_fts fts ON fts.rowid = o.rowid
                     WHERE objects_fts MATCH ?1 AND o.type = ?2 AND o.deleted_at IS NULL
                     ORDER BY rank",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![fts_query, ot.as_str()], |r| r.get(0))
                .map_err(map_sql_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)?
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT o.id FROM objects o
                     JOIN objects_fts fts ON fts.rowid = o.rowid
                     WHERE objects_fts MATCH ?1 AND o.deleted_at IS NULL
                     ORDER BY rank",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![fts_query], |r| r.get(0))
                .map_err(map_sql_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)?
        };

        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.push(self.hydrate_object(&id)?);
        }
        Ok(out)
    }

    pub fn list_child_objects(&self, parent_object_id: &str) -> Result<Vec<ObjectCardDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT DISTINCT o.id FROM objects o
                 LEFT JOIN object_relations r ON r.child_id = o.id
                 WHERE o.deleted_at IS NULL
                   AND (r.parent_id = ?1 OR o.parent_object_id = ?1)
                 ORDER BY o.created_at ASC",
            )
            .map_err(map_sql_err)?;
        let ids: Vec<String> = stmt
            .query_map(params![parent_object_id], |r| r.get(0))
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.push(self.hydrate_object(&id)?);
        }
        Ok(out)
    }

    pub fn link_object_relation(&self, parent_id: &str, child_id: &str) -> Result<(), AppError> {
        if parent_id == child_id || parent_id.trim().is_empty() || child_id.trim().is_empty() {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                "invalid_relation",
            ));
        }
        let now = now_unix_ts();
        self.conn
            .execute(
                "INSERT INTO object_relations (parent_id, child_id, source, created_at)
                 VALUES (?1, ?2, 'manual', ?3)
                 ON CONFLICT(parent_id, child_id) DO UPDATE SET source = 'manual'",
                params![parent_id, child_id, now],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "UPDATE objects SET updated_at = ?1 WHERE id IN (?2, ?3)",
                params![now, parent_id, child_id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn sync_object_mentions(
        &self,
        source_id: &str,
        mentioned_target_ids: &[String],
    ) -> Result<(), AppError> {
        let now = now_unix_ts();
        let tx = self.conn.unchecked_transaction().map_err(map_sql_err)?;
        {
            let mut desired: std::collections::HashSet<&str> = std::collections::HashSet::new();
            for tid in mentioned_target_ids {
                let t = tid.trim();
                if !t.is_empty() && t != source_id {
                    desired.insert(t);
                }
            }

            let mut existing_stmt = tx
                .prepare("SELECT child_id FROM object_relations WHERE parent_id = ?1 AND source = 'mention'")
                .map_err(map_sql_err)?;
            let existing_mentions: Vec<String> = existing_stmt
                .query_map(params![source_id], |r| r.get(0))
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;

            for old_child in existing_mentions {
                if !desired.contains(old_child.as_str()) {
                    tx.execute(
                        "DELETE FROM object_relations WHERE parent_id = ?1 AND child_id = ?2 AND source = 'mention'",
                        params![source_id, old_child],
                    )
                    .map_err(map_sql_err)?;
                    tx.execute(
                        "DELETE FROM graph_edges WHERE source_id = ?1 AND target_id = ?2 AND relation_type = 'References'",
                        params![source_id, old_child],
                    )
                    .map_err(map_sql_err)?;
                }
            }

            for target_id in desired {
                tx.execute(
                    "INSERT OR IGNORE INTO object_relations (parent_id, child_id, source, created_at)
                     VALUES (?1, ?2, 'mention', ?3)",
                    params![source_id, target_id, now],
                )
                .map_err(map_sql_err)?;
                tx.execute(
                    "INSERT OR IGNORE INTO graph_edges (source_id, target_id, relation_type, w_sem)
                     VALUES (?1, ?2, 'References', 0.85)",
                    params![source_id, target_id],
                )
                .map_err(map_sql_err)?;
            }
        }
        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    pub fn load_knowledge_graph(&self) -> Result<KnowledgeGraph, AppError> {
        let mut kg = KnowledgeGraph::new();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT g.source_id, g.target_id, g.relation_type, g.w_sem
                 FROM graph_edges g
                 JOIN objects s ON s.id = g.source_id
                 JOIN objects t ON t.id = g.target_id
                 WHERE s.deleted_at IS NULL AND t.deleted_at IS NULL",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, f64>(3)?,
                ))
            })
            .map_err(map_sql_err)?;
        for row in rows {
            let (src, dst, rel_str, weight) = row.map_err(map_sql_err)?;
            let rel = match rel_str.as_str() {
                "Blocks" => EdgeRelation::Blocks,
                "DependsOn" => EdgeRelation::DependsOn,
                "GoalAligned" => EdgeRelation::GoalAligned,
                _ => EdgeRelation::References,
            };
            kg.add_edge(&src, &dst, rel, weight);
        }
        Ok(kg)
    }

    pub fn unlink_object_relation(&self, parent_id: &str, child_id: &str) -> Result<(), AppError> {
        let now = now_unix_ts();
        self.conn
            .execute(
                "DELETE FROM object_relations WHERE parent_id = ?1 AND child_id = ?2",
                params![parent_id, child_id],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "UPDATE objects SET parent_object_id = NULL, updated_at = ?1
                 WHERE id = ?2 AND parent_object_id = ?3",
                params![now, child_id, parent_id],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "UPDATE objects SET updated_at = ?1 WHERE id = ?2",
                params![now, parent_id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn list_object_relations(&self, object_id: &str) -> Result<ObjectRelationsDto, AppError> {
        let mut p_stmt = self
            .conn
            .prepare(
                "SELECT o.id FROM objects o
                 JOIN object_relations r ON r.parent_id = o.id
                 WHERE r.child_id = ?1 AND o.deleted_at IS NULL
                 ORDER BY r.created_at DESC, o.created_at ASC",
            )
            .map_err(map_sql_err)?;
        let parent_ids: Vec<String> = p_stmt
            .query_map(params![object_id], |r| r.get(0))
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut c_stmt = self
            .conn
            .prepare(
                "SELECT o.id FROM objects o
                 JOIN object_relations r ON r.child_id = o.id
                 WHERE r.parent_id = ?1 AND o.deleted_at IS NULL
                 ORDER BY r.created_at ASC, o.created_at ASC",
            )
            .map_err(map_sql_err)?;
        let child_ids: Vec<String> = c_stmt
            .query_map(params![object_id], |r| r.get(0))
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut parents = Vec::with_capacity(parent_ids.len());
        for pid in parent_ids {
            parents.push(self.hydrate_object(&pid)?);
        }
        let mut children = Vec::with_capacity(child_ids.len());
        for cid in child_ids {
            children.push(self.hydrate_object(&cid)?);
        }
        Ok(ObjectRelationsDto { parents, children })
    }

    pub fn list_all_object_relations(&self) -> Result<Vec<ObjectRelationEdgeDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT r.parent_id, r.child_id
                 FROM object_relations r
                 JOIN objects p ON p.id = r.parent_id
                 JOIN objects c ON c.id = r.child_id
                 WHERE p.deleted_at IS NULL AND c.deleted_at IS NULL AND r.parent_id != r.child_id
                 UNION
                 SELECT c.parent_object_id AS parent_id, c.id AS child_id
                 FROM objects c
                 JOIN objects p ON p.id = c.parent_object_id
                 WHERE c.parent_object_id IS NOT NULL
                   AND c.deleted_at IS NULL
                   AND p.deleted_at IS NULL
                   AND c.parent_object_id != c.id
                 UNION
                 SELECT g.source_id AS parent_id, g.target_id AS child_id
                 FROM graph_edges g
                 JOIN objects s ON s.id = g.source_id
                 JOIN objects t ON t.id = g.target_id
                 WHERE s.deleted_at IS NULL AND t.deleted_at IS NULL AND g.source_id != g.target_id
                 ORDER BY parent_id ASC, child_id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ObjectRelationEdgeDto {
                    parent_id: r.get(0)?,
                    child_id: r.get(1)?,
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn attach_local_file(
        &self,
        object_id: &str,
        file_id: &str,
        original_name: &str,
        ext: &str,
        size_bytes: i64,
        local_path: &str,
        is_image: bool,
    ) -> Result<ObjectCardDto, AppError> {
        let existing = self.hydrate_object(object_id)?;
        let now = now_unix_ts();

        self.conn
            .execute(
                "INSERT INTO files (id, blake3_hash, original_name, ext, size_bytes, s3_key)
                 VALUES (?1, '', ?2, ?3, ?4, NULL)",
                params![file_id, original_name, ext, size_bytes],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO local_cache (file_id, local_path, status, last_accessed_at, access_count, is_pinned, relevance_score)
                 VALUES (?1, ?2, 'ready', ?3, 1, 1, 1.0)",
                params![file_id, local_path, now],
            )
            .map_err(map_sql_err)?;

        let size_label = if size_bytes >= 1_048_576 {
            format!("{:.1} MB", size_bytes as f64 / 1_048_576.0)
        } else if size_bytes >= 1024 {
            format!("{:.0} KB", size_bytes as f64 / 1024.0)
        } else {
            format!("{size_bytes} B")
        };

        let mut meta = existing.metadata;
        if let Some(map) = meta.as_object_mut() {
            map.insert("ext".into(), serde_json::Value::String(ext.to_string()));
            map.insert("sizeBytes".into(), serde_json::Value::Number(size_bytes.into()));
            map.insert("sizeLabel".into(), serde_json::Value::String(size_label));
            map.insert("isImage".into(), serde_json::Value::Bool(is_image));
            map.insert("fileMissing".into(), serde_json::Value::Bool(false));
            map.insert(
                "originalName".into(),
                serde_json::Value::String(original_name.to_string()),
            );
        }
        let meta_json = serde_json::to_string(&meta).unwrap_or_else(|_| "{}".into());

        let new_title = if existing.title.trim().is_empty() {
            let stem = original_name
                .rsplit_once('.')
                .map(|(s, _)| s)
                .unwrap_or(original_name);
            stem.to_string()
        } else {
            existing.title
        };

        self.conn
            .execute(
                "UPDATE objects SET file_id = ?1, title = ?2, metadata_json = ?3, updated_at = ?4 WHERE id = ?5",
                params![file_id, new_title, meta_json, now, object_id],
            )
            .map_err(map_sql_err)?;

        self.hydrate_object(object_id)
    }

    pub fn get_local_file_path(&self, file_id: &str) -> Result<(String, String), AppError> {
        self.conn
            .query_row(
                "SELECT lc.local_path, f.ext
                 FROM local_cache lc
                 JOIN files f ON f.id = lc.file_id
                 WHERE lc.file_id = ?1",
                params![file_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| AppError::new(AppErrorCode::NotFound))
    }
}
