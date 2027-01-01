//! Optional local-only diagnostics for investigating held attack on iOS.
//! No world names, coordinates, chat, server addresses or identifiers are recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub local: bool,
    pub ready: bool,
    pub using_item: bool,
    pub miss_time: i32,
    pub attack_down: bool,
    pub physical_left: bool,
    pub mining: bool,
    pub destroying: bool,
    pub delay: i32,
}

fn should_emit(elapsed_ms: u64, changed: bool) -> bool {
    elapsed_ms >= 1_000 || (changed && elapsed_ms >= 250)
}
fn line(s: Snapshot) -> String {
    format!("path={} ready={} attack={} physical_left={} using_item={} miss_time={} mining={} destroying={} delay={}\n", if s.local { "local" } else { "remote" }, s.ready as u8, s.attack_down as u8, s.physical_left as u8, s.using_item as u8, s.miss_time, s.mining as u8, s.destroying as u8, s.delay)
}

#[cfg(target_os = "ios")]
pub(crate) fn record(s: Snapshot) {
    use std::{fs::{self, OpenOptions}, io::Write, path::PathBuf, sync::{Mutex, OnceLock}, time::Instant};
    static STATE: OnceLock<Mutex<Option<(Instant, Snapshot)>>> = OnceLock::new();
    let Ok(mut guard) = STATE.get_or_init(|| Mutex::new(None)).try_lock() else { return; };
    let now = Instant::now();
    if let Some((last, previous)) = *guard {
        if !should_emit(now.duration_since(last).as_millis().min(u64::MAX as u128) as u64, previous != s) { return; }
    }
    *guard = Some((now,s));
    let Some(home) = std::env::var_os("HORIZON_HOME").map(PathBuf::from) else { return; };
    if !home.join("HRZMiningDebug.enable").is_file() { return; }
    let path = home.join("HRZMiningDebug.log");
    if fs::metadata(&path).map(|m| m.len() >= 512 * 1024).unwrap_or(false) { return; }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) { let _ = file.write_all(line(s).as_bytes()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Snapshot { Snapshot { local:true,ready:true,using_item:false,miss_time:0,attack_down:true,physical_left:true,mining:false,destroying:false,delay:5 } }
    #[test] fn time_throttle() { assert!(!should_emit(249,true)); assert!(should_emit(250,true)); assert!(!should_emit(999,false)); assert!(should_emit(1000,false)); }
    #[test] fn readable_and_no_sensitive_fields() { assert_eq!(line(sample()),"path=local ready=1 attack=1 physical_left=1 using_item=0 miss_time=0 mining=0 destroying=0 delay=5\n"); }
    #[test] fn detects_changes() { let mut x=sample(); let y=x; x.attack_down=false; assert_ne!(x,y); }
}
