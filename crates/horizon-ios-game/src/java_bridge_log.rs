//! The Java bridge's own log and per-mod status, in the game folder's `logs/` (the app's
//! Documents, visible in Files): `java-bridge.log` (every bridge line, boot errors
//! included) and `java-mods-status.json` (one row per jar: what it is, whether Fabric
//! would load it and why not, whether the last boot loaded it). The launcher's
//! "Java mods" screen reads the status file; the toggle still only renames files.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static LOG_HOME: OnceLock<PathBuf> = OnceLock::new();
const MAX_LOG_BYTES: u64 = 1024 * 1024;

/// `logs/` under the game folder, keeping one rotated predecessor.
pub(crate) fn logs_dir(home: &Path) -> Option<PathBuf> {
    let dir = home.join("logs");
    std::fs::create_dir_all(&dir).ok()?;
    let meta = std::fs::symlink_metadata(&dir).ok()?;
    if !meta.file_type().is_dir() {
        return None;
    }
    Some(dir)
}

fn append_line(dir: &Path, line: &str) {
    let path = dir.join("java-bridge.log");
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > MAX_LOG_BYTES {
            let rotated = dir.join("java-bridge.log.1");
            let _ = std::fs::remove_file(&rotated);
            let _ = std::fs::rename(&path, &rotated);
        }
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(&path) {
        let _ = writeln!(file, "{line}");
    }
}

fn on_bridge_line(line: &str) {
    if let Some(home) = LOG_HOME.get() {
        if let Some(dir) = logs_dir(home) {
            append_line(&dir, line);
        }
    }
    log::info!("{line}");
}

/// Route every `Natives.log` bridge line into `logs/java-bridge.log` (and the game log).
/// Failures to prepare the folder only lose the file copy, never the boot.
/// The sink itself needs the bridge linked in (`java-fabric-experimental`); a
/// diagnostics-only build still gets the status file and scan lines.
pub(crate) fn init(home: &Path) {
    let _ = LOG_HOME.set(home.to_path_buf());
    match logs_dir(home) {
        Some(dir) => {
            append_line(&dir, &format!("--- bridge log opened (pid {}) ---", std::process::id()));
            #[cfg(feature = "java-fabric-experimental")]
            horizon_jvm::set_log_sink(Some(on_bridge_line));
            #[cfg(not(feature = "java-fabric-experimental"))]
            let _ = on_bridge_line as fn(&str);
        }
        None => log::warn!("Java bridge: cannot prepare logs folder; bridge log file unavailable"),
    }
}

/// One status line for the bridge log and the status file.
pub(crate) fn note(home: &Path, line: String) {
    if let Some(dir) = logs_dir(home) {
        append_line(&dir, &line);
    }
    log::info!("{line}");
}

fn status_path(home: &Path) -> Option<PathBuf> {
    logs_dir(home).map(|d| d.join("java-mods-status.json"))
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The pre-boot scan rewritten as the status file: one row per jar (id, name, version,
/// preflight state and reason, heavy mark). `loaded` is cleared: this boot has not run.
#[cfg(feature = "java-fabric-experimental")]
pub(crate) fn record_scan(home: &Path, scans: &[horizon_jvm::modload::Scan], phase: &str) {
    let mods: Vec<serde_json::Value> = scans
        .iter()
        .map(|scan| {
            let meta = scan.meta.as_ref();
            serde_json::json!({
                "file": scan.file,
                "id": meta.map(|m| m.id.clone()).unwrap_or_default(),
                "name": meta.map(|m| m.name.clone()).unwrap_or_default(),
                "version": meta.map(|m| m.version.clone()).unwrap_or_default(),
                "library": meta.and_then(|m| horizon_jvm::modload::known_library(&m.id)),
                "state": scan.status.code(),
                "reason": scan.reason(),
                "heavy": scan.heavy,
                "jarBytes": scan.jar_bytes,
                "loaded": false,
                "entrypoints": meta.map(|m| m.entrypoints.iter().map(|(side, class)| format!("{side}:{class}")).collect::<Vec<_>>()).unwrap_or_default(),
                "accessWidener": meta.and_then(|m| m.access_widener.clone()),
                "mixins": meta.map(|m| m.mixin_configs.clone()).unwrap_or_default(),
            })
        })
        .collect();
    write_status(home, serde_json::json!({
        "updated": now_secs(),
        "phase": phase,
        "fabricStatus": serde_json::Value::Null,
        "mods": mods,
    }));
    note(
        home,
        format!(
            "[java-bridge] scan ({phase}): {} jar(s), {} ready, {} rejected, {} heavy",
            scans.len(),
            scans.iter().filter(|s| s.status == horizon_jvm::modload::Status::Ready).count(),
            scans.iter().filter(|s| s.status != horizon_jvm::modload::Status::Ready).count(),
            scans.iter().filter(|s| s.heavy).count(),
        ),
    );
    for scan in scans {
        if scan.status != horizon_jvm::modload::Status::Ready {
            let id = scan.id().unwrap_or("?");
            note(home, format!("[java-bridge] {} ({id}): {}", scan.file, scan.reason()));
        }
    }
}

fn write_status(home: &Path, value: serde_json::Value) {
    let Some(path) = status_path(home) else { return };
    if let Ok(text) = serde_json::to_string_pretty(&value) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

fn read_status(home: &Path) -> Option<serde_json::Value> {
    let path = status_path(home)?;
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// After a boot attempt: mark which mod ids Fabric loaded, store its coarse status and
/// reason, and keep the stub-call report beside the log (`java-stub-calls.txt`, most
/// called first) when the JVM produced one.
pub(crate) fn record_boot(
    home: &Path,
    loaded_lines: &[String],
    fabric_status: &str,
    boot_error: Option<&str>,
    stub_report: Option<&str>,
) {
    let loaded_ids: std::collections::BTreeSet<String> = loaded_lines
        .iter()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_string)
        .collect();
    let mut value = read_status(home).unwrap_or_else(|| serde_json::json!({ "mods": [] }));
    if let Some(mods) = value.get_mut("mods").and_then(|m| m.as_array_mut()) {
        for entry in mods.iter_mut() {
            let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let loaded = loaded_ids.contains(&id);
            entry["loaded"] = serde_json::json!(loaded);
            if loaded {
                entry["state"] = serde_json::json!("loaded");
                entry["reason"] = serde_json::json!("");
            }
        }
    }
    value["updated"] = serde_json::json!(now_secs());
    value["fabricStatus"] = serde_json::json!(fabric_status);
    if let Some(error) = boot_error {
        value["bootError"] = serde_json::json!(error);
    }
    write_status(home, value);
    note(
        home,
        format!(
            "[java-bridge] boot: status={fabric_status}{}",
            boot_error.map(|e| format!(" error={e}")).unwrap_or_default()
        ),
    );
    note(home, format!("[java-bridge] Fabric loaded {} mod(s): {}", loaded_lines.len(), loaded_lines.join(", ")));
    if let Some(report) = stub_report {
        if let Some(dir) = logs_dir(home) {
            let path = dir.join("java-stub-calls.txt");
            if std::fs::write(&path, report).is_ok() {
                let calls: u64 = report
                    .lines()
                    .filter_map(|line| line.split('\t').next())
                    .filter_map(|n| n.trim().parse::<u64>().ok())
                    .sum();
                note(
                    home,
                    format!(
                        "[java-bridge] facade stubs: {} distinct calls, {calls} total (logs/java-stub-calls.txt)",
                        report.lines().filter(|l| !l.is_empty()).count()
                    ),
                );
            }
        }
    }
}

/// The stored status rows by jar file name, for the launcher screen.
pub(crate) fn read_rows(home: &Path) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut rows = std::collections::BTreeMap::new();
    if let Some(value) = read_status(home) {
        if let Some(mods) = value.get("mods").and_then(|m| m.as_array()) {
            for entry in mods {
                if let Some(file) = entry.get("file").and_then(|v| v.as_str()) {
                    rows.insert(file.to_string(), entry.clone());
                }
            }
        }
    }
    rows
}
