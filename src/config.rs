use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{AppConfig, HistoryEntry, ReminderStatus, UndoBatch, format_io_error};

const MAX_HISTORY_ENTRIES: usize = 200;
const MAX_UNDO_BATCHES: usize = 20;

pub fn default_config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("UltimateRustCleaner").join("config.json"))
}

pub fn load_config_from(path: &Path) -> Result<AppConfig, String> {
    let raw = fs::read_to_string(path).map_err(|e| format_io_error(&e))?;
    serde_json::from_str::<AppConfig>(&raw)
        .map_err(|e| format!("Fichier de préférences invalide : {e}"))
}

pub fn save_config_to(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Dossier de configuration introuvable".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format_io_error(&e))?;
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Sérialisation des préférences impossible : {e}"))?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| format_io_error(&e))?;
    fs::rename(&tmp_path, path).map_err(|e| format_io_error(&e))
}

pub fn load_config() -> (AppConfig, Option<String>) {
    let Some(path) = default_config_path() else {
        return (AppConfig::default(), None);
    };
    if !path.exists() {
        return (AppConfig::default(), None);
    }
    match load_config_from(&path) {
        Ok(cfg) => (cfg, None),
        Err(err) => (
            AppConfig::default(),
            Some(format!("Préférences par défaut chargées ({err}).")),
        ),
    }
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = default_config_path()
        .ok_or_else(|| "Impossible de trouver le dossier de configuration".to_string())?;
    save_config_to(&path, cfg)
}

pub fn record_history_entry(cfg: &mut AppConfig, entry: HistoryEntry) {
    cfg.action_history.insert(0, entry);
    cfg.action_history.truncate(MAX_HISTORY_ENTRIES);
}

pub fn push_undo_batch(cfg: &mut AppConfig, batch: UndoBatch) {
    cfg.undo_history.push(batch);
    if cfg.undo_history.len() > MAX_UNDO_BATCHES {
        let excess = cfg.undo_history.len() - MAX_UNDO_BATCHES;
        cfg.undo_history.drain(0..excess);
    }
}

pub fn check_reminder_status(cfg: &AppConfig, now_ts: i64) -> ReminderStatus {
    if !cfg.reminder.enabled {
        return ReminderStatus::NotDue;
    }
    if let Some(snooze_until) = cfg.reminder.snoozed_until_ts
        && now_ts < snooze_until
    {
        return ReminderStatus::NotDue;
    }
    let Some(last_ts) = cfg.last_cleanup_ts else {
        return ReminderStatus::DueNeverCleaned;
    };
    let elapsed_secs = now_ts.saturating_sub(last_ts).max(0) as u64;
    let interval_secs = u64::from(cfg.reminder.interval_days.max(1)).saturating_mul(86_400);
    if elapsed_secs >= interval_secs {
        ReminderStatus::DueAfterDays(elapsed_secs / 86_400)
    } else {
        ReminderStatus::NotDue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_config_file(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "urc_config_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        dir.join("config.json")
    }

    #[test]
    fn test_save_and_load_config_roundtrip() {
        let path = temp_config_file("roundtrip");
        let mut cfg = AppConfig {
            min_mb: 250,
            days: 90,
            by_month: true,
            excluded_dirs: vec![PathBuf::from(r"C:\MesPhotos")],
            ..AppConfig::default()
        };
        record_history_entry(
            &mut cfg,
            HistoryEntry {
                timestamp: "29/12/2026 10:00:00".into(),
                action: "Mise à la corbeille".into(),
                processed_count: 3,
                freed_bytes: 2048,
                error_count: 0,
                details: "Test".into(),
            },
        );
        push_undo_batch(
            &mut cfg,
            UndoBatch {
                id: 1,
                timestamp: "29/12/2026 10:01:00".into(),
                moves: vec![(PathBuf::from(r"C:\a.txt"), PathBuf::from(r"C:\Docs\a.txt"))],
                created_dirs: vec![PathBuf::from(r"C:\Docs")],
            },
        );

        save_config_to(&path, &cfg).unwrap();
        let loaded = load_config_from(&path).unwrap();
        assert_eq!(loaded.min_mb, 250);
        assert_eq!(loaded.days, 90);
        assert!(loaded.by_month);
        assert_eq!(loaded.excluded_dirs, vec![PathBuf::from(r"C:\MesPhotos")]);
        assert_eq!(loaded.action_history.len(), 1);
        assert_eq!(loaded.undo_history.len(), 1);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn test_load_invalid_json_returns_error() {
        let path = temp_config_file("invalid");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ pas du json valide").unwrap();
        let res = load_config_from(&path);
        assert!(res.is_err());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn test_check_reminder_status() {
        let now = 1_700_000_000_i64;
        let mut cfg = AppConfig::default();
        assert_eq!(check_reminder_status(&cfg, now), ReminderStatus::NotDue);

        cfg.reminder.enabled = true;
        cfg.reminder.interval_days = 14;
        assert_eq!(
            check_reminder_status(&cfg, now),
            ReminderStatus::DueNeverCleaned
        );

        // Nettoyé il y a 5 jours : pas encore dû.
        cfg.last_cleanup_ts = Some(now - 5 * 86_400);
        assert_eq!(check_reminder_status(&cfg, now), ReminderStatus::NotDue);

        // Nettoyé il y a 20 jours : rappel dû.
        cfg.last_cleanup_ts = Some(now - 20 * 86_400);
        assert_eq!(
            check_reminder_status(&cfg, now),
            ReminderStatus::DueAfterDays(20)
        );

        // Reporté pour 3 jours : pas dû pour l'instant.
        cfg.reminder.snoozed_until_ts = Some(now + 3 * 86_400);
        assert_eq!(check_reminder_status(&cfg, now), ReminderStatus::NotDue);

        // Report expiré : de nouveau dû.
        cfg.reminder.snoozed_until_ts = Some(now - 10);
        assert_eq!(
            check_reminder_status(&cfg, now),
            ReminderStatus::DueAfterDays(20)
        );
    }
}
