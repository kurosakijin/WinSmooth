use super::*;
use winrust_common::{launch, ownership};

pub(super) fn label() -> &'static str { t!("Стать владельцем", "Take ownership") }

pub(super) fn take(h: HWND, path: &Path) {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE}, UI::Shell::SEE_MASK_NOCLOSEPROCESS};
    let Ok(held) = ownership::pin(path) else {
        return warn(h, t!("Выберите локальный файл или папку без ссылок.", "Choose a local file or folder without links."));
    };
    if !ownership::personal_item(path) { return; }
    let question = t!("Назначить подтверждающую учётную запись владельцем только этого объекта?", "Make the account approving the Windows prompt the owner of this item only?");
    let prompt = w(&format!("{question}\n\n{}", path.display()));
    let title = w(label());
    if unsafe { MessageBoxW(h, prompt.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) } != IDYES { return; }
    let file = w(&format!(r"{}\takeown.exe", launch::system32_dir()));
    let params = w(&format!("/F {}", launch::quoted_arg(&path.to_string_lossy())));
    let verb = w("runas");
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.hwnd = h;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_HIDE;
    if unsafe { ShellExecuteExW(&mut info) } == 0 || info.hProcess.is_null() { return; }
    let (proc, owner) = (info.hProcess as isize, h as isize);
    std::thread::spawn(move || unsafe {
        let mut code = 1;
        WaitForSingleObject(proc as _, INFINITE);
        GetExitCodeProcess(proc as _, &mut code);
        CloseHandle(proc as _);
        drop(held);
        let msg = if code == 0 { t!("Владелец изменён.", "Ownership changed.") }
            else { t!("Не удалось изменить владельца.", "Windows could not change the owner.") };
        MessageBoxW(owner as _, w(msg).as_ptr(), title.as_ptr(), if code == 0 { MB_ICONINFORMATION } else { MB_ICONWARNING });
    });
}
