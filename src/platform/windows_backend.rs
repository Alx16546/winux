use crate::config::{get_backup_state_path, TaskbarConfig};
use crate::platform::win32_types::{
    corner_preference_code, hex_to_colorref, rgba_to_abgr_u32, should_apply_floating_dock,
    AccentPolicy, RegistryBackupEntry, WindowCompositionAttribData, ACCENT_DISABLED,
    ACCENT_ENABLE_ACRYLICBLURBEHIND, ACCENT_ENABLE_BLURBEHIND, ACCENT_ENABLE_GRADIENT,
    ACCENT_ENABLE_TRANSPARENTGRADIENT, DWMNCRP_DISABLED, DWMNCRP_USEWINDOWSTYLE,
    DWMWCP_DEFAULT, DWMWCP_DONOTROUND, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE,
    DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, EWX_LOGOFF, GWL_EXSTYLE, LWA_ALPHA,
    SPI_GETWORKAREA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SW_HIDE, SW_RESTORE, SW_SHOW, TASKBAR_REGISTRY_SPEC, WCA_ACCENT_POLICY, WS_EX_LAYERED,
};
use crate::platform::{AppEntry, MonitorRect, PlatformBackend, PowerAction};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use std::sync::{Mutex, OnceLock};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateRoundRectRgn, DeleteDC, DeleteObject,
    EnumDisplayMonitors, GetDC, GetDIBits, GetMonitorInfoW, InvalidateRect, ReleaseDC,
    SelectObject, SetWindowRgn, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS,
    HDC, HMONITOR, MONITORINFO, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Power::SetSuspendState;
use windows_sys::Win32::System::Shutdown::{ExitWindowsEx, LockWorkStation};
use windows_sys::Win32::UI::Shell::{
    SHAppBarMessage, ShellExecuteW, ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE,
    ABM_SETPOS, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetSystemMetrics, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindow, IsWindowVisible, IsZoomed, SetLayeredWindowAttributes,
    SetWindowPos, ShowWindow, SystemParametersInfoW, MONITORINFOF_PRIMARY, SM_CXSCREEN,
    SM_CYSCREEN,
};
use winreg::enums::{HKEY_CURRENT_USER, REG_DWORD};
use winreg::{RegKey, RegValue};

#[cfg(target_pointer_width = "64")]
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW};
#[cfg(target_pointer_width = "32")]
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongW, SetWindowLongW};

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

const SKIP_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "DV2ControlHost",
    "TopLevelWindowForOverflowXamlIsland",
    "MultitaskingViewFrame",
];

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_window_composition_fn() -> Option<SetWindowCompositionAttributeFn> {
    static FN_PTR: OnceLock<Option<SetWindowCompositionAttributeFn>> = OnceLock::new();
    *FN_PTR.get_or_init(|| unsafe {
        let user32_name = to_wide("user32.dll");
        let hmod = GetModuleHandleW(user32_name.as_ptr());
        if hmod.is_null() {
            return None;
        }
        let proc = GetProcAddress(hmod, b"SetWindowCompositionAttribute\0".as_ptr())?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            SetWindowCompositionAttributeFn,
        >(proc))
    })
}

fn get_exstyle(hwnd: HWND) -> isize {
    unsafe {
        #[cfg(target_pointer_width = "64")]
        {
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE)
        }
        #[cfg(target_pointer_width = "32")]
        {
            GetWindowLongW(hwnd, GWL_EXSTYLE) as isize
        }
    }
}

fn set_exstyle(hwnd: HWND, style: isize) {
    unsafe {
        #[cfg(target_pointer_width = "64")]
        {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        }
        #[cfg(target_pointer_width = "32")]
        {
            SetWindowLongW(hwnd, GWL_EXSTYLE, style as i32);
        }
    }
}

fn window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

fn window_title(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let written = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if written <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..written as usize])
    }
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    pid
}

fn is_candidate_window(hwnd: HWND, own_pid: u32) -> bool {
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return false;
        }
        if window_pid(hwnd) == own_pid {
            return false;
        }
        let cls = window_class(hwnd);
        if SKIP_CLASSES.iter().any(|c| *c == cls) {
            return false;
        }
        if window_title(hwnd).is_empty() {
            return false;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return false;
        }
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        if sw > 0 && sh > 0 {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w >= sw && h >= sh && IsZoomed(hwnd) == 0 {
                return false; // Skip borderless fullscreen apps/games
            }
        }
    }
    true
}

struct EnumCtx {
    own_pid: u32,
    found: Vec<isize>,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam as *mut EnumCtx) };
    if is_candidate_window(hwnd, ctx.own_pid) {
        ctx.found.push(hwnd as isize);
    }
    1
}

fn enumerate_candidate_windows(own_pid: u32) -> Vec<isize> {
    let mut ctx = EnumCtx {
        own_pid,
        found: Vec::with_capacity(32),
    };
    unsafe {
        EnumWindows(Some(enum_windows_cb), &mut ctx as *mut EnumCtx as LPARAM);
    }
    ctx.found
}

unsafe extern "system" fn enum_monitors_cb(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = unsafe { &mut *(lparam as *mut Vec<MonitorRect>) };
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(hmon, &mut info) } != 0 {
        let rc = info.rcMonitor;
        list.push(MonitorRect {
            x: rc.left,
            y: rc.top,
            width: rc.right - rc.left,
            height: rc.bottom - rc.top,
            is_primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
        });
    }
    1
}

#[derive(Default)]
struct BackendState {
    applied_borders: HashMap<isize, (u32, u32)>,
    applied_opacity: HashMap<isize, u8>,
    hidden_taskbars: HashSet<isize>,
    last_autohide: HashMap<isize, bool>,
    last_accent_policy: HashMap<isize, AccentPolicy>,
    last_dock_state: HashMap<isize, (i32, i32, i32, i32, i32)>,
    dock_dwm_applied: HashSet<isize>,
    docked_children: HashMap<isize, Vec<isize>>,
    registered_appbars: HashSet<isize>,
    apps_cache: Option<Vec<AppEntry>>,
    tick_counter: u32,
}

pub struct WindowsBackend {
    backup_path: PathBuf,
    own_pid: u32,
    state: Mutex<BackendState>,
}

impl WindowsBackend {
    pub fn new(backup_path: Option<PathBuf>) -> Self {
        Self {
            backup_path: backup_path.unwrap_or_else(get_backup_state_path),
            own_pid: std::process::id(),
            state: Mutex::new(BackendState::default()),
        }
    }

    fn get_taskbar_hwnds(&self) -> Vec<isize> {
        let mut hwnds = Vec::new();
        let tray_cls = to_wide("Shell_TrayWnd");
        let sec_cls = to_wide("Shell_SecondaryTrayWnd");
        unsafe {
            let primary = FindWindowW(tray_cls.as_ptr(), ptr::null());
            if !primary.is_null() {
                hwnds.push(primary as isize);
            }
            let mut prev: HWND = ptr::null_mut();
            loop {
                let sec = FindWindowExW(ptr::null_mut(), prev, sec_cls.as_ptr(), ptr::null());
                if sec.is_null() {
                    break;
                }
                hwnds.push(sec as isize);
                prev = sec;
            }
        }
        hwnds
    }

    fn set_accent_policy(&self, hwnd: isize, policy: AccentPolicy) {
        let Some(func) = set_window_composition_fn() else {
            return;
        };
        let mut pol = policy;
        let mut data = WindowCompositionAttribData {
            attribute: WCA_ACCENT_POLICY,
            data: (&mut pol as *mut AccentPolicy).cast::<c_void>(),
            size_of_data: std::mem::size_of::<AccentPolicy>(),
        };
        unsafe {
            func(hwnd as HWND, &mut data);
        }
    }

    fn set_dock_dwm_attributes(hwnd: isize, active: bool) {
        let (nc_policy, border_color, corner_pref) = if active {
            (DWMNCRP_DISABLED, DWMWA_COLOR_NONE, DWMWCP_DONOTROUND)
        } else {
            (DWMNCRP_USEWINDOWSTYLE, DWMWA_COLOR_DEFAULT, DWMWCP_DEFAULT)
        };
        unsafe {
            DwmSetWindowAttribute(
                hwnd as HWND,
                DWMWA_NCRENDERING_POLICY,
                (&nc_policy as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            DwmSetWindowAttribute(
                hwnd as HWND,
                DWMWA_BORDER_COLOR,
                (&border_color as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            DwmSetWindowAttribute(
                hwnd as HWND,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner_pref as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    fn flush_taskbar_frame_and_desktop(hwnd: isize, rect: Option<RECT>) {
        unsafe {
            SetWindowPos(
                hwnd as HWND,
                ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            if let Some(rc) = rect {
                InvalidateRect(ptr::null_mut(), &rc as *const RECT, 1);
            } else {
                InvalidateRect(ptr::null_mut(), ptr::null(), 1);
            }
            let _ = DwmFlush();
        }
    }

    fn clip_win11_xaml_bridges(
        parent: isize,
        parent_rect: RECT,
        margin_x: i32,
        inset_y: i32,
        radius: i32,
    ) -> Vec<isize> {
        let mut clipped = Vec::new();
        let bridge_cls = to_wide("Windows.UI.Composition.DesktopWindowContentBridge");
        let dock_left_screen = parent_rect.left + margin_x;
        let dock_top_screen = parent_rect.top + inset_y;
        let dock_right_screen = parent_rect.right - margin_x;
        let dock_bottom_screen = parent_rect.bottom - inset_y;

        unsafe {
            let mut prev: HWND = ptr::null_mut();
            loop {
                let child = FindWindowExW(parent as HWND, prev, bridge_cls.as_ptr(), ptr::null());
                if child.is_null() {
                    break;
                }
                prev = child;

                let mut crc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetWindowRect(child, &mut crc) == 0 {
                    continue;
                }
                let cw = crc.right - crc.left;
                let ch = crc.bottom - crc.top;
                if cw <= 0 || ch <= 0 {
                    continue;
                }
                let l = (dock_left_screen - crc.left).clamp(0, cw);
                let t = (dock_top_screen - crc.top).clamp(0, ch);
                let r = (dock_right_screen - crc.left).clamp(0, cw);
                let b = (dock_bottom_screen - crc.top).clamp(0, ch);
                if r <= l || b <= t {
                    continue;
                }
                let child_rad = radius.clamp(0, (b - t).min(r - l));
                let hrgn = CreateRoundRectRgn(l, t, r, b, child_rad, child_rad);
                if hrgn.is_null() {
                    continue;
                }
                if SetWindowRgn(child, hrgn, 1) != 0 {
                    // Windows owns `hrgn` after SetWindowRgn succeeds; NEVER DeleteObject on success.
                    clipped.push(child as isize);
                } else {
                    DeleteObject(hrgn);
                }
            }
        }
        clipped
    }

    fn clear_dock_region(hwnd: isize, state: &mut BackendState) {
        let had_dock = state.last_dock_state.remove(&hwnd).is_some();
        let had_dwm = state.dock_dwm_applied.remove(&hwnd);
        let children = state.docked_children.remove(&hwnd).unwrap_or_default();
        if !had_dock && !had_dwm && children.is_empty() {
            return;
        }

        unsafe {
            for child in children {
                if IsWindow(child as HWND) != 0 {
                    SetWindowRgn(child as HWND, ptr::null_mut(), 1);
                }
            }
            if IsWindow(hwnd as HWND) != 0 {
                SetWindowRgn(hwnd as HWND, ptr::null_mut(), 1);
            }
        }
        if had_dwm && unsafe { IsWindow(hwnd as HWND) != 0 } {
            Self::set_dock_dwm_attributes(hwnd, false);
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let rect_opt = if unsafe { GetWindowRect(hwnd as HWND, &mut rect) } != 0 {
            Some(rect)
        } else {
            None
        };
        Self::flush_taskbar_frame_and_desktop(hwnd, rect_opt);
    }

    fn set_taskbar_autohide(&self, hwnd: isize, enabled: bool, state: &mut BackendState) {
        if state.last_autohide.get(&hwnd) == Some(&enabled) {
            return;
        }
        unsafe {
            let mut abd: APPBARDATA = std::mem::zeroed();
            abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
            abd.hWnd = hwnd as HWND;
            abd.lParam = if enabled {
                ABS_AUTOHIDE as isize
            } else {
                ABS_ALWAYSONTOP as isize
            };
            SHAppBarMessage(ABM_SETSTATE, &mut abd);
        }
        state.last_autohide.insert(hwnd, enabled);
    }

    fn apply_floating_dock(
        &self,
        hwnd: isize,
        dock_active: bool,
        config: &TaskbarConfig,
        state: &mut BackendState,
    ) {
        if !dock_active {
            Self::clear_dock_region(hwnd, state);
            return;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetWindowRect(hwnd as HWND, &mut rect) } == 0 {
            return;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 {
            return;
        }
        let margin_x = (width as f32 * (config.dock_margin_percent as f32 / 100.0)) as i32;
        let inset_y = if height > 30 { 4 } else { 2 };
        let radius = (config.dock_corner_radius * 2).clamp(0, height);
        let key = (margin_x, width - margin_x, height, inset_y, radius);
        if state.last_dock_state.get(&hwnd) == Some(&key) {
            return;
        }

        // Suppress DWM non-client frame/border/corners before clipping so no black box surrounds the dock.
        Self::set_dock_dwm_attributes(hwnd, true);
        state.dock_dwm_applied.insert(hwnd);

        unsafe {
            let hrgn = CreateRoundRectRgn(
                margin_x,
                inset_y,
                width - margin_x,
                height - inset_y,
                radius,
                radius,
            );
            if hrgn.is_null() {
                return;
            }
            let ok = SetWindowRgn(hwnd as HWND, hrgn, 1);
            if ok != 0 {
                // Windows owns `hrgn` after SetWindowRgn succeeds; NEVER DeleteObject on success.
                state.last_dock_state.insert(hwnd, key);
            } else {
                DeleteObject(hrgn);
                return;
            }
        }

        // Also clip Windows 11 XAML composition bridge children to eliminate black margins outside the dock.
        let clipped_children =
            Self::clip_win11_xaml_bridges(hwnd, rect, margin_x, inset_y, radius);
        if clipped_children.is_empty() {
            state.docked_children.remove(&hwnd);
        } else {
            state.docked_children.insert(hwnd, clipped_children);
        }

        // Force frame recalculation and repaint exposed desktop pixels underneath cut-out margins.
        Self::flush_taskbar_frame_and_desktop(hwnd, Some(rect));
    }

    fn restore_taskbar_windows(&self, hwnds: &[isize], state: &mut BackendState) {
        for &hwnd in hwnds {
            unsafe {
                ShowWindow(hwnd as HWND, SW_SHOW);
            }
            Self::clear_dock_region(hwnd, state);
            state.hidden_taskbars.remove(&hwnd);
            state.last_accent_policy.remove(&hwnd);
            self.set_accent_policy(
                hwnd,
                AccentPolicy {
                    accent_state: ACCENT_DISABLED,
                    accent_flags: 0,
                    gradient_color: 0,
                    animation_id: 0,
                },
            );
            self.set_taskbar_autohide(hwnd, false, state);
            state.last_autohide.remove(&hwnd);
        }
    }

    fn save_registry_backup_if_missing(&self) {
        if self.backup_path.exists() {
            return;
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut backup: HashMap<String, RegistryBackupEntry> = HashMap::new();
        for &(key_id, subkey, value_name) in TASKBAR_REGISTRY_SPEC {
            let entry = hkcu
                .open_subkey(subkey)
                .ok()
                .and_then(|k| k.get_raw_value(value_name).ok())
                .map(|rv| {
                    let val = if rv.bytes.len() >= 4 {
                        u32::from_le_bytes([rv.bytes[0], rv.bytes[1], rv.bytes[2], rv.bytes[3]])
                    } else {
                        0
                    };
                    RegistryBackupEntry {
                        exists: true,
                        value: Some(val),
                        value_type: Some(rv.vtype as u32),
                    }
                })
                .unwrap_or(RegistryBackupEntry {
                    exists: false,
                    value: None,
                    value_type: None,
                });
            backup.insert(key_id.to_string(), entry);
        }
        if let Some(parent) = self.backup_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&backup) {
            let _ = fs::write(&self.backup_path, json);
        }
    }

    fn restore_borders_locked(&self, state: &mut BackendState) {
        let default_color = DWMWA_COLOR_DEFAULT;
        let default_corner = 0u32;
        for hwnd in state.applied_borders.keys().copied().collect::<Vec<_>>() {
            unsafe {
                if IsWindow(hwnd as HWND) != 0 {
                    DwmSetWindowAttribute(
                        hwnd as HWND,
                        DWMWA_BORDER_COLOR,
                        (&default_color as *const u32).cast::<c_void>(),
                        std::mem::size_of::<u32>() as u32,
                    );
                    DwmSetWindowAttribute(
                        hwnd as HWND,
                        DWMWA_WINDOW_CORNER_PREFERENCE,
                        (&default_corner as *const u32).cast::<c_void>(),
                        std::mem::size_of::<u32>() as u32,
                    );
                }
            }
        }
        state.applied_borders.clear();
    }

    fn restore_opacity_locked(&self, state: &mut BackendState) {
        for hwnd in state.applied_opacity.keys().copied().collect::<Vec<_>>() {
            unsafe {
                if IsWindow(hwnd as HWND) != 0 {
                    SetLayeredWindowAttributes(hwnd as HWND, 0, 255, LWA_ALPHA);
                }
            }
        }
        state.applied_opacity.clear();
    }
}

fn scan_lnk_dir(dir: &Path, seen: &mut HashSet<String>, out: &mut Vec<AppEntry>, depth: usize) {
    if depth > 4 || !dir.exists() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_lnk_dir(&path, seen, out, depth + 1);
            continue;
        }
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let low = stem.to_ascii_lowercase();
            if low.contains("uninstall") || low.contains("desinstalar") {
                continue;
            }
            if seen.insert(low) {
                out.push(AppEntry::new(
                    stem,
                    &path.to_string_lossy(),
                    "Menú Inicio",
                    "app",
                ));
            }
        }
    }
}

impl PlatformBackend for WindowsBackend {
    fn is_windows(&self) -> bool {
        true
    }

    fn platform_summary(&self) -> &'static str {
        "Windows Win32 (GPU WGSL)"
    }

    fn apply_taskbar_style(&self, config: &TaskbarConfig, has_maximized_window: bool) {
        let hwnds = self.get_taskbar_hwnds();
        if hwnds.is_empty() {
            return;
        }
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if !config.enabled {
            self.restore_taskbar_windows(&hwnds, &mut state);
            return;
        }

        let mut effective = config.style.as_str();
        if config.dynamic_on_maximize
            && has_maximized_window
            && effective != "default"
            && effective != "hidden"
        {
            effective = config.maximized_style.as_str();
        }

        let dock_active = should_apply_floating_dock(config, has_maximized_window);
        state.tick_counter = state.tick_counter.wrapping_add(1);
        let periodic_refresh = !dock_active && state.tick_counter.is_multiple_of(4);

        for hwnd in hwnds {
            if effective == "hidden" {
                if state.hidden_taskbars.insert(hwnd) {
                    unsafe {
                        ShowWindow(hwnd as HWND, SW_HIDE);
                    }
                    state.last_accent_policy.remove(&hwnd);
                }
                continue;
            }
            if state.hidden_taskbars.remove(&hwnd) {
                unsafe {
                    ShowWindow(hwnd as HWND, SW_SHOW);
                }
                state.last_accent_policy.remove(&hwnd);
            }

            let policy = match effective {
                "default" => AccentPolicy {
                    accent_state: ACCENT_DISABLED,
                    accent_flags: 0,
                    gradient_color: 0,
                    animation_id: 0,
                },
                "transparent" => AccentPolicy {
                    accent_state: ACCENT_ENABLE_TRANSPARENTGRADIENT,
                    accent_flags: 2,
                    gradient_color: rgba_to_abgr_u32(&config.color, 0).unwrap_or(0),
                    animation_id: 0,
                },
                "blur" => AccentPolicy {
                    accent_state: ACCENT_ENABLE_BLURBEHIND,
                    accent_flags: 0,
                    gradient_color: 0,
                    animation_id: 0,
                },
                "acrylic" => {
                    // Windows Acrylic turns invisible when alpha == 0
                    let alpha = config.opacity.clamp(1, 255) as u8;
                    AccentPolicy {
                        accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
                        accent_flags: 2,
                        gradient_color: rgba_to_abgr_u32(&config.color, alpha)
                            .unwrap_or(0x011b_1111),
                        animation_id: 0,
                    }
                }
                "solid" => AccentPolicy {
                    accent_state: ACCENT_ENABLE_GRADIENT,
                    accent_flags: 2,
                    gradient_color: rgba_to_abgr_u32(&config.color, 255).unwrap_or(0xFF1b_1111),
                    animation_id: 0,
                },
                _ => continue,
            };

            let accent_changed = state.last_accent_policy.get(&hwnd) != Some(&policy);
            if accent_changed || periodic_refresh {
                self.set_accent_policy(hwnd, policy);
                state.last_accent_policy.insert(hwnd, policy);
                if dock_active {
                    // SetWindowCompositionAttribute resets DWM surface bounds; re-apply clip region immediately after.
                    state.last_dock_state.remove(&hwnd);
                }
            }
            self.set_taskbar_autohide(hwnd, config.auto_hide, &mut state);
            self.apply_floating_dock(hwnd, dock_active, config, &mut state);
        }
    }

    fn apply_taskbar_registry(&self, config: &TaskbarConfig) -> Vec<String> {
        self.save_registry_backup_if_missing();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let size_val = match config.size.as_str() {
            "small" => 0u32,
            "large" => 2u32,
            _ => 1u32,
        };
        let updates: [(&str, u32); 6] = [
            ("TaskbarAl", if config.alignment == "left" { 0 } else { 1 }),
            ("TaskbarSi", size_val),
            ("ShowTaskViewButton", if config.hide_task_view { 0 } else { 1 }),
            ("TaskbarDa", if config.hide_widgets { 0 } else { 1 }),
            (
                "ShowSecondsInSystemClock",
                if config.show_clock_seconds { 1 } else { 0 },
            ),
            ("SearchboxTaskbarMode", if config.hide_search { 0 } else { 2 }),
        ];

        let mut changed = Vec::new();
        for (key_id, new_val) in updates {
            let Some(&(_, subkey, value_name)) =
                TASKBAR_REGISTRY_SPEC.iter().find(|spec| spec.0 == key_id)
            else {
                continue;
            };
            if let Ok((key, _)) = hkcu.create_subkey(subkey)
                && key.set_value(value_name, &new_val).is_ok()
            {
                changed.push(key_id.to_string());
            }
        }
        changed
    }

    fn restore_taskbar(&self) {
        let hwnds = self.get_taskbar_hwnds();
        if let Ok(mut state) = self.state.lock() {
            self.restore_taskbar_windows(&hwnds, &mut state);
        }
        let Ok(content) = fs::read_to_string(&self.backup_path) else {
            return;
        };
        let Ok(backup) = serde_json::from_str::<HashMap<String, RegistryBackupEntry>>(&content)
        else {
            return;
        };
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for (key_id, info) in backup {
            let Some(&(_, subkey, value_name)) =
                TASKBAR_REGISTRY_SPEC.iter().find(|spec| spec.0 == key_id)
            else {
                continue;
            };
            if info.exists {
                let val = info.value.unwrap_or(0);
                let vtype = info.value_type.unwrap_or(REG_DWORD as u32);
                if let Ok((key, _)) = hkcu.create_subkey(subkey) {
                    if vtype == REG_DWORD as u32 {
                        let _ = key.set_value(value_name, &val);
                    } else {
                        let raw = RegValue {
                            bytes: val.to_le_bytes().to_vec().into(),
                            vtype: REG_DWORD,
                        };
                        let _ = key.set_raw_value(value_name, &raw);
                    }
                }
            } else if let Ok(key) = hkcu.open_subkey_with_flags(subkey, winreg::enums::KEY_SET_VALUE)
            {
                let _ = key.delete_value(value_name);
            }
        }
    }

    fn restart_explorer(&self) -> bool {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "explorer.exe"])
            .status();
        let ok = Command::new("explorer.exe").spawn().is_ok();
        if let Ok(mut state) = self.state.lock() {
            state.last_dock_state.clear();
            state.last_autohide.clear();
            state.last_accent_policy.clear();
            state.dock_dwm_applied.clear();
            state.docked_children.clear();
        }
        ok
    }

    fn has_maximized_window(&self) -> bool {
        for hwnd in enumerate_candidate_windows(self.own_pid) {
            if unsafe { IsZoomed(hwnd as HWND) } != 0 {
                return true;
            }
        }
        false
    }

    fn get_active_window_info(&self) -> (isize, String) {
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_null() {
            return (0, String::new());
        }
        (fg as isize, window_title(fg))
    }

    fn apply_hyprland_borders(
        &self,
        enabled: bool,
        active_color: &str,
        inactive_color: &str,
        corners: &str,
    ) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if !enabled {
            if !state.applied_borders.is_empty() {
                self.restore_borders_locked(&mut state);
            }
            return;
        }
        let fg = unsafe { GetForegroundWindow() } as isize;
        let active_ref = hex_to_colorref(active_color).unwrap_or(0x00FF_5C7C);
        let inactive_ref = hex_to_colorref(inactive_color).unwrap_or(0x0045_2F2A);
        let corner_pref = corner_preference_code(corners);

        state
            .applied_borders
            .retain(|&h, _| unsafe { IsWindow(h as HWND) != 0 });

        for hwnd in enumerate_candidate_windows(self.own_pid) {
            let color = if hwnd == fg { active_ref } else { inactive_ref };
            let target = (color, corner_pref);
            if state.applied_borders.get(&hwnd) == Some(&target) {
                continue;
            }
            unsafe {
                DwmSetWindowAttribute(
                    hwnd as HWND,
                    DWMWA_BORDER_COLOR,
                    (&color as *const u32).cast::<c_void>(),
                    std::mem::size_of::<u32>() as u32,
                );
                DwmSetWindowAttribute(
                    hwnd as HWND,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&corner_pref as *const u32).cast::<c_void>(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
            state.applied_borders.insert(hwnd, target);
        }
    }

    fn apply_picom_opacity(&self, enabled: bool, inactive_opacity_percent: i32) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if !enabled {
            if !state.applied_opacity.is_empty() {
                self.restore_opacity_locked(&mut state);
            }
            return;
        }
        let fg = unsafe { GetForegroundWindow() } as isize;
        let inactive_alpha = ((255.0 * (inactive_opacity_percent.clamp(70, 100) as f32 / 100.0))
            as u8)
            .max(178);

        state
            .applied_opacity
            .retain(|&h, _| unsafe { IsWindow(h as HWND) != 0 });

        for hwnd in enumerate_candidate_windows(self.own_pid) {
            let alpha = if hwnd == fg { 255u8 } else { inactive_alpha };
            if state.applied_opacity.get(&hwnd) == Some(&alpha) {
                continue;
            }
            let ex = get_exstyle(hwnd as HWND);
            if (ex & WS_EX_LAYERED) == 0 {
                set_exstyle(hwnd as HWND, ex | WS_EX_LAYERED);
            }
            unsafe {
                SetLayeredWindowAttributes(hwnd as HWND, 0, alpha, LWA_ALPHA);
            }
            state.applied_opacity.insert(hwnd, alpha);
        }
    }

    fn restore_window_effects(&self) {
        if let Ok(mut state) = self.state.lock() {
            self.restore_borders_locked(&mut state);
            self.restore_opacity_locked(&mut state);
        }
    }

    fn tile_foreground_window(&self, direction: &str, gap: i32, top_bar_height: i32) -> bool {
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_null() || !is_candidate_window(fg, self.own_pid) {
            return false;
        }
        let mut work = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                (&mut work as *mut RECT).cast::<c_void>(),
                0,
            )
        } == 0
        {
            return false;
        }
        let g = gap.max(0);
        let left = work.left + g;
        let top = work.top + top_bar_height.max(0) + g;
        let right = work.right - g;
        let bottom = work.bottom - g;
        let avail_w = (right - left).max(200);
        let avail_h = (bottom - top).max(150);
        let half_w = (avail_w - g) / 2;
        let half_h = (avail_h - g) / 2;

        let (x, y, w, h) = match direction {
            "left" => (left, top, half_w, avail_h),
            "right" => (left + half_w + g, top, half_w, avail_h),
            "up" => (left, top, avail_w, avail_h),
            "down" => (left, top + half_h + g, avail_w, half_h),
            "q1" => (left, top, half_w, half_h),
            "q2" => (left + half_w + g, top, half_w, half_h),
            "q3" => (left, top + half_h + g, half_w, half_h),
            "q4" => (left + half_w + g, top + half_h + g, half_w, half_h),
            _ => return false,
        };
        unsafe {
            if IsZoomed(fg) != 0 {
                ShowWindow(fg, SW_RESTORE);
            }
            SetWindowPos(fg, ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) != 0
        }
    }

    fn execute_power_action(&self, action: PowerAction) -> bool {
        match action {
            PowerAction::Preview => true,
            PowerAction::Shutdown => Command::new("shutdown")
                .args(["/s", "/t", "0"])
                .spawn()
                .is_ok(),
            PowerAction::Restart => Command::new("shutdown")
                .args(["/r", "/t", "0"])
                .spawn()
                .is_ok(),
            PowerAction::Lock => unsafe { LockWorkStation() != 0 },
            PowerAction::Sleep => unsafe { SetSuspendState(false, true, false) },
            PowerAction::Logout => unsafe { ExitWindowsEx(EWX_LOGOFF, 0) != 0 },
        }
    }

    fn set_startup_enabled(&self, enabled: bool, command: &str) -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let subkey = r"Software\Microsoft\Windows\CurrentVersion\Run";
        let Ok((key, _)) = hkcu.create_subkey(subkey) else {
            return false;
        };
        if enabled {
            key.set_value("Winux", &command).is_ok()
        } else {
            let _ = key.delete_value("Winux");
            true
        }
    }

    fn create_desktop_power_shortcut(&self, shortcut_name: &str) -> (bool, String) {
        let desktop = dirs::desktop_dir()
            .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop")))
            .unwrap_or_else(|| PathBuf::from("."));
        let lnk_path = desktop.join(format!("{shortcut_name}.lnk"));
        let exe_path = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "Winux.exe".to_string());

        let esc_lnk = lnk_path.to_string_lossy().replace('\'', "''");
        let esc_exe = exe_path.replace('\'', "''");
        let ps_script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{esc_lnk}'); \
             $s.TargetPath = '{esc_exe}'; \
             $s.Arguments = '--power-menu'; \
             $s.Description = 'Apagar Windows con animaciones GPU Winux'; \
             $s.Save()"
        );
        match Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps_script])
            .output()
        {
            Ok(out) if out.status.success() => (true, lnk_path.to_string_lossy().to_string()),
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                (
                    false,
                    if err.is_empty() {
                        "PowerShell no pudo crear el acceso directo.".to_string()
                    } else {
                        err
                    },
                )
            }
            Err(e) => (false, e.to_string()),
        }
    }

    fn list_installed_apps(&self) -> Vec<AppEntry> {
        if let Ok(state) = self.state.lock()
            && let Some(cached) = &state.apps_cache
        {
            return cached.clone();
        }
        let mut apps = vec![
            AppEntry::new("Bloc de notas", "notepad.exe", "Sistema", "edit"),
            AppEntry::new("Calculadora", "calc.exe", "Sistema", "calc"),
            AppEntry::new("Windows Terminal", "wt.exe", "Terminal", "term"),
            AppEntry::new("Símbolo del sistema (CMD)", "cmd.exe", "Terminal", "term"),
            AppEntry::new("PowerShell", "powershell.exe", "Terminal", "term"),
            AppEntry::new("Explorador de archivos", "explorer.exe", "Sistema", "folder"),
            AppEntry::new("Administrador de tareas", "taskmgr.exe", "Sistema", "cpu"),
            AppEntry::new("Configuración de Windows", "ms-settings:", "Sistema", "settings"),
        ];
        let mut seen: HashSet<String> = apps.iter().map(|a| a.name.to_ascii_lowercase()).collect();

        let prog_data = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".to_string());
        let app_data = std::env::var("APPDATA").unwrap_or_default();
        let roots = [
            PathBuf::from(prog_data).join(r"Microsoft\Windows\Start Menu\Programs"),
            PathBuf::from(app_data).join(r"Microsoft\Windows\Start Menu\Programs"),
        ];
        for root in &roots {
            scan_lnk_dir(root, &mut seen, &mut apps, 0);
        }
        apps.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));

        if let Ok(mut state) = self.state.lock() {
            state.apps_cache = Some(apps.clone());
        }
        apps
    }

    fn launch_app(&self, target: &str) -> bool {
        let wide_open = to_wide("open");
        let wide_target = to_wide(target);
        let res = unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                wide_open.as_ptr(),
                wide_target.as_ptr(),
                ptr::null(),
                ptr::null(),
                SW_SHOW,
            )
        };
        (res as isize) > 32
    }

    fn register_appbar(&self, hwnd: isize, edge: &str, height: i32) -> bool {
        if hwnd == 0 {
            return false;
        }
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        unsafe {
            let mut abd: APPBARDATA = std::mem::zeroed();
            abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
            abd.hWnd = hwnd as HWND;
            if state.registered_appbars.insert(hwnd) {
                SHAppBarMessage(ABM_NEW, &mut abd);
            }
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            abd.uEdge = if edge == "bottom" { ABE_BOTTOM } else { ABE_TOP };
            abd.rc.left = 0;
            abd.rc.right = sw;
            if edge == "bottom" {
                abd.rc.top = (sh - height).max(0);
                abd.rc.bottom = sh;
            } else {
                abd.rc.top = 0;
                abd.rc.bottom = height;
            }
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            SHAppBarMessage(ABM_SETPOS, &mut abd);
        }
        true
    }

    fn unregister_appbar(&self, hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if !state.registered_appbars.remove(&hwnd) {
            return false;
        }
        unsafe {
            let mut abd: APPBARDATA = std::mem::zeroed();
            abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
            abd.hWnd = hwnd as HWND;
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
        true
    }

    fn get_monitors(&self) -> Vec<MonitorRect> {
        let mut list: Vec<MonitorRect> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                ptr::null_mut(),
                ptr::null(),
                Some(enum_monitors_cb),
                &mut list as *mut Vec<MonitorRect> as LPARAM,
            );
        }
        if list.is_empty() {
            let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1280);
            let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(720);
            list.push(MonitorRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
                is_primary: true,
            });
        }
        list
    }

    fn get_cursor_pos(&self) -> Option<(i32, i32)> {
        let mut pt = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut pt) } != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }

    fn find_window_by_title(&self, title: &str) -> Option<isize> {
        let wide = to_wide(title);
        let hwnd = unsafe { FindWindowW(ptr::null(), wide.as_ptr()) };
        if hwnd.is_null() {
            None
        } else {
            Some(hwnd as isize)
        }
    }

    fn capture_primary_screen_rgba(&self) -> Option<(u32, u32, Vec<u8>)> {
        unsafe {
            let w = GetSystemMetrics(SM_CXSCREEN);
            let h = GetSystemMetrics(SM_CYSCREEN);
            if w <= 0 || h <= 0 {
                return None;
            }
            let hdc_screen = GetDC(ptr::null_mut());
            if hdc_screen.is_null() {
                return None;
            }
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            if hdc_mem.is_null() {
                ReleaseDC(ptr::null_mut(), hdc_screen);
                return None;
            }
            let hbmp = CreateCompatibleBitmap(hdc_screen, w, h);
            if hbmp.is_null() {
                DeleteDC(hdc_mem);
                ReleaseDC(ptr::null_mut(), hdc_screen);
                return None;
            }
            let old_obj = SelectObject(hdc_mem, hbmp);
            let blt_ok = BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, 0, 0, SRCCOPY | CAPTUREBLT);

            let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [std::mem::zeroed(); 1],
            };
            let lines = if blt_ok != 0 {
                GetDIBits(
                    hdc_mem,
                    hbmp,
                    0,
                    h as u32,
                    pixels.as_mut_ptr().cast::<c_void>(),
                    (&bmi as *const BITMAPINFO).cast_mut(),
                    DIB_RGB_COLORS,
                )
            } else {
                0
            };

            SelectObject(hdc_mem, old_obj);
            DeleteObject(hbmp);
            DeleteDC(hdc_mem);
            ReleaseDC(ptr::null_mut(), hdc_screen);

            if lines == 0 {
                return None;
            }

            // Fast parallel BGRA -> RGBA conversion with opaque alpha
            pixels.par_chunks_exact_mut(4).for_each(|px| {
                px.swap(0, 2);
                px[3] = 255;
            });

            Some((w as u32, h as u32, pixels))
        }
    }
}
