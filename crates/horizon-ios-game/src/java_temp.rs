//! Candidate temp-directory handoff for an eventual Java bridge; does not start a JVM.
use std::path::{Path, PathBuf};

pub fn checked_directory(path: &Path) -> Result<PathBuf, &'static str> {
    if !path.is_absolute() {
        return Err("temporary directory is not absolute");
    }
    let canonical =
        std::fs::canonicalize(path).map_err(|_| "temporary directory not accessible")?;
    if !canonical.is_dir() {
        return Err("temporary path is not a directory");
    }
    Ok(canonical)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_existing_absolute_temp() {
        assert!(
            checked_directory(&std::env::temp_dir())
                .unwrap()
                .is_absolute()
        );
    }
    #[test]
    fn rejects_invalid_temp() {
        assert!(checked_directory(Path::new("relative")).is_err());
        assert!(checked_directory(Path::new("/hrz-no-such-temp-79214")).is_err());
    }
    #[test]
    fn rejects_file() {
        let f = std::env::temp_dir().join(format!("hrz-java-temp-file-{}", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        assert!(checked_directory(&f).is_err());
        std::fs::remove_file(f).unwrap();
    }
}
