use crate::config::parse_hex_rgb;
use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

pub const BG_ROOT: Color32 = Color32::from_rgb(0x0d, 0x0f, 0x18);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x11, 0x14, 0x20);
pub const BG_CARD: Color32 = Color32::from_rgb(0x14, 0x17, 0x26);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x1c, 0x21, 0x38);
pub const BG_CONTROL: Color32 = Color32::from_rgb(0x1c, 0x20, 0x33);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x24, 0x2a, 0x42);
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(0x2e, 0x36, 0x54);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf8, 0xfa, 0xfc);
pub const TEXT_BODY: Color32 = Color32::from_rgb(0xe6, 0xe9, 0xf5);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x94, 0xa0, 0xc4);
pub const DANGER_RED: Color32 = Color32::from_rgb(0xef, 0x44, 0x44);

pub fn hex_to_color32(hex: &str) -> Color32 {
    let (r, g, b) = parse_hex_rgb(hex).unwrap_or((124, 92, 255));
    Color32::from_rgb(r, g, b)
}

pub fn color32_to_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

pub fn scale_color(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 * factor).clamp(0.0, 255.0) as u8,
        (c.g() as f32 * factor).clamp(0.0, 255.0) as u8,
        (c.b() as f32 * factor).clamp(0.0, 255.0) as u8,
    )
}

pub fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

pub fn apply_winux_theme(ctx: &egui::Context, accent_hex: &str) {
    let accent = hex_to_color32(accent_hex);
    let accent_hover = scale_color(accent, 1.15);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_ROOT;
    visuals.window_fill = Color32::from_rgb(0x14, 0x17, 0x26);
    visuals.faint_bg_color = BG_CONTROL;
    visuals.extreme_bg_color = Color32::from_rgb(0x0a, 0x0c, 0x14);
    visuals.override_text_color = Some(TEXT_BODY);
    visuals.hyperlink_color = accent_hover;
    visuals.selection.bg_fill = with_alpha(accent, 110);
    visuals.selection.stroke = Stroke::new(1.0, accent);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_CONTROL;
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x1e, 0x24, 0x38);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_CONTROL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x27, 0x2e, 0x47);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x27, 0x2e, 0x47);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = with_alpha(accent, 210);
    visuals.widgets.active.weak_bg_fill = accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent_hover);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.widgets.open.bg_fill = Color32::from_rgb(0x1f, 0x25, 0x3a);
    visuals.widgets.open.weak_bg_fill = Color32::from_rgb(0x1f, 0x25, 0x3a);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = CornerRadius::same(8);

    visuals.window_stroke = Stroke::new(1.0, BORDER_CONTROL);
    visuals.window_corner_radius = CornerRadius::same(12);

    ctx.set_visuals(visuals);
}
