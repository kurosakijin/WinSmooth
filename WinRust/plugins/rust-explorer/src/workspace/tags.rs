use crate::*;
use std::collections::BTreeSet;
use std::os::windows::fs::OpenOptionsExt;

pub(crate) const TAGS: [(&str, &str); 5] = [
    ("tag:work", "Work"), ("tag:personal", "Personal"), ("tag:important", "Important"),
    ("tag:review", "Review"), ("tag:later", "Later"),
];

fn file(tag: usize) -> Option<PathBuf> {
    TAGS.get(tag)?;
    Some(PathBuf::from(env::var_os("LOCALAPPDATA")?).join(r"WinSmooth\Tags").join(format!("{tag}.txt")))
}

fn read(file: &Path) -> std::io::Result<BTreeSet<PathBuf>> {
    if !file.try_exists()? { return Ok(BTreeSet::new()); }
    let meta = fs::symlink_metadata(file)?;
    if !meta.is_file() || meta.len() > 2 * 1024 * 1024 { return Err(std::io::Error::other("Invalid tag list")); }
    Ok(fs::read_to_string(file)?.lines().map(PathBuf::from).filter(|p| session::allowed(p) && p.is_absolute()).collect())
}

pub(crate) fn paths(tag: usize) -> BTreeSet<PathBuf> {
    file(tag).and_then(|f| read(&f).ok()).unwrap_or_default()
}

fn change(file: &Path, selected: &[PathBuf], remove: bool) -> std::io::Result<()> {
    fs::create_dir_all(file.parent().unwrap())?;
    let _guard = fs::OpenOptions::new().write(true).truncate(false).create(true).share_mode(0)
        .custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE).open(file.with_extension("lock"))?;
    let mut stored = read(file)?;
    for p in selected {
        if remove { stored.remove(p); } else { stored.insert(p.clone()); }
    }
    let text = stored.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n");
    if text.len() > 2 * 1024 * 1024 { return Err(std::io::Error::other("Tag list is full")); }
    winrust_common::style::write_atomic_bytes(file, text.as_bytes())
}

pub(super) fn edit(h: HWND) {
    let paths_to_tag = selected().2;
    if paths_to_tag.is_empty() || !paths_to_tag.iter().all(|p| super::tickets::local(p)) {
        warn(h, t!("Выберите локальные файлы.", "Select files or folders on a local drive first."));
        return;
    }
    let mut remove = [false; TAGS.len()];
    let id = unsafe {
        let m = CreatePopupMenu();
        for (i, (_, name)) in TAGS.iter().enumerate() {
            let tagged = paths(i);
            remove[i] = paths_to_tag.iter().all(|p| tagged.contains(p));
            menu::item(m, i + 1, "\u{E8EC}", name, remove[i]);
        }
        menu::track(h, m)
    };
    if id <= 0 { return; }
    let i = id as usize - 1;
    if let Some(path) = file(i) && let Err(e) = change(&path, &paths_to_tag, remove[i]) { warn(h, &e.to_string()); }
    if ui::search_query().as_deref() == Some(TAGS[i].0) { search(h, TAGS[i].0); }
}

#[test]
fn tags_reopen_without_touching_the_original_items() {
    let folder = env::temp_dir().join(format!("winsmooth-tags-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let file = folder.join("tags.txt");
    let items = [folder.join("one"), folder.join("日本語")];
    change(&file, &items, false).unwrap();
    change(&file, &items[..1], true).unwrap();
    assert_eq!(read(&file).unwrap().into_iter().collect::<Vec<_>>(), &items[1..]);
    assert!(!items[1].exists());
    fs::remove_dir_all(folder).unwrap();
}
