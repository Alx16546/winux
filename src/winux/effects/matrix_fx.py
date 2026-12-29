from __future__ import annotations

import numpy as np
from PySide6.QtCore import QRect
from PySide6.QtGui import QColor, QFont, QImage, QPainter

GLYPHS = list("01アイウエオカキクケコサシスセソタチツテトナニヌネノ$#%@*+=-:")


class MatrixDissolveRenderer:
    """Cascading green terminal code rain dissolving the captured desktop to black."""

    def __init__(self, desktop_image: QImage) -> None:
        self._desktop = desktop_image
        rng = np.random.default_rng(909)
        self._cols = 76
        self._speeds = rng.uniform(0.75, 1.65, self._cols)
        self._delays = rng.uniform(0.0, 0.34, self._cols)
        self._seeds = rng.integers(0, len(GLYPHS), (self._cols, 48))

    def render(self, painter: QPainter, rect: QRect, progress: float) -> None:
        t = max(0.0, min(1.0, float(progress)))
        painter.save()
        painter.fillRect(rect, QColor(0, 0, 0))
        if t >= 0.99:
            painter.restore()
            return

        # Darken underlying desktop as code sweeps down
        painter.setOpacity(max(0.0, 1.0 - t * 1.25))
        painter.drawImage(rect, self._desktop)
        painter.setOpacity(1.0)
        painter.fillRect(rect, QColor(0, 8, 2, int(235 * min(1.0, t * 1.15))))

        col_w = rect.width() / float(self._cols)
        cell_h = max(14, rect.height() // 40)
        font = QFont("Monospace")
        font.setPixelSize(max(12, cell_h - 2))
        painter.setFont(font)

        end_fade = max(0.0, 1.0 - max(0.0, (t - 0.84) / 0.16))
        max_rows = rect.height() // cell_h + 2

        for c in range(self._cols):
            local_t = max(0.0, (t - self._delays[c]) * self._speeds[c])
            head_row = int(local_t * (max_rows + 14))
            x = int(rect.x() + c * col_w)
            trail_len = 14
            for k in range(trail_len):
                row = head_row - k
                if row < 0 or row >= max_rows:
                    continue
                glyph_idx = (int(self._seeds[c, row % 48]) + int(t * 24) + k) % len(GLYPHS)
                ch = GLYPHS[glyph_idx]
                y = rect.y() + (row + 1) * cell_h
                if k == 0:
                    painter.setPen(QColor(220, 255, 225, int(255 * end_fade)))
                else:
                    alpha = int(235 * (1.0 - k / float(trail_len)) * end_fade)
                    painter.setPen(QColor(24, 210, 72, max(0, alpha)))
                painter.drawText(x, y, ch)

        painter.restore()
