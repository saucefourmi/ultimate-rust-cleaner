use std::collections::HashMap;
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::models::{
    ActionKind, ActionReport, Item, SkippedEntry, format_io_error, human_size,
};
use crate::organize::execute_organize;
use crate::platform::{PlatformContext, TrashProvider};
use crate::safety::{enforce_group_survivor, is_protected_with, is_symlink_or_reparse_point};

pub fn is_too_large_for_trash(item: &Item, threshold: Option<u64>) -> bool {
    threshold.is_some_and(|limit| item.size >= limit)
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
    ctx: &PlatformContext,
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
        if is_protected_with(&path, excluded_dirs, ctx) {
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
            if !delete_dir_contents_permanently(&path, excluded_dirs, ctx, result) {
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

pub fn delete_permanently(
    path: &Path,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
) -> PermanentDeleteResult {
    let mut result = PermanentDeleteResult::default();
    if is_protected_with(path, excluded_dirs, ctx) {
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
        result.fully_removed =
            delete_dir_contents_permanently(path, excluded_dirs, ctx, &mut result);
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

pub fn perform_action_with_provider(
    action: ActionKind,
    items: Vec<Item>,
    group_totals: &HashMap<usize, usize>,
    excluded_dirs: &[PathBuf],
    allow_permanent_for_large: bool,
    ctx: &PlatformContext,
    trash_provider: &mut dyn TrashProvider,
) -> ActionReport {
    if action == ActionKind::EmptyBin {
        let (status, skipped) = match trash_provider.empty_trash() {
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
        return execute_organize(items, excluded_dirs, ctx);
    }

    let large_threshold = trash_provider.max_trash_item_bytes();
    let (allowed_items, mut skipped) = enforce_group_survivor(items, group_totals);
    let mut removed = Vec::new();
    let mut trash_failed_items = Vec::new();
    let mut freed_bytes = 0u64;
    let mut trashed_count = 0usize;
    let mut deleted_permanently_count = 0usize;

    for item in allowed_items {
        if is_protected_with(&item.path, excluded_dirs, ctx) {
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
                        let perm = delete_permanently(&item.path, excluded_dirs, ctx);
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
                    match trash_provider.trash_item(&item.path) {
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
                let perm = delete_permanently(&item.path, excluded_dirs, ctx);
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
    use crate::models::LARGE_TRASH_THRESHOLD_BYTES;
    use crate::platform::FnTrashProvider;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "urc_core_actions_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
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

    #[test]
    fn test_perform_action_large_and_trash_provider() {
        let dir = temp_dir("provider");
        let file = dir.join("enorme.tmp");
        fs::write(&file, b"simulation").unwrap();
        let ctx = PlatformContext::default();
        let mut provider = FnTrashProvider {
            trash_fn: |_| Ok(()),
            empty_fn: || Ok(()),
            max_bytes: Some(LARGE_TRASH_THRESHOLD_BYTES),
        };
        let report = perform_action_with_provider(
            ActionKind::Trash,
            vec![Item::new(
                file.clone(),
                5 * 1024 * 1024 * 1024,
                "Temporaire",
                true,
            )],
            &HashMap::new(),
            &[],
            false,
            &ctx,
            &mut provider,
        );
        assert!(file.exists());
        assert_eq!(report.trash_failed_items.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
