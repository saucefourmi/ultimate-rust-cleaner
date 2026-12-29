use eframe::egui;

use crate::models::{AppConfig, ThemeMode, format_unix_ts, human_size};
use crate::ui::theme::{Palette, card_frame, pill};

pub fn show_settings(ui: &mut egui::Ui, palette: &Palette, config: &mut AppConfig) -> bool {
    let mut changed = false;

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 0. Apparence
        card_frame(palette).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Apparence")
                    .size(16.0)
                    .strong()
                    .color(palette.text_strong),
            );
            ui.label(
                egui::RichText::new("Choisissez le thème visuel de l'application.")
                    .color(palette.muted),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (mode, label) in [
                    (ThemeMode::Dark, "Sombre (Claude Code Dark)"),
                    (ThemeMode::Light, "Clair (Parchemin)"),
                ] {
                    if ui
                        .selectable_label(config.theme == mode, label)
                        .clicked()
                        && config.theme != mode
                    {
                        config.theme = mode;
                        changed = true;
                    }
                }
            });
        });

        ui.add_space(10.0);

        // 1. Dossiers à ne jamais toucher
        card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Dossiers à ne jamais toucher")
                        .size(16.0)
                        .strong()
                        .color(palette.text_strong),
                );
                pill(ui, "Protection active", palette.safe, palette.safe_bg);
            });
            ui.label(
                egui::RichText::new(
                    "Les dossiers système (Windows, Program Files, profil utilisateur…) sont déjà protégés automatiquement. Ajoutez ici vos dossiers personnels sensibles.",
                )
                .color(palette.muted),
            );
            ui.add_space(6.0);

            if ui.button("Ajouter un dossier protégé").clicked()
                && let Some(dir) = rfd::FileDialog::new().pick_folder()
                && !config.excluded_dirs.contains(&dir)
            {
                config.excluded_dirs.push(dir);
                changed = true;
            }
            ui.add_space(4.0);

            if config.excluded_dirs.is_empty() {
                ui.label(
                    egui::RichText::new("Aucun dossier personnel ajouté pour le moment.")
                        .color(palette.muted),
                );
            } else {
                let mut remove_idx = None;
                for (idx, dir) in config.excluded_dirs.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("• {}", dir.display()));
                        if ui.small_button("Retirer").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some(idx) = remove_idx {
                    config.excluded_dirs.remove(idx);
                    changed = true;
                }
            }
        });

        ui.add_space(10.0);

        // 2. Rappel de nettoyage programmé
        card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Rappel de nettoyage programmé")
                        .size(16.0)
                        .strong()
                        .color(palette.text_strong),
                );
                let (fg, bg) = palette.accent_pill();
                pill(ui, "Aucune suppression automatique", fg, bg);
            });
            ui.label(
                egui::RichText::new(
                    "Affiche simplement un rappel sur le tableau de bord quand il est temps de vérifier vos fichiers temporaires. Rien n'est jamais supprimé sans votre accord.",
                )
                .color(palette.muted),
            );
            ui.add_space(6.0);

            if ui
                .checkbox(
                    &mut config.reminder.enabled,
                    "Activer le rappel de nettoyage",
                )
                .changed()
            {
                changed = true;
            }
            ui.add_enabled_ui(config.reminder.enabled, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Fréquence du rappel :");
                    for days in [7u32, 14, 30] {
                        if ui
                            .selectable_label(
                                config.reminder.interval_days == days,
                                format!("Tous les {days} jours"),
                            )
                            .clicked()
                        {
                            config.reminder.interval_days = days;
                            changed = true;
                        }
                    }
                });
            });

            let last_label = config
                .last_cleanup_ts
                .map(|ts| format!("Dernier nettoyage enregistré : {}", format_unix_ts(ts)))
                .unwrap_or_else(|| "Dernier nettoyage enregistré : aucun pour le moment".into());
            ui.label(egui::RichText::new(last_label).color(palette.muted));

            if let Some(snooze_ts) = config.reminder.snoozed_until_ts {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Rappel reporté jusqu'au {}",
                            format_unix_ts(snooze_ts)
                        ))
                        .color(palette.review),
                    );
                    if ui.small_button("Réinitialiser le report").clicked() {
                        config.reminder.snoozed_until_ts = None;
                        changed = true;
                    }
                });
            }
        });

        ui.add_space(10.0);

        // 3. Historique des actions
        card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Historique des actions ({})",
                        config.action_history.len()
                    ))
                    .size(16.0)
                    .strong()
                    .color(palette.text_strong),
                );
                if !config.action_history.is_empty()
                    && ui.button("Effacer l'historique").clicked()
                {
                    config.action_history.clear();
                    changed = true;
                }
            });
            ui.add_space(4.0);

            if config.action_history.is_empty() {
                ui.label(
                    egui::RichText::new("Aucune action enregistrée pour le moment.")
                        .color(palette.muted),
                );
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("history_scroll")
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for entry in &config.action_history {
                            ui.horizontal_wrapped(|ui| {
                                ui.monospace(&entry.timestamp);
                                let (fg, bg) = palette.accent_pill();
                                pill(ui, &entry.action, fg, bg);
                                ui.label(format!(
                                    "{} élément(s) · {}",
                                    entry.processed_count,
                                    human_size(entry.freed_bytes)
                                ));
                                if entry.error_count > 0 {
                                    pill(
                                        ui,
                                        &format!("{} échec(s)", entry.error_count),
                                        palette.review,
                                        palette.review_bg,
                                    );
                                }
                            });
                            ui.label(
                                egui::RichText::new(&entry.details)
                                    .size(12.0)
                                    .color(palette.muted),
                            );
                            ui.separator();
                        }
                    });
            }
        });
    });

    changed
}
