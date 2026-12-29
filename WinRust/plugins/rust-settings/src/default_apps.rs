//! rust-settings: the Default apps page. Windows lets only the user change a default, so this page reads the current
//! handlers (UserChoiceLatest/UserChoice for each extension, and the Image File Execution Options redirects of wintools)
//! and opens Windows Settings on the app's own page, where one click makes it the default.

use super::*;
use winrust_common::assoc::{PV_APP, PV_EXTS, PV_PROG, WT_REPLACES, WT_TYPES};

/// True when `rel` is a file under Program Files, where the installer puts our tools.
fn installed(rel: &str) -> bool {
    std::path::PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())).join(rel).is_file()
}

/// The ProgId the user picked for a type: UserChoiceLatest on newer Windows 11, else UserChoice.
fn choice(ext: &str) -> Option<String> {
    let base = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}");
    sys::string(HKEY_CURRENT_USER, &format!(r"{base}\UserChoiceLatest"), "ProgId").or_else(|| sys::string(HKEY_CURRENT_USER, &format!(r"{base}\UserChoice"), "ProgId"))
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

/// The display name of a handler; its registered name stays the same in every language.
fn app_label(app: &str) -> String {
    match app {
        "WinRust Notepad" => t!("Блокнот WinSmooth", "WinSmooth Notepad", ar: "مفكرة WinSmooth", ja: "WinSmooth メモ帳", pt: "WinSmooth Bloco de Notas", zh: "WinSmooth 记事本", es: "WinSmooth Bloc de notas", de: "WinSmooth Editor", fr: "WinSmooth Bloc-notes", tr: "WinSmooth Not Defteri", tw: "WinSmooth 記事本", ko: "WinSmooth 메모장", uk: "Блокнот WinSmooth", pl: "Notatnik WinSmooth").into(),
        "WinRust Player" => t!("Плеер WinSmooth", "WinSmooth Player", ar: "مشغّل WinSmooth", ja: "WinSmooth プレーヤー", pt: "WinSmooth Reprodutor de Mídia", zh: "WinSmooth 媒体播放器", es: "WinSmooth Reproductor multimedia", de: "WinSmooth Medienwiedergabe", fr: "WinSmooth Lecteur multimédia", tr: "WinSmooth Medya Oynatıcı", tw: "WinSmooth 媒體播放器", ko: "WinSmooth 미디어 플레이어", uk: "Плеєр WinSmooth", pl: "Odtwarzacz WinSmooth").into(),
        "WinRust Photo Viewer" => t!("Просмотр фотографий WinSmooth", "WinSmooth Photo Viewer", ar: "عارض صور WinSmooth", ja: "WinSmooth フォト ビューアー", pt: "WinSmooth Visualizador de Fotos", zh: "WinSmooth 照片查看器", es: "WinSmooth Visor de fotos", de: "WinSmooth Fotoanzeige", fr: "WinSmooth Visionneuse de photos", tr: "WinSmooth Fotoğraf Görüntüleyici", tw: "WinSmooth 相片檢視器", ko: "WinSmooth 사진 뷰어", uk: "Перегляд фотографій WinSmooth", pl: "Przeglądarka zdjęć WinSmooth").into(),
        other => other.to_string(),
    }
}

pub(super) unsafe fn open(_hwnd: HWND, app: &str) {
    let uri = winrust_common::settings::default_apps_uri(app);
    std::thread::spawn(move || {
        if !sys::launch_uri(&uri) { note("Windows could not open the default app consent screen.".into()); }
    });
}

pub(super) fn types() -> Vec<Row> {
    use windows_sys::Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW};
    let mut types = vec!["pdf","html","htm","xml","zip","7z","rar","csv","doc","docx","xls","xlsx","pptx","json","md","log","svg"];
    for (_,_,_,_,exts) in WT_TYPES { types.extend_from_slice(exts); }
    types.extend_from_slice(&PV_EXTS);
    types.sort_unstable();
    types.dedup();
    let mut rows = vec![catalog::link("Default apps", "Windows confirmation required to change defaults", DEFAULT_APPS_PAGE)];
    for ext in types {
        let key = format!(".{ext}");
        let mut data = [0u16;512];
        let mut n = data.len() as u32;
        let result = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, wide(&key).as_ptr(), null(), data.as_mut_ptr(), &mut n) };
        let name = if result == 0 && n > 1 && n <= data.len() as u32 {
            String::from_utf16_lossy(&data[..n as usize-1])
        } else { choice(ext).unwrap_or_else(|| "No default".into()) };
        rows.push(Row::Info(key, name));
    }
    rows
}

/// Every handler goes to the group it needs: needing setup first, then not installed, then already done.
pub(super) fn rows() -> Vec<Row> {
    let wt = installed(r"wintools\wintools.exe"); // WinRust Notepad, WinRust Player and the redirects
    let pv = installed(r"photoview\photoview.exe");
    let (mut todo, mut missing, mut good): (Vec<Row>, Vec<Row>, Vec<Row>) = (vec![], vec![], vec![]);
    let item = |label: String, status: String, app: Option<&'static str>, done: bool| match app {
        Some(a) => Row::Item(label, status, Cmd::DefaultApps(a.to_string(), done)),
        None => Row::State(label, status, if done { Tone::Good } else { Tone::Todo }),
    };
    let mut add = |label: String, status: String, is_installed: bool, done: bool, app: Option<&'static str>| {
        if !is_installed {
            missing.push(Row::State(label, status, Tone::Off));
        } else if done {
            good.push(item(label, status, app, true));
        } else {
            todo.push(item(label, status, app, false));
        }
    };
    let handlers = WT_TYPES.iter().map(|&(prog, app, _, _, exts)| (prog, app, wt, exts)).chain([(PV_PROG, PV_APP, pv, &PV_EXTS[..])]);
    for (prog, app, is_installed, exts) in handlers {
        let ours = exts.iter().filter(|e| is_ours(prog, choice(e).as_deref())).count();
        add(app_label(app), status_text(is_installed, ours, exts.len()), is_installed, ours == exts.len(), Some(app));
    }
    for exe in WT_REPLACES {
        let done = redirected(debugger(exe).as_deref());
        let status = if !wt { not_installed() } else if done { default_text() } else { other_app() };
        add(exe.to_string(), status, wt, done, None);
    }
    let mut rows = vec![
        catalog::link("Defaults by file type", "View current file associations", 39),
        Row::Header("Choose an app to change its defaults in Windows Settings".into()),
        Row::Header(t!("В списке приложений выбирайте", "In the app list, choose", ja: "アプリの一覧で選ぶもの", pt: "Na lista de aplicativos, escolha", zh: "在应用列表中选择", es: "En la lista de aplicaciones, elige", de: "In der App-Liste auswählen", fr: "Dans la liste des applications, choisissez", tr: "Uygulama listesinde seçin", tw: "在應用程式清單中選擇", ko: "앱 목록에서 선택", uk: "У списку програм вибирайте", pl: "Na liście aplikacji wybierz").into()),
        Row::Info(app_label("WinRust Notepad"), "wintools.exe".into()),
        Row::Info(app_label("WinRust Player"), "wintools.exe".into()),
        Row::Info(app_label(PV_APP), "photoview.exe".into()),
    ];
    if !todo.is_empty() {
        rows.push(Row::Header(tf!("Требуется настроить: {}", "Needs setup: {}", ar: "يحتاج إلى إعداد: {}", ja: "要設定: {}", pt: "Precisa de configuração: {}", zh: "需要设置：{}", es: "Falta configurar: {}", de: "Einrichtung nötig: {}", fr: "À configurer\u{00a0}: {}", tr: "Ayarlanması gereken: {}", tw: "需要設定：{}", ko: "설정 필요: {}", uk: "Потрібно налаштувати: {}", pl: "Do skonfigurowania: {}", todo.len())));
        rows.extend(todo);
    }
    if !missing.is_empty() {
        rows.push(Row::Header(tf!("Не установлено: {}", "Not installed: {}", ar: "غير مثبت: {}", ja: "未インストール: {}", pt: "Não instalados: {}", zh: "未安装：{}", es: "No instalados: {}", de: "Nicht installiert: {}", fr: "Non installés\u{00a0}: {}", tr: "Yüklenmeyenler: {}", tw: "尚未安裝：{}", ko: "설치되지 않음: {}", uk: "Не встановлено: {}", pl: "Nie zainstalowano: {}", missing.len())));
        rows.extend(missing);
    }
    if !good.is_empty() {
        rows.push(Row::Header(tf!("Уже настроено: {}", "Set up: {}", ar: "الإعداد: {}", ja: "設定済み: {}", pt: "Configurados: {}", zh: "已设置：{}", es: "Configurados: {}", de: "Eingerichtet: {}", fr: "Configurés\u{00a0}: {}", tr: "Ayarlanmış: {}", tw: "已設定：{}", ko: "설정됨: {}", uk: "Уже налаштовано: {}", pl: "Skonfigurowano: {}", good.len())));
        rows.extend(good);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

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
