use crate::config::TaskbarConfig;
use crate::platform::{
    AppEntry, HyprlandStyleOptions, MonitorRect, PicomStyleOptions, PlatformBackend, PowerAction,
};
use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;

#[derive(Debug, Default, Clone)]
pub struct SimulatedState {
    pub last_taskbar_config: Option<TaskbarConfig>,
    pub last_has_maximized: bool,
    pub registry_keys_applied: Vec<String>,
    pub borders_enabled: bool,
    pub border_active_color: String,
    pub border_inactive_color: String,
    pub window_corners: String,
    pub hide_inactive_border: bool,
    pub hyprland_exclude_maximized: bool,
    pub titlebar_enabled: bool,
    pub titlebar_color: String,
    pub picom_enabled: bool,
    pub inactive_opacity_percent: i32,
    pub active_opacity_percent: i32,
    pub picom_exclude_maximized: bool,
    pub last_tiled_direction: String,
    pub last_tile_outer_gap: i32,
    pub last_tile_bar_edge: String,
    pub last_adapted_workarea: Option<(String, i32)>,
    pub power_actions: Vec<PowerAction>,
    pub startup_enabled: bool,
    pub startup_command: String,
    pub registered_appbars: HashMap<isize, (String, i32)>,
    pub pinned_window_rects: Vec<(isize, crate::platform::win32_types::WinRect)>,
    pub launched_targets: Vec<String>,
    pub restored_taskbar_count: usize,
    pub restored_effects_count: usize,
    pub stripped_chrome_hwnds: Vec<isize>,
    pub desktop_shell_state: crate::platform::win32_types::DesktopShellState,
    pub window_visibility_log: Vec<(isize, bool)>,
    pub topmost_enforced_hwnds: Vec<isize>,
    pub raised_hwnds: Vec<isize>,
}

/// Thread-safe simulated backend for Linux, automated tests, and `--simulate`.
pub struct SimulatedBackend {
    pub state: Mutex<SimulatedState>,
}

impl SimulatedBackend {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(SimulatedState {
                window_corners: "default".to_string(),
                inactive_opacity_percent: 100,
                active_opacity_percent: 100,
                ..Default::default()
            }),
        }
    }

    pub fn snapshot(&self) -> SimulatedState {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn set_desktop_shell_state(
        &self,
        shell_state: crate::platform::win32_types::DesktopShellState,
    ) {
        if let Ok(mut s) = self.state.lock() {
            s.desktop_shell_state = shell_state;
        }
    }
}

impl Default for SimulatedBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformBackend for SimulatedBackend {
    fn is_windows(&self) -> bool {
        false
    }

    fn platform_summary(&self) -> &'static str {
        "Modo Simulado (GPU/CPU)"
    }

    fn apply_taskbar_style(&self, config: &TaskbarConfig, has_maximized_window: bool) {
        if let Ok(mut s) = self.state.lock() {
            s.last_taskbar_config = Some(config.clone());
            s.last_has_maximized = has_maximized_window;
        }
    }

    fn apply_taskbar_registry(&self, _config: &TaskbarConfig) -> Vec<String> {
        let keys = vec![
            "TaskbarAl",
            "TaskbarSi",
            "ShowTaskViewButton",
            "TaskbarDa",
            "ShowSecondsInSystemClock",
            "SearchboxTaskbarMode",
        ]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
        if let Ok(mut s) = self.state.lock() {
            s.registry_keys_applied = keys.clone();
        }
        keys
    }

    fn restore_taskbar(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.last_taskbar_config = None;
            s.restored_taskbar_count += 1;
        }
    }

    fn restart_explorer(&self) -> bool {
        log::info!("[Simulado] Reiniciando explorer.exe");
        true
    }

    fn has_maximized_window(&self) -> bool {
        false
    }

    fn get_active_window_info(&self) -> (isize, String) {
        (1, "Winux — Centro de Control".to_string())
    }

    fn apply_hyprland_borders(
        &self,
        enabled: bool,
        active_color: &str,
        inactive_color: &str,
        corners: &str,
    ) {
        self.apply_hyprland_style(&HyprlandStyleOptions {
            enabled,
            active_color,
            inactive_color,
            corners,
            hide_inactive_border: false,
            exclude_maximized: false,
            titlebar_enabled: false,
            titlebar_color: "#101420",
        });
    }

    fn apply_hyprland_style(&self, opts: &HyprlandStyleOptions<'_>) {
        if let Ok(mut s) = self.state.lock() {
            s.borders_enabled = opts.enabled;
            s.border_active_color = opts.active_color.to_string();
            s.border_inactive_color = opts.inactive_color.to_string();
            s.window_corners = opts.corners.to_string();
            s.hide_inactive_border = opts.hide_inactive_border;
            s.hyprland_exclude_maximized = opts.exclude_maximized;
            s.titlebar_enabled = opts.titlebar_enabled;
            s.titlebar_color = opts.titlebar_color.to_string();
        }
    }

    fn apply_picom_opacity(&self, enabled: bool, inactive_opacity_percent: i32) {
        self.apply_picom_style(&PicomStyleOptions {
            enabled,
            inactive_opacity_percent,
            active_opacity_percent: 100,
            exclude_maximized: true,
        });
    }

    fn apply_picom_style(&self, opts: &PicomStyleOptions) {
        if let Ok(mut s) = self.state.lock() {
            s.picom_enabled = opts.enabled;
            s.inactive_opacity_percent = opts.inactive_opacity_percent;
            s.active_opacity_percent = opts.active_opacity_percent;
            s.picom_exclude_maximized = opts.exclude_maximized;
        }
    }

    fn restore_window_effects(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.borders_enabled = false;
            s.picom_enabled = false;
            s.titlebar_enabled = false;
            s.restored_effects_count += 1;
        }
    }

    fn tile_foreground_window(&self, direction: &str, gap: i32, top_bar_height: i32) -> bool {
        self.tile_foreground_window_ex(direction, gap, gap, "top", top_bar_height)
    }

    fn tile_foreground_window_ex(
        &self,
        direction: &str,
        inner_gap: i32,
        outer_gap: i32,
        bar_edge: &str,
        bar_inset: i32,
    ) -> bool {
        if let Ok(mut s) = self.state.lock() {
            s.last_tiled_direction = direction.to_string();
            s.last_tile_outer_gap = outer_gap;
            s.last_tile_bar_edge = bar_edge.to_string();
        }
        log::info!(
            "[Simulado] Tiling ventana {direction} (inner={inner_gap}, outer={outer_gap}, edge={bar_edge}, inset={bar_inset})"
        );
        true
    }

    fn adapt_windows_to_workarea(&self, edge: &str, reserved_px: i32) {
        if let Ok(mut s) = self.state.lock() {
            s.last_adapted_workarea = Some((edge.to_string(), reserved_px));
        }
    }

    fn execute_power_action(&self, action: PowerAction) -> bool {
        if let Ok(mut s) = self.state.lock() {
            s.power_actions.push(action);
        }
        log::info!("[Simulado] Acción de energía: {} (sin efecto real)", action.as_str());
        true
    }

    fn set_startup_enabled(&self, enabled: bool, command: &str) -> bool {
        if let Ok(mut s) = self.state.lock() {
            s.startup_enabled = enabled;
            s.startup_command = command.to_string();
        }
        true
    }

    fn create_desktop_power_shortcut(&self, shortcut_name: &str) -> (bool, String) {
        (
            true,
            format!("Simulado: acceso directo '{shortcut_name}.lnk' listo (solo se crea en Windows)."),
        )
    }

    fn list_installed_apps(&self) -> Vec<AppEntry> {
        vec![
            AppEntry::new("Windows Terminal", "wt.exe", "Terminal", "term"),
            AppEntry::new("Explorador de archivos", "explorer.exe", "Sistema", "folder"),
            AppEntry::new("Visual Studio Code", "code", "Desarrollo", "code"),
            AppEntry::new("Navegador Web", "firefox", "Internet", "web"),
            AppEntry::new("Calculadora", "calc.exe", "Sistema", "calc"),
            AppEntry::new("Bloc de notas", "notepad.exe", "Sistema", "edit"),
            AppEntry::new("Administrador de tareas", "taskmgr.exe", "Sistema", "cpu"),
            AppEntry::new("Configuración", "ms-settings:", "Sistema", "settings"),
            AppEntry::new("Discord", "discord", "Social", "chat"),
            AppEntry::new("Spotify", "spotify", "Multimedia", "music"),
            AppEntry::new("Steam", "steam", "Juegos", "game"),
            AppEntry::new("OBS Studio", "obs", "Multimedia", "video"),
            AppEntry::new("PowerShell", "powershell.exe", "Terminal", "term"),
            AppEntry::new("Git Bash", "git-bash", "Desarrollo", "term"),
        ]
    }

    fn launch_app(&self, target: &str) -> bool {
        if let Ok(mut s) = self.state.lock() {
            s.launched_targets.push(target.to_string());
        }
        if target.starts_with("http://") || target.starts_with("https://") {
            log::info!("[Simulado] Abriendo URL: {target}");
            return true;
        }
        if !target.is_empty() && Command::new(target).spawn().is_ok() {
            return true;
        }
        log::info!("[Simulado] Lanzando app: {target}");
        true
    }

    fn register_appbar(&self, hwnd: isize, edge: &str, height: i32) -> bool {
        if let Ok(mut s) = self.state.lock() {
            s.registered_appbars
                .insert(hwnd, (edge.to_string(), height));
        }
        true
    }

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
        Some(crate::platform::win32_types::clamp_appbar_rect_after_query(
            crate::platform::win32_types::WinRect {
                left: primary.x,
                top: primary.y,
                right: primary.x + primary.width,
                bottom: primary.y + primary.height,
            },
            edge,
            height,
        ))
    }

    fn pin_window_rect(&self, hwnd: isize, rect: crate::platform::win32_types::WinRect) -> bool {
        if let Ok(mut s) = self.state.lock() {
            s.pinned_window_rects.push((hwnd, rect));
        }
        true
    }

    fn unregister_appbar(&self, hwnd: isize) -> bool {
        if let Ok(mut s) = self.state.lock() {
            return s.registered_appbars.remove(&hwnd).is_some();
        }
        false
    }

    fn get_monitors(&self) -> Vec<MonitorRect> {
        vec![MonitorRect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
            is_primary: true,
        }]
    }

    fn get_cursor_pos(&self) -> Option<(i32, i32)> {
        Some((640, 360))
    }

    fn find_window_by_title(&self, _title: &str) -> Option<isize> {
        None
    }

    fn strip_frameless_window_chrome(&self, hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        if let Ok(mut s) = self.state.lock()
            && !s.stripped_chrome_hwnds.contains(&hwnd)
        {
            s.stripped_chrome_hwnds.push(hwnd);
        }
        true
    }

    fn query_desktop_shell_state(&self) -> crate::platform::win32_types::DesktopShellState {
        self.state
            .lock()
            .map(|s| s.desktop_shell_state)
            .unwrap_or_default()
    }

    fn set_window_visible(&self, hwnd: isize, visible: bool) -> bool {
        if hwnd == 0 {
            return false;
        }
        if let Ok(mut s) = self.state.lock() {
            s.window_visibility_log.push((hwnd, visible));
        }
        true
    }

    fn ensure_window_topmost(&self, hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        if let Ok(mut s) = self.state.lock() {
            s.topmost_enforced_hwnds.push(hwnd);
        }
        true
    }

    fn raise_window_non_activating(&self, hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        if let Ok(mut s) = self.state.lock() {
            s.raised_hwnds.push(hwnd);
        }
        true
    }

    fn capture_primary_screen_rgba(&self) -> Option<(u32, u32, Vec<u8>)> {
        None
    }
}
