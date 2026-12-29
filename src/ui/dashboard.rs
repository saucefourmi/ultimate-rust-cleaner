use eframe::egui::{self, Rounding, Stroke, Vec2};

use crate::models::{
    DashboardSummary, HistoryEntry, ReminderStatus, RiskLevel, Tab, human_size, tab_meta,
};
use crate::ui::theme::{Palette, card_frame, risk_badge};

pub enum DashboardAction {
    AnalyzeNow,
    OpenTab(Tab),
    SnoozeReminder,
}

pub fn show(
    ui: &mut egui::Ui,
    palette: &Palette,
    summary: Option<&DashboardSummary>,
    last_action: Option<&HistoryEntry>,
    reminder_status: ReminderStatus,
    busy: bool,
) -> Option<DashboardAction> {
    let mut action = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Bienvenue sur UltimateRustCleaner")
                        .size(20.0)
                        .strong()
                        .color(palette.text_strong),
                );
                ui.label(
                    egui::RichText::new(
                        "Tout reste sur votre PC : aucun envoi de données sur Internet, corbeille par défaut.",
                    )
                    .color(palette.muted),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn = egui::Button::new(
                    egui::RichText::new("  Analyser maintenant  ")
                        .strong()
                        .color(palette.on_accent),
                )
                .fill(palette.accent)
                .rounding(Rounding::same(10.0))
                .min_size(Vec2::new(170.0, 36.0));
                if ui.add_enabled(!busy, btn).clicked() {
                    action = Some(DashboardAction::AnalyzeNow);
                }
            });
        });

        ui.add_space(12.0);

        card_frame(palette).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Guide rapide : comment choisir sans risque ?")
                    .size(15.0)
                    .strong()
                    .color(palette.text_strong),
            );
            ui.add_space(6.0);
            ui.columns(3, |cols| {
                cols[0].horizontal(|ui| {
                    risk_badge(ui, RiskLevel::Safe, palette);
                });
                cols[0].label(
                    egui::RichText::new(
                        "Caches, temporaires, copies exactes : sans danger.",
                    )
                    .size(12.5)
                    .color(palette.muted),
                );

                cols[1].horizontal(|ui| {
                    risk_badge(ui, RiskLevel::Review, palette);
                });
                cols[1].label(
                    egui::RichText::new(
                        "Photos, vidéos, gros fichiers, installateurs : vérifiez avant de cocher.",
                    )
                    .size(12.5)
                    .color(palette.muted),
                );

                cols[2].horizontal(|ui| {
                    risk_badge(ui, RiskLevel::Caution, palette);
                });
                cols[2].label(
                    egui::RichText::new(
                        "Fichiers système, dossiers entiers, ≥ 4 Go hors corbeille ou destructeur.",
                    )
                    .size(12.5)
                    .color(palette.muted),
                );
            });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Par où commencer ? 1. Cliquez sur « Analyser maintenant » (ne supprime rien) · 2. Commencez par « Nettoyage » (Facile · Sûr) · 3. Tout part d'abord à la Corbeille Windows.",
                )
                .size(12.5)
                .color(palette.text),
            );
        });

        ui.add_space(12.0);

        if reminder_status != ReminderStatus::NotDue {
            let msg = match reminder_status {
                ReminderStatus::DueNeverCleaned => {
                    "Rappel de nettoyage : aucune analyse ou nettoyage enregistré depuis l'activation du rappel.".to_string()
                }
                ReminderStatus::DueAfterDays(days) => {
                    format!("Rappel de nettoyage : votre dernier nettoyage remonte à {days} jour(s). Aucune suppression ne sera faite automatiquement.")
                }
                ReminderStatus::NotDue => String::new(),
            };
            egui::Frame::none()
                .fill(palette.review_bg)
                .stroke(Stroke::new(1.0_f32, palette.review))
                .rounding(Rounding::same(12.0))
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(msg).color(palette.text_strong).strong());
                        if ui.add_enabled(!busy, egui::Button::new("Analyser maintenant")).clicked() {
                            action = Some(DashboardAction::AnalyzeNow);
                        }
                        if ui.button("Me rappeler dans 3 jours").clicked() {
                            action = Some(DashboardAction::SnoozeReminder);
                        }
                    });
                });
            ui.add_space(10.0);
        }

        ui.columns(2, |cols| {
            card_frame(palette).show(&mut cols[0], |ui| {
                ui.label(
                    egui::RichText::new("Espace récupérable estimé")
                        .size(13.0)
                        .color(palette.muted),
                );
                ui.add_space(4.0);
                if let Some(s) = summary {
                    ui.label(
                        egui::RichText::new(human_size(s.reclaimable_bytes))
                            .size(28.0)
                            .strong()
                            .color(palette.safe),
                    );
                    let mut detail = format!(
                        "{} élément(s) temporaire(s) ou cache(s) prêt(s) pour la corbeille.",
                        s.reclaimable_count
                    );
                    if s.skipped_count > 0 {
                        detail += &format!(" ({} inaccessible(s))", s.skipped_count);
                    }
                    ui.label(egui::RichText::new(detail).color(palette.muted));
                    ui.add_space(6.0);
                    if ui.button("Ouvrir le Nettoyage").clicked() {
                        action = Some(DashboardAction::OpenTab(Tab::Clean));
                    }
                } else {
                    ui.label(
                        egui::RichText::new("Pas encore analysé")
                            .size(22.0)
                            .strong()
                            .color(palette.muted),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Cliquez sur « Analyser maintenant » pour mesurer l'espace récupérable.",
                        )
                        .color(palette.subtle),
                    );
                }
            });

            card_frame(palette).show(&mut cols[1], |ui| {
                ui.label(
                    egui::RichText::new("Dernière action enregistrée")
                        .size(13.0)
                        .color(palette.muted),
                );
                ui.add_space(4.0);
                if let Some(entry) = last_action {
                    ui.label(
                        egui::RichText::new(&entry.action)
                            .size(19.0)
                            .strong()
                            .color(palette.text_strong),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "{} — {} élément(s), {}",
                            entry.timestamp,
                            entry.processed_count,
                            human_size(entry.freed_bytes)
                        ))
                        .color(palette.muted),
                    );
                    if entry.error_count > 0 {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} élément(s) ignoré(s) ou en échec",
                                entry.error_count
                            ))
                            .color(palette.review),
                        );
                    }
                } else {
                    ui.label(
                        egui::RichText::new("Aucune action pour le moment")
                            .size(18.0)
                            .strong()
                            .color(palette.muted),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Toutes vos opérations seront enregistrées localement dans l'historique.",
                        )
                        .color(palette.subtle),
                    );
                }
            });
        });

        ui.add_space(12.0);
        ui.label(
            egui::RichText::new("Espace disque")
                .size(16.0)
                .strong()
                .color(palette.text_strong),
        );
        ui.add_space(4.0);

        if let Some(s) = summary
            && !s.disks.is_empty()
        {
            for disk in &s.disks {
                let used = disk.total.saturating_sub(disk.available);
                let ratio = if disk.total > 0 {
                    (used as f32 / disk.total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bar_color = if ratio > 0.92 {
                    palette.caution
                } else if ratio > 0.80 {
                    palette.review
                } else {
                    palette.accent
                };
                card_frame(palette).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&disk.name)
                                .strong()
                                .color(palette.text_strong),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} libre(s) sur {} ({:.0}% utilisé)",
                                    human_size(disk.available),
                                    human_size(disk.total),
                                    ratio * 100.0
                                ))
                                .color(palette.muted),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    ui.add(
                        egui::ProgressBar::new(ratio)
                            .fill(bar_color)
                            .desired_height(10.0),
                    );
                });
                ui.add_space(6.0);
            }
        } else {
            card_frame(palette).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Les disques seront affichés dès la fin de l'analyse.",
                    )
                    .color(palette.subtle),
                );
            });
        }

        ui.add_space(12.0);
        ui.label(
            egui::RichText::new("Accès rapide")
                .size(16.0)
                .strong()
                .color(palette.text_strong),
        );
        ui.add_space(4.0);

        let shortcuts = [Tab::Clean, Tab::Duplicates, Tab::Disk, Tab::Organize];
        ui.columns(2, |cols| {
            for (idx, tab) in shortcuts.iter().enumerate() {
                let meta = tab_meta(*tab);
                card_frame(palette).show(&mut cols[idx % 2], |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(meta.label)
                                .strong()
                                .size(15.0)
                                .color(palette.text_strong),
                        );
                        risk_badge(ui, meta.risk, palette);
                    });
                    ui.label(egui::RichText::new(meta.description).color(palette.muted));
                    ui.add_space(4.0);
                    if ui.button("Ouvrir").clicked() {
                        action = Some(DashboardAction::OpenTab(*tab));
                    }
                });
                cols[idx % 2].add_space(6.0);
            }
        });
    });

    action
}
