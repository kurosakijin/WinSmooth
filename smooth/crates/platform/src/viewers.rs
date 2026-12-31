use crate::apps::{App, StartFolders};
use std::path::{Path, PathBuf};

const PHOTO: &str = r"photoview\photoview.exe";
const PLAYER: &str = r"wintools\wintools.exe";
const ENTRIES: [(&str, &str, &str); 3] = [
    ("WinSmooth!Photos", "Photo Viewer", PHOTO),
    ("WinSmooth!Music", "Player", PLAYER),
    ("WinSmooth!Video", "Video Player", PLAYER),
];

fn route(id: &str) -> Option<&'static str> {
    let lower = id.to_ascii_lowercase();
    let app = lower.strip_prefix(r"shell:appsfolder\").unwrap_or(&lower);
    match app.split_once('!').map(|p| p.0) {
        Some("microsoft.windows.photos_8wekyb3d8bbwe" | "microsoft.onedrive.photos_8wekyb3d8bbwe") => return Some(PHOTO),
        Some("microsoft.zunemusic_8wekyb3d8bbwe" | "microsoft.zunevideo_8wekyb3d8bbwe") => return Some(PLAYER),
        _ => {}
    }
    if let Some((_, _, path)) = ENTRIES.iter().find(|e| e.0.eq_ignore_ascii_case(app)) { return Some(path); }
    if app == "microsoft.windowsmediaplayer" || app.ends_with(r"\windows media player\wmplayer.exe") { return Some(PLAYER); }
    None
}

fn installed(rel: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let path = exe.parent()?.parent()?.join(rel);
    path.is_file().then_some(path)
}

pub fn integrate(apps: &mut Vec<App>, tree: &mut StartFolders) {
    for (id, name, path) in ENTRIES {
        let Some(exe) = installed(path) else { continue };
        let target = exe.to_string_lossy().into_owned();
        let keep = |a: &App| {
            route(&a.id) != Some(path) && route(&a.target) != Some(path) &&
            !(path == PHOTO && a.target.eq_ignore_ascii_case(&target)) && !(path == PLAYER && matches!(a.name.as_str(), "WinRust Player" | "WinSmooth Player" | "Player") && !a.id.starts_with("WinSmooth!"))
        };
        if id != "WinSmooth!Video" {
            apps.retain(keep);
            for children in tree.values_mut() { children.retain(keep); }
        }
        apps.push(App { id: id.into(), name: name.into(), target, ..App::default() });
    }
}

pub fn task_id(id: &str) -> Option<&'static str> {
    if id.eq_ignore_ascii_case("WinRust.player") || id.eq_ignore_ascii_case("WinSmooth!Video")
        || id.eq_ignore_ascii_case("WinSmooth!Music") { return Some("WinSmooth!Music"); }
    if id.eq_ignore_ascii_case("WinSmooth!Photos") { return Some("WinSmooth!Photos"); }
    None
}

pub fn window_id(class: &str, exe: &str) -> Option<&'static str> {
    let path = exe.to_ascii_lowercase();
    match class {
        "wintools-player" if path.ends_with(r"\wintools\wintools.exe") => Some("WinSmooth!Music"),
        "WinRustPhoto" if path.ends_with(r"\photoview\photoview.exe") => Some("WinSmooth!Photos"),
        _ => None,
    }
}

pub fn icon(id: &str, size: i32) -> Option<crate::image::Pixels> {
    use crate::image::Pixels;
    let kind = ENTRIES.iter().position(|entry| entry.0 == id)?;
    let px = size.clamp(16, 128) as u32;
    let n = px * 4;
    let mut pixels = Pixels { w: n, h: n, bgra: vec![0; (n*n*4) as usize] };
    for y in 0..n {
        for x in 0..n {
            let u = (x as f32 + 0.5) / n as f32;
            let v = (y as f32 + 0.5) / n as f32;
            let disk = |cx: f32, cy: f32, r: f32| (u-cx).powi(2) + (v-cy).powi(2) <= r*r;
            let corner = |z: f32| ((z-0.5).abs()-0.255).max(0.0).powi(2);
            if corner(u) + corner(v) > 0.213_f32.powi(2) { continue; }
            let (glyph, base) = match kind {
                0 => (disk(0.66,0.32,0.082) || ((0.15..0.85).contains(&u) && v < 0.77 &&
                    v > (0.38 + (u-0.38).abs()*1.15).min(0.54 + (u-0.68).abs())), [222,127,18,255]),
                1 => (disk(0.322,0.674,0.105) || disk(0.657,0.60,0.105) ||
                    ((0.35..0.76).contains(&u) && v >= 0.355 - 0.22*u &&
                    (v < 0.477 - 0.22*u || u < 0.425 && v < 0.68 || u > 0.685 && v < 0.61)), [91,61,231,255]),
                _ => ((0.354..0.79).contains(&u) && (v-0.5).abs() < (0.79-u)*0.635, [206,76,118,255]),
            };
            let i = ((y*n+x)*4) as usize;
            let color = if glyph { [255;4] } else { base };
            pixels.bgra[i..i+4].copy_from_slice(&color);
        }
    }
    Some(pixels.shrink(px,px))
}

pub fn open(id: &str) -> Option<bool> {
    let file = Path::new(id);
    let (rel, arg) = if let Some(rel) = route(id) {
        (rel, None)
    } else {
        if !file.is_absolute() { return None; }
        let rel = match file.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "jfif" | "png" | "bmp" | "gif" | "tif" | "tiff" | "webp" | "heic" | "avif" => PHOTO,
            "mp3" | "wav" | "wma" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "mp4" | "m4v" |
            "mkv" | "avi" | "wmv" | "mov" | "webm" | "3gp" | "m3u" | "m3u8" => PLAYER,
            _ => return None,
        };
        if !file.is_file() { return None; }
        (rel, Some(file))
    };
    let mut cmd = std::process::Command::new(installed(rel)?);
    if rel == PLAYER {
        cmd.arg("player");
        if arg.is_none() {
            let video = id == "WinSmooth!Video" || id.to_ascii_lowercase().contains("zunevideo_");
            cmd.arg(if video { "--videos" } else { "--music" });
        }
    }
    Some(cmd.args(arg).spawn().is_ok())
}

#[test]
fn player_views_share_one_task_without_claiming_other_tools() {
    let exe = r"C:\Program Files\wintools\wintools.exe";
    assert_eq!(window_id("wintools-player", exe), task_id("WinSmooth!Video"));
    assert_eq!(task_id("WinSmooth!Music"), task_id("WinRust.player"));
    assert_eq!(window_id("wintools-notepad", exe), None);
    assert_eq!(window_id("WinRustPhoto", r"C:\Program Files\photoview\photoview.exe"), Some("WinSmooth!Photos"));
}
#[test]
fn exact_package_identity() {
    assert_eq!(route("Microsoft.Windows.Photos_8wekyb3d8bbwe!App"), Some(PHOTO));
    assert_eq!(route("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), Some(PLAYER));
    assert_eq!(route("WinSmooth!Video"), Some(PLAYER));
    assert_eq!(route("Microsoft.OneDrive.Photos_8wekyb3d8bbwe!OneDrive.App"), Some(PHOTO));
    assert_eq!(route("Microsoft.OneDrive_8wekyb3d8bbwe!OneDrive"), None);
    assert_ne!(icon("WinSmooth!Video",32).unwrap().bgra, icon("WinSmooth!Music",32).unwrap().bgra);
    assert_eq!(route("my.Microsoft.ZuneMusic_8wekyb3d8bbwe!App"), None);
}
