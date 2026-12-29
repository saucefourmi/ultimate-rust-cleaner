use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::RiskLevel;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartupSource {
    UserRegistry,
    UserFolder,
    SystemRegistry,
}

impl StartupSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserRegistry => "Utilisateur (Registre)",
            Self::UserFolder => "Dossier Démarrage",
            Self::SystemRegistry => "Système (HKLM)",
        }
    }

    pub fn can_toggle_directly(self) -> bool {
        matches!(self, Self::UserRegistry | Self::UserFolder)
    }
}

#[derive(Clone, Debug)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub target_path: Option<PathBuf>,
    pub source: StartupSource,
    pub enabled: bool,
    pub risk: RiskLevel,
    pub reason: &'static str,
    pub file_path: Option<PathBuf>,
}

fn split_reg_line(line: &str, token: &str) -> Option<(String, String)> {
    let mut start = 0;
    while let Some(pos) = line[start..].find(token) {
        let idx = start + pos;
        let end = idx + token.len();
        let before_ok = idx > 0 && line[..idx].ends_with(|c: char| c.is_ascii_whitespace());
        let after_ok =
            end < line.len() && line[end..].starts_with(|c: char| c.is_ascii_whitespace());
        if before_ok && after_ok {
            let name = line[..idx].trim();
            let value = line[end..].trim();
            if !name.is_empty() && !value.is_empty() {
                return Some((name.to_string(), value.to_string()));
            }
        }
        start = end;
    }
    None
}

pub fn parse_reg_run_output(output: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    for line in output.lines() {
        let parsed =
            split_reg_line(line, "REG_EXPAND_SZ").or_else(|| split_reg_line(line, "REG_SZ"));
        if let Some(pair) = parsed {
            entries.push(pair);
        }
    }
    entries
}

pub fn parse_startup_approved_output(output: &str) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    for line in output.lines() {
        if let Some((name, hex)) = split_reg_line(line, "REG_BINARY") {
            let trimmed = hex.trim();
            if trimmed.len() >= 2
                && let Ok(first_byte) = u8::from_str_radix(&trimmed[..2], 16)
            {
                let enabled = (first_byte & 1) == 0;
                map.insert(name.to_lowercase(), enabled);
            }
        }
    }
    map
}

fn replace_env_var_ci(input: &str, var_name: &str) -> String {
    let needle = format!("%{}%", var_name.to_lowercase());
    let Ok(val) = std::env::var(var_name) else {
        return input.to_string();
    };
    let lower = input.to_lowercase();
    if !lower.contains(&needle) {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    while let Some(pos) = lower[cursor..].find(&needle) {
        let abs = cursor + pos;
        out.push_str(&input[cursor..abs]);
        out.push_str(&val);
        cursor = abs + needle.len();
    }
    out.push_str(&input[cursor..]);
    out
}

fn expand_windows_vars(command: &str) -> String {
    let mut expanded = command.trim().to_string();
    for var in [
        "windir",
        "systemroot",
        "programfiles(x86)",
        "programfiles",
        "localappdata",
        "appdata",
        "userprofile",
    ] {
        expanded = replace_env_var_ci(&expanded, var);
    }
    expanded
}

pub fn extract_executable_path(command: &str) -> Option<PathBuf> {
    let expanded = expand_windows_vars(command);
    if expanded.is_empty() {
        return None;
    }
    if let Some(rest) = expanded.strip_prefix('"') {
        let end = rest.find('"')?;
        let candidate = rest[..end].trim();
        return (!candidate.is_empty()).then(|| PathBuf::from(candidate));
    }

    let lower = expanded.to_lowercase();
    for ext in [".exe", ".bat", ".cmd", ".lnk", ".vbs", ".msc"] {
        let mut search_from = 0usize;
        while let Some(pos) = lower[search_from..].find(ext) {
            let end = search_from + pos + ext.len();
            let boundary_ok =
                end == lower.len() || lower[end..].starts_with(|c: char| c.is_ascii_whitespace());
            if boundary_ok {
                let candidate = expanded[..end].trim();
                return (!candidate.is_empty()).then(|| PathBuf::from(candidate));
            }
            search_from = end;
        }
    }

    let first = expanded.split_whitespace().next()?;
    (!first.is_empty()).then(|| PathBuf::from(first))
}

pub fn classify_startup_entry(
    name: &str,
    command: &str,
    source: StartupSource,
) -> (RiskLevel, &'static str) {
    let combined = format!("{name} {command}").to_lowercase();

    let caution_keywords = [
        "securityhealth",
        "defender",
        "msmpeng",
        r"windows\system32",
        "windows/system32",
        "avast",
        "avg",
        "kaspersky",
        "bitdefender",
        "eset",
        "malwarebytes",
        "norton",
        "mcafee",
        "realtek",
        "rthdvcpl",
        "igfx",
        "nvbackend",
        "nvidia",
        "radeon",
        "synaptics",
        "elan",
        "touchpad",
        "bluetooth",
        "icue",
        "armoury",
        "logioptions",
        "razer",
    ];
    if caution_keywords.iter().any(|kw| combined.contains(kw)) {
        return (
            RiskLevel::Caution,
            "Composant de sécurité ou pilote matériel : il est recommandé de le laisser activé.",
        );
    }

    let safe_keywords = [
        "steam",
        "epicgames",
        "discord",
        "spotify",
        "roblox",
        "edge",
        "chrome",
        "firefox",
        "brave",
        "opera",
        "updater",
        "updatechecker",
        "googleupdater",
        "onedrive",
        "nextcloud",
        "dropbox",
        "skype",
        "teams",
        "slack",
        "zoom",
        "virtual pet",
        "jellyfin",
        "obs",
        "twitch",
        "gog",
        "ubisoft",
        "uplay",
        "battle.net",
        "utorrent",
        "qbittorrent",
        "telegram",
        "whatsapp",
        "vlc",
        "adobe",
        "itunes",
        "gemini",
        "flow.launcher",
        "argus",
        "copilot",
    ];
    if safe_keywords.iter().any(|kw| combined.contains(kw)) {
        return (
            RiskLevel::Safe,
            "Application courante ou mise à jour : désactivable sans danger (le logiciel reste installé et utilisable à tout moment).",
        );
    }

    if source == StartupSource::SystemRegistry {
        (
            RiskLevel::Review,
            "Programme système (tous les utilisateurs) : vérifiez son utilité avant de le désactiver dans les Paramètres Windows.",
        )
    } else {
        (
            RiskLevel::Review,
            "Programme au démarrage : le désactiver ne le désinstalle pas, vérifiez juste s'il vous sert dès l'allumage.",
        )
    }
}

fn unique_dest_path(target_dir: &Path, file_name: &Path) -> PathBuf {
    let candidate = target_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = file_name
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "element".into());
    let ext = file_name
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for idx in 2..=10_000 {
        let next = target_dir.join(format!("{stem}_{idx}{ext}"));
        if !next.exists() {
            return next;
        }
    }
    candidate
}

pub fn toggle_folder_startup_entry(
    entry_path: &Path,
    currently_enabled: bool,
    active_dir: &Path,
    disabled_dir: &Path,
) -> Result<PathBuf, String> {
    let Some(file_name) = entry_path.file_name() else {
        return Err("Nom de fichier invalide.".into());
    };
    let dest_dir = if currently_enabled {
        disabled_dir
    } else {
        active_dir
    };
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Impossible de créer {} : {e}", dest_dir.display()))?;
    let dest = unique_dest_path(dest_dir, Path::new(file_name));
    fs::rename(entry_path, &dest)
        .map_err(|e| format!("Impossible de déplacer « {} » : {e}", entry_path.display()))?;
    Ok(dest)
}

fn user_startup_dir() -> Option<PathBuf> {
    let config = dirs::config_dir()?;
    if cfg!(windows) {
        Some(config.join("Microsoft/Windows/Start Menu/Programs/Startup"))
    } else {
        Some(config.join("autostart"))
    }
}

fn disabled_startup_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("UltimateRustCleaner").join("startup_disabled"))
}

fn read_folder_entries(dir: &Path, enabled: bool, out: &mut Vec<StartupEntry>) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.filter_map(Result::ok) {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let display_name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| file_name.clone());
        let command = path.display().to_string();
        let (risk, reason) =
            classify_startup_entry(&display_name, &command, StartupSource::UserFolder);
        out.push(StartupEntry {
            name: display_name,
            command,
            target_path: Some(path.clone()),
            source: StartupSource::UserFolder,
            enabled,
            risk,
            reason,
            file_path: Some(path),
        });
    }
}

#[cfg(windows)]
fn run_reg_query(key: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let output = std::process::Command::new("reg")
        .args(["query", key])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(windows)]
fn read_registry_entries(
    run_key: &str,
    approved_key: &str,
    source: StartupSource,
    out: &mut Vec<StartupEntry>,
) {
    let approved = run_reg_query(approved_key)
        .map(|raw| parse_startup_approved_output(&raw))
        .unwrap_or_default();
    let Some(raw_run) = run_reg_query(run_key) else {
        return;
    };
    for (name, command) in parse_reg_run_output(&raw_run) {
        let enabled = approved.get(&name.to_lowercase()).copied().unwrap_or(true);
        let target_path = extract_executable_path(&command);
        let (risk, reason) = classify_startup_entry(&name, &command, source);
        out.push(StartupEntry {
            name,
            command,
            target_path,
            source,
            enabled,
            risk,
            reason,
            file_path: None,
        });
    }
}

pub fn list_startup_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();

    if let Some(dir) = user_startup_dir() {
        read_folder_entries(&dir, true, &mut entries);
    }
    if let Some(dir) = disabled_startup_dir() {
        read_folder_entries(&dir, false, &mut entries);
    }

    #[cfg(windows)]
    {
        read_registry_entries(
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
            StartupSource::UserRegistry,
            &mut entries,
        );
        read_registry_entries(
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Run",
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
            StartupSource::SystemRegistry,
            &mut entries,
        );
    }

    entries.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| {
                b.source
                    .can_toggle_directly()
                    .cmp(&a.source.can_toggle_directly())
            })
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

pub fn toggle_startup_entry(entry: &StartupEntry) -> Result<String, String> {
    match entry.source {
        StartupSource::SystemRegistry => Err(
            "Programme système (HKLM) : cliquez sur « Paramètres Windows » pour le gérer en toute sécurité."
                .into(),
        ),
        StartupSource::UserFolder => {
            let Some(file_path) = &entry.file_path else {
                return Err("Chemin du raccourci introuvable.".into());
            };
            let Some(active_dir) = user_startup_dir() else {
                return Err("Dossier Démarrage introuvable.".into());
            };
            let Some(disabled_dir) = disabled_startup_dir() else {
                return Err("Dossier de sauvegarde introuvable.".into());
            };
            toggle_folder_startup_entry(file_path, entry.enabled, &active_dir, &disabled_dir)?;
            if entry.enabled {
                Ok(format!(
                    "« {} » désactivé au démarrage (réactivable en un clic).",
                    entry.name
                ))
            } else {
                Ok(format!("« {} » réactivé au démarrage.", entry.name))
            }
        }
        StartupSource::UserRegistry => {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let hex = if entry.enabled {
                    "030000000000000000000000"
                } else {
                    "020000000000000000000000"
                };
                let output = std::process::Command::new("reg")
                    .args([
                        "add",
                        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
                        "/v",
                        &entry.name,
                        "/t",
                        "REG_BINARY",
                        "/d",
                        hex,
                        "/f",
                    ])
                    .creation_flags(0x0800_0000)
                    .output()
                    .map_err(|e| format!("Impossible d'exécuter reg.exe : {e}"))?;
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    let detail = if stderr.is_empty() {
                        "Accès refusé ou erreur registre.".to_string()
                    } else {
                        stderr
                    };
                    return Err(format!(
                        "Impossible de modifier « {} » : {detail}",
                        entry.name
                    ));
                }
                if entry.enabled {
                    Ok(format!(
                        "« {} » désactivé au démarrage (réactivable en un clic).",
                        entry.name
                    ))
                } else {
                    Ok(format!("« {} » réactivé au démarrage.", entry.name))
                }
            }
            #[cfg(not(windows))]
            {
                Err("La gestion des entrées de registre est réservée à Windows.".into())
            }
        }
    }
}

pub fn open_windows_startup_settings() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", "ms-settings:startupapps"])
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| format!("Impossible d'ouvrir les Paramètres Windows : {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Disponible uniquement sous Windows.".into())
    }
}

pub fn open_task_manager() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("taskmgr")
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| format!("Impossible d'ouvrir le Gestionnaire des tâches : {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Disponible uniquement sous Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "urc_startup_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_parse_reg_run_and_approved_outputs() {
        let run_sample = r#"
HKEY_LOCAL_MACHINE\Software\Microsoft\Windows\CurrentVersion\Run
    SecurityHealth    REG_EXPAND_SZ    %windir%\system32\SecurityHealthSystray.exe
    Virtual Pet    REG_SZ    "C:\Program Files\ASUS\Virtual Pet\Virtual Pet.exe" /startup
    MTPW    REG_SZ    "C:\Program Files\MiniTool Partition Wizard 14\updatechecker.exe"
"#;
        let parsed = parse_reg_run_output(run_sample);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].0, "SecurityHealth");
        assert_eq!(parsed[0].1, r"%windir%\system32\SecurityHealthSystray.exe");
        assert_eq!(parsed[1].0, "Virtual Pet");
        assert_eq!(
            parsed[1].1,
            r#""C:\Program Files\ASUS\Virtual Pet\Virtual Pet.exe" /startup"#
        );

        let approved_sample = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run
    Steam    REG_BINARY    030000008476B164783CDD01
    Flow.Launcher    REG_BINARY    020000000000000000000000
    Virtual Pet    REG_BINARY    030000000000000000000000
"#;
        let approved = parse_startup_approved_output(approved_sample);
        assert_eq!(approved.get("steam"), Some(&false));
        assert_eq!(approved.get("flow.launcher"), Some(&true));
        assert_eq!(approved.get("virtual pet"), Some(&false));
    }

    #[test]
    fn test_extract_executable_path_quoted_and_unquoted() {
        let quoted = extract_executable_path(
            r#""C:\Program Files\ASUS\Virtual Pet\Virtual Pet.exe" /startup"#,
        );
        assert_eq!(
            quoted,
            Some(PathBuf::from(
                r"C:\Program Files\ASUS\Virtual Pet\Virtual Pet.exe"
            ))
        );

        let unquoted = extract_executable_path(r"C:\Tools\helper.exe --background");
        assert_eq!(unquoted, Some(PathBuf::from(r"C:\Tools\helper.exe")));

        let unquoted_spaces = extract_executable_path(r"C:\My Apps\my tool.exe /min");
        assert_eq!(
            unquoted_spaces,
            Some(PathBuf::from(r"C:\My Apps\my tool.exe"))
        );
    }

    #[test]
    fn test_classify_startup_entry_levels() {
        assert_eq!(
            classify_startup_entry(
                "SecurityHealth",
                r"C:\Windows\system32\SecurityHealthSystray.exe",
                StartupSource::SystemRegistry
            )
            .0,
            RiskLevel::Caution
        );
        assert_eq!(
            classify_startup_entry(
                "Realtek HD Audio",
                r"C:\Program Files\Realtek\RtkNGUI64.exe",
                StartupSource::SystemRegistry
            )
            .0,
            RiskLevel::Caution
        );
        assert_eq!(
            classify_startup_entry(
                "Steam",
                r#""C:\Program Files (x86)\Steam\steam.exe" -silent"#,
                StartupSource::UserRegistry
            )
            .0,
            RiskLevel::Safe
        );
        assert_eq!(
            classify_startup_entry(
                "Discord",
                r"C:\Users\simon\AppData\Local\Discord\Update.exe",
                StartupSource::UserRegistry
            )
            .0,
            RiskLevel::Safe
        );
        assert_eq!(
            classify_startup_entry(
                "MTPW",
                r#""C:\Program Files\MiniTool\updatechecker.exe""#,
                StartupSource::SystemRegistry
            )
            .0,
            RiskLevel::Safe
        );
        assert_eq!(
            classify_startup_entry(
                "MonOutilInconnu",
                r"C:\Custom\outil.exe",
                StartupSource::UserRegistry
            )
            .0,
            RiskLevel::Review
        );
    }

    #[test]
    fn test_toggle_folder_startup_entry_roundtrip() {
        let base = temp_dir("folder_toggle");
        let active = base.join("active");
        let disabled = base.join("disabled");
        fs::create_dir_all(&active).unwrap();

        let shortcut = active.join("MonApp.lnk");
        fs::write(&shortcut, b"raccourci test").unwrap();

        let disabled_path =
            toggle_folder_startup_entry(&shortcut, true, &active, &disabled).unwrap();
        assert!(!shortcut.exists());
        assert!(disabled_path.exists());
        assert!(disabled_path.starts_with(&disabled));

        let restored_path =
            toggle_folder_startup_entry(&disabled_path, false, &active, &disabled).unwrap();
        assert!(!disabled_path.exists());
        assert!(restored_path.exists());
        assert_eq!(restored_path, shortcut);

        let _ = fs::remove_dir_all(&base);
    }
}
