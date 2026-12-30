use super::*;
mod options;
mod devices;
mod drivers;
mod update;
pub(crate) use options::{Setting, apply, toggle};
pub(crate) use update::commit;
use catalog::link;

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Tool(&'static str), Scan, Pause(u32), History, Recheck, Permission(&'static str),
    Connection(u32), HardwareScan, DeviceGroup(usize), DeviceInfo(usize, usize),
}

fn tool(file: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(winrust_common::launch::system32_dir()).join(file)
}

pub(crate) fn run(action: Action) {
    match action {
        Action::Tool(file) => {
            if !winrust_common::launch::executable_args(&tool(file), &[]) {
                note("Windows could not start this component.".into());
            }
        }
        Action::History => {
            security::open_history();
            APP.with_borrow_mut(|a| {a.scroll=0;a.hover=None;});
            ping();
        }
        Action::Recheck => devices::recheck(),
        Action::Permission(key) => devices::permission(key),
        Action::Connection(kind) => devices::connection(kind),
        Action::Scan => devices::scan(),
        Action::HardwareScan | Action::DeviceGroup(_) | Action::DeviceInfo(..) => drivers::run(action),
        Action::Pause(days) => update::request("pause",days),
    }
}

fn launch(label: &str, desc: &str, file: &'static str) -> Row {
    if tool(file).is_file() {
        Row::Item(label.into(),desc.into(), Cmd::Advanced(Action::Tool(file)))
    } else { info(label,"Component not installed") }
}

fn info(label: &str, text: &str) -> Row { Row::Info(label.into(),text.into()) }
fn heading(label: &str) -> Row { Row::Header(label.into()) }

macro_rules! select {
    ($label:literal,$id:ident) => {
        Row::Cycle($label.into(), || Setting::$id.text(), Op::Advanced(Setting::$id))
    };
}
macro_rules! switch {
    ($label:literal,$id:ident) => {
        Row::Switch($label.into(), || Setting::$id.value().map(|v|v!=0), Op::Advanced(Setting::$id))
    };
}

pub(crate) fn rows(id: usize) -> Vec<Row> {
    const MAG: &str = r"Software\Microsoft\ScreenMagnifier";
    const NAR: &str = r"Software\Microsoft\Narrator";
    const CDP: &str = r"Software\Microsoft\Windows\CurrentVersion\CDP";
    use crate::encoding::PLAY;
    match id {
        41 | 42 | 52 => {
            let mut rows = devices::rows(id);
            match id {
                41 => rows.extend([
                    select!("Share across devices",Share),
                    link("Bluetooth & devices","Pair a phone or tablet",4),
                    link("Resume","Continue work across devices",60)
                ]),
                42 => {
                    rows.push(heading("Privacy"));
                    rows.push(devices::access("Camera access for apps","webcam"));
                    rows.push(devices::access("Microphone access for apps","microphone"));
                    rows.push(heading("Recent camera activity"));
                    let recent=catalog::recent_access("webcam");
                    if recent.is_empty() {rows.push(info("No recent camera activity",""));}
                    rows.extend(recent);
                    rows.push(link("App permissions","Review device access",36));
                }
                _ => rows.push(link("Mouse pointer and touch","Pointer options",45)),
            }
            rows
        }
        43 => {
            use windows_sys::Win32::NetworkManagement::Rras::*;
            let mut rows = vec![heading("Set up a connection")];
            for (kind,title) in [(RASEDFLAG_NewPhoneEntry,"Dial-up"),(RASEDFLAG_NewBroadbandEntry,"Broadband (PPPoE)"),(RASEDFLAG_NewTunnelEntry,"VPN")] {
                rows.push(Row::Item(title.into(),"Add connection".into(),Cmd::Advanced(Action::Connection(kind))));
            }
            rows.push(heading("Saved connections"));
            let initial=rows.len();
            for v in ext::vpns() {
                rows.push(Row::Item(v.name.clone(), if v.on {"Disconnect"} else {"Connect"}.into(),Cmd::Vpn(v)));
            }
            if rows.len()==initial { rows.push(info("Phone book","No saved connections")); }
            rows.push(launch("Manage connections","Remote Access phone book","rasphone.exe"));
            rows
        }
        44 => vec![heading("Text size"),select!("Scale text in supported apps",Text),
            info("Applies to","Text in menus and supported applications"),
            link("Display","Change the size of everything",0),link("Visual effects","Animations and transparency",27)],
        45 => vec![heading("Mouse pointer"),select!("Pointer size",Pointer),
            select!("Pointer trails",Trails), switch!("Show pointer location when I press Ctrl",Sonar),
            heading("Touch"),select!("Touch indicator",Touch),link("Mouse","Speed, buttons and scrolling",24)],
        46 => vec![launch("Open Magnifier","Windows + Plus","Magnify.exe"),
            select!("Zoom level",Zoom),select!("Zoom increment",Step),select!("View",View),
            toggle_row("Invert colors",MAG,"Invert",1,0),
            toggle_row("Follow the mouse pointer",MAG,"FollowMouse",1,1),
            toggle_row("Follow keyboard focus",MAG,"FollowFocus",1,1),
            toggle_row("Follow the text cursor",MAG,"FollowCaret",1,1)],
        47 => vec![switch!("Color filters",Filters),select!("Color filter",Filter),
            toggle_row("Keyboard shortcut for color filters",r"Software\Microsoft\ColorFiltering","HotkeyEnabled",1,0),
            info("Shortcut","Windows + Ctrl + C"), link("Contrast themes","Improve readability",48)],
        48 => vec![switch!("High contrast",Contrast),switch!("Left Alt + left Shift + Print Screen",ContrastKey),
            link("Color filters","Color blindness and grayscale",47),link("Visual effects","Transparency and animations",27)],
        49 => vec![launch("Open Narrator","Windows + Ctrl + Enter","Narrator.exe"),
            toggle_row("Keyboard shortcut for Narrator",r"Software\Microsoft\Narrator\NoRoam","WinEnterLaunchEnabled",1,1),
            select!("Voice speed",VoiceSpeed),select!("Voice volume",VoiceVolume),
            toggle_row("Hear characters as I type",NAR,"EchoChars",1,0),
            toggle_row("Hear words as I type",NAR,"EchoWords",1,0),
            toggle_row("Hear function keys",NAR,"EchoFunctionKeys",1,1),
            toggle_row("Hear navigation keys",NAR,"EchoNavigationKeys",1,1)],
        50 => vec![launch("Live captions","Windows + Ctrl + L","LiveCaptions.exe"),
            heading("Caption style"),select!("Text size",CaptionSize),select!("Text color",CaptionColor),
            select!("Background color",CaptionBg),select!("Background opacity",Opacity),
            link("Video playback","Subtitles in Rust Video Player",59)],
        51 => vec![launch("Voice access","Control your PC and dictate text","VoiceAccess.exe"),
            devices::access("Microphone access for apps","microphone"),
            info("Voice typing","Windows + H"),
            link("Microphone","Select your voice input device",1),link("Speech permissions","Microphone access",36)],
        53 => update::pause(),
        54 => vec![heading("Update preferences"),switch!("Get the latest updates as soon as they’re available",Latest),
            switch!("Receive updates for other Microsoft products",Other),
            switch!("Download updates over metered connections",Metered),
            switch!("Notify me when a restart is required",Restart),
            heading("Active hours"),select!("Adjust active hours",Smart),select!("Start time",Start),select!("End time",End),
            heading("Delivery Optimization"),select!("Download updates from",Delivery),
            heading("Additional options"),link("Pause updates","Choose a duration or resume",53),
            link("Available updates","Check for updates and review downloads",WU_PAGE),
            link("Update history","Recently installed updates",40),
            link("Windows Insider Program","Build and enrollment status",55)],
        55 => update::insider(),
        56 => vec![heading("App installation"),
            select!("Choose where to get apps",AppSource),
            toggle_row("Suggest ways to finish setting up my device",r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement","ScoobeSystemSettingEnabled",1,1),
            heading("HTML previews"),
            info("Built-in reader","Rust • local documents"),
            info("Microsoft WebView2",&devices::runtime()),
            toggle_row("Use WebView2 for HTML and CSS when available",r"Software\WinSmooth\WebView","Compatible",1,0),
            info("Content restrictions","Offline • no scripts or pop-ups"),
            heading("Related settings"),
            link("Installed apps","Manage, modify or uninstall apps",APPS_PAGE),
            link("Startup","Apps that start when you sign in",31),
            link("App permissions","Access to your devices and data",36),link("Update history","Review installed updates",40)],
        57 => devices::handlers(false),
        58 => devices::handlers(true),
        59 => vec![heading("Rust Video Player"),
            toggle_row("Use hardware decoding when available",PLAY,"Hardware",1,1),
            toggle_row("Load matching subtitle files",PLAY,"Subtitles",1,0),
            toggle_row("Deinterlace video",PLAY,"Deinterlace",1,0),
            toggle_row("Keep video in memory for smoother playback",PLAY,"Cache",1,1),
            select!("Buffer length",Buffer),select!("HDR tone mapping",Tone),
            info("Changes take effect","When the player next opens"),
            link("Display","HDR and resolution",0),link("Graphics","GPU preferences",37)],
        DRIVER_PAGE => drivers::rows(),
        60 => vec![heading("Shared experiences"),
            select!("Share across devices",Share),
            toggle_row("Show a notification for remote launches",CDP,"EnableRemoteLaunchToast",1,1),
            link("Mobile devices","Connected phones and tablets",41),
            link("Accounts","Your info",16),link("Nearby sharing","Share files with nearby devices",22)],
        _ => Vec::new()
    }
}
