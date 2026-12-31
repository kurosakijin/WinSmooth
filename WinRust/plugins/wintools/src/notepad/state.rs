use super::codec::Enc;
use super::format;
pub(super) use super::place::{invalidate_place, place_of, read};
use crate::{draw::{self, Font}, gui::*, richedit::*, theme};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{Lang, lang, style::pal, tf};

#[derive(Clone)]
pub(super) struct Doc {
    pub(super) edit: isize,
    pub(super) tab: isize,
    pub(super) path: Option<PathBuf>,
    pub(super) enc: Enc,
    pub(super) lf: bool, // the file used bare \n
    // the file's bytes when it was last opened or saved here; shared, since titles and the status line clone the tab on every keystroke
    pub(super) disk: Option<Rc<[u8]>>,
    // Immutable session payload IDs currently persisted on disk; 0 means unwritten/dirty.
    pub(super) text_id: u64,
    pub(super) base_id: u64,
}

pub(super) const SAVE_TIMER: usize = 3;
pub(super) const WM_SESSION_SYNC: u32 = WM_APP + 22;

/// Single cached GDI font handle shared by every open editor tab.
pub(super) struct FontCache(Cell<isize>);

impl FontCache {
    pub(super) const fn new() -> Self {
        Self(Cell::new(0))
    }

    pub(super) fn get_or_init(&self, make: impl FnOnce() -> isize) -> isize {
        let h = self.0.get();
        if h != 0 {
            return h;
        }
        let h = make();
        self.0.set(h);
        h
    }

    /// Swaps in `next` and returns the previous handle (if any) to delete once no control uses it.
    pub(super) fn replace(&self, next: isize) -> Option<isize> {
        let old = self.0.replace(next);
        (old != 0 && old != next).then_some(old)
    }

    /// Clears the cache and returns the previous handle (if any) for teardown.
    pub(super) fn take(&self) -> Option<isize> {
        self.replace(0)
    }
}

thread_local! {
    pub(super) static DOCS: RefCell<Vec<Doc>> = const { RefCell::new(Vec::new()) };
    pub(super) static CUR: Cell<usize> = const { Cell::new(0) };
    pub(super) static MAIN_H: Cell<isize> = const { Cell::new(0) };
    pub(super) static FIND: RefCell<(String, String)> = const { RefCell::new((String::new(), String::new())) };
    pub(super) static CASE: Cell<bool> = const { Cell::new(false) }; // Find and Replace tell "One" from "one"
    pub(super) static FACE: RefCell<Option<LOGFONTW>> = const { RefCell::new(None) };
    pub(super) static EDITOR_FONT: FontCache = const { FontCache::new() };
    pub(super) static ZOOM: Cell<u32> = const { Cell::new(100) };
    pub(super) static BAR: Cell<isize> = const { Cell::new(0) }; // the menus, opened from the buttons under the tabs
    pub(super) static OWNS_SESSION: Cell<bool> = const { Cell::new(false) };
    pub(super) static RESTORING: Cell<bool> = const { Cell::new(false) };
    pub(super) static NEXT_DOC_ID: Cell<u64> = const { Cell::new(1) };
}

pub(super) fn alloc_payload_id() -> u64 {
    let mut id = NEXT_DOC_ID.get();
    loop {
        if id == 0 || id == u64::MAX {
            id = 1;
        }
        let next = if id >= u64::MAX - 1 { 1 } else { id + 1 };
        let in_use = DOCS.with_borrow(|all| all.iter().any(|d| d.text_id == id || d.base_id == id));
        if !in_use {
            NEXT_DOC_ID.set(next);
            return id;
        }
        id = next;
    }
}

pub(super) fn main_h() -> HWND {
    MAIN_H.get() as HWND
}

pub(super) fn doc() -> Doc {
    DOCS.with_borrow(|d| d[CUR.get()].clone())
}

pub(super) fn edit() -> HWND {
    DOCS.with_borrow(|d| d[CUR.get()].edit) as HWND
}

pub(super) fn modified(e: HWND) -> bool {
    send(e, EM_GETMODIFY, 0, 0) != 0
}

pub(super) fn untitled_for(l: Lang) -> &'static str {
    match l {
        Lang::Ru => "Без имени", Lang::En => "Untitled", Lang::Ja => "無題", Lang::Pt => "Sem título",
        Lang::Zh => "无标题", Lang::Cs => "Bez názvu", Lang::Es => "Sin título", Lang::De => "Unbenannt",
        Lang::Fr => "Sans titre", Lang::Tr => "Adsız", Lang::ZhTw => "未命名", Lang::Ko => "제목 없음", Lang::Uk => "Без імені", Lang::Ar => "بلا عنوان", Lang::Pl => "Bez tytułu",
    }
}

pub(super) fn app_title_for(l: Lang) -> &'static str {
    match l {
        Lang::Ru => "Блокнот", Lang::En => "Notepad", Lang::Ja => "メモ帳", Lang::Pt => "Bloco de Notas",
        Lang::Zh => "记事本", Lang::Cs => "Poznámkový blok", Lang::Es => "Bloc de notas", Lang::De => "Editor",
        Lang::Fr => "Bloc-notes", Lang::Tr => "Not Defteri", Lang::ZhTw => "記事本", Lang::Ko => "메모장", Lang::Uk => "Блокнот", Lang::Ar => "المفكرة", Lang::Pl => "Notatnik",
    }
}

pub(super) fn window_title_for(l: Lang, file_name: Option<&str>, dirty: bool) -> String {
    format!("{}{} — {}", if dirty { "*" } else { "" }, file_name.unwrap_or_else(|| untitled_for(l)), app_title_for(l))
}

pub(super) fn name(d: &Doc) -> String {
    d.path.as_ref().and_then(|p| p.file_name()).map_or_else(|| untitled_for(lang!()).into(), |n| n.to_string_lossy().into_owned())
}

pub(super) fn titles() {
    let docs = DOCS.with_borrow(Clone::clone);
    for d in &docs {
        let label = format!("{}{}", if modified(d.edit as HWND) { "● " } else { "" }, name(d));
        if text(d.tab as HWND) != label {
            set_text(d.tab as HWND, &label);
        }
    }
    let d = doc();
    let file = d.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy());
    let title = window_title_for(lang!(), file.as_deref(), modified(d.edit as HWND));
    set_text(main_h(), &title);
    status_redraw();
}

fn make_editor_font() -> HFONT {
    FACE.with_borrow(|f| *f).map_or_else(|| crate::gui::font("Consolas", 11), |lf| unsafe { CreateFontIndirectW(&lf) })
}

pub(super) fn editor_font() -> HFONT {
    EDITOR_FONT.with(|c| c.get_or_init(|| make_editor_font() as isize)) as HFONT
}

pub(super) fn apply_font(e: HWND) {
    let font = editor_font();
    let dirty = send(e, EM_GETMODIFY, 0, 0);
    // WM_SETFONT replaces RichEdit's default character format: the colour must be set again after it.
    crate::look_order::apply(
        || {
            send(e, WM_SETFONT, font as usize, 1);
            send(e, EM_SETZOOM, ZOOM.get() as usize, 100);
        },
        || crate::theme::colour(e),
    );
    send(e, EM_SETMODIFY, dirty as usize, 0);
}

/// Installs `lf` across every open tab and deletes the replaced handle only once no tab references it.
pub(super) fn set_editor_font(lf: LOGFONTW) -> bool {
    let next = unsafe { CreateFontIndirectW(&lf) };
    if next.is_null() {
        return false;
    }
    FACE.set(Some(lf));
    let old = EDITOR_FONT.with(|c| c.replace(next as isize));
    for d in DOCS.with_borrow(Clone::clone) {
        apply_font(d.edit as HWND);
    }
    if let Some(old) = old {
        unsafe { DeleteObject(old as HFONT) };
    }
    true
}

pub(super) fn drop_editor_font() {
    if let Some(old) = EDITOR_FONT.with(FontCache::take) {
        unsafe { DeleteObject(old as HFONT) };
    }
}

// tabs on top, then the menu row, the text, the status line
pub(super) const STRIP: i32 = 38;
pub(super) const ROW: i32 = 32;
pub(super) const STATUS: i32 = 31;
pub(super) const MENUS: usize = 91; // 91..=93

pub(super) fn keep_close_visible(h: HWND) {
    unsafe {
        if IsIconic(h) != 0 || IsZoomed(h) != 0 || IsWindowVisible(h) == 0 { return; }
        let mut window: RECT = std::mem::zeroed();
        let mut close: RECT = std::mem::zeroed();
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = size_of::<MONITORINFO>() as u32;
        if GetWindowRect(h,&mut window) == 0 || GetWindowRect(GetDlgItem(h,103),&mut close) == 0
            || GetMonitorInfoW(MonitorFromRect(&close, MONITOR_DEFAULTTONEAREST), &mut monitor) == 0 { return; }
        let work = monitor.rcWork;
        let dx = (work.left - close.left + px(92)).max(0).min(work.right - close.right);
        let dy = (work.top - close.top).max(0).min(work.bottom - close.bottom);
        if dx != 0 || dy != 0 {
            SetWindowPos(h, std::ptr::null_mut(), window.left + dx, window.top + dy, 0, 0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOCOPYBITS);
        }
    }
}

pub(super) fn layout() {
    let h = main_h();
    let (cx, cy) = client(h);
    let docs = DOCS.with_borrow(Clone::clone);
    let (strip, row, status) = (px(STRIP), px(ROW), px(STATUS));
    let plus = px(38);
    let room = cx - px(48 + 3 * 46 + 6) - plus;
    let overflow = docs.len() as i32 * px(80) > room;
    let arrow = if overflow { px(36) } else { 0 };
    let room = (room - 2 * arrow).max(1);
    let width = (room / docs.len().max(1) as i32).clamp(px(80), px(240)).min(room);
    let count = (room / width).max(1) as usize;
    let first = CUR.get().saturating_sub(count - 1).min(docs.len().saturating_sub(count));
    for (i, d) in docs.iter().enumerate() {
        let visible = (first..first + count).contains(&i);
        if visible { place(d.tab as HWND, px(48) + arrow + (i - first) as i32 * width, px(7), width, strip - px(7)); }
        unsafe { ShowWindow(d.tab as HWND, if visible { SW_SHOWNA } else { SW_HIDE }); }
        place(d.edit as HWND, 0, strip + row + px(10), cx, (cy - strip - row - status - px(10)).max(1));
    }
    let child = |i| unsafe { GetDlgItem(h, i) };
    let end = px(48) + arrow + docs.len().min(count) as i32 * width;
    for (id, x) in [(113, px(48)), (114, end)] {
        place(child(id), x, px(8), arrow, strip - px(10));
        unsafe { ShowWindow(child(id), if overflow { SW_SHOWNA } else { SW_HIDE }); }
    }
    place(child(90), end + arrow + px(4), px(8), px(30), px(28));
    for i in 0..3 {
        unsafe {
            SetWindowPos(child(101 + i), HWND_TOP, cx - px(46) * (3 - i), 0, px(46), px(32),
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOCOPYBITS);
        }
        place(child(MENUS as i32 + i), px(3 + i * 52), strip + px(2), px(52), row - px(4));
    }
    let max = unsafe { IsZoomed(h) } != 0;
    set_text(child(102), if max { "\u{E923}" } else { "\u{E922}" });
    super::toolbar::layout(h, cx);
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

pub(super) fn drop_menu(i: usize) {
    let h = main_h();
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        GetWindowRect(GetDlgItem(h, (MENUS + i) as i32), &mut r);
        let sub = GetSubMenu(BAR.get() as HMENU, i as i32);
        theme::menu_bg(sub);
        TrackPopupMenu(sub, windows_sys::Win32::UI::WindowsAndMessaging::TPM_NOANIMATION | TPM_LEFTALIGN | TPM_TOPALIGN, r.left, r.bottom + px(2), 0, h, std::ptr::null());
        SetFocus(edit()); // the click left it on the menu's button: the next letters would go there
    }
}

/// In characters; a line end is one.
pub(super) fn length(e: HWND) -> isize {
    let mut q: GETTEXTLENGTHEX = unsafe { std::mem::zeroed() };
    (q.flags, q.codepage) = (GTL_NUMCHARS | GTL_PRECISE, 1200);
    send(e, EM_GETTEXTLENGTHEX, &q as *const _ as usize, 0)
}

/// (line and column, length, zoom, line ends, encoding) of the current tab.
pub(super) fn status_parts() -> Option<[String; 5]> {
    let d = DOCS.with_borrow(|v| v.get(CUR.get()).cloned())?;
    let e = d.edit as HWND;
    let mut sel: CHARRANGE = unsafe { std::mem::zeroed() };
    send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
    let (line, col) = place_of(e, sel.cpMax);
    let n = length(e);
    let (enc, eol) = format::names(d.enc, d.lf);
    Some([tf!("Стр {}, стлб {}", "Ln {}, Col {}", ar: "Ln {}، Col {}", ja: "{} 行、{} 列", pt: "Ln {}, Col {}", ar: "Ln {}، Col {}", zh: "第 {} 行，第 {} 列", cs: "Ř {}, Sl {}", tw: "第 {} 行，第 {} 欄", ko: "줄 {}, 열 {}", uk: "Ряд {}, стп {}", es: "Lín {}, Col {}", fr: "Ln {}, Col {}", ar: "Ln {}، Col {}", de: "Zeile {}, Spalte {}", tr: "St {}, Stn {}", pl: "Wrsz {}, Kol {}", line + 1, col + 1), tf!("Символов: {n}", "{n} characters", ar: "{n} حرفًا", ja: "{n} 文字", pt: "{n} caracteres", zh: "{n} 个字符", cs: "{n} znaků", tw: "{n} 個字元", ko: "{n}자", uk: "Символів: {n}", es: "{n} caracteres", fr: "{n} caractères", de: "{n} Zeichen", tr: "{n} karakter", pl: "Znaki: {n}"), format!("{}%", ZOOM.get()), eol.into(), enc.into()])
}

pub(super) fn status_redraw() {
    let h = main_h();
    let (cx, cy) = client(h);
    unsafe { InvalidateRect(h, &RECT { left: 0, top: cy - px(STATUS), right: cx, bottom: cy }, 0) };
}

pub(super) fn paint(h: HWND) {
    let parts = status_parts();
    draw::paint(h, |dc, r| {
        let p = pal();
        draw::fill(dc, &r, theme::pad_bar());
        draw::fill(dc, &RECT { bottom: px(STRIP), ..r }, theme::strip());
        draw::fill(dc, &RECT { top: px(STRIP + ROW), bottom: px(STRIP + ROW + 10), ..r }, theme::pad_paper());
        let icon = |x, y, w, h| RECT { left: px(x), top: px(y), right: px(x+w), bottom: px(y+h) };
        draw::round(dc, &icon(18, 15, 12, 15), px(2), 0xe7c54c, None);
        for x in [20, 23, 26] { draw::fill(dc, &icon(x, 14, 1, 3), 0x8b6842); }
        for y in [19, 21, 23, 25] { draw::fill(dc, &icon(20, y, 8, 1), 0x855118); }
        draw::fill(dc, &icon(19, 28, 10, 1), 0xfff6e5);
        let s = RECT { top: r.bottom - px(STATUS), ..r };
        let Some([pos, count, zoom, eol, enc]) = parts else { return };
        let f = Font::new("Segoe UI", 9, 400);
        let cell = |x, end, label: &str| {
            if x > 0 {
                draw::fill(dc, &RECT { left: x, right: x+1, top: s.top+px(8), bottom: s.bottom-px(7) }, crate::anim::mix(theme::pad_bar(), p.text, 0.10));
            }
            draw::text(dc, label, RECT { left: x + px(if x == 0 { 22 } else { 10 }), right: end - px(5), ..s },
                crate::anim::mix(theme::pad_bar(), p.text, 0.84), &f, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        };
        let wide = r.right >= px(756);
        let encoding = r.right - px(if wide { 144 } else { 84 });
        let ends = encoding - px(if wide { 168 } else { 113 });
        let percent = ends - px(62);
        format::SPOT.set(ends);
        cell(encoding, r.right, &enc);
        cell(ends, encoding, &eol);
        cell(percent, ends, &zoom);
        let split = (draw::width(dc, &pos, &f) + px(42)).max(px(96)).min(percent);
        cell(0, split, &pos);
        if percent - split >= px(102) {
            let mode = (split + px(208)).min(percent);
            cell(split, mode, &count);
            if percent - mode > px(85) {
                let markdown = doc().path.as_ref().and_then(|p| p.extension()).is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
                cell(mode, percent, if markdown { "Markdown" } else { winrust_common::t!("Обычный текст", "Plain text") });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

    #[test]
    fn font_cache_reuses_replaces_and_clears_handles() {
        let cache = FontCache::new();
        let mut made = 0usize;
        let h1 = cache.get_or_init(|| {
            made += 1;
            101
        });
        let h2 = cache.get_or_init(|| {
            made += 1;
            202
        });
        assert_eq!((h1, h2, made), (101, 101, 1));
        assert_eq!(cache.replace(303), Some(101));
        assert_eq!(cache.get_or_init(|| { made += 1; 404 }), 303);
        assert_eq!(made, 1);
        assert_eq!(cache.replace(303), None); // same handle must not be returned for double-delete
        assert_eq!(cache.take(), Some(303));
        assert_eq!(cache.take(), None);
        let h3 = cache.get_or_init(|| {
            made += 1;
            505
        });
        assert_eq!((h3, made), (505, 2));
    }

    #[test]
    fn editor_font_reuses_gdi_handle_and_deletes_old_on_replace_and_teardown() {
        let valid = |f: HFONT| -> bool {
            let mut lf: LOGFONTW = unsafe { std::mem::zeroed() };
            unsafe { GetObjectW(f, size_of::<LOGFONTW>() as i32, (&mut lf as *mut LOGFONTW).cast()) != 0 }
        };
        unsafe {
            LoadLibraryW(w("Msftedit.dll").as_ptr());
            drop_editor_font();
            FACE.set(None);
            let e1 = ctl(HWND_MESSAGE, "RICHEDIT50W", "", ES_MULTILINE as u32, 0, 1);
            let e2 = ctl(HWND_MESSAGE, "RICHEDIT50W", "", ES_MULTILINE as u32, 0, 2);
            assert!(!e1.is_null() && !e2.is_null());
            DOCS.with_borrow_mut(|d| {
                d.clear();
                for e in [e1, e2] {
                    d.push(Doc { edit: e as isize, tab: 0, path: None, enc: Enc::Utf8, lf: false, disk: None, text_id: 0, base_id: 0 });
                }
            });

            apply_font(e1);
            let first = editor_font();
            assert!(!first.is_null() && valid(first));
            apply_font(e2);
            assert_eq!(editor_font(), first, "second tab must reuse the cached editor font");

            let mut lf: LOGFONTW = std::mem::zeroed();
            assert_ne!(GetObjectW(first, size_of::<LOGFONTW>() as i32, (&mut lf as *mut LOGFONTW).cast()), 0);
            lf.lfWeight = 700;
            assert!(set_editor_font(lf));
            let second = editor_font();
            assert!(!second.is_null() && second != first && valid(second));
            assert!(!valid(first), "replaced editor font must be deleted");

            DOCS.with_borrow_mut(Vec::clear);
            DestroyWindow(e1);
            DestroyWindow(e2);
            drop_editor_font();
            assert!(!valid(second), "teardown must delete the cached editor font");
            assert_eq!(EDITOR_FONT.with(FontCache::take), None);
            FACE.set(None);
        }
    }

    #[test]
    fn notepad_titles_are_localized_across_all_ui_languages() {
        use Lang::*;
        // Unit tests run with Russian as the active lang!() language.
        assert_eq!(window_title_for(lang!(), None, false), "Без имени — Блокнот");
        assert_eq!(window_title_for(Pt, None, false), "Sem título — Bloco de Notas");
        assert_eq!(window_title_for(Pt, Some("notas.txt"), true), "*notas.txt — Bloco de Notas");
        assert_eq!(window_title_for(En, None, false), "Untitled — Notepad");
        assert_eq!(window_title_for(Ja, None, false), "無題 — メモ帳");
        assert_eq!(window_title_for(Zh, None, false), "无标题 — 记事本");
        assert_eq!(window_title_for(ZhTw, None, false), "未命名 — 記事本");
        assert_eq!(window_title_for(Ko, None, false), "제목 없음 — 메모장");
        assert_eq!(window_title_for(Cs, None, false), "Bez názvu — Poznámkový blok");
        for l in [Ru, Ja, Pt, Zh, Cs, Es, De, Fr, Tr, ZhTw, Ko, Uk] {
            assert_ne!(untitled_for(l), "Untitled", "missing untitled translation for {l:?}");
            assert_ne!(app_title_for(l), "Notepad", "missing notepad title translation for {l:?}");
        }
    }
}

