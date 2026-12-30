use std::path::PathBuf;

pub use cleaner_core::config::{
    check_reminder_status, load_config_or_default, push_undo_batch, record_history_entry,
    save_config_to,
};

use crate::models::AppConfig;

pub fn default_config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("UltimateRustCleaner").join("config.json"))
}

pub fn load_config() -> (AppConfig, Option<String>) {
    let Some(path) = default_config_path() else {
        return (AppConfig::default(), None);
    };
    load_config_or_default(&path)
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = default_config_path()
        .ok_or_else(|| "Impossible de trouver le dossier de configuration".to_string())?;
    save_config_to(&path, cfg)
}
