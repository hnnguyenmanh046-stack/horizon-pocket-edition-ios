//! Candidate bundled Java home preflight; does not start or validate the JVM.
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

fn matching_images(left: &Path, right: &Path) -> Result<(), String> {
    let a = std::fs::File::open(left).map_err(|_| "iOS Java module image missing from app bundle")?;
    let b = std::fs::File::open(right).map_err(|_| "iOS Java module image missing from app bundle")?;
    let am = a.metadata().map_err(|_| "cannot inspect iOS Java module image")?;
    let bm = b.metadata().map_err(|_| "cannot inspect iOS Java module image")?;
    if !am.is_file() || !bm.is_file() || am.len() == 0 || am.len() != bm.len() {
        return Err("iOS Java module images are empty, invalid, or differ in size".into());
    }
    let (mut a, mut b) = (BufReader::new(a), BufReader::new(b));
    let (mut x, mut y) = ([0u8; 8192], [0u8; 8192]);
    loop {
        let n = a.read(&mut x).map_err(|_| "cannot read iOS Java module image")?;
        if n == 0 { break; }
        b.read_exact(&mut y[..n]).map_err(|_| "cannot read iOS Java module image")?;
        if x[..n] != y[..n] { return Err("iOS Java module images differ".into()); }
    }
    let mut tail = [0u8; 1];
    if b.read(&mut tail).map_err(|_| "cannot read iOS Java module image")? != 0 {
        return Err("iOS Java module images differ".into());
    }
    Ok(())
}

pub(crate) fn bundled_home(executable: &Path, tmp: &Path) -> Result<PathBuf, String> {
    if !executable.is_absolute() || !tmp.is_absolute() || !tmp.is_dir() {
        return Err("iOS Java requires an absolute executable and existing temporary directory".into());
    }
    let app = executable.parent().ok_or("executable has no bundle directory")?;
    let home = app.join("lib");
    matching_images(&home.join("lib/modules"), &home.join("modules"))?;
    Ok(home)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_the_probe_layout_and_rejects_missing() {
        let d = std::env::temp_dir().join(format!("hrz-ios-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("lib/lib")).unwrap();
        let exe = d.join("game");
        let temp = std::env::temp_dir();
        assert!(bundled_home(&exe, &temp).is_err());
        std::fs::write(d.join("lib/lib/modules"), b"image").unwrap();
        assert!(bundled_home(&exe, &temp).is_err());
        std::fs::write(d.join("lib/modules"), b"image").unwrap();
        assert_eq!(bundled_home(&exe, &temp).unwrap(), d.join("lib"));
        std::fs::write(d.join("lib/modules"), b"other").unwrap();
        assert!(bundled_home(&exe, &temp).is_err());
        std::fs::write(d.join("lib/modules"), b"").unwrap();
        assert!(bundled_home(&exe, &temp).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn checks_across_buffer_boundaries() {
        let d = std::env::temp_dir().join(format!("hrz-ios-home-long-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("lib/lib")).unwrap();
        let a = d.join("lib/lib/modules"); let b = d.join("lib/modules");
        let data = vec![42u8; 8193];
        std::fs::write(&a, &data).unwrap(); std::fs::write(&b, &data).unwrap();
        assert!(bundled_home(&d.join("game"), &std::env::temp_dir()).is_ok());
        let mut other = data; other[8192] = 41; std::fs::write(&b, other).unwrap();
        assert!(bundled_home(&d.join("game"), &std::env::temp_dir()).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn rejects_relative_executable_and_tmp() {
        assert!(bundled_home(Path::new("game"), Path::new("/tmp")).is_err());
        assert!(bundled_home(Path::new("/game"), Path::new("relative")).is_err());
    }
}
