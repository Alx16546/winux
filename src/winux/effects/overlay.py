from __future__ import annotations

import time
from typing import Protocol

from PySide6.QtCore import Qt, QTimer, Signal
from PySide6.QtGui import QColor, QCursor, QFont, QGuiApplication, QKeyEvent, QPainter
from PySide6.QtWidgets import QWidget

from winux.config import ShutdownFxConfig
from winux.core.sound_fx import generate_black_hole_wav, generate_crt_wav, play_wav_async
from winux.effects.black_hole import BlackHoleRenderer
from winux.effects.capture import capture_desktop_image
from winux.effects.crt_fx import CrtShutdownRenderer
from winux.effects.glitch_fx import GlitchVortexRenderer
from winux.effects.matrix_fx import MatrixDissolveRenderer
from winux.effects.systemd_fx import SystemdShutdownRenderer
from winux.platform.base import PowerAction

ACTION_LABELS: dict[PowerAction, str] = {
    PowerAction.SHUTDOWN: "Apagar sistema",
    PowerAction.RESTART: "Reiniciar sistema",
    PowerAction.SLEEP: "Suspender equipo",
    PowerAction.LOCK: "Bloquear sesión",
    PowerAction.LOGOUT: "Cerrar sesión",
    PowerAction.PREVIEW: "Vista previa",
}

ANIMATION_NAMES: dict[str, str] = {
    "black_hole": "Agujero Negro",
    "systemd_linux": "Systemd Linux TTY",
    "crt_tv": "TV CRT Retro",
    "matrix_dissolve": "Lluvia Matrix",
    "glitch_vortex": "Glitch Cyber",
}


class FrameRenderer(Protocol):
    def render(self, painter: QPainter, rect, progress: float) -> None:
        ...


def build_renderer(
    fx_config: ShutdownFxConfig,
    desktop_image,
    origin_norm: tuple[float, float] = (0.5, 0.5),
    action: PowerAction = PowerAction.PREVIEW,
) -> FrameRenderer:
    anim = fx_config.animation
    if anim == "systemd_linux":
        return SystemdShutdownRenderer(
            distro=fx_config.systemd_distro,
            action_label=ACTION_LABELS.get(action, "Power Off"),
        )
    if anim == "crt_tv":
        return CrtShutdownRenderer(desktop_image)
    if anim == "matrix_dissolve":
        return MatrixDissolveRenderer(desktop_image)
    if anim == "glitch_vortex":
        return GlitchVortexRenderer(desktop_image)
    return BlackHoleRenderer(
        desktop_image=desktop_image,
        palette_key=fx_config.black_hole_palette,
        origin_norm=origin_norm,
        intensity=fx_config.intensity,
    )


class _BlankMonitorOverlay(QWidget):
    """Simple black cover placed over secondary monitors during shutdown FX."""

    def __init__(self, geometry) -> None:
        super().__init__()
        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool
        )
        self.setGeometry(geometry)

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.fillRect(self.rect(), QColor(0, 0, 0))
        p.end()


class ShutdownOverlay(QWidget):
    """Fullscreen 60fps overlay playing the selected shutdown animation."""

    finished_action = Signal(object)
    cancelled = Signal()

    def __init__(
        self,
        fx_config: ShutdownFxConfig,
        action: PowerAction = PowerAction.PREVIEW,
        parent: QWidget | None = None,
    ) -> None:
        super().__init__(parent)
        self._fx = fx_config
        self._action = action
        self._progress = 0.0
        self._start_ts = 0.0
        self._completed = False
        self._secondary_covers: list[_BlankMonitorOverlay] = []

        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool
        )
        self.setAttribute(Qt.WidgetAttribute.WA_OpaquePaintEvent, True)
        self.setCursor(Qt.CursorShape.BlankCursor)
        self.setFocusPolicy(Qt.FocusPolicy.StrongFocus)

        screen = QGuiApplication.primaryScreen()
        geom = screen.geometry() if screen is not None else self.geometry()
        if geom.width() <= 0 or geom.height() <= 0:
            self.setGeometry(0, 0, 1280, 720)
        else:
            self.setGeometry(geom)

        origin = (0.5, 0.5)
        if fx_config.origin == "cursor" and geom.width() > 0 and geom.height() > 0:
            cur = QCursor.pos()
            origin = (
                (cur.x() - geom.x()) / float(geom.width()),
                (cur.y() - geom.y()) / float(geom.height()),
            )

        desktop = capture_desktop_image(screen)
        self._renderer = build_renderer(fx_config, desktop, origin, action)
        self._timer = QTimer(self)
        self._timer.setInterval(16)
        self._timer.timeout.connect(self._tick)

    def start(self) -> None:
        screens = QGuiApplication.screens()
        primary = QGuiApplication.primaryScreen()
        for scr in screens:
            if scr is not primary:
                cover = _BlankMonitorOverlay(scr.geometry())
                cover.show()
                self._secondary_covers.append(cover)

        if self._fx.play_sound:
            if self._fx.animation == "black_hole":
                play_wav_async(generate_black_hole_wav(self._fx.duration_seconds))
            elif self._fx.animation == "crt_tv":
                play_wav_async(generate_crt_wav(self._fx.duration_seconds))

        self._start_ts = time.perf_counter()
        self._progress = 0.0
        self._completed = False
        self.showFullScreen()
        self.activateWindow()
        self.raise_()
        self.setFocus()
        self._timer.start()

    def _cleanup_covers(self) -> None:
        for cover in self._secondary_covers:
            cover.close()
            cover.deleteLater()
        self._secondary_covers.clear()

    def _tick(self) -> None:
        elapsed = time.perf_counter() - self._start_ts
        dur = max(0.5, float(self._fx.duration_seconds))
        self._progress = min(1.0, elapsed / dur)
        self.update()
        if self._progress >= 1.0 and not self._completed:
            self._completed = True
            self._timer.stop()
            self._cleanup_covers()
            self.finished_action.emit(self._action)
            self.close()

    def keyPressEvent(self, event: QKeyEvent) -> None:
        if event.key() == Qt.Key.Key_Escape:
            elapsed = time.perf_counter() - self._start_ts
            if self._action == PowerAction.PREVIEW or elapsed <= 1.2:
                self._completed = True
                self._timer.stop()
                self._cleanup_covers()
                self.cancelled.emit()
                self.close()
                return
        super().keyPressEvent(event)

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        self._renderer.render(p, self.rect(), self._progress)

        # Subtle cancel hint during preview or grace window
        elapsed = time.perf_counter() - self._start_ts if self._start_ts else 0.0
        if self._progress < 0.88 and (
            self._action == PowerAction.PREVIEW or elapsed <= 1.2
        ):
            anim_label = ANIMATION_NAMES.get(self._fx.animation, self._fx.animation)
            if self._action == PowerAction.PREVIEW:
                hint = f"Vista previa: {anim_label}  •  Pulsa ESC para salir"
            else:
                hint = f"{ACTION_LABELS[self._action]}  •  Pulsa ESC para cancelar"
            font = QFont("Sans Serif", 10)
            p.setFont(font)
            p.setPen(QColor(241, 245, 249, 175))
            p.drawText(
                self.rect().adjusted(0, 0, 0, -24),
                Qt.AlignmentFlag.AlignBottom | Qt.AlignmentFlag.AlignHCenter,
                hint,
            )
        p.end()

    def closeEvent(self, event) -> None:
        self._timer.stop()
        self._cleanup_covers()
        super().closeEvent(event)
