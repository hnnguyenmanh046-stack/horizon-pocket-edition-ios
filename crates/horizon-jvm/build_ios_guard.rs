//! Fail closed when the iOS build lacks precompiled Java bridge artifacts.
use std::path::Path;

pub fn validate(target_ios: bool, source_only: bool, output: &Path) -> Result<(), String> {
    if !target_ios { return Ok(()); }
    if source_only {
        return Err("iOS cannot compile the bridge from sources at runtime; build precompiled bridge and platform JARs".into());
    }
    for name in ["horizon-bridge.jar", "horizon-platform.jar"] {
        let path = output.join(name);
        let metadata = std::fs::metadata(&path).map_err(|_| format!("iOS build missing {name}"))?;
        if !metadata.is_file() || metadata.len() == 0 {
            return Err(format!("iOS build requires nonempty {name}; prepare compatible game and Fabric API on the build machine"));
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn desktop_unchanged() {assert!(validate(false,true,Path::new("/missing")).is_ok())}
    #[test] fn ios_rejects_source_or_missing() {assert!(validate(true,true,Path::new("/missing")).is_err());assert!(validate(true,false,Path::new("/missing")).is_err())}
    #[test] fn ios_requires_both_nonempty() {
        let dir=std::env::temp_dir().join(format!("hrz-ios-guard-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("horizon-bridge.jar"),b"bridge").unwrap();
        assert!(validate(true,false,&dir).is_err());
        std::fs::write(dir.join("horizon-platform.jar"),b"").unwrap();
        assert!(validate(true,false,&dir).is_err());
        std::fs::write(dir.join("horizon-platform.jar"),b"platform").unwrap();
        assert!(validate(true,false,&dir).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
