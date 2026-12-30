use super::*;
use winrust_common::{dialog::control_face,style::mix};
use super::paint::label;

pub(super) struct Layout {pub side:i32,pub query:i32,pub types:i32}
impl Layout {
    pub fn new(w:i32)->Self {
        Self{side:(w/5).clamp(152,202),query:w-(w/4).clamp(162,294)-18,types:w-(w/4).clamp(176,282)-18}
    }
}

pub(super) fn surface(id:i32)->u32 {
    let p=pal();
    match id {
        LOCATION|QUERY|NAME=>mix(p.bg,p.text,if style().light(){0.028}else{0.065}),
        LIST=>mix(p.bg,p.text,if style().light(){0.012}else{0.032}),
        _=>p.bg
    }
}
pub(super) unsafe fn fill(dc:HDC,r:RECT,color:u32){
    let old=SetDCBrushColor(dc,color);
    FillRect(dc,&r,GetStockObject(DC_BRUSH));
    SetDCBrushColor(dc,old);
}

pub(super) unsafe fn background(h:HWND,v:&View,dc:HDC) {
    let mut bounds=RECT::default();
    GetClientRect(h,&mut bounds);
    let (w,hgt)=(bounds.right*96/v.dpi.get(),bounds.bottom*96/v.dpi.get());
    let f=Layout::new(w);
    let px=|n|v.px(n);
    let rect=|x,y,right,bottom|RECT{left:px(x),top:px(y),right:px(right),bottom:px(bottom)};
    let p=pal();
    let [font,glyphs]=v.fonts.get();
    let line=mix(p.bg,p.text,0.12);
    fill(dc,bounds,p.bg);
    for (id,r) in [(LOCATION,rect(164,13,f.query-10,49)),(QUERY,rect(f.query,13,w-18,49)),
                   (NAME,rect(115,hgt-102,f.types-12,hgt-66))] {
        let focus=GetFocus()==GetDlgItem(h,id);
        control_face(dc,r,px(8),surface(id),if focus {p.accent}else{line});
        if focus {
            let accent=RECT{top:r.bottom-px(2),left:r.left+px(7),right:r.right-px(7),..r};
            control_face(dc,accent,px(1),p.accent,p.accent);
        }
    }
    label(dc,rect(165,13,197,49),glyphs,"\u{E8B7}",p.dim,DT_CENTER);
    label(dc,rect(f.query,13,f.query+33,49),glyphs,"\u{E721}",p.dim,DT_CENTER);
    label(dc,rect(22,63,f.side-6,94),font,t!("Быстрый доступ","Quick access"),p.dim,DT_LEFT);
    let list=surface(LIST);
    control_face(dc,rect(f.side,63,w-18,hgt-114),px(10),list,line);
    let mut header=rect(f.side+5,65,w-40,99);
    header.left+=px(44);
    columns(dc,v,header,t!("Имя","Name"),t!("Тип","Type"),t!("Размер","Size"),p.dim);
    fill(dc,rect(f.side+14,99,w-32,100),line);
    label(dc,rect(22,hgt-102,110,hgt-66),font,t!("Имя файла","File name"),p.text,DT_LEFT);
}

pub(super) unsafe fn columns(dc:HDC,v:&View,mut r:RECT,name:&str,kind:&str,size:&str,ink:u32) {
    let font=v.fonts.get()[0];
    r.right-=v.px(14);
    let mut size_cell=r;
    size_cell.left=size_cell.right-v.px(86);
    label(dc,size_cell,font,size,pal().dim,DT_RIGHT);
    r.right=size_cell.left-v.px(14);
    if r.right-r.left>v.px(234) {
        let mut type_cell=r;
        type_cell.left=type_cell.right-v.px(110);
        label(dc,type_cell,font,kind,pal().dim,DT_LEFT);
        r.right=type_cell.left-v.px(16);
    }
    label(dc,r,font,name,ink,DT_LEFT);
}

pub(super) unsafe fn combo(h:HWND,v:&View,dc:HDC) {
    let mut r=RECT::default();
    GetClientRect(h,&mut r);
    let p=pal();
    let active=SendMessageW(h,CB_GETDROPPEDSTATE,0,0)!=0;
    fill(dc,r,p.bg);
    control_face(dc,r,v.px(8),surface(NAME),if GetFocus()==h {p.accent}else{mix(p.bg,p.text,0.12)});
    let mut arrow=r;
    arrow.left=r.right-v.px(32);
    label(dc,arrow,v.fonts.get()[1],if active {"\u{E70E}"}else{"\u{E70D}"},p.dim,DT_CENTER);
    r.left+=v.px(12);
    r.right=arrow.left;
    label(dc,r,v.fonts.get()[0],&text(h),p.text,DT_LEFT);
}
