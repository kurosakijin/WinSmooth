use super::{wide, HWND, RECT};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    Graphics::{Dwm::*, Gdi::*},
    UI::{Controls::*, HiDpi::{GetDpiForWindow, GetDpiForSystem}, WindowsAndMessaging::*},
};
use winrust_common::{style::{self, mix, pal}, t};

const ICONS: [&str; 7] = ["\u{E8B7}", "\u{E70F}", "\u{E9D9}", "\u{E713}", "\u{E8A9}", "\u{E756}", "\u{E896}"];

fn px(h: HWND, n: i32) -> i32 {
    let dpi = unsafe { if h.is_null() { GetDpiForSystem() } else { GetDpiForWindow(h) } };
    (n * dpi.max(96) as i32 + 48) / 96
}

pub fn dimensions() -> (i32, i32) {
    (px(null_mut(), 630), px(null_mut(), 464))
}

const APP_ICON: *const u16 = windows_sys::w!("WinSmoothToolIcon");

pub fn window_icon(h: HWND, setup: HWND) {
    unsafe {
        let icon = GetPropW(setup, APP_ICON);
        if !icon.is_null() {
            SendMessageW(h,WM_SETICON,ICON_SMALL as usize,icon as isize);
            SendMessageW(h,WM_SETICON,ICON_BIG as usize,icon as isize);
        }
    }
}

pub fn set_icon(b: HWND, file: &std::path::Path) {
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<_> = file.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let mut icon = null_mut();
        let n = windows_sys::Win32::UI::Shell::ExtractIconExW(path.as_ptr(),0,&mut icon,null_mut(),1);
        if n == 1 && !icon.is_null() && SetPropW(b,APP_ICON,icon) == 0 { DestroyIcon(icon); }
    }
}

pub fn theme(h: HWND) {
    unsafe {
        let dark = (!style::style().light()) as i32;
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&dark as *const i32).cast(), 4);
        RedrawWindow(h, null_mut(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}

fn positions(width: i32, height: i32, scale: impl Fn(i32) -> i32) -> [RECT; 7] {
    let pad = scale(20);
    let gap = scale(6);
    let top = scale(94);
    let available = height - top - pad - 3*gap;
    let col = (width - 2*pad - gap)/2;
    std::array::from_fn(|i| {
        let row = i as i32 / 2;
        let left = pad + i as i32 % 2 * (col + gap);
        RECT {
            left, right: if i == 6 { width - pad } else { left + col },
            top: top + row*gap + row*available/4,
            bottom: top + row*gap + (row+1)*available/4,
        }
    })
}

pub fn arrange(h: HWND) {
    unsafe {
        let mut area = RECT::default();
        GetClientRect(h, &mut area);
        for (i, r) in positions(area.right,area.bottom, |n| px(h,n)).into_iter().enumerate() {
            let b = GetDlgItem(h,100 + i as i32);
            if !b.is_null() { MoveWindow(b,r.left,r.top,r.right-r.left,r.bottom-r.top,1); }
        }
        InvalidateRect(h,null_mut(),0);
    }
}

fn fill(dc: HDC, r: RECT, color: u32, radius: i32) {
    unsafe {
        winrust_common::dialog::control_face(dc, r, radius / 2, color, color);
    }
}

fn text(dc: HDC, r: RECT, value: &str, ink: u32, size: i32, weight: i32, icon: bool) {
    let face = if icon { style::icon_face() } else { style::ui_face() };
    unsafe {
        let font = CreateFontW(-size,0,0,0,weight,0,0,0,DEFAULT_CHARSET as u32,0,0,CLEARTYPE_QUALITY as u32,0,wide(face).as_ptr());
        let old = SelectObject(dc,font);
        SetBkMode(dc,TRANSPARENT as i32);
        let align = if icon { DT_CENTER } else { DT_LEFT | DT_END_ELLIPSIS };
        winrust_common::dwrite::draw_text(dc,value,r,ink,align|DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX);
        SelectObject(dc,old);
        DeleteObject(font);
    }
}

pub fn paint(h: HWND) {
    let p = pal();
    let s = |x| px(h,x);
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(h,&mut ps);
        let mut r = RECT::default();
        GetClientRect(h,&mut r);
        fill(dc,r,p.bg,0);
        let title = if GetWindowLongPtrW(h,GWLP_USERDATA) != 0 { t!("Безопасный режим","Safe Mode") }
            else { t!("Восстановление","Recovery") };
        let label = t!("Выберите инструмент для восстановления рабочего стола.","Choose a tool to restore your desktop.");
        let icon = RECT {left:s(19),top:s(18),right:s(69),bottom:s(71)};
        text(dc,icon,"\u{E90F}",p.accent,s(34),400,true);
        r.left = s(80);
        r.top = s(14);
        r.bottom = s(46);
        text(dc,r,title,p.text,s(23),600,false);
        r.top = s(46);
        r.bottom = s(69);
        text(dc,r,label,p.dim,s(14),400,false);
        EndPaint(h,&ps);
    }
}

pub fn button(h: HWND, lp: LPARAM) -> LRESULT {
    let d = unsafe { &*(lp as *const DRAWITEMSTRUCT) };
    if !(100..107).contains(&d.CtlID) { return 0; }
    let id = (d.CtlID - 100) as usize;
    let p = pal();
    let dc = d.hDC;
    let s = |n| px(h,n);
    let disabled = d.itemState & ODS_DISABLED != 0;
    let hover = unsafe { GetPropW(d.hwndItem, windows_sys::w!("Hover")) as usize != 0 };
    let focused = d.itemState & ODS_FOCUS != 0;
    let back = if d.itemState & ODS_SELECTED != 0 { p.active }
        else if hover && !disabled { p.hover }
        else if disabled { p.bg } else { style::card() };
    let mut r = d.rcItem;
    fill(dc,r,p.bg,0);
    let border = if focused {p.accent} else if disabled {p.bg} else {p.line};
    unsafe { winrust_common::dialog::control_face(dc,r,s(7),back,border); }
    if id == 6 && !disabled {
        let mid = r.bottom/2;
        fill(dc,RECT{left:0,top:mid-s(10),right:s(3),bottom:mid+s(10)},p.accent,s(3));
    }
    let mut name = [0u16; 128];
    let len = unsafe { GetWindowTextW(d.hwndItem,name.as_mut_ptr(),name.len() as i32) };
    let ink = if disabled { mix(p.dim,back,0.35) } else { p.text };
    let icon = unsafe { GetPropW(d.hwndItem,APP_ICON) as HICON };
    let size = s(30);
    if icon.is_null() || disabled {
        text(dc, RECT {left:s(5),right:s(51),..r}, ICONS[id], if disabled {ink} else {p.accent},s(20),400,true);
    } else {
        unsafe { DrawIconEx(dc,s(13),(r.top+r.bottom-size)/2,icon,size,size,0,null_mut(),DI_NORMAL); }
    }
    let help = if disabled { t!("Не установлено","Not installed") } else { match id {
        0 => t!("Просмотр и копирование файлов","Browse and copy files"),
        1 => t!("Чтение журналов и заметок","Read logs and notes"),
        2 => t!("Проверка процессов","Inspect running processes"),
        3 => t!("Настройки системы","Change system settings"),
        4 => t!("Запуск панели WinSmooth","Launch the WinSmooth bar"),
        5 => t!("Запуск команд вручную","Run commands manually"),
        _ => t!("Обновление или удаление WinSmooth","Update components or remove WinSmooth"),
    }};
    let mid = (r.top+r.bottom)/2;
    r.left = s(57);
    r.right -= s(32);
    text(dc,RECT{top:mid-s(21),bottom:mid,..r}, &String::from_utf16_lossy(&name[..len as usize]),ink,s(14),600,false);
    text(dc,RECT{top:mid,bottom:mid+s(21),..r},help,p.dim,s(12),400,false);
    if !disabled {
        let glyph = if id == 6 { "\u{EA18}" } else { "\u{E8A7}" };
        text(dc,RECT{left:r.right-s(5),right:r.right+s(27),..r},glyph,if hover {p.accent} else {p.dim},s(if id == 6 {16} else {12}),400,true);
    }
    1
}

pub unsafe extern "system" fn hover(b: HWND,m: u32,w: WPARAM,l: LPARAM,_: usize,_: usize) -> LRESULT {
    use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, Shell::DefSubclassProc};
    unsafe {
        let key = windows_sys::w!("Hover");
        if m == WM_MOUSEMOVE && GetPropW(b,key).is_null() {
            let mut track = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags:TME_LEAVE, hwndTrack:b, dwHoverTime:0 };
            if TrackMouseEvent(&mut track) != 0 {
                SetPropW(b,key,b);
                InvalidateRect(b,null_mut(),0);
            }
        } else if m == 0x02a3 || m == WM_NCDESTROY {
            RemovePropW(b,key);
            if m == WM_NCDESTROY {
                let icon = RemovePropW(b, APP_ICON);
                if !icon.is_null() { DestroyIcon(icon); }
            }
            if m != WM_NCDESTROY { InvalidateRect(b,null_mut(),0); }
        }
        DefSubclassProc(b,m,w,l)
    }
}

#[test]
fn tools_fit_and_setup_spans_both_columns() {
    for scale in 1..=3 {
        let r = positions(570*scale,410*scale,|x| x*scale);
        for pair in r[..6].chunks_exact(2) {
            assert!(pair[0].right < pair[1].left);
            assert_eq!(pair[0].bottom,pair[1].bottom);
        }
        assert!(r[5].bottom < r[6].top);
        assert_eq!(r[6].left,r[0].left);
        assert_eq!(r[6].right,r[1].right);
        assert_eq!(r[6].bottom,390*scale);
    }
}
