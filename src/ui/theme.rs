use crate::config::parse_hex_rgb;
use crate::ui::motion::UiQualityMode;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Rect, Shadow, Stroke,
    TextureHandle, TextureOptions,
};
use std::sync::Arc;

const EMBEDDED_INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.otf");
const EMBEDDED_ROBOTO_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Roboto-Regular.ttf");

// Existing public constants preserved for compatibility with top_bar, winuxfetch, rofi_launcher.
pub const BG_ROOT: Color32 = Color32::from_rgb(0x10, 0x12, 0x17);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x15, 0x18, 0x20);
pub const BG_CARD: Color32 = Color32::from_rgb(0x18, 0x1b, 0x23);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x1f, 0x23, 0x2d);
pub const BG_CONTROL: Color32 = Color32::from_rgb(0x1c, 0x20, 0x29);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x28, 0x2c, 0x36);
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(0x34, 0x39, 0x45);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf5, 0xf5, 0xf7);
pub const TEXT_BODY: Color32 = Color32::from_rgb(0xd8, 0xdc, 0xe3);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8e, 0x95, 0xa3);
pub const DANGER_RED: Color32 = Color32::from_rgb(0xff, 0x45, 0x3a);

// Liquid Glassmorphism tokens (Winux alpha 2.0.0 App UI — Modo Oscuro).
pub const GLASS_SIDEBAR_FILL: Color32 = Color32::from_rgba_unmultiplied_const(21, 24, 32, 224);
pub const GLASS_SIDEBAR_QUALITY: Color32 = Color32::from_rgba_unmultiplied_const(21, 24, 32, 218);
pub const GLASS_CARD_FILL: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 11);
pub const GLASS_CARD_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 17);
pub const GLASS_CARD_ACTIVE: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 24);
pub const GLASS_CONTROL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 14);
pub const GLASS_CONTROL_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 23);
pub const GLASS_BORDER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 20);
pub const GLASS_BORDER_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 44);
pub const GLASS_SPECULAR_TOP: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 150);
pub const GLASS_MODAL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(22, 25, 32, 238);
pub const GLASS_TOAST_FILL: Color32 = Color32::from_rgba_unmultiplied_const(24, 27, 35, 236);

// Legacy flat tokens preserved for compatibility.
pub const BG_ROOT_PERF: Color32 = Color32::from_rgb(0x10, 0x12, 0x17);
pub const PERF_SIDEBAR_FILL: Color32 = Color32::from_rgb(0x14, 0x17, 0x1f);
pub const PERF_CARD_FILL: Color32 = Color32::from_rgb(0x19, 0x1c, 0x24);
pub const PERF_CARD_HOVER: Color32 = Color32::from_rgb(0x20, 0x24, 0x2e);
pub const PERF_CONTROL_FILL: Color32 = Color32::from_rgb(0x1f, 0x23, 0x2d);
pub const PERF_CONTROL_HOVER: Color32 = Color32::from_rgb(0x28, 0x2d, 0x3a);

pub const SUCCESS_GREEN: Color32 = Color32::from_rgb(0x30, 0xd1, 0x58);
pub const WARNING_AMBER: Color32 = Color32::from_rgb(0xff, 0x9f, 0x0a);
pub const INFO_CYAN: Color32 = Color32::from_rgb(0x64, 0xd2, 0xff);

pub const BACKDROP_W: usize = 192;
pub const BACKDROP_H: usize = 128;
pub const PREVIEW_WALL_W: usize = 192;
pub const PREVIEW_WALL_H: usize = 72;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub fn from_key(key: &str) -> Self {
        if key == "light" {
            Self::Light
        } else {
            Self::Dark
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Modo Oscuro",
            Self::Light => "Modo Claro",
        }
    }

    #[inline]
    pub fn is_light(self) -> bool {
        matches!(self, Self::Light)
    }

    #[inline]
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontStyle {
    #[default]
    Apple,
    Google,
}

impl FontStyle {
    pub fn from_key(key: &str) -> Self {
        if key == "google" {
            Self::Google
        } else {
            Self::Apple
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::Apple => "apple",
            Self::Google => "google",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Apple => "Apple (SF / Inter)",
            Self::Google => "Google (Roboto)",
        }
    }
}

/// Complete Liquid Glass color token table for Modo Oscuro and Modo Claro.
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_root: Color32,
    pub sidebar_fill: Color32,
    pub card_fill: Color32,
    pub card_hover: Color32,
    pub card_active: Color32,
    pub control_fill: Color32,
    pub control_hover: Color32,
    pub border: Color32,
    pub border_hover: Color32,
    pub text_primary: Color32,
    pub text_body: Color32,
    pub text_muted: Color32,
    pub text_nav_inactive: Color32,
    pub modal_fill: Color32,
    pub toast_fill: Color32,
    pub popup_fill: Color32,
    pub open_fill: Color32,
    pub trough_fill: Color32,
    pub toggle_off_track: Color32,
    pub slider_track: Color32,
    pub scrim_color: Color32,
    pub scrim_alpha: u8,
    pub hover_tint: Color32,
    pub shadow_color: Color32,
    pub extreme_bg: Color32,
    pub danger_text: Color32,
    pub subtle_ring: Color32,
    pub theme_veil: Color32,
}

impl ThemePalette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                bg_root: BG_ROOT,
                sidebar_fill: GLASS_SIDEBAR_QUALITY,
                card_fill: GLASS_CARD_FILL,
                card_hover: GLASS_CARD_HOVER,
                card_active: GLASS_CARD_ACTIVE,
                control_fill: GLASS_CONTROL_FILL,
                control_hover: GLASS_CONTROL_HOVER,
                border: GLASS_BORDER,
                border_hover: GLASS_BORDER_HOVER,
                text_primary: TEXT_PRIMARY,
                text_body: TEXT_BODY,
                text_muted: TEXT_MUTED,
                text_nav_inactive: Color32::from_rgb(0xa6, 0xad, 0xb9),
                modal_fill: GLASS_MODAL_FILL,
                toast_fill: GLASS_TOAST_FILL,
                popup_fill: Color32::from_rgba_unmultiplied(24, 27, 35, 244),
                open_fill: Color32::from_rgba_unmultiplied(32, 36, 46, 246),
                trough_fill: Color32::from_rgba_unmultiplied(0, 0, 0, 82),
                toggle_off_track: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                slider_track: Color32::from_rgba_unmultiplied(255, 255, 255, 32),
                scrim_color: Color32::from_rgb(8, 10, 14),
                scrim_alpha: 152,
                hover_tint: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                shadow_color: Color32::from_rgba_unmultiplied(0, 0, 0, 86),
                extreme_bg: Color32::from_rgb(0x0b, 0x0d, 0x11),
                danger_text: Color32::from_rgb(0xff, 0xc2, 0xbc),
                subtle_ring: Color32::from_rgba_unmultiplied(255, 255, 255, 185),
                theme_veil: Color32::from_rgb(0x10, 0x12, 0x17),
            },
            ThemeMode::Light => Self {
                bg_root: Color32::from_rgb(0xf5, 0xf6, 0xf8),
                sidebar_fill: Color32::from_rgba_unmultiplied(248, 249, 251, 224),
                card_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 214),
                card_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 244),
                card_active: Color32::from_rgba_unmultiplied(255, 255, 255, 252),
                control_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 218),
                control_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 248),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 20),
                border_hover: Color32::from_rgba_unmultiplied(15, 23, 42, 42),
                text_primary: Color32::from_rgb(0x11, 0x18, 0x27),
                text_body: Color32::from_rgb(0x1f, 0x29, 0x37),
                text_muted: Color32::from_rgb(0x6b, 0x72, 0x80),
                text_nav_inactive: Color32::from_rgb(0x4b, 0x55, 0x63),
                modal_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 246),
                toast_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 244),
                popup_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 250),
                open_fill: Color32::from_rgba_unmultiplied(243, 244, 246, 252),
                trough_fill: Color32::from_rgba_unmultiplied(15, 23, 42, 16),
                toggle_off_track: Color32::from_rgba_unmultiplied(15, 23, 42, 38),
                slider_track: Color32::from_rgba_unmultiplied(15, 23, 42, 30),
                scrim_color: Color32::from_rgb(15, 23, 42),
                scrim_alpha: 76,
                hover_tint: Color32::from_rgba_unmultiplied(15, 23, 42, 10),
                shadow_color: Color32::from_rgba_unmultiplied(15, 23, 42, 26),
                extreme_bg: Color32::from_rgb(0xeb, 0xed, 0xf0),
                danger_text: Color32::from_rgb(0xb9, 0x1c, 0x1c),
                subtle_ring: Color32::from_rgba_unmultiplied(15, 23, 42, 145),
                theme_veil: Color32::from_rgb(0xf5, 0xf6, 0xf8),
            },
        }
    }
}

#[inline]
pub fn is_light_color(c: Color32) -> bool {
    let luma = 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
    luma > 145.0
}

#[inline]
pub fn contrast_text_on(bg: Color32) -> Color32 {
    if is_light_color(bg) {
        Color32::from_rgb(0x0f, 0x17, 0x2a)
    } else {
        Color32::WHITE
    }
}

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

#[cfg(target_os = "windows")]
fn try_load_system_font(candidates: &[&str]) -> Option<FontData> {
    let fonts_dir = std::path::PathBuf::from(r"C:\Windows\Fonts");
    for name in candidates {
        let p = fonts_dir.join(name);
        if let Ok(bytes) = std::fs::read(&p)
            && !bytes.is_empty()
        {
            return Some(FontData::from_owned(bytes));
        }
    }
    None
}

/// Applies Apple (SF Pro when installed / embedded Inter) or Google (Google Sans when installed / embedded Roboto)
/// typography as the primary proportional font across all viewports.
pub fn apply_winux_fonts(ctx: &egui::Context, style: FontStyle) {
    let mut fonts = FontDefinitions::default();
    let (key, font_data) = match style {
        FontStyle::Apple => {
            #[cfg(target_os = "windows")]
            let data = try_load_system_font(&[
                "SF-Pro-Text-Regular.otf",
                "SF-Pro-Display-Regular.otf",
                "SFProDisplay-Regular.ttf",
            ])
            .unwrap_or_else(|| FontData::from_static(EMBEDDED_INTER_REGULAR));
            #[cfg(not(target_os = "windows"))]
            let data = FontData::from_static(EMBEDDED_INTER_REGULAR);
            ("winux_apple_sans", data)
        }
        FontStyle::Google => {
            #[cfg(target_os = "windows")]
            let data = try_load_system_font(&["GoogleSans-Regular.ttf", "ProductSans-Regular.ttf"])
                .unwrap_or_else(|| FontData::from_static(EMBEDDED_ROBOTO_REGULAR));
            #[cfg(not(target_os = "windows"))]
            let data = FontData::from_static(EMBEDDED_ROBOTO_REGULAR);
            ("winux_google_sans", data)
        }
    };

    fonts
        .font_data
        .insert(key.to_string(), Arc::new(font_data));
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, key.to_string());
    ctx.set_fonts(fonts);
}

/// Generates a calm architectural 192x128 ambient backdrop tuned for Dark or Light mode.
pub fn generate_ambient_backdrop_image_for_theme(
    accent: Color32,
    theme: ThemeMode,
) -> egui::ColorImage {
    let mut pixels = vec![0u8; BACKDROP_W * BACKDROP_H * 4];
    let ar = accent.r() as f32;
    let ag = accent.g() as f32;
    let ab = accent.b() as f32;

    for y in 0..BACKDROP_H {
        let v = y as f32 / (BACKDROP_H - 1) as f32;
        for x in 0..BACKDROP_W {
            let u = x as f32 / (BACKDROP_W - 1) as f32;
            let diag = (v * 0.62 + u * 0.38).clamp(0.0, 1.0);

            let (r, g, b) = if theme.is_light() {
                // Clean porcelain alabaster base (#f6f7fa -> #edf0f5)
                let mut lr = 246.0 - 9.0 * diag;
                let mut lg = 247.0 - 7.0 * diag;
                let mut lb = 250.0 - 5.0 * diag;

                // Soft studio key-light upper-left
                let lx = (u - 0.12) / 0.72;
                let ly = (v - 0.10) / 0.68;
                let key_light = (-(lx * lx + ly * ly) * 1.45).exp() * 0.24;
                lr += (255.0 - lr) * key_light;
                lg += (255.0 - lg) * key_light;
                lb += (255.0 - lb) * key_light;

                // Restrained accent mist across top-left / upper diagonal (8–11%)
                let ax = (u - 0.16) / 0.78;
                let ay = (v - 0.14) / 0.72;
                let wash = (-(ax * ax + ay * ay) * 1.35).exp() * 0.10;
                lr += (ar * 0.55 + 245.0 * 0.45 - lr) * wash;
                lg += (ag * 0.55 + 247.0 * 0.45 - lg) * wash;
                lb += (ab * 0.55 + 250.0 * 0.45 - lb) * wash;

                // Subtle cool fill wash lower-right
                let rx = (u - 0.86) / 0.76;
                let ry = (v - 0.84) / 0.74;
                let fill = (-(rx * rx + ry * ry) * 1.5).exp() * 0.08;
                lr += (220.0 - lr) * fill;
                lg += (226.0 - lg) * fill;
                lb += (236.0 - lb) * fill;

                (lr, lg, lb)
            } else {
                // Restrained graphite-slate base (#101218 -> #161922)
                let mut dr = 16.0 + 6.0 * diag;
                let mut dg = 18.0 + 7.0 * diag;
                let mut db = 24.0 + 10.0 * diag;

                // Calm studio accent veil in upper-left (keeps pixels[0] distinct per accent)
                let ax = (u - 0.14) / 0.78;
                let ay = (v - 0.12) / 0.74;
                let wash = (-(ax * ax + ay * ay) * 1.25).exp() * 0.15;
                dr += (ar - dr) * wash;
                dg += (ag - dg) * wash;
                db += (ab - db) * wash;

                // Subtle secondary slate-cool depth lower-right
                let rx = (u - 0.84) / 0.72;
                let ry = (v - 0.82) / 0.68;
                let fill = (-(rx * rx + ry * ry) * 1.45).exp() * 0.09;
                dr += (ar * 0.35 + 48.0 * 0.65 - dr) * fill;
                dg += (ag * 0.35 + 58.0 * 0.65 - dg) * fill;
                db += (ab * 0.35 + 78.0 * 0.65 - db) * fill;

                // Very soft edge vignette for architectural depth
                let vx = (u - 0.5) * 1.65;
                let vy = (v - 0.5) * 1.65;
                let vig = (1.0 - (vx * vx + vy * vy) * 0.08).clamp(0.86, 1.0);
                (dr * vig, dg * vig, db * vig)
            };

            let hash = ((x as u32).wrapping_mul(374_761_393))
                .wrapping_add((y as u32).wrapping_mul(668_265_263));
            let dither = (((hash ^ (hash >> 13)) & 0xff) as f32 / 255.0 - 0.5) * 0.8;

            let idx = (y * BACKDROP_W + x) * 4;
            pixels[idx] = (r + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = (g + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = (b + dither).clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = 255;
        }
    }

    egui::ColorImage::from_rgba_unmultiplied([BACKDROP_W, BACKDROP_H], &pixels)
}

pub fn generate_ambient_backdrop_image(accent: Color32) -> egui::ColorImage {
    generate_ambient_backdrop_image_for_theme(accent, ThemeMode::Dark)
}

/// Generates a smooth atmospheric rounded-corner mini-wallpaper for the taskbar live preview.
pub fn generate_preview_wallpaper_image(accent: Color32) -> egui::ColorImage {
    let mut pixels = vec![0u8; PREVIEW_WALL_W * PREVIEW_WALL_H * 4];
    let ar = accent.r() as f32;
    let ag = accent.g() as f32;
    let ab = accent.b() as f32;

    let sr = 42.0 * 0.70 + ar * 0.30;
    let sg = 132.0 * 0.70 + ag * 0.30;
    let sb = 214.0 * 0.70 + ab * 0.30;

    let fw = PREVIEW_WALL_W as f32;
    let fh = PREVIEW_WALL_H as f32;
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

            let mut r = 13.0 + 11.0 * v;
            let mut g = 16.0 + 13.0 * v;
            let mut b = 26.0 + 20.0 * v;

            let ridge = 0.56 + 0.07 * (u * 3.8 + 0.4).sin() + 0.04 * (u * 7.5 - 0.8).cos();
            let ridge_band = (-((v - ridge) / 0.24).powi(2) * 2.1).exp();
            r += (ar - r) * (0.34 * ridge_band);
            g += (ag - g) * (0.34 * ridge_band);
            b += (ab - b) * (0.34 * ridge_band);

            let d2x = (u - 0.78) / 0.48;
            let d2y = (v - 0.72) / 0.54;
            let w2 = (-(d2x * d2x + d2y * d2y) * 1.8).exp() * 0.34;
            r += (sr - r) * w2;
            g += (sg - g) * w2;
            b += (sb - b) * w2;

            let d1x = (u - 0.20) / 0.52;
            let d1y = (v - 0.26) / 0.58;
            let w1 = (-(d1x * d1x + d1y * d1y) * 1.9).exp() * 0.24;
            r += (ar - r) * w1;
            g += (ag - g) * w1;
            b += (ab - b) * w1;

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
/// Regenerates only when accent color or theme mode changes and draws as a single quad.
#[derive(Default)]
pub struct AmbientBackdropCache {
    last_accent: Option<Color32>,
    last_theme: Option<ThemeMode>,
    texture: Option<TextureHandle>,
    last_preview_accent: Option<Color32>,
    preview_texture: Option<TextureHandle>,
}

impl AmbientBackdropCache {
    pub fn paint(&mut self, ui: &egui::Ui, rect: Rect, accent: Color32) {
        self.paint_for_theme(ui, rect, accent, ThemeMode::Dark);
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
        self.paint_for_theme(ui, rect, accent, ThemeMode::Dark);
    }

    pub fn paint_for_theme(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        accent: Color32,
        theme: ThemeMode,
    ) {
        let needs_rebuild = self.texture.is_none()
            || self.last_accent != Some(accent)
            || self.last_theme != Some(theme);
        if needs_rebuild {
            let img = generate_ambient_backdrop_image_for_theme(accent, theme);
            if let Some(tex) = self.texture.as_mut() {
                tex.set(img, TextureOptions::LINEAR);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "winux_v135_liquid_backdrop",
                    img,
                    TextureOptions::LINEAR,
                ));
            }
            self.last_accent = Some(accent);
            self.last_theme = Some(theme);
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
    apply_winux_theme_for_theme(ctx, accent_hex, ThemeMode::Dark);
}

pub fn apply_winux_theme_for_mode(ctx: &egui::Context, accent_hex: &str, _mode: UiQualityMode) {
    apply_winux_theme_for_theme(ctx, accent_hex, ThemeMode::Dark);
}

pub fn apply_winux_theme_for_theme(ctx: &egui::Context, accent_hex: &str, theme: ThemeMode) {
    let accent = hex_to_color32(accent_hex);
    let accent_hover = scale_color(accent, if theme.is_light() { 0.92 } else { 1.14 });
    let pal = ThemePalette::for_mode(theme);

    let mut visuals = if theme.is_light() {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = pal.bg_root;
    visuals.window_fill = pal.modal_fill;
    visuals.faint_bg_color = pal.control_fill;
    visuals.extreme_bg_color = pal.extreme_bg;
    visuals.override_text_color = Some(pal.text_body);
    visuals.hyperlink_color = accent_hover;
    visuals.selection.bg_fill = with_alpha(accent, if theme.is_light() { 76 } else { 118 });
    visuals.selection.stroke = Stroke::new(1.0, accent);

    visuals.widgets.noninteractive.bg_fill = pal.popup_fill;
    visuals.widgets.noninteractive.weak_bg_fill = pal.popup_fill;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text_body);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(12);

    visuals.widgets.inactive.bg_fill = pal.control_fill;
    visuals.widgets.inactive.weak_bg_fill = pal.control_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text_body);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(11);

    visuals.widgets.hovered.bg_fill = pal.control_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.control_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.border_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(11);

    visuals.widgets.active.bg_fill = with_alpha(accent, 215);
    visuals.widgets.active.weak_bg_fill = accent;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, contrast_text_on(accent));
    visuals.widgets.active.corner_radius = CornerRadius::same(11);

    visuals.widgets.open.bg_fill = pal.open_fill;
    visuals.widgets.open.weak_bg_fill = pal.open_fill;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, with_alpha(accent, 145));
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(11);

    visuals.window_stroke = Stroke::new(1.0, pal.border_hover);
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.menu_corner_radius = CornerRadius::same(14);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: if theme.is_light() { 18 } else { 20 },
        spread: 0,
        color: pal.shadow_color,
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: if theme.is_light() { 14 } else { 16 },
        spread: 0,
        color: pal.shadow_color,
    };

    ctx.set_visuals(visuals);

    // Slim macOS-like floating scrollbars and balanced Liquid Glass spacing.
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

    // Maximize tessellation clarity and rounded-corner anti-aliasing across all GPUs/CPUs.
    ctx.tessellation_options_mut(|t| {
        t.coarse_tessellation_culling = true;
        t.prerasterized_discs = true;
        t.round_text_to_pixels = true;
        t.round_rects_to_pixels = true;
        t.feathering = true;
        t.feathering_size_in_pixels = 1.0;
        t.bezier_tolerance = 0.08;
    });
}
