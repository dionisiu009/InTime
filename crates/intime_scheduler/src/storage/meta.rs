use std::collections::HashSet;

use intime_core::{
    AppError, AppErrorCode, BufferItemDto, BufferOperation, CollectionDto, EnergyKind, NavStateDto,
    ObjectType, PinnedEntityType, PinnedItemDto, PomodoroStatsDto, ScheduleSlotDto, SlotType,
    TagDto, TaskStatus, ToolConfigDto,
};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;

use crate::scheduler::energy::{calibrate_k_err, PomodoroRecord};
use crate::scheduler::scoring::{SchedulableTask, TaskCashflow};

use super::{map_sql_err, new_uuid, now_unix_ts, LocalStorage};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTagInput {
    pub parent_tag_id: Option<String>,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
}

fn default_tool_visual(tool_id: &str) -> (&'static str, &'static str) {
    match tool_id {
        "tasks" => ("calendar", "#FF7A00"),
        "focus" => ("timer", "#F5B731"),
        "budget" => ("wallet", "#6BD968"),
        "graph" => ("waypoints", "#A78BFA"),
        "tests" => ("activity", "#38BDF8"),
        "search" => ("search", "#4B8BFF"),
        "unread_comments" => ("message-square-dot", "#38BDF8"),
        "archive" => ("archive", "#8E8E93"),
        "trash" => ("trash-2", "#EF4444"),
        _ => ("circle-dot", "#FF7A00"),
    }
}

fn object_type_visual(ot: ObjectType) -> (&'static str, &'static str) {
    match ot {
        ObjectType::Task => ("check-square", "#FF7A00"),
        ObjectType::Note => ("file-text", "#4B8BFF"),
        ObjectType::Habit => ("flame", "#6BD968"),
        ObjectType::Person => ("user", "#A78BFA"),
        ObjectType::Transaction => ("banknote", "#F5B731"),
        ObjectType::File => ("file", "#38BDF8"),
        ObjectType::Meeting => ("users", "#38BDF8"),
        ObjectType::VoiceNote => ("mic", "#FF7A00"),
        ObjectType::Link => ("link-2", "#4B8BFF"),
        ObjectType::SignificantDate => ("calendar-heart", "#F5B731"),
        ObjectType::Book => ("book-open", "#6BD968"),
        ObjectType::Secret => ("lock", "#A78BFA"),
    }
}

impl LocalStorage {
    pub fn list_tags(&self) -> Result<Vec<TagDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, parent_tag_id, name, icon, color FROM tags ORDER BY name ASC")
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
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

    /// Recursive hierarchy query using SQLite `WITH RECURSIVE` (Section 8.2).
    pub fn descendant_tag_ids(&self, root_tag_id: &str) -> Result<Vec<String>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "WITH RECURSIVE tag_tree(id) AS (
                    SELECT id FROM tags WHERE id = ?1
                    UNION ALL
                    SELECT t.id FROM tags t
                    JOIN tag_tree tt ON t.parent_tag_id = tt.id
                 )
                 SELECT id FROM tag_tree",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![root_tag_id], |r| r.get(0))
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn create_tag(&self, input: CreateTagInput) -> Result<TagDto, AppError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                "empty_tag_name",
            ));
        }
        let id = new_uuid();
        self.conn
            .execute(
                "INSERT INTO tags (id, parent_tag_id, name, icon, color) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, input.parent_tag_id, name, input.icon, input.color],
            )
            .map_err(map_sql_err)?;
        Ok(TagDto {
            id,
            parent_tag_id: input.parent_tag_id,
            name: name.to_string(),
            icon: input.icon,
            color: input.color,
        })
    }

    pub fn list_collections(&self) -> Result<Vec<CollectionDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, icon, color, filter_ast_json, sort_config_json FROM collections ORDER BY name ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                let f_str: String = r.get(4)?;
                let s_str: String = r.get(5)?;
                Ok(CollectionDto {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    icon: r.get(2)?,
                    color: r.get(3)?,
                    filter_ast: serde_json::from_str(&f_str).unwrap_or_else(|_| serde_json::json!({})),
                    sort_config: serde_json::from_str(&s_str).unwrap_or_else(|_| serde_json::json!({})),
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn list_tool_configs(&self) -> Result<Vec<ToolConfigDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT tool_id, icon, color, sort_order FROM tool_configs ORDER BY sort_order ASC")
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ToolConfigDto {
                    tool_id: r.get(0)?,
                    icon: r.get(1)?,
                    color: r.get(2)?,
                    sort_order: r.get(3)?,
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn update_tool_config(
        &self,
        tool_id: &str,
        icon: &str,
        color: &str,
    ) -> Result<ToolConfigDto, AppError> {
        self.conn
            .execute(
                "INSERT INTO tool_configs (tool_id, icon, color, sort_order) VALUES (?1, ?2, ?3, 99)
                 ON CONFLICT(tool_id) DO UPDATE SET icon = excluded.icon, color = excluded.color",
                params![tool_id, icon, color],
            )
            .map_err(map_sql_err)?;
        let row = self
            .conn
            .query_row(
                "SELECT tool_id, icon, color, sort_order FROM tool_configs WHERE tool_id = ?1",
                params![tool_id],
                |r| {
                    Ok(ToolConfigDto {
                        tool_id: r.get(0)?,
                        icon: r.get(1)?,
                        color: r.get(2)?,
                        sort_order: r.get(3)?,
                    })
                },
            )
            .map_err(map_sql_err)?;
        Ok(row)
    }

    fn resolve_tool_visual(&self, tool_id: &str) -> Result<(String, String), AppError> {
        let row = self
            .conn
            .query_row(
                "SELECT icon, color FROM tool_configs WHERE tool_id = ?1",
                params![tool_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?;
        if let Some(pair) = row {
            return Ok(pair);
        }
        let (ic, col) = default_tool_visual(tool_id);
        Ok((ic.to_string(), col.to_string()))
    }

    fn resolve_nav_item(
        &self,
        id: String,
        entity_type: PinnedEntityType,
        entity_id: String,
        sort_order: i32,
    ) -> Result<Option<PinnedItemDto>, AppError> {
        let (label, icon, color) = match entity_type {
            PinnedEntityType::Tool => {
                let (ic, col) = self.resolve_tool_visual(&entity_id)?;
                (entity_id.clone(), Some(ic), Some(col))
            }
            PinnedEntityType::ObjectType => {
                let Some(ot) = ObjectType::from_str(&entity_id) else {
                    return Ok(None);
                };
                let (ic, col) = object_type_visual(ot);
                (entity_id.clone(), Some(ic.to_string()), Some(col.to_string()))
            }
            PinnedEntityType::Project => {
                if let Ok(p) = self.get_project(&entity_id) {
                    (p.title, p.icon, p.color)
                } else {
                    return Ok(None);
                }
            }
            PinnedEntityType::Object => {
                if let Ok(o) = self.hydrate_object(&entity_id) {
                    let (def_ic, def_col) = object_type_visual(o.object_type);
                    (
                        o.title,
                        o.custom_icon.or_else(|| Some(def_ic.to_string())),
                        o.accent_color.or_else(|| Some(def_col.to_string())),
                    )
                } else {
                    return Ok(None);
                }
            }
            PinnedEntityType::Tag => {
                let row = self
                    .conn
                    .query_row(
                        "SELECT name, icon, color FROM tags WHERE id = ?1",
                        params![entity_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(map_sql_err)?;
                if let Some(res) = row {
                    res
                } else {
                    return Ok(None);
                }
            }
            PinnedEntityType::Collection => {
                let row = self
                    .conn
                    .query_row(
                        "SELECT name, icon, color FROM collections WHERE id = ?1",
                        params![entity_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(map_sql_err)?;
                if let Some(res) = row {
                    res
                } else {
                    return Ok(None);
                }
            }
        };

        Ok(Some(PinnedItemDto {
            id,
            entity_type,
            entity_id,
            label,
            icon,
            color,
            sort_order,
        }))
    }

    pub fn list_bottom_bar(&self) -> Result<Vec<PinnedItemDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT slot_index, entity_type, entity_id FROM bottom_bar_items ORDER BY slot_index ASC")
            .map_err(map_sql_err)?;
        let raw_rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i32>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut out = Vec::new();
        for (slot_index, et_str, entity_id) in raw_rows {
            let Some(entity_type) = PinnedEntityType::from_str(&et_str) else {
                continue;
            };
            if let Some(item) = self.resolve_nav_item(
                format!("slot-{}", slot_index),
                entity_type,
                entity_id,
                slot_index,
            )? {
                out.push(item);
            }
        }
        Ok(out)
    }

    pub fn list_pinned(&self) -> Result<Vec<PinnedItemDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.id, p.entity_type, p.entity_id, p.sort_order
                 FROM pinned_items p
                 WHERE NOT EXISTS (
                     SELECT 1 FROM bottom_bar_items b
                     WHERE b.entity_type = p.entity_type AND b.entity_id = p.entity_id
                 )
                 ORDER BY p.sort_order ASC",
            )
            .map_err(map_sql_err)?;
        let raw_rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i32>(3)?,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut out = Vec::new();
        for (id, et_str, entity_id, sort_order) in raw_rows {
            let Some(entity_type) = PinnedEntityType::from_str(&et_str) else {
                continue;
            };
            if let Some(item) = self.resolve_nav_item(id, entity_type, entity_id, sort_order)? {
                out.push(item);
            }
        }
        Ok(out)
    }

    pub fn pin_entity(
        &self,
        entity_type: PinnedEntityType,
        entity_id: &str,
    ) -> Result<Vec<PinnedItemDto>, AppError> {
        // Do not duplicate an item that is already docked in the bottom bar
        let in_bottom: bool = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM bottom_bar_items WHERE entity_type = ?1 AND entity_id = ?2)",
                params![entity_type.as_str(), entity_id],
                |r| r.get::<_, i32>(0),
            )
            .map_err(map_sql_err)?
            != 0;
        if in_bottom {
            return self.list_pinned();
        }
        let id = new_uuid();
        let max_order: i32 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM pinned_items",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "INSERT OR IGNORE INTO pinned_items (id, entity_type, entity_id, sort_order)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, entity_type.as_str(), entity_id, max_order + 1],
            )
            .map_err(map_sql_err)?;
        self.list_pinned()
    }

    pub fn reorder_pinned(&mut self, ordered_ids: &[String]) -> Result<Vec<PinnedItemDto>, AppError> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        {
            let mut stmt = tx
                .prepare("UPDATE pinned_items SET sort_order = ?1 WHERE id = ?2")
                .map_err(map_sql_err)?;
            for (idx, id) in ordered_ids.iter().enumerate() {
                stmt.execute(params![(idx + 1) as i32, id])
                    .map_err(map_sql_err)?;
            }
        }
        tx.commit().map_err(map_sql_err)?;
        self.list_pinned()
    }

    pub fn swap_pinned_with_bottom_bar(
        &mut self,
        pinned_id: &str,
        bottom_slot_index: i32,
    ) -> Result<NavStateDto, AppError> {
        let pinned_row = self
            .conn
            .query_row(
                "SELECT entity_type, entity_id FROM pinned_items WHERE id = ?1",
                params![pinned_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| AppError::new(AppErrorCode::NotFound))?;

        let bottom_row = self
            .conn
            .query_row(
                "SELECT entity_type, entity_id FROM bottom_bar_items WHERE slot_index = ?1",
                params![bottom_slot_index],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| AppError::new(AppErrorCode::NotFound))?;

        let tx = self.conn.transaction().map_err(map_sql_err)?;
        tx.execute(
            "UPDATE bottom_bar_items SET entity_type = ?1, entity_id = ?2 WHERE slot_index = ?3",
            params![pinned_row.0, pinned_row.1, bottom_slot_index],
        )
        .map_err(map_sql_err)?;
        tx.execute(
            "UPDATE pinned_items SET entity_type = ?1, entity_id = ?2 WHERE id = ?3",
            params![bottom_row.0, bottom_row.1, pinned_id],
        )
        .map_err(map_sql_err)?;
        tx.commit().map_err(map_sql_err)?;

        Ok(NavStateDto {
            bottom_bar: self.list_bottom_bar()?,
            pinned: self.list_pinned()?,
        })
    }

    pub fn set_bottom_bar_slot(
        &mut self,
        slot_index: i32,
        entity_type: PinnedEntityType,
        entity_id: &str,
    ) -> Result<NavStateDto, AppError> {
        let et_str = entity_type.as_str();
        // If already in another bottom bar slot, swap those two bottom slots
        let existing_slot: Option<i32> = self
            .conn
            .query_row(
                "SELECT slot_index FROM bottom_bar_items WHERE entity_type = ?1 AND entity_id = ?2",
                params![et_str, entity_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;

        if let Some(other_slot) = existing_slot {
            if other_slot == slot_index {
                return Ok(NavStateDto {
                    bottom_bar: self.list_bottom_bar()?,
                    pinned: self.list_pinned()?,
                });
            }
            let target_row: (String, String) = self
                .conn
                .query_row(
                    "SELECT entity_type, entity_id FROM bottom_bar_items WHERE slot_index = ?1",
                    params![slot_index],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(map_sql_err)?;
            let tx = self.conn.transaction().map_err(map_sql_err)?;
            tx.execute(
                "UPDATE bottom_bar_items SET entity_type = ?1, entity_id = ?2 WHERE slot_index = ?3",
                params![et_str, entity_id, slot_index],
            )
            .map_err(map_sql_err)?;
            tx.execute(
                "UPDATE bottom_bar_items SET entity_type = ?1, entity_id = ?2 WHERE slot_index = ?3",
                params![target_row.0, target_row.1, other_slot],
            )
            .map_err(map_sql_err)?;
            tx.commit().map_err(map_sql_err)?;
            return Ok(NavStateDto {
                bottom_bar: self.list_bottom_bar()?,
                pinned: self.list_pinned()?,
            });
        }

        // If it is in pinned_items, swap cleanly
        let pinned_id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM pinned_items WHERE entity_type = ?1 AND entity_id = ?2",
                params![et_str, entity_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;

        if let Some(pid) = pinned_id {
            return self.swap_pinned_with_bottom_bar(&pid, slot_index);
        }

        // Coming from Space: displace old bottom slot into pinned_items, dock new item
        let old_row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT entity_type, entity_id FROM bottom_bar_items WHERE slot_index = ?1",
                params![slot_index],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?;

        self.conn
            .execute(
                "INSERT INTO bottom_bar_items (slot_index, entity_type, entity_id) VALUES (?1, ?2, ?3)
                 ON CONFLICT(slot_index) DO UPDATE SET entity_type = excluded.entity_type, entity_id = excluded.entity_id",
                params![slot_index, et_str, entity_id],
            )
            .map_err(map_sql_err)?;

        if let Some((old_et, old_eid)) = old_row {
            let max_order: i32 = self
                .conn
                .query_row(
                    "SELECT COALESCE(MAX(sort_order), 0) FROM pinned_items",
                    [],
                    |r| r.get(0),
                )
                .map_err(map_sql_err)?;
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO pinned_items (id, entity_type, entity_id, sort_order) VALUES (?1, ?2, ?3, ?4)",
                    params![new_uuid(), old_et, old_eid, max_order + 1],
                )
                .map_err(map_sql_err)?;
        }

        Ok(NavStateDto {
            bottom_bar: self.list_bottom_bar()?,
            pinned: self.list_pinned()?,
        })
    }

    pub fn unpin_entity(
        &self,
        entity_type: PinnedEntityType,
        entity_id: &str,
    ) -> Result<Vec<PinnedItemDto>, AppError> {
        self.conn
            .execute(
                "DELETE FROM pinned_items WHERE entity_type = ?1 AND entity_id = ?2",
                params![entity_type.as_str(), entity_id],
            )
            .map_err(map_sql_err)?;
        self.list_pinned()
    }

    pub fn list_buffer(&self) -> Result<Vec<BufferItemDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT b.id, b.object_id, b.source_project_id, p.title, b.operation, b.created_at
                 FROM buffer_items b
                 LEFT JOIN projects p ON p.id = b.source_project_id
                 ORDER BY b.created_at DESC",
            )
            .map_err(map_sql_err)?;
        let raw_rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut out = Vec::new();
        for (id, oid, spid, sptitle, op_str, created_at) in raw_rows {
            if let Ok(object) = self.hydrate_object(&oid) {
                out.push(BufferItemDto {
                    id,
                    object,
                    source_project_id: spid,
                    source_project_title: sptitle,
                    operation: BufferOperation::from_str(&op_str),
                    created_at,
                });
            }
        }
        Ok(out)
    }

    pub fn add_to_buffer(
        &self,
        object_ids: &[String],
        source_project_id: Option<&str>,
        operation: BufferOperation,
    ) -> Result<Vec<BufferItemDto>, AppError> {
        let now = now_unix_ts();
        for oid in object_ids {
            // Avoid duplicate entry for same object+operation
            self.conn
                .execute(
                    "DELETE FROM buffer_items WHERE object_id = ?1",
                    params![oid],
                )
                .map_err(map_sql_err)?;
            self.conn
                .execute(
                    "INSERT INTO buffer_items (id, object_id, source_project_id, operation, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![new_uuid(), oid, source_project_id, operation.as_str(), now],
                )
                .map_err(map_sql_err)?;
        }
        self.list_buffer()
    }

    pub fn paste_from_buffer(
        &self,
        buffer_item_id: &str,
        target_project_id: &str,
    ) -> Result<Vec<BufferItemDto>, AppError> {
        let item = self
            .conn
            .query_row(
                "SELECT object_id, source_project_id, operation FROM buffer_items WHERE id = ?1",
                params![buffer_item_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| AppError::new(AppErrorCode::NotFound))?;

        let (object_id, source_project_id, op_str) = item;
        self.link_object_to_projects(&object_id, &[target_project_id.to_string()])?;

        if BufferOperation::from_str(&op_str) == BufferOperation::Cut {
            if let Some(spid) = source_project_id {
                if spid != target_project_id {
                    self.delete_object_link_permanently(&object_id, &spid)?;
                }
            }
        }

        self.conn
            .execute("DELETE FROM buffer_items WHERE id = ?1", params![buffer_item_id])
            .map_err(map_sql_err)?;
        self.list_buffer()
    }

    pub fn remove_from_buffer(&self, buffer_item_id: &str) -> Result<Vec<BufferItemDto>, AppError> {
        self.conn
            .execute("DELETE FROM buffer_items WHERE id = ?1", params![buffer_item_id])
            .map_err(map_sql_err)?;
        self.list_buffer()
    }

    pub fn record_pomodoro_session(
        &self,
        task_object_id: Option<&str>,
        t_planned: f64,
        t_actual: f64,
        interruptions: u32,
    ) -> Result<PomodoroStatsDto, AppError> {
        let now = now_unix_ts();
        self.conn
            .execute(
                "INSERT INTO pomodoro_sessions (id, task_object_id, t_planned, t_actual, interruptions, ended_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![new_uuid(), task_object_id, t_planned, t_actual, interruptions as i64, now],
            )
            .map_err(map_sql_err)?;
        self.get_pomodoro_stats()
    }

    pub fn list_pomodoro_records(&self) -> Result<Vec<PomodoroRecord>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT COALESCE(task_object_id, ''), t_planned, t_actual, interruptions
                 FROM pomodoro_sessions ORDER BY ended_at DESC LIMIT 100",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PomodoroRecord {
                    task_id: r.get(0)?,
                    planned_minutes: r.get(1)?,
                    actual_minutes: r.get(2)?,
                    interruptions: r.get::<_, i64>(3)?.max(0) as u32,
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn get_pomodoro_stats(&self) -> Result<PomodoroStatsDto, AppError> {
        let records = self.list_pomodoro_records()?;
        let (k_hat, _) = calibrate_k_err(&records, 1.15, 3.0);
        let last_ended: Option<i64> = self
            .conn
            .query_row("SELECT MAX(ended_at) FROM pomodoro_sessions", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        Ok(PomodoroStatsDto {
            total_sessions: records.len() as i64,
            global_k_err: k_hat,
            last_session_ended_at: last_ended,
        })
    }

    pub fn replace_schedule_slots(&mut self, slots: &[ScheduleSlotDto]) -> Result<(), AppError> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        tx.execute("DELETE FROM schedule_slots", [])
            .map_err(map_sql_err)?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO schedule_slots (
                        id, start_minute, end_minute, slot_type, ref_id, title,
                        is_hard, buffer_after_minutes, energy_kind, energy_delta, project_id, parent_object_id
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .map_err(map_sql_err)?;
            for s in slots {
                let st = match s.slot_type {
                    SlotType::FixedEvent => "fixed_event",
                    SlotType::Habit => "habit",
                    SlotType::Task => "task",
                    SlotType::Lotus => "lotus",
                    SlotType::Sleep => "sleep",
                    SlotType::Buffer => "buffer",
                    SlotType::ProjectContainer => "project_container",
                };
                stmt.execute(params![
                    s.id,
                    s.start_minute as i64,
                    s.end_minute as i64,
                    st,
                    s.ref_id,
                    s.title,
                    s.is_hard as i32,
                    s.buffer_after_minutes as i64,
                    s.energy_kind.as_str(),
                    s.energy_delta,
                    s.project_id,
                    s.parent_object_id,
                ])
                .map_err(map_sql_err)?;
            }
        }
        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    pub fn sync_schedule_to_tasks(
        &mut self,
        slots: &[ScheduleSlotDto],
        day_start_ts: i64,
    ) -> Result<(), AppError> {
        let now = now_unix_ts();
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        {
            let mut task_stmt = tx
                .prepare(
                    "UPDATE tasks_ext
                     SET scheduled_start_ts = ?1,
                         scheduled_end_ts = ?2,
                         duration_min = COALESCE(duration_min, ?3),
                         schedule_state = 'scheduled',
                         is_all_day = 0,
                         has_fixed_time = 0,
                         deadline_ts = CASE
                             WHEN deadline_ts IS NULL OR deadline_ts < ?2 THEN ?2
                             ELSE deadline_ts
                         END
                     WHERE object_id = ?4",
                )
                .map_err(map_sql_err)?;
            let mut obj_stmt = tx
                .prepare("UPDATE objects SET updated_at = ?1 WHERE id = ?2")
                .map_err(map_sql_err)?;
            let mut seen_objects: HashSet<&str> = HashSet::new();
            for s in slots {
                if s.slot_type == SlotType::Sleep
                    || s.slot_type == SlotType::ProjectContainer
                    || s.is_hard
                {
                    continue;
                }
                let Some(ref obj_id) = s.ref_id else {
                    continue;
                };
                if !seen_objects.insert(obj_id.as_str()) {
                    continue;
                }
                let start_ts = day_start_ts + (s.start_minute as i64) * 60;
                let end_ts = day_start_ts + (s.end_minute as i64) * 60;
                let dur_min = ((s.end_minute.saturating_sub(s.start_minute)) as i64).max(5);
                task_stmt
                    .execute(params![start_ts, end_ts, dur_min, obj_id])
                    .map_err(map_sql_err)?;
                obj_stmt
                    .execute(params![now, obj_id])
                    .map_err(map_sql_err)?;
            }
        }
        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    pub fn list_schedule_slots(&self) -> Result<Vec<ScheduleSlotDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, start_minute, end_minute, slot_type, ref_id, title,
                        is_hard, buffer_after_minutes, energy_kind, energy_delta, project_id, parent_object_id
                 FROM schedule_slots ORDER BY start_minute ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                let st_str: String = r.get(3)?;
                let st = match st_str.as_str() {
                    "fixed_event" => SlotType::FixedEvent,
                    "habit" => SlotType::Habit,
                    "lotus" => SlotType::Lotus,
                    "sleep" => SlotType::Sleep,
                    "buffer" => SlotType::Buffer,
                    "project_container" => SlotType::ProjectContainer,
                    _ => SlotType::Task,
                };
                let ek: String = r.get(8)?;
                Ok(ScheduleSlotDto {
                    id: r.get(0)?,
                    start_minute: r.get::<_, i64>(1)? as u16,
                    end_minute: r.get::<_, i64>(2)? as u16,
                    slot_type: st,
                    ref_id: r.get(4)?,
                    title: r.get(5)?,
                    is_hard: r.get::<_, i32>(6)? != 0,
                    buffer_after_minutes: r.get::<_, i64>(7)? as u16,
                    energy_kind: EnergyKind::from_str(&ek),
                    energy_delta: r.get(9)?,
                    project_id: r.get(10)?,
                    parent_object_id: r.get(11)?,
                })
            })
            .map_err(map_sql_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn list_schedulable_tasks(&self) -> Result<Vec<SchedulableTask>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT o.id, o.title, o.priority, t.status, t.deadline_ts, t.is_all_day,
                        t.has_fixed_time, t.scheduled_start_ts, t.scheduled_end_ts,
                        t.duration_min, t.energy_kind, t.energy_value,
                        (SELECT po.project_id FROM project_objects po
                         WHERE po.object_id = o.id AND po.link_status = 'active' LIMIT 1),
                        COALESCE(o.parent_object_id, t.parent_task_id)
                 FROM objects o
                 JOIN tasks_ext t ON t.object_id = o.id
                 WHERE o.type = 'task' AND o.deleted_at IS NULL",
            )
            .map_err(map_sql_err)?;

        let raw = stmt
            .query_map([], |r| {
                let st_str: String = r.get(3)?;
                let ek_str: String = r.get(10)?;
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i32>(2)?,
                    TaskStatus::from_str(&st_str),
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, i32>(5)? != 0,
                    r.get::<_, i32>(6)? != 0,
                    r.get::<_, Option<i64>>(7)?,
                    r.get::<_, Option<i64>>(8)?,
                    r.get::<_, Option<i64>>(9)?.map(|v| v.max(5) as u32),
                    EnergyKind::from_str(&ek_str),
                    r.get::<_, i32>(11)?,
                    r.get::<_, Option<String>>(12)?,
                    r.get::<_, Option<String>>(13)?,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut tx_link_stmt = self
            .conn
            .prepare(
                "SELECT bt.amount, bt.from_node_id, fn.kind, bt.to_node_id, tn.kind
                 FROM object_relations r
                 JOIN budget_transactions bt ON bt.object_id = CASE
                     WHEN r.parent_id = ?1 THEN r.child_id
                     ELSE r.parent_id
                 END
                 JOIN objects o ON o.id = bt.object_id
                 JOIN budget_nodes fn ON fn.id = bt.from_node_id
                 JOIN budget_nodes tn ON tn.id = bt.to_node_id
                 WHERE (r.parent_id = ?1 OR r.child_id = ?1)
                   AND o.deleted_at IS NULL
                   AND (bt.is_planned = 1 OR bt.confirmed = 0)
                   AND bt.amount > 0",
            )
            .map_err(map_sql_err)?;

        let mut out = Vec::with_capacity(raw.len());
        for (
            id,
            title,
            priority,
            status,
            deadline_ts,
            is_all_day,
            has_fixed_time,
            scheduled_start_ts,
            scheduled_end_ts,
            duration_min,
            energy_kind,
            energy_value,
            project_id,
            parent_object_id,
        ) in raw
        {
            let tags = self.get_object_tags(&id)?;
            let mut linked_expenses = Vec::new();
            let mut linked_incomes = Vec::new();
            let cf_rows = tx_link_stmt
                .query_map(params![&id], |r| {
                    Ok((
                        r.get::<_, f64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })
                .map_err(map_sql_err)?;
            for cf in cf_rows {
                let (amt, from_id, from_kind, to_id, to_kind) = cf.map_err(map_sql_err)?;
                if from_kind == "account" {
                    linked_expenses.push(TaskCashflow {
                        account_id: from_id,
                        amount: amt,
                    });
                }
                if to_kind == "account" {
                    linked_incomes.push(TaskCashflow {
                        account_id: to_id,
                        amount: amt,
                    });
                }
            }
            out.push(SchedulableTask {
                id,
                title,
                priority: priority.clamp(0, 3) as u8,
                status,
                deadline_ts,
                is_all_day,
                has_fixed_time,
                scheduled_start_ts,
                scheduled_end_ts,
                duration_min,
                energy_kind,
                energy_value: Some(energy_value),
                project_id,
                parent_object_id,
                tag_ids: tags.into_iter().map(|t| t.id).collect(),
                linked_expenses,
                linked_incomes,
            });
        }
        Ok(out)
    }
}
