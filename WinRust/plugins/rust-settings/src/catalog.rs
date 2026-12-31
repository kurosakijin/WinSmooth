use super::*;
use preferences::Pref::{self, *};
use windows_sys::Win32::Globalization::*;
use winrust_common::{reg, startup::{self, Scope}};

macro_rules! switch {
    ($label:expr, $pref:expr) => {{
        const P: $crate::preferences::Pref = $pref;
        $crate::Row::Switch($label.into(), || P.enabled(), $crate::Op::Preference(P))
    }};
}

macro_rules! flag {
    ($label:expr, $get:expr, $set:expr) => {
        $crate::catalog::switch!($label, $crate::preferences::Pref::Switch($get, $set))
    };
}
pub(crate) use {flag, switch};

macro_rules! cycle {
    ($label:expr, $pref:expr) => {{
        const P: Pref = $pref;
        Row::Cycle($label.into(), || P.text(), Op::Preference(P))
    }};
}

fn head(title: &str) -> Row { Row::Header(title.into()) }
pub(crate) fn link(title: &str, description: &str, id: usize) -> Row {
    Row::Item(title.into(), description.into(), Cmd::Page(id))
}
pub(crate) fn time_zone() -> Row { cycle!("Time zone", TimeZone) }
pub(crate) fn daylight() -> Row { switch!("Adjust for daylight saving time automatically", Daylight) }
pub(crate) fn duration() -> Row { cycle!("Dismiss notifications after this amount of time", Duration) }

const TOUCH: &str = r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad";
const TYPING: &str = r"Software\Microsoft\TabletTip\1.7";
const GPU: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";
pub(crate) const CONSENT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

pub(crate) fn rows(id: usize) -> Vec<Row> {
    match id {
        24 => vec![
            head("Mouse"),
            cycle!("Primary mouse button", Primary),
            cycle!("Mouse pointer speed", Speed),
            switch!("Enhance pointer precision", Precision),
            cycle!("Double-click time", DoubleClick),
            head("Scrolling"),
            cycle!("Roll the mouse wheel to scroll", Scroll),
            cycle!("Horizontal scrolling", Horizontal),
            cycle!("Scroll target", Routing),
            head("Pointer options"),
            flag!("Hide pointer while typing", SPI_GETMOUSEVANISH, SPI_SETMOUSEVANISH),
            flag!("Show pointer location when I press Ctrl", SPI_GETMOUSESONAR, SPI_SETMOUSESONAR),
            flag!("Move pointer to the default button in a dialog", SPI_GETSNAPTODEFBUTTON, SPI_SETSNAPTODEFBUTTON),
            cycle!("Display pointer trails", Trails),
            flag!("ClickLock", SPI_GETMOUSECLICKLOCK, SPI_SETMOUSECLICKLOCK),
            head("Mouse keys"),
            switch!("Use the numeric keypad to move the pointer", Access(SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS, 1)),
            switch!("Keyboard shortcut for Mouse keys", Access(SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS, 4)),
        ],
        25 => vec![
            head("Sticky, Filter, and Toggle keys"),
            switch!("Sticky keys", Access(SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 1)),
            switch!("Keyboard shortcut for Sticky keys", Access(SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 4)),
            switch!("Filter keys", Access(SPI_GETFILTERKEYS, SPI_SETFILTERKEYS, 1)),
            switch!("Keyboard shortcut for Filter keys", Access(SPI_GETFILTERKEYS, SPI_SETFILTERKEYS, 4)),
            switch!("Toggle keys", Access(SPI_GETTOGGLEKEYS, SPI_SETTOGGLEKEYS, 1)),
            switch!("Keyboard shortcut for Toggle keys", Access(SPI_GETTOGGLEKEYS, SPI_SETTOGGLEKEYS, 4)),
            head("Keyboard preferences"),
            flag!("Underline access keys", SPI_GETKEYBOARDCUES, SPI_SETKEYBOARDCUES),
            flag!("Show extra keyboard help in apps", SPI_GETKEYBOARDPREF, SPI_SETKEYBOARDPREF),
            cycle!("Repeat delay", Delay),
            cycle!("Repeat rate", Repeat),
            link("Typing", "Text suggestions and spelling", 30),
            link("Keyboard shortcuts", "WinSmooth shortcuts", SHORTCUTS_PAGE),
        ],
        26 => {
            let mut out = vec![
                head("Printer preferences"),
                cycle!("Default printer", Printer),
                toggle_row("Let Windows manage my default printer", r"Software\Microsoft\Windows NT\CurrentVersion\Windows", "LegacyDefaultPrinterMode", 0, 0),
                head("Installed printers"),
            ];
            for printer in preferences::printers() {
                out.push(Row::Item(printer.clone(), "Preferences".into(), Cmd::Printer(printer)));
            }
            if out.len() == 4 { out.push(Row::Info("No printers found".into(), "".into())); }
            out
        }
        27 => vec![
            head("Visual effects"),
            toggle_row("Always show scrollbars", r"Control Panel\Accessibility", "DynamicScrollbars", 0, 1),
            toggle_row("Transparency effects", PERSONALIZE, "EnableTransparency", 1, 1),
            flag!("Animation effects", SPI_GETCLIENTAREAANIMATION, SPI_SETCLIENTAREAANIMATION),
            flag!("Show window contents while dragging", SPI_GETDRAGFULLWINDOWS, SPI_SETDRAGFULLWINDOWS),
            flag!("Animate menus", SPI_GETMENUANIMATION, SPI_SETMENUANIMATION),
            flag!("Fade menus into view", SPI_GETMENUFADE, SPI_SETMENUFADE),
            flag!("Show shadows under windows", SPI_GETDROPSHADOW, SPI_SETDROPSHADOW),
            flag!("Show shadows under mouse pointer", SPI_GETCURSORSHADOW, SPI_SETCURSORSHADOW),
            duration(),
            head("Text cursor"),
            cycle!("Text cursor thickness", Caret),
            link("Fonts", "Font smoothing and installed fonts", 35),
        ],
        28 => vec![
            head("Audio"),
            toggle_row("Mono audio", r"Software\Microsoft\Multimedia\Audio", "AccessibilityMonoMixState", 1, 0),
            flag!("Play a warning beep", SPI_GETBEEP, SPI_SETBEEP),
            flag!("Show captions for sounds in supported apps", SPI_GETSHOWSOUNDS, SPI_SETSHOWSOUNDS),
            link("Sound", "Volume mixer, input and output", 1),
        ],
        29 => vec![
            head("Regional format"),
            cycle!("First day of week", Locale(LOCALE_IFIRSTDAYOFWEEK)),
            cycle!("Short date", Locale(LOCALE_SSHORTDATE)),
            cycle!("Long date", Locale(LOCALE_SLONGDATE)),
            cycle!("Short time", Locale(LOCALE_SSHORTTIME)),
            cycle!("Long time", Locale(LOCALE_STIMEFORMAT)),
            cycle!("Measurement system", Locale(LOCALE_IMEASURE)),
            link("Date & time", "Time zone and daylight saving time", 17),
        ],
        30 => vec![
            head("Typing"),
            toggle_row("Show text suggestions when typing on the physical keyboard", r"Software\Microsoft\Input\Settings", "EnableHwkbTextPrediction", 1, 0),
            toggle_row("Multilingual text suggestions", r"Software\Microsoft\Input\Settings", "MultilingualEnabled", 1, 0),
            toggle_row("Autocorrect misspelled words", TYPING, "EnableAutocorrection", 1, 1),
            toggle_row("Highlight misspelled words", TYPING, "EnableSpellchecking", 1, 1),
            head("Touch keyboard"),
            toggle_row("Play key sounds as I type", TYPING, "EnableKeyAudioFeedback", 1, 1),
            toggle_row("Capitalize the first letter of each sentence", TYPING, "EnableAutoShiftEngage", 1, 1),
            toggle_row("Add a period when I double-tap the Spacebar", TYPING, "EnableDoubleTapSpace", 1, 1),
            link("Keyboard", "Repeat rate, Sticky keys, Filter keys", 25),
        ],
        31 => startup_rows(),
        32 => vec![
            head("Clipboard"),
            Row::Item("WinSmooth clipboard history".into(), "Privacy".into(), Cmd::SmoothPage("--privacy")),
            Row::Item("Win + V".into(), "Shortcuts".into(), Cmd::SmoothPage("--keys")),
            toggle_row("Windows clipboard history", r"Software\Microsoft\Clipboard", "EnableClipboardHistory", 1, 0),
            Row::Item("Clear current clipboard".into(), "Clear".into(), Cmd::ClearClipboard),
            link("Keyboard shortcuts", "Manage WinSmooth shortcuts", SHORTCUTS_PAGE),
        ],
        33 => {
            let saver = sys::string(HKEY_CURRENT_USER, r"Control Panel\Desktop", "SCRNSAVE.EXE").unwrap_or_default();
            let mut rows = vec![head("Screen saver"), Row::Item("Screen saver".into(),
                std::path::Path::new(&saver).file_stem().map_or_else(|| "Choose".into(), |n| n.to_string_lossy().into_owned()), Cmd::Saver)];
            if !saver.is_empty() { rows.push(flag!("Use screen saver", SPI_GETSCREENSAVEACTIVE, SPI_SETSCREENSAVEACTIVE)); }
            rows.push(cycle!("Wait", Timeout));
            rows.push(link("Power", "Screen and sleep settings", 2));
            rows
        }
        34 => vec![
            head("AutoPlay"),
            toggle_row("Use AutoPlay for all media and devices", r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers", "DisableAutoplay", 0, 0),
            head("Removable drives"),
            toggle_row("Open newly connected removable drives in Explorer", r"Software\WinSmooth", "OpenRemovableDrives", 1, 0),
        ],
        35 => {
            let mut out = vec![head("Fonts"), flag!("Smooth edges of screen fonts", SPI_GETFONTSMOOTHING, SPI_SETFONTSMOOTHING)];
            let mut names: Vec<_> = ["HKCU", "HKLM"].into_iter()
                .flat_map(|hive| reg::values(&format!(r"{hive}\Software\Microsoft\Windows NT\CurrentVersion\Fonts")))
                .filter(|(name,_,_)| !name.is_empty()).map(|(name,_,_)| name).collect();
            names.sort_unstable();
            names.dedup();
            out.push(head(&format!("Available fonts ({})", names.len())));
            out.extend(names.into_iter().map(|name| Row::Info(name, String::new())));
            out
        }
        36 => {
            let mut rows = vec![head("WinSmooth"),
                Row::Item("Clipboard and local data".into(), "Privacy".into(), Cmd::SmoothPage("--privacy")),
                head("App permissions for this account")];
            for (title, key) in [("Location","location"),("Camera","webcam"),("Microphone","microphone"),
                ("Notifications","userNotificationListener"),("Account info","userAccountInformation"),
                ("Contacts","contacts"),("Calendar","appointments"),("Email","email"),("Messaging","chat"),
                ("Documents","documentsLibrary"),("Pictures","picturesLibrary"),("Videos","videosLibrary"),
                ("File system","broadFileSystemAccess")] {
                let path = format!(r"{CONSENT}\{key}");
                let access = sys::string(HKEY_CURRENT_USER, &path, "Value").unwrap_or_else(|| "System default".into());
                rows.push(Row::Item(title.into(), access, Cmd::Advanced(advanced::Action::Permission(key))));

            }
            for (title, key) in [("Camera activity","webcam"), ("Microphone activity","microphone"), ("Location activity","location")] {
                let activity = recent_access(key);
                if !activity.is_empty() { rows.push(head(title)); rows.extend(activity); }
            }
            rows
        }
        37 => {
            let mut out = vec![head("Custom settings for applications"),
                Row::Item("Add desktop app".into(), "Browse".into(), Cmd::GraphicsApp)];
            let mut items = reg::values(GPU);
            items.sort_by(|a,b| a.0.cmp(&b.0));
            for (path, ty, bytes) in items {
                if !path.to_lowercase().ends_with(".exe") { continue; }
                let Some(options) = reg::text(ty, &bytes) else { continue; };
                let selected = options.split(';').find_map(|s| s.strip_prefix("GpuPreference="));
                let label = match selected { Some("1") => "Power saving", Some("2") => "High performance", _ => "Let Windows decide" };
                let file = path.rsplit('\\').next().unwrap_or(&path).to_owned();
                out.push(Row::Hint(Box::new(Row::Item(file, label.into(), Cmd::GraphicsPath(path.clone()))), path));
            }
            out
        }
        38 => {
            if sys::dword(HKEY_CURRENT_USER, TOUCH, "AAPThreshold").is_none() &&
                sys::dword(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\PrecisionTouchPad", "Status").unwrap_or(0) == 0 &&
                unsafe { GetSystemMetrics(SM_DIGITIZER) } & 3 == 0 {
                return vec![head("Touchpad"), Row::Info("No precision touchpad settings found".into(), "".into()),link("Mouse","Pointer and scrolling",24)];
            }
            vec![
                head("Taps"),
                toggle_row("Tap with a single finger to single-click", TOUCH, "TapsEnabled", 1, 1),
                toggle_row("Tap with two fingers to right-click", TOUCH, "TwoFingerTapEnabled", 1, 1),
                toggle_row("Tap twice and drag to multi-select", TOUCH, "TapAndDrag", 1, 1),
                toggle_row("Press the lower right corner to right-click", TOUCH, "RightClickZoneEnabled", 1, 1),
                head("Scroll & zoom"),
                toggle_row("Drag two fingers to scroll", TOUCH, "PanEnabled", 1, 1),
                toggle_row("Pinch to zoom", TOUCH, "ZoomEnabled", 1, 1),
            ]
        }
        39 => default_apps::types(),
        40 => {
            let mut rows = vec![link("Windows Update", "Check for updates", WU_PAGE), head("Recent updates")];
            rows.extend(wu::history().into_iter().map(|(title,status)| {
                if status.is_empty() { return Row::Info(title, status); }
                let details = format!("{title}\n\n{status}");
                Row::Item(title, status, Cmd::UpdateDetails(details))
            }));
            rows
        }
        _ => vec![],
    }
}

fn startup_rows() -> Vec<Row> {
    let mut out = vec![];
    if winrust_common::settings::rust_shell() {
        out.push(head("WinSmooth"));
        out.push(Row::Info("Desktop and taskbar".into(), "Windows sign-in shell".into()));
        for feature in startup::ShellFeature::ALL {
            let enabled = feature.enabled();
            let (path, _) = feature.program();
            if !winrust_common::install::suite_root().join(path).is_file() { continue; }
            if !enabled && match feature {
                startup::ShellFeature::NightLight => reg::get_dword(r"HKCU\Software\WinRust\NightLight", "Kelvin").unwrap_or_default() == 0,
                startup::ShellFeature::Wallpaper => !winrust_common::live_wallpaper::Live::load().active(),
                startup::ShellFeature::TaskManager => false,
            } { continue; }
            out.push(Row::Item(feature.label().into(), if enabled { "On" } else { "Off" }.into(), Cmd::ShellStartup(feature, !enabled)));
        }
    }
    for (scope, title) in [(Scope::HkcuRun, "Current user"), (Scope::HkcuStartupFolder, "Startup folder"),
        (Scope::HklmRun,"All users"), (Scope::HklmRun32,"All users (32-bit)"), (Scope::HklmStartupFolder,"Shared startup folder")] {
        let mut names: Vec<String> = if let Some(key) = scope.run_path() {
            startup::parse_run_values(&reg::values(&key)).into_iter().map(|(n,_)|n).collect()
        } else {
            scope.folder_path().and_then(|p|std::fs::read_dir(p).ok()).into_iter().flatten().flatten()
                .filter(|e|e.path().is_file()).map(|e|e.file_name().to_string_lossy().into_owned())
                .filter(|n| !n.eq_ignore_ascii_case("desktop.ini")).collect()
        };
        if names.is_empty() { continue; }
        names.sort_by_key(|n|n.to_lowercase());
        out.push(head(title));
        let disabled = startup::disabled_names(scope);
        for name in names {
            let enabled = !disabled.contains(&name.to_lowercase());
            let is_shell = matches!(name.to_ascii_lowercase().as_str(),"winsmooth"|"smooth"|"winrust"|"rs-shell");
            let state = if enabled { "On" } else { "Off" };
            let label = name.rsplit_once('.').filter(|(_, ext)| matches!(ext.to_ascii_lowercase().as_str(), "lnk" | "exe" | "url"))
                .map_or(name.clone(), |(stem, _)| stem.to_string());
            if is_shell || (scope.is_hklm() && !winrust_common::launch::elevated()) {
                out.push(Row::Info(label, state.into()));
            } else {
                out.push(Row::Item(label, state.into(), Cmd::Startup(scope, name, !enabled)));
            }
        }
    }
    if out.is_empty() { out.push(head("No startup apps found")); }
    out
}

pub(crate) fn shell_startup_change(feature: startup::ShellFeature, on: bool) {
    note(if feature.set(on) && feature.enabled() == on { "Startup preference saved." } else { "Could not save startup preference." }.into());
    ping();
}

pub(crate) fn startup_change(scope: Scope, name: String, on: bool) {
    if startup::is_approved(scope, &name) == on { ping(); return; }
    if startup::set_approved(scope, &name, on).is_ok() && startup::is_approved(scope, &name) == on {
        note("Startup preference saved.".into());
    } else { note("Windows did not save the startup preference.".into()); }
}

pub(crate) fn clear_clipboard(hwnd: HWND) {
    use windows_sys::Win32::System::DataExchange::{OpenClipboard, CloseClipboard, EmptyClipboard};
    unsafe {
        if MessageBoxW(hwnd, wide("Clear the current clipboard? Saved history will be kept.").as_ptr(),
            wide("Clipboard").as_ptr(), MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) != IDYES { return; }
        if OpenClipboard(hwnd) == 0 { note("The clipboard is busy.".into()); return; }
        let cleared = EmptyClipboard() != 0;
        CloseClipboard();
        note(if cleared { "Clipboard cleared." } else { "Could not clear the clipboard." }.into());
    }
}

fn menu(hwnd: HWND, choices: &[&str]) -> Option<usize> {
    unsafe {
        let h = CreatePopupMenu();
        if h.is_null() { return None; }
        for (i, title) in choices.iter().enumerate() {
            AppendMenuW(h, MF_STRING, i+1, wide(title).as_ptr());
        }
        let mut at = POINT::default();
        GetCursorPos(&mut at);
        let selected = winrust_common::style::commands::track(h as _, TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, hwnd as _);
        DestroyMenu(h);
        (selected as usize).checked_sub(1).filter(|&i| i < choices.len())
    }
}

pub(crate) fn saver(hwnd: HWND) {
    let choices = ["Bubbles", "Mystify", "Ribbons", "scrnsave", "ssText3d", "PhotoScreensaver"];
    let files: Vec<_> = choices.iter().filter_map(|name| {
        let path = std::path::PathBuf::from(winrust_common::launch::system_program(&format!("{name}.scr")));
        path.is_file().then_some((*name, path))
    }).collect();
    if files.is_empty() { note("No built-in screen savers found.".into()); return; }
    let Some(i) = menu(hwnd, &files.iter().map(|(name,_)|*name).collect::<Vec<_>>()) else { return; };
    let path = files[i].1.to_string_lossy();
    if sys::set_hkcu_string(r"Control Panel\Desktop", "SCRNSAVE.EXE", &path)
        && sys::string(HKEY_CURRENT_USER, r"Control Panel\Desktop", "SCRNSAVE.EXE").as_deref() == Some(&*path) {
        ping();
    } else { note("The screen saver could not be saved.".into()); }
}

pub(crate) fn graphics_pick(hwnd: HWND) {
    if let Some(path) = sys::pick_file(hwnd, "Desktop applications\0*.exe") {
        if path.to_lowercase().ends_with(".exe") && std::path::Path::new(&path).is_file() { graphics_set(hwnd, path); }
    }
}

fn gpu_value(previous: &str, choice: usize) -> String {
    let mut result = String::new();
    for setting in previous.split(';').filter(|s|!s.is_empty() && !s.starts_with("GpuPreference=")) {
        result.push_str(setting);
        result.push(';');
    }
    if choice != 0 { result.push_str(&format!("GpuPreference={choice};")); }
    result
}

pub(crate) fn graphics_set(hwnd: HWND, path: String) {
    let Some(i) = menu(hwnd, &["Let Windows decide", "Power saving", "High performance"]) else { return; };
    let previous = reg::get_text(GPU, &path).unwrap_or_default();
    let next = gpu_value(&previous, i);
    let ok = if next.is_empty() {
        previous.is_empty() || reg::delete_existing_value(GPU, &path).is_ok() && !reg::exists(GPU, Some(&path))
    } else {
        reg::set_text(GPU, &path, &next) && reg::get_text(GPU, &path).as_ref() == Some(&next)
    };
    note(if ok { "Restart the selected app to apply its graphics preference." } else { "Windows did not save the graphics preference." }.into());
}

pub(crate) fn printer_settings(hwnd: HWND, name: String) {
    #[link(name="winspool")]
    unsafe extern "system" {
        fn OpenPrinterW(name: *const u16, handle: *mut HANDLE, defaults: *const std::ffi::c_void) -> i32;
        fn ClosePrinter(handle: HANDLE) -> i32;
        fn PrinterProperties(hwnd: HWND, handle: HANDLE) -> i32;
    }
    unsafe {
        let mut handle = null_mut();
        if OpenPrinterW(wide(&name).as_ptr(), &mut handle, null()) == 0 {
            note("Could not open the printer.".into());
            return;
        }
        let success = PrinterProperties(hwnd, handle) != 0;
        ClosePrinter(handle);
        if !success { note("Printer properties unavailable.".into()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_new_settings_route_reaches_its_own_rows() {
        let pages = pages_for(|i| i >= 24);
        for i in 24..PAGE_KEYS.len() {
            assert!(!pages[i].rows.is_empty(), "{}", pages[i].title);
            for alias in PAGE_KEYS[i] {
                assert_eq!(page_for(&format!("MS-SETTINGS:{alias}?test=1")), i, "{alias}");
            }
            for row in &pages[i].rows {
                if let Row::Item(_, _, Cmd::Page(target)) = row { assert!(*target < pages.len()); }
            }
        }
    }

    #[test]
    fn gpu_preference_preserves_other_directx_options() {
        let custom = "SwapEffectUpgradeEnable=1;GpuPreference=1;AutoHDREnable=0;";
        assert_eq!(gpu_value(custom, 0), "SwapEffectUpgradeEnable=1;AutoHDREnable=0;");
        assert_eq!(gpu_value(custom, 2), "SwapEffectUpgradeEnable=1;AutoHDREnable=0;GpuPreference=2;");
        assert_eq!(gpu_value("", 0), "");
    }

    #[test]
    fn device_and_format_pickers_read_the_current_session_without_writing() {
        for pref in [Speed, DoubleClick, Primary, Repeat, Delay, Caret, Duration, Locale(LOCALE_IFIRSTDAYOFWEEK),
            Locale(LOCALE_SSHORTDATE), TimeZone] {
            assert_ne!(pref.text(), "Unavailable", "{pref:?}");
            assert!(pref.choices().is_some_and(|(items,current)| !items.is_empty() &&
                current.is_none_or(|i| i < items.len())));
        }
        for pref in [Precision, Access(SPI_GETSTICKYKEYS,SPI_SETSTICKYKEYS,1),
            Access(SPI_GETMOUSEKEYS,SPI_SETMOUSEKEYS,1), Switch(SPI_GETWINARRANGING,SPI_SETWINARRANGING)] {
            assert!(pref.enabled().is_some(), "{pref:?}");
        }
    }
}

pub(crate) fn recent_access(capability: &str) -> Vec<Row> {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    let path = format!(r"HKCU\{CONSENT}\{capability}");
    let mut apps = Vec::new();
    for name in reg::subkeys(&path) {
        if name == "NonPackaged" {
            for file in reg::subkeys(&format!(r"{path}\NonPackaged")) {
                let label = file.rsplit('#').next().unwrap_or("").to_string();
                apps.push((label,format!(r"{path}\NonPackaged\{file}")));
            }
        } else {
            let label = name.split('_').next().unwrap_or("").to_string();
            apps.push((label,format!(r"{path}\{name}")));
        }
    }
    let mut recent = Vec::new();
    for (name, key) in apps {
        let start = reg::values(&key).into_iter().find_map(|(value,ty,data)| {
            if value != "LastUsedTimeStart" || ty != windows_sys::Win32::System::Registry::REG_QWORD { return None; }
            Some(u64::from_le_bytes(data.try_into().ok()?))
        });
        let Some(start) = start.filter(|&t| t > 0) else { continue; };
        let ft = FILETIME { dwLowDateTime: start as u32, dwHighDateTime: (start >> 32) as u32 };
        let (mut utc, mut local) = (SYSTEMTIME::default(),SYSTEMTIME::default());
        unsafe {
            if FileTimeToSystemTime(&ft,&mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None,&utc,&mut local).is_err() { continue; }
        }
        let last = format!("{:04}-{:02}-{:02}   {:02}:{:02}",local.wYear,local.wMonth,local.wDay,local.wHour,local.wMinute);
        recent.push((start,Row::Info(name,last)));
    }
    recent.sort_by_key(|r|std::cmp::Reverse(r.0));
    recent.into_iter().take(12).map(|(_,row)|row).collect()
}
