//! Windows can omit its theme broadcast when Explorer is not the sign-in shell.
use super::*;
use std::sync::Once;
use windows_sys::Win32::System::{
    Registry::*,
    Threading::{CreateEventW, GetCurrentProcessId, INFINITE, WaitForMultipleObjects},
};

struct Subscription {
    key: HKEY,
    event: HANDLE,
}

impl Subscription {
    unsafe fn open(path: *const u16) -> Option<Self> {
        let mut key = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, path, 0, KEY_NOTIFY, &mut key) != ERROR_SUCCESS { return None; }
        let sub = Self { key, event: CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        (!sub.event.is_null() && sub.arm()).then_some(sub)
    }

    unsafe fn arm(&self) -> bool {
        RegNotifyChangeKeyValue(self.key, 0, REG_NOTIFY_CHANGE_LAST_SET, self.event, 1) == ERROR_SUCCESS
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.key);
            if !self.event.is_null() { CloseHandle(self.event); }
        }
    }
}

fn colors() -> (Appearance, [Option<u32>; 3]) {
    use crate::reg::get_dword;
    const PERSONALIZE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    (Appearance::read(), [
        get_dword(PERSONALIZE, "SystemUsesLightTheme"),
        get_dword(PERSONALIZE, "EnableTransparency"),
        get_dword(r"HKCU\Software\Microsoft\Windows\DWM", "ColorPrevalence"),
    ])
}

pub(super) fn start() {
    static START: Once = Once::new();
    START.call_once(|| {
        let mut last = colors();
        let _ = std::thread::Builder::new().name("Windows colors".into()).spawn(move || unsafe {
            let mut keys: Vec<_> = [
                windows_sys::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
                windows_sys::w!(r"Software\Microsoft\Windows\DWM"),
                windows_sys::w!(r"Control Panel\Accessibility\HighContrast"),
            ].into_iter().filter_map(|path| Subscription::open(path)).collect();
            while !keys.is_empty() {
                let current = colors();
                if current != last {
                    last = current;
                    invalidate();
                    EnumWindows(Some(notify), GetCurrentProcessId() as LPARAM);
                }
                let events: Vec<_> = keys.iter().map(|s| s.event).collect();
                let i = WaitForMultipleObjects(events.len() as u32, events.as_ptr(), 0, INFINITE) as usize;
                if i >= keys.len() { break; }
                if !keys[i].arm() { keys.swap_remove(i); }
            }
        });
    });
}

unsafe extern "system" fn notify(h: HWND, pid: LPARAM) -> i32 {
    let mut owner = 0;
    GetWindowThreadProcessId(h, &mut owner);
    if owner == pid as u32 { restyle(h, 0); }
    1
}
