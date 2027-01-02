//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::color::{Color, rgb};
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TILE_ROW: f32 = 96.0;
const GAP: f32 = 6.0;
const FOOTER: f32 = 40.0;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Gaming => 420.0,
        Quick::Main => {
            let sliders = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            PAD * 2.0 + 2.0 * TILE_ROW + GAP + sliders * 48.0 + tray_height(tray(st).len()) + FOOTER
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Gaming => gaming(ui, a),
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    let mut tile = rect(r.x, r.y, r.w, r.h - 24.0);
    let ink = if on { c.on_accent } else { c.text };
    ui.p.fill(tile, 5.0, if on { c.accent } else { c.card });
    ui.p.stroke(tile, 5.0, 1.0, ink.alpha(0.10));
    let detail = format!("{title}: {sub}");
    let end = more.as_ref().map(|_| tile.cut_right(36.0));
    let s = ui.spot(tile, &detail, 5.0, act);
    s.tip = Some(detail);
    s.role = Role::Toggle(on);
    ui.p.icon(glyph, tile, 18.0, ink);
    if let (Some(b), Some(m)) = (end, more) {
        ui.p.fill(rect(b.x, b.y, 1.0, b.h), 0.0, ink.alpha(0.15));
        ui.p.icon(g::RIGHT, b, 12.0, ink);
        ui.spot(b, &format!("{title}: {}", tr("more")), 5.0, m);
    }
    let caption = if on && !sub.is_empty() && sub != tr("On") && title == "Wi-Fi" { sub } else { title };
    ui.center(caption, rect(r.x, r.bottom() - 20.0, r.w, 18.0), 12.5, 400, c.text);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    let tile = rect(r.x, r.y, r.w, r.h - 24.0);
    ui.p.fill(tile, 5.0, if lit { c.accent } else { c.card });
    ui.p.stroke(tile, 5.0, 1.0, c.text.alpha(0.10));
    let icon = if glyph == g::ACCESS { rect(tile.x - 8.0,tile.y,tile.w,tile.h) } else { tile };
    ui.p.icon(glyph, icon, 18.0, if lit { c.on_accent } else { c.text });
    ui.center(label, rect(r.x, r.bottom() - 20.0, r.w, 18.0), 12.5, 400, c.text);
    let s = ui.spot(tile, label, 5.0, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn gaming(ui:&mut Ui,mut a:Rect) {
    let (st,c)=(ui.st,ui.c);
    if st.game_page != GamePage::Controls {
        let mut head = a.cut_top(36.0);
        ui.icon_button(head.cut_left(32.0), g::BACK, tr("Back"), Act::GamePage(GamePage::Controls));
        ui.icon_button(head.cut_right(32.0), g::CLOSE, tr("Close"), Act::Close);
        head.cut_left(10.0);
        a.cut_top(12.0);
        match st.game_page {
            GamePage::Performance => {
                ui.text("Performance", head, 16.0, 600, c.text);
                performance(ui, a);
            }
            GamePage::Activity(page) => {
                ui.text("Activity on this PC", head, 16.0, 600, c.text);
                activity(ui, a, page);
            }
            GamePage::Windows(page) => {
                ui.text("Choose a window", head, 16.0, 600, c.text);
                window_picker(ui, a, page);
            }
            GamePage::Controls => {}
        }
        return;
    }
    let mut head=a.cut_top(38.0);
    ui.icon_button(head.cut_right(32.0),g::CLOSE,tr("Close"),Act::Close);
    ui.icon_button(head.cut_right(34.0),g::SETTINGS,tr("Settings"),Act::SystemPage("gaming"));
    ui.icon_button(head.cut_right(34.0),g::CPU,tr("Task Manager"),Act::SystemPage("task-manager"));
    let (name,game,icon)=match st.game_sessions.first() {
        Some(s)=>(s.name.as_str(),s.activity,st.icon(&s.key)),
        None=>("Desktop",GameActivity::App,None)
    };
    let image=head.cut_left(40.0).center(30.0,30.0);
    if let Some(icon)=icon {ui.p.image(&icon,image,5.0,1.0);}
    else {ui.p.icon(if game!=GameActivity::App {'\u{E7FC}'}else{g::SCREEN},image,22.0,c.accent);}
    head.cut_left(6.0);
    let status=match game{
        GameActivity::Playing=>"Now playing on this PC",
        GameActivity::Running=>"Running on this PC",
        GameActivity::App=>"Game Bar",
    };
    ui.text(status,head.cut_top(16.0),11.5,500,c.dim);
    ui.text(if name.is_empty() {"Desktop"}else{name},head,15.0,600,c.text);
    a.cut_top(12.0);
    capture_source(ui, a.cut_top(80.0));
    a.cut_top(12.0);
    let capture=a.cut_top(52.0).columns(2,8.0);
    for (mut r,glyph,title,action) in [
        (capture[0],g::CAMERA,tr("Screenshot"),Act::GameShot),
        if st.game_recording { (capture[1],'\u{E71A}',"Stop recording",Act::RecordScreen) }
        else { (capture[1],'\u{E7C8}',if st.capture_window {"Record window"} else {"Record display"},Act::RecordScreen) }
    ] {
        ui.p.fill(r,12.0,c.card);
        ui.spot(r,title,12.0,action);
        r.cut_left(9.0);
        ui.p.icon(glyph,r.cut_left(34.0),18.0,c.accent);
        ui.text(title,r,13.0,500,c.text);
    }
    a.cut_top(14.0);
    let stats = a.cut_top(54.0).columns(3, 7.0);
    let ram = (st.stats.mem_total > 0).then(|| st.stats.mem_used as f32 / st.stats.mem_total as f32);
    for (r, name, value) in [
        (stats[0], "CPU", (!st.cpu.is_empty()).then_some(st.stats.cpu)),
        (stats[1], "GPU", st.bench.live_gpu),
        (stats[2], "RAM", ram),
    ] {
        ui.p.fill(r, 12.0, c.card);
        ui.spot(r, name, 12.0, Act::GamePage(GamePage::Performance));
        let mut line = r.inset(10.0, 0.0);
        ui.text(name, line.cut_left(38.0), 12.0, 500, c.dim);
        ui.right(&reading(value), line, 14.0, 600, c.text);
        let track = rect(r.x + 10.0, r.bottom() - 9.0, r.w - 20.0, 3.0);
        ui.p.fill(track, 1.5, c.track);
        if let Some(v) = value {
            ui.p.fill(rect(track.x, track.y, track.w * v.clamp(0.0, 1.0), track.h), 1.5, c.accent);
        }
    }
    a.cut_top(8.0);
    let mut volume=a.cut_top(32.0);
    ui.icon_button(volume.cut_right(36.0),g::SPEAKER,tr("Volume mixer"),Act::Open(What::Quick(Quick::Sound)));
    ui.icon_button(volume.cut_left(38.0),volume_glyph(st),tr("Mute"),Act::Mute);
    ui.slider(volume,if st.sound.muted {0.0} else {st.sound.volume},None,tr("Volume"),Slide::Volume);
    a.cut_top(14.0);
    let mut row = a.cut_top(22.0);
    ui.text("Game Bar", row.cut_left(120.0), 13.0, 600, c.text);
    let status = if st.bench.running { "Benchmark running" } else if st.bench.done { "Results ready" } else { "On this PC" };
    ui.right(status, row, 11.5, 400, if st.bench.running { c.accent } else { c.dim });
    a.cut_top(6.0);
    let pages = a.cut_top(44.0).columns(2, 8.0);
    for (mut r, label, page) in [
        (pages[0], "Performance", GamePage::Performance),
        (pages[1], "Activity", GamePage::Activity(0)),
    ] {
        ui.p.fill(r, 11.0, c.card);
        ui.spot(r, label, 11.0, Act::GamePage(page));
        r.cut_left(12.0);
        let icon = r.cut_left(26.0);
        ui.p.icon(if page == GamePage::Performance { g::CPU } else { g::CLOCK }, icon, 17.0, c.accent);
        r.cut_left(10.0);
        ui.p.icon(g::RIGHT, r.cut_right(36.0), 11.0, c.dim);
        ui.text(label, r, 13.0, 500, c.text);
    }
}

fn capture_source(ui: &mut Ui, mut a: Rect) {
    let (st,c) = (ui.st, ui.c);
    let selector = a.cut_top(36.0);
    ui.p.fill(selector, 10.0, c.track);
    let modes = selector.inset(3.0,3.0).columns(2, 4.0);
    for (i, label, glyph) in [(0,"Window",g::WINDOW),(1,"Display",g::SCREEN)] {
        let r = modes[i];
        let active = st.capture_window == (i == 0);
        if active { ui.p.fill(r, 8.0, c.card); }
        if !st.game_recording { ui.spot(r, label, 8.0, Act::CaptureMode(i == 0)); }
        let mut group = r.center(98.0, r.h);
        ui.p.icon(glyph, group.cut_left(29.0), 16.0, if active { c.accent } else { c.dim });
        ui.text(label, group, 13.0, 600, if active { c.text } else { c.dim });
    }
    a.cut_top(5.0);
    let mut row = a.inset(8.0, 0.0);
    let source = if st.capture_window {
        if !st.game_recording {
            ui.spot(a, "Choose a window", 8.0, Act::GamePage(GamePage::Windows(0)));
            ui.p.icon(g::RIGHT, row.cut_right(20.0), 12.0, c.dim);
        }
        st.wins.iter().find(|w| Some((w.hwnd,w.pid)) == st.capture_target && !w.minimized)
            .map(|w| w.title.as_str()).unwrap_or("Choose a window")
    } else { "Entire display" };
    ui.text(source, row.cut_top(21.0), 13.0, 500, c.text);
    let audio = if !st.capture_audio { "Audio off" } else if st.capture_window { "Selected app audio only" }
        else { "All audio on the default output" };
    ui.text(audio, row, 11.5, 400, c.dim);
}

fn window_picker(ui: &mut Ui, mut a: Rect, page: usize) {
    let (st,c) = (ui.st, ui.c);
    let all: Vec<_> = st.wins.iter().filter(|w| w.pid != 0 && !w.minimized && !w.title.is_empty()).collect();
    let mut footer = a.cut_bottom(35.0);
    let count = ((a.h / 42.0) as usize).max(1);
    let pages = all.len().div_ceil(count).max(1);
    let page = page.min(pages-1);
    if all.is_empty() { ui.center("Open or restore a window to record it.", a, 13.0, 400, c.dim); }
    for w in all.iter().skip(page*count).take(count) {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        ui.spot(r, &w.title, 9.0, Act::CaptureWindow(w.hwnd, w.pid));
        let mut line = r.inset(10.0, 0.0);
        let icon = line.cut_left(30.0).center(20.0,20.0);
        if Some((w.hwnd,w.pid)) == st.capture_target {
            ui.p.fill(r, 9.0, c.card);
            ui.p.fill(rect(r.x, r.cy()-8.0, 3.0, 16.0),1.5,c.accent);
        }
        if let Some(pic) = st.owner.get(&w.hwnd).and_then(|id| st.icon(id)) { ui.p.image(&pic,icon,3.0,1.0); }
        else { ui.p.icon(g::WINDOW,icon,16.0,c.dim); }
        ui.text(&w.title, line, 13.0, 500, c.text);
    }
    if page+1 < pages { ui.icon_button(footer.cut_right(32.0),g::RIGHT,"Next",Act::GamePage(GamePage::Windows(page+1))); }
    if page > 0 { ui.icon_button(footer.cut_left(32.0),g::BACK,"Previous",Act::GamePage(GamePage::Windows(page-1))); }
    ui.center(&format!("{} / {}",page+1,pages),footer,12.0,400,c.dim);
}

fn reading(v: Option<f32>) -> String {
    v.map_or_else(|| "—".into(), percent)
}

fn performance(ui: &mut Ui, mut a: Rect) {
    let (b, c) = (&ui.st.bench, ui.c);
    let mut title = a.cut_top(20.0);
    let label = if b.running { "Benchmark running" } else if b.done { "Benchmark results" } else { "Live usage" };
    ui.text(label, title.cut_left(195.0), 12.0, 500, c.dim);
    ui.right(&format!("{:02}:{:02}", b.seconds / 60, b.seconds % 60), title, 12.5, 600, c.text);
    a.cut_top(6.0);
    for (name, data) in ["CPU", "GPU", "RAM"].iter().zip(&b.metrics) {
        let r = a.cut_top(52.0);
        ui.p.fill(r, 10.0, c.card);
        let mut line = r.inset(12.0, 6.0);
        let mut value = line.cut_left(58.0);
        ui.text(name, value.cut_top(17.0), 11.5, 500, c.dim);
        ui.text(&reading(data.value()), value, 15.0, 600, c.text);
        let mut ext = line.cut_right(86.0);
        ui.right(&format!("Avg  {}", reading(data.avg())), ext.cut_top(20.0), 11.5, 400, c.dim);
        ui.right(&format!("Peak  {}", reading(data.avg().map(|_| data.peak))), ext, 11.5, 400, c.dim);
        let graph = line.inset(0.0, 3.0);
        if data.avg().is_none() {
            ui.center(if b.seconds < 2 { "Sampling…" } else { "Unavailable" }, graph, 12.0, 400, c.dim);
        } else {
            let step = graph.w / 59.0;
            let mut points = [0.0; 60];
            let mut count = 0;
            let start = 60 - data.points.len();
            for (i, v) in data.points.iter().copied().chain([None]).enumerate() {
                if let Some(v) = v {
                    points[count] = v;
                    count += 1;
                } else if count > 0 {
                    let x = graph.x + (start + i - count) as f32 * step;
                    if count == 1 {
                        ui.p.fill(rect(x - 2.0, graph.bottom() - graph.h * points[0] - 2.0, 4.0, 4.0), 2.0, c.accent);
                    } else {
                        let area = rect(x, graph.y, (count - 1) as f32 * step, graph.h);
                        ui.p.chart(area, &points[..count], 1.8, c.accent, true);
                    }
                    count = 0;
                }
            }
        }
        a.cut_top(7.0);
    }
    let action = if b.running { "Stop benchmark" } else if b.done { "Run again" } else { "Start benchmark" };
    ui.button(a.cut_top(36.0), None, action, Kind::Primary, Act::Benchmark);
}

fn activity(ui: &mut Ui, mut a: Rect, page: usize) {
    let (st, c) = (ui.st, ui.c);
    let sessions = &st.game_sessions;
    let last = sessions.len().saturating_sub(1) / 3;
    let page = page.min(last);
    let mut foot = a.cut_bottom(38.0);
    if sessions.is_empty() {
        ui.p.icon(g::SCREEN, a.cut_top(84.0), 32.0, c.dim);
        ui.center("No active games", a.cut_top(26.0), 14.0, 600, c.text);
        ui.center("Open Game Bar over a game to see it here.", a.cut_top(23.0), 12.0, 400, c.dim);
    }
    let today = st.screen.days.get(&st.today().key());
    for s in sessions.iter().skip(page * 3).take(3) {
        let mut row = a.cut_top(60.0);
        a.cut_top(7.0);
        ui.p.fill(row, 11.0, c.card);
        ui.spot(row, &s.name, 11.0, Act::Window(s.hwnd));
        row.cut_left(12.0);
        let icon = row.cut_left(32.0).center(30.0, 30.0);
        if let Some(pic) = st.icon(&s.key) {
            ui.p.image(&pic, icon, 6.0, 1.0);
        } else {
            ui.p.icon(g::APPS, icon, 20.0, c.accent);
        }
        row.cut_left(12.0);
        if st.wins.iter().any(|w| w.hwnd == s.hwnd && !w.exe.is_empty() &&
            (s.activity == GameActivity::App || crate::desktops::marked(st, &w.exe))) {
            let (glyph, label) = if s.activity == GameActivity::App {
                (g::ADD, "Add to game list")
            } else {
                (g::CHECK, "Remove from game list")
            };
            ui.icon_button(row.cut_right(42.0).center(32.0, 32.0), glyph, label,
                Act::DesktopTool(crate::desktops::Tool::Game(s.hwnd))).tip = Some(label.into());
        } else {
            ui.p.icon(g::RIGHT, row.cut_right(40.0), 11.0, c.dim);
        }
        let state = match s.activity {
            GameActivity::App => "Current app",
            GameActivity::Playing => "Playing",
            GameActivity::Running => "Running",
        };
        let secs = today.and_then(|d| d.get(&s.key)).copied().unwrap_or(0);
        let detail = match secs {
            1..=59 => format!("{state}  ·  Under a minute today"),
            60..=3599 => format!("{state}  ·  {} min today", secs / 60),
            3600.. => format!("{state}  ·  {} h {} min today", secs / 3600, secs / 60 % 60),
            _ => state.to_string(),
        };
        row.cut_top(8.0);
        ui.text(&s.name, row.cut_top(24.0), 13.5, 600, c.text);
        ui.text(&detail, row.cut_top(20.0), 12.0, 400, c.dim);
    }
    if page < last {
        ui.icon_button(foot.cut_right(34.0), g::RIGHT, "Next", Act::GamePage(GamePage::Activity(page + 1)));
    }
    if page > 0 {
        ui.icon_button(foot.cut_right(34.0), g::BACK, "Previous", Act::GamePage(GamePage::Activity(page - 1)));
    }
    ui.p.icon(g::LOCK, foot.cut_left(28.0), 13.0, c.dim);
    ui.text("Activity stays on this PC", foot, 12.0, 400, c.dim);
}

fn level(ui: &mut Ui, mut row: Rect, glyph: char, label: &str, slide: Slide, value: f32) {
    let v = value.clamp(0.0, 1.0);
    let c = ui.c;
    let button = row.cut_left(32.0);
    ui.p.icon(glyph, button, 17.0, c.text);
    if matches!(slide, Slide::Volume) {
        ui.spot(button, if ui.st.sound.muted { tr("Unmute") } else { tr("Mute") }, 5.0, Act::Mute);
    }
    let track = row.center(row.w - row.h, 4.0);
    let x = track.x + v * track.w;
    ui.p.fill(track, 2.0, c.text.alpha(0.46));
    ui.p.fill(rect(track.x, track.y, track.w * v, track.h), 2.0, c.accent);
    ui.p.circle(x, track.cy() + 1.0, 11.0, Color::BLACK.alpha(0.16));
    ui.p.circle(x, track.cy(), 10.5, c.text.alpha(0.2));
    ui.p.circle(x, track.cy(), 10.0, if c.dark { rgb(0x454545) } else { Color::WHITE });
    ui.p.circle(x, track.cy(), 6.0, c.accent);
    let spot = ui.spot(row, label, 4.0, Act::Slide(slide));
    spot.role = Role::Slider;
    spot.value = v;
    spot.glow = None;
    spot.tip = Some(percent(v));
}

const TRAY_COLUMNS: usize = 10;
const TRAY_ROW: f32 = 34.0;

fn tray_height(count: usize) -> f32 {
    if count == 0 { 0.0 } else { count.div_ceil(TRAY_COLUMNS) as f32 * TRAY_ROW + 10.0 }
}

fn tray_grid(ui: &mut Ui, a: Rect, icons: &[usize]) {
    let step = a.w / TRAY_COLUMNS as f32;
    for (index, &icon) in icons.iter().enumerate() {
        let x = a.x + (index % TRAY_COLUMNS) as f32 * step;
        let y = a.y + (index / TRAY_COLUMNS) as f32 * TRAY_ROW;
        tray_icon(ui, icon, rect(x, y, step, TRAY_ROW));
    }
}

fn page_rail(tiles: Rect, row: f32, height: f32) -> Rect {
    let middle = tiles.y + (row + height) * 0.5;
    rect(tiles.right() + 4.0, middle - 21.0, 24.0, 42.0)
}

fn pager(ui: &mut Ui, rail: Rect) {
    let more = ui.st.quick_more;
    let c = ui.c;
    let (x, y) = rail.center_point();
    let direction = if more { -1.0 } else { 1.0 };
    for second in [false, true] {
        let active = more == second;
        let cy = if active { y - direction * 14.0 } else { y };
        let hit = if active { rect(rail.x, cy - 7.0, rail.w, 14.0) }
            else { rect(rail.x, y + direction * 7.0 - 14.0, rail.w, 28.0) };
        let label = if second { tr("Shortcuts") } else { tr("Quick settings") };
        let spot = ui.spot(hit, label, 7.0, Act::QuickPage(second));
        spot.role = Role::Toggle(active);
        spot.glow = None;
        ui.p.circle(x, cy, if active { 3.0 } else { 2.0 }, if active { c.text } else { c.text.alpha(0.48) });
    }
    ui.p.caret(x, y + direction * 14.0, more, c.dim);
}

fn main(ui: &mut Ui, mut a: Rect) {
    let sliders = if brightness(ui.st, ui.ctx).is_some() { 96.0 } else { 48.0 };
    let space = (a.h - GAP - FOOTER - sliders).max(0.0);
    let required = tray_height(tray(ui.st).len());
    let min_tiles = (space - required.min(TRAY_ROW + 10.0)).clamp(0.0, 144.0);
    let mut tiles = a.cut_top((space - required).clamp(min_tiles, 2.0 * TILE_ROW));
    tiles.cut_right(12.0);
    let row = tiles.h * 0.5;
    let height = (row - 8.0).clamp(0.0, 74.0);
    let rail = page_rail(tiles, row, height);
    if ui.st.quick_more {
        shortcuts(ui, tiles, row, height);
    } else {
        let first = tiles.cut_top(row).cut_top(height).columns(3, 12.0);
        let second = tiles.cut_top(height).columns(3, 12.0);
        wireless(ui, &ui.st.net, first, second);
    }
    pager(ui, rail);
    a.cut_top(GAP);
    controls(ui, a);
}

fn wireless(ui: &mut Ui, n: &smooth_platform::net::Net, row: Vec<Rect>, next: Vec<Rect>) {
    let (st,c) = (ui.st, ui.c);
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    match n.wifi {
        Some(on) => {
            let network = n.networks.iter().find(|w| w.connected).map(|w| w.ssid.as_str());
            let label = if !on { tr("Off") } else { network.unwrap_or(if n.wireless { name } else { tr("On") }) };
            wide(ui, row[0], g::WIFI[if n.wireless && on { n.bars.min(4) as usize } else { 0 }], "Wi-Fi", label, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        None => wide(
            ui,
            row[0],
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            Act::Url("ms-settings:network".into()),
            None,
        ),
    }
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    let bt_action = n.bluetooth.map_or(Act::Url("ms-settings:bluetooth".into()), |on| Act::Bluetooth(!on));
    wide(ui, row[1], g::BLUETOOTH, "Bluetooth", sub, bt, bt_action, n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))));
    let present = n.wifi.is_some() || n.bluetooth.is_some();
    let off = n.wifi != Some(true) && n.bluetooth != Some(true);
    small(ui,row[2],'\u{E709}',"Flight mode", present.then_some(off),
        if present { Act::Flight } else { Act::Url("ms-settings:network-airplanemode".into()) });
    let access = Act::Url("ms-settings:easeofaccess".into());
    small(ui,next[0],g::ACCESS,tr("Accessibility"),None,access);
    ui.p.icon(g::RIGHT,rect(next[0].cx()+11.0,next[0].y,16.0,50.0),10.0,c.text);
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    small(ui,next[1],g::LEAF,"Energy saver",Some(saver),Act::Open(What::Quick(Quick::Power)));
    let captions = format!(r"{}\LiveCaptions.exe", winrust_common::launch::system32_dir());
    small(ui,next[2],'\u{E7F0}',"Live captions",None,Act::Url(if std::path::Path::new(&captions).is_file() { captions } else { "ms-settings:easeofaccess-closedcaptioning".into() }));
}

fn controls(ui: &mut Ui, mut a: Rect) {
    let (st,c) = (ui.st, ui.c);
    if let Some(s) = brightness(st, ui.ctx) {
        level(ui, a.cut_top(38.0), g::SUN, tr("Brightness"), Slide::Brightness(s.monitor), s.level);
        a.cut_top(10.0);
    }
    let mut volume = a.cut_top(38.0);
    let button = volume.cut_right(38.0);
    volume.cut_right(6.0);
    level(ui, volume, volume_glyph(st), tr("Volume"), Slide::Volume, if st.sound.muted { 0.0 } else { st.sound.volume });
    a.cut_top(10.0);

    let label = tr("Volume mixer");
    let headphones = st.sound.devices.iter().any(|d| d.id == st.sound.device && d.headphones);
    let toggle = ui.icon_button(button, if headphones { g::HEADPHONES } else { g::RIGHT }, label, Act::Open(What::Quick(Quick::Sound)));
    toggle.tip = Some(label.into());

    let icons = tray(st);
    if !icons.is_empty() {
        let visible = (a.h - FOOTER - 10.0).max(0.0);
        let full = tray_height(icons.len()) - 10.0;
        let grid = a.cut_top(visible);
        if full > visible + 0.5 {
            ui.out.body = Some((grid, full));
        } else {
            tray_grid(ui, grid, &icons);
        }
    }
    let mut foot = a.cut_bottom(FOOTER);
    let y = foot.y - 4.0;
    let shade = if c.dark { Color::BLACK.alpha(0.17) } else { Color::WHITE.alpha(0.24) };
    let area = ui.p.area();
    ui.p.clip(rect(0.0, y, area.w, area.h - y));
    ui.p.fill(area, super::radius(&What::Quick(Quick::Main),area.h), shade);
    ui.p.unclip();
    ui.p.fill(rect(0.0, y, ui.p.area().w, 1.0), 0.0, c.text.alpha(0.09));
    foot.y += 3.0;
    if !icons.is_empty() {
        let title = tr("Show on the bar");
        ui.icon_button(foot.cut_right(34.0), g::MORE, title, Act::Open(What::Quick(Quick::Tray))).tip = Some(title.into());
    }
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    let dark = c.dark;
    ui.icon_button(foot.cut_right(36.0), g::BRUSH, if dark { tr("Light") } else { tr("Dark") },
        Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark })));
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, 12.5, 400, c.dim);
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect, row: f32, height: f32) {
    let st = ui.st;
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let tiles: [(char, &str, Option<bool>, Act); 6] = [
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
    ];
    let mut it = tiles.into_iter();
    for _ in 0..2 {
        for r in a.cut_top(row).cut_top(height).columns(3, 12.0) {
            if let Some((gl, l, on, act)) = it.next() {
                small(ui, r, gl, l, on, act);
            }
        }
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(rect(r.right()-60.0,r.y,60.0,r.h), 12.0, 13.0, on, &label, toggle_pin(key));
                let action = ui.spot(rect(r.x,r.y,r.w-62.0,r.h), &label, 6.0, Act::Tray(i));
                action.alt = Act::TrayMenu(i);
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Main => tray_grid(ui, a, &tray(st)),
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pager_centers_on_visible_tiles_excluding_the_trailing_gap() {
        for row in [72.0f32, 84.0, 96.0] {
            let area = rect(PAD, PAD, W-2.0*PAD-12.0, 2.0*row);
            let height = (row-8.0).min(74.0);
            let rail = page_rail(area,row,height);
            assert_eq!(rail.cy() - area.y, area.y + row + height - rail.cy());
            assert_eq!(rail.cx()-area.right(), PAD);
            assert_eq!(rail.right(), W);
        }
    }

    #[test]
    fn tray_wraps_at_each_full_row() {
        assert_eq!(tray_height(0), 0.0);
        assert_eq!(tray_height(1), tray_height(10));
        assert_eq!(tray_height(11), tray_height(10) + TRAY_ROW);
        assert_eq!(tray_height(31), 4.0 * TRAY_ROW + 10.0);
    }

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }
}
