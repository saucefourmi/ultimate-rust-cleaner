// UltimateRustCleaner - Utilitaire de nettoyage, analyse et rangement de fichiers.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod config;
mod models;
mod organize;
mod safety;
mod scanners;
mod similar_photos;
mod startup;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 740.0])
            .with_min_inner_size([920.0, 600.0]),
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
    use crate::models::human_size;

    #[test]
    fn test_human_sizes() {
        assert_eq!(human_size(0), "0.0 o");
        assert_eq!(human_size(1024), "1.0 Ko");
        assert_eq!(human_size(1024 * 1024), "1.0 Mo");
        assert_eq!(human_size(1024 * 1024 * 1024), "1.0 Go");
    }
}
