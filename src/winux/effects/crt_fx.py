from __future__ import annotations

from PySide6.QtCore import QPointF, QRect, Qt
from PySide6.QtGui import QBrush, QColor, QImage, QLinearGradient, QPainter, QRadialGradient


class CrtShutdownRenderer:
    """Classic analog CRT television tube shutoff effect."""

    def __init__(self, desktop_image: QImage) -> None:
        self._desktop = desktop_image

    def render(self, painter: QPainter, rect: QRect, progress: float) -> None:
        t = max(0.0, min(1.0, float(progress)))
        w = float(rect.width())
        h = float(rect.height())
        cx = rect.x() + w * 0.5
        cy = rect.y() + h * 0.5

        painter.save()
        painter.fillRect(rect, QColor(0, 0, 0))
        if t >= 0.99:
            painter.restore()
            return

        if t < 0.42:
            # Phase 1: Vertical squash into bright horizontal scan beam
            u = t / 0.42
            ease = u * u
            scale_y = max(0.008, 1.0 - 0.992 * ease)
            scale_x = 1.0 + 0.04 * ease
            dw = w * scale_x
            dh = max(3.0, h * scale_y)
            target = QRect(int(cx - dw / 2), int(cy - dh / 2), int(dw), int(dh))
            painter.drawImage(target, self._desktop)

            # White phosphor overdrive flash as image compresses
            painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_Plus)
            painter.fillRect(target, QColor(190, 235, 255, int(210 * (u**1.3))))

            # Subtle horizontal CRT scanlines
            painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_SourceOver)
            painter.setPen(QColor(0, 0, 0, 68))
            for y in range(target.top(), target.bottom(), 4):
                painter.drawLine(target.left(), y, target.right(), y)
        elif t < 0.78:
            # Phase 2: Horizontal beam collapses into a bright center phosphor dot
            u = (t - 0.42) / 0.36
            ease = u * u
            beam_w = max(8.0, w * (1.0 - 0.99 * ease))
            beam_h = 4.0 + 6.0 * (1.0 - ease)
            glow_h = beam_h * 5.2
            painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_Plus)
            vgrad = QLinearGradient(0, cy - glow_h / 2, 0, cy + glow_h / 2)
            fade_a = max(0.25, 1.0 - 0.25 * u)
            vgrad.setColorAt(0.0, QColor(90, 200, 255, 0))
            vgrad.setColorAt(0.32, QColor(110, 210, 255, int(85 * fade_a)))
            vgrad.setColorAt(0.46, QColor(220, 245, 255, int(225 * fade_a)))
            vgrad.setColorAt(0.50, QColor(255, 255, 255, 255))
            vgrad.setColorAt(0.54, QColor(220, 245, 255, int(225 * fade_a)))
            vgrad.setColorAt(0.68, QColor(110, 210, 255, int(85 * fade_a)))
            vgrad.setColorAt(1.0, QColor(90, 200, 255, 0))
            painter.fillRect(
                int(cx - beam_w / 2),
                int(cy - glow_h / 2),
                int(beam_w),
                int(glow_h),
                vgrad,
            )
        else:
            # Phase 3: Center dot afterglow fades into total darkness
            u = (t - 0.78) / 0.22
            fade = max(0.0, 1.0 - u) ** 2.0
            rad = max(6.0, 68.0 * (1.0 - 0.65 * u))
            grad = QRadialGradient(QPointF(cx, cy), rad)
            grad.setColorAt(0.0, QColor(255, 255, 255, int(255 * fade)))
            grad.setColorAt(0.35, QColor(140, 225, 255, int(180 * fade)))
            grad.setColorAt(1.0, QColor(0, 0, 0, 0))
            painter.setPen(Qt.PenStyle.NoPen)
            painter.setBrush(QBrush(grad))
            painter.drawEllipse(QPointF(cx, cy), rad, rad)

        painter.restore()
