from __future__ import annotations

import io
import sys
import wave

import numpy as np

SAMPLE_RATE = 44100


def _samples_to_wav(samples: np.ndarray, sample_rate: int = SAMPLE_RATE) -> bytes:
    clipped = np.clip(samples, -1.0, 1.0)
    pcm = (clipped * 32767.0).astype("<i2")
    buf = io.BytesIO()
    with wave.open(buf, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sample_rate)
        wf.writeframes(pcm.tobytes())
    return buf.getvalue()


def generate_black_hole_wav(duration_sec: float = 3.2) -> bytes:
    """Synthesize a deep gravitational bass sweep, cosmic harmonic swell, and collapse pop."""
    dur = max(1.0, min(8.0, float(duration_sec)))
    n = int(SAMPLE_RATE * dur)
    t = np.linspace(0.0, dur, n, endpoint=False, dtype=np.float64)
    u = t / dur

    # Sub-bass frequency glides downward like a gravity well
    f_sub = 98.0 * np.power(0.32, u) + 18.0
    phase_sub = 2.0 * np.pi * np.cumsum(f_sub) / SAMPLE_RATE
    sub = np.sin(phase_sub) * (0.48 + 0.25 * np.sin(np.pi * u))

    # Shimmering accretion disk harmonic swell rising toward collapse
    f_harm = 190.0 + 420.0 * (u**2.4)
    phase_harm = 2.0 * np.pi * np.cumsum(f_harm) / SAMPLE_RATE
    shimmer = np.sin(phase_harm) * (0.12 * np.sin(np.pi * np.clip(u / 0.90, 0.0, 1.0)) ** 1.5)

    # Filtered gravitational rumble noise
    rng = np.random.default_rng(42)
    noise = rng.standard_normal(n)
    kernel = np.ones(64, dtype=np.float64) / 64.0
    rumble = np.convolve(noise, kernel, mode="same") * 1.8 * (u**1.1) * np.exp(-((u - 0.85) ** 2) * 28.0)

    # Envelope: smooth fade in, dramatic cut into pinpoint vacuum pop around 0.90
    env = np.clip(u / 0.12, 0.0, 1.0) * np.clip((0.92 - u) / 0.12, 0.0, 1.0)
    mixed = (sub + shimmer + rumble) * env

    # Final vacuum implosion snap
    pop_center = 0.90
    pop_env = np.exp(-((u - pop_center) / 0.018) ** 2)
    pop = np.sin(2.0 * np.pi * 140.0 * t) * pop_env * 0.55

    return _samples_to_wav(mixed + pop)


def generate_crt_wav(duration_sec: float = 2.2) -> bytes:
    """Synthesize a classic CRT television flyback whine + capacitor discharge snap."""
    dur = max(0.8, min(6.0, float(duration_sec)))
    n = int(SAMPLE_RATE * dur)
    t = np.linspace(0.0, dur, n, endpoint=False, dtype=np.float64)
    u = t / dur

    # Falling high-pitched whine
    f_whine = 9600.0 * np.exp(-3.2 * u) + 320.0
    phase = 2.0 * np.pi * np.cumsum(f_whine) / SAMPLE_RATE
    whine = np.sin(phase) * 0.16 * np.exp(-2.1 * u)

    # Horizontal beam collapse click
    click_pos = 0.42
    click = np.exp(-((u - click_pos) / 0.008) ** 2) * np.sin(2.0 * np.pi * 220.0 * t) * 0.5

    # Soft static tail
    rng = np.random.default_rng(7)
    static = rng.standard_normal(n) * 0.06 * np.exp(-3.5 * u)

    return _samples_to_wav(whine + click + static)


def play_wav_async(wav_bytes: bytes) -> None:
    """Play in-memory WAV bytes asynchronously on Windows; safe no-op elsewhere."""
    if not wav_bytes or sys.platform != "win32":
        return
    try:
        import winsound  # type: ignore[import-not-found]

        winsound.PlaySound(
            wav_bytes,
            winsound.SND_MEMORY | winsound.SND_ASYNC | winsound.SND_NODEFAULT,
        )
    except Exception:
        pass
