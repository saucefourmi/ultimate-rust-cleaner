use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui;

use crate::actions::open_in_file_manager;
use crate::models::{
    FilterMode, Item, LARGE_TRASH_THRESHOLD_BYTES, RiskFilter, RiskLevel, SkippedEntry, SortField,
    Tab, format_unix_ts, human_size,
};
use crate::safety::assess_item_risk;
use crate::ui::theme::{Palette, pill, risk_badge_with_tip};

pub struct ResultsViewState {
    pub search: String,
    pub filter: FilterMode,
    pub risk_filter: RiskFilter,
    pub sort_field: SortField,
    pub sort_desc: bool,
}

impl Default for ResultsViewState {
    fn default() -> Self {
        Self {
            search: String::new(),
            filter: FilterMode::All,
            risk_filter: RiskFilter::All,
            sort_field: SortField::Size,
            sort_desc: true,
        }
    }
}

pub fn show_results(
    ui: &mut egui::Ui,
    palette: &Palette,
    tab: Tab,
    items: &mut [Item],
    view: &mut ResultsViewState,
    status_feedback: &mut Option<String>,
) -> Option<PathBuf> {
    let mut open_folder = None;

    let selected_count = items.iter().filter(|i| i.checked).count();
    let selected_bytes: u64 = items.iter().filter(|i| i.checked).map(|i| i.size).sum();

    ui.horizontal_wrapped(|ui| {
        ui.label("Recherche :");
        ui.add(
            egui::TextEdit::singleline(&mut view.search)
                .desired_width(210.0)
                .hint_text("Nom, chemin ou info…"),
        );
        if !view.search.is_empty() && ui.button("Effacer").clicked() {
            view.search.clear();
        }
        ui.separator();
        ui.label("Filtre :");
        for mode in [FilterMode::All, FilterMode::Checked, FilterMode::Unchecked] {
            if ui
                .selectable_label(view.filter == mode, mode.label())
                .clicked()
            {
                view.filter = mode;
            }
        }
        ui.separator();
        ui.label("Tri :");
        egui::ComboBox::from_id_salt("sort_field")
            .selected_text(view.sort_field.label())
            .show_ui(ui, |ui| {
                for field in [
                    SortField::Size,
                    SortField::Risk,
                    SortField::Name,
                    SortField::Info,
                    SortField::Modified,
                ] {
                    ui.selectable_value(&mut view.sort_field, field, field.label());
                }
            });
        let dir_label = if view.sort_desc {
            "↓ Décr."
        } else {
            "↑ Croiss."
        };
        if ui.button(dir_label).clicked() {
            view.sort_desc = !view.sort_desc;
        }
    });

    let risks: Vec<_> = items.iter().map(|i| assess_item_risk(tab, i)).collect();
    let mut safe_count = 0usize;
    let mut review_count = 0usize;
    let mut caution_count = 0usize;
    for r in &risks {
        match r.level {
            RiskLevel::Safe => safe_count += 1,
            RiskLevel::Review => review_count += 1,
            RiskLevel::Caution => caution_count += 1,
        }
    }

    let query = view.search.trim().to_lowercase();
    let mut visible_indices: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| match view.filter {
            FilterMode::All => true,
            FilterMode::Checked => item.checked,
            FilterMode::Unchecked => !item.checked,
        })
        .filter(|(idx, _)| {
            if tab == Tab::Startup {
                return true;
            }
            match view.risk_filter {
                RiskFilter::All => true,
                RiskFilter::Safe => risks[*idx].level == RiskLevel::Safe,
                RiskFilter::Review => risks[*idx].level == RiskLevel::Review,
                RiskFilter::Caution => risks[*idx].level == RiskLevel::Caution,
            }
        })
        .filter(|(_, item)| {
            if query.is_empty() {
                return true;
            }
            item.path.to_string_lossy().to_lowercase().contains(&query)
                || item.info.to_lowercase().contains(&query)
        })
        .map(|(idx, _)| idx)
        .collect();

    ui.horizontal_wrapped(|ui| {
        if tab != Tab::Startup {
            let (fg, bg) = palette.accent_pill();
            pill(
                ui,
                &format!(
                    "Sélection : {selected_count} élément(s) — {}",
                    human_size(selected_bytes)
                ),
                fg,
                bg,
            );
        }
        if !query.is_empty() {
            pill(
                ui,
                &format!("Recherche : {} résultat(s)", visible_indices.len()),
                palette.highlight_fg,
                palette.highlight_bg,
            );
        }
        if tab != Tab::Startup && !items.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Risque :").color(palette.muted));
            let risk_buttons = [
                (
                    RiskFilter::All,
                    format!("{} ({})", RiskFilter::All.label(), items.len()),
                    palette.text,
                ),
                (
                    RiskFilter::Safe,
                    format!("{} ({safe_count})", RiskFilter::Safe.label()),
                    palette.safe,
                ),
                (
                    RiskFilter::Review,
                    format!("{} ({review_count})", RiskFilter::Review.label()),
                    palette.review,
                ),
                (
                    RiskFilter::Caution,
                    format!("{} ({caution_count})", RiskFilter::Caution.label()),
                    palette.caution,
                ),
            ];
            for (rf, label, color) in risk_buttons {
                let selected = view.risk_filter == rf;
                let text = if selected {
                    egui::RichText::new(label).strong().color(color)
                } else {
                    egui::RichText::new(label).color(color)
                };
                if ui.selectable_label(selected, text).clicked() {
                    view.risk_filter = rf;
                }
            }
        }
    });

    visible_indices.sort_by(|&a, &b| {
        let ia = &items[a];
        let ib = &items[b];
        let ord = match view.sort_field {
            SortField::Size => ia.size.cmp(&ib.size),
            SortField::Risk => risks[a]
                .level
                .sort_rank()
                .cmp(&risks[b].level.sort_rank())
                .then_with(|| ia.size.cmp(&ib.size)),
            SortField::Name => ia
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .cmp(
                    &ib.path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase(),
                ),
            SortField::Info => ia.info.to_lowercase().cmp(&ib.info.to_lowercase()),
            SortField::Modified => ia
                .modified_ts
                .unwrap_or(0)
                .cmp(&ib.modified_ts.unwrap_or(0)),
        };
        if view.sort_desc { ord.reverse() } else { ord }
    });

    let mut group_totals: HashMap<usize, usize> = HashMap::new();
    let mut group_checked: HashMap<usize, usize> = HashMap::new();
    for item in items.iter() {
        if let Some(gid) = item.group_id {
            *group_totals.entry(gid).or_insert(0) += 1;
            if item.checked {
                *group_checked.entry(gid).or_insert(0) += 1;
            }
        }
    }

    ui.separator();

    if visible_indices.is_empty() {
        ui.label(
            egui::RichText::new(if items.is_empty() {
                "Aucun résultat pour le moment. Cliquez sur « Analyser »."
            } else {
                "Aucun élément ne correspond à votre recherche ou filtre."
            })
            .color(palette.muted),
        );
        return None;
    }

    let row_height = ui.spacing().interact_size.y + 4.0;
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show_rows(ui, row_height, visible_indices.len(), |ui, range| {
            for pos in range {
                let idx = visible_indices[pos];
                let risk = risks[idx];
                let item = &mut items[idx];
                ui.horizontal(|ui| {
                    if tab != Tab::Startup {
                        let is_last_survivor = !item.checked
                            && item.group_id.is_some_and(|gid| {
                                let total = group_totals.get(&gid).copied().unwrap_or(1);
                                let checked = group_checked.get(&gid).copied().unwrap_or(0);
                                checked + 1 >= total
                            });
                        let resp = ui.add_enabled_ui(!is_last_survivor, |ui| {
                            ui.checkbox(&mut item.checked, "")
                        });
                        if is_last_survivor {
                            resp.response.on_hover_text(
                                "Protégé : au moins un exemplaire de ce groupe doit rester conservé.",
                            );
                        }
                        ui.monospace(format!("{:>10}", human_size(item.size)));
                        risk_badge_with_tip(ui, risk.level, risk.reason, palette);
                    }

                    let (fg, bg) = if item.info.contains("à garder") {
                        (palette.safe, palette.safe_bg)
                    } else if item.info.contains("récente") || item.info.contains("copie") {
                        (palette.review, palette.review_bg)
                    } else {
                        (palette.text, palette.elevated)
                    };
                    pill(ui, &item.info, fg, bg).on_hover_text(risk.reason);

                    if item.size >= LARGE_TRASH_THRESHOLD_BYTES
                        && !matches!(tab, Tab::Startup | Tab::Organize | Tab::Disk)
                    {
                        pill(
                            ui,
                            "≥ 4 Go · hors corbeille",
                            palette.caution,
                            palette.caution_bg,
                        )
                        .on_hover_text(
                            "Trop volumineux pour la corbeille Windows : une confirmation explicite de suppression définitive sera demandée.",
                        );
                    }

                    if tab == Tab::Disk && item.info == "Dossier" && ui.button("Ouvrir").clicked() {
                        open_folder = Some(item.path.clone());
                    }
                    if tab != Tab::Startup
                        && ui
                            .small_button("Emplacement")
                            .on_hover_text("Ouvrir dans l'Explorateur de fichiers")
                            .clicked()
                    {
                        match open_in_file_manager(&item.path) {
                            Ok(()) => *status_feedback = None,
                            Err(err) => {
                                *status_feedback = Some(format!("Ouverture impossible : {err}"));
                            }
                        }
                    }

                    let full_path = item.path.display().to_string();
                    let label_resp = ui.add(egui::Label::new(full_path).extend());
                    let hover = if let Some(ts) = item.modified_ts {
                        format!(
                            "{} — {}\nModifié le {}",
                            risk.level.label(),
                            risk.reason,
                            format_unix_ts(ts)
                        )
                    } else {
                        format!("{} — {}", risk.level.label(), risk.reason)
                    };
                    label_resp.on_hover_text(hover);
                });
            }
        });

    open_folder
}

pub fn show_skipped_panel(ui: &mut egui::Ui, palette: &Palette, skipped: &[SkippedEntry]) {
    if skipped.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(
        egui::RichText::new(format!(
            "Bilan : {} élément(s) ignoré(s) ou en échec",
            skipped.len()
        ))
        .color(palette.review),
    )
    .default_open(false)
    .show(ui, |ui| {
        egui::ScrollArea::vertical()
            .max_height(130.0)
            .show(ui, |ui| {
                for entry in skipped {
                    ui.label(
                        egui::RichText::new(format!("{} — {}", entry.path.display(), entry.reason))
                            .color(palette.muted),
                    );
                }
            });
    });
}
