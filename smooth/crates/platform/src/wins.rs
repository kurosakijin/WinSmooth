//! Open windows: which there are, whose they are, and what can be done with them.
pub mod snap;
pub mod displays;
use crate::image::{self, Pixels};
use crate::util::{file_stem, hwnd, id, process_path, reg_keys, reg_text, text};
use crate::Post;
use smooth_core::layout::land;
use smooth_core::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    /// The app's own id if it has one.
    pub aumid: String,
    pub exe: String,
    pub pid: u32,
    pub minimized: bool,
    pub monitor: isize,
}

#[derive(Clone)]
struct Owner {
    aumid: String,
    exe: String,
    pid: u32,
}

/// Remembers who owns which window, so listing them is cheap.
#[derive(Default)]
pub struct Lister {
    owners: RefCell<HashMap<isize, Owner>>,
}

fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4);
    }
    v != 0
}
pub fn title(h: isize) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// A transparent window that lets clicks through.
fn click_through(ex: WINDOW_EX_STYLE) -> bool {
    ex.contains(WS_EX_TRANSPARENT | WS_EX_LAYERED)
}
/// Overlays that never take focus or clicks do not count as full-screen apps.
fn overlay_style(ex: WINDOW_EX_STYLE) -> bool {
    click_through(ex) || ex.contains(WS_EX_NOACTIVATE)
}

/// Would the taskbar show it?
fn on_taskbar(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if click_through(ex) {
            return false;
        }
        let forced = ex.contains(WS_EX_APPWINDOW);
        if !forced && (ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return false;
        }
        // Apps may ask the taskbar to leave a window out.
        if !GetPropW(h, w!("ITaskList_Deleted")).is_invalid() || cloaked(h) {
            return false;
        }
        !matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

fn window_aumid(h: HWND) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let t = v.to_string();
        (!t.is_empty()).then_some(t)
    }
}
fn process_aumid(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 256], 256u32);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(p);
        r.is_ok().then(|| text(&b))
    }
}
// Windows may put a DWM proxy in front of a hung app. Use the proxy for
// clicks and the original window for its process, app identity and icon.
fn ghost_source(h: HWND) -> Option<HWND> {
    if class(h) != "Ghost" { return None; }
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    unsafe {
        let module = GetModuleHandleW(w!("user32.dll")).ok()?;
        let addr = GetProcAddress(module, s!("HungWindowFromGhostWindow"))?;
        let source: unsafe extern "system" fn(HWND) -> HWND = std::mem::transmute(addr);
        let original = source(h);
        (original != h && IsWindow(Some(original)).as_bool()).then_some(original)
    }
}

fn owner_of(h: HWND) -> Owner {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // Store apps live inside a frame that belongs to someone else.
        if class(h) == "ApplicationFrameWindow" {
            if let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(c, Some(&mut pid));
            }
        }
        let mut exe = process_path(pid).unwrap_or_default();
        if let Some(installed) = updated_program(&exe).filter(|p| std::path::Path::new(p).is_file()) {
            exe.truncate(installed.len());
        }
        Owner { aumid: window_aumid(h).or_else(|| process_aumid(pid)).unwrap_or_default(), exe, pid }
    }
}

fn updated_program(path: &str) -> Option<&str> {
    let lower = path.to_ascii_lowercase();
    let (base, suffix) = lower.rsplit_once(".exe.pre-")?;
    let (kind, stamp) = suffix.strip_suffix(".bak")?.rsplit_once('-')?;
    (matches!(kind, "shell-tools" | "catalog" | "apps") && stamp.len() == 14 && stamp.bytes().all(|c| c.is_ascii_digit()))
        .then(|| &path[..base.len() + 4])
}

#[test]
fn live_update_uses_the_installed_program_for_task_identity() {
    assert_eq!(updated_program(r"C:\Apps\Explorer.exe.pre-shell-tools-20261231090909.bak"), Some(r"C:\Apps\Explorer.exe"));
    assert_eq!(updated_program(r"C:\Apps\Other.exe.pre-example.bak"), None);
}

impl Lister {
    /// Front to back.
    pub fn list(&self) -> Vec<Win> {
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
            unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
            true.into()
        }
        let mut all: Vec<HWND> = Vec::with_capacity(256);
        unsafe {
            let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
        }
        let mut owners = self.owners.borrow_mut();
        all.retain(|h| on_taskbar(*h));
        let proxies: HashMap<_, _> = all.iter().filter_map(|&h| {
            ghost_source(h).map(|source| (id(h), id(source)))
        }).collect();
        let out: Vec<Win> = all
            .into_iter()
            .filter(|h| !proxies.values().any(|&source| source == id(*h)))
            .filter_map(|h| {
                let t = title(id(h));
                if t.is_empty() {
                    return None;
                }
                let source = proxies.get(&id(h)).copied().unwrap_or_else(|| id(h));
                let real = hwnd(source);
                let cls = class(real);
                let entry = owners.entry(source).or_insert_with(|| owner_of(real));
                if (entry.pid != pid(real) && cls != "ApplicationFrameWindow")
                    || (entry.exe.is_empty() && entry.aumid.is_empty())
                {
                    *entry = owner_of(real);
                }
                let mut o = entry.clone();
                if let Some(id) = crate::viewers::window_id(&cls, &o.exe) { o.aumid = id.to_owned(); }
                else if cls.starts_with("wintools-") && (o.exe.is_empty() || o.exe.to_ascii_lowercase().ends_with(r"\wintools\wintools.exe")) {
                    o.aumid.clone_from(&cls);
                }
                if is_shell_overlay(&cls, &o.exe) || start_identity(&o.aumid) {
                    return None;
                }
                let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize };
                Some(Win { hwnd: id(h), title: t, aumid: o.aumid, exe: o.exe, pid: o.pid, minimized: unsafe { IsIconic(h).as_bool() }, monitor })
            })
            .collect();
        let live: std::collections::HashSet<isize> = out.iter().map(|w| w.hwnd).collect();
        owners.retain(|h, _| live.contains(h) || proxies.values().any(|source| source == h));
        out
    }
}

/// The icon a window shows for itself. It may have to answer first, so not for the thread of the interface.
pub fn icon(h: isize) -> Option<Pixels> {
    let w = ghost_source(hwnd(h)).unwrap_or_else(|| hwnd(h));
    let asked = |kind: u32| unsafe {
        let mut out = 0usize;
        SendMessageTimeoutW(w, WM_GETICON, WPARAM(kind as usize), LPARAM(0), SMTO_ABORTIFHUNG, 300, Some(&mut out));
        out
    };
    let of_class = |i| unsafe { GetClassLongPtrW(w, i) };
    // These belong to the window and are not ours to destroy.
    let read = |i: usize| (i != 0).then(|| image::from_hicon(HICON(i as _))).flatten();
    let own = if hung(id(w)) { None } else {
        [ICON_BIG, ICON_SMALL2, ICON_SMALL].into_iter().find_map(|k| read(asked(k)))
    };
    own.or_else(|| [GCLP_HICON, GCLP_HICONSM].into_iter().find_map(|i| read(of_class(i)))).map(image::trim)
}

pub fn foreground() -> isize {
    unsafe { id(GetForegroundWindow()) }
}
/// Does the program in front show a menu? `known` are the windows on the taskbar, which are none.
pub fn menu_of(process: u32, known: impl Fn(isize) -> bool) -> bool {
    let h = foreground();
    if process == 0 || pid(hwnd(h)) != process {
        return false;
    }
    unsafe {
        // An ordinary menu belongs to a window that stays hidden, others are a window themselves.
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let open = GetGUIThreadInfo(GetWindowThreadProcessId(hwnd(h), None), &mut i).is_ok() && (i.flags & (GUI_INMENUMODE | GUI_POPUPMENUMODE)).0 != 0;
        open || !known(h) && IsWindowVisible(hwnd(h)).as_bool() && !IsIconic(hwnd(h)).as_bool()
    }
}
/// The window itself, or the main one if it is a dialog of it.
pub fn root_owner(h: isize) -> isize {
    unsafe { id(GetAncestor(hwnd(h), GA_ROOTOWNER)) }
}
pub fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
pub fn exists(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}
pub fn activate(h: isize) {
    unsafe {
        let w = hwnd(h);
        // Windows refuses this for programs that run as administrator, but lets us switch to them,
        // which brings them back as well.
        if IsIconic(w).as_bool() && !ShowWindowAsync(w, SW_RESTORE).as_bool() {
            crate::util::foreground(w);
            SwitchToThisWindow(w, true);
        }
    }
    front(h);
}
/// Give it the keyboard, whatever state it is in.
pub fn front(h: isize) {
    // Bring its open dialog, if there is one.
    let popup = unsafe { GetLastActivePopup(hwnd(h)) };
    let target = if popup.is_invalid() || popup != hwnd(h) && shell_overlay(id(popup)) { hwnd(h) } else { popup };
    crate::util::foreground(target);
}

/// Let whoever wants to come to the front, as far as this is ours to give.
pub fn let_forward() {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Where a window ends up when it is dropped somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub monitor: isize,
    /// What will be seen of it, on the desktop.
    pub seen: Rect,
    /// Its real place, which includes the invisible edges that are there to be grabbed.
    place: Rect,
    maximized: bool,
}
fn from(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// Where window `h` goes when it is dropped at that point of the desktop. A maximised one stays
/// maximised and a full-screen one full-screen, so on the screen they are on they go nowhere.
/// Others keep their size.
pub fn landing(h: isize, x: i32, y: i32) -> Option<Landing> {
    unsafe {
        let w = hwnd(h);
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let info = |m: HMONITOR| {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(m, &mut i).as_bool().then_some(i)
        };
        let dpi = |m: HMONITOR| {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            x as f32
        };
        let (was, to) = (MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST));
        let (old, new) = (info(was)?, info(to)?);
        let hidden = IsIconic(w).as_bool();
        let maximized = IsZoomed(w).as_bool() || hidden && p.flags.contains(WPF_RESTORETOMAXIMIZED);
        if maximized && !hidden && was == to {
            return None;
        }
        let mut place = from(p.rcNormalPosition);
        let mut edges = [0.0; 4];
        if !hidden && !maximized {
            let mut r = RECT::default();
            GetWindowRect(w, &mut r).ok()?;
            place = from(r);
            if r == old.rcMonitor {
                let all = from(new.rcMonitor);
                return (was != to).then_some(Landing { monitor: id_of(to), seen: all, place: all, maximized });
            }
            let mut q = RECT::default();
            if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_ok() {
                edges = [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.max(0) as f32);
            }
        }
        let k = dpi(to) / dpi(was);
        let [l, t, r, b] = edges;
        let seen = land(((place.w - l - r) * k, (place.h - t - b) * k), (x as f32, y as f32), from(new.rcWork));
        let place = rect(seen.x - l * k, seen.y - t * k, seen.w + (l + r) * k, seen.h + (t + b) * k);
        Some(Landing { monitor: id_of(to), seen: if maximized { from(new.rcWork) } else { seen }, place, maximized })
    }
}
/// Move it there. `false` when Windows does not allow it, because the program
/// runs as administrator. A program that hangs moves when it is back.
pub fn move_to(h: isize, l: &Landing) -> bool {
    unsafe {
        let (w, r) = (hwnd(h), l.place);
        if IsIconic(w).as_bool() || IsZoomed(w).as_bool() {
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                flags: WPF_ASYNCWINDOWPLACEMENT,
                showCmd: SW_SHOWNOACTIVATE.0 as u32,
                rcNormalPosition: RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 },
                ..Default::default()
            };
            if SetWindowPlacement(w, &p).is_err() {
                return false;
            }
        }
        // On a screen with another scale it changes its size by itself, so it is told twice.
        for _ in 0..2 {
            if SetWindowPos(w, None, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_err() {
                return false;
            }
        }
        if l.maximized {
            let _ = ShowWindowAsync(w, SW_MAXIMIZE);
        }
        true
    }
}
fn id_of(m: HMONITOR) -> isize {
    m.0 as isize
}
pub fn set_desktop_window(h: isize, owner: u32, restore: bool) -> bool {
    let w = hwnd(h);
    unsafe {
        owner != 0 && pid(w) == owner &&
            ShowWindowAsync(w, if restore { SW_SHOWNOACTIVATE } else { SW_SHOWMINNOACTIVE }).as_bool()
    }
}

pub fn minimize(h: isize) {
    unsafe {
        // A program that runs as administrator does not take this from us, but it does take the command of its own menu.
        if !ShowWindowAsync(hwnd(h), SW_MINIMIZE).as_bool() {
            let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
        }
    }
}
/// Win+Up and Win+Down, for a window that has the buttons for it.
pub fn resize(h: isize, up: bool) {
    unsafe {
        let w = hwnd(h);
        let style = GetWindowLongW(w, GWL_STYLE) as u32;
        let (needs, to) = match (up, IsZoomed(w).as_bool()) {
            (true, _) => (WS_MAXIMIZEBOX, SW_MAXIMIZE),
            (false, true) => (WS_MAXIMIZEBOX, SW_RESTORE),
            (false, false) => (WS_MINIMIZEBOX, SW_MINIMIZE),
        };
        if style & needs.0 != 0 {
            let _ = ShowWindowAsync(w, to);
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum MinGroup { All, Others, Peek }

thread_local! {
    static MINIMIZED: RefCell<Vec<(MinGroup, isize, u32)>> = const { RefCell::new(Vec::new()) };
    static STRETCHED: RefCell<HashMap<isize, (u32, RECT)>> = RefCell::new(HashMap::new());
}

pub fn minimize_group(group: MinGroup, restore: bool, windows: &[Win]) {
    let front = foreground();
    MINIMIZED.with_borrow_mut(|saved| unsafe {
        saved.retain(|&(_, h, p)| exists(h) && pid(hwnd(h)) == p && IsIconic(hwnd(h)).as_bool());
        if restore || group == MinGroup::Others && saved.iter().any(|s| s.0 == group) {
            saved.retain(|&(set, h, _)| {
                if set != group { return true; }
                let _ = ShowWindowAsync(hwnd(h), SW_SHOWNOACTIVATE);
                false
            });
            return;
        }
        for w in windows.iter().rev() {
            if group == MinGroup::Others && w.hwnd == front { continue; }
            let h = hwnd(w.hwnd);
            if pid(h) != w.pid || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool()
                || GetWindowLongW(h, GWL_STYLE) as u32 & WS_MINIMIZEBOX.0 == 0 { continue; }
            if ShowWindowAsync(h, SW_SHOWMINNOACTIVE).as_bool() {
                saved.push((group, w.hwnd, w.pid));
            }
        }
    });
}

pub fn stretch(up: bool) {
    let h = foreground();
    let w = hwnd(h);
    STRETCHED.with_borrow_mut(|saved| unsafe {
        if GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 || IsZoomed(w).as_bool() { return; }
        let mut r = RECT::default();
        if GetWindowRect(w, &mut r).is_err() { return; }
        if up {
            let mon = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
            let Some((_, top, _, bottom)) = crate::taskbar::work_area(mon.0 as isize) else { return };
            saved.retain(|&key, (owner, _)| exists(key) && pid(hwnd(key)) == *owner);
            saved.entry(h).or_insert((pid(w), r));
            (r.top, r.bottom) = (top, bottom);
        } else if let Some((_, orig)) = saved.remove(&h).filter(|(p, _)| *p == pid(w)) {
            (r.top, r.bottom) = (orig.top, orig.bottom);
        } else {
            return minimize(h);
        }
        let _ = SetWindowPos(w, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS);
    });
}

fn clipping_visible() -> bool {
    unsafe {
        let w = GetForegroundWindow();
        if w.is_invalid() || !IsWindowVisible(w).as_bool() || cloaked(w) {
            return false;
        }
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetWindowRect(w, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            return false;
        }
        let s = m.rcMonitor;
        r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom
            && process_path(pid(w)).is_some_and(|p| {
                ["SnippingTool", "ScreenClippingHost", "ScreenSketch"].iter().any(|n| file_stem(&p).eq_ignore_ascii_case(n))
            })
    }
}

static SNIP_STARTING: AtomicBool = AtomicBool::new(false);

pub fn screenshot_picker() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if SNIP_STARTING.swap(true, Relaxed) {
        return true;
    }
    let held = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) < 0 };
    let wait = || std::thread::sleep(Duration::from_millis(25));
    for _ in 0..10 {
        if ![VK_LWIN, VK_RWIN, VK_SHIFT, VK_S].into_iter().any(held) { break; }
        wait();
    }
    // A successful protocol launch only confirms delivery. Stop polling as soon as the picker
    // appears so cancelling it never schedules a second snip.
    let opened = (0..2).any(|_| {
        if clipping_visible() || held(VK_ESCAPE) { return true; }
        if !crate::util::open("ms-screenclip:") {
            std::thread::sleep(Duration::from_millis(150));
            return false;
        }
        (0..80).any(|_| {
            wait();
            clipping_visible() || held(VK_ESCAPE)
        })
    });
    SNIP_STARTING.store(false, Relaxed);
    opened
}

pub fn recording_picker() -> bool {
    use windows::Win32::System::{Com::{CoCreateInstance, CLSCTX_INPROC_SERVER}, Variant::VARIANT};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
    if SNIP_STARTING.swap(true, Relaxed) { return true; }
    let result = (|| unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let mode = uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("CaptureModeToggleSwitch")).ok()?;
        if !clipping_visible() && !crate::util::open("ms-screenclip:") { return None; }
        let mut toggled = false;
        for _ in 0..65 {
            std::thread::sleep(Duration::from_millis(60));
            if GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 { return Some(()); }
            let w = GetForegroundWindow();
            if !process_path(pid(w)).is_some_and(|p| file_stem(&p).eq_ignore_ascii_case("SnippingTool")) { continue; }
            let Ok(root) = uia.ElementFromHandle(w) else { continue };
            let Ok(button) = root.FindFirst(TreeScope_Descendants, &mode) else { continue };
            let Ok(toggle) = button.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) else { continue };
            match toggle.CurrentToggleState() {
                Ok(state) if state == ToggleState_On => return Some(()),
                Ok(state) if state == ToggleState_Off && !toggled && GetForegroundWindow() == w => {
                    toggled = toggle.Toggle().is_ok();
                }
                _ => {}
            }
        }
        None
    })();
    SNIP_STARTING.store(false, Relaxed);
    result.is_some()
}

fn snapshot(dc: HDC, r: RECT, path: &std::path::Path) -> Option<()> {
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    if width <= 0 || height <= 0 { return None; }
    unsafe {
        let surface = CreateCompatibleDC(Some(dc));
        if surface.is_invalid() { return None; }
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        if bitmap.is_invalid() { let _ = DeleteDC(surface); return None; }
        let prev = SelectObject(surface, bitmap.into());
        let copied = BitBlt(surface, 0, 0, width, height, Some(dc), r.left, r.top, SRCCOPY | CAPTUREBLT);
        SelectObject(surface, prev);
        let _ = DeleteDC(surface);
        let pixels = copied.ok().and_then(|_| crate::image::from_hbitmap(bitmap));
        let _ = DeleteObject(bitmap.into());
        let mut pixels = pixels?;
        for pixel in pixels.bgra.as_chunks_mut::<4>().0 { pixel[3] = 255; }
        crate::image::save_png(path, &pixels).ok()
    }
}

pub fn game_recording(stop: bool) -> bool {
    use windows::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    unsafe {
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, windows::core::w!(r"Local\WinSmooth.GameCapture.Stop")) else { return false };
        let ok = !stop || SetEvent(event).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(event);
        ok
    }
}

#[cfg(test)]
#[path = "fullscreen_capture.rs"]
mod fullscreen_capture;

const CAPTURE_KEY: &str = r"Software\WinSmooth\Captures";

pub fn capture_options() -> (bool, bool) {
    let on = |key| crate::util::reg_u32(HKEY_CURRENT_USER, CAPTURE_KEY, key) != Some(0);
    (on("WindowCapture"), on("SystemAudio"))
}

pub fn set_window_capture(window: bool) {
    let _ = crate::util::reg_set_u32(HKEY_CURRENT_USER, CAPTURE_KEY, "WindowCapture", window as u32);
}

pub fn game_record(monitor: isize, target: Option<(isize, u32)>) -> std::result::Result<String, &'static str> {
    let missing = "Install WinSmooth Accessories for recording, or use Win+Shift+R.";
    let exe = std::env::current_exe().map_err(|_| missing)?;
    let recorder = exe.parent().and_then(|p| p.parent()).ok_or(missing)?.join(r"wintools\wintools.exe");
    record_target(&recorder, monitor, target)
}

#[cfg(test)]
fn record_with(recorder: &std::path::Path, monitor: isize) -> std::result::Result<String, &'static str> {
    record_target(recorder, monitor, None)
}

fn record_target(recorder: &std::path::Path, monitor: isize, target: Option<(isize, u32)>) -> std::result::Result<String, &'static str> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let missing = "Install WinSmooth Accessories for recording, or use Win+Shift+R.";
    let mut cmd = Command::new(recorder);
    if let Some((hwnd,pid)) = target {
        cmd.arg("--record-window").arg(hwnd.to_string()).arg(pid.to_string());
    } else {
        cmd.arg("--record-monitor").arg(monitor.to_string());
    }
    let result = cmd.creation_flags(0x08000000).output().map_err(|_| missing)?;
    #[cfg(test)]
    eprintln!("Recorder status {:?}: {}", result.status.code(), String::from_utf8_lossy(&result.stderr));
    let file = String::from_utf8_lossy(&result.stdout).trim().to_string();
    match result.status.code() {
        Some(0) if std::path::Path::new(&file).is_file() => Ok(file),
        Some(2) => Err("A recording is already running."),
        Some(5) => Err("Window capture unavailable. Restore the window or choose another app."),
        Some(6) => Err("App audio unavailable. No desktop audio was recorded. Check Captures settings."),
        Some(4) => Err("HEVC recording failed. Try H.264 under Settings > Gaming > Captures."),
        Some(3) => Err("Recording stopped early. Check Videos\\Captures and free disk space."),
        _ => Err("Could not save a recording. Check available space or try Win+Shift+R."),
    }
}

pub fn game_shot(monitor: isize) -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())?.join("Videos").join("Captures");
    std::fs::create_dir_all(&dir).ok()?;
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(HMONITOR(monitor as _), &mut m).ok().ok()?;
        let t = windows::Win32::System::SystemInformation::GetLocalTime();
        let path = dir.join(format!("WinSmooth {:04}-{:02}-{:02} {:02}-{:02}-{:02}-{:03}.png",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds));
        let _ = DwmFlush();
        let dc = GetDC(None);
        if dc.is_invalid() { return None; }
        let result = snapshot(dc, m.rcMonitor, &path);
        ReleaseDC(None, dc);
        result?;
        Some(path)
    }
}

#[test]
fn game_capture_writes_opaque_png_from_test_surface() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, 80, 48);
        let prev = SelectObject(dc, bitmap.into());
        PatBlt(dc, 0, 0, 80, 48, WHITENESS).unwrap();
        let path = std::env::temp_dir().join(format!("winsmooth-capture-{}.png", std::process::id()));
        let saved = snapshot(dc, RECT { left: 0, top: 0, right: 80, bottom: 48 }, &path);
        SelectObject(dc, prev);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        CoUninitialize();
        saved.unwrap();
        let png = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[16..24], &[0, 0, 0, 80, 0, 0, 0, 48]);
    }
}

#[test]
#[ignore = "Shows a moving test card on the primary display and saves a PNG and MP4 in Videos/Captures"]
fn live_game_bar_capture() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use std::time::Instant;
    let exe = std::env::var_os("WINSMOOTH_TEST_RECORDER").map(std::path::PathBuf::from).unwrap_or_else(||
        winrust_common::install::suite_root().join(r"wintools\wintools.exe"));
    assert!(exe.is_file() && !game_recording(false));
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(monitor, &mut m).ok().unwrap();
        let r = m.rcMonitor;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let card = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"), w!("WinSmooth capture test"), WS_POPUP | WS_VISIBLE,
            r.left, r.top, w, h, None, None, None, None).unwrap();
        let colors = [0x342015, 0xc98537, 0xb4e2a8].map(|c| CreateSolidBrush(COLORREF(c)));
        let draw = |x: i32| {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, Some(card), 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&msg); }
            let dc = GetDC(Some(card));
            FillRect(dc, &RECT { right:w, bottom:h, ..Default::default() },colors[0]);
            FillRect(dc, &RECT { left:0, top:h/3, right:w, bottom:2*h/3 },colors[1]);
            FillRect(dc, &RECT { left:x, top:h/3, right:x+w/10, bottom:2*h/3 },colors[2]);
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0xffffff));
            let mut label: Vec<_> = "WinSmooth    /    Capture test".encode_utf16().collect();
            DrawTextW(dc, &mut label, &mut RECT { right:w, bottom:h/3, ..Default::default() },DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            ReleaseDC(Some(card),dc);
            let _ = DwmFlush();
        };
        draw(w/3);
        let id = monitor.0 as isize;
        let png = game_shot(id);
        eprintln!("Saved PNG: {}", png.is_some());
        let child = std::thread::spawn(move || record_with(&exe, id));
        let start = Instant::now();
        while !child.is_finished() && start.elapsed().as_millis() < 7200 {
            draw(((start.elapsed().as_millis() % 3400) * w as u128 / 3800) as i32);
            std::thread::sleep(Duration::from_millis(12));
        }
        let signalled = !child.is_finished() && game_recording(true);
        if signalled {
            while !child.is_finished() && start.elapsed().as_secs() < 14 {
                draw(w - w/10);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        for brush in colors { let _ = DeleteObject(brush.into()); }
        let _ = DestroyWindow(card);
        CoUninitialize();
        assert!(child.is_finished(), "Capture helper did not exit");
        let video = child.join().unwrap().unwrap();
        assert!(signalled);
        println!("PNG: {}\nMP4: {video}", png.unwrap().display());
    }
}

pub fn next_language(back: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
    unsafe {
        let w = GetForegroundWindow();
        let thread = GetWindowThreadProcessId(w, None);
        if thread == 0 { return; }
        let mut layouts = [HKL::default(); 64];
        let count = GetKeyboardLayoutList(Some(&mut layouts));
        if count < 2 { return; }
        let layouts = &layouts[..count as usize];
        let at = layouts.iter().position(|&l| l == GetKeyboardLayout(thread)).unwrap_or(0);
        let next = (at + if back { layouts.len() - 1 } else { 1 }) % layouts.len();
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let target = if GetGUIThreadInfo(thread, &mut info).is_ok() && !info.hwndFocus.is_invalid() { info.hwndFocus } else { w };
        let _ = PostMessageW(Some(target), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(layouts[next].0 as isize));
    }
}

pub fn close(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}
pub fn hung(h: isize) -> bool {
    unsafe { IsHungAppWindow(hwnd(h)).as_bool() }
}
/// The process that draws the desktop.
pub fn is_shell(pid: u32) -> bool {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut p)) };
    pid == 0 || pid == p
}
/// End a program, but never the desktop.
pub fn end_task(pid: u32) -> bool {
    !is_shell(pid) && end(pid)
}
pub fn end(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let r = TerminateProcess(p, 1).is_ok();
        let _ = CloseHandle(p);
        r
    }
}
pub fn elevated(pid: u32) -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let mut t = HANDLE::default();
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut t).is_ok() && GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        let _ = CloseHandle(p);
        !ok || e.TokenIsElevated != 0
    }
}

fn is_fullscreen_window(class: &str, style: WINDOW_STYLE, zoomed: bool, r: RECT, q: RECT) -> bool {
    if matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "IslandWindow" | "Windows.UI.Core.CoreWindow" | "ForegroundStaging" | "MultitaskingViewFrame") {
        return false;
    }
    // Programs that draw their own title bar clear `WS_CAPTION`, or resize to `rcWork` without
    // `WS_MAXIMIZE`, and while the taskbar is hidden `rcWork` is the whole screen.
    // Being maximised alone says nothing: a browser that was maximised still is while it plays a video in full
    // screen, but it has taken its frame off.
    let resizable = style.contains(WS_THICKFRAME);
    let maximised = zoomed || style.contains(WS_MAXIMIZE);
    if maximised && (resizable || style.contains(WS_CAPTION)) || resizable && !style.contains(WS_POPUP) {
        return false;
    }
    r.left <= q.left && r.top <= q.top && r.right >= q.right && r.bottom >= q.bottom
}

/// The monitor a window covers completely, taskbar area included.
pub fn fullscreen(h: isize) -> Option<isize> {
    unsafe {
        let w = hwnd(h);
        if h == 0 || !IsWindowVisible(w).as_bool() || cloaked(w) {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return None;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        if overlay_style(ex) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let style = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32);
        is_fullscreen_window(&class(w), style, IsZoomed(w).as_bool(), r, i.rcMonitor).then_some(m.0 as isize)
    }
}
/// Does what is visible of a window reach into this part of a monitor (`left, top, right, bottom`)?
pub fn reaches(h: isize, monitor: isize, (l, t, r, b): (i32, i32, i32, i32)) -> bool {
    unsafe {
        let w = hwnd(h);
        // A maximised window hangs a little over the edges, into the next monitor.
        if IsZoomed(w).as_bool() && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize != monitor {
            return false;
        }
        let mut q = RECT::default();
        // Without the invisible edges that are there to be grabbed.
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() && GetWindowRect(w, &mut q).is_err() {
            return false;
        }
        q.left < r && q.right > l && q.top < b && q.bottom > t
    }
}
fn start_identity(aumid: &str) -> bool {
    aumid.split_once('!').is_some_and(|(package, _)| package.eq_ignore_ascii_case("Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy"))
}
fn start_or_search(name: &str) -> bool {
    ["StartMenuExperienceHost", "SearchHost", "SearchApp", "SearchUI"].iter().any(|n| name.eq_ignore_ascii_case(n))
}
fn is_shell_overlay(class: &str, exe: &str) -> bool {
    if matches!(class, "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "Open With Dummy Window Class For Interim Dialog") {
        return true;
    }
    let name = file_stem(exe);
    start_or_search(&name) || name.eq_ignore_ascii_case("ShellExperienceHost")
}

/// Whether `h` belongs to a native Windows shell overlay (Start menu, Search, Task View, etc.).
pub fn shell_overlay(h: isize) -> bool {
    if h == 0 {
        return false;
    }
    unsafe {
        let w = hwnd(h);
        let mut p = 0;
        GetWindowThreadProcessId(w, Some(&mut p));
        if p == 0 || p == GetCurrentProcessId() {
            return false;
        }
        let c = class(w);
        if c == "ApplicationFrameWindow" {
            if let Ok(inner) = FindWindowExW(Some(w), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(inner, Some(&mut p));
            }
        }
        let exe = process_path(p).unwrap_or_default();
        is_shell_overlay(&c, &exe) || exe.is_empty() && window_aumid(w).is_some_and(|a| start_identity(&a))
    }
}

/// Windows itself says a full-screen game is running.
pub fn game_running() -> bool {
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
}
/// Windows keeps a list of the games it has seen, for its Game Bar and Game Mode. It knows those that come from no shop
/// and those that fill the screen with an ordinary window. `exe` is a full path in small letters.
pub fn listed_game(exe: &str) -> bool {
    const LIST: &str = r"System\GameConfigStore\Children";
    const AGAIN: Duration = Duration::from_secs(5);
    thread_local!(static GAMES: RefCell<(std::collections::HashSet<String>, Option<Instant>)> = RefCell::default());
    if exe.is_empty() { return false; }
    GAMES.with_borrow_mut(|(games, refreshed)| {
        if refreshed.is_none_or(|t| t.elapsed() > AGAIN) && !games.contains(exe) {
            *games = reg_keys(HKEY_CURRENT_USER, LIST).iter().filter_map(|k| {
                reg_text(HKEY_CURRENT_USER, &format!("{LIST}\\{k}"), "MatchedExeFullPath").map(|p| p.to_lowercase())
            }).collect();
            *refreshed = Some(Instant::now());
        }
        games.contains(exe)
    })
}

/// What Explorer puts its own surfaces in: the bubbles for volume and brightness, but also Alt+Tab and Task View.
const ISLAND: &str = "XamlExplorerHostIslandWindow";
/// Small enough for a bubble. The others cover the screen, or most of it.
fn bubble_size(r: RECT, screen: RECT) -> bool {
    let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
    let ((w, h), (sw, sh)) = (size(r), size(screen));
    w > 0 && h > 0 && w * 3 < sw && h * 6 < sh
}
fn is_bubble(h: HWND) -> bool {
    unsafe {
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() && bubble_size(r, m.rcMonitor)
    }
}
/// Hide it, if it is still what it was. Explorer shows it again by itself the next time, whether we are there or not.
pub fn hide_bubble(h: isize) {
    let h = hwnd(h);
    unsafe {
        if IsWindowVisible(h).as_bool() && class(h) == ISLAND && is_bubble(h) {
            // Not waiting: if Explorer hangs, the bar must not hang with it.
            let _ = ShowWindowAsync(h, SW_HIDE);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// Something appeared, disappeared, moved between desktops, was dropped somewhere or minimised.
    List,
    /// Another process took the foreground.
    Foreground,
    StagedTab { host: isize, previous: isize, key: crate::keys::Key },
    NativeStart(isize),
    /// The window in front moved or changed size; only with `FOLLOW`.
    Moved,
    /// A taskbar window of Explorer was shown.
    Taskbar,
    /// A window like the one Windows shows the volume in; which one.
    Bubble(isize),
}

/// Report `Change::Moved` as well.
pub static FOLLOW: AtomicBool = AtomicBool::new(false);
/// While a window is dragged it moves with every step of the mouse; this often is enough.
const MOVES: Duration = Duration::from_millis(50);

thread_local! {
    static POST: RefCell<Option<Post<Change>>> = const { RefCell::new(None) };
    static FOLLOWED: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    static MOVED: Cell<Option<Instant>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Instant>> = const { Cell::new(None) };
    static PREVIOUS: Cell<isize> = const { Cell::new(0) };
}

/// Watch for what the shell hook does not report. Runs on its own thread; costs nothing while nothing happens.
pub fn watch(post: Post<Change>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
            return;
        }
        if crate::keys::RUST_SHELL.load(Relaxed)
            && matches!(ev, EVENT_SYSTEM_FOREGROUND | EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED)
            && matches!(class(h).as_str(), "Windows.UI.Core.CoreWindow" | "ApplicationFrameWindow" | "XamlWindow")
            && (ev == EVENT_SYSTEM_FOREGROUND || unsafe { IsWindowVisible(h).as_bool() } && !cloaked(h))
            && (process_path(pid(h)).is_some_and(|p| start_or_search(&file_stem(&p)))
                || class(h) == "ApplicationFrameWindow" && window_aumid(h).is_some_and(|a| start_identity(&a)))
        {
            let requested = ev == EVENT_SYSTEM_FOREGROUND || unsafe { GetForegroundWindow() } == h;
            let _ = unsafe { ShowWindowAsync(h, SW_HIDE) };
            // Hiding the surface alone leaves the native search session holding the keyboard.
            let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            if !requested || SNIP_STARTING.load(Relaxed) { return; }
            return tell(Change::NativeStart(id(h)));
        }
        let what = match ev {
            EVENT_SYSTEM_FOREGROUND => {
                follow(h);
                if crate::keys::RUST_SHELL.load(Relaxed) && class(h) == "ForegroundStaging" {
                    if let Some(key) = crate::keys::staged_tab() {
                        if process_path(pid(h)).is_some_and(|p| file_stem(&p).eq_ignore_ascii_case("ShellAppRuntime")) {
                            return tell(Change::StagedTab { host: id(h), previous: PREVIOUS.get(), key });
                        }
                    }
                } else {
                    PREVIOUS.set(id(h));
                }
                Change::Foreground
            }
            // It may be on another screen now, which changes the list.
            EVENT_SYSTEM_MOVESIZESTART => return snap::begin(h),
            EVENT_SYSTEM_MOVESIZEEND => { snap::end(h); Change::List }
            EVENT_OBJECT_LOCATIONCHANGE => {
                let now = Instant::now();
                if unsafe { GetAncestor(h, GA_ROOT) } != h || MOVED.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                MOVED.set(Some(now));
                Change::Moved
            }
            EVENT_OBJECT_SHOW => {
                match class(h).as_str() {
                    "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => {}
                    ISLAND if is_bubble(h) => return tell(Change::Bubble(id(h))),
                    _ => return,
                }
                // Explorer may show it as often as we hide it. Whoever hears of it looks again a little later.
                let now = Instant::now();
                if SHOWN.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                SHOWN.set(Some(now));
                Change::Taskbar
            }
            _ => Change::List,
        };
        tell(what);
    }
    fn tell(what: Change) {
        POST.with_borrow(|p| {
            if let Some(p) = p {
                p(what)
            }
        });
    }
    /// Places are reported for everything that moves, the pointer included, so listen to one thread only.
    fn follow(h: HWND) {
        unsafe {
            if let Some(old) = FOLLOWED.take() {
                let _ = UnhookWinEvent(old);
            }
            if FOLLOW.load(Relaxed) {
                let thread = GetWindowThreadProcessId(h, None);
                if thread != 0 {
                    let e = EVENT_OBJECT_LOCATIONCHANGE;
                    FOLLOWED.set(Some(SetWinEventHook(e, e, None, Some(hook), 0, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)));
                }
            }
        }
    }
    crate::util::thread("windows", move || unsafe {
        POST.set(Some(post));
        for (a, b) in [
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW),
        ] {
            SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        PREVIOUS.set(foreground());
        follow(GetForegroundWindow());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}

/// A readable name for a program without one: its file description, else the file name.
pub fn describe(exe: &str) -> String {
    use windows::Win32::Storage::FileSystem::*;
    let read = || unsafe {
        let p = HSTRING::from(exe);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut q, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut q, &mut len).as_bool() || len < 4 {
            return None;
        }
        let t = std::slice::from_raw_parts(q as *const u16, 2);
        let key = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as _, &key, &mut q, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = text(std::slice::from_raw_parts(q as *const u16, len as usize));
        (!s.trim().is_empty()).then(|| s.trim().to_string())
    };
    read().unwrap_or_else(|| file_stem(exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_shows_the_icon_it_was_given() {
        unsafe {
            let w = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("icon"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            assert!(icon(id(w)).is_none());
            let i = LoadIconW(None, IDI_WARNING).unwrap();
            SendMessageW(w, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(i.0 as isize)));
            assert!(icon(id(w)).is_some_and(|p| p.w > 0 && p.bgra.iter().any(|b| *b != 0)));
            DestroyWindow(w).unwrap();
            assert!(icon(id(w)).is_none(), "gone");
        }
    }
    #[test]
    fn a_program_windows_never_saw_as_a_game_is_not_listed() {
        assert!(!listed_game(""));
        assert!(!listed_game(r"c:\windows\explorer.exe"));
    }
    #[test]
    #[ignore = "needs a computer that has played something"]
    fn games_windows_has_seen_are_listed() {
        let list = r"System\GameConfigStore\Children";
        let all: Vec<_> = reg_keys(HKEY_CURRENT_USER, list).iter().filter_map(|k| reg_text(HKEY_CURRENT_USER, &format!("{list}\\{k}"), "MatchedExeFullPath")).collect();
        assert!(!all.is_empty());
        for p in all {
            assert!(listed_game(&p.to_lowercase()), "{p}");
        }
    }
    #[test]
    fn borderless_maximised_windows_are_not_full_screen() {
        let screen = RECT { left: 0, top: 0, right: 2560, bottom: 1600 };
        let over = RECT { left: -7, top: -7, right: 2567, bottom: 1607 };
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP, false, screen, screen));
        assert!(is_fullscreen_window("UnityWndClass", WINDOW_STYLE(0), false, screen, screen));
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_MAXIMIZE | WS_SYSMENU, true, screen, screen), "a video in a browser that was maximised");
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE, true, over, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE, true, screen, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_THICKFRAME, false, screen, screen));
        assert!(!is_fullscreen_window("IslandWindow", WS_POPUP, false, screen, screen));
        assert!(!is_fullscreen_window("Windows.UI.Core.CoreWindow", WS_POPUP, false, screen, screen));
    }
    #[test]
    fn a_bubble_is_small() {
        let screen = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };
        assert!(bubble_size(RECT { left: 2734, top: 960, right: 3026, bottom: 1037 }, screen));
        assert!(!bubble_size(screen, screen), "Task View");
        assert!(!bubble_size(RECT { left: 2200, top: 300, right: 3500, bottom: 700 }, screen), "Alt+Tab");
        assert!(!bubble_size(RECT::default(), screen));
    }
    #[test]
    fn click_through_and_overlay_styles() {
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST));
        assert!(!click_through(WS_EX_TRANSPARENT));
        assert!(!click_through(WS_EX_LAYERED));
        assert!(!click_through(WINDOW_EX_STYLE(0)));
        assert!(overlay_style(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(overlay_style(WS_EX_NOACTIVATE));
        assert!(!overlay_style(WS_EX_TOOLWINDOW));
        assert!(!overlay_style(WS_EX_TOPMOST));
    }
    #[test]
    fn shell_overlay_identifies_windows_start_and_excludes_desktop_and_apps() {
        assert!(is_shell_overlay("Open With Dummy Window Class For Interim Dialog", r"C:\Windows\System32\OpenWith.exe"));
        assert!(!is_shell_overlay("Open With", r"C:\Windows\System32\OpenWith.exe"));
        assert!(start_identity("Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy!App"));
        assert!(!start_identity("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
        assert!(start_or_search("SearchHost"));
        assert!(start_or_search("StartMenuExperienceHost"));
        assert!(!start_or_search("SnippingTool"));
        assert!(!start_or_search("ShellExperienceHost"));
        assert!(!start_or_search("SearchIndexer"));
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\StartMenuExperienceHost.exe"));
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe"));
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe"));
        assert!(is_shell_overlay("MultitaskingViewFrame", r"C:\Windows\explorer.exe"));
        assert!(is_shell_overlay("XamlExplorerHostIslandWindow", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("Progman", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("WorkerW", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("CabinetWClass", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("Chrome_WidgetWin_1", r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(!is_shell_overlay("GLFW30", r"C:\Program Files\Java\bin\javaw.exe"));
    }
}
