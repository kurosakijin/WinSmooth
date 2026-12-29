use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON};

#[derive(Clone, Copy, Debug, PartialEq)]
struct DropAt(isize, Zone);

struct Drag {
    window: HWND,
    start: RECT,
    pointer: POINT,
    since: Instant,
    timer: usize,
    preview: HWND,
    pending: Option<DropAt>,
    released: Option<Instant>,
}

thread_local! {
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
}

fn edge((x,y): (i32,i32), r: RECT, band: i32) -> Option<Zone> {
    let top = y < r.top + (r.bottom-r.top)/6;
    let bottom = y >= r.bottom - (r.bottom-r.top)/6;
    if x < r.left + band {
        Some(if top { TL } else if bottom { BL } else { LEFT })
    } else if x >= r.right - band {
        Some(if top { TR } else if bottom { BR } else { RIGHT })
    } else if y < r.top + band {
        Some(Zone(0,0,6,6))
    } else { None }
}

fn near_edge(h: HWND) -> Option<DropAt> {
    let (x,y) = crate::util::cursor();
    unsafe {
        let m = MonitorFromPoint(POINT { x,y }, MONITOR_DEFAULTTONULL);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut info).as_bool() { return None; }
        let band = (GetDpiForWindow(h) as i32 / 12).clamp(8, 26);
        edge((x,y), info.rcMonitor, band).map(|zone| DropAt(m.0 as isize, zone))
    }
}

unsafe extern "system" fn paint(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_PAINT {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(h, &mut ps);
        let color = crate::util::reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM", "AccentColor").unwrap_or(0xd47800);
        let brush = CreateSolidBrush(COLORREF(color & 0xffffff));
        FillRect(dc, &ps.rcPaint, brush);
        let _ = DeleteObject(brush.into());
        let _ = EndPaint(h, &ps);
        return LRESULT(0);
    }
    DefWindowProcW(h,m,w,l)
}

impl Drag {
    fn update(&mut self, next: Option<DropAt>) {
        if next == self.pending { return; }
        self.pending = next;
        unsafe {
            if !self.preview.is_invalid() {
                let _ = DestroyWindow(self.preview);
                self.preview = HWND::default();
            }
            let Some(DropAt(mon, zone)) = next else { return };
            let Some(area) = crate::taskbar::work_area(mon) else { return };
            let r = zone.bounds(area);
            let (width,height) = (r.right - r.left - 16, r.bottom - r.top - 16);
            let cls = w!("SmoothSnapPreview");
            RegisterClassW(&WNDCLASSW { lpszClassName: cls, lpfnWndProc: Some(paint), ..Default::default() });
            let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
            if let Ok(h) = CreateWindowExW(ex, cls, None, WS_POPUP, r.left+8, r.top+8, width, height, None, None, None, None) {
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 85, LWA_ALPHA);
                let shape = CreateRoundRectRgn(0,0,width+1,height+1,20,20);
                if SetWindowRgn(h, Some(shape), false) == 0 { let _ = DeleteObject(shape.into()); }
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                self.preview = h;
            }
        }
    }
}

impl Drop for Drag {
    fn drop(&mut self) {
        unsafe { let _ = KillTimer(None, self.timer); }
        self.update(None);
    }
}

pub(in crate::wins) fn begin(h: HWND) {
    DRAG.with_borrow_mut(|slot| {
        *slot = None;
        if !crate::keys::RUST_SHELL.load(Relaxed) || !eligible(id(h)) { return; }
        unsafe {
            if GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 { return; }
            let mut start = RECT::default();
            if GetWindowRect(h, &mut start).is_err() { return; }
            let (x,y) = crate::util::cursor();
            let timer = SetTimer(None, 0, 24, Some(tick));
            if timer != 0 {
                *slot = Some(Drag { window: h, start, pointer: POINT { x,y }, since: Instant::now(),
                    timer, preview: HWND::default(), pending: None, released: None });
            }
        }
    });
}

unsafe extern "system" fn tick(_: HWND, _: u32, timer: usize, _: u32) {
    DRAG.with_borrow_mut(|slot| {
        let Some(d) = slot.as_mut().filter(|d| d.timer == timer) else { return };
        let mut r = RECT::default();
        if !crate::keys::RUST_SHELL.load(Relaxed) || GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0
            || GetWindowRect(d.window, &mut r).is_err() || d.since.elapsed() > Duration::from_secs(120)
            || (r.right-r.left - (d.start.right-d.start.left)).abs() > 2
            || (r.bottom-r.top - (d.start.bottom-d.start.top)).abs() > 2 {
            *slot = None;
            return;
        }
        if GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 {
            if d.released.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(250) { *slot = None; }
            return;
        }
        let (x,y) = crate::util::cursor();
        let moved = (x-d.pointer.x).abs() + (y-d.pointer.y).abs() > 5;
        d.update(if moved { near_edge(d.window) } else { None });
    });
}

pub(in crate::wins) fn end(h: HWND) {
    let drag = DRAG.with_borrow_mut(|s| if s.as_ref().is_some_and(|d| d.window == h) { s.take() } else { None });
    let Some(d) = drag else { return };
    let Some(DropAt(mon, zone)) = d.pending.filter(|target| Some(*target) == near_edge(h)) else { return };
    drop(d);
    if unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 || GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 } { return; }
    if zone == Zone(0,0,6,6) { resize(id(h), true); } else { place(id(h), mon, zone); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_snap_has_corners_and_a_neutral_center() {
        let r = RECT { left: -1600, top: 20, right: 0, bottom: 920 };
        for (pt,z) in [((-1600,22),TL),((-1599,919),BL),((-1,20),TR),((-1,918),BR),
            ((-1,450),RIGHT),((-1596,400),LEFT),((-450,20),Zone(0,0,6,6))] {
            assert_eq!(edge(pt,r,8),Some(z));
        }
        assert_eq!(edge((-1320,360),r,8),None);
    }
}
