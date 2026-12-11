use intime_core::{EnergyKind, TaskStatus, UnscheduledCode};
use intime_scheduler::graph::{EdgeRelation, KnowledgeGraph};
use intime_scheduler::scheduler::csp::{solve_daily_schedule, SchedulerConfig};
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

    // Every daytime point before 17:00 must stay >= 0; overall balance must stay >= -5
    for pt in &res.energy_curve {
        if pt.minute < 17 * 60 {
            assert!(pt.energy >= 0, "Energy dipped negative before 17:00: {:?}", pt);
        }
        assert!(pt.energy >= -5, "Energy dropped below -5 floor: {:?}", pt);
    }

    // Mild debt task (-4) must be placed in evening (>= 17:00)
    let ev_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("ev"));
    if let Some(slot) = ev_slot {
        assert!(slot.end_minute >= 17 * 60, "Debt task scheduled too early: {:?}", slot);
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
fn test_proportional_breaks_and_zero_break_for_lotus() {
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

    // Heavy drain (-9)
    let mut heavy = base_task("heavy", "Heavy drain");
    heavy.deadline_ts = Some(day_start + 20 * 3600);
    heavy.duration_min = Some(90);
    heavy.energy_kind = EnergyKind::Bolt3; // -9

    // Small drain (-1)
    let mut light = base_task("light", "Light drain");
    light.deadline_ts = Some(day_start + 21 * 3600);
    light.duration_min = Some(30);
    light.energy_kind = EnergyKind::Bolt1; // -1

    // Rest task (Lotus, +1) -> must get 0 break
    let mut lotus = base_task("rest", "Rest break");
    lotus.deadline_ts = Some(day_start + 22 * 3600);
    lotus.duration_min = Some(30);
    lotus.energy_kind = EnergyKind::Lotus;

    let graph = KnowledgeGraph::new();
    let res = solve_daily_schedule(&[heavy, light, lotus], &[], &graph, &config);

    let heavy_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("heavy")).unwrap();
    let light_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("light")).unwrap();
    let lotus_slot = res.slots.iter().find(|s| s.ref_id.as_deref() == Some("rest")).unwrap();

    assert!(
        heavy_slot.buffer_after_minutes > light_slot.buffer_after_minutes,
        "Heavier draining task ({}) should have larger break than lighter ({})",
        heavy_slot.buffer_after_minutes,
        light_slot.buffer_after_minutes
    );
    assert_eq!(lotus_slot.buffer_after_minutes, 0, "Lotus recovery task must have 0 break");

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
