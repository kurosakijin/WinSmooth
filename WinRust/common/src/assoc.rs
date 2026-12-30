//! File types and Windows programs that WinRust registers as handlers and redirects: shared by the installer (wintools and
//! Photo Viewer) and by the Default apps page of rust-settings, so the lists cannot drift apart.

/// Windows' programs that wintools stands in for. mmc.exe: only eventvwr/devmgmt/diskmgmt.msc, the rest passes through.
pub const WT_REPLACES: [&str; 5] = ["notepad.exe", "calc.exe", "regedit.exe", "mmc.exe", "wmplayer.exe"];

/// (ProgID, name in "Open with" and RegisteredApplications, wintools command, what it is, extensions).
pub const WT_TYPES: [(&str, &str, &str, &str, &[&str]); 2] = [
    ("WinRustText", "WinRust Notepad", "notepad", "Text file", &["txt", "log", "ini", "cfg", "md", "env"]),
    ("WinRustMedia", "WinRust Player", "player", "Media file", &[
        "mp4","m4v","mkv","avi","mov","wmv","webm","3gp","3g2","3gpp","mpg","mpeg","mpe","mpv",
        "m1v","m2v","ts","mts","m2ts","m2t","m2p","vob","vro","flv","f4v","ogv","ogm","divx",
        "asf","rm","rmvb","qt","dv","mxf","h264","264","avc","hevc","h265","265","av1","ivf",
        "y4m","mjpg","mjpeg","amv","wtv","dvr-ms","mod","tod","gxf","nut","nsv","m4s","bik","vp8",
        "vp9","mp3","wav","flac","m4a","aac","ogg","opus","wma","aif","aiff","aifc","alac","amr",
        "ape","au","caf","dts","dtshd","ac3","eac3","ec3","mp2","mpga","mpa","m4b","mka","oga",
        "ra","spx","tak","tta","voc","wv","w64","a52","mpc","ofr","snd","weba","dsf","dff",
        "thd","truehd","adts","ac4","m4r","xm","it","s3m","m3u","m3u8",
    ]),
];

/// Photo Viewer's types, in step with photoview's EXTS.
pub const PV_EXTS: [&str; 11] = ["jpg", "jpeg", "jfif", "png", "bmp", "gif", "tif", "tiff", "webp", "heic", "avif"];
pub const PV_PROG: &str = "WinRustPhoto";
pub const PV_APP: &str = "WinRust Photo Viewer";

const ROUTES: &str = r"HKCU\Software\WinSmooth\FileTypes";

pub fn file_tool(ext: &str) -> Option<&'static str> {
    if PV_EXTS.contains(&ext) { return Some("photoview"); }
    WT_TYPES.iter().find(|t| t.4.contains(&ext)).map(|t| t.2)
}

pub fn builtin_enabled(ext: &str) -> bool {
    let Some(tool) = file_tool(ext) else { return false };
    crate::reg::get_dword(ROUTES, ext).map_or(tool != "notepad", |n| n == 1)
}

pub fn set_builtin(ext: &str, enabled: bool) -> bool {
    file_tool(ext).is_some() && crate::reg::set_dword(ROUTES, ext, u32::from(enabled))
}
