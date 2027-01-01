//! One local player's Java screen session: the validated frame lifecycle, the ordered
//! input queue and the bounded wire codec that carries them between the bridge and the
//! game's UI. Composes `screen_display::ScreenDisplay` and `screen_queue::ScreenQueue`.
//! Nothing here renders pixels, calls JNI or proves that a player owns the session: the
//! host must authenticate the owner, run dispatch on the bridge's owning thread and draw
//! the frame it is given.

use super::screen_commands::ScreenCommand;
use super::screen_display::{ScreenDisplay, MAX_FRAME_BYTES};
use super::screen_queue::{ScreenInput, ScreenQueue};

/// Private experimental channels. A frame's operations are the same GUI subset the HUD
/// uses; the state message is exactly one of two fixed strings, so an unknown message is
/// refused rather than guessed at.
pub const SCREEN_CHANNEL: &str = "hrzbikini:java_screen_wip";
pub const SCREEN_STATE_CHANNEL: &str = "hrzbikini:java_screen_state";
/// A mod's own overlay over the HUD (REI, JEI): drawn above the world, and never taking the
/// pointer the way a screen does, so it lives on its own session.
pub const OVERLAY_CHANNEL: &str = "hrzbikini:java_overlay_wip";

/// What the mods did that belongs on the screen but not in a frame of its own: player-list names,
/// ability flags, a hurt of the local player, the chunks a loader keeps loaded. Small records, one
/// channel, because a mod sends these in bursts and each one on its own channel would be a new
/// packet path per feature.
pub const MOD_FEED_CHANNEL: &str = "hrzbikini:java_mod_feed_wip";
/// A record set is tiny; anything bigger is not one of ours.
pub const MAX_MOD_FEED_BYTES: usize = 8 * 1024;
pub const MAX_STATE_BYTES: usize = 64;

const STATE_OPEN: &[u8] = b"{\"hrz_screen\":1,\"open\":true}";
const STATE_CLOSED: &[u8] = b"{\"hrz_screen\":1,\"open\":false}";

/// The control message for a screen opening or closing.
pub fn encode_state(open: bool) -> &'static [u8] {
    if open { STATE_OPEN } else { STATE_CLOSED }
}

/// Decode a control message exactly; anything else, including a longer buffer, is None.
pub fn decode_state(data: &[u8]) -> Option<bool> {
    if data.len() > MAX_STATE_BYTES { return None; }
    if data == STATE_OPEN { Some(true) } else if data == STATE_CLOSED { Some(false) } else { None }
}

/// A frame must be non-empty, within the display's limit and valid UTF-8 before any
/// parser sees it. The caller still owns rejection of unsupported operations.
pub fn decode_frame(data: &[u8]) -> Option<&str> {
    if data.is_empty() || data.len() > MAX_FRAME_BYTES { return None; }
    std::str::from_utf8(data).ok()
}

/// A screen session's state, valid for one world epoch and one owner. The session is
/// deliberately not reusable after a close-and-open across epochs: the host builds a new
/// one per world open, so a stale message can never be drawn into a new world.
pub struct ScreenSession<F> {
    epoch: u64,
    owner: String,
    display: ScreenDisplay<F>,
    /// None while no screen is open, and forever after an ambiguous dispatch.
    input: Option<ScreenQueue>,
    stopped: bool,
    /// The button the screen holds down and where its pointer last was: (button, modifiers, x, y).
    /// A slider follows `mouseDragged`, not `mouseMoved`, so a move with a button held has to be
    /// sent as a drag - without it Punchy's sliders and Mod Menu's submenus cannot be moved.
    pointer: Option<(u8, u32, f64, f64)>,
}

impl<F> ScreenSession<F> {
    /// `epoch` is the host's nonzero world epoch; `owner` an already authenticated
    /// canonical UUID. Neither is trusted from the wire.
    pub fn new(epoch: u64, owner: &str) -> Result<Self, &'static str> {
        Ok(Self {
            epoch,
            owner: owner.to_owned(),
            display: ScreenDisplay::new(epoch, owner)?,
            input: None,
            stopped: false,
            pointer: None,
        })
    }

    pub fn epoch(&self) -> u64 { self.epoch }
    pub fn owner(&self) -> &str { &self.owner }
    pub fn is_open(&self) -> bool { !self.stopped && self.input.is_some() }

    /// Open a screen: always a fresh queue, so input queued for a previous screen cannot
    /// reach the new one.
    pub fn open(&mut self) -> Result<(), &'static str> {
        if self.stopped { return Err("screen session stopped"); }
        self.display.set_open(self.epoch, &self.owner, true)?;
        self.input = Some(ScreenQueue::new(self.epoch, &self.owner)?);
        self.pointer = None;
        Ok(())
    }

    /// Close a screen: clear its frame and drop any input that was still queued. A click
    /// meant for a closed screen must not be replayed later.
    pub fn close(&mut self) -> Result<(), &'static str> {
        let result = self.display.set_open(self.epoch, &self.owner, false);
        if let Some(queue) = self.input.as_mut() { queue.retire(); }
        self.input = None;
        self.pointer = None;
        result
    }

    /// Replace the drawn frame only after the whole frame validates. An unsupported frame
    /// clears it and stops input until the screen is reopened.
    pub fn set_frame(&mut self, json: &str, parse: impl FnOnce(&str) -> Result<F, &'static str>)
        -> Result<(), &'static str>
    {
        self.display.set_frame(self.epoch, &self.owner, json, parse)
    }

    pub fn frame(&self) -> Option<&F> { self.display.frame() }

    /// Input needs an open screen, a queue that has not been quarantined, and a frame the
    /// game can actually draw (so a click cannot land on stale UI).
    pub fn accepts_input(&self) -> bool { self.is_open() && self.display.accepts_input() }

    /// Queue one command. `Size` and `Close` are also allowed before the first validated
    /// frame: the screen needs its size to lay out, and closing must always be possible.
    pub fn queue_input(&mut self, command: &ScreenCommand<'_>) -> Result<(), &'static str> {
        if self.stopped { return Err("screen session stopped"); }
        if self.input.is_none() { return Err("no open Java screen"); }
        // Size lays the screen out, Close must always work, and a config request is what
        // *opens* a screen - so all three are allowed before the first validated frame.
        if !self.display.accepts_input()
            && !matches!(
                command,
                ScreenCommand::Size { .. } | ScreenCommand::Close | ScreenCommand::ModConfig { .. }
            )
        {
            return Err("no validated screen frame yet");
        }
        let Some(queue) = self.input.as_mut() else { return Err("no open Java screen") };
        queue.enqueue(self.epoch, &self.owner, command)
    }

    /// A click the screen took: remember which button, so the moves that follow are drags.
    pub fn pointer_press(&mut self, button: u8, modifiers: u32, x: f64, y: f64) {
        self.pointer = Some((button, modifiers, x, y));
    }

    /// The screen let go of the button: moves are plain moves again.
    pub fn pointer_release(&mut self) {
        self.pointer = None;
    }

    /// The drag this pointer move is, as (button, modifiers, dx, dy), and nothing when no button
    /// is held. The last position is kept so the next move's delta is against this one.
    pub fn pointer_drag(&mut self, x: f64, y: f64) -> Option<(u8, u32, f64, f64)> {
        let (button, modifiers, last_x, last_y) = self.pointer?;
        self.pointer = Some((button, modifiers, x, y));
        Some((button, modifiers, x - last_x, y - last_y))
    }

    /// Which button the screen holds, if any.
    pub fn pointer_button(&self) -> Option<u8> {
        self.pointer.map(|held| held.0)
    }

    pub fn pending_input(&self) -> usize { self.input.as_ref().map_or(0, ScreenQueue::pending_len) }

    /// Dispatch at most one queued command in order. The callback must not report success
    /// unless JNI accepted the input and every Java action it produced was retained in
    /// order; any error, or a panic inside it, quarantines this session's input for good.
    pub fn dispatch_next(
        &mut self,
        dispatch: impl FnOnce(&ScreenInput) -> Result<(), String>,
    ) -> Result<bool, String> {
        if self.input.is_none() { return Err("screen input quarantined".into()); }
        let result = match self.input.as_mut() {
            Some(queue) => queue.dispatch_next(dispatch),
            None => return Err("screen input quarantined".into()),
        };
        // On error, and on a panic inside the callback (the queue itself stays stopped),
        // the session is finished: no retry, no stale frame the player can still click.
        if result.is_err() { self.stop(); }
        result
    }

    /// Final for this session: stop input and clear what is drawn.
    fn stop(&mut self) {
        self.pointer = None;
        if let Some(queue) = self.input.as_mut() { queue.retire(); }
        self.input = None;
        let _ = self.display.set_open(self.epoch, &self.owner, false);
        self.stopped = true;
    }

    /// Report an ambiguous dispatch that happened outside this session (for example a
    /// failed drain after the callback returned): no further input, and the drawn frame is
    /// cleared so the player cannot keep clicking UI nothing will answer.
    pub fn fail(&mut self) { self.stop(); }

    /// Apply one control message. An undecodable message closes the screen: the session
    /// must not keep showing UI it can no longer attribute.
    pub fn apply_state(&mut self, data: &[u8]) -> Option<bool> {
        match decode_state(data) {
            Some(open) => {
                if self.stopped && !open { return Some(false); }
                let applied = if open { self.open() } else { self.close() };
                match applied {
                    Ok(()) => Some(open),
                    // A refused transition means the session disagrees with the bridge.
                    // Close it rather than continue with a half-known state.
                    Err(_) => { self.fail(); Some(false) }
                }
            }
            None => {
                if self.stopped { return None; }
        if self.input.is_some() || self.display.frame().is_some() { let _ = self.close(); }
                None
            }
        }
    }

    /// Retire the whole session (world close, reconnect, ownership change). Reopening
    /// needs a new session; this one can never accept input or frames again.
    pub fn retire(&mut self) {
        if let Some(queue) = self.input.as_mut() { queue.retire(); }
        self.input = None;
        self.stopped = true;
        self.display.retire();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "12345678-1234-1234-1234-123456789abc";
    fn parse(json: &str) -> Result<String, &'static str> {
        if json == "bad" { Err("unsupported operation") } else { Ok(json.to_owned()) }
    }
    fn session() -> ScreenSession<String> { ScreenSession::new(7, OWNER).unwrap() }

    #[test] fn state_codec_is_exact_and_bounded() {
        assert_eq!(decode_state(encode_state(true)), Some(true));
        assert_eq!(decode_state(encode_state(false)), Some(false));
        assert_eq!(encode_state(true), b"{\"hrz_screen\":1,\"open\":true}");
        assert_eq!(encode_state(false), b"{\"hrz_screen\":1,\"open\":false}");
        assert!(encode_state(true).len() <= MAX_STATE_BYTES);
        for bad in [b"".as_slice(), b"{}", b"{\"open\":true}", b"not json",
                    b"{\"hrz_screen\":1,\"open\":TRUE}"] {
            assert_eq!(decode_state(bad), None, "{bad:?}");
        }
        let mut oversized = encode_state(true).to_vec();
        oversized.resize(MAX_STATE_BYTES + 1, b' ');
        assert_eq!(decode_state(&oversized), None);
    }

    #[test] fn frame_decode_bounds_before_parsing() {
        assert_eq!(decode_frame(b"[]"), Some("[]"));
        assert_eq!(decode_frame(b""), None);
        assert_eq!(decode_frame(&[0xf0, 0x9f, 0x92, 0xa9]), Some("💩"));
        assert_eq!(decode_frame(&[0xff, 0xfe]), None);
        assert_eq!(decode_frame(&vec![b'a'; MAX_FRAME_BYTES + 1]), None);
        assert!(decode_frame(&vec![b'a'; MAX_FRAME_BYTES]).is_some());
    }

    #[test] fn no_input_or_frame_before_the_screen_opens() {
        let mut s = session();
        assert!(!s.is_open());
        assert_eq!(s.queue_input(&ScreenCommand::Close), Err("no open Java screen"));
        assert_eq!(s.set_frame("first", parse), Err("no open Java screen"));
        assert_eq!(s.apply_state(encode_state(true)), Some(true));
        assert!(s.is_open());
        // Open but not yet drawn: only size and close may be queued.
        assert_eq!(s.queue_input(&ScreenCommand::Press { x: 1.0, y: 2.0, button: 0, modifiers: 0, double: false }),
                   Err("no validated screen frame yet"));
        assert!(s.queue_input(&ScreenCommand::Size { width: 320, height: 240 }).is_ok());
        assert_eq!(s.pending_input(), 1);
    }

    #[test] fn reopening_never_reuses_the_previous_queue() {
        let mut s = session();
        s.open().unwrap();
        s.set_frame("old", parse).unwrap();
        assert!(s.queue_input(&ScreenCommand::Character('x')).is_ok());
        s.close().unwrap();
        assert_eq!(s.pending_input(), 0);
        assert!(s.frame().is_none());
        s.open().unwrap();
        assert_eq!(s.pending_input(), 0, "input queued for the closed screen is gone");
        assert!(s.frame().is_none(), "the old screen's frame is gone");
    }

    #[test] fn input_dispatch_is_ordered_and_one_at_a_time() {
        let mut s = session();
        s.open().unwrap();
        s.set_frame("frame", parse).unwrap();
        s.queue_input(&ScreenCommand::Close).unwrap();
        s.queue_input(&ScreenCommand::Size { width: 10, height: 20 }).unwrap();
        let mut seen = Vec::new();
        while s.dispatch_next(|input| { seen.push(input.json.clone()); Ok(()) }).unwrap() {}
        assert_eq!(seen.len(), 2);
        assert!(seen[0].contains("close"));
        assert!(seen[1].contains("size"));
        assert_eq!(s.pending_input(), 0);
    }

    #[test] fn ambiguous_dispatch_quarantines_the_whole_session() {
        let mut s = session();
        s.open().unwrap();
        s.set_frame("frame", parse).unwrap();
        s.queue_input(&ScreenCommand::Character('a')).unwrap();
        s.queue_input(&ScreenCommand::Character('b')).unwrap();
        assert!(s.dispatch_next(|_| Err("JNI failed after Java mutated".into())).is_err());
        assert_eq!(s.pending_input(), 0, "undelivered input is dropped, not kept forever");
        assert_eq!(s.queue_input(&ScreenCommand::Close), Err("screen session stopped"));
        assert!(s.dispatch_next(|_| Ok(())).is_err());
        // The frame is no longer usable either: the session stopped.
        s.fail();
        assert_eq!(s.apply_state(encode_state(true)), Some(false));
        assert!(s.frame().is_none());
    }

    #[test] fn panic_in_dispatch_stops_later_input_even_without_returning() {
        let mut s = session();
        s.open().unwrap();
        s.set_frame("frame", parse).unwrap();
        s.queue_input(&ScreenCommand::Character('a')).unwrap();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = s.dispatch_next(|_| panic!("partial JNI call"));
        }));
        assert!(r.is_err());
        assert!(s.queue_input(&ScreenCommand::Close).is_err());
    }

    #[test] fn unknown_or_refused_state_closes_the_screen() {
        let mut s = session();
        s.open().unwrap();
        s.set_frame("frame", parse).unwrap();
        assert!(s.frame().is_some());
        assert_eq!(s.apply_state(b"{\"open\":true}"), None);
        assert!(!s.is_open());
        assert!(s.frame().is_none(), "a message the session cannot attribute clears the UI");
        assert!(s.queue_input(&ScreenCommand::Close).is_err());
    }

    #[test] fn retired_session_is_final() {
        let mut s = session();
        s.open().unwrap();
        s.set_frame("frame", parse).unwrap();
        s.retire();
        assert_eq!(s.apply_state(encode_state(true)), Some(false));
        assert!(s.set_frame("later", parse).is_err());
        assert!(s.queue_input(&ScreenCommand::Size { width: 1, height: 1 }).is_err());
        assert!(s.frame().is_none());
    }

    #[test] fn bad_identity_is_refused_at_construction() {
        assert!(ScreenSession::<String>::new(0, OWNER).is_err());
        assert!(ScreenSession::<String>::new(1, "not-a-uuid").is_err());
    }

    #[test] fn invalid_frame_blocks_stale_input_until_reopen() {
        let mut s = session();
        s.open().unwrap();
        s.set_frame("frame", parse).unwrap();
        assert!(s.queue_input(&ScreenCommand::Character('a')).is_ok());
        assert!(s.set_frame("bad", parse).is_err());
        assert!(s.frame().is_none());
        assert!(s.queue_input(&ScreenCommand::Character('b')).is_err());
        s.open().unwrap();
        s.set_frame("new", parse).unwrap();
        assert_eq!(s.frame().unwrap(), "new");
        assert!(s.queue_input(&ScreenCommand::Character('c')).is_ok());
    }
}
