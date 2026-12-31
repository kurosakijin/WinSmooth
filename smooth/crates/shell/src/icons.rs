//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, wins};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";
pub const ACCOUNT: &str = "winsmooth:account-picture";
pub const START: &str = "start:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    if let Some(path) = key.strip_prefix(START) {
        return image::load(path, 384).ok();
    }
    if smooth_core::tasks::cs2_identity(key,key) {
        return apps::icon(smooth_core::tasks::CS2, SIZE.load(Relaxed)).or_else(||window.and_then(wins::icon));
    }
    if crate::update::paired() && (key.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER)
        || key.to_ascii_lowercase().ends_with(r"\rust-explorer.exe") || key.to_ascii_lowercase().ends_with(r"\rs-files.exe")) {
        if let Some(root) = std::env::var_os("SystemRoot") {
            let exe = std::path::PathBuf::from(root).join("explorer.exe");
            if exe.is_file() {
                if let Some(icon) = apps::icon(&exe.to_string_lossy(), SIZE.load(Relaxed)) { return Some(icon); }
            }
        }
    }
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if key == ACCOUNT {
        return image::load(&smooth_platform::util::account_photo()?, 128).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    let px = SIZE.load(Relaxed);
    let usable = |p: &Pixels| !paper(p);
    let desktop_id = !key.contains('\\') && !key.contains('!');
    let own = || window.and_then(wins::icon).filter(usable);
    let prefer_window = desktop_id || (ext == "exe" && (key.to_ascii_lowercase().ends_with(r"\wintools\wintools.exe") || !apps::has_icon(key)));
    if prefer_window {
        if let Some(p) = own() { return Some(p); }
    }
    let file = apps::icon(key, px);
    if window.is_none() && !desktop_id && !matches!(ext.as_str(), "exe" | "lnk") {
        return file.or_else(|| apps::sender_icon(key));
    }
    file.filter(usable).or_else(|| if prefer_window { None } else { own() }).or_else(|| {
        let h = window?;
        let exe = smooth_platform::util::process_path(wins::pid(smooth_platform::util::hwnd(h)))?;
        if key.eq_ignore_ascii_case(&exe) || !apps::has_icon(&exe) { return None; }
        apps::icon(&exe, px).filter(usable)
    }).or_else(|| apps::sender_icon(key).filter(usable))
}

fn paper(p: &Pixels) -> bool {
    // The Windows unknown-file glyph is a white sheet with an empty upper-right fold.
    if p.w < 12 || p.h != p.w { return false; }
    let pixel = |x: usize, y: usize| {
        let n = p.w as usize;
        &p.bgra[(y * n / 100 * n + x * n / 100) * 4..][..4]
    };
    if pixel(80, 9)[3] > 32 || pixel(20, 9)[3] < 128 || pixel(80, 85)[3] < 128 { return false; }
    (20..90).step_by(5).all(|y| (24..74).step_by(5).all(|x| {
        (x >= 55 && y < 36) || pixel(x,y).iter().all(|&c| c >= 235)
    }))
}

#[test]
#[ignore = "reads open applications on the interactive desktop"]
fn live_task_icons() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut installed = apps::installed();
    apps::sync_programs(&mut installed, &mut apps::start_folders());
    let ids: Vec<_> = installed.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    for (i, w) in wins::Lister::default().list().iter().enumerate() {
        let key = smooth_core::tasks::match_app(&w.aumid, &w.exe, &ids).map_or(&*w.exe, |i| ids[i].0);
        let name = |s: &str| s.rsplit('\\').next().unwrap_or_default().chars().take(42).collect::<String>();
        if let Some(p) = load(key, Some(w.hwnd)) {
            assert!(!paper(&p), "generic file icon for {}", name(&w.exe));
            eprintln!("{i} {} -> {} {}x{}", name(&w.exe), name(key), p.w, p.h);
            if let Some(dir) = std::env::var_os("SMOOTH_TEST_ICONS") {
                image::save_png(&std::path::PathBuf::from(dir).join(format!("{i}.png")), &p).unwrap();
            }
        } else { eprintln!("{i} {} -> {} monogram", name(&w.exe), name(key)); }
    }
}
