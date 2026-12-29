//! Where everything stands on the installer's desktop, logical px. Pure: tested on its own (`[[test]] installer-desktop`).

pub(crate) const DESK_W: f32 = 980.0;
/// The picture ends here and the footer with the buttons starts.
pub(crate) const DESK_H: f32 = 594.0;
/// The taskbar above the component groups.
pub(crate) const BAR_T: f32 = 68.0;
/// Below the windows: the headline and up to three lines under it.
pub(crate) const SAY_T: f32 = 498.0;
const _: () = assert!(BAR_T + 56.0 < SAY_T && SAY_T < DESK_H);

/// A component's window on the desktop: left, top, right, bottom. None = the taskbar (topbar), or a component nobody placed.
pub(crate) fn place(name: &str) -> Option<[f32; 4]> {
    let (l, t, w, h) = match name {
        "rust-explorer-app" => (32.0, 123.0, 280.0, 51.0),
        "photoview" => (32.0, 181.0, 280.0, 51.0),
        "wiztree" => (32.0, 239.0, 280.0, 51.0),
        "rust-settings" => (32.0, 297.0, 280.0, 51.0),
        "rust-shortcuts" => (32.0, 355.0, 280.0, 51.0),
        "rust-explorer" => (350.0, 123.0, 304.0, 57.0),
        "rust-search" => (350.0, 187.0, 304.0, 57.0),
        "rtaskmgr-win32" => (350.0, 251.0, 304.0, 57.0),
        "wintools" => (350.0, 315.0, 304.0, 91.0),
        "debloat" => (692.0, 123.0, 256.0, 137.0),
        "purge" => (692.0, 269.0, 256.0, 137.0),
        _ => return None,
    };
    Some([l, t + BAR_T, l + w, t + BAR_T + h])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `name: ..` of every entry of the PLUGINS table.
    fn plugin_names() -> Vec<&'static str> {
        let table = include_str!("../main.rs").split_once("const PLUGINS").unwrap().1;
        let names: Vec<&str> = table.lines().filter_map(|l| l.trim().strip_prefix("name: ")).map(|n| match n.split(',').next().unwrap() {
            "RUST_EXPLORER" => "rust-explorer",
            quoted => quoted.trim_matches('"'),
        }).collect();
        assert!(names.contains(&"topbar") && names.len() >= 12, "the PLUGINS table was not read: {names:?}");
        names
    }

    #[test]
    fn every_component_has_a_window() {
        for n in plugin_names() {
            assert!(n == "topbar" || place(n).is_some(), "{n} has no place on the installer's desktop: the window could not install it");
        }
    }

    #[test]
    fn windows_stay_on_the_desktop_and_apart() {
        let all: Vec<_> = plugin_names().into_iter().filter_map(|n| Some((n, place(n)?))).collect();
        for (k, (n, a)) in all.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= BAR_T + 56.0 && a[2] <= DESK_W && a[3] <= SAY_T, "{n} leaves the desktop");
            for (m, b) in &all[k + 1..] {
                assert!(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1], "{n} covers {m}");
            }
        }
    }
}
