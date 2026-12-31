//! Rows for app-owned Win32 popup menus. Windows still tracks navigation, focus and submenus.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{icon_face, mix, popups::{appearance, menu_background}, ui_face};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::*, HiDpi::GetDpiForWindow, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*},
};

fn command_icon(key: &str) -> &'static str {
    match key {
        "Ctrl+X" => "\u{E8C6}",
        "Ctrl+C" => "\u{E8C8}",
        "Ctrl+V" => "\u{E77F}",
        "Ctrl+A" => "\u{E8B3}",
        "Ctrl+Z" => "\u{E7A7}",
        "Ctrl+Y" => "\u{E7A6}",
        "Ctrl+F" => "\u{E721}",
        "Ctrl+N" => "\u{E8A5}",
        "Ctrl+O" => "\u{E8E5}",
        "Ctrl+H" => "\u{E8AB}",
        "Ctrl+G" => "\u{E8AD}",
        "Ctrl++" => "\u{E8A3}",
        "Ctrl+-" => "\u{E71F}",
        "F11" => "\u{E740}",
        "Ctrl+S" => "\u{E74E}",
        "Ctrl+Shift+S" => "\u{E792}",
        "Ctrl+P" => "\u{E749}",
        "Ctrl+W" => "\u{E711}",
        "Del" | "Delete" => "\u{E74D}",
        _ => "",
    }
}

fn scale(h: HWND) -> impl Fn(i32) -> i32 {
    let dpi = unsafe { GetDpiForWindow(h) } as i32;
    move |v| (v * dpi.max(96) + 48) / 96
}

unsafe fn text(dc: HDC, face: &str, size: i32, s: &str, r: RECT, color: u32, flags: u32) -> i32 {
    let face: Vec<u16> = face.encode_utf16().chain(Some(0)).collect();
    let font = CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as _, 0, 0, CLEARTYPE_QUALITY as _, 0, face.as_ptr());
    let old = SelectObject(dc, font);
    let flags = flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    #[cfg(feature = "dwrite")]
    let width = if flags & DT_CALCRECT != 0 {
        crate::dwrite::measure_text(dc, s, 0, flags & !DT_CALCRECT).0
    } else {
        crate::dwrite::draw_text(dc, s, r, color, flags);
        0
    };
    #[cfg(not(feature = "dwrite"))]
    let width = {
        let mut r = r;
        let chars: Vec<u16> = s.encode_utf16().collect();
        SetTextColor(dc, color);
        SetBkMode(dc, TRANSPARENT as i32);
        DrawTextW(dc, chars.as_ptr(), chars.len() as _, &mut r, flags);
        r.right - r.left
    };
    SelectObject(dc, old);
    DeleteObject(font);
    width
}

/// # Safety
/// Use the live menu owner and the matching WM_MEASUREITEM record on its UI thread.
pub unsafe fn measure(h: HWND, m: &mut MEASUREITEMSTRUCT, label: &str) {
    let px = scale(h);
    if label.is_empty() {
        m.itemWidth = 0;
        m.itemHeight = px(9) as u32;
        return;
    }
    let (name, key) = label.split_once('\t').unwrap_or((label, ""));
    let dc = GetDC(h);
    let face = ui_face();
    let width = text(dc, face, px(14), name, RECT::default(), 0, DT_CALCRECT);
    let hint = if key.is_empty() { 0 } else { text(dc, face, px(12), key, RECT::default(), 0, DT_CALCRECT) + px(36) };
    ReleaseDC(h, dc);
    m.itemWidth = (width + hint + px(57)).max(px(212)) as u32;
    m.itemHeight = px(34) as u32;
}

/// # Safety
/// The owner and the menu item's drawing context must remain valid during WM_DRAWITEM.
pub unsafe fn draw(h: HWND, d: &DRAWITEMSTRUCT, label: &str, radio: bool) {
    let px = scale(h);
    let look = appearance();
    let p = look.palette();
    let disabled = d.itemState & (ODS_DISABLED | ODS_GRAYED) != 0;
    let hot = !disabled && d.itemState & (ODS_SELECTED | ODS_HOTLIGHT) != 0;
    let bg = menu_background();
    let ink = if look.contrast && hot { GetSysColor(COLOR_HIGHLIGHTTEXT) }
        else if disabled { mix(bg, p.text, 0.4) } else { p.text };
    let (dc, r) = (d.hDC, d.rcItem);
    let saved = SaveDC(dc);
    SelectObject(dc, GetStockObject(DC_BRUSH));
    SelectObject(dc, GetStockObject(NULL_PEN));
    SetDCBrushColor(dc, bg);
    FillRect(dc, &r, GetStockObject(DC_BRUSH));
    if label.is_empty() {
        let mid = (r.top + r.bottom) / 2;
        SetDCBrushColor(dc, mix(bg, p.text, 0.12));
        FillRect(dc, &RECT { left: r.left + px(10), top: mid, right: r.right - px(10), bottom: mid + 1 }, GetStockObject(DC_BRUSH));
    } else {
        if hot {
            let item = RECT { left:r.left+px(4), top:r.top+px(2), right:r.right-px(4), bottom:r.bottom-px(2) };
            crate::dialog::control_face(dc,item,px(5),p.hover,p.hover);
        }
        let (name, key) = label.split_once('\t').unwrap_or((label, ""));
        let glyph = if d.itemState & ODS_CHECKED == 0 { command_icon(key) } else if radio { "\u{EA3B}" } else { "\u{E73E}" };
        if !glyph.is_empty() {
            let icon = RECT { left: r.left + px(11), right: r.left + px(31), ..r };
            text(dc, icon_face(), px(16), glyph, icon, ink, DT_CENTER);
        }
        let content = RECT { left: r.left + px(41), right: r.right - px(16), ..r };
        text(dc, ui_face(), px(14), name, content, ink, DT_LEFT);
        if !key.is_empty() {
            text(dc, ui_face(), px(12), key, content, if disabled || look.contrast { ink } else { p.dim }, DT_RIGHT);
        }
    }
    RestoreDC(dc, saved);
}

// The first three fields are the MSAA menu description read by screen readers.
#[repr(C)]
struct Row {
    signature: u32, len: u32, name: *const u16,
    wide: Vec<u16>, label: String, menu: HMENU, pos: u32, kind: u32, mnemonic: Option<char>,
}

unsafe fn collect(menu: HMENU, rows: &mut Vec<Row>) {
    for pos in 0..GetMenuItemCount(menu).max(0) as u32 {
        let mut info = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_DATA | MIIM_SUBMENU, ..Default::default() };
        if GetMenuItemInfoW(menu, pos, 1, &mut info) == 0 { continue; }
        if !info.hSubMenu.is_null() { collect(info.hSubMenu, rows); }
        if info.dwItemData != 0 || info.fType & (MFT_OWNERDRAW | MFT_BITMAP) != 0 { continue; }
        let n = GetMenuStringW(menu, pos, std::ptr::null_mut(), 0, MF_BYPOSITION);
        if n <= 0 && info.fType & MFT_SEPARATOR == 0 { continue; }
        let mut wide = vec![0; n as usize + 1];
        GetMenuStringW(menu, pos, wide.as_mut_ptr(), n + 1, MF_BYPOSITION);
        let raw = String::from_utf16_lossy(&wide[..n as usize]);
        let mnemonic = raw.strip_prefix('&').and_then(|s| s.chars().next());
        let label = raw.trim_start_matches('&').replace("&&", "&");
        rows.push(Row { signature: 0xaa0df00d, len: n as u32, name: wide.as_ptr(), wide,
            label, menu, pos, kind: info.fType, mnemonic });
    }
}

unsafe extern "system" fn owner(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, count: usize) -> LRESULT {
    let rows = std::slice::from_raw_parts(id as *const Row, count);
    let find = |data| rows.iter().find(|&row| std::ptr::from_ref(row) as usize == data);
    if msg == WM_MEASUREITEM && lp != 0 {
        let m = &mut *(lp as *mut MEASUREITEMSTRUCT);
        if m.CtlType == ODT_MENU && let Some(row) = find(m.itemData) {
            measure(h, m, &row.label);
            return 1;
        }
    } else if msg == WM_DRAWITEM && lp != 0 {
        let d = &*(lp as *const DRAWITEMSTRUCT);
        if d.CtlType == ODT_MENU && let Some(row) = find(d.itemData) {
            draw(h, d, &row.label, row.kind & MFT_RADIOCHECK != 0);
            return 1;
        }
    } else if msg == WM_MENUCHAR && let Some(key) = char::from_u32(wp as u16 as u32) {
        if let Some(row) = rows.iter().find(|r| r.menu == lp as HMENU && r.mnemonic.is_some_and(|c| c.eq_ignore_ascii_case(&key))) {
            return ((MNC_EXECUTE << 16) | row.pos) as LRESULT;
        }
    }
    DefSubclassProc(h, msg, wp, lp)
}

/// Track an application-created menu on its owner's thread. Leave shell extensions and native system menus alone.
///
/// # Safety
/// Keep the owner, menu and submenus alive until tracking and all menu callbacks return.
pub unsafe fn track(menu: HMENU, flags: u32, x: i32, y: i32, h: HWND) -> i32 {
    let show = || TrackPopupMenuEx(menu, flags | TPM_NOANIMATION, x, y, h, std::ptr::null());
    if appearance().contrast { return show(); }
    let mut rows = Vec::new();
    collect(menu, &mut rows);
    let id = rows.as_ptr() as usize;
    if rows.is_empty() || SetWindowSubclass(h, Some(owner), id, rows.len()) == 0 { return show(); }
    let brush = CreateSolidBrush(menu_background());
    let mut originals = Vec::new();
    for row in &rows {
        if originals.iter().any(|&(m, _)| m == row.menu) { continue; }
        let mut style = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_STYLE | MIM_BACKGROUND, ..Default::default() };
        if GetMenuInfo(row.menu, &mut style) != 0 {
            originals.push((row.menu, style));
            style.dwStyle |= MNS_NOCHECK;
            style.hbrBack = brush;
            SetMenuInfo(row.menu, &style);
        }
    }
    let set = |row: &Row, on| {
        let info = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_DATA,
            fType: if on { row.kind | MFT_OWNERDRAW } else { row.kind },
            dwItemData: if on { std::ptr::from_ref(row) as usize } else { 0 }, ..Default::default() };
        SetMenuItemInfoW(row.menu, row.pos, 1, &info);
    };
    for row in &rows { set(row, true); }
    let command = show();
    for row in &rows { set(row, false); }
    for (m, style) in originals { SetMenuInfo(m, &style); }
    DeleteObject(brush);
    RemoveWindowSubclass(h, Some(owner), id);
    command
}
