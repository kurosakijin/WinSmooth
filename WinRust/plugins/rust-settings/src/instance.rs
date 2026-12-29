use super::*;

const REOPEN: u32 = WM_APP + 0x513;
const COPY_APP_SEARCH: usize = 0x5752_4150;
const PROP: &str = "WinSmooth.Settings.Instance";

unsafe fn can_switch(hwnd: HWND) -> bool {
    (unsafe { IsWindowEnabled(hwnd) != 0 }) && APP.with_borrow(|a|
        a.pending == 0 && a.drag.is_none() && a.arr.is_none() && a.thumb.is_none()
        && a.prompt.is_none() && a.connecting.is_none())
}

pub(crate) unsafe fn register(hwnd: HWND) {
    unsafe { SetPropW(hwnd, wide(PROP).as_ptr(), 1isize as _); }
}

pub(crate) unsafe fn reuse(old: HWND, page: Option<usize>, app_query: Option<&str>) -> bool {
    unsafe {
        let ours = !GetPropW(old,wide(PROP).as_ptr()).is_null();
        if !ours && page.is_some() { return false; }
        if IsIconic(old) != 0 { ShowWindowAsync(old, SW_RESTORE); }
        let popup = GetLastActivePopup(old);
        winrust_common::fg::force(popup);
        if ours && popup == old && IsWindowEnabled(old)!=0 {
            if let Some(q) = app_query.filter(|q| page == Some(APPS_PAGE) && !q.is_empty()) {
                let bytes = q.as_bytes();
                if let Ok(cb) = u32::try_from(bytes.len()) {
                    let cds = windows_sys::Win32::System::DataExchange::COPYDATASTRUCT {
                        dwData: COPY_APP_SEARCH,
                        cbData: cb,
                        lpData: bytes.as_ptr() as *mut _,
                    };
                    let mut res = 0usize;
                    if SendMessageTimeoutW(old, WM_COPYDATA, 0, (&raw const cds) as LPARAM, SMTO_ABORTIFHUNG | SMTO_NORMAL, 1000, &mut res) != 0 && res != 0 {
                        return true;
                    }
                }
            }
            PostMessageW(old,REOPEN,page.map_or(0, |p| p+1),0);
        }
        true
    }
}
pub(crate) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    unsafe {
        match msg {
            REOPEN => {
                if wp == 0 && can_switch(hwnd) {
                    sidebar::category(hwnd, 0);
                } else if wp > 0 && wp <= PAGE_KEYS.len() && can_switch(hwnd) {
                    if APP.with_borrow(|a| a.home || a.page != wp-1) {
                        sidebar::close_search(hwnd);
                        goto(hwnd,wp-1);
                    }
                }
                return Some(0);
            }
            WM_COPYDATA if lp != 0 => {
                let cds = std::ptr::read_unaligned(lp as *const windows_sys::Win32::System::DataExchange::COPYDATASTRUCT);
                if cds.dwData == COPY_APP_SEARCH {
                    if !cds.lpData.is_null() && cds.cbData > 0 && cds.cbData <= 1024 && can_switch(hwnd) {
                        let bytes = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
                        if let Some(q) = std::str::from_utf8(bytes).ok().map(normalize_app_query).filter(|s| !s.is_empty()) {
                            if APP.with_borrow(|a| a.home || a.page != APPS_PAGE) {
                                sidebar::close_search(hwnd);
                                goto(hwnd, APPS_PAGE);
                            } else {
                                sidebar::close_search(hwnd);
                                APP.with_borrow_mut(|a| a.apps = None);
                                if GetDlgItem(hwnd, APP_SEARCH).is_null() {
                                    open_app_search(hwnd);
                                }
                                ext::read_programs(ping);
                            }
                            apply_app_query(hwnd, &q);
                            return Some(1);
                        }
                    }
                    return Some(0);
                }
            }
            WM_DESTROY => { RemovePropW(hwnd, wide(PROP).as_ptr()); }
            _ => {}
        }
        None
    }
}
