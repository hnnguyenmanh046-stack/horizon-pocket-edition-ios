//! Optional real-frame benchmark. A completed frame is not a display refresh.
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

// Upper bounds for CPU-side present-call interval histogram, in milliseconds.
// The last bucket holds intervals above 100 ms. Not display or GPU timing.
const PRESENT_INTERVAL_BOUNDS_MS: [u64; 7] = [8, 16, 17, 25, 33, 50, 100];
fn present_bucket(interval: Duration) -> usize {
    PRESENT_INTERVAL_BOUNDS_MS.iter().position(|&ms| interval <= Duration::from_millis(ms))
        .unwrap_or(PRESENT_INTERVAL_BOUNDS_MS.len())
}
fn p95_interval_bucket(bins: &[u64; 8]) -> Option<&'static str> {
    let total: u64 = bins.iter().sum();
    if total == 0 { return None; }
    let target = total - total / 20; // ceil(95% of total), without multiplication overflow
    let mut sum = 0;
    for (i, n) in bins.iter().enumerate() {
        sum += *n;
        if sum >= target {
            return Some(["≤8ms", "≤16ms", "≤17ms", "≤25ms", "≤33ms", "≤50ms", "≤100ms", ">100ms"][i]);
        }
    }
    None
}
#[derive(Default)]
pub struct Rate {
    // None = use the original renderer. Some(0) = no software sleep.
    limit: Option<u32>,
    active: bool,
    hud: bool,
    bench: bool,
    boost: bool,
    fake_hz: Option<u32>,
    surface: &'static str,
    waits: f64,
    samples: u64,
    avg_wait: f64,
    completed: Arc<AtomicU64>,
    sent: u64,
    fps: u32,
    presents: u32,
    last_present_call: Option<Instant>,
    present_intervals: u64,
    slow_present_intervals: u64,
    max_present_interval: Duration,
    last_present_intervals: u64,
    last_slow_present_intervals: u64,
    last_max_present_interval: Duration,
    present_interval_bins: [u64; 8],
    last_present_interval_bins: [u64; 8],
    sample: Option<Instant>,
    next: Option<Instant>,
    slot: Option<Instant>,
    period: Duration,
}
impl Rate {
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn enabled(&self) -> bool {
        self.limit.is_some()
    }
    pub fn fps(&self) -> Option<u32> {
        self.active.then_some(self.fps)
    }
    /// CPU-side present calls per second; this is not the display's measured refresh.
    pub fn present_calls_per_second(&self) -> Option<u32> {
        self.active.then_some(self.presents)
    }
    pub fn label(&self) -> String {
        match self.limit {
            None => "off".into(),
            Some(0) => "Unlimited".into(),
            Some(n) => n.to_string(),
        }
    }
    pub fn boost(&self) -> bool {
        self.active && self.boost
    }
    pub fn observe_surface(&mut self, surface: &'static str, wait: Duration) {
        self.surface = surface;
        self.waits += wait.as_secs_f64() * 1000.;
        self.samples += 1;
    }
    pub fn line(&self) -> String {
        format!(
            "{} {} FPS | Present calls {}/s | {} | {} | wait {:.1}ms",
            if self.bench { "Bench GPU" } else { "GPU" },
            self.fps,
            self.presents,
            if self.boost { "Boost".into() } else { self.label() },
            self.surface,
            self.avg_wait
        )
    }
    /// CPU-side intervals between present calls; not display scanout or GPU time.
    pub fn present_timing_line(&self) -> String {
        format!(
            "Present-call intervals: {} samples | >33ms {} | p95 {} | max {:.1}ms (not display timing)",
            self.last_present_intervals,
            self.last_slow_present_intervals,
            p95_interval_bucket(&self.last_present_interval_bins).unwrap_or("n/a"),
            self.last_max_present_interval.as_secs_f64() * 1000.0,
        )
    }
    pub fn record_present_call(&mut self, now: Instant) {
        if !self.active { return; }
        if let Some(last) = self.last_present_call {
            // Ignore out-of-order samples instead of reporting an artificial zero interval.
            let Some(elapsed) = now.checked_duration_since(last) else { return; };
            self.present_intervals += 1;
            self.present_interval_bins[present_bucket(elapsed)] += 1;
            if elapsed > Duration::from_millis(33) { self.slow_present_intervals += 1; }
            self.max_present_interval = self.max_present_interval.max(elapsed);
        }
        self.last_present_call = Some(now);
    }
    pub fn hud(&self) -> bool {
        self.active && self.hud
    }
    pub fn command(&mut self, arg: &str) -> String {
        if let Some(value) = arg.strip_prefix("fakehz ") {
            if value == "off" {
                self.fake_hz = None;
                self.next = None;
                return "Fake Hz: off (using actual screen rate)".into();
            }
            return match value.parse::<u32>() {
                Ok(n) if (24..=1000).contains(&n) => {
                    self.fake_hz = Some(n);
                    self.next = None;
                    format!("Fake Hz: {n} (benchmark pacing only; not screen Hz)")
                }
                _ => "Usage: /rfps fakehz 24..1000 | off".into(),
            };
        }
        let cap = match arg {
            "off" => None,
            "unlimited" | "on" | "bench" | "boost" | "bench boost" => Some(0),
            "hud on" | "hud off" => {
                self.hud = arg == "hud on";
                return format!("Render FPS: {arg}");
            }
            "status" => return format!("{} | {} | Fake Hz: {} (bench only) | {}", if self.active { "Active" } else { "Paused/off; previous rate may be stale" }, self.line(), self.fake_hz.map_or("off".into(), |n| n.to_string()), self.present_timing_line()),
            n => match n.parse::<u32>() {
                Ok(v) if (30..=800).contains(&v) => Some(v),
                _ => {
                    return "/rfps boost | unlimited | bench [boost] | 30..800 | fakehz 24..1000/off | status | hud on/off | off"
                        .into()
                }
            },
        };
        let fake_hz = if cap.is_some() { self.fake_hz } else { None };
        *self = Self {
            limit: cap,
            fake_hz,
            bench: arg.starts_with("bench"),
            boost: arg.ends_with("boost"),
            hud: true,
            ..Self::default()
        };
        format!("Render FPS: {} (not screen Hz)", self.label())
    }
    pub fn begin(&mut self, playing: bool, hz: f64, now: Instant) {
        let active = self.enabled() && playing;
        if self.active != active {
            self.active = active;
            self.completed = Arc::default();
            self.waits = 0.;
            self.samples = 0;
            self.sent = 0;
            self.last_present_call = None;
            self.present_intervals = 0;
            self.slow_present_intervals = 0;
            self.max_present_interval = Duration::ZERO;
            self.last_present_intervals = 0;
            self.last_slow_present_intervals = 0;
            self.last_max_present_interval = Duration::ZERO;
            self.present_interval_bins = [0; 8];
            self.last_present_interval_bins = [0; 8];
            if active {
                self.fps = 0;
                self.presents = 0;
            }
            self.sample = Some(now);
            self.next = None;
            self.slot = None;
        }
        if !active {
            return;
        }
        // Experimental override changes the benchmark presentation schedule only.
        // It does not change UIKit, the physical display or direct-mode pacing.
        let hz = self.fake_hz.map(f64::from).unwrap_or(hz);
        self.period = Duration::from_secs_f64(1. / if (24.0..=1000.).contains(&hz) { hz } else { 60. });
        let elapsed = now.saturating_duration_since(self.sample.unwrap_or(now));
        if elapsed >= Duration::from_secs(1) {
            let rate = |count: u64| (count as f64 / elapsed.as_secs_f64()).round() as u32;
            self.fps = rate(self.completed.swap(0, Ordering::Relaxed));
            self.presents = rate(self.sent);
            self.last_present_intervals = std::mem::take(&mut self.present_intervals);
            self.last_slow_present_intervals = std::mem::take(&mut self.slow_present_intervals);
            self.last_max_present_interval = std::mem::take(&mut self.max_present_interval);
            self.last_present_interval_bins = std::mem::take(&mut self.present_interval_bins);
            self.avg_wait = self.waits / self.samples.max(1) as f64;
            self.waits = 0.;
            self.samples = 0;
            self.sent = 0;
            self.sample = Some(now);
        }
    }
    pub fn done(&self) -> impl FnOnce() + Send + 'static + use<> {
        let count = self.completed.clone();
        move || {
            count.fetch_add(1, Ordering::Relaxed);
        }
    }
    pub fn spare(&self, now: Instant) -> bool {
        self.bench && self.active && self.next.is_some_and(|at| now < at)
    }
    pub fn presented(&mut self, now: Instant) {
        self.sent += 1;
        let step = self.period;
        let mut at = self.next.unwrap_or(now) + step;
        if at <= now {
            at = now + step;
        }
        self.next = Some(at);
    }
    fn delay(&mut self, now: Instant) -> Duration {
        let Some(cap) = self.limit.filter(|n| *n != 0) else {
            return Duration::ZERO;
        };
        let step = Duration::from_secs_f64(1. / f64::from(cap));
        let target = self.slot.map_or(now, |last| last + step).max(now);
        self.slot = Some(target);
        target - now
    }
    pub fn pace(&mut self) {
        let d = self.delay(Instant::now());
        if !d.is_zero() {
            std::thread::sleep(d);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fake_hz_is_optional_and_benchmark_only() {
        let mut r = Rate::default();
        let t = Instant::now();
        assert!(r.command("fakehz 1000").contains("1000"));
        r.command("bench boost");
        r.begin(true, 60., t);
        assert_eq!(r.period, Duration::from_millis(1));
        r.presented(t);
        assert!(r.spare(t + Duration::from_micros(500)));
        assert!(!r.spare(t + Duration::from_millis(1)));
        assert!(r.command("status").contains("Fake Hz: 1000"));
        r.command("unlimited");
        r.begin(true, 60., t);
        r.presented(t);
        assert!(!r.spare(t));
        assert_eq!(r.delay(t), Duration::ZERO);
        r.command("fakehz 1001");
        assert_eq!(r.fake_hz, Some(1000));
        r.command("fakehz off");
        r.begin(true, 60., t);
        assert_eq!(r.period, Duration::from_secs_f64(1. / 60.));
        r.command("fakehz 120");
        r.command("off");
        assert_eq!(r.fake_hz, None);
    }
    #[test]
    fn independent_rates() {
        let mut r = Rate::default();
        r.command("bench");
        let start = Instant::now();
        r.begin(true, 60., start);
        for i in 0..800 {
            let t = start + Duration::from_micros(i * 1250);
            if !r.spare(t) {
                r.presented(t);
            }
            r.done()();
        }
        r.begin(true, 60., start + Duration::from_secs(1));
        assert_eq!(r.fps(), Some(800));
        assert_eq!(r.presents, 60);
        assert_eq!(r.present_calls_per_second(), Some(60));
        assert_eq!(r.delay(start), Duration::ZERO);
    }
    #[test]
    fn direct_never_skips_present() {
        let mut r = Rate::default();
        r.command("unlimited");
        let t = Instant::now();
        r.begin(true, 60., t);
        for _ in 0..120 {
            r.presented(t);
            r.done()();
            assert!(!r.spare(t));
        }
        r.begin(true, 60., t + Duration::from_secs(1));
        assert_eq!(r.fps(), Some(120));
        assert_eq!(r.presents, 120);
        assert!(r.line().contains("Present calls 120/s"));
        r.begin(false, 60., t + Duration::from_secs(2));
        assert!(r.command("status").contains("120 FPS"));
    }
    #[test]
    fn boost_keeps_present() {
        let mut r = Rate::default();
        let t = Instant::now();
        r.command("boost");
        r.begin(true, 60., t);
        r.presented(t);
        r.observe_surface("FIFO", Duration::from_millis(5));
        assert!(r.boost());
        assert!(!r.spare(t));
        r.begin(true, 60., t + Duration::from_secs(1));
        assert!(r.line().contains("FIFO | wait 5.0ms"));
        r.command("off");
        assert!(!r.boost());
    }
    #[test]
    fn slow_gpu() {
        let mut r = Rate::default();
        r.command("800");
        let t = Instant::now();
        r.begin(true, 60., t);
        for _ in 0..83 {
            r.done()();
        }
        r.begin(true, 60., t + Duration::from_secs(1));
        assert_eq!(r.fps(), Some(83));
        assert_eq!(r.presents, 0);
        assert_eq!(r.delay(t), Duration::ZERO);
        assert_eq!(r.delay(t), Duration::from_micros(1250));
    }
    #[test]
    fn pause() {
        let mut r = Rate::default();
        let t = Instant::now();
        r.command("120");
        r.begin(true, 60., t);
        let old = r.done();
        r.begin(false, 60., t);
        assert!(!r.active());
        r.begin(true, 60., t);
        old();
        r.begin(true, 60., t + Duration::from_secs(2));
        assert_eq!(r.fps(), Some(0));
        r.command("off");
        assert!(!r.enabled());
    }
    #[test]
    fn histogram_reports_upper_bucket_not_display_rate() {
        assert_eq!(p95_interval_bucket(&[0; 8]), None);
        assert_eq!(present_bucket(Duration::from_millis(16)), 1);
        assert_eq!(present_bucket(Duration::from_micros(16_001)), 2);
        assert_eq!(present_bucket(Duration::from_millis(101)), 7);
        let mut bins = [0; 8];
        bins[1] = 95; bins[7] = 5;
        assert_eq!(p95_interval_bucket(&bins), Some("≤16ms"));
        bins[1] = 94; bins[7] = 6;
        assert_eq!(p95_interval_bucket(&bins), Some(">100ms"));
    }
    #[test]
    fn present_call_intervals_are_bounded_and_exclude_pause() {
        let mut r = Rate::default();
        let start = Instant::now();
        r.command("unlimited");
        r.begin(true, 60.0, start);
        r.record_present_call(start);
        r.record_present_call(start + Duration::from_millis(16));
        r.record_present_call(start + Duration::from_millis(56));
        r.begin(true, 60.0, start + Duration::from_secs(1));
        assert_eq!(r.last_present_intervals, 2);
        assert_eq!(r.last_slow_present_intervals, 1);
        assert_eq!(r.last_max_present_interval, Duration::from_millis(40));
        assert!(r.command("status").contains("not display timing"));
        r.begin(false, 60.0, start + Duration::from_secs(2));
        r.record_present_call(start + Duration::from_secs(3));
        r.begin(true, 60.0, start + Duration::from_secs(4));
        r.record_present_call(start + Duration::from_secs(4));
        r.begin(true, 60.0, start + Duration::from_secs(5));
        assert_eq!(r.last_present_intervals, 0);
        assert_eq!(r.last_slow_present_intervals, 0);
    }
    #[test]
    fn out_of_order_present_samples_do_not_distort_intervals() {
        let mut r = Rate::default();
        let start = Instant::now();
        r.command("unlimited");
        r.begin(true, 60.0, start);
        r.record_present_call(start + Duration::from_millis(20));
        r.record_present_call(start + Duration::from_millis(10));
        r.record_present_call(start + Duration::from_millis(36));
        r.begin(true, 60.0, start + Duration::from_secs(1));
        assert_eq!(r.last_present_intervals, 1);
        assert_eq!(r.last_max_present_interval, Duration::from_millis(16));
        assert_eq!(r.last_present_interval_bins[1], 1);
        assert!(r.command("status").contains("Active"));
        r.begin(false, 60.0, start + Duration::from_secs(2));
        assert!(r.command("status").contains("previous rate may be stale"));
    }
    #[test]
    fn capped_pacing_does_not_catch_up_after_a_stall() {
        let mut r = Rate::default();
        r.command("100");
        let start = Instant::now();
        r.begin(true, 60., start);
        assert_eq!(r.delay(start), Duration::ZERO);
        assert_eq!(r.delay(start), Duration::from_millis(10));
        let after_stall = start + Duration::from_secs(3);
        assert_eq!(r.delay(after_stall), Duration::ZERO);
        assert_eq!(r.delay(after_stall), Duration::from_millis(10));
        r.begin(false, 60., after_stall);
        r.begin(true, 60., after_stall);
        assert_eq!(r.delay(after_stall), Duration::ZERO);
    }
    #[test]
    fn invalid_display_rates_fall_back_to_sixty() {
        let mut r = Rate::default();
        r.command("bench");
        let now = Instant::now();
        for hz in [0.0, -1.0, f64::NAN, f64::INFINITY, 1001.0] {
            r.begin(true, hz, now);
            assert_eq!(r.period, Duration::from_secs_f64(1.0 / 60.0));
        }
    }
    #[test]
    fn elapsed() {
        let mut r = Rate::default();
        let t = Instant::now();
        r.command("999");
        assert!(!r.enabled());
        r.command("on");
        r.begin(true, 120., t);
        for _ in 0..120 {
            r.done()();
        }
        r.begin(true, 120., t + Duration::from_secs(2));
        assert_eq!(r.fps(), Some(60));
    }
}
