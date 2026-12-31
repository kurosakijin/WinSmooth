use super::{MENU, fill, label, strip, tab_cross, ui_font};
use crate::{draw, gui::*};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::Shell::DefSubclassProc,
};
use winrust_common::style::{self, pal};

pub(super) fn draw_menu(h: HWND, d: &DRAWITEMSTRUCT) {
    let (text, title) = MENU.with_borrow(|m| m.get(d.itemData).cloned()).unwrap_or_default();
    if !title {
        unsafe { style::commands::draw(h, d, &text, false) };
        return;
    }
    let p = pal();
    let hot = d.itemState & (ODS_SELECTED | ODS_HOTLIGHT) != 0;
    fill(d.hDC, &d.rcItem, if hot { p.hover } else { p.bg });
    let old = unsafe { SelectObject(d.hDC, ui_font()) };
    label(d.hDC, &text, d.rcItem, p.text, DT_CENTER);
    unsafe { SelectObject(d.hDC, old) };
}

pub(super) fn measure_menu(h: HWND, m: &mut MEASUREITEMSTRUCT) {
    let (text, title) = MENU.with_borrow(|v| v.get(m.itemData).cloned()).unwrap_or_default();
    if !title {
        unsafe { style::commands::measure(h, m, &text) };
        return;
    }
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, ui_font());
        let (width, height) = winrust_common::dwrite::measure_text(dc, &text, 0, DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        m.itemWidth = (width + px(16)) as u32;
        m.itemHeight = (height + px(8)) as u32;
    }
}

/// Push buttons are drawn whole; other custom-draw notifications are left to the control.
pub(super) fn draw_button(c: &NMCUSTOMDRAW) -> Option<LRESULT> {
    let mut name = [0u16; 16];
    unsafe { GetClassNameW(c.hdr.hwndFrom, name.as_mut_ptr(), 16) };
    if !from_w(&name).eq_ignore_ascii_case("button") || c.dwDrawStage != CDDS_PREPAINT {
        return None;
    }
    let p = pal();
    let h = c.hdr.hwndFrom;
    let kind = unsafe { GetPropW(h, w("wr-kind").as_ptr()) } as usize;
    let pressed = c.uItemState & CDIS_SELECTED != 0;
    let level = crate::anim::hover(h, c.uItemState & CDIS_HOT != 0);
    let active = !unsafe { GetPropW(h, w("wr-active").as_ptr()) }.is_null();
    let radius = if style::style().square() { 0 } else { px(16) };
    let mix = crate::anim::mix;
    let caption = text(h);
    unsafe { SelectObject(c.hdc, send(h, WM_GETFONT, 0, 0) as HFONT) };
    match kind {
        KIND_TOOL => {
            let id = unsafe {GetDlgCtrlID(h)} as usize;
            let base = p.bg;
            fill(c.hdc,&c.rc,base);
            let back = if pressed { p.active } else { mix(base,p.hover,level) };
            let edge = if c.uItemState & CDIS_FOCUS != 0 {p.accent} else {back};
            unsafe {winrust_common::dialog::control_face(c.hdc,c.rc,px(5),back,edge);}
            let mut body = c.rc;
            if id == tools::FIRST || id == tools::SECOND {
                body.right -= px(19);
                draw::glyph(c.hdc,"\u{E70D}",RECT{left:body.right-px(5),right:c.rc.right-px(7),..body},p.dim,8);
                if c.rc.right >= px(108) {
                    let glyph = if id == tools::FIRST {"\u{E700}"} else {"\u{E81C}"};
                    draw::glyph(c.hdc,glyph,RECT{left:px(4),right:px(29),..body},p.text,12);
                    body.left += px(22);
                }
            } else {
                body.left += px(22);
                let glyph = if id == tools::FIND {"\u{E721}"} else {"\u{E72C}"};
                draw::glyph(c.hdc,glyph,RECT{left:px(6),right:px(30),..body},p.text,11);
            }
            label(c.hdc,&caption,body,p.text,DT_CENTER|DT_END_ELLIPSIS);
        }
        KIND_NUMBER | KIND_OPERATOR => {
            fill(c.hdc,&c.rc,p.bg);
            let normal = if kind == KIND_NUMBER {mix(style::card(),p.text,0.07)} else {style::card()};
            let back = if pressed {p.active} else {mix(normal,p.hover,level)};
            let edge = if c.uItemState & CDIS_FOCUS != 0 {p.accent} else {p.line};
            unsafe {winrust_common::dialog::control_face(c.hdc,c.rc,px(5),back,edge);}
            let font = draw::Font::new("Segoe UI",if kind==KIND_NUMBER {15} else {13},if kind==KIND_NUMBER {600} else {400});
            draw::text(c.hdc,&caption,c.rc,p.text,&font,DT_CENTER|DT_VCENTER|DT_SINGLELINE|DT_NOPREFIX);
        }
        KIND_COMMAND => {
            let base = draw::card();
            let border = if c.uItemState & CDIS_FOCUS != 0 { p.accent } else { p.line };
            fill(c.hdc, &c.rc, base);
            let face = if pressed { p.active } else { mix(p.bg, p.hover, level) };
            unsafe { winrust_common::dialog::control_face(c.hdc, c.rc, px(6), face, border); }
            let id = unsafe { GetDlgCtrlID(h) };
            if id == console::SWITCH as i32 {
                label(c.hdc, &caption, c.rc, p.text, DT_CENTER | DT_END_ELLIPSIS);
                return Some(CDRF_SKIPDEFAULT as isize);
            }
            let refresh = id != 701;
            let r = if refresh { RECT { right: px(31), ..c.rc } } else { RECT { left: c.rc.right-px(28), ..c.rc } };
            let glyph = if id == console::COPY as i32 { "\u{E8C8}" } else if refresh { "\u{E72C}" } else { "\u{E70D}" };
            draw::glyph(c.hdc, glyph, r, p.text, if refresh { 10 } else { 8 });
            let body = if refresh { RECT { left: px(23), ..c.rc } } else { RECT { right: r.left+px(6), ..c.rc } };
            label(c.hdc, &caption, body, p.text, DT_CENTER | DT_END_ELLIPSIS);
        }
        KIND_TAB => {
            let s = strip();
            fill(c.hdc, &c.rc, s);
            if active {
                draw::round(c.hdc, &c.rc, px(8), super::pad_bar(), None);
                fill(c.hdc, &RECT { top: c.rc.bottom - px(9), ..c.rc }, super::pad_bar());
            } else if level > 0.0 {
                draw::round(c.hdc, &RECT { bottom: c.rc.bottom - px(3), ..c.rc }, px(6), mix(s, p.hover, level), None);
            } else {
                fill(c.hdc, &RECT { left: c.rc.right - 1, top: px(8), bottom: c.rc.bottom - px(9), ..c.rc }, p.line);
            }
            let ink = if active { p.text } else { mix(p.dim, p.text, level) };
            let cross = tab_cross(c.rc.right - c.rc.left, active);
            let dirty = caption.starts_with("● ");
            let close = cross && (active || level > 0.0);
            let r = RECT { left: c.rc.left + px(9), right: c.rc.right - px(if close || dirty { 32 } else { 7 }), ..c.rc };
            draw::text(c.hdc, caption.trim_start_matches("● "), r, ink, &draw::Font::new("Segoe UI", 9, if active { 600 } else { 400 }), DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            if close {
                draw::glyph(c.hdc, "\u{E8BB}", RECT { left: c.rc.right - px(30), right: c.rc.right - px(8), ..c.rc }, p.dim, 7);
            } else if dirty {
                draw::round(c.hdc, &RECT { left: c.rc.right - px(23), right: c.rc.right - px(17), top: c.rc.bottom/2-px(3), bottom: c.rc.bottom/2+px(3) }, px(3), p.dim, None);
            }
        }
        KIND_ICON => {
            let id = unsafe { GetDlgCtrlID(h) };
            let cap = (101..=103).contains(&id);
            let base = if cap || matches!(id, 90 | 113 | 114) { strip() } else { super::pad_bar() };
            fill(c.hdc, &c.rc, base);
            let t = if pressed { 1.0 } else { level };
            let hover = if id == 103 { 0x00231BC4 } else { p.hover };
            if t > 0.0 { draw::round(c.hdc, &c.rc, if cap { 0 } else { px(5) }, mix(base, hover, t), None); }
            let ink = if id == 103 && t > 0.45 { 0xffffff } else { p.text };
            let split = matches!(id, 104 | 105 | 110);
            let r = RECT { right: c.rc.right - if split { px(17) } else { 0 }, ..c.rc };
            if split { draw::glyph(c.hdc, "\u{E70D}", RECT { left: r.right-px(5), right: c.rc.right-px(4), ..r }, ink, 7); }
            let glyph = match id {
                90 => "\u{E710}",
                104 => "H1", 105 => "\u{E8FD}", 106 => "\u{E8DD}", 107 => "\u{E8DB}", 108 => "\u{EDE0}",
                109 => "\u{E71B}", 110 => "\u{E80A}", 111 => "\u{E75C}", 112 => "\u{E713}",
                113 => "\u{E76B}", 114 => "\u{E76C}", 115 => "\u{E712}", _ => &caption,
            };
            if id == 104 { label(c.hdc, glyph, r, ink, DT_CENTER); }
            else { draw::glyph(c.hdc, glyph, r, ink, if cap || matches!(id, 90 | 113 | 114) { 8 } else { 10 }); }
        }
        KIND_FLAT | KIND_FLAT_STRIP => {
            let base = if kind == KIND_FLAT_STRIP { strip() } else if !unsafe { GetPropW(GetParent(h), w("wr-strip").as_ptr()) }.is_null() { super::pad_bar() } else { p.bg };
            fill(c.hdc, &c.rc, base);
            let t = if pressed { 1.0 } else { level };
            if t > 0.0 {
                draw::round(c.hdc, &c.rc, radius, mix(base, p.hover, t), None);
            }
            let ink = if c.uItemState & CDIS_DISABLED != 0 { mix(p.bg, p.text, 0.35) } else { p.text };
            label(c.hdc, &caption, c.rc, ink, DT_CENTER | DT_NOPREFIX);
        }
        KIND_ACCENT => {
            fill(c.hdc, &c.rc, p.bg);
            let ink = draw::on(p.accent);
            let color = mix(p.accent, ink, if pressed { 0.25 } else { level * 0.14 });
            if caption == "=" {
                draw::round(c.hdc, &c.rc, px(10), color, None);
                draw::text(c.hdc,"=",c.rc,ink,&draw::Font::new("Segoe UI",15,600),DT_CENTER|DT_VCENTER|DT_SINGLELINE);
            } else {
                draw::round(c.hdc, &c.rc, radius, color, None);
                label(c.hdc, &caption, c.rc, ink, DT_CENTER | DT_NOPREFIX);
            }
        }
        _ => {
            let border = if c.uItemState & CDIS_FOCUS != 0 { p.accent } else { p.line };
            let back = if pressed || active { p.active } else { mix(style::card(), p.hover, level) };
            let border = if level > 0.0 { mix(border, p.accent, level * 0.6) } else { border };
            fill(c.hdc, &c.rc, p.bg);
            draw::round(c.hdc, &c.rc, radius, back, Some(border));
            label(c.hdc, &caption, c.rc, p.text, DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            if active {
                fill(c.hdc, &RECT { left: c.rc.left + px(8), right: c.rc.right - px(8), top: c.rc.bottom - px(3), bottom: c.rc.bottom - px(1) }, p.accent);
            }
        }
    }
    Some(CDRF_SKIPDEFAULT as LRESULT)
}

/// DarkMode_Explorer has no edge for an edit box or a list box and Windows draws a thick white one: this puts the grey line of the other boxes there.
pub(super) unsafe extern "system" fn edge_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    if msg == WM_NCPAINT && !style::style().light() && unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_CLIENTEDGE != 0 {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            OffsetRect(&mut r, -r.left, -r.top);
            let dc = GetWindowDC(h);
            let p = pal();
            let border = if style::style() == style::Style::Normal { style::mix(p.line, p.accent, 0.22) } else { p.line };
            for colour in [border, p.bg] {
                let b = CreateSolidBrush(colour);
                FrameRect(dc, &r, b);
                DeleteObject(b);
                InflateRect(&mut r, -1, -1);
            }
            ReleaseDC(h, dc);
        }
    }
    done
}

/// On the list view: its header reports custom draw to the list, not to the main window.
pub(super) unsafe extern "system" fn header_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_NOTIFY && unsafe { (*(lp as *const NMHDR)).code } == NM_CUSTOMDRAW {
        let c = unsafe { &*(lp as *const NMCUSTOMDRAW) };
        match c.dwDrawStage {
            CDDS_PREPAINT => {
                return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT;
            }
            // the header paints its own background right of the last column: cover it afterwards
            CDDS_POSTPAINT => {
                let mut r = c.rc;
                unsafe { GetClientRect(c.hdr.hwndFrom, &mut r) };
                for i in 0..send(c.hdr.hwndFrom, HDM_GETITEMCOUNT, 0, 0) {
                    let mut item: RECT = unsafe { std::mem::zeroed() };
                    send(c.hdr.hwndFrom, HDM_GETITEMRECT, i as usize, &mut item as *mut _ as isize);
                    r.left = r.left.max(item.right);
                }
                if r.left < r.right {
                    fill(c.hdc, &r, pal().bg);
                }
            }
            CDDS_ITEMPREPAINT => {
                let p = pal();
                let mut b = [0u16; 128];
                let mut it: HDITEMW = unsafe { std::mem::zeroed() };
                it.mask = HDI_TEXT | HDI_FORMAT;
                it.pszText = b.as_mut_ptr();
                it.cchTextMax = 128;
                send(c.hdr.hwndFrom, HDM_GETITEMW, c.dwItemSpec, &mut it as *mut _ as isize);
                fill(c.hdc, &c.rc, p.bg);
                fill(c.hdc, &RECT { left: c.rc.right - 1, ..c.rc }, p.line);
                fill(c.hdc, &RECT { top: c.rc.bottom - 1, ..c.rc }, p.line);
                let arrow = if it.fmt & HDF_SORTUP != 0 { "  ↑" } else if it.fmt & HDF_SORTDOWN != 0 { "  ↓" } else { "" };
                label(c.hdc, &(from_w(&b) + arrow), RECT { left: c.rc.left + px(6), ..c.rc }, p.dim, DT_LEFT | DT_END_ELLIPSIS);
                return CDRF_SKIPDEFAULT as LRESULT;
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

