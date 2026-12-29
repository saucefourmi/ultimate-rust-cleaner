use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::models::{Item, SkippedEntry};

fn strip_windows_verbatim(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    }
}

pub fn normalize_lexical(path: &Path) -> Option<PathBuf> {
    let raw = strip_windows_verbatim(&path.to_string_lossy());
    let cleaned = Path::new(&raw);
    if !cleaned.is_absolute() {
        return None;
    }

    let mut out = PathBuf::new();
    let mut normal_depth = 0usize;
    for comp in cleaned.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if normal_depth == 0 {
                    return None;
                }
                out.pop();
                normal_depth -= 1;
            }
            Component::Normal(part) => {
                out.push(part);
                normal_depth += 1;
            }
        }
    }
    Some(out)
}

pub fn normalized_key(path: &Path) -> Option<String> {
    let norm = normalize_lexical(path)?;
    let mut text = norm.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        text = text.to_lowercase();
    }
    while text.len() > 1 && text.ends_with('/') {
        if cfg!(windows) && text.len() == 3 && text.ends_with(":/") {
            break;
        }
        text.pop();
    }
    Some(text)
}

pub fn is_symlink_or_reparse_point(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

pub fn is_system_protected(path: &Path) -> bool {
    let Some(key) = normalized_key(path) else {
        return true;
    };

    if key == "/" || (cfg!(windows) && key.len() == 3 && key.ends_with(":/")) {
        return true;
    }

    if let Some(home) = dirs::home_dir()
        && let Some(home_key) = normalized_key(&home)
    {
        let key_trim = key.trim_end_matches('/');
        let home_trim = home_key.trim_end_matches('/');
        if home_trim == key_trim || home_trim.starts_with(&format!("{key_trim}/")) {
            return true;
        }
        // Protège les conteneurs système directs du profil sans bloquer les caches/enfants %TEMP% ciblés.
        for container in [
            "appdata",
            "appdata/local",
            "appdata/roaming",
            "appdata/locallow",
            "appdata/local/temp",
        ] {
            if key_trim == format!("{home_trim}/{container}") {
                return true;
            }
        }
    }

    if cfg!(windows) {
        let rest = key.split_once(":/").map(|x| x.1).unwrap_or(&key);
        let first = rest.split('/').next().unwrap_or("");
        let protected_roots = [
            "windows",
            "program files",
            "program files (x86)",
            "programdata",
            "$recycle.bin",
            "system volume information",
            "recovery",
            "boot",
            "perflogs",
        ];
        if protected_roots.contains(&first) {
            return true;
        }
        if rest == "users"
            || rest == "users/public"
            || rest == "users/default"
            || rest.starts_with("users/default/")
        {
            return true;
        }
        false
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
        .any(|p| key == *p || key.starts_with(&format!("{p}/")))
    }
}

pub fn is_user_excluded(path: &Path, excluded_dirs: &[PathBuf]) -> bool {
    let Some(path_key) = normalized_key(path) else {
        return false;
    };
    let path_trim = path_key.trim_end_matches('/');
    for excluded in excluded_dirs {
        if let Some(excl_key) = normalized_key(excluded) {
            let excl_trim = excl_key.trim_end_matches('/');
            if excl_trim.is_empty() {
                continue;
            }
            if path_trim == excl_trim || path_trim.starts_with(&format!("{excl_trim}/")) {
                return true;
            }
        }
    }
    false
}

pub fn is_protected(path: &Path, excluded_dirs: &[PathBuf]) -> bool {
    is_system_protected(path) || is_user_excluded(path, excluded_dirs)
}

pub fn enforce_group_survivor(
    selected: Vec<Item>,
    group_totals: &HashMap<usize, usize>,
) -> (Vec<Item>, Vec<SkippedEntry>) {
    let mut selected_counts: HashMap<usize, usize> = HashMap::new();
    for item in &selected {
        if let Some(gid) = item.group_id {
            *selected_counts.entry(gid).or_insert(0) += 1;
        }
    }

    let mut groups_needing_survivor: HashSet<usize> = HashSet::new();
    for (gid, count) in selected_counts {
        let total = group_totals.get(&gid).copied().unwrap_or(count);
        if total <= 1 || count >= total {
            groups_needing_survivor.insert(gid);
        }
    }

    let mut spared_indices: HashSet<usize> = HashSet::new();
    for gid in groups_needing_survivor {
        let preferred = selected
            .iter()
            .enumerate()
            .find(|(_, item)| {
                item.group_id == Some(gid)
                    && (item.info.contains("à garder") || item.info.contains("Meilleure"))
            })
            .map(|(idx, _)| idx);
        let fallback = selected
            .iter()
            .enumerate()
            .find(|(_, item)| item.group_id == Some(gid))
            .map(|(idx, _)| idx);
        if let Some(idx) = preferred.or(fallback) {
            spared_indices.insert(idx);
        }
    }

    let mut allowed = Vec::with_capacity(selected.len());
    let mut skipped = Vec::new();
    for (idx, item) in selected.into_iter().enumerate() {
        if spared_indices.contains(&idx) {
            skipped.push(SkippedEntry::new(
                item.path,
                "Protégé : au moins un exemplaire du groupe doit être conservé",
            ));
        } else {
            allowed.push(item);
        }
    }
    (allowed, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_system_protected_paths() {
        assert!(is_system_protected(Path::new("relatif/fichier.txt")));
        if let Some(home) = dirs::home_dir() {
            assert!(is_system_protected(&home));
            #[cfg(windows)]
            {
                let upper = PathBuf::from(home.to_string_lossy().to_uppercase());
                let lower = PathBuf::from(home.to_string_lossy().to_lowercase());
                assert!(is_system_protected(&upper));
                assert!(is_system_protected(&lower));
                assert!(is_system_protected(&home.join("AppData")));
                assert!(is_system_protected(&home.join("AppData/Local/Temp")));
            }
        }
        #[cfg(windows)]
        {
            assert!(is_system_protected(Path::new(r"C:\")));
            assert!(is_system_protected(Path::new(r"c:\windows")));
            assert!(is_system_protected(Path::new(r"C:\Windows\System32")));
            assert!(is_system_protected(Path::new(r"\\?\C:\Windows\System32")));
            assert!(is_system_protected(Path::new(
                r"C:\Users\..\Windows\System32"
            )));
            assert!(is_system_protected(Path::new(r"C:\Program Files")));
            assert!(is_system_protected(Path::new(r"C:\Users")));
            assert!(is_system_protected(Path::new(r"C:\Users\Default")));
            assert!(is_system_protected(Path::new(r"C:\..\Windows")));
        }
        #[cfg(not(windows))]
        {
            assert!(is_system_protected(Path::new("/")));
            assert!(is_system_protected(Path::new("/etc")));
            assert!(is_system_protected(Path::new("/usr/bin")));
        }

        let temp_child = std::env::temp_dir().join("urc_safety_test_child/exemple.txt");
        assert!(!is_system_protected(&temp_child));
    }

    #[test]
    fn test_user_excluded_dirs_boundary_and_case() {
        let excluded = vec![PathBuf::from(r"C:\MesPhotos\")];
        #[cfg(windows)]
        {
            assert!(is_user_excluded(Path::new(r"C:\MesPhotos"), &excluded));
            assert!(is_user_excluded(
                Path::new(r"c:\mesphotos\ete\img.jpg"),
                &excluded
            ));
            assert!(!is_user_excluded(
                Path::new(r"C:\MesPhotos2\img.jpg"),
                &excluded
            ));
        }
        assert!(is_protected(Path::new(r"C:\MesPhotos\a.jpg"), &excluded));
    }

    #[test]
    fn test_enforce_group_survivor_keeps_one() {
        let mut a = Item::new(
            PathBuf::from(r"C:\tmp\a.txt"),
            10,
            "Groupe 1 : à garder",
            true,
        );
        a.group_id = Some(1);
        let mut b = Item::new(PathBuf::from(r"C:\tmp\b.txt"), 10, "Groupe 1 : copie", true);
        b.group_id = Some(1);
        let mut totals = HashMap::new();
        totals.insert(1, 2);

        let (allowed, skipped) = enforce_group_survivor(vec![a, b], &totals);
        assert_eq!(allowed.len(), 1);
        assert_eq!(allowed[0].path, PathBuf::from(r"C:\tmp\b.txt"));
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].path, PathBuf::from(r"C:\tmp\a.txt"));
    }

    #[test]
    fn test_enforce_group_survivor_allows_partial_selection() {
        let mut b = Item::new(PathBuf::from(r"C:\tmp\b.txt"), 10, "Groupe 1 : copie", true);
        b.group_id = Some(1);
        let mut totals = HashMap::new();
        totals.insert(1, 2);

        let (allowed, skipped) = enforce_group_survivor(vec![b], &totals);
        assert_eq!(allowed.len(), 1);
        assert!(skipped.is_empty());
    }
}
