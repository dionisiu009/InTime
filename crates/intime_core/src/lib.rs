use serde::{Deserialize, Serialize};
use std::fmt;

/// All 12 first-class object types supported by InTime.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ObjectType {
    Task,
    Note,
    Habit,
    Person,
    Transaction,
    File,
    Meeting,
    VoiceNote,
    Link,
    SignificantDate,
    Book,
    Secret,
}

impl ObjectType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Note => "note",
            Self::Habit => "habit",
            Self::Person => "person",
            Self::Transaction => "transaction",
            Self::File => "file",
            Self::Meeting => "meeting",
            Self::VoiceNote => "voice_note",
            Self::Link => "link",
            Self::SignificantDate => "significant_date",
            Self::Book => "book",
            Self::Secret => "secret",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "task" => Some(Self::Task),
            "note" => Some(Self::Note),
            "habit" => Some(Self::Habit),
            "person" => Some(Self::Person),
            "transaction" => Some(Self::Transaction),
            "file" => Some(Self::File),
            "meeting" => Some(Self::Meeting),
            "voice_note" => Some(Self::VoiceNote),
            "link" => Some(Self::Link),
            "significant_date" => Some(Self::SignificantDate),
            "book" => Some(Self::Book),
            "secret" => Some(Self::Secret),
            _ => None,
        }
    }
}

/// User-facing status of a task (persisted as immutable technical keys).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    #[default]
    Todo,
    InProgress,
    Done,
    WontDo,
}

impl TaskStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
            Self::WontDo => "wont_do",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "in_progress" => Self::InProgress,
            "done" => Self::Done,
            "wont_do" => Self::WontDo,
            _ => Self::Todo,
        }
    }
}

/// Scheduler state of a task (separate from user TaskStatus).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleState {
    #[default]
    Unscheduled,
    Scheduled,
    Backlog,
}

impl ScheduleState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unscheduled => "unscheduled",
            Self::Scheduled => "scheduled",
            Self::Backlog => "backlog",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "scheduled" => Self::Scheduled,
            "backlog" => Self::Backlog,
            _ => Self::Unscheduled,
        }
    }
}

/// Energy impact classification for tasks/events/habits (Section 9.2).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum EnergyKind {
    #[default]
    Neutral,
    Lotus,
    #[serde(rename = "bolt_1", alias = "bolt1")]
    Bolt1,
    #[serde(rename = "bolt_2", alias = "bolt2")]
    Bolt2,
    #[serde(rename = "bolt_3", alias = "bolt3")]
    Bolt3,
}

impl EnergyKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Lotus => "lotus",
            Self::Bolt1 => "bolt_1",
            Self::Bolt2 => "bolt_2",
            Self::Bolt3 => "bolt_3",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "lotus" => Self::Lotus,
            "bolt_1" => Self::Bolt1,
            "bolt_2" => Self::Bolt2,
            "bolt_3" => Self::Bolt3,
            _ => Self::Neutral,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CardViewMode {
    Compact,
    #[default]
    Medium,
    Large,
}

impl CardViewMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "compact" => Self::Compact,
            "large" => Self::Large,
            _ => Self::Medium,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LinkStatus {
    #[default]
    Active,
    Archived,
    Trashed,
}

impl LinkStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
            Self::Trashed => "trashed",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "archived" => Self::Archived,
            "trashed" => Self::Trashed,
            _ => Self::Active,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BudgetNodeKind {
    Income,
    Account,
    Goal,
    Expense,
    Debt,
    DebtIn,
    DebtOut,
}

impl BudgetNodeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Account => "account",
            Self::Goal => "goal",
            Self::Expense => "expense",
            Self::Debt => "debt",
            Self::DebtIn => "debt_in",
            Self::DebtOut => "debt_out",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "income" => Some(Self::Income),
            "account" => Some(Self::Account),
            "goal" => Some(Self::Goal),
            "expense" => Some(Self::Expense),
            "debt" => Some(Self::Debt),
            "debt_in" => Some(Self::DebtIn),
            "debt_out" => Some(Self::DebtOut),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BufferOperation {
    Cut,
    Copy,
}

impl BufferOperation {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Copy => "copy",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "cut" => Self::Cut,
            _ => Self::Copy,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PinnedEntityType {
    Object,
    ObjectType,
    Tool,
    Project,
    Tag,
    Collection,
}

impl PinnedEntityType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::ObjectType => "object_type",
            Self::Tool => "tool",
            Self::Project => "project",
            Self::Tag => "tag",
            Self::Collection => "collection",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "object" => Some(Self::Object),
            "object_type" => Some(Self::ObjectType),
            "tool" => Some(Self::Tool),
            "project" => Some(Self::Project),
            "tag" => Some(Self::Tag),
            "collection" => Some(Self::Collection),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Chronotype {
    Lark,
    #[default]
    Normal,
    Owl,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub enum UnscheduledCode {
    InsufficientTime,
    InsufficientEnergy,
    DeadlineConflict,
    InsufficientBudget,
    DeepWorkLimit,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub enum AppErrorCode {
    NotFound,
    ValidationFailed,
    DatabaseError,
    FileNotFound,
    DeadlineConflict,
    InsufficientTime,
    InsufficientEnergy,
    InvalidOperation,
    IoError,
    SerializationError,
    LockPoisoned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: AppErrorCode,
    pub details: Option<String>,
}

impl AppError {
    pub fn new(code: AppErrorCode) -> Self {
        Self { code, details: None }
    }

    pub fn with_details(code: AppErrorCode, details: impl Into<String>) -> Self {
        Self {
            code,
            details: Some(details.into()),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.details {
            Some(d) => write!(f, "{:?}: {}", self.code, d),
            None => write!(f, "{:?}", self.code),
        }
    }
}

impl std::error::Error for AppError {}

pub const GEMINI_EMBEDDING_2_MODEL: &str = "gemini-embedding-2-preview";

fn default_embedding_model() -> String {
    GEMINI_EMBEDDING_2_MODEL.to_string()
}

fn default_sync_server_url() -> String {
    "http://127.0.0.1:8787".to_string()
}

fn default_morning_ritual_min() -> u16 {
    45
}

fn default_evening_ritual_min() -> u16 {
    45
}

fn default_sleep_start_min() -> u16 {
    23 * 60
}

fn default_sleep_end_min() -> u16 {
    7 * 60
}

/// Local Space settings persisted in `<Space_Folder>/settings.json` (excluded from sync_oplog).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceSettings {
    pub space_id: String,
    pub space_name: String,
    pub space_path: String,
    pub locale: String,
    pub accent_color: String,
    pub currency: String,
    pub profile_nickname: String,
    pub default_card_view_mode: CardViewMode,
    pub daily_energy_budget: i32,
    pub sleep_start_min: u16,
    pub sleep_end_min: u16,
    #[serde(default)]
    pub chronotype: Chronotype,
    #[serde(default = "default_morning_ritual_min")]
    pub morning_ritual_min: u16,
    #[serde(default = "default_evening_ritual_min")]
    pub evening_ritual_min: u16,
    #[serde(default = "default_sleep_start_min")]
    pub default_sleep_start_min: u16,
    #[serde(default = "default_sleep_end_min")]
    pub default_sleep_end_min: u16,
    #[serde(default)]
    pub sleep_hidden_today: bool,
    pub server_endpoint_id: Option<String>,
    pub cache_limit_gb: u32,
    #[serde(default)]
    pub embedding_api_keys: Vec<String>,
    #[serde(default = "default_embedding_model")]
    pub embedding_model: String,
    #[serde(default = "default_sync_server_url")]
    pub sync_server_url: String,
}

impl Default for SpaceSettings {
    fn default() -> Self {
        Self {
            space_id: "default".to_string(),
            space_name: "InTime Personal".to_string(),
            space_path: String::new(),
            locale: "uk".to_string(),
            accent_color: "#FF7A00".to_string(),
            currency: "UAH".to_string(),
            profile_nickname: "dionisiu".to_string(),
            default_card_view_mode: CardViewMode::Medium,
            daily_energy_budget: 12,
            sleep_start_min: 23 * 60,
            sleep_end_min: 7 * 60,
            chronotype: Chronotype::Normal,
            morning_ritual_min: default_morning_ritual_min(),
            evening_ritual_min: default_evening_ritual_min(),
            default_sleep_start_min: default_sleep_start_min(),
            default_sleep_end_min: default_sleep_end_min(),
            sleep_hidden_today: false,
            server_endpoint_id: None,
            cache_limit_gb: 50,
            embedding_api_keys: Vec::new(),
            embedding_model: default_embedding_model(),
            sync_server_url: default_sync_server_url(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderInfo {
    pub kind: String, // "alarm" | "bell"
    pub offset_minutes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagDto {
    pub id: String,
    pub parent_tag_id: Option<String>,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WeekSchedule {
    /// ISO weekdays 1 (Mon) .. 7 (Sun)
    pub days: Vec<u8>,
    pub start_min: u16,
    pub end_min: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ProjectSchedule {
    #[serde(rename_all = "camelCase")]
    Weekly {
        start_date: String,
        weeks: Vec<WeekSchedule>,
    },
    #[serde(rename_all = "camelCase")]
    Cycle {
        work_days: u8,
        off_days: u8,
        anchor_date: String,
        start_min: u16,
        end_min: u16,
    },
}

/// Parses `YYYY-MM-DD` into days since Unix epoch (1970-01-01).
pub fn parse_ymd_to_days(ymd: &str) -> Option<i64> {
    let mut parts = ymd.trim().split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Evaluates whether `schedule` is active on the calendar date corresponding to `day_start_ts`,
/// returning `Some((start_min, end_min))` when active.
pub fn active_project_window(schedule: &ProjectSchedule, day_start_ts: i64) -> Option<(u16, u16)> {
    // Shift by +12h so local-midnight timestamps in any timezone (UTC-11..UTC+12) map to the right date.
    let target_day = (day_start_ts + 43_200).div_euclid(86_400);
    match schedule {
        ProjectSchedule::Weekly { start_date, weeks } => {
            if weeks.is_empty() {
                return None;
            }
            let start_day = parse_ymd_to_days(start_date)?;
            let target_monday = target_day - (target_day + 3).rem_euclid(7);
            let start_monday = start_day - (start_day + 3).rem_euclid(7);
            let week_diff = (target_monday - start_monday).div_euclid(7);
            let week_idx = week_diff.rem_euclid(weeks.len() as i64) as usize;
            let week = &weeks[week_idx];
            let iso_weekday = ((target_day + 3).rem_euclid(7) + 1) as u8;
            if week.days.contains(&iso_weekday) && week.end_min > week.start_min {
                Some((week.start_min.min(1440), week.end_min.min(1440)))
            } else {
                None
            }
        }
        ProjectSchedule::Cycle {
            work_days,
            off_days,
            anchor_date,
            start_min,
            end_min,
        } => {
            let period = (*work_days as i64) + (*off_days as i64);
            if *work_days == 0 || period <= 0 || end_min <= start_min {
                return None;
            }
            let anchor_day = parse_ymd_to_days(anchor_date)?;
            let phase = (target_day - anchor_day).rem_euclid(period);
            if phase < (*work_days as i64) {
                Some(((*start_min).min(1440), (*end_min).min(1440)))
            } else {
                None
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDto {
    pub id: String,
    pub parent_project_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub card_view_mode: CardViewMode,
    pub show_details: bool,
    pub sort_order: i32,
    pub item_count: i64,
    #[serde(default)]
    pub schedule: Option<ProjectSchedule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskExtDto {
    pub status: TaskStatus,
    pub schedule_state: ScheduleState,
    pub deadline_ts: Option<i64>,
    pub is_all_day: bool,
    pub has_fixed_time: bool,
    pub scheduled_start_ts: Option<i64>,
    pub scheduled_end_ts: Option<i64>,
    pub duration_min: Option<u32>,
    pub energy_kind: EnergyKind,
    pub energy_value: i32,
    pub cost: f64,
    pub priority_w: f64,
    pub parent_task_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitExtDto {
    pub rule_freq: String,
    pub current_streak: i32,
    pub best_streak: i32,
    /// 7-element boolean array [Mon..Sun] for current week
    pub week_log: [bool; 7],
    pub target_duration_min: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionExtDto {
    pub from_node_id: String,
    pub from_node_name: String,
    pub to_node_id: String,
    pub to_node_name: String,
    pub direction: String, // "income" | "expense" | "transfer"
    pub amount: f64,
    pub currency: String,
    pub is_planned: bool,
    pub planned_date: Option<i64>,
    pub counterparty_name: Option<String>,
    pub tx_date: i64,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretExtDto {
    pub host_or_login: String,
    pub masked_preview: String,
    pub require_biometrics: bool,
    pub sync_to_cloud: bool,
    pub rotation_date: Option<i64>,
    pub next_check_date: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectCardDto {
    pub id: String,
    #[serde(rename = "type")]
    pub object_type: ObjectType,
    pub title: String,
    pub description: String,
    pub priority: u8,
    pub accent_color: Option<String>,
    pub custom_icon: Option<String>,
    pub progress_pct: Option<f64>,
    pub reminders: Vec<ReminderInfo>,
    pub created_by: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub created_platform: String,
    pub file_id: Option<String>,
    pub parent_object_id: Option<String>,
    pub parent_object_title: Option<String>,
    pub file_missing: bool,
    pub is_cut_in_buffer: bool,
    pub comments_count: i64,
    pub tags: Vec<TagDto>,
    pub project_id: String,
    pub project_ids: Vec<String>,
    pub metadata: serde_json::Value,
    pub task: Option<TaskExtDto>,
    pub habit: Option<HabitExtDto>,
    pub transaction: Option<TransactionExtDto>,
    pub secret: Option<SecretExtDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLinkEntry {
    pub project_id: String,
    pub project_title: String,
    pub project_icon: Option<String>,
    pub project_color: Option<String>,
    pub link_status: LinkStatus,
    pub trashed_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashedOrArchivedEntry {
    pub project_id: String,
    pub project_title: String,
    pub link_status: LinkStatus,
    pub trashed_at: Option<i64>,
    pub object: ObjectCardDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectRelationsDto {
    pub parents: Vec<ObjectCardDto>,
    pub children: Vec<ObjectCardDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectRelationEdgeDto {
    pub parent_id: String,
    pub child_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionDto {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub filter_ast: serde_json::Value,
    pub sort_config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedItemDto {
    pub id: String,
    pub entity_type: PinnedEntityType,
    pub entity_id: String,
    pub label: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolConfigDto {
    pub tool_id: String,
    pub icon: String,
    pub color: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavStateDto {
    pub bottom_bar: Vec<PinnedItemDto>,
    pub pinned: Vec<PinnedItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferItemDto {
    pub id: String,
    pub object: ObjectCardDto,
    pub source_project_id: Option<String>,
    pub source_project_title: Option<String>,
    pub operation: BufferOperation,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentDto {
    pub id: String,
    pub object_id: String,
    pub author_id: String,
    pub body: String,
    pub created_at: i64,
    pub is_unread: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetNodeDto {
    pub id: String,
    pub kind: BudgetNodeKind,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub target_amount: f64,
    pub planned_monthly: f64,
    pub actual_amount: f64,
    pub planned_amount: f64,
    pub is_system: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetProjectSummaryDto {
    pub project_id: String,
    pub title: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub budget_pinned: bool,
    pub income_actual: f64,
    pub income_planned: f64,
    pub expense_actual: f64,
    pub expense_planned: f64,
    pub net_profit: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonDebtDto {
    pub name: String,
    pub net_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BudgetDebtSummaryDto {
    pub owed_to_me: f64,
    pub i_owe: f64,
    pub by_person: Vec<PersonDebtDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetOverviewDto {
    pub currency: String,
    pub total_income_month: f64,
    pub total_accounts_balance: f64,
    pub total_expense_month: f64,
    pub nodes: Vec<BudgetNodeDto>,
    pub recent_transactions: Vec<ObjectCardDto>,
    pub projects: Vec<BudgetProjectSummaryDto>,
    pub debt_summary: BudgetDebtSummaryDto,
    pub total_transactions_count: u32,
    pub range_start_ts: Option<i64>,
    pub range_end_ts: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SlotType {
    FixedEvent,
    Habit,
    Task,
    Lotus,
    Sleep,
    Buffer,
    ProjectContainer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSlotDto {
    pub id: String,
    pub start_minute: u16,
    pub end_minute: u16,
    pub slot_type: SlotType,
    pub ref_id: Option<String>,
    pub title: String,
    pub is_hard: bool,
    pub buffer_after_minutes: u16,
    pub energy_kind: EnergyKind,
    pub energy_delta: i32,
    pub project_id: Option<String>,
    #[serde(default)]
    pub parent_object_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyCurvePoint {
    pub minute: u16,
    pub energy: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnscheduledItem {
    pub object_id: String,
    pub title: String,
    pub code: UnscheduledCode,
    pub energy_delta: i32,
    pub duration_min: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleResultDto {
    pub slots: Vec<ScheduleSlotDto>,
    pub energy_curve: Vec<EnergyCurvePoint>,
    pub initial_energy: i32,
    pub remaining_energy: i32,
    pub unscheduled: Vec<UnscheduledItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticEdgeDto {
    pub source_id: String,
    pub target_id: String,
    pub similarity: f64,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddingUpsertDto {
    pub object_id: String,
    pub model: String,
    pub vector: Vec<f64>,
    pub content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectGravityDto {
    pub object_id: String,
    pub project_id: String,
    pub similarity: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CspBenchmarkRowDto {
    pub task_count: usize,
    pub horizon_days: usize,
    pub elapsed_ms: f64,
    pub hard_collisions: usize,
    pub fragmentation_pct: f64,
    pub min_day_energy: i32,
    pub min_evening_energy: i32,
    pub placed_count: usize,
    pub lotus_count: usize,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqliteBenchmarkRowDto {
    pub operation: String,
    pub iterations: usize,
    pub avg_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub ops_per_sec: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NfrBenchmarkSuiteDto {
    pub csp_rows: Vec<CspBenchmarkRowDto>,
    pub sqlite_rows: Vec<SqliteBenchmarkRowDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroStatsDto {
    pub total_sessions: i64,
    pub global_k_err: f64,
    pub last_session_ended_at: Option<i64>,
}
