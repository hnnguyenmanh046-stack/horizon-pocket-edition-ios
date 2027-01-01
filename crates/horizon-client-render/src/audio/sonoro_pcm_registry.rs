//! Owner-tagged handles for PCM playback on the game side of the mod boundary.
//! Owner names are supplied by callers and are not an authentication boundary.
//! The game must call this registry; linking the renderer separately into a mod
//! would create a different static mixer and cannot be used as a bridge.
use super::sonoro_pcm::{OpenError, PcmMixer, Playback};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const MAX_HANDLES: usize = 64;
struct Entry { owner: String, playback: Playback }
#[derive(Default)]
struct State { next: u64, entries: HashMap<u64, Entry> }
#[derive(Default)]
pub struct PcmRegistry { state: Mutex<State> }
impl PcmRegistry {
    /// Opens on the supplied game-side mixer, returning an opaque, owner-bound ID.
    /// `output_live` must come from the game's actual audio output state.
    pub fn open(&self, mixer: &PcmMixer, output_live: bool, owner: &str, samples: Arc<[i16]>, channels: u8, rate: u32, volume: f32, looping: bool, position: Option<([f64;3],f32)>, category: usize) -> Result<u64, OpenError> {
        if !output_live { return Err(OpenError::Unavailable); }
        if owner.is_empty() || owner.len() > 128 { return Err(OpenError::InvalidFormat); }
        let mut state = self.state.lock().map_err(|_| OpenError::Unavailable)?;
        state.entries.retain(|_, e| e.playback.is_playing());
        if state.entries.len() >= MAX_HANDLES { return Err(OpenError::Full); }
        let next = state.next.checked_add(1).ok_or(OpenError::Full)?;
        let playback = mixer.open_for_source(samples,channels,rate,volume,looping,position,category)?;
        state.next = next;
        state.entries.insert(next, Entry { owner: owner.to_owned(), playback });
        Ok(next)
    }
    /// Decode a little-endian ABI payload only after bounding its allocation.
    pub fn open_le(&self, mixer: &PcmMixer, output_live: bool, owner: &str, pcm: &[u8], channels: u32, rate: u32, volume: f32, looping: bool, position: Option<[f64; 3]>, range: f32, category: u32) -> Result<u64, OpenError> {
        const MAX_BYTES: usize = 32 * 1024 * 1024 * 2;
        if !output_live { return Err(OpenError::Unavailable); }
        if owner.is_empty() || owner.len() > 128 || pcm.is_empty() || pcm.len() > MAX_BYTES || pcm.len() % 2 != 0 || !(1..=2).contains(&channels) || rate == 0 || !volume.is_finite() || volume < 0.0 || category >= 11 || position.is_some_and(|p| !range.is_finite() || range <= 0.0 || p.iter().any(|v| !v.is_finite())) {
            return Err(OpenError::InvalidFormat);
        }
        if (pcm.len() / 2) % channels as usize != 0 { return Err(OpenError::InvalidFormat); }
        let data: Arc<[i16]> = pcm.chunks_exact(2).map(|p| i16::from_le_bytes([p[0], p[1]])).collect::<Vec<_>>().into();
        self.open(mixer, true, owner, data, channels as u8, rate, volume, looping, position.map(|p| (p,range)), category as usize)
    }
    pub fn playing(&self, owner: &str, id: u64) -> bool {
        self.state.lock().ok().and_then(|s| s.entries.get(&id).map(|e| e.owner == owner && e.playback.is_playing())).unwrap_or(false)
    }
    pub fn volume(&self, owner: &str, id: u64, volume: f32) -> bool {
        self.state.lock().ok().and_then(|s| s.entries.get(&id).filter(|e| e.owner == owner).map(|e| e.playback.set_volume(volume))).unwrap_or(false)
    }
    pub fn stop(&self, owner: &str, id: u64) -> bool {
        let Ok(mut state) = self.state.lock() else { return false; };
        if !state.entries.get(&id).is_some_and(|e| e.owner == owner) { return false; }
        let e = state.entries.remove(&id).unwrap();
        let was_playing = e.playback.is_playing(); e.playback.stop(); was_playing
    }
    /// Stop only this mod's sounds, for unload without affecting other mods.
    pub fn stop_owner(&self, owner: &str) {
        if let Ok(mut state) = self.state.lock() {
            state.entries.retain(|_, e| { if e.owner == owner { e.playback.stop(); false } else { true } });
        }
    }
}
#[cfg(test)]
mod tests {
 use super::*; use crate::audio::StreamSource;
 fn data() -> Arc<[i16]> { Arc::from([16384i16]) }
 #[test] fn abi_bytes_decode_little_endian_into_real_mixer() {
  let m=PcmMixer::default(); let r=PcmRegistry::default();
  let id=r.open_le(&m,true,"sonoro",&[0x00,0x40,0x00,0xc0],2,48000,1.,false,None,16.,0).unwrap();
  let mut out=[0.;2]; assert!(m.render(&mut out,2,48000)); assert_eq!(out,[0.5,-0.5]); assert!(!r.playing("sonoro",id));
  assert_eq!(r.open_le(&m,true,"sonoro",&[1],1,48000,1.,false,None,16.,0),Err(OpenError::InvalidFormat));
 }
 #[test] fn owner_isolation_and_real_mixer_output() {
  let m=PcmMixer::default(); let r=PcmRegistry::default();
  let a=r.open(&m,true,"sonoro",data(),1,48000,1.0,true,None,0).unwrap();
  assert!(!r.playing("other",a)); assert!(!r.volume("other",a,0.0)); assert!(!r.stop("other",a));
  assert!(r.volume("sonoro",a,0.5)); let mut out=[0.0;2]; assert!(m.render(&mut out,2,48000)); assert_eq!(out,[0.25,0.25]);
  assert!(r.stop("sonoro",a)); assert!(!r.playing("sonoro",a)); let mut out=[0.0;2]; assert!(!m.render(&mut out,2,48000));
 }
 #[test] fn refuses_unavailable_and_invalid_owner_without_opening() {
  let m=PcmMixer::default(); let r=PcmRegistry::default();
  assert_eq!(r.open(&m,false,"sonoro",data(),1,48000,1.0,false,None,0),Err(OpenError::Unavailable));
  assert_eq!(r.open(&m,true,"",data(),1,48000,1.0,false,None,0),Err(OpenError::InvalidFormat));
  let mut out=[0.;2];assert!(!m.render(&mut out,2,48000));
 }
 #[test] fn unload_stops_only_owners_tracks() {
  let m=PcmMixer::default(); let r=PcmRegistry::default();
  let a=r.open(&m,true,"a",data(),1,48000,1.,true,None,0).unwrap();
  let b=r.open(&m,true,"b",data(),1,48000,1.,true,None,0).unwrap();
  r.stop_owner("a"); assert!(!r.playing("a",a));assert!(r.playing("b",b));
  let mut out=[0.;2];m.render(&mut out,2,48000);assert_eq!(out,[0.5,0.5]);
 }
 #[test] fn finished_handles_are_reclaimed_and_not_reused() {
  let m=PcmMixer::default(); let r=PcmRegistry::default();
  let a=r.open(&m,true,"a",data(),1,48000,1.,false,None,0).unwrap();
  let mut out=[0.;2]; m.render(&mut out,2,48000); assert!(!r.playing("a",a));
  let b=r.open(&m,true,"a",data(),1,48000,1.,false,None,0).unwrap(); assert!(b>a);
 }
}

/// Game-process registry shared by the host implementation and renderer.
pub fn registry() -> &'static PcmRegistry {
    static REGISTRY: std::sync::OnceLock<PcmRegistry> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(PcmRegistry::default)
}
