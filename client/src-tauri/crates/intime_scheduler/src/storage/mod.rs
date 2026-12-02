use std::collections::HashMap;

use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};

use crate::domain::{PomodoroSession, ScheduleSlot, SlotType, TaskItem, TaskStatus};
use crate::scheduler::filter::ScoredTask;

const INIT_SQL: &str = include_str!("migrations/001_init.sql");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OplogEntry {
    pub seq_id: i64,
    pub entity_type: String,
    pub entity_id: String,
    pub op_type: String,
    pub payload_json: String,
    pub hlc_ts: String,
}

/// Локальне сховище SQLite (режим WAL) із журналом дельта-синхронізації.
pub struct LocalStorage {
    conn: Connection,
}

impl LocalStorage {
    pub fn open(path: &str) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        conn.execute_batch(INIT_SQL)?;
        Ok(Self { conn })
    }

    pub fn create_task(&self, user_id: &str, task: &TaskItem) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tasks (
                id, user_id, title, category, t_plan, t_adj, deadline_ts,
                c_cog, cost, status, priority_w, semantic_score, financial_ok, splittable, culling_reason
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                task.id,
                user_id,
                task.title,
                task.category,
                task.planned_minutes,
                task.adjusted_minutes,
                task.deadline_ts,
                task.cognitive_load,
                task.cost,
                status_to_str(&task.status),
                task.weight_w,
                task.semantic_score,
                task.financial_ok as i32,
                task.splittable as i32,
                task.culling_reason,
            ],
        )?;
        Ok(())
    }

    pub fn list_tasks(&self, user_id: &str) -> Result<Vec<TaskItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, category, t_plan, t_adj, deadline_ts, c_cog, cost,
                    status, priority_w, semantic_score, financial_ok, splittable, culling_reason
             FROM tasks
             WHERE user_id = ?1
             ORDER BY priority_w DESC, deadline_ts ASC",
        )?;
        let rows = stmt.query_map(params![user_id], |row| {
            let status_str: String = row.get(8)?;
            Ok(TaskItem {
                id: row.get(0)?,
                title: row.get(1)?,
                category: row.get(2)?,
                planned_minutes: row.get(3)?,
                adjusted_minutes: row.get(4)?,
                deadline_ts: row.get(5)?,
                cognitive_load: row.get(6)?,
                cost: row.get(7)?,
                status: str_to_status(&status_str),
                weight_w: row.get(9)?,
                semantic_score: row.get(10)?,
                financial_ok: row.get::<_, i32>(11)? != 0,
                embedding: Vec::new(),
                splittable: row.get::<_, i32>(12)? != 0,
                culling_reason: row.get(13)?,
            })
        })?;
        rows.collect()
    }

    pub fn update_scored_tasks(&mut self, scored: &[ScoredTask]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE tasks
                 SET t_adj = ?1, status = ?2, priority_w = ?3, semantic_score = ?4,
                     financial_ok = ?5, culling_reason = ?6
                 WHERE id = ?7",
            )?;
            for item in scored {
                let t = &item.task;
                stmt.execute(params![
                    t.adjusted_minutes,
                    status_to_str(&t.status),
                    t.weight_w,
                    t.semantic_score,
                    t.financial_ok as i32,
                    t.culling_reason,
                    t.id,
                ])?;
            }
        }
        tx.commit()
    }

    pub fn record_pomodoro_session(&self, session: &PomodoroSession) -> Result<()> {
        self.conn.execute(
            "INSERT INTO pomodoro_sessions (id, task_id, category, t_planned, t_actual, interruptions, ended_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                session.id,
                session.task_id,
                session.category,
                session.planned_minutes,
                session.actual_minutes,
                session.interruptions,
                session.ended_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_pomodoro_sessions(&self) -> Result<Vec<PomodoroSession>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, category, t_planned, t_actual, interruptions, ended_at
             FROM pomodoro_sessions
             ORDER BY ended_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(PomodoroSession {
                id: row.get(0)?,
                task_id: row.get(1)?,
                category: row.get(2)?,
                planned_minutes: row.get(3)?,
                actual_minutes: row.get(4)?,
                interruptions: row.get(5)?,
                ended_at: row.get(6)?,
            })
        })?;
        rows.collect()
    }

    pub fn add_budget_entry(
        &self,
        id: &str,
        user_id: &str,
        op_type: &str,
        amount: f64,
        category: &str,
        limit_cat: f64,
        period: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO budget_entries (id, user_id, op_type, amount, category, limit_cat, period)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, user_id, op_type, amount, category, limit_cat, period],
        )?;
        Ok(())
    }

    pub fn get_available_budgets(&self, user_id: &str) -> Result<HashMap<String, f64>> {
        let mut stmt = self.conn.prepare(
            "SELECT category,
                    MAX(limit_cat) - COALESCE(SUM(CASE WHEN op_type = 'Expense' THEN amount ELSE 0 END), 0)
             FROM budget_entries
             WHERE user_id = ?1
             GROUP BY category",
        )?;
        let mut map = HashMap::new();
        let rows = stmt.query_map(params![user_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })?;
        for r in rows {
            let (cat, avail) = r?;
            map.insert(cat, avail.max(0.0));
        }
        Ok(map)
    }

    pub fn replace_schedule_slots(&mut self, user_id: &str, slots: &[ScheduleSlot]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM schedule_slots WHERE user_id = ?1 AND is_hard = 0",
            params![user_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO schedule_slots
                 (id, user_id, start_minute, end_minute, slot_type, ref_id, title, is_hard, buf_after)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for s in slots {
                stmt.execute(params![
                    s.id,
                    user_id,
                    s.start_minute,
                    s.end_minute,
                    slot_type_to_str(&s.slot_type),
                    s.ref_id,
                    s.title,
                    s.is_hard as i32,
                    s.buffer_after_minutes,
                ])?;
            }
        }
        tx.commit()
    }

    pub fn list_schedule_slots(&self, user_id: &str) -> Result<Vec<ScheduleSlot>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, start_minute, end_minute, slot_type, ref_id, title, is_hard, buf_after
             FROM schedule_slots
             WHERE user_id = ?1
             ORDER BY start_minute ASC",
        )?;
        let rows = stmt.query_map(params![user_id], |row| {
            let st: String = row.get(3)?;
            Ok(ScheduleSlot {
                id: row.get(0)?,
                start_minute: row.get(1)?,
                end_minute: row.get(2)?,
                slot_type: str_to_slot_type(&st),
                ref_id: row.get(4)?,
                title: row.get(5)?,
                is_hard: row.get::<_, i32>(6)? != 0,
                buffer_after_minutes: row.get(7)?,
            })
        })?;
        rows.collect()
    }

    pub fn fetch_unsynced_oplog(&self, limit: usize) -> Result<Vec<OplogEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT seq_id, entity_type, entity_id, op_type, payload_json, hlc_ts
             FROM sync_oplog
             WHERE is_synced = 0
             ORDER BY seq_id ASC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(OplogEntry {
                seq_id: row.get(0)?,
                entity_type: row.get(1)?,
                entity_id: row.get(2)?,
                op_type: row.get(3)?,
                payload_json: row.get(4)?,
                hlc_ts: row.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn mark_oplog_synced(&mut self, seq_ids: &[i64]) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut updated = 0usize;
        {
            let mut stmt = tx.prepare("UPDATE sync_oplog SET is_synced = 1 WHERE seq_id = ?1")?;
            for &id in seq_ids {
                updated += stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(updated)
    }
}

fn status_to_str(status: &TaskStatus) -> &'static str {
    match status {
        TaskStatus::Active => "Active",
        TaskStatus::Backlog => "Backlog",
        TaskStatus::Scheduled => "Scheduled",
        TaskStatus::Completed => "Completed",
        TaskStatus::Overdue => "Overdue",
    }
}

fn str_to_status(s: &str) -> TaskStatus {
    match s {
        "Backlog" => TaskStatus::Backlog,
        "Scheduled" => TaskStatus::Scheduled,
        "Completed" => TaskStatus::Completed,
        "Overdue" => TaskStatus::Overdue,
        _ => TaskStatus::Active,
    }
}

fn slot_type_to_str(st: &SlotType) -> &'static str {
    match st {
        SlotType::FixedEvent => "FixedEvent",
        SlotType::Habit => "Habit",
        SlotType::Task => "Task",
        SlotType::Buffer => "Buffer",
        SlotType::Rest => "Rest",
    }
}

fn str_to_slot_type(s: &str) -> SlotType {
    match s {
        "FixedEvent" => SlotType::FixedEvent,
        "Habit" => SlotType::Habit,
        "Buffer" => SlotType::Buffer,
        "Rest" => SlotType::Rest,
        _ => SlotType::Task,
    }
}
