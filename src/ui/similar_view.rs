use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{self, Color32, Rounding, Stroke, Vec2};

use crate::actions::open_in_file_manager;
use crate::models::{Item, format_unix_ts, human_size};
use crate::similar_photos::load_thumbnail_rgba;
use crate::ui::theme::{Palette, card_frame, pill};

const THUMB_MAX_DIM: u32 = 180;
const MAX_LOADS_PER_FRAME: usize = 3;

#[derive(Default)]
pub struct SimilarViewState {
    thumbnails: HashMap<PathBuf, Option<egui::TextureHandle>>,
}

impl SimilarViewState {
    pub fn clear_cache(&mut self) {
        self.thumbnails.clear();
    }
}

pub fn show_similar_photos(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    palette: &Palette,
    items: &mut [Item],
    state: &mut SimilarViewState,
    status_feedback: &mut Option<String>,
) {
    if items.is_empty() {
        ui.label(
            egui::RichText::new(
                "Aucune photo similaire affichée. Choisissez un dossier et cliquez sur « Analyser ».",
            )
            .color(palette.muted),
        );
        return;
    }

    let selected_count = items.iter().filter(|i| i.checked).count();
    let selected_bytes: u64 = items.iter().filter(|i| i.checked).map(|i| i.size).sum();
    let (fg, bg) = palette.accent_pill();
    pill(
        ui,
        &format!(
            "Sélection : {selected_count} photo(s) — {}",
            human_size(selected_bytes)
        ),
        fg,
        bg,
    );
    ui.add_space(6.0);

    // Regroupe les indices par group_id en conservant l'ordre d'apparition.
    let mut group_order: Vec<usize> = Vec::new();
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut group_checked: HashMap<usize, usize> = HashMap::new();
    for (idx, item) in items.iter().enumerate() {
        if let Some(gid) = item.group_id {
            if !groups.contains_key(&gid) {
                group_order.push(gid);
            }
            groups.entry(gid).or_default().push(idx);
            if item.checked {
                *group_checked.entry(gid).or_insert(0) += 1;
            }
        }
    }

    let mut loads_this_frame = 0usize;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for gid in group_order {
                let Some(indices) = groups.get(&gid) else {
                    continue;
                };
                let total_in_group = indices.len();
                let checked_in_group = group_checked.get(&gid).copied().unwrap_or(0);

                card_frame(palette).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Groupe {gid} — {total_in_group} photos"))
                                .strong()
                                .size(14.5)
                                .color(palette.text_strong),
                        );
                        ui.label(
                            egui::RichText::new(
                                "(au moins 1 photo reste obligatoirement conservée)",
                            )
                            .color(palette.muted)
                            .size(12.0),
                        );
                    });
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        for &idx in indices {
                            let item = &mut items[idx];
                            let is_last_survivor =
                                !item.checked && checked_in_group + 1 >= total_in_group;

                            if !state.thumbnails.contains_key(&item.path)
                                && loads_this_frame < MAX_LOADS_PER_FRAME
                            {
                                loads_this_frame += 1;
                                let handle = load_thumbnail_rgba(&item.path, THUMB_MAX_DIM)
                                    .ok()
                                    .map(|(w, h, rgba)| {
                                        let color_img =
                                            egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                                        ctx.load_texture(
                                            format!("thumb_{}", item.path.display()),
                                            color_img,
                                            egui::TextureOptions::LINEAR,
                                        )
                                    });
                                state.thumbnails.insert(item.path.clone(), handle);
                                ctx.request_repaint();
                            }

                            let border_color = if item.checked {
                                palette.review
                            } else {
                                palette.safe
                            };
                            egui::Frame::none()
                                .fill(palette.bg)
                                .stroke(Stroke::new(1.5_f32, border_color))
                                .rounding(Rounding::same(12.0))
                                .inner_margin(egui::Margin::same(10.0))
                                .show(ui, |ui| {
                                    ui.set_width(205.0);
                                    ui.vertical(|ui| {
                                        // Zone d'aperçu
                                        let box_size = Vec2::new(190.0, 128.0);
                                        let (img_rect, _) =
                                            ui.allocate_exact_size(box_size, egui::Sense::hover());
                                        ui.painter().rect_filled(
                                            img_rect,
                                            Rounding::same(8.0),
                                            palette.elevated,
                                        );
                                        match state.thumbnails.get(&item.path) {
                                            Some(Some(tex)) => {
                                                let ts = tex.size_vec2();
                                                let scale = (box_size.x / ts.x.max(1.0))
                                                    .min(box_size.y / ts.y.max(1.0));
                                                let draw_size = ts * scale;
                                                let draw_rect = egui::Rect::from_center_size(
                                                    img_rect.center(),
                                                    draw_size,
                                                );
                                                ui.painter().image(
                                                    tex.id(),
                                                    draw_rect,
                                                    egui::Rect::from_min_max(
                                                        egui::pos2(0.0, 0.0),
                                                        egui::pos2(1.0, 1.0),
                                                    ),
                                                    Color32::WHITE,
                                                );
                                            }
                                            Some(None) => {
                                                ui.painter().text(
                                                    img_rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    "Aperçu indisponible",
                                                    egui::FontId::proportional(11.5),
                                                    palette.muted,
                                                );
                                            }
                                            None => {
                                                ui.painter().text(
                                                    img_rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    "Chargement…",
                                                    egui::FontId::proportional(11.5),
                                                    palette.muted,
                                                );
                                            }
                                        }

                                        ui.add_space(4.0);
                                        if item.checked {
                                            let dist = item.similarity_distance.unwrap_or(0);
                                            pill(
                                                ui,
                                                &format!("À supprimer (diff. {dist})"),
                                                palette.review,
                                                palette.review_bg,
                                            );
                                        } else {
                                            pill(
                                                ui,
                                                "À conserver",
                                                palette.safe,
                                                palette.safe_bg,
                                            );
                                        }

                                        let cb_resp =
                                            ui.add_enabled_ui(!is_last_survivor, |ui| {
                                                ui.checkbox(
                                                    &mut item.checked,
                                                    "Mettre à la corbeille",
                                                )
                                            });
                                        if is_last_survivor {
                                            cb_resp.response.on_hover_text(
                                                "Protégé : au moins une photo du groupe doit rester conservée.",
                                            );
                                        }

                                        let dims_txt = item
                                            .dimensions
                                            .map(|(w, h)| format!("{w}×{h} px"))
                                            .unwrap_or_else(|| "—".to_string());
                                        let date_txt = item
                                            .modified_ts
                                            .map(format_unix_ts)
                                            .unwrap_or_else(|| "—".to_string());
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{dims_txt} · {}",
                                                human_size(item.size)
                                            ))
                                            .size(12.0)
                                            .color(palette.text),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!("Modifiée : {date_txt}"))
                                                .size(11.0)
                                                .color(palette.muted),
                                        );
                                        let fname = item
                                            .path
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_else(|| item.path.display().to_string());
                                        ui.add(egui::Label::new(fname).truncate())
                                            .on_hover_text(item.path.display().to_string());
                                        if ui.small_button("Emplacement").clicked() {
                                            match open_in_file_manager(&item.path) {
                                                Ok(()) => *status_feedback = None,
                                                Err(err) => {
                                                    *status_feedback = Some(format!(
                                                        "Ouverture impossible : {err}"
                                                    ));
                                                }
                                            }
                                        }
                                    });
                                });
                        }
                    });
                });
                ui.add_space(8.0);
            }
        });
}
