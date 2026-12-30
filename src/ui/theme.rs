use std::path::PathBuf;

use eframe::egui::{self, Color32, Frame, Margin, Painter, Pos2, Rounding, Stroke, Vec2};

use crate::models::{RiskLevel, Tab, ThemeMode};

pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub elevated: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub muted: Color32,
    pub subtle: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub selection_bg: Color32,
    pub highlight_bg: Color32,
    pub highlight_fg: Color32,
    pub safe: Color32,
    pub safe_bg: Color32,
    pub review: Color32,
    pub review_bg: Color32,
    pub caution: Color32,
    pub caution_bg: Color32,
    pub info: Color32,
    pub teal: Color32,
    pub plum: Color32,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            // Thème éditorial Claude Code Dark : charbon chaud mat + terracotta + ivoire doux.
            ThemeMode::Dark | ThemeMode::System => Self {
                bg: Color32::from_rgb(0x18, 0x17, 0x16),
                sidebar: Color32::from_rgb(0x26, 0x24, 0x21),
                card: Color32::from_rgb(0x26, 0x24, 0x21),
                elevated: Color32::from_rgb(0x33, 0x30, 0x2c),
                border: Color32::from_rgb(0x59, 0x54, 0x4c),
                border_subtle: Color32::from_rgb(0x35, 0x32, 0x2d),
                text: Color32::from_rgb(0xed, 0xea, 0xe3),
                text_strong: Color32::from_rgb(0xf6, 0xf4, 0xef),
                muted: Color32::from_rgb(0x9e, 0x98, 0x8c),
                subtle: Color32::from_rgb(0x7c, 0x76, 0x6b),
                accent: Color32::from_rgb(0xd9, 0x77, 0x57),
                accent_soft: Color32::from_rgb(0xe8, 0x9a, 0x7e),
                on_accent: Color32::from_rgb(0x18, 0x17, 0x16),
                selection_bg: Color32::from_rgb(0x44, 0x32, 0x2a),
                highlight_bg: Color32::from_rgb(0xb1, 0xad, 0xa1),
                highlight_fg: Color32::from_rgb(0x18, 0x17, 0x16),
                safe: Color32::from_rgb(0x8e, 0xb8, 0x8a),
                safe_bg: Color32::from_rgb(0x28, 0x33, 0x26),
                review: Color32::from_rgb(0xe2, 0xb8, 0x72),
                review_bg: Color32::from_rgb(0x3a, 0x31, 0x21),
                caution: Color32::from_rgb(0xe0, 0x7a, 0x5f),
                caution_bg: Color32::from_rgb(0x3d, 0x26, 0x20),
                info: Color32::from_rgb(0x84, 0xa9, 0xc9),
                teal: Color32::from_rgb(0x7e, 0xb5, 0xad),
                plum: Color32::from_rgb(0xc2, 0x94, 0xb4),
            },
            // Variante claire harmonisée : parchemin éditorial chaud + terracotta.
            ThemeMode::Light => Self {
                bg: Color32::from_rgb(0xf6, 0xf4, 0xef),
                sidebar: Color32::from_rgb(0xed, 0xea, 0xe3),
                card: Color32::from_rgb(0xfa, 0xf8, 0xf4),
                elevated: Color32::from_rgb(0xe8, 0xe4, 0xdc),
                border: Color32::from_rgb(0xd1, 0xca, 0xbe),
                border_subtle: Color32::from_rgb(0xdf, 0xd9, 0xce),
                text: Color32::from_rgb(0x26, 0x24, 0x21),
                text_strong: Color32::from_rgb(0x18, 0x17, 0x16),
                muted: Color32::from_rgb(0x6e, 0x68, 0x5e),
                subtle: Color32::from_rgb(0x8f, 0x89, 0x7e),
                accent: Color32::from_rgb(0xc2, 0x5e, 0x3e),
                accent_soft: Color32::from_rgb(0xa8, 0x4c, 0x30),
                on_accent: Color32::from_rgb(0xf6, 0xf4, 0xef),
                selection_bg: Color32::from_rgb(0xf2, 0xdf, 0xd6),
                highlight_bg: Color32::from_rgb(0x44, 0x32, 0x2a),
                highlight_fg: Color32::from_rgb(0xf6, 0xf4, 0xef),
                safe: Color32::from_rgb(0x3b, 0x75, 0x3a),
                safe_bg: Color32::from_rgb(0xe4, 0xf0, 0xe3),
                review: Color32::from_rgb(0x9e, 0x6b, 0x1a),
                review_bg: Color32::from_rgb(0xf7, 0xec, 0xd4),
                caution: Color32::from_rgb(0xb8, 0x45, 0x32),
                caution_bg: Color32::from_rgb(0xf9, 0xe1, 0xdb),
                info: Color32::from_rgb(0x45, 0x6f, 0x94),
                teal: Color32::from_rgb(0x3d, 0x7a, 0x72),
                plum: Color32::from_rgb(0x87, 0x54, 0x78),
            },
        }
    }

    pub fn accent_pill(&self) -> (Color32, Color32) {
        (self.accent_soft, self.selection_bg)
    }

    pub fn chart_colors(&self) -> [Color32; 9] {
        [
            self.accent,
            self.safe,
            self.review,
            self.info,
            self.plum,
            self.teal,
            self.accent_soft,
            self.caution,
            self.subtle,
        ]
    }
}

pub fn configure_fonts(ctx: &egui::Context) {
    let mut candidates = vec![PathBuf::from(r"C:\Windows\Fonts\CascadiaMono.ttf")];
    if let Some(local_data) = dirs::data_local_dir() {
        candidates.push(
            local_data
                .join("Microsoft")
                .join("Windows")
                .join("Fonts")
                .join("CascadiaMono.ttf"),
        );
    }

    let Some(bytes) = candidates.into_iter().find_map(|p| std::fs::read(p).ok()) else {
        return;
    };

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "cascadia_mono".to_owned(),
        egui::FontData::from_owned(bytes),
    );
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "cascadia_mono".to_owned());
    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let p = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Dark | ThemeMode::System => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };
    visuals.window_fill = Color32::from_rgba_unmultiplied(p.card.r(), p.card.g(), p.card.b(), 247);
    visuals.panel_fill = p.bg;
    visuals.faint_bg_color = p.card;
    visuals.extreme_bg_color = p.elevated;
    visuals.code_bg_color = p.elevated;
    visuals.override_text_color = Some(p.text);
    visuals.hyperlink_color = p.accent_soft;
    visuals.warn_fg_color = p.review;
    visuals.error_fg_color = p.caution;
    visuals.selection.bg_fill = p.selection_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.weak_bg_fill = p.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.rounding = Rounding::same(10.0);

    visuals.widgets.inactive.bg_fill = p.elevated;
    visuals.widgets.inactive.weak_bg_fill = p.elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.rounding = Rounding::same(10.0);

    visuals.widgets.hovered.bg_fill = p.selection_bg;
    visuals.widgets.hovered.weak_bg_fill = p.selection_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent_soft);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_strong);
    visuals.widgets.hovered.rounding = Rounding::same(10.0);

    visuals.widgets.active.bg_fill = p.selection_bg;
    visuals.widgets.active.weak_bg_fill = p.selection_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_strong);
    visuals.widgets.active.rounding = Rounding::same(10.0);

    visuals.widgets.open.bg_fill = p.elevated;
    visuals.widgets.open.weak_bg_fill = p.elevated;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_strong);
    visuals.widgets.open.rounding = Rounding::same(10.0);

    visuals.window_rounding = Rounding::same(16.0);
    visuals.menu_rounding = Rounding::same(12.0);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_shadow.color = Color32::from_rgba_unmultiplied(0x18, 0x17, 0x16, 130);
    visuals.popup_shadow.color = Color32::from_rgba_unmultiplied(0x18, 0x17, 0x16, 130);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    style.spacing.window_margin = Margin::same(18.0);
    style.spacing.scroll = egui::style::ScrollStyle {
        floating: true,
        bar_width: 5.0,
        handle_min_length: 20.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        floating_width: 2.0,
        floating_allocated_width: 0.0,
        foreground_color: false,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.25,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: 0.35,
        interact_handle_opacity: 0.75,
    };
    ctx.set_style(style);
}

pub fn apply_native_window_rounding(frame: &eframe::Frame, border_color: Color32) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};

        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: isize,
                dw_attribute: u32,
                pv_attribute: *const std::ffi::c_void,
                cb_attribute: u32,
            ) -> i32;
        }

        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        const DWMWA_BORDER_COLOR: u32 = 34;
        const DWMWCP_ROUND: u32 = 2;

        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        let hwnd = win32.hwnd.get();
        let corner_pref = DWMWCP_ROUND;
        let color_ref = (u32::from(border_color.b()) << 16)
            | (u32::from(border_color.g()) << 8)
            | u32::from(border_color.r());
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner_pref as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&color_ref as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (frame, border_color);
    }
}

pub fn card_frame(p: &Palette) -> Frame {
    Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(18.0))
}

pub fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    Frame::none()
        .fill(bg)
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).strong().color(fg));
        })
        .response
}

pub fn risk_color(risk: RiskLevel, p: &Palette) -> Color32 {
    match risk {
        RiskLevel::Safe => p.safe,
        RiskLevel::Review => p.review,
        RiskLevel::Caution => p.caution,
    }
}

pub fn risk_badge(ui: &mut egui::Ui, risk: RiskLevel, p: &Palette) -> egui::Response {
    risk_badge_with_tip(ui, risk, risk.explanation(), p)
}

pub fn risk_badge_with_tip(
    ui: &mut egui::Ui,
    risk: RiskLevel,
    tip: &str,
    p: &Palette,
) -> egui::Response {
    let (fg, bg) = match risk {
        RiskLevel::Safe => (p.safe, p.safe_bg),
        RiskLevel::Review => (p.review, p.review_bg),
        RiskLevel::Caution => (p.caution, p.caution_bg),
    };
    pill(ui, risk.label(), fg, bg).on_hover_text(tip)
}

pub fn draw_theme_icon(painter: &Painter, c: Pos2, mode: ThemeMode, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    match mode {
        // En mode sombre, propose un soleil pour passer en mode clair.
        ThemeMode::Dark | ThemeMode::System => {
            painter.circle_stroke(c, 3.2, stroke);
            for angle_deg in (0..360).step_by(45) {
                let rad = (angle_deg as f32).to_radians();
                let dir = Vec2::new(rad.cos(), rad.sin());
                painter.line_segment([c + dir * 5.0, c + dir * 6.8], stroke);
            }
        }
        // En mode clair, propose un croissant de lune pour passer en mode sombre.
        ThemeMode::Light => {
            let mut pts = Vec::with_capacity(18);
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let a = (-75.0_f32 + t * 230.0).to_radians();
                pts.push(c + Vec2::new(a.cos(), a.sin()) * 5.8);
            }
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                let a = (155.0_f32 - t * 230.0).to_radians();
                pts.push(c + Vec2::new(2.2, -1.6) + Vec2::new(a.cos(), a.sin()) * 4.5);
            }
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowControlIcon {
    Minimize,
    Maximize,
    Restore,
    Close,
}

pub fn draw_window_control_icon(
    painter: &Painter,
    c: Pos2,
    kind: WindowControlIcon,
    color: Color32,
) {
    match kind {
        WindowControlIcon::Minimize => {
            let stroke = Stroke::new(1.4_f32, color);
            painter.line_segment([c + Vec2::new(-5.0, 0.5), c + Vec2::new(5.0, 0.5)], stroke);
        }
        WindowControlIcon::Maximize => {
            let stroke = Stroke::new(1.3_f32, color);
            let rect = egui::Rect::from_center_size(c, Vec2::splat(9.0));
            painter.rect_stroke(rect, Rounding::same(1.5), stroke);
        }
        WindowControlIcon::Restore => {
            let stroke = Stroke::new(1.3_f32, color);
            let back = egui::Rect::from_center_size(c + Vec2::new(1.5, -1.5), Vec2::splat(7.0));
            painter.line_segment([back.left_top(), back.right_top()], stroke);
            painter.line_segment([back.right_top(), back.right_bottom()], stroke);
            let front = egui::Rect::from_center_size(c + Vec2::new(-1.5, 1.5), Vec2::splat(7.0));
            painter.rect_stroke(front, Rounding::same(1.0), stroke);
        }
        WindowControlIcon::Close => {
            let stroke = Stroke::new(1.45_f32, color);
            painter.line_segment([c + Vec2::new(-4.5, -4.5), c + Vec2::new(4.5, 4.5)], stroke);
            painter.line_segment([c + Vec2::new(4.5, -4.5), c + Vec2::new(-4.5, 4.5)], stroke);
        }
    }
}

pub fn draw_nav_icon(painter: &Painter, c: Pos2, tab: Tab, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    match tab {
        Tab::Dashboard => {
            for (dx, dy) in [(-4.0, -4.0), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)] {
                let rect = egui::Rect::from_center_size(c + Vec2::new(dx, dy), Vec2::splat(5.5));
                painter.rect_stroke(rect, Rounding::same(1.5), stroke);
            }
        }
        Tab::Clean => {
            painter.line_segment([c + Vec2::new(-4.0, -6.0), c + Vec2::new(2.0, 0.0)], stroke);
            let head = egui::Rect::from_center_size(c + Vec2::new(3.0, 3.0), Vec2::new(9.0, 5.0));
            painter.rect_stroke(head, Rounding::same(1.5), stroke);
        }
        Tab::Duplicates => {
            let front = egui::Rect::from_center_size(c + Vec2::new(2.0, 2.0), Vec2::splat(7.5));
            painter.rect_stroke(front, Rounding::same(1.5), stroke);
            painter.line_segment(
                [c + Vec2::new(-5.5, 2.0), c + Vec2::new(-5.5, -5.5)],
                stroke,
            );
            painter.line_segment(
                [c + Vec2::new(-5.5, -5.5), c + Vec2::new(2.0, -5.5)],
                stroke,
            );
        }
        Tab::SimilarPhotos => {
            let frame = egui::Rect::from_center_size(c, Vec2::new(12.0, 10.0));
            painter.rect_stroke(frame, Rounding::same(1.5), stroke);
            painter.circle_filled(c + Vec2::new(-3.0, -2.0), 1.3, color);
            let pts = vec![
                c + Vec2::new(-5.0, 4.0),
                c + Vec2::new(-1.0, 0.0),
                c + Vec2::new(1.5, 2.5),
                c + Vec2::new(3.5, -1.0),
                c + Vec2::new(5.5, 4.0),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Tab::Big => {
            let big = egui::Rect::from_center_size(c, Vec2::splat(11.0));
            painter.rect_stroke(big, Rounding::same(2.0), stroke);
            painter.line_segment([c + Vec2::new(-3.0, 2.0), c + Vec2::new(3.0, -2.0)], stroke);
        }
        Tab::Old => {
            painter.circle_stroke(c, 6.0, stroke);
            painter.line_segment([c, c + Vec2::new(0.0, -3.5)], stroke);
            painter.line_segment([c, c + Vec2::new(3.0, 1.5)], stroke);
        }
        Tab::Empty => {
            let rect = egui::Rect::from_center_size(c, Vec2::new(11.0, 10.0));
            painter.rect_stroke(rect, Rounding::same(1.5), stroke);
            painter.line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(5.0, -5.0)], stroke);
        }
        Tab::Dev => {
            painter.line_segment(
                [c + Vec2::new(-2.5, -4.5), c + Vec2::new(-6.0, 0.0)],
                stroke,
            );
            painter.line_segment([c + Vec2::new(-6.0, 0.0), c + Vec2::new(-2.5, 4.5)], stroke);
            painter.line_segment([c + Vec2::new(2.5, -4.5), c + Vec2::new(6.0, 0.0)], stroke);
            painter.line_segment([c + Vec2::new(6.0, 0.0), c + Vec2::new(2.5, 4.5)], stroke);
        }
        Tab::Disk => {
            painter.rect_stroke(
                egui::Rect::from_min_max(c + Vec2::new(-6.0, 1.0), c + Vec2::new(-3.0, 6.0)),
                Rounding::same(1.0),
                stroke,
            );
            painter.rect_stroke(
                egui::Rect::from_min_max(c + Vec2::new(-1.5, -5.0), c + Vec2::new(1.5, 6.0)),
                Rounding::same(1.0),
                stroke,
            );
            painter.rect_stroke(
                egui::Rect::from_min_max(c + Vec2::new(3.0, -1.5), c + Vec2::new(6.0, 6.0)),
                Rounding::same(1.0),
                stroke,
            );
        }
        Tab::Organize => {
            let rect = egui::Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(12.0, 9.0));
            painter.rect_stroke(rect, Rounding::same(1.5), stroke);
            painter.line_segment(
                [c + Vec2::new(-6.0, -3.5), c + Vec2::new(-1.0, -6.0)],
                stroke,
            );
            painter.line_segment(
                [c + Vec2::new(-1.0, -6.0), c + Vec2::new(2.0, -3.5)],
                stroke,
            );
        }
        Tab::Startup => {
            let pts = vec![
                c + Vec2::new(-3.5, -5.0),
                c + Vec2::new(5.0, 0.0),
                c + Vec2::new(-3.5, 5.0),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        Tab::Shred => {
            let pts = vec![
                c + Vec2::new(0.0, -6.0),
                c + Vec2::new(6.0, 5.0),
                c + Vec2::new(-6.0, 5.0),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
            painter.line_segment([c + Vec2::new(0.0, -2.0), c + Vec2::new(0.0, 1.8)], stroke);
            painter.circle_filled(c + Vec2::new(0.0, 3.6), 0.9, color);
        }
        Tab::Settings => {
            painter.circle_stroke(c, 5.0, stroke);
            painter.circle_stroke(c, 2.0, stroke);
            for angle_deg in [0.0_f32, 90.0, 180.0, 270.0] {
                let rad = angle_deg.to_radians();
                let dir = Vec2::new(rad.cos(), rad.sin());
                painter.line_segment([c + dir * 5.0, c + dir * 7.2], stroke);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn test_claude_code_dark_palette_hex_values() {
        let p = Palette::for_mode(ThemeMode::Dark);
        assert_eq!(p.bg, Color32::from_rgb(0x18, 0x17, 0x16));
        assert_eq!(p.sidebar, Color32::from_rgb(0x26, 0x24, 0x21));
        assert_eq!(p.card, Color32::from_rgb(0x26, 0x24, 0x21));
        assert_eq!(p.elevated, Color32::from_rgb(0x33, 0x30, 0x2c));
        assert_eq!(p.border, Color32::from_rgb(0x59, 0x54, 0x4c));
        assert_eq!(p.text, Color32::from_rgb(0xed, 0xea, 0xe3));
        assert_eq!(p.text_strong, Color32::from_rgb(0xf6, 0xf4, 0xef));
        assert_eq!(p.muted, Color32::from_rgb(0x9e, 0x98, 0x8c));
        assert_eq!(p.subtle, Color32::from_rgb(0x7c, 0x76, 0x6b));
        assert_eq!(p.accent, Color32::from_rgb(0xd9, 0x77, 0x57));
        assert_eq!(p.accent_soft, Color32::from_rgb(0xe8, 0x9a, 0x7e));
        assert_eq!(p.selection_bg, Color32::from_rgb(0x44, 0x32, 0x2a));
        assert_eq!(p.highlight_bg, Color32::from_rgb(0xb1, 0xad, 0xa1));
        assert_eq!(p.highlight_fg, Color32::from_rgb(0x18, 0x17, 0x16));
        assert_eq!(p.caution, Color32::from_rgb(0xe0, 0x7a, 0x5f));
        assert_eq!(p.safe, Color32::from_rgb(0x8e, 0xb8, 0x8a));
        assert_eq!(p.review, Color32::from_rgb(0xe2, 0xb8, 0x72));
        assert_eq!(p.info, Color32::from_rgb(0x84, 0xa9, 0xc9));
        assert_eq!(p.teal, Color32::from_rgb(0x7e, 0xb5, 0xad));
        assert_eq!(p.plum, Color32::from_rgb(0xc2, 0x94, 0xb4));
    }

    #[test]
    fn test_claude_code_dark_no_pure_black_or_white() {
        let p = Palette::for_mode(ThemeMode::Dark);
        let all_colors = [
            p.bg,
            p.sidebar,
            p.card,
            p.elevated,
            p.border,
            p.border_subtle,
            p.text,
            p.text_strong,
            p.muted,
            p.subtle,
            p.accent,
            p.accent_soft,
            p.on_accent,
            p.selection_bg,
            p.highlight_bg,
            p.highlight_fg,
            p.safe,
            p.safe_bg,
            p.review,
            p.review_bg,
            p.caution,
            p.caution_bg,
            p.info,
            p.teal,
            p.plum,
        ];
        for c in all_colors {
            assert_ne!(c, Color32::BLACK);
            assert_ne!(c, Color32::WHITE);
        }
    }

    #[test]
    fn test_chart_colors_distinct_and_warm() {
        let p = Palette::for_mode(ThemeMode::Dark);
        let colors = p.chart_colors();
        assert_eq!(colors.len(), 9);
        let unique: HashSet<(u8, u8, u8)> = colors.iter().map(|c| (c.r(), c.g(), c.b())).collect();
        assert_eq!(unique.len(), 9);
        for c in colors {
            assert_ne!(c, Color32::BLACK);
            assert_ne!(c, Color32::WHITE);
        }
    }
}
