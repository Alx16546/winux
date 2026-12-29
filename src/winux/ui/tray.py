from __future__ import annotations

import math

from PySide6.QtCore import QPointF, Qt
from PySide6.QtGui import (
    QAction,
    QBrush,
    QColor,
    QIcon,
    QPainter,
    QPen,
    QPixmap,
    QRadialGradient,
)
from PySide6.QtWidgets import QMenu, QSystemTrayIcon


def build_winux_icon(size: int = 64) -> QIcon:
    """Procedurally paint a crisp cosmic black-hole swirl icon with zero external assets."""
    pm = QPixmap(size, size)
    pm.fill(Qt.GlobalColor.transparent)
    p = QPainter(pm)
    p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
    c = size / 2.0

    # Deep dark badge
    p.setBrush(QColor("#0d0f18"))
    p.setPen(QPen(QColor("#7c5cff"), max(2.0, size * 0.05)))
    p.drawRoundedRect(2, 2, size - 4, size - 4, size * 0.28, size * 0.28)

    # Cosmic accretion glow
    grad = QRadialGradient(QPointF(c, c), size * 0.42)
    grad.setColorAt(0.0, QColor(245, 158, 11, 255))
    grad.setColorAt(0.45, QColor(124, 92, 255, 220))
    grad.setColorAt(1.0, QColor(0, 212, 255, 0))
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QBrush(grad))
    p.drawEllipse(QPointF(c, c), size * 0.42, size * 0.42)

    # Tilted accretion belt
    p.save()
    p.translate(c, c)
    p.rotate(-18)
    p.setPen(QPen(QColor("#fbbf24"), max(2.5, size * 0.075)))
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.drawEllipse(QPointF(0, 0), size * 0.34, size * 0.12)
    p.restore()

    # Black event horizon core
    p.setBrush(QColor("#020206"))
    p.setPen(QPen(QColor("#fef08a"), max(1.2, size * 0.03)))
    p.drawEllipse(QPointF(c, c), size * 0.18, size * 0.18)

    p.end()
    return QIcon(pm)


class WinuxTrayIcon(QSystemTrayIcon):
    """System tray controller providing fast access to Winux features."""

    def __init__(self, controller, parent=None) -> None:
        super().__init__(build_winux_icon(64), parent)
        self._ctrl = controller
        self.setToolTip("Winux — Personalización Windows + Linux")

        menu = QMenu()
        menu.setStyleSheet(
            "QMenu { background-color: #141726; color: #f1f5f9; border: 1px solid #2e3654; "
            "border-radius: 10px; padding: 6px; }"
            "QMenu::item { padding: 7px 18px; border-radius: 6px; }"
            "QMenu::item:selected { background-color: #7c5cff; color: #ffffff; }"
            "QMenu::separator { height: 1px; background: #242a42; margin: 4px 8px; }"
        )

        actions: list[tuple[str, object]] = [
            ("Abrir Centro de Control", controller.show_control_center),
            ("Menú de Energía Winux", controller.open_power_menu),
            ("Probar Agujero Negro", lambda: controller.preview_animation("black_hole")),
            ("Lanzador rápido (Rofi)", controller.toggle_rofi),
            ("Alternar Barra Linux", controller.toggle_top_bar),
        ]
        for label, cb in actions:
            act = QAction(label, menu)
            act.triggered.connect(cb)
            menu.addAction(act)

        menu.addSeparator()
        restore_act = QAction("Restaurar barra original", menu)
        restore_act.triggered.connect(controller.restore_taskbar_only)
        menu.addAction(restore_act)

        quit_act = QAction("Salir de Winux", menu)
        quit_act.triggered.connect(controller.quit_app)
        menu.addAction(quit_act)

        self.setContextMenu(menu)
        self.activated.connect(self._on_activated)

    def _on_activated(self, reason) -> None:
        if reason == QSystemTrayIcon.ActivationReason.Trigger:
            self._ctrl.show_control_center()
