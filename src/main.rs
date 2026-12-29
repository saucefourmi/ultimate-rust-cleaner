// UltimateRustCleaner - Utilitaire de nettoyage, analyse et rangement de fichiers.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime};
use walkdir::WalkDir;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Clean,
    Duplicates,
    Big,
    Old,
    Empty,
    Dev,
    Disk,
    Organize,
    Startup,
    Shred,
}

const TABS: [(Tab, &str, &str); 10] = [
    (
        Tab::Clean,
        "Nettoyage",
        "Fichiers temporaires de plus de 24 h et caches. Ferme tes navigateurs avant.",
    ),
    (
        Tab::Duplicates,
        "Doublons",
        "Fichiers au contenu identique. Un exemplaire par groupe reste decoche.",
    ),
    (
        Tab::Big,
        "Gros fichiers",
        "Fichiers depassant la taille choisie.",
    ),
    (
        Tab::Old,
        "Fichiers oublies",
        "Fichiers non modifies depuis longtemps.",
    ),
    (
        Tab::Empty,
        "Elements vides",
        "Fichiers vides, dossiers vides et liens casses.",
    ),
    (
        Tab::Dev,
        "Developpement",
        "node_modules, target, venv et __pycache__ : ils peuvent etre regeneres.",
    ),
    (
        Tab::Disk,
        "Analyse du disque",
        "Taille de chaque element du dossier choisi.",
    ),
    (
        Tab::Organize,
        "Rangement",
        "Trie les fichiers du dossier par categorie, sans toucher aux sous-dossiers.",
    ),
    (
        Tab::Startup,
        "Demarrage",
        "Programmes lances au demarrage (consultation uniquement).",
    ),
    (
        Tab::Shred,
        "Destructeur",
        "Suppression DEFINITIVE. Efficacite non garantie sur un SSD.",
    ),
];

#[derive(Clone)]
struct Item {
    path: PathBuf,
    size: u64,
    info: String,
    checked: bool,
}

impl Item {
    fn new(path: PathBuf, size: u64, info: impl Into<String>, checked: bool) -> Self {
        Self {
            path,
            size,
            info: info.into(),
            checked,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Trash,
    Organize,
    Shred,
    EmptyBin,
}

type Moves = Vec<(PathBuf, PathBuf)>;

enum Msg {
    Items(Vec<Item>),
    Done {
        status: String,
        removed: Vec<PathBuf>,
        undo: Option<Moves>,
    },
}

#[derive(Clone)]
struct ScanOptions {
    tab: Tab,
    folder: PathBuf,
    min_mb: u64,
    days: u64,
    by_month: bool,
}

// ---------- Fonctions utilitaires ----------

fn human(size: u64) -> String {
    let units = ["o", "Ko", "Mo", "Go", "To"];
    let mut value = size as f64;
    let mut i = 0;
    while value >= 1024.0 && i < units.len() - 1 {
        value /= 1024.0;
        i += 1;
    }
    format!("{value:.1} {}", units[i])
}

fn is_protected(path: &Path) -> bool {
    if path.parent().is_none() || !path.is_absolute() {
        return true;
    }
    if let Some(home) = dirs::home_dir()
        && home.starts_with(path)
    {
        return true;
    }
    let text = path.to_string_lossy().to_lowercase().replace('\\', "/");
    if cfg!(windows) {
        let rest = text.split_once(":/").map(|x| x.1).unwrap_or(&text);
        let first = rest.split('/').next().unwrap_or("");
        [
            "windows",
            "program files",
            "program files (x86)",
            "programdata",
            "$recycle.bin",
            "system volume information",
            "recovery",
            "boot",
        ]
        .contains(&first)
            || rest == "users"
    } else {
        [
            "/bin",
            "/sbin",
            "/usr",
            "/etc",
            "/boot",
            "/dev",
            "/proc",
            "/sys",
            "/lib",
            "/lib64",
            "/system",
            "/library",
            "/applications",
            "/var/lib",
            "/opt",
            "/run/systemd",
        ]
        .iter()
        .any(|p| text == *p || text.starts_with(&format!("{p}/")))
    }
}

fn dir_size(path: &Path) -> u64 {
    WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

fn age(meta: &fs::Metadata) -> Duration {
    meta.modified()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .unwrap_or_default()
}

// Ignore les donnees d'applications et de projets lors des recherches.
fn allowed_entry(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 {
        return true;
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
    !(entry.file_type().is_dir() && skipped.contains(&name.as_str())) && !is_protected(entry.path())
}

fn files_in(folder: &Path) -> Vec<(PathBuf, fs::Metadata)> {
    WalkDir::new(folder)
        .into_iter()
        .filter_entry(allowed_entry)
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            Some((e.into_path(), meta))
        })
        .collect()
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

// ---------- Analyses ----------

fn scan(options: &ScanOptions) -> Vec<Item> {
    let mut items = match options.tab {
        Tab::Clean => scan_clean(),
        Tab::Duplicates => return scan_duplicates(&options.folder),
        Tab::Big => files_in(&options.folder)
            .into_iter()
            .filter(|(_, m)| m.len() >= options.min_mb * 1024 * 1024)
            .map(|(p, m)| Item::new(p, m.len(), "Gros fichier", false))
            .collect(),
        Tab::Old => files_in(&options.folder)
            .into_iter()
            .filter(|(_, m)| age(m).as_secs() >= options.days * 86400)
            .map(|(p, m)| {
                let days = age(&m).as_secs() / 86400;
                Item::new(p, m.len(), format!("{days} jours"), false)
            })
            .collect(),
        Tab::Empty => scan_empty(&options.folder),
        Tab::Dev => scan_dev(&options.folder),
        Tab::Disk => scan_disk(&options.folder),
        Tab::Organize => scan_organize(&options.folder, options.by_month),
        Tab::Startup => scan_startup(),
        Tab::Shred => Vec::new(),
    };
    items.sort_by_key(|a| std::cmp::Reverse(a.size));
    items
}

fn scan_clean() -> Vec<Item> {
    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(std::env::temp_dir()) {
        for entry in entries.filter_map(Result::ok) {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.file_type().is_symlink() || age(&meta) < Duration::from_secs(86400) {
                continue;
            }
            let path = entry.path();
            let size = if meta.is_dir() {
                dir_size(&path)
            } else {
                meta.len()
            };
            items.push(Item::new(path, size, "Temporaire", true));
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
    // Evite les repetitions sur les disques insensibles a la casse.
    let mut seen = std::collections::HashSet::new();
    for path in caches {
        let key = path.to_string_lossy().to_lowercase();
        let is_real_dir = fs::symlink_metadata(&path)
            .map(|m| m.file_type().is_dir())
            .unwrap_or(false);
        if is_real_dir && seen.insert(key) {
            let size = dir_size(&path);
            if size > 0 {
                items.push(Item::new(path, size, "Cache", true));
            }
        }
    }
    items
}

fn scan_duplicates(folder: &Path) -> Vec<Item> {
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (path, meta) in files_in(folder) {
        if meta.len() > 0 {
            by_size.entry(meta.len()).or_default().push(path);
        }
    }
    let mut groups: Vec<(u64, Vec<PathBuf>)> = Vec::new();
    for (size, paths) in by_size.into_iter().filter(|(_, p)| p.len() > 1) {
        let mut by_hash: HashMap<blake3::Hash, Vec<PathBuf>> = HashMap::new();
        for path in paths {
            if let Ok(hash) = hash_file(&path) {
                by_hash.entry(hash).or_default().push(path);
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
        for (i, path) in group.into_iter().enumerate() {
            let role = if i == 0 { "a garder" } else { "copie" };
            items.push(Item::new(
                path,
                size,
                format!("Groupe {} : {role}", number + 1),
                i > 0,
            ));
        }
    }
    items
}

fn scan_empty(folder: &Path) -> Vec<Item> {
    let mut items = Vec::new();
    for entry in WalkDir::new(folder)
        .min_depth(1)
        .into_iter()
        .filter_entry(allowed_entry)
        .filter_map(Result::ok)
    {
        let path = entry.path();
        let kind = entry.file_type();
        let label = if kind.is_symlink() && !path.exists() {
            "Lien casse"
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
        items.push(Item::new(path.to_path_buf(), 0, label, false));
    }
    items
}

fn scan_dev(folder: &Path) -> Vec<Item> {
    let mut items = Vec::new();
    let mut walker = WalkDir::new(folder).min_depth(1).into_iter();
    while let Some(result) = walker.next() {
        let Ok(entry) = result else { continue };
        if !entry.file_type().is_dir() {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if is_protected(path) || name == "appdata" || name == ".git" {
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
            items.push(Item::new(path.to_path_buf(), dir_size(path), name, false));
            walker.skip_current_dir();
        }
    }
    items
}

fn scan_disk(folder: &Path) -> Vec<Item> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            if meta.file_type().is_symlink() {
                return None;
            }
            let path = entry.path();
            let (size, label) = if meta.is_dir() {
                (dir_size(&path), "Dossier")
            } else {
                (meta.len(), "Fichier")
            };
            Some(Item::new(path, size, label, false))
        })
        .collect()
}

fn category(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" | "tif" | "tiff" => {
            "Images"
        }
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" => "Videos",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => "Musique",
        "pdf" | "doc" | "docx" | "odt" | "txt" | "rtf" | "md" | "epub" => "Documents",
        "xls" | "xlsx" | "ods" | "csv" => "Tableurs",
        "ppt" | "pptx" | "odp" => "Presentations",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" => "Archives",
        "exe" | "msi" | "dmg" | "deb" | "rpm" | "appimage" => "Installateurs",
        "rs" | "py" | "js" | "ts" | "html" | "css" | "c" | "cpp" | "java" | "json" => "Code",
        _ => "Autres",
    }
}

fn scan_organize(folder: &Path, by_month: bool) -> Vec<Item> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let Ok(meta) = entry.metadata() else { continue };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if !meta.file_type().is_file()
            || name.starts_with('.')
            || name == "desktop.ini"
            || name.ends_with(".lnk")
        {
            continue;
        }
        let path = entry.path();
        let mut target = category(&path).to_string();
        if by_month && let Ok(time) = meta.modified() {
            let date: chrono::DateTime<chrono::Local> = time.into();
            target = format!("{target}/{}", date.format("%Y-%m"));
        }
        items.push(Item::new(path, meta.len(), target, true));
    }
    items
}

fn scan_startup() -> Vec<Item> {
    let mut items = Vec::new();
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
                items.push(Item::new(entry.path(), 0, "Dossier de demarrage", false));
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
                        items.push(Item::new(PathBuf::from(line.trim()), 0, root, false));
                    }
                }
            }
        }
    }
    items
}

// ---------- Actions ----------

fn unique_path(path: PathBuf) -> PathBuf {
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
    let mut number = 1;
    loop {
        let candidate = path.with_file_name(format!("{stem} ({number}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
        number += 1;
    }
}

fn shred(path: &Path) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() {
        return Err(std::io::Error::other("fichier ordinaire requis"));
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
    Err("vide la corbeille depuis le Finder".into())
}

fn perform(action: Action, items: Vec<Item>) -> Msg {
    if action == Action::EmptyBin {
        let status = match empty_bin() {
            Ok(()) => "Corbeille videe.".to_string(),
            Err(e) => format!("Corbeille non videe : {e}"),
        };
        return Msg::Done {
            status,
            removed: Vec::new(),
            undo: None,
        };
    }
    let mut removed = Vec::new();
    let mut moves = Vec::new();
    let mut errors = 0;
    let mut last_error = String::new();
    let mut size = 0;
    for item in items {
        let result: Result<(), String> = if is_protected(&item.path) {
            Err("chemin protege".into())
        } else {
            match action {
                Action::Trash => trash::delete(&item.path).map_err(|e| e.to_string()),
                Action::Shred => shred(&item.path).map_err(|e| e.to_string()),
                Action::Organize => {
                    let parent = item.path.parent().unwrap_or(Path::new("."));
                    let folder = parent.join(&item.info);
                    let name = item.path.file_name().unwrap_or_default();
                    let target = unique_path(folder.join(name));
                    fs::create_dir_all(&folder)
                        .and_then(|_| fs::rename(&item.path, &target))
                        .map(|_| moves.push((item.path.clone(), target)))
                        .map_err(|e| e.to_string())
                }
                Action::EmptyBin => Ok(()),
            }
        };
        match result {
            Ok(()) => {
                size += item.size;
                removed.push(item.path);
            }
            Err(e) => {
                errors += 1;
                last_error = format!("{} : {e}", item.path.display());
            }
        }
    }
    let mut status = format!("{} element(s) traite(s), {}.", removed.len(), human(size));
    if errors > 0 {
        status += &format!(" {errors} echec(s), dernier : {last_error}");
    }
    let undo = (action == Action::Organize && !moves.is_empty()).then_some(moves);
    Msg::Done {
        status,
        removed,
        undo,
    }
}

fn undo_moves(moves: Moves) -> Msg {
    let mut failed = Vec::new();
    let mut restored = 0;
    for (original, current) in moves {
        if !original.exists() && fs::rename(&current, &original).is_ok() {
            restored += 1;
        } else {
            failed.push((original, current));
        }
    }
    let status = format!(
        "{restored} fichier(s) remis en place, {} echec(s).",
        failed.len()
    );
    Msg::Done {
        status,
        removed: Vec::new(),
        undo: Some(failed),
    }
}

fn format_csv(items: &[Item]) -> String {
    let mut csv = String::from("\u{feff}Chemin;Taille en octets;Information\n");
    for item in items {
        let name = item.path.to_string_lossy().replace('"', "\"\"");
        let info = item.info.replace('"', "\"\"");
        csv += &format!("\"{name}\";{};\"{info}\"\n", item.size);
    }
    csv
}

// ---------- Interface ----------

struct App {
    options: ScanOptions,
    items: Vec<Item>,
    receiver: Option<Receiver<Msg>>,
    status: String,
    confirm: Option<Action>,
    undo: Moves,
}

impl App {
    fn new() -> Self {
        let folder = dirs::download_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            options: ScanOptions {
                tab: Tab::Clean,
                folder,
                min_mb: 100,
                days: 365,
                by_month: false,
            },
            items: Vec::new(),
            receiver: None,
            status: "Pret. Clique sur Analyser.".into(),
            confirm: None,
            undo: Vec::new(),
        }
    }

    fn spawn(&mut self, status: &str, job: impl FnOnce() -> Msg + Send + 'static) {
        let (sender, receiver) = channel();
        self.receiver = Some(receiver);
        self.status = status.into();
        std::thread::spawn(move || {
            let _ = sender.send(job());
        });
    }

    fn start_scan(&mut self) {
        self.items.clear();
        let options = self.options.clone();
        self.spawn("Analyse en cours...", move || Msg::Items(scan(&options)));
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.receiver else {
            return;
        };
        match receiver.try_recv() {
            Ok(Msg::Items(items)) => {
                let total: u64 = items.iter().map(|i| i.size).sum();
                self.status = format!("{} element(s), {}.", items.len(), human(total));
                self.items = items;
                self.receiver = None;
            }
            Ok(Msg::Done {
                status,
                removed,
                undo,
            }) => {
                let removed: std::collections::HashSet<PathBuf> = removed.into_iter().collect();
                self.items.retain(|i| !removed.contains(&i.path));
                if let Some(undo) = undo {
                    self.undo = undo;
                }
                self.status = status;
                self.receiver = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            Err(_) => {
                self.status = "Operation interrompue par une erreur.".into();
                self.receiver = None;
            }
        }
    }

    fn export_csv(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("rapport.csv")
            .save_file()
        {
            let csv = format_csv(&self.items);
            self.status = match fs::write(path, csv) {
                Ok(()) => "Rapport exporte.".into(),
                Err(e) => format!("Export impossible : {e}"),
            };
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let tab = self.options.tab;
        if !matches!(tab, Tab::Clean | Tab::Startup | Tab::Shred) {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Choisir un dossier").clicked()
                    && let Some(folder) = rfd::FileDialog::new().pick_folder()
                {
                    self.options.folder = folder;
                    self.items.clear();
                }
                ui.label(self.options.folder.display().to_string());
            });
        }
        ui.horizontal_wrapped(|ui| {
            match tab {
                Tab::Big => {
                    ui.label("Taille minimale (Mo) :");
                    ui.add(egui::DragValue::new(&mut self.options.min_mb).range(1..=1_000_000));
                }
                Tab::Old => {
                    ui.label("Age minimal (jours) :");
                    ui.add(egui::DragValue::new(&mut self.options.days).range(1..=20_000));
                }
                Tab::Organize => {
                    if ui
                        .checkbox(&mut self.options.by_month, "Trier aussi par mois")
                        .changed()
                    {
                        self.items.clear();
                    }
                }
                _ => {}
            }
            if tab == Tab::Shred {
                if ui.button("Ajouter des fichiers").clicked() {
                    for path in rfd::FileDialog::new().pick_files().unwrap_or_default() {
                        if !self.items.iter().any(|i| i.path == path) {
                            let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                            self.items.push(Item::new(path, size, "A detruire", true));
                        }
                    }
                }
            } else if ui.button("Analyser").clicked() {
                self.start_scan();
            }
            if tab == Tab::Disk
                && ui.button("Dossier parent").clicked()
                && let Some(parent) = self.options.folder.parent().map(Path::to_path_buf)
            {
                self.options.folder = parent;
                self.start_scan();
            }
            if tab == Tab::Organize
                && !self.undo.is_empty()
                && ui.button("Annuler le rangement").clicked()
            {
                let moves = std::mem::take(&mut self.undo);
                self.items.clear();
                self.spawn("Annulation en cours...", move || undo_moves(moves));
            }
            if tab == Tab::Clean && ui.button("Vider la corbeille").clicked() {
                self.confirm = Some(Action::EmptyBin);
            }
        });
        if !self.items.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if tab != Tab::Startup {
                    if ui.button("Tout decocher").clicked() {
                        self.items.iter_mut().for_each(|i| i.checked = false);
                    }
                    // Pas de bouton "tout cocher" pour les doublons : on garde un original.
                    if tab != Tab::Duplicates && ui.button("Tout cocher").clicked() {
                        self.items.iter_mut().for_each(|i| i.checked = true);
                    }
                    let (label, action) = match tab {
                        Tab::Organize => ("Ranger la selection", Action::Organize),
                        Tab::Shred => ("Detruire definitivement", Action::Shred),
                        _ => ("Mettre a la corbeille", Action::Trash),
                    };
                    let selected = self.items.iter().any(|i| i.checked);
                    if ui.add_enabled(selected, egui::Button::new(label)).clicked() {
                        self.confirm = Some(action);
                    }
                }
                if ui.button("Exporter en CSV").clicked() {
                    self.export_csv();
                }
            });
        }
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        let tab = self.options.tab;
        let mut open = None;
        let height = ui.spacing().interact_size.y;
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show_rows(ui, height, self.items.len(), |ui, range| {
                for index in range {
                    let item = &mut self.items[index];
                    ui.horizontal(|ui| {
                        if tab != Tab::Startup {
                            ui.checkbox(&mut item.checked, "");
                            ui.monospace(format!("{:>10}", human(item.size)));
                        }
                        ui.label(format!("[{}]", item.info));
                        if tab == Tab::Disk
                            && item.info == "Dossier"
                            && ui.button("Ouvrir").clicked()
                        {
                            open = Some(item.path.clone());
                        }
                        ui.add(egui::Label::new(item.path.display().to_string()).extend());
                    });
                }
            });
        if let Some(folder) = open {
            self.options.folder = folder;
            self.start_scan();
        }
    }

    fn confirmation(&mut self, ctx: &egui::Context) {
        let Some(action) = self.confirm else { return };
        let count = self.items.iter().filter(|i| i.checked).count();
        let size: u64 = self
            .items
            .iter()
            .filter(|i| i.checked)
            .map(|i| i.size)
            .sum();
        let question = match action {
            Action::Trash => format!(
                "Mettre {count} element(s) ({}) a la corbeille ?",
                human(size)
            ),
            Action::Organize => format!("Deplacer {count} fichier(s) ?"),
            Action::Shred => format!("Detruire DEFINITIVEMENT {count} fichier(s) ?"),
            Action::EmptyBin => "Vider DEFINITIVEMENT toute la corbeille ?".into(),
        };
        egui::Window::new("Confirmation")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(question);
                ui.horizontal(|ui| {
                    if ui.button("Annuler").clicked() {
                        self.confirm = None;
                    }
                    if ui.button("Confirmer").clicked() {
                        self.confirm = None;
                        let selected: Vec<Item> =
                            self.items.iter().filter(|i| i.checked).cloned().collect();
                        self.spawn("Operation en cours...", move || perform(action, selected));
                    }
                });
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        let enabled = self.receiver.is_none() && self.confirm.is_none();

        egui::SidePanel::left("menu")
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("UltimateRustCleaner");
                ui.separator();
                ui.add_enabled_ui(enabled, |ui| {
                    for (tab, name, _) in TABS {
                        if ui.selectable_label(self.options.tab == tab, name).clicked()
                            && self.options.tab != tab
                        {
                            self.options.tab = tab;
                            self.items.clear();
                            self.status = "Pret.".into();
                        }
                    }
                });
            });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.receiver.is_some() {
                    ui.spinner();
                }
                ui.label(&self.status);
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some((_, name, help)) = TABS.iter().find(|t| t.0 == self.options.tab) {
                ui.heading(*name);
                ui.label(*help);
            }
            ui.separator();
            ui.add_enabled_ui(enabled, |ui| {
                self.controls(ui);
                ui.separator();
                self.list(ui);
            });
        });

        self.confirmation(ctx);
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "UltimateRustCleaner",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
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
            fs::create_dir_all(&path).expect("impossible de creer le dossier temporaire de test");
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
    fn test_human_sizes() {
        assert_eq!(human(0), "0.0 o");
        assert_eq!(human(1024), "1.0 Ko");
        assert_eq!(human(1024 * 1024), "1.0 Mo");
        assert_eq!(human(1024 * 1024 * 1024), "1.0 Go");
    }

    #[test]
    fn test_is_protected_paths() {
        assert!(is_protected(Path::new("relatif/fichier.txt")));
        if let Some(home) = dirs::home_dir() {
            assert!(is_protected(&home));
        }
        #[cfg(windows)]
        {
            assert!(is_protected(Path::new(r"C:\")));
            assert!(is_protected(Path::new(r"C:\Windows")));
            assert!(is_protected(Path::new(r"C:\Windows\System32")));
            assert!(is_protected(Path::new(r"C:\Program Files")));
            assert!(is_protected(Path::new(r"C:\Users")));
        }
        #[cfg(not(windows))]
        {
            assert!(is_protected(Path::new("/")));
            assert!(is_protected(Path::new("/etc")));
            assert!(is_protected(Path::new("/usr/bin")));
        }
        let tmp = TempTestDir::new("protected_check");
        let file = tmp.path().join("exemple.txt");
        assert!(!is_protected(&file));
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

        let items = scan_duplicates(tmp.path());
        assert_eq!(items.len(), 2);
        assert_eq!(items.iter().filter(|i| !i.checked).count(), 1);
        assert_eq!(items.iter().filter(|i| i.checked).count(), 1);
        assert!(items.iter().any(|i| i.info.contains("a garder")));
        assert!(items.iter().any(|i| i.info.contains("copie")));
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
        };
        let big_items = scan(&big_opts);
        assert_eq!(big_items.len(), 1);
        assert_eq!(big_items[0].path, big);

        let old_opts = ScanOptions {
            tab: Tab::Old,
            folder: tmp.path().to_path_buf(),
            min_mb: 1,
            days: 1,
            by_month: false,
        };
        assert!(scan(&old_opts).is_empty());

        let zero_days_opts = ScanOptions {
            days: 0,
            ..old_opts
        };
        assert_eq!(scan(&zero_days_opts).len(), 2);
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

        let items = scan_empty(tmp.path());
        assert_eq!(items.len(), 2);
        assert!(
            items
                .iter()
                .any(|i| i.path == empty_dir && i.info == "Dossier vide")
        );
        assert!(
            items
                .iter()
                .any(|i| i.path == empty_file && i.info == "Fichier vide")
        );
    }

    #[test]
    fn test_scan_dev_folders() {
        let tmp = TempTestDir::new("dev");

        // Projet JS valide
        let js_proj = tmp.path().join("app_js");
        fs::create_dir_all(js_proj.join("node_modules/pkg")).unwrap();
        fs::write(js_proj.join("package.json"), b"{}").unwrap();
        fs::write(js_proj.join("node_modules/pkg/index.js"), b"12345").unwrap();

        // Projet Rust valide
        let rs_proj = tmp.path().join("app_rs");
        fs::create_dir_all(rs_proj.join("target/debug")).unwrap();
        fs::write(rs_proj.join("Cargo.toml"), b"[package]").unwrap();
        fs::write(rs_proj.join("target/debug/bin"), b"123456").unwrap();

        // Environnement Python valide
        let py_proj = tmp.path().join("app_py");
        fs::create_dir_all(py_proj.join("venv")).unwrap();
        fs::write(py_proj.join("venv/pyvenv.cfg"), b"home = /usr").unwrap();

        // Faux dossier target sans Cargo.toml : ne doit pas etre detecte
        let fake = tmp.path().join("faux");
        fs::create_dir_all(fake.join("target")).unwrap();

        let items = scan_dev(tmp.path());
        assert_eq!(items.len(), 3);
        assert!(items.iter().any(|i| i.path == js_proj.join("node_modules")));
        assert!(items.iter().any(|i| i.path == rs_proj.join("target")));
        assert!(items.iter().any(|i| i.path == py_proj.join("venv")));
    }

    #[test]
    fn test_scan_disk_sizes() {
        let tmp = TempTestDir::new("disk");
        let sub = tmp.path().join("sous_dossier");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("a.bin"), vec![1u8; 500]).unwrap();
        fs::write(sub.join("b.bin"), vec![2u8; 300]).unwrap();
        fs::write(tmp.path().join("racine.bin"), vec![3u8; 200]).unwrap();

        let items = scan_disk(tmp.path());
        assert_eq!(items.len(), 2);
        let dir_item = items.iter().find(|i| i.path == sub).unwrap();
        assert_eq!(dir_item.size, 800);
        assert_eq!(dir_item.info, "Dossier");
        let file_item = items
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

        let items = scan_organize(tmp.path(), false);
        assert_eq!(items.len(), 3);
        assert!(!items.iter().any(|i| i.path == hidden));

        let Msg::Done { removed, undo, .. } = perform(Action::Organize, items) else {
            panic!("Msg::Done attendu");
        };
        assert_eq!(removed.len(), 3);
        assert!(tmp.path().join("Images/vacances.jpg").exists());
        assert!(tmp.path().join("Documents/rapport.pdf").exists());
        assert!(tmp.path().join("Code/main.rs").exists());
        assert!(hidden.exists());
        assert!(sub.exists());

        let moves = undo.expect("historique d'annulation attendu");
        assert_eq!(moves.len(), 3);
        let Msg::Done {
            undo: remaining, ..
        } = undo_moves(moves)
        else {
            panic!("Msg::Done attendu");
        };
        assert!(remaining.unwrap().is_empty());
        assert!(photo.exists());
        assert!(doc.exists());
        assert!(code.exists());
    }

    #[test]
    fn test_shred_and_protected_refusal() {
        let tmp = TempTestDir::new("shred");
        let secret = tmp.path().join("temporaire.txt");
        fs::write(&secret, b"donnees de test").unwrap();
        shred(&secret).unwrap();
        assert!(!secret.exists());

        // Verifie qu'un chemin protege est toujours refuse par perform
        let protected = Item::new(PathBuf::from("relatif/interdit.txt"), 10, "Test", true);
        let Msg::Done {
            removed, status, ..
        } = perform(Action::Trash, vec![protected])
        else {
            panic!("Msg::Done attendu");
        };
        assert!(removed.is_empty());
        assert!(status.contains("chemin protege"));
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
