use super::{Progress, copy, volume, walk};
use crate::{undo::{UndoAction, copies}, workspace::tickets};
use std::{fs, path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed};

pub(crate) fn retry(h: isize, from: Vec<PathBuf>, to: PathBuf) -> bool {
    let short = |p: &Path| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
    let common = from.first().and_then(|p| p.parent()).filter(|dir| from.iter().all(|src| src.parent() == Some(dir)));
    let route = (common.map_or_else(|| format!("{} items", from.len()), short), short(&to));
    walk::spawn_job(h, winrust_common::t!("Восстановление", "Recovering").into(), Some(route), move |p| {
        let mut written = vec![];
        let result = recover(&from, &to, p, &mut written);
        if written.is_empty() { return result.map(|_| walk::JobProduct::None).map_err(Into::into); }
        let undo = UndoAction::Copy(copies::capture(written, || true));
        Ok(match result {
            Ok(()) => walk::JobProduct::Undo(undo),
            Err(err) => walk::JobProduct::Partial(undo, err, false),
        })
    })
}

fn visit(src: &Path, dst: &Path, p: &Progress, plan: &mut Vec<(PathBuf, PathBuf, u64)>) -> Result<(), String> {
    if !p.wait() { return Ok(()); }
    if !tickets::plain(src) { return Err(format!("Unavailable folder or link: {}", src.display())); }
    let meta = fs::metadata(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let exists = dst.try_exists().map_err(|e| format!("{}: {e}", dst.display()))?;
    if exists && !tickets::plain(dst) { return Err(format!("Cannot recover into a link: {}", dst.display())); }
    if meta.is_dir() {
        if !exists { fs::create_dir(dst).map_err(|e| format!("{}: {e}", dst.display()))?; }
        if !dst.is_dir() { return Err(format!("Folder name is already in use: {}", dst.display())); }
        for child in fs::read_dir(src).map_err(|e| e.to_string())? {
            if !p.wait() { break; }
            let child = child.map_err(|e| e.to_string())?;
            visit(&child.path(), &dst.join(child.file_name()), p, plan)?;
        }
    } else if meta.is_file() {
        p.set_current(src);
        if exists && dst.is_file() && !copy::changed_since_copy(src, dst) { return Ok(()); }
        let dest = if exists {
            walk::free_name(dst.parent().unwrap(), &dst.file_name().unwrap().to_string_lossy(), false)
        } else { dst.to_path_buf() };
        plan.push((src.to_path_buf(), dest, meta.len()));
        p.total_files.fetch_add(1, Relaxed);
        p.total_bytes.fetch_add(meta.len(), Relaxed);
    }
    Ok(())
}

fn recover(from: &[PathBuf], to: &Path, p: &Progress, written: &mut Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    if !tickets::destination(to) || !tickets::plain(to) || !to.is_dir() { return Err(format!("Destination unavailable: {}", to.display())); }
    let dest = fs::canonicalize(to).map_err(|e| e.to_string())?;
    let mut plan = Vec::new();
    for src in from {
        if !tickets::local(src) || !tickets::plain(src) { return Err(format!("Source unavailable: {}", src.display())); }
        let source = fs::canonicalize(src).map_err(|e| e.to_string())?;
        if walk::path_inside(&dest, &source) || source.parent() == Some(dest.as_path()) {
            return Err(format!("Invalid destination: {}", to.display()));
        }
        visit(src, &to.join(src.file_name().unwrap()), p, &mut plan)?;
    }
    for (src, dst, size) in plan {
        if !p.wait() { break; }
        if !tickets::plain(dst.parent().unwrap()) || !tickets::plain(&src) { return Err("A transfer path changed".into()); }
        p.set_current(&src);
        if let Err(e) = volume::copy_file(&src, &dst, size, false, p) {
            if p.cancelled() { break; }
            return Err(format!("{}: {e}", dst.display()));
        }
        p.files.fetch_add(1, Relaxed);
        written.push((src, dst));
    }
    Ok(())
}

#[test]
fn interrupted_folder_skips_verified_files_and_never_replaces_a_conflict() {
    let root = std::env::temp_dir().join(format!("winsmooth-retry-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let src = root.join("source");
    let to = root.join("target");
    let dst = to.join("source");
    fs::create_dir_all(&dst).unwrap();
    fs::create_dir(&src).unwrap();
    for name in ["complete", "partial", "missing"] { fs::write(src.join(name), b"source").unwrap(); }
    fs::copy(src.join("complete"), dst.join("complete")).unwrap();
    fs::write(dst.join("partial"), b"mine").unwrap();
    let mut made = vec![];
    recover(&[src], &to, &Progress::new("test".into()), &mut made).unwrap();
    assert_eq!(made.len(), 2);
    assert_eq!(fs::read(dst.join("partial")).unwrap(), b"mine");
    assert_eq!(fs::read(dst.join("missing")).unwrap(), b"source");
    assert!(made.iter().all(|(_, dst)| fs::read(dst).unwrap() == b"source"));
    fs::remove_dir_all(root).unwrap();
}
