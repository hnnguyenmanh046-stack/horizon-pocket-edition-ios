// game-module-cfg: feature = "java-world-view-wip"
//! Experimental adapter from Fabric-confirmed sound roots to lazy native resource layers.
//! Discovery order is not pack priority. [`sound_root`] joins the layers to the game's audio
//! resources append-only: the native pack stack wins every existing name, so a Java layer can
//! only supply namespaces and files the native root lacks. Vanilla merges `sounds.json` per
//! event across packs; this does not: a Java `sounds.json` in a namespace native already has is
//! shadowed whole. Active Java pack order, overlays/filters and reload generations beyond the
//! single publication per JVM remain unresolved.
use horizon_assets::resource_source::{Resource, ResourceSource};
use std::{collections::BTreeMap, io, sync::Arc, sync::OnceLock};

const MAX_FILES: usize = 65536;
const MAX_NAME: usize = 1024;

trait SoundRoots: Send + Sync {
    fn root_ids(&self) -> Result<Vec<String>, String>;
    fn names(&self, root: usize) -> Result<Vec<String>, String>;
    fn read(&self, root: usize, name: &str) -> Result<Vec<u8>, String>;
    fn read_head(&self, root: usize, name: &str, max: u64) -> Result<Vec<u8>, String>;
}

struct JavaRoots;
impl SoundRoots for JavaRoots {
    fn root_ids(&self) -> Result<Vec<String>, String> { horizon_jvm::sound_resources::root_ids() }
    fn names(&self, root: usize) -> Result<Vec<String>, String> { horizon_jvm::sound_resources::names(root) }
    fn read(&self, root: usize, name: &str) -> Result<Vec<u8>, String> { horizon_jvm::sound_resources::read(root, name) }
    fn read_head(&self, root: usize, name: &str, max: u64) -> Result<Vec<u8>, String> { horizon_jvm::sound_resources::read_head(root, name, max) }
}

/// A root's ID is diagnostic only, not a pack priority or a unique pack ID.
pub(super) struct SoundRoot {
    pub(super) mod_id: String,
    pub(super) source: ResourceSource,
}

/// Blocking JNI/listing operation; call only on a worker after Fabric discovery completes.
/// Errors abort the entire snapshot rather than returning incomplete mod sound layers.
pub(super) fn discover() -> Result<Vec<SoundRoot>, String> {
    build(Arc::new(JavaRoots))
}

/// The Java sound layers, listed once after the JVM publishes its root table.
/// Before publication every call retries (Fabric starts asynchronously after game
/// startup); after it, the outcome is frozen because the Java table is immutable
/// for this process and its numeric root indexes must not be re-resolved.
fn layers() -> Option<&'static [SoundRoot]> {
    if !horizon_jvm::sound_resources::ready() {
        return None;
    }
    static CACHE: OnceLock<Option<Vec<SoundRoot>>> = OnceLock::new();
    CACHE
        .get_or_init(|| discover().ok().filter(|found| !found.is_empty()))
        .as_deref()
}

/// Join the published Java layers under the native audio root. A listing or size
/// failure keeps the untouched native root rather than half a mod sound stack.
pub(crate) fn sound_root(base: &ResourceSource) -> ResourceSource {
    match layers() {
        Some(found) => install(base, found),
        None => base.clone(),
    }
}

/// The merge rule, kept in one place: native entries are inserted first and a Java
/// name is added only when nothing above it claims that name, so Java layers can add
/// namespaces and files but never override. Vanilla's per-event `sounds.json` merge is
/// not reproduced; a Java manifest inside a native namespace stays shadowed whole.
/// An over-budget union returns the untouched `base` instead of a partial overlay.
pub(super) fn install(base: &ResourceSource, found: &[SoundRoot]) -> ResourceSource {
    let mut files: BTreeMap<String, Resource> = BTreeMap::new();
    // Native sound files first. Only the audio engine reads this root: its uses
    // are `assets/<ns>/sounds.json` and `assets/<ns>/sounds/**.ogg`, so the
    // enumeration is scoped to them and never walks the whole asset tree.
    for namespace in base.namespaces("assets") {
        let manifest = format!("assets/{namespace}/sounds.json");
        if base.contains(&manifest) {
            files.insert(manifest.clone(), Resource::file(base.clone(), manifest));
        }
        for name in base.list(&format!("assets/{namespace}/sounds/")) {
            files.insert(name.clone(), Resource::file(base.clone(), name));
        }
    }
    for layer in found {
        for name in layer.source.list("") {
            if files.contains_key(&name) {
                continue; // append-only: native wins every existing name
            }
            if files.len() + 1 > MAX_FILES {
                return base.clone(); // refuse the overlay, keep the native root
            }
            files.insert(name.clone(), Resource::file(layer.source.clone(), name));
        }
    }
    ResourceSource::indexed(files)
}

fn build(provider: Arc<dyn SoundRoots>) -> Result<Vec<SoundRoot>, String> {
    let ids = provider.root_ids()?;
    let mut roots = Vec::with_capacity(ids.len());
    let mut total = 0usize;
    for (root, mod_id) in ids.into_iter().enumerate() {
        let names = provider.names(root)?;
        total = total.checked_add(names.len()).ok_or("sound resource count overflow")?;
        if total > MAX_FILES { return Err("too many Java sound resources".into()); }
        let mut files = BTreeMap::new();
        for name in names {
            if name.len() > MAX_NAME || !horizon_assets::resource_source::stays_inside(&name) {
                return Err("invalid Java sound resource name".into());
            }
            let captured = name.clone();
            let provider = Arc::clone(&provider);
            let resource = Resource::deferred_bounded(move |limit| {
                match limit {
                    Some(max) => provider.read_head(root, &captured, max),
                    None => provider.read(root, &captured),
                }.map_err(io::Error::other)
            });
            if files.insert(name, resource).is_some() {
                return Err("duplicate Java sound resource in root".into());
            }
        }
        roots.push(SoundRoot { mod_id, source: ResourceSource::indexed(files) });
    }
    Ok(roots)
}
