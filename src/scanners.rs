use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use walkdir::WalkDir;

use crate::models::{
    Item, ScanOptions, ScanReport, SkippedEntry, Tab, file_modified_ts, format_io_error,
};
use crate::organize::scan_organize;
use crate::safety::{is_protected, is_symlink_or_reparse_point, is_system_protected};

pub fn dir_size(path: &Path, excluded_dirs: &[PathBuf]) -> u64 {
    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || (!is_symlink_or_reparse_point(e.path())
                    && !is_protected(e.path(), excluded_dirs))
        })
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

pub fn age(meta: &fs::Metadata) -> Duration {
    meta.modified()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .unwrap_or_default()
}

fn allowed_entry(entry: &walkdir::DirEntry, excluded_dirs: &[PathBuf]) -> bool {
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
    ];
    !(entry.file_type().is_dir() && skipped.contains(&name.as_str()))
        && !is_protected(entry.path(), excluded_dirs)
}

fn files_in(
    folder: &Path,
    excluded_dirs: &[PathBuf],
    skipped: &mut Vec<SkippedEntry>,
) -> Vec<(PathBuf, fs::Metadata)> {
    let mut files = Vec::new();
    for entry_res in WalkDir::new(folder)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| allowed_entry(e, excluded_dirs))
    {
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
            continue;
        }
        match entry.metadata() {
            Ok(meta) => files.push((entry.into_path(), meta)),
            Err(e) => {
                let reason = e
                    .io_error()
                    .map(format_io_error)
                    .unwrap_or_else(|| e.to_string());
                skipped.push(SkippedEntry::new(entry.into_path(), reason));
            }
        }
    }
    files
}

fn hash_file(path: &Path) -> std::io::Result<blake3::Hash> {
    let mut file = fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0u8; 128 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(hasher.finalize());
        }
        hasher.update(&buffer[..n]);
    }
}

pub fn scan(options: &ScanOptions) -> ScanReport {
    let mut report = match options.tab {
        Tab::Clean => scan_clean(&options.excluded_dirs),
        Tab::Duplicates => return scan_duplicates(&options.folder, &options.excluded_dirs),
        Tab::Big => {
            let mut skipped = Vec::new();
            let threshold = options.min_mb.saturating_mul(1024 * 1024);
            let items = files_in(&options.folder, &options.excluded_dirs, &mut skipped)
                .into_iter()
                .filter(|(_, m)| m.len() >= threshold)
                .map(|(p, m)| {
                    Item::new(p, m.len(), "Gros fichier", false).with_modified(file_modified_ts(&m))
                })
                .collect();
            ScanReport { items, skipped }
        }
        Tab::Old => {
            let mut skipped = Vec::new();
            let min_age = options.days.saturating_mul(86400);
            let items = files_in(&options.folder, &options.excluded_dirs, &mut skipped)
                .into_iter()
                .filter(|(_, m)| age(m).as_secs() >= min_age)
                .map(|(p, m)| {
                    let days = age(&m).as_secs() / 86400;
                    Item::new(p, m.len(), format!("{days} jours"), false)
                        .with_modified(file_modified_ts(&m))
                })
                .collect();
            ScanReport { items, skipped }
        }
        Tab::Empty => scan_empty(&options.folder, &options.excluded_dirs),
        Tab::Dev => scan_dev(&options.folder, &options.excluded_dirs),
        Tab::Disk => scan_disk(&options.folder, &options.excluded_dirs),
        Tab::Organize => scan_organize(&options.folder, options.by_month, &options.excluded_dirs),
        Tab::Startup => scan_startup(),
        Tab::Shred => ScanReport::default(),
    };
    report.items.sort_by_key(|a| std::cmp::Reverse(a.size));
    report
}

fn scan_clean(excluded_dirs: &[PathBuf]) -> ScanReport {
    let mut report = ScanReport::default();
    let temp_dir = std::env::temp_dir();
    match fs::read_dir(&temp_dir) {
        Ok(entries) => {
            for entry_res in entries {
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
                if age(&meta) < Duration::from_secs(86400) {
                    continue;
                }
                let size = if meta.is_dir() {
                    dir_size(&path, excluded_dirs)
                } else {
                    meta.len()
                };
                report.items.push(
                    Item::new(path, size, "Temporaire", true)
                        .with_modified(file_modified_ts(&meta)),
                );
            }
        }
        Err(e) => {
            report
                .skipped
                .push(SkippedEntry::new(temp_dir, format_io_error(&e)));
        }
    }

    let mut caches: Vec<PathBuf> = Vec::new();
    if let Some(base) = dirs::cache_dir() {
        if cfg!(windows) {
            for browser in [
                "Google/Chrome/User Data",
                "Microsoft/Edge/User Data",
                "BraveSoftware/Brave-Browser/User Data",
            ] {
                if let Ok(profiles) = fs::read_dir(base.join(browser)) {
                    for profile in profiles.filter_map(Result::ok) {
                        for name in ["Cache", "Code Cache", "GPUCache"] {
                            caches.push(profile.path().join(name));
                        }
                    }
                }
            }
            for name in ["pip/Cache", "npm-cache", "D3DSCache", "CrashDumps"] {
                caches.push(base.join(name));
            }
            if let Some(roaming) = dirs::config_dir() {
                for name in [
                    "discord/Cache",
                    "discord/Code Cache",
                    "Code/Cache",
                    "Code/CachedData",
                ] {
                    caches.push(roaming.join(name));
                }
            }
        } else {
            for name in [
                "google-chrome",
                "chromium",
                "Google/Chrome",
                "BraveSoftware",
                "microsoft-edge",
                "Microsoft Edge",
                "thumbnails",
                "pip",
            ] {
                caches.push(base.join(name));
            }
        }
        for firefox in [
            "Mozilla/Firefox/Profiles",
            "mozilla/firefox",
            "Firefox/Profiles",
        ] {
            if let Ok(profiles) = fs::read_dir(base.join(firefox)) {
                caches.extend(
                    profiles
                        .filter_map(Result::ok)
                        .map(|p| p.path().join("cache2")),
                );
            }
        }
    }

    let mut seen = HashSet::new();
    for path in caches {
        let key = path.to_string_lossy().to_lowercase();
        if is_symlink_or_reparse_point(&path) || is_protected(&path, excluded_dirs) {
            continue;
        }
        let is_real_dir = fs::symlink_metadata(&path)
            .map(|m| m.file_type().is_dir())
            .unwrap_or(false);
        if is_real_dir && seen.insert(key) {
            let size = dir_size(&path, excluded_dirs);
            if size > 0 {
                report.items.push(Item::new(path, size, "Cache", true));
            }
        }
    }
    report
}

pub fn scan_duplicates(folder: &Path, excluded_dirs: &[PathBuf]) -> ScanReport {
    let mut skipped = Vec::new();
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (path, meta) in files_in(folder, excluded_dirs, &mut skipped) {
        if meta.len() > 0 {
            by_size.entry(meta.len()).or_default().push(path);
        }
    }
    let mut groups: Vec<(u64, Vec<PathBuf>)> = Vec::new();
    for (size, paths) in by_size.into_iter().filter(|(_, p)| p.len() > 1) {
        let mut by_hash: HashMap<blake3::Hash, Vec<PathBuf>> = HashMap::new();
        for path in paths {
            match hash_file(&path) {
                Ok(hash) => by_hash.entry(hash).or_default().push(path),
                Err(e) => skipped.push(SkippedEntry::new(path, format_io_error(&e))),
            }
        }
        for mut group in by_hash.into_values().filter(|g| g.len() > 1) {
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
    ScanReport { items, skipped }
}

pub fn scan_empty(folder: &Path, excluded_dirs: &[PathBuf]) -> ScanReport {
    let mut report = ScanReport::default();
    for entry_res in WalkDir::new(folder)
        .follow_links(false)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| {
            // Garde les liens cassés visibles mais ne descend pas dans les liens/jonctions.
            if is_symlink_or_reparse_point(e.path()) {
                return e.file_type().is_symlink();
            }
            allowed_entry(e, excluded_dirs)
        })
    {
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
        if is_protected(path, excluded_dirs) {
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

pub fn scan_dev(folder: &Path, excluded_dirs: &[PathBuf]) -> ScanReport {
    let mut report = ScanReport::default();
    let mut walker = WalkDir::new(folder)
        .follow_links(false)
        .min_depth(1)
        .into_iter();
    while let Some(result) = walker.next() {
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
        if is_system_protected(path)
            || is_protected(path, excluded_dirs)
            || name == "appdata"
            || name == ".git"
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
                dir_size(path, excluded_dirs),
                name,
                false,
            ));
            walker.skip_current_dir();
        }
    }
    report
}

pub fn scan_disk(folder: &Path, excluded_dirs: &[PathBuf]) -> ScanReport {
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
        if is_symlink_or_reparse_point(&path) {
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
            (dir_size(&path, excluded_dirs), "Dossier")
        } else {
            (meta.len(), "Fichier")
        };
        report
            .items
            .push(Item::new(path, size, label, false).with_modified(file_modified_ts(&meta)));
    }
    report
}

fn scan_startup() -> ScanReport {
    let mut report = ScanReport::default();
    let mut folders = Vec::new();
    if let Some(config) = dirs::config_dir() {
        folders.push(config.join("autostart"));
        folders.push(config.join("Microsoft/Windows/Start Menu/Programs/Startup"));
    }
    if let Some(home) = dirs::home_dir() {
        folders.push(home.join("Library/LaunchAgents"));
    }
    for folder in folders {
        if let Ok(entries) = fs::read_dir(folder) {
            for entry in entries.filter_map(Result::ok) {
                report
                    .items
                    .push(Item::new(entry.path(), 0, "Dossier de démarrage", false));
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for root in ["HKCU", "HKLM"] {
            let key = format!("{root}\\Software\\Microsoft\\Windows\\CurrentVersion\\Run");
            let output = std::process::Command::new("reg")
                .args(["query", key.as_str()])
                .creation_flags(0x0800_0000)
                .output();
            if let Ok(output) = output {
                for line in String::from_utf8_lossy(&output.stdout).lines() {
                    if line.contains("REG_") {
                        report
                            .items
                            .push(Item::new(PathBuf::from(line.trim()), 0, root, false));
                    }
                }
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ActionKind;
    use crate::organize::{execute_organize, undo_organize_batch};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempTestDir {
        path: PathBuf,
    }

    impl TempTestDir {
        fn new(label: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let path =
                std::env::temp_dir().join(format!("ultimate_rust_cleaner_test_{pid}_{id}_{label}"));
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

    #[test]
    fn test_scan_duplicates_by_hash() {
        let tmp = TempTestDir::new("duplicates");
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        let c = tmp.path().join("c.txt");
        let empty = tmp.path().join("vide.txt");
        fs::write(&a, b"contenu identique pour doublon").unwrap();
        fs::write(&b, b"contenu identique pour doublon").unwrap();
        fs::write(&c, b"contenu different").unwrap();
        fs::write(&empty, b"").unwrap();

        let report = scan_duplicates(tmp.path(), &[]);
        assert_eq!(report.items.len(), 2);
        assert_eq!(report.items.iter().filter(|i| !i.checked).count(), 1);
        assert_eq!(report.items.iter().filter(|i| i.checked).count(), 1);
        assert!(report.items.iter().any(|i| i.info.contains("à garder")));
        assert!(report.items.iter().any(|i| i.info.contains("copie")));
        assert!(report.items.iter().all(|i| i.group_id == Some(1)));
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
            excluded_dirs: Vec::new(),
        };
        let big_report = scan(&big_opts);
        assert_eq!(big_report.items.len(), 1);
        assert_eq!(big_report.items[0].path, big);

        let old_opts = ScanOptions {
            tab: Tab::Old,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 1,
            by_month: false,
            excluded_dirs: Vec::new(),
        };
        assert!(scan(&old_opts).items.is_empty());

        let zero_days_opts = ScanOptions {
            days: 0,
            ..old_opts
        };
        assert_eq!(scan(&zero_days_opts).items.len(), 2);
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

        let report = scan_empty(tmp.path(), &[]);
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

        let report = scan_dev(tmp.path(), &[]);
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

        let report = scan_disk(tmp.path(), &[]);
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

        let scan_report = scan_organize(tmp.path(), false, &[]);
        assert_eq!(scan_report.items.len(), 3);
        assert!(!scan_report.items.iter().any(|i| i.path == hidden));

        let exec_report = execute_organize(scan_report.items, &[]);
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
