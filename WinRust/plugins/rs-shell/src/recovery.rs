use std::{path::PathBuf, ptr::null_mut, process::Command};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{COLOR_WINDOW, DEFAULT_GUI_FONT, GetStockObject, GetSysColorBrush},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::EnableWindow, Shell::ShellExecuteW, WindowsAndMessaging::*},
};
use winrust_common::{launch, t};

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
            lpszClassName:class, hInstance:instance, lpfnWndProc:Some(proc), hbrBackground:GetSysColorBrush(COLOR_WINDOW),
            hCursor:LoadCursorW(null_mut(),IDC_ARROW), ..Default::default()
        });
        let h = CreateWindowExW(0,class,windows_sys::w!("WinSmooth Recovery"),WS_CAPTION|WS_SYSMENU,
            CW_USEDEFAULT,CW_USEDEFAULT,420,300,null_mut(),null_mut(),instance,null_mut());
        if h.is_null() {
            if auto { open(h,5); }
            return;
        }
        SetWindowLongPtrW(h,GWLP_USERDATA,auto as isize);
        let label = if auto { t!("Безопасный режим. Выберите программу.","Safe Mode. Choose a tool to start.") }
            else { t!("Выберите программу для восстановления.","Choose a recovery tool.") };
        let font = GetStockObject(DEFAULT_GUI_FONT) as usize;
        let text = CreateWindowExW(0,windows_sys::w!("STATIC"),wide(label).as_ptr(),WS_CHILD|WS_VISIBLE,18,17,362,22,h,null_mut(),instance,null_mut());
        SendMessageW(text,WM_SETFONT,font,0);
        for (i,(name, path, _)) in tools().into_iter().enumerate() {
            let x = 16 + (i as i32 % 2) * 190;
            let y = 47 + (i as i32 / 2) * 50;
            let b = CreateWindowExW(0,windows_sys::w!("BUTTON"),wide(name).as_ptr(),WS_CHILD|WS_VISIBLE|WS_TABSTOP,
                x,y,if i == 6 { 372 } else { 182 },40,h,(100+i) as _,instance,null_mut());
            SendMessageW(b,WM_SETFONT,font,0);
            EnableWindow(b,path.is_file() as i32);
        }
        ShowWindow(h,SW_SHOWNORMAL);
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
