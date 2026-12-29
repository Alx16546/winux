from __future__ import annotations

import numpy as np
from PySide6.QtCore import QRect
from PySide6.QtGui import QColor, QImage, QPainter

from winux.effects.black_hole import qimage_to_rgba_array


class GlitchVortexRenderer:
    """Cyberpunk RGB chromatic split, horizontal slice tears, and blackout static."""

    def __init__(self, desktop_image: QImage) -> None:
        self._bw = 640
        src_h = max(1, desktop_image.height())
        src_w = max(1, desktop_image.width())
        self._bh = max(180, int(round(self._bw * (src_h / src_w))))
        scaled = desktop_image.scaled(self._bw, self._bh)
        self._base = qimage_to_rgba_array(scaled)
        self._out = np.empty_like(self._base)

    def render(self, painter: QPainter, rect: QRect, progress: float) -> None:
        t = max(0.0, min(1.0, float(progress)))
        painter.save()
        painter.fillRect(rect, QColor(0, 0, 0))
        if t >= 0.99:
            painter.restore()
            return

        rng = np.random.default_rng(int(t * 1000) + 17)
        shift = int((6 + 48 * (t**1.6)))
        out = self._out
        base = self._base

        # Chromatic aberration RGB split
        out[:, :, 0] = np.roll(base[:, :, 0], shift, axis=1)
        out[:, :, 1] = base[:, :, 1]
        out[:, :, 2] = np.roll(base[:, :, 2], -shift, axis=1)
        out[:, :, 3] = 255

        # Random horizontal tear slices
        slice_count = int(5 + 22 * t)
        for _ in range(slice_count):
            y0 = int(rng.integers(0, self._bh - 4))
            sh = int(rng.integers(3, max(5, self._bh // 14)))
            y1 = min(self._bh, y0 + sh)
            dx = int(rng.integers(-90, 91) * (0.3 + t))
            out[y0:y1, :, :3] = np.roll(out[y0:y1, :, :3], dx, axis=1)
            if rng.random() < 0.25 + 0.45 * t:
                out[y0:y1, :, :3] = 0

        # Digital static noise & progressive blackout
        noise_mask = rng.random((self._bh, self._bw)) < (0.04 + 0.72 * (t**1.9))
        out[noise_mask, 0] = 0
        out[noise_mask, 1] = 0
        out[noise_mask, 2] = 0

        fade = max(0.0, 1.0 - max(0.0, (t - 0.78) / 0.22) ** 1.3)
        if fade < 1.0:
            out[:, :, :3] = (out[:, :, :3].astype(np.float32) * fade).astype(np.uint8)

        img = QImage(
            out.data, self._bw, self._bh, self._bw * 4, QImage.Format.Format_RGBA8888
        )
        painter.drawImage(rect, img)

        # Cyber neon scanlines
        painter.setPen(QColor(0, 255, 255, int(65 * (1.0 - t))))
        for y in range(rect.y(), rect.bottom(), 6):
            painter.drawLine(rect.left(), y, rect.right(), y)

        painter.restore()
