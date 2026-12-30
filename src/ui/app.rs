use crate::config::{
    export_profile, get_preset_config, import_profile, load_config, save_config, WinuxConfig,
};
use crate::core::hotkeys::{GlobalHotkeyService, HotkeyConfig, HotkeyEvent};
use crate::core::system_stats::SystemStatsService;
use crate::effects::shader::init_gpu_pipeline;
use crate::platform::{PlatformBackend, PowerAction};
use crate::ui::control_center::ControlCenterUi;
use crate::ui::power_menu::{show_power_menu, PowerMenuState};
use crate::ui::rofi_launcher::{show_rofi, RofiState};
use crate::ui::shutdown_overlay::{show_shutdown_overlay, OverlayOutcome, ShutdownOverlayState};
use crate::ui::theme::apply_winux_theme;
use crate::ui::top_bar::show_top_bar;
use crate::ui::winuxfetch::show_winuxfetch;
use eframe::egui::{self, ViewportCommand};
use eframe::wgpu;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum LaunchMode {
    Normal { minimized: bool },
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
    Quit,
}

#[derive(Debug, Clone)]
struct SharedEnforcement {
    cfg: WinuxConfig,
    active_title: String,
}

struct EnforcementWorker {
    shared: Arc<RwLock<SharedEnforcement>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl EnforcementWorker {
    fn start(backend: Arc<dyn PlatformBackend>, initial_cfg: WinuxConfig) -> Self {
        let shared = Arc::new(RwLock::new(SharedEnforcement {
            cfg: initial_cfg,
            active_title: "Escritorio".to_string(),
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let shared_bg = Arc::clone(&shared);
        let stop_bg = Arc::clone(&stop);

        let handle = thread::Builder::new()
            .name("winux-win32-enforcer".to_string())
            .spawn(move || {
                while !stop_bg.load(Ordering::Relaxed) {
                    let cfg_opt = shared_bg.read().ok().map(|g| g.cfg.clone());
                    if let Some(cfg) = cfg_opt {
                        let is_max = backend.has_maximized_window();
                        backend.apply_taskbar_style(&cfg.taskbar, is_max);
                        let ld = &cfg.linux_details;
                        backend.apply_hyprland_borders(
                            ld.hyprland_borders_enabled,
                            &ld.border_color,
                            &ld.inactive_border_color,
                            &ld.window_corners,
                        );
                        backend.apply_picom_opacity(
                            ld.picom_opacity_enabled,
                            ld.inactive_window_opacity,
                        );
                        if cfg.top_bar.enabled {
                            let (_h, title) = backend.get_active_window_info();
                            if !title.is_empty()
                                && let Ok(mut w) = shared_bg.write()
                            {
                                w.active_title = title;
                            }
                        }
                    }
                    for _ in 0..7 {
                        if stop_bg.load(Ordering::Relaxed) {
                            return;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            })
            .ok();

        Self {
            shared,
            stop,
            handle,
        }
    }

    fn update_config(&self, cfg: &WinuxConfig) {
        if let Ok(mut g) = self.shared.write() {
            g.cfg = cfg.clone();
        }
    }

    fn active_title(&self) -> String {
        self.shared
            .read()
            .map(|g| g.active_title.clone())
            .unwrap_or_else(|_| "Escritorio".to_string())
    }
}

impl Drop for EnforcementWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

#[cfg(target_os = "windows")]
mod tray_mod {
    use super::AppEvent;
    use crate::core::icon::generate_winux_icon_rgba;
    use std::sync::mpsc::Sender;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct TrayHolder {
        _tray: TrayIcon,
    }

    pub fn create_tray(tx: Sender<AppEvent>, ctx: eframe::egui::Context) -> Option<TrayHolder> {
        let rgba = generate_winux_icon_rgba(32);
        let icon = Icon::from_rgba(rgba, 32, 32).ok()?;

        let menu = Menu::new();
        let m_open = MenuItem::with_id("open", "Abrir Centro de Control", true, None);
        let m_power = MenuItem::with_id("power", "Menú de Energía Winux", true, None);
        let m_bh = MenuItem::with_id("bh", "Probar Agujero Negro", true, None);
        let m_sn = MenuItem::with_id("sn", "Probar Supernova (v1.1)", true, None);
        let m_rofi = MenuItem::with_id("rofi", "Lanzador rápido (Rofi)", true, None);
        let m_top = MenuItem::with_id("topbar", "Alternar Barra Linux", true, None);
        let m_restore = MenuItem::with_id("restore", "Restaurar barra original", true, None);
        let m_quit = MenuItem::with_id("quit", "Salir de Winux", true, None);

        let _ = menu.append(&m_open);
        let _ = menu.append(&m_power);
        let _ = menu.append(&m_bh);
        let _ = menu.append(&m_sn);
        let _ = menu.append(&m_rofi);
        let _ = menu.append(&m_top);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&m_restore);
        let _ = menu.append(&m_quit);

        let tx_menu = tx.clone();
        let ctx_menu = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |ev: MenuEvent| {
            let mapped = match ev.id().0.as_str() {
                "open" => Some(AppEvent::ShowControlCenter),
                "power" => Some(AppEvent::OpenPowerMenu),
                "bh" => Some(AppEvent::PreviewAnimation("black_hole".to_string())),
                "sn" => Some(AppEvent::PreviewAnimation("supernova".to_string())),
                "rofi" => Some(AppEvent::ToggleRofi),
                "topbar" => Some(AppEvent::ToggleTopBar),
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

        let tray = TrayIconBuilder::new()
            .with_tooltip("Winux v1.1 — Personalización Windows + Linux (GPU)")
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .build()
            .ok()?;

        Some(TrayHolder { _tray: tray })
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
    rx: Receiver<AppEvent>,
    target_format: Option<wgpu::TextureFormat>,

    control_center: ControlCenterUi,
    control_center_visible: bool,
    visibility_dirty: bool,
    workspace: u8,
    rofi: RofiState,
    power_menu: PowerMenuState,
    active_overlay: Option<ShutdownOverlayState>,
    quit_when_overlay_done: bool,
    has_tray: bool,
    appbar_hwnd: Option<isize>,
    quitting: bool,
}

impl WinuxApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        backend: Arc<dyn PlatformBackend>,
        mode: LaunchMode,
    ) -> Self {
        let mut config = load_config(None);
        config.normalize();
        apply_winux_theme(&cc.egui_ctx, &config.system.accent_color);

        let target_format = cc.wgpu_render_state.as_ref().map(|rs| {
            init_gpu_pipeline(rs);
            rs.target_format
        });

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

        let hk_cfg = Self::hotkey_cfg_from(&config);
        let hotkeys = GlobalHotkeyService::start(hk_cfg, hk_tx, cc.egui_ctx.clone());
        let stats = SystemStatsService::start();

        let standalone = !matches!(mode, LaunchMode::Normal { .. });
        let tray = if standalone {
            None
        } else {
            tray_mod::create_tray(tx, cc.egui_ctx.clone())
        };
        let has_tray = tray.is_some();

        let enforcer = if standalone {
            None
        } else {
            Some(EnforcementWorker::start(Arc::clone(&backend), config.clone()))
        };

        let mut app = Self {
            backend,
            config: config.clone(),
            config_path: None,
            stats,
            enforcer,
            hotkeys,
            _tray: tray,
            rx,
            target_format,
            control_center: ControlCenterUi::default(),
            control_center_visible: matches!(mode, LaunchMode::Normal { minimized: false }),
            visibility_dirty: true,
            workspace: 1,
            rofi: RofiState::default(),
            power_menu: PowerMenuState {
                visible: false,
                selected_anim: config.shutdown_fx.animation.clone(),
            },
            active_overlay: None,
            quit_when_overlay_done: standalone,
            has_tray,
            appbar_hwnd: None,
            quitting: false,
        };

        if !standalone {
            app.apply_startup_registry();
        }

        match mode {
            LaunchMode::Preview { animation } => {
                app.run_power_sequence(PowerAction::Preview, &animation, true);
            }
            LaunchMode::PowerMenu => {
                app.power_menu.visible = true;
            }
            LaunchMode::Normal { minimized } => {
                if minimized || app.config.system.start_minimized {
                    app.control_center_visible = false;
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
            intercept_shutdown: cfg.shutdown_fx.intercept_windows_shutdown,
        }
    }

    fn primary_screen_size(&self) -> (f32, f32) {
        self.backend
            .get_monitors()
            .into_iter()
            .find(|m| m.is_primary)
            .map(|m| (m.width.max(640) as f32, m.height.max(360) as f32))
            .unwrap_or((1280.0, 720.0))
    }

    fn sync_appbar(&mut self) {
        if self.config.top_bar.enabled && self.config.top_bar.reserve_screen_space {
            if let Some(hwnd) = self.backend.find_window_by_title("Winux Top Bar") {
                self.backend.register_appbar(
                    hwnd,
                    &self.config.top_bar.position,
                    self.config.top_bar.height + 6,
                );
                self.appbar_hwnd = Some(hwnd);
            }
        } else if let Some(hwnd) = self.appbar_hwnd.take() {
            self.backend.unregister_appbar(hwnd);
        }
    }

    fn apply_startup_registry(&self) {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "Winux.exe".to_string());
        let flag = if self.config.system.start_minimized {
            " --minimized"
        } else {
            ""
        };
        let cmd = format!("\"{exe}\"{flag}");
        self.backend
            .set_startup_enabled(self.config.system.start_with_windows, &cmd);
    }

    fn on_config_changed(&mut self, ctx: &egui::Context, rebuild_theme: bool) {
        self.config.normalize();
        if let Err(e) = save_config(&self.config, self.config_path.as_deref()) {
            self.control_center.show_toast(e);
        }
        if rebuild_theme {
            apply_winux_theme(ctx, &self.config.system.accent_color);
        }
        if let Some(enf) = &self.enforcer {
            enf.update_config(&self.config);
        }
        self.hotkeys.update(Self::hotkey_cfg_from(&self.config));
        self.power_menu.selected_anim = self.config.shutdown_fx.animation.clone();
        self.apply_startup_registry();
        self.sync_appbar();
    }

    fn apply_preset(&mut self, ctx: &egui::Context, key: &str) {
        match get_preset_config(key) {
            Ok(cfg) => {
                self.config = cfg;
                self.on_config_changed(ctx, true);
                self.control_center
                    .show_toast(format!("Perfil aplicado: {key}"));
            }
            Err(e) => self.control_center.show_toast(e),
        }
    }

    fn run_power_sequence(&mut self, action: PowerAction, anim_key: &str, quit_after: bool) {
        let mut fx = self.config.shutdown_fx.clone();
        fx.animation = anim_key.to_string();
        self.quit_when_overlay_done = quit_after;
        self.power_menu.visible = false;
        self.rofi.close();
        self.active_overlay = Some(ShutdownOverlayState::start(fx, action, self.backend.as_ref()));
    }

    fn handle_rofi_command(&mut self, ctx: &egui::Context, payload: &str) {
        if let Some(anim) = payload.strip_prefix("preview:") {
            self.run_power_sequence(PowerAction::Preview, anim, false);
        } else if payload == "power_menu" {
            self.power_menu.selected_anim = self.config.shutdown_fx.animation.clone();
            self.power_menu.visible = true;
        } else if payload == "power:restart" {
            let anim = self.config.shutdown_fx.animation.clone();
            self.run_power_sequence(PowerAction::Restart, &anim, false);
        } else if payload == "power:lock" {
            let anim = self.config.shutdown_fx.animation.clone();
            self.run_power_sequence(PowerAction::Lock, &anim, false);
        } else if payload == "open_config" {
            self.control_center_visible = true;
            self.visibility_dirty = true;
        } else if payload == "toggle_topbar" {
            self.config.top_bar.enabled = !self.config.top_bar.enabled;
            self.on_config_changed(ctx, false);
        } else if payload == "restore_taskbar" {
            self.restore_taskbar_only(ctx);
        }
    }

    fn restore_taskbar_only(&mut self, ctx: &egui::Context) {
        self.config.taskbar.enabled = false;
        self.config.taskbar.style = "default".to_string();
        self.config.taskbar.floating_dock = false;
        self.backend.restore_taskbar();
        self.on_config_changed(ctx, false);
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
                        self.power_menu.selected_anim = self.config.shutdown_fx.animation.clone();
                        self.power_menu.visible = !self.power_menu.visible;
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
                            let top_h = if self.config.top_bar.enabled
                                && !self.config.top_bar.reserve_screen_space
                            {
                                self.config.top_bar.height + 6
                            } else {
                                0
                            };
                            self.backend.tile_foreground_window(
                                dir,
                                self.config.linux_details.tiling_gap,
                                top_h,
                            );
                        }
                    }
                    HotkeyEvent::ShutdownRequested => {
                        let anim = self.config.shutdown_fx.animation.clone();
                        self.run_power_sequence(PowerAction::Preview, &anim, false);
                    }
                },
                AppEvent::ShowControlCenter => {
                    self.control_center_visible = true;
                    self.visibility_dirty = true;
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                AppEvent::OpenPowerMenu => {
                    self.power_menu.selected_anim = self.config.shutdown_fx.animation.clone();
                    self.power_menu.visible = true;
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
                    self.on_config_changed(ctx, false);
                }
                AppEvent::RestoreTaskbar => {
                    self.restore_taskbar_only(ctx);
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
            || self.config.top_bar.enabled
            || self.config.linux_details.winuxfetch_enabled
    }

    fn cleanup(&mut self) {
        self.enforcer = None;
        if let Some(hwnd) = self.appbar_hwnd.take() {
            self.backend.unregister_appbar(hwnd);
        }
        if !self.config.system.keep_changes_on_exit && !self.quit_when_overlay_done {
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

        // Minimize-to-tray when user closes the main Control Center window
        if self.has_tray
            && !self.quitting
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.control_center_visible = false;
            self.visibility_dirty = true;
        }

        if self.visibility_dirty {
            ctx.send_viewport_cmd(ViewportCommand::Visible(self.control_center_visible));
            self.visibility_dirty = false;
        }

        // Ensure overlays continue updating even when Control Center is hidden in tray
        if !self.control_center_visible && self.has_active_child_viewport() {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        }

        // Periodic repaint for live top bar / WinuxFetch telemetry
        if self.config.top_bar.enabled || self.config.linux_details.winuxfetch_enabled {
            ctx.request_repaint_after(Duration::from_millis(1000));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let screen_size = self.primary_screen_size();
        let snap = self.stats.snapshot();

        // Main Control Center window (when visible)
        if self.control_center_visible {
            let actions = self.control_center.render(
                ui,
                &mut self.config,
                self.backend.platform_summary(),
            );
            if actions.config_changed {
                self.on_config_changed(&ctx, actions.accent_changed);
            }
            if let Some(key) = actions.apply_preset {
                self.apply_preset(&ctx, &key);
            }
            if let Some(anim) = actions.preview_animation {
                self.run_power_sequence(PowerAction::Preview, &anim, false);
            }
            if actions.open_power_menu {
                self.power_menu.selected_anim = self.config.shutdown_fx.animation.clone();
                self.power_menu.visible = true;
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
        }

        // Floating Linux Top Bar (hidden during fullscreen shutdown FX)
        if self.config.top_bar.enabled && self.active_overlay.is_none() {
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
                screen_size,
            );
            if tb_actions.launcher_clicked {
                self.rofi.open(self.backend.as_ref());
            }
            if tb_actions.power_clicked {
                self.power_menu.selected_anim = self.config.shutdown_fx.animation.clone();
                self.power_menu.visible = true;
            }
            self.sync_appbar();
        }

        // WinuxFetch Desktop HUD (hidden during fullscreen shutdown FX)
        if self.config.linux_details.winuxfetch_enabled && self.active_overlay.is_none() {
            show_winuxfetch(
                &ctx,
                &self.config.linux_details,
                &self.config.active_preset,
                &self.config.system.accent_color,
                self.stats.static_info(),
                &snap,
                screen_size,
            );
        }

        // Rofi Launcher
        if let Some(cmd) = show_rofi(
            &ctx,
            &mut self.rofi,
            self.backend.as_ref(),
            &self.config.system.accent_color,
            screen_size,
        ) {
            self.handle_rofi_command(&ctx, &cmd);
        }

        // Power Menu Overlay
        if let Some((action, anim)) = show_power_menu(&ctx, &mut self.power_menu, screen_size) {
            let quit_after = self.quit_when_overlay_done;
            self.run_power_sequence(action, &anim, quit_after);
        }

        // Fullscreen Shutdown FX Overlay (WGSL GPU / Rayon CPU / Systemd TTY)
        if let Some(mut overlay) = self.active_overlay.take() {
            if let Some(outcome) = show_shutdown_overlay(&ctx, &mut overlay, self.target_format) {
                match outcome {
                    OverlayOutcome::Finished(act) => {
                        if act != PowerAction::Preview {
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
