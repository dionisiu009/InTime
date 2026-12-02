use std::collections::HashMap;

use intime_scheduler::domain::{
    GoalItem, PomodoroSession, ScheduleSlot, SlotType, TaskItem, TaskStatus, UserProfile,
};
use intime_scheduler::graph::{EdgeRelation, KnowledgeGraph};
use intime_scheduler::privacy::mask_sensitive_tokens;
use intime_scheduler::scheduler::csp::{solve_daily_schedule, CspWeights};
use intime_scheduler::scheduler::drift::replan_remaining_day;
use intime_scheduler::scheduler::filter::{
    compute_financial_feasibility, compute_pomodoro_stats, score_and_cull, FilterConfig,
};

fn sample_task(id: &str, title: &str, minutes: u32, cog: f64, cost: f64, vec: Vec<f64>) -> TaskItem {
    TaskItem {
        id: id.to_string(),
        title: title.to_string(),
        category: "dev".to_string(),
        planned_minutes: minutes,
        adjusted_minutes: minutes,
        deadline_ts: None,
        cognitive_load: cog,
        cost,
        status: TaskStatus::Active,
        weight_w: 0.0,
        semantic_score: 0.5,
        financial_ok: true,
        embedding: vec,
        splittable: true,
        culling_reason: None,
    }
}

#[test]
fn test_bayesian_pomodoro_smoothing() {
    let sessions = vec![
        PomodoroSession {
            id: "p1".into(),
            task_id: "t1".into(),
            category: "dev".into(),
            planned_minutes: 30.0,
            actual_minutes: 45.0,
            interruptions: 1,
            ended_at: 100,
        },
        PomodoroSession {
            id: "p2".into(),
            task_id: "t2".into(),
            category: "dev".into(),
            planned_minutes: 30.0,
            actual_minutes: 39.0,
            interruptions: 0,
            ended_at: 200,
        },
    ];
    let (k_hat, sigma) = compute_pomodoro_stats(&sessions, "dev", 1.1, 5);
    assert!(k_hat > 1.15 && k_hat < 1.35);
    assert!(sigma > 0.0);
}

#[test]
fn test_essentialist_culling_and_financial_filter() {
    assert_eq!(compute_financial_feasibility(0.0, 0.0), 1.0);
    assert_eq!(compute_financial_feasibility(100.0, 200.0), 0.75);
    assert_eq!(compute_financial_feasibility(500.0, 200.0), 0.0);

    let goals = vec![GoalItem {
        id: "g1".into(),
        title: "Захистити магістерську".into(),
        priority_w: 1.0,
        embedding: vec![1.0, 0.0],
    }];
    let soul = vec![1.0, 0.0];
    let mut budgets = HashMap::new();
    budgets.insert("dev".to_string(), 100.0);

    let tasks = vec![
        sample_task("t_core", "Написати ядро Rust", 60, 0.9, 0.0, vec![1.0, 0.0]),
        sample_task("t_expensive", "Купити дорогий сервер", 30, 0.3, 500.0, vec![1.0, 0.0]),
        sample_task("t_noise", "Дрібна рутина", 30, 0.2, 0.0, vec![0.0, 1.0]),
    ];

    let graph = KnowledgeGraph::new();
    let cfg = FilterConfig::default();
    let scored = score_and_cull(tasks, &goals, &soul, &[], &budgets, &graph, 0, &cfg);

    let core = scored.iter().find(|s| s.task.id == "t_core").unwrap();
    let expensive = scored.iter().find(|s| s.task.id == "t_expensive").unwrap();

    assert_eq!(core.task.status, TaskStatus::Active);
    assert_eq!(expensive.task.status, TaskStatus::Backlog);
    assert!(!expensive.task.financial_ok);
}

#[test]
fn test_csp_respects_hard_slots_precedence_and_circadian_energy() {
    let goals = vec![GoalItem {
        id: "g1".into(),
        title: "Диплом".into(),
        priority_w: 1.0,
        embedding: vec![1.0, 0.0],
    }];
    let soul = vec![1.0, 0.0];
    let budgets = HashMap::new();
    let mut graph = KnowledgeGraph::new();
    graph.add_edge("t_first", "t_second", EdgeRelation::Blocks, 1.0);

    let tasks = vec![
        sample_task("t_first", "Спроєктувати схему БД", 50, 0.9, 0.0, vec![1.0, 0.0]),
        sample_task("t_second", "Реалізувати міграції", 50, 0.85, 0.0, vec![1.0, 0.0]),
    ];

    let scored = score_and_cull(tasks, &goals, &soul, &[], &budgets, &graph, 0, &FilterConfig::default());

    let hard_slots = vec![
        ScheduleSlot {
            id: "sleep".into(),
            start_minute: 0,
            end_minute: 480,
            slot_type: SlotType::Rest,
            ref_id: None,
            title: "Сон".into(),
            is_hard: true,
            buffer_after_minutes: 0,
        },
        ScheduleSlot {
            id: "meet".into(),
            start_minute: 600,
            end_minute: 660,
            slot_type: SlotType::FixedEvent,
            ref_id: None,
            title: "Зустріч".into(),
            is_hard: true,
            buffer_after_minutes: 0,
        },
    ];

    let profile = UserProfile::default();
    let res = solve_daily_schedule(&scored, &hard_slots, &graph, &profile, 0, &CspWeights::default());

    assert_eq!(res.metrics.hard_conflicts, 0);
    assert!(res.unscheduled_task_ids.is_empty());

    let s1 = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("t_first")).unwrap();
    let s2 = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("t_second")).unwrap();
    assert!(s1.start_minute >= 480);
    assert!(s1.end_minute <= s2.start_minute);
    assert!(res.metrics.energy_alignment_index > 0.7);
}

#[test]
fn test_pomodoro_drift_buffer_absorption_and_replan() {
    let profile = UserProfile::default();
    let graph = KnowledgeGraph::new();
    let existing = vec![
        ScheduleSlot {
            id: "active_1".into(),
            start_minute: 540,
            end_minute: 600,
            slot_type: SlotType::Task,
            ref_id: Some("t1".into()),
            title: "Поточне завдання".into(),
            is_hard: false,
            buffer_after_minutes: 15,
        },
        ScheduleSlot {
            id: "hard_meet".into(),
            start_minute: 660,
            end_minute: 720,
            slot_type: SlotType::FixedEvent,
            ref_id: None,
            title: "Жорстка зустріч".into(),
            is_hard: true,
            buffer_after_minutes: 0,
        },
    ];

    let absorbed = replan_remaining_day("active_1", 10, &[], &existing, &graph, &profile, 0);
    let active_after = absorbed.slots.iter().find(|s| s.id == "active_1").unwrap();
    assert_eq!(active_after.end_minute, 610);
    assert_eq!(active_after.buffer_after_minutes, 5);
}

#[test]
fn test_pii_anonymizer() {
    let raw = "Написати ivan@example.com, тел +380501234567, оплатити 1500 UAH";
    let masked = mask_sensitive_tokens(raw);
    assert!(masked.contains("<EMAIL>"));
    assert!(masked.contains("<PHONE>"));
    assert!(masked.contains("<AMOUNT>"));
    assert!(!masked.contains("ivan@example.com"));
}
