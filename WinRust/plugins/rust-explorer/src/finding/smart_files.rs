use super::*;
use std::{collections::HashMap, io::{self, Read}, os::windows::fs::MetadataExt};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT};
use crate::workspace::{tickets, tags};

pub(crate) const FILTERS: [(&str, &str); 3] = [
    ("kind:duplicates", "Duplicate files"),
    ("size:large", "Large files (100 MB+)"),
    ("date:week", "Modified in the last 7 days"),
];

const SKIP: u32 = FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE | 0x40000 | 0x400000;
const LIMIT: usize = 100_000;

pub(super) fn start(h: HWND, dir: &Path, query: &str) -> bool {
    let Some((key, label)) = FILTERS.iter().chain(tags::TAGS.iter()).copied().find(|(k, _)| k.eq_ignore_ascii_case(query.trim())) else { return false };
    let tag = tags::TAGS.iter().position(|(k, _)| *k == key);
    if in_zip() || dir.starts_with(sh::PORTABLE) || tag.is_none() && (!dir.is_absolute() || !dir.is_dir()) { return false; }
    let root = dir.to_owned();
    let hw = h as isize;
    let request = wm::NETWORK_NAV.bump();
    prepare_search_list(h, key, vec![], label, "", true);
    ui::place_edit(ST.with_borrow(|st| st.tab));
    let era = wm::LISTING.current();
    let hidden = SHOW_HIDDEN.load(Relaxed);
    std::thread::spawn(move || {
        let live = || wm::LISTING.is_live(era) && wm::NETWORK_NAV.is_live(request);
        let (hits, cut) = match tag {
            Some(i) => (tags::paths(i).into_iter().take_while(|_| live()).filter(|p| tickets::local(p)).collect(), false),
            None => scan(&root, key, hidden, &live),
        };
        if !live() { return; }
        let rows = hits.into_iter().filter_map(|p| {
            let meta = fs::symlink_metadata(&p).ok()?;
            ((meta.is_file() || tag.is_some()) && meta.file_attributes() & SKIP == 0).then(|| crate::state::row(crate::exact::show_name(p.as_os_str()), Some(&meta)))
        }).collect();
        let _ = wm::SEARCH.post(hw, SearchStep { era, q: key.into(), where_: format!(" · {label}"), rows, done: true, cut, flipped: false });
    });
    true
}

fn scan(root: &Path, key: &str, hidden: bool, live: &impl Fn() -> bool) -> (Vec<PathBuf>, bool) {
    let mut pending = vec![root.to_owned()];
    let mut candidates = HashMap::<u64, Vec<PathBuf>>::new();
    let mut found = vec![];
    let mut count = 0;
    let mut cut = false;
    let now = std::time::SystemTime::now();
    'walk: while let Some(dir) = pending.pop() {
        if !live() { return (vec![], false); }
        if !tickets::plain(&dir) { continue; }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            if !live() { return (vec![], false); }
            count += 1;
            if count > LIMIT { cut = true; break 'walk; }
            let Ok(meta) = e.metadata() else { continue };
            if meta.file_attributes() & (SKIP | 4 | if hidden { 0 } else { 2 }) != 0 { continue; }
            if meta.is_dir() { pending.push(e.path()); continue; }
            if !meta.is_file() { continue; }
            match key {
                "kind:duplicates" => candidates.entry(meta.len()).or_default().push(e.path()),
                "size:large" if meta.len() >= 100_000_000 => found.push(e.path()),
                "date:week" if meta.modified().is_ok_and(|t| now.duration_since(t).is_ok_and(|d| d.as_secs() <= 604800)) => found.push(e.path()),
                _ => {}
            }
        }
    }
    let mut sets: Vec<_> = candidates.into_iter().filter(|(_, paths)| paths.len() > 1).collect();
    sets.sort_unstable_by_key(|(size, _)| std::cmp::Reverse(*size));
    for (_, paths) in sets {
        let mut buckets: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for path in paths {
            if !live() { return (vec![], false); }
            let Ok(mut file) = fs::File::open(&path) else { continue };
            if let Ok(Some(digest)) = winrust_common::store::sha256_read(&mut file, |_| live()) {
                buckets.entry(digest).or_default().push(path);
            }
        }
        for group in buckets.values_mut().filter(|v| v.len() > 1) {
            group.sort();
            let first = &group[0];
            let matches: Vec<_> = group[1..].iter().filter(|p| equal(first, p, live).unwrap_or(false)).collect();
            if !matches.is_empty() {
                found.push(first.clone());
                found.extend(matches.into_iter().cloned());
            }
        }
    }
    (found, cut)
}

fn equal(a: &Path, b: &Path, live: &impl Fn() -> bool) -> io::Result<bool> {
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    let (mut x, mut y) = (vec![0; 65536], vec![0; 65536]);
    while live() {
        let n = a.read(&mut x)?;
        if n == 0 { return Ok(b.read(&mut y)? == 0); }
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] { return Ok(false); }
    }
    Ok(false)
}

#[test]
fn same_length_is_not_a_duplicate_and_cancellation_stops_the_walk() {
    let root = env::temp_dir().join(format!("winsmooth-smart-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(root.join("child")).unwrap();
    for (name, data) in [("one","same"), ("two","diff"), ("child/three","same")] {
        fs::write(root.join(name), data).unwrap();
    }
    let (paths, cut) = scan(&root, "kind:duplicates", false, &|| true);
    assert!(!cut);
    assert_eq!(paths.len(), 2);
    assert!(!paths.contains(&root.join("two")));
    assert_eq!(scan(&root, "date:week", true, &|| true).0.len(), 3);
    assert!(scan(&root, "size:large", true, &|| true).0.is_empty());
    assert!(scan(&root, "kind:duplicates", false, &|| false).0.is_empty());
    fs::remove_dir_all(root).unwrap();
}
