#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use crate::ui::{fill_flat, ui_face, font_px};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

pub(super) const ID: usize = 0xa000;
pub(crate) type Tool = (u32, &'static str, &'static str);

#[derive(Default)]
struct Strip {
    menu: HMENU,
    tools: Vec<Tool>,
    hot: Option<usize>,
    picked: Option<i32>,
    selected: bool,
}

thread_local! {
    static STRIP: RefCell<Strip> = RefCell::new(Strip::default());
}

pub(crate) unsafe fn add(m: HMENU, tools: Vec<Tool>) {
    let names = tools.iter().map(|t|t.2).collect::<Vec<_>>().join(", ");
    item(m, ID, "", &names, false);
    STRIP.set(Strip { menu: m, tools, ..Strip::default() });
}

fn cell(r: RECT, count: usize, i: usize) -> RECT {
    let x = |n: usize| r.left + (r.right - r.left) * n as i32 / count as i32;
    RECT { left: x(i), right: x(i + 1), ..r }
}

fn at(r: RECT, count: usize, pt: POINT) -> Option<usize> {
    if pt.y < r.top || pt.y >= r.bottom { return None; }
    (0..count).find(|&i| {
        let b = cell(r,count,i);
        pt.x >= b.left && pt.x < b.right
    })
}

pub(super) fn width() -> i32 { STRIP.with_borrow(|s|sc((s.tools.len() as i32 * 55).max(284))) }

unsafe fn bounds(m: HMENU) -> Option<RECT> {
    let mut r = RECT::default();
    let pos = if GetMenuItemID(m,0) == ID as u32 { 0 } else { 1 };
    (GetMenuItemRect(ptr::null_mut(),m,pos,&mut r) != 0 && r.right > r.left).then_some(r)
}

pub(super) unsafe fn draw(dc: HDC, r: RECT, selected: bool) {
    let (tools, hot) = STRIP.with_borrow_mut(|s| {
        s.selected = selected;
        if !selected { s.hot = None; }
        if selected && s.hot.is_none() { s.hot = Some(0); }
        (s.tools.clone(),s.hot)
    });
    let icon = font_px(sc(17),400,winrust_common::style::icon_face()) as HFONT;
    let text = font_px(sc(12),400,ui_face()) as HFONT;
    let old = SelectObject(dc, icon);
    for (i,&(id,glyph,label)) in tools.iter().enumerate() {
        let b = cell(r,tools.len(),i);
        let active = selected && hot == Some(i);
        let colors = pal().selected(active);
        if active {
            fill_flat(dc,RECT{left:b.left+sc(2),right:b.right-sc(2),top:b.top+sc(3),bottom:b.bottom-sc(3)},pal().active,sc(6));
        }
        let color = if id == crate::MENU_DELETE && active && !colors.contrast { winrust_common::style::rgb(238,100,106) } else { colors.text };
        SelectObject(dc,icon);
        super::draw::draw_text_str(dc,glyph,RECT{top:b.top+sc(5),bottom:b.top+sc(31),..b},color,DT_CENTER|DT_NOPREFIX);
        SelectObject(dc,text);
        super::draw::draw_text_str(dc,label,RECT{top:b.top+sc(30),bottom:b.bottom-sc(4),..b},colors.text,DT_CENTER|DT_NOPREFIX|DT_END_ELLIPSIS);
    }
    SelectObject(dc,old);
    DeleteObject(icon);
    DeleteObject(text);
}

// Only the calling thread's native popup loop. The menu still owns capture, dismissal and vertical navigation.
unsafe extern "system" fn filter(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == 2 && lp != 0 {
        let msg = &*(lp as *const MSG);
        let (m, selected, count) = STRIP.with_borrow(|s|(s.menu,s.selected,s.tools.len()));
        if !m.is_null() && msg.message == WM_LBUTTONUP {
            let pos = MenuItemFromPoint(ptr::null_mut(), m, msg.pt);
            if pos >= 0 {
                let id = GetMenuItemID(m, pos);
                let state = GetMenuState(m, pos as u32, MF_BYPOSITION);
                let win = WindowFromPoint(msg.pt);
                if id != 0 && id != u32::MAX && state & (MF_HILITE | MF_DISABLED | MF_GRAYED | MF_SEPARATOR) == MF_HILITE
                    && GetWindowThreadProcessId(win, ptr::null_mut()) == GetCurrentThreadId()
                    && SendMessageW(win, 0x01e1, 0, 0) == m as isize {
                    let picked = if id == ID as u32 {
                        bounds(m).and_then(|r| at(r, count, msg.pt))
                            .and_then(|i| STRIP.with_borrow(|s| s.tools.get(i).map(|t| t.0 as i32)))
                    } else { Some(id as i32) };
                    if picked.is_some() && EndMenu() != 0 {
                        STRIP.with_borrow_mut(|s| s.picked = picked);
                        return 1;
                    }
                }
            }
        }
        if !m.is_null() && count != 0 && matches!(msg.message, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_KEYDOWN) {
            if let Some(r) = bounds(m) {
                let arrow = selected && msg.message == WM_KEYDOWN && matches!(msg.wParam, 0x25 | 0x27);
                let pos = at(r,count,msg.pt);
                let changed = STRIP.with_borrow_mut(|s| {
                    let previous = s.hot;
                    if arrow {
                        let step = if msg.wParam == 0x25 { count-1 } else { 1 };
                        s.hot = Some((s.hot.unwrap_or(0)+step)%count);
                       
                    } else if msg.message != WM_KEYDOWN {
                        s.hot = pos;
                       
                    }
                    previous != s.hot
                });
                if changed && (selected || pos.is_some()) {
                    let hw = WindowFromPoint(POINT{x:(r.left+r.right)/2,y:(r.top+r.bottom)/2});
                    let mut class = [0u16;10];
                    if GetClassNameW(hw,class.as_mut_ptr(),10) == 6 && class[..6] == [35,51,50,55,54,56] {
                        let mut area = r;
                        MapWindowPoints(ptr::null_mut(),hw,(&raw mut area).cast(),2);
                        InvalidateRect(hw,&area,0);
                    }
                }
                if arrow { return 1; }
            }
        }
    }
    CallNextHookEx(ptr::null_mut(),code,wp,lp)
}

pub(super) unsafe fn track(m: HMENU, f: impl FnOnce()->i32) -> i32 {
    if !STRIP.with_borrow(|s|s.menu == m) {
        if GetMenuState(m, crate::MENU_MORE, MF_BYCOMMAND) == u32::MAX { return f(); }
        STRIP.set(Strip { menu: m, ..Strip::default() });
    }
    let hook = SetWindowsHookExW(WH_MSGFILTER, Some(filter), ptr::null_mut(), GetCurrentThreadId());
    let id = f();
    if !hook.is_null() { UnhookWindowsHookEx(hook); }
    let s = STRIP.take();
    if let Some(picked) = s.picked { return picked; }
    if id as usize != ID { return id; }
    if hook.is_null() { return 0; }
    s.hot.and_then(|i|s.tools.get(i)).map_or(0,|t|t.0 as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_pixel_in_the_strip_has_one_owner() {
        let r = RECT{left:-100,top:-50,right:237,bottom:10};
        for n in 3..=6 {
            for x in r.left..r.right {
                let i = at(r,n,POINT{x,y:0}).unwrap();
                let b = cell(r,n,i);
                assert!(b.left <= x && x < b.right);
            }
            assert_eq!(at(r,n,POINT{x:r.right,y:0}),None);
        }
    }
}
