//! Defender status, threat history, scans and Windows security actions.

use super::ops::{is_defender_uri, is_hvci_running_services};
use super::wmi::{wmi_bool, wmi_connect_ns, wmi_first, wmi_i32_list, wmi_str, wmi_str_list, wmi_u8};
use super::*;
use std::sync::atomic::Ordering::SeqCst;

fn display_time(stamp:String)->Option<String> {
    use windows::Win32::{Foundation::{FILETIME,SYSTEMTIME},System::Time::{
        FileTimeToSystemTime,SystemTimeToFileTime,SystemTimeToTzSpecificLocalTime}};
    if stamp.len()!=25 || !stamp.is_ascii() || !matches!(stamp.as_bytes()[21], b'+'|b'-') {return None}
    let part=|r:std::ops::Range<usize>| stamp[r].parse::<u16>().ok();
    let date=SYSTEMTIME {wYear:part(0..4)?,wMonth:part(4..6)?,wDay:part(6..8)?,
        wHour:part(8..10)?,wMinute:part(10..12)?,wSecond:part(12..14)?,..Default::default()};
    let offset=stamp[21..].parse::<i64>().ok()?;
    let (mut file,mut utc,mut local)=(FILETIME::default(),SYSTEMTIME::default(),SYSTEMTIME::default());
    unsafe {
        SystemTimeToFileTime(&date,&mut file).ok()?;
        let ticks=((file.dwHighDateTime as u64)<<32)|file.dwLowDateTime as u64;
        let raw=ticks.checked_add_signed(-offset*600_000_000)?;
        file=FILETIME{dwHighDateTime:(raw>>32) as u32,dwLowDateTime:raw as u32};
        FileTimeToSystemTime(&file,&mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None,&utc,&mut local).ok()?;
    }
    Some(format!("{:04}-{:02}-{:02}  {:02}:{:02}",local.wYear,local.wMonth,local.wDay,local.wHour,local.wMinute))
}

#[test]
fn scan_times_handle_date_rollover_and_wmi_offsets() {
    let utc=display_time("20261229183539.000000+000".into()).unwrap();
    assert_eq!(display_time("20261230023539.000000+480".into()).as_ref(),Some(&utc));
    assert_eq!(display_time("20261229133539.000000-300".into()).as_ref(),Some(&utc));
    assert_eq!(display_time("****************.*****+***".into()),None);
}

pub(super) fn read_defender() {
    if DEF_READING.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let mut st = DefState::default();
        if let Some(svc) = wmi_connect_ns(DEFENDER_NS) {
            if let Some(cs) = wmi_first(&svc, "SELECT IsTamperProtected, RealTimeProtectionEnabled, BehaviorMonitorEnabled, IoavProtectionEnabled, AntivirusSignatureVersion, AMEngineVersion, AMProductVersion, QuickScanEndTime, FullScanEndTime, AntivirusSignatureLastUpdated FROM MSFT_MpComputerStatus") {
                st.available = true;
                st.engine=wmi_str(&cs,"AMEngineVersion");
                st.platform=wmi_str(&cs,"AMProductVersion");
                st.last_quick=wmi_str(&cs,"QuickScanEndTime").and_then(display_time);
                st.last_full=wmi_str(&cs,"FullScanEndTime").and_then(display_time);
                st.last_update=wmi_str(&cs,"AntivirusSignatureLastUpdated").and_then(display_time);
                st.tamper = wmi_bool(&cs, "IsTamperProtected").unwrap_or(false);
                st.realtime = wmi_bool(&cs, "RealTimeProtectionEnabled");
                st.behavior = wmi_bool(&cs, "BehaviorMonitorEnabled");
                st.ioav = wmi_bool(&cs, "IoavProtectionEnabled");
                st.version = wmi_str(&cs, "AntivirusSignatureVersion");
            }
            if let Some(pr) = wmi_first(&svc, "SELECT DisableRealtimeMonitoring, DisableBehaviorMonitoring, DisableIOAVProtection, DisableScriptScanning, MAPSReporting, SubmitSamplesConsent, PUAProtection, EnableControlledFolderAccess, ExclusionPath FROM MSFT_MpPreference") {
                st.available = true;
                if st.realtime.is_none() { st.realtime = wmi_bool(&pr, "DisableRealtimeMonitoring").map(|off| !off); }
                if st.behavior.is_none() { st.behavior = wmi_bool(&pr, "DisableBehaviorMonitoring").map(|off| !off); }
                if st.ioav.is_none() { st.ioav = wmi_bool(&pr, "DisableIOAVProtection").map(|off| !off); }
                st.script = wmi_bool(&pr, "DisableScriptScanning").map(|off| !off);
                st.maps = wmi_u8(&pr, "MAPSReporting");
                st.samples = wmi_u8(&pr, "SubmitSamplesConsent");
                st.pua = wmi_u8(&pr, "PUAProtection");
                st.cfa = wmi_u8(&pr, "EnableControlledFolderAccess");
                st.exclusions = wmi_str_list(&pr, "ExclusionPath");
            }
        }
        // Read live running HVCI state once (does not change until reboot).
        let _ = HVCI_RUNNING.get_or_init(|| {
            let dg = wmi_connect_ns(DEVICE_GUARD_NS)?;
            let obj = wmi_first(&dg, "SELECT SecurityServicesRunning FROM Win32_DeviceGuard")?;
            wmi_i32_list(&obj, "SecurityServicesRunning").map(|list| is_hvci_running_services(&list))
        });
        *DEF.lock().unwrap() = Some(st);
        DEF_READING.store(false, SeqCst);
        ping();
    });
}

pub(super) fn def_snapshot() -> Option<DefState> {
    DEF.lock().unwrap().clone()
}

/// The newest detections out of `wevtutil ... /f:xml` (newest event first; one detection logs several events).
pub(super) fn parse(xml: &str) -> Vec<Threat> {
    let (mut seen, mut out) = (vec![], vec![]);
    for event in xml.split("<Event ").skip(1) {
        let data = |name: &str| {
            let start = format!("<Data Name='{name}'>");
            let v = event.split_once(&start).and_then(|x| x.1.split_once("</Data>")).map_or("", |x| x.0);
            v.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
        };
        let id = data("Detection ID");
        if id.is_empty() || seen.contains(&id) || out.len() == 8 {
            continue;
        }
        seen.push(id);
        let date: String = data("Detection Time").chars().take(10).collect();
        let path = data("Path");
        // one detection may list several things ("file:_a; process:_..."): the first is the file
        let first = path.split("; ").next().unwrap_or("");
        out.push(Threat { name: data("Threat Name"), date, action: data("Action Name"), quarantined: data("Action ID") == "2", path: first.split_once(":_").map_or(first, |x| x.1).to_string() });
    }
    out
}

pub(super) fn read_threats() {
    if READING.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        use std::os::windows::process::CommandExt;
        let exe = std::path::PathBuf::from(winrust_common::launch::system32_dir()).join("wevtutil.exe");
        let args = ["qe", "Microsoft-Windows-Windows Defender/Operational", "/q:*[System[(EventID=1116 or EventID=1117)]]", "/c:100", "/rd:true", "/f:xml", "/uni:true"];
        let xml = std::process::Command::new(exe).args(args).creation_flags(NO_WINDOW).output().map_or_else(|_| vec![], |o| o.stdout);
        let wide: Vec<u16> = xml.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        *THREATS.lock().unwrap() = Some(parse(&String::from_utf16_lossy(&wide)));
        READING.store(false, SeqCst);
        ping();
    });
}


pub(crate) fn open_uri(_hwnd: HWND, uri: &str) {
    if !is_defender_uri(uri) { return; }
    let route=uri.to_owned();
    std::thread::spawn(move||{
        if !sys::launch_uri(&route) {
            note("Windows Security is unavailable. Check the installed Windows components.".into());
        }
    });
}

/// Runs MpCmdRun in the background, one at a time, and says in the bottom bar how it ended.
pub(crate) fn defender(args: Vec<String>) {
    if BUSY.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let exe = std::path::PathBuf::from(winrust_common::launch::program_files_dir()).join(r"Windows Defender\MpCmdRun.exe");
        let ok = std::process::Command::new(exe).args(&args).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
        BUSY.store(false, SeqCst);
        forget();
        note(match (ok, args[0].as_str()) {
            (true, "-Scan") => t!("Готово: угроз не найдено", "Done: no threats found", ar: "تم: لم يُعثر على مخاطر", ja: "完了: 脅威は見つかりませんでした", pt: "Concluído: nenhuma ameaça encontrada", zh: "完成：未发现威胁", es: "Listo: no se encontraron amenazas", de: "Fertig: keine Bedrohungen gefunden", fr: "Terminé : aucune menace détectée", tr: "Tamamlandı: tehdit bulunamadı", tw: "完成：未發現威脅", ko: "완료: 위협이 없습니다", uk: "Готово: загроз не виявлено", pl: "Gotowe: nie znaleziono zagrożeń"),
            (true, _) => t!("Вирусные базы обновлены", "Virus definitions updated", ar: "حُدّثت تعريفات الفيروسات", ja: "ウイルス定義を更新しました", pt: "Definições de vírus atualizadas", zh: "病毒定义已更新", es: "Definiciones de virus actualizadas", de: "Virendefinitionen aktualisiert", fr: "Définitions de virus à jour", tr: "Virüs tanımları güncellendi", tw: "病毒定義已更新", ko: "바이러스 정의를 업데이트했습니다", uk: "Вірусні бази оновлено", pl: "Zaktualizowano definicje wirusów"),
            (false, _) => t!("Не получилось или найдены угрозы: откройте окно защиты", "Failed or threats found: open the protection window", ar: "فشل أو عُثر على مخاطر: افتح نافذة الحماية", ja: "失敗したか脅威が見つかりました: 保護の画面を開いてください", pt: "Falhou ou há ameaças: abra a janela de proteção", zh: "失败或发现威胁：请打开保护窗口", es: "Error o amenazas: abre la ventana de protección", de: "Fehlgeschlagen oder Bedrohungen gefunden: Schutzfenster öffnen", fr: "Échec ou menaces détectées : ouvrez la fenêtre de protection", tr: "Başarısız ya da tehdit bulundu: koruma penceresini açın", tw: "失敗或發現威脅：請開啟保護視窗", ko: "실패했거나 위협이 있습니다: 보호 창을 여세요", uk: "Не вдалося або знайдено загрози: відкрийте вікно захисту", pl: "Niepowodzenie lub znaleziono zagrożenia: otwórz okno ochrony"),
        }
        .into());
    });
    ping();
}

