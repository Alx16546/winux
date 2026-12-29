from __future__ import annotations

import os
import sys

from winux.platform.base import AppEntry, PlatformBackend, PowerAction
from winux.platform.simulated_backend import SimulatedBackend


def create_backend(force_simulate: bool = False) -> PlatformBackend:
    """Select native Win32 backend on Windows, or SimulatedBackend otherwise."""
    if force_simulate or os.environ.get("WINUX_SIMULATE") == "1":
        return SimulatedBackend()
    if sys.platform == "win32":
        from winux.platform.windows_backend import WindowsBackend

        return WindowsBackend()
    return SimulatedBackend()


__all__ = ["AppEntry", "PlatformBackend", "PowerAction", "create_backend"]
