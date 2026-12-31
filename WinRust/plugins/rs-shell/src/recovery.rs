use std::{path::PathBuf, ptr::null_mut, process::Command};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::EnableWindow, Shell::ShellExecuteW, WindowsAndMessaging::*},
};
use winrust_common::{launch, t};
mod view;

pub(crate) fn requested(args: &[String], safe: bool, ours: bool) -> Option<bool> {
    match args {
        [opt] if opt == "--recovery" => Some(false),
        [] if safe => Some(true),
        [opt] if safe && ours && opt == "--overlay" => Some(true),
        _ => None,
    }
}

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }

fn tools() -> [(&'static str, PathBuf, &'static str); 7] {
    let root = winrust_common::install::suite_root();
    [
        (t!("Проводник","Explorer"),root.join(r"rust-explorer\rust-explorer.exe"),"--new-window"),
        (t!("Блокнот","Notepad"),root.join(r"wintools\wintools.exe"),"notepad"),
        (t!("Диспетчер задач","Task Manager"),root.join(r"rtaskmgr\rtaskmgr-win32.exe"),""),
        (t!("Панель управления","Control Panel"),root.join(r"rust-settings\rust-settings.exe"),"--control-panel"),
        (t!("Панель задач","Start taskbar"),root.join(r"topbar\smooth.exe"),"--winrust"),
        (t!("Командная строка","Command Prompt"),PathBuf::from(launch::system32_dir()).join("cmd.exe"),"/d"),
        (t!("Установка WinSmooth","WinSmooth setup"),root.join(r"WinRust\WinRust.exe"),""),
    ]
}

fn open(h: HWND, id: usize) {
    let Some((_, path, arg)) = tools().into_iter().nth(id) else { return };
    let ok = if id == 6 {
        unsafe {
            ShellExecuteW(h,windows_sys::w!("runas"),wide(&path.to_string_lossy()).as_ptr(),null_mut(),null_mut(),SW_SHOWNORMAL) as usize > 32
        }
    } else {
        let mut cmd = Command::new(&path);
        if !arg.is_empty() { cmd.arg(arg); }
        cmd.current_dir(path.parent().unwrap()).spawn().is_ok()
    };
    if !ok {
        let message = t!("Не удалось запустить приложение.","The tool could not start. Some Windows services may be unavailable.");
        unsafe { MessageBoxW(h,wide(message).as_ptr(),windows_sys::w!("WinSmooth"),MB_ICONWARNING); }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_ERASEBKGND => 1,
            WM_PAINT => { view::paint(h); 0 }
            WM_DRAWITEM => view::button(h,l),
            WM_SIZE => { view::arrange(h); 0 }
            WM_DPICHANGED => {
                let r = &*(l as *const RECT);
                SetWindowPos(h,null_mut(),r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOACTIVATE|SWP_NOZORDER);
                view::arrange(h);
                0
            }
            WM_THEMECHANGED | WM_SETTINGCHANGE => {
                winrust_common::style::refresh_windows_look();
                view::theme(h);
                0
            }
            WM_COMMAND if (100..107).contains(&w) && l != 0 => { open(h, w-100); 0 }
            WM_CLOSE if GetWindowLongPtrW(h,GWLP_USERDATA) != 0 => {
                MessageBoxW(h,wide(t!("Выйдите из системы или перезагрузите компьютер с помощью Ctrl+Alt+Del.",
                    "This is your Safe Mode shell. Use Ctrl+Alt+Delete to sign out or restart.")).as_ptr(),windows_sys::w!("WinSmooth"),MB_OK);
                0
            }
            WM_DESTROY => { PostQuitMessage(0); 0 }
            _ => DefWindowProcW(h,m,w,l),
        }
    }
}

pub(crate) fn show(auto: bool) {
    unsafe {
        windows_sys::Win32::System::Console::FreeConsole();
        let instance = GetModuleHandleW(null_mut());
        let class = windows_sys::w!("WinSmoothRecovery");
        let existing = FindWindowW(class,null_mut());
        if !existing.is_null() { ShowWindow(existing,SW_RESTORE); SetForegroundWindow(existing); return; }
        RegisterClassW(&WNDCLASSW {
            lpszClassName:class, hInstance:instance, lpfnWndProc:Some(proc),
            hCursor:LoadCursorW(null_mut(),IDC_ARROW), ..Default::default()
        });
        let (width, height) = view::dimensions();
        let pos = winrust_common::place::centered(width, height);
        let h = CreateWindowExW(0,class,windows_sys::w!("WinSmooth Recovery"),WS_CAPTION|WS_SYSMENU|WS_CLIPCHILDREN,
            pos.x,pos.y,pos.w,pos.h,null_mut(),null_mut(),instance,null_mut());
        if h.is_null() {
            if auto { open(h,5); }
            return;
        }
        SetWindowLongPtrW(h,GWLP_USERDATA,auto as isize);
        view::theme(h);
        for (i,(name, path, _)) in tools().into_iter().enumerate() {
            let b = CreateWindowExW(0,windows_sys::w!("BUTTON"),wide(name).as_ptr(),WS_CHILD|WS_VISIBLE|WS_TABSTOP|BS_OWNERDRAW as u32,
                0,0,0,0,h,(100+i) as _,instance,null_mut());
            windows_sys::Win32::UI::Shell::SetWindowSubclass(b, Some(view::hover), 1, 0);
            if path.is_file() { view::set_icon(b,&path); }
            if i == 6 { view::window_icon(h,b); }
            EnableWindow(b,path.is_file() as i32);
        }
        view::arrange(h);
        ShowWindow(h,SW_SHOWNORMAL);
        let first = GetNextDlgTabItem(h,null_mut(),0);
        if !first.is_null() { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(first); }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg,null_mut(),0,0) > 0 {
            if IsDialogMessageW(h,&msg) == 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
        }
    }
}

#[test]
fn safe_mode_skips_normal_startup_but_preserves_maintenance_commands() {
    assert_eq!(requested(&[],true,true),Some(true));
    assert_eq!(requested(&[],false,true),None);
    assert_eq!(requested(&["--overlay".into()],true,true),Some(true));
    assert_eq!(requested(&["--overlay".into()],true,false),None);
    assert_eq!(requested(&["--health".into()],true,true),None);
    assert_eq!(requested(&["--recovery".into()],false,true),Some(false));
}
