//! Building blocks for a future in-app Modrinth browser; not yet wired to UIKit or downloads.
//! A search result is not evidence that a project can run on the iOS bridge.
use serde_json::Value;
#[cfg(test)] use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind { Mod, Modpack, Shader, ResourcePack }
impl Kind {
    fn api_name(self) -> &'static str { match self {
        Self::Mod => "mod", Self::Modpack => "modpack", Self::Shader => "shader", Self::ResourcePack => "resourcepack",
    }}
    fn needs_loader(self) -> bool { matches!(self, Self::Mod | Self::Modpack) }
}

/// JSON value to pass as the API's `facets` query parameter. For mods and modpacks,
/// version and loader apply together; packs and shaders are not incorrectly filtered by Fabric.
pub(crate) fn facets(kind: Kind, version: &str) -> Result<String, &'static str> {
    if version.is_empty() || version.len() > 64 || !version.bytes().all(|c| c.is_ascii_alphanumeric() || b".-_+".contains(&c)) {
        return Err("invalid game version");
    }
    let mut parts = vec![vec![format!("project_type:{}", kind.api_name())], vec![format!("versions:{version}")]];
    if kind.needs_loader() { parts.push(vec!["categories:fabric".into()]); }
    serde_json::to_string(&parts).map_err(|_| "invalid facets")
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Project { pub id: String, pub title: String, pub description: String, pub author: String }

/// A bounded, non-HTML representation of results. The caller must cap the HTTP body
/// before parsing and display every string as text, never as executable markup.
pub(crate) fn parse_search(body: &[u8], kind: Kind) -> Result<Vec<Project>, &'static str> {
    if body.len() > 512 * 1024 { return Err("search response too large"); }
    let value: Value = serde_json::from_slice(body).map_err(|_| "invalid search response")?;
    let hits = value.get("hits").and_then(Value::as_array).ok_or("missing search results")?;
    if hits.len() > 100 { return Err("too many search results"); }
    let mut projects = Vec::new();
    for hit in hits {
        if hit.get("project_type").and_then(Value::as_str) != Some(kind.api_name()) { continue; }
        let text = |key: &str, max: usize| -> Option<String> {
            let s = hit.get(key)?.as_str()?;
            if s.is_empty() || s.chars().count() > max || s.chars().any(char::is_control) { return None; }
            Some(s.to_owned())
        };
        let Some(id) = text("project_id", 64) else { continue; };
        if !id.bytes().all(|b| b.is_ascii_alphanumeric()) { continue; }
        let (Some(title), Some(description), Some(author)) = (text("title", 256), text("description", 2048), text("author", 128)) else { continue; };
        projects.push(Project { id, title, description, author });
    }
    Ok(projects)
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn mod_filters_version_and_fabric() {
        let f: Value = serde_json::from_str(&facets(Kind::Mod, "26.3").unwrap()).unwrap();
        assert_eq!(f, json!([["project_type:mod"],["versions:26.3"],["categories:fabric"]]));
        assert!(facets(Kind::Mod, "26.3\"],[\"x").is_err());
    }
    #[test] fn shader_and_resource_pack_do_not_require_fabric() {
        for kind in [Kind::Shader, Kind::ResourcePack] {
            assert!(!facets(kind, "26.3").unwrap().contains("fabric"));
        }
        assert!(facets(Kind::Modpack, "26.3").unwrap().contains("fabric"));
    }
    #[test] fn skips_invalid_or_wrong_type_and_preserves_unicode() {
        let b = br#"{"hits":[{"project_id":"abc123","title":"Example","description":"safe","author":"test","project_type":"mod"},{"project_id":"../bad","title":"bad","description":"safe","author":"test","project_type":"mod"},{"project_id":"other","title":"wrong","description":"safe","author":"test","project_type":"shader"}]}"#;
        let p = parse_search(b,Kind::Mod).unwrap(); assert_eq!(p.len(),1);assert_eq!(p[0].id,"abc123");
        assert!(parse_search(&vec![b' '; 512*1024+1],Kind::Mod).is_err());
        assert!(parse_search(b"{}",Kind::Mod).is_err());
    }
}

/// A required dependency may pin a specific version, a project, or both. Keeping both
/// identifiers matters: choosing the latest project version must not override a pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RequiredDependency {
    pub project_id: Option<String>,
    pub version_id: Option<String>,
}

fn dependency_id(dep: &Value, key: &str) -> Result<Option<String>, &'static str> {
    match dep.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(id)) if !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric()) => Ok(Some(id.clone())),
        _ => Err("invalid dependency"),
    }
}

/// A candidate file is metadata only: callers must fetch and verify SHA-512 and size before import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileCandidate {
    pub filename: String,
    pub url: String,
    pub size: u64,
    pub sha512: String,
    /// Required dependencies must be resolved and confirmed before installation.
    pub required_dependencies: Vec<RequiredDependency>,
}

/// Choose a primary file only when its version explicitly supports this game and loader.
/// Dependencies without a usable project/version ID are refused rather than ignored.
pub(crate) fn select_version(body: &[u8], kind: Kind, game: &str) -> Result<FileCandidate, &'static str> {
    select_version_inner(body, kind, Some(game), None)
}

/// A user-selected version can target another game/loader. This validates the project
/// relationship and download metadata, not whether the file can run in this client.
pub(crate) fn select_explicit_version(body: &[u8], kind: Kind, project: &str, id: &str) -> Result<FileCandidate, &'static str> {
    if project.is_empty() || id.is_empty() || project.len() > 64 || id.len() > 64
        || !project.bytes().all(|b| b.is_ascii_alphanumeric()) || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("invalid project or version id");
    }
    select_version_inner(body, kind, None, Some((project, id)))
}

fn select_version_inner(body: &[u8], kind: Kind, game: Option<&str>, selected: Option<(&str, &str)>) -> Result<FileCandidate, &'static str> {
    if body.len() > 1024 * 1024 { return Err("version response too large"); }
    let versions: Value = serde_json::from_slice(body).map_err(|_| "invalid version response")?;
    let versions = versions.as_array().ok_or("invalid version list")?;
    if versions.len() > 1000 { return Err("too many versions"); }
    for version in versions {
        let includes = |key: &str, item: &str| version.get(key).and_then(Value::as_array)
            .is_some_and(|xs| xs.iter().any(|x| x.as_str() == Some(item)));
        if let Some((project, id)) = selected {
            if version.get("project_id").and_then(Value::as_str) != Some(project)
                || version.get("id").and_then(Value::as_str) != Some(id) { continue; }
        } else if game.is_none_or(|game| !includes("game_versions", game))
            || (kind.needs_loader() && !includes("loaders", "fabric")) { continue; }
        let files = version.get("files").and_then(Value::as_array).ok_or("missing files")?;
        if files.len() > 100 { return Err("too many files"); }
        let file = files.iter().find(|f| f.get("primary").and_then(Value::as_bool) == Some(true))
            .or_else(|| files.first()).ok_or("missing primary file")?;
        let filename = file.get("filename").and_then(Value::as_str).ok_or("missing filename")?;
        let ext = match kind { Kind::Mod => ".jar", Kind::Modpack => ".mrpack", _ => ".zip" };
        if filename.is_empty() || filename.len() > 180 || filename.starts_with('.') || !filename.to_ascii_lowercase().ends_with(ext)
            || filename.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':')) { return Err("unsafe filename"); }
        let url = file.get("url").and_then(Value::as_str).ok_or("missing URL")?;
        if !url.starts_with("https://cdn.modrinth.com/data/") || url.len() > 2048 || url.chars().any(char::is_control) { return Err("untrusted download URL"); }
        let size = file.get("size").and_then(Value::as_u64).filter(|n| *n > 0 && *n <= 512*1024*1024).ok_or("invalid file size")?;
        let hash = file.pointer("/hashes/sha512").and_then(Value::as_str).filter(|h| h.len()==128 && h.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("missing SHA-512")?;
        let deps = version.get("dependencies").and_then(Value::as_array).ok_or("missing dependencies")?;
        if deps.len() > 256 { return Err("too many dependencies"); }
        let mut required_dependencies = Vec::new();
        for dep in deps {
            match dep.get("dependency_type").and_then(Value::as_str) {
                Some("required") => {
                    let project_id = dependency_id(dep, "project_id")?;
                    let version_id = dependency_id(dep, "version_id")?;
                    if project_id.is_none() && version_id.is_none() { return Err("unresolved dependency"); }
                    required_dependencies.push(RequiredDependency { project_id, version_id });
                }
                Some("optional" | "embedded") => {},
                // Incompatible dependencies need an installed-mod conflict check first.
                Some("incompatible") => return Err("incompatible dependency needs conflict check"),
                _ => return Err("unknown dependency type"),
            }
        }
        return Ok(FileCandidate { filename: filename.into(), url: url.into(), size, sha512: hash.to_ascii_lowercase(), required_dependencies });
    }
    Err("no compatible version")
}

#[cfg(test)] mod version_tests {
    use super::*;
    fn version() -> Value { json!([{ "game_versions":["26.3"],"loaders":["fabric"],"dependencies":[], "files":[{
        "filename":"sample.jar","url":"https://cdn.modrinth.com/data/id/versions/v/sample.jar",
        "primary":true,"size":120,"hashes":{"sha512":"a".repeat(128)}
    }] }]) }
    fn choose(v: &Value) -> Result<FileCandidate, &'static str> { select_version(v.to_string().as_bytes(), Kind::Mod, "26.3") }
    #[test] fn chooses_compatible_primary_and_records_dependency() {
        let mut v=version(); v[0]["dependencies"]=json!([{"dependency_type":"required","project_id":"abc123"}]);
        let f=choose(&v).unwrap(); assert_eq!(f.filename,"sample.jar");
        assert_eq!(f.required_dependencies,[RequiredDependency {project_id:Some("abc123".into()),version_id:None}]);
    }
    #[test] fn preserves_exact_pins_and_rejects_malformed_identifiers() {
        let mut v=version();
        v[0]["dependencies"]=json!([
            {"dependency_type":"required","project_id":"project1","version_id":"version1"},
            {"dependency_type":"required","project_id":null,"version_id":"version2"},
            {"dependency_type":"required","project_id":"project3","version_id":null}
        ]);
        let got=choose(&v).unwrap().required_dependencies;
        assert_eq!(got,vec![
            RequiredDependency{project_id:Some("project1".into()),version_id:Some("version1".into())},
            RequiredDependency{project_id:None,version_id:Some("version2".into())},
            RequiredDependency{project_id:Some("project3".into()),version_id:None},
        ]);
        v[0]["dependencies"][0]["project_id"]=json!("../bad"); assert!(choose(&v).is_err());
        v[0]["dependencies"][0]["project_id"]=json!("project1"); v[0]["dependencies"][0]["version_id"]=json!(123);
        assert!(choose(&v).is_err());
    }
    #[test] fn wrong_version_loader_or_unresolved_dependency_refused() {
        let mut v=version();v[0]["game_versions"]=json!(["1.20.1"]);assert!(choose(&v).is_err());
        v=version();v[0]["loaders"]=json!(["forge"]);assert!(choose(&v).is_err());
        v=version();v[0]["dependencies"]=json!([{"dependency_type":"required","file_name":"unknown.jar"}]);assert!(choose(&v).is_err());
        v=version();v[0]["dependencies"]=json!([{"dependency_type":"incompatible","project_id":"abc"}]);assert!(choose(&v).is_err());
    }
    #[test] fn selected_version_must_belong_to_project_and_keep_download_guards() {
        let mut v=version(); v[0]["id"]=json!("v123"); v[0]["project_id"]=json!("project1");
        v[0]["game_versions"]=json!(["1.20.1"]);v[0]["loaders"]=json!(["forge"]);
        let choose=|v:&Value, project:&str, id:&str| select_explicit_version(v.to_string().as_bytes(),Kind::Mod,project,id);
        assert!(choose(&v,"project1","v123").is_ok());
        assert!(choose(&v,"other","v123").is_err());assert!(choose(&v,"project1","other").is_err());
        assert!(choose(&v,"../bad","v123").is_err());
        v[0]["files"][0]["url"]=json!("https://evil.example/bad.jar");
        assert!(choose(&v,"project1","v123").is_err());
    }
    #[test] fn rejects_untrusted_file_metadata() {
        let mut v=version();v[0]["files"][0]["filename"]=json!("../bad.jar");assert!(choose(&v).is_err());
        v=version();v[0]["files"][0]["url"]=json!("https://evil.example/file.jar");assert!(choose(&v).is_err());
        v=version();v[0]["files"][0]["hashes"]["sha512"]=json!("deadbeef");assert!(choose(&v).is_err());
        v=version();v[0]["files"][0]["size"]=json!(0);assert!(choose(&v).is_err());
    }
}
