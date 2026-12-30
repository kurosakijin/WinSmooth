use crate::{cur_dir, menu, recycle, selected, share, t, ui, w, warn};
use std::{env, fs, os::windows::{fs::{MetadataExt, OpenOptionsExt},io::AsRawHandle}, path::{Path,PathBuf}, ptr};
use windows_sys::Win32::{Foundation::*,Storage::{CloudFilters::*,FileSystem::*},UI::WindowsAndMessaging::*};
use winrust_common::reg;

const KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SyncRootManager";

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

fn registered() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(sid) = recycle::user_sid() {
        for id in reg::subkeys(KEY) {
            let key = format!(r"{KEY}\{id}\UserSyncRoots");
            if let Some(root) = reg::get_text(&key,&sid) {
                let path = PathBuf::from(root);
                if super::tickets::destination(&path) && path.is_dir() && !out.iter().any(|p: &PathBuf| same(p,&path)) {
                    out.push(path);
                }
            }
        }
    }
    out
}

pub(crate) fn places() -> Vec<(String,PathBuf)> {
    let mut places = Vec::new();
    let hidden = ui::onedrive_hidden();
    let mut roots = registered();
    for path in [ui::onedrive(),env::var_os("OneDriveCommercial").map(PathBuf::from),env::var_os("OneDriveConsumer").map(PathBuf::from)].into_iter().flatten() {
        if super::tickets::destination(&path) && path.is_dir() && !roots.iter().any(|r| same(r,&path)) { roots.push(path); }
    }
    for path in roots {
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else { continue };
        if hidden && (name.to_lowercase().starts_with("onedrive") || ui::onedrive().is_some_and(|p| same(&p,&path))) { continue; }
        places.push((name.to_string(),path));
    }
    places
}

fn inside(path: &Path, roots: &[PathBuf]) -> bool {
    path.ancestors().any(|p| roots.iter().any(|r| same(r,p)))
}

fn state(attrs: u32) -> &'static str {
    if attrs & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN) != 0 {
        t!("Только в сети","Online only")
    } else if attrs & FILE_ATTRIBUTE_PINNED != 0 { t!("Доступно автономно","Always available") }
    else { t!("На устройстве","Available locally") }
}

fn pin(path: &Path, keep: bool) -> Result<(),String> {
    let file = fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path).map_err(|e| e.to_string())?;
    let folder = file.metadata().map_err(|e| e.to_string())?.is_dir();
    let flags = if folder { CF_SET_PIN_FLAG_RECURSE } else { 0 };
    let state = if keep { CF_PIN_STATE_PINNED } else { CF_PIN_STATE_UNPINNED };
    let hr = unsafe { CfSetPinState(file.as_raw_handle(),state,flags,ptr::null_mut()) };
    if hr < 0 { return Err(format!("Cloud provider could not change availability (0x{hr:08X})")); }
    Ok(())
}

pub(super) fn show(owner: HWND) {
    let mut paths = selected().2;
    if paths.is_empty() { paths.push(cur_dir()); }
    let roots = registered();
    let valid = paths.iter().all(|p| super::tickets::destination(p) && inside(p,&roots));
    let provider = valid.then(|| share::cloud::running(&paths[0])).flatten()
        .filter(|_| roots.iter().any(|root| paths.iter().all(|p| p.ancestors().any(|a| same(a,root)))));
    let places = places();
    if !valid && places.is_empty() {
        warn(owner,t!("Нет папок синхронизации. Подключите облачный клиент.","No sync folders found. Sign in to your cloud sync client first."));
        return;
    }
    let code = unsafe {
        let m = CreatePopupMenu();
        for (i,(name,_)) in places.iter().enumerate() {
            menu::item(m,i+10,"\u{E753}",name,false);
        }
        if valid {
            let label = if paths.len() == 1 {
                fs::symlink_metadata(&paths[0]).map(|md| state(md.file_attributes()).to_string()).unwrap_or_default()
            } else { format!("{} items",paths.len()) };
            let status = provider.as_deref().unwrap_or("Sync provider offline");
            menu::item(m,1,"\u{E946}",&format!("{status}  ·  {label}"),false);
            if provider.is_some() {
                menu::item(m,2,"\u{E73E}",t!("Всегда хранить на устройстве","Always keep on this device"),false);
                menu::item(m,3,"\u{E753}",t!("Разрешить хранение в облаке","Allow online-only storage"),false);
            }
        }
        menu::track(owner,m)
    };
    if code >= 10 {
        if let Some((_,p)) = places.get(code as usize-10) { crate::open_path(owner,p.clone()); }
    } else if code == 1 {
        let summary = paths.iter().take(10).map(|p| {
            let text = fs::symlink_metadata(p).map(|md| state(md.file_attributes())).unwrap_or("Unavailable");
            format!("{}  ·  {text}",p.display())
        }).collect::<Vec<_>>().join("\n");
        unsafe { MessageBoxW(owner,w(&summary).as_ptr(),w("Cloud files").as_ptr(),MB_ICONINFORMATION); }
    } else if matches!(code,2 | 3) && provider.is_some() {
        if paths.iter().any(|p| p.is_dir()) && unsafe {
            MessageBoxW(owner,w("Apply to these folders and all their contents?").as_ptr(),w("Cloud files").as_ptr(),
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) != IDYES
        } { return; }
        let h = owner as isize;
        std::thread::spawn(move || {
            for path in paths {
                if let Err(error) = pin(&path,code == 2) {
                    warn(h as HWND,&format!("{}\n{error}",path.display()));
                    break;
                }
            }
        });
    }
}

#[test]
fn sync_boundaries() {
    let roots = [PathBuf::from(r"C:\Sync")];
    assert!(inside(Path::new(r"c:\sync\file.txt"),&roots));
    assert!(!inside(Path::new(r"c:\sync2\file.txt"),&roots));
    assert_ne!(state(FILE_ATTRIBUTE_PINNED),state(FILE_ATTRIBUTE_OFFLINE));
}
