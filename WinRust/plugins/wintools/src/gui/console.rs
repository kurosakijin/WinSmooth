use super::*;
use crate::draw;
use winrust_common::{style::{self, pal}, t};

const ACTIONS: i32 = 701;
const REFRESH: i32 = 702;
pub const COPY: usize = 703;
pub const SWITCH: usize = 704;
pub const GROUP: i32 = 705;
const MENU: *const u16 = windows_sys::w!("WinSmoothActions");
const LINE: u32 = DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;

fn severity(dc: HDC, at: RECT, level: usize) {
    let (symbol, color) = match level {
        0 => ("\u{EA39}", style::BAD),
        1 => ("\u{E7BA}", style::WARN),
        _ => ("\u{E946}", pal().accent),
    };
    draw::glyph(dc, symbol, at, color, 12);
}

#[derive(Clone,Copy)]
pub enum Report {
    Devices(HIMAGELIST),
    Events,
    Registry,
    Disks,
}

pub fn report(lp: LPARAM, kind: Report) -> LRESULT {
    let c = unsafe { &*(lp as *const NMCUSTOMDRAW) };
    let list = c.hdr.hwndFrom;
    let p = pal();
    let (width, height) = client(list);
    if style::high_contrast() { return CDRF_DODEFAULT as _; }
    match c.dwDrawStage {
        CDDS_PREPAINT => return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as _,
        CDDS_POSTPAINT => {
            let count = send(list,LVM_GETITEMCOUNT,0,0);
            let mut last = RECT::default();
            if count > 0 {
                send(list,LVM_GETITEMRECT,(count-1) as usize,&mut last as *mut _ as isize);
            } else {
                last.bottom = client(send(list,LVM_GETHEADER,0,0) as HWND).1;
            }
            if last.bottom > 0 && last.bottom < height {
                draw::fill(c.hdc,&rect(0,last.bottom,width,height),p.bg);
            }
            return CDRF_DODEFAULT as _;
        }
        CDDS_ITEMPREPAINT => {}
        _ => return CDRF_DODEFAULT as _,
    }
    let index = c.dwItemSpec;
    let chosen = send(list,LVM_GETITEMSTATE,index,LVIS_SELECTED as isize) != 0;
    let hot = send(list,LVM_GETHOTITEM,0,0) == index as isize;
    let dc = c.hdc;
    let r = rect(0,c.rc.top,width,c.rc.bottom);
    draw::fill(dc,&r,p.bg);
    if chosen || hot {
        let fill = if chosen {style::mix(p.bg,p.accent,0.15)} else {p.hover};
        unsafe {
            winrust_common::dialog::control_face(dc,rect(0,r.top+1,width,r.bottom-1),px(5),fill,fill);
            if chosen {
                winrust_common::dialog::control_face(dc,rect(0,r.top+px(7),px(3),r.bottom-px(7)),px(2),p.accent,p.accent);
            }
        }
    }
    let mut item = LVITEMW { mask: LVIF_IMAGE, iItem:index as i32, ..Default::default() };
    send(list,LVM_GETITEMW,0,&mut item as *mut _ as isize);
    let mut x = c.rc.left;
    let font = draw::Font::new("Segoe UI",10,400);
    let columns = match kind {Report::Devices(_) => 2, Report::Events => 4, Report::Registry => 3, Report::Disks => 6};
    for column in 0..columns {
        let next = x + send(list,LVM_GETCOLUMNWIDTH,column,0) as i32;
        let mut cell = rect(x+px(7),r.top,next-px(5),r.bottom);
        if column == 0 && next-x >= px(32) {
            let slot = RECT{ right:cell.left+px(20), ..cell };
            if let Report::Devices(images) = kind {
                if images != 0 {
                    let (mut cx,mut cy) = (0,0);
                    unsafe {
                        ImageList_GetIconSize(images,&mut cx,&mut cy);
                        ImageList_Draw(images,item.iImage,dc,(slot.left+slot.right-cx)/2,(slot.top+slot.bottom-cy)/2,ILD_TRANSPARENT);
                    }
                }
            } else if matches!(kind,Report::Events) {
                severity(dc,slot,item.iImage as usize);
            } else {
                let glyph = if matches!(kind,Report::Registry) { "\u{E8A1}" } else { "\u{EDA2}" };
                draw::glyph(dc,glyph,slot,p.accent,11);
            }
            cell.left += px(28);
        }
        let mut buf = [0u16;512];
        item.iSubItem = column as i32;
        item.pszText = buf.as_mut_ptr();
        item.cchTextMax = buf.len() as i32;
        send(list,LVM_GETITEMTEXTW,index,&mut item as *mut _ as isize);
        if cell.right > cell.left {
            draw::text(dc,&from_w(&buf),cell,if column == 1 {p.dim} else {p.text},&font,LINE);
        }
        x = next;
    }
    if matches!(kind,Report::Devices(_)) && width-x >= px(16) {
        draw::glyph(dc,"\u{E76C}",rect(x,r.top,width,r.bottom),p.dim,9);
    }
    CDRF_SKIPDEFAULT as _
}

pub fn filter(control: HWND) {
    unsafe { SetWindowSubclass(control, Some(filter_proc), 71, 0); }
}

unsafe extern "system" fn filter_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let paint = |dc, r: RECT| {
        let p = pal();
        draw::fill(dc, &r, p.bg);
        let focus = unsafe { GetFocus() == h } || send(h,CB_GETDROPPEDSTATE,0,0) != 0;
        let arrow = RECT { left:r.right-px(24), ..r };
        draw::text(dc, &text(h), RECT { left:px(4),right:arrow.left,..r }, p.text, &draw::Font::new("Segoe UI",10,400), LINE);
        draw::glyph(dc, "\u{E70D}", arrow, if focus { p.accent } else { p.dim }, 8);
        if focus { draw::fill(dc, &RECT { top:r.bottom-px(2),..r },p.accent); }
    };
    match msg {
        WM_PAINT => { draw::paint(h, paint); 0 }
        WM_PRINTCLIENT if wp != 0 => {
            let (width,height) = client(h);
            paint(wp as HDC, rect(0,0,width,height)); 0
        }
        WM_ERASEBKGND => 1,
        _ => {
            let result = unsafe { DefSubclassProc(h,msg,wp,lp) };
            if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS | WM_KEYUP | CB_SETCURSEL | CB_SHOWDROPDOWN | WM_LBUTTONUP) { redraw(h); }
            result
        }
    }
}

pub fn actions(h: HWND) -> HMENU {
    unsafe { GetPropW(h, MENU) as HMENU }
}

pub fn frame_controls(h: HWND, content: &[HWND]) {
    unsafe {
        let bar = GetMenu(h);
        if !bar.is_null() && SetPropW(h, MENU, bar as _) != 0 && SetMenu(h, null_mut()) == 0 {
            RemovePropW(h, MENU);
        }
        for &item in content {
            let ex = GetWindowLongW(item, GWL_EXSTYLE) as u32;
            SetWindowLongW(item, GWL_EXSTYLE, (ex & !WS_EX_CLIENTEDGE) as i32);
            SetWindowPos(item, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
}

pub fn attach(h: HWND, content: &[HWND]) {
    frame_controls(h,content);
    for (id, label) in [(REFRESH, t!("Обновить", "Refresh")), (ACTIONS, t!("Действия", "Actions"))] {
        let b = ctl(h, "BUTTON", label, WS_TABSTOP, 0, id as usize);
        set_kind(b, KIND_COMMAND);
    }
    for (id, label) in [(COPY, t!("Копировать", "Copy")), (SWITCH, "XML")] {
        let b = ctl(h, "BUTTON", label, WS_TABSTOP, 0, id);
        set_kind(b, KIND_COMMAND);
    }
}

pub fn command(h: HWND, wp: usize, lp: isize, refresh: usize) -> bool {
    if lp == 0 || wp >> 16 != BN_CLICKED as usize { return false; }
    let id = (wp & 0xffff) as i32;
    if !matches!(id, REFRESH | ACTIONS) { return false; }
    unsafe {
        if GetDlgItem(h, id) != lp as HWND { return false; }
        if id == REFRESH {
            PostMessageW(h, WM_COMMAND, refresh, 0);
        } else {
            let mut at = RECT::default();
            GetWindowRect(lp as HWND, &mut at);
            let popup = GetSubMenu(actions(h), 0);
            if !popup.is_null() {
                crate::theme::menu_bg(popup);
                TrackPopupMenu(popup, TPM_RIGHTALIGN | TPM_NOANIMATION, at.right, at.bottom + px(5), 0, h, null());
            }
        }
    }
    true
}

pub fn detach(h: HWND) {
    unsafe {
        let bar = RemovePropW(h, MENU) as HMENU;
        if !bar.is_null() { DestroyMenu(bar); }
    }
}

pub fn redraw(h: HWND) {
    unsafe { InvalidateRect(h, null(), 0); }
}

pub fn minimum(lp: isize) {
    let m = unsafe { &mut *(lp as *mut MINMAXINFO) };
    m.ptMinTrackSize = POINT { x: px(470), y: px(460) };
}

pub struct Layout {
    first: RECT,
    second: RECT,
    filters: [RECT; 3],
    narrow: bool,
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT { left, top, right, bottom }
}

impl Layout {
    fn new(width: i32, height: i32, events: bool) -> Self {
        let (pad, gap, top) = (px(20), px(12), px(80));
        let (right, bottom) = (width - pad, height - pad);
        let narrow = width < px(720);
        let mut filters = [RECT::default(); 3];
        let (first, second) = if events {
            let row = px(36);
            let a = if narrow { width * 3 / 5 } else { width * 37 / 100 };
            let b = if narrow { right } else { width * 59 / 100 };
            let search = if narrow { top + row + gap } else { top };
            filters[0] = rect(pad, top, a - gap, top + row);
            filters[1] = rect(a, top, b, top + row);
            filters[2] = rect(if narrow { pad } else { b + gap }, search, right, search + row);
            let start = search + row + gap;
            let split = bottom - ((bottom - start) / 3).max(px(90));
            (rect(pad, start, right, split - gap), rect(pad, split, right, bottom))
        } else if narrow {
            let split = top + (bottom - top) * 53 / 100;
            (rect(pad, top, right, split - gap), rect(pad, split, right, bottom))
        } else {
            let split = (width * 41 / 100).min(px(510));
            (rect(pad, top, split - gap, bottom), rect(split, top, right, bottom))
        };
        Self { first, second, filters, narrow }
    }

    fn frame(h: HWND, events: bool) -> Self {
        let (width, height) = client(h);
        Self::new(width, height, events)
    }

    pub fn arrange(h: HWND, primary: HWND, details: HWND, filters: Option<[HWND; 3]>) {
        let layout = Self::frame(h, filters.is_some());
        let edge = layout.second.right;
        unsafe {
            place(GetDlgItem(h, REFRESH), edge - px(206), px(23), px(94), px(34));
            place(GetDlgItem(h, ACTIONS), edge - px(104), px(23), px(104), px(34));
        }
        for (control, r) in [(primary, layout.first), (details, layout.second)] {
            let offset = if control == details { px(56) } else { px(46) };
            place(control, r.left + px(14), r.top + offset, r.right-r.left-px(28), (r.bottom-r.top-offset-px(12)).max(1));
        }
        let r = layout.second;
        unsafe {
            place(GetDlgItem(h, COPY as i32), edge - px(92), r.top+px(8), px(80), px(30));
            place(GetDlgItem(h, SWITCH as i32), edge - px(169), r.top+px(8), px(69), px(30));
            let group = GetDlgItem(h, GROUP);
            if !group.is_null() {
                let width = r.right-r.left-px(28);
                place(group, r.left+px(14), r.top+px(54), width, (r.bottom-r.top-px(66)).max(1));
                let status = (width/3).clamp(px(112),px(184));
                send(group,LVM_SETCOLUMNWIDTH,0,(width-status-px(20)) as isize);
                send(group,LVM_SETCOLUMNWIDTH,1,status as isize);
            }
        }
        if let Some(fields) = filters {
            for (i, (&field, r)) in fields.iter().zip(layout.filters).enumerate() {
                let height = if i == 2 { px(22) } else { px(350) };
                let inset = px(if i == 2 { 34 } else { 8 });
                place(field, r.left + inset, r.top + px(if i == 2 { 7 } else { 6 }), r.right-r.left-inset-px(8), height);
            }
            let width = (layout.first.right - layout.first.left - px(46)).max(px(360));
            let fixed = if width < px(580) { [px(118), px(137), px(48)] } else { [px(128), px(178), px(78)] };
            for (column, span) in [fixed[0], fixed[1], width - fixed.iter().sum::<i32>(), fixed[2]].into_iter().enumerate() {
                send(primary, LVM_SETCOLUMNWIDTH, column, span as isize);
            }
        }
        redraw(h);
    }

    pub fn paint(h: HWND, levels: Option<[usize; 3]>, count: usize, sub: &str, selected: &str) {
        let events = levels.is_some();
        let layout = Self::frame(h, events);
        let p = pal();
        draw::paint(h, |dc, area| {
            draw::fill(dc, &area, draw::card());
            let x = px(20);
            let end = layout.second.right - px(215);
            let title = if events { t!("Просмотр событий", "Event Viewer") } else { t!("Диспетчер устройств", "Device Manager") };
            let label = if events { t!("События", "Events") } else { t!("Оборудование", "Hardware") };
            let details = if events { t!("Сведения о событии", "Event details") } else { t!("Сведения об устройстве", "Device details") };
            draw::icon(dc, x, px(22), px(36));
            let start = x + px(48);
            let title_face = draw::Font::new("Segoe UI", if layout.narrow { 13 } else { 16 }, 600);
            let caption = draw::Font::new("Segoe UI", 10, 400);
            let head = draw::Font::new("Segoe UI", 11, 600);
            draw::text(dc, title, rect(start, px(14), end, px(43)), p.text, &title_face, LINE);
            draw::text(dc, sub, rect(start, px(43), end, px(64)), p.dim, &caption, LINE);
            for (r, name, primary) in [(layout.first, label, true), (layout.second, if selected.is_empty() {details} else {selected}, false)] {
                unsafe { winrust_common::dialog::control_face(dc, r, px(8), p.bg, p.line); }
                let margin = if primary { 74 } else if unsafe {IsWindowVisible(GetDlgItem(h, SWITCH as i32))} != 0 { 178 } else { 100 };
                let band = rect(r.left+px(16), r.top, r.right-px(margin), r.top+px(if primary {40} else {46}));
                let glyph = match (events, primary) {
                    (true, true) => "\u{E9D5}", (true, false) => "\u{E8A1}",
                    (false, true) => "\u{E772}", (false, false) => "\u{E946}",
                };
                draw::glyph(dc, glyph, RECT{right:band.left+px(18),..band}, p.dim, 12);
                draw::text(dc, name, RECT{left:band.left+px(27),..band}, p.text, &head, LINE | DT_NOPREFIX);
                draw::fill(dc, &rect(r.left+1,band.bottom,r.right-1,band.bottom+1), p.line);
            }
            let r = layout.first;
            let count_box = rect(r.right-px(78),r.top,r.right-px(16),r.top+px(40));
            draw::text(dc, &count.to_string(), count_box, p.dim, &caption, LINE | DT_RIGHT);
            if let Some(levels) = levels {
                let icons = send(unsafe {GetDlgItem(h,2)}, LVM_GETIMAGELIST, LVSIL_SMALL as usize, 0);
                if icons != 0 {
                    let mut right = count_box.left - px(14);
                    for (i, total) in levels.iter().enumerate().rev() {
                        let left = right - px(65);
                        if left < r.left + px(130) { break; }
                        severity(dc,rect(left,r.top,left+px(18),r.top+px(40)),i);
                        draw::text(dc,&total.to_string(),rect(left+px(23),r.top,right,r.top+px(40)),p.dim,&caption,LINE);
                        right = left;
                    }
                    draw::fill(dc, &rect(count_box.left,r.top+px(12),count_box.left+1,r.top+px(28)),p.line);
                }
                for (i, field) in layout.filters.into_iter().enumerate() {
                    let fill = if i == 2 { winrust_common::style::card() } else { p.bg };
                    unsafe { winrust_common::dialog::control_face(dc, field, px(6), fill, p.line); }
                    if i == 2 {
                        draw::glyph(dc, "\u{E721}", RECT { right:field.left+px(34),..field }, p.dim, 10);
                    }
                }
            }
        });
    }
}

#[test]
fn narrow_filters_stack_without_covering_the_event_list() {
    for width in [470, 548, 719, 720, 940, 1920] {
        let layout = Layout::new(px(width), px(422), true);
        let [log, level, search] = layout.filters;
        assert!(log.right <= level.left);
        assert!(level.right <= search.left || level.bottom < search.top);
        assert!(search.bottom < layout.first.top);
        assert!(layout.first.bottom < layout.second.top);
        assert!(layout.first.bottom-layout.first.top >= px(90));
    }
}
