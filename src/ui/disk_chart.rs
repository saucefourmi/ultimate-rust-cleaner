use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, Rounding, Stroke, Vec2};

use crate::models::{Item, human_size};
use crate::ui::theme::{Palette, card_frame};

const CHART_COLORS: [Color32; 9] = [
    Color32::from_rgb(59, 130, 246),  // Bleu
    Color32::from_rgb(16, 185, 129),  // Émeraude
    Color32::from_rgb(245, 158, 11),  // Ambre
    Color32::from_rgb(139, 92, 246),  // Violet
    Color32::from_rgb(236, 72, 153),  // Rose
    Color32::from_rgb(20, 184, 166),  // Sarcelle
    Color32::from_rgb(249, 115, 22),  // Orange
    Color32::from_rgb(99, 102, 241),  // Indigo
    Color32::from_rgb(120, 130, 148), // Gris « Autres »
];

pub fn show_disk_chart(
    ui: &mut egui::Ui,
    palette: &Palette,
    current_folder: &Path,
    items: &[Item],
) -> Option<PathBuf> {
    let mut navigate_to = None;

    // Fil d'Ariane cliquable
    let mut ancestors: Vec<PathBuf> = current_folder.ancestors().map(Path::to_path_buf).collect();
    ancestors.reverse();
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Chemin :").color(palette.muted));
        for (idx, anc) in ancestors.iter().enumerate() {
            if idx > 0 {
                ui.label(egui::RichText::new("›").color(palette.muted));
            }
            let name = anc
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| anc.display().to_string());
            let is_current = idx + 1 == ancestors.len();
            if is_current {
                ui.label(egui::RichText::new(name).strong().color(palette.accent));
            } else if ui.link(name).clicked() {
                navigate_to = Some(anc.clone());
            }
        }
    });

    if items.is_empty() {
        return navigate_to;
    }

    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by_key(|i| std::cmp::Reverse(i.size));
    let total_bytes: u64 = sorted.iter().map(|i| i.size).sum();

    if total_bytes == 0 {
        return navigate_to;
    }

    let top_count = 8.min(sorted.len());
    let mut segments: Vec<(String, u64, bool, Option<PathBuf>, Color32)> = Vec::new();
    let mut top_sum = 0u64;
    for (i, item) in sorted.iter().take(top_count).enumerate() {
        let name = item
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| item.path.display().to_string());
        let is_dir = item.info == "Dossier";
        top_sum += item.size;
        segments.push((
            name,
            item.size,
            is_dir,
            is_dir.then(|| item.path.clone()),
            CHART_COLORS[i],
        ));
    }
    if sorted.len() > top_count && total_bytes > top_sum {
        let rest_count = sorted.len() - top_count;
        segments.push((
            format!("Autres ({rest_count} éléments)"),
            total_bytes - top_sum,
            false,
            None,
            CHART_COLORS[8],
        ));
    }

    ui.add_space(4.0);
    card_frame(palette).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Répartition de l'espace")
                    .strong()
                    .size(14.0),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("Total : {}", human_size(total_bytes)))
                        .strong()
                        .color(palette.accent),
                );
            });
        });
        ui.add_space(6.0);

        // Barre empilée proportionnelle interactive
        let bar_height = 24.0;
        let width = ui.available_width().max(120.0);
        let (bar_rect, _) =
            ui.allocate_exact_size(Vec2::new(width, bar_height), egui::Sense::hover());
        ui.painter()
            .rect_filled(bar_rect, Rounding::same(6.0), palette.bg);

        let mut cursor_x = bar_rect.left();
        for (i, (name, size, is_dir, path_opt, color)) in segments.iter().enumerate() {
            let ratio = *size as f32 / total_bytes as f32;
            let seg_w = if i + 1 == segments.len() {
                (bar_rect.right() - cursor_x).max(0.0)
            } else {
                (ratio * width).max(0.0)
            };
            if seg_w < 1.0 {
                continue;
            }
            let seg_rect = egui::Rect::from_min_max(
                egui::Pos2::new(cursor_x, bar_rect.top()),
                egui::Pos2::new(cursor_x + seg_w, bar_rect.bottom()),
            );
            cursor_x += seg_w;

            let id = ui.id().with(("disk_seg", i));
            let sense = if *is_dir {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            };
            let resp = ui.interact(seg_rect, id, sense);
            let fill = if resp.hovered() {
                color.linear_multiply(1.18)
            } else {
                *color
            };
            let rounding = if i == 0 && segments.len() == 1 {
                Rounding::same(6.0)
            } else if i == 0 {
                Rounding {
                    nw: 6.0,
                    sw: 6.0,
                    ne: 0.0,
                    se: 0.0,
                }
            } else if i + 1 == segments.len() {
                Rounding {
                    nw: 0.0,
                    sw: 0.0,
                    ne: 6.0,
                    se: 6.0,
                }
            } else {
                Rounding::ZERO
            };
            ui.painter().rect_filled(seg_rect, rounding, fill);
            if resp.hovered() {
                ui.painter()
                    .rect_stroke(seg_rect, rounding, Stroke::new(1.5_f32, Color32::WHITE));
            }
            let hint = if *is_dir {
                "\nCliquez pour ouvrir ce dossier."
            } else {
                ""
            };
            resp.clone().on_hover_text(format!(
                "{name}\n{} ({:.1}%){hint}",
                human_size(*size),
                ratio * 100.0
            ));
            if resp.clicked()
                && let Some(p) = path_opt
            {
                navigate_to = Some(p.clone());
            }
        }

        ui.add_space(10.0);

        // Légende avec barres horizontales individuelles (cliquables pour les dossiers)
        egui::ScrollArea::vertical()
            .id_salt("disk_chart_legend")
            .max_height(145.0)
            .show(ui, |ui| {
                for (name, size, is_dir, path_opt, color) in &segments {
                    let ratio = (*size as f32 / total_bytes as f32).clamp(0.0, 1.0);
                    ui.horizontal(|ui| {
                        let (swatch, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(swatch, Rounding::same(2.5), *color);

                        let label_text = if *is_dir {
                            format!("{name}/")
                        } else {
                            name.clone()
                        };
                        let name_w = 220.0;
                        let clicked = ui
                            .allocate_ui(Vec2::new(name_w, 18.0), |ui| {
                                if *is_dir {
                                    ui.link(label_text).clicked()
                                } else {
                                    ui.add(egui::Label::new(label_text).truncate());
                                    false
                                }
                            })
                            .inner;
                        if clicked && let Some(p) = path_opt {
                            navigate_to = Some(p.clone());
                        }

                        ui.add(
                            egui::ProgressBar::new(ratio)
                                .fill(*color)
                                .desired_width((ui.available_width() - 140.0).max(60.0))
                                .desired_height(8.0),
                        );
                        ui.monospace(format!("{:>9}", human_size(*size)));
                        ui.label(
                            egui::RichText::new(format!("{:>5.1}%", ratio * 100.0))
                                .color(palette.muted),
                        );
                    });
                }
            });
    });

    navigate_to
}
