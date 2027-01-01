// game-module-cfg: feature = "java-live-tick-wip"
//! Opt-in experimental end-of-server-tick bridge. The iOS workflow compiles the feature,
//! but runtime activation is separately gated and defaults off.
//! One session per process: closing a world quarantines it until app restart.
//! Other JNI entrypoints do not yet all participate in the lease; do not ship enabled.

use std::cell::{Cell, RefCell};
use super::{Game, java_tick_driver::{DriveOutcome, JavaTickDriver}};

struct Session {
    epoch: u64,
    driver: JavaTickDriver,
    stopped: bool,
}
thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    static REENTERED: Cell<bool> = const { Cell::new(false) };
    static REJECTED_EPOCH: Cell<Option<u64>> = const { Cell::new(None) };
}

impl Game<'_> {
    /// Call after all levels finish, on the authoritative server's owning thread.
    pub(super) fn java_live_tick_end(&mut self) {
        if !self.is_logical_server() || !horizon_jvm::events::live_enabled() { return; }
        let Some(epoch) = self.native_lifecycle.epoch().map(|e| e.get()) else { return; };
        if self.world_root.as_os_str().is_empty() { return; }
        SESSION.with(|cell| {
            let Ok(mut slot) = cell.try_borrow_mut() else {
                // Reentry must never dispatch twice. The active driver's own panic/error
                // guards handle any resulting failure at the boundary.
                REENTERED.with(|flag| flag.set(true));
                log::error!("Java live tick re-entered; bridge will stop");
                return;
            };
            if slot.as_ref().is_some_and(|s| s.epoch != epoch) {
                // Dropping the old driver quarantines its global lease. It is not safe to
                // start a second Java world in this process without shutdown support.
                *slot = None;
            }
            if slot.is_none() {
                if REJECTED_EPOCH.with(|rejected| rejected.get() == Some(epoch)) { return; }
                match JavaTickDriver::open(self.world_root.clone(), self.is_dedicated_server()) {
                    Ok(driver) => *slot = Some(Session { epoch, driver, stopped: false }),
                    Err(error) => {
                        REJECTED_EPOCH.with(|rejected| rejected.set(Some(epoch)));
                        log::error!("Java live bridge cannot start: {error}");
                        return;
                    }
                }
            }
            let Some(session) = slot.as_mut() else { return; };
            if session.stopped { return; }
            REENTERED.with(|flag| flag.set(false));
            let outcome = session.driver.step(self);
            if REENTERED.with(Cell::get) {
                session.stopped = true;
                log::error!("Java live bridge stopped after re-entry; restart required");
                return;
            }
            match outcome {
                Ok(DriveOutcome::Disabled | DriveOutcome::Completed { .. } | DriveOutcome::Waiting) => {}
                Ok(DriveOutcome::Blocked) => {
                    session.stopped = true;
                    log::error!("Java live bridge stopped: unsupported or undelivered action; restart required");
                }
                Err(error) => {
                    session.stopped = true;
                    log::error!("Java live bridge stopped: {error}; restart required");
                }
            }
        });
    }

    /// Closing from the owner thread drops and quarantines its Java session. If a different
    /// thread closes, the owner's TLS retains the lease (fail closed, no second session).
    pub(super) fn java_live_retire(&mut self) {
        let Some(epoch) = self.native_lifecycle.epoch().map(|e| e.get()) else { return; };
        SESSION.with(|cell| {
            if let Ok(mut slot) = cell.try_borrow_mut() {
                if slot.as_ref().is_some_and(|s| s.epoch == epoch) { *slot = None; }
            } else {
                REENTERED.with(|flag| flag.set(true));
                log::error!("Java live bridge retirement re-entered; bridge will stop");
            }
        });
    }
}
