use std::path::{Path, PathBuf};

pub use cleaner_core::safety::assess_item_risk;
#[cfg(test)]
pub use cleaner_core::safety::{enforce_group_survivor, is_user_excluded};

use crate::platform::desktop_platform_context;

#[allow(dead_code)]
pub fn is_system_protected(path: &Path) -> bool {
    cleaner_core::safety::is_system_protected_with(path, &desktop_platform_context())
}

#[allow(dead_code)]
pub fn is_protected(path: &Path, excluded_dirs: &[PathBuf]) -> bool {
    cleaner_core::safety::is_protected_with(path, excluded_dirs, &desktop_platform_context())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Item, RiskLevel, Tab};
    use std::collections::HashMap;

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
