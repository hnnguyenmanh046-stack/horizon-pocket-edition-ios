// game-module-cfg: feature = "java-world-view-wip"
//! Ordered, partial Java message application; only the separately gated live hook calls this.
//! All other action types are returned untouched; this is not a complete action handler.

use super::Game;
use horizon_client::text::Text;
use horizon_jvm::events::Action;
use serde_json::Value;

/// The reason a batch stopped before all its actions were processed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MessageStop {
    Unsupported,
    TargetUnavailable,
    /// A send returned false after being attempted: the caller must not blindly replay it.
    DeliveryUncertain,
    WorldUnavailable,
    InvalidWorldAction,
    InvalidPlayerAction,
    HudUnavailable,
    InvalidHudFrame,
    WorldMutationUncertain,
}

/// Ownership of every unprocessed action is returned to the server tick owner. An uncertain
/// action is kept separately so it cannot accidentally be retried as if delivery were known.
#[must_use]
pub(super) struct MessageBatch {
    pub completed: usize,
    pub stopped: Option<MessageStop>,
    pub uncertain: Option<Action>,
    pub remaining: Vec<Action>,
}

fn java_text(json: &str) -> Text {
    match serde_json::from_str::<Value>(json) {
        Ok(value) if value.is_object() || value.is_array() || value.is_string() => {
            horizon_client::packs::component(&value).with_component(value)
        }
        _ => Text::literal(json),
    }
}


/// Java messages the client recognizes but cannot put on screen yet. Naming them in one place is
/// what keeps a mod that sends one per tick (a player-list name, an REI overlay frame, a modded
/// mob spawn) from ending the bridge: the router used to answer these with `Unsupported`, and the
/// tick driver treats a refusal that is not `WorldUnavailable` as unretryable, so a single message
/// of any of these kinds blocked every later action - chat, HUD, world updates - until the world
/// was reloaded.
///
/// Every kind here is display-side: none of them mutates the world or a player, which is why
/// consuming one and counting it is honest work rather than a guess. A world mutation must never
/// be listed here; it has to be applied or the batch has to stop.
pub(super) fn java_unrendered_kind(action: &horizon_jvm::events::Action) -> Option<&'static str> {
    use horizon_jvm::events::Action;
    Some(match action {
        Action::ItemsChanged { .. } => "item model reload",
        Action::HurtMob { .. } => "mob hurt feedback",
        Action::SpawnEntity { .. } => "modded entity",
        Action::OpenMenu { .. } => "modded menu",
        Action::MenuContent { .. } => "modded menu contents",
        Action::DropItem { .. } => "dropped item",
        _ => return None,
    })
}

static UNRENDERED: [std::sync::atomic::AtomicU64; 6] = [
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),

];

const UNRENDERED_KINDS: [&str; 6] = [
    "item model reload",
    "mob hurt feedback",
    "modded entity",
    "modded menu",
    "modded menu contents",
    "dropped item",
];

fn unrendered_slot(kind: &str) -> Option<usize> {
    UNRENDERED_KINDS.iter().position(|name| *name == kind)
}

/// Three of these are not display gaps. They ask the client to change the world - to spawn a mob a
/// mod put down, to hurt one of Horizon's own, to make an item that a mod dropped - and this client
/// does none of that yet, so the effect is lost, not merely unseen. Naming them apart is what keeps
/// a log line from reading like a missing texture when it is a missing rule.
const UNRENDERED_MUTATIONS: [&str; 3] = ["modded entity", "mob hurt feedback", "dropped item"];

/// Count one message the client could not render. The first of each kind is a warning, the rest
/// only a count: a mod that sends an overlay frame every tick must not fill the log with it.
pub(super) fn java_note_unrendered(action: &horizon_jvm::events::Action) -> bool {
    let Some(kind) = java_unrendered_kind(action) else { return false };
    let Some(slot) = unrendered_slot(kind) else { return false };
    let seen = UNRENDERED[slot].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if seen == 0 {
        if UNRENDERED_MUTATIONS.contains(&kind) {
            log::warn!("Horizon's Java bridge: {kind} asks for a world change this client does not make; the message was consumed so the bridge keeps running, and the change was lost");
        } else {
            log::warn!("Horizon's Java bridge: {kind} is not drawn by this client yet; the message was consumed so the bridge keeps running");
        }
    }
    true
}

/// How many of one kind the client has swallowed. Diagnostics and tests read this; the count is
/// what tells the player's log that a feature is missing rather than broken silently.
pub(super) fn java_unrendered_count(kind: &str) -> u64 {
    unrendered_slot(kind).map_or(0, |slot| UNRENDERED[slot].load(std::sync::atomic::Ordering::Relaxed))
}

impl Game<'_> {
    /// Resolve only a placed network player in the authoritative hub; never a fake player.
    fn java_message_player(&self, uuid: &str) -> Option<mod_api::PlayerRef> {
        let host = self.lan.as_ref()?;
        let id = host.hub.guests.iter().find(|g| {
            g.placed && g.participates_online()
                && horizon_protocol::crypto::uuid_string(g.uuid) == uuid
        })?.uuid;
        self.player(id)
    }

    /// Apply a prefix of messages in original order on the authoritative server thread.
    /// Stop before the first unsupported action, missing player, or uncertain delivery. The
    /// caller owns the result and must not advance Java past a pending or uncertain action.
    pub(super) fn java_apply_message_actions(&mut self, actions: Vec<Action>) -> MessageBatch {
        let mut completed = 0;
        let mut iter = actions.into_iter();
        while let Some(action) = iter.next() {
            let result = if !self.is_logical_server() {
                Err(MessageStop::TargetUnavailable)
            } else if self.lan.is_none() {
                // World operations do not inherently require a network-player hub.
                // Preserve the previous refusal for player, broadcast and HUD actions:
                // without a hub their delivery cannot be established safely.
                match self.java_apply_world_action(&action) {
                    super::java_action_world::WorldActionResult::NotWorld => Err(MessageStop::TargetUnavailable),
                    super::java_action_world::WorldActionResult::Applied => Ok(()),
                    super::java_action_world::WorldActionResult::Unavailable => Err(MessageStop::WorldUnavailable),
                    super::java_action_world::WorldActionResult::Invalid => Err(MessageStop::InvalidWorldAction),
                    super::java_action_world::WorldActionResult::Uncertain => Err(MessageStop::WorldMutationUncertain),
                }
            } else {
                match &action {
                    Action::Broadcast { text } => {
                        // Use native's existing broadcast path, retaining native mod hooks.
                        self.native_broadcast(java_text(text));
                        Ok(())
                    }
                    Action::Food { uuid, food, saturation } => {
                        if !saturation.is_finite() {
                            Err(MessageStop::InvalidPlayerAction)
                        } else if let Some(player) = self.java_message_player(uuid) {
                            // Both values are written in one native player swap. A failed
                            // host operation may have side effects; never retry it blindly.
                            if self.java_set_player_food(player, *food, *saturation) {
                                Ok(())
                            } else {
                                Err(MessageStop::WorldMutationUncertain)
                            }
                        } else {
                            Err(MessageStop::TargetUnavailable)
                        }
                    }
                    Action::Teleport { uuid, dimension, position, yaw, pitch } => {
                        let bounded = position[0] >= -30_000_000.0 && position[0] < 30_000_000.0
                            && position[2] >= -30_000_000.0 && position[2] < 30_000_000.0
                            && position[1] >= -20_000_000.0 && position[1] < 20_000_000.0;
                        if !bounded || !yaw.is_finite() || !pitch.is_finite() {
                            Err(MessageStop::InvalidPlayerAction)
                        } else if let Some(player) = self.java_message_player(uuid) {
                            // This first implementation cannot safely model an asynchronous
                            // cross-dimension transfer. Only use the currently mounted level,
                            // and only when the target player is already in that level.
                            let here = self.lan.as_ref().is_some_and(|host| host.hub.guests.iter().any(|g| {
                                g.placed && g.participates_online() && g.dimension == *dimension
                                    && horizon_protocol::crypto::uuid_string(g.uuid) == *uuid
                            }));
                            if dimension.as_str() != self.dim.id() || !here {
                                Err(MessageStop::Unsupported)
                            } else if self.java_teleport_player(player, dimension, *position, *yaw, *pitch) {
                                Ok(())
                            } else {
                                Err(MessageStop::WorldMutationUncertain)
                            }
                        } else {
                            Err(MessageStop::TargetUnavailable)
                        }
                    }
                    Action::SetSlot { uuid, slot, item } => {
                        // The mirror currently snapshots only vanilla slots 0..40.
                        if *slot >= horizon_jvm::events::INVENTORY_SLOTS {
                            Err(MessageStop::InvalidPlayerAction)
                        } else if let Some(player) = self.java_message_player(uuid) {
                            let parsed = match item {
                                None => Some(None),
                                Some(snbt) => self.item_from_snbt(snbt).map(Some),
                            };
                            match parsed {
                                None => Err(MessageStop::InvalidPlayerAction),
                                Some(stack) => {
                                    // A failed host write may already have had side effects.
                                    if self.player_set_inventory_slot(player, *slot as u32, stack).is_ok() {
                                        Ok(())
                                    } else {
                                        Err(MessageStop::WorldMutationUncertain)
                                    }
                                }
                            }
                        } else {
                            Err(MessageStop::TargetUnavailable)
                        }
                    }
                    Action::Packet { .. } => match self.java_queue_local_sound(&action) {
                        super::java_hud_wip::HudSendResult::NotHud => Err(MessageStop::Unsupported),
                        super::java_hud_wip::HudSendResult::Queued => Ok(()),
                        super::java_hud_wip::HudSendResult::Unavailable => Err(MessageStop::TargetUnavailable),
                        super::java_hud_wip::HudSendResult::Invalid => Err(MessageStop::InvalidPlayerAction),
                        super::java_hud_wip::HudSendResult::Uncertain => Err(MessageStop::DeliveryUncertain),
                    },
                    Action::Tell { uuid, text } | Action::Overlay { uuid, text } => {
                        match self.java_message_player(uuid) {
                            None => Err(MessageStop::TargetUnavailable),
                            Some(player) => {
                                let line = java_text(text);
                                let sent = match &action {
                                    Action::Tell { .. } => self.player_tell(player, line),
                                    Action::Overlay { .. } => self.player_action_bar(player, line),
                                    _ => unreachable!(),
                                };
                                if sent { Ok(()) } else { Err(MessageStop::DeliveryUncertain) }
                            }
                        }
                    }
                    Action::ScreenFrame { .. } | Action::ClientScreen { .. } => {
                        match self.java_queue_local_screen(&action) {
                            super::java_hud_wip::HudSendResult::NotHud => Err(MessageStop::Unsupported),
                            super::java_hud_wip::HudSendResult::Queued => Ok(()),
                            super::java_hud_wip::HudSendResult::Unavailable => Err(MessageStop::HudUnavailable),
                            super::java_hud_wip::HudSendResult::Invalid => Err(MessageStop::InvalidHudFrame),
                            super::java_hud_wip::HudSendResult::Uncertain => Err(MessageStop::DeliveryUncertain),
                        }
                    }
                    // A mod's overlay and the hand Java is holding both have a renderer now, so
                    // they are applied here rather than counted as unrendered.
                    Action::OverlayFrame { .. } => match self.java_queue_local_screen(&action) {
                        super::java_hud_wip::HudSendResult::NotHud => Err(MessageStop::Unsupported),
                        super::java_hud_wip::HudSendResult::Queued => Ok(()),
                        super::java_hud_wip::HudSendResult::Unavailable => Err(MessageStop::HudUnavailable),
                        super::java_hud_wip::HudSendResult::Invalid => Err(MessageStop::InvalidHudFrame),
                        super::java_hud_wip::HudSendResult::Uncertain => Err(MessageStop::DeliveryUncertain),
                    },
                    Action::HandPose { json, .. } => {
                        // The owner check lives inside the accept: a hand for another player must
                        // not drive this window's first-person view. A hand the client cannot read
                        // is not a reason to stop the bridge - the renderer keeps drawing its own.
                        if self.accept_java_hand_pose(json).is_err() {
                            log::warn!("Java hand pose refused (malformed or for another player)");
                        }
                        Ok(())
                    }
                    Action::MeshFrame { uuid, json } => {
                        // Display-side like the hand, with the same rule: a mesh this client
                        // cannot read means only "no mod mesh", never a stopped bridge. The
                        // accept owner-checks, bounds every number and fences to the epoch.
                        if self.accept_java_mesh_frame(uuid, json).is_err() {
                            log::warn!("Java mesh frame refused (malformed, out of bounds or for another player)");
                        }
                        Ok(())
                    }
                    // Four kinds the client can put on screen now: a mod's player-list name, the
                    // abilities it left the player in, a hurt of the local player, and the chunks a
                    // loader keeps alive. They ride the screen's own forwarding path, and a record
                    // that cannot be forwarded is dropped with a note rather than stopping the batch
                    // - none of them changes the world, so losing one is never worth freezing chat,
                    // the HUD and the world updates behind it.
                    Action::HurtPlayer { .. } | Action::Abilities { .. } | Action::TabName { .. }
                    | Action::ChunkTickets { .. } => {
                        match self.java_queue_local_screen(&action) {
                            super::java_hud_wip::HudSendResult::Queued => Ok(()),
                            other => {
                                log::debug!("Java mod feedback was not forwarded: {other:?}");
                                Ok(())
                            }
                        }
                    }
                    // A display-side message the client has no renderer for yet is counted, not
                    // refused: refusing it stops the tick driver for the rest of the world.
                    action if java_note_unrendered(action) => Ok(()),
                    _ => match self.java_apply_world_action(&action) {
                        super::java_action_world::WorldActionResult::NotWorld => match self.java_queue_local_hud(&action) {
                            super::java_hud_wip::HudSendResult::NotHud => Err(MessageStop::Unsupported),
                            super::java_hud_wip::HudSendResult::Queued => Ok(()),
                            super::java_hud_wip::HudSendResult::Unavailable => Err(MessageStop::HudUnavailable),
                            super::java_hud_wip::HudSendResult::Invalid => Err(MessageStop::InvalidHudFrame),
                            super::java_hud_wip::HudSendResult::Uncertain => Err(MessageStop::DeliveryUncertain),
                        },
                        super::java_action_world::WorldActionResult::Applied => Ok(()),
                        super::java_action_world::WorldActionResult::Unavailable => Err(MessageStop::WorldUnavailable),
                        super::java_action_world::WorldActionResult::Invalid => Err(MessageStop::InvalidWorldAction),
                        super::java_action_world::WorldActionResult::Uncertain => Err(MessageStop::WorldMutationUncertain),
                    },
                }
            };
            match result {
                Ok(()) => completed += 1,
                Err(reason) => {
                    let (uncertain, remaining) = if matches!(reason, MessageStop::DeliveryUncertain | MessageStop::WorldMutationUncertain) {
                        (Some(action), iter.collect())
                    } else {
                        (None, std::iter::once(action).chain(iter).collect())
                    };
                    return MessageBatch { completed, stopped: Some(reason), uncertain, remaining };
                }
            }
        }
        MessageBatch { completed, stopped: None, uncertain: None, remaining: Vec::new() }
    }
}

impl Game<'_> {
    /// Combine the world/player snapshot and the currently implemented action prefix.
    /// The gated live driver retains a stopped batch and refuses to advance; resolving
    /// unsupported or uncertain actions still requires additional implementation.
    #[must_use]
    pub(super) fn java_tick_and_apply_messages(
        &mut self,
        adapter: &mut horizon_jvm::events::server_adapter::ServerAdapter,
        events: &[horizon_jvm::events::Event],
    ) -> Result<Option<MessageBatch>, String> {
        use horizon_jvm::events::server_adapter::TickOutcome;
        match self.java_server_tick_snapshot(adapter, events)? {
            TickOutcome::Disabled => Ok(None),
            TickOutcome::Delivered(actions) => Ok(Some(self.java_apply_message_actions(actions))),
        }
    }
}

impl Game<'_> {
    /// Feed captured events into one Java tick, then handle the supported action prefix.
    /// The gated live driver retains stopped batches; other JNI entrypoints must still
    /// participate in process-global queue ownership before production use.
    #[must_use]
    pub(super) fn java_tick_captured(
        &mut self,
        adapter: &mut horizon_jvm::events::server_adapter::ServerAdapter,
    ) -> Result<Option<MessageBatch>, String> {
        use horizon_jvm::events::server_adapter::TickOutcome;
        let events = self.java_event_capture.begin_dispatch().map_err(str::to_owned)?.to_vec();
        match self.java_server_tick_snapshot(adapter, &events) {
            Ok(TickOutcome::Disabled) => {
                self.java_event_capture.cancel_disabled().map_err(str::to_owned)?;
                Ok(None)
            }
            Ok(TickOutcome::Delivered(actions)) => {
                self.java_event_capture.commit_all().map_err(str::to_owned)?;
                Ok(Some(self.java_apply_message_actions(actions)))
            }
            Err(error) => {
                // Dispatch may have had side effects; never retry the captured history.
                self.java_event_capture.invalidate();
                Err(error)
            }
        }
    }
}
