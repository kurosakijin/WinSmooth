//! Personalization shared by WinSmooth windows, native dialogs and popup menus.
#![allow(unsafe_op_in_unsafe_fn)]
mod message;
mod watch;
use message::{button_surface, icon_surface, message_surface};
use super::{Pal, high_contrast, mix, rgb, set_menu_theme};
use std::{cell::Cell, ptr::null_mut, sync::atomic::{AtomicU32, Ordering::Relaxed}, time::Instant};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::Threading::GetCurrentThreadId,
    UI::{Controls::SetWindowTheme, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Appearance {
    pub light: bool,
    accent: u32,
    pub(super) contrast: bool,
}

impl Appearance {
    fn read() -> Self {
        let accent = crate::reg::get_dword(r"HKCU\Software\Microsoft\Windows\DWM", "AccentColor")
            .unwrap_or(rgb(0, 120, 212)) & 0xffffff;
        Self { light: super::windows_looks::windows_is_light(), accent, contrast: high_contrast() }
    }

    pub(super) fn palette(self) -> Pal {
        if self.contrast {
            unsafe {
                let text = GetSysColor(COLOR_WINDOWTEXT);
                let active = GetSysColor(COLOR_HIGHLIGHT);
                return Pal { bg: GetSysColor(COLOR_WINDOW), line: text, hover: active, active,
                    accent: GetSysColor(COLOR_HOTLIGHT), text, dim: text };
            }
        }
        let (bg, text) = if self.light { (0xf3f3f3, 0x181818) } else { (0x202020, 0xf7f7f7) };
        let [r, g, b, _] = self.accent.to_le_bytes().map(u32::from);
        let brightness = (299 * r + 587 * g + 114 * b) / 1000;
        let accent = if self.light && brightness > 130 || !self.light && brightness < 155 {
            mix(self.accent, text, 0.52)
        } else { self.accent };
        Pal { bg, text, accent, line: mix(bg, text, 0.12), dim: mix(text, bg, 0.31),
            hover: mix(bg, text, 0.08), active: mix(bg, accent, if self.light { 0.15 } else { 0.24 }) }
    }
}

static EPOCH: AtomicU32 = AtomicU32::new(0);
thread_local! {
    static CURRENT: Cell<Option<(u32, Instant, Appearance)>> = const { Cell::new(None) };
    static DIALOGS_ONLY: Cell<bool> = const { Cell::new(false) };
    static MODE: Cell<Option<(bool, bool)>> = const { Cell::new(None) };
}

pub(super) fn invalidate() { EPOCH.fetch_add(1, Relaxed); }

pub(super) fn appearance() -> Appearance {
    let epoch = EPOCH.load(Relaxed);
    if let Some((version, time, look)) = CURRENT.get() && epoch == version && time.elapsed().as_secs() < 1 { return look; }
    let look = Appearance::read();
    CURRENT.set(Some((epoch, Instant::now(), look)));
    look
}

pub(super) fn refresh() -> bool {
    let old = CURRENT.get();
    let look = Appearance::read();
    let changed = old.is_none_or(|(_, _, last)| last != look);
    if changed { invalidate(); }
    CURRENT.set(Some((EPOCH.load(Relaxed), Instant::now(), look)));
    let mode = Some((look.light, look.contrast));
    if MODE.replace(mode) != mode && !DIALOGS_ONLY.get() { set_menu_theme(look.light); }
    changed
}

struct ThreadHook(HHOOK);
impl Drop for ThreadHook {
    fn drop(&mut self) {
        if !self.0.is_null() { unsafe { UnhookWindowsHookEx(self.0); } }
    }
}

/// Install once on the calling UI thread. Rust Explorer already owns the drawing of its menus.
pub fn dialogs_only() {
    DIALOGS_ONLY.set(true);
    install();
}

pub fn install() {
    thread_local! {
        static HOOK: ThreadHook = ThreadHook(unsafe {
            SetWindowsHookExW(WH_CALLWNDPROC, Some(before_window), null_mut(), GetCurrentThreadId())
        });
    }
    refresh();
    HOOK.with(|_| {});
    watch::start();
}

unsafe fn attribute(h: HWND, key: u32, value: u32) {
    DwmSetWindowAttribute(h, key, (&value as *const u32).cast(), 4);
}

pub fn menu_background() -> u32 {
    let look = appearance();
    if look.contrast { look.palette().bg } else if look.light { 0xf9f9f9 } else { 0x2c2c2c }
}

unsafe fn frame(h: HWND, menu: bool) {
    let look = appearance();
    attribute(h, DWMWA_TRANSITIONS_FORCEDISABLED as u32, u32::from(menu || look.contrast || !crate::motion::enabled()));
    attribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, u32::from(!look.light && !look.contrast));
    if menu && !look.contrast {
        attribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, DWMWCP_ROUND as u32);
        attribute(h, DWMWA_BORDER_COLOR as u32, if look.light { 0xd4d4d4 } else { 0x484848 });
    } else if !look.contrast {
        let p = look.palette();
        attribute(h, DWMWA_CAPTION_COLOR as u32, p.bg);
        attribute(h, DWMWA_TEXT_COLOR as u32, p.text);
    }
}

unsafe extern "system" fn before_window(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && lp != 0 {
        let m = &*(lp as *const CWPSTRUCT);
        if m.message == WM_CREATE {
            let atom = GetClassLongPtrW(m.hwnd, GCW_ATOM) as u16;
            if (atom == 32768 && !DIALOGS_ONLY.get()) || atom == 32770 {
                let menu = atom == 32768;
                refresh();
                frame(m.hwnd, menu);
                SetWindowSubclass(m.hwnd, Some(popup), 1, usize::from(menu));
            }
        } else if m.message == WM_NCACTIVATE && m.wParam!=0 && crate::motion::enabled() && !appearance().contrast {
            let flags=GetWindowLongW(m.hwnd,GWL_STYLE) as u32;
            if flags & (WS_CHILD | WS_CAPTION) == WS_CAPTION && GetWindowLongW(m.hwnd,GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_LAYERED)==0 {
                let mut border=0u32;
                if DwmGetWindowAttribute(m.hwnd,DWMWA_BORDER_COLOR as u32,(&mut border as *mut u32).cast(),4)>=0 && border==u32::MAX {
                    let now=windows_sys::Win32::System::SystemInformation::GetTickCount64() as usize;
                    if SetWindowSubclass(m.hwnd,Some(focus_border),0x57F3,now)!=0 {
                        crate::frames::next(m.hwnd,0x57F3);
                    }
                }
            }
        } else if m.message == super::msg() {
            refresh();
        } else if matches!(m.message, WM_DWMCOLORIZATIONCOLORCHANGED | WM_SYSCOLORCHANGE | WM_THEMECHANGED)
            || m.message == WM_SETTINGCHANGE && m.wParam == 0 {
            if GetWindowLongW(m.hwnd, GWL_STYLE) as u32 & WS_CHILD == 0 && refresh() {
                EnumThreadWindows(GetCurrentThreadId(), Some(restyle), 0);
            }
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

unsafe extern "system" fn focus_border(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, start:usize) -> LRESULT {
    let tick=msg==WM_TIMER && wp==id;
    if tick || msg==WM_NCDESTROY || (msg==WM_NCACTIVATE && wp==0) {
        let age=(windows_sys::Win32::System::SystemInformation::GetTickCount64() as usize).wrapping_sub(start);
        if tick && age<180 && crate::motion::enabled() && !appearance().contrast && IsWindowVisible(h)!=0 {
            let p=appearance().palette();
            let t=1.0-age as f32/180.0;
            attribute(h,DWMWA_BORDER_COLOR as u32,mix(p.line,p.accent,0.58*t*t));
            crate::frames::next(h,id);
        } else {
            attribute(h,DWMWA_BORDER_COLOR as u32,u32::MAX);
            RemoveWindowSubclass(h,Some(focus_border),id);
        }
        if tick {return 0;}
    }
    DefSubclassProc(h,msg,wp,lp)
}

unsafe extern "system" fn restyle(h: HWND, _: LPARAM) -> i32 {
    PostMessageW(h, super::msg(), 0, 0);
    InvalidateRect(h, std::ptr::null(), 0);
    1
}

unsafe extern "system" fn child(h: HWND, _: LPARAM) -> i32 {
    let mut buf = [0u16; 48];
    let n = GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32);
    let name = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    let look = appearance();
    let dark = !look.light && !look.contrast;
    let class = if !dark { windows_sys::w!("Explorer") } else if name.starts_with("ComboBox") {
        windows_sys::w!("DarkMode_CFD")
    } else { windows_sys::w!("DarkMode_Explorer") };
    match name.as_str() {
        "Button" | "Edit" | "ComboBox" | "ComboBoxEx32" | "SysLink" | "ToolbarWindow32"
        | "SysTreeView32" | "SysListView32" | "ListBox" | "ScrollBar" | "msctls_progress32" => {
            SetWindowTheme(h, class, std::ptr::null());
        }
        _ => {}
    }
    1
}

unsafe extern "system" fn popup(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, menu: usize) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(h, Some(popup), id);
        return DefSubclassProc(h, msg, wp, lp);
    }
    if menu == 0 && msg == WM_WINDOWPOSCHANGING && lp != 0
        && (*(lp as *const WINDOWPOS)).flags & SWP_SHOWWINDOW != 0 && IsWindowVisible(h) == 0
        && !appearance().light && !appearance().contrast && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CHILD == 0 {
        // A shell file picker can present its empty view before its first child paint.
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4) >= 0 && cloaked == 0 {
            let show = RegisterWindowMessageW(windows_sys::w!("WinSmooth.DialogFirstPaint"));
            if show != 0 && PostMessageW(h, show, 0, 0) != 0 && SetWindowSubclass(h, Some(first_paint), 3, show as usize) != 0 {
                attribute(h, DWMWA_CLOAK as u32, 1);
            }
        }
    }
    if (msg == WM_SHOWWINDOW && wp != 0) || msg == super::msg() {
        frame(h, menu != 0);
        if menu == 0 {
            EnumChildWindows(h, Some(child), 0);
            if msg == super::msg() {
                RedrawWindow(h, std::ptr::null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
            }
            // The standard message box draws a fixed white footer even in immersive dark mode.
            let text = GetDlgItem(h, 65535);
            let buttons = (IDOK..=IDCONTINUE).map(|n| GetDlgItem(h, n)).filter(|b| !b.is_null());
            if !text.is_null() && let Some(first) = buttons.clone().next() {
                SetWindowSubclass(h, Some(message_surface), 2, first as usize);
                for button in buttons {
                    SetWindowSubclass(button, Some(button_surface), 5, 0);
                }
                let icon = GetDlgItem(h, 20);
                if !icon.is_null() && GetWindowLongW(icon, GWL_STYLE) & 31 == 3 {
                    SetWindowSubclass(icon, Some(icon_surface), 4, 0);
                }
            }
        }
    }
    if !appearance().contrast {
        match msg {
            WM_ERASEBKGND if wp != 0 => {
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                let dc = wp as HDC;
                let color = if menu == 0 { appearance().palette().bg } else { menu_background() };
                let old = SetDCBrushColor(dc, color);
                FillRect(dc, &r, GetStockObject(DC_BRUSH));
                SetDCBrushColor(dc, old);
                return 1;
            }
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX if menu == 0 => {
                let p = appearance().palette();
                let field = matches!(msg, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX);
                let bg = if field { if appearance().light { 0xffffff } else { 0x303030 } } else { p.bg };
                let dc = wp as HDC;
                SetTextColor(dc, p.text);
                SetBkColor(dc, bg);
                SetDCBrushColor(dc, bg);
                return GetStockObject(DC_BRUSH) as LRESULT;
            }
            _ => {}
        }
    }
    DefSubclassProc(h, msg, wp, lp)
}

unsafe extern "system" fn first_paint(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, show: usize) -> LRESULT {
    if msg == show as u32 || msg == WM_NCDESTROY || (msg == WM_SHOWWINDOW && wp == 0) {
        RemoveWindowSubclass(h, Some(first_paint), id);
        if msg == show as u32 {
            RedrawWindow(h, std::ptr::null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW);
        }
        attribute(h, DWMWA_CLOAK as u32, 0);
        if msg == show as u32 { return 0; }
    }
    DefSubclassProc(h, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_colors_follow_mode_and_keep_accent_contrast() {
        for light in [false, true] {
            let color = |accent| Appearance { light, accent, contrast: false }.palette();
            let p = color(0x008844);
            assert_eq!(p.text < p.bg, light);
            assert_ne!(color(p.bg).accent, p.bg);
            assert_ne!(p.active, color(0x4477cc).active);
        }
    }
}
