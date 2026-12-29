import io
import time
import wave

import numpy as np
import pytest
from PySide6.QtCore import QRect
from PySide6.QtGui import QImage, QPainter
from PySide6.QtWidgets import QApplication

from winux.core.sound_fx import generate_black_hole_wav, generate_crt_wav
from winux.effects.black_hole import BlackHoleRenderer, qimage_to_rgba_array
from winux.effects.capture import build_simulated_desktop
from winux.effects.crt_fx import CrtShutdownRenderer
from winux.effects.glitch_fx import GlitchVortexRenderer
from winux.effects.matrix_fx import MatrixDissolveRenderer
from winux.effects.systemd_fx import SystemdShutdownRenderer


@pytest.fixture(scope="module", autouse=True)
def _ensure_qapp():
    app = QApplication.instance() or QApplication([])
    yield app


def _render_frame(renderer, progress: float, size: tuple[int, int] = (640, 360)) -> np.ndarray:
    img = QImage(size[0], size[1], QImage.Format.Format_RGBA8888)
    img.fill(0)
    p = QPainter(img)
    try:
        renderer.render(p, QRect(0, 0, size[0], size[1]), progress)
    finally:
        p.end()
    return qimage_to_rgba_array(img)


@pytest.mark.parametrize(
    "palette", ["interstellar", "cosmic_violet", "blue_star", "crimson"]
)
def test_black_hole_frames_and_perf(palette: str) -> None:
    desktop = build_simulated_desktop(1280, 720)
    renderer = BlackHoleRenderer(desktop, palette_key=palette, intensity=1.35)

    frames = []
    t0 = time.perf_counter()
    for p in (0.0, 0.25, 0.55, 0.78, 0.92, 1.0):
        frames.append(_render_frame(renderer, p, size=(1280, 720)))
    avg_ms = (time.perf_counter() - t0) * 1000.0 / len(frames)

    # Confirm frames genuinely evolve and end black
    assert not np.array_equal(frames[0], frames[2])
    assert not np.array_equal(frames[2], frames[3])
    assert float(frames[-1][:, :, :3].mean()) < 1.0
    # Must comfortably beat real-time threshold
    assert avg_ms < 45.0, f"BlackHoleRenderer too slow: {avg_ms:.1f} ms/frame"


@pytest.mark.parametrize(
    "factory",
    [
        lambda d: SystemdShutdownRenderer("Arch Linux", "Apagar sistema"),
        lambda d: CrtShutdownRenderer(d),
        lambda d: MatrixDissolveRenderer(d),
        lambda d: GlitchVortexRenderer(d),
    ],
)
def test_other_shutdown_renderers(factory) -> None:
    desktop = build_simulated_desktop(640, 360)
    renderer = factory(desktop)

    early = _render_frame(renderer, 0.2)
    mid = _render_frame(renderer, 0.55)
    end = _render_frame(renderer, 1.0)

    assert not np.array_equal(early, mid)
    assert float(end[:, :, :3].mean()) < 2.0


def test_procedural_wav_synthesis() -> None:
    for wav_bytes in (generate_black_hole_wav(2.0), generate_crt_wav(1.5)):
        with wave.open(io.BytesIO(wav_bytes), "rb") as wf:
            assert wf.getnchannels() == 1
            assert wf.getsampwidth() == 2
            assert wf.getframerate() == 44100
            assert wf.getnframes() > 40000
