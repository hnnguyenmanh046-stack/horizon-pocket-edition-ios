//! Experimental Java-mod inventory only. It does not start a VM or load a mod.
use std::fs;
use std::io;
use std::path::Path;

const MAX_ENTRIES: usize = 512;

#[derive(Debug, PartialEq, Eq)]
pub struct Inventory {
    pub jar_names: Vec<String>,
    pub truncated: bool,
}

/// Inspect regular JAR files only, without following links. A missing folder means an empty list.
pub fn inventory(dir: &Path) -> io::Result<Inventory> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(Inventory {
                jar_names: vec![],
                truncated: false,
            });
        }
        Err(e) => return Err(e),
    };
    // Keep the lexicographically first entries regardless of filesystem order;
    // bound memory even when the folder contains many JARs.
    let mut names = std::collections::BinaryHeap::new();
    let mut truncated = false;
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("jar"))
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if names.len() < MAX_ENTRIES {
            names.push(name);
        } else {
            truncated = true;
            if names.peek().is_some_and(|largest| &name < largest) {
                names.pop();
                names.push(name);
            }
        }
    }
    Ok(Inventory {
        jar_names: names.into_sorted_vec(),
        truncated,
    })
}

/// List disabled JARs for diagnostics. These names cannot be loaded as enabled mods.
/// The list is bounded independently from the enabled inventory and never follows links.
pub fn disabled_inventory(dir: &Path) -> io::Result<Inventory> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Inventory { jar_names: vec![], truncated: false });
        }
        Err(error) => return Err(error),
    };
    let mut names = std::collections::BinaryHeap::new();
    let mut truncated = false;
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_file() { continue; }
        let name = entry.file_name();
        // The switch appends the exact ASCII suffix; preserve the original JAR spelling.
        let Some(name) = name.to_str() else { continue };
        let Some(base) = name.strip_suffix(".disabled") else { continue };
        if !Path::new(base).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("jar")) {
            continue;
        }
        let name = name.to_owned();
        if names.len() < MAX_ENTRIES { names.push(name); }
        else {
            truncated = true;
            if names.peek().is_some_and(|largest| &name < largest) {
                names.pop(); names.push(name);
            }
        }
    }
    Ok(Inventory { jar_names: names.into_sorted_vec(), truncated })
}

/// Prepare the user-visible import folder for an opt-in diagnostic build.
/// Never replace an existing file or follow a symlink in place of the final folder.
pub fn prepare_mod_folder(home: &Path) -> io::Result<std::path::PathBuf> {
    let dir = home.join("mods-java");
    match fs::create_dir(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let meta = fs::symlink_metadata(&dir)?;
    if !meta.file_type().is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mods-java is not a real directory",
        ));
    }
    Ok(dir)
}

/// Filename-only logging; no file contents, full paths, account state or tokens.
/// Escaping prevents crafted filenames from forging new log entries.
pub fn report(home: &Path) {
    let dir = match prepare_mod_folder(home) {
        Ok(dir) => dir,
        Err(error) => {
            eprintln!(
                "[java-mods] could not prepare mods-java folder ({:?}); JVM not started",
                error.kind()
            );
            return;
        }
    };
    match inventory(&dir) {
        Ok(inventory) => {
            eprintln!(
                "[java-mods] experimental inventory: {} JAR(s) found{}; JVM/loader not connected, none loaded",
                inventory.jar_names.len(),
                if inventory.truncated {
                    "+ (truncated)"
                } else {
                    ""
                }
            );
            for name in inventory.jar_names {
                eprintln!("[java-mods] found, NOT LOADED: {}", name.escape_debug());
            }
        }
        Err(error) => eprintln!(
            "[java-mods] inventory failed ({:?}); no compatibility conclusion",
            error.kind()
        ),
    }
    match disabled_inventory(&dir) {
        Ok(disabled) => {
            eprintln!("[java-mods] {} disabled JAR(s){}; none loaded",
                disabled.jar_names.len(), if disabled.truncated { "+ (truncated)" } else { "" });
            for name in disabled.jar_names {
                eprintln!("[java-mods] disabled, NOT LOADED: {}", name.escape_debug());
            }
        }
        Err(error) => eprintln!("[java-mods] disabled inventory failed ({:?})", error.kind()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("hrz-java-inventory-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn prepare_creates_directory_and_preserves_existing_jars() {
        let d = dir("prepare");
        let mods = prepare_mod_folder(&d).unwrap();
        fs::write(mods.join("sample.jar"), b"preserve").unwrap();
        assert_eq!(prepare_mod_folder(&d).unwrap(), mods);
        assert_eq!(fs::read(mods.join("sample.jar")).unwrap(), b"preserve");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn prepare_rejects_non_directory() {
        let d = dir("file");
        fs::write(d.join("mods-java"), b"keep").unwrap();
        assert_eq!(
            prepare_mod_folder(&d).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(fs::read(d.join("mods-java")).unwrap(), b"keep");
        fs::remove_dir_all(d).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn prepare_rejects_symlink() {
        let d = dir("link");
        fs::create_dir(d.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(d.join("elsewhere"), d.join("mods-java")).unwrap();
        assert_eq!(
            prepare_mod_folder(&d).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn missing_is_empty() {
        let d = dir("missing");
        assert_eq!(inventory(&d.join("missing")).unwrap().jar_names.len(), 0);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn only_regular_jars_and_sorted() {
        let d = dir("sort");
        fs::write(d.join("b.JAR"), b"").unwrap();
        fs::write(d.join("a.jar"), b"").unwrap();
        fs::write(d.join("c.jar.disabled"), b"").unwrap();
        fs::create_dir(d.join("directory.jar")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.join("a.jar"), d.join("symlink.jar")).unwrap();
        assert_eq!(inventory(&d).unwrap().jar_names, vec!["a.jar", "b.JAR"]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn capped_inventory() {
        let d = dir("cap");
        for i in 0..=MAX_ENTRIES {
            fs::write(d.join(format!("{i}.jar")), b"").unwrap();
        }
        let got = inventory(&d).unwrap();
        assert_eq!(got.jar_names.len(), MAX_ENTRIES);
        assert!(got.truncated);
        let mut expected: Vec<_> = (0..=MAX_ENTRIES).map(|i| format!("{i}.jar")).collect();
        expected.sort_unstable();
        expected.truncate(MAX_ENTRIES);
        assert_eq!(got.jar_names, expected);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn disabled_inventory_lists_only_disabled_regular_jars() {
        let d = dir("disabled");
        fs::write(d.join("b.JAR.disabled"), b"x").unwrap();
        fs::write(d.join("a.jar.disabled"), b"x").unwrap();
        fs::write(d.join("a.jar"), b"active collision").unwrap();
        fs::write(d.join("other.zip.disabled"), b"x").unwrap();
        fs::write(d.join("other.jar.DISABLED"), b"x").unwrap();
        fs::create_dir(d.join("dir.jar.disabled")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.join("a.jar"), d.join("link.jar.disabled")).unwrap();
        assert_eq!(disabled_inventory(&d).unwrap().jar_names,
            vec!["a.jar.disabled", "b.JAR.disabled"]);
        assert_eq!(inventory(&d).unwrap().jar_names, vec!["a.jar"]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn disabled_inventory_is_bounded_and_sorted() {
        let d = dir("disabled-cap");
        for i in 0..=MAX_ENTRIES { fs::write(d.join(format!("{i}.jar.disabled")), b"").unwrap(); }
        let got = disabled_inventory(&d).unwrap();
        let mut expected: Vec<_> = (0..=MAX_ENTRIES).map(|i| format!("{i}.jar.disabled")).collect();
        expected.sort_unstable(); expected.truncate(MAX_ENTRIES);
        assert!(got.truncated); assert_eq!(got.jar_names, expected);
        fs::remove_dir_all(d).unwrap();
    }

}
