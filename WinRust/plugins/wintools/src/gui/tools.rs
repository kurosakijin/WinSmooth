use super::*;
use crate::draw;
use winrust_common::{dialog::control_face, style::pal, t};

pub const FIRST: usize = 810;
pub const SECOND: usize = 811;
pub const REFRESH: usize = 812;
pub const FIND: usize = 813;
const LINE: u32 = DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;

pub fn button(h: HWND, id: usize, label: &str) {
    let b = ctl(h,"BUTTON",label,WS_TABSTOP,0,id);
    set_kind(b,KIND_TOOL);
}

pub fn handle(h: HWND, wp: usize, lp: isize, refresh: usize) -> bool {
    if lp == 0 || !(FIRST..=FIND).contains(&wp) || unsafe {GetDlgItem(h,wp as i32)} != lp as HWND { return false; }
    unsafe {
        if wp == REFRESH || wp == FIND {
            PostMessageW(h,WM_COMMAND,if wp == FIND {21} else {refresh},0);
        } else {
            let menu = GetSubMenu(console::actions(h),(wp-FIRST) as i32);
            if !menu.is_null() {
                let mut at = RECT::default();
                GetWindowRect(lp as HWND,&mut at);
                crate::theme::menu_bg(menu);
                TrackPopupMenu(menu,TPM_NOANIMATION | TPM_LEFTALIGN,at.left,at.bottom+px(4),0,h,null());
            }
        }
    }
    true
}

pub fn at(h: HWND, id: usize, x: i32, y: i32, width: i32) {
    place(unsafe {GetDlgItem(h,id as i32)},x,y,width,px(34));
}

pub fn setup(h: HWND, content: &[HWND], registry: bool) {
    console::frame_controls(h,content);
    let list = content[if registry {2} else {0}];
    if !winrust_common::style::high_contrast() {
        let rows = unsafe {ImageList_Create(px(16),px(31),ILC_COLOR32,1,1)};
        if rows != 0 { send(list,LVM_SETIMAGELIST,LVSIL_SMALL as usize,rows as isize); }
    }
    button(h,FIRST,if registry { t!("Файл","File") } else { t!("Действия","Actions") });
    if registry {
        button(h,SECOND,t!("Правка","Edit"));
        button(h,FIND,t!("Найти","Find"));
    }
    button(h,REFRESH,t!("Обновить","Refresh"));
    send(h,WM_SIZE,0,0);
}

pub fn arrange(h: HWND, width: i32, registry: bool) {
    let right = width-px(16);
    at(h,FIRST,px(14),px(10),px(if registry {78} else {108}));
    if registry {
        at(h,SECOND,px(94),px(10),px(84));
        at(h,FIND,right-px(196),px(10),px(90));
    }
    at(h,REFRESH,right-px(104),px(10),px(104));
    console::redraw(h);
}

pub fn pane(dc: HDC, r: RECT, icon: &str, title: &str) {
    let p = pal();
    unsafe {control_face(dc,r,px(8),p.bg,p.line);}
    let band = RECT{top:r.top,bottom:r.top+px(40),left:r.left+px(14),right:r.left+px(36)};
    draw::glyph(dc,icon,band,p.accent,12);
    draw::text(dc,title,RECT{left:band.right+px(8),right:r.right-px(10),..band},p.text,&draw::Font::new("Segoe UI",11,600),LINE);
    draw::fill(dc,&RECT{left:r.left+1,right:r.right-1,top:band.bottom,bottom:band.bottom+1},p.line);
}

pub fn surround(control: HWND, r: RECT) {
    place(control,r.left+px(10),r.top+px(46),(r.right-r.left-px(20)).max(1),(r.bottom-r.top-px(56)).max(1));
}

pub fn fit_column(list: HWND, column: usize, count: usize, minimum: i32) {
    let width = |i| send(list, LVM_GETCOLUMNWIDTH, i, 0) as i32;
    let fixed: i32 = (0..count).filter(|&i| i != column).map(width).sum();
    let span = (client(list).0 - fixed).max(px(minimum));
    if width(column) != span {
        send(list, LVM_SETCOLUMNWIDTH, column, span as isize);
    }
}
