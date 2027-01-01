//! Stage explicitly supplied build-time JARs for iOS. No runtime compiler fallback.
use std::io::Read;
use std::path::Path;

fn check(path: &Path) -> Result<(), String> {
    if !path.is_absolute() { return Err(format!("JAR path must be absolute: {}", path.display())); }
    let mut f = std::fs::File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() { return Err("JAR input is not a regular file".into()); }
    let mut header = [0; 4];
    f.read_exact(&mut header).map_err(|_| format!("empty or truncated JAR: {}", path.display()))?;
    if header != [b'P', b'K', 3, 4] { return Err(format!("JAR has no ZIP local header: {}", path.display())); }
    Ok(())
}

pub fn stage(bridge: &Path, platform: &Path, out: &Path) -> Result<(), String> {
    check(bridge)?; check(platform)?;
    if !out.is_absolute() || !out.is_dir() { return Err("build output must be an absolute existing directory".into()); }
    for (src, name) in [(bridge,"horizon-bridge.jar"),(platform,"horizon-platform.jar")] {
        let dst=out.join(name);
        if src == dst { return Err("precompiled input must not be its own output".into()); }
        std::fs::copy(src,&dst).map_err(|e|format!("could not stage {name}: {e}"))?;
    }
    // The Rust crate's include_bytes! expects both files even though iOS cannot compile sources.
    for name in ["horizon-bridge-src.zip","horizon-platform-src.zip"] {
        std::fs::write(out.join(name),[]).map_err(|e|format!("could not create {name}: {e}"))?;
    }
    Ok(())
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn rejects_bad_or_relative_input_without_staging() {
    let d=std::env::temp_dir().join(format!("hrz-precompiled-invalid-{}",std::process::id()));std::fs::create_dir_all(&d).unwrap();
    let p=d.join("platform.jar");std::fs::write(&p,b"not-a-zip").unwrap();
    assert!(stage(Path::new("relative.jar"),&p,&d).is_err());
    let b=d.join("bridge.jar");std::fs::write(&b,b"PK\x03\x04x").unwrap();
    assert!(stage(&b,&p,&d).is_err());assert!(!d.join("horizon-bridge.jar").exists());
    std::fs::remove_dir_all(d).unwrap();
 }
 #[test] fn stages_both_and_source_placeholders() {
    let d=std::env::temp_dir().join(format!("hrz-precompiled-valid-{}",std::process::id()));std::fs::create_dir_all(d.join("out")).unwrap();
    let b=d.join("b.jar");let p=d.join("p.jar");std::fs::write(&b,b"PK\x03\x04bridge").unwrap();std::fs::write(&p,b"PK\x03\x04platform").unwrap();
    stage(&b,&p,&d.join("out")).unwrap();
    assert_eq!(std::fs::read(d.join("out/horizon-bridge.jar")).unwrap(),b"PK\x03\x04bridge");
    assert_eq!(std::fs::read(d.join("out/horizon-platform-src.zip")).unwrap(),b"");
    std::fs::remove_dir_all(d).unwrap();
 }
}
