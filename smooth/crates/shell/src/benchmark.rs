use std::{collections::{HashMap, VecDeque}, time::Instant};
use windows::{core::{w, PCWSTR}, Win32::System::Performance::*};

pub struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
    since: Instant,
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { let _ = PdhCloseQuery(self.query); }
    }
}

impl Gpu {
    pub fn open() -> Option<Self> {
        let mut g = Self {
            query: Default::default(), counter: Default::default(), buffer: vec![], since: Instant::now(),
        };
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut g.query) != 0
                || PdhAddEnglishCounterW(g.query, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut g.counter) != 0
                || PdhCollectQueryData(g.query) != 0 {
                return None;
            }
        }
        g.since = Instant::now();
        Some(g)
    }

    pub fn read(&mut self) -> Option<f32> {
        if self.since.elapsed().as_millis() < 100 { return None; }
        unsafe {
            if PdhCollectQueryData(self.query) != 0 { return None; }
            let (mut bytes, mut n) = (0, 0);
            let unit = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            for _ in 0..3 {
                let dst = (!self.buffer.is_empty()).then_some(self.buffer.as_mut_ptr());
                bytes = bytes.max((self.buffer.len() * unit) as u32);
                let result = PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut n, dst);
                if result == PDH_MORE_DATA && (1..=16_777_216).contains(&bytes) {
                    self.buffer.resize((bytes as usize).div_ceil(unit) + 32, Default::default());
                    continue;
                }
                if result != 0 { break; }
                let mut engines = HashMap::new();
                for item in self.buffer.get(..n as usize)? {
                    if item.FmtValue.CStatus <= 1 && !item.szName.is_null() {
                        let value = item.FmtValue.Anonymous.doubleValue;
                        if value.is_finite() && value >= 0.0 {
                            add_engine(&mut engines, &item.szName.to_string().ok()?, value);
                        }
                    }
                }
                return engines.into_values().reduce(f64::max).map(|v| (v / 100.0).clamp(0.0, 1.0) as f32);
            }
        }
        None
    }
}

fn add_engine(engines: &mut HashMap<String, f64>, instance: &str, value: f64) {
    if let Some((_, suffix)) = instance.split_once("luid_") {
        let key = suffix.split("_engtype_").next().unwrap_or(suffix);
        if let Some(total) = engines.get_mut(key) { *total += value; }
        else { engines.insert(key.to_string(), value); }
    }
}

#[derive(Default)]
pub struct Metric {
    pub points: VecDeque<Option<f32>>,
    pub peak: f32,
    total: f64,
    count: u64,
}
impl Metric {
    fn push(&mut self, v: Option<f32>) {
        if self.points.len() == 60 { self.points.pop_front(); }
        self.points.push_back(v);
        if let Some(v) = v {
            self.total += f64::from(v);
            self.count += 1;
            self.peak = self.peak.max(v);
        }
    }

    pub fn avg(&self) -> Option<f32> {
        (self.count != 0).then(|| (self.total / self.count as f64) as f32)
    }
    pub fn value(&self) -> Option<f32> { self.points.back().copied().flatten() }
}

#[derive(Default)]
pub struct History {
    pub metrics: [Metric; 3],
    pub running: bool,
    pub live_gpu: Option<f32>,
    pub done: bool,
    pub seconds: u64,
    start: Option<Instant>,
}

impl History {
    pub fn reopen(&mut self) {
        if !self.running && !self.done { *self = Self::default(); }
    }
    pub fn toggle(&mut self) {
        if self.running {
            self.done = true;
            self.running = false;
            self.seconds = self.start.take().map_or(0, |t| t.elapsed().as_secs());
        } else {
            *self = Self { running: true, start: Some(Instant::now()), ..Default::default() };
        }
    }
    pub fn sample(&mut self, cpu: f32, gpu: Option<f32>, used: u64, total: u64) {
        self.live_gpu = gpu;
        if self.done { return; }
        self.seconds = self.start.get_or_insert_with(Instant::now).elapsed().as_secs();
        let ram = (total > 0).then(|| used as f32 / total as f32);
        for (metric, value) in self.metrics.iter_mut().zip([Some(cpu), gpu, ram]) {
            metric.push(value.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregates_per_engine_and_physical_adapter() {
        let mut e = HashMap::new();
        add_engine(&mut e, "pid_1_luid_0x0_0xa_phys_0_eng_0_engtype_3D", 15.0);
        add_engine(&mut e, "pid_2_luid_0x0_0xa_phys_0_eng_0_engtype_3D", 25.0);
        add_engine(&mut e, "pid_1_luid_0x0_0xb_phys_0_eng_0_engtype_3D", 20.0);
        assert_eq!(e.len(), 2);
        assert_eq!(e["0x0_0xa_phys_0_eng_0"], 40.0);
    }

    #[test]
    fn stopped_benchmark_keeps_results_and_skips_missing_samples() {
        let mut h = History::default();
        h.toggle();
        h.sample(0.0, Some(0.75), 2, 4);
        for _ in 0..65 { h.sample(1.0, None, 2, 4); }
        h.toggle();
        h.sample(0.0, Some(0.25), 3, 4);
        h.reopen();
        assert_eq!(h.metrics[1].avg(), Some(0.75));
        assert_eq!(h.metrics[2].points.len(), 60);
        assert_eq!(h.metrics[2].peak, 0.5);
        h.toggle();
        assert_eq!(h.metrics[1].avg(), None);
    }

    #[test]
    #[ignore = "requires WDDM performance counters"]
    fn live_gpu_counter() {
        let mut g = Gpu::open().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(600));
        let v = g.read().unwrap();
        assert!((0.0..=1.0).contains(&v));
        println!("Hardware GPU load {:.2}%", v * 100.0);
    }
}
