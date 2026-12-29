use super::*;

type Link = (Part, &'static str, &'static str, &'static str);

fn links(hub: usize) -> &'static [Link] {
    match hub {
        2 => &[
            (Part::Title(BT_PAGE), "\u{E702}", "Devices", "Bluetooth, paired devices, add a device"),
            (Part::Title(24), "\u{E962}", "Mouse", "Buttons, pointer speed, scrolling"),
            (Part::Title(26), "\u{E749}", "Printers & scanners", "Installed printers, default printer"),
            (Part::Title(34), "\u{E768}", "AutoPlay", "Removable drives, memory cards"),
            (Part::Title(38), "\u{EFA5}", "Touchpad", "Taps, scrolling, zoom"),
        ],
        3 => &[
            (Part::Title(NET_PAGE), "\u{E839}", "Network", "Connections, adapters and network status"),
            (Part::NetworkSection(false), "\u{E774}", "DNS", "Adapter and DNS server settings"),
            (Part::NetworkSection(true), "\u{E968}", "Proxy", "Proxy server and automatic setup script"),
        ],
        7 => &[
            (Part::Title(17), "\u{E823}", "Date & time", "Time zone, clock and synchronization"),
            (Part::Title(29), "\u{E774}", "Language & region", "Regional format and language preferences"),
            (Part::Title(30), "\u{E765}", "Typing", "Keyboard and input preferences"),
        ],
        9 => &[
            (Part::Title(25), "\u{E765}", "Keyboard", "Sticky keys, Filter keys, repeat speed"),
            (Part::Title(27), "\u{E7F4}", "Visual effects", "Animation, transparency, text cursor, notifications"),
            (Part::Title(28), "\u{E767}", "Audio", "Mono audio, alerts, captions"),
            (Part::Title(24), "\u{E962}", "Mouse pointer and mouse keys", "Pointer trails, keyboard control and pointer location"),
        ],
        10 => &[
            (Part::Title(SECURITY_PAGE), "\u{EA18}", "Windows Security", "Virus and threat protection, firewall and device security"),
            (Part::Title(36), "\u{E72E}", "App permissions", "Camera, microphone, location and other app permissions"),
        ],
        4 => &[
            (Part::Title(33), "\u{E7F4}", "Screen saver", "Screen saver and wait time"),
            (Part::Title(35), "\u{E8D2}", "Fonts", "Installed fonts and font smoothing"),
            (Part::Title(WALL_PAGE), "\u{EB9F}", "Background", "Pictures, solid colors, live wallpaper and lock screen"),
            (Part::Title(PERSONAL_PAGE), "\u{E790}", "Colors and themes", "Accent color, transparency effects, desktop icons"),
            (Part::Title(MENU_PAGE), "\u{E8FD}", "Context menu", "Commands shown when you right-click"),
            (Part::Title(TOPBAR_PAGE), "\u{E7F4}", "Taskbar", "Layout, pinned apps and system tray"),
        ],
        5 => &[
            (Part::Title(31), "\u{E7E8}", "Startup", "Apps that start when you sign in"),
            (Part::Title(39), "\u{E8A5}", "Defaults by file type", "See which app opens each file type"),
            (Part::Title(APPS_PAGE), "\u{E71D}", "Installed apps", "Uninstall and manage apps on your PC"),
            (Part::Title(DEFAULT_APPS_PAGE), "\u{E8B7}", "Default apps", "Defaults for file types and links"),
        ],
        12 => &[
            (Part::Title(TOPBAR_PAGE), "\u{E713}", "WinSmooth settings", "Taskbar, Start, widgets and appearance"),
            (Part::Title(SHORTCUTS_PAGE), "\u{E765}", "Keyboard shortcuts", "Customize app and system shortcuts"),
            (Part::Title(MENU_PAGE), "\u{E8FD}", "Context menu", "Manage right-click commands"),
            (Part::Title(WINRUST_UPDATE_PAGE), "\u{E895}", "WinSmooth updates", "Version and installed components"),
        ],
        _ => &[
            (Part::Title(0), "\u{E7F4}", "Display", "Monitors, brightness, night light, display profile"),
            (Part::Title(1), "\u{E767}", "Sound", "Volume levels, output, input, sound devices"),
            (Part::Title(20), "\u{EA8F}", "Notifications", "Alerts from apps and system"),
            (Part::Title(21), "\u{E916}", "Focus", "Reduce distractions"),
            (Part::Power, "\u{E7E8}", "Power", "Screen and sleep, power mode, energy saver"),
            (Part::Disk, "\u{EDA2}", "Storage", "Storage space, drives, configuration rules"),
            (Part::Title(22), "\u{E72D}", "Share", "Share files, photos, links and more"),
            (Part::Title(23), "\u{E7C4}", "Multitasking", "Snap windows, desktops, task switching"),
            (Part::Title(SHORTCUTS_PAGE), "\u{E765}", "Keyboard shortcuts", "Windows and application shortcuts"),
            (Part::Title(32), "\u{E77F}", "Clipboard", "Clipboard history and data"),
            (Part::Title(37), "\u{E7F4}", "Graphics", "Choose a graphics processor for each desktop app"),
            (Part::Title(ABOUT_PAGE), "\u{E946}", "About", "Device specifications, Windows version"),
        ],
    }
}

pub(super) fn contains(hub: usize, page: usize) -> bool {
    links(hub).iter().any(|link| link.0 == Part::Title(page))
}

fn top(hub: usize) -> i32 { if hub == 1 { 242 } else { 112 } }
pub(super) fn height(hub: usize) -> i32 { top(hub) + 72 * links(hub).len() as i32 }

pub(super) fn parts(cw: i32, dpi: i32, scroll: i32, hub: usize) -> Vec<(Part, RECT)> {
    let p = |n: i32| n * dpi / 96;
    let (l, r) = col(cw, dpi);
    let mut items = vec![];
    if hub == 1 {
        let mid = l + (r-l) * 56 / 100;
        let tile = |left, right, y, end| RECT { left, right, top: p(y) - scroll, bottom: p(end) - scroll };
        items.push((Part::Title(ABOUT_PAGE), tile(l, mid, 112, 222)));
        items.push((Part::Title(SECURITY_PAGE), tile(mid, r, 112, 166)));
        items.push((Part::Update, tile(mid, r, 170, 224)));
    }
    for (i, link) in links(hub).iter().enumerate() {
        let y = top(hub) + 72 * i as i32;
        items.push((link.0, RECT { left: l, right: r, top: p(y + 2) - scroll, bottom: p(y + 70) - scroll }));
    }
    items
}

thread_local! {
    pub(super) static DEVICE: (String, String) = (
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "This PC".into()),
        sys::string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName").unwrap_or_default(),
    );
}

pub(super) fn paint(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32, scroll: i32, ink: &mut Ink) {
    let p = |n: i32| n * a.dpi / 96;
    let offset = if a.hub == 1 { 3 } else { 0 };
    let snap = SNAP.with_borrow(std::sync::Arc::clone);
    let rows = parts(cw, a.dpi, scroll, a.hub);
    unsafe {
        glass::with_canvas(mem, |g| {
            for (i, (_, r)) in rows.into_iter().enumerate() {
                if r.bottom < p(HEAD) || r.top > ch { continue; }
                let hot = a.hover == Some(i);
                let area = |left, y, height| RECT { left, top: r.top + p(y), bottom: r.top + p(y + height), right: r.right - p(8) };
                if i < offset {
                    if hot { glass::fill_rounded_on(g, r, t.fg, 0.05, p(6)); }
                    if i == 0 {
                        let width = p(120).min((r.right - r.left) / 3);
                        let h = width * 9 / 16;
                        let y = (r.top + r.bottom - h) / 2;
                        let frame = RECT { left: r.left, right: r.left + width, top: y, bottom: y+h };
                        glass::fill_rounded_on(g, frame, rgb(0, 0, 0), 1.0, p(5));
                        glass::fill_rounded_on(g, inset(frame, p(4)), t.bg, 1.0, p(3));
                        ink.icon(22.0, "\u{E7F4}", frame, t.accent, DT_CENTER);
                        let x = frame.right + p(16);
                        DEVICE.with(|(name, model)| {
                            ink.bold(18.0, name, area(x, 25, 25), t.fg, DT_LEFT);
                            ink.body(13.5, model, area(x, 50, 20), t.dim, DT_LEFT);
                        });
                        ink.body(13.0, "Device details", area(x, 70, 20), t.accent, DT_LEFT);
                    } else {
                        let (glyph, name, info) = if i == 1 {
                            ("\u{EA18}", "Windows Security", match snap.secure { Some(true) => "Protected".into(), Some(false) => "Review protection".into(), None => "Protection settings".into() })
                        } else {
                            ("\u{E895}", "Windows Update", snap.checked.as_ref().map_or("Check for updates".into(), |day| format!("Last checked: {day}")))
                        };
                        ink.icon(20.0, glyph, RECT { right: r.left + p(44), ..r }, rgb(56, 160, 244), DT_CENTER);
                        ink.bold(14.0, name, area(r.left + p(48), 5, 22), t.fg, DT_LEFT);
                        ink.body(12.0, &info, area(r.left + p(48), 27, 20), t.dim, DT_LEFT);
                    }
                } else {
                    let (_, icon, name, sub) = links(a.hub)[i-offset];
                    glass::fill_rounded_on(g, r, if hot { t.hover } else { t.card }, 1.0, p(4));
                    ink.icon(19.0, icon, RECT { right: r.left + p(56), ..r }, t.fg, DT_CENTER);
                    let line = |y| RECT { right: r.right - p(42), ..area(r.left + p(58), y, 19) };
                    ink.body(14.0, name, line(15), t.fg, DT_LEFT);
                    ink.body(12.5, sub, line(34), t.dim, DT_LEFT);
                    ink.icon(11.0, "\u{E76C}", RECT { left: r.right - p(46), ..r }, t.fg, DT_CENTER);
                }
            }
        });
    }
}
