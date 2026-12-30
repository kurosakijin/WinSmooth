use super::wide;
use windows_sys::Win32::{Foundation::{HWND,RECT},Graphics::Gdi::*, UI::HiDpi::GetDpiForWindow};
use std::cell::RefCell;
pub fn scale(h:HWND,x:i32)->i32 { x*(unsafe{ GetDpiForWindow(h) }.max(96) as i32)/96 }
pub fn rect(x:i32,y:i32,w:i32,h:i32)->RECT { RECT{left:x,top:y,right:x+w,bottom:y+h} }
pub fn mix(a:u32,b:u32,p:u32)->u32 {
    [0,8,16].into_iter().fold(0,|v,n| v|(((((a>>n)&255)*(100-p)+((b>>n)&255)*p)/100)<<n))
}
pub fn fill(dc:HDC,r:RECT,col:u32,rad:i32) {
    if r.right<=r.left || r.bottom<=r.top {return;}
    unsafe{
        SetDCBrushColor(dc,col);
        if rad==0 {FillRect(dc,&r,GetStockObject(DC_BRUSH));return;}
        let pen=SelectObject(dc,GetStockObject(NULL_PEN));
        let brush=SelectObject(dc,GetStockObject(DC_BRUSH));
        RoundRect(dc,r.left,r.top,r.right+1,r.bottom+1,2*rad,2*rad);
        SelectObject(dc,brush);SelectObject(dc,pen);
    }
}
type FontKey = (i32,i32,bool);
thread_local! {static FONTS: RefCell<std::collections::HashMap<FontKey,isize>>=RefCell::new(Default::default());}
pub fn text(dc:HDC,r:RECT,s:&str,color:u32,size:i32,weight:i32,flags:u32) {
    if r.right<=r.left || s.is_empty(){return;}
    unsafe {
        let icon=s.starts_with(|c:char| ('\u{e000}'..='\u{f8ff}').contains(&c));
        let font=FONTS.with_borrow_mut(|fs|*fs.entry((size,weight,icon)).or_insert_with(||{
            let name=if icon {"Segoe Fluent Icons"} else {"Segoe UI"};
            CreateFontW(-size,0,0,0,weight,0,0,0,1,0,0,5,0,wide(name).as_ptr()) as isize
        }));
        let old=SelectObject(dc,font as _);
        SetTextColor(dc,color);SetBkMode(dc,TRANSPARENT as _);
        let mut rc=r;
        let t=wide(s);
        DrawTextW(dc,t.as_ptr(),-1,&mut rc,flags|DT_VCENTER|DT_SINGLELINE|DT_END_ELLIPSIS|DT_NOPREFIX);
        SelectObject(dc,old);
    }
}
pub fn glyph(dc:HDC,r:RECT,s:&str,color:u32,size:i32){text(dc,r,s,color,size,400,DT_CENTER);}
pub fn contrast(col:u32)->u32 {
    if (col&255)*299+((col>>8)&255)*587+((col>>16)&255)*114>143000 {0x121212} else {0xffffff}
}
