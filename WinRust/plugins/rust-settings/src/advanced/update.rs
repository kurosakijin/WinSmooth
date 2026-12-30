use super::*;
use Setting::*;
pub(super) const KEY:&str=r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
pub(super) const DELIVERY:&str=r"SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config";
pub(super) const INSTALL:&str=r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";
pub(super) const SOURCES:[&str;4]=["Anywhere","PreferStore","Recommendations","StoreOnly"];
const MS_UPDATE:&str="7971f918-a847-4430-9279-4a52d1efe18d";

fn iso(days:u32)->Option<String> {
    use std::time::{SystemTime,UNIX_EPOCH};
    let seconds=SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs()+days as u64*86400;
    let ticks=(seconds+11644473600)*10_000_000;
    let ft=windows::Win32::Foundation::FILETIME{dwLowDateTime:ticks as u32,dwHighDateTime:(ticks>>32) as u32};
    let mut dt=windows::Win32::Foundation::SYSTEMTIME::default();
    unsafe { windows::Win32::System::Time::FileTimeToSystemTime(&ft,&mut dt).ok()?; }
    Some(format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",dt.wYear,dt.wMonth,dt.wDay,dt.wHour,dt.wMinute,dt.wSecond))
}

fn mu(enable:bool)->windows::core::Result<()> {
    use windows::{core::BSTR,Win32::System::{Com::*,UpdateAgent::*}};
    unsafe {
        CoInitializeEx(None,COINIT_MULTITHREADED).ok()?;
        let result=(||{
            let api:IUpdateServiceManager2=CoCreateInstance(&UpdateServiceManager,None,CLSCTX_INPROC_SERVER)?;
            let id=BSTR::from(MS_UPDATE);
            if enable {
                api.AddService2(&id,asfAllowOnlineRegistration.0|asfRegisterServiceWithAU.0,&BSTR::new())?;
            } else {api.RemoveService(&id)?;}
            Ok(())
        })();
        CoUninitialize();
        result
    }
}

pub(super) fn other()->bool {
    sys::subkeys(HKEY_LOCAL_MACHINE,r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Services")
        .iter().any(|id|id.eq_ignore_ascii_case(MS_UPDATE))
}

fn allowed(key:&str,v:u32) -> bool {
    match key {
        "pause"=>matches!(v,0|7|14|21|28|35),
        "products"|"delivery"=>v<=1,
        "source"=>v<SOURCES.len() as u32,
        "ActiveHoursStart"|"ActiveHoursEnd"=>v<=23,
        "SmartActiveHoursState"=>matches!(v,1|2),
        _=>v<=1 && [Metered,Restart,Latest].iter().any(|s|s.machine().is_some_and(|(k,_)|k==key))
    }
}

pub(crate) fn commit(args:&[String])->bool {
    let [key,value]=args else{return false};
    let Ok(v)=value.parse::<u32>() else{return false};
    if !allowed(key,v) {return false;}
    match key.as_str() {
        "pause"=>{
            let (Some(start),Some(end))=(iso(0),iso(v)) else{return false};
            let fields=["PauseUpdatesStartTime","PauseFeatureUpdatesStartTime","PauseQualityUpdatesStartTime",
                "PauseFeatureUpdatesEndTime","PauseQualityUpdatesEndTime","PauseUpdatesExpiryTime"];
            let old=fields.map(|k|sys::string(HKEY_LOCAL_MACHINE,KEY,k));
            let mut ok=true;
            for (i,k) in fields.iter().enumerate() {
                if !sys::set_hklm_string(KEY,k,if i<3 {&start} else {&end}) {
                    for j in 0..i {sys::set_hklm_string(KEY,fields[j],old[j].as_deref().unwrap_or(""));}
                    ok=false;
                    break;
                }
            }
            ok
        }
        "products"=>mu(v!=0).is_ok(),
        "source"=>sys::dword(HKEY_LOCAL_MACHINE,r"SOFTWARE\Policies\Microsoft\Windows Defender\SmartScreen","ConfigureAppInstallControlEnabled").is_none()
            && sys::set_hklm_string(INSTALL,"AicEnabled",SOURCES[v as usize]),
        "delivery"=>sys::dword(HKEY_LOCAL_MACHINE,r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization","DODownloadMode").is_none()
            && sys::set_hklm_dword(DELIVERY,"DODownloadMode",v),
        "ActiveHoursStart"|"ActiveHoursEnd"=>{
            let (a,b)=if key=="ActiveHoursStart" {(v,End.value().unwrap_or(17))} else {(Start.value().unwrap_or(8),v)};
            a<24 && b<24 && (1..=18).contains(&((24+b-a)%24)) && sys::set_hklm_dword(KEY,key,v)
                && sys::set_hklm_dword(KEY,"SmartActiveHoursState",2)
        }
        _=>sys::set_hklm_dword(KEY,key,v)
    }
}

pub(super) fn request(key:&'static str,v:u32) {
    if !allowed(key,v) {return}
    std::thread::spawn(move|| {
        if let Some(ok)=security::run_admin(&["--update-setting".into(),key.into(),v.to_string()]) {
            note(if ok {"Preference saved."} else if key.starts_with("ActiveHours") {
                "Active hours must cover 1 to 18 hours. Check administrator permissions."
            } else {"Windows could not save this preference. Check device policy."}.into());
        }
    });
}

pub(super) fn pause()->Vec<Row> {
    let expiry=sys::string(HKEY_LOCAL_MACHINE,KEY,"PauseUpdatesExpiryTime").unwrap_or_default();
    let paused=iso(0).is_some_and(|now|expiry>now);
    let mut rows=vec![heading("Pause updates")];
    if paused {
        rows.push(info("Paused until",expiry.get(..10).unwrap_or(&expiry)));
        rows.push(Row::Item("Resume updates".into(),"Resume now".into(),Cmd::Advanced(Action::Pause(0))));
    } else {
        for days in [7,14,21,28,35] {
            let Some(end)=iso(days) else{continue};
            rows.push(Row::Item(format!("Pause for {days} days"),end[..10].into(),Cmd::Advanced(Action::Pause(days))));
        }
    }
    rows.push(link("Advanced options","Active hours and restart notifications",54));
    rows
}

pub(super) fn insider()->Vec<Row> {
    let branch=|key,name|sys::string(HKEY_LOCAL_MACHINE,key,name).unwrap_or_else(||"Unavailable".into());
    let ver=r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let flight=r"SOFTWARE\Microsoft\WindowsSelfHost\Applicability";
    vec![heading("Installed build"),info("Version",&branch(ver,"DisplayVersion")),
        info("OS build",&branch(ver,"CurrentBuildNumber")),info("Branch",&branch(ver,"BuildBranch")),
        heading("Windows Insider Program"),info("Flight branch",&branch(flight,"BranchName")),info("Ring",&branch(flight,"Ring")),
        info("Enrollment","Managed by Microsoft"),link("Update history","Recent updates",40)]
}

#[test]
fn bounded_admin_options() {
    assert!(allowed("pause",35) && allowed("ActiveHoursStart",23));
    assert!(!allowed("pause",36) && !allowed("ActiveHoursStart",24) && !allowed("Other",1));
    assert!(iso(0).unwrap()<iso(7).unwrap());
}
