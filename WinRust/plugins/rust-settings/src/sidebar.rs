//! rust-settings: the sidebar. The logo (it opens the overview), the search over every page's rows, the pages with their live
//! badges, and the signed-in user (opens About).

use super::*;

mod header;
use header::header;
pub(super) use header::header_at;

pub(super) const NAV_TOP: i32 = 144;
pub(super) const NAV_H: i32 = 40;
const FOOT: i32 = 8;
/// Top and bottom of the search pill.
pub(super) const SEARCH: (i32, i32) = (9, 41);
pub(super) const NAV_SEARCH: i32 = 102;

/// What the pointer is over in the sidebar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Nav {
    Logo,
    Parent,
    Search,
    Item(usize),
    User,
}

/// The lines for `query`: every visible page when it is empty, else what the search finds.
pub(super) fn entries_with(pages: &[Page], query: &str, visible: impl Fn(usize) -> bool) -> Vec<find::Hit> {
    if query.trim().is_empty() {
        return (0..pages.len()).filter(|&i| visible(i)).map(|page| find::Hit { page, section: String::new(), name: String::new() }).collect();
    }
    find::hits_with(pages, query, visible)
}

pub(crate) const CATEGORIES: [(&str, &str, u32, usize); 13] = [
    ("Home", "\u{E80F}", rgb(244, 157, 62), 0),
    ("System", "\u{E7F4}", rgb(66, 187, 229), 0),
    ("Bluetooth & devices", "\u{E702}", rgb(53, 158, 255), BT_PAGE),
    ("Network & internet", "\u{E701}", rgb(49, 189, 230), NET_PAGE),
    ("Personalization", "\u{E790}", rgb(86, 172, 244), PERSONAL_PAGE),
    ("Apps", "\u{E71D}", rgb(112, 184, 248), APPS_PAGE),
    ("Accounts", "\u{E77B}", rgb(48, 197, 158), 16),
    ("Time & language", "\u{E823}", rgb(78, 195, 229), 17),
    ("Gaming", "\u{E7FC}", rgb(170, 187, 206), 18),
    ("Accessibility", "\u{E776}", rgb(68, 157, 251), 19),
    ("Privacy & security", "\u{EA18}", rgb(118, 193, 237), SECURITY_PAGE),
    ("Windows Update", "\u{E895}", rgb(68, 175, 251), WU_PAGE),
    ("WinSmooth", "\u{ECAA}", rgb(175, 154, 245), WINRUST_UPDATE_PAGE),
];

pub(crate) fn parent(page: usize) -> usize {
    match page {
        24 | 26 | 34 | 38 => 2,
        33 | 35 => 4,
        31 | 39 => 5,
        29 | 30 => 7,
        25 | 27 | 28 => 9,
        36 => 10,
        41 | 42 => 2,
        43 => 3,
        44..=52 => 9,
        53..=55 => 11,
        56..=60 => 5,
        DRIVER_PAGE => 1,
        40 => 11,
        WALL_PAGE => 4,
        DEFAULT_APPS_PAGE => 5,
        TOPBAR_PAGE | MENU_PAGE | SHORTCUTS_PAGE => 12,
        _ => CATEGORIES.iter().position(|c| c.3 == page).filter(|i| *i != 0).unwrap_or(1),
    }
}

pub(crate) fn has_overview(i: usize) -> bool {
    matches!(i, 0..=5 | 7 | 9..=12)
}

pub(crate) unsafe fn category(hwnd: HWND, i: usize) {
    let Some(&(_, _, _, page)) = CATEGORIES.get(i) else { return };
    unsafe {
        close_search(hwnd);
        security::close_view();
        topbar_opts::go_cards();
        if has_overview(i) {
            APP.with_borrow_mut(|a| {
                if !a.home || a.hub != i { remember(a); }
                a.hub = i;
            });
            go_home(hwnd);
        } else {
            goto(hwnd, page);
        }
    }
}

pub(super) fn entries(pages: &[Page], query: &str) -> Vec<find::Hit> {
    if query.trim().is_empty() {
        return CATEGORIES.iter().map(|c| find::Hit { page: c.3, name: String::new(), section: String::new() }).collect();
    }
    entries_with(pages, query, page_visible)
}

/// The text of a line; rows with the same name are told apart by their section.
fn line_text(e: &find::Hit, list: &[find::Hit], pages: &[Page]) -> String {
    let title = &pages[e.page].title;
    if e.name.is_empty() {
        title.clone()
    } else if list.iter().filter(|o| o.name == e.name).count() > 1 {
        format!("{} · {}", e.name, if e.section.is_empty() { title } else { &e.section })
    } else {
        e.name.clone()
    }
}

pub(super) fn search_pill(cw: i32, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let half = (cw / 4).min(p(320)).min((chrome::title_right(cw, dpi) - cw / 2).max(0));
    RECT { left: cw / 2 - half, top: p(SEARCH.0), right: cw / 2 + half, bottom: p(SEARCH.1) }
}

fn search_placeholder_for(l: winrust_common::Lang) -> &'static str {
    use winrust_common::Lang::*;
    match l {
        Ru => "Поиск настроек", En => "Find a setting", Ja => "設定を検索", Pt => "Buscar configurações",
        Zh => "搜索设置", Cs => "Hledat v nastavení", Es => "Buscar ajustes", De => "Einstellungen suchen",
        Fr => "Rechercher", Tr => "Ayarlarda ara", ZhTw => "搜尋設定", Ko => "설정 검색", Uk => "Пошук налаштувань", Ar => "البحث في الإعدادات", Pl => "Szukaj ustawień",
    }
}

fn search_placeholder_rect(cw: i32, dpi: i32) -> RECT {
    let (sp, p) = (search_pill(cw, dpi), |v: i32| v * dpi / 96);
    RECT { left: sp.left + p(40), right: sp.right - p(16), ..sp }
}

/// The text field inside the pill.
pub(super) fn field(cw: i32, dpi: i32) -> RECT {
    let (r, p) = (search_pill(cw, dpi), |v: i32| v * dpi / 96);
    RECT { left: r.left + p(40), top: r.top + p(6), right: r.right - p(12), bottom: r.bottom - p(5) }
}

fn user_pill(_ch: i32, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    RECT { left: p(16), top: p(58), right: p(SIDE - 8), bottom: p(118) }
}

/// How far the list can be scrolled (logical px) with `n` lines in a client area `ch` (logical px) high.
pub(super) fn max_scroll(n: usize, ch: i32) -> i32 {
    (NAV_TOP + NAV_H * n as i32 + 6 + FOOT - ch).max(0)
}

/// What is under (x, y) (device px).
pub(super) fn at(a: &App, x: i32, y: i32, cw: i32, ch: i32) -> Option<Nav> {
    let p = |v: i32| v * a.dpi / 96;
    let within = |r: RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if a.breadcrumb.get().is_some_and(within) { return Some(Nav::Parent); }
    if let Some(nav) = header_at(a.dpi, x, y) { return Some(nav); }
    if within(search_pill(cw, a.dpi)) {
        return Some(Nav::Search);
    }
    if within(user_pill(ch, a.dpi)) {
        return Some(Nav::User);
    }
    if x < p(12) || x >= p(SIDE - 12) || y < p(NAV_TOP) || y >= ch - p(FOOT) {
        return None;
    }
    let line = |i: usize| p(NAV_TOP + NAV_H * i as i32) - p(a.nav_scroll);
    (0..entries(&a.pages, &a.nav_query).len()).find(|&i| y >= line(i) && y < line(i + 1)).map(Nav::Item)
}

/// Opens line `i` of the list; a row the search found is scrolled to and marked.
pub(super) unsafe fn open(hwnd: HWND, i: usize) {
    if APP.with_borrow(|a| a.nav_query.trim().is_empty()) {
        unsafe { category(hwnd, i); }
        return;
    }
    let Some(e) = APP.with_borrow(|a| entries(&a.pages, &a.nav_query).into_iter().nth(i)) else { return };
    unsafe { find::open(hwnd, e.page, e.section, e.name) };
}

/// The scroll position (logical px) nearest to `scroll` that shows line `i` whole in a client area `ch` high.
fn scroll_to(i: usize, scroll: i32, ch: i32) -> i32 {
    let top = NAV_H * i as i32;
    scroll.max(NAV_TOP + top + NAV_H + 6 + FOOT - ch).min(top)
}

/// Keys of the search field: Up and Down pick a line, Enter opens the picked one, or the first; Enter and Esc end the search.
pub(super) unsafe fn key(hwnd: HWND, k: VIRTUAL_KEY) {
    let picked = APP.with_borrow(|a| if let Some(Nav::Item(i)) = a.nav_hover { Some(i) } else { None });
    unsafe {
        if matches!(k, VK_UP | VK_DOWN) {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            APP.with_borrow_mut(|a| {
                let Some(last) = entries(&a.pages, &a.nav_query).len().checked_sub(1) else { return };
                let to = picked.map_or(0, |i| if k == VK_UP { i.saturating_sub(1) } else { (i + 1).min(last) });
                (a.nav_hover, a.nav_scroll) = (Some(Nav::Item(to)), scroll_to(to, a.nav_scroll, rc.bottom * 96 / a.dpi.max(1)));
            });
            InvalidateRect(hwnd, null(), 0);
            return;
        }
        if k == VK_RETURN {
            open(hwnd, picked.unwrap_or(0));
        }
        close_search(hwnd);
    }
}

/// Puts the cursor in the search pill.
pub(super) unsafe fn focus_search(hwnd: HWND) {
    unsafe {
        let mut ed = GetDlgItem(hwnd, NAV_SEARCH);
        if ed.is_null() {
            let (dpi, font) = APP.with_borrow(|a| (a.dpi, a.fonts[0]));
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            let e = field(rc.right, dpi);
            ed = CreateWindowExW(0, wide("EDIT").as_ptr(), null(), WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32, e.left, e.top, e.right - e.left, e.bottom - e.top, hwnd, NAV_SEARCH as HMENU, GetModuleHandleW(null()), null());
            if ed.is_null() {
                return;
            }
            SendMessageW(ed, WM_SETFONT, font as usize, 0);
            SendMessageW(ed, EM_LIMITTEXT, 100, 0);
            EDIT_PROC.store(SetWindowLongPtrW(ed, GWLP_WNDPROC, edit_proc as *const () as isize), std::sync::atomic::Ordering::Relaxed);
        }
        SetFocus(ed);
        SendMessageW(ed, EM_SETSEL, 0, -1);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// Empties the search and takes its field away: the list shows every page again.
pub(super) unsafe fn close_search(hwnd: HWND) {
    unsafe {
        let ed = GetDlgItem(hwnd, NAV_SEARCH);
        if !ed.is_null() {
            if GetFocus() == ed {
                SetFocus(hwnd);
            }
            DestroyWindow(ed);
        }
        APP.with_borrow_mut(|a| {
            a.nav_query.clear();
            (a.nav_scroll, a.nav_hover) = (0, None);
        });
        InvalidateRect(hwnd, null(), 0);
    }
}

fn account_photo() -> Option<String> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let profiles = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
    let sid = sys::subkeys(HKEY_LOCAL_MACHINE, profiles).into_iter().find(|id| {
        id.starts_with("S-1-") && sys::string(HKEY_LOCAL_MACHINE, &format!(r"{profiles}\{id}"), "ProfileImagePath")
            .is_some_and(|p| p.eq_ignore_ascii_case(&profile))
    })?;
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{sid}");
    [192, 96, 240, 448, 64, 48, 32, 1080].into_iter().find_map(|size| {
        sys::string(HKEY_LOCAL_MACHINE, &key, &format!("Image{size}"))
            .filter(|p| !p.starts_with(r"\\") && std::path::Path::new(p).is_file())
    })
}

fn user_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        #[link(name = "Secur32")]
        unsafe extern "system" {
            fn GetUserNameExW(format: i32, name: *mut u16, len: *mut u32) -> u8;
        }
        let mut name = [0u16; 512];
        let mut len = name.len() as u32;
        if unsafe { GetUserNameExW(3, name.as_mut_ptr(), &mut len) } != 0 && len > 0 {
            String::from_utf16_lossy(&name[..len as usize])
        } else {
            std::env::var("USERNAME").unwrap_or_default()
        }
    }).clone()
}

pub(super) unsafe fn paint(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32, searching: bool, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let list = entries(&a.pages, &a.nav_query);
    let scroll = p(a.nav_scroll.clamp(0, max_scroll(list.len(), ch * 96 / a.dpi.max(1))));
    let hot = |n: Nav| if a.nav_hover == Some(n) { 1.0 } else { 0.0 };
    let lg = header(a.dpi);
    let (sp, us, foot) = (search_pill(cw, a.dpi), user_pill(ch, a.dpi), ch - p(FOOT));
    let tint = |c: u32| if t.themed { mix(t.fg, t.accent, 0.22) } else if t.square { t.accent } else if t.light { c } else { mix(c, rgb(255, 255, 255), 0.3) };
    let row = |i: usize| RECT { left: p(16), top: p(NAV_TOP + NAV_H * i as i32) - scroll, right: p(SIDE - 4), bottom: p(NAV_TOP + NAV_H * (i as i32 + 1) - 4) - scroll };
    let shown = |r: &RECT| r.bottom > p(NAV_TOP) && r.top < foot;
    let categories = a.nav_query.trim().is_empty();
    let illustrated = categories && !t.square && !t.themed;
    let current = |i: usize, e: &find::Hit| if categories { a.hub == i } else { !a.home && e.page == a.page && e.name.is_empty() };
    unsafe {
        let badges: Vec<(usize, overview::Badge, i32)> = list.iter().enumerate().filter(|(i, e)| e.name.is_empty() && shown(&row(*i))).filter_map(|(i, e)| {
            if categories { return None; }
            let b = overview::badge(e.page)?;
            let w = match &b {
                overview::Badge::Good(s) | overview::Badge::Plain(s) => text_width(mem, a.fonts[3], s) + p(16),
                _ => p(18),
            };
            Some((i, b, w))
        }).collect();
        let pill = |i: usize, w: i32| {
            let r = row(i);
            RECT { left: r.right - p(8) - w, top: r.top + p(6), right: r.right - p(8), bottom: r.bottom - p(6) }
        };
        glass::with_canvas(mem, |g| {
            glass::fill_rounded_on(g, lg, t.fg, 0.06 * hot(Nav::Logo), rd(5));
            glass::field(g, sp, t, rd(30), hot(Nav::Search));
            if searching {
                let r = RECT { left: sp.left + 1, top: sp.top + 1, right: sp.right - 1, bottom: sp.bottom - 1 };
                glass::fill_rounded_on(g, r, t.card, 1.0, rd(30) - 2); // the solid colour of the edit control in it
            }
            glass::fill_rounded_on(g, us, t.fg, 0.055 * hot(Nav::User), rd(6));
        });
        header::labels(ink, lg, a.dpi, t);
        ink.icon(14.0, "\u{E721}", RECT { right: sp.left + p(40), ..sp }, t.dim, DT_CENTER);
        if !searching {
            ink.body(13.5, search_placeholder_for(lang!()), search_placeholder_rect(cw, a.dpi), t.dim, DT_LEFT);
        }
        let user = user_name();
        let face = RECT { right: us.left + p(60), ..us };
        thread_local! {
            static AVATAR: std::cell::RefCell<Option<(std::time::Instant, Option<(std::path::PathBuf, Option<std::time::SystemTime>)>)>> = const { std::cell::RefCell::new(None) };
        }
        let photo = AVATAR.with_borrow_mut(|cache| {
            if cache.as_ref().is_none_or(|(when,_)|when.elapsed().as_secs() >= 15) {
                let current = account_photo().map(|p| {
                    let modified = std::fs::metadata(&p).and_then(|m|m.modified()).ok();
                    (std::path::PathBuf::from(p), modified)
                });
                *cache = Some((std::time::Instant::now(), current));
            }
            cache.as_ref().and_then(|(_,p)|p.clone())
        });
        if let Some((path, modified)) = photo {
            account_thumbnail(mem, face, &path, modified);
        } else {
            glass::with_canvas(mem, |g| glass::fill_rounded_on(g, face, t.accent, 1.0, rd(60)));
            ink.bold(24.0, &user.chars().next().map_or(String::new(), |c| c.to_uppercase().to_string()), face, t.on_accent, DT_CENTER);
        }
        let name = RECT { left: face.right + p(12), right: us.right - p(8), ..us };
        ink.bold(14.0, &user, RECT { top: us.top + p(12), bottom: us.top + p(32), ..name }, t.fg, DT_LEFT);
        ink.body(12.0, "Account settings", RECT { top: us.top + p(32), bottom: us.top + p(50), ..name }, t.dim, DT_LEFT);
        // the list, cut at its top and at the user's strip
        let whole = std::mem::replace(&mut ink.clip, RECT { left: 0, top: p(NAV_TOP - 4), right: p(SIDE), bottom: foot });
        let saved = SaveDC(mem);
        IntersectClipRect(mem, 0, p(NAV_TOP - 4), p(SIDE), foot);
        glass::with_canvas(mem, |g| {
            for (i, e) in list.iter().enumerate().filter(|(i, _)| shown(&row(*i))) {
                if current(i, e) {
                    let r = row(i);
                    glass::fill_rounded_on(g, r, t.fg, if t.light { 0.055 } else { 0.06 }, rd(5));
                    glass::fill_rounded_on(g, RECT { left: r.left, right: r.left + p(3), top: r.top + p(10), bottom: r.bottom - p(10) }, t.accent, 1.0, rd(3));
                } else {
                    glass::fill_rounded_on(g, row(i), t.fg, 0.07 * hot(Nav::Item(i)), rd(5));
                }
                if illustrated { glass::category_icon(g, row(i), i, a.dpi); }
            }
            for (i, b, w) in &badges {
                match b {
                    overview::Badge::Good(_) => glass::fill_rounded_on(g, pill(*i, *w), t.online.unwrap_or(t.good), if t.themed { winrust_common::style::atmos::ONLINE_TINT } else { 0.18 }, rd(20)),
                    overview::Badge::Plain(_) => glass::fill_rounded_on(g, pill(*i, *w), t.fg, 0.12, rd(20)),
                    _ => {}
                }
            }
        });
        for (i, e) in list.iter().enumerate().filter(|(i, _)| shown(&row(*i))) {
            let r = row(i);
            let (glyph, color) = if categories { (CATEGORIES[i].1, CATEGORIES[i].2) } else { ICONS[e.page] };
            let on = current(i, e);
            let icon = RECT { left: r.left + p(10), right: r.left + p(30), ..r };
            if illustrated && matches!(i, 2 | 11) {
                ink.icon(14.0, glyph, icon, rgb(255,255,255), DT_CENTER);
            } else if !illustrated || i >= 12 {
                ink.icon(18.0, glyph, icon, tint(color), DT_CENTER);
            }
            let room = badges.iter().find(|b| b.0 == i).map_or(0, |b| b.2 + p(6));
            let name = if categories { CATEGORIES[i].0.to_string() } else { line_text(e, &list, &a.pages) };
            ink.body(14.0, &name, RECT { left: r.left + p(44), right: r.right - p(8) - room, ..r }, if on || t.square { t.fg } else { mix(t.dim, t.fg, 0.8) }, DT_LEFT);
        }
        for (i, b, w) in &badges {
            let r = pill(*i, *w);
            match b {
                overview::Badge::Good(s) => ink.body(12.0, s, r, t.online.unwrap_or_else(|| good(t)), DT_CENTER),
                overview::Badge::Plain(s) => ink.body(12.0, s, r, mix(t.dim, t.fg, 0.5), DT_CENTER),
                overview::Badge::Ok => ink.icon(14.0, "\u{E73E}", r, good(t), DT_CENTER),
                overview::Badge::Warn => ink.icon(14.0, "\u{E7BA}", r, warn(t), DT_CENTER),
            }
        }
        if list.is_empty() {
            ink.body(13.5, t!("Ничего не найдено", "Nothing found", ar: "لم يتم العثور على شيء", ja: "見つかりませんでした", pt: "Nada encontrado", zh: "未找到结果", cs: "Nic nenalezeno", es: "Sin resultados", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Sonuç yok", tw: "找不到結果", ko: "결과 없음", uk: "Нічого не знайдено", pl: "Nic nie znaleziono"), RECT { left: p(24), top: p(NAV_TOP), right: p(SIDE - 4), bottom: p(NAV_TOP + NAV_H) }, t.dim, DT_LEFT);
        }
        ink.clip = whole;
        RestoreDC(mem, saved);
    }
}

/// The green of "all is well" as text: darker on a light background.
pub(super) fn good(t: &Theme) -> u32 {
    if t.themed { t.good } else if t.light { rgb(20, 128, 54) } else { mix(winrust_common::style::GOOD, rgb(255, 255, 255), 0.25) }
}

/// The yellow of "look at this", on a light background the amber that shows there.
pub(super) fn warn(t: &Theme) -> u32 {
    if t.light { rgb(176, 104, 0) } else { t.warn }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Vec<Page> {
        let info = |s: &str| Row::Info(s.into(), String::new());
        let mut v: Vec<Page> = (0..PAGE_KEYS.len()).map(|i| Page { title: format!("Page {i}"), rows: vec![] }).collect();
        v[0] = Page { title: "Экран".into(), rows: vec![Row::Header("Цвет".into()), info("Ночной свет"), info("Ночной свет")] };
        v[1] = Page { title: "Звук".into(), rows: (0..9).map(|i| info(&format!("Громкость {i}"))).collect() };
        v[APPS_PAGE].rows = vec![info("Ночной браузер")];
        v
    }

    #[test]
    fn an_empty_search_lists_every_page_and_equal_names_show_their_section() {
        let mut p = pages();
        assert_eq!(entries_with(&p, "  ", |_| true).len(), p.len());
        assert_eq!(entries_with(&p, "  ", |i| page_visible_with(i, false)).len(), p.len() - 1);
        p[1].rows = ["Вывод", "Ввод"].iter().flat_map(|h| [Row::Header((*h).into()), Row::Info("Громкость".into(), String::new())]).collect();
        let list = entries_with(&p, "громк", |i| i != TOPBAR_PAGE);
        assert_eq!(list.iter().map(|e| line_text(e, &list, &p)).collect::<Vec<_>>(), ["Громкость · Вывод", "Громкость · Ввод"]);
        let one = entries_with(&p, "цвет", |_| true);
        assert_eq!(line_text(&one[0], &one, &p), "Цвет");
    }

    #[test]
    fn a_picked_line_is_scrolled_into_view_only_when_it_is_outside() {
        assert_eq!((scroll_to(2, 0, 700), scroll_to(1, 500, 700)), (0, NAV_H));
        assert_eq!(scroll_to(19, 0, 500), max_scroll(20, 500));
    }

    #[test]
    fn overview_uses_the_whole_header() {
        for dpi in [96, 120, 144, 192, 240] {
            let logo = header(dpi);
            assert!(logo.right < search_pill(1024 * dpi / 96, dpi).left);
            assert_eq!(header_at(dpi, logo.right - 1, logo.top), Some(Nav::Logo));
            assert_eq!(header_at(dpi, logo.right, logo.top), None);
        }
    }

    #[test]
    fn the_sidebar_is_hit_where_it_is_drawn_at_every_scale() {
        for dpi in [96, 120, 144, 192] {
            let p = |v: i32| v * dpi / 96;
            let a = App { pages: pages(), dpi, ..App::default() };
            let (ch, n) = (p(720), entries(&a.pages, &a.nav_query).len());
            let hit = |y: i32| at(&a, p(SIDE / 2), y, p(1024), ch);
            assert_eq!(at(&a, p(24), p(24), p(1024), ch), Some(Nav::Logo));
            assert!(header(dpi).right < search_pill(p(1024), dpi).left);
            assert_eq!(at(&a, p(512), p(25), p(1024), ch), Some(Nav::Search));
            assert_eq!(hit(p(90)), Some(Nav::User));
            for i in 0..n as i32 {
                assert_eq!(hit(p(NAV_TOP + NAV_H * i) + p(NAV_H) / 2), Some(Nav::Item(i as usize)));
            }
            assert_eq!(at(&a, p(SIDE), p(NAV_TOP + 5), p(1024), ch), None);
            assert_eq!(max_scroll(n, 720), 0);
            // a short window: the last line comes into view at the end of the scroll
            let a = App { nav_scroll: max_scroll(n, 440), ..a };
            assert!(a.nav_scroll > 0);
            assert_eq!(at(&a, p(SIDE / 2), p(440 - FOOT - 10), p(1024), p(440)), Some(Nav::Item(n - 1)));
        }
    }

    #[test]
    fn sidebar_search_placeholder_fits_all_locales_without_clipping_across_dpi() {
        use winrust_common::Lang::*;
        let langs = [En, Ru, Ja, Pt, Zh, Cs, Es, De, Fr, Tr, ZhTw, Ko, Uk];
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            for dpi in [96, 120, 144, 192] {
                let pr = search_placeholder_rect(1024 * dpi / 96, dpi);
                let body_px = (13.5 * dpi as f32 / 96.0).round() as i32;
                let body_font = CreateFontW(-body_px, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()) as isize;
                for l in langs {
                    let s = search_placeholder_for(l);
                    let w = text_width(dc, body_font, s);
                    let avail = pr.right - pr.left;
                    assert!(w <= avail, "{l:?} ({s:?}) clipped at dpi={dpi}: {w}px > {avail}px");
                }
                DeleteObject(body_font as _);
            }
            DeleteDC(dc);
        }
    }
}
