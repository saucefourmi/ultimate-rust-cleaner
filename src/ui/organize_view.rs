use std::path::Path;

use eframe::egui::{self, Rounding};

use crate::actions::open_in_file_manager;
use crate::models::{CustomRule, Item, human_size, now_unix_secs};
use crate::ui::theme::{Palette, card_frame, pill};

#[derive(Default)]
pub struct OrganizeViewState {
    pub new_name: String,
    pub new_extensions: String,
    pub new_contains: String,
    pub new_target: String,
    pub new_by_month: bool,
    pub form_error: Option<String>,
}

pub enum OrganizeAction {
    Simulate,
    Apply,
    UndoLast,
    RulesChanged,
}

pub struct OrganizeParams<'a> {
    pub folder: &'a Path,
    pub default_by_month: &'a mut bool,
    pub rules: &'a mut Vec<CustomRule>,
    pub items: &'a mut [Item],
    pub undo_last_label: Option<&'a str>,
    pub state: &'a mut OrganizeViewState,
    pub status_feedback: &'a mut Option<String>,
}

pub fn show_organize(
    ui: &mut egui::Ui,
    palette: &Palette,
    params: OrganizeParams<'_>,
) -> Option<OrganizeAction> {
    let OrganizeParams {
        folder,
        default_by_month,
        rules,
        items,
        undo_last_label,
        state,
        status_feedback,
    } = params;
    let mut action = None;

    // Barre d'actions principales
    ui.horizontal_wrapped(|ui| {
        if ui
            .checkbox(default_by_month, "Trier par mois (règle par défaut)")
            .changed()
        {
            action = Some(OrganizeAction::RulesChanged);
        }
        let sim_btn = egui::Button::new(
            egui::RichText::new("Simuler le rangement")
                .strong()
                .color(palette.on_accent),
        )
        .fill(palette.accent)
        .rounding(Rounding::same(10.0));
        if ui.add(sim_btn).clicked() {
            action = Some(OrganizeAction::Simulate);
        }

        let selected_count = items.iter().filter(|i| i.checked).count();
        if !items.is_empty() {
            if ui.button("Tout cocher").clicked() {
                items.iter_mut().for_each(|i| i.checked = true);
            }
            if ui.button("Tout décocher").clicked() {
                items.iter_mut().for_each(|i| i.checked = false);
            }
            if ui
                .add_enabled(
                    selected_count > 0,
                    egui::Button::new(format!("Appliquer ({selected_count})")),
                )
                .clicked()
            {
                action = Some(OrganizeAction::Apply);
            }
        }

        if let Some(ts) = undo_last_label
            && ui
                .button(format!("Annuler le dernier rangement ({ts})"))
                .clicked()
        {
            action = Some(OrganizeAction::UndoLast);
        }
    });

    ui.add_space(6.0);

    // Règles personnalisées (panneau repliable)
    egui::CollapsingHeader::new(
        egui::RichText::new(format!(
            "Règles personnalisées ({} configurée(s))",
            rules.len()
        ))
        .strong(),
    )
    .default_open(rules.is_empty())
    .show(ui, |ui| {
        card_frame(palette).show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "Les règles actives sont testées de haut en bas avant le tri par catégorie.",
                )
                .color(palette.muted)
                .size(12.0),
            );
            ui.add_space(4.0);

            let mut delete_idx = None;
            for (idx, rule) in rules.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut rule.enabled, "").changed() {
                        action = Some(OrganizeAction::RulesChanged);
                    }
                    ui.label(
                        egui::RichText::new(&rule.name)
                            .strong()
                            .color(palette.text_strong),
                    );
                    if !rule.extensions.is_empty() {
                        let (fg, bg) = palette.accent_pill();
                        pill(ui, &format!("ext: {}", rule.extensions.join(", ")), fg, bg);
                    }
                    if !rule.name_contains.trim().is_empty() {
                        pill(
                            ui,
                            &format!("contient: «{}»", rule.name_contains.trim()),
                            palette.review,
                            palette.review_bg,
                        );
                    }
                    let month_suffix = if rule.by_month { " (par mois)" } else { "" };
                    ui.label(
                        egui::RichText::new(format!("→ {}{month_suffix}", rule.target_folder))
                            .color(palette.safe),
                    );
                    if ui.small_button("Supprimer").clicked() {
                        delete_idx = Some(idx);
                    }
                });
            }
            if let Some(idx) = delete_idx {
                rules.remove(idx);
                action = Some(OrganizeAction::RulesChanged);
            }

            ui.separator();
            ui.label(
                egui::RichText::new("Ajouter une règle")
                    .strong()
                    .color(palette.text_strong),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Nom :");
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_name)
                        .desired_width(120.0)
                        .hint_text("Factures"),
                );
                ui.label("Extensions :");
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_extensions)
                        .desired_width(120.0)
                        .hint_text("pdf, docx"),
                );
                ui.label("Nom contient :");
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_contains)
                        .desired_width(120.0)
                        .hint_text("facture"),
                );
                ui.label("Dossier cible :");
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_target)
                        .desired_width(150.0)
                        .hint_text("Documents/Factures"),
                );
                ui.checkbox(&mut state.new_by_month, "Par mois");
                if ui.button("Ajouter").clicked() {
                    let exts: Vec<String> = state
                        .new_extensions
                        .split([',', ';', ' '])
                        .map(|s| s.trim().trim_start_matches('.').to_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let contains = state.new_contains.trim().to_string();
                    let target = state.new_target.trim().to_string();
                    if exts.is_empty() && contains.is_empty() {
                        state.form_error =
                            Some("Indiquez au moins une extension ou un mot-clé.".into());
                    } else if target.is_empty() {
                        state.form_error = Some("Indiquez un dossier cible.".into());
                    } else {
                        let name = if state.new_name.trim().is_empty() {
                            target.clone()
                        } else {
                            state.new_name.trim().to_string()
                        };
                        rules.push(CustomRule {
                            id: now_unix_secs() as u64,
                            name,
                            enabled: true,
                            extensions: exts,
                            name_contains: contains,
                            target_folder: target,
                            by_month: state.new_by_month,
                        });
                        state.new_name.clear();
                        state.new_extensions.clear();
                        state.new_contains.clear();
                        state.new_target.clear();
                        state.new_by_month = false;
                        state.form_error = None;
                        action = Some(OrganizeAction::RulesChanged);
                    }
                }
            });
            if let Some(err) = &state.form_error {
                ui.label(egui::RichText::new(err).color(palette.caution));
            }
        });
    });

    ui.add_space(6.0);
    ui.separator();

    if items.is_empty() {
        ui.label(
            egui::RichText::new(
                "Aucun aperçu pour le moment. Cliquez sur « Simuler le rangement » pour voir chaque déplacement avant validation.",
            )
            .color(palette.muted),
        );
        return action;
    }

    let selected_count = items.iter().filter(|i| i.checked).count();
    let selected_bytes: u64 = items.iter().filter(|i| i.checked).map(|i| i.size).sum();
    ui.horizontal_wrapped(|ui| {
        pill(
            ui,
            &format!(
                "Simulation : {selected_count} fichier(s) à déplacer — {}",
                human_size(selected_bytes)
            ),
            palette.safe,
            palette.safe_bg,
        );
        ui.label(
            egui::RichText::new("Aucun fichier n'a encore été déplacé.")
                .color(palette.muted)
                .size(12.0),
        );
    });
    ui.add_space(4.0);

    let row_height = ui.spacing().interact_size.y + 4.0;
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show_rows(ui, row_height, items.len(), |ui, range| {
            for idx in range {
                let item = &mut items[idx];
                ui.horizontal(|ui| {
                    ui.checkbox(&mut item.checked, "");
                    ui.monospace(format!("{:>9}", human_size(item.size)));
                    let fname = item
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| item.path.display().to_string());
                    ui.label(egui::RichText::new(fname).strong());
                    ui.label(egui::RichText::new("→").color(palette.accent).strong());
                    let rel_dest = item
                        .target_preview
                        .as_ref()
                        .and_then(|d| d.strip_prefix(folder).ok())
                        .map(|r| r.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_else(|| item.info.clone());
                    pill(ui, &rel_dest, palette.safe, palette.safe_bg);
                    if item.info.starts_with("Règle") {
                        let (fg, bg) = palette.accent_pill();
                        pill(ui, &item.info, fg, bg);
                    }
                    if ui.small_button("Emplacement").clicked() {
                        match open_in_file_manager(&item.path) {
                            Ok(()) => *status_feedback = None,
                            Err(err) => {
                                *status_feedback = Some(format!("Ouverture impossible : {err}"));
                            }
                        }
                    }
                });
            }
        });

    action
}
