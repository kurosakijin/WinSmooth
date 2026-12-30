use super::*;
use std::{collections::{BTreeMap, BTreeSet}, sync::Mutex};
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, Properties::*},
    Foundation::{DEVPROPKEY, FILETIME, SYSTEMTIME},
    System::Time::FileTimeToSystemTime,
};

struct Device {
    name: String,
    status: String,
    problem: bool,
    details: Vec<(&'static str, String)>,
}

type Groups = BTreeMap<String, Vec<Device>>;

#[derive(Default)]
struct Browser {
    groups: Option<Groups>,
    scanning: bool,
    failed: bool,
    open: BTreeSet<usize>,
    details: BTreeSet<(usize, usize)>,
}

static BROWSER: std::sync::LazyLock<Mutex<Browser>> = std::sync::LazyLock::new(Default::default);

fn text(node: u32, key: DEVPROPKEY) -> Option<String> {
    let mut buf = [0u16; 512];
    let mut size = size_of_val(&buf) as u32;
    let mut kind = 0;
    if unsafe { CM_Get_DevNode_PropertyW(node, &key, &mut kind, buf.as_mut_ptr().cast(), &mut size, 0) } != CR_SUCCESS
        || kind != DEVPROP_TYPE_STRING {
        return None;
    }
    let s = String::from_utf16_lossy(buf.split(|&c| c == 0).next()?).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn driver_date(node: u32) -> Option<String> {
    let mut date = FILETIME::default();
    let mut size = size_of::<FILETIME>() as u32;
    let mut kind = 0;
    let mut st = SYSTEMTIME::default();
    unsafe {
        if CM_Get_DevNode_PropertyW(node, &DEVPKEY_Device_DriverDate, &mut kind, (&raw mut date).cast(), &mut size, 0) != CR_SUCCESS
            || kind != DEVPROP_TYPE_FILETIME || size != 8 || FileTimeToSystemTime(&date, &mut st) == 0 || st.wYear <= 1601 {
            return None;
        }
    }
    Some(format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay))
}

fn class_name(node: u32) -> String {
    let mut guid = windows_sys::core::GUID::default();
    let mut size = size_of_val(&guid) as u32;
    let mut kind = 0;
    let mut buf = [0u16; 256];
    unsafe {
        if CM_Get_DevNode_PropertyW(node, &DEVPKEY_Device_ClassGuid, &mut kind, (&raw mut guid).cast(), &mut size, 0) == CR_SUCCESS
            && kind == DEVPROP_TYPE_GUID && size == 16
            && SetupDiGetClassDescriptionW(&guid, buf.as_mut_ptr(), buf.len() as u32, std::ptr::null_mut()) != 0 && buf[0] != 0 {
            return String::from_utf16_lossy(buf.split(|&c| c == 0).next().unwrap());
        }
    }
    text(node, DEVPKEY_Device_Class).unwrap_or_else(|| "Other devices".into())
}

fn status(flags: u32, code: u32) -> (String, bool) {
    if flags & DN_HAS_PROBLEM != 0 {
        (format!("Problem code {code}"), true)
    } else if flags & DN_STARTED != 0 {
        ("Started".into(), false)
    } else {
        ("Present".into(), false)
    }
}

fn read_devices() -> Option<Groups> {
    let flags = CM_GETIDLIST_FILTER_PRESENT;
    let mut ids = Vec::new();
    for _ in 0..3 {
        let mut len = 0;
        unsafe {
            if CM_Get_Device_ID_List_SizeW(&mut len, std::ptr::null(), flags) != CR_SUCCESS || len == 0 {
                return None;
            }
            ids.resize(len as usize, 0u16);
            match CM_Get_Device_ID_ListW(std::ptr::null(), ids.as_mut_ptr(), len, flags) {
                CR_SUCCESS => break,
                CR_BUFFER_SMALL => ids.clear(),
                _ => return None,
            }
        }
    }
    if ids.is_empty() { return None; }
    let mut groups = Groups::new();
    for id in ids.split_inclusive(|&c| c == 0).take_while(|s| s.len() > 1 && s.last() == Some(&0)) {
        let (mut node, mut state, mut code) = (0, 0, 0);
        unsafe {
            if CM_Locate_DevNodeW(&mut node, id.as_ptr(), 0) != CR_SUCCESS
                || CM_Get_DevNode_Status(&mut state, &mut code, node, 0) != CR_SUCCESS { continue; }
        }
        let name = text(node, DEVPKEY_Device_FriendlyName)
            .or_else(|| text(node, DEVPKEY_Device_DeviceDesc))
            .or_else(|| text(node, DEVPKEY_Device_Service))
            .unwrap_or_else(|| "Unknown device".into());
        let (status, problem) = status(state, code);
        let mut details = vec![("Status", status.clone())];
        for (label, key) in [
            ("Manufacturer", DEVPKEY_Device_Manufacturer),
            ("Location", DEVPKEY_Device_LocationInfo),
            ("Driver provider", DEVPKEY_Device_DriverProvider),
            ("Driver version", DEVPKEY_Device_DriverVersion),
            ("Driver file (INF)", DEVPKEY_Device_DriverInfPath),
            ("Service", DEVPKEY_Device_Service),
        ] {
            if let Some(s) = text(node, key) { details.push((label, s)); }
        }
        if let Some(date) = driver_date(node) { details.push(("Driver date", date)); }
        groups.entry(class_name(node)).or_default().push(Device { name, status, problem, details });
    }
    for items in groups.values_mut() {
        items.sort_by(|a, b| b.problem.cmp(&a.problem).then_with(|| a.name.cmp(&b.name)));
    }
    Some(groups)
}

fn scan(b: &mut Browser) {
    if b.scanning { return; }
    *b = Browser { scanning: true, ..Browser::default() };
    std::thread::spawn(|| {
        let groups = read_devices();
        let mut b = BROWSER.lock().unwrap();
        b.scanning = false;
        b.failed = groups.is_none();
        b.groups = groups;
        drop(b);
        ping();
    });
}

pub(super) fn run(action: Action) {
    let mut b = BROWSER.lock().unwrap();
    match action {
        Action::HardwareScan => scan(&mut b),
        Action::DeviceGroup(i) => {
            if !b.open.remove(&i) { b.open.insert(i); }
        }
        Action::DeviceInfo(i, j) => {
            if !b.details.remove(&(i, j)) { b.details.insert((i, j)); }
        }
        _ => return,
    }
    drop(b);
    ping();
}

pub(super) fn rows() -> Vec<Row> {
    let mut b = BROWSER.lock().unwrap();
    if b.groups.is_none() && !b.failed { scan(&mut b); }
    let Some(groups) = &b.groups else {
        return if b.failed {
            vec![Row::Item("Couldn’t read devices".into(), "Try again".into(), Cmd::Advanced(Action::HardwareScan))]
        } else {
            vec![info("Reading connected devices…", "")]
        };
    };
    let count: usize = groups.values().map(Vec::len).sum();
    let mut rows = vec![
        Row::Item(format!("{count} devices present"), "Refresh".into(), Cmd::Advanced(Action::HardwareScan)),
        link("Windows Update", "Check for driver updates", WU_PAGE),
        heading("Device categories"),
    ];
    for (i, (group, items)) in groups.iter().enumerate() {
        let problems = items.iter().filter(|d| d.problem).count();
        let count = items.len();
        let summary = if problems > 0 { format!("{count} total · {problems} with issues") }
            else if count == 1 { "1 device".into() } else { format!("{count} devices") };
        rows.push(Row::Item(group.clone(), summary, Cmd::Advanced(Action::DeviceGroup(i))));
        if !b.open.contains(&i) { continue; }
        for (j, device) in items.iter().enumerate() {
            rows.push(Row::Item(format!("    {}", device.name), device.status.clone(), Cmd::Advanced(Action::DeviceInfo(i, j))));
            if b.details.contains(&(i, j)) {
                rows.extend(device.details.iter().map(|(label, value)| info(label, value)));
            }
        }
    }
    rows
}

#[test]
fn device_status_respects_problem_flag() {
    assert_eq!(status(DN_STARTED, 22), ("Started".into(), false));
    assert_eq!(status(DN_STARTED | DN_HAS_PROBLEM, 22), ("Problem code 22".into(), true));
    assert_eq!(status(0, 0), ("Present".into(), false));
}
