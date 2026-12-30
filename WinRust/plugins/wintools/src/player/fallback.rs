use super::state::*;
use crate::gui::*;
use std::path::{Path,PathBuf};
use winrust_common::{dialog::*,reg,t};

fn vlc() -> Option<PathBuf> {
    let dirs = [r"HKLM\SOFTWARE\VideoLAN\VLC", r"HKLM\SOFTWARE\WOW6432Node\VideoLAN\VLC"]
        .into_iter().filter_map(|k| reg::get_text(k,"InstallDir").map(PathBuf::from))
        .chain(["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"].into_iter()
            .filter_map(std::env::var_os).map(|p| PathBuf::from(p).join(r"VideoLAN\VLC")));
    dirs.filter(|p| p.is_absolute() && !p.starts_with(r"\\") && p.join("libvlc.dll").is_file())
        .map(|p| p.join("vlc.exe")).find(|p| p.is_file())
}

pub(super) fn offer(h: HWND, path: &Path) {
    WAIT.set(0);
    if let Some(old) = PLAYER.take() { let _ = unsafe { old.Shutdown() }; }
    PLAYING.set(false);
    redraw(h);
    if !path.is_file() {
        info(h,t!("Файл недоступен.", "This file is no longer available."));
        return;
    }
    if SCREEN.with_borrow(|kind| matches!(kind, ScreenKind::Audio(..))) && winrust_common::audio::default_device(false).is_none() {
        info(h,t!("Нет устройства вывода звука.", "No audio output is available. Connect speakers or headphones, then reopen the track."));
        return;
    }
    let Some(app) = vlc() else {
        info(h,t!("Нет доступного декодера.", "Neither WinSmooth nor Windows could decode this file. Check the file or repair Media Player."));
        return;
    };
    let choice = ask(h,&DialogSpec {
        title:"Media Player".into(), brand:"Media Player".into(),
        heading:t!("Открыть в VLC?", "Try VLC media player?").into(),
        body:t!("Встроенные кодеки и Windows не смогли открыть файл.", "WinSmooth and Windows couldn’t play this file. VLC is installed and can try opening it once.").into(),
        bullets:vec![path.file_name().unwrap_or_default().to_string_lossy().into_owned()],
        icon:"\u{E768}", icon_tone:Tone::Accent, layout:ButtonLayout::Row, default_id:BTN_CANCEL,
        buttons:vec![DialogButton::new(BTN_PRIMARY,t!("Открыть в VLC","Open in VLC"),Some(Tone::Accent)),
                     DialogButton::new(BTN_CANCEL,t!("Отмена","Cancel"),None)],
    });
    if choice==BTN_PRIMARY {
        let result=std::path::absolute(path).and_then(|file|
            std::process::Command::new(app).arg("--").arg(file).spawn());
        if let Err(e)=result { info(h,&e.to_string()); }
    }
}
