use std::collections::{HashMap, HashSet};

use intime_core::{
    Chronotype, EnergyCurvePoint, EnergyKind, ScheduleResultDto, ScheduleSlotDto, SlotType,
    UnscheduledCode, UnscheduledItem,
};

use crate::graph::{EdgeRelation, KnowledgeGraph};
use crate::scheduler::energy::calculate_energy_delta;
use crate::scheduler::scoring::{partition_and_score, DateTier, SchedulableTask, ScoredCandidate};

pub const TOTAL_QUANTA: usize = 288; // 24h * 60m / 5m
pub const EVENING_ENERGY_FLOOR: i32 = -5; // Never allow energy balance below -5 even in the evening
pub const DEEP_WORK_LIMIT_MIN: u32 = 240; // 4 hours max deep work (E >= 5, non-Lotus) per day
pub const MAX_DAILY_ENERGY_BUDGET: i32 = 60;
pub const LOTUS_MIN_SPENT: i32 = 2; // Minimum spent energy before Lotus recovery is promoted/eligible
pub const LOTUS_OVERHEAL_ALLOWANCE: i32 = 2; // Max energy recovery overshoot above daily_budget (+2)

#[derive(Debug, Clone)]
pub struct SchedulerConfig {
    pub day_start_ts: i64,
    pub now_ts: i64,
    pub start_from_minute: u16,
    pub sleep_start_min: u16,
    pub sleep_end_min: u16,
    pub sleep_enabled: bool,
    pub wake_buffer_min: u16,
    pub sleep_buffer_min: u16,
    pub chronotype: Chronotype,
    pub daily_energy_budget: i32,
    pub global_k_err: f64,
    pub sigma_err: f64,
    pub only_overdue_and_today: bool,
    pub account_balances: HashMap<String, f64>,
    pub project_windows: HashMap<String, (u16, u16)>,
    pub project_titles: HashMap<String, String>,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            day_start_ts: 0,
            now_ts: 0,
            start_from_minute: 0,
            sleep_start_min: 23 * 60,
            sleep_end_min: 7 * 60,
            sleep_enabled: true,
            wake_buffer_min: 0,
            sleep_buffer_min: 0,
            chronotype: Chronotype::Normal,
            daily_energy_budget: 12,
            global_k_err: 1.0,
            sigma_err: 0.10,
            only_overdue_and_today: false,
            account_balances: HashMap::new(),
            project_windows: HashMap::new(),
            project_titles: HashMap::new(),
        }
    }
}

/// Computes `(awake_start_min, awake_duration_min)` from the real waking window
/// (after morning ritual until start of evening ritual).
pub fn compute_awake_window(config: &SchedulerConfig) -> (u16, u16) {
    if !config.sleep_enabled || config.sleep_start_min == config.sleep_end_min {
        return (0, 1440);
    }
    let awake_start = (config.sleep_end_min + config.wake_buffer_min) % 1440;
    let awake_end = (config.sleep_start_min + 1440 - (config.sleep_buffer_min % 1440)) % 1440;
    let dur = (awake_end + 1440 - awake_start) % 1440;
    let clamped_dur = if dur == 0 { 1440 } else { dur.max(60) };
    (awake_start, clamped_dur)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Generates a 24-hour neurobiological circadian energy profile dynamically relative
/// to the user's actual awake window and chronotype.
pub fn generate_circadian_profile(
    chronotype: Chronotype,
    awake_start_min: u16,
    awake_duration_min: u16,
) -> [f64; 24] {
    let mut profile = [0.10f64; 24];
    let dur = awake_duration_min.max(60) as f64;
    for h in 0..24 {
        let mid_min = (h * 60 + 30) as u16;
        let rel_min = ((mid_min as i32 - awake_start_min as i32).rem_euclid(1440)) as f64;
        if awake_duration_min < 1440 && rel_min > dur {
            profile[h] = 0.10;
            continue;
        }
        let p = (rel_min / dur).clamp(0.0, 1.0);
        let energy = match chronotype {
            Chronotype::Lark => {
                // Bimodal profile with strong, early morning peak
                if p < 0.08 {
                    lerp(0.65, 0.93, p / 0.08)
                } else if p < 0.30 {
                    lerp(0.95, 0.90, ((p - 0.16).abs() / 0.14).clamp(0.0, 1.0))
                } else if p < 0.43 {
                    lerp(0.90, 0.48, (p - 0.30) / 0.13)
                } else if p < 0.58 {
                    lerp(0.46, 0.54, ((p - 0.50).abs() / 0.08).clamp(0.0, 1.0))
                } else if p < 0.65 {
                    lerp(0.54, 0.74, (p - 0.58) / 0.07)
                } else if p < 0.78 {
                    lerp(0.78, 0.70, ((p - 0.71).abs() / 0.07).clamp(0.0, 1.0))
                } else {
                    lerp(0.70, 0.22, (p - 0.78) / 0.22)
                }
            }
            Chronotype::Normal => {
                // Bimodal profile: fast rise -> ~10-35% peak -> ~45-60% dip -> ~65-80% second rise -> evening fall
                if p < 0.10 {
                    lerp(0.55, 0.90, p / 0.10)
                } else if p < 0.35 {
                    lerp(0.95, 0.90, ((p - 0.22).abs() / 0.13).clamp(0.0, 1.0))
                } else if p < 0.45 {
                    lerp(0.90, 0.50, (p - 0.35) / 0.10)
                } else if p < 0.60 {
                    lerp(0.46, 0.55, ((p - 0.52).abs() / 0.08).clamp(0.0, 1.0))
                } else if p < 0.65 {
                    lerp(0.55, 0.72, (p - 0.60) / 0.05)
                } else if p < 0.80 {
                    lerp(0.80, 0.70, ((p - 0.72).abs() / 0.08).clamp(0.0, 1.0))
                } else {
                    lerp(0.70, 0.25, (p - 0.80) / 0.20)
                }
            }
            Chronotype::Owl => {
                // Shifted late-peak profile: slow ramp 0-25% -> smooth mid-day -> strong peak 55-85% -> sharp drop
                if p < 0.25 {
                    lerp(0.35, 0.55, p / 0.25)
                } else if p < 0.55 {
                    lerp(0.55, 0.75, (p - 0.25) / 0.30)
                } else if p < 0.85 {
                    lerp(0.95, 0.90, ((p - 0.70).abs() / 0.15).clamp(0.0, 1.0))
                } else {
                    lerp(0.90, 0.25, (p - 0.85) / 0.15)
                }
            }
        };
        profile[h] = energy.clamp(0.10, 1.0);
    }
    profile
}

/// Computes the offset (in minutes from `awake_start_min`) when the dynamic evening
/// threshold begins: ~62% of awake window for Lark/Normal, ~75% for Owl.
pub fn compute_evening_offset_min(chronotype: Chronotype, awake_duration_min: u16) -> u16 {
    let ratio = match chronotype {
        Chronotype::Lark | Chronotype::Normal => 0.62,
        Chronotype::Owl => 0.75,
    };
    ((awake_duration_min as f64) * ratio).round() as u16
}

/// Computes the dynamic evening threshold (when mild energy debt down to -5 is permitted
/// for Overdue/Today tasks): ~62% of awake window for Lark/Normal, ~75% for Owl.
pub fn compute_evening_start_min(
    chronotype: Chronotype,
    awake_start_min: u16,
    awake_duration_min: u16,
) -> u16 {
    let offset = compute_evening_offset_min(chronotype, awake_duration_min);
    let raw = awake_start_min as u32 + offset as u32;
    if raw >= 1440 {
        (raw % 1440) as u16
    } else {
        raw as u16
    }
}

/// Deterministic stepped recovery break duration based on energy magnitude `E`.
/// - Lotus -> 5 min fixed
/// - E = 0..=2 -> 5 min
/// - E = 3..=4 -> 10 min
/// - E = 5..=7 -> 15 min
/// - E = 8..=9 -> 20 min
/// - E = 10..=14 -> 30 min
/// - E = 15..=20 -> 45 min
/// - E >= 21 -> 60 min fixed cap
pub fn compute_break_minutes(energy_kind: EnergyKind, energy_magnitude: i32) -> u16 {
    if energy_kind == EnergyKind::Lotus {
        return 5;
    }
    match energy_magnitude.max(0) {
        0..=2 => 5,
        3..=4 => 10,
        5..=7 => 15,
        8..=9 => 20,
        10..=14 => 30,
        15..=20 => 45,
        _ => 60,
    }
}

pub fn is_deep_work_task(energy_kind: EnergyKind, energy_magnitude: i32) -> bool {
    energy_kind != EnergyKind::Lotus && energy_magnitude >= 5
}

impl SchedulerConfig {
    pub fn effective_daily_energy_budget(&self) -> i32 {
        self.daily_energy_budget.clamp(1, MAX_DAILY_ENERGY_BUDGET)
    }

    pub fn effective_hourly_energy(&self) -> [f64; 24] {
        let (awake_start, awake_dur) = compute_awake_window(self);
        generate_circadian_profile(self.chronotype, awake_start, awake_dur)
    }

    pub fn effective_evening_start_min(&self) -> u16 {
        let (awake_start, awake_dur) = compute_awake_window(self);
        compute_evening_start_min(self.chronotype, awake_start, awake_dur)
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
    in_parent_id: Option<String>,
    in_project_id: Option<String>,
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

fn apply_energy_cap(cur: i32, delta: i32, daily_budget: i32) -> i32 {
    if delta > 0 {
        (cur + delta).min(daily_budget + LOTUS_OVERHEAL_ALLOWANCE)
    } else {
        cur + delta
    }
}

fn select_best_lotus_idx(queue: &[ScoredCandidate], spent: i32) -> Option<usize> {
    if spent < LOTUS_MIN_SPENT {
        return None;
    }
    queue
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.task.energy_kind == EnergyKind::Lotus
                && c.energy_delta > 0
                && c.energy_delta <= spent + LOTUS_OVERHEAL_ALLOWANCE
        })
        .min_by(|(_, a), (_, b)| {
            let diff_a = (a.energy_delta - spent).abs();
            let diff_b = (b.energy_delta - spent).abs();
            diff_a
                .cmp(&diff_b)
                .then_with(|| a.energy_delta.cmp(&b.energy_delta))
                .then_with(|| {
                    b.score
                        .partial_cmp(&a.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        })
        .map(|(i, _)| i)
}

fn energy_before_quantum(
    daily_budget: i32,
    hard_slots: &[ScheduleSlotDto],
    q_target: usize,
    placed_soft: &[PlacedSoft],
    awake_start_min: u16,
) -> i32 {
    let target_min = q_to_min(q_target);
    let rel_of = |m: u16| -> u16 { (m as i32 - awake_start_min as i32).rem_euclid(1440) as u16 };
    let target_rel = rel_of(target_min);
    let mut events: Vec<(u16, i32)> = Vec::new();
    for h in hard_slots {
        if h.slot_type != SlotType::Sleep && h.energy_delta != 0 {
            let rel_m = rel_of(h.end_minute);
            if rel_m <= target_rel && h.end_minute <= target_min {
                events.push((rel_m, h.energy_delta));
            }
        }
    }
    for s in placed_soft {
        if s.energy_delta != 0 && s.end_q <= q_target {
            let em = q_to_min(s.end_q);
            events.push((rel_of(em), s.energy_delta));
        }
    }
    events.sort_by_key(|&(rel_m, d)| (rel_m, d < 0));
    let mut e = daily_budget;
    for (_, delta) in events {
        e = apply_energy_cap(e, delta, daily_budget);
    }
    e
}

fn mark_range_wrapped(grid: &mut [CellOwner; TOTAL_QUANTA], start_min: u16, duration_min: u16, owner: CellOwner) {
    if duration_min == 0 {
        return;
    }
    let s = start_min % 1440;
    let e = s as u32 + duration_min as u32;
    if e <= 1440 {
        mark_range(grid, min_to_q(s), min_to_q(e as u16), owner);
    } else {
        mark_range(grid, min_to_q(s), TOTAL_QUANTA, owner);
        mark_range(grid, 0, min_to_q((e - 1440) as u16), owner);
    }
}

fn simulate_energy_at_end(
    daily_budget: i32,
    hard_slots: &[ScheduleSlotDto],
    placed_soft: &[PlacedSoft],
    cand_start_q: usize,
    cand_end_q: usize,
    cand_delta: i32,
    allow_evening_debt: bool,
    awake_start_min: u16,
    evening_offset_min: u16,
) -> (bool, i32) {
    let cand_end_min = q_to_min(cand_end_q);
    let cand_start_min = q_to_min(cand_start_q);
    let rel_of = |m: u16| -> u16 { (m as i32 - awake_start_min as i32).rem_euclid(1440) as u16 };
    let cand_rel_start = rel_of(cand_start_min);
    let evening_floor = if allow_evening_debt {
        EVENING_ENERGY_FLOOR
    } else {
        0
    };
    let mut events: Vec<(u16, u16, i32)> = Vec::new();

    for h in hard_slots {
        if h.slot_type != SlotType::Sleep && h.energy_delta != 0 {
            events.push((rel_of(h.end_minute), h.end_minute, h.energy_delta));
        }
    }
    for s in placed_soft {
        if s.energy_delta != 0 {
            let em = q_to_min(s.end_q);
            events.push((rel_of(em), em, s.energy_delta));
        }
    }
    events.push((rel_of(cand_end_min), cand_end_min, cand_delta));
    events.sort_by_key(|&(rel_m, _, d)| (rel_m, d < 0));

    let mut cur_e = daily_budget;
    let mut e_at_cand = daily_budget;
    for (rel_end, end_min, delta) in events {
        cur_e = apply_energy_cap(cur_e, delta, daily_budget);
        if end_min == cand_end_min && delta == cand_delta {
            e_at_cand = cur_e;
        }
        if cand_delta < 0 && rel_end >= cand_rel_start && delta < 0 {
            let floor = if rel_end < evening_offset_min {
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
    daily_budget: i32,
    hourly_energy: &[f64; 24],
    awake_start_min: u16,
    evening_offset_min: u16,
    _initial_energy: i32,
    min_start_q: usize,
) -> f64 {
    let circ = mean_circadian(hourly_energy, start_q, end_q);
    let e_here = if candidate.task.energy_kind == EnergyKind::Lotus {
        energy_before_quantum(daily_budget, hard_slots, start_q, placed_soft, awake_start_min)
    } else {
        daily_budget
    };
    let mut energy_score = match candidate.task.energy_kind {
        EnergyKind::Bolt3 => circ * 48.0,
        EnergyKind::Bolt2 => circ * 34.0,
        EnergyKind::Bolt1 => (1.0 - circ) * 20.0,
        EnergyKind::Neutral => (1.0 - circ) * 16.0,
        EnergyKind::Lotus => {
            let spent_here = (daily_budget - e_here).max(0);
            let fatigue_threshold = ((daily_budget as f64) * 0.25).ceil() as i32;
            let mut bonus = if e_here >= daily_budget {
                -60.0
            } else if spent_here < LOTUS_MIN_SPENT {
                -35.0
            } else {
                let mut b = 25.0;
                if e_here <= fatigue_threshold {
                    b += 35.0;
                }
                if start_q > 0 {
                    if let CellOwner::Soft(idx) = grid[start_q - 1] {
                        if matches!(
                            placed_soft[idx].candidate.task.energy_kind,
                            EnergyKind::Bolt2 | EnergyKind::Bolt3
                        ) {
                            b += 25.0;
                        }
                    }
                }
                let cand_gain = candidate.energy_delta;
                if cand_gain <= spent_here + LOTUS_OVERHEAL_ALLOWANCE {
                    b += 15.0 - ((cand_gain - spent_here).abs() as f64) * 2.0;
                } else {
                    b -= 25.0;
                }
                b
            };
            // Avoid occupying peak circadian hours when energy is still > 50%
            if e_here * 2 > daily_budget && circ > 0.75 {
                bonus -= 30.0;
            }
            bonus
        }
    };
    if candidate.energy_delta < 0 {
        let (_, e_after) = simulate_energy_at_end(
            daily_budget,
            hard_slots,
            placed_soft,
            start_q,
            end_q,
            candidate.energy_delta,
            candidate.tier.is_high_echelon(),
            awake_start_min,
            evening_offset_min,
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

    // Slight earliness preference for urgent tasks (disabled for Lotus while energy is still near-full)
    let early_bias = if candidate.task.energy_kind == EnergyKind::Lotus
        && e_here > daily_budget - LOTUS_MIN_SPENT
    {
        0.0
    } else if candidate.tier.is_high_echelon() {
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
    daily_budget: i32,
    hourly_energy: &[f64; 24],
    awake_start_min: u16,
    evening_offset_min: u16,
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
                daily_budget,
                hard_slots,
                placed_soft,
                start_q,
                end_q,
                cand_delta,
                candidate.tier.is_high_echelon(),
                awake_start_min,
                evening_offset_min,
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
                daily_budget,
                hourly_energy,
                awake_start_min,
                evening_offset_min,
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
    let daily_budget = config.effective_daily_energy_budget();
    let (awake_start, awake_dur) = compute_awake_window(config);
    let hourly_energy = generate_circadian_profile(config.chronotype, awake_start, awake_dur);
    let evening_offset_min = compute_evening_offset_min(config.chronotype, awake_dur);

    let partitioned = partition_and_score(
        tasks,
        graph,
        config.day_start_ts,
        config.now_ts,
        config.global_k_err,
        config.sigma_err,
    );

    let mut base_grid = [CellOwner::Free; TOTAL_QUANTA];
    if config.sleep_enabled {
        mark_sleep(&mut base_grid, config.sleep_start_min, config.sleep_end_min);
        if config.wake_buffer_min > 0 {
            mark_range_wrapped(&mut base_grid, config.sleep_end_min, config.wake_buffer_min, CellOwner::Hard);
        }
        if config.sleep_buffer_min > 0 {
            let sb_start = (config.sleep_start_min + 1440 - (config.sleep_buffer_min % 1440)) % 1440;
            mark_range_wrapped(&mut base_grid, sb_start, config.sleep_buffer_min, CellOwner::Hard);
        }
    }

    let mut global_grid = base_grid;
    let mut project_grids: HashMap<String, [CellOwner; TOTAL_QUANTA]> = HashMap::new();
    let mut parent_grids: HashMap<String, [CellOwner; TOTAL_QUANTA]> = HashMap::new();
    let mut parent_has_energy: HashSet<String> = HashSet::new();

    let mut hard_slots: Vec<ScheduleSlotDto> = Vec::new();
    let mut initial_energy = daily_budget;
    let mut deep_work_minutes: u32 = 0;

    // Sleep visual slot(s)
    if config.sleep_enabled {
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
                parent_object_id: None,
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
                parent_object_id: None,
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
                parent_object_id: None,
            });
        }
    }

    // Active project container windows
    for (pid, &(ps_min, pe_min)) in &config.project_windows {
        let ps = ps_min.min(1435);
        let pe = pe_min.min(1440);
        if pe <= ps {
            continue;
        }
        let ps_q = min_to_q(ps);
        let pe_q = min_to_q(pe);
        if pe_q <= ps_q {
            continue;
        }
        // Build isolated container grid for this project: free inside [ps_q, pe_q) minus sleep/rituals
        let mut pg = [CellOwner::Hard; TOTAL_QUANTA];
        for q in ps_q..pe_q {
            if base_grid[q] == CellOwner::Free {
                pg[q] = CellOwner::Free;
            }
        }
        project_grids.insert(pid.clone(), pg);
        // Reserve project window in global_grid so unrelated tasks do not enter it
        mark_range(&mut global_grid, ps_q, pe_q, CellOwner::Hard);

        hard_slots.push(ScheduleSlotDto {
            id: format!("proj-{}", pid),
            start_minute: ps,
            end_minute: pe,
            slot_type: SlotType::ProjectContainer,
            ref_id: Some(pid.clone()),
            title: config
                .project_titles
                .get(pid)
                .cloned()
                .unwrap_or_else(|| pid.clone()),
            is_hard: true,
            buffer_after_minutes: 0,
            energy_kind: EnergyKind::Neutral,
            energy_delta: 0,
            project_id: Some(pid.clone()),
            parent_object_id: None,
        });
    }

    let make_parent_grid = |base: &[CellOwner; TOTAL_QUANTA], sq: usize, eq: usize| -> [CellOwner; TOTAL_QUANTA] {
        let mut pg = [CellOwner::Hard; TOTAL_QUANTA];
        for q in sq..eq.min(TOTAL_QUANTA) {
            if base[q] == CellOwner::Free {
                pg[q] = CellOwner::Free;
            }
        }
        pg
    };

    // External hard slots (e.g. frozen past slots during drift replanning or rigid habits)
    for hs in external_hard_slots {
        if hs.slot_type == SlotType::Sleep || hs.slot_type == SlotType::ProjectContainer {
            continue;
        }
        let sq = min_to_q(hs.start_minute);
        let eq = min_to_q(hs.end_minute);
        if let Some(ref pid) = hs.parent_object_id {
            if let Some(pg) = parent_grids.get_mut(pid) {
                mark_range(pg, sq, eq, CellOwner::Hard);
            }
        } else {
            mark_range(&mut global_grid, sq, eq, CellOwner::Hard);
            if let Some(ref proj_id) = hs.project_id {
                if let Some(pg) = project_grids.get_mut(proj_id) {
                    mark_range(pg, sq, eq, CellOwner::Hard);
                }
            } else {
                for pg in project_grids.values_mut() {
                    mark_range(pg, sq, eq, CellOwner::Hard);
                }
            }
        }
        let eff_delta = match &hs.parent_object_id {
            Some(pid) if parent_has_energy.contains(pid) => 0,
            _ => hs.energy_delta,
        };
        initial_energy += eff_delta;
        if let Some(ref rid) = hs.ref_id {
            if eff_delta != 0 {
                parent_has_energy.insert(rid.clone());
            }
            parent_grids
                .entry(rid.clone())
                .or_insert_with(|| make_parent_grid(&base_grid, sq, eq));
        }
        if is_deep_work_task(hs.energy_kind, eff_delta.abs()) {
            deep_work_minutes += hs.end_minute.saturating_sub(hs.start_minute) as u32;
        }
        let mut hs_cloned = hs.clone();
        hs_cloned.energy_delta = eff_delta;
        hard_slots.push(hs_cloned);
    }

    // FixedToday tasks (top-level parents first, then children, so parent_grids exist for fixed children)
    let mut fixed_sorted = partitioned.fixed_today.clone();
    fixed_sorted.sort_by_key(|fx| fx.parent_object_id.is_some());
    for fx in &fixed_sorted {
        let sq = min_to_q(fx.start_minute);
        let eq = min_to_q(fx.end_minute);
        if let Some(ref pid) = fx.parent_object_id {
            if let Some(pg) = parent_grids.get_mut(pid) {
                mark_range(pg, sq, eq, CellOwner::Hard);
            } else {
                mark_range(&mut global_grid, sq, eq, CellOwner::Hard);
            }
        } else {
            mark_range(&mut global_grid, sq, eq, CellOwner::Hard);
            if let Some(ref proj_id) = fx.project_id {
                if let Some(pg) = project_grids.get_mut(proj_id) {
                    mark_range(pg, sq, eq, CellOwner::Hard);
                }
            } else {
                for pg in project_grids.values_mut() {
                    mark_range(pg, sq, eq, CellOwner::Hard);
                }
            }
        }
        let eff_delta = match &fx.parent_object_id {
            Some(pid) if parent_grids.contains_key(pid) && parent_has_energy.contains(pid) => 0,
            _ => fx.energy_delta,
        };
        initial_energy += eff_delta;
        if eff_delta != 0 {
            parent_has_energy.insert(fx.task_id.clone());
        }
        parent_grids
            .entry(fx.task_id.clone())
            .or_insert_with(|| make_parent_grid(&base_grid, sq, eq));
        if is_deep_work_task(fx.energy_kind, eff_delta.abs()) {
            deep_work_minutes += fx.end_minute.saturating_sub(fx.start_minute) as u32;
        }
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
            energy_delta: eff_delta,
            project_id: fx.project_id.clone(),
            parent_object_id: fx.parent_object_id.clone(),
        });
    }

    // Only enforce wake floor when sleep is enabled and overnight (not shifted daytime sleep like 05:00-12:00)
    let floor_min = if config.sleep_enabled && config.wake_buffer_min > 0 && config.sleep_start_min > config.sleep_end_min {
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

    // Deterministic stepped recovery breaks based on mental effort points `E`:
    // Lotus -> 5m fixed; E=0..2 -> 5m; 3..4 -> 10m; 5..7 -> 15m; 8..9 -> 20m; 10..14 -> 30m; 15..20 -> 45m; >=21 -> 60m.
    for c in &mut queue {
        c.buffer_min = compute_break_minutes(c.task.energy_kind, c.energy_magnitude);
    }

    let mut placed_soft: Vec<PlacedSoft> = Vec::new();
    let mut unscheduled: Vec<UnscheduledItem> = Vec::new();
    let mut running_energy = initial_energy;
    let fatigue_threshold = ((daily_budget as f64) * 0.25).ceil() as i32;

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
        let spent = (daily_budget - running_energy).max(0);
        let first_non_lotus = queue.iter().position(|c| c.task.energy_kind != EnergyKind::Lotus);

        // Auto-Lotus promotion: when spent >= 2 and energy dropped below fatigue threshold
        // (or next working task would push balance negative), promote the best-fitting Lotus.
        let mut pick_idx = if spent >= LOTUS_MIN_SPENT {
            if let Some(work_idx) = first_non_lotus {
                let next_is_heavy = matches!(
                    queue[work_idx].task.energy_kind,
                    EnergyKind::Bolt2 | EnergyKind::Bolt3
                );
                let would_go_negative = queue[work_idx].energy_delta < 0
                    && running_energy + queue[work_idx].energy_delta < 0;
                if (running_energy < fatigue_threshold && next_is_heavy) || would_go_negative {
                    select_best_lotus_idx(&queue, spent).unwrap_or(0)
                } else {
                    0
                }
            } else {
                0
            }
        } else {
            0
        };

        // Deferral & overheal guard for Lotus:
        // - If spent < 2 or this Lotus exceeds spent + 2, prefer an eligible Lotus (if spent >= 2)
        //   or defer Lotus behind non-Lotus working tasks.
        // - If multiple eligible Lotus tasks exist, pick the one closest to `spent`.
        if queue[pick_idx].task.energy_kind == EnergyKind::Lotus {
            if let Some(best_lotus_idx) = select_best_lotus_idx(&queue, spent) {
                pick_idx = best_lotus_idx;
            } else if let Some(work_idx) = first_non_lotus {
                pick_idx = work_idx;
            }
        }

        // Ensure any prerequisite blocker OR unscheduled parent object still waiting in `queue` is scheduled first.
        for _ in 0..queue.len() {
            if let Some(ref pid) = queue[pick_idx].task.parent_object_id {
                if let Some(parent_idx) = queue.iter().position(|c| c.task.id == *pid) {
                    pick_idx = parent_idx;
                    continue;
                }
            }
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

        let in_parent_id = cand
            .task
            .parent_object_id
            .as_ref()
            .filter(|pid| parent_grids.contains_key(*pid))
            .cloned();
        let in_project_id = if in_parent_id.is_none() {
            cand.task
                .project_id
                .as_ref()
                .filter(|pid| project_grids.contains_key(*pid))
                .cloned()
        } else {
            None
        };

        // Prevent double energy deduction when parent container already carries energy
        let eff_energy_delta = match &in_parent_id {
            Some(pid) if parent_has_energy.contains(pid) => 0,
            _ => cand.energy_delta,
        };
        let eff_energy_mag = eff_energy_delta.abs();

        // Deep work 4-hour daily limit: once 240 minutes of deep work are reached,
        // stop placing any further complex tasks (E >= 5, non-Lotus) today.
        let cand_is_deep = is_deep_work_task(cand.task.energy_kind, eff_energy_mag);
        if cand_is_deep && deep_work_minutes >= DEEP_WORK_LIMIT_MIN {
            unscheduled.push(UnscheduledItem {
                object_id: cand.task.id.clone(),
                title: cand.task.title.clone(),
                code: UnscheduledCode::DeepWorkLimit,
                energy_delta: eff_energy_delta,
                duration_min: cand.duration_min,
            });
            continue;
        }

        // Burnout protection (Section 9.4 step 4):
        // Future tasks (Echelons 3..6) with Bolt2/Bolt3 cannot be scheduled today if remaining energy <= 0.
        if eff_energy_delta < 0
            && !cand.tier.is_high_echelon()
            && matches!(cand.task.energy_kind, EnergyKind::Bolt2 | EnergyKind::Bolt3)
            && running_energy <= 0
        {
            unscheduled.push(UnscheduledItem {
                object_id: cand.task.id.clone(),
                title: cand.task.title.clone(),
                code: UnscheduledCode::InsufficientEnergy,
                energy_delta: eff_energy_delta,
                duration_min: cand.duration_min,
            });
            continue;
        }

        let mut dep_min_q = match blocker_min_start_q(&cand, &effective_graph, &placed_soft, &hard_slots) {
            Ok(q) => q.max(start_floor_q),
            Err(code) => {
                unscheduled.push(UnscheduledItem {
                    object_id: cand.task.id.clone(),
                    title: cand.task.title.clone(),
                    code,
                    energy_delta: eff_energy_delta,
                    duration_min: cand.duration_min,
                });
                continue;
            }
        };

        // Never place a Lotus recovery task before draining work when draining tasks already exist
        if cand.task.energy_kind == EnergyKind::Lotus {
            let earliest_drain_end_q = placed_soft
                .iter()
                .filter(|s| s.energy_delta < 0)
                .map(|s| s.end_q)
                .chain(
                    hard_slots
                        .iter()
                        .filter(|h| h.slot_type != SlotType::Sleep && h.energy_delta < 0)
                        .map(|h| min_to_q(h.end_minute)),
                )
                .min();
            if let Some(drain_end_q) = earliest_drain_end_q {
                dep_min_q = dep_min_q.max(drain_end_q);
            }
        }

        let raw_max_q = max_allowed_end_q(&cand, config);
        let dur_only_q = ((cand.duration_min + 4) / 5).max(1) as usize;
        let needed_q = (((cand.duration_min + cand.buffer_min as u32) + 4) / 5).max(1) as usize;
        let max_q = if cand.tier == DateTier::Overdue || raw_max_q < dep_min_q + needed_q {
            TOTAL_QUANTA
        } else {
            raw_max_q
        };

        if dep_min_q + needed_q > max_q && !cand.tier.is_high_echelon() && in_parent_id.is_none() {
            unscheduled.push(UnscheduledItem {
                object_id: cand.task.id.clone(),
                title: cand.task.title.clone(),
                code: UnscheduledCode::InsufficientTime,
                energy_delta: eff_energy_delta,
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
        if eff_energy_delta < 0 && running_energy + eff_energy_delta < allowed_floor {
            let has_pending_lotus = queue.iter().any(|q| q.energy_delta > 0);
            if !has_pending_lotus {
                unscheduled.push(UnscheduledItem {
                    object_id: cand.task.id.clone(),
                    title: cand.task.title.clone(),
                    code: UnscheduledCode::InsufficientEnergy,
                    energy_delta: eff_energy_delta,
                    duration_min: cand.duration_min,
                });
                continue;
            }
        }

        // Also prevent stacking another deep work task that would push today's total past 240 minutes
        if cand_is_deep && deep_work_minutes > 0 && deep_work_minutes + cand.duration_min > DEEP_WORK_LIMIT_MIN {
            unscheduled.push(UnscheduledItem {
                object_id: cand.task.id.clone(),
                title: cand.task.title.clone(),
                code: UnscheduledCode::DeepWorkLimit,
                energy_delta: eff_energy_delta,
                duration_min: cand.duration_min,
            });
            continue;
        }

        // Resolve the target grid (parent container > project container > global grid)
        let mut placed_window: Option<(usize, usize, u16)> = {
            let target_grid: &[CellOwner; TOTAL_QUANTA] = if let Some(ref pid) = in_parent_id {
                parent_grids.get(pid).unwrap_or(&global_grid)
            } else if let Some(ref proj_id) = in_project_id {
                project_grids.get(proj_id).unwrap_or(&global_grid)
            } else {
                &global_grid
            };
            if let Some((sq, _)) = find_best_window(
                target_grid,
                needed_q,
                dep_min_q,
                max_q,
                &cand,
                eff_energy_delta,
                &placed_soft,
                &hard_slots,
                daily_budget,
                &hourly_energy,
                awake_start,
                evening_offset_min,
                initial_energy,
            ) {
                Some((sq, needed_q, cand.buffer_min))
            } else if in_parent_id.is_some() && dur_only_q < needed_q {
                // Inside a tight parent container, fall back to exact task duration without internal break
                find_best_window(
                    target_grid,
                    dur_only_q,
                    dep_min_q,
                    max_q,
                    &cand,
                    eff_energy_delta,
                    &placed_soft,
                    &hard_slots,
                    daily_budget,
                    &hourly_energy,
                    awake_start,
                    evening_offset_min,
                    initial_energy,
                )
                .map(|(sq, _)| (sq, dur_only_q, 0))
            } else {
                None
            }
        };

        if let Some((start_q, used_q, used_buf)) = placed_window.take() {
            let idx = placed_soft.len();
            let end_q = start_q + used_q;
            if let Some(ref pid) = in_parent_id {
                if let Some(pg) = parent_grids.get_mut(pid) {
                    mark_range(pg, start_q, end_q, CellOwner::Soft(idx));
                }
            } else if let Some(ref proj_id) = in_project_id {
                if let Some(pg) = project_grids.get_mut(proj_id) {
                    mark_range(pg, start_q, end_q, CellOwner::Soft(idx));
                }
            } else {
                mark_range(&mut global_grid, start_q, end_q, CellOwner::Soft(idx));
            }
            let body_end_q = min_to_q(
                q_to_min(end_q)
                    .saturating_sub(used_buf)
                    .max(q_to_min(start_q) + 5),
            );
            parent_grids
                .entry(cand.task.id.clone())
                .or_insert_with(|| make_parent_grid(&base_grid, start_q, body_end_q));
            if eff_energy_delta != 0 {
                parent_has_energy.insert(cand.task.id.clone());
            }
            running_energy = apply_energy_cap(running_energy, eff_energy_delta, daily_budget);
            if cand_is_deep {
                deep_work_minutes += cand.duration_min;
            }
            apply_task_cashflow(&mut account_balances, &cand.task, 1.0);
            placed_soft.push(PlacedSoft {
                slot_id: format!("slot-{}", cand.task.id),
                candidate: cand,
                start_q,
                end_q,
                buffer_min: used_buf,
                energy_delta: eff_energy_delta,
                in_parent_id,
                in_project_id,
            });
            continue;
        }

        // For Echelons 1-2 (Overdue / Today): try 1-step backtracking or Pomodoro splitting within the same container!
        if cand.tier.is_high_echelon() {
            let mut backtracked = false;
            let mut evict_indices: Vec<usize> = placed_soft
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    p.candidate.score < cand.score
                        && p.in_parent_id == in_parent_id
                        && p.in_project_id == in_project_id
                })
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
                // Temporarily free evicted slot in its owning grid
                {
                    let target_grid_mut = if let Some(ref pid) = in_parent_id {
                        parent_grids.get_mut(pid).unwrap_or(&mut global_grid)
                    } else if let Some(ref proj_id) = in_project_id {
                        project_grids.get_mut(proj_id).unwrap_or(&mut global_grid)
                    } else {
                        &mut global_grid
                    };
                    mark_range(target_grid_mut, evicted.start_q, evicted.end_q, CellOwner::Free);
                }
                let found_bt = {
                    let target_grid = if let Some(ref pid) = in_parent_id {
                        parent_grids.get(pid).unwrap_or(&global_grid)
                    } else if let Some(ref proj_id) = in_project_id {
                        project_grids.get(proj_id).unwrap_or(&global_grid)
                    } else {
                        &global_grid
                    };
                    find_best_window(
                        target_grid,
                        needed_q,
                        dep_min_q,
                        max_q,
                        &cand,
                        eff_energy_delta,
                        &placed_soft,
                        &hard_slots,
                        daily_budget,
                        &hourly_energy,
                        awake_start,
                        evening_offset_min,
                        initial_energy,
                    )
                };
                if let Some((new_sq, _)) = found_bt {
                    let new_eq = new_sq + needed_q;
                    let target_grid_mut = if let Some(ref pid) = in_parent_id {
                        parent_grids.get_mut(pid).unwrap_or(&mut global_grid)
                    } else if let Some(ref proj_id) = in_project_id {
                        project_grids.get_mut(proj_id).unwrap_or(&mut global_grid)
                    } else {
                        &mut global_grid
                    };
                    mark_range(target_grid_mut, new_sq, new_eq, CellOwner::Soft(ev_idx));
                    let body_end_q = min_to_q(
                        q_to_min(new_eq)
                            .saturating_sub(cand.buffer_min)
                            .max(q_to_min(new_sq) + 5),
                    );
                    parent_grids.insert(
                        cand.task.id.clone(),
                        make_parent_grid(&base_grid, new_sq, body_end_q),
                    );
                    if eff_energy_delta != 0 {
                        parent_has_energy.insert(cand.task.id.clone());
                    }
                    running_energy = apply_energy_cap(
                        running_energy - evicted.energy_delta,
                        eff_energy_delta,
                        daily_budget,
                    );
                    if is_deep_work_task(evicted.candidate.task.energy_kind, evicted.energy_delta.abs()) {
                        deep_work_minutes = deep_work_minutes.saturating_sub(evicted.candidate.duration_min);
                    }
                    if cand_is_deep {
                        deep_work_minutes += cand.duration_min;
                    }
                    apply_task_cashflow(&mut account_balances, &evicted.candidate.task, -1.0);
                    apply_task_cashflow(&mut account_balances, &cand.task, 1.0);
                    let buf = cand.buffer_min;
                    placed_soft[ev_idx] = PlacedSoft {
                        slot_id: format!("slot-{}", cand.task.id),
                        candidate: cand.clone(),
                        start_q: new_sq,
                        end_q: new_eq,
                        buffer_min: buf,
                        energy_delta: eff_energy_delta,
                        in_parent_id: in_parent_id.clone(),
                        in_project_id: in_project_id.clone(),
                    };
                    queue.push(evicted.candidate);
                    queue.sort_by(|a, b| {
                        b.score
                            .partial_cmp(&a.score)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    backtracked = true;
                    break;
                } else {
                    let target_grid_mut = if let Some(ref pid) = in_parent_id {
                        parent_grids.get_mut(pid).unwrap_or(&mut global_grid)
                    } else if let Some(ref proj_id) = in_project_id {
                        project_grids.get_mut(proj_id).unwrap_or(&mut global_grid)
                    } else {
                        &mut global_grid
                    };
                    mark_range(
                        target_grid_mut,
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
                let mut temp_grid = if let Some(ref pid) = in_parent_id {
                    *parent_grids.get(pid).unwrap_or(&global_grid)
                } else if let Some(ref proj_id) = in_project_id {
                    *project_grids.get(proj_id).unwrap_or(&global_grid)
                } else {
                    global_grid
                };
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
                    let chunk_delta = if in_parent_id
                        .as_ref()
                        .map_or(false, |pid| parent_has_energy.contains(pid))
                    {
                        0
                    } else {
                        calculate_energy_delta(chunk_min, cand.task.energy_kind).1
                    };
                    if let Some((sq, _)) = find_best_window(
                        &temp_grid,
                        chunk_q,
                        search_min_q,
                        max_q,
                        &cand,
                        chunk_delta,
                        &temp_combined,
                        &hard_slots,
                        daily_budget,
                        &hourly_energy,
                        awake_start,
                        evening_offset_min,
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
                            in_parent_id: in_parent_id.clone(),
                            in_project_id: in_project_id.clone(),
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
                    if let Some(ref pid) = in_parent_id {
                        if let Some(pg) = parent_grids.get_mut(pid) {
                            *pg = temp_grid;
                        }
                    } else if let Some(ref proj_id) = in_project_id {
                        if let Some(pg) = project_grids.get_mut(proj_id) {
                            *pg = temp_grid;
                        }
                    } else {
                        global_grid = temp_grid;
                    }
                    apply_task_cashflow(&mut account_balances, &cand.task, 1.0);
                    if cand_is_deep {
                        deep_work_minutes += cand.duration_min;
                    }
                    for part in temp_parts {
                        running_energy = apply_energy_cap(running_energy, part.energy_delta, daily_budget);
                        placed_soft.push(part);
                    }
                    continue;
                }
            }
        }

        let code = if max_q < TOTAL_QUANTA && dep_min_q + needed_q > max_q {
            UnscheduledCode::DeadlineConflict
        } else if eff_energy_delta < 0 && running_energy + eff_energy_delta < 0 {
            UnscheduledCode::InsufficientEnergy
        } else {
            UnscheduledCode::InsufficientTime
        };
        unscheduled.push(UnscheduledItem {
            object_id: cand.task.id,
            title: cand.task.title,
            code,
            energy_delta: eff_energy_delta,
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
            parent_object_id: p.candidate.task.parent_object_id,
        });
    }

    all_slots.sort_by_key(|s| (s.start_minute, !s.is_hard));

    // Build chronological energy curve across the day
    let mut energy_curve = Vec::new();
    let mut cur_e = daily_budget;
    energy_curve.push(EnergyCurvePoint {
        minute: 0,
        energy: cur_e,
    });
    for slot in &all_slots {
        if slot.energy_delta != 0 {
            cur_e = apply_energy_cap(cur_e, slot.energy_delta, daily_budget);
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
