use super::*;

#[derive(Clone, Copy, PartialEq)]
struct Member { h: isize, process: u32, monitor: isize, zone: Zone }

thread_local! {
    static GROUPS: RefCell<Vec<Vec<Member>>> = const { RefCell::new(Vec::new()) };
}

fn add(groups: &mut Vec<Vec<Member>>, members: Vec<Member>) {
    for group in groups.iter_mut() {
        group.retain(|m| !members.iter().any(|new| new.h == m.h));
    }
    groups.retain(|g| g.len() >= 2);
    if members.len() >= 2 { groups.push(members); }
}

pub fn remember(monitor: isize, layout: usize, placed: &[(usize,isize)]) {
    let members = placed.iter().map(|&(slot,h)| Member { h, process: pid(hwnd(h)), monitor, zone: LAYOUTS[layout][slot] }).collect();
    GROUPS.with_borrow_mut(|groups| {
        groups.retain(|g| g.iter().any(|w| exists(w.h) && pid(hwnd(w.h)) == w.process));
        add(groups, members);
    });
}

fn still_snapped(member: &Member) -> bool {
    let h = member.h;
    if !eligible(h) || pid(hwnd(h)) != member.process || monitor(h) != member.monitor { return false; }
    let Some(area) = crate::taskbar::work_area(member.monitor) else { return false; };
    unsafe {
        let w = hwnd(h);
        if IsZoomed(w).as_bool() { return false; }
        if IsIconic(w).as_bool() { return true; }
        let mut outer = RECT::default();
        if GetWindowRect(w, &mut outer).is_err() { return false; }
        let a = frame(w,outer);
        let b = member.zone.bounds(area);
        [a.left-b.left,a.top-b.top,a.right-b.right,a.bottom-b.bottom].iter().all(|d| d.abs() <= 6)
    }
}

/// Raise the other panes without changing which member gets the keyboard.
pub fn from_taskbar(target: isize) {
    let siblings = GROUPS.with_borrow_mut(|groups| {
        let Some(group) = groups.iter_mut().find(|g| g.iter().any(|m| m.h == target)) else { return Vec::new() };
        group.retain(still_snapped);
        if !group.iter().any(|m| m.h == target) { return Vec::new(); }
        group.iter().filter(|m| m.h != target).map(|m| m.h).collect()
    });
    for h in siblings {
        unsafe {
            let w = hwnd(h);
            if IsIconic(w).as_bool() { let _ = ShowWindowAsync(w, SW_SHOWNOACTIVATE); }
            let _ = SetWindowPos(w, Some(HWND_TOP), 0,0,0,0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS);
        }
    }
    activate(target);
}

#[test]
fn moving_between_groups_never_links_unrelated_windows() {
    let member = |h| Member { h, process: 1, monitor: 2, zone: LEFT };
    let mut groups = Vec::new();
    add(&mut groups, vec![member(1),member(2)]);
    add(&mut groups, vec![member(2),member(3)]);
    assert!(groups == [vec![member(2),member(3)]]);
    add(&mut groups, vec![member(3)]);
    assert!(groups.is_empty());
}
