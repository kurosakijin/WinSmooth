#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use windows_sys::Win32::{
    Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE},
    UI::{HiDpi::GetSystemMetricsForDpi, Input::KeyboardAndMouse::{TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE, TME_NONCLIENT}},
};

const BUTTONS: [u32; 3] = [HTMINBUTTON, HTMAXBUTTON, HTCLOSE];
thread_local! {
    static HOVER: Cell<u32> = const { Cell::new(0) };
    static DOWN: Cell<u32> = const { Cell::new(0) };
    static GLASS: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn tabs_width(width: i32) -> i32 { (width - sc(152)).max(0) }

pub(crate) unsafe fn configure(h: HWND) {
    use windows_sys::Win32::{Graphics::Dwm::{DWMSBT_NONE, DWMWA_CAPTION_COLOR}, System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW}};
    let (mut enabled, mut size) = (0u32, 4u32);
    let read = RegGetValueW(HKEY_CURRENT_USER, windows_sys::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
        windows_sys::w!("EnableTransparency"), RRF_RT_REG_DWORD, ptr::null_mut(), &mut enabled as *mut _ as _, &mut size);
    let glass = read == 0 && enabled != 0;
    let kind = if glass { DWMSBT_TRANSIENTWINDOW } else { DWMSBT_NONE };
    DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR as u32, &u32::MAX as *const _ as _, 4);
    let supported = DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE as u32, &kind as *const _ as _, 4) >= 0 && glass;
    let margins = MARGINS { cyTopHeight: if supported { sc(40) } else { 0 }, ..Default::default() };
    GLASS.set(DwmExtendFrameIntoClientArea(h, &margins) >= 0 && supported);
}

fn buttons(w: i32) -> [(u32, RECT); 3] {
    std::array::from_fn(|i| {
        let x = w - sc((3 - i as i32) * 46);
        (BUTTONS[i], rc(x, 0, w - sc((2 - i as i32) * 46), sc(30)))
    })
}

pub(super) unsafe fn hit_test(h: HWND, lp: LPARAM) -> u32 {
    let mut pt = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
    ScreenToClient(h, &mut pt);
    if pt.y >= sc(40) { return HTCLIENT; }
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    if IsZoomed(h) == 0 && pt.y < sc(4) {
        return if pt.x < sc(10) { HTTOPLEFT } else if pt.x >= r.right - sc(10) { HTTOPRIGHT } else { HTTOP };
    }
    for (id, b) in buttons(r.right) {
        if inside(&b, pt.x, pt.y) { return id; }
    }
    let n = ST.with(|s| s.try_borrow().map_or(1, |s| s.tabs.len()));
    if hit(&layout(r.right, n), pt.x, pt.y) == NONE { HTCAPTION } else { HTCLIENT }
}

unsafe fn update(over: u32, down: u32) {
    let changed = HOVER.replace(over) != over;
    if DOWN.replace(down) != down || changed {
        let tab = ST.with(|s| s.try_borrow().map_or(ptr::null_mut(), |s| s.tab));
        if !tab.is_null() { InvalidateRect(tab, ptr::null(), 0); }
    }
}

pub(crate) unsafe fn message(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let id = wp as u32;
    match m {
        WM_SETTINGCHANGE if wp == 0 => {
            let old = GLASS.get();
            configure(h);
            if old != GLASS.get() { RedrawWindow(h, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN); }
            return None;
        }
        WM_NCCALCSIZE => {
            let p = if wp == 0 { lp as *mut RECT } else { &raw mut (*(lp as *mut NCCALCSIZE_PARAMS)).rgrc[0] };
            let top = (*p).top;
            let result = DefWindowProcW(h, m, wp, lp);
            let dpi = GetDpiForWindow(h).max(96);
            (*p).top = top + if IsZoomed(h) != 0 {
                GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
            } else { 0 };
            return Some(result);
        }
        WM_GETMINMAXINFO => {
            let min = &mut (*(lp as *mut MINMAXINFO)).ptMinTrackSize;
            min.x = sc(420);
            min.y = sc(270);
        }
        WM_NCHITTEST => {
            let def = DefWindowProcW(h, m, wp, lp);
            return Some(if def == HTCLIENT as isize { hit_test(h, lp) as isize } else { def });
        }
        WM_NCMOUSEMOVE if BUTTONS.contains(&id) => {
            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                hwndTrack: h, dwFlags: TME_NONCLIENT | TME_LEAVE, dwHoverTime: 0 };
            TrackMouseEvent(&mut track);
            update(id, DOWN.get());
        }
        WM_NCMOUSEMOVE | WM_NCMOUSELEAVE => { update(0, DOWN.get()); return None; }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if BUTTONS.contains(&id) => {
            SetCapture(h);
            update(id, id);
        }
        WM_MOUSEMOVE | WM_LBUTTONUP if DOWN.get() != 0 => {
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            let down = DOWN.get();
            let over = buttons(r.right).into_iter().find(|(_, b)| inside(b, lp as i16 as i32, (lp >> 16) as i16 as i32)).map_or(0, |b| b.0);
            if m == WM_MOUSEMOVE { update(over, down); return Some(0); }
            update(0, 0);
            ReleaseCapture();
            if down == over {
                let cmd = match down {
                    HTMINBUTTON => SC_MINIMIZE,
                    HTMAXBUTTON if IsZoomed(h) != 0 => SC_RESTORE,
                    HTMAXBUTTON => SC_MAXIMIZE,
                    _ => SC_CLOSE,
                };
                PostMessageW(h, WM_SYSCOMMAND, cmd as usize, 0);
            }
        }
        WM_CAPTURECHANGED if DOWN.get() != 0 => { update(0, 0); return None; }
        _ => return None,
    }
    Some(0)
}

pub(super) unsafe fn controls(dc: HDC, w: i32, parent: HWND) {
    SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
    for (id, r) in buttons(w) {
        let hot = HOVER.get() == id && (DOWN.get() == 0 || DOWN.get() == id);
        if hot {
            let color = if id == HTCLOSE { 0x2311c4 } else { mix(strip(), pal().text, 0.12) };
            fill_rect_solid(dc, &r, if DOWN.get() == id { mix(color, pal().text, 0.10) } else { color });
        }
        let glyph = match id {
            HTMINBUTTON => "\u{E921}",
            HTMAXBUTTON if IsZoomed(parent) != 0 => "\u{E923}",
            HTMAXBUTTON => "\u{E922}",
            _ => "\u{E8BB}",
        };
        text(dc, glyph, r, if hot && id == HTCLOSE { 0xffffff } else { pal().text }, DT_CENTER);
    }
}

fn strip() -> u32 {
    let base = if winrust_common::style::style().light() { 0xe5e5e5 } else { 0x1c1c1c };
    mix(base, pal().accent, 0.035)
}

pub(super) fn surface() -> u32 {
    let base = if winrust_common::style::style().light() { 0xf7f7f7 } else { 0x2c2c2c };
    mix(base, pal().bg, 0.16)
}

pub(super) unsafe fn background(dc: HDC, cr: RECT) {
    fill_rect_solid(dc, &cr, surface());
    fill_rect_solid(dc, &rc(0, 0, cr.right, sc(40)), strip());
}

// Only the bare title strip admits the system's frosted backdrop. GDI text,
// controls and the selected tab need opaque alpha in the extended frame.
pub(super) unsafe fn present(target: HDC, dc: HDC, cr: RECT) {
    let height = sc(40).min(cr.bottom);
    if !GLASS.get() || height <= 0 || cr.right <= 0 {
        BitBlt(target, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
        return;
    }
    let mut buf = ptr::null_mut();
    let rect = rc(0, 0, cr.right, height);
    let paint = BeginBufferedPaint(target, &rect, BPBF_TOPDOWNDIB, ptr::null(), &mut buf);
    let (mut bits, mut stride) = (ptr::null_mut(), 0);
    if paint == 0 || GetBufferedPaintBits(paint, &mut bits, &mut stride) < 0 || bits.is_null() || stride < cr.right {
        if paint != 0 { EndBufferedPaint(paint, 0); }
        BitBlt(target, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
        return;
    }
    BitBlt(buf, 0, 0, cr.right, height, dc, 0, 0, SRCCOPY);
    GdiFlush();
    let c = strip();
    let bg = c.swap_bytes() >> 8;
    let tint = (mix(0, c, 0.78).swap_bytes() >> 8) | 0xc7000000;
    for y in 0..height {
        let row = std::slice::from_raw_parts_mut(bits.add((y * stride) as usize).cast::<u32>(), cr.right as usize);
        for pixel in row {
            *pixel = if *pixel & 0xffffff == bg { tint } else { *pixel | 0xff000000 };
        }
    }
    EndBufferedPaint(paint, 1);
    BitBlt(target, 0, height, cr.right, cr.bottom - height, dc, 0, height, SRCCOPY);
}

pub(super) fn icon(path: &Path) -> i32 {
    if is_home(path) { return -1; }
    static FOLDER: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    static PC: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    if this_pc(path) { return *PC.get_or_init(|| stock_icon(SIID_DESKTOPPC)); }
    if path.parent().is_none() {
        if let Some(i) = DRIVES.with_borrow(|d| d.iter().find(|d| Path::new(&d.root) == path).map(drive_icon)) {
            if i >= 0 { return i; }
        }
    }
    *FOLDER.get_or_init(|| stock_icon(SIID_FOLDER))
}

pub(super) unsafe fn draw_icon(dc: HDC, t: RECT, icon: i32) {
    let (x, y) = (t.left + sc(8), (t.top + t.bottom) / 2 - sc(8));
    if icon >= 0 {
        let list = small_icons();
        if list != 0 { ImageList_DrawEx(list as _, icon, dc, x, y, sc(16), sc(16), 0, 0, ILD_TRANSPARENT); }
        return;
    }
    let block = |l, top, r, b, color| fill_rect_solid(dc, &rc(x + sc(l), y + sc(top), x + sc(r), y + sc(b)), color);
    block(2, 8, 14, 15, 0xd7d7d7);
    block(6, 10, 10, 15, 0x6f5333);
    for i in 0..8 {
        block(7 - i, 1 + i, 9 + i, 3 + i, 0x218cff);
        if i >= 2 { block(9 - i, 1 + i, 7 + i, 3 + i, 0xd7d7d7); }
    }
}
