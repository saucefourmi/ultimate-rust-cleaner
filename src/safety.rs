use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::models::{Item, LARGE_TRASH_THRESHOLD_BYTES, RiskLevel, SkippedEntry, Tab};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemRisk {
    pub level: RiskLevel,
    pub reason: &'static str,
}

pub fn assess_item_risk(tab: Tab, item: &Item) -> ItemRisk {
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
    if item.size >= LARGE_TRASH_THRESHOLD_BYTES {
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
            } else if item.info == "Cache" {
                ItemRisk {
                    level: RiskLevel::Safe,
                    reason: "Cache d'application ou de navigateur : recréé automatiquement au prochain lancement.",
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
                        reason: "Dossier entier : cliquez sur « Ouvrir » pour vérifier son contenu au lieu de tout supprimer d'un coup.",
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
                    || path_lower.contains(r"\téléchargements\")
                    || path_lower.contains("/téléchargements/")
                    || path_lower.contains(r"\temp\")
                    || path_lower.contains("/temp/");

                match ext.as_str() {
                    "dll" | "sys" | "drv" | "ocx" | "cpl" | "efi" | "inf" | "cat" => ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Fichier système ou composant de logiciel : le supprimer peut casser un programme.",
                    },
                    "db" | "sqlite" | "sqlite3" | "mdb" | "accdb" | "pst" | "ost" | "dat"
                    | "kdbx" | "key" | "pem" | "p12" | "pfx" => ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Base de données, messagerie ou clé privée : risque élevé de perte de données.",
                    },
                    "vmdk" | "vdi" | "vhd" | "vhdx" | "qcow2" | "ova" | "ovf" => ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Image de machine virtuelle : peut contenir un système ou des données complètes.",
                    },
                    "reg" | "ini" | "cfg" | "conf" => ItemRisk {
                        level: RiskLevel::Caution,
                        reason: "Fichier de configuration : sa suppression peut réinitialiser un programme.",
                    },
                    "exe" | "msi" | "msix" | "dmg" | "deb" | "rpm" | "appimage" | "iso" => {
                        if in_downloads_or_temp {
                            ItemRisk {
                                level: RiskLevel::Review,
                                reason: "Installateur ou image disque dans vos Téléchargements : souvent inutile une fois installé.",
                            }
                        } else {
                            ItemRisk {
                                level: RiskLevel::Caution,
                                reason: "Programme exécutable : le supprimer peut empêcher un logiciel de fonctionner.",
                            }
                        }
                    }
                    "tmp" | "temp" | "cache" | "chk" | "thumbs" => ItemRisk {
                        level: RiskLevel::Safe,
                        reason: "Fichier temporaire ou cache : généralement sans danger à supprimer.",
                    },
                    "log" | "dmp" => ItemRisk {
                        level: RiskLevel::Safe,
                        reason: "Journal ou rapport de plantage : inutile au fonctionnement normal des programmes.",
                    },
                    "crdownload" | "part" | "download" => ItemRisk {
                        level: RiskLevel::Safe,
                        reason: "Téléchargement incomplet ou interrompu : sans danger à supprimer.",
                    },
                    "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Vidéo : libère beaucoup d'espace, vérifiez que vous ne souhaitez plus la garder.",
                    },
                    "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "bmp" | "tif" | "tiff"
                    | "raw" | "cr2" | "nef" | "psd" => ItemRisk {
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
                    "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Fichier audio ou musique : vérifiez si vous voulez le conserver.",
                    },
                    "bak" | "old" => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Ancienne copie de sauvegarde : vérifiez que vous n'en avez plus besoin.",
                    },
                    _ => ItemRisk {
                        level: RiskLevel::Review,
                        reason: "Fichier à vérifier : ouvrez son emplacement pour voir à quoi il sert avant de supprimer.",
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

    #[test]
    fn test_assess_item_risk_clean_and_large_override() {
        let old_temp = Item::new(PathBuf::from(r"C:\Temp\old.tmp"), 1024, "Temporaire", true);
        assert_eq!(
            assess_item_risk(Tab::Clean, &old_temp).level,
            RiskLevel::Safe
        );

        let cache = Item::new(PathBuf::from(r"C:\Cache\Chrome"), 4096, "Cache", true);
        assert_eq!(assess_item_risk(Tab::Clean, &cache).level, RiskLevel::Safe);

        let recent_temp = Item::new(
            PathBuf::from(r"C:\Temp\active"),
            2048,
            "Temporaire (activité récente)",
            false,
        );
        assert_eq!(
            assess_item_risk(Tab::Clean, &recent_temp).level,
            RiskLevel::Review
        );

        let huge_temp = Item::new(
            PathBuf::from(r"C:\Temp\huge.tmp"),
            5 * 1024 * 1024 * 1024,
            "Temporaire",
            true,
        );
        assert_eq!(
            assess_item_risk(Tab::Clean, &huge_temp).level,
            RiskLevel::Caution
        );
    }

    #[test]
    fn test_assess_item_risk_duplicates_and_shred() {
        let dup_copy = Item::new(
            PathBuf::from(r"C:\Data\photo_copie.jpg"),
            1024,
            "Groupe 1 : copie",
            true,
        );
        assert_eq!(
            assess_item_risk(Tab::Duplicates, &dup_copy).level,
            RiskLevel::Safe
        );

        let dup_keep = Item::new(
            PathBuf::from(r"C:\Data\photo.jpg"),
            1024,
            "Groupe 1 : à garder",
            false,
        );
        assert_eq!(
            assess_item_risk(Tab::Duplicates, &dup_keep).level,
            RiskLevel::Caution
        );

        let shred_item = Item::new(PathBuf::from(r"C:\Temp\a.tmp"), 100, "À détruire", true);
        assert_eq!(
            assess_item_risk(Tab::Shred, &shred_item).level,
            RiskLevel::Caution
        );
    }

    #[test]
    fn test_assess_item_risk_extensions_and_folders() {
        let dll = Item::new(PathBuf::from(r"C:\App\lib.dll"), 100, "Gros fichier", false);
        assert_eq!(assess_item_risk(Tab::Big, &dll).level, RiskLevel::Caution);

        let sqlite = Item::new(
            PathBuf::from(r"C:\App\data.sqlite"),
            100,
            "Gros fichier",
            false,
        );
        assert_eq!(
            assess_item_risk(Tab::Big, &sqlite).level,
            RiskLevel::Caution
        );

        let exe_app = Item::new(PathBuf::from(r"C:\Apps\tool.exe"), 100, "Fichier", false);
        assert_eq!(
            assess_item_risk(Tab::Disk, &exe_app).level,
            RiskLevel::Caution
        );

        let folder = Item::new(PathBuf::from(r"C:\Docs\Projets"), 5000, "Dossier", false);
        assert_eq!(
            assess_item_risk(Tab::Disk, &folder).level,
            RiskLevel::Caution
        );

        let exe_dl = Item::new(
            PathBuf::from(r"C:\Users\simon\Downloads\setup.exe"),
            100,
            "Gros fichier",
            false,
        );
        assert_eq!(assess_item_risk(Tab::Big, &exe_dl).level, RiskLevel::Review);

        let mp4 = Item::new(
            PathBuf::from(r"C:\Videos\film.mp4"),
            100,
            "Gros fichier",
            false,
        );
        assert_eq!(assess_item_risk(Tab::Big, &mp4).level, RiskLevel::Review);

        let pdf = Item::new(
            PathBuf::from(r"C:\Docs\rapport.pdf"),
            100,
            "365 jours",
            false,
        );
        assert_eq!(assess_item_risk(Tab::Old, &pdf).level, RiskLevel::Review);

        let node_mod = Item::new(
            PathBuf::from(r"C:\Code\app\node_modules"),
            100,
            "node_modules",
            false,
        );
        assert_eq!(
            assess_item_risk(Tab::Dev, &node_mod).level,
            RiskLevel::Review
        );

        let tmp_file = Item::new(PathBuf::from(r"C:\Work\a.tmp"), 100, "365 jours", false);
        assert_eq!(assess_item_risk(Tab::Old, &tmp_file).level, RiskLevel::Safe);

        let log_file = Item::new(PathBuf::from(r"C:\Work\a.log"), 100, "Fichier", false);
        assert_eq!(
            assess_item_risk(Tab::Disk, &log_file).level,
            RiskLevel::Safe
        );

        let partial_dl = Item::new(
            PathBuf::from(r"C:\Downloads\a.crdownload"),
            100,
            "Gros fichier",
            false,
        );
        assert_eq!(
            assess_item_risk(Tab::Big, &partial_dl).level,
            RiskLevel::Safe
        );

        let broken_link = Item::new(PathBuf::from(r"C:\Docs\link"), 0, "Lien cassé", false);
        assert_eq!(
            assess_item_risk(Tab::Empty, &broken_link).level,
            RiskLevel::Safe
        );

        let pycache = Item::new(
            PathBuf::from(r"C:\Code\__pycache__"),
            100,
            "__pycache__",
            false,
        );
        assert_eq!(assess_item_risk(Tab::Dev, &pycache).level, RiskLevel::Safe);

        let dot_keep = Item::new(PathBuf::from(r"C:\Code\.gitkeep"), 0, "Fichier vide", false);
        assert_eq!(
            assess_item_risk(Tab::Empty, &dot_keep).level,
            RiskLevel::Review
        );
    }
}
