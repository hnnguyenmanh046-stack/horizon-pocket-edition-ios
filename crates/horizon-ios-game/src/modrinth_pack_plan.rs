//! A conservative *manifest-only* plan for a future .mrpack installer.
//! No ZIP extraction, network downloads, profile isolation, or file writes occur here.
//! The archive must separately be checked for overrides and unsafe/duplicate ZIP entries.
use serde_json::Value;
use std::collections::HashSet;

const MAX_MANIFEST: usize = 2 * 1024 * 1024;
const MAX_FILES: usize = 1024;
const MAX_TOTAL: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PackFile {
    /// The intended Horizon folder and filename, not an absolute path.
    pub folder: &'static str,
    pub filename: String,
    pub url: String,
    pub sha512: String,
    pub size: u64,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PackPlan { pub files: Vec<PackFile>, pub optional_skipped: usize, pub unsupported_skipped: usize }

/// Build a plan only for the exact Minecraft/Fabric versions in the caller's runtime.
/// This is deliberately more restrictive than the .mrpack specification: third-party URLs,
/// arbitrary file paths, other loaders and unknown fields affecting loader selection are refused.
pub(crate) fn plan_manifest(body: &[u8], game: &str, loader: &str) -> Result<PackPlan, &'static str> {
    if body.len() > MAX_MANIFEST { return Err("modpack manifest too large"); }
    let data: Value = serde_json::from_slice(body).map_err(|_| "invalid modpack manifest")?;
    if data.get("formatVersion").and_then(Value::as_u64) != Some(1) || data.get("game").and_then(Value::as_str) != Some("minecraft") {
        return Err("unsupported modpack format");
    }
    let deps=data.get("dependencies").and_then(Value::as_object).ok_or("missing modpack dependencies")?;
    if deps.len()!=2 || deps.get("minecraft").and_then(Value::as_str)!=Some(game)
        || deps.get("fabric-loader").and_then(Value::as_str)!=Some(loader) {
        return Err("modpack game or Fabric loader version mismatch");
    }
    let list=data.get("files").and_then(Value::as_array).ok_or("missing modpack files")?;
    if list.len()>MAX_FILES { return Err("too many modpack files"); }
    let mut result=PackPlan { files:Vec::new(), optional_skipped:0, unsupported_skipped:0 };
    let mut unique=HashSet::new(); let mut total=0u64;
    for entry in list {
        let env=match entry.get("env") {
            None => "required",
            Some(v) => v.get("client").and_then(Value::as_str).ok_or("invalid client environment")?,
        };
        match env {
            "unsupported" => { result.unsupported_skipped+=1; continue; },
            "optional" => { result.optional_skipped+=1; continue; },
            "required" => {}, _ => return Err("unknown client environment"),
        }
        let path=entry.get("path").and_then(Value::as_str).ok_or("missing file path")?;
        let (prefix,filename)=path.split_once('/').ok_or("unsupported file path")?;
        if filename.is_empty() || filename.len()>180 || filename.starts_with('.')
            || filename.chars().any(|c| c.is_control() || matches!(c,'/'|'\\'|':')) {
            return Err("unsafe file name");
        }
        let (folder,extension,limit)=match prefix {
            "mods" => ("mods-java", ".jar", 64*1024*1024),
            "resourcepacks" => ("resourcepacks", ".zip", 512*1024*1024),
            "shaderpacks" => ("shaderpacks", ".zip", 512*1024*1024),
            _ => return Err("unsupported modpack file location"),
        };
        if !filename.to_ascii_lowercase().ends_with(extension) { return Err("unsupported modpack file type"); }
        if !unique.insert(format!("{folder}/{}",filename.to_lowercase())) { return Err("duplicate modpack destination"); }
        let size=entry.get("fileSize").and_then(Value::as_u64).filter(|n| *n>0 && *n<=limit).ok_or("invalid modpack file size")?;
        total=total.checked_add(size).filter(|n| *n<=MAX_TOTAL).ok_or("modpack too large")?;
        let sha=entry.pointer("/hashes/sha512").and_then(Value::as_str)
            .filter(|v|v.len()==128 && v.bytes().all(|b|b.is_ascii_hexdigit())).ok_or("missing modpack SHA-512")?;
        let downloads=entry.get("downloads").and_then(Value::as_array).ok_or("missing modpack download URLs")?;
        if downloads.len()>16 { return Err("too many download URLs"); }
        let url=downloads.iter().filter_map(Value::as_str).find(|url| url.starts_with("https://cdn.modrinth.com/data/")
            && url.len()<=2048 && !url.chars().any(char::is_control)).ok_or("no trusted Modrinth download URL")?;
        result.files.push(PackFile {folder,filename:filename.into(),url:url.into(),sha512:sha.to_ascii_lowercase(),size});
    }
    Ok(result)
}

#[cfg(test)] mod tests {
    use super::*; use serde_json::json;
    fn sample()->Value {json!({"formatVersion":1,"game":"minecraft","dependencies":{"minecraft":"26.3","fabric-loader":"0.20.1"},"files":[{
        "path":"mods/example.jar","hashes":{"sha512":"a".repeat(128)},"downloads":["https://cdn.modrinth.com/data/abc/file.jar"],"fileSize":12
    }]})}
    fn plan(v:&Value)->Result<PackPlan,&'static str>{plan_manifest(v.to_string().as_bytes(),"26.3","0.20.1")}
    #[test] fn required_java_file_routes_to_horizon_directory() {
        let p=plan(&sample()).unwrap(); assert_eq!(p.files.len(),1); assert_eq!(p.files[0].folder,"mods-java"); assert_eq!(p.files[0].filename,"example.jar");
    }
    #[test] fn optional_and_unsupported_are_not_silently_installed() {
        let mut v=sample(); let mut item=v["files"][0].clone();item["env"]=json!({"client":"optional","server":"required"});v["files"].as_array_mut().unwrap().push(item);
        let mut item=v["files"][0].clone();item["env"]=json!({"client":"unsupported"});v["files"].as_array_mut().unwrap().push(item);
        let p=plan(&v).unwrap();assert_eq!(p.files.len(),1);assert_eq!(p.optional_skipped,1);assert_eq!(p.unsupported_skipped,1);
    }
    #[test] fn wrong_loader_version_or_extra_loader_refused() {
        let mut v=sample();v["dependencies"]["fabric-loader"]=json!("0.15.0");assert!(plan(&v).is_err());
        let mut v=sample();v["dependencies"]["forge"]=json!("10");assert!(plan(&v).is_err());
    }
    #[test] fn unsafe_paths_hashes_and_urls_refused() {
        for path in ["../mods/x.jar", "mods/../../x.jar", "mods/.hidden.jar", "config/example.toml", "mods/x.zip", "mods/a\\b.jar"] {
            let mut v=sample();v["files"][0]["path"]=json!(path);assert!(plan(&v).is_err(),"{path}");
        }
        let mut v=sample();v["files"][0]["hashes"]["sha512"]=json!("abc");assert!(plan(&v).is_err());
        let mut v=sample();v["files"][0]["downloads"]=json!(["https://evil.example/a.jar"]);assert!(plan(&v).is_err());
    }
    #[test] fn duplicate_destination_is_refused_even_with_case_difference() {
        let mut v=sample();let mut other=v["files"][0].clone();other["path"]=json!("mods/EXAMPLE.jar");v["files"].as_array_mut().unwrap().push(other);assert!(plan(&v).is_err());
    }
    #[test] fn excessive_size_and_bad_environment_refused() {
        let mut v=sample();v["files"][0]["fileSize"]=json!(64*1024*1024+1);assert!(plan(&v).is_err());
        let mut v=sample();v["files"][0]["env"]=json!({"client":"bad"});assert!(plan(&v).is_err());
        assert!(plan_manifest(&vec![b' ';MAX_MANIFEST+1],"26.3","0.20.1").is_err());
    }
}
