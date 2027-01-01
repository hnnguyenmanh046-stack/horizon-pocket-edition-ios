// game-module-cfg: feature = "java-world-view-wip"
//! Per-server coordinator for Java ticks; live hook is separately feature-gated and unverified.
//! It retains a stopped action batch and never advances Java past it.

use super::{Game, java_action_messages::{MessageBatch, MessageStop}};
use horizon_jvm::events::{server_adapter::ServerAdapter, session_lease::BridgeLease};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DriveOutcome {
    Disabled,
    Completed { actions: usize },
    /// A pre-mutation refusal may be safely retried; no further Java tick ran.
    Waiting,
    Blocked,
}

/// Construct on the authoritative server thread with the process-global session lease.
/// Other JNI event/action entrypoints must also honor the lease. World shutdown is not yet
/// implemented: the separate experimental live hook is not suitable for production.
pub(super) struct JavaTickDriver {
    adapter: ServerAdapter,
    // Drop quarantines the global Java session; re-opening needs an app restart.
    _lease: BridgeLease,
    pending: Option<MessageBatch>,
    faulted: bool,
}

impl JavaTickDriver {
    /// Prepare the per-world adapter before claiming the process-global session. Invalid
    /// configuration therefore cannot consume and quarantine an otherwise unused session.
    /// Call on the server thread; this does not start the JVM or install a game-loop hook.
    pub(super) fn open(world: impl Into<std::path::PathBuf>, dedicated: bool) -> Result<Self, &'static str> {
        let adapter = ServerAdapter::new(world, dedicated)?;
        let lease = BridgeLease::acquire()?;
        Ok(Self { adapter, _lease: lease, pending: None, faulted: false })
    }
    #[cfg(test)]
    pub(super) fn new(adapter: ServerAdapter, lease: BridgeLease) -> Self {
        Self { adapter, _lease: lease, pending: None, faulted: false }
    }
    /// A stopped batch belongs to this driver; do not retry an uncertain action blindly.
    pub(super) fn blocked_batch(&self) -> Option<&MessageBatch> { self.pending.as_ref() }

    /// Only pre-side-effect refusals are eligible. Never replay an uncertain or invalid
    /// action; preserve its batch and stop the bridge rather than guessing.
    fn may_retry(batch: &MessageBatch) -> bool {
        // A missing player/HUD owner may reconnect as a different session. Only a world
        // refusal is retried; it is validated again against the same world epoch and dimension.
        batch.uncertain.is_none() && !batch.remaining.is_empty()
            && matches!(batch.stopped, Some(MessageStop::WorldUnavailable))
    }

    fn store_batch(&mut self, batch: MessageBatch) -> DriveOutcome {
        if batch.stopped.is_none() && batch.uncertain.is_none() && batch.remaining.is_empty() {
            return DriveOutcome::Completed { actions: batch.completed };
        }
        let retry = Self::may_retry(&batch);
        self.pending = Some(batch);
        if retry { DriveOutcome::Waiting } else { DriveOutcome::Blocked }
    }

    /// Run on the server thread. If JNI or the host panics after a side effect, keep this
    /// driver faulted even when the caller catches the panic; the world must not be replayed.
    pub(super) fn step(&mut self, game: &mut Game<'_>) -> Result<DriveOutcome, String> {
        if self.faulted { return Err("Java tick driver is faulted; do not replay this world".into()); }
        if let Some(batch) = self.pending.as_ref() {
            if !Self::may_retry(batch) { return Ok(DriveOutcome::Blocked); }
            // The Java tick is NOT invoked again. Only the never-attempted suffix is used.
            self.faulted = true;
            let pending = self.pending.take().expect("pending checked above");
            let mut retried = game.java_apply_message_actions(pending.remaining);
            retried.completed = retried.completed.saturating_add(pending.completed);
            let outcome = self.store_batch(retried);
            self.faulted = false;
            return Ok(outcome);
        }
        self.faulted = true;
        // A queued mod-screen click is Java input: run it before this tick and treat the
        // actions it produced as this step's batch, so Java never sees a click that has no
        // frame behind it and the world is not ticked twice for one step.
        match game.java_screen_dispatch(&self._lease) {
            Ok(Some(actions)) => {
                let outcome = self.store_batch(game.java_apply_message_actions(actions));
                self.faulted = false;
                return Ok(outcome);
            }
            Ok(None) => {}
            Err(error) => return Err(error),
        }
        match game.java_tick_captured(&mut self.adapter) {
            Ok(None) => { self.faulted = false; Ok(DriveOutcome::Disabled) }
            Ok(Some(batch)) => {
                // The mods' captured player poses (their setupAnim patches):
                // landed before the actions, so this tick's frame already
                // wears them. Best-effort: a pose that fails to read leaves
                // the vanilla pose standing.
                if let Ok(poses) = horizon_jvm::events::player_poses() {
                    game.apply_java_player_poses(&poses);
                }
                let outcome = self.store_batch(batch);
                self.faulted = false;
                Ok(outcome)
            }
            Err(error) => Err(error),
        }
    }
}

/// How many players wore a captured pose at the last tick, for the log line
/// below: logged on change only, never per tick.
static POSE_LANDED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

impl Game<'_> {
    /// Lands the Java bridge's captured player poses (`events::player_poses`:
    /// the part transforms the mods' `setupAnim` patches left) on this
    /// window's mirrored players, and clears poses a tick no longer brings —
    /// a stopped capture must not freeze a player in its last pose. Entry ids
    /// carry Java's `0x7ff00000` tag, masked off here as `engine_codes` does.
    fn apply_java_player_poses(
        &mut self,
        poses: &std::collections::HashMap<u32, std::collections::HashMap<String, [f32; 9]>>,
    ) {
        use std::collections::HashSet;
        let wanted: HashSet<u32> = poses.keys().map(|raw| raw & 0x000f_ffff).collect();
        let mut landed = 0usize;
        let mut cleared = 0usize;
        for mob in &mut self.mobs {
            if mob.java_pose.is_some() && !wanted.contains(&mob.id) {
                mob.java_pose = None;
                cleared += 1;
            }
        }
        for (raw, parts) in poses {
            let id = raw & 0x000f_ffff;
            if let Some(mob) = self.mobs.iter_mut().find(|m| m.id == id) {
                mob.java_pose = Some(std::sync::Arc::new(
                    horizon_client::mobs::anim::JavaBodyPose(parts.clone()),
                ));
                landed += 1;
            }
        }
        let previous =
            POSE_LANDED.swap(landed, std::sync::atomic::Ordering::Relaxed);
        if landed != previous || cleared > 0 {
            log::info!(
                "Horizon's Java bridge: player poses from the mods' models on {landed} player(s), cleared on {cleared}"
            );
        }
    }
}
