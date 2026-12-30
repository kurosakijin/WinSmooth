use super::*;
use std::mem::size_of_val;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub(crate) enum Action { Drivers, Rename, Copy(usize), Toggle(usize) }

thread_local! { static CLOSED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
struct Specs {
    cpu: String, freq: String, ram: String, speed: String,
    gpu: String, cards: Vec<String>, storage: String, used: String, model: String,
}
static SPECS: OnceLock<Specs> = OnceLock::new();

fn ram_speed(table: &[u8]) -> Option<u16> {
    let mut bytes = table.get(8..)?;
    let mut max = None;
    while bytes.len() >= 4 && bytes[0] != 127 {
        let len = bytes[1] as usize;
        if len < 4 || len > bytes.len() { break; }
        if bytes[0] == 17 {
            let number = |i: usize| bytes[..len].get(i..i+2)
                .map(|v| u16::from_le_bytes([v[0], v[1]])).filter(|v| *v != 0 && *v != u16::MAX);
            if number(12).is_some() {
                max = max.max(number(32).or_else(|| number(21)));
            }
        }
        bytes = &bytes[len..];
        let Some(end) = bytes.windows(2).position(|v| v == [0, 0]) else { break };
        bytes = &bytes[end+2..];
    }
    max
}

fn speed() -> String {
    let sig = u32::from_be_bytes(*b"RSMB");
    unsafe {
        let n = GetSystemFirmwareTable(sig, 0, null_mut(), 0);
        if !(8..=4194304).contains(&n) { return String::new(); }
        let mut data = vec![0; n as usize];
        if GetSystemFirmwareTable(sig, 0, data.as_mut_ptr().cast(), n) != n { return String::new(); }
        ram_speed(&data).map_or_else(String::new, |v| format!("Speed: {v} MT/s"))
    }
}

fn capacity(bytes: u64) -> String {
    if bytes >= 1 << 40 { format!("{:.2} TB", bytes as f64 / (1u64 << 40) as f64) }
    else { format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64) }
}

fn installed_video() -> Vec<(String, u64)> {
    use windows_sys::Win32::System::Registry::{RegGetValueW,RRF_RT_REG_QWORD};
    let mut adapters = std::collections::HashSet::new();
    let mut out = Vec::new();
    for i in 0..64 {
        let Some(path) = sys::string(HKEY_LOCAL_MACHINE,r"HARDWARE\DEVICEMAP\VIDEO",&format!(r"\Device\Video{i}")) else { continue };
        let Some(key) = path.strip_prefix(r"\Registry\Machine\") else { continue };
        let Some((adapter,_)) = key.rsplit_once('\\') else { continue };
        let Some(device) = sys::string(HKEY_LOCAL_MACHINE,key,"MatchingDeviceId") else { continue };
        if !device.to_ascii_lowercase().starts_with("pci\\") { continue; }
        let Some(name) = sys::string(HKEY_LOCAL_MACHINE,key,"DriverDesc") else { continue };
        let (mut size,mut len) = (0u64,8u32);
        let ok = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE,wide(key).as_ptr(),wide("HardwareInformation.qwMemorySize").as_ptr(),
            RRF_RT_REG_QWORD,null_mut(),(&mut size as *mut u64).cast(),&mut len) };
        if ok == 0 && size != 0 && adapters.insert(adapter.to_ascii_lowercase()) { out.push((name,size)); }
    }
    out
}

fn video() -> (String, Vec<String>) {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    let physical = installed_video();
    let mut remaining = physical.clone();
    let mut cards = vec![];
    let mut bytes = 0;
    let mut basic = std::collections::HashSet::new();
    unsafe {
        if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
            for i in 0..32 {
                let Ok(device) = factory.EnumAdapters1(i) else { break };
                let Ok(info) = device.GetDesc1() else { continue };
                if info.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 { continue; }
                let n = info.Description.iter().position(|&v| v == 0).unwrap_or(info.Description.len());
                let name = String::from_utf16_lossy(&info.Description[..n]).trim().to_owned();
                if name.is_empty() || name.eq_ignore_ascii_case("Microsoft Basic Render Driver") { continue; }
                let matches = |v: &(String,u64)| v.0.eq_ignore_ascii_case(&name);
                let size = if let Some(idx) = remaining.iter().position(matches) {
                    remaining.remove(idx).1
                } else {
                    if physical.iter().any(matches) || !basic.insert((info.AdapterLuid.LowPart, info.AdapterLuid.HighPart)) { continue; }
                    info.DedicatedVideoMemory as u64
                };
                bytes += size;
                cards.push(if size > 0 { format!("{name} ({})", capacity(size)) } else { name });
            }
        }
    }
    for (name,size) in remaining {
        bytes += size;
        cards.push(format!("{name} ({})",capacity(size)));
    }
    (if bytes == 0 { "—".into() } else { format!("{:.0} GB",bytes as f64 / (1u64 << 30) as f64) }, cards)
}

fn read() -> Specs {
    let mut kb = 0;
    let ram = if unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) } != 0 && kb > 0 {
        capacity(kb * 1024)
    } else { "—".into() };
    let freq = sys::dword(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz")
        .map_or_else(String::new, |mhz| format!("{:.2} GHz", mhz as f64 / 1000.0));
    let (gpu, cards) = video();
    let (free, total) = power::drives().iter().filter(|d| !disk::external(d.0)).fold((0, 0), |(f, t), &(_, free, total)| (f+free, t+total));
    let storage = if total > 0 { capacity(total) } else { "—".into() };
    let used = if total > 0 { drive_used_text(&capacity(total.saturating_sub(free)), &storage) } else { String::new() };
    let model = sys::string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName").unwrap_or_default();
    Specs { cpu: cpu_name(), freq, ram, speed: speed(), gpu, cards, storage, used, model }
}
pub(super) fn hardware() { SPECS.get_or_init(read); }

struct Group {
    title: String,
    values: Vec<(String, String)>,
}

fn groups(a: &App, specs: &Specs) -> Vec<Group> {
    let mut sections = Vec::<Group>::new();
    for row in &a.pages[ABOUT_PAGE].rows {
        match row {
            Row::Header(name) => sections.push(Group { title: name.clone(), values: vec![] }),
            Row::Info(name, value) => if let Some(g) = sections.last_mut() { g.values.push((name.clone(), value.clone())); },
            _ => {}
        }
    }
    if let Some(g) = sections.first_mut() {
        g.title = "Device info".into();
        if let Some((name, _)) = g.values.first_mut() { *name = "Device name".into(); }
        if let Some((_, value)) = g.values.get_mut(1) {
            if !specs.freq.is_empty() { *value = format!("{} ({})", specs.cpu, specs.freq); }
        }
        if let Some((name, value)) = g.values.get_mut(2) {
            *name = "Installed RAM".into();
            if specs.ram != "—" {
                *value = if *value == specs.ram { specs.ram.clone() } else { format!("{} ({} usable)", specs.ram, value) };
            }
        }
        for (i, card) in specs.cards.iter().enumerate() {
            g.values.push((if i == 0 { "Graphics card".into() } else { String::new() }, card.clone()));
        }
        g.values.push(("Storage".into(), specs.used.clone()));
        g.values.push(("System type".into(), format!("{}-bit operating system, {} processor", usize::BITS,
            if cfg!(target_arch = "aarch64") { "ARM64" } else { "x64-based" })));
    }
    for g in &mut sections {
        if g.title == "Windows" { g.title = "Windows specifications".into(); }
    }
    sections
}

fn columns(w: i32) -> i32 { ((w + 14) / 212).clamp(1, 4) }
fn device_y(w: i32) -> i32 { 113 + (4 + columns(w) - 1) / columns(w) * 166 + 42 }
fn expanded(i: usize) -> bool { CLOSED.get() & (1 << i) == 0 }

fn layout(a: &App, cw: i32, mut visit: impl FnMut(usize, i32, &Group)) -> i32 {
    let (l, r) = col(cw, a.dpi);
    let mut y = device_y((r - l) * 96 / a.dpi) + 144;
    for (i, g) in groups(a, SPECS.get_or_init(read)).iter().enumerate() {
        visit(i, y, g);
        y += 68;
        if expanded(i) { y += 20 + g.values.len() as i32 * 25; }
        y += 4;
    }
    y + 20
}

pub(super) fn max_scroll(a: &App, cw: i32, ch: i32) -> i32 {
    (layout(a, cw, |_, _, _| {}) - ch * 96 / a.dpi).max(0)
}

pub(super) fn hit(a: &App, cw: i32, x: i32, y: i32) -> Option<Action> {
    let (l, r) = col(cw, a.dpi);
    if x < l || x >= r || y < HEAD * a.dpi / 96 { return None; }
    let right = (r - x) * 96 / a.dpi;
    let y = y * 96 / a.dpi + a.scroll;
    let top = device_y((r - l) * 96 / a.dpi);
    if (top+18..top+50).contains(&y) && (16..146).contains(&right) { return Some(Action::Rename); }
    if (top+72..top+140).contains(&y) { return Some(Action::Drivers); }
    let mut action = None;
    layout(a, cw, |i, start, _| {
        if (start..start+68).contains(&y) {
            action = Some(if (44..134).contains(&right) && (start+18..start+50).contains(&y) {
                Action::Copy(i)
            } else { Action::Toggle(i) });
        }
    });
    action
}

fn copy(hwnd: HWND, text: &str) -> bool {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    let buf = wide(text);
    unsafe {
        let data = GlobalAlloc(GMEM_MOVEABLE, size_of_val(buf.as_slice()));
        if data.is_null() { return false; }
        let dst = GlobalLock(data);
        if dst.is_null() { GlobalFree(data); return false; }
        std::ptr::copy_nonoverlapping(buf.as_ptr(), dst.cast(), buf.len());
        GlobalUnlock(data);
        if OpenClipboard(hwnd) == 0 { GlobalFree(data); return false; }
        let ok = EmptyClipboard() != 0 && !SetClipboardData(13, data).is_null();
        CloseClipboard();
        if !ok { GlobalFree(data); }
        ok
    }
}

pub(super) unsafe fn press(hwnd: HWND, action: Action) {
    match action {
        Action::Drivers => unsafe { goto(hwnd, DRIVER_PAGE) },
        Action::Rename => {
            let mut path = [0; 260];
            let n = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), path.len() as u32) } as usize;
            let path = std::path::PathBuf::from(String::from_utf16_lossy(&path[..n.min(path.len())])).join("SystemPropertiesComputerName.exe");
            if n == 0 || n >= 260 || std::process::Command::new(path).spawn().is_err() {
                note("Could not open computer name settings.".into());
            }
        }
        Action::Copy(i) => {
            let text = APP.with_borrow(|a| groups(a, SPECS.get_or_init(read)).get(i).map(|g|
                g.values.iter().map(|(name, value)| format!("{name}\t{value}")).collect::<Vec<_>>().join("\r\n")));
            if let Some(text) = text {
                note(if copy(hwnd, &text) { "Copied" } else { "Clipboard unavailable" }.into());
            }
        }
        Action::Toggle(i) => {
            CLOSED.set(CLOSED.get() ^ (1 << i));
            unsafe { clamp_scroll(hwnd, 0); }
        }
    }
    unsafe { InvalidateRect(hwnd, null(), 0); }
}

pub(super) fn paint(mem: HDC, a: &App, t: &Theme, cw: i32, scroll: i32, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    let (left, right) = col(cw, a.dpi);
    let w = (right-left) * 96 / a.dpi;
    let cols = columns(w);
    let rect = |x, y, width, height| RECT {
        left: left + p(x), right: left + p(x + width), top: p(y) - scroll, bottom: p(y + height) - scroll,
    };
    let specs = SPECS.get_or_init(read);
    let video_label = match specs.cards.len() {
        0 => "No adapter details",
        1 => specs.cards[0].as_str(),
        _ => "Multiple GPUs installed",
    };
    let items = [
        ("\u{E950}", "Processor", specs.cpu.as_str(), specs.freq.as_str()),
        ("\u{E964}", "Installed RAM", &specs.ram, &specs.speed),
        ("\u{E7F4}", "Graphics card", &specs.gpu, video_label),
        ("\u{EDA2}", "Storage", &specs.storage, &specs.used),
    ];
    let radius = |v| if t.square { 0 } else { p(v) };
    unsafe {
        glass::with_canvas(mem, |g| {
            let panel = |r: RECT, d| {
                glass::fill_rounded_on(g, r, mix(t.card, rgb(0, 0, 0), if t.light { 0.12 } else { 0.15 }), 1.0, radius(d));
                glass::fill_rounded_on(g, inset(r, 1), t.card, 1.0, radius(d));
            };
            let button = |ink: &mut Ink, r, text| {
                glass::fill_rounded_on(g, r, mix(t.card, t.fg, 0.065), 1.0, radius(5));
                ink.body(14.0, text, r, t.fg, DT_CENTER);
            };
            let width = ((w - 4 - 14 * (cols - 1)) / cols).min(198);
            for (i, (icon, title, value, sub)) in items.into_iter().enumerate() {
                let x = 2 + i as i32 % cols * (width+14);
                let y = 113 + i as i32 / cols * 166;
                panel(rect(x, y, width, 152), 8);
                ink.icon(13.0, icon, rect(x+16, y+12, 18, 20), t.dim, DT_LEFT);
                ink.body(12.0, title, rect(x+36, y+12, width-48, 20), t.dim, DT_LEFT);
                let mut lines = vec![String::new()];
                for word in value.split_whitespace() {
                    let current = lines.last_mut().unwrap();
                    if !current.is_empty() && current.chars().count() + word.chars().count() > 17 {
                        lines.push(word.to_string());
                    } else {
                        if !current.is_empty() { current.push(' '); }
                        current.push_str(word);
                    }
                }
                for (j, line) in lines.iter().take(4).enumerate() {
                    ink.bold(16.0, line, rect(x+16, y+38+j as i32*21, width-30, 22), t.fg, DT_LEFT);
                }
                ink.body(12.0, sub, rect(x+16, y+120, width-26, 20), t.dim, DT_LEFT);
            }
            let y = device_y(w);
            panel(rect(2, y, w-4, 68), 4);
            let name = sys::string(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\ComputerName\ComputerName", "ComputerName")
                .unwrap_or_else(|| std::env::var("COMPUTERNAME").unwrap_or_default());
            ink.body(14.0, &name, rect(18, y+13, w-172, 23), t.fg, DT_LEFT);
            ink.body(12.0, &specs.model, rect(18, y+34, w-172, 20), t.dim, DT_LEFT);
            button(ink, rect(w-146, y+18, 130, 32), "Rename this PC");
            panel(rect(2, y+72, w-4, 68), 4);
            ink.icon(19.0, "\u{E772}", rect(18, y+72, 24, 68), t.fg, DT_LEFT);
            ink.body(14.0, "Devices and drivers", rect(60, y+84, w-106, 23), t.fg, DT_LEFT);
            ink.body(12.0, "Hardware status, providers and driver versions", rect(60, y+106, w-106, 20), t.dim, DT_LEFT);
            ink.icon(12.0, "\u{E76C}", rect(w-36, y+72, 20, 68), t.dim, DT_LEFT);
            layout(a, cw, |i, y, group| {
                let ext = if expanded(i) { 20 + 25 * group.values.len() as i32 } else { 0 };
                panel(rect(2, y, w - 4, 68 + ext), 4);
                ink.icon(19.0, "\u{E946}", rect(18, y, 24, 68), t.fg, DT_LEFT);
                ink.body(14.0, &group.title, rect(60, y, w-200, 68), t.fg, DT_LEFT);
                button(ink, rect(w-134, y+18, 90, 32), "Copy");
                ink.icon(11.0, if ext > 0 { "\u{E70E}" } else { "\u{E70D}" },
                    rect(w-42, y, 36, 68), t.fg, DT_CENTER);
                if ext > 0 {
                    glass::fill_rounded_on(g, rect(2, y+67, w-4, 1), t.bg, 1.0, 0);
                    let indent = if w < 500 { 16 } else { 60 };
                    let split = indent + 114;
                    for (j, (name, value)) in group.values.iter().enumerate() {
                        let row = y + 76 + j as i32 * 25;
                        ink.body(14.0, name, rect(indent, row, 111, 22), t.fg, DT_LEFT);
                        ink.body(14.0, value, rect(split, row, w-split-16, 22), t.dim, DT_LEFT);
                    }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_wrap_above_device_at_each_width() {
        for width in 320..=1100 {
            let n = columns(width);
            assert!(n * 198 + (n - 1) * 14 <= width);
            assert!(device_y(width) > 113 + 3 / n * 166 + 152);
        }
        assert_eq!(columns(668), 3);
    }

    #[test]
    fn memory_speed_uses_configured_rate() {
        let mut data = vec![0; 44];
        data[8] = 17;
        data[9] = 34;
        data[20] = 1;
        data[29..31].copy_from_slice(&6400u16.to_le_bytes());
        data[40..42].copy_from_slice(&5600u16.to_le_bytes());
        assert_eq!(ram_speed(&data), Some(5600));
        assert_eq!(ram_speed(&data[..29]), None);
    }
}
