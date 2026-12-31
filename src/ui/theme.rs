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

// Liquid Glassmorphism tokens (Winux alpha 1.3.5 App UI — Modo Oscuro).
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

// Legacy flat tokens preserved for compatibility.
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
                text_nav_inactive: Color32::from_rgb(0xb2, 0xbc, 0xd0),
                modal_fill: GLASS_MODAL_FILL,
                toast_fill: GLASS_TOAST_FILL,
                popup_fill: Color32::from_rgba_unmultiplied(18, 24, 38, 232),
                open_fill: Color32::from_rgba_unmultiplied(24, 32, 50, 232),
                trough_fill: Color32::from_rgba_unmultiplied(8, 13, 24, 96),
                toggle_off_track: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                slider_track: Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                scrim_color: Color32::from_rgb(4, 8, 18),
                scrim_alpha: 162,
                hover_tint: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                shadow_color: Color32::from_rgba_unmultiplied(3, 7, 18, 108),
                extreme_bg: Color32::from_rgb(0x09, 0x0b, 0x10),
                danger_text: Color32::from_rgb(0xff, 0xc2, 0xbc),
                subtle_ring: Color32::from_rgba_unmultiplied(255, 255, 255, 205),
                theme_veil: Color32::from_rgb(0x0c, 0x13, 0x24),
            },
            ThemeMode::Light => Self {
                bg_root: Color32::from_rgb(0xf2, 0xf6, 0xfc),
                sidebar_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 198),
                card_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 178),
                card_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 224),
                card_active: Color32::from_rgba_unmultiplied(255, 255, 255, 244),
                control_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 188),
                control_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 236),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 26),
                border_hover: Color32::from_rgba_unmultiplied(15, 23, 42, 54),
                text_primary: Color32::from_rgb(0x0f, 0x17, 0x2a),
                text_body: Color32::from_rgb(0x1e, 0x29, 0x3b),
                text_muted: Color32::from_rgb(0x47, 0x55, 0x69),
                text_nav_inactive: Color32::from_rgb(0x33, 0x41, 0x55),
                modal_fill: Color32::from_rgba_unmultiplied(250, 252, 255, 240),
                toast_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 238),
                popup_fill: Color32::from_rgba_unmultiplied(252, 253, 255, 246),
                open_fill: Color32::from_rgba_unmultiplied(239, 244, 252, 248),
                trough_fill: Color32::from_rgba_unmultiplied(15, 23, 42, 20),
                toggle_off_track: Color32::from_rgba_unmultiplied(15, 23, 42, 42),
                slider_track: Color32::from_rgba_unmultiplied(15, 23, 42, 34),
                scrim_color: Color32::from_rgb(15, 23, 42),
                scrim_alpha: 92,
                hover_tint: Color32::from_rgba_unmultiplied(15, 23, 42, 14),
                shadow_color: Color32::from_rgba_unmultiplied(15, 23, 42, 38),
                extreme_bg: Color32::from_rgb(0xe8, 0xee, 0xf7),
                danger_text: Color32::from_rgb(0xb9, 0x1c, 0x1c),
                subtle_ring: Color32::from_rgba_unmultiplied(15, 23, 42, 165),
                theme_veil: Color32::from_rgb(0xf4, 0xf7, 0xfd),
            },
        }
    }
}

#[inline]
pub fn is_light_color(c: Color32) -> bool {
    let luma = 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
    luma > 145.0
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

/// Generates a silky flowing-wave 192x128 Liquid Glass backdrop tuned for Dark or Light mode.
pub fn generate_ambient_backdrop_image_for_theme(
    accent: Color32,
    theme: ThemeMode,
) -> egui::ColorImage {
    let mut pixels = vec![0u8; BACKDROP_W * BACKDROP_H * 4];
    let ar = accent.r() as f32;
    let ag = accent.g() as f32;
    let ab = accent.b() as f32;

    let cr = 56.0 * 0.72 + ar * 0.28;
    let cg = 189.0 * 0.72 + ag * 0.28;
    let cb = 248.0 * 0.72 + ab * 0.28;

    let pr = 220.0f32;
    let pg = 236.0f32;
    let pb = 255.0f32;

    for y in 0..BACKDROP_H {
        let v = y as f32 / (BACKDROP_H - 1) as f32;
        for x in 0..BACKDROP_W {
            let u = x as f32 / (BACKDROP_W - 1) as f32;
            let base_t = (v * 0.65 + u * 0.35).clamp(0.0, 1.0);

            let (r, g, b) = if theme.is_light() {
                // Pearl-alabaster luminous base (#f4f7fd -> #e4ecf9)
                let mut lr = 244.0 - 16.0 * base_t;
                let mut lg = 247.0 - 11.0 * base_t;
                let mut lb = 253.0 - 4.0 * base_t;

                // Soft sunlit upper-left sheen
                let mx = (u - 0.14) / 0.64;
                let my = (v - 0.12) / 0.68;
                let mist = (-(mx * mx + my * my) * 1.45).exp() * 0.30;
                lr += (255.0 - lr) * mist;
                lg += (255.0 - lg) * mist;
                lb += (255.0 - lb) * mist;

                // Pastel diagonal primary ribbon tinted by accent
                let curve1 = 0.42 + 0.22 * (u * 2.55 - 0.35).sin() - 0.26 * (u - 0.5);
                let d1 = v - curve1;
                let ribbon1 = (-(d1 / 0.23).powi(2) * 1.8).exp() * 0.26;
                let par = ar * 0.58 + 255.0 * 0.42;
                let pag = ag * 0.58 + 255.0 * 0.42;
                let pab = ab * 0.58 + 255.0 * 0.42;
                lr += (par - lr) * ribbon1;
                lg += (pag - lg) * ribbon1;
                lb += (pab - lb) * ribbon1;

                // Pearlescent ridge highlight
                let crest1 = (-((d1 + 0.055) / 0.08).powi(2) * 2.1).exp() * 0.32;
                lr += (255.0 - lr) * crest1;
                lg += (255.0 - lg) * crest1;
                lb += (255.0 - lb) * crest1;

                // Secondary cool sky-ice fold across lower-right
                let curve2 = 0.78 - 0.24 * (u * 3.1 + 0.5).cos() + 0.14 * (0.5 - u);
                let d2 = v - curve2;
                let r2_mask = (0.35 + 0.65 * u).clamp(0.0, 1.0);
                let w2 = (-(d2 / 0.26).powi(2) * 1.75).exp() * 0.22 * r2_mask;
                let scr = cr * 0.55 + 235.0 * 0.45;
                let scg = cg * 0.55 + 245.0 * 0.45;
                let scb = cb * 0.55 + 255.0 * 0.45;
                lr += (scr - lr) * w2;
                lg += (scg - lg) * w2;
                lb += (scb - lb) * w2;

                // Subtle lower-left accent swell
                let lx = (u - 0.18) / 0.52;
                let ly = (v - 0.84) / 0.48;
                let swell = (-(lx * lx + ly * ly) * 1.6).exp() * 0.14;
                lr += (par - lr) * swell;
                lg += (pag - lg) * swell;
                lb += (pab - lb) * swell;

                // Gentle cool border softness for crisp white glass cards
                let vx = (u - 0.5) * 1.62;
                let vy = (v - 0.5) * 1.62;
                let vig = (1.0 - (vx * vx + vy * vy) * 0.04).clamp(0.92, 1.0);
                (lr * vig, lg * vig, lb * vig)
            } else {
                // Deep luminous midnight-indigo base (#0c1324 -> #14223c)
                let mut dr = 12.0 + 8.0 * base_t;
                let mut dg = 19.0 + 15.0 * base_t;
                let mut db = 36.0 + 24.0 * base_t;

                let mx = (u - 0.14) / 0.62;
                let my = (v - 0.12) / 0.68;
                let mist = (-(mx * mx + my * my) * 1.45).exp() * 0.22;
                dr += (188.0 * 0.78 + ar * 0.22 - dr) * mist;
                dg += (208.0 * 0.78 + ag * 0.22 - dg) * mist;
                db += (238.0 * 0.78 + ab * 0.22 - db) * mist;

                let curve1 = 0.42 + 0.22 * (u * 2.55 - 0.35).sin() - 0.26 * (u - 0.5);
                let d1 = v - curve1;
                let trough1 = (-((d1 + 0.10) / 0.18).powi(2) * 2.1).exp() * 0.22;
                dr *= 1.0 - trough1;
                dg *= 1.0 - trough1;
                db *= 1.0 - trough1;

                let ribbon1 = (-(d1 / 0.21).powi(2) * 1.85).exp() * 0.46;
                dr += (ar - dr) * ribbon1;
                dg += (ag - dg) * ribbon1;
                db += (ab - db) * ribbon1;

                let crest1 = (-((d1 + 0.055) / 0.075).powi(2) * 2.2).exp() * 0.26;
                dr += (pr - dr) * crest1;
                dg += (pg - dg) * crest1;
                db += (pb - db) * crest1;

                let curve2 = 0.78 - 0.24 * (u * 3.1 + 0.5).cos() + 0.14 * (0.5 - u);
                let d2 = v - curve2;
                let ribbon2 = (-(d2 / 0.24).powi(2) * 1.75).exp() * 0.38;
                let r2_mask = (0.35 + 0.65 * u).clamp(0.0, 1.0);
                let w2 = ribbon2 * r2_mask;
                dr += (cr - dr) * w2;
                dg += (cg - dg) * w2;
                db += (cb - db) * w2;

                let crest2 = (-((d2 - 0.03) / 0.06).powi(2) * 2.4).exp() * 0.16 * r2_mask;
                dr += (pr - dr) * crest2;
                dg += (pg - dg) * crest2;
                db += (pb - db) * crest2;

                let lx = (u - 0.18) / 0.52;
                let ly = (v - 0.84) / 0.48;
                let swell = (-(lx * lx + ly * ly) * 1.6).exp() * 0.22;
                dr += (ar * 0.65 + cr * 0.35 - dr) * swell;
                dg += (ag * 0.65 + cg * 0.35 - dg) * swell;
                db += (ab * 0.65 + cb * 0.35 - db) * swell;

                let vx = (u - 0.5) * 1.68;
                let vy = (v - 0.5) * 1.68;
                let vig = (1.0 - (vx * vx + vy * vy) * 0.14).clamp(0.76, 1.0);
                (dr * vig * 0.88, dg * vig * 0.88, db * vig * 0.90)
            };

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
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(11);

    visuals.widgets.inactive.bg_fill = pal.control_fill;
    visuals.widgets.inactive.weak_bg_fill = pal.control_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text_body);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = pal.control_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.control_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.border_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill = with_alpha(accent, 215);
    visuals.widgets.active.weak_bg_fill = accent;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    visuals.widgets.open.bg_fill = pal.open_fill;
    visuals.widgets.open.weak_bg_fill = pal.open_fill;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, with_alpha(accent, 160));
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(10);

    visuals.window_stroke = Stroke::new(1.0, pal.border_hover);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.window_shadow = Shadow {
        offset: [0, 12],
        blur: if theme.is_light() { 26 } else { 28 },
        spread: 0,
        color: pal.shadow_color,
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 8],
        blur: if theme.is_light() { 20 } else { 22 },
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

    // Maximize tessellation performance across all GPUs/CPUs.
    ctx.tessellation_options_mut(|t| {
        t.coarse_tessellation_culling = true;
        t.prerasterized_discs = true;
        t.round_text_to_pixels = true;
        t.round_rects_to_pixels = true;
    });
}
