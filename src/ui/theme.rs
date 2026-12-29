use eframe::egui::{self, Color32, Frame, Margin, Painter, Pos2, Rounding, Stroke, Vec2};

use crate::models::{RiskLevel, Tab, ThemeMode};

pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub safe: Color32,
    pub safe_bg: Color32,
    pub review: Color32,
    pub review_bg: Color32,
    pub caution: Color32,
    pub caution_bg: Color32,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                bg: Color32::from_rgb(17, 20, 27),
                sidebar: Color32::from_rgb(23, 27, 36),
                card: Color32::from_rgb(29, 34, 46),
                border: Color32::from_rgb(47, 55, 72),
                text: Color32::from_rgb(232, 236, 244),
                muted: Color32::from_rgb(148, 158, 178),
                accent: Color32::from_rgb(79, 148, 255),
                accent_soft: Color32::from_rgb(33, 52, 86),
                safe: Color32::from_rgb(66, 198, 130),
                safe_bg: Color32::from_rgb(24, 56, 42),
                review: Color32::from_rgb(245, 176, 65),
                review_bg: Color32::from_rgb(64, 48, 22),
                caution: Color32::from_rgb(242, 95, 92),
                caution_bg: Color32::from_rgb(66, 30, 32),
            },
            ThemeMode::Light => Self {
                bg: Color32::from_rgb(245, 247, 251),
                sidebar: Color32::from_rgb(255, 255, 255),
                card: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgb(218, 224, 235),
                text: Color32::from_rgb(28, 34, 46),
                muted: Color32::from_rgb(102, 112, 133),
                accent: Color32::from_rgb(37, 99, 235),
                accent_soft: Color32::from_rgb(225, 236, 255),
                safe: Color32::from_rgb(22, 138, 84),
                safe_bg: Color32::from_rgb(222, 247, 234),
                review: Color32::from_rgb(180, 108, 14),
                review_bg: Color32::from_rgb(254, 241, 214),
                caution: Color32::from_rgb(200, 44, 44),
                caution_bg: Color32::from_rgb(254, 226, 226),
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let p = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Dark => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };
    visuals.window_fill = p.card;
    visuals.panel_fill = p.bg;
    visuals.faint_bg_color = p.card;
    visuals.extreme_bg_color = match mode {
        ThemeMode::Dark => Color32::from_rgb(13, 16, 22),
        ThemeMode::Light => Color32::from_rgb(238, 241, 247),
    };
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.inactive.rounding = Rounding::same(6.0);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);
    visuals.widgets.active.rounding = Rounding::same(6.0);
    visuals.window_rounding = Rounding::same(10.0);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    ctx.set_style(style);
}

pub fn card_frame(p: &Palette) -> Frame {
    Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(14.0))
}

pub fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::none()
        .fill(bg)
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(8.0, 2.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).strong().color(fg));
        });
}

pub fn risk_badge(ui: &mut egui::Ui, risk: RiskLevel, p: &Palette) {
    let (fg, bg) = match risk {
        RiskLevel::Safe => (p.safe, p.safe_bg),
        RiskLevel::Review => (p.review, p.review_bg),
        RiskLevel::Caution => (p.caution, p.caution_bg),
    };
    pill(ui, risk.label(), fg, bg);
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
