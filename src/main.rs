// UltimateRustCleaner - Utilitaire de nettoyage, analyse et rangement de fichiers.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod config;
mod models;
mod organize;
mod safety;
mod scanners;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use eframe::egui;

use crate::actions::{format_csv, perform_action};
use crate::config::{load_config, push_undo_batch, record_history_entry, save_config};
use crate::models::{
    ActionKind, AppConfig, HistoryEntry, Item, ScanOptions, SkippedEntry, TABS, Tab, WorkerMsg,
    human_size, now_timestamp_string, tab_meta,
};
use crate::organize::undo_organize_batch;
use crate::scanners::scan;

struct App {
    config: AppConfig,
    tab: Tab,
    folder: PathBuf,
    items: Vec<Item>,
    skipped: Vec<SkippedEntry>,
    receiver: Option<Receiver<WorkerMsg>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    progress_stage: String,
    progress_scanned: usize,
    progress_fraction: Option<f32>,
    status: String,
    confirm: Option<ActionKind>,
}

impl App {
    fn new() -> Self {
        let (config, warning) = load_config();
        let folder = config
            .last_folder
            .clone()
            .filter(|p| p.exists())
            .or_else(dirs::download_dir)
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let status = warning.unwrap_or_else(|| "Prêt. Cliquez sur Analyser.".into());
        Self {
            config,
            tab: Tab::Clean,
            folder,
            items: Vec::new(),
            skipped: Vec::new(),
            receiver: None,
            cancel_flag: None,
            progress_stage: String::new(),
            progress_scanned: 0,
            progress_fraction: None,
            status,
            confirm: None,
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
        job: impl FnOnce(std::sync::mpsc::Sender<WorkerMsg>) + Send + 'static,
    ) {
        let (sender, receiver) = channel();
        self.receiver = Some(receiver);
        self.cancel_flag = cancel;
        self.progress_stage = status.into();
        self.progress_scanned = 0;
        self.progress_fraction = None;
        self.status = status.into();
        std::thread::spawn(move || {
            job(sender);
        });
    }

    fn start_scan(&mut self) {
        self.items.clear();
        self.skipped.clear();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let options = ScanOptions {
            tab: self.tab,
            folder: self.folder.clone(),
            min_mb: self.config.min_mb,
            days: self.config.days,
            by_month: self.config.by_month,
            excluded_dirs: self.config.excluded_dirs.clone(),
        };
        self.spawn("Analyse en cours...", Some(cancel), move |sender| {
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

    fn controls(&mut self, ui: &mut egui::Ui) {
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
                ui.label(self.folder.display().to_string());
            });
        }
        ui.horizontal_wrapped(|ui| {
            match tab {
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
            } else if ui.button("Analyser").clicked() {
                self.start_scan();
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
                && ui.button("Annuler le rangement").clicked()
                && let Some(batch) = self.config.undo_history.pop()
            {
                self.items.clear();
                self.persist_config();
                self.spawn("Annulation en cours...", None, move |sender| {
                    let _ = sender.send(WorkerMsg::ActionDone(undo_organize_batch(batch)));
                });
            }
            if tab == Tab::Clean && ui.button("Vider la corbeille").clicked() {
                self.confirm = Some(ActionKind::EmptyBin);
            }
        });
        if !self.items.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if tab != Tab::Startup {
                    if ui.button("Tout décocher").clicked() {
                        self.items.iter_mut().for_each(|i| i.checked = false);
                    }
                    if tab != Tab::Duplicates && ui.button("Tout cocher").clicked() {
                        self.items.iter_mut().for_each(|i| i.checked = true);
                    }
                    let (label, action) = match tab {
                        Tab::Organize => ("Ranger la sélection", ActionKind::Organize),
                        Tab::Shred => ("Détruire définitivement", ActionKind::Shred),
                        _ => ("Mettre à la corbeille", ActionKind::Trash),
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
        let tab = self.tab;
        let totals = self.group_totals();
        let mut checked_per_group: HashMap<usize, usize> = HashMap::new();
        for item in &self.items {
            if item.checked
                && let Some(gid) = item.group_id
            {
                *checked_per_group.entry(gid).or_insert(0) += 1;
            }
        }

        let mut open = None;
        let height = ui.spacing().interact_size.y;
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show_rows(ui, height, self.items.len(), |ui, range| {
                for index in range {
                    let item = &mut self.items[index];
                    ui.horizontal(|ui| {
                        if tab != Tab::Startup {
                            let is_last_survivor = !item.checked
                                && item.group_id.is_some_and(|gid| {
                                    let total = totals.get(&gid).copied().unwrap_or(1);
                                    let checked = checked_per_group.get(&gid).copied().unwrap_or(0);
                                    checked + 1 >= total
                                });
                            ui.add_enabled_ui(!is_last_survivor, |ui| {
                                ui.checkbox(&mut item.checked, "");
                            });
                            ui.monospace(format!("{:>10}", human_size(item.size)));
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
            self.folder = folder;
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
            ActionKind::Trash => format!(
                "Mettre {count} élément(s) ({}) à la corbeille ?",
                human_size(size)
            ),
            ActionKind::Organize => format!("Déplacer {count} fichier(s) ?"),
            ActionKind::Shred => format!("Détruire DÉFINITIVEMENT {count} fichier(s) ?"),
            ActionKind::EmptyBin => "Vider DÉFINITIVEMENT toute la corbeille ?".into(),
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
                        let totals = self.group_totals();
                        let excluded = self.config.excluded_dirs.clone();
                        self.spawn("Opération en cours...", None, move |sender| {
                            let _ = sender.send(WorkerMsg::ActionDone(perform_action(
                                action, selected, &totals, &excluded,
                            )));
                        });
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
                    for meta in &TABS {
                        if ui
                            .selectable_label(self.tab == meta.tab, meta.label)
                            .clicked()
                            && self.tab != meta.tab
                        {
                            self.tab = meta.tab;
                            self.items.clear();
                            self.skipped.clear();
                            self.status = "Prêt.".into();
                        }
                    }
                });
            });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.receiver.is_some() {
                    ui.spinner();
                    ui.label(format!(
                        "{} ({} parcouru(s))",
                        self.progress_stage, self.progress_scanned
                    ));
                    if let Some(frac) = self.progress_fraction {
                        ui.add(egui::ProgressBar::new(frac).desired_width(140.0));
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
            if !self.skipped.is_empty() {
                egui::CollapsingHeader::new(format!(
                    "Bilan : {} élément(s) ignoré(s) ou en échec",
                    self.skipped.len()
                ))
                .default_open(false)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(120.0)
                        .show(ui, |ui| {
                            for entry in &self.skipped {
                                ui.label(format!("{} — {}", entry.path.display(), entry.reason));
                            }
                        });
                });
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let meta = tab_meta(self.tab);
            ui.horizontal(|ui| {
                ui.heading(meta.label);
                ui.label(format!("[{}]", meta.risk.label()));
            });
            ui.label(meta.description);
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

    #[test]
    fn test_human_sizes() {
        assert_eq!(human_size(0), "0.0 o");
        assert_eq!(human_size(1024), "1.0 Ko");
        assert_eq!(human_size(1024 * 1024), "1.0 Mo");
        assert_eq!(human_size(1024 * 1024 * 1024), "1.0 Go");
    }
}
