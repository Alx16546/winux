from __future__ import annotations

import copy
import json
import os
import re
import sys
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Any

HEX_COLOR_RE = re.compile(r"^#[0-9a-fA-F]{6}$")

VALID_ANIMATIONS = (
    "black_hole",
    "systemd_linux",
    "crt_tv",
    "matrix_dissolve",
    "glitch_vortex",
)
VALID_BH_PALETTES = ("interstellar", "cosmic_violet", "blue_star", "crimson")
VALID_ORIGINS = ("center", "cursor")
VALID_DISTROS = (
    "Winux OS",
    "Arch Linux",
    "Ubuntu 24.04",
    "Fedora Workstation",
    "Debian GNU/Linux",
)
VALID_TASKBAR_STYLES = ("default", "transparent", "blur", "acrylic", "solid", "hidden")
VALID_MAXIMIZED_STYLES = ("default", "blur", "acrylic", "solid")
VALID_ALIGNMENTS = ("center", "left")
VALID_SIZES = ("small", "normal", "large")
VALID_TOPBAR_STYLES = ("floating_pill", "full_bar", "islands")
VALID_TOPBAR_POSITIONS = ("top", "bottom")
VALID_CORNERS = ("default", "round", "round_small", "square")
VALID_FETCH_POSITIONS = ("top_right", "top_left", "bottom_right", "bottom_left")


def _clamp_int(value: Any, low: int, high: int, default: int) -> int:
    try:
        n = int(value)
    except (TypeError, ValueError):
        return default
    return max(low, min(high, n))


def _clamp_float(value: Any, low: float, high: float, default: float) -> float:
    try:
        f = float(value)
    except (TypeError, ValueError):
        return default
    if f != f:  # NaN
        return default
    return max(low, min(high, f))


def _choice(value: Any, allowed: tuple[str, ...], default: str) -> str:
    if isinstance(value, str) and value in allowed:
        return value
    return default


def _hex_color(value: Any, default: str) -> str:
    if isinstance(value, str):
        candidate = value.strip()
        if HEX_COLOR_RE.match(candidate):
            return candidate.lower()
    return default


def _bool(value: Any, default: bool) -> bool:
    if isinstance(value, bool):
        return value
    if isinstance(value, (int, float)):
        return bool(value)
    if isinstance(value, str):
        lower = value.strip().lower()
        if lower in ("true", "1", "yes", "si", "on"):
            return True
        if lower in ("false", "0", "no", "off"):
            return False
    return default


def _str(value: Any, default: str) -> str:
    if isinstance(value, str) and value.strip():
        return value.strip()
    return default


@dataclass
class ShutdownFxConfig:
    animation: str = "black_hole"
    black_hole_palette: str = "interstellar"
    duration_seconds: float = 3.2
    intensity: float = 1.2
    origin: str = "center"
    play_sound: bool = True
    systemd_distro: str = "Arch Linux"
    intercept_windows_shutdown: bool = False
    power_menu_hotkey: str = "Ctrl+Alt+P"

    def normalize(self) -> "ShutdownFxConfig":
        self.animation = _choice(self.animation, VALID_ANIMATIONS, "black_hole")
        self.black_hole_palette = _choice(
            self.black_hole_palette, VALID_BH_PALETTES, "interstellar"
        )
        self.duration_seconds = _clamp_float(self.duration_seconds, 1.5, 6.0, 3.2)
        self.intensity = _clamp_float(self.intensity, 0.5, 2.0, 1.2)
        self.origin = _choice(self.origin, VALID_ORIGINS, "center")
        self.play_sound = _bool(self.play_sound, True)
        self.systemd_distro = _choice(self.systemd_distro, VALID_DISTROS, "Arch Linux")
        self.intercept_windows_shutdown = _bool(self.intercept_windows_shutdown, False)
        self.power_menu_hotkey = _str(self.power_menu_hotkey, "Ctrl+Alt+P")
        return self


@dataclass
class TaskbarConfig:
    enabled: bool = True
    style: str = "acrylic"
    dynamic_on_maximize: bool = True
    maximized_style: str = "solid"
    color: str = "#11111b"
    opacity: int = 185
    floating_dock: bool = False
    dock_margin_percent: int = 12
    dock_corner_radius: int = 16
    alignment: str = "center"
    size: str = "normal"
    auto_hide: bool = False
    hide_search: bool = False
    hide_task_view: bool = False
    hide_widgets: bool = False
    show_clock_seconds: bool = False

    def normalize(self) -> "TaskbarConfig":
        self.enabled = _bool(self.enabled, True)
        self.style = _choice(self.style, VALID_TASKBAR_STYLES, "acrylic")
        self.dynamic_on_maximize = _bool(self.dynamic_on_maximize, True)
        self.maximized_style = _choice(
            self.maximized_style, VALID_MAXIMIZED_STYLES, "solid"
        )
        self.color = _hex_color(self.color, "#11111b")
        self.opacity = _clamp_int(self.opacity, 0, 255, 185)
        self.floating_dock = _bool(self.floating_dock, False)
        self.dock_margin_percent = _clamp_int(self.dock_margin_percent, 0, 30, 12)
        self.dock_corner_radius = _clamp_int(self.dock_corner_radius, 0, 28, 16)
        self.alignment = _choice(self.alignment, VALID_ALIGNMENTS, "center")
        self.size = _choice(self.size, VALID_SIZES, "normal")
        self.auto_hide = _bool(self.auto_hide, False)
        self.hide_search = _bool(self.hide_search, False)
        self.hide_task_view = _bool(self.hide_task_view, False)
        self.hide_widgets = _bool(self.hide_widgets, False)
        self.show_clock_seconds = _bool(self.show_clock_seconds, False)
        return self


@dataclass
class TopBarConfig:
    enabled: bool = False
    style: str = "floating_pill"
    position: str = "top"
    height: int = 34
    opacity: int = 215
    reserve_screen_space: bool = False
    show_workspaces: bool = True
    show_active_window: bool = True
    show_clock: bool = True
    show_cpu: bool = True
    show_ram: bool = True
    show_network: bool = True
    show_battery: bool = True
    show_power_button: bool = True

    def normalize(self) -> "TopBarConfig":
        self.enabled = _bool(self.enabled, False)
        self.style = _choice(self.style, VALID_TOPBAR_STYLES, "floating_pill")
        self.position = _choice(self.position, VALID_TOPBAR_POSITIONS, "top")
        self.height = _clamp_int(self.height, 28, 44, 34)
        self.opacity = _clamp_int(self.opacity, 60, 255, 215)
        self.reserve_screen_space = _bool(self.reserve_screen_space, False)
        self.show_workspaces = _bool(self.show_workspaces, True)
        self.show_active_window = _bool(self.show_active_window, True)
        self.show_clock = _bool(self.show_clock, True)
        self.show_cpu = _bool(self.show_cpu, True)
        self.show_ram = _bool(self.show_ram, True)
        self.show_network = _bool(self.show_network, True)
        self.show_battery = _bool(self.show_battery, True)
        self.show_power_button = _bool(self.show_power_button, True)
        return self


@dataclass
class LinuxDetailsConfig:
    rofi_enabled: bool = True
    rofi_hotkey: str = "Alt+Space"
    hyprland_borders_enabled: bool = False
    border_color: str = "#7c5cff"
    inactive_border_color: str = "#2a2f45"
    window_corners: str = "round"
    picom_opacity_enabled: bool = False
    inactive_window_opacity: int = 92
    tiling_enabled: bool = False
    tiling_gap: int = 12
    winuxfetch_enabled: bool = False
    winuxfetch_position: str = "top_right"
    winuxfetch_opacity: int = 205
    winuxfetch_click_through: bool = False

    def normalize(self) -> "LinuxDetailsConfig":
        self.rofi_enabled = _bool(self.rofi_enabled, True)
        self.rofi_hotkey = _str(self.rofi_hotkey, "Alt+Space")
        self.hyprland_borders_enabled = _bool(self.hyprland_borders_enabled, False)
        self.border_color = _hex_color(self.border_color, "#7c5cff")
        self.inactive_border_color = _hex_color(self.inactive_border_color, "#2a2f45")
        self.window_corners = _choice(self.window_corners, VALID_CORNERS, "round")
        self.picom_opacity_enabled = _bool(self.picom_opacity_enabled, False)
        self.inactive_window_opacity = _clamp_int(
            self.inactive_window_opacity, 70, 100, 92
        )
        self.tiling_enabled = _bool(self.tiling_enabled, False)
        self.tiling_gap = _clamp_int(self.tiling_gap, 0, 28, 12)
        self.winuxfetch_enabled = _bool(self.winuxfetch_enabled, False)
        self.winuxfetch_position = _choice(
            self.winuxfetch_position, VALID_FETCH_POSITIONS, "top_right"
        )
        self.winuxfetch_opacity = _clamp_int(self.winuxfetch_opacity, 80, 255, 205)
        self.winuxfetch_click_through = _bool(self.winuxfetch_click_through, False)
        return self


@dataclass
class SystemConfig:
    accent_color: str = "#7c5cff"
    start_with_windows: bool = False
    start_minimized: bool = False
    keep_changes_on_exit: bool = False

    def normalize(self) -> "SystemConfig":
        self.accent_color = _hex_color(self.accent_color, "#7c5cff")
        self.start_with_windows = _bool(self.start_with_windows, False)
        self.start_minimized = _bool(self.start_minimized, False)
        self.keep_changes_on_exit = _bool(self.keep_changes_on_exit, False)
        return self


@dataclass
class WinuxConfig:
    active_preset: str = "cosmic_black_hole"
    shutdown_fx: ShutdownFxConfig = field(default_factory=ShutdownFxConfig)
    taskbar: TaskbarConfig = field(default_factory=TaskbarConfig)
    top_bar: TopBarConfig = field(default_factory=TopBarConfig)
    linux_details: LinuxDetailsConfig = field(default_factory=LinuxDetailsConfig)
    system: SystemConfig = field(default_factory=SystemConfig)

    def normalize(self) -> "WinuxConfig":
        self.active_preset = _str(self.active_preset, "custom")
        self.shutdown_fx.normalize()
        self.taskbar.normalize()
        self.top_bar.normalize()
        self.linux_details.normalize()
        self.system.normalize()
        return self

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, data: dict[str, Any] | None) -> "WinuxConfig":
        if not isinstance(data, dict):
            return cls().normalize()

        def _build(dc_cls: Any, raw: Any) -> Any:
            if not isinstance(raw, dict):
                return dc_cls()
            valid_keys = set(dc_cls.__dataclass_fields__.keys())
            filtered = {k: v for k, v in raw.items() if k in valid_keys}
            return dc_cls(**filtered)

        cfg = cls(
            active_preset=data.get("active_preset", "custom"),
            shutdown_fx=_build(ShutdownFxConfig, data.get("shutdown_fx")),
            taskbar=_build(TaskbarConfig, data.get("taskbar")),
            top_bar=_build(TopBarConfig, data.get("top_bar")),
            linux_details=_build(LinuxDetailsConfig, data.get("linux_details")),
            system=_build(SystemConfig, data.get("system")),
        )
        return cfg.normalize()

    def clone(self) -> "WinuxConfig":
        return copy.deepcopy(self)


def get_config_dir() -> Path:
    if sys.platform == "win32":
        appdata = os.environ.get("APPDATA")
        if appdata:
            return Path(appdata) / "Winux"
    return Path.home() / ".config" / "winux"


def get_default_config_path() -> Path:
    return get_config_dir() / "config.json"


def get_backup_state_path() -> Path:
    return get_config_dir() / "backup_state.json"


def load_config(path: Path | None = None) -> WinuxConfig:
    target = path or get_default_config_path()
    if not target.exists():
        return WinuxConfig().normalize()
    try:
        raw = json.loads(target.read_text(encoding="utf-8"))
        return WinuxConfig.from_dict(raw)
    except (OSError, json.JSONDecodeError, TypeError):
        return WinuxConfig().normalize()


def save_config(cfg: WinuxConfig, path: Path | None = None) -> Path:
    target = path or get_default_config_path()
    cfg.normalize()
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(
        json.dumps(cfg.to_dict(), indent=2, ensure_ascii=False),
        encoding="utf-8",
    )
    return target


def export_profile(cfg: WinuxConfig, path: Path) -> Path:
    return save_config(cfg, path)


def import_profile(path: Path) -> WinuxConfig:
    raw = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(raw, dict):
        raise ValueError("El archivo de perfil no contiene un objeto JSON válido.")
    return WinuxConfig.from_dict(raw)


@dataclass(frozen=True)
class PresetMeta:
    key: str
    name: str
    subtitle: str
    colors: tuple[str, str, str]
    config: WinuxConfig


def _make_presets() -> dict[str, PresetMeta]:
    return {
        "windows_classic": PresetMeta(
            key="windows_classic",
            name="Windows Clásico / Restaurar",
            subtitle="Estilo limpio de fábrica sin barras ni efectos extra",
            colors=("#0078d4", "#1f2937", "#60a5fa"),
            config=WinuxConfig(
                active_preset="windows_classic",
                shutdown_fx=ShutdownFxConfig(
                    animation="black_hole",
                    black_hole_palette="blue_star",
                    duration_seconds=2.8,
                    intensity=1.0,
                ),
                taskbar=TaskbarConfig(
                    enabled=False,
                    style="default",
                    dynamic_on_maximize=False,
                    floating_dock=False,
                    alignment="center",
                    hide_search=False,
                    hide_task_view=False,
                    hide_widgets=False,
                ),
                top_bar=TopBarConfig(enabled=False),
                linux_details=LinuxDetailsConfig(
                    rofi_enabled=True,
                    hyprland_borders_enabled=False,
                    picom_opacity_enabled=False,
                    tiling_enabled=False,
                    winuxfetch_enabled=False,
                    window_corners="default",
                ),
                system=SystemConfig(accent_color="#3b82f6"),
            ),
        ),
        "cosmic_black_hole": PresetMeta(
            key="cosmic_black_hole",
            name="Agujero Negro Cósmico",
            subtitle="Gargantúa dorado, dock acrílico y lanzador Rofi",
            colors=("#f59e0b", "#7c5cff", "#0d0f18"),
            config=WinuxConfig(
                active_preset="cosmic_black_hole",
                shutdown_fx=ShutdownFxConfig(
                    animation="black_hole",
                    black_hole_palette="interstellar",
                    duration_seconds=3.4,
                    intensity=1.35,
                    play_sound=True,
                ),
                taskbar=TaskbarConfig(
                    enabled=True,
                    style="acrylic",
                    dynamic_on_maximize=True,
                    maximized_style="solid",
                    color="#11111b",
                    opacity=175,
                    floating_dock=True,
                    dock_margin_percent=12,
                    dock_corner_radius=18,
                    alignment="center",
                    hide_widgets=True,
                ),
                top_bar=TopBarConfig(
                    enabled=True,
                    style="floating_pill",
                    position="top",
                    height=34,
                    opacity=205,
                ),
                linux_details=LinuxDetailsConfig(
                    rofi_enabled=True,
                    hyprland_borders_enabled=True,
                    border_color="#f59e0b",
                    inactive_border_color="#2a2f45",
                    window_corners="round",
                    picom_opacity_enabled=False,
                    winuxfetch_enabled=False,
                ),
                system=SystemConfig(accent_color="#f59e0b"),
            ),
        ),
        "hyprland_neon": PresetMeta(
            key="hyprland_neon",
            name="Hyprland Neon (Linux Rice)",
            subtitle="Islas superiores, bordes neón, Picom, tiling y WinuxFetch",
            colors=("#7c5cff", "#00f0ff", "#11111b"),
            config=WinuxConfig(
                active_preset="hyprland_neon",
                shutdown_fx=ShutdownFxConfig(
                    animation="black_hole",
                    black_hole_palette="cosmic_violet",
                    duration_seconds=3.2,
                    intensity=1.45,
                ),
                taskbar=TaskbarConfig(
                    enabled=True,
                    style="transparent",
                    dynamic_on_maximize=True,
                    maximized_style="blur",
                    color="#0d0f18",
                    opacity=140,
                    floating_dock=True,
                    dock_margin_percent=16,
                    dock_corner_radius=20,
                    alignment="center",
                    hide_search=True,
                    hide_task_view=True,
                    hide_widgets=True,
                ),
                top_bar=TopBarConfig(
                    enabled=True,
                    style="islands",
                    position="top",
                    height=36,
                    opacity=220,
                    show_workspaces=True,
                    show_cpu=True,
                    show_ram=True,
                    show_network=True,
                ),
                linux_details=LinuxDetailsConfig(
                    rofi_enabled=True,
                    hyprland_borders_enabled=True,
                    border_color="#7c5cff",
                    inactive_border_color="#24273a",
                    window_corners="round",
                    picom_opacity_enabled=True,
                    inactive_window_opacity=90,
                    tiling_enabled=True,
                    tiling_gap=12,
                    winuxfetch_enabled=True,
                    winuxfetch_position="top_right",
                    winuxfetch_opacity=205,
                ),
                system=SystemConfig(accent_color="#7c5cff"),
            ),
        ),
        "arch_minimal": PresetMeta(
            key="arch_minimal",
            name="Arch Minimal / TTY",
            subtitle="Apagado systemd, barra fina sólida y esquinas cuadradas",
            colors=("#1793d1", "#10141d", "#94a3b8"),
            config=WinuxConfig(
                active_preset="arch_minimal",
                shutdown_fx=ShutdownFxConfig(
                    animation="systemd_linux",
                    systemd_distro="Arch Linux",
                    duration_seconds=3.5,
                    intensity=1.0,
                    play_sound=False,
                ),
                taskbar=TaskbarConfig(
                    enabled=True,
                    style="solid",
                    dynamic_on_maximize=True,
                    maximized_style="solid",
                    color="#0f111a",
                    opacity=235,
                    floating_dock=False,
                    alignment="left",
                    size="small",
                    hide_search=True,
                    hide_task_view=True,
                    hide_widgets=True,
                ),
                top_bar=TopBarConfig(
                    enabled=True,
                    style="full_bar",
                    position="top",
                    height=30,
                    opacity=235,
                ),
                linux_details=LinuxDetailsConfig(
                    rofi_enabled=True,
                    hyprland_borders_enabled=True,
                    border_color="#1793d1",
                    inactive_border_color="#1f2937",
                    window_corners="square",
                    tiling_enabled=True,
                    tiling_gap=8,
                    winuxfetch_enabled=True,
                    winuxfetch_position="bottom_right",
                    winuxfetch_opacity=215,
                ),
                system=SystemConfig(accent_color="#1793d1"),
            ),
        ),
        "retro_crt": PresetMeta(
            key="retro_crt",
            name="Retro CRT Cyber",
            subtitle="TV de tubo al apagar, verde fósforo y HUD retro",
            colors=("#22c55e", "#ef4444", "#090d12"),
            config=WinuxConfig(
                active_preset="retro_crt",
                shutdown_fx=ShutdownFxConfig(
                    animation="crt_tv",
                    duration_seconds=2.4,
                    intensity=1.3,
                    play_sound=True,
                ),
                taskbar=TaskbarConfig(
                    enabled=True,
                    style="blur",
                    dynamic_on_maximize=True,
                    maximized_style="solid",
                    color="#091310",
                    opacity=190,
                    floating_dock=True,
                    dock_margin_percent=10,
                    dock_corner_radius=12,
                    alignment="center",
                    hide_widgets=True,
                ),
                top_bar=TopBarConfig(
                    enabled=True,
                    style="floating_pill",
                    position="top",
                    height=32,
                    opacity=220,
                ),
                linux_details=LinuxDetailsConfig(
                    rofi_enabled=True,
                    hyprland_borders_enabled=True,
                    border_color="#22c55e",
                    inactive_border_color="#183024",
                    window_corners="round_small",
                    winuxfetch_enabled=True,
                    winuxfetch_position="top_right",
                    winuxfetch_opacity=215,
                ),
                system=SystemConfig(accent_color="#22c55e"),
            ),
        ),
    }


PRESETS: dict[str, PresetMeta] = _make_presets()


def get_preset_config(preset_key: str) -> WinuxConfig:
    if preset_key not in PRESETS:
        raise KeyError(f"Perfil desconocido: {preset_key}")
    return PRESETS[preset_key].config.clone()
