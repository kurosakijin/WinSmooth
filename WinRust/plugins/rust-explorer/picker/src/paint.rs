use super::*;
use winrust_common::motion::{FADE_FRAME, Hover};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};

thread_local! {
    static FADES: RefCell<Hover<(isize,i32)>> = const { RefCell::new(Hover::new()) };
    static HOT: Cell<Option<(isize,i32)>> = const {Cell::new(None)};
}

pub(super) unsafe fn watch(c:HWND,id:i32) {
    SetWindowSubclass(c,Some(pointer),9,id as usize);
}

unsafe extern "system" fn pointer(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM,id:usize,kind:usize)->LRESULT {
    let control=kind as i32;
    if matches!(msg,WM_SETFOCUS|WM_KILLFOCUS) {
        InvalidateRect(GetParent(h),null(),0);
        InvalidateRect(h,null(),0);
    }
    if control==TYPES && matches!(msg,WM_PAINT|WM_PRINTCLIENT|WM_ERASEBKGND) {
        if msg==WM_ERASEBKGND {return 1;}
        let state=GetWindowLongPtrW(GetParent(h),GWLP_USERDATA) as *const View;
        if let Some(v)=state.as_ref() {
            if msg==WM_PRINTCLIENT {frame::combo(h,v,wp as _);}
            else {
                let mut ps=PAINTSTRUCT::default();
                frame::combo(h,v,BeginPaint(h,&mut ps));
                EndPaint(h,&ps);
            }
            return 0;
        }
    }
    if matches!(control,QUERY|LIST) && matches!(msg,WM_PAINT|WM_PRINTCLIENT) {
        let result=DefSubclassProc(h,msg,wp,lp);
        let state=GetWindowLongPtrW(GetParent(h),GWLP_USERDATA) as *const View;
        if let Some(v)=state.as_ref() {
            let empty=if control==QUERY {GetWindowTextLengthW(h)==0 && GetFocus()!=h}
                else {SendMessageW(h,LB_GETCOUNT,0,0)==0 && IsWindowEnabled(h)!=0};
            if empty {
                let dc=if msg==WM_PAINT {GetDC(h)}else{wp as HDC};
                let mut r=RECT::default();
                GetClientRect(h,&mut r);
                frame::fill(dc,r,frame::surface(control));
                if control==QUERY {
                    label(dc,r,v.fonts.get()[0],window::search_cue(),pal().dim,DT_LEFT);
                } else {
                    let mid=r.bottom/2;
                    r.top=mid-v.px(38);
                    r.bottom=mid-v.px(5);
                    label(dc,r,v.fonts.get()[1],"\u{E721}",pal().dim,DT_CENTER);
                    r.top=mid;
                    r.bottom=mid+v.px(26);
                    label(dc,r,v.fonts.get()[0],t!("Нет подходящих элементов","No matching items"),pal().dim,DT_CENTER);
                }
                if msg==WM_PAINT {ReleaseDC(h,dc);}
            }
        }
        return result;
    }
    if matches!(control,LOCATION|QUERY|NAME|TYPES) {
        if msg==WM_NCDESTROY {RemoveWindowSubclass(h,Some(pointer),id);}
        let result=DefSubclassProc(h,msg,wp,lp);
        if control==QUERY && msg==WM_SETTEXT {InvalidateRect(h,null(),0);}
        if control==TYPES && matches!(msg,WM_LBUTTONUP|CB_SETCURSEL|CB_SHOWDROPDOWN|WM_KEYUP) {InvalidateRect(h,null(),0);}
        return result;
    }
    let step=||{
        for (window,i) in FADES.with_borrow_mut(|f|f.step(h as isize)) {
            let control=window as HWND;
            if GetParent(control)!=GetParent(h) {continue;}
            let mut r=RECT::default();
            if i<0 {InvalidateRect(control,null(),0);}
            else if SendMessageW(control,LB_GETITEMRECT,i as usize,&mut r as *mut _ as isize)!=LB_ERR as isize {
                InvalidateRect(control,&r,0);
            }
        }
    };
    if msg==WM_TIMER && wp==FADE_FRAME {step();return 0;}
    if msg==WM_MOUSEMOVE || msg==0x02a3 || msg==WM_MOUSEWHEEL || msg==WM_VSCROLL || msg==WM_NCDESTROY {
        let target=if msg!=WM_MOUSEMOVE {None} else if kind as i32!=LIST {Some((h as isize,-1))} else {
            let hit=SendMessageW(h,LB_ITEMFROMPOINT,0,lp);
            let i=(hit&65535) as i32;
            let mut r=RECT::default();
            (hit>>16==0 && SendMessageW(h,LB_GETITEMRECT,i as usize,&mut r as *mut _ as isize)!=LB_ERR as isize
                && ((lp>>16) as i16 as i32)<r.bottom).then_some((h as isize,i))
        };
        if (target.is_some() || HOT.get().is_some_and(|t|t.0==h as isize)) && HOT.replace(target)!=target {
            if target.is_some(){winrust_common::motion::track_leave(h as isize);}
            FADES.with_borrow_mut(|f|f.set(target));
            if msg!=WM_NCDESTROY {step();}
        }
    }
    if msg==WM_NCDESTROY {RemoveWindowSubclass(h,Some(pointer),id);}
    DefSubclassProc(h,msg,wp,lp)
}


pub(super) unsafe fn label(dc:HDC,mut r:RECT,font:HFONT,value:&str,color:u32,align:u32) {
    let old=SelectObject(dc,font);
    SetTextColor(dc,color);
    SetBkMode(dc,TRANSPARENT as i32);
    let mut b=w(value);
    DrawTextW(dc,b.as_mut_ptr(),-1,&mut r,align|DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);
    SelectObject(dc,old);
}

pub(super) unsafe fn draw(v:&View,item:&DRAWITEMSTRUCT) {
    let (dc,mut r,id)=(item.hDC,item.rcItem,item.CtlID as i32);
    let selected=item.itemState & ODS_SELECTED!=0;
    let (p,[font,glyphs])=(pal(),v.fonts.get());
    use winrust_common::style::mix;
    let key=(item.hwndItem as isize,if id==LIST {item.itemID as i32}else{-1});
    let hover=FADES.with_borrow(|f|f.amount(key,HOT.get()==Some(key)));
    let focused=item.itemState & ODS_FOCUS!=0 && item.itemState & ODS_NOFOCUSRECT==0;
    let nav=(PLACE..PLACE+7).contains(&id);
    let current=nav && v.selected_place.get()==Some((id-PLACE) as usize);
    let flat=nav || matches!(id,LIST|BACK|FORWARD|UP|REFRESH|NATIVE|TYPES);
    let base=frame::surface(id);
    frame::fill(dc,r,base);
    let mut face=r;
    if id==LIST { InflateRect(&mut face,-v.px(3),-v.px(1)); }
    let bg=if id==IDOK {mix(p.accent,p.bg,if selected {0.22}else{hover*0.1})}
        else if selected || current {mix(base,p.accent,if selected {0.23}else{0.16+hover*0.04})}
        else if flat {mix(base,p.text,0.075*hover)} else {mix(p.hover,p.text,0.06*hover)};
    let edge=if focused {p.accent} else if !flat && id!=IDOK {mix(p.bg,p.text,0.14)} else {bg};
    if bg!=base || edge!=bg {winrust_common::dialog::control_face(dc,face,v.px(7),bg,edge);}
    if current || (selected && id==LIST) {
        let mut mark=face;
        mark.top+=v.px(7);
        mark.bottom-=v.px(7);
        mark.right=mark.left+v.px(3);
        winrust_common::dialog::control_face(dc,mark,v.px(2),p.accent,p.accent);
    }
    if id==TYPES {
        let i=item.itemID as usize;
        let n=SendMessageW(item.hwndItem,CB_GETLBTEXTLEN,i,0);
        if n<0 { return; }
        let mut buf=vec![0u16;n as usize+1];
        let len=SendMessageW(item.hwndItem,CB_GETLBTEXT,i,buf.as_mut_ptr() as _) as usize;
        if let Some(name)=buf.get(..len) {
            r.left+=v.px(7);
            label(dc,r,font,&String::from_utf16_lossy(name),p.text,DT_LEFT);
        }
    } else if id==LIST {
        let Some(&i)=v.visible.borrow().get(item.itemID as usize) else { return };
        let rows=v.rows.borrow();
        let row=&rows[i];
        let mut icon=r;
        icon.left+=v.px(8);
        icon.right=icon.left+v.px(30);
        let ext=Path::new(&row.name).extension().and_then(|e|e.to_str()).unwrap_or_default();
        if row.dir {
            let top=(r.top+r.bottom-v.px(14))/2;
            let rect=|x,y,a,b| RECT{left:icon.left+v.px(x),top:top+v.px(y),right:icon.left+v.px(a),bottom:top+v.px(b)};
            let face=winrust_common::dialog::control_face;
            face(dc,rect(6,0,15,7),v.px(2),0x2198ea,0x2198ea);
            face(dc,rect(6,2,24,14),v.px(2),0x26b5f9,0x26b5f9);
            face(dc,rect(6,4,24,14),v.px(2),0x53d5ff,0x53d5ff);
        } else {
            let icon_text=match ext.to_ascii_lowercase().as_str(){
                "jpg"|"jpeg"|"png"|"webp"|"bmp"|"gif"=>"\u{EB9F}",
                "mp3"|"flac"|"wav"|"ogg"=>"\u{E8D6}",
                "mp4"|"mkv"|"webm"|"avi"=>"\u{E714}",
                "exe"|"msi"|"lnk"=>"\u{ECAA}",
                _=>"\u{E8A5}",
            };
            label(dc,icon,glyphs,icon_text,p.accent,DT_CENTER);
        }
        let size=if row.dir {String::new()} else if row.size>=1048576 {format!("{:.1} MB",row.size as f64/1048576.0)}
            else if row.size>=1024 {format!("{} KB",row.size.div_ceil(1024))}else{format!("{} B",row.size)};
        let kind=if row.dir {t!("Папка","File folder").to_owned()}
            else if ext.is_empty(){t!("Файл","File").to_owned()}else{ext.to_uppercase()};
        r.left+=v.px(44);
        frame::columns(dc,v,r,&row.name,&kind,&size,p.text);
    } else {
        let disabled=item.itemState & ODS_DISABLED!=0;
        let nav_icon=match id {BACK=>"\u{E72B}",FORWARD=>"\u{E72A}",UP=>"\u{E74A}",REFRESH=>"\u{E72C}",_=>""};
        if !nav_icon.is_empty() {
            label(dc,r,glyphs,nav_icon,if disabled{mix(p.bg,p.text,0.33)}else{p.text},DT_CENTER);
            return;
        }
        let mut align=DT_CENTER;
        if nav {
            r.left+=v.px(10);
            let icon=["\u{e80f}","\u{e7f4}","\u{e896}","\u{e8a5}","\u{eb9f}","\u{E8D6}","\u{E714}"][(id-PLACE) as usize];
            label(dc,r,glyphs,icon,p.accent,DT_LEFT);
            r.left+=v.px(27);
            align=DT_LEFT;
        }
        if id==NATIVE {
            r.left+=v.px(10);
            label(dc,r,glyphs,"\u{E8A7}",p.dim,DT_LEFT);
            r.left+=v.px(25);
            align=DT_LEFT;
        }
        let color=if disabled || id==NATIVE { p.dim } else if id==IDOK { winrust_common::style::on_accent() } else { p.text };
        label(dc,r,font,&text(item.hwndItem),color,align);
    }
}
