use super::{media,layout,playlist,state::*};
use crate::gui::*;
use std::{cell::Cell,path::PathBuf};
use windows_sys::Win32::Graphics::Gdi::HDC;
use winrust_common::{media_library::{self as lib,Kind,Response,canvas::*},style::pal};

thread_local!{static OWNER:Cell<isize>=const{Cell::new(0)};}
pub(super) fn show(h:HWND,folder:Option<PathBuf>){
    OWNER.set(h as isize);
    let path=current_file();
    let video=path.as_deref().map(playlist::is_video).unwrap_or_else(||std::env::args_os().nth(2).is_some_and(|s|s=="--videos"));
    let kind=if video{Kind::Video}else{Kind::Music};
    unsafe{ ShowWindow(SCREEN_HWND.get() as HWND,SW_HIDE); }
    lib::show(h,kind,folder,path.is_some());
    set_text(h,"Media Player");
    redraw(h);
}
pub(super) fn hide(h:HWND){
    if !lib::visible(){return;}
    lib::hide();
    unsafe{ShowWindow(SCREEN_HWND.get() as HWND,SW_SHOWNA);}
    layout::layout(h);
}
pub(super) fn message(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->bool{
    if lib::visible() && msg==WM_KEYDOWN && wp==27 && current_file().is_none(){
        if lib::message(h,msg,wp,lp).is_none(){unsafe{PostMessageW(h,WM_CLOSE,0,0);}}
        return true;
    }
    if lib::visible() && msg==WM_COMMAND {
        match wp&0xffff {
            25=>{if current_file().is_some(){hide(h);}return true;},
            3=>{},
            21=>{if current_file().is_none(){return true;}hide(h);},
            40..=43|22|26 if current_file().is_none()=>return true,
            _=>{}
        }
    }
    match lib::message(h,msg,wp,lp) {
        Some(Response::Play(p))=>media::open_all(h,vec![p]),
        Some(Response::Back)=>hide(h),
        Some(Response::Handled)=>{},
        None=>return false,
    }
    true
}
pub(super) fn paint(dc:HDC,r:RECT)->bool{
    if !lib::visible(){return false;}
    lib::paint(OWNER.get() as HWND,dc,r);
    true
}

pub(super) fn skip_buttons(g:&Geom)->[(i64,RECT);2] {
    let left=g.prev_btn.left-px(41);
    let right=g.next_btn.right+px(4);
    [(-10,rect(left,g.prev_btn.top,px(37),px(38))),(30,rect(right,g.next_btn.top,px(37),px(38)))]
}
pub(super) fn now_playing(dc:HDC,g:&Geom,hot:Part) {
    let c=pal();
    let area=g.open_btn;
    if hot==Part::Open{fill(dc,area,c.hover,px(6));}
    let icon=rect(area.left,area.top,px(48),px(48));
    if let Some(file)=current_file(){
        fill(dc,icon,mix(c.bg,c.accent,16),px(6));
        let art=if playlist::is_video(&file) {"\u{E714}"}else{"\u{E8D6}"};
        if !lib::thumb::draw(OWNER.get() as HWND,dc,&file,icon,px(6)){glyph(dc,icon,art,c.accent,px(21));}
        let left=area.left+px(59);
        let label=file.file_stem().unwrap_or_default().to_string_lossy();
        lib::canvas::text(dc,RECT{left,bottom:area.top+px(25),..area},&label,c.text,px(15),600,0);
        let ext=file.extension().unwrap_or_default().to_string_lossy().to_uppercase();
        lib::canvas::text(dc,RECT{left,top:area.top+px(23),..area},&ext,c.dim,px(12),400,0);
    }else{
        super::icons::folder_icon(dc,icon,c.text);
        lib::canvas::text(dc,RECT{left:area.left+px(50),..area},"Open file",c.text,px(14),400,0);
    }
    for (by,rc) in skip_buttons(g){
        if hot==Part::Skip(by){fill(dc,rc,c.hover,px(18));}
        let x=(rc.left+rc.right)/2;
        let y=(rc.top+rc.bottom)/2+px(1);
        let sign=if by<0 {-1.0f32}else{1.0f32};
        let unit=px(100) as f32/100.;
        super::gdip::arc(dc,x as f32,y as f32,unit*10.5,c.text,unit*1.5,-90.,sign*310.);
        let x=x as f32;
        let y=y as f32-10.5*unit;
        super::gdip::poly(dc,&[(x+sign*3.*unit,y),(x-sign*2.*unit,y-3.5*unit),(x-sign*2.*unit,y+3.5*unit)],c.text,0.5);
        lib::canvas::text(dc,RECT{top:rc.top+px(4),..rc},if by<0{"10"}else{"30"},c.text,px(10),600,1);
    }
}
pub(super) fn init(h:HWND){OWNER.set(h as isize);}
pub(super) fn bar(dc:HDC,g:&Geom){
    let c=pal();
    let w=g.bar.right;
    for (part,x,icon) in [(Part::Library,8,"\u{E80F}"),(Part::Queue,w-px(96),"\u{E142}"),(Part::Fullscreen,w-px(50),"\u{E740}")] {
        let r=rect(x,px(8),px(40),px(38));
        if UI.with_borrow(|u|u.hot==part) || (part==Part::Queue && g.list_shown){fill(dc,r,c.hover,px(6));}
        glyph(dc,r,icon,c.text,px(17));
    }
    if WAIT.get()>0 {
        lib::canvas::text(dc,rect(g.menu[4].right+px(10),px(8),w-g.menu[4].right-px(114),px(38)),"Buffering…",c.dim,px(13),400,0);
    }
}
