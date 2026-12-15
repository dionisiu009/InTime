use intime_core::{AppError, AppErrorCode, CardViewMode, ProjectDto, ProjectSchedule};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;

use super::{deserialize_double_option, map_sql_err, new_uuid, now_unix_ts, LocalStorage};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectInput {
    pub parent_project_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub card_view_mode: Option<CardViewMode>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProjectInput {
    pub id: String,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub icon: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub color: Option<Option<String>>,
    pub card_view_mode: Option<CardViewMode>,
    pub show_details: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub schedule: Option<Option<ProjectSchedule>>,
}

fn parse_schedule_json(raw: Option<String>) -> Option<ProjectSchedule> {
    raw.and_then(|s| serde_json::from_str::<ProjectSchedule>(&s).ok())
}

impl LocalStorage {
    pub fn list_projects(&self) -> Result<Vec<ProjectDto>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.id, p.parent_project_id, p.title, p.icon, p.color,
                        p.card_view_mode, p.show_details, p.sort_order,
                        (SELECT COUNT(*) FROM project_objects po
                         JOIN objects o ON o.id = po.object_id
                         WHERE po.project_id = p.id
                           AND po.link_status = 'active'
                           AND o.deleted_at IS NULL) AS item_count,
                        p.schedule_json
                 FROM projects p
                 WHERE p.deleted_at IS NULL
                 ORDER BY p.sort_order ASC, p.created_at ASC",
            )
            .map_err(map_sql_err)?;

        let rows = stmt
            .query_map([], |row| {
                let mode_str: String = row.get(5)?;
                let schedule_raw: Option<String> = row.get(9)?;
                Ok(ProjectDto {
                    id: row.get(0)?,
                    parent_project_id: row.get(1)?,
                    title: row.get(2)?,
                    icon: row.get(3)?,
                    color: row.get(4)?,
                    card_view_mode: CardViewMode::from_str(&mode_str),
                    show_details: row.get::<_, i32>(6)? != 0,
                    sort_order: row.get(7)?,
                    item_count: row.get(8)?,
                    schedule: parse_schedule_json(schedule_raw),
                })
            })
            .map_err(map_sql_err)?;

        rows.collect::<Result<Vec<_>, _>>().map_err(map_sql_err)
    }

    pub fn get_project(&self, id: &str) -> Result<ProjectDto, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.id, p.parent_project_id, p.title, p.icon, p.color,
                        p.card_view_mode, p.show_details, p.sort_order,
                        (SELECT COUNT(*) FROM project_objects po
                         JOIN objects o ON o.id = po.object_id
                         WHERE po.project_id = p.id
                           AND po.link_status = 'active'
                           AND o.deleted_at IS NULL) AS item_count,
                        p.schedule_json
                 FROM projects p
                 WHERE p.id = ?1 AND p.deleted_at IS NULL",
            )
            .map_err(map_sql_err)?;

        stmt.query_row(params![id], |row| {
            let mode_str: String = row.get(5)?;
            let schedule_raw: Option<String> = row.get(9)?;
            Ok(ProjectDto {
                id: row.get(0)?,
                parent_project_id: row.get(1)?,
                title: row.get(2)?,
                icon: row.get(3)?,
                color: row.get(4)?,
                card_view_mode: CardViewMode::from_str(&mode_str),
                show_details: row.get::<_, i32>(6)? != 0,
                sort_order: row.get(7)?,
                item_count: row.get(8)?,
                schedule: parse_schedule_json(schedule_raw),
            })
        })
        .optional()
        .map_err(map_sql_err)?
        .ok_or_else(|| AppError::new(AppErrorCode::NotFound))
    }

    pub fn create_project(&self, input: CreateProjectInput) -> Result<ProjectDto, AppError> {
        let title = input.title.trim();
        if title.is_empty() {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                "empty_title",
            ));
        }
        let id = new_uuid();
        let now = now_unix_ts();
        let max_order: i32 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM projects",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let mode = input.card_view_mode.unwrap_or(CardViewMode::Medium);

        self.conn
            .execute(
                "INSERT INTO projects (
                    id, parent_project_id, title, icon, color, card_view_mode, show_details, sort_order, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, ?8)",
                params![
                    id,
                    input.parent_project_id,
                    title,
                    input.icon,
                    input.color,
                    mode.as_str(),
                    max_order + 1,
                    now,
                ],
            )
            .map_err(map_sql_err)?;

        self.get_project(&id)
    }

    pub fn update_project(&self, input: UpdateProjectInput) -> Result<ProjectDto, AppError> {
        let existing = self.get_project(&input.id)?;
        let now = now_unix_ts();
        let new_title = input
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&existing.title);
        let new_icon = input.icon.unwrap_or(existing.icon);
        let new_color = input.color.unwrap_or(existing.color);
        let new_mode = input.card_view_mode.unwrap_or(existing.card_view_mode);
        let new_show = input.show_details.unwrap_or(existing.show_details);
        let new_schedule = input.schedule.unwrap_or(existing.schedule);
        let schedule_json = new_schedule
            .as_ref()
            .map(|s| {
                serde_json::to_string(s)
                    .map_err(|e| AppError::with_details(AppErrorCode::SerializationError, e.to_string()))
            })
            .transpose()?;

        self.conn
            .execute(
                "UPDATE projects
                 SET title = ?1, icon = ?2, color = ?3, card_view_mode = ?4, show_details = ?5, schedule_json = ?6, updated_at = ?7
                 WHERE id = ?8",
                params![
                    new_title,
                    new_icon,
                    new_color,
                    new_mode.as_str(),
                    new_show as i32,
                    schedule_json,
                    now,
                    input.id,
                ],
            )
            .map_err(map_sql_err)?;

        self.get_project(&input.id)
    }

    pub fn delete_project(&self, id: &str) -> Result<(), AppError> {
        let now = now_unix_ts();
        let changed = self
            .conn
            .execute(
                "UPDATE projects SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
                params![now, id],
            )
            .map_err(map_sql_err)?;
        if changed == 0 {
            return Err(AppError::new(AppErrorCode::NotFound));
        }
        // Move any objects attached to this deleted project back to Inbox and clean project_objects
        self.conn
            .execute(
                "UPDATE objects SET project_id = 'inbox', updated_at = ?1 WHERE project_id = ?2",
                params![now, id],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "DELETE FROM project_objects WHERE project_id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
        // Remove pinned reference if any
        self.conn
            .execute(
                "DELETE FROM pinned_items WHERE entity_type = 'project' AND entity_id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }
}
