//! Per-user URI handlers for the local Game Bar. Windows owns the user's default selection.
use crate::reg;
use std::path::Path;

const APP: &str = "WinSmooth Game Bar";
const REGISTERED: &str = r"HKCU\Software\RegisteredApplications";
const CAPS: &str = r"Software\WinSmooth\GameBar\Capabilities";
const CLASSES: &str = r"HKCU\Software\Classes";
const OWNER: &str = "WinSmoothGameBar";
const SCHEMES: [(&str,&str,&str);2] = [
    ("ms-gamingoverlay","WinSmooth.GameSession","--game-session"),
    ("ms-gamebar","WinSmooth.GameBar","--gaming"),
];

fn selected(choices: &str, id: &str) -> bool {
    reg::get_text(&format!(r"{choices}\UserChoiceLatest\ProgId"), "ProgId")
        .or_else(|| reg::get_text(&format!(r"{choices}\UserChoice"), "ProgId"))
        .is_some_and(|saved| saved.eq_ignore_ascii_case(id))
}

fn available(scheme: &str, choices: &str, key: &str, old: &str, command: &str) -> bool {
    let open = format!(r"{key}\shell\open\command");
    let ours = reg::get_text(&open, OWNER).as_deref() == Some(command)
        || reg::get_text(&open, "WinSmoothOwner").as_deref() == Some(old);
    let current = reg::get_text(&open, "");
    if ours { return current.as_deref().is_none_or(|v| v == command || v == old); }
    !reg::exists(&format!(r"HKLM\Software\Classes\{scheme}"), None)
        && ["UserChoice","UserChoiceLatest"].iter().all(|n| !reg::exists(&format!(r"{choices}\{n}"),None))
        && reg::subkeys(key).is_empty()
        && reg::values(key).iter().all(|(n,_,_)| n == "URL Protocol")
}

fn update(path: &str, name: &str, value: &str, install: bool) -> Result<bool,u32> {
    let same = reg::get_text(path,name).as_deref() == Some(value);
    if install && !same {
        reg::set_str_err(path,name,value,false)?;
        Ok(true)
    } else if !install && same {
        reg::delete_existing_value(path,name)
    } else { Ok(false) }
}

fn trim(key: &str) {
    if reg::exists(key,None) && reg::subkeys(key).is_empty() && reg::values(key).is_empty() {
        let _ = reg::delete_tree(key);
    }
}

pub fn sync(exe: &Path, install: bool) -> Result<(),u32> {
    if install && !exe.is_file() { return Ok(()); }
    let packages = r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    let xbox = install && reg::subkeys(packages).iter().any(|p| p.starts_with("Microsoft.XboxGamingOverlay_"));
    let caps = format!(r"HKCU\{CAPS}");
    let protocols = format!(r"{caps}\URLAssociations");
    let icon = format!(r#""{}",0"#,exe.display());
    let mut changed = false;
    let mut registered = false;
    for (scheme, id, action) in SCHEMES {
        let key = format!(r"{CLASSES}\{scheme}");
        let prog = format!(r"{CLASSES}\{id}");
        let old = format!(r#""{}" {action}"#,exe.display());
        let command = format!(r#"{old} "%1""#);
        let open = format!(r"{key}\shell\open\command");
        let legacy = reg::get_text(&open,"WinSmoothOwner").as_deref() == Some(&old);
        let choices = format!(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}");
        let manage_scheme = !install || (!xbox && available(scheme,&choices,&key,&old,&command));
        // A surviving Windows default can point to a missing ProgID. Repair only our registration.
        if !manage_scheme && !selected(&choices,id) { continue; }
        registered = true;
        if manage_scheme && legacy {
            let (from,to) = if install { (&old,&command) } else { (&command,&old) };
            let current = reg::get_text(&open,"");
            if current.as_ref() == Some(from) || (install && current.is_none()) {
                changed |= update(&open,"",to,true)?;
            }
        } else if manage_scheme && (install || reg::get_text(&open,OWNER).as_ref() == Some(&command)) {
            if install && !reg::exists(&key,Some("URL Protocol")) {
                changed |= update(&key,OWNER,APP,true)?;
                changed |= update(&key,"URL Protocol","",true)?;
            }
            changed |= update(&open,OWNER,&command,install)?;
            changed |= update(&open,"",&command,install)?;
            if !install {
                for suffix in [r"\shell\open\command",r"\shell\open",r"\shell"] { trim(&format!("{key}{suffix}")); }
                if reg::get_text(&key,OWNER).as_deref() == Some(APP) {
                    if reg::subkeys(&key).is_empty() { changed |= update(&key,"URL Protocol","",false)?; }
                    changed |= update(&key,OWNER,APP,false)?;
                    trim(&key);
                }
            }
        }
        for (suffix,name,value) in [
            ("","",APP),("","URL Protocol",""),("","FriendlyTypeName",APP),
            (r"\DefaultIcon","",icon.as_str()),(r"\shell\open\command","",command.as_str()),
            (r"\Application","ApplicationName",APP),(r"\Application","ApplicationIcon",icon.as_str())
        ] {
            changed |= update(&format!("{prog}{suffix}"),name,value,install)?;
        }
        changed |= update(&protocols,scheme,id,install)?;
        if !install {
            for suffix in [r"\shell\open\command",r"\shell\open",r"\shell"] { trim(&format!("{prog}{suffix}")); }
            trim(&format!(r"{prog}\DefaultIcon"));
            trim(&format!(r"{prog}\Application"));
            trim(&prog);
        }
    }
    if registered {
        changed |= update(&caps,"ApplicationName",APP,install)?;
        changed |= update(&caps,"ApplicationDescription","Local game recording, screenshots and performance",install)?;
        changed |= update(&caps,"ApplicationIcon",&icon,install)?;
        changed |= update(REGISTERED,APP,CAPS,install)?;
        if !install {
            trim(&protocols);
            trim(&caps);
            trim(r"HKCU\Software\WinSmooth\GameBar");
        }
    }
    if changed {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()); }
    }
    Ok(())
}
