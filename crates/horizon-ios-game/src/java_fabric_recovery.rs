//! Conservative startup crash-loop guard for the experimental embedded JVM.
//! This does not fix JVM, iOS code signing, or Fabric compatibility.
use std::{fs::{self, OpenOptions}, io::{self, Write}, path::Path};

const PENDING: &str = "HRZFabricStartupPending";

/// Claim the startup attempt before entering native JVM code. A pre-existing marker
/// means a previous attempt did not return, or marker cleanup failed: fail closed.
pub(crate) fn begin(home: &Path) -> io::Result<()> {
    let path = home.join(PENDING);
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(b"Fabric startup was interrupted or cleanup failed.\n")?;
    f.sync_all()
}

/// Only call when the native startup function returned normally.
pub(crate) fn returned(home: &Path) -> io::Result<()> {
    fs::remove_file(home.join(PENDING))
}

/// An explicit switch-on is an acknowledgement and permits another attempt on restart.
pub(crate) fn acknowledge(home: &Path) -> io::Result<()> {
    match fs::remove_file(home.join(PENDING)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_start_is_blocked_until_explicit_retry() {
        let path = std::env::temp_dir().join(format!("hrz-fabric-guard-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        begin(&path).unwrap();
        assert_eq!(begin(&path).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        acknowledge(&path).unwrap();
        begin(&path).unwrap();
        returned(&path).unwrap();
        begin(&path).unwrap();
        returned(&path).unwrap();
        acknowledge(&path).unwrap();
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn unavailable_directory_fails_closed() {
        let path = std::env::temp_dir().join(format!("hrz-fabric-missing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        assert!(begin(&path).is_err());
    }
}
