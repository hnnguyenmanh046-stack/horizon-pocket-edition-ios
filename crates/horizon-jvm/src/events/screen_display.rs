//! Per-world local screen lifecycle for the experimental Java client bridge.
//! Generic frame parsing keeps this module independent of a particular renderer. This
//! does not attach to the game's UI or enable screen actions; the host must authenticate
//! the player and install the same lifecycle on the client receiving ordered messages.

/// The largest frame the display accepts; the transport bounds it before parsing.
pub const MAX_FRAME_BYTES: usize = 256 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum Phase<F> { Closed, Open(Option<F>), Rejected }

pub struct ScreenDisplay<F> {
    epoch: u64,
    owner: String,
    phase: Phase<F>,
    retired: bool,
}

impl<F> ScreenDisplay<F> {
    pub fn new(epoch: u64, owner: &str) -> Result<Self, &'static str> {
        if epoch == 0 || !super::screen_commands::valid_uuid(owner) { return Err("invalid screen session"); }
        Ok(Self { epoch, owner: owner.into(), phase: Phase::Closed, retired: false })
    }

    fn check(&self, epoch: u64, player: &str) -> Result<(), &'static str> {
        if self.retired { return Err("screen session retired"); }
        if epoch != self.epoch || player != self.owner { return Err("wrong screen session or player"); }
        Ok(())
    }

    /// Opening a new screen always clears the old screen's frame. Closing clears it too.
    pub fn set_open(&mut self, epoch: u64, player: &str, open: bool) -> Result<(), &'static str> {
        self.check(epoch, player)?;
        self.phase = if open { Phase::Open(None) } else { Phase::Closed };
        Ok(())
    }

    /// Validate the entire frame before replacing the last one. An unsupported frame
    /// clears the old image and disables input, rather than letting users click stale UI.
    pub fn set_frame(&mut self, epoch: u64, player: &str, json: &str,
                     parse: impl FnOnce(&str) -> Result<F, &'static str>) -> Result<(), &'static str> {
        self.check(epoch, player)?;
        if !matches!(self.phase, Phase::Open(_)) { return Err("no open Java screen"); }
        if json.len() > MAX_FRAME_BYTES { self.phase = Phase::Rejected; return Err("screen frame too large"); }
        match parse(json) {
            Ok(frame) => { self.phase = Phase::Open(Some(frame)); Ok(()) }
            Err(error) => { self.phase = Phase::Rejected; Err(error) }
        }
    }

    /// No input until a fully supported frame has arrived for the current open screen.
    pub fn frame(&self) -> Option<&F> {
        if self.retired { return None; }
        match &self.phase { Phase::Open(Some(frame)) => Some(frame), _ => None }
    }
    pub fn accepts_input(&self) -> bool { self.frame().is_some() }
    pub fn retire(&mut self) { self.phase = Phase::Closed; self.retired = true; }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "12345678-1234-1234-1234-123456789abc";
    const OTHER: &str = "12345678-1234-1234-1234-123456789abd";
    fn parse(s: &str) -> Result<String, &'static str> { if s == "bad" { Err("unsupported operation") } else { Ok(s.into()) } }
    #[test] fn validates_lifecycle_and_draws_only_complete_frame() {
        let mut s=ScreenDisplay::new(1,OWNER).unwrap();
        assert!(s.set_frame(1,OWNER,"frame",parse).is_err());
        s.set_open(1,OWNER,true).unwrap();assert!(!s.accepts_input());
        s.set_frame(1,OWNER,"first",parse).unwrap();assert_eq!(s.frame().unwrap(),"first");assert!(s.accepts_input());
        s.set_open(1,OWNER,false).unwrap();assert!(s.frame().is_none());assert!(!s.accepts_input());
    }
    #[test] fn new_open_never_reuses_old_screen_frame() {
        let mut s=ScreenDisplay::new(1,OWNER).unwrap();s.set_open(1,OWNER,true).unwrap();s.set_frame(1,OWNER,"old",parse).unwrap();
        s.set_open(1,OWNER,true).unwrap();assert!(s.frame().is_none());assert!(!s.accepts_input());
    }
    #[test] fn invalid_frame_clears_and_blocks_stale_input_until_new_open() {
        let mut s=ScreenDisplay::new(1,OWNER).unwrap();s.set_open(1,OWNER,true).unwrap();s.set_frame(1,OWNER,"good",parse).unwrap();
        assert!(s.set_frame(1,OWNER,"bad",parse).is_err());assert!(s.frame().is_none());assert!(!s.accepts_input());
        assert!(s.set_frame(1,OWNER,"later",parse).is_err());s.set_open(1,OWNER,true).unwrap();s.set_frame(1,OWNER,"new",parse).unwrap();
    }
    #[test] fn cross_world_or_player_cannot_change_current_frame() {
        let mut s=ScreenDisplay::new(1,OWNER).unwrap();s.set_open(1,OWNER,true).unwrap();s.set_frame(1,OWNER,"good",parse).unwrap();
        assert!(s.set_open(2,OWNER,false).is_err());assert!(s.set_frame(1,OTHER,"evil",parse).is_err());assert_eq!(s.frame().unwrap(),"good");
    }
    #[test] fn oversized_frame_and_retired_session_are_refused() {
        let mut s=ScreenDisplay::new(1,OWNER).unwrap();s.set_open(1,OWNER,true).unwrap();
        assert!(s.set_frame(1,OWNER,&"x".repeat(MAX_FRAME_BYTES+1),parse).is_err());assert!(!s.accepts_input());
        s.retire();assert!(s.set_open(1,OWNER,true).is_err());assert!(s.frame().is_none());
    }
}
