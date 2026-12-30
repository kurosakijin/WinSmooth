use super::*;

mod drag;
mod groups;
pub use groups::{from_taskbar, remember};
pub(in crate::wins) use drag::{begin, end};

/// Endpoints in sixths so halves, thirds and corners share exact pixel boundaries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone(pub i32, pub i32, pub i32, pub i32);

pub const LEFT: Zone = Zone(0, 0, 3, 6);
pub const RIGHT: Zone = Zone(3, 0, 6, 6);
const TL: Zone = Zone(0, 0, 3, 3);
const BL: Zone = Zone(0, 3, 3, 6);
const TR: Zone = Zone(3, 0, 6, 3);
const BR: Zone = Zone(3, 3, 6, 6);
pub const LAYOUTS: &[&[Zone]] = &[
    &[LEFT, RIGHT],
    &[Zone(0, 0, 4, 6), Zone(4, 0, 6, 6)],
    &[Zone(0, 0, 2, 6), Zone(2, 0, 4, 6), Zone(4, 0, 6, 6)],
    &[LEFT, TR, BR],
    &[TL, TR, BL, BR],
    &[TL, BL, RIGHT],
];

impl Zone {
    fn bounds(self, (l, t, r, b): (i32, i32, i32, i32)) -> RECT {
        let x = |n| l + (r - l) * n / 6;
        let y = |n| t + (b - t) * n / 6;
        RECT { left: x(self.0), top: y(self.1), right: x(self.2), bottom: y(self.3) }
    }
}

pub fn eligible(h: isize) -> bool {
    let w = hwnd(h);
    unsafe {
        exists(h) && IsWindowVisible(w).as_bool() && !cloaked(w)
            && pid(w) != std::process::id()
            && GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0
            && GetWindowLongW(w, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 == 0
            && !matches!(class(w).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

pub fn monitor(h: isize) -> isize {
    unsafe { MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST).0 as isize }
}

fn frame(w: HWND, outer: RECT) -> RECT {
    let mut r = RECT::default();
    if unsafe { DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32) }.is_ok() {
        r
    } else { outer }
}

fn align(w: HWND, target: RECT) -> bool {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(w, &mut r).is_err() { return false; }
        let v = frame(w, r);
        let dx = (v.left - r.left).clamp(0, 40);
        let dy = (v.top - r.top).clamp(0, 40);
        let width = target.right - target.left + dx + (r.right - v.right).clamp(0, 40);
        let height = target.bottom - target.top + dy + (r.bottom - v.bottom).clamp(0, 40);
        SetWindowPos(w, None, target.left - dx, target.top - dy, width, height,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER).is_ok()
    }
}

pub fn place(h: isize, mon: isize, zone: Zone) -> bool {
    let Some(area) = crate::taskbar::work_area(mon) else { return false };
    if !eligible(h) { return false; }
    let target = zone.bounds(area);
    let w = hwnd(h);
    if unsafe { IsZoomed(w).as_bool() || IsIconic(w).as_bool() } {
        let owner = pid(w);
        if unsafe { !ShowWindowAsync(w, SW_RESTORE).as_bool() } { return false; }
        crate::util::thread("snap restore", move || {
            for _ in 0..40 {
                std::thread::sleep(Duration::from_millis(10));
                if pid(hwnd(h)) != owner { return; }
                if unsafe { !IsZoomed(hwnd(h)).as_bool() && !IsIconic(hwnd(h)).as_bool() } {
                    align(hwnd(h), target);
                    return;
                }
            }
        });
        return true;
    }
    align(w, target)
}

pub(super) fn current_zone(h: isize, monitor: isize) -> Option<Zone> {
    let w = hwnd(h);
    if !eligible(h) || unsafe { IsZoomed(w).as_bool() || IsIconic(w).as_bool() } { return None; }
    let area = crate::taskbar::work_area(monitor)?;
    let mut outer = RECT::default();
    unsafe { GetWindowRect(w, &mut outer).ok()?; }
    let v = frame(w, outer);
    LAYOUTS.iter().flat_map(|layout| layout.iter().copied()).find(|z| {
        let a = z.bounds(area);
        [v.left-a.left,v.right-a.right,v.top-a.top,v.bottom-a.bottom].iter().all(|d| d.abs() <= 5)
    })
}

pub fn vertical(h: isize, up: bool) -> bool {
    if !eligible(h) || unsafe { IsZoomed(hwnd(h)).as_bool() } { return false; }
    let mon = monitor(h);
    let Some(area) = crate::taskbar::work_area(mon) else { return false };
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd(h), &mut r) }.is_err() { return false; }
    let v = frame(hwnd(h), r);
    for (half, top, bottom) in [(LEFT, TL, BL), (RIGHT, TR, BR)] {
        let a = half.bounds(area);
        if (v.left-a.left).abs() > 4 || (v.right-a.right).abs() > 4 { continue; }
        let mid = top.bounds(area).bottom;
        let next = if (v.top - a.top).abs() <= 4 && (v.bottom - a.bottom).abs() <= 4 {
            if up { top } else { bottom }
        } else if up && (v.top - mid).abs() <= 4 || !up && (v.bottom - mid).abs() <= 4 {
            half
        } else { continue };
        return place(h, mon, next);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_layout_tiles_odd_negative_work_areas_exactly_once() {
        for layout in LAYOUTS {
            let area = (-1921, -100, -2, 913);
            let mut pixels = 0;
            for (i, z) in layout.iter().enumerate() {
                let a = z.bounds(area);
                assert!(a.left < a.right && a.top < a.bottom);
                assert!(a.left >= area.0 && a.right <= area.2 && a.top >= area.1 && a.bottom <= area.3);
                pixels += (a.right - a.left) * (a.bottom - a.top);
                for other in &layout[..i] {
                    let b = other.bounds(area);
                    assert!(a.left >= b.right || a.right <= b.left || a.top >= b.bottom || a.bottom <= b.top);
                }
            }
            assert_eq!(pixels, 1919 * 1013);
        }
    }
}
