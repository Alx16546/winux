from __future__ import annotations

import psutil
from PySide6.QtCore import QRect
from PySide6.QtGui import QColor, QFont, QPainter

DISTRO_HEADERS: dict[str, str] = {
    "Winux OS": "Winux OS 1.0 LTS (x86_64) — Linux-styled Windows Kernel",
    "Arch Linux": "Arch Linux 6.12.6-arch1-1 (tty1) — systemd shutdown",
    "Ubuntu 24.04": "Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-generic x86_64)",
    "Fedora Workstation": "Fedora Linux 41 (Workstation Edition) — shutdown target",
    "Debian GNU/Linux": "Debian GNU/Linux 12 (bookworm) — halt sequence",
}


class SystemdShutdownRenderer:
    """Authentic verbose Linux systemd TTY shutdown sequence renderer."""

    def __init__(self, distro: str = "Arch Linux", action_label: str = "Power Off") -> None:
        self._distro = distro if distro in DISTRO_HEADERS else "Arch Linux"
        self._action_label = action_label
        self._lines = self._build_lines()

    def _build_lines(self) -> list[tuple[str, str]]:
        # Tuple of (tag, message) where tag is 'INFO' | 'OK' | 'STOP' | 'FINAL'
        procs: list[str] = []
        try:
            seen: set[str] = set()
            for proc in psutil.process_iter(["name"]):
                name = (proc.info.get("name") or "").strip()
                if name and name.lower() not in seen and len(name) < 32:
                    seen.add(name.lower())
                    procs.append(name)
                if len(procs) >= 7:
                    break
        except Exception:
            procs = ["explorer.exe", "dwm.exe", "winux.exe", "audiodg.exe"]

        lines: list[tuple[str, str]] = [
            ("INFO", f":: {DISTRO_HEADERS[self._distro]}"),
            ("INFO", f":: Initiating target: {self._action_label}"),
            ("OK", "Stopped target Graphical Interface."),
            ("OK", "Stopped target Multi-User System."),
            ("OK", "Stopped Winux Taskbar Acrylic Compositor."),
            ("OK", "Stopped Hyprland DWM Border Manager."),
            ("OK", "Stopped Rofi Global Hotkey Daemon."),
        ]
        for name in procs:
            lines.append(("STOP", f"Stopping process {name}..."))
            lines.append(("OK", f"Stopped {name}."))

        lines.extend(
            [
                ("OK", "Saved random seed and taskbar registry backup."),
                ("OK", "Closed D-Bus System Message Bus."),
                ("OK", "Stopped Network Manager."),
                ("OK", "Unmounted /mnt/windows/users."),
                ("OK", "Unmounted /tmp."),
                ("OK", "Reached target Unmount All Filesystems."),
                ("OK", "Reached target Late Shutdown Services."),
                ("OK", "Reached target System Power Off."),
                ("FINAL", f"[  OK  ] reboot: {self._action_label}."),
            ]
        )
        return lines

    def render(self, painter: QPainter, rect: QRect, progress: float) -> None:
        t = max(0.0, min(1.0, float(progress)))
        painter.save()
        painter.fillRect(rect, QColor(4, 6, 8))

        if t >= 0.99:
            painter.fillRect(rect, QColor(0, 0, 0))
            painter.restore()
            return

        font = QFont("Monospace")
        font.setPixelSize(max(13, min(18, rect.height() // 44)))
        font.setStyleHint(QFont.StyleHint.TypeWriter)
        painter.setFont(font)
        line_h = font.pixelSize() + 8
        margin_x = 32
        margin_y = 32

        visible_fraction = min(1.0, t / 0.86)
        count = max(1, int(len(self._lines) * visible_fraction))
        max_rows = max(4, (rect.height() - margin_y * 2) // line_h)
        start_idx = max(0, count - max_rows)
        shown = self._lines[start_idx:count]

        y = rect.y() + margin_y + font.pixelSize()
        for tag, msg in shown:
            if tag == "INFO":
                painter.setPen(QColor("#60a5fa"))
                painter.drawText(rect.x() + margin_x, y, msg)
            elif tag == "OK":
                painter.setPen(QColor("#d1d5db"))
                painter.drawText(rect.x() + margin_x, y, "[")
                painter.setPen(QColor("#22c55e"))
                painter.drawText(rect.x() + margin_x + font.pixelSize() * 1.1, y, "  OK  ")
                painter.setPen(QColor("#d1d5db"))
                painter.drawText(
                    rect.x() + margin_x + font.pixelSize() * 4.9, y, f"] {msg}"
                )
            elif tag == "STOP":
                painter.setPen(QColor("#f59e0b"))
                painter.drawText(rect.x() + margin_x, y, f"         {msg}")
            else:
                painter.setPen(QColor("#f8fafc"))
                painter.drawText(rect.x() + margin_x, y, msg)
            y += line_h

        # Blinking TTY block cursor
        if int(t * 14) % 2 == 0 and t < 0.92:
            painter.fillRect(
                rect.x() + margin_x,
                y - font.pixelSize() + 4,
                max(8, int(font.pixelSize() * 0.58)),
                font.pixelSize(),
                QColor("#e5e7eb"),
            )

        # Fade to pure black at end
        if t > 0.90:
            alpha = int(255 * ((t - 0.90) / 0.10))
            painter.fillRect(rect, QColor(0, 0, 0, min(255, alpha)))
        painter.restore()
