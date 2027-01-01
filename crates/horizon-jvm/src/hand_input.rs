//! Experimental one-way snapshot of Horizon's first-person hand state.
//! This is NOT a renderer, does not invoke Java, and does not make a mod compatible.
//! Consumers must verify owner/epoch, use a short maximum age, and run JNI under the
//! bridge session lease; the Java-side reader and model output are not implemented yet.
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct HandSample {
    pub left: bool,
    pub using: bool,
    pub item: Option<String>,
    pub swing: f32,
    pub equip: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct HandFrame {
    pub epoch: u64,
    pub player: u128,
    pub partial: f32,
    pub pitch: f32,
    /// Main hand, then off hand. None means excluded before native render hooks;
    /// a present sample does not prove that the hand mesh was eventually drawn.
    pub hands: [Option<HandSample>; 2],
}
impl HandFrame {
    fn valid(&self) -> bool {
        self.epoch != 0 && self.partial.is_finite() && (0.0..=1.0).contains(&self.partial)
            && self.pitch.is_finite() && self.pitch.abs() <= 360.0
            && self.hands.iter().flatten().all(|h| {
                h.swing.is_finite() && h.equip.is_finite()
                    && h.swing.abs() <= 16.0 && h.equip.abs() <= 16.0
                    && h.item.as_ref().is_none_or(|s| !s.is_empty() && s.len() <= 256 && !s.contains('\0'))
            })
    }
}

#[derive(Default)]
struct Mailbox(Option<(Instant, HandFrame)>);
impl Mailbox {
    fn publish(&mut self, frame: HandFrame, now: Instant) -> Result<(), &'static str> {
        if !frame.valid() { self.0 = None; return Err("invalid Java hand snapshot"); }
        self.0 = Some((now, frame)); Ok(())
    }
    fn read(&self, epoch: u64, player: u128, now: Instant, max_age: Duration) -> Option<HandFrame> {
        let (when, frame) = self.0.as_ref()?;
        if epoch == 0 || frame.epoch != epoch || frame.player != player
            || now.checked_duration_since(*when)? > max_age { return None; }
        Some(frame.clone())
    }
    fn clear(&mut self) { self.0 = None; }
    fn clear_epoch(&mut self, epoch: u64) {
        if epoch != 0 && self.0.as_ref().is_some_and(|(_, frame)| frame.epoch == epoch) {
            self.0 = None;
        }
    }
}
static INPUT: OnceLock<Mutex<Mailbox>> = OnceLock::new();
fn mailbox() -> &'static Mutex<Mailbox> { INPUT.get_or_init(|| Mutex::new(Mailbox::default())) }

/// Publish a complete render snapshot. Invalid input clears any previous one.
pub fn publish(frame: HandFrame) -> Result<(), &'static str> {
    mailbox().lock().map_err(|_| "hand input mailbox poisoned")?.publish(frame, Instant::now())
}
/// Read a recent snapshot only for the same authenticated world and local player.
pub fn latest(epoch: u64, player: u128, max_age: Duration) -> Result<Option<HandFrame>, &'static str> {
    Ok(mailbox().lock().map_err(|_| "hand input mailbox poisoned")?.read(epoch, player, Instant::now(), max_age))
}
/// Discard snapshots when no first-person hand is visible or a world closes.
pub fn clear() { if let Ok(mut m) = mailbox().lock() { m.clear(); } }
/// Retire a world's sample without removing a newer sample from another world.
/// This does not prevent an in-flight producer from publishing afterwards; consumers
/// must still validate the current world epoch and sample age on every read.
pub fn clear_epoch(epoch: u64) { if let Ok(mut m) = mailbox().lock() { m.clear_epoch(epoch); } }

#[cfg(test)]
mod tests {
    use super::*;
    fn frame() -> HandFrame { HandFrame {epoch:1,player:9,partial:0.5,pitch:20.0,hands:[Some(HandSample{left:false,using:true,item:Some("minecraft:stone".into()),swing:0.4,equip:0.2}),None]} }
    #[test] fn frame_is_scoped_to_world_player_and_age() {
        let now=Instant::now();let mut m=Mailbox::default();m.publish(frame(),now).unwrap();
        assert_eq!(m.read(1,9,now,Duration::from_millis(100)),Some(frame()));
        assert!(m.read(2,9,now,Duration::from_secs(1)).is_none());assert!(m.read(1,10,now,Duration::from_secs(1)).is_none());
        assert!(m.read(1,9,now+Duration::from_millis(101),Duration::from_millis(100)).is_none());
    }
    #[test] fn invalid_frame_clears_previous_snapshot() {
        let now=Instant::now();let mut m=Mailbox::default();m.publish(frame(),now).unwrap();let mut bad=frame();bad.hands[0].as_mut().unwrap().swing=f32::NAN;
        assert!(m.publish(bad,now).is_err());assert!(m.read(1,9,now,Duration::from_secs(1)).is_none());
    }
    #[test] fn hidden_hands_and_clear_do_not_reuse_previous_geometry() {
        let now=Instant::now();let mut m=Mailbox::default();let mut hidden=frame();hidden.hands=[None,None];m.publish(hidden,now).unwrap();
        assert_eq!(m.read(1,9,now,Duration::from_secs(1)).unwrap().hands,[None,None]);m.clear();assert!(m.read(1,9,now,Duration::from_secs(1)).is_none());
    }
    #[test] fn retiring_epoch_preserves_other_world_and_clears_own_sample() {
        let now = Instant::now();
        let mut m = Mailbox::default();
        m.publish(frame(), now).unwrap();
        m.clear_epoch(0);
        m.clear_epoch(2);
        assert!(m.read(1, 9, now, Duration::from_secs(1)).is_some());
        m.clear_epoch(1);
        assert!(m.read(1, 9, now, Duration::from_secs(1)).is_none());
        m.clear_epoch(1);
    }
    #[test] fn refuses_invalid_world_partial_and_item_length() {
        let mut f=frame();f.epoch=0;assert!(!f.valid());f.epoch=1;f.partial=1.01;assert!(!f.valid());f.partial=0.5;f.hands[0].as_mut().unwrap().item=Some("x".repeat(257));assert!(!f.valid());
    }
}
