use super::{Entry, Login, Progress, Remote, Result, Server, Zeroizing, join};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
use crate::{appchooser, openwith, t, ui::{self, pal, sc}, w};
use std::{path::PathBuf, ptr, sync::{Arc, atomic::Ordering::Relaxed, mpsc::{self, Sender}}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, Security::Credentials::*, System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, Input::KeyboardAndMouse::{EnableWindow,SetFocus}, WindowsAndMessaging::*}};

const ACTION: u32 = WM_APP + 1;
const CONNECT: usize = 101;
const UP: usize = 102;
const REFRESH: usize = 103;
const GET: usize = 104;
const PUT: usize = 105;
const CANCEL: usize = 106;
const LIST: usize = 107;
const ADDRESS: usize = 108;
const STATUS: usize = 109;

struct Page { remote: Remote, path: String, rows: Vec<Entry>, message: String }
enum Event { Key(String,Sender<bool>), Done(Result<Page>) }

unsafe fn label(h: HWND) -> String {
    unsafe {
        let mut buf = vec![0; GetWindowTextLengthW(h) as usize + 1];
        let n = GetWindowTextW(h,buf.as_mut_ptr(),buf.len() as i32);
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

unsafe fn login(h: HWND, server: &Server) -> Option<Login> {
    let help = if server.ssh { "Use a password or leave it empty to use your SSH agent." }
        else { "FTP sends passwords and files without encryption. Only use on a trusted network." };
    let message = w(help);
    let title = w(&format!("WinSmooth  ·  {}:{}",server.host,server.port));
    let info = CREDUI_INFOW { cbSize: size_of::<CREDUI_INFOW>() as u32, hwndParent: h,
        pszMessageText: message.as_ptr(), pszCaptionText: title.as_ptr(), ..Default::default() };
    let mut user = w(&server.user);
    user.resize(514,0);
    let mut pass = Zeroizing::new(vec![0u16;257]);
    let flags = CREDUI_FLAGS_GENERIC_CREDENTIALS | CREDUI_FLAGS_ALWAYS_SHOW_UI | CREDUI_FLAGS_DO_NOT_PERSIST;
    let code = unsafe { CredUIPromptForCredentialsW(&info,w(&server.host).as_ptr(),ptr::null(),0,user.as_mut_ptr(),
        user.len() as u32, pass.as_mut_ptr(),pass.len() as u32,ptr::null_mut(),flags) };
    if code != 0 {
        if code != ERROR_CANCELLED { unsafe { status(h, &std::io::Error::from_raw_os_error(code as i32).to_string()); } }
        return None;
    }
    let text = |v: &[u16]| String::from_utf16_lossy(&v[..v.iter().position(|&c| c == 0).unwrap_or(v.len())]);
    Some(Login { user: text(&user), pass: Zeroizing::new(text(&pass)) })
}

unsafe fn status(h: HWND, s: &str) {
    unsafe { SetDlgItemTextW(h,STATUS as i32,w(s).as_ptr()); }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
                ui::dark_title(h);
                RedrawWindow(h,ptr::null(),ptr::null_mut(),RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
            }
            WM_COMMAND => {
                let id = wp & 0xffff;
                if id == ADDRESS && wp >> 16 == EN_CHANGE as usize { PostMessageW(h,ACTION,ADDRESS,0); }
                if (CONNECT..=CANCEL).contains(&id) || (id == LIST && wp >> 16 == LBN_DBLCLK as usize) {
                    PostMessageW(h,ACTION,id,0);
                }
            }
            WM_DRAWITEM => {
                let d = &*(lp as *const DRAWITEMSTRUCT);
                let hot = d.itemState & (ODS_SELECTED | ODS_FOCUS) != 0;
                let primary = d.CtlID as usize == CONNECT || hot;
                ui::fill(d.hDC,d.rcItem,pal().bg,0);
                ui::fill(d.hDC,d.rcItem,if primary { pal().active } else { ui::pill() },sc(8));
                let color = if d.itemState & ODS_DISABLED != 0 { pal().dim } else { pal().text };
                let old = SelectObject(d.hDC,SendMessageW(d.hwndItem,WM_GETFONT,0,0) as _);
                SetBkMode(d.hDC,TRANSPARENT as _);
                ui::text(d.hDC,&label(d.hwndItem),d.rcItem,color,DT_CENTER);
                SelectObject(d.hDC,old);
                return 1;
            }
            WM_ERASEBKGND | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let dc = wp as HDC;
                let bg = if matches!(msg,WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX) { ui::pill() } else { pal().bg };
                SetDCBrushColor(dc,bg);
                let brush = GetStockObject(DC_BRUSH);
                if msg == WM_ERASEBKGND {
                    let mut rc = RECT::default();
                    GetClientRect(h,&mut rc);
                    FillRect(dc,&rc,brush);
                    return 1;
                }
                SetBkColor(dc,bg);
                SetTextColor(dc,pal().text);
                return brush as isize;
            }
            WM_CLOSE => { PostMessageW(h,ACTION,0,0); }
            _ => return DefWindowProcW(h,msg,wp,lp),
        }
        0
    }
}

unsafe fn controls(h: HWND, value: &str, dir: &std::path::Path) {
    unsafe {
        let font = ui::kept_font(15,400,"Segoe UI");
        let child = |id: usize,class: &str,text: &str,x,y,width,height,style| {
            let c = CreateWindowExW(0,w(class).as_ptr(),w(text).as_ptr(),WS_CHILD | WS_VISIBLE | style,
                sc(x),sc(y),sc(width),sc(height),h,id as _,GetModuleHandleW(ptr::null()),ptr::null());
            SendMessageW(c,WM_SETFONT,font as usize,0);
        };
        child(ADDRESS,"EDIT",value,22,21,483,25,WS_TABSTOP | ES_AUTOHSCROLL as u32);
        child(0,"STATIC",&format!("Local   {}",dir.display()),22,65,420,23,0x8000 /* SS_PATHELLIPSIS */);
        child(LIST,"LISTBOX","",20,107,620,302,WS_TABSTOP | WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32);
        child(STATUS,"STATIC","Enter sftp://user@host or ftp://host/folder",22,422,618,26,0x4000 /* SS_ENDELLIPSIS */);
        for (id,title,x,y,width) in [
            (CONNECT,t!("Подключить","Connect"),520,16,120),(UP,t!("Вверх","Up"),446,59,82),
            (REFRESH,t!("Обновить","Refresh"),536,59,104),(GET,t!("Скачать","Download"),20,458,134),
            (PUT,t!("Загрузить","Upload…"),164,458,122),(CANCEL,t!("Отмена","Cancel"),530,458,110)
        ] {
            child(id,"BUTTON",title,x,y,width,34,WS_TABSTOP | BS_OWNERDRAW as u32);
        }
    }
}

unsafe fn ready(h: HWND, busy: bool, connected: bool) {
    unsafe {
        for id in CONNECT..=ADDRESS {
            let enabled = match id { CONNECT | ADDRESS => !busy, CANCEL => busy, _ => !busy && connected };
            EnableWindow(GetDlgItem(h,id as i32), enabled as i32);
        }
    }
}

unsafe fn display(h: HWND, page: &Page) {
    unsafe {
        let list = GetDlgItem(h,LIST as i32);
        SendMessageW(list,WM_SETREDRAW,0,0);
        SendMessageW(list,LB_RESETCONTENT,0,0);
        for item in &page.rows {
            let suffix = if item.dir { "/".into() } else {
                item.size.map(|n| format!("     ·     {n} B")).unwrap_or_default()
            };
            let s = w(&format!("   {}{suffix}",item.name));
            SendMessageW(list,LB_ADDSTRING,0,s.as_ptr() as _);
        }
        SendMessageW(list,WM_SETREDRAW,1,0);
        InvalidateRect(list,ptr::null(),1);
        status(h,&format!("{}    ·    {} items    {}",page.path,page.rows.len(),page.message));
    }
}

pub(super) unsafe fn show(owner: HWND, value: &str, local: PathBuf) {
    unsafe {
        let (inst,class) = (GetModuleHandleW(ptr::null()), w("WinSmoothRemote"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(ptr::null_mut(),IDC_ARROW), ..Default::default() });
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        let mut r = RECT { right: sc(660), bottom: sc(512), ..Default::default() };
        AdjustWindowRectEx(&mut r,style,0,0);
        let (width,height) = (r.right-r.left,r.bottom-r.top);
        let (x,y) = appchooser::centred(owner,width,height);
        let h = CreateWindowExW(0,class.as_ptr(),w("WinSmooth   ·   FTP & SFTP").as_ptr(),style,
            x,y,width,height,owner,ptr::null_mut(),inst,ptr::null());
        if h.is_null() { return; }
        ui::dark_title(h);
        controls(h,value,&local);
        ready(h,false,false);
        EnableWindow(owner,0);
        ShowWindow(h,SW_SHOW);
        let edit = GetDlgItem(h,ADDRESS as i32);
        SendMessageW(edit,EM_SETLIMITTEXT,4096,0);
        let list = GetDlgItem(h,LIST as i32);
        SetFocus(edit);
        SendMessageW(edit,EM_SETSEL,value.encode_utf16().count(),-1);
        if value != "sftp://" { PostMessageW(h,ACTION,CONNECT,0); }
        let (tx,rx) = mpsc::channel();
        let progress = Arc::new(Progress::default());
        let mut page: Option<Page> = None;
        let mut busy = false;
        let mut closing = false;
        let mut server_label = String::new();
        let mut msg = MSG::default();
        while IsWindow(h) != 0 {
            let rc = GetMessageW(&mut msg,ptr::null_mut(),0,0);
            if rc <= 0 { if rc == 0 { PostQuitMessage(msg.wParam as i32); } break; }
            if msg.hwnd == h && msg.message == WM_TIMER {
                match rx.try_recv() {
                    Ok(Event::Key(fp,confirm)) => {
                        let text = format!("{server_label}\n\nSHA-256\n{fp}\n\nVerify the fingerprint with your server administrator.\nTrust this key for this connection only?");
                        let ok = !closing && MessageBoxW(h,w(&text).as_ptr(),w("Unknown SSH host").as_ptr(),
                            MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2) == IDYES;
                        let _ = confirm.send(ok);
                    }
                    Ok(Event::Done(result)) => {
                        KillTimer(h,1);
                        if closing { break; }
                        busy = false;
                        match result {
                            Ok(next) => { display(h,&next); page = Some(next); }
                            Err(e) => { SendMessageW(list,LB_RESETCONTENT,0,0); status(h,&format!("{e}  ·  Reconnect to retry")); }
                        }
                        ready(h,false,page.is_some());
                        SetFocus(if page.is_some() { list } else { edit });
                    }
                    _ => {
                        let n = progress.bytes.load(Relaxed);
                        if n != 0 && !progress.cancel.load(Relaxed) { status(h,&format!("Transferring   ·   {n} bytes")); }
                    }
                }
                continue;
            }
            let action = if msg.hwnd == h && msg.message == ACTION { msg.wParam }
                else if msg.message == WM_KEYDOWN && msg.wParam == 27 && IsChild(h,msg.hwnd) != 0 { 0 }
                else if msg.message == WM_KEYDOWN && msg.wParam == 13 && msg.hwnd == edit { CONNECT }
                else if msg.message == WM_KEYDOWN && msg.wParam == 13 && msg.hwnd == list { LIST }
                else {
                    if IsDialogMessageW(h,&msg) == 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
                    continue;
                };
            if action == 0 || action == CANCEL {
                if !busy { if action == 0 { break; } continue; }
                progress.cancel.store(true,Relaxed);
                closing |= action == 0;
                status(h,"Cancelling…");
                continue;
            }
            if busy { continue; }
            if action == ADDRESS {
                if let Some(old) = page.take() {
                    std::thread::spawn(move || drop(old));
                    ready(h,false,false);
                    SendMessageW(list,LB_RESETCONTENT,0,0);
                    status(h,"Address changed. Connect to continue.");
                }
                continue;
            }
            let index = SendMessageW(list,LB_GETCURSEL,0,0) as usize;
            let start = if action == CONNECT {
                let server = match Server::parse(&label(edit)) {
                    Ok(s) => s, Err(e) => { status(h,&e.to_string()); continue; }
                };
                let Some(login) = login(h,&server) else { continue };
                server_label = format!("{}:{}",server.host, server.port);
                Some((server,login))
            } else { None };
            if start.is_none() && page.is_none() { continue; }
            if matches!(action,GET | LIST) && page.as_ref().is_none_or(|p| index >= p.rows.len()) {
                status(h,"Select a file or folder first"); continue;
            }
            let upload = if action == PUT {
                let Some(path) = openwith::native_file(h,"All files","*.*","Upload file") else { continue };
                Some(path)
            } else { None };
            busy = true;
            ready(h,true,false);
            progress.cancel.store(false,Relaxed);
            progress.bytes.store(0,Relaxed);
            status(h,if action == CONNECT { "Connecting…" } else { "Working…" });
            SetTimer(h,1,90,None);
            let (old,tx,progress,local) = (page.take(),tx.clone(),progress.clone(),local.clone());
            std::thread::spawn(move || {
                let result = (|| {
                    let (mut remote, mut path) = if let Some((s,credentials)) = start {
                        Remote::connect(&s,credentials,|fp| {
                            let (confirm,rx) = mpsc::channel();
                            tx.send(Event::Key(fp,confirm)).is_ok() && rx.recv().unwrap_or(false)
                        })?
                    } else {
                        let old = old.ok_or("Connect first")?;
                        let mut remote = old.remote;
                        let mut path = old.path;
                        match action {
                            UP => path = path.rsplit_once('/').map_or("/",|p| p.0).to_string(),
                            GET | LIST => {
                                let entry = &old.rows[index];
                                if entry.dir { path = join(&path,&entry.name); }
                                else {
                                    remote.download(&path,entry,&local,&progress)?;
                                    let message = format!("Saved {}",entry.name);
                                    return Ok(Page { remote,path,rows: old.rows,message });
                                }
                            }
                            PUT => remote.upload(&path,&upload.ok_or("Missing source")?,&progress)?,
                            _ => {}
                        }
                        (remote,path)
                    };
                    if path.is_empty() { path.push('/'); }
                    let rows = remote.list(&path)?;
                    Ok(Page { remote,path,rows,message: if action == PUT { "Uploaded".into() } else { String::new() } })
                })();
                let _ = tx.send(Event::Done(result));
            });
        }
        progress.cancel.store(true,Relaxed);
        EnableWindow(owner,1);
        DestroyWindow(h);
        SetActiveWindow(owner);
        if let Some(page) = page { std::thread::spawn(move || drop(page)); }
    }
}
