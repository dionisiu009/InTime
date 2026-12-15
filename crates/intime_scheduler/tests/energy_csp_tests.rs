use intime_core::{
    active_project_window, parse_ymd_to_days, Chronotype, EnergyKind, ProjectSchedule, SlotType,
    TaskStatus, UnscheduledCode, WeekSchedule,
};
use intime_scheduler::graph::{EdgeRelation, KnowledgeGraph};
use intime_scheduler::scheduler::csp::{
    compute_awake_window, compute_break_minutes, compute_evening_start_min,
    generate_circadian_profile, solve_daily_schedule, SchedulerConfig, DEEP_WORK_LIMIT_MIN,
    MAX_DAILY_ENERGY_BUDGET,
};
use intime_scheduler::scheduler::drift::replan_remaining_day;
use intime_scheduler::scheduler::energy::calculate_energy_delta;
use intime_scheduler::scheduler::scoring::{
    classify_bucket, classify_date_tier, partition_and_score, DateTier, FilterBucket,
    SchedulableTask, TaskCashflow,
};

fn base_task(id: &str, title: &str) -> SchedulableTask {
    SchedulableTask {
        id: id.to_string(),
        title: title.to_string(),
        priority: 0,
        status: TaskStatus::Todo,
        deadline_ts: None,
        is_all_day: false,
        has_fixed_time: false,
        scheduled_start_ts: None,
        scheduled_end_ts: None,
        duration_min: None,
        energy_kind: EnergyKind::Neutral,
        energy_value: None,
        project_id: None,
        parent_object_id: None,
        tag_ids: Vec::new(),
        linked_expenses: Vec::new(),
        linked_incomes: Vec::new(),
    }
}

#[test]
fn test_energy_round_half_up_formula() {
    assert_eq!(calculate_energy_delta(30, EnergyKind::Neutral), (0, 0));
    assert_eq!(calculate_energy_delta(15, EnergyKind::Bolt1), (1, -1));
    assert_eq!(calculate_energy_delta(30, EnergyKind::Bolt2), (2, -2));
    assert_eq!(calculate_energy_delta(45, EnergyKind::Bolt1), (2, -2));
    assert_eq!(calculate_energy_delta(10, EnergyKind::Bolt1), (1, -1));
    assert_eq!(calculate_energy_delta(60, EnergyKind::Lotus), (2, 2));
    assert_eq!(calculate_energy_delta(90, EnergyKind::Bolt3), (9, -9));
}

#[test]
fn test_filter_buckets_and_all_day_ignored() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let day_end = day_start + 86_400;

    let mut all_day = base_task("1", "All day");
    all_day.is_all_day = true;
    all_day.duration_min = Some(60);
    assert_eq!(
        classify_bucket(&all_day, day_start, day_end),
        Some(FilterBucket::AllDay)
    );

    let mut fixed = base_task("2", "Fixed meeting");
    fixed.has_fixed_time = true;
    fixed.scheduled_start_ts = Some(day_start + 10 * 3600);
    fixed.scheduled_end_ts = Some(day_start + 11 * 3600);
    assert_eq!(
        classify_bucket(&fixed, day_start, day_end),
        Some(FilterBucket::FixedToday)
    );

    let mut cand = base_task("3", "Candidate");
    cand.energy_kind = EnergyKind::Bolt2;
    assert_eq!(
        classify_bucket(&cand, day_start, day_end),
        Some(FilterBucket::CspCandidate)
    );

    let unsched = base_task("4", "No metadata");
    assert_eq!(
        classify_bucket(&unsched, day_start, day_end),
        Some(FilterBucket::Unscheduled)
    );

    let mut done = base_task("5", "Done");
    done.status = TaskStatus::Done;
    done.duration_min = Some(30);
    assert_eq!(classify_bucket(&done, day_start, day_end), None);
}

#[test]
fn test_echelons_order_overdue_before_today_before_future() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 8 * 3600;
    let day_end = day_start + 86_400;

    assert_eq!(
        classify_date_tier(Some(now - 60), now, day_end),
        DateTier::Overdue
    );
    assert_eq!(
        classify_date_tier(Some(now + 3600), now, day_end),
        DateTier::Today
    );
    assert_eq!(
        classify_date_tier(Some(now + 3 * 86_400), now, day_end),
        DateTier::Within7Days
    );
    assert_eq!(
        classify_date_tier(Some(now + 20 * 86_400), now, day_end),
        DateTier::Within30Days
    );
    assert_eq!(
        classify_date_tier(Some(now + 90 * 86_400), now, day_end),
        DateTier::Within360Days
    );
    assert_eq!(
        classify_date_tier(Some(now + 400 * 86_400), now, day_end),
        DateTier::BeyondOrNone
    );

    let mut t_future = base_task("fut", "Future high prio");
    t_future.priority = 3;
    t_future.deadline_ts = Some(now + 5 * 86_400);
    t_future.duration_min = Some(30);

    let mut t_today = base_task("tod", "Today low prio");
    t_today.priority = 0;
    t_today.deadline_ts = Some(now + 4 * 3600);
    t_today.duration_min = Some(30);

    let mut t_overdue = base_task("ov", "Overdue");
    t_overdue.priority = 0;
    t_overdue.deadline_ts = Some(now - 3600);
    t_overdue.duration_min = Some(30);

    let graph = KnowledgeGraph::new();
    let part = partition_and_score(
        &[t_future, t_today, t_overdue],
        &graph,
        day_start,
        now,
        1.0,
        0.0,
    );
    let ids: Vec<&str> = part.candidates.iter().map(|c| c.task.id.as_str()).collect();
    assert_eq!(ids, vec!["ov", "tod", "fut"]);
}

#[test]
fn test_auto_lotus_and_burnout_protection() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let config = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        daily_energy_budget: 8,
        global_k_err: 1.0,
        sigma_err: 0.0,
        ..SchedulerConfig::default()
    };

    // Heavy today task consumes 6 energy (60m * 3 / 30 = 6) -> leaves 2 energy (< 25% of 8)
    let mut heavy1 = base_task("h1", "Heavy today");
    heavy1.deadline_ts = Some(now + 5 * 3600);
    heavy1.duration_min = Some(60);
    heavy1.energy_kind = EnergyKind::Bolt3;

    // Another heavy today task consumes 3 energy -> dips to -1 in the evening (>= -5 floor)
    let mut heavy2 = base_task("h2", "Heavy today 2");
    heavy2.deadline_ts = Some(day_start + 21 * 3600);
    heavy2.duration_min = Some(30);
    heavy2.energy_kind = EnergyKind::Bolt3;

    // Future heavy task (Echelon 3) should be blocked by InsufficientEnergy when energy <= 0
    let mut future_heavy = base_task("fh", "Future Bolt3");
    future_heavy.deadline_ts = Some(now + 3 * 86_400);
    future_heavy.duration_min = Some(60);
    future_heavy.energy_kind = EnergyKind::Bolt3;

    // Lotus task (even with later score) should be promoted when energy < 25%
    let mut lotus = base_task("lotus", "Recovery Walk");
    lotus.deadline_ts = Some(now + 4 * 86_400);
    lotus.duration_min = Some(30);
    lotus.energy_kind = EnergyKind::Lotus;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[heavy1, heavy2, future_heavy, lotus], &[], &graph, &config);

    // Assert lotus was placed
    assert!(
        res.slots.iter().any(|s| s.ref_id.as_deref() == Some("lotus")),
        "Lotus recovery task must be placed when energy dips"
    );

    // Assert future_heavy was rejected with InsufficientEnergy
    assert!(
        res.unscheduled
            .iter()
            .any(|u| u.object_id == "fh" && u.code == UnscheduledCode::InsufficientEnergy),
        "Future Bolt3 task must be rejected with InsufficientEnergy when energy <= 0: {:?}",
        res.unscheduled
    );
}

#[test]
fn test_fixed_obstacle_no_overlap_and_dependencies() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let config = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        global_k_err: 1.0,
        sigma_err: 0.0,
        ..SchedulerConfig::default()
    };

    let mut fixed = base_task("fx", "Hard Meeting");
    fixed.has_fixed_time = true;
    fixed.scheduled_start_ts = Some(day_start + 10 * 3600);
    fixed.scheduled_end_ts = Some(day_start + 11 * 3600);
    fixed.energy_kind = EnergyKind::Bolt1;

    let mut t1 = base_task("t1", "Step 1");
    t1.deadline_ts = Some(day_start + 20 * 3600);
    t1.duration_min = Some(45);
    t1.priority = 2;

    let mut t2 = base_task("t2", "Step 2");
    t2.deadline_ts = Some(day_start + 18 * 3600);
    t2.duration_min = Some(45);
    t2.priority = 3; // Higher priority, but blocked by t1!

    let mut graph = KnowledgeGraph::new();
    graph.add_edge("t1", "t2", EdgeRelation::Blocks, 1.0);

    let res = solve_daily_schedule(&[fixed, t1, t2], &[], &graph, &config);

    let s1 = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("t1")).unwrap();
    let s2 = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("t2")).unwrap();
    let fx = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("fx")).unwrap();

    assert!(s1.end_minute <= s2.start_minute, "Dependency order violated");
    assert!(
        s1.end_minute <= fx.start_minute || s1.start_minute >= fx.end_minute,
        "Soft slot overlaps fixed obstacle"
    );
    assert!(
        s2.end_minute <= fx.start_minute || s2.start_minute >= fx.end_minute,
        "Soft slot overlaps fixed obstacle"
    );
}

#[test]
fn test_drift_replanning_shifts_remaining_without_moving_hard() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let config = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        global_k_err: 1.0,
        sigma_err: 0.0,
        ..SchedulerConfig::default()
    };

    let mut fx = base_task("fx", "Lunch Lock");
    fx.has_fixed_time = true;
    fx.scheduled_start_ts = Some(day_start + 12 * 3600);
    fx.scheduled_end_ts = Some(day_start + 13 * 3600);

    let mut t1 = base_task("t1", "Active task");
    t1.deadline_ts = Some(day_start + 20 * 3600);
    t1.duration_min = Some(60);
    t1.priority = 3;

    let mut t2 = base_task("t2", "Followup task");
    t2.deadline_ts = Some(day_start + 21 * 3600);
    t2.duration_min = Some(45);
    t2.priority = 1;

    let graph = KnowledgeGraph::new();
    let tasks = vec![fx, t1, t2];
    let initial = solve_daily_schedule(&tasks, &[], &graph, &config);
    let t1_initial = initial.slots.iter().find(|s| s.ref_id.as_deref() == Some("t1")).unwrap();

    let replanned = replan_remaining_day("t1", 30, &tasks, &initial.slots, &graph, &config);
    let t1_after = replanned.slots.iter().find(|s| s.ref_id.as_deref() == Some("t1")).unwrap();
    let fx_after = replanned.slots.iter().find(|s| s.ref_id.as_deref() == Some("fx")).unwrap();
    let t2_after = replanned.slots.iter().find(|s| s.ref_id.as_deref() == Some("t2")).unwrap();

    assert_eq!(t1_after.end_minute, t1_initial.end_minute + 30);
    assert_eq!(fx_after.start_minute, 12 * 60);
    assert_eq!(fx_after.end_minute, 13 * 60);
    assert!(t2_after.start_minute >= t1_after.end_minute);
}

#[test]
fn test_daytime_non_negative_and_evening_floor_minus_5() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let config = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        daily_energy_budget: 10,
        global_k_err: 1.0,
        sigma_err: 0.0,
        ..SchedulerConfig::default()
    };

    // Morning/daytime task spending 10 (-10 -> balance 0)
    let mut morning = base_task("m", "Morning sprint");
    morning.deadline_ts = Some(now + 2 * 3600);
    morning.duration_min = Some(100);
    morning.energy_kind = EnergyKind::Bolt3; // 100*3/30 = -10
    morning.priority = 3;

    // Task spending 4 (-4 -> balance -4, allowed ONLY in the evening >= 17:00)
    let mut evening_debt = base_task("ev", "Mild debt task");
    evening_debt.deadline_ts = Some(day_start + 22 * 3600);
    evening_debt.duration_min = Some(60);
    evening_debt.energy_kind = EnergyKind::Bolt2; // -4

    // Huge task (-22) exceeds budget 10 even with -5 floor -> must NOT be placed!
    let mut excessive = base_task("ex", "Way too heavy");
    excessive.deadline_ts = Some(day_start + 21 * 3600);
    excessive.duration_min = Some(220);
    excessive.energy_kind = EnergyKind::Bolt3; // -22

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[morning, evening_debt, excessive], &[], &graph, &config);

    // Every daytime point before evening_start_min must stay >= 0; overall balance must stay >= -5
    let evening_min = config.effective_evening_start_min();
    for pt in &res.energy_curve {
        if pt.minute < evening_min {
            assert!(pt.energy >= 0, "Energy dipped negative before evening_start_min ({evening_min}): {:?}", pt);
        }
        assert!(pt.energy >= -5, "Energy dropped below -5 floor: {:?}", pt);
    }

    // Mild debt task (-4) must be placed in evening (>= evening_start_min)
    let ev_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("ev"));
    if let Some(slot) = ev_slot {
        assert!(slot.end_minute >= evening_min, "Debt task scheduled too early (evening={evening_min}): {:?}", slot);
    }

    // Excessive -22 task must be rejected as InsufficientEnergy
    assert!(
        res.unscheduled
            .iter()
            .any(|u| u.object_id == "ex" && u.code == UnscheduledCode::InsufficientEnergy),
        "Excessive task should be rejected: {:?}",
        res.unscheduled
    );
}

#[test]
fn test_deterministic_stepped_breaks_and_lotus_5m() {
    assert_eq!(compute_break_minutes(EnergyKind::Lotus, 1), 5);
    assert_eq!(compute_break_minutes(EnergyKind::Lotus, 15), 5);
    assert_eq!(compute_break_minutes(EnergyKind::Neutral, 0), 5);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt1, 2), 5);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt1, 3), 10);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt2, 4), 10);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt2, 5), 15);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 7), 15);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 8), 20);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 9), 20);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 10), 30);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 14), 30);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 15), 45);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 20), 45);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 21), 60);
    assert_eq!(compute_break_minutes(EnergyKind::Bolt3, 40), 60);

    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let config = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        daily_energy_budget: 25,
        global_k_err: 1.0,
        sigma_err: 0.0,
        ..SchedulerConfig::default()
    };

    // Heavy drain (-9) -> 20m break
    let mut heavy = base_task("heavy", "Heavy drain");
    heavy.deadline_ts = Some(day_start + 20 * 3600);
    heavy.duration_min = Some(90);
    heavy.energy_kind = EnergyKind::Bolt3; // -9

    // Small drain (-1) -> 5m break
    let mut light = base_task("light", "Light drain");
    light.deadline_ts = Some(day_start + 21 * 3600);
    light.duration_min = Some(30);
    light.energy_kind = EnergyKind::Bolt1; // -1

    // Rest task (Lotus, +1) -> 5m fixed break
    let mut lotus = base_task("rest", "Rest break");
    lotus.deadline_ts = Some(day_start + 22 * 3600);
    lotus.duration_min = Some(30);
    lotus.energy_kind = EnergyKind::Lotus;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[heavy, light, lotus], &[], &graph, &config);

    let heavy_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("heavy")).unwrap();
    let light_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("light")).unwrap();
    let lotus_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("rest")).unwrap();

    assert_eq!(heavy_slot.buffer_after_minutes, 20);
    assert_eq!(light_slot.buffer_after_minutes, 5);
    assert_eq!(lotus_slot.buffer_after_minutes, 5);

    // Ensure sequential non-sleep soft slots do not encroach into the preceding break
    let soft: Vec<_> = res.slots.iter().filter(|s| s.slot_type != intime_core::SlotType::Sleep).collect();
    for pair in soft.windows(2) {
        assert!(
            pair[1].start_minute >= pair[0].end_minute + pair[0].buffer_after_minutes,
            "Slot {:?} starts before break after {:?} finishes",
            pair[1],
            pair[0]
        );
    }
}

#[test]
fn test_current_time_floor_and_wake_sleep_buffers() {
    let day_start = 1_700_000_000_i64;
    let now = day_start + 17 * 3600; // 17:00 local time

    // 1. Evening planning: start_from_minute = 17:00 -> no task may be placed before 17:00
    let evening_cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 17 * 60,
        sleep_start_min: 23 * 60,
        sleep_end_min: 7 * 60,
        wake_buffer_min: 45,
        sleep_buffer_min: 45,
        daily_energy_budget: 20,
        global_k_err: 1.0,
        sigma_err: 0.0,
        ..SchedulerConfig::default()
    };

    let mut ev_task = base_task("ev1", "Evening task");
    ev_task.deadline_ts = Some(day_start + 21 * 3600);
    ev_task.duration_min = Some(60);
    ev_task.energy_kind = EnergyKind::Bolt1;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[ev_task], &[], &graph, &evening_cfg);
    let slot = res
        .slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some("ev1"))
        .expect("evening task should fit before wind-down buffer");
    assert!(
        slot.start_minute >= 17 * 60,
        "Task scheduled at {} before 17:00 current time",
        slot.start_minute
    );
    assert!(
        slot.end_minute <= 23 * 60 - 45,
        "Task ended at {} inside 45m bedtime wind-down buffer",
        slot.end_minute
    );

    // 2. Morning planning: start_from_minute = 06:00, wake at 07:00 + 45m buffer -> starts >= 07:45
    let morning_cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: day_start + 6 * 3600,
        start_from_minute: 6 * 60,
        sleep_start_min: 23 * 60,
        sleep_end_min: 7 * 60,
        wake_buffer_min: 45,
        sleep_buffer_min: 45,
        daily_energy_budget: 20,
        global_k_err: 1.0,
        sigma_err: 0.0,
        ..SchedulerConfig::default()
    };
    let mut mo_task = base_task("mo1", "Morning task");
    mo_task.deadline_ts = Some(day_start + 12 * 3600);
    mo_task.duration_min = Some(45);
    mo_task.energy_kind = EnergyKind::Bolt1;

    let res_mo = solve_daily_schedule(&[mo_task], &[], &graph, &morning_cfg);
    let mo_slot = res_mo
        .slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some("mo1"))
        .expect("morning task should fit after wake buffer");
    assert!(
        mo_slot.start_minute >= 7 * 60 + 45,
        "Morning task scheduled at {} inside 45m wake buffer",
        mo_slot.start_minute
    );
}

#[test]
fn test_only_overdue_and_today_preserves_existing_timeline() {
    let day_start = 1_700_000_000_i64 - (1_700_000_000_i64 % 86_400);
    let now = day_start + 9 * 3600;
    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 9 * 60,
        sleep_start_min: 23 * 60,
        sleep_end_min: 7 * 60,
        wake_buffer_min: 30,
        sleep_buffer_min: 30,
        daily_energy_budget: 20,
        global_k_err: 1.0,
        sigma_err: 0.0,
        only_overdue_and_today: true,
        ..SchedulerConfig::default()
    };

    // 1. Existing task already placed on today's timeline (even with has_fixed_time = false) -> must NOT move!
    let mut already_today = base_task("existing_today", "Already on timeline");
    already_today.has_fixed_time = false;
    already_today.scheduled_start_ts = Some(day_start + 14 * 3600);
    already_today.scheduled_end_ts = Some(day_start + 15 * 3600);
    already_today.duration_min = Some(60);
    already_today.deadline_ts = Some(day_start + 14 * 3600);

    // 2. Overdue task from yesterday WITH a fixed time -> must be picked up and moved to today >= 09:00
    let mut overdue_timed = base_task("ov_timed", "Missed yesterday timed task");
    overdue_timed.has_fixed_time = true;
    overdue_timed.scheduled_start_ts = Some(day_start - 12 * 3600);
    overdue_timed.scheduled_end_ts = Some(day_start - 11 * 3600);
    overdue_timed.deadline_ts = Some(day_start - 12 * 3600);
    overdue_timed.duration_min = Some(60);
    overdue_timed.energy_kind = EnergyKind::Bolt2;

    // 3. Today task without time -> must be scheduled onto today's timeline
    let mut today_untimed = base_task("today_untimed", "Today untimed task");
    today_untimed.deadline_ts = Some(day_start + 20 * 3600);
    today_untimed.duration_min = Some(45);
    today_untimed.energy_kind = EnergyKind::Bolt1;

    // 4. Future task (+3 days) -> must be ignored when only_overdue_and_today is true
    let mut future_task = base_task("future", "Future task");
    future_task.deadline_ts = Some(now + 3 * 86_400);
    future_task.duration_min = Some(60);
    future_task.energy_kind = EnergyKind::Bolt2;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(
        &[already_today, overdue_timed, today_untimed, future_task],
        &[],
        &graph,
        &cfg,
    );

    let ex = res
        .slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some("existing_today"))
        .expect("existing today task should remain on timeline");
    assert_eq!(ex.start_minute, 14 * 60);
    assert_eq!(ex.end_minute, 15 * 60);
    assert!(ex.is_hard);

    let ov = res
        .slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some("ov_timed"))
        .expect("overdue timed task should be rescheduled onto today");
    assert!(ov.start_minute >= 9 * 60);
    assert!(!ov.is_hard);
    assert!(ov.end_minute <= ex.start_minute || ov.start_minute >= ex.end_minute);

    let tod = res
        .slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some("today_untimed"))
        .expect("today untimed task should be scheduled onto today");
    assert!(tod.start_minute >= 9 * 60);
    assert!(!tod.is_hard);
    assert!(tod.end_minute <= ex.start_minute || tod.start_minute >= ex.end_minute);

    assert!(
        !res.slots.iter().any(|s| s.ref_id.as_deref() == Some("future")),
        "future task must not be placed on today's timeline"
    );
    assert!(
        !res.unscheduled.iter().any(|u| u.object_id == "future"),
        "future task must be excluded cleanly, not added to unscheduled"
    );
}

#[test]
fn test_overdue_scheduled_yesterday_with_post_midnight_deadline_schedules_cleanly() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    // Simulates 00:19 right after midnight
    let now = day_start + 19 * 60;
    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60 + 45, // wake 07:00 + 45m buffer
        sleep_start_min: 22 * 60,
        sleep_end_min: 7 * 60,
        wake_buffer_min: 45,
        sleep_buffer_min: 45,
        daily_energy_budget: 12,
        global_k_err: 1.0,
        sigma_err: 0.0,
        only_overdue_and_today: true,
        ..SchedulerConfig::default()
    };

    // Task was scheduled yesterday 20:00–20:35, while deadline_ts was 00:30 today (inside sleep)
    let mut walk = base_task("walk", "Вечірня прогулянка без телефону");
    walk.scheduled_start_ts = Some(day_start - 4 * 3600);
    walk.scheduled_end_ts = Some(day_start - 4 * 3600 + 35 * 60);
    walk.deadline_ts = Some(day_start + 30 * 60);
    walk.duration_min = Some(30);
    walk.energy_kind = EnergyKind::Lotus;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[walk], &[], &graph, &cfg);

    assert!(
        !res.unscheduled
            .iter()
            .any(|u| u.object_id == "walk" && u.code == UnscheduledCode::DeadlineConflict),
        "Task with pre-wake overnight deadline must NOT fail with DeadlineConflict: {:?}",
        res.unscheduled
    );
    let slot = res
        .slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some("walk"))
        .expect("Overdue/carried-over Lotus walk should be placed on today's timeline");
    assert!(slot.start_minute >= 7 * 60 + 45);
    assert!(slot.end_minute <= 22 * 60 - 45);
}

#[test]
fn test_budget_filter_and_income_before_expense_chain() {
    use std::collections::HashMap;

    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 8 * 3600;
    let mut balances = HashMap::new();
    balances.insert("acc_mono".to_string(), 100.0);

    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 8 * 60,
        daily_energy_budget: 20,
        global_k_err: 1.0,
        sigma_err: 0.0,
        only_overdue_and_today: true,
        account_balances: balances,
        ..SchedulerConfig::default()
    };

    // 1. Expense task needs 500 UAH on acc_mono (currently only 100 UAH), NO income -> rejected InsufficientBudget
    let mut unaffordable = base_task("exp_fail", "Buy GPU without income");
    unaffordable.deadline_ts = Some(day_start + 18 * 3600);
    unaffordable.duration_min = Some(30);
    unaffordable.priority = 3;
    unaffordable.linked_expenses.push(TaskCashflow {
        account_id: "acc_mono".into(),
        amount: 500.0,
    });

    let graph = KnowledgeGraph::new();
    let res1 = solve_daily_schedule(&[unaffordable], &[], &graph, &cfg);
    assert!(
        res1.unscheduled
            .iter()
            .any(|u| u.object_id == "exp_fail" && u.code == UnscheduledCode::InsufficientBudget),
        "Expense exceeding balance without planned income must be rejected with InsufficientBudget: {:?}",
        res1.unscheduled
    );

    // 2. Expense task needs 500 UAH, and another task yields +600 UAH to acc_mono ->
    //    income task MUST be placed strictly BEFORE expense task!
    let mut expense = base_task("exp_ok", "Pay server hosting");
    expense.deadline_ts = Some(day_start + 18 * 3600);
    expense.duration_min = Some(30);
    expense.priority = 3; // Higher priority than income, yet income must come first!
    expense.linked_expenses.push(TaskCashflow {
        account_id: "acc_mono".into(),
        amount: 500.0,
    });

    let mut income = base_task("inc_ok", "Receive client invoice");
    income.deadline_ts = Some(day_start + 20 * 3600);
    income.duration_min = Some(45);
    income.priority = 1;
    income.linked_incomes.push(TaskCashflow {
        account_id: "acc_mono".into(),
        amount: 600.0,
    });

    let res2 = solve_daily_schedule(&[expense, income], &[], &graph, &cfg);
    let inc_slot = res2
        .slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some("inc_ok"))
        .expect("Income task should be scheduled");
    let exp_slot = res2
        .slots
        .iter()
        .find(|s| s.ref_id.as_deref() == Some("exp_ok"))
        .expect("Expense task should be scheduled after covering income");
    assert!(
        inc_slot.end_minute <= exp_slot.start_minute,
        "Income task (ends {}) must finish before dependent expense task (starts {})",
        inc_slot.end_minute,
        exp_slot.start_minute
    );
}

#[test]
fn test_dynamic_circadian_profiles_and_evening_threshold() {
    let cfg = SchedulerConfig {
        sleep_start_min: 23 * 60,
        sleep_end_min: 7 * 60,
        wake_buffer_min: 45,
        sleep_buffer_min: 45,
        sleep_enabled: true,
        chronotype: Chronotype::Normal,
        ..SchedulerConfig::default()
    };
    let (awake_start, awake_dur) = compute_awake_window(&cfg);
    assert_eq!(awake_start, 7 * 60 + 45);
    assert_eq!(awake_dur, 14 * 60 + 30); // 07:45 -> 22:15

    let normal = generate_circadian_profile(Chronotype::Normal, awake_start, awake_dur);
    let lark = generate_circadian_profile(Chronotype::Lark, awake_start, awake_dur);
    let owl = generate_circadian_profile(Chronotype::Owl, awake_start, awake_dur);

    // Normal & Lark peak in morning (10:00) higher than post-lunch dip (15:00)
    assert!(normal[10] > normal[15], "Normal morning peak ({}) should exceed dip ({})", normal[10], normal[15]);
    assert!(lark[10] > lark[15], "Lark morning peak ({}) should exceed dip ({})", lark[10], lark[15]);

    // Owl peaks in late afternoon / subjective evening (18:00) higher than morning (09:00)
    assert!(owl[18] > owl[9], "Owl evening peak ({}) should exceed morning ramp ({})", owl[18], owl[9]);

    // Dynamic evening threshold: 62% for Lark/Normal, 75% for Owl
    let ev_normal = compute_evening_start_min(Chronotype::Normal, awake_start, awake_dur);
    let ev_lark = compute_evening_start_min(Chronotype::Lark, awake_start, awake_dur);
    let ev_owl = compute_evening_start_min(Chronotype::Owl, awake_start, awake_dur);
    assert_eq!(ev_normal, ev_lark);
    assert!(ev_owl > ev_normal, "Owl evening threshold ({ev_owl}) must be later than Normal ({ev_normal})");
    assert_eq!(ev_normal, awake_start + ((awake_dur as f64) * 0.62).round() as u16);
    assert_eq!(ev_owl, awake_start + ((awake_dur as f64) * 0.75).round() as u16);
}

#[test]
fn test_deep_work_limit_and_energy_budget_up_to_60() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        sleep_start_min: 23 * 60,
        sleep_end_min: 7 * 60,
        wake_buffer_min: 30,
        sleep_buffer_min: 30,
        daily_energy_budget: 60,
        global_k_err: 1.5, // Must NOT distort explicit task durations
        sigma_err: 0.25,
        ..SchedulerConfig::default()
    };
    assert_eq!(cfg.effective_daily_energy_budget(), MAX_DAILY_ENERGY_BUDGET);
    assert_eq!(DEEP_WORK_LIMIT_MIN, 240);

    // Task 1: 120m Bolt3 (E=12, deep work) -> exact 120m slot
    let mut d1 = base_task("d1", "Deep block 1");
    d1.deadline_ts = Some(day_start + 21 * 3600);
    d1.duration_min = Some(120);
    d1.energy_kind = EnergyKind::Bolt3;
    d1.priority = 3;

    // Task 2: 120m Bolt3 (E=12, deep work) -> hits 240m limit
    let mut d2 = base_task("d2", "Deep block 2");
    d2.deadline_ts = Some(day_start + 21 * 3600);
    d2.duration_min = Some(120);
    d2.energy_kind = EnergyKind::Bolt3;
    d2.priority = 2;

    // Task 3: 60m Bolt3 (E=6, deep work) -> MUST be rejected with DeepWorkLimit
    let mut d3 = base_task("d3", "Deep block 3");
    d3.deadline_ts = Some(day_start + 21 * 3600);
    d3.duration_min = Some(60);
    d3.energy_kind = EnergyKind::Bolt3;
    d3.priority = 1;

    // Routine task (E=2 <= 4) -> MUST still be placed!
    let mut routine = base_task("r1", "Routine admin");
    routine.deadline_ts = Some(day_start + 22 * 3600);
    routine.duration_min = Some(60);
    routine.energy_kind = EnergyKind::Bolt1;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[d1, d2, d3, routine], &[], &graph, &cfg);

    let s1 = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("d1")).expect("d1 placed");
    assert_eq!(s1.end_minute - s1.start_minute, 120, "Explicit duration must not be scaled by k_err");

    assert!(res.slots.iter().any(|s| s.ref_id.as_deref() == Some("d2")));
    assert!(
        res.unscheduled
            .iter()
            .any(|u| u.object_id == "d3" && u.code == UnscheduledCode::DeepWorkLimit),
        "Third deep work task must be rejected with DeepWorkLimit: {:?}",
        res.unscheduled
    );
    assert!(
        res.slots.iter().any(|s| s.ref_id.as_deref() == Some("r1")),
        "Routine task (E <= 4) must still be scheduled after deep work limit"
    );
}

#[test]
fn test_owl_places_bolt3_later_than_lark() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;

    let mut t = base_task("deep", "Hard algorithm work");
    t.deadline_ts = Some(day_start + 22 * 3600);
    t.duration_min = Some(90);
    t.energy_kind = EnergyKind::Bolt3;

    let lark_cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        sleep_start_min: 23 * 60,
        sleep_end_min: 7 * 60,
        wake_buffer_min: 45,
        sleep_buffer_min: 45,
        chronotype: Chronotype::Lark,
        daily_energy_budget: 20,
        ..SchedulerConfig::default()
    };
    let owl_cfg = SchedulerConfig {
        chronotype: Chronotype::Owl,
        ..lark_cfg.clone()
    };

    let graph = KnowledgeGraph::new();
    let res_lark = solve_daily_schedule(&[t.clone()], &[], &graph, &lark_cfg);
    let res_owl = solve_daily_schedule(&[t], &[], &graph, &owl_cfg);

    let lark_slot = res_lark.slots.iter().find(|s| s.ref_id.as_deref() == Some("deep")).unwrap();
    let owl_slot = res_owl.slots.iter().find(|s| s.ref_id.as_deref() == Some("deep")).unwrap();

    assert!(
        owl_slot.start_minute > lark_slot.start_minute,
        "Owl should place Bolt3 task strictly later ({}) than Lark ({})",
        owl_slot.start_minute,
        lark_slot.start_minute
    );
}

#[test]
fn test_shifted_sleep_evening_debt_wraparound() {
    // Shifted sleep 05:00-12:00 with 45m rituals -> awake 12:45..04:15 (next day)
    // Evening threshold wraps past midnight (~12:45 + 62% * 930m ≈ 22:22, still < 24:00,
    // or with Owl 75% * 930m ≈ 00:22 after midnight).
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 13 * 3600; // 13:00
    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 13 * 60,
        sleep_start_min: 5 * 60,
        sleep_end_min: 12 * 60,
        wake_buffer_min: 45,
        sleep_buffer_min: 45,
        chronotype: Chronotype::Owl,
        daily_energy_budget: 6,
        ..SchedulerConfig::default()
    };

    // Task spending 6 -> drains energy to 0 at ~14:00-15:00
    let mut t1 = base_task("t1", "Early awake sprint");
    t1.deadline_ts = Some(day_start + 18 * 3600);
    t1.duration_min = Some(60);
    t1.energy_kind = EnergyKind::Bolt3; // -6
    t1.priority = 3;

    // Task spending 4 -> would push energy to -4; must NOT be placed in early waking window (13:00..23:59)
    // because Owl's evening threshold wraps past 00:00!
    let mut t2 = base_task("t2", "Debt task");
    t2.deadline_ts = Some(day_start + 20 * 3600); // deadline 20:00 (early in Owl's awake window)
    t2.duration_min = Some(60);
    t2.energy_kind = EnergyKind::Bolt2; // -4

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[t1, t2], &[], &graph, &cfg);

    // t2 cannot fit before its 20:00 deadline without going negative before Owl's wrapped evening threshold
    if let Some(s2) = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("t2")) {
        assert!(
            s2.start_minute < 5 * 60 - 45,
            "Negative energy debt in shifted Owl schedule must only occur after midnight: {:?}",
            s2
        );
    }
}

#[test]
fn test_deep_work_stacking_cannot_exceed_240m() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        daily_energy_budget: 60,
        ..SchedulerConfig::default()
    };

    // 180m Bolt3 (deep work)
    let mut d1 = base_task("d1", "Deep 180m");
    d1.deadline_ts = Some(day_start + 21 * 3600);
    d1.duration_min = Some(180);
    d1.energy_kind = EnergyKind::Bolt3;
    d1.priority = 3;

    // 120m Bolt3 -> 180 + 120 = 300 > 240 -> MUST be rejected with DeepWorkLimit
    let mut d2 = base_task("d2", "Deep 120m");
    d2.deadline_ts = Some(day_start + 21 * 3600);
    d2.duration_min = Some(120);
    d2.energy_kind = EnergyKind::Bolt3;
    d2.priority = 2;

    // 60m Bolt3 -> 180 + 60 = 240 <= 240 -> MUST still fit!
    let mut d3 = base_task("d3", "Deep 60m");
    d3.deadline_ts = Some(day_start + 21 * 3600);
    d3.duration_min = Some(60);
    d3.energy_kind = EnergyKind::Bolt3;
    d3.priority = 1;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[d1, d2, d3], &[], &graph, &cfg);

    assert!(res.slots.iter().any(|s| s.ref_id.as_deref() == Some("d1")));
    assert!(
        res.unscheduled
            .iter()
            .any(|u| u.object_id == "d2" && u.code == UnscheduledCode::DeepWorkLimit),
        "120m task on top of 180m must be rejected with DeepWorkLimit: {:?}",
        res.unscheduled
    );
    assert!(
        res.slots.iter().any(|s| s.ref_id.as_deref() == Some("d3")),
        "60m task bringing total to exact 240m must still fit"
    );
}

#[test]
fn test_lotus_deferred_until_energy_spent_and_capped() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        daily_energy_budget: 20,
        ..SchedulerConfig::default()
    };

    // High-priority Lotus (+2) must NOT be placed first when energy is full (20/20)
    let mut lotus = base_task("lotus", "Morning Meditation");
    lotus.deadline_ts = Some(now + 1 * 3600);
    lotus.duration_min = Some(60);
    lotus.energy_kind = EnergyKind::Lotus; // +2
    lotus.priority = 3;

    let mut heavy = base_task("work1", "Deep Work");
    heavy.deadline_ts = Some(day_start + 20 * 3600);
    heavy.duration_min = Some(60);
    heavy.energy_kind = EnergyKind::Bolt3; // -6
    heavy.priority = 1;

    let mut light = base_task("work2", "Light Work");
    light.deadline_ts = Some(day_start + 21 * 3600);
    light.duration_min = Some(60);
    light.energy_kind = EnergyKind::Bolt1; // -2

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[lotus, heavy, light], &[], &graph, &cfg);

    let lotus_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("lotus")).expect("lotus placed");
    let first_drain_end = res
        .slots
        .iter()
        .filter(|s| s.energy_delta < 0)
        .map(|s| s.end_minute)
        .min()
        .expect("at least one draining task");

    assert!(
        lotus_slot.start_minute >= first_drain_end,
        "Lotus (starts {}) must be placed AFTER draining work (ends {})",
        lotus_slot.start_minute,
        first_drain_end
    );
    for pt in &res.energy_curve {
        assert!(
            pt.energy <= 22,
            "Energy curve exceeded budget + 2 cap (22): {:?}",
            pt
        );
    }
}

#[test]
fn test_lotus_selects_matching_recovery_and_defers_excessive_lotus() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 7 * 60,
        daily_energy_budget: 20,
        ..SchedulerConfig::default()
    };

    // Fixed early task spends 2 energy (spent = 2)
    let mut fixed_drain = base_task("fx_drain", "Morning standup & triage");
    fixed_drain.has_fixed_time = true;
    fixed_drain.scheduled_start_ts = Some(day_start + 8 * 3600);
    fixed_drain.scheduled_end_ts = Some(day_start + 9 * 3600);
    fixed_drain.energy_kind = EnergyKind::Bolt1; // -2

    // Huge Lotus (+9, 270m) has higher priority, but exceeds spent + 2 (4)
    let mut lotus_big = base_task("lotus_big", "Long Spa Retreat");
    lotus_big.deadline_ts = Some(day_start + 21 * 3600);
    lotus_big.duration_min = Some(270);
    lotus_big.energy_kind = EnergyKind::Lotus; // +9
    lotus_big.priority = 3;

    // Matching Lotus (+3, 90m) fits within spent + 2 (2 + 2 = 4)
    let mut lotus_small = base_task("lotus_small", "Walk in the park");
    lotus_small.deadline_ts = Some(day_start + 21 * 3600);
    lotus_small.duration_min = Some(90);
    lotus_small.energy_kind = EnergyKind::Lotus; // +3
    lotus_small.priority = 1;

    // Additional heavy work (-6) to drain energy later
    let mut heavy = base_task("heavy", "Deep session");
    heavy.deadline_ts = Some(day_start + 20 * 3600);
    heavy.duration_min = Some(60);
    heavy.energy_kind = EnergyKind::Bolt3; // -6

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[fixed_drain, lotus_big, lotus_small, heavy], &[], &graph, &cfg);

    let small_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("lotus_small")).expect("lotus_small placed");
    if let Some(big_slot) = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("lotus_big")) {
        let heavy_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("heavy")).expect("heavy placed");
        assert!(
            small_slot.start_minute <= big_slot.start_minute || big_slot.start_minute >= heavy_slot.end_minute,
            "Lotus +9 should be deferred behind Lotus +3 / heavy drain: small={:?}, big={:?}, heavy={:?}",
            small_slot,
            big_slot,
            heavy_slot
        );
    }

    for pt in &res.energy_curve {
        assert!(
            pt.energy <= 22,
            "Energy curve exceeded budget + 2 cap (22): {:?}",
            pt
        );
    }
}

#[test]
fn test_project_schedule_cycle_3_2_and_5_2() {
    let anchor = parse_ymd_to_days("2026-12-01").unwrap() * 86_400;

    // 3/2 cycle: work 0,1,2; off 3,4; work 5,6,7
    let cycle_3_2 = ProjectSchedule::Cycle {
        work_days: 3,
        off_days: 2,
        anchor_date: "2026-12-01".to_string(),
        start_min: 9 * 60,
        end_min: 17 * 60,
    };
    for offset in [0, 1, 2, 5, 6, 7] {
        assert_eq!(
            active_project_window(&cycle_3_2, anchor + offset * 86_400),
            Some((9 * 60, 17 * 60)),
            "3/2 day offset {offset} should be active"
        );
    }
    for offset in [3, 4, 8, 9] {
        assert_eq!(
            active_project_window(&cycle_3_2, anchor + offset * 86_400),
            None,
            "3/2 day offset {offset} should be off"
        );
    }

    // 5/2 cycle: work 0..4; off 5..6; work 7..11
    let cycle_5_2 = ProjectSchedule::Cycle {
        work_days: 5,
        off_days: 2,
        anchor_date: "2026-12-01".to_string(),
        start_min: 10 * 60,
        end_min: 18 * 60,
    };
    for offset in 0..5 {
        assert_eq!(
            active_project_window(&cycle_5_2, anchor + offset * 86_400),
            Some((10 * 60, 18 * 60))
        );
    }
    for offset in [5, 6, 12, 13] {
        assert_eq!(active_project_window(&cycle_5_2, anchor + offset * 86_400), None);
    }
    assert_eq!(
        active_project_window(&cycle_5_2, anchor + 7 * 86_400),
        Some((10 * 60, 18 * 60))
    );
}

#[test]
fn test_project_schedule_weekly_two_week_rotation() {
    // 2026-12-07 is Monday
    let week1_mon = parse_ymd_to_days("2026-12-07").unwrap() * 86_400;
    let sched = ProjectSchedule::Weekly {
        start_date: "2026-12-07".to_string(),
        weeks: vec![
            WeekSchedule {
                days: vec![1, 3, 5], // Mon, Wed, Fri
                start_min: 9 * 60,
                end_min: 13 * 60,
            },
            WeekSchedule {
                days: vec![2, 4], // Tue, Thu
                start_min: 14 * 60,
                end_min: 18 * 60,
            },
        ],
    };

    // Week 1: Mon (0), Wed (2) active 09:00-13:00; Tue (1) inactive
    assert_eq!(active_project_window(&sched, week1_mon), Some((9 * 60, 13 * 60)));
    assert_eq!(active_project_window(&sched, week1_mon + 86_400), None);
    assert_eq!(active_project_window(&sched, week1_mon + 2 * 86_400), Some((9 * 60, 13 * 60)));

    // Week 2 (+7d): Tue (8) active 14:00-18:00; Mon (7) inactive
    assert_eq!(active_project_window(&sched, week1_mon + 7 * 86_400), None);
    assert_eq!(active_project_window(&sched, week1_mon + 8 * 86_400), Some((14 * 60, 18 * 60)));

    // Week 3 (+14d) rotates back to Week 1
    assert_eq!(active_project_window(&sched, week1_mon + 14 * 86_400), Some((9 * 60, 13 * 60)));
}

#[test]
fn test_hierarchical_project_container_places_tasks_inside_window() {
    use std::collections::HashMap;

    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let mut project_windows = HashMap::new();
    project_windows.insert("proj_work".to_string(), (13 * 60, 17 * 60)); // 13:00-17:00
    let mut project_titles = HashMap::new();
    project_titles.insert("proj_work".to_string(), "Work Shift".to_string());

    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 8 * 60,
        daily_energy_budget: 20,
        project_windows,
        project_titles,
        ..SchedulerConfig::default()
    };

    // Work task belonging to proj_work (even high priority Bolt3 -> wants morning peak, MUST stay in 13:00-17:00)
    let mut p_task = base_task("pt1", "Project work");
    p_task.project_id = Some("proj_work".to_string());
    p_task.deadline_ts = Some(day_start + 22 * 3600);
    p_task.duration_min = Some(60);
    p_task.energy_kind = EnergyKind::Bolt3;
    p_task.priority = 3;

    // Unrelated task (no project) -> must NOT enter 13:00-17:00 project container
    let mut other = base_task("other", "Personal chore");
    other.deadline_ts = Some(day_start + 22 * 3600);
    other.duration_min = Some(60);
    other.energy_kind = EnergyKind::Bolt1;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[p_task, other], &[], &graph, &cfg);

    let container = res
        .slots
        .iter()
        .find(|s| s.slot_type == SlotType::ProjectContainer && s.project_id.as_deref() == Some("proj_work"))
        .expect("ProjectContainer slot emitted");
    assert_eq!((container.start_minute, container.end_minute), (13 * 60, 17 * 60));

    let p_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("pt1")).expect("pt1 scheduled");
    assert!(
        p_slot.start_minute >= 13 * 60 && p_slot.end_minute <= 17 * 60,
        "Project task {:?} must be placed strictly inside 13:00-17:00 window",
        p_slot
    );

    let other_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("other")).expect("other scheduled");
    assert!(
        other_slot.end_minute <= 13 * 60 || other_slot.start_minute >= 17 * 60,
        "Non-project task {:?} must not enter proj_work container",
        other_slot
    );
}

#[test]
fn test_hierarchical_parent_container_places_subobjects_without_sibling_overlap_or_double_energy() {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let now = day_start + 7 * 3600;
    let cfg = SchedulerConfig {
        day_start_ts: day_start,
        now_ts: now,
        start_from_minute: 8 * 60,
        daily_energy_budget: 20,
        ..SchedulerConfig::default()
    };

    // Parent task: 120m Bolt2 (-8 energy)
    let mut parent = base_task("parent", "Build Auth Module");
    parent.deadline_ts = Some(day_start + 21 * 3600);
    parent.duration_min = Some(120);
    parent.energy_kind = EnergyKind::Bolt2; // -8
    parent.priority = 1;

    // Two subobjects inside parent (45m + 45m) with Bolt2 (-3 each) — must NOT overlap and must NOT double-deduct energy
    let mut child1 = base_task("c1", "JWT helper");
    child1.parent_object_id = Some("parent".to_string());
    child1.deadline_ts = Some(day_start + 21 * 3600);
    child1.duration_min = Some(45);
    child1.energy_kind = EnergyKind::Bolt2;
    child1.priority = 3; // Higher priority than parent, yet parent must be placed first!

    let mut child2 = base_task("c2", "Refresh token flow");
    child2.parent_object_id = Some("parent".to_string());
    child2.deadline_ts = Some(day_start + 21 * 3600);
    child2.duration_min = Some(45);
    child2.energy_kind = EnergyKind::Bolt2;
    child2.priority = 2;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[child1, child2, parent], &[], &graph, &cfg);

    let p_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("parent")).expect("parent placed");
    let c1_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("c1")).expect("c1 placed");
    let c2_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("c2")).expect("c2 placed");

    assert!(
        c1_slot.start_minute >= p_slot.start_minute && c1_slot.end_minute <= p_slot.end_minute,
        "child1 {:?} must lie inside parent {:?}",
        c1_slot,
        p_slot
    );
    assert!(
        c2_slot.start_minute >= p_slot.start_minute && c2_slot.end_minute <= p_slot.end_minute,
        "child2 {:?} must lie inside parent {:?}",
        c2_slot,
        p_slot
    );
    assert!(
        c1_slot.end_minute <= c2_slot.start_minute || c2_slot.end_minute <= c1_slot.start_minute,
        "Sibling subobjects must not overlap: c1={:?}, c2={:?}",
        c1_slot,
        c2_slot
    );
    // Parent spent -8 from 20 -> remaining energy must be 12 (no double deduction from c1/c2)
    assert_eq!(res.remaining_energy, 12, "Subobjects must not double-deduct parent's energy");
}
