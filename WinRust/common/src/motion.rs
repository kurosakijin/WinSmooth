//! Windows' "Animation effects" switch (Settings -> Accessibility -> Visual effects), read through
//! SPI_GETCLIENTAREAANIMATION. Every self-drawn WinRust animation follows it, as wintools always did: when it is off,
//! hover and press highlights, slides, fades and the island's spring jump straight to their end state.
//!
//! The value is cached for about a second, like the language file: painters may ask once per frame and button without
//! a system call each time, and a change in Settings shows up on the next frames.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

static ON: AtomicBool = AtomicBool::new(true);
static READ_AT: AtomicU64 = AtomicU64::new(0);

/// Whether Windows' animation effects are on.
pub fn enabled() -> bool {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let now = unsafe { GetTickCount64() };
    let at = READ_AT.load(Relaxed);
    if at == 0 || now.saturating_sub(at) >= 1000 {
        let mut on = 1i32;
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) };
        ON.store(on != 0, Relaxed);
        READ_AT.store(now, Relaxed);
    }
    ON.load(Relaxed)
}

use std::time::Instant;
use windows_sys::Win32::Foundation::HWND;

pub const FADE_FRAME: usize = 0x57F1;

/// Keep only the active item and the handful still fading out.
pub struct Hover<T>(Vec<(T, f32, bool, Instant)>);

impl<T: Copy + PartialEq> Hover<T> {
    pub const fn new() -> Self { Self(Vec::new()) }

    fn sample((_, start, on, at): &(T, f32, bool, Instant)) -> f32 {
        let t = (at.elapsed().as_secs_f32() / if *on { 0.105 } else { 0.145 }).min(1.0);
        let end = if *on { 1.0 } else { 0.0 };
        end + (start - end) * (1.0 - t).powi(2)
    }

    pub fn set(&mut self, key: Option<T>) {
        let now = Instant::now();
        self.0.retain_mut(|e| {
            let value = Self::sample(e);
            let on = Some(e.0) == key;
            if on != e.2 { *e = (e.0, value, on, now); }
            on || value > 0.0
        });
        if let Some(k) = key && !self.0.iter().any(|e| e.2) {
            self.0.push((k, 0.0, true, now));
        }
    }

    pub fn amount(&self, key: T, hot: bool) -> f32 {
        let end = if hot {1.0} else {0.0};
        self.0.iter().find(|e| e.0 == key && e.2 == hot && enabled()).map_or(end, Self::sample)
    }

    pub fn step(&mut self, window: isize) -> Vec<T> {
        let mut dirty = Vec::new();
        let animate = enabled();
        let mut running = false;
        self.0.retain(|e| {
            dirty.push(e.0);
            let moving = animate && Self::sample(e) != if e.2 {1.0} else {0.0};
            running |= moving;
            moving || e.2
        });
        if running {
            unsafe { crate::frames::next(window as HWND, FADE_FRAME); }
        }
        dirty
    }
}

impl<T: Copy + PartialEq> Default for Hover<T> {
    fn default() -> Self { Self::new() }
}

pub fn track_leave(window: isize) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE};
    let mut event = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE, hwndTrack: window as HWND, dwHoverTime: 0 };
    unsafe { TrackMouseEvent(&mut event); }
}
