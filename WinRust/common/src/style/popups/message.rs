use super::*;

pub(super) unsafe extern "system" fn icon_surface(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, _: usize) -> LRESULT {
    if msg == WM_NCDESTROY { RemoveWindowSubclass(h, Some(icon_surface), id); }
    if matches!(msg, WM_PAINT | WM_PRINTCLIENT) && !appearance().contrast {
        let icon = SendMessageW(h, 0x0171, 0, 0) as HICON; // STM_GETICON
        if !icon.is_null() {
            let mut ps = PAINTSTRUCT::default();
            let dc = if msg == WM_PAINT { BeginPaint(h, &mut ps) } else { wp as HDC };
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            let old = SetDCBrushColor(dc, appearance().palette().bg);
            FillRect(dc, &r, GetStockObject(DC_BRUSH));
            DrawIconEx(dc, 0, 0, icon, r.right, r.bottom, 0, null_mut(), DI_NORMAL);
            SetDCBrushColor(dc, old);
            if msg == WM_PAINT { EndPaint(h, &ps); }
            return 0;
        }
    }
    DefSubclassProc(h, msg, wp, lp)
}

pub(super) unsafe extern "system" fn button_surface(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, _: usize) -> LRESULT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled};
    use crate::motion::{FADE_FRAME, Hover};
    thread_local! { static FADE: std::cell::RefCell<Hover<isize>> = const {std::cell::RefCell::new(Hover::new())}; }
    if msg == WM_NCDESTROY { RemoveWindowSubclass(h, Some(button_surface), id); }
    thread_local! { static POINTED: Cell<isize> = const {Cell::new(0)}; }
    if msg==WM_NCDESTROY && POINTED.get()==h as isize { POINTED.set(0); }
    let moved=msg==WM_MOUSEMOVE && POINTED.replace(h as isize)!=h as isize
        || msg==0x02a3 && POINTED.get()==h as isize;
    if moved {
        if msg==0x02a3 {POINTED.set(0);}
        let key = if msg == WM_MOUSEMOVE {Some(h as isize)} else {None};
        if msg == WM_MOUSEMOVE { crate::motion::track_leave(h as isize); }
        FADE.with_borrow_mut(|fade| fade.set(key));
    }
    if msg == WM_TIMER && wp == FADE_FRAME || moved {
        let buttons=FADE.with_borrow_mut(|fade| fade.step(h as isize));
        for button in buttons {
            if GetParent(button as HWND) == GetParent(h) { InvalidateRect(button as HWND, std::ptr::null(), 0); }
        }
    }
    if !appearance().contrast && matches!(msg, WM_PAINT | WM_PRINTCLIENT) {
        let mut ps = PAINTSTRUCT::default();
        let dc = if msg == WM_PAINT { BeginPaint(h, &mut ps) } else { wp as HDC };
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let state = SendMessageW(h, BM_GETSTATE, 0, 0);
        let p = appearance().palette();
        let pressed = state & 4 != 0;
        let focus = GetFocus() == h;
        let hot = state & 0x200 != 0;
        let amount=FADE.with_borrow(|fade|fade.amount(h as isize,hot));
        let primary = focus && IsWindowEnabled(h) != 0;
        let (base,ink) = if primary {(p.accent,p.bg)} else {(p.hover,p.text)};
        let bg = mix(base,ink,if pressed {0.18} else {amount * 0.09});
        let old = SaveDC(dc);
        SetDCBrushColor(dc, mix(p.bg, p.text, 0.035));
        FillRect(dc, &r, GetStockObject(DC_BRUSH));
        let edge=if primary {bg} else {mix(p.bg,p.text,0.16)};
        crate::dialog::control_face(dc,r,(r.bottom/6).max(3),bg,edge);
        let mut title = [0u16; 128];
        let n = GetWindowTextW(h, title.as_mut_ptr(), title.len() as i32);
        let font = SendMessageW(h, WM_GETFONT, 0, 0);
        if font != 0 { SelectObject(dc, font as _); }
        SetTextColor(dc, if IsWindowEnabled(h) != 0 { ink } else { p.dim });
        SetBkMode(dc, TRANSPARENT as i32);
        DrawTextW(dc, title.as_mut_ptr(), n, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        RestoreDC(dc, old);
        if msg == WM_PAINT { EndPaint(h, &ps); }
        return 0;
    }
    let result = DefSubclassProc(h, msg, wp, lp);
    if matches!(msg, BM_SETSTATE | WM_SETFOCUS | WM_KILLFOCUS | 0x02a3) {
        InvalidateRect(h, std::ptr::null(), 0);
    }
    result
}

pub(super) unsafe extern "system" fn message_surface(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, first: usize) -> LRESULT {
    if msg == WM_NCDESTROY { RemoveWindowSubclass(h, Some(message_surface), id); }
    if matches!(msg, WM_PAINT | WM_PRINTCLIENT) && !appearance().contrast {
        let mut ps = PAINTSTRUCT::default();
        let dc = if msg == WM_PAINT { BeginPaint(h, &mut ps) } else { wp as HDC };
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let p = appearance().palette();
        let brush = GetStockObject(DC_BRUSH);
        let old = SetDCBrushColor(dc, p.bg);
        FillRect(dc, &r, brush);
        let button = first as HWND;
        let mut b = RECT::default();
        if GetWindowRect(button, &mut b) != 0 {
            MapWindowPoints(null_mut(), h, (&mut b as *mut RECT).cast(), 2);
            r.top = b.top - (r.bottom - b.bottom);
            SetDCBrushColor(dc, p.line);
            FillRect(dc, &r, brush);
            r.top += 1;
            SetDCBrushColor(dc, mix(p.bg, p.text, 0.035));
            FillRect(dc, &r, brush);
        }
        SetDCBrushColor(dc, old);
        if msg == WM_PAINT { EndPaint(h, &ps); }
        return 0;
    }
    DefSubclassProc(h, msg, wp, lp)
}

