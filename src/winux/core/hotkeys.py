from __future__ import annotations

import ctypes
import sys

from PySide6.QtCore import QAbstractNativeEventFilter, QObject, Signal

from winux.platform.win32_api import (
    MOD_ALT,
    MOD_CONTROL,
    MOD_NOREPEAT,
    MOD_SHIFT,
    MOD_WIN,
    MSG,
    WM_HOTKEY,
    WM_QUERYENDSESSION,
)

VK_MAP: dict[str, int] = {
    "SPACE": 0x20,
    "ENTER": 0x0D,
    "RETURN": 0x0D,
    "TAB": 0x09,
    "ESC": 0x1B,
    "ESCAPE": 0x1B,
    "LEFT": 0x25,
    "UP": 0x26,
    "RIGHT": 0x27,
    "DOWN": 0x28,
}
for _ch in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789":
    VK_MAP[_ch] = ord(_ch)
for _n in range(1, 13):
    VK_MAP[f"F{_n}"] = 0x6F + _n


def parse_hotkey(hotkey_str: str) -> tuple[int, int]:
    """Parse a human hotkey string like 'Ctrl+Alt+P' into Win32 (modifiers, vk_code)."""
    parts = [p.strip().upper() for p in hotkey_str.split("+") if p.strip()]
    if not parts:
        raise ValueError(f"Atajo vacío: {hotkey_str!r}")

    mods = MOD_NOREPEAT
    vk = 0
    for part in parts:
        if part in ("CTRL", "CONTROL"):
            mods |= MOD_CONTROL
        elif part == "ALT":
            mods |= MOD_ALT
        elif part == "SHIFT":
            mods |= MOD_SHIFT
        elif part in ("WIN", "SUPER", "META"):
            mods |= MOD_WIN
        elif part in VK_MAP:
            if vk != 0:
                raise ValueError(f"Múltiples teclas principales en {hotkey_str!r}")
            vk = VK_MAP[part]
        else:
            raise ValueError(f"Tecla desconocida {part!r} en {hotkey_str!r}")

    if vk == 0:
        raise ValueError(f"Falta la tecla principal en {hotkey_str!r}")
    return mods, vk


HOTKEY_POWER_MENU = 1001
HOTKEY_ROFI = 1002
HOTKEY_TILE_LEFT = 1010
HOTKEY_TILE_RIGHT = 1011
HOTKEY_TILE_UP = 1012
HOTKEY_TILE_DOWN = 1013


class HotkeyDispatcher(QObject):
    """Emits Qt signals when global Windows hotkeys or shutdown queries fire."""

    power_menu_triggered = Signal()
    rofi_triggered = Signal()
    tile_triggered = Signal(str)
    shutdown_session_requested = Signal()


class WindowsEventFilter(QAbstractNativeEventFilter):
    """Native Win32 message filter catching WM_HOTKEY and optional WM_QUERYENDSESSION."""

    def __init__(
        self, dispatcher: HotkeyDispatcher, intercept_shutdown: bool = False
    ) -> None:
        super().__init__()
        self._dispatcher = dispatcher
        self.intercept_shutdown = intercept_shutdown

    def nativeEventFilter(self, event_type: bytes, message: int) -> tuple[bool, int]:
        if sys.platform != "win32" or event_type != b"windows_generic_MSG":
            return False, 0

        try:
            msg = MSG.from_address(int(message))
        except (ValueError, TypeError):
            return False, 0

        if msg.message == WM_HOTKEY:
            hk_id = int(msg.wParam)
            if hk_id == HOTKEY_POWER_MENU:
                self._dispatcher.power_menu_triggered.emit()
                return True, 0
            if hk_id == HOTKEY_ROFI:
                self._dispatcher.rofi_triggered.emit()
                return True, 0
            tile_map = {
                HOTKEY_TILE_LEFT: "left",
                HOTKEY_TILE_RIGHT: "right",
                HOTKEY_TILE_UP: "up",
                HOTKEY_TILE_DOWN: "down",
            }
            if hk_id in tile_map:
                self._dispatcher.tile_triggered.emit(tile_map[hk_id])
                return True, 0

        if msg.message == WM_QUERYENDSESSION and self.intercept_shutdown:
            self._dispatcher.shutdown_session_requested.emit()
            return False, 0

        return False, 0


class GlobalHotkeyManager:
    """Registers/unregisters global Win32 hotkeys safely (no-op on non-Windows)."""

    def __init__(self) -> None:
        self._registered_ids: list[int] = []

    def register_all(
        self,
        power_hotkey: str,
        rofi_enabled: bool,
        rofi_hotkey: str,
        tiling_enabled: bool,
    ) -> list[str]:
        self.unregister_all()
        if sys.platform != "win32":
            return []

        windll = getattr(ctypes, "windll", None)
        if windll is None:
            return []
        user32 = windll.user32
        warnings: list[str] = []

        bindings: list[tuple[int, str]] = [(HOTKEY_POWER_MENU, power_hotkey)]
        if rofi_enabled:
            bindings.append((HOTKEY_ROFI, rofi_hotkey))
        if tiling_enabled:
            bindings.extend(
                [
                    (HOTKEY_TILE_LEFT, "Ctrl+Alt+Left"),
                    (HOTKEY_TILE_RIGHT, "Ctrl+Alt+Right"),
                    (HOTKEY_TILE_UP, "Ctrl+Alt+Up"),
                    (HOTKEY_TILE_DOWN, "Ctrl+Alt+Down"),
                ]
            )

        for hk_id, combo in bindings:
            try:
                mods, vk = parse_hotkey(combo)
            except ValueError as exc:
                warnings.append(str(exc))
                continue
            ok = user32.RegisterHotKey(None, hk_id, mods, vk)
            if ok:
                self._registered_ids.append(hk_id)
            else:
                warnings.append(f"No se pudo registrar el atajo global {combo}.")
        return warnings

    def unregister_all(self) -> None:
        if sys.platform != "win32" or not self._registered_ids:
            self._registered_ids.clear()
            return
        windll = getattr(ctypes, "windll", None)
        if windll is not None:
            for hk_id in self._registered_ids:
                try:
                    windll.user32.UnregisterHotKey(None, hk_id)
                except Exception:
                    pass
        self._registered_ids.clear()
