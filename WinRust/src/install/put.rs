//! Copies an unpacked plugin exe into place. Also a test target (std and the t!/tf! texts only).
use std::{fs, path::Path, thread, time::Duration};
use winrust_common::{install, tf};

fn installed_binary(dst: &Path) -> bool {
    install::installed_components().into_iter()
        .any(|(id, _)| install::component_exe_paths(id).iter().any(|p| p == dst))
}

fn repair_access(src: &Path, dst: &Path) -> Result<bool, String> {
    use std::{os::windows::process::CommandExt, process::Command};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use winrust_common::{launch, ownership, t};
    if !launch::elevated() || !dst.is_file() || !installed_binary(dst)
        || std::env::args_os().skip(1).any(|s| s.to_string_lossy().starts_with("--"))
        || fs::File::open(src).is_err()
        || !matches!(fs::OpenOptions::new().write(true).open(dst), Err(e) if e.raw_os_error() == Some(5)) {
        return Ok(false);
    }
    let Ok(_held) = ownership::pin(dst) else { return Ok(false) };
    let prompt = t!("Нет доступа к установленному файлу. Назначить группу «Администраторы» владельцем и разрешить изменение только этого файла?",
        "Access denied. Make the Administrators group the owner and allow it to modify this installed WinSmooth file only?");
    let text: Vec<u16> = format!("{prompt}\n\n{}", dst.display()).encode_utf16().chain(Some(0)).collect();
    if unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), windows_sys::w!("WinSmooth"),
        MB_ICONQUESTION | MB_YESNO | MB_DEFBUTTON2 | MB_SETFOREGROUND) } != IDYES { return Ok(false); }
    let tool = |name: &str| {
        let mut cmd = Command::new(Path::new(&launch::system32_dir()).join(name));
        cmd.creation_flags(0x08000000);
        cmd
    };
    let run = |cmd: &mut Command| {
        let result = cmd.output().map_err(|e| e.to_string())?;
        if result.status.success() { Ok(()) }
        else { Err(format!("{}: {} ({})", dst.display(), cmd.get_program().to_string_lossy(), result.status)) }
    };
    run(tool("takeown.exe").arg("/F").arg(dst).arg("/A"))?;
    run(tool("icacls.exe").arg(dst).args(["/grant", "*S-1-5-32-544:M", "/L"]))?;
    fs::copy(src, dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    Ok(true)
}

/// The unpacked exe is still there. An antivirus may delete it between unpacking and copying; the copy would then fail
/// with "cannot find the file" next to the destination's name, as if the installed program were missing.
pub(crate) fn staged(src: &Path) -> Result<(), String> {
    if src.is_file() {
        return Ok(());
    }
    Err(tf!("{}: распакованного файла нет, возможно, его удалил антивирус", "{}: the unpacked file is gone, an antivirus may have removed it", ar: "{}: اختفى الملف المفكوك ضغطه، وربما أزاله برنامج مكافحة الفيروسات", ja: "{}: 展開したファイルがありません。ウイルス対策ソフトが削除した可能性があります", pt: "{}: o arquivo descompactado sumiu; talvez um antivírus o tenha removido", zh: "{}：解压的文件不见了，可能已被杀毒软件删除", es: "{}: el archivo desempaquetado ya no está; puede que un antivirus lo haya eliminado", de: "{}: Die entpackte Datei fehlt; möglicherweise hat ein Antivirenprogramm sie entfernt", fr: "{} : le fichier décompressé a disparu ; un antivirus l’a peut-être supprimé", tr: "{}: çıkarılan dosya yok; bir antivirüs programı onu silmiş olabilir", tw: "{}：解壓縮的檔案不見了，可能已被防毒軟體刪除", uk: "{}: розпакованого файлу немає, можливо, його видалив антивірус", pl: "{}: rozpakowany plik zniknął, mógł go usunąć antywirus", src.display()))
}

/// Copies over an exe that was just killed: taskkill returns before Windows (or an antivirus scan) releases the file, so retry ~6 s.
pub(crate) fn put(src: &Path, dst: &Path) -> Result<(), String> {
    staged(src)?;
    let mut r = fs::copy(src, dst).map(|_| ());
    for _ in 0..30 {
        if !matches!(&r, Err(e) if e.raw_os_error() == Some(32) || e.raw_os_error() == Some(5)) {
            break;
        }
        thread::sleep(Duration::from_millis(200));
        r = fs::copy(src, dst).map(|_| ());
    }
    if matches!(&r, Err(e) if e.raw_os_error() == Some(5)) && repair_access(src, dst)? { return Ok(()); }
    // the source can also go while the copy is retried
    r.map_err(|e| staged(src).err().unwrap_or_else(|| format!("{}: {e}", dst.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("winrust-put-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn permission_repair_excludes_other_files() {
        assert!(!installed_binary(&PathBuf::from(winrust_common::launch::windows_dir()).join("explorer.exe")));
        assert!(!installed_binary(&install::suite_root().join(r"wintools\other.exe")));
        assert!(!installed_binary(&std::env::temp_dir().join("wintools.exe")));
    }

    #[test]
    fn copies_the_unpacked_exe() {
        let d = dir("copy");
        let (src, dst) = (d.join("tmp.exe"), d.join("installed.exe"));
        fs::write(&src, b"new").unwrap();
        fs::write(&dst, b"old").unwrap();
        put(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"new");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_source_is_named_not_the_installed_copy() {
        let d = dir("gone");
        let (src, dst) = (d.join("plugin-launcher-tmp-1").join("rust-explorer.exe"), d.join("rust-explorer.exe"));
        fs::write(&dst, b"old").unwrap();
        let e = put(&src, &dst).unwrap_err();
        assert!(e.starts_with(&src.display().to_string()), "{e}");
        assert!(!e.contains(&dst.display().to_string()), "{e}");
        assert!(e.contains("антивирус"), "tests run in Russian: {e}");
        assert_eq!(fs::read(&dst).unwrap(), b"old", "the installed copy is left alone");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn staged_accepts_only_a_file() {
        let d = dir("staged");
        assert!(staged(&d).is_err(), "a folder is not an exe");
        fs::write(d.join("a.exe"), b"x").unwrap();
        assert!(staged(&d.join("a.exe")).is_ok());
        let _ = fs::remove_dir_all(&d);
    }
}
