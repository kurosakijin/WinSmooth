use crate::{APP,full,load,menu,open,title,view,wide,wndproc::{KeyAction,run}};
use std::{cell::{Cell,RefCell},path::PathBuf,ptr};
use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,UI::WindowsAndMessaging::*};
use winrust_common::{media_library::{self as lib,Kind,Response,canvas::*},style::pal};

#[derive(Clone,Copy,PartialEq)]
enum Action { Gallery, Command(KeyAction), More, Star, Strip, Thumb(usize), Info, Slider, None }
thread_local!{
    static HITS:RefCell<Vec<(RECT,Action)>>=const{RefCell::new(Vec::new())};
    static FADE:RefCell<winrust_common::motion::Hover<Action>>=const{RefCell::new(winrust_common::motion::Hover::new())};
    static HOT:Cell<Action>=const{Cell::new(Action::None)};
    static DOWN:Cell<Action>=const{Cell::new(Action::None)};
    static STRIP:Cell<bool>=const{Cell::new(true)};
    static STAR:Cell<bool>=const{Cell::new(false)};
}

fn current()->Option<PathBuf>{APP.with_borrow(|a|a.files.get(a.idx).cloned())}
pub(crate) fn changed(){
    STAR.set(current().is_some_and(|path|lib::favourite(Kind::Photo,&path,false)));
}
pub(crate) fn gallery(h:HWND,folder:Option<PathBuf>){
    let path=current();
    lib::show(h,Kind::Photo,folder,path.is_some());
    unsafe{SetWindowTextW(h,wide("Photos").as_ptr());}
}
fn strip(h:HWND)->bool {
    STRIP.get() && APP.with_borrow(|a|a.files.len()>1) && {
        let mut r=RECT::default();
        unsafe{GetClientRect(h,&mut r);}
        r.bottom>scale(h,360)
    }
}
pub(crate) fn bounds(h:HWND,height:i32)->(i32,i32){
    if full::on(){return(0,height);}
    let top=scale(h,56);
    (top,(height-top-scale(h,if strip(h){113}else{44})).max(1))
}

fn hit(lp:LPARAM)->Action {
    let (x,y)=(lp as i16 as i32,(lp>>16) as i16 as i32);
    HITS.with_borrow(|v|v.iter().rev().find(|(r,_)|x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom).map_or(Action::None,|t|t.1))
}
fn slide(h:HWND,lp:LPARAM){
    let Some((r,_))=HITS.with_borrow(|v|v.iter().find(|p|p.1==Action::Slider).copied()) else{return};
    let f=((lp as i16 as i32-r.left) as f64/(r.right-r.left).max(1) as f64).clamp(0.,1.);
    APP.with_borrow_mut(|a|{
        a.zoom=Some(2f64.powf(10.0*f-5.0));
        a.off=(0.,0.);
        a.immediate_hq=false;
    });
    title(h);
    unsafe{InvalidateRect(h,ptr::null(),0);}
}

pub(crate) fn message(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->Option<LRESULT>{
    if let Some(response)=lib::message(h,msg,wp,lp) {
        match response {
            Response::Play(path)=>open(h,&path),
            Response::Back=>{lib::hide();APP.with_borrow_mut(|a|a.last_title.clear());title(h);}
            _=>{}
        }
        return Some(0);
    }
    if lib::visible(){
        return match msg {
            WM_CONTEXTMENU|WM_MOUSEMOVE|WM_LBUTTONDOWN|WM_LBUTTONUP|WM_LBUTTONDBLCLK=>Some(0),
            WM_KEYDOWN if wp!=27=>Some(0),
            _=>None,
        };
    }
    if full::on(){return None;}
    match msg {
        WM_TIMER if wp==winrust_common::motion::FADE_FRAME=>{
            FADE.with_borrow_mut(|f|{f.step(h as isize);});
            invalidate_bar(h);
            Some(0)
        }
        WM_MOUSEMOVE|0x02a3=>{
            if msg==WM_MOUSEMOVE && DOWN.get()==Action::Slider {slide(h,lp);return Some(0);}
            let hover=if msg==WM_MOUSEMOVE{hit(lp)}else{Action::None};
            if HOT.replace(hover)!=hover {
                if msg==WM_MOUSEMOVE {winrust_common::motion::track_leave(h as isize);}
                FADE.with_borrow_mut(|f|{f.set((hover!=Action::None).then_some(hover));f.step(h as isize);});
                invalidate_bar(h);
            }
            None
        }
        WM_LBUTTONDOWN|WM_LBUTTONDBLCLK=>{
            let action=hit(lp);
            DOWN.set(action);
            if action==Action::Slider{unsafe{windows_sys::Win32::UI::Input::KeyboardAndMouse::SetCapture(h);}slide(h,lp);}
            (action!=Action::None).then_some(0)
        }
        WM_CAPTURECHANGED=>{DOWN.set(Action::None);None}
        WM_LBUTTONUP if DOWN.get()!=Action::None=>{
            let action=DOWN.replace(Action::None);
            if action==Action::Slider {unsafe{windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();}}
            if action!=hit(lp){return Some(0);}
            match action{
                Action::Gallery=>gallery(h,None),
                Action::Command(act)=>run(h,act),
                Action::More=>{let mut pt=POINT::default();unsafe{GetCursorPos(&mut pt);}menu::open(h,((pt.y as u16 as isize)<<16)|pt.x as u16 as isize);}
                Action::Star=>if let Some(p)=current(){STAR.set(lib::favourite(Kind::Photo,&p,true));},
                Action::Strip=>{STRIP.set(!STRIP.get());run(h,KeyAction::Fit);}
                Action::Thumb(i)=>{APP.with_borrow_mut(|a|a.idx=i.min(a.files.len().saturating_sub(1)));load(h);}
                Action::Info=>if let Some(p)=current(){
                    let dim=APP.with_borrow(|a|a.img.as_ref().map(|im|format!("{} × {} pixels",im.w,im.h)).unwrap_or_default());
                    let size=p.metadata().map(|m|m.len()).unwrap_or(0);
                    let body=format!("{dim}\n{} KB\n\n{}",size.div_ceil(1024),p.display());
                    unsafe{MessageBoxW(h,wide(&body).as_ptr(),wide("File info").as_ptr(),MB_OK);}
                }
                _=>{}
            }
            unsafe{InvalidateRect(h,ptr::null(),0);}
            Some(0)
        }
        _=>None
    }
}

fn invalidate_bar(h:HWND) {
    let mut r=RECT::default();
    unsafe {
        GetClientRect(h,&mut r);
        let bottom=matches!(HOT.get(), Action::Strip | Action::Slider | Action::Command(KeyAction::Prev | KeyAction::Next | KeyAction::Zoom(_) | KeyAction::Fit | KeyAction::FullScreen));
        if bottom || HOT.get()==Action::None { r.top=r.bottom-scale(h,44);InvalidateRect(h,&r,0); }
        if !bottom {r.top=0;r.bottom=bounds(h,r.bottom).0;InvalidateRect(h,&r,0);}
    }
}

pub(crate) fn draw(h:HWND,dc:HDC,width:i32,height:i32){
    let c=pal();
    let (top,ch)=bounds(h,height);
    let s=|v|scale(h,v);
    let bar=mix(c.bg,c.text,3);
    fill(dc,rect(0,0,width,top),bar,0);
    fill(dc,rect(0,height-s(44),width,s(44)),bar,0);
    let mut controls=vec![];
    let mut button=|action:Action,x:i32,y:i32,w:i32,icon:&str,label:&str| {
        let r=rect(x,y,w,s(34));
        let amount=FADE.with_borrow(|f|(f.amount(action,HOT.get()==action)*100.).round() as u32);
        if action==Action::Strip && STRIP.get(){fill(dc,r,c.active,s(6));}
        else if amount>0 {fill(dc,r,mix(bar,c.hover,amount),s(6));}
        let colour=if action==Action::Star && STAR.get(){c.accent}else{c.text};
        glyph(dc,rect(x,y,s(36),s(34)),icon,colour,s(16));
        text(dc,rect(x+s(35),y,w-s(35),s(34)),label,c.text,s(13),500,0);
        controls.push((r,action));
    };
    let wide=width>s(690);
    button(Action::Gallery,s(10),s(11),s(if wide {92}else{36}),"\u{E91B}","Gallery");
    let left=if wide{s(110)}else{s(52)};
    let tools=[
        (Action::Command(KeyAction::Rotate(true)),"\u{E7AD}"),
        (Action::Command(KeyAction::Delete),"\u{E74D}"),
        (Action::Star,if STAR.get(){"\u{EB52}"}else{"\u{EB51}"}),
        (Action::Info,"\u{E946}"),
        (Action::Command(KeyAction::Copy),"\u{E8C8}"),
        (Action::Command(KeyAction::Print),"\u{E749}"),
    ];
    for (i,(act,icon)) in tools.into_iter().enumerate(){
        let x=left+s(i as i32*41);
        if x+s(38)<width-s(95){button(act,x,s(11),s(36),icon,"");}
    }
    button(Action::Command(KeyAction::Slides),width-s(89),s(11),s(36),"\u{E768}","");
    button(Action::More,width-s(46),s(11),s(36),"\u{E712}","");
    let y=height-s(39);
    let (i,n,zoom,dim)=APP.with_borrow(|a|{
        let z=view(a,width as f64,ch as f64).map(|v|v.0).unwrap_or(1.);
        let dim=a.img.as_ref().map(|im|format!("{} × {}",im.w,im.h)).unwrap_or_default();
        (a.idx,a.files.len(),z,dim)
    });
    if n>1 {
        button(Action::Strip,s(10),y,s(36),"\u{E8FD}","");
        button(Action::Command(KeyAction::Prev),s(55),y,s(36),"\u{E76B}","");
        button(Action::Command(KeyAction::Next),s(96),y,s(36),"\u{E76C}","");
        text(dc,rect(s(145),y,s(99),s(34)),&format!("{} / {n}",i+1),c.dim,s(13),400,0);
    }
    if wide {text(dc,rect(s(253),y,width-s(630),s(34)),&dim,c.dim,s(13),400,0);}
    let right=width-s(10);
    button(Action::Command(KeyAction::FullScreen),right-s(36),y,s(36),"\u{E740}","");
    button(Action::Command(KeyAction::Fit),right-s(80),y,s(36),"\u{E9A6}","");
    if width>s(536) {
        button(Action::Command(KeyAction::Zoom(true)),right-s(122),y,s(36),"\u{E8A3}","");
        button(Action::Command(KeyAction::Zoom(false)),right-s(293),y,s(36),"\u{E71F}","");
        let x=right-s(251);
        let mid=y+s(17);
        fill(dc,rect(x,mid-s(2),s(126),s(4)),c.line,s(2));
        let pos=(s(126) as f64*((zoom.log2()+5.)/10.).clamp(0.,1.)) as i32;
        fill(dc,rect(x,mid-s(2),pos,s(4)),c.accent,s(2));
        fill(dc,rect(x+pos-s(7),mid-s(7),s(14),s(14)),c.accent,s(7));
        controls.push((rect(x,mid-s(10),s(126),s(20)),Action::Slider));
        let percent=rect(right-s(357),y,s(61),s(34));
        text(dc,percent,&format!("{:.0}%",zoom*100.),c.text,s(13),500,DT_CENTER);
        controls.push((percent,Action::Command(KeyAction::ActualSize)));
    }
    if strip(h){
        let step=s(59);
        let count=((width/step).max(1) as usize).min(n);
        let first=i.saturating_sub(count/2).min(n-count);
        let base=(width-count as i32*step)/2;
        fill(dc,rect(0,top+ch,width,s(69)),c.bg,0);
        APP.with_borrow(|a|for (k,p) in a.files.iter().enumerate().skip(first).take(count){
            let x=base+(k-first) as i32*step;
            let y=top+ch+s(8);
            let shell=rect(x,y,s(55),s(55));
            let art=rect(x+s(3),y+s(3),s(49),s(49));
            fill(dc,shell,if k==i{c.accent}else if HOT.get()==Action::Thumb(k){c.dim}else{bar},s(6));
            if !lib::thumb::draw(h,dc,p,art,s(4)){glyph(dc,art,"\u{EB9F}",c.dim,s(17));}
            controls.push((shell,Action::Thumb(k)));
        });
    }
    HITS.set(controls);
}
