use crate::gui;
use std::{cell::RefCell,sync::mpsc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{Win32::{Foundation::{HWND,RECT},System::Com::{CoInitializeEx,COINIT_APARTMENTTHREADED,CoUninitialize}},core::{PCWSTR,PWSTR,HSTRING}};

thread_local! {
    static ACTIVE:RefCell<Option<ICoreWebView2Controller>>=const{RefCell::new(None)};
}

fn host(hwnd:HWND)->Option<ICoreWebView2Controller> {
    let profile=std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinSmooth\WebView");
    let profile=HSTRING::from(profile.as_os_str());
    let (tx,rx)=mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move|handler|unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(),&profile,None,&handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move|hr,value|{ hr?; let _=tx.send(value); Ok(()) })
    ).ok()?;
    let env=rx.recv().ok()??;
    let (tx,rx)=mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move|handler|unsafe {
            env.CreateCoreWebView2Controller(hwnd,&handler).map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move|hr,value|{ hr?; let _=tx.send(value); Ok(()) })
    ).ok()?;
    rx.recv().ok()?
}

fn content(html:&str)->Option<String>{
    let prefix=r#"<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'; base-uri 'none'; frame-src 'none'"><style>:root{color-scheme:light dark}body{margin:24px;font:15px/1.5 'Segoe UI',sans-serif;overflow-wrap:anywhere}img{max-width:100%}</style>"#;
    (prefix.len()+html.len()<=winrust_common::webview::MAX_BYTES as usize - 1).then(||format!("{prefix}{html}"))
}

fn local_navigation(target:&str,initial:bool)->bool {
    target.split('#').next()==Some("about:blank") || (initial && target.starts_with("data:text/html"))
}

fn navigate(controller:&ICoreWebView2Controller,html:&str)->windows::core::Result<()> {
    unsafe {
        let view=controller.CoreWebView2()?;
        let settings=view.Settings()?;
        settings.SetIsScriptEnabled(false)?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        let mut token=0;
        let first=std::cell::Cell::new(true);
        view.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move|_,args|{
            if let Some(e)=args {
                let mut raw=PWSTR::null();
                e.Uri(&mut raw)?;
                let target=take_pwstr(raw);
                let initial=first.replace(false);
                if !local_navigation(&target,initial) {e.SetCancel(true)?;}
            }
            Ok(())
        })),&mut token)?;
        view.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_,args|{
            if let Some(e)=args {e.SetHandled(true)?;}
            Ok(())
        })),&mut token)?;
        view.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_,args|{
            if let Some(e)=args {e.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;}
            Ok(())
        })),&mut token)?;
        controller.SetIsVisible(true)?;
        view.NavigateToString(&HSTRING::from(html))
    }
}

pub(super) fn show(source:&str)->bool {
    let Some(html)=content(source) else{return false};
    unsafe {
        if CoInitializeEx(None,COINIT_APARTMENTTHREADED).is_err() {return false}
        let window=gui::window("WinSmoothWebHost","HTML preview  ·  WebView2",820,640,proc,gui::WS_OVERLAPPEDWINDOW|gui::WS_CLIPCHILDREN,0);
        let attached=!window.is_null() && host(HWND(window)).is_some_and(|controller|{
            if navigate(&controller,&html).is_err() {let _=controller.Close();return false}
            ACTIVE.replace(Some(controller));
            true
        });
        if attached {
            gui::send(window,gui::WM_SIZE,0,0);
            gui::run(window,&[]);
        } else if !window.is_null() {gui::DestroyWindow(window);}
        CoUninitialize();
        attached
    }
}

unsafe extern "system" fn proc(h:gui::HWND,msg:u32,wp:usize,lp:isize)->isize {
    unsafe {
        match msg {
            gui::WM_SIZE=>{
                let (right,bottom)=gui::client(h);
                if let Some(view)=ACTIVE.with_borrow(Clone::clone) {
                    let _=view.SetBounds(RECT{right,bottom,..Default::default()});
                }
                return 0
            }
            gui::WM_DESTROY=>{
                if let Some(view)=ACTIVE.take(){let _=view.Close();gui::PostQuitMessage(0);}
                return 0
            }
            _=>{}
        }
        gui::DefWindowProcW(h,msg,wp,lp)
    }
}

#[test]
fn preview_accepts_only_the_initial_document_and_anchors() {
    assert!(local_navigation("data:text/html;charset=utf-8,hello",true));
    assert!(local_navigation("about:blank#notes",false));
    for next in ["file:///C:/","https://example.com","data:text/html,other","ms-settings:", "javascript:void(0)"] {
        assert!(!local_navigation(next,false));
    }
    let doc=content("<h1>Preview</h1>").unwrap();
    assert!(doc.contains("default-src 'none'"));
    assert!(doc.contains("form-action 'none'"));
}
