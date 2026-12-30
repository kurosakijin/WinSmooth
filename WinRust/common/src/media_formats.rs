use std::path::Path;
pub const VIDEO: &[&str] = &[
    "mp4","m4v","mkv","avi","mov","wmv","webm","3gp","3g2","3gpp","mpg","mpeg","mpe","mpv","m1v","m2v",
    "ts","mts","m2ts","m2t","m2p","vob","vro","flv","f4v","ogv","ogm","divx","asf","rm","rmvb","qt","dv",
    "mxf","h264","264","avc","hevc","h265","265","av1","ivf","y4m","mjpg","mjpeg","amv","wtv","dvr-ms",
    "mod","tod","gxf","nut","nsv","m4s","bik","vp8","vp9",
];
pub const AUDIO: &[&str] = &[
    "mp3","wav","flac","m4a","aac","ogg","opus","wma","aif","aiff","aifc","alac","amr","ape","au","caf","dts",
    "dtshd","ac3","eac3","ec3","mp2","mpga","mpa","m4b","mka","oga","ra","spx","tak","tta","voc","wv","w64",
    "a52","mpc","ofr","snd","weba","dsf","dff","thd","truehd","adts","ac4","m4r","xm","it","s3m",
];

pub fn matches(path: &Path, types: &[&str]) -> bool {
    path.extension().is_some_and(|e| types.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

pub fn media(path: &Path) -> bool { matches(path, VIDEO) || matches(path, AUDIO) }

pub fn filter() -> &'static str {
    static FILTER: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FILTER.get_or_init(|| {
        let patterns = |list: &[&str]| list.iter().map(|s| format!("*.{s}")).collect::<Vec<_>>().join(";");
        let (a,v) = (patterns(AUDIO),patterns(VIDEO));
        format!("All media|{v};{a};*.m3u;*.m3u8|Videos|{v}|Audio|{a}|Playlists|*.m3u;*.m3u8|All files|*.*|")
    })
}

#[test]
fn filters_match_the_player() {
    for ext in VIDEO.iter().chain(AUDIO) {
        assert!(media(Path::new(&format!("sample.{}", ext.to_ascii_uppercase()))));
        assert!(filter().contains(&format!("*.{ext}")));
        assert!(crate::assoc::WT_TYPES.iter().any(|t|t.2=="player" && t.4.contains(ext)));
    }
    assert!(!media(Path::new("sample.mp4.exe")));
}
