//! Optional real-frame benchmark. A completed frame is not a display refresh.
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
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
            "{} {} FPS | Present {}/s | {} | {} | wait {:.1}ms",
            if self.bench { "Bench GPU" } else { "GPU" },
            self.fps,
            self.presents,
            if self.boost { "Boost".into() } else { self.label() },
            self.surface,
            self.avg_wait
        )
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
            "status" => return format!("{} | Fake Hz: {} (bench only)", self.line(), self.fake_hz.map_or("off".into(), |n| n.to_string())),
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
