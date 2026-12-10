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
        let settings_path = self.space_dir.join("settings.json");
        Self::write_settings_file(&settings_path, &next)?;
        self.settings = next.clone();
        Ok(next)
    }

    fn write_settings_file(path: &Path, settings: &SpaceSettings) -> Result<(), AppError> {
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| AppError::with_details(AppErrorCode::SerializationError, e.to_string()))?;
        fs::write(path, json)
            .map_err(|e| AppError::with_details(AppErrorCode::IoError, e.to_string()))?;
        Ok(())
    }
}
