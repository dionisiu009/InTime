use intime_scheduler::domain::{PomodoroSession, TaskItem, TaskStatus, UserProfile};
use intime_scheduler::graph::KnowledgeGraph;
use intime_scheduler::scheduler::csp::{solve_daily_schedule, CspWeights};
use intime_scheduler::scheduler::filter::{score_and_cull, FilterConfig};
use intime_scheduler::storage::LocalStorage;

#[test]
fn test_sqlite_crud_triggers_and_full_schedule_pipeline() {
    let mut db = LocalStorage::open_in_memory().expect("Помилка відкриття in-memory SQLite");
    let user_id = "user-1";

    let t1 = TaskItem {
        id: "task-1".into(),
        title: "Налаштувати SQLite тригери".into(),
        category: "dev".into(),
        planned_minutes: 45,
        adjusted_minutes: 45,
        deadline_ts: None,
        cognitive_load: 0.85,
        cost: 0.0,
        status: TaskStatus::Active,
        weight_w: 0.0,
        semantic_score: 0.8,
        financial_ok: true,
        embedding: Vec::new(),
        splittable: true,
        culling_reason: None,
    };
    db.create_task(user_id, &t1).unwrap();

    db.add_budget_entry("b-1", user_id, "LimitReserve", 0.0, "dev", 1000.0, "2026-12")
        .unwrap();
    db.record_pomodoro_session(&PomodoroSession {
        id: "pom-1".into(),
        task_id: "task-1".into(),
        category: "dev".into(),
        planned_minutes: 30.0,
        actual_minutes: 36.0,
        interruptions: 0,
        ended_at: 1_700_000_000,
    })
    .unwrap();

    let tasks = db.list_tasks(user_id).unwrap();
    assert_eq!(tasks.len(), 1);

    let sessions = db.list_pomodoro_sessions().unwrap();
    let budgets = db.get_available_budgets(user_id).unwrap();
    let graph = KnowledgeGraph::new();

    let scored = score_and_cull(
        tasks,
        &[],
        &[],
        &sessions,
        &budgets,
        &graph,
        0,
        &FilterConfig::default(),
    );
    db.update_scored_tasks(&scored).unwrap();

    let schedule = solve_daily_schedule(
        &scored,
        &[],
        &graph,
        &UserProfile::default(),
        0,
        &CspWeights::default(),
    );
    db.replace_schedule_slots(user_id, &schedule.slots).unwrap();

    let saved_slots = db.list_schedule_slots(user_id).unwrap();
    assert_eq!(saved_slots.len(), 1);

    // Перевірка, що SQL-тригери автоматично записали дельти в sync_oplog
    let oplog = db.fetch_unsynced_oplog(50).unwrap();
    assert!(oplog.len() >= 4); // task INSERT + budget INSERT + task UPDATE + slot INSERT

    let seq_ids: Vec<i64> = oplog.iter().map(|e| e.seq_id).collect();
    let marked = db.mark_oplog_synced(&seq_ids).unwrap();
    assert_eq!(marked, seq_ids.len());
    assert!(db.fetch_unsynced_oplog(50).unwrap().is_empty());
}
