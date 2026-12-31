//! Smooth taskbar, optional desktop tools and cleanup for older WinRust installations.
use super::lyrics;
use crate::*;

pub(crate) fn bar_dir() -> PathBuf {
    program_files().join("topbar")
}

pub(crate) fn bar_installed() -> bool {
    bar_dir().join("smooth.exe").is_file() || bar_dir().join("topbar.exe").is_file()
}

/// The View Bar Spotify widget lives in the signed-in user's profile, so its settings.ini is writable even though the installer
/// runs elevated. Everything in that profile is done `launch::as_user`. None when nobody is signed in.
pub(crate) fn vbs_exe() -> Option<PathBuf> {
    user_local_appdata().map(|d| d.join(r"WinRust\spotify-widget\view-bar-spotify.exe"))
}

pub(crate) fn user_local_appdata() -> Option<PathBuf> {
    winrust_common::launch::user_profile().map(|p| p.join(r"AppData\Local"))
}

pub(crate) fn user_roaming_appdata() -> Option<PathBuf> {
    winrust_common::launch::user_profile().map(|p| p.join(r"AppData\Roaming"))
}

pub(crate) const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

// topbar.cfg next to topbar.exe (the bar re-reads it every few seconds). Missing file = OneDrive hidden.
pub(crate) fn cfg_path() -> PathBuf {
    bar_dir().join("topbar.cfg")
}

pub(crate) fn od_hidden() -> bool {
    fs::read_to_string(cfg_path()).map_or(true, |c| !c.contains("hide_onedrive=0"))
}

pub(crate) fn set_od_hidden(v: bool) -> Result<(), String> {
    fs::create_dir_all(bar_dir()).and_then(|_| fs::write(cfg_path(), format!("hide_onedrive={}\n", v as u8))).map_err(|e| e.to_string())
}

// Remove only the profile block written by older Topbar installs.
// The profile is the signed-in user's (session.rs), also when UAC was answered with another administrator.
// $o = the profile as it is, $t = without our block, $c = the encoding to write it back with. PowerShell 5.1's Get-Content takes
// UTF-8 without a BOM for ANSI, so the file is read through .NET: UTF-8 or a BOM; anything else byte for byte as Latin-1.
pub(crate) fn ps_strip() -> String {
    format!(r"$ErrorActionPreference='Stop'; {} $c=New-Object Text.UTF8Encoding($true,$true); $o=''; if(Test-Path -LiteralPath $p){{try{{$r=New-Object IO.StreamReader($p,$c,$true); try{{$o=$r.ReadToEnd(); $c=$r.CurrentEncoding}}finally{{$r.Close()}}}}catch{{$c=[Text.Encoding]::GetEncoding(28591); $o=[IO.File]::ReadAllText($p,$c)}}}}; $t=[regex]::Replace($o,'(?s)# >>> topbar >>>.*?# <<< topbar <<<\r?\n?','');", profile_path())
}
pub(crate) const SHELLS: [&str; 2] = ["powershell", "pwsh"];

pub(crate) fn profile_uninstall() -> Result<(), String> {
    // a profile without our block is left as it is; one with nothing but the block is deleted
    shells_run(&format!("{} if($t -ne $o){{if($t.Trim()){{[IO.File]::WriteAllText($p, $t, $c)}}else{{Remove-Item -LiteralPath $p}}}}", ps_strip()))
}

/// Runs `script` in every shell. Only the first (always present) can fail the call: a missing pwsh is not an error.
pub(crate) fn shells_run(script: &str) -> Result<(), String> {
    let r = run(&winrust_common::launch::system_program(SHELLS[0]), &["-NoProfile", "-Command", script]);
    let _ = run(&winrust_common::launch::system_program(SHELLS[1]), &["-NoProfile", "-Command", script]);
    r
}

/// Rusty lyrics: next to the bar. It ends at once until the user switches it on ("Rusty lyrics: on" in the search).
fn lyrics_install(payload: &Path) {
    let exe = bar_dir().join("rusty-lyrics.exe");
    winrust_common::proc::kill_exe(&exe);
    soft("rusty-lyrics", put(&payload.join("rusty-lyrics.exe"), &exe));
    if user_roaming_appdata().is_some_and(|d| winrust_common::launch::as_user(|| lyrics::add(&d.join(r"WinRust\mods"))) == Some(true)) {
        let _ = winrust_common::launch::program(&exe.to_string_lossy());
    }
}

/// View Bar Spotify, its mod file and the `viewbar` command, all in the signed-in user's profile.
fn widget_install(src: &Path) {
    let (Some(exe), Some(la), Some(ra)) = (vbs_exe(), user_local_appdata(), user_roaming_appdata()) else { return };
    winrust_common::proc::kill_exe(&exe);
    let placed = winrust_common::launch::as_user(|| {
        let _ = fs::create_dir_all(exe.parent().unwrap());
        let mods = ra.join(r"WinRust\mods");
        let _ = fs::create_dir_all(&mods);
        let _ = fs::write(mods.join("view-bar-spotify.txt"), include_str!("../../mods/view-bar-spotify.txt"));
        let wa = la.join(r"Microsoft\WindowsApps");
        let _ = fs::create_dir_all(&wa);
        let _ = fs::write(wa.join("viewbar.cmd"), format!("@echo off\r\nrem View Bar Spotify\r\nset \"how=\"\r\nif /i \"%~1\"==\"off\" set \"how=--close\"\r\nstart \"\" \"{}\" %how%\r\n", exe.display()));
        put(src, &exe)
    });
    soft("view-bar-spotify", placed.unwrap_or(Ok(())));
    let _ = winrust_common::launch::program(&exe.to_string_lossy());
}

// Smooth's --quit targets the data folder, which can belong to an independent copy.
pub(super) fn stop_smooth(exe: &Path) -> Result<(), String> {
    stop_bar(exe, true)
}

fn stop_bar(exe: &Path, smooth: bool) -> Result<(), String> {
    if !exe.is_file() { return Ok(()); }
    let path = exe.to_string_lossy();
    let ours = |pid| winrust_common::proc::exe_path(pid).is_some_and(|p| p.eq_ignore_ascii_case(&path));
    unsafe {
        let class = wide(if smooth { "SmoothShellHost" } else { "topbar" });
        let quit = if smooth { RegisterWindowMessageW(wide("SmoothShellCall").as_ptr()) } else { WM_CLOSE };
        let mut h = null_mut();
        loop {
            h = FindWindowExW(null_mut(), h, class.as_ptr(), null());
            if h.is_null() { break; }
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if ours(pid) && quit != 0 {
                PostMessageW(h, quit, if smooth { 2 } else { 0 }, 0);
            }
        }
    }
    // Its guard restores Explorer and then releases the executable.
    for _ in 0..80 {
        if !winrust_common::proc::pids(if smooth { "smooth.exe" } else { "topbar.exe" }).into_iter().any(ours) { return Ok(()); }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(format!("{path}: {}", std::io::Error::from_raw_os_error(32)))
}

pub(crate) fn bar_install() -> Result<(), String> {
    with_payload(&["smooth.exe", "rs-du.exe", "reshell.exe", "oxid-settings.exe", "view-bar-spotify.exe", "rusty-lyrics.exe"], |d| {
        fs::create_dir_all(bar_dir()).map_err(|e| e.to_string())?;
        let legacy = bar_dir().join("topbar.exe");
        let smooth = bar_dir().join("smooth.exe");
        let rsh = bar_dir().join("reshell.exe");
        if crate::task::launches("reshell", &rsh) { let _ = crate::task::delete("reshell"); }
        if super::starts_at_logon("reshell", &rsh, "") { let _ = reg_del_val(RUN_KEY, "reshell"); }
        winrust_common::proc::kill_exe(&rsh);
        stop_bar(&legacy, false)?;
        // Older guards can outlive the supervisor's first restart delay.
        if let Err(e) = stop_smooth(&smooth) {
            if !winrust_common::settings::rust_shell() || !winrust_common::install::smooth_running() { return Err(e); }
            stop_smooth(&smooth)?;
        }
        put(&d.join("smooth.exe"), &smooth)?;
        let link = start_lnk("WinSmooth");
        if !link.exists() { soft("WinSmooth", shortcut(&link, &smooth, "")); }
        winrust_common::proc::kill_exe(&bar_dir().join("oxid-settings.exe"));
        put(&d.join("oxid-settings.exe"), &bar_dir().join("oxid-settings.exe"))?;
        widget_install(&d.join("view-bar-spotify.exe"));
        fs::create_dir_all(tm_dir()).map_err(|e| e.to_string())?;
        put(&d.join("rs-du.exe"), &tm_dir().join("rs-du.exe"))?; // topbar menu "Чистильщик диска"
        put(&d.join("reshell.exe"), &rsh)?;
        if user_task("topbar", &smooth, "--winrust", false, crate::task::When::Logon).is_ok() && crate::task::run("topbar").is_ok() {
            let _ = reg_del_val(RUN_KEY, "topbar");
        } else {
            WARN.lock().unwrap().push(t!("задача Smooth не создана: запуск через Run, без прав администратора", "Smooth task was not created: it starts via Run, without administrator rights", ar: "لم تُنشأ مهمة Smooth: فهي تبدأ عبر Run، دون صلاحيات المسؤول", ja: "Smooth タスクを作成できませんでした: 管理者権限なしで Run 経由で起動します", pt: "a tarefa Smooth não foi criada: ela inicia pelo Run, sem direitos de administrador", zh: "Smooth 计划任务未创建：它将通过 Run 启动，没有管理员权限", es: "no se creó la tarea Smooth: se inicia mediante Run, sin permisos de administrador", de: "Aufgabe Smooth wurde nicht erstellt: Start über Run, ohne Administratorrechte", fr: "la tâche Smooth n’a pas été créée : elle démarre via Run, sans droits d’administrateur", tr: "Smooth görevi oluşturulamadı: yönetici izni olmadan Çalıştır üzerinden başlayacak", tw: "未建立 Smooth 排程工作：它將透過 Run 機碼啟動，且不具系統管理員權限", uk: "завдання Smooth не створено: запуск через Run, без прав адміністратора", pl: "nie utworzono zadania Smooth: uruchamia się przez Run, bez uprawnień administratora").into());
            reg_add_str(RUN_KEY, "topbar", &format!("\"{}\" --winrust", smooth.display()))?;
            if !winrust_common::launch::executable_args(&smooth, &["--winrust"]) {
                return Err(format!("{}: {}", smooth.display(), std::io::Error::last_os_error()));
            }
        }
        super::owned::remove_file(&legacy)?;
        unblock_start();
        game_protocols(&smooth, true);
        lyrics_install(d);
        Ok(())
    })
}

/// The task manager's Speed page can block the Windows Start menu and widgets (boost/shell.rs), but only while the bar stands in
/// for them: without the bar there would be no Start menu at all. Only our own value goes, not another program's debugger.
fn unblock_start() {
    for exe in i18n::shell_block::SHELL_EXES {
        let key = i18n::shell_block::ifeo_key(exe);
        if i18n::reg::get_text(&key, "Debugger").is_some_and(|d| i18n::shell_block::is_noop_debugger(&d)) {
            soft(exe, reg_del_val(&key, "Debugger"));
        }
    }
}

// Some debloat tools leave only the URL Protocol marker behind. Never take over a working association.
fn game_protocols(exe: &Path, install: bool) {
    use winrust_common::reg;
    let packages = r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    if install && reg::subkeys(packages).iter().any(|s| s.starts_with("Microsoft.XboxGamingOverlay_")) { return; }
    for (scheme, action) in [("ms-gamingoverlay", "--game-session"), ("ms-gamebar", "--gaming")] {
        let key = format!(r"HKCU\Software\Classes\{scheme}");
        let open = format!(r"{key}\shell\open\command");
        let cmd = format!("\"{}\" {action}", exe.display());
        if install {
            let choice = format!(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice");
            if !reg::exists(&key, Some("URL Protocol")) || reg::exists(&choice, None)
                || reg::exists(&format!(r"HKLM\Software\Classes\{scheme}"), None)
                || !reg::subkeys(&key).is_empty() || reg::values(&key).len() != 1 { continue; }
            soft(scheme, Journal::open(scheme, Vec::new).and_then(|j| {
                if reg_get(&open, "")?.is_some() { return Ok(()); }
                // The journal supports named values. Record ownership of the absent command before adding it.
                j.set_reg(&open, "WinSmoothOwner", "REG_SZ", &cmd)?;
                reg_add_str(&open, "", &cmd)
            }));
        } else if reg::get_text(&open, "WinSmoothOwner").as_deref() == Some(&cmd) {
            soft(scheme, Journal::open(scheme, Vec::new).and_then(|j| {
                if reg::get_text(&open, "").as_deref() == Some(&cmd) { reg_del_val(&open, "")?; }
                j.give_back()?;
                j.finish_if(true);
                for path in [&open, &format!(r"{key}\shell\open"), &format!(r"{key}\shell")] {
                    if !reg::values(path).is_empty() || !reg::subkeys(path).is_empty() { break; }
                    reg_del_tree(path)?;
                }
                Ok(())
            }));
        }
    }
}

pub(crate) fn bar_uninstall() -> Result<(), String> {
    restore_explorer()?;
    game_protocols(&bar_dir().join("smooth.exe"), false);
    stop_smooth(&bar_dir().join("smooth.exe"))?;
    if let Some(link) = super::tools::tool_link("topbar") { soft("WinSmooth", super::owned::remove_file(&link)); }
    unblock_start();
    let _ = reg_del_val(RUN_KEY, "topbar");
    let _ = crate::task::delete("topbar");
    let _ = reg_del_val(RUN_KEY, "reshell");
    let _ = crate::task::delete("reshell");
    winrust_common::proc::kill_exe(&bar_dir().join("reshell.exe"));
    winrust_common::proc::kill_exe(&bar_dir().join("topbar.exe"));
    winrust_common::calm::wake_all(); // the bar was the one to wake the programs it had slowed
    winrust_common::proc::kill_exe(&bar_dir().join("oxid-settings.exe"));
    winrust_common::proc::kill_exe(&bar_dir().join("rusty-lyrics.exe"));
    if let (Some(exe), Some(la), Some(ra)) = (vbs_exe(), user_local_appdata(), user_roaming_appdata()) {
        winrust_common::proc::kill_exe(&exe);
        winrust_common::launch::as_user(|| {
            lyrics::remove(&ra.join(r"WinRust\mods"));
            let dir = exe.parent().unwrap();
            if super::owned::plain_dir(dir) == Ok(true) {
                let mut files = crate::update::target_files(&exe);
                if !files.is_empty() {
                    files.extend(["settings.ini", "settings.ini.novo", "errors.log"].map(|n| dir.join(n)).into_iter().filter(|p| p.is_file()));
                }
                let _ = super::owned::remove(dir, &files);
            }
            let _ = fs::remove_file(ra.join(r"WinRust\mods\view-bar-spotify.txt"));
            let _ = fs::remove_file(la.join(r"Microsoft\WindowsApps\viewbar.cmd"));
        });
    }
    let _ = profile_uninstall();
    // Claude Code must not keep calling an exe that is about to go. The copy runs as the user (their settings.json).
    let exe = bar_dir().join("topbar.exe");
    if exe.is_file() && winrust_common::launch::executable_args(&exe, &["--claude-hooks", "off"]) {
        std::thread::sleep(std::time::Duration::from_millis(1500)); // shortcut: not awaited, see that it ran if hooks stay behind
    }
    let exe = bar_dir().join("topbar.exe"); // a killed bar cannot restore the taskbar itself
    let r = if exe.is_file() { run(exe.to_str().unwrap(), &["--restore"]) } else { Ok(()) };
    if !rx_dir().join("rust-explorer.exe").is_file() {
        winrust_common::settings::ensure_explorer_shell(); // with rust-explorer still there, rs-shell keeps the session
    }
    if r.is_ok() {
        tool_remove("topbar"); // a failed restore keeps the exe, so the uninstall can be repeated
    }
    cleaner_release(tm_dir().join("rtaskmgr-win32.exe").is_file());
    r
}
