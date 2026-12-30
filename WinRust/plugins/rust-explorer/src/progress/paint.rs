//! Layout, formatting, hit-testing, and GDI painting for the progress dialog.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{HOVER, SNAP, Snap};
use super::panel::Action;
use crate::*;
use std::mem::zeroed;
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, EndPaint, HDC, HFONT, PAINTSTRUCT,
        SelectObject, SetBkMode, SRCCOPY,
        DT_CENTER, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, TRANSPARENT,
    },
    UI::WindowsAndMessaging::GetClientRect,
};

pub(super) struct Lay { pause: RECT, cancel: RECT, details: RECT, options: RECT }

/// Bottom-right buttons: Pause/Resume next to Cancel/Close, tight to the bottom edge so the detail lines above
/// (in particular a long "current file" name) never run under them.
pub(super) fn lay(w: i32, h: i32) -> Lay {
    let pad = ui::sc(24);
    let (bw, bh) = (ui::sc(102), ui::sc(34));
    let bottom = h - ui::sc(14);
    let cancel = RECT { left: w - pad - bw, top: bottom - bh, right: w - pad, bottom };
    let pause = RECT { left: cancel.left - ui::sc(8) - bw, top: cancel.top, right: cancel.left - ui::sc(8), bottom: cancel.bottom };
    let options = RECT { left: pause.left - ui::sc(116), right: pause.left - ui::sc(8), ..pause };
    let details = RECT { left: pad - ui::sc(6), right: options.left - ui::sc(6), ..pause };
    Lay { pause, cancel, details, options }
}

pub(super) unsafe fn hit(hw: HWND, x: i32, y: i32) -> Action {
    let mut rc: RECT = zeroed();
    GetClientRect(hw, &mut rc);
    let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    ui::at_dpi_of(hw, || SNAP.with_borrow(|s| {
        let Some(s) = s.as_ref() else { return Action::None };
        if let Some(panel) = &s.panel {
            return panel.buttons(rc).into_iter().find(|(_, r, _)| inside(r)).map_or(Action::None, |(action, _, _)| action);
        }
        let l = lay(rc.right, rc.bottom);
        if inside(&l.details) { Action::Details } else if inside(&l.cancel) { Action::Cancel } else if !s.done && inside(&l.options) && crate::actions::copy_active() { Action::Options } else if !s.done && inside(&l.pause) { Action::Pause } else { Action::None }
    }))
}

/// Remaining time in short units ("1 min 5 s", "30 s", "1 h 2 min"), localized.
fn fmt_duration(secs: u64) -> String {
    let s = secs.max(1);
    if s < 60 {
        tf!("{} с", "{} s", ar: "{} ثانية", ja: "{} 秒", pt: "{} s", zh: "{} 秒", es: "{} s", de: "{} s", fr: "{} s", tr: "{} sn", tw: "{} 秒", uk: "{} с", pl: "{} s", s)
    } else if s < 3600 {
        let (m, rest) = (s / 60, s % 60);
        if rest == 0 {
            tf!("{} мин", "{} min", ar: "{} دقيقة", ja: "{} 分", pt: "{} min", zh: "{} 分钟", es: "{} min", de: "{} Min.", fr: "{} min", tr: "{} dk", tw: "{} 分鐘", uk: "{} хв", pl: "{} min", m)
        } else {
            tf!("{} мин {} с", "{} min {} s", ar: "{} دقيقة {} ثانية", ja: "{} 分 {} 秒", pt: "{} min {} s", zh: "{} 分 {} 秒", es: "{} min {} s", de: "{} Min. {} s", fr: "{} min {} s", tr: "{} dk {} sn", tw: "{} 分 {} 秒", uk: "{} хв {} с", pl: "{} min {} s", m, rest)
        }
    } else {
        let (hrs, m) = (s / 3600, s % 3600 / 60);
        tf!("{} ч {} мин", "{} h {} min", ar: "{} ساعة {} دقيقة", ja: "{} 時間 {} 分", pt: "{} h {} min", zh: "{} 小时 {} 分钟", es: "{} h {} min", de: "{} Std. {} Min.", fr: "{} h {} min", tr: "{} sa {} dk", tw: "{} 小時 {} 分鐘", uk: "{} год {} хв", pl: "{} godz. {} min", hrs, m)
    }
}

fn speed_text(bps: u64) -> String {
    tf!("{} /с", "{}/s", ar: "{} /s", ja: "{} /秒", pt: "{} /s", zh: "{} /秒", es: "{} /s", de: "{} /s", fr: "{} /s", tr: "{} /sn", tw: "{} /秒", uk: "{} /с", pl: "{} /s", crate::size_text(bps))
}

fn pause_label(paused: bool) -> &'static str {
    if paused {
        t!("Продолжить", "Resume", ar: "استئناف", ja: "再開", pt: "Retomar", zh: "继续", es: "Reanudar", de: "Fortsetzen", fr: "Reprendre", tr: "Sürdür", tw: "繼續", uk: "Продовжити", pl: "Wznów")
    } else {
        t!("Пауза", "Pause", ar: "إيقاف مؤقت", ja: "一時停止", pt: "Pausar", zh: "暂停", es: "Pausar", de: "Anhalten", fr: "Suspendre", tr: "Duraklat", tw: "暫停", uk: "Пауза", pl: "Wstrzymaj")
    }
}

pub(super) unsafe fn draw_button(dc: HDC, r: RECT, label: &str, primary: bool, hot: bool) {
    let p = ui::pal();
    let bg = if primary {
        if hot { winrust_common::style::mix(p.accent, p.text, 0.15) } else { p.accent }
    } else if hot {
        winrust_common::style::mix(p.bg, p.text, 0.14)
    } else {
        winrust_common::style::mix(p.bg, p.text, 0.08)
    };
    ui::fill(dc, r, if primary { bg } else { winrust_common::style::mix(bg, p.text, 0.11) }, ui::sc(9));
    if !primary {
        ui::fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 }, bg, ui::sc(8));
    }
    let f = ui::kept_font(14, 400, ui::ui_face()) as HFONT;
    let old = SelectObject(dc, f);
    let fg = if primary { winrust_common::style::on_accent() } else { p.text };
    ui::text(dc, label, r, fg, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    SelectObject(dc, old);
}

/// Draws into a back buffer and blits it to `target` in one operation, so a repaint never shows intermediate
/// states (#3178): the pattern appchooser's view and the batch-rename dialog already use.
unsafe fn present_buffered(target: HDC, w: i32, h: i32, draw: impl FnOnce(HDC)) {
    let mem = CreateCompatibleDC(target);
    let bmp = CreateCompatibleBitmap(target, w, h);
    let old = SelectObject(mem, bmp);
    draw(mem);
    BitBlt(target, 0, 0, w, h, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
}

pub(super) unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(hw, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(hw, &mut rc);
    if rc.right <= 0 || rc.bottom <= 0 {
        EndPaint(hw, &ps);
        return;
    }
    // The whole dialog into a back buffer, one blit to the screen: drawing straight to the window DC shows every
    // intermediate state as a flash on each 120 ms tick during a fast copy (#3178).
    present_buffered(dc, rc.right, rc.bottom, |mem| ui::at_dpi_of(hw, || unsafe { paint_into(mem, rc) }));
    EndPaint(hw, &ps);
}

/// The dialog itself, drawn into whatever DC it is given - the back buffer of `paint`.
fn transfer_color(s: &Snap) -> u32 {
    use winrust_common::style::rgb;
    if s.failed || s.cancelled { rgb(223,89,85) }
    else if s.paused || s.panel.is_some() { rgb(219,162,52) }
    else { ui::pal().accent }
}

unsafe fn graph_speed(dc: HDC, r: RECT, snap: &Snap) {
    use winrust_common::style::mix;
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let p = ui::pal();
    let color = transfer_color(snap);
    let (width,height) = (r.right-r.left,r.bottom-r.top);
    let grid = mix(p.bg, p.text, 0.105);
    for i in 0..=2 {
        let y = r.top + (height - 1) * i / 2;
        ui::fill_rect_solid(dc, &RECT { top: y, bottom: y + 1, ..r }, grid);
    }
    super::GRAPH.with_borrow(|samples| {
        if samples.len() < 2 {
            let y = (r.top + r.bottom) / 2;
            let radius = ui::sc(3);
            ui::fill(dc, RECT { left: r.left, right: r.left + radius * 2, top: y - radius, bottom: y + radius }, color, radius * 2);
            return;
        }
        let peak = samples.iter().copied().max().unwrap_or(1).max(1);
        let mut points = Vec::with_capacity(samples.len()+3);
        for (i,&value) in samples.iter().enumerate() {
            let x = r.left + 1 + (width - 3) * i as i32 / (samples.len() as i32 - 1).max(1);
            let y = r.bottom - 2 - ((height-4) as f64*0.88*(value as f64/peak as f64)) as i32;
            points.push(Point{X:x,Y:y});
        }
        let n=points.len();
        points.push(Point{X:points[n-1].X,Y:r.bottom-1});
        points.push(Point{X:r.left+1,Y:r.bottom-1});
        let shade = mix(p.bg, color, 0.18);
        let argb = |c: u32| 0xff000000 | (c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255);
        let mut g = std::ptr::null_mut();
        if GdipCreateFromHDC(dc, &mut g) != 0 { return; }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        let mut brush = std::ptr::null_mut();
        if GdipCreateSolidFill(argb(shade), &mut brush) == 0 {
            GdipFillPolygonI(g, brush.cast(), points.as_ptr(), points.len() as i32, FillModeWinding);
            GdipDeleteBrush(brush.cast());
        }
        let mut pen = std::ptr::null_mut();
        if GdipCreatePen1(argb(color), ui::sc(2) as f32, UnitPixel, &mut pen) == 0 {
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawLinesI(g, pen, points.as_ptr(), n as i32);
            GdipDeletePen(pen);
        }
        GdipDeleteGraphics(g);
    });
}

unsafe fn paint_into(dc: HDC, rc: RECT) {
    let p = ui::pal();
    ui::fill(dc, rc, p.bg, 0);
    let font = |size, weight| ui::kept_font(size, weight, ui::ui_face()) as HFONT;
    let f_body = font(14, 400);
    let f_small = font(13, 400);
    let f_icon = ui::kept_font(15, 400, winrust_common::style::icon_face()) as HFONT;
    let snap = SNAP.with_borrow(|s| s.clone()).unwrap_or(Snap {
        what: t!("Выполнение операции", "Working…", ar: "جارٍ العمل…", ja: "処理中…", pt: "Trabalhando…", zh: "正在执行操作…", es: "Trabajando…", de: "Wird ausgeführt…", fr: "Opération en cours…", tr: "Çalışılıyor…", tw: "正在執行操作…", uk: "Виконується…", pl: "W toku…").to_string(),
        current: String::new(), files: 0, total_files: 0, bytes: 0, total_bytes: 0, pct: 0, done: false, failed: false, cancelled: false, paused: false, speed: 0, eta: None, panel: None,
    });
    let pad = ui::sc(24);
    let top = ui::sc(14);
    // Heading (operation name) and the big percentage at the right, like Windows 11's file dialog.
    let ofh = SelectObject(dc, font(21, 600));
    let title = if snap.done && snap.cancelled {
        t!("Отменено", "Cancelled", ar: "أُلغي", ja: "キャンセルされました", pt: "Cancelado", zh: "已取消", es: "Cancelado", de: "Abgebrochen", fr: "Annulé", tr: "İptal edildi", tw: "已取消", uk: "Скасовано", pl: "Anulowano").to_string()
    } else if snap.done && snap.failed {
        t!("Не удалось", "Failed", ar: "فشل", ja: "失敗", pt: "Falhou", zh: "失败", es: "Falló", de: "Fehlgeschlagen", fr: "Échec", tr: "Başarısız", tw: "失敗", uk: "Не вдалося", pl: "Niepowodzenie").to_string()
    } else if snap.done {
        t!("Готово", "Completed", ar: "اكتمل", ja: "完了", pt: "Concluído", zh: "已完成", es: "Completado", de: "Abgeschlossen", fr: "Terminé", tr: "Tamamlandı", tw: "已完成", uk: "Завершено", pl: "Ukończono").to_string()
    } else {
        if super::ROUTE.with_borrow(Option::is_some) && snap.total_files > 0 {
            let unit = if snap.total_files == 1 { t!("элемент", "item") } else { t!("элементов", "items") };
            format!("{} {} {unit}", snap.what, snap.total_files)
        } else { snap.what.clone() }
    };
    SetBkMode(dc, TRANSPARENT as i32);
    let right = rc.right - pad;
    let band = |y: i32, height: i32| RECT { left: pad, right, top: ui::sc(y), bottom: ui::sc(y + height) };
    let status = transfer_color(&snap);
    ui::text(dc, &title, RECT { top, right: right - ui::sc(84), ..band(14, 30) }, p.text, DT_LEFT);
    ui::text(dc, &format!("{}%", snap.pct), RECT { left: right - ui::sc(84), ..band(14, 30) }, status, DT_RIGHT);

    let route = band(49, 24);
    super::ROUTE.with_borrow(|path| {
        if let Some((from, to)) = path {
            let glyph = ui::sc(23);
            let space = (right - pad - 2 * glyph - ui::sc(36)).max(0);
            let folder = |x, end, name: &str| {
                SelectObject(dc, f_icon);
                ui::text(dc, "\u{E8B7}", RECT { left: x, right: x + glyph, ..route }, p.accent, DT_LEFT);
                SelectObject(dc, f_body);
                ui::text(dc, name, RECT { left: x + glyph, right: end, ..route }, p.text, DT_LEFT);
            };
            SelectObject(dc, f_body);
            let width = |name: &str| {
                let mut extent = windows_sys::Win32::Foundation::SIZE::default();
                let text: Vec<_> = name.encode_utf16().collect();
                windows_sys::Win32::Graphics::Gdi::GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut extent);
                extent.cx + ui::sc(2)
            };
            let split = pad + glyph + width(from).min(space - width(to).min(space / 2));
            folder(pad, split, from);
            SelectObject(dc, f_icon);
            ui::text(dc, "\u{E72A}", RECT { left: split, right: split + ui::sc(36), ..route }, p.dim, DT_CENTER);
            folder(split + ui::sc(36), right, to);
        } else {
            SelectObject(dc, f_body);
            ui::text(dc, &snap.current, route, p.dim, DT_LEFT);
        }
    });

    let bar = band(87, 6);
    ui::fill(dc, bar, winrust_common::style::mix(p.bg, p.text, 0.14), ui::sc(6));
    let w = (bar.right - bar.left) * snap.pct.min(100) as i32 / 100;
    if w > 0 { ui::fill(dc, RECT { right: pad + w, ..bar }, status, ui::sc(6)); }
    SelectObject(dc, f_body);
    let eta_lbl = if snap.panel.is_some() {
        t!("Файл занят", "File in use", ar: "الملف قيد الاستخدام", ja: "ファイルは使用中です", pt: "Arquivo em uso", zh: "文件正在使用", cs: "Soubor se používá", es: "Archivo en uso", de: "Datei wird verwendet", fr: "Fichier utilisé", tr: "Dosya kullanımda", tw: "檔案正在使用中", ko: "사용 중인 파일", uk: "Файл зайнятий", pl: "Plik w użyciu").to_owned()
    } else if snap.done {
        String::new()
    } else if snap.paused {
        t!("Приостановлено", "Paused", ar: "متوقف مؤقتًا", ja: "一時停止中", pt: "Pausado", zh: "已暂停", es: "En pausa", de: "Angehalten", fr: "En pause", tr: "Duraklatıldı", tw: "已暫停", uk: "Призупинено", pl: "Wstrzymane").to_string()
    } else if let Some(secs) = snap.eta {
        tf!("Осталось примерно: {}", "About {} remaining", ar: "تبقّى نحو {}", ja: "残り約 {}", pt: "Cerca de {} restante", zh: "剩余时间：约 {}", es: "Quedan aprox. {}", de: "Noch etwa {}", fr: "Environ {} restant", tr: "Yaklaşık {} kaldı", tw: "剩餘時間：約 {}", uk: "Залишилося приблизно: {}", pl: "Pozostało około: {}", fmt_duration(secs))
    } else {
        t!("Расчёт оставшегося времени…", "Calculating remaining time…", ar: "جارٍ حساب الوقت المتبقي…", ja: "残り時間を計算しています…", pt: "Calculando tempo restante…", zh: "正在计算剩余时间…", es: "Calculando el tiempo restante…", de: "Verbleibende Zeit wird berechnet…", fr: "Calcul du temps restant…", tr: "Kalan süre hesaplanıyor…", tw: "正在計算剩餘時間…", uk: "Обчислення часу, що залишився…", pl: "Obliczanie pozostałego czasu…").to_string()
    };
    let status_row = band(100, 24);
    let stopped = snap.paused || snap.panel.is_some();
    ui::text(dc, &eta_lbl, RECT { right: if super::DETAILED.get() { right } else { right - ui::sc(146) }, ..status_row }, if stopped { status } else { p.dim }, DT_LEFT);
    if !super::DETAILED.get() && !snap.done && !stopped && snap.speed > 0 {
        ui::text(dc, &speed_text(snap.speed), RECT { left: right - ui::sc(144), ..status_row }, p.text, DT_RIGHT);
    }

    let l = lay(rc.right, rc.bottom);
    let hot = HOVER.get();
    if snap.panel.is_none() {
        let footer = l.pause.top - ui::sc(14);
        ui::fill_rect_solid(dc, &RECT { top: footer, ..rc }, winrust_common::style::mix(p.bg, p.text, 0.035));
        ui::fill_rect_solid(dc, &RECT { top: footer, bottom: footer + 1, ..rc }, p.line);
        if super::DETAILED.get() {
            let card = band(137, 75);
            ui::fill(dc, card, winrust_common::style::mix(p.bg, p.text, 0.13), ui::sc(16));
            ui::fill(dc, RECT { left: pad+1, right: right-1, top: card.top+1, bottom: card.bottom-1 },
                winrust_common::style::mix(p.bg, p.text, 0.044), ui::sc(15));
            let graph = RECT { left: pad + ui::sc(185), right: right - ui::sc(16), ..band(151, 46) };
            let rate = if snap.paused { speed_text(0) }
                else if snap.speed > 0 { speed_text(snap.speed) }
                else { "—".to_owned() };
            SelectObject(dc, f_small);
            ui::text(dc, "Transfer speed", RECT { left: pad + ui::sc(16), right: graph.left, ..band(146, 20) }, p.dim, DT_LEFT);
            SelectObject(dc, font(18, 600));
            ui::text(dc, &rate, RECT { left: pad + ui::sc(16), right: graph.left - ui::sc(6), ..band(168, 29) }, p.text, DT_LEFT);
            if super::GRAPH.with_borrow(|g| !g.is_empty()) {
                graph_speed(dc, graph, &snap);
            } else {
                let glyph = if snap.failed || snap.cancelled { "\u{E711}" } else if snap.done { "\u{E73E}" }
                    else if stopped { "\u{E769}" } else { "\u{E895}" };
                SelectObject(dc, ui::kept_font(22, 400, winrust_common::style::icon_face()) as HFONT);
                ui::text(dc, glyph, graph, status, DT_RIGHT);
            }
            let info = band(221, 22);
            let stats = band(244, 22);
            let name = std::path::Path::new(&snap.current).file_name().and_then(|s| s.to_str()).unwrap_or(&snap.current);
            let target = super::ROUTE.with_borrow(|r| r.as_ref().map(|(_, to)| to.clone()));
            let file = if name.is_empty() { target.as_deref().unwrap_or(&snap.what) } else { name };
            let count = if snap.total_files == 0 { format!("{} items", snap.files) }
                else if snap.total_files == 1 { format!("{} of 1 item", snap.files) }
                else { format!("{} of {} items", snap.files, snap.total_files) };
            SelectObject(dc, f_icon);
            ui::text(dc, "\u{E8A5}", RECT { right: pad + ui::sc(23), ..info }, p.dim, DT_LEFT);
            SelectObject(dc, f_body);
            ui::text(dc, file, RECT { left: pad + ui::sc(23), right: right - ui::sc(155), ..info }, p.text, DT_LEFT);
            SelectObject(dc, f_small);
            ui::text(dc, &count, RECT { left: right - ui::sc(150), ..info }, p.dim, DT_RIGHT);
            if snap.total_bytes > 0 {
                let left = snap.total_bytes.saturating_sub(snap.bytes);
                let sizes = format!("{} of {}", crate::size_text(snap.bytes), crate::size_text(snap.total_bytes));
                ui::text(dc, &sizes, stats, p.dim, DT_LEFT);
                ui::text(dc, &format!("{} remaining", crate::size_text(left)), stats, p.dim, DT_RIGHT);
            }
        }
        if hot == Action::Details { ui::fill(dc, l.details, p.active, ui::sc(8)); }
        let (glyph, label) = if super::DETAILED.get() { ("\u{E70E}", "Fewer details") } else { ("\u{E70D}", "More details") };
        SelectObject(dc, f_icon);
        ui::text(dc, glyph, RECT { left: pad, right: pad + ui::sc(20), ..l.details }, p.dim, DT_LEFT);
        SelectObject(dc, f_body);
        ui::text(dc, label, RECT { left: pad + ui::sc(26), ..l.details }, p.text, DT_LEFT);
    }
    if !snap.done && snap.panel.is_none() {
        if crate::actions::copy_active() {
            let count = crate::actions::waiting();
            let label = if count > 0 { format!("Queue ({count})") } else { crate::workspace::speed_label() };
            draw_button(dc, l.options, &label, false, hot == Action::Options);
        }
        draw_button(dc, l.pause, pause_label(snap.paused), true, hot == Action::Pause);
    }
    let close_label = if snap.done {
        t!("Закрыть", "Close", ar: "إغلاق", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", uk: "Закрити", pl: "Zamknij")
    } else {
        t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", uk: "Скасувати", pl: "Anuluj")
    };
    if let Some(panel) = snap.panel {
        SelectObject(dc, f_body);
        panel.paint(dc, rc, hot);
    } else {
        draw_button(dc, l.cancel, close_label, snap.done, hot == Action::Cancel);
    }

    SelectObject(dc, ofh);

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaining_time_formats_in_short_units() {
        let text = fmt_duration(75);
        assert!(text.contains("1") && text.contains("15"), "{text}");
        assert!(!fmt_duration(5).is_empty());
        assert!(!fmt_duration(3725).is_empty());
    }

    /// #3178: a repaint must never show intermediate states. The whole dialog is drawn into a back buffer and
    /// blitted in one operation; this pins both halves of that: the drawing lands on a different DC, and one
    /// blit delivers it to the window.
    #[test]
    fn present_buffered_draws_into_a_back_buffer_and_blits_it_to_the_target() {
        unsafe { present_buffered_body() }
    }

    unsafe fn present_buffered_body() {
        use std::ptr;
        use windows_sys::Win32::Graphics::Gdi::{CreateSolidBrush, FillRect, GetDC, GetPixel, ReleaseDC};
        // The target is a memory bitmap primed with a sentinel colour: GetPixel on a bitmap DC is
        // deterministic, unlike a window surface that was never composited.
        let screen = GetDC(ptr::null_mut());
        let target = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, 64, 48);
        SelectObject(target, bmp);
        let p = ui::pal();
        let full = RECT { left: 0, top: 0, right: 64, bottom: 48 };
        let sentinel = CreateSolidBrush(p.bg);
        FillRect(target, &full, sentinel);
        let accent = CreateSolidBrush(p.accent);
        let mut saw_other_dc = false;
        present_buffered(target, 64, 48, |mem| {
            saw_other_dc = mem != target; // the drawing must land in a back buffer, not on the target
            FillRect(mem, &full, accent);
        });
        DeleteObject(sentinel);
        DeleteObject(accent);
        assert!(saw_other_dc, "a repaint must draw into a back buffer, not the target DC");
        assert_eq!(GetPixel(target, 32, 24), p.accent, "one blit must deliver the whole back buffer");
        DeleteObject(bmp);
        DeleteDC(target);
        ReleaseDC(0 as _, screen);
    }
}
