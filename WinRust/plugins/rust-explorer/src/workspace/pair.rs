use crate::*;
use std::{cell::Cell, time::Instant};
use windows_sys::Win32::Graphics::Gdi::{MONITORINFO, MonitorFromWindow, MONITOR_DEFAULTTONEAREST, GetMonitorInfoW};

const PAIR_TIMER: usize = 0x5074;

#[derive(Clone, Copy)]
struct Pending {
    pid: u32,
    start: Instant,
    folder: bool,
}

thread_local! {
    static WAIT: Cell<Option<Pending>> = const { Cell::new(None) };
    static PAIR: Cell<Option<(usize, u32, WINDOWPLACEMENT, RECT)>> = const { Cell::new(None) };
}

pub(super) fn active() -> bool { PAIR.get().is_some() }

fn halves(work: RECT) -> (RECT, RECT) {
    let mid = work.left + (work.right - work.left) / 2;
    (RECT { right: mid, ..work }, RECT { left: mid, ..work })
}

unsafe fn arrange(h: HWND, area: RECT) {
    unsafe {
        if IsZoomed(h) != 0 || IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); }
        let mut outer = RECT::default();
        let mut frame = RECT::default();
        GetWindowRect(h, &mut outer);
        let mut r = area;
        if windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, 9, (&mut frame as *mut RECT).cast(), size_of::<RECT>() as u32) == 0 {
            r.left += (outer.left - frame.left).clamp(-32, 0);
            r.right += (outer.right - frame.right).clamp(0, 32);
            r.bottom += (outer.bottom - frame.bottom).clamp(0, 32);
        }
        SetWindowPos(h, ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}

fn restore(h: HWND) {
    unsafe {
        KillTimer(h, PAIR_TIMER);
        if let Some((_, _, placement, layout)) = PAIR.take() {
            let mut now = RECT::default();
            GetWindowRect(h, &mut now);
            if (now.left, now.top, now.right, now.bottom) == (layout.left, layout.top, layout.right, layout.bottom) {
                SetWindowPlacement(h, &placement);
            }
        }
    }
}

unsafe extern "system" fn poll(h: HWND, _: u32, _: usize, _: u32) {
    unsafe {
        if IsWindow(h) == 0 { return; }
        if let Some((peer, pid, ..)) = PAIR.get() {
            let mut id = 0;
            GetWindowThreadProcessId(peer as HWND, &mut id);
            if id != pid || IsWindowVisible(peer as HWND) == 0 { restore(h); }
            return;
        }
        let Some(pending) = WAIT.get() else { KillTimer(h, PAIR_TIMER); return };
        if pending.start.elapsed().as_secs() > 12 {
            WAIT.set(None);
            KillTimer(h, PAIR_TIMER);
            return;
        }
        let mut peer = ptr::null_mut();
        let class = w("RustExplorer");
        loop {
            peer = FindWindowExW(ptr::null_mut(), peer, class.as_ptr(), ptr::null());
            if peer.is_null() { return; }
            let mut pid = 0;
            GetWindowThreadProcessId(peer, &mut pid);
            if pid == pending.pid && IsWindowVisible(peer) != 0 { break; }
        }
        WAIT.set(None);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info) == 0 ||
            GetWindowPlacement(h, &mut placement) == 0 || IsIconic(h) != 0 { return; }
        let (left, right) = halves(info.rcWork);
        arrange(h, left);
        arrange(peer, right);
        let mut layout = RECT::default();
        GetWindowRect(h, &mut layout);
        PAIR.set(Some((peer as usize, pending.pid, placement, layout)));
        SetTimer(h, PAIR_TIMER, 600, Some(poll));
        if pending.folder { SetForegroundWindow(peer); }
    }
}

pub(super) fn toggle(h: HWND) {
    if active() { return restore(h); }
    if WAIT.get().is_some() { return; }
    let picked = selected().2;
    let target = picked.first().filter(|p| picked.len() == 1 && p.is_dir());
    let dir = target.cloned().unwrap_or_else(cur_dir);
    let result = env::current_exe().and_then(|exe| {
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--new-window");
        if dir.is_dir() || this_pc(&dir) || is_home(&dir) { cmd.arg(dir); }
        cmd.spawn()
    });
    match result {
        Ok(child) => {
            WAIT.set(Some(Pending { pid: child.id(), start: Instant::now(), folder: target.is_some() }));
            if unsafe { SetTimer(h, PAIR_TIMER, 100, Some(poll)) } == 0 { WAIT.set(None); }
        }
        Err(e) => warn(h, &e.to_string()),
    }
}

#[test]
fn split_covers_work_area_on_a_left_monitor_without_gaps() {
    let (l, r) = halves(RECT { left: -1921, top: 15, right: 0, bottom: 1020 });
    assert_eq!((l.left,l.right,r.left,r.right,l.top,r.bottom), (-1921,-961,-961,0,15,1020));
}
