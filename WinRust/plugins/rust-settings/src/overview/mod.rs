//! rust-settings: the first view, one card per area with its most used controls. `layout` places the cards and their parts in
//! logical px; painting and clicks both use it. What takes long to read (network, drives, sound, security) is read in a
//! thread into a `Snap`; the display's modes are read once when the view opens or changes them.

use super::*;
mod layout;
mod paint;
mod system;
mod extra;
mod state;

use layout::{Layout, layout};
pub(super) use paint::{connected_text, paint, subtitle, title};
use state::{DISP, SNAP, Snap};
pub(super) use state::{Badge, badge, read_display, refresh, set_volume, take};

pub(super) const WM_SNAP: u32 = 0x8000 + 5; // WM_APP + 5: a new `Snap` is in `NEW`
const TOP: i32 = HEAD + 6;
const GAP: i32 = 10;
/// A clickable thing of the overview.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Part {
    /// A card's title: opens the page.
    Title(usize),
    Device,
    NetworkSection(bool),
    Category(usize),
    Recommended(usize),
    StorageSummary,
    HomeUpdate,
    Disk,
    Power,
    Update,
    Check,
    Radio(u8),
    Section(usize, &'static str),
    Action(&'static str),
    DeviceTile(usize),
    AddDevice,
    Latest,
    UpdateOffer,
    Group(&'static str),
}

fn geometry(cw: i32, dpi: i32) -> Layout {
    let (l, r) = col(cw, dpi);
    layout((r - l) * 96 / dpi.max(1))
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
pub(super) unsafe fn press(hwnd: HWND, _i: usize, part: Part, r: RECT, x: i32) {
    unsafe {
        match part {
            Part::Device => goto(hwnd, ABOUT_PAGE),
            Part::NetworkSection(proxy) => {
                goto(hwnd, NET_PAGE);
                APP.with_borrow_mut(|a| a.network_section = Some(if proxy { "Proxy" } else { "DNS" }));
                network_section(hwnd);
            }
            Part::Category(i) => sidebar::category(hwnd, i),
            Part::Recommended(page) => goto(hwnd, page),
            Part::HomeUpdate => sidebar::category(hwnd, 11),
            Part::Title(BT_PAGE) if r.bottom-r.top >= APP.with_borrow(|a| 60*a.dpi/96) && APP.with_borrow(|a| {
                let p = |v| v * a.dpi / 96;
                a.hub == 2 && r.right-r.left >= p(490) && (r.right-p(178)..r.right-p(46)).contains(&x)
            }) => extra::press(hwnd, Part::AddDevice, r, x),
            Part::Title(p) => {
                let origin = APP.with_borrow(|a| a.hub);
                goto(hwnd, p);
                if origin != 0 && system::contains(origin, p) {
                    APP.with_borrow_mut(|a| if !a.home && a.page == p { a.hub = origin; });
                }
            }
            Part::Disk | Part::StorageSummary => {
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
            Part::Update => sidebar::category(hwnd, 11),
            Part::Check => if wu::state().busy.is_none() { wu::check(ping); ping(); },
            _ => extra::press(hwnd, part, r, x),
        }
    }
}
