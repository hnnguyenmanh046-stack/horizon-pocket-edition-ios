//! Experimental in-memory PCM playback for the Sonoro compatibility work.
//! The mixer is connected to Horizon output but is not yet exposed to mods.
//! Positioned audio uses Horizon’s listener; reverb and effect routing are pending.
use super::StreamSource;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};

static MIXER: std::sync::OnceLock<PcmMixer> = std::sync::OnceLock::new();
static OUTPUT_LIVE: AtomicBool = AtomicBool::new(false);
/// Whether the primary game audio output was opened.
pub fn output_available() -> bool { OUTPUT_LIVE.load(Ordering::Acquire) }
pub(super) fn set_output_available(live: bool) { OUTPUT_LIVE.store(live, Ordering::Release); }
/// Access the shared PCM mixer; no sound is created until a caller opens a track.
pub fn mixer() -> &'static PcmMixer { MIXER.get_or_init(PcmMixer::default) }
pub(super) fn render_if_initialized(out: &mut [f32], channels: usize, rate: u32, spatial: impl Fn([f64; 3], f32) -> [f32; 3]) {
    if let Some(mixer) = MIXER.get() { mixer.render_with(out, channels, rate, spatial); }
}

const MAX_TRACKS: usize = 64;
// Limits the stored decoded clip, independent of playback rate/pitch.
const MAX_SAMPLES: usize = 32 * 1024 * 1024;
// Tracks can otherwise retain 64 independent long clips at once on a phone.
const MAX_TOTAL_SAMPLES: usize = 48 * 1024 * 1024;
fn has_capacity(mut existing: impl Iterator<Item = usize>, added: usize) -> bool {
    existing.try_fold(added, |total, size| total.checked_add(size)).is_some_and(|n| n <= MAX_TOTAL_SAMPLES)
}

#[derive(Clone)]
pub struct Playback { stopped: Arc<AtomicBool>, finished: Arc<AtomicBool>, volume: Arc<AtomicU32> }
impl Playback {
    pub fn stop(&self) { self.stopped.store(true, Ordering::Release); }
    pub fn is_playing(&self) -> bool { !self.stopped.load(Ordering::Acquire) && !self.finished.load(Ordering::Acquire) }
    /// Change the track volume without taking the audio callback lock.
    pub fn set_volume(&self, volume: f32) -> bool {
        if !volume.is_finite() || !self.is_playing() { return false; }
        self.volume.store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        true
    }
}
struct Track {
    data: Arc<[i16]>, channels: usize, rate: u32, cursor: f64,
    looping: bool, position: Option<([f64; 3], f32)>, category: usize, handle: Playback,
}
pub struct PcmMixer { tracks: Mutex<Vec<Track>>, categories: [AtomicU32; 11] }
impl Default for PcmMixer {
    fn default() -> Self { Self { tracks: Mutex::new(Vec::new()), categories: std::array::from_fn(|_| AtomicU32::new(1.0f32.to_bits())) } }
}
#[derive(Debug, PartialEq, Eq)]
pub enum OpenError { InvalidFormat, TooLong, Full, Unavailable }
impl PcmMixer {
    /// `data` is interleaved mono/stereo PCM; rate may incorporate pitch adjustment.
    pub fn open(&self, data: Arc<[i16]>, channels: u8, rate: u32, volume: f32, looping: bool) -> Result<Playback, OpenError> {
        self.open_at(data, channels, rate, volume, looping, None)
    }
    /// Positioned mono uses the game listener; stereo remains flat, as in Sunrise.
    pub fn open_at(&self, data: Arc<[i16]>, channels: u8, rate: u32, volume: f32, looping: bool, position: Option<([f64; 3], f32)>) -> Result<Playback, OpenError> {
        self.open_for_source(data, channels, rate, volume, looping, position, 0)
    }
    /// Open a track in a vanilla sound category (0 master, 1..10 others).
    pub fn open_for_source(&self, data: Arc<[i16]>, channels: u8, rate: u32, volume: f32, looping: bool, position: Option<([f64; 3], f32)>, category: usize) -> Result<Playback, OpenError> {
        if category >= 11 { return Err(OpenError::InvalidFormat); }
        if position.is_some_and(|(p, range)| !range.is_finite() || range <= 0.0 || p.iter().any(|v| !v.is_finite())) { return Err(OpenError::InvalidFormat); }
        let channels = channels as usize;
        if !(1..=2).contains(&channels) || rate == 0 || !volume.is_finite() || volume < 0.0 || data.is_empty() || data.len() % channels != 0 { return Err(OpenError::InvalidFormat); }
        if data.len() > MAX_SAMPLES { return Err(OpenError::TooLong); }
        let mut tracks = self.tracks.lock().map_err(|_| OpenError::Unavailable)?;
        tracks.retain(|t| t.handle.is_playing());
        if tracks.len() >= MAX_TRACKS || !has_capacity(tracks.iter().map(|track| track.data.len()), data.len()) { return Err(OpenError::Full); }
        let handle = Playback { stopped: Arc::new(AtomicBool::new(false)), finished: Arc::new(AtomicBool::new(false)), volume: Arc::new(AtomicU32::new(volume.clamp(0.0, 1.0).to_bits())) };
        tracks.push(Track { data, channels, rate, cursor: 0.0, looping, position, category, handle: handle.clone() });
        Ok(handle)
    }
    /// Stop and discard all tracks, for resource reload and game shutdown.
    pub fn stop_all(&self) {
        if let Ok(mut tracks) = self.tracks.lock() {
            for track in tracks.iter() { track.handle.stop(); }
            tracks.clear();
        }
    }
    /// Refresh category sliders without locking the real-time callback.
    pub fn set_categories(&self, values: [f32; 11]) {
        for (cell, value) in self.categories.iter().zip(values) {
            let value = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
            cell.store(value.to_bits(), Ordering::Relaxed);
        }
    }
}
impl StreamSource for PcmMixer {
    fn render(&self, out: &mut [f32], channels: usize, rate: u32) -> bool {
        self.render_with(out, channels, rate, |_, _| [1.0; 3])
    }
}
impl PcmMixer {
    fn render_with(&self, out: &mut [f32], channels: usize, rate: u32, spatial: impl Fn([f64; 3], f32) -> [f32; 3]) -> bool {
        if channels == 0 || rate == 0 { return false; }
        // Never wait for a game thread while in the audio callback.
        let Ok(mut tracks) = self.tracks.try_lock() else { return false; };
        let mut mixed = false;
        for t in tracks.iter_mut() {
            if !t.handle.is_playing() { continue; }
            let frames = t.data.len() / t.channels;
            let step = t.rate as f64 / rate as f64;
            let master = f32::from_bits(self.categories[0].load(Ordering::Relaxed));
            let group = if t.category == 0 { 1.0 } else { f32::from_bits(self.categories[t.category].load(Ordering::Relaxed)) };
            let volume = f32::from_bits(t.handle.volume.load(Ordering::Relaxed)) * master * group;
            let gains = if t.channels == 1 { t.position.map(|(p, r)| spatial(p, r)) } else { None };
            for frame in out.chunks_exact_mut(channels) {
                if t.cursor >= frames as f64 {
                    if t.looping { t.cursor %= frames as f64; }
                    else { t.handle.finished.store(true, Ordering::Release); break; }
                }
                if t.handle.stopped.load(Ordering::Relaxed) { break; }
                let i = t.cursor as usize;
                let next = if i + 1 < frames { i + 1 } else if t.looping { 0 } else { i };
                let frac = (t.cursor - i as f64) as f32;
                let sample = |channel: usize| {
                    let c = if t.channels == 1 { 0 } else { channel.min(1) };
                    let a = t.data[i * t.channels + c] as f32 / 32768.0;
                    let b = t.data[next * t.channels + c] as f32 / 32768.0;
                    (a + (b - a) * frac) * volume
                };
                if let Some([left, right, mono]) = gains {
                    let value = if t.channels == 2 { (sample(0) + sample(1)) * 0.5 } else { sample(0) };
                    if channels == 1 { frame[0] += value * mono; }
                    else { frame[0] += value * left; frame[1] += value * right; }
                } else if channels == 1 && t.channels == 2 { frame[0] += (sample(0) + sample(1)) * 0.5; }
                else { for (c, v) in frame.iter_mut().enumerate() { *v += sample(c); } }
                mixed = true;
                t.cursor += step;
            }
            if !t.looping && t.cursor >= frames as f64 { t.handle.finished.store(true, Ordering::Release); }
        }
        tracks.retain(|t| t.handle.is_playing());
        mixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pcm(a: &[i16]) -> Arc<[i16]> { Arc::from(a) }
    #[test] fn mono_resamples_and_finishes() {
        let m = PcmMixer::default(); let h = m.open(pcm(&[0, 16384]),1,2,1.0,false).unwrap();
        let mut out = [0.0; 8]; assert!(m.render(&mut out,2,4));
        assert_eq!(out, [0.0,0.0,0.25,0.25,0.5,0.5,0.5,0.5]); assert!(!h.is_playing());
    }
    #[test] fn stereo_loop_and_stop() {
        let m = PcmMixer::default(); let h = m.open(pcm(&[16384,-16384]),2,48000,1.0,true).unwrap();
        let mut out = [0.0; 4]; m.render(&mut out,2,48000); assert_eq!(out,[0.5,-0.5,0.5,-0.5]);
        h.stop(); let mut next = [0.0; 2]; assert!(!m.render(&mut next,2,48000)); assert_eq!(next,[0.0;2]);
    }
    #[test] fn positioned_mono_uses_listener_gains() {
        let m = PcmMixer::default();
        m.open_at(pcm(&[8192]), 1, 48000, 1.0, false, Some(([3.0, 0.0, 0.0], 16.0))).unwrap();
        let mut data = [0.0; 2];
        m.render_with(&mut data, 2, 48000, |p, r| { assert_eq!(p[0], 3.0); assert_eq!(r,16.0); [0.25, 0.75, 0.5] });
        assert_eq!(data, [0.0625, 0.1875]);
        assert!(matches!(m.open_at(pcm(&[1]),1,48000,1.0,false,Some(([f64::NAN,0.0,0.0],16.0))), Err(OpenError::InvalidFormat)));
    }
    #[test] fn playback_volume_can_be_changed_without_restart() {
        let m = PcmMixer::default(); let h = m.open(pcm(&[16384]),1,48000,1.0,true).unwrap();
        assert!(h.set_volume(0.25));
        let mut data = [0.0; 2]; m.render(&mut data,2,48000);
        assert_eq!(data, [0.125, 0.125]); assert!(!h.set_volume(f32::NAN));
        h.stop(); assert!(!h.set_volume(0.5));
    }
    #[test] fn total_pcm_memory_is_bounded_and_cannot_overflow() {
        assert!(has_capacity([MAX_TOTAL_SAMPLES - 5].into_iter(), 5));
        assert!(!has_capacity([MAX_TOTAL_SAMPLES].into_iter(), 1));
        assert!(!has_capacity([usize::MAX].into_iter(), 1));
    }
    #[test] fn low_pitch_does_not_reject_a_valid_clip() {
        let m = PcmMixer::default();
        let samples: Arc<[i16]> = vec![0; 240].into();
        assert!(m.open(samples, 1, 1, 1.0, false).is_ok());
    }
    #[test] fn category_and_master_changes_apply_to_live_audio() {
        let m = PcmMixer::default();
        m.open_for_source(pcm(&[16384]), 1, 48000, 1.0, true, None, 10).unwrap();
        let mut levels = [1.0; 11]; levels[0] = 0.5; levels[10] = 0.25; m.set_categories(levels);
        let mut data = [0.0; 2]; m.render(&mut data,2,48000); assert_eq!(data,[0.0625,0.0625]);
        levels[0] = 0.0; m.set_categories(levels);
        let mut muted = [0.0; 2]; m.render(&mut muted,2,48000); assert_eq!(muted,[0.0,0.0]);
    }
    #[test] fn stop_all_invalidates_every_handle() {
        let m = PcmMixer::default();
        let a = m.open(pcm(&[1]),1,48000,1.0,true).unwrap();
        let b = m.open(pcm(&[1]),1,48000,1.0,true).unwrap();
        m.stop_all(); assert!(!a.is_playing() && !b.is_playing());
        let mut out = [0.0; 2]; assert!(!m.render(&mut out,2,48000));
    }
    #[test] fn positioned_stereo_remains_flat() {
        let m = PcmMixer::default();
        m.open_at(pcm(&[16384, -8192]), 2, 48000, 1.0, false, Some(([100.0, 0.0, 0.0], 16.0))).unwrap();
        let mut data = [0.0; 2];
        m.render_with(&mut data, 2, 48000, |_, _| panic!("stereo must not be positioned"));
        assert_eq!(data, [0.5, -0.25]);
    }
    #[test] fn global_mixer_path_adds_to_existing_audio() {
        let handle = mixer().open(pcm(&[8192, 8192]), 1, 48000, 1.0, false).unwrap();
        let mut data = [0.1f32; 4];
        render_if_initialized(&mut data, 2, 48000, |_, _| [1.0; 3]);
        for sample in data { assert!((sample - 0.35).abs() < 1e-6); }
        assert!(!handle.is_playing());
    }
    #[test] fn rejects_bad_formats_and_bounds() {
        let m = PcmMixer::default(); assert!(matches!(m.open(pcm(&[1]),2,44100,1.0,false),Err(OpenError::InvalidFormat)));
        assert!(matches!(m.open(pcm(&[1]),1,0,1.0,false),Err(OpenError::InvalidFormat)));
        assert!(matches!(m.open(pcm(&[1]),1,44100,f32::NAN,false),Err(OpenError::InvalidFormat)));
        for _ in 0..MAX_TRACKS { m.open(pcm(&[1]),1,44100,1.0,true).unwrap(); }
        assert!(matches!(m.open(pcm(&[1]),1,44100,1.0,true),Err(OpenError::Full)));
    }
}
