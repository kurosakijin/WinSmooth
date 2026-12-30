use super::{*,canvas::*};
use crate::style::pal;

pub(super) fn draw(h:HWND,dc:HDC,rc:RECT,l:&mut Library) {
    let s=|v|scale(h,v);
    let c=pal();
    let (w,b)=(rc.right,rc.bottom);
    let sidebar=if w<s(710) {s(54)} else {s(205)};
    let compact=sidebar<s(80);
    let start=sidebar+s(25);
    let end=w-s(24);
    let inner=mix(c.bg,c.text,4);
    fill(dc,rc,c.bg,0);
    fill(dc,rect(sidebar,0,w-sidebar,b+s(10)),inner,s(9));
    l.hits.clear();
    let hot=l.hover;
    let fade=|a| super::FADE.with_borrow(|f|(f.amount(a,hot==a)*100.).round() as u32);
    let mut button=|action:Action,r:RECT,icon:&str,name:&str,selected:bool| {
        l.hits.push((r,action));
        let amount=fade(action);
        if selected || amount>0 {fill(dc,r,if selected {mix(c.active,c.text,amount/20)}else{mix(c.bg,c.hover,amount)},s(5));}
        if selected {fill(dc,rect(r.left,r.top+s(9),s(3),r.bottom-r.top-s(18)),c.accent,s(2));}
        let square=r.bottom-r.top;
        glyph(dc,rect(r.left,r.top,square,square),icon,if selected {c.accent}else{c.text},s(16));
        text(dc,RECT{left:r.left+square+s(3),right:r.right-s(5),..r},name,c.text,s(14),400,DT_LEFT);
    };
    let mut y=s(12);
    if l.back {
        button(Action::Back,rect(s(8),y,sidebar-s(16),s(37)),"\u{E72B}",if l.kind==Kind::Photo {"Back to photo"}else{"Now playing"},false);
        y+=s(49);
    }
    let photos=l.kind==Kind::Photo;
    if !photos {
        for (kind,icon,name) in [(Kind::Music,"\u{E8D6}","Music library"),(Kind::Video,"\u{E714}","Video library")] {
            button(Action::Tab(kind),rect(s(8),y,sidebar-s(16),s(37)),icon,name,l.kind==kind && l.filter==Action::All);
            y+=s(41);
        }
    } else {
        button(Action::All,rect(s(8),y,sidebar-s(16),s(37)),"\u{E91B}","Gallery",l.filter==Action::All);
        y+=s(41);
    }
    button(Action::Favourites,rect(s(8),y,sidebar-s(16),s(37)),"\u{EB51}","Favorites",l.filter==Action::Favourites);
    y+=s(52);
    fill(dc,rect(s(15),y,sidebar-s(30),1),c.line,0);
    y+=s(16);
    if !compact {text(dc,rect(s(20),y,sidebar-s(32),s(24)),"Folders",c.dim,s(13),600,0);y+=s(32);}
    button(Action::Add,rect(s(8),y,sidebar-s(16),s(37)),"\u{E8F4}","Add folder",false);
    y+=s(41);
    for (i,path) in l.roots.iter().enumerate() {
        if y+s(37)>b {break;}
        button(Action::Folder(i),rect(s(8),y,sidebar-s(16),s(37)),"\u{E8B7}",&path.file_name().unwrap_or_default().to_string_lossy(),l.filter==Action::Folder(i));
        y+=s(40);
    }
    let sw=(end-start-s(174)).min(s(476));
    let field=rect(start,s(18),sw,s(34));
    fill(dc,field,mix(inner,c.text,7),s(6));
    fill(dc,rect(start+s(2),s(50),sw-s(4),s(2)),if l.search {c.accent}else{c.line},s(1));
    glyph(dc,rect(start,s(18),s(35),s(34)),"\u{E721}",c.dim,s(15));
    let query=if l.query.is_empty() && !l.search {"Search"} else {&l.query};
    text(dc,rect(start+s(37),s(18),sw-s(42),s(34)),query,if l.search || !l.query.is_empty(){c.text}else{c.dim},s(14),400,0);
    if l.search {fill(dc,rect(start+s(36)+(l.query.chars().count() as i32*s(7)).min(sw-s(44)),s(26),1,s(18)),c.accent,0);}
    button(Action::Reload,rect(end-s(152),s(18),s(34),s(34)),"\u{E72C}","",false);
    let open=rect(end-s(108),s(18),s(108),s(34));
    fill(dc,open,mix(c.accent,inner,fade(Action::Open)*14/100),s(6));
    glyph(dc,rect(open.left+s(6),open.top,s(30),s(34)),"\u{E8E5}",contrast(c.accent),s(15));
    text(dc,RECT{left:open.left+s(37),..open},"Open file",contrast(c.accent),s(14),600,0);
    let heading=match l.filter {
        Action::Favourites=>"Favorites",
        Action::Folder(i)=>l.roots[i].file_name().and_then(|v|v.to_str()).unwrap_or("Folder"),
        _=>match l.kind {Kind::Music=>"Music library",Kind::Video=>"Video library",Kind::Photo=>"Gallery"},
    };
    text(dc,rect(start,s(66),end-start-s(145),s(43)),l.selected.as_deref().unwrap_or(heading),c.text,s(27),600,0);
    button(Action::Sort,rect(end-s(125),s(74),s(125),s(33)),"\u{E8CB}",if l.latest {"Modified"}else{"Name"},false);
    if l.kind==Kind::Music && end-start>s(338) {
        for (j,title) in ["Songs","Albums","Artists"].into_iter().enumerate() {
            let x=start+s(j as i32*83);
            let r=rect(x,s(109),s(77),s(31));
            let amount=fade(Action::Group(j as u8));
            if amount>0 {fill(dc,r,mix(inner,c.hover,amount),s(5));}
            text(dc,r,title,c.text,s(14),if l.group==j as u8{600}else{400},DT_CENTER);
            if l.group==j as u8 {fill(dc,rect(x+s(22),s(139),s(33),s(3)),c.accent,s(1));}
            l.hits.push((r,Action::Group(j as u8)));
        }
    }
    l.hits.extend([(field,Action::Search),(open,Action::Open)]);
    let count=l.shown.len();
    let grouped=l.group!=0 && l.selected.is_none();
    let summary=if l.rx.is_some() {format!("Finding files…   {count}")}else{
        let unit=match l.kind {Kind::Music if grouped && l.group==1=>"album",Kind::Music if grouped=>"artist",Kind::Music=>"song",Kind::Video=>"video",Kind::Photo=>"photo"};
        format!("{count} {unit}{}",if count==1{""}else{"s"})
    };
    let offset=if l.kind==Kind::Music && end-start>s(338){s(260)}else{0};
    text(dc,rect(start+offset,s(113),end-start-offset,s(24)),&summary,c.dim,s(13),400,if offset>0{DT_RIGHT}else{0});
    let top=s(149);
    let area=b-top;
    if area<=0 || end<=start {return;}
    if count==0 {
        let x=(start+end)/2;
        let y=top+(area/2-s(97)).max(0);
        glyph(dc,rect(x-s(40),y,s(80),s(76)),match l.kind {Kind::Photo=>"\u{EB9F}",Kind::Music=>"\u{E8D6}",Kind::Video=>"\u{E714}"},c.accent,s(52));
        let message=if l.rx.is_some() {"Finding files…"} else if !l.query.is_empty() {"No results"} else if l.filter==Action::Favourites {"No favorites yet"} else {"Add a folder to get started"};
        text(dc,rect(start,y+s(78),end-start,s(38)),message,c.text,s(19),600,DT_CENTER);
        let add=rect(x-s(66),y+s(132),s(132),s(36));
        fill(dc,add,mix(c.hover,c.active,fade(Action::Add)),s(7));
        text(dc,add,"Add folder",c.text,s(14),500,DT_CENTER);
        l.hits.push((add,Action::Add));
        return;
    }
    let music=l.kind==Kind::Music && !grouped;
    let gap=if photos {s(5)} else {s(14)};
    let cols=if music {1}else{((end-start+gap)/s(if photos {154} else {218})).max(1)};
    let width=(end-start+gap)/cols-gap;
    let height=if music {s(58)} else if grouped {width+s(39)}else if photos {width} else {width*9/16+s(46)};
    let stride=height+if music {s(3)}else{gap};
    l.height=((count as i32+cols-1)/cols*stride+s(12)-area).max(0);
    l.scroll=l.scroll.clamp(0,l.height);
    let saved=unsafe{let save=SaveDC(dc);IntersectClipRect(dc,start,top,w,b);save};
    for k in l.scroll/stride*cols..count as i32 {
        let y=top+k/cols*stride-l.scroll;
        if y>=b {break;}
        let x=start+k%cols*(width+gap);
        let i=l.shown[k as usize];
        let it=&l.items[i];
        let row=rect(x,y,width,height);
        let fav=l.fav.contains(&it.path);
        let action=if grouped {Action::SelectGroup(i)}else{Action::Play(i)};
        let active=hot==action||hot==Action::Star(i);
        let art=if music {rect(x+s(8),y+s(5),s(48),s(48))}else if photos {row}else if grouped {rect(x,y,width,width)}else{rect(x,y,width,width*9/16)};
        let amount=fade(action).max(fade(Action::Star(i)));
        if music || amount>0 {fill(dc,row,mix(if music {mix(inner,c.text,3)}else{inner},c.hover,amount),s(7));}
        if !thumb::draw(h,dc,&it.path,art,s(5)) {
            fill(dc,art,mix(inner,c.accent,9+(i as u32%5)*3),s(5));
            glyph(dc,art,if music {"\u{E8D6}"}else if photos {"\u{EB9F}"}else{"\u{E768}"},c.accent,s(if music {22}else{34}));
        }
        if !photos {
            let name=if music {rect(x+s(71),y,width-s(162),height)}else{rect(x,y+art.bottom-art.top+s(4),width,s(30))};
            let label=if grouped {it.group(l.group)}else{&it.name};
            let detail=if music { [it.artist.as_str(),it.album.as_str()].into_iter().filter(|t|!t.is_empty()).collect::<Vec<_>>().join("  •  ") }else{String::new()};
            if detail.is_empty() {text(dc,name,label,c.text,s(14),500,0);}
            else {
                text(dc,RECT{bottom:name.top+s(32),..name},label,c.text,s(14),600,0);
                text(dc,RECT{top:name.top+s(27),..name},&detail,c.dim,s(12),400,0);
            }
            if music {text(dc,rect(x+width-s(91),y,s(48),height),&it.path.extension().unwrap_or_default().to_string_lossy().to_uppercase(),c.dim,s(12),400,0);}
        }
        let star=rect(x+width-s(37),y+if music {s(14)}else{s(7)},s(30),s(30));
        l.hits.push((RECT{top:row.top.max(top),..row},action));
        if !grouped && (active || fav || music) {
            if !music || hot==Action::Star(i) {fill(dc,star,mix(c.bg,c.active,fade(Action::Star(i))),s(15));}
            glyph(dc,star,if fav {"\u{EB52}"}else{"\u{EB51}"},if fav {c.accent}else{c.text},s(15));
            l.hits.push((RECT{top:star.top.max(top),..star},Action::Star(i)));
        }
    }
    if l.height>0 {
        let knob=(area*area/(area+l.height)).max(s(24));
        let y=(area-knob) as i64*l.scroll as i64/l.height as i64;
        fill(dc,rect(w-s(9),top+y as i32,s(4),knob),c.dim,s(2));
    }
    unsafe{RestoreDC(dc,saved);}
}
