//! Experimental server-side tick coordinator; it is not yet wired into the game.
//!
//! Own one adapter per authoritative server instance and use it only on that server's
//! thread. The host must serialize access to the process-global JVM/action queue, deliver
//! returned actions on that thread, and retire the adapter when its world closes. This does
//! not supply world block access, client HUD, input, or graphics.

use super::{Action, Event, Player, presence};
use std::path::{Path, PathBuf};
use std::thread::ThreadId;

/// The outcome of one attempted bridge tick. Actions have not been applied to the game.
#[derive(Debug)]
#[must_use = "Java actions must be applied or retained by the owning server"]
pub enum TickOutcome {
    Disabled,
    Delivered(Vec<Action>),
}

/// One authoritative world's player-presence history. Construct it on the authoritative
/// server thread; every tick checks that thread even if the enclosing Game moves elsewhere.
pub struct ServerAdapter {
    world: PathBuf,
    dedicated: bool,
    previous: Vec<String>,
    last_tick: Option<i64>,
    failed: bool,
    owner_thread: ThreadId,
}

impl ServerAdapter {
    pub fn new(world: impl Into<PathBuf>, dedicated: bool) -> Result<Self, &'static str> {
        let world = world.into();
        if world.as_os_str().is_empty() {
            return Err("empty world path");
        }
        Ok(Self { world, dedicated, previous: Vec::new(), last_tick: None,
            failed: false, owner_thread: std::thread::current().id() })
    }

    /// Deliver one complete player snapshot and the host's non-presence events to Java.
    /// The host must retain its own events until `Delivered` is returned. After a JNI error
    /// dispatch may have partially executed, so this adapter fails closed rather than replaying
    /// potentially duplicated events. It must not silently be restarted in the same world.
    /// The supplied world view is available to JNI only during this call, on this thread.
    /// `game_time` and `seed` must be the authoritative server values for the same world.
    pub fn tick(
        &mut self,
        tick: i64,
        game_time: i64,
        seed: i64,
        blocks: &dyn crate::world::Blocks,
        players: &[Player],
        events: &[Event],
    ) -> Result<TickOutcome, String> {
        if std::thread::current().id() != self.owner_thread {
            return Err("Java server adapter used on a different thread".into());
        }
        self.tick_with(tick, players, events, super::enabled(), |tick, dedicated, world, players, events| {
            crate::world::with_blocks(blocks, || {
                super::game_time(game_time, seed)?;
                super::server_tick(tick, dedicated, world, players, events)?;
                super::take_actions_checked().map_err(str::to_owned)
            })
        })
    }

    fn tick_with(
        &mut self, tick: i64, players: &[Player], events: &[Event], enabled: bool,
        dispatch: impl FnOnce(i64, bool, &Path, &[Player], &[Event]) -> Result<Vec<Action>, String>,
    ) -> Result<TickOutcome, String> {
        if std::thread::current().id() != self.owner_thread {
            return Err("Java server adapter used on a different thread".into());
        }
        if self.failed { return Err("Java bridge dispatch failed earlier; do not replay this world".into()); }
        if !enabled { return Ok(TickOutcome::Disabled); }
        if self.last_tick.is_some_and(|last| tick <= last) {
            return Err("Java server tick must strictly increase".into());
        }
        // The caller owns join/leave detection via these snapshots, not in its event list.
        if events.iter().any(|e| matches!(e, Event::Joined { .. } | Event::Left { .. })) {
            return Err("presence events must not be supplied twice".into());
        }
        let ids: Vec<String> = players.iter().map(|p| p.uuid.clone()).collect();
        let changes = presence::changes(&self.previous, &ids).map_err(str::to_owned)?;
        // The Java platform currently has no placement dispatch (event kind 4).
        // Reject rather than consume a placement that its switch would silently ignore.
        if events.iter().any(|e| matches!(e, Event::Block { placed: true, .. })) {
            return Err("Java placement events are not implemented by the platform".into());
        }
        // Java skips events for players it has never mirrored. A player who connected and
        // disconnected between snapshots has no usable mirror; fail rather than silently
        // drop that player's captured chat, break, death, or respawn.
        let known: std::collections::HashSet<&str> = self.previous.iter().chain(&ids)
            .map(String::as_str).collect();
        let current: std::collections::HashMap<&str, &Player> = players.iter()
            .map(|p| (p.uuid.as_str(), p)).collect();
        let mut lifecycle = std::collections::HashSet::new();
        for event in events {
            let uuid = match event {
                Event::Chat { uuid, .. } | Event::Block { uuid, .. }
                | Event::Died { uuid, .. } | Event::Respawned { uuid }
                | Event::Joined { uuid } | Event::Left { uuid } => uuid,
            };
            if !known.contains(uuid.as_str()) {
                return Err("captured event references player absent from both snapshots".into());
            }
            if matches!(event, Event::Died { .. } | Event::Respawned { .. }) {
                // The Java mirror is updated once from the final snapshot before events.
                // It cannot represent multiple life transitions in one tick, or the state
                // of a player who left before the snapshot. Reject rather than invent state.
                if !lifecycle.insert(uuid.as_str()) {
                    return Err("multiple player life transitions in one Java tick".into());
                }
                let Some(player) = current.get(uuid.as_str()) else {
                    return Err("player life transition without current snapshot".into());
                };
                if !player.health.is_finite()
                    || (matches!(event, Event::Died { .. }) && player.health > 0.0)
                    || (matches!(event, Event::Respawned { .. }) && player.health <= 0.0)
                {
                    return Err("player life transition contradicts current snapshot".into());
                }
            }
        }
        // Snapshot-derived presence has no exact timestamp. Put joins before captured events
        // and leaves after them so a player's last captured event does not run after their
        // disconnect callback, and the first event does not precede their join callback.
        // This cannot reconstruct joins and leaves both occurring between two snapshots.
        let mut combined = Vec::with_capacity(changes.len().saturating_add(events.len()));
        combined.extend(changes.iter().filter(|e| matches!(e, Event::Joined { .. })).cloned());
        combined.extend_from_slice(events);
        combined.extend(changes.into_iter().filter(|e| matches!(e, Event::Left { .. })));
        // Mark before entering JNI: even a caught Rust panic may occur after Java mutated state.
        self.failed = true;
        match dispatch(tick, self.dedicated, &self.world, players, &combined) {
            Ok(actions) => {
                self.failed = false;
                self.previous = ids;
                self.last_tick = Some(tick);
                Ok(TickOutcome::Delivered(actions))
            }
            Err(error) => {
                self.failed = true;
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player(uuid: &str) -> Player {
        Player { uuid: uuid.into(), name: uuid.into(), position: [0.0; 3], yaw: 0.0, pitch: 0.0,
            dimension: "minecraft:overworld".into(), game_mode: 0, health: 20.0, food: 20,
            saturation: 5.0, exhaustion: 0.0, permission: 0, sneaking: false, selected: 0,
            input: 0, inventory: None }
    }
    #[test]
    fn disabled_does_not_advance_presence() {
        let mut a = ServerAdapter::new("/world", false).unwrap();
        let p = [player("alice")];
        assert!(matches!(a.tick_with(1, &p, &[], false, |_, _, _, _, _| panic!("disabled")), Ok(TickOutcome::Disabled)));
        let _ = a.tick_with(2, &p, &[], true, |_, _, _, _, events| {
            assert_eq!(events, &[Event::Joined { uuid: "alice".into() }]);
            Ok(vec![])
        }).unwrap();
    }
    #[test]
    fn failure_poisoning_prevents_ambiguous_replay() {
        let mut a = ServerAdapter::new("/world", false).unwrap();
        let p = [player("alice")];
        assert!(a.tick_with(1, &p, &[], true, |_, _, _, _, _| Err("jni".into())).is_err());
        assert!(a.tick_with(2, &p, &[], true, |_, _, _, _, _| panic!("must not replay")).is_err());
    }
    #[test]
    fn panic_during_dispatch_fails_closed_without_replay() {
        let mut adapter = ServerAdapter::new("/world", false).unwrap();
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = adapter.tick_with(1, &[], &[], true, |_, _, _, _, _| panic!("partial dispatch"));
        }));
        assert!(failed.is_err());
        assert!(adapter.tick_with(2, &[], &[], true, |_, _, _, _, _| panic!("must not replay")).is_err());
    }
    #[test]
    fn foreign_thread_is_refused_before_dispatch_and_owner_can_resume() {
        let mut adapter = ServerAdapter::new("/world", false).unwrap();
        let (returned, failed) = std::thread::spawn(move || {
            let failed = adapter.tick_with(1, &[], &[], true, |_, _, _, _, _| panic!("wrong thread"));
            (adapter, failed.is_err())
        }).join().unwrap();
        assert!(failed);
        let mut adapter = returned;
        assert!(adapter.tick_with(1, &[], &[], true, |_, _, _, _, _| Ok(vec![])).is_ok());
    }
    #[test]
    fn life_events_require_consistent_single_current_snapshot() {
        let mut a = ServerAdapter::new("/world", false).unwrap();
        let mut alice = player("alice");
        let died = Event::Died { uuid: "alice".into(), cause: "minecraft:fall".into() };
        let respawn = Event::Respawned { uuid: "alice".into() };
        let no_dispatch = |_, _, _: &Path, _: &[Player], _: &[Event]| -> Result<Vec<Action>, String> {
            panic!("inconsistent lifecycle must not dispatch")
        };
        assert!(a.tick_with(1, &[alice.clone()], &[died.clone()], true, no_dispatch).is_err());
        alice.health = 0.0;
        assert!(a.tick_with(1, &[alice.clone()], &[respawn.clone()], true, no_dispatch).is_err());
        assert!(a.tick_with(1, &[alice.clone()], &[died.clone(), respawn], true, no_dispatch).is_err());
        alice.health = f32::NAN;
        assert!(a.tick_with(1, &[alice.clone()], &[died.clone()], true, no_dispatch).is_err());
        alice.health = 0.0;
        assert!(a.tick_with(1, &[alice], &[died.clone()], true, |_, _, _, _, _| Ok(vec![])).is_ok());
        assert!(a.tick_with(2, &[], &[died], true, no_dispatch).is_err());
    }
    #[test]
    fn respawn_with_live_snapshot_dispatches() {
        let mut a = ServerAdapter::new("/world", false).unwrap();
        let event = Event::Respawned { uuid: "alice".into() };
        assert!(a.tick_with(1, &[player("alice")], &[event], true, |_, _, _, _, _| Ok(vec![])).is_ok());
    }
    #[test]
    fn placement_is_refused_before_jni_until_platform_support_exists() {
        let mut a = ServerAdapter::new("/world", false).unwrap();
        let event = Event::Block { uuid: "alice".into(), position: [0, 64, 0],
            state: "minecraft:stone".into(), placed: true };
        let result = a.tick_with(1, &[player("alice")], &[event], true,
            |_, _, _, _, _| panic!("unsupported placement must not dispatch"));
        assert!(result.is_err());
    }
    #[test]
    fn event_for_unseen_player_is_refused_before_jni() {
        let mut a = ServerAdapter::new("/world", false).unwrap();
        let event = Event::Chat { uuid: "transient".into(), text: "hello".into() };
        let result = a.tick_with(1, &[], &[event], true, |_, _, _, _, _| panic!("must not dispatch"));
        assert!(result.is_err());
        // The adapter itself has not entered JNI and can still be explicitly retired or
        // supplied a corrected history; the driver remains responsible for fail-closed policy.
    }
    #[test]
    fn new_player_joins_before_first_captured_event() {
        let mut a = ServerAdapter::new("/world", false).unwrap();
        let players = [player("alice")];
        let chat = Event::Chat { uuid: "alice".into(), text: "hello".into() };
        let _ = a.tick_with(1, &players, &[chat.clone()], true, |_, _, _, _, events| {
            assert_eq!(events, &[Event::Joined { uuid: "alice".into() }, chat]);
            Ok(vec![])
        }).unwrap();
    }
    #[test]
    fn snapshot_delta_and_external_event_are_forwarded_once() {
        let mut a = ServerAdapter::new("/world", true).unwrap();
        let p = [player("alice")];
        let _ = a.tick_with(1, &p, &[], true, |_, _, _, _, _| Ok(vec![])).unwrap();
        let chat = Event::Chat { uuid: "alice".into(), text: "hi".into() };
        let _ = a.tick_with(2, &[], &[chat.clone()], true, |tick, dedicated, path, _, events| {
            assert_eq!(tick, 2); assert!(dedicated); assert_eq!(path, Path::new("/world"));
            assert_eq!(events, &[chat, Event::Left { uuid: "alice".into() }]);
            Ok(vec![])
        }).unwrap();
    }
}
