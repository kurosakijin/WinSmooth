use super::*;
use smooth_platform::util;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

const INSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinRust";
const PROJECT: &str = "https://github.com/kurosakijin/WinSmooth";

pub(super) fn updates(l: &mut List) {
    let get = |key| util::reg_u32(HKEY_LOCAL_MACHINE, INSTALL, key);
    let version = util::reg_text(HKEY_LOCAL_MACHINE, INSTALL, "DisplayVersion").unwrap_or_default();
    let enabled = get("AutoUpdate") != Some(0);
    let notify = get("AutoUpdateNotifyOnly") == Some(1);
    l.section("WinSmooth");
    l.button(&format!("WinSmooth {version}"), "Free and open source", "GitHub", Act::Url(PROJECT.into()));
    l.switch("Automatic updates", "Check GitHub for signed WinSmooth releases", enabled,
        Act::UpdatePolicy(if enabled { "autoupdate off" } else { "autoupdate on" }));
    if enabled {
        l.switch("Ask before installing", "Show a notification when an update is available", notify,
            Act::UpdatePolicy(if notify { "autoupdate notify off" } else { "autoupdate notify on" }));
    }
    l.button("Check for updates", "Review releases and installed components", "Open", Act::SystemPage("winrust"));
}

fn link(l: &mut List, name: &str, sub: &str, key: &'static str) {
    let r = l.a.cut_top(66.0).inset(0.0, 2.0);
    if l.dry { return; }
    let ui = &mut *l.ui;
    let c = ui.c;
    let glyph = match key {
        "display" => '\u{E7F4}', "sound" => '\u{E767}', "network" => '\u{E774}',
        "bluetooth" => '\u{E702}', "power" => '\u{E7E8}', "personal" => g::BRUSH,
        "wallpaper" => '\u{EB9F}', "contextmenu" => '\u{E8FD}', "shortcut" => g::KEYBOARD,
        "apps" => g::APPS, "defaultapps" => '\u{E8B7}', "task-manager" => '\u{E9D9}',
        "security" => g::SHIELD, "update" => '\u{E895}', "about" => g::INFO, _ => '\u{E770}',
    };
    ui.p.fill(r, ROW_RADIUS, c.card);
    ui.spot(r, name, ROW_RADIUS, Act::SystemPage(key)).detail = sub.to_owned();
    let mut q = r.inset(16.0, 0.0);
    ui.p.icon(glyph, q.cut_left(24.0), 19.0, c.text);
    ui.p.icon('\u{E76C}', q.cut_right(18.0), 11.0, c.dim);
    q.cut_left(14.0);
    ui.text(name, rect(q.x, q.y + 10.0, q.w, 21.0), 14.0, 400, c.text);
    ui.text(sub, rect(q.x, q.y + 31.0, q.w, 19.0), 12.5, 400, c.dim);
}

pub(super) fn control_panel(l: &mut List) {
    l.section("Rust Control Panel");
    link(l, "System overview", "Device details, storage and Windows version", "--control-panel");
    let st = l.ui.st;
    if let Some(on) = st.net.wifi { l.switch("Wi-Fi", "", on, Act::Wifi(!on)); }
    if let Some(on) = st.net.bluetooth { l.switch("Bluetooth", "", on, Act::Bluetooth(!on)); }
    l.switch("Mute speakers", "", st.sound.muted, Act::Mute);
    for (section, items) in SECTIONS {
        l.section(section);
        if *section == "Desktop" {
            for (name, title, inverted, fallback) in [
                ("AppsUseLightTheme", "Dark mode for applications", true, true),
                ("SystemUsesLightTheme", "Dark mode for Windows", true, true),
                ("EnableTransparency", "Transparency effects", false, true),
            ] {
                let on = util::personal(name, fallback);
                l.switch(title, "", on ^ inverted, Act::Personalize(name, !on));
            }
        }
        for &(name, summary, key) in *items {
            link(l, name, summary, key);
        }
        if *section == "Desktop" {
            l.button("Taskbar", "Position, pinned apps and system tray", "Customize", Act::Open(What::Settings(Page::Bar)));
            l.button("Start and search", "Search, app visibility and shortcuts", "Customize", Act::Open(What::Settings(Page::Search)));
        }
    }
    l.button("WinSmooth updates", "Release source and update preferences", "Manage", Act::Open(What::Settings(Page::About)));
}

type Section = (&'static str, &'static [(&'static str, &'static str, &'static str)]);
const SECTIONS: &[Section] = &[
    ("Devices and connections", &[
        ("Display", "Resolution, scaling, brightness and refresh rate", "display"),
        ("Sound", "Output, microphone and app volume", "sound"),
        ("Network", "Wi-Fi, Ethernet, DNS and VPN", "network"),
        ("Bluetooth", "Devices and airplane mode", "bluetooth"),
        ("Power and storage", "Power plans, battery and disks", "power"),
    ]),
    ("Desktop", &[
        ("Personalization", "Desktop icons, colors, fonts and window effects", "personal"),
        ("Wallpaper", "Background, lock screen and live wallpaper", "wallpaper"),
        ("Right-click menu", "Manage context menu extensions", "contextmenu"),
        ("Keyboard shortcuts", "System and application key bindings", "shortcut"),
    ]),
    ("Apps and maintenance", &[
        ("Installed apps", "Manage software and storage usage", "apps"),
        ("Default apps", "File types and default programs", "defaultapps"),
        ("Task Manager", "Processes, performance and startup", "task-manager"),
        ("Security", "Protection status and Windows security tools", "security"),
        ("Windows Update", "Windows updates and history", "update"),
        ("About this PC", "Processor, memory and operating system", "about"),
    ]),
];
