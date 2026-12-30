// UltimateRustCleaner - Utilitaire de nettoyage, analyse et rangement de fichiers.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod config;
mod models;
mod organize;
mod platform;
mod safety;
mod scanners;
mod similar_photos;
mod startup;
mod ui;

use std::sync::Arc;

use eframe::egui;

pub(crate) const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn load_window_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 740.0])
        .with_min_inner_size([920.0, 600.0])
        .with_decorations(false);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "UltimateRustCleaner",
        options,
        Box::new(|cc| {
            ui::configure_fonts(&cc.egui_ctx);
            Ok(Box::new(ui::CleanerApp::new()))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::load_window_icon;
    use crate::models::human_size;

    #[test]
    fn test_human_sizes() {
        assert_eq!(human_size(0), "0.0 o");
        assert_eq!(human_size(1024), "1.0 Ko");
        assert_eq!(human_size(1024 * 1024), "1.0 Mo");
        assert_eq!(human_size(1024 * 1024 * 1024), "1.0 Go");
    }

    #[test]
    fn test_window_icon_loads() {
        let icon = load_window_icon().expect("l'icone embarquee doit se decoder");
        assert_eq!(icon.width, 256);
        assert_eq!(icon.height, 256);
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // Coin superieur gauche transparent (squircle arrondi)
        assert_eq!(icon.rgba[3], 0);
        // Centre opaque (etincelle ivoire sur bouclier terracotta)
        let center_idx = (128 * 256 + 128) * 4;
        assert_eq!(icon.rgba[center_idx + 3], 255);
    }
}
