//! Installed apps, their icons, and what is pinned to the Windows taskbar.
use crate::image::{self, Pixels};
use crate::util::{reg_bytes, reg_keys, reg_text, reg_u32, take};
use crate::Post;
use smooth_core::removal::{self, Entries, Entry, Remove};
use smooth_core::tasks::Shortcut;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME};
use windows::Win32::Storage::Packaging::Appx::{GetStagedPackageOrigin, PackageOrigin, PackageOrigin_Inbox};
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_NAME};
use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects, INFINITE};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    /// The name Windows knows it by, valid under `shell:AppsFolder`; a `steam:` link for games.
    pub id: String,
    pub name: String,
    /// The program behind the shortcut, if there is one.
    pub target: String,
    pub tool: String,
    /// The folder of a package or a game.
    pub place: String,
    pub remove: Remove,
}

fn prop(i: &IShellItem2, k: &PROPERTYKEY) -> String {
    unsafe { i.GetString(k).map(take).unwrap_or_default() }
}

/// Known to Windows by these names, but not to the bindings.
const fn package(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid }
}
const PACKAGE_PLACE: PROPERTYKEY = package(15);
const PACKAGE_NAME: PROPERTYKEY = package(21);

/// Shortcuts that hand something to a common program, such as a prepared command prompt, must
/// not claim every window of that program. The flag says whether the shortcut has arguments.
fn own_targets(v: Vec<(App, bool)>) -> Vec<App> {
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    let plain: std::collections::HashSet<String> = v.iter().filter(|a| !a.1).map(|a| a.0.target.to_lowercase()).collect();
    v.into_iter()
        .map(|(mut a, args)| {
            let t = a.target.to_lowercase();
            if is_winsmooth_explorer(&t) {
                a.name = "Explorer".into();
            }
            if args && (t.starts_with(&windows) || plain.contains(&t)) {
                a.target.clear();
            }
            a
        })
        .collect()
}

fn is_winsmooth_explorer(lower: &str) -> bool {
    lower.ends_with(r"\rust-explorer\rust-explorer.exe") || lower.ends_with(r"\winrust-files\rs-files.exe")
}

/// Everything in the Start menu's app list.
pub fn installed() -> Vec<App> {
    let read = || -> Result<Vec<(App, bool)>> {
        unsafe {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut out = vec![];
            loop {
                let mut one = [None];
                let mut n = 0;
                if list.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(i) = one[0].take() else { break };
                let Ok(id) = i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else { continue };
                let Ok(name) = i.GetDisplayName(SIGDN_NORMALDISPLAY) else { continue };
                let i = i.cast::<IShellItem2>().ok();
                let get = |k| i.as_ref().map(|i| prop(i, k)).unwrap_or_default();
                let mut a = App { id: take(id), name: take(name), target: get(&PKEY_Link_TargetParsingPath), ..Default::default() };
                if missing_program(&a.target) { continue; }
                if a.id.contains('!') {
                    a.place = get(&PACKAGE_PLACE);
                    if !a.place.is_empty() && matches!(PathBuf::from(&a.place).try_exists(), Ok(false)) { continue; }
                    a.remove = removable(get(&PACKAGE_NAME));
                }
                out.push((a, !get(&PKEY_Link_Arguments).is_empty()));
            }
            Ok(out)
        }
    };
    let mut v = own_targets(read().unwrap_or_default());
    // Manuals and web links next to programs only get in the way.
    v.retain(|a| {
        let t = a.target.to_lowercase();
        !(t.starts_with("http") || a.id.starts_with("http") || [".url", ".chm", ".txt", ".pdf", ".html", ".htm", ".rtf"].iter().any(|e| t.ends_with(e)))
    });
    let entries = Entries::new(entries());
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase() + "\\";
    for a in v.iter_mut().filter(|a| !a.id.contains('!')) {
        // What only starts a part of Windows can still have been installed.
        let own = a.target.get(1..3) == Some(":\\") && !a.target.to_lowercase().starts_with(&windows);
        a.remove = match (a.id.strip_prefix(STEAM), entries.find(&a.name, if own { &a.target } else { "" })) {
            (Some(n), _) => Remove::Steam(n.into()),
            (_, Some(e)) => Remove::Entry(e.clone()),
            _ if own => Remove::List,
            _ => Remove::No,
        };
    }
    v
}
fn removable(full: String) -> Remove {
    // Windows says no to these, although they come from the Store.
    let needed = ["Microsoft.SecHealthUI_", "Microsoft.DesktopAppInstaller_"].iter().any(|n| full.starts_with(n));
    let mut from = PackageOrigin::default();
    let known = !full.is_empty() && unsafe { GetStagedPackageOrigin(&HSTRING::from(&full), &mut from) }.is_ok();
    if known && !needed && from != PackageOrigin_Inbox {
        Remove::Package(full)
    } else {
        Remove::No
    }
}

const LISTS: [(HKEY, &str); 3] = [
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
];
/// What "Installed apps" in the settings of Windows lists, except packages.
fn entries() -> Vec<Entry> {
    let mut out = vec![];
    for (n, (root, list)) in LISTS.into_iter().enumerate() {
        for k in reg_keys(root, list) {
            let at = format!("{list}\\{k}");
            let text = |v| reg_text(root, &at, v).unwrap_or_default();
            let on = |v| reg_u32(root, &at, v) == Some(1);
            let name = text("DisplayName");
            if name.is_empty() || on("SystemComponent") || on("NoRemove") || !text("ParentKeyName").is_empty() {
                continue;
            }
            let mut command = removal::msi(&text("UninstallString"));
            if command.is_empty() && on("WindowsInstaller") {
                command = format!("MsiExec.exe /X{k}");
            }
            if !command.is_empty() {
                out.push(Entry { key: format!("{n}{k}"), name, place: text("InstallLocation"), icon: text("DisplayIcon"), command });
            }
        }
    }
    out
}
/// Whether an entry is still in the list.
pub fn listed(e: &Entry) -> bool {
    let list = e.key.get(..1).and_then(|n| LISTS.get(n.parse::<usize>().ok()?));
    list.is_some_and(|(root, list)| reg_text(*root, &format!("{list}\\{}", &e.key[1..]), "DisplayName").is_some())
}

/// Start whatever removes an app. `Ok(false)`: somebody has thought better of it.
/// A package is gone when this returns; everything else asks its own questions and takes its time.
pub fn uninstall(r: &Remove) -> std::result::Result<bool, String> {
    let (program, args) = match r {
        Remove::No | Remove::List => return Ok(false),
        Remove::Package(full) => {
            use windows::Management::Deployment::PackageManager;
            let gone = PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(full))).and_then(|o| o.join());
            let error = gone.and_then(|d| Ok((d.ExtendedErrorCode()?, d.ErrorText()?))).map_err(|e| e.message())?;
            return if error.0.is_ok() { Ok(true) } else { Err(Error::from(error.0).message()) };
        }
        Remove::Steam(n) => (format!("steam://uninstall/{n}"), String::new()),
        Remove::Entry(e) => removal::split(&e.command, |p| Path::new(p).is_file()),
    };
    if crate::util::run(&program, &args, false) {
        return Ok(true);
    }
    let e = Error::from_thread();
    if e.code() == ERROR_CANCELLED.to_hresult() {
        Ok(false)
    } else {
        Err(e.message())
    }
}

const STEAM: &str = "steam://rungameid/";
fn steam_libs() -> Vec<PathBuf> {
    use smooth_core::feeds::vdf;
    let Some(root) = reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") else { return vec![] };
    let mut libs = vec![PathBuf::from(&root)];
    if let Ok(t) = std::fs::read_to_string(PathBuf::from(&root).join("steamapps/libraryfolders.vdf")) {
        libs.extend(vdf(&t, "path").into_iter().map(|p| PathBuf::from(p.replace("\\\\", "\\"))));
    }
    let mut seen = std::collections::HashSet::new();
    libs.retain(|p| seen.insert(p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()));
    libs
}
/// Installed Steam games.
pub fn steam() -> Vec<App> {
    use smooth_core::feeds::vdf;
    let mut out: Vec<App> = vec![];
    for l in steam_libs() {
        for f in std::fs::read_dir(l.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(f.path()) else { continue };
            if let (Some(id), Some(name)) = (vdf(&t, "appid").first(), vdf(&t, "name").first()) {
                let place = vdf(&t, "installdir").first().map(|d| l.join("steamapps/common").join(d).to_string_lossy().replace('/', "\\")).unwrap_or_default();
                let remove = Remove::Steam(id.to_string());
                let id = format!("{STEAM}{id}");
                if !name.starts_with("Steamworks") && !out.iter().any(|a| a.id == id) {
                    out.push(App { id, name: name.to_string(), place, remove, ..Default::default() });
                }
            }
        }
    }
    out
}

fn item(id: &str) -> Result<IShellItem> {
    unsafe {
        let direct = id.contains(":\\") || id.starts_with("\\\\") || id.starts_with("::");
        let p = if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") };
        SHCreateItemFromParsingName(&HSTRING::from(p), None)
    }
}

/// The program behind a shortcut, and the arguments it is started with.
fn behind(id: &str) -> (String, String) {
    let Some(i) = item(id).ok().and_then(|i| i.cast::<IShellItem2>().ok()) else { return Default::default() };
    // Windows fills in `%windir%` and the like for a shortcut, but not for a program.
    let mut args = vec![0u16; 32_768];
    unsafe { ExpandEnvironmentStringsW(&HSTRING::from(prop(&i, &PKEY_Link_Arguments)), Some(&mut args)) };
    (prop(&i, &PKEY_Link_TargetParsingPath), crate::util::text(&args))
}

/// The icon of an app id or of any file. `px` is the wanted size in pixels.
pub fn icon(id: &str, px: i32) -> Option<Pixels> {
    if id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) && crate::util::rust_shell() {
        if let Some(path) = winrust_common::file_manager() {
            if let Some(pic) = icon(&path.to_string_lossy(), px) { return Some(pic); }
        }
    }
    if let Some(icon) = crate::viewers::icon(id, px) { return Some(icon); }
    if let Some(app) = id.strip_prefix(STEAM) {
        return steam_icon(app, px);
    }
    unsafe {
        let it = item(id).ok()?;
        if let Some(p) = drawn(&it, px) {
            return Some(image::trim(p));
        }
        let f: IShellItemImageFactory = it.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY).ok()?;
        let p = image::from_hbitmap(b);
        let _ = DeleteObject(b.into());
        p.map(image::trim)
    }
}
/// Is there an icon in this program? Some only give one to their windows.
pub fn has_icon(exe: &str) -> bool {
    unsafe { ExtractIconExW(&HSTRING::from(exe), -1, None, None, 0) > 0 }
}
/// The icon straight from the file it is in. The usual way leaves every icon it has touched in a
/// list of the shell's, at 256×256 and for as long as the process lives: 48 MB for all apps here.
fn drawn(it: &IShellItem, px: i32) -> Option<Pixels> {
    unsafe {
        let x: IExtractIconW = it.BindToHandler(None, &BHID_SFUIObject).ok()?;
        let (mut path, mut index, mut flags) = ([0u16; 1024], 0, 0);
        x.GetIconLocation(GIL_FORSHELL, &mut path, &mut index, &mut flags).ok()?;
        let mut h = HICON::default();
        if flags & GIL_NOTFILENAME == 0 {
            SHDefExtractIconW(PCWSTR(path.as_ptr()), index, 0, Some(&mut h), None, px as u32).ok().ok()?;
        } else {
            x.Extract(PCWSTR(path.as_ptr()), index as u32, Some(&mut h), None, px as u32).ok()?;
        }
        let p = image::from_hicon(h);
        let _ = DestroyIcon(h);
        p
    }
}
/// A small preview of a file: the picture itself, a page, a video frame, or else its icon.
pub fn preview(path: &str, px: i32) -> Option<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = item(path).ok()?.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_RESIZETOFIT).ok()?;
        let p = image::from_hbitmap(b);
        let _ = DeleteObject(b.into());
        p
    }
}
/// Open a file the way "Open with" does, in the program whose name has `part` in it. Newer versions of the Snipping
/// Tool take files in no other way.
fn open_with(path: &str, part: &str) -> bool {
    let (path, part) = (path.to_string(), part.to_string());
    // The handlers refuse to work on a thread that shares its objects with others.
    let own = std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let done = invoke(&path, &part).is_ok();
        if done {
            // Leaving at once would take the request along.
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        CoUninitialize();
        done
    });
    own.join().unwrap_or(false)
}
fn invoke(path: &str, part: &str) -> Result<()> {
    unsafe {
        let ext = path.rfind('.').map(|i| &path[i..]).unwrap_or_default();
        let all: IEnumAssocHandlers = SHAssocEnumHandlers(&HSTRING::from(ext), ASSOC_FILTER_NONE)?;
        loop {
            let (mut one, mut n) = ([None], 0);
            if all.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                return Err(E_FAIL.into());
            }
            let Some(h) = one[0].take() else { continue };
            if h.GetName().map(take).is_ok_and(|name| name.to_lowercase().contains(part)) {
                let data: IDataObject = item(path)?.BindToHandler(None, &BHID_DataObject)?;
                return h.Invoke(&data);
            }
        }
    }
}
/// Open a picture where it can be drawn on: in the Snipping Tool, or in whatever edits pictures here.
pub fn draw_on(path: &str) -> bool {
    unsafe {
        let snip = || -> Result<u32> {
            let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
            let one: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item(path)?)?;
            m.ActivateForFile(w!("Microsoft.ScreenSketch_8wekyb3d8bbwe!App"), &one, w!("open"))
        };
        // `ActivateForFile` comes second: with some versions it reports success and nothing opens.
        open_with(path, "screensketch") || snip().is_ok() || crate::util::edit(path)
    }
}
/// What a program that sends notifications calls itself; empty if nobody knows.
pub fn sender_name(id: &str) -> String {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    let own = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "DisplayName"));
    own.filter(|n| !n.is_empty() && !n.starts_with("ms-resource:") && !n.starts_with('@')).or_else(|| unsafe { item(id).ok()?.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(take) }).unwrap_or_default()
}
/// The picture a program registered for its notifications, when it is no app Windows knows.
pub fn sender_icon(id: &str) -> Option<Pixels> {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    let path = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "IconUri"))?;
    image::load(&path, 128).ok()
}
fn steam_icon(app: &str, px: i32) -> Option<Pixels> {
    let root = PathBuf::from(reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?);
    let dir = root.join("appcache/librarycache").join(app);
    // Newer Steam keeps the square icon under a hashed name.
    let hashed = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "jpg") && p.file_stem().is_some_and(|s| s.len() == 40));
    let old = root.join(format!("appcache/librarycache/{app}_icon.jpg"));
    let file = hashed.or(old.exists().then_some(old));
    match file {
        Some(f) => image::load(&f.to_string_lossy(), px as u32).ok(),
        None => icon(&root.join("steam.exe").to_string_lossy().replace('/', "\\"), px),
    }
}

fn explorer_command(id: &str) -> bool {
    id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER)
        || id.eq_ignore_ascii_case(r"shell:AppsFolder\Microsoft.Windows.Explorer")
        || id.eq_ignore_ascii_case("explorer.exe")
        || std::env::var_os("SystemRoot").is_some_and(|root| PathBuf::from(root).join("explorer.exe").to_string_lossy().eq_ignore_ascii_case(id))
}

fn file_manager_args(id: &str) -> Option<String> {
    if explorer_command(id) { return Some(String::new()); }
    if ["shell:RecycleBinFolder", "shell:MyComputerFolder", "shell:HomeFolder", "shell:QuickAccess", "shell:NetworkPlacesFolder"]
        .iter().any(|s| id.eq_ignore_ascii_case(s)) {
        return Some(id.to_string());
    }
    if id.to_ascii_lowercase().ends_with(".lnk") {
        let (target, args) = behind(id);
        if explorer_command(&target) { return Some(args); }
    }
    None
}

const WINDOWS_NOTEPAD: &str = "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App";

pub fn launch(id: &str, admin: bool) -> bool {
    if !admin && id.eq_ignore_ascii_case(WINDOWS_NOTEPAD) {
        unsafe {
            if let Ok(manager) = CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_ALL) {
                if manager.ActivateApplication(w!("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"), w!(""), AO_NONE).is_ok() { return true; }
            }
        }
    }
    if id.starts_with("steam:") {
        return crate::util::open(id);
    }
    if crate::util::rust_shell() {
        if let Some(opened) = crate::viewers::open(id) { return opened; }
        if let Some(args) = file_manager_args(id) { return crate::util::files(&args); }
    }
    let direct = id.contains(":\\");
    if admin && !direct {
        // Only a real program can be started as administrator.
        let (target, args) = behind(id);
        if !target.is_empty() {
            return crate::util::run(&target, &args, true);
        }
        return crate::util::run(&format!("shell:AppsFolder\\{id}"), "", true);
    }
    crate::util::run(&if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") }, "", admin)
}

/// What is pinned to the Windows taskbar, in its order.
pub fn taskbar_pins() -> Vec<Shortcut> {
    let blob = reg_bytes(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband", "Favorites").unwrap_or_default();
    let mut out: Vec<Shortcut> = vec![];
    let mut at = 0;
    // Records of: one byte, a length, an item id list. 0xFF ends them.
    while at + 5 <= blob.len() && blob[at] != 0xFF {
        let n = u32::from_le_bytes(blob[at + 1..at + 5].try_into().unwrap()) as usize;
        let Some(list) = blob.get(at + 5..at + 5 + n) else { break };
        if let Some(p) = pin(list) {
            if !out.iter().any(|o| o.id == p.id) {
                out.push(p);
            }
        }
        at += 5 + n;
    }
    out
}
fn pin(list: &[u8]) -> Option<Shortcut> {
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    // Check the chain of lengths before letting the shell walk it.
    let mut at = 0;
    loop {
        let n = u16::from_le_bytes(list.get(at..at + 2)?.try_into().ok()?) as usize;
        if n == 0 {
            break;
        }
        if n < 2 {
            return None;
        }
        at += n;
    }
    unsafe {
        let i: IShellItem2 = SHCreateItemFromIDList(list.as_ptr() as *const ITEMIDLIST).ok()?;
        let target = prop(&i, &PKEY_Link_TargetParsingPath);
        let mut id = prop(&i, &PKEY_AppUserModel_ID);
        if id.is_empty() {
            id = target.clone();
        }
        let file = i.GetDisplayName(SIGDN_FILESYSPATH).map(take).unwrap_or_default();
        if id.is_empty() {
            id = file.clone();
        }
        let plain = prop(&i, &PKEY_Link_Arguments).is_empty();
        (!id.is_empty()).then_some(Shortcut { id, program: if plain { target } else { String::new() }, file })
    }
}

/// Recently used documents, newest first: name and full path.
pub fn recent(max: usize) -> Vec<(String, String)> {
    let Some(dir) = std::env::var_os("APPDATA") else { return vec![] };
    let dir = PathBuf::from(dir).join(r"Microsoft\Windows\Recent");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "lnk"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut out: Vec<(String, String)> = vec![];
    for (_, p) in v.into_iter().take(max * 4) {
        if let Some(t) = link_target(&p.to_string_lossy()) {
            let path = Path::new(&t);
            // Do not wake a sleeping network share just to list it.
            if !t.starts_with("\\\\") && path.is_file() && !out.iter().any(|o| o.1 == t) {
                out.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), t));
            }
        }
        if out.len() == max {
            break;
        }
    }
    out
}
fn link_target(lnk: &str) -> Option<String> {
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(lnk), None).ok()?;
        Some(prop(&i, &PKEY_Link_TargetParsingPath)).filter(|t| !t.is_empty())
    }
}

/// Put a shortcut to a program in a folder.
pub fn write_link(at: &Path, exe: &str, args: &str, about: &str) -> Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?;
        l.SetArguments(&HSTRING::from(args))?;
        l.SetDescription(&HSTRING::from(about))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)
    }
}

enum Source {
    Dir(HANDLE),
    Reg(HKEY, HANDLE),
}
impl Source {
    fn dir(path: &Path, subtree: bool) -> Option<Source> {
        let h = unsafe { FindFirstChangeNotificationW(&HSTRING::from(path.as_os_str()), subtree, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME) }.ok()?;
        (!h.is_invalid()).then_some(Source::Dir(h))
    }
    fn reg(root: HKEY, path: &str) -> Option<Source> {
        unsafe {
            let mut key = HKEY::default();
            RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_NOTIFY | KEY_READ, &mut key).ok().ok()?;
            let Ok(event) = CreateEventW(None, false, false, None) else {
                let _ = RegCloseKey(key);
                return None;
            };
            let s = Source::Reg(key, event);
            s.arm().then_some(s)
        }
    }
    fn handle(&self) -> HANDLE {
        match *self {
            Source::Dir(h) | Source::Reg(_, h) => h,
        }
    }
    fn arm(&self) -> bool {
        unsafe {
            match *self {
                Source::Dir(h) => FindNextChangeNotification(h).is_ok(),
                Source::Reg(key, event) => RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_NAME, Some(event), true).is_ok(),
            }
        }
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        unsafe {
            match *self {
                Source::Dir(h) => {
                    let _ = FindCloseChangeNotification(h);
                }
                Source::Reg(key, event) => {
                    // Cancel any pending notification on the key before closing its event handle.
                    let _ = RegCloseKey(key);
                    let _ = CloseHandle(event);
                }
            }
        }
    }
}

pub fn known_dir(id: &GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(take).filter(|p| !p.is_empty()).map(PathBuf::from) }
}

pub type StartFolders = std::collections::HashMap<String, Vec<App>>;

fn missing_program(path: &str) -> bool {
    let p = std::path::Path::new(path);
    path.as_bytes().get(1..3) == Some(b":\\")
        && p.extension().and_then(|e| e.to_str()).is_some_and(|ext|
            ["exe", "lnk", "cmd", "bat", "msc"].iter().any(|v| ext.eq_ignore_ascii_case(v)))
        && matches!(p.try_exists(), Ok(false))
}

/// Without explorer.exe AppsFolder may never notice shortcut changes.
pub fn sync_programs(apps: &mut Vec<App>, tree: &mut StartFolders) {
    let mut live = Vec::new();
    let shared = |t: &str| t.ends_with(r"\wintools\wintools.exe") || t.ends_with(r"\rust-settings\rust-settings.exe");
    let folders: std::collections::HashSet<_> = tree.keys().cloned().collect();
    for entries in tree.values_mut() {
        entries.retain_mut(|a| {
            if folders.contains(&a.id) { return true; }
            if missing_program(&a.id) { return false; }
            let (target, args) = if a.id.to_ascii_lowercase().ends_with(".lnk") {
                behind(&a.id)
            } else { (a.id.clone(), String::new()) };
            if missing_program(&target) { return false; }
            let t = target.to_ascii_lowercase();
            if shared(&t) {
                a.name = a.name.trim_start_matches("WinRust ").trim_start_matches("WinSmooth ").to_owned();
                if t.ends_with(r"\wintools\wintools.exe") && matches!(args.as_str(), "notepad" | "calc" | "regedit" | "devices" | "disks" | "events" | "player" | "notify") {
                    a.tool = args;
                }
            } else if is_winsmooth_explorer(&t) {
                a.name = "Explorer".into();
                if args.is_empty() { a.target = target; }
            } else if args.is_empty() {
                a.target = target;
            }
            live.push((a.clone(), t));
            true
        });
    }
    let names: std::collections::HashSet<_> = live.iter().map(|(a, _)| a.name.to_lowercase()).collect();
    let tools: std::collections::HashSet<_> = live.iter().filter(|(a, _)| !a.tool.is_empty()).map(|(a, _)| a.name.to_lowercase()).collect();
    apps.retain_mut(|a| {
        if a.id.eq_ignore_ascii_case(WINDOWS_NOTEPAD) {
            a.name = "Windows Notepad".into();
            return true;
        }
        if tools.contains(&a.name.to_lowercase()) { return false; }
        if a.id.contains('!') { return true; }
        if missing_program(&a.target) || missing_program(&a.id) || shared(&a.target.to_ascii_lowercase()) { return false; }
        !a.id.starts_with("Microsoft.AutoGenerated.") || names.contains(&a.name.to_lowercase())
    });
    live.sort_by_cached_key(|(a, _)| a.id.to_lowercase());
    if crate::util::rust_shell() {
        let installed = |path: &str| path.to_ascii_lowercase().ends_with(r"\rust-explorer\rust-explorer.exe");
        let manager = |a: &App| a.id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) || is_winsmooth_explorer(&a.target.to_ascii_lowercase());
        if let Some((main, _)) = live.iter().find(|(a, _)| installed(&a.target)) {
            let mut explorer = main.clone();
            explorer.id = smooth_core::tasks::EXPLORER.into();
            for children in tree.values_mut() {
                children.retain_mut(|a| {
                    if a.id == main.id { *a = explorer.clone(); return true; }
                    !manager(a)
                });
            }
            apps.retain(|a| !manager(a));
            live.retain(|(a, _)| !manager(a));
            apps.push(explorer);
        }
    }
    for (mut entry, target) in live {
        if entry.tool.is_empty() && tools.contains(&entry.name.to_lowercase()) { continue; }
        if let Some(old) = apps.iter_mut().find(|a| a.name.eq_ignore_ascii_case(&entry.name)
            && (a.target.is_empty() || target.is_empty() || a.target.eq_ignore_ascii_case(&target))) {
            if old.id.starts_with("Microsoft.AutoGenerated.") {
                entry.remove = old.remove.clone();
                *old = entry;
            }
        } else {
            apps.push(entry);
        }
    }
}

pub fn start_folders() -> StartFolders {
    let roots: Vec<_> = [&FOLDERID_Programs, &FOLDERID_CommonPrograms].into_iter().filter_map(known_dir).collect();
    let mut tree = StartFolders::new();
    let mut root = program_entries(&roots, &mut tree, 0);
    if !root.is_empty() {
        root.sort_by_cached_key(|a| a.name.to_lowercase());
        tree.insert(String::new(), root);
    }
    tree
}

pub fn add_store_apps(tree: &mut StartFolders, installed: &[App]) {
    let names: std::collections::HashSet<_> = tree.values().flatten().map(|a| a.name.to_lowercase()).collect();
    if let Some(root) = tree.get_mut("") {
        root.extend(installed.iter().filter(|a| a.id.contains('!') && !names.contains(&a.name.to_lowercase())).cloned());
        root.sort_by_cached_key(|a| a.name.to_lowercase());
    }
}

fn program_entries(roots: &[PathBuf], tree: &mut StartFolders, depth: usize) -> Vec<App> {
    use std::os::windows::fs::MetadataExt;
    if depth > 32 { return vec![]; }
    let mut entries = Vec::<(App, Vec<PathBuf>)>::new();
    let mut positions = std::collections::HashMap::new();
    for root in roots {
        let Ok(files) = std::fs::read_dir(root) else { continue };
        for file in files.flatten() {
            let Ok(meta) = file.metadata() else { continue };
            let path = file.path();
            if meta.file_attributes() & 0x02 != 0 { continue; }
            let (name, ext) = if meta.is_dir() {
                if meta.file_attributes() & 0x400 != 0 { continue; }
                (file.file_name().to_string_lossy().into_owned(), String::new())
            } else {
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                if !matches!(ext.as_str(), "lnk" | "url" | "appref-ms" | "exe" | "cmd" | "bat" | "msc") { continue; }
                (crate::util::file_stem(&path.to_string_lossy()), ext)
            };
            let index = *positions.entry((name.to_lowercase(), ext)).or_insert_with(|| {
                entries.push((App { id: path.to_string_lossy().into_owned(), name, ..Default::default() }, Vec::new()));
                entries.len() - 1
            });
            if meta.is_dir() { entries[index].1.push(path); }
        }
    }
    entries.into_iter().filter_map(|(app, dirs)| {
        if dirs.is_empty() { return Some(app); }
        let items = program_entries(&dirs, tree, depth + 1);
        if items.is_empty() { return None; }
        tree.insert(app.id.clone(), items);
        Some(app)
    }).collect()
}

#[cfg(test)]
#[test]
fn merged_programs_keep_nested_folders_and_user_shortcuts() {
    let dir = std::env::temp_dir().join(format!("winsmooth-start-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let roots = [dir.join("User"), dir.join("Common")];
    for root in &roots {
        std::fs::create_dir_all(root.join("Tools")).unwrap();
        std::fs::write(root.join("Tools/Writer.lnk"), []).unwrap();
    }
    std::fs::create_dir(roots[1].join("Tools/More")).unwrap();
    std::fs::write(roots[1].join("Tools/More/Docs.url"), []).unwrap();
    std::fs::write(roots[1].join("desktop.ini"), []).unwrap();
    let mut tree = StartFolders::new();
    let root = program_entries(&roots, &mut tree, 0);
    assert_eq!(root.len(), 1);
    let tools = &tree[&root[0].id];
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0].name, "Writer");
    assert!(Path::new(&tools[0].id).starts_with(&roots[0]));
    assert_eq!(tree[&tools[1].id][0].name, "Docs");
    std::fs::remove_dir_all(dir).unwrap();
}
fn steam_dirs() -> Vec<PathBuf> {
    steam_libs().into_iter().map(|l| l.join("steamapps")).filter(|d| d.is_dir()).take(8).collect()
}

fn wait_loop(mut sources: Vec<Source>, stop: Option<HANDLE>, post: Post<()>) {
    while !sources.is_empty() {
        let mut handles: Vec<HANDLE> = sources.iter().map(Source::handle).collect();
        if let Some(s) = stop {
            handles.push(s);
        }
        let r = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
        if i >= sources.len() {
            break;
        }
        if !sources[i].arm() {
            sources.remove(i);
        }
        post(());
    }
}

/// Reports whenever apps are installed or removed; sleeps in between.
pub fn watch(post: Post<()>) {
    crate::util::thread("apps-watch", move || {
        let mut sources = vec![];
        for id in [&FOLDERID_StartMenu, &FOLDERID_CommonStartMenu] {
            if let Some(dir) = known_dir(id) {
                sources.extend(Source::dir(&dir, true));
            }
        }
        for dir in steam_dirs() {
            sources.extend(Source::dir(&dir, false));
        }
        const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
        for (root, path) in [(HKEY_CURRENT_USER, PACKAGES)].into_iter().chain(LISTS) {
            sources.extend(Source::reg(root, path));
        }
        wait_loop(sources, None, post);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_sync_replaces_stale_shortcuts() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let folder = std::env::temp_dir().join(format!("smooth-programs-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let target = folder.join("probe.exe");
        std::fs::write(&target, []).unwrap();
        let link = folder.join("Brand New.lnk");
        write_link(&link, &target.to_string_lossy(), "--probe", "").unwrap();
        let mut tree = StartFolders::new();
        let list = program_entries(std::slice::from_ref(&folder), &mut tree, 0);
        tree.insert(String::new(), list);
        let mut apps = vec![App { id: "Microsoft.AutoGenerated.old".into(), name: "Gone".into(), ..App::default() }];
        sync_programs(&mut apps, &mut tree);
        assert_eq!(apps.iter().filter(|a| a.name == "Brand New").count(), 1);
        assert!(!apps.iter().any(|a| a.name == "Gone"));
        std::fs::remove_file(target).unwrap();
        let mut apps = vec![];
        sync_programs(&mut apps, &mut tree);
        assert!(apps.is_empty(), "broken link survived removal");
        std::fs::remove_file(link).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }
    #[test]
    #[ignore = "requires the installed WinSmooth applications"]
    fn live_programs_search() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut tree = start_folders();
        let mut apps = installed();
        for app in apps.iter().filter(|a| is_winsmooth_explorer(&a.target.to_ascii_lowercase())) {
            assert_eq!(app.name, "Explorer");
        }
        let packaged = apps.iter().any(|a| a.id.eq_ignore_ascii_case(WINDOWS_NOTEPAD));
        sync_programs(&mut apps, &mut tree);
        if packaged { assert!(apps.iter().any(|a| a.name == "Windows Notepad" && a.id.eq_ignore_ascii_case(WINDOWS_NOTEPAD))); }
        let mut pictures = Vec::new();
        for name in ["Explorer", "Notepad", "Registry Editor", "Calculator", "Device Manager", "Disk Management", "Event Viewer", "Notifications", "WinTube", "WinClean", "Player", "Photo Viewer", "WinRemote"] {
            let hits: Vec<_> = apps.iter().filter(|a| a.name.eq_ignore_ascii_case(name)).collect();
            eprintln!("{name}: {} catalog entries", hits.len());
            assert_eq!(hits.len(), 1);
            if matches!(name, "Notepad" | "Registry Editor" | "Calculator" | "Device Manager" | "Disk Management" | "Event Viewer" | "Notifications") {
                assert!(!hits[0].tool.is_empty() && hits[0].id.ends_with(".lnk"));
            }
            assert!(smooth_core::search::score(&name.to_lowercase(), &hits[0].name).is_some());
            let pixels = icon(&hits[0].id, 40).expect("installed shortcut must have an icon");
            assert!(!pictures.contains(&pixels.bgra), "duplicate icon for {name}");
            pictures.push(pixels.bgra);
        }
        assert!(!apps.iter().any(|a| matches!(a.name.as_str(), "WinRust Player" | "WinRust Notepad")));
    }
    #[test]
    #[ignore = "requires the WinSmooth Registry Editor window"]
    fn registry_editor_has_its_own_task() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut tree = start_folders();
        let mut apps = installed();
        sync_programs(&mut apps, &mut tree);
        let window = crate::wins::Lister::default().list().into_iter().find(|w| w.aumid == "wintools-regedit").expect("Registry Editor");
        let tool = window.aumid.strip_prefix("wintools-").unwrap();
        let entry = apps.iter().find(|a| a.tool == tool).unwrap();
        assert_eq!(entry.name, "Registry Editor");
        assert_ne!(icon(&entry.id, 40).unwrap().bgra, icon("WinSmooth!Music", 40).unwrap().bgra);
    }
    #[test]
    fn original_explorer_pins_open_the_replacement_only_for_known_targets() {
        for id in ["microsoft.windows.explorer", "EXPLORER.EXE", r"shell:AppsFolder\Microsoft.Windows.Explorer"] {
            assert_eq!(file_manager_args(id).as_deref(), Some(""));
        }
        assert_eq!(file_manager_args("shell:RecycleBinFolder").as_deref(), Some("shell:RecycleBinFolder"));
        for id in [r"D:\Apps\Explorer.exe", "Microsoft.Windows.Explorer.Other", "shell:Downloads", "notepad.exe"] {
            assert_eq!(file_manager_args(id), None);
        }
    }
    #[test]
    fn a_shortcut_with_arguments_does_not_own_the_program() {
        let a = |n: &str, t: &str| App { id: n.into(), name: n.into(), target: t.into(), ..Default::default() };
        let cmd = format!("{}\\system32\\cmd.exe", std::env::var("SystemRoot").unwrap());
        let v = own_targets(vec![(a("Build prompt", &cmd), true), (a("Mail", r"C:\B\brave.exe"), true), (a("Brave", r"C:\B\brave.exe"), false), (a("Discord", r"C:\D\Update.exe"), true)]);
        assert_eq!(v.iter().map(|a| a.target.is_empty()).collect::<Vec<_>>(), [true, true, false, false]);
    }
    #[test]
    fn programs_with_and_without_an_icon() {
        assert!(has_icon(&format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap())));
        assert!(!has_icon(&std::env::current_exe().unwrap().to_string_lossy()), "tests are built without one");
    }
    #[test]
    fn dir_watcher_hears_added_and_removed_shortcuts() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        use windows::Win32::System::Threading::SetEvent;
        let dir = std::env::temp_dir().join(format!("smooth-apps-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stop = unsafe { CreateEventW(None, true, false, None) }.unwrap();
        let stop_raw = stop.0 as isize;
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let watch_dir = dir.clone();
        let handle = std::thread::spawn(move || {
            let src = Source::dir(&watch_dir, true).unwrap();
            let _ = ready_tx.send(());
            wait_loop(
                vec![src],
                Some(HANDLE(stop_raw as _)),
                std::sync::Arc::new(move |()| {
                    let _ = tx.send(());
                }),
            );
        });
        ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let file = dir.join("demo.lnk");
        std::fs::write(&file, b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_ok(), "adding a shortcut notifies");
        while rx.try_recv().is_ok() {}
        std::fs::remove_file(&file).unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_ok(), "removing a shortcut notifies");
        unsafe {
            let _ = SetEvent(stop);
        }
        handle.join().unwrap();
        unsafe {
            let _ = CloseHandle(stop);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_shortcut_keeps_its_arguments() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let windows = std::env::var("SystemRoot").unwrap();
        let at = std::env::temp_dir().join(format!("smooth-arguments-{}.lnk", std::process::id()));
        write_link(&at, &format!(r"{windows}\System32\cmd.exe"), r#"/k dir "%SystemRoot%\Fonts""#, "").unwrap();
        let (target, args) = behind(&at.to_string_lossy());
        let _ = std::fs::remove_file(&at);
        assert_eq!(target.to_lowercase(), format!(r"{windows}\System32\cmd.exe").to_lowercase());
        assert_eq!(args, format!(r#"/k dir "{windows}\Fonts""#));
    }
}
