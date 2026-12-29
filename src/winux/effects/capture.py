from __future__ import annotations

from PySide6.QtCore import Qt
from PySide6.QtGui import QColor, QFont, QGuiApplication, QImage, QLinearGradient, QPainter, QPen, QScreen

from winux.core.system_stats import SystemStatsProvider


def _is_nearly_blank(img: QImage) -> bool:
    if img.isNull() or img.width() == 0 or img.height() == 0:
        return True
    sample = img.scaled(48, 27, Qt.AspectRatioMode.IgnoreAspectRatio)
    total_luma = 0.0
    max_luma = 0
    count = sample.width() * sample.height()
    for y in range(sample.height()):
        for x in range(sample.width()):
            c = sample.pixelColor(x, y)
            luma = int(0.299 * c.red() + 0.587 * c.green() + 0.114 * c.blue())
            total_luma += luma
            if luma > max_luma:
                max_luma = luma
    return (total_luma / max(1, count)) < 6.0 and max_luma < 20


def build_simulated_desktop(width: int = 1280, height: int = 720) -> QImage:
    """Create a crisp mock Windows+Linux desktop image for headless previews/tests."""
    img = QImage(width, height, QImage.Format.Format_RGBA8888)
    img.fill(QColor("#0f172a"))
    p = QPainter(img)
    p.setRenderHint(QPainter.RenderHint.Antialiasing, True)

    # Rich dusk nebula wallpaper
    bg = QLinearGradient(0, 0, width, height)
    bg.setColorAt(0.0, QColor("#111936"))
    bg.setColorAt(0.45, QColor("#1f163b"))
    bg.setColorAt(0.78, QColor("#2c1d4f"))
    bg.setColorAt(1.0, QColor("#0d2238"))
    p.fillRect(0, 0, width, height, bg)

    # Subtle glowing wallpaper orb
    orb = QLinearGradient(width * 0.25, height * 0.1, width * 0.78, height * 0.85)
    orb.setColorAt(0.0, QColor(124, 92, 255, 110))
    orb.setColorAt(0.5, QColor(0, 212, 255, 65))
    orb.setColorAt(1.0, QColor(245, 158, 11, 55))
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(orb)
    p.drawEllipse(int(width * 0.30), int(height * 0.12), int(width * 0.42), int(height * 0.64))

    # Subtle grid lines for clear vortex warping feedback
    p.setPen(QPen(QColor(255, 255, 255, 18), 1))
    step = max(48, width // 22)
    for x in range(0, width, step):
        p.drawLine(x, 0, x, height)
    for y in range(0, height, step):
        p.drawLine(0, y, width, y)

    # Mock top Linux bar
    p.setBrush(QColor(17, 17, 27, 220))
    p.setPen(QPen(QColor(124, 92, 255, 130), 1))
    p.drawRoundedRect(int(width * 0.04), 10, int(width * 0.92), 34, 12, 12)
    p.setPen(QColor("#e6e9f5"))
    p.setFont(QFont("Sans Serif", 10, QFont.Weight.Bold))
    p.drawText(int(width * 0.06), 32, "❖ Winux   •  [1]  2  3  4     Terminal — hyprctl")
    p.drawText(int(width * 0.76), 32, "CPU 18%  RAM 44%  20:06  ⏻")

    # Desktop icons
    icon_colors = ["#38bdf8", "#f59e0b", "#a855f7", "#22c55e", "#f43f5e"]
    icon_labels = ["Archivos", "Terminal", "Código", "Música", "Winux"]
    for i, (col, label) in enumerate(zip(icon_colors, icon_labels)):
        ix = 34
        iy = 74 + i * 88
        p.setBrush(QColor(col))
        p.setPen(Qt.PenStyle.NoPen)
        p.drawRoundedRect(ix, iy, 46, 46, 12, 12)
        p.setPen(QColor("#f1f5f9"))
        p.setFont(QFont("Sans Serif", 9))
        p.drawText(ix - 4, iy + 64, label)

    # Terminal window
    wx, wy, ww, wh = int(width * 0.14), int(height * 0.16), int(width * 0.42), int(height * 0.48)
    p.setBrush(QColor(13, 15, 24, 232))
    p.setPen(QPen(QColor("#7c5cff"), 2))
    p.drawRoundedRect(wx, wy, ww, wh, 12, 12)
    p.setBrush(QColor("#1e2336"))
    p.setPen(Qt.PenStyle.NoPen)
    p.drawRoundedRect(wx + 2, wy + 2, ww - 4, 30, 10, 10)
    for idx, c in enumerate(["#ef4444", "#f59e0b", "#22c55e"]):
        p.setBrush(QColor(c))
        p.drawEllipse(wx + 14 + idx * 18, wy + 11, 10, 10)
    p.setPen(QColor("#cbd5e1"))
    p.setFont(QFont("Monospace", 10))
    p.drawText(wx + 20, wy + 60, "winux@windows:~$ fastfetch")
    p.setPen(QColor("#38bdf8"))
    p.drawText(wx + 20, wy + 92, "  OS: Windows 11 + Winux Rice")
    p.setPen(QColor("#a78bfa"))
    p.drawText(wx + 20, wy + 118, "  WM: Hyprland Borders (DWM)")
    p.setPen(QColor("#fbbf24"))
    p.drawText(wx + 20, wy + 144, "  FX: Black Hole Shutdown Ready")
    p.setPen(QColor("#4ade80"))
    p.drawText(wx + 20, wy + 180, "[OK] Acrylic taskbar activo")
    p.drawText(wx + 20, wy + 206, "[OK] Rofi launcher en Alt+Space")

    # Secondary code/editor window
    bx, by, bw, bh = int(width * 0.59), int(height * 0.24), int(width * 0.34), int(height * 0.44)
    p.setBrush(QColor(22, 26, 42, 235))
    p.setPen(QPen(QColor("#00d4ff"), 2))
    p.drawRoundedRect(bx, by, bw, bh, 12, 12)
    p.setPen(QColor("#93c5fd"))
    p.setFont(QFont("Monospace", 10, QFont.Weight.Bold))
    p.drawText(bx + 18, by + 32, "winux_config.json")
    p.setPen(QColor("#e2e8f0"))
    p.setFont(QFont("Monospace", 10))
    lines = [
        "{",
        '  "animation": "black_hole",',
        '  "palette": "interstellar",',
        '  "taskbar": "acrylic_dock",',
        '  "top_bar": "floating_pill",',
        '  "tiling": true',
        "}",
    ]
    for idx, line in enumerate(lines):
        p.drawText(bx + 22, by + 68 + idx * 24, line)

    # Bottom floating Windows dock taskbar
    dw = int(width * 0.62)
    dx = (width - dw) // 2
    dy = height - 60
    p.setBrush(QColor(17, 17, 27, 225))
    p.setPen(QPen(QColor(255, 255, 255, 48), 1))
    p.drawRoundedRect(dx, dy, dw, 48, 16, 16)
    dock_colors = ["#38bdf8", "#7c5cff", "#f59e0b", "#22c55e", "#f43f5e", "#ec4899", "#06b6d4"]
    start_x = width // 2 - (len(dock_colors) * 44) // 2
    for i, col in enumerate(dock_colors):
        p.setBrush(QColor(col))
        p.setPen(Qt.PenStyle.NoPen)
        p.drawRoundedRect(start_x + i * 44, dy + 9, 30, 30, 8, 8)

    p.end()
    return img


def capture_desktop_image(screen: QScreen | None = None) -> QImage:
    """Capture the real desktop screen; fallback to a mock desktop if capture is blank."""
    target = screen or QGuiApplication.primaryScreen()
    if target is not None:
        try:
            pixmap = target.grabWindow(0)
            img = pixmap.toImage().convertToFormat(QImage.Format.Format_RGBA8888)
            if not _is_nearly_blank(img):
                return img
        except Exception:
            pass
    geom = target.geometry() if target is not None else None
    w = max(640, geom.width()) if geom is not None and geom.width() > 0 else 1280
    h = max(360, geom.height()) if geom is not None and geom.height() > 0 else 720
    return build_simulated_desktop(w, h)


def gather_mock_stats_lines() -> list[str]:
    info = SystemStatsProvider().static_info()
    return [f"{info.os_name} ({info.hostname})"]
