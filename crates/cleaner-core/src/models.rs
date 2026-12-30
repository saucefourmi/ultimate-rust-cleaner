use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Tab {
    Dashboard,
    Clean,
    Duplicates,
    SimilarPhotos,
    Big,
    Old,
    Empty,
    Dev,
    Disk,
    Organize,
    Startup,
    Shred,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RiskLevel {
    Safe,
    Review,
    Caution,
}

impl RiskLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Safe => "Facile · Sûr",
            Self::Review => "Moyen · À vérifier",
            Self::Caution => "Dangereux",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Safe => "Facile",
            Self::Review => "Moyen",
            Self::Caution => "Dangereux",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::Safe => {
                "Sans danger : fichiers temporaires, caches, liens cassés ou copies exactes déjà conservées ailleurs."
            }
            Self::Review => {
                "À vérifier avant de supprimer : fichiers personnels, installateurs, photos similaires ou dossiers de projets."
            }
            Self::Caution => {
                "Prudence maximale : fichiers système ou programmes, dossiers entiers, éléments ≥ 4 Go hors corbeille ou destruction définitive."
            }
        }
    }

    pub fn sort_rank(self) -> u8 {
        match self {
            Self::Safe => 0,
            Self::Review => 1,
            Self::Caution => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RiskFilter {
    #[default]
    All,
    Safe,
    Review,
    Caution,
}

impl RiskFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Tous niveaux",
            Self::Safe => "Facile · Sûr",
            Self::Review => "Moyen · À vérifier",
            Self::Caution => "Dangereux",
        }
    }
}

pub struct TabMeta {
    pub tab: Tab,
    pub label: &'static str,
    pub description: &'static str,
    pub risk: RiskLevel,
    pub section: &'static str,
    pub beginner_tip: &'static str,
}

pub const TABS: [TabMeta; 13] = [
    TabMeta {
        tab: Tab::Dashboard,
        label: "Tableau de bord",
        description: "Vue d'ensemble de vos disques, de l'espace récupérable et de vos dernières actions.",
        risk: RiskLevel::Safe,
        section: "Démarrer",
        beginner_tip: "Commencez par cliquer sur « Analyser maintenant » (rien n'est supprimé), puis allez dans « Nettoyage ».",
    },
    TabMeta {
        tab: Tab::Clean,
        label: "Nettoyage",
        description: "Supprime les fichiers temporaires de plus de 24 h et les caches courants (fermez vos navigateurs avant).",
        risk: RiskLevel::Safe,
        section: "Facile · Sûr",
        beginner_tip: "Idéal pour débuter : fermez vos navigateurs (Chrome, Edge, Firefox), lancez l'analyse et laissez les choix sûrs cochés.",
    },
    TabMeta {
        tab: Tab::Organize,
        label: "Rangement",
        description: "Classe les fichiers d'un dossier dans des sous-dossiers par catégorie, avec annulation possible.",
        risk: RiskLevel::Safe,
        section: "Facile · Sûr",
        beginner_tip: "Ne supprime aucun fichier : simulez d'abord le classement, et annulez en un clic si le résultat ne vous plaît pas.",
    },
    TabMeta {
        tab: Tab::Disk,
        label: "Analyse du disque",
        description: "Calcule la taille de chaque dossier et fichier du répertoire sélectionné.",
        risk: RiskLevel::Safe,
        section: "Facile · Sûr",
        beginner_tip: "Pour voir ce qui prend de la place : cliquez sur « Ouvrir » sur un gros dossier au lieu de supprimer le dossier entier.",
    },
    TabMeta {
        tab: Tab::Startup,
        label: "Démarrage",
        description: "Activez ou désactivez les programmes lancés au démarrage de Windows (100 % réversible, sans désinstaller).",
        risk: RiskLevel::Safe,
        section: "Facile · Sûr",
        beginner_tip: "Désactiver un programme ici ne le supprime pas : il ne se lancera juste plus tout seul à l'allumage. Laissez les éléments « Dangereux » (sécurité/pilotes) activés.",
    },
    TabMeta {
        tab: Tab::Duplicates,
        label: "Doublons",
        description: "Trouve les fichiers strictement identiques et conserve toujours au moins un exemplaire par groupe.",
        risk: RiskLevel::Review,
        section: "Moyen · À vérifier",
        beginner_tip: "Seules les copies exactes sont cochées : au moins un exemplaire original reste toujours protégé.",
    },
    TabMeta {
        tab: Tab::SimilarPhotos,
        label: "Photos similaires",
        description: "Repère en local les photos visuellement proches et permet de les comparer côte à côte.",
        risk: RiskLevel::Review,
        section: "Moyen · À vérifier",
        beginner_tip: "Comparez les photos côte à côte avant de supprimer : la meilleure résolution est conservée par défaut.",
    },
    TabMeta {
        tab: Tab::Big,
        label: "Gros fichiers",
        description: "Repère les fichiers dépassant la taille minimale choisie pour faire de la place rapidement.",
        risk: RiskLevel::Review,
        section: "Moyen · À vérifier",
        beginner_tip: "Rien n'est coché automatiquement. Vérifiez chaque fichier avant de le cocher (au-delà de 4 Go, pas de corbeille).",
    },
    TabMeta {
        tab: Tab::Old,
        label: "Fichiers oubliés",
        description: "Liste les fichiers non modifiés depuis longtemps afin de décider quoi archiver ou supprimer.",
        risk: RiskLevel::Review,
        section: "Moyen · À vérifier",
        beginner_tip: "Pratique pour repérer d'anciennes vidéos ou installateurs oubliés. En cas de doute, ne cochez pas.",
    },
    TabMeta {
        tab: Tab::Empty,
        label: "Éléments vides",
        description: "Détecte les fichiers vides, dossiers vides et liens symboliques cassés.",
        risk: RiskLevel::Review,
        section: "Moyen · À vérifier",
        beginner_tip: "Les liens cassés sont sans danger. Pour les dossiers vides, vérifiez qu'aucun programme ne s'en sert.",
    },
    TabMeta {
        tab: Tab::Dev,
        label: "Développement",
        description: "Repère les dossiers régénérables (node_modules, target, venv, __pycache__) liés à un projet.",
        risk: RiskLevel::Review,
        section: "Moyen · À vérifier",
        beginner_tip: "Réservé aux projets de programmation (node_modules, target, venv…). Ignorez cet onglet si vous ne développez pas.",
    },
    TabMeta {
        tab: Tab::Shred,
        label: "Destructeur",
        description: "Écrase puis supprime définitivement les fichiers choisis (irréversible, non garanti sur SSD).",
        risk: RiskLevel::Caution,
        section: "Dangereux",
        beginner_tip: "Zone avancée et irréversible : réservée aux fichiers confidentiels. Pour un nettoyage normal, préférez « Nettoyage ».",
    },
    TabMeta {
        tab: Tab::Settings,
        label: "Paramètres & Historique",
        description: "Gérez vos dossiers protégés, les rappels de nettoyage (sans suppression automatique) et l'historique.",
        risk: RiskLevel::Safe,
        section: "Réglages",
        beginner_tip: "Ajoutez ici vos dossiers précieux (ex. Photos, Travail) pour bloquer définitivement toute suppression dedans.",
    },
];

pub fn tab_meta(tab: Tab) -> &'static TabMeta {
    TABS.iter().find(|m| m.tab == tab).unwrap_or(&TABS[0])
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortField {
    Size,
    Risk,
    Name,
    Info,
    Modified,
}

impl SortField {
    pub fn label(self) -> &'static str {
        match self {
            Self::Size => "Taille",
            Self::Risk => "Risque",
            Self::Name => "Nom",
            Self::Info => "Information",
            Self::Modified => "Date",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterMode {
    All,
    Checked,
    Unchecked,
}

impl FilterMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Tous",
            Self::Checked => "Cochés",
            Self::Unchecked => "Non cochés",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount: PathBuf,
    pub total: u64,
    pub available: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub disks: Vec<DiskInfo>,
    pub reclaimable_bytes: u64,
    pub reclaimable_count: usize,
    pub skipped_count: usize,
    pub cancelled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub path: PathBuf,
    pub size: u64,
    pub info: String,
    pub checked: bool,
    pub group_id: Option<usize>,
    pub modified_ts: Option<i64>,
    pub dimensions: Option<(u32, u32)>,
    pub similarity_distance: Option<u32>,
    pub target_preview: Option<PathBuf>,
}

impl Item {
    pub fn new(path: PathBuf, size: u64, info: impl Into<String>, checked: bool) -> Self {
        Self {
            path,
            size,
            info: info.into(),
            checked,
            group_id: None,
            modified_ts: None,
            dimensions: None,
            similarity_distance: None,
            target_preview: None,
        }
    }

    pub fn with_group(mut self, group_id: usize) -> Self {
        self.group_id = Some(group_id);
        self
    }

    pub fn with_modified(mut self, modified_ts: Option<i64>) -> Self {
        self.modified_ts = modified_ts;
        self
    }

    pub fn with_dimensions(mut self, width: u32, height: u32) -> Self {
        self.dimensions = Some((width, height));
        self
    }

    pub fn with_similarity(mut self, distance: u32) -> Self {
        self.similarity_distance = Some(distance);
        self
    }

    pub fn with_target_preview(mut self, target: PathBuf) -> Self {
        self.target_preview = Some(target);
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkippedEntry {
    pub path: PathBuf,
    pub reason: String,
}

impl SkippedEntry {
    pub fn new(path: PathBuf, reason: impl Into<String>) -> Self {
        Self {
            path,
            reason: reason.into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScanReport {
    pub items: Vec<Item>,
    pub skipped: Vec<SkippedEntry>,
    pub cancelled: bool,
    pub scanned_count: usize,
}

pub const LARGE_TRASH_THRESHOLD_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ActionKind {
    Trash,
    PermanentDelete,
    Organize,
    Shred,
    EmptyBin,
}

impl ActionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trash => "Mise à la corbeille",
            Self::PermanentDelete => "Suppression définitive",
            Self::Organize => "Rangement",
            Self::Shred => "Destruction définitive",
            Self::EmptyBin => "Vidage de la corbeille",
        }
    }

    pub fn is_irreversible(self) -> bool {
        matches!(self, Self::Shred | Self::EmptyBin | Self::PermanentDelete)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UndoBatch {
    pub id: u64,
    pub timestamp: String,
    pub moves: Vec<(PathBuf, PathBuf)>,
    #[serde(default)]
    pub created_dirs: Vec<PathBuf>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp: String,
    pub action: String,
    pub processed_count: usize,
    pub freed_bytes: u64,
    pub error_count: usize,
    pub details: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomRule {
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub extensions: Vec<String>,
    pub name_contains: String,
    pub target_folder: String,
    pub by_month: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ReminderConfig {
    pub enabled: bool,
    pub interval_days: u32,
    pub snoozed_until_ts: Option<i64>,
}

impl Default for ReminderConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_days: 14,
            snoozed_until_ts: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ReminderStatus {
    NotDue,
    DueNeverCleaned,
    DueAfterDays(u64),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    Light,
    #[default]
    Dark,
    System,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub last_folder: Option<PathBuf>,
    pub min_mb: u64,
    pub days: u64,
    pub by_month: bool,
    pub similar_threshold: u32,
    pub excluded_dirs: Vec<PathBuf>,
    pub custom_rules: Vec<CustomRule>,
    pub reminder: ReminderConfig,
    pub last_cleanup_ts: Option<i64>,
    pub undo_history: Vec<UndoBatch>,
    pub action_history: Vec<HistoryEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            last_folder: None,
            min_mb: 100,
            days: 365,
            by_month: false,
            similar_threshold: 8,
            excluded_dirs: Vec::new(),
            custom_rules: Vec::new(),
            reminder: ReminderConfig::default(),
            last_cleanup_ts: None,
            undo_history: Vec::new(),
            action_history: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionReport {
    pub action_label: String,
    pub status: String,
    pub removed: Vec<PathBuf>,
    pub skipped: Vec<SkippedEntry>,
    pub trash_failed_items: Vec<Item>,
    pub processed_count: usize,
    pub freed_bytes: u64,
    pub undo_batch: Option<UndoBatch>,
    pub replaced_undo_history: Option<Vec<UndoBatch>>,
}

#[derive(Clone, Debug)]
pub struct ScanOptions {
    pub tab: Tab,
    pub folder: PathBuf,
    pub min_mb: u64,
    pub days: u64,
    pub by_month: bool,
    pub similar_threshold: u32,
    pub excluded_dirs: Vec<PathBuf>,
    pub custom_rules: Vec<CustomRule>,
}

pub fn human_size(size: u64) -> String {
    let units = ["o", "Ko", "Mo", "Go", "To"];
    let mut value = size as f64;
    let mut i = 0;
    while value >= 1024.0 && i < units.len() - 1 {
        value /= 1024.0;
        i += 1;
    }
    format!("{value:.1} {}", units[i])
}

pub fn format_io_error(err: &std::io::Error) -> String {
    #[cfg(windows)]
    match err.raw_os_error() {
        Some(32) | Some(33) => {
            return "Fichier verrouillé ou utilisé par un autre programme".to_string();
        }
        Some(5) => return "Accès refusé".to_string(),
        _ => {}
    }

    match err.kind() {
        std::io::ErrorKind::PermissionDenied => "Accès refusé".to_string(),
        std::io::ErrorKind::NotFound => "Fichier ou dossier introuvable".to_string(),
        std::io::ErrorKind::DirectoryNotEmpty => "Le dossier n'est pas vide".to_string(),
        _ => err.to_string(),
    }
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn now_timestamp_string() -> String {
    chrono::Local::now().format("%d/%m/%Y %H:%M:%S").to_string()
}

pub fn file_modified_ts(meta: &std::fs::Metadata) -> Option<i64> {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
}

pub fn format_unix_ts(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|dt| {
            let local: chrono::DateTime<chrono::Local> = dt.into();
            local.format("%d/%m/%Y").to_string()
        })
        .unwrap_or_else(|| "—".to_string())
}

#[cfg(test)]
mod tests {
    use super::human_size;

    #[test]
    fn test_human_sizes() {
        assert_eq!(human_size(0), "0.0 o");
        assert_eq!(human_size(1024), "1.0 Ko");
        assert_eq!(human_size(1024 * 1024), "1.0 Mo");
        assert_eq!(human_size(1024 * 1024 * 1024), "1.0 Go");
    }
}
