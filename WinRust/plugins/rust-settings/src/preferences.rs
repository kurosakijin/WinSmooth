use super::*;
use windows_sys::Win32::{Globalization::*, UI::Accessibility::{STICKYKEYS, TOGGLEKEYS, FILTERKEYS, MOUSEKEYS}};
use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION as Zone, EnumDynamicTimeZoneInformation, GetDynamicTimeZoneInformation, SetDynamicTimeZoneInformation};
use std::{cell::RefCell, ffi::c_void};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Pref {
    Switch(u32, u32),
    Access(u32, u32, u32),
    Precision, Primary, Speed, DoubleClick, Trails, Scroll, Horizontal, Routing,
    Repeat, Delay, Caret, Duration, Timeout, Locale(u32), TimeZone, Daylight, Printer,
}

use Pref::*;
const SAVE: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;

fn spi(action: u32, param: u32, data: *mut c_void, flags: u32) -> bool {
    unsafe { SystemParametersInfoW(action, param, data, flags) != 0 }
}

fn access(get: u32, set: u32, bit: u32, target: Option<bool>) -> Option<bool> {
    macro_rules! flags {
        ($ty:ty) => {{
            let size = size_of::<$ty>() as u32;
            let mut info = <$ty>::default();
            info.cbSize = size;
            if !spi(get, size, (&raw mut info).cast(), 0) { return None; }
            if let Some(on) = target {
                if on { info.dwFlags |= bit; } else { info.dwFlags &= !bit; }
                if !spi(set, size, (&raw mut info).cast(), SAVE) { return None; }
            }
            Some(info.dwFlags & bit != 0)
        }};
    }
    match get {
        SPI_GETSTICKYKEYS => flags!(STICKYKEYS),
        SPI_GETFILTERKEYS => flags!(FILTERKEYS),
        SPI_GETTOGGLEKEYS => flags!(TOGGLEKEYS),
        SPI_GETMOUSEKEYS => flags!(MOUSEKEYS),
        _ => None,
    }
}

fn precision(target: Option<bool>) -> Option<bool> {
    let mut mouse = [0i32; 3];
    if !spi(SPI_GETMOUSE, 0, mouse.as_mut_ptr().cast(), 0) { return None; }
    if let Some(on) = target {
        mouse[2] = i32::from(on);
        if !spi(SPI_SETMOUSE, 0, mouse.as_mut_ptr().cast(), SAVE) { return None; }
    }
    Some(mouse[2] != 0)
}

fn locale(kind: u32) -> Option<String> {
    let mut buf = [0u16; 256];
    let n = unsafe { GetLocaleInfoEx(null(), kind, buf.as_mut_ptr(), buf.len() as i32) };
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

fn zone() -> Option<Zone> {
    let mut z = Zone::default();
    (unsafe { GetDynamicTimeZoneInformation(&mut z) } != u32::MAX).then_some(z)
}

fn zone_name(z: &Zone) -> String {
    let id = &z.TimeZoneKeyName;
    String::from_utf16_lossy(&id[..id.iter().position(|&x| x == 0).unwrap_or(id.len())])
}

fn zones() -> Vec<Zone> {
    let mut list = Vec::new();
    for index in 0..1024 {
        let mut z = Zone::default();
        if unsafe { EnumDynamicTimeZoneInformation(index, &mut z) } != 0 { break; }
        list.push(z);
    }
    list.sort_by_key(|z| (-z.Bias, zone_name(z)));
    list
}

fn notify(message: u32, group: &'static str) {
    std::thread::spawn(move || unsafe {
        let value = wide(group);
        let data = if group.is_empty() { 0 } else { value.as_ptr() as isize };
        SendMessageTimeoutW(HWND_BROADCAST, message, 0, data, SMTO_ABORTIFHUNG, 500, null_mut());
    });
}

fn set_zone(z: &Zone) -> bool {
    if unsafe { SetDynamicTimeZoneInformation(z) }.is_err() { return false; }
    notify(WM_TIMECHANGE, "");
    true
}

#[repr(C)]
struct PrinterInfo {
    name: *const u16,
    server: *const u16,
    attributes: u32,
}

#[link(name="winspool")]
unsafe extern "system" {
    fn EnumPrintersW(flags: u32, name: *const u16, level: u32, buf: *mut u8, len: u32, needed: *mut u32, count: *mut u32) -> i32;
    fn GetDefaultPrinterW(buf: *mut u16, len: *mut u32) -> i32;
    fn SetDefaultPrinterW(name: *const u16) -> i32;
}

fn default_printer() -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    (unsafe { GetDefaultPrinterW(buf.as_mut_ptr(), &mut len) } != 0 && len > 0)
        .then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
}

pub(crate) fn printers() -> Vec<String> {
    let (mut bytes, mut count) = (0, 0);
    let mut names = Vec::new();
    unsafe {
        EnumPrintersW(6, null(), 4, null_mut(), 0, &mut bytes, &mut count);
        if !(1..=16*1024*1024).contains(&bytes) { return names; }
        let mut buf = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
        let ptr = buf.as_mut_ptr();
        if EnumPrintersW(6, null(), 4, ptr.cast(), bytes, &mut bytes, &mut count) == 0 { return names; }
        let size = size_of_val(&buf[..]);
        if count as usize > size / size_of::<PrinterInfo>() { return names; }
        for item in std::slice::from_raw_parts(ptr.cast::<PrinterInfo>(), count as usize) {
            let offset = (item.name as usize).wrapping_sub(ptr as usize);
            if offset >= size || offset % 2 != 0 { continue; }
            let data = std::slice::from_raw_parts(item.name, (size - offset)/2);
            if let Some(n) = data.iter().position(|&x| x == 0) {
                names.push(String::from_utf16_lossy(&data[..n]));
            }
        }
    }
    names.sort();
    names
}

type Options = Vec<(String, String)>;
thread_local! {
    static PICK: RefCell<Option<(Pref, Options)>> = const { RefCell::new(None) };
}

fn labels(names: &[&str]) -> Options {
    names.iter().enumerate().map(|(i, s)| (i.to_string(), (*s).into())).collect()
}

fn numbers(values: impl IntoIterator<Item=u32>, suffix: &str) -> Options {
    values.into_iter().map(|i| (i.to_string(), format!("{i}{suffix}"))).collect()
}

impl Pref {
    pub(crate) fn listed(self) -> bool {
        !matches!(self, Switch(..) | Access(..) | Precision | Daylight)
    }

    fn actions(self) -> Option<(u32, u32)> {
        Some(match self {
            Switch(get, set) => (get, set),
            Speed => (SPI_GETMOUSESPEED, SPI_SETMOUSESPEED),
            Trails => (SPI_GETMOUSETRAILS, SPI_SETMOUSETRAILS),
            Scroll => (SPI_GETWHEELSCROLLLINES, SPI_SETWHEELSCROLLLINES),
            Horizontal => (SPI_GETWHEELSCROLLCHARS, SPI_SETWHEELSCROLLCHARS),
            Routing => (SPI_GETMOUSEWHEELROUTING, SPI_SETMOUSEWHEELROUTING),
            Repeat => (SPI_GETKEYBOARDSPEED, SPI_SETKEYBOARDSPEED),
            Delay => (SPI_GETKEYBOARDDELAY, SPI_SETKEYBOARDDELAY),
            Caret => (SPI_GETCARETWIDTH, SPI_SETCARETWIDTH),
            Duration => (SPI_GETMESSAGEDURATION, SPI_SETMESSAGEDURATION),
            Timeout => (SPI_GETSCREENSAVETIMEOUT, SPI_SETSCREENSAVETIMEOUT),
            _ => return None,
        })
    }

    fn number(self) -> Option<u32> {
        match self {
            Primary => Some((unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0) as u32),
            DoubleClick => Some(unsafe { GetDoubleClickTime() }),
            Access(get, set, bit) => access(get, set, bit, None).map(u32::from),
            Precision => precision(None).map(u32::from),
            Daylight => zone().filter(|z| z.DaylightDate.wMonth != 0).map(|z| (!z.DynamicDaylightTimeDisabled) as u32),
            _ => {
                let mut n = 0u32;
                spi(self.actions()?.0, 0, (&raw mut n).cast(), 0).then_some(n)
            }
        }
    }

    pub(crate) fn enabled(self) -> Option<bool> { self.number().map(|n| n != 0) }

    fn read(self) -> Option<String> {
        match self {
            TimeZone => zone().map(|z| zone_name(&z)),
            Printer => default_printer(),
            Locale(kind) => locale(kind),
            _ => self.number().map(|n| n.to_string()),
        }
    }

    fn options(self) -> Options {
        match self {
            Primary => labels(&["Left", "Right"]),
            Speed => numbers(1..=20, ""),
            DoubleClick => numbers((100..=900).step_by(50), " ms"),
            Trails => {
                let mut v = vec![("0".into(), "Off".into())];
                v.extend(numbers(2..=7, ""));
                v
            }
            Scroll => {
                let mut v = numbers(1..=100, " lines");
                v[0].1 = "1 line".into();
                v.push((u32::MAX.to_string(), "One screen at a time".into()));
                v
            }
            Horizontal => numbers(1..=100, " characters"),
            Routing => labels(&["Focused window", "Hybrid", "Window under pointer"]),
            Repeat => numbers(0..=31, ""),
            Delay => labels(&["250 ms", "500 ms", "750 ms", "1 second"]),
            Caret => numbers(1..=20, " px"),
            Duration => numbers([5, 7, 15, 30, 60, 300], " seconds"),
            Timeout => [0, 1, 2, 3, 5, 10, 15, 20, 30, 45, 60, 120].into_iter()
                .map(|n| ((n*60).to_string(), if n == 0 { "Off".to_string() } else { format!("{n} min") })).collect(),
            Locale(LOCALE_IFIRSTDAYOFWEEK) => labels(&["Monday","Tuesday","Wednesday","Thursday","Friday","Saturday","Sunday"]),
            Locale(LOCALE_IMEASURE) => labels(&["Metric", "US"]),
            Locale(kind) => {
                let patterns: &[&str] = match kind {
                    LOCALE_SSHORTDATE => &["M/d/yyyy","MM/dd/yyyy","dd/MM/yyyy","d/M/yyyy","yyyy-MM-dd","dd.MM.yyyy","dd-MMM-yy"],
                    LOCALE_SLONGDATE => &["dddd, MMMM d, yyyy","MMMM d, yyyy","dddd, d MMMM yyyy","d MMMM yyyy","dd MMMM yyyy"],
                    LOCALE_SSHORTTIME => &["H:mm","HH:mm","h:mm tt","hh:mm tt"],
                    LOCALE_STIMEFORMAT => &["H:mm:ss","HH:mm:ss","h:mm:ss tt","hh:mm:ss tt"],
                    _ => &[],
                };
                patterns.iter().map(|&v| (v.into(), v.into())).collect()
            }
            Printer => printers().into_iter().map(|name| (name.clone(), name)).collect(),
            TimeZone => zones().iter().map(|z| {
                let mins = z.Bias.unsigned_abs();
                let name = zone_name(z);
                let sign = if z.Bias > 0 { '-' } else { '+' };
                (name.clone(), format!("UTC{sign}{:02}:{:02}  {name}", mins/60, mins%60))
            }).collect(),
            _ => vec![],
        }
    }

    pub(crate) fn text(self) -> String {
        let Some(current) = self.read() else {
            return if self == Printer { "None".into() } else { "Unavailable".into() };
        };
        if matches!(self, TimeZone | Printer) { return current; }
        self.options().into_iter().find(|(key,_)| key == &current).map_or(current, |(_,label)| label)
    }

    pub(crate) fn choices(self) -> Option<(Vec<String>, Option<usize>)> {
        let opts = self.options();
        if opts.is_empty() {
            note(if self == Printer { "No printers found.".into() } else { "No options available.".into() });
            return None;
        }
        let current = self.read();
        let index = opts.iter().position(|(v,_)| Some(v) == current.as_ref());
        let names = opts.iter().map(|(_,s)| s.clone()).collect();
        PICK.set(Some((self, opts)));
        Some((names,index))
    }

    fn write(self, value: &str) -> bool {
        match self {
            Locale(kind) => {
                if unsafe { SetLocaleInfoW(LOCALE_USER_DEFAULT, kind, wide(value).as_ptr()) } == 0 { return false; }
                notify(WM_SETTINGCHANGE, "intl");
                return true;
            }
            Printer => return unsafe { SetDefaultPrinterW(wide(value).as_ptr()) != 0 },
            TimeZone => return zones().iter().find(|z| zone_name(z) == value).is_some_and(set_zone),
            Daylight => return zone().filter(|z| z.DaylightDate.wMonth != 0).is_some_and(|mut z| {
                z.DynamicDaylightTimeDisabled = value == "0";
                set_zone(&z)
            }),
            _ => {}
        }
        let Ok(mut n) = value.parse::<u32>() else { return false };
        match self {
            Primary => spi(SPI_SETMOUSEBUTTONSWAP, n, null_mut(), SAVE),
            DoubleClick => spi(SPI_SETDOUBLECLICKTIME, n, null_mut(), SAVE),
            Access(get, set, bit) => access(get, set, bit, Some(n != 0)).is_some(),
            Precision => precision(Some(n != 0)).is_some(),
            _ => {
                let Some((_, set)) = self.actions() else { return false; };
                match set {
                    SPI_SETMOUSEWHEELROUTING => spi(set, 0, (&raw mut n).cast(), SAVE),
                    SPI_SETKEYBOARDSPEED | SPI_SETKEYBOARDDELAY | SPI_SETWHEELSCROLLLINES |
                    SPI_SETWHEELSCROLLCHARS | SPI_SETSNAPTODEFBUTTON | SPI_SETMOUSETRAILS |
                    SPI_SETBEEP | SPI_SETFONTSMOOTHING | SPI_SETDRAGFULLWINDOWS |
                    SPI_SETSCREENSAVETIMEOUT | SPI_SETSCREENSAVEACTIVE | SPI_SETSHOWSOUNDS |
                    SPI_SETKEYBOARDPREF => spi(set, n, null_mut(), SAVE),
                    _ => spi(set, 0, n as usize as *mut _, SAVE),
                }
            }
        }
    }

    pub(crate) fn apply(self, index: Option<usize>) {
        let target = if let Some(i) = index {
            PICK.take().filter(|(pref,_)| *pref == self).and_then(|(_,opts)| opts.get(i).map(|(v,_)| v.clone()))
        } else if !self.listed() {
            self.enabled().map(|on| u32::from(!on).to_string())
        } else { None };
        let Some(value) = target else { note("Setting unavailable.".into()); return; };
        if self.read().as_ref() == Some(&value) { return; }
        std::thread::spawn(move || {
            if self.write(&value) && self.read() == Some(value) {
                ping();
            } else {
                note("Windows could not apply this setting. Check permissions or policy.".into());
            }
        });
    }
}
