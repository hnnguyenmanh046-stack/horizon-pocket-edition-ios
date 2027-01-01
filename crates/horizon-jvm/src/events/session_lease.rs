//! Exclusive ownership of the process-global Java event/action session.
//!
//! A dropped lease quarantines the bridge until process restart: the Java world and action
//! queue do not yet have a proven, complete shutdown protocol. This is deliberately more
//! restrictive than necessary and must not be reset while a JVM may retain world state.

use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering};
const AVAILABLE: u8 = 0;
const ACTIVE: u8 = 1;
const QUARANTINED: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(AVAILABLE);

#[must_use = "the lease must stay alive while the Java world is active"]
pub struct BridgeLease {
    // A session belongs to the thread that acquired it. Prevent accidental movement or
    // sharing with another thread at compile time; this alone cannot enforce participation
    // by other process-global JVM entrypoints.
    _thread_bound: PhantomData<Rc<()>>,
}

impl BridgeLease {
    /// Acquire only on the authoritative server thread. Every path that uses the JVM's
    /// process-global event/action queue must participate; otherwise this is insufficient.
    pub fn acquire() -> Result<Self, &'static str> {
        match STATE.compare_exchange(AVAILABLE, ACTIVE, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => Ok(Self { _thread_bound: PhantomData }),
            Err(ACTIVE) => Err("another Java bridge session is active"),
            Err(_) => Err("Java bridge session requires an app restart"),
        }
    }
}

impl Drop for BridgeLease {
    fn drop(&mut self) { STATE.store(QUARANTINED, Ordering::Release); }
}
