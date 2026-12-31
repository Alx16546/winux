use crate::config::parse_hex_rgb;
use serde::{Deserialize, Serialize};
use std::ffi::c_void;

// Window composition constants (undocumented Win10/11 API used by TranslucentTB, etc.)
pub const WCA_ACCENT_POLICY: i32 = 19;

pub const ACCENT_DISABLED: i32 = 0;
pub const ACCENT_ENABLE_GRADIENT: i32 = 1;
pub const ACCENT_ENABLE_TRANSPARENTGRADIENT: i32 = 2;
pub const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
pub const ACCENT_ENABLE_ACRYLICBLURBEHIND: i32 = 4;

// DWM window attributes (Windows 11 build 22000+)
pub const DWMWA_NCRENDERING_POLICY: u32 = 2;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWA_BORDER_COLOR: u32 = 34;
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
pub const WS_EX_LAYERED: isize = 0x0008_0000;
pub const LWA_ALPHA: u32 = 0x0000_0002;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOW: i32 = 5;
pub const SW_RESTORE: i32 = 9;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;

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
