from __future__ import annotations

from abc import ABC, abstractmethod
from dataclasses import dataclass
from enum import Enum

from winux.config import TaskbarConfig


class PowerAction(Enum):
    SHUTDOWN = "shutdown"
    RESTART = "restart"
    SLEEP = "sleep"
    LOCK = "lock"
    LOGOUT = "logout"
    PREVIEW = "preview"


@dataclass(frozen=True)
class AppEntry:
    name: str
    target: str
    category: str = "Aplicación"
    icon_hint: str = "app"


class PlatformBackend(ABC):
    """Abstract OS integration layer implemented by Win32 and Simulated backends."""

    @property
    @abstractmethod
    def is_windows(self) -> bool:
        ...

    @property
    @abstractmethod
    def platform_summary(self) -> str:
        ...

    @abstractmethod
    def apply_taskbar_style(
        self, config: TaskbarConfig, has_maximized_window: bool
    ) -> None:
        ...

    @abstractmethod
    def apply_taskbar_registry(self, config: TaskbarConfig) -> list[str]:
        ...

    @abstractmethod
    def restore_taskbar(self) -> None:
        ...

    @abstractmethod
    def restart_explorer(self) -> bool:
        ...

    @abstractmethod
    def has_maximized_window(self) -> bool:
        ...

    @abstractmethod
    def get_active_window_info(self) -> tuple[int, str]:
        ...

    @abstractmethod
    def apply_hyprland_borders(
        self,
        enabled: bool,
        active_color: str,
        inactive_color: str,
        corners: str,
    ) -> None:
        ...

    @abstractmethod
    def apply_picom_opacity(
        self,
        enabled: bool,
        inactive_opacity_percent: int,
    ) -> None:
        ...

    @abstractmethod
    def restore_window_effects(self) -> None:
        ...

    @abstractmethod
    def tile_foreground_window(
        self, direction: str, gap: int, top_bar_height: int
    ) -> bool:
        ...

    @abstractmethod
    def execute_power_action(self, action: PowerAction) -> bool:
        ...

    @abstractmethod
    def set_startup_enabled(self, enabled: bool, command: str) -> bool:
        ...

    @abstractmethod
    def create_desktop_power_shortcut(self, shortcut_name: str) -> tuple[bool, str]:
        ...

    @abstractmethod
    def list_installed_apps(self) -> list[AppEntry]:
        ...

    @abstractmethod
    def launch_app(self, target: str) -> bool:
        ...

    @abstractmethod
    def register_appbar(self, hwnd: int, edge: str, height: int) -> bool:
        ...

    @abstractmethod
    def unregister_appbar(self, hwnd: int) -> bool:
        ...
