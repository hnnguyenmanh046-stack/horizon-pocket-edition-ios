//! Reading mods before Fabric does: each jar's `fabric.mod.json`, its nested jars
//! (`jars`), access widener and mixin configs, entrypoints, and `depends`/`breaks`
//! against what this run provides (Minecraft 26.3, this Java, Fabric Loader, Fabric
//! API's modules and the other mods in the folder).
//!
//! This is a preflight, not Fabric Loader: it explains, per jar, why a mod would not
//! load (missing dependency, version outside the predicate, broken by a present mod,
//! duplicate id, unreadable jar) before the JVM starts, and marks jars too heavy for
//! a 4 GB phone. Fabric itself still decides at boot; the boot result is merged into
//! the same status by the caller.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Jars over this size are marked heavy for low-memory phones (step: ~15k classes of
/// libraries, entities or render hooks in one jar). Ids below are heavy at any size.
pub const HEAVY_JAR_BYTES: u64 = 12 * 1024 * 1024;
const HEAVY_IDS: &[&str] = &[
    "sodium",
    "lithium",
    "ferritecore",
    "krypton",
    "entityculling",
    "immediatelyfast",
    "modernfix",
    "vmp",
    "spark",
];

/// The libraries mods commonly depend on, by mod id: display name when known.
pub fn known_library(id: &str) -> Option<&'static str> {
    match id {
        "minecraft" => Some("Minecraft"),
        "java" => Some("Java"),
        "fabricloader" => Some("Fabric Loader"),
        "fabric-api" => Some("Fabric API"),
        "cloth-config" | "cloth-config2" => Some("Cloth Config"),
        "modmenu" => Some("Mod Menu"),
        "architectury" => Some("Architectury API"),
        "fabric-language-kotlin" => Some("Fabric Language Kotlin"),
        "mixinextras" => Some("MixinExtras"),
        "geckolib" => Some("GeckoLib"),
        _ if id.starts_with("fabric-") => Some("Fabric API"),
        _ => None,
    }
}

/// One mod as its `fabric.mod.json` declares it (nested jars expanded one level of ids).
#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub id: String,
    pub name: String,
    pub version: String,
    pub environment: String,
    /// `main`, `client`, `server` entrypoint class names, in declaration order.
    pub entrypoints: Vec<(String, String)>,
    /// Access widener path from `accessWidener`, when declared.
    pub access_widener: Option<String>,
    /// Mixin config file names from `mixins`.
    pub mixin_configs: Vec<String>,
    /// Nested jar entry paths (`META-INF/jars/...`) from `jars`.
    pub nested_jars: Vec<String>,
    /// Mod ids and versions carried by those nested jars.
    pub nested_mods: Vec<(String, String)>,
    pub depends: Vec<(String, String)>,
    pub breaks: Vec<(String, String)>,
}

/// Why a jar would not load, in the words the launcher shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Nothing against it: Fabric may load it.
    Ready,
    /// The jar is not a readable mod jar (bad zip, no or broken `fabric.mod.json`).
    InvalidJar(String),
    /// A `depends` id is not provided by this run at all.
    MissingDependency { id: String, predicate: String },
    /// A `depends` id is present but its version is outside the predicate.
    UnsatisfiedVersion { id: String, predicate: String, found: String },
    /// A `breaks` entry matches a mod this run provides.
    BrokenBy { id: String, predicate: String },
    /// Another jar already provides this mod id.
    DuplicateId(String),
}

impl Status {
    pub fn reason(&self) -> String {
        match self {
            Status::Ready => String::new(),
            Status::InvalidJar(why) => format!("không đọc được như mod: {why}"),
            Status::MissingDependency { id, predicate } => {
                let lib = known_library(id).map(|n| format!(" ({n})")).unwrap_or_default();
                if predicate.is_empty() || predicate == "*" {
                    format!("thiếu phụ thuộc {id}{lib}")
                } else {
                    format!("thiếu phụ thuộc {id}{lib} phiên bản {predicate}")
                }
            }
            Status::UnsatisfiedVersion { id, predicate, found } => {
                format!("{id} có bản {found}, cần {predicate}")
            }
            Status::BrokenBy { id, predicate } => {
                if predicate.is_empty() || predicate == "*" {
                    format!("xung đột với {id}")
                } else {
                    format!("xung đột với {id} ({predicate})")
                }
            }
            Status::DuplicateId(id) => format!("trùng mã mod {id} với JAR khác"),
        }
    }
    pub fn code(&self) -> &'static str {
        match self {
            Status::Ready => "ready",
            Status::InvalidJar(_) => "invalid-jar",
            Status::MissingDependency { .. } => "missing-dependency",
            Status::UnsatisfiedVersion { .. } => "wrong-version",
            Status::BrokenBy { .. } => "broken-by",
            Status::DuplicateId(_) => "duplicate-id",
        }
    }
}

/// One jar's preflight result.
#[derive(Clone, Debug)]
pub struct Scan {
    /// Jar file name (never a path).
    pub file: String,
    pub meta: Option<Meta>,
    pub status: Status,
    /// Too heavy for a 4 GB phone: oversized jar or a known heavy mod.
    pub heavy: bool,
    pub jar_bytes: u64,
}

impl Scan {
    pub fn id(&self) -> Option<&str> {
        self.meta.as_ref().map(|m| m.id.as_str())
    }
    pub fn reason(&self) -> String {
        self.status.reason()
    }
}

/// The mod ids this run provides before any mods-java jar: the game, the JVM, Fabric
/// Loader, and Fabric API's module jars (`add_mods`: nested jars inside Fabric API).
pub fn provided_basics(game_version: &str) -> Vec<(String, String)> {
    let loader = list_loader_version();
    vec![
        ("minecraft".into(), game_version.into()),
        ("java".into(), crate::JAVA_MAJOR.to_string()),
        ("fabricloader".into(), loader),
    ]
}

fn list_loader_version() -> String {
    crate::libs::list()
        .first()
        .map(|lib| {
            lib.file
                .strip_prefix("fabric-loader-")
                .and_then(|rest| rest.strip_suffix(".jar"))
                .unwrap_or(lib.file)
                .to_string()
        })
        .unwrap_or_default()
}

/// Ids and versions provided by one jar's nested jars (Fabric API's modules).
pub fn nested_provided(jar: &Path) -> Vec<(String, String)> {
    let Ok(bytes) = std::fs::read(jar) else {
        return Vec::new();
    };
    nested_in_zip(&bytes).unwrap_or_default()
}

fn nested_in_zip(bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        if !name.starts_with("META-INF/jars/") || !name.ends_with(".jar") {
            continue;
        }
        let mut inner = Vec::new();
        entry.read_to_end(&mut inner).map_err(|e| e.to_string())?;
        if let Ok(meta) = read_meta(&inner) {
            out.push((meta.id, meta.version));
        }
    }
    Ok(out)
}

/// Parses one jar's `fabric.mod.json` (and the ids of its nested jars).
pub fn read_meta(jar_bytes: &[u8]) -> Result<Meta, String> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(jar_bytes)).map_err(|e| e.to_string())?;
    let text = {
        let mut entry = archive
            .by_name("fabric.mod.json")
            .map_err(|_| "không có fabric.mod.json".to_string())?;
        let mut text = String::new();
        entry
            .read_to_string(&mut text)
            .map_err(|e| format!("fabric.mod.json không đọc được: {e}"))?;
        text
    };
    // Fabric's lenient Gson reader accepts raw line breaks and tabs inside quoted
    // strings; some ETF 7.2.x metadata ships them in its description. Normalize that whitespace
    // before serde_json's strict parse, while leaving every other control byte
    // (and all other malformed JSON) rejected.
    let normalized = text.replace(['\n', '\r', '\t'], " ");
    let value: serde_json::Value = serde_json::from_str(&normalized)
        .map_err(|e| format!("fabric.mod.json hỏng: {e}"))?;
    let obj = value
        .as_object()
        .ok_or_else(|| "fabric.mod.json không phải một đối tượng".to_string())?;
    let strings = |key: &str| -> String {
        obj.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string()
    };
    let id = strings("id");
    if id.is_empty() {
        return Err("fabric.mod.json không có \"id\"".into());
    }
    let mut entrypoints = Vec::new();
    if let Some(table) = obj.get("entrypoints").and_then(|v| v.as_object()) {
        for (side, entries) in table {
            if let Some(list) = entries.as_array() {
                for entry in list {
                    let class = entry
                        .as_str()
                        .map(str::to_string)
                        .or_else(|| entry.get("value").and_then(|v| v.as_str()).map(str::to_string))
                        .unwrap_or_default();
                    if !class.is_empty() {
                        entrypoints.push((side.clone(), class));
                    }
                }
            }
        }
    }
    let mut mixin_configs = Vec::new();
    if let Some(list) = obj.get("mixins").and_then(|v| v.as_array()) {
        for entry in list {
            if let Some(config) = entry
                .as_str()
                .map(str::to_string)
                .or_else(|| entry.get("config").and_then(|v| v.as_str()).map(str::to_string))
            {
                mixin_configs.push(config);
            }
        }
    }
    let rule_list = |key: &str| -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Some(table) = obj.get(key).and_then(|v| v.as_object()) {
            for (id, predicate) in table {
                match predicate {
                    serde_json::Value::String(one) => out.push((id.clone(), one.clone())),
                    serde_json::Value::Array(many) => {
                        for one in many.iter().filter_map(|v| v.as_str()) {
                            // AND semantics: keep only the strictest-looking single
                            // predicate per id by joining; evaluation re-checks all.
                            out.push((id.clone(), one.to_string()));
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    };
    let mut nested_jars = Vec::new();
    if let Some(list) = obj.get("jars").and_then(|v| v.as_array()) {
        for entry in list {
            if let Some(file) = entry.get("file").and_then(|v| v.as_str()) {
                nested_jars.push(file.to_string());
            }
        }
    }
    let nested_mods = nested_in_zip(jar_bytes).unwrap_or_default();
    let access_widener = obj
        .get("accessWidener")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Ok(Meta {
        id,
        name: strings("name"),
        version: strings("version"),
        environment: strings("environment"),
        entrypoints,
        access_widener,
        mixin_configs,
        nested_jars,
        nested_mods,
        depends: rule_list("depends"),
        breaks: rule_list("breaks"),
    })
}

/// Scans `jars` against `provided` (id, version pairs this run offers besides the jars
/// themselves). Deterministic: jars are judged in file-name order.
pub fn scan_jars(jars: &[PathBuf], provided: &[(String, String)]) -> Vec<Scan> {
    let mut sorted: Vec<PathBuf> = jars.to_vec();
    sorted.sort_by_key(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned());

    // Every id any jar provides, first version winning (duplicates judged later).
    let mut present: BTreeMap<String, String> = BTreeMap::new();
    for (id, version) in provided {
        present.entry(id.clone()).or_insert_with(|| version.clone());
    }
    let mut metas: Vec<Option<Meta>> = Vec::with_capacity(sorted.len());
    let mut invalid: Vec<Option<String>> = Vec::with_capacity(sorted.len());
    for jar in &sorted {
        match std::fs::read(jar).map_err(|e| e.to_string()).and_then(|bytes| read_meta(&bytes)) {
            Ok(meta) => {
                present.entry(meta.id.clone()).or_insert_with(|| meta.version.clone());
                for (id, version) in &meta.nested_mods {
                    present.entry(id.clone()).or_insert_with(|| version.clone());
                }
                metas.push(Some(meta));
                invalid.push(None);
            }
            Err(why) => {
                metas.push(None);
                invalid.push(Some(why));
            }
        }
    }

    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::with_capacity(sorted.len());
    for (jar, (meta, why)) in sorted.iter().zip(metas.iter().zip(invalid.iter())) {
        let file = jar
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let jar_bytes = std::fs::metadata(jar).map(|m| m.len()).unwrap_or(0);
        let Some(meta) = meta else {
            out.push(Scan {
                file,
                meta: None,
                status: Status::InvalidJar(why.clone().unwrap_or_default()),
                heavy: jar_bytes > HEAVY_JAR_BYTES,
                jar_bytes,
            });
            continue;
        };
        let heavy = jar_bytes > HEAVY_JAR_BYTES || HEAVY_IDS.contains(&meta.id.as_str());
        let status = if !seen_ids.insert(meta.id.clone()) {
            Status::DuplicateId(meta.id.clone())
        } else if let Some((broken, predicate)) = meta
            .breaks
            .iter()
            .find(|(id, predicate)| present.get(id).is_some_and(|v| satisfies(v, predicate)))
        {
            Status::BrokenBy { id: broken.clone(), predicate: predicate.clone() }
        } else if let Some((missing, predicate)) = meta
            .depends
            .iter()
            .find(|(id, _)| !present.contains_key(id.as_str()))
        {
            Status::MissingDependency { id: missing.clone(), predicate: predicate.clone() }
        } else if let Some((id, predicate)) = meta.depends.iter().find(|(id, predicate)| {
            present.get(id).is_some_and(|v| !satisfies(v, predicate))
        }) {
            Status::UnsatisfiedVersion {
                id: id.clone(),
                predicate: predicate.clone(),
                found: present.get(id).cloned().unwrap_or_default(),
            }
        } else {
            Status::Ready
        };
        out.push(Scan { file, meta: Some(meta.clone()), status, heavy, jar_bytes });
    }
    out
}

/// Scans a mods folder ([`crate::jars`]) with the standard provided set plus the given
/// extra mod jars' nested modules (Fabric API).
pub fn scan_dir(dir: &Path, add_mods: &[PathBuf]) -> Vec<Scan> {
    let mut provided = provided_basics("26.3");
    for jar in add_mods {
        provided.extend(nested_provided(jar));
        if let Ok(bytes) = std::fs::read(jar) {
            if let Ok(meta) = read_meta(&bytes) {
                provided.push((meta.id, meta.version));
            }
        }
    }
    scan_jars(&crate::jars(dir), &provided)
}

/// Compares two versions: dotted numeric core, then prerelease flags (`-alpha`),
/// ignoring `+build`. Segments that are not numbers compare as strings.
pub fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let split = |v: &str| -> (Vec<String>, Option<String>) {
        let no_build = v.split('+').next().unwrap_or(v);
        match no_build.split_once('-') {
            Some((core, pre)) => (
                core.split('.').map(str::to_string).collect(),
                Some(pre.to_string()),
            ),
            None => (no_build.split('.').map(str::to_string).collect(), None),
        }
    };
    let (ac, ap) = split(a);
    let (bc, bp) = split(b);
    for i in 0..ac.len().max(bc.len()) {
        let (x, y) = (ac.get(i).map(String::as_str), bc.get(i).map(String::as_str));
        let ord = match (x, y) {
            (None, None) => Ordering::Equal,
            // Trailing zero segments do not change the version (1.0 == 1.0.0).
            (None, Some(y)) => {
                if y.parse::<u64>().map_or(false, |n| n == 0) {
                    Ordering::Equal
                } else {
                    Ordering::Less
                }
            }
            (Some(x), None) => {
                if x.parse::<u64>().map_or(false, |n| n == 0) {
                    Ordering::Equal
                } else {
                    Ordering::Greater
                }
            }
            (Some(x), Some(y)) => {
                let (xn, yn) = (x.parse::<u64>(), y.parse::<u64>());
                match (xn, yn) {
                    (Ok(xn), Ok(yn)) => xn.cmp(&yn),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    _ => x.cmp(y),
                }
            }
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    match (ap, bp) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            let xs: Vec<&str> = x.split('.').collect();
            let ys: Vec<&str> = y.split('.').collect();
            for i in 0..xs.len().max(ys.len()) {
                let ord = match (xs.get(i), ys.get(i)) {
                    (None, None) => Ordering::Equal,
                    (None, Some(_)) => Ordering::Less,
                    (Some(_), None) => Ordering::Greater,
                    (Some(x), Some(y)) => match (x.parse::<u64>(), y.parse::<u64>()) {
                        (Ok(a), Ok(b)) => a.cmp(&b),
                        (Ok(_), Err(_)) => Ordering::Less,
                        (Err(_), Ok(_)) => Ordering::Greater,
                        _ => x.cmp(y),
                    },
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            Ordering::Equal
        }
    }
}

/// Does `version` satisfy a Fabric version predicate? Supports `*`, exact versions,
/// `>=`/`>`/`<=`/`<`/`=`/`!=`, `~` (compatible) and `^` (caret), wildcard segments
/// (`1.2.x`), space-separated AND terms and `||` OR groups.
pub fn satisfies(version: &str, predicate: &str) -> bool {
    let predicate = predicate.trim();
    if predicate.is_empty() || predicate == "*" {
        return true;
    }
    predicate.split("||").any(|group| {
        group
            .split_whitespace()
            .all(|term| satisfies_term(version, term))
    })
}

/// The numeric core of a version: before any `+build` and `-prerelease`.
fn version_core(v: &str) -> &str {
    v.split('+').next().unwrap_or(v).split('-').next().unwrap_or(v)
}

fn wildcard_match(version: &str, pattern: &str) -> Option<bool> {
    if !pattern.contains(['x', 'X', '*']) {
        return None;
    }
    let have: Vec<&str> = version_core(version).split('.').collect();
    let want: Vec<&str> = version_core(pattern).split('.').collect();
    if have.len() < want.len() {
        return Some(false);
    }
    Some(
        want.iter().zip(have.iter()).all(|(w, h)| {
            *w == "x" || *w == "X" || *w == "*" || w == h || {
                let (wn, hn) = (w.parse::<u64>(), h.parse::<u64>());
                matches!((wn, hn), (Ok(a), Ok(b)) if a == b)
            }
        }),
    )
}

fn satisfies_term(version: &str, term: &str) -> bool {
    use std::cmp::Ordering;
    for (op, op_str) in [
        (">=", ">="),
        ("<=", "<="),
        ("!=", "!="),
        (">", ">"),
        ("<", "<"),
        ("=", "="),
        ("~", "~"),
        ("^", "^"),
    ] {
        if let Some(rest) = term.strip_prefix(op_str) {
            let rest = rest.trim();
            let ord = compare(version, rest);
            return match op {
                ">=" => ord != Ordering::Less,
                "<=" => ord != Ordering::Greater,
                "!=" => ord != Ordering::Equal,
                ">" => ord == Ordering::Greater,
                "<" => ord == Ordering::Less,
                "=" => ord == Ordering::Equal,
                "~" => {
                    // Compatible: at least the version, below the next minor.
                    let upper = bump(rest, false);
                    ord != Ordering::Less && compare(version, &upper) == Ordering::Less
                }
                "^" => {
                    let upper = bump(rest, true);
                    ord != Ordering::Less && compare(version, &upper) == Ordering::Less
                }
                _ => unreachable!(),
            };
        }
    }
    if let Some(wild) = wildcard_match(version, term) {
        return wild;
    }
    compare(version, term) == Ordering::Equal
}

/// The first version NOT in a `~` (minor bump) or `^` (major bump) range.
fn bump(version: &str, major: bool) -> String {
    let core = version.split('+').next().unwrap_or(version).split('-').next().unwrap_or(version);
    let mut parts: Vec<u64> = core.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    while parts.len() < 3 {
        parts.push(0);
    }
    if major {
        // ^0.x stays within 0.x in strict semver; Fabric mods are all >= 0.x, so use
        // the common pre-1.0 rule: bump the first non-zero segment.
        let at = parts.iter().position(|&n| n != 0).unwrap_or(0);
        parts[at] += 1;
        for p in parts.iter_mut().skip(at + 1) {
            *p = 0;
        }
    } else if parts.len() > 1 {
        parts[1] += 1;
        for p in parts.iter_mut().skip(2) {
            *p = 0;
        }
    } else {
        parts[0] += 1;
    }
    parts.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn version_predicates_cover_fabric_shapes() {
        use std::cmp::Ordering;
        assert_eq!(compare("1.2.3", "1.2.3"), Ordering::Equal);
        assert_eq!(compare("1.10.0", "1.2.3"), Ordering::Greater);
        assert_eq!(compare("0.165.0+26.3", "0.165.0+1.21"), Ordering::Equal);
        assert_eq!(compare("1.0.0-alpha", "1.0.0"), Ordering::Less);
        assert_eq!(compare("1.0", "1.0.0"), Ordering::Equal);
        assert!(satisfies("26.3", ">=26.3"));
        assert!(satisfies("26.3", "~26.3"));
        assert!(!satisfies("26.4", "~26.3"));
        assert!(satisfies("1.20.1", ">=1.20 <1.21"));
        assert!(!satisfies("1.21", ">=1.20 <1.21"));
        assert!(satisfies("2.5.0", "^2.0.0"));
        assert!(!satisfies("3.0.0", "^2.0.0"));
        assert!(satisfies("0.165.0", "^0.165.0"));
        assert!(!satisfies("0.166.0", "^0.165.0"));
        assert!(satisfies("1.2.9", "1.2.x"));
        assert!(!satisfies("1.3.0", "1.2.x"));
        assert!(satisfies("5.0.0", "1.x || >=5.0.0"));
        assert!(!satisfies("4.0.0", "1.x || >=5.0.0"));
        assert!(satisfies("0.20.1", "*"));
        assert!(satisfies("0.20.1", ""));
        assert!(!satisfies("1.0.0", "!=1.0.0"));
        assert!(satisfies("26.3", "26.3"));
    }

    fn jar(dir: &Path, name: &str, meta: &str, nested: &[(&str, &str)]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("fabric.mod.json", options).unwrap();
        zip.write_all(meta.as_bytes()).unwrap();
        zip.start_file("readme.txt", options).unwrap();
        zip.write_all(b"x").unwrap();
        for (inner_name, inner_meta) in nested {
            let mut inner = Vec::new();
            {
                let mut wz = zip::ZipWriter::new(std::io::Cursor::new(&mut inner));
                wz.start_file("fabric.mod.json", options).unwrap();
                wz.write_all(inner_meta.as_bytes()).unwrap();
                wz.finish().unwrap();
            }
            zip.start_file(format!("META-INF/jars/{inner_name}"), options).unwrap();
            zip.write_all(&inner).unwrap();
            let _ = inner_name;
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn scan_judges_depends_breaks_duplicates_and_nested() {
        let dir = std::env::temp_dir().join(format!("hrz-modload-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cloth = jar(
            &dir,
            "cloth.jar",
            r#"{"id":"cloth-config","version":"15.0.140","name":"Cloth Config","jars":[{"file":"META-INF/jars/cloth-inner.jar"}]}"#,
            &[("cloth-inner.jar", r#"{"id":"cloth-inner","version":"1.0"}"#)],
        );
        let needs_cloth = jar(
            &dir,
            "needs.jar",
            r#"{"id":"needscloth","version":"1.0","depends":{"minecraft":">=26.3","cloth-config":">=15"}}"#,
            &[],
        );
        let too_old = jar(
            &dir,
            "old.jar",
            r#"{"id":"oldmod","version":"1.0","depends":{"cloth-config":">=99"}}"#,
            &[],
        );
        let missing = jar(
            &dir,
            "missing.jar",
            r#"{"id":"missingmod","version":"1.0","depends":{"modmenu":"*"}}"#,
            &[],
        );
        let broken = jar(
            &dir,
            "broken.jar",
            r#"{"id":"brokenmod","version":"1.0","breaks":{"cloth-config":"*"}}"#,
            &[],
        );
        let dup = jar(&dir, "dup.jar", r#"{"id":"cloth-config","version":"1.0"}"#, &[]);
        let bad = dir.join("bad.jar");
        std::fs::write(&bad, b"not a zip").unwrap();
        let jars = vec![cloth, needs_cloth, too_old, missing, broken, dup, bad];
        let provided = provided_basics("26.3");
        let scans = scan_jars(&jars, &provided);
        let by_file: BTreeMap<&str, &Scan> =
            scans.iter().map(|s| (s.file.as_str(), s)).collect();
        assert_eq!(by_file["cloth.jar"].status, Status::Ready);
        assert_eq!(by_file["cloth.jar"].meta.as_ref().unwrap().nested_mods.len(), 1);
        assert_eq!(by_file["needs.jar"].status, Status::Ready);
        assert!(matches!(by_file["old.jar"].status, Status::UnsatisfiedVersion { .. }));
        assert!(matches!(by_file["missing.jar"].status, Status::MissingDependency { .. }));
        assert!(by_file["missing.jar"].reason().contains("Mod Menu"));
        assert!(matches!(by_file["broken.jar"].status, Status::BrokenBy { .. }));
        assert!(matches!(by_file["dup.jar"].status, Status::DuplicateId(_)));
        assert!(matches!(by_file["bad.jar"].status, Status::InvalidJar(_)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn meta_reads_entrypoints_mixins_and_access_widener() {
        let dir = std::env::temp_dir().join(format!("hrz-modload-meta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = jar(
            &dir,
            "meta.jar",
            r#"{"id":"m","version":"2.0","environment":"client","accessWidener":"m.accesswidener","mixins":["m.mixins.json",{"config":"m.client.json","environment":"client"}],"entrypoints":{"main":[{"value":"dev.m.Main"}],"client":["dev.m.Client"],"server":"dev.m.Server"}}"#,
            &[],
        );
        let bytes = std::fs::read(path).unwrap();
        let meta = read_meta(&bytes).unwrap();
        assert_eq!(meta.access_widener.as_deref(), Some("m.accesswidener"));
        assert_eq!(meta.mixin_configs, vec!["m.mixins.json", "m.client.json"]);
        assert!(meta.entrypoints.contains(&("main".into(), "dev.m.Main".into())));
        assert!(meta.entrypoints.contains(&("client".into(), "dev.m.Client".into())));
        // A bare string entrypoint is not valid Fabric JSON; it is skipped, not fatal.
        assert!(!meta.entrypoints.iter().any(|(_, c)| c == "dev.m.Server"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn meta_accepts_fabric_raw_line_breaks_but_not_other_controls() {
        let dir = std::env::temp_dir().join(format!("hrz-modload-lenient-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let etf = jar(
            &dir,
            "etf.jar",
            "{\"id\":\"entity_texture_features\",\"version\":\"7.2.11\",\"description\":\"Adds support for entity textures\nSupports OptiFine:\r\n - Random & Custom textures\tand emissive textures\",\"entrypoints\":{\"client\":[\"traben.entity_texture_features.ETFInit\"]}}",
            &[],
        );
        let meta = read_meta(&std::fs::read(etf).unwrap()).unwrap();
        assert_eq!(meta.id, "entity_texture_features");
        assert_eq!(meta.version, "7.2.11");
        assert!(meta.entrypoints.contains(&(
            "client".into(),
            "traben.entity_texture_features.ETFInit".into()
        )));

        let bad = jar(
            &dir,
            "bad-control.jar",
            "{\"id\":\"bad\",\"description\":\"not accepted: \u{1}\"}",
            &[],
        );
        let error = read_meta(&std::fs::read(bad).unwrap()).unwrap_err();
        assert!(error.contains("fabric.mod.json hỏng:"), "{error}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
