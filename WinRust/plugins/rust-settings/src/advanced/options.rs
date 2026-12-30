use super::*;
use windows_sys::Win32::UI::Accessibility::{HIGHCONTRASTW,HCF_HIGHCONTRASTON,HCF_HOTKEYACTIVE};
use Setting::*;
use crate::encoding::{BUFFER, PLAY, TONE};

const MAG: &str = r"Software\Microsoft\ScreenMagnifier";
const CURSOR: &str = r"Control Panel\Cursors";
const COLOR: &str = r"Software\Microsoft\ColorFiltering";
const CAP: &str = r"Software\Microsoft\Windows\CurrentVersion\ClosedCaptioning";
const VOICE: &str = r"Software\Microsoft\Narrator\NoRoam";
const CDP: &str = r"Software\Microsoft\Windows\CurrentVersion\CDP";

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Setting {
    Text, Pointer, Trails, Sonar, Touch, Zoom, Step, View, Filters, Filter, Contrast, ContrastKey,
    VoiceSpeed, VoiceVolume, CaptionSize, CaptionColor, CaptionBg, Opacity,
    Latest, Other, Delivery, AppSource, Metered, Restart, Start, End, Smart, Share, Buffer, Tone,
}

fn spi(op: u32, param: u32, data: *mut std::ffi::c_void, write: bool) -> bool {
    unsafe { SystemParametersInfoW(op,param,data,if write {SPIF_UPDATEINIFILE|SPIF_SENDCHANGE} else {0})!=0 }
}

fn contrast(mask:u32, target:Option<u32>) -> Option<u32> {
    let mut c:HIGHCONTRASTW=unsafe { std::mem::zeroed() };
    c.cbSize=size_of::<HIGHCONTRASTW>() as u32;
    if !spi(SPI_GETHIGHCONTRAST,c.cbSize,(&raw mut c).cast(),false) { return None; }
    if let Some(v)=target {
        c.dwFlags=(c.dwFlags & !mask) | if v!=0 { mask } else {0};
        if !spi(SPI_SETHIGHCONTRAST,c.cbSize,(&raw mut c).cast(),true) {return None}
    }
    Some((c.dwFlags & mask != 0) as u32)
}

impl Setting {
    fn path(self) -> Option<(&'static str,&'static str,u32)> {
        Some(match self {
            Text=>(r"Software\Microsoft\Accessibility","TextScaleFactor",100),
            Pointer=>(CURSOR,"CursorBaseSize",32),
            Touch=>(CURSOR,"ContactVisualization",1),
            Step=>(MAG,"ZoomIncrement",100), Zoom=>(MAG,"Magnification",200),
            View=>(MAG,"MagnificationMode",2),
            Filters=>(COLOR,"Active",0), Filter=>(COLOR,"FilterType",0),
            VoiceSpeed=>(VOICE,"SpeechSpeed",10), VoiceVolume=>(VOICE,"SpeechVolume",100),
            CaptionSize=>(CAP,"CaptionSize",2),CaptionColor=>(CAP,"CaptionColor",1),
            CaptionBg=>(CAP,"BackgroundColor",2),Opacity=>(CAP,"BackgroundOpacity",2),
            Share=>(CDP,"RomeSdkChannelUserAuthzPolicy",0),
            Buffer=>(PLAY,"Buffer",15), Tone=>(PLAY,"Tone",0),
            _=>return None,
        })
    }
    pub(super) fn machine(self) -> Option<(&'static str,u32)> {
        Some(match self {
            Latest=>("IsContinuousInnovationOptedIn",0),
            Metered=>("AllowAutoWindowsUpdateDownloadOverMeteredNetwork",0),
            Restart=>("RestartNotificationsAllowed2",0),
            Start=>("ActiveHoursStart",8), End=>("ActiveHoursEnd",17), Smart=>("SmartActiveHoursState",1),
            _=>return None
        })
    }
    pub(crate) fn icon(self)->&'static str {
        match self {
            Latest=>"\u{E789}", Other=>"\u{E8B2}", Metered|Delivery=>"\u{E774}", Restart=>"\u{EA8F}",
            Start|End|Smart=>"\u{E823}", AppSource=>"\u{E719}",
            Filter|CaptionColor|CaptionBg|Tone=>"\u{E790}",Contrast|Opacity=>"\u{E793}",
            Buffer=>"\u{E896}",VoiceSpeed=>"\u{EC4A}",VoiceVolume=>"\u{E767}",
            Zoom|Step=>"\u{E8A3}",View=>"\u{E7F4}",Sonar|Trails|Pointer=>"\u{E7C9}",
            Text|CaptionSize=>"\u{E8D2}",Touch=>"\u{E815}",ContrastKey=>"\u{E765}",
            Share=>"\u{E72D}",Filters=>"\u{E7B3}",
        }
    }
    pub(super) fn value(self) -> Option<u32> {
        if let Some((name,default))=self.machine() {
            return Some(sys::dword(HKEY_LOCAL_MACHINE,update::KEY,name).unwrap_or(default));
        }
        match self {
            Delivery=>Some(sys::dword(HKEY_LOCAL_MACHINE,update::DELIVERY,"DODownloadMode").unwrap_or(1)),
            AppSource=> {
                let raw=sys::string(HKEY_LOCAL_MACHINE,update::INSTALL,"AicEnabled").unwrap_or_else(||"Anywhere".into());
                update::SOURCES.iter().position(|s|s.eq_ignore_ascii_case(&raw)).map(|i|i as u32)
            }
            Other=>Some(update::other() as u32),
            Contrast=>contrast(HCF_HIGHCONTRASTON,None),
            ContrastKey=>contrast(HCF_HOTKEYACTIVE,None),
            Trails | Sonar=>{
                let mut v=0u32;
                spi(if self==Trails {SPI_GETMOUSETRAILS} else {SPI_GETMOUSESONAR},0,(&raw mut v).cast(),false).then_some(v)
            }
            _=>{
                let (path,key,default)=self.path()?;
                Some(sys::dword(HKEY_CURRENT_USER,path,key).unwrap_or(default))
            }
        }
    }
    fn items(self) -> Vec<(u32,String)> {
        let names=|list:&[&str]| list.iter().enumerate().map(|(i,v)|(i as u32,v.to_string())).collect();
        let percent=|list:&[u32]| list.iter().map(|n|(*n,format!("{n}%"))).collect();
        match self {
            Text=>percent(&[100,105,110,115,120,125,130,140,150,160,175,185,200,215,225]),
            Pointer=>(1..=15).map(|n|(16+16*n,n.to_string())).collect(),
            Trails=>[0,2,3,4,5,6,7].into_iter().map(|n|(n,if n==0 {"Off".into()} else {n.to_string()})).collect(),
            Touch=>names(&["Off","Standard","Darker and larger"]),
            Step=>percent(&[5,10,25,50,100,150,200,400]),
            Zoom=>percent(&[100,125,150,175,200,250,300,400,500,600,800,1000,1200,1600]),
            View=>vec![(1,"Docked".into()),(2,"Full screen".into()),(3,"Lens".into())],
            Filter=>names(&["Grayscale","Inverted","Grayscale inverted","Deuteranopia","Protanopia","Tritanopia"]),
            VoiceSpeed=>(0u32..=20).map(|n|(n,n.to_string())).collect(),
            VoiceVolume=>percent(&[0,10,20,30,40,50,60,70,80,90,100]),
            CaptionSize=>names(&["Default","50%","100%","150%","200%"]),
            CaptionColor|CaptionBg=>names(&["Default","White","Black","Red","Green","Blue","Yellow","Magenta","Cyan"]),
            Opacity=>names(&["Default","100%","75%","25%","Transparent"]),
            Start|End=>(0..24).map(|n|(n,format!("{n:02}:00"))).collect(),
            Smart=>vec![(1,"Automatically".into()),(2,"Manually".into())],
            Delivery=>names(&["Microsoft only","Devices on my local network"]),
            AppSource=>names(&["Anywhere","Suggest Store apps","Warn before installing","Store only"]),
            Share=>names(&["Off","My devices only","Everyone nearby"]),
            Buffer=>BUFFER.iter().map(|n|(*n,format!("{n} seconds"))).collect(),
            Tone=>names(TONE),
            _=>names(&["Off","On"]),
        }
    }
    pub(crate) fn choices(self) -> (Vec<String>,Option<usize>) {
        let v=self.items();
        let selected=self.value().and_then(|n|v.iter().position(|(k,_)| *k==n));
        (v.into_iter().map(|(_,s)|s).collect(),selected)
    }
    pub(super) fn text(self) -> String {
        let (items,idx)=self.choices();
        idx.map_or_else(||"Custom".into(),|i|items[i].clone())
    }
}

pub(crate) fn toggle(s:Setting) {
    if let Some(v)=s.value() { apply(s,(v==0) as usize); }
}

pub(crate) fn apply(s:Setting,i:usize) {
    let Some((v,_))=s.items().get(i).cloned() else {return};
    if s==Delivery {update::request("delivery",v);return;}
    if s==AppSource {update::request("source",v);return;}
    if s==Other {update::request("products",v);return;}
    if let Some((name,_))=s.machine() {
        update::request(name,v);
        return;
    }
    let ok=match s {
        Contrast|ContrastKey=>contrast(if s==Contrast {HCF_HIGHCONTRASTON} else {HCF_HOTKEYACTIVE},Some(v)).is_some(),
        Trails=>spi(SPI_SETMOUSETRAILS,v,null_mut(),true),
        Sonar=>spi(SPI_SETMOUSESONAR,0,v as usize as _,true),
        _=>{
            let Some((path,name,_))=s.path() else {return};
            if s==Touch {
                let mut mode=v;
                if !spi(SPI_SETCONTACTVISUALIZATION,size_of::<u32>() as u32,(&raw mut mode).cast(),true) {
                    note("Windows could not change the touch indicator.".into());
                    return;
                }
            }
            let saved=sys::set_hkcu_dword(path,name,v);
            if saved {
                let key=wide(if s==Text {"Accessibility"} else {path});
                std::thread::spawn(move||unsafe { SendMessageTimeoutW(HWND_BROADCAST,WM_SETTINGCHANGE,0,key.as_ptr() as isize,SMTO_ABORTIFHUNG,100,null_mut()); });
                if s==Pointer {spi(SPI_SETCURSORS,0,null_mut(),true);}
            }
            saved
        }
    };
    if !ok {note("Windows could not apply this setting.".into());}
    else if matches!(s,Zoom|View|Step|VoiceSpeed|VoiceVolume|Filter|Filters|Text|CaptionColor|CaptionSize|CaptionBg|Opacity) {
        note("Saved. Some apps read this setting when they next start.".into());
    } else {ping();}
}
