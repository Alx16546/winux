use crate::config::{
    export_profile, get_preset_config, import_profile, load_config, save_config, WinuxConfig,
};
use crate::core::hotkeys::{parse_hotkey, GlobalHotkeyService, HotkeyConfig, HotkeyEvent};
use crate::core::single_instance::{
    SingleInstanceGuard, SingleInstanceListener, SingleInstanceSignal,
};
use crate::core::system_stats::SystemStatsService;
use crate::core::updater::{
    build_startup_command, check_github_update, install_windows_update, is_trusted_github_url,
    InstallOutcome, ReleaseInfo, UpdateStatus, CURRENT_DISPLAY_VERSION,
};
use crate::effects::shader::init_gpu_pipeline;
use crate::platform::win32_types::{
    compute_appbar_reserved_height, compute_top_bar_rect_in_appbar, DesktopShellState, WinRect,
};
use crate::platform::{HyprlandStyleOptions, PicomStyleOptions, PlatformBackend, PowerAction};
use crate::ui::control_center::ControlCenterUi;
use crate::ui::desktop_clock::{
    show_desktop_clock, DesktopClockRuntimeState, DESKTOP_CLOCK_TITLE,
};
use crate::ui::desktop_widgets::{show_desktop_widgets, DesktopWidgetsRuntimeState};
use crate::ui::power_menu::{show_power_menu, PowerMenuState};
use crate::ui::rofi_launcher::{show_rofi, RofiState};
use crate::ui::shutdown_overlay::{show_shutdown_overlay, OverlayOutcome, ShutdownOverlayState};
use crate::ui::theme::{apply_winux_fonts, apply_winux_theme_for_theme, FontStyle, ThemeMode};
use crate::ui::top_bar::{show_top_bar, TopBarRuntimeState};
use crate::ui::winuxfetch::{
    is_winuxfetch_merged_with_topbar, show_winuxfetch, WinuxFetchRuntimeState, WINUXFETCH_TITLE,
};
use eframe::egui::{self, ViewportCommand};
use eframe::egui_wgpu;
use eframe::wgpu;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum LaunchMode {
    Normal { minimized: bool, autostart: bool },
    Preview { animation: String },
    PowerMenu,
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    Hotkey(HotkeyEvent),
    ShowControlCenter,
    OpenPowerMenu,
    PreviewAnimation(String),
    ToggleRofi,
    ToggleTopBar,
    RestoreTaskbar,
    CheckUpdates,
    UpdateCheckResult {
        status: UpdateStatus,
        manual: bool,
    },
    InstallUpdateProgress {
        version: String,
        stage: String,
    },
    UpdateInstallFallback {
        info: ReleaseInfo,
        extracted_dir: String,
    },
    UpdateInstallError {
        info: ReleaseInfo,
        error: String,
    },
    UpdateReadyToRestart,
    Quit,
}

struct EnforcerShared {
    cfg: WinuxConfig,
    ppp: f32,
    pinned_topbar: Option<(isize, WinRect)>,
    topbar_hwnd: Option<isize>,
    control_center_open: bool,
    desktop_shell: DesktopShellState,
    config_gen: u64,
    active_title: String,
    stop: bool,
}

fn any_window_transform_active(cfg: &WinuxConfig) -> bool {
    cfg.taskbar.enabled
        || cfg.linux_details.hyprland_borders_enabled
        || cfg.linux_details.picom_opacity_enabled
        || cfg.top_bar.enabled
        || cfg.linux_details.winuxfetch_enabled
}

struct EnforcementWorker {
    ctrl: Arc<(Mutex<EnforcerShared>, Condvar)>,
    handle: Option<JoinHandle<()>>,
}

impl EnforcementWorker {
    fn start(
        backend: Arc<dyn PlatformBackend>,
        initial_cfg: WinuxConfig,
        egui_ctx: egui::Context,
    ) -> Self {
        let ctrl = Arc::new((
            Mutex::new(EnforcerShared {
                cfg: initial_cfg,
                ppp: 1.0,
                pinned_topbar: None,
                topbar_hwnd: None,
                control_center_open: false,
                desktop_shell: DesktopShellState::default(),
                config_gen: 1,
                active_title: "Escritorio".to_string(),
                stop: false,
            }),
            Condvar::new(),
        ));
        let ctrl_bg = Arc::clone(&ctrl);

        let handle = thread::Builder::new()
            .name("winux-win32-enforcer".to_string())
            .spawn(move || {
                let mut local_gen: u64 = 0;
                let mut local_cfg: Option<WinuxConfig> = None;
                let mut taskbar_restored = false;
                let mut borders_restored = false;
                let mut picom_restored = false;
                let mut last_reported_shell = DesktopShellState::default();

                let (lock, cvar) = &*ctrl_bg;
                loop {
                    let (stop, updated_cfg, ppp_now, pinned_now, topbar_hwnd_now, cc_open_now) = {
                        let Ok(mut guard) = lock.lock() else {
                            return;
                        };
                        if guard.stop {
                            return;
                        }
                        if guard.config_gen != local_gen {
                            local_gen = guard.config_gen;
                            (
                                false,
                                Some(guard.cfg.clone()),
                                guard.ppp,
                                guard.pinned_topbar,
                                guard.topbar_hwnd,
                                guard.control_center_open,
                            )
                        } else {
                            let all_idle = local_cfg
                                .as_ref()
                                .is_some_and(|c| !any_window_transform_active(c))
                                && taskbar_restored
                                && borders_restored
                                && picom_restored;
                            if all_idle {
                                guard = match cvar.wait(guard) {
                                    Ok(g) => g,
                                    Err(_) => return,
                                };
                            } else {
                                let poll_ms = if local_cfg.as_ref().is_some_and(|c| {
                                    c.top_bar.enabled || c.linux_details.winuxfetch_enabled
                                }) {
                                    180
                                } else {
                                    350
                                };
                                let (g, _) = match cvar
                                    .wait_timeout(guard, Duration::from_millis(poll_ms))
                                {
                                    Ok(res) => res,
                                    Err(_) => return,
                                };
                                guard = g;
                            }
                            if guard.stop {
                                return;
                            }
                            if guard.config_gen != local_gen {
                                local_gen = guard.config_gen;
                                (
                                    false,
                                    Some(guard.cfg.clone()),
                                    guard.ppp,
                                    guard.pinned_topbar,
                                    guard.topbar_hwnd,
                                    guard.control_center_open,
                                )
                            } else {
                                (
                                    false,
                                    None,
                                    guard.ppp,
                                    guard.pinned_topbar,
                                    guard.topbar_hwnd,
                                    guard.control_center_open,
                                )
                            }
                        }
                    };

                    if stop {
                        return;
                    }
                    let local_ppp = ppp_now.max(1.0);
                    if let Some(new_cfg) = updated_cfg {
                        local_cfg = Some(new_cfg);
                        taskbar_restored = false;
                        borders_restored = false;
                        picom_restored = false;
                    }

                    if let Some(cfg) = local_cfg.as_ref() {
                        if cfg.taskbar.enabled {
                            let is_max = if cfg.taskbar.dynamic_on_maximize {
                                backend.has_maximized_window()
                            } else {
                                false
                            };
                            backend.apply_taskbar_style(&cfg.taskbar, is_max);
                            taskbar_restored = false;
                        } else if !taskbar_restored {
                            backend.apply_taskbar_style(&cfg.taskbar, false);
                            taskbar_restored = true;
                        }

                        let ld = &cfg.linux_details;
                        let hypr_opts = HyprlandStyleOptions {
                            enabled: ld.hyprland_borders_enabled,
                            active_color: &ld.border_color,
                            inactive_color: &ld.inactive_border_color,
                            corners: &ld.window_corners,
                            hide_inactive_border: ld.hyprland_hide_inactive_border,
                            exclude_maximized: ld.hyprland_exclude_maximized,
                            titlebar_enabled: ld.hyprland_titlebar_enabled,
                            titlebar_color: &ld.hyprland_titlebar_color,
                        };
                        if ld.hyprland_borders_enabled {
                            backend.apply_hyprland_style(&hypr_opts);
                            borders_restored = false;
                        } else if !borders_restored {
                            backend.apply_hyprland_style(&hypr_opts);
                            borders_restored = true;
                        }

                        let picom_opts = PicomStyleOptions {
                            enabled: ld.picom_opacity_enabled,
                            inactive_opacity_percent: ld.inactive_window_opacity,
                            active_opacity_percent: ld.active_window_opacity,
                            exclude_maximized: ld.picom_exclude_maximized,
                        };
                        if ld.picom_opacity_enabled {
                            backend.apply_picom_style(&picom_opts);
                            picom_restored = false;
                        } else if !picom_restored {
                            backend.apply_picom_style(&picom_opts);
                            picom_restored = true;
                        }

                        if cfg.top_bar.enabled || ld.winuxfetch_enabled {
                            let raw_shell = backend.query_desktop_shell_state();
                            let effective_shell = DesktopShellState {
                                is_desktop_empty: raw_shell.is_desktop_empty && !cc_open_now,
                                has_fullscreen_app: raw_shell.has_fullscreen_app,
                            };
                            if effective_shell != last_reported_shell {
                                last_reported_shell = effective_shell;
                                if let Ok(mut guard) = lock.lock() {
                                    guard.desktop_shell = effective_shell;
                                }
                                egui_ctx.request_repaint();
                            }

                            if cfg.top_bar.enabled {
                                let hide_for_fs = cfg.top_bar.hide_on_fullscreen
                                    && effective_shell.has_fullscreen_app;
                                let bar_hwnd = pinned_now.map(|(h, _)| h).or(topbar_hwnd_now);

                                if hide_for_fs {
                                    if let Some(hwnd) = bar_hwnd {
                                        backend.set_window_visible(hwnd, false);
                                    }
                                } else {
                                    // Keep Linux Bar ALWAYS visible and pinned topmost whenever no
                                    // fullscreen application is active.
                                    if let Some((hwnd, rect)) = pinned_now {
                                        backend.pin_window_rect(hwnd, rect);
                                    } else if let Some(hwnd) = bar_hwnd {
                                        backend.ensure_window_topmost(hwnd);
                                    }
                                    if cfg.top_bar.reserve_screen_space
                                        && cfg.top_bar.adapt_open_windows
                                    {
                                        let reserved = compute_appbar_reserved_height(
                                            &cfg.top_bar,
                                            local_ppp,
                                        );
                                        backend.adapt_windows_to_workarea(
                                            &cfg.top_bar.position,
                                            reserved,
                                        );
                                    }
                                }

                                let next_title = if effective_shell.is_desktop_empty {
                                    "Escritorio".to_string()
                                } else {
                                    let (_h, title) = backend.get_active_window_info();
                                    if title.trim().is_empty() {
                                        "Escritorio".to_string()
                                    } else {
                                        title
                                    }
                                };
                                if let Ok(mut guard) = lock.lock()
                                    && guard.active_title != next_title
                                {
                                    guard.active_title = next_title;
                                }
                            }
                        }
                    }
                }
            })
            .ok();

        Self { ctrl, handle }
    }

    fn update_config(&self, cfg: &WinuxConfig) {
        let (lock, cvar) = &*self.ctrl;
        if let Ok(mut g) = lock.lock() {
            g.cfg = cfg.clone();
            g.config_gen = g.config_gen.wrapping_add(1);
            cvar.notify_all();
        }
    }

    fn update_ppp(&self, ppp: f32) {
        let safe = ppp.max(1.0);
        let (lock, _cvar) = &*self.ctrl;
        if let Ok(mut g) = lock.lock()
            && (g.ppp - safe).abs() > 0.01
        {
            g.ppp = safe;
        }
    }

    fn set_pinned_topbar(&self, pinned: Option<(isize, WinRect)>) {
        let (lock, _cvar) = &*self.ctrl;
        if let Ok(mut g) = lock.lock() {
            g.pinned_topbar = pinned;
            if let Some((h, _)) = pinned {
                g.topbar_hwnd = Some(h);
            }
        }
    }

    fn set_topbar_hwnd(&self, hwnd: Option<isize>) {
        let (lock, _cvar) = &*self.ctrl;
        if let Ok(mut g) = lock.lock()
            && g.topbar_hwnd != hwnd
        {
            g.topbar_hwnd = hwnd;
        }
    }

    fn set_control_center_open(&self, open: bool) {
        let (lock, _cvar) = &*self.ctrl;
        if let Ok(mut g) = lock.lock()
            && g.control_center_open != open
        {
            g.control_center_open = open;
        }
    }

    fn desktop_shell(&self) -> DesktopShellState {
        self.ctrl
            .0
            .lock()
            .map(|g| g.desktop_shell)
            .unwrap_or_default()
    }

    fn active_title(&self) -> String {
        self.ctrl
            .0
            .lock()
            .map(|g| g.active_title.clone())
            .unwrap_or_else(|_| "Escritorio".to_string())
    }
}

impl Drop for EnforcementWorker {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.ctrl;
        if let Ok(mut g) = lock.lock() {
            g.stop = true;
            cvar.notify_all();
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

pub const CONTROL_CENTER_TITLE: &str = "Winux alpha 2.6.0 — Centro de Control";

#[cfg(target_os = "windows")]
fn apply_titlebar_theme_if_windows(backend: &dyn PlatformBackend, is_dark: bool) {
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    if let Some(hwnd) = backend.find_own_window_by_title(CONTROL_CENTER_TITLE) {
        let dark: u32 = u32::from(is_dark);
        // COLORREF (0x00BBGGRR) matching BG_ROOT: #101217 (dark) / #f5f6f8 (light).
        let caption_color: u32 = if is_dark { 0x0017_1210 } else { 0x00F8_F6F5 };
        let corner_pref: u32 = crate::platform::win32_types::DWMWCP_ROUND;
        unsafe {
            windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                hwnd as windows_sys::Win32::Foundation::HWND,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark as *const u32).cast::<std::ffi::c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                hwnd as windows_sys::Win32::Foundation::HWND,
                crate::platform::win32_types::DWMWA_CAPTION_COLOR,
                (&caption_color as *const u32).cast::<std::ffi::c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                hwnd as windows_sys::Win32::Foundation::HWND,
                crate::platform::win32_types::DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner_pref as *const u32).cast::<std::ffi::c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_titlebar_theme_if_windows(_backend: &dyn PlatformBackend, _is_dark: bool) {}

#[cfg(target_os = "windows")]
fn restore_and_focus_window_if_windows(backend: &dyn PlatformBackend, title: &str) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };
    if let Some(raw) = backend.find_own_window_by_title(title) {
        let hwnd = raw as HWND;
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn restore_and_focus_window_if_windows(_backend: &dyn PlatformBackend, _title: &str) {}

#[cfg(target_os = "windows")]
mod tray_mod {
    use super::AppEvent;
    use crate::core::icon::generate_winux_icon_rgba;
    use std::ptr;
    use std::sync::mpsc::Sender;
    use std::thread::{self, JoinHandle};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW, TranslateMessage, MSG,
        PM_NOREMOVE, WM_QUIT,
    };

    pub struct TrayHolder {
        thread_id: u32,
        handle: Option<JoinHandle<()>>,
    }

    impl Drop for TrayHolder {
        fn drop(&mut self) {
            if self.thread_id != 0 {
                unsafe {
                    PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
                }
            }
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    pub fn create_tray(tx: Sender<AppEvent>, ctx: eframe::egui::Context) -> Option<TrayHolder> {
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Option<u32>>(1);
        let handle = thread::Builder::new()
            .name("winux-tray-loop".to_string())
            .spawn(move || {
                let rgba = generate_winux_icon_rgba(32);
                let Ok(icon) = Icon::from_rgba(rgba, 32, 32) else {
                    let _ = ready_tx.send(None);
                    return;
                };

                let menu = Menu::new();
                let m_open = MenuItem::with_id("open", "Abrir Centro de Control", true, None);
                let m_power = MenuItem::with_id("power", "Menú de energía", true, None);
                let m_bh = MenuItem::with_id("bh", "Vista previa: Agujero Negro", true, None);
                let m_sn = MenuItem::with_id("sn", "Vista previa: Supernova", true, None);
                let m_iris = MenuItem::with_id("iris", "Vista previa: Iris Minimalista", true, None);
                let m_arcade = MenuItem::with_id("arcade", "Vista previa: Retro Arcade", true, None);
                let m_rofi = MenuItem::with_id("rofi", "Lanzador rápido", true, None);
                let m_top = MenuItem::with_id("topbar", "Alternar barra superior", true, None);
                let m_updates = MenuItem::with_id("updates", "Buscar actualizaciones", true, None);
                let m_restore =
                    MenuItem::with_id("restore", "Restaurar barra de tareas", true, None);
                let m_quit = MenuItem::with_id("quit", "Salir de Winux", true, None);

                let _ = menu.append(&m_open);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&m_power);
                let _ = menu.append(&m_bh);
                let _ = menu.append(&m_sn);
                let _ = menu.append(&m_iris);
                let _ = menu.append(&m_arcade);
                let _ = menu.append(&m_rofi);
                let _ = menu.append(&m_top);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&m_updates);
                let _ = menu.append(&m_restore);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&m_quit);

                let tx_menu = tx.clone();
                let ctx_menu = ctx.clone();
                MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |ev: MenuEvent| {
                    let mapped = match ev.id().0.as_str() {
                        "open" => Some(AppEvent::ShowControlCenter),
                        "power" => Some(AppEvent::OpenPowerMenu),
                        "bh" => Some(AppEvent::PreviewAnimation("black_hole".to_string())),
                        "sn" => Some(AppEvent::PreviewAnimation("supernova".to_string())),
                        "iris" => Some(AppEvent::PreviewAnimation("minimal_iris".to_string())),
                        "arcade" => Some(AppEvent::PreviewAnimation("retro_arcade".to_string())),
                        "rofi" => Some(AppEvent::ToggleRofi),
                        "topbar" => Some(AppEvent::ToggleTopBar),
                        "updates" => Some(AppEvent::CheckUpdates),
                        "restore" => Some(AppEvent::RestoreTaskbar),
                        "quit" => Some(AppEvent::Quit),
                        _ => None,
                    };
                    if let Some(aev) = mapped {
                        let _ = tx_menu.send(aev);
                        ctx_menu.request_repaint();
                    }
                })));

                TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        let _ = tx.send(AppEvent::ShowControlCenter);
                        ctx.request_repaint();
                    }
                }));

                // Disable menu_on_left_click so left click solely opens Control Center
                // instead of opening the popup menu and immediately cancelling it by stealing focus.
                let Ok(tray) = TrayIconBuilder::new()
                    .with_tooltip("Winux alpha 2.6.0")
                    .with_menu(Box::new(menu))
                    .with_menu_on_left_click(false)
                    .with_menu_on_right_click(true)
                    .with_icon(icon)
                    .build()
                else {
                    let _ = ready_tx.send(None);
                    return;
                };

                unsafe {
                    let mut peek_msg: MSG = std::mem::zeroed();
                    PeekMessageW(&mut peek_msg, ptr::null_mut(), 0, 0, PM_NOREMOVE);
                    let tid = GetCurrentThreadId();
                    let _ = ready_tx.send(Some(tid));

                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                drop(tray);
            })
            .ok()?;

        match ready_rx.recv().ok().flatten() {
            Some(thread_id) => Some(TrayHolder {
                thread_id,
                handle: Some(handle),
            }),
            None => {
                let _ = handle.join();
                None
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod tray_mod {
    use super::AppEvent;
    use std::sync::mpsc::Sender;
    pub struct TrayHolder;
    pub fn create_tray(_tx: Sender<AppEvent>, _ctx: eframe::egui::Context) -> Option<TrayHolder> {
        None
    }
}

pub struct WinuxApp {
    backend: Arc<dyn PlatformBackend>,
    config: WinuxConfig,
    config_path: Option<PathBuf>,
    stats: SystemStatsService,
    enforcer: Option<EnforcementWorker>,
    hotkeys: GlobalHotkeyService,
    _tray: Option<tray_mod::TrayHolder>,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
    update_check_in_flight: bool,
    update_install_in_flight: bool,
    target_format: Option<wgpu::TextureFormat>,
    wgpu_render_state: Option<egui_wgpu::RenderState>,

    control_center: ControlCenterUi,
    control_center_visible: bool,
    visibility_dirty: bool,
    workspace: u8,
    top_bar_state: TopBarRuntimeState,
    desktop_clock_state: DesktopClockRuntimeState,
    fetch_state: WinuxFetchRuntimeState,
    desktop_widgets_state: DesktopWidgetsRuntimeState,
    desktop_clock_raised: bool,
    merged_fetch_raised: bool,
    was_fullscreen_hidden: bool,
    rofi: RofiState,
    power_menu: PowerMenuState,
    power_menu_was_open: bool,
    active_overlay: Option<ShutdownOverlayState>,
    standalone: bool,
    quit_when_overlay_done: bool,
    has_tray: bool,
    appbar_hwnd: Option<isize>,
    approved_appbar_rc: Option<WinRect>,
    quitting: bool,
    _single_instance_listener: Option<SingleInstanceListener>,
    _single_instance_guard: Option<SingleInstanceGuard>,

    // Dirty-tracking & caches for minimal idle CPU/IPC overhead.
    cached_screen_size: (f32, f32),
    last_screen_poll: Instant,
    config_save_dirty: bool,
    last_config_edit: Instant,
    last_startup_state: Option<(bool, bool)>,
    last_accent_color: String,
    last_theme_mode: String,
    last_font_style: String,
    last_hotkey_cfg: HotkeyConfig,
    last_appbar_state: Option<(isize, String, i32, WinRect)>,
    hidden_paint_requested: bool,
    applied_titlebar_dark: Option<bool>,
}

impl WinuxApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        backend: Arc<dyn PlatformBackend>,
        mode: LaunchMode,
        single_instance_guard: Option<SingleInstanceGuard>,
    ) -> Self {
        let mut config = load_config(None);
        config.normalize();
        apply_winux_fonts(
            &cc.egui_ctx,
            FontStyle::from_key(&config.system.font_style),
        );
        apply_winux_theme_for_theme(
            &cc.egui_ctx,
            &config.system.accent_color,
            ThemeMode::from_key(&config.system.theme_mode),
        );

        let target_format = cc.wgpu_render_state.as_ref().map(|rs| rs.target_format);
        let wgpu_render_state = cc.wgpu_render_state.clone();

        let (tx, rx) = mpsc::channel::<AppEvent>();
        let (hk_tx, hk_rx) = mpsc::channel::<HotkeyEvent>();
        let tx_hk = tx.clone();
        let ctx_hk = cc.egui_ctx.clone();
        let _ = thread::Builder::new()
            .name("winux-hk-bridge".to_string())
            .spawn(move || {
                while let Ok(ev) = hk_rx.recv() {
                    let _ = tx_hk.send(AppEvent::Hotkey(ev));
                    ctx_hk.request_repaint();
                }
            });

        let single_instance_listener = single_instance_guard.as_ref().and_then(|g| {
            let tx_si = tx.clone();
            let ctx_si = cc.egui_ctx.clone();
            g.start_listener(move |sig| {
                let ev = match sig {
                    SingleInstanceSignal::ShowControlCenter => AppEvent::ShowControlCenter,
                    SingleInstanceSignal::OpenPowerMenu => AppEvent::OpenPowerMenu,
                };
                let _ = tx_si.send(ev);
                ctx_si.request_repaint();
            })
        });

        let standalone = !matches!(mode, LaunchMode::Normal { .. });
        let hk_cfg = Self::hotkey_cfg_from(&config);
        let hotkeys = GlobalHotkeyService::start(hk_cfg.clone(), hk_tx, cc.egui_ctx.clone());
        let stats = SystemStatsService::start();
        let telemetry_needed = !standalone
            && (config.top_bar.enabled
                || config.linux_details.winuxfetch_enabled
                || config.widgets.monitor_enabled
                || config.widgets.greeting_enabled
                || config.widgets.visualizer_enabled);
        stats.set_active(telemetry_needed);

        let tray = if standalone {
            None
        } else {
            tray_mod::create_tray(tx.clone(), cc.egui_ctx.clone())
        };
        let has_tray = tray.is_some();

        let enforcer = if standalone {
            None
        } else {
            Some(EnforcementWorker::start(
                Arc::clone(&backend),
                config.clone(),
                cc.egui_ctx.clone(),
            ))
        };

        let initial_screen = Self::query_primary_screen_size(backend.as_ref());
        let last_accent_color = config.system.accent_color.clone();
        let last_theme_mode = config.system.theme_mode.clone();
        let last_font_style = config.system.font_style.clone();

        let mut power_menu = PowerMenuState::default();
        power_menu.selected_anim = config.shutdown_fx.animation.clone();

        let mut app = Self {
            backend,
            config: config.clone(),
            config_path: None,
            stats,
            enforcer,
            hotkeys,
            _tray: tray,
            tx,
            rx,
            update_check_in_flight: false,
            update_install_in_flight: false,
            target_format,
            wgpu_render_state,
            control_center: ControlCenterUi::default(),
            control_center_visible: matches!(mode, LaunchMode::Normal { minimized: false, .. }),
            visibility_dirty: true,
            workspace: 1,
            top_bar_state: TopBarRuntimeState::default(),
            desktop_clock_state: DesktopClockRuntimeState::default(),
            fetch_state: WinuxFetchRuntimeState::default(),
            desktop_widgets_state: DesktopWidgetsRuntimeState::default(),
            desktop_clock_raised: false,
            merged_fetch_raised: false,
            was_fullscreen_hidden: false,
            rofi: RofiState::default(),
            power_menu,
            power_menu_was_open: matches!(mode, LaunchMode::PowerMenu),
            active_overlay: None,
            standalone,
            quit_when_overlay_done: standalone,
            has_tray,
            appbar_hwnd: None,
            approved_appbar_rc: None,
            quitting: false,
            _single_instance_listener: single_instance_listener,
            _single_instance_guard: single_instance_guard,
            cached_screen_size: initial_screen,
            last_screen_poll: Instant::now(),
            config_save_dirty: false,
            last_config_edit: Instant::now(),
            last_startup_state: None,
            last_accent_color,
            last_theme_mode,
            last_font_style,
            last_hotkey_cfg: hk_cfg,
            last_appbar_state: None,
            hidden_paint_requested: false,
            applied_titlebar_dark: None,
        };

        if !standalone {
            app.apply_startup_registry_if_dirty();
        }

        match mode {
            LaunchMode::Preview { animation } => {
                app.run_power_sequence(PowerAction::Preview, &animation, true);
            }
            LaunchMode::PowerMenu => {
                let anim = app.config.shutdown_fx.animation.clone();
                app.power_menu.open(anim);
            }
            LaunchMode::Normal {
                minimized,
                autostart,
            } => {
                if minimized || app.config.system.start_minimized {
                    app.control_center_visible = false;
                }
                if app.config.system.check_updates_on_startup {
                    app.trigger_update_check(&cc.egui_ctx, autostart, false);
                }
            }
        }

        app
    }

    fn hotkey_cfg_from(cfg: &WinuxConfig) -> HotkeyConfig {
        HotkeyConfig {
            power_hotkey: cfg.shutdown_fx.power_menu_hotkey.clone(),
            rofi_enabled: cfg.linux_details.rofi_enabled,
            rofi_hotkey: cfg.linux_details.rofi_hotkey.clone(),
            tiling_enabled: cfg.linux_details.tiling_enabled,
            tiling_quadrants: cfg.linux_details.tiling_quadrants_enabled,
            intercept_shutdown: cfg.shutdown_fx.intercept_windows_shutdown,
        }
    }

    fn query_primary_screen_size(backend: &dyn PlatformBackend) -> (f32, f32) {
        backend
            .get_monitors()
            .into_iter()
            .find(|m| m.is_primary)
            .map(|m| (m.width.max(640) as f32, m.height.max(360) as f32))
            .unwrap_or((1280.0, 720.0))
    }

    fn primary_screen_size(&mut self, force_refresh: bool) -> (f32, f32) {
        if force_refresh || self.last_screen_poll.elapsed() >= Duration::from_secs(5) {
            self.cached_screen_size = Self::query_primary_screen_size(self.backend.as_ref());
            self.last_screen_poll = Instant::now();
        }
        self.cached_screen_size
    }

    fn clear_appbar_state(&mut self) {
        if let Some(hwnd) = self.appbar_hwnd.take() {
            self.backend.unregister_appbar(hwnd);
        }
        self.approved_appbar_rc = None;
        self.last_appbar_state = None;
        if let Some(enf) = &self.enforcer {
            enf.set_pinned_topbar(None);
        }
    }

    fn strip_own_overlay_chrome(&self, title: &str) {
        if let Some(hwnd) = self.backend.find_own_window_by_title(title) {
            self.backend.strip_frameless_window_chrome(hwnd);
        }
    }

    fn sync_appbar(&mut self, ppp: f32) {
        if self.standalone {
            return;
        }
        let bar_ppp = self.top_bar_state.last_ppp().unwrap_or(ppp).max(1.0);
        if let Some(old_hwnd) = self.appbar_hwnd
            && !self.backend.is_window_valid(old_hwnd)
        {
            self.backend.unregister_appbar(old_hwnd);
            self.appbar_hwnd = None;
            self.approved_appbar_rc = None;
            self.last_appbar_state = None;
            if let Some(enf) = &self.enforcer {
                enf.set_pinned_topbar(None);
            }
        }

        let fullscreen_hide = self.config.top_bar.hide_on_fullscreen
            && self
                .enforcer
                .as_ref()
                .is_some_and(|e| e.desktop_shell().has_fullscreen_app);

        if self.config.top_bar.enabled && self.config.top_bar.reserve_screen_space {
            if fullscreen_hide {
                return;
            }
            let desired_edge = self.config.top_bar.position.as_str();
            let desired_h = compute_appbar_reserved_height(&self.config.top_bar, bar_ppp);
            if let Some(rc) = self.approved_appbar_rc
                && let Some((h, e, ht, prev_bar)) = self.last_appbar_state.as_ref()
                && self.appbar_hwnd == Some(*h)
                && self.backend.is_window_valid(*h)
                && e == desired_edge
                && *ht == desired_h
            {
                let next_bar = compute_top_bar_rect_in_appbar(rc, &self.config.top_bar, bar_ppp);
                if next_bar == *prev_bar {
                    return;
                }
                self.backend.pin_window_rect(*h, next_bar);
                if let Some(enf) = &self.enforcer {
                    enf.set_pinned_topbar(Some((*h, next_bar)));
                }
                self.last_appbar_state = Some((*h, desired_edge.to_string(), desired_h, next_bar));
                return;
            }

            if let Some(hwnd) = self.backend.find_own_window_by_title("Winux Top Bar") {
                if let Some(old) = self.appbar_hwnd
                    && old != hwnd
                {
                    self.backend.unregister_appbar(old);
                }
                if let Some(approved_rc) =
                    self.backend.register_appbar_ex(hwnd, desired_edge, desired_h)
                {
                    let target_bar =
                        compute_top_bar_rect_in_appbar(approved_rc, &self.config.top_bar, bar_ppp);
                    self.backend.pin_window_rect(hwnd, target_bar);
                    self.approved_appbar_rc = Some(approved_rc);
                    if let Some(enf) = &self.enforcer {
                        enf.set_pinned_topbar(Some((hwnd, target_bar)));
                    }
                    if self.config.top_bar.adapt_open_windows {
                        self.backend
                            .adapt_windows_to_workarea(desired_edge, desired_h);
                    }
                    self.appbar_hwnd = Some(hwnd);
                    self.last_appbar_state =
                        Some((hwnd, desired_edge.to_string(), desired_h, target_bar));
                }
            }
        } else if self.appbar_hwnd.is_some() || self.approved_appbar_rc.is_some() {
            self.clear_appbar_state();
        }
    }

    fn apply_startup_registry_if_dirty(&mut self) {
        let state = (
            self.config.system.start_with_windows,
            self.config.system.start_minimized,
        );
        if self.last_startup_state == Some(state) {
            return;
        }
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "Winux.exe".to_string());
        let cmd = build_startup_command(&exe, state.1);
        self.backend.set_startup_enabled(state.0, &cmd);
        self.last_startup_state = Some(state);
    }

    fn trigger_update_check(&mut self, ctx: &egui::Context, autostart_retry: bool, manual: bool) {
        if self.update_check_in_flight || self.update_install_in_flight {
            if manual {
                self.control_center
                    .show_toast("Ya hay una comprobación o actualización en curso.");
            }
            return;
        }
        self.update_check_in_flight = true;
        self.control_center
            .set_update_status(UpdateStatus::Checking);
        let tx = self.tx.clone();
        let ctx_bg = ctx.clone();
        let _ = thread::Builder::new()
            .name("winux-github-updater".to_string())
            .spawn(move || {
                let status = check_github_update(autostart_retry);
                let _ = tx.send(AppEvent::UpdateCheckResult { status, manual });
                ctx_bg.request_repaint();
            });
    }

    fn trigger_update_install(&mut self, ctx: &egui::Context) {
        if self.update_install_in_flight {
            return;
        }
        let info = match &self.control_center.update_status {
            UpdateStatus::UpdateAvailable(info) => info.clone(),
            _ => return,
        };
        if info.download_url.is_none() {
            self.backend.launch_app(&info.html_url);
            self.control_center
                .show_toast("Abriendo página de descarga en GitHub...");
            return;
        }
        self.update_install_in_flight = true;
        let version = info.display_version.clone();
        self.control_center
            .set_update_status(UpdateStatus::Installing {
                version: version.clone(),
                stage: "Iniciando descarga…".to_string(),
            });
        let tx = self.tx.clone();
        let ctx_bg = ctx.clone();
        let _ = thread::Builder::new()
            .name("winux-update-installer".to_string())
            .spawn(move || {
                let res = install_windows_update(&info, |stage| {
                    let _ = tx.send(AppEvent::InstallUpdateProgress {
                        version: version.clone(),
                        stage,
                    });
                    ctx_bg.request_repaint();
                });
                match res {
                    Ok(InstallOutcome::RestartToApply) => {
                        let _ = tx.send(AppEvent::UpdateReadyToRestart);
                    }
                    Ok(InstallOutcome::ExtractedManual(extracted_dir)) => {
                        let _ = tx.send(AppEvent::UpdateInstallFallback {
                            info,
                            extracted_dir,
                        });
                    }
                    Err(error) => {
                        let _ = tx.send(AppEvent::UpdateInstallError { info, error });
                    }
                }
                ctx_bg.request_repaint();
            });
    }

    fn flush_pending_config_save(&mut self) {
        if !self.config_save_dirty {
            return;
        }
        self.config_save_dirty = false;
        if let Err(e) = save_config(&self.config, self.config_path.as_deref()) {
            self.control_center.show_toast(e);
        }
    }

    fn on_config_changed(&mut self, ctx: &egui::Context, immediate_save: bool) {
        self.config.normalize();

        if immediate_save {
            self.config_save_dirty = false;
            if let Err(e) = save_config(&self.config, self.config_path.as_deref()) {
                self.control_center.show_toast(e);
            }
        } else {
            self.config_save_dirty = true;
            self.last_config_edit = Instant::now();
        }

        if self.config.system.font_style != self.last_font_style {
            apply_winux_fonts(ctx, FontStyle::from_key(&self.config.system.font_style));
            self.last_font_style = self.config.system.font_style.clone();
        }

        if self.config.system.accent_color != self.last_accent_color
            || self.config.system.theme_mode != self.last_theme_mode
        {
            if self.config.system.theme_mode != self.last_theme_mode {
                self.applied_titlebar_dark = None;
            }
            apply_winux_theme_for_theme(
                ctx,
                &self.config.system.accent_color,
                ThemeMode::from_key(&self.config.system.theme_mode),
            );
            self.last_accent_color = self.config.system.accent_color.clone();
            self.last_theme_mode = self.config.system.theme_mode.clone();
        }

        if let Some(enf) = &self.enforcer {
            enf.update_ppp(ctx.pixels_per_point().max(1.0));
            enf.update_config(&self.config);
        }

        let new_hk = Self::hotkey_cfg_from(&self.config);
        let hk_valid = parse_hotkey(&new_hk.power_hotkey).is_ok()
            && (!new_hk.rofi_enabled || parse_hotkey(&new_hk.rofi_hotkey).is_ok());
        if hk_valid && new_hk != self.last_hotkey_cfg {
            self.hotkeys.update(new_hk.clone());
            self.last_hotkey_cfg = new_hk;
        }

        self.power_menu.selected_anim = self.config.shutdown_fx.animation.clone();
        self.stats.set_active(
            !self.standalone
                && (self.config.top_bar.enabled
                    || self.config.linux_details.winuxfetch_enabled
                    || self.config.widgets.monitor_enabled
                    || self.config.widgets.greeting_enabled
                    || self.config.widgets.visualizer_enabled),
        );
        self.apply_startup_registry_if_dirty();
        self.sync_appbar(ctx.pixels_per_point().max(1.0));
    }

    fn apply_preset(&mut self, ctx: &egui::Context, key: &str) {
        let prev_theme = self.config.system.theme_mode.clone();
        let prev_font = self.config.system.font_style.clone();
        let prev_start_win = self.config.system.start_with_windows;
        let prev_start_min = self.config.system.start_minimized;
        let prev_check_upd = self.config.system.check_updates_on_startup;
        let prev_migrated = self.config.system.autostart_migrated;
        let prev_keep = self.config.system.keep_changes_on_exit;
        let prev_widgets = self.config.widgets.clone();
        match get_preset_config(key) {
            Ok(mut cfg) => {
                // Keep user's system preferences across visual presets.
                cfg.system.theme_mode = prev_theme;
                cfg.system.font_style = prev_font;
                cfg.system.start_with_windows = prev_start_win;
                cfg.system.start_minimized = prev_start_min;
                cfg.system.check_updates_on_startup = prev_check_upd;
                cfg.system.autostart_migrated = prev_migrated;
                cfg.system.keep_changes_on_exit = prev_keep;
                if key != "windows_classic" {
                    cfg.widgets = prev_widgets;
                }
                self.config = cfg;
                self.on_config_changed(ctx, true);
                self.control_center
                    .show_toast(format!("Perfil aplicado: {key}"));
            }
            Err(e) => self.control_center.show_toast(e),
        }
    }

    fn start_power_overlay(
        &mut self,
        action: PowerAction,
        anim_key: &str,
        quit_after: bool,
        require_confirm: bool,
    ) {
        let mut fx = self.config.shutdown_fx.clone();
        fx.animation = anim_key.to_string();
        if fx.render_mode == "gpu"
            && anim_key != "systemd_linux"
            && let Some(rs) = &self.wgpu_render_state
        {
            init_gpu_pipeline(rs);
        }
        self.quit_when_overlay_done = quit_after;
        self.power_menu.close();
        self.rofi.close();
        let _ = self.primary_screen_size(true);
        let theme_mode = ThemeMode::from_key(&self.config.system.theme_mode);
        self.active_overlay = Some(ShutdownOverlayState::start_async(
            fx,
            action,
            Arc::clone(&self.backend),
            require_confirm,
            self.config.system.accent_color.clone(),
            theme_mode,
        ));
    }

    fn run_power_sequence(&mut self, action: PowerAction, anim_key: &str, quit_after: bool) {
        self.start_power_overlay(action, anim_key, quit_after, false);
    }

    fn reveal_control_center(&mut self, ctx: &egui::Context) {
        self.control_center_visible = true;
        self.visibility_dirty = false;
        self.hidden_paint_requested = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        restore_and_focus_window_if_windows(self.backend.as_ref(), CONTROL_CENTER_TITLE);
    }

    fn handle_rofi_command(&mut self, ctx: &egui::Context, payload: &str) {
        if let Some(anim) = payload.strip_prefix("preview:") {
            self.run_power_sequence(PowerAction::Preview, anim, false);
        } else if payload == "power_menu" {
            let _ = self.primary_screen_size(true);
            let anim = self.config.shutdown_fx.animation.clone();
            self.power_menu.open(anim);
            self.power_menu_was_open = true;
        } else if payload == "power:restart" {
            let anim = self.config.shutdown_fx.animation.clone();
            self.run_power_sequence(PowerAction::Restart, &anim, false);
        } else if payload == "power:lock" {
            let anim = self.config.shutdown_fx.animation.clone();
            self.run_power_sequence(PowerAction::Lock, &anim, false);
        } else if payload == "open_config" {
            self.reveal_control_center(ctx);
        } else if payload == "toggle_topbar" {
            self.config.top_bar.enabled = !self.config.top_bar.enabled;
            self.on_config_changed(ctx, true);
        } else if payload == "toggle_widgets" {
            let any = self.config.widgets.any_enabled();
            if any {
                self.config.widgets.clock_enabled = false;
                self.config.widgets.calendar_enabled = false;
                self.config.widgets.monitor_enabled = false;
                self.config.widgets.greeting_enabled = false;
                self.config.widgets.visualizer_enabled = false;
            } else {
                self.config.widgets.clock_enabled = true;
                self.config.widgets.calendar_enabled = true;
                self.config.widgets.monitor_enabled = true;
            }
            self.on_config_changed(ctx, true);
        } else if payload == "restore_taskbar" {
            self.restore_taskbar_only(ctx);
        }
    }

    fn restore_taskbar_only(&mut self, ctx: &egui::Context) {
        self.config.taskbar.enabled = false;
        self.config.taskbar.style = "default".to_string();
        self.config.taskbar.floating_dock = false;
        self.backend.restore_taskbar();
        self.on_config_changed(ctx, true);
        self.control_center
            .show_toast("Barra de tareas original restaurada.");
    }

    fn restore_all_defaults(&mut self, ctx: &egui::Context) {
        self.apply_preset(ctx, "windows_classic");
        self.backend.restore_taskbar();
        self.backend.restore_window_effects();
        self.control_center
            .show_toast("Configuración original de Windows restaurada.");
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::Hotkey(hk) => match hk {
                    HotkeyEvent::PowerMenu => {
                        if self.power_menu.visible {
                            self.power_menu.close();
                        } else {
                            let _ = self.primary_screen_size(true);
                            let anim = self.config.shutdown_fx.animation.clone();
                            self.power_menu.open(anim);
                            self.power_menu_was_open = true;
                        }
                    }
                    HotkeyEvent::Rofi => {
                        if self.rofi.visible {
                            self.rofi.close();
                        } else {
                            self.rofi.open(self.backend.as_ref());
                        }
                    }
                    HotkeyEvent::Tile(dir) => {
                        if self.config.linux_details.tiling_enabled {
                            let ppp = ctx.pixels_per_point().max(1.0);
                            let bar_inset = if self.config.top_bar.enabled
                                && !self.config.top_bar.reserve_screen_space
                            {
                                compute_appbar_reserved_height(&self.config.top_bar, ppp)
                            } else {
                                0
                            };
                            self.backend.tile_foreground_window_ex(
                                dir,
                                self.config.linux_details.tiling_gap,
                                self.config.linux_details.tiling_outer_gap,
                                &self.config.top_bar.position,
                                bar_inset,
                            );
                        }
                    }
                    HotkeyEvent::ShutdownRequested => {
                        let anim = self.config.shutdown_fx.animation.clone();
                        self.run_power_sequence(PowerAction::Preview, &anim, false);
                    }
                },
                AppEvent::ShowControlCenter => {
                    self.reveal_control_center(ctx);
                }
                AppEvent::OpenPowerMenu => {
                    let _ = self.primary_screen_size(true);
                    let anim = self.config.shutdown_fx.animation.clone();
                    self.power_menu.open(anim);
                    self.power_menu_was_open = true;
                }
                AppEvent::PreviewAnimation(anim) => {
                    self.run_power_sequence(PowerAction::Preview, &anim, false);
                }
                AppEvent::ToggleRofi => {
                    if self.rofi.visible {
                        self.rofi.close();
                    } else {
                        self.rofi.open(self.backend.as_ref());
                    }
                }
                AppEvent::ToggleTopBar => {
                    self.config.top_bar.enabled = !self.config.top_bar.enabled;
                    self.on_config_changed(ctx, true);
                }
                AppEvent::RestoreTaskbar => {
                    self.restore_taskbar_only(ctx);
                }
                AppEvent::CheckUpdates => {
                    self.trigger_update_check(ctx, false, true);
                }
                AppEvent::UpdateCheckResult { status, manual } => {
                    self.update_check_in_flight = false;
                    match &status {
                        UpdateStatus::UpdateAvailable(info) => {
                            let ver = info.display_version.clone();
                            self.control_center.set_update_status(status);
                            if !self.control_center_visible {
                                self.reveal_control_center(ctx);
                            }
                            self.control_center.show_toast(format!(
                                "Actualización disponible: Winux {ver} (instalada: {CURRENT_DISPLAY_VERSION})."
                            ));
                        }
                        UpdateStatus::UpToDate { latest_tag, .. } => {
                            self.control_center.set_update_status(status.clone());
                            if manual {
                                self.control_center.show_toast(format!(
                                    "Winux está actualizado ({latest_tag})."
                                ));
                            }
                        }
                        UpdateStatus::Error(err) => {
                            let msg = format!("No se pudo verificar GitHub: {err}");
                            self.control_center.set_update_status(status);
                            if manual {
                                self.control_center.show_toast(msg);
                            }
                        }
                        _ => {
                            self.control_center.set_update_status(status);
                        }
                    }
                }
                AppEvent::InstallUpdateProgress { version, stage } => {
                    self.control_center
                        .set_update_status(UpdateStatus::Installing { version, stage });
                }
                AppEvent::UpdateInstallFallback {
                    info,
                    extracted_dir,
                } => {
                    self.update_install_in_flight = false;
                    self.control_center
                        .set_update_status(UpdateStatus::UpdateAvailable(info));
                    self.backend.launch_app(&extracted_dir);
                    self.control_center.show_toast(
                        "Carpeta protegida: se extrajo la actualización para reemplazarla manualmente.",
                    );
                }
                AppEvent::UpdateInstallError { info, error } => {
                    self.update_install_in_flight = false;
                    self.control_center
                        .set_update_status(UpdateStatus::UpdateAvailable(info));
                    self.control_center
                        .show_toast(format!("Error al actualizar: {error}"));
                }
                AppEvent::UpdateReadyToRestart => {
                    self.update_install_in_flight = false;
                    self.control_center
                        .show_toast("Reiniciando para instalar la actualización…");
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                AppEvent::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn has_active_child_viewport(&self) -> bool {
        self.active_overlay.is_some()
            || self.power_menu.visible
            || self.rofi.visible
            || (!self.standalone
                && (self.config.top_bar.enabled
                    || self.config.linux_details.winuxfetch_enabled
                    || self.config.widgets.any_enabled()))
    }

    fn cleanup(&mut self) {
        let shutting_down = self
            .active_overlay
            .as_ref()
            .is_some_and(|o| o.is_power_shutdown_active());
        if let Some(overlay) = self.active_overlay.as_mut() {
            overlay.cancel_and_cleanup();
        }
        self._tray = None;
        self._single_instance_listener = None;
        self._single_instance_guard = None;
        self.flush_pending_config_save();
        if !shutting_down {
            self.clear_appbar_state();
        }
        self.enforcer = None;
        if !shutting_down && !self.config.system.keep_changes_on_exit && !self.quit_when_overlay_done {
            self.backend.restore_taskbar();
            self.backend.restore_window_effects();
        }
    }
}

impl eframe::App for WinuxApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events(ctx);

        if self.config_save_dirty {
            let elapsed = self.last_config_edit.elapsed();
            if elapsed >= Duration::from_millis(300) {
                self.flush_pending_config_save();
            } else {
                ctx.request_repaint_after(Duration::from_millis(300) - elapsed);
            }
        }

        let shutting_down = self
            .active_overlay
            .as_ref()
            .is_some_and(|o| o.is_power_shutdown_active());
        if self.has_tray
            && !self.quitting
            && !shutting_down
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.control_center_visible = false;
            self.visibility_dirty = true;
        }

        if self.visibility_dirty {
            ctx.send_viewport_cmd(ViewportCommand::Visible(self.control_center_visible));
            self.visibility_dirty = false;
            self.hidden_paint_requested = false;
        }

        let is_dark = ThemeMode::from_key(&self.config.system.theme_mode).is_dark();
        if self.control_center_visible && self.applied_titlebar_dark != Some(is_dark) {
            apply_titlebar_theme_if_windows(self.backend.as_ref(), is_dark);
            self.applied_titlebar_dark = Some(is_dark);
        }

        let need_hidden_paint =
            !self.control_center_visible && (self.has_tray || self.has_active_child_viewport());
        if need_hidden_paint && !self.hidden_paint_requested {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            self.hidden_paint_requested = true;
        } else if !need_hidden_paint {
            self.hidden_paint_requested = false;
        }

        if self.quit_when_overlay_done
            && self.power_menu_was_open
            && !self.power_menu.visible
            && self.active_overlay.is_none()
            && !self.quitting
        {
            self.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        if let Some(overlay) = self.active_overlay.as_ref() {
            if overlay.is_holding_blackout() {
                ctx.request_repaint_after(Duration::from_millis(33));
            } else {
                ctx.request_repaint();
            }
        } else if !self.standalone && self.config.widgets.visualizer_enabled {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if !self.standalone
            && (self.config.top_bar.enabled
                || self.config.linux_details.winuxfetch_enabled
                || self.config.widgets.any_enabled())
        {
            ctx.request_repaint_after(Duration::from_millis(1000));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point().max(1.0);
        if let Some(enf) = &self.enforcer {
            enf.update_ppp(ppp);
        }
        let phys_screen = self.primary_screen_size(false);
        let logical_screen = (phys_screen.0 / ppp, phys_screen.1 / ppp);

        if self.control_center_visible {
            let actions = self.control_center.render(
                ui,
                &mut self.config,
                self.backend.platform_summary(),
            );
            if actions.config_changed {
                let immediate =
                    actions.accent_changed || actions.theme_changed || actions.font_changed;
                self.on_config_changed(&ctx, immediate);
            }
            if let Some(key) = actions.apply_preset {
                self.apply_preset(&ctx, &key);
            }
            if let Some(anim) = actions.preview_animation {
                self.run_power_sequence(PowerAction::Preview, &anim, false);
            }
            if actions.open_power_menu {
                let _ = self.primary_screen_size(true);
                let anim = self.config.shutdown_fx.animation.clone();
                self.power_menu.open(anim);
                self.power_menu_was_open = true;
            }
            if actions.toggle_rofi {
                if self.rofi.visible {
                    self.rofi.close();
                } else {
                    self.rofi.open(self.backend.as_ref());
                }
            }
            if actions.apply_taskbar_registry {
                let changed = self.backend.apply_taskbar_registry(&self.config.taskbar);
                self.control_center.show_toast(format!(
                    "Opciones de Registro aplicadas ({} claves).",
                    changed.len()
                ));
            }
            if actions.restart_explorer {
                let ok = self.backend.restart_explorer();
                self.control_center.show_toast(if ok {
                    "Explorer reiniciado."
                } else {
                    "No se pudo reiniciar Explorer."
                });
            }
            if actions.restore_taskbar_only {
                self.restore_taskbar_only(&ctx);
            }
            if actions.restore_all_defaults {
                self.restore_all_defaults(&ctx);
            }
            if actions.create_shortcut {
                let (_ok, msg) = self.backend.create_desktop_power_shortcut("Apagar con Winux");
                self.control_center.show_toast(msg);
            }
            if actions.export_profile
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("mi_perfil_winux.json")
                    .add_filter("JSON", &["json"])
                    .save_file()
            {
                match export_profile(&self.config, &path) {
                    Ok(p) => self
                        .control_center
                        .show_toast(format!("Perfil exportado: {}", p.display())),
                    Err(e) => self.control_center.show_toast(e),
                }
            }
            if actions.import_profile
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
            {
                match import_profile(&path) {
                    Ok(cfg) => {
                        self.config = cfg;
                        self.on_config_changed(&ctx, true);
                        self.control_center
                            .show_toast("Perfil importado correctamente.");
                    }
                    Err(e) => self.control_center.show_toast(e),
                }
            }
            if actions.check_updates_now {
                self.trigger_update_check(&ctx, false, true);
            }
            if actions.install_update {
                self.trigger_update_install(&ctx);
            }
            if let Some(url) = actions.open_update_url {
                if is_trusted_github_url(&url) {
                    self.backend.launch_app(&url);
                    self.control_center
                        .show_toast("Abriendo release en GitHub...");
                } else {
                    self.control_center
                        .show_toast("Enlace de GitHub no válido.");
                }
            }
        }

        let theme_mode = ThemeMode::from_key(&self.config.system.theme_mode);
        let overlay_fullscreen = self
            .active_overlay
            .as_ref()
            .is_some_and(|o| o.is_fullscreen_visible());
        let preparing_power = self
            .active_overlay
            .as_ref()
            .is_some_and(|o| o.is_preparing());

        let cc_minimized = self.control_center_visible
            && (ctx.input(|i| i.viewport().minimized).unwrap_or(false)
                || self
                    .backend
                    .find_own_window_by_title(CONTROL_CENTER_TITLE)
                    .is_some_and(|h| self.backend.is_window_minimized(h)));
        let cc_open = self.control_center_visible && !cc_minimized;
        if let Some(enf) = &self.enforcer {
            enf.set_control_center_open(cc_open);
        }

        if !self.standalone
            && !overlay_fullscreen
            && (self.config.top_bar.enabled
                || self.config.linux_details.winuxfetch_enabled
                || self.config.widgets.any_enabled())
        {
            let snap = self.stats.snapshot_arc();
            let shell = self
                .enforcer
                .as_ref()
                .map(|e| e.desktop_shell())
                .unwrap_or_default();
            let effective_desktop_empty = shell.is_desktop_empty && !cc_open;
            let fullscreen_hide_bar = self.config.top_bar.enabled
                && self.config.top_bar.hide_on_fullscreen
                && shell.has_fullscreen_app;
            let fetch_merged = is_winuxfetch_merged_with_topbar(
                &self.config.linux_details,
                &self.config.top_bar,
            );
            let want_desktop_morph = effective_desktop_empty && !shell.has_fullscreen_app;
            let desktop_morph_t = if self.config.top_bar.enabled
                && ((self.config.top_bar.show_clock && self.config.top_bar.desktop_clock_morph)
                    || fetch_merged)
            {
                self.desktop_clock_state
                    .step_morph(&ctx, want_desktop_morph)
            } else {
                self.desktop_clock_state.morph_t = 0.0;
                0.0
            };

            let clock_morph_t = if self.config.top_bar.enabled
                && self.config.top_bar.show_clock
                && self.config.top_bar.desktop_clock_morph
                && !fullscreen_hide_bar
                && !shell.has_fullscreen_app
            {
                desktop_morph_t
            } else {
                0.0
            };
            let perf_morph_t = if fetch_merged && !fullscreen_hide_bar && !shell.has_fullscreen_app {
                desktop_morph_t
            } else {
                0.0
            };
            self.top_bar_state.clock_morph_t = clock_morph_t;
            self.top_bar_state.perf_morph_t = perf_morph_t;

            if !want_desktop_morph {
                self.desktop_clock_raised = false;
                self.merged_fetch_raised = false;
            }

            if self.config.top_bar.enabled {
                let active_title = self
                    .enforcer
                    .as_ref()
                    .map(|e| e.active_title())
                    .unwrap_or_else(|| "Escritorio".to_string());
                let tb_actions = show_top_bar(
                    &ctx,
                    &self.config.top_bar,
                    &self.config.system.accent_color,
                    &snap,
                    &active_title,
                    &mut self.workspace,
                    logical_screen,
                    theme_mode,
                    self.approved_appbar_rc,
                    ppp,
                    &mut self.top_bar_state,
                    preparing_power,
                    fullscreen_hide_bar,
                );
                let bar_hwnd = self.backend.find_own_window_by_title("Winux Top Bar");
                if let Some(enf) = &self.enforcer {
                    enf.set_topbar_hwnd(bar_hwnd);
                }
                if fullscreen_hide_bar {
                    if let Some(hwnd) = bar_hwnd {
                        self.backend.set_window_visible(hwnd, false);
                    }
                    self.was_fullscreen_hidden = true;
                } else {
                    self.strip_own_overlay_chrome("Winux Top Bar");
                    if self.was_fullscreen_hidden {
                        if let Some(hwnd) = bar_hwnd {
                            self.backend.set_window_visible(hwnd, true);
                        }
                        self.was_fullscreen_hidden = false;
                    }
                    self.sync_appbar(ppp);
                }
                if tb_actions.launcher_clicked {
                    self.rofi.open(self.backend.as_ref());
                }
                if tb_actions.power_clicked && self.active_overlay.is_none() {
                    if self.config.top_bar.confirm_power_action {
                        let anim = self.config.shutdown_fx.animation.clone();
                        self.start_power_overlay(PowerAction::Shutdown, &anim, false, true);
                    } else {
                        let _ = self.primary_screen_size(true);
                        let anim = self.config.shutdown_fx.animation.clone();
                        self.power_menu.open(anim);
                        self.power_menu_was_open = true;
                    }
                }
            } else {
                self.was_fullscreen_hidden = false;
                self.top_bar_state = TopBarRuntimeState::default();
                self.desktop_clock_state.reset();
                if let Some(enf) = &self.enforcer {
                    enf.set_topbar_hwnd(None);
                }
            }

            let clock_visible = show_desktop_clock(
                &ctx,
                &self.config.top_bar,
                logical_screen,
                theme_mode,
                clock_morph_t,
                &mut self.desktop_clock_state,
            );
            if clock_visible {
                self.strip_own_overlay_chrome(DESKTOP_CLOCK_TITLE);
                if want_desktop_morph
                    && !self.desktop_clock_raised
                    && let Some(hwnd) = self.backend.find_own_window_by_title(DESKTOP_CLOCK_TITLE)
                {
                    self.backend.raise_window_non_activating(hwnd);
                    self.desktop_clock_raised = true;
                }
            } else {
                self.desktop_clock_raised = false;
            }

            if self.config.linux_details.winuxfetch_enabled && !shell.has_fullscreen_app {
                let fetch_visible = show_winuxfetch(
                    &ctx,
                    &self.config.linux_details,
                    &self.config.top_bar,
                    &self.config.active_preset,
                    &self.config.system.accent_color,
                    self.stats.static_info(),
                    &snap,
                    logical_screen,
                    theme_mode,
                    fetch_merged,
                    perf_morph_t,
                    &mut self.fetch_state,
                );
                if fetch_visible {
                    self.strip_own_overlay_chrome(WINUXFETCH_TITLE);
                    if fetch_merged
                        && want_desktop_morph
                        && !self.merged_fetch_raised
                        && let Some(hwnd) = self.backend.find_own_window_by_title(WINUXFETCH_TITLE)
                    {
                        self.backend.raise_window_non_activating(hwnd);
                        self.merged_fetch_raised = true;
                    }
                } else {
                    self.merged_fetch_raised = false;
                }
            } else {
                self.fetch_state.reset();
                self.merged_fetch_raised = false;
            }

            if self.config.widgets.any_enabled() && !shell.has_fullscreen_app {
                let active_titles = show_desktop_widgets(
                    &ctx,
                    &self.config.widgets,
                    &self.config.linux_details,
                    &self.config.top_bar,
                    &self.config.system.accent_color,
                    self.stats.static_info(),
                    &snap,
                    logical_screen,
                    theme_mode,
                    &mut self.desktop_widgets_state,
                );
                for title in active_titles {
                    self.strip_own_overlay_chrome(title);
                }
            } else {
                self.desktop_widgets_state.reset_all();
            }
        } else if !self.standalone && !overlay_fullscreen {
            self.was_fullscreen_hidden = false;
            self.desktop_clock_raised = false;
            self.merged_fetch_raised = false;
            self.top_bar_state = TopBarRuntimeState::default();
            self.desktop_clock_state.reset();
            self.fetch_state.reset();
            self.desktop_widgets_state.reset_all();
            if let Some(enf) = &self.enforcer {
                enf.set_topbar_hwnd(None);
            }
        }

        if let Some(cmd) = show_rofi(
            &ctx,
            &mut self.rofi,
            &self.config.linux_details,
            self.backend.as_ref(),
            &self.config.system.accent_color,
            logical_screen,
            theme_mode,
        ) {
            self.handle_rofi_command(&ctx, &cmd);
        }
        if self.rofi.visible {
            self.strip_own_overlay_chrome("Winux Rofi");
        }

        if let Some((action, anim)) =
            show_power_menu(&ctx, &mut self.power_menu, logical_screen, theme_mode)
        {
            let quit_after = self.quit_when_overlay_done;
            self.run_power_sequence(action, &anim, quit_after);
        }
        if self.power_menu.visible {
            self.strip_own_overlay_chrome("Winux Power Menu");
        }

        if let Some(mut overlay) = self.active_overlay.take() {
            if let Some(outcome) = show_shutdown_overlay(
                &ctx,
                &mut overlay,
                self.target_format,
                self.wgpu_render_state.as_ref(),
            ) {
                self.clear_appbar_state();
                self.top_bar_state = TopBarRuntimeState::default();
                self.desktop_clock_state.reset();
                self.fetch_state.reset();
                self.desktop_widgets_state.reset_all();
                self.desktop_clock_raised = false;
                self.merged_fetch_raised = false;
                self.was_fullscreen_hidden = false;
                match outcome {
                    OverlayOutcome::Finished(act) => {
                        if act != PowerAction::Preview && !overlay.was_power_dispatched() {
                            self.backend.execute_power_action(act);
                        }
                        if self.quit_when_overlay_done {
                            self.quitting = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    }
                    OverlayOutcome::Cancelled => {
                        if self.quit_when_overlay_done {
                            self.quitting = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    }
                }
            } else {
                self.active_overlay = Some(overlay);
            }
        }
    }

    fn on_exit(&mut self) {
        self.cleanup();
    }
}
