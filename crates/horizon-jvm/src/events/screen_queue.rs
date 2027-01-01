//! Bounded per-session screen-input queue, intended to be protected by the host's mutex.
//! The Java-owning thread must dispatch in order and complete each item before the next.
//! This module does not itself connect the UI, create a JNI thread or prove session ownership.
use std::collections::VecDeque;
use super::screen_commands::ScreenCommand;

const MAX_QUEUED: usize = 128;
const MAX_COMMAND_BYTES: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct ScreenInput {
    pub player: String,
    pub json: String,
}

pub struct ScreenQueue {
    epoch: u64,
    owner: String,
    pending: VecDeque<ScreenInput>,
    in_flight: Option<ScreenInput>,
    stopped: bool,
}

impl ScreenQueue {
    /// Construct with a nonzero world epoch and an already authenticated player UUID.
    pub fn new(epoch: u64, owner: &str) -> Result<Self, &'static str> {
        if epoch == 0 || !super::screen_commands::valid_uuid(owner) { return Err("invalid screen session"); }
        Ok(Self { epoch, owner: owner.to_owned(), pending: VecDeque::new(), in_flight: None, stopped: false })
    }

    /// Reject bad sessions or full queues before changing the queue. The caller must not
    /// drop a refused press/release and then continue as if it had been sent.
    pub fn enqueue(&mut self, epoch: u64, player: &str, command: &ScreenCommand<'_>) -> Result<(), &'static str> {
        if self.stopped { return Err("screen session stopped"); }
        if epoch != self.epoch || player != self.owner { return Err("wrong screen session or player"); }
        let json = command.to_json()?;
        if json.len() > MAX_COMMAND_BYTES { return Err("screen command too large"); }
        if self.pending.len() + usize::from(self.in_flight.is_some()) >= MAX_QUEUED {
            return Err("screen input queue full");
        }
        self.pending.push_back(ScreenInput { player: player.to_owned(), json });
        Ok(())
    }

    /// Reserve one item; never reserve the next item while an outcome is unknown.
    pub fn begin(&mut self) -> Result<Option<&ScreenInput>, &'static str> {
        if self.stopped { return Err("screen session stopped"); }
        if self.in_flight.is_some() { return Err("screen input already in flight"); }
        self.in_flight = self.pending.pop_front();
        Ok(self.in_flight.as_ref())
    }

    /// Call only after JNI returns successfully and all resulting actions are retained.
    pub fn commit(&mut self) -> Result<(), &'static str> {
        if self.stopped || self.in_flight.is_none() { return Err("no committable screen input"); }
        self.in_flight = None;
        Ok(())
    }

    /// Dispatch one input on the owning thread. The callback must not return success
    /// until the JNI call succeeded and every resulting Java action is retained in order.
    /// A panic or error permanently stops this queue; it never replays an uncertain input.
    pub fn dispatch_next(&mut self, dispatch: impl FnOnce(&ScreenInput) -> Result<(), String>) -> Result<bool, String> {
        if self.begin().map_err(str::to_owned)?.is_none() { return Ok(false); }
        self.stopped = true; // remains stopped even if the callback panics
        let result = dispatch(self.in_flight.as_ref().expect("input reserved"));
        match result {
            Ok(()) => { self.stopped = false; self.commit().map_err(str::to_owned)?; Ok(true) }
            Err(error) => Err(error),
        }
    }

    /// After any ambiguous dispatch, do not retry or accept more input in this world.
    pub fn fail(&mut self) { self.stopped = true; }

    /// Commands not yet handed to Java. A stopped queue's contents must still be reported,
    /// so the host can tell whether it is holding input nothing will ever deliver.
    pub fn pending_len(&self) -> usize { self.pending.len() }

    /// Whether this queue refused, or has refused, a dispatch it cannot prove.
    pub fn stopped(&self) -> bool { self.stopped }

    /// Retire the entire session at world close. Reopening requires a new queue and lease.
    pub fn retire(&mut self) {
        self.stopped = true;
        self.pending.clear();
        self.in_flight = None;
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "12345678-1234-1234-1234-123456789abc";
    const OTHER: &str = "12345678-1234-1234-1234-123456789abd";
    #[test] fn validates_session_before_acceptance() {
        assert!(ScreenQueue::new(0, OWNER).is_err()); assert!(ScreenQueue::new(1, "bad").is_err());
        let mut q=ScreenQueue::new(1,OWNER).unwrap();
        assert!(q.enqueue(2,OWNER,&ScreenCommand::Close).is_err());
        assert!(q.enqueue(1,OTHER,&ScreenCommand::Close).is_err());
        assert!(q.begin().unwrap().is_none());
    }
    #[test] fn ordered_input_waits_for_explicit_commit() {
        let mut q=ScreenQueue::new(5,OWNER).unwrap();
        q.enqueue(5,OWNER,&ScreenCommand::Size{width:320,height:240}).unwrap();
        q.enqueue(5,OWNER,&ScreenCommand::Close).unwrap();
        assert!(q.begin().unwrap().unwrap().json.contains("size"));
        assert!(q.begin().is_err());q.commit().unwrap();
        assert!(q.begin().unwrap().unwrap().json.contains("close"));q.commit().unwrap();
        assert!(q.begin().unwrap().is_none());assert!(q.commit().is_err());
    }
    #[test] fn refuses_full_queue_without_losing_previous_items() {
        let mut q=ScreenQueue::new(1,OWNER).unwrap();
        for _ in 0..MAX_QUEUED { q.enqueue(1,OWNER,&ScreenCommand::Close).unwrap(); }
        assert!(q.enqueue(1,OWNER,&ScreenCommand::Close).is_err());
        q.begin().unwrap();assert!(q.enqueue(1,OWNER,&ScreenCommand::Close).is_err());
        q.commit().unwrap();assert!(q.enqueue(1,OWNER,&ScreenCommand::Close).is_ok());
    }
    #[test] fn failure_quarantines_inflight_and_pending() {
        let mut q=ScreenQueue::new(1,OWNER).unwrap();
        q.enqueue(1,OWNER,&ScreenCommand::Close).unwrap();q.begin().unwrap();q.fail();
        assert!(q.commit().is_err());assert!(q.begin().is_err());
        assert!(q.enqueue(1,OWNER,&ScreenCommand::Close).is_err());
    }
    #[test] fn callback_success_commits_once_and_error_never_replays() {
        let mut q=ScreenQueue::new(1,OWNER).unwrap();
        q.enqueue(1,OWNER,&ScreenCommand::Close).unwrap();
        q.enqueue(1,OWNER,&ScreenCommand::Size{width:10,height:20}).unwrap();
        assert_eq!(q.dispatch_next(|item| { assert!(item.json.contains("close")); Ok(()) }).unwrap(), true);
        assert!(q.dispatch_next(|_| Err("ambiguous JNI".into())).is_err());
        assert!(q.dispatch_next(|_| panic!("must never replay")).is_err());
    }
    #[test] fn panic_during_callback_stops_queue() {
        let mut q=ScreenQueue::new(1,OWNER).unwrap();q.enqueue(1,OWNER,&ScreenCommand::Close).unwrap();
        let r=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _=q.dispatch_next(|_| panic!("partial JNI")); }));
        assert!(r.is_err());assert!(q.begin().is_err());assert!(q.enqueue(1,OWNER,&ScreenCommand::Close).is_err());
    }
    #[test] fn retired_session_cannot_be_reused() {
        let mut q=ScreenQueue::new(1,OWNER).unwrap();q.enqueue(1,OWNER,&ScreenCommand::Close).unwrap();q.retire();
        assert!(q.begin().is_err());assert!(q.enqueue(1,OWNER,&ScreenCommand::Close).is_err());
    }
}
