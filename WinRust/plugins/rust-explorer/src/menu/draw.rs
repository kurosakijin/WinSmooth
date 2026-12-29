//! Owner-draw menu measuring, painting, and native popup window framing.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{bitmap_info, chrome, metrics, row_for, parts, sc};
use super::pal;
use crate::ui::{fill_flat, fill_rect_solid, ui_face};
use std::ptr;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Controls::*, WindowsAndMessaging::*}};

fn font(px: i32, weight: i32, face: &str) -> isize { crate::ui::font_px(sc(px), weight, face) }

/// Windows can leave the shared menu DC in OPAQUE / black-background state during a partial
/// redraw (when a submenu opens). Reset it before every DrawTextW to avoid black boxes.
unsafe fn draw_text_w(dc: HDC, chars: &[u16], r: RECT, color: u32, flags: u32) {
    if chars.is_empty() { return; }
    SetBkMode(dc, TRANSPARENT as i32);
    SetBkColor(dc, pal().bg);
    SetTextColor(dc, color);
    let mut rc = r;
    DrawTextW(dc, chars.as_ptr(), chars.len() as i32, &mut rc, flags | DT_SINGLELINE | DT_VCENTER);
}

pub(super) unsafe fn draw_text_str(dc: HDC, s: &str, r: RECT, color: u32, flags: u32) {
    if s.is_empty() { return; }
    let wide: Vec<u16> = s.encode_utf16().collect();
    draw_text_w(dc, &wide, r, color, flags | DT_NOPREFIX | DT_END_ELLIPSIS);
}

unsafe fn bitmap_icon(dc: HDC, bitmap: HBITMAP, r: RECT, icon_px: i32) {
    let Some(b) = bitmap_info(bitmap) else { return };
    let src = CreateCompatibleDC(dc);
    let old = SelectObject(src, bitmap);
    let k = (icon_px as f32 / b.bmWidth.max(1) as f32).min(icon_px as f32 / b.bmHeight.max(1) as f32);
    let (w, h) = ((b.bmWidth as f32 * k).round().max(1.0) as i32,
                  (b.bmHeight as f32 * k).round().max(1.0) as i32);
    let (x, y) = ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2);
    if b.bmBitsPixel == 32 {
        AlphaBlend(dc, x, y, w, h, src, 0, 0, b.bmWidth, b.bmHeight, BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8,
        });
    } else {
        StretchBlt(dc, x, y, w, h, src, 0, 0, b.bmWidth, b.bmHeight, SRCCOPY);
    }
    SelectObject(src, old);
    DeleteDC(src);
}

unsafe fn label_width(dc: HDC, chars: &[u16]) -> i32 {
    let mut bounds = RECT::default();
    DrawTextW(dc, chars.as_ptr(), chars.len() as i32, &mut bounds, DT_CALCRECT | DT_SINGLELINE);
    bounds.right
}

const MENU_CLASS: [u16; 6] = [0x23, 0x33, 0x32, 0x37, 0x36, 0x38]; // "#32768", the popup menu window class

use windows_sys::Win32::{
    Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE},
    System::Threading::GetCurrentThreadId,
    UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
};

pub(crate) struct PopupScope(HHOOK);

impl Drop for PopupScope {
    fn drop(&mut self) {
        if !self.0.is_null() { unsafe { UnhookWindowsHookEx(self.0); } }
    }
}

// Scope the callback to this thread's menu loop, including submenus created lazily by extensions.
pub(crate) unsafe fn popup_scope() -> PopupScope {
    PopupScope(SetWindowsHookExW(WH_CALLWNDPROC, Some(before_popup), ptr::null_mut(), GetCurrentThreadId()))
}

pub(crate) unsafe fn edit_scope(msg: u32) -> Option<PopupScope> {
    if msg != WM_CONTEXTMENU { return None; }
    super::colors::refresh();
    Some(popup_scope())
}

unsafe extern "system" fn before_popup(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && lp != 0 {
        let msg = &*(lp as *const CWPSTRUCT);
        if msg.message == WM_CREATE {
            let mut class = [0u16; 8];
            if GetClassNameW(msg.hwnd, class.as_mut_ptr(), 8) == 6 && class[..6] == MENU_CLASS {
                let dark = i32::from(!pal().light && !pal().contrast);
                DwmSetWindowAttribute(msg.hwnd, DWMWA_TRANSITIONS_FORCEDISABLED as u32, (&1i32 as *const i32).cast(), 4);
                DwmSetWindowAttribute(msg.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&dark as *const i32).cast(), 4);
                SetWindowSubclass(msg.hwnd, Some(popup_proc), 1, 0);
            }
        }
    }
    CallNextHookEx(ptr::null_mut(), code, wp, lp)
}

unsafe extern "system" fn popup_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, previous_size: usize) -> LRESULT {
    match msg {
        m if m == winrust_common::style::msg() => {
            super::colors::refresh();
            RedrawWindow(h, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME);
            return 0;
        }
        WM_ERASEBKGND if wp != 0 => {
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            fill_rect_solid(wp as HDC, &r, pal().bg);
            return 1;
        }
        WM_WINDOWPOSCHANGING if lp != 0 => {
            let pos = &*(lp as *const WINDOWPOS);
            let size = (pos.cx as usize) << 16 | pos.cy as usize;
            if pos.flags & SWP_NOSIZE == 0 && pos.cx >= 8 && pos.cy >= 8 && size != previous_size {
                SetWindowSubclass(h, Some(popup_proc), id, size);
                chrome::trim(h, pos.cx, pos.cy);
            }
        }
        WM_NCDESTROY => { RemoveWindowSubclass(h, Some(popup_proc), id); }
        _ => {}
    }
    DefSubclassProc(h, msg, wp, lp)
}

/// WM_MEASUREITEM / WM_DRAWITEM for our items; false: an extension or the default window proc owns it.
pub unsafe fn message(h: HWND, msg: u32, lp: LPARAM) -> bool {
    let m = metrics();
    if msg == WM_MEASUREITEM {
        let mi = &mut *(lp as *mut MEASUREITEMSTRUCT);
        let Some(e) = row_for(mi.CtlType, mi.itemData, mi.itemID, ptr::null_mut()) else { return false };
        if mi.itemID == super::strip::ID as u32 && !e.shell {
            (mi.itemWidth,mi.itemHeight) = (super::strip::width() as u32, sc(52) as u32);
            return true;
        }
        if chrome::is_pad(e) {
            (mi.itemWidth, mi.itemHeight) = (0, chrome::pad_height());
            return true;
        }
        if e.sep {
            (mi.itemWidth, mi.itemHeight) = (0, m.sep_height as u32);
            return true;
        }
        if let Some(width) = e.width {
            (mi.itemWidth, mi.itemHeight) = (sc(width) as u32, m.row_height as u32);
            return true;
        }
        let dc = GetDC(h);
        let f = font(14, if e.default { 600 } else { 400 }, ui_face()) as HFONT;
        let old = SelectObject(dc, f);
        let (label, shortcut) = parts(e);
        let hint = if shortcut.is_empty() { 0 } else { sc(24) + label_width(dc, shortcut) };
        let width = if e.shell {
            label_width(dc, label) + hint
        } else {
            let mut extent = SIZE::default();
            GetTextExtentPoint32W(dc, label.as_ptr(), label.len() as i32, &mut extent);
            extent.cx + hint
        };
        SelectObject(dc, old);
        DeleteObject(f);
        ReleaseDC(h, dc);
        let overhead = m.text_offset + m.content_margin + m.icon_px;
        (mi.itemWidth, mi.itemHeight) = ((width + overhead).max(sc(223)) as u32, m.row_height as u32);
        return true;
    }
    let di = &*(lp as *const DRAWITEMSTRUCT);
    let Some(e) = row_for(di.CtlType, di.itemData, di.itemID, di.hwndItem as HMENU) else { return false };
    let (dc, r) = (di.hDC, di.rcItem);
    let saved = SaveDC(dc);
    SetBkMode(dc, TRANSPARENT as i32);
    SetBkColor(dc, pal().bg);
    fill_rect_solid(dc, &r, pal().bg);
    if chrome::is_pad(e) { RestoreDC(dc, saved); return true; }
    if e.sep {
        let y = (r.top + r.bottom) / 2;
        fill_rect_solid(dc, &RECT { left: r.left + m.sep_inset, top: y, right: r.right - m.sep_inset, bottom: y + 1 }, pal().line);
        RestoreDC(dc, saved);
        SetBkMode(dc, TRANSPARENT as i32);
        SetBkColor(dc, pal().bg);
        return true;
    }
    if di.itemID == super::strip::ID as u32 && !e.shell {
        super::strip::draw(dc,r,di.itemState & ODS_SELECTED != 0);
        RestoreDC(dc,saved);
        return true;
    }
    let selected = di.itemState & ODS_SELECTED != 0 && !e.off;
    let colors = pal().selected(selected);
    if selected {
        fill_flat(dc, RECT { left: r.left + m.outer_margin, top: r.top + sc(1), right: r.right - m.outer_margin, bottom: r.bottom - sc(1) }, colors.active, m.hover_radius.max(sc(14)));
    }
    let disabled = di.itemState & (ODS_GRAYED | ODS_DISABLED) != 0;
    let (label, shortcut) = parts(e);
    let f_txt = font(14, if e.default { 600 } else { 400 }, ui_face()) as HFONT;
    let f_glyph = crate::ui::font_px(m.glyph_px, 400, winrust_common::style::icon_face()) as HFONT;
    let old = SelectObject(dc, f_glyph);
    let ink = if e.off && !colors.contrast { winrust_common::style::mix(pal().bg, colors.dim, 0.55) } else { colors.text };
    let icon_cx = r.left + m.content_margin + m.icon_px / 2;
    let icon = RECT { left: icon_cx - m.icon_slot / 2, right: icon_cx + m.icon_slot / 2, ..r };
    let bitmap = e.icon.as_ref().map_or(e.bitmap, super::assets::Icon::bitmap);
    if !bitmap.is_null() { bitmap_icon(dc, bitmap, icon, m.icon_px); }
    else { draw_text_str(dc, e.glyph, icon, if e.off { ink } else { colors.dim }, DT_CENTER); }
    let right_cx = r.right - m.content_margin - m.icon_px / 2;
    let right = RECT { left: right_cx - m.right_slot / 2, right: right_cx + m.right_slot / 2, ..r };
    let checked = e.checked || di.itemState & ODS_CHECKED != 0;
    let checkmark = e.checkmarks[checked as usize];
    if !checkmark.is_null() {
        let target = if !bitmap.is_null() && !e.sub && shortcut.is_empty() { right } else { icon };
        bitmap_icon(dc, checkmark, target, m.icon_px);
    } else if checked {
        draw_text_str(dc, "\u{E73E}", if e.sub || !shortcut.is_empty() { icon } else { right }, colors.accent, DT_CENTER);
    }
    if e.sub { draw_text_str(dc, "\u{E76C}", right, colors.dim, DT_CENTER); }

    SelectObject(dc, f_txt);
    let mut bounds = RECT { left: r.left + m.text_offset, right: r.right - m.content_margin - m.icon_px, ..r };
    if !shortcut.is_empty() {
        draw_text_w(dc, shortcut, bounds, colors.dim, DT_RIGHT | DT_NOPREFIX);
        bounds.right -= label_width(dc, shortcut) + sc(12);
    }
    let text_color = if e.off { ink } else if disabled { colors.dim } else { colors.text };
    let prefix = if !e.shell { DT_NOPREFIX } else if di.itemState & ODS_NOACCEL != 0 { DT_HIDEPREFIX } else { 0 };
    draw_text_w(dc, label, bounds, text_color, DT_END_ELLIPSIS | prefix);
    SelectObject(dc, old);
    DeleteObject(f_txt);
    DeleteObject(f_glyph);
    RestoreDC(dc, saved);
    SetBkMode(dc, TRANSPARENT as i32);
    SetBkColor(dc, pal().bg);
    if e.sub {
        ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom); // keeps the system from painting its own arrow over ours
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_text_w_enforces_transparent_background_even_when_dc_was_opaque() {
        unsafe {
            let screen = GetDC(ptr::null_mut());
            let dc = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, 96, 32);
            ReleaseDC(ptr::null_mut(), screen);
            assert!(!dc.is_null() && !bmp.is_null());
            let old_bmp = SelectObject(dc, bmp);
            let f = crate::ui::font_px(14, 400, "Segoe UI") as HFONT;
            let old_font = SelectObject(dc, f);

            // Paint a distinct non-black fill, then sabotage the DC with OPAQUE + black background color
            // (reproducing the submenu partial-repaint failure mode).
            let bg = 0x0044_6688u32;
            fill_rect_solid(dc, &RECT { left: 0, top: 0, right: 96, bottom: 32 }, bg);
            SetBkMode(dc, OPAQUE as i32);
            SetBkColor(dc, 0x0000_0000);

            let label: Vec<u16> = "Copy".encode_utf16().collect();
            draw_text_w(dc, &label, RECT { left: 8, top: 0, right: 88, bottom: 32 }, 0x00FF_FFFF, DT_NOPREFIX);

            assert_eq!(GetBkMode(dc), TRANSPARENT as i32);
            // Corner pixels inside the text rect must retain the underlying fill rather than an opaque black box.
            assert_eq!(GetPixel(dc, 8, 2), bg);
            assert_eq!(GetPixel(dc, 84, 29), bg);

            SelectObject(dc, old_font);
            DeleteObject(f);
            SelectObject(dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }
}
