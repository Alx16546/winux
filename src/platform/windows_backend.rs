use crate::config::{get_backup_state_path, TaskbarConfig};
use crate::platform::win32_types::{
    adapt_window_rect_for_workarea, clamp_appbar_rect_after_query, compute_tile_rect,
    corner_preference_code, hex_to_colorref, is_active_shell_overlay_class, is_shell_skip_class,
    is_window_fullscreen_on_monitor, is_winux_window_title, rgba_to_abgr_u32,
    should_apply_floating_dock, AccentPolicy, DesktopShellState, RegistryBackupEntry, WinRect,
    WindowCompositionAttribData, ACCENT_DISABLED, ACCENT_ENABLE_ACRYLICBLURBEHIND,
    ACCENT_ENABLE_BLURBEHIND, ACCENT_ENABLE_GRADIENT, ACCENT_ENABLE_TRANSPARENTGRADIENT,
    DWMNCRP_DISABLED, DWMNCRP_USEWINDOWSTYLE, DWMWCP_DEFAULT, DWMWCP_DONOTROUND,
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_CLOAKED, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE,
    DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE,
    EWX_LOGOFF, GWL_EXSTYLE, LWA_ALPHA, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    SPI_GETWORKAREA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SW_HIDE, SW_MAXIMIZE, SW_RESTORE, SW_SHOW, TASKBAR_REGISTRY_SPEC,
    WCA_ACCENT_POLICY, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};
use crate::platform::{
    AppEntry, HyprlandStyleOptions, MonitorRect, PicomStyleOptions, PlatformBackend, PowerAction,
};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use std::sync::{Mutex, OnceLock};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateRoundRectRgn, DeleteDC, DeleteObject,
    EnumDisplayMonitors, GetDC, GetDIBits, GetMonitorInfoW, InvalidateRect, MonitorFromWindow,
    ReleaseDC, SelectObject, SetWindowRgn, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
    DIB_RGB_COLORS, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Power::SetSuspendState;
use windows_sys::Win32::System::Shutdown::{ExitWindowsEx, LockWorkStation};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::Shell::{
    SHAppBarMessage, ShellExecuteW, ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE,
    ABM_SETPOS, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, EnumWindows, FindWindowExW, FindWindowW, GetClassNameW,
    GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    SetLayeredWindowAttributes, SetWindowPos, ShowWindow, SystemParametersInfoW, GWLP_WNDPROC,
    GWL_STYLE, MONITORINFOF_PRIMARY, SM_CXSCREEN, SM_CYSCREEN, WM_NCCALCSIZE, WM_NCDESTROY,
    WNDPROC, WS_BORDER, WS_CAPTION, WS_DLGFRAME, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME,
    WS_EX_STATICEDGE, WS_EX_WINDOWEDGE, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};
use winreg::enums::{HKEY_CURRENT_USER, REG_DWORD};
use winreg::{RegKey, RegValue};

#[cfg(target_pointer_width = "64")]
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW};
#[cfg(target_pointer_width = "32")]
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongW, SetWindowLongW};

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;
type QueryUserNotificationStateFn = unsafe extern "system" fn(*mut i32) -> i32;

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
        let proc = GetProcAddress(hmod, c"SetWindowCompositionAttribute".as_ptr().cast())?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            SetWindowCompositionAttributeFn,
        >(proc))
    })
}

fn query_user_notification_state_fn() -> Option<QueryUserNotificationStateFn> {
    static FN_PTR: OnceLock<Option<QueryUserNotificationStateFn>> = OnceLock::new();
    *FN_PTR.get_or_init(|| unsafe {
        let shell32_name = to_wide("shell32.dll");
        let hmod = GetModuleHandleW(shell32_name.as_ptr());
        if hmod.is_null() {
            return None;
        }
        let proc = GetProcAddress(hmod, c"SHQueryUserNotificationState".as_ptr().cast())?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            QueryUserNotificationStateFn,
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

fn get_style(hwnd: HWND) -> isize {
    unsafe {
        #[cfg(target_pointer_width = "64")]
        {
            GetWindowLongPtrW(hwnd, GWL_STYLE)
        }
        #[cfg(target_pointer_width = "32")]
        {
            GetWindowLongW(hwnd, GWL_STYLE) as isize
        }
    }
}

fn set_style(hwnd: HWND, style: isize) {
    unsafe {
        #[cfg(target_pointer_width = "64")]
        {
            SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        }
        #[cfg(target_pointer_width = "32")]
        {
            SetWindowLongW(hwnd, GWL_STYLE, style as i32);
        }
    }
}

fn set_wndproc(hwnd: HWND, proc_addr: isize) -> isize {
    unsafe {
        #[cfg(target_pointer_width = "64")]
        {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc_addr)
        }
        #[cfg(target_pointer_width = "32")]
        {
            SetWindowLongW(hwnd, GWLP_WNDPROC, proc_addr as i32) as isize
        }
    }
}

static FRAMELESS_ORIG_WNDPROCS: OnceLock<Mutex<HashMap<isize, isize>>> = OnceLock::new();

fn frameless_wndproc_map() -> &'static Mutex<HashMap<isize, isize>> {
    FRAMELESS_ORIG_WNDPROCS.get_or_init(|| Mutex::new(HashMap::new()))
}

unsafe extern "system" fn frameless_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Returning 0 for WM_NCCALCSIZE removes winit's 1px top/bottom undecorated-shadow strip.
    if msg == WM_NCCALCSIZE && wparam != 0 {
        return 0;
    }
    let key = hwnd as isize;
    let orig = {
        let Ok(mut map) = frameless_wndproc_map().lock() else {
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        };
        if msg == WM_NCDESTROY {
            map.remove(&key).unwrap_or(0)
        } else {
            map.get(&key).copied().unwrap_or(0)
        }
    };
    if orig != 0 {
        let proc_fn: WNDPROC = unsafe { std::mem::transmute::<isize, WNDPROC>(orig) };
        unsafe { CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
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

fn window_visible_rect(hwnd: HWND) -> Option<(RECT, RECT)> {
    let mut outer = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetWindowRect(hwnd, &mut outer) } == 0 {
        return None;
    }
    let mut extended = outer;
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut extended as *mut RECT).cast::<c_void>(),
            std::mem::size_of::<RECT>() as u32,
        )
    };
    if hr != 0 {
        extended = outer;
    }
    Some((outer, extended))
}

fn is_system_menu_or_flyout_active() -> bool {
    unsafe {
        // Active classic Win32 context menu (#32768).
        let menu_cls = to_wide("#32768");
        let menu_hwnd = FindWindowW(menu_cls.as_ptr(), ptr::null());
        if !menu_hwnd.is_null() && IsWindowVisible(menu_hwnd) != 0 {
            return true;
        }
        // Windows 10/11 hidden tray icons overflow flyout.
        for cls_name in [
            "NotifyIconOverflowWindow",
            "TopLevelWindowForOverflowXamlIsland",
        ] {
            let wide = to_wide(cls_name);
            let h = FindWindowW(wide.as_ptr(), ptr::null());
            if !h.is_null() && IsWindowVisible(h) != 0 {
                return true;
            }
        }
        let fg = GetForegroundWindow();
        if !fg.is_null() {
            let cls = window_class(fg);
            if is_active_shell_overlay_class(&cls) {
                return true;
            }
        }
    }
    false
}

fn is_window_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    hr == 0 && cloaked != 0
}

fn is_desktop_shell_window(hwnd: HWND) -> bool {
    let cls = window_class(hwnd);
    if cls != "Progman" && cls != "WorkerW" {
        return false;
    }
    let def_view = to_wide("SHELLDLL_DefView");
    let child = unsafe { FindWindowExW(hwnd, ptr::null_mut(), def_view.as_ptr(), ptr::null()) };
    !child.is_null()
}

fn primary_monitor_info() -> Option<(HMONITOR, MONITORINFO)> {
    let mut primary_info: Option<(HMONITOR, MONITORINFO)> = None;
    unsafe extern "system" fn find_primary_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let slot = unsafe { &mut *(lparam as *mut Option<(HMONITOR, MONITORINFO)>) };
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if unsafe { GetMonitorInfoW(hmon, &mut info) } != 0
            && (info.dwFlags & MONITORINFOF_PRIMARY) != 0
        {
            *slot = Some((hmon, info));
            return 0;
        }
        1
    }
    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(find_primary_cb),
            &mut primary_info as *mut Option<(HMONITOR, MONITORINFO)> as LPARAM,
        );
    }
    primary_info
}

fn is_candidate_window(hwnd: HWND, own_pid: u32) -> bool {
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return false;
        }
        if is_window_cloaked(hwnd) {
            return false;
        }
        if window_pid(hwnd) == own_pid {
            return false;
        }
        let ex = get_exstyle(hwnd);
        if (ex & WS_EX_TOOLWINDOW) != 0 && (ex & WS_EX_APPWINDOW) == 0 {
            return false;
        }
        let cls = window_class(hwnd);
        if is_shell_skip_class(&cls) {
            return false;
        }
        let title = window_title(hwnd);
        if title.is_empty() || is_winux_window_title(&title) {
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
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w <= 4 || h <= 4 {
            return false;
        }
        let (mon_w, mon_h) = {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if !hmon.is_null() && GetMonitorInfoW(hmon, &mut info) != 0 {
                (
                    info.rcMonitor.right - info.rcMonitor.left,
                    info.rcMonitor.bottom - info.rcMonitor.top,
                )
            } else {
                (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
            }
        };
        if mon_w > 0 && mon_h > 0 && w >= mon_w && h >= mon_h && IsZoomed(hwnd) == 0 {
            return false; // Skip borderless fullscreen apps/games on this monitor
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
    applied_borders: HashMap<isize, (u32, u32, u32)>,
    applied_opacity: HashMap<isize, u8>,
    picom_added_layered: HashSet<isize>,
    adapted_maximized: HashMap<isize, (u8, i32)>,
    hidden_taskbars: HashSet<isize>,
    last_autohide: HashMap<isize, bool>,
    last_accent_policy: HashMap<isize, AccentPolicy>,
    last_dock_state: HashMap<isize, (i32, i32, i32, i32, i32)>,
    dock_dwm_applied: HashSet<isize>,
    docked_children: HashMap<isize, Vec<isize>>,
    registered_appbars: HashSet<isize>,
    frameless_dwm_applied: HashSet<isize>,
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

    fn restore_single_border(hwnd: isize) {
        let default_color = DWMWA_COLOR_DEFAULT;
        let default_corner = 0u32;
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
                DwmSetWindowAttribute(
                    hwnd as HWND,
                    DWMWA_CAPTION_COLOR,
                    (&default_color as *const u32).cast::<c_void>(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }

    fn restore_borders_locked(&self, state: &mut BackendState) {
        for hwnd in state.applied_borders.keys().copied().collect::<Vec<_>>() {
            Self::restore_single_border(hwnd);
        }
        state.applied_borders.clear();
    }

    fn restore_single_opacity(hwnd: isize, remove_layered: bool) {
        unsafe {
            if IsWindow(hwnd as HWND) != 0 {
                SetLayeredWindowAttributes(hwnd as HWND, 0, 255, LWA_ALPHA);
                if remove_layered {
                    let ex = get_exstyle(hwnd as HWND);
                    if (ex & WS_EX_LAYERED) != 0 {
                        set_exstyle(hwnd as HWND, ex & !WS_EX_LAYERED);
                        SetWindowPos(
                            hwnd as HWND,
                            ptr::null_mut(),
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE
                                | SWP_NOSIZE
                                | SWP_NOZORDER
                                | SWP_NOACTIVATE
                                | SWP_FRAMECHANGED,
                        );
                    }
                }
            }
        }
    }

    fn restore_opacity_locked(&self, state: &mut BackendState) {
        for hwnd in state.applied_opacity.keys().copied().collect::<Vec<_>>() {
            let remove_layered = state.picom_added_layered.remove(&hwnd);
            Self::restore_single_opacity(hwnd, remove_layered);
        }
        state.applied_opacity.clear();
        for hwnd in state.picom_added_layered.drain().collect::<Vec<_>>() {
            Self::restore_single_opacity(hwnd, true);
        }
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
        if is_system_menu_or_flyout_active() {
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
                    gradient_color: rgba_to_abgr_u32(&config.color, 255).unwrap_or(0xFF1B_1111),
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
        self.apply_hyprland_style(&HyprlandStyleOptions {
            enabled,
            active_color,
            inactive_color,
            corners,
            hide_inactive_border: false,
            exclude_maximized: false,
            titlebar_enabled: false,
            titlebar_color: "#101420",
        });
    }

    fn apply_hyprland_style(&self, opts: &HyprlandStyleOptions<'_>) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if !opts.enabled {
            if !state.applied_borders.is_empty() {
                self.restore_borders_locked(&mut state);
            }
            return;
        }
        if is_system_menu_or_flyout_active() {
            return;
        }
        let fg = unsafe { GetForegroundWindow() } as isize;
        let active_ref = hex_to_colorref(opts.active_color).unwrap_or(0x00FF_5C7C);
        let inactive_ref = if opts.hide_inactive_border {
            DWMWA_COLOR_NONE
        } else {
            hex_to_colorref(opts.inactive_color).unwrap_or(0x0045_2F2A)
        };
        let corner_pref = corner_preference_code(opts.corners);
        let caption_ref = if opts.titlebar_enabled {
            hex_to_colorref(opts.titlebar_color).unwrap_or(0x0020_1410)
        } else {
            DWMWA_COLOR_DEFAULT
        };

        state
            .applied_borders
            .retain(|&h, _| unsafe { IsWindow(h as HWND) != 0 });

        for hwnd in enumerate_candidate_windows(self.own_pid) {
            if opts.exclude_maximized && unsafe { IsZoomed(hwnd as HWND) != 0 } {
                if state.applied_borders.remove(&hwnd).is_some() {
                    Self::restore_single_border(hwnd);
                }
                continue;
            }
            let color = if hwnd == fg { active_ref } else { inactive_ref };
            let target = (color, corner_pref, caption_ref);
            let prev = state.applied_borders.get(&hwnd).copied();
            if prev == Some(target) {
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
                if opts.titlebar_enabled || prev.is_some_and(|p| p.2 != DWMWA_COLOR_DEFAULT) {
                    DwmSetWindowAttribute(
                        hwnd as HWND,
                        DWMWA_CAPTION_COLOR,
                        (&caption_ref as *const u32).cast::<c_void>(),
                        std::mem::size_of::<u32>() as u32,
                    );
                }
            }
            state.applied_borders.insert(hwnd, target);
        }
    }

    fn apply_picom_opacity(&self, enabled: bool, inactive_opacity_percent: i32) {
        self.apply_picom_style(&PicomStyleOptions {
            enabled,
            inactive_opacity_percent,
            active_opacity_percent: 100,
            exclude_maximized: true,
        });
    }

    fn apply_picom_style(&self, opts: &PicomStyleOptions) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if !opts.enabled {
            if !state.applied_opacity.is_empty() || !state.picom_added_layered.is_empty() {
                self.restore_opacity_locked(&mut state);
            }
            return;
        }
        if is_system_menu_or_flyout_active() {
            return;
        }
        let fg = unsafe { GetForegroundWindow() } as isize;
        let inactive_alpha = ((255.0
            * (opts.inactive_opacity_percent.clamp(70, 100) as f32 / 100.0))
            as u8)
            .max(178);
        let active_alpha = ((255.0 * (opts.active_opacity_percent.clamp(85, 100) as f32 / 100.0))
            as u8)
            .max(216);

        state
            .applied_opacity
            .retain(|&h, _| unsafe { IsWindow(h as HWND) != 0 });
        state
            .picom_added_layered
            .retain(|&h| unsafe { IsWindow(h as HWND) != 0 });

        for hwnd in enumerate_candidate_windows(self.own_pid) {
            if opts.exclude_maximized && unsafe { IsZoomed(hwnd as HWND) != 0 } {
                if state.applied_opacity.remove(&hwnd).is_some() {
                    let remove_layered = state.picom_added_layered.remove(&hwnd);
                    Self::restore_single_opacity(hwnd, remove_layered);
                }
                continue;
            }
            let alpha = if hwnd == fg {
                active_alpha
            } else {
                inactive_alpha
            };
            if state.applied_opacity.get(&hwnd) == Some(&alpha) {
                continue;
            }
            let ex = get_exstyle(hwnd as HWND);
            if (ex & WS_EX_LAYERED) == 0 {
                set_exstyle(hwnd as HWND, ex | WS_EX_LAYERED);
                state.picom_added_layered.insert(hwnd);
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
        self.tile_foreground_window_ex(direction, gap, gap, "top", top_bar_height)
    }

    fn tile_foreground_window_ex(
        &self,
        direction: &str,
        inner_gap: i32,
        outer_gap: i32,
        bar_edge: &str,
        bar_inset: i32,
    ) -> bool {
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_null() || !is_candidate_window(fg, self.own_pid) {
            return false;
        }
        let work_rc = unsafe {
            let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if !hmon.is_null() && GetMonitorInfoW(hmon, &mut info) != 0 {
                info.rcWork
            } else {
                let mut fallback = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    (&mut fallback as *mut RECT).cast::<c_void>(),
                    0,
                ) == 0
                {
                    return false;
                }
                fallback
            }
        };
        let Some(target) = compute_tile_rect(
            WinRect {
                left: work_rc.left,
                top: work_rc.top,
                right: work_rc.right,
                bottom: work_rc.bottom,
            },
            direction,
            inner_gap,
            outer_gap,
            bar_edge,
            bar_inset,
        ) else {
            return false;
        };
        unsafe {
            if IsZoomed(fg) != 0 {
                ShowWindow(fg, SW_RESTORE);
            }
            SetWindowPos(
                fg,
                ptr::null_mut(),
                target.left,
                target.top,
                target.right - target.left,
                target.bottom - target.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            ) != 0
        }
    }

    fn adapt_windows_to_workarea(&self, edge: &str, reserved_px: i32) {
        if reserved_px <= 0 {
            return;
        }
        if is_system_menu_or_flyout_active() {
            return;
        }
        // Avoid fighting the user while dragging/resizing with the left mouse button.
        if unsafe { GetAsyncKeyState(0x01) } < 0 {
            return;
        }

        let mut primary_info: Option<(HMONITOR, MONITORINFO)> = None;
        unsafe extern "system" fn find_primary_cb(
            hmon: HMONITOR,
            _hdc: HDC,
            _rect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            let slot = unsafe { &mut *(lparam as *mut Option<(HMONITOR, MONITORINFO)>) };
            let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if unsafe { GetMonitorInfoW(hmon, &mut info) } != 0
                && (info.dwFlags & MONITORINFOF_PRIMARY) != 0
            {
                *slot = Some((hmon, info));
                return 0;
            }
            1
        }
        unsafe {
            EnumDisplayMonitors(
                ptr::null_mut(),
                ptr::null(),
                Some(find_primary_cb),
                &mut primary_info as *mut Option<(HMONITOR, MONITORINFO)> as LPARAM,
            );
        }
        let Some((primary_hmon, info)) = primary_info else {
            return;
        };
        let work = WinRect {
            left: info.rcWork.left,
            top: if edge != "bottom" {
                info.rcWork.top.max(info.rcMonitor.top + reserved_px)
            } else {
                info.rcWork.top
            },
            right: info.rcWork.right,
            bottom: if edge == "bottom" {
                info.rcWork
                    .bottom
                    .min(info.rcMonitor.bottom - reserved_px)
            } else {
                info.rcWork.bottom
            },
        };
        let edge_code = if edge == "bottom" { 1u8 } else { 0u8 };

        let Ok(mut state) = self.state.lock() else {
            return;
        };
        state
            .adapted_maximized
            .retain(|&h, _| unsafe { IsWindow(h as HWND) != 0 });

        for hwnd in enumerate_candidate_windows(self.own_pid) {
            let hwnd_ptr = hwnd as HWND;
            let hmon = unsafe { MonitorFromWindow(hwnd_ptr, MONITOR_DEFAULTTONEAREST) };
            if hmon != primary_hmon {
                continue;
            }
            let Some((outer, ext)) = window_visible_rect(hwnd_ptr) else {
                continue;
            };
            let pad_l = (ext.left - outer.left).max(0);
            let pad_t = (ext.top - outer.top).max(0);
            let pad_r = (outer.right - ext.right).max(0);
            let pad_b = (outer.bottom - ext.bottom).max(0);
            let vis = WinRect {
                left: ext.left,
                top: ext.top,
                right: ext.right,
                bottom: ext.bottom,
            };

            if unsafe { IsZoomed(hwnd_ptr) != 0 } {
                let overlaps = if edge == "bottom" {
                    vis.bottom > work.bottom + 2
                } else {
                    vis.top < work.top - 2
                };
                if overlaps {
                    let key = (edge_code, reserved_px);
                    if state.adapted_maximized.get(&hwnd) == Some(&key) {
                        continue;
                    }
                    state.adapted_maximized.insert(hwnd, key);
                    unsafe {
                        ShowWindow(hwnd_ptr, SW_RESTORE);
                        ShowWindow(hwnd_ptr, SW_MAXIMIZE);
                    }
                    if let Some((outer2, ext2)) = window_visible_rect(hwnd_ptr) {
                        let still_overlaps = if edge == "bottom" {
                            ext2.bottom > work.bottom + 2
                        } else {
                            ext2.top < work.top - 2
                        };
                        if still_overlaps {
                            let pl = (ext2.left - outer2.left).max(0);
                            let pt = (ext2.top - outer2.top).max(0);
                            let pr = (outer2.right - ext2.right).max(0);
                            let pb = (outer2.bottom - ext2.bottom).max(0);
                            unsafe {
                                SetWindowPos(
                                    hwnd_ptr,
                                    ptr::null_mut(),
                                    work.left - pl,
                                    work.top - pt,
                                    (work.right - work.left) + pl + pr,
                                    (work.bottom - work.top) + pt + pb,
                                    SWP_NOZORDER | SWP_NOACTIVATE,
                                );
                            }
                        }
                    }
                }
            } else {
                state.adapted_maximized.remove(&hwnd);
                if let Some(target) = adapt_window_rect_for_workarea(vis, work, edge, 240, 160) {
                    unsafe {
                        SetWindowPos(
                            hwnd_ptr,
                            ptr::null_mut(),
                            target.left - pad_l,
                            target.top - pad_t,
                            (target.right - target.left) + pad_l + pad_r,
                            (target.bottom - target.top) + pad_t + pad_b,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
            }
        }
    }

    fn is_window_valid(&self, hwnd: isize) -> bool {
        hwnd != 0 && unsafe { IsWindow(hwnd as HWND) != 0 }
    }

    fn execute_power_action(&self, action: PowerAction) -> bool {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        match action {
            PowerAction::Preview => true,
            PowerAction::Shutdown => Command::new("shutdown")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["/s", "/t", "0"])
                .spawn()
                .is_ok(),
            PowerAction::Restart => Command::new("shutdown")
                .creation_flags(CREATE_NO_WINDOW)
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
            let ok = key.set_value("Winux", &command).is_ok();
            // Clear any stale disabled override set by Task Manager Startup tab.
            let approved_subkey =
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
            if let Ok(approved) =
                hkcu.open_subkey_with_flags(approved_subkey, winreg::enums::KEY_SET_VALUE)
            {
                let _ = approved.delete_value("Winux");
            }
            ok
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
        apps.sort_by_key(|a| a.name.to_ascii_lowercase());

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
        self.register_appbar_ex(hwnd, edge, height).is_some()
    }

    fn register_appbar_ex(&self, hwnd: isize, edge: &str, height: i32) -> Option<WinRect> {
        if hwnd == 0 {
            return None;
        }
        let primary = self
            .get_monitors()
            .into_iter()
            .find(|m| m.is_primary)
            .unwrap_or_else(|| unsafe {
                MonitorRect {
                    x: 0,
                    y: 0,
                    width: GetSystemMetrics(SM_CXSCREEN).max(640),
                    height: GetSystemMetrics(SM_CYSCREEN).max(360),
                    is_primary: true,
                }
            });
        let Ok(mut state) = self.state.lock() else {
            return None;
        };
        let safe_h = height.max(1);
        let clamped = unsafe {
            let mut abd: APPBARDATA = std::mem::zeroed();
            abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
            abd.hWnd = hwnd as HWND;
            if state.registered_appbars.insert(hwnd) {
                SHAppBarMessage(ABM_NEW, &mut abd);
            }
            abd.uEdge = if edge == "bottom" { ABE_BOTTOM } else { ABE_TOP };
            abd.rc.left = primary.x;
            abd.rc.right = primary.x + primary.width;
            if edge == "bottom" {
                abd.rc.top = (primary.y + primary.height - safe_h).max(primary.y);
                abd.rc.bottom = primary.y + primary.height;
            } else {
                abd.rc.top = primary.y;
                abd.rc.bottom = primary.y + safe_h;
            }
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            let clamped = clamp_appbar_rect_after_query(
                WinRect {
                    left: abd.rc.left,
                    top: abd.rc.top,
                    right: abd.rc.right,
                    bottom: abd.rc.bottom,
                },
                edge,
                safe_h,
            );
            abd.rc.left = clamped.left;
            abd.rc.top = clamped.top;
            abd.rc.right = clamped.right;
            abd.rc.bottom = clamped.bottom;
            SHAppBarMessage(ABM_SETPOS, &mut abd);
            clamped
        };
        state.adapted_maximized.clear();
        Some(clamped)
    }

    fn pin_window_rect(&self, hwnd: isize, rect: WinRect) -> bool {
        if hwnd == 0 || unsafe { IsWindow(hwnd as HWND) == 0 } {
            return false;
        }
        if is_system_menu_or_flyout_active() {
            return true;
        }
        let h = hwnd as HWND;
        let mut cur = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let is_topmost = (get_exstyle(h) & WS_EX_TOPMOST) != 0;
        let is_visible = unsafe { IsWindowVisible(h) != 0 };
        if is_topmost
            && is_visible
            && unsafe { GetWindowRect(h, &mut cur) } != 0
            && (cur.left - rect.left).abs() <= 1
            && (cur.top - rect.top).abs() <= 1
            && (cur.right - rect.right).abs() <= 1
            && (cur.bottom - rect.bottom).abs() <= 1
        {
            return true;
        }
        unsafe {
            SetWindowPos(
                h,
                (-1isize) as HWND, // HWND_TOPMOST
                rect.left,
                rect.top,
                (rect.right - rect.left).max(1),
                (rect.bottom - rect.top).max(1),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) != 0
        }
    }

    fn unregister_appbar(&self, hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        state.adapted_maximized.clear();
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

    fn find_own_window_by_title(&self, title: &str) -> Option<isize> {
        struct FindOwnCtx<'a> {
            own_pid: u32,
            title: &'a str,
            found: Option<isize>,
        }
        unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = unsafe { &mut *(lparam as *mut FindOwnCtx<'_>) };
            if window_pid(hwnd) == ctx.own_pid && window_title(hwnd) == ctx.title {
                ctx.found = Some(hwnd as isize);
                return 0;
            }
            1
        }
        let mut ctx = FindOwnCtx {
            own_pid: self.own_pid,
            title,
            found: None,
        };
        unsafe {
            EnumWindows(Some(cb), &mut ctx as *mut FindOwnCtx<'_> as LPARAM);
        }
        ctx.found
    }

    fn strip_frameless_window_chrome(&self, hwnd: isize) -> bool {
        if hwnd == 0 || unsafe { IsWindow(hwnd as HWND) == 0 } {
            return false;
        }
        let h = hwnd as HWND;
        const STRIP_STYLE: u32 = WS_CAPTION | WS_BORDER | WS_THICKFRAME | WS_DLGFRAME | WS_SYSMENU;
        const STRIP_EXSTYLE: u32 =
            WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME | WS_EX_STATICEDGE;

        let mut changed = false;

        let cur_style = get_style(h) as u32;
        if (cur_style & STRIP_STYLE) != 0 || (cur_style & WS_POPUP) == 0 {
            let next_style = (cur_style & !STRIP_STYLE) | WS_POPUP;
            set_style(h, next_style as i32 as isize);
            changed = true;
        }

        let cur_ex = get_exstyle(h) as u32;
        let tool_bit = WS_EX_TOOLWINDOW as u32;
        if (cur_ex & STRIP_EXSTYLE) != 0 || (cur_ex & tool_bit) == 0 {
            let next_ex = (cur_ex & !STRIP_EXSTYLE) | tool_bit;
            set_exstyle(h, next_ex as i32 as isize);
            changed = true;
        }

        let proc_addr = frameless_wndproc as *const () as isize;
        if let Ok(mut map) = frameless_wndproc_map().lock() {
            map.retain(|&k, _| unsafe { IsWindow(k as HWND) != 0 });
            if let std::collections::hash_map::Entry::Vacant(e) = map.entry(hwnd) {
                let prev = set_wndproc(h, proc_addr);
                if prev != 0 && prev != proc_addr {
                    e.insert(prev);
                    changed = true;
                }
            }
        }

        if let Ok(mut state) = self.state.lock() {
            state
                .frameless_dwm_applied
                .retain(|&k| unsafe { IsWindow(k as HWND) != 0 });
            if state.frameless_dwm_applied.insert(hwnd) {
                Self::set_dock_dwm_attributes(hwnd, true);
                changed = true;
            }
        }

        if changed {
            unsafe {
                SetWindowPos(
                    h,
                    ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
        }
        true
    }

    fn query_desktop_shell_state(&self) -> DesktopShellState {
        let Some((primary_hmon, primary_info)) = primary_monitor_info() else {
            return DesktopShellState::default();
        };
        let primary_rect = WinRect {
            left: primary_info.rcMonitor.left,
            top: primary_info.rcMonitor.top,
            right: primary_info.rcMonitor.right,
            bottom: primary_info.rcMonitor.bottom,
        };

        let mut has_fullscreen_app = false;

        // 1. Check foreground window first (including borderless fullscreen games with empty titles).
        let fg = unsafe { GetForegroundWindow() };
        if !fg.is_null()
            && unsafe { IsWindowVisible(fg) != 0 && IsIconic(fg) == 0 }
            && !is_window_cloaked(fg)
            && window_pid(fg) != self.own_pid
        {
            let cls = window_class(fg);
            let title = window_title(fg);
            if !is_shell_skip_class(&cls) && !is_winux_window_title(&title) {
                let hmon = unsafe { MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST) };
                if hmon == primary_hmon {
                    if let Some((_outer, ext)) = window_visible_rect(fg) {
                        let vis = WinRect {
                            left: ext.left,
                            top: ext.top,
                            right: ext.right,
                            bottom: ext.bottom,
                        };
                        let zoomed = unsafe { IsZoomed(fg) != 0 };
                        let has_caption = (get_style(fg) as u32 & WS_CAPTION) == WS_CAPTION;
                        if is_window_fullscreen_on_monitor(vis, primary_rect, zoomed, has_caption) {
                            has_fullscreen_app = true;
                        }
                    }
                    if !has_fullscreen_app
                        && let Some(query_fn) = query_user_notification_state_fn()
                    {
                        let mut quns = 0i32;
                        let hr = unsafe { query_fn(&mut quns) };
                        if hr == 0
                            && (quns == QUNS_RUNNING_D3D_FULL_SCREEN
                                || quns == QUNS_PRESENTATION_MODE)
                        {
                            has_fullscreen_app = true;
                        }
                    }
                }
            }
        }

        if has_fullscreen_app {
            return DesktopShellState {
                is_desktop_empty: false,
                has_fullscreen_app: true,
            };
        }

        // 2. Walk Z-order from top to bottom until the desktop shell container (handles Win+D).
        struct ShellScanCtx {
            own_pid: u32,
            primary_hmon: HMONITOR,
            primary_rect: WinRect,
            has_visible_user_window: bool,
            has_fullscreen_app: bool,
        }

        unsafe extern "system" fn scan_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = unsafe { &mut *(lparam as *mut ShellScanCtx) };
            if hwnd.is_null() || unsafe { IsWindowVisible(hwnd) == 0 } {
                return 1;
            }
            if is_desktop_shell_window(hwnd) {
                // Everything below the desktop container in Z-order is covered by the desktop (Win+D).
                return 0;
            }
            if unsafe { IsIconic(hwnd) != 0 } || is_window_cloaked(hwnd) {
                return 1;
            }
            if window_pid(hwnd) == ctx.own_pid {
                return 1;
            }
            let ex = get_exstyle(hwnd);
            if (ex & WS_EX_TOOLWINDOW) != 0 && (ex & WS_EX_APPWINDOW) == 0 {
                return 1;
            }
            let cls = window_class(hwnd);
            if is_shell_skip_class(&cls) {
                return 1;
            }
            let title = window_title(hwnd);
            if title.is_empty() || is_winux_window_title(&title) {
                return 1;
            }
            let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
            if hmon != ctx.primary_hmon {
                return 1;
            }
            let Some((_outer, ext)) = window_visible_rect(hwnd) else {
                return 1;
            };
            let w = ext.right - ext.left;
            let h = ext.bottom - ext.top;
            if w <= 4 || h <= 4 {
                return 1;
            }
            let intersects = ext.right > ctx.primary_rect.left
                && ext.left < ctx.primary_rect.right
                && ext.bottom > ctx.primary_rect.top
                && ext.top < ctx.primary_rect.bottom;
            if !intersects {
                return 1;
            }
            let vis = WinRect {
                left: ext.left,
                top: ext.top,
                right: ext.right,
                bottom: ext.bottom,
            };
            let zoomed = unsafe { IsZoomed(hwnd) != 0 };
            let has_caption = (get_style(hwnd) as u32 & WS_CAPTION) == WS_CAPTION;
            if is_window_fullscreen_on_monitor(vis, ctx.primary_rect, zoomed, has_caption) {
                ctx.has_fullscreen_app = true;
                ctx.has_visible_user_window = true;
                return 0;
            }
            ctx.has_visible_user_window = true;
            1
        }

        let mut scan = ShellScanCtx {
            own_pid: self.own_pid,
            primary_hmon,
            primary_rect,
            has_visible_user_window: false,
            has_fullscreen_app,
        };
        unsafe {
            EnumWindows(Some(scan_cb), &mut scan as *mut ShellScanCtx as LPARAM);
        }

        let fs = scan.has_fullscreen_app;
        DesktopShellState {
            is_desktop_empty: !fs && !scan.has_visible_user_window,
            has_fullscreen_app: fs,
        }
    }

    fn set_window_visible(&self, hwnd: isize, visible: bool) -> bool {
        if hwnd == 0 || unsafe { IsWindow(hwnd as HWND) == 0 } {
            return false;
        }
        let h = hwnd as HWND;
        let currently_visible = unsafe { IsWindowVisible(h) != 0 };
        if visible {
            if !currently_visible || (get_exstyle(h) & WS_EX_TOPMOST) == 0 {
                unsafe {
                    SetWindowPos(
                        h,
                        (-1isize) as HWND, // HWND_TOPMOST
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }
        } else if currently_visible {
            unsafe {
                ShowWindow(h, SW_HIDE);
            }
        }
        true
    }

    fn ensure_window_topmost(&self, hwnd: isize) -> bool {
        if hwnd == 0 || unsafe { IsWindow(hwnd as HWND) == 0 } {
            return false;
        }
        if is_system_menu_or_flyout_active() {
            return true;
        }
        let h = hwnd as HWND;
        let is_topmost = (get_exstyle(h) & WS_EX_TOPMOST) != 0;
        let is_visible = unsafe { IsWindowVisible(h) != 0 };
        if is_topmost && is_visible {
            return true;
        }
        unsafe {
            SetWindowPos(
                h,
                (-1isize) as HWND, // HWND_TOPMOST
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) != 0
        }
    }

    fn raise_window_non_activating(&self, hwnd: isize) -> bool {
        if hwnd == 0 || unsafe { IsWindow(hwnd as HWND) == 0 } {
            return false;
        }
        if is_system_menu_or_flyout_active() {
            return true;
        }
        let h = hwnd as HWND;
        unsafe {
            SetWindowPos(
                h,
                ptr::null_mut(), // HWND_TOP (non-topmost: stays above WorkerW/desktop, below real TopMost overlays)
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) != 0
        }
    }

    fn is_window_minimized(&self, hwnd: isize) -> bool {
        hwnd != 0 && unsafe { IsWindow(hwnd as HWND) != 0 && IsIconic(hwnd as HWND) != 0 }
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
