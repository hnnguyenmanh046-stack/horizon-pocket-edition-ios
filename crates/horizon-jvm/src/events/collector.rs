//! Bounded, per-world event collection. Presence is derived separately from player snapshots.
//! Overflow or recording during dispatch marks history incomplete and prevents another tick.

use super::Event;
const MAX_EVENTS: usize = 4096;
const MAX_BYTES: usize = 1024 * 1024;

#[derive(Default)]
pub struct Collector {
    events: Vec<Event>,
    bytes: usize,
    incomplete: bool,
    dispatching: bool,
}

fn event_bytes(event: &Event) -> Option<usize> {
    let lengths = match event {
        Event::Joined { .. } | Event::Left { .. } => return None,
        Event::Chat { uuid, text } => uuid.len().checked_add(text.len()),
        Event::Block { uuid, state, .. } => uuid.len().checked_add(state.len()),
        Event::Died { uuid, cause } => uuid.len().checked_add(cause.len()),
        Event::Respawned { uuid } => Some(uuid.len()),
    }?;
    lengths.checked_add(64)
}

impl Collector {
    /// Returns false if the event history can no longer be safely dispatched.
    pub fn record(&mut self, event: Event) -> bool {
        if self.incomplete { return false; }
        // A reentrant capture must never be accidentally removed by the current commit.
        if self.dispatching { self.incomplete = true; return false; }
        let Some(bytes) = event_bytes(&event) else { self.incomplete = true; return false; };
        let Some(total) = self.bytes.checked_add(bytes) else { self.incomplete = true; return false; };
        if self.events.len() >= MAX_EVENTS || total > MAX_BYTES { self.incomplete = true; return false; }
        self.events.push(event);
        self.bytes = total;
        true
    }
    /// Mark capture incomplete when a game event cannot be represented safely.
    pub fn invalidate(&mut self) { self.incomplete = true; }
    /// Borrow without removing. A failed or ambiguous Java dispatch must not be retried blindly.
    pub fn pending(&self) -> Result<&[Event], &'static str> {
        if self.incomplete { Err("Java event history incomplete") } else { Ok(&self.events) }
    }
    /// Reserve the current history before entering Java. Any reentrant record fails closed.
    pub fn begin_dispatch(&mut self) -> Result<&[Event], &'static str> {
        if self.incomplete { return Err("Java event history incomplete"); }
        if self.dispatching {
            self.incomplete = true;
            return Err("Java event dispatch already active");
        }
        self.dispatching = true;
        Ok(&self.events)
    }
    /// Complete a successful Java tick; never call when dispatch may have failed.
    pub fn commit_all(&mut self) -> Result<(), &'static str> {
        if self.incomplete { return Err("Java event history incomplete"); }
        if !self.dispatching { return Err("no Java event dispatch active"); }
        self.events.clear(); self.bytes = 0; self.dispatching = false; Ok(())
    }
    /// Undo a reservation only when Java was disabled and no dispatch occurred.
    pub fn cancel_disabled(&mut self) -> Result<(), &'static str> {
        if self.incomplete { return Err("Java event history incomplete"); }
        if !self.dispatching { return Err("no Java event dispatch active"); }
        self.dispatching = false; Ok(())
    }
    /// Discard a retired world's events. Never use to resume the same world after overflow.
    pub fn retire_world(&mut self) {
        self.events.clear(); self.bytes = 0; self.incomplete = false; self.dispatching = false;
    }
}
