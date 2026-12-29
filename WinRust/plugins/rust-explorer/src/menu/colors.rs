use std::{cell::Cell, sync::atomic::{AtomicU8, Ordering}};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{reg::get_dword, style::{high_contrast, mix, rgb, set_menu_theme}};

#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub bg: u32,
    pub text: u32,
    pub dim: u32,
    pub line: u32,
    pub active: u32,
    pub accent: u32,
    pub light: bool,
    pub contrast: bool,
}

impl Colors {
    fn personalized(light: bool, accent: u32) -> Self {
        let (bg, text) = if light { (0xf9f9f9, 0x171717) } else { (0x2c2c2c, 0xf7f7f7) };
        let accent = accent & 0xffffff;
        let [r, g, b, _] = accent.to_le_bytes();
        let luminance = (299 * r as u32 + 587 * g as u32 + 114 * b as u32) / 1000;
        let ink = if (light && luminance > 130) || (!light && luminance < 155) {
            mix(accent, text, 0.52)
        } else {
            accent
        };
        Self {
            bg, text, light, contrast: false,
            dim: mix(text, bg, 0.22), line: mix(bg, text, 0.13),
            active: mix(mix(bg, text, 0.055), accent, if light { 0.10 } else { 0.16 }),
            accent: ink,
        }
    }

    fn windows() -> Self {
        const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        let light = crate::desk().then(|| get_dword(KEY, "SystemUsesLightTheme")).flatten()
            .or_else(|| get_dword(KEY, "AppsUseLightTheme")).unwrap_or(1) != 0;
        if high_contrast() {
            unsafe {
                let text = GetSysColor(COLOR_MENUTEXT);
                return Self {
                    bg: GetSysColor(COLOR_MENU), text, dim: text, line: text,
                    active: GetSysColor(COLOR_HIGHLIGHT), accent: text, light, contrast: true,
                };
            }
        }
        let accent = get_dword(r"HKCU\Software\Microsoft\Windows\DWM", "AccentColor").unwrap_or(rgb(0, 120, 212));
        Self::personalized(light, accent)
    }

    pub fn selected(self, selected: bool) -> Self {
        if selected && self.contrast {
            let text = unsafe { GetSysColor(COLOR_HIGHLIGHTTEXT) };
            Self { text, dim: text, accent: text, ..self }
        } else {
            self
        }
    }
}

thread_local! {
    static COLORS: Cell<Colors> = Cell::new(Colors::windows());
}

pub(super) fn pal() -> Colors { COLORS.get() }

pub(crate) fn refresh() {
    static MODE: AtomicU8 = AtomicU8::new(0);
    let colors = Colors::windows();
    COLORS.set(colors);
    let mode = if colors.contrast { 1 } else if colors.light { 2 } else { 3 };
    if MODE.swap(mode, Ordering::Relaxed) != mode { set_menu_theme(colors.light); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_highlights_follow_windows_accent_and_mode() {
        for light in [false, true] {
            let a = Colors::personalized(light, 0xff00aaff);
            let b = Colors::personalized(light, 0x00ff8800);
            assert_eq!(a.active, Colors::personalized(light, 0x00aaff).active);
            assert_ne!(a.active, b.active);
            assert_ne!(a.bg, a.active);
            assert_eq!(a.text < a.bg, light);
            assert_ne!(Colors::personalized(light, a.bg).accent, a.bg);
        }
    }
}
