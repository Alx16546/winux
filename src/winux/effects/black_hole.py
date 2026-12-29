from __future__ import annotations

import math

import numpy as np
from PySide6.QtCore import QPointF, QRect, QRectF, Qt
from PySide6.QtGui import (
    QBrush,
    QColor,
    QImage,
    QPainter,
    QPen,
    QRadialGradient,
)

PALETTES: dict[str, dict[str, tuple[int, int, int]]] = {
    "interstellar": {
        "core_glow": (255, 244, 214),
        "inner": (255, 192, 96),
        "mid": (240, 110, 26),
        "outer": (148, 42, 14),
        "star": (255, 238, 210),
    },
    "cosmic_violet": {
        "core_glow": (238, 246, 255),
        "inner": (176, 98, 252),
        "mid": (0, 212, 255),
        "outer": (78, 24, 128),
        "star": (205, 192, 255),
    },
    "blue_star": {
        "core_glow": (240, 250, 255),
        "inner": (96, 165, 250),
        "mid": (14, 165, 233),
        "outer": (24, 48, 128),
        "star": (186, 230, 253),
    },
    "crimson": {
        "core_glow": (255, 232, 220),
        "inner": (255, 96, 64),
        "mid": (216, 36, 36),
        "outer": (118, 22, 22),
        "star": (254, 202, 202),
    },
}


def qimage_to_rgba_array(img: QImage) -> np.ndarray:
    """Copy a QImage (RGBA8888) safely into a contiguous (H, W, 4) uint8 numpy array."""
    rgba = img.convertToFormat(QImage.Format.Format_RGBA8888)
    h = rgba.height()
    w = rgba.width()
    bpl = rgba.bytesPerLine()
    raw = rgba.constBits()
    arr = np.frombuffer(raw, dtype=np.uint8, count=h * bpl)
    arr = arr.reshape((h, bpl))[:, : w * 4].reshape((h, w, 4)).copy()
    return arr


class BlackHoleRenderer:
    """Cinematic Gargantua-style black hole swallowing the entire desktop screen."""

    def __init__(
        self,
        desktop_image: QImage,
        palette_key: str = "interstellar",
        origin_norm: tuple[float, float] = (0.5, 0.5),
        intensity: float = 1.2,
        buffer_width: int = 480,
    ) -> None:
        self._palette_key = palette_key if palette_key in PALETTES else "interstellar"
        self._pal = PALETTES[self._palette_key]
        self._intensity = max(0.5, min(2.0, float(intensity)))
        self._cx_norm = max(0.15, min(0.85, float(origin_norm[0])))
        self._cy_norm = max(0.15, min(0.85, float(origin_norm[1])))

        # Internal warp buffer keeping aspect ratio (480x270 default for crisp 60fps CPU warp)
        src_w = max(1, desktop_image.width())
        src_h = max(1, desktop_image.height())
        self._bw = max(320, min(720, int(buffer_width)))
        self._bh = max(180, int(round(self._bw * (src_h / src_w))))
        scaled = desktop_image.scaled(
            self._bw,
            self._bh,
            Qt.AspectRatioMode.IgnoreAspectRatio,
            Qt.TransformationMode.SmoothTransformation,
        )
        # Drop alpha channel early to reduce memory bandwidth by 25%
        self._src = np.ascontiguousarray(
            qimage_to_rgba_array(scaled)[:, :, :3], dtype=np.float32
        )

        # Precompute aspect-corrected polar coordinates and expensive factors once
        ys, xs = np.mgrid[0 : self._bh, 0 : self._bw].astype(np.float32)
        self._aspect = np.float32(self._bw / max(1.0, float(self._bh)))
        dx = (xs / np.float32(self._bw) - np.float32(self._cx_norm)) * self._aspect
        dy = ys / np.float32(self._bh) - np.float32(self._cy_norm)
        self._r = np.sqrt(dx * dx + dy * dy).astype(np.float32) + np.float32(1e-6)
        self._theta = np.arctan2(dy, dx).astype(np.float32)
        self._max_r = float(np.max(self._r))
        self._r_pow = np.power(self._r, np.float32(0.72)).astype(np.float32)
        self._inv_r_swirl = (np.float32(1.0) / (self._r + np.float32(0.11))).astype(np.float32)
        self._inv_r_lens = (np.float32(1.0) / (self._r + np.float32(0.06))).astype(np.float32)

        self._inner_col = np.array(self._pal["inner"], dtype=np.float32)
        self._mid_col = np.array(self._pal["mid"], dtype=np.float32)
        self._glow_col = np.array(self._pal["core_glow"], dtype=np.float32)
        self._heat_col = (self._mid_col * np.float32(0.5) + self._inner_col * np.float32(0.5)).astype(np.float32)
        self._ring_col = (self._inner_col * np.float32(0.72) + self._glow_col * np.float32(0.28)).astype(np.float32)

        # Deep space backdrop with subtle twinkling stars
        self._space = self._build_starfield(self._bw, self._bh)

        # Fine orbiting cosmic sparks/debris
        rng = np.random.default_rng(1337)
        num_sparks = 160
        self._spark_r0 = rng.uniform(0.14, self._max_r * 1.15, num_sparks)
        self._spark_angle0 = rng.uniform(0.0, 2.0 * math.pi, num_sparks)
        self._spark_speed = rng.uniform(1.7, 4.8, num_sparks)
        self._spark_size = rng.uniform(0.9, 2.2, num_sparks)
        self._spark_mix = rng.uniform(0.0, 1.0, num_sparks)
        self._spark_tilt = rng.uniform(0.22, 0.72, num_sparks)

        # Pre-allocated scratch buffers to minimize per-frame allocations
        self._frame = np.empty((self._bh, self._bw, 3), dtype=np.float32)
        self._out = np.empty((self._bh, self._bw, 4), dtype=np.uint8)
        self._out[:, :, 3] = 255
        self._bw_f = np.float32(self._bw - 1)
        self._bh_f = np.float32(self._bh - 1)
        self._inv_aspect = np.float32(1.0 / float(self._aspect))
        self._cx_f = np.float32(self._cx_norm)
        self._cy_f = np.float32(self._cy_norm)

    def _build_starfield(self, w: int, h: int) -> np.ndarray:
        bg = np.zeros((h, w, 3), dtype=np.float32)
        glow = np.clip(1.0 - self._r / max(0.5, self._max_r), 0.0, 1.0)
        outer = np.array(self._pal["outer"], dtype=np.float32)
        bg[:, :, 0] = 2.0 + glow * outer[0] * 0.11
        bg[:, :, 1] = 2.0 + glow * outer[1] * 0.11
        bg[:, :, 2] = 6.0 + glow * outer[2] * 0.15

        rng = np.random.default_rng(2026)
        star_count = 320
        sx = rng.integers(0, w, star_count)
        sy = rng.integers(0, h, star_count)
        bright = rng.uniform(95.0, 255.0, star_count)
        tint = np.array(self._pal["star"], dtype=np.float32) / 255.0
        for i in range(star_count):
            b = bright[i]
            px, py = int(sx[i]), int(sy[i])
            bg[py, px, 0] = min(255.0, b * (0.72 + 0.28 * tint[0]))
            bg[py, px, 1] = min(255.0, b * (0.72 + 0.28 * tint[1]))
            bg[py, px, 2] = min(255.0, b * (0.72 + 0.28 * tint[2]))
            if b > 220 and px + 1 < w and py + 1 < h:
                bg[py, px + 1] = np.minimum(255.0, bg[py, px + 1] + b * 0.3)
                bg[py + 1, px] = np.minimum(255.0, bg[py + 1, px] + b * 0.3)
        return bg

    def render_warped_buffer(self, progress: float) -> np.ndarray:
        """Compute the swirled, gravitationally lensed desktop frame into self._out."""
        t = max(0.0, min(1.0, float(progress)))
        if t >= 0.995:
            self._out[:, :, :3] = 0
            self._out[:, :, 3] = 255
            return self._out

        open_ease = min(1.0, t / 0.18)
        open_ease = open_ease * open_ease * (3.0 - 2.0 * open_ease)
        vortex_t = max(0.0, (t - 0.08) / 0.84)
        vortex_ease = vortex_t**1.85
        collapse_t = max(0.0, (t - 0.78) / 0.22)
        collapse_ease = collapse_t * collapse_t

        bh_base = 0.015 + 0.115 * open_ease + 0.22 * (vortex_t**1.4)
        r_bh = np.float32(bh_base * (1.0 - 0.88 * collapse_ease))

        pull = np.float32(
            (0.06 * open_ease + 1.95 * vortex_ease + 1.25 * collapse_ease)
            * (0.55 + 0.45 * self._intensity)
        )
        lens_coeff = np.float32((0.025 + 0.075 * open_ease) * self._intensity * 0.12)
        r_src = self._r + pull * self._r_pow + lens_coeff * self._inv_r_lens

        swirl_strength = np.float32((0.55 * open_ease + 6.8 * vortex_ease) * self._intensity)
        theta_src = self._theta - swirl_strength * self._inv_r_swirl

        src_xf = (np.cos(theta_src) * r_src * self._inv_aspect + self._cx_f) * self._bw_f
        src_yf = (np.sin(theta_src) * r_src + self._cy_f) * self._bh_f

        in_bounds = (
            (src_xf >= 0.0)
            & (src_xf <= self._bw_f)
            & (src_yf >= 0.0)
            & (src_yf <= self._bh_f)
        )
        xi = np.clip(src_xf.astype(np.int32), 0, self._bw - 1)
        yi = np.clip(src_yf.astype(np.int32), 0, self._bh - 1)

        np.copyto(self._frame, self._space)
        frame = self._frame
        sampled = self._src[yi, xi]

        # Soft edge mask fading pulled desktop into deep space
        edge_dist = np.minimum(
            np.minimum(src_xf, self._bw_f - src_xf),
            np.minimum(src_yf, self._bh_f - src_yf),
        )
        edge_alpha = np.clip(edge_dist * np.float32(1.0 / 16.0), 0.0, 1.0)
        edge_alpha *= in_bounds

        # Fast rational Lorentzian heat glow (avoids expensive per-pixel exp/pow)
        dist_from_bh = np.maximum(np.float32(0.0), self._r - r_bh)
        heat_scale = np.float32(1.0 / max(0.02, 0.055 + 0.055 * (1.0 - collapse_ease)))
        hd = dist_from_bh * heat_scale
        heat = (np.float32(1.0) / (np.float32(1.0) + hd * hd * np.float32(1.8)))
        heat *= np.float32((0.42 + 0.78 * open_ease) * (1.0 - 0.84 * collapse_ease))

        desktop_fade = np.float32(max(0.0, 1.0 - max(0.0, (t - 0.72) / 0.22) ** 1.6))
        alpha = (edge_alpha * desktop_fade)[:, :, None]
        heat_3 = heat[:, :, None]

        # Mix heated desktop over starfield in-place
        heated = sampled * (np.float32(1.0) - np.float32(0.50) * heat_3) + self._heat_col * (np.float32(0.60) * heat_3)
        frame *= (np.float32(1.0) - alpha)
        frame += heated * alpha

        # Fast Lorentzian photon ring glow
        ring_inv_w = np.float32(1.0 / max(0.015, 0.032 * (1.0 - 0.55 * collapse_ease)))
        rd = (self._r - r_bh * np.float32(1.05)) * ring_inv_w
        ring_band = np.float32(1.0) / (np.float32(1.0) + rd * rd * np.float32(2.6))
        ring_strength = np.float32((0.35 + 0.85 * open_ease) * (1.0 - 0.78 * collapse_ease) * 0.82)
        frame += self._ring_col * (ring_band[:, :, None] * ring_strength)

        # Pitch-black event horizon core shadow
        inv_soft = np.float32(1.0 / max(0.008, float(r_bh) * 0.14))
        horizon_soft = np.clip((self._r - r_bh * np.float32(0.92)) * inv_soft, 0.0, 1.0)
        frame *= horizon_soft[:, :, None]

        # Global fade to pure black at very end
        end_fade = np.float32(1.0 - max(0.0, (t - 0.91) / 0.09) ** 1.4)
        frame *= end_fade

        np.clip(frame, 0.0, 255.0, out=frame)
        self._out[:, :, :3] = frame.astype(np.uint8)
        self._out[:, :, 3] = 255
        return self._out

    def _draw_volumetric_disk(
        self,
        painter: QPainter,
        radius_x: float,
        inner_c: tuple[int, int, int],
        mid_c: tuple[int, int, int],
        glow_c: tuple[int, int, int],
        outer_c: tuple[int, int, int],
        alpha_env: float,
        tilt_deg: float,
        flatten: float,
        clip_half: str,
        bh_px: float,
    ) -> None:
        painter.save()
        painter.rotate(tilt_deg)
        if clip_half == "front":
            # Soft volumetric Gargantua foreground plasma belt with Gaussian vertical fade
            from PySide6.QtGui import QLinearGradient

            painter.restore()
            painter.save()
            painter.rotate(tilt_deg)
            belt_w = radius_x * 1.96
            belt_h = max(16.0, bh_px * 0.42)
            by = bh_px * 0.14
            # Draw soft horizontal fade inside a feathered QLinearGradient vertical band
            vgrad = QLinearGradient(0.0, by - belt_h, 0.0, by + belt_h)
            vgrad.setColorAt(0.0, QColor(outer_c[0], outer_c[1], outer_c[2], 0))
            vgrad.setColorAt(0.24, QColor(outer_c[0], outer_c[1], outer_c[2], int(52 * alpha_env)))
            vgrad.setColorAt(0.40, QColor(mid_c[0], mid_c[1], mid_c[2], int(150 * alpha_env)))
            vgrad.setColorAt(0.47, QColor(inner_c[0], inner_c[1], inner_c[2], int(230 * alpha_env)))
            vgrad.setColorAt(0.50, QColor(255, 248, 224, int(250 * alpha_env)))
            vgrad.setColorAt(0.53, QColor(inner_c[0], inner_c[1], inner_c[2], int(230 * alpha_env)))
            vgrad.setColorAt(0.60, QColor(mid_c[0], mid_c[1], mid_c[2], int(150 * alpha_env)))
            vgrad.setColorAt(0.76, QColor(outer_c[0], outer_c[1], outer_c[2], int(52 * alpha_env)))
            vgrad.setColorAt(1.0, QColor(outer_c[0], outer_c[1], outer_c[2], 0))
            painter.setPen(Qt.PenStyle.NoPen)
            painter.setBrush(QBrush(vgrad))
            # Soft rounded capsule tapering naturally inside the glowing Einstein rim
            painter.drawEllipse(QPointF(0.0, by), belt_w * 0.5, belt_h)
            painter.restore()
            return

        painter.scale(1.0, flatten)

        # Back disk pass: full tilted volumetric plasma sheet behind the black hole sphere
        grad = QRadialGradient(QPointF(0.0, 0.0), radius_x)
        inner_stop = min(0.55, max(0.32, (bh_px / max(1.0, radius_x)) * 1.02))
        peak_stop = min(0.70, inner_stop + 0.08)
        mid_stop = min(0.86, peak_stop + 0.14)

        grad.setColorAt(0.0, QColor(0, 0, 0, 0))
        grad.setColorAt(max(0.0, inner_stop - 0.08), QColor(glow_c[0], glow_c[1], glow_c[2], 0))
        grad.setColorAt(inner_stop, QColor(glow_c[0], glow_c[1], glow_c[2], int(235 * alpha_env)))
        grad.setColorAt(peak_stop, QColor(inner_c[0], inner_c[1], inner_c[2], int(215 * alpha_env)))
        grad.setColorAt(mid_stop, QColor(mid_c[0], mid_c[1], mid_c[2], int(125 * alpha_env)))
        grad.setColorAt(0.95, QColor(outer_c[0], outer_c[1], outer_c[2], int(38 * alpha_env)))
        grad.setColorAt(1.0, QColor(outer_c[0], outer_c[1], outer_c[2], 0))

        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(QBrush(grad))
        painter.drawEllipse(QPointF(0.0, 0.0), radius_x, radius_x)

        # Crisp luminous inner equatorial plasma filament
        filament = QRadialGradient(QPointF(0.0, 0.0), radius_x * 0.78)
        f_mid = min(0.82, max(0.45, (bh_px * 1.15) / max(1.0, radius_x * 0.78)))
        filament.setColorAt(max(0.0, f_mid - 0.10), QColor(glow_c[0], glow_c[1], glow_c[2], 0))
        filament.setColorAt(f_mid, QColor(255, 255, 255, int(205 * alpha_env)))
        filament.setColorAt(min(0.98, f_mid + 0.12), QColor(inner_c[0], inner_c[1], inner_c[2], 0))
        filament.setColorAt(1.0, QColor(inner_c[0], inner_c[1], inner_c[2], 0))
        painter.setBrush(QBrush(filament))
        painter.drawEllipse(QPointF(0.0, 0.0), radius_x * 0.78, radius_x * 0.78)
        painter.restore()

    def render(self, painter: QPainter, rect: QRect, progress: float) -> None:
        t = max(0.0, min(1.0, float(progress)))
        w = max(1, rect.width())
        h = max(1, rect.height())

        buf = self.render_warped_buffer(t)
        img = QImage(
            buf.data, self._bw, self._bh, self._bw * 4, QImage.Format.Format_RGBA8888
        )
        painter.save()
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform, True)
        painter.drawImage(rect, img)

        if t >= 0.992:
            painter.fillRect(rect, QColor(0, 0, 0))
            painter.restore()
            return

        cx = rect.x() + w * self._cx_norm
        cy = rect.y() + h * self._cy_norm
        unit = float(h)

        open_ease = min(1.0, t / 0.18)
        open_ease = open_ease * open_ease * (3.0 - 2.0 * open_ease)
        vortex_t = max(0.0, (t - 0.08) / 0.84)
        collapse_t = max(0.0, (t - 0.78) / 0.22)
        collapse_ease = collapse_t * collapse_t
        disk_scale = (0.35 + 0.95 * open_ease + 0.35 * vortex_t) * (1.0 - 0.86 * collapse_ease)
        alpha_env = min(1.0, t / 0.12) * max(0.0, 1.0 - max(0.0, (t - 0.90) / 0.10))

        bh_px = (0.015 + 0.115 * open_ease + 0.22 * (vortex_t**1.4)) * (1.0 - 0.88 * collapse_ease) * unit
        inner_c = self._pal["inner"]
        mid_c = self._pal["mid"]
        glow_c = self._pal["core_glow"]
        outer_c = self._pal["outer"]
        tilt_deg = -10.5 + 3.5 * math.sin(t * math.pi)
        disk_rx = max(24.0, bh_px * 2.95)

        painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_Plus)

        # Wide soft ambient aura scaled properly so the circular gradient NEVER clips against an oval edge
        aura_r = max(20.0, bh_px * 3.4 + 120.0 * disk_scale)
        painter.save()
        painter.translate(cx, cy)
        painter.scale(1.0, 0.74)
        aura = QRadialGradient(QPointF(0.0, 0.0), aura_r)
        aura.setColorAt(0.0, QColor(glow_c[0], glow_c[1], glow_c[2], int(105 * alpha_env)))
        aura.setColorAt(0.28, QColor(inner_c[0], inner_c[1], inner_c[2], int(88 * alpha_env)))
        aura.setColorAt(0.58, QColor(mid_c[0], mid_c[1], mid_c[2], int(38 * alpha_env)))
        aura.setColorAt(0.84, QColor(outer_c[0], outer_c[1], outer_c[2], int(10 * alpha_env)))
        aura.setColorAt(1.0, QColor(outer_c[0], outer_c[1], outer_c[2], 0))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(QBrush(aura))
        painter.drawEllipse(QPointF(0.0, 0.0), aura_r, aura_r)
        painter.restore()

        # Volumetric Einstein lensing halo behind the event horizon (soft upper/lower bent light)
        halo_r = max(18.0, bh_px * 1.62)
        halo = QRadialGradient(QPointF(cx, cy), halo_r)
        halo.setColorAt(0.0, QColor(0, 0, 0, 0))
        halo.setColorAt(0.54, QColor(glow_c[0], glow_c[1], glow_c[2], int(185 * alpha_env)))
        halo.setColorAt(0.66, QColor(inner_c[0], inner_c[1], inner_c[2], int(155 * alpha_env)))
        halo.setColorAt(0.82, QColor(mid_c[0], mid_c[1], mid_c[2], int(56 * alpha_env)))
        halo.setColorAt(1.0, QColor(outer_c[0], outer_c[1], outer_c[2], 0))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(QBrush(halo))
        painter.drawEllipse(QPointF(cx, cy), halo_r, halo_r)

        # Back half of tilted equatorial accretion disk (behind the black shadow)
        painter.save()
        painter.translate(cx, cy)
        self._draw_volumetric_disk(
            painter, disk_rx, inner_c, mid_c, glow_c, outer_c,
            alpha_env * 0.92, tilt_deg, 0.23, "back", bh_px,
        )
        painter.restore()

        # Fine glowing starlight/debris sparks spiraling inward
        for i in range(len(self._spark_r0)):
            r_cur = self._spark_r0[i] * max(0.02, 1.0 - (t * 1.15)) * (1.0 - 0.6 * collapse_ease)
            if r_cur < (bh_px / unit) * 0.92:
                continue
            ang = self._spark_angle0[i] + self._spark_speed[i] * (t**1.35) * (1.1 + self._intensity * 0.45)
            prev_ang = ang - (0.045 + 0.08 * t)
            ry_scale = 0.26 + 0.68 * self._spark_tilt[i]
            px = cx + math.cos(ang) * r_cur * unit
            py = cy + math.sin(ang) * r_cur * unit * ry_scale
            ppx = cx + math.cos(prev_ang) * (r_cur * 1.035) * unit
            ppy = cy + math.sin(prev_ang) * (r_cur * 1.035) * unit * ry_scale
            mix = self._spark_mix[i]
            sr = int(inner_c[0] * mix + glow_c[0] * (1.0 - mix))
            sg = int(inner_c[1] * mix + glow_c[1] * (1.0 - mix))
            sb = int(inner_c[2] * mix + glow_c[2] * (1.0 - mix))
            sa = int(155 * alpha_env * min(1.0, r_cur * 2.6))
            pen = QPen(QColor(sr, sg, sb, sa), self._spark_size[i])
            pen.setCapStyle(Qt.PenCapStyle.RoundCap)
            painter.setPen(pen)
            painter.drawLine(QPointF(ppx, ppy), QPointF(px, py))

        # Solid pitch-black event horizon shadow sphere
        painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_SourceOver)
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(QColor(0, 0, 0))
        painter.drawEllipse(QPointF(cx, cy), bh_px, bh_px * 0.98)

        # Crisp subtle photon rim light hugging the event horizon edge
        painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_Plus)
        rim_pen = QPen(
            QColor(glow_c[0], glow_c[1], glow_c[2], int(215 * alpha_env)),
            max(1.2, 2.2 * disk_scale),
        )
        painter.setPen(rim_pen)
        painter.setBrush(Qt.BrushStyle.NoBrush)
        painter.drawEllipse(QPointF(cx, cy), bh_px * 1.015, bh_px * 0.995)

        # Front half of tilted equatorial accretion disk wrapping cleanly in front of the black hole
        painter.save()
        painter.translate(cx, cy)
        self._draw_volumetric_disk(
            painter, disk_rx, inner_c, mid_c, glow_c, outer_c,
            alpha_env, tilt_deg, 0.21, "front", bh_px,
        )
        painter.restore()

        # Brilliant implosion starburst flash near t = 0.90
        if 0.82 < t < 0.985:
            flash = math.sin(((t - 0.82) / 0.165) * math.pi) ** 1.8
            flash_r = max(14.0, unit * (0.28 + 0.35 * flash))
            fg = QRadialGradient(QPointF(cx, cy), flash_r)
            fg.setColorAt(0.0, QColor(255, 255, 255, int(255 * flash)))
            fg.setColorAt(0.28, QColor(glow_c[0], glow_c[1], glow_c[2], int(215 * flash)))
            fg.setColorAt(0.7, QColor(inner_c[0], inner_c[1], inner_c[2], int(90 * flash)))
            fg.setColorAt(1.0, QColor(0, 0, 0, 0))
            painter.setPen(Qt.PenStyle.NoPen)
            painter.setBrush(fg)
            painter.drawEllipse(QPointF(cx, cy), flash_r, flash_r)

        painter.restore()
