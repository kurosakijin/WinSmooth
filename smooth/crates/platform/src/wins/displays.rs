use super::*;
use crate::util::{Monitor, monitors};

fn neighbor(screens: &[Monitor], current: isize, right: bool) -> Option<isize> {
    if screens.len() < 2 { return None; }
    let mut order: Vec<_> = screens.iter().collect();
    order.sort_by_key(|m| (m.x + m.w / 2, m.y + m.h / 2));
    let i = order.iter().position(|m| m.id == current)?;
    Some(order[(i + if right { 1 } else { order.len() - 1 }) % order.len()].id)
}

pub fn shift(h: isize, right: bool) -> bool {
    let Some(to) = neighbor(&monitors(), snap::monitor(h), right) else { return false };
    move_window(h, to)
}

pub fn move_window(h: isize, to: isize) -> bool {
    let from = snap::monitor(h);
    if h == 0 || from == to || !exists(h) || pid(hwnd(h)) == std::process::id() { return false; }
    let Some(m) = monitors().into_iter().find(|m| m.id == to) else { return false };
    let Some((l,t,r,b)) = crate::taskbar::work_area(to) else { return false; };
    if let Some(zone) = snap::current_zone(h, from) { return snap::place(h, to, zone); }
    let x = (l+(r-l)/2).clamp(m.x, m.x+m.w-1);
    let y = (t+(b-t)/2).clamp(m.y, m.y+m.h-1);
    landing(h, x, y).is_some_and(|dest| dest.monitor == to && move_to(h, &dest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(id: isize, x: i32, y: i32) -> Monitor {
        Monitor { id, name: String::new(), x, y, w: 1920, h: 1080, scale: 1.0, primary: id == 1 }
    }

    #[test]
    fn physical_order_ignores_enumeration_and_handles_stacked_screens() {
        let all = [screen(1,0,0),screen(2,-1920,0),screen(3,0,-1080)];
        assert_eq!(neighbor(&all, 2, true), Some(3));
        assert_eq!(neighbor(&all, 3, true), Some(1));
        assert_eq!(neighbor(&all, 2, false), Some(1));
        assert_eq!(neighbor(&all[..1], 1, true), None);
        assert_eq!(neighbor(&all, 999, false), None);
    }
}
