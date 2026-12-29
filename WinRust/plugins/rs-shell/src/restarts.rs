//! How often a program that keeps dying is started again.
use std::time::{Duration, Instant};

/// So many starts are allowed within `WINDOW`; rare crashes do not add up.
const MAX: u32 = 3;
const WINDOW: Duration = Duration::from_secs(120);
/// How long the desktop is left alone after that.
pub(crate) const PAUSE: Duration = Duration::from_secs(300);

pub(crate) struct Restarts { starts: u32, since: Instant }

impl Restarts {
    pub(crate) fn new(now: Instant) -> Self { Self { starts: 0, since: now } }

    pub(crate) fn due(&self, absent: u32, seen: bool, now: Instant) -> bool {
        let attempts = if now.duration_since(self.since) > WINDOW { 0 } else { self.starts };
        absent >= match attempts { 0 if seen => 2, 0 | 1 => 6, 2 => 10, _ => 18 }
    }

    /// Counts one more start, failed ones too; false = it keeps dying, do not start it.
    pub(crate) fn allow(&mut self, now: Instant) -> bool {
        if now.duration_since(self.since) > WINDOW { *self = Self::new(now); }
        self.starts += 1;
        self.starts <= MAX
    }
}

#[test]
fn recover_quickly_but_space_out_repeated_failures() {
    let t = Instant::now();
    let mut restarts = Restarts::new(t);
    assert!(!restarts.due(2, false, t));
    assert!(restarts.due(2, true, t));
    for delay in [6, 10, 18] {
        assert!(restarts.allow(t));
        assert!(!restarts.due(delay - 1, true, t));
        assert!(restarts.due(delay, true, t));
    }
    assert!(!restarts.allow(t));
    assert!(restarts.due(2, true, t + WINDOW + Duration::from_secs(1)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_starts_in_two_minutes_and_then_no_more() {
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        let mut r = Restarts::new(t);
        assert!([6, 12, 18].into_iter().all(|s| r.allow(at(s))));
        assert!(!r.allow(at(24)));
        assert!(r.allow(at(121)), "a new window: counted from the start");
    }

    #[test]
    fn rare_crashes_never_stop_it() {
        let t = Instant::now();
        let mut r = Restarts::new(t);
        assert!((1..20).all(|i| r.allow(t + Duration::from_secs(i * 60 * 10))));
    }
}
