//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if st.task_view {
        return ((ctx.w - 48.0).max(1.0), (ctx.h - 64.0).max(1.0));
    }
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    if ui.st.task_view { return task_view(ui); }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let (cols, w, h) = grid(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let (x, y) = cell(i, st.switch.len(), cols);
        let r = rect(left + x * w, a.y + y * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.p.fill(shot, 11.0, c.card);
        if win.minimized {
            // The window manager keeps the last picture of it, which covers this. One that was never open has none.
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        }
        ui.out.thumbs.push((*hwnd, shot));
    }
}

fn overview_grid(n: usize, w: f32, h: f32) -> (usize, f32, f32) {
    let n = n.max(1);
    let tile = |cols: usize| {
        let rows = n.div_ceil(cols);
        let height = h / rows as f32;
        let width = (w / cols as f32).min(490.0).min((height - 48.0).max(height * 0.5) * 1.65);
        (cols, width, (width / 1.65 + 48.0).min(height))
    };
    (1..=n).map(tile).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).unwrap()
}

fn task_view(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut area = ui.p.area();
    let rail = area.cut_bottom((area.h * 0.21).clamp(88.0, 156.0));
    ui.p.fill(rail, 0.0, c.card);
    let d = &st.desktops;
    let width = ((rail.h - 52.0) * 1.78 + 18.0).min(rail.w / 3.0);
    let count = d.len().min(((rail.w / width) as usize).saturating_sub(1).max(1));
    let first = d.current.saturating_sub(count / 2).min(d.len() - count);
    let slots = count + usize::from(d.len() < crate::desktops::LIMIT);
    let left = rail.cx() - slots as f32 * width * 0.5;
    for pos in 0..slots {
        let add = pos == count;
        let index = if add { d.len() } else { first + pos };
        let active = index == d.current;
        let label = if add { tr("New desktop").to_string() } else { crate::desktops::label(st, index) };
        let tile = rect(left + pos as f32 * width, rail.y + 6.0, width, rail.h - 12.0);
        let mut card = tile.inset(9.0, 6.0);
        ui.text(&label, card.cut_top(28.0), 13.0, 500, if active { c.text } else { c.dim });
        ui.p.fill(card, 8.0, c.track);
        if add {
            ui.p.icon(g::ADD, card, 24.0, c.text);
        } else if let Some(wallpaper) = &st.wallpaper {
            ui.p.image(wallpaper, card, 8.0, 1.0);
        } else {
            ui.p.icon(g::WINDOW, card, 21.0, c.dim);
        }
        ui.p.stroke(card, 8.0, 1.0, c.line);
        if active { ui.p.stroke(card.inset(-2.0, -2.0), 10.0, 2.0, c.accent); }
        let s = ui.spot(tile.inset(3.0, 0.0), &label, 10.0, Act::Desktop(index));
        if !add {
            s.role = Role::Radio(active);
            s.alt = Act::Open(What::Menu(Menu::DesktopTools(index)));
            s.tip = Some("Right-click for desktop options".into());
        }
    }
    if let Some(f @ Field::DesktopName(_)) = st.field {
        let mut row = area.cut_top(52.0).inset(28.0, 8.0);
        ui.text("Desktop name", row.cut_left(120.0), 14.0, 500, c.text);
        row.w = row.w.min(360.0);
        ui.edit(row, f, "", 14.0);
    } else if !st.draft(Field::Filter).is_empty() {
        let mut title = area.cut_top(48.0).inset(24.0, 0.0);
        ui.p.icon(g::SEARCH, title.cut_left(30.0), 14.0, c.dim);
        ui.edit(title, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(area, g::WINDOW, tr("No windows"), "");
    }
    let area = area.inset(24.0, 10.0);
    let n = st.switch.len();
    let (cols, w, h) = overview_grid(n, area.w, area.h);
    let left = area.cx() - cols as f32 * w * 0.5;
    let top = area.cy() - n.div_ceil(cols) as f32 * h * 0.5;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let (x, y) = cell(i, n, cols);
        let r = rect(left + x * w, top + y * h, w, h).inset((w * 0.04).min(14.0), (h * 0.05).min(10.0));
        let on = i == st.selected;
        let s = ui.spot(r, &win.title, 9.0, Act::Window(*hwnd));
        s.alt = Act::Open(What::Menu(Menu::WindowTools(*hwnd)));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut shot = r;
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        if r.h > 65.0 && r.w > 90.0 {
            let mut header = shot.cut_top(32.0);
            ui.picture(&IconRef::App(id.clone()), header.cut_left(26.0).center(19.0, 19.0));
            ui.text(&win.title, header.inset(4.0, 0.0), 13.0, 400, c.text);
        }
        ui.p.fill(shot, 8.0, c.track);
        if win.minimized && shot.h > 42.0 { ui.picture(&IconRef::App(id), shot.center(40.0, 40.0)); }
        if on { ui.out.ring = Some((shot.inset(-3.0, -3.0), 10.0)); }
        ui.out.thumbs.push((*hwnd, shot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimized_windows_have_a_picture_too() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (hwnd, minimized) in [(1, false), (2, true)] {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.switch.push(hwnd);
        }
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(&st, ctx);
        let mut shown = vec![];
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                shown = ui.out.thumbs.iter().map(|t| t.0).collect();
            })
        })
        .unwrap();
        assert_eq!(shown, [1, 2]);
    }

    #[test]
    fn task_view_keeps_previews_above_the_desktop_strip() {
        for (w, h) in [(1280.0, 480.0), (940.0, 1370.0), (1840.0, 760.0)] {
            for n in 1..100 {
                let (cols, x, y) = overview_grid(n, w, h);
                assert!(x > 0.0 && y > 0.0 && cols as f32 * x <= w + 0.01 && n.div_ceil(cols) as f32 * y <= h + 0.01);
            }
        }
    }
    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
