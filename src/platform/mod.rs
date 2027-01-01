pub mod simulated_backend;
pub mod win32_types;

#[cfg(target_os = "windows")]
pub mod windows_backend;

use crate::config::TaskbarConfig;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerAction {
    Shutdown,
    Restart,
    Sleep,
    Lock,
    Logout,
    Preview,
}

impl PowerAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            PowerAction::Shutdown => "shutdown",
            PowerAction::Restart => "restart",
            PowerAction::Sleep => "sleep",
            PowerAction::Lock => "lock",
            PowerAction::Logout => "logout",
            PowerAction::Preview => "preview",
        }
    }

    pub fn spanish_label(&self) -> &'static str {
        match self {
            PowerAction::Shutdown => "Apagar sistema",
            PowerAction::Restart => "Reiniciar sistema",
            PowerAction::Sleep => "Suspender equipo",
            PowerAction::Lock => "Bloquear sesión",
            PowerAction::Logout => "Cerrar sesión",
            PowerAction::Preview => "Vista previa",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    pub target: String,
    pub category: String,
    pub icon_hint: String,
}

impl AppEntry {
    pub fn new(name: &str, target: &str, category: &str, icon_hint: &str) -> Self {
        Self {
            name: name.to_string(),
            target: target.to_string(),
            category: category.to_string(),
            icon_hint: icon_hint.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HyprlandStyleOptions<'a> {
    pub enabled: bool,
    pub active_color: &'a str,
    pub inactive_color: &'a str,
    pub corners: &'a str,
    pub hide_inactive_border: bool,
    pub exclude_maximized: bool,
    pub titlebar_enabled: bool,
    pub titlebar_color: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicomStyleOptions {
    pub enabled: bool,
    pub inactive_opacity_percent: i32,
    pub active_opacity_percent: i32,
    pub exclude_maximized: bool,
}

pub trait PlatformBackend: Send + Sync {
    fn is_windows(&self) -> bool;
    fn platform_summary(&self) -> &'static str;

    fn apply_taskbar_style(&self, config: &TaskbarConfig, has_maximized_window: bool);
    fn apply_taskbar_registry(&self, config: &TaskbarConfig) -> Vec<String>;
    fn restore_taskbar(&self);
    fn restart_explorer(&self) -> bool;

    fn has_maximized_window(&self) -> bool;
    fn get_active_window_info(&self) -> (isize, String);

    fn apply_hyprland_borders(
        &self,
        enabled: bool,
        active_color: &str,
        inactive_color: &str,
        corners: &str,
    );
    fn apply_hyprland_style(&self, opts: &HyprlandStyleOptions<'_>) {
        self.apply_hyprland_borders(
            opts.enabled,
            opts.active_color,
            opts.inactive_color,
            opts.corners,
        );
    }

    fn apply_picom_opacity(&self, enabled: bool, inactive_opacity_percent: i32);
    fn apply_picom_style(&self, opts: &PicomStyleOptions) {
        self.apply_picom_opacity(opts.enabled, opts.inactive_opacity_percent);
    }

    fn restore_window_effects(&self);

    fn tile_foreground_window(&self, direction: &str, gap: i32, top_bar_height: i32) -> bool;
    fn tile_foreground_window_ex(
        &self,
        direction: &str,
        inner_gap: i32,
        _outer_gap: i32,
        _bar_edge: &str,
        bar_inset: i32,
    ) -> bool {
        self.tile_foreground_window(direction, inner_gap, bar_inset)
    }

    fn adapt_windows_to_workarea(&self, _edge: &str, _reserved_px: i32) {}
    fn is_window_valid(&self, hwnd: isize) -> bool {
        hwnd != 0
    }

    fn execute_power_action(&self, action: PowerAction) -> bool;

    fn set_startup_enabled(&self, enabled: bool, command: &str) -> bool;
    fn create_desktop_power_shortcut(&self, shortcut_name: &str) -> (bool, String);

    fn list_installed_apps(&self) -> Vec<AppEntry>;
    fn launch_app(&self, target: &str) -> bool;

    fn register_appbar(&self, hwnd: isize, edge: &str, height: i32) -> bool;
    fn register_appbar_ex(
        &self,
        hwnd: isize,
        edge: &str,
        height: i32,
    ) -> Option<crate::platform::win32_types::WinRect> {
        if !self.register_appbar(hwnd, edge, height) {
            return None;
        }
        let primary = self.get_monitors().into_iter().find(|m| m.is_primary)?;
        let queried = crate::platform::win32_types::WinRect {
            left: primary.x,
            top: primary.y,
            right: primary.x + primary.width,
            bottom: primary.y + primary.height,
        };
        Some(crate::platform::win32_types::clamp_appbar_rect_after_query(
            queried,
            edge,
            height,
        ))
    }
    fn pin_window_rect(&self, _hwnd: isize, _rect: crate::platform::win32_types::WinRect) -> bool {
        false
    }
    fn unregister_appbar(&self, hwnd: isize) -> bool;

    fn get_monitors(&self) -> Vec<MonitorRect>;
    fn get_cursor_pos(&self) -> Option<(i32, i32)>;
    fn find_window_by_title(&self, title: &str) -> Option<isize>;
    fn find_own_window_by_title(&self, title: &str) -> Option<isize> {
        self.find_window_by_title(title)
    }
    fn strip_frameless_window_chrome(&self, _hwnd: isize) -> bool {
        false
    }
    fn query_desktop_shell_state(&self) -> crate::platform::win32_types::DesktopShellState {
        crate::platform::win32_types::DesktopShellState::default()
    }
    fn set_window_visible(&self, _hwnd: isize, _visible: bool) -> bool {
        false
    }
    fn ensure_window_topmost(&self, _hwnd: isize) -> bool {
        false
    }
    fn raise_window_non_activating(&self, _hwnd: isize) -> bool {
        false
    }
    fn is_window_minimized(&self, _hwnd: isize) -> bool {
        false
    }
    fn capture_primary_screen_rgba(&self) -> Option<(u32, u32, Vec<u8>)>;
}

pub fn create_backend(force_simulate: bool) -> Arc<dyn PlatformBackend> {
    if force_simulate {
        return Arc::new(simulated_backend::SimulatedBackend::new());
    }
    #[cfg(target_os = "windows")]
    {
        Arc::new(windows_backend::WindowsBackend::new(None))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Arc::new(simulated_backend::SimulatedBackend::new())
    }
}
