use crate::config::parse_hex_rgb;
use crate::ui::motion::UiQualityMode;
use eframe::egui::{self, Color32, CornerRadius, Rect, Shadow, Stroke, TextureHandle, TextureOptions};

// Existing public constants preserved for compatibility with top_bar, winuxfetch, rofi_launcher.
pub const BG_ROOT: Color32 = Color32::from_rgb(0x0c, 0x13, 0x24);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x0d, 0x0f, 0x16);
pub const BG_CARD: Color32 = Color32::from_rgb(0x16, 0x19, 0x22);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x1d, 0x21, 0x2d);
pub const BG_CONTROL: Color32 = Color32::from_rgb(0x1c, 0x20, 0x2b);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x26, 0x2b, 0x38);
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(0x30, 0x36, 0x46);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf5, 0xf7, 0xfa);
pub const TEXT_BODY: Color32 = Color32::from_rgb(0xdd, 0xe3, 0xee);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x9a, 0xa8, 0xc2);
pub const DANGER_RED: Color32 = Color32::from_rgb(0xff, 0x45, 0x3a);

// Liquid Glassmorphism tokens (Winux alpha 1.3.2 App UI — Modo Calidad).
pub const GLASS_SIDEBAR_FILL: Color32 = Color32::from_rgba_unmultiplied_const(13, 15, 22, 222);
pub const GLASS_SIDEBAR_QUALITY: Color32 = Color32::from_rgba_unmultiplied_const(16, 22, 36, 152);
pub const GLASS_CARD_FILL: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 18);
pub const GLASS_CARD_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 28);
pub const GLASS_CARD_ACTIVE: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 36);
pub const GLASS_CONTROL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 20);
pub const GLASS_CONTROL_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 34);
pub const GLASS_BORDER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 28);
pub const GLASS_BORDER_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 62);
pub const GLASS_SPECULAR_TOP: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 190);
pub const GLASS_MODAL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(16, 21, 34, 218);
pub const GLASS_TOAST_FILL: Color32 = Color32::from_rgba_unmultiplied_const(18, 24, 38, 216);

// Clean crisp flat tokens (Winux alpha 1.3.2 App UI — Modo Rendimiento).
pub const BG_ROOT_PERF: Color32 = Color32::from_rgb(0x0d, 0x10, 0x17);
pub const PERF_SIDEBAR_FILL: Color32 = Color32::from_rgb(0x11, 0x14, 0x1d);
pub const PERF_CARD_FILL: Color32 = Color32::from_rgb(0x17, 0x1b, 0x26);
pub const PERF_CARD_HOVER: Color32 = Color32::from_rgb(0x1e, 0x23, 0x31);
pub const PERF_CONTROL_FILL: Color32 = Color32::from_rgb(0x1d, 0x22, 0x30);
pub const PERF_CONTROL_HOVER: Color32 = Color32::from_rgb(0x26, 0x2c, 0x3d);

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

#[inline]
pub fn surface_fill_for_mode(quality: Color32, perf: Color32, mode: UiQualityMode) -> Color32 {
    if mode.is_quality() {
        quality
    } else {
        perf
    }
}

/// Generates a silky flowing-wave 192x128 Liquid Glass backdrop with accent-tinted
/// diagonal ribbon folds, pearlescent top-left atmospheric mist, secondary cool cyan
/// wave, soft edge vignette, and micro-dither to prevent 8-bit banding.
pub fn generate_ambient_backdrop_image(accent: Color32) -> egui::ColorImage {
    let mut pixels = vec![0u8; BACKDROP_W * BACKDROP_H * 4];
    let ar = accent.r() as f32;
    let ag = accent.g() as f32;
    let ab = accent.b() as f32;

    // Secondary flowing sky-cyan ribbon blended softly with accent.
    let cr = 56.0 * 0.72 + ar * 0.28;
    let cg = 189.0 * 0.72 + ag * 0.28;
    let cb = 248.0 * 0.72 + ab * 0.28;

    // Pearlescent highlight tint (#dcecff).
    let pr = 220.0f32;
    let pg = 236.0f32;
    let pb = 255.0f32;

    for y in 0..BACKDROP_H {
        let v = y as f32 / (BACKDROP_H - 1) as f32;
        for x in 0..BACKDROP_W {
            let u = x as f32 / (BACKDROP_W - 1) as f32;

            // Deep luminous midnight-indigo base (#0c1324 -> #14223c)
            let base_t = (v * 0.65 + u * 0.35).clamp(0.0, 1.0);
            let mut r = 12.0 + 8.0 * base_t;
            let mut g = 19.0 + 15.0 * base_t;
            let mut b = 36.0 + 24.0 * base_t;

            // Subtle accent-tinted pearlescent mist in upper-left corner for rich frosted refraction.
            let mx = (u - 0.14) / 0.62;
            let my = (v - 0.12) / 0.68;
            let mist = (-(mx * mx + my * my) * 1.45).exp() * 0.22;
            r += (188.0 * 0.78 + ar * 0.22 - r) * mist;
            g += (208.0 * 0.78 + ag * 0.22 - g) * mist;
            b += (238.0 * 0.78 + ab * 0.22 - b) * mist;

            // Sweeping diagonal primary silk-wave ribbon tinted by accent.
            let curve1 = 0.42 + 0.22 * (u * 2.55 - 0.35).sin() - 0.26 * (u - 0.5);
            let d1 = v - curve1;
            let trough1 = (-((d1 + 0.10) / 0.18).powi(2) * 2.1).exp() * 0.22;
            r *= 1.0 - trough1;
            g *= 1.0 - trough1;
            b *= 1.0 - trough1;

            let ribbon1 = (-(d1 / 0.21).powi(2) * 1.85).exp() * 0.46;
            r += (ar - r) * ribbon1;
            g += (ag - g) * ribbon1;
            b += (ab - b) * ribbon1;

            // Pearlescent silk crest along the upper edge of ribbon 1.
            let crest1 = (-((d1 + 0.055) / 0.075).powi(2) * 2.2).exp() * 0.26;
            r += (pr - r) * crest1;
            g += (pg - g) * crest1;
            b += (pb - b) * crest1;

            // Secondary flowing cool cyan/sky ribbon curving across the lower-right.
            let curve2 = 0.78 - 0.24 * (u * 3.1 + 0.5).cos() + 0.14 * (0.5 - u);
            let d2 = v - curve2;
            let ribbon2 = (-(d2 / 0.24).powi(2) * 1.75).exp() * 0.38;
            let r2_mask = (0.35 + 0.65 * u).clamp(0.0, 1.0);
            let w2 = ribbon2 * r2_mask;
            r += (cr - r) * w2;
            g += (cg - g) * w2;
            b += (cb - b) * w2;

            // Soft crisp specular ridge on the lower silk fold.
            let crest2 = (-((d2 - 0.03) / 0.06).powi(2) * 2.4).exp() * 0.16 * r2_mask;
            r += (pr - r) * crest2;
            g += (pg - g) * crest2;
            b += (pb - b) * crest2;

            // Subtle lower-left accent swell to echo glass refraction across sidebar & content.
            let lx = (u - 0.18) / 0.52;
            let ly = (v - 0.84) / 0.48;
            let swell = (-(lx * lx + ly * ly) * 1.6).exp() * 0.22;
            r += (ar * 0.65 + cr * 0.35 - r) * swell;
            g += (ag * 0.65 + cg * 0.35 - g) * swell;
            b += (ab * 0.65 + cb * 0.35 - b) * swell;

            // Gentle outer vignette keeps white/muted UI copy crisp and high contrast.
            let vx = (u - 0.5) * 1.68;
            let vy = (v - 0.5) * 1.68;
            let vig = (1.0 - (vx * vx + vy * vy) * 0.14).clamp(0.76, 1.0);
            // Slight overall ceiling control so frosted translucent cards stand out clearly.
            r *= vig * 0.88;
            g *= vig * 0.88;
            b *= vig * 0.90;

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
            r += (ar - r) * (0.34 * ridge_band);
            g += (ag - g) * (0.34 * ridge_band);
            b += (ab - b) * (0.34 * ridge_band);

            // Soft right-horizon cool shimmer
            let d2x = (u - 0.78) / 0.48;
            let d2y = (v - 0.72) / 0.54;
            let w2 = (-(d2x * d2x + d2y * d2y) * 1.8).exp() * 0.34;
            r += (sr - r) * w2;
            g += (sg - g) * w2;
            b += (sb - b) * w2;

            // Subtle left-top glow
            let d1x = (u - 0.20) / 0.52;
            let d1y = (v - 0.26) / 0.58;
            let w1 = (-(d1x * d1x + d1y * d1y) * 1.9).exp() * 0.24;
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

/// Caches the baked ambient Liquid Glass backdrop texture on the GPU.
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
        self.paint_for_mode(ui, rect, accent, UiQualityMode::Quality);
    }

    pub fn paint_for_mode(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        accent: Color32,
        mode: UiQualityMode,
    ) {
        if !mode.is_quality() {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, BG_ROOT_PERF);
            return;
        }

        let needs_rebuild = self.texture.is_none() || self.last_accent != Some(accent);
        if needs_rebuild {
            let img = generate_ambient_backdrop_image(accent);
            if let Some(tex) = self.texture.as_mut() {
                tex.set(img, TextureOptions::LINEAR);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "winux_v132_liquid_backdrop",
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
    apply_winux_theme_for_mode(ctx, accent_hex, UiQualityMode::Quality);
}

pub fn apply_winux_theme_for_mode(ctx: &egui::Context, accent_hex: &str, mode: UiQualityMode) {
    let accent = hex_to_color32(accent_hex);
    let accent_hover = scale_color(accent, 1.14);
    let is_quality = mode.is_quality();

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = if is_quality { BG_ROOT } else { BG_ROOT_PERF };
    visuals.window_fill = if is_quality {
        GLASS_MODAL_FILL
    } else {
        PERF_CARD_FILL
    };
    visuals.faint_bg_color = if is_quality {
        GLASS_CONTROL_FILL
    } else {
        PERF_CONTROL_FILL
    };
    visuals.extreme_bg_color = Color32::from_rgb(0x09, 0x0b, 0x10);
    visuals.override_text_color = Some(TEXT_BODY);
    visuals.hyperlink_color = accent_hover;
    visuals.selection.bg_fill = with_alpha(accent, 118);
    visuals.selection.stroke = Stroke::new(1.0, accent);

    // Opaque slate fill on noninteractive ensures ComboBox popups and menus remain readable.
    let popup_fill = if is_quality {
        Color32::from_rgba_unmultiplied(18, 24, 38, 232)
    } else {
        PERF_CARD_FILL
    };
    let border_col = if is_quality {
        GLASS_BORDER
    } else {
        BORDER_SUBTLE
    };
    let border_hover = if is_quality {
        GLASS_BORDER_HOVER
    } else {
        BORDER_CONTROL
    };

    visuals.widgets.noninteractive.bg_fill = popup_fill;
    visuals.widgets.noninteractive.weak_bg_fill = popup_fill;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border_col);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(11);

    let ctrl_fill = if is_quality {
        GLASS_CONTROL_FILL
    } else {
        PERF_CONTROL_FILL
    };
    let ctrl_hover = if is_quality {
        GLASS_CONTROL_HOVER
    } else {
        PERF_CONTROL_HOVER
    };

    visuals.widgets.inactive.bg_fill = ctrl_fill;
    visuals.widgets.inactive.weak_bg_fill = ctrl_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border_col);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = ctrl_hover;
    visuals.widgets.hovered.weak_bg_fill = ctrl_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, border_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill = with_alpha(accent, 215);
    visuals.widgets.active.weak_bg_fill = accent;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    let open_fill = if is_quality {
        Color32::from_rgba_unmultiplied(24, 32, 50, 232)
    } else {
        PERF_CONTROL_HOVER
    };
    visuals.widgets.open.bg_fill = open_fill;
    visuals.widgets.open.weak_bg_fill = open_fill;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, with_alpha(accent, 160));
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = CornerRadius::same(10);

    visuals.window_stroke = Stroke::new(1.0, border_hover);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(12);
    if is_quality {
        visuals.window_shadow = Shadow {
            offset: [0, 12],
            blur: 28,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(2, 6, 18, 128),
        };
        visuals.popup_shadow = Shadow {
            offset: [0, 8],
            blur: 22,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(2, 6, 18, 134),
        };
    } else {
        visuals.window_shadow = Shadow::NONE;
        visuals.popup_shadow = Shadow::NONE;
    }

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
