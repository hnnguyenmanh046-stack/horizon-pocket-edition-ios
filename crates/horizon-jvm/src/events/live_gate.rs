//! Explicit, restart-bound gate for the unfinished live Java game bridge.
//! This switch does not start the JVM and does not certify mod compatibility.
use std::sync::OnceLock;

#[derive(Default)]
struct Gate(OnceLock<bool>);
impl Gate {
    const fn new() -> Self { Self(OnceLock::new()) }
    fn initialize(&self, requested: bool) -> Result<(), &'static str> {
        let configured = self.0.get_or_init(|| requested);
        if *configured == requested { Ok(()) } else { Err("restart required to change Java live bridge") }
    }
    fn enabled(&self) -> bool { self.0.get().copied().unwrap_or(false) }
}
static GATE: Gate = Gate::new();
/// Set once at app startup, before a world or Java thread can run.
pub fn initialize(requested: bool) -> Result<(), &'static str> { GATE.initialize(requested) }
/// Defaults to false even if the launcher did not initialize the gate.
pub fn requested() -> bool { GATE.enabled() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn default_off() { assert!(!Gate::new().enabled()); }
    #[test] fn enable_is_immutable_for_this_process() {
        let g=Gate::new(); assert!(g.initialize(true).is_ok()); assert!(g.enabled());
        assert!(g.initialize(true).is_ok()); assert!(g.initialize(false).is_err()); assert!(g.enabled());
    }
    #[test] fn disabled_cannot_enable_mid_session() {
        let g=Gate::new(); assert!(g.initialize(false).is_ok()); assert!(g.initialize(true).is_err()); assert!(!g.enabled());
    }
    #[test] fn concurrent_initialization_has_one_winner() {
        let g=std::sync::Arc::new(Gate::new());
        let a={let g=g.clone();std::thread::spawn(move || g.initialize(true))};
        let b={let g=g.clone();std::thread::spawn(move || g.initialize(false))};
        let (a,b)=(a.join().unwrap(),b.join().unwrap());assert_ne!(a.is_ok(),b.is_ok());
    }
}
