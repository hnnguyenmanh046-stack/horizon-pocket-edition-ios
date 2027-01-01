//! Pure dependency graph validation. This does not fetch, install, or activate anything.
//! The caller must supply metadata for each pinned version and choose a project-only
//! dependency explicitly; an ambiguous choice or missing node stops the plan.
use std::collections::{HashMap, HashSet};
use crate::modrinth_catalog::FileCandidate;

const MAX_NODES: usize = 128;
const MAX_EDGES: usize = 1024;

#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub project_id: String,
    pub version_id: String,
    pub file: FileCandidate,
}

fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|c| c.is_ascii_alphanumeric())
}

/// Return dependencies before dependents, with each project/version used at most once.
/// Refuse cycles, conflicts, duplicate metadata, unresolved links and excess graphs.
pub(crate) fn plan<'a>(root_version: &str, nodes: &'a [Node]) -> Result<Vec<&'a Node>, &'static str> {
    if !id_ok(root_version) || nodes.is_empty() || nodes.len() > MAX_NODES { return Err("invalid dependency graph"); }
    let mut by_version = HashMap::new();
    let mut by_project = HashMap::new();
    for node in nodes {
        if !id_ok(&node.project_id) || !id_ok(&node.version_id) { return Err("invalid dependency identity"); }
        if by_version.insert(node.version_id.as_str(), node).is_some() { return Err("duplicate version metadata"); }
        if by_project.insert(node.project_id.as_str(), node).is_some() { return Err("conflicting project versions"); }
    }
    let root = *by_version.get(root_version).ok_or("root version not found")?;
    let mut result = Vec::new();
    let mut state: HashMap<&str, u8> = HashMap::new();
    let mut stack = vec![(root, false)];
    let mut edges = 0usize;
    while let Some((node, exit)) = stack.pop() {
        let key = node.version_id.as_str();
        if exit {
            state.insert(key, 2); result.push(node); continue;
        }
        match state.get(key) { Some(2) => continue, Some(1) => return Err("dependency cycle"), _ => {} }
        state.insert(key, 1); stack.push((node, true));
        for dep in node.file.required_dependencies.iter().rev() {
            edges += 1;
            if edges > MAX_EDGES { return Err("too many dependencies"); }
            let child = match (&dep.project_id, &dep.version_id) {
                (_, Some(version)) if id_ok(version) => *by_version.get(version.as_str()).ok_or("missing pinned dependency")?,
                (Some(project), None) if id_ok(project) => *by_project.get(project.as_str()).ok_or("missing project dependency")?,
                _ => return Err("invalid dependency identity"),
            };
            if dep.project_id.as_deref().is_some_and(|p| !id_ok(p) || p != child.project_id) {
                return Err("pinned dependency project mismatch");
            }
            stack.push((child, false));
        }
    }
    // Unreachable metadata is refused rather than installed accidentally.
    if result.len() != nodes.len() { return Err("unreachable dependency metadata"); }
    let mut files = HashSet::new();
    for node in &result {
        if !files.insert(node.file.filename.to_ascii_lowercase()) { return Err("dependency filenames collide"); }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modrinth_catalog::RequiredDependency;
    fn node(p:&str,v:&str,deps:Vec<RequiredDependency>)->Node {Node{project_id:p.into(),version_id:v.into(),file:FileCandidate{filename:format!("{p}.jar"),url:String::new(),size:1,sha512:String::new(),required_dependencies:deps}}}
    fn dep(p:Option<&str>,v:Option<&str>)->RequiredDependency{RequiredDependency{project_id:p.map(str::to_owned),version_id:v.map(str::to_owned)}}
    #[test] fn dependencies_precede_dependents_and_shared_nodes_are_unique(){
        let nodes=vec![node("root","v1",vec![dep(Some("a"),None),dep(Some("b"),Some("v3"))]),node("a","v2",vec![dep(Some("b"),Some("v3"))]),node("b","v3",vec![])];
        let result=plan("v1",&nodes).unwrap();assert_eq!(result.iter().map(|n|n.version_id.as_str()).collect::<Vec<_>>(),["v3","v2","v1"]);
    }
    #[test] fn cycles_missing_pins_and_project_mismatches_fail(){
        let mut nodes=vec![node("a","v1",vec![dep(Some("b"),Some("v2"))]),node("b","v2",vec![dep(Some("a"),None)])];assert!(plan("v1",&nodes).is_err());
        nodes[1].file.required_dependencies.clear();nodes[0].file.required_dependencies[0].version_id=Some("v3".into());assert!(plan("v1",&nodes).is_err());
        nodes[0].file.required_dependencies[0]=dep(Some("wrong"),Some("v2"));assert!(plan("v1",&nodes).is_err());
    }
    #[test] fn duplicate_project_unreachable_and_filename_collision_fail(){
        let mut nodes=vec![node("a","v1",vec![]),node("a","v2",vec![])];assert!(plan("v1",&nodes).is_err());
        nodes[1].project_id="b".into();assert!(plan("v1",&nodes).is_err());
        nodes[0].file.required_dependencies.push(dep(Some("b"),None));nodes[1].file.filename="A.JAR".into();assert!(plan("v1",&nodes).is_err());
    }
}
