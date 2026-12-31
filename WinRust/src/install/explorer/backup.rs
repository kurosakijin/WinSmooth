use sha2::{Digest, Sha256};
use std::{fs, io::{self, Write}, os::windows::{ffi::OsStrExt, fs::MetadataExt}, path::Path};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, MoveFileW};

const RECORD: &str = r"WinSmooth\explorer-backup.sha256";
const COPY: &[u8] = b"WinSmooth-copy-v1\0";

fn exists(path: &Path, directory: bool) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 && m.is_dir() == directory => Ok(true),
        Ok(_) => Err(io::Error::other(format!("Unexpected path: {}", path.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn move_once(from: &Path, to: &Path) -> io::Result<()> {
    let wide = |path: &Path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    if unsafe { MoveFileW(wide(from).as_ptr(), wide(to).as_ptr()) } == 0 { return Err(io::Error::last_os_error()); }
    Ok(())
}

pub(crate) fn active(windows: &Path) -> io::Result<bool> {
    Ok(exists(&windows.join("WinSmooth"), true)? && exists(&windows.join(RECORD), false)?)
}

fn digest(path: &Path) -> io::Result<Vec<u8>> {
    let mut f = fs::File::open(path)?;
    let mut hash = Sha256::new();
    io::copy(&mut f, &mut hash)?;
    Ok(hash.finalize().to_vec())
}

pub(crate) fn snapshot(windows: &Path) -> io::Result<()> {
    let exe = windows.join("explorer.exe");
    let bak = windows.join("explorer.exe.bak");
    let record = windows.join(RECORD);
    if !exists(&exe, false)? || fs::metadata(&exe)?.len() == 0 {
        return Err(io::Error::other("Missing or empty Windows Explorer."));
    }
    let hash = digest(&exe)?;
    let expected = [COPY, hash.as_slice()].concat();
    if active(windows)? {
        if fs::read(&record)? == expected && exists(&bak, false)? && digest(&bak)? == hash { return Ok(()); }
        return Err(io::Error::other("An existing Explorer backup needs review."));
    }
    if exists(&bak, false)? { return Err(io::Error::new(io::ErrorKind::AlreadyExists, "An existing explorer.exe.bak was left alone.")); }
    let root = windows.join("WinSmooth");
    if !exists(&root, true)? { fs::create_dir(&root)?; }
    let staged = root.join("explorer-backup.pending");
    let mut out = fs::File::create_new(&staged)?;
    let result = (|| {
        io::copy(&mut fs::File::open(&exe)?, &mut out)?;
        out.sync_all()?;
        drop(out);
        if digest(&staged)? != hash || digest(&exe)? != hash {
            return Err(io::Error::other("Explorer changed while copying."));
        }
        let mut marker = fs::File::create_new(&record)?;
        let write = marker.write_all(&expected).and_then(|_| marker.sync_all());
        drop(marker);
        if let Err(e) = write.and_then(|_| move_once(&staged, &bak)) {
            let _ = fs::remove_file(&record);
            return Err(e);
        }
        Ok(())
    })();
    if result.is_err() { let _ = fs::remove_file(staged); }
    result
}

pub(crate) fn park(windows: &Path) -> io::Result<()> {
    let (exe, bak, record) = (windows.join("explorer.exe"), windows.join("explorer.exe.bak"), windows.join(RECORD));
    if active(windows)? {
        if !exists(&exe, false)? && exists(&bak, false)? && digest(&bak)? == fs::read(record)? { return Ok(()); }
        return Err(io::Error::other("Restore the previous Explorer backup first."));
    }
    if !exists(&exe, false)? || exists(&bak, false)? { return Err(io::Error::other("Missing Explorer or backup already present.")); }
    let hash = digest(&exe)?;
    let mut file = fs::File::create_new(&record)?;
    let saved = file.write_all(&hash).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = saved.and_then(|_| move_once(&exe, &bak)) {
        let _ = fs::remove_file(&record);
        return Err(e);
    }
    Ok(())
}

fn read_record(windows: &Path) -> io::Result<(bool, [u8; 32])> {
    let record = windows.join(RECORD);
    if fs::metadata(&record)?.len() > 32 + COPY.len() as u64 { return Err(io::Error::other("Oversize Explorer backup record.")); }
    let bytes = fs::read(record)?;
    let copy = bytes.len() != 32 && bytes.starts_with(COPY);
    let hash = if copy { &bytes[COPY.len()..] } else { &bytes[..] };
    Ok((copy, hash.try_into().map_err(|_| io::Error::other("Invalid Explorer backup record."))?))
}

pub(crate) fn verify(windows: &Path) -> io::Result<bool> {
    if !active(windows)? { return Err(io::Error::other("No WinSmooth Explorer backup record.")); }
    let (_, hash) = read_record(windows)?;
    let (exe, bak) = (windows.join("explorer.exe"), windows.join("explorer.exe.bak"));
    if !exists(&bak, false)? || digest(&bak)? != hash { return Err(io::Error::other("Explorer backup missing or changed.")); }
    if !exists(&exe, false)? { return Ok(false); }
    if digest(&exe)? != hash { return Err(io::Error::other("Explorer differs from the backup. Both files were retained.")); }
    Ok(true)
}

#[cfg(test)]
fn restore(windows: &Path) -> io::Result<()> {
    restore_checked(windows, || false)
}

pub(crate) fn restore_checked(windows: &Path, signed_replacement: impl FnOnce() -> bool) -> io::Result<()> {
    if !active(windows)? { return Ok(()); }
    let (exe, bak, record) = (windows.join("explorer.exe"), windows.join("explorer.exe.bak"), windows.join(RECORD));
    let (copy, hash) = read_record(windows)?;
    if exists(&exe, false)? {
        if copy && exists(&bak, false)? {
            if digest(&bak)? != hash { return Err(io::Error::other("Explorer backup changed. Both files were retained.")); }
            if digest(&exe)? == hash {
                fs::remove_file(&bak)?;
            } else if signed_replacement() {
                fs::remove_file(&bak)?;
                return fs::remove_file(record);
            } else {
                return Err(io::Error::other("Windows Explorer changed. Both files were retained for verification."));
            }
        } else if exists(&bak, false)? || digest(&exe)? != hash {
            return Err(io::Error::other("Windows supplied a different Explorer. Neither file was overwritten."));
        }
    } else {
        if !exists(&bak, false)? || digest(&bak)? != hash { return Err(io::Error::other("Explorer backup is missing or changed.")); }
        move_once(&bak, &exe)?;
    }
    if digest(&exe)? != hash { return Err(io::Error::other("Explorer verification failed.")); }
    fs::remove_file(record)
}

#[test]
fn copy_restore_never_replaces_an_existing_explorer() {
    let dir = std::env::temp_dir().join(format!("WinSmooth-copy-test-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    let exe = dir.join("explorer.exe");
    let bak = dir.join("explorer.exe.bak");
    fs::write(&exe,b"system original").unwrap();
    fs::write(&bak,b"someone else's file").unwrap();
    assert!(snapshot(&dir).is_err());
    restore(&dir).unwrap();
    assert_eq!(fs::read(&bak).unwrap(),b"someone else's file");
    fs::remove_file(&bak).unwrap();
    snapshot(&dir).unwrap();
    snapshot(&dir).unwrap();
    assert!(verify(&dir).unwrap());
    assert_eq!(fs::read(&exe).unwrap(),fs::read(&bak).unwrap());
    restore(&dir).unwrap();
    assert!(exe.is_file() && !bak.exists() && !active(&dir).unwrap());
    snapshot(&dir).unwrap();
    fs::write(&exe,b"newer Windows").unwrap();
    assert!(restore(&dir).is_err());
    assert_eq!(fs::read(&exe).unwrap(),b"newer Windows");
    restore_checked(&dir, || true).unwrap();
    assert!(!active(&dir).unwrap() && !bak.exists());
    assert_eq!(fs::read(&exe).unwrap(),b"newer Windows");
    fs::write(&exe,b"system original").unwrap();
    snapshot(&dir).unwrap();
    fs::remove_file(&exe).unwrap();
    assert!(!verify(&dir).unwrap());
    fs::write(&bak,b"bad").unwrap();
    assert!(restore(&dir).is_err() && !exe.exists());
    fs::write(&bak,b"system original").unwrap();
    restore(&dir).unwrap();
    restore(&dir).unwrap();
    assert_eq!(fs::read(&exe).unwrap(),b"system original");
    fs::remove_file(exe).unwrap();
    fs::remove_dir(dir.join("WinSmooth")).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn only_restore_the_owned_original_and_never_replace_an_update() {
    let test = std::env::temp_dir().join(format!("WinSmooth-backup-{}-{:?}",std::process::id(), std::thread::current().id()));
    fs::create_dir(&test).unwrap();
    fs::create_dir(test.join("WinSmooth")).unwrap();
    let (exe, bak) = (test.join("explorer.exe"), test.join("explorer.exe.bak"));
    fs::write(&exe,b"original").unwrap();
    fs::write(&bak,b"other").unwrap();
    assert!(park(&test).is_err());
    restore(&test).unwrap();
    assert_eq!(fs::read(&bak).unwrap(),b"other");
    fs::remove_file(&bak).unwrap();
    park(&test).unwrap();
    park(&test).unwrap();
    assert!(!exe.exists() && active(&test).unwrap());
    fs::write(&exe,b"updated").unwrap();
    assert!(restore(&test).is_err());
    assert_eq!(fs::read(&exe).unwrap(),b"updated");
    fs::remove_file(&exe).unwrap();
    fs::write(&bak,b"changed").unwrap();
    assert!(restore(&test).is_err());
    fs::write(&bak,b"original").unwrap();
    restore(&test).unwrap();
    restore(&test).unwrap();
    assert_eq!(fs::read(&exe).unwrap(),b"original");
    assert!(!bak.exists() && !active(&test).unwrap());
    fs::remove_file(exe).unwrap();
    fs::remove_dir(test.join("WinSmooth")).unwrap();
    fs::remove_dir(test).unwrap();
}
