use std::collections::HashMap;
use std::time::Instant;

use intime_core::{
    AppError, CspBenchmarkRowDto, EnergyKind, NfrBenchmarkSuiteDto, SlotType, SqliteBenchmarkRowDto,
    TaskStatus,
};

use crate::graph::{EdgeRelation, KnowledgeGraph};
use crate::scheduler::csp::{solve_daily_schedule, SchedulerConfig};
use crate::scheduler::scoring::SchedulableTask;
use crate::storage::objects::CreateObjectInput;
use crate::storage::projects::CreateProjectInput;
use crate::storage::LocalStorage;

fn build_synthetic_tasks(count: usize, day_start: i64) -> (Vec<SchedulableTask>, KnowledgeGraph) {
    let mut tasks = Vec::with_capacity(count);
    let mut graph = KnowledgeGraph::new();
    let energies = [
        EnergyKind::Bolt1,
        EnergyKind::Bolt2,
        EnergyKind::Bolt3,
        EnergyKind::Lotus,
        EnergyKind::Neutral,
    ];
    for i in 0..count {
        let id = format!("bench-task-{i}");
        let ek = energies[i % energies.len()];
        let dur = match i % 4 {
            0 => 30,
            1 => 45,
            2 => 60,
            _ => 25,
        };
        let is_fixed = i % 25 == 0 && i < 100;
        let start_min = 9 * 60 + ((i / 25) * 120) as i64;
        let dl_offset_days = (i % 7) as i64;
        tasks.push(SchedulableTask {
            id: id.clone(),
            title: format!("Bench task #{i}"),
            priority: (i % 4) as u8,
            status: TaskStatus::Todo,
            deadline_ts: Some(day_start + dl_offset_days * 86_400 + 20 * 3600),
            is_all_day: false,
            has_fixed_time: is_fixed,
            scheduled_start_ts: if is_fixed {
                Some(day_start + start_min * 60)
            } else {
                None
            },
            scheduled_end_ts: if is_fixed {
                Some(day_start + (start_min + 30) * 60)
            } else {
                None
            },
            duration_min: Some(dur),
            energy_kind: ek,
            energy_value: None,
            project_id: Some(format!("proj-{}", i % 4)),
            parent_object_id: None,
            tag_ids: vec![format!("tag-{}", i % 3)],
            linked_expenses: Vec::new(),
            linked_incomes: Vec::new(),
        });
        if i > 0 && i % 15 == 0 {
            graph.add_edge(&format!("bench-task-{}", i - 1), &id, EdgeRelation::Blocks, 1.0);
        }
    }
    (tasks, graph)
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

pub fn run_csp_benchmarks() -> Vec<CspBenchmarkRowDto> {
    let day_start = 1_700_000_000i64 - (1_700_000_000i64 % 86_400);
    let counts = [(50usize, 1usize), (200usize, 1usize), (500usize, 7usize)];
    let mut rows = Vec::with_capacity(counts.len());

    for (count, horizon_days) in counts {
        let (tasks, graph) = build_synthetic_tasks(count, day_start);
        let t0 = Instant::now();

        let mut total_collisions = 0usize;
        let mut total_placed = 0usize;
        let mut total_lotus = 0usize;
        let mut short_gaps = 0usize;
        let mut all_gaps = 0usize;
        let mut min_day_energy = i32::MAX;
        let mut min_evening_energy = i32::MAX;

        for day in 0..horizon_days {
            let cur_day = day_start + (day as i64) * 86_400;
            let cfg = SchedulerConfig {
                day_start_ts: cur_day,
                now_ts: cur_day + 8 * 3600,
                start_from_minute: 8 * 60,
                sleep_start_min: 23 * 60,
                sleep_end_min: 7 * 60,
                wake_buffer_min: 45,
                sleep_buffer_min: 45,
                daily_energy_budget: 18,
                global_k_err: 1.0,
                sigma_err: 0.05,
                only_overdue_and_today: false,
                account_balances: HashMap::new(),
                ..SchedulerConfig::default()
            };
            let res = solve_daily_schedule(&tasks, &[], &graph, &cfg);
            let mut active: Vec<_> = res
                .slots
                .iter()
                .filter(|s| s.slot_type != SlotType::Sleep)
                .collect();
            active.sort_by_key(|s| (s.start_minute, s.end_minute));

            for w in active.windows(2) {
                if w[1].start_minute < w[0].end_minute {
                    total_collisions += 1;
                } else {
                    let gap = w[1].start_minute - w[0].end_minute;
                    if gap > 0 {
                        all_gaps += 1;
                        if gap < 20 {
                            short_gaps += 1;
                        }
                    }
                }
            }
            let evening_min = cfg.effective_evening_start_min();
            for pt in &res.energy_curve {
                if pt.minute < evening_min {
                    min_day_energy = min_day_energy.min(pt.energy);
                } else {
                    min_evening_energy = min_evening_energy.min(pt.energy);
                }
            }
            total_placed += active.len();
            total_lotus += active.iter().filter(|s| s.slot_type == SlotType::Lotus).count();
        }

        let elapsed_ms = round2(t0.elapsed().as_secs_f64() * 1000.0);
        let frag_pct = if all_gaps == 0 {
            0.0
        } else {
            round2((short_gaps as f64 / all_gaps as f64) * 100.0)
        };
        if min_day_energy == i32::MAX {
            min_day_energy = 0;
        }
        if min_evening_energy == i32::MAX {
            min_evening_energy = 0;
        }
        let passed = elapsed_ms < 150.0 && total_collisions == 0;

        rows.push(CspBenchmarkRowDto {
            task_count: count,
            horizon_days,
            elapsed_ms,
            hard_collisions: total_collisions,
            fragmentation_pct: frag_pct,
            min_day_energy,
            min_evening_energy,
            placed_count: total_placed,
            lotus_count: total_lotus,
            passed,
        });
    }
    rows
}

fn summarize_latencies(op: &str, samples_ms: &mut [f64], total_sec: f64) -> SqliteBenchmarkRowDto {
    let n = samples_ms.len().max(1);
    samples_ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let sum: f64 = samples_ms.iter().sum();
    let avg_ms = round3(sum / n as f64);
    let p50_ms = round3(samples_ms[n / 2]);
    let p95_ms = round3(samples_ms[((n as f64 * 0.95) as usize).min(n - 1)]);
    let p99_ms = round3(samples_ms[((n as f64 * 0.99) as usize).min(n - 1)]);
    let ops_per_sec = if total_sec > 1e-9 {
        round2(n as f64 / total_sec)
    } else {
        0.0
    };
    let passed = p99_ms < 10.0;
    SqliteBenchmarkRowDto {
        operation: op.to_string(),
        iterations: n,
        avg_ms,
        p50_ms,
        p95_ms,
        p99_ms,
        ops_per_sec,
        passed,
    }
}

pub fn run_sqlite_benchmarks() -> Result<Vec<SqliteBenchmarkRowDto>, AppError> {
    let temp_path = std::env::temp_dir().join(format!(
        "intime_nfr_wal_bench_{}.db",
        uuid::Uuid::now_v7()
    ));
    let temp_str = temp_path.to_string_lossy().to_string();
    let res = (|| -> Result<Vec<SqliteBenchmarkRowDto>, AppError> {
        let storage = LocalStorage::open(&temp_str)?;
        let proj = storage.create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Bench Project".into(),
            icon: None,
            color: Some("#FF7A00".into()),
            card_view_mode: None,
        })?;

        let mut inserted_ids = Vec::with_capacity(200);
        let mut insert_lat = Vec::with_capacity(200);
        let t_ins_all = Instant::now();
        for i in 0..200 {
            let t0 = Instant::now();
            let obj = storage.create_object(CreateObjectInput {
                object_type: intime_core::ObjectType::Task,
                title: format!("SQLite WAL Benchmark Item {i}"),
                description: Some(format!(
                    "Local-first telemetry latency sample Rust SQLite WAL FTS5 #{i}"
                )),
                priority: Some((i % 4) as u8),
                accent_color: None,
                custom_icon: None,
                progress_pct: None,
                reminders: None,
                project_ids: Some(vec![proj.id.clone()]),
                tag_ids: None,
                parent_object_id: None,
                allow_empty_title: None,
                metadata: None,
                status: Some(TaskStatus::Todo),
                deadline_ts: Some(1_700_050_000 + i as i64 * 60),
                is_all_day: None,
                has_fixed_time: None,
                scheduled_start_ts: None,
                scheduled_end_ts: None,
                duration_min: Some(30),
                energy_kind: Some(EnergyKind::Bolt1),
                energy_value: None,
                cost: None,
                rule_freq: None,
                target_duration_min: None,
                host_or_login: None,
                secret_payload: None,
                file_missing: None,
            })?;
            insert_lat.push(t0.elapsed().as_secs_f64() * 1000.0);
            inserted_ids.push(obj.id);
        }
        let ins_sec = t_ins_all.elapsed().as_secs_f64();

        for win in inserted_ids.windows(2).step_by(2) {
            storage.link_object_relation(&win[0], &win[1])?;
        }

        let mut select_lat = Vec::with_capacity(250);
        let t_sel_all = Instant::now();
        for i in 0..250 {
            let id = &inserted_ids[i % inserted_ids.len()];
            let t0 = Instant::now();
            let _ = storage.hydrate_object(id)?;
            select_lat.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let sel_sec = t_sel_all.elapsed().as_secs_f64();

        let mut fts_lat = Vec::with_capacity(150);
        let t_fts_all = Instant::now();
        for i in 0..150 {
            let q = if i % 2 == 0 { "SQLite" } else { "telemetry" };
            let t0 = Instant::now();
            let _ = storage.search_objects(q, None)?;
            fts_lat.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let fts_sec = t_fts_all.elapsed().as_secs_f64();

        let mut rel_lat = Vec::with_capacity(150);
        let t_rel_all = Instant::now();
        for _ in 0..150 {
            let t0 = Instant::now();
            let _ = storage.list_all_object_relations()?;
            rel_lat.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let rel_sec = t_rel_all.elapsed().as_secs_f64();

        Ok(vec![
            summarize_latencies("INSERT object + tasks_ext + FTS5 + oplog", &mut insert_lat, ins_sec),
            summarize_latencies("SELECT hydrate_object (indexed)", &mut select_lat, sel_sec),
            summarize_latencies("FTS5 full-text search", &mut fts_lat, fts_sec),
            summarize_latencies("Graph edges traversal (object_relations)", &mut rel_lat, rel_sec),
        ])
    })();

    let _ = std::fs::remove_file(&temp_path);
    let _ = std::fs::remove_file(format!("{temp_str}-wal"));
    let _ = std::fs::remove_file(format!("{temp_str}-shm"));
    res
}

pub fn run_all_nfr_benchmarks() -> Result<NfrBenchmarkSuiteDto, AppError> {
    Ok(NfrBenchmarkSuiteDto {
        csp_rows: run_csp_benchmarks(),
        sqlite_rows: run_sqlite_benchmarks()?,
    })
}
