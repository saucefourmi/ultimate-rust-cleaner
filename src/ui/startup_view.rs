use eframe::egui::{self, Rounding};

use crate::actions::open_in_file_manager;
use crate::startup::StartupEntry;
use crate::ui::theme::{Palette, card_frame, pill, risk_badge_with_tip};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum StartupFilter {
    #[default]
    All,
    Enabled,
    Disabled,
}

#[derive(Default)]
pub struct StartupViewState {
    pub search: String,
    pub filter: StartupFilter,
}

pub enum StartupAction {
    Refresh,
    Toggle(usize),
    OpenWindowsSettings,
    OpenTaskManager,
}

pub fn show_startup(
    ui: &mut egui::Ui,
    palette: &Palette,
    entries: &[StartupEntry],
    state: &mut StartupViewState,
    status_feedback: &mut Option<String>,
) -> Option<StartupAction> {
    let mut action = None;

    ui.horizontal_wrapped(|ui| {
        let refresh_btn = egui::Button::new(
            egui::RichText::new("Actualiser")
                .strong()
                .color(palette.on_accent),
        )
        .fill(palette.accent)
        .rounding(Rounding::same(10.0));
        if ui.add(refresh_btn).clicked() {
            action = Some(StartupAction::Refresh);
        }
        if ui
            .button("Paramètres Windows")
            .on_hover_text("Ouvrir les Applications au démarrage de Windows")
            .clicked()
        {
            action = Some(StartupAction::OpenWindowsSettings);
        }
        if ui
            .button("Gestionnaire des tâches")
            .on_hover_text("Ouvrir le Gestionnaire des tâches Windows (onglet Démarrage)")
            .clicked()
        {
            action = Some(StartupAction::OpenTaskManager);
        }
    });

    let enabled_count = entries.iter().filter(|e| e.enabled).count();
    let disabled_count = entries.len().saturating_sub(enabled_count);

    ui.horizontal_wrapped(|ui| {
        ui.label("Recherche :");
        ui.add(
            egui::TextEdit::singleline(&mut state.search)
                .desired_width(210.0)
                .hint_text("Nom ou programme…"),
        );
        if !state.search.is_empty() && ui.button("Effacer").clicked() {
            state.search.clear();
        }
        ui.separator();
        for (filter, label) in [
            (StartupFilter::All, format!("Tous ({})", entries.len())),
            (StartupFilter::Enabled, format!("Activés ({enabled_count})")),
            (
                StartupFilter::Disabled,
                format!("Désactivés ({disabled_count})"),
            ),
        ] {
            if ui.selectable_label(state.filter == filter, label).clicked() {
                state.filter = filter;
            }
        }
    });

    let query = state.search.trim().to_lowercase();
    let visible: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| match state.filter {
            StartupFilter::All => true,
            StartupFilter::Enabled => e.enabled,
            StartupFilter::Disabled => !e.enabled,
        })
        .filter(|(_, e)| {
            if query.is_empty() {
                return true;
            }
            e.name.to_lowercase().contains(&query)
                || e.command.to_lowercase().contains(&query)
                || e.source.label().to_lowercase().contains(&query)
        })
        .map(|(idx, _)| idx)
        .collect();

    if !query.is_empty() {
        pill(
            ui,
            &format!("Recherche : {} programme(s)", visible.len()),
            palette.highlight_fg,
            palette.highlight_bg,
        );
    }

    ui.separator();

    if visible.is_empty() {
        ui.label(
            egui::RichText::new(if entries.is_empty() {
                "Aucun programme au démarrage trouvé. Cliquez sur « Actualiser » pour relancer la lecture."
            } else {
                "Aucun programme ne correspond à votre recherche ou filtre."
            })
            .color(palette.muted),
        );
        return action;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for idx in visible {
                let entry = &entries[idx];
                card_frame(palette).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let (state_label, state_fg, state_bg) = if entry.enabled {
                            ("Activé", palette.safe, palette.safe_bg)
                        } else {
                            ("Désactivé", palette.muted, palette.elevated)
                        };
                        pill(ui, state_label, state_fg, state_bg);
                        risk_badge_with_tip(ui, entry.risk, entry.reason, palette);
                        ui.label(
                            egui::RichText::new(&entry.name)
                                .strong()
                                .size(14.5)
                                .color(palette.text_strong),
                        );
                        pill(ui, entry.source.label(), palette.text, palette.elevated);

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if entry.source.can_toggle_directly() {
                                if entry.enabled {
                                    if ui
                                        .button("Désactiver")
                                        .on_hover_text(
                                            "Empêche ce programme de se lancer à l'allumage (réactivable en un clic).",
                                        )
                                        .clicked()
                                    {
                                        action = Some(StartupAction::Toggle(idx));
                                    }
                                } else {
                                    let btn = egui::Button::new(
                                        egui::RichText::new("Réactiver")
                                            .strong()
                                            .color(palette.on_accent),
                                    )
                                    .fill(palette.accent)
                                    .rounding(Rounding::same(10.0));
                                    if ui
                                        .add(btn)
                                        .on_hover_text(
                                            "Autorise à nouveau ce programme à se lancer au démarrage.",
                                        )
                                        .clicked()
                                    {
                                        action = Some(StartupAction::Toggle(idx));
                                    }
                                }
                            } else if ui
                                .button("Paramètres Windows")
                                .on_hover_text(
                                    "Programme système (HKLM) : à gérer depuis les Paramètres Windows.",
                                )
                                .clicked()
                            {
                                action = Some(StartupAction::OpenWindowsSettings);
                            }

                            if let Some(target) = &entry.target_path
                                && target.exists()
                                && ui
                                    .small_button("Emplacement")
                                    .on_hover_text("Ouvrir dans l'Explorateur de fichiers")
                                    .clicked()
                            {
                                match open_in_file_manager(target) {
                                    Ok(()) => *status_feedback = None,
                                    Err(err) => {
                                        *status_feedback =
                                            Some(format!("Ouverture impossible : {err}"));
                                    }
                                }
                            }
                        });
                    });

                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(entry.reason)
                            .size(12.0)
                            .color(palette.muted),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&entry.command)
                                .monospace()
                                .size(11.5)
                                .color(palette.subtle),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&entry.command);
                });
                ui.add_space(6.0);
            }
        });

    action
}
