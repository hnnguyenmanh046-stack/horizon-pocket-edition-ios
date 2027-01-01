//! Early iOS Fabric input checks. Does not verify JARs, compatibility or start a VM.
use std::path::{Path, PathBuf};

fn file(path: &Path, label: &str) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(format!("{label} path is not absolute"));
    }
    let m = std::fs::metadata(path).map_err(|e| format!("{label} missing or unreadable: {e}"))?;
    if !m.is_file() || m.len() == 0 {
        return Err(format!("{label} is not a nonempty file"));
    }
    Ok(())
}
fn dir(path: &Path, label: &str) -> Result<(), String> {
    if !path.is_absolute() || !path.is_dir() {
        return Err(format!("{label} must be an absolute existing directory"));
    }
    Ok(())
}
pub(crate) fn check(
    version: &str,
    game: &Path,
    libraries: &[PathBuf],
    extra_mods: &[PathBuf],
    mods: &Path,
    game_dir: &Path,
) -> Result<(), String> {
    if version != "26.3" {
        return Err("this experimental iOS bridge currently targets Minecraft 26.3 only".into());
    }
    file(game, "game JAR")?;
    if libraries.is_empty() {
        return Err("game libraries missing".into());
    }
    for p in libraries {
        file(p, "game library")?;
    }
    for p in extra_mods {
        file(p, "additional mod JAR")?;
    }
    dir(mods, "mods folder")?;
    dir(game_dir, "game folder")?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_before_vm_without_assuming_compatibility() {
        let d = std::env::temp_dir().join(format!("hrz-fabric-preflight-{}", std::process::id()));
        std::fs::create_dir_all(d.join("mods")).unwrap();
        let g = d.join("game.jar");
        let l = d.join("lib.jar");
        std::fs::write(&g, b"test data not a real game").unwrap();
        std::fs::write(&l, b"test library").unwrap();
        assert!(
            check(
                "1.21.11",
                &g,
                std::slice::from_ref(&l),
                &[],
                &d.join("mods"),
                &d
            )
            .is_err()
        );
        assert!(check("26.3", &g, &[], &[], &d.join("mods"), &d).is_err());
        assert!(
            check(
                "26.3",
                &g,
                std::slice::from_ref(&l),
                &[d.join("missing.jar")],
                &d.join("mods"),
                &d
            )
            .is_err()
        );
        assert!(
            check(
                "26.3",
                &g,
                std::slice::from_ref(&l),
                &[],
                &d.join("missing"),
                &d
            )
            .is_err()
        );
        assert!(
            check(
                "26.3",
                &g,
                std::slice::from_ref(&l),
                &[],
                &d.join("mods"),
                &d
            )
            .is_ok()
        );
        std::fs::write(&l, b"").unwrap();
        assert!(check("26.3", &g, &[l], &[], &d.join("mods"), &d).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn refuses_relative_game() {
        assert!(
            check(
                "26.3",
                Path::new("relative.jar"),
                &[],
                &[],
                Path::new("/"),
                Path::new("/")
            )
            .is_err()
        );
    }
}
