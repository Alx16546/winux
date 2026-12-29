import ctypes
import json
from pathlib import Path
from types import SimpleNamespace

import pytest

from winux.config import TaskbarConfig
from winux.core.hotkeys import parse_hotkey
from winux.platform.win32_api import (
    ACCENT_DISABLED,
    ACCENT_ENABLE_ACRYLICBLURBEHIND,
    ACCENT_POLICY,
    APPBARDATA,
    DWMWA_BORDER_COLOR,
    DWMWA_COLOR_DEFAULT,
    MOD_ALT,
    MOD_CONTROL,
    MOD_NOREPEAT,
    RECT,
    SW_HIDE,
    SW_SHOW,
    WINDOWCOMPOSITIONATTRIBDATA,
    Win32Bindings,
    hex_to_colorref,
    rgba_to_abgr_uint32,
)
from winux.platform.windows_backend import WindowsBackend


def test_color_encoding() -> None:
    assert rgba_to_abgr_uint32("#FF0080", 0xAA) == 0xAA8000FF
    assert rgba_to_abgr_uint32("#112233", 0) == 0x00332211
    assert rgba_to_abgr_uint32("#112233", 300) == 0xFF332211
    assert hex_to_colorref("#7c5cff") == 0x00FF5C7C
    assert hex_to_colorref("#00FF00") == 0x0000FF00


def test_struct_layouts() -> None:
    assert ctypes.sizeof(ACCENT_POLICY) == 16
    assert ctypes.sizeof(RECT) == 16
    assert ctypes.sizeof(WINDOWCOMPOSITIONATTRIBDATA) >= 16
    assert ctypes.sizeof(APPBARDATA) >= 32


def test_parse_hotkey() -> None:
    mods, vk = parse_hotkey("Ctrl+Alt+P")
    assert mods == (MOD_NOREPEAT | MOD_CONTROL | MOD_ALT)
    assert vk == ord("P")

    mods2, vk2 = parse_hotkey("Alt+Space")
    assert mods2 == (MOD_NOREPEAT | MOD_ALT)
    assert vk2 == 0x20

    with pytest.raises(ValueError):
        parse_hotkey("Ctrl+Alt")
    with pytest.raises(ValueError):
        parse_hotkey("Ctrl+UnknownKey")


class _FakeRegistryKey:
    def __init__(self, store: dict, subkey: str) -> None:
        self._store = store
        self._subkey = subkey

    def __enter__(self):
        return self

    def __exit__(self, *args):
        return False


class _FakeWinreg:
    HKEY_CURRENT_USER = 1
    KEY_READ = 1
    KEY_SET_VALUE = 2
    REG_DWORD = 4
    REG_SZ = 1

    def __init__(self, initial: dict | None = None) -> None:
        self.store: dict[str, dict[str, tuple[int, object]]] = initial or {}

    def OpenKey(self, _root, subkey, _res=0, _access=0):
        if subkey not in self.store:
            raise FileNotFoundError(subkey)
        return _FakeRegistryKey(self.store, subkey)

    def CreateKeyEx(self, _root, subkey, _res=0, _access=0):
        self.store.setdefault(subkey, {})
        return _FakeRegistryKey(self.store, subkey)

    def QueryValueEx(self, key: _FakeRegistryKey, name: str):
        bucket = self.store.get(key._subkey, {})
        if name not in bucket:
            raise FileNotFoundError(name)
        val, vtype = bucket[name]
        return val, vtype

    def SetValueEx(self, key: _FakeRegistryKey, name: str, _res, vtype, value):
        self.store.setdefault(key._subkey, {})[name] = (value, vtype)

    def DeleteValue(self, key: _FakeRegistryKey, name: str):
        bucket = self.store.get(key._subkey, {})
        if name not in bucket:
            raise FileNotFoundError(name)
        del bucket[name]


def _make_mock_backend(tmp_path: Path, set_rgn_result: int = 1):
    calls: dict[str, list] = {
        "accent": [],
        "show": [],
        "set_rgn": [],
        "delete_obj": [],
        "dwm": [],
        "appbar": [],
    }

    def find_window(cls, _title):
        return 0x100 if cls == "Shell_TrayWnd" else None

    def find_window_ex(_parent, _after, _cls, _title):
        return None

    def set_comp(hwnd, data_ptr):
        data = data_ptr._obj
        pol = ACCENT_POLICY.from_address(int(data.Data))
        calls["accent"].append((hwnd, pol.AccentState, pol.AccentFlags, pol.GradientColor))
        return 1

    def get_rect(_hwnd, rect_ptr):
        rect_ptr._obj.left = 0
        rect_ptr._obj.top = 1032
        rect_ptr._obj.right = 1920
        rect_ptr._obj.bottom = 1080
        return 1

    def set_rgn(hwnd, hrgn, redraw):
        calls["set_rgn"].append((hwnd, hrgn, redraw))
        return set_rgn_result

    def enum_windows(cb, lparam):
        cb(0x200, lparam)
        return 1

    def get_class(_hwnd, buf, _n):
        buf.value = "Notepad"
        return len("Notepad")

    def get_text(_hwnd, buf, _n):
        buf.value = "notes.txt"
        return len("notes.txt")

    def get_pid(_hwnd, pid_ptr):
        pid_ptr._obj.value = 99999
        return 1

    def dwm_set(hwnd, attr, val_ptr, _sz):
        val = ctypes.c_uint32.from_address(ctypes.addressof(val_ptr._obj)).value
        calls["dwm"].append((hwnd, attr, val))
        return 0

    user32 = SimpleNamespace(
        FindWindowW=find_window,
        FindWindowExW=find_window_ex,
        SetWindowCompositionAttribute=set_comp,
        ShowWindow=lambda h, cmd: calls["show"].append((h, cmd)) or 1,
        GetWindowRect=get_rect,
        SetWindowRgn=set_rgn,
        EnumWindows=enum_windows,
        IsWindow=lambda _h: 1,
        IsWindowVisible=lambda _h: 1,
        IsZoomed=lambda _h: 0,
        GetForegroundWindow=lambda: 0x200,
        GetWindowTextLengthW=lambda _h: 9,
        GetWindowTextW=get_text,
        GetClassNameW=get_class,
        GetWindowThreadProcessId=get_pid,
        GetSystemMetrics=lambda i: 1920 if i == 0 else 1080,
    )
    gdi32 = SimpleNamespace(
        CreateRoundRectRgn=lambda *args: 0xABC,
        DeleteObject=lambda obj: calls["delete_obj"].append(obj) or 1,
    )
    dwmapi = SimpleNamespace(DwmSetWindowAttribute=dwm_set)
    shell32 = SimpleNamespace(
        SHAppBarMessage=lambda msg, _ptr: calls["appbar"].append(msg) or 1
    )
    powrprof = SimpleNamespace(SetSuspendState=lambda *a: 1)

    bindings = Win32Bindings(user32, gdi32, dwmapi, shell32, powrprof)
    winreg = _FakeWinreg(
        {
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced": {
                "TaskbarAl": (1, 4),
            }
        }
    )
    backend = WindowsBackend(
        bindings=bindings,
        backup_path=tmp_path / "backup.json",
        winreg_module=winreg,
    )
    return backend, calls, winreg


def test_acrylic_clamps_alpha_and_dock_gdi_ownership(tmp_path: Path) -> None:
    backend, calls, _ = _make_mock_backend(tmp_path, set_rgn_result=1)
    cfg = TaskbarConfig(
        enabled=True,
        style="acrylic",
        color="#102030",
        opacity=0,  # must clamp to >= 1
        floating_dock=True,
        dock_margin_percent=10,
        dock_corner_radius=16,
    )
    backend.apply_taskbar_style(cfg, has_maximized_window=False)

    assert len(calls["accent"]) == 1
    hwnd, state, flags, color = calls["accent"][0]
    assert hwnd == 0x100
    assert state == ACCENT_ENABLE_ACRYLICBLURBEHIND
    assert flags == 2
    assert (color >> 24) == 1
    assert color == rgba_to_abgr_uint32("#102030", 1)

    # SetWindowRgn succeeded -> must NOT DeleteObject
    assert len(calls["set_rgn"]) == 1
    assert calls["delete_obj"] == []


def test_dock_deletes_region_if_setwindowrgn_fails(tmp_path: Path) -> None:
    backend, calls, _ = _make_mock_backend(tmp_path, set_rgn_result=0)
    cfg = TaskbarConfig(enabled=True, style="solid", floating_dock=True)
    backend.apply_taskbar_style(cfg, has_maximized_window=False)
    assert calls["delete_obj"] == [0xABC]


def test_hidden_and_restore_taskbar_and_registry_backup(tmp_path: Path) -> None:
    backend, calls, winreg = _make_mock_backend(tmp_path)
    backend.apply_taskbar_style(TaskbarConfig(enabled=True, style="hidden"), False)
    assert (0x100, SW_HIDE) in calls["show"]

    changed = backend.apply_taskbar_registry(TaskbarConfig(alignment="left", hide_search=True))
    assert "TaskbarAl" in changed
    backup = json.loads((tmp_path / "backup.json").read_text(encoding="utf-8"))
    assert backup["TaskbarAl"] == {"exists": True, "value": 1, "type": 4}
    assert backup["SearchboxTaskbarMode"] == {"exists": False}

    backend.restore_taskbar()
    assert (0x100, SW_SHOW) in calls["show"]
    assert any(st == ACCENT_DISABLED for _, st, _, _ in calls["accent"])
    adv = winreg.store[r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"]
    assert adv["TaskbarAl"] == (1, 4)
    srch = winreg.store[r"Software\Microsoft\Windows\CurrentVersion\Search"]
    assert "SearchboxTaskbarMode" not in srch


def test_hyprland_borders_apply_and_restore(tmp_path: Path) -> None:
    backend, calls, _ = _make_mock_backend(tmp_path)
    backend.apply_hyprland_borders(True, "#7c5cff", "#2a2f45", "round")
    assert (0x200, DWMWA_BORDER_COLOR, hex_to_colorref("#7c5cff")) in calls["dwm"]

    backend.restore_window_effects()
    assert (0x200, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT) in calls["dwm"]
