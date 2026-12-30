use std::fs::{self, File, OpenOptions};
use crate::undo::copies::CopyRecord;
use std::path::{Path, PathBuf};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_DELETE_ON_CLOSE};

pub(crate) struct Ticket {
    file: PathBuf,
    _guard: File,
}

#[derive(Clone)]
pub(super) struct Request {
    file: PathBuf,
    pub from: Vec<PathBuf>,
    pub to: PathBuf,
}

pub(crate) fn local(p: &Path) -> bool { p.file_name().is_some() && destination(p) }

pub(crate) fn destination(p: &Path) -> bool {
    if !crate::session::allowed(p) || !p.is_absolute() { return false; }
    let Some(s) = p.to_str() else { return false };
    let letter = s.as_bytes()[0];
    if !letter.is_ascii_alphabetic() { return false; }
    let drive = [letter as u16, 58, 92, 0];
    unsafe { GetDriveTypeW(drive.as_ptr()) == 3 }
}

pub(crate) fn plain(p: &Path) -> bool {
    p.ancestors().all(|dir| fs::symlink_metadata(dir).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0))
}

pub(super) fn root() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinSmooth\Transfers"))
}

fn lock(file: &Path) -> Option<File> {
    OpenOptions::new().create(true).truncate(false).write(true).share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(file.with_extension("lock")).ok()
}

impl Ticket {
    pub(crate) fn start(paths: &[PathBuf], dir: &Path) -> Option<Self> {
        if paths.is_empty() || paths.len() > 4096 || !destination(dir) || !paths.iter().all(|p| local(p) && p.parent() != Some(dir)) { return None; }
        let root = root()?;
        fs::create_dir_all(&root).ok()?;
        let id = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos();
        let file = root.join(format!("{id:032x}-{:08x}.pending", std::process::id()));
        let _guard = lock(&file)?;
        let mut rows = vec![dir.to_str()?];
        rows.extend(paths.iter().map(|p| p.to_str().unwrap()));
        let body = rows.join("\n");
        if body.len() > 512 * 1024 { return None; }
        winrust_common::style::write_atomic_bytes(&file, body.as_bytes()).ok()?;
        Some(Self { file, _guard })
    }

    pub(crate) fn remember(&self, records: &[CopyRecord]) {
        let Some(request) = Request::read(self.file.clone()) else { return };
        if records.len() != request.from.len() { return; }
        let mut stamps = Vec::new();
        for src in &request.from {
            let Some(name) = src.file_name() else { return };
            let dest = request.to.join(name);
            let Some(stamp) = records.iter().find(|item| item.dst == dest).and_then(CopyRecord::stamp_text) else { return };
            stamps.push(stamp);
        }
        let _ = winrust_common::style::write_atomic_bytes(&self.file.with_extension("undo"), stamps.join("\n").as_bytes());
    }

    pub(crate) fn finish(self, ok: bool, cancelled: bool) {
        if !ok { let _ = fs::remove_file(self.file.with_extension("undo")); }
        if cancelled { let _ = fs::remove_file(self.file); }
        else if ok { let _ = fs::rename(&self.file, self.file.with_extension("done")); }
    }
}

impl Request {
    fn read(file: PathBuf) -> Option<Self> {
        let m = fs::symlink_metadata(&file).ok()?;
        if !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || m.len() > 512 * 1024 { return None; }
        let text = fs::read_to_string(&file).ok()?;
        let mut rows = text.lines().map(PathBuf::from);
        let to = rows.next()?;
        let from: Vec<_> = rows.take(4097).collect();
        if from.is_empty() || from.len() > 4096 || !destination(&to) || !from.iter().all(|p| local(p) && !to.starts_with(p) && p.parent() != Some(&to)) {
            return None;
        }
        Some(Self { file, to, from })
    }

    pub fn acquire(&self) -> Option<Ticket> {
        let _guard = lock(&self.file)?;
        let fresh = Self::read(self.file.clone())?;
        (fresh.to == self.to && fresh.from == self.from).then(|| Ticket { file: self.file.clone(), _guard })
    }

    pub fn undoable(&self) -> Option<Vec<CopyRecord>> {
        let stamps = self.file.with_extension("undo");
        let attr = fs::symlink_metadata(&stamps).ok()?;
        if !attr.is_file() || attr.len() > 256 * 1024 || self.from.len() > 32 { return None; }
        let text = fs::read_to_string(&stamps).ok()?;
        if text.lines().count() != self.from.len() { return None; }
        self.from.iter().zip(text.lines()).map(|(src, stamp)| {
            let dst = self.to.join(src.file_name()?);
            if !plain(src) || !plain(&dst) || src == &dst { return None; }
            CopyRecord::from_stamp(src.clone(), dst, stamp)
        }).collect()
    }

    pub fn forget(&self) {
        let _ = fs::remove_file(self.file.with_extension("undo"));
        let _ = fs::remove_file(&self.file);
    }

    pub fn label(&self) -> String {
        let name = |p: &Path| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().chars().take(25).collect::<String>();
        let extra = if self.from.len() > 1 { format!(" +{}", self.from.len()-1) } else { String::new() };
        format!("{}{}  →  {}", name(&self.from[0]), extra, name(&self.to))
    }
}

pub(super) fn list(ext: &str) -> Vec<Request> {
    let Some(root) = root() else { return vec![] };
    let mut files: Vec<_> = fs::read_dir(root).into_iter().flatten().flatten().map(|f| f.path())
        .filter(|f| f.extension().is_some_and(|e| e == ext) && f.file_stem().and_then(|s| s.to_str())
            .is_some_and(|s| s.len() == 41 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))).collect();
    files.sort_unstable_by(|a, b| b.cmp(a));
    if ext == "done" { for file in files.drain(32.min(files.len())..) { let _ = fs::remove_file(file.with_extension("undo")); let _ = fs::remove_file(file); } }
    files.into_iter().filter_map(|file| {
        let _guard = lock(&file)?;
        Request::read(file)
    }).collect()
}

#[test]
fn copied_identity_survives_restart_and_rejects_an_edited_destination() {
    let root = std::env::temp_dir().join(format!("winsmooth-history-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    let to = root.join("to");
    let src = root.join("one");
    let dst = to.join("one");
    fs::create_dir_all(&to).unwrap();
    fs::write(&src, "old").unwrap();
    fs::copy(&src, &dst).unwrap();
    let file = root.join("copy.pending");
    fs::write(&file, format!("{}\n{}", to.display(), src.display())).unwrap();
    let ticket = Ticket { _guard: lock(&file).unwrap(), file: file.clone() };
    assert!(lock(&file).is_none());
    ticket.remember(&crate::undo::copies::capture(vec![(src, dst.clone())], || true));
    ticket.finish(true, false);
    let request = Request::read(file.with_extension("done")).unwrap();
    let items = request.undoable().unwrap();
    assert!(items[0].unchanged(|| true));
    fs::write(&dst, "newer").unwrap();
    assert!(!items[0].unchanged(|| true));
    request.forget();
    assert_eq!(fs::read(&dst).unwrap(), b"newer");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn recovery_only_accepts_local_files() {
    for file in [r"\\host\share\x", r"C:\a\..\b", r"C:\x:stream", r"C:foo", "shell:appsFolder", ""] {
        assert!(!local(Path::new(file)));
    }
}
