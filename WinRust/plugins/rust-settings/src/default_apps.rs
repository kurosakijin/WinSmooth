//! Explorer defaults live in WinSmooth's user preferences. Windows associations are read-only here.

use super::*;
use winrust_common::assoc::{PV_APP, PV_EXTS, PV_PROG, WT_REPLACES, WT_TYPES};
use winrust_common::media_formats::{AUDIO, VIDEO};

const MEDIA: [(&str, &[&str]); 4] = [
    ("Music", AUDIO), ("Videos", VIDEO), ("Photos", &PV_EXTS), ("Playlists", &["m3u", "m3u8"]),
];

/// True when `rel` is a file under Program Files, where the installer puts our tools.
fn installed(rel: &str) -> bool {
    std::path::PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())).join(rel).is_file()
}

/// The ProgId the user picked for a type: UserChoiceLatest on newer Windows 11, else UserChoice.
fn choice(ext: &str) -> Option<String> {
    let base = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}");
    [r"UserChoiceLatest\ProgId", "UserChoiceLatest", "UserChoice"].iter().find_map(|sub| {
        sys::string(HKEY_CURRENT_USER, &format!(r"{base}\{sub}"), "ProgId").filter(|s| !s.is_empty())
    })
}

/// The Debugger value of a program redirected through Image File Execution Options.
fn debugger(exe: &str) -> Option<String> {
    sys::string(HKEY_LOCAL_MACHINE, &format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\{exe}"), "Debugger")
}

/// The user's handler for `ext` is `prog`.
fn is_ours(prog: &str, choice: Option<&str>) -> bool {
    choice.is_some_and(|p| p.eq_ignore_ascii_case(prog))
}

/// The Debugger sends `exe` to wintools.
fn redirected(dbg: Option<&str>) -> bool {
    dbg.is_some_and(|d| d.to_ascii_lowercase().contains("wintools.exe"))
}

fn not_installed() -> String {
    t!("Не установлено", "Not installed", ar: "غير مثبت", ja: "未インストール", pt: "Não instalado", zh: "未安装", es: "No instalado", de: "Nicht installiert", fr: "Non installé", tr: "Yüklenmedi", tw: "尚未安裝", ko: "설치되지 않음", uk: "Не встановлено", pl: "Nie zainstalowano").into()
}

fn default_text() -> String {
    t!("По умолчанию", "Default", ar: "افتراضي", ja: "既定", pt: "Padrão", zh: "默认", es: "Predeterminada", de: "Standard", fr: "Par défaut", tr: "Varsayılan", tw: "預設", ko: "기본값", uk: "За замовчуванням", pl: "Domyślne").into()
}

fn other_app() -> String {
    t!("Другая программа", "Other app", ar: "تطبيق آخر", ja: "別のアプリ", pt: "Outro aplicativo", zh: "其他应用", es: "Otra aplicación", de: "Andere App", fr: "Autre application", tr: "Başka uygulama", tw: "其他應用程式", ko: "다른 앱", uk: "Інша програма", pl: "Inna aplikacja").into()
}

/// "Default", "Default for 4 of 6", "Other app" or "Not installed".
fn status_text(installed: bool, ours: usize, total: usize) -> String {
    if !installed {
        not_installed()
    } else if ours == total {
        default_text()
    } else if ours == 0 {
        other_app()
    } else {
        tf!("По умолчанию: {} из {}", "Default for {} of {}", ar: "افتراضي لـ{} من {}", ja: "既定: {} / {}", pt: "Padrão para {} de {}", zh: "已默认 {} / {} 项", es: "Predeterminada para {} de {}", de: "Standard für {} von {}", fr: "Par défaut pour {} sur {}", tr: "{} / {} için varsayılan", tw: "預設：{} / {} 項", ko: "{} / {}개 기본값", uk: "За замовчуванням: {} із {}", pl: "Domyślna dla {} z {}", ours, total)
    }
}

fn app_label(app: &str) -> String {
    match app {
        "WinRust Notepad" | "WinSmooth Notepad" => "Notepad".into(),
        "WinRust Player" | "WinSmooth Player" => "Player".into(),
        "WinRust Photo Viewer" | "WinSmooth Photo Viewer" => "Photo Viewer".into(),
        other => other.to_string(),
    }
}

fn local_label(ext: &str) -> Option<String> {
    let tool = winrust_common::assoc::file_tool(ext)?;
    if tool == "photoview" {
        return installed(r"photoview\photoview.exe").then(|| app_label(PV_APP));
    }
    if !installed(r"wintools\wintools.exe") || !winrust_common::wintools::load_installed().has_id(tool) { return None; }
    WT_TYPES.iter().find(|t| t.2 == tool).map(|t| app_label(t.1))
}

pub(super) fn choices(ext: &str) -> (Vec<String>, Option<usize>) {
    let Some(local) = local_label(ext) else { return (Vec::new(), None) };
    let system = windows_handler(ext);
    let system = if system == "No default" { "Ask Windows".into() } else { format!("Windows default · {system}") };
    (vec![local, system], Some(usize::from(!winrust_common::assoc::builtin_enabled(ext))))
}

pub(super) fn current(ext: &str) -> String {
    if winrust_common::assoc::builtin_enabled(ext) {
        if let Some(label) = local_label(ext) { return label; }
    }
    windows_handler(ext)
}

fn friendly_name(raw: &str, ext: &str) -> String {
    let name = raw.trim().trim_matches('"').rsplit(['\\', '/']).next().unwrap_or_default();
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "notepad.exe" => "Notepad".into(),
        "calc.exe" => "Calculator".into(),
        "regedit.exe" => "Registry Editor".into(),
        "mmc.exe" => "Microsoft Management Console".into(),
        "wmplayer.exe" => "Windows Media Player".into(),
        "photoview.exe" | "winrustphoto" => app_label(PV_APP),
        "winrustmedia" => app_label("WinRust Player"),
        "winrusttext" => app_label("WinRust Notepad"),
        "wintools.exe" | "wintools" => WT_TYPES.iter().find(|t| t.4.contains(&ext))
            .map_or_else(|| "WinSmooth".into(), |t| app_label(t.1)),
        "" | "pick an app" | "openwith.exe" => "No default".into(),
        _ if lower.starts_with("appx") => other_app(),
        _ if lower.ends_with(".exe") => name[..name.len()-4].into(),
        _ => app_label(name),
    }
}

fn windows_handler(ext: &str) -> String {
    use windows_sys::Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW};
    let key = format!(".{ext}");
    let mut data = [0u16;512];
    let mut n = data.len() as u32;
    let result = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, wide(&key).as_ptr(), null(), data.as_mut_ptr(), &mut n) };
    let name = if result == 0 && n > 1 && n <= data.len() as u32 {
        String::from_utf16_lossy(&data[..n as usize-1])
    } else { choice(ext).unwrap_or_default() };
    friendly_name(&name, ext)
}

fn type_rows(handler: impl Fn(&str) -> String) -> Vec<Row> {
    let mut types = vec!["pdf","html","htm","xml","zip","7z","rar","csv","doc","docx","xls","xlsx","pptx","json","md","log","svg"];
    let text = WT_TYPES[0].4;
    types.retain(|e| !text.contains(e));
    types.sort_unstable();
    types.dedup();
    let mut rows = vec![catalog::link("Default apps", "Choose which app opens each file in Explorer", DEFAULT_APPS_PAGE)];
    for (title, group) in MEDIA.into_iter().chain([("Text files", text), ("Other file types", types.as_slice())]) {
        rows.push(Row::Header(title.into()));
        rows.extend(group.iter().map(|&ext| {
            if winrust_common::assoc::file_tool(ext).is_some() {
                Row::Cycle(format!(".{ext}"), String::new, Op::FileApp(ext))
            } else {
                Row::Info(format!(".{ext}"), handler(ext))
            }
        }));
    }
    rows
}

pub(super) fn types() -> Vec<Row> {
    type_rows(windows_handler)
}

/// Every handler goes to the group it needs: needing setup first, then not installed, then already done.
pub(super) fn rows() -> Vec<Row> {
    let wt = installed(r"wintools\wintools.exe"); // WinRust Notepad, WinRust Player and the redirects
    let pv = installed(r"photoview\photoview.exe");
    let enabled = winrust_common::wintools::load_installed();
    let mut rows = vec![Row::Header("Open files in Explorer".into())];
    for (title, exts) in MEDIA.into_iter().chain([("Text files", WT_TYPES[0].4)]) {
        let count = exts.iter().filter(|e| winrust_common::assoc::builtin_enabled(e)).count();
        let value = match local_label(exts[0]) {
            Some(label) if count == exts.len() => label,
            Some(_) if count > 0 => "Multiple apps".into(),
            _ => "Windows default".into(),
        };
        rows.push(Row::Item(format!("{title}  ·  {} types", exts.len()), value, Cmd::FileTypes(title)));
    }
    rows.push(catalog::link("Defaults by file type", "All file types", 39));
    rows.push(Row::Header("Windows defaults".into()));
    let handlers = WT_TYPES.iter().map(|&(prog, app, tool, _, exts)| (prog, app, wt && enabled.has_id(tool), exts)).chain([(PV_PROG, PV_APP, pv, &PV_EXTS[..])]);
    for (prog, app, is_installed, exts) in handlers {
        let ours = exts.iter().filter(|e| is_ours(prog, choice(e).as_deref())).count();
        let status = status_text(is_installed, ours, exts.len());
        let group = match app { PV_APP => "Photos", "WinRust Player" => "Music", _ => "Text files" };
        rows.push(Row::Item(app_label(app), status, Cmd::FileTypes(group)));
    }
    rows.push(Row::Header("Windows tools".into()));
    for exe in WT_REPLACES {
        let done = redirected(debugger(exe).as_deref());
        let status = if !wt { not_installed() } else if done { default_text() } else { other_app() };
        rows.push(Row::State(friendly_name(exe, ""), status, if !wt { Tone::Off } else if done { Tone::Good } else { Tone::Todo }));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_media_type_has_one_row_in_its_section() {
        let rows = type_rows(|_| String::new());
        let mut section = "";
        let mut seen = std::collections::HashSet::new();
        for row in &rows {
            match row {
                Row::Header(title) => section = title,
                Row::Info(key, _) | Row::Cycle(key, _, Op::FileApp(_)) => {
                    let ext = key.strip_prefix('.').unwrap();
                    assert!(seen.insert(ext), "{ext}");
                    if let Some((title, _)) = MEDIA.iter().find(|(_, types)| types.contains(&ext)) {
                        assert_eq!(section, *title);
                    }
                }
                _ => {}
            }
        }
        for ext in WT_TYPES.iter().flat_map(|t| t.4).chain(&PV_EXTS) {
            assert!(seen.contains(ext), "{ext}");
        }
        assert!(seen.contains("pdf"));
    }

    #[test]
    fn app_names_hide_executables_and_distinguish_shared_tools() {
        for exe in WT_REPLACES {
            assert!(!friendly_name(exe, "").contains(".exe"));
        }
        assert_eq!(friendly_name(r"Applications\WINTOOLS.EXE", "mp3"), app_label("WinRust Player"));
        assert_eq!(friendly_name("wintools.exe", "txt"), app_label("WinRust Notepad"));
        assert_eq!(friendly_name("photoview.exe", "jpg"), app_label(PV_APP));
        assert_eq!(friendly_name(r"C:\Apps\Other.EXE", "pdf"), "Other");
        assert_eq!(friendly_name("Pick an app", "m3u8"), "No default");
    }

    #[test]
    fn choice_matches_our_progid_in_any_case() {
        assert!(is_ours("WinRustText", Some("WinRustText")));
        assert!(is_ours("WinRustText", Some("winrusttext")));
        assert!(!is_ours("WinRustText", Some("AppX4ztfk9wxr86nxmzzq47px0nh0e58b8fw")));
        assert!(!is_ours("WinRustText", None));
    }

    #[test]
    fn debugger_counts_as_wintools_only_when_it_names_our_exe() {
        assert!(redirected(Some("\"C:\\Program Files\\wintools\\wintools.exe\"")));
        assert!(redirected(Some("\"C:\\Program Files\\wintools\\WINTOOLS.EXE\"")));
        assert!(!redirected(Some("\"C:\\Program Files\\other\\other.exe\"")));
        assert!(!redirected(None));
    }

    #[test]
    fn status_names_whether_our_app_is_the_default() {
        let partial = status_text(true, 4, 6);
        assert!(partial.contains('4') && partial.contains('6'));
        assert_eq!(status_text(true, 6, 6), default_text());
        assert_eq!(status_text(true, 0, 6), other_app());
        assert_eq!(status_text(false, 6, 6), not_installed()); // a missing tool is never "Default"
        assert_ne!(partial, default_text());
    }
}
