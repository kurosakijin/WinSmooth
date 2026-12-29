//! Shell and overlay share a single watchdog and the same topbar startup path.

use crate::shell::{bar_up, find_exe, log, wide};
use crate::{NO_WINDOW, quiet};
use std::os::windows::process::CommandExt;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible, SendMessageTimeoutW, SMTO_ABORTIFHUNG, SMTO_ERRORONEXIT, WM_NULL},
};

pub(crate) fn desktop_window() -> HWND {
    unsafe { FindWindowW(wide("Progman").as_ptr(), wide("rs-desktop").as_ptr()) }
}

fn responds(h: HWND) -> bool {
    !h.is_null() && unsafe {
        SendMessageTimeoutW(h, WM_NULL, 0, 0, SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT, 250, std::ptr::null_mut()) != 0
    }
}

pub(crate) fn health() -> i32 {
    let standalone = winrust_common::settings::rust_shell();
    let desktop = desktop_window();
    let bar = unsafe { FindWindowW(windows_sys::w!("SmoothShellHost"), std::ptr::null()) };
    let windows = winrust_common::settings::explorer_shell();
    let ready = responds(desktop) && unsafe { IsWindowVisible(desktop) != 0 };
    let smooth = responds(bar);
    println!("WinSmooth sign-in shell: {standalone}");
    println!("Windows Explorer shell: {windows}");
    println!("Rust desktop visible and responding: {ready}");
    println!("Smooth host responding: {smooth}");
    if ready && smooth && (!standalone || !windows) { 0 } else { 1 }
}

/// A hidden Progman counts as present for respawn, but not for ending Explorer (#3356).
/// rust-explorer creates it before loading the desktop and only shows it after WM_CREATE.
#[derive(Default)]
pub(crate) struct Handoff {
    desktop: isize,
    stable: u8,
}

impl Handoff {
    pub(crate) fn ready(&mut self) -> bool {
        let h = desktop_window();
        let visible = !h.is_null() && bar_up() && unsafe { IsWindowVisible(h) != 0 };
        self.observe(h as isize, visible, || responds(h))
    }

    fn observe(&mut self, desktop: isize, visible: bool, responds: impl FnOnce() -> bool) -> bool {
        if desktop != self.desktop {
            self.desktop = desktop;
            self.stable = 0;
        }
        self.stable = if visible && responds() { self.stable.saturating_add(1) } else { 0 };
        self.stable >= 3
    }
}

/// One supervisor per session, shared by shell and overlay: started fast from the user's Run key at logon, while the "rs-overlay" scheduled task
/// (LogonTrigger can lag by 30-60 s) and manual restarts would otherwise run a second watchdog over the same desktop.
pub(crate) fn claim_supervisor() -> bool {
    static HELD: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
    // Keep the original name so a running overlay from an older build also excludes a second supervisor.
    claim_named(r"Local\WinRustRsShellOverlay", &HELD)
}

fn claim_named(name: &str, held: &std::sync::OnceLock<isize>) -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
    };

    if held.get().is_some() { return true; }
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 1, wide(name).as_ptr());
        if h.is_null() { return GetLastError() != ERROR_ACCESS_DENIED; } // a higher-integrity owner may already hold it
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return false;
        }
        let _ = held.set(h as isize); // keep the mutex handle open for the life of this process
        true
    }
}

/// Use the logon task, then fall back to the installed taskbar.
pub(crate) fn start_topbar_fast() {
    if bar_up() { return; }
    let task_ok = quiet("schtasks.exe").args(["/Run", "/TN", "topbar"]).creation_flags(NO_WINDOW).status().map(|s| s.success()).unwrap_or(false);
    log(&format!("topbar scheduled task run -> {task_ok}"));
    if !task_ok && !bar_up() {
        let smooth = find_exe("smooth.exe");
        let result = if smooth.is_file() { quiet(smooth).arg("--winrust").spawn() } else { quiet(find_exe("topbar.exe")).spawn() };
        log(&format!("taskbar spawn -> {:?}", result.map(|_| ())));
    }
}

#[test]
fn shell_and_overlay_cannot_both_supervise_the_session() {
    use std::sync::OnceLock;
    let name = format!(r"Local\WinRustSupervisorTest-{}", std::process::id());
    let first = OnceLock::new();
    let second = OnceLock::new();
    assert!(claim_named(&name, &first));
    assert!(claim_named(&name, &first));
    assert!(!claim_named(&name, &second));
    unsafe { windows_sys::Win32::Foundation::CloseHandle(*first.get().unwrap() as _); }
}

#[cfg(test)]
mod tests {
    use super::Handoff;

    #[test]
    fn hidden_desktop_never_counts_and_is_not_probed() {
        let mut handoff = Handoff::default();
        for _ in 0..4 {
            assert!(!handoff.observe(1, false, || panic!("hidden desktop probed")));
        }
        assert!(!handoff.observe(1, true, || true));
        assert!(!handoff.observe(1, true, || true));
        assert!(handoff.observe(1, true, || true));
    }

    #[test]
    fn timeout_lost_visibility_or_replacement_resets_the_streak() {
        for (window, visible, responds) in [(1, true, false), (1, false, true), (2, true, true)] {
            let mut handoff = Handoff::default();
            assert!(!handoff.observe(1, true, || true));
            assert!(!handoff.observe(1, true, || true));
            assert!(!handoff.observe(window, visible, || responds));
            // Only a new, ready window counts the third poll as its first success.
            if window == 1 { assert!(!handoff.observe(window, true, || true)); }
            assert!(!handoff.observe(window, true, || true));
            assert!(handoff.observe(window, true, || true));
        }
    }
}
