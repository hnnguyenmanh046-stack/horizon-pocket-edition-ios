//! Experimental Java-mod management backend. No loader, no compatibility claim.
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;

const MAX_MODS: usize = 512;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ModEntry {
    /// Original UTF-8 .jar filename; never a path.
    pub name: String,
    /// A collision requires manual review; do not guess which copy to keep.
    pub state: ModState,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ModState { EnabledFile, DisabledFile, Conflict }
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ModList { pub entries: Vec<ModEntry>, pub truncated: bool }

/// Bounded, deterministic filename inventory. Enabled means file state, not loaded.
/// Non-UTF-8 names and symlinks are omitted; collision checking never follows symlinks.
pub(crate) fn list(dir: &Path) -> io::Result<ModList> {
    let meta = match fs::symlink_metadata(dir) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(ModList { entries: vec![], truncated: false }),
        Err(e) => return Err(e),
    };
    if !meta.file_type().is_dir() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "mod folder is not a real directory")); }
    let mut names = std::collections::BTreeSet::<String>::new();
    let mut truncated = false;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() { continue; }
        let os = entry.file_name();
        let Some(filename) = os.to_str() else { continue };
        let base = filename.strip_suffix(".disabled").unwrap_or(filename);
        if !Path::new(base).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("jar")) { continue; }
        if names.contains(base) { continue; }
        if names.len() < MAX_MODS { names.insert(base.to_owned()); }
        else {
            truncated = true;
            if names.last().is_some_and(|last| base < last.as_str()) {
                names.pop_last(); names.insert(base.to_owned());
            }
        }
    }
    let mut entries = Vec::with_capacity(names.len());
    for name in names {
        let active = dir.join(&name);
        let disabled = dir.join(format!("{name}.disabled"));
        // An unexpected symlink or directory at either name is treated as a conflict,
        // not followed or overwritten by the file-state switch.
        let a = fs::symlink_metadata(active).is_ok();
        let d = fs::symlink_metadata(disabled).is_ok();
        let state = match (a, d) {
            (true, true) => ModState::Conflict,
            (true, false) => ModState::EnabledFile,
            (false, true) => ModState::DisabledFile,
            // A concurrent deletion can invalidate the snapshot; omit it.
            (false, false) => continue,
        };
        entries.push(ModEntry { name, state });
    }
    Ok(ModList { entries, truncated })
}

/// Build a conservative filename snapshot for a future Fabric launch. This only checks
/// local file state: it does not validate JAR contents, compatibility, ownership, or start Fabric.
/// Reject a truncated list or any conflict rather than silently loading a partial/ambiguous set.
#[allow(dead_code)] // The actual Fabric/game lifecycle is not wired yet.
pub(crate) fn launch_candidates(dir: &Path) -> io::Result<Vec<std::path::PathBuf>> {
    // Inventory deliberately hides links and non-files. Startup must instead fail closed
    // when such an entry looks like a JAR, rather than silently report a partial set.
    match fs::read_dir(dir) {
        Ok(entries) => for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "non-UTF-8 entry in mod folder"))?;
            let base = name.strip_suffix(".disabled").unwrap_or(name);
            if Path::new(base).extension().is_some_and(|e| e.eq_ignore_ascii_case("jar")) && !entry.file_type()?.is_file() {
                return Err(io::Error::new(io::ErrorKind::InvalidData, format!("mod entry is not a regular file: {name}")));
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    }
    let inventory = list(dir)?;
    if inventory.truncated {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "too many mod files; refusing partial Fabric launch"));
    }
    let mut jars = Vec::new();
    for entry in inventory.entries {
        match entry.state {
            ModState::Conflict => return Err(io::Error::new(io::ErrorKind::InvalidData, format!("conflicting enabled/disabled mod: {}", entry.name))),
            ModState::DisabledFile => {},
            ModState::EnabledFile => {
                let path = dir.join(&entry.name);
                // Recheck because inventory and startup can race. This snapshot alone cannot
                // prevent subsequent changes; callers must handle concurrent edits explicitly.
                let m = fs::symlink_metadata(&path)?;
                if !m.file_type().is_file() || m.len() == 0 {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, format!("mod is not a nonempty regular file: {}", entry.name)));
                }
                jars.push(path);
            }
        }
    }
    Ok(jars)
}

/// The change is for the next restart; it does not start or stop a mod.
pub(crate) fn set_enabled(dir: &Path, name: &str, enabled: bool) -> io::Result<()> {
    super::java_mod_switch::set_enabled(dir, OsStr::new(name), enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("hrz-mod-manager-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p); fs::create_dir_all(&p).unwrap(); p
    }
    #[test]
    fn state_changes_and_collisions_are_visible_without_loading() {
        let p = dir("states"); fs::write(p.join("a.jar"), b"a").unwrap(); fs::write(p.join("b.JAR.disabled"), b"b").unwrap();
        assert_eq!(list(&p).unwrap().entries, vec![ModEntry{name:"a.jar".into(),state:ModState::EnabledFile},ModEntry{name:"b.JAR".into(),state:ModState::DisabledFile}]);
        set_enabled(&p,"a.jar",false).unwrap(); assert_eq!(fs::read(p.join("a.jar.disabled")).unwrap(), b"a");
        fs::write(p.join("b.JAR"), b"other").unwrap();
        assert_eq!(list(&p).unwrap().entries[1].state,ModState::Conflict);
        assert!(set_enabled(&p,"b.JAR",true).is_err());
        assert_eq!(fs::read(p.join("b.JAR")).unwrap(), b"other");
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn launch_snapshot_refuses_conflicts_and_empty_files() {
        let p = dir("launch");
        fs::write(p.join("enabled.jar"), b"jar").unwrap();
        fs::write(p.join("disabled.jar.disabled"), b"jar").unwrap();
        assert_eq!(launch_candidates(&p).unwrap(), vec![p.join("enabled.jar")]);
        fs::write(p.join("enabled.jar.disabled"), b"other").unwrap();
        assert!(launch_candidates(&p).is_err());
        fs::remove_file(p.join("enabled.jar.disabled")).unwrap();
        fs::write(p.join("enabled.jar"), b"").unwrap();
        assert!(launch_candidates(&p).is_err());
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn launch_snapshot_refuses_truncation() {
        let p = dir("launch-cap");
        for i in 0..=MAX_MODS { fs::write(p.join(format!("{i:04}.jar")), b"x").unwrap(); }
        assert!(launch_candidates(&p).is_err());
        fs::remove_dir_all(p).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn symlink_collisions_are_not_followed() {
        let p=dir("symlinks"); fs::write(p.join("x.jar"), b"data").unwrap();
        std::os::unix::fs::symlink(p.join("x.jar"),p.join("x.jar.disabled")).unwrap();
        assert_eq!(list(&p).unwrap().entries[0].state,ModState::Conflict);
        assert!(set_enabled(&p,"x.jar",false).is_err());
        assert!(launch_candidates(&p).is_err());
        fs::remove_file(p.join("x.jar.disabled")).unwrap();
        fs::remove_file(p.join("x.jar")).unwrap();
        std::os::unix::fs::symlink(p.join("missing"), p.join("link.jar")).unwrap();
        assert!(launch_candidates(&p).is_err());
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn bounded_deterministic_selection() {
        let p=dir("cap"); for i in 0..=MAX_MODS {fs::write(p.join(format!("{i:04}.jar")), b"").unwrap();}
        let got=list(&p).unwrap();assert!(got.truncated);assert_eq!(got.entries.len(),MAX_MODS);
        assert_eq!(got.entries.first().unwrap().name,"0000.jar");assert_eq!(got.entries.last().unwrap().name,"0511.jar");
        fs::remove_dir_all(p).unwrap();
    }
}
