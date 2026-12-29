from __future__ import annotations

import ctypes
import json
import os
import subprocess
from pathlib import Path
from typing import Any

from winux.config import TaskbarConfig, get_backup_state_path
from winux.platform.base import AppEntry, PlatformBackend, PowerAction
from winux.platform.win32_api import (
    ABE_BOTTOM,
    ABE_TOP,
    ABM_NEW,
    ABM_QUERYPOS,
    ABM_REMOVE,
    ABM_SETPOS,
    ABM_SETSTATE,
    ABS_ALWAYSONTOP,
    ABS_AUTOHIDE,
    ACCENT_DISABLED,
    ACCENT_ENABLE_ACRYLICBLURBEHIND,
    ACCENT_ENABLE_BLURBEHIND,
    ACCENT_ENABLE_GRADIENT,
    ACCENT_ENABLE_TRANSPARENTGRADIENT,
    ACCENT_POLICY,
    APPBARDATA,
    CORNER_MAP,
    DWMWA_BORDER_COLOR,
    DWMWA_COLOR_DEFAULT,
    DWMWA_WINDOW_CORNER_PREFERENCE,
    EWX_LOGOFF,
    LWA_ALPHA,
    RECT,
    SPI_GETWORKAREA,
    SWP_NOACTIVATE,
    SWP_NOZORDER,
    SW_HIDE,
    SW_RESTORE,
    SW_SHOW,
    WCA_ACCENT_POLICY,
    WINDOWCOMPOSITIONATTRIBDATA,
    WNDENUMPROC,
    WS_EX_LAYERED,
    Win32Bindings,
    hex_to_colorref,
    rgba_to_abgr_uint32,
)

SKIP_CLASSES = frozenset(
    {
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "Windows.UI.Core.CoreWindow",
        "DV2ControlHost",
        "TopLevelWindowForOverflowXamlIsland",
        "MultitaskingViewFrame",
    }
)

TASKBAR_REGISTRY_SPEC: dict[str, tuple[str, str]] = {
    "TaskbarAl": (r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarAl"),
    "TaskbarSi": (r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarSi"),
    "ShowTaskViewButton": (
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "ShowTaskViewButton",
    ),
    "TaskbarDa": (r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarDa"),
    "ShowSecondsInSystemClock": (
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "ShowSecondsInSystemClock",
    ),
    "SearchboxTaskbarMode": (
        r"Software\Microsoft\Windows\CurrentVersion\Search",
        "SearchboxTaskbarMode",
    ),
}


class WindowsBackend(PlatformBackend):
    """Native Windows 10/11 backend powered by ctypes Win32 APIs and winreg."""

    def __init__(
        self,
        bindings: Win32Bindings | None = None,
        backup_path: Path | None = None,
        winreg_module: Any | None = None,
    ) -> None:
        self._api = bindings or Win32Bindings()
        self._backup_path = backup_path or get_backup_state_path()
        self._winreg = winreg_module
        self._own_pid = os.getpid()
        self._bordered_hwnds: set[int] = set()
        self._layered_hwnds: set[int] = set()
        self._hidden_taskbars: set[int] = set()
        self._last_dock_state: dict[int, tuple[int, int, int, int]] = {}
        self._registered_appbars: set[int] = set()
        self._apps_cache: list[AppEntry] | None = None

    @property
    def is_windows(self) -> bool:
        return True

    @property
    def platform_summary(self) -> str:
        return "Modo Windows Win32"

    def _get_winreg(self) -> Any:
        if self._winreg is None:
            import winreg  # type: ignore[import-not-found]

            self._winreg = winreg
        return self._winreg

    def _get_taskbar_hwnds(self) -> list[int]:
        hwnds: list[int] = []
        primary = self._api.user32.FindWindowW("Shell_TrayWnd", None)
        if primary:
            hwnds.append(int(primary))

        prev: Any = None
        while True:
            sec = self._api.user32.FindWindowExW(
                None, prev, "Shell_SecondaryTrayWnd", None
            )
            if not sec:
                break
            hwnds.append(int(sec))
            prev = sec
        return hwnds

    def _set_accent_policy(self, hwnd: int, state: int, flags: int, color: int) -> bool:
        policy = ACCENT_POLICY(
            AccentState=state,
            AccentFlags=flags,
            GradientColor=color,
            AnimationId=0,
        )
        data = WINDOWCOMPOSITIONATTRIBDATA(
            Attribute=WCA_ACCENT_POLICY,
            Data=ctypes.cast(ctypes.byref(policy), ctypes.c_void_p),
            SizeOfData=ctypes.sizeof(policy),
        )
        return bool(
            self._api.user32.SetWindowCompositionAttribute(hwnd, ctypes.byref(data))
        )

    def _set_taskbar_autohide(self, hwnd: int, enabled: bool) -> None:
        abd = APPBARDATA()
        abd.cbSize = ctypes.sizeof(APPBARDATA)
        abd.hWnd = hwnd
        abd.lParam = ABS_AUTOHIDE if enabled else ABS_ALWAYSONTOP
        self._api.shell32.SHAppBarMessage(ABM_SETSTATE, ctypes.byref(abd))

    def apply_taskbar_style(
        self, config: TaskbarConfig, has_maximized_window: bool
    ) -> None:
        hwnds = self._get_taskbar_hwnds()
        if not hwnds:
            return

        if not config.enabled:
            self._restore_taskbar_windows(hwnds)
            return

        effective_style = config.style
        if (
            config.dynamic_on_maximize
            and has_maximized_window
            and effective_style not in ("default", "hidden")
        ):
            effective_style = config.maximized_style

        for hwnd in hwnds:
            if effective_style == "hidden":
                self._api.user32.ShowWindow(hwnd, SW_HIDE)
                self._hidden_taskbars.add(hwnd)
                continue

            if hwnd in self._hidden_taskbars:
                self._api.user32.ShowWindow(hwnd, SW_SHOW)
                self._hidden_taskbars.discard(hwnd)

            if effective_style == "default":
                self._set_accent_policy(hwnd, ACCENT_DISABLED, 0, 0)
            elif effective_style == "transparent":
                self._set_accent_policy(
                    hwnd, ACCENT_ENABLE_TRANSPARENTGRADIENT, 2, rgba_to_abgr_uint32(config.color, 0)
                )
            elif effective_style == "blur":
                self._set_accent_policy(
                    hwnd,
                    ACCENT_ENABLE_BLURBEHIND,
                    2,
                    rgba_to_abgr_uint32(config.color, config.opacity),
                )
            elif effective_style == "acrylic":
                # Windows Acrylic breaks/turns invisible when alpha == 0
                alpha = max(1, min(255, int(config.opacity)))
                self._set_accent_policy(
                    hwnd,
                    ACCENT_ENABLE_ACRYLICBLURBEHIND,
                    2,
                    rgba_to_abgr_uint32(config.color, alpha),
                )
            elif effective_style == "solid":
                self._set_accent_policy(
                    hwnd,
                    ACCENT_ENABLE_GRADIENT,
                    2,
                    rgba_to_abgr_uint32(config.color, 255),
                )

            self._set_taskbar_autohide(hwnd, config.auto_hide)
            self._apply_floating_dock(hwnd, config)

    def _apply_floating_dock(self, hwnd: int, config: TaskbarConfig) -> None:
        if not config.floating_dock:
            if hwnd in self._last_dock_state:
                self._api.user32.SetWindowRgn(hwnd, None, 1)
                self._last_dock_state.pop(hwnd, None)
            return

        rect = RECT()
        if not self._api.user32.GetWindowRect(hwnd, ctypes.byref(rect)):
            return
        width = rect.right - rect.left
        height = rect.bottom - rect.top
        if width <= 0 or height <= 0:
            return

        margin_x = int(width * (config.dock_margin_percent / 100.0))
        inset_y = 4 if height > 30 else 2
        radius = max(0, min(config.dock_corner_radius * 2, height))
        state = (margin_x, width - margin_x, inset_y, radius)
        if self._last_dock_state.get(hwnd) == state:
            return

        hrgn = self._api.gdi32.CreateRoundRectRgn(
            margin_x, inset_y, width - margin_x, height - inset_y, radius, radius
        )
        if not hrgn:
            return
        ok = self._api.user32.SetWindowRgn(hwnd, hrgn, 1)
        if ok:
            # Windows owns hrgn after SetWindowRgn succeeds; never DeleteObject on success.
            self._last_dock_state[hwnd] = state
        else:
            self._api.gdi32.DeleteObject(hrgn)

    def _save_registry_backup_if_missing(self) -> None:
        if self._backup_path.exists():
            return
        winreg = self._get_winreg()
        backup: dict[str, dict[str, Any]] = {}
        for key_id, (subkey, value_name) in TASKBAR_REGISTRY_SPEC.items():
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, subkey, 0, winreg.KEY_READ) as k:
                    val, val_type = winreg.QueryValueEx(k, value_name)
                    backup[key_id] = {"exists": True, "value": val, "type": val_type}
            except FileNotFoundError:
                backup[key_id] = {"exists": False}
            except OSError:
                backup[key_id] = {"exists": False}

        self._backup_path.parent.mkdir(parents=True, exist_ok=True)
        self._backup_path.write_text(json.dumps(backup, indent=2), encoding="utf-8")

    def apply_taskbar_registry(self, config: TaskbarConfig) -> list[str]:
        self._save_registry_backup_if_missing()
        winreg = self._get_winreg()

        size_map = {"small": 0, "normal": 1, "large": 2}
        updates = {
            "TaskbarAl": 0 if config.alignment == "left" else 1,
            "TaskbarSi": size_map.get(config.size, 1),
            "ShowTaskViewButton": 0 if config.hide_task_view else 1,
            "TaskbarDa": 0 if config.hide_widgets else 1,
            "ShowSecondsInSystemClock": 1 if config.show_clock_seconds else 0,
            "SearchboxTaskbarMode": 0 if config.hide_search else 2,
        }

        changed: list[str] = []
        for key_id, new_val in updates.items():
            subkey, value_name = TASKBAR_REGISTRY_SPEC[key_id]
            try:
                with winreg.CreateKeyEx(
                    winreg.HKEY_CURRENT_USER, subkey, 0, winreg.KEY_SET_VALUE
                ) as k:
                    winreg.SetValueEx(k, value_name, 0, winreg.REG_DWORD, int(new_val))
                    changed.append(key_id)
            except OSError:
                continue
        return changed

    def _restore_taskbar_windows(self, hwnds: list[int]) -> None:
        for hwnd in hwnds:
            self._api.user32.ShowWindow(hwnd, SW_SHOW)
            self._hidden_taskbars.discard(hwnd)
            self._set_accent_policy(hwnd, ACCENT_DISABLED, 0, 0)
            self._api.user32.SetWindowRgn(hwnd, None, 1)
            self._last_dock_state.pop(hwnd, None)
            self._set_taskbar_autohide(hwnd, False)

    def restore_taskbar(self) -> None:
        self._restore_taskbar_windows(self._get_taskbar_hwnds())
        if not self._backup_path.exists():
            return
        try:
            backup = json.loads(self._backup_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            return

        winreg = self._get_winreg()
        for key_id, info in backup.items():
            if key_id not in TASKBAR_REGISTRY_SPEC:
                continue
            subkey, value_name = TASKBAR_REGISTRY_SPEC[key_id]
            try:
                if info.get("exists"):
                    with winreg.CreateKeyEx(
                        winreg.HKEY_CURRENT_USER, subkey, 0, winreg.KEY_SET_VALUE
                    ) as k:
                        winreg.SetValueEx(
                            k,
                            value_name,
                            0,
                            int(info.get("type", winreg.REG_DWORD)),
                            info["value"],
                        )
                else:
                    with winreg.OpenKey(
                        winreg.HKEY_CURRENT_USER, subkey, 0, winreg.KEY_SET_VALUE
                    ) as k:
                        try:
                            winreg.DeleteValue(k, value_name)
                        except FileNotFoundError:
                            pass
            except OSError:
                continue

    def restart_explorer(self) -> bool:
        try:
            subprocess.run(
                ["taskkill", "/F", "/IM", "explorer.exe"],
                check=False,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            subprocess.Popen(["explorer.exe"])
            self._last_dock_state.clear()
            return True
        except OSError:
            return False

    def _window_class(self, hwnd: int) -> str:
        buf = ctypes.create_unicode_buffer(256)
        self._api.user32.GetClassNameW(hwnd, buf, 256)
        return buf.value

    def _window_title(self, hwnd: int) -> str:
        length = int(self._api.user32.GetWindowTextLengthW(hwnd))
        if length <= 0:
            return ""
        buf = ctypes.create_unicode_buffer(length + 1)
        self._api.user32.GetWindowTextW(hwnd, buf, length + 1)
        return buf.value

    def _window_pid(self, hwnd: int) -> int:
        pid = ctypes.c_uint32(0)
        self._api.user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        return int(pid.value)

    def _is_candidate_window(self, hwnd: int) -> bool:
        if not hwnd or not self._api.user32.IsWindowVisible(hwnd):
            return False
        if self._window_pid(hwnd) == self._own_pid:
            return False
        if self._window_class(hwnd) in SKIP_CLASSES:
            return False
        if not self._window_title(hwnd):
            return False
        rect = RECT()
        if not self._api.user32.GetWindowRect(hwnd, ctypes.byref(rect)):
            return False
        sw = int(self._api.user32.GetSystemMetrics(0))
        sh = int(self._api.user32.GetSystemMetrics(1))
        if sw > 0 and sh > 0:
            w = rect.right - rect.left
            h = rect.bottom - rect.top
            if w >= sw and h >= sh and not self._api.user32.IsZoomed(hwnd):
                return False  # Skip borderless fullscreen apps/games
        return True

    def _enumerate_candidate_windows(self) -> list[int]:
        found: list[int] = []

        def _cb(hwnd: Any, _lparam: int) -> int:
            h = int(hwnd) if hwnd else 0
            if self._is_candidate_window(h):
                found.append(h)
            return 1

        cb = WNDENUMPROC(_cb)
        self._api.user32.EnumWindows(cb, 0)
        return found

    def has_maximized_window(self) -> bool:
        for hwnd in self._enumerate_candidate_windows():
            if self._api.user32.IsZoomed(hwnd):
                return True
        return False

    def get_active_window_info(self) -> tuple[int, str]:
        fg = self._api.user32.GetForegroundWindow()
        hwnd = int(fg) if fg else 0
        if not hwnd:
            return 0, ""
        return hwnd, self._window_title(hwnd)

    def apply_hyprland_borders(
        self,
        enabled: bool,
        active_color: str,
        inactive_color: str,
        corners: str,
    ) -> None:
        if not enabled:
            self._restore_borders()
            return

        fg = self._api.user32.GetForegroundWindow()
        fg_hwnd = int(fg) if fg else 0
        active_ref = ctypes.c_uint32(hex_to_colorref(active_color))
        inactive_ref = ctypes.c_uint32(hex_to_colorref(inactive_color))
        corner_pref = ctypes.c_int(CORNER_MAP.get(corners, 0))

        for hwnd in self._enumerate_candidate_windows():
            color_val = active_ref if hwnd == fg_hwnd else inactive_ref
            self._api.dwmapi.DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                ctypes.byref(color_val),
                ctypes.sizeof(color_val),
            )
            self._api.dwmapi.DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                ctypes.byref(corner_pref),
                ctypes.sizeof(corner_pref),
            )
            self._bordered_hwnds.add(hwnd)

    def _restore_borders(self) -> None:
        default_color = ctypes.c_uint32(DWMWA_COLOR_DEFAULT)
        default_corner = ctypes.c_int(0)
        for hwnd in list(self._bordered_hwnds):
            if self._api.user32.IsWindow(hwnd):
                self._api.dwmapi.DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_BORDER_COLOR,
                    ctypes.byref(default_color),
                    ctypes.sizeof(default_color),
                )
                self._api.dwmapi.DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    ctypes.byref(default_corner),
                    ctypes.sizeof(default_corner),
                )
        self._bordered_hwnds.clear()

    def apply_picom_opacity(
        self, enabled: bool, inactive_opacity_percent: int
    ) -> None:
        if not enabled:
            self._restore_opacity()
            return

        fg = self._api.user32.GetForegroundWindow()
        fg_hwnd = int(fg) if fg else 0
        inactive_alpha = max(178, min(255, int(255 * (inactive_opacity_percent / 100.0))))

        for hwnd in self._enumerate_candidate_windows():
            exstyle = self._api.get_exstyle(hwnd)
            if not (exstyle & WS_EX_LAYERED):
                self._api.set_exstyle(hwnd, exstyle | WS_EX_LAYERED)
            alpha = 255 if hwnd == fg_hwnd else inactive_alpha
            self._api.user32.SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA)
            self._layered_hwnds.add(hwnd)

    def _restore_opacity(self) -> None:
        for hwnd in list(self._layered_hwnds):
            if self._api.user32.IsWindow(hwnd):
                self._api.user32.SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)
        self._layered_hwnds.clear()

    def restore_window_effects(self) -> None:
        self._restore_borders()
        self._restore_opacity()

    def tile_foreground_window(
        self, direction: str, gap: int, top_bar_height: int
    ) -> bool:
        fg = self._api.user32.GetForegroundWindow()
        hwnd = int(fg) if fg else 0
        if not hwnd or not self._is_candidate_window(hwnd):
            return False

        work = RECT()
        if not self._api.user32.SystemParametersInfoW(
            SPI_GETWORKAREA, 0, ctypes.byref(work), 0
        ):
            return False

        left = work.left + gap
        top = work.top + max(0, top_bar_height) + gap
        right = work.right - gap
        bottom = work.bottom - gap
        avail_w = max(200, right - left)
        avail_h = max(150, bottom - top)
        half_w = (avail_w - gap) // 2
        half_h = (avail_h - gap) // 2

        targets: dict[str, tuple[int, int, int, int]] = {
            "left": (left, top, half_w, avail_h),
            "right": (left + half_w + gap, top, half_w, avail_h),
            "up": (left, top, avail_w, avail_h),
            "down": (left, top + half_h + gap, avail_w, half_h),
            "q1": (left, top, half_w, half_h),
            "q2": (left + half_w + gap, top, half_w, half_h),
            "q3": (left, top + half_h + gap, half_w, half_h),
            "q4": (left + half_w + gap, top + half_h + gap, half_w, half_h),
        }
        if direction not in targets:
            return False

        x, y, w, h = targets[direction]
        if self._api.user32.IsZoomed(hwnd):
            self._api.user32.ShowWindow(hwnd, SW_RESTORE)
        return bool(
            self._api.user32.SetWindowPos(
                hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE
            )
        )

    def execute_power_action(self, action: PowerAction) -> bool:
        if action == PowerAction.PREVIEW:
            return True
        if action == PowerAction.SHUTDOWN:
            subprocess.Popen(["shutdown", "/s", "/t", "0"])
            return True
        if action == PowerAction.RESTART:
            subprocess.Popen(["shutdown", "/r", "/t", "0"])
            return True
        if action == PowerAction.LOCK:
            return bool(self._api.user32.LockWorkStation())
        if action == PowerAction.SLEEP:
            return bool(self._api.powrprof.SetSuspendState(0, 1, 0))
        if action == PowerAction.LOGOUT:
            return bool(self._api.user32.ExitWindowsEx(EWX_LOGOFF, 0))
        return False

    def set_startup_enabled(self, enabled: bool, command: str) -> bool:
        winreg = self._get_winreg()
        subkey = r"Software\Microsoft\Windows\CurrentVersion\Run"
        try:
            with winreg.CreateKeyEx(
                winreg.HKEY_CURRENT_USER, subkey, 0, winreg.KEY_SET_VALUE
            ) as k:
                if enabled:
                    winreg.SetValueEx(k, "Winux", 0, winreg.REG_SZ, command)
                else:
                    try:
                        winreg.DeleteValue(k, "Winux")
                    except FileNotFoundError:
                        pass
            return True
        except OSError:
            return False

    def create_desktop_power_shortcut(self, shortcut_name: str) -> tuple[bool, str]:
        import sys

        desktop = Path.home() / "Desktop"
        lnk_path = desktop / f"{shortcut_name}.lnk"
        if getattr(sys, "frozen", False):
            target = sys.executable
            args = "--power-menu"
        else:
            py_exe = Path(sys.executable)
            pyw = py_exe.with_name("pythonw.exe")
            target = str(pyw if pyw.exists() else py_exe)
            args = "-m winux --power-menu"

        escaped_lnk = str(lnk_path).replace("'", "''")
        escaped_target = target.replace("'", "''")
        escaped_args = args.replace("'", "''")
        ps_script = (
            "$ws = New-Object -ComObject WScript.Shell; "
            f"$s = $ws.CreateShortcut('{escaped_lnk}'); "
            f"$s.TargetPath = '{escaped_target}'; "
            f"$s.Arguments = '{escaped_args}'; "
            "$s.Description = 'Apagar Windows con animaciones Winux'; "
            "$s.Save()"
        )
        try:
            res = subprocess.run(
                ["powershell", "-NoProfile", "-Command", ps_script],
                capture_output=True,
                text=True,
                timeout=15,
                check=False,
            )
            if res.returncode == 0:
                return True, str(lnk_path)
            return False, res.stderr.strip() or "PowerShell no pudo crear el acceso directo."
        except (OSError, subprocess.SubprocessError) as exc:
            return False, str(exc)

    def list_installed_apps(self) -> list[AppEntry]:
        if self._apps_cache is not None:
            return self._apps_cache

        apps: list[AppEntry] = [
            AppEntry("Bloc de notas", "notepad.exe", "Sistema", "edit"),
            AppEntry("Calculadora", "calc.exe", "Sistema", "calc"),
            AppEntry("Windows Terminal", "wt.exe", "Terminal", "term"),
            AppEntry("Símbolo del sistema (CMD)", "cmd.exe", "Terminal", "term"),
            AppEntry("PowerShell", "powershell.exe", "Terminal", "term"),
            AppEntry("Explorador de archivos", "explorer.exe", "Sistema", "folder"),
            AppEntry("Administrador de tareas", "taskmgr.exe", "Sistema", "cpu"),
            AppEntry("Configuración de Windows", "ms-settings:", "Sistema", "settings"),
        ]
        seen = {a.name.lower() for a in apps}

        roots = [
            Path(os.environ.get("PROGRAMDATA", r"C:\ProgramData"))
            / "Microsoft/Windows/Start Menu/Programs",
            Path(os.environ.get("APPDATA", ""))
            / "Microsoft/Windows/Start Menu/Programs",
        ]
        for root in roots:
            if not root.exists():
                continue
            try:
                for lnk in root.rglob("*.lnk"):
                    name = lnk.stem
                    low = name.lower()
                    if low in seen or "uninstall" in low or "desinstalar" in low:
                        continue
                    seen.add(low)
                    apps.append(AppEntry(name, str(lnk), "Menú Inicio", "app"))
            except OSError:
                continue

        apps.sort(key=lambda item: item.name.lower())
        self._apps_cache = apps
        return apps

    def launch_app(self, target: str) -> bool:
        try:
            startfile = getattr(os, "startfile", None)
            if startfile is not None:
                startfile(target)
                return True
            subprocess.Popen([target])
            return True
        except OSError:
            return False

    def register_appbar(self, hwnd: int, edge: str, height: int) -> bool:
        abd = APPBARDATA()
        abd.cbSize = ctypes.sizeof(APPBARDATA)
        abd.hWnd = hwnd
        if hwnd not in self._registered_appbars:
            self._api.shell32.SHAppBarMessage(ABM_NEW, ctypes.byref(abd))
            self._registered_appbars.add(hwnd)

        sw = int(self._api.user32.GetSystemMetrics(0))
        sh = int(self._api.user32.GetSystemMetrics(1))
        abd.uEdge = ABE_BOTTOM if edge == "bottom" else ABE_TOP
        abd.rc.left = 0
        abd.rc.right = sw
        if edge == "bottom":
            abd.rc.top = max(0, sh - height)
            abd.rc.bottom = sh
        else:
            abd.rc.top = 0
            abd.rc.bottom = height
        self._api.shell32.SHAppBarMessage(ABM_QUERYPOS, ctypes.byref(abd))
        self._api.shell32.SHAppBarMessage(ABM_SETPOS, ctypes.byref(abd))
        return True

    def unregister_appbar(self, hwnd: int) -> bool:
        if hwnd not in self._registered_appbars:
            return False
        abd = APPBARDATA()
        abd.cbSize = ctypes.sizeof(APPBARDATA)
        abd.hWnd = hwnd
        self._api.shell32.SHAppBarMessage(ABM_REMOVE, ctypes.byref(abd))
        self._registered_appbars.discard(hwnd)
        return True
