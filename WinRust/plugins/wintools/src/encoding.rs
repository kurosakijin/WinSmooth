use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegGetValueW, RRF_RT_REG_DWORD};

pub(crate) const KEY: &str = r"Software\WinSmooth\Captures";
pub(crate) const FPS: &[u32] = &[24, 25, 30, 48, 50, 60];
pub(crate) const SIZE: &[u32] = &[144, 240, 360, 480, 720, 1080];
pub(crate) const RATE: &[u32] = &[0, 500, 1000, 1500, 2000, 2500, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000];
pub(crate) const CODEC: &[u32] = &[0, 1];

pub(crate) fn value(name: &str, choices: &[u32], default: u32) -> u32 {
    read_value(KEY,name,choices,default)
}

pub(crate) const PLAY: &str = r"Software\WinSmooth\Playback";
pub(crate) const BUFFER: &[u32] = &[3, 5, 10, 15, 30, 60];
pub(crate) const TONE: &[&str] = &["auto", "clip", "reinhard", "hable", "mobius"];

pub(crate) fn read_value(path: &str, name: &str, choices: &[u32], default: u32) -> u32 {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut bytes = 4;
    let mut n = 0u32;
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(path).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD,
            std::ptr::null_mut(), (&mut n as *mut u32).cast(), &mut bytes)
    };
    if status == 0 && choices.contains(&n) { n } else { default }
}
