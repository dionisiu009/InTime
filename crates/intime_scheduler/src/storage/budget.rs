use std::collections::HashMap;

use intime_core::{
    AppError, AppErrorCode, BudgetDebtSummaryDto, BudgetNodeDto, BudgetNodeKind, BudgetOverviewDto,
    BudgetProjectSummaryDto, ObjectCardDto, PersonDebtDto,
};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;

use super::{map_sql_err, new_uuid, now_unix_ts, LocalStorage};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBudgetNodeInput {
    pub kind: BudgetNodeKind,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub target_amount: Option<f64>,
    pub planned_monthly: Option<f64>,
    pub is_system: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBudgetNodeInput {
    pub id: String,
    pub name: Option<String>,
    pub icon: Option<Option<String>>,
    pub color: Option<Option<String>>,
    pub target_amount: Option<f64>,
    pub planned_monthly: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBudgetTxInput {
    pub from_node_id: String,
    pub to_node_id: String,
    pub amount: f64,
    pub currency: Option<String>,
    pub is_planned: Option<bool>,
    pub planned_date: Option<i64>,
    pub counterparty_name: Option<String>,
    pub tx_date: Option<i64>,
    pub comment: Option<String>,
    pub tag_ids: Option<Vec<String>>,
    pub project_ids: Option<Vec<String>>,
}

impl LocalStorage {
    pub fn ensure_system_budget_nodes(&self) -> Result<(), AppError> {
        let sys_nodes = [
            ("sys-debt", "debt", "debt", "scale", "#EF4444", 999),
            ("sys-proj-income", "income", "project_income", "folder", "#6BD968", 998),
            ("sys-proj-expense", "expense", "project_expense", "folder", "#EF4444", 998),
        ];
        for (id, kind, name, icon, color, sort_order) in sys_nodes {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO budget_nodes (id, kind, name, icon, color, target_amount, planned_monthly, is_system, sort_order)
                     VALUES (?1, ?2, ?3, ?4, ?5, 0.0, 0.0, 1, ?6)",
                    params![id, kind, name, icon, color, sort_order],
                )
                .map_err(map_sql_err)?;
        }
        Ok(())
    }

    pub fn create_budget_node(&self, input: CreateBudgetNodeInput) -> Result<BudgetNodeDto, AppError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                "empty_name",
            ));
        }
        let id = new_uuid();
        let max_order: i32 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM budget_nodes WHERE kind = ?1",
                params![input.kind.as_str()],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;

        self.conn
            .execute(
                "INSERT INTO budget_nodes (id, kind, name, icon, color, target_amount, planned_monthly, is_system, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    input.kind.as_str(),
                    name,
                    input.icon,
                    input.color,
                    input.target_amount.unwrap_or(0.0),
                    input.planned_monthly.unwrap_or(0.0),
                    input.is_system.unwrap_or(false) as i32,
                    max_order + 1,
                ],
            )
            .map_err(map_sql_err)?;

        self.get_budget_node(&id)
    }

    pub fn get_budget_node(&self, id: &str) -> Result<BudgetNodeDto, AppError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, kind, name, icon, color, target_amount, planned_monthly, is_system, sort_order
                 FROM budget_nodes WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, f64>(5)?,
                        r.get::<_, f64>(6)?,
                        r.get::<_, i32>(7)? != 0,
                        r.get::<_, i32>(8)?,
                    ))
                },
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| AppError::new(AppErrorCode::NotFound))?;

        let kind = BudgetNodeKind::from_str(&row.1).unwrap_or(BudgetNodeKind::Expense);
        let (actual_amount, planned_amount) =
            self.compute_node_totals(&row.0, kind, None, None)?;

        Ok(BudgetNodeDto {
            id: row.0,
            kind,
            name: row.2,
            icon: row.3,
            color: row.4,
            target_amount: row.5,
            planned_monthly: row.6,
            actual_amount,
            planned_amount,
            is_system: row.7,
            sort_order: row.8,
        })
    }

    fn compute_node_totals(
        &self,
        node_id: &str,
        kind: BudgetNodeKind,
        start_ts: Option<i64>,
        end_ts: Option<i64>,
    ) -> Result<(f64, f64), AppError> {
        let s = match kind {
            BudgetNodeKind::Account | BudgetNodeKind::Goal | BudgetNodeKind::Debt => i64::MIN,
            _ => start_ts.unwrap_or(i64::MIN),
        };
        let e = match kind {
            BudgetNodeKind::Debt => i64::MAX,
            _ => end_ts.unwrap_or(i64::MAX),
        };
        let p_s = match kind {
            BudgetNodeKind::Debt => i64::MIN,
            _ => start_ts.unwrap_or(i64::MIN),
        };
        let p_e = match kind {
            BudgetNodeKind::Debt => i64::MAX,
            _ => end_ts.unwrap_or(i64::MAX),
        };

        let (in_actual, in_planned): (f64, f64) = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(CASE WHEN bt.is_planned = 0 AND bt.confirmed = 1 AND bt.tx_date >= ?2 AND bt.tx_date <= ?3 THEN bt.amount ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN (bt.is_planned = 1 OR bt.confirmed = 0) AND bt.tx_date >= ?4 AND bt.tx_date <= ?5 THEN bt.amount ELSE 0 END), 0)
                 FROM budget_transactions bt
                 JOIN objects o ON o.id = bt.object_id
                 WHERE bt.to_node_id = ?1 AND o.deleted_at IS NULL",
                params![node_id, s, e, p_s, p_e],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(map_sql_err)?;

        let (out_actual, out_planned): (f64, f64) = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(CASE WHEN bt.is_planned = 0 AND bt.confirmed = 1 AND bt.tx_date >= ?2 AND bt.tx_date <= ?3 THEN bt.amount ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN (bt.is_planned = 1 OR bt.confirmed = 0) AND bt.tx_date >= ?4 AND bt.tx_date <= ?5 THEN bt.amount ELSE 0 END), 0)
                 FROM budget_transactions bt
                 JOIN objects o ON o.id = bt.object_id
                 WHERE bt.from_node_id = ?1 AND o.deleted_at IS NULL",
                params![node_id, s, e, p_s, p_e],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(map_sql_err)?;

        match kind {
            BudgetNodeKind::Income | BudgetNodeKind::DebtIn => Ok((out_actual, out_planned)),
            BudgetNodeKind::Expense | BudgetNodeKind::DebtOut => Ok((in_actual, in_planned)),
            BudgetNodeKind::Account | BudgetNodeKind::Goal | BudgetNodeKind::Debt => {
                Ok((in_actual - out_actual, in_planned - out_planned))
            }
        }
    }

    pub fn update_budget_node(&self, input: UpdateBudgetNodeInput) -> Result<BudgetNodeDto, AppError> {
        let existing = self.get_budget_node(&input.id)?;
        let name = input
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&existing.name);
        let icon = input.icon.unwrap_or(existing.icon);
        let color = input.color.unwrap_or(existing.color);
        let target = input.target_amount.unwrap_or(existing.target_amount);
        let planned = input.planned_monthly.unwrap_or(existing.planned_monthly);

        self.conn
            .execute(
                "UPDATE budget_nodes SET name = ?1, icon = ?2, color = ?3, target_amount = ?4, planned_monthly = ?5
                 WHERE id = ?6",
                params![name, icon, color, target, planned, input.id],
            )
            .map_err(map_sql_err)?;
        self.get_budget_node(&input.id)
    }

    pub fn delete_budget_node(&self, id: &str) -> Result<(), AppError> {
        let node = self.get_budget_node(id)?;
        if node.is_system {
            return Err(AppError::with_details(
                AppErrorCode::InvalidOperation,
                "cannot_delete_system_node",
            ));
        }
        self.conn
            .execute("DELETE FROM budget_nodes WHERE id = ?1", params![id])
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn create_budget_transaction(
        &self,
        input: CreateBudgetTxInput,
    ) -> Result<ObjectCardDto, AppError> {
        if input.amount <= 0.0 || !input.amount.is_finite() {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                "invalid_amount",
            ));
        }
        if input.from_node_id == input.to_node_id {
            return Err(AppError::with_details(
                AppErrorCode::InvalidOperation,
                "same_source_and_target",
            ));
        }
        let from_node = self.get_budget_node(&input.from_node_id)?;
        let to_node = self.get_budget_node(&input.to_node_id)?;

        let id = new_uuid();
        let now = now_unix_ts();
        let tx_date = input.tx_date.unwrap_or(now);
        let is_planned = input.is_planned.unwrap_or(false);
        let currency = input.currency.unwrap_or_else(|| "UAH".to_string());
        let title = format!("{} › {}", from_node.name, to_node.name);
        let desc = input.comment.unwrap_or_default();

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
                    id, type, title, description, priority, reminders_json, created_by,
                    created_at, updated_at, created_platform, project_id, metadata_json
                 ) VALUES (?1, 'transaction', ?2, ?3, 0, '[]', 'dionisiu', ?4, ?4, 'linux', ?5, '{}')",
                params![id, title, desc, now, initial_project_id],
            )
            .map_err(map_sql_err)?;

        self.conn
            .execute(
                "INSERT INTO budget_transactions (
                    object_id, from_node_id, to_node_id, amount, currency,
                    is_planned, planned_date, counterparty_name, tx_date, confirmed
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    input.from_node_id,
                    input.to_node_id,
                    input.amount,
                    currency,
                    is_planned as i32,
                    input.planned_date,
                    input.counterparty_name,
                    tx_date,
                    (!is_planned) as i32,
                ],
            )
            .map_err(map_sql_err)?;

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

        if let Some(project_ids) = input.project_ids {
            self.link_object_to_projects(&id, &project_ids)?;
        }

        self.hydrate_object(&id)
    }

    /// Updates a transaction object's account node, signed amount (+ income, - expense),
    /// optional date, and confirmed state, keeping `budget_transactions` strictly synced
    /// with Budget project/account totals.
    pub fn update_budget_transaction_fields(
        &self,
        object_id: &str,
        account_node_id: &str,
        signed_amount: f64,
        tx_date: Option<i64>,
        confirmed: Option<bool>,
    ) -> Result<ObjectCardDto, AppError> {
        self.ensure_system_budget_nodes()?;
        let now = now_unix_ts();

        let (from_node_id, to_node_id) = if signed_amount >= 0.0 {
            ("sys-proj-income".to_string(), account_node_id.to_string())
        } else {
            (account_node_id.to_string(), "sys-proj-expense".to_string())
        };
        let abs_amount = signed_amount.abs();

        let existing = self.hydrate_object(object_id)?;
        let cur_tx = existing.transaction;
        let next_date = tx_date.or_else(|| cur_tx.as_ref().map(|t| t.tx_date)).unwrap_or(now);
        let next_confirmed = confirmed
            .or_else(|| cur_tx.as_ref().map(|t| t.confirmed))
            .unwrap_or(true);
        let next_is_planned = !next_confirmed;

        let changed = self
            .conn
            .execute(
                "UPDATE budget_transactions
                 SET from_node_id = ?1, to_node_id = ?2, amount = ?3,
                     tx_date = ?4, is_planned = ?5, confirmed = ?6
                 WHERE object_id = ?7",
                params![
                    from_node_id,
                    to_node_id,
                    abs_amount,
                    next_date,
                    next_is_planned as i32,
                    next_confirmed as i32,
                    object_id,
                ],
            )
            .map_err(map_sql_err)?;

        if changed == 0 {
            self.conn
                .execute(
                    "INSERT INTO budget_transactions (
                        object_id, from_node_id, to_node_id, amount, currency,
                        is_planned, planned_date, counterparty_name, tx_date, confirmed
                     ) VALUES (?1, ?2, ?3, ?4, 'UAH', ?5, NULL, NULL, ?6, ?7)",
                    params![
                        object_id,
                        from_node_id,
                        to_node_id,
                        abs_amount,
                        next_is_planned as i32,
                        next_date,
                        next_confirmed as i32,
                    ],
                )
                .map_err(map_sql_err)?;
        }

        self.conn
            .execute(
                "UPDATE objects SET updated_at = ?1 WHERE id = ?2",
                params![now, object_id],
            )
            .map_err(map_sql_err)?;

        self.hydrate_object(object_id)
    }

    fn compute_debt_summary(&self) -> Result<BudgetDebtSummaryDto, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT bt.amount, fn.kind, tn.kind, COALESCE(bt.counterparty_name, '')
                 FROM budget_transactions bt
                 JOIN objects o ON o.id = bt.object_id
                 JOIN budget_nodes fn ON fn.id = bt.from_node_id
                 JOIN budget_nodes tn ON tn.id = bt.to_node_id
                 WHERE o.deleted_at IS NULL
                   AND bt.is_planned = 0 AND bt.confirmed = 1
                   AND (fn.kind IN ('debt', 'debt_in', 'debt_out') OR tn.kind IN ('debt', 'debt_in', 'debt_out'))",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, f64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut map: HashMap<String, f64> = HashMap::new();
        for (amount, from_kind, to_kind, person) in rows {
            let trimmed = person.trim();
            let key = if trimmed.is_empty() {
                "—".to_string()
            } else {
                trimmed.to_string()
            };
            let delta = if matches!(to_kind.as_str(), "debt" | "debt_out") {
                amount
            } else if matches!(from_kind.as_str(), "debt" | "debt_in") {
                -amount
            } else {
                0.0
            };
            *map.entry(key).or_insert(0.0) += delta;
        }

        let mut by_person: Vec<PersonDebtDto> = map
            .into_iter()
            .filter(|(_, net)| net.abs() > 0.005)
            .map(|(name, net_amount)| PersonDebtDto { name, net_amount })
            .collect();
        by_person.sort_by(|a, b| a.name.cmp(&b.name));

        let mut owed_to_me = 0.0;
        let mut i_owe = 0.0;
        for p in &by_person {
            if p.net_amount > 0.0 {
                owed_to_me += p.net_amount;
            } else if p.net_amount < 0.0 {
                i_owe += -p.net_amount;
            }
        }

        Ok(BudgetDebtSummaryDto {
            owed_to_me,
            i_owe,
            by_person,
        })
    }

    fn compute_project_summaries(
        &self,
        start_ts: Option<i64>,
        end_ts: Option<i64>,
    ) -> Result<Vec<BudgetProjectSummaryDto>, AppError> {
        let s = start_ts.unwrap_or(i64::MIN);
        let e = end_ts.unwrap_or(i64::MAX);
        let mut proj_stmt = self
            .conn
            .prepare(
                "SELECT id, title, icon, color, budget_pinned
                 FROM projects
                 WHERE deleted_at IS NULL
                 ORDER BY sort_order ASC, created_at ASC",
            )
            .map_err(map_sql_err)?;
        let proj_rows = proj_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, i32>(4)? != 0,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut tx_stmt = self
            .conn
            .prepare(
                "SELECT bt.amount, bt.is_planned, bt.confirmed, fn.kind, tn.kind
                 FROM project_objects po
                 JOIN budget_transactions bt ON bt.object_id = po.object_id
                 JOIN objects o ON o.id = bt.object_id
                 JOIN budget_nodes fn ON fn.id = bt.from_node_id
                 JOIN budget_nodes tn ON tn.id = bt.to_node_id
                 WHERE po.project_id = ?1
                   AND po.link_status = 'active'
                   AND o.deleted_at IS NULL
                   AND bt.tx_date >= ?2 AND bt.tx_date <= ?3",
            )
            .map_err(map_sql_err)?;

        let mut out = Vec::with_capacity(proj_rows.len());
        for (project_id, title, icon, color, budget_pinned) in proj_rows {
            let tx_rows = tx_stmt
                .query_map(params![&project_id, s, e], |r| {
                    Ok((
                        r.get::<_, f64>(0)?,
                        r.get::<_, i32>(1)? != 0,
                        r.get::<_, i32>(2)? != 0,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;

            let mut income_actual = 0.0;
            let mut income_planned = 0.0;
            let mut expense_actual = 0.0;
            let mut expense_planned = 0.0;
            for (amount, is_planned, confirmed, fn_kind, tn_kind) in tx_rows {
                let is_actual = !is_planned && confirmed;
                if matches!(fn_kind.as_str(), "income" | "debt_in") {
                    if is_actual {
                        income_actual += amount;
                    } else {
                        income_planned += amount;
                    }
                }
                if matches!(tn_kind.as_str(), "expense" | "debt_out") {
                    if is_actual {
                        expense_actual += amount;
                    } else {
                        expense_planned += amount;
                    }
                }
            }
            let net_profit = income_actual - expense_actual;
            out.push(BudgetProjectSummaryDto {
                project_id,
                title,
                icon,
                color,
                budget_pinned,
                income_actual,
                income_planned,
                expense_actual,
                expense_planned,
                net_profit,
            });
        }
        Ok(out)
    }

    pub fn get_budget_overview(&self, currency: &str) -> Result<BudgetOverviewDto, AppError> {
        self.get_budget_overview_range(currency, None, None)
    }

    pub fn get_budget_overview_range(
        &self,
        currency: &str,
        start_ts: Option<i64>,
        end_ts: Option<i64>,
    ) -> Result<BudgetOverviewDto, AppError> {
        self.ensure_system_budget_nodes()?;

        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, kind, name, icon, color, target_amount, planned_monthly, is_system, sort_order
                 FROM budget_nodes
                 ORDER BY kind ASC, sort_order ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, f64>(5)?,
                    r.get::<_, f64>(6)?,
                    r.get::<_, i32>(7)? != 0,
                    r.get::<_, i32>(8)?,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut nodes = Vec::with_capacity(rows.len());
        let mut total_income = 0.0;
        let mut total_accounts = 0.0;
        let mut total_expense = 0.0;

        for (id, kind_str, name, icon, color, target_amount, planned_monthly, is_system, sort_order) in rows {
            let kind = BudgetNodeKind::from_str(&kind_str).unwrap_or(BudgetNodeKind::Expense);
            let (actual_amount, planned_amount) =
                self.compute_node_totals(&id, kind, start_ts, end_ts)?;
            match kind {
                BudgetNodeKind::Income | BudgetNodeKind::DebtIn => total_income += actual_amount,
                BudgetNodeKind::Account | BudgetNodeKind::Goal => total_accounts += actual_amount,
                BudgetNodeKind::Expense | BudgetNodeKind::DebtOut => total_expense += actual_amount,
                BudgetNodeKind::Debt => {}
            }
            if id == "sys-proj-income"
                || id == "sys-proj-expense"
                || matches!(kind, BudgetNodeKind::DebtIn | BudgetNodeKind::DebtOut)
            {
                continue;
            }
            nodes.push(BudgetNodeDto {
                id,
                kind,
                name,
                icon,
                color,
                target_amount,
                planned_monthly,
                actual_amount,
                planned_amount,
                is_system,
                sort_order,
            });
        }

        let s = start_ts.unwrap_or(i64::MIN);
        let e = end_ts.unwrap_or(i64::MAX);
        let total_transactions_count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM budget_transactions bt
                 JOIN objects o ON o.id = bt.object_id
                 WHERE o.deleted_at IS NULL AND bt.tx_date >= ?1 AND bt.tx_date <= ?2",
                params![s, e],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;

        let mut tx_stmt = self
            .conn
            .prepare(
                "SELECT bt.object_id FROM budget_transactions bt
                 JOIN objects o ON o.id = bt.object_id
                 WHERE o.deleted_at IS NULL AND bt.tx_date >= ?1 AND bt.tx_date <= ?2
                 ORDER BY bt.tx_date DESC, o.created_at DESC
                 LIMIT 50",
            )
            .map_err(map_sql_err)?;
        let tx_ids: Vec<String> = tx_stmt
            .query_map(params![s, e], |r| r.get(0))
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut recent_transactions = Vec::with_capacity(tx_ids.len());
        for oid in tx_ids {
            recent_transactions.push(self.hydrate_object(&oid)?);
        }

        let projects = self.compute_project_summaries(start_ts, end_ts)?;
        let debt_summary = self.compute_debt_summary()?;

        Ok(BudgetOverviewDto {
            currency: currency.to_string(),
            total_income_month: total_income,
            total_accounts_balance: total_accounts,
            total_expense_month: total_expense,
            nodes,
            recent_transactions,
            projects,
            debt_summary,
            total_transactions_count: total_transactions_count.max(0) as u32,
            range_start_ts: start_ts,
            range_end_ts: end_ts,
        })
    }

    pub fn toggle_budget_pinned_project(
        &self,
        project_id: &str,
        pinned: bool,
    ) -> Result<(), AppError> {
        let now = now_unix_ts();
        let changed = self
            .conn
            .execute(
                "UPDATE projects SET budget_pinned = ?1, updated_at = ?2 WHERE id = ?3",
                params![pinned as i32, now, project_id],
            )
            .map_err(map_sql_err)?;
        if changed == 0 {
            return Err(AppError::new(AppErrorCode::NotFound));
        }
        Ok(())
    }

    pub fn toggle_budget_transaction_confirmed(
        &self,
        object_id: &str,
        confirmed: bool,
    ) -> Result<ObjectCardDto, AppError> {
        let now = now_unix_ts();
        let changed = self
            .conn
            .execute(
                "UPDATE budget_transactions SET confirmed = ?1, is_planned = ?2 WHERE object_id = ?3",
                params![confirmed as i32, (!confirmed) as i32, object_id],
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

    pub fn list_project_transactions(
        &self,
        project_id: &str,
        start_ts: Option<i64>,
        end_ts: Option<i64>,
    ) -> Result<Vec<ObjectCardDto>, AppError> {
        let s = start_ts.unwrap_or(i64::MIN);
        let e = end_ts.unwrap_or(i64::MAX);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT bt.object_id
                 FROM project_objects po
                 JOIN budget_transactions bt ON bt.object_id = po.object_id
                 JOIN objects o ON o.id = bt.object_id
                 WHERE po.project_id = ?1
                   AND po.link_status = 'active'
                   AND o.deleted_at IS NULL
                   AND bt.tx_date >= ?2 AND bt.tx_date <= ?3
                 ORDER BY bt.tx_date DESC, o.created_at DESC",
            )
            .map_err(map_sql_err)?;
        let tx_ids: Vec<String> = stmt
            .query_map(params![project_id, s, e], |r| r.get(0))
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;
        let mut out = Vec::with_capacity(tx_ids.len());
        for oid in tx_ids {
            out.push(self.hydrate_object(&oid)?);
        }
        Ok(out)
    }

    pub fn list_node_transactions(
        &self,
        node_id: &str,
        start_ts: Option<i64>,
        end_ts: Option<i64>,
    ) -> Result<Vec<ObjectCardDto>, AppError> {
        let tx_ids: Vec<String> = if node_id == "sys-debt" {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT bt.object_id FROM budget_transactions bt
                     JOIN objects o ON o.id = bt.object_id
                     JOIN budget_nodes fn ON fn.id = bt.from_node_id
                     JOIN budget_nodes tn ON tn.id = bt.to_node_id
                     WHERE o.deleted_at IS NULL
                       AND (fn.kind IN ('debt', 'debt_in', 'debt_out') OR tn.kind IN ('debt', 'debt_in', 'debt_out'))
                     ORDER BY bt.tx_date DESC, o.created_at DESC",
                )
                .map_err(map_sql_err)?;
            let ids = stmt
                .query_map([], |r| r.get(0))
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            ids
        } else {
            let s = start_ts.unwrap_or(i64::MIN);
            let e = end_ts.unwrap_or(i64::MAX);
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT bt.object_id FROM budget_transactions bt
                     JOIN objects o ON o.id = bt.object_id
                     WHERE (bt.from_node_id = ?1 OR bt.to_node_id = ?1)
                       AND o.deleted_at IS NULL
                       AND bt.tx_date >= ?2 AND bt.tx_date <= ?3
                     ORDER BY bt.tx_date DESC, o.created_at DESC",
                )
                .map_err(map_sql_err)?;
            let ids = stmt
                .query_map(params![node_id, s, e], |r| r.get(0))
                .map_err(map_sql_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sql_err)?;
            ids
        };

        let mut out = Vec::with_capacity(tx_ids.len());
        for oid in tx_ids {
            out.push(self.hydrate_object(&oid)?);
        }
        Ok(out)
    }

    pub fn get_account_balances(&self) -> Result<HashMap<String, f64>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM budget_nodes WHERE kind = 'account'")
            .map_err(map_sql_err)?;
        let ids: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;
        let mut map = HashMap::with_capacity(ids.len());
        for id in ids {
            let (actual, _) = self.compute_node_totals(&id, BudgetNodeKind::Account, None, None)?;
            map.insert(id, actual);
        }
        Ok(map)
    }
}
