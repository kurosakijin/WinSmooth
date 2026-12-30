use super::playlist::{after_end, folder_of, is_media, is_video, m3u, neighbour, srt, tick_repaints};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use super::layout::layout;
use super::{engine,library};
use super::state::*;
use crate::gui::*;
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::Com::StructuredStorage::PROPVARIANT,
    },
    core::{GUID, PCWSTR},
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use winrust_common::t;
pub(super) type MFPCreateMediaPlayerFn = unsafe extern "system" fn(
    windows::core::PCWSTR,
    windows::core::BOOL,
    MFP_CREATION_OPTIONS,
    *mut std::ffi::c_void,
    windows::Win32::Foundation::HWND,
    *mut *mut std::ffi::c_void,
) -> windows::core::HRESULT;
/// Media Foundation's player is missing on WinPE and Server Core without the feature. The exe does not import mfplay.dll
/// at all: MFPCreateMediaPlayer is resolved on first use, so every other tool in wintools starts without it.
pub(super) fn mfplay_create() -> Option<MFPCreateMediaPlayerFn> {
    pub(super) static FN: std::sync::OnceLock<Option<MFPCreateMediaPlayerFn>> = std::sync::OnceLock::new();
    *FN.get_or_init(|| unsafe {
        let h = LoadLibraryExW(w("mfplay.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() {
            return None;
        }
        let p = GetProcAddress(h, c"MFPCreateMediaPlayer".as_ptr() as *const u8)?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, MFPCreateMediaPlayerFn>(p))
    })
}
pub(super) fn open(h: HWND, track: Track) {
    let p = &track.path;
    library::hide(h);
    super::timeline::reset();
    engine::stop();
    if let Some(old) = PLAYER.take() { let _ = unsafe { old.Shutdown() }; }
    POS.set(0); DUR.set(0); PROG.set(0.0); PLAYING.set(false); PENDING.set(0);
    if !engine::start(p) && !windows_open(h,p) {return;}
    ready(h,track);
}

fn windows_open(h:HWND,p:&Path)->bool {
    let Some(create) = mfplay_create() else {
        super::fallback::offer(h,p);
        return false;
    };
    let url = w(&p.display().to_string());
    let mut raw: *mut std::ffi::c_void = std::ptr::null_mut();
    let r = unsafe { create(PCWSTR(url.as_ptr()), true.into(), MFP_OPTION_NONE, std::ptr::null_mut(), windows::Win32::Foundation::HWND(SCREEN_HWND.get() as *mut std::ffi::c_void), &mut raw) };
    let new: Option<IMFPMediaPlayer> = (!raw.is_null()).then(|| unsafe { windows::core::Interface::from_raw(raw) });
    if r.is_err() || new.is_none() {
        SCREEN.with_borrow_mut(|s| *s = ScreenKind::Empty);
        if SCREEN_HWND.get() != 0 {
            unsafe { InvalidateRect(SCREEN_HWND.get() as HWND, std::ptr::null(), 0) };
        }
        drop(new);
        super::fallback::offer(h,p);
        return false;
    }
    if let Some(n) = &new {
        let _ = unsafe { n.SetVolume(volume()) };
    }
    PLAYER.set(new);
    true
}

fn ready(h: HWND,track:Track) {
    let p=&track.path;
    PLAYED.set(false);
    if RATE.get() != 1.0 {
        set_rate(RATE.get());
    }
    set_current(&track);
    if CURRENT.get().is_none() {
        let video = is_video(p);
        let mut rows=folder_of(p);
        rows.retain(|row|is_video(row)==video);
        set_list(rows);
    }
    let at = CURRENT.get();
    let kind = if is_video(p) {
        ScreenKind::Video
    } else {
        let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let total = LIST.with_borrow(Vec::len);
        let ext = p.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
        let sub = if total > 1 { format!("{}   •   {} of {}", ext, at.unwrap_or(0) + 1, total) } else { ext };
        ScreenKind::Audio(name, sub)
    };
    SCREEN.with_borrow_mut(|s| *s = kind);
    if SCREEN_HWND.get() != 0 {
        unsafe { InvalidateRect(SCREEN_HWND.get() as HWND, std::ptr::null(), 0) };
    }
    load_subs(h, &p.with_extension("srt"));
    set_text(h, &format!("{} — {}", p.file_name().unwrap_or_default().to_string_lossy(), t!("Плеер", "Player", ar: "المشغّل", tw: "媒體播放器", uk: "Плеєр", es: "Reproductor", fr: "Lecteur", de: "Player", tr: "Oynatıcı", pl: "Odtwarzacz")));
    WAIT.set(if engine::active(){0}else{1});
    redraw(h);
}

pub(super) fn open_row(h: HWND, i: usize) {
    if let Some(track) = Track::row(i) {
        open(h, track);
    }
}

pub(super) fn step(h: HWND, by: isize) {
    let Some(cur) = CURRENT.get() else { return };
    if let Some(next) = neighbour(LIST.with_borrow(Vec::len), cur, by) {
        open_row(h, next);
    }
}

pub(super) fn read_text(p: &Path) -> Option<String> {
    let small = std::fs::metadata(p).is_ok_and(|m| m.len() < 4 << 20);
    small.then(|| std::fs::read(p).ok()).flatten().and_then(|b| crate::notepad::decode(&b)).map(|d| d.0)
}

pub(super) fn load_subs(h: HWND, p: &Path) {
    let cues = read_text(p).map(|t| srt(&t)).unwrap_or_default();
    SUBS.set(cues);
    SUB_LINE.with_borrow_mut(|s| s.clear());
    layout(h);
}

/// Several files make a playlist of their own; one .m3u is read as a list; one file brings its folder.
pub(super) fn open_all(h: HWND, mut files: Vec<PathBuf>) {
    // subtitles dropped on a film belong to it
    if files.len() == 1 && files[0].extension().is_some_and(|e| e.eq_ignore_ascii_case("srt")) && (engine::active() || PLAYER.with_borrow(Option::is_some)) {
        return load_subs(h, &files[0]);
    }
    if files.len() > 1 {
        files.retain(|f| is_media(f)); // a whole album comes with its cover and texts
        if files.is_empty() { return; }
    }
    if files.len() == 1 && files[0].extension().is_some_and(|e| e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8")) {
        let dir = files[0].parent().map(Path::to_path_buf).unwrap_or_default();
        files = read_text(&files[0]).map(|t| m3u(&t, &dir)).unwrap_or_default();
        files.retain(|f| is_media(f));
        if files.is_empty() {
            return info(h, t!("В списке нет файлов", "The list has no files", ar: "لا توجد ملفات في القائمة", tw: "播放清單中沒有檔案", uk: "У списку немає файлів", es: "La lista no tiene archivos", fr: "La liste ne contient aucun fichier", de: "Die Liste enthält keine Dateien", tr: "Listede dosya yok", pl: "Na liście nie ma plików"));
        }
    } else if files.len() < 2 {
        set_list(vec![]);
        if let Some(track) = files.pop().and_then(Track::file) {
            open(h, track);
        }
        return;
    }
    set_list(files);
    open_row(h, 0);
}

pub(super) fn save_list(h: HWND) {
    let Some(mut to) = save_file(h, "", "*.m3u8|*.m3u8|") else { return };
    if to.extension().is_none() {
        to.set_extension("m3u8");
    }
    let body: String = LIST.with_borrow(|l| l.iter().map(|f| format!("{}\r\n", f.display())).collect());
    if let Err(e) = crate::notepad::write_atomic(&to, body.as_bytes()) {
        info(h, &format!("{}: {e}", to.display()));
    }
}

pub(super) fn set_rate(rate: f32) {
    RATE.set(rate);
    engine::change("speed",rate);
    if let Some(p) = player() {
        let _ = unsafe { p.SetRate(rate) };
    }
}

pub(super) fn state(p: &IMFPMediaPlayer) -> MFP_MEDIAPLAYER_STATE {
    unsafe { p.GetState() }.unwrap_or(MFP_MEDIAPLAYER_STATE_EMPTY)
}

pub(super) fn toggle(h: HWND) {
    if engine::active() {
        let next = !PLAYING.get();
        engine::change("pause",if next {"no"}else{"yes"});
        PLAYING.set(next);
        PENDING.set(2);
        redraw(h);
        return;
    }
    if player().is_none() {
        if let Some(t)=current_file().and_then(Track::file){open(h,t);}
        else if let Some(path)=open_file(h,filter()){open_all(h,vec![path]);}
        return;
    }
    if let Some(p) = player() {
        // the button follows the click at once; MFPlay changes state a little later and `tick` catches up
        let playing = PLAYING.get();
        unsafe {
            let _ = if playing { p.Pause() } else { p.Play() };
        }
        PLAYING.set(!playing);
        PENDING.set(6);
        redraw(h);
    }
}

pub(super) fn time(get: windows::core::Result<PROPVARIANT>) -> i64 {
    get.ok().and_then(|v| i64::try_from(&v).ok()).unwrap_or(0)
}

pub(super) fn position_and_duration(p: &IMFPMediaPlayer) -> (i64, i64) {
    let t100ns: *const GUID = &MFP_POSITIONTYPE_100NS;
    unsafe { (time(p.GetPosition(t100ns)), time(p.GetDuration(t100ns))) }
}

/// While a film plays, Windows neither turns the screen off nor goes to sleep. It holds for this thread until it is taken back.
fn keep_awake(on: bool) {
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    if AWAKE.replace(on) != on {
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | if on { ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { 0 }) };
    }
}

/// The pointer at `now`: how many ticks it has rested there.
pub(super) fn rested((at, ticks): ((i32, i32), u32), now: (i32, i32)) -> ((i32, i32), u32) {
    (now, if at == now { ticks.saturating_add(1) } else { 0 })
}

/// In full screen a pointer that rests for 3 s goes away; the next move brings it back (`WM_SETCURSOR`).
fn hide_resting_pointer(h: HWND) {
    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut pt);
        let rest = rested(REST.get(), (pt.x, pt.y));
        REST.set(rest);
        if FULL.get().is_some() && rest.1 >= 12 && [h, SCREEN_HWND.get() as HWND].contains(&WindowFromPoint(pt)) {
            SetCursor(std::ptr::null_mut());
        }
    }
}

fn engine_tick(h:HWND,s:engine::Status) {
    if s.failed || s.ended {
        engine::stop();
        PLAYING.set(false);
        keep_awake(false);
        super::timeline::reset();
        WAIT.set(0);
        if s.failed {
            if let Some(path)=current_file() && windows_open(h,&path){WAIT.set(1);}
        } else {
            let by=after_end(REPEAT.get(),CURRENT.get(),LIST.with_borrow(Vec::len));
            if let Some(n)=by {step(h,n);}
            else {POS.set(0);PROG.set(0.0);}
        }
        redraw(h);
        return;
    }
    let was=WAIT.get();
    WAIT.set(u32::from(s.loading));
    let changed=SUB_LINE.with_borrow_mut(|line|{
        let cue=SUBS.with_borrow(|c|c.iter().find(|v|v.0<=s.pos && s.pos<v.1).map(|v|v.2.clone()).unwrap_or_default());
        if *line==cue {false}else{*line=cue;true}
    });
    if PENDING.get()>0 {PENDING.set(PENDING.get()-1);} else {PLAYING.set(s.playing);}
    if UI.with_borrow(|u|u.drag!=Some(Part::Seek)) {
        POS.set(s.pos);DUR.set(s.len);
        if s.len>0 {PROG.set((s.pos as f64/s.len as f64).clamp(0.,1.) as f32);}
    }
    keep_awake(s.playing && SCREEN.with_borrow(|k|*k==ScreenKind::Video));
    super::timeline::sample(h,PLAYING.get());
    if !winrust_common::media_library::visible() && (was!=WAIT.get() || changed || SHOWN.get().is_none_or(|prev|prev.playing!=PLAYING.get())) {redraw(h);}
}

pub(super) fn tick(h: HWND) {
    hide_resting_pointer(h);
    if let Some(status)=engine::poll(){return engine_tick(h,status);}
    let Some(p) = player() else { return keep_awake(false) };
    let (pos, len) = position_and_duration(&p);
    let seek_drag = UI.with_borrow(|u| u.drag == Some(Part::Seek));
    let line = SUBS.with_borrow(|s| s.iter().find(|c| c.0 <= pos && pos < c.1).map(|c| c.2.clone()).unwrap_or_default());
    let sub_changed = SUB_LINE.with_borrow_mut(|cur| {
        if *cur != line {
            *cur = line;
            true
        } else {
            false
        }
    });
    POS.set(pos);
    DUR.set(len);
    if len > 0 && !seek_drag {
        PROG.set((pos as f64 / len as f64).clamp(0.0, 1.0) as f32);
    }
    let st = state(&p);
    PLAYED.set(PLAYED.get() || st == MFP_MEDIAPLAYER_STATE_PLAYING);
    if PENDING.get() > 0 {
        PENDING.set(PENDING.get() - 1);
    } else {
        PLAYING.set(st == MFP_MEDIAPLAYER_STATE_PLAYING);
    }
    keep_awake(PLAYING.get() && SCREEN.with_borrow(|s| *s == ScreenKind::Video));
    // MFPlay reports a bad file only through a callback; nothing loaded after 5 s means the same
    if WAIT.get() > 0 {
        if state(&p) != MFP_MEDIAPLAYER_STATE_EMPTY || len > 0 {
            WAIT.set(0);
        } else {
            WAIT.set(WAIT.get() + 1);
            if WAIT.get() > 40 {
                WAIT.set(0);
                if let Some(path) = current_file() { super::fallback::offer(h,&path); }
            }
        }
    } else if st == MFP_MEDIAPLAYER_STATE_STOPPED && PLAYED.take() {
        // the end: nothing else stops it. MFPlay is back at the beginning by now, so the position says nothing
        let by = after_end(REPEAT.get(), CURRENT.get(), LIST.with_borrow(Vec::len));
        if by == Some(0) {
            let _ = unsafe { p.Play() };
        } else if let Some(by) = by { step(h, by) }
    }
    super::timeline::sample(h,PLAYING.get());
    if tick_repaints(SHOWN.get(), shown(), len, sub_changed, WAIT.get() > 0) && (sub_changed || WAIT.get()>0 || SHOWN.get().is_none_or(|prev|prev.playing!=PLAYING.get())) {
        redraw(h);
    }
}

pub(super) fn frac(r: &RECT, x: i32) -> f32 {
    let w = (r.right - r.left).max(1);
    ((x - r.left) as f32 / w as f32).clamp(0.0, 1.0)
}

/// The part of the track, 0..1, that is `seconds` after `pos`, not past the ends; None = nothing to seek in.
pub(super) fn moved(pos: i64, len: i64, seconds: i64) -> Option<f32> {
    (len > 0).then(|| ((pos + seconds * TICKS) as f32 / len as f32).clamp(0.0, 1.0))
}

pub(super) fn seek_by(h: HWND, seconds: i64) {
    if let Some(f) = moved(POS.get(), DUR.get(), seconds) {
        seek_to(f);
        redraw(h);
    }
}

pub(super) fn seek_to(f: f32) {
    super::timeline::commit((DUR.get() as f64*f.clamp(0.,1.) as f64).round() as i64);
}

pub(super) fn seek_ticks(to: i64) {
    let len = DUR.get();
    if len>0 {PROG.set((to as f64 / len as f64) as f32);}
    POS.set(to);
    if len>0 {engine::seek(to);}
    if let Some(p) = player() {
        if len > 0 {
            let _ = unsafe { p.SetPosition(&MFP_POSITIONTYPE_100NS, &PROPVARIANT::from(to)) };
        }
    }
}

