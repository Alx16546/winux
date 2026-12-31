use std::collections::HashSet;
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_percent: f32,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub net_rx_kbps: f32,
    pub net_tx_kbps: f32,
    pub battery_percent: Option<u8>,
    pub battery_plugged: Option<bool>,
    pub uptime_str: String,
}

impl Default for SystemSnapshot {
    fn default() -> Self {
        Self {
            cpu_percent: 0.0,
            ram_percent: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            disk_percent: 0.0,
            disk_used_gb: 0.0,
            disk_total_gb: 0.0,
            net_rx_kbps: 0.0,
            net_tx_kbps: 0.0,
            battery_percent: None,
            battery_plugged: None,
            uptime_str: "—".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct StaticSystemInfo {
    pub os_name: String,
    pub hostname: String,
    pub kernel: String,
    pub cpu_count: usize,
    pub ram_total_gb: f32,
}

pub fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rem = seconds % 86_400;
    let hours = rem / 3_600;
    let minutes = (rem % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

pub fn format_rate(kbps: f32) -> String {
    if kbps >= 1024.0 {
        format!("{:.1} MB/s", kbps / 1024.0)
    } else {
        format!("{kbps:.0} KB/s")
    }
}

#[cfg(target_os = "windows")]
fn read_battery() -> (Option<u8>, Option<bool>) {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut status) == 0 {
            return (None, None);
        }
        // 128 = no system battery, 255 = unknown
        if status.BatteryFlag & 128 != 0 || status.BatteryLifePercent == 255 {
            return (None, None);
        }
        let plugged = match status.ACLineStatus {
            1 => Some(true),
            0 => Some(false),
            _ => None,
        };
        (Some(status.BatteryLifePercent.min(100)), plugged)
    }
}

#[cfg(not(target_os = "windows"))]
fn read_battery() -> (Option<u8>, Option<bool>) {
    let base = std::path::Path::new("/sys/class/power_supply");
    let Ok(entries) = std::fs::read_dir(base) else {
        return (None, None);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("BAT") {
            let cap = std::fs::read_to_string(entry.path().join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok());
            let status = std::fs::read_to_string(entry.path().join("status")).ok();
            let plugged = status.map(|s| {
                let l = s.trim().to_ascii_lowercase();
                l == "charging" || l == "full"
            });
            if cap.is_some() {
                return (cap.map(|c| c.min(100)), plugged);
            }
        }
    }
    (None, None)
}

pub fn gather_static_info() -> StaticSystemInfo {
    let os_name = {
        let n = System::name().unwrap_or_else(|_| std::env::consts::OS.to_string());
        let v = System::os_version().unwrap_or_default();
        if v.is_empty() {
            n
        } else {
            format!("{n} {v}")
        }
    };
    let hostname = System::host_name().unwrap_or_else(|_| "winux-pc".to_string());
    let kernel_full = System::kernel_version().unwrap_or_else(|_| "—".to_string());
    let kernel = kernel_full.chars().take(40).collect();

    let (cpu_count, ram_total_gb) = match System::new() {
        Ok(mut sys) => {
            sys.refresh_memory();
            sys.refresh_cpu_usage();
            let gb = sys.total_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
            (sys.cpus().len().max(1), gb)
        }
        Err(_) => (1, 0.0),
    };

    StaticSystemInfo {
        os_name,
        hostname,
        kernel,
        cpu_count,
        ram_total_gb,
    }
}

/// Returns up to `max_count` unique running process names for the Systemd TTY effect.
pub fn list_top_process_names(max_count: usize) -> Vec<String> {
    let fallback = vec![
        "explorer.exe".to_string(),
        "dwm.exe".to_string(),
        "Winux.exe".to_string(),
        "audiodg.exe".to_string(),
    ];
    let Ok(mut sys) = System::new() else {
        return fallback;
    };
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let mut seen = HashSet::new();
    let mut names = Vec::with_capacity(max_count);
    for proc_info in sys.processes().values() {
        let raw = proc_info.name().to_string_lossy().trim().to_string();
        if raw.is_empty() || raw.len() >= 32 {
            continue;
        }
        let key = raw.to_ascii_lowercase();
        if seen.insert(key) {
            names.push(raw);
            if names.len() >= max_count {
                break;
            }
        }
    }
    if names.is_empty() {
        fallback
    } else {
        names
    }
}

fn collect_snapshot(
    sys: &mut System,
    disks: &mut Option<Disks>,
    networks: &mut Option<Networks>,
    last_net: &mut Option<(u64, u64)>,
    last_time: &mut Instant,
    refresh_disks: bool,
) -> SystemSnapshot {
    let now = Instant::now();
    let dt = now.duration_since(*last_time).as_secs_f32().max(0.05);
    *last_time = now;

    sys.refresh_cpu_usage();
    sys.refresh_memory();
    if refresh_disks && let Some(d) = disks.as_mut() {
        d.refresh(true);
    }
    if let Some(n) = networks.as_mut() {
        n.refresh(true);
    }

    let cpu_percent = sys.global_cpu_usage().clamp(0.0, 100.0);
    let total_mem = sys.total_memory() as f64;
    let used_mem = sys.used_memory() as f64;
    let ram_total_gb = (total_mem / (1024.0 * 1024.0 * 1024.0)) as f32;
    let ram_used_gb = (used_mem / (1024.0 * 1024.0 * 1024.0)) as f32;
    let ram_percent = if total_mem > 0.0 {
        ((used_mem / total_mem) * 100.0) as f32
    } else {
        0.0
    };

    let (disk_total_gb, disk_used_gb, disk_percent) = if let Some(ds) = disks.as_ref() {
        let chosen = ds
            .iter()
            .find(|d| {
                let mp = d.mount_point().to_string_lossy();
                mp == "/" || mp.eq_ignore_ascii_case("C:\\") || mp.eq_ignore_ascii_case("C:/")
            })
            .or_else(|| ds.iter().next());
        if let Some(d) = chosen {
            let total = d.total_space() as f64;
            let avail = d.available_space() as f64;
            let used = (total - avail).max(0.0);
            let pct = if total > 0.0 {
                (used / total * 100.0) as f32
            } else {
                0.0
            };
            (
                (total / (1024.0 * 1024.0 * 1024.0)) as f32,
                (used / (1024.0 * 1024.0 * 1024.0)) as f32,
                pct,
            )
        } else {
            (0.0, 0.0, 0.0)
        }
    } else {
        (0.0, 0.0, 0.0)
    };

    let (net_rx_kbps, net_tx_kbps) = if let Some(nets) = networks.as_ref() {
        let mut total_rx = 0u64;
        let mut total_tx = 0u64;
        for data in nets.values() {
            total_rx = total_rx.saturating_add(data.total_received());
            total_tx = total_tx.saturating_add(data.total_transmitted());
        }
        let rates = if let Some((prev_rx, prev_tx)) = *last_net {
            let rx = total_rx.saturating_sub(prev_rx) as f32 / dt / 1024.0;
            let tx = total_tx.saturating_sub(prev_tx) as f32 / dt / 1024.0;
            (rx, tx)
        } else {
            (0.0, 0.0)
        };
        *last_net = Some((total_rx, total_tx));
        rates
    } else {
        (0.0, 0.0)
    };

    let (battery_percent, battery_plugged) = read_battery();
    let uptime_str = System::uptime()
        .map(format_uptime)
        .unwrap_or_else(|_| "—".to_string());

    SystemSnapshot {
        cpu_percent,
        ram_percent,
        ram_used_gb,
        ram_total_gb,
        disk_percent,
        disk_used_gb,
        disk_total_gb,
        net_rx_kbps,
        net_tx_kbps,
        battery_percent,
        battery_plugged,
        uptime_str,
    }
}

struct TelemetryControl {
    active: bool,
    stop: bool,
}

/// Non-blocking background system telemetry service.
/// Parks on a `Condvar` (0% CPU) when no telemetry HUD/bar is visible.
pub struct SystemStatsService {
    latest: Arc<RwLock<Arc<SystemSnapshot>>>,
    static_info: StaticSystemInfo,
    ctrl: Arc<(Mutex<TelemetryControl>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl SystemStatsService {
    pub fn start() -> Self {
        let static_info = gather_static_info();
        let latest = Arc::new(RwLock::new(Arc::new(SystemSnapshot::default())));
        let ctrl = Arc::new((
            Mutex::new(TelemetryControl {
                active: false,
                stop: false,
            }),
            Condvar::new(),
        ));

        let latest_bg = Arc::clone(&latest);
        let ctrl_bg = Arc::clone(&ctrl);

        let thread = thread::Builder::new()
            .name("winux-telemetry".to_string())
            .spawn(move || {
                let Ok(mut sys) = System::new() else {
                    return;
                };
                let mut disks = Disks::new_with_refreshed_list()
                    .or_else(|_| {
                        Disks::new_with_refreshed_list_specifics(sysinfo::DiskRefreshKind::nothing())
                    })
                    .ok();
                let mut networks = Networks::new_with_refreshed_list().ok();
                let mut last_net: Option<(u64, u64)> = None;
                let mut last_time = Instant::now();
                let mut tick: u64 = 0;

                // Initial prime snapshot
                sys.refresh_cpu_usage();
                let initial_snap = collect_snapshot(
                    &mut sys,
                    &mut disks,
                    &mut networks,
                    &mut last_net,
                    &mut last_time,
                    true,
                );
                if let Ok(mut guard) = latest_bg.write() {
                    *guard = Arc::new(initial_snap);
                }

                let (lock, cvar) = &*ctrl_bg;
                loop {
                    {
                        let Ok(mut guard) = lock.lock() else {
                            return;
                        };
                        while !guard.active && !guard.stop {
                            guard = match cvar.wait(guard) {
                                Ok(g) => g,
                                Err(_) => return,
                            };
                        }
                        if guard.stop {
                            return;
                        }
                        let (g, _) = match cvar.wait_timeout(guard, Duration::from_millis(1200)) {
                            Ok(res) => res,
                            Err(_) => return,
                        };
                        if g.stop {
                            return;
                        }
                        if !g.active {
                            continue;
                        }
                    }

                    tick = tick.wrapping_add(1);
                    let refresh_disks = tick.is_multiple_of(12);
                    let snap = collect_snapshot(
                        &mut sys,
                        &mut disks,
                        &mut networks,
                        &mut last_net,
                        &mut last_time,
                        refresh_disks,
                    );
                    if let Ok(mut guard) = latest_bg.write() {
                        *guard = Arc::new(snap);
                    }
                }
            })
            .ok();

        Self {
            latest,
            static_info,
            ctrl,
            thread,
        }
    }

    pub fn set_active(&self, active: bool) {
        let (lock, cvar) = &*self.ctrl;
        if let Ok(mut guard) = lock.lock()
            && guard.active != active
        {
            guard.active = active;
            cvar.notify_all();
        }
    }

    pub fn snapshot_arc(&self) -> Arc<SystemSnapshot> {
        self.latest
            .read()
            .map(|g| Arc::clone(&g))
            .unwrap_or_else(|_| Arc::new(SystemSnapshot::default()))
    }

    pub fn snapshot(&self) -> SystemSnapshot {
        (*self.snapshot_arc()).clone()
    }

    pub fn static_info(&self) -> &StaticSystemInfo {
        &self.static_info
    }
}

impl Drop for SystemStatsService {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.ctrl;
        if let Ok(mut guard) = lock.lock() {
            guard.stop = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}
