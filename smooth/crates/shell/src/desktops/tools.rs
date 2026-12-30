use super::*;
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::{Field, State};
use crate::views::topic;
use smooth_core::{edit::TextBox, i18n::tr};
use smooth_platform::util;
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};

#[derive(Clone)]
pub enum Tool {
    Rename(usize),
    Shift(usize, usize),
    Picture(usize),
    Reset(usize),
    Move(isize, usize),
    Share(isize),
    Monitor(isize, isize),
    Bar(String),
    Game(isize),
}

pub fn label(st: &State, i: usize) -> String {
    st.cfg.general.desktops.get(i).filter(|v| !v.name.is_empty()).map(|v| v.name.clone())
        .unwrap_or_else(|| format!("{} {}", tr("Desktop"), i + 1))
}

fn matches_game(exe: &str, entry: &str) -> bool {
    !entry.is_empty() && (exe.eq_ignore_ascii_case(entry)
        || exe.rsplit('\\').next().is_some_and(|name| name.eq_ignore_ascii_case(entry)))
}

pub fn marked(st: &State, exe: &str) -> bool {
    st.cfg.games.exes.iter().any(|e| matches_game(exe, e))
}

impl App {
    pub(crate) fn sync_desktops(&mut self) {
        let n = self.st.desktops.len();
        if self.st.cfg.general.desktops.len() != n {
            self.st.desktops.revision += 1;
            self.set(|c| c.general.desktops.resize_with(n, Default::default));
        }
        self.apply_desktop_picture();
    }

    pub(crate) fn remove_desktop(&mut self, i: usize) {
        if self.st.desktops.len() <= 1 || i >= self.st.desktops.len() { return; }
        self.st.desktops.remove(i);
        self.st.desktops.revision += 1;
        self.set(|c| { if i < c.general.desktops.len() { c.general.desktops.remove(i); } });
        self.sync_desktops();
    }

    pub(crate) fn rename_desktop(&mut self, i: usize, text: &str) {
        if i >= self.st.desktops.len() { return; }
        self.sync_desktops();
        let name = text.trim().chars().filter(|c| !c.is_control()).take(32).collect();
        self.set(|c| c.general.desktops[i].name = name);
        self.dirty |= topic::VIEW;
    }

    pub(crate) fn desktop_picture(&mut self, i: usize, path: String) {
        if i >= self.st.desktops.len() { return; }
        self.sync_desktops();
        self.set(|c| c.general.desktops[i].picture = path);
        if self.st.desktops.current == i { self.apply_desktop_picture(); }
    }

    pub(crate) fn apply_desktop_picture(&self) {
        if !crate::update::paired() || self.run.trial { return; }
        let Some(root) = std::env::var_os("LOCALAPPDATA") else { return };
        let file = std::path::PathBuf::from(root).join(r"WinSmooth\DesktopPicture.txt");
        let pic = self.st.cfg.general.desktops.get(self.st.desktops.current).map_or("", |d| d.picture.as_str());
        if std::fs::read_to_string(&file).unwrap_or_default() == pic { return; }
        if std::fs::create_dir_all(file.parent().unwrap()).is_err()
            || winrust_common::style::write_atomic_bytes(&file, pic.as_bytes()).is_err() { return; }
        unsafe {
            if let Ok(h) = FindWindowW(w!("Progman"), w!("rs-desktop")) {
                let _ = PostMessageW(Some(h), WM_APP + 0x4d1, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub(crate) fn desktop_tool(&mut self, tool: Tool) {
        use Tool::*;
        let n = self.st.desktops.len();
        match tool {
            Rename(i) if i < n => {
                let f = Field::DesktopName(i);
                let mut draft = TextBox::new(&label(&self.st, i));
                draft.select_all();
                self.set_field(Some(f));
                self.st.drafts.insert(f, draft);
                self.focus = None;
            }
            Shift(i, to) if i < n && to < n => {
                self.sync_desktops();
                self.st.desktops.reorder(i, to);
                self.st.desktops.revision += 1;
                self.set(|c| c.general.desktops.swap(i, to));
            }
            Picture(i) if i < n => {
                self.close(false);
                let link = self.link.clone();
                let revision = self.st.desktops.revision;
                util::thread("desktop picture", move || {
                    if let Some(path) = crate::pick::file() {
                        link.send(Msg::DesktopPicture(i, revision, path));
                    }
                });
            }
            Reset(i) => self.desktop_picture(i, String::new()),
            Bar(name) => self.set(|c| {
                let hidden = &mut c.bar.hidden_displays;
                if hidden.contains(&name) { hidden.retain(|m| m != &name); } else { hidden.push(name); }
            }),
            Move(h, _) | Monitor(h, _) | Share(h) | Game(h) => {
                let Some(w) = self.st.wins.iter().find(|w| w.hwnd == h).cloned() else { return };
                self.close(false);
                match tool {
                    Move(_, to) => if self.st.desktops.send(&w, to) { self.sync_desktops(); },
                    Share(_) => {
                        let pair = (h, w.pid);
                        let shared = &mut self.st.desktops.shared;
                        if shared.contains(&pair) { shared.retain(|&v| v != pair); } else { shared.push(pair); }
                    }
                    Monitor(_, to) => { wins::displays::move_window(h, to); }
                    Game(_) if !w.exe.is_empty() => self.set(|c| {
                        let games = &mut c.games.exes;
                        if games.iter().any(|e| matches_game(&w.exe, e)) {
                            games.retain(|e| !matches_game(&w.exe, e));
                        } else { games.push(w.exe); }
                    }),
                    _ => {}
                }
                self.windows();
                self.after(Tick::Windows, 300);
            }
            _ => {}
        }
        self.dirty |= topic::APPS | topic::VIEW;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_does_not_treat_substrings_as_executables() {
        assert!(matches_game(r"C:\Games\RACE.exe", "race.exe"));
        assert!(!matches_game(r"C:\Games\trace.exe", "race.exe"));
        assert!(!matches_game(r"D:\Games\race.exe", r"C:\Games\race.exe"));
    }

    #[test]
    fn move_share_reorder_and_merge_preserve_minimized_windows() {
        let mut d = Desktops::with_count(0);
        let mut w = Win { hwnd: 7, pid: 15, exe: String::new(), title: String::new(),
            monitor: 1, aumid: String::new(), minimized: true };
        d.shared.push((w.hwnd, w.pid));
        d.select(1, vec![w.clone()]);
        assert!(d.groups[0].is_empty());
        assert!(d.send(&w, 2));
        assert!(!d.shared(&w));
        d.reorder(2, 1);
        assert_eq!(d.current, 2);
        let mut list = vec![w.clone()];
        d.visible(&mut list);
        assert!(list.is_empty());
        assert!(!d.groups[1][0].restore);
        w.pid += 1;
        list.push(w);
        d.visible(&mut list);
        assert_eq!(list.len(), 1);
        d.remove(1);
        assert_eq!(d.current, 1);
        assert_eq!(Desktops::with_count(99).len(), LIMIT);
    }
}
