//! Experimental single-file Modrinth installation. Dependencies and modpacks are refused
//! until an atomic multi-file installer and dependency resolver are available.
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, time::{Duration, SystemTime, UNIX_EPOCH}};
use sha2::{Digest, Sha512};
use crate::modrinth_catalog::{self, FileCandidate, Kind};

const MAX_META: u64 = 1024 * 1024;
const USER_AGENT: &str = "HorizonPocketExperimental/0.1 (in-app Modrinth browser)";

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(120)).redirects(0).build()
}
fn project_id(id: &str) -> bool { !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric()) }
fn metadata(agent: &ureq::Agent, id: &str, kind: Kind, selected: Option<&str>) -> Result<FileCandidate, String> {
    if !project_id(id) || selected.is_some_and(|v| !project_id(v)) { return Err("Mã dự án hoặc phiên bản không hợp lệ".into()); }
    if kind == Kind::Modpack { return Err("Cài modpack chưa hoàn thành; không tải một phần".into()); }
    let address = match selected {
        Some(version) => format!("https://api.modrinth.com/v2/version/{version}"),
        None => format!("https://api.modrinth.com/v2/project/{id}/version"),
    };
    let mut req = agent.get(&address).set("User-Agent", USER_AGENT);
    if selected.is_none() {
        req = req.query("game_versions", "[\"26.3\"]").query("include_changelog", "false");
        if kind == Kind::Mod { req = req.query("loaders", "[\"fabric\"]"); }
    }
    let response = req.call().map_err(|_| "Không tải được thông tin phiên bản Modrinth")?;
    let mut bytes=Vec::new(); response.into_reader().take(MAX_META+1).read_to_end(&mut bytes)
        .map_err(|_| "Không đọc được thông tin phiên bản")?;
    if bytes.len() > MAX_META as usize { return Err("Thông tin phiên bản quá lớn".into()); }
    let candidate = if let Some(version) = selected {
        let item: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| "Thông tin phiên bản không hợp lệ")?;
        let wrapped = serde_json::to_vec(&[item]).map_err(|_| "Không đọc được phiên bản")?;
        modrinth_catalog::select_explicit_version(&wrapped, kind, id, version)
    } else { modrinth_catalog::select_version(&bytes, kind, "26.3") }.map_err(str::to_owned)?;
    if !candidate.required_dependencies.is_empty() {
        return Err("Mod cần thư viện phụ thuộc; tự động cài dependency chưa hoàn thành".into());
    }
    if kind == Kind::Mod && candidate.size > 64 * 1024 * 1024 { return Err("JAR vượt giới hạn 64 MiB".into()); }
    Ok(candidate)
}

/// Stream and verify exact byte count and digest before making the file importable.
fn copy_verified(mut input: impl Read, mut output: impl Write, expected: &FileCandidate) -> Result<(), String> {
    let mut hash=Sha512::new(); let mut total=0u64; let mut buffer=[0u8; 64*1024];
    loop {
        let count=input.read(&mut buffer).map_err(|_| "Lỗi khi tải tệp")?;
        if count==0 { break; }
        total=total.checked_add(count as u64).ok_or("Tệp quá lớn")?;
        if total>expected.size { return Err("Tệp lớn hơn kích thước công bố".into()); }
        hash.update(&buffer[..count]); output.write_all(&buffer[..count]).map_err(|_| "Không ghi được tệp")?;
    }
    if total!=expected.size { return Err("Tệp tải chưa đủ kích thước".into()); }
    if format!("{:x}",hash.finalize())!=expected.sha512 { return Err("Mã SHA-512 không khớp; không cài tệp".into()); }
    output.flush().map_err(|_| "Không lưu được tệp")?; Ok(())
}
struct Scratch(PathBuf);
impl Drop for Scratch { fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); } }
fn scratch() -> Result<Scratch, String> {
    let now=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| "Lỗi đồng hồ")?.as_nanos();
    let root=std::env::temp_dir();
    for attempt in 0..16 {
        let dir=root.join(format!("hrz-modrinth-{}-{now}-{attempt}",std::process::id()));
        match fs::create_dir(&dir) { Ok(()) => return Ok(Scratch(dir)), Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists => continue, Err(_) => return Err("Không tạo được thư mục tạm".into()) }
    }
    Err("Không tạo được thư mục tạm".into())
}

/// Runs on a background thread. Import callback applies the existing Java file gate.
pub(crate) fn install(id: &str, kind: Kind, selected: Option<&str>, import: impl FnOnce(&Path, &str) -> Result<String,String>) -> Result<String,String> {
    let agent=agent(); let file=metadata(&agent,id,kind,selected)?;
    let scratch=scratch()?; let path=scratch.0.join(&file.filename);
    let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|_| "Không tạo được tệp tạm")?;
    let response=agent.get(&file.url).set("User-Agent",USER_AGENT).call().map_err(|_| "Không tải được tệp Modrinth")?;
    copy_verified(response.into_reader(), &mut out, &file)?;
    out.sync_all().map_err(|_| "Không lưu được tệp")?; drop(out);
    let destination=match kind { Kind::Mod => "java-mods", Kind::Shader => "shaders", Kind::ResourcePack => "packs", Kind::Modpack => return Err("Chưa hỗ trợ modpack".into()) };
    import(&path,destination)
}

#[cfg(test)] mod tests {
    use super::*;
    fn sample() -> FileCandidate { FileCandidate {filename:"a.jar".into(), url:"https://cdn.modrinth.com/data/a".into(), size:3,
        sha512:format!("{:x}",Sha512::digest(b"abc")), required_dependencies:vec![]} }
    #[test] fn validates_exact_size_and_hash() {
        let f=sample();let mut out=vec![];copy_verified(&b"abc"[..],&mut out,&f).unwrap();assert_eq!(out,b"abc");
        assert!(copy_verified(&b"ab"[..],vec![],&f).is_err());
        assert!(copy_verified(&b"abcd"[..],vec![],&f).is_err());
        assert!(copy_verified(&b"xyz"[..],vec![],&f).is_err());
    }
    #[test] fn rejects_invalid_ids() { for id in ["", "../abc", "abc?x=1", "id/path"] {assert!(!project_id(id));} assert!(project_id("AbC123")); }
    #[test] fn temporary_directory_removed() { let dir=scratch().unwrap(); let p=dir.0.clone();fs::write(p.join("test"),b"x").unwrap();drop(dir);assert!(!p.exists()); }
}
