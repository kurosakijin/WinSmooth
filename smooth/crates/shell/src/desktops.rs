mod tools;
pub use tools::{Tool, label, marked};
use smooth_platform::wins::{self, Win};
use std::time::{Duration, Instant};

struct Saved {
    hwnd: isize,
    pid: u32,
    restore: bool,
}

impl Saved {
    fn matches(&self, w: &Win) -> bool {
        self.hwnd == w.hwnd && self.pid == w.pid
    }
}

pub struct Desktops {
    pub current: usize,
    pub revision: u64,
    // Only inactive desktops own saved windows. New windows join the active desktop.
    groups: Vec<Vec<Saved>>,
    shared: Vec<(isize, u32)>,
    changed: Instant,
}

impl Default for Desktops {
    fn default() -> Self {
        Self { current: 0, revision: 0, groups: vec![vec![]], shared: vec![], changed: Instant::now() }
    }
}

fn restore(group: &mut Vec<Saved>) -> Option<isize> {
    let mut front = None;
    for w in group.drain(..).rev() {
        if w.restore && wins::set_desktop_window(w.hwnd, w.pid, true) {
            front = Some(w.hwnd);
        }
    }
    front
}

pub const LIMIT: usize = 12;

impl Desktops {
    pub fn with_count(count: usize) -> Self {
        let mut d = Self::default();
        d.groups.resize_with(count.clamp(1, LIMIT), Vec::new);
        d
    }

    pub fn shared(&self, w: &Win) -> bool { self.shared.contains(&(w.hwnd, w.pid)) }

    fn reorder(&mut self, from: usize, to: usize) {
        if from >= self.len() || to >= self.len() || from == to { return; }
        self.groups.swap(from, to);
        if self.current == from { self.current = to; } else if self.current == to { self.current = from; }
    }

    fn send(&mut self, w: &Win, to: usize) -> bool {
        if to == self.current || to > self.len() || to >= LIMIT { return false; }
        if !w.minimized && !wins::set_desktop_window(w.hwnd, w.pid, false) { return false; }
        if to == self.len() { self.groups.push(vec![]); }
        self.shared.retain(|&pair| pair != (w.hwnd, w.pid));
        self.groups[to].push(Saved { hwnd: w.hwnd, pid: w.pid, restore: !w.minimized });
        self.changed = Instant::now();
        true
    }
    pub fn len(&self) -> usize { self.groups.len() }

    pub fn visible(&mut self, windows: &mut Vec<Win>) {
        self.shared.retain(|&pair| windows.iter().any(|w| (w.hwnd, w.pid) == pair));
        if self.len() == 1 { return; }
        // Let asynchronous minimization settle. An app subsequently reopened from
        // another desktop should immediately become accessible here.
        let settling = self.changed.elapsed() < Duration::from_millis(250);
        for group in &mut self.groups {
            group.retain(|saved| windows.iter().any(|w| saved.matches(w) && (settling || w.minimized)));
        }
        windows.retain(|w| !self.groups.iter().flatten().any(|s| s.matches(w)));
    }

    pub fn select(&mut self, index: usize, mut windows: Vec<Win>) {
        if index >= LIMIT || index > self.len() || index == self.current { return; }
        self.visible(&mut windows);
        if index == self.len() { self.groups.push(vec![]); }
        self.groups[self.current] = windows.iter()
            .filter(|w| !self.shared(w))
            .filter(|w| w.minimized || wins::set_desktop_window(w.hwnd, w.pid, false))
            .map(|w| Saved { hwnd: w.hwnd, pid: w.pid, restore: !w.minimized })
            .collect();
        self.current = index;
        self.changed = Instant::now();
        if let Some(h) = restore(&mut self.groups[index]) {
            wins::activate(h);
        }
    }

    pub fn remove(&mut self, index: usize) {
        if self.len() < 2 || index >= self.len() { return; }
        let mut removed = self.groups.remove(index);
        if index < self.current || self.current == self.len() { self.current -= 1; }
        restore(&mut self.groups[self.current]);
        restore(&mut removed);
    }
}

impl Drop for Desktops {
    fn drop(&mut self) {
        for group in &mut self.groups { restore(group); }
    }
}
