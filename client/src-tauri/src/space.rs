use std::fs;
use std::path::{Path, PathBuf};

use intime_core::{AppError, AppErrorCode, SpaceSettings};
use intime_scheduler::storage::LocalStorage;

pub struct SpaceManager {
    pub space_dir: PathBuf,
    pub settings: SpaceSettings,
}

impl SpaceManager {
    pub fn open_or_init(base_dir: &Path, space_id: &str) -> Result<(Self, LocalStorage), AppError> {
        let space_dir = base_dir.join("spaces").join(space_id);
        fs::create_dir_all(space_dir.join("media"))
            .map_err(|e| AppError::with_details(AppErrorCode::IoError, e.to_string()))?;
        fs::create_dir_all(space_dir.join("thumbs"))
            .map_err(|e| AppError::with_details(AppErrorCode::IoError, e.to_string()))?;

        let settings_path = space_dir.join("settings.json");
        let mut settings = if settings_path.exists() {
            let raw = fs::read_to_string(&settings_path)
                .map_err(|e| AppError::with_details(AppErrorCode::IoError, e.to_string()))?;
            serde_json::from_str::<SpaceSettings>(&raw).unwrap_or_default()
        } else {
            SpaceSettings::default()
        };

        settings.space_id = space_id.to_string();
        settings.space_path = space_dir.to_string_lossy().to_string();
        if settings.embedding_api_keys.is_empty() {
            let bootstrapped = Self::load_keys_from_env();
            if !bootstrapped.is_empty() {
                settings.embedding_api_keys = bootstrapped;
            }
        }
        Self::write_settings_file(&settings_path, &settings)?;

        let db_path = space_dir.join("intime.db");
        let mut storage = LocalStorage::open(&db_path.to_string_lossy())?;
        storage.seed_demo_if_empty()?;

        Ok((
            Self {
                space_dir,
                settings,
            },
            storage,
        ))
    }

    pub fn save_settings(&mut self, mut next: SpaceSettings) -> Result<SpaceSettings, AppError> {
        next.space_id = self.settings.space_id.clone();
        next.space_path = self.space_dir.to_string_lossy().to_string();
        next.daily_energy_budget = next.daily_energy_budget.clamp(1, 60);
        next.morning_ritual_min = next.morning_ritual_min.clamp(15, 60);
        next.evening_ritual_min = next.evening_ritual_min.clamp(30, 90);
        next.sleep_start_min = next.sleep_start_min.min(1440);
        next.sleep_end_min = next.sleep_end_min.min(1440);
        next.default_sleep_start_min = next.default_sleep_start_min.min(1440);
        next.default_sleep_end_min = next.default_sleep_end_min.min(1440);
        let settings_path = self.space_dir.join("settings.json");
        Self::write_settings_file(&settings_path, &next)?;
        self.settings = next.clone();
        Ok(next)
    }

    fn load_keys_from_env() -> Vec<String> {
        let mut raw_val = std::env::var("GEMINI_API_KEYS").ok();
        if raw_val.is_none() {
            if let Ok(mut dir) = std::env::current_dir() {
                for _ in 0..4 {
                    let candidate = dir.join(".env.local");
                    if candidate.exists() {
                        if let Ok(contents) = fs::read_to_string(&candidate) {
                            for line in contents.lines() {
                                let trimmed = line.trim();
                                if let Some(rest) = trimmed.strip_prefix("GEMINI_API_KEYS=") {
                                    raw_val = Some(rest.trim().trim_matches('"').trim_matches('\'').to_string());
                                    break;
                                }
                            }
                        }
                    }
                    if raw_val.is_some() || !dir.pop() {
                        break;
                    }
                }
            }
        }
        raw_val
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    fn write_settings_file(path: &Path, settings: &SpaceSettings) -> Result<(), AppError> {
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| AppError::with_details(AppErrorCode::SerializationError, e.to_string()))?;
        fs::write(path, json)
            .map_err(|e| AppError::with_details(AppErrorCode::IoError, e.to_string()))?;
        Ok(())
    }
}
