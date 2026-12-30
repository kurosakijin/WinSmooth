use super::{state::*,media};
use crate::gui::*;
use std::{cell::Cell,time::Instant};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;

pub(super) const FRAME: usize = 0x57F2;
const MS:i64=TICKS/1000;
thread_local! {
    static ANCHOR:Cell<Option<(i64,Instant)>>=const{Cell::new(None)};
    static DISPLAY:Cell<i64>=const{Cell::new(0)};
    static DRAG:Cell<Option<(i32,i64,bool)>>=const{Cell::new(None)};
    static SEEK:Cell<Option<(i64,Instant)>>=const{Cell::new(None)};
}

pub(super) fn reset(){
    ANCHOR.set(None);
    SEEK.set(None);
    DRAG.set(None);
    DISPLAY.set(0);
}

fn target(start:i64, dx:i32, duration:i64, width:i32, fine:bool)->i64 {
    let step=if fine {1.0} else {duration as f64 / MS as f64 / width.max(1) as f64};
    let delta=(dx as f64 * step).round() as i64;
    start.saturating_add(delta.saturating_mul(MS)).clamp(0,duration.max(0))
}

pub(super) fn preview(x:i32, fine:bool, down:bool)->i64 {
    let bar=geom().seek;
    let len=DUR.get();
    let (base,at,was_fine)=DRAG.get().filter(|_| !down).unwrap_or((bar.left,0,false));
    let pos=if down || !fine && !was_fine {
        target(0,x-bar.left,len,bar.right-bar.left,false)
    } else {
        target(at,x-base,len,bar.right-bar.left,fine)
    };
    DRAG.set(Some((x,pos,fine || was_fine)));
    DISPLAY.set(pos);
    pos
}

pub(super) fn cancel(){
    if DRAG.take().is_some(){ DISPLAY.set(POS.get()); }
}

pub(super) fn commit(pos:i64){
    DRAG.set(None);
    ANCHOR.set(None);
    let pos=pos.clamp(0,DUR.get().max(0));
    SEEK.set(Some((pos,Instant::now())));
    DISPLAY.set(pos);
    media::seek_ticks(pos);
}

pub(super) fn time()->i64 { DISPLAY.get() }

pub(super) fn strip(h:HWND){
    let g=geom();
    if g.full || winrust_common::media_library::visible() {return;}
    let line=r(0,g.seek.top,client(h).0,g.seek.bottom);
    unsafe { InvalidateRect(h,&line,0); }
}

pub(super) fn sample(h:HWND, playing:bool) {
    let pos=POS.get();
    if let Some((to,when))=SEEK.get(){
        if when.elapsed().as_millis()<650 && pos.abs_diff(to)>TICKS as u64/4 { return; }
        SEEK.set(None);
    }
    if !playing || WAIT.get()!=0 || DUR.get()<=0 || !winrust_common::motion::enabled() {
        ANCHOR.set(None);
        if DRAG.get().is_none() && DISPLAY.replace(pos)!=pos {strip(h);}
        return;
    }
    if ANCHOR.get().is_none_or(|a| a.0!=pos) { ANCHOR.set(Some((pos,Instant::now()))); }
    frame(h);
}

pub(super) fn frame(h:HWND) {
    if !PLAYING.get() || DRAG.get().is_some() || geom().full || winrust_common::media_library::visible() || unsafe{IsIconic(h)}!=0 {return;}
    let Some((pos,when))=ANCHOR.get() else{return};
    let len=DUR.get();
    let elapsed=when.elapsed().as_secs_f64();
    if elapsed>0.21 || len<=0 {return;}
    let value=pos.saturating_add((elapsed*RATE.get() as f64*TICKS as f64) as i64).min(len);
    let old=DISPLAY.get();
    let width=(geom().seek.right-geom().seek.left).max(1);
    if (value>=old || old-value>TICKS/3) && (value/TICKS!=old/TICKS ||
            value.abs_diff(old) as f64*width as f64/len as f64>=0.2) {
        DISPLAY.set(value);
        strip(h);
    }
    if len as f64/(width as f64*TICKS as f64)<0.6*RATE.get() as f64 {
        unsafe{winrust_common::frames::next(h,FRAME);}
    }
}

#[test]
fn fine_steps_and_limits(){
    let length=4*3600*TICKS;
    assert_eq!(target(length/2,1,length,700,true),length/2+MS);
    assert_eq!(target(0,333,10*TICKS,1000,false),3330*MS);
    assert_eq!(target(0,-1,length,512,true),0);
    assert_eq!(target(0,700,length,700,false),length);
}
