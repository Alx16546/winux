/// Cross-platform single-instance guard with named Win32 mutex/events so
/// launching `Winux.exe` (or `--power-menu`) signals the running instance
/// instead of spawning duplicate Linux Bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceKind {
    Normal { reveal: bool },
    PowerMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingleInstanceSignal {
    ShowControlCenter,
    OpenPowerMenu,
}

pub enum AcquireOutcome {
    Primary(SingleInstanceGuard),
    AlreadyRunningSignaled,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{AcquireOutcome, InstanceKind, SingleInstanceSignal};
    use std::ptr;
    use std::thread::{self, JoinHandle};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForMultipleObjects,
        EVENT_MODIFY_STATE, INFINITE,
    };

    const MUTEX_NAME: &str = "Local\\Winux_SingleInstance_Mutex_v1";
    const SHOW_EVENT_NAME: &str = "Local\\Winux_ShowControlCenter_Event_v1";
    const POWER_EVENT_NAME: &str = "Local\\Winux_OpenPowerMenu_Event_v1";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn signal_named_event(name: &str) {
        let wide = to_wide(name);
        unsafe {
            let h = OpenEventW(EVENT_MODIFY_STATE, 0, wide.as_ptr());
            if !h.is_null() {
                SetEvent(h);
                CloseHandle(h);
            }
        }
    }

    pub struct SingleInstanceGuard {
        mutex: isize,
        show_event: isize,
        power_event: isize,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            unsafe {
                if self.power_event != 0 {
                    CloseHandle(self.power_event as HANDLE);
                    self.power_event = 0;
                }
                if self.show_event != 0 {
                    CloseHandle(self.show_event as HANDLE);
                    self.show_event = 0;
                }
                if self.mutex != 0 {
                    CloseHandle(self.mutex as HANDLE);
                    self.mutex = 0;
                }
            }
        }
    }

    pub struct SingleInstanceListener {
        stop_event: isize,
        handle: Option<JoinHandle<()>>,
    }

    impl Drop for SingleInstanceListener {
        fn drop(&mut self) {
            if self.stop_event != 0 {
                unsafe {
                    SetEvent(self.stop_event as HANDLE);
                }
            }
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
            if self.stop_event != 0 {
                unsafe {
                    CloseHandle(self.stop_event as HANDLE);
                }
                self.stop_event = 0;
            }
        }
    }

    impl SingleInstanceGuard {
        pub fn start_listener<F>(&self, on_signal: F) -> Option<SingleInstanceListener>
        where
            F: Fn(SingleInstanceSignal) + Send + 'static,
        {
            if self.show_event == 0 || self.power_event == 0 {
                return None;
            }
            let stop_raw = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
            if stop_raw.is_null() {
                return None;
            }
            let stop_event = stop_raw as isize;
            let show_event = self.show_event;
            let power_event = self.power_event;

            let handle = thread::Builder::new()
                .name("winux-single-instance".to_string())
                .spawn(move || {
                    let handles = [
                        stop_event as HANDLE,
                        show_event as HANDLE,
                        power_event as HANDLE,
                    ];
                    loop {
                        let wait = unsafe {
                            WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, INFINITE)
                        };
                        if wait == WAIT_OBJECT_0 {
                            break;
                        } else if wait == WAIT_OBJECT_0 + 1 {
                            on_signal(SingleInstanceSignal::ShowControlCenter);
                        } else if wait == WAIT_OBJECT_0 + 2 {
                            on_signal(SingleInstanceSignal::OpenPowerMenu);
                        } else {
                            break;
                        }
                    }
                })
                .ok();

            if handle.is_none() {
                unsafe {
                    CloseHandle(stop_event as HANDLE);
                }
                return None;
            }

            Some(SingleInstanceListener { stop_event, handle })
        }
    }

    pub fn acquire_single_instance(kind: InstanceKind) -> AcquireOutcome {
        let mutex_wide = to_wide(MUTEX_NAME);
        let mutex = unsafe { CreateMutexW(ptr::null(), 0, mutex_wide.as_ptr()) };
        if mutex.is_null() {
            return AcquireOutcome::Primary(SingleInstanceGuard {
                mutex: 0,
                show_event: 0,
                power_event: 0,
            });
        }

        let err = unsafe { GetLastError() };
        if err == ERROR_ALREADY_EXISTS {
            unsafe {
                CloseHandle(mutex);
            }
            match kind {
                InstanceKind::PowerMenu => signal_named_event(POWER_EVENT_NAME),
                InstanceKind::Normal { reveal: true } => signal_named_event(SHOW_EVENT_NAME),
                InstanceKind::Normal { reveal: false } => {}
            }
            return AcquireOutcome::AlreadyRunningSignaled;
        }

        let show_wide = to_wide(SHOW_EVENT_NAME);
        let power_wide = to_wide(POWER_EVENT_NAME);
        let show_event = unsafe { CreateEventW(ptr::null(), 0, 0, show_wide.as_ptr()) };
        let power_event = unsafe { CreateEventW(ptr::null(), 0, 0, power_wide.as_ptr()) };

        AcquireOutcome::Primary(SingleInstanceGuard {
            mutex: mutex as isize,
            show_event: show_event as isize,
            power_event: power_event as isize,
        })
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::{AcquireOutcome, InstanceKind, SingleInstanceSignal};

    pub struct SingleInstanceGuard;
    pub struct SingleInstanceListener;

    impl SingleInstanceGuard {
        pub fn start_listener<F>(&self, _on_signal: F) -> Option<SingleInstanceListener>
        where
            F: Fn(SingleInstanceSignal) + Send + 'static,
        {
            None
        }
    }

    pub fn acquire_single_instance(_kind: InstanceKind) -> AcquireOutcome {
        AcquireOutcome::Primary(SingleInstanceGuard)
    }
}

pub use imp::{acquire_single_instance, SingleInstanceGuard, SingleInstanceListener};
