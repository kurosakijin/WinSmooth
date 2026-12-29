use crate::app::App;
use crate::state::{Act, IconRef, Menu, What};
use crate::ui::*;
use smooth_core::rect;
use smooth_platform::wins::{self, snap::{self, LAYOUTS, Zone}};

#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    monitor: isize,
    target: isize,
    selected: Option<usize>,
    placed: Vec<(usize, isize)>,
    choices: Vec<(isize, u32)>,
}

impl Picker {
    fn next_slot(&self) -> Option<usize> {
        (0..LAYOUTS[self.selected?].len()).find(|i| !self.placed.iter().any(|(slot,_)| slot == i))
    }
    pub fn size(&self) -> (f32, f32) {
        if self.placed.is_empty() { (396.0, 238.0) } else { (356.0, 84.0 + self.choices.len() as f32 * 38.0) }
    }
    pub fn draw(&self, ui: &mut Ui) {
        let c = ui.c;
        let area = ui.p.area().inset(16.0, 12.0);
        if !self.placed.is_empty() {
            let layout = self.selected.unwrap();
            ui.text("Snap Assist", rect(area.x, area.y, 220.0, 24.0), 15.0, 600, c.text);
            ui.text("Choose another window", rect(area.x, area.y+24.0, 220.0, 20.0), 12.0, 400, c.dim);
            let mini = rect(area.right()-80.0, area.y, 80.0, 46.0);
            for (n,z) in LAYOUTS[layout].iter().enumerate() {
                let tint = if Some(n) == self.next_slot() { c.accent }
                    else if self.placed.iter().any(|(i,_)| *i == n) { c.dim } else { c.track };
                ui.p.fill(cell(*z, mini), 3.0, tint);
            }
            for (i,(h,_)) in self.choices.iter().enumerate() {
                let Some(win) = ui.st.wins.iter().find(|w| w.hwnd == *h) else { continue };
                let mut row = rect(area.x-6.0, area.y+54.0+38.0*i as f32, area.w+12.0, 36.0);
                ui.spot(row, &win.title, 6.0, Act::Snap(self.clone(), layout, i));
                ui.center(&(i+1).to_string(), row.cut_left(26.0), 11.0, 500, c.dim);
                let app = ui.st.owner.get(h).cloned().unwrap_or_default();
                ui.picture(&IconRef::App(app), row.cut_left(32.0).center(21.0,21.0));
                ui.text(&win.title, row.inset(4.0,0.0), 13.0, 400, c.text);
            }
            return;
        }
        ui.text("Snap layouts", rect(area.x, area.y, 148.0, 24.0), 15.0, 600, c.text);
        let hint = if self.selected.is_some() { "Choose a numbered zone" } else { "Choose a zone or press 1–6" };
        ui.text(hint, rect(area.right()-166.0, area.y, 166.0, 24.0), 12.0, 400, c.dim);
        for (i,layout) in LAYOUTS.iter().enumerate() {
            let r = rect(area.x + (i%3) as f32*124.0, area.y + 36.0 + (i/3) as f32*92.0, 116.0, 68.0);
            let hot = self.selected == Some(i);
            ui.p.fill(r, 7.0, if hot { c.accent } else { c.line });
            ui.p.fill(r.inset(1.0,1.0), 6.0, c.track);
            for (n,z) in layout.iter().enumerate() {
                let slot = cell(*z, r.inset(3.0,3.0));
                let label = format!("Layout {}, zone {}", i+1, n+1);
                ui.spot(slot, &label, 3.5, Act::Snap(self.clone(), i, n));
                ui.p.fill(slot, 3.5, c.accent.alpha(if hot { 0.40 } else { 0.18 }));
                if hot { ui.center(&(n+1).to_string(), slot, 12.0, 600, c.text); }
            }
            ui.center(&(i+1).to_string(), rect(r.x, r.bottom()+1.0, r.w, 18.0), 11.0, 500, if hot { c.accent } else { c.dim });
        }
    }
}

fn cell(Zone(l,t,r,b): Zone, a: smooth_core::Rect) -> smooth_core::Rect {
    rect(a.x+l as f32*a.w/6.0, a.y+t as f32*a.h/6.0, (r-l) as f32*a.w/6.0, (b-t) as f32*a.h/6.0).inset(1.5,1.5)
}

impl App {
    fn picker(&self) -> Option<&Picker> {
        if let What::Menu(Menu::Snap(p)) = &self.shown.menu.as_ref()?.what { Some(p) } else { None }
    }

    fn show_snap(&mut self, picker: Picker) {
        let monitor = if self.screen(picker.monitor).is_some() { picker.monitor } else { self.here() };
        let Some(screen) = self.screen(monitor) else { return };
        let x = (screen.m.w as f32 / screen.scale - picker.size().0) / 2.0;
        self.open_menu(What::Menu(Menu::Snap(picker)), monitor, x, 64.0);
    }

    pub fn snap_picker(&mut self) {
        if self.run.hands_off { return; }
        if self.picker().is_some() {
            self.close_menu();
            if wins::exists(self.before) { wins::activate(self.before); }
            return;
        }
        let h = wins::foreground();
        let target = if self.screens.iter().any(|s| s.input == h) { self.before } else { h };
        self.close(false);
        if !snap::eligible(target) { return; }
        self.refresh_switch_windows();
        self.show_snap(Picker { monitor: snap::monitor(target), target, selected: None, placed: vec![], choices: vec![] });
    }

    pub fn snap_digit(&mut self, vk: u16) -> bool {
        let Some(mut p) = self.picker().cloned() else { return false };
        let n = match vk { 49..=57 => vk-49, 97..=105 => vk-97, _ => return false } as usize;
        if let Some(layout) = p.selected {
            let count = if p.placed.is_empty() { LAYOUTS[layout].len() } else { p.choices.len() };
            if n < count { self.snap_to(p, layout, n); }
        } else if n < LAYOUTS.len() {
            p.selected = Some(n);
            self.show_snap(p);
        }
        true
    }

    pub fn snap_to(&mut self, mut p: Picker, layout: usize, index: usize) {
        self.close(false);
        if self.run.hands_off { return; }
        let (slot,h) = if p.placed.is_empty() {
            p.selected = Some(layout);
            (index,p.target)
        } else {
            let Some(&(h,pid)) = p.choices.get(index) else { return };
            if !self.st.wins.iter().any(|w| w.hwnd == h && w.pid == pid) { return; }
            let Some(slot) = p.next_slot() else { return };
            (slot,h)
        };
        if !snap::place(h, p.monitor, LAYOUTS[layout][slot]) {
            self.say("Couldn’t move this window", "Try a resizable application.");
            return;
        }
        p.placed.push((slot,h));
        snap::remember(p.monitor, layout, &p.placed);
        self.before = h;
        if p.next_slot().is_some() {
            p.choices = self.st.wins.iter()
                .filter(|w| w.monitor == p.monitor && !p.placed.iter().any(|(_,h)| *h == w.hwnd)
                    && !w.title.is_empty() && snap::eligible(w.hwnd))
                .map(|w| (w.hwnd,w.pid)).take(8).collect();
            if !p.choices.is_empty() { self.show_snap(p); return; }
        }
        wins::activate(h);
    }
}
