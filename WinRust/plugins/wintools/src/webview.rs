use crate::{gui::*,theme,richedit};
mod compatible;
use std::{io::{Read,Write},path::PathBuf,ptr::null_mut};
use winrust_common::webview::{self,Style,MAX_BYTES};

pub(super) fn preview(owner:HWND,editor:HWND) {
    use std::process::{Command,Stdio};
    if send(editor,WM_GETTEXTLENGTH,0,0)>MAX_BYTES as isize {
        info(owner,"HTML preview supports documents up to 2 MiB.");
        return
    }
    let source=text(editor);
    if source.len()>MAX_BYTES as usize {
        info(owner,"HTML preview supports documents up to 2 MiB.");
        return
    }
    let Ok(mut child)=std::env::current_exe().and_then(|exe|
        Command::new(exe).args(["webview","--stdin"]).stdin(Stdio::piped()).spawn()) else {
        info(owner,"Could not start the HTML preview.");
        return
    };
    std::thread::spawn(move||{
        if let Some(mut input)=child.stdin.take() {let _=input.write_all(source.as_bytes());}
        let _=child.wait();
    });
}

fn load(path:PathBuf)->Option<String> {
    let input:Box<dyn Read>=if path.as_os_str()=="--stdin" {Box::new(std::io::stdin())} else {
        if !path.is_file() || !path.extension().is_some_and(|s|s.eq_ignore_ascii_case("html")||s.eq_ignore_ascii_case("htm")) {return None}
        Box::new(std::fs::File::open(path).ok()?)
    };
    let mut html=String::new();
    input.take(MAX_BYTES+1).read_to_string(&mut html).ok()?;
    Some(html)
}

pub(super) fn open(path:Option<PathBuf>,compat:bool) {
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
    let Some(html)=path.and_then(load).filter(|doc|doc.len()<=MAX_BYTES as usize) else {
        info(null_mut(),"Open a UTF-8 HTML file up to 2 MiB.");
        return
    };
    if compat || crate::encoding::read_value(r"Software\WinSmooth\WebView","Compatible",&[0,1],0)==1 {
        if compatible::show(&html) {return}
        info(null_mut(),"WebView2 is unavailable for this preview. Opening the built-in Rust reader.");
    }
    let Some(blocks)=webview::document(&html) else {
        info(null_mut(),"Open a UTF-8 HTML file up to 2 MiB.");
        return
    };
    let dll=PathBuf::from(winrust_common::launch::system32_dir()).join("Msftedit.dll");
    if unsafe{ LoadLibraryW(w(&dll.to_string_lossy()).as_ptr()) }.is_null() {
        info(null_mut(),"RichEdit is unavailable on this installation.");
        return
    }
    let main=window("WinSmoothDocument","HTML preview  ·  WinSmooth",820,640,proc,WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,0);
    if main.is_null(){return}
    let edit=ctl(main,"RICHEDIT50W","",WS_VSCROLL|WS_TABSTOP|(ES_MULTILINE|ES_AUTOVSCROLL) as u32,0,1);
    if edit.is_null(){unsafe{let _=DestroyWindow(main);}return}
    send(edit,richedit::EM_EXLIMITTEXT,0,MAX_BYTES as isize+65536);
    send(edit,richedit::EM_SETUNDOLIMIT,0,0);
    send(edit,WM_SETREDRAW,0,0);
    let mut body=String::new();
    let mut ranges=Vec::new();
    let mut offset=0;
    for block in blocks {
        let start=offset;
        let value=block.text.replace("\r\n","\n").replace('\n',"\r").replace('\0',"");
        body.push_str(&value);
        body.push_str("\r\r");
        offset+=value.encode_utf16().count() as i32+2;
        if block.style!=Style::Body {ranges.push((start,offset-2,block.style));}
    }
    if body.is_empty(){body.push_str("This document has no readable text.")}
    send(edit,EM_REPLACESEL,0,w(&body).as_ptr() as isize);
    theme::colour(edit);
    for (start,end,style) in ranges {
        let mut fmt:richedit::CHARFORMATW=unsafe{std::mem::zeroed()};
        fmt.cbSize=size_of::<richedit::CHARFORMATW>() as u32;
        fmt.dwMask=0x8000_0001;
        fmt.dwEffects=1;
        fmt.yHeight=match style {Style::Heading=>420,Style::Subheading=>310,_=>210};
        if style==Style::Quote {
            fmt.dwMask|=2;
            fmt.dwEffects=2;
        }
        if style==Style::Code {
            fmt.dwEffects=0;
            fmt.dwMask|=0x2000_0000;
            let name=w("Consolas");
            fmt.szFaceName[..name.len()].copy_from_slice(&name);
        }
        send(edit,EM_SETSEL,start as _,end as _);
        send(edit,richedit::EM_SETCHARFORMAT,1,(&raw const fmt) as isize);
    }
    send(edit,EM_SETSEL,0,0);
    send(edit,EM_SETREADONLY,1,0);
    send(edit,WM_SETREDRAW,1,0);
    send(edit,WM_VSCROLL,SB_TOP as usize,0);
    send(main,WM_SIZE,0,0);
    run(main,&[]);
}

unsafe extern "system" fn proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT {
    unsafe {
        let e=GetDlgItem(h,1);
        match msg {
            WM_SIZE if !e.is_null()=>{
                let (width,height)=client(h);
                place(e,0,0,width,height);
                let margin=px(24).min(width/8);
                let rect=RECT{left:margin,top:margin,right:width-margin,bottom:height};
                send(e,EM_SETRECT,0,(&raw const rect) as isize);
                return 0
            }
            WM_SETFOCUS if !e.is_null()=>{SetFocus(e);}
            WM_SETTINGCHANGE|WM_THEMECHANGED if !e.is_null()=>theme::colour(e),
            WM_DESTROY=>{PostQuitMessage(0);return 0}
            _=>{}
        }
        DefWindowProcW(h,msg,wp,lp)
    }
}
