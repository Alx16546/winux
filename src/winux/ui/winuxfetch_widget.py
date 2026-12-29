from __future__ import annotations

from PySide6.QtCore import Qt, QTimer
from PySide6.QtGui import QColor, QFont, QGuiApplication, QPainter, QPen
from PySide6.QtWidgets import (
    QHBoxLayout,
    QLabel,
    QProgressBar,
    QVBoxLayout,
    QWidget,
)

from winux.config import LinuxDetailsConfig
from winux.core.system_stats import SystemStatsProvider

WINUX_ASCII = """\
 ▄██▄  ▄██▄
 ▀██▀  ▀██▀
 ▄██▄  ▄██▄
 ▀██▀  ▀██▀
  \\ WINUX /"""


class WinuxFetchWidget(QWidget):
    """Desktop HUD inspired by Linux Neofetch/Fastfetch with live CPU/RAM gauges."""

    def __init__(
        self,
        config: LinuxDetailsConfig,
        active_preset: str = "cosmic_black_hole",
        accent_color: str = "#7c5cff",
        stats_provider: SystemStatsProvider | None = None,
        parent: QWidget | None = None,
    ) -> None:
        super().__init__(parent)
        self._cfg = config
        self._accent = accent_color
        self._preset = active_preset
        self._stats = stats_provider or SystemStatsProvider()
        self._static = self._stats.static_info()

        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.Tool
            | Qt.WindowType.WindowStaysOnBottomHint
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating, True)
        self.setFixedSize(365, 198)

        root = QHBoxLayout(self)
        root.setContentsMargins(16, 14, 16, 14)
        root.setSpacing(14)

        self._ascii = QLabel(WINUX_ASCII)
        self._ascii.setFont(QFont("Monospace", 10, QFont.Weight.Bold))
        self._ascii.setAlignment(Qt.AlignmentFlag.AlignCenter)
        root.addWidget(self._ascii)

        info_col = QVBoxLayout()
        info_col.setSpacing(4)

        self._host_lbl = QLabel(f"winux@{self._static.hostname}")
        self._host_lbl.setFont(QFont("Monospace", 10, QFont.Weight.Bold))
        self._os_lbl = QLabel(f"OS:     {self._static.os_name}")
        self._up_lbl = QLabel("Uptime: —")
        self._preset_lbl = QLabel(f"Perfil: {self._preset}")
        self._disk_lbl = QLabel("Disco:  —")
        for lbl in (self._os_lbl, self._up_lbl, self._preset_lbl, self._disk_lbl):
            lbl.setFont(QFont("Monospace", 9))
            lbl.setStyleSheet("color: #cbd5e1; background: transparent;")

        self._cpu_bar = self._make_bar("CPU ")
        self._ram_bar = self._make_bar("RAM ")

        info_col.addWidget(self._host_lbl)
        info_col.addWidget(self._os_lbl)
        info_col.addWidget(self._up_lbl)
        info_col.addWidget(self._preset_lbl)
        info_col.addWidget(self._disk_lbl)
        info_col.addSpacing(4)
        info_col.addWidget(self._cpu_bar)
        info_col.addWidget(self._ram_bar)
        root.addLayout(info_col, 1)

        self._timer = QTimer(self)
        self._timer.setInterval(2000)
        self._timer.timeout.connect(self.refresh)
        self._timer.start()

        self.apply_config(config, active_preset, accent_color)
        self.refresh()

    def _make_bar(self, prefix: str) -> QProgressBar:
        bar = QProgressBar()
        bar.setRange(0, 100)
        bar.setValue(0)
        bar.setFixedHeight(14)
        bar.setFormat(f"{prefix}%p%")
        return bar

    def apply_config(
        self, config: LinuxDetailsConfig, active_preset: str, accent_color: str
    ) -> None:
        self._cfg = config
        self._preset = active_preset
        self._accent = accent_color
        self.setAttribute(
            Qt.WidgetAttribute.WA_TransparentForMouseEvents, config.winuxfetch_click_through
        )
        self._ascii.setStyleSheet(f"color: {accent_color}; background: transparent;")
        self._host_lbl.setStyleSheet(f"color: {accent_color}; background: transparent;")
        self._preset_lbl.setText(f"Perfil: {active_preset}")

        bar_style = (
            "QProgressBar { background-color: rgba(255,255,255,22); border: none; "
            "border-radius: 5px; color: #f8fafc; font-size: 9px; font-weight: 700; text-align: center; }"
            f"QProgressBar::chunk {{ background-color: {accent_color}; border-radius: 5px; }}"
        )
        self._cpu_bar.setStyleSheet(bar_style)
        self._ram_bar.setStyleSheet(bar_style)
        self.reposition()
        self.update()

    def reposition(self) -> None:
        screen = QGuiApplication.primaryScreen()
        if screen is None:
            return
        geom = screen.availableGeometry()
        pad = 22
        top_offset = 46
        pos = self._cfg.winuxfetch_position
        if pos == "top_left":
            x, y = geom.x() + pad, geom.y() + top_offset
        elif pos == "bottom_left":
            x, y = geom.x() + pad, geom.bottom() - self.height() - pad
        elif pos == "bottom_right":
            x, y = geom.right() - self.width() - pad, geom.bottom() - self.height() - pad
        else:
            x, y = geom.right() - self.width() - pad, geom.y() + top_offset
        self.move(x, y)

    def refresh(self) -> None:
        snap = self._stats.snapshot()
        self._up_lbl.setText(f"Uptime: {snap.uptime_str}")
        self._disk_lbl.setText(
            f"Disco:  {snap.disk_used_gb:.0f}/{snap.disk_total_gb:.0f} GB ({snap.disk_percent:.0f}%)"
        )
        self._cpu_bar.setValue(int(round(snap.cpu_percent)))
        self._ram_bar.setValue(int(round(snap.ram_percent)))

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        a = max(80, min(255, self._cfg.winuxfetch_opacity))
        acc = QColor(self._accent)
        p.setBrush(QColor(12, 15, 25, a))
        p.setPen(QPen(QColor(acc.red(), acc.green(), acc.blue(), 145), 1.4))
        p.drawRoundedRect(self.rect().adjusted(1, 1, -1, -1), 14, 14)
        p.end()
