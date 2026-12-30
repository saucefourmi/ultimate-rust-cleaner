use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cleaner_core::actions::{format_csv, perform_action_with_provider};
use cleaner_core::config::{
    check_reminder_status, load_config_or_default, push_undo_batch, record_history_entry,
    save_config_to,
};
use cleaner_core::local_trash::{LocalTrash, TRASH_DIR_NAME, TrashedItem};
use cleaner_core::models::{
    ActionKind, ActionReport, AppConfig, CustomRule, DashboardSummary, DiskInfo, HistoryEntry,
    Item, ReminderStatus, RiskLevel, ScanOptions, ScanReport, SkippedEntry, Tab, ThemeMode,
    format_io_error, format_unix_ts, human_size, now_timestamp_string, now_unix_secs,
};
use cleaner_core::organize::undo_organize_batch;
use cleaner_core::platform::{PlatformContext, TargetPlatform};
use cleaner_core::safety::{assess_item_risk_for, is_protected_with};
use cleaner_core::scanners::{scan, scan_dashboard_summary};
use cleaner_core::similar_photos::load_thumbnail_png;

uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Error)]
pub enum CleanerError {
    Message { detail: String },
}

impl fmt::Display for CleanerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message { detail } => write!(f, "{detail}"),
        }
    }
}

impl std::error::Error for CleanerError {}

impl From<String> for CleanerError {
    fn from(detail: String) -> Self {
        Self::Message { detail }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, uniffi::Enum)]
pub enum FfiTab {
    Dashboard,
    Clean,
    Duplicates,
    SimilarPhotos,
    Big,
    Old,
    Empty,
    Disk,
    Organize,
    Settings,
}

impl From<FfiTab> for Tab {
    fn from(t: FfiTab) -> Self {
        match t {
            FfiTab::Dashboard => Tab::Dashboard,
            FfiTab::Clean => Tab::Clean,
            FfiTab::Duplicates => Tab::Duplicates,
            FfiTab::SimilarPhotos => Tab::SimilarPhotos,
            FfiTab::Big => Tab::Big,
            FfiTab::Old => Tab::Old,
            FfiTab::Empty => Tab::Empty,
            FfiTab::Disk => Tab::Disk,
            FfiTab::Organize => Tab::Organize,
            FfiTab::Settings => Tab::Settings,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, uniffi::Enum)]
pub enum FfiRiskLevel {
    Safe,
    Review,
    Caution,
}

impl From<RiskLevel> for FfiRiskLevel {
    fn from(r: RiskLevel) -> Self {
        match r {
            RiskLevel::Safe => Self::Safe,
            RiskLevel::Review => Self::Review,
            RiskLevel::Caution => Self::Caution,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, uniffi::Enum)]
pub enum FfiThemeMode {
    Light,
    Dark,
    System,
}

impl From<ThemeMode> for FfiThemeMode {
    fn from(m: ThemeMode) -> Self {
        match m {
            ThemeMode::Light => Self::Light,
            ThemeMode::Dark => Self::Dark,
            ThemeMode::System => Self::System,
        }
    }
}

impl From<FfiThemeMode> for ThemeMode {
    fn from(m: FfiThemeMode) -> Self {
        match m {
            FfiThemeMode::Light => Self::Light,
            FfiThemeMode::Dark => Self::Dark,
            FfiThemeMode::System => Self::System,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, uniffi::Enum)]
pub enum FfiActionKind {
    Trash,
    PermanentDelete,
    Organize,
    EmptyBin,
}

impl From<FfiActionKind> for ActionKind {
    fn from(a: FfiActionKind) -> Self {
        match a {
            FfiActionKind::Trash => Self::Trash,
            FfiActionKind::PermanentDelete => Self::PermanentDelete,
            FfiActionKind::Organize => Self::Organize,
            FfiActionKind::EmptyBin => Self::EmptyBin,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, uniffi::Enum)]
pub enum FfiReminderStatus {
    NotDue,
    DueNeverCleaned,
    DueAfterDays { days: u64 },
}

impl From<ReminderStatus> for FfiReminderStatus {
    fn from(s: ReminderStatus) -> Self {
        match s {
            ReminderStatus::NotDue => Self::NotDue,
            ReminderStatus::DueNeverCleaned => Self::DueNeverCleaned,
            ReminderStatus::DueAfterDays(days) => Self::DueAfterDays { days },
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiDiskInfo {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub available: u64,
}

impl From<FfiDiskInfo> for DiskInfo {
    fn from(d: FfiDiskInfo) -> Self {
        Self {
            name: d.name,
            mount: PathBuf::from(d.mount),
            total: d.total,
            available: d.available,
        }
    }
}

impl From<DiskInfo> for FfiDiskInfo {
    fn from(d: DiskInfo) -> Self {
        Self {
            name: d.name,
            mount: d.mount.to_string_lossy().to_string(),
            total: d.total,
            available: d.available,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiItem {
    pub path: String,
    pub file_name: String,
    pub parent_dir: String,
    pub size: u64,
    pub human_size: String,
    pub info: String,
    pub checked: bool,
    pub group_id: Option<u32>,
    pub modified_ts: Option<i64>,
    pub modified_display: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub similarity_distance: Option<u32>,
    pub target_preview: Option<String>,
    pub risk_level: FfiRiskLevel,
    pub risk_reason: String,
}

impl FfiItem {
    fn from_core(tab: Tab, item: Item) -> Self {
        let risk = assess_item_risk_for(tab, &item, TargetPlatform::Android);
        let file_name = item
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| item.path.to_string_lossy().to_string());
        let parent_dir = item
            .path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let modified_display = item
            .modified_ts
            .map(format_unix_ts)
            .unwrap_or_else(|| "—".to_string());
        let (width, height) = match item.dimensions {
            Some((w, h)) => (Some(w), Some(h)),
            None => (None, None),
        };
        Self {
            path: item.path.to_string_lossy().to_string(),
            file_name,
            parent_dir,
            size: item.size,
            human_size: human_size(item.size),
            info: item.info,
            checked: item.checked,
            group_id: item.group_id.map(|g| g as u32),
            modified_ts: item.modified_ts,
            modified_display,
            width,
            height,
            similarity_distance: item.similarity_distance,
            target_preview: item
                .target_preview
                .map(|p| p.to_string_lossy().to_string()),
            risk_level: risk.level.into(),
            risk_reason: risk.reason.to_string(),
        }
    }

    fn into_core(self) -> Item {
        let mut item = Item::new(PathBuf::from(self.path), self.size, self.info, self.checked);
        item.group_id = self.group_id.map(|g| g as usize);
        item.modified_ts = self.modified_ts;
        item.dimensions = match (self.width, self.height) {
            (Some(w), Some(h)) => Some((w, h)),
            _ => None,
        };
        item.similarity_distance = self.similarity_distance;
        item.target_preview = self.target_preview.map(PathBuf::from);
        item
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiSkippedEntry {
    pub path: String,
    pub reason: String,
}

impl From<SkippedEntry> for FfiSkippedEntry {
    fn from(s: SkippedEntry) -> Self {
        Self {
            path: s.path.to_string_lossy().to_string(),
            reason: s.reason,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiScanReport {
    pub items: Vec<FfiItem>,
    pub skipped: Vec<FfiSkippedEntry>,
    pub cancelled: bool,
    pub scanned_count: u64,
    pub total_bytes: u64,
}

impl FfiScanReport {
    fn from_core(tab: Tab, report: ScanReport) -> Self {
        let total_bytes: u64 = report.items.iter().map(|i| i.size).sum();
        Self {
            items: report
                .items
                .into_iter()
                .map(|i| FfiItem::from_core(tab, i))
                .collect(),
            skipped: report.skipped.into_iter().map(Into::into).collect(),
            cancelled: report.cancelled,
            scanned_count: report.scanned_count as u64,
            total_bytes,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiDashboardSummary {
    pub disks: Vec<FfiDiskInfo>,
    pub reclaimable_bytes: u64,
    pub reclaimable_count: u64,
    pub skipped_count: u64,
    pub trash_count: u64,
    pub trash_bytes: u64,
    pub cancelled: bool,
}

impl FfiDashboardSummary {
    fn from_core(summary: DashboardSummary, trash_count: usize, trash_bytes: u64) -> Self {
        Self {
            disks: summary.disks.into_iter().map(Into::into).collect(),
            reclaimable_bytes: summary.reclaimable_bytes,
            reclaimable_count: summary.reclaimable_count as u64,
            skipped_count: summary.skipped_count as u64,
            trash_count: trash_count as u64,
            trash_bytes,
            cancelled: summary.cancelled,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiActionReport {
    pub action_label: String,
    pub status: String,
    pub removed_paths: Vec<String>,
    pub skipped: Vec<FfiSkippedEntry>,
    pub processed_count: u64,
    pub freed_bytes: u64,
}

impl From<ActionReport> for FfiActionReport {
    fn from(r: ActionReport) -> Self {
        Self {
            action_label: r.action_label,
            status: r.status,
            removed_paths: r
                .removed
                .into_iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
            skipped: r.skipped.into_iter().map(Into::into).collect(),
            processed_count: r.processed_count as u64,
            freed_bytes: r.freed_bytes,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiCustomRule {
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub extensions: Vec<String>,
    pub name_contains: String,
    pub target_folder: String,
    pub by_month: bool,
}

impl From<CustomRule> for FfiCustomRule {
    fn from(r: CustomRule) -> Self {
        Self {
            id: r.id,
            name: r.name,
            enabled: r.enabled,
            extensions: r.extensions,
            name_contains: r.name_contains,
            target_folder: r.target_folder,
            by_month: r.by_month,
        }
    }
}

impl From<FfiCustomRule> for CustomRule {
    fn from(r: FfiCustomRule) -> Self {
        Self {
            id: r.id,
            name: r.name,
            enabled: r.enabled,
            extensions: r.extensions,
            name_contains: r.name_contains,
            target_folder: r.target_folder,
            by_month: r.by_month,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiHistoryEntry {
    pub timestamp: String,
    pub action: String,
    pub processed_count: u64,
    pub freed_bytes: u64,
    pub error_count: u64,
    pub details: String,
}

impl From<HistoryEntry> for FfiHistoryEntry {
    fn from(e: HistoryEntry) -> Self {
        Self {
            timestamp: e.timestamp,
            action: e.action,
            processed_count: e.processed_count as u64,
            freed_bytes: e.freed_bytes,
            error_count: e.error_count as u64,
            details: e.details,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiUndoBatchSummary {
    pub id: u64,
    pub timestamp: String,
    pub move_count: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiConfigSnapshot {
    pub theme: FfiThemeMode,
    pub last_folder: Option<String>,
    pub min_mb: u64,
    pub days: u64,
    pub by_month: bool,
    pub similar_threshold: u32,
    pub excluded_dirs: Vec<String>,
    pub custom_rules: Vec<FfiCustomRule>,
    pub reminder_enabled: bool,
    pub reminder_interval_days: u32,
    pub reminder_snoozed_until_ts: Option<i64>,
    pub reminder_snoozed_display: Option<String>,
    pub last_cleanup_ts: Option<i64>,
    pub last_cleanup_display: String,
    pub reminder_status: FfiReminderStatus,
    pub undo_batches: Vec<FfiUndoBatchSummary>,
    pub action_history: Vec<FfiHistoryEntry>,
}

impl FfiConfigSnapshot {
    fn from_config(cfg: &AppConfig) -> Self {
        let now = now_unix_secs();
        let reminder_status = check_reminder_status(cfg, now).into();
        let last_cleanup_display = cfg
            .last_cleanup_ts
            .map(format_unix_ts)
            .unwrap_or_else(|| "Aucun pour le moment".to_string());
        let reminder_snoozed_display = cfg.reminder.snoozed_until_ts.map(format_unix_ts);
        Self {
            theme: cfg.theme.into(),
            last_folder: cfg
                .last_folder
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            min_mb: cfg.min_mb,
            days: cfg.days,
            by_month: cfg.by_month,
            similar_threshold: cfg.similar_threshold,
            excluded_dirs: cfg
                .excluded_dirs
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
            custom_rules: cfg.custom_rules.iter().cloned().map(Into::into).collect(),
            reminder_enabled: cfg.reminder.enabled,
            reminder_interval_days: cfg.reminder.interval_days,
            reminder_snoozed_until_ts: cfg.reminder.snoozed_until_ts,
            reminder_snoozed_display,
            last_cleanup_ts: cfg.last_cleanup_ts,
            last_cleanup_display,
            reminder_status,
            undo_batches: cfg
                .undo_history
                .iter()
                .rev()
                .map(|b| FfiUndoBatchSummary {
                    id: b.id,
                    timestamp: b.timestamp.clone(),
                    move_count: b.moves.len() as u64,
                })
                .collect(),
            action_history: cfg.action_history.iter().cloned().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiTrashedItem {
    pub id: String,
    pub name: String,
    pub original_path: String,
    pub size: u64,
    pub human_size: String,
    pub is_dir: bool,
    pub trashed_at_display: String,
}

impl From<TrashedItem> for FfiTrashedItem {
    fn from(t: TrashedItem) -> Self {
        let name = t
            .original_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| t.original_path.to_string_lossy().to_string());
        Self {
            id: t.id,
            name,
            original_path: t.original_path.to_string_lossy().to_string(),
            size: t.size,
            human_size: human_size(t.size),
            is_dir: t.is_dir,
            trashed_at_display: t.trashed_at_display,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiDirectoryEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub child_count: u32,
}

#[uniffi::export(callback_interface)]
pub trait ScanProgressCallback: Send + Sync {
    fn on_progress(&self, scanned: u64, stage: String, fraction: Option<f32>);
}

#[derive(uniffi::Object)]
pub struct AndroidCleanerEngine {
    config_path: PathBuf,
    storage_root: PathBuf,
    trash_dir: PathBuf,
    config: Mutex<AppConfig>,
    cancel_flag: Arc<AtomicBool>,
}

impl AndroidCleanerEngine {
    fn platform_ctx(&self) -> PlatformContext {
        PlatformContext::android(self.storage_root.clone(), self.trash_dir.clone())
    }

    fn local_trash(&self) -> LocalTrash {
        LocalTrash::new(self.trash_dir.clone(), self.platform_ctx())
    }

    fn mutate_config<F>(&self, f: F) -> Result<FfiConfigSnapshot, CleanerError>
    where
        F: FnOnce(&mut AppConfig),
    {
        let mut cfg = self
            .config
            .lock()
            .map_err(|_| CleanerError::Message {
                detail: "Verrou interne de configuration corrompu.".into(),
            })?;
        f(&mut cfg);
        save_config_to(&self.config_path, &cfg).map_err(CleanerError::from)?;
        Ok(FfiConfigSnapshot::from_config(&cfg))
    }
}

#[uniffi::export]
impl AndroidCleanerEngine {
    #[uniffi::constructor]
    pub fn new(config_path: String, storage_root: String) -> Arc<Self> {
        let cfg_path = PathBuf::from(config_path);
        let root_path = PathBuf::from(storage_root);
        let trash_dir = root_path.join(TRASH_DIR_NAME);
        let (mut cfg, _) = load_config_or_default(&cfg_path);
        if cfg.last_folder.is_none() {
            cfg.last_folder = Some(root_path.clone());
        }
        Arc::new(Self {
            config_path: cfg_path,
            storage_root: root_path,
            trash_dir,
            config: Mutex::new(cfg),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn cancel_current_operation(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }

    pub fn get_config(&self) -> FfiConfigSnapshot {
        let cfg = self.config.lock().unwrap_or_else(|e| e.into_inner());
        FfiConfigSnapshot::from_config(&cfg)
    }

    pub fn set_theme(&self, theme: FfiThemeMode) -> Result<FfiConfigSnapshot, CleanerError> {
        self.mutate_config(|cfg| {
            cfg.theme = theme.into();
        })
    }

    pub fn set_scan_params(
        &self,
        min_mb: u64,
        days: u64,
        by_month: bool,
        similar_threshold: u32,
    ) -> Result<FfiConfigSnapshot, CleanerError> {
        self.mutate_config(|cfg| {
            cfg.min_mb = min_mb.max(1);
            cfg.days = days.max(1);
            cfg.by_month = by_month;
            cfg.similar_threshold = similar_threshold.min(20);
        })
    }

    pub fn set_last_folder(&self, folder: String) -> Result<FfiConfigSnapshot, CleanerError> {
        self.mutate_config(|cfg| {
            cfg.last_folder = Some(PathBuf::from(folder));
        })
    }

    pub fn add_excluded_dir(&self, dir: String) -> Result<FfiConfigSnapshot, CleanerError> {
        let candidate = PathBuf::from(dir);
        self.mutate_config(|cfg| {
            if !cfg.excluded_dirs.contains(&candidate) {
                cfg.excluded_dirs.push(candidate);
            }
        })
    }

    pub fn remove_excluded_dir(&self, dir: String) -> Result<FfiConfigSnapshot, CleanerError> {
        let candidate = PathBuf::from(dir);
        self.mutate_config(|cfg| {
            cfg.excluded_dirs.retain(|d| d != &candidate);
        })
    }

    pub fn set_reminder(
        &self,
        enabled: bool,
        interval_days: u32,
    ) -> Result<FfiConfigSnapshot, CleanerError> {
        self.mutate_config(|cfg| {
            cfg.reminder.enabled = enabled;
            cfg.reminder.interval_days = interval_days.max(1);
        })
    }

    pub fn snooze_reminder(&self, days: u32) -> Result<FfiConfigSnapshot, CleanerError> {
        let until = now_unix_secs() + i64::from(days.max(1)) * 86_400;
        self.mutate_config(|cfg| {
            cfg.reminder.snoozed_until_ts = Some(until);
        })
    }

    pub fn reset_reminder_snooze(&self) -> Result<FfiConfigSnapshot, CleanerError> {
        self.mutate_config(|cfg| {
            cfg.reminder.snoozed_until_ts = None;
        })
    }

    pub fn clear_history(&self) -> Result<FfiConfigSnapshot, CleanerError> {
        self.mutate_config(|cfg| {
            cfg.action_history.clear();
        })
    }

    pub fn upsert_custom_rule(
        &self,
        rule: FfiCustomRule,
    ) -> Result<FfiConfigSnapshot, CleanerError> {
        let mut core_rule: CustomRule = rule.into();
        if core_rule.id == 0 {
            core_rule.id = now_unix_secs() as u64;
        }
        self.mutate_config(|cfg| {
            if let Some(existing) = cfg.custom_rules.iter_mut().find(|r| r.id == core_rule.id) {
                *existing = core_rule;
            } else {
                cfg.custom_rules.push(core_rule);
            }
        })
    }

    pub fn delete_custom_rule(&self, rule_id: u64) -> Result<FfiConfigSnapshot, CleanerError> {
        self.mutate_config(|cfg| {
            cfg.custom_rules.retain(|r| r.id != rule_id);
        })
    }

    pub fn toggle_custom_rule(
        &self,
        rule_id: u64,
        enabled: bool,
    ) -> Result<FfiConfigSnapshot, CleanerError> {
        self.mutate_config(|cfg| {
            if let Some(r) = cfg.custom_rules.iter_mut().find(|r| r.id == rule_id) {
                r.enabled = enabled;
            }
        })
    }

    pub fn scan_dashboard(
        &self,
        disks: Vec<FfiDiskInfo>,
        callback: Box<dyn ScanProgressCallback>,
    ) -> FfiDashboardSummary {
        self.cancel_flag.store(false, Ordering::Relaxed);
        let excluded = {
            let cfg = self.config.lock().unwrap_or_else(|e| e.into_inner());
            cfg.excluded_dirs.clone()
        };
        let ctx = self.platform_ctx();
        let core_disks: Vec<DiskInfo> = disks.into_iter().map(Into::into).collect();
        let summary = scan_dashboard_summary(
            core_disks,
            &excluded,
            &ctx,
            &self.cancel_flag,
            &mut |scanned, stage, frac| {
                callback.on_progress(scanned as u64, stage, frac);
            },
        );
        let trash = self.local_trash();
        let trashed_items = trash.list_items();
        let trash_bytes: u64 = trashed_items.iter().map(|i| i.size).sum();
        FfiDashboardSummary::from_core(summary, trashed_items.len(), trash_bytes)
    }

    pub fn run_scan(
        &self,
        tab: FfiTab,
        folder: String,
        callback: Box<dyn ScanProgressCallback>,
    ) -> FfiScanReport {
        self.cancel_flag.store(false, Ordering::Relaxed);
        let core_tab: Tab = tab.into();
        let cfg = self.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let target_folder = if folder.trim().is_empty() {
            self.storage_root.clone()
        } else {
            PathBuf::from(folder)
        };
        let options = ScanOptions {
            tab: core_tab,
            folder: target_folder,
            min_mb: cfg.min_mb,
            days: cfg.days,
            by_month: cfg.by_month,
            similar_threshold: cfg.similar_threshold,
            excluded_dirs: cfg.excluded_dirs,
            custom_rules: cfg.custom_rules,
        };
        let ctx = self.platform_ctx();
        let report = scan(&options, &ctx, &self.cancel_flag, &mut |scanned, stage, frac| {
            callback.on_progress(scanned as u64, stage, frac);
        });
        FfiScanReport::from_core(core_tab, report)
    }

    pub fn perform_action(
        &self,
        _tab: FfiTab,
        action: FfiActionKind,
        selected_items: Vec<FfiItem>,
        all_items: Vec<FfiItem>,
    ) -> FfiActionReport {
        let mut group_totals: HashMap<usize, usize> = HashMap::new();
        for item in &all_items {
            if let Some(gid) = item.group_id {
                *group_totals.entry(gid as usize).or_insert(0) += 1;
            }
        }
        let core_selected: Vec<Item> = selected_items.into_iter().map(FfiItem::into_core).collect();
        let excluded = {
            let cfg = self.config.lock().unwrap_or_else(|e| e.into_inner());
            cfg.excluded_dirs.clone()
        };
        let ctx = self.platform_ctx();
        let mut trash = self.local_trash();
        let core_action: ActionKind = action.into();

        let report = perform_action_with_provider(
            core_action,
            core_selected,
            &group_totals,
            &excluded,
            core_action == ActionKind::PermanentDelete,
            &ctx,
            &mut trash,
        );

        let _ = self.mutate_config(|cfg| {
            if let Some(batch) = report.undo_batch.clone() {
                push_undo_batch(cfg, batch);
            }
            if matches!(
                core_action,
                ActionKind::Trash | ActionKind::EmptyBin | ActionKind::PermanentDelete
            ) && (report.processed_count > 0 || report.skipped.is_empty())
            {
                cfg.last_cleanup_ts = Some(now_unix_secs());
                cfg.reminder.snoozed_until_ts = None;
            }
            record_history_entry(
                cfg,
                HistoryEntry {
                    timestamp: now_timestamp_string(),
                    action: report.action_label.clone(),
                    processed_count: report.processed_count,
                    freed_bytes: report.freed_bytes,
                    error_count: report.skipped.len(),
                    details: report.status.clone(),
                },
            );
        });

        report.into()
    }

    pub fn undo_last_organize(&self) -> Result<FfiActionReport, CleanerError> {
        let batch = {
            let mut cfg = self
                .config
                .lock()
                .map_err(|_| CleanerError::Message {
                    detail: "Verrou de configuration indisponible.".into(),
                })?;
            let Some(b) = cfg.undo_history.pop() else {
                return Err(CleanerError::Message {
                    detail: "Aucun rangement à annuler.".into(),
                });
            };
            let _ = save_config_to(&self.config_path, &cfg);
            b
        };

        let report = undo_organize_batch(batch);
        let _ = self.mutate_config(|cfg| {
            if let Some(remaining) = report.undo_batch.clone() {
                push_undo_batch(cfg, remaining);
            }
            record_history_entry(
                cfg,
                HistoryEntry {
                    timestamp: now_timestamp_string(),
                    action: report.action_label.clone(),
                    processed_count: report.processed_count,
                    freed_bytes: report.freed_bytes,
                    error_count: report.skipped.len(),
                    details: report.status.clone(),
                },
            );
        });

        Ok(report.into())
    }

    pub fn list_trash(&self) -> Vec<FfiTrashedItem> {
        self.local_trash()
            .list_items()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn restore_trash_item(&self, id: String) -> Result<String, CleanerError> {
        let mut trash = self.local_trash();
        let restored = trash.restore_item(&id).map_err(CleanerError::from)?;
        let restored_str = restored.to_string_lossy().to_string();
        let _ = self.mutate_config(|cfg| {
            record_history_entry(
                cfg,
                HistoryEntry {
                    timestamp: now_timestamp_string(),
                    action: "Restauration depuis la corbeille".into(),
                    processed_count: 1,
                    freed_bytes: 0,
                    error_count: 0,
                    details: format!("Restauré : {restored_str}"),
                },
            );
        });
        Ok(restored_str)
    }

    pub fn delete_trash_item_permanently(&self, id: String) -> Result<u64, CleanerError> {
        let mut trash = self.local_trash();
        let freed = trash.delete_permanently(&id).map_err(CleanerError::from)?;
        let _ = self.mutate_config(|cfg| {
            record_history_entry(
                cfg,
                HistoryEntry {
                    timestamp: now_timestamp_string(),
                    action: "Suppression définitive (corbeille)".into(),
                    processed_count: 1,
                    freed_bytes: freed,
                    error_count: 0,
                    details: format!("1 élément supprimé définitivement ({}).", human_size(freed)),
                },
            );
        });
        Ok(freed)
    }

    pub fn empty_trash(&self) -> Result<FfiActionReport, CleanerError> {
        let mut trash = self.local_trash();
        let (count, freed) = trash.empty_all().map_err(CleanerError::from)?;
        let status = format!(
            "Corbeille vidée : {count} élément(s) supprimé(s) définitivement ({}).",
            human_size(freed)
        );
        let _ = self.mutate_config(|cfg| {
            cfg.last_cleanup_ts = Some(now_unix_secs());
            cfg.reminder.snoozed_until_ts = None;
            record_history_entry(
                cfg,
                HistoryEntry {
                    timestamp: now_timestamp_string(),
                    action: ActionKind::EmptyBin.label().to_string(),
                    processed_count: count,
                    freed_bytes: freed,
                    error_count: 0,
                    details: status.clone(),
                },
            );
        });
        Ok(FfiActionReport {
            action_label: ActionKind::EmptyBin.label().to_string(),
            status,
            removed_paths: Vec::new(),
            skipped: Vec::new(),
            processed_count: count as u64,
            freed_bytes: freed,
        })
    }

    pub fn export_csv_to_file(
        &self,
        items: Vec<FfiItem>,
        output_path: String,
    ) -> Result<String, CleanerError> {
        let core_items: Vec<Item> = items.into_iter().map(FfiItem::into_core).collect();
        let csv = format_csv(&core_items);
        let path = Path::new(&output_path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| CleanerError::from(format_io_error(&e)))?;
        }
        fs::write(path, csv).map_err(|e| CleanerError::from(format_io_error(&e)))?;
        Ok(output_path)
    }

    pub fn load_thumbnail_png(
        &self,
        path: String,
        max_dim: u32,
    ) -> Result<Vec<u8>, CleanerError> {
        load_thumbnail_png(Path::new(&path), max_dim.clamp(64, 1024)).map_err(CleanerError::from)
    }

    pub fn list_subdirectories(&self, folder: String) -> Vec<FfiDirectoryEntry> {
        let target = if folder.trim().is_empty() {
            self.storage_root.clone()
        } else {
            PathBuf::from(folder)
        };
        let Ok(entries) = fs::read_dir(&target) else {
            return Vec::new();
        };
        let ctx = self.platform_ctx();
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if !meta.is_dir() {
                continue;
            }
            if is_protected_with(&path, &[], &ctx)
                && !matches!(name.to_lowercase().as_str(), "android" | "media")
            {
                continue;
            }
            let child_count = fs::read_dir(&path)
                .map(|rd| rd.flatten().take(1000).count() as u32)
                .unwrap_or(0);
            out.push(FfiDirectoryEntry {
                name,
                path: path.to_string_lossy().to_string(),
                is_dir: true,
                child_count,
            });
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    pub fn format_size(&self, bytes: u64) -> String {
        human_size(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct NoopProgress;
    impl ScanProgressCallback for NoopProgress {
        fn on_progress(&self, _scanned: u64, _stage: String, _fraction: Option<f32>) {}
    }

    fn setup_engine(label: &str) -> (PathBuf, Arc<AndroidCleanerEngine>) {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "urc_ffi_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&root);
        let storage = root.join("storage");
        fs::create_dir_all(&storage).unwrap();
        let cfg_path = root.join("config.json");
        let engine = AndroidCleanerEngine::new(
            cfg_path.to_string_lossy().to_string(),
            storage.to_string_lossy().to_string(),
        );
        (root, engine)
    }

    #[test]
    fn test_engine_scan_trash_restore_and_organize_undo() {
        let (root, engine) = setup_engine("full_flow");
        let storage = root.join("storage");
        let dl = storage.join("Download");
        fs::create_dir_all(&dl).unwrap();

        let partial = dl.join("big.crdownload");
        let dup1 = dl.join("dup1.txt");
        let dup2 = dl.join("dup2.txt");
        let doc = dl.join("Facture_2026.pdf");
        fs::write(&partial, b"incomplete").unwrap();
        fs::write(&dup1, b"duplicate-content-123").unwrap();
        fs::write(&dup2, b"duplicate-content-123").unwrap();
        fs::write(&doc, b"pdf-content").unwrap();

        // 1. Dashboard & Clean
        let dash = engine.scan_dashboard(
            vec![FfiDiskInfo {
                name: "Stockage interne".into(),
                mount: storage.to_string_lossy().to_string(),
                total: 128_000_000_000,
                available: 42_000_000_000,
            }],
            Box::new(NoopProgress),
        );
        assert_eq!(dash.reclaimable_count, 1);
        assert_eq!(dash.reclaimable_bytes, 10);

        let clean_report = engine.run_scan(
            FfiTab::Clean,
            storage.to_string_lossy().to_string(),
            Box::new(NoopProgress),
        );
        assert_eq!(clean_report.items.len(), 1);
        assert_eq!(clean_report.items[0].risk_level, FfiRiskLevel::Safe);

        // 2. Mise à la corbeille locale + restauration
        let action_report = engine.perform_action(
            FfiTab::Clean,
            FfiActionKind::Trash,
            clean_report.items.clone(),
            clean_report.items,
        );
        assert_eq!(action_report.processed_count, 1);
        assert!(!partial.exists());

        let trashed = engine.list_trash();
        assert_eq!(trashed.len(), 1);
        let restored = engine.restore_trash_item(trashed[0].id.clone()).unwrap();
        assert_eq!(PathBuf::from(restored), partial);
        assert!(partial.exists());

        // 3. Doublons avec protection d'un survivant
        let dup_report = engine.run_scan(
            FfiTab::Duplicates,
            dl.to_string_lossy().to_string(),
            Box::new(NoopProgress),
        );
        assert_eq!(dup_report.items.len(), 2);
        // Même si tout est envoyé en sélection, 1 copie survit obligatoirement !
        let dup_action = engine.perform_action(
            FfiTab::Duplicates,
            FfiActionKind::Trash,
            dup_report.items.clone(),
            dup_report.items,
        );
        assert_eq!(dup_action.processed_count, 1);
        assert_eq!(dup_action.skipped.len(), 1);

        // 4. Rangement avec règle personnalisée + annulation
        engine
            .upsert_custom_rule(FfiCustomRule {
                id: 0,
                name: "Factures".into(),
                enabled: true,
                extensions: vec!["pdf".into()],
                name_contains: "facture".into(),
                target_folder: "Documents/Factures".into(),
                by_month: false,
            })
            .unwrap();
        let org_sim = engine.run_scan(
            FfiTab::Organize,
            dl.to_string_lossy().to_string(),
            Box::new(NoopProgress),
        );
        assert!(org_sim.items.iter().any(|i| i.file_name == "Facture_2026.pdf"));
        let org_exec = engine.perform_action(
            FfiTab::Organize,
            FfiActionKind::Organize,
            org_sim.items.clone(),
            org_sim.items,
        );
        assert!(org_exec.processed_count >= 1);
        assert!(dl.join("Documents/Factures/Facture_2026.pdf").exists());

        let undo_report = engine.undo_last_organize().unwrap();
        assert!(undo_report.processed_count >= 1);
        assert!(doc.exists());

        // 5. Export CSV
        let csv_path = root.join("export.csv");
        engine
            .export_csv_to_file(vec![], csv_path.to_string_lossy().to_string())
            .unwrap();
        assert!(csv_path.exists());

        let _ = fs::remove_dir_all(&root);
    }
}
