use intime_core::{AppError, NfrBenchmarkSuiteDto};
use intime_scheduler::benchmarks::run_all_nfr_benchmarks;

#[tauri::command]
pub fn run_nfr_benchmarks() -> Result<NfrBenchmarkSuiteDto, AppError> {
    run_all_nfr_benchmarks()
}
