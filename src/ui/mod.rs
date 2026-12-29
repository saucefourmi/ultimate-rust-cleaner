mod dashboard;
mod disk_chart;
mod organize_view;
mod results;
mod settings_view;
mod similar_view;
mod startup_view;
mod theme;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use eframe::egui::{self, Color32, Rounding, Vec2};

use crate::actions::{format_csv, perform_action};
use crate::config::{
    check_reminder_status, load_config, push_undo_batch, record_history_entry, save_config,
};
use crate::models::{
    ActionKind, AppConfig, DashboardSummary, HistoryEntry, Item, LARGE_TRASH_THRESHOLD_BYTES,
    ReminderStatus, RiskFilter, RiskLevel, ScanOptions, SkippedEntry, TABS, Tab, ThemeMode,
    WorkerMsg, human_size, now_timestamp_string, now_unix_secs, tab_meta,
};
use crate::organize::undo_organize_batch;
use crate::safety::assess_item_risk;
use crate::scanners::{scan, scan_dashboard_summary};
use crate::startup::{
    StartupEntry, list_startup_entries, open_task_manager, open_windows_startup_settings,
    toggle_startup_entry,
};
use crate::ui::dashboard::DashboardAction;
use crate::ui::organize_view::{OrganizeAction, OrganizeParams, OrganizeViewState, show_organize};
use crate::ui::results::{ResultsViewState, show_results, show_skipped_panel};
use crate::ui::similar_view::{SimilarViewState, show_similar_photos};
use crate::ui::startup_view::{StartupAction, StartupViewState, show_startup};
pub use crate::ui::theme::configure_fonts;
use crate::ui::theme::{
    Palette, WindowControlIcon, apply_native_window_rounding, apply_theme, draw_nav_icon,
    draw_theme_icon, draw_window_control_icon, pill, risk_badge_with_tip, risk_color,
};

pub struct CleanerApp {
    config: AppConfig,
    tab: Tab,
    folder: PathBuf,
    items: Vec<Item>,
    skipped: Vec<SkippedEntry>,
    pending_permanent_fallback: Vec<Item>,
    results_view: ResultsViewState,
    similar_view: SimilarViewState,
    organize_view: OrganizeViewState,
    startup_entries: Vec<StartupEntry>,
    startup_view: StartupViewState,
    dashboard_summary: Option<DashboardSummary>,
    receiver: Option<Receiver<WorkerMsg>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    progress_stage: String,
    progress_scanned: usize,
    progress_fraction: Option<f32>,
    status: String,
    confirm: Option<ActionKind>,
    confirm_irreversible_ack: bool,
    theme_applied: bool,
    native_chrome_theme: Option<ThemeMode>,
    logo_texture: Option<egui::TextureHandle>,
}

impl CleanerApp {
    pub fn new() -> Self {
        let (config, warning) = load_config();
        let folder = config
            .last_folder
            .clone()
            .filter(|p| p.exists())
            .or_else(dirs::download_dir)
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let status = warning.unwrap_or_else(|| "Prêt. Cliquez sur « Analyser ».".into());
        Self {
            config,
            tab: Tab::Dashboard,
            folder,
            items: Vec::new(),
            skipped: Vec::new(),
            pending_permanent_fallback: Vec::new(),
            results_view: ResultsViewState::default(),
            similar_view: SimilarViewState::default(),
            organize_view: OrganizeViewState::default(),
            startup_entries: Vec::new(),
            startup_view: StartupViewState::default(),
            dashboard_summary: None,
            receiver: None,
            cancel_flag: None,
            progress_stage: String::new(),
            progress_scanned: 0,
            progress_fraction: None,
            status,
            confirm: None,
            confirm_irreversible_ack: false,
            theme_applied: false,
            native_chrome_theme: None,
            logo_texture: None,
        }
    }

    fn persist_config(&mut self) {
        self.config.last_folder = Some(self.folder.clone());
        if let Err(err) = save_config(&self.config) {
            self.status = format!("Sauvegarde des préférences impossible : {err}");
        }
    }

    fn group_totals(&self) -> HashMap<usize, usize> {
        let mut totals = HashMap::new();
        for item in &self.items {
            if let Some(gid) = item.group_id {
                *totals.entry(gid).or_insert(0) += 1;
            }
        }
        totals
    }

    fn spawn(
        &mut self,
        status: &str,
        cancel: Option<Arc<AtomicBool>>,
        job: impl FnOnce(Sender<WorkerMsg>) + Send + 'static,
    ) {
        let (sender, receiver) = channel();
        self.receiver = Some(receiver);
        self.cancel_flag = cancel;
        self.progress_stage = status.into();
        self.progress_scanned = 0;
        self.progress_fraction = None;
        self.status = status.into();
        std::thread::spawn(move || job(sender));
    }

    fn start_startup_scan(&mut self) {
        self.spawn(
            "Lecture des programmes au démarrage…",
            None,
            move |sender| {
                let entries = list_startup_entries();
                let _ = sender.send(WorkerMsg::StartupDone(entries));
            },
        );
    }

    fn start_dashboard_scan(&mut self) {
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let excluded = self.config.excluded_dirs.clone();
        self.spawn(
            "Analyse du tableau de bord…",
            Some(cancel),
            move |sender| {
                let summary = scan_dashboard_summary(
                    &excluded,
                    &cancel_worker,
                    &mut |scanned, stage, frac| {
                        let _ = sender.send(WorkerMsg::Progress {
                            scanned,
                            stage,
                            fraction: frac,
                        });
                    },
                );
                let _ = sender.send(WorkerMsg::DashboardDone(summary));
            },
        );
    }

    fn start_scan(&mut self) {
        if self.tab == Tab::Dashboard {
            self.start_dashboard_scan();
            return;
        }
        self.items.clear();
        self.skipped.clear();
        self.pending_permanent_fallback.clear();
        self.similar_view.clear_cache();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let options = ScanOptions {
            tab: self.tab,
            folder: self.folder.clone(),
            min_mb: self.config.min_mb,
            days: self.config.days,
            by_month: self.config.by_month,
            similar_threshold: self.config.similar_threshold,
            excluded_dirs: self.config.excluded_dirs.clone(),
            custom_rules: self.config.custom_rules.clone(),
        };
        self.spawn("Analyse en cours…", Some(cancel), move |sender| {
            let report = scan(&options, &cancel_worker, &mut |scanned, stage, fraction| {
                let _ = sender.send(WorkerMsg::Progress {
                    scanned,
                    stage,
                    fraction,
                });
            });
            let _ = sender.send(WorkerMsg::ScanDone(report));
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.receiver else {
            return;
        };
        let mut finished = false;
        loop {
            match receiver.try_recv() {
                Ok(WorkerMsg::Progress {
                    scanned,
                    stage,
                    fraction,
                }) => {
                    self.progress_scanned = scanned;
                    self.progress_stage = stage;
                    self.progress_fraction = fraction;
                }
                Ok(WorkerMsg::DashboardDone(summary)) => {
                    if summary.cancelled {
                        self.status = "Analyse du tableau de bord annulée.".into();
                    } else {
                        self.status = format!(
                            "Tableau de bord prêt — {} récupérable(s) sur {} disque(s).",
                            human_size(summary.reclaimable_bytes),
                            summary.disks.len()
                        );
                        self.dashboard_summary = Some(summary);
                    }
                    finished = true;
                    break;
                }
                Ok(WorkerMsg::ScanDone(report)) => {
                    if report.cancelled {
                        self.status = format!(
                            "Analyse annulée ({} élément(s) parcouru(s)).",
                            report.scanned_count
                        );
                        self.items.clear();
                        self.skipped = report.skipped;
                    } else {
                        let total: u64 = report.items.iter().map(|i| i.size).sum();
                        let mut status =
                            format!("{} élément(s), {}.", report.items.len(), human_size(total));
                        if !report.skipped.is_empty() {
                            status += &format!(
                                " {} ignoré(s) (accès refusé ou verrouillé).",
                                report.skipped.len()
                            );
                        }
                        self.items = report.items;
                        self.skipped = report.skipped;
                        self.status = status;
                    }
                    finished = true;
                    break;
                }
                Ok(WorkerMsg::ActionDone(report)) => {
                    let removed: HashSet<PathBuf> = report.removed.into_iter().collect();
                    self.items.retain(|i| !removed.contains(&i.path));
                    if let Some(batch) = report.undo_batch {
                        push_undo_batch(&mut self.config, batch);
                    }
                    if let Some(history) = report.replaced_undo_history {
                        self.config.undo_history = history;
                    }
                    if (report.action_label == ActionKind::Trash.label()
                        || report.action_label == ActionKind::EmptyBin.label()
                        || report.action_label == ActionKind::PermanentDelete.label()
                        || report.action_label == "Mise à la corbeille + suppression définitive")
                        && (report.processed_count > 0 || report.skipped.is_empty())
                    {
                        self.config.last_cleanup_ts = Some(now_unix_secs());
                        self.config.reminder.snoozed_until_ts = None;
                    }
                    self.pending_permanent_fallback = report.trash_failed_items;
                    record_history_entry(
                        &mut self.config,
                        HistoryEntry {
                            timestamp: now_timestamp_string(),
                            action: report.action_label,
                            processed_count: report.processed_count,
                            freed_bytes: report.freed_bytes,
                            error_count: report.skipped.len(),
                            details: report.status.clone(),
                        },
                    );
                    self.skipped = report.skipped;
                    self.status = report.status;
                    self.persist_config();
                    finished = true;
                    break;
                }
                Ok(WorkerMsg::StartupDone(entries)) => {
                    let enabled = entries.iter().filter(|e| e.enabled).count();
                    self.status = format!(
                        "{} programme(s) au démarrage ({enabled} activé(s)).",
                        entries.len()
                    );
                    self.startup_entries = entries;
                    finished = true;
                    break;
                }
                Ok(WorkerMsg::StartupToggled {
                    action_label,
                    result,
                    entries,
                }) => {
                    self.startup_entries = entries;
                    let (details, processed, errors) = match result {
                        Ok(msg) => (msg, 1usize, 0usize),
                        Err(err) => (err, 0usize, 1usize),
                    };
                    record_history_entry(
                        &mut self.config,
                        HistoryEntry {
                            timestamp: now_timestamp_string(),
                            action: action_label,
                            processed_count: processed,
                            freed_bytes: 0,
                            error_count: errors,
                            details: details.clone(),
                        },
                    );
                    self.status = details;
                    self.persist_config();
                    finished = true;
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(80));
                    break;
                }
                Err(_) => {
                    self.status = "Opération interrompue par une erreur.".into();
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            self.receiver = None;
            self.cancel_flag = None;
            self.progress_fraction = None;
        }
    }

    fn export_csv(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("rapport.csv")
            .save_file()
        {
            let csv = format_csv(&self.items);
            self.status = match fs::write(path, csv) {
                Ok(()) => "Rapport exporté.".into(),
                Err(e) => format!("Export impossible : {e}"),
            };
        }
    }

    fn switch_tab(&mut self, next: Tab) {
        if self.tab != next {
            self.tab = next;
            self.items.clear();
            self.skipped.clear();
            self.pending_permanent_fallback.clear();
            self.similar_view.clear_cache();
            self.results_view.search.clear();
            self.results_view.filter = crate::models::FilterMode::All;
            self.results_view.risk_filter = RiskFilter::All;
            if next == Tab::Startup {
                self.start_startup_scan();
            } else {
                self.status = "Prêt.".into();
            }
        }
    }

    fn ensure_logo_texture(&mut self, ctx: &egui::Context) {
        if self.logo_texture.is_some() {
            return;
        }
        if let Ok(img) = image::load_from_memory(crate::APP_ICON_PNG) {
            let rgba = img.into_rgba8();
            let (w, h) = rgba.dimensions();
            let color_img =
                egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            self.logo_texture =
                Some(ctx.load_texture("app_logo", color_img, egui::TextureOptions::LINEAR));
        }
    }

    fn draw_sidebar_item(
        ui: &mut egui::Ui,
        palette: &Palette,
        meta: &crate::models::TabMeta,
        selected: bool,
        reminder_due: bool,
    ) -> egui::Response {
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), egui::Sense::click());
        let bg = if selected {
            palette.selection_bg
        } else if resp.hovered() {
            palette.elevated
        } else {
            Color32::TRANSPARENT
        };
        let icon_fg = if selected {
            palette.accent
        } else if resp.hovered() {
            palette.text_strong
        } else {
            palette.muted
        };
        let text_fg = if selected || resp.hovered() {
            palette.text_strong
        } else {
            palette.text
        };
        ui.painter().rect_filled(rect, Rounding::same(10.0), bg);
        if selected {
            let bar = egui::Rect::from_min_max(
                egui::Pos2::new(rect.left(), rect.top() + 5.0),
                egui::Pos2::new(rect.left() + 3.0, rect.bottom() - 5.0),
            );
            ui.painter()
                .rect_filled(bar, Rounding::same(2.0), palette.accent);
        }
        draw_nav_icon(
            ui.painter(),
            egui::Pos2::new(rect.left() + 16.0, rect.center().y),
            meta.tab,
            icon_fg,
        );
        ui.painter().text(
            egui::Pos2::new(rect.left() + 34.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            meta.label,
            egui::FontId::proportional(13.5),
            text_fg,
        );
        if meta.tab == Tab::Dashboard && reminder_due {
            ui.painter().circle_filled(
                egui::Pos2::new(rect.right() - 10.0, rect.center().y),
                4.0,
                palette.review,
            );
        } else if !matches!(meta.tab, Tab::Dashboard | Tab::Settings) {
            ui.painter().circle_filled(
                egui::Pos2::new(rect.right() - 10.0, rect.center().y),
                3.5,
                risk_color(meta.risk, palette),
            );
        }
        resp.on_hover_text(format!("{} — {}", meta.risk.label(), meta.beginner_tip))
    }

    fn custom_title_bar(&mut self, ctx: &egui::Context, palette: &Palette, is_maximized: bool) {
        self.ensure_logo_texture(ctx);
        egui::TopBottomPanel::top("custom_title_bar")
            .exact_height(38.0)
            .frame(
                egui::Frame::none()
                    .fill(palette.sidebar)
                    .inner_margin(egui::Margin::symmetric(12.0, 0.0)),
            )
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();

                // Zone de glisser-déposer / double-clic sur la partie libre de la barre.
                let drag_right = (full_rect.right() - 152.0).max(full_rect.left() + 40.0);
                let drag_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(full_rect.left(), full_rect.top() + 5.0),
                    egui::Pos2::new(drag_right, full_rect.bottom()),
                );
                let drag_resp = ui.interact(
                    drag_rect,
                    ui.id().with("titlebar_drag"),
                    egui::Sense::click_and_drag(),
                );
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                } else if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                }

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if let Some(tex) = &self.logo_texture {
                        ui.image((tex.id(), Vec2::splat(20.0)));
                    }
                    ui.label(
                        egui::RichText::new("UltimateRustCleaner")
                            .size(13.5)
                            .strong()
                            .color(palette.text_strong),
                    );
                    ui.label(egui::RichText::new("·").size(13.5).color(palette.subtle));
                    ui.label(
                        egui::RichText::new(tab_meta(self.tab).label)
                            .size(12.5)
                            .color(palette.muted),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        // Fermer
                        let (close_rect, close_resp) =
                            ui.allocate_exact_size(Vec2::new(32.0, 26.0), egui::Sense::click());
                        let (close_bg, close_fg) = if close_resp.hovered() {
                            (palette.caution, palette.on_accent)
                        } else {
                            (Color32::TRANSPARENT, palette.muted)
                        };
                        ui.painter()
                            .rect_filled(close_rect, Rounding::same(8.0), close_bg);
                        draw_window_control_icon(
                            ui.painter(),
                            close_rect.center(),
                            WindowControlIcon::Close,
                            close_fg,
                        );
                        if close_resp.on_hover_text("Fermer").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        // Agrandir / Restaurer
                        let (max_rect, max_resp) =
                            ui.allocate_exact_size(Vec2::new(32.0, 26.0), egui::Sense::click());
                        let (max_bg, max_fg) = if max_resp.hovered() {
                            (palette.elevated, palette.text_strong)
                        } else {
                            (Color32::TRANSPARENT, palette.muted)
                        };
                        ui.painter()
                            .rect_filled(max_rect, Rounding::same(8.0), max_bg);
                        draw_window_control_icon(
                            ui.painter(),
                            max_rect.center(),
                            if is_maximized {
                                WindowControlIcon::Restore
                            } else {
                                WindowControlIcon::Maximize
                            },
                            max_fg,
                        );
                        let max_tip = if is_maximized {
                            "Restaurer"
                        } else {
                            "Agrandir"
                        };
                        if max_resp.on_hover_text(max_tip).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                        }

                        // Réduire
                        let (min_rect, min_resp) =
                            ui.allocate_exact_size(Vec2::new(32.0, 26.0), egui::Sense::click());
                        let (min_bg, min_fg) = if min_resp.hovered() {
                            (palette.elevated, palette.text_strong)
                        } else {
                            (Color32::TRANSPARENT, palette.muted)
                        };
                        ui.painter()
                            .rect_filled(min_rect, Rounding::same(8.0), min_bg);
                        draw_window_control_icon(
                            ui.painter(),
                            min_rect.center(),
                            WindowControlIcon::Minimize,
                            min_fg,
                        );
                        if min_resp.on_hover_text("Réduire").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        // Séparateur discret entre le thème et les boutons de fenêtre
                        ui.add_space(4.0);
                        let (sep_rect, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, 14.0), egui::Sense::hover());
                        ui.painter().line_segment(
                            [sep_rect.center_top(), sep_rect.center_bottom()],
                            egui::Stroke::new(1.0_f32, palette.border),
                        );
                        ui.add_space(4.0);

                        // Bouton thème compact (soleil / lune)
                        let tip = match self.config.theme {
                            ThemeMode::Dark => "Passer en thème clair",
                            ThemeMode::Light => "Passer en thème sombre",
                        };
                        let (theme_rect, theme_resp) =
                            ui.allocate_exact_size(Vec2::new(28.0, 26.0), egui::Sense::click());
                        let (theme_bg, theme_border, theme_fg) = if theme_resp.hovered() {
                            (palette.elevated, palette.accent_soft, palette.accent_soft)
                        } else {
                            (Color32::TRANSPARENT, Color32::TRANSPARENT, palette.muted)
                        };
                        ui.painter().rect(
                            theme_rect,
                            Rounding::same(8.0),
                            theme_bg,
                            egui::Stroke::new(1.0_f32, theme_border),
                        );
                        draw_theme_icon(
                            ui.painter(),
                            theme_rect.center(),
                            self.config.theme,
                            theme_fg,
                        );
                        if theme_resp.on_hover_text(tip).clicked() {
                            self.config.theme = match self.config.theme {
                                ThemeMode::Dark => ThemeMode::Light,
                                ThemeMode::Light => ThemeMode::Dark,
                            };
                            apply_theme(ctx, self.config.theme);
                            self.persist_config();
                        }
                    });
                });
            });
    }

    fn sidebar(
        &mut self,
        ctx: &egui::Context,
        palette: &Palette,
        enabled: bool,
        reminder_due: bool,
    ) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(236.0)
            .frame(
                egui::Frame::none()
                    .fill(palette.sidebar)
                    .stroke(egui::Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;

                let footer_reserve = 78.0;
                let scroll_max = (ui.available_height() - footer_reserve).max(120.0);

                ui.add_enabled_ui(enabled, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(scroll_max)
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                        )
                        .show(ui, |ui| {
                            let mut last_section = "";
                            for meta in TABS.iter().filter(|m| m.tab != Tab::Settings) {
                                if meta.section != last_section {
                                    if !last_section.is_empty() {
                                        ui.add_space(10.0);
                                    }
                                    let section_color = match meta.section {
                                        "Facile · Sûr" => palette.safe,
                                        "Moyen · À vérifier" => palette.review,
                                        "Dangereux" => palette.caution,
                                        _ => palette.subtle,
                                    };
                                    ui.label(
                                        egui::RichText::new(meta.section.to_uppercase())
                                            .size(10.5)
                                            .strong()
                                            .color(section_color),
                                    );
                                    ui.add_space(4.0);
                                    last_section = meta.section;
                                }
                                let selected = self.tab == meta.tab;
                                if Self::draw_sidebar_item(
                                    ui,
                                    palette,
                                    meta,
                                    selected,
                                    reminder_due,
                                )
                                .clicked()
                                {
                                    self.switch_tab(meta.tab);
                                }
                                ui.add_space(2.0);
                            }
                        });
                });

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (dot_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(dot_rect.center(), 3.2, palette.safe);
                        ui.label(
                            egui::RichText::new("100 % local · Corbeille par défaut")
                                .size(11.0)
                                .color(palette.subtle),
                        );
                    });
                    ui.add_space(6.0);
                    ui.add_enabled_ui(enabled, |ui| {
                        let settings_meta = tab_meta(Tab::Settings);
                        if Self::draw_sidebar_item(
                            ui,
                            palette,
                            settings_meta,
                            self.tab == Tab::Settings,
                            false,
                        )
                        .clicked()
                        {
                            self.switch_tab(Tab::Settings);
                        }
                    });
                    ui.add_space(6.0);
                    ui.separator();
                });
            });
    }

    fn controls(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let tab = self.tab;
        if !matches!(tab, Tab::Clean | Tab::Startup | Tab::Shred) {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Choisir un dossier").clicked()
                    && let Some(folder) = rfd::FileDialog::new().pick_folder()
                {
                    self.folder = folder;
                    self.items.clear();
                    self.skipped.clear();
                    self.persist_config();
                }
                ui.label(
                    egui::RichText::new(self.folder.display().to_string()).color(palette.muted),
                );
            });
        }
        ui.horizontal_wrapped(|ui| {
            match tab {
                Tab::SimilarPhotos => {
                    ui.label("Sensibilité :");
                    if ui
                        .add(
                            egui::Slider::new(&mut self.config.similar_threshold, 0..=20)
                                .text("diff. max"),
                        )
                        .on_hover_text("0 = quasi identiques, 10 = tolère plus de différences")
                        .changed()
                    {
                        self.persist_config();
                    }
                }
                Tab::Big => {
                    ui.label("Taille minimale (Mo) :");
                    if ui
                        .add(egui::DragValue::new(&mut self.config.min_mb).range(1..=1_000_000))
                        .changed()
                    {
                        self.persist_config();
                    }
                }
                Tab::Old => {
                    ui.label("Âge minimal (jours) :");
                    if ui
                        .add(egui::DragValue::new(&mut self.config.days).range(1..=20_000))
                        .changed()
                    {
                        self.persist_config();
                    }
                }
                Tab::Organize => {
                    if ui
                        .checkbox(&mut self.config.by_month, "Trier aussi par mois")
                        .changed()
                    {
                        self.items.clear();
                        self.persist_config();
                    }
                }
                _ => {}
            }
            if tab == Tab::Shred {
                if ui.button("Ajouter des fichiers").clicked() {
                    for path in rfd::FileDialog::new().pick_files().unwrap_or_default() {
                        if !self.items.iter().any(|i| i.path == path) {
                            let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                            self.items.push(Item::new(path, size, "À détruire", true));
                        }
                    }
                }
            } else {
                let analyze_btn = egui::Button::new(
                    egui::RichText::new("Analyser")
                        .strong()
                        .color(palette.on_accent),
                )
                .fill(palette.accent)
                .rounding(Rounding::same(10.0));
                if ui.add(analyze_btn).clicked() {
                    self.start_scan();
                }
            }
            if tab == Tab::Disk
                && ui.button("Dossier parent").clicked()
                && let Some(parent) = self.folder.parent().map(Path::to_path_buf)
            {
                self.folder = parent;
                self.start_scan();
            }
            if tab == Tab::Organize
                && !self.config.undo_history.is_empty()
                && ui.button("Annuler le dernier rangement").clicked()
                && let Some(batch) = self.config.undo_history.pop()
            {
                self.items.clear();
                self.persist_config();
                self.spawn("Annulation en cours…", None, move |sender| {
                    let _ = sender.send(WorkerMsg::ActionDone(undo_organize_batch(batch)));
                });
            }
            if tab == Tab::Clean && ui.button("Vider la corbeille").clicked() {
                self.confirm = Some(ActionKind::EmptyBin);
                self.confirm_irreversible_ack = false;
            }
        });
        if !self.items.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if tab != Tab::Startup {
                    if ui.button("Tout décocher").clicked() {
                        self.items.iter_mut().for_each(|i| i.checked = false);
                    }
                    if !matches!(tab, Tab::Duplicates | Tab::SimilarPhotos)
                        && ui.button("Tout cocher").clicked()
                    {
                        self.items.iter_mut().for_each(|i| i.checked = true);
                    }
                    if !matches!(
                        tab,
                        Tab::Startup | Tab::Organize | Tab::Shred | Tab::SimilarPhotos
                    ) {
                        let safe_count = self
                            .items
                            .iter()
                            .filter(|i| assess_item_risk(tab, i).level == RiskLevel::Safe)
                            .count();
                        if ui
                            .add_enabled(
                                safe_count > 0,
                                egui::Button::new(format!(
                                    "Cocher uniquement les faciles ({safe_count})"
                                )),
                            )
                            .on_hover_text(
                                "Coche uniquement les éléments classés « Facile · Sûr » et décoche tous les éléments « Moyen » et « Dangereux ».",
                            )
                            .clicked()
                        {
                            for item in &mut self.items {
                                item.checked = assess_item_risk(tab, item).level == RiskLevel::Safe;
                            }
                        }
                    }
                    let (label, action) = match tab {
                        Tab::Organize => ("Ranger la sélection", ActionKind::Organize),
                        Tab::Shred => ("Détruire définitivement", ActionKind::Shred),
                        _ => ("Mettre à la corbeille", ActionKind::Trash),
                    };
                    let selected = self.items.iter().any(|i| i.checked);
                    let mut btn = egui::Button::new(label);
                    if action == ActionKind::Shred && selected {
                        btn = egui::Button::new(
                            egui::RichText::new(label).color(palette.on_accent).strong(),
                        )
                        .fill(palette.caution)
                        .rounding(Rounding::same(10.0));
                    }
                    if ui.add_enabled(selected, btn).clicked() {
                        self.confirm = Some(action);
                        self.confirm_irreversible_ack = false;
                    }
                }
                if ui.button("Exporter en CSV").clicked() {
                    self.export_csv();
                }
            });
        }
    }

    fn confirmation(&mut self, ctx: &egui::Context, palette: &Palette) {
        let Some(action) = self.confirm else { return };
        let target_items: Vec<Item> = if action == ActionKind::PermanentDelete {
            self.pending_permanent_fallback.clone()
        } else {
            self.items.iter().filter(|i| i.checked).cloned().collect()
        };
        let (small_items, large_items): (Vec<Item>, Vec<Item>) = if action == ActionKind::Trash {
            target_items
                .iter()
                .cloned()
                .partition(|i| i.size < LARGE_TRASH_THRESHOLD_BYTES)
        } else {
            (Vec::new(), Vec::new())
        };
        let has_large_in_trash = action == ActionKind::Trash && !large_items.is_empty();
        let needs_explicit_ack = action.is_irreversible() || has_large_in_trash;

        let count = target_items.len();
        let size: u64 = target_items.iter().map(|i| i.size).sum();
        let large_count = large_items.len();
        let large_size: u64 = large_items.iter().map(|i| i.size).sum();
        let danger_count = if matches!(action, ActionKind::EmptyBin | ActionKind::Organize) {
            0
        } else {
            target_items
                .iter()
                .filter(|i| assess_item_risk(self.tab, i).level == RiskLevel::Caution)
                .count()
        };
        let preview_lines: Vec<String> = target_items
            .iter()
            .take(100)
            .map(|item| {
                if action == ActionKind::Organize
                    && let Some(dest) = &item.target_preview
                {
                    let rel = dest
                        .strip_prefix(&self.folder)
                        .unwrap_or(dest.as_path())
                        .display();
                    let name = item.path.file_name().unwrap_or_default().to_string_lossy();
                    format!("• {name} → {rel}")
                } else if has_large_in_trash {
                    let risk_tag = assess_item_risk(self.tab, item).level.short_label();
                    let tag = if item.size >= LARGE_TRASH_THRESHOLD_BYTES {
                        "[Définitif]"
                    } else {
                        "[Corbeille]"
                    };
                    format!(
                        "• [{risk_tag}] {tag} {} ({})",
                        item.path.display(),
                        human_size(item.size)
                    )
                } else {
                    let risk_tag = assess_item_risk(self.tab, item).level.short_label();
                    format!(
                        "• [{risk_tag}] {} ({})",
                        item.path.display(),
                        human_size(item.size)
                    )
                }
            })
            .collect();
        let question = match action {
            ActionKind::Trash if has_large_in_trash && small_items.is_empty() => format!(
                "Supprimer DÉFINITIVEMENT {large_count} élément(s) volumineux ({}) ?",
                human_size(large_size)
            ),
            ActionKind::Trash if has_large_in_trash => format!(
                "{} élément(s) iront à la corbeille, et {large_count} élément(s) volumineux ({}) seront supprimés DÉFINITIVEMENT.",
                small_items.len(),
                human_size(large_size)
            ),
            ActionKind::Trash => format!(
                "Mettre {count} élément(s) ({}) à la corbeille ?",
                human_size(size)
            ),
            ActionKind::PermanentDelete => format!(
                "Supprimer DÉFINITIVEMENT {count} élément(s) ({}) sans corbeille ?",
                human_size(size)
            ),
            ActionKind::Organize => {
                format!(
                    "Déplacer {count} fichier(s) ({}) selon le classement ?",
                    human_size(size)
                )
            }
            ActionKind::Shred => format!(
                "Détruire DÉFINITIVEMENT {count} fichier(s) ({}) ?",
                human_size(size)
            ),
            ActionKind::EmptyBin => "Vider DÉFINITIVEMENT toute la corbeille Windows ?".into(),
        };

        let mut confirmed = false;
        let mut confirmed_small_only = false;
        let mut cancelled = false;
        egui::Window::new("Aperçu et confirmation")
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(question).size(15.0).strong());
                ui.add_space(4.0);
                if has_large_in_trash {
                    pill(
                        ui,
                        "Les fichiers de 4 Go ou plus ne tiennent pas dans la corbeille Windows.",
                        palette.caution,
                        palette.caution_bg,
                    );
                } else if action == ActionKind::Trash {
                    pill(
                        ui,
                        "Sécurité : les éléments iront dans la corbeille (récupérables).",
                        palette.safe,
                        palette.safe_bg,
                    );
                    if danger_count > 0 {
                        ui.add_space(4.0);
                        pill(
                            ui,
                            &format!(
                                "{danger_count} élément(s) classé(s) « Dangereux » sont dans votre sélection — vérifiez bien la liste ci-dessous."
                            ),
                            palette.caution,
                            palette.caution_bg,
                        );
                    }
                } else if action.is_irreversible() {
                    pill(
                        ui,
                        "Attention : action IRRÉVERSIBLE (pas de corbeille).",
                        palette.caution,
                        palette.caution_bg,
                    );
                }

                if action != ActionKind::EmptyBin && !preview_lines.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Aperçu des éléments concernés :").color(palette.muted),
                    );
                    egui::ScrollArea::vertical()
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for line in &preview_lines {
                                ui.label(line);
                            }
                            if count > 100 {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "… et {} autre(s) élément(s).",
                                        count - 100
                                    ))
                                    .color(palette.muted),
                                );
                            }
                        });
                }

                if needs_explicit_ack {
                    ui.add_space(6.0);
                    let ack_text = if has_large_in_trash {
                        format!(
                            "Je confirme la suppression définitive des {large_count} élément(s) volumineux ({}) sans passer par la corbeille.",
                            human_size(large_size)
                        )
                    } else {
                        "Je comprends que cette action est définitive et irréversible.".to_string()
                    };
                    ui.checkbox(&mut self.confirm_irreversible_ack, ack_text);
                }

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Annuler").clicked() {
                        cancelled = true;
                    }
                    if has_large_in_trash
                        && !small_items.is_empty()
                        && ui.button("Corbeille uniquement (petits fichiers)").clicked()
                    {
                        confirmed_small_only = true;
                    }
                    let can_confirm = !needs_explicit_ack || self.confirm_irreversible_ack;
                    let confirm_label = if has_large_in_trash && !small_items.is_empty() {
                        "Confirmer (suppression définitive incluse)"
                    } else if has_large_in_trash || action == ActionKind::PermanentDelete {
                        "Supprimer définitivement"
                    } else if action.is_irreversible() {
                        "Confirmer définitivement"
                    } else {
                        "Confirmer"
                    };
                    let confirm_btn = if needs_explicit_ack {
                        egui::Button::new(
                            egui::RichText::new(confirm_label)
                                .color(palette.on_accent)
                                .strong(),
                        )
                        .fill(palette.caution)
                        .rounding(Rounding::same(10.0))
                    } else {
                        egui::Button::new(
                            egui::RichText::new(confirm_label)
                                .color(palette.on_accent)
                                .strong(),
                        )
                        .fill(palette.accent)
                        .rounding(Rounding::same(10.0))
                    };
                    if ui.add_enabled(can_confirm, confirm_btn).clicked() {
                        confirmed = true;
                    }
                });
            });

        if cancelled {
            self.confirm = None;
            self.confirm_irreversible_ack = false;
        } else if confirmed_small_only {
            self.confirm = None;
            self.confirm_irreversible_ack = false;
            let totals = self.group_totals();
            let excluded = self.config.excluded_dirs.clone();
            self.spawn("Mise à la corbeille…", None, move |sender| {
                let _ = sender.send(WorkerMsg::ActionDone(perform_action(
                    ActionKind::Trash,
                    small_items,
                    &totals,
                    &excluded,
                    false,
                )));
            });
        } else if confirmed {
            self.confirm = None;
            self.confirm_irreversible_ack = false;
            let totals = self.group_totals();
            let excluded = self.config.excluded_dirs.clone();
            let allow_permanent = has_large_in_trash || action == ActionKind::PermanentDelete;
            if action == ActionKind::PermanentDelete {
                self.pending_permanent_fallback.clear();
            }
            self.spawn("Opération en cours…", None, move |sender| {
                let _ = sender.send(WorkerMsg::ActionDone(perform_action(
                    action,
                    target_items,
                    &totals,
                    &excluded,
                    allow_permanent,
                )));
            });
        }
    }
}

fn handle_window_resize(ctx: &egui::Context, is_maximized: bool) {
    if is_maximized {
        return;
    }
    let rect = ctx.screen_rect();
    let edge = 5.0_f32;
    let (pos_opt, primary_pressed) = ctx.input(|i| {
        let p = i.pointer.hover_pos();
        let pressed = i.pointer.primary_pressed();
        (p, pressed)
    });
    let Some(pos) = pos_opt else { return };

    let left = pos.x <= rect.left() + edge;
    let right = pos.x >= rect.right() - edge;
    let top = pos.y <= rect.top() + edge;
    let bottom = pos.y >= rect.bottom() - edge;

    let (dir, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (
            egui::ResizeDirection::NorthWest,
            egui::CursorIcon::ResizeNwSe,
        ),
        (_, true, true, _) => (
            egui::ResizeDirection::NorthEast,
            egui::CursorIcon::ResizeNeSw,
        ),
        (true, _, _, true) => (
            egui::ResizeDirection::SouthWest,
            egui::CursorIcon::ResizeNeSw,
        ),
        (_, true, _, true) => (
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeNwSe,
        ),
        (true, _, _, _) => (
            egui::ResizeDirection::West,
            egui::CursorIcon::ResizeHorizontal,
        ),
        (_, true, _, _) => (
            egui::ResizeDirection::East,
            egui::CursorIcon::ResizeHorizontal,
        ),
        (_, _, true, _) => (
            egui::ResizeDirection::North,
            egui::CursorIcon::ResizeVertical,
        ),
        (_, _, _, true) => (
            egui::ResizeDirection::South,
            egui::CursorIcon::ResizeVertical,
        ),
        _ => return,
    };

    ctx.set_cursor_icon(cursor);
    if primary_pressed {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

impl eframe::App for CleanerApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.theme_applied {
            apply_theme(ctx, self.config.theme);
            self.theme_applied = true;
        }
        self.poll(ctx);
        let palette = Palette::for_mode(self.config.theme);
        if self.native_chrome_theme != Some(self.config.theme) {
            apply_native_window_rounding(frame, palette.border);
            self.native_chrome_theme = Some(self.config.theme);
        }
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let busy = self.receiver.is_some();
        let enabled = !busy && self.confirm.is_none();
        let reminder_status = check_reminder_status(&self.config, now_unix_secs());
        let reminder_due = reminder_status != ReminderStatus::NotDue;

        handle_window_resize(ctx, is_maximized);
        self.custom_title_bar(ctx, &palette, is_maximized);
        self.sidebar(ctx, &palette, enabled, reminder_due);

        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::none()
                    .fill(palette.sidebar)
                    .stroke(egui::Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14.0, 7.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if busy {
                        ui.spinner();
                        ui.label(format!(
                            "{} ({} parcouru(s))",
                            self.progress_stage, self.progress_scanned
                        ));
                        if let Some(frac) = self.progress_fraction {
                            ui.add(
                                egui::ProgressBar::new(frac)
                                    .desired_width(160.0)
                                    .fill(palette.accent),
                            );
                        }
                        if let Some(flag) = &self.cancel_flag
                            && ui.button("Annuler").clicked()
                        {
                            flag.store(true, Ordering::Relaxed);
                            self.progress_stage = "Annulation demandée…".into();
                        }
                    } else {
                        ui.label(&self.status);
                    }
                });
                show_skipped_panel(ui, &palette, &self.skipped);
                if !busy && !self.pending_permanent_fallback.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let fallback_count = self.pending_permanent_fallback.len();
                        let fallback_bytes: u64 =
                            self.pending_permanent_fallback.iter().map(|i| i.size).sum();
                        ui.label(
                            egui::RichText::new(format!(
                                "{fallback_count} élément(s) ({}) n'ont pas pu être envoyés à la corbeille.",
                                human_size(fallback_bytes)
                            ))
                            .color(palette.review)
                            .strong(),
                        );
                        if ui.button("Supprimer définitivement…").clicked() {
                            self.confirm = Some(ActionKind::PermanentDelete);
                            self.confirm_irreversible_ack = false;
                        }
                        if ui.button("Ignorer").clicked() {
                            self.pending_permanent_fallback.clear();
                        }
                    });
                }
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette.sidebar)
                    .inner_margin(egui::Margin {
                        left: 2.0,
                        right: 10.0,
                        top: 2.0,
                        bottom: 4.0,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(palette.bg)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(egui::Margin::same(22.0))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        if self.tab == Tab::Dashboard {
                            let last = self.config.action_history.first();
                            if let Some(act) = dashboard::show(
                                ui,
                                &palette,
                                self.dashboard_summary.as_ref(),
                                last,
                                reminder_status,
                                busy,
                            ) {
                                match act {
                                    DashboardAction::AnalyzeNow => self.start_dashboard_scan(),
                                    DashboardAction::OpenTab(tab) => self.switch_tab(tab),
                                    DashboardAction::SnoozeReminder => {
                                        self.config.reminder.snoozed_until_ts =
                                            Some(now_unix_secs() + 3 * 86_400);
                                        self.persist_config();
                                        self.status = "Rappel reporté de 3 jours.".into();
                                    }
                                }
                            }
                            return;
                        }

                        let meta = tab_meta(self.tab);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(meta.label)
                                    .size(20.0)
                                    .strong()
                                    .color(palette.text_strong),
                            );
                            risk_badge_with_tip(ui, meta.risk, meta.risk.explanation(), &palette);
                        });
                        ui.label(egui::RichText::new(meta.description).color(palette.muted));
                        ui.add_space(4.0);
                        let (tip_bg, tip_border) = if self.tab == Tab::Shred {
                            (palette.caution_bg, palette.caution)
                        } else {
                            (palette.card, palette.border)
                        };
                        egui::Frame::none()
                            .fill(tip_bg)
                            .stroke(egui::Stroke::new(1.0_f32, tip_border))
                            .rounding(Rounding::same(12.0))
                            .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Conseil débutant : {}",
                                        meta.beginner_tip
                                    ))
                                    .size(12.5)
                                    .color(palette.text),
                                );
                            });
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);

                        if self.tab == Tab::Settings {
                            let prev_theme = self.config.theme;
                            if settings_view::show_settings(ui, &palette, &mut self.config) {
                                if self.config.theme != prev_theme {
                                    apply_theme(ctx, self.config.theme);
                                }
                                self.persist_config();
                            }
                            return;
                        }

                        ui.add_enabled_ui(enabled, |ui| {
                            if self.tab == Tab::Startup {
                                let mut feedback = None;
                                let startup_act = show_startup(
                                    ui,
                                    &palette,
                                    &self.startup_entries,
                                    &mut self.startup_view,
                                    &mut feedback,
                                );
                                if let Some(msg) = feedback {
                                    self.status = msg;
                                }
                                if let Some(act) = startup_act {
                                    match act {
                                        StartupAction::Refresh => self.start_startup_scan(),
                                        StartupAction::Toggle(idx) => {
                                            if let Some(entry) =
                                                self.startup_entries.get(idx).cloned()
                                            {
                                                let label = if entry.enabled {
                                                    "Désactivation au démarrage".to_string()
                                                } else {
                                                    "Réactivation au démarrage".to_string()
                                                };
                                                self.spawn(
                                                    "Modification du démarrage…",
                                                    None,
                                                    move |sender| {
                                                        let result = toggle_startup_entry(&entry);
                                                        let entries = list_startup_entries();
                                                        let _ = sender.send(
                                                            WorkerMsg::StartupToggled {
                                                                action_label: label,
                                                                result,
                                                                entries,
                                                            },
                                                        );
                                                    },
                                                );
                                            }
                                        }
                                        StartupAction::OpenWindowsSettings => {
                                            if let Err(err) = open_windows_startup_settings() {
                                                self.status = err;
                                            }
                                        }
                                        StartupAction::OpenTaskManager => {
                                            if let Err(err) = open_task_manager() {
                                                self.status = err;
                                            }
                                        }
                                    }
                                }
                                return;
                            }

                            if self.tab == Tab::Organize {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Choisir un dossier").clicked()
                                        && let Some(folder) = rfd::FileDialog::new().pick_folder()
                                    {
                                        self.folder = folder;
                                        self.items.clear();
                                        self.skipped.clear();
                                        self.persist_config();
                                    }
                                    ui.label(
                                        egui::RichText::new(self.folder.display().to_string())
                                            .color(palette.muted),
                                    );
                                });
                                ui.add_space(4.0);
                                let last_undo_ts =
                                    self.config.undo_history.last().map(|b| b.timestamp.clone());
                                let mut feedback = None;
                                let org_act = show_organize(
                                    ui,
                                    &palette,
                                    OrganizeParams {
                                        folder: &self.folder,
                                        default_by_month: &mut self.config.by_month,
                                        rules: &mut self.config.custom_rules,
                                        items: &mut self.items,
                                        undo_last_label: last_undo_ts.as_deref(),
                                        state: &mut self.organize_view,
                                        status_feedback: &mut feedback,
                                    },
                                );
                                if let Some(msg) = feedback {
                                    self.status = msg;
                                }
                                if let Some(act) = org_act {
                                    match act {
                                        OrganizeAction::Simulate => self.start_scan(),
                                        OrganizeAction::Apply => {
                                            self.confirm = Some(ActionKind::Organize);
                                            self.confirm_irreversible_ack = false;
                                        }
                                        OrganizeAction::UndoLast => {
                                            if let Some(batch) = self.config.undo_history.pop() {
                                                self.items.clear();
                                                self.persist_config();
                                                self.spawn(
                                                    "Annulation du rangement…",
                                                    None,
                                                    move |sender| {
                                                        let _ = sender.send(WorkerMsg::ActionDone(
                                                            undo_organize_batch(batch),
                                                        ));
                                                    },
                                                );
                                            }
                                        }
                                        OrganizeAction::RulesChanged => {
                                            self.items.clear();
                                            self.persist_config();
                                        }
                                    }
                                }
                                return;
                            }

                            self.controls(ui, &palette);
                            if self.tab == Tab::Disk {
                                ui.add_space(4.0);
                                if let Some(target_dir) = disk_chart::show_disk_chart(
                                    ui,
                                    &palette,
                                    &self.folder,
                                    &self.items,
                                ) {
                                    self.folder = target_dir;
                                    self.persist_config();
                                    self.start_scan();
                                    return;
                                }
                            }
                            ui.add_space(4.0);
                            let mut feedback = None;
                            if self.tab == Tab::SimilarPhotos {
                                show_similar_photos(
                                    ui,
                                    ctx,
                                    &palette,
                                    &mut self.items,
                                    &mut self.similar_view,
                                    &mut feedback,
                                );
                                if let Some(msg) = feedback {
                                    self.status = msg;
                                }
                            } else {
                                let open_folder = show_results(
                                    ui,
                                    &palette,
                                    self.tab,
                                    &mut self.items,
                                    &mut self.results_view,
                                    &mut feedback,
                                );
                                if let Some(msg) = feedback {
                                    self.status = msg;
                                }
                                if let Some(folder) = open_folder {
                                    self.folder = folder;
                                    self.start_scan();
                                }
                            }
                        });
                    });
            });

        self.confirmation(ctx, &palette);

        #[cfg(not(windows))]
        if !is_maximized {
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("window_outer_border"),
            ))
            .rect_stroke(
                ctx.screen_rect(),
                Rounding::same(12.0),
                egui::Stroke::new(1.0_f32, palette.border),
            );
        }
    }
}
