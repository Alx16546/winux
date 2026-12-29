from __future__ import annotations

import ctypes
from ctypes import wintypes
from typing import Any

# Window composition constants (undocumented Win10/11 API used by TranslucentTB, etc.)
WCA_ACCENT_POLICY = 19

ACCENT_DISABLED = 0
ACCENT_ENABLE_GRADIENT = 1
ACCENT_ENABLE_TRANSPARENTGRADIENT = 2
ACCENT_ENABLE_BLURBEHIND = 3
ACCENT_ENABLE_ACRYLICBLURBEHIND = 4

# DWM window attributes (Windows 11 build 22000+)
DWMWA_WINDOW_CORNER_PREFERENCE = 33
DWMWA_BORDER_COLOR = 34
DWMWA_COLOR_DEFAULT = 0xFFFFFFFF
DWMWA_COLOR_NONE = 0xFFFFFFFE

DWMWCP_DEFAULT = 0
DWMWCP_DONOTROUND = 1
DWMWCP_ROUND = 2
DWMWCP_ROUNDSMALL = 3

CORNER_MAP: dict[str, int] = {
    "default": DWMWCP_DEFAULT,
    "square": DWMWCP_DONOTROUND,
    "round": DWMWCP_ROUND,
    "round_small": DWMWCP_ROUNDSMALL,
}

# AppBar constants
ABM_NEW = 0
ABM_REMOVE = 1
ABM_QUERYPOS = 2
ABM_SETPOS = 3
ABM_SETSTATE = 0x0000000A

ABE_TOP = 1
ABE_BOTTOM = 3

ABS_AUTOHIDE = 0x0000001
ABS_ALWAYSONTOP = 0x0000002

# Window styles and messages
GWL_EXSTYLE = -20
WS_EX_LAYERED = 0x00080000
LWA_ALPHA = 0x00000002

SW_HIDE = 0
SW_RESTORE = 9
SW_SHOW = 5
SWP_NOZORDER = 0x0004
SWP_NOACTIVATE = 0x0010

SPI_GETWORKAREA = 0x0030

WM_HOTKEY = 0x0312
WM_QUERYENDSESSION = 0x0011

MOD_ALT = 0x0001
MOD_CONTROL = 0x0002
MOD_SHIFT = 0x0004
MOD_WIN = 0x0008
MOD_NOREPEAT = 0x4000

EWX_LOGOFF = 0x00000000


class ACCENT_POLICY(ctypes.Structure):
    _fields_ = [
        ("AccentState", ctypes.c_int),
        ("AccentFlags", ctypes.c_int),
        ("GradientColor", ctypes.c_uint32),
        ("AnimationId", ctypes.c_int),
    ]


class WINDOWCOMPOSITIONATTRIBDATA(ctypes.Structure):
    _fields_ = [
        ("Attribute", ctypes.c_int),
        ("Data", ctypes.c_void_p),
        ("SizeOfData", ctypes.c_size_t),
    ]


class RECT(ctypes.Structure):
    _fields_ = [
        ("left", ctypes.c_int32),
        ("top", ctypes.c_int32),
        ("right", ctypes.c_int32),
        ("bottom", ctypes.c_int32),
    ]


class APPBARDATA(ctypes.Structure):
    _fields_ = [
        ("cbSize", ctypes.c_uint32),
        ("hWnd", ctypes.c_void_p),
        ("uCallbackMessage", ctypes.c_uint32),
        ("uEdge", ctypes.c_uint32),
        ("rc", RECT),
        ("lParam", ctypes.c_ssize_t),
    ]


class MSG(ctypes.Structure):
    _fields_ = [
        ("hWnd", ctypes.c_void_p),
        ("message", ctypes.c_uint32),
        ("wParam", ctypes.c_size_t),
        ("lParam", ctypes.c_ssize_t),
        ("time", ctypes.c_uint32),
        ("pt_x", ctypes.c_int32),
        ("pt_y", ctypes.c_int32),
    ]


def _parse_hex_rgb(hex_color: str) -> tuple[int, int, int]:
    cleaned = hex_color.strip().lstrip("#")
    if len(cleaned) != 6:
        raise ValueError(f"Color hex inválido: {hex_color!r}")
    r = int(cleaned[0:2], 16)
    g = int(cleaned[2:4], 16)
    b = int(cleaned[4:6], 16)
    return r, g, b


def rgba_to_abgr_uint32(hex_color: str, alpha: int) -> int:
    """Convert #RRGGBB + alpha (0..255) to Win32 0xAABBGGRR uint32."""
    r, g, b = _parse_hex_rgb(hex_color)
    a = max(0, min(255, int(alpha)))
    return ((a & 0xFF) << 24) | ((b & 0xFF) << 16) | ((g & 0xFF) << 8) | (r & 0xFF)


def hex_to_colorref(hex_color: str) -> int:
    """Convert #RRGGBB to Win32 COLORREF (0x00BBGGRR)."""
    r, g, b = _parse_hex_rgb(hex_color)
    return ((b & 0xFF) << 16) | ((g & 0xFF) << 8) | (r & 0xFF)


WNDENUMPROC = ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_ssize_t) if hasattr(ctypes, "WINFUNCTYPE") else ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_ssize_t)


class Win32Bindings:
    """Lazy Win32 DLL wrapper with explicit 64-bit safe argtypes/restype."""

    def __init__(
        self,
        user32: Any | None = None,
        gdi32: Any | None = None,
        dwmapi: Any | None = None,
        shell32: Any | None = None,
        powrprof: Any | None = None,
    ) -> None:
        if user32 is None:
            windll = getattr(ctypes, "windll", None)
            if windll is None:
                raise RuntimeError("Win32Bindings solo está disponible en Windows.")
            user32 = windll.user32
            gdi32 = windll.gdi32
            dwmapi = windll.dwmapi
            shell32 = windll.shell32
            powrprof = windll.powrprof

        self.user32 = user32
        self.gdi32 = gdi32
        self.dwmapi = dwmapi
        self.shell32 = shell32
        self.powrprof = powrprof
        self._configure_signatures()

    def _set_sig(self, dll: Any, name: str, argtypes: list[Any], restype: Any) -> None:
        fn = getattr(dll, name, None)
        if fn is None:
            return
        try:
            fn.argtypes = argtypes
            fn.restype = restype
        except (AttributeError, TypeError):
            pass

    def _configure_signatures(self) -> None:
        vp = ctypes.c_void_p
        ci = ctypes.c_int
        cu = ctypes.c_uint
        lp = ctypes.c_ssize_t

        # user32
        self._set_sig(self.user32, "FindWindowW", [ctypes.c_wchar_p, ctypes.c_wchar_p], vp)
        self._set_sig(
            self.user32,
            "FindWindowExW",
            [vp, vp, ctypes.c_wchar_p, ctypes.c_wchar_p],
            vp,
        )
        self._set_sig(self.user32, "EnumWindows", [WNDENUMPROC, lp], ci)
        self._set_sig(self.user32, "IsWindow", [vp], ci)
        self._set_sig(self.user32, "IsWindowVisible", [vp], ci)
        self._set_sig(self.user32, "IsZoomed", [vp], ci)
        self._set_sig(self.user32, "ShowWindow", [vp, ci], ci)
        self._set_sig(self.user32, "GetWindowRect", [vp, ctypes.POINTER(RECT)], ci)
        self._set_sig(self.user32, "SetWindowRgn", [vp, vp, ci], ci)
        self._set_sig(
            self.user32,
            "SetWindowCompositionAttribute",
            [vp, ctypes.POINTER(WINDOWCOMPOSITIONATTRIBDATA)],
            ci,
        )
        self._set_sig(self.user32, "GetForegroundWindow", [], vp)
        self._set_sig(self.user32, "GetWindowTextW", [vp, ctypes.c_wchar_p, ci], ci)
        self._set_sig(self.user32, "GetWindowTextLengthW", [vp], ci)
        self._set_sig(self.user32, "GetClassNameW", [vp, ctypes.c_wchar_p, ci], ci)
        self._set_sig(
            self.user32,
            "GetWindowThreadProcessId",
            [vp, ctypes.POINTER(ctypes.c_uint32)],
            ctypes.c_uint32,
        )
        self._set_sig(
            self.user32,
            "GetWindowLongPtrW" if ctypes.sizeof(vp) == 8 else "GetWindowLongW",
            [vp, ci],
            lp,
        )
        self._set_sig(
            self.user32,
            "SetWindowLongPtrW" if ctypes.sizeof(vp) == 8 else "SetWindowLongW",
            [vp, ci, lp],
            lp,
        )
        self._set_sig(
            self.user32,
            "SetLayeredWindowAttributes",
            [vp, ctypes.c_uint32, ctypes.c_ubyte, ctypes.c_uint32],
            ci,
        )
        self._set_sig(
            self.user32, "SetWindowPos", [vp, vp, ci, ci, ci, ci, cu], ci
        )
        self._set_sig(self.user32, "SystemParametersInfoW", [cu, cu, vp, cu], ci)
        self._set_sig(self.user32, "RegisterHotKey", [vp, ci, cu, cu], ci)
        self._set_sig(self.user32, "UnregisterHotKey", [vp, ci], ci)
        self._set_sig(self.user32, "LockWorkStation", [], ci)
        self._set_sig(self.user32, "ExitWindowsEx", [cu, ctypes.c_uint32], ci)
        self._set_sig(self.user32, "GetSystemMetrics", [ci], ci)

        # gdi32
        self._set_sig(
            self.gdi32, "CreateRoundRectRgn", [ci, ci, ci, ci, ci, ci], vp
        )
        self._set_sig(self.gdi32, "DeleteObject", [vp], ci)

        # dwmapi
        self._set_sig(
            self.dwmapi, "DwmSetWindowAttribute", [vp, ctypes.c_uint32, vp, ctypes.c_uint32], ctypes.c_long
        )

        # shell32
        self._set_sig(
            self.shell32, "SHAppBarMessage", [ctypes.c_uint32, ctypes.POINTER(APPBARDATA)], ctypes.c_size_t
        )

        # powrprof
        self._set_sig(self.powrprof, "SetSuspendState", [ci, ci, ci], ci)

    def get_exstyle(self, hwnd: int) -> int:
        if hasattr(self.user32, "GetWindowLongPtrW") and ctypes.sizeof(ctypes.c_void_p) == 8:
            return int(self.user32.GetWindowLongPtrW(hwnd, GWL_EXSTYLE))
        return int(self.user32.GetWindowLongW(hwnd, GWL_EXSTYLE))

    def set_exstyle(self, hwnd: int, style: int) -> int:
        if hasattr(self.user32, "SetWindowLongPtrW") and ctypes.sizeof(ctypes.c_void_p) == 8:
            return int(self.user32.SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style))
        return int(self.user32.SetWindowLongW(hwnd, GWL_EXSTYLE, style))
