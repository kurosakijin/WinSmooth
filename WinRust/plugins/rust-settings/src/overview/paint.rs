//! Painting the overview: its cards and every part in them.

use super::*;
use std::sync::Arc;

pub(crate) fn connected_text() -> &'static str {
    t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", cs: "Připojeno", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", ko: "연결됨", uk: "Підключено", pl: "Połączono")
}

pub(crate) fn title() -> &'static str {
    t!("Экран и система", "Display & System", ar: "العرض والنظام", ja: "ディスプレイとシステム", pt: "Tela e sistema", zh: "显示与系统", cs: "Displej a systém", es: "Pantalla y sistema", de: "Anzeige und System", fr: "Écran et système", tr: "Ekran ve sistem", tw: "顯示與系統", ko: "디스플레이 및 시스템", uk: "Екран і система", pl: "Ekran i system")
}

pub(crate) fn subtitle() -> String {
    let what = t!("Управление системой", "System controls", ar: "عناصر التحكم في النظام", ja: "システムの操作", pt: "Controles do sistema", zh: "系统控制", cs: "Ovládání systému", es: "Controles del sistema", de: "Systemfunktionen", fr: "Commandes du système", tr: "Sistem denetimleri", tw: "系統控制", ko: "시스템 제어", uk: "Керування системою", pl: "Sterowanie systemem");
    DISP.with_borrow(|d| if d.name.is_empty() { what.into() } else { format!("{what} • {}", d.name) })
}

/// "C: 338 of 476 GB used": how much of the drive is used, in one unit.
fn disk_text(letter: char, free: u64, total: u64) -> String {
    let gb = |b: u64| (b as f64 / (1u64 << 30) as f64).round() as u64;
    format!("{letter}: {}", drive_used_text(&gb(total.saturating_sub(free)).to_string(), &format!("{} GB", gb(total))))
}

pub(crate) unsafe fn paint(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32, scroll: i32, ink: &mut Ink) {
    if a.hub != 0 { return system::paint(mem, a, t, cw, ch, scroll, ink); }
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let lay = geometry(cw, a.dpi);
    let snap = SNAP.with_borrow(Arc::clone);
    let lit_k = fx::FX.with_borrow_mut(|f| f.row_hover(a.hover));
    let on = |r: &RECT| place(r, cw, a.dpi, scroll);
    let visible = |r: &RECT| r.bottom > p(HEAD) && r.top < ch;
    unsafe {
        glass::with_canvas(mem, |g| {
            for c in lay.cards.iter().skip(1).map(on).filter(visible) {
                glass::fill_rounded_on(g, c, t.fg, 0.06, rd(9));
                glass::fill_rounded_on(g, inset(c, 1), t.card, 1.0, rd(8));
            }
            let recommended = on(&lay.cards[1]);
            let storage = on(&lay.cards[2]);
            for (r, is_storage) in [(recommended, false), (storage, true)] {
                if !visible(&r) { continue; }
                let line = |y, h| RECT { left: r.left + p(24), right: r.right - p(24), top: r.top + p(y), bottom: r.top + p(y+h) };
                if !is_storage {
                    ink.bold(20.0, "Recommended settings", line(24, 29), t.fg, DT_LEFT);
                    ink.body(14.0, "Commonly used settings", line(60, 24), t.dim, DT_LEFT);
                } else {
                    let tall = r.bottom - r.top > p(260);
                    let y = if tall { 68 } else { 14 };
                    if tall { ink.icon(30.0, "\u{EDA2}", line(22, 36), t.accent, DT_LEFT); }
                    ink.bold(20.0, "Storage", line(y, 28), t.fg, DT_LEFT);
                    if let Some((letter, free, total)) = snap.disk {
                        let used = total.saturating_sub(free);
                        let ratio = used as f64 / total.max(1) as f64;
                        let text = format!("{}  ({:.0}%)", disk_text(letter, free, total), ratio * 100.0);
                        ink.body(14.0, &text, line(y + 34, 22), t.fg, DT_LEFT);
                        let track = line(y + 68, 4);
                        glass::fill_rounded_on(g, track, t.off, 1.0, rd(4));
                        let right = track.left + ((track.right - track.left) as f64 * ratio) as i32;
                        if right > track.left {
                            glass::fill_rounded_on(g, RECT { right, ..track }, if ratio > 0.95 { sidebar::warn(t) } else { t.accent }, 1.0, rd(4));
                        }
                        if tall {
                            ink.body(13.0, &format!("{} GB available", gb(free)), line(y + 84, 22), t.dim, DT_LEFT);
                        }
                    } else {
                        ink.body(13.0, "System drive", line(y + 34, 22), t.dim, DT_LEFT);
                    }
                }
            }
            for (i, (part, r)) in lay.parts.iter().enumerate() {
                let r = on(r);
                if !visible(&r) {
                    continue;
                }
                let lit = if a.hover == Some(i) { lit_k } else { 0.0 };
                match *part {
                    Part::Device => {
                        if lit > 0.0 { glass::fill_rounded_on(g, r, t.fg, 0.05 * lit, rd(8)); }
                        let width = ((r.right - r.left) * 2 / 5).min(p(120));
                        let h = width * 9 / 16;
                        let y = (r.top + r.bottom - h) / 2;
                        let frame = RECT { left: r.left, right: r.left + width, top: y, bottom: y + h };
                        glass::fill_rounded_on(g, frame, rgb(15, 15, 15), 1.0, rd(6));
                        if snap.wallpaper.0.is_none() { ink.icon(22.0, "\u{E7F4}", frame, t.accent, DT_CENTER); }
                        let r = RECT { top: y - p(4), ..r };
                        let line = |y, h| RECT { left: frame.right + p(16), top: r.top + p(y),
                            right: r.right - p(4), bottom: r.top + p(y+h) };
                        system::DEVICE.with(|(name, model)| {
                            ink.bold(18.0, name, line(7, 24), t.fg, DT_LEFT);
                            ink.body(13.0, model, line(31, 19), t.dim, DT_LEFT);
                        });
                        ink.body(13.0, "Device details", line(51, 21), t.accent, DT_LEFT);
                    }
                    Part::Category(_) | Part::HomeUpdate => {
                        if lit > 0.0 { glass::fill_rounded_on(g, r, t.fg, 0.06 * lit, rd(8)); }
                        let (title, glyph, color, sub) = if *part == Part::HomeUpdate {
                            ("Windows Update", "\u{E895}", rgb(65, 162, 242),
                                snap.checked.as_ref().map_or("Check for updates".into(), |s| format!("Checked {s}")))
                        } else if let Some(net) = &snap.net {
                            (if net.wifi { "Wi-Fi" } else { "Ethernet" }, if net.wifi { "\u{E701}" } else { "\u{E839}" },
                                rgb(65, 162, 242), if net.good { "Connected".into() } else { "No internet".into() })
                        } else {
                            ("Not connected", "\u{E774}", t.dim, "Offline".into())
                        };
                        let y = (r.top + r.bottom) / 2;
                        let left = r.left + p(39);
                        ink.icon(20.0, glyph, RECT { right: left, ..r }, color, DT_CENTER);
                        ink.bold(14.0, title, RECT { left, top: y - p(21), bottom: y, ..r }, t.fg, DT_LEFT);
                        ink.body(12.0, &sub, RECT { left, top: y, bottom: y + p(20), ..r }, t.dim, DT_LEFT);
                    }
                    Part::Recommended(_) | Part::StorageSummary => {
                        let (glyph, title) = match *part {
                            Part::Recommended(APPS_PAGE) => ("\u{E8FD}", "Installed apps"),
                            Part::Recommended(0) => ("\u{E7F4}", "Display"),
                            Part::Recommended(TOPBAR_PAGE) => ("\u{E7F4}", "Taskbar"),
                            Part::Recommended(ABOUT_PAGE) => ("\u{E946}", "About this PC"),
                            _ => ("\u{EDA2}", "Manage storage"),
                        };
                        if lit > 0.0 { glass::fill_rounded_on(g, inset(r, 1), t.fg, 0.04 * lit, rd(6)); }
                        glass::fill_rounded_on(g, RECT { bottom: r.top + 1, ..r }, t.bg, 1.0, 0);
                        ink.icon(20.0, glyph, RECT { right: r.left + p(72), ..r }, t.fg, DT_CENTER);
                        ink.body(14.0, title, RECT { left: r.left + p(66), right: r.right - p(48), ..r }, t.fg, DT_LEFT);
                        ink.icon(12.0, "\u{E76C}", RECT { left: r.right - p(64), ..r }, t.fg, DT_CENTER);
                    }
                    _ => unreachable!(),
                }
            }
        });
        if let Some(path) = snap.wallpaper.0.as_deref() {
            let r = on(&lay.parts[0].1);
            if visible(&r) {
                let w = ((r.right - r.left) * 2 / 5).min(p(120));
                let h = w * 9 / 16;
                let y = (r.top + r.bottom - h) / 2;
                let frame = RECT { left: r.left, right: r.left + w, top: y, bottom: y + h };
                draw::preview_picture(mem, inset(frame, p(3)), rd(4), (Some(path), snap.wallpaper.1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_text_includes_drive_letter_and_used_of_total() {
        assert_eq!(disk_text('C', 190 << 30, 1862 << 30), format!("C: {}", drive_used_text("1672", "1862 GB")));
        assert_eq!(disk_text('D', 600 << 30, 500 << 30), format!("D: {}", drive_used_text("0", "500 GB")));
    }
}
