use super::{Item,Kind};
use std::{fs,os::windows::fs::MetadataExt,path::{Path,PathBuf},sync::mpsc::Sender};
use windows::Win32::{System::Com::CoTaskMemFree,UI::Shell::*};

pub(super) fn root(kind: Kind) -> PathBuf {
    let (id,name) = match kind {
        Kind::Photo => (&FOLDERID_Pictures,"Pictures"),
        Kind::Video => (&FOLDERID_Videos,"Videos"),
        Kind::Music => (&FOLDERID_Music,"Music"),
    };
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(id,KF_FLAG_DONT_VERIFY,None) {
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0.cast()));
            if let Some(s) = s {return PathBuf::from(s);}
        }
    }
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(name)
}

pub(super) fn pick(owner: isize, dir: bool) -> Option<PathBuf> {
    use windows::Win32::{System::Com::{CoCreateInstance,CLSCTX_INPROC_SERVER},Foundation::HWND};
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog,None,CLSCTX_INPROC_SERVER).ok()?;
        let opts = if dir { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST };
        dlg.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR).ok()?;
        dlg.Show(Some(HWND(owner as _))).ok()?;
        let path = dlg.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = path.to_string().ok();
        CoTaskMemFree(Some(path.0.cast()));
        s.map(PathBuf::from)
    }
}

pub(super) fn storage(kind: Kind, name: &str) -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WinSmooth/Media");
    fs::create_dir_all(&base).ok()?;
    Some(base.join(format!("{kind:?}-{name}.txt")))
}

pub(super) fn read(kind: Kind, name: &str) -> Vec<PathBuf> {
    storage(kind,name).and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default()
        .lines().map(PathBuf::from).filter(|p| p.is_absolute()).collect()
}

pub(super) fn save(kind: Kind, name: &str, paths: &[PathBuf]) {
    if let Some(file) = storage(kind,name) {
        let data = paths.iter().filter_map(|p| p.to_str()).collect::<Vec<_>>().join("\n");
        let _ = fs::write(file,data);
    }
}

fn allowed(kind: Kind, p: &Path) -> bool {
    use crate::media_formats::{matches,VIDEO,AUDIO};
    match kind {
        Kind::Photo => matches(p,&crate::assoc::PV_EXTS),
        Kind::Music => matches(p,AUDIO),
        Kind::Video => matches(p,VIDEO),
    }
}

fn music_info(path:&Path)->Option<(String,String,String)>{
    use windows::{core::{GUID,PCWSTR},Win32::Foundation::PROPERTYKEY};
    unsafe {
        let file=super::wide(&path.to_string_lossy());
        let item:IShellItem2=SHCreateItemFromParsingName(PCWSTR(file.as_ptr()),None).ok()?;
        let get=|id,pid|{
            let key=PROPERTYKEY{fmtid:GUID::from_u128(id),pid};
            let ptr=item.GetString(&key).ok()?;
            let value=ptr.to_string().ok();
            CoTaskMemFree(Some(ptr.0.cast()));
            value.filter(|s|!s.is_empty())
        };
        let tag=0x56a3372e_ce9c_11d2_9f0e_006097c686f6;
        let artist=get(0xfd122953_fa93_4ef7_92c3_04c946b2f7c8,100).or_else(||get(tag,13)).unwrap_or_default();
        let album=get(tag,4).unwrap_or_default();
        let title=get(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9,2).unwrap_or_default();
        Some((artist,album,title))
    }
}

pub(super) fn start(kind: Kind, roots: Vec<PathBuf>, tx: Sender<Vec<Item>>) {
    std::thread::spawn(move || {
        use windows::Win32::System::Com::*;
        struct Guard(bool);
        impl Drop for Guard {fn drop(&mut self){if self.0{unsafe{CoUninitialize();}}}}
        let _guard=Guard(unsafe{ CoInitializeEx(None,COINIT_APARTMENTTHREADED).is_ok() });
        let mut dirs: Vec<_> = roots.into_iter().map(|dir| (dir,0)).collect();
        let mut chunk = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut last = std::time::Instant::now();
        while let Some((dir,depth)) = dirs.pop() {
            if !seen.insert(dir.clone()) { continue; }
            let Ok(entries) = fs::read_dir(dir) else { continue };
            for entry in entries.flatten() {
                let Ok(md) = entry.metadata() else { continue };
                let attrs = md.file_attributes();
                if attrs & 6 != 0 { continue; }
                let path = entry.path();
                if md.is_dir() {
                    if depth < 24 && attrs & 0x400 == 0 { dirs.push((path,depth+1)); }
                } else if md.is_file() && allowed(kind,&path) {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    let modified = md.last_write_time();
                    let (artist,album,title)=if kind==Kind::Music && attrs&(0x1000|0x40000|0x400000)==0 {
                        music_info(&path).unwrap_or_default()
                    }else{Default::default()};
                    chunk.push(Item {name:if title.is_empty(){name}else{title},path,modified,artist,album});
                }
                if chunk.len() >= 1500 || last.elapsed().as_millis() > 200 {
                    if tx.send(std::mem::take(&mut chunk)).is_err() { return; }
                    last = std::time::Instant::now();
                }
            }
        }
        let _ = tx.send(chunk);
    });
}
