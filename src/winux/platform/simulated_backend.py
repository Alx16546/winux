from __future__ import annotations

import logging
import shutil
import subprocess
from dataclasses import dataclass, field

from winux.config import TaskbarConfig
from winux.platform.base import AppEntry, PlatformBackend, PowerAction

log = logging.getLogger(__name__)


@dataclass
class SimulatedState:
    last_taskbar_config: TaskbarConfig | None = None
    last_has_maximized: bool = False
    registry_keys_applied: list[str] = field(default_factory=list)
    borders_enabled: bool = False
    border_active_color: str = ""
    border_inactive_color: str = ""
    window_corners: str = "default"
    picom_enabled: bool = False
    inactive_opacity_percent: int = 100
    last_tiled_direction: str = ""
    power_actions: list[PowerAction] = field(default_factory=list)
    startup_enabled: bool = False
    startup_command: str = ""
    registered_appbars: dict[int, tuple[str, int]] = field(default_factory=dict)
    restored_taskbar_count: int = 0
    restored_effects_count: int = 0


class SimulatedBackend(PlatformBackend):
    """Cross-platform simulation backend for safe Linux/macOS preview and testing."""

    def __init__(self) -> None:
        self.state = SimulatedState()

    @property
    def is_windows(self) -> bool:
        return False

    @property
    def platform_summary(self) -> str:
        return "Modo Vista Previa (Simulado)"

    def apply_taskbar_style(
        self, config: TaskbarConfig, has_maximized_window: bool
    ) -> None:
        self.state.last_taskbar_config = config
        self.state.last_has_maximized = has_maximized_window

    def apply_taskbar_registry(self, config: TaskbarConfig) -> list[str]:
        keys = [
            "TaskbarAl",
            "TaskbarSi",
            "ShowTaskViewButton",
            "TaskbarDa",
            "ShowSecondsInSystemClock",
            "SearchboxTaskbarMode",
        ]
        self.state.registry_keys_applied = list(keys)
        return keys

    def restore_taskbar(self) -> None:
        self.state.last_taskbar_config = None
        self.state.restored_taskbar_count += 1

    def restart_explorer(self) -> bool:
        log.info("[Simulado] Reiniciando explorer.exe")
        return True

    def has_maximized_window(self) -> bool:
        return False

    def get_active_window_info(self) -> tuple[int, str]:
        return 1, "Winux — Centro de Control"

    def apply_hyprland_borders(
        self,
        enabled: bool,
        active_color: str,
        inactive_color: str,
        corners: str,
    ) -> None:
        self.state.borders_enabled = enabled
        self.state.border_active_color = active_color
        self.state.border_inactive_color = inactive_color
        self.state.window_corners = corners

    def apply_picom_opacity(
        self, enabled: bool, inactive_opacity_percent: int
    ) -> None:
        self.state.picom_enabled = enabled
        self.state.inactive_opacity_percent = inactive_opacity_percent

    def restore_window_effects(self) -> None:
        self.state.borders_enabled = False
        self.state.picom_enabled = False
        self.state.restored_effects_count += 1

    def tile_foreground_window(
        self, direction: str, gap: int, top_bar_height: int
    ) -> bool:
        self.state.last_tiled_direction = direction
        log.info(
            "[Simulado] Tiling ventana %s (gap=%d, top_bar=%d)",
            direction,
            gap,
            top_bar_height,
        )
        return True

    def execute_power_action(self, action: PowerAction) -> bool:
        self.state.power_actions.append(action)
        log.info("[Simulado] Acción de energía: %s (sin efecto real)", action.value)
        return True

    def set_startup_enabled(self, enabled: bool, command: str) -> bool:
        self.state.startup_enabled = enabled
        self.state.startup_command = command
        return True

    def create_desktop_power_shortcut(self, shortcut_name: str) -> tuple[bool, str]:
        return (
            True,
            f"Simulado: acceso directo '{shortcut_name}.lnk' listo (solo se crea en Windows).",
        )

    def list_installed_apps(self) -> list[AppEntry]:
        return [
            AppEntry("Windows Terminal", "wt.exe", "Terminal", "term"),
            AppEntry("Explorador de archivos", "explorer.exe", "Sistema", "folder"),
            AppEntry("Visual Studio Code", "code", "Desarrollo", "code"),
            AppEntry("Navegador Web", "firefox", "Internet", "web"),
            AppEntry("Calculadora", "calc.exe", "Sistema", "calc"),
            AppEntry("Bloc de notas", "notepad.exe", "Sistema", "edit"),
            AppEntry("Administrador de tareas", "taskmgr.exe", "Sistema", "cpu"),
            AppEntry("Configuración", "ms-settings:", "Sistema", "settings"),
            AppEntry("Discord", "discord", "Social", "chat"),
            AppEntry("Spotify", "spotify", "Multimedia", "music"),
            AppEntry("Steam", "steam", "Juegos", "game"),
            AppEntry("OBS Studio", "obs", "Multimedia", "video"),
            AppEntry("PowerShell", "powershell.exe", "Terminal", "term"),
            AppEntry("Git Bash", "git-bash", "Desarrollo", "term"),
        ]

    def launch_app(self, target: str) -> bool:
        exe = shutil.which(target)
        if exe:
            try:
                subprocess.Popen([exe])
                return True
            except OSError:
                return False
        log.info("[Simulado] Lanzando app: %s", target)
        return True

    def register_appbar(self, hwnd: int, edge: str, height: int) -> bool:
        self.state.registered_appbars[hwnd] = (edge, height)
        return True

    def unregister_appbar(self, hwnd: int) -> bool:
        return self.state.registered_appbars.pop(hwnd, None) is not None
