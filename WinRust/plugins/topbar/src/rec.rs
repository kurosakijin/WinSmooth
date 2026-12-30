//! Screen recording: a region of the screen into an MP4 file. `start` opens a frame around the region and a small window
//! with the time, Pause and Stop, both left out of the picture; a second thread copies the screen and hands it to `mp4`.
//! Nothing here touches the bar's thread: it only gets SNIP 7 when the file is there (`rec_notice`).
use super::*;
use std::{path::Path, sync::atomic::AtomicI64, time::{Duration, Instant}};
use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext};

mod gpu;
mod mp4;
pub(crate) mod plan;
mod sound;
use plan::Rt;

/// A finished recording: its file, why it ended when nobody stopped it, and whether it had to do without the microphone.
pub(crate) type Film = (String, Option<String>, bool);

/// How the last recording ended (taken by `rec_notice`).
pub(crate) static DONE: Mutex<Option<Result<Film, String>>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static TIME: AtomicI64 = AtomicI64::new(0); // length so far, 100 ns
static NO_MIC: AtomicBool = AtomicBool::new(false); // the microphone was wanted and never opened
const OVER: u32 = WM_APP + 1; // to the small window: the file is written


mod capture;
mod pill;

pub(crate) fn running() -> bool {
    RUNNING.load(Relaxed)
}

pub(crate) fn stop() {
    STOP.store(true, Relaxed);
}

/// The bar is closing: end the recording and give the file a moment to be written.
pub(crate) fn finish() {
    stop();
    for _ in 0..80 {
        if !running() {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Records `r` (physical screen pixels) until `stop`.
pub(crate) fn start(r: Rt, sound: Sound) {
    if RUNNING.swap(true, Relaxed) {
        return;
    }
    STOP.store(false, Relaxed);
    PAUSED.store(false, Relaxed);
    TIME.store(0, Relaxed);
    thread::spawn(move || {
        let result = unsafe { capture::session(r, sound) };
        if let Ok(mut d) = DONE.lock() {
            *d = Some(result);
        }
        RUNNING.store(false, Relaxed);
        unsafe { PostMessageW(BAR.load(Relaxed) as HWND, SNIP, 7, 0) };
    });
}

/// Videos\Screen Recordings, where Windows' own recorder puts them.
fn new_file() -> Result<PathBuf, String> {
    let dir = shot::user_folder(&windows::Win32::UI::Shell::FOLDERID_Videos, "Videos").join("Screen Recordings");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut t: SYSTEMTIME = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let stem = shotcfg::file_name("Recording %Y-%m-%d %H-%M-%S", [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond], "");
    (1..).map(|n| dir.join(if n == 1 { format!("{stem}.mp4") } else { format!("{stem} ({n}).mp4") })).find(|p| !p.exists()).ok_or_else(String::new)
}
pub(crate) use pill::{stop_text};
pub(crate) use sound::Sound;
#[cfg(test)]
use capture::capture;
#[cfg(test)]
use pill::{windows};

#[cfg(test)]
mod tests;
