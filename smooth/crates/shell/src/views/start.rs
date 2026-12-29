//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const TILE: f32 = 84.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        let folder = st.start_path.last().map_or("", String::as_str);
        st.start_folders.get(folder).map_or(st.apps.as_slice(), Vec::as_slice)
    } else {
        &[]
    }
}
pub fn preload(st: &State) {
    let pins = pinned(st);
    for id in pins.iter().chain(listed(st).iter().map(|a| &a.id)).take(48) {
        let _ = st.icon(st.cfg.bar.icons.get(id).unwrap_or(id));
    }
}

fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    (832.0f32.min(ctx.w - 24.0), 864.0f32.min(ctx.h - 24.0))
}

fn columns(w: f32) -> usize {
    ((w / 90.0) as usize).clamp(1, 8)
}

fn group(app: &smooth_platform::apps::App) -> char {
    app.name.chars().next().map(smooth_core::search::fold).and_then(|c| c.to_uppercase().next()).filter(|c| c.is_alphabetic()).unwrap_or('#')
}

fn sections(st: &State) -> impl Iterator<Item = (Option<char>, &[smooth_platform::apps::App])> {
    let root = st.start_path.is_empty();
    listed(st).chunk_by(move |a, b| !root || group(a) == group(b))
        .map(move |apps| (root.then(|| group(&apps[0])), apps))
}

fn height(st: &State, cols: usize) -> f32 {
    let mut h = if st.start_path.is_empty() { 64.0 + pinned(st).len().div_ceil(cols).max(1) as f32 * TILE } else { 0.0 };
    if !listed(st).is_empty() {
        h += 64.0;
        for (initial, apps) in sections(st) {
            if initial.is_some() { h += 48.0; }
            h += if st.start_all { apps.len() as f32 * 44.0 } else { apps.len().div_ceil(cols) as f32 * TILE };
        }
    }
    if recent(st) > 0 { h += 54.0 + recent(st).div_ceil(2) as f32 * 54.0; }
    h + 16.0
}

pub fn draw(ui: &mut Ui) {
    use smooth_core::color::rgb;
    use windows::Win32::UI::Shell::*;
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let (surface, band, edge) = if c.dark { (rgb(0x242424), rgb(0x1d1d1d), rgb(0x323232)) }
        else { (rgb(0xf5f5f5), rgb(0xececec), rgb(0xd3d3d3)) };
    let radius = super::radius(&What::Start, a.h);
    ui.p.fill(a, radius, band);
    let top = a.cut_top(64.0).inset(32.0, 16.0);
    let hint = tr("Search for apps, settings, and documents");
    ui.p.fill(top, 16.0, edge);
    ui.p.fill(top.inset(1.0, 1.0), 15.0, if c.dark { band } else { rgb(0xffffff) });
    let mut inner = top.inset(14.0, 0.0);
    ui.p.icon(g::SEARCH, inner.cut_left(19.0), 15.0, c.accent);
    inner.cut_left(9.0);
    let spot = ui.spot(top, hint, 16.0, Act::Field(Field::Search));
    spot.role = Role::Field;
    spot.glow = None;
    ui.edit(inner, Field::Search, hint, 13.5);
    if searching(st) {
        ui.p.fill(rect(a.x, a.y, a.w, a.h - radius), 0.0, surface);
        return results(ui, a.inset(PAD, 16.0));
    }
    let mut foot = a.cut_bottom(64.0).inset(58.0f32.min(a.w * 0.08), 12.0);
    ui.p.fill(a, 0.0, surface);
    a = a.inset(32.0, 0.0);
    ui.out.body = Some((a, height(st, columns(a.w))));
    for (gl, label, act) in [
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::SETTINGS, tr("Windows settings"), if crate::update::paired() { Act::SystemPage("--control-panel") } else { Act::Url("ms-settings:".into()) }),
        (g::FOLDER, tr("File Explorer"), Act::KnownFolder(FOLDERID_ComputerFolder)),
        (g::PERSON, tr("Personal folder"), Act::KnownFolder(FOLDERID_Profile)),
        (g::NETWORK, tr("Network"), Act::Url("ms-settings:network".into())),
        ('\u{E714}', tr("Videos"), Act::KnownFolder(FOLDERID_Videos)),
        (g::PICTURE, tr("Pictures"), Act::KnownFolder(FOLDERID_Pictures)),
        ('\u{E8D6}', tr("Music"), Act::KnownFolder(FOLDERID_Music)),
        (g::DOWNLOAD, tr("Downloads"), Act::KnownFolder(FOLDERID_Downloads)),
        (g::FILE, tr("Documents"), Act::KnownFolder(FOLDERID_Documents)),
    ] {
        if foot.w < 158.0 { break; }
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, label, act).tip = Some(label.into());
    }
    let me = foot.cut_left(foot.w.min(220.0));
    let pic = rect(me.x + 6.0, me.cy() - 16.0, 32.0, 32.0);
    ui.p.fill(pic, 16.0, edge);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    if let Some(photo) = st.icon(crate::icons::ACCOUNT) {
        ui.p.image(&photo, pic, pic.h * 0.5, 1.0);
    } else {
        ui.p.icon(g::PERSON, pic, 17.0, c.text);
    }
    ui.text(name, rect(pic.right() + 12.0, me.y, me.w - 50.0, me.h), 12.5, 400, c.text);
    ui.spot(me, tr("Account settings"), 6.0, Act::Url("ms-settings:yourinfo".into()));
}
fn recent(st: &State) -> usize {
    if st.start_path.is_empty() && st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn entry(ui: &mut Ui, r: Rect, id: &str, name: &str) -> IconRef {
    if ui.st.start_folders.contains_key(id) {
        ui.spot(r, name, 7.0, Act::StartFolder(id.into())).alt = Act::Open(What::Menu(Menu::File(id.into())));
        return IconRef::File(id.into());
    }
    ui.spot(r, name, 7.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    IconRef::App(key.into())
}

fn tile(ui: &mut Ui, r: Rect, id: &str, name: &str) {
    let q = r.inset(4.0, 3.0);
    let icon = entry(ui, q, id, name);
    ui.picture(&icon, rect(q.cx() - 16.0, q.y + 9.0, 32.0, 32.0));
    ui.center(name, rect(q.x, q.y + 44.0, q.w, 20.0), 12.0, 400, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let cols = columns(a.w);
    if st.start_path.is_empty() {
        a.cut_top(16.0);
        ui.text(tr("Pinned"), a.cut_top(48.0).inset(32.0, 0.0), 14.0, 600, c.text);
        let pins = pinned(st);
        if pins.is_empty() {
            ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(32.0, 0.0), 13.0, 400, c.faint);
        }
        for row in pins.chunks(cols) {
            for (id, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
                tile(ui, r, id, &st.app_name(id));
            }
        }
    }
    if !listed(st).is_empty() {
        a.cut_top(20.0);
        let mut heading = a.cut_top(44.0).inset(32.0, 0.0);
        let mut view = heading.cut_right(108.0).center(108.0, 32.0);
        let label = if st.start_all { tr("View: List") } else { tr("View: Grid") };
        ui.spot(view, label, 6.0, Act::StartList(!st.start_all));
        ui.p.icon(g::DOWN, view.cut_right(22.0), 10.0, c.dim);
        ui.right(label, view.inset(5.0, 0.0), 13.0, 400, c.text);
        if let Some(path) = st.start_path.last() {
            let back = heading.cut_left(38.0);
            ui.icon_button(back.center(32.0, 32.0), g::BACK, tr("Back"), Act::StartFolder(String::new()));
            let name = std::path::Path::new(path).file_name().unwrap_or_default().to_string_lossy();
            ui.text(&name, heading, 14.0, 600, c.text);
        } else {
            ui.text(tr("All"), heading, 14.0, 600, c.text);
        }
        for (initial, apps) in sections(st) {
            if let Some(letter) = initial {
                ui.text(&letter.to_string(), a.cut_top(48.0).inset(32.0, 0.0), 13.5, 400, c.text);
            }
            if st.start_all {
                for app in apps {
                    let mut row = a.cut_top(44.0).inset(16.0, 1.0);
                    let icon = entry(ui, row, &app.id, &app.name);
                    row.cut_left(12.0);
                    ui.picture(&icon, row.cut_left(32.0).center(28.0, 28.0));
                    if st.start_folders.contains_key(&app.id) { ui.p.icon('\u{E76C}', row.cut_right(28.0), 11.0, c.dim); }
                    row.cut_left(14.0);
                    ui.text(&app.name, row, 13.5, 400, c.text);
                }
            } else {
                for row in apps.chunks(cols) {
                    for (app, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
                        tile(ui, r, &app.id, &app.name);
                    }
                }
            }
        }
    }
    if recent(st) > 0 {
        a.cut_top(12.0);
        ui.text("Recommended", a.cut_top(42.0).inset(16.0, 0.0), 14.0, 600, c.text);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(54.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 7.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(14.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                let folder = std::path::Path::new(path).parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("");
                let label = if folder.is_empty() { r } else { r.cut_top(25.0) };
                ui.text(name, label, 13.0, 400, c.text);
                if !folder.is_empty() { ui.text(folder, r, 11.5, 400, c.dim); }
            }
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}
