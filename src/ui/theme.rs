use crate::config::parse_hex_rgb;
use eframe::egui::{self, Color32, CornerRadius, Rect, Shadow, Stroke, TextureHandle, TextureOptions};

// Existing public constants preserved for compatibility with top_bar, winuxfetch, rofi_launcher.
pub const BG_ROOT: Color32 = Color32::from_rgb(0x0a, 0x0d, 0x15);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x0e, 0x12, 0x1d);
pub const BG_CARD: Color32 = Color32::from_rgb(0x16, 0x1b, 0x2b);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x1e, 0x25, 0x3a);
pub const BG_CONTROL: Color32 = Color32::from_rgb(0x1e, 0x23, 0x36);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x28, 0x30, 0x49);
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(0x33, 0x3d, 0x5d);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf6, 0xf8, 0xfc);
pub const TEXT_BODY: Color32 = Color32::from_rgb(0xe3, 0xe8, 0xf4);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x98, 0xa3, 0xc2);
pub const DANGER_RED: Color32 = Color32::from_rgb(0xff, 0x45, 0x3a);

// Flat Glassmorphism design tokens (Winux v1.3 App UI).
pub const GLASS_SIDEBAR_FILL: Color32 = Color32::from_rgba_unmultiplied_const(13, 16, 26, 208);
pub const GLASS_CARD_FILL: Color32 = Color32::from_rgba_unmultiplied_const(24, 28, 44, 168);
pub const GLASS_CARD_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(34, 40, 62, 196);
pub const GLASS_CARD_ACTIVE: Color32 = Color32::from_rgba_unmultiplied_const(40, 48, 74, 212);
pub const GLASS_CONTROL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 16);
pub const GLASS_CONTROL_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 28);
pub const GLASS_BORDER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 24);
pub const GLASS_BORDER_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 50);
pub const GLASS_SPECULAR_TOP: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 46);
pub const GLASS_MODAL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(19, 23, 36, 236);
pub const GLASS_TOAST_FILL: Color32 = Color32::from_rgba_unmultiplied_const(21, 26, 42, 228);
pub const SUCCESS_GREEN: Color32 = Color32::from_rgb(0x30, 0xd1, 0x58);
pub const WARNING_AMBER: Color32 = Color32::from_rgb(0xff, 0x9f, 0x0a);
pub const INFO_CYAN: Color32 = Color32::from_rgb(0x64, 0xd2, 0xff);

pub const BACKDROP_W: usize = 192;
pub const BACKDROP_H: usize = 128;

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

#[inline]
pub fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

#[inline]
pub fn multiply_alpha(c: Color32, factor: f32) -> Color32 {
    let f = factor.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * f).round() as u8)
}

#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let k = t.clamp(0.0, 1.0);
    let inv = 1.0 - k;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * k).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * k).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * k).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * k).round() as u8,
    )
}

#[inline]
pub fn tint_glass(base: Color32, accent: Color32, amount: f32) -> Color32 {
    let k = amount.clamp(0.0, 1.0);
    let inv = 1.0 - k;
    Color32::from_rgba_unmultiplied(
        (base.r() as f32 * inv + accent.r() as f32 * k).round() as u8,
        (base.g() as f32 * inv + accent.g() as f32 * k).round() as u8,
        (base.b() as f32 * inv + accent.b() as f32 * k).round() as u8,
        base.a(),
    )
}

/// Generates a smooth pre-baked 192x128 ambient glassmorphic backdrop with
/// 3 radial light pools and micro-dither to prevent 8-bit color banding.
pub fn generate_ambient_backdrop_image(accent: Color32) -> egui::ColorImage {
    let mut pixels = vec![0u8; BACKDROP_W * BACKDROP_H * 4];
    let ar = accent.r() as f32;
    let ag = accent.g() as f32;
    let ab = accent.b() as f32;

    // Cool secondary pool blended from cyan-indigo with a hint of the accent.
    let cr = 36.0 * 0.72 + ar * 0.28;
    let cg = 148.0 * 0.72 + ag * 0.28;
    let cb = 248.0 * 0.72 + ab * 0.28;

    // Luminous top bloom (soft sky-white infused with accent).
    let br = 120.0 * 0.55 + ar * 0.45;
    let bg = 142.0 * 0.55 + ag * 0.45;
    let bb = 210.0 * 0.55 + ab * 0.45;

    for y in 0..BACKDROP_H {
        let v = y as f32 / (BACKDROP_H - 1) as f32;
        for x in 0..BACKDROP_W {
            let u = x as f32 / (BACKDROP_W - 1) as f32;

            // Vertical slate-obsidian base (#080a11 -> #101524)
            let base_t = (v * 0.8 + u * 0.2).clamp(0.0, 1.0);
            let mut r = 8.0 + 8.0 * base_t;
            let mut g = 10.0 + 11.0 * base_t;
            let mut b = 17.0 + 19.0 * base_t;

            // Pool 1: Primary accent glow top-left
            let d1x = (u - 0.14) / 0.58;
            let d1y = (v - 0.18) / 0.64;
            let w1 = (-(d1x * d1x + d1y * d1y) * 1.9).exp() * 0.30;
            r += (ar - r) * w1;
            g += (ag - g) * w1;
            b += (ab - b) * w1;

            // Pool 2: Cool cyan-indigo pool bottom-right
            let d2x = (u - 0.86) / 0.62;
            let d2y = (v - 0.82) / 0.66;
            let w2 = (-(d2x * d2x + d2y * d2y) * 2.0).exp() * 0.22;
            r += (cr - r) * w2;
            g += (cg - g) * w2;
            b += (cb - b) * w2;

            // Pool 3: Soft luminous crown bloom top-center
            let d3x = (u - 0.54) / 0.52;
            let d3y = (v + 0.04) / 0.42;
            let w3 = (-(d3x * d3x + d3y * d3y) * 2.6).exp() * 0.11;
            r += (br - r) * w3;
            g += (bg - g) * w3;
            b += (bb - b) * w3;

            // Deterministic 4x4-like micro-dither (+/- 0.45 LSB) to kill banding.
            let hash = ((x as u32).wrapping_mul(374_761_393))
                .wrapping_add((y as u32).wrapping_mul(668_265_263));
            let dither = (((hash ^ (hash >> 13)) & 0xff) as f32 / 255.0 - 0.5) * 0.9;

            let idx = (y * BACKDROP_W + x) * 4;
            pixels[idx] = (r + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = (g + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = (b + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = 255;
        }
    }

    egui::ColorImage::from_rgba_unmultiplied([BACKDROP_W, BACKDROP_H], &pixels)
}

/// Caches the baked ambient glass backdrop texture on the GPU.
/// Regenerates only when the accent color changes and draws as a single quad (2 triangles).
#[derive(Default)]
pub struct AmbientBackdropCache {
    last_accent: Option<Color32>,
    texture: Option<TextureHandle>,
}

impl AmbientBackdropCache {
    pub fn paint(&mut self, ui: &egui::Ui, rect: Rect, accent: Color32) {
        let needs_rebuild = self.texture.is_none() || self.last_accent != Some(accent);
        if needs_rebuild {
            let img = generate_ambient_backdrop_image(accent);
            if let Some(tex) = self.texture.as_mut() {
                tex.set(img, TextureOptions::LINEAR);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "winux_v13_ambient_backdrop",
                    img,
                    TextureOptions::LINEAR,
                ));
            }
            self.last_accent = Some(accent);
        }

        if let Some(tex) = &self.texture {
            ui.painter().image(
                tex.id(),
                rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}

pub fn apply_winux_theme(ctx: &egui::Context, accent_hex: &str) {
    let accent = hex_to_color32(accent_hex);
    let accent_hover = scale_color(accent, 1.16);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_ROOT;
    visuals.window_fill = GLASS_MODAL_FILL;
    visuals.faint_bg_color = GLASS_CONTROL_FILL;
    visuals.extreme_bg_color = Color32::from_rgb(0x07, 0x09, 0x10);
    visuals.override_text_color = Some(TEXT_BODY);
    visuals.hyperlink_color = accent_hover;
    visuals.selection.bg_fill = with_alpha(accent, 118);
    visuals.selection.stroke = Stroke::new(1.0, accent);

    visuals.widgets.noninteractive.bg_fill = GLASS_CARD_FILL;
    visuals.widgets.noninteractive.weak_bg_fill = GLASS_CARD_FILL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, GLASS_BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    visuals.widgets.inactive.bg_fill = GLASS_CONTROL_FILL;
    visuals.widgets.inactive.weak_bg_fill = GLASS_CONTROL_FILL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, GLASS_BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = GLASS_CONTROL_HOVER;
    visuals.widgets.hovered.weak_bg_fill = GLASS_CONTROL_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, with_alpha(accent, 175));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill = with_alpha(accent, 210);
    visuals.widgets.active.weak_bg_fill = accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent_hover);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    visuals.widgets.open.bg_fill = tint_glass(GLASS_CARD_HOVER, accent, 0.16);
    visuals.widgets.open.weak_bg_fill = tint_glass(GLASS_CARD_HOVER, accent, 0.16);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, with_alpha(accent, 190));
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = CornerRadius::same(10);

    visuals.window_stroke = Stroke::new(1.0, GLASS_BORDER_HOVER);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 24,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 8],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 130),
    };

    ctx.set_visuals(visuals);

    // Slim macOS-like floating scrollbars and balanced flat spacing.
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 2.0;
        style.spacing.scroll.floating_width = 3.0;
        style.spacing.scroll.floating_allocated_width = 0.0;
    });

    // Maximize tessellation performance across all GPUs/CPUs.
    ctx.tessellation_options_mut(|t| {
        t.coarse_tessellation_culling = true;
        t.prerasterized_discs = true;
        t.round_text_to_pixels = true;
        t.round_rects_to_pixels = true;
    });
}
