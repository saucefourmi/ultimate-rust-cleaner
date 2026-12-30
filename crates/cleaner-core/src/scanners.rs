use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use walkdir::WalkDir;

use crate::models::{
    DashboardSummary, DiskInfo, Item, ScanOptions, ScanReport, SkippedEntry, Tab, file_modified_ts,
    format_io_error,
};
use crate::organize::scan_organize;
use crate::platform::{PlatformContext, TargetPlatform};
use crate::safety::{is_protected_with, is_symlink_or_reparse_point, is_system_protected_with};
use crate::similar_photos::scan_similar_photos;

const PARTIAL_CHUNK: usize = 64 * 1024;
const PARTIAL_HASH_THRESHOLD: u64 = (PARTIAL_CHUNK * 2) as u64;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(80);
const TEMP_MIN_AGE: Duration = Duration::from_secs(86400);

struct ProgressReporter<'a> {
    last_emit: Instant,
    callback: &'a mut dyn FnMut(usize, String, Option<f32>),
}

impl<'a> ProgressReporter<'a> {
    fn new(callback: &'a mut dyn FnMut(usize, String, Option<f32>)) -> Self {
        Self {
            last_emit: Instant::now() - PROGRESS_INTERVAL,
            callback,
        }
    }

    fn emit(&mut self, scanned: usize, stage: impl Into<String>, fraction: Option<f32>) {
        if self.last_emit.elapsed() >= PROGRESS_INTERVAL {
            self.last_emit = Instant::now();
            (self.callback)(scanned, stage.into(), fraction);
        }
    }

    fn force(&mut self, scanned: usize, stage: impl Into<String>, fraction: Option<f32>) {
        self.last_emit = Instant::now();
        (self.callback)(scanned, stage.into(), fraction);
    }
}

pub fn dir_size(
    path: &Path,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
) -> u64 {
    let mut total = 0u64;
    for entry_res in WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if is_symlink_or_reparse_point(e.path()) {
                return false;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            if e.file_type().is_dir() && matches!(name.as_str(), ".ultimatecleanertrash" | ".trash")
            {
                return false;
            }
            !is_protected_with(e.path(), excluded_dirs, ctx)
        })
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(entry) = entry_res else { continue };
        if entry.file_type().is_file()
            && let Ok(meta) = entry.metadata()
        {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

pub fn age(meta: &fs::Metadata) -> Duration {
    meta.modified()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .unwrap_or_default()
}

pub fn dir_has_recent_entry(
    path: &Path,
    min_age: Duration,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
) -> bool {
    for entry_res in WalkDir::new(path)
        .follow_links(false)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| {
            !is_symlink_or_reparse_point(e.path())
                && !is_protected_with(e.path(), excluded_dirs, ctx)
        })
    {
        if cancel.load(Ordering::Relaxed) {
            return true;
        }
        let Ok(entry) = entry_res else { continue };
        if let Ok(meta) = entry.metadata()
            && age(&meta) < min_age
        {
            return true;
        }
    }
    false
}

fn allowed_entry(
    entry: &walkdir::DirEntry,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if is_symlink_or_reparse_point(entry.path()) {
        return false;
    }
    let name = entry.file_name().to_string_lossy().to_lowercase();
    let skipped = [
        "appdata",
        ".git",
        "node_modules",
        "library",
        ".cargo",
        ".rustup",
        ".ultimatecleanertrash",
        ".trash",
    ];
    !(entry.file_type().is_dir() && skipped.contains(&name.as_str()))
        && !is_protected_with(entry.path(), excluded_dirs, ctx)
}

fn files_in(
    folder: &Path,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    skipped: &mut Vec<SkippedEntry>,
    progress: &mut ProgressReporter<'_>,
    stage: &str,
) -> (Vec<(PathBuf, fs::Metadata)>, usize, bool) {
    let mut files = Vec::new();
    let mut scanned = 0usize;
    for entry_res in WalkDir::new(folder)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| allowed_entry(e, excluded_dirs, ctx))
    {
        if cancel.load(Ordering::Relaxed) {
            return (files, scanned, true);
        }
        scanned += 1;
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                let p = e
                    .path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| folder.to_path_buf());
                let reason = e
                    .io_error()
                    .map(format_io_error)
                    .unwrap_or_else(|| e.to_string());
                skipped.push(SkippedEntry::new(p, reason));
                continue;
            }
        };
        if !entry.file_type().is_file() {
            progress.emit(scanned, stage, None);
            continue;
        }
        match entry.metadata() {
            Ok(meta) => {
                progress.emit(scanned, stage, None);
                files.push((entry.into_path(), meta));
            }
            Err(e) => {
                let reason = e
                    .io_error()
                    .map(format_io_error)
                    .unwrap_or_else(|| e.to_string());
                skipped.push(SkippedEntry::new(entry.into_path(), reason));
            }
        }
    }
    (files, scanned, false)
}

fn hash_partial(path: &Path, size: u64) -> std::io::Result<blake3::Hash> {
    if size <= PARTIAL_HASH_THRESHOLD {
        let cancel = AtomicBool::new(false);
        return hash_full(path, &cancel).and_then(|opt| {
            opt.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Interrupted, "Annulé"))
        });
    }
    let mut file = fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; PARTIAL_CHUNK];

    let mut read_head = 0usize;
    while read_head < PARTIAL_CHUNK {
        let n = file.read(&mut buf[read_head..])?;
        if n == 0 {
            break;
        }
        read_head += n;
    }
    hasher.update(&buf[..read_head]);

    file.seek(SeekFrom::End(-(PARTIAL_CHUNK as i64)))?;
    let mut read_tail = 0usize;
    while read_tail < PARTIAL_CHUNK {
        let n = file.read(&mut buf[read_tail..])?;
        if n == 0 {
            break;
        }
        read_tail += n;
    }
    hasher.update(&buf[..read_tail]);

    Ok(hasher.finalize())
}

fn hash_full(path: &Path, cancel: &AtomicBool) -> std::io::Result<Option<blake3::Hash>> {
    let mut file = fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0u8; 128 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(Some(hasher.finalize()));
        }
        hasher.update(&buffer[..n]);
    }
}

pub fn scan(
    options: &ScanOptions,
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(usize, String, Option<f32>),
) -> ScanReport {
    let mut progress = ProgressReporter::new(on_progress);
    let mut report = match options.tab {
        Tab::Dashboard | Tab::Settings | Tab::Startup => ScanReport::default(),
        Tab::Clean => {
            if ctx.platform == TargetPlatform::Android {
                let root = ctx
                    .android_storage_root
                    .as_deref()
                    .unwrap_or(&options.folder);
                scan_clean_android(root, &options.excluded_dirs, ctx, cancel, &mut progress)
            } else {
                scan_clean_desktop(&options.excluded_dirs, ctx, cancel, &mut progress)
            }
        }
        Tab::Duplicates => {
            return scan_duplicates(
                &options.folder,
                &options.excluded_dirs,
                ctx,
                cancel,
                &mut progress,
            );
        }
        Tab::SimilarPhotos => {
            return scan_similar_photos(
                &options.folder,
                options.similar_threshold,
                &options.excluded_dirs,
                ctx,
                cancel,
                &mut |scanned, stage, frac| progress.emit(scanned, stage, frac),
            );
        }
        Tab::Big => {
            let mut skipped = Vec::new();
            let threshold = options.min_mb.saturating_mul(1024 * 1024);
            let (files, scanned_count, cancelled) = files_in(
                &options.folder,
                &options.excluded_dirs,
                ctx,
                cancel,
                &mut skipped,
                &mut progress,
                "Recherche des gros fichiers…",
            );
            let items = files
                .into_iter()
                .filter(|(_, m)| m.len() >= threshold)
                .map(|(p, m)| {
                    Item::new(p, m.len(), "Gros fichier", false).with_modified(file_modified_ts(&m))
                })
                .collect();
            ScanReport {
                items,
                skipped,
                cancelled,
                scanned_count,
            }
        }
        Tab::Old => {
            let mut skipped = Vec::new();
            let min_age = options.days.saturating_mul(86400);
            let (files, scanned_count, cancelled) = files_in(
                &options.folder,
                &options.excluded_dirs,
                ctx,
                cancel,
                &mut skipped,
                &mut progress,
                "Recherche des fichiers oubliés…",
            );
            let items = files
                .into_iter()
                .filter(|(_, m)| age(m).as_secs() >= min_age)
                .map(|(p, m)| {
                    let days = age(&m).as_secs() / 86400;
                    Item::new(p, m.len(), format!("{days} jours"), false)
                        .with_modified(file_modified_ts(&m))
                })
                .collect();
            ScanReport {
                items,
                skipped,
                cancelled,
                scanned_count,
            }
        }
        Tab::Empty => scan_empty(
            &options.folder,
            &options.excluded_dirs,
            ctx,
            cancel,
            &mut progress,
        ),
        Tab::Dev => scan_dev(
            &options.folder,
            &options.excluded_dirs,
            ctx,
            cancel,
            &mut progress,
        ),
        Tab::Disk => scan_disk(
            &options.folder,
            &options.excluded_dirs,
            ctx,
            cancel,
            &mut progress,
        ),
        Tab::Organize => scan_organize(
            &options.folder,
            options.by_month,
            &options.custom_rules,
            &options.excluded_dirs,
            ctx,
            cancel,
        ),
        Tab::Shred => ScanReport::default(),
    };
    report.items.sort_by_key(|a| std::cmp::Reverse(a.size));
    report
}

pub fn scan_dashboard_summary(
    disks: Vec<DiskInfo>,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(usize, String, Option<f32>),
) -> DashboardSummary {
    let mut progress = ProgressReporter::new(on_progress);
    progress.force(0, "Lecture de l'espace de stockage…", Some(0.1));
    let clean_report = if ctx.platform == TargetPlatform::Android {
        if let Some(root) = &ctx.android_storage_root {
            scan_clean_android(root, excluded_dirs, ctx, cancel, &mut progress)
        } else {
            ScanReport::default()
        }
    } else {
        scan_clean_desktop(excluded_dirs, ctx, cancel, &mut progress)
    };
    let reclaimable_bytes: u64 = clean_report
        .items
        .iter()
        .filter(|i| i.checked)
        .map(|i| i.size)
        .sum();
    let reclaimable_count = clean_report.items.iter().filter(|i| i.checked).count();
    DashboardSummary {
        disks,
        reclaimable_bytes,
        reclaimable_count,
        skipped_count: clean_report.skipped.len(),
        cancelled: clean_report.cancelled,
    }
}

fn scan_clean_desktop(
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    progress: &mut ProgressReporter<'_>,
) -> ScanReport {
    let mut report = ScanReport::default();
    let temp_dir = ctx.temp_dir.clone().unwrap_or_else(std::env::temp_dir);
    progress.force(0, "Analyse des fichiers temporaires…", None);
    match fs::read_dir(&temp_dir) {
        Ok(entries) => {
            for entry_res in entries {
                if cancel.load(Ordering::Relaxed) {
                    report.cancelled = true;
                    return report;
                }
                report.scanned_count += 1;
                let entry = match entry_res {
                    Ok(e) => e,
                    Err(e) => {
                        report
                            .skipped
                            .push(SkippedEntry::new(temp_dir.clone(), format_io_error(&e)));
                        continue;
                    }
                };
                let path = entry.path();
                if is_symlink_or_reparse_point(&path)
                    || is_protected_with(&path, excluded_dirs, ctx)
                {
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
                if age(&meta) < TEMP_MIN_AGE {
                    continue;
                }
                let (size, checked, info) = if meta.is_dir() {
                    let has_recent =
                        dir_has_recent_entry(&path, TEMP_MIN_AGE, excluded_dirs, ctx, cancel);
                    let dir_bytes = dir_size(&path, excluded_dirs, ctx, cancel);
                    if has_recent {
                        (dir_bytes, false, "Temporaire (activité récente)")
                    } else {
                        (dir_bytes, true, "Temporaire")
                    }
                } else {
                    (meta.len(), true, "Temporaire")
                };
                report.items.push(
                    Item::new(path, size, info, checked).with_modified(file_modified_ts(&meta)),
                );
                progress.emit(
                    report.scanned_count,
                    "Analyse des fichiers temporaires…",
                    None,
                );
            }
        }
        Err(e) => {
            report
                .skipped
                .push(SkippedEntry::new(temp_dir, format_io_error(&e)));
        }
    }

    progress.force(report.scanned_count, "Analyse des caches…", None);
    let mut seen = HashSet::new();
    for path in &ctx.cache_dirs {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            return report;
        }
        report.scanned_count += 1;
        let key = path.to_string_lossy().to_lowercase();
        if is_symlink_or_reparse_point(path) || is_protected_with(path, excluded_dirs, ctx) {
            continue;
        }
        let is_real_dir = fs::symlink_metadata(path)
            .map(|m| m.file_type().is_dir())
            .unwrap_or(false);
        if is_real_dir && seen.insert(key) {
            let size = dir_size(path, excluded_dirs, ctx, cancel);
            if size > 0 {
                report
                    .items
                    .push(Item::new(path.clone(), size, "Cache", true));
            }
        }
        progress.emit(report.scanned_count, "Analyse des caches…", None);
    }
    report
}

fn scan_clean_android(
    root: &Path,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    progress: &mut ProgressReporter<'_>,
) -> ScanReport {
    let mut report = ScanReport::default();
    progress.force(0, "Analyse du stockage Android…", Some(0.1));

    let mut walker = WalkDir::new(root)
        .follow_links(false)
        .max_depth(6)
        .min_depth(1)
        .into_iter();

    while let Some(res) = walker.next() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            return report;
        }
        report.scanned_count += 1;
        let entry = match res {
            Ok(e) => e,
            Err(e) => {
                let p = e
                    .path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| root.to_path_buf());
                let reason = e
                    .io_error()
                    .map(format_io_error)
                    .unwrap_or_else(|| e.to_string());
                report.skipped.push(SkippedEntry::new(p, reason));
                continue;
            }
        };
        let path = entry.path();
        if is_symlink_or_reparse_point(path) {
            if entry.file_type().is_dir() {
                walker.skip_current_dir();
            }
            continue;
        }
        let name_lower = entry.file_name().to_string_lossy().to_lowercase();
        let is_dir = entry.file_type().is_dir();

        if is_dir && matches!(name_lower.as_str(), ".ultimatecleanertrash" | ".trash" | ".git") {
            walker.skip_current_dir();
            continue;
        }
        // On laisse descendre dans `Android` pour atteindre `Android/media`, mais on bloque `data` / `obb` et exclusions.
        if is_protected_with(path, excluded_dirs, ctx) {
            let allow_descend = is_dir && matches!(name_lower.as_str(), "android" | "media");
            if is_dir && !allow_descend {
                walker.skip_current_dir();
            }
            continue;
        }

        progress.emit(report.scanned_count, "Analyse du stockage Android…", None);

        if is_dir {
            if name_lower == ".thumbnails" {
                let size = dir_size(path, excluded_dirs, ctx, cancel);
                if size > 0 {
                    let mod_ts = fs::symlink_metadata(path)
                        .ok()
                        .and_then(|m| file_modified_ts(&m));
                    report.items.push(
                        Item::new(path.to_path_buf(), size, "Cache miniatures", true)
                            .with_modified(mod_ts),
                    );
                }
                walker.skip_current_dir();
            }
            continue;
        }

        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let size = meta.len();
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let path_lower = path.to_string_lossy().replace('\\', "/").to_lowercase();
        let in_downloads =
            path_lower.contains("/download/") || path_lower.contains("/downloads/");

        let matched: Option<(&'static str, bool)> = match ext.as_str() {
            "crdownload" | "part" | "download" | "partial" => {
                Some(("Téléchargement incomplet", true))
            }
            "tmp" | "temp" | "chk" => Some(("Temporaire", true)),
            "log" | "dmp" | "tombstone" => Some(("Journal / crash", true)),
            "apk" | "xapk" | "apks" if in_downloads => Some(("Installateur APK", false)),
            _ => None,
        };

        if let Some((label, checked)) = matched {
            report.items.push(
                Item::new(path.to_path_buf(), size, label, checked)
                    .with_modified(file_modified_ts(&meta)),
            );
        }
    }

    report
}

fn scan_duplicates(
    folder: &Path,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    progress: &mut ProgressReporter<'_>,
) -> ScanReport {
    let mut skipped = Vec::new();

    progress.force(0, "Étape 1/3 : comparaison des tailles…", Some(0.05));
    let (files, scanned_count, cancelled) = files_in(
        folder,
        excluded_dirs,
        ctx,
        cancel,
        &mut skipped,
        progress,
        "Étape 1/3 : comparaison des tailles…",
    );
    if cancelled {
        return ScanReport {
            items: Vec::new(),
            skipped,
            cancelled: true,
            scanned_count,
        };
    }

    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (path, meta) in files {
        if meta.len() > 0 {
            by_size.entry(meta.len()).or_default().push(path);
        }
    }
    let size_candidates: Vec<(u64, Vec<PathBuf>)> = by_size
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .collect();
    let total_partial: usize = size_candidates.iter().map(|(_, p)| p.len()).sum();

    let mut done_partial = 0usize;
    let mut full_candidates: Vec<(u64, Vec<PathBuf>)> = Vec::new();
    let mut groups: Vec<(u64, Vec<PathBuf>)> = Vec::new();

    for (size, paths) in size_candidates {
        let mut by_partial: HashMap<blake3::Hash, Vec<PathBuf>> = HashMap::new();
        for path in paths {
            if cancel.load(Ordering::Relaxed) {
                return ScanReport {
                    items: Vec::new(),
                    skipped,
                    cancelled: true,
                    scanned_count,
                };
            }
            done_partial += 1;
            let frac = if total_partial > 0 {
                0.2 + 0.4 * (done_partial as f32 / total_partial as f32)
            } else {
                0.6
            };
            progress.emit(
                scanned_count,
                format!("Étape 2/3 : hash partiel ({done_partial}/{total_partial})…"),
                Some(frac),
            );
            match hash_partial(&path, size) {
                Ok(hash) => by_partial.entry(hash).or_default().push(path),
                Err(e) => skipped.push(SkippedEntry::new(path, format_io_error(&e))),
            }
        }
        for mut bucket in by_partial.into_values().filter(|g| g.len() > 1) {
            if size <= PARTIAL_HASH_THRESHOLD {
                bucket.sort_by_key(|p| fs::symlink_metadata(p).and_then(|m| m.modified()).ok());
                groups.push((size, bucket));
            } else {
                full_candidates.push((size, bucket));
            }
        }
    }

    let total_full: usize = full_candidates.iter().map(|(_, p)| p.len()).sum();
    let mut done_full = 0usize;
    for (size, paths) in full_candidates {
        let mut by_full: HashMap<blake3::Hash, Vec<PathBuf>> = HashMap::new();
        for path in paths {
            if cancel.load(Ordering::Relaxed) {
                return ScanReport {
                    items: Vec::new(),
                    skipped,
                    cancelled: true,
                    scanned_count,
                };
            }
            done_full += 1;
            let frac = if total_full > 0 {
                0.6 + 0.4 * (done_full as f32 / total_full as f32)
            } else {
                1.0
            };
            progress.emit(
                scanned_count,
                format!("Étape 3/3 : hash complet ({done_full}/{total_full})…"),
                Some(frac),
            );
            match hash_full(&path, cancel) {
                Ok(Some(hash)) => by_full.entry(hash).or_default().push(path),
                Ok(None) => {
                    return ScanReport {
                        items: Vec::new(),
                        skipped,
                        cancelled: true,
                        scanned_count,
                    };
                }
                Err(e) => skipped.push(SkippedEntry::new(path, format_io_error(&e))),
            }
        }
        for mut group in by_full.into_values().filter(|g| g.len() > 1) {
            group.sort_by_key(|p| fs::symlink_metadata(p).and_then(|m| m.modified()).ok());
            groups.push((size, group));
        }
    }

    groups.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut items = Vec::new();
    for (number, (size, group)) in groups.into_iter().enumerate() {
        let group_id = number + 1;
        for (i, path) in group.into_iter().enumerate() {
            let role = if i == 0 { "à garder" } else { "copie" };
            let modified = fs::symlink_metadata(&path)
                .ok()
                .and_then(|m| file_modified_ts(&m));
            items.push(
                Item::new(path, size, format!("Groupe {group_id} : {role}"), i > 0)
                    .with_group(group_id)
                    .with_modified(modified),
            );
        }
    }
    ScanReport {
        items,
        skipped,
        cancelled: false,
        scanned_count,
    }
}

fn scan_empty(
    folder: &Path,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    progress: &mut ProgressReporter<'_>,
) -> ScanReport {
    let mut report = ScanReport::default();
    for entry_res in WalkDir::new(folder)
        .follow_links(false)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| {
            if is_symlink_or_reparse_point(e.path()) {
                return e.file_type().is_symlink();
            }
            allowed_entry(e, excluded_dirs, ctx)
        })
    {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            return report;
        }
        report.scanned_count += 1;
        progress.emit(report.scanned_count, "Recherche d'éléments vides…", None);
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                let p = e
                    .path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| folder.to_path_buf());
                let reason = e
                    .io_error()
                    .map(format_io_error)
                    .unwrap_or_else(|| e.to_string());
                report.skipped.push(SkippedEntry::new(p, reason));
                continue;
            }
        };
        let path = entry.path();
        if is_protected_with(path, excluded_dirs, ctx) {
            continue;
        }
        let kind = entry.file_type();
        let label = if kind.is_symlink() && !path.exists() {
            "Lien cassé"
        } else if kind.is_dir()
            && fs::read_dir(path)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false)
        {
            "Dossier vide"
        } else if kind.is_file() && entry.metadata().map(|m| m.len() == 0).unwrap_or(false) {
            "Fichier vide"
        } else {
            continue;
        };
        report
            .items
            .push(Item::new(path.to_path_buf(), 0, label, false));
    }
    report
}

fn scan_dev(
    folder: &Path,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    progress: &mut ProgressReporter<'_>,
) -> ScanReport {
    let mut report = ScanReport::default();
    let mut walker = WalkDir::new(folder)
        .follow_links(false)
        .min_depth(1)
        .into_iter();
    while let Some(result) = walker.next() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            return report;
        }
        report.scanned_count += 1;
        progress.emit(report.scanned_count, "Analyse des projets…", None);
        let entry = match result {
            Ok(e) => e,
            Err(e) => {
                let p = e
                    .path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| folder.to_path_buf());
                let reason = e
                    .io_error()
                    .map(format_io_error)
                    .unwrap_or_else(|| e.to_string());
                report.skipped.push(SkippedEntry::new(p, reason));
                continue;
            }
        };
        let path = entry.path();
        if is_symlink_or_reparse_point(path) {
            walker.skip_current_dir();
            continue;
        }
        if !entry.file_type().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if is_system_protected_with(path, ctx)
            || is_protected_with(path, excluded_dirs, ctx)
            || matches!(
                name.as_str(),
                "appdata" | ".git" | ".ultimatecleanertrash" | ".trash"
            )
        {
            walker.skip_current_dir();
            continue;
        }
        let sibling = |file: &str| {
            path.parent()
                .map(|p| p.join(file).exists())
                .unwrap_or(false)
        };
        let found = match name.as_str() {
            "node_modules" => sibling("package.json"),
            "target" => sibling("Cargo.toml"),
            "venv" | ".venv" => path.join("pyvenv.cfg").exists(),
            "__pycache__" => true,
            _ => false,
        };
        if found {
            report.items.push(Item::new(
                path.to_path_buf(),
                dir_size(path, excluded_dirs, ctx, cancel),
                name,
                false,
            ));
            walker.skip_current_dir();
        }
    }
    report
}

fn scan_disk(
    folder: &Path,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    progress: &mut ProgressReporter<'_>,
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
    let collected: Vec<PathBuf> = entries
        .filter_map(|res| match res {
            Ok(e) => Some(e.path()),
            Err(e) => {
                report
                    .skipped
                    .push(SkippedEntry::new(folder.to_path_buf(), format_io_error(&e)));
                None
            }
        })
        .collect();
    let total = collected.len();

    for (idx, path) in collected.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            return report;
        }
        report.scanned_count = idx + 1;
        let frac = if total > 0 {
            Some(idx as f32 / total as f32)
        } else {
            None
        };
        progress.emit(
            report.scanned_count,
            format!("Calcul de la taille ({}/{total})…", idx + 1),
            frac,
        );
        if is_symlink_or_reparse_point(&path) {
            continue;
        }
        if let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_lowercase())
            && matches!(name.as_str(), ".ultimatecleanertrash" | ".trash")
        {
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
        let (size, label) = if meta.is_dir() {
            (dir_size(&path, excluded_dirs, ctx, cancel), "Dossier")
        } else {
            (meta.len(), "Fichier")
        };
        report
            .items
            .push(Item::new(path, size, label, false).with_modified(file_modified_ts(&meta)));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ActionKind;
    use crate::organize::{execute_organize, undo_organize_batch};
    use std::sync::atomic::AtomicU64;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempTestDir {
        path: PathBuf,
    }

    impl TempTestDir {
        fn new(label: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!(
                "ultimate_rust_cleaner_core_test_{pid}_{id}_{label}"
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn run_scan(options: &ScanOptions) -> ScanReport {
        let cancel = AtomicBool::new(false);
        let ctx = PlatformContext::default();
        scan(options, &ctx, &cancel, &mut |_, _, _| {})
    }

    #[test]
    fn test_scan_android_clean_targets_and_skips_protected() {
        let tmp = TempTestDir::new("android_clean");
        let root = tmp.path();
        fs::create_dir_all(root.join("Download")).unwrap();
        fs::create_dir_all(root.join("DCIM/.thumbnails")).unwrap();
        fs::create_dir_all(root.join("Android/data/com.example")).unwrap();
        fs::create_dir_all(root.join(".UltimateCleanerTrash/items")).unwrap();

        let partial = root.join("Download/video.mp4.crdownload");
        let apk = root.join("Download/app.apk");
        let log_file = root.join("Download/debug.log");
        let thumb_file = root.join("DCIM/.thumbnails/t1.jpg");
        let private_tmp = root.join("Android/data/com.example/secret.tmp");
        let trashed_tmp = root.join(".UltimateCleanerTrash/items/old.tmp");

        fs::write(&partial, b"partial").unwrap();
        fs::write(&apk, b"apkbytes").unwrap();
        fs::write(&log_file, b"logs").unwrap();
        fs::write(&thumb_file, b"thumbbytes").unwrap();
        fs::write(&private_tmp, b"hidden").unwrap();
        fs::write(&trashed_tmp, b"trashed").unwrap();

        let ctx = PlatformContext::android(
            root.to_path_buf(),
            root.join(".UltimateCleanerTrash"),
        );
        let opts = ScanOptions {
            tab: Tab::Clean,
            folder: root.to_path_buf(),
            min_mb: 100,
            days: 365,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        let cancel = AtomicBool::new(false);
        let report = scan(&opts, &ctx, &cancel, &mut |_, _, _| {});

        assert!(report.items.iter().any(|i| i.path == partial && i.checked));
        assert!(report.items.iter().any(|i| i.path == log_file && i.checked));
        assert!(
            report
                .items
                .iter()
                .any(|i| i.path == root.join("DCIM/.thumbnails") && i.checked)
        );
        assert!(report.items.iter().any(|i| i.path == apk && !i.checked));
        assert!(!report.items.iter().any(|i| i.path == private_tmp));
        assert!(!report.items.iter().any(|i| i.path == trashed_tmp));
    }

    #[test]
    fn test_scan_duplicates_small_files() {
        let tmp = TempTestDir::new("duplicates_small");
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        let c = tmp.path().join("c.txt");
        let empty = tmp.path().join("vide.txt");
        fs::write(&a, b"contenu identique pour doublon").unwrap();
        fs::write(&b, b"contenu identique pour doublon").unwrap();
        fs::write(&c, b"contenu different").unwrap();
        fs::write(&empty, b"").unwrap();

        let opts = ScanOptions {
            tab: Tab::Duplicates,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 1,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        let report = run_scan(&opts);
        assert_eq!(report.items.len(), 2);
        assert_eq!(report.items.iter().filter(|i| !i.checked).count(), 1);
        assert_eq!(report.items.iter().filter(|i| i.checked).count(), 1);
        assert!(report.items.iter().any(|i| i.info.contains("à garder")));
        assert!(report.items.iter().any(|i| i.info.contains("copie")));
        assert!(report.items.iter().all(|i| i.group_id == Some(1)));
    }

    #[test]
    fn test_scan_duplicates_three_stage_large_files() {
        let tmp = TempTestDir::new("duplicates_large");
        let size = 200 * 1024;
        let base = vec![7u8; size];
        let mut same_edges_diff_mid = base.clone();
        same_edges_diff_mid[100 * 1024] = 99;
        let mut diff_start = base.clone();
        diff_start[0] = 42;

        let dup1 = tmp.path().join("dup1.bin");
        let dup2 = tmp.path().join("dup2.bin");
        let mid_diff = tmp.path().join("mid_diff.bin");
        let edge_diff = tmp.path().join("edge_diff.bin");
        fs::write(&dup1, &base).unwrap();
        fs::write(&dup2, &base).unwrap();
        fs::write(&mid_diff, &same_edges_diff_mid).unwrap();
        fs::write(&edge_diff, &diff_start).unwrap();

        let opts = ScanOptions {
            tab: Tab::Duplicates,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 1,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        let report = run_scan(&opts);
        assert_eq!(report.items.len(), 2);
        assert!(report.items.iter().any(|i| i.path == dup1));
        assert!(report.items.iter().any(|i| i.path == dup2));
        assert!(!report.items.iter().any(|i| i.path == mid_diff));
        assert!(!report.items.iter().any(|i| i.path == edge_diff));
    }

    #[test]
    fn test_scan_cancellation() {
        let tmp = TempTestDir::new("cancel");
        for i in 0..5 {
            fs::write(tmp.path().join(format!("f{i}.txt")), b"hello").unwrap();
        }
        let cancel = AtomicBool::new(true);
        let ctx = PlatformContext::default();
        let opts = ScanOptions {
            tab: Tab::Old,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 0,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        let report = scan(&opts, &ctx, &cancel, &mut |_, _, _| {});
        assert!(report.cancelled);
    }

    #[test]
    fn test_dir_has_recent_entry() {
        let tmp = TempTestDir::new("temp_recent");
        let sub = tmp.path().join("sub");
        fs::create_dir(&sub).unwrap();
        let cancel = AtomicBool::new(false);
        let ctx = PlatformContext::default();
        assert!(!dir_has_recent_entry(
            &sub,
            Duration::from_secs(60),
            &[],
            &ctx,
            &cancel
        ));

        fs::write(sub.join("active.tmp"), b"en cours").unwrap();
        assert!(dir_has_recent_entry(
            &sub,
            Duration::from_secs(60),
            &[],
            &ctx,
            &cancel
        ));
    }

    #[test]
    fn test_scan_big_and_old_files() {
        let tmp = TempTestDir::new("big_old");
        let big = tmp.path().join("gros.bin");
        let small = tmp.path().join("petit.bin");
        fs::write(&big, vec![42u8; 2 * 1024 * 1024]).unwrap();
        fs::write(&small, b"petit").unwrap();

        let big_opts = ScanOptions {
            tab: Tab::Big,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 365,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        let big_report = run_scan(&big_opts);
        assert_eq!(big_report.items.len(), 1);
        assert_eq!(big_report.items[0].path, big);

        let old_opts = ScanOptions {
            tab: Tab::Old,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 1,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        assert!(run_scan(&old_opts).items.is_empty());

        let zero_days_opts = ScanOptions {
            days: 0,
            ..old_opts
        };
        assert_eq!(run_scan(&zero_days_opts).items.len(), 2);
    }

    #[test]
    fn test_scan_empty_items() {
        let tmp = TempTestDir::new("empty");
        let empty_dir = tmp.path().join("dossier_vide");
        let full_dir = tmp.path().join("dossier_plein");
        fs::create_dir(&empty_dir).unwrap();
        fs::create_dir(&full_dir).unwrap();
        let empty_file = full_dir.join("vide.txt");
        let non_empty_file = full_dir.join("plein.txt");
        fs::write(&empty_file, b"").unwrap();
        fs::write(&non_empty_file, b"ok").unwrap();

        let opts = ScanOptions {
            tab: Tab::Empty,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 1,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        let report = run_scan(&opts);
        assert_eq!(report.items.len(), 2);
        assert!(
            report
                .items
                .iter()
                .any(|i| i.path == empty_dir && i.info == "Dossier vide")
        );
        assert!(
            report
                .items
                .iter()
                .any(|i| i.path == empty_file && i.info == "Fichier vide")
        );
    }

    #[test]
    fn test_scan_dev_folders() {
        let tmp = TempTestDir::new("dev");

        let js_proj = tmp.path().join("app_js");
        fs::create_dir_all(js_proj.join("node_modules/pkg")).unwrap();
        fs::write(js_proj.join("package.json"), b"{}").unwrap();
        fs::write(js_proj.join("node_modules/pkg/index.js"), b"12345").unwrap();

        let rs_proj = tmp.path().join("app_rs");
        fs::create_dir_all(rs_proj.join("target/debug")).unwrap();
        fs::write(rs_proj.join("Cargo.toml"), b"[package]").unwrap();
        fs::write(rs_proj.join("target/debug/bin"), b"123456").unwrap();

        let py_proj = tmp.path().join("app_py");
        fs::create_dir_all(py_proj.join("venv")).unwrap();
        fs::write(py_proj.join("venv/pyvenv.cfg"), b"home = /usr").unwrap();

        let fake = tmp.path().join("faux");
        fs::create_dir_all(fake.join("target")).unwrap();

        let opts = ScanOptions {
            tab: Tab::Dev,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 1,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        let report = run_scan(&opts);
        assert_eq!(report.items.len(), 3);
        assert!(
            report
                .items
                .iter()
                .any(|i| i.path == js_proj.join("node_modules"))
        );
        assert!(
            report
                .items
                .iter()
                .any(|i| i.path == rs_proj.join("target"))
        );
        assert!(report.items.iter().any(|i| i.path == py_proj.join("venv")));
    }

    #[test]
    fn test_scan_disk_sizes() {
        let tmp = TempTestDir::new("disk");
        let sub = tmp.path().join("sous_dossier");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("a.bin"), vec![1u8; 500]).unwrap();
        fs::write(sub.join("b.bin"), vec![2u8; 300]).unwrap();
        fs::write(tmp.path().join("racine.bin"), vec![3u8; 200]).unwrap();

        let opts = ScanOptions {
            tab: Tab::Disk,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 1,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
        };
        let report = run_scan(&opts);
        assert_eq!(report.items.len(), 2);
        let dir_item = report.items.iter().find(|i| i.path == sub).unwrap();
        assert_eq!(dir_item.size, 800);
        assert_eq!(dir_item.info, "Dossier");
        let file_item = report
            .items
            .iter()
            .find(|i| i.path == tmp.path().join("racine.bin"))
            .unwrap();
        assert_eq!(file_item.size, 200);
        assert_eq!(file_item.info, "Fichier");
    }

    #[test]
    fn test_organize_and_undo() {
        let tmp = TempTestDir::new("organize");
        let photo = tmp.path().join("vacances.jpg");
        let doc = tmp.path().join("rapport.pdf");
        let code = tmp.path().join("main.rs");
        let hidden = tmp.path().join(".env");
        let sub = tmp.path().join("sous_dossier");
        fs::write(&photo, b"jpgdata").unwrap();
        fs::write(&doc, b"pdfdata").unwrap();
        fs::write(&code, b"fn main() {}").unwrap();
        fs::write(&hidden, b"SECRET=1").unwrap();
        fs::create_dir(&sub).unwrap();

        let cancel = AtomicBool::new(false);
        let ctx = PlatformContext::default();
        let scan_report = scan_organize(tmp.path(), false, &[], &[], &ctx, &cancel);
        assert_eq!(scan_report.items.len(), 3);
        assert!(!scan_report.items.iter().any(|i| i.path == hidden));

        let exec_report = execute_organize(scan_report.items, &[], &ctx);
        assert_eq!(exec_report.action_label, ActionKind::Organize.label());
        assert_eq!(exec_report.removed.len(), 3);
        assert!(tmp.path().join("Images/vacances.jpg").exists());
        assert!(tmp.path().join("Documents/rapport.pdf").exists());
        assert!(tmp.path().join("Code/main.rs").exists());
        assert!(hidden.exists());
        assert!(sub.exists());

        let batch = exec_report.undo_batch.expect("lot d'annulation attendu");
        assert_eq!(batch.moves.len(), 3);
        let undo_report = undo_organize_batch(batch);
        assert_eq!(undo_report.processed_count, 3);
        assert!(undo_report.skipped.is_empty());
        assert!(photo.exists());
        assert!(doc.exists());
        assert!(code.exists());
        assert!(!tmp.path().join("Images").exists());
        assert!(!tmp.path().join("Documents").exists());
        assert!(!tmp.path().join("Code").exists());
    }
}
