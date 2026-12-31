use std::sync::mpsc::Sender;

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

pub const HOTKEY_POWER_MENU: i32 = 1001;
pub const HOTKEY_ROFI: i32 = 1002;
pub const HOTKEY_TILE_LEFT: i32 = 1010;
pub const HOTKEY_TILE_RIGHT: i32 = 1011;
pub const HOTKEY_TILE_UP: i32 = 1012;
pub const HOTKEY_TILE_DOWN: i32 = 1013;
pub const HOTKEY_TILE_Q1: i32 = 1014;
pub const HOTKEY_TILE_Q2: i32 = 1015;
pub const HOTKEY_TILE_Q3: i32 = 1016;
pub const HOTKEY_TILE_Q4: i32 = 1017;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyEvent {
    PowerMenu,
    Rofi,
    Tile(&'static str),
    ShutdownRequested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyConfig {
    pub power_hotkey: String,
    pub rofi_enabled: bool,
    pub rofi_hotkey: String,
    pub tiling_enabled: bool,
    pub tiling_quadrants: bool,
    pub intercept_shutdown: bool,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            power_hotkey: "Ctrl+Alt+P".to_string(),
            rofi_enabled: true,
            rofi_hotkey: "Alt+Space".to_string(),
            tiling_enabled: false,
            tiling_quadrants: false,
            intercept_shutdown: false,
        }
    }
}

fn vk_from_name(name: &str) -> Option<u32> {
    match name {
        "SPACE" => Some(0x20),
        "ENTER" | "RETURN" => Some(0x0D),
        "TAB" => Some(0x09),
        "ESC" | "ESCAPE" => Some(0x1B),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        s if s.len() == 1 => {
            let b = s.as_bytes()[0];
            if b.is_ascii_uppercase() || b.is_ascii_digit() {
                Some(b as u32)
            } else {
                None
            }
        }
        s if s.starts_with('F') => {
            let n: u32 = s[1..].parse().ok()?;
            if (1..=12).contains(&n) {
                Some(0x6F + n)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Parses a human hotkey string like `"Ctrl+Alt+P"` into Win32 `(modifiers, vk_code)`.
pub fn parse_hotkey(hotkey_str: &str) -> Result<(u32, u32), String> {
    let parts: Vec<String> = hotkey_str
        .split('+')
        .map(|p| p.trim().to_ascii_uppercase())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return Err(format!("Atajo vacío: {hotkey_str:?}"));
    }

    let mut mods = MOD_NOREPEAT;
    let mut vk = 0u32;

    for part in parts {
        match part.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "SUPER" | "META" => mods |= MOD_WIN,
            other => {
                if let Some(code) = vk_from_name(other) {
                    if vk != 0 {
                        return Err(format!("Múltiples teclas principales en {hotkey_str:?}"));
                    }
                    vk = code;
                } else {
                    return Err(format!("Tecla desconocida {other:?} en {hotkey_str:?}"));
                }
            }
        }
    }

    if vk == 0 {
        return Err(format!("Falta la tecla principal en {hotkey_str:?}"));
    }
    Ok((mods, vk))
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::cell::RefCell;
    use std::ptr;
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        PostMessageW, RegisterClassW, TranslateMessage, MSG, WM_APP, WM_HOTKEY,
        WM_QUERYENDSESSION, WNDCLASSW,
    };

    const WM_RELOAD_HOTKEYS: u32 = WM_APP + 1;
    const WM_QUIT_THREAD: u32 = WM_APP + 2;

    struct SharedState {
        hwnd: isize,
        config: HotkeyConfig,
        registered_ids: Vec<i32>,
        sender: Sender<HotkeyEvent>,
        ctx: eframe::egui::Context,
    }

    thread_local! {
        static THREAD_STATE: RefCell<Option<Arc<Mutex<SharedState>>>> = const { RefCell::new(None) };
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn apply_registrations(hwnd: HWND, state: &mut SharedState) {
        for hk_id in state.registered_ids.drain(..) {
            unsafe {
                UnregisterHotKey(hwnd, hk_id);
            }
        }
        let mut bindings: Vec<(i32, &str)> = vec![(HOTKEY_POWER_MENU, &state.config.power_hotkey)];
        if state.config.rofi_enabled {
            bindings.push((HOTKEY_ROFI, &state.config.rofi_hotkey));
        }
        if state.config.tiling_enabled {
            bindings.extend_from_slice(&[
                (HOTKEY_TILE_LEFT, "Ctrl+Alt+Left"),
                (HOTKEY_TILE_RIGHT, "Ctrl+Alt+Right"),
                (HOTKEY_TILE_UP, "Ctrl+Alt+Up"),
                (HOTKEY_TILE_DOWN, "Ctrl+Alt+Down"),
            ]);
            if state.config.tiling_quadrants {
                bindings.extend_from_slice(&[
                    (HOTKEY_TILE_Q1, "Ctrl+Alt+1"),
                    (HOTKEY_TILE_Q2, "Ctrl+Alt+2"),
                    (HOTKEY_TILE_Q3, "Ctrl+Alt+3"),
                    (HOTKEY_TILE_Q4, "Ctrl+Alt+4"),
                ]);
            }
        }
        for (hk_id, combo) in bindings {
            match parse_hotkey(combo) {
                Ok((mods, vk)) => {
                    let ok = unsafe { RegisterHotKey(hwnd, hk_id, mods, vk) };
                    if ok != 0 {
                        state.registered_ids.push(hk_id);
                    } else {
                        log::warn!("No se pudo registrar el atajo global {combo}");
                    }
                }
                Err(e) => log::warn!("Atajo inválido ({combo}): {e}"),
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_HOTKEY => {
                let hk_id = wparam as i32;
                let event = match hk_id {
                    HOTKEY_POWER_MENU => Some(HotkeyEvent::PowerMenu),
                    HOTKEY_ROFI => Some(HotkeyEvent::Rofi),
                    HOTKEY_TILE_LEFT => Some(HotkeyEvent::Tile("left")),
                    HOTKEY_TILE_RIGHT => Some(HotkeyEvent::Tile("right")),
                    HOTKEY_TILE_UP => Some(HotkeyEvent::Tile("up")),
                    HOTKEY_TILE_DOWN => Some(HotkeyEvent::Tile("down")),
                    HOTKEY_TILE_Q1 => Some(HotkeyEvent::Tile("q1")),
                    HOTKEY_TILE_Q2 => Some(HotkeyEvent::Tile("q2")),
                    HOTKEY_TILE_Q3 => Some(HotkeyEvent::Tile("q3")),
                    HOTKEY_TILE_Q4 => Some(HotkeyEvent::Tile("q4")),
                    _ => None,
                };
                if let Some(ev) = event {
                    THREAD_STATE.with(|cell| {
                        if let Some(shared) = cell.borrow().as_ref()
                            && let Ok(guard) = shared.lock()
                        {
                            let _ = guard.sender.send(ev);
                            guard.ctx.request_repaint();
                        }
                    });
                }
                0
            }
            WM_QUERYENDSESSION => {
                THREAD_STATE.with(|cell| {
                    if let Some(shared) = cell.borrow().as_ref()
                        && let Ok(guard) = shared.lock()
                        && guard.config.intercept_shutdown
                    {
                        let _ = guard.sender.send(HotkeyEvent::ShutdownRequested);
                        guard.ctx.request_repaint();
                    }
                });
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_RELOAD_HOTKEYS => {
                THREAD_STATE.with(|cell| {
                    if let Some(shared) = cell.borrow().as_ref()
                        && let Ok(mut guard) = shared.lock()
                    {
                        apply_registrations(hwnd, &mut guard);
                    }
                });
                0
            }
            WM_QUIT_THREAD => {
                THREAD_STATE.with(|cell| {
                    if let Some(shared) = cell.borrow().as_ref()
                        && let Ok(mut guard) = shared.lock()
                    {
                        for hk_id in guard.registered_ids.drain(..) {
                            unsafe {
                                UnregisterHotKey(hwnd, hk_id);
                            }
                        }
                    }
                });
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub struct GlobalHotkeyService {
        shared: Arc<Mutex<SharedState>>,
        thread: Option<JoinHandle<()>>,
    }

    impl GlobalHotkeyService {
        pub fn start(
            initial: HotkeyConfig,
            sender: Sender<HotkeyEvent>,
            ctx: eframe::egui::Context,
        ) -> Self {
            let shared = Arc::new(Mutex::new(SharedState {
                hwnd: 0,
                config: initial,
                registered_ids: Vec::new(),
                sender,
                ctx,
            }));
            let shared_bg = Arc::clone(&shared);
            let thread = thread::Builder::new()
                .name("winux-hotkeys".to_string())
                .spawn(move || {
                    THREAD_STATE.with(|cell| {
                        *cell.borrow_mut() = Some(Arc::clone(&shared_bg));
                    });

                    unsafe {
                        let class_name = to_wide("WinuxHotkeyWindow");
                        let hinst = GetModuleHandleW(ptr::null());
                        let wc = WNDCLASSW {
                            style: 0,
                            lpfnWndProc: Some(wnd_proc),
                            cbClsExtra: 0,
                            cbWndExtra: 0,
                            hInstance: hinst,
                            hIcon: ptr::null_mut(),
                            hCursor: ptr::null_mut(),
                            hbrBackground: ptr::null_mut(),
                            lpszMenuName: ptr::null(),
                            lpszClassName: class_name.as_ptr(),
                        };
                        RegisterClassW(&wc);

                        let hwnd = CreateWindowExW(
                            0,
                            class_name.as_ptr(),
                            class_name.as_ptr(),
                            0,
                            0,
                            0,
                            0,
                            0,
                            ptr::null_mut(),
                            ptr::null_mut(),
                            hinst,
                            ptr::null(),
                        );
                        if hwnd.is_null() {
                            log::warn!("No se pudo crear ventana oculta para atajos globales");
                            return;
                        }
                        if let Ok(mut guard) = shared_bg.lock() {
                            guard.hwnd = hwnd as isize;
                            apply_registrations(hwnd, &mut guard);
                        }

                        let mut msg: MSG = std::mem::zeroed();
                        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                            if msg.message == WM_QUIT_THREAD {
                                wnd_proc(hwnd, WM_QUIT_THREAD, 0, 0);
                                break;
                            }
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                    }
                })
                .ok();

            Self { shared, thread }
        }

        pub fn update(&self, cfg: HotkeyConfig) {
            let hwnd_raw = if let Ok(mut guard) = self.shared.lock() {
                if guard.config == cfg {
                    return;
                }
                guard.config = cfg;
                guard.hwnd
            } else {
                return;
            };
            if hwnd_raw != 0 {
                unsafe {
                    PostMessageW(hwnd_raw as HWND, WM_RELOAD_HOTKEYS, 0, 0);
                }
            }
        }
    }

    impl Drop for GlobalHotkeyService {
        fn drop(&mut self) {
            let hwnd_raw = self.shared.lock().map(|g| g.hwnd).unwrap_or(0);
            if hwnd_raw != 0 {
                unsafe {
                    PostMessageW(hwnd_raw as HWND, WM_QUIT_THREAD, 0, 0);
                }
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;

    pub struct GlobalHotkeyService;

    impl GlobalHotkeyService {
        pub fn start(
            _initial: HotkeyConfig,
            _sender: Sender<HotkeyEvent>,
            _ctx: eframe::egui::Context,
        ) -> Self {
            Self
        }

        pub fn update(&self, _cfg: HotkeyConfig) {}
    }
}

pub use imp::GlobalHotkeyService;
