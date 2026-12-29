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
    if msg == WM_NCDESTROY { RemoveWindowSubclass(h, Some(button_surface), id); }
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
        let bg = if pressed { p.active } else if hot { mix(p.bg, p.text, 0.15) } else { p.hover };
        let old = SaveDC(dc);
        SetDCBrushColor(dc, mix(p.bg, p.text, 0.035));
        FillRect(dc, &r, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        SetDCBrushColor(dc, bg);
        SetDCPenColor(dc, if focus { p.accent } else { mix(p.bg, p.text, 0.28) });
        let radius = (r.bottom / 3).max(4);
        RoundRect(dc, 0, 0, r.right, r.bottom, radius, radius);
        let mut title = [0u16; 128];
        let n = GetWindowTextW(h, title.as_mut_ptr(), title.len() as i32);
        let font = SendMessageW(h, WM_GETFONT, 0, 0);
        if font != 0 { SelectObject(dc, font as _); }
        SetTextColor(dc, if IsWindowEnabled(h) != 0 { p.text } else { p.dim });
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

