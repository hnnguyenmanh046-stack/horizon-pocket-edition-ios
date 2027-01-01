//! Experimental JNI access to sounds in Fabric-confirmed mod roots.
//!
//! Root indexes refer to the Java snapshot for this process. The order is Fabric discovery
//! order, **not** active resource-pack priority. Virtual ZIP roots never cross JNI as
//! operating-system paths.
use jni::objects::{JByteArray, JObjectArray, JString, JValue};
use jni::JNIEnv;

const CLASS: &str = "dev/horizonlab/bridge/fabric/FabricSoundResources";
const MAX_ROOTS: usize = 4096;
const MAX_NAMES: usize = 32768;
const MAX_BYTES: usize = 16 * 1024 * 1024;

fn bridge() -> Result<&'static crate::Bridge, String> {
    crate::get().filter(|b| b.fabric()).ok_or_else(|| "Fabric is not running".into())
}

// Audio's decoder thread can remain attached to the VM across many reads. A JNI
// local frame frees the array, name and class references on both success and error.
// Describe/clear Java exceptions inside the frame, before popping it.
fn scoped<T>(env: &mut JNIEnv, f: impl FnOnce(&mut JNIEnv) -> Result<T, String>) -> Result<T, String> {
    env.with_local_frame(16, |env| Ok::<_, jni::errors::Error>(f(env)))
        .map_err(|e| crate::describe(env, e))?
}

fn strings(env: &mut JNIEnv, array: JObjectArray, limit: usize) -> Result<Vec<String>, String> {
    let count = env.get_array_length(&array).map_err(|e| crate::describe(env, e))? as usize;
    if count > limit { return Err("Java sound resource list exceeds its limit".into()); }
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let item = env.get_object_array_element(&array, index as i32).map_err(|e| crate::describe(env, e))?;
        if item.is_null() { return Err("Java sound resource list contains null".into()); }
        let item = JString::from(item);
        let text = env.get_string(&item).map_err(|e| crate::describe(env, e))?.into();
        env.delete_local_ref(item).map_err(|e| crate::describe(env, e))?;
        out.push(text);
    }
    Ok(out)
}

/// Whether Java discovery has published its complete root table. A missing bridge,
/// an unattached thread or a failed call all read as false: the caller keeps retrying
/// rather than treating "not yet" as "nothing found".
pub fn ready() -> bool {
    let Ok(bridge) = bridge() else { return false };
    let Ok(mut env) = bridge.vm().attach_current_thread() else { return false };
    scoped(&mut env, |env| {
        env.call_static_method(CLASS, "ready", "()Z", &[])
            .and_then(|v| v.z())
            .map_err(|e| crate::describe(env, e))
    })
    .unwrap_or(false)
}

/// IDs in Fabric discovery order, with one entry per root. An error means discovery is not
/// ready or failed, not an empty set of mods. Call off the render/game thread.
pub fn root_ids() -> Result<Vec<String>, String> {
    let bridge = bridge()?;
    let mut env = bridge.vm().attach_current_thread().map_err(|e| format!("attach: {e}"))?;
    scoped(&mut env, |env| {
        let result = env.call_static_method(CLASS, "rootIds", "()[Ljava/lang/String;", &[])
            .and_then(|v| v.l()).map_err(|e| crate::describe(env, e))?;
        if result.is_null() { return Err("Java sound roots returned null".into()); }
        strings(env, JObjectArray::from(result), MAX_ROOTS)
    })
}

/// List sorted sound resource paths in one Java root. This may scan an archive.
pub fn names(root: usize) -> Result<Vec<String>, String> {
    let root = i32::try_from(root).map_err(|_| "invalid Java sound root".to_string())?;
    let bridge = bridge()?;
    let mut env = bridge.vm().attach_current_thread().map_err(|e| format!("attach: {e}"))?;
    scoped(&mut env, |env| {
        let result = env.call_static_method(CLASS, "names", "(I)[Ljava/lang/String;", &[JValue::Int(root)])
            .and_then(|v| v.l()).map_err(|e| crate::describe(env, e))?;
        if result.is_null() { return Err("Java sound names returned null".into()); }
        strings(env, JObjectArray::from(result), MAX_NAMES)
    })
}

/// Read one resource with Java and native size checks. The Java side rejects unsafe names.
pub fn read(root: usize, name: &str) -> Result<Vec<u8>, String> {
    read_impl(root, name, None)
}

/// Read at most `max` bytes, retaining the provider's full-read cap for larger requests.
pub fn read_head(root: usize, name: &str, max: u64) -> Result<Vec<u8>, String> {
    if max > MAX_BYTES as u64 { return read(root, name); }
    read_impl(root, name, Some(max as i32))
}

fn read_impl(root: usize, name: &str, limit: Option<i32>) -> Result<Vec<u8>, String> {
    let root = i32::try_from(root).map_err(|_| "invalid Java sound root".to_string())?;
    if name.len() > 1024 { return Err("Java sound resource name too long".into()); }
    let bridge = bridge()?;
    let mut env = bridge.vm().attach_current_thread().map_err(|e| format!("attach: {e}"))?;
    scoped(&mut env, |env| {
        let name = env.new_string(name).map_err(|e| crate::describe(env, e))?;
        let result = match limit {
            Some(limit) => env.call_static_method(CLASS, "readHead", "(ILjava/lang/String;I)[B", &[JValue::Int(root), JValue::Object(&name), JValue::Int(limit)]),
            None => env.call_static_method(CLASS, "read", "(ILjava/lang/String;)[B", &[JValue::Int(root), JValue::Object(&name)]),
        }.and_then(|v| v.l()).map_err(|e| crate::describe(env, e))?;
        if result.is_null() { return Err("Java sound resource returned null".into()); }
        let array = JByteArray::from(result);
        let size = env.get_array_length(&array).map_err(|e| crate::describe(env, e))? as usize;
        if size > MAX_BYTES || limit.is_some_and(|max| size > max as usize) { return Err("Java sound resource exceeds its limit".into()); }
        env.convert_byte_array(&array).map_err(|e| crate::describe(env, e))
    })
}
