use super::*;

/// Quotes one argument for Windows `CommandLineToArgvW` (escapes backslashes before quotes and before the closing quote).
pub(super) fn quote_win_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| matches!(c, ' ' | '\t' | '"' | '\n' | '\r')) {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut bs = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => bs += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', bs * 2 + 1));
                out.push('"');
                bs = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', bs));
                out.push(ch);
                bs = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', bs * 2));
    out.push('"');
    out
}

pub(super) fn is_defender_uri(uri: &str) -> bool {
    matches!(uri,"windowsdefender://" | "windowsdefender://account/" | "windowsdefender://network/"
        | "windowsdefender://threatsettings/" | "windowsdefender://history" | "windowsdefender://exclusions/"
        | "windowsdefender://ransomwareprotection/" | "windowsdefender://smartscreenpua/"
        | "windowsdefender://exploitprotection/" | "windowsdefender://smartapp/" | "windowsdefender://coreisolation/"
        | "windowsdefender://perfhealth/" | "windowsdefender://family/" | "windowsdefender://providers/"
        | "windowsdefender://settings/" | "windowsdefender://threat/" | "windowsdefender://device/"
        | "windowsdefender://appbrowser/")
}

/// True when `Win32_DeviceGuard.SecurityServicesRunning` includes service code `2` (HVCI / Memory integrity).
pub(super) fn is_hvci_running_services(services: &[i32]) -> bool {
    services.contains(&2)
}

/// True when the configured Memory integrity registry state differs from the currently running boot state.
pub(super) fn hvci_needs_restart(reg_on: Option<bool>, running_on: Option<bool>) -> bool {
    matches!((reg_on, running_on), (Some(r), Some(run)) if r != run)
}

pub(super) fn is_admin() -> bool {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    unsafe {
        let mut tok: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) == 0 {
            return false;
        }
        let (mut elev, mut len) = (TOKEN_ELEVATION { TokenIsElevated: 0 }, 0u32);
        let ok = GetTokenInformation(tok, TokenElevation, &mut elev as *mut _ as *mut c_void, size_of::<TOKEN_ELEVATION>() as u32, &mut len) != 0;
        CloseHandle(tok);
        ok && elev.TokenIsElevated != 0
    }
}

pub(crate) fn run_admin(args: &[String]) -> Option<bool> {
    let args = args.iter().map(|a| quote_win_arg(a)).collect::<Vec<_>>().join(" ");
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError},
        System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
    };
    let me = std::env::current_exe().ok()?;

    let (verb, exe, params) = (wide("runas"), wide(&me.to_string_lossy()), wide(&args));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    (info.lpVerb, info.lpFile, info.lpParameters) = (verb.as_ptr(), exe.as_ptr(), params.as_ptr());
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            return (GetLastError() != ERROR_CANCELLED).then_some(false);
        }
        if info.hProcess.is_null() {
            return Some(false);
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Some(code == 0)
    }
}

