use super::*;
use crate::zipx::{Item, Made};
use std::collections::{BTreeMap, HashSet};

pub(crate) fn supported(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("rar") || e.eq_ignore_ascii_case("7z")) && lib().is_some()
}

struct Member {
    name: String,
    folder: bool,
    size: u64,
    time: Option<Duration>,
}

fn member(r: &Reader, e: Entry) -> Option<Member> {
    let kind = unsafe { (r.0.archive_entry_filetype)(e) } & 0xf000;
    if !matches!(kind, 0x4000 | 0x8000 | 0) || !unsafe { (r.0.archive_entry_hardlink_w)(e) }.is_null() { return None; }
    let raw = unsafe { text((r.0.archive_entry_pathname_w)(e)) }?;
    if raw.starts_with(['/', '\\']) { return None; }
    let path = safe_path(Path::new(""), &raw).ok()??;
    let name = path.to_str()?.replace('\\', "/");
    let size = unsafe { (r.0.archive_entry_size)(e) }.max(0) as u64;
    let secs = unsafe { (r.0.archive_entry_mtime)(e) };
    let time = (1..=4_354_819_199).contains(&secs).then(|| Duration::from_secs(secs as u64));
    Some(Member { name, folder: kind == 0x4000, size, time })
}

pub(crate) fn list(archive: &Path, inner: &str) -> Result<Vec<Item>, String> {
    let r = Reader::open(archive, false)?;
    let mut children = BTreeMap::new();
    let prefix = if inner.is_empty() { String::new() } else { format!("{}/", inner.trim_matches('/')) };
    while let Some(e) = r.next()? {
        let Some(m) = member(&r, e) else { continue };
        let Some(rest) = m.name.strip_prefix(&prefix) else { continue };
        let Some(name) = rest.split('/').next().filter(|n| !n.is_empty()) else { continue };
        let folder = m.folder || rest.contains('/');
        let row = children.entry(name.to_owned()).or_insert_with(|| Item {
            name: name.to_owned(), dir: folder, size: 0, time: (0, 0x21),
        });
        row.dir |= folder;
        if name == rest {
            row.size = m.size;
            row.time = crate::zipx::dos_timestamp(m.time);
        }
    }
    Ok(children.into_values().collect())
}

fn selected<'a>(name: &'a str, keys: &HashSet<&str>) -> Option<&'a str> {
    let end = name.match_indices('/').map(|(i, _)| i).chain([name.len()]).find(|i| keys.contains(&name[..*i]))?;
    Some(&name[name[..end].rfind('/').map_or(0, |i| i + 1)..])
}

pub(crate) fn size(archive: &Path, names: &[String]) -> Result<u64, String> {
    let keys = names.iter().map(|s| s.trim_matches('/')).collect();
    let r = Reader::open(archive, false)?;
    let mut sum = 0u64;
    while let Some(e) = r.next()? {
        if let Some(m) = member(&r, e) && selected(&m.name, &keys).is_some() { sum = sum.saturating_add(m.size); }
    }
    Ok(sum)
}

pub(crate) fn take(archive: &Path, names: &[String], out: &Path, total: impl FnOnce(u64), mut step: impl FnMut(u64) -> bool) -> Result<(), String> {
    total(size(archive, names)?);
    let keys = names.iter().map(|s| s.trim_matches('/')).collect();
    let r = Reader::open(archive, false)?;
    let mut made = Made::default();
    let mut buf = vec![0u8; 256 * 1024];
    let mut seen = false;
    let mut extract = || -> Result<(), String> {
        while let Some(e) = r.next()? {
            if !step(0) { return Err("cancelled".into()); }
            let Some(m) = member(&r, e) else { continue };
            let Some(name) = selected(&m.name, &keys) else { continue };
            let Some(dest) = safe_path(out, name)? else { continue };
            let err = |e: std::io::Error| format!("{name}: {e}");
            let parent = if m.folder { dest.as_path() } else { dest.parent().ok_or("Missing output directory")? };
            if parent.ancestors().any(|p| std::fs::symlink_metadata(p).is_ok_and(|meta|
                std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0)) {
                return Err(format!("Folder link in output path: {}", parent.display()));
            }
            made.add(parent);
            fs::create_dir_all(parent).map_err(err)?;
            seen = true;
            if m.folder { continue; }
            let path = unused(dest);
            let mut file = fs::File::create_new(&path).map_err(err)?;
            made.created_file(path.clone());
            loop {
                let n = unsafe { (r.0.archive_read_data)(r.1, buf.as_mut_ptr().cast(), buf.len()) };
                if n == RETRY as isize { continue; }
                if n < 0 { return Err(format!("{name}: {}", r.error())); }
                if n == 0 { break; }
                file.write_all(&buf[..n as usize]).map_err(err)?;
                if !step(n as u64) { return Err("cancelled".into()); }
            }
            drop(file);
            if let Some(t) = m.time { set_mtime(&path, UNIX_EPOCH + t); }
        }
        if !seen { return Err("No matching archive entries.".into()); }
        Ok(())
    };
    let result = extract();
    if result.is_err() { made.remove(); }
    result
}

#[test]
fn browse_seven_zip_without_extracting_the_rest() {
    if lib().is_none() { return; }
    let dir = std::env::temp_dir().join(format!("winsmooth-7z-{}-{}",std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("a.7z");
    let mut w = sevenz_rust2::ArchiveWriter::create(&path).unwrap();
    for name in ["a/one.txt", "b/two.txt"] {
        w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(&b"text"[..])).unwrap();
    }
    w.finish().unwrap();
    assert_eq!(crate::zipx::list_dir(&path, "").unwrap().len(), 2);
    let out = dir.join("out");
    crate::zipx::extract_some(&path, &["a".into()], &out).unwrap();
    assert_eq!(std::fs::read(out.join("a/one.txt")).unwrap(), b"text");
    assert!(!out.join("b").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn selected_subtree_uses_component_boundaries() {
    let keys = HashSet::from(["one/a", "one/x.txt"]);
    assert_eq!(selected("one/a/1.bin", &keys), Some("a/1.bin"));
    assert_eq!(selected("one/abc", &keys), None);
    assert_eq!(selected("one/x.txt", &keys), Some("x.txt"));
}
