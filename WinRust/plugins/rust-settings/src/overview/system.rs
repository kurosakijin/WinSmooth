use super::*;

type Link = (Part, &'static str, &'static str, &'static str);

fn links(hub: usize) -> &'static [Link] {
    match hub {
        2 => &[
            (Part::Radio(0), "\u{E702}", "Bluetooth", ""),
            (Part::Title(BT_PAGE), "\u{E772}", "Devices", "Mouse, keyboard, pen, audio, displays and docks, other devices"),
            (Part::Title(26), "\u{E749}", "Printers & scanners", "Preferences"),
            (Part::Action("mobile-devices"), "\u{E8EA}", "Mobile devices", "Portable devices, pairing and shared experiences"),
            (Part::Action("camera"), "\u{E722}", "Cameras", "Connected cameras and permissions"),
            (Part::Title(24), "\u{E962}", "Mouse", "Buttons, pointer speed, scrolling"),
            (Part::Title(38), "\u{EFA5}", "Touchpad", "Taps, scrolling, zoom"),
            (Part::Title(34), "\u{E768}", "AutoPlay", "Removable drives, memory cards"),
        ],
        3 => &[
            (Part::Radio(1), "\u{E701}", "Wi-Fi", "Connect, manage known networks, metered network"),
            (Part::Title(NET_PAGE), "\u{E839}", "Ethernet", "Authentication, IP and DNS settings, metered network"),
            (Part::Section(NET_PAGE,"VPN"), "\u{E705}", "VPN", "Add, connect, manage"),
            (Part::Radio(2), "\u{E88A}", "Mobile hotspot", "Share your internet connection"),
            (Part::Radio(3), "\u{E709}", "Airplane mode", "Stop wireless communication"),
            (Part::NetworkSection(true), "\u{E968}", "Proxy", "Proxy server for Wi-Fi and Ethernet connections"),
            (Part::Action("network-dialup"), "\u{E717}", "Dial-up", "Set up a dial-up Internet connection"),
            (Part::NetworkSection(false), "\u{E774}", "Advanced network settings", "Network adapters and DNS settings"),
        ],
        7 => &[
            (Part::Title(17), "\u{E823}", "Date & time", "Time zone, clock and synchronization"),
            (Part::Title(29), "\u{E774}", "Language & region", "Regional format and language preferences"),
            (Part::Title(30), "\u{E765}", "Typing", "Keyboard and input preferences"),
        ],
        9 => &[
            (Part::Group("Vision"), "", "", ""),
            (Part::Action("easeofaccess-display"), "\u{E8D2}", "Text size", "Change the size of text across Windows"),
            (Part::Title(27), "\u{E7F4}", "Visual effects", "Scroll bars, transparency, animations, notification timeout"),
            (Part::Action("easeofaccess-mousepointer"), "\u{E7C9}", "Mouse pointer and touch", "Color, size, touch indicator"),
            (Part::Section(27,"Text cursor"), "\u{E8D2}", "Text cursor", "Text cursor thickness"),
            (Part::Action("easeofaccess-magnifier"), "\u{E71E}", "Magnifier", "Zoom, reading, view, invert colors"),
            (Part::Action("easeofaccess-colorfilter"), "\u{E790}", "Color filters", "Adjust colors for color blindness"),
            (Part::Action("easeofaccess-highcontrast"), "\u{E793}", "Contrast themes", "Choose a theme to make content easier to see"),
            (Part::Action("easeofaccess-narrator"), "\u{E8BD}", "Narrator", "Voice, volume and keyboard feedback"),
            (Part::Group("Hearing"), "", "", ""),
            (Part::Title(28), "\u{E767}", "Audio", "Mono audio, alerts and sound notifications"),
            (Part::Action("easeofaccess-closedcaptioning"), "\u{E7F0}", "Captions", "Live captions and caption style"),
            (Part::Group("Interaction"), "", "", ""),
            (Part::Action("easeofaccess-speechrecognition"), "\u{E720}", "Speech", "Voice access, voice typing"),
            (Part::Title(25), "\u{E765}", "Keyboard", "Sticky, Filter and Toggle keys, repeat speed"),
            (Part::Title(24), "\u{E962}", "Mouse", "Mouse keys, pointer speed, trails"),
            (Part::Action("easeofaccess-eyecontrol"), "\u{E7B3}", "Eye control", "Eye tracker detection and control"),
        ],
        11 => &[
            (Part::Check, "", "", ""),
            (Part::UpdateOffer, "\u{E946}", "Update details", "Available and optional updates"),
            (Part::Group("More options"), "", "", ""),
            (Part::Latest, "\u{E789}", "Get the latest updates as soon as they're available", "Be among the first to get non-security updates, fixes, and improvements."),
            (Part::Action("windowsupdate-pause"), "\u{E769}", "Pause updates", "Select the date to pause updates until."),
            (Part::Title(40), "\u{E81C}", "Update history", ""),
            (Part::Action("windowsupdate-options"), "\u{E713}", "Advanced options", "Delivery Optimization, optional updates, active hours, other update settings"),
            (Part::Action("windowsinsider"), "\u{E716}", "Windows Insider Program", "Review your build and flight status and updates"),
        ],
        10 => &[
            (Part::Title(SECURITY_PAGE), "\u{EA18}", "Rust Defender", "Virus and threat protection, firewall and device security"),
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
            (Part::Title(APPS_PAGE), "\u{E8FD}", "Installed apps", "Uninstall and manage apps on your PC"),
            (Part::Action("advanced-apps"), "\u{E713}", "Advanced app settings", "Choose where to get apps, startup and permissions"),
            (Part::Title(DEFAULT_APPS_PAGE), "\u{E8B7}", "Default apps", "Set defaults for apps, file types, and link types"),
            (Part::Action("appactions"), "\u{E8FB}", "Actions", "Windows can recommend actions from these apps."),
            (Part::Action("appsforwebsites"), "\u{E8A7}", "Apps for websites", "Websites that can open in an app instead of a browser"),
            (Part::Action("videoplayback"), "\u{E714}", "Video playback", "Hardware decoding, subtitles, buffering and HDR"),
            (Part::Title(31), "\u{E7E8}", "Startup", "Apps that start automatically when you sign in"),
            (Part::Action("system-resume"), "\u{E8EA}", "Resume", "Continue work across devices"),
            (Part::Title(39), "\u{E8A5}", "Defaults by file type", "See which app opens each file type"),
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
    links(hub).iter().any(|link| link.0 == Part::Title(page) || matches!(link.0, Part::Action(key) if page_for(key)==page))
}

fn top(hub: usize) -> i32 { match hub { 1 => 242, 2 => 388, _ => 112 } }

fn step(part: Part) -> i32 {
    match part { Part::Group(_) => 46, Part::Check => 100, Part::UpdateOffer => 54, _ => 72 }
}

pub(super) fn height(hub: usize) -> i32 {
    top(hub) + links(hub).iter().map(|v| step(v.0)).sum::<i32>()
}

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
    if hub == 2 {
        let n = bt::state().paired.len().min(2);
        let w = (r - l + p(6)) / (n + 1) as i32;
        for i in 0..=n {
            let left = l + i as i32 * w;
            let rect = RECT { left, right: if i == n { r } else { left + w - p(6) }, top:p(112)-scroll, bottom:p(332)-scroll };
            items.push((if i == n { Part::AddDevice } else { Part::DeviceTile(i) }, rect));
        }
        items.push((Part::Title(BT_PAGE), RECT { left:l, right:r, top:p(340)-scroll, bottom:p(376)-scroll }));
    }
    let mut y = top(hub);
    for link in links(hub) {
        let end = y + step(link.0);
        if !matches!(link.0, Part::Group(_)) {
            items.push((link.0, RECT { left: l, right: r, top: p(y+2)-scroll, bottom: p(end-2)-scroll }));
        }
        y = end;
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
    let links = links(a.hub);
    let snap = SNAP.with_borrow(std::sync::Arc::clone);
    let rows = parts(cw, a.dpi, scroll, a.hub);
    let offset = rows.len().saturating_sub(links.iter().filter(|v| !matches!(v.0,Part::Group(_))).count());
    unsafe {
        glass::with_canvas(mem, |g| {
            let mut y = top(a.hub);
            for &(part,_,_,_) in links {
                if let Part::Group(name) = part {
                    let (left, right) = col(cw,a.dpi);
                    ink.bold(14.0, name, RECT {left, right, top:p(y+12)-scroll, bottom:p(y+44)-scroll}, t.fg, DT_LEFT);
                }
                y += step(part);
            }
            let mut menu = links.iter().filter(|e| !matches!(e.0, Part::Group(_)));
            for (i, (part, r)) in rows.into_iter().enumerate() {
                let link = if i >= offset { menu.next() } else { None };
                if r.bottom < p(HEAD) || r.top > ch { continue; }
                let hot = a.hover == Some(i);
                let area = |left, y, height| RECT { left, top: r.top + p(y), bottom: r.top + p(y + height), right: r.right - p(8) };
                if a.hub == 2 && i < offset {
                    extra::device(g, ink, t, r, a.dpi, hot, part);
                } else if i < offset {
                    if hot { glass::fill_rounded_on(g, r, t.fg, 0.05, p(6)); }
                    if i == 0 {
                        let width = p(120).min((r.right - r.left) / 3);
                        let h = width * 9 / 16;
                        let y = (r.top + r.bottom - h) / 2;
                        let frame = RECT { left: r.left, right: r.left + width, top: y, bottom: y+h };
                        glass::fill_rounded_on(g, frame, rgb(0, 0, 0), 1.0, p(5));
                        glass::fill_rounded_on(g, inset(frame, p(4)), t.bg, 1.0, p(3));
                        if let Some(path) = snap.wallpaper.0.as_deref() {
                            draw::preview_picture(mem, inset(frame, p(3)), p(4), (Some(path), snap.wallpaper.1));
                        } else {
                            ink.icon(22.0, "\u{E7F4}", frame, t.accent, DT_CENTER);
                        }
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
                    if let Some(link) = link {
                        extra::row(g, ink, t, r, a.dpi, hot, *link, &snap);
                    }
                }
            }
        });
    }
}

#[test]
fn category_targets_fit_at_each_scale() {
    for dpi in [84,96,120,144,168,192,240,288,384] {
        for width in [680,740,800,1024,1366,1920,3840] {
            let cw=width*dpi/96;
            for hub in [1,2,3,4,5,7,9,10,11,12] {
                let rows = parts(cw,dpi,0,hub);
                for (i,(_,r)) in rows.iter().enumerate() {
                    assert!(r.right <= cw && r.right > r.left && r.top < r.bottom);
                    assert!(r.bottom <= height(hub)*dpi/96);
                    for (_, other) in &rows[i+1..] {
                        assert!(other.left>=r.right || other.right<=r.left || other.top>=r.bottom || other.bottom<=r.top);
                    }
                }
            }
        }
    }
}
