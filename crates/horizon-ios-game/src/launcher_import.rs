//! User-selected ZIP imports. Checks ZIP directory structure, not game compatibility.
use std::{fs, io::{self, Read, Write}, path::Path, time::{SystemTime, UNIX_EPOCH}};
const LIMIT: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 50_000;
fn validate_zip(path: &Path) -> Result<(), String> {
    let file = fs::File::open(path).map_err(|_| "Không mở được ZIP đã chép")?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "ZIP bị hỏng hoặc thiếu danh mục tệp")?;
    if zip.is_empty() || zip.len() > MAX_ENTRIES { return Err("ZIP rỗng hoặc có quá nhiều tệp".into()); }
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(|_| "Mục trong ZIP không hợp lệ")?;
        if entry.enclosed_name().is_none() || entry.name().map_err(|_| "Tên mục ZIP không hợp lệ")?.contains('\\') {
            return Err("ZIP chứa đường dẫn không an toàn".into());
        }
        if entry.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000) {
            return Err("ZIP chứa liên kết không được hỗ trợ".into());
        }
    }
    Ok(())
}
fn valid_name_with_suffix(name: &str, suffix: &str) -> bool {
    !name.is_empty() && name.len() <= 180 && name.to_ascii_lowercase().ends_with(suffix)
        && !name.starts_with('.') && !name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
}
fn valid_filename(name: &str) -> bool { valid_name_with_suffix(name, ".zip") }
/// Copies without extraction, does not overwrite existing files. Imported JAR file state is
/// enabled; no Java mod is loaded or validated for compatibility by this function.
pub fn import(home: &Path, source: &Path, kind: &str) -> Result<String, String> {
    let (folder, suffix, limit) = match kind {
        "packs" => ("resourcepacks", ".zip", LIMIT), "shaders" => ("shaderpacks", ".zip", LIMIT),
        "java-mods" => ("mods-java", ".jar", 64 * 1024 * 1024),
        _ => return Err("Loại tệp không hỗ trợ".into())
    };
    let name = source.file_name().and_then(|n| n.to_str()).filter(|n| valid_name_with_suffix(n,suffix)).ok_or("Tên tệp không hợp lệ")?;
    let mut file = fs::File::open(source).map_err(|_| "Không đọc được tệp đã chọn")?;
    let meta = file.metadata().map_err(|_| "Không đọc được tệp đã chọn")?;
    if !meta.is_file() || meta.len() < 4 || meta.len() > limit { return Err("Tệp quá lớn hoặc rỗng".into()); }
    let mut header=[0u8;4]; file.read_exact(&mut header).map_err(|_|"Không đọc được ZIP")?;
    if header != *b"PK\x03\x04" { return Err("Tệp không có đầu ZIP hợp lệ".into()); }
    let dir = home.join(folder);
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {},
        Err(e) if e.kind() == io::ErrorKind::NotFound => fs::create_dir(&dir).map_err(|_|"Không tạo được thư mục")?,
        _ => return Err("Thư mục không hợp lệ".into()),
    }
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|"Lỗi đồng hồ")?.as_nanos();
    let tmp=dir.join(format!(".hrz-import-{}-{stamp}.part",std::process::id()));
    let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|_|"Không tạo được tệp tạm")?;
    let result=(|| -> Result<String,String> {
        out.write_all(&header).map_err(|_|"Không ghi được tệp")?;
        let copied=io::copy(&mut file.take(limit-3), &mut out).map_err(|_|"Không chép được tệp")?;
        if copied + 4 > limit { return Err("Tệp vượt giới hạn kích thước".into()); }
        out.sync_all().map_err(|_|"Không lưu được tệp")?;
        validate_zip(&tmp)?;
        let base=&name[..name.len()-4];
        for i in 0..1000 {
            let target = if i == 0 { name.to_owned() } else { format!("{base} ({i}){suffix}") };
            // Do not collide with an existing disabled JAR of the same name.
            if suffix == ".jar" && fs::symlink_metadata(dir.join(format!("{target}.disabled"))).is_ok() { continue; }
            match fs::hard_link(&tmp,dir.join(&target)) {
                Ok(()) => return Ok(target),
                Err(e) if e.kind()==io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err("Không thể lưu gói vào thư mục game".into()),
            }
        }
        Err("Có quá nhiều tệp trùng tên".into())
    })();
    let _=fs::remove_file(&tmp); result
}
#[cfg(test)] mod tests {
    use super::*;
    fn dir() -> std::path::PathBuf { let p=std::env::temp_dir().join(format!("hrz-import-test-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())); fs::create_dir_all(&p).unwrap(); p }
    fn valid_zip(path: &Path) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        z.start_file("pack.mcmeta", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"{} ").unwrap(); z.finish().unwrap();
    }
    #[test] fn imports_without_overwriting() { let d=dir(); let f=d.join("skin.zip"); valid_zip(&f); assert_eq!(import(&d,&f,"packs").unwrap(),"skin.zip"); assert_eq!(import(&d,&f,"packs").unwrap(),"skin (1).zip"); assert_eq!(fs::read(d.join("resourcepacks/skin.zip")).unwrap(),fs::read(&f).unwrap()); assert!(!fs::read_dir(d.join("resourcepacks")).unwrap().any(|f|f.unwrap().file_name().to_string_lossy().ends_with(".part"))); fs::remove_dir_all(d).unwrap(); }
    #[test] fn rejects_bad_files_and_unknown_kind() { let d=dir(); let f=d.join("bad.zip");fs::write(&f,b"nope").unwrap(); assert!(import(&d,&f,"packs").is_err()); assert!(import(&d,&f,"other").is_err());assert!(!d.join("resourcepacks").exists()); fs::remove_dir_all(d).unwrap(); }
    #[test] fn rejects_truncated_zip_and_removes_temporary_file() { let d=dir(); let f=d.join("bad.zip"); fs::write(&f,b"PK\x03\x04not-a-directory").unwrap(); assert!(import(&d,&f,"packs").is_err()); assert_eq!(fs::read_dir(d.join("resourcepacks")).unwrap().count(),0); fs::remove_dir_all(d).unwrap(); }
    #[test] fn rejects_archive_with_parent_traversal() {
        let d=dir(); let f=d.join("unsafe.zip");
        let mut z=zip::ZipWriter::new(fs::File::create(&f).unwrap());
        z.start_file("../escape",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(b"x").unwrap();z.finish().unwrap();
        assert!(import(&d,&f,"packs").is_err());
        assert_eq!(fs::read_dir(d.join("resourcepacks")).unwrap().count(),0);
        fs::remove_dir_all(d).unwrap();
    }
    #[test] fn rejects_symlink_folder() { use std::os::unix::fs::symlink; let d=dir();let f=d.join("ok.zip");valid_zip(&f);symlink(&d,d.join("shaderpacks")).unwrap();assert!(import(&d,&f,"shaders").is_err());fs::remove_dir_all(d).unwrap(); }
    #[test] fn java_jar_import_keeps_existing_disabled_mod() {
        let d=dir(); let f=d.join("demo.jar"); valid_zip(&f); fs::create_dir(d.join("mods-java")).unwrap();
        fs::write(d.join("mods-java/demo.jar.disabled"),b"old mod").unwrap();
        assert_eq!(import(&d,&f,"java-mods").unwrap(),"demo (1).jar");
        assert_eq!(fs::read(d.join("mods-java/demo.jar.disabled")).unwrap(),b"old mod");
        assert_eq!(fs::read(d.join("mods-java/demo (1).jar")).unwrap(),fs::read(&f).unwrap());
        fs::remove_dir_all(d).unwrap();
    }
    #[test] fn java_import_rejects_truncated_jar() {
        let d=dir();let f=d.join("bad.jar");fs::write(&f,b"PK\x03\x04truncated").unwrap();
        assert!(import(&d,&f,"java-mods").is_err());assert_eq!(fs::read_dir(d.join("mods-java")).unwrap().count(),0);fs::remove_dir_all(d).unwrap();
    }
    #[test] fn rejects_invalid_names() { for n in [".hidden.zip", "../x.zip", "thing:bad.zip", "oops.jar", ""] { assert!(!valid_filename(n)); } assert!(valid_filename("Gói tiếng Việt.zip")); }
}
