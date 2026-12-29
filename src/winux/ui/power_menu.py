from __future__ import annotations

from PySide6.QtCore import Qt, Signal
from PySide6.QtGui import QColor, QGuiApplication, QKeyEvent, QPainter
from PySide6.QtWidgets import (
    QComboBox,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QVBoxLayout,
    QWidget,
)

from winux.effects.overlay import ANIMATION_NAMES
from winux.platform.base import PowerAction


class _PowerActionCard(QPushButton):
    def __init__(
        self, icon: str, label: str, hint: str, accent: str, parent: QWidget | None = None
    ) -> None:
        super().__init__(parent)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setFixedSize(138, 136)
        self.setStyleSheet(
            f"QPushButton {{ background-color: rgba(20, 24, 38, 225); "
            f"border: 1.5px solid rgba(255, 255, 255, 36); border-radius: 16px; }}"
            f"QPushButton:hover {{ background-color: rgba(28, 33, 54, 245); "
            f"border: 2px solid {accent}; }}"
        )
        col = QVBoxLayout(self)
        col.setAlignment(Qt.AlignmentFlag.AlignCenter)
        col.setSpacing(6)

        icon_lbl = QLabel(icon)
        icon_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        icon_lbl.setStyleSheet(
            f"font-size: 34px; color: {accent}; background: transparent; border: none;"
        )
        title_lbl = QLabel(label)
        title_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        title_lbl.setStyleSheet(
            "font-size: 14px; font-weight: 700; color: #f8fafc; background: transparent; border: none;"
        )
        hint_lbl = QLabel(hint)
        hint_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        hint_lbl.setStyleSheet(
            "font-size: 11px; color: #94a0c4; background: transparent; border: none;"
        )
        col.addWidget(icon_lbl)
        col.addWidget(title_lbl)
        col.addWidget(hint_lbl)


class PowerMenuOverlay(QWidget):
    """Glassmorphic fullscreen power menu triggering Winux shutdown animations."""

    action_selected = Signal(object, str)  # (PowerAction, animation_key)

    def __init__(
        self, default_animation: str = "black_hole", parent: QWidget | None = None
    ) -> None:
        super().__init__(parent)
        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setFocusPolicy(Qt.FocusPolicy.StrongFocus)

        screen = QGuiApplication.primaryScreen()
        geom = screen.geometry() if screen is not None else None
        if geom is not None and geom.width() > 0 and geom.height() > 0:
            self.setGeometry(geom)
        else:
            self.resize(1280, 720)

        root = QVBoxLayout(self)
        root.setAlignment(Qt.AlignmentFlag.AlignCenter)
        root.setSpacing(24)

        title = QLabel("Menú de Energía Winux")
        title.setAlignment(Qt.AlignmentFlag.AlignCenter)
        title.setStyleSheet(
            "font-size: 28px; font-weight: 800; color: #f8fafc; background: transparent;"
        )
        subtitle = QLabel("Elige una acción para lanzar tu animación de apagado")
        subtitle.setAlignment(Qt.AlignmentFlag.AlignCenter)
        subtitle.setStyleSheet(
            "font-size: 14px; color: #a5b4fc; background: transparent;"
        )
        root.addWidget(title)
        root.addWidget(subtitle)

        cards_row = QHBoxLayout()
        cards_row.setSpacing(14)
        cards_row.setAlignment(Qt.AlignmentFlag.AlignCenter)

        specs = [
            ("⏻", "Apagar", "Animación + Apagar", "#ef4444", PowerAction.SHUTDOWN),
            ("↻", "Reiniciar", "Animación + Reinicio", "#f59e0b", PowerAction.RESTART),
            ("☾", "Suspender", "Bajo consumo", "#38bdf8", PowerAction.SLEEP),
            ("🔒", "Bloquear", "Bloquea tu sesión", "#a855f7", PowerAction.LOCK),
            ("✦", "Vista Previa", "Sin apagar el PC", "#22c55e", PowerAction.PREVIEW),
        ]
        for icon, label, hint, color, action in specs:
            card = _PowerActionCard(icon, label, hint, color, self)
            card.clicked.connect(lambda _c=False, act=action: self._emit_action(act))
            cards_row.addWidget(card)
        root.addLayout(cards_row)

        anim_row = QHBoxLayout()
        anim_row.setAlignment(Qt.AlignmentFlag.AlignCenter)
        anim_row.setSpacing(10)
        anim_lbl = QLabel("Efecto visual:")
        anim_lbl.setStyleSheet("color: #cbd5e1; font-size: 13px; background: transparent;")
        self._anim_combo = QComboBox()
        self._anim_combo.setStyleSheet(
            "QComboBox { background-color: rgba(22, 26, 42, 235); border: 1.5px solid rgba(124, 92, 255, 165); "
            "border-radius: 10px; padding: 7px 14px; color: #f8fafc; font-weight: 600; min-width: 190px; }"
            "QComboBox:hover { border-color: #a78bfa; }"
            "QComboBox::drop-down { border: none; width: 24px; }"
            "QComboBox QAbstractItemView { background-color: #141726; border: 1px solid #3a4266; "
            "color: #f8fafc; selection-background-color: #7c5cff; outline: none; }"
        )
        for key, label in ANIMATION_NAMES.items():
            self._anim_combo.addItem(label, key)
        idx = self._anim_combo.findData(default_animation)
        if idx >= 0:
            self._anim_combo.setCurrentIndex(idx)
        anim_row.addWidget(anim_lbl)
        anim_row.addWidget(self._anim_combo)
        root.addLayout(anim_row)

        esc_hint = QLabel("Pulsa ESC o haz clic fuera para cancelar")
        esc_hint.setAlignment(Qt.AlignmentFlag.AlignCenter)
        esc_hint.setStyleSheet("color: #94a0c4; font-size: 12px; background: transparent;")
        root.addWidget(esc_hint)

    def set_default_animation(self, animation_key: str) -> None:
        idx = self._anim_combo.findData(animation_key)
        if idx >= 0:
            self._anim_combo.setCurrentIndex(idx)

    def _emit_action(self, action: PowerAction) -> None:
        anim = str(self._anim_combo.currentData() or "black_hole")
        self.hide()
        self.action_selected.emit(action, anim)

    def keyPressEvent(self, event: QKeyEvent) -> None:
        if event.key() == Qt.Key.Key_Escape:
            self.hide()
            return
        super().keyPressEvent(event)

    def mousePressEvent(self, event) -> None:
        child = self.childAt(event.position().toPoint())
        if child is None:
            self.hide()
            return
        super().mousePressEvent(event)

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.fillRect(self.rect(), QColor(6, 8, 16, 205))
        p.end()
