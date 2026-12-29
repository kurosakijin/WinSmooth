//! rust-settings: the first view, one card per area with its most used controls. `layout` places the cards and their parts in
//! logical px; painting and clicks both use it. What takes long to read (network, drives, sound, security) is read in a
//! thread into a `Snap`; the display's modes are read once when the view opens or changes them.

use super::*;
mod layout;
mod paint;
mod system;
mod state;

use layout::{Layout, layout};
pub(super) use paint::{connected_text, paint, subtitle, title};
use state::{DISP, SNAP};
pub(super) use state::{Badge, badge, read_display, refresh, set_volume, take};

pub(super) const WM_SNAP: u32 = 0x8000 + 5; // WM_APP + 5: a new `Snap` is in `NEW`
const TOP: i32 = HEAD + 6;
const GAP: i32 = 10;
const PAD: i32 = 16;
/// The tiles of the last card: the pages they open.
const TILES: [usize; 4] = [SECURITY_PAGE, APPS_PAGE, MENU_PAGE, SHORTCUTS_PAGE];

/// A clickable thing of the overview.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Part {
    /// A card's title: opens the page.
    Title(usize),
    Device,
    NetworkSection(bool),
    Category(usize),
    Bright,
    /// Instead of the brightness on a display that has none to set.
    Scale,
    /// The k-th refresh rate shown.
    Hz(usize),
    Night,
    Res,
    Vol,
    Out,
    Disk,
    Power,
    Net,
    Bt,
    Update,
    Check,
    Tile(usize),
}

fn geometry(cw: i32, dpi: i32) -> Layout {
    let (l, r) = col(cw, dpi);
    layout((r - l) * 96 / dpi.max(1), DISP.with_borrow(|d| d.segs.len()), bright::level().is_some())
}

/// A layout rectangle on screen (device px).
fn place(r: &RECT, cw: i32, dpi: i32, scroll: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let l = col(cw, dpi).0;
    RECT { left: l + p(r.left), top: p(TOP + r.top) - scroll, right: l + p(r.right), bottom: p(TOP + r.bottom) - scroll }
}

/// The most the view can be scrolled (logical px).
pub(super) fn max_scroll(cw: i32, ch: i32, dpi: i32, hub: usize) -> i32 {
    if hub != 0 {
        return (system::height(hub) + 20 - ch * 96 / dpi.max(1)).max(0);
    }
    (TOP + geometry(cw, dpi).height + 12 - ch * 96 / dpi.max(1)).max(0)
}

/// Every part and its rectangle in a view scrolled by `scroll` (device px).
pub(super) fn parts(cw: i32, dpi: i32, scroll: i32, hub: usize) -> Vec<(Part, RECT)> {
    if hub != 0 { return system::parts(cw, dpi, scroll, hub); }
    geometry(cw, dpi).parts.iter().map(|(pt, r)| (*pt, place(r, cw, dpi, scroll))).collect()
}

/// The part under (x, y) (device px): its index, itself and its rectangle.
pub(super) fn at(a: &App, cw: i32, x: i32, y: i32) -> Option<(usize, Part, RECT)> {
    if y < HEAD * a.dpi / 96 {
        return None;
    }
    parts(cw, a.dpi, a.scroll * a.dpi / 96, a.hub).into_iter().enumerate().map(|(i, (pt, r))| (i, pt, r)).find(|(_, _, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

/// A click on a part.
pub(super) unsafe fn press(hwnd: HWND, i: usize, part: Part, r: RECT, x: i32) {
    unsafe {
        match part {
            Part::Device => goto(hwnd, ABOUT_PAGE),
            Part::NetworkSection(proxy) => {
                goto(hwnd, NET_PAGE);
                APP.with_borrow_mut(|a| a.network_section = Some(proxy));
                network_section(hwnd);
            }
            Part::Category(i) => sidebar::category(hwnd, i),
            Part::Title(p) => {
                let origin = APP.with_borrow(|a| a.hub);
                goto(hwnd, p);
                if origin != 0 && system::contains(origin, p) {
                    APP.with_borrow_mut(|a| if !a.home && a.page == p { a.hub = origin; });
                }
            }
            Part::Bright => start_drag(hwnd, Dial::Bright, r.left, r.right, x),
            Part::Vol => start_drag(hwnd, Dial::Sound(audio::Src::Out), r.left, r.right, x),
            Part::Hz(k) => {
                if let Some(i) = DISP.with_borrow(|d| d.segs.get(k).copied()) {
                    choose(hwnd, Op::Hz, i);
                    read_display();
                }
            }
            Part::Night => {
                let last = sys::dword(HKEY_CURRENT_USER, ext::NIGHT, "LastKelvin").filter(|&k| k > 0).unwrap_or(4800);
                ext::set_night(if ext::night_kelvin() > 0 { 0 } else { last });
                DISP.with_borrow_mut(|d| d.night = ext::night_kelvin() > 0);
            }
            Part::Res => open_pick(hwnd, Op::Res, i, r),
            Part::Scale => open_pick(hwnd, Op::Scale, i, r),
            Part::Out => open_pick(hwnd, Op::OutDev, i, r),
            Part::Disk => {
                goto(hwnd, 2);
                APP.with_borrow_mut(|a| {
                    let rows = &a.pages[2].rows;
                    if let Some((i, _)) = rows.iter().enumerate().filter(|(_, row)| matches!(row, Row::Header(_))).nth(1) {
                        a.scroll = row_top(rows, i);
                    }
                });
                clamp_scroll(hwnd, 0);
            }
            Part::Power => goto(hwnd, 2),
            Part::Net => goto(hwnd, NET_PAGE),
            Part::Bt => goto(hwnd, BT_PAGE),
            Part::Update => goto(hwnd, WU_PAGE),
            Part::Check => run_cmd(hwnd, "", Cmd::Check),
            Part::Tile(k) => goto(hwnd, TILES[k]),
        }
    }
}
