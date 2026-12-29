//! Разовая тяжёлая подготовка запуска в фоновом потоке (#1790): перечисление видеоадаптеров (DXGI, проба
//! Direct3D 12 по каждому адаптеру) и создание счётчиков PDH с их первым сбором. Вместе это сотни миллисекунд,
//! на медленном ПК — секунды, и делать это на UI-потоке до первого показа окна нельзя: окно уже видно, а оно
//! не отвечает. `refresh` забирает готовое и подставляет в `Data`.
use super::{GpuSeries, GpuState};
use crate::{gpu, hw, perf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// Готовые адаптеры и счётчики (`None` — PDH не поднялся).
pub(super) enum WarmInit {
    Adapters(Vec<GpuState>),
    Counters(perf::Perf, Vec<perf::DiskSample>, Vec<String>),
}

pub(super) fn start(hwnd: usize) -> Receiver<WarmInit> {
    let (tx, rx) = mpsc::channel();
    let publish = move |value| {
        if tx.send(value).is_ok() && hwnd != 0 {
            unsafe { winapi::um::winuser::PostMessageW(hwnd as _, crate::app::GATHERED, 0, 0); }
        }
    };
    let counters = publish.clone();
    std::thread::spawn(move || {
        if let Some(mut perf) = perf::Perf::new() {
            let sample = perf.sample();
            counters(WarmInit::Counters(perf, sample.disks, sample.nics.into_iter().map(|n| n.name).collect()));
        }
    });
    std::thread::spawn(move || {
        let mut adapters = gpu::adapters(|list| {
            let rows = list.iter().cloned().map(|adapter| GpuState {
                adapter, reg: Default::default(), util: 0.0, ded_used: 0, shr_used: 0, temp: None, series: GpuSeries::default(),
            }).collect();
            publish(WarmInit::Adapters(rows));
        });
        adapters.extend(gpu::npus(&adapters)); // after the video cards, whose numbers stay as they are
        let gpus = adapters
            .into_iter()
            .map(|a| GpuState { reg: hw::gpu_registry(&a.name, a.npu), adapter: a, util: 0.0, ded_used: 0, shr_used: 0, temp: None, series: GpuSeries::default() })
            .collect();
        publish(WarmInit::Adapters(gpus));
    });
    rx
}

/// Что уже готово из фоновой подготовки.
pub(super) enum Ready<T> {
    Pending,
    Done(T),
    Failed, // поток завершился, ничего не прислав (паника в DXGI/D3D12): ждать больше нечего
}

pub(super) fn poll<T>(rx: &Receiver<T>) -> Ready<T> {
    match rx.try_recv() {
        Ok(v) => Ready::Done(v),
        Err(TryRecvError::Empty) => Ready::Pending,
        Err(TryRecvError::Disconnected) => Ready::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_tells_pending_from_arrived_and_from_a_finished_worker() {
        let (tx, rx) = mpsc::channel::<WarmInit>();
        assert!(matches!(poll(&rx), Ready::Pending));
        assert!(tx.send(WarmInit::Adapters(vec![])).is_ok());
        assert!(matches!(poll(&rx), Ready::Done(WarmInit::Adapters(gpus)) if gpus.is_empty()));
        drop(tx);
        assert!(matches!(poll(&rx), Ready::Failed));
    }
}
