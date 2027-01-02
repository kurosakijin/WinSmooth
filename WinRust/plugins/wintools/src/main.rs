#![windows_subsystem = "windows"]
// wintools <notepad|calc|regedit|events|devices|disks|player|notify> [args]
// Small replacements of the Windows accessories, one exe. Nothing of Windows is replaced or hooked.
mod anim;
mod calc;
mod devices;
mod draw;
mod disks;
mod events;
mod gui;
mod look_order;
mod notepad;
mod notify;
mod player;
mod webview;
mod encoding;
mod record;
mod redirect;
use gui::w as wide;
mod regedit;
mod regperm;
mod regsearch;
mod richedit;
mod theme;

/// Runs the test `name` once more in a process of its own, for what tests on other threads would disturb: true in that process.
#[cfg(test)]
fn alone(name: &str, env: &[(&str, &str)]) -> bool {
    const MARK: &str = "WINTOOLS_TEST_ALONE";
    if std::env::var_os(MARK).is_some() {
        return true;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name])
        .env(MARK, "1")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains(" 1 passed;"), "{:?}\n{text}{}", out.status, String::from_utf8_lossy(&out.stderr));
    false
}

/// Order = icon resource ids 1.. in app.rc.
const TOOLS: [&str; 8] = ["notepad", "calc", "regedit", "events", "devices", "disks", "player", "notify"];

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--record-monitor")) {
        let monitor = std::env::args().nth(2).and_then(|arg| arg.parse().ok()).unwrap_or_default();
        std::process::exit(record::run(monitor, None));
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--record-window")) {
        let mut args = std::env::args().skip(2);
        let Some(hwnd) = args.next().and_then(|v| v.parse::<isize>().ok()) else { std::process::exit(5) };
        let Some(pid) = args.next().and_then(|v| v.parse::<u32>().ok()) else { std::process::exit(5) };
        std::process::exit(record::run(0, Some((hwnd, pid))));
    }
    let mut preview=std::env::args_os().skip(1);
    if preview.next().as_deref()==Some(std::ffi::OsStr::new("--video-thumbnail")) {
        if let Some(path)=preview.next() {player::engine::thumbnail(std::path::Path::new(&path));}
        return;
    }
    winrust_common::style::popups::install();
    let mut args = std::env::args_os().skip(1);
    let tool = args.next().and_then(|a| a.into_string().ok()).unwrap_or_default();
    let rest: Vec<std::ffi::OsString> = args.collect();
    let rest_strings: Vec<String> = rest.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let mut file = rest.first().map(std::path::PathBuf::from);
    // started by Windows in place of one of its own programs (IFEO): the first argument is that program
    let tool = if let Some(program) = redirect::program(&tool) {
        let enabled = winrust_common::wintools::load_beside_exe();
        match redirect::route_with(&program, &rest_strings, enabled) {
            redirect::To::Tool(t, f) => {
                file = f.map(Into::into);
                t.to_string()
            }
            redirect::To::Windows => return redirect::pass_through(&tool),
            redirect::To::Exit => return,
        }
    } else if redirect::is_reg_invocation(&tool, &rest_strings) {
        return redirect::pass_through_reg();
    } else {
        tool
    };
    if let Some(i) = TOOLS.iter().position(|&t| t == tool) {
        gui::ICON.store(i + 1, std::sync::atomic::Ordering::Relaxed);
        // separate taskbar buttons, each with its own icon
        unsafe { windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(gui::w(&format!("WinRust.{tool}")).as_ptr()) };
    }
    theme::load();
    match tool.as_str() {
        "webview" if file.as_deref()==Some(std::path::Path::new("--compatible")) =>
            webview::open(rest.get(1).map(std::path::PathBuf::from),true),
        "webview" => webview::open(file,false),
        "notepad" => notepad::run(file),
        "calc" => calc::run(),
        "regedit" => regedit::run(),
        "events" => events::run(file),
        "devices" => devices::run(),
        "disks" => disks::run(),
        "player" => player::run(file),
        "notify" => notify::run(&rest_strings),
        _ => gui::info(std::ptr::null_mut(), winrust_common::t!("wintools notepad | calc | regedit | events | devices | disks | player | notify <title> <text>", "wintools notepad | calc | regedit | events | devices | disks | player | notify <title> <text>", ar: "wintools notepad | calc | regedit | events | devices | disks | player | notify <title> <text>", tw: "用法：wintools notepad | calc | regedit | events | devices | disks | player | notify <標題> <內容>", uk: "wintools notepad | calc | regedit | events | devices | disks | player | notify <заголовок> <текст>", es: "wintools notepad | calc | regedit | events | devices | disks | player | notify <título> <texto>", de: "wintools notepad | calc | regedit | events | devices | disks | player | notify <title> <text>", pl: "wintools notepad | calc | regedit | events | devices | disks | player | notify <tytuł> <tekst>")),
    }
}
