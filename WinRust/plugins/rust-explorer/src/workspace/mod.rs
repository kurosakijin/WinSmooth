mod pair;
pub(crate) mod tags;
use crate::*;
use jobs::bandwidth;
use windows_sys::Win32::UI::WindowsAndMessaging::{HMENU, MB_YESNOCANCEL, MB_ICONQUESTION, MB_YESNO, IDYES, IDNO};
pub(crate) mod tickets;
pub(crate) mod remote;
pub(crate) mod cloud;

pub(crate) const TOOLS: i32 = 59320;

pub(crate) fn speed_label() -> String {
    match bandwidth::rate() {
        0 => t!("Скорость", "Speed limit").into(),
        n => format!("{n} MiB/s"),
    }
}

unsafe fn speeds(m: HMENU) {
    unsafe {
        for (i, &rate) in bandwidth::RATES.iter().enumerate() {
            let name = if rate == 0 { t!("Без ограничений", "Unlimited").into() } else { format!("{rate} MiB/s") };
            menu::item(m, i + 1, "\u{E9D9}", &name, bandwidth::rate() == rate);
        }
    }
}

pub(crate) unsafe fn transfer_options(h: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        let pending = actions::queued();
        if pending.is_empty() { speeds(m); } else {
            let sub = CreatePopupMenu();
            speeds(sub);
            menu::submenu(m, "\u{E9D9}", &speed_label(), sub);
            menu::sep(m);
            for (i, (_, name)) in pending.iter().take(100).enumerate() {
                let task = CreatePopupMenu();
                if i != 0 { menu::item(task, 10 + i * 2, "\u{E74A}", t!("Выполнить следующим", "Run next"), false); }
                menu::item(task, 11 + i * 2, "\u{E711}", t!("Убрать из очереди", "Remove from queue"), false);
                menu::submenu(m, "\u{E8EF}", name, task);
            }
        }
        let id = menu::track(h, m) as usize;
        if id >= 10 {
            if let Some((job, _)) = pending.get((id - 10) / 2) { actions::edit_queue(*job, !id.is_multiple_of(2)); }
        } else if id > 0 && let Some(rate) = bandwidth::RATES.get(id - 1) { bandwidth::set(*rate); }
    }
}

unsafe fn history(h: HWND) {
    unsafe {
        let pending = tickets::list("pending");
        let completed = tickets::list("done");
        if pending.is_empty() && completed.is_empty() {
            MessageBoxW(h, w(t!("Нет сохранённых копирований.", "No recent or interrupted local copies.")).as_ptr(),
                w(t!("Передачи", "Transfers")).as_ptr(), MB_ICONINFORMATION);
            return;
        }
        let m = CreatePopupMenu();
        let mut items = Vec::new();
        for (retry, group) in [(true, pending), (false, completed)] {
            if !retry && !items.is_empty() && !group.is_empty() { menu::sep(m); }
            for request in group {
                let (icon, label) = if retry { ("\u{E72C}", format!("Recover  {}", request.label())) }
                    else { ("\u{E8B7}", request.label()) };
                items.push((retry, request));
                menu::item(m, items.len(), icon, &label, false);
            }
        }
        let id = menu::track(h, m) as usize;
        if id == 0 || id > items.len() { return; }
        let (retry, request) = items.swap_remove(id - 1);
        if !retry {
            let options = CreatePopupMenu();
            menu::item(options, 1, "\u{E8B7}", "Open destination", false);
            let records = request.undoable();
            if records.is_some() && !jobs::busy() {
                menu::item(options, 2, "\u{E7A7}", "Undo unchanged copies", false);
            }
            menu::item(options, 3, "\u{E711}", "Remove from history", false);
            match menu::track(h, options) {
                1 if request.to.is_dir() => tab_open(request.to),
                1 => warn(h, "The destination is unavailable."),
                2 if !jobs::busy() => if let Some(records) = records {
                    let paths = records.iter().map(|r| r.dst.display().to_string()).collect::<Vec<_>>().join("\n");
                    let question = format!("Move these copies to the Recycle Bin?\n\n{paths}\n\nChanged items will be skipped.");
                    if MessageBoxW(h, w(&question).as_ptr(), w("Undo copy").as_ptr(), MB_ICONQUESTION | MB_YESNO | MB_DEFBUTTON2) == IDYES {
                        let (result, skipped) = jobs::undo_copies(h as isize, &records);
                        if !skipped.is_empty() { warn(h, "Changed or missing copies were skipped."); }
                        if result.deleted.len() == records.len() { request.forget(); }
                        if let sh::Outcome::Failed(e) = result.outcome { warn(h, &e); }
                        reload_kept(h);
                    }
                }
                3 => request.forget(),
                _ => {}
            }
            return;
        }
        let Some(ticket) = request.acquire() else { return };
        let question = format!("{}\n\n{}\n\n{}\n\n{}",
            request.from.iter().take(5).map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"),
            format_args!("{} items  →  {}", request.from.len(), request.to.display()),
            "Yes resumes missing files and keeps both versions of conflicts.",
            "No forgets this recovery entry. Cancel leaves it for later.");
        match MessageBoxW(h, w(&question).as_ptr(), w("Recover interrupted copy").as_ptr(), MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON3) {
            IDYES => actions::recover_copy(h, request.from, request.to, ticket),
            IDNO => ticket.finish(false, true),
            _ => {}
        }
    }
}

pub(crate) unsafe fn append(m: HMENU) {
    unsafe {
        let sub = CreatePopupMenu();
        menu::item(sub, TOOLS as usize + 2, "\u{E8A9}", if pair::active() { "End side by side" } else { "Open side by side" }, false);
        let sets = CreatePopupMenu();
        if session::sets::summary(0).is_some() {
            menu::item(sets, TOOLS as usize + 10, "\u{E72C}", "Reopen last window's tabs", false);
            menu::sep(sets);
        }
        for n in 1..=4 {
            let mut save = format!("Save current tabs to group {n}");
            if let Some(label) = session::sets::summary(n) {
                menu::item(sets, TOOLS as usize + 10 + n, "\u{E8F1}", &format!("Group {n}  ·  {label}"), false);
                save = format!("Replace group {n}");
            }
            menu::item(sets, TOOLS as usize + 20 + n, "\u{E74E}", &save, false);
        }
        menu::submenu(sub, "\u{E8F1}", "Tab groups", sets);
        if !in_zip() && !sh::is_portable(&cur_dir()) {
            let tags = CreatePopupMenu();
            menu::item(tags, TOOLS as usize + 40, "\u{E8EC}", "Tag selected items", false);
            menu::sep(tags);
            for (i, (_, name)) in tags::TAGS.iter().enumerate() {
                menu::item(tags, TOOLS as usize + 41 + i, "\u{E8EC}", name, false);
            }
            menu::submenu(sub, "\u{E8EC}", "Tags", tags);
        }
        if !in_zip() && cur_dir().is_absolute() {
            let search = CreatePopupMenu();
            for (i, (_, label)) in finding::smart_files::FILTERS.iter().enumerate() {
                menu::item(search, TOOLS as usize + 30 + i, "\u{E721}", label, false);
            }
            menu::submenu(sub, "\u{E721}", "Smart folders", search);
        }
        menu::sep(sub);
        menu::item(sub, TOOLS as usize + 51, "\u{E753}", t!("Облачные файлы", "Cloud files…"), false);
        menu::item(sub, TOOLS as usize + 50, "\u{E968}", t!("Подключиться к FTP / SFTP", "Connect to FTP / SFTP…"), false);
        menu::item(sub, TOOLS as usize, "\u{E9D9}", t!("Очередь и скорость", "Copy queue and speed"), false);
        menu::item(sub, TOOLS as usize + 1, "\u{E81C}", t!("История и восстановление", "Copy history and recovery"), false);
        menu::submenu(m, "\u{E8B7}", t!("Файлы", "File tools"), sub);
    }
}

pub(crate) unsafe fn run(h: HWND, id: i32) -> bool {
    unsafe {
        match id - TOOLS {
            50 => remote::open(h,"sftp://"),
            51 => cloud::show(h),
            0 => transfer_options(h),
            1 => history(h),
            2 => pair::toggle(h),
            n @ 10..=14 => session::sets::open(h, (n-10) as usize),
            n @ 21..=24 => {
                let slot = (n-20) as usize;
                if session::sets::summary(slot).is_some() && MessageBoxW(h, w("Replace this saved group with the current tabs?").as_ptr(),
                    w("Tab groups").as_ptr(), MB_ICONQUESTION | MB_YESNO | MB_DEFBUTTON2) != IDYES { return true; }
                if !session::sets::store(slot) { warn(h, "Unable to save this tab group."); }
            }
            40 => tags::edit(h),
            n @ 41..=45 => search(h, tags::TAGS[(n-41) as usize].0),
            n @ 30..=32 => search(h, finding::smart_files::FILTERS[(n-30) as usize].0),
            _ => return false,
        }
        true
    }
}
