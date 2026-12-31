use crate::config::parse_hex_rgb;
use eframe::egui::{self, Color32, CornerRadius, Rect, Shadow, Stroke, TextureHandle, TextureOptions};

// Existing public constants preserved for compatibility with top_bar, winuxfetch, rofi_launcher.
pub const BG_ROOT: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x13);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x0d, 0x0f, 0x16);
pub const BG_CARD: Color32 = Color32::from_rgb(0x16, 0x19, 0x22);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x1d, 0x21, 0x2d);
pub const BG_CONTROL: Color32 = Color32::from_rgb(0x1c, 0x20, 0x2b);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x26, 0x2b, 0x38);
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(0x30, 0x36, 0x46);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf5, 0xf7, 0xfa);
pub const TEXT_BODY: Color32 = Color32::from_rgb(0xdd, 0xe3, 0xee);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8e, 0x98, 0xad);
pub const DANGER_RED: Color32 = Color32::from_rgb(0xff, 0x45, 0x3a);

// True Flat Design + refined neutral Glassmorphism tokens (Winux alpha 1.3.1 App UI).
pub const GLASS_SIDEBAR_FILL: Color32 = Color32::from_rgba_unmultiplied_const(13, 15, 22, 222);
pub const GLASS_CARD_FILL: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 11);
pub const GLASS_CARD_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 18);
pub const GLASS_CARD_ACTIVE: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 24);
pub const GLASS_CONTROL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 14);
pub const GLASS_CONTROL_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 24);
pub const GLASS_BORDER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 16);
pub const GLASS_BORDER_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 34);
pub const GLASS_SPECULAR_TOP: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 0);
pub const GLASS_MODAL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(18, 20, 28, 244);
pub const GLASS_TOAST_FILL: Color32 = Color32::from_rgba_unmultiplied_const(20, 23, 32, 240);
pub const SUCCESS_GREEN: Color32 = Color32::from_rgb(0x30, 0xd1, 0x58);
pub const WARNING_AMBER: Color32 = Color32::from_rgb(0xff, 0x9f, 0x0a);
pub const INFO_CYAN: Color32 = Color32::from_rgb(0x64, 0xd2, 0xff);

pub const BACKDROP_W: usize = 192;
pub const BACKDROP_H: usize = 128;
pub const PREVIEW_WALL_W: usize = 192;
pub const PREVIEW_WALL_H: usize = 72;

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

/// Generates a calm neutral Apple Obsidian/Graphite 192x128 ambient backdrop
/// with subtle low-saturation atmospheric washes and micro-dither to prevent banding.
pub fn generate_ambient_backdrop_image(accent: Color32) -> egui::ColorImage {
    let mut pixels = vec![0u8; BACKDROP_W * BACKDROP_H * 4];
    let ar = accent.r() as f32;
    let ag = accent.g() as f32;
    let ab = accent.b() as f32;

    // Calm slate-cyan secondary wash blended lightly with accent.
    let cr = 46.0 * 0.78 + ar * 0.22;
    let cg = 112.0 * 0.78 + ag * 0.22;
    let cb = 168.0 * 0.78 + ab * 0.22;

    for y in 0..BACKDROP_H {
        let v = y as f32 / (BACKDROP_H - 1) as f32;
        for x in 0..BACKDROP_W {
            let u = x as f32 / (BACKDROP_W - 1) as f32;

            // Neutral obsidian/graphite base (#0b0d13 -> #11141e)
            let base_t = (v * 0.75 + u * 0.25).clamp(0.0, 1.0);
            let mut r = 11.0 + 6.0 * base_t;
            let mut g = 13.0 + 7.0 * base_t;
            let mut b = 19.0 + 11.0 * base_t;

            // Subtle wide atmospheric accent wash top-left
            let d1x = (u - 0.16) / 0.74;
            let d1y = (v - 0.14) / 0.78;
            let w1 = (-(d1x * d1x + d1y * d1y) * 1.45).exp() * 0.13;
            r += (ar - r) * w1;
            g += (ag - g) * w1;
            b += (ab - b) * w1;

            // Calm slate-cyan wash bottom-right
            let d2x = (u - 0.88) / 0.76;
            let d2y = (v - 0.88) / 0.78;
            let w2 = (-(d2x * d2x + d2y * d2y) * 1.55).exp() * 0.09;
            r += (cr - r) * w2;
            g += (cg - g) * w2;
            b += (cb - b) * w2;

            // Deterministic micro-dither (+/- 0.45 LSB) to kill 8-bit banding.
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

/// Generates a smooth atmospheric rounded-corner mini-wallpaper for the taskbar live preview.
pub fn generate_preview_wallpaper_image(accent: Color32) -> egui::ColorImage {
    let mut pixels = vec![0u8; PREVIEW_WALL_W * PREVIEW_WALL_H * 4];
    let ar = accent.r() as f32;
    let ag = accent.g() as f32;
    let ab = accent.b() as f32;

    // Secondary cool horizon hue
    let sr = 42.0 * 0.70 + ar * 0.30;
    let sg = 132.0 * 0.70 + ag * 0.30;
    let sb = 214.0 * 0.70 + ab * 0.30;

    let fw = PREVIEW_WALL_W as f32;
    let fh = PREVIEW_WALL_H as f32;
    // Aspect-scaled corner radius matching ~14px card radius on ~640x150 preview
    let rad = 6.2f32;
    let hx = fw * 0.5 - rad;
    let hy = fh * 0.5 - rad;

    for y in 0..PREVIEW_WALL_H {
        let v = y as f32 / (PREVIEW_WALL_H - 1) as f32;
        let py = y as f32 + 0.5 - fh * 0.5;
        for x in 0..PREVIEW_WALL_W {
            let u = x as f32 / (PREVIEW_WALL_W - 1) as f32;
            let px = x as f32 + 0.5 - fw * 0.5;

            let dx = px.abs() - hx;
            let dy = py.abs() - hy;
            let out = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            let inside = dx.max(dy).min(0.0);
            let sd = out + inside - rad;
            let alpha = (0.5 - sd).clamp(0.0, 1.0);
            if alpha <= 0.001 {
                continue;
            }

            // Smooth twilight horizon mesh gradient
            let mut r = 13.0 + 11.0 * v;
            let mut g = 16.0 + 13.0 * v;
            let mut b = 26.0 + 20.0 * v;

            // Gentle ridge wave across middle-bottom
            let ridge = 0.56 + 0.07 * (u * 3.8 + 0.4).sin() + 0.04 * (u * 7.5 - 0.8).cos();
            let ridge_band = (-((v - ridge) / 0.24).powi(2) * 2.1).exp();
            r += (ar - r) * (0.28 * ridge_band);
            g += (ag - g) * (0.28 * ridge_band);
            b += (ab - b) * (0.28 * ridge_band);

            // Soft right-horizon cool shimmer
            let d2x = (u - 0.78) / 0.48;
            let d2y = (v - 0.72) / 0.54;
            let w2 = (-(d2x * d2x + d2y * d2y) * 1.8).exp() * 0.30;
            r += (sr - r) * w2;
            g += (sg - g) * w2;
            b += (sb - b) * w2;

            // Subtle left-top glow
            let d1x = (u - 0.20) / 0.52;
            let d1y = (v - 0.26) / 0.58;
            let w1 = (-(d1x * d1x + d1y * d1y) * 1.9).exp() * 0.20;
            r += (ar - r) * w1;
            g += (ag - g) * w1;
            b += (ab - b) * w1;

            // Darken slightly below ridge for crisp foreground contrast
            if v > ridge {
                let shade = ((v - ridge) / 0.36).clamp(0.0, 1.0) * 0.28;
                r *= 1.0 - shade;
                g *= 1.0 - shade;
                b *= 1.0 - shade;
            }

            let hash = ((x as u32).wrapping_mul(374_761_393))
                .wrapping_add((y as u32).wrapping_mul(668_265_263));
            let dither = (((hash ^ (hash >> 13)) & 0xff) as f32 / 255.0 - 0.5) * 0.8;

            let idx = (y * PREVIEW_WALL_W + x) * 4;
            pixels[idx] = (r + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = (g + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = (b + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    egui::ColorImage::from_rgba_unmultiplied([PREVIEW_WALL_W, PREVIEW_WALL_H], &pixels)
}

/// Caches the baked ambient glass backdrop texture on the GPU.
/// Regenerates only when the accent color changes and draws as a single quad (2 triangles).
#[derive(Default)]
pub struct AmbientBackdropCache {
    last_accent: Option<Color32>,
    texture: Option<TextureHandle>,
    last_preview_accent: Option<Color32>,
    preview_texture: Option<TextureHandle>,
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

    pub fn preview_texture_id(&mut self, ctx: &egui::Context, accent: Color32) -> egui::TextureId {
        let needs_rebuild =
            self.preview_texture.is_none() || self.last_preview_accent != Some(accent);
        if needs_rebuild {
            let img = generate_preview_wallpaper_image(accent);
            if let Some(tex) = self.preview_texture.as_mut() {
                tex.set(img, TextureOptions::LINEAR);
            } else {
                self.preview_texture = Some(ctx.load_texture(
                    "winux_v131_preview_wallpaper",
                    img,
                    TextureOptions::LINEAR,
                ));
            }
            self.last_preview_accent = Some(accent);
        }
        self.preview_texture
            .as_ref()
            .expect("preview texture initialized")
            .id()
    }
}

pub fn apply_winux_theme(ctx: &egui::Context, accent_hex: &str) {
    let accent = hex_to_color32(accent_hex);
    let accent_hover = scale_color(accent, 1.14);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_ROOT;
    visuals.window_fill = GLASS_MODAL_FILL;
    visuals.faint_bg_color = GLASS_CONTROL_FILL;
    visuals.extreme_bg_color = Color32::from_rgb(0x09, 0x0b, 0x10);
    visuals.override_text_color = Some(TEXT_BODY);
    visuals.hyperlink_color = accent_hover;
    visuals.selection.bg_fill = with_alpha(accent, 110);
    visuals.selection.stroke = Stroke::new(1.0, accent);

    // Opaque slate fill on noninteractive ensures ComboBox popups and menus remain readable.
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgba_unmultiplied(22, 25, 34, 238);
    visuals.widgets.noninteractive.weak_bg_fill = Color32::from_rgba_unmultiplied(22, 25, 34, 238);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, GLASS_BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    visuals.widgets.inactive.bg_fill = GLASS_CONTROL_FILL;
    visuals.widgets.inactive.weak_bg_fill = GLASS_CONTROL_FILL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, GLASS_BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(9);

    visuals.widgets.hovered.bg_fill = GLASS_CONTROL_HOVER;
    visuals.widgets.hovered.weak_bg_fill = GLASS_CONTROL_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, GLASS_BORDER_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(9);

    visuals.widgets.active.bg_fill = with_alpha(accent, 215);
    visuals.widgets.active.weak_bg_fill = accent;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(9);

    visuals.widgets.open.bg_fill = Color32::from_rgba_unmultiplied(30, 34, 46, 240);
    visuals.widgets.open.weak_bg_fill = Color32::from_rgba_unmultiplied(30, 34, 46, 240);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, with_alpha(accent, 145));
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = CornerRadius::same(9);

    visuals.window_stroke = Stroke::new(1.0, GLASS_BORDER_HOVER);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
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
