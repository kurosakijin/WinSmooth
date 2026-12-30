use super::*;
use std::sync::{Mutex,atomic::{AtomicBool,Ordering}};
use windows::{Devices::Enumeration::{DeviceInformation,DeviceClass},core::HSTRING,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED,RoInitialize,RoUninitialize}};

type Devices=[Option<Vec<String>>;3];
static DEVICES:Mutex<Option<Devices>>=Mutex::new(None);
static SCANNING:AtomicBool=AtomicBool::new(false);

fn list(class:usize)->Option<Vec<String>> {
    let devices=match class {
        0=>DeviceInformation::FindAllAsyncAqsFilter(&HSTRING::from(r#"System.Devices.InterfaceClassGuid:="{6AC27878-A6FA-4155-BA85-F98F491D4F33}" AND System.Devices.InterfaceEnabled:=System.StructuredQueryType.Boolean#True"#)),
        1=>DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::VideoCapture),
        _=>DeviceInformation::FindAllAsyncAqsFilter(&HSTRING::from(r#"System.Devices.InterfaceClassGuid:="{4D1E55B2-F16F-11CF-88CB-001111000030}" AND System.DeviceInterface.Hid.UsagePage:=18"#)),
    }.ok()?.join().ok()?;
    let mut names=(0..devices.Size().ok()?).filter_map(|i|devices.GetAt(i).ok()?.Name().ok().map(|s|s.to_string())).collect::<Vec<_>>();
    names.sort();
    names.dedup();
    Some(names)
}

pub(super) fn scan() {
    if SCANNING.swap(true,Ordering::AcqRel) {return}
    std::thread::spawn(|| {
        let found=unsafe {
            if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                let devices=std::array::from_fn(list);
                RoUninitialize();
                devices
            } else {std::array::from_fn(|_|None)}
        };
        *DEVICES.lock().unwrap()=Some(found);
        SCANNING.store(false,Ordering::Release);
        ping();
    });
}

pub(super) fn rows(id:usize)->Vec<Row> {
    let (index,title)=match id {41=>(0,"Connected portable devices"),42=>(1,"Connected cameras"),_=>(2,"Eye trackers")};
    let mut rows=vec![heading(title)];
    let devices=DEVICES.lock().unwrap();
    if devices.is_none() {scan();}
    match devices.as_ref().map(|d|&d[index]) {
        None=>rows.push(info("Scanning devices…","")),
        Some(None)=>rows.push(info("Device discovery","Unavailable")),
        Some(Some(v)) if v.is_empty()=>rows.push(info("No compatible device detected","")),
        Some(Some(v))=>{
            rows.extend(v.iter().map(|s|info(s,"Connected")));
            if id==52 {rows.push(launch("Eye control","Start eye tracking","EyeControl.exe"));}
        }
    }
    rows.push(Row::Item("Scan for devices".into(),if SCANNING.load(Ordering::Acquire) {"Scanning…"} else {"Refresh"}.into(),Cmd::Advanced(Action::Scan)));
    rows
}

type Handlers=Vec<(String,Vec<String>,bool)>;
static HANDLERS:Mutex<Option<Handlers>>=Mutex::new(None);
static READING:AtomicBool=AtomicBool::new(false);

fn inventory()->Handlers {
    use windows_sys::Win32::System::Registry::HKEY_CLASSES_ROOT as HKCR;
    const PACKAGES:&str=r"Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    let mut out=Vec::new();
    for name in sys::subkeys(HKCR,PACKAGES) {
        let Some(dir)=sys::string_long(HKCR,&format!(r"{PACKAGES}\{name}"),"PackageRootFolder") else {continue};
        let path=std::path::Path::new(&dir);
        if !matches!(path.components().next(),Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(),std::path::Prefix::Disk(_))) || !path.is_absolute() {continue}
        let file=path.join("AppxManifest.xml");
        if file.metadata().is_ok_and(|m|m.len()<=2_097_152) {
            let Ok(xml)=std::fs::read_to_string(file) else {continue};
            let (hosts,actions)=winrust_common::startup::apps::declared_handlers(&xml);
            if actions || !hosts.is_empty() {out.push((name.split('_').next().unwrap_or(&name).to_owned(),hosts,actions));}
        }
    }
    out.sort();
    out.dedup();
    out
}

pub(super) fn handlers(web:bool)->Vec<Row> {
    let mut rows=vec![heading(if web {"Website associations"} else {"Registered app actions"})];
    let cache=HANDLERS.lock().unwrap();
    if let Some(items)=cache.as_ref() {
        for (name,hosts,actions) in items {
            if web {rows.extend(hosts.iter().map(|h|info(h,name)));}
            else if *actions {rows.push(info(name,"Action provider"));}
        }
        if rows.len()==1 {rows.push(info("No matching app registrations",""));}
    } else {
        if !READING.swap(true,Ordering::AcqRel) {
            std::thread::spawn(|| {
                let entries=inventory();
                *HANDLERS.lock().unwrap()=Some(entries);
                READING.store(false,Ordering::Release);
                ping();
            });
        }
        rows.push(info("Reading installed packages…",""));
    }
    rows.push(Row::Item("Scan installed apps".into(),"Refresh".into(),Cmd::Advanced(Action::Recheck)));
    if web {
        for scheme in ["http","https"] {
            let key=format!(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice");
            rows.push(info(&scheme.to_uppercase(),&sys::string(HKEY_CURRENT_USER,&key,"ProgId").unwrap_or_else(||"System default".into())));
        }
        rows.push(link("Default apps","File types and link handlers",6));
    } else {
        rows.push(link("Installed apps","Manage action providers",APPS_PAGE));
    }
    rows
}

pub(super) fn runtime()->String {
    const VERSION:&str=r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [sys::string(HKEY_CURRENT_USER,VERSION,"pv"),
        sys::string(HKEY_LOCAL_MACHINE,&VERSION.replacen("SOFTWARE",r"SOFTWARE\WOW6432Node",1),"pv"),
        sys::string(HKEY_LOCAL_MACHINE,VERSION,"pv")].into_iter().flatten()
        .find(|v| !v.is_empty() && v!="0.0.0.0").unwrap_or_else(||"Not detected".into())
}

pub(super) fn recheck() {
    if !READING.load(Ordering::Acquire) {
        *HANDLERS.lock().unwrap()=None;
        ping();
    }
}

pub(super) fn access(title:&str,key:&'static str)->Row {
    let path=format!(r"{}\{key}",catalog::CONSENT);
    let current=sys::string(HKEY_CURRENT_USER,&path,"Value").unwrap_or_else(||"System default".into());
    Row::Item(title.into(),current,Cmd::Advanced(Action::Permission(key)))
}

pub(super) fn permission(key:&'static str) {
    if !matches!(key,"webcam"|"microphone"|"location"|"userNotificationListener"|"userAccountInformation"|
        "contacts"|"appointments"|"email"|"chat"|"documentsLibrary"|"picturesLibrary"|"videosLibrary"|"broadFileSystemAccess") {return}
    let path=format!(r"{}\{key}",catalog::CONSENT);
    let current=sys::string(HKEY_CURRENT_USER,&path,"Value");
    let name=match key {"webcam"=>"camera","userNotificationListener"=>"notifications","userAccountInformation"=>"account information",
        "appointments"=>"calendar","chat"=>"messaging","documentsLibrary"=>"documents","picturesLibrary"=>"pictures",
        "videosLibrary"=>"videos","broadFileSystemAccess"=>"file system",other=>other};
    if sys::string(HKEY_LOCAL_MACHINE,&path,"Value").as_deref()==Some("Deny") {
        note("Access is disabled for this device.".into());
        return;
    }
    let (verb,choice)=if current.as_deref()==Some("Deny") {("Allow","Allow")} else {("Deny","Deny")};
    let prompt=format!("{verb} {name} access for apps on this Windows account?\n\nThis applies to apps that respect Windows permissions. Device policy takes precedence.");
    let owner=MAIN.load(Ordering::Relaxed) as HWND;
    if unsafe {MessageBoxW(owner,wide(&prompt).as_ptr(),wide("App permissions").as_ptr(),MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION)}!=IDYES {return}
    if sys::set_hkcu_string(&path,"Value",choice) && sys::string(HKEY_CURRENT_USER,&path,"Value").as_deref()==Some(choice) {
        note("Permission saved. Running apps may need to reopen.".into());
    } else {note("Windows could not update this permission.".into());}
}

pub(super) fn connection(kind:u32) {
    use windows_sys::Win32::NetworkManagement::Rras::*;
    if ![RASEDFLAG_NewPhoneEntry,RASEDFLAG_NewBroadbandEntry,RASEDFLAG_NewTunnelEntry].contains(&kind) {return}
    unsafe {
        let mut dlg:RASENTRYDLGW=std::mem::zeroed();
        dlg.dwSize=size_of::<RASENTRYDLGW>() as u32;
        dlg.hwndOwner=MAIN.load(Ordering::Relaxed) as HWND;
        dlg.dwFlags=kind|RASEDFLAG_NewEntry;
        if RasEntryDlgW(null(),null(),&mut dlg)!=0 {ping();}
        else if dlg.dwError!=0 {note(ext::ras_error(dlg.dwError));}
    }
}
