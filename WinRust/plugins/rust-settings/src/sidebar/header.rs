//! The Settings header shares its hit targets with the window drag area.

use super::*;

pub(super) fn header(dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    RECT { left: p(8), top: p(8), right: p(40), bottom: p(42) }
}

pub(crate) fn header_at(dpi: i32, x: i32, y: i32) -> Option<Nav> {
    let r = header(dpi);
    (x >= r.left && x < r.right && y >= r.top && y < r.bottom).then_some(Nav::Logo)
}

pub(super) fn labels(ink: &mut Ink, lg: RECT, dpi: i32, t: &Theme) {
    let p = |v: i32| v * dpi / 96;
    ink.icon(13.0, "\u{E72B}", lg, t.fg, DT_CENTER);
    ink.body(12.0, "Settings", RECT { left: p(50), top: 0, right: p(148), bottom: p(48) }, t.fg, DT_LEFT);
}
