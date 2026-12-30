mod scan;
pub mod thumb;
pub mod art;
pub mod canvas;
mod view;
use std::{cell::RefCell,path::{Path,PathBuf},sync::mpsc::{self,Receiver,TryRecvError}};
use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,UI::WindowsAndMessaging::*};

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
const TIMER: usize = 453;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind { Photo, Video, Music }
#[derive(Clone,Copy,PartialEq,Eq)]
enum Action { None, Tab(Kind), All, Favourites, Folder(usize), Add, Open, Search, Sort, Play(usize), Star(usize), Reload, Back, Group(u8), SelectGroup(usize) }
thread_local! {static FADE: RefCell<crate::motion::Hover<Action>> = const{RefCell::new(crate::motion::Hover::new())};}
pub enum Response { Handled, Back, Play(PathBuf) }
struct Item { name:String, path:PathBuf, modified:u64, artist:String,album:String }
impl Item {
    fn group(&self,mode:u8)->&str{
        match mode {
            1 if self.album.is_empty()=>"Unknown album",
            1=>&self.album,
            2 if self.artist.is_empty()=>"Unknown artist",
            2=>&self.artist,
            _=>&self.name,
        }
    }
}
struct Library {
    kind:Kind, visible:bool, roots:Vec<PathBuf>, fav:Vec<PathBuf>, items:Vec<Item>, shown:Vec<usize>,
    filter:Action, hover:Action, pressed:Action, search:bool, query:String, latest:bool, scroll:i32,
    group:u8,selected:Option<String>,height:i32, hits:Vec<(RECT,Action)>, rx:Option<Receiver<Vec<Item>>>, back:bool,
}
thread_local!{ static LIB: RefCell<Option<Library>> = const {RefCell::new(None)}; }

impl Library {
    fn reload(&mut self, h:HWND) {
        let (tx,rx) = mpsc::channel();
        self.items.clear();
        self.shown.clear();
        self.hits.clear();
        self.rx = Some(rx);
        self.scroll = 0;
        let mut roots = self.roots.clone();
        if let Action::Folder(i) = self.filter {roots = self.roots.get(i).cloned().into_iter().collect();}
        scan::start(self.kind,roots,tx);
        unsafe { SetTimer(h,TIMER,120,None); }
    }

    fn refresh(&mut self) {
        let q = self.query.to_lowercase();
        self.shown = self.items.iter().enumerate().filter(|(_,it)| {
            self.selected.as_ref().is_none_or(|s|it.group(self.group)==s) &&
            (q.is_empty() || it.name.to_lowercase().contains(&q) || it.artist.to_lowercase().contains(&q) || it.album.to_lowercase().contains(&q))
                && (self.filter != Action::Favourites || self.fav.contains(&it.path))
        }).map(|(i,_)| i).collect();
        if self.latest { self.shown.sort_by_key(|&i| std::cmp::Reverse(self.items[i].modified)); }
        else { self.shown.sort_by_cached_key(|&i| self.items[i].name.to_lowercase()); }
        if self.group!=0 && self.selected.is_none() {
            let mut unique=std::collections::HashSet::new();
            self.shown.retain(|&i|unique.insert(self.items[i].group(self.group).to_lowercase()));
            if !self.latest {self.shown.sort_by_cached_key(|&i|self.items[i].group(self.group).to_lowercase());}
        }
        self.hover = Action::None;
        self.pressed = Action::None;
    }

    fn hit(&self,lp:LPARAM) -> Action {
        let (x,y) = (lp as i16 as i32,(lp>>16) as i16 as i32);
        self.hits.iter().rev().find(|(r,_)| x>=r.left && x<r.right && y>=r.top && y<r.bottom)
            .map_or(Action::None,|(_,a)| *a)
    }
    fn add(&mut self,h:HWND,path:PathBuf) {
        let index = self.roots.iter().position(|r| *r == path).unwrap_or_else(||{
            self.roots.push(path);
            scan::save(self.kind,"folders",&self.roots[1..]);
            self.roots.len()-1
        });
        self.filter = Action::Folder(index);
        self.query.clear();
        self.reload(h);
    }
}

pub fn visible() -> bool { LIB.with_borrow(|b| b.as_ref().is_some_and(|l| l.visible)) }
pub fn hide() { LIB.with_borrow_mut(|b| if let Some(l) = b {l.visible=false;}); }
pub fn favourite(kind:Kind,path:&Path,toggle:bool) -> bool {
    let mut v = scan::read(kind,"favorites");
    let on = v.iter().any(|p| p==path);
    if !toggle { return on; }
    if on { v.retain(|p| p!=path); } else { v.push(path.into()); }
    scan::save(kind,"favorites",&v);
    !on
}
pub fn show(h:HWND, kind:Kind, folder:Option<PathBuf>, back:bool) {
    FADE.with_borrow_mut(|f|*f=crate::motion::Hover::new());
    let mut roots = vec![scan::root(kind)];
    for p in scan::read(kind,"folders") { if !roots.contains(&p) { roots.push(p); } }
    let mut l = Library {kind,visible:true,roots,fav:scan::read(kind,"favorites"),items:vec![],shown:vec![],
        filter:Action::All,hover:Action::None,pressed:Action::None,search:false,query:String::new(),latest:kind!=Kind::Music,
        scroll:0,group:0,selected:None,height:0,hits:vec![],rx:None,back};
    if let Some(dir)=folder { l.add(h,dir); } else { l.reload(h); }
    LIB.set(Some(l));
    unsafe{ InvalidateRect(h,std::ptr::null(),0); }
}

pub fn paint(h:HWND,dc:HDC,r:RECT) {
    LIB.with_borrow_mut(|l| if let Some(l) = l { view::draw(h,dc,r,l); });
}

pub fn message(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM) -> Option<Response> {
    let redraw = || unsafe { InvalidateRect(h,std::ptr::null(),0); };
    if msg == thumb::READY { redraw(); return Some(Response::Handled); }
    if msg == WM_TIMER && wp == TIMER {
        LIB.with_borrow_mut(|lib| {
            let Some(l) = lib else {return};
            let mut changed=false;
            if let Some(rx)=&l.rx {
                loop {
                    match rx.try_recv() {
                        Ok(mut rows) => {l.items.append(&mut rows);changed=true;}
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            unsafe { KillTimer(h,TIMER); }
                            l.rx=None;
                            changed=true;
                            break;
                        }
                    }
                }
            }
            if changed {l.refresh(); if l.visible {redraw();}}
        });
        return Some(Response::Handled);
    }
    if !visible() { return None; }
    let action = LIB.with_borrow_mut(|lib| {
        let l=lib.as_mut()?;
        match msg {
            WM_TIMER if wp==crate::motion::FADE_FRAME => {
                FADE.with_borrow_mut(|f| {f.step(h as isize);});
                redraw();
            }
            WM_MOUSEMOVE | 0x02a3 => {
                let hit=if msg==WM_MOUSEMOVE {l.hit(lp)} else {Action::None};
                if hit!=l.hover {
                    if msg==WM_MOUSEMOVE {crate::motion::track_leave(h as isize);}
                    FADE.with_borrow_mut(|f|{f.set((hit!=Action::None).then_some(hit)); f.step(h as isize);});
                    l.hover=hit;
                    redraw();
                }
            }
            WM_MOUSEWHEEL => {
                l.hover=Action::None;
                FADE.with_borrow_mut(|f|*f=crate::motion::Hover::new());
                l.scroll=(l.scroll-(wp as i32 >> 16)*canvas::scale(h,88)/120).clamp(0,l.height);
                redraw();
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {l.pressed=l.hit(lp);l.search=l.pressed==Action::Search;redraw();}
            WM_LBUTTONUP => {
                let action=l.hit(lp);
                let down=std::mem::replace(&mut l.pressed,Action::None);
                if action==down {return Some(action);}
            }
            WM_KEYDOWN if wp==27 => {
                if !l.query.is_empty() || l.search {l.query.clear();l.search=false;l.refresh();redraw();}
                else if l.back {return Some(Action::Back);}
                else {return None;}
            }
            WM_KEYDOWN if wp==13 => if let Some(&i)=l.shown.first(){return Some(Action::Play(i));},
            WM_CHAR => {
                if let Some(c)=char::from_u32(wp as _) {
                    if wp==8 {l.query.pop();}
                    else if !c.is_control() && l.query.len()<256 {l.search=true;l.query.push(c);}
                    l.scroll=0;l.refresh();redraw();
                }
            }
            _ => return None,
        }
        Some(Action::None)
    })?;
    let pick = match action {
        Action::Add|Action::Open=>scan::pick(h as isize,action==Action::Add),
        _ => None,
    };
    if let Action::Tab(kind) = action {
        let back=LIB.with_borrow(|l| l.as_ref().is_some_and(|l|l.back));
        show(h,kind,None,back);
        return Some(Response::Handled);
    }
    let result=LIB.with_borrow_mut(|lib| {
        let l=lib.as_mut()?;
        match action {
            Action::Open=>return pick.map(Response::Play),
            Action::Add=>if let Some(dir)=pick{l.add(h,dir);},
            Action::Back=>return Some(Response::Back),
            Action::Play(i)=>return l.items.get(i).map(|it| Response::Play(it.path.clone())),
            Action::Star(i)=>if let Some(it)=l.items.get(i){
                favourite(l.kind,&it.path,true);l.fav=scan::read(l.kind,"favorites");l.refresh();
            },
            Action::SelectGroup(i)=>{l.selected=l.items.get(i).map(|it|it.group(l.group).to_string());l.scroll=0;l.refresh();}
            Action::Group(mode)=>{l.group=mode;l.selected=None;l.scroll=0;l.refresh();}
            Action::Sort=>{ l.latest = !l.latest;l.scroll=0;l.refresh(); }
            Action::Reload=>l.reload(h),
            Action::All | Action::Favourites | Action::Folder(_)=> {
                l.filter=action;l.selected=None;l.query.clear();l.reload(h);
            }
            _=>{}
        }
        None
    });
    redraw();
    Some(result.unwrap_or(Response::Handled))
}
