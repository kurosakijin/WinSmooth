use super::{fill, pal, style};
use crate::gui::*;
use windows_sys::Win32::{Graphics::Gdi::*, UI::Shell::DefSubclassProc};

// Keep Windows' hit targets, scrolling and accessibility. Only repaint the non-client tracks.
pub(super) unsafe extern "system" fn scroll_proc(
    h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize,
) -> LRESULT {
    let result = unsafe { DefSubclassProc(h, msg, wp, lp) };
    let printing = msg == WM_PRINT && lp as i32 & PRF_NONCLIENT != 0;
    if !printing && !matches!(msg, WM_NCPAINT | WM_PAINT | WM_VSCROLL | WM_HSCROLL | WM_NCMOUSEMOVE
        | WM_NCMOUSELEAVE | WM_NCLBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_KEYDOWN | WM_SIZE)
    {
        return result;
    }
    unsafe {
        let flags = GetWindowLongW(h, GWL_STYLE) as u32;
        if flags & (WS_VSCROLL | WS_HSCROLL) == 0 || style::high_contrast() {
            return result;
        }
        let mut window = RECT::default();
        if GetWindowRect(h, &mut window) == 0 {
            return result;
        }
        let dc = if printing { wp as HDC } else { GetWindowDC(h) };
        if !dc.is_null() {
            let mut vertical = None;
            for (flag, object) in [(WS_VSCROLL, OBJID_VSCROLL), (WS_HSCROLL, OBJID_HSCROLL)] {
                if flags & flag == 0 {
                    continue;
                }
                let mut bar = SCROLLBARINFO { cbSize: size_of::<SCROLLBARINFO>() as u32, ..Default::default() };
                if GetScrollBarInfo(h, object, &mut bar) != 0 && bar.rgstate[0] & STATE_SYSTEM_INVISIBLE == 0 {
                    if flag == WS_VSCROLL {
                        vertical = Some(bar.rcScrollBar);
                    } else if let Some(v) = vertical {
                        let mut corner = RECT { left: v.left, right: v.right, ..bar.rcScrollBar };
                        OffsetRect(&mut corner, -window.left, -window.top);
                        fill(dc, &corner, pal().bg);
                    }
                    paint(h, dc, window, bar, flag == WS_VSCROLL);
                }
            }
            if !printing {
                ReleaseDC(h, dc);
            }
        }
    }
    result
}

fn paint(h: HWND, dc: HDC, window: RECT, bar: SCROLLBARINFO, vertical: bool) {
    let mut r = bar.rcScrollBar;
    unsafe { OffsetRect(&mut r, -window.left, -window.top) };
    let p = pal();
    fill(dc, &r, p.bg);
    let mut info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_PAGE | SIF_RANGE, ..Default::default() };
    let axis = if vertical { SB_VERT } else { SB_HORZ };
    if unsafe { GetScrollInfo(h, axis, &mut info) } != 0 && info.nMax.abs_diff(info.nMin) < info.nPage.max(1) {
        return;
    }
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let (gutter, span) = if vertical { (width, height) } else { (height, width) };
    if bar.xyThumbTop < 0 || bar.xyThumbBottom <= bar.xyThumbTop || bar.xyThumbBottom > span {
        return;
    }
    let thickness = (gutter / 4).max(3);
    let inset = (gutter - thickness) / 2;
    if vertical {
        r.left += inset;
        r.right = r.left + thickness;
        r.bottom = r.top + bar.xyThumbBottom;
        r.top += bar.xyThumbTop;
    } else {
        r.top += inset;
        r.bottom = r.top + thickness;
        r.right = r.left + bar.xyThumbBottom;
        r.left += bar.xyThumbTop;
    }
    unsafe { winrust_common::dialog::control_face(dc, r, thickness / 2, p.dim, p.dim) }
}
