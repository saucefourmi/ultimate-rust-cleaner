use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::models::{Item, LARGE_TRASH_THRESHOLD_BYTES, RiskLevel, SkippedEntry, Tab};
use crate::platform::{PlatformContext, TargetPlatform};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemRisk {
    pub level: RiskLevel,
    pub reason: &'static str,
}

pub fn assess_item_risk(tab: Tab, item: &Item) -> ItemRisk {
    assess_item_risk_for(tab, item, TargetPlatform::current())
}

pub fn assess_item_risk_for(tab: Tab, item: &Item, platform: TargetPlatform) -> ItemRisk {
    if tab == Tab::Shred {
        return ItemRisk {
            level: RiskLevel::Caution,
            reason: "Destruction définitive et irréversible (aucune récupération possible).",
        };
    }
    if tab == Tab::Startup {
        return ItemRisk {
            level: RiskLevel::Safe,
            reason: "Consultation uniquement : rien n'est supprimé ici.",
        };
    }
    if tab == Tab::Organize {
        return ItemRisk {
            level: RiskLevel::Safe,
            reason: "Simple déplacement vers un sous-dossier, annulable en un clic.",
        };
    }
    if platform == TargetPlatform::Windows && item.size >= LARGE_TRASH_THRESHOLD_BYTES {
        return ItemRisk {
            level: RiskLevel::Caution,
            reason: "4 Go ou plus : ne passe pas par la corbeille Windows (suppression définitive après confirmation).",
        };
    }

    match tab {
        Tab::Clean => {
            if item.info.contains("récente") {
                ItemRisk {
                    level: RiskLevel::Review,
                    reason: "Dossier temporaire utilisé récemment : un programme ouvert s'en sert peut-être encore.",
                }
            } else if item.info.contains("APK") {
                ItemRisk {
                    level: RiskLevel::Review,
                    reason: "Installateur APK dans vos Téléchargements : souvent inutile une fois l'application installée.",
                }
            } else if item.info == "Cache" || item.info == "Cache miniatures" {
                ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Cache d'application ou de miniatures : recréé automatiquement si nécessaire.",
                }
            } else if item.info == "Téléchargement incomplet" {
                ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Téléchargement interrompu ou partiel : sans danger à nettoyer.",
                }
            } else if item.info == "Journal / crash" {
                ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Fichier journal ou rapport d'erreur : sans danger à nettoyer.",
                }
            } else {
                ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Fichier temporaire inactif depuis plus de 24 h : sans danger à nettoyer.",
                }
            }
        }
        Tab::Duplicates => {
            if item.info.contains("à garder") {
                ItemRisk {
                    level: RiskLevel::Caution,
                    reason: "Exemplaire original recommandé à conserver (au moins une copie reste protégée).",
                }
            } else {
                ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Copie strictement identique (contenu vérifié) : un autre exemplaire est conservé.",
                }
            }
        }
        Tab::SimilarPhotos => ItemRisk {
            level: RiskLevel::Review,
            reason: "Photo visuellement proche (pas forcément identique) : comparez les aperçus avant de supprimer.",
        },
        Tab::Empty => {
            if item.info == "Lien cassé" {
                return ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Raccourci cassé qui ne pointe plus vers aucun fichier : sans danger.",
                };
            }
            let name = item
                .path
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if name.starts_with('.')
                || name.contains("keep")
                || name.contains("nomedia")
                || name.contains("env")
            {
                ItemRisk {
                    level: RiskLevel::Review,
                    reason: "Élément vide pouvant servir de repère à un logiciel : vérifiez avant de supprimer.",
                }
            } else {
                ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Élément vide (0 octet) : généralement inutile, vérifiez juste qu'un logiciel n'en a pas besoin.",
                }
            }
        }
        Tab::Dev => {
            if item.info == "__pycache__" {
                ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Cache Python : recréé automatiquement à la prochaine exécution.",
                }
            } else {
                ItemRisk {
                    level: RiskLevel::Review,
                    reason: "Dépendances ou compilation de projet : régénérable, mais peut être long à reconstruire.",
                }
            }
        }
        Tab::Big | Tab::Old | Tab::Disk => {
            if item.info == "Dossier" {
                let name = item
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if [
                    "temp",
                    "tmp",
                    "cache",
                    "caches",
                    "crashdumps",
                    "__pycache__",
                    "logs",
                    ".thumbnails",
                ]
                .contains(&name.as_str())
                {
                    ItemRisk {
                        level: RiskLevel::Safe,
                        reason: "Dossier temporaire ou de cache : généralement sans danger.",
                    }
                } else {
                    ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Dossier entier : ouvrez-le pour vérifier son contenu au lieu de tout supprimer d'un coup.",
                    }
                }
            } else {
                let ext = item
                    .path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let path_lower = item.path.to_string_lossy().to_lowercase();
                let in_downloads_or_temp = path_lower.contains(r"\downloads\")
                    || path_lower.contains("/downloads/")
                    || path_lower.contains(r"\download\")
                    || path_lower.contains("/download/")
                    || path_lower.contains(r"\téléchargements\")
                    || path_lower.contains("/téléchargements/")
                    || path_lower.contains(r"\temp\")
                    || path_lower.contains("/temp/");

                match ext.as_str() {
                    "dll" | "sys" | "drv" | "ocx" | "cpl" | "efi" | "inf" | "cat" | "so"
                    | "dex" | "odex" | "obb" => ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Fichier système ou composant d'application : le supprimer peut casser un programme.",
                    },
                    "db" | "sqlite" | "sqlite3" | "mdb" | "accdb" | "pst" | "ost" | "dat"
                    | "kdbx" | "key" | "pem" | "p12" | "pfx" | "crypt14" | "crypt15" => ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Base de données, sauvegarde chiffrée ou clé privée : risque élevé de perte de données.",
                    },
                    "vmdk" | "vdi" | "vhd" | "vhdx" | "qcow2" | "ova" | "ovf" => ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Image de machine virtuelle : peut contenir un système ou des données complètes.",
                    },
                    "reg" | "ini" | "cfg" | "conf" => ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Fichier de configuration : sa suppression peut réinitialiser un programme.",
                    },
                    "exe" | "msi" | "msix" | "dmg" | "deb" | "rpm" | "appimage" | "iso"
                    | "apk" | "xapk" | "apks" => {
                        if in_downloads_or_temp {
                            ItemRisk {
                                level: RiskLevel::Review,
                                reason: "Installateur ou image dans vos Téléchargements : souvent inutile une fois installé.",
                            }
                        } else {
                            ItemRisk {
                                level: RiskLevel::Caution,
                                reason: "Programme ou installateur : vérifiez son utilité avant de le supprimer.",
                            }
                        }
                    }
                    "tmp" | "temp" | "cache" | "chk" | "thumbs" => ItemRisk {
                        level: RiskLevel::Safe,
                        reason: "Fichier temporaire ou cache : généralement sans danger à supprimer.",
                    },
                    "log" | "dmp" | "tombstone" => ItemRisk {
                        level: RiskLevel::Safe,
                        reason: "Journal ou rapport de plantage : inutile au fonctionnement normal des applications.",
                    },
                    "crdownload" | "part" | "download" | "partial" => ItemRisk {
                        level: RiskLevel::Safe,
                        reason: "Téléchargement incomplet ou interrompu : sans danger à supprimer.",
                    },
                    "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "3gp" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Vidéo : libère beaucoup d'espace, vérifiez que vous ne souhaitez plus la garder.",
                    },
                    "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "bmp" | "tif" | "tiff"
                    | "raw" | "cr2" | "nef" | "psd" | "dng" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Image ou photo : vérifiez avant de l'envoyer à la corbeille.",
                    },
                    "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods"
                    | "odp" | "txt" | "rtf" | "md" | "csv" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Document personnel : vérifiez son contenu avant toute suppression.",
                    },
                    "zip" | "rar" | "7z" | "tar" | "gz" | "xz" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Archive compressée : peut contenir des fichiers déjà extraits ou une sauvegarde.",
                    },
                    "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Fichier audio ou musique : vérifiez si vous voulez le conserver.",
                    },
                    "bak" | "old" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Ancienne copie de sauvegarde : vérifiez que vous n'en avez plus besoin.",
                    },
                    _ => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Fichier à vérifier : regardez à quoi il sert avant de le supprimer.",
                    },
                }
            }
        }
        Tab::Dashboard | Tab::Settings | Tab::Startup | Tab::Organize | Tab::Shred => ItemRisk {
            level: RiskLevel::Safe,
            reason: "Aucun risque de suppression ici.",
        },
    }
}

fn strip_windows_verbatim(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    }
}

pub fn normalize_lexical_for(path: &Path, platform: TargetPlatform) -> Option<PathBuf> {
    let raw = strip_windows_verbatim(&path.to_string_lossy());
    if platform != TargetPlatform::Windows && raw.starts_with('/') {
        let mut parts: Vec<&str> = Vec::new();
        for seg in raw.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    parts.pop()?;
                }
                other => parts.push(other),
            }
        }
        let mut normalized = String::from("/");
        normalized.push_str(&parts.join("/"));
        return Some(PathBuf::from(normalized));
    }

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

pub fn normalize_lexical(path: &Path) -> Option<PathBuf> {
    normalize_lexical_for(path, TargetPlatform::current())
}

pub fn normalized_key_for(path: &Path, platform: TargetPlatform) -> Option<String> {
    let norm = normalize_lexical_for(path, platform)?;
    let mut text = norm.to_string_lossy().replace('\\', "/");
    if platform.is_case_insensitive_fs() {
        text = text.to_lowercase();
    }
    while text.len() > 1 && text.ends_with('/') {
        if platform == TargetPlatform::Windows && text.len() == 3 && text.ends_with(":/") {
            break;
        }
        text.pop();
    }
    Some(text)
}

pub fn normalized_key(path: &Path) -> Option<String> {
    normalized_key_for(path, TargetPlatform::current())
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

pub fn is_system_protected_with(path: &Path, ctx: &PlatformContext) -> bool {
    let Some(key) = normalized_key_for(path, ctx.platform) else {
        return true;
    };

    if key == "/"
        || (ctx.platform == TargetPlatform::Windows && key.len() == 3 && key.ends_with(":/"))
    {
        return true;
    }

    // Protège toujours la corbeille locale de l'application (quarantaine) contre les scans/suppressions.
    if let Some(trash_dir) = &ctx.trash_dir
        && let Some(trash_key) = normalized_key_for(trash_dir, ctx.platform)
    {
        let key_trim = key.trim_end_matches('/');
        let trash_trim = trash_key.trim_end_matches('/');
        if key_trim == trash_trim || key_trim.starts_with(&format!("{trash_trim}/")) {
            return true;
        }
    }

    if let Some(home) = &ctx.home_dir
        && let Some(home_key) = normalized_key_for(home, ctx.platform)
    {
        let key_trim = key.trim_end_matches('/');
        let home_trim = home_key.trim_end_matches('/');
        if home_trim == key_trim || home_trim.starts_with(&format!("{key_trim}/")) {
            return true;
        }
        if ctx.platform == TargetPlatform::Windows {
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
    }

    match ctx.platform {
        TargetPlatform::Windows => {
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
        }
        TargetPlatform::Android => {
            let key_trim = key.trim_end_matches('/');
            let key_lower = key_trim.to_lowercase();

            // Protège la racine du stockage externe configurée elle-même (mais pas ses fichiers utilisateurs).
            if let Some(root) = &ctx.android_storage_root
                && let Some(root_key) = normalized_key_for(root, TargetPlatform::Android)
            {
                let root_trim = root_key.trim_end_matches('/').to_lowercase();
                if key_lower == root_trim || root_trim.starts_with(&format!("{key_lower}/")) {
                    return true;
                }
                if key_lower == format!("{root_trim}/android")
                    || key_lower == format!("{root_trim}/android/media")
                    || key_lower == format!("{root_trim}/android/data")
                    || key_lower.starts_with(&format!("{root_trim}/android/data/"))
                    || key_lower == format!("{root_trim}/android/obb")
                    || key_lower.starts_with(&format!("{root_trim}/android/obb/"))
                {
                    return true;
                }
            }

            // Racines de stockage standard Android (conteneurs uniquement).
            if matches!(
                key_lower.as_str(),
                "/storage"
                    | "/storage/emulated"
                    | "/storage/emulated/0"
                    | "/sdcard"
                    | "/storage/emulated/0/android"
                    | "/storage/emulated/0/android/media"
                    | "/sdcard/android"
                    | "/sdcard/android/media"
            ) {
                return true;
            }

            // Sous-arborescences système & sandbox Android/data + obb.
            if key_lower.starts_with("/storage/emulated/")
                && !key_lower.starts_with("/storage/emulated/0/")
            {
                return true;
            }
            let protected_prefixes = [
                "/system",
                "/vendor",
                "/product",
                "/odm",
                "/apex",
                "/proc",
                "/sys",
                "/dev",
                "/data",
                "/mnt",
                "/acct",
                "/config",
                "/sbin",
                "/bin",
                "/etc",
                "/lib",
                "/lib64",
                "/oem",
                "/cache",
                "/storage/emulated/0/android/data",
                "/storage/emulated/0/android/obb",
                "/sdcard/android/data",
                "/sdcard/android/obb",
            ];
            protected_prefixes
                .iter()
                .any(|p| key_lower == *p || key_lower.starts_with(&format!("{p}/")))
        }
        TargetPlatform::Unix => [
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
        .any(|p| key == *p || key.starts_with(&format!("{p}/"))),
    }
}

pub fn is_user_excluded_for(
    path: &Path,
    excluded_dirs: &[PathBuf],
    platform: TargetPlatform,
) -> bool {
    let Some(path_key) = normalized_key_for(path, platform) else {
        return false;
    };
    let path_trim = path_key.trim_end_matches('/');
    for excluded in excluded_dirs {
        if let Some(excl_key) = normalized_key_for(excluded, platform) {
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

pub fn is_user_excluded(path: &Path, excluded_dirs: &[PathBuf]) -> bool {
    is_user_excluded_for(path, excluded_dirs, TargetPlatform::current())
}

pub fn is_protected_with(path: &Path, excluded_dirs: &[PathBuf], ctx: &PlatformContext) -> bool {
    is_system_protected_with(path, ctx) || is_user_excluded_for(path, excluded_dirs, ctx.platform)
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
    fn test_android_system_protection() {
        let ctx = PlatformContext::android(
            PathBuf::from("/storage/emulated/0"),
            PathBuf::from("/storage/emulated/0/.UltimateCleanerTrash"),
        );

        assert!(is_system_protected_with(Path::new("/"), &ctx));
        assert!(is_system_protected_with(Path::new("/system/priv-app"), &ctx));
        assert!(is_system_protected_with(Path::new("/data/data/com.app"), &ctx));
        assert!(is_system_protected_with(Path::new("/storage/emulated/0"), &ctx));
        assert!(is_system_protected_with(Path::new("/storage/emulated/0/Android"), &ctx));
        assert!(is_system_protected_with(
            Path::new("/storage/emulated/0/Android/data/com.whatsapp/cache"),
            &ctx
        ));
        assert!(is_system_protected_with(
            Path::new("/storage/emulated/0/Android/obb/com.game"),
            &ctx
        ));
        assert!(is_system_protected_with(
            Path::new("/storage/emulated/0/.UltimateCleanerTrash/items/1_test.jpg"),
            &ctx
        ));
        assert!(is_system_protected_with(
            Path::new("/storage/emulated/0/Download/../../system/bin"),
            &ctx
        ));
        assert!(is_system_protected_with(
            Path::new("/storage/emulated/0/Download/../../../../system/bin"),
            &ctx
        ));

        // Fichiers utilisateurs autorisés
        assert!(!is_system_protected_with(
            Path::new("/storage/emulated/0/Download/test.apk"),
            &ctx
        ));
        assert!(!is_system_protected_with(
            Path::new("/storage/emulated/0/DCIM/Camera/IMG_001.jpg"),
            &ctx
        ));
        assert!(!is_system_protected_with(
            Path::new("/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/img.jpg"),
            &ctx
        ));
    }

    #[test]
    fn test_android_risk_assessment() {
        let huge_video = Item::new(
            PathBuf::from("/storage/emulated/0/Movies/film.mp4"),
            5 * 1024 * 1024 * 1024,
            "Gros fichier",
            false,
        );
        // Pas de limite 4 Go sur Android (corbeille locale par déplacement atomique)
        assert_eq!(
            assess_item_risk_for(Tab::Big, &huge_video, TargetPlatform::Android).level,
            RiskLevel::Review
        );
        assert_eq!(
            assess_item_risk_for(Tab::Big, &huge_video, TargetPlatform::Windows).level,
            RiskLevel::Caution
        );

        let apk_dl = Item::new(
            PathBuf::from("/storage/emulated/0/Download/app.apk"),
            20_000_000,
            "Installateur APK",
            false,
        );
        assert_eq!(
            assess_item_risk_for(Tab::Clean, &apk_dl, TargetPlatform::Android).level,
            RiskLevel::Review
        );

        let thumbs = Item::new(
            PathBuf::from("/storage/emulated/0/DCIM/.thumbnails"),
            50_000_000,
            "Cache miniatures",
            true,
        );
        assert_eq!(
            assess_item_risk_for(Tab::Clean, &thumbs, TargetPlatform::Android).level,
            RiskLevel::Safe
        );
    }

    #[test]
    fn test_enforce_group_survivor_keeps_one() {
        let a = Item::new(PathBuf::from("/tmp/a.txt"), 10, "Groupe 1 : à garder", true)
            .with_group(1);
        let b = Item::new(PathBuf::from("/tmp/b.txt"), 10, "Groupe 1 : copie", true).with_group(1);
        let mut totals = HashMap::new();
        totals.insert(1, 2);

        let (allowed, skipped) = enforce_group_survivor(vec![a, b], &totals);
        assert_eq!(allowed.len(), 1);
        assert_eq!(allowed[0].path, PathBuf::from("/tmp/b.txt"));
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].path, PathBuf::from("/tmp/a.txt"));
    }
}
