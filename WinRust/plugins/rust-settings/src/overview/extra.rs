use super::*;
use windows_sys::Win32::Graphics::GdiPlus::GpGraphics;

pub(super) unsafe fn press(hwnd: HWND, part: Part, r: RECT, x: i32) {
    let dpi = APP.with_borrow(|a| a.dpi);
    let p = |n: i32| n*dpi/96;
    unsafe {
        match part {
            Part::Action(name) => goto(hwnd,page_for(name)),
            Part::Section(page, name) => {
                goto(hwnd,page);
                if page == NET_PAGE {
                    APP.with_borrow_mut(|a| a.network_section = Some(name));
                    network_section(hwnd);
                } else {
                    APP.with_borrow_mut(|a| {
                        let rows = &a.pages[page].rows;
                        if let Some(i) = rows.iter().position(|r| matches!(r, Row::Header(s) if s == name)) {
                            a.scroll = row_top(rows, i);
                        }
                    });
                    clamp_scroll(hwnd,0);
                }
            }
            Part::DeviceTile(i) => {
                if let Some(d) = bt::state().paired.get(i) {
                    if d.connected { goto(hwnd,BT_PAGE); }
                    else { bt::connect(d.id.clone(), d.name.clone(), ping); }
                }
            }
            Part::AddDevice => {
                goto(hwnd,BT_PAGE);
                bt::scan(ping);
            }
            Part::Radio(id) => {
                let right = r.right - p(if id == 0 {16} else {52});
                if id != 0 && (x < right - p(47) || x > right + p(5)) {
                    match id {
                        1 => press(hwnd,Part::Section(NET_PAGE,"Wi-Fi"),r,x),
                        2 => press(hwnd,Part::Section(NET_PAGE,"Hotspot"),r,x),
                        _ => goto(hwnd,BT_PAGE),
                    }
                } else if id == 1 {
                    if let Some((on,true)) = wifi::radio() {
                        wifi::set_radio(!on);
                        refresh();
                    } else { note("Wi-Fi is unavailable or turned off by hardware.".into()); }
                } else {
                    display_or_mute(hwnd,match id { 0=>Op::Bt, 2=>Op::Hot, _=>Op::Air });
                }
            }
            Part::Latest => advanced::toggle(advanced::Setting::Latest),
            Part::UpdateOffer => goto(hwnd,WU_PAGE),
            _ => {}
        }
    }
}

pub(super) unsafe fn device(g: *mut GpGraphics, ink: &mut Ink, t: &Theme, r: RECT, dpi: i32, hot: bool, part: Part) {
    let p = |n:i32| n*dpi/96;
    let line = |y,h| RECT {left:r.left+p(5),right:r.right-p(5),top:r.top+p(y),bottom:r.top+p(y+h)};
    let width = r.right-r.left;
    let mid = (r.left+r.right)/2;
    unsafe { glass::fill_rounded_on(g, r, if hot {t.hover} else {t.card}, 1.0,p(4)) };
    match part {
        Part::DeviceTile(i) => {
            if let Some(d) = bt::state().paired.get(i) {
                ink.icon(39.0,"\u{E7F5}",line(34,54),if d.connected {t.accent} else {t.dim},DT_CENTER);
                ink.bold(14.0,&d.name,line(102,24),t.fg,DT_CENTER);
                ink.body(13.0,if d.connected {"Connected"} else {"Not connected"},line(124,23),if d.connected {t.good} else {t.dim},DT_CENTER);
                if !d.connected {
                    let w = (width/2-p(6)).min(p(48));
                    let b = RECT {left:mid-w,right:mid+w,..line(155,32)};
                    unsafe { glass::fill_rounded_on(g,b,t.fg,0.08,p(4)) };
                    ink.body(14.0,"Connect",b,t.fg,DT_CENTER);
                }
            }
        }
        Part::AddDevice => {
            ink.icon(39.0,"\u{E710}",line(60,65),t.fg,DT_CENTER);
            ink.bold(14.0,"Add device",line(126,24),t.fg,DT_CENTER);
        }
        _ => ink.body(14.0,"View more devices",r,t.accent,DT_CENTER),
    }
}

pub(super) unsafe fn row(g:*mut GpGraphics, ink:&mut Ink, t:&Theme, r:RECT, dpi:i32, hot:bool,
    (part,icon,name,sub):(Part,&str,&str,&str), snap:&Snap) {
    let p = |n:i32| n*dpi/96;
    let cy = (r.top+r.bottom)/2;
    let narrow = r.right-r.left < p(490);
    let area = |left,right,y,h| RECT {left,right,top:r.top+p(y),bottom:r.top+p(y+h)};
    if part == Part::Check {
        let status = wu::state();
        let count = status.found.as_deref().map(wu::available);
        let checked = count == Some(0) && status.busy.is_none() && snap.checked.is_some();
        let title = status.busy.as_deref().unwrap_or(match count {
            Some(0) if checked => "You're up to date", Some(0) | None => "Update status", Some(_) => "Updates available",
        });
        let size = if narrow { 34 } else { 70 };
        let edge = r.left + p(size+10);
        ink.icon(size as f32,"\u{E895}",RECT {right:edge,..r},rgb(16,150,230),DT_CENTER);
        if checked {
            let y = cy+p(size/4);
            let d = p(size/2);
            let badge = RECT {left:edge-d,right:edge,top:y-d/2,bottom:y+d/2};
            unsafe { glass::fill_rounded_on(g,badge,rgb(25,143,25),1.0,d) };
            ink.icon(size as f32/4.0,"\u{E73E}",badge,rgb(255,255,255),DT_CENTER);
        }
        let button = if narrow { area(edge+p(8),edge+p(150),60,31) }
            else { area(r.right-p(142),r.right,32,32) };
        let right = if narrow { r.right } else { button.left-p(8) };
        let y = if narrow { 3 } else { 21 };
        ink.bold(18.0,title,area(edge+p(12),right,y,26),t.fg,DT_LEFT);
        let date = snap.checked.as_ref().map_or_else(|| "Not checked yet".into(), |date| format!("Last checked: {date}"));
        ink.body(13.0,&date,area(edge+p(12),right,y+26,22),t.dim,DT_LEFT);
        unsafe { glass::fill_rounded_on(g,button,t.accent,if status.busy.is_some(){0.5}else if hot{0.9}else{1.0},p(5)) };
        ink.body(14.0,"Check for updates",button,t.on_accent,DT_CENTER);
        return;
    }
    unsafe { glass::fill_rounded_on(g,r,if hot {t.hover} else {t.card},1.0,p(4)) };
    let x = if narrow { 42 } else { 58 };
    let text = r.left+p(x);
    ink.icon(19.0,icon,RECT {right:text,..r},if part==Part::UpdateOffer{t.accent}else{t.fg},DT_CENTER);
    let toggle = matches!(part,Part::Latest|Part::Radio(_));
    let arrow = !matches!(part,Part::Radio(0)|Part::Latest) && (part != Part::Action("windowsupdate-pause") || narrow);
    let mut right = r.right - p(if arrow { 46 } else { 16 });
    if arrow { ink.icon(11.0,"\u{E76C}",RECT {left:right,..r},t.fg,DT_CENTER); }
    if part == Part::Action("windowsupdate-pause") && !narrow {
        let button = RECT {left:r.right-p(144),right:r.right-p(12),top:cy-p(16),bottom:cy+p(16)};
        unsafe { glass::fill_rounded_on(g,button,t.fg,0.08,p(4)) };
        ink.body(14.0,"Duration",RECT {right:button.right-p(20),..button},t.fg,DT_CENTER);
        ink.icon(14.0,"\u{E787}",RECT {left:button.right-p(40),..button},t.fg,DT_CENTER);
        right = button.left - p(8);
    }
    let mut subtitle = sub.to_string();
    let mut title = name.to_string();
    if part == Part::UpdateOffer {
        let status = wu::state();
        if let Some(f) = status.found.as_ref().and_then(|v| v.first()) {
            title = f.title.clone();
            subtitle = "Review and install".into();
        } else if !status.note.is_empty() { subtitle = status.note; }
    }
    if toggle {
        let value = match part {
            Part::Radio(0) => {
                subtitle = system::DEVICE.with(|(n,_)| format!("Discoverable as “{n}”"));
                bt_on()
            }
            Part::Radio(1) => snap.wifi,
            Part::Radio(2) => hot_on(),
            Part::Radio(3) => air_on(),
            _ => Some(snap.latest)
        };
        let v = value.map(|on| if on {1.0} else {0.0});
        unsafe { glass::switch(g,right,cy,v,t,dpi,false) };
        right -= p(48);
        ink.body(14.0,match value {Some(true)=>"On",Some(false)=>"Off",None=>"—"},RECT {left:right-p(32),right,..r},t.fg,DT_RIGHT);
        right -= p(40);
    }
    if part == Part::Title(BT_PAGE) && !narrow {
        let b = RECT {left:right-p(132),right,top:cy-p(16),bottom:cy+p(16)};
        unsafe { glass::fill_rounded_on(g,b,t.accent,1.0,p(5)) };
        ink.body(14.0,"Add device",b,t.on_accent,DT_CENTER);
        right = b.left-p(10);
    }
    if subtitle.is_empty() {
        ink.body(14.0,&title,RECT {left:text,right,..r},t.fg,DT_LEFT);
    } else {
        ink.body(14.0,&title,RECT {left:text,right,top:cy-p(20),bottom:cy},t.fg,DT_LEFT);
        ink.body(12.5,&subtitle,RECT {left:text,right,top:cy,bottom:cy+p(20)},t.dim,DT_LEFT);
    }
}
