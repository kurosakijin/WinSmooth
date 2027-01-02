#![allow(unsafe_op_in_unsafe_fn)]
use crate::wide;
use std::{cell::Cell, mem::zeroed, path::{Path, PathBuf}, ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed}, thread, time::{Duration, Instant}};
use windows::Win32::System::Com::CoInitializeEx;
use windows_sys::Win32::{
    Foundation::*, Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Power::*, SystemInformation::GetLocalTime, Threading::{CreateEventW, WaitForSingleObject, INFINITE}},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{t, style::{BAD, pal, style, ui_face}};
use plan::Rt;
use sound::Sound;
mod window;
mod app_audio;

#[path = "../../topbar/src/rec/capture.rs"] mod capture;
#[path = "../../topbar/src/rec/gpu.rs"] mod gpu;
#[path = "../../topbar/src/rec/mp4.rs"] mod mp4;
#[path = "../../topbar/src/rec/pill.rs"] mod pill;
#[allow(dead_code)]
#[path = "../../topbar/src/rec/plan.rs"] mod plan;
#[path = "../../topbar/src/rec/sound.rs"] mod sound;

type Film = (String, Option<String>, bool);
static STOP: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static TIME: AtomicI64 = AtomicI64::new(0);
static NO_MIC: AtomicBool = AtomicBool::new(false);
const WM_MOUSELEAVE: u32 = 0x02A3;
const OVER: u32 = WM_APP + 1;

fn stop() { STOP.store(true, Relaxed); }

fn new_file() -> Result<PathBuf, String> {
    let dir = std::env::var_os("USERPROFILE").filter(|p| !p.is_empty())
        .map(PathBuf::from).filter(|p| p.is_absolute()).ok_or("User profile unavailable")?
        .join("Videos").join("Captures");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    let path = dir.join(format!("WinSmooth {:04}-{:02}-{:02} {:02}-{:02}-{:02}-{:03}.mp4",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds));
    if path.exists() { return Err("A recording with this name already exists.".into()); }
    Ok(path)
}

pub(super) fn run(monitor: isize, target: Option<(isize, u32)>) -> i32 {
    unsafe {
        let lock = CreateEventW(null(), 1, 0, wide(r"Local\WinSmooth.GameCapture.Stop").as_ptr());
        if lock.is_null() { return 1; }
        if GetLastError() == ERROR_ALREADY_EXISTS { return 2; }
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let monitor = if let Some((hwnd, pid)) = target {
            if !window::valid(hwnd, pid) { return 5; }
            MonitorFromWindow(hwnd as _, MONITOR_DEFAULTTONEAREST) as isize
        } else { monitor };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as _, ..zeroed() };
        if GetMonitorInfoW(monitor as _, &mut info) == 0 { return 1; }
        let r = info.rcMonitor;
        let _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        winrust_common::style::load_private_fonts();
        let signal = lock as isize;
        thread::spawn(move || {
            if WaitForSingleObject(signal as _, INFINITE) == WAIT_OBJECT_0 { stop(); }
        });
        use crate::encoding::*;
        let _ = plan::ENCODING.set(plan::Encoding {
            fps: value("FrameRate", FPS, 30) as i64,
            height: value("Resolution", SIZE, 1080) as i32,
            kbps: value("Bitrate", RATE, 0),
            hevc: value("Codec", CODEC, 0) == 1,
        });
        let audio = value("SystemAudio", &[0, 1], 1) == 1;
        let area = (r.left, r.top, r.right, r.bottom);
        pill::GAME_MONITOR.set(Some(area));
        let result = if let Some((hwnd,pid)) = target {
            capture::session_with(area, move |file| window::record(hwnd, pid, audio, file))
        } else {
            capture::session(area, Sound { computer: audio, mic: false })
        };
        match result {
            Ok((file, why, _)) => {
                println!("{file}");
                if why.is_some() { 3 } else { 0 }
            }
            Err(e) if e == "app audio" => 6,
            Err(e) if e == "window" => 5,
            Err(e) => { eprintln!("{e}"); if plan::hevc() { 4 } else { 1 } }
        }
    }
}

mod mac {
    use super::*;
    pub(super) unsafe fn fill_round(dc: HDC, x: f32, y: f32, w: f32, h: f32, rad: f32, c: u32, _: f32) {
        let r = windows_sys::Win32::Foundation::RECT {left:x as _,top:y as _,right:(x+w) as _,bottom:(y+h) as _};
        winrust_common::dialog::control_face(dc,r,rad.round() as i32,c,c);
    }
}

#[cfg(test)]
use winrust_common::style::rgb;
#[cfg(test)]
use capture::capture;
#[cfg(test)]
use pill::windows;
#[cfg(test)]
#[path = "../../topbar/src/rec/tests.rs"] mod tests;
