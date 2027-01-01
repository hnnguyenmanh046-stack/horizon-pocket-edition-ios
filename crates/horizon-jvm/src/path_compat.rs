//! Compatibility with Horizon versions where horizon-prepare's real_path is private.
use std::path::PathBuf;

pub(crate) fn real_path(path: PathBuf) -> PathBuf {
    let real = std::fs::canonicalize(&path).unwrap_or(path);
    #[cfg(windows)]
    { crate::plain_path(&real) }
    #[cfg(not(windows))]
    { real }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn nonexistent_path_is_retained() {
        let p=PathBuf::from("hrz-nonexistent-bridge-path-7f9f");
        assert_eq!(real_path(p.clone()),p);
    }
    #[test] fn existing_path_is_canonicalized() {
        let p=std::env::temp_dir().join(".");
        assert_eq!(real_path(p.clone()),std::fs::canonicalize(p).unwrap());
    }
}
