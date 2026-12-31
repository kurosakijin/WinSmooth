use super::{eval::{categories, clean, convert, calc}, history, keys::press, num::{Num, RADIANS, show}};
use crate::gui::*;
use crate::draw;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_SINGLELINE, DT_VCENTER};
use std::cell::{Cell, RefCell};
use winrust_common::t;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    Standard,
    Scientific,
    Programmer,
    Converter,
}

pub(super) const BASE: [&str; 24] = ["(", ")", "%", "C", "sqrt", "^", "⌫", "/", "7", "8", "9", "*", "4", "5", "6", "-", "1", "2", "3", "+", "±", "0", ".", "="];
pub(super) const SCI: [&str; 12] = ["sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "exp", "π", "e", "!"];
pub(super) const PROG: [&str; 12] = ["A", "B", "C ", "D", "E", "F", "and", "or", "xor", "~", "<<", ">>"];
pub(super) const MEMORY: [&str; 4] = ["MC", "MR", "M+", "M−"];
// control ids
pub(super) const FIELD: usize = 1;
pub(super) const HISTORY: usize = 2;
pub(super) const BASES: usize = 3;
pub(super) const CAT: usize = 4;
pub(super) const FROM: usize = 5;
pub(super) const TO: usize = 6;
pub(super) const RESULT: usize = 7;
pub(super) const KEY0: usize = 100; // BASE, then MEMORY
pub(super) const EXTRA0: usize = 200; // SCI or PROG
pub(super) const ANGLE: usize = 220; // DEG or RAD, under SCI

thread_local! {
    pub(super) static MODE: Cell<Mode> = const { Cell::new(Mode::Standard) };
    pub(super) static STORED: Cell<Num> = Cell::default();
    static RESULT_SHOWN: RefCell<Option<String>> = const { RefCell::new(None) }; // what "=" left in the field, until it changes
    pub(super) static MAIN_H: Cell<isize> = const { Cell::new(0) };
    pub(super) static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; // results, as the history list shows them
}

pub(super) fn item(id: usize) -> HWND {
    unsafe { GetDlgItem(MAIN_H.get() as HWND, id as i32) }
}

pub(super) fn put(s: &str) {
    let f = item(FIELD);
    set_text(f, s);
    let n = s.encode_utf16().count();
    send(f, EM_SETSEL, n, n as isize);
}

/// Keeps `v` in the memory; MC and MR are grey while there is nothing in it.
pub(super) fn store(v: Num) {
    STORED.set(v);
    for i in 0..2 {
        unsafe { EnableWindow(item(KEY0 + BASE.len() + i), (v.v != 0.0) as i32) };
    }
}

pub(super) fn equals(h: HWND) {
    let s = closed(text(item(FIELD)));
    if s.is_empty() {
        return;
    }
    match calc(&s) {
        Some(v) => {
            let r = v.show();
            if r != s {
                history::add(&format!("{s} = {r}"), &r);
            }
            put(&r);
            RESULT_SHOWN.set(Some(r));
        }
        None => info(h, t!("Не получается посчитать", "Cannot calculate that", ar: "تعذّر حساب ذلك", ja: "計算できません", pt: "Não é possível calcular isso", zh: "无法计算", cs: "Nelze vypočítat", ko: "계산할 수 없습니다", tw: "無法計算此算式", uk: "Не вдається обчислити", es: "No se puede calcular eso", fr: "Calcul impossible", de: "Das lässt sich nicht berechnen", tr: "Bu hesaplanamıyor", pl: "Nie można tego obliczyć")),
    }
}

/// `s` with the brackets that were left open closed, as the history shows it.
pub(super) fn closed(s: String) -> String {
    let open = s.matches('(').count().saturating_sub(s.matches(')').count());
    s + &")".repeat(open)
}

pub(super) fn show_converted(category: usize, v: Option<Num>, from: usize, to: usize) -> String {
    v.map(|v| convert(category, v.v, from, to)).filter(|r| r.is_finite()).map_or(String::new(), show)
}

pub(super) fn update() {
    let v = calc(&text(item(FIELD)));
    if MODE.get() == Mode::Programmer {
        set_text(item(BASES), &v.map_or(String::new(), Num::bases));
    }
    if MODE.get() == Mode::Converter {
        let sel = |id| send(item(id), CB_GETCURSEL, 0, 0).max(0) as usize;
        set_text(item(RESULT), &show_converted(sel(CAT), v, sel(FROM), sel(TO)));
    }
}

pub(super) fn fill_units() {
    let c = send(item(CAT), CB_GETCURSEL, 0, 0).max(0) as usize;
    for (id, first) in [(FROM, 0), (TO, 1)] {
        send(item(id), CB_RESETCONTENT, 0, 0);
        for (name, _) in categories()[c].1 {
            send(item(id), CB_ADDSTRING, 0, w(name).as_ptr() as isize);
        }
        send(item(id), CB_SETCURSEL, first, 0);
    }
}

pub(super) fn set_mode(h: HWND, mode: Mode) {
    let left = text(item(FIELD));
    if MODE.get() == Mode::Programmer && clean(&left, mode == Mode::Programmer) != left {
        // the other modes have no hex digits: 0xff would turn into 0 at the next key
        put(&calc(&left).map_or(String::new(), Num::show));
    }
    MODE.set(mode);
    set_text(item(KEY0+3), if mode == Mode::Programmer { t!("Очистить","Clear") } else { "C" });
    let visible = |id: usize, on: bool| unsafe { ShowWindow(item(id), if on { SW_SHOW } else { SW_HIDE }) };
    let keys = mode != Mode::Converter;
    for i in 0..BASE.len() + MEMORY.len() {
        visible(KEY0 + i, keys);
    }
    let labels: &[&str] = if mode == Mode::Programmer { &PROG } else { &SCI };
    for (i, label) in labels.iter().enumerate() {
        set_text(item(EXTRA0 + i), label.trim());
        visible(EXTRA0 + i, mode == Mode::Scientific || mode == Mode::Programmer);
    }
    visible(ANGLE, mode == Mode::Scientific);
    visible(HISTORY, keys);
    visible(BASES, mode == Mode::Programmer);
    for id in [CAT, FROM, TO, RESULT] {
        visible(id, !keys);
    }
    let (width, height) = match mode {
        Mode::Standard => (636, 576),
        Mode::Scientific => (848, 576),
        Mode::Programmer => (848, 656),
        Mode::Converter => (478, 348),
    };
    unsafe {
        SetWindowPos(h, std::ptr::null_mut(), 0, 0, px(width), px(height), SWP_NOMOVE | SWP_NOZORDER);
        send(h, WM_SIZE, 0, 0);
        windows_sys::Win32::Graphics::Gdi::InvalidateRect(h, std::ptr::null(), 1);
    }
    update();
}

fn history_width(width: i32) -> i32 {
    let threshold = if MODE.get() == Mode::Standard { 554 } else { 730 };
    if width >= px(threshold) { (width/3).clamp(px(190),px(300)) } else { 0 }
}

fn paint(h: HWND) {
    use winrust_common::{dialog::control_face, style::{self,pal}};
    let p = pal();
    let (cx,cy) = client(h);
    let history = history_width(cx);
    let converter = MODE.get() == Mode::Converter;
    draw::paint(h,|dc,area| {
        draw::fill(dc,&area,p.bg);
        let right = cx - history - px(12);
        let field = RECT{left:px(12),top:px(54),right,bottom:px(126)};
        let fill = if style::style() == style::Style::Normal {style::card()} else {p.bg};
        unsafe {control_face(dc,field,px(8),fill,p.line);}
        if converter {
            unsafe {control_face(dc,RECT{top:px(229),bottom:px(293),..field},px(8),p.bg,p.line);}
            draw::glyph(dc,"\u{E72A}",RECT{left:cx/2-px(16),right:cx/2+px(16),top:px(180),bottom:px(214)},p.dim,12);
        } else if history > 0 {
            let r = RECT{left:cx-history,top:px(54),right:cx-px(12),bottom:cy-px(12)};
            unsafe {control_face(dc,r,px(8),fill,p.line);}
            if send(item(HISTORY),LB_GETCOUNT,0,0) == 0 {
                let mid = (r.top+r.bottom)/2;
                draw::glyph(dc,"\u{E81C}",RECT{top:mid-px(41),bottom:mid,..r},p.dim,22);
                draw::text(dc,t!("Журнал пуст","No history yet"),RECT{top:mid,bottom:mid+px(38),..r},p.dim,
                    &draw::Font::new("Segoe UI",10,400),DT_CENTER|DT_VCENTER|DT_SINGLELINE);
            }
        }
    });
}

pub(super) fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let gap = px(5);
    let pad = px(12);
    let mode = MODE.get();
    let history = history_width(cx);
    let area = cx - history - 2 * pad + gap;
    let name = match mode {
        Mode::Standard => t!("Обычный","Standard"), Mode::Scientific => t!("Инженерный","Scientific"),
        Mode::Programmer => t!("Программист","Programmer"), Mode::Converter => t!("Преобразователь","Converter"),
    };
    unsafe {
        set_text(GetDlgItem(h,tools::FIRST as i32),name);
        let show = mode != Mode::Converter && history > 0 && send(item(HISTORY),LB_GETCOUNT,0,0) > 0;
        ShowWindow(item(HISTORY),if show {SW_SHOWNA} else {SW_HIDE});
        ShowWindow(GetDlgItem(h,tools::SECOND as i32),if mode == Mode::Converter {SW_HIDE} else {SW_SHOWNA});
    }
    tools::at(h,tools::FIRST,pad,px(10),px(152));
    tools::at(h,tools::SECOND,cx-px(120),px(10),px(108));
    place(item(FIELD),px(25),px(69),area-gap-px(26),px(45));
    let mut top = px(134);
    console::redraw(h);
    if mode == Mode::Converter {
        place(item(CAT), pad, top+px(6), cx - 2 * pad, px(240));
        place(item(FROM),pad,px(184),cx/2-pad-px(16),px(240));
        place(item(TO),cx/2+px(16),px(184),cx/2-pad-px(16),px(240));
        place(item(RESULT),px(25),px(242),cx-px(50),px(43));
        return;
    }
    if mode == Mode::Programmer {
        place(item(BASES),pad,top,area-gap,px(76));
        top += px(80);
    }
    let columns = if mode == Mode::Standard { 4 } else { 7 };
    let row = (cy-top-pad+gap)/7;
    let key = |id,x,y,span,n| {
        let left = x*area/n;
        place(item(id),pad+left,top+y*row,(x+span)*area/n-left-gap,if y==6 {cy-pad-top-y*row} else {row-gap});
    };
    for i in 0..4 {
        key(KEY0+BASE.len()+i as usize,i,0,1,4);
    }
    let left = if columns == 4 { 0 } else { 3 };
    for i in 0..24 {
        key(KEY0+i as usize,left+i%4,i/4+1,1,columns);
    }
    for i in 0..12 {
        let y = i/3;
        let rows = if mode == Mode::Scientific {5} else {6};
        let start = top+row+y*rows*row/4;
        let bottom = top+row+(y+1)*rows*row/4;
        let left = (i%3)*area/columns;
        place(item(EXTRA0+i as usize),pad+left,start,(i%3+1)*area/columns-left-gap,bottom-start-gap);
    }
    key(ANGLE,0,6,3,columns);
    if history > 0 {place(item(HISTORY),cx-history+px(10),px(66),history-px(32),cy-px(90));}
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            MAIN_H.set(h as isize);
            let e = ctl(h, "EDIT", "", WS_TABSTOP | (ES_RIGHT | ES_AUTOHSCROLL) as u32, 0, FIELD);
            send(e, WM_SETFONT, font(crate::theme::ui_face(), 20) as usize, 1);
            let history = ctl(h, "LISTBOX", "", WS_TABSTOP | WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32 | WS_HSCROLL, 0, HISTORY);
            send(history,LB_SETITEMHEIGHT,0,px(32) as isize);
            let b = ctl(h, "EDIT", "", (ES_MULTILINE | ES_READONLY) as u32, 0, BASES);
            send(b, WM_SETFONT, font("Consolas", 11) as usize, 1);
            for (i, k) in BASE.iter().chain(&MEMORY).enumerate() {
                let symbol = match *k { "*" => "×", "/" => "÷", "-" => "−", "sqrt" => "√", "^" => "xʸ", other => other };
                let b = ctl(h, "BUTTON", symbol, WS_TABSTOP, 0, KEY0 + i);
                set_kind(b, if *k == "=" { KIND_ACCENT } else if i >= BASE.len() { KIND_FLAT }
                    else if i >= 8 && i%4 != 3 { KIND_NUMBER } else { KIND_OPERATOR });
            }
            store(Num::default());
            for i in 0..12 { set_kind(ctl(h, "BUTTON", "", WS_TABSTOP, 0, EXTRA0 + i),KIND_OPERATOR); }
            set_kind(ctl(h, "BUTTON", "DEG", WS_TABSTOP, 0, ANGLE),KIND_OPERATOR);
            let cat = ctl(h, "COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST as u32, 0, CAT);
            console::filter(cat);
            for (name, _) in categories() {
                send(cat, CB_ADDSTRING, 0, w(name).as_ptr() as isize);
            }
            send(cat, CB_SETCURSEL, 0, 0);
            for id in [FROM, TO] {
                console::filter(ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, id));
            }
            let r = ctl(h, "EDIT", "", (ES_RIGHT | ES_READONLY) as u32, 0, RESULT);
            send(r, WM_SETFONT, font("Segoe UI", 20) as usize, 1);
            fill_units();
            menu(h, &[(t!("Режим", "Mode", ja: "モード", pt: "Modo", zh: "模式", cs: "Režim", ko: "모드", tw: "模式", uk: "Режим", ar: "الوضع", es: "Modo", fr: "Mode", de: "Modus", tr: "Mod", pl: "Tryb"), &[(10, t!("Обычный\tCtrl+1", "Standard\tCtrl+1", ja: "標準\tCtrl+1", pt: "Padrão\tCtrl+1", zh: "标准\tCtrl+1", cs: "Standardní\tCtrl+1", ko: "표준\tCtrl+1", tw: "標準\tCtrl+1", uk: "Звичайний\tCtrl+1", ar: "القياسي\tCtrl+1", es: "Estándar\tCtrl+1", fr: "Standard\tCtrl+1", de: "Standard\tStrg+1", tr: "Standart\tCtrl+1", pl: "Standardowy\tCtrl+1")), (11, t!("Инженерный\tCtrl+2", "Scientific\tCtrl+2", ja: "関数電卓\tCtrl+2", pt: "Científica\tCtrl+2", zh: "科学\tCtrl+2", cs: "Vědecká\tCtrl+2", ko: "공학용\tCtrl+2", tw: "工程\tCtrl+2", uk: "Інженерний\tCtrl+2", ar: "العلمي\tCtrl+2", es: "Científica\tCtrl+2", fr: "Scientifique\tCtrl+2", de: "Wissenschaftlich\tStrg+2", tr: "Bilimsel\tCtrl+2", pl: "Naukowy\tCtrl+2")), (12, t!("Программист\tCtrl+3", "Programmer\tCtrl+3", ja: "プログラマー\tCtrl+3", pt: "Programador\tCtrl+3", zh: "程序员\tCtrl+3", cs: "Programátorská\tCtrl+3", ko: "프로그래머\tCtrl+3", tw: "程式設計師\tCtrl+3", uk: "Програміст\tCtrl+3", ar: "المبرمج\tCtrl+3", es: "Programador\tCtrl+3", fr: "Programmeur\tCtrl+3", de: "Programmierer\tStrg+3", tr: "Programcı\tCtrl+3", pl: "Programisty\tCtrl+3")), (13, t!("Конвертер\tCtrl+4", "Converter\tCtrl+4", ja: "単位変換\tCtrl+4", pt: "Conversor\tCtrl+4", zh: "单位换算\tCtrl+4", cs: "Převodník\tCtrl+4", ko: "변환기\tCtrl+4", tw: "單位轉換器\tCtrl+4", uk: "Конвертер\tCtrl+4", ar: "المحوّل\tCtrl+4", es: "Conversor\tCtrl+4", fr: "Convertisseur\tCtrl+4", de: "Umrechner\tStrg+4", tr: "Dönüştürücü\tCtrl+4", pl: "Konwerter\tCtrl+4"))]),
                (t!("Журнал", "History", ja: "履歴", pt: "Histórico", zh: "历史记录", tw: "歷程記錄", ko: "기록", uk: "Журнал", cs: "Historie", es: "Historial", fr: "Historique", de: "Verlauf", tr: "Geçmiş", pl: "Historia"), &[
                    (history::COPY, t!("Копировать результат", "Copy result", ja: "結果をコピー", pt: "Copiar resultado", zh: "复制结果", tw: "複製結果", ko: "결과 복사", uk: "Копіювати результат", cs: "Kopírovat výsledek", es: "Copiar resultado", fr: "Copier le résultat", de: "Ergebnis kopieren", tr: "Sonucu kopyala", pl: "Kopiuj wynik")),
                    (history::CLEAR, t!("Очистить журнал", "Clear history", ja: "履歴を消去", pt: "Limpar histórico", zh: "清除历史记录", tw: "清除歷程記錄", ko: "기록 지우기", uk: "Очистити журнал", cs: "Vymazat historii", es: "Borrar historial", fr: "Effacer l’historique", de: "Verlauf löschen", tr: "Geçmişi temizle", pl: "Wyczyść historię"))])]);
            console::frame_controls(h,&[]);
            tools::button(h,tools::FIRST,t!("Режим","Mode"));
            tools::button(h,tools::SECOND,t!("Журнал","History"));
        }
        WM_SIZE => layout(h),
        WM_PAINT => paint(h),
        WM_GETMINMAXINFO => {
            let (width,height) = match MODE.get() {
                Mode::Converter => (360,345), Mode::Standard => (336,468),
                Mode::Scientific => (480,468), Mode::Programmer => (480,548)
            };
            unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT{x:px(width),y:px(height)}; }
        }
        WM_COMMAND if tools::handle(h,wp,lp,0) => {}
        WM_SETFOCUS => unsafe { SetFocus(item(FIELD)); },
        WM_CONTEXTMENU if wp as HWND == item(HISTORY) => history::menu(h, lp),
        WM_COMMAND => {
            let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
            match id {
                FIELD if code == EN_CHANGE => {
                    // typed or pasted letters vanish, the caret stays where it was
                    let s = text(item(FIELD));
                    if let Some(new) = RESULT_SHOWN.take().and_then(|r| super::after_result(&r, &s)) {
                        put(&new);
                        return 0;
                    }
                    let good = clean(&s, MODE.get() == Mode::Programmer);
                    if good != s {
                        let mut end = 0u32;
                        send(item(FIELD), EM_GETSEL, 0, &mut end as *mut u32 as isize);
                        let at = (end as usize).saturating_sub(s.encode_utf16().count().saturating_sub(good.encode_utf16().count()));
                        set_text(item(FIELD), &good);
                        send(item(FIELD), EM_SETSEL, at, at as isize);
                    }
                    update();
                }
                CAT if code == CBN_SELCHANGE => {
                    fill_units();
                    update();
                }
                FROM | TO if code == CBN_SELCHANGE => update(),
                HISTORY if code == LBN_DBLCLK => history::take(),
                8 if unsafe { GetFocus() } == item(HISTORY) => history::take(),
                8 => equals(h),
                9 => put(""),
                10 => set_mode(h, Mode::Standard),
                11 => set_mode(h, Mode::Scientific),
                12 => set_mode(h, Mode::Programmer),
                13 => set_mode(h, Mode::Converter),
                16 => {
                    let focus = unsafe { GetFocus() };
                    let field = item(FIELD);
                    let (mut from, mut to) = (0u32, 0u32);
                    send(field, EM_GETSEL, &mut from as *mut u32 as usize, &mut to as *mut u32 as isize);
                    if focus == item(HISTORY) {
                        if let Some(value) = history::chosen() { copy_text(h, &value); }
                    } else if focus == field && from == to {
                        let value = text(field);
                        if !value.is_empty() { copy_text(h, &value); }
                    } else {
                        send(focus, WM_COPY, 0, 0);
                    }
                }
                history::COPY => {
                    if let Some(r) = history::chosen() {
                        copy_text(h, &r);
                    }
                }
                history::CLEAR => history::clear(),
                ANGLE if code == BN_CLICKED => {
                    RADIANS.set(!RADIANS.get());
                    set_text(item(ANGLE), if RADIANS.get() { "RAD" } else { "DEG" });
                    unsafe { SetFocus(item(FIELD)) };
                }
                i if i >= KEY0 && code == BN_CLICKED => {
                    let key = if i >= EXTRA0 {
                        if MODE.get() == Mode::Programmer { PROG[i - EXTRA0] } else { SCI[i - EXTRA0] }
                    } else {
                        BASE.iter().chain(&MEMORY).nth(i - KEY0).copied().unwrap_or("")
                    };
                    press(h, key);
                    unsafe { SetFocus(item(FIELD)) };
                }
                _ => {}
            }
        }
        WM_DESTROY => {
            console::detach(h);
            super::last::keep(MODE.get());
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

