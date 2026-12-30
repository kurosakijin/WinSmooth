#[cfg(windows)]
pub fn scheme() -> (bool, u32) {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: isize, subkey: *const u16, name: *const u16, flags: u32, ty: *mut u32, data: *mut u32, len: *mut u32) -> i32;
    }
    fn read(path: &str, name: &str) -> Option<u32> {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
        let mut value = 0;
        let mut len = 4;
        let status = unsafe {
            RegGetValueW(-2147483647, wide(path).as_ptr(), wide(name).as_ptr(), 16, std::ptr::null_mut(), &mut value, &mut len)
        };
        (status == 0 && len == 4).then_some(value)
    }
    let light = read(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(1);
    let [r,g,b,_] = read(r"Software\Microsoft\Windows\DWM", "AccentColor").unwrap_or(0xffd77800).to_le_bytes();
    let tint = |v: u8| if light { u32::from(v) * 3 / 4 } else { 114 + u32::from(v) * 141 / 255 };
    (light, (tint(r) << 16) | (tint(g) << 8) | tint(b))
}

#[cfg(not(windows))]
pub fn scheme() -> (bool, u32) { (false, 0x85c5ff) }

#[cfg(windows)]
pub fn show_folder(path: &std::path::Path) -> bool {
    let Some(folder) = (if path.is_dir() { Some(path) } else { path.parent() }) else { return false };
    let Some(base) = std::env::var_os("ProgramFiles") else { return false };
    let exe = std::path::PathBuf::from(base).join(r"rust-explorer\rust-explorer.exe");
    exe.is_file() && std::process::Command::new(exe).arg(folder).spawn().is_ok()
}
