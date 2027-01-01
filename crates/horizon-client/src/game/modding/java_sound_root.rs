// game-module-cfg: always
// game-module-visibility: pub(crate)
//! The single entry point where Fabric's sound layers join the game's audio
//! resources. Every live audio root goes through here so the merge rules
//! (append-only under the native pack stack) hold in one place; without the
//! Java bridge feature the call is an identity clone.
use horizon_assets::resource_source::ResourceSource;

/// The audio resource root for `base`, with mod sound layers appended when the
/// Java bridge has published them. Only sound-scoped names are joined; the
/// result must be handed to audio code (the sound registry and the `Audio`
/// root), not to model, atlas or language readers.
pub(crate) fn with_mods(base: &ResourceSource) -> ResourceSource {
    #[cfg(feature = "java-world-view-wip")]
    return super::java_sound_resource_layers::sound_root(base);
    #[cfg(not(feature = "java-world-view-wip"))]
    base.clone()
}
