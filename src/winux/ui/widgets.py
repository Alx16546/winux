from __future__ import annotations

from PySide6.QtCore import QRectF, QSize, Qt, Signal
from PySide6.QtGui import QBrush, QColor, QFont, QLinearGradient, QPainter, QPen
from PySide6.QtWidgets import (
    QCheckBox,
    QColorDialog,
    QFrame,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QVBoxLayout,
    QWidget,
)

from winux.config import PresetMeta, TaskbarConfig


class ToggleSwitch(QCheckBox):
    """Smooth custom-painted pill toggle switch."""

    def __init__(
        self, checked: bool = False, accent_color: str = "#7c5cff", parent: QWidget | None = None
    ) -> None:
        super().__init__(parent)
        self._accent = QColor(accent_color)
        self.setChecked(checked)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setFixedSize(46, 26)

    def set_accent_color(self, hex_color: str) -> None:
        self._accent = QColor(hex_color)
        self.update()

    def sizeHint(self) -> QSize:
        return QSize(46, 26)

    def hitButton(self, pos) -> bool:
        return self.contentsRect().contains(pos)

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        rect = QRectF(1, 2, 44, 22)
        bg = self._accent if self.isChecked() else QColor("#2a304a")
        if not self.isEnabled():
            bg.setAlpha(110)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(bg)
        p.drawRoundedRect(rect, 11, 11)

        thumb_x = 24.0 if self.isChecked() else 4.0
        p.setBrush(QColor("#f8fafc"))
        p.drawEllipse(QRectF(thumb_x, 4.5, 17.0, 17.0))
        p.end()


class SettingCard(QFrame):
    """Rounded card container with title, description, and optional right-hand control."""

    def __init__(
        self,
        title: str,
        description: str = "",
        control: QWidget | None = None,
        parent: QWidget | None = None,
    ) -> None:
        super().__init__(parent)
        self.setObjectName("settingCard")
        outer = QHBoxLayout(self)
        outer.setContentsMargins(16, 12, 16, 12)
        outer.setSpacing(14)

        text_col = QVBoxLayout()
        text_col.setSpacing(2)
        title_lbl = QLabel(title)
        title_lbl.setObjectName("cardTitle")
        text_col.addWidget(title_lbl)
        if description:
            desc_lbl = QLabel(description)
            desc_lbl.setObjectName("cardDesc")
            desc_lbl.setWordWrap(True)
            text_col.addWidget(desc_lbl)
        outer.addLayout(text_col, 1)

        if control is not None:
            outer.addWidget(control, 0, Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)


class ColorSwatchButton(QPushButton):
    """Color picker button showing a crisp swatch and hex value."""

    color_changed = Signal(str)

    def __init__(self, hex_color: str = "#7c5cff", parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self._color = hex_color
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setMinimumWidth(116)
        self._sync_style()
        self.clicked.connect(self._pick_color)

    @property
    def color(self) -> str:
        return self._color

    def set_color(self, hex_color: str) -> None:
        if hex_color and hex_color.startswith("#"):
            self._color = hex_color.lower()
            self._sync_style()

    def _sync_style(self) -> None:
        c = QColor(self._color)
        luma = 0.299 * c.red() + 0.587 * c.green() + 0.114 * c.blue()
        text_col = "#0d0f18" if luma > 165 else "#f8fafc"
        self.setText(self._color.upper())
        self.setStyleSheet(
            f"QPushButton {{ background-color: {self._color}; color: {text_col}; "
            f"border: 1px solid rgba(255,255,255,0.28); border-radius: 8px; "
            f"padding: 6px 12px; font-weight: 700; }}"
        )

    def _pick_color(self) -> None:
        chosen = QColorDialog.getColor(QColor(self._color), self, "Elegir color")
        if chosen.isValid():
            self._color = chosen.name().lower()
            self._sync_style()
            self.color_changed.emit(self._color)


class PresetCard(QPushButton):
    """Interactive profile preset card with color dots and active border highlight."""

    def __init__(
        self, preset: PresetMeta, active: bool = False, parent: QWidget | None = None
    ) -> None:
        super().__init__(parent)
        self._preset = preset
        self._active = active
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setMinimumHeight(92)
        self.setCheckable(True)
        self.setChecked(active)

        layout = QVBoxLayout(self)
        layout.setContentsMargins(14, 12, 14, 12)
        layout.setSpacing(6)

        top = QHBoxLayout()
        title = QLabel(preset.name)
        title.setStyleSheet("font-size: 13px; font-weight: 700; color: #f8fafc; background: transparent;")
        top.addWidget(title, 1)

        for col in preset.colors:
            dot = QFrame()
            dot.setFixedSize(12, 12)
            dot.setStyleSheet(
                f"background-color: {col}; border-radius: 6px; border: 1px solid rgba(255,255,255,0.35);"
            )
            top.addWidget(dot)
        layout.addLayout(top)

        sub = QLabel(preset.subtitle)
        sub.setWordWrap(True)
        sub.setStyleSheet("font-size: 11px; color: #94a0c4; background: transparent;")
        layout.addWidget(sub)
        self.set_active(active)

    def set_active(self, active: bool) -> None:
        self._active = active
        self.setChecked(active)
        border = self._preset.colors[0] if active else "#242a42"
        bg = "#1c2138" if active else "#141726"
        self.setStyleSheet(
            f"QPushButton {{ background-color: {bg}; border: 1.5px solid {border}; "
            f"border-radius: 12px; text-align: left; }}"
            f"QPushButton:hover {{ background-color: #1f2540; border-color: {self._preset.colors[0]}; }}"
        )


class TaskbarPreviewWidget(QWidget):
    """Live miniature Windows desktop showing real-time taskbar customization."""

    def __init__(self, config: TaskbarConfig, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self._config = config
        self.setMinimumHeight(138)
        self.setMaximumHeight(156)

    def update_config(self, config: TaskbarConfig) -> None:
        self._config = config
        self.update()

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        w = self.width()
        h = self.height()

        # Mini nebula wallpaper frame
        outer = QRectF(0, 0, w, h)
        bg = QLinearGradient(0, 0, w, h)
        bg.setColorAt(0.0, QColor("#121a3a"))
        bg.setColorAt(0.5, QColor("#2a194d"))
        bg.setColorAt(1.0, QColor("#0d2842"))
        p.setPen(QPen(QColor("#2c3454"), 1.5))
        p.setBrush(QBrush(bg))
        p.drawRoundedRect(outer.adjusted(1, 1, -1, -1), 12, 12)

        # Wallpaper diagonal accent ribbons for transparency visibility
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(124, 92, 255, 78))
        p.drawEllipse(QRectF(w * 0.12, h * 0.25, w * 0.36, h * 0.9))
        p.setBrush(QColor(0, 212, 255, 62))
        p.drawEllipse(QRectF(w * 0.58, h * 0.32, w * 0.32, h * 0.85))
        p.setBrush(QColor(245, 158, 11, 52))
        p.drawEllipse(QRectF(w * 0.40, h * 0.48, w * 0.22, h * 0.65))

        cfg = self._config
        p.setPen(QColor(241, 245, 249, 175))
        p.setFont(QFont("Sans Serif", 9, QFont.Weight.Bold))
        label_style = cfg.style.upper() if cfg.enabled else "WINDOWS DEFAULT"
        p.drawText(
            14,
            22,
            f"Vista previa en vivo  •  Estilo: {label_style}"
            + ("  •  Dock flotante" if cfg.floating_dock else ""),
        )

        if cfg.enabled and cfg.style == "hidden":
            p.setPen(QColor("#94a0c4"))
            p.setFont(QFont("Sans Serif", 10))
            p.drawText(
                self.rect(),
                Qt.AlignmentFlag.AlignCenter,
                "Barra de tareas oculta (útil con la Barra Linux)",
            )
            p.end()
            return

        bar_h_map = {"small": 28, "normal": 34, "large": 42}
        bar_h = bar_h_map.get(cfg.size, 34)
        margin_x = (
            int(w * (cfg.dock_margin_percent / 100.0))
            if cfg.enabled and cfg.floating_dock
            else 2
        )
        margin_x = max(2, min(margin_x, int(w * 0.28)))
        bar_y = h - bar_h - (8 if cfg.enabled and cfg.floating_dock else 2)
        bar_rect = QRectF(margin_x, bar_y, w - margin_x * 2, bar_h)
        radius = (
            float(min(cfg.dock_corner_radius, bar_h // 2))
            if cfg.enabled and cfg.floating_dock
            else 0.0
        )

        base_col = QColor(cfg.color)
        if not cfg.enabled or cfg.style == "default":
            fill = QColor(28, 32, 46, 225)
            border = QColor(255, 255, 255, 35)
        elif cfg.style == "transparent":
            fill = QColor(base_col.red(), base_col.green(), base_col.blue(), 18)
            border = QColor(255, 255, 255, 42)
        elif cfg.style == "blur":
            fill = QColor(
                base_col.red(), base_col.green(), base_col.blue(), min(220, max(55, cfg.opacity // 2))
            )
            border = QColor(255, 255, 255, 58)
        elif cfg.style == "acrylic":
            fill = QColor(
                base_col.red(), base_col.green(), base_col.blue(), max(40, min(230, cfg.opacity))
            )
            border = QColor(255, 255, 255, 78)
        else:  # solid
            fill = QColor(base_col.red(), base_col.green(), base_col.blue(), 252)
            border = QColor(255, 255, 255, 48)

        p.setBrush(fill)
        p.setPen(QPen(border, 1.2))
        p.drawRoundedRect(bar_rect, radius, radius)

        # Draw miniature taskbar icons
        icon_cols = ["#38bdf8"]  # Windows logo
        if not cfg.hide_search:
            icon_cols.append("#cbd5e1")
        if not cfg.hide_task_view:
            icon_cols.append("#94a3b8")
        icon_cols.extend(["#7c5cff", "#f59e0b", "#22c55e", "#f43f5e"])

        icon_sz = max(14, bar_h - 14)
        gap = 8
        total_w = len(icon_cols) * (icon_sz + gap) - gap
        if cfg.alignment == "left":
            sx = bar_rect.left() + 14
        else:
            sx = bar_rect.center().x() - total_w / 2.0
        sy = bar_rect.center().y() - icon_sz / 2.0

        p.setPen(Qt.PenStyle.NoPen)
        for i, ic in enumerate(icon_cols):
            p.setBrush(QColor(ic))
            p.drawRoundedRect(QRectF(sx + i * (icon_sz + gap), sy, icon_sz, icon_sz), 4, 4)

        # Widgets indicator on left when visible
        if not cfg.hide_widgets and cfg.alignment == "center":
            p.setBrush(QColor(255, 255, 255, 85))
            p.drawRoundedRect(
                QRectF(bar_rect.left() + 12, bar_rect.center().y() - 6, 26, 12), 4, 4
            )

        # Mini clock on right
        p.setPen(QColor(241, 245, 249, 225))
        p.setFont(QFont("Monospace", 8))
        clock_txt = "20:06:42" if cfg.show_clock_seconds else "20:06"
        p.drawText(
            QRectF(bar_rect.right() - 68, bar_rect.top(), 58, bar_rect.height()),
            Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignRight,
            clock_txt,
        )
        p.end()
