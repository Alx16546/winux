use crate::config::{parse_hex_rgb, TopBarConfig};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;

// Window composition constants (undocumented Win10/11 API used by TranslucentTB, etc.)
pub const WCA_ACCENT_POLICY: i32 = 19;

pub const ACCENT_DISABLED: i32 = 0;
pub const ACCENT_ENABLE_GRADIENT: i32 = 1;
pub const ACCENT_ENABLE_TRANSPARENTGRADIENT: i32 = 2;
pub const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
pub const ACCENT_ENABLE_ACRYLICBLURBEHIND: i32 = 4;

// DWM window attributes (Windows 10/11)
pub const DWMWA_NCRENDERING_POLICY: u32 = 2;
pub const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
pub const DWMWA_CLOAKED: u32 = 14;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWA_BORDER_COLOR: u32 = 34;
pub const DWMWA_CAPTION_COLOR: u32 = 35;
pub const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
pub const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;

pub const DWMNCRP_USEWINDOWSTYLE: u32 = 0;
pub const DWMNCRP_DISABLED: u32 = 1;

pub const DWMWCP_DEFAULT: u32 = 0;
pub const DWMWCP_DONOTROUND: u32 = 1;
pub const DWMWCP_ROUND: u32 = 2;
pub const DWMWCP_ROUNDSMALL: u32 = 3;

// AppBar constants
pub const ABM_NEW: u32 = 0;
pub const ABM_REMOVE: u32 = 1;
pub const ABM_QUERYPOS: u32 = 2;
pub const ABM_SETPOS: u32 = 3;
pub const ABM_SETSTATE: u32 = 0x0000_000A;

pub const ABE_TOP: u32 = 1;
pub const ABE_BOTTOM: u32 = 3;

pub const ABS_AUTOHIDE: isize = 0x0000_0001;
pub const ABS_ALWAYSONTOP: isize = 0x0000_0002;

// Window styles and flags
pub const GWL_EXSTYLE: i32 = -20;
pub const WS_EX_TOPMOST: isize = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
pub const WS_EX_APPWINDOW: isize = 0x0004_0000;
pub const WS_EX_LAYERED: isize = 0x0008_0000;
pub const LWA_ALPHA: u32 = 0x0000_0002;

pub const SW_HIDE: i32 = 0;
pub const SW_MAXIMIZE: i32 = 3;
pub const SW_SHOW: i32 = 5;
pub const SW_RESTORE: i32 = 9;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;
pub const SWP_SHOWWINDOW: u32 = 0x0040;
pub const SWP_HIDEWINDOW: u32 = 0x0080;

pub const QUNS_RUNNING_D3D_FULL_SCREEN: i32 = 3;
pub const QUNS_PRESENTATION_MODE: i32 = 4;

/// Snapshot of desktop window state on the primary monitor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DesktopShellState {
    /// True when no visible non-minimized user windows sit above the desktop on the primary monitor.
    pub is_desktop_empty: bool,
    /// True when a fullscreen game, video, or F11 application covers the primary monitor.
    pub has_fullscreen_app: bool,
}

pub const SPI_GETWORKAREA: u32 = 0x0030;
pub const EWX_LOGOFF: u32 = 0x0000_0000;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AccentPolicy {
    pub accent_state: i32,
    pub accent_flags: i32,
    pub gradient_color: u32,
    pub animation_id: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct WindowCompositionAttribData {
    pub attribute: i32,
    pub data: *mut c_void,
    pub size_of_data: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WinRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AppBarData {
    pub cb_size: u32,
    pub hwnd: *mut c_void,
    pub callback_message: u32,
    pub edge: u32,
    pub rc: WinRect,
    pub lparam: isize,
}

impl Default for AppBarData {
    fn default() -> Self {
        Self {
            cb_size: std::mem::size_of::<Self>() as u32,
            hwnd: std::ptr::null_mut(),
            callback_message: 0,
            edge: 0,
            rc: WinRect::default(),
            lparam: 0,
        }
    }
}

pub fn corner_preference_code(corners: &str) -> u32 {
    match corners {
        "square" => DWMWCP_DONOTROUND,
        "round" => DWMWCP_ROUND,
        "round_small" => DWMWCP_ROUNDSMALL,
        _ => DWMWCP_DEFAULT,
    }
}

/// Window classes belonging to the Windows shell, desktop, taskbar, tray menus, or XAML flyouts
/// that must never be touched by border/opacity/tiling/workarea enforcement.
pub fn is_shell_skip_class(cls: &str) -> bool {
    matches!(
        cls,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "DV2ControlHost"
            | "TopLevelWindowForOverflowXamlIsland"
            | "NotifyIconOverflowWindow"
            | "XamlExplorerHostIslandWindow_WASDK"
            | "Xaml_WindowedPopupClass"
            | "MultitaskingViewFrame"
            | "#32768"
            | "tray_icon_app"
            | "Shell_InputSwitchTopLevelWindow"
            | "TaskListThumbnailWnd"
            | "ForegroundStaging"
            | "ApplicationManager_DesktopShellWindow"
            | "PopupHost"
            | "MenuSite"
    )
}

/// Window classes representing an active Win32 popup menu or Windows shell/tray flyout.
/// Background enforcement pauses while any of these is active to prevent closing tray menus.
pub fn is_active_shell_overlay_class(cls: &str) -> bool {
    matches!(
        cls,
        "#32768"
            | "tray_icon_app"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "XamlExplorerHostIslandWindow_WASDK"
            | "Xaml_WindowedPopupClass"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "ApplicationManager_DesktopShellWindow"
            | "Shell_InputSwitchTopLevelWindow"
            | "PopupHost"
            | "MenuSite"
    )
}

/// Returns true for any window title owned by Winux (bars, HUD, widgets, launcher, overlays)
/// so window-management passes never push or restyle Winux windows even across processes.
pub fn is_winux_window_title(title: &str) -> bool {
    matches!(
        title,
        "Winux Top Bar"
            | "Winux Desktop Clock"
            | "WinuxFetch HUD"
            | "Winux Rofi"
            | "Winux Power Menu"
            | "Winux Shutdown FX"
    ) || title.starts_with("Winux Widget:")
        || title.starts_with("Winux alpha ")
}

/// Returns true when a visible user window covers the full monitor bounds as a true fullscreen
/// app (exclusive/borderless game, video player, or F11 browser) rather than a normal maximized
/// desktop window with a caption bar.
pub fn is_window_fullscreen_on_monitor(
    vis_rect: WinRect,
    monitor_rect: WinRect,
    is_zoomed: bool,
    has_caption: bool,
) -> bool {
    let mon_w = monitor_rect.right - monitor_rect.left;
    let mon_h = monitor_rect.bottom - monitor_rect.top;
    if mon_w <= 0 || mon_h <= 0 {
        return false;
    }
    let covers_monitor = vis_rect.left <= monitor_rect.left + 2
        && vis_rect.top <= monitor_rect.top + 2
        && vis_rect.right >= monitor_rect.right - 2
        && vis_rect.bottom >= monitor_rect.bottom - 2;
    covers_monitor && (!is_zoomed || !has_caption)
}


/// Returns true only when the taskbar should be clipped as a rounded floating dock.
/// Expands cleanly back to full width when `dynamic_on_maximize && has_maximized_window`.
pub fn should_apply_floating_dock(
    config: &crate::config::TaskbarConfig,
    has_maximized_window: bool,
) -> bool {
    config.enabled
        && config.floating_dock
        && !(config.dynamic_on_maximize && has_maximized_window)
        && (config.dock_margin_percent > 0 || config.dock_corner_radius > 0)
}

/// Computes the physical pixel strip reserved for the Linux Top/Bottom Bar.
pub fn compute_appbar_reserved_height(cfg: &crate::config::TopBarConfig, ppp: f32) -> i32 {
    let scale = if ppp.is_finite() && ppp > 0.0 {
        ppp.max(1.0)
    } else {
        1.0
    };
    let h = cfg.height.clamp(28, 44);
    let logical = if cfg.style == "full_bar" {
        h
    } else {
        h + cfg.margin_y.clamp(0, 24) + 4
    };
    (logical as f32 * scale).round() as i32
}

/// Implements the Win32 `ABM_QUERYPOS` -> `ABM_SETPOS` protocol by re-clamping
/// the requested AppBar thickness after the shell adjusts colliding edges.
pub fn clamp_appbar_rect_after_query(queried: WinRect, edge: &str, height: i32) -> WinRect {
    let h = height.max(1);
    if edge == "bottom" {
        WinRect {
            left: queried.left,
            top: (queried.bottom - h).max(0),
            right: queried.right,
            bottom: queried.bottom,
        }
    } else {
        WinRect {
            left: queried.left,
            top: queried.top,
            right: queried.right,
            bottom: queried.top + h,
        }
    }
}

/// Computes the exact physical rect of the Linux Bar strictly inside the shell-approved `appbar_rc`.
pub fn compute_top_bar_rect_in_appbar(
    appbar_rc: WinRect,
    cfg: &TopBarConfig,
    ppp: f32,
) -> WinRect {
    let scale = if ppp.is_finite() && ppp > 0.25 {
        ppp
    } else {
        1.0
    };
    if cfg.style == "full_bar" {
        return appbar_rc;
    }
    let appbar_w = (appbar_rc.right - appbar_rc.left).max(1);
    let appbar_h = (appbar_rc.bottom - appbar_rc.top).max(1);
    let h_px = ((cfg.height.clamp(28, 44) as f32) * scale)
        .round()
        .max(1.0) as i32;
    let clamped_h = h_px.min(appbar_h);
    let pad_x = (((cfg.margin_x.clamp(0, 64) as f32) * scale).round() as i32).min(appbar_w / 4);
    let max_pad_y = (appbar_h - clamped_h).max(0);
    let pad_y = (((cfg.margin_y.clamp(0, 24) as f32) * scale).round() as i32).min(max_pad_y);
    let (top, bottom) = if cfg.position == "bottom" {
        let b = appbar_rc.bottom - pad_y;
        ((b - clamped_h).max(appbar_rc.top), b)
    } else {
        let t = appbar_rc.top + pad_y;
        (t, (t + clamped_h).min(appbar_rc.bottom))
    };
    WinRect {
        left: appbar_rc.left + pad_x,
        top,
        right: (appbar_rc.right - pad_x).max(appbar_rc.left + pad_x + 1),
        bottom,
    }
}

/// Adjusts a normal (non-maximized) window rect only if it overlaps the Linux Bar edge.
/// Returns `None` when the window already lies cleanly inside the work area.
pub fn adapt_window_rect_for_workarea(
    win: WinRect,
    work: WinRect,
    edge: &str,
    min_w: i32,
    min_h: i32,
) -> Option<WinRect> {
    let overlaps = if edge == "bottom" {
        win.bottom > work.bottom
    } else {
        win.top < work.top
    };
    if !overlaps {
        return None;
    }

    let safe_min_h = min_h.max(1).min((work.bottom - work.top).max(1));
    let work_h = (work.bottom - work.top).max(safe_min_h);
    let w = (win.right - win.left).max(min_w.max(1));
    let h = (win.bottom - win.top).max(safe_min_h).min(work_h);

    let (new_top, new_bottom) = if edge == "bottom" {
        let nb = work.bottom;
        let nt = (nb - h).max(work.top);
        (nt, nb)
    } else {
        let nt = work.top;
        let nb = (nt + h).min(work.bottom);
        (nt, nb)
    };

    let target = WinRect {
        left: win.left,
        top: new_top,
        right: win.left + w,
        bottom: new_bottom,
    };
    if target == win {
        None
    } else {
        Some(target)
    }
}

/// Computes target window bounds for tiling with inner/outer gaps and edge-aware bar inset.
pub fn compute_tile_rect(
    work: WinRect,
    direction: &str,
    inner_gap: i32,
    outer_gap: i32,
    bar_edge: &str,
    bar_inset: i32,
) -> Option<WinRect> {
    let g_in = inner_gap.max(0);
    let g_out = outer_gap.max(0);
    let inset = bar_inset.max(0);

    let left = work.left + g_out;
    let top = work.top + if bar_edge == "bottom" { 0 } else { inset } + g_out;
    let right = work.right - g_out;
    let bottom = work.bottom - if bar_edge == "bottom" { inset } else { 0 } - g_out;

    let avail_w = (right - left).max(200);
    let avail_h = (bottom - top).max(150);
    let half_w = ((avail_w - g_in) / 2).max(100);
    let half_h = ((avail_h - g_in) / 2).max(75);

    let (x, y, w, h) = match direction {
        "left" => (left, top, half_w, avail_h),
        "right" => (left + half_w + g_in, top, avail_w - half_w - g_in, avail_h),
        "up" => (left, top, avail_w, half_h),
        "down" => (left, top + half_h + g_in, avail_w, avail_h - half_h - g_in),
        "q1" => (left, top, half_w, half_h),
        "q2" => (left + half_w + g_in, top, avail_w - half_w - g_in, half_h),
        "q3" => (left, top + half_h + g_in, half_w, avail_h - half_h - g_in),
        "q4" => (
            left + half_w + g_in,
            top + half_h + g_in,
            avail_w - half_w - g_in,
            avail_h - half_h - g_in,
        ),
        "maximize" => (left, top, avail_w, avail_h),
        _ => return None,
    };

    Some(WinRect {
        left: x,
        top: y,
        right: x + w.max(100),
        bottom: y + h.max(75),
    })
}

/// Converts `#RRGGBB` + alpha (`0..=255`) into Win32 `0xAABBGGRR`.
pub fn rgba_to_abgr_u32(hex_color: &str, alpha: u8) -> Result<u32, String> {
    let (r, g, b) = parse_hex_rgb(hex_color)?;
    Ok(((alpha as u32) << 24) | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32))
}

/// Converts `#RRGGBB` into Win32 `COLORREF` (`0x00BBGGRR`).
pub fn hex_to_colorref(hex_color: &str) -> Result<u32, String> {
    let (r, g, b) = parse_hex_rgb(hex_color)?;
    Ok(((b as u32) << 16) | ((g as u32) << 8) | (r as u32))
}

pub const TASKBAR_REGISTRY_SPEC: &[(&str, &str, &str)] = &[
    (
        "TaskbarAl",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "TaskbarAl",
    ),
    (
        "TaskbarSi",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "TaskbarSi",
    ),
    (
        "ShowTaskViewButton",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "ShowTaskViewButton",
    ),
    (
        "TaskbarDa",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "TaskbarDa",
    ),
    (
        "ShowSecondsInSystemClock",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "ShowSecondsInSystemClock",
    ),
    (
        "SearchboxTaskbarMode",
        r"Software\Microsoft\Windows\CurrentVersion\Search",
        "SearchboxTaskbarMode",
    ),
];

/// Matches v1.0 `backup_state.json` schema:
/// `{"TaskbarAl": {"exists": true, "value": 1, "type": 4}, "SearchboxTaskbarMode": {"exists": false}}`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryBackupEntry {
    pub exists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<u32>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub value_type: Option<u32>,
}
