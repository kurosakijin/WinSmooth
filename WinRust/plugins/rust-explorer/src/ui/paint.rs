#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use windows_sys::Win32::{UI::Input::KeyboardAndMouse::{GetFocus}};

// ---------- painting ----------

/// GDI+ for anti-aliased rounded shapes (started once in main); fill() falls back to plain GDI without it.
pub fn gdiplus_start() {
    use windows_sys::Win32::Graphics::GdiPlus::{GdiplusStartup, GdiplusStartupInput};
    unsafe {
        let (mut tok, mut inp): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
        inp.GdiplusVersion = 1;
        GdiplusStartup(&mut tok, &inp, ptr::null_mut());
    }
}

/// Fills `r` (right / bottom exclusive) in `c`; `rad` > 0 rounds the corners (rad = corner diameter), anti-aliased.
pub(crate) unsafe fn fill(dc: HDC, r: RECT, c: u32, rad: i32) {
    let rad = winrust_common::style::style().corner_diameter(rad, r.right - r.left, r.bottom - r.top);
    fill_flat(dc, r, c, rad);
    winrust_common::style::finish(dc, r, c, rad);
}

/// Fast flat rectangle fill using the stock DC_BRUSH (no CreateSolidBrush / DeleteObject churn).
pub(crate) unsafe fn fill_rect_solid(dc: HDC, r: &RECT, c: u32) {
    let prev = SetDCBrushColor(dc, c);
    FillRect(dc, r, GetStockObject(DC_BRUSH) as HBRUSH);
    SetDCBrushColor(dc, prev);
}

pub(crate) unsafe fn fill_flat(dc: HDC, r: RECT, c: u32, rad: i32) {
    fill_opacity(dc, r, c, rad, 1.0);
}

pub(crate) unsafe fn fill_opacity(dc: HDC, r: RECT, c: u32, rad: i32, opacity: f32) {
    if opacity <= 0.0 { return; }
    let rad = if winrust_common::style::style().square() { 0 } else { rad };
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let (wd, ht) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    if wd <= 0.0 || ht <= 0.0 { return; }
    if rad <= 0 && opacity >= 1.0 {
        fill_rect_solid(dc, &r, c);
        return;
    }
    let mut g: *mut GpGraphics = ptr::null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        let prev = SetDCBrushColor(dc, c);
        let (ob, op) = (SelectObject(dc, GetStockObject(DC_BRUSH)), SelectObject(dc, GetStockObject(NULL_PEN)));
        RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, rad, rad);
        SelectObject(dc, ob);
        SelectObject(dc, op);
        SetDCBrushColor(dc, prev);
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf); // pixel i spans [i, i+1): straight edges stay crisp
    let (x, y, d) = (r.left as f32, r.top as f32, (rad as f32).min(wd).min(ht));
    let mut path: *mut GpPath = ptr::null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    if rad <= 0 {
        GdipAddPathRectangle(path, x, y, wd, ht);
    } else {
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + wd - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + wd - d, y + ht - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + ht - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    }
    let argb = (((opacity * 255.0).round() as u32) << 24) | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255); // COLORREF -> ARGB
    struct SolidBr(Cell<*mut GpSolidFill>);
    impl Drop for SolidBr { fn drop(&mut self) { let p = self.0.get(); if !p.is_null() { unsafe { GdipDeleteBrush(p as *mut GpBrush); } } } }
    thread_local! { static SOLID_BR: SolidBr = const { SolidBr(Cell::new(ptr::null_mut())) }; }
    let mut br = SOLID_BR.with(|b| b.0.get());
    if br.is_null() {
        if GdipCreateSolidFill(argb, &mut br) == 0 && !br.is_null() { SOLID_BR.with(|b| b.0.set(br)); }
    } else {
        GdipSetSolidFillColor(br, argb);
    }
    if !br.is_null() { GdipFillPath(g, br as *mut GpBrush, path); }
    GdipDeletePath(path);
    GdipDeleteGraphics(g);
}

pub(crate) unsafe fn text(dc: HDC, s: &str, mut r: RECT, c: u32, flags: u32) {
    SetTextColor(dc, c);
    thread_local! { static WIDE: RefCell<Vec<u16>> = RefCell::new(Vec::with_capacity(128)); }
    WIDE.with_borrow_mut(|buf| {
        buf.clear();
        buf.extend(s.encode_utf16());
        DrawTextW(dc, buf.as_ptr(), buf.len() as i32, &mut r, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
    });
}

/// The colour of an error: a red that reads on a light and on a dark window.
pub(crate) fn error_red() -> u32 { mix(winrust_common::style::rgb(224, 48, 48), pal().text, 0.25) }

/// A rounded highlight that eases in on hover and flashes in the accent colour on click; `base` is what it sits on.
pub(crate) unsafe fn glow(dc: HDC, key: i32, r: RECT, base: u32, to: u32, rad: i32, on: bool) {
    let (t, p) = (hv(key, on), press_t(key));
    if t > 0.01 || p > 0.0 { fill(dc, r, mix(mix(base, to, t), pal().accent, 0.45 * p), rad); }
}

/// A folder's colour label, 8 px round.
pub(crate) unsafe fn spot(dc: HDC, cx: i32, cy: i32, c: u32) {
    fill(dc, rc(cx - sc(4), cy - sc(4), cx + sc(4), cy + sc(4)), c, sc(8));
}

pub(crate) unsafe fn paint_chrome(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut cr);
    // everything painting needs from the window state, copied out so nothing is borrowed while drawing
    let snap = ST.with(|c| c.try_borrow().ok().map(|s| (s.tabs.iter().map(|t| label(&t.dir)).collect::<Vec<_>>(), s.active, s.hist.pos > 0 || searching(), s.hist.pos + 1 < s.hist.v.len(), s.thumbs, s.edit, s.dir.clone(), s.tabs.iter().map(|t| caption::icon(&t.dir)).collect::<Vec<_>>(), s.tabs.iter().map(|t| labels::color(&t.dir)).collect::<Vec<_>>())));
    let Some((labels, active, can_back, can_fwd, thumbs, edit, dir, icons, colors)) = snap else { EndPaint(hwnd, &ps); return };
    thread_local!(static FRAME: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
    let dc = FRAME.with(|f| f.get(wdc, cr.right, cr.bottom));
    if dc.is_null() { EndPaint(hwnd, &ps); return; }
    BUSY.set(false);
    caption::background(dc, cr);
    SetBkMode(dc, TRANSPARENT as i32);
    let l = layout(cr.right, labels.len());
    let separate = l.split_search();
    let focused = !edit.is_null() && GetFocus() == edit;
    let query_focus = focused && asking();
    let address_focus = focused && !(separate && asking());
    let searching = SEARCHING.with_borrow(|s| s.clone());
    if separate {
        fill(dc, rc(0, sc(84), cr.right, cr.bottom), mix(pal().bg, pal().text, 0.032), 0);
        fill(dc, rc(0, cr.bottom - 1, cr.right, cr.bottom), pal().line, 0);
        for r in [l.cmds.first(), l.cmds.get(5)].into_iter().flatten() {
            if r.left > sc(15) {
                fill(dc, rc(r.left - sc(7), r.top + sc(8), r.left - sc(7) + 1, r.bottom - sc(8)), pal().line, 0);
            }
        }
    }
    let hot = HOT.get();
    let (f_txt, f_glyph, f_small, f_chip) = (kept_font(13, 400, ui_face()) as HFONT, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT, kept_font(12, 400, winrust_common::style::icon_face()) as HFONT, kept_font(12, 400, ui_face()) as HFONT);
    let of = SelectObject(dc, f_txt);

    // tabs
    let drag = TABDRAG.get().filter(|d| d.moved);
    for (i, t) in l.tabs.iter().enumerate() {
        if t.right <= t.left { continue; }
        let on = i == active;
        let (th, ta) = (hv(TAB + i as i32, hot == TAB + i as i32 || hot == CLOSE + i as i32), hv(TAB_ACTIVE + i as i32, on));
        let p = press_t(TAB + i as i32);
        let tint = colors[i].unwrap_or(pal().accent);
        let selected = mix(caption::surface(), tint, if colors[i].is_some() { 0.18 } else { th * 0.12 });
        let base = mix(mix(pal().hover, selected, ta), tint, 0.22 * p);
        let (picked, pulled) = drag.map_or((false, false), |d| (d.from == i, d.from == i && d.outside && (l.tabs.len() > 1 || !d.target.is_null())));
        let face = if pulled { mix(base, pal().accent, 0.45) } else if picked { mix(base, pal().bg, 0.55) } else { base };
        if on {
            fill(dc, *t, face, sc(16));
            fill_rect_solid(dc, &rc(t.left, t.bottom - sc(9), t.right, t.bottom), face);
            for (y, extra) in [(2, 1), (1, 3)] {
                fill_rect_solid(dc, &rc(t.left - sc(extra), t.bottom - sc(y), t.right + sc(extra), t.bottom), face);
            }
        } else if th > 0.01 || picked {
            fill(dc, rc(t.left, t.top, t.right, t.bottom - sc(2)), face, sc(12));
        }
        SelectObject(dc, kept_font(12, if on { 600 } else { 400 }, "Segoe UI") as HFONT);
        let close = l.close[i];
        let (mut text_r, has_spot) = tab_caption(*t, close, colors[i].is_some());
        if has_spot {
            if let Some(c) = colors[i] { spot(dc, t.left + sc(16), (t.top + t.bottom) / 2, c); }
        } else if text_r.right - t.left >= sc(56) {
            caption::draw_icon(dc, *t, icons[i]);
            text_r.left = t.left + sc(34);
        }
        if text_r.right > text_r.left { text(dc, &labels[i], text_r, mix(pal().dim, pal().text, ta.max(th)), DT_LEFT); }
        if close.right > 0 && (on || th > 0.05) {
            glow(dc, CLOSE + i as i32, close, face, mix(face, pal().text, 0.16), sc(8), hot == CLOSE + i as i32);
            SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
            text(dc, "\u{E8BB}", close, pal().text, DT_CENTER);
        }
    }
    // where a dragged tab would land: the halo in that gap (also while a tab from another explorer is over this window),
    // and a ghost of a locally dragged tab following the pointer
    let local = drag.filter(|d| !d.outside && l.tabs.len() > 1);
    if let Some(slot) = local.map(|d| d.slot).or(REMOTE_HOVER.get()) {
        let gx = tab_gap_x(&l.tabs, slot, sc(12), sc(2));
        fill(dc, rc(gx - sc(5), sc(12), gx + sc(5), sc(32)), mix(pal().bg, pal().accent, 0.28), sc(5));
    }
    if let Some(d) = local {
        if let (Some(from_t), Some(from_label)) = (l.tabs.get(d.from), labels.get(d.from)) {
            let gw = (from_t.right - from_t.left).clamp(sc(76), sc(180));
            let gl = (d.x - gw / 2).clamp(sc(8), (cr.right - sc(8) - gw).max(sc(8)));
            let g = rc(gl, sc(11), gl + gw, sc(33));
            fill(dc, g, pal().accent, sc(8));
            fill(dc, rc(g.left + 1, g.top + 1, g.right - 1, g.bottom - 1), mix(pal().active, pal().accent, 0.10), sc(7));
            SelectObject(dc, f_txt);
            text(dc, from_label, rc(g.left + sc(10), g.top, g.right - sc(10), g.bottom), pal().text, DT_LEFT);
        }
    }
    SelectObject(dc, f_small);
    for (k, r, g, enabled) in [(TABS_PREV, l.tabs_prev, "\u{E76B}", l.can_prev()), (TABS_NEXT, l.tabs_next, "\u{E76C}", l.can_next())] {
        if r.right <= r.left { continue; }
        if enabled { glow(dc, k, r, pal().bg, pal().hover, sc(6), hot == k); }
        text(dc, g, r, if enabled { mix(pal().dim, pal().text, if hot == k { 1.0 } else { 0.4 }) } else { off() }, DT_CENTER);
    }
    if l.plus.right > l.plus.left {
        glow(dc, PLUS, l.plus, pal().bg, pal().hover, sc(6), hot == PLUS);
        text(dc, "\u{E710}", l.plus, pal().text, DT_CENTER);
    }

    // toolbar buttons
    SelectObject(dc, f_glyph);
    for (k, r, g, enabled) in [(BACK, l.back, "\u{E72B}", can_back), (FWD, l.fwd, "\u{E72A}", can_fwd), (UP, l.up, "\u{E74A}", true), (RELOAD, l.reload, "\u{E72C}", true), (SEARCH, l.search, "\u{E721}", true), (VIEW, l.view, if thumbs { "\u{E80A}" } else { "\u{E8FD}" }, true), (MORE, l.more, "\u{E712}", true)] {
        if r.right <= r.left { continue; }
        if k == SEARCH && separate {
            let base = mix(pill(), pal().hover, hv(k, hot == k && !query_focus));
            fill(dc, r, mix(pal().line, pal().accent, hv(2001, query_focus)), sc(18));
            fill(dc, rc(r.left + 1, r.top + 1, r.right - 1, r.bottom - 1), if query_focus { pill() } else { base }, sc(17));
            text(dc, g, rc(r.left, r.top, r.left + sc(38), r.bottom), pal().dim, DT_CENTER);
            continue;
        }
        if enabled { glow(dc, k, r, pal().bg, pal().hover, sc(16), hot == k); }
        text(dc, g, r, if enabled { pal().text } else { off() }, DT_CENTER);
    }
    // the details pane toggle: lit while the pane is shown
    if l.side.right > l.side.left {
        let side_on = crate::details::enabled();
        let side_base = if side_on { mix(pal().bg, pal().accent, 0.16) } else { pal().bg };
        if side_on { fill(dc, l.side, side_base, sc(8)); }
        glow(dc, SIDE, l.side, side_base, pal().hover, sc(8), hot == SIDE);
        text(dc, "\u{E946}", l.side, if side_on { pal().accent } else { pal().text }, DT_CENTER);
    }

    // New button with its drop-down chevron
    if l.new.right > l.new.left {
        glow(dc, NEW, l.new, pal().bg, pal().hover, sc(8), hot == NEW);
        SelectObject(dc, f_glyph);
        text(dc, "\u{E710}", rc(l.new.left + sc(10), l.new.top, l.new.left + sc(26), l.new.bottom), pal().text, DT_CENTER);
        if l.new.right - l.new.left > sc(36) {
            SelectObject(dc, f_txt);
            text(dc, new_label(), rc(l.new.left + sc(30), l.new.top, l.new.right - sc(20), l.new.bottom), pal().text, DT_LEFT);
            SelectObject(dc, f_small);
            text(dc, "\u{E70D}", rc(l.new.right - sc(20), l.new.top, l.new.right - sc(6), l.new.bottom), pal().dim, DT_CENTER);
            SelectObject(dc, f_glyph);
        }
    }

    for (i, r) in l.cmds.iter().enumerate() {
        glow(dc, CMD + i as i32, *r, pal().bg, pal().hover, sc(16), hot == CMD + i as i32);
        text(dc, CMD_GLYPHS[i], *r, pal().text, DT_CENTER);
    }

    // address pill: accent outline while it is being edited
    let f = hv(2000, address_focus);
    fill(dc, l.pill, mix(pal().line, pal().accent, f), sc(18));
    fill(dc, rc(l.pill.left + 1, l.pill.top + 1, l.pill.right - 1, l.pill.bottom - 1), pill(), sc(17));
    SelectObject(dc, f_glyph);
    let address_label = searching.as_ref().filter(|_| recent() || !separate);
    let icon = if recent() && !asking() { "\u{E823}" } else if !separate && (asking() || searching.is_some()) { "\u{E721}" } else { "\u{E838}" };
    text(dc, icon, rc(l.pill.left + sc(10), l.pill.top, l.pill.left + sc(36), l.pill.bottom), pal().dim, DT_CENTER);
    let field = l.query_box();
    let sr = if let Some((chip_label, chip_w)) = scope_chip_metrics(hwnd, &dir, field) {
        let sr = rc((field.right - sc(6) - chip_w).max(field.left + sc(44)), field.top + sc(5), field.right - sc(6), field.bottom - sc(5));
        SCOPE_RECT.set(sr);
        let chip_base = mix(pill(), pal().text, 0.08);
        fill(dc, sr, chip_base, sc(8));
        glow(dc, SCOPE, sr, chip_base, pal().hover, sc(8), hot == SCOPE);
        SelectObject(dc, if chip_w == sc(26) { f_small } else { f_chip });
        text(dc, &chip_label, sr, if hot == SCOPE { pal().text } else { pal().accent }, DT_CENTER);
        sr
    } else {
        let empty = rc(0, 0, 0, 0);
        SCOPE_RECT.set(empty);
        empty
    };
    // not being edited: the path as clickable parts, like Windows 11 Explorer ("C: > Users > me"); the edit box is hidden
    let mut crumbs = vec![];
    let mut drops = vec![];
    let query_end = if sr.right > sr.left { sr.left - sc(8) } else { field.right - sc(12) };
    if separate && !query_focus {
        let q = searching.as_deref().filter(|_| !recent());
        SelectObject(dc, f_txt);
        text(dc, q.unwrap_or_else(|| tip_text(SEARCH)), rc(field.left + sc(40), field.top, query_end, field.bottom), if q.is_some() { pal().text } else { pal().dim }, DT_LEFT);
    }
    if !address_focus {
        let (x0, x1) = (l.pill.left + sc(40), if separate { l.pill.right - sc(12) } else { query_end });
        let (t, b) = (l.pill.top + sc(5), l.pill.bottom - sc(5));
        if let Some(q) = address_label {
            SelectObject(dc, f_txt);
            text(dc, &if recent() { recent_label().to_string() } else { tf!("Результаты для «{q}»", "Results for \u{201C}{q}\u{201D}", ar: "نتائج “{q}”", ja: "「{q}」の検索結果", pt: "Resultados para \u{201C}{q}\u{201D}", zh: "“{q}”的搜索结果", es: "Resultados de «{q}»", de: "Ergebnisse für „{q}“", fr: "Résultats pour « {q} »", tr: "\u{201C}{q}\u{201D} için sonuçlar", tw: "「{q}」的搜尋結果", uk: "Результати для «{q}»", pl: "Wyniki dla „{q}”") }, rc(x0 + sc(6), l.pill.top, x1.max(x0 + sc(6)), l.pill.bottom), pal().accent, DT_LEFT);
        } else {
            let parts = crumbs_of(&dir);
            let width = |s: &str| { let mut r = rc(0, 0, 0, 0); DrawTextW(dc, w(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX); r.right + sc(16) };
            let chev = sc(22);
            SelectObject(dc, f_txt);
            let ws: Vec<i32> = parts.iter().map(|p| width(&p.0)).collect();
            // too long: drop parts from the left; a "..." part then opens the last one dropped
            let mut first = 0;
            while first + 1 < parts.len() && ws[first..].iter().sum::<i32>() + chev * (parts.len() - first) as i32 + if first>0 {width("\u{2026}")+chev} else {0} > x1 - x0 { first += 1; }
            let mut shown: Vec<(String, PathBuf, i32)> = vec![];
            if first > 0 { shown.push(("\u{2026}".into(), parts[first - 1].1.clone(), width("\u{2026}"))); }
            shown.extend(parts[first..].iter().zip(&ws[first..]).map(|(p, &wd)| (p.0.clone(), p.1.clone(), wd)));
            let mut x = x0;
            let last = shown.len().saturating_sub(1);
            for (i, (label, path, wd)) in shown.into_iter().enumerate() {
                if x >= x1 { break; }
                let drop = !no_folder(&path) && !sh::is_portable(&path) && !path.ancestors().any(zipx::browsable);
                let limit = if drop && x1-x > chev+sc(12) {x1-chev} else {x1};
                let r = rc(x, t, (x + wd).min(limit), b);
                glow(dc, CRUMB + i as i32, r, pill(), pal().hover, sc(8), hot == CRUMB + i as i32);
                SelectObject(dc, f_txt);
                text(dc, &label, r, if i == last { pal().text } else { mix(pal().dim, pal().text, if hot == CRUMB + i as i32 { 1.0 } else { 0.35 }) }, DT_CENTER);
                crumbs.push((r, path));
                x = r.right;
                if drop && x+chev<=x1 {
                    let arrow = rc(x, t, x + chev, b);
                    let key = CRUMB_MENU + i as i32;
                    drops.push((arrow, i));
                    glow(dc,key,arrow,pill(),pal().hover,sc(7),hot==key);
                    SelectObject(dc, f_small);
                    text(dc,if hot==key {"\u{E70D}"} else {"\u{E76C}"},arrow,if hot==key {pal().text} else {pal().dim},DT_CENTER);
                    x += chev;
                }
            }
        }
    }
    DROPS.set(drops);
    CRUMBS.set(crumbs);

    fill(dc, rc(0, cr.bottom - 1, cr.right, cr.bottom), pal().line, 0); // hairline under the chrome
    caption::controls(dc, cr.right, GetParent(hwnd));
    caption::present(wdc, dc, cr);
    SelectObject(dc, of);
    if BUSY.get() { winrust_common::frames::next(hwnd, 4); } else { KillTimer(hwnd, 4); }
    EndPaint(hwnd, &ps);
}
