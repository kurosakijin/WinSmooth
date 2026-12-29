use super::*;
use windows::{
    core::{GUID, PWSTR},
    Win32::{System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER},
        UI::Shell::{IExplorerCommand, IShellItemArray, SHCreateShellItemArrayFromDataObject}},
};
use winrust_common::reg;

const FIRST: usize = 0xa100;
const LIMIT: usize = 128;
const RAR: &str = "b41db860-64e4-11d2-9906-e49fadc173ca";

fn class(text: &str) -> Option<GUID> {
    let text = text.trim().trim_matches(['{','}']);
    if text.len() != 36 || ![8,13,18,23].iter().all(|&i| text.as_bytes()[i] == b'-') { return None; }
    let hex = text.replace('-', "");
    (hex.len() == 32).then(||u128::from_str_radix(&hex,16).ok()).flatten().map(GUID::from_u128)
}

fn handlers(paths: &[PathBuf]) -> Vec<GUID> {
    let mut keys = vec!["AllFilesystemObjects".to_string()];
    if paths.iter().all(|p| p.is_dir()) {
        keys.extend(["Directory".into(), "Folder".into()]);
    } else if paths.iter().all(|p| p.is_file()) {
        keys.push("*".into());
        if let Some(ext) = paths[0].extension().and_then(|s|s.to_str()).filter(|s|
            !s.is_empty() && paths.iter().all(|p|p.extension().is_some_and(|e|e.eq_ignore_ascii_case(s)))) {
            keys.push(format!(r"SystemFileAssociations\.{ext}"));
            if let Some(prog) = reg::get_text(&format!(r"HKCR\.{ext}"), "") { keys.push(prog); }
        }
    }
    let mut ids = vec![];
    let rar = format!(r"HKCR\PackagedCom\ClassIndex\{{{RAR}}}");
    if reg::subkeys(&rar).iter().any(|v|v.starts_with("WinRAR.ShellExtension_")) {
        ids.push(class(RAR).unwrap());
    }
    for kind in keys {
        let shell = format!(r"HKCR\{kind}\shell");
        for verb in reg::subkeys(&shell) {
            let path = format!(r"{shell}\{verb}");
            if reg::exists(&path, Some("LegacyDisable")) || reg::exists(&path, Some("ProgrammaticAccessOnly"))
                || reg::exists(&path, Some("Extended")) || reg::exists(&path, Some("AppliesTo")) { continue; }
            let Some(id) = reg::get_text(&path, "ExplorerCommandHandler").as_deref().and_then(class) else { continue; };
            if !ids.contains(&id) { ids.push(id); }
        }
    }
    ids
}

fn take_text(value: PWSTR) -> Option<String> {
    if value.is_null() { return None; }
    unsafe {
        let s = value.to_string().ok();
        CoTaskMemFree(Some(value.0.cast()));
        s.map(|s| s.replace("&&", "\u{1}").replace('&',"").replace('\u{1}',"&"))
            .filter(|s|!s.trim().is_empty())
    }
}

pub(super) struct Commands {
    items: IShellItemArray,
    verbs: Vec<IExplorerCommand>,
}

impl Commands {
    pub(super) fn add_to(menu: HMENU, h: HWND, paths: &[PathBuf]) -> Option<Self> {
        if paths.is_empty() || paths.iter().any(sh::is_portable) || winrust_common::launch::elevated() { return None; }
        let handlers = handlers(paths);
        if handlers.is_empty() { return None; }
        let data = sh::data_object_for(h,paths).ok()?;
        let items = unsafe { SHCreateShellItemArrayFromDataObject(&data).ok()? };
        let mut commands = Self { items, verbs: vec![] };
        for id in handlers.into_iter().take(24) {
            let Ok(cmd) = (unsafe { CoCreateInstance::<_,IExplorerCommand>(&id, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER) }) else { continue; };
            commands.append(menu, cmd, 0);
        }
        Some(commands)
    }

    fn append(&mut self, parent: HMENU, cmd: IExplorerCommand, depth: u32) {
        if self.verbs.len() >= LIMIT || depth > 3 { return; }
        unsafe {
            let flags = cmd.GetFlags().unwrap_or_default();
            if flags & 8 != 0 {
                let count = GetMenuItemCount(parent);
                if count > 0 && GetMenuState(parent, count as u32 - 1, MF_BYPOSITION) & MF_SEPARATOR == 0 {
                    menu::sep(parent);
                }
                return;
            }
            let Ok(state) = cmd.GetState(&self.items, false) else { return; };
            if state & 2 != 0 { return; }
            let Some(label) = cmd.GetTitle(&self.items).ok().and_then(take_text) else { return; };
            let icon = if label.to_lowercase().contains("winrar") { "\u{F012}" } else { "\u{E74C}" };
            if state & 1 != 0 { menu::item_off(parent,0,icon,&label); return; }
            if flags & 1 != 0 {
                let Ok(children) = cmd.EnumSubCommands() else { return; };
                let sub = CreatePopupMenu();
                if sub.is_null() { return; }
                let first = self.verbs.len();
                for _ in 0..LIMIT {
                    let mut one = [None];
                    let mut count = 0;
                    if children.Next(&mut one,Some(&mut count)).is_err() || count == 0 { break; }
                    if let Some(child) = one[0].take() { self.append(sub,child,depth+1); }
                    if self.verbs.len() >= LIMIT { break; }
                }
                if self.verbs.len() == first { DestroyMenu(sub); return; }
                menu::submenu(parent, icon, &label, sub);
                self.verbs.push(cmd);
            } else {
                menu::item(parent, FIRST + self.verbs.len(), icon, &label, state & 8 != 0);
                self.verbs.push(cmd);
            }
        }
    }

    pub(super) fn run(&self, h: HWND, id: usize) -> bool {
        let Some(verb) = self.verbs.get(id.wrapping_sub(FIRST)) else { return false; };
        if let Err(error) = unsafe { verb.Invoke(&self.items, None) } {
            if error.code().0 as u32 != 0x800704c7 { warn(h,&error.message()); }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn class_ids_are_validated() {
        assert_eq!(class(&format!("{{{RAR}}}")), Some(GUID::from_u128(0xb41db860_64e4_11d2_9906_e49fadc173ca)));
        assert!(class("not a class").is_none());
    }

    #[test]
    fn registered_winrar_supplies_real_commands() {
        if !reg::subkeys(&format!(r"HKCR\PackagedCom\ClassIndex\{{{RAR}}}")).iter().any(|v|v.starts_with("WinRAR.ShellExtension_"))
            || winrust_common::launch::elevated() { return; }
        sh::init();
        let file = std::env::current_exe().unwrap();
        unsafe {
            let m = CreatePopupMenu();
            let commands = Commands::add_to(m,std::ptr::null_mut(),&[file]).expect("selection data");
            let count = commands.verbs.len();
            DestroyMenu(m);
            assert!(count > 0, "No registered commands");
        }
    }
}
