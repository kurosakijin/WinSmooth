use super::*;
use crate::ui::{pal, sc};
use std::cell::Cell;
use windows_sys::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::{EnableWindow, SetActiveWindow}};
use winrust_common::style::mix;

pub(crate) const OPEN: usize = CHECKS + 1;
const TAB: usize = 10;
const BASE: usize = 20;
const DEFAULTS: usize = 40;
const APPLY: usize = 41;
const EVERYWHERE: usize = 42;
const RESET: usize = 43;
const HIDE: usize = 44;
const SCOPE: usize = 14;
const N: usize = SCOPE + 3;
type Flags = [bool; N];
const PAGES: [std::ops::Range<usize>; 3] = [0..4, 4..SCOPE, SCOPE..N];
thread_local! {
    static PAGE: Cell<usize> = const { Cell::new(1) };
    static CHOICE: Cell<Flags> = const { Cell::new([false; N]) };
    static BEFORE: Cell<Flags> = const { Cell::new([false; N]) };
}

fn title() -> &'static str { t!("Параметры папок", "Folder Options") }
pub(crate) unsafe fn append(m: HMENU) {
    unsafe { menu::item(m, OPEN, "\u{E713}", title(), false); }
}

fn labels() -> [&'static str; N] {
    [
        t!("Все папки в одном окне", "Open folders as tabs in one window"),
        t!("Папки сверху", "Show folders first"),
        t!("Открывать ZIP в другом приложении", "Open ZIP files with the default app"),
        ask_delete::label(),
        icons_only::label(), compact_label(), ui::checks::label(),
        t!("Показывать скрытые файлы и папки", "Show hidden files, folders and drives"),
        t!("Скрывать защищённые системные файлы", "Hide protected operating system files"),
        t!("Скрывать расширения файлов", "Hide file extensions except executable types"),
        t!("Предпросмотр при наведении", "Show preview on hover"),
        ui::fitted::label(), ui::nav_icons::label(), ui::smooth_scroll::label(),
        t!("Эта папка и вложенные папки", "Current folder and its subfolders"),
        t!("Текущий диск", "Current drive"), t!("Все диски", "All drives"),
    ]
}

fn scope_path() -> PathBuf { mixed_marker().with_file_name("search-scope") }
const SCOPES: [SearchScope; 3] = [SearchScope::Folder, SearchScope::Drive, SearchScope::All];
pub(crate) fn load_search() {
    let n = match fs::read_to_string(scope_path()).as_deref() { Ok("drive") => 1, Ok("all") => 2, _ => 0 };
    ui::set_search_scope(SCOPES[n]);
}

fn read() -> Flags {
    let scope = ui::search_scope();
    [
        single_marker().exists(), !mixed_marker().exists(), zip_default_app(), ask_delete::on(),
        icons_only::on(), compact::on(), ui::checks::on(), SHOW_HIDDEN.load(Relaxed), !SHOW_SYSTEM.load(Relaxed),
        HIDE_SUFFIX.load(Relaxed), !preview::is_off(), ui::fitted::on(), ui::nav_icons::on(), ui::smooth_scroll::on(),
        scope == SCOPES[0], scope == SCOPES[1], scope == SCOPES[2],
    ]
}

fn apply(owner: HWND) {
    let (old, new, now) = (BEFORE.get(), CHOICE.get(), read());
    let changed = |i: usize| old[i] != new[i] && now[i] != new[i];
    if changed(0) { flip_marker(&single_marker()); }
    if changed(1) { flip_marker(&mixed_marker()); }
    if changed(2) { flip_marker(&zip_default_marker()); }
    if changed(3) { ask_delete::flip(); }
    if changed(7) { toggle_show_hidden(); }
    if changed(8) { toggle_show_system(); }
    if changed(9) { flip_marker(&mixed_marker().with_file_name("hide-extensions")); load_suffix(); }
    for (i, id) in [(4, ICONS_ONLY), (5, COMPACT_VIEW), (6, CHECKS), (10, PREVIEW), (11, FIT_COLUMNS), (12, NAV_ICONS), (13, SMOOTH_SCROLL)] {
        if changed(i) { pick(owner, id); }
    }
    if old[SCOPE..] != new[SCOPE..] {
        let n = new[SCOPE..].iter().position(|&v| v).unwrap_or(0);
        let path = scope_path();
        if let Some(dir) = path.parent() { let _ = fs::create_dir_all(dir); }
        if fs::write(path, ["folder", "drive", "all"][n]).is_ok() {
            ui::set_search_scope(SCOPES[n]);
            if ui::asking() { update_search_hint(); }
            if let Some(q) = ui::search_query() { search(owner, &q); }
        }
    }
    if [1, 7, 8, 9].into_iter().any(changed) { reload_kept(owner); }
    BEFORE.set(read());
}

#[test]
fn options_change_only_the_current_page_until_apply() {
    let mut f = [false; N];
    f[0] = true;
    f[5] = true;
    let hidden = choose(f, 1, BASE+7);
    assert!(hidden[7] && !f[7]);
    let reset = choose(hidden, 1, DEFAULTS);
    assert!(reset[0] && !reset[5] && !reset[7] && reset[8]);
    let drive = choose(choose(reset, 2, DEFAULTS), 2, BASE+SCOPE+1);
    assert_eq!(&drive[SCOPE..], &[false, true, false]);
    assert_eq!(choose(drive, 1, BASE+SCOPE), drive);
}

fn choose(mut flags: Flags, page: usize, id: usize) -> Flags {
    if id == DEFAULTS {
        for i in PAGES[page].clone() {
            flags[i] = matches!(i, 1 | 8 | 10 | SCOPE);
        }
    } else if page == 1 && matches!(id, HIDE | 27) {
        flags[7] = id != HIDE;
    } else if let Some(i) = id.checked_sub(BASE).filter(|i| PAGES[page].contains(i)) {
        if i >= SCOPE { flags[SCOPE..].fill(false); flags[i] = true; }
        else { flags[i] = !flags[i]; }
    }
    flags
}

unsafe fn update(h: HWND) {
    unsafe {
        let (page, flags) = (PAGE.get(), CHOICE.get());
        for i in 0..N {
            let c = GetDlgItem(h, (BASE + i) as i32);
            ShowWindow(c, if PAGES[page].contains(&i) { SW_SHOWNA } else { SW_HIDE });
            EnableWindow(c, i32::from((i != 4 || !icons_only::locked()) && (i != 8 || flags[7])));
        }
        for id in [EVERYWHERE, RESET, HIDE] {
            ShowWindow(GetDlgItem(h, id as i32), if page == 1 { SW_SHOWNA } else { SW_HIDE });
        }
        EnableWindow(GetDlgItem(h, EVERYWHERE as i32), can_apply_all() as i32);
        EnableWindow(GetDlgItem(h, APPLY as i32), (BEFORE.get() != flags) as i32);
        RedrawWindow(h, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}

unsafe fn draw(d: &DRAWITEMSTRUCT) {
    unsafe {
        let (dc, mut r, id, p) = (d.hDC, d.rcItem, d.CtlID as usize, pal());
        let row = (BASE..BASE + N).contains(&id) || id == HIDE;
        let tab = (TAB..TAB + 3).contains(&id);
        let on = if id == HIDE { !CHOICE.get()[7] } else if row { CHOICE.get()[id-BASE] } else { id == PAGE.get() + TAB };
        let muted = d.itemState & ODS_DISABLED != 0;
        let hot = d.itemState & (ODS_FOCUS | ODS_SELECTED | ODS_HOTLIGHT) != 0;
        let fg = if muted { ui::off() } else { p.text };
        let field = if PAGE.get() == 1 && row { mix(p.bg,p.text,0.025) } else { p.bg };
        ui::fill_rect_solid(dc, &r, field);
        if tab {
            ui::fill_rect_solid(dc, &r, mix(p.bg, p.text, if on { 0.54 } else { 0.24 }));
            let mut inner = RECT { left: 1, top: 1, right: r.right-1, bottom: r.bottom-1 };
            if on { inner.bottom = r.bottom; }
            ui::fill_rect_solid(dc, &inner, if on { p.bg } else { mix(p.bg,p.text,if hot {0.11} else {0.04}) });
        } else if !row {
            ui::fill(dc, r, if (id == 1 || hot) && !muted { p.accent } else { mix(p.bg,p.text,0.18) }, sc(3));
            let inset = RECT { left: 1, top: 1, right: r.right-1, bottom: r.bottom-1 };
            ui::fill(dc, inset, mix(p.bg,p.text,if hot { 0.14 } else { 0.07 }), sc(3));
        } else if hot && !muted {
            ui::fill_rect_solid(dc, &r, mix(field, p.accent, 0.14));
        }
        SetBkMode(dc, TRANSPARENT as i32);
        let old = SelectObject(dc, ui::kept_font(12, 400, ui::ui_face()) as _);
        if row {
            let radio = id == BASE + 7 || id >= BASE + SCOPE;
            let glyph = match (radio, on) { (true, true) => "\u{ECCB}", (true, false) => "\u{ECCA}", (false, true) => "\u{E73A}", _ => "\u{E739}" };
            SelectObject(dc, ui::kept_font(13, 400, winrust_common::style::icon_face()) as _);
            let mark = RECT { left: 0, right: sc(16), ..r };
            ui::text(dc, glyph, mark, if on && !muted { p.accent } else { fg }, DT_CENTER);
            SelectObject(dc, ui::kept_font(12, 400, ui::ui_face()) as _);
            r.left += sc(19);
        }
        let mut buf = [0; 256];
        let n = GetWindowTextW(d.hwndItem, buf.as_mut_ptr(), buf.len() as i32);
        ui::text(dc, &String::from_utf16_lossy(&buf[..n as usize]), r, fg, if row { DT_LEFT } else { DT_CENTER });
        SelectObject(dc, old);
    }
}

unsafe fn paint_page(dc: HDC) {
    use windows_sys::Win32::UI::Shell::{SHGSI_ICON, SHGSI_LARGEICON, SHGetStockIconInfo, SHSTOCKICONINFO, SIID_FOLDER};
    unsafe {
        let p = pal();
        let rect = |x,y,w,h| RECT { left:sc(x), top:sc(y), right:sc(x+w), bottom:sc(y+h) };
        let frame = |r: RECT, bg| {
            ui::fill_rect_solid(dc, &r, mix(p.bg,p.text,0.36));
            ui::fill_rect_solid(dc, &RECT { left:r.left+1, right:r.right-1, top:r.top+1, bottom:r.bottom-1 }, bg);
        };
        frame(rect(8,28,384,391),p.bg);
        let mut si = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..std::mem::zeroed() };
        let icon = if SHGetStockIconInfo(SIID_FOLDER, SHGSI_ICON | SHGSI_LARGEICON, &mut si) >= 0 { si.hIcon } else { ptr::null_mut() };
        let folder = |x,y,size| {
            if !icon.is_null() { DrawIconEx(dc,sc(x),sc(y),icon,sc(size),sc(size),0,ptr::null_mut(),DI_NORMAL); }
        };
        let group = |y, h, name: &str| {
            frame(rect(18,y,364,h),p.bg);
            let mut r = rect(28,y-9,340,18);
            let mut size = SIZE::default();
            GetTextExtentPoint32W(dc,w(name).as_ptr(),name.encode_utf16().count() as i32,&mut size);
            r.right = (r.left + size.cx + sc(8)).min(r.right);
            ui::fill_rect_solid(dc,&r,p.bg);
            ui::text(dc,name,r,p.text,DT_CENTER);
        };
        match PAGE.get() {
            1 => {
                group(43,73,t!("Представление папок","Folder views"));
                folder(38,61,32);
                let mut desc = rect(84,47,288,33);
                SetTextColor(dc,p.text);
                DrawTextW(dc,w(t!("Можно применить текущий вид ко всем папкам этого типа.","You can apply this view (such as Details or Icons) to all folders of this type.")).as_ptr(),-1,&mut desc,DT_WORDBREAK|DT_NOPREFIX);
                ui::text(dc,t!("Дополнительные параметры:","Advanced settings:"),rect(20,124,360,19),p.text,DT_LEFT);
                frame(rect(20,146,360,226),mix(p.bg,p.text,0.025));
                folder(25,152,15);
                ui::text(dc,t!("Файлы и папки","Files and Folders"),rect(44,151,320,16),p.text,DT_LEFT);
                folder(46,216,15);
                ui::text(dc,t!("Скрытые файлы и папки","Hidden files and folders"),rect(66,216,300,16),p.text,DT_LEFT);
            }
            0 => {
                group(43,92,t!("Обзор папок","Browse folders"));
                folder(27,57,30);
                group(156,55,t!("Удаление файлов","Deleting files"));
            }
            _ => {
                group(43,95,t!("Область поиска","Default search location"));
                folder(27,57,30);
            }
        }
        if !icon.is_null() { DestroyIcon(icon); }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_DRAWITEM => { draw(&*(lp as *const DRAWITEMSTRUCT)); 1 }
            WM_COMMAND => {
                let id = wp & 0xffff;
                let owner = GetWindow(h, GW_OWNER);
                match id {
                    2 => { DestroyWindow(h); return 0; }
                    1 | APPLY => {
                        if CHOICE.get() != BEFORE.get() { apply(owner); }
                        if BEFORE.get() != CHOICE.get() {
                            MessageBoxW(h,w(t!("Некоторые параметры не сохранены.", "Some settings could not be applied.")).as_ptr(),w(title()).as_ptr(),MB_ICONWARNING);
                            CHOICE.set(BEFORE.get());
                        } else if id == 1 { DestroyWindow(h); return 0; }
                    }
                    EVERYWHERE => pick(owner, APPLY_ALL),
                    RESET => {
                        navigate::zoom::discard_pending_save(owner);
                        folders::view_everywhere(owner, folders::default_view());
                        let (icons, size) = folders::default_view();
                        navigate::apply_folder_view(size, icons);
                    }
                    10..=12 => PAGE.set(id - TAB),
                    _ => {
                        let mut flags = choose(CHOICE.get(), PAGE.get(), id);
                        if icons_only::locked() { flags[4] = icons_only::on(); }
                        CHOICE.set(flags);
                    }
                }
                update(h);
                0
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                ui::fill_rect_solid(dc, &ps.rcPaint, pal().bg);
                SetBkMode(dc, TRANSPARENT as i32);
                let old = SelectObject(dc, ui::kept_font(12, 400, ui::ui_face()) as _);
                paint_page(dc);
                SelectObject(dc,old);
                EndPaint(h,&ps);
                0
            }
            WM_ERASEBKGND => 1,
            _ => DefWindowProcW(h,m,wp,lp),
        }
    }
}

pub(crate) fn show(owner: HWND) {
    unsafe {
        let inst = GetModuleHandleW(ptr::null());
        let cls = w("WinSmoothFolderOptions");
        RegisterClassW(&WNDCLASSW { hInstance: inst, lpszClassName: cls.as_ptr(), lpfnWndProc: Some(proc), hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() });
        let mut r = RECT { left: 0, top: 0, right: sc(400), bottom: sc(466) };
        let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        AdjustWindowRectExForDpi(&mut r, style, 0, WS_EX_DLGMODALFRAME, GetDpiForWindow(owner));
        let p = winrust_common::place::centered(r.right-r.left,r.bottom-r.top);
        let h = CreateWindowExW(WS_EX_DLGMODALFRAME, cls.as_ptr(), w(title()).as_ptr(), style, p.x,p.y,p.w,p.h,owner,ptr::null_mut(),inst,ptr::null());
        if h.is_null() { return; }
        ui::dark_title(h);
        PAGE.set(1);
        BEFORE.set(read());
        CHOICE.set(BEFORE.get());
        let button = |id: usize, name: &str, x, y, width, height| {
            CreateWindowExW(0, w("BUTTON").as_ptr(), w(name).as_ptr(), WS_TABSTOP | WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32, sc(x),sc(y),sc(width),sc(height),h,id as _,inst,ptr::null());
        };
        for (n, name) in [t!("Общие","General"),t!("Вид","View"),t!("Поиск","Search")].iter().enumerate() {
            button(TAB+n,name,[8,65,109][n],8,[57,44,54][n],21);
        }
        button(EVERYWHERE,t!("Применить ко всем папкам","Apply to Folders"),112,81,116,24);
        button(RESET,t!("Сбросить вид папок","Reset Folders"),236,81,116,24);
        button(HIDE,t!("Не показывать скрытые файлы, папки и диски","Don't show hidden files, folders or drives"),65,232,307,16);
        let names = labels();
        for (n, name) in names.iter().enumerate() {
            match n {
                0..=3 => button(BASE+n, name, 65, [54,78,102,172][n],310,22),
                4..=13 => {
                    let x = if n == 7 {65} else {47};
                    button(BASE+n, name, x, 168 + (n as i32 - 4 + if n>=7 {2} else {0})*16, 375-x,16);
                }
                _ => button(BASE+n, name, 65, 55+(n-SCOPE) as i32*24,310,22),
            }
        }
        button(DEFAULTS,t!("По умолчанию","Restore Defaults"),258,384,122,24);
        button(1,"OK",151,431,76,24);
        button(2,t!("Отмена","Cancel"),232,431,76,24);
        button(APPLY,t!("Применить","Apply"),313,431,78,24);
        update(h);
        EnableWindow(owner,0);
        ui::show_painted(h, || { ShowWindow(h, SW_SHOW); });
        SetFocus(GetDlgItem(h, (TAB+1) as i32));
        let mut msg = MSG::default();
        while IsWindow(h) != 0 {
            if !winrust_common::msg::next(&mut msg) { PostQuitMessage(msg.wParam as i32); break; }
            if msg.message == WM_KEYDOWN && msg.wParam == 27 { DestroyWindow(h); break; }
            if IsDialogMessageW(h,&msg) == 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
        }
        EnableWindow(owner,1);
        SetActiveWindow(owner);
    }
}
