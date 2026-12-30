use super::{Progress, AtomicU64, Relaxed, Mutex, Instant};
use std::time::Duration;

pub(crate) const RATES: [u64; 6] = [0, 1, 5, 10, 25, 100];
static RATE: AtomicU64 = AtomicU64::new(0);
static EPOCH: AtomicU64 = AtomicU64::new(0);

pub(crate) fn rate() -> u64 { RATE.load(Relaxed) }

pub(crate) fn set(value: u64) {
    if RATES.contains(&value) {
        RATE.store(value, Relaxed);
        EPOCH.fetch_add(1, Relaxed);
    }
}

#[derive(Default)]
pub(super) struct Pacer(Mutex<Option<(u64, Instant)>>);

impl Pacer {
    fn schedule(&self, now: Instant, epoch: u64, mib: u64, bytes: u64) -> Instant {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let next = state.filter(|(v, _)| *v == epoch).map_or(now, |(_, t)| t.max(now));
        let end = next + Duration::from_secs_f64(bytes as f64 / (mib * 1_048_576) as f64);
        *state = Some((epoch, end));
        end
    }
}

impl Progress {
    pub(super) fn account(&self, delta: u64) -> bool {
        if delta == 0 { return self.wait(); }
        self.bytes.fetch_add(delta, Relaxed);
        let epoch = EPOCH.load(Relaxed);
        let mib = rate();
        if mib != 0 {
            let end = self.pacer.schedule(Instant::now(), epoch, mib, delta);
            while EPOCH.load(Relaxed) == epoch && !self.cancelled() {
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() { break; }
                std::thread::sleep(left.min(Duration::from_millis(30)));
            }
        }
        self.wait()
    }
}

#[test]
fn parallel_workers_share_a_budget_and_changing_it_drops_old_debt() {
    let p = Pacer::default();
    let t = Instant::now();
    assert_eq!(p.schedule(t, 0, 1, 524288) - t, Duration::from_millis(500));
    assert_eq!(p.schedule(t, 0, 1, 524288) - t, Duration::from_secs(1));
    assert_eq!(p.schedule(t, 1, 5, 524288) - t, Duration::from_millis(100));
}
