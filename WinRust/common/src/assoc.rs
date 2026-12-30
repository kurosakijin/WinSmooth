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
