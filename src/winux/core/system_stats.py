from __future__ import annotations

import platform
import time
from dataclasses import dataclass

import psutil


@dataclass(frozen=True)
class SystemSnapshot:
    cpu_percent: float
    ram_percent: float
    ram_used_gb: float
    ram_total_gb: float
    disk_percent: float
    disk_used_gb: float
    disk_total_gb: float
    net_rx_kbps: float
    net_tx_kbps: float
    battery_percent: int | None
    battery_plugged: bool | None
    uptime_str: str


@dataclass(frozen=True)
class StaticSystemInfo:
    os_name: str
    hostname: str
    kernel: str
    cpu_count: int
    ram_total_gb: float


def format_uptime(seconds: float) -> str:
    total = max(0, int(seconds))
    days, rem = divmod(total, 86400)
    hours, rem = divmod(rem, 3600)
    minutes, _ = divmod(rem, 60)
    if days > 0:
        return f"{days}d {hours}h {minutes}m"
    if hours > 0:
        return f"{hours}h {minutes}m"
    return f"{minutes}m"


def format_rate(kbps: float) -> str:
    if kbps >= 1024.0:
        return f"{kbps / 1024.0:.1f} MB/s"
    return f"{kbps:.0f} KB/s"


class SystemStatsProvider:
    """Provides lightweight live system telemetry via psutil."""

    def __init__(self) -> None:
        self._last_net = self._safe_net_io()
        self._last_time = time.monotonic()
        # Prime psutil's non-blocking CPU delta counter
        try:
            psutil.cpu_percent(interval=None)
        except Exception:
            pass

    @staticmethod
    def _safe_net_io() -> tuple[int, int] | None:
        try:
            counters = psutil.net_io_counters()
            if counters is None:
                return None
            return int(counters.bytes_recv), int(counters.bytes_sent)
        except Exception:
            return None

    def static_info(self) -> StaticSystemInfo:
        try:
            mem = psutil.virtual_memory()
            ram_total = mem.total / (1024**3)
        except Exception:
            ram_total = 0.0
        try:
            os_name = f"{platform.system()} {platform.release()}"
        except Exception:
            os_name = "Desconocido"
        try:
            hostname = platform.node() or "winux-pc"
        except Exception:
            hostname = "winux-pc"
        return StaticSystemInfo(
            os_name=os_name,
            hostname=hostname,
            kernel=platform.version()[:40] if platform.version() else "—",
            cpu_count=psutil.cpu_count(logical=True) or 1,
            ram_total_gb=ram_total,
        )

    def snapshot(self) -> SystemSnapshot:
        now = time.monotonic()
        dt = max(0.05, now - self._last_time)
        self._last_time = now

        try:
            cpu = float(psutil.cpu_percent(interval=None))
        except Exception:
            cpu = 0.0

        try:
            vm = psutil.virtual_memory()
            ram_pct = float(vm.percent)
            ram_used = vm.used / (1024**3)
            ram_total = vm.total / (1024**3)
        except Exception:
            ram_pct, ram_used, ram_total = 0.0, 0.0, 0.0

        try:
            du = psutil.disk_usage("/")
            disk_pct = float(du.percent)
            disk_used = du.used / (1024**3)
            disk_total = du.total / (1024**3)
        except Exception:
            disk_pct, disk_used, disk_total = 0.0, 0.0, 0.0

        cur_net = self._safe_net_io()
        rx_kbps = 0.0
        tx_kbps = 0.0
        if cur_net is not None and self._last_net is not None:
            rx_kbps = max(0.0, (cur_net[0] - self._last_net[0]) / dt / 1024.0)
            tx_kbps = max(0.0, (cur_net[1] - self._last_net[1]) / dt / 1024.0)
        self._last_net = cur_net

        bat_pct: int | None = None
        bat_plugged: bool | None = None
        try:
            bat = psutil.sensors_battery()
            if bat is not None:
                bat_pct = int(round(bat.percent))
                bat_plugged = bool(bat.power_plugged)
        except Exception:
            pass

        try:
            uptime = format_uptime(time.time() - psutil.boot_time())
        except Exception:
            uptime = "—"

        return SystemSnapshot(
            cpu_percent=cpu,
            ram_percent=ram_pct,
            ram_used_gb=ram_used,
            ram_total_gb=ram_total,
            disk_percent=disk_pct,
            disk_used_gb=disk_used,
            disk_total_gb=disk_total,
            net_rx_kbps=rx_kbps,
            net_tx_kbps=tx_kbps,
            battery_percent=bat_pct,
            battery_plugged=bat_plugged,
            uptime_str=uptime,
        )
