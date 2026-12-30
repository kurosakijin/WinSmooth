//! libmpv's C client API. Only the decoder thread touches the handle.
use super::state::*;
use std::{cell::RefCell,ffi::{CString,c_char,c_void},path::Path,sync::mpsc::{self,Sender,Receiver},time::Duration};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress,LoadLibraryExW,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,LOAD_LIBRARY_SEARCH_SYSTEM32};

type Handle = *mut c_void;
#[repr(C)]
struct Event { id:i32, error:i32, token:u64, data:Handle }

struct Api {
    create:unsafe extern "C" fn()->Handle,
    initialize:unsafe extern "C" fn(Handle)->i32,
    option:unsafe extern "C" fn(Handle,*const c_char,*const c_char)->i32,
    command:unsafe extern "C" fn(Handle,u64,*const *const c_char)->i32,
    set:unsafe extern "C" fn(Handle,*const c_char,*const c_char)->i32,
    get:unsafe extern "C" fn(Handle,*const c_char,i32,Handle)->i32,
    wait:unsafe extern "C" fn(Handle,f64)->*const Event,
    capture:unsafe extern "C" fn(Handle,*const *const c_char,*mut Node)->i32,
    free:unsafe extern "C" fn(*mut Node),
    destroy:unsafe extern "C" fn(Handle),
}
#[allow(clippy::missing_transmute_annotations)]
fn api()->Option<&'static Api> {
    static API:std::sync::OnceLock<Option<Api>>=std::sync::OnceLock::new();
    API.get_or_init(||unsafe{
        let path=std::env::current_exe().ok()?.parent()?.join("libmpv-2.dll");
        let wide:Vec<u16>=path.to_str()?.encode_utf16().chain([0]).collect();
        let dll=LoadLibraryExW(wide.as_ptr(),std::ptr::null_mut(),LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null(){return None;}
        macro_rules! sym { ($name:literal) => {
            std::mem::transmute::<unsafe extern "system" fn()->isize,_>(GetProcAddress(dll,$name.as_ptr().cast())?)
        }; }
        Some(Api{
            create:sym!(c"mpv_create"), initialize:sym!(c"mpv_initialize"),option:sym!(c"mpv_set_option_string"),
            command:sym!(c"mpv_command_async"),set:sym!(c"mpv_set_property_string"),get:sym!(c"mpv_get_property"),
            capture:sym!(c"mpv_command_ret"),free:sym!(c"mpv_free_node_contents"),
            wait:sym!(c"mpv_wait_event"),destroy:sym!(c"mpv_terminate_destroy"),
        })
    }).as_ref()
}

enum Job { Play(String,isize,f32,f32), Change(&'static str,String), Seek(i64), Stop }
#[derive(Default,Clone,Copy)]
pub(super) struct Status { pub pos:i64, pub len:i64, pub playing:bool, pub ended:bool, pub failed:bool, pub loading:bool }
struct Worker { tx:Sender<Job>,rx:Receiver<Status>,last:Status }
thread_local!{static ENGINE:RefCell<Option<Worker>>=const{RefCell::new(None)};}
pub(super) fn available()->bool{
    std::env::current_exe().ok().and_then(|p|p.parent().map(|dir|dir.join("libmpv-2.dll").is_file())).unwrap_or(false)
}
pub(super) fn active()->bool{ENGINE.with_borrow(Option::is_some)}
pub(super) fn start(path:&Path)->bool{
    let Some(path)=path.to_str() else{return false};
    if !available(){return false;}
    stop();
    let (tx,cmd)=mpsc::channel();
    let (done,rx)=mpsc::channel();
    let job=Job::Play(path.to_string(),SCREEN_HWND.get(),volume(),RATE.get());
    if tx.send(job).is_err(){return false;}
    if std::thread::Builder::new().name("media-decode".into()).spawn(move||{
        if run(cmd,&done).is_none(){let _=done.send(Status{failed:true,..Default::default()});}
    }).is_err(){return false;}
    ENGINE.set(Some(Worker{tx,rx,last:Status{loading:true,..Default::default()}}));
    true
}
pub(super) fn stop(){
    if let Some(w)=ENGINE.take(){let _=w.tx.send(Job::Stop);}
}
pub(super) fn change(name:&'static str,v:impl ToString){
    ENGINE.with_borrow(|w|if let Some(w)=w{let _=w.tx.send(Job::Change(name,v.to_string()));});
}
pub(super) fn seek(to:i64){
    ENGINE.with_borrow(|w|if let Some(w)=w{let _=w.tx.send(Job::Seek(to));});
}
pub(super) fn poll()->Option<Status>{
    ENGINE.with_borrow_mut(|w|{
        let w=w.as_mut()?;
        for status in w.rx.try_iter(){w.last=status;}
        Some(w.last)
    })
}

// Layouts of mpv_node, mpv_node_list and mpv_byte_array from mpv/client.h.
#[repr(C)]
struct Node { value:Value, kind:i32 }
#[repr(C)]
union Value { integer:i64, text:*const c_char, map:*const Map, bytes:*const Bytes }
#[repr(C)]
struct Map { count:i32, values:*const Node, keys:*const *const c_char }
#[repr(C)]
struct Bytes { buffer:*const u8, len:usize }

fn write_frame(node:&Node)->Option<()> {
    use std::{ffi::CStr,io::Write};
    if node.kind!=8 {return None;}
    let map=unsafe{node.value.map.as_ref()?};
    if !(1..=32).contains(&map.count) || map.keys.is_null() || map.values.is_null(){return None;}
    let get=|key:&CStr,kind:i32|unsafe{
        (0..map.count as usize).find_map(|i|{
            let v=&*map.values.add(i);
            (v.kind==kind && CStr::from_ptr(*map.keys.add(i))==key).then_some(v)
        })
    };
    let (w,h,stride,data)=unsafe{
        if CStr::from_ptr(get(c"format",1)?.value.text)!=c"bgr0" {return None;}
        (get(c"w",4)?.value.integer as usize,get(c"h",4)?.value.integer as usize,
            get(c"stride",4)?.value.integer as usize,get(c"data",9)?.value.bytes.as_ref()?)
    };
    if !(1..=320).contains(&w) || !(1..=320).contains(&h) || !(4*w..=8192).contains(&stride)
        || data.buffer.is_null() || data.len<stride*(h-1)+4*w {return None;}
    let mut out=std::io::stdout().lock();
    out.write_all(&(w as u32).to_le_bytes()).ok()?;
    out.write_all(&(h as u32).to_le_bytes()).ok()?;
    for row in 0..h {
        let bytes=unsafe{std::slice::from_raw_parts(data.buffer.add(row*stride),4*w)};
        out.write_all(bytes).ok()?;
    }
    out.flush().ok()
}

pub(crate) fn thumbnail(path:&Path)->Option<()> {
    use winrust_common::media_formats::{VIDEO,matches};
    if !path.is_absolute() || !matches(path,VIDEO) || !path.is_file(){return None;}
    let api=api()?;
    let raw=unsafe{(api.create)()};
    if raw.is_null(){return None;}
    let ctx=Context(api,raw);
    for (key,val) in [
        ("config","no"),("load-scripts","no"),("access-references","no"),("ytdl","no"),
        ("audio","no"),("sub","no"),("audio-display","no"),("autoload-files","no"),
        ("pause","yes"),("vo","null"),("hwdec","no"),("vd-lavc-threads","2"),("osc","no"),
        ("terminal","no"),("start","10%"),("vf","lavfi=[scale=320:320:force_original_aspect_ratio=decrease]"),
        ("demuxer-max-bytes","16MiB"),("demuxer-max-back-bytes","1MiB"),("network-timeout","1")
    ] {if !ctx.set(key,val,true){return None;}}
    let file=CString::new(path.to_str()?).ok()?;
    let args=[c"loadfile".as_ptr(),file.as_ptr(),std::ptr::null()];
    unsafe{
        if (api.initialize)(raw)<0 || (api.command)(raw,1,args.as_ptr())<0 {return None;}
        let deadline=std::time::Instant::now()+Duration::from_secs(3);
        while std::time::Instant::now()<deadline {
            match (*((api.wait)(raw,0.15))).id {
                1|7=>return None,
                21=>{
                    let cmd=[c"screenshot-raw".as_ptr(),c"video".as_ptr(),std::ptr::null()];
                    let mut frame=Node{value:Value{integer:0},kind:0};
                    if (api.capture)(raw,cmd.as_ptr(),&mut frame)<0 {return None;}
                    let result=write_frame(&frame);
                    (api.free)(&mut frame);
                    return result;
                }
                _=>{}
            }
        }
    }
    None
}

struct Context(&'static Api,Handle);
impl Drop for Context{fn drop(&mut self){unsafe{(self.0.destroy)(self.1);}}}
impl Context {
    fn set(&self,key:&str,value:&str,init:bool)->bool {
        let (Ok(key),Ok(value))=(CString::new(key),CString::new(value))else{return false;};
        let set=if init {self.0.option}else{self.0.set};
        unsafe{ set(self.1,key.as_ptr(),value.as_ptr()) >= 0 }
    }
    fn number(&self,key:&std::ffi::CStr)->f64{
        let mut n=0.0f64;
        unsafe{(self.0.get)(self.1,key.as_ptr(),5,(&mut n as *mut f64).cast());}
        n.max(0.0)
    }
    fn flag(&self,key:&std::ffi::CStr)->bool{
        let mut n=0i32;
        unsafe{(self.0.get)(self.1,key.as_ptr(),3,(&mut n as *mut i32).cast());}
        n==1
    }
}

fn run(cmd:Receiver<Job>,done:&Sender<Status>)->Option<()>{
    let Job::Play(path,screen,vol,speed)=cmd.recv().ok()? else{return Some(())};
    let api=api()?;
    let raw=unsafe{(api.create)()};
    if raw.is_null(){return None;}
    let c=Context(api,raw);
    use crate::encoding::{read_value, PLAY, BUFFER, TONE};
    let flag = |name,default| read_value(PLAY,name,&[0,1],default)==1;
    let buffer=read_value(PLAY,"Buffer",BUFFER,15).to_string();
    let tone=read_value(PLAY,"Tone",&[0,1,2,3,4],0) as usize;
    for (k,v) in [
        ("config","no"),("load-scripts","no"),("ytdl","no"),("osc","no"),("terminal","no"),
        ("input-default-bindings","no"),("input-vo-keyboard","no"),("input-cursor","no"),
        ("audio-display","no"),("sub-auto",if flag("Subtitles",0) {"exact"} else {"no"}),("osd-level","0"),("idle","yes"),
        ("hwdec",if flag("Hardware",1) {"auto-safe"} else {"no"}),("gpu-api","d3d11"),("vo","gpu-next,gpu"),
        ("cache",if flag("Cache",1) {"yes"} else {"no"}),("tone-mapping",TONE[tone]),
        ("deinterlace",if flag("Deinterlace",0) {"yes"} else {"no"}),
        ("cache-pause-initial","no"),("cache-secs",buffer.as_str()),("demuxer-max-bytes","96MiB"),
        ("demuxer-max-back-bytes","16MiB"),("keep-open","no"),("network-timeout","15"),
    ] { c.set(k,v,true); }
    if !c.set("wid",&screen.to_string(),true){return None;}
    c.set("volume",&(vol*100.).round().to_string(),true);
    c.set("speed",&speed.to_string(),true);
    if unsafe{(api.initialize)(raw)}<0{return None;}
    let file=CString::new(path).ok()?;
    let args=[c"loadfile".as_ptr(),file.as_ptr(),std::ptr::null()];
    if unsafe{(api.command)(raw,1,args.as_ptr())}<0{return None;}
    let mut loading=true;
    let mut next=std::time::Instant::now();
    loop {
        let mut seek=None;
        for job in cmd.try_iter(){
            match job {
                Job::Stop=>return Some(()),
                Job::Change(key,val)=>{ c.set(key,&val,false); next=std::time::Instant::now(); }
                Job::Seek(to)=>seek=Some(to),
                Job::Play(..)=>{}
            }
        }
        if let Some(to)=seek {
            let time=CString::new(format!("{:.7}",to as f64/TICKS as f64)).ok()?;
            let args=[c"seek".as_ptr(),time.as_ptr(),c"absolute+exact".as_ptr(),std::ptr::null()];
            unsafe { (api.command)(raw,2,args.as_ptr()); }
        }
        let event=unsafe{&*(api.wait)(raw,0.02)};
        match event.id{
            1=>return Some(()),
            7 if !event.data.is_null()=>{
                let reason=unsafe{*event.data.cast::<i32>()};
                if reason==0 { let _=done.send(Status{ended:true,..Default::default()}); return Some(()); }
                if reason==4 { return None; }
            }
            8=>{loading=false;next=std::time::Instant::now();}
            21=>next=std::time::Instant::now(),
            _ if event.error<0 && event.token==1=>return None,
            _=>{}
        }
        if next>std::time::Instant::now(){continue;}
        let paused=c.flag(c"pause");
        let snapshot=Status{
            pos:(c.number(c"time-pos")*TICKS as f64) as i64,
            len:(c.number(c"duration")*TICKS as f64) as i64,
            playing:!paused && !loading,loading:loading||c.flag(c"paused-for-cache"),..Default::default()
        };
        if done.send(snapshot).is_err(){return Some(());}
        next=std::time::Instant::now()+Duration::from_millis(if paused{250}else{85});
    }
}
