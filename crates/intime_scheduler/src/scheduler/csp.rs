use std::collections::{HashMap, HashSet};

use intime_core::{
    EnergyCurvePoint, EnergyKind, ScheduleResultDto, ScheduleSlotDto, SlotType, UnscheduledCode,
    UnscheduledItem,
};

use crate::graph::{EdgeRelation, KnowledgeGraph};
use crate::scheduler::energy::calculate_energy_delta;
use crate::scheduler::scoring::{partition_and_score, DateTier, SchedulableTask, ScoredCandidate};

pub const TOTAL_QUANTA: usize = 288; // 24h * 60m / 5m
pub const EVENING_START_MIN: u16 = 17 * 60; // 17:00 — threshold where mild negative debt is permitted
pub const EVENING_ENERGY_FLOOR: i32 = -5; // Never allow energy balance below -5 even in the evening

#[derive(Debug, Clone)]
pub struct SchedulerConfig {
    pub day_start_ts: i64,
    pub now_ts: i64,
    pub start_from_minute: u16,
    pub sleep_start_min: u16,
    pub sleep_end_min: u16,
    pub wake_buffer_min: u16,
    pub sleep_buffer_min: u16,
    pub daily_energy_budget: i32,
    pub hourly_energy: [f64; 24],
    pub global_k_err: f64,
    pub sigma_err: f64,
    pub only_overdue_and_today: bool,
    pub account_balances: HashMap<String, f64>,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            day_start_ts: 0,
            now_ts: 0,
            start_from_minute: 0,
            sleep_start_min: 23 * 60,
            sleep_end_min: 7 * 60,
            wake_buffer_min: 0,
            sleep_buffer_min: 0,
            daily_energy_budget: 12,
            hourly_energy: [
                0.15, 0.10, 0.10, 0.10, 0.10, 0.20,
                0.45, 0.65, 0.85, 0.95, 0.95, 0.90,
                0.75, 0.55, 0.50, 0.65, 0.75, 0.80,
                0.70, 0.60, 0.45, 0.35, 0.25, 0.15,
            ],
            global_k_err: 1.0,
            sigma_err: 0.10,
            only_overdue_and_today: false,
            account_balances: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct PlacedSoft {
    candidate: ScoredCandidate,
    slot_id: String,
    start_q: usize,
    end_q: usize,
    buffer_min: u16,
    energy_delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellOwner {
    Free,
    Sleep,
    Hard,
    Soft(usize), // index into placed_soft vec
}

fn min_to_q(min: u16) -> usize {
    ((min as usize) / 5).min(TOTAL_QUANTA)
}

fn q_to_min(q: usize) -> u16 {
    (q * 5).min(1440) as u16
}

fn mean_circadian(hourly: &[f64; 24], start_q: usize, end_q: usize) -> f64 {
    if end_q <= start_q {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut cnt = 0usize;
    for q in start_q..end_q.min(TOTAL_QUANTA) {
        let hour = ((q * 5) / 60).min(23);
        sum += hourly[hour];
        cnt += 1;
    }
    if cnt == 0 {
        0.0
    } else {
        sum / cnt as f64
    }
}

fn mark_sleep(grid: &mut [CellOwner; TOTAL_QUANTA], sleep_start: u16, sleep_end: u16) {
    let s_q = min_to_q(sleep_start);
    let e_q = min_to_q(sleep_end);
    if s_q == e_q {
        return;
    }
    if s_q < e_q {
        for q in s_q..e_q {
            grid[q] = CellOwner::Sleep;
        }
    } else {
        // Overnight sleep e.g. 23:00..07:00
        for q in s_q..TOTAL_QUANTA {
            grid[q] = CellOwner::Sleep;
        }
        for q in 0..e_q {
            grid[q] = CellOwner::Sleep;
        }
    }
}

fn mark_range(grid: &mut [CellOwner; TOTAL_QUANTA], start_q: usize, end_q: usize, owner: CellOwner) {
    for q in start_q..end_q.min(TOTAL_QUANTA) {
        grid[q] = owner;
    }
}

fn is_range_free(grid: &[CellOwner; TOTAL_QUANTA], start_q: usize, end_q: usize) -> bool {
    if end_q > TOTAL_QUANTA || start_q >= end_q {
        return false;
    }
    (start_q..end_q).all(|q| grid[q] == CellOwner::Free)
}

fn max_allowed_end_q(candidate: &ScoredCandidate, config: &SchedulerConfig) -> usize {
    let day_end_ts = config.day_start_ts + 86_400;
    if let Some(dl) = candidate.task.deadline_ts {
        // Only enforce deadline bound within today if deadline is NOT already overdue
        if dl >= config.now_ts && dl < day_end_ts {
            let rel_min = ((dl - config.day_start_ts).max(0) / 60) as u16;
            return min_to_q(rel_min);
        }
    }
    TOTAL_QUANTA
}

fn blocker_min_start_q(
    candidate: &ScoredCandidate,
    graph: &KnowledgeGraph,
    placed_soft: &[PlacedSoft],
    hard_slots: &[ScheduleSlotDto],
) -> Result<usize, UnscheduledCode> {
    let blockers = graph.blockers_of(&candidate.task.id);
    let mut min_q = 0usize;
    for b_id in blockers {
        if let Some(p) = placed_soft.iter().find(|s| s.candidate.task.id == b_id) {
            min_q = min_q.max(p.end_q);
        } else if let Some(h) = hard_slots
            .iter()
            .find(|s| s.ref_id.as_deref() == Some(b_id.as_str()))
        {
            min_q = min_q.max(min_to_q(h.end_minute));
        } else {
            return Err(UnscheduledCode::DeadlineConflict);
        }
    }
    Ok(min_q)
}

fn energy_before_quantum(
    initial_energy: i32,
    q_target: usize,
    placed_soft: &[PlacedSoft],
) -> i32 {
    let mut e = initial_energy;
    for s in placed_soft {
        if s.end_q <= q_target {
            e += s.energy_delta;
        }
    }
    e
}

fn simulate_energy_at_end(
    daily_budget: i32,
    hard_slots: &[ScheduleSlotDto],
    placed_soft: &[PlacedSoft],
    cand_start_q: usize,
    cand_end_q: usize,
    cand_delta: i32,
    allow_evening_debt: bool,
) -> (bool, i32) {
    let cand_end_min = q_to_min(cand_end_q);
    let cand_start_min = q_to_min(cand_start_q);
    let evening_floor = if allow_evening_debt {
        EVENING_ENERGY_FLOOR
    } else {
        0
    };
    let mut events: Vec<(u16, i32)> = Vec::new();

    for h in hard_slots {
        if h.slot_type != SlotType::Sleep && h.energy_delta != 0 {
            events.push((h.end_minute, h.energy_delta));
        }
    }
    for s in placed_soft {
        if s.energy_delta != 0 {
            events.push((q_to_min(s.end_q), s.energy_delta));
        }
    }
    events.push((cand_end_min, cand_delta));
    events.sort_by_key(|&(m, d)| (m, d < 0));

    let mut cur_e = daily_budget;
    let mut e_at_cand = daily_budget;
    for (end_min, delta) in events {
        cur_e += delta;
        if end_min == cand_end_min && delta == cand_delta {
            e_at_cand = cur_e;
        }
        if cand_delta < 0 && end_min >= cand_start_min && delta < 0 {
            let floor = if end_min < EVENING_START_MIN {
                0
            } else {
                evening_floor
            };
            if cur_e < floor {
                return (false, cur_e);
            }
        }
    }
    (true, e_at_cand)
}

fn score_window(
    grid: &[CellOwner; TOTAL_QUANTA],
    start_q: usize,
    end_q: usize,
    candidate: &ScoredCandidate,
    placed_soft: &[PlacedSoft],
    hard_slots: &[ScheduleSlotDto],
    config: &SchedulerConfig,
    initial_energy: i32,
    min_start_q: usize,
) -> f64 {
    let circ = mean_circadian(&config.hourly_energy, start_q, end_q);
    let mut energy_score = match candidate.task.energy_kind {
        EnergyKind::Bolt3 => circ * 45.0,
        EnergyKind::Bolt2 => circ * 28.0,
        EnergyKind::Bolt1 => (1.0 - circ) * 20.0,
        EnergyKind::Neutral => (1.0 - circ) * 16.0,
        EnergyKind::Lotus => {
            // Lotus is strongly rewarded right after heavy blocks when energy is low (<25%).
            let e_here = energy_before_quantum(initial_energy, start_q, placed_soft);
            let fatigue_threshold = ((config.daily_energy_budget as f64) * 0.25).ceil() as i32;
            let mut bonus = if e_here <= fatigue_threshold { 50.0 } else { 10.0 };
            if start_q > 0 {
                if let CellOwner::Soft(idx) = grid[start_q - 1] {
                    if matches!(
                        placed_soft[idx].candidate.task.energy_kind,
                        EnergyKind::Bolt2 | EnergyKind::Bolt3
                    ) {
                        bonus += 25.0;
                    }
                }
            }
            bonus
        }
    };
    if candidate.energy_delta < 0 {
        let (_, e_after) = simulate_energy_at_end(
            config.daily_energy_budget,
            hard_slots,
            placed_soft,
            start_q,
            end_q,
            candidate.energy_delta,
            candidate.tier.is_high_echelon(),
        );
        if e_after < 0 {
            // Mild debt (-1..-5) is only valid in the evening and gently pushed later.
            energy_score -= 12.0 * ((-e_after) as f64);
        }
    }

    // Anti-fragmentation: check free gaps immediately before and after [start_q, end_q)
    let mut frag_score = 0.0;
    let mut left_gap = 0usize;
    let mut q = start_q;
    while q > min_start_q && grid[q - 1] == CellOwner::Free && left_gap < 6 {
        left_gap += 1;
        q -= 1;
    }
    if (1..=3).contains(&left_gap) {
        frag_score -= 35.0;
    } else if left_gap == 0 {
        frag_score += 8.0;
    }

    let mut right_gap = 0usize;
    let mut r = end_q;
    while r < TOTAL_QUANTA && grid[r] == CellOwner::Free && right_gap < 6 {
        right_gap += 1;
        r += 1;
    }
    if (1..=3).contains(&right_gap) {
        frag_score -= 35.0;
    } else if right_gap == 0 {
        frag_score += 8.0;
    }

    // Context affinity (same project or shared tag with neighbor)
    let mut affinity_score = 0.0;
    for neighbor_q in [start_q.checked_sub(1), Some(end_q)] {
        if let Some(nq) = neighbor_q {
            if nq < TOTAL_QUANTA {
                if let CellOwner::Soft(idx) = grid[nq] {
                    let neighbor = &placed_soft[idx].candidate.task;
                    if candidate.task.project_id.is_some()
                        && candidate.task.project_id == neighbor.project_id
                    {
                        affinity_score += 14.0;
                    }
                    if candidate
                        .task
                        .tag_ids
                        .iter()
                        .any(|t| neighbor.tag_ids.contains(t))
                    {
                        affinity_score += 8.0;
                    }
                }
            }
        }
    }

    // Slight earliness preference for urgent tasks
    let early_bias = if candidate.tier.is_high_echelon() {
        -((start_q as f64) * 0.04)
    } else {
        -((start_q as f64) * 0.01)
    };

    energy_score + frag_score + affinity_score + early_bias
}

fn find_best_window(
    grid: &[CellOwner; TOTAL_QUANTA],
    needed_q: usize,
    min_q: usize,
    max_q: usize,
    candidate: &ScoredCandidate,
    cand_delta: i32,
    placed_soft: &[PlacedSoft],
    hard_slots: &[ScheduleSlotDto],
    config: &SchedulerConfig,
    initial_energy: i32,
) -> Option<(usize, f64)> {
    if needed_q == 0 || min_q + needed_q > max_q {
        return None;
    }
    let mut best: Option<(usize, f64)> = None;
    for start_q in min_q..=(max_q - needed_q) {
        let end_q = start_q + needed_q;
        if is_range_free(grid, start_q, end_q) {
            let (floor_ok, _) = simulate_energy_at_end(
                config.daily_energy_budget,
                hard_slots,
                placed_soft,
                start_q,
                end_q,
                cand_delta,
                candidate.tier.is_high_echelon(),
            );
            if !floor_ok {
                continue;
            }
            let s = score_window(
                grid,
                start_q,
                end_q,
                candidate,
                placed_soft,
                hard_slots,
                config,
                initial_energy,
                min_q,
            );
            if best.map_or(true, |(_, bs)| s > bs) {
                best = Some((start_q, s));
            }
        }
    }
    best
}

pub fn solve_daily_schedule(
    tasks: &[SchedulableTask],
    external_hard_slots: &[ScheduleSlotDto],
    graph: &KnowledgeGraph,
    config: &SchedulerConfig,
) -> ScheduleResultDto {
    let partitioned = partition_and_score(
        tasks,
        graph,
        config.day_start_ts,
        config.now_ts,
        config.global_k_err,
        config.sigma_err,
    );

    let mut grid = [CellOwner::Free; TOTAL_QUANTA];
    mark_sleep(&mut grid, config.sleep_start_min, config.sleep_end_min);
    if config.wake_buffer_min > 0 {
        let wb_start = min_to_q(config.sleep_end_min);
        let wb_end = min_to_q(config.sleep_end_min.saturating_add(config.wake_buffer_min).min(1440));
        mark_range(&mut grid, wb_start, wb_end, CellOwner::Hard);
    }
    if config.sleep_buffer_min > 0 {
        let sb_start = min_to_q(config.sleep_start_min.saturating_sub(config.sleep_buffer_min));
        let sb_end = min_to_q(config.sleep_start_min);
        mark_range(&mut grid, sb_start, sb_end, CellOwner::Hard);
    }

    let mut hard_slots: Vec<ScheduleSlotDto> = Vec::new();
    let mut initial_energy = config.daily_energy_budget;

    // Sleep visual slot(s)
    if config.sleep_start_min > config.sleep_end_min {
        hard_slots.push(ScheduleSlotDto {
            id: "sleep-morning".to_string(),
            start_minute: 0,
            end_minute: config.sleep_end_min,
            slot_type: SlotType::Sleep,
            ref_id: None,
            title: "sleep".to_string(),
            is_hard: true,
            buffer_after_minutes: 0,
            energy_kind: EnergyKind::Neutral,
            energy_delta: 0,
            project_id: None,
        });
        hard_slots.push(ScheduleSlotDto {
            id: "sleep-night".to_string(),
            start_minute: config.sleep_start_min,
            end_minute: 1440,
            slot_type: SlotType::Sleep,
            ref_id: None,
            title: "sleep".to_string(),
            is_hard: true,
            buffer_after_minutes: 0,
            energy_kind: EnergyKind::Neutral,
            energy_delta: 0,
            project_id: None,
        });
    } else if config.sleep_start_min < config.sleep_end_min {
        hard_slots.push(ScheduleSlotDto {
            id: "sleep".to_string(),
            start_minute: config.sleep_start_min,
            end_minute: config.sleep_end_min,
            slot_type: SlotType::Sleep,
            ref_id: None,
            title: "sleep".to_string(),
            is_hard: true,
            buffer_after_minutes: 0,
            energy_kind: EnergyKind::Neutral,
            energy_delta: 0,
            project_id: None,
        });
    }

    // External hard slots (e.g. frozen past slots during drift replanning or rigid habits)
    for hs in external_hard_slots {
        if hs.slot_type == SlotType::Sleep {
            continue;
        }
        let sq = min_to_q(hs.start_minute);
        let eq = min_to_q(hs.end_minute);
        mark_range(&mut grid, sq, eq, CellOwner::Hard);
        initial_energy += hs.energy_delta;
        hard_slots.push(hs.clone());
    }

    // FixedToday tasks
    for fx in &partitioned.fixed_today {
        let sq = min_to_q(fx.start_minute);
        let eq = min_to_q(fx.end_minute);
        mark_range(&mut grid, sq, eq, CellOwner::Hard);
        initial_energy += fx.energy_delta;
        hard_slots.push(ScheduleSlotDto {
            id: format!("fixed-{}", fx.task_id),
            start_minute: fx.start_minute,
            end_minute: fx.end_minute,
            slot_type: SlotType::FixedEvent,
            ref_id: Some(fx.task_id.clone()),
            title: fx.title.clone(),
            is_hard: true,
            buffer_after_minutes: 0,
            energy_kind: fx.energy_kind,
            energy_delta: fx.energy_delta,
            project_id: fx.project_id.clone(),
        });
    }

    let floor_min = if config.wake_buffer_min > 0 {
        config
            .start_from_minute
            .max(config.sleep_end_min.saturating_add(config.wake_buffer_min))
    } else {
        config.start_from_minute
    };
    let start_floor_q = min_to_q(floor_min);
    let mut queue = partitioned.candidates;
    if config.only_overdue_and_today {
        queue.retain(|c| {
            matches!(c.tier, DateTier::Overdue | DateTier::Today) || c.task.deadline_ts.is_none()
        });
    }

    // Dynamic proportional breaks based on each task's % share of today's total energy drain.
    // Rest tasks (Lotus) have 0 break; Neutral gets a short 5m break when draining tasks exist.
    let total_day_drain: i32 = queue
        .iter()
        .filter(|c| c.energy_delta < 0)
        .map(|c| -c.energy_delta)
        .sum::<i32>()
        + hard_slots
            .iter()
            .filter(|h| h.energy_delta < 0)
            .map(|h| -h.energy_delta)
            .sum::<i32>();
    for c in &mut queue {
        if c.task.energy_kind == EnergyKind::Lotus {
            c.buffer_min = 0;
        } else if c.energy_delta < 0 && total_day_drain > 0 {
            let share = (-c.energy_delta) as f64 / (total_day_drain as f64);
            let prop_break = (((5.0 + share * 25.0) / 5.0).round() as u16) * 5;
            c.buffer_min = c.buffer_min.max(prop_break).clamp(5, 30);
        } else if total_day_drain > 0 {
            c.buffer_min = c.buffer_min.max(5);
        }
    }

    let mut placed_soft: Vec<PlacedSoft> = Vec::new();
    let mut unscheduled: Vec<UnscheduledItem> = Vec::new();
    let mut running_energy = initial_energy;
    let fatigue_threshold = ((config.daily_energy_budget as f64) * 0.25).ceil() as i32;

    let mut effective_graph = graph.clone();
    let mut account_balances = config.account_balances.clone();
    let enforce_budget = !config.account_balances.is_empty();
    let mut budget_deferred: HashSet<String> = HashSet::new();

    if enforce_budget {
        for fx in &partitioned.fixed_today {
            if let Some(t) = tasks.iter().find(|item| item.id == fx.task_id) {
                for inc in &t.linked_incomes {
                    *account_balances.entry(inc.account_id.clone()).or_insert(0.0) += inc.amount;
                }
                for exp in &t.linked_expenses {
                    *account_balances.entry(exp.account_id.clone()).or_insert(0.0) -= exp.amount;
                }
            }
        }
    }

    let apply_task_cashflow = |balances: &mut HashMap<String, f64>, task: &SchedulableTask, sign: f64| {
        if !enforce_budget {
            return;
        }
        for inc in &task.linked_incomes {
            *balances.entry(inc.account_id.clone()).or_insert(0.0) += sign * inc.amount;
        }
        for exp in &task.linked_expenses {
            *balances.entry(exp.account_id.clone()).or_insert(0.0) -= sign * exp.amount;
        }
    };

    while !queue.is_empty() {
        // Auto-Lotus promotion: when running energy drops below 25% of daily budget,
        // if next item is heavy (bolt_2 / bolt_3) and there is an unplaced Lotus in queue,
        // promote that Lotus to restore +E between heavy blocks.
        let mut pick_idx = if running_energy < fatigue_threshold {
            let next_is_heavy = matches!(
                queue[0].task.energy_kind,
                EnergyKind::Bolt2 | EnergyKind::Bolt3
            );
            if next_is_heavy {
                queue
                    .iter()
                    .position(|c| c.task.energy_kind == EnergyKind::Lotus)
                    .unwrap_or(0)
            } else {
                0
            }
        } else {
            0
        };

        // Ensure any prerequisite blocker still waiting in `queue` is scheduled first.
        for _ in 0..queue.len() {
            let blockers = effective_graph.blockers_of(&queue[pick_idx].task.id);
            if let Some(blocker_idx) = blockers.iter().find_map(|b_id| {
                queue.iter().position(|c| c.task.id == *b_id)
            }) {
                pick_idx = blocker_idx;
            } else {
                break;
            }
        }

        let cand = queue.remove(pick_idx);

        // Smart F_fin financial filter with automatic Planned Income -> Expense chaining:
        // If linked unconfirmed expenses exceed current account balance, check if unplaced
        // tasks with planned incomes on the same account can cover the shortfall and order them first.
        if enforce_budget && !cand.task.linked_expenses.is_empty() {
            let mut req_by_acc: HashMap<String, f64> = HashMap::new();
            for exp in &cand.task.linked_expenses {
                *req_by_acc.entry(exp.account_id.clone()).or_insert(0.0) += exp.amount;
            }
            for inc in &cand.task.linked_incomes {
                *req_by_acc.entry(inc.account_id.clone()).or_insert(0.0) -= inc.amount;
            }

            let mut helper_ids: Vec<String> = Vec::new();
            let mut budget_shortfall = false;

            for (acc_id, needed) in req_by_acc {
                if needed <= 1e-6 {
                    continue;
                }
                let cur_bal = *account_balances.get(&acc_id).unwrap_or(&0.0);
                if cur_bal + 1e-6 >= needed {
                    continue;
                }
                let mut deficit = needed - cur_bal;
                for other in &queue {
                    let contrib: f64 = other
                        .task
                        .linked_incomes
                        .iter()
                        .filter(|i| i.account_id == acc_id)
                        .map(|i| i.amount)
                        .sum();
                    if contrib > 0.0 {
                        helper_ids.push(other.task.id.clone());
                        deficit -= contrib;
                        if deficit <= 1e-6 {
                            break;
                        }
                    }
                }
                if deficit > 1e-6 {
                    budget_shortfall = true;
                    break;
                }
            }

            if budget_shortfall {
                unscheduled.push(UnscheduledItem {
                    object_id: cand.task.id.clone(),
                    title: cand.task.title.clone(),
                    code: UnscheduledCode::InsufficientBudget,
                    energy_delta: cand.energy_delta,
                    duration_min: cand.duration_min,
                });
                continue;
            }

            if !helper_ids.is_empty() && !budget_deferred.contains(&cand.task.id) {
                budget_deferred.insert(cand.task.id.clone());
                for hid in helper_ids {
                    effective_graph.add_edge(&hid, &cand.task.id, EdgeRelation::Blocks, 1.0);
                }
                queue.push(cand);
                continue;
            } else if !helper_ids.is_empty() {
                unscheduled.push(UnscheduledItem {
                    object_id: cand.task.id.clone(),
                    title: cand.task.title.clone(),
                    code: UnscheduledCode::InsufficientBudget,
                    energy_delta: cand.energy_delta,
                    duration_min: cand.duration_min,
                });
                continue;
            }
        }

        // Burnout protection (Section 9.4 step 4):
        // Future tasks (Echelons 3..6) with Bolt2/Bolt3 cannot be scheduled today if remaining energy <= 0.
        if !cand.tier.is_high_echelon()
            && matches!(cand.task.energy_kind, EnergyKind::Bolt2 | EnergyKind::Bolt3)
            && running_energy <= 0
        {
            unscheduled.push(UnscheduledItem {
                object_id: cand.task.id.clone(),
                title: cand.task.title.clone(),
                code: UnscheduledCode::InsufficientEnergy,
                energy_delta: cand.energy_delta,
                duration_min: cand.duration_min,
            });
            continue;
        }

        let dep_min_q = match blocker_min_start_q(&cand, &effective_graph, &placed_soft, &hard_slots) {
            Ok(q) => q.max(start_floor_q),
            Err(code) => {
                unscheduled.push(UnscheduledItem {
                    object_id: cand.task.id.clone(),
                    title: cand.task.title.clone(),
                    code,
                    energy_delta: cand.energy_delta,
                    duration_min: cand.duration_min,
                });
                continue;
            }
        };

        let raw_max_q = max_allowed_end_q(&cand, config);
        let needed_q = (((cand.duration_min + cand.buffer_min as u32) + 4) / 5).max(1) as usize;
        // If the task is already overdue (e.g. carried over from yesterday's slot) OR its
        // remaining intra-day deadline window is unreachable from dep_min_q (e.g. deadline
        // falls inside sleep / pre-wake hours), relax the upper cutoff to TOTAL_QUANTA so
        // the scheduler places it into today's active day instead of emitting a false DeadlineConflict.
        let max_q = if cand.tier == DateTier::Overdue || raw_max_q < dep_min_q + needed_q {
            TOTAL_QUANTA
        } else {
            raw_max_q
        };

        if dep_min_q + needed_q > max_q && !cand.tier.is_high_echelon() {
            unscheduled.push(UnscheduledItem {
                object_id: cand.task.id.clone(),
                title: cand.task.title.clone(),
                code: UnscheduledCode::InsufficientTime,
                energy_delta: cand.energy_delta,
                duration_min: cand.duration_min,
            });
            continue;
        }

        // Also pre-block draining tasks that would violate the evening -5 floor (or 0 floor for future tasks)
        let allowed_floor = if cand.tier.is_high_echelon() {
            EVENING_ENERGY_FLOOR
        } else {
            0
        };
        if cand.energy_delta < 0 && running_energy + cand.energy_delta < allowed_floor {
            let has_pending_lotus = queue.iter().any(|q| q.energy_delta > 0);
            if !has_pending_lotus {
                unscheduled.push(UnscheduledItem {
                    object_id: cand.task.id.clone(),
                    title: cand.task.title.clone(),
                    code: UnscheduledCode::InsufficientEnergy,
                    energy_delta: cand.energy_delta,
                    duration_min: cand.duration_min,
                });
                continue;
            }
        }

        if let Some((start_q, _)) = find_best_window(
            &grid,
            needed_q,
            dep_min_q,
            max_q,
            &cand,
            cand.energy_delta,
            &placed_soft,
            &hard_slots,
            config,
            initial_energy,
        ) {
            let idx = placed_soft.len();
            let end_q = start_q + needed_q;
            mark_range(&mut grid, start_q, end_q, CellOwner::Soft(idx));
            running_energy += cand.energy_delta;
            apply_task_cashflow(&mut account_balances, &cand.task, 1.0);
            placed_soft.push(PlacedSoft {
                slot_id: format!("slot-{}", cand.task.id),
                candidate: cand,
                start_q,
                end_q,
                buffer_min: 0,
                energy_delta: 0,
            });
            let last = placed_soft.last_mut().unwrap();
            last.buffer_min = last.candidate.buffer_min;
            last.energy_delta = last.candidate.energy_delta;
            continue;
        }

        // For Echelons 1-2 (Overdue / Today): try 1-step backtracking or Pomodoro splitting!
        if cand.tier.is_high_echelon() {
            // 1) Try 1-step backtracking: evict a lower-scored placed soft task to make room
            let mut backtracked = false;
            let mut evict_indices: Vec<usize> = placed_soft
                .iter()
                .enumerate()
                .filter(|(_, p)| p.candidate.score < cand.score)
                .map(|(i, _)| i)
                .collect();
            evict_indices.sort_by(|&a, &b| {
                placed_soft[a]
                    .candidate
                    .score
                    .partial_cmp(&placed_soft[b].candidate.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            for ev_idx in evict_indices {
                let evicted = placed_soft[ev_idx].clone();
                // Temporarily free evicted slot
                mark_range(&mut grid, evicted.start_q, evicted.end_q, CellOwner::Free);
                if let Some((new_sq, _)) = find_best_window(
                    &grid,
                    needed_q,
                    dep_min_q,
                    max_q,
                    &cand,
                    cand.energy_delta,
                    &placed_soft,
                    &hard_slots,
                    config,
                    initial_energy,
                ) {
                    // Place high-priority candidate into evicted index
                    let new_eq = new_sq + needed_q;
                    mark_range(&mut grid, new_sq, new_eq, CellOwner::Soft(ev_idx));
                    running_energy = running_energy - evicted.energy_delta + cand.energy_delta;
                    apply_task_cashflow(&mut account_balances, &evicted.candidate.task, -1.0);
                    apply_task_cashflow(&mut account_balances, &cand.task, 1.0);
                    let buf = cand.buffer_min;
                    let edelta = cand.energy_delta;
                    placed_soft[ev_idx] = PlacedSoft {
                        slot_id: format!("slot-{}", cand.task.id),
                        candidate: cand.clone(),
                        start_q: new_sq,
                        end_q: new_eq,
                        buffer_min: buf,
                        energy_delta: edelta,
                    };
                    // Push evicted back to queue so it can try to find another window
                    queue.push(evicted.candidate);
                    queue.sort_by(|a, b| {
                        b.score
                            .partial_cmp(&a.score)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    backtracked = true;
                    break;
                } else {
                    // Restore
                    mark_range(
                        &mut grid,
                        evicted.start_q,
                        evicted.end_q,
                        CellOwner::Soft(ev_idx),
                    );
                }
            }
            if backtracked {
                continue;
            }

            // 2) Try Pomodoro splitting (chunks >= 30m = 6 quanta) if duration > 30m
            if cand.duration_min > 30 {
                let mut remaining_min = cand.duration_min;
                let mut part_idx = 1usize;
                let mut temp_grid = grid;
                let mut temp_parts: Vec<PlacedSoft> = Vec::new();
                let mut temp_combined = placed_soft.clone();
                let mut search_min_q = dep_min_q;

                while remaining_min > 0 {
                    let chunk_min = if remaining_min >= 60 {
                        30
                    } else {
                        remaining_min.max(15)
                    };
                    let chunk_q = ((chunk_min + 4) / 5) as usize;
                    let (_, chunk_delta) = calculate_energy_delta(chunk_min, cand.task.energy_kind);
                    if let Some((sq, _)) = find_best_window(
                        &temp_grid,
                        chunk_q,
                        search_min_q,
                        max_q,
                        &cand,
                        chunk_delta,
                        &temp_combined,
                        &hard_slots,
                        config,
                        initial_energy,
                    ) {
                        let eq = sq + chunk_q;
                        let new_idx = placed_soft.len() + temp_parts.len();
                        mark_range(&mut temp_grid, sq, eq, CellOwner::Soft(new_idx));
                        let part = PlacedSoft {
                            slot_id: format!("slot-{}-p{}", cand.task.id, part_idx),
                            candidate: cand.clone(),
                            start_q: sq,
                            end_q: eq,
                            buffer_min: 0,
                            energy_delta: chunk_delta,
                        };
                        temp_combined.push(part.clone());
                        temp_parts.push(part);
                        part_idx += 1;
                        remaining_min = remaining_min.saturating_sub(chunk_min);
                        search_min_q = eq;
                    } else {
                        break;
                    }
                }

                if remaining_min == 0 && !temp_parts.is_empty() {
                    grid = temp_grid;
                    apply_task_cashflow(&mut account_balances, &cand.task, 1.0);
                    for part in temp_parts {
                        running_energy += part.energy_delta;
                        placed_soft.push(part);
                    }
                    continue;
                }
            }
        }

        let code = if max_q < TOTAL_QUANTA && dep_min_q + needed_q > max_q {
            UnscheduledCode::DeadlineConflict
        } else if cand.energy_delta < 0 && running_energy + cand.energy_delta < 0 {
            UnscheduledCode::InsufficientEnergy
        } else {
            UnscheduledCode::InsufficientTime
        };
        unscheduled.push(UnscheduledItem {
            object_id: cand.task.id,
            title: cand.task.title,
            code,
            energy_delta: cand.energy_delta,
            duration_min: cand.duration_min,
        });
    }

    // Combine hard and placed soft slots
    let mut all_slots = hard_slots;
    for p in placed_soft {
        let slot_type = match p.candidate.task.energy_kind {
            EnergyKind::Lotus => SlotType::Lotus,
            _ => SlotType::Task,
        };
        let slot_start_m = q_to_min(p.start_q);
        let slot_end_m = q_to_min(p.end_q)
            .saturating_sub(p.buffer_min)
            .max(slot_start_m + 5);
        all_slots.push(ScheduleSlotDto {
            id: p.slot_id,
            start_minute: slot_start_m,
            end_minute: slot_end_m,
            slot_type,
            ref_id: Some(p.candidate.task.id),
            title: p.candidate.task.title,
            is_hard: false,
            buffer_after_minutes: p.buffer_min,
            energy_kind: p.candidate.task.energy_kind,
            energy_delta: p.energy_delta,
            project_id: p.candidate.task.project_id,
        });
    }

    all_slots.sort_by_key(|s| (s.start_minute, !s.is_hard));

    // Build chronological energy curve across the day
    let mut energy_curve = Vec::new();
    let mut cur_e = config.daily_energy_budget;
    energy_curve.push(EnergyCurvePoint {
        minute: 0,
        energy: cur_e,
    });
    for slot in &all_slots {
        if slot.energy_delta != 0 {
            cur_e += slot.energy_delta;
            energy_curve.push(EnergyCurvePoint {
                minute: slot.end_minute,
                energy: cur_e,
            });
        }
    }
    if energy_curve.last().map_or(true, |p| p.minute < 1440) {
        energy_curve.push(EnergyCurvePoint {
            minute: 1440,
            energy: cur_e,
        });
    }

    ScheduleResultDto {
        slots: all_slots,
        energy_curve,
        initial_energy,
        remaining_energy: cur_e,
        unscheduled,
    }
}
