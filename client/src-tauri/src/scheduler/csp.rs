use crate::domain::models::{ScheduleSlot, SlotType, TaskItem, TaskStatus};

const QUANTS_PER_DAY: usize = 288; // Крок 5 хвилин

/// Стадія 2: інтервальний CSP-розв'язувач із урахуванням жорстких слотів.
pub fn solve_daily_schedule(tasks: &[TaskItem], hard_slots: &[ScheduleSlot]) -> Vec<ScheduleSlot> {
    let mut occupied = [false; QUANTS_PER_DAY];
    let mut result = hard_slots.to_vec();

    for slot in hard_slots {
        let start_q = (slot.start_minute / 5) as usize;
        let end_q = ((slot.end_minute + 4) / 5) as usize;
        for q in start_q..end_q.min(QUANTS_PER_DAY) {
            occupied[q] = true;
        }
    }

    for task in tasks.iter().filter(|t| t.status != TaskStatus::Backlog) {
        let needed_quants = ((task.adjusted_minutes.max(5) + 4) / 5) as usize;
        if let Some(start_q) = find_first_fit(&occupied, needed_quants) {
            for q in start_q..(start_q + needed_quants) {
                occupied[q] = true;
            }
            result.push(ScheduleSlot {
                id: uuid::Uuid::now_v7().to_string(),
                start_minute: (start_q * 5) as u16,
                end_minute: ((start_q + needed_quants) * 5) as u16,
                slot_type: SlotType::Task,
                ref_id: Some(task.id.clone()),
                title: task.title.clone(),
                is_hard: false,
                buffer_after_minutes: 5,
            });
        }
    }

    result.sort_by_key(|s| s.start_minute);
    result
}

fn find_first_fit(occupied: &[bool; QUANTS_PER_DAY], len: usize) -> Option<usize> {
    occupied
        .windows(len)
        .position(|window| window.iter().all(|&busy| !busy))
}
