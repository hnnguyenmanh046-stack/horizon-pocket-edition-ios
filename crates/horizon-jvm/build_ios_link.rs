//! Candidate iOS Zero static-link configuration. Requires actual Xcode/iPhone validation.
use std::path::{Path, PathBuf};

pub fn validate_archive(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() { return Err("HRZ_IOS_JVM_ARCHIVE must be an absolute path".into()); }
    if path.file_name().and_then(|x| x.to_str()) != Some("libwebhtvjvm.a") {
        return Err("expected the static archive named libwebhtvjvm.a".into());
    }
    let metadata = std::fs::metadata(path).map_err(|e| format!("cannot read static JVM archive: {e}"))?;
    if !metadata.is_file() || metadata.len() == 0 { return Err("static JVM archive must be a nonempty file".into()); }
    path.parent().map(Path::to_path_buf).ok_or_else(|| "archive has no parent".into())
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn rejects_relative_and_missing() {
  assert!(validate_archive(Path::new("relative/libwebhtvjvm.a")).is_err());
  assert!(validate_archive(Path::new("/not-present-hrz-478/libwebhtvjvm.a")).is_err());
 }
 #[test] fn checks_name_and_nonempty() {
  let d=std::env::temp_dir().join(format!("hrz-jvm-link-{}",std::process::id()));std::fs::create_dir_all(&d).unwrap();
  let p=d.join("libwebhtvjvm.a");std::fs::write(&p,[]).unwrap();assert!(validate_archive(&p).is_err());
  std::fs::write(&p,b"test only").unwrap();assert_eq!(validate_archive(&p).unwrap(),d);
  assert!(validate_archive(&d.join("wrong.a")).is_err());std::fs::remove_dir_all(d).unwrap();
 }
}
