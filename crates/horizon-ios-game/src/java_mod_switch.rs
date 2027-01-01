//! File-state primitive for future Java mod UI. Does not load or validate mods.
//! The folder contains `name.jar` when enabled and `name.jar.disabled` when disabled.
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Component, Path};

fn invalid(message: &'static str) -> io::Error { io::Error::new(io::ErrorKind::InvalidInput, message) }

/// Change the enabled state of an existing regular JAR without replacing another file.
/// `jar_name` must be one filename ending in `.jar` (case-insensitive), not a path.
/// The operation uses a same-directory hard link then removes the old name: the original
/// bytes are never overwritten. On interruption both names may remain; they require review.
/// This does not support filesystems without hard links and never falls back to overwrite.
pub(crate) fn set_enabled(dir: &Path, jar_name: &OsStr, enabled: bool) -> io::Result<()> {
    let meta = fs::symlink_metadata(dir)?;
    if !meta.file_type().is_dir() { return Err(invalid("mod folder is not a real directory")); }
    let name = Path::new(jar_name);
    let mut components = name.components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some()
        || !name.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
    { return Err(invalid("expected one JAR filename")); }
    let mut disabled = OsString::from(jar_name);
    disabled.push(".disabled");
    let active_path = dir.join(jar_name);
    let disabled_path = dir.join(disabled);
    let (source, target) = if enabled { (&disabled_path, &active_path) } else { (&active_path, &disabled_path) };
    let source_meta = fs::symlink_metadata(source)?;
    if !source_meta.file_type().is_file() { return Err(invalid("source is not a regular file")); }
    // hard_link fails if target exists, unlike rename on Unix. It keeps original bytes if
    // creating the second name fails. Removal failure leaves both names, never deletes both.
    fs::hard_link(source, target)?;
    fs::remove_file(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn folder(label: &str) -> PathBuf {
        let path=std::env::temp_dir().join(format!("hrz-jar-switch-{}-{label}",std::process::id()));
        fs::create_dir_all(&path).unwrap(); path
    }
    #[test]
    fn round_trip_keeps_bytes() {
        let dir=folder("roundtrip"); fs::write(dir.join("Example.JAR"),b"original mod bytes").unwrap();
        set_enabled(&dir, OsStr::new("Example.JAR"), false).unwrap();
        assert!(!dir.join("Example.JAR").exists()); assert_eq!(fs::read(dir.join("Example.JAR.disabled")).unwrap(),b"original mod bytes");
        set_enabled(&dir, OsStr::new("Example.JAR"), true).unwrap();
        assert_eq!(fs::read(dir.join("Example.JAR")).unwrap(),b"original mod bytes"); assert!(!dir.join("Example.JAR.disabled").exists());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn never_overwrites_existing_target() {
        let dir=folder("collision"); fs::write(dir.join("x.jar"),b"one").unwrap(); fs::write(dir.join("x.jar.disabled"),b"two").unwrap();
        assert_eq!(set_enabled(&dir,OsStr::new("x.jar"),false).unwrap_err().kind(),io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(dir.join("x.jar")).unwrap(),b"one"); assert_eq!(fs::read(dir.join("x.jar.disabled")).unwrap(),b"two");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn refuses_paths_and_non_jars() {
        let dir=folder("names");
        for name in ["../x.jar","sub/x.jar","/x.jar","x.jar.disabled","x.zip",".",""] {
            assert_eq!(set_enabled(&dir,OsStr::new(name),false).unwrap_err().kind(),io::ErrorKind::InvalidInput);
        }
        fs::remove_dir_all(dir).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn refuses_symlinks_and_folders() {
        let dir=folder("symlink"); fs::write(dir.join("real"),b"data").unwrap();
        std::os::unix::fs::symlink(dir.join("real"),dir.join("link.jar")).unwrap();
        assert_eq!(set_enabled(&dir,OsStr::new("link.jar"),false).unwrap_err().kind(),io::ErrorKind::InvalidInput);
        fs::create_dir(dir.join("folder.jar")).unwrap();
        assert_eq!(set_enabled(&dir,OsStr::new("folder.jar"),false).unwrap_err().kind(),io::ErrorKind::InvalidInput);
        assert_eq!(fs::read(dir.join("real")).unwrap(),b"data"); fs::remove_dir_all(dir).unwrap();
    }
}
