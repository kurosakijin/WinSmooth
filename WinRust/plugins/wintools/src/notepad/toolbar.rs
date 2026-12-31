use super::{actions, moves, place, state::*};
use crate::{gui::*, richedit::*, theme};
use winrust_common::t;

const WIDTHS: [i32; 8] = [54, 52, 32, 32, 32, 32, 50, 38];
thread_local! { static LABELS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

pub(super) fn create(h: HWND) {
    for (i, name) in [
        t!("Заголовок", "Heading"), t!("Список", "List"), t!("Полужирный", "Bold"), t!("Курсив", "Italic"),
        t!("Зачёркнутый", "Strikethrough"), t!("Ссылка", "Link"), t!("Таблица", "Table"),
        t!("Убрать форматирование", "Clear formatting"), t!("Параметры", "Settings"),
        t!("Назад", "Previous tab"), t!("Вперёд", "Next tab"), t!("Формат", "Formatting"),
    ].into_iter().enumerate() {
        set_kind(ctl(h, "BUTTON", name, BS_PUSHBUTTON as u32, 0, 104 + i), KIND_ICON);
        let index = theme::add_menu_label(name);
        if i == 0 { LABELS.set(index); }
    }
    for item in [
        t!("Обычный текст", "Plain text"), "H1", "H2", "H3", "H4", "H5", "H6",
        t!("Маркеры", "Bullets"), t!("Нумерация", "Numbered list"), t!("Список задач", "Checklist"),
        "2 × 2", "3 × 3", "4 × 4",
    ] { theme::add_menu_label(item); }
}

pub(super) fn layout(h: HWND, cx: i32) {
    let mut x = ((cx - px(WIDTHS.iter().sum())) / 2).max(px(168));
    let full = x + px(WIDTHS.iter().sum()) <= cx - px(48);
    for (i, width) in WIDTHS.into_iter().enumerate().chain([(8, 36), (11, 36)]) {
        let b = unsafe { GetDlgItem(h, 104 + i as i32) };
        let left = match i { 8 => cx - px(42), 11 => cx - px(82), _ => x };
        place(b, left, px(STRIP + 2), px(width), px(ROW - 4));
        unsafe { ShowWindow(b, if i == 8 || (i == 11) != full { SW_SHOWNA } else { SW_HIDE }); }
        x += px(width);
    }
}

fn choose(button: usize, range: std::ops::Range<usize>) -> Option<usize> {
    unsafe {
        let m = CreatePopupMenu();
        let mut r = std::mem::zeroed();
        GetWindowRect(GetDlgItem(main_h(), button as i32), &mut r);
        for i in range {
            AppendMenuW(m, MF_OWNERDRAW, i + 1, (LABELS.get() + i) as *const u16);
        }
        theme::menu_bg(m);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN, r.left, r.bottom + px(2), 0, main_h(), std::ptr::null());
        DestroyMenu(m);
        (id as usize).checked_sub(1)
    }
}

fn unprefix(line: &str) -> &str {
    line.strip_prefix("- [ ] ").or_else(|| line.strip_prefix("- "))
        .or_else(|| line.split_once(". ").filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(|(_, s)| s))
        .or_else(|| line.split_once(' ').filter(|(h, _)| (1..=6).contains(&h.len()) && h.bytes().all(|b| b == b'#')).map(|(_, s)| s))
        .unwrap_or(line)
}

fn plain(line: &str) -> &str {
    let line = unprefix(line);
    for mark in ["**", "*", "~~"] {
        if let Some(s) = line.strip_prefix(mark).and_then(|s| s.strip_suffix(mark)) { return s; }
    }
    if let Some((text, _)) = line.strip_prefix('[').and_then(|s| s.strip_suffix(')')).and_then(|s| s.split_once("](")) { return text; }
    line
}

pub(super) fn click(button: usize) {
    match button {
        112 => {
            let mut r = unsafe { std::mem::zeroed() };
            unsafe {
                GetWindowRect(GetDlgItem(main_h(), 112), &mut r);
                let menu = GetSubMenu(BAR.get() as HMENU, 2);
                theme::menu_bg(menu);
                TrackPopupMenu(menu, TPM_RIGHTALIGN, r.right, r.bottom, 0, main_h(), std::ptr::null());
            }
            return;
        }
        113 | 114 => return actions::command(if button == 113 { 20 } else { 18 }),
        _ => {}
    }
    let id = if button == 115 {
        let Some(i) = choose(button, 0..8) else { return };
        104 + i
    } else { button };
    let e = edit();
    let mut sel = moves::selection(e);
    let mut units = Vec::new();
    place::read_range(e, sel.cpMin, sel.cpMax, |_, part| { units.extend_from_slice(part); true });
    if units.len() != (sel.cpMax - sel.cpMin) as usize { return; }
    let Ok(text) = String::from_utf16(&units) else { return };
    let mut skip = 0;
    let mut keep = None;
    let mut remove = false;
    for (cmd, marker) in [(106,"**"),(108,"~~"),(107,"*")] {
        if id != cmd && id != 111 { continue; }
        let n = marker.len() as i32;
        if sel.cpMin < n || sel.cpMax > length(e) as i32 - n { continue; }
        let matches = |at| {
            let mut buf = Vec::new();
            place::read_range(e, at, at+n, |_, s| { buf.extend_from_slice(s); true });
            buf.into_iter().eq(marker.encode_utf16())
        };
        if matches(sel.cpMin - n) && matches(sel.cpMax) {
            sel.cpMin -= n;
            sel.cpMax += n;
            keep = Some(units.len() as i32);
            remove = true;
            break;
        }
    }
    let result = match id {
        _ if remove => text.clone(),
        104 | 105 => {
            let Some(kind) = choose(button, if id == 104 { 12..19 } else { 19..22 }) else { return };
            text.split('\r').enumerate().map(|(i, s)| {
                let prefix = match kind {
                    12 => String::new(), 19 => "- ".into(), 20 => format!("{}. ", i + 1), 21 => "- [ ] ".into(),
                    n => format!("{} ", "#".repeat(n - 12)),
                };
                format!("{prefix}{}", unprefix(s))
            }).collect::<Vec<_>>().join("\r")
        }
        106..=109 => {
            let (left, right) = match id {
                106 => ("**", "**".into()), 107 => ("*", "*".into()), 108 => ("~~", "~~".into()),
                _ => {
                    let Some(url) = prompt(main_h(), t!("Адрес ссылки", "Link address"), "https://") else { return };
                    ("[", format!("]({url})"))
                }
            };
            skip = left.len() as i32;
            keep = Some(sel.cpMax - sel.cpMin);
            format!("{left}{text}{right}")
        }
        110 => {
            let Some(n) = choose(button, 22..25).map(|i| i - 20) else { return };
            let row = format!("|{}\r", "   |".repeat(n));
            format!("| {text} |{}\r|{}\r{}", "   |".repeat(n-1), " --- |".repeat(n), row.repeat(n-1))
        }
        111 => text.split('\r').map(plain).collect::<Vec<_>>().join("\r"),
        _ => return,
    };
    if !remove && result == text { return; }
    if edit() != e || unsafe { IsWindow(e) } == 0 { return; }
    if remove { moves::select(e, CHARRANGE { cpMin: sel.cpMin, cpMax: sel.cpMax }); }
    let value = w(&result);
    send(e, EM_REPLACESEL, 1, value.as_ptr() as isize);
    if let Some(n) = keep {
        let start = sel.cpMin + skip;
        moves::select(e, CHARRANGE { cpMin: start, cpMax: start + n });
    }
}
