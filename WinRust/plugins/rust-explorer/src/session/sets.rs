use super::*;

fn file(slot: usize) -> Option<PathBuf> {
    (slot <= 4).then(|| folder().map(|p| p.join(format!("group-{slot}.saved"))))?
}

pub(crate) fn store(slot: usize) -> bool {
    let Some(file) = file(slot) else { return false };
    let Some(mut group) = ST.try_with(|s| {
        let st = s.try_borrow().ok()?;
        Some(Saved { active: st.active, place: String::new(), tabs: st.tabs.iter().take(MAX_TABS).map(|t| t.dir.clone()).collect() })
    }).ok().flatten() else { return false };
    group.filter(allowed);
    if group.tabs.is_empty() { return false; }
    let data = group.encode();
    data.len() as u64 <= MAX_BYTES && fs::create_dir_all(file.parent().unwrap()).is_ok()
        && winrust_common::style::write_atomic_bytes(&file, data.as_bytes()).is_ok()
}

fn read(slot: usize) -> Option<Saved> {
    let path = file(slot)?;
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES { return None; }
    Saved::decode(&fs::read_to_string(path).ok()?)
}

pub(crate) fn summary(slot: usize) -> Option<String> {
    let group = read(slot)?;
    let p = &group.tabs[group.active];
    let name = crate::navigate::label(p);
    Some(format!("{}  ·  {}", name.chars().take(26).collect::<String>(), group.tabs.len()))
}

pub(crate) fn open(h: HWND, slot: usize) {
    let Some(mut saved) = read(slot) else { return };
    saved.filter(available);
    if saved.tabs.is_empty() { return crate::warn(h, "None of the saved folders are available."); }
    let mut indices = vec![];
    for folder in saved.tabs {
        let existing = ST.with_borrow(|s| s.tabs.iter().enumerate().position(|(i, tab)| tab.dir == folder && !indices.contains(&i)));
        let index = existing.unwrap_or_else(|| {
            let n = ST.with_borrow(|s| s.tabs.len());
            crate::tab_insert(h, n, folder, false);
            n
        });
        indices.push(index);
    }
    crate::tab_select(h, indices[saved.active]);
}
