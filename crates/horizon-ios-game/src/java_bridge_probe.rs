//! Explicitly gated bridge boot diagnostic. No Fabric, mod JARs, or game-event hooks.
//! A probe consumes the process's one JVM; this feature must not be used as a mod-loading build.
use std::path::{Path, PathBuf};

fn sentinel(home: &Path) -> PathBuf {
    home.join("start-java-bridge-probe.txt")
}

/// Only the exact sentinel name enables this diagnostic; mere presence of mod JARs does not.
fn opted_in(home: &Path) -> bool {
    std::fs::symlink_metadata(sentinel(home)).is_ok_and(|m| m.file_type().is_file())
}

pub(crate) fn maybe_start(home: &Path) {
    if !opted_in(home) {
        eprintln!("[java-bridge-probe] not requested; JVM not started");
        return;
    }
    let work = home.join("java-bridge-probe-work");
    let result = std::thread::Builder::new().name("Java bridge probe".into()).stack_size(8 * 1024 * 1024).spawn(move || {
        eprintln!("[java-bridge-probe] attempting JVM and JNI bridge only; Fabric/mods/game hooks are NOT enabled");
        let result = horizon_jvm::find_java_home().and_then(|home| {
            let config = horizon_jvm::Config {
                home, work, jars: Vec::new(), class_path: Vec::new(), fabric: None, class_archive: None,
                #[cfg(target_os = "ios")] ios_high_heap: false,
            };
            horizon_jvm::start(&config)
        });
        match result {
            Ok(bridge) => eprintln!("[java-bridge-probe] JVM + bridge boot returned; Java {}; Fabric/mods NOT started", bridge.java_version()),
            Err(error) => eprintln!("[java-bridge-probe] JVM/bridge boot failed: {error}; Fabric/mods NOT started"),
        }
    });
    if let Err(error) = result {
        eprintln!("[java-bridge-probe] could not create probe thread: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_requires_a_regular_file_and_does_not_consume_it() {
        let home = std::env::temp_dir().join(format!("hrz-probe-gate-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        assert!(!opted_in(&home));
        std::fs::create_dir(sentinel(&home)).unwrap();
        assert!(!opted_in(&home));
        std::fs::remove_dir(sentinel(&home)).unwrap();
        std::fs::write(sentinel(&home), b"").unwrap();
        assert!(opted_in(&home));
        assert!(sentinel(&home).is_file());
        std::fs::remove_dir_all(home).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn symlink_is_not_a_sentinel() {
        let home = std::env::temp_dir().join(format!("hrz-probe-link-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("other"), b"").unwrap();
        std::os::unix::fs::symlink(home.join("other"), sentinel(&home)).unwrap();
        assert!(!opted_in(&home));
        std::fs::remove_dir_all(home).unwrap();
    }
}
