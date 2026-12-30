//! One atomic checkpoint per file window. The OS releases the lease even after a crash.
pub(crate) mod sets;
use crate::{HOME, ST, THIS_PC, Tab};
use std::{
    cell::{Cell, RefCell},
    fs::{self, File, OpenOptions},
    os::windows::fs::OpenOptionsExt,
    path::{Component, Path, PathBuf, Prefix},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::HWND,
    Storage::FileSystem::{FILE_FLAG_DELETE_ON_CLOSE, GetDriveTypeW},
    UI::WindowsAndMessaging::*,
};

pub(crate) const TIMER: usize = 0x525853;
const MAX_TABS: usize = 128;
const MAX_BYTES: u64 = 1024 * 1024;
const SWITCH: &str = "--restore-session";

#[derive(Clone, PartialEq, Debug)]
struct Saved {
    place: String,
    active: usize,
    tabs: Vec<PathBuf>,
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn allowed(p: &Path) -> bool {
    if p == Path::new(HOME) || p == Path::new(THIS_PC) { return true; }
    let Some(text) = p.to_str() else { return false };
    if text.chars().any(char::is_control) || text.len() > 32768 || text.get(2..).is_none_or(|s| s.contains(':')) { return false; }
    let mut parts = p.components();
    matches!(parts.next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)))
        && matches!(parts.next(), Some(Component::RootDir)) && parts.all(|c| matches!(c, Component::Normal(_)))
}

fn available(p: &Path) -> bool {
    if p == Path::new(HOME) || p == Path::new(THIS_PC) { return true; }
    let Some(Component::Prefix(prefix)) = p.components().next() else { return false };
    let Prefix::Disk(letter) = prefix.kind() else { return false };
    let root = [letter as u16, 58, 92, 0];
    unsafe { GetDriveTypeW(root.as_ptr()) == 3 && p.is_dir() }
}

impl Saved {
    fn encode(&self) -> String {
        let mut s = format!("WinSmooth 1\n{}\n{}\n", self.place, self.active);
        for tab in &self.tabs {
            s.push_str(&tab.to_string_lossy());
            s.push('\n');
        }
        s
    }

    fn filter(&mut self, keep: impl Fn(&Path) -> bool) {
        let mut index = 0;
        let old = self.active;
        self.tabs.retain(|path| {
            let yes = keep(path);
            if !yes && index < old { self.active -= 1; }
            index += 1;
            yes
        });
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
    }

    fn decode(s: &str) -> Option<Self> {
        let mut lines = s.lines();
        if lines.next()? != "WinSmooth 1" { return None; }
        let place = lines.next()?.to_string();
        let active = lines.next()?.parse().ok()?;
        let tabs: Vec<PathBuf> = lines.take(MAX_TABS + 1).map(PathBuf::from).collect();
        if tabs.len() > MAX_TABS || active >= tabs.len() || !tabs.iter().all(|p| allowed(p)) { return None; }
        Some(Self { place, active, tabs })
    }
}

fn folder() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    base.is_absolute().then(|| base.join(r"WinSmooth\Sessions\Explorer"))
}

fn lease(file: &Path) -> Option<File> {
    OpenOptions::new().create(true).truncate(false).write(true).share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(file.with_extension("lock")).ok()
}

struct Session {
    file: PathBuf,
    _lease: File,
    last: Option<Saved>,
}

thread_local! {
    static CURRENT: RefCell<Option<Session>> = const { RefCell::new(None) };
    static ENDING: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn restored_place() -> Option<String> {
    CURRENT.with_borrow(|current| Some(current.as_ref()?.last.as_ref()?.place.clone()))
}

pub(crate) fn start(h: HWND) {
    let Some(dir) = folder() else { return };
    if fs::create_dir_all(&dir).is_err() { return; }
    CURRENT.with_borrow_mut(|current| {
        if current.is_none() {
            let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else { return };
            let id = (now.as_nanos() << 32) | std::process::id() as u128;
            let file = dir.join(format!("{id:032x}.tabs"));
            let Some(guard) = lease(&file) else { return };
            *current = Some(Session { file, _lease: guard, last: None });
        }
    });
    unsafe { SetTimer(h, TIMER, 1000, None); }
}

pub(crate) fn checkpoint(h: HWND) {
    let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    if unsafe { GetWindowPlacement(h, &mut wp) } == 0 { return; }
    let r = wp.rcNormalPosition;
    let mode = if wp.showCmd == SW_SHOWMAXIMIZED as u32 || wp.flags & WPF_RESTORETOMAXIMIZED != 0 { "max" } else { "normal" };
    let place = format!("{mode} {} {} {} {}", r.left, r.top, r.right, r.bottom);
    let Some(mut state) = ST.try_with(|st| {
        let st = st.try_borrow().ok()?;
        Some(Saved { place, active: st.active, tabs: st.tabs.iter().take(MAX_TABS).map(|t| t.dir.clone()).collect() })
    }).ok().flatten() else { return };
    state.filter(allowed);
    CURRENT.with_borrow_mut(|current| {
        let Some(session) = current else { return };
        if session.last.as_ref() == Some(&state) { return; }
        if state.tabs.is_empty() {
            if session.last.is_some() { let _ = fs::remove_file(&session.file); }
        } else {
            let body = state.encode();
            if body.len() as u64 > MAX_BYTES || winrust_common::style::write_atomic_bytes(&session.file, body.as_bytes()).is_err() { return; }
        }
        session.last = Some(state);
    });
}

pub(crate) fn ending(h: HWND, confirmed: bool) {
    ENDING.set(confirmed);
    if confirmed { checkpoint(h); }
}

pub(crate) fn finish() {
    if !ENDING.get() { sets::store(0); }
    if let Some(session) = CURRENT.take() {
        if !ENDING.get() { let _ = fs::remove_file(session.file); }
    }
}

fn read(file: &Path) -> Option<Saved> {
    let meta = fs::symlink_metadata(file).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES || meta.modified().ok()?.elapsed().ok()? > Duration::from_secs(7*86400) { return None; }
    Saved::decode(&fs::read_to_string(file).ok()?)
}

pub(crate) fn prepare(id: &str) -> Option<()> {
    if !valid_id(id) { return None; }
    let file = folder()?.join(format!("{id}.tabs"));
    let guard = lease(&file)?;
    let mut state = read(&file)?;
    let tab_count = state.tabs.len();
    state.filter(available);
    if state.tabs.is_empty() { let _ = fs::remove_file(file); return None; }
    if state.tabs.len() != tab_count {
        let _ = winrust_common::style::write_atomic_bytes(&file, state.encode().as_bytes());
    }
    CURRENT.replace(Some(Session { file, _lease: guard, last: Some(state) }));
    Some(())
}

pub(crate) fn initial_tabs() -> Option<(Vec<Tab>,usize)> {
    CURRENT.with_borrow(|current| {
        let saved = current.as_ref()?.last.as_ref()?;
        Some((saved.tabs.iter().cloned().map(Tab::new).collect(), saved.active))
    })
}

pub(crate) fn recover() {
    let Some(dir) = folder() else { return };
    let Ok(exe) = std::env::current_exe() else { return };
    let Ok(files) = fs::read_dir(dir) else { return };
    let mut count = 0;
    for entry in files.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "tabs") { continue; }
        let Some(id) = path.file_stem().and_then(|v| v.to_str()).filter(|s| valid_id(s)) else { continue };
        if lease(&path).is_none() || read(&path).is_none() { continue; }
        if winrust_common::launch::executable_args(&exe, &[SWITCH,id]) {
            count += 1;
            if count >= 16 { break; }
            std::thread::sleep(Duration::from_millis(120));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_tabs_preserve_order_and_active_folder() {
        let mut saved = Saved { place: "max -1920 0 -900 840".into(), active: 2,
            tabs: [r"D:\missing", HOME, r"C:\Папка 1", THIS_PC].map(PathBuf::from).to_vec() };
        assert_eq!(Saved::decode(&saved.encode()),Some(saved.clone()));
        saved.filter(|p| p != Path::new(r"D:\missing"));
        assert_eq!(saved.active,1);
        assert_eq!(saved.tabs[1], Path::new(r"C:\Папка 1"));
        saved.filter(|p| p == Path::new(HOME));
        assert_eq!(saved.active,0);
    }
    #[test]
    fn rejects_commands_remote_paths_and_corrupt_indices() {
        for s in [r"\\host\share",r"\\?\C:\windows",r"C:relative",r"C:\a\..\b","shell:startup","--desktop","https://site"] {
            assert!(!allowed(Path::new(s)));
        }
        assert!(!valid_id("../old"));
        assert!(Saved::decode("WinSmooth 1\nnormal\n1\nC:\\\n").is_none());
    }
    #[test]
    fn lease_prevents_duplicate_recovery_and_releases_after_drop() {
        let p = std::env::temp_dir().join(format!("winsmooth-test-{}.tabs",std::process::id()));
        let a = lease(&p).unwrap();
        assert!(lease(&p).is_none());
        drop(a);
        assert!(lease(&p).is_some());
    }
}
