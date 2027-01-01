//! Bounded game library enumeration for the experimental Fabric path.
//! Does not download files, validate game ownership, or start Java.
use std::io;
use std::path::{Path, PathBuf};

/// Native classifier archives contain desktop shared objects, not iOS JNI libraries.
/// Keep `netty-transport-native-unix-common` (plain Java support classes).
fn desktop_native_jar(filename: &std::ffi::OsStr) -> bool {
    let name = filename.to_string_lossy().to_ascii_lowercase();
    name.contains("-natives-") || (name.contains("-native-") && [
        "-linux-x86_64.jar", "-linux-aarch_64.jar", "-osx-x86_64.jar",
        "-osx-aarch_64.jar", "-windows-x86_64.jar", "-windows-aarch_64.jar",
    ].iter().any(|suffix| name.ends_with(suffix)))
}

pub(crate) fn libraries(root: &Path) -> io::Result<Vec<PathBuf>> {
    if !root.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "library root must be absolute",
        ));
    }
    if !std::fs::symlink_metadata(root)?.file_type().is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "library root is not a real directory",
        ));
    }
    let mut pending = vec![root.to_path_buf()];
    let mut result = Vec::new();
    let mut scanned = 0usize;
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            scanned += 1;
            if scanned > 20_000 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "too many library entries",
                ));
            }
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "symlink in library tree",
                ));
            }
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|v| v.eq_ignore_ascii_case("jar"))
            {
                // The shared downloader uses desktop rules. Never put desktop native
                // classifier JARs (natives-linux, natives-macos, etc.) on iOS's classpath.
                // Java-only libraries remain; this does not supply any iOS native libraries.
                if desktop_native_jar(&entry.file_name()) {
                    continue;
                }
                if entry.metadata()?.len() == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "empty library JAR",
                    ));
                }
                result.push(entry.path());
            } else if !kind.is_file() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "special file in library tree",
                ));
            }
        }
    }
    result.sort();
    if result.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no game library JARs",
        ));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(label: &str) -> PathBuf {
        let p =
            std::env::temp_dir().join(format!("hrz-fabric-inputs-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
    #[test]
    fn enumerates_sorted_nonempty_jars_recursively() {
        let p = dir("sorted");
        std::fs::create_dir(p.join("sub")).unwrap();
        std::fs::write(p.join("z.jar"), b"z").unwrap();
        std::fs::write(p.join("sub/a.JAR"), b"a").unwrap();
        std::fs::write(p.join("other.txt"), b"ignore").unwrap();
        std::fs::write(p.join("lwjgl-3-natives-linux.jar"), b"desktop-native").unwrap();
        std::fs::write(p.join("netty-transport-native-epoll-4-linux-aarch_64.jar"), b"desktop-native").unwrap();
        std::fs::write(p.join("netty-transport-native-kqueue-4-osx-aarch_64.jar"), b"desktop-native").unwrap();
        std::fs::write(p.join("netty-transport-native-unix-common-4.jar"), b"common-java").unwrap();
        assert_eq!(
            libraries(&p).unwrap(),
            vec![p.join("netty-transport-native-unix-common-4.jar"), p.join("sub/a.JAR"), p.join("z.jar")]
        );
        std::fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn rejects_relative_empty_and_missing() {
        assert!(libraries(Path::new("relative")).is_err());
        let p = dir("empty");
        assert!(libraries(&p).is_err());
        std::fs::write(p.join("a.jar"), b"").unwrap();
        assert!(libraries(&p).is_err());
        std::fs::remove_dir_all(&p).unwrap();
        assert!(libraries(&p).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn rejects_symlinks() {
        let p = dir("link");
        std::fs::write(p.join("a.jar"), b"x").unwrap();
        std::os::unix::fs::symlink(p.join("a.jar"), p.join("b.jar")).unwrap();
        assert!(libraries(&p).is_err());
        std::fs::remove_dir_all(p).unwrap();
    }
}
