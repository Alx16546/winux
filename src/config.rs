use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const VALID_ANIMATIONS: &[&str] = &[
    "black_hole",
    "systemd_linux",
    "crt_tv",
    "matrix_dissolve",
    "glitch_vortex",
    "supernova",
    "minimal_iris",
    "retro_arcade",
    "retro_scope",
];

pub const VALID_BH_PALETTES: &[&str] = &["interstellar", "cosmic_violet", "blue_star", "crimson"];
pub const VALID_ORIGINS: &[&str] = &["center", "cursor"];
pub const VALID_RENDER_MODES: &[&str] = &["gpu", "cpu_fast"];
pub const VALID_DISTROS: &[&str] = &[
    "Winux OS",
    "Arch Linux",
    "Ubuntu 24.04",
    "Fedora Workstation",
    "Debian GNU/Linux",
];
pub const VALID_TASKBAR_STYLES: &[&str] = &[
    "default",
    "transparent",
    "blur",
    "acrylic",
    "solid",
    "hidden",
];
pub const VALID_MAXIMIZED_STYLES: &[&str] = &["default", "blur", "acrylic", "solid"];
pub const VALID_ALIGNMENTS: &[&str] = &["center", "left"];
pub const VALID_SIZES: &[&str] = &["small", "normal", "large"];
pub const VALID_TOPBAR_STYLES: &[&str] = &["floating_pill", "full_bar", "islands"];
pub const VALID_TOPBAR_POSITIONS: &[&str] = &["top", "bottom"];
pub const VALID_CORNERS: &[&str] = &["default", "round", "round_small", "square"];
pub const VALID_FETCH_POSITIONS: &[&str] = &["top_right", "top_left", "bottom_right", "bottom_left"];
pub const VALID_FETCH_LOGOS: &[&str] = &["winux", "arch", "tux", "minimal", "none"];
pub const VALID_UI_MODES: &[&str] = &["quality", "performance"];
pub const VALID_THEME_MODES: &[&str] = &["dark", "light"];
pub const VALID_FONT_STYLES: &[&str] = &["apple", "google"];
pub const VALID_WIDGET_POSITIONS: &[&str] = &[
    "top_left",
    "top_center",
    "top_right",
    "center_left",
    "center",
    "center_right",
    "bottom_left",
    "bottom_center",
    "bottom_right",
];
pub const VALID_CLOCK_WIDGET_STYLES: &[&str] = &["digital", "analog"];
pub const VALID_VISUALIZER_STYLES: &[&str] = &["aurora", "bars", "orbit"];

pub fn is_valid_hex_color(s: &str) -> bool {
    let trimmed = s.trim();
    trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

pub fn parse_hex_rgb(hex_color: &str) -> Result<(u8, u8, u8), String> {
    let cleaned = hex_color.trim().strip_prefix('#').unwrap_or(hex_color.trim());
    if cleaned.len() != 6 || !cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("Color hex inválido: {hex_color:?}"));
    }
    let r = u8::from_str_radix(&cleaned[0..2], 16).map_err(|e| e.to_string())?;
    let g = u8::from_str_radix(&cleaned[2..4], 16).map_err(|e| e.to_string())?;
    let b = u8::from_str_radix(&cleaned[4..6], 16).map_err(|e| e.to_string())?;
    Ok((r, g, b))
}

fn clamp_i64(val: Option<&Value>, low: i32, high: i32, default: i32) -> i32 {
    let Some(v) = val else {
        return default;
    };
    let parsed = match v {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f as i64)),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    };
    match parsed {
        Some(n) => (n.clamp(low as i64, high as i64)) as i32,
        None => default,
    }
}

fn clamp_f32(val: Option<&Value>, low: f32, high: f32, default: f32) -> f32 {
    let Some(v) = val else {
        return default;
    };
    let parsed = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    };
    match parsed {
        Some(f) if f.is_finite() => (f as f32).clamp(low, high),
        _ => default,
    }
}

fn choice(val: Option<&Value>, allowed: &[&str], default: &str) -> String {
    if let Some(Value::String(s)) = val
        && allowed.contains(&s.as_str())
    {
        return s.clone();
    }
    default.to_string()
}

fn choice_str(s: &str, allowed: &[&str], default: &str) -> String {
    if allowed.contains(&s) {
        s.to_string()
    } else {
        default.to_string()
    }
}

fn hex_color(val: Option<&Value>, default: &str) -> String {
    if let Some(Value::String(s)) = val
        && is_valid_hex_color(s)
    {
        return s.trim().to_ascii_lowercase();
    }
    default.to_string()
}

fn hex_color_str(s: &str, default: &str) -> String {
    if is_valid_hex_color(s) {
        s.trim().to_ascii_lowercase()
    } else {
        default.to_string()
    }
}

fn coerce_bool(val: Option<&Value>, default: bool) -> bool {
    let Some(v) = val else {
        return default;
    };
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "si" | "on" => true,
            "false" | "0" | "no" | "off" => false,
            _ => default,
        },
        _ => default,
    }
}

fn coerce_str(val: Option<&Value>, default: &str) -> String {
    if let Some(Value::String(s)) = val {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    default.to_string()
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn coerce_str_truncated(val: Option<&Value>, default: &str, max_chars: usize) -> String {
    if let Some(Value::String(s)) = val {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return truncate_chars(trimmed, max_chars);
        }
    }
    truncate_chars(default, max_chars)
}

fn coerce_optional_str(val: Option<&Value>, default: &str, max_chars: usize) -> String {
    if let Some(Value::String(s)) = val {
        return truncate_chars(s.trim(), max_chars);
    }
    truncate_chars(default, max_chars)
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShutdownFxConfig {
    pub animation: String,
    pub black_hole_palette: String,
    pub duration_seconds: f32,
    pub intensity: f32,
    pub origin: String,
    pub play_sound: bool,
    pub systemd_distro: String,
    pub intercept_windows_shutdown: bool,
    pub power_menu_hotkey: String,
    pub render_mode: String,
    pub show_fps: bool,
}

impl Default for ShutdownFxConfig {
    fn default() -> Self {
        Self {
            animation: "black_hole".to_string(),
            black_hole_palette: "interstellar".to_string(),
            duration_seconds: 3.2,
            intensity: 1.2,
            origin: "center".to_string(),
            play_sound: true,
            systemd_distro: "Arch Linux".to_string(),
            intercept_windows_shutdown: false,
            power_menu_hotkey: "Ctrl+Alt+P".to_string(),
            render_mode: "gpu".to_string(),
            show_fps: false,
        }
    }
}

impl ShutdownFxConfig {
    pub fn normalize(&mut self) {
        self.animation = choice_str(&self.animation, VALID_ANIMATIONS, "black_hole");
        self.black_hole_palette =
            choice_str(&self.black_hole_palette, VALID_BH_PALETTES, "interstellar");
        if !self.duration_seconds.is_finite() {
            self.duration_seconds = 3.2;
        }
        self.duration_seconds = self.duration_seconds.clamp(1.5, 6.0);
        if !self.intensity.is_finite() {
            self.intensity = 1.2;
        }
        self.intensity = self.intensity.clamp(0.5, 2.0);
        self.origin = choice_str(&self.origin, VALID_ORIGINS, "center");
        self.systemd_distro = choice_str(&self.systemd_distro, VALID_DISTROS, "Arch Linux");
        if self.power_menu_hotkey.trim().is_empty() {
            self.power_menu_hotkey = "Ctrl+Alt+P".to_string();
        } else {
            self.power_menu_hotkey = self.power_menu_hotkey.trim().to_string();
        }
        self.render_mode = choice_str(&self.render_mode, VALID_RENDER_MODES, "gpu");
    }

    pub fn from_json(v: &Value) -> Self {
        let def = Self::default();
        let Some(obj) = v.as_object() else {
            return def;
        };
        Self {
            animation: choice(obj.get("animation"), VALID_ANIMATIONS, &def.animation),
            black_hole_palette: choice(
                obj.get("black_hole_palette"),
                VALID_BH_PALETTES,
                &def.black_hole_palette,
            ),
            duration_seconds: clamp_f32(
                obj.get("duration_seconds"),
                1.5,
                6.0,
                def.duration_seconds,
            ),
            intensity: clamp_f32(obj.get("intensity"), 0.5, 2.0, def.intensity),
            origin: choice(obj.get("origin"), VALID_ORIGINS, &def.origin),
            play_sound: coerce_bool(obj.get("play_sound"), def.play_sound),
            systemd_distro: choice(
                obj.get("systemd_distro"),
                VALID_DISTROS,
                &def.systemd_distro,
            ),
            intercept_windows_shutdown: coerce_bool(
                obj.get("intercept_windows_shutdown"),
                def.intercept_windows_shutdown,
            ),
            power_menu_hotkey: coerce_str(obj.get("power_menu_hotkey"), &def.power_menu_hotkey),
            render_mode: choice(
                obj.get("render_mode"),
                VALID_RENDER_MODES,
                &def.render_mode,
            ),
            show_fps: coerce_bool(obj.get("show_fps"), def.show_fps),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarConfig {
    pub enabled: bool,
    pub style: String,
    pub dynamic_on_maximize: bool,
    pub maximized_style: String,
    pub color: String,
    pub opacity: i32,
    pub floating_dock: bool,
    pub dock_margin_percent: i32,
    pub dock_corner_radius: i32,
    pub alignment: String,
    pub size: String,
    pub auto_hide: bool,
    pub hide_search: bool,
    pub hide_task_view: bool,
    pub hide_widgets: bool,
    pub show_clock_seconds: bool,
}

impl Default for TaskbarConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            style: "acrylic".to_string(),
            dynamic_on_maximize: true,
            maximized_style: "solid".to_string(),
            color: "#11111b".to_string(),
            opacity: 185,
            floating_dock: false,
            dock_margin_percent: 12,
            dock_corner_radius: 16,
            alignment: "center".to_string(),
            size: "normal".to_string(),
            auto_hide: false,
            hide_search: false,
            hide_task_view: false,
            hide_widgets: false,
            show_clock_seconds: false,
        }
    }
}

impl TaskbarConfig {
    pub fn normalize(&mut self) {
        self.style = choice_str(&self.style, VALID_TASKBAR_STYLES, "acrylic");
        self.maximized_style = choice_str(&self.maximized_style, VALID_MAXIMIZED_STYLES, "solid");
        self.color = hex_color_str(&self.color, "#11111b");
        self.opacity = self.opacity.clamp(0, 255);
        self.dock_margin_percent = self.dock_margin_percent.clamp(0, 30);
        self.dock_corner_radius = self.dock_corner_radius.clamp(0, 28);
        self.alignment = choice_str(&self.alignment, VALID_ALIGNMENTS, "center");
        self.size = choice_str(&self.size, VALID_SIZES, "normal");
    }

    pub fn from_json(v: &Value) -> Self {
        let def = Self::default();
        let Some(obj) = v.as_object() else {
            return def;
        };
        Self {
            enabled: coerce_bool(obj.get("enabled"), def.enabled),
            style: choice(obj.get("style"), VALID_TASKBAR_STYLES, &def.style),
            dynamic_on_maximize: coerce_bool(
                obj.get("dynamic_on_maximize"),
                def.dynamic_on_maximize,
            ),
            maximized_style: choice(
                obj.get("maximized_style"),
                VALID_MAXIMIZED_STYLES,
                &def.maximized_style,
            ),
            color: hex_color(obj.get("color"), &def.color),
            opacity: clamp_i64(obj.get("opacity"), 0, 255, def.opacity),
            floating_dock: coerce_bool(obj.get("floating_dock"), def.floating_dock),
            dock_margin_percent: clamp_i64(
                obj.get("dock_margin_percent"),
                0,
                30,
                def.dock_margin_percent,
            ),
            dock_corner_radius: clamp_i64(
                obj.get("dock_corner_radius"),
                0,
                28,
                def.dock_corner_radius,
            ),
            alignment: choice(obj.get("alignment"), VALID_ALIGNMENTS, &def.alignment),
            size: choice(obj.get("size"), VALID_SIZES, &def.size),
            auto_hide: coerce_bool(obj.get("auto_hide"), def.auto_hide),
            hide_search: coerce_bool(obj.get("hide_search"), def.hide_search),
            hide_task_view: coerce_bool(obj.get("hide_task_view"), def.hide_task_view),
            hide_widgets: coerce_bool(obj.get("hide_widgets"), def.hide_widgets),
            show_clock_seconds: coerce_bool(
                obj.get("show_clock_seconds"),
                def.show_clock_seconds,
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TopBarConfig {
    pub enabled: bool,
    pub style: String,
    pub position: String,
    pub height: i32,
    pub opacity: i32,
    #[serde(default = "default_true")]
    pub reserve_screen_space: bool,
    #[serde(default = "default_true")]
    pub adapt_open_windows: bool,
    pub bg_color: String,
    pub use_custom_accent: bool,
    pub accent_color: String,
    pub corner_radius: i32,
    pub margin_x: i32,
    pub margin_y: i32,
    pub workspace_count: i32,
    #[serde(default = "default_true")]
    pub show_launcher_button: bool,
    pub launcher_label: String,
    #[serde(default = "default_true")]
    pub show_workspaces: bool,
    #[serde(default = "default_true")]
    pub show_active_window: bool,
    #[serde(default = "default_true")]
    pub show_clock: bool,
    #[serde(default = "default_true")]
    pub clock_24h: bool,
    #[serde(default = "default_true")]
    pub clock_show_date: bool,
    pub clock_show_seconds: bool,
    #[serde(default = "default_true")]
    pub show_cpu: bool,
    #[serde(default = "default_true")]
    pub show_ram: bool,
    #[serde(default = "default_true")]
    pub show_network: bool,
    #[serde(default = "default_true")]
    pub show_battery: bool,
    #[serde(default = "default_true")]
    pub show_power_button: bool,
    #[serde(default = "default_true")]
    pub confirm_power_action: bool,
    #[serde(default = "default_true")]
    pub hide_on_fullscreen: bool,
    #[serde(default = "default_true")]
    pub desktop_clock_morph: bool,
}

impl Default for TopBarConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            style: "floating_pill".to_string(),
            position: "top".to_string(),
            height: 34,
            opacity: 215,
            reserve_screen_space: true,
            adapt_open_windows: true,
            bg_color: "#101624".to_string(),
            use_custom_accent: false,
            accent_color: "#7c5cff".to_string(),
            corner_radius: 15,
            margin_x: 14,
            margin_y: 6,
            workspace_count: 4,
            show_launcher_button: true,
            launcher_label: "Winux".to_string(),
            show_workspaces: true,
            show_active_window: true,
            show_clock: true,
            clock_24h: true,
            clock_show_date: true,
            clock_show_seconds: false,
            show_cpu: true,
            show_ram: true,
            show_network: true,
            show_battery: true,
            show_power_button: true,
            confirm_power_action: true,
            hide_on_fullscreen: true,
            desktop_clock_morph: true,
        }
    }
}

impl TopBarConfig {
    pub fn normalize(&mut self) {
        self.style = choice_str(&self.style, VALID_TOPBAR_STYLES, "floating_pill");
        self.position = choice_str(&self.position, VALID_TOPBAR_POSITIONS, "top");
        self.height = self.height.clamp(28, 44);
        self.opacity = self.opacity.clamp(60, 255);
        self.bg_color = hex_color_str(&self.bg_color, "#101624");
        self.accent_color = hex_color_str(&self.accent_color, "#7c5cff");
        self.corner_radius = self.corner_radius.clamp(0, 22);
        self.margin_x = self.margin_x.clamp(0, 64);
        self.margin_y = self.margin_y.clamp(0, 24);
        self.workspace_count = self.workspace_count.clamp(1, 8);
        let trimmed_lbl = self.launcher_label.trim();
        self.launcher_label = if trimmed_lbl.is_empty() {
            "Winux".to_string()
        } else {
            truncate_chars(trimmed_lbl, 18)
        };
    }

    pub fn from_json(v: &Value) -> Self {
        let def = Self::default();
        let Some(obj) = v.as_object() else {
            return def;
        };
        Self {
            enabled: coerce_bool(obj.get("enabled"), def.enabled),
            style: choice(obj.get("style"), VALID_TOPBAR_STYLES, &def.style),
            position: choice(obj.get("position"), VALID_TOPBAR_POSITIONS, &def.position),
            height: clamp_i64(obj.get("height"), 28, 44, def.height),
            opacity: clamp_i64(obj.get("opacity"), 60, 255, def.opacity),
            reserve_screen_space: coerce_bool(
                obj.get("reserve_screen_space"),
                def.reserve_screen_space,
            ),
            adapt_open_windows: coerce_bool(
                obj.get("adapt_open_windows"),
                def.adapt_open_windows,
            ),
            bg_color: hex_color(obj.get("bg_color"), &def.bg_color),
            use_custom_accent: coerce_bool(obj.get("use_custom_accent"), def.use_custom_accent),
            accent_color: hex_color(obj.get("accent_color"), &def.accent_color),
            corner_radius: clamp_i64(obj.get("corner_radius"), 0, 22, def.corner_radius),
            margin_x: clamp_i64(obj.get("margin_x"), 0, 64, def.margin_x),
            margin_y: clamp_i64(obj.get("margin_y"), 0, 24, def.margin_y),
            workspace_count: clamp_i64(obj.get("workspace_count"), 1, 8, def.workspace_count),
            show_launcher_button: coerce_bool(
                obj.get("show_launcher_button"),
                def.show_launcher_button,
            ),
            launcher_label: coerce_str_truncated(
                obj.get("launcher_label"),
                &def.launcher_label,
                18,
            ),
            show_workspaces: coerce_bool(obj.get("show_workspaces"), def.show_workspaces),
            show_active_window: coerce_bool(obj.get("show_active_window"), def.show_active_window),
            show_clock: coerce_bool(obj.get("show_clock"), def.show_clock),
            clock_24h: coerce_bool(obj.get("clock_24h"), def.clock_24h),
            clock_show_date: coerce_bool(obj.get("clock_show_date"), def.clock_show_date),
            clock_show_seconds: coerce_bool(obj.get("clock_show_seconds"), def.clock_show_seconds),
            show_cpu: coerce_bool(obj.get("show_cpu"), def.show_cpu),
            show_ram: coerce_bool(obj.get("show_ram"), def.show_ram),
            show_network: coerce_bool(obj.get("show_network"), def.show_network),
            show_battery: coerce_bool(obj.get("show_battery"), def.show_battery),
            show_power_button: coerce_bool(obj.get("show_power_button"), def.show_power_button),
            confirm_power_action: coerce_bool(
                obj.get("confirm_power_action"),
                def.confirm_power_action,
            ),
            hide_on_fullscreen: coerce_bool(
                obj.get("hide_on_fullscreen"),
                def.hide_on_fullscreen,
            ),
            desktop_clock_morph: coerce_bool(
                obj.get("desktop_clock_morph"),
                def.desktop_clock_morph,
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LinuxDetailsConfig {
    pub rofi_enabled: bool,
    pub rofi_hotkey: String,
    pub rofi_width: i32,
    pub rofi_max_results: i32,
    pub rofi_bg_color: String,
    pub rofi_opacity: i32,
    pub rofi_use_custom_accent: bool,
    pub rofi_accent_color: String,
    pub rofi_corner_radius: i32,
    pub rofi_placeholder: String,
    pub hyprland_borders_enabled: bool,
    pub border_color: String,
    pub inactive_border_color: String,
    pub window_corners: String,
    pub hyprland_hide_inactive_border: bool,
    pub hyprland_exclude_maximized: bool,
    pub hyprland_titlebar_enabled: bool,
    pub hyprland_titlebar_color: String,
    pub picom_opacity_enabled: bool,
    pub inactive_window_opacity: i32,
    pub active_window_opacity: i32,
    #[serde(default = "default_true")]
    pub picom_exclude_maximized: bool,
    pub tiling_enabled: bool,
    pub tiling_gap: i32,
    pub tiling_outer_gap: i32,
    pub tiling_quadrants_enabled: bool,
    pub winuxfetch_enabled: bool,
    #[serde(default = "default_true")]
    pub winuxfetch_merge_topbar: bool,
    pub winuxfetch_position: String,
    pub winuxfetch_opacity: i32,
    pub winuxfetch_click_through: bool,
    pub winuxfetch_logo_style: String,
    pub winuxfetch_title: String,
    pub winuxfetch_bg_color: String,
    pub winuxfetch_use_custom_accent: bool,
    pub winuxfetch_accent_color: String,
    pub winuxfetch_corner_radius: i32,
    pub winuxfetch_margin: i32,
    #[serde(default = "default_true")]
    pub winuxfetch_show_os: bool,
    #[serde(default = "default_true")]
    pub winuxfetch_show_uptime: bool,
    #[serde(default = "default_true")]
    pub winuxfetch_show_preset: bool,
    #[serde(default = "default_true")]
    pub winuxfetch_show_disk: bool,
    #[serde(default = "default_true")]
    pub winuxfetch_show_cpu: bool,
    #[serde(default = "default_true")]
    pub winuxfetch_show_ram: bool,
}

const DEFAULT_ROFI_PLACEHOLDER: &str = "Buscar app, '= 24*7', '> cmd', ':iris' o ':arcade'...";

impl Default for LinuxDetailsConfig {
    fn default() -> Self {
        Self {
            rofi_enabled: true,
            rofi_hotkey: "Alt+Space".to_string(),
            rofi_width: 620,
            rofi_max_results: 24,
            rofi_bg_color: "#101522".to_string(),
            rofi_opacity: 224,
            rofi_use_custom_accent: false,
            rofi_accent_color: "#7c5cff".to_string(),
            rofi_corner_radius: 20,
            rofi_placeholder: DEFAULT_ROFI_PLACEHOLDER.to_string(),
            hyprland_borders_enabled: false,
            border_color: "#7c5cff".to_string(),
            inactive_border_color: "#2a2f45".to_string(),
            window_corners: "round".to_string(),
            hyprland_hide_inactive_border: false,
            hyprland_exclude_maximized: false,
            hyprland_titlebar_enabled: false,
            hyprland_titlebar_color: "#101420".to_string(),
            picom_opacity_enabled: false,
            inactive_window_opacity: 92,
            active_window_opacity: 100,
            picom_exclude_maximized: true,
            tiling_enabled: false,
            tiling_gap: 12,
            tiling_outer_gap: 12,
            tiling_quadrants_enabled: false,
            winuxfetch_enabled: false,
            winuxfetch_merge_topbar: true,
            winuxfetch_position: "top_right".to_string(),
            winuxfetch_opacity: 205,
            winuxfetch_click_through: false,
            winuxfetch_logo_style: "winux".to_string(),
            winuxfetch_title: String::new(),
            winuxfetch_bg_color: "#101624".to_string(),
            winuxfetch_use_custom_accent: false,
            winuxfetch_accent_color: "#7c5cff".to_string(),
            winuxfetch_corner_radius: 18,
            winuxfetch_margin: 20,
            winuxfetch_show_os: true,
            winuxfetch_show_uptime: true,
            winuxfetch_show_preset: true,
            winuxfetch_show_disk: true,
            winuxfetch_show_cpu: true,
            winuxfetch_show_ram: true,
        }
    }
}

impl LinuxDetailsConfig {
    pub fn normalize(&mut self) {
        if self.rofi_hotkey.trim().is_empty() {
            self.rofi_hotkey = "Alt+Space".to_string();
        } else {
            self.rofi_hotkey = self.rofi_hotkey.trim().to_string();
        }
        self.rofi_width = self.rofi_width.clamp(380, 820);
        self.rofi_max_results = self.rofi_max_results.clamp(6, 40);
        self.rofi_bg_color = hex_color_str(&self.rofi_bg_color, "#101522");
        self.rofi_opacity = self.rofi_opacity.clamp(120, 255);
        self.rofi_accent_color = hex_color_str(&self.rofi_accent_color, "#7c5cff");
        self.rofi_corner_radius = self.rofi_corner_radius.clamp(6, 26);
        let ph = self.rofi_placeholder.trim();
        self.rofi_placeholder = if ph.is_empty() {
            DEFAULT_ROFI_PLACEHOLDER.to_string()
        } else {
            truncate_chars(ph, 72)
        };
        self.border_color = hex_color_str(&self.border_color, "#7c5cff");
        self.inactive_border_color = hex_color_str(&self.inactive_border_color, "#2a2f45");
        self.window_corners = choice_str(&self.window_corners, VALID_CORNERS, "round");
        self.hyprland_titlebar_color = hex_color_str(&self.hyprland_titlebar_color, "#101420");
        self.inactive_window_opacity = self.inactive_window_opacity.clamp(70, 100);
        self.active_window_opacity = self.active_window_opacity.clamp(85, 100);
        self.tiling_gap = self.tiling_gap.clamp(0, 28);
        self.tiling_outer_gap = self.tiling_outer_gap.clamp(0, 40);
        self.winuxfetch_position =
            choice_str(&self.winuxfetch_position, VALID_FETCH_POSITIONS, "top_right");
        self.winuxfetch_opacity = self.winuxfetch_opacity.clamp(80, 255);
        self.winuxfetch_logo_style =
            choice_str(&self.winuxfetch_logo_style, VALID_FETCH_LOGOS, "winux");
        self.winuxfetch_title = truncate_chars(self.winuxfetch_title.trim(), 32);
        self.winuxfetch_bg_color = hex_color_str(&self.winuxfetch_bg_color, "#101624");
        self.winuxfetch_accent_color = hex_color_str(&self.winuxfetch_accent_color, "#7c5cff");
        self.winuxfetch_corner_radius = self.winuxfetch_corner_radius.clamp(0, 24);
        self.winuxfetch_margin = self.winuxfetch_margin.clamp(8, 64);
    }

    pub fn from_json(v: &Value) -> Self {
        let def = Self::default();
        let Some(obj) = v.as_object() else {
            return def;
        };
        Self {
            rofi_enabled: coerce_bool(obj.get("rofi_enabled"), def.rofi_enabled),
            rofi_hotkey: coerce_str(obj.get("rofi_hotkey"), &def.rofi_hotkey),
            rofi_width: clamp_i64(obj.get("rofi_width"), 380, 820, def.rofi_width),
            rofi_max_results: clamp_i64(obj.get("rofi_max_results"), 6, 40, def.rofi_max_results),
            rofi_bg_color: hex_color(obj.get("rofi_bg_color"), &def.rofi_bg_color),
            rofi_opacity: clamp_i64(obj.get("rofi_opacity"), 120, 255, def.rofi_opacity),
            rofi_use_custom_accent: coerce_bool(
                obj.get("rofi_use_custom_accent"),
                def.rofi_use_custom_accent,
            ),
            rofi_accent_color: hex_color(obj.get("rofi_accent_color"), &def.rofi_accent_color),
            rofi_corner_radius: clamp_i64(
                obj.get("rofi_corner_radius"),
                6,
                26,
                def.rofi_corner_radius,
            ),
            rofi_placeholder: coerce_str_truncated(
                obj.get("rofi_placeholder"),
                &def.rofi_placeholder,
                72,
            ),
            hyprland_borders_enabled: coerce_bool(
                obj.get("hyprland_borders_enabled"),
                def.hyprland_borders_enabled,
            ),
            border_color: hex_color(obj.get("border_color"), &def.border_color),
            inactive_border_color: hex_color(
                obj.get("inactive_border_color"),
                &def.inactive_border_color,
            ),
            window_corners: choice(obj.get("window_corners"), VALID_CORNERS, &def.window_corners),
            hyprland_hide_inactive_border: coerce_bool(
                obj.get("hyprland_hide_inactive_border"),
                def.hyprland_hide_inactive_border,
            ),
            hyprland_exclude_maximized: coerce_bool(
                obj.get("hyprland_exclude_maximized"),
                def.hyprland_exclude_maximized,
            ),
            hyprland_titlebar_enabled: coerce_bool(
                obj.get("hyprland_titlebar_enabled"),
                def.hyprland_titlebar_enabled,
            ),
            hyprland_titlebar_color: hex_color(
                obj.get("hyprland_titlebar_color"),
                &def.hyprland_titlebar_color,
            ),
            picom_opacity_enabled: coerce_bool(
                obj.get("picom_opacity_enabled"),
                def.picom_opacity_enabled,
            ),
            inactive_window_opacity: clamp_i64(
                obj.get("inactive_window_opacity"),
                70,
                100,
                def.inactive_window_opacity,
            ),
            active_window_opacity: clamp_i64(
                obj.get("active_window_opacity"),
                85,
                100,
                def.active_window_opacity,
            ),
            picom_exclude_maximized: coerce_bool(
                obj.get("picom_exclude_maximized"),
                def.picom_exclude_maximized,
            ),
            tiling_enabled: coerce_bool(obj.get("tiling_enabled"), def.tiling_enabled),
            tiling_gap: clamp_i64(obj.get("tiling_gap"), 0, 28, def.tiling_gap),
            tiling_outer_gap: clamp_i64(obj.get("tiling_outer_gap"), 0, 40, def.tiling_outer_gap),
            tiling_quadrants_enabled: coerce_bool(
                obj.get("tiling_quadrants_enabled"),
                def.tiling_quadrants_enabled,
            ),
            winuxfetch_enabled: coerce_bool(obj.get("winuxfetch_enabled"), def.winuxfetch_enabled),
            winuxfetch_merge_topbar: coerce_bool(
                obj.get("winuxfetch_merge_topbar"),
                def.winuxfetch_merge_topbar,
            ),
            winuxfetch_position: choice(
                obj.get("winuxfetch_position"),
                VALID_FETCH_POSITIONS,
                &def.winuxfetch_position,
            ),
            winuxfetch_opacity: clamp_i64(
                obj.get("winuxfetch_opacity"),
                80,
                255,
                def.winuxfetch_opacity,
            ),
            winuxfetch_click_through: coerce_bool(
                obj.get("winuxfetch_click_through"),
                def.winuxfetch_click_through,
            ),
            winuxfetch_logo_style: choice(
                obj.get("winuxfetch_logo_style"),
                VALID_FETCH_LOGOS,
                &def.winuxfetch_logo_style,
            ),
            winuxfetch_title: coerce_optional_str(
                obj.get("winuxfetch_title"),
                &def.winuxfetch_title,
                32,
            ),
            winuxfetch_bg_color: hex_color(obj.get("winuxfetch_bg_color"), &def.winuxfetch_bg_color),
            winuxfetch_use_custom_accent: coerce_bool(
                obj.get("winuxfetch_use_custom_accent"),
                def.winuxfetch_use_custom_accent,
            ),
            winuxfetch_accent_color: hex_color(
                obj.get("winuxfetch_accent_color"),
                &def.winuxfetch_accent_color,
            ),
            winuxfetch_corner_radius: clamp_i64(
                obj.get("winuxfetch_corner_radius"),
                0,
                24,
                def.winuxfetch_corner_radius,
            ),
            winuxfetch_margin: clamp_i64(obj.get("winuxfetch_margin"), 8, 64, def.winuxfetch_margin),
            winuxfetch_show_os: coerce_bool(obj.get("winuxfetch_show_os"), def.winuxfetch_show_os),
            winuxfetch_show_uptime: coerce_bool(
                obj.get("winuxfetch_show_uptime"),
                def.winuxfetch_show_uptime,
            ),
            winuxfetch_show_preset: coerce_bool(
                obj.get("winuxfetch_show_preset"),
                def.winuxfetch_show_preset,
            ),
            winuxfetch_show_disk: coerce_bool(
                obj.get("winuxfetch_show_disk"),
                def.winuxfetch_show_disk,
            ),
            winuxfetch_show_cpu: coerce_bool(
                obj.get("winuxfetch_show_cpu"),
                def.winuxfetch_show_cpu,
            ),
            winuxfetch_show_ram: coerce_bool(
                obj.get("winuxfetch_show_ram"),
                def.winuxfetch_show_ram,
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemConfig {
    pub accent_color: String,
    pub ui_mode: String,
    pub theme_mode: String,
    pub font_style: String,
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub check_updates_on_startup: bool,
    pub autostart_migrated: bool,
    pub keep_changes_on_exit: bool,
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self {
            accent_color: "#7c5cff".to_string(),
            ui_mode: "quality".to_string(),
            theme_mode: "dark".to_string(),
            font_style: "apple".to_string(),
            start_with_windows: true,
            start_minimized: false,
            check_updates_on_startup: true,
            autostart_migrated: true,
            keep_changes_on_exit: false,
        }
    }
}

impl SystemConfig {
    pub fn normalize(&mut self) {
        self.accent_color = hex_color_str(&self.accent_color, "#7c5cff");
        self.ui_mode = choice_str(&self.ui_mode, VALID_UI_MODES, "quality");
        self.theme_mode = choice_str(&self.theme_mode, VALID_THEME_MODES, "dark");
        self.font_style = choice_str(&self.font_style, VALID_FONT_STYLES, "apple");
    }

    pub fn from_json(v: &Value) -> Self {
        let def = Self::default();
        let Some(obj) = v.as_object() else {
            return def;
        };
        let had_migration = obj.contains_key("autostart_migrated");
        let start_with_windows = if had_migration {
            coerce_bool(obj.get("start_with_windows"), def.start_with_windows)
        } else {
            true
        };
        Self {
            accent_color: hex_color(obj.get("accent_color"), &def.accent_color),
            ui_mode: choice(obj.get("ui_mode"), VALID_UI_MODES, &def.ui_mode),
            theme_mode: choice(obj.get("theme_mode"), VALID_THEME_MODES, &def.theme_mode),
            font_style: choice(obj.get("font_style"), VALID_FONT_STYLES, &def.font_style),
            start_with_windows,
            start_minimized: coerce_bool(obj.get("start_minimized"), def.start_minimized),
            check_updates_on_startup: coerce_bool(
                obj.get("check_updates_on_startup"),
                def.check_updates_on_startup,
            ),
            autostart_migrated: true,
            keep_changes_on_exit: coerce_bool(
                obj.get("keep_changes_on_exit"),
                def.keep_changes_on_exit,
            ),
        }
    }
}

/// Aesthetic desktop widgets (alpha 2.5.0): clock, calendar, system monitor,
/// greeting card and animated visualizer. All share one glass style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopWidgetsConfig {
    pub clock_enabled: bool,
    pub clock_position: String,
    pub clock_style: String,
    pub clock_show_seconds: bool,
    pub clock_show_date: bool,
    pub calendar_enabled: bool,
    pub calendar_position: String,
    pub monitor_enabled: bool,
    pub monitor_position: String,
    pub monitor_show_network: bool,
    pub greeting_enabled: bool,
    pub greeting_position: String,
    pub greeting_name: String,
    pub greeting_note: String,
    pub visualizer_enabled: bool,
    pub visualizer_position: String,
    pub visualizer_style: String,
    pub bg_color: String,
    pub opacity: i32,
    pub corner_radius: i32,
    pub margin: i32,
    pub use_custom_accent: bool,
    pub accent_color: String,
    pub click_through: bool,
    pub accent_glow: bool,
}

impl Default for DesktopWidgetsConfig {
    fn default() -> Self {
        Self {
            clock_enabled: false,
            clock_position: "top_center".to_string(),
            clock_style: "digital".to_string(),
            clock_show_seconds: false,
            clock_show_date: true,
            calendar_enabled: false,
            calendar_position: "top_left".to_string(),
            monitor_enabled: false,
            monitor_position: "bottom_right".to_string(),
            monitor_show_network: true,
            greeting_enabled: false,
            greeting_position: "center_left".to_string(),
            greeting_name: String::new(),
            greeting_note: "Hecho con Winux".to_string(),
            visualizer_enabled: false,
            visualizer_position: "bottom_center".to_string(),
            visualizer_style: "aurora".to_string(),
            bg_color: "#101624".to_string(),
            opacity: 200,
            corner_radius: 18,
            margin: 18,
            use_custom_accent: false,
            accent_color: "#7c5cff".to_string(),
            click_through: true,
            accent_glow: true,
        }
    }
}

impl DesktopWidgetsConfig {
    pub fn any_enabled(&self) -> bool {
        self.clock_enabled
            || self.calendar_enabled
            || self.monitor_enabled
            || self.greeting_enabled
            || self.visualizer_enabled
    }

    pub fn normalize(&mut self) {
        let pos = |s: &str, def: &str| choice_str(s, VALID_WIDGET_POSITIONS, def);
        self.clock_position = pos(&self.clock_position, "top_center");
        self.calendar_position = pos(&self.calendar_position, "top_left");
        self.monitor_position = pos(&self.monitor_position, "bottom_right");
        self.greeting_position = pos(&self.greeting_position, "center_left");
        self.visualizer_position = pos(&self.visualizer_position, "bottom_center");
        self.clock_style = choice_str(&self.clock_style, VALID_CLOCK_WIDGET_STYLES, "digital");
        self.visualizer_style =
            choice_str(&self.visualizer_style, VALID_VISUALIZER_STYLES, "aurora");
        self.greeting_name = truncate_chars(self.greeting_name.trim(), 24);
        self.greeting_note = truncate_chars(self.greeting_note.trim(), 64);
        self.bg_color = hex_color_str(&self.bg_color, "#101624");
        self.accent_color = hex_color_str(&self.accent_color, "#7c5cff");
        self.opacity = self.opacity.clamp(60, 255);
        self.corner_radius = self.corner_radius.clamp(0, 28);
        self.margin = self.margin.clamp(8, 64);
    }

    pub fn from_json(v: &Value) -> Self {
        let def = Self::default();
        let Some(obj) = v.as_object() else {
            return def;
        };
        let mut cfg = Self {
            clock_enabled: coerce_bool(obj.get("clock_enabled"), def.clock_enabled),
            clock_position: choice(
                obj.get("clock_position"),
                VALID_WIDGET_POSITIONS,
                &def.clock_position,
            ),
            clock_style: choice(
                obj.get("clock_style"),
                VALID_CLOCK_WIDGET_STYLES,
                &def.clock_style,
            ),
            clock_show_seconds: coerce_bool(
                obj.get("clock_show_seconds"),
                def.clock_show_seconds,
            ),
            clock_show_date: coerce_bool(obj.get("clock_show_date"), def.clock_show_date),
            calendar_enabled: coerce_bool(obj.get("calendar_enabled"), def.calendar_enabled),
            calendar_position: choice(
                obj.get("calendar_position"),
                VALID_WIDGET_POSITIONS,
                &def.calendar_position,
            ),
            monitor_enabled: coerce_bool(obj.get("monitor_enabled"), def.monitor_enabled),
            monitor_position: choice(
                obj.get("monitor_position"),
                VALID_WIDGET_POSITIONS,
                &def.monitor_position,
            ),
            monitor_show_network: coerce_bool(
                obj.get("monitor_show_network"),
                def.monitor_show_network,
            ),
            greeting_enabled: coerce_bool(obj.get("greeting_enabled"), def.greeting_enabled),
            greeting_position: choice(
                obj.get("greeting_position"),
                VALID_WIDGET_POSITIONS,
                &def.greeting_position,
            ),
            greeting_name: coerce_optional_str(obj.get("greeting_name"), &def.greeting_name, 24),
            greeting_note: coerce_optional_str(obj.get("greeting_note"), &def.greeting_note, 64),
            visualizer_enabled: coerce_bool(
                obj.get("visualizer_enabled"),
                def.visualizer_enabled,
            ),
            visualizer_position: choice(
                obj.get("visualizer_position"),
                VALID_WIDGET_POSITIONS,
                &def.visualizer_position,
            ),
            visualizer_style: choice(
                obj.get("visualizer_style"),
                VALID_VISUALIZER_STYLES,
                &def.visualizer_style,
            ),
            bg_color: hex_color(obj.get("bg_color"), &def.bg_color),
            opacity: clamp_i64(obj.get("opacity"), 60, 255, def.opacity),
            corner_radius: clamp_i64(obj.get("corner_radius"), 0, 28, def.corner_radius),
            margin: clamp_i64(obj.get("margin"), 8, 64, def.margin),
            use_custom_accent: coerce_bool(
                obj.get("use_custom_accent"),
                def.use_custom_accent,
            ),
            accent_color: hex_color(obj.get("accent_color"), &def.accent_color),
            click_through: coerce_bool(obj.get("click_through"), def.click_through),
            accent_glow: coerce_bool(obj.get("accent_glow"), def.accent_glow),
        };
        cfg.normalize();
        cfg
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WinuxConfig {
    pub active_preset: String,
    pub shutdown_fx: ShutdownFxConfig,
    pub taskbar: TaskbarConfig,
    pub top_bar: TopBarConfig,
    pub linux_details: LinuxDetailsConfig,
    pub widgets: DesktopWidgetsConfig,
    pub system: SystemConfig,
}

impl Default for WinuxConfig {
    fn default() -> Self {
        Self {
            active_preset: "cosmic_black_hole".to_string(),
            shutdown_fx: ShutdownFxConfig::default(),
            taskbar: TaskbarConfig::default(),
            top_bar: TopBarConfig::default(),
            linux_details: LinuxDetailsConfig::default(),
            widgets: DesktopWidgetsConfig::default(),
            system: SystemConfig::default(),
        }
    }
}


impl WinuxConfig {
    pub fn normalize(&mut self) {
        if self.active_preset.trim().is_empty() {
            self.active_preset = "custom".to_string();
        } else {
            self.active_preset = self.active_preset.trim().to_string();
        }
        self.shutdown_fx.normalize();
        self.taskbar.normalize();
        self.top_bar.normalize();
        self.linux_details.normalize();
        self.widgets.normalize();
        self.system.normalize();
    }

    pub fn from_json_value(value: &Value) -> Self {
        let Some(obj) = value.as_object() else {
            let mut cfg = Self::default();
            cfg.normalize();
            return cfg;
        };
        let mut cfg = Self {
            active_preset: coerce_str(obj.get("active_preset"), "custom"),
            shutdown_fx: obj
                .get("shutdown_fx")
                .map(ShutdownFxConfig::from_json)
                .unwrap_or_default(),
            taskbar: obj
                .get("taskbar")
                .map(TaskbarConfig::from_json)
                .unwrap_or_default(),
            top_bar: obj
                .get("top_bar")
                .map(TopBarConfig::from_json)
                .unwrap_or_default(),
            linux_details: obj
                .get("linux_details")
                .map(LinuxDetailsConfig::from_json)
                .unwrap_or_default(),
            widgets: obj
                .get("widgets")
                .map(DesktopWidgetsConfig::from_json)
                .unwrap_or_default(),
            system: obj
                .get("system")
                .map(SystemConfig::from_json)
                .unwrap_or_default(),
        };
        cfg.normalize();
        cfg
    }
}

pub fn get_config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("Winux");
        }
    }
    if let Some(cfg_dir) = dirs::config_dir() {
        return cfg_dir.join("winux");
    }
    PathBuf::from(".winux")
}

pub fn get_default_config_path() -> PathBuf {
    get_config_dir().join("config.json")
}

pub fn get_backup_state_path() -> PathBuf {
    get_config_dir().join("backup_state.json")
}

pub fn load_config(path: Option<&Path>) -> WinuxConfig {
    let default_path = get_default_config_path();
    let target = path.unwrap_or(&default_path);
    let Ok(content) = fs::read_to_string(target) else {
        let mut cfg = WinuxConfig::default();
        cfg.normalize();
        return cfg;
    };
    let Ok(value) = serde_json::from_str::<Value>(&content) else {
        let mut cfg = WinuxConfig::default();
        cfg.normalize();
        return cfg;
    };
    WinuxConfig::from_json_value(&value)
}

pub fn save_config(cfg: &WinuxConfig, path: Option<&Path>) -> Result<PathBuf, String> {
    let default_path = get_default_config_path();
    let target = path.unwrap_or(&default_path).to_path_buf();
    let mut normalized = cfg.clone();
    normalized.normalize();
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear directorio: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("Error al serializar JSON: {e}"))?;
    fs::write(&target, json).map_err(|e| format!("Error al escribir configuración: {e}"))?;
    Ok(target)
}

pub fn export_profile(cfg: &WinuxConfig, path: &Path) -> Result<PathBuf, String> {
    save_config(cfg, Some(path))
}

pub fn import_profile(path: &Path) -> Result<WinuxConfig, String> {
    let content = fs::read_to_string(path).map_err(|e| format!("No se pudo leer perfil: {e}"))?;
    let value: Value =
        serde_json::from_str(&content).map_err(|e| format!("JSON inválido: {e}"))?;
    if !value.is_object() {
        return Err("El archivo de perfil no contiene un objeto JSON válido.".to_string());
    }
    Ok(WinuxConfig::from_json_value(&value))
}

#[derive(Debug, Clone)]
pub struct PresetMeta {
    pub key: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub colors: [&'static str; 3],
    pub config: WinuxConfig,
}

pub fn all_presets() -> Vec<PresetMeta> {
    vec![
        PresetMeta {
            key: "windows_classic",
            name: "Windows Clásico / Restaurar",
            subtitle: "Estilo limpio de fábrica sin barras ni efectos extra",
            colors: ["#0078d4", "#1f2937", "#60a5fa"],
            config: WinuxConfig {
                active_preset: "windows_classic".to_string(),
                shutdown_fx: ShutdownFxConfig {
                    animation: "black_hole".to_string(),
                    black_hole_palette: "blue_star".to_string(),
                    duration_seconds: 2.8,
                    intensity: 1.0,
                    ..Default::default()
                },
                taskbar: TaskbarConfig {
                    enabled: false,
                    style: "default".to_string(),
                    dynamic_on_maximize: false,
                    floating_dock: false,
                    alignment: "center".to_string(),
                    hide_search: false,
                    hide_task_view: false,
                    hide_widgets: false,
                    ..Default::default()
                },
                top_bar: TopBarConfig {
                    enabled: false,
                    ..Default::default()
                },
                linux_details: LinuxDetailsConfig {
                    rofi_enabled: true,
                    hyprland_borders_enabled: false,
                    picom_opacity_enabled: false,
                    tiling_enabled: false,
                    winuxfetch_enabled: false,
                    window_corners: "default".to_string(),
                    ..Default::default()
                },
                widgets: DesktopWidgetsConfig::default(),
                system: SystemConfig {
                    accent_color: "#3b82f6".to_string(),
                    ..Default::default()
                },
            },
        },
        PresetMeta {
            key: "cosmic_black_hole",
            name: "Agujero Negro Cósmico",
            subtitle: "Gargantúa dorado, dock acrílico y lanzador Rofi",
            colors: ["#f59e0b", "#7c5cff", "#0d0f18"],
            config: WinuxConfig {
                active_preset: "cosmic_black_hole".to_string(),
                shutdown_fx: ShutdownFxConfig {
                    animation: "black_hole".to_string(),
                    black_hole_palette: "interstellar".to_string(),
                    duration_seconds: 3.4,
                    intensity: 1.35,
                    play_sound: true,
                    render_mode: "gpu".to_string(),
                    ..Default::default()
                },
                taskbar: TaskbarConfig {
                    enabled: true,
                    style: "acrylic".to_string(),
                    dynamic_on_maximize: true,
                    maximized_style: "solid".to_string(),
                    color: "#11111b".to_string(),
                    opacity: 175,
                    floating_dock: true,
                    dock_margin_percent: 12,
                    dock_corner_radius: 18,
                    alignment: "center".to_string(),
                    hide_widgets: true,
                    ..Default::default()
                },
                top_bar: TopBarConfig {
                    enabled: true,
                    style: "floating_pill".to_string(),
                    position: "top".to_string(),
                    height: 34,
                    opacity: 205,
                    ..Default::default()
                },
                linux_details: LinuxDetailsConfig {
                    rofi_enabled: true,
                    hyprland_borders_enabled: true,
                    border_color: "#f59e0b".to_string(),
                    inactive_border_color: "#2a2f45".to_string(),
                    window_corners: "round".to_string(),
                    picom_opacity_enabled: false,
                    winuxfetch_enabled: false,
                    ..Default::default()
                },
                widgets: DesktopWidgetsConfig::default(),
                system: SystemConfig {
                    accent_color: "#f59e0b".to_string(),
                    ..Default::default()
                },
            },
        },
        PresetMeta {
            key: "supernova_ultra",
            name: "Supernova Ultra (GPU WGSL)",
            subtitle: "Supernova Cósmica WGSL, dock acrílico neón y HUD FPS en vivo",
            colors: ["#00f0ff", "#ff4d94", "#090b16"],
            config: WinuxConfig {
                active_preset: "supernova_ultra".to_string(),
                shutdown_fx: ShutdownFxConfig {
                    animation: "supernova".to_string(),
                    black_hole_palette: "cosmic_violet".to_string(),
                    duration_seconds: 3.6,
                    intensity: 1.5,
                    play_sound: true,
                    render_mode: "gpu".to_string(),
                    show_fps: true,
                    ..Default::default()
                },
                taskbar: TaskbarConfig {
                    enabled: true,
                    style: "acrylic".to_string(),
                    dynamic_on_maximize: true,
                    maximized_style: "blur".to_string(),
                    color: "#090b16".to_string(),
                    opacity: 165,
                    floating_dock: true,
                    dock_margin_percent: 14,
                    dock_corner_radius: 20,
                    alignment: "center".to_string(),
                    hide_search: true,
                    hide_widgets: true,
                    ..Default::default()
                },
                top_bar: TopBarConfig {
                    enabled: true,
                    style: "floating_pill".to_string(),
                    position: "top".to_string(),
                    height: 34,
                    opacity: 215,
                    show_workspaces: true,
                    show_cpu: true,
                    show_ram: true,
                    show_network: true,
                    ..Default::default()
                },
                linux_details: LinuxDetailsConfig {
                    rofi_enabled: true,
                    hyprland_borders_enabled: true,
                    border_color: "#00f0ff".to_string(),
                    inactive_border_color: "#1e223d".to_string(),
                    window_corners: "round".to_string(),
                    picom_opacity_enabled: false,
                    tiling_enabled: true,
                    tiling_gap: 10,
                    winuxfetch_enabled: true,
                    winuxfetch_position: "top_right".to_string(),
                    winuxfetch_opacity: 200,
                    ..Default::default()
                },
                widgets: DesktopWidgetsConfig::default(),
                system: SystemConfig {
                    accent_color: "#00d4ff".to_string(),
                    ..Default::default()
                },
            },
        },
        PresetMeta {
            key: "hyprland_neon",
            name: "Hyprland Neon (Linux Rice)",
            subtitle: "Islas superiores, bordes neón, Picom, tiling y WinuxFetch",
            colors: ["#7c5cff", "#00f0ff", "#11111b"],
            config: WinuxConfig {
                active_preset: "hyprland_neon".to_string(),
                shutdown_fx: ShutdownFxConfig {
                    animation: "black_hole".to_string(),
                    black_hole_palette: "cosmic_violet".to_string(),
                    duration_seconds: 3.2,
                    intensity: 1.45,
                    ..Default::default()
                },
                taskbar: TaskbarConfig {
                    enabled: true,
                    style: "transparent".to_string(),
                    dynamic_on_maximize: true,
                    maximized_style: "blur".to_string(),
                    color: "#0d0f18".to_string(),
                    opacity: 140,
                    floating_dock: true,
                    dock_margin_percent: 16,
                    dock_corner_radius: 20,
                    alignment: "center".to_string(),
                    hide_search: true,
                    hide_task_view: true,
                    hide_widgets: true,
                    ..Default::default()
                },
                top_bar: TopBarConfig {
                    enabled: true,
                    style: "islands".to_string(),
                    position: "top".to_string(),
                    height: 36,
                    opacity: 220,
                    show_workspaces: true,
                    show_cpu: true,
                    show_ram: true,
                    show_network: true,
                    ..Default::default()
                },
                linux_details: LinuxDetailsConfig {
                    rofi_enabled: true,
                    hyprland_borders_enabled: true,
                    border_color: "#7c5cff".to_string(),
                    inactive_border_color: "#24273a".to_string(),
                    window_corners: "round".to_string(),
                    picom_opacity_enabled: true,
                    inactive_window_opacity: 90,
                    tiling_enabled: true,
                    tiling_gap: 12,
                    winuxfetch_enabled: true,
                    winuxfetch_position: "top_right".to_string(),
                    winuxfetch_opacity: 205,
                    ..Default::default()
                },
                widgets: DesktopWidgetsConfig::default(),
                system: SystemConfig {
                    accent_color: "#7c5cff".to_string(),
                    ..Default::default()
                },
            },
        },
        PresetMeta {
            key: "arch_minimal",
            name: "Arch Minimal / TTY",
            subtitle: "Apagado systemd, barra fina sólida y bordes finos redondeados",
            colors: ["#1793d1", "#10141d", "#94a3b8"],
            config: WinuxConfig {
                active_preset: "arch_minimal".to_string(),
                shutdown_fx: ShutdownFxConfig {
                    animation: "systemd_linux".to_string(),
                    systemd_distro: "Arch Linux".to_string(),
                    duration_seconds: 3.5,
                    intensity: 1.0,
                    play_sound: false,
                    ..Default::default()
                },
                taskbar: TaskbarConfig {
                    enabled: true,
                    style: "solid".to_string(),
                    dynamic_on_maximize: true,
                    maximized_style: "solid".to_string(),
                    color: "#0f111a".to_string(),
                    opacity: 235,
                    floating_dock: false,
                    alignment: "left".to_string(),
                    size: "small".to_string(),
                    hide_search: true,
                    hide_task_view: true,
                    hide_widgets: true,
                    ..Default::default()
                },
                top_bar: TopBarConfig {
                    enabled: true,
                    style: "full_bar".to_string(),
                    position: "top".to_string(),
                    height: 30,
                    opacity: 235,
                    ..Default::default()
                },
                linux_details: LinuxDetailsConfig {
                    rofi_enabled: true,
                    hyprland_borders_enabled: true,
                    border_color: "#1793d1".to_string(),
                    inactive_border_color: "#1f2937".to_string(),
                    window_corners: "round_small".to_string(),
                    tiling_enabled: true,
                    tiling_gap: 8,
                    winuxfetch_enabled: true,
                    winuxfetch_position: "bottom_right".to_string(),
                    winuxfetch_opacity: 215,
                    winuxfetch_logo_style: "arch".to_string(),
                    ..Default::default()
                },
                widgets: DesktopWidgetsConfig::default(),
                system: SystemConfig {
                    accent_color: "#1793d1".to_string(),
                    ..Default::default()
                },
            },
        },
        PresetMeta {
            key: "retro_crt",
            name: "Retro CRT Cyber",
            subtitle: "TV de tubo al apagar, verde fósforo y HUD retro",
            colors: ["#22c55e", "#ef4444", "#090d12"],
            config: WinuxConfig {
                active_preset: "retro_crt".to_string(),
                shutdown_fx: ShutdownFxConfig {
                    animation: "crt_tv".to_string(),
                    duration_seconds: 2.4,
                    intensity: 1.3,
                    play_sound: true,
                    ..Default::default()
                },
                taskbar: TaskbarConfig {
                    enabled: true,
                    style: "blur".to_string(),
                    dynamic_on_maximize: true,
                    maximized_style: "solid".to_string(),
                    color: "#091310".to_string(),
                    opacity: 190,
                    floating_dock: true,
                    dock_margin_percent: 10,
                    dock_corner_radius: 12,
                    alignment: "center".to_string(),
                    hide_widgets: true,
                    ..Default::default()
                },
                top_bar: TopBarConfig {
                    enabled: true,
                    style: "floating_pill".to_string(),
                    position: "top".to_string(),
                    height: 32,
                    opacity: 220,
                    ..Default::default()
                },
                linux_details: LinuxDetailsConfig {
                    rofi_enabled: true,
                    hyprland_borders_enabled: true,
                    border_color: "#22c55e".to_string(),
                    inactive_border_color: "#183024".to_string(),
                    window_corners: "round_small".to_string(),
                    winuxfetch_enabled: true,
                    winuxfetch_position: "top_right".to_string(),
                    winuxfetch_opacity: 215,
                    ..Default::default()
                },
                widgets: DesktopWidgetsConfig::default(),
                system: SystemConfig {
                    accent_color: "#22c55e".to_string(),
                    ..Default::default()
                },
            },
        },
        PresetMeta {
            key: "minimal_studio",
            name: "Estudio Minimalista",
            subtitle: "Iris óptico minimalista, dock flotante limpio y bordes definidos",
            colors: ["#f8fafc", "#0a84ff", "#111318"],
            config: WinuxConfig {
                active_preset: "minimal_studio".to_string(),
                shutdown_fx: ShutdownFxConfig {
                    animation: "minimal_iris".to_string(),
                    duration_seconds: 2.6,
                    intensity: 1.0,
                    play_sound: true,
                    render_mode: "gpu".to_string(),
                    ..Default::default()
                },
                taskbar: TaskbarConfig {
                    enabled: true,
                    style: "acrylic".to_string(),
                    dynamic_on_maximize: true,
                    maximized_style: "solid".to_string(),
                    color: "#111318".to_string(),
                    opacity: 190,
                    floating_dock: true,
                    dock_margin_percent: 14,
                    dock_corner_radius: 18,
                    alignment: "center".to_string(),
                    hide_search: true,
                    hide_task_view: true,
                    hide_widgets: true,
                    ..Default::default()
                },
                top_bar: TopBarConfig {
                    enabled: true,
                    style: "floating_pill".to_string(),
                    position: "top".to_string(),
                    height: 32,
                    opacity: 215,
                    corner_radius: 16,
                    ..Default::default()
                },
                linux_details: LinuxDetailsConfig {
                    rofi_enabled: true,
                    hyprland_borders_enabled: true,
                    border_color: "#0a84ff".to_string(),
                    inactive_border_color: "#272c38".to_string(),
                    window_corners: "round".to_string(),
                    winuxfetch_enabled: false,
                    winuxfetch_logo_style: "minimal".to_string(),
                    ..Default::default()
                },
                widgets: DesktopWidgetsConfig::default(),
                system: SystemConfig {
                    accent_color: "#0a84ff".to_string(),
                    ..Default::default()
                },
            },
        },
        PresetMeta {
            key: "retro_arcade_80s",
            name: "Retro Arcade Vector",
            subtitle: "Horizonte vectorial 80s, osciloscopio HUD y bordes cian",
            colors: ["#22d3ee", "#f472b6", "#0b0d19"],
            config: WinuxConfig {
                active_preset: "retro_arcade_80s".to_string(),
                shutdown_fx: ShutdownFxConfig {
                    animation: "retro_arcade".to_string(),
                    duration_seconds: 3.0,
                    intensity: 1.25,
                    play_sound: true,
                    render_mode: "gpu".to_string(),
                    ..Default::default()
                },
                taskbar: TaskbarConfig {
                    enabled: true,
                    style: "blur".to_string(),
                    dynamic_on_maximize: true,
                    maximized_style: "solid".to_string(),
                    color: "#0b0d19".to_string(),
                    opacity: 195,
                    floating_dock: true,
                    dock_margin_percent: 12,
                    dock_corner_radius: 16,
                    alignment: "center".to_string(),
                    hide_widgets: true,
                    ..Default::default()
                },
                top_bar: TopBarConfig {
                    enabled: true,
                    style: "islands".to_string(),
                    position: "top".to_string(),
                    height: 34,
                    opacity: 220,
                    corner_radius: 16,
                    ..Default::default()
                },
                linux_details: LinuxDetailsConfig {
                    rofi_enabled: true,
                    hyprland_borders_enabled: true,
                    border_color: "#22d3ee".to_string(),
                    inactive_border_color: "#1e293b".to_string(),
                    window_corners: "round".to_string(),
                    winuxfetch_enabled: true,
                    winuxfetch_position: "top_right".to_string(),
                    winuxfetch_opacity: 215,
                    winuxfetch_logo_style: "winux".to_string(),
                    ..Default::default()
                },
                widgets: DesktopWidgetsConfig::default(),
                system: SystemConfig {
                    accent_color: "#22d3ee".to_string(),
                    ..Default::default()
                },
            },
        },
    ]
}

pub fn cached_presets() -> &'static [PresetMeta] {
    static CACHE: std::sync::OnceLock<Vec<PresetMeta>> = std::sync::OnceLock::new();
    CACHE.get_or_init(all_presets).as_slice()
}

pub fn presets_map() -> HashMap<&'static str, PresetMeta> {
    all_presets().into_iter().map(|p| (p.key, p)).collect()
}

pub fn get_preset_config(preset_key: &str) -> Result<WinuxConfig, String> {
    all_presets()
        .into_iter()
        .find(|p| p.key == preset_key)
        .map(|p| p.config)
        .ok_or_else(|| format!("Perfil desconocido: {preset_key}"))
}
