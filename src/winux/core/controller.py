from __future__ import annotations

import copy
import sys
from pathlib import Path

from PySide6.QtCore import QObject, QTimer
from PySide6.QtWidgets import QApplication

from winux.config import (
    WinuxConfig,
    export_profile,
    get_preset_config,
    import_profile,
    load_config,
    save_config,
)
from winux.core.hotkeys import (
    GlobalHotkeyManager,
    HotkeyDispatcher,
    WindowsEventFilter,
)
from winux.core.system_stats import SystemStatsProvider
from winux.effects.overlay import ShutdownOverlay
from winux.platform import PlatformBackend, PowerAction, create_backend
from winux.ui.control_center import ControlCenterWindow
from winux.ui.power_menu import PowerMenuOverlay
from winux.ui.rofi_launcher import RofiLauncher
from winux.ui.top_bar import LinuxTopBar
from winux.ui.tray import WinuxTrayIcon
from winux.ui.winuxfetch_widget import WinuxFetchWidget


class WinuxController(QObject):
    """Central coordinator wiring config, backend, hotkeys, overlays, and UI."""

    def __init__(
        self,
        app: QApplication,
        backend: PlatformBackend | None = None,
        config_path: Path | None = None,
        enable_tray: bool = True,
    ) -> None:
        super().__init__()
        self.app = app
        self.backend = backend or create_backend()
        self._config_path = config_path
        self.config: WinuxConfig = load_config(config_path)
        self.stats = SystemStatsProvider()

        self._hotkeys = GlobalHotkeyManager()
        self._dispatcher = HotkeyDispatcher()
        self._event_filter = WindowsEventFilter(
            self._dispatcher,
            intercept_shutdown=self.config.shutdown_fx.intercept_windows_shutdown,
        )
        self._dispatcher.power_menu_triggered.connect(self.open_power_menu)
        self._dispatcher.rofi_triggered.connect(self.toggle_rofi)
        self._dispatcher.tile_triggered.connect(self._on_tile_hotkey)
        self._dispatcher.shutdown_session_requested.connect(
            lambda: self.preview_animation(self.config.shutdown_fx.animation)
        )
        if self.backend.is_windows:
            self.app.installNativeEventFilter(self._event_filter)

        # Overlays & UI (created lazily or ready immediately)
        self.top_bar = LinuxTopBar(
            self.config.top_bar, self.config.system.accent_color, self.stats
        )
        self.top_bar.power_clicked.connect(self.open_power_menu)
        self.top_bar.launcher_clicked.connect(self.toggle_rofi)

        self.winuxfetch = WinuxFetchWidget(
            self.config.linux_details,
            self.config.active_preset,
            self.config.system.accent_color,
            self.stats,
        )
        self.rofi = RofiLauncher(self.backend, self.config.system.accent_color)
        self.rofi.command_triggered.connect(self._handle_rofi_command)

        self.power_menu = PowerMenuOverlay(self.config.shutdown_fx.animation)
        self.power_menu.action_selected.connect(self.run_power_sequence)

        self.control_center: ControlCenterWindow | None = None
        self.tray: WinuxTrayIcon | None = None
        self._active_overlay: ShutdownOverlay | None = None

        if enable_tray:
            self.tray = WinuxTrayIcon(self)

        # Periodic taskbar & window effect enforcement timers
        self._taskbar_timer = QTimer(self)
        self._taskbar_timer.setInterval(350)
        self._taskbar_timer.timeout.connect(self._tick_taskbar)

        self._window_fx_timer = QTimer(self)
        self._window_fx_timer.setInterval(300)
        self._window_fx_timer.timeout.connect(self._tick_window_effects)

    def start(self, minimized: bool = False) -> None:
        if self.tray is not None:
            self.tray.show()
        self.apply_all()
        self._taskbar_timer.start()
        self._window_fx_timer.start()
        if not minimized:
            self.show_control_center()

    def show_control_center(self) -> ControlCenterWindow:
        if self.control_center is None:
            self.control_center = ControlCenterWindow(self)
        self.control_center.sync_from_config(self.config)
        self.control_center.show()
        self.control_center.raise_()
        self.control_center.activateWindow()
        return self.control_center

    def on_config_changed(self) -> None:
        save_config(self.config, self._config_path)
        self.apply_all()

    def apply_all(self) -> None:
        cfg = self.config
        self._event_filter.intercept_shutdown = cfg.shutdown_fx.intercept_windows_shutdown

        # Top Bar
        self.top_bar.apply_config(cfg.top_bar, cfg.system.accent_color)
        if cfg.top_bar.enabled:
            self.top_bar.show()
            if cfg.top_bar.reserve_screen_space:
                self.backend.register_appbar(
                    int(self.top_bar.winId()), cfg.top_bar.position, cfg.top_bar.height + 6
                )
            else:
                self.backend.unregister_appbar(int(self.top_bar.winId()))
        else:
            self.backend.unregister_appbar(int(self.top_bar.winId()))
            self.top_bar.hide()

        # WinuxFetch HUD
        self.winuxfetch.apply_config(
            cfg.linux_details, cfg.active_preset, cfg.system.accent_color
        )
        if cfg.linux_details.winuxfetch_enabled:
            self.winuxfetch.show()
        else:
            self.winuxfetch.hide()

        # Rofi & Power menu accents
        self.rofi.set_accent_color(cfg.system.accent_color)
        self.power_menu.set_default_animation(cfg.shutdown_fx.animation)

        # Immediate taskbar & window FX ticks
        self._tick_taskbar()
        self._tick_window_effects()

        # Hotkeys & Startup
        self._hotkeys.register_all(
            power_hotkey=cfg.shutdown_fx.power_menu_hotkey,
            rofi_enabled=cfg.linux_details.rofi_enabled,
            rofi_hotkey=cfg.linux_details.rofi_hotkey,
            tiling_enabled=cfg.linux_details.tiling_enabled,
        )
        self.backend.set_startup_enabled(
            cfg.system.start_with_windows, self._build_startup_command()
        )

    def _build_startup_command(self) -> str:
        flag = " --minimized" if self.config.system.start_minimized else ""
        if getattr(sys, "frozen", False):
            return f'"{sys.executable}"{flag}'
        return f'"{sys.executable}" -m winux{flag}'

    def _tick_taskbar(self) -> None:
        is_max = self.backend.has_maximized_window()
        self.backend.apply_taskbar_style(self.config.taskbar, is_max)

    def _tick_window_effects(self) -> None:
        ld = self.config.linux_details
        self.backend.apply_hyprland_borders(
            ld.hyprland_borders_enabled,
            ld.border_color,
            ld.inactive_border_color,
            ld.window_corners,
        )
        self.backend.apply_picom_opacity(
            ld.picom_opacity_enabled, ld.inactive_window_opacity
        )
        if self.config.top_bar.enabled:
            _, title = self.backend.get_active_window_info()
            self.top_bar.set_active_window_title(title)

    def _on_tile_hotkey(self, direction: str) -> None:
        if not self.config.linux_details.tiling_enabled:
            return
        top_h = self.config.top_bar.height + 6 if (
            self.config.top_bar.enabled and not self.config.top_bar.reserve_screen_space
        ) else 0
        self.backend.tile_foreground_window(
            direction, self.config.linux_details.tiling_gap, top_h
        )

    def apply_preset(self, preset_key: str) -> None:
        self.config = get_preset_config(preset_key)
        save_config(self.config, self._config_path)
        self.apply_all()
        if self.control_center is not None:
            self.control_center.sync_from_config(self.config)

    def apply_taskbar_registry_changes(self) -> list[str]:
        return self.backend.apply_taskbar_registry(self.config.taskbar)

    def restore_taskbar_only(self) -> None:
        self.config.taskbar.enabled = False
        self.config.taskbar.style = "default"
        self.config.taskbar.floating_dock = False
        self.backend.restore_taskbar()
        save_config(self.config, self._config_path)
        if self.control_center is not None:
            self.control_center.sync_from_config(self.config)

    def restore_all_windows_defaults(self) -> None:
        self.apply_preset("windows_classic")
        self.backend.restore_taskbar()
        self.backend.restore_window_effects()

    def export_current_profile(self, path: Path) -> Path:
        return export_profile(self.config, path)

    def import_and_apply_profile(self, path: Path) -> None:
        self.config = import_profile(path)
        save_config(self.config, self._config_path)
        self.apply_all()
        if self.control_center is not None:
            self.control_center.sync_from_config(self.config)

    def open_power_menu(self) -> None:
        self.power_menu.set_default_animation(self.config.shutdown_fx.animation)
        self.power_menu.showFullScreen()
        self.power_menu.raise_()
        self.power_menu.activateWindow()
        self.power_menu.setFocus()

    def toggle_rofi(self) -> None:
        if self.rofi.isVisible():
            self.rofi.hide()
        else:
            self.rofi.show_centered()

    def toggle_top_bar(self) -> None:
        self.config.top_bar.enabled = not self.config.top_bar.enabled
        self.on_config_changed()
        if self.control_center is not None:
            self.control_center.sync_from_config(self.config)

    def preview_animation(self, animation_key: str | None = None) -> None:
        self.run_power_sequence(
            PowerAction.PREVIEW, animation_key or self.config.shutdown_fx.animation
        )

    def run_power_sequence(
        self,
        action: PowerAction,
        animation_key: str,
        quit_when_done: bool = False,
    ) -> None:
        fx = copy.deepcopy(self.config.shutdown_fx)
        fx.animation = animation_key
        overlay = ShutdownOverlay(fx, action=action)
        self._active_overlay = overlay

        def _on_done(act: PowerAction) -> None:
            self._active_overlay = None
            if act != PowerAction.PREVIEW:
                self.backend.execute_power_action(act)
            if quit_when_done:
                self.quit_app()

        def _on_cancel() -> None:
            self._active_overlay = None
            if quit_when_done:
                self.quit_app()

        overlay.finished_action.connect(_on_done)
        overlay.cancelled.connect(_on_cancel)
        overlay.start()

    def _handle_rofi_command(self, payload: str) -> None:
        if payload.startswith("preview:"):
            self.preview_animation(payload.split(":", 1)[1])
        elif payload == "power_menu":
            self.open_power_menu()
        elif payload == "power:restart":
            self.run_power_sequence(PowerAction.RESTART, self.config.shutdown_fx.animation)
        elif payload == "power:lock":
            self.run_power_sequence(PowerAction.LOCK, self.config.shutdown_fx.animation)
        elif payload == "open_config":
            self.show_control_center()
        elif payload == "toggle_topbar":
            self.toggle_top_bar()
        elif payload == "restore_taskbar":
            self.restore_taskbar_only()

    def cleanup_on_exit(self) -> None:
        self._taskbar_timer.stop()
        self._window_fx_timer.stop()
        self._hotkeys.unregister_all()
        self.backend.unregister_appbar(int(self.top_bar.winId()))
        if not self.config.system.keep_changes_on_exit:
            self.backend.restore_taskbar()
            self.backend.restore_window_effects()

    def quit_app(self) -> None:
        self.cleanup_on_exit()
        self.app.quit()
