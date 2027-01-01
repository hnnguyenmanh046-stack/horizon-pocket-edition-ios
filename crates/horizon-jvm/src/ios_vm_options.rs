//! iOS Zero JVM startup options, based on the device-tested standalone probe.
use std::path::Path;

/// Heap tiers for the Java heap alone (not total app memory), by what the app may hold:
/// a 4 GB phone (iPhone XS/XR class), whose app budget Java shares with the whole game,
/// gets the small tier even when the user asked for the large heap; the large tier needs
/// the headroom the startup gate already required. `HRZ_JAVA_HEAP_MB` overrides within
/// [128, 512] (the iOS launcher sets it from its measured headroom tiers).
pub fn heap_mb(fabric: bool, high_heap: bool, available: Option<u64>) -> u32 {
    if !fabric {
        return 128;
    }
    if let Ok(text) = std::env::var("HRZ_JAVA_HEAP_MB") {
        if let Ok(mb) = text.trim().parse::<u32>() {
            return mb.clamp(128, 512);
        }
    }
    const MB: u64 = 1024 * 1024;
    match available {
        // Unknown headroom keeps the caller's explicit choice (the startup gate refuses
        // to start Fabric at all when it cannot measure, so this is a fallback only).
        None | Some(0) => if high_heap { 512 } else { 256 },
        Some(n) if n < 5 * 256 * MB => 192,
        Some(_) if high_heap => 512,
        Some(_) => 256,
    }
}

/// Experimental heap limits apply only to Java, not total app memory.
/// A Linux fixture exhausted 128 MiB; neither value has been validated in an iOS game.
pub(crate) fn build(home: &Path, tmp: &Path, fabric: bool, high_heap: bool) -> Result<Vec<String>, String> {
    build_heap(home, tmp, heap_mb(fabric, high_heap, None))
}

/// [`build`] with an explicit heap size in MiB (the launcher's measured tier).
pub(crate) fn build_heap(home: &Path, tmp: &Path, heap_mb: u32) -> Result<Vec<String>, String> {
    if !home.is_absolute() || !tmp.is_absolute() {
        return Err("Java home and temporary directory must be absolute".into());
    }
    if !tmp.is_dir() {
        return Err("Java temporary directory does not exist".into());
    }
    let home = home.to_str().ok_or("Java home is not UTF-8")?;
    let tmp = tmp
        .to_str()
        .ok_or("Java temporary directory is not UTF-8")?;
    if home.contains('\0') || tmp.contains('\0') {
        return Err("NUL in Java path".into());
    }
    Ok(vec![
        format!("-Djava.home={home}"),
        format!("-Djava.io.tmpdir={tmp}"),
        "-Xint".into(),
        format!("-Xmx{heap_mb}m"),
        "-Xms16m".into(),
        "-Xss2m".into(),
        "-XX:+UseSerialGC".into(),
        "-XX:CompressedClassSpaceSize=64m".into(),
        "-XX:MinHeapFreeRatio=10".into(),
        "-XX:MaxHeapFreeRatio=30".into(),
        "-XX:+DisableAttachMechanism".into(),
        "-Dstderr.encoding=UTF-8".into(),
    ])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_compatible_flags() {
        let o = build(Path::new("/bundle"), &std::env::temp_dir(), false, false).unwrap();
        for s in ["-Xint", "-Xmx128m", "-XX:+UseSerialGC"] {
            assert!(o.iter().any(|x| x == s))
        }
        assert!(!o.iter().any(|x| x.contains("G1")));
    }
    #[test]
    fn experimental_fabric_uses_separate_heap() {
        let o = build(Path::new("/bundle"), &std::env::temp_dir(), true, false).unwrap();
        assert!(o.iter().any(|x| x == "-Xmx256m"));
        assert!(!o.iter().any(|x| x == "-Xmx128m"));
    }
    #[test]
    fn high_heap_only_affects_fabric() {
        let tmp = std::env::temp_dir();
        assert!(build(Path::new("/bundle"), &tmp, true, true).unwrap().contains(&"-Xmx512m".into()));
        assert!(build(Path::new("/bundle"), &tmp, false, true).unwrap().contains(&"-Xmx128m".into()));
    }
    #[test]
    fn heap_tiers_follow_headroom() {
        const MB: u64 = 1024 * 1024;
        // A 4 GB-class phone with little free: small tier even when the user asked big.
        assert_eq!(heap_mb(true, true, Some(800 * MB)), 192);
        assert_eq!(heap_mb(true, false, Some(800 * MB)), 192);
        // Plenty free: the caller's choice stands.
        assert_eq!(heap_mb(true, true, Some(3 * 1024 * MB)), 512);
        assert_eq!(heap_mb(true, false, Some(3 * 1024 * MB)), 256);
        assert_eq!(heap_mb(false, true, Some(3 * 1024 * MB)), 128);
        let o = build_heap(Path::new("/bundle"), &std::env::temp_dir(), 192).unwrap();
        assert!(o.iter().any(|x| x == "-Xmx192m"));
    }
    #[test]
    fn rejects_relative_and_missing_dirs() {
        assert!(build(Path::new("relative"), &std::env::temp_dir(), false, false).is_err());
        assert!(build(
            Path::new("/bundle"),
            Path::new("/hrz-definitely-no-such-dir-78972"),
            true, false
        )
        .is_err());
    }
}
