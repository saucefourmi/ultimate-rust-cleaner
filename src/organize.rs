use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::models::{
    ActionKind, ActionReport, Item, ScanReport, SkippedEntry, UndoBatch, file_modified_ts,
    format_io_error, human_size, now_timestamp_string, now_unix_secs,
};
use crate::safety::{is_protected, is_symlink_or_reparse_point};

pub fn default_category(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" | "tif" | "tiff" => {
            "Images"
        }
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" => "Vidéos",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => "Musique",
        "pdf" | "doc" | "docx" | "odt" | "txt" | "rtf" | "md" | "epub" => "Documents",
        "xls" | "xlsx" | "ods" | "csv" => "Tableurs",
        "ppt" | "pptx" | "odp" => "Présentations",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" => "Archives",
        "exe" | "msi" | "dmg" | "deb" | "rpm" | "appimage" => "Installateurs",
        "rs" | "py" | "js" | "ts" | "html" | "css" | "c" | "cpp" | "java" | "json" => "Code",
        _ => "Autres",
    }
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

pub fn scan_organize(
    folder: &Path,
    by_month: bool,
    excluded_dirs: &[PathBuf],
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

    for entry_res in entries {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
        report.scanned_count += 1;
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                report
                    .skipped
                    .push(SkippedEntry::new(folder.to_path_buf(), format_io_error(&e)));
                continue;
            }
        };
        let path = entry.path();
        if is_symlink_or_reparse_point(&path) || is_protected(&path, excluded_dirs) {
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
        let mut target = default_category(&path).to_string();
        if by_month && let Ok(time) = meta.modified() {
            let date: chrono::DateTime<chrono::Local> = time.into();
            target = format!("{target}/{}", date.format("%Y-%m"));
        }
        report
            .items
            .push(Item::new(path, meta.len(), target, true).with_modified(file_modified_ts(&meta)));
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

pub fn execute_organize(items: Vec<Item>, excluded_dirs: &[PathBuf]) -> ActionReport {
    let mut removed = Vec::new();
    let mut skipped = Vec::new();
    let mut moves = Vec::new();
    let mut created_dirs = Vec::new();
    let mut freed_bytes = 0u64;

    for item in items {
        if is_protected(&item.path, excluded_dirs) {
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
        let Some(parent) = item.path.parent() else {
            skipped.push(SkippedEntry::new(item.path, "Dossier parent introuvable"));
            continue;
        };
        let folder = parent.join(&item.info);
        let Some(name) = item.path.file_name() else {
            skipped.push(SkippedEntry::new(item.path, "Nom de fichier invalide"));
            continue;
        };
        let target = unique_path(folder.join(name));
        let res = create_dirs_tracking(&folder, &mut created_dirs)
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
                original,
                "Un fichier existe déjà à l'emplacement d'origine",
            ));
            remaining_moves.push((PathBuf::new(), current));
            continue;
        }
        if let Some(parent) = original.parent()
            && !parent.exists()
            && let Err(e) = fs::create_dir_all(parent)
        {
            skipped.push(SkippedEntry::new(original, format_io_error(&e)));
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

    // Supprime uniquement les dossiers créés par ce rangement s'ils sont désormais vides.
    let mut dirs = batch.created_dirs;
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for dir in dirs {
        if dir.exists() {
            let _ = fs::remove_dir(&dir);
        }
    }

    let mut status = format!("{restored} fichier(s) remis en place.");
    if !skipped.is_empty() {
        status += &format!(" {} conflit(s) ou échec(s).", skipped.len());
    }
    let _ = remaining_moves;

    ActionReport {
        action_label: "Annulation du rangement".to_string(),
        status,
        removed: Vec::new(),
        skipped,
        processed_count: restored,
        freed_bytes: 0,
        undo_batch: None,
        replaced_undo_history: None,
    }
}
