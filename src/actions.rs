use std::collections::HashMap;
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::models::{
    ActionKind, ActionReport, Item, LARGE_TRASH_THRESHOLD_BYTES, SkippedEntry, format_io_error,
    human_size,
};
use crate::organize::execute_organize;
use crate::safety::{enforce_group_survivor, is_protected, is_symlink_or_reparse_point};

pub fn is_too_large_for_trash(item: &Item, threshold: u64) -> bool {
    item.size >= threshold
}

pub fn format_trash_error(err: &trash::Error) -> String {
    let raw = err.to_string();
    let lower = raw.to_lowercase();
    if lower.contains("0x80270022")
        || lower.contains("too large")
        || lower.contains("too big")
        || lower.contains("trop volumineux")
        || lower.contains("trop grand")
    {
        return "Trop volumineux pour la corbeille Windows : utilisez la suppression définitive avec confirmation.".into();
    }
    if lower.contains("0x80070020")
        || lower.contains("0x80070021")
        || lower.contains("sharing violation")
        || lower.contains("being used by another process")
        || lower.contains("lock violation")
        || lower.contains("verrouillé")
    {
        return "Fichier verrouillé ou utilisé par un autre programme.".into();
    }
    if lower.contains("0x80070005")
        || lower.contains("access is denied")
        || lower.contains("permission denied")
        || lower.contains("accès refusé")
    {
        return "Accès refusé.".into();
    }
    if lower.contains("0x80070070") || lower.contains("not enough space") {
        return "Espace insuffisant dans la corbeille ou sur le disque.".into();
    }
    if matches!(err, trash::Error::CouldNotAccess { .. }) {
        return format!("Impossible d'accéder à l'élément ({raw})");
    }
    raw
}

#[derive(Clone, Debug, Default)]
pub struct PermanentDeleteResult {
    pub deleted_bytes: u64,
    pub fully_removed: bool,
    pub locked_or_failed: Vec<SkippedEntry>,
}

fn delete_dir_contents_permanently(
    dir: &Path,
    excluded_dirs: &[PathBuf],
    result: &mut PermanentDeleteResult,
) -> bool {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            result
                .locked_or_failed
                .push(SkippedEntry::new(dir.to_path_buf(), format_io_error(&e)));
            return false;
        }
    };

    let mut all_ok = true;
    for entry_res in entries {
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                result
                    .locked_or_failed
                    .push(SkippedEntry::new(dir.to_path_buf(), format_io_error(&e)));
                all_ok = false;
                continue;
            }
        };
        let path = entry.path();
        if is_protected(&path, excluded_dirs) {
            result.locked_or_failed.push(SkippedEntry::new(
                path,
                "Chemin protégé ou dans vos exclusions",
            ));
            all_ok = false;
            continue;
        }
        if is_symlink_or_reparse_point(&path) {
            result.locked_or_failed.push(SkippedEntry::new(
                path,
                "Lien symbolique ou jonction non suivi",
            ));
            all_ok = false;
            continue;
        }
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                result
                    .locked_or_failed
                    .push(SkippedEntry::new(path, format_io_error(&e)));
                all_ok = false;
                continue;
            }
        };
        if meta.is_dir() {
            if !delete_dir_contents_permanently(&path, excluded_dirs, result) {
                all_ok = false;
            }
        } else {
            match fs::remove_file(&path) {
                Ok(()) => result.deleted_bytes = result.deleted_bytes.saturating_add(meta.len()),
                Err(e) => {
                    result
                        .locked_or_failed
                        .push(SkippedEntry::new(path, format_io_error(&e)));
                    all_ok = false;
                }
            }
        }
    }

    match fs::remove_dir(dir) {
        Ok(()) => all_ok,
        Err(e) => {
            if all_ok {
                result
                    .locked_or_failed
                    .push(SkippedEntry::new(dir.to_path_buf(), format_io_error(&e)));
            }
            false
        }
    }
}

pub fn delete_permanently(path: &Path, excluded_dirs: &[PathBuf]) -> PermanentDeleteResult {
    let mut result = PermanentDeleteResult::default();
    if is_protected(path, excluded_dirs) {
        result.locked_or_failed.push(SkippedEntry::new(
            path.to_path_buf(),
            "Chemin protégé ou dans vos exclusions",
        ));
        return result;
    }
    if is_symlink_or_reparse_point(path) {
        result.locked_or_failed.push(SkippedEntry::new(
            path.to_path_buf(),
            "Lien symbolique ou jonction non suivi",
        ));
        return result;
    }
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => {
            result
                .locked_or_failed
                .push(SkippedEntry::new(path.to_path_buf(), format_io_error(&e)));
            return result;
        }
    };
    if meta.is_dir() {
        result.fully_removed = delete_dir_contents_permanently(path, excluded_dirs, &mut result);
    } else {
        match fs::remove_file(path) {
            Ok(()) => {
                result.deleted_bytes = meta.len();
                result.fully_removed = true;
            }
            Err(e) => {
                result
                    .locked_or_failed
                    .push(SkippedEntry::new(path.to_path_buf(), format_io_error(&e)));
            }
        }
    }
    result
}

pub fn shred(path: &Path) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || is_symlink_or_reparse_point(path) {
        return Err(std::io::Error::other("Lien symbolique ou jonction refusé"));
    }
    if !meta.is_file() {
        return Err(std::io::Error::other("Fichier ordinaire requis"));
    }
    let mut file = fs::OpenOptions::new().write(true).open(path)?;
    let zeros = vec![0u8; 1024 * 1024];
    file.seek(SeekFrom::Start(0))?;
    let mut remaining = meta.len();
    while remaining > 0 {
        let count = remaining.min(zeros.len() as u64) as usize;
        file.write_all(&zeros[..count])?;
        remaining -= count as u64;
    }
    file.sync_all()?;
    drop(file);
    fs::remove_file(path)
}

#[cfg(not(target_os = "macos"))]
fn empty_bin() -> Result<(), String> {
    let list = trash::os_limited::list().map_err(|e| format_trash_error(&e))?;
    trash::os_limited::purge_all(list).map_err(|e| format_trash_error(&e))
}

#[cfg(target_os = "macos")]
fn empty_bin() -> Result<(), String> {
    Err("Videz la corbeille depuis le Finder".into())
}

pub fn perform_action(
    action: ActionKind,
    items: Vec<Item>,
    group_totals: &HashMap<usize, usize>,
    excluded_dirs: &[PathBuf],
    allow_permanent_for_large: bool,
) -> ActionReport {
    perform_action_with_options(
        action,
        items,
        group_totals,
        excluded_dirs,
        allow_permanent_for_large,
        LARGE_TRASH_THRESHOLD_BYTES,
        |path| trash::delete(path).map_err(|e| format_trash_error(&e)),
    )
}

pub fn perform_action_with_options<F>(
    action: ActionKind,
    items: Vec<Item>,
    group_totals: &HashMap<usize, usize>,
    excluded_dirs: &[PathBuf],
    allow_permanent_for_large: bool,
    large_threshold: u64,
    mut trash_fn: F,
) -> ActionReport
where
    F: FnMut(&Path) -> Result<(), String>,
{
    if action == ActionKind::EmptyBin {
        let (status, skipped) = match empty_bin() {
            Ok(()) => ("Corbeille vidée.".to_string(), Vec::new()),
            Err(e) => (
                format!("Corbeille non vidée : {e}"),
                vec![SkippedEntry::new(PathBuf::from("Corbeille"), e)],
            ),
        };
        return ActionReport {
            action_label: action.label().to_string(),
            status,
            removed: Vec::new(),
            skipped,
            trash_failed_items: Vec::new(),
            processed_count: 0,
            freed_bytes: 0,
            undo_batch: None,
            replaced_undo_history: None,
        };
    }

    if action == ActionKind::Organize {
        return execute_organize(items, excluded_dirs);
    }

    let (allowed_items, mut skipped) = enforce_group_survivor(items, group_totals);
    let mut removed = Vec::new();
    let mut trash_failed_items = Vec::new();
    let mut freed_bytes = 0u64;
    let mut trashed_count = 0usize;
    let mut deleted_permanently_count = 0usize;

    for item in allowed_items {
        if is_protected(&item.path, excluded_dirs) {
            skipped.push(SkippedEntry::new(
                item.path,
                "Chemin protégé ou dans vos exclusions",
            ));
            continue;
        }
        match action {
            ActionKind::Trash => {
                if is_too_large_for_trash(&item, large_threshold) {
                    if allow_permanent_for_large {
                        let perm = delete_permanently(&item.path, excluded_dirs);
                        freed_bytes = freed_bytes.saturating_add(perm.deleted_bytes);
                        skipped.extend(perm.locked_or_failed);
                        if perm.fully_removed {
                            deleted_permanently_count += 1;
                            removed.push(item.path);
                        }
                    } else {
                        skipped.push(SkippedEntry::new(
                            item.path.clone(),
                            "Trop volumineux pour la corbeille : confirmation explicite de suppression définitive requise.",
                        ));
                        trash_failed_items.push(item);
                    }
                } else {
                    match trash_fn(&item.path) {
                        Ok(()) => {
                            freed_bytes = freed_bytes.saturating_add(item.size);
                            trashed_count += 1;
                            removed.push(item.path);
                        }
                        Err(reason) => {
                            skipped.push(SkippedEntry::new(item.path.clone(), reason));
                            trash_failed_items.push(item);
                        }
                    }
                }
            }
            ActionKind::PermanentDelete => {
                let perm = delete_permanently(&item.path, excluded_dirs);
                freed_bytes = freed_bytes.saturating_add(perm.deleted_bytes);
                skipped.extend(perm.locked_or_failed);
                if perm.fully_removed {
                    deleted_permanently_count += 1;
                    removed.push(item.path);
                }
            }
            ActionKind::Shred => {
                if is_symlink_or_reparse_point(&item.path) {
                    skipped.push(SkippedEntry::new(
                        item.path,
                        "Lien symbolique ou jonction refusé",
                    ));
                    continue;
                }
                match shred(&item.path).map_err(|e| format_io_error(&e)) {
                    Ok(()) => {
                        freed_bytes = freed_bytes.saturating_add(item.size);
                        deleted_permanently_count += 1;
                        removed.push(item.path);
                    }
                    Err(reason) => {
                        skipped.push(SkippedEntry::new(item.path, reason));
                    }
                }
            }
            ActionKind::Organize | ActionKind::EmptyBin => {}
        }
    }

    let action_label = if action == ActionKind::Trash && deleted_permanently_count > 0 {
        if trashed_count > 0 {
            "Mise à la corbeille + suppression définitive".to_string()
        } else {
            ActionKind::PermanentDelete.label().to_string()
        }
    } else {
        action.label().to_string()
    };

    let mut status = if action == ActionKind::Trash && deleted_permanently_count > 0 {
        if trashed_count > 0 {
            format!(
                "{trashed_count} élément(s) mis à la corbeille, {deleted_permanently_count} supprimé(s) définitivement ({}).",
                human_size(freed_bytes)
            )
        } else {
            format!(
                "{deleted_permanently_count} élément(s) volumineux supprimé(s) définitivement ({}).",
                human_size(freed_bytes)
            )
        }
    } else if action == ActionKind::PermanentDelete {
        format!(
            "{} élément(s) supprimé(s) définitivement ({}).",
            removed.len(),
            human_size(freed_bytes)
        )
    } else {
        format!(
            "{} élément(s) traité(s), {}.",
            removed.len(),
            human_size(freed_bytes)
        )
    };
    if !skipped.is_empty() {
        status += &format!(" {} ignoré(s) ou en échec (voir bilan).", skipped.len());
    }

    ActionReport {
        action_label,
        status,
        processed_count: removed.len(),
        removed,
        skipped,
        trash_failed_items,
        freed_bytes,
        undo_batch: None,
        replaced_undo_history: None,
    }
}

pub fn open_in_file_manager(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if path.is_dir() {
            std::process::Command::new("explorer")
                .arg(path)
                .spawn()
                .map(|_| ())
                .map_err(|e| format_io_error(&e))
        } else if path.exists() {
            std::process::Command::new("explorer")
                .raw_arg(format!("/select,\"{}\"", path.display()))
                .spawn()
                .map(|_| ())
                .map_err(|e| format_io_error(&e))
        } else if let Some(parent) = path.parent().filter(|p| p.exists()) {
            std::process::Command::new("explorer")
                .arg(parent)
                .spawn()
                .map(|_| ())
                .map_err(|e| format_io_error(&e))
        } else {
            Err("Emplacement introuvable".into())
        }
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if path.is_file() {
            cmd.arg("-R");
        }
        cmd.arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format_io_error(&e))
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let target = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|e| format_io_error(&e))
    }
}

pub fn format_csv(items: &[Item]) -> String {
    let mut csv = String::from("\u{feff}Chemin;Taille en octets;Information\n");
    for item in items {
        let name = item.path.to_string_lossy().replace('"', "\"\"");
        let info = item.info.replace('"', "\"\"");
        csv += &format!("\"{name}\";{};\"{info}\"\n", item.size);
    }
    csv
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "urc_actions_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_shred_and_protected_refusal() {
        let dir = temp_dir("shred");
        let secret = dir.join("temporaire.txt");
        fs::write(&secret, b"donnees de test").unwrap();
        shred(&secret).unwrap();
        assert!(!secret.exists());

        let protected = Item::new(PathBuf::from("relatif/interdit.txt"), 10, "Test", true);
        let report = perform_action_with_options(
            ActionKind::Trash,
            vec![protected],
            &HashMap::new(),
            &[],
            false,
            LARGE_TRASH_THRESHOLD_BYTES,
            |p| fs::remove_file(p).map_err(|e| e.to_string()),
        );
        assert!(report.removed.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].reason.contains("protégé"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_perform_refuses_user_excluded_dir() {
        let dir = temp_dir("excluded");
        let protected_dir = dir.join("garde");
        fs::create_dir_all(&protected_dir).unwrap();
        let file = protected_dir.join("important.txt");
        fs::write(&file, b"important").unwrap();

        let report = perform_action_with_options(
            ActionKind::Trash,
            vec![Item::new(file.clone(), 9, "Test", true)],
            &HashMap::new(),
            &[protected_dir],
            false,
            LARGE_TRASH_THRESHOLD_BYTES,
            |p| fs::remove_file(p).map_err(|e| e.to_string()),
        );
        assert!(file.exists());
        assert!(report.removed.is_empty());
        assert_eq!(report.skipped.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_perform_prevents_deleting_all_duplicates() {
        let dir = temp_dir("dup_guard");
        let f1 = dir.join("a.txt");
        let f2 = dir.join("b.txt");
        fs::write(&f1, b"identique").unwrap();
        fs::write(&f2, b"identique").unwrap();

        let i1 = Item::new(f1.clone(), 9, "Groupe 1 : à garder", true).with_group(1);
        let i2 = Item::new(f2.clone(), 9, "Groupe 1 : copie", true).with_group(1);
        let mut totals = HashMap::new();
        totals.insert(1, 2);

        let report = perform_action_with_options(
            ActionKind::Trash,
            vec![i1, i2],
            &totals,
            &[],
            false,
            LARGE_TRASH_THRESHOLD_BYTES,
            |p| fs::remove_file(p).map_err(|e| e.to_string()),
        );
        assert!(f1.exists());
        assert!(!f2.exists());
        assert_eq!(report.removed, vec![f2]);
        assert_eq!(report.skipped.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_small_file_uses_trash_not_permanent_delete() {
        let dir = temp_dir("small_trash");
        let file = dir.join("petit.tmp");
        fs::write(&file, b"petit").unwrap();
        let mut trashed = Vec::new();

        let report = perform_action_with_options(
            ActionKind::Trash,
            vec![Item::new(file.clone(), 5, "Temporaire", true)],
            &HashMap::new(),
            &[],
            true,
            LARGE_TRASH_THRESHOLD_BYTES,
            |p| {
                trashed.push(p.to_path_buf());
                Ok(())
            },
        );
        assert_eq!(trashed, vec![file.clone()]);
        assert_eq!(report.removed, vec![file.clone()]);
        assert!(file.exists(), "le fichier n'a pas été supprimé en direct");
        assert!(report.trash_failed_items.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_large_temp_file_requires_explicit_confirmation() {
        let dir = temp_dir("large_confirm");
        let file = dir.join("enorme.tmp");
        fs::write(&file, b"simulation 30 Go").unwrap();
        let simulated_30gb = 30 * 1024 * 1024 * 1024_u64;
        let mut trash_called = false;

        let report = perform_action_with_options(
            ActionKind::Trash,
            vec![Item::new(file.clone(), simulated_30gb, "Temporaire", true)],
            &HashMap::new(),
            &[],
            false,
            LARGE_TRASH_THRESHOLD_BYTES,
            |_| {
                trash_called = true;
                Ok(())
            },
        );
        assert!(!trash_called);
        assert!(file.exists());
        assert!(report.removed.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].reason.contains("confirmation explicite"));
        assert_eq!(report.trash_failed_items.len(), 1);
        assert_eq!(report.trash_failed_items[0].path, file);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_large_temp_file_permanent_delete_when_confirmed() {
        let dir = temp_dir("large_delete");
        let file = dir.join("enorme.tmp");
        let content = vec![7u8; 4096];
        fs::write(&file, &content).unwrap();
        let simulated_30gb = 30 * 1024 * 1024 * 1024_u64;
        let mut trash_called = false;

        let report = perform_action_with_options(
            ActionKind::Trash,
            vec![Item::new(file.clone(), simulated_30gb, "Temporaire", true)],
            &HashMap::new(),
            &[],
            true,
            LARGE_TRASH_THRESHOLD_BYTES,
            |_| {
                trash_called = true;
                Err("ne doit pas être appelée".into())
            },
        );
        assert!(!trash_called);
        assert!(!file.exists());
        assert_eq!(report.removed, vec![file]);
        assert_eq!(report.freed_bytes, content.len() as u64);
        assert!(report.skipped.is_empty());
        assert!(report.trash_failed_items.is_empty());
        assert_eq!(report.action_label, ActionKind::PermanentDelete.label());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_mixed_small_and_large_items() {
        let dir = temp_dir("mixed_items");
        let small = dir.join("petit.tmp");
        let large = dir.join("gros.tmp");
        fs::write(&small, b"abc").unwrap();
        fs::write(&large, b"defgh").unwrap();
        let mut trashed = Vec::new();

        let report = perform_action_with_options(
            ActionKind::Trash,
            vec![
                Item::new(small.clone(), 3, "Temporaire", true),
                Item::new(large.clone(), 30 * 1024 * 1024 * 1024, "Temporaire", true),
            ],
            &HashMap::new(),
            &[],
            true,
            LARGE_TRASH_THRESHOLD_BYTES,
            |p| {
                trashed.push(p.to_path_buf());
                Ok(())
            },
        );
        assert_eq!(trashed, vec![small.clone()]);
        assert!(small.exists(), "le petit fichier passe par la corbeille");
        assert!(
            !large.exists(),
            "le gros fichier est supprimé définitivement"
        );
        assert_eq!(report.processed_count, 2);
        assert_eq!(report.freed_bytes, 3 + 5);
        assert!(report.status.contains("corbeille"));
        assert!(report.status.contains("définitivement"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn test_permanent_delete_dir_with_locked_file_continues() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = temp_dir("locked_dir");
        let sub = dir.join("cache_tmp");
        fs::create_dir_all(&sub).unwrap();
        let ok1 = sub.join("a.bin");
        let ok2 = sub.join("b.bin");
        let locked = sub.join("locked.bin");
        fs::write(&ok1, vec![1u8; 100]).unwrap();
        fs::write(&ok2, vec![2u8; 250]).unwrap();
        fs::write(&locked, vec![3u8; 50]).unwrap();

        // Verrouille locked.bin en accès exclusif pour simuler un fichier utilisé par un programme.
        let _handle = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&locked)
            .unwrap();

        let perm = delete_permanently(&sub, &[]);
        assert!(!ok1.exists());
        assert!(!ok2.exists());
        assert!(locked.exists());
        assert!(sub.exists());
        assert!(!perm.fully_removed);
        assert_eq!(perm.deleted_bytes, 350);
        assert_eq!(perm.locked_or_failed.len(), 1);
        assert_eq!(perm.locked_or_failed[0].path, locked);
        let reason_lower = perm.locked_or_failed[0].reason.to_lowercase();
        assert!(
            reason_lower.contains("verrouillé") || reason_lower.contains("utilisé"),
            "raison inattendue : {}",
            perm.locked_or_failed[0].reason
        );

        drop(_handle);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_trash_failure_populates_fallback_without_auto_delete() {
        let dir = temp_dir("trash_fail");
        let file = dir.join("gros_cache.tmp");
        fs::write(&file, b"contenu").unwrap();

        let report = perform_action_with_options(
            ActionKind::Trash,
            vec![Item::new(file.clone(), 7, "Temporaire", true)],
            &HashMap::new(),
            &[],
            false,
            LARGE_TRASH_THRESHOLD_BYTES,
            |_| Err("Corbeille pleine".into()),
        );
        assert!(file.exists());
        assert!(report.removed.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert_eq!(report.trash_failed_items.len(), 1);

        // Si l'utilisateur confirme ensuite explicitement la suppression définitive :
        let perm_report = perform_action_with_options(
            ActionKind::PermanentDelete,
            report.trash_failed_items,
            &HashMap::new(),
            &[],
            true,
            LARGE_TRASH_THRESHOLD_BYTES,
            |_| Err("ne doit pas être appelée".into()),
        );
        assert!(!file.exists());
        assert_eq!(perm_report.removed, vec![file]);
        assert_eq!(perm_report.freed_bytes, 7);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_permanent_delete_respects_protection_and_duplicate_guard() {
        let dir = temp_dir("perm_guards");
        let protected_dir = dir.join("protege");
        fs::create_dir_all(&protected_dir).unwrap();
        let kept_excl = protected_dir.join("secret.txt");
        fs::write(&kept_excl, b"secret").unwrap();

        let d1 = dir.join("dup1.txt");
        let d2 = dir.join("dup2.txt");
        fs::write(&d1, b"same").unwrap();
        fs::write(&d2, b"same").unwrap();
        let mut totals = HashMap::new();
        totals.insert(1, 2);

        let report = perform_action_with_options(
            ActionKind::PermanentDelete,
            vec![
                Item::new(kept_excl.clone(), 6, "Exclu", true),
                Item::new(d1.clone(), 4, "Groupe 1 : à garder", true).with_group(1),
                Item::new(d2.clone(), 4, "Groupe 1 : copie", true).with_group(1),
            ],
            &totals,
            &[protected_dir],
            true,
            LARGE_TRASH_THRESHOLD_BYTES,
            |_| Err("ne doit pas être appelée".into()),
        );
        assert!(kept_excl.exists());
        assert!(d1.exists());
        assert!(!d2.exists());
        assert_eq!(report.removed, vec![d2]);
        assert_eq!(report.skipped.len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_format_csv_escaping() {
        let items = vec![Item::new(
            PathBuf::from(r#"C:\temp\a"b.txt"#),
            123,
            r#"Info "test""#,
            false,
        )];
        let csv = format_csv(&items);
        assert!(csv.starts_with("\u{feff}Chemin;Taille en octets;Information\n"));
        assert!(csv.contains(r#""C:\temp\a""b.txt";123;"Info ""test""""#));
    }
}
