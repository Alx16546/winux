from __future__ import annotations

from datetime import datetime

from PySide6.QtCore import Qt, QTimer, Signal
from PySide6.QtGui import QColor, QGuiApplication, QPainter, QPen
from PySide6.QtWidgets import (
    QHBoxLayout,
    QLabel,
    QPushButton,
    QWidget,
)

from winux.config import TopBarConfig
from winux.core.system_stats import SystemStatsProvider, format_rate


ES_DAYS = ("lun", "mar", "mié", "jue", "vie", "sáb", "dom")
ES_MONTHS = ("ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic")


class LinuxTopBar(QWidget):
    """Optional Linux Waybar/Polybar-inspired status bar with floating pill/islands styles."""

    power_clicked = Signal()
    launcher_clicked = Signal()
    workspace_changed = Signal(int)

    def __init__(
        self,
        config: TopBarConfig,
        accent_color: str = "#7c5cff",
        stats_provider: SystemStatsProvider | None = None,
        parent: QWidget | None = None,
    ) -> None:
        super().__init__(parent)
        self._cfg = config
        self._accent = accent_color
        self._stats = stats_provider or SystemStatsProvider()
        self._workspace = 1
        self._active_title = "Escritorio"
        self._has_battery = False

        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating, True)

        self._root = QHBoxLayout(self)
        self._root.setContentsMargins(10, 0, 10, 0)
        self._root.setSpacing(8)

        # Left island
        self._left_box = QWidget(self)
        self._left_layout = QHBoxLayout(self._left_box)
        self._left_layout.setContentsMargins(10, 2, 10, 2)
        self._left_layout.setSpacing(6)

        self._logo_btn = QPushButton("❖ Winux")
        self._logo_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self._logo_btn.clicked.connect(self.launcher_clicked.emit)
        self._left_layout.addWidget(self._logo_btn)

        self._ws_buttons: list[QPushButton] = []
        for idx in range(1, 5):
            btn = QPushButton(str(idx))
            btn.setCursor(Qt.CursorShape.PointingHandCursor)
            btn.setFixedSize(22, 22)
            btn.clicked.connect(lambda _c=False, i=idx: self._select_ws(i))
            self._ws_buttons.append(btn)
            self._left_layout.addWidget(btn)

        self._title_lbl = QLabel(self._active_title)
        self._title_lbl.setMaximumWidth(280)
        self._left_layout.addWidget(self._title_lbl)

        # Center island (clock)
        self._center_box = QWidget(self)
        self._center_layout = QHBoxLayout(self._center_box)
        self._center_layout.setContentsMargins(14, 2, 14, 2)
        self._clock_lbl = QLabel("--:--")
        self._center_layout.addWidget(self._clock_lbl)

        # Right island (telemetry + power)
        self._right_box = QWidget(self)
        self._right_layout = QHBoxLayout(self._right_box)
        self._right_layout.setContentsMargins(10, 2, 8, 2)
        self._right_layout.setSpacing(10)

        self._cpu_lbl = QLabel("CPU 0%")
        self._ram_lbl = QLabel("RAM 0%")
        self._net_lbl = QLabel("↓ 0 KB/s")
        self._bat_lbl = QLabel("BAT --%")
        for lbl in (self._cpu_lbl, self._ram_lbl, self._net_lbl, self._bat_lbl):
            self._right_layout.addWidget(lbl)

        self._power_btn = QPushButton("⏻")
        self._power_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self._power_btn.setFixedSize(26, 22)
        self._power_btn.setToolTip("Abrir Menú de Energía Winux")
        self._power_btn.clicked.connect(self.power_clicked.emit)
        self._right_layout.addWidget(self._power_btn)

        self._root.addWidget(self._left_box)
        self._root.addStretch(1)
        self._root.addWidget(self._center_box)
        self._root.addStretch(1)
        self._root.addWidget(self._right_box)

        self._timer = QTimer(self)
        self._timer.setInterval(1200)
        self._timer.timeout.connect(self.refresh_stats)
        self._timer.start()

        self.refresh_stats()
        self.apply_config(config, accent_color)

    def _select_ws(self, idx: int) -> None:
        self._workspace = idx
        self._refresh_styles()
        self.workspace_changed.emit(idx)

    def set_active_window_title(self, title: str) -> None:
        clean = (title or "Escritorio").strip()
        if len(clean) > 36:
            clean = clean[:33] + "..."
        self._active_title = clean
        self._title_lbl.setText(clean)

    def apply_config(self, config: TopBarConfig, accent_color: str) -> None:
        self._cfg = config
        self._accent = accent_color

        for btn in self._ws_buttons:
            btn.setVisible(config.show_workspaces)
        self._title_lbl.setVisible(config.show_active_window)
        self._center_box.setVisible(config.show_clock)
        self._cpu_lbl.setVisible(config.show_cpu)
        self._ram_lbl.setVisible(config.show_ram)
        self._net_lbl.setVisible(config.show_network)
        self._bat_lbl.setVisible(config.show_battery and self._has_battery)
        self._power_btn.setVisible(config.show_power_button)

        self.reposition()
        self._refresh_styles()
        self.update()

    def reposition(self) -> None:
        screen = QGuiApplication.primaryScreen()
        geom = screen.availableGeometry() if screen is not None else None
        full = screen.geometry() if screen is not None else None
        ref = full if full is not None and full.width() > 0 else geom
        sw = ref.width() if ref is not None and ref.width() > 0 else 1280
        sh = ref.height() if ref is not None and ref.height() > 0 else 720
        sx = ref.x() if ref is not None else 0
        sy = ref.y() if ref is not None else 0

        h = max(28, min(44, self._cfg.height))
        if self._cfg.style == "full_bar":
            x, w = sx, sw
            y = sy if self._cfg.position == "top" else sy + sh - h
            self._root.setContentsMargins(6, 0, 6, 0)
        else:
            pad_x = max(14, int(sw * 0.015))
            x, w = sx + pad_x, sw - pad_x * 2
            y = sy + 6 if self._cfg.position == "top" else sy + sh - h - 6
            self._root.setContentsMargins(6, 0, 6, 0)

        self.setGeometry(x, y, max(480, w), h)

    def _refresh_styles(self) -> None:
        a = max(60, min(255, self._cfg.opacity))
        acc = QColor(self._accent)
        island_bg = (
            f"rgba(16, 19, 31, {a})"
            if self._cfg.style == "islands"
            else "transparent"
        )
        island_border = (
            f"1px solid rgba({acc.red()}, {acc.green()}, {acc.blue()}, 125)"
            if self._cfg.style == "islands"
            else "none"
        )
        for box in (self._left_box, self._center_box, self._right_box):
            box.setStyleSheet(
                f"QWidget {{ background-color: {island_bg}; border: {island_border}; border-radius: 12px; }}"
            )

        self._logo_btn.setStyleSheet(
            f"QPushButton {{ background-color: rgba({acc.red()}, {acc.green()}, {acc.blue()}, 75); "
            f"border: 1px solid rgba({acc.red()}, {acc.green()}, {acc.blue()}, 150); "
            f"border-radius: 8px; padding: 2px 9px; color: #f8fafc; font-weight: 700; font-size: 11px; }}"
            f"QPushButton:hover {{ background-color: {self._accent}; }}"
        )

        for idx, btn in enumerate(self._ws_buttons, start=1):
            if idx == self._workspace:
                btn.setStyleSheet(
                    f"QPushButton {{ background-color: {self._accent}; color: #ffffff; "
                    f"border: none; border-radius: 7px; font-weight: 700; font-size: 11px; padding: 0; }}"
                )
            else:
                btn.setStyleSheet(
                    "QPushButton { background-color: rgba(255,255,255,18); color: #94a0c4; "
                    "border: none; border-radius: 7px; font-size: 11px; padding: 0; }"
                    "QPushButton:hover { background-color: rgba(255,255,255,36); color: #f8fafc; }"
                )

        self._title_lbl.setStyleSheet("color: #cbd5e1; font-size: 11px; font-weight: 500; border: none; background: transparent;")
        self._clock_lbl.setStyleSheet("color: #f8fafc; font-size: 12px; font-weight: 700; border: none; background: transparent;")
        for lbl, col in [
            (self._cpu_lbl, "#38bdf8"),
            (self._ram_lbl, "#c084fc"),
            (self._net_lbl, "#4ade80"),
            (self._bat_lbl, "#fbbf24"),
        ]:
            lbl.setStyleSheet(
                f"color: {col}; font-size: 11px; font-weight: 600; border: none; background: transparent;"
            )

        self._power_btn.setStyleSheet(
            "QPushButton { background-color: rgba(239, 68, 68, 68); color: #fecaca; "
            "border: 1px solid rgba(239, 68, 68, 160); border-radius: 8px; font-size: 13px; padding: 0; }"
            "QPushButton:hover { background-color: #ef4444; color: #ffffff; }"
        )

    def refresh_stats(self) -> None:
        snap = self._stats.snapshot()
        now = datetime.now()
        now_txt = f"{ES_DAYS[now.weekday()]} {now.day:02d} {ES_MONTHS[now.month - 1]}  •  {now:%H:%M}"
        self._clock_lbl.setText(now_txt)
        self._cpu_lbl.setText(f"CPU {snap.cpu_percent:.0f}%")
        self._ram_lbl.setText(f"RAM {snap.ram_percent:.0f}%")
        self._net_lbl.setText(f"↓ {format_rate(snap.net_rx_kbps)}")
        self._has_battery = snap.battery_percent is not None
        if self._has_battery:
            plug = "⚡" if snap.battery_plugged else ""
            self._bat_lbl.setText(f"{plug}{snap.battery_percent}%")
        self._bat_lbl.setVisible(self._cfg.show_battery and self._has_battery)

    def paintEvent(self, event) -> None:
        if self._cfg.style == "islands":
            return
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        a = max(60, min(255, self._cfg.opacity))
        acc = QColor(self._accent)
        p.setBrush(QColor(15, 18, 30, a))
        if self._cfg.style == "floating_pill":
            p.setPen(QPen(QColor(acc.red(), acc.green(), acc.blue(), 120), 1.2))
            p.drawRoundedRect(self.rect().adjusted(1, 1, -1, -1), 12, 12)
        else:
            p.setPen(QPen(QColor(acc.red(), acc.green(), acc.blue(), 100), 1.0))
            p.drawRect(self.rect().adjusted(0, 0, -1, -1))
        p.end()
