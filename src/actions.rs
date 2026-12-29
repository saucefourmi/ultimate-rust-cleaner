use std::collections::HashMap;
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::models::{ActionKind, ActionReport, Item, SkippedEntry, format_io_error, human_size};
use crate::organize::execute_organize;
use crate::safety::{enforce_group_survivor, is_protected, is_symlink_or_reparse_point};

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
    let list = trash::os_limited::list().map_err(|e| e.to_string())?;
    trash::os_limited::purge_all(list).map_err(|e| e.to_string())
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
) -> ActionReport {
    perform_action_with_trash_fn(action, items, group_totals, excluded_dirs, |path| {
        trash::delete(path).map_err(|e| e.to_string())
    })
}

pub fn perform_action_with_trash_fn<F>(
    action: ActionKind,
    items: Vec<Item>,
    group_totals: &HashMap<usize, usize>,
    excluded_dirs: &[PathBuf],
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
    let mut freed_bytes = 0u64;

    for item in allowed_items {
        let result: Result<(), String> = if is_protected(&item.path, excluded_dirs) {
            Err("Chemin protégé ou dans vos exclusions".into())
        } else if is_symlink_or_reparse_point(&item.path) && action == ActionKind::Shred {
            Err("Lien symbolique ou jonction refusé".into())
        } else {
            match action {
                ActionKind::Trash => trash_fn(&item.path),
                ActionKind::Shred => shred(&item.path).map_err(|e| format_io_error(&e)),
                ActionKind::Organize | ActionKind::EmptyBin => Ok(()),
            }
        };

        match result {
            Ok(()) => {
                freed_bytes += item.size;
                removed.push(item.path);
            }
            Err(reason) => {
                skipped.push(SkippedEntry::new(item.path, reason));
            }
        }
    }

    let mut status = format!(
        "{} élément(s) traité(s), {}.",
        removed.len(),
        human_size(freed_bytes)
    );
    if !skipped.is_empty() {
        status += &format!(" {} ignoré(s) ou en échec (voir bilan).", skipped.len());
    }

    ActionReport {
        action_label: action.label().to_string(),
        status,
        processed_count: removed.len(),
        removed,
        skipped,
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
        let report = perform_action_with_trash_fn(
            ActionKind::Trash,
            vec![protected],
            &HashMap::new(),
            &[],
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

        let report = perform_action_with_trash_fn(
            ActionKind::Trash,
            vec![Item::new(file.clone(), 9, "Test", true)],
            &HashMap::new(),
            &[protected_dir],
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

        let report =
            perform_action_with_trash_fn(ActionKind::Trash, vec![i1, i2], &totals, &[], |p| {
                fs::remove_file(p).map_err(|e| e.to_string())
            });
        assert!(f1.exists());
        assert!(!f2.exists());
        assert_eq!(report.removed, vec![f2]);
        assert_eq!(report.skipped.len(), 1);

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
