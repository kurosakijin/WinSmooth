use crate::layout::{APP, App, OTHER, Tree, color, other, page, rgb, squarify};
use crate::scan::{ScanReq, ScanResult, post_or_drop};
use crate::wide;
use crate::layout::Control;
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetDiskFreeSpaceExW},
    UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::mft::*;
use winrust_common::{t, tf};

const WM_DONE: u32 = WM_APP + 1; // lparam = Box<Result<(Tree, Vec<ScanIssue>), String>>, wparam = the scan it answers
const DRIVE_FIXED: u32 = 3;

pub(crate) fn fixed_drives() -> Vec<char> {
    let mask = unsafe { GetLogicalDrives() };
    ('A'..='Z').filter(|c| mask & (1 << (*c as u8 - b'A')) != 0 && unsafe { GetDriveTypeW(wide(&format!("{c}:\\")).as_ptr()) } == DRIVE_FIXED).collect()
}

pub(crate) fn issue_status(issues: &[ScanIssue]) -> String {
    match issues {
        [] => String::new(),
        [one] => one.message(),
        [first, rest @ ..] => format!("{} (+{})", first.message(), rest.len()),
    }
}

pub(crate) fn footer_text(status: &str, hover: Option<String>, hint: impl FnOnce() -> String) -> String {
    match hover {
        Some(s) => s,
        None if !status.is_empty() => status.to_string(),
        None => hint(),
    }
}

pub(crate) fn is_key_repeat(lp: LPARAM) -> bool {
    (lp & (1 << 30)) != 0
}

fn post_done(req: ScanReq, r: ScanResult) {
    post_or_drop(r, |ptr| unsafe { PostMessageW(req.hwnd as HWND, WM_DONE, req.id, ptr as isize) != 0 });
}

pub(crate) fn rescan(hwnd: HWND, drive: char) {
    let mut drives = fixed_drives();
    if !drives.contains(&drive) { drives.push(drive); }
    let n = APP.with_borrow_mut(|a| {
        a.drives = drives.into_iter().map(|letter| {
            let (mut total, mut free) = (0, 0);
            unsafe { GetDiskFreeSpaceExW(wide(&format!("{letter}:\\")).as_ptr(), std::ptr::null_mut(), &mut total, &mut free); }
            (letter, total, free)
        }).collect();
        a.drive_scroll = 0;
        a.over = None;
        a.history.clear();
        a.navigate(ROOT, 0);
        (a.tree, a.drive) = (None, drive);
        a.status = tf!("Чтение диска {drive}: ...", "Reading drive {drive}: ...", ar: "جارٍ قراءة محرك الأقراص {drive}: ...", ja: "ドライブ {drive}: を読み込んでいます...", pt: "Lendo a unidade {drive}: ...", zh: "正在读取 {drive}: 驱动器…", cs: "Čtení disku {drive}: ...", es: "Leyendo la unidad {drive}: ...", de: "Laufwerk {drive}: wird gelesen ...", fr: "Lecture du lecteur {drive}…", tr: "{drive} sürücüsü okunuyor: ...", tw: "正在讀取磁碟機 {drive}:…", ko: "드라이브 {drive}: 읽는 중...", uk: "Читання диска {drive}: ...", pl: "Odczytywanie dysku {drive}: ...");
        a.scan += 1;
        a.scan
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
    crate::scan::start(ScanReq { id: n, hwnd: hwnd as isize, drive }, post_done);
}

/// A dark caption on the dark styles (#301).
pub(crate) unsafe fn title_bar(hwnd: HWND) {
    let dark = !winrust_common::style::style().light() as i32;
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &dark as *const _ as _, 4) };
}

unsafe fn paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let (w, h) = (rc.right, rc.bottom);
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(mem, bmp);
        APP.with_borrow_mut(|a| {
            let k = a.dpi as f64 / 96.0;
            let (top, bot) = a.bars();
            let fill = |r: &RECT, c: u32| {
                let b = CreateSolidBrush(c);
                FillRect(mem, r, b);
                DeleteObject(b as _);
            };
            let pal = winrust_common::style::pal();
            fill(&rc, pal.bg);
            SelectObject(mem, a.font as _);
            SetBkMode(mem, TRANSPARENT as _);
            let text = |s: &str, mut r: RECT, c: u32, fmt: u32| {
                SetTextColor(mem, c);
                let t = wide(s);
                DrawTextW(mem, t.as_ptr(), -1, &mut r, fmt);
            };
            let one = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;
            a.cells.clear();
            let p = |v: i32| (v as f64 * k).round() as i32;
            let rect = |left, top, right, bottom| RECT { left, top, right, bottom };
            let rounded = |r: RECT, radius: i32, face| {
                if r.right <= r.left || r.bottom <= r.top { return; }
                let brush = CreateSolidBrush(face);
                let ob = SelectObject(mem, brush);
                let pen = SelectObject(mem, GetStockObject(NULL_PEN));
                RoundRect(mem, r.left, r.top, r.right, r.bottom, p(radius * 2), p(radius * 2));
                SelectObject(mem, pen);
                SelectObject(mem, ob);
                DeleteObject(brush);
            };
            let font = |px, weight, name: &str| CreateFontW(-p(px), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(name).as_ptr());
            let icons = font(16, 400, "Segoe Fluent Icons");
            let title = font(24, 600, winrust_common::style::sans_face());
            let small = font(12, 400, winrust_common::style::sans_face());
            let label = |f, s: &str, r, color, align| {
                let prev = SelectObject(mem, f);
                text(s, r, color, one | align);
                SelectObject(mem, prev);
            };
            let card = winrust_common::style::card();
            let rail = if w >= p(880) { p(224) } else { p(78) };
            a.rail = rail;
            let left = rail + p(20);
            let right = w - p(20);
            let bottom = h - bot - p(8);
            let mix = winrust_common::style::mix;
            let meter = |r: RECT, share: f64, color| {
                rounded(r, 3, mix(pal.bg, pal.text, 0.13));
                let x = r.left + ((r.right - r.left) as f64 * share.clamp(0.0, 1.0)) as i32;
                rounded(RECT { right: x, ..r }, 3, color);
            };
            a.controls.clear();
            fill(&rect(0, 0, rail, h), card);
            fill(&rect(rail - 1, 0, rail, h), pal.line);
            let mut head = format!("{}:\\", a.drive);
            let mut summary = String::new();
            let mut foot = a.status.clone();
            if let Some(t) = &a.tree {
                head = path_of(&t.recs, a.cur, a.drive).0;
                let view = a.page.get_or_insert_with(|| page(t, a.cur, a.offset));
                let remainder = other(view.count);
                let size = t.tot.get(&a.cur).copied().unwrap_or(0);
                if a.list {
                    let row = p(44);
                    let visible = ((bottom - top - p(32)) / row).max(1) as usize;
                    a.max_scroll = view.items.len().saturating_sub(visible);
                    a.scroll = a.scroll.min(a.max_scroll);
                    let split = left + (right - left) * 48 / 100;
                    label(small, "Name", rect(left + p(14), top, split, top + p(28)), pal.dim, DT_LEFT);
                    let sort = rect(split, top, split + p(90), top + p(28));
                    a.controls.push((sort, Control::Sort));
                    label(small, if a.ascending { "Size  ↑" } else { "Size  ↓" }, sort, if a.over == Some(Control::Sort) { pal.accent } else { pal.dim }, DT_RIGHT);
                    label(small, "Share", rect(split + p(92), top, right - p(18), top + p(28)), pal.dim, DT_RIGHT);
                    for (i, pos) in (a.scroll..view.items.len()).take(visible).enumerate() {
                        let id = view.items[if a.ascending { view.items.len() - 1 - pos } else { pos }].0;
                        let y = top + p(32) + row * i as i32;
                        a.cells.push((rect(left, y, right - p(7), y + row - p(2)), id));
                    }
                    if a.max_scroll > 0 {
                        let span = bottom - top - p(32);
                        let thumb = (span * visible as i32 / view.items.len() as i32).max(p(18));
                        let y = top + p(32) + (span - thumb) * a.scroll as i32 / a.max_scroll as i32;
                        rounded(rect(right - p(4), y, right, y + thumb), 2, pal.dim);
                    }
                } else if right > left && bottom > top {
                    for (id, r) in squarify(&view.items, (left as f64, top as f64, (right-left) as f64, (bottom-top) as f64)) {
                        a.cells.push((rect(r[0] as i32, r[1] as i32, r[2] as i32, r[3] as i32), id));
                    }
                }
                for (n, (c, id)) in a.cells.iter().enumerate() {
                    if RectVisible(dc, c) == 0 {
                        continue; // outside the update region: a hover repaints two cells, not the whole map
                    }
                    let (name, bytes, tint) = if *id == OTHER {
                        (&remainder, view.rest, rgb(86, 99, 121))
                    } else {
                        let rec = &t.recs[id];
                        (&rec.name, t.tot[id], color(&rec.name, rec.dir))
                    };
                    if a.list {
                        let split = left + (right - left) * 48 / 100;
                        let y = (c.top + c.bottom) / 2;
                        let field = |l, r| rect(l, c.top, r, c.bottom);
                        rounded(*c, 6, if a.hot == Some(n) { pal.hover } else { card });
                        let folder = *id == OTHER || t.recs[id].dir;
                        label(icons, if folder { "\u{E8B7}" } else { "\u{E8A5}" }, field(left + p(8), left + p(40)), if folder { pal.accent } else { pal.dim }, DT_CENTER);
                        text(name, field(left + p(44), split), pal.text, one);
                        text(&human(bytes), field(split, split + p(90)), pal.text, one | DT_RIGHT);
                        let share = bytes as f64 / size.max(1) as f64;
                        meter(rect(split + p(112), y - p(3), right - p(84), y + p(3)), share, pal.accent);
                        label(small, &format!("{:.1}%", share * 100.0), field(right - p(79), right - p(18)), pal.dim, DT_RIGHT);
                        continue;
                    }
                    let inner = RECT { left: c.left + 1, top: c.top + 1, right: c.right - 1, bottom: c.bottom - 1 };
                    let face = winrust_common::style::mix(tint, rgb(24, 21, 44), if a.hot == Some(n) { 0.08 } else { 0.30 });
                    if inner.right - inner.left > 18 && inner.bottom - inner.top > 18 && !winrust_common::style::style().square() {
                        let brush = CreateSolidBrush(face);
                        let ob = SelectObject(mem, brush as _);
                        let op = SelectObject(mem, GetStockObject(DC_PEN));
                        SetDCPenColor(mem, if a.hot == Some(n) { pal.accent } else { face });
                        let d = (16.0 * k) as i32;
                        RoundRect(mem, inner.left, inner.top, inner.right, inner.bottom, d, d);
                        SelectObject(mem, op);
                        SelectObject(mem, ob);
                        DeleteObject(brush as _);
                    } else {
                        fill(&inner, face);
                    }
                    if inner.right - inner.left > (70.0 * k) as i32 && inner.bottom - inner.top > (34.0 * k) as i32 {
                        let r = RECT { left: inner.left + 6, top: inner.top + 4, right: inner.right - 4, bottom: inner.bottom - 2 };
                        text(name, RECT { bottom: r.top + p(18), ..r }, rgb(255, 255, 255), one);
                        label(small, &human(bytes), RECT { top: r.top + p(18), bottom: (r.top + p(35)).min(r.bottom), ..r }, rgb(224, 228, 238), DT_LEFT);
                    }
                }
                let count = t.kids.get(&a.cur).map_or(0, Vec::len);
                summary = format!("{}    ·    {count} items", human(size));
                if a.offset != 0 { summary.push_str(&format!("    ·    {}", other(count.saturating_sub(a.offset)))); }
                if view.items.is_empty() {
                    text("This folder is empty", rect(left, top, right, bottom), pal.dim, one | DT_CENTER);
                }
                let hover = a.hot.and_then(|n| a.cells.get(n)).map(|(_, id)| {
                    if *id == OTHER { format!("{remainder}    {}", human(view.rest)) }
                    else { format!("{}    {}", path_of(&t.recs, *id, a.drive).0, human(t.tot[id])) }
                });
                foot = footer_text(&a.status, hover, || {
                    use winrust_common::shortcuts::{get, Action};
                    footer_hint(get(Action::DiskUp), get(Action::DiskNextDrive), get(Action::DiskRefresh))
                });
            } else {
                text(&a.status, rect(left, top, right, bottom), pal.dim, one | DT_CENTER);
            }
            let over = a.over;
            let mut button = |r: RECT, key, active, caption: &str, glyph: bool| {
                a.controls.push((r, key));
                let face = if active { mix(card, pal.accent, 0.17) } else if over == Some(key) { pal.hover } else { card };
                rounded(r, 7, face);
                label(if glyph { icons } else { a.font as _ }, caption, r, if active { pal.accent } else { pal.text }, DT_CENTER);
            };
            let full = rail > p(100);
            label(if full { title } else { a.font as _ }, "Drives", rect(p(16), p(6), rail - p(6), p(58)), pal.text, DT_LEFT);
            let step = p(if full { 78 } else { 52 });
            let rows = ((h - p(65)) / step).max(1) as usize;
            a.drive_limit = a.drives.len().saturating_sub(rows);
            a.drive_scroll = a.drive_scroll.min(a.drive_limit);
            for (i, &(drive, total, free)) in a.drives.iter().skip(a.drive_scroll).take(rows).enumerate() {
                let y = p(62) + step * i as i32;
                let r = rect(p(9), y, rail - p(9), y + step - p(6));
                let selected = a.drive == drive;
                button(r, Control::Drive(drive), selected, "", false);
                if selected { rounded(rect(p(9), y + p(12), p(12), r.bottom - p(12)), 2, pal.accent); }
                if full {
                    label(icons, "\u{EDA2}", rect(p(21), y, p(42), y + p(32)), pal.accent, DT_CENTER);
                    text(&format!("Drive {drive}:"), rect(p(50), y, rail - p(20), y + p(32)), pal.text, one);
                    let caption = if total == 0 { "Unavailable".into() } else { format!("{} free of {}", human(free), human(total)) };
                    label(small, &caption, rect(p(24), y + p(43), rail - p(14), y + p(66)), pal.dim, DT_LEFT);
                } else {
                    text(&format!("{drive}:"), RECT { bottom: r.bottom - p(8), ..r }, pal.text, one | DT_CENTER);
                }
                let share = total.saturating_sub(free) as f64 / total.max(1) as f64;
                meter(rect(p(23), y + p(34), rail - p(23), y + p(39)), share, if share > 0.9 { rgb(238, 105, 112) } else { pal.accent });
            }
            let box_at = |x| rect(x, p(16), x + p(36), p(52));
            button(box_at(left), Control::Back, false, "\u{E72B}", true);
            button(box_at(left + p(42)), Control::Root, false, "\u{EDA2}", true);
            button(box_at(right - p(78)), Control::Reveal, false, "\u{E8B7}", true);
            button(box_at(right - p(36)), Control::Refresh, false, "\u{E72C}", true);
            label(title, &head, rect(left + p(92), p(8), right - p(88), p(58)), pal.text, DT_LEFT | DT_PATH_ELLIPSIS);
            button(rect(right - p(156), p(62), right - p(80), p(94)), Control::Map, !a.list, "Map", false);
            button(rect(right - p(76), p(62), right, p(94)), Control::List, a.list, "List", false);
            text(&summary, rect(left, p(62), right - p(165), p(94)), pal.dim, one);
            let hint = match over {
                Some(Control::Back) => "Back", Some(Control::Root) => "Drive root",
                Some(Control::Reveal) => "Show in Rust Explorer", Some(Control::Refresh) => "Scan again",
                Some(Control::Map) => "Show treemap", Some(Control::List) => "Show items by size",
                Some(Control::Sort) => "Reverse size order on this page",
                Some(Control::Drive(_)) => "Scan this drive", None => &foot,
            };
            label(small, hint, rect(left, h - bot, right, h), pal.dim, DT_LEFT);
            for f in [title, icons, small] { DeleteObject(f); }
        });
        BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bmp as _);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }
}

pub(crate) fn footer_hint(up: winrust_common::shortcuts::Shortcut, drive: winrust_common::shortcuts::Shortcut, refresh: winrust_common::shortcuts::Shortcut) -> String {
    let mut parts = vec![
        t!("Щелчок: открыть папку / показать файл    Ctrl+щелчок: открыть в проводнике", "Click: open folder / show file    Ctrl+click: reveal in Explorer", ar: "النقر: فتح المجلد / عرض الملف    Ctrl+النقر: الإظهار في مستكشف الملفات", ja: "クリック: フォルダーを開く / ファイルを表示    Ctrl+クリック: エクスプローラーで開く", pt: "Clique: abrir pasta / mostrar arquivo    Ctrl+clique: abrir no Explorer", zh: "单击：打开文件夹 / 定位文件    Ctrl+单击：在资源管理器中定位", es: "Clic: abrir carpeta / mostrar archivo    Ctrl+clic: mostrar en el Explorador", fr: "Clic\u{00A0}: ouvrir le dossier / afficher le fichier    Ctrl+clic\u{00A0}: afficher dans l’Explorateur", tw: "按一下：開啟資料夾／顯示檔案    Ctrl+按一下：在檔案總管中顯示", uk: "Клік: відкрити теку / показати файл    Ctrl+клік: показати в Провіднику", de: "Klick: Ordner öffnen / Datei anzeigen    Strg+Klick: im Explorer anzeigen", pl: "Kliknięcie: otwórz folder / pokaż plik    Ctrl+kliknięcie: pokaż w Eksploratorze").to_string(),
        if up.is_none() {
            t!("ПКМ: вверх", "Right click: up", ar: "النقر بزر الماوس الأيمن: إلى الأعلى", ja: "右クリック: 上へ", pt: "Botão direito: subir", zh: "右键：上一层", es: "Clic derecho: subir", fr: "Clic droit\u{00A0}: remonter", tw: "右鍵：上一層", uk: "ПКМ: угору", de: "Rechtsklick: nach oben", pl: "Prawy przycisk: w górę").into()
        } else {
            tf!("ПКМ, {}: вверх", "Right click, {}: up", ar: "النقر بزر الماوس الأيمن، {}: إلى الأعلى", ja: "右クリック、{}: 上へ", pt: "Botão direito, {}: subir", zh: "右键、{}：上一层", es: "Clic derecho, {}: subir", fr: "Clic droit, {}\u{00A0}: remonter", tw: "右鍵、{}：上一層", uk: "ПКМ, {}: угору", de: "Rechtsklick, {}: nach oben", pl: "Prawy przycisk, {}: w górę", up.format())
        },
    ];
    if !drive.is_none() {
        parts.push(tf!("{}: диск", "{}: drive", ar: "{}: محرك أقراص", ja: "{}: ドライブ", pt: "{}: unidade", zh: "{}：磁盘", es: "{}: unidad", fr: "{}\u{00A0}: lecteur", tw: "{}：磁碟機", uk: "{}: диск", de: "{}: Laufwerk", pl: "{}: dysk", drive.format()));
    }
    if !refresh.is_none() {
        parts.push(tf!("{}: обновить", "{}: rescan", ar: "{}: إعادة الفحص", ja: "{}: 再スキャン", pt: "{}: examinar", zh: "{}：重新扫描", es: "{}: volver a analizar", fr: "{}\u{00A0}: réanalyser", tw: "{}：重新掃描", uk: "{}: оновити", de: "{}: neu einlesen", pl: "{}: skanuj ponownie", refresh.format()));
    }
    parts.join("    ")
}

fn up(hwnd: HWND) {
    APP.with_borrow_mut(App::back);
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

pub(crate) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == winrust_common::style::msg() {
            winrust_common::style::reload(); // the style changed in the bar's menu
            title_bar(hwnd);
            winrust_common::icons::apply(hwnd, 1);
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        match msg {
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForSystem() as i32;
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 620 * dpi / 96, y: 400 * dpi / 96 };
                0
            }
            WM_CREATE => {
                let dpi = GetDpiForSystem() as i32;
                let f = CreateFontW(-(15 * dpi / 96), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::sans_face()).as_ptr());
                APP.with_borrow_mut(|a| (a.dpi, a.font) = (dpi, f as isize));
                0
            }
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_ERASEBKGND => 1,
            WM_DONE => {
                let r = *Box::from_raw(lp as *mut Result<(Tree, Vec<ScanIssue>), String>);
                if wp != APP.with_borrow(|a| a.scan) {
                    return 0;
                }
                match r {
                    Ok((t, issues)) => APP.with_borrow_mut(|a| {
                        a.status = issue_status(&issues);
                        a.tree = Some(t);
                    }),
                    Err(e) => APP.with_borrow_mut(|a| a.status = e),
                }
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_MOUSEMOVE => {
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                APP.with_borrow_mut(|a| {
                    let over = a.control(lp);
                    if a.over != over {
                        for (r, key) in &a.controls {
                            if Some(*key) == over || Some(*key) == a.over { InvalidateRect(hwnd, r, 0); }
                        }
                        a.over = over;
                        InvalidateRect(hwnd, &RECT { top: rc.bottom - a.bars().1, ..rc }, 0);
                    }
                });
                for r in APP.with_borrow_mut(|a| a.hover(lp, rc)) {
                    InvalidateRect(hwnd, &r, 0);
                }
                0
            }
            WM_MOUSEWHEEL => {
                let mut pos = POINT { x: (lp & 65535) as i16 as i32, y: (lp >> 16) as i16 as i32 };
                ScreenToClient(hwnd, &mut pos);
                let steps = -((wp >> 16) as i16 as isize).signum();
                APP.with_borrow_mut(|a| {
                    if pos.x < a.rail {
                        a.drive_scroll = a.drive_scroll.saturating_add_signed(steps).min(a.drive_limit);
                    } else if a.list {
                        a.scroll = a.scroll.saturating_add_signed(steps * 3).min(a.max_scroll);
                    }
                    a.hot = None;
                    a.over = None;
                });
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_LBUTTONDOWN => {
                if let Some(control) = APP.with_borrow(|a| a.control(lp)) {
                    match control {
                        Control::Drive(d) => rescan(hwnd, d),
                        Control::Refresh => rescan(hwnd, APP.with_borrow(|a| a.drive)),
                        Control::Back => up(hwnd),
                        Control::Sort => APP.with_borrow_mut(|a| { a.ascending = !a.ascending; a.scroll = 0; a.hot = None; }),
                        Control::Root => APP.with_borrow_mut(|a| { a.history.clear(); a.navigate(ROOT, 0); }),
                        Control::Map | Control::List => APP.with_borrow_mut(|a| a.set_list(control == Control::List)),
                        Control::Reveal => {
                            let path = APP.with_borrow(|a| a.tree.as_ref().map(|t| path_of(&t.recs, a.cur, a.drive).0));
                            if let Some(path) = path { winrust_common::reveal(&path); }
                        }
                    }
                    InvalidateRect(hwnd, null(), 0);
                    return 0;
                }
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                let act = APP.with_borrow_mut(|a| {
                    let id = a.cells[a.hit(lp)?].1;
                    if id == OTHER {
                        a.enter(id);
                        return None;
                    }
                    let t = a.tree.as_ref()?;
                    let path = path_of(&t.recs, id, a.drive).0;
                    if t.recs[&id].dir && !ctrl {
                        // Click: open folder
                        a.enter(id);
                        None
                    } else {
                        // Ctrl+Click: reveal in Explorer
                        Some(path)
                    }
                });
                if let Some(p) = act {
                    winrust_common::reveal(&p);
                }
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_RBUTTONDOWN => {
                up(hwnd);
                0
            }
            m if m == winrust_common::shortcuts::msg() => {
                winrust_common::shortcuts::reload();
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                use winrust_common::shortcuts::{current_mods, get, Action};
                let (vk, mods) = (wp as u32, current_mods());
                let is = |a: Action| get(a).matches(mods, vk);
                if mods == 0 && (vk == VK_F6 as u32 || vk == VK_PRIOR as u32 || vk == VK_NEXT as u32) {
                    APP.with_borrow_mut(|a| {
                        if vk == VK_F6 as u32 { a.set_list(!a.list); }
                        else if a.list {
                            a.scroll = a.scroll.saturating_add_signed(if vk == VK_PRIOR as u32 { -8 } else { 8 }).min(a.max_scroll);
                            a.hot = None;
                        }
                    });
                    InvalidateRect(hwnd, null(), 0);
                } else if vk == VK_ESCAPE as u32 && mods == 0 {
                    if !is_key_repeat(lp) {
                        DestroyWindow(hwnd);
                    }
                } else if is(Action::DiskUp) {
                    up(hwnd);
                } else if is(Action::DiskRefresh) {
                    if !is_key_repeat(lp) {
                        rescan(hwnd, APP.with_borrow(|a| a.drive));
                    }
                } else if is(Action::DiskNextDrive) {
                    if !is_key_repeat(lp) {
                        let (d, all) = (APP.with_borrow(|a| a.drive), fixed_drives());
                        // a USB disk is not in the list: from there to the first one
                        let n = all.iter().position(|&c| c == d).map_or(0, |n| (n + 1) % all.len());
                        if let Some(&next) = all.get(n) {
                            rescan(hwnd, next);
                        }
                    }
                } else if msg == WM_SYSKEYDOWN {
                    return DefWindowProcW(hwnd, msg, wp, lp); // Alt+F4, Alt+Space
                }
                0
            }
            WM_DESTROY => {
                APP.with_borrow(|a| DeleteObject(a.font as _));
                winrust_common::window_memory::save(hwnd, "wiztree");
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{ScanQueue, ScanReq, post_or_drop, run_loop};
    use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};

    #[test]
    fn key_repeat_detects_previous_key_state_bit() {
        assert!(!is_key_repeat(0));
        assert!(!is_key_repeat(1));
        assert!(!is_key_repeat(0x003F_0001));
        assert!(!is_key_repeat((1 << 29) | 1));
        assert!(is_key_repeat(1 << 30));
        assert!(is_key_repeat((1 << 30) | 0x003F_0001));
        assert!(is_key_repeat((1 << 30) | (1 << 29) | 1));
        assert!(is_key_repeat(-1));
    }

    #[test]
    fn scan_queue_single_flight_coalesces_bursts() {
        let mut q = ScanQueue::new();
        let r1 = ScanReq { id: 1, hwnd: 10, drive: 'C' };
        let r2 = ScanReq { id: 2, hwnd: 10, drive: 'D' };
        let r3 = ScanReq { id: 3, hwnd: 10, drive: 'E' };
        let r4 = ScanReq { id: 4, hwnd: 10, drive: 'C' };

        assert!(!q.is_active());
        assert!(q.enqueue(r1));
        assert!(q.is_active());

        // Rapid burst while r1 is active coalesces to only the newest request.
        assert!(!q.enqueue(r2));
        assert!(!q.enqueue(r3));
        assert!(!q.enqueue(r4));
        assert!(q.is_active());

        // Finishing r1 pops r4 and keeps the worker active.
        assert_eq!(q.finish(), Some(r4));
        assert!(q.is_active());

        // Finishing r4 with no pending work clears active.
        assert_eq!(q.finish(), None);
        assert!(!q.is_active());

        // A new request after idle starts a new worker again.
        let r5 = ScanReq { id: 5, hwnd: 10, drive: 'F' };
        assert!(q.enqueue(r5));
        assert!(q.is_active());
        assert_eq!(q.take_pending(), None);
        assert!(q.is_active());
        assert_eq!(q.finish(), None);
        assert!(!q.is_active());
    }

    #[test]
    fn scan_loop_drops_stale_result_and_runs_only_latest_pending() {
        let queue = Mutex::new(ScanQueue::new());
        let r1 = ScanReq { id: 1, hwnd: 99, drive: 'C' };
        let r2 = ScanReq { id: 2, hwnd: 99, drive: 'D' };
        let r3 = ScanReq { id: 3, hwnd: 99, drive: 'E' };
        assert!(queue.lock().unwrap().enqueue(r1));

        let mut scanned = Vec::new();
        let mut delivered = Vec::new();
        run_loop(
            &queue,
            r1,
            |req| {
                scanned.push((req.id, req.drive));
                if req.id == 1 {
                    assert!(!queue.lock().unwrap().enqueue(r2));
                    assert!(!queue.lock().unwrap().enqueue(r3));
                }
                req.id * 10
            },
            |req, val| delivered.push((req.id, req.drive, val)),
        );

        assert_eq!(scanned, vec![(1, 'C'), (3, 'E')]);
        assert_eq!(delivered, vec![(3, 'E', 30)]);
        assert!(!queue.lock().unwrap().is_active());
    }

    #[test]
    fn post_or_drop_reclaims_box_on_failed_post() {
        struct Flag(Arc<AtomicBool>);
        impl Drop for Flag {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }

        let dropped_fail = Arc::new(AtomicBool::new(false));
        assert!(!post_or_drop(Flag(Arc::clone(&dropped_fail)), |_| false));
        assert!(dropped_fail.load(Ordering::SeqCst));

        let dropped_ok = Arc::new(AtomicBool::new(false));
        let mut sent = std::ptr::null_mut();
        assert!(post_or_drop(Flag(Arc::clone(&dropped_ok)), |ptr| {
            sent = ptr;
            true
        }));
        assert!(!dropped_ok.load(Ordering::SeqCst));
        drop(unsafe { Box::from_raw(sent) });
        assert!(dropped_ok.load(Ordering::SeqCst));
    }
}
