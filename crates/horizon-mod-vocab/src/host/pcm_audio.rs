//! Experimental decoded PCM playback routed to the game-owned audio mixer.
#![allow(unused_variables)]
/// Client-side PCM operations. Owner names partition handles but do not authenticate mods.
#[horizon_mod_api_macros::host_area]
pub trait PcmAudioClientHost {
    /// Play interleaved little-endian signed 16-bit PCM, mono or stereo.
    /// None means invalid input, no output, or playback capacity exhausted. The
    /// returned ID is valid only in this game process and under the supplied owner.
    /// A successful open means queued in the mixer, not audible on a device.
    #[access(ClientSetup)]
    fn pcm_open(&self, owner: &str, pcm_le: &[u8], channels: u32, rate: u32, volume: f32, looping: bool, position: Option<[f64;3]>, range: f32, category: u32) -> Option<u64>;
    /// True until the sound finishes or is stopped.
    #[access(ClientSetup)]
    fn pcm_playing(&self, owner: &str, id: u64) -> bool;
    /// Adjust a live sound; rejects non-finite volume and unknown handles.
    #[access(ClientSetup)]
    fn pcm_volume(&self, owner: &str, id: u64, volume: f32) -> bool;
    /// Stop a live sound.
    #[access(ClientSetup)]
    fn pcm_stop(&self, owner: &str, id: u64) -> bool;
}
