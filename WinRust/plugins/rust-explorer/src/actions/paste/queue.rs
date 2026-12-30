use super::*;

pub(crate) fn copy_active() -> bool { ACTIVE_JOB.with_borrow(Option::is_some) }
pub(crate) fn remember_copy(action: &Option<UndoAction>) {
    if let Some(UndoAction::Copy(records)) = action {
        ACTIVE_JOB.with_borrow(|job| {
            if let Some(ticket) = job.as_ref().and_then(|j| j.ticket.as_ref()) { ticket.remember(records); }
        });
    }
}

pub(crate) fn waiting() -> usize { QUEUED.with_borrow(Vec::len) }

pub(crate) fn queued() -> Vec<(u64, String)> {
    QUEUED.with_borrow(|queue| queue.iter().map(|job| {
        let name = |p: &Path| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().chars().take(20).collect::<String>();
        let first = job.paths.first().map_or_else(String::new, |p| name(p));
        let verb = if job.cut { t!("Переместить", "Move") } else { t!("Копировать", "Copy") };
        (job.id, format!("{verb}  {first}  →  {}", name(&job.dir)))
    }).collect())
}

pub(crate) fn edit_queue(id: u64, remove: bool) {
    let removed = QUEUED.with_borrow_mut(|q| {
        let pos = q.iter().position(|job| job.id == id)?;
        let job = q.remove(pos);
        if remove { Some(job) } else { q.insert(0, job); None }
    });
    if let Some(job) = removed {
        if let Some(t) = job.ticket { t.finish(false, true); }
        if job.cut && CUT_PENDING.get() == job.clipboard { CUT_PENDING.set(0); }
        sh::end_async_drop(job.async_drop, false);
    }
}

pub(crate) fn recover_copy(h: HWND, from: Vec<PathBuf>, to: PathBuf, ticket: Ticket) {
    if jobs::busy() || copy_active() || waiting() != 0 {
        warn(h, t!("Дождитесь завершения копирования.", "Wait for the current transfers to finish."));
    } else if jobs::retry(h as isize, from, to) {
        ACTIVE_JOB.set(Some(JobMeta { after: AfterTransfer::Refresh, async_drop: None, ticket: Some(ticket) }));
    }
}

#[test]
fn an_open_queue_menu_cannot_cancel_a_different_job() {
    let job = |id| Queued { id, ticket: None, paths: vec![], dir: PathBuf::new(), cut: false,
        clipboard: 0, after: AfterTransfer::Refresh, async_drop: None };
    QUEUED.set(vec![job(1), job(2), job(3)]);
    edit_queue(3, false);
    edit_queue(1, true);
    edit_queue(1, true);
    assert_eq!(queued().iter().map(|v| v.0).collect::<Vec<_>>(), vec![3, 2]);
    QUEUED.set(vec![]);
}
