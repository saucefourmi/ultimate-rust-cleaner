use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use crate::models::{
    ActionKind, ActionReport, CustomRule, Item, ScanReport, SkippedEntry, UndoBatch,
    file_modified_ts, format_io_error, human_size, now_timestamp_string, now_unix_secs,
};
use crate::platform::PlatformContext;
use crate::safety::{is_protected_with, is_symlink_or_reparse_point, normalized_key_for};

pub fn default_category(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" | "tif" | "tiff"
        | "dng" => "Images",
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "3gp" => "Vidéos",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" => "Musique",
        "pdf" | "doc" | "docx" | "odt" | "txt" | "rtf" | "md" | "epub" => "Documents",
        "xls" | "xlsx" | "ods" | "csv" => "Tableurs",
        "ppt" | "pptx" | "odp" => "Présentations",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" => "Archives",
        "exe" | "msi" | "dmg" | "deb" | "rpm" | "appimage" | "apk" | "xapk" | "apks" => {
            "Installateurs"
        }
        "rs" | "py" | "js" | "ts" | "html" | "css" | "c" | "cpp" | "java" | "kt" | "json" => {
            "Code"
        }
        _ => "Autres",
    }
}

fn sanitize_relative_target(raw: &str) -> PathBuf {
    let replaced = raw.replace('\\', "/");
    let mut out = PathBuf::new();
    for comp in Path::new(&replaced).components() {
        if let Component::Normal(part) = comp {
            out.push(part);
        }
    }
    if out.as_os_str().is_empty() {
        out.push("Autres");
    }
    out
}

fn rule_matches(rule: &CustomRule, file_path: &Path) -> bool {
    if !rule.enabled {
        return false;
    }
    let has_exts = rule.extensions.iter().any(|e| !e.trim().is_empty());
    let needle = rule.name_contains.trim().to_lowercase();
    let has_needle = !needle.is_empty();
    if !has_exts && !has_needle {
        return false;
    }
    if has_exts {
        let file_ext = file_path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let matched = rule.extensions.iter().any(|e| {
            let clean = e.trim().trim_start_matches('.').to_lowercase();
            !clean.is_empty() && clean == file_ext
        });
        if !matched {
            return false;
        }
    }
    if has_needle {
        let file_name = file_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if !file_name.contains(&needle) {
            return false;
        }
    }
    true
}

pub fn resolve_destination(
    folder: &Path,
    file_path: &Path,
    modified: Option<SystemTime>,
    rules: &[CustomRule],
    default_by_month: bool,
) -> (String, PathBuf) {
    let (label, mut rel_dir, use_month) =
        if let Some(rule) = rules.iter().find(|r| rule_matches(r, file_path)) {
            let sanitized = sanitize_relative_target(&rule.target_folder);
            let display_name = if rule.name.trim().is_empty() {
                "Règle personnalisée".to_string()
            } else {
                format!("Règle : {}", rule.name.trim())
            };
            (display_name, sanitized, rule.by_month)
        } else {
            let cat = default_category(file_path);
            (cat.to_string(), PathBuf::from(cat), default_by_month)
        };

    if use_month && let Some(time) = modified {
        let date: chrono::DateTime<chrono::Local> = time.into();
        rel_dir = rel_dir.join(date.format("%Y-%m").to_string());
    }

    let file_name = file_path.file_name().unwrap_or_default();
    let dest = folder.join(&rel_dir).join(file_name);
    (label, dest)
}

pub fn unique_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut number = 1u64;
    loop {
        let candidate = path.with_file_name(format!("{stem} ({number}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
        number += 1;
    }
}

fn simulate_unique_path(
    path: PathBuf,
    reserved: &mut HashSet<String>,
    ctx: &PlatformContext,
) -> PathBuf {
    let key_for = |p: &Path| {
        normalized_key_for(p, ctx.platform).unwrap_or_else(|| {
            let s = p.to_string_lossy().replace('\\', "/");
            if ctx.platform.is_case_insensitive_fs() {
                s.to_lowercase()
            } else {
                s
            }
        })
    };

    let candidate_key = key_for(&path);
    if !path.exists() && reserved.insert(candidate_key) {
        return path;
    }
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut number = 1u64;
    loop {
        let candidate = path.with_file_name(format!("{stem} ({number}){ext}"));
        let key = key_for(&candidate);
        if !candidate.exists() && reserved.insert(key) {
            return candidate;
        }
        number += 1;
    }
}

pub fn scan_organize(
    folder: &Path,
    default_by_month: bool,
    rules: &[CustomRule],
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
) -> ScanReport {
    let mut report = ScanReport::default();
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) => {
            report
                .skipped
                .push(SkippedEntry::new(folder.to_path_buf(), format_io_error(&e)));
            return report;
        }
    };

    let mut collected = Vec::new();
    for entry_res in entries {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            return report;
        }
        report.scanned_count += 1;
        match entry_res {
            Ok(e) => collected.push(e),
            Err(e) => {
                report
                    .skipped
                    .push(SkippedEntry::new(folder.to_path_buf(), format_io_error(&e)));
            }
        }
    }
    collected.sort_by_key(|e| e.file_name());

    let mut reserved_targets: HashSet<String> = HashSet::new();
    for entry in collected {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
        let path = entry.path();
        if is_symlink_or_reparse_point(&path) || is_protected_with(&path, excluded_dirs, ctx) {
            continue;
        }
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                report
                    .skipped
                    .push(SkippedEntry::new(path, format_io_error(&e)));
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if !meta.file_type().is_file()
            || name.starts_with('.')
            || name == "desktop.ini"
            || name.ends_with(".lnk")
        {
            continue;
        }
        let (label, raw_dest) =
            resolve_destination(folder, &path, meta.modified().ok(), rules, default_by_month);
        let dest = simulate_unique_path(raw_dest, &mut reserved_targets, ctx);
        let info = if label.starts_with("Règle") {
            label
        } else {
            dest.parent()
                .and_then(|p| p.strip_prefix(folder).ok())
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
                .unwrap_or(label)
        };
        report.items.push(
            Item::new(path, meta.len(), info, true)
                .with_modified(file_modified_ts(&meta))
                .with_target_preview(dest),
        );
    }
    report
}

fn create_dirs_tracking(dir: &Path, created_dirs: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut to_create = Vec::new();
    let mut cur = dir;
    while !cur.exists() {
        to_create.push(cur.to_path_buf());
        match cur.parent() {
            Some(parent) => cur = parent,
            None => break,
        }
    }
    for d in to_create.into_iter().rev() {
        fs::create_dir(&d)?;
        created_dirs.push(d);
    }
    Ok(())
}

pub fn execute_organize(
    items: Vec<Item>,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
) -> ActionReport {
    let mut removed = Vec::new();
    let mut skipped = Vec::new();
    let mut moves = Vec::new();
    let mut created_dirs = Vec::new();
    let mut freed_bytes = 0u64;

    for item in items {
        if is_protected_with(&item.path, excluded_dirs, ctx) {
            skipped.push(SkippedEntry::new(
                item.path,
                "Chemin protégé ou dans vos exclusions",
            ));
            continue;
        }
        if is_symlink_or_reparse_point(&item.path) {
            skipped.push(SkippedEntry::new(
                item.path,
                "Lien symbolique ou jonction non suivi",
            ));
            continue;
        }
        let target_raw = if let Some(preview) = item.target_preview.clone() {
            preview
        } else {
            let Some(parent) = item.path.parent() else {
                skipped.push(SkippedEntry::new(item.path, "Dossier parent introuvable"));
                continue;
            };
            let Some(name) = item.path.file_name() else {
                skipped.push(SkippedEntry::new(item.path, "Nom de fichier invalide"));
                continue;
            };
            parent.join(&item.info).join(name)
        };
        let Some(folder) = target_raw.parent() else {
            skipped.push(SkippedEntry::new(
                item.path,
                "Dossier de destination invalide",
            ));
            continue;
        };
        if is_protected_with(folder, excluded_dirs, ctx) {
            skipped.push(SkippedEntry::new(
                item.path,
                "Dossier de destination protégé ou exclu",
            ));
            continue;
        }
        let target = unique_path(target_raw.clone());
        let res = create_dirs_tracking(folder, &mut created_dirs)
            .and_then(|_| fs::rename(&item.path, &target));
        match res {
            Ok(()) => {
                freed_bytes += item.size;
                moves.push((item.path.clone(), target));
                removed.push(item.path);
            }
            Err(e) => {
                skipped.push(SkippedEntry::new(item.path, format_io_error(&e)));
            }
        }
    }

    let mut status = format!(
        "{} fichier(s) rangé(s) ({}).",
        removed.len(),
        human_size(freed_bytes)
    );
    if !skipped.is_empty() {
        status += &format!(" {} ignoré(s) ou en échec.", skipped.len());
    }

    let undo_batch = (!moves.is_empty()).then(|| UndoBatch {
        id: now_unix_secs() as u64,
        timestamp: now_timestamp_string(),
        moves,
        created_dirs,
    });

    ActionReport {
        action_label: ActionKind::Organize.label().to_string(),
        status,
        processed_count: removed.len(),
        removed,
        skipped,
        trash_failed_items: Vec::new(),
        freed_bytes,
        undo_batch,
        replaced_undo_history: None,
    }
}

pub fn undo_organize_batch(batch: UndoBatch) -> ActionReport {
    let mut restored = 0usize;
    let mut skipped = Vec::new();
    let mut remaining_moves = Vec::new();

    for (original, current) in batch.moves.into_iter().rev() {
        if original.exists() {
            skipped.push(SkippedEntry::new(
                original.clone(),
                "Conflit : un fichier existe déjà à l'emplacement d'origine",
            ));
            remaining_moves.push((original, current));
            continue;
        }
        if let Some(parent) = original.parent()
            && !parent.exists()
            && let Err(e) = fs::create_dir_all(parent)
        {
            skipped.push(SkippedEntry::new(original.clone(), format_io_error(&e)));
            remaining_moves.push((original, current));
            continue;
        }
        match fs::rename(&current, &original) {
            Ok(()) => restored += 1,
            Err(e) => {
                skipped.push(SkippedEntry::new(current.clone(), format_io_error(&e)));
                remaining_moves.push((original, current));
            }
        }
    }

    let mut dirs = batch.created_dirs;
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    let mut remaining_dirs = Vec::new();
    for dir in dirs {
        if dir.exists() && fs::remove_dir(&dir).is_err() {
            remaining_dirs.push(dir);
        }
    }

    let mut status = format!("{restored} fichier(s) remis en place.");
    if !skipped.is_empty() {
        status += &format!(
            " {} conflit(s) ou échec(s) (conservé(s) pour réessayer).",
            skipped.len()
        );
    }

    remaining_moves.reverse();
    let undo_batch = (!remaining_moves.is_empty()).then_some(UndoBatch {
        id: batch.id,
        timestamp: batch.timestamp,
        moves: remaining_moves,
        created_dirs: remaining_dirs,
    });

    ActionReport {
        action_label: "Annulation du rangement".to_string(),
        status,
        removed: Vec::new(),
        skipped,
        trash_failed_items: Vec::new(),
        processed_count: restored,
        freed_bytes: 0,
        undo_batch,
        replaced_undo_history: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "urc_core_organize_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_custom_rules_priority_and_fallback() {
        let dir = temp_dir("rules");
        let f1 = dir.join("Facture_EDF_2026.pdf");
        let f2 = dir.join("cours.pdf");
        let f3 = dir.join("vacances.jpg");
        let f4 = dir.join("app.apk");
        fs::write(&f1, b"pdf1").unwrap();
        fs::write(&f2, b"pdf2").unwrap();
        fs::write(&f3, b"jpg").unwrap();
        fs::write(&f4, b"apk").unwrap();

        let rules = vec![
            CustomRule {
                id: 1,
                name: "Factures".into(),
                enabled: true,
                extensions: vec!["pdf".into()],
                name_contains: "facture".into(),
                target_folder: "Documents/Factures".into(),
                by_month: false,
            },
            CustomRule {
                id: 2,
                name: "Désactivée".into(),
                enabled: false,
                extensions: vec!["jpg".into()],
                name_contains: String::new(),
                target_folder: "NePasUtiliser".into(),
                by_month: false,
            },
            CustomRule {
                id: 3,
                name: "PDF".into(),
                enabled: true,
                extensions: vec![".PDF".into()],
                name_contains: String::new(),
                target_folder: "MesPDF".into(),
                by_month: false,
            },
        ];

        let cancel = AtomicBool::new(false);
        let ctx = PlatformContext::default();
        let report = scan_organize(&dir, false, &rules, &[], &ctx, &cancel);
        assert_eq!(report.items.len(), 4);

        let i1 = report.items.iter().find(|i| i.path == f1).unwrap();
        assert_eq!(
            i1.target_preview.as_deref(),
            Some(
                dir.join("Documents/Factures/Facture_EDF_2026.pdf")
                    .as_path()
            )
        );
        let i2 = report.items.iter().find(|i| i.path == f2).unwrap();
        assert_eq!(
            i2.target_preview.as_deref(),
            Some(dir.join("MesPDF/cours.pdf").as_path())
        );
        let i3 = report.items.iter().find(|i| i.path == f3).unwrap();
        assert_eq!(
            i3.target_preview.as_deref(),
            Some(dir.join("Images/vacances.jpg").as_path())
        );
        let i4 = report.items.iter().find(|i| i.path == f4).unwrap();
        assert_eq!(
            i4.target_preview.as_deref(),
            Some(dir.join("Installateurs/app.apk").as_path())
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_simulation_matches_execution_with_collision() {
        let dir = temp_dir("collision");
        fs::create_dir_all(dir.join("Documents")).unwrap();
        fs::write(dir.join("Documents/note.txt"), b"existant").unwrap();
        let src = dir.join("note.txt");
        fs::write(&src, b"nouveau").unwrap();

        let cancel = AtomicBool::new(false);
        let ctx = PlatformContext::default();
        let sim = scan_organize(&dir, false, &[], &[], &ctx, &cancel);
        assert_eq!(sim.items.len(), 1);
        let expected = dir.join("Documents/note (1).txt");
        assert_eq!(
            sim.items[0].target_preview.as_deref(),
            Some(expected.as_path())
        );
        assert!(src.exists());
        assert!(!expected.exists());

        let exec = execute_organize(sim.items, &[], &ctx);
        assert_eq!(exec.processed_count, 1);
        assert!(expected.exists());
        assert!(!src.exists());

        let batch = exec.undo_batch.unwrap();
        let undo = undo_organize_batch(batch);
        assert_eq!(undo.processed_count, 1);
        assert!(src.exists());
        assert!(dir.join("Documents/note.txt").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_undo_conflict_does_not_overwrite() {
        let dir = temp_dir("undo_conflict");
        let src = dir.join("rapport.txt");
        fs::write(&src, b"original").unwrap();

        let cancel = AtomicBool::new(false);
        let ctx = PlatformContext::default();
        let sim = scan_organize(&dir, false, &[], &[], &ctx, &cancel);
        let exec = execute_organize(sim.items, &[], &ctx);
        let batch = exec.undo_batch.unwrap();

        fs::write(&src, b"nouveau contenu a ne pas ecraser").unwrap();

        let undo = undo_organize_batch(batch);
        assert_eq!(undo.processed_count, 0);
        assert_eq!(undo.skipped.len(), 1);
        assert_eq!(fs::read(&src).unwrap(), b"nouveau contenu a ne pas ecraser");
        assert!(dir.join("Documents/rapport.txt").exists());
        assert!(undo.undo_batch.is_some());

        let _ = fs::remove_dir_all(&dir);
    }
}
