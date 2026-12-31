use std::{fs::{self, File, OpenOptions}, io, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::{Component, Path, Prefix}};
use windows_sys::Win32::Storage::FileSystem::*;

pub fn local_item(path: &Path) -> bool {
    let mut parts = path.components();
    matches!(parts.next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        && parts.next() == Some(Component::RootDir)
        && path.file_name().is_some()
        && parts.all(|p| matches!(p, Component::Normal(s) if s.to_str().is_some_and(|s| !s.contains([':', '*', '?', '"']) && !s.ends_with(['.', ' ']))))
}

/// Hold each component against rename while the selected object is being updated.
pub fn pin(path: &Path) -> io::Result<Vec<File>> {
    if !local_item(path) { return Err(io::ErrorKind::InvalidInput.into()); }
    let mut held = Vec::new();
    for part in path.ancestors().filter(|p| p.file_name().is_some()).collect::<Vec<_>>().into_iter().rev() {
        let f = OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(part)?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0 && info.nNumberOfLinks != 1) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        held.push(f);
    }
    Ok(held)
}

pub fn personal_item(path: &Path) -> bool {
    if !local_item(path) { return false; }
    let Some(drive) = path.ancestors().last() else { return false };
    let drive: Vec<u16> = drive.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    if !matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3) { return false; }
    let selected = path.to_string_lossy().to_lowercase();
    use crate::launch::*;
    if [windows_dir(), program_files_dir(), program_data_dir()].into_iter()
        .chain(program_files_x86_dir()).any(|base| Path::new(&selected).starts_with(base.to_lowercase())) { return false; }
    fs::canonicalize(path).is_ok_and(|full| full.to_string_lossy().to_lowercase().strip_prefix(r"\\?\") == Some(selected.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_roots_streams_devices_and_system_files() {
        for name in [r"C:\", r"\\pc\share\name", r"\\?\C:\file", r"C:\a\..\b", r"C:\a:stream", r"C:\a\*"] {
            assert!(!local_item(Path::new(name)), "{name}");
        }
        assert!(!personal_item(&Path::new(&crate::launch::windows_dir()).join("explorer.exe")));
        let path = std::env::temp_dir().join(format!("winsmooth-object-{}", std::process::id()));
        let link = path.with_extension("link");
        File::create_new(&path).unwrap();
        assert!(personal_item(&path));
        assert!(pin(&path).is_ok());
        fs::hard_link(&path, &link).unwrap();
        assert!(pin(&path).is_err());
        fs::remove_file(link).unwrap();
        fs::remove_file(path).unwrap();
    }
}
