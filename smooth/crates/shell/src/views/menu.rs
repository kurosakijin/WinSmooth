//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    use crate::desktops::{self, Tool::*};
    let action = |glyph, label: &str, tool| i(glyph, label, Act::DesktopTool(tool));
    let d = &st.desktops;
    match m {
        Menu::DesktopTools(index) => {
            let n = *index;
            let mut v = vec![action(g::EDIT, "Rename", Rename(n))];
            if n > 0 { v.push(action(g::LEFT, "Move left", Shift(n, n - 1))); }
            if n + 1 < d.len() { v.push(action(g::RIGHT, "Move right", Shift(n, n + 1))); }
            if crate::update::paired() {
                v.push(action(g::PICTURE, "Choose background", Picture(n)));
                if st.cfg.general.desktops.get(n).is_some_and(|p| !p.picture.is_empty()) {
                    v.push(action(g::PICTURE, "Use Windows background", Reset(n)));
                }
            }
            if d.len() > 1 {
                v.push(None);
                v.push(bad(g::CLOSE, "Close desktop", Act::RemoveDesktop(n)));
            }
            v
        }
        Menu::WindowTools(hwnd) => {
            let h = *hwnd;
            let Some(w) = st.wins.iter().find(|w| w.hwnd == h) else { return vec![] };
            let mut v = vec![];
            for n in (0..d.len()).filter(|&n| n != d.current) {
                v.push(action(g::WINDOW, &format!("Move to {}", desktops::label(st, n)), Move(h, n)));
            }
            if d.len() < desktops::LIMIT { v.push(action(g::ADD, "Move to new desktop", Move(h, d.len()))); }
            v.push(if d.shared(w) { action(g::UNPIN, "Only on this desktop", Share(h)) }
                else { action(g::PIN, "Show on all desktops", Share(h)) });
            for (n, screen) in st.displays.iter().enumerate().filter(|(_, s)| s.id != w.monitor) {
                v.push(action(g::RIGHT, &format!("Move to display {}  ({} × {})", n + 1, screen.w, screen.h), Monitor(h, screen.id)));
            }
            if !w.exe.is_empty() {
                v.push(None);
                v.push(action(g::APPS, if desktops::marked(st, &w.exe) { "Remove from game list" } else { "Add to game list" }, Game(h)));
            }
            v
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if let Some(w) = st.windows_on(id, monitor).first() {
                v.push(i(g::WINDOW, "Window options", Act::Open(What::Menu(Menu::WindowTools(w.hwnd)))));
            }
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::System => vec![
            i(g::APPS, "Installed apps", Act::Url("ms-settings:appsfeatures".into())),
            i(g::POWER, "Power options", Act::Url("ms-settings:powersleep".into())),
            i(g::WINDOW, "Event Viewer", Act::Url("eventvwr.msc".into())),
            i(g::SETTINGS, "System", Act::Url("ms-settings:about".into())),
            i(g::SETTINGS, "Device Manager", Act::Url("devmgmt.msc".into())),
            i(g::GLOBE, "Network connections", Act::Url("ms-settings:network".into())),
            i(g::WINDOW, "Disk Management", Act::Url("diskmgmt.msc".into())),
            i(g::WINDOW, "Computer Management", Act::Url("compmgmt.msc".into())),
            i(g::WINDOW, "Terminal", Act::Shortcut(0x0D)),
            i(g::WINDOW, "Terminal (Admin)", Act::Shortcut(0x41)),
            None,
            i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
            i(g::APPS, "Control Panel", Act::Open(What::Settings(Page::System))),
            i(g::SETTINGS, tr("Settings"), Act::Shortcut(0x49)),
            i(g::FOLDER, "Explorer", Act::Shortcut(0x45)),
            i(g::APPS, tr("Search"), Act::Open(What::Start)),
            i(g::WINDOW, tr("Run"), Act::Shortcut(0x52)),
            None,
            i(g::POWER, "Shut down or sign out", Act::Open(What::Menu(Menu::Power))),
            i(g::WINDOW, tr("Show desktop"), Act::ShowDesktop),
        ],
        Menu::Symbols(..) | Menu::Snap(_) => vec![],
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                i(if st.cfg.bar.locked { g::CHECK } else { NONE }, "Lock the taskbar", Act::Set(std::rc::Rc::new(|c| c.bar.locked ^= true))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                if smooth_platform::util::rust_shell() {
                    i(g::APPS, "Explorer", Act::RestartExplorer)
                } else {
                    i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer)
                },
            ]);
            v
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    if let Menu::Snap(p) = m { return p.size(); }
    if matches!(m, Menu::Symbols(..)) { return (336.0, 288.0); }
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

const SYMBOLS: &[(&str, &str)] = &[
    ("Smileys", "😀😃😄😁😆😅😂🤣😊😇🙂🙃😉😌😍🥰😘😗😋😛😜🤪🤨🧐🤓😎🥳😏😒😞😔😟😢😭🥺😤😡🤬🤯😳🥵🥶😱😴🤔🤫🤭🫠"),
    ("People", "👋🤚🖐✋🖖👌🤌🤏✌🤞🫰🤟🤘🤙👈👉👆👇☝👍👎✊👊👏🙌👐🤲🙏💪🫶🤝✍👀👁👄🧠👶👦👧👨👩👴👵🙋🤦🤷💃🕺"),
    ("Nature", "🐶🐱🐭🐹🐰🦊🐻🐼🐨🐯🦁🐮🐷🐸🐵🐔🐧🐤🦆🦉🦄🐝🦋🐢🐙🐳🐬🐠🌳🌲🌵🌴🌹🌻🌷🌸🍀🍁🌍🌞🌙⭐🌈⚡🔥💧🌊❄"),
    ("Food", "🍏🍎🍐🍊🍋🍌🍉🍇🍓🫐🍒🍑🥭🍍🥥🥝🍅🥑🥦🥕🌽🥐🍞🧀🍳🥓🍗🍔🍟🍕🌭🌮🍜🍣🍙🍦🍩🍪🎂🍰🍫🍿☕🍵🧋🥤🍺🍷"),
    ("Favorites", "❤🧡💛💚💙💜🖤🤍🤎💔💖💕💞💗💘💝💯💢💥💫💦💨💤💬✅❌❓❗⚠🚫🛑✨🎉🎊🎈🎁🎮🎵🎧🎤📸💻📱🚀🏆🥇⚽🎯"),
    ("Symbols", "©®™€£¥₱₹°±×÷≈≠≤≥∞√πµΩ∆αβ←↑→↓↔↕•…—–“”‘’✓✗★☆♥♦♣♠♪♫"),
];

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    if let Menu::Snap(p) = m { return p.draw(ui); }
    if let Menu::Symbols(page, target) = *m {
        let r = ui.p.area().inset(8.0, 8.0);
        let (title, chars) = SYMBOLS[page];
        ui.center(title, rect(r.x + 40.0, r.y, 240.0, 32.0), 14.0, 600, c.text);
        for (x, label, to) in [(r.x, "‹", page + SYMBOLS.len() - 1), (r.right() - 40.0, "›", page + 1)] {
            let b = rect(x, r.y, 40.0, 32.0);
            ui.spot(b, label, 8.0, Act::Open(What::Menu(Menu::Symbols(to % SYMBOLS.len(), target))));
            ui.center(label, b, 20.0, 400, c.text);
        }
        for (i, ch) in chars.chars().take(48).enumerate() {
            let b = rect(r.x + (i % 8) as f32 * 40.0, r.y + 32.0 + (i / 8) as f32 * 40.0, 40.0, 40.0);
            ui.spot(b, &ch.to_string(), 8.0, Act::Insert(ch, target));
            ui.center(&ch.to_string(), b, 22.0, 400, c.text);
        }
        return;
    }
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r.inset(0.0, 1.0), &i.label, 5.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
