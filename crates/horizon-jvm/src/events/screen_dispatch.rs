//! JNI dispatch for the Java screen protocol, kept apart from the queue's own state so the
//! queue, display and session can be reasoned about (and tested) without a JVM.
//! Both entrypoints require the live opt-in, an idle action queue and the bridge's owning
//! thread; neither proves a screen is on screen. A caller must authenticate the owner, run
//! this on the owning thread under the world's lease, and apply or retain every returned
//! action in order before dispatching the next one.

use super::screen_queue::ScreenQueue;

struct Quarantine(bool);
impl Drop for Quarantine {
    fn drop(&mut self) { if self.0 { super::invalidate_actions(); } }
}
/// Run at most one queued input on the Java-owning thread under the live world lease.
/// The returned actions must be applied or retained by the tick owner *before* the next
/// Java dispatch. This adapter is not connected to the UI or game tick yet; other JNI
/// entrypoints also need to honor the lease before this can be considered production-safe.
#[must_use]
pub fn dispatch_java(
    queue: &mut ScreenQueue,
    _lease: &super::session_lease::BridgeLease,
) -> Result<Option<Vec<super::Action>>, String> {
    if !super::live_enabled() { return Err("Java live bridge is disabled".into()); }
    super::ensure_actions_empty().map_err(str::to_owned)?;
    let mut returned = None;
    let dispatched = queue.dispatch_next(|input| {
        // A Java exception, Rust panic or failed drain can happen after Java changed state.
        let mut guard = Quarantine(true);
        super::screen_input(&input.player, &input.json)?;
        let actions = super::take_actions_checked().map_err(str::to_owned)?;
        returned = Some(actions);
        guard.0 = false;
        Ok(())
    })?;
    if dispatched { Ok(returned) } else { Ok(None) }
}

/// Dispatch at most one queued input of a validated screen session: the session stops and
/// clears its drawn frame if the call cannot be proven, so no later click can land on UI
/// nothing will answer. Same ownership and ordering rules as [`dispatch_java`].
#[must_use]
pub fn dispatch_session_input<F>(
    session: &mut super::screen_session::ScreenSession<F>,
    _lease: &super::session_lease::BridgeLease,
) -> Result<Option<Vec<super::Action>>, String> {
    if !super::live_enabled() { return Err("Java live bridge is disabled".into()); }
    super::ensure_actions_empty().map_err(str::to_owned)?;
    let mut returned = None;
    let dispatched = session.dispatch_next(|input| {
        let mut guard = Quarantine(true);
        super::screen_input(&input.player, &input.json)?;
        let actions = super::take_actions_checked().map_err(str::to_owned)?;
        returned = Some(actions);
        guard.0 = false;
        Ok(())
    })?;
    if dispatched { Ok(returned) } else { Ok(None) }
}
